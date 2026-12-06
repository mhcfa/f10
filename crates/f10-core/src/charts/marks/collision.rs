//! Unified chart label and callout collision diagnostic reporting.

use crate::charts::cartesian::CartesianPlotContext;
use crate::charts::marks::OverlayMarksOutcome;
use crate::charts::marks::geom::Aabb;
use crate::charts::scene::ChartDiagnostic;
use crate::diagnostic::{DiagnosticCode, Severity};
use crate::geometry::Rect;

/// Shared collision detector covering primary labels, reference-line labels, legends, axis labels,
/// viewport bounds, and callout residual overlaps / viewport exits.
pub(super) fn detect_chart_label_collisions(
    ctx: &CartesianPlotContext<'_>,
    message_prefix: &str,
    primary_label_boxes: &[Rect],
    marks_outcome: &OverlayMarksOutcome,
) -> Option<ChartDiagnostic> {
    let viewport_aabb = Aabb::from_viewport(ctx.resolved_viewport.viewport);
    let legend_card_aabb = ctx.legend_card_box.map(Aabb::from_rect);
    let ext_aabbs: Vec<Aabb> = ctx
        .external_legend_boxes
        .iter()
        .copied()
        .map(Aabb::from_rect)
        .collect();
    let frame_aabbs: Vec<Aabb> = ctx
        .frame_label_boxes
        .iter()
        .copied()
        .map(Aabb::from_rect)
        .collect();

    let label_aabbs: Vec<Aabb> = primary_label_boxes
        .iter()
        .chain(marks_outcome.ref_label_boxes.iter())
        .copied()
        .map(Aabb::from_rect)
        .collect();

    let mut label_pairs = 0_usize;
    for (idx, &left_box) in label_aabbs.iter().enumerate() {
        if let Some(rest) = label_aabbs.get(idx + 1..) {
            for &right_box in rest {
                if left_box.overlaps(right_box) {
                    label_pairs += 1;
                }
            }
        }
    }

    let legend_overlaps = label_aabbs
        .iter()
        .filter(|&&lb| {
            legend_card_aabb.is_some_and(|card| lb.overlaps(card))
                || ext_aabbs.iter().any(|&entry_box| lb.overlaps(entry_box))
        })
        .count();

    let axis_label_overlaps = label_aabbs
        .iter()
        .filter(|&&lb| frame_aabbs.iter().any(|&frame_box| lb.overlaps(frame_box)))
        .count();

    let out_of_bounds = label_aabbs
        .iter()
        .filter(|&&lb| lb.exceeds(viewport_aabb))
        .count();

    let mut reasons = Vec::new();
    if label_pairs > 0 {
        let unit = if label_pairs == 1 { "pair" } else { "pairs" };
        reasons.push(format!("{label_pairs} overlapping label {unit}"));
    }
    if legend_overlaps > 0 {
        let unit = if legend_overlaps == 1 {
            "label"
        } else {
            "labels"
        };
        reasons.push(format!("{legend_overlaps} {unit} overlapping legend"));
    }
    if axis_label_overlaps > 0 {
        let unit = if axis_label_overlaps == 1 {
            "label"
        } else {
            "labels"
        };
        reasons.push(format!(
            "{axis_label_overlaps} {unit} overlapping axis labels"
        ));
    }
    if out_of_bounds > 0 {
        let unit = if out_of_bounds == 1 {
            "label"
        } else {
            "labels"
        };
        reasons.push(format!("{out_of_bounds} {unit} outside chart bounds"));
    }
    if marks_outcome.callout_overlap_count > 0 {
        let n = marks_outcome.callout_overlap_count;
        let unit = if n == 1 { "callout" } else { "callouts" };
        reasons.push(format!("{n} {unit} with residual overlap"));
    }
    if marks_outcome.callout_out_of_bounds_count > 0 {
        let n = marks_outcome.callout_out_of_bounds_count;
        let unit = if n == 1 { "callout" } else { "callouts" };
        reasons.push(format!("{n} {unit} outside chart bounds"));
    }

    if reasons.is_empty() {
        return None;
    }

    Some(ChartDiagnostic {
        code: DiagnosticCode::ChartLabelCollision,
        severity: Severity::Error,
        message: format!("{message_prefix} ({})", reasons.join(", ")),
    })
}
