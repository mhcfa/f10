//! Unified chart label and callout collision diagnostic reporting.

use crate::charts::marks::OverlayMarksOutcome;
use crate::charts::marks::bar_label::PrimaryBarLabelHost;
use crate::charts::marks::common::PlotCanvas;
use crate::charts::marks::geom::Aabb;
use crate::charts::scene::{ChartDiagnostic, CollisionDetailList, quote_collision_text};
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
pub(super) fn detect_chart_label_collisions<'a>(
    canvas: &PlotCanvas<'_>,
    message_prefix: &str,
    primary_label_boxes: impl ExactSizeIterator<Item = (Rect, &'a str)> + Clone,
    bar_collision_ctx: Option<BarLabelCollisionContext<'_>>,
    marks_outcome: &OverlayMarksOutcome,
) -> Option<ChartDiagnostic> {
    let viewport_aabb = Aabb::from_viewport(canvas.resolved_viewport.viewport);
    let legend_card_aabb = canvas.legend_card_box.map(Aabb::from_rect);
    let ext_entries: Vec<(Aabb, &str)> = canvas
        .external_legend_boxes
        .iter()
        .map(|entry| (Aabb::from_rect(entry.rect), entry.label.as_str()))
        .collect();
    let frame_aabbs: Vec<Aabb> = canvas
        .frame_label_boxes
        .iter()
        .copied()
        .map(Aabb::from_rect)
        .collect();

    let labels: Vec<(Aabb, &str)> = primary_label_boxes
        .clone()
        .map(|(rect, text)| (Aabb::from_rect(rect), text))
        .chain(
            marks_outcome
                .mark_label_boxes
                .iter()
                .map(|entry| (Aabb::from_rect(entry.rect), entry.text.as_str())),
        )
        .collect();

    let mut label_pairs = CollisionDetailList::default();
    for (idx, &(left_box, left_text)) in labels.iter().enumerate() {
        if let Some(rest) = labels.get(idx + 1..) {
            for &(right_box, right_text) in rest {
                if left_box.overlaps(right_box) {
                    label_pairs.record(|| {
                        format!(
                            "{} vs {}",
                            quote_collision_text(left_text),
                            quote_collision_text(right_text)
                        )
                    });
                }
            }
        }
    }

    let mut legend_overlaps = CollisionDetailList::default();
    for &(lb, text) in &labels {
        if legend_card_aabb.is_some_and(|card| lb.overlaps(card))
            || ext_entries
                .iter()
                .any(|&(entry_box, _)| lb.overlaps(entry_box))
        {
            legend_overlaps.record(|| quote_collision_text(text));
        }
    }

    let mut axis_label_overlaps = CollisionDetailList::default();
    for &(lb, text) in &labels {
        if frame_aabbs.iter().any(|&frame_box| lb.overlaps(frame_box)) {
            axis_label_overlaps.record(|| quote_collision_text(text));
        }
    }

    let mut bar_overlaps = CollisionDetailList::default();
    if let Some(bar_ctx) = bar_collision_ctx {
        for (label_idx, (raw_rect, text)) in primary_label_boxes.enumerate() {
            let own = bar_ctx
                .hosts
                .get(label_idx)
                .copied()
                .map(PrimaryBarLabelHost::own_rects)
                .unwrap_or_default();
            if own.overlaps_non_host_bar(Aabb::from_rect(raw_rect), bar_ctx.bar_rects) {
                bar_overlaps.record(|| quote_collision_text(text));
            }
        }
    }

    let mut out_of_bounds = CollisionDetailList::default();
    for &(lb, text) in &labels {
        if lb.exceeds(viewport_aabb) {
            out_of_bounds.record(|| quote_collision_text(text));
        }
    }

    let legend_card_out_of_bounds =
        legend_card_aabb.is_some_and(|card| card.exceeds(viewport_aabb));
    let mut ext_legend_out_of_bounds = CollisionDetailList::default();
    for &(entry_box, entry_label) in &ext_entries {
        if entry_box.exceeds(viewport_aabb) {
            ext_legend_out_of_bounds.record(|| quote_collision_text(entry_label));
        }
    }

    let mut reasons = Vec::new();
    if label_pairs.count() > 0 {
        let n = label_pairs.count();
        let unit = if n == 1 { "pair" } else { "pairs" };
        reasons.push(format!(
            "{n} overlapping label {unit}{}",
            label_pairs.suffix()
        ));
    }
    if legend_overlaps.count() > 0 {
        let n = legend_overlaps.count();
        let unit = if n == 1 { "label" } else { "labels" };
        reasons.push(format!(
            "{n} {unit} overlapping legend{}",
            legend_overlaps.suffix()
        ));
    }
    if axis_label_overlaps.count() > 0 {
        let n = axis_label_overlaps.count();
        let unit = if n == 1 { "label" } else { "labels" };
        reasons.push(format!(
            "{n} {unit} overlapping axis labels{}",
            axis_label_overlaps.suffix()
        ));
    }
    if bar_overlaps.count() > 0 {
        let n = bar_overlaps.count();
        let unit = if n == 1 { "label" } else { "labels" };
        reasons.push(format!(
            "{n} {unit} overlapping bars{}",
            bar_overlaps.suffix()
        ));
    }
    if marks_outcome.primary_overlay_marker_overlaps.count() > 0 {
        let n = marks_outcome.primary_overlay_marker_overlaps.count();
        let unit = if n == 1 { "label" } else { "labels" };
        reasons.push(format!(
            "{n} {unit} overlapping lineOverlay markers{}",
            marks_outcome.primary_overlay_marker_overlaps.suffix()
        ));
    }
    if marks_outcome.primary_point_marker_overlaps.count() > 0 {
        let n = marks_outcome.primary_point_marker_overlaps.count();
        let unit = if n == 1 { "label" } else { "labels" };
        reasons.push(format!(
            "{n} {unit} overlapping pointMarker shapes{}",
            marks_outcome.primary_point_marker_overlaps.suffix()
        ));
    }
    if out_of_bounds.count() > 0 {
        let n = out_of_bounds.count();
        let unit = if n == 1 { "label" } else { "labels" };
        reasons.push(format!(
            "{n} {unit} outside chart bounds{}",
            out_of_bounds.suffix()
        ));
    }
    if legend_card_out_of_bounds {
        reasons.push("legend card outside chart bounds".to_owned());
    }
    if ext_legend_out_of_bounds.count() > 0 {
        let n = ext_legend_out_of_bounds.count();
        let unit = if n == 1 {
            "legend entry"
        } else {
            "legend entries"
        };
        reasons.push(format!(
            "{n} {unit} outside chart bounds{}",
            ext_legend_out_of_bounds.suffix()
        ));
    }
    if marks_outcome.callout_overlaps.count() > 0 {
        let n = marks_outcome.callout_overlaps.count();
        let unit = if n == 1 { "callout" } else { "callouts" };
        reasons.push(format!(
            "{n} {unit} with residual overlap{}",
            marks_outcome.callout_overlaps.suffix()
        ));
    }
    if marks_outcome.callout_out_of_bounds.count() > 0 {
        let n = marks_outcome.callout_out_of_bounds.count();
        let unit = if n == 1 { "callout" } else { "callouts" };
        reasons.push(format!(
            "{n} {unit} outside chart bounds{}",
            marks_outcome.callout_out_of_bounds.suffix()
        ));
    }
    if marks_outcome.callout_leader_or_anchor_overlaps.count() > 0 {
        let n = marks_outcome.callout_leader_or_anchor_overlaps.count();
        let unit = if n == 1 { "callout" } else { "callouts" };
        reasons.push(format!(
            "{n} {unit} with leader or anchor overlapping labels{}",
            marks_outcome.callout_leader_or_anchor_overlaps.suffix()
        ));
    }
    if let (Some(primary_box), Some(secondary_box)) = (
        canvas.primary_axis_label_box,
        canvas.secondary_axis_label_box,
    ) && Aabb::from_rect(primary_box).overlaps(Aabb::from_rect(secondary_box))
    {
        reasons.push("primary and secondary axis labels overlap".to_owned());
    }

    let mut category_tick_pairs = CollisionDetailList::default();
    for pair in canvas.category_tick_boxes.windows(2) {
        if let [left, right] = pair
            && Aabb::from_rect(left.rect).overlaps(Aabb::from_rect(right.rect))
        {
            category_tick_pairs.record(|| {
                format!(
                    "{} vs {}",
                    quote_collision_text(&left.text),
                    quote_collision_text(&right.text)
                )
            });
        }
    }
    if category_tick_pairs.count() > 0 {
        let n = category_tick_pairs.count();
        let unit = if n == 1 { "pair" } else { "pairs" };
        reasons.push(format!(
            "{n} overlapping category tick {unit}{}",
            category_tick_pairs.suffix()
        ));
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
            category_tick_step: None,
            legend_entries: Vec::new(),
            legend_loc: None,
            legend_ncol: None,
            top_pad: Pt::ZERO,
            bottom_pad: Pt::ZERO,
            right_pad: Pt::ZERO,
            left_pad: Pt::ZERO,
            chrome: crate::charts::CartesianChrome::default(),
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
                [(first, "$10")].into_iter(),
                None,
                &empty,
            )
            .expect("expected axis-label overlap diagnostic for 1 label");
            assert_eq!(diag_one.code, DiagnosticCode::ChartLabelCollision);
            assert_eq!(diag_one.severity, Severity::Error);
            assert_eq!(
                diag_one.message,
                "bar labels overlap (1 label overlapping axis labels [\"$10\"])"
            );

            let diag_two = detect_chart_label_collisions(
                &canvas,
                "bar labels overlap",
                [(first, "$10"), (second, "$20")].into_iter(),
                None,
                &empty,
            )
            .expect("expected axis-label overlap diagnostic for 2 labels");
            assert_eq!(
                diag_two.message,
                "bar labels overlap (2 labels overlapping axis labels [\"$10\", \"$20\"])"
            );

            let mut one_leader = OverlayMarksOutcome::default();
            one_leader
                .callout_leader_or_anchor_overlaps
                .record(|| "\"Peak\"".to_owned());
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
                "chart labels overlap (1 callout with leader or anchor overlapping labels [\"Peak\"])"
            );

            let mut two_leaders = OverlayMarksOutcome::default();
            two_leaders
                .callout_leader_or_anchor_overlaps
                .record(|| "\"Peak\"".to_owned());
            two_leaders
                .callout_leader_or_anchor_overlaps
                .record(|| "\"Trough\"".to_owned());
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
                "chart labels overlap (2 callouts with leader or anchor overlapping labels [\"Peak\", \"Trough\"])"
            );

            // Bar-overlap checks: singular, plural, multi-bar single-label dedup, own-bar exclusion
            // (both Relocatable and FixedInside), and non-bar `None` context bypass.
            use super::BarLabelCollisionContext;
            use crate::charts::bars::VerticalLabelPlacement;
            use crate::charts::marks::bar_label::{
                BarHostRect, BarLabelHost, BarLabelPlacement, BarObstacleSpan, PrimaryBarLabelHost,
            };
            use crate::charts::marks::geom::Aabb;
            use crate::charts::scene::{TextBlockMetrics, TextBoxMetrics};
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
                metrics: TextBlockMetrics::from_box(TextBoxMetrics {
                    width: pt(16.0),
                    ascent: pt(6.5),
                    descent: pt(1.5),
                    cap_height: pt(5.5),
                }),
                color: theme.label_color,
            })];
            for hosts in [&fixed_hosts[..], &reloc_hosts[..]] {
                assert!(
                    detect_chart_label_collisions(
                        &canvas,
                        "chart value labels overlap",
                        [(inside_own, "10")].into_iter(),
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
                [(spans_two_bars, "42")].into_iter(),
                Some(BarLabelCollisionContext {
                    hosts: &reloc_hosts,
                    bar_rects: &bar_rects,
                }),
                &empty,
            )
            .expect("expected singular bar-overlap diagnostic");
            assert_eq!(
                diag_bar_one.message,
                "chart value labels overlap (1 label overlapping bars [\"42\"])"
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
                [(hits_bar1, "15"), (hits_bar2, "25")].into_iter(),
                Some(BarLabelCollisionContext {
                    hosts: &two_hosts,
                    bar_rects: &bar_rects,
                }),
                &empty,
            )
            .expect("expected plural bar-overlap diagnostic");
            assert_eq!(
                diag_bar_two.message,
                "chart value labels overlap (2 labels overlapping bars [\"15\", \"25\"])"
            );

            // Non-bar context (`None`) skips bar-overlap checking.
            assert!(
                detect_chart_label_collisions(
                    &canvas,
                    "chart labels overlap",
                    [(spans_two_bars, "42")].into_iter(),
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
            category_tick_step: None,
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
            chrome: crate::charts::CartesianChrome::default(),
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
                "chart labels overlap (1 legend entry outside chart bounds [\"Extremely Wide Consolida...\"])"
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
                "chart labels overlap (2 legend entries outside chart bounds [\"Extremely Wide Consolida...\", \"Extremely Wide Consolida...\"])"
            );
            Ok(())
        })
        .unwrap();
    }

    #[test]
    fn reports_legend_oob_overlay_marker_and_unsuffixed_axis_label_clauses() {
        use crate::charts::cartesian::SecondaryValueAxisSpec;
        use crate::charts::scene::quote_collision_text;
        use crate::format::ValueFormatSpec;
        use crate::geometry::Rect;

        let fonts = bundled_latin_fonts();
        let shaper = TextShaper::new(&fonts);
        let theme = sample_theme();
        let vp = ChartViewport::new(pt(210.0), pt(200.0)).unwrap();

        // Frame with corner legend card + overlapping primary & secondary axis labels.
        let frame_spec = CartesianFrameSpec {
            orientation: ChartOrientation::Vertical,
            categories: vec!["Q1".to_owned(), "Q2".to_owned()],
            domain_values: vec![0.0, 100.0],
            extra_domain_values: Vec::new(),
            domain_mode: ValueDomainMode::ZeroAnchored,
            explicit_lim: Some((0.0, 100.0)),
            band_padding: 0.3,
            axis_label: Some("Total Consolidated Revenue ($ Millions)".to_owned()),
            value_fmt: None,
            secondary_axis: Some(SecondaryValueAxisSpec {
                domain_values: vec![0.1, 0.4],
                domain_mode: ValueDomainMode::AutoFit,
                explicit_lim: Some((0.0, 0.5)),
                axis_label: Some("Adjusted EBITDA Operating Margin (%)".to_owned()),
                value_fmt: Some(ValueFormatSpec::parse("{:.0%}").unwrap()),
                color: theme.actual_color,
            }),
            forecast_start: None,
            forecast_tick_color: None,
            category_tick_step: None,
            legend_entries: vec![crate::charts::legend::LegendEntry {
                label: "Core".to_owned(),
                color: theme.actual_color,
                swatch: crate::charts::legend::LegendSwatch::Box,
            }],
            legend_loc: Some(crate::spec::ChartLegendLoc::UpperLeft),
            legend_ncol: None,
            top_pad: Pt::ZERO,
            bottom_pad: Pt::ZERO,
            right_pad: Pt::ZERO,
            left_pad: Pt::ZERO,
            chrome: crate::charts::CartesianChrome::default(),
        };

        render_cartesian_frame_with(&frame_spec, vp, &theme, &shaper, |ctx| {
            let legend_card = ctx
                .legend_card_box
                .expect("expected UpperLeft corner legend card");
            assert!(ctx.primary_axis_label_box.is_some());
            assert!(ctx.secondary_axis_label_box.is_some());

            // 1. Primary label overlapping corner legend card + 4 OOB labels (tests >3 cap)
            // + primary_overlay_marker_overlaps + callout_out_of_bounds + unsuffixed axis overlap.
            let hit_legend =
                Rect::new(legend_card.x(), legend_card.y(), pt(18.0), pt(8.0)).unwrap();
            let oob_rects: [Rect; 4] = [
                Rect::new(pt(215.0), pt(10.0), pt(15.0), pt(8.0)).unwrap(),
                Rect::new(pt(215.0), pt(30.0), pt(15.0), pt(8.0)).unwrap(),
                Rect::new(pt(215.0), pt(50.0), pt(15.0), pt(8.0)).unwrap(),
                Rect::new(pt(215.0), pt(70.0), pt(15.0), pt(8.0)).unwrap(),
            ];
            let mut outcome = OverlayMarksOutcome::default();
            outcome
                .primary_overlay_marker_overlaps
                .record(|| quote_collision_text("$88M"));
            outcome
                .primary_overlay_marker_overlaps
                .record(|| quote_collision_text("$92M"));
            outcome
                .callout_out_of_bounds
                .record(|| quote_collision_text("Edge Callout"));

            let canvas = super::PlotCanvas::from_cartesian(ctx);
            let diag = detect_chart_label_collisions(
                &canvas,
                "chart labels overlap",
                [
                    (hit_legend, "OnLegend"),
                    (oob_rects[0], "Oob0"),
                    (oob_rects[1], "Oob1"),
                    (oob_rects[2], "Oob2"),
                    (oob_rects[3], "Oob3"),
                ]
                .into_iter(),
                None,
                &outcome,
            )
            .expect("expected multi-clause CHART_LABEL_COLLISION");
            assert_eq!(diag.code, DiagnosticCode::ChartLabelCollision);
            assert_eq!(diag.severity, Severity::Error);
            assert_eq!(
                diag.message,
                concat!(
                    "chart labels overlap (",
                    "1 label overlapping legend [\"OnLegend\"], ",
                    "2 labels overlapping lineOverlay markers [\"$88M\", \"$92M\"], ",
                    "4 labels outside chart bounds [\"Oob0\", \"Oob1\", \"Oob2\", +1 more], ",
                    "1 callout outside chart bounds [\"Edge Callout\"], ",
                    "primary and secondary axis labels overlap",
                    ")",
                )
            );
            Ok(())
        })
        .unwrap();

        // 2. Label overlapping an external `Top` legend entry reports exact culprit suffix.
        let ext_spec = CartesianFrameSpec {
            axis_label: None,
            secondary_axis: None,
            legend_loc: Some(crate::spec::ChartLegendLoc::Top),
            ..frame_spec
        };
        let wide_vp = ChartViewport::new(pt(360.0), pt(220.0)).unwrap();
        let empty = OverlayMarksOutcome::default();
        render_cartesian_frame_with(&ext_spec, wide_vp, &theme, &shaper, |ctx| {
            let ext_rect = ctx.external_legend_boxes[0].rect;
            let hit_ext = Rect::new(ext_rect.x(), ext_rect.y(), pt(16.0), pt(8.0)).unwrap();
            let canvas = super::PlotCanvas::from_cartesian(ctx);
            let diag = detect_chart_label_collisions(
                &canvas,
                "chart labels overlap",
                [(hit_ext, "HitExtLeg")].into_iter(),
                None,
                &empty,
            )
            .expect("expected external legend overlap diagnostic");
            assert_eq!(
                diag.message,
                "chart labels overlap (1 label overlapping legend [\"HitExtLeg\"])"
            );
            Ok(())
        })
        .unwrap();
    }

    #[test]
    fn reports_singular_and_plural_capped_category_tick_collision_clauses() {
        use crate::charts::scene::LabeledRect;
        use crate::geometry::Rect;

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
            category_tick_step: None,
            legend_entries: Vec::new(),
            legend_loc: None,
            legend_ncol: None,
            top_pad: Pt::ZERO,
            bottom_pad: Pt::ZERO,
            right_pad: Pt::ZERO,
            left_pad: Pt::ZERO,
            chrome: crate::charts::CartesianChrome::default(),
        };
        let empty = OverlayMarksOutcome::default();

        render_cartesian_frame_with(&frame_spec, vp, &theme, &shaper, |ctx| {
            // 1. Singular adjacent overlap (1 pair).
            let mut canvas_single = super::PlotCanvas::from_cartesian(ctx);
            let single_ticks = [
                LabeledRect {
                    rect: Rect::new(pt(20.0), pt(200.0), pt(30.0), pt(10.0)).unwrap(),
                    text: "Jan'25".to_owned(),
                },
                LabeledRect {
                    rect: Rect::new(pt(45.0), pt(200.0), pt(30.0), pt(10.0)).unwrap(),
                    text: "Feb'25".to_owned(),
                },
                LabeledRect {
                    rect: Rect::new(pt(80.0), pt(200.0), pt(30.0), pt(10.0)).unwrap(),
                    text: "Mar'25".to_owned(),
                },
            ];
            canvas_single.category_tick_boxes = &single_ticks;
            let diag_single = detect_chart_label_collisions(
                &canvas_single,
                "chart labels overlap",
                std::iter::empty(),
                None,
                &empty,
            )
            .expect("expected singular category tick collision diagnostic");
            assert_eq!(diag_single.code, DiagnosticCode::ChartLabelCollision);
            assert_eq!(diag_single.severity, Severity::Error);
            assert_eq!(
                diag_single.message,
                "chart labels overlap (1 overlapping category tick pair [\"Jan'25\" vs \"Feb'25\"])"
            );

            // 2. Touching edges (zero interior overlap) do NOT collide.
            let touching_ticks = [
                LabeledRect {
                    rect: Rect::new(pt(20.0), pt(200.0), pt(30.0), pt(10.0)).unwrap(),
                    text: "Jan'25".to_owned(),
                },
                LabeledRect {
                    rect: Rect::new(pt(50.0), pt(200.0), pt(30.0), pt(10.0)).unwrap(),
                    text: "Feb'25".to_owned(),
                },
            ];
            canvas_single.category_tick_boxes = &touching_ticks;
            assert!(
                detect_chart_label_collisions(
                    &canvas_single,
                    "chart labels overlap",
                    std::iter::empty(),
                    None,
                    &empty,
                )
                .is_none(),
                "edge-touching category ticks must not emit collision"
            );

            // 3. Plural >3 overlapping pairs cap at 3 culprits with `+{k} more`.
            let plural_ticks: Vec<LabeledRect> = ["M1", "M2", "M3", "M4", "M5", "M6"]
                .into_iter()
                .enumerate()
                .map(|(i, label)| LabeledRect {
                    rect: Rect::new(pt(20.0 + (i as f32) * 18.0), pt(200.0), pt(26.0), pt(10.0))
                        .unwrap(),
                    text: label.to_owned(),
                })
                .collect();
            canvas_single.category_tick_boxes = &plural_ticks;
            let diag_plural = detect_chart_label_collisions(
                &canvas_single,
                "chart labels overlap",
                std::iter::empty(),
                None,
                &empty,
            )
            .expect("expected plural category tick collision diagnostic");
            assert_eq!(
                diag_plural.message,
                "chart labels overlap (5 overlapping category tick pairs [\"M1\" vs \"M2\", \"M2\" vs \"M3\", \"M3\" vs \"M4\", +2 more])"
            );
            Ok(())
        })
        .unwrap();
    }
}
