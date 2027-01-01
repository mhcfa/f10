//! Shared Pass 4 inspection helpers (`PageSelector`, `WrapperDisplay`, `DebugPdfOptions`,
//! wrapper collapsing, slack/overflow deltas, canonical formatting, and chart geometry bounds).
//!
//! Sits upstream of both `emit` and `compiled` (`ingest` -> `bind` -> `layout` -> `inspect` -> `emit` -> `compiled`)
//! so `to_markdown("layout")`, `targets()`, `emit_debug_pdf()`, and raster emitters share one source of truth.

pub(crate) mod chart;

use std::collections::BTreeSet;
use std::num::NonZeroU32;

use indexmap::IndexSet;
use serde::{Deserialize, Serialize};

use crate::charts::ChartScene;
use crate::compiler::bind::{BoundBox, BoundDocument, BoundIndexedNode, BoundNode, BoundSpanOwner};
use crate::compiler::layout::{
    LaidOutDiagram, LaidOutDocument, LaidOutGrid, LaidOutListItem, LaidOutListMarker, LaidOutNode,
    LaidOutNodeKind,
};
use crate::diagnostic::{Diagnostic, DiagnosticCode};
use crate::error::F10Error;
use crate::geometry::{Point, Pt, Rect, Size, format_pt_f64};
use crate::id::NodeId;
use crate::text::ShapedParagraph;

pub(crate) const SLACK_THRESHOLD_PT: f64 = 0.1;
pub(crate) const OVERFLOW_THRESHOLD_PT: f64 = 0.05;

const _: fn() = || {
    fn assert_send_sync<T: Send + Sync>() {}
    assert_send_sync::<WrapperDisplay>();
    assert_send_sync::<PageSelector>();
    assert_send_sync::<DebugPdfOptions>();
};

/// Controls whether unpainted unlabeled unanchored `id`-free single-child diagnostic-free wrapper `box`es collapse in layout inspection and debug X-Ray PDFs.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum WrapperDisplay {
    #[default]
    Collapsed,
    Expanded,
}

/// Selector targeting a page by 1-based physical page number or `Page.id`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(untagged)]
pub enum PageSelector {
    Number(NonZeroU32),
    Id(String),
}

/// Filtering and display options for `CompiledDocument::emit_debug_pdf`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DebugPdfOptions {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pages: Option<Vec<PageSelector>>,
    #[serde(default)]
    pub wrappers: WrapperDisplay,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct AvailSize {
    pub width: f64,
    pub height: f64,
}

impl AvailSize {
    pub(crate) fn from_size(size: Size) -> Self {
        Self {
            width: f64::from(size.width().get()),
            height: f64::from(size.height().get()),
        }
    }
}

pub(crate) enum SelectedPages {
    All,
    Filtered(BTreeSet<usize>),
}

pub(crate) struct CollapsedNode<'a> {
    pub bound: &'a BoundIndexedNode,
    pub laid_out: &'a LaidOutNode,
    pub enclosing_avail: Option<AvailSize>,
    pub enclosing_origin: Option<(f64, f64)>,
}

/// Resolves a single `PageSelector` (1-based page number or `Page.id`) into a 0-based page index.
pub(crate) fn resolve_page_selector(
    doc: &BoundDocument,
    selector: &PageSelector,
) -> Result<usize, F10Error> {
    let page_count = doc.pages.len();
    match selector {
        PageSelector::Number(num) => {
            let idx = usize::try_from(num.get())
                .ok()
                .and_then(|n| n.checked_sub(1));
            if let Some(i) = idx
                && i < page_count
            {
                Ok(i)
            } else {
                let unit = if page_count == 1 { "page" } else { "pages" };
                Err(F10Error::InvalidPageSelector {
                    selector: num.to_string(),
                    reason: format!(
                        "page {num} is out of range for document with {page_count} {unit}"
                    ),
                })
            }
        }
        PageSelector::Id(id) => {
            if id.is_empty() {
                return Err(F10Error::InvalidPageSelector {
                    selector: String::new(),
                    reason: "page id must not be empty".to_owned(),
                });
            }
            let Some(&idx) = doc.page_index_by_id.get(id.as_str()) else {
                return Err(F10Error::InvalidPageSelector {
                    selector: id.clone(),
                    reason: "no page with this id exists".to_owned(),
                });
            };
            Ok(idx)
        }
    }
}

/// Resolves optional `PageSelector` allowlist into deduplicated 0-based ascending physical page indices.
pub(crate) fn resolve_selected_pages(
    doc: &BoundDocument,
    selectors: Option<&[PageSelector]>,
) -> Result<SelectedPages, F10Error> {
    let Some(selectors) = selectors else {
        return Ok(SelectedPages::All);
    };

    let mut selected = BTreeSet::new();
    for selector in selectors {
        selected.insert(resolve_page_selector(doc, selector)?);
    }

    Ok(SelectedPages::Filtered(selected))
}

/// Collects deduplicated diagnostic codes per `NodeId` preserving input diagnostic order.
pub(crate) fn collect_node_diag_codes(
    doc: &BoundDocument,
    diagnostics: &[Diagnostic],
) -> Vec<IndexSet<DiagnosticCode>> {
    let mut node_diag_codes: Vec<IndexSet<DiagnosticCode>> =
        (0..doc.node_count()).map(|_| IndexSet::new()).collect();
    for diag in diagnostics {
        if let Some(node_id) = diag.node_id
            && let Some(set) = node_diag_codes.get_mut(node_id.as_usize())
        {
            set.insert(diag.code);
        }
    }
    node_diag_codes
}

/// Resolves the effective available inner size of a `box` given its resolved `inner_rect` and enclosing availability.
pub(crate) fn resolve_box_inner_avail(
    bound_box: &BoundBox,
    inner_rect: Rect,
    incoming_avail: Option<AvailSize>,
) -> AvailSize {
    let (insets_w, insets_h) = bound_box.insets_f64();
    let explicit_w = bound_box.has_explicit_width();
    let explicit_h = bound_box.has_explicit_height();
    let inner_w = f64::from(inner_rect.width().get());
    let inner_h = f64::from(inner_rect.height().get());

    let width = if explicit_w {
        inner_w
    } else if let Some(avail) = incoming_avail {
        let outer_w = bound_box
            .max_width
            .map_or(avail.width, |limit| avail.width.min(f64::from(limit.get())));
        (outer_w - insets_w).max(0.0).max(inner_w)
    } else {
        inner_w
    };

    let height = if explicit_h {
        inner_h
    } else if let Some(avail) = incoming_avail {
        (avail.height - insets_h).max(0.0).max(inner_h)
    } else {
        inner_h
    };

    AvailSize { width, height }
}

/// Resolves the effective available inner size and inner top-left origin `(x, y)` of a `box`
/// within its enclosing slot, keeping slack bands strictly inside the owning cell/box even under
/// non-`start` alignment (`center`/`end`) and `maxWidth` capping.
pub(crate) fn resolve_box_inner_bounds(
    bound_box: &BoundBox,
    inner_rect: Rect,
    incoming_avail: Option<AvailSize>,
    incoming_origin: Option<(f64, f64)>,
) -> (AvailSize, (f64, f64)) {
    let avail = resolve_box_inner_avail(bound_box, inner_rect, incoming_avail);
    let inner_x = f64::from(inner_rect.x().get());
    let inner_y = f64::from(inner_rect.y().get());

    let (Some(inc_avail), Some((ox, oy))) = (incoming_avail, incoming_origin) else {
        return (avail, (inner_x, inner_y));
    };

    let (stroke_top, stroke_right, _stroke_bottom, stroke_left) = bound_box.stroke_weights();
    let inset_top = f64::from(bound_box.padding.top.get()) + f64::from(stroke_top.get());
    let inset_right = f64::from(bound_box.padding.right.get()) + f64::from(stroke_right.get());
    let inset_left = f64::from(bound_box.padding.left.get()) + f64::from(stroke_left.get());

    let origin_x = if bound_box.has_explicit_width() {
        inner_x
    } else {
        let min_ox = ox + inset_left;
        let max_ox = (ox + inc_avail.width - inset_right - avail.width).max(min_ox);
        inner_x.clamp(min_ox, max_ox)
    };

    let origin_y = if bound_box.has_explicit_height() {
        inner_y
    } else {
        (oy + inset_top).min(inner_y)
    };

    (avail, (origin_x, origin_y))
}

/// Transitively collapses unpainted unlabeled unanchored `id`-free single-child diagnostic-free wrapper `box`es when `WrapperDisplay::Collapsed` is active.
pub(crate) fn resolve_collapsed_node<'a>(
    doc: &'a BoundDocument,
    layout: &'a LaidOutDocument,
    wrappers: WrapperDisplay,
    node_diag_codes: &[IndexSet<DiagnosticCode>],
    node_id: NodeId,
    enclosing_avail: Option<AvailSize>,
    enclosing_origin: Option<(f64, f64)>,
) -> Option<CollapsedNode<'a>> {
    let mut current_id = node_id;
    let mut current_avail = enclosing_avail;
    let mut current_origin = enclosing_origin;
    let max_steps = doc.node_count().max(1);
    let mut steps = 0_usize;

    loop {
        let (Some(bound_node), Some(laid_out)) = (doc.node(current_id), layout.node(current_id))
        else {
            return None;
        };

        let has_diags = node_diag_codes
            .get(current_id.as_usize())
            .is_some_and(|set| !set.is_empty());

        let can_collapse = match wrappers {
            WrapperDisplay::Collapsed => {
                bound_node.label.is_none() && bound_node.element_id.is_none() && !has_diags
            }
            WrapperDisplay::Expanded => false,
        };

        if can_collapse
            && steps < max_steps
            && let BoundNode::Box(bound_box) = &bound_node.kind
            && !bound_box.is_painted()
            && bound_box.anchor.is_none()
            && let Some(child_id) = bound_box.child
            && child_id != current_id
            && let Some(inner_rect) = laid_out_box_inner_rect(&laid_out.kind)
        {
            let (next_avail, next_origin) =
                resolve_box_inner_bounds(bound_box, inner_rect, current_avail, current_origin);
            current_avail = Some(next_avail);
            current_origin = Some(next_origin);
            current_id = child_id;
            steps += 1;
            continue;
        }

        return Some(CollapsedNode {
            bound: bound_node,
            laid_out,
            enclosing_avail: current_avail,
            enclosing_origin: current_origin,
        });
    }
}

pub(crate) fn format_positive_delta(diff_f64: f64, threshold: f64) -> Option<String> {
    if !diff_f64.is_finite() || diff_f64 < threshold {
        return None;
    }
    let formatted = format_pt_f64(diff_f64);
    if formatted == "0" {
        return None;
    }
    Some(formatted)
}

pub(crate) fn normalize_inline(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut chars = raw.chars().peekable();
    while let Some(ch) = chars.next() {
        match ch {
            '\r' => {
                if chars.peek() == Some(&'\n') {
                    chars.next();
                }
                out.push(' ');
            }
            '\n' | '\t' => out.push(' '),
            other => out.push(other),
        }
    }
    out
}

/// Resolves a `BoundSpanOwner` to its laid-out `ShapedParagraph` and page-space paragraph origin.
pub(crate) fn resolve_bound_span_paragraph(
    layout: &LaidOutDocument,
    owner: BoundSpanOwner,
) -> Option<(&ShapedParagraph, Point)> {
    match owner {
        BoundSpanOwner::Text { node_id } => {
            let node = layout.node(node_id)?;
            match &node.kind {
                LaidOutNodeKind::Text(paragraph) => Some((paragraph, node.rect.origin())),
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
        BoundSpanOwner::ListItem {
            node_id,
            item_index,
        } => {
            let node = layout.node(node_id)?;
            let LaidOutNodeKind::List(list) = &node.kind else {
                return None;
            };
            let item = list.items.get(item_index)?;
            let x = Pt::new(
                "span_origin_x",
                (f64::from(node.rect.x().get()) + f64::from(item.text_origin.x.get())) as f32,
            )
            .ok()?;
            let y = Pt::new(
                "span_origin_y",
                (f64::from(node.rect.y().get()) + f64::from(item.text_origin.y.get())) as f32,
            )
            .ok()?;
            Some((&item.paragraph, Point { x, y }))
        }
        BoundSpanOwner::TableCell {
            node_id,
            raw_row_index,
            cell_index,
        } => {
            let node = layout.node(node_id)?;
            let LaidOutNodeKind::Table(table) = &node.kind else {
                return None;
            };
            let row = table.rows.get(raw_row_index)?;
            let cell = row.cells.get(cell_index)?;
            let x = Pt::new(
                "span_origin_x",
                (f64::from(node.rect.x().get()) + f64::from(cell.text_origin.x.get())) as f32,
            )
            .ok()?;
            let y = Pt::new(
                "span_origin_y",
                (f64::from(node.rect.y().get()) + f64::from(cell.text_origin.y.get())) as f32,
            )
            .ok()?;
            Some((&cell.paragraph, Point { x, y }))
        }
    }
}

pub(crate) const fn laid_out_box_inner_rect(kind: &LaidOutNodeKind) -> Option<Rect> {
    match kind {
        LaidOutNodeKind::Box { inner_rect } => Some(*inner_rect),
        LaidOutNodeKind::Stack
        | LaidOutNodeKind::Row
        | LaidOutNodeKind::Grid(_)
        | LaidOutNodeKind::Layer
        | LaidOutNodeKind::Diagram(_)
        | LaidOutNodeKind::Text(_)
        | LaidOutNodeKind::List(_)
        | LaidOutNodeKind::Table(_)
        | LaidOutNodeKind::Image { .. }
        | LaidOutNodeKind::Chart(_)
        | LaidOutNodeKind::Rule => None,
    }
}

pub(crate) const fn laid_out_grid_payload(kind: &LaidOutNodeKind) -> Option<&LaidOutGrid> {
    match kind {
        LaidOutNodeKind::Grid(grid) => Some(grid),
        LaidOutNodeKind::Box { .. }
        | LaidOutNodeKind::Stack
        | LaidOutNodeKind::Row
        | LaidOutNodeKind::Layer
        | LaidOutNodeKind::Diagram(_)
        | LaidOutNodeKind::Text(_)
        | LaidOutNodeKind::List(_)
        | LaidOutNodeKind::Table(_)
        | LaidOutNodeKind::Image { .. }
        | LaidOutNodeKind::Chart(_)
        | LaidOutNodeKind::Rule => None,
    }
}

pub(crate) const fn laid_out_diagram_payload(kind: &LaidOutNodeKind) -> Option<&LaidOutDiagram> {
    match kind {
        LaidOutNodeKind::Diagram(diagram) => Some(diagram),
        LaidOutNodeKind::Box { .. }
        | LaidOutNodeKind::Stack
        | LaidOutNodeKind::Row
        | LaidOutNodeKind::Grid(_)
        | LaidOutNodeKind::Layer
        | LaidOutNodeKind::Text(_)
        | LaidOutNodeKind::List(_)
        | LaidOutNodeKind::Table(_)
        | LaidOutNodeKind::Image { .. }
        | LaidOutNodeKind::Chart(_)
        | LaidOutNodeKind::Rule => None,
    }
}

pub(crate) fn laid_out_chart_scene(kind: &LaidOutNodeKind) -> Option<&ChartScene> {
    match kind {
        LaidOutNodeKind::Chart(scene) => Some(scene),
        LaidOutNodeKind::Box { .. }
        | LaidOutNodeKind::Stack
        | LaidOutNodeKind::Row
        | LaidOutNodeKind::Grid(_)
        | LaidOutNodeKind::Layer
        | LaidOutNodeKind::Diagram(_)
        | LaidOutNodeKind::Text(_)
        | LaidOutNodeKind::List(_)
        | LaidOutNodeKind::Table(_)
        | LaidOutNodeKind::Image { .. }
        | LaidOutNodeKind::Rule => None,
    }
}

/// Computes the exact layout page-space bounding rectangle of a single `LaidOutListItem`
/// (tight union of marker geometry and shaped paragraph bounds, falling back to `leading`
/// height when the paragraph has no baseline).
pub(crate) fn list_item_page_rect(list_origin: Point, leading: Pt, item: &LaidOutListItem) -> Rect {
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
    let text_origin_x = f64::from(item.text_origin.x.get());
    let ty0 = f64::from(item.text_origin.y.get());
    let th = match item.paragraph.first_baseline() {
        Some(_) => f64::from(item.paragraph.height.get()),
        None => f64::from(leading.get()),
    };
    let mut local_tx0 = f64::INFINITY;
    let mut local_tx1 = f64::NEG_INFINITY;
    for line in &item.paragraph.lines {
        if !line.visible_advance.is_positive() {
            continue;
        }
        let (lx0, lx1) = line.visible_x_span_f64(item.paragraph.is_rtl);
        local_tx0 = local_tx0.min(lx0);
        local_tx1 = local_tx1.max(lx1);
    }
    let (rel_tx0, rel_tx1) = if local_tx0.is_finite() && local_tx1.is_finite() {
        (local_tx0, local_tx1)
    } else {
        (0.0, f64::from(item.paragraph.width.get()))
    };
    let tx0 = text_origin_x + rel_tx0;
    let tx1 = text_origin_x + rel_tx1;
    let ty1 = ty0 + th;

    let min_x = mx0.min(tx0);
    let min_y = my0.min(ty0);
    let max_x = mx1.max(tx1);
    let max_y = my1.max(ty1);

    let x = Pt::from_f64_saturated(ox + min_x);
    let y = Pt::from_f64_saturated(oy + min_y);
    let w = Pt::non_negative_from_f64_saturated(max_x - min_x);
    let h = Pt::non_negative_from_f64_saturated(max_y - min_y);
    let size = Size::new(w, h).unwrap_or(Size::ZERO);
    Rect::from_origin_size(Point { x, y }, size)
}

#[cfg(test)]
mod tests {
    use std::num::NonZeroU32;

    use serde_json::json;

    use crate::compiler::inspect::{
        DebugPdfOptions, PageSelector, WrapperDisplay, list_item_page_rect,
    };
    use crate::compiler::layout::{LaidOutListItem, LaidOutListMarker};
    use crate::geometry::{Point, Pt, Rect};
    use crate::text::{ShapedLine, ShapedParagraph};

    fn pt(v: f32) -> Pt {
        Pt::new("test", v).unwrap()
    }

    fn make_line(
        top: f32,
        height: f32,
        offset_x: f32,
        advance: f32,
        visible_advance: f32,
    ) -> ShapedLine {
        ShapedLine {
            top: pt(top),
            height: pt(height),
            baseline: pt(top + height * 0.75),
            offset_x: pt(offset_x),
            advance: pt(advance),
            visible_advance: pt(visible_advance),
            text_range: 0..0,
            glyph_runs: Vec::new(),
            link_spans: Vec::new(),
        }
    }

    fn make_paragraph(
        width: f32,
        height: f32,
        is_rtl: bool,
        lines: Vec<ShapedLine>,
    ) -> ShapedParagraph {
        ShapedParagraph {
            text: String::new(),
            width: pt(width),
            height: pt(height),
            is_rtl,
            top_half_leading: Pt::ZERO,
            lines,
            missing_glyphs: Vec::new(),
        }
    }

    #[test]
    fn list_item_page_rect_respects_offset_x_rtl_hanging_blank_fallback_and_saturation() {
        let origin = Point {
            x: pt(10.0),
            y: pt(20.0),
        };
        let leading = pt(14.0);

        // 1. Centered LTR paragraph: marker at x=0..4, text_origin.x=16, line offset_x=50, vis=80
        //    -> tx0 = 66, tx1 = 146; union with marker x=0..4 -> local [0, 146], page [10, 156].
        let centered = LaidOutListItem {
            depth: 0,
            marker: LaidOutListMarker::Square {
                rect: Rect::new(Pt::ZERO, pt(4.0), pt(4.0), pt(4.0)).unwrap(),
            },
            text_origin: Point {
                x: pt(16.0),
                y: Pt::ZERO,
            },
            paragraph: make_paragraph(
                80.0,
                14.0,
                false,
                vec![make_line(0.0, 14.0, 50.0, 80.0, 80.0)],
            ),
        };
        let centered_rect = list_item_page_rect(origin, leading, &centered);
        assert_eq!(centered_rect.x(), pt(10.0));
        assert_eq!(centered_rect.y(), pt(20.0));
        assert_eq!(centered_rect.width(), pt(146.0));
        assert_eq!(centered_rect.height(), pt(14.0));

        // 2. End-aligned LTR paragraph with marker positioned inside/right of text so both tx0
        //    and tx1 drive the rect boundaries directly.
        let end_marker_inside = LaidOutListItem {
            depth: 0,
            marker: LaidOutListMarker::Square {
                rect: Rect::new(pt(240.0), pt(4.0), pt(4.0), pt(4.0)).unwrap(),
            },
            text_origin: Point {
                x: pt(16.0),
                y: Pt::ZERO,
            },
            paragraph: make_paragraph(
                60.0,
                14.0,
                false,
                vec![make_line(0.0, 14.0, 180.0, 60.0, 60.0)],
            ),
        };
        let end_rect = list_item_page_rect(origin, leading, &end_marker_inside);
        // tx0 = 16 + 180 = 196, tx1 = 16 + 240 = 256, marker = [240, 244] -> local [196, 256].
        assert_eq!(end_rect.x(), pt(206.0));
        assert_eq!(end_rect.width(), pt(60.0));

        // 3. Wrapped RTL paragraph with hanging whitespace on line 0:
        //    container tight text width = 384pt (400 - 16 indent).
        //    line 0 (wider line with hanging space): vis=140, adv=148 (hanging=8),
        //      offset_x = (384 - 140) - 8 = 236 -> visible span = [236 + 8, 236 + 148] = [244, 384].
        //    line 1 (narrower line, no hanging): vis=80, adv=80, offset_x = 304 -> [304, 384].
        //    Single-line RTL with hanging space alone also proves tx1 reaches 384 (not 376) and
        //    tx0 starts at 244 (not 236).
        let wrapped_rtl = LaidOutListItem {
            depth: 0,
            marker: LaidOutListMarker::Square {
                rect: Rect::new(pt(300.0), pt(4.0), pt(4.0), pt(4.0)).unwrap(),
            },
            text_origin: Point {
                x: pt(16.0),
                y: Pt::ZERO,
            },
            paragraph: make_paragraph(
                140.0,
                28.0,
                true,
                vec![
                    make_line(0.0, 14.0, 236.0, 148.0, 140.0),
                    make_line(14.0, 14.0, 304.0, 80.0, 80.0),
                ],
            ),
        };
        let rtl_rect = list_item_page_rect(origin, leading, &wrapped_rtl);
        assert_eq!(rtl_rect.x(), pt(270.0));
        assert_eq!(rtl_rect.width(), pt(140.0));
        assert_eq!(rtl_rect.right(), Some(pt(410.0)));
        assert_eq!(rtl_rect.height(), pt(28.0));

        let single_hanging_rtl = LaidOutListItem {
            depth: 0,
            marker: LaidOutListMarker::Square {
                rect: Rect::new(pt(300.0), pt(4.0), pt(4.0), pt(4.0)).unwrap(),
            },
            text_origin: Point {
                x: pt(16.0),
                y: Pt::ZERO,
            },
            paragraph: make_paragraph(
                140.0,
                14.0,
                true,
                vec![make_line(0.0, 14.0, 236.0, 148.0, 140.0)],
            ),
        };
        let single_rtl_rect = list_item_page_rect(origin, leading, &single_hanging_rtl);
        assert_eq!(single_rtl_rect.x(), pt(270.0));
        assert_eq!(single_rtl_rect.width(), pt(140.0));
        assert_eq!(single_rtl_rect.right(), Some(pt(410.0)));

        // 4. Empty paragraph and whitespace-only paragraph preserve (0.0, paragraph.width) fallback.
        let empty_item = LaidOutListItem {
            depth: 0,
            marker: LaidOutListMarker::Square {
                rect: Rect::new(Pt::ZERO, pt(4.0), pt(4.0), pt(4.0)).unwrap(),
            },
            text_origin: Point {
                x: pt(16.0),
                y: Pt::ZERO,
            },
            paragraph: ShapedParagraph::empty(),
        };
        let empty_rect = list_item_page_rect(origin, leading, &empty_item);
        assert_eq!(empty_rect.x(), pt(10.0));
        assert_eq!(empty_rect.y(), pt(20.0));
        assert_eq!(empty_rect.width(), pt(16.0));
        assert_eq!(empty_rect.height(), leading);

        let blank_item = LaidOutListItem {
            depth: 0,
            marker: LaidOutListMarker::Square {
                rect: Rect::new(Pt::ZERO, pt(4.0), pt(4.0), pt(4.0)).unwrap(),
            },
            text_origin: Point {
                x: pt(16.0),
                y: Pt::ZERO,
            },
            paragraph: make_paragraph(
                24.0,
                14.0,
                false,
                vec![make_line(0.0, 14.0, 80.0, 10.0, 0.0)],
            ),
        };
        let blank_rect = list_item_page_rect(origin, leading, &blank_item);
        // No positive visible_advance line -> fallback to (0.0, paragraph.width=24) -> [16, 40].
        assert_eq!(blank_rect.x(), pt(10.0));
        assert_eq!(blank_rect.width(), pt(40.0));
        assert_eq!(blank_rect.height(), pt(14.0));

        // 5. Overflowing coordinates saturate to Pt::MAX instead of collapsing to 0.0.
        let overflow_origin = Point {
            x: pt(2.0e38),
            y: pt(2.0e38),
        };
        let overflow_item = LaidOutListItem {
            depth: 0,
            marker: LaidOutListMarker::Square {
                rect: Rect::new(pt(2.0e38), pt(2.0e38), pt(4.0), pt(4.0)).unwrap(),
            },
            text_origin: Point {
                x: pt(2.0e38),
                y: pt(2.0e38),
            },
            paragraph: make_paragraph(
                2.0e38,
                2.0e38,
                false,
                vec![make_line(0.0, 2.0e38, 0.0, 2.0e38, 2.0e38)],
            ),
        };
        let overflow_rect = list_item_page_rect(overflow_origin, leading, &overflow_item);
        assert_eq!(overflow_rect.x(), Pt::MAX);
        assert_eq!(overflow_rect.y(), Pt::MAX);
        assert_eq!(overflow_rect.width(), pt(2.0e38));
        assert_eq!(overflow_rect.height(), pt(2.0e38));
    }

    #[test]
    fn debug_pdf_options_serde_round_trip_defaults_and_rejects_unknown_fields() {
        let default_from_empty: DebugPdfOptions = serde_json::from_str("{}").unwrap();
        assert_eq!(default_from_empty, DebugPdfOptions::default());
        assert_eq!(default_from_empty.pages, None);
        assert_eq!(default_from_empty.wrappers, WrapperDisplay::Collapsed);
        assert_eq!(
            serde_json::to_value(&default_from_empty).unwrap(),
            json!({ "wrappers": "collapsed" })
        );

        let full_json = r#"{"pages":[1,"summary"],"wrappers":"expanded"}"#;
        let parsed: DebugPdfOptions = serde_json::from_str(full_json).unwrap();
        assert_eq!(
            parsed,
            DebugPdfOptions {
                pages: Some(vec![
                    PageSelector::Number(NonZeroU32::new(1).unwrap()),
                    PageSelector::Id("summary".to_owned()),
                ]),
                wrappers: WrapperDisplay::Expanded,
            }
        );
        assert_eq!(
            serde_json::to_value(&parsed).unwrap(),
            json!({
                "pages": [1, "summary"],
                "wrappers": "expanded"
            })
        );

        // `deny_unknown_fields` must reject unknown keys.
        assert!(serde_json::from_str::<DebugPdfOptions>(r#"{"unknown":true}"#).is_err());
        assert!(serde_json::from_str::<DebugPdfOptions>(r#"{"showSlack":true}"#).is_err());
        // Zero page selector is rejected via NonZeroU32.
        assert!(serde_json::from_str::<DebugPdfOptions>(r#"{"pages":[0]}"#).is_err());
        // Invalid wrapper mode is rejected.
        assert!(serde_json::from_str::<DebugPdfOptions>(r#"{"wrappers":"all"}"#).is_err());
    }
}
