//! Unified chart label and callout collision diagnostic reporting.

use crate::charts::marks::OverlayMarksOutcome;
use crate::charts::marks::bar_label::PrimaryBarLabelHost;
use crate::charts::marks::common::PlotCanvas;
use crate::charts::marks::geom::Aabb;
use crate::charts::scene::ChartDiagnostic;
use crate::diagnostic::{DiagnosticCode, Severity};
use crate::geometry::Rect;

/// Primary bar-label host metadata paired with base series rects (`SeriesObstacles::rects`,
/// including `footballField` midpoint diamonds), supplied only by bar-family presets to detect
/// value/total labels overlapping non-host bar/series geometry.
#[derive(Clone, Copy)]
pub(super) struct BarLabelCollisionContext<'a> {
    pub(super) hosts: &'a [PrimaryBarLabelHost],
    pub(super) bar_rects: &'a [Aabb],
}

/// Shared collision detector covering primary labels, inline mark labels, legends, axis labels,
/// non-host bar geometry, viewport bounds, and callout residual overlaps / viewport exits.
pub(super) fn detect_chart_label_collisions(
    canvas: &PlotCanvas<'_>,
    message_prefix: &str,
    primary_label_boxes: impl ExactSizeIterator<Item = Rect> + Clone,
    bar_collision_ctx: Option<BarLabelCollisionContext<'_>>,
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
        .clone()
        .chain(marks_outcome.mark_label_boxes.iter().copied())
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

    let bar_overlaps = bar_collision_ctx.map_or(0, |bar_ctx| {
        primary_label_boxes
            .enumerate()
            .filter(|&(label_idx, raw_rect)| {
                let own = bar_ctx
                    .hosts
                    .get(label_idx)
                    .copied()
                    .map(PrimaryBarLabelHost::own_rects)
                    .unwrap_or_default();
                own.overlaps_non_host_bar(Aabb::from_rect(raw_rect), bar_ctx.bar_rects)
            })
            .count()
    });

    let out_of_bounds = label_aabbs
        .iter()
        .filter(|&&lb| lb.exceeds(viewport_aabb))
        .count();

    let legend_card_out_of_bounds =
        legend_card_aabb.is_some_and(|card| card.exceeds(viewport_aabb));
    let ext_legend_out_of_bounds = ext_aabbs
        .iter()
        .filter(|&&entry_box| entry_box.exceeds(viewport_aabb))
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
    if bar_overlaps > 0 {
        let unit = if bar_overlaps == 1 { "label" } else { "labels" };
        reasons.push(format!("{bar_overlaps} {unit} overlapping bars"));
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
    if legend_card_out_of_bounds {
        reasons.push("legend card outside chart bounds".to_owned());
    }
    if ext_legend_out_of_bounds > 0 {
        let unit = if ext_legend_out_of_bounds == 1 {
            "legend entry"
        } else {
            "legend entries"
        };
        reasons.push(format!(
            "{ext_legend_out_of_bounds} {unit} outside chart bounds"
        ));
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
            let diag_one = detect_chart_label_collisions(
                &canvas,
                "bar labels overlap",
                [first].into_iter(),
                None,
                &empty,
            )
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
                [first, second].into_iter(),
                None,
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
            let diag_leader_one = detect_chart_label_collisions(
                &canvas,
                "chart labels overlap",
                std::iter::empty(),
                None,
                &one_leader,
            )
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
            let diag_leader_two = detect_chart_label_collisions(
                &canvas,
                "chart labels overlap",
                std::iter::empty(),
                None,
                &two_leaders,
            )
            .expect("expected diagnostic for 2 callout leader/anchor overlaps");
            assert_eq!(
                diag_leader_two.message,
                "chart labels overlap (2 callouts with leader or anchor overlapping labels)"
            );

            // Bar-overlap checks: singular, plural, multi-bar single-label dedup, own-bar exclusion
            // (both Relocatable and FixedInside), and non-bar `None` context bypass.
            use super::BarLabelCollisionContext;
            use crate::charts::bars::VerticalLabelPlacement;
            use crate::charts::marks::bar_label::{
                BarHostRect, BarLabelHost, BarLabelPlacement, BarObstacleSpan, PrimaryBarLabelHost,
            };
            use crate::charts::marks::geom::Aabb;
            use crate::charts::scene::TextBoxMetrics;
            use crate::geometry::Rect;

            let bar0 = Aabb::from_ltrb(100.0, 80.0, 120.0, 150.0);
            let bar1 = Aabb::from_ltrb(122.0, 40.0, 142.0, 150.0);
            let bar2 = Aabb::from_ltrb(144.0, 40.0, 164.0, 150.0);
            let bar_rects = [bar0, bar1, bar2];

            // Label sitting strictly inside its own bar0 (`own_rects = 0..1`) -> 0 collisions
            // for both `FixedInside` and `Relocatable` host variants.
            let inside_own = Rect::new(pt(102.0), pt(85.0), pt(16.0), pt(8.0)).unwrap();
            let fixed_hosts = [PrimaryBarLabelHost::FixedInside {
                own_rects: BarObstacleSpan::new(0, 1),
            }];
            let reloc_hosts = [PrimaryBarLabelHost::Relocatable(BarLabelHost {
                bar_rect: BarHostRect::Available(bar0),
                own_rects: BarObstacleSpan::new(0, 1),
                bar_color: theme.actual_color,
                placement: BarLabelPlacement::Vertical {
                    placement: VerticalLabelPlacement::Above,
                    x: pt(110.0),
                },
                metrics: TextBoxMetrics {
                    width: pt(16.0),
                    ascent: pt(6.5),
                    descent: pt(1.5),
                    cap_height: pt(5.5),
                },
                color: theme.label_color,
            })];
            for hosts in [&fixed_hosts[..], &reloc_hosts[..]] {
                assert!(
                    detect_chart_label_collisions(
                        &canvas,
                        "chart value labels overlap",
                        [inside_own].into_iter(),
                        Some(BarLabelCollisionContext {
                            hosts,
                            bar_rects: &bar_rects,
                        }),
                        &empty,
                    )
                    .is_none(),
                    "label inside own excluded bar span must not emit bar collision"
                );
            }

            // One label overlapping BOTH bar1 and bar2 counts once ("1 label overlapping bars").
            let spans_two_bars = Rect::new(pt(130.0), pt(60.0), pt(25.0), pt(8.0)).unwrap();
            let diag_bar_one = detect_chart_label_collisions(
                &canvas,
                "chart value labels overlap",
                [spans_two_bars].into_iter(),
                Some(BarLabelCollisionContext {
                    hosts: &reloc_hosts,
                    bar_rects: &bar_rects,
                }),
                &empty,
            )
            .expect("expected singular bar-overlap diagnostic");
            assert_eq!(
                diag_bar_one.message,
                "chart value labels overlap (1 label overlapping bars)"
            );

            // Two labels overlapping non-host bars -> plural ("2 labels overlapping bars").
            let hits_bar1 = Rect::new(pt(115.0), pt(70.0), pt(15.0), pt(8.0)).unwrap();
            let hits_bar2 = Rect::new(pt(140.0), pt(90.0), pt(15.0), pt(8.0)).unwrap();
            let two_hosts = [
                PrimaryBarLabelHost::FixedInside {
                    own_rects: BarObstacleSpan::new(0, 1),
                },
                PrimaryBarLabelHost::FixedInside {
                    own_rects: BarObstacleSpan::new(1, 2),
                },
            ];
            let diag_bar_two = detect_chart_label_collisions(
                &canvas,
                "chart value labels overlap",
                [hits_bar1, hits_bar2].into_iter(),
                Some(BarLabelCollisionContext {
                    hosts: &two_hosts,
                    bar_rects: &bar_rects,
                }),
                &empty,
            )
            .expect("expected plural bar-overlap diagnostic");
            assert_eq!(
                diag_bar_two.message,
                "chart value labels overlap (2 labels overlapping bars)"
            );

            // Non-bar context (`None`) skips bar-overlap checking.
            assert!(
                detect_chart_label_collisions(
                    &canvas,
                    "chart labels overlap",
                    [spans_two_bars].into_iter(),
                    None,
                    &empty,
                )
                .is_none()
            );
            Ok(())
        })
        .unwrap();
    }

    #[test]
    fn reports_corner_and_external_legend_viewport_bounds_collisions() {
        let fonts = bundled_latin_fonts();
        let shaper = TextShaper::new(&fonts);
        let theme = sample_theme();
        let vp = ChartViewport::new(pt(180.0), pt(180.0)).unwrap();
        let empty = OverlayMarksOutcome::default();

        // 1. Wide `UpperRight` corner legend card clamped to `plot_box.x` overhangs `viewport.width`.
        let corner_spec = CartesianFrameSpec {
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
            legend_entries: vec![crate::charts::legend::LegendEntry {
                label: "Extremely Wide Consolidated Revenue Series Label".to_owned(),
                color: theme.actual_color,
                swatch: crate::charts::legend::LegendSwatch::Box,
            }],
            legend_loc: Some(crate::spec::ChartLegendLoc::UpperRight),
            legend_ncol: None,
            top_pad: Pt::ZERO,
            bottom_pad: Pt::ZERO,
            right_pad: Pt::ZERO,
            left_pad: Pt::ZERO,
        };
        render_cartesian_frame_with(&corner_spec, vp, &theme, &shaper, |ctx| {
            let card = ctx
                .legend_card_box
                .expect("expected UpperRight legend card");
            assert!(
                card.right().unwrap() > vp.width(),
                "expected UpperRight legend card right ({:?}) > viewport width ({:?})",
                card.right(),
                vp.width()
            );
            let canvas = super::PlotCanvas::from_cartesian(ctx);
            let diag = detect_chart_label_collisions(
                &canvas,
                "chart labels overlap",
                std::iter::empty(),
                None,
                &empty,
            )
            .expect("expected CHART_LABEL_COLLISION for overflowing corner legend card");
            assert_eq!(diag.code, DiagnosticCode::ChartLabelCollision);
            assert_eq!(diag.severity, Severity::Error);
            assert_eq!(
                diag.message,
                "chart labels overlap (legend card outside chart bounds)"
            );
            Ok(())
        })
        .unwrap();

        // 2. Single `Top` external legend entry overhanging `viewport.width` reports singular count.
        let external_one_spec = CartesianFrameSpec {
            legend_loc: Some(crate::spec::ChartLegendLoc::Top),
            legend_ncol: Some(std::num::NonZeroUsize::new(1).unwrap()),
            ..corner_spec.clone()
        };
        render_cartesian_frame_with(&external_one_spec, vp, &theme, &shaper, |ctx| {
            assert_eq!(ctx.external_legend_boxes.len(), 1);
            let canvas = super::PlotCanvas::from_cartesian(ctx);
            let diag = detect_chart_label_collisions(
                &canvas,
                "chart labels overlap",
                std::iter::empty(),
                None,
                &empty,
            )
            .expect("expected CHART_LABEL_COLLISION for overflowing external legend entry");
            assert_eq!(
                diag.message,
                "chart labels overlap (1 legend entry outside chart bounds)"
            );
            Ok(())
        })
        .unwrap();

        // 3. Two `Top` external legend entries overhanging `viewport.width` report plural count.
        let external_spec = CartesianFrameSpec {
            legend_entries: vec![
                crate::charts::legend::LegendEntry {
                    label: "Extremely Wide Consolidated Revenue Series Label Alpha".to_owned(),
                    color: theme.actual_color,
                    swatch: crate::charts::legend::LegendSwatch::Box,
                },
                crate::charts::legend::LegendEntry {
                    label: "Extremely Wide Consolidated Revenue Series Label Beta".to_owned(),
                    color: theme.forecast_color,
                    swatch: crate::charts::legend::LegendSwatch::Box,
                },
            ],
            legend_loc: Some(crate::spec::ChartLegendLoc::Top),
            legend_ncol: Some(std::num::NonZeroUsize::new(1).unwrap()),
            ..corner_spec
        };
        render_cartesian_frame_with(&external_spec, vp, &theme, &shaper, |ctx| {
            assert_eq!(ctx.external_legend_boxes.len(), 2);
            let canvas = super::PlotCanvas::from_cartesian(ctx);
            let diag = detect_chart_label_collisions(
                &canvas,
                "chart labels overlap",
                std::iter::empty(),
                None,
                &empty,
            )
            .expect("expected CHART_LABEL_COLLISION for overflowing external legend entries");
            assert_eq!(
                diag.message,
                "chart labels overlap (2 legend entries outside chart bounds)"
            );
            Ok(())
        })
        .unwrap();
    }
}
