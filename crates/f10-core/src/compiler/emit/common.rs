//! Shared backend-neutral Pass 4 emission helpers reused by PDF and PPTX emitters.

use crate::compiler::bind::table::BoundTable;
use crate::compiler::bind::{BoundDocument, BoundFill, BoundGradientStop, BoundListItem};
use crate::compiler::ingest::ValidatedGradientPoint;
use crate::compiler::layout::LaidOutDocument;
use crate::compiler::layout::table::LaidOutTable;
use crate::error::{EmitTarget, F10Error};
use crate::fonts::FontSet;
use crate::id::NodeId;
use crate::spec::{PageId, Rgba};
use crate::text::TextShaper;

/// Lazily initialized or borrowed `TextShaper` shared across chart emission passes.
pub(super) enum SharedTextShaper<'f, 'b> {
    Borrowed(&'b TextShaper<'f>),
    Lazy(&'b mut Option<TextShaper<'f>>),
}

impl<'f> SharedTextShaper<'f, '_> {
    pub(super) fn get_or_init(&mut self, fonts: &'f FontSet) -> &TextShaper<'f> {
        match self {
            Self::Borrowed(shaper) => shaper,
            Self::Lazy(slot) => slot.get_or_insert_with(|| TextShaper::new(fonts)),
        }
    }

    #[cfg(feature = "pptx")]
    pub(super) fn reborrow(&mut self) -> SharedTextShaper<'f, '_> {
        match self {
            Self::Borrowed(shaper) => SharedTextShaper::Borrowed(shaper),
            Self::Lazy(slot) => SharedTextShaper::Lazy(slot),
        }
    }
}

/// Normalized fill classification shared across PDF and PPTX backends.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum ClassifiedFill<'a> {
    None,
    Solid(Rgba),
    LinearGradient {
        start: ValidatedGradientPoint,
        end: ValidatedGradientPoint,
        stops: &'a [BoundGradientStop],
    },
}

/// Constructs a backend-specific emission failure error for `target`.
pub(super) fn emit_failed(target: EmitTarget, reason: String) -> F10Error {
    match target {
        EmitTarget::Pdf => F10Error::PdfEmitFailed { reason },
        EmitTarget::Pptx => F10Error::PptxEmitFailed { reason },
    }
}

/// Clamps corner radius to `0..=min(width, height) / 2` (returning `0` on invalid/non-positive inputs).
pub(super) fn clamp_radius(radius: f32, width: f32, height: f32) -> f32 {
    if !radius.is_finite() || radius <= 0.0 || width <= 0.0 || height <= 0.0 {
        return 0.0;
    }
    radius.min(width.min(height) * 0.5)
}

/// Returns `true` when a uniform border-box inset stroke collapses the interior to empty (`weight >= min(w, h)`).
pub(super) fn is_degenerate_uniform_stroke(weight: f32, width: f32, height: f32) -> bool {
    let iw = width - weight;
    let ih = height - weight;
    weight >= width || weight >= height || iw <= 0.0 || ih <= 0.0
}

/// Classifies a `BoundFill` for a rectangle of size `(width, height)`, collapsing empty, 1-stop,
/// and zero-length gradients identically across backends.
pub(super) fn classify_fill<'a>(
    fill: &'a BoundFill,
    width: f32,
    height: f32,
) -> ClassifiedFill<'a> {
    match fill {
        BoundFill::Solid(rgba) => ClassifiedFill::Solid(*rgba),
        BoundFill::LinearGradient { start, end, stops } => match stops.as_slice() {
            [] => ClassifiedFill::None,
            [single] => ClassifiedFill::Solid(single.color),
            _ => {
                let dx = (end.x - start.x) * width;
                let dy = (end.y - start.y) * height;
                if !dx.is_finite() || !dy.is_finite() {
                    return ClassifiedFill::None;
                }
                if dx == 0.0 && dy == 0.0 {
                    return stops.last().map_or(ClassifiedFill::None, |stop| {
                        ClassifiedFill::Solid(stop.color)
                    });
                }
                ClassifiedFill::LinearGradient {
                    start: *start,
                    end: *end,
                    stops,
                }
            }
        },
    }
}

/// Flattens a recursive `BoundListItem` tree into DFS pre-order matching `LaidOutList.items`.
pub(super) fn collect_bound_list_items<'a>(
    items: &'a [BoundListItem],
    out: &mut Vec<&'a BoundListItem>,
) {
    for item in items {
        out.push(item);
        collect_bound_list_items(&item.children, out);
    }
}

/// Validates that an internal `#pageId` link points to an in-bounds page carrying the matching `PageId`.
pub(super) fn validate_internal_link_target(
    doc: &BoundDocument,
    target_id: &PageId,
    target_page_index: usize,
    target: EmitTarget,
) -> Result<(), F10Error> {
    let Some(target_page) = doc.pages.get(target_page_index) else {
        return Err(emit_failed(
            target,
            format!(
                "internal link target `#{}` references out-of-range page index {} for {} pages",
                target_id.as_str(),
                target_page_index,
                doc.pages.len()
            ),
        ));
    };
    if target_page.id.as_ref() != Some(target_id) {
        return Err(emit_failed(
            target,
            format!(
                "internal link target `#{}` does not match page {} id {:?}",
                target_id.as_str(),
                target_page_index + 1,
                target_page.id.as_ref().map(PageId::as_str)
            ),
        ));
    }
    Ok(())
}

/// Validates that a document has at least one page and matching bound/laid-out page counts.
pub(super) fn validate_document_pages(
    doc: &BoundDocument,
    layout: &LaidOutDocument,
    target: EmitTarget,
) -> Result<(), F10Error> {
    if doc.pages.is_empty() {
        return Err(emit_failed(
            target,
            format!("cannot emit {target} with zero pages"),
        ));
    }
    if doc.pages.len() != layout.pages.len() {
        return Err(emit_failed(
            target,
            format!(
                "bound page count ({}) does not match laid-out page count ({})",
                doc.pages.len(),
                layout.pages.len()
            ),
        ));
    }
    Ok(())
}

/// Validates 1:1 row and per-row cell count parity between `BoundTable` and `LaidOutTable`.
pub(super) fn validate_table_shape(
    node_id: NodeId,
    bound_table: &BoundTable,
    laid_out_table: &LaidOutTable,
    target: EmitTarget,
) -> Result<(), F10Error> {
    if bound_table.rows.len() != laid_out_table.rows.len() {
        return Err(emit_failed(
            target,
            format!(
                "table row count mismatch for node {node_id}: bound has {} rows, layout has {}",
                bound_table.rows.len(),
                laid_out_table.rows.len()
            ),
        ));
    }
    for (row_idx, (bound_row, laid_out_row)) in bound_table
        .rows
        .iter()
        .zip(&laid_out_table.rows)
        .enumerate()
    {
        if bound_row.cells.len() != laid_out_row.cells.len() {
            return Err(emit_failed(
                target,
                format!(
                    "table row {row_idx} cell count mismatch for node {node_id}: bound has {} cells, layout has {}",
                    bound_row.cells.len(),
                    laid_out_row.cells.len()
                ),
            ));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use crate::compiler::bind::{BoundFill, BoundGradientStop, BoundListItem};
    use crate::compiler::emit::common::{
        ClassifiedFill, clamp_radius, classify_fill, collect_bound_list_items, emit_failed,
        is_degenerate_uniform_stroke,
    };
    use crate::compiler::ingest::ValidatedGradientPoint;
    use crate::error::{EmitTarget, ErrorCode};
    use crate::spec::Rgba;

    const RED: Rgba = Rgba {
        r: 255,
        g: 0,
        b: 0,
        a: 255,
    };
    const BLUE: Rgba = Rgba {
        r: 0,
        g: 0,
        b: 255,
        a: 255,
    };

    #[test]
    fn clamp_radius_handles_non_positive_non_finite_and_oversized_radii() {
        assert_eq!(clamp_radius(0.0, 100.0, 40.0), 0.0);
        assert_eq!(clamp_radius(-4.0, 100.0, 40.0), 0.0);
        assert_eq!(clamp_radius(f32::NAN, 100.0, 40.0), 0.0);
        assert_eq!(clamp_radius(f32::INFINITY, 100.0, 40.0), 0.0);
        assert_eq!(clamp_radius(10.0, 0.0, 40.0), 0.0);
        assert_eq!(clamp_radius(10.0, 100.0, 0.0), 0.0);
        assert_eq!(clamp_radius(8.0, 100.0, 40.0), 8.0);
        assert_eq!(clamp_radius(50.0, 100.0, 40.0), 20.0);
    }

    #[test]
    fn degenerate_uniform_stroke_matches_interior_collapse_boundary() {
        assert!(!is_degenerate_uniform_stroke(1.0, 10.0, 10.0));
        assert!(!is_degenerate_uniform_stroke(9.5, 10.0, 10.0));
        assert!(is_degenerate_uniform_stroke(10.0, 10.0, 20.0));
        assert!(is_degenerate_uniform_stroke(12.0, 20.0, 10.0));
        assert!(is_degenerate_uniform_stroke(1.0, 0.0, 10.0));
    }

    #[test]
    fn classify_fill_collapses_empty_single_stop_and_zero_length_gradients() {
        assert_eq!(
            classify_fill(&BoundFill::Solid(RED), 100.0, 50.0),
            ClassifiedFill::Solid(RED)
        );

        let empty_grad = BoundFill::LinearGradient {
            start: ValidatedGradientPoint { x: 0.0, y: 0.0 },
            end: ValidatedGradientPoint { x: 1.0, y: 0.0 },
            stops: Vec::new(),
        };
        assert_eq!(
            classify_fill(&empty_grad, 100.0, 50.0),
            ClassifiedFill::None
        );

        let single_grad = BoundFill::LinearGradient {
            start: ValidatedGradientPoint { x: 0.0, y: 0.0 },
            end: ValidatedGradientPoint { x: 1.0, y: 0.0 },
            stops: vec![BoundGradientStop {
                offset: 0.0,
                color: RED,
            }],
        };
        assert_eq!(
            classify_fill(&single_grad, 100.0, 50.0),
            ClassifiedFill::Solid(RED)
        );

        let zero_len_grad = BoundFill::LinearGradient {
            start: ValidatedGradientPoint { x: 0.5, y: 0.5 },
            end: ValidatedGradientPoint { x: 0.5, y: 0.5 },
            stops: vec![
                BoundGradientStop {
                    offset: 0.0,
                    color: RED,
                },
                BoundGradientStop {
                    offset: 1.0,
                    color: BLUE,
                },
            ],
        };
        assert_eq!(
            classify_fill(&zero_len_grad, 100.0, 50.0),
            ClassifiedFill::Solid(BLUE)
        );

        let multi_grad = BoundFill::LinearGradient {
            start: ValidatedGradientPoint { x: 0.0, y: 0.0 },
            end: ValidatedGradientPoint { x: 1.0, y: 1.0 },
            stops: vec![
                BoundGradientStop {
                    offset: 0.0,
                    color: RED,
                },
                BoundGradientStop {
                    offset: 1.0,
                    color: BLUE,
                },
            ],
        };
        assert!(matches!(
            classify_fill(&multi_grad, 100.0, 50.0),
            ClassifiedFill::LinearGradient { stops, .. } if stops.len() == 2
        ));
    }

    #[test]
    fn collect_bound_list_items_preserves_dfs_preorder() {
        let leaf = |n: usize| BoundListItem {
            runs: Vec::new(),
            links: Vec::new(),
            children: (0..n)
                .map(|_| BoundListItem {
                    runs: Vec::new(),
                    links: Vec::new(),
                    children: Vec::new(),
                })
                .collect(),
        };
        let tree = vec![leaf(2), leaf(0), leaf(1)];
        let mut flat = Vec::new();
        collect_bound_list_items(&tree, &mut flat);
        assert_eq!(flat.len(), 6);
        assert!(std::ptr::eq(flat[0], &tree[0]));
        assert!(std::ptr::eq(flat[1], &tree[0].children[0]));
        assert!(std::ptr::eq(flat[2], &tree[0].children[1]));
        assert!(std::ptr::eq(flat[3], &tree[1]));
        assert!(std::ptr::eq(flat[4], &tree[2]));
        assert!(std::ptr::eq(flat[5], &tree[2].children[0]));
    }

    #[test]
    fn emit_failed_dispatches_by_target() {
        let pdf = emit_failed(EmitTarget::Pdf, "boom".to_owned());
        assert_eq!(pdf.code(), ErrorCode::PdfEmitFailed);
        assert!(pdf.to_string().contains("PDF emission failed: boom"));

        let pptx = emit_failed(EmitTarget::Pptx, "boom".to_owned());
        assert_eq!(pptx.code(), ErrorCode::PptxEmitFailed);
        assert!(pptx.to_string().contains("PPTX emission failed: boom"));
    }
}
