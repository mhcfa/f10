//! Shared Pass 4 inspection helpers (`PageSelector`, `WrapperDisplay`, `DebugPdfOptions`,
//! wrapper collapsing, slack/overflow deltas, and canonical formatting).
//!
//! Sits upstream of both `emit` and `compiled` (`ingest` -> `bind` -> `layout` -> `inspect` -> `emit` -> `compiled`)
//! so `to_markdown("layout")` and `emit_debug_pdf()` share one source of truth.

use std::collections::BTreeSet;
use std::num::NonZeroU32;

use indexmap::IndexSet;
use serde::{Deserialize, Serialize};

use crate::compiler::bind::{BoundBox, BoundDocument, BoundIndexedNode, BoundNode};
use crate::compiler::layout::{LaidOutDocument, LaidOutGrid, LaidOutNode, LaidOutNodeKind};
use crate::diagnostic::{Diagnostic, DiagnosticCode, Severity};
use crate::error::F10Error;
use crate::geometry::{Pt, Rect, Size};
use crate::id::NodeId;

pub(crate) const SLACK_THRESHOLD_PT: f64 = 0.1;
pub(crate) const OVERFLOW_THRESHOLD_PT: f64 = 0.05;
const MAX_EXACT_TENTHS_F64: f64 = 9_007_199_254_740_992.0;

const _: fn() = || {
    fn assert_send_sync<T: Send + Sync>() {}
    assert_send_sync::<WrapperDisplay>();
    assert_send_sync::<PageSelector>();
    assert_send_sync::<DebugPdfOptions>();
};

/// Controls whether unlabeled single-child diagnostic-free wrapper `box`es collapse in layout inspection and debug X-Ray PDFs.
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

/// Resolves optional `PageSelector` allowlist into deduplicated 0-based ascending physical page indices.
pub(crate) fn resolve_selected_pages(
    doc: &BoundDocument,
    selectors: Option<&[PageSelector]>,
) -> Result<SelectedPages, F10Error> {
    let Some(selectors) = selectors else {
        return Ok(SelectedPages::All);
    };

    let page_count = doc.pages.len();
    let mut selected = BTreeSet::new();
    for selector in selectors {
        match selector {
            PageSelector::Number(num) => {
                let idx = usize::try_from(num.get())
                    .ok()
                    .and_then(|n| n.checked_sub(1));
                if let Some(i) = idx
                    && i < page_count
                {
                    selected.insert(i);
                } else {
                    let unit = if page_count == 1 { "page" } else { "pages" };
                    return Err(F10Error::InvalidPageSelector {
                        selector: num.to_string(),
                        reason: format!(
                            "page {num} is out of range for document with {page_count} {unit}"
                        ),
                    });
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
                selected.insert(idx);
            }
        }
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

/// Transitively collapses unlabeled single-child diagnostic-free wrapper `box`es when `WrapperDisplay::Collapsed` is active.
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
            WrapperDisplay::Collapsed => bound_node.label.is_none() && !has_diags,
            WrapperDisplay::Expanded => false,
        };

        if can_collapse
            && steps < max_steps
            && let BoundNode::Box(bound_box) = &bound_node.kind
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

pub(crate) fn format_pt(value: Pt) -> String {
    format_pt_f64(f64::from(value.get()))
}

pub(crate) fn format_pt_f64(value: f64) -> String {
    if !value.is_finite() {
        return "0".to_owned();
    }
    let scaled = (value * 10.0).round();
    if !scaled.is_finite() {
        let rounded = value.round();
        let normalized = if rounded == 0.0 { 0.0 } else { rounded };
        return format!("{normalized:.0}");
    }
    if scaled == 0.0 {
        return "0".to_owned();
    }
    if scaled.abs() <= MAX_EXACT_TENTHS_F64 {
        let tenths = scaled as i64;
        let abs = tenths.unsigned_abs();
        let whole = abs / 10;
        let frac = abs % 10;
        let sign = if tenths < 0 { "-" } else { "" };
        if frac == 0 {
            format!("{sign}{whole}")
        } else {
            format!("{sign}{whole}.{frac}")
        }
    } else {
        let rounded = value.round();
        let normalized = if rounded == 0.0 { 0.0 } else { rounded };
        format!("{normalized:.0}")
    }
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

pub(crate) const fn severity_str(severity: Severity) -> &'static str {
    match severity {
        Severity::Error => "error",
        Severity::Warning => "warning",
    }
}

pub(crate) const fn diagnostic_code_str(code: DiagnosticCode) -> &'static str {
    match code {
        DiagnosticCode::Overflow => "OVERFLOW",
        DiagnosticCode::UnboundedSize => "UNBOUNDED_SIZE",
        DiagnosticCode::GridCollision => "GRID_COLLISION",
        DiagnosticCode::GridOutOfBounds => "GRID_OUT_OF_BOUNDS",
        DiagnosticCode::MissingGlyph => "MISSING_GLYPH",
        DiagnosticCode::ChartTooSmall => "CHART_TOO_SMALL",
        DiagnosticCode::ChartLabelCollision => "CHART_LABEL_COLLISION",
    }
}

pub(crate) const fn bound_node_kind_str(kind: &BoundNode) -> &'static str {
    match kind {
        BoundNode::Box(_) => "box",
        BoundNode::Stack(_) => "stack",
        BoundNode::Row(_) => "row",
        BoundNode::Grid(_) => "grid",
        BoundNode::Layer(_) => "layer",
        BoundNode::Text(_) => "text",
        BoundNode::List(_) => "list",
        BoundNode::Table(_) => "table",
        BoundNode::Image(_) => "image",
        BoundNode::Rule(_) => "rule",
    }
}

pub(crate) const fn laid_out_box_inner_rect(kind: &LaidOutNodeKind) -> Option<Rect> {
    match kind {
        LaidOutNodeKind::Box { inner_rect } => Some(*inner_rect),
        LaidOutNodeKind::Stack
        | LaidOutNodeKind::Row
        | LaidOutNodeKind::Grid(_)
        | LaidOutNodeKind::Layer
        | LaidOutNodeKind::Text(_)
        | LaidOutNodeKind::List(_)
        | LaidOutNodeKind::Table(_)
        | LaidOutNodeKind::Image { .. }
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
        | LaidOutNodeKind::Text(_)
        | LaidOutNodeKind::List(_)
        | LaidOutNodeKind::Table(_)
        | LaidOutNodeKind::Image { .. }
        | LaidOutNodeKind::Rule => None,
    }
}

#[cfg(test)]
mod tests {
    use std::num::NonZeroU32;

    use serde_json::json;

    use crate::compiler::inspect::{DebugPdfOptions, PageSelector, WrapperDisplay};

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
