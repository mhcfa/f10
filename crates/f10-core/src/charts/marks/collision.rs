//! Unified chart label and callout collision diagnostic reporting.

use crate::charts::marks::OverlayMarksOutcome;
use crate::charts::marks::common::PlotCanvas;
use crate::charts::marks::geom::Aabb;
use crate::charts::scene::ChartDiagnostic;
use crate::diagnostic::{DiagnosticCode, Severity};
use crate::geometry::Rect;

/// Shared collision detector covering primary labels, inline mark labels, legends, axis labels,
/// viewport bounds, and callout residual overlaps / viewport exits.
pub(super) fn detect_chart_label_collisions(
    canvas: &PlotCanvas<'_>,
    message_prefix: &str,
    primary_label_boxes: &[Rect],
    marks_outcome: &OverlayMarksOutcome,
) -> Option<ChartDiagnostic> {
    let viewport_aabb = Aabb::from_viewport(canvas.resolved_viewport.viewport);
    let legend_card_aabb = canvas.legend_card_box.map(Aabb::from_rect);
    let ext_aabbs: Vec<Aabb> = canvas
        .external_legend_boxes
        .iter()
        .copied()
        .map(Aabb::from_rect)
        .collect();
    let frame_aabbs: Vec<Aabb> = canvas
        .frame_label_boxes
        .iter()
        .copied()
        .map(Aabb::from_rect)
        .collect();

    let label_aabbs: Vec<Aabb> = primary_label_boxes
        .iter()
        .chain(marks_outcome.mark_label_boxes.iter())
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
    if marks_outcome.primary_overlay_marker_overlap_count > 0 {
        let n = marks_outcome.primary_overlay_marker_overlap_count;
        let unit = if n == 1 { "label" } else { "labels" };
        reasons.push(format!("{n} {unit} overlapping lineOverlay markers"));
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
    if marks_outcome.callout_leader_or_anchor_overlap_count > 0 {
        let n = marks_outcome.callout_leader_or_anchor_overlap_count;
        let unit = if n == 1 { "callout" } else { "callouts" };
        reasons.push(format!(
            "{n} {unit} with leader or anchor overlapping labels"
        ));
    }
    if let (Some(primary_box), Some(secondary_box)) = (
        canvas.primary_axis_label_box,
        canvas.secondary_axis_label_box,
    ) && Aabb::from_rect(primary_box).overlaps(Aabb::from_rect(secondary_box))
    {
        reasons.push("primary and secondary axis labels overlap".to_owned());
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

#[cfg(test)]
mod tests {
    use super::detect_chart_label_collisions;
    use crate::charts::cartesian::{
        CartesianFrameSpec, ChartOrientation, render_cartesian_frame_with,
    };
    use crate::charts::marks::OverlayMarksOutcome;
    use crate::charts::scene::ChartViewport;
    use crate::charts::tests::{bundled_latin_fonts, pt, sample_theme};
    use crate::diagnostic::{DiagnosticCode, Severity};
    use crate::geometry::Pt;
    use crate::spec::ValueDomainMode;
    use crate::text::TextShaper;

    #[test]
    fn reports_singular_and_plural_axis_label_overlaps() {
        let fonts = bundled_latin_fonts();
        let shaper = TextShaper::new(&fonts);
        let theme = sample_theme();
        let vp = ChartViewport::new(pt(360.0), pt(220.0)).unwrap();
        let frame_spec = CartesianFrameSpec {
            orientation: ChartOrientation::Vertical,
            categories: vec!["Q1".to_owned(), "Q2".to_owned()],
            domain_values: vec![0.0, 100.0],
            extra_domain_values: Vec::new(),
            domain_mode: ValueDomainMode::ZeroAnchored,
            explicit_lim: Some((0.0, 100.0)),
            band_padding: 0.3,
            axis_label: None,
            value_fmt: None,
            secondary_axis: None,
            forecast_start: None,
            forecast_tick_color: None,
            legend_entries: Vec::new(),
            legend_loc: None,
            legend_ncol: None,
            top_pad: Pt::ZERO,
            bottom_pad: Pt::ZERO,
            right_pad: Pt::ZERO,
            left_pad: Pt::ZERO,
        };
        let empty = OverlayMarksOutcome::default();
        render_cartesian_frame_with(&frame_spec, vp, &theme, &shaper, |ctx| {
            assert!(
                ctx.frame_label_boxes.len() >= 2,
                "expected at least 2 frame axis label boxes"
            );
            let first = ctx.frame_label_boxes[0];
            let second = ctx.frame_label_boxes[1];
            let canvas = super::PlotCanvas::from_cartesian(ctx);
            let diag_one =
                detect_chart_label_collisions(&canvas, "bar labels overlap", &[first], &empty)
                    .expect("expected axis-label overlap diagnostic for 1 label");
            assert_eq!(diag_one.code, DiagnosticCode::ChartLabelCollision);
            assert_eq!(diag_one.severity, Severity::Error);
            assert_eq!(
                diag_one.message,
                "bar labels overlap (1 label overlapping axis labels)"
            );

            let diag_two = detect_chart_label_collisions(
                &canvas,
                "bar labels overlap",
                &[first, second],
                &empty,
            )
            .expect("expected axis-label overlap diagnostic for 2 labels");
            assert_eq!(
                diag_two.message,
                "bar labels overlap (2 labels overlapping axis labels)"
            );

            let one_leader = OverlayMarksOutcome {
                callout_leader_or_anchor_overlap_count: 1,
                ..OverlayMarksOutcome::default()
            };
            let diag_leader_one =
                detect_chart_label_collisions(&canvas, "chart labels overlap", &[], &one_leader)
                    .expect("expected diagnostic for 1 callout leader/anchor overlap");
            assert_eq!(diag_leader_one.code, DiagnosticCode::ChartLabelCollision);
            assert_eq!(diag_leader_one.severity, Severity::Error);
            assert_eq!(
                diag_leader_one.message,
                "chart labels overlap (1 callout with leader or anchor overlapping labels)"
            );

            let two_leaders = OverlayMarksOutcome {
                callout_leader_or_anchor_overlap_count: 2,
                ..OverlayMarksOutcome::default()
            };
            let diag_leader_two =
                detect_chart_label_collisions(&canvas, "chart labels overlap", &[], &two_leaders)
                    .expect("expected diagnostic for 2 callout leader/anchor overlaps");
            assert_eq!(
                diag_leader_two.message,
                "chart labels overlap (2 callouts with leader or anchor overlapping labels)"
            );
            Ok(())
        })
        .unwrap();
    }
}
