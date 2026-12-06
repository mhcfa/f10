use super::{bundled_latin_fonts, clipped_children_for_plot, pt, rgb, sample_theme};
use crate::charts::marks::{
    Aabb, Segment2D, segment_interior_overlap_length, segment_intersects_aabb, segments_intersect,
};
use crate::charts::scene::{TextBoxMetrics, chart_text_aabb};
use crate::charts::{
    CalloutMark, ChartClipState, ChartError, ChartLegendLoc, ChartMark, ChartPrimitive,
    ChartTextAnchor, ChartTextBaseline, ChartViewport, EndLabelMode, HorizontalBarsInput,
    LineSeriesInput, MultiScenarioLinesInput, PathCommand, ReferenceLineMark, SeriesMarker,
    TimelineBarsInput, ValueDomainMode, collect_mark_domain_values, render_horizontal_bars,
    render_multi_scenario_lines, render_timeline_bars,
};
use crate::diagnostic::{DiagnosticCode, Severity};
use crate::format::ValueFormatSpec;
use crate::geometry::{Point, Pt, Rect};
use crate::spec::StrokeStyle;
use crate::text::{FontMeasurer, TextMeasureStyle, TextShaper};

#[test]
fn s21_scenario_5_mark_auto_domain_extents_reference_line_and_ylim_clipping() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(420.0), pt(240.0)).unwrap();

    let marks_high = vec![
        ChartMark::ReferenceLine(ReferenceLineMark {
            value: 300.0,
            label: Some("Target 300".to_owned()),
            color: Some(rgb(220, 38, 38)),
            line_style: Some(StrokeStyle::Dotted),
        }),
        ChartMark::Callout(CalloutMark {
            category_index: 1,
            value: 260.0,
            text: "Stretch".to_owned(),
            color: None,
        }),
    ];
    assert_eq!(
        collect_mark_domain_values(&marks_high).unwrap(),
        vec![300.0, 260.0]
    );

    // 1. `timelineBars`: marks exceeding primary bar max (140 -> 300) expand auto-domain cleanly.
    let tb_input = TimelineBarsInput {
        categories: ["FY22", "FY23", "FY24"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        values: vec![100.0, 120.0, 140.0],
        forecast_start: None,
        actual_color: None,
        forecast_color: None,
        actual_label: None,
        forecast_label: None,
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("{:.0f}").unwrap()),
        y_lim: None,
        show_values: true,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: marks_high.clone(),
    };
    let out_tb = render_timeline_bars(&tb_input, vp, &theme, &shaper).unwrap();
    assert!(
        out_tb.diagnostics.is_empty(),
        "expected 0 diagnostics on timelineBars with marks, got {:?}",
        out_tb.diagnostics
    );
    // Tick "300" must appear because auto-domain expanded to enclose referenceLine(300.0)!
    assert!(
        out_tb
            .scene
            .primitives
            .iter()
            .any(|p| matches!(p, ChartPrimitive::Text(t) if t.content == "300" && t.anchor == ChartTextAnchor::End)),
        "expected value tick >= 300 from mark auto-domain extent"
    );
    // Reference line must live inside ClipRect with red Dotted 1.0pt stroke spanning full plot width.
    let tb_plot = out_tb.scene.plot_box;
    let tb_clipped = clipped_children_for_plot(&out_tb.scene.primitives, tb_plot);
    let ref_line = tb_clipped.iter().find(|p| {
        matches!(
            p,
            ChartPrimitive::Line { start, end, stroke }
            if stroke.color == rgb(220, 38, 38)
                && stroke.style == StrokeStyle::Dotted
                && (stroke.width.get() - 1.0).abs() < 1e-3
                && (start.x.get() - tb_plot.x().get()).abs() < 0.05
                && (end.x.get() - (tb_plot.x().get() + tb_plot.width().get())).abs() < 0.05
        )
    });
    assert!(
        ref_line.is_some(),
        "expected clipped Dotted red 1.0pt referenceLine"
    );
    // Because referenceLine is at y = plot_top (value == d_max == 300), its label must flip BELOW the line!
    let ref_lbl = out_tb
        .scene
        .primitives
        .iter()
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "Target 300" => Some(t),
            _ => None,
        })
        .expect("expected Target 300 label");
    assert_eq!(ref_lbl.baseline, ChartTextBaseline::Hanging);
    assert!(ref_lbl.position.y.get() > tb_plot.y().get());

    // 2. `multiScenarioLines`: marks below min (40 vs series 100..130) expand AutoFit domain down to <= 40,
    // and default referenceLine uses Dashed + theme.reference_line_color (`0.75pt` in compact viewport).
    let compact_vp = ChartViewport::new(pt(280.0), pt(175.0)).unwrap();
    let msl_input = MultiScenarioLinesInput {
        categories: ["Q1", "Q2", "Q3"].into_iter().map(str::to_owned).collect(),
        series: vec![LineSeriesInput {
            name: "Core".to_owned(),
            values: vec![Some(100.0), Some(115.0), Some(130.0)],
            color: None,
            line_style: None,
            marker: SeriesMarker::Circle,
        }],
        forecast_start: None,
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("{:.0f}").unwrap()),
        y_lim: None,
        domain_mode: Some(ValueDomainMode::AutoFit),
        end_labels: EndLabelMode::NameAndValue,
        legend_loc: None,
        legend_ncol: None,
        marks: vec![ChartMark::ReferenceLine(ReferenceLineMark {
            value: 40.0,
            label: Some("Floor".to_owned()),
            color: None,
            line_style: None,
        })],
    };
    let out_msl = render_multi_scenario_lines(&msl_input, compact_vp, &theme, &shaper).unwrap();
    assert!(
        out_msl.diagnostics.is_empty(),
        "expected 0 diagnostics, got {:?}",
        out_msl.diagnostics
    );
    let msl_clipped = clipped_children_for_plot(&out_msl.scene.primitives, out_msl.scene.plot_box);
    assert!(msl_clipped.iter().any(|p| matches!(
        p,
        ChartPrimitive::Line { stroke, .. }
        if stroke.color == theme.reference_line_color
            && stroke.style == StrokeStyle::Dashed
            && (stroke.width.get() - 0.75).abs() < 1e-3
    )));
    // Minimum Y tick must be <= 40 (and strictly below series min 100) because auto-domain
    // expanded downward to enclose referenceLine(40.0).
    let min_msl_tick = out_msl
        .scene
        .primitives
        .iter()
        .filter_map(|p| match p {
            ChartPrimitive::Text(t) if t.anchor == ChartTextAnchor::End && t.tnum => {
                t.content.parse::<f64>().ok()
            }
            _ => None,
        })
        .fold(f64::INFINITY, f64::min);
    assert!(
        min_msl_tick <= 40.0,
        "expected AutoFit domain min tick <= 40.0 from referenceLine extent, got {min_msl_tick}"
    );

    // 3. Under explicit `yLim: (0, 150)`, out-of-range marks (including 1e308 and -1e308) clip away
    // cleanly without error, clipped lines/dots, or disembodied labels.
    let clipped_marks_tb = TimelineBarsInput {
        y_lim: Some((0.0, 150.0)),
        marks: vec![
            ChartMark::ReferenceLine(ReferenceLineMark {
                value: 1e308,
                label: Some("Ghost High".to_owned()),
                color: None,
                line_style: None,
            }),
            ChartMark::Callout(CalloutMark {
                category_index: 1,
                value: -1e308,
                text: "Ghost Low".to_owned(),
                color: None,
            }),
        ],
        ..tb_input
    };
    let out_clipped = render_timeline_bars(&clipped_marks_tb, vp, &theme, &shaper).unwrap();
    assert!(
        out_clipped.diagnostics.is_empty(),
        "out-of-range marks under explicit yLim must clip cleanly, got {:?}",
        out_clipped.diagnostics
    );
    assert!(
        !out_clipped
            .scene
            .primitives
            .iter()
            .any(|p| matches!(p, ChartPrimitive::Text(t) if t.content == "Ghost High" || t.content == "Ghost Low")),
        "out-of-range marks must not emit floating labels"
    );
    let out_clipped_plot =
        clipped_children_for_plot(&out_clipped.scene.primitives, out_clipped.scene.plot_box);
    assert!(
        !out_clipped_plot.iter().any(|p| matches!(
            p,
            ChartPrimitive::Line { .. } | ChartPrimitive::Circle { .. }
        )),
        "out-of-range marks must not emit clipped lines or dots"
    );
}

#[test]
fn s21_scenario_6_callout_obstacle_placement_legend_card_ray_clearance_and_collisions() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();

    // 1. Direct unit tests for Liang-Barsky ray-AABB, interior overlap, and segment-segment intersection.
    let box_a = Aabb::from_ltrb(10.0, 10.0, 30.0, 30.0);
    assert!(segment_intersects_aabb(
        Segment2D {
            x1: 0.0,
            y1: 20.0,
            x2: 40.0,
            y2: 20.0
        },
        box_a
    ));
    assert!(!segment_intersects_aabb(
        Segment2D {
            x1: 0.0,
            y1: 0.0,
            x2: 40.0,
            y2: 5.0
        },
        box_a
    ));
    // Boundary-only grazing segment has 0 interior overlap length.
    assert_eq!(
        segment_interior_overlap_length(
            Segment2D {
                x1: 0.0,
                y1: 10.0,
                x2: 40.0,
                y2: 10.0
            },
            box_a
        ),
        0.0
    );
    assert!(
        (segment_interior_overlap_length(
            Segment2D {
                x1: 0.0,
                y1: 20.0,
                x2: 40.0,
                y2: 20.0
            },
            box_a
        ) - 20.0)
            .abs()
            < 1e-9
    );
    assert!(segments_intersect(
        Segment2D {
            x1: 0.0,
            y1: 0.0,
            x2: 10.0,
            y2: 10.0
        },
        Segment2D {
            x1: 0.0,
            y1: 10.0,
            x2: 10.0,
            y2: 0.0
        }
    ));
    assert!(!segments_intersect(
        Segment2D {
            x1: 0.0,
            y1: 0.0,
            x2: 10.0,
            y2: 0.0
        },
        Segment2D {
            x1: 0.0,
            y1: 5.0,
            x2: 10.0,
            y2: 5.0
        }
    ));
    assert!(segments_intersect(
        Segment2D {
            x1: 0.0,
            y1: 0.0,
            x2: 10.0,
            y2: 0.0
        },
        Segment2D {
            x1: 5.0,
            y1: 0.0,
            x2: 15.0,
            y2: 0.0
        }
    ));

    // 2. Corner `legend_card_box` + multiple callouts + polyline/marker obstacles:
    // callouts steer cleanly around legend card, series geometry, and each other with 0 collisions.
    let vp = ChartViewport::new(pt(460.0), pt(260.0)).unwrap();
    let accent_red = rgb(220, 38, 38);
    let msl_callouts = MultiScenarioLinesInput {
        categories: ["FY22", "FY23", "FY24", "FY25E", "FY26E"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        series: vec![
            LineSeriesInput {
                name: "Bull Scenario".to_owned(),
                values: vec![
                    Some(80.0),
                    Some(95.0),
                    Some(120.0),
                    Some(150.0),
                    Some(180.0),
                ],
                color: Some(rgb(16, 185, 129)),
                line_style: None,
                marker: SeriesMarker::Circle,
            },
            LineSeriesInput {
                name: "Bear Scenario".to_owned(),
                values: vec![Some(80.0), Some(75.0), Some(70.0), Some(60.0), Some(50.0)],
                color: Some(rgb(239, 68, 68)),
                line_style: None,
                marker: SeriesMarker::Square,
            },
        ],
        forecast_start: Some(3),
        axis_label: Some("Revenue ($M)".to_owned()),
        value_fmt: Some(ValueFormatSpec::parse("${:.0f}M").unwrap()),
        y_lim: Some((20.0, 220.0)),
        domain_mode: None,
        end_labels: EndLabelMode::None,
        legend_loc: Some(ChartLegendLoc::UpperLeft), // corner legend card obstacle!
        legend_ncol: None,
        marks: vec![
            // Anchor right below/near UpperLeft legend card -> must steer around legend_card_box!
            ChartMark::Callout(CalloutMark {
                category_index: 1,
                value: 155.0,
                text: "Guidance".to_owned(),
                color: Some(accent_red),
            }),
            // Second callout near first -> must also steer clear of first callout & lines!
            ChartMark::Callout(CalloutMark {
                category_index: 2,
                value: 120.0,
                text: "Inflection".to_owned(),
                color: None,
            }),
        ],
    };

    let out_ok = render_multi_scenario_lines(&msl_callouts, vp, &theme, &shaper).unwrap();
    assert!(
        out_ok.diagnostics.is_empty(),
        "unobstructed callouts must avoid legend_card_box and series with 0 collisions, got {:?}",
        out_ok.diagnostics
    );

    // Find legend card box and callout card boxes and prove strict non-overlap.
    let legend_card = out_ok
        .scene
        .primitives
        .iter()
        .find_map(|p| match p {
            ChartPrimitive::Rect {
                rect,
                fill: Some(f),
                stroke: Some(s),
                ..
            } if *f == theme.legend_card_fill && s.color == theme.legend_card_border => Some(*rect),
            _ => None,
        })
        .expect("expected corner legend card");

    let callout_cards: Vec<Rect> = out_ok
        .scene
        .primitives
        .iter()
        .filter_map(|p| match p {
            ChartPrimitive::Rect {
                rect,
                radius,
                fill: Some(f),
                stroke: Some(s),
            } if *f == theme.callout_fill
                && (*radius == pt(2.0))
                && (s.width.get() - 0.75).abs() < 1e-3 =>
            {
                Some(*rect)
            }
            _ => None,
        })
        .collect();
    assert_eq!(
        callout_cards.len(),
        2,
        "expected 2 rounded unclipped callout cards"
    );
    let legend_aabb = Aabb::from_rect(legend_card);
    for card in &callout_cards {
        let ca = Aabb::from_rect(*card);
        assert!(
            !ca.overlaps(legend_aabb),
            "callout card {ca:?} must not overlap corner legend card {legend_aabb:?}"
        );
    }
    assert!(
        !Aabb::from_rect(callout_cards[0]).overlaps(Aabb::from_rect(callout_cards[1])),
        "multiple callout cards must not overlap each other"
    );

    // Target dots (`2.5pt` regular + halo) and `0.75pt` leader lines must live inside ClipRect!
    let clipped_ok = clipped_children_for_plot(&out_ok.scene.primitives, out_ok.scene.plot_box);
    let target_dots = clipped_ok
        .iter()
        .filter(|p| {
            matches!(
                p,
                ChartPrimitive::Circle { radius, stroke: Some(st), .. }
                if (radius.get() - 2.5).abs() < 1e-3 && st.color == theme.marker_halo_color
            )
        })
        .count();
    assert_eq!(target_dots, 2, "expected 2 clipped callout target dots");
    let leaders = clipped_ok
        .iter()
        .filter(|p| {
            matches!(
                p,
                ChartPrimitive::Line { stroke, .. } if (stroke.width.get() - 0.75).abs() < 1e-3
            )
        })
        .count();
    assert_eq!(leaders, 2, "expected 2 clipped callout leader lines");

    // 2b. Ray-AABB leader clearance: when a series line runs horizontally right above a callout
    // anchor (`value = 100`, line at `value = 112`) so a Tier 1 `N` card itself has zero overlap
    // with the line while its `N` leader ray WOULD cross the line, the solver must steer away
    // from `N` (e.g. `E`/`W`/`S`) to achieve `leader_crossings == 0`!
    let ray_test_input = MultiScenarioLinesInput {
        categories: ["A", "B", "C"].into_iter().map(str::to_owned).collect(),
        series: vec![LineSeriesInput {
            name: "Barrier".to_owned(),
            values: vec![Some(112.0), Some(112.0), Some(112.0)],
            color: Some(rgb(37, 99, 235)),
            line_style: None,
            marker: SeriesMarker::None,
        }],
        forecast_start: None,
        axis_label: None,
        value_fmt: None,
        y_lim: Some((0.0, 200.0)),
        domain_mode: None,
        end_labels: EndLabelMode::None,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: vec![ChartMark::Callout(CalloutMark {
            category_index: 1,
            value: 100.0,
            text: "Clear".to_owned(),
            color: Some(accent_red),
        })],
    };
    let out_ray = render_multi_scenario_lines(&ray_test_input, vp, &theme, &shaper).unwrap();
    assert!(out_ray.diagnostics.is_empty());
    let ray_clipped = clipped_children_for_plot(&out_ray.scene.primitives, out_ray.scene.plot_box);
    let (leader_start, leader_end) = ray_clipped
        .iter()
        .find_map(|p| match p {
            ChartPrimitive::Line { start, end, stroke }
                if stroke.color == accent_red && (stroke.width.get() - 0.75).abs() < 1e-3 =>
            {
                Some((*start, *end))
            }
            _ => None,
        })
        .expect("expected callout leader line");
    let barrier_y = ray_clipped
        .iter()
        .find_map(|p| match p {
            ChartPrimitive::Path { commands, .. } => match commands.first() {
                Some(PathCommand::MoveTo(pt)) => Some(pt.y.get()),
                _ => None,
            },
            _ => None,
        })
        .expect("expected barrier polyline");
    // Barrier sits strictly above anchor (`barrier_y < leader_start.y`); leader must NOT cross upward past barrier_y!
    assert!(barrier_y < leader_start.y.get());
    assert!(
        leader_end.y.get() > barrier_y,
        "callout leader ({:?} -> {:?}) must steer around horizontal barrier at y={barrier_y}pt",
        leader_start,
        leader_end
    );

    // 3. Genuinely overcrowded chart with residual overlap > 0 emits CHART_LABEL_COLLISION.
    let tight_vp = ChartViewport::new(pt(210.0), pt(135.0)).unwrap();
    let crowded_callouts = TimelineBarsInput {
        categories: ["A", "B", "C", "D"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        values: vec![95.0, 95.0, 95.0, 95.0],
        forecast_start: None,
        actual_color: None,
        forecast_color: None,
        actual_label: None,
        forecast_label: None,
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("{:.0f}").unwrap()),
        y_lim: Some((0.0, 100.0)),
        show_values: true,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: vec![
            ChartMark::Callout(CalloutMark {
                category_index: 1,
                value: 50.0,
                text: "Long Callout Annotation One".to_owned(),
                color: None,
            }),
            ChartMark::Callout(CalloutMark {
                category_index: 2,
                value: 50.0,
                text: "Long Callout Annotation Two".to_owned(),
                color: None,
            }),
        ],
    };
    let out_crowded = render_timeline_bars(&crowded_callouts, tight_vp, &theme, &shaper).unwrap();
    let collision_diags: Vec<_> = out_crowded
        .diagnostics
        .iter()
        .filter(|d| d.code == DiagnosticCode::ChartLabelCollision && d.severity == Severity::Error)
        .collect();
    assert_eq!(
        collision_diags.len(),
        1,
        "overcrowded callouts must emit single CHART_LABEL_COLLISION, got {:?}",
        out_crowded.diagnostics
    );
    assert!(
        collision_diags[0].message.contains("callout"),
        "expected callout detail in collision diagnostic, got `{}`",
        collision_diags[0].message
    );
    assert!(
        collision_diags[0]
            .message
            .starts_with("chart value labels overlap ("),
        "expected S20 value-label prefix when show_values=true, got `{}`",
        collision_diags[0].message
    );

    let crowded_no_values = TimelineBarsInput {
        show_values: false,
        ..crowded_callouts
    };
    let out_crowded_no_vals =
        render_timeline_bars(&crowded_no_values, tight_vp, &theme, &shaper).unwrap();
    let no_val_diags: Vec<_> = out_crowded_no_vals
        .diagnostics
        .iter()
        .filter(|d| d.code == DiagnosticCode::ChartLabelCollision && d.severity == Severity::Error)
        .collect();
    assert_eq!(no_val_diags.len(), 1);
    assert!(
        no_val_diags[0]
            .message
            .starts_with("chart labels overlap (")
            && no_val_diags[0].message.contains("callout"),
        "expected `chart labels overlap (...)` prefix when show_values=false, got `{}`",
        no_val_diags[0].message
    );

    // 4. Deduplicated MISSING_GLYPH across series names, referenceLine label, and callout text.
    let cjk_msl = MultiScenarioLinesInput {
        categories: vec!["Q1".to_owned(), "Q2".to_owned()],
        series: vec![LineSeriesInput {
            name: "乐观".to_owned(),
            values: vec![Some(10.0), Some(20.0)],
            color: None,
            line_style: None,
            marker: SeriesMarker::Circle,
        }],
        forecast_start: None,
        axis_label: None,
        value_fmt: None,
        y_lim: None,
        domain_mode: None,
        end_labels: EndLabelMode::NameAndValue,
        legend_loc: None,
        legend_ncol: None,
        marks: vec![
            ChartMark::ReferenceLine(ReferenceLineMark {
                value: 15.0,
                label: Some("目标".to_owned()),
                color: None,
                line_style: None,
            }),
            ChartMark::Callout(CalloutMark {
                category_index: 1,
                value: 20.0,
                text: "峰值".to_owned(),
                color: None,
            }),
        ],
    };
    let out_cjk = render_multi_scenario_lines(&cjk_msl, vp, &theme, &shaper).unwrap();
    let mg: Vec<_> = out_cjk
        .diagnostics
        .iter()
        .filter(|d| d.code == DiagnosticCode::MissingGlyph && d.severity == Severity::Error)
        .collect();
    assert_eq!(mg.len(), 1);
    assert_eq!(
        mg[0].message, "missing glyphs: U+4E50, U+89C2, U+76EE, U+6807, U+5CF0, U+503C",
        "expected 6 deduplicated CJK glyphs across series/refLine/callout"
    );

    // 5. Programmatic ChartError checks for invalid MultiScenarioLinesInput & ChartMark.
    let mut bad_empty_series = msl_callouts.clone();
    bad_empty_series.series.clear();
    assert!(matches!(
        render_multi_scenario_lines(&bad_empty_series, vp, &theme, &shaper),
        Err(ChartError::InvalidInput {
            field: "series",
            ..
        })
    ));

    let mut bad_all_null = msl_callouts.clone();
    bad_all_null.series[0].values = vec![None; 5];
    assert!(matches!(
        render_multi_scenario_lines(&bad_all_null, vp, &theme, &shaper),
        Err(ChartError::InvalidInput {
            field: "series",
            ..
        })
    ));

    let mut bad_mark_idx = msl_callouts;
    bad_mark_idx.marks = vec![ChartMark::Callout(CalloutMark {
        category_index: 99,
        value: 100.0,
        text: "Bad".to_owned(),
        color: None,
    })];
    assert!(matches!(
        render_multi_scenario_lines(&bad_mark_idx, vp, &theme, &shaper),
        Err(ChartError::InvalidInput { field: "marks", .. })
    ));
}

#[test]
fn s21_secondary_paths_ref_line_legend_card_flip_and_zero_anchored_domain_mode() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(440.0), pt(240.0)).unwrap();

    // (a) `referenceLine` label strictly below `plot_top` whose `RightAbove` candidate overlaps
    // `UpperRight` `legend_card_box` shifts to open `LeftAbove` (`Start`, `Alphabetic`), and flips
    // to `RightBelow` (`End`, `Hanging`) when `LeftAbove` is also obstructed by series geometry.
    let base_ref_flip = MultiScenarioLinesInput {
        categories: ["Q1", "Q2", "Q3"].into_iter().map(str::to_owned).collect(),
        series: vec![LineSeriesInput {
            name: "Series Alpha".to_owned(),
            values: vec![Some(20.0), Some(30.0), Some(40.0)],
            color: None,
            line_style: None,
            marker: SeriesMarker::Circle,
        }],
        forecast_start: None,
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("{:.0f}").unwrap()),
        y_lim: Some((0.0, 100.0)),
        domain_mode: None,
        end_labels: EndLabelMode::None,
        legend_loc: Some(ChartLegendLoc::UpperRight),
        legend_ncol: None,
        marks: vec![ChartMark::ReferenceLine(ReferenceLineMark {
            value: 83.0,
            label: Some("Threshold".to_owned()),
            color: None,
            line_style: None,
        })],
    };
    let out_flip = render_multi_scenario_lines(&base_ref_flip, vp, &theme, &shaper).unwrap();
    assert!(
        out_flip.diagnostics.is_empty(),
        "shifted referenceLine label avoiding UpperRight legend card must produce 0 collisions, got {:?}",
        out_flip.diagnostics
    );
    let plot_flip = out_flip.scene.plot_box;
    let ref_y = clipped_children_for_plot(&out_flip.scene.primitives, plot_flip)
        .iter()
        .find_map(|p| match p {
            ChartPrimitive::Line { start, stroke, .. }
                if stroke.color == theme.reference_line_color =>
            {
                Some(start.y.get())
            }
            _ => None,
        })
        .expect("expected clipped referenceLine");
    // Prove the referenceLine is strictly far enough below plot_top that `above` would NOT exceed plot_top!
    assert!(
        ref_y - plot_flip.y().get() > 20.0,
        "referenceLine (y={ref_y}) must sit well below plot_top ({}) so shift is driven strictly by UpperRight legend_card_box",
        plot_flip.y().get()
    );
    let ref_txt = out_flip
        .scene
        .primitives
        .iter()
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "Threshold" => Some(t),
            _ => None,
        })
        .expect("expected Threshold label");
    assert_eq!(
        (ref_txt.anchor, ref_txt.baseline),
        (ChartTextAnchor::Start, ChartTextBaseline::Alphabetic),
        "referenceLine label overlapping UpperRight legend card must shift to open LeftAbove"
    );
    assert!(ref_txt.position.y.get() < ref_y);

    // When `LeftAbove` is also obstructed by descending series geometry, falls back to `RightBelow` (`Hanging`)!
    let mut both_top_blocked = base_ref_flip.clone();
    both_top_blocked.categories = ["Q1", "Q2", "Q3", "Q4", "Q5", "Q6"]
        .into_iter()
        .map(str::to_owned)
        .collect();
    both_top_blocked.series = vec![LineSeriesInput {
        name: "Series Alpha".to_owned(),
        values: vec![
            Some(87.0),
            Some(87.0),
            Some(87.0),
            Some(30.0),
            Some(30.0),
            Some(30.0),
        ],
        color: None,
        line_style: None,
        marker: SeriesMarker::Circle,
    }];
    let out_below = render_multi_scenario_lines(&both_top_blocked, vp, &theme, &shaper).unwrap();
    assert!(out_below.diagnostics.is_empty());
    let below_txt = out_below
        .scene
        .primitives
        .iter()
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "Threshold" => Some(t),
            _ => None,
        })
        .expect("expected Threshold label in both-top-blocked case");
    assert_eq!(
        (below_txt.anchor, below_txt.baseline),
        (ChartTextAnchor::End, ChartTextBaseline::Hanging),
        "when both RightAbove (legend) and LeftAbove (series) are obstructed, label must flip to RightBelow"
    );
    assert!(below_txt.position.y.get() > ref_y);

    // Control: with `legend_loc: None` at the exact same `value: 83.0`, label stays `RightAbove` (`End`, `Alphabetic`)!
    let mut no_legend_control = base_ref_flip;
    no_legend_control.legend_loc = Some(ChartLegendLoc::None);
    let out_ctrl = render_multi_scenario_lines(&no_legend_control, vp, &theme, &shaper).unwrap();
    assert!(out_ctrl.diagnostics.is_empty());
    let ctrl_txt = out_ctrl
        .scene
        .primitives
        .iter()
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "Threshold" => Some(t),
            _ => None,
        })
        .expect("expected control Threshold label");
    assert_eq!(
        (ctrl_txt.anchor, ctrl_txt.baseline),
        (ChartTextAnchor::End, ChartTextBaseline::Alphabetic),
        "without UpperRight legend card, referenceLine at 83.0 must stay RightAbove"
    );

    // (b) `multiScenarioLines` explicit `domain_mode: Some(ValueDomainMode::ZeroAnchored)` vs default `AutoFit`.
    let autofit_spec = MultiScenarioLinesInput {
        categories: ["FY23", "FY24", "FY25"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        series: vec![LineSeriesInput {
            name: "Revenue".to_owned(),
            values: vec![Some(80.0), Some(95.0), Some(110.0)],
            color: None,
            line_style: None,
            marker: SeriesMarker::Circle,
        }],
        forecast_start: None,
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("{:.0f}").unwrap()),
        y_lim: None,
        domain_mode: None, // defaults to AutoFit
        end_labels: EndLabelMode::NameAndValue,
        legend_loc: None,
        legend_ncol: None,
        marks: Vec::new(),
    };
    let mut zero_anchored_spec = autofit_spec.clone();
    zero_anchored_spec.domain_mode = Some(ValueDomainMode::ZeroAnchored);

    let min_y_tick = |out: &crate::charts::ChartOutput| -> f64 {
        out.scene
            .primitives
            .iter()
            .filter_map(|p| match p {
                ChartPrimitive::Text(t) if t.anchor == ChartTextAnchor::End && t.tnum => {
                    t.content.parse::<f64>().ok()
                }
                _ => None,
            })
            .fold(f64::INFINITY, f64::min)
    };

    let out_auto = render_multi_scenario_lines(&autofit_spec, vp, &theme, &shaper).unwrap();
    let out_zero = render_multi_scenario_lines(&zero_anchored_spec, vp, &theme, &shaper).unwrap();
    assert!(out_auto.diagnostics.is_empty());
    assert!(out_zero.diagnostics.is_empty());
    assert!(
        min_y_tick(&out_auto) >= 75.0,
        "default AutoFit on [80, 110] must not anchor at 0, got min tick {}",
        min_y_tick(&out_auto)
    );
    assert_eq!(
        min_y_tick(&out_zero),
        0.0,
        "explicit ZeroAnchored on [80, 110] must anchor minimum Y tick at 0"
    );
}

#[test]
fn reference_line_four_slot_auto_scoring_avoids_bars_lines_legends_and_prior_labels() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(440.0), pt(260.0)).unwrap();

    let find_label =
        |out: &crate::charts::ChartOutput, content: &str| -> crate::charts::ChartText {
            out.scene
                .primitives
                .iter()
                .find_map(|p| match p {
                    ChartPrimitive::Text(t) if t.content == content => Some(t.clone()),
                    _ => None,
                })
                .unwrap_or_else(|| panic!("expected label `{content}`"))
        };

    // 1. Ascending timelineBars: right side of y=500 overlaps FY26E/FY27E bars and `$518M` label;
    // left side above FY21..FY24 is open -> chooses LeftAbove with 0 diagnostics.
    let ascending_bars = TimelineBarsInput {
        categories: ["FY21", "FY22", "FY23", "FY24", "FY25E", "FY26E", "FY27E"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        values: vec![148.0, 200.0, 258.0, 334.0, 426.0, 518.0, 635.0],
        forecast_start: Some(4),
        actual_color: None,
        forecast_color: None,
        actual_label: None,
        forecast_label: None,
        axis_label: Some("Revenue ($M)".to_owned()),
        value_fmt: Some(ValueFormatSpec::parse("${:,.0f}M").unwrap()),
        y_lim: Some((0.0, 740.0)),
        show_values: true,
        legend_loc: Some(ChartLegendLoc::Top),
        legend_ncol: None,
        marks: vec![ChartMark::ReferenceLine(ReferenceLineMark {
            value: 500.0,
            label: Some("$500M Milestone".to_owned()),
            color: None,
            line_style: None,
        })],
    };
    let out_bars = render_timeline_bars(&ascending_bars, vp, &theme, &shaper).unwrap();
    assert!(
        out_bars.diagnostics.is_empty(),
        "expected 0 diagnostics when referenceLine shifts to open LeftAbove, got {:?}",
        out_bars.diagnostics
    );
    let bars_lbl = find_label(&out_bars, "$500M Milestone");
    assert_eq!(bars_lbl.anchor, ChartTextAnchor::Start);
    assert_eq!(bars_lbl.baseline, ChartTextBaseline::Alphabetic);

    // 2. Ascending multiScenarioLines: right side of y=700 crosses Bull/Base polylines;
    // left side is open -> chooses LeftAbove.
    let ascending_lines = MultiScenarioLinesInput {
        categories: ["FY22", "FY23", "FY24", "FY25E", "FY26E", "FY27E", "FY28E"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        series: vec![
            LineSeriesInput {
                name: "Bull".to_owned(),
                values: vec![
                    None,
                    None,
                    Some(342.0),
                    Some(462.0),
                    Some(598.0),
                    Some(742.0),
                    Some(865.0),
                ],
                color: None,
                line_style: Some(StrokeStyle::Dashed),
                marker: SeriesMarker::TriangleUp,
            },
            LineSeriesInput {
                name: "Base".to_owned(),
                values: vec![
                    Some(204.0),
                    Some(266.0),
                    Some(342.0),
                    Some(438.0),
                    Some(536.0),
                    Some(634.0),
                    Some(720.0),
                ],
                color: None,
                line_style: Some(StrokeStyle::Solid),
                marker: SeriesMarker::Circle,
            },
        ],
        forecast_start: Some(3),
        axis_label: Some("ARR ($M)".to_owned()),
        value_fmt: Some(ValueFormatSpec::parse("${:,.0f}M").unwrap()),
        y_lim: None,
        domain_mode: Some(ValueDomainMode::ZeroAnchored),
        end_labels: EndLabelMode::NameAndValue,
        legend_loc: None,
        legend_ncol: None,
        marks: vec![ChartMark::ReferenceLine(ReferenceLineMark {
            value: 700.0,
            label: Some("Board FY28 Target".to_owned()),
            color: None,
            line_style: None,
        })],
    };
    let out_lines = render_multi_scenario_lines(&ascending_lines, vp, &theme, &shaper).unwrap();
    assert!(out_lines.diagnostics.is_empty());
    let lines_lbl = find_label(&out_lines, "Board FY28 Target");
    assert_eq!(lines_lbl.anchor, ChartTextAnchor::Start);
    assert_eq!(lines_lbl.baseline, ChartTextBaseline::Alphabetic);

    // 3. Two unobstructed reference lines at the same value: first takes RightAbove,
    // second dodges first placed ref label into LeftAbove with 0 diagnostics.
    let dual_refs = TimelineBarsInput {
        categories: ["Q1", "Q2", "Q3", "Q4"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        values: vec![20.0, 25.0, 22.0, 28.0],
        forecast_start: None,
        actual_color: None,
        forecast_color: None,
        actual_label: None,
        forecast_label: None,
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("{:.0f}").unwrap()),
        y_lim: Some((0.0, 100.0)),
        show_values: false,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: vec![
            ChartMark::ReferenceLine(ReferenceLineMark {
                value: 75.0,
                label: Some("Cap A".to_owned()),
                color: None,
                line_style: None,
            }),
            ChartMark::ReferenceLine(ReferenceLineMark {
                value: 75.0,
                label: Some("Cap B".to_owned()),
                color: None,
                line_style: None,
            }),
        ],
    };
    let out_dual = render_timeline_bars(&dual_refs, vp, &theme, &shaper).unwrap();
    assert!(
        out_dual.diagnostics.is_empty(),
        "second referenceLine label must dodge first without collision, got {:?}",
        out_dual.diagnostics
    );
    let cap_a = find_label(&out_dual, "Cap A");
    let cap_b = find_label(&out_dual, "Cap B");
    assert_eq!(
        (cap_a.anchor, cap_a.baseline),
        (ChartTextAnchor::End, ChartTextBaseline::Alphabetic)
    );
    assert_eq!(
        (cap_b.anchor, cap_b.baseline),
        (ChartTextAnchor::Start, ChartTextBaseline::Alphabetic)
    );

    // 4. RightAbove blocked by single-row UpperRight legend AND LeftAbove blocked by tall left bar -> RightBelow.
    let right_below_bars = TimelineBarsInput {
        values: vec![95.0, 20.0, 20.0, 20.0],
        forecast_start: Some(2),
        legend_loc: Some(ChartLegendLoc::UpperRight),
        legend_ncol: std::num::NonZeroUsize::new(2),
        marks: vec![ChartMark::ReferenceLine(ReferenceLineMark {
            value: 88.0,
            label: Some("Target Threshold".to_owned()),
            color: None,
            line_style: None,
        })],
        ..dual_refs.clone()
    };
    let out_rb = render_timeline_bars(&right_below_bars, vp, &theme, &shaper).unwrap();
    assert!(out_rb.diagnostics.is_empty());
    let rb_lbl = find_label(&out_rb, "Target Threshold");
    assert_eq!(
        (rb_lbl.anchor, rb_lbl.baseline),
        (ChartTextAnchor::End, ChartTextBaseline::Hanging)
    );

    // 5. RightAbove + RightBelow blocked by tall right bar AND LeftAbove blocked by single-row UpperLeft legend -> LeftBelow.
    let left_below_bars = TimelineBarsInput {
        values: vec![20.0, 20.0, 20.0, 95.0],
        forecast_start: Some(2),
        legend_loc: Some(ChartLegendLoc::UpperLeft),
        legend_ncol: std::num::NonZeroUsize::new(2),
        marks: vec![ChartMark::ReferenceLine(ReferenceLineMark {
            value: 88.0,
            label: Some("Floor Threshold".to_owned()),
            color: None,
            line_style: None,
        })],
        ..dual_refs
    };
    let out_lb = render_timeline_bars(&left_below_bars, vp, &theme, &shaper).unwrap();
    assert!(out_lb.diagnostics.is_empty());
    let lb_lbl = find_label(&out_lb, "Floor Threshold");
    assert_eq!(
        (lb_lbl.anchor, lb_lbl.baseline),
        (ChartTextAnchor::Start, ChartTextBaseline::Hanging)
    );
}

#[test]
fn callout_leader_avoids_value_label_without_bar_top_graze_penalty() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(405.5), pt(315.0)).unwrap();
    let callout_color = rgb(217, 119, 6);

    // 1. Ascending timelineBars matching showcase Exhibit 1: bar-top callout on FY25E (426)
    // has open space to the West (`y == bar_top` boundary graze on FY25E itself) while
    // upward rays (`N`/`NE`/`NW`) cross the `$426M` value label -> leader must not intersect `$426M`.
    let spec = TimelineBarsInput {
        categories: ["FY21", "FY22", "FY23", "FY24", "FY25E", "FY26E", "FY27E"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        values: vec![148.0, 200.0, 258.0, 334.0, 426.0, 518.0, 635.0],
        forecast_start: Some(4),
        actual_color: None,
        forecast_color: None,
        actual_label: Some("Actual".to_owned()),
        forecast_label: Some("Forecast".to_owned()),
        axis_label: Some("Revenue ($M)".to_owned()),
        value_fmt: Some(ValueFormatSpec::parse("${:,.0f}M").unwrap()),
        y_lim: Some((0.0, 740.0)),
        show_values: true,
        legend_loc: Some(ChartLegendLoc::Top),
        legend_ncol: None,
        marks: vec![ChartMark::Callout(CalloutMark {
            category_index: 4,
            value: 426.0,
            text: "Copilot GA (+28% YoY)".to_owned(),
            color: Some(callout_color),
        })],
    };
    let out = render_timeline_bars(&spec, vp, &theme, &shaper).unwrap();
    assert!(
        out.diagnostics.is_empty(),
        "expected 0 diagnostics, got {:?}",
        out.diagnostics
    );
    let clipped = clipped_children_for_plot(&out.scene.primitives, out.scene.plot_box);
    let (start, end) = clipped
        .iter()
        .find_map(|p| match p {
            ChartPrimitive::Line { start, end, stroke } if stroke.color == callout_color => {
                Some((*start, *end))
            }
            _ => None,
        })
        .expect("expected callout leader line");
    let val_lbl = out
        .scene
        .primitives
        .iter()
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "$426M" => Some(t),
            _ => None,
        })
        .expect("expected $426M value label");
    let families: Vec<&str> = theme.font_families.iter().map(String::as_str).collect();
    let measured = shaper.measure_text(
        "$426M",
        &TextMeasureStyle {
            families: &families,
            size: val_lbl.size,
            weight: val_lbl.weight,
            italic: val_lbl.italic,
            letter_spacing: Pt::ZERO,
            tnum: val_lbl.tnum,
        },
    );
    let val_rect = chart_text_aabb(
        val_lbl.position,
        val_lbl.anchor,
        val_lbl.baseline,
        TextBoxMetrics::from_measured(&measured),
    )
    .unwrap();
    let leader_seg = crate::charts::marks::Segment2D {
        x1: f64::from(start.x.get()),
        y1: f64::from(start.y.get()),
        x2: f64::from(end.x.get()),
        y2: f64::from(end.y.get()),
    };
    assert!(
        !crate::charts::marks::segment_intersects_aabb(leader_seg, Aabb::from_rect(val_rect)),
        "callout leader ({start:?} -> {end:?}) must not cross `$426M` label ({val_rect:?})"
    );
    assert!(
        end.x.get() < start.x.get() && (end.y.get() - start.y.get()).abs() < 0.05,
        "expected horizontal West leader grazing bar top, got ({start:?} -> {end:?})"
    );
}

#[test]
fn callout_leader_prefers_crossing_series_segment_over_hard_text_label() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(360.0), pt(240.0)).unwrap();
    let callout_color = rgb(14, 165, 233);

    // Anchor at (Q2, 50): wide referenceLine label at y=53 sits strictly above y=50 (stays RightAbove
    // with 0 overlap) covering N/NE/NW (`hard = 1, series = 0`), while flat series at y=50 and y=44
    // intersect E/W and S/SE/SW (`hard = 0, series = 1`). Under flat crossing counts, N (`dir_idx = 0`)
    // ties at 1 and cuts through the label; with `(hard, series)` precedence, the leader crosses a
    // series line instead of readable text.
    let spec = MultiScenarioLinesInput {
        categories: ["Q1", "Q2", "Q3"].into_iter().map(str::to_owned).collect(),
        series: vec![
            LineSeriesInput {
                name: "Mid".to_owned(),
                values: vec![Some(50.0), Some(50.0), Some(50.0)],
                color: None,
                line_style: None,
                marker: SeriesMarker::None,
            },
            LineSeriesInput {
                name: "Below".to_owned(),
                values: vec![Some(44.0), Some(44.0), Some(44.0)],
                color: None,
                line_style: None,
                marker: SeriesMarker::None,
            },
        ],
        forecast_start: None,
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("{:.0f}").unwrap()),
        y_lim: Some((0.0, 100.0)),
        domain_mode: None,
        end_labels: EndLabelMode::None,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: vec![
            ChartMark::ReferenceLine(ReferenceLineMark {
                value: 53.0,
                label: Some("WIDE REFERENCE THRESHOLD ACROSS PLOT CENTER".to_owned()),
                color: None,
                line_style: None,
            }),
            ChartMark::Callout(CalloutMark {
                category_index: 1,
                value: 50.0,
                text: "Note".to_owned(),
                color: Some(callout_color),
            }),
        ],
    };
    let out = render_multi_scenario_lines(&spec, vp, &theme, &shaper).unwrap();
    let clipped = clipped_children_for_plot(&out.scene.primitives, out.scene.plot_box);
    let (start, end) = clipped
        .iter()
        .find_map(|p| match p {
            ChartPrimitive::Line { start, end, stroke } if stroke.color == callout_color => {
                Some((*start, *end))
            }
            _ => None,
        })
        .expect("expected callout leader line");
    let ref_lbl = out
        .scene
        .primitives
        .iter()
        .find_map(|p| match p {
            ChartPrimitive::Text(t)
                if t.content == "WIDE REFERENCE THRESHOLD ACROSS PLOT CENTER" =>
            {
                Some(t)
            }
            _ => None,
        })
        .expect("expected ref label");
    let families: Vec<&str> = theme.font_families.iter().map(String::as_str).collect();
    let measured = shaper.measure_text(
        &ref_lbl.content,
        &TextMeasureStyle {
            families: &families,
            size: ref_lbl.size,
            weight: ref_lbl.weight,
            italic: ref_lbl.italic,
            letter_spacing: Pt::ZERO,
            tnum: ref_lbl.tnum,
        },
    );
    let ref_rect = chart_text_aabb(
        ref_lbl.position,
        ref_lbl.anchor,
        ref_lbl.baseline,
        TextBoxMetrics::from_measured(&measured),
    )
    .unwrap();
    let leader_seg = crate::charts::marks::Segment2D {
        x1: f64::from(start.x.get()),
        y1: f64::from(start.y.get()),
        x2: f64::from(end.x.get()),
        y2: f64::from(end.y.get()),
    };
    assert!(
        !crate::charts::marks::segment_intersects_aabb(leader_seg, Aabb::from_rect(ref_rect)),
        "callout leader ({start:?} -> {end:?}) must avoid crossing referenceLine label ({ref_rect:?})"
    );
}

#[test]
fn reference_line_label_emits_callout_fill_backdrop_only_when_overlapping_series() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();

    // Case A: Mid-height reference line across tall bars (reproduces portrait appendix exhibit).
    let occluded = TimelineBarsInput {
        categories: ["2026E", "2027E", "2028E", "2029E", "2030E", "2031E"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        values: vec![145.0, 218.0, 304.0, 246.0, 358.0, 224.0],
        forecast_start: Some(0),
        actual_color: None,
        forecast_color: None,
        actual_label: None,
        forecast_label: None,
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("${:,.0f}").unwrap()),
        y_lim: None,
        show_values: true,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: vec![ChartMark::ReferenceLine(ReferenceLineMark {
            value: 165.0,
            label: Some("TLA maturity (2029)".to_owned()),
            color: None,
            line_style: Some(StrokeStyle::Dashed),
        })],
    };
    let vp_wide_short = ChartViewport::new(pt(552.0), pt(120.0)).unwrap();
    let out_occ = render_timeline_bars(&occluded, vp_wide_short, &theme, &shaper).unwrap();
    assert!(
        out_occ.diagnostics.is_empty(),
        "expected 0 diagnostics, got {:?}",
        out_occ.diagnostics
    );
    let label_idx = out_occ
        .scene
        .primitives
        .iter()
        .position(|p| matches!(p, ChartPrimitive::Text(t) if t.content == "TLA maturity (2029)"))
        .expect("expected referenceLine label text");
    let ChartPrimitive::Text(ref_text) = &out_occ.scene.primitives[label_idx] else {
        unreachable!();
    };
    let families: Vec<&str> = theme.font_families.iter().map(String::as_str).collect();
    let measured = shaper.measure_text(
        &ref_text.content,
        &TextMeasureStyle {
            families: &families,
            size: ref_text.size,
            weight: ref_text.weight,
            italic: ref_text.italic,
            letter_spacing: Pt::ZERO,
            tnum: ref_text.tnum,
        },
    );
    let text_rect = chart_text_aabb(
        ref_text.position,
        ref_text.anchor,
        ref_text.baseline,
        TextBoxMetrics::from_measured(&measured),
    )
    .unwrap();
    assert!(
        label_idx > 0,
        "expected backdrop Rect immediately before occluded referenceLine label"
    );
    match &out_occ.scene.primitives[label_idx - 1] {
        ChartPrimitive::Rect {
            rect, fill, stroke, ..
        } => {
            assert_eq!(*fill, Some(theme.callout_fill));
            assert_eq!(*stroke, None);
            let pill = Aabb::from_rect(*rect);
            let txt = Aabb::from_rect(text_rect);
            assert!(
                pill.left < txt.left
                    && pill.right > txt.right
                    && pill.top < txt.top
                    && pill.bottom > txt.bottom,
                "expected backdrop pill {pill:?} to strictly enclose label {txt:?}"
            );
        }
        other => panic!(
            "expected callout_fill backdrop Rect before occluded referenceLine label, got {other:?}"
        ),
    }

    // Case B: Open-air reference line label must NOT emit a backdrop Rect.
    let open_air = TimelineBarsInput {
        categories: ["FY22", "FY23", "FY24", "FY25"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        values: vec![100.0, 120.0, 140.0, 420.0],
        forecast_start: None,
        actual_color: None,
        forecast_color: None,
        actual_label: None,
        forecast_label: None,
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("${:,.0f}").unwrap()),
        y_lim: Some((0.0, 500.0)),
        show_values: true,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: vec![ChartMark::ReferenceLine(ReferenceLineMark {
            value: 350.0,
            label: Some("Open target".to_owned()),
            color: None,
            line_style: Some(StrokeStyle::Dashed),
        })],
    };
    let vp_reg = ChartViewport::new(pt(420.0), pt(240.0)).unwrap();
    let out_open = render_timeline_bars(&open_air, vp_reg, &theme, &shaper).unwrap();
    assert!(out_open.diagnostics.is_empty());
    let open_idx = out_open
        .scene
        .primitives
        .iter()
        .position(|p| matches!(p, ChartPrimitive::Text(t) if t.content == "Open target"))
        .expect("expected open-air referenceLine label");
    let has_backdrop = open_idx > 0
        && matches!(
            &out_open.scene.primitives[open_idx - 1],
            ChartPrimitive::Rect { fill, stroke: None, .. } if *fill == Some(theme.callout_fill)
        );
    assert!(
        !has_backdrop,
        "open-air referenceLine label must stay unboxed without a backdrop Rect"
    );
}

#[test]
fn reference_line_stroke_breaks_around_intersecting_bar_value_labels() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let ref_color = rgb(192, 57, 43);

    // Reproduces 4:5 revenue chart where y=750 reference line passes directly through `$718`.
    let spec = TimelineBarsInput {
        categories: ["FY23", "FY24", "FY25", "FY26E", "FY27E", "FY28E"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        values: vec![540.0, 592.0, 646.0, 718.0, 801.0, 892.0],
        forecast_start: Some(3),
        actual_color: None,
        forecast_color: None,
        actual_label: None,
        forecast_label: None,
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("${:,.0f}").unwrap()),
        y_lim: Some((0.0, 1000.0)),
        show_values: true,
        legend_loc: Some(ChartLegendLoc::Top),
        legend_ncol: None,
        marks: vec![
            ChartMark::ReferenceLine(ReferenceLineMark {
                value: 750.0,
                label: Some("Prior plan".to_owned()),
                color: Some(ref_color),
                line_style: Some(StrokeStyle::Dashed),
            }),
            ChartMark::ReferenceLine(ReferenceLineMark {
                value: 300.0,
                label: None,
                color: Some(rgb(15, 77, 146)),
                line_style: Some(StrokeStyle::Dotted),
            }),
        ],
    };
    let vp = ChartViewport::new(pt(468.0), pt(260.0)).unwrap();
    let out = render_timeline_bars(&spec, vp, &theme, &shaper).unwrap();
    assert!(
        out.diagnostics.is_empty(),
        "expected 0 diagnostics, got {:?}",
        out.diagnostics
    );

    let lbl_718 = out
        .scene
        .primitives
        .iter()
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "$718" => Some(t),
            _ => None,
        })
        .expect("expected `$718` bar value label");
    let families: Vec<&str> = theme.font_families.iter().map(String::as_str).collect();
    let measured = shaper.measure_text(
        &lbl_718.content,
        &TextMeasureStyle {
            families: &families,
            size: lbl_718.size,
            weight: lbl_718.weight,
            italic: lbl_718.italic,
            letter_spacing: Pt::ZERO,
            tnum: lbl_718.tnum,
        },
    );
    let aabb_718 = Aabb::from_rect(
        chart_text_aabb(
            lbl_718.position,
            lbl_718.anchor,
            lbl_718.baseline,
            TextBoxMetrics::from_measured(&measured),
        )
        .unwrap(),
    );

    let clipped = clipped_children_for_plot(&out.scene.primitives, out.scene.plot_box);
    let broken_segs: Vec<(Point, Point)> = clipped
        .iter()
        .filter_map(|p| match p {
            ChartPrimitive::Line { start, end, stroke } if stroke.color == ref_color => {
                Some((*start, *end))
            }
            _ => None,
        })
        .collect();
    assert!(
        broken_segs.len() >= 2,
        "expected referenceLine at 750 to split around `$718`, got {} segment(s): {broken_segs:?}",
        broken_segs.len()
    );
    for (s, e) in &broken_segs {
        let seg = crate::charts::marks::Segment2D {
            x1: f64::from(s.x.get()),
            y1: f64::from(s.y.get()),
            x2: f64::from(e.x.get()),
            y2: f64::from(e.y.get()),
        };
        assert!(
            !crate::charts::marks::segment_intersects_aabb(seg, aabb_718),
            "referenceLine segment {seg:?} must not intersect `$718` label {aabb_718:?}"
        );
    }

    // Non-intersecting reference line at y=300 stays a single contiguous segment.
    let unbroken_count = clipped
        .iter()
        .filter(|p| {
            matches!(
                p,
                ChartPrimitive::Line { stroke, .. } if stroke.color == rgb(15, 77, 146)
            )
        })
        .count();
    assert_eq!(
        unbroken_count, 1,
        "unobstructed referenceLine must stay 1 segment"
    );
}

#[test]
fn c03_scenario_2_horizontal_reference_line_geometry_breaking_slots_and_clipping() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(460.0), pt(240.0)).unwrap();

    // 1. In-range vertical referenceLine picks TopRight when clear, flips to TopLeft near plot_right,
    //    and omits out-of-range mark while setting ChartClipState::Clipped under explicit xLim.
    let ref_mid_color = rgb(220, 38, 38);
    let ref_edge_color = rgb(16, 185, 129);
    let hb = HorizontalBarsInput {
        categories: ["Alpha", "Beta", "Gamma"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        values: vec![30.0, 60.0, 40.0],
        highlight_index: None,
        bar_color: None,
        highlight_color: None,
        bar_label: None,
        highlight_label: None,
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("{:.0f}").unwrap()),
        x_lim: Some((0.0, 100.0)),
        show_values: true,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: vec![
            ChartMark::ReferenceLine(ReferenceLineMark {
                value: 50.0,
                label: Some("Mid".to_owned()),
                color: Some(ref_mid_color),
                line_style: Some(StrokeStyle::Dotted),
            }),
            ChartMark::ReferenceLine(ReferenceLineMark {
                value: 98.0,
                label: Some("Cap Target".to_owned()),
                color: Some(ref_edge_color),
                line_style: Some(StrokeStyle::Dashed),
            }),
            ChartMark::ReferenceLine(ReferenceLineMark {
                value: 140.0,
                label: Some("OOR".to_owned()),
                color: Some(rgb(100, 100, 100)),
                line_style: None,
            }),
        ],
    };
    let out = render_horizontal_bars(&hb, vp, &theme, &shaper).unwrap();
    assert!(out.diagnostics.is_empty(), "{:?}", out.diagnostics);
    assert_eq!(out.scene.clip_state, ChartClipState::Clipped);

    let plot = out.scene.plot_box;
    let plot_top = f64::from(plot.y().get());
    let plot_bottom = plot_top + f64::from(plot.height().get());
    let plot_left = f64::from(plot.x().get());
    let plot_right = plot_left + f64::from(plot.width().get());
    let expected_mid_x = plot_left + 0.5 * f64::from(plot.width().get());

    let clipped = clipped_children_for_plot(&out.scene.primitives, plot);
    let mid_lines: Vec<_> = clipped
        .iter()
        .filter_map(|p| match p {
            ChartPrimitive::Line { start, end, stroke } if stroke.color == ref_mid_color => {
                Some((*start, *end, *stroke))
            }
            _ => None,
        })
        .collect();
    assert_eq!(mid_lines.len(), 1);
    let (ms, me, mstroke) = mid_lines[0];
    assert_eq!(mstroke.style, StrokeStyle::Dotted);
    assert!((f64::from(mstroke.width.get()) - 1.0).abs() < 1e-4);
    assert!((f64::from(ms.x.get()) - expected_mid_x).abs() < 0.05);
    assert!((f64::from(me.x.get()) - expected_mid_x).abs() < 0.05);
    assert!((f64::from(ms.y.get()) - plot_top).abs() < 0.05);
    assert!((f64::from(me.y.get()) - plot_bottom).abs() < 0.05);

    // Mid label uses TopRight slot (Start anchor, Hanging baseline, y = plot_top + 4.0, x = mid_x + 3.0).
    let mid_lbl = out
        .scene
        .primitives
        .iter()
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "Mid" => Some(t),
            _ => None,
        })
        .expect("expected Mid ref label");
    assert_eq!(mid_lbl.anchor, ChartTextAnchor::Start);
    assert_eq!(mid_lbl.baseline, ChartTextBaseline::Hanging);
    assert!((f64::from(mid_lbl.position.x.get()) - (expected_mid_x + 3.0)).abs() < 0.05);
    assert!((f64::from(mid_lbl.position.y.get()) - (plot_top + 4.0)).abs() < 0.05);
    // Clear of bars => no callout_fill backdrop pill emitted before Mid.
    assert!(
        !out.scene.primitives.iter().any(|p| matches!(
            p,
            ChartPrimitive::Rect { fill, radius, .. }
            if *fill == Some(theme.callout_fill) && (f64::from(radius.get()) - 1.5).abs() < 1e-3
        )),
        "clear horizontal referenceLine labels must not emit backdrop pills"
    );

    // Edge label near plot_right flips to TopLeft (End anchor, Hanging baseline, x = edge_x - 3.0).
    let expected_edge_x = plot_left + 0.98 * f64::from(plot.width().get());
    let edge_lbl = out
        .scene
        .primitives
        .iter()
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "Cap Target" => Some(t),
            _ => None,
        })
        .expect("expected Cap Target ref label");
    assert_eq!(edge_lbl.anchor, ChartTextAnchor::End);
    assert_eq!(edge_lbl.baseline, ChartTextBaseline::Hanging);
    assert!((f64::from(edge_lbl.position.x.get()) - (expected_edge_x - 3.0)).abs() < 0.05);
    assert!(f64::from(edge_lbl.position.x.get()) < plot_right);

    // Out-of-range mark is completely omitted.
    assert!(
        !out.scene
            .primitives
            .iter()
            .any(|p| matches!(p, ChartPrimitive::Text(t) if t.content == "OOR"))
    );

    // 2. Vertical line breaks around intersecting bar value label AND prior ref label,
    //    checking exact 0.5pt horizontal / 1.5pt vertical pads.
    let break_color = rgb(185, 28, 28);
    let prior_color = rgb(37, 99, 235);
    let hb_break = HorizontalBarsInput {
        categories: ["Top", "Middle", "Bottom"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        values: vec![20.0, 50.0, 20.0],
        highlight_index: None,
        bar_color: None,
        highlight_color: None,
        bar_label: None,
        highlight_label: None,
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("${:,.0f}M").unwrap()),
        x_lim: Some((0.0, 100.0)),
        show_values: true,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: vec![
            // Prior label extends rightward from x(49) into x(54).
            ChartMark::ReferenceLine(ReferenceLineMark {
                value: 49.0,
                label: Some("PriorWideLabel".to_owned()),
                color: Some(prior_color),
                line_style: Some(StrokeStyle::Solid),
            }),
            // Subsequent line at x(54) crosses both "PriorWideLabel" (near top) and "$50M" (middle bar label).
            ChartMark::ReferenceLine(ReferenceLineMark {
                value: 54.0,
                label: None,
                color: Some(break_color),
                line_style: Some(StrokeStyle::Solid),
            }),
        ],
    };
    let out_break = render_horizontal_bars(&hb_break, vp, &theme, &shaper).unwrap();
    let break_plot = out_break.scene.plot_box;
    let break_clipped = clipped_children_for_plot(&out_break.scene.primitives, break_plot);
    let segs: Vec<(Point, Point)> = break_clipped
        .iter()
        .filter_map(|p| match p {
            ChartPrimitive::Line { start, end, stroke } if stroke.color == break_color => {
                Some((*start, *end))
            }
            _ => None,
        })
        .collect();
    assert!(
        segs.len() >= 3,
        "expected vertical ref line at 54 to split around both prior ref label and `$50M`, got {segs:?}"
    );
    let lbl_50 = out_break
        .scene
        .primitives
        .iter()
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "$50M" => Some(t),
            _ => None,
        })
        .expect("expected $50M label");
    let aabb_50 = Aabb::from_rect(super::measure_chart_text_aabb(
        &shaper,
        &theme.font_families,
        lbl_50,
    ));
    let lbl_prior = out_break
        .scene
        .primitives
        .iter()
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "PriorWideLabel" => Some(t),
            _ => None,
        })
        .expect("expected PriorWideLabel");
    let aabb_prior = Aabb::from_rect(super::measure_chart_text_aabb(
        &shaper,
        &theme.font_families,
        lbl_prior,
    ));
    for (s, e) in &segs {
        let seg = Segment2D {
            x1: f64::from(s.x.get()),
            y1: f64::from(s.y.get()),
            x2: f64::from(e.x.get()),
            y2: f64::from(e.y.get()),
        };
        assert!(!segment_intersects_aabb(seg, aabb_50));
        assert!(!segment_intersects_aabb(seg, aabb_prior));
    }
    // Check 1.5pt vertical break pad directly around `$50M`.
    let gap_before = segs
        .iter()
        .map(|(_, e)| f64::from(e.y.get()))
        .filter(|&y| y <= aabb_50.top)
        .fold(f64::NEG_INFINITY, f64::max);
    let gap_after = segs
        .iter()
        .map(|(s, _)| f64::from(s.y.get()))
        .filter(|&y| y >= aabb_50.bottom)
        .fold(f64::INFINITY, f64::min);
    assert!((aabb_50.top - gap_before - 1.5).abs() < 0.05);
    assert!((gap_after - aabb_50.bottom - 1.5).abs() < 0.05);

    // 3. When all 4 slots overlap wide bars, emits opaque callout_fill backdrop pill (`radius = 1.5pt`).
    //    Also covers fallback to BottomRight when top half is occupied by full-width bars.
    let hb_bottom_clear = HorizontalBarsInput {
        categories: ["TopFull", "BotShort"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        values: vec![100.0, 10.0],
        highlight_index: None,
        bar_color: None,
        highlight_color: None,
        bar_label: None,
        highlight_label: None,
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("{:.0f}").unwrap()),
        x_lim: Some((0.0, 100.0)),
        show_values: false,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: vec![ChartMark::ReferenceLine(ReferenceLineMark {
            value: 50.0,
            label: Some("Avg".to_owned()),
            color: None,
            line_style: None,
        })],
    };
    let bot_vp = ChartViewport::new(pt(460.0), pt(105.0)).unwrap();
    let out_bot = render_horizontal_bars(&hb_bottom_clear, bot_vp, &theme, &shaper).unwrap();
    let avg_lbl = out_bot
        .scene
        .primitives
        .iter()
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "Avg" => Some(t),
            _ => None,
        })
        .expect("expected Avg label");
    assert_eq!(avg_lbl.baseline, ChartTextBaseline::Alphabetic);
    assert_eq!(avg_lbl.anchor, ChartTextAnchor::Start);

    // All-full dense bars force series_overlap_score > 0 across all 4 slots -> backdrop pill emitted.
    let tight_vp = ChartViewport::new(pt(420.0), pt(105.0)).unwrap();
    let hb_all_full = HorizontalBarsInput {
        categories: ["R1", "R2", "R3", "R4", "R5"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        values: vec![100.0; 5],
        highlight_index: None,
        bar_color: None,
        highlight_color: None,
        bar_label: None,
        highlight_label: None,
        axis_label: None,
        value_fmt: None,
        x_lim: Some((0.0, 100.0)),
        show_values: false,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: vec![ChartMark::ReferenceLine(ReferenceLineMark {
            value: 50.0,
            label: Some("OverBar".to_owned()),
            color: None,
            line_style: None,
        })],
    };
    let out_full = render_horizontal_bars(&hb_all_full, tight_vp, &theme, &shaper).unwrap();
    let has_backdrop = out_full.scene.primitives.iter().any(|p| {
        matches!(
            p,
            ChartPrimitive::Rect { fill, radius, stroke, .. }
            if *fill == Some(theme.callout_fill)
                && stroke.is_none()
                && (f64::from(radius.get()) - 1.5).abs() < 1e-3
        )
    });
    assert!(
        has_backdrop,
        "occluded horizontal referenceLine label must emit opaque callout_fill backdrop pill"
    );

    // 4. RefLabelSlot::BottomLeft fallback at regular viewport (ref_gap = 3.0pt):
    //    referenceLine near plot_right eliminates TopRight & BottomRight (plot_outside_area > 0),
    //    and a full-width top bar eliminates TopLeft (series_overlap > 0), leaving BottomLeft clear.
    let reg_bl_vp = ChartViewport::new(pt(460.0), pt(220.0)).unwrap();
    let hb_bl = HorizontalBarsInput {
        categories: ["R0", "R1", "R2", "R3", "R4", "R5"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        values: vec![100.0, 40.0, 40.0, 40.0, 40.0, 10.0],
        highlight_index: None,
        bar_color: None,
        highlight_color: None,
        bar_label: None,
        highlight_label: None,
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("{:.0f}").unwrap()),
        x_lim: Some((0.0, 100.0)),
        show_values: false,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: vec![ChartMark::ReferenceLine(ReferenceLineMark {
            value: 98.0,
            label: Some("BLTarget".to_owned()),
            color: None,
            line_style: None,
        })],
    };
    let out_bl = render_horizontal_bars(&hb_bl, reg_bl_vp, &theme, &shaper).unwrap();
    assert!(out_bl.diagnostics.is_empty(), "{:?}", out_bl.diagnostics);
    let bl_plot = out_bl.scene.plot_box;
    let bl_edge_x = f64::from(bl_plot.x().get()) + 0.98 * f64::from(bl_plot.width().get());
    let bl_plot_bottom = f64::from(bl_plot.y().get()) + f64::from(bl_plot.height().get());
    let bl_lbl = out_bl
        .scene
        .primitives
        .iter()
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "BLTarget" => Some(t),
            _ => None,
        })
        .expect("expected BLTarget label");
    assert_eq!(bl_lbl.anchor, ChartTextAnchor::End);
    assert_eq!(bl_lbl.baseline, ChartTextBaseline::Alphabetic);
    assert!((f64::from(bl_lbl.position.x.get()) - (bl_edge_x - 3.0)).abs() < 0.05);
    assert!((f64::from(bl_lbl.position.y.get()) - (bl_plot_bottom - 4.0)).abs() < 0.05);

    // 5. Bracket the 0.5pt horizontal (perpendicular) break pad around a bar value label's AABB
    //    (regular stroke_w = 1.0pt => band_half = 0.5 * 1.0 + 0.5 = 1.0pt).
    let base_pad = HorizontalBarsInput {
        categories: ["Top", "Mid", "Bot"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        values: vec![10.0, 40.0, 10.0],
        highlight_index: None,
        bar_color: None,
        highlight_color: None,
        bar_label: None,
        highlight_label: None,
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("${:,.0f}M").unwrap()),
        x_lim: Some((0.0, 100.0)),
        show_values: true,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: Vec::new(),
    };
    let out_pad_base = render_horizontal_bars(&base_pad, reg_bl_vp, &theme, &shaper).unwrap();
    let pad_plot = out_pad_base.scene.plot_box;
    let pad_left = f64::from(pad_plot.x().get());
    let pad_w = f64::from(pad_plot.width().get());
    let pad_top = f64::from(pad_plot.y().get());
    let pad_bottom = pad_top + f64::from(pad_plot.height().get());
    let lbl_40 = out_pad_base
        .scene
        .primitives
        .iter()
        .find_map(|p| match p {
            ChartPrimitive::Text(t)
                if t.content == "$40M" && t.anchor == ChartTextAnchor::Start =>
            {
                Some(t)
            }
            _ => None,
        })
        .expect("expected $40M bar value label");
    let aabb_40 = Aabb::from_rect(super::measure_chart_text_aabb(
        &shaper,
        &theme.font_families,
        lbl_40,
    ));
    let val_inside = ((aabb_40.right + 0.85 - pad_left) / pad_w) * 100.0;
    let val_outside = ((aabb_40.right + 1.15 - pad_left) / pad_w) * 100.0;
    let inside_color = rgb(220, 38, 38);
    let outside_color = rgb(37, 99, 235);
    let mut bracket = base_pad;
    bracket.marks = vec![
        ChartMark::ReferenceLine(ReferenceLineMark {
            value: val_inside,
            label: None,
            color: Some(inside_color),
            line_style: Some(StrokeStyle::Solid),
        }),
        ChartMark::ReferenceLine(ReferenceLineMark {
            value: val_outside,
            label: None,
            color: Some(outside_color),
            line_style: Some(StrokeStyle::Solid),
        }),
    ];
    let out_bracket = render_horizontal_bars(&bracket, reg_bl_vp, &theme, &shaper).unwrap();
    assert_eq!(out_bracket.scene.plot_box, pad_plot);
    let br_clipped = clipped_children_for_plot(&out_bracket.scene.primitives, pad_plot);
    let inside_segs: Vec<_> = br_clipped
        .iter()
        .filter_map(|p| match p {
            ChartPrimitive::Line { start, end, stroke } if stroke.color == inside_color => {
                Some((*start, *end))
            }
            _ => None,
        })
        .collect();
    let outside_segs: Vec<_> = br_clipped
        .iter()
        .filter_map(|p| match p {
            ChartPrimitive::Line { start, end, stroke } if stroke.color == outside_color => {
                Some((*start, *end))
            }
            _ => None,
        })
        .collect();
    assert_eq!(
        inside_segs.len(),
        2,
        "vertical line at label.right + 0.85pt (< 1.0pt band_half) must break into 2 segments"
    );
    assert_eq!(
        outside_segs.len(),
        1,
        "vertical line at label.right + 1.15pt (> 1.0pt band_half) must remain 1 contiguous segment"
    );
    assert!((f64::from(outside_segs[0].0.y.get()) - pad_top).abs() < 0.05);
    assert!((f64::from(outside_segs[0].1.y.get()) - pad_bottom).abs() < 0.05);
}

#[test]
fn c03_scenario_3_horizontal_callout_transposed_anchor_obstacles_and_clipping() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(480.0), pt(260.0)).unwrap();

    // 1. Transposed anchor (value_scale.map(val), category_scale.center(idx)), obstacle avoidance
    //    (bars, value labels, corner legend, prior callout), and out-of-range clipping.
    let accent = rgb(220, 38, 38);
    let hb = HorizontalBarsInput {
        categories: ["Row A", "Row B", "Row C", "Row D"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        values: vec![30.0, 45.0, 25.0, 20.0],
        highlight_index: Some(1),
        bar_color: None,
        highlight_color: None,
        bar_label: Some("Peers".to_owned()),
        highlight_label: Some("Focus".to_owned()),
        axis_label: Some("Score".to_owned()),
        value_fmt: Some(ValueFormatSpec::parse("{:.0f}").unwrap()),
        x_lim: Some((0.0, 100.0)),
        show_values: true,
        legend_loc: Some(ChartLegendLoc::UpperRight),
        legend_ncol: None,
        marks: vec![
            ChartMark::Callout(CalloutMark {
                category_index: 1,
                value: 45.0,
                text: "Peak".to_owned(),
                color: Some(accent),
            }),
            ChartMark::Callout(CalloutMark {
                category_index: 2,
                value: 25.0,
                text: "Secondary".to_owned(),
                color: None,
            }),
            ChartMark::Callout(CalloutMark {
                category_index: 0,
                value: 150.0,
                text: "ClippedOut".to_owned(),
                color: None,
            }),
        ],
    };
    let out = render_horizontal_bars(&hb, vp, &theme, &shaper).unwrap();
    assert!(out.diagnostics.is_empty(), "{:?}", out.diagnostics);
    assert_eq!(out.scene.clip_state, ChartClipState::Clipped);

    let plot = out.scene.plot_box;
    let band = crate::charts::BandScale::new(
        &hb.categories,
        (plot.y(), plot.bottom().unwrap()),
        crate::charts::HORIZONTAL_BARS_BAND_PADDING,
    )
    .unwrap();
    let expected_ax = f64::from(plot.x().get()) + 0.45 * f64::from(plot.width().get());
    let expected_ay = f64::from(band.center(1).unwrap().get());

    let clipped = clipped_children_for_plot(&out.scene.primitives, plot);
    let dot = clipped
        .iter()
        .find_map(|p| match p {
            ChartPrimitive::Circle { center, fill, .. } if *fill == Some(accent) => Some(*center),
            _ => None,
        })
        .expect("expected Peak callout dot");
    assert!((f64::from(dot.x.get()) - expected_ax).abs() < 0.05);
    assert!((f64::from(dot.y.get()) - expected_ay).abs() < 0.05);

    let leader_start = clipped
        .iter()
        .find_map(|p| match p {
            ChartPrimitive::Line { start, stroke, .. } if stroke.color == accent => Some(*start),
            _ => None,
        })
        .expect("expected Peak leader line");
    assert_eq!(leader_start, dot);

    // Out-of-range callout is omitted.
    assert!(
        !out.scene
            .primitives
            .iter()
            .any(|p| matches!(p, ChartPrimitive::Text(t) if t.content == "ClippedOut"))
    );

    // 2. Crowded small horizontal chart forces residual overlap / viewport exit -> CHART_LABEL_COLLISION.
    let cramped_vp = ChartViewport::new(pt(210.0), pt(120.0)).unwrap();
    let hb_cramped = HorizontalBarsInput {
        categories: ["A", "B", "C"].into_iter().map(str::to_owned).collect(),
        values: vec![95.0, 95.0, 95.0],
        highlight_index: None,
        bar_color: None,
        highlight_color: None,
        bar_label: None,
        highlight_label: None,
        axis_label: None,
        value_fmt: None,
        x_lim: Some((0.0, 100.0)),
        show_values: false,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: vec![ChartMark::Callout(CalloutMark {
            category_index: 1,
            value: 50.0,
            text: "Very Long Unavoidable Callout Card Text".to_owned(),
            color: None,
        })],
    };
    let out_cramped = render_horizontal_bars(&hb_cramped, cramped_vp, &theme, &shaper).unwrap();
    assert!(
        out_cramped.diagnostics.iter().any(|d| {
            d.code == DiagnosticCode::ChartLabelCollision
                && d.message.starts_with("chart labels overlap")
        }),
        "expected CHART_LABEL_COLLISION on cramped horizontal callout, got {:?}",
        out_cramped.diagnostics
    );
}
