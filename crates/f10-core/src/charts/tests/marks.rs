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
            label_placement: None,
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
            label_placement: None,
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
                label_placement: None,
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

    // Target dots (`2.5pt` regular + halo) and `0.75pt` leader lines emit unclipped so leaders
    // remain unsevered when cards land outside `plot_box`.
    let target_dots = out_ok
        .scene
        .primitives
        .iter()
        .filter(|p| {
            matches!(
                p,
                ChartPrimitive::Circle { center, radius, stroke: Some(st), .. }
                if (radius.get() - 2.5).abs() < 1e-3
                    && st.color == theme.marker_halo_color
                    && !(f64::from(center.x.get()) >= legend_aabb.left
                        && f64::from(center.x.get()) <= legend_aabb.right
                        && f64::from(center.y.get()) >= legend_aabb.top
                        && f64::from(center.y.get()) <= legend_aabb.bottom)
            )
        })
        .count();
    assert_eq!(target_dots, 2, "expected 2 unclipped callout target dots");
    let leaders = out_ok
        .scene
        .primitives
        .iter()
        .filter(|p| {
            matches!(
                p,
                ChartPrimitive::Line { stroke, .. }
                if (stroke.width.get() - 0.75).abs() < 1e-3 && stroke.color != theme.axis_color
            )
        })
        .count();
    assert_eq!(leaders, 2, "expected 2 unclipped callout leader lines");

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
    let (leader_start, leader_end) = out_ray
        .scene
        .primitives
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
                label_placement: None,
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
            label_placement: None,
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
            label_placement: None,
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
            label_placement: None,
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
                label_placement: None,
                color: None,
                line_style: None,
            }),
            ChartMark::ReferenceLine(ReferenceLineMark {
                value: 75.0,
                label: Some("Cap B".to_owned()),
                label_placement: None,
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
            label_placement: None,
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
            label_placement: None,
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
    let (start, end) = out
        .scene
        .primitives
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
                label_placement: None,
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
    let (start, end) = out
        .scene
        .primitives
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
            label_placement: None,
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
            // Reference line must skip its own backdrop pill when breaking segments (render.rs).
            let occ_clipped =
                clipped_children_for_plot(&out_occ.scene.primitives, out_occ.scene.plot_box);
            let spans_own_pill = occ_clipped.iter().any(|p| match p {
                ChartPrimitive::Line { start, end, stroke }
                    if stroke.color == theme.reference_line_color
                        && stroke.style == StrokeStyle::Dashed =>
                {
                    let seg_lo = f64::from(start.x.get()).min(f64::from(end.x.get()));
                    let seg_hi = f64::from(start.x.get()).max(f64::from(end.x.get()));
                    seg_lo <= pill.left + 1e-3 && seg_hi >= pill.right - 1e-3
                }
                _ => false,
            });
            assert!(
                spans_own_pill,
                "occluded referenceLine must not gap-break around its own backdrop pill {pill:?}"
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
            label_placement: None,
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
                label_placement: None,
                color: Some(ref_color),
                line_style: Some(StrokeStyle::Dashed),
            }),
            ChartMark::ReferenceLine(ReferenceLineMark {
                value: 300.0,
                label: None,
                label_placement: None,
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
                label_placement: None,
                color: Some(ref_mid_color),
                line_style: Some(StrokeStyle::Dotted),
            }),
            ChartMark::ReferenceLine(ReferenceLineMark {
                value: 98.0,
                label: Some("Cap Target".to_owned()),
                label_placement: None,
                color: Some(ref_edge_color),
                line_style: Some(StrokeStyle::Dashed),
            }),
            ChartMark::ReferenceLine(ReferenceLineMark {
                value: 140.0,
                label: Some("OOR".to_owned()),
                label_placement: None,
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
                label_placement: None,
                color: Some(prior_color),
                line_style: Some(StrokeStyle::Solid),
            }),
            // Subsequent line at x(54) crosses both "PriorWideLabel" (near top) and "$50M" (middle bar label).
            ChartMark::ReferenceLine(ReferenceLineMark {
                value: 54.0,
                label: None,
                label_placement: None,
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
            label_placement: None,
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
            label_placement: None,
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
            label_placement: None,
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
            label_placement: None,
            color: Some(inside_color),
            line_style: Some(StrokeStyle::Solid),
        }),
        ChartMark::ReferenceLine(ReferenceLineMark {
            value: val_outside,
            label: None,
            label_placement: None,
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

    let dot = out
        .scene
        .primitives
        .iter()
        .find_map(|p| match p {
            ChartPrimitive::Circle { center, fill, .. } if *fill == Some(accent) => Some(*center),
            _ => None,
        })
        .expect("expected Peak callout dot");
    assert!((f64::from(dot.x.get()) - expected_ax).abs() < 0.05);
    assert!((f64::from(dot.y.get()) - expected_ay).abs() < 0.05);

    let leader_start = out
        .scene
        .primitives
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

#[test]
fn c05_scenario_2_programmatic_validate_marks_and_domain_values_parity() {
    use crate::charts::marks::{DEFAULT_BAND_OPACITY, scale_rgba_alpha};
    use crate::charts::{
        BandMark, BandSpan, ChartMarkerShape, FootballFieldInput, FootballFieldRangeInput,
        MarkLabelPlacement, PointMarkerMark, VarianceBridgeInput, VarianceBridgeStepInput,
        render_football_field, render_variance_bridge,
    };
    use crate::spec::{BridgeStepKind, Rgba};

    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(360.0), pt(220.0)).unwrap();

    // scale_rgba_alpha check for default opacity & #RRGGBBAA literal.
    assert_eq!(
        scale_rgba_alpha(
            Rgba {
                r: 10,
                g: 20,
                b: 30,
                a: 255
            },
            DEFAULT_BAND_OPACITY
        )
        .a,
        31
    );
    assert_eq!(
        scale_rgba_alpha(
            Rgba {
                r: 10,
                g: 20,
                b: 30,
                a: 128
            },
            0.5
        )
        .a,
        64
    );
    assert_eq!(
        scale_rgba_alpha(
            Rgba {
                r: 10,
                g: 20,
                b: 30,
                a: 200
            },
            0.0
        )
        .a,
        0
    );

    // collect_mark_domain_values: ReferenceLine -> [v], ValueBand -> [s, e], CategoryBand -> [],
    // PointMarker -> [v], Callout -> [v], with -0.0 normalized to +0.0.
    let domain_vals = collect_mark_domain_values(&[
        ChartMark::ReferenceLine(ReferenceLineMark {
            value: -0.0,
            label: None,
            label_placement: None,
            color: None,
            line_style: None,
        }),
        ChartMark::Band(BandMark {
            span: BandSpan::Value {
                start: -0.0,
                end: 42.0,
            },
            label: None,
            label_placement: None,
            color: None,
            opacity: None,
            edge_style: None,
        }),
        ChartMark::Band(BandMark {
            span: BandSpan::Category {
                start_index: 0,
                end_index: 1,
            },
            label: None,
            label_placement: None,
            color: None,
            opacity: None,
            edge_style: None,
        }),
        ChartMark::PointMarker(PointMarkerMark {
            category_index: 0,
            value: -0.0,
            shape: Some(ChartMarkerShape::Plus),
            label: None,
            label_placement: None,
            color: None,
        }),
        ChartMark::Callout(CalloutMark {
            category_index: 0,
            value: 99.0,
            text: "Note".to_owned(),
            color: None,
        }),
    ])
    .unwrap();
    assert_eq!(domain_vals, vec![0.0, 0.0, 42.0, 0.0, 99.0]);
    for &idx in &[0, 1, 3] {
        assert_eq!(domain_vals[idx].to_bits(), 0.0_f64.to_bits());
    }

    // Invalid programmatic marks fail fast with ChartError::InvalidInput { field: "marks", .. }.
    let invalid_marks = vec![
        ChartMark::ReferenceLine(ReferenceLineMark {
            value: 10.0,
            label: None,
            label_placement: Some(MarkLabelPlacement::Inline),
            color: None,
            line_style: None,
        }),
        ChartMark::ReferenceLine(ReferenceLineMark {
            value: 10.0,
            label: None,
            label_placement: Some(MarkLabelPlacement::Legend),
            color: None,
            line_style: None,
        }),
        ChartMark::Band(BandMark {
            span: BandSpan::Value {
                start: 10.0,
                end: 10.0,
            },
            label: None,
            label_placement: None,
            color: None,
            opacity: None,
            edge_style: None,
        }),
        ChartMark::Band(BandMark {
            span: BandSpan::Value {
                start: 20.0,
                end: 10.0,
            },
            label: None,
            label_placement: None,
            color: None,
            opacity: None,
            edge_style: None,
        }),
        ChartMark::Band(BandMark {
            span: BandSpan::Value {
                start: f64::NAN,
                end: 10.0,
            },
            label: None,
            label_placement: None,
            color: None,
            opacity: None,
            edge_style: None,
        }),
        ChartMark::Band(BandMark {
            span: BandSpan::Category {
                start_index: 2,
                end_index: 0,
            },
            label: None,
            label_placement: None,
            color: None,
            opacity: None,
            edge_style: None,
        }),
        ChartMark::Band(BandMark {
            span: BandSpan::Category {
                start_index: 0,
                end_index: 2,
            },
            label: None,
            label_placement: None,
            color: None,
            opacity: None,
            edge_style: None,
        }),
        ChartMark::Band(BandMark {
            span: BandSpan::Category {
                start_index: 1,
                end_index: 0,
            },
            label: None,
            label_placement: None,
            color: None,
            opacity: None,
            edge_style: None,
        }),
        ChartMark::Band(BandMark {
            span: BandSpan::Value {
                start: 0.0,
                end: 10.0,
            },
            label: None,
            label_placement: Some(MarkLabelPlacement::Legend),
            color: None,
            opacity: None,
            edge_style: None,
        }),
        ChartMark::Band(BandMark {
            span: BandSpan::Value {
                start: 0.0,
                end: 10.0,
            },
            label: Some("   ".to_owned()),
            label_placement: None,
            color: None,
            opacity: None,
            edge_style: None,
        }),
        ChartMark::Band(BandMark {
            span: BandSpan::Value {
                start: 0.0,
                end: 10.0,
            },
            label: Some("A\nB".to_owned()),
            label_placement: None,
            color: None,
            opacity: None,
            edge_style: None,
        }),
        ChartMark::Band(BandMark {
            span: BandSpan::Value {
                start: 0.0,
                end: 10.0,
            },
            label: None,
            label_placement: None,
            color: None,
            opacity: Some(-0.01),
            edge_style: None,
        }),
        ChartMark::Band(BandMark {
            span: BandSpan::Value {
                start: 0.0,
                end: 10.0,
            },
            label: None,
            label_placement: None,
            color: None,
            opacity: Some(1.01),
            edge_style: None,
        }),
        ChartMark::Band(BandMark {
            span: BandSpan::Value {
                start: 0.0,
                end: 10.0,
            },
            label: None,
            label_placement: None,
            color: None,
            opacity: Some(f32::NAN),
            edge_style: None,
        }),
        ChartMark::PointMarker(PointMarkerMark {
            category_index: 2,
            value: 5.0,
            shape: None,
            label: None,
            label_placement: None,
            color: None,
        }),
        ChartMark::PointMarker(PointMarkerMark {
            category_index: 0,
            value: f64::INFINITY,
            shape: None,
            label: None,
            label_placement: None,
            color: None,
        }),
        ChartMark::PointMarker(PointMarkerMark {
            category_index: 0,
            value: 5.0,
            shape: None,
            label: None,
            label_placement: Some(MarkLabelPlacement::Inline),
            color: None,
        }),
        ChartMark::PointMarker(PointMarkerMark {
            category_index: 0,
            value: 5.0,
            shape: None,
            label: Some("\t".to_owned()),
            label_placement: None,
            color: None,
        }),
    ];

    for bad_mark in invalid_marks {
        let tb = TimelineBarsInput {
            categories: vec!["A".to_owned(), "B".to_owned()],
            values: vec![10.0, 20.0],
            forecast_start: None,
            actual_color: None,
            forecast_color: None,
            actual_label: None,
            forecast_label: None,
            axis_label: None,
            value_fmt: None,
            y_lim: None,
            show_values: false,
            legend_loc: None,
            legend_ncol: None,
            marks: vec![bad_mark.clone()],
        };
        let err = render_timeline_bars(&tb, vp, &theme, &shaper).unwrap_err();
        assert!(
            matches!(err, ChartError::InvalidInput { field: "marks", .. }),
            "expected marks InvalidInput for {bad_mark:?}, got {err:?}"
        );
    }

    // Also verify varianceBridge and footballField enforce slot bounds directly.
    let vb = VarianceBridgeInput {
        steps: vec![VarianceBridgeStepInput {
            label: "S0".to_owned(),
            kind: BridgeStepKind::Total,
            value: 10.0,
        }],
        total_color: None,
        positive_color: None,
        negative_color: None,
        total_label: None,
        positive_label: None,
        negative_label: None,
        axis_label: None,
        value_fmt: None,
        y_lim: None,
        show_values: false,
        legend_loc: None,
        legend_ncol: None,
        marks: vec![ChartMark::PointMarker(PointMarkerMark {
            category_index: 1,
            value: 10.0,
            shape: None,
            label: None,
            label_placement: None,
            color: None,
        })],
    };
    assert!(matches!(
        render_variance_bridge(&vb, vp, &theme, &shaper),
        Err(ChartError::InvalidInput { field: "marks", .. })
    ));

    let ff = FootballFieldInput {
        ranges: vec![FootballFieldRangeInput {
            label: "R0".to_owned(),
            low: 10.0,
            high: 20.0,
            midpoint: None,
            color: None,
        }],
        bar_color: None,
        midpoint_color: None,
        range_label: None,
        midpoint_label: None,
        axis_label: None,
        value_fmt: None,
        x_lim: None,
        domain_mode: None,
        show_values: false,
        legend_loc: None,
        legend_ncol: None,
        marks: vec![ChartMark::Band(BandMark {
            span: BandSpan::Category {
                start_index: 0,
                end_index: 1,
            },
            label: None,
            label_placement: None,
            color: None,
            opacity: None,
            edge_style: None,
        })],
    };
    assert!(matches!(
        render_football_field(&ff, vp, &theme, &shaper),
        Err(ChartError::InvalidInput { field: "marks", .. })
    ));
}

#[test]
fn c05_scenario_3_value_band_vertical_and_horizontal_zorder_opacity_edges_and_labels() {
    use super::measure_chart_text_aabb;
    use crate::charts::marks::scale_rgba_alpha;
    use crate::charts::{
        BandMark, BandSpan, DEFAULT_BAND_OPACITY, FootballFieldInput, FootballFieldRangeInput,
        render_football_field,
    };
    use crate::spec::Rgba;

    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let regular_vp = ChartViewport::new(pt(420.0), pt(260.0)).unwrap();
    let compact_vp = ChartViewport::new(pt(240.0), pt(160.0)).unwrap();

    // 1. Vertical timelineBars: auto-domain expands to enclose band [150, 260], default opacity 0.12,
    //    literal #RRGGBBAA scaled identically, opacity 0.0 omits fill Rect but retains edge lines,
    //    band fills + edges appear inside single ClipRect strictly BEFORE series bar rects.
    let base_alpha_color = Rgba {
        r: 37,
        g: 99,
        b: 235,
        a: 160,
    };
    let tb = TimelineBarsInput {
        categories: ["Q1", "Q2", "Q3"].into_iter().map(str::to_owned).collect(),
        values: vec![40.0, 60.0, 80.0],
        forecast_start: None,
        actual_color: None,
        forecast_color: None,
        actual_label: None,
        forecast_label: None,
        axis_label: None,
        value_fmt: None,
        y_lim: None,
        show_values: false,
        legend_loc: None,
        legend_ncol: None,
        marks: vec![
            ChartMark::Band(BandMark {
                span: BandSpan::Value {
                    start: 150.0,
                    end: 260.0,
                },
                label: Some("Wide Zone".to_owned()),
                label_placement: None,
                color: None,
                opacity: None,
                edge_style: Some(StrokeStyle::Dashed),
            }),
            ChartMark::Band(BandMark {
                span: BandSpan::Value {
                    start: 110.0,
                    end: 114.0,
                },
                label: Some("Thin".to_owned()),
                label_placement: None,
                color: Some(base_alpha_color),
                opacity: Some(0.5),
                edge_style: None,
            }),
            ChartMark::Band(BandMark {
                span: BandSpan::Value {
                    start: 20.0,
                    end: 30.0,
                },
                label: None,
                label_placement: None,
                color: Some(rgb(220, 38, 38)),
                opacity: Some(0.0),
                edge_style: Some(StrokeStyle::Dotted),
            }),
        ],
    };
    let out = render_timeline_bars(&tb, regular_vp, &theme, &shaper).unwrap();
    assert_eq!(out.scene.clip_state, ChartClipState::Unclipped);

    // Exactly one ClipRect wrapper for plot_box.
    let clip_count = out
        .scene
        .primitives
        .iter()
        .filter(
            |p| matches!(p, ChartPrimitive::ClipRect { rect, .. } if *rect == out.scene.plot_box),
        )
        .count();
    assert_eq!(clip_count, 1);

    let clipped = clipped_children_for_plot(&out.scene.primitives, out.scene.plot_box);
    // Expected prefix:
    //   [0] Wide Zone fill Rect (default reference_line_color @ 0.12 -> a=31)
    //   [1] Wide Zone start edge Line (0.75pt dashed, full reference_line_color)
    //   [2] Wide Zone end edge Line (0.75pt dashed, full reference_line_color)
    //   [3] Thin fill Rect (base_alpha_color @ 0.5 -> a=80)
    //   [4] Zero-opacity start edge Line (0.75pt dotted, rgb(220,38,38)) — NO fill Rect!
    //   [5] Zero-opacity end edge Line
    //   [6..] Series bar Rects (theme.actual_color)
    let first_bar_idx = clipped
        .iter()
        .position(
            |p| matches!(p, ChartPrimitive::Rect { fill, .. } if *fill == Some(theme.actual_color)),
        )
        .expect("expected series bar rect");
    assert_eq!(
        first_bar_idx,
        6,
        "clipped prefix was {:?}",
        &clipped[..first_bar_idx]
    );

    let expected_default_fill = scale_rgba_alpha(theme.actual_color, DEFAULT_BAND_OPACITY);
    let ChartPrimitive::Rect {
        rect: wide_rect,
        radius,
        fill,
        stroke,
    } = clipped[0]
    else {
        panic!("expected Wide Zone fill rect at index 0");
    };
    assert_eq!(radius, Pt::ZERO);
    assert_eq!(fill, Some(expected_default_fill));
    assert!(stroke.is_none());
    assert_eq!(wide_rect.x(), out.scene.plot_box.x());
    assert_eq!(wide_rect.width(), out.scene.plot_box.width());

    for edge_idx in [1, 2] {
        let ChartPrimitive::Line { stroke, .. } = clipped[edge_idx] else {
            panic!("expected Wide Zone edge line at {edge_idx}");
        };
        assert_eq!(stroke.color, theme.actual_color);
        assert!((f64::from(stroke.width.get()) - 0.75).abs() < 1e-4);
        assert_eq!(stroke.style, StrokeStyle::Dashed);
    }

    let ChartPrimitive::Rect {
        rect: thin_rect,
        fill: thin_fill,
        ..
    } = clipped[3]
    else {
        panic!("expected Thin band fill rect at index 3");
    };
    assert_eq!(thin_fill, Some(scale_rgba_alpha(base_alpha_color, 0.5)));
    assert_eq!(thin_fill.unwrap().a, 80);

    // No zero-alpha fill rect emitted for opacity == 0.0 band.
    assert!(!clipped.iter().any(|p| matches!(
        p,
        ChartPrimitive::Rect { fill: Some(c), .. } if c.r == 220 && c.g == 38 && c.b == 38
    )));

    // Wide Zone inline label is strictly inside wide_rect; Thin inline label is outside thin_rect.
    let wide_txt = out
        .scene
        .primitives
        .iter()
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "Wide Zone" => Some(t),
            _ => None,
        })
        .expect("expected Wide Zone inline label");
    assert_eq!(wide_txt.color, theme.actual_color);
    assert_eq!(wide_txt.weight, 500);
    let wide_lbl_aabb = Aabb::from_rect(measure_chart_text_aabb(
        &shaper,
        &theme.font_families,
        wide_txt,
    ));
    let wide_band_aabb = Aabb::from_rect(wide_rect);
    assert!(
        wide_lbl_aabb.top >= wide_band_aabb.top - 1e-3
            && wide_lbl_aabb.bottom <= wide_band_aabb.bottom + 1e-3,
        "wide label {wide_lbl_aabb:?} should sit inside {wide_band_aabb:?}"
    );

    let thin_txt = out
        .scene
        .primitives
        .iter()
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "Thin" => Some(t),
            _ => None,
        })
        .expect("expected Thin inline label");
    let thin_lbl_aabb = Aabb::from_rect(measure_chart_text_aabb(
        &shaper,
        &theme.font_families,
        thin_txt,
    ));
    let thin_band_aabb = Aabb::from_rect(thin_rect);
    assert!(
        thin_lbl_aabb.bottom <= thin_band_aabb.top || thin_lbl_aabb.top >= thin_band_aabb.bottom,
        "thin label {thin_lbl_aabb:?} should sit outside {thin_band_aabb:?}"
    );

    // Compact viewport uses 0.5pt band edge stroke width.
    let out_compact = render_timeline_bars(&tb, compact_vp, &theme, &shaper).unwrap();
    let clipped_compact =
        clipped_children_for_plot(&out_compact.scene.primitives, out_compact.scene.plot_box);
    let ChartPrimitive::Line {
        stroke: c_stroke, ..
    } = clipped_compact[1]
    else {
        panic!("expected compact edge line");
    };
    assert!((f64::from(c_stroke.width.get()) - 0.5).abs() < 1e-4);

    // 2. Backdrop pill emitted iff inline band label overlaps series bar.
    let tb_overlap = TimelineBarsInput {
        categories: vec!["Q1".to_owned(), "Q2".to_owned()],
        values: vec![100.0, 100.0],
        forecast_start: None,
        actual_color: None,
        forecast_color: None,
        actual_label: None,
        forecast_label: None,
        axis_label: None,
        value_fmt: None,
        y_lim: Some((0.0, 100.0)),
        show_values: false,
        legend_loc: None,
        legend_ncol: None,
        marks: vec![ChartMark::Band(BandMark {
            span: BandSpan::Value {
                start: 10.0,
                end: 90.0,
            },
            label: Some("Overlapping Wide Label Text Across Bars".to_owned()),
            label_placement: None,
            color: Some(rgb(37, 99, 235)),
            opacity: Some(0.15),
            edge_style: None,
        })],
    };
    let out_ov = render_timeline_bars(&tb_overlap, regular_vp, &theme, &shaper).unwrap();
    assert!(
        out_ov.scene.primitives.iter().any(|p| matches!(
            p,
            ChartPrimitive::Rect { fill, stroke: None, radius, .. }
                if *fill == Some(theme.callout_fill) && radius.is_positive()
        )),
        "expected callout_fill backdrop pill behind series-overlapping band label"
    );
    // Clean Wide Zone / Thin band labels above bars emit zero backdrop pills.
    assert!(
        !out.scene.primitives.iter().any(|p| matches!(
            p,
            ChartPrimitive::Rect { fill, stroke: None, radius, .. }
                if *fill == Some(theme.callout_fill) && radius.is_positive()
        )),
        "unexpected backdrop pill on non-overlapping band labels"
    );

    // 3. Horizontal chart (`footballField`) value band produces VerticalStrip behind range bars.
    let ff = FootballFieldInput {
        ranges: vec![
            FootballFieldRangeInput {
                label: "DCF".to_owned(),
                low: 80.0,
                high: 120.0,
                midpoint: Some(100.0),
                color: None,
            },
            FootballFieldRangeInput {
                label: "Comps".to_owned(),
                low: 90.0,
                high: 115.0,
                midpoint: None,
                color: None,
            },
        ],
        bar_color: None,
        midpoint_color: None,
        range_label: None,
        midpoint_label: None,
        axis_label: None,
        value_fmt: None,
        x_lim: None,
        domain_mode: None,
        show_values: false,
        legend_loc: None,
        legend_ncol: None,
        marks: vec![ChartMark::Band(BandMark {
            span: BandSpan::Value {
                start: 100.0,
                end: 160.0,
            },
            label: Some("Ask".to_owned()),
            label_placement: None,
            color: Some(rgb(16, 185, 129)),
            opacity: Some(0.2),
            edge_style: Some(StrokeStyle::Solid),
        })],
    };
    let ff_out = render_football_field(&ff, regular_vp, &theme, &shaper).unwrap();
    let ff_clipped = clipped_children_for_plot(&ff_out.scene.primitives, ff_out.scene.plot_box);
    let ChartPrimitive::Rect { rect: ff_band, .. } = ff_clipped[0] else {
        panic!("expected vertical-strip band rect first in footballField");
    };
    assert_eq!(ff_band.y(), ff_out.scene.plot_box.y());
    assert_eq!(ff_band.height(), ff_out.scene.plot_box.height());
    // Tick label >= 160 proves auto-domain enclosed value band.
    assert!(ff_out.scene.primitives.iter().any(|p| matches!(
        p,
        ChartPrimitive::Text(t) if t.content == "160"
    )));

    // Wide VerticalStrip inline label ("Ask") sits strictly inside [ff_band.left, ff_band.right]
    // at TopLeft (`Start` anchored at `band.left + 3.0pt`).
    let ff_band_aabb = Aabb::from_rect(ff_band);
    let ask_txt = ff_out
        .scene
        .primitives
        .iter()
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "Ask" => Some(t),
            _ => None,
        })
        .expect("expected wide VerticalStrip inline label `Ask`");
    assert_eq!(ask_txt.anchor, ChartTextAnchor::Start);
    assert_eq!(ask_txt.baseline, ChartTextBaseline::Hanging);
    assert!((f64::from(ask_txt.position.x.get()) - (ff_band_aabb.left + 3.0)).abs() < 1e-3);
    let ask_aabb = Aabb::from_rect(measure_chart_text_aabb(
        &shaper,
        &theme.font_families,
        ask_txt,
    ));
    assert!(
        ask_aabb.left >= ff_band_aabb.left && ask_aabb.right <= ff_band_aabb.right,
        "wide VerticalStrip label {ask_aabb:?} must lie strictly inside {ff_band_aabb:?}"
    );

    // Narrow/thin VerticalStrip inline labels sit strictly outside [band.left, band.right]:
    // interior thin strip chooses TopRight (`Start` at `band.right + 3.0pt`), while right-edge
    // thin strip flips to TopLeft (`End` at `band.left - 3.0pt`) to stay inside plot_box.
    let thin_ff = FootballFieldInput {
        x_lim: Some((80.0, 160.0)),
        marks: vec![
            ChartMark::Band(BandMark {
                span: BandSpan::Value {
                    start: 100.0,
                    end: 101.0,
                },
                label: Some("ThinAsk".to_owned()),
                label_placement: None,
                color: Some(rgb(37, 99, 235)),
                opacity: Some(0.2),
                edge_style: None,
            }),
            ChartMark::Band(BandMark {
                span: BandSpan::Value {
                    start: 159.0,
                    end: 160.0,
                },
                label: Some("EdgeAsk".to_owned()),
                label_placement: None,
                color: Some(rgb(16, 185, 129)),
                opacity: Some(0.2),
                edge_style: None,
            }),
        ],
        ..ff
    };
    let thin_ff_out = render_football_field(&thin_ff, regular_vp, &theme, &shaper).unwrap();
    let thin_ff_clipped =
        clipped_children_for_plot(&thin_ff_out.scene.primitives, thin_ff_out.scene.plot_box);
    let (
        ChartPrimitive::Rect {
            rect: mid_thin_rect,
            ..
        },
        ChartPrimitive::Rect {
            rect: edge_thin_rect,
            ..
        },
    ) = (thin_ff_clipped[0].clone(), thin_ff_clipped[1].clone())
    else {
        panic!("expected 2 narrow VerticalStrip band rects before series");
    };
    let mid_thin_aabb = Aabb::from_rect(mid_thin_rect);
    let thin_ask_txt = thin_ff_out
        .scene
        .primitives
        .iter()
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "ThinAsk" => Some(t),
            _ => None,
        })
        .expect("expected thin VerticalStrip inline label `ThinAsk`");
    assert_eq!(thin_ask_txt.anchor, ChartTextAnchor::Start);
    assert_eq!(thin_ask_txt.baseline, ChartTextBaseline::Hanging);
    assert!((f64::from(thin_ask_txt.position.x.get()) - (mid_thin_aabb.right + 3.0)).abs() < 1e-3);
    let thin_ask_aabb = Aabb::from_rect(measure_chart_text_aabb(
        &shaper,
        &theme.font_families,
        thin_ask_txt,
    ));
    assert!(
        thin_ask_aabb.left >= mid_thin_aabb.right,
        "interior thin VerticalStrip label {thin_ask_aabb:?} must sit right of {mid_thin_aabb:?}"
    );

    let edge_thin_aabb = Aabb::from_rect(edge_thin_rect);
    let edge_ask_txt = thin_ff_out
        .scene
        .primitives
        .iter()
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "EdgeAsk" => Some(t),
            _ => None,
        })
        .expect("expected right-edge thin VerticalStrip inline label `EdgeAsk`");
    assert_eq!(edge_ask_txt.anchor, ChartTextAnchor::End);
    assert_eq!(edge_ask_txt.baseline, ChartTextBaseline::Hanging);
    assert!((f64::from(edge_ask_txt.position.x.get()) - (edge_thin_aabb.left - 3.0)).abs() < 1e-3);
    let edge_ask_aabb = Aabb::from_rect(measure_chart_text_aabb(
        &shaper,
        &theme.font_families,
        edge_ask_txt,
    ));
    assert!(
        edge_ask_aabb.right <= edge_thin_aabb.left,
        "right-edge thin VerticalStrip label {edge_ask_aabb:?} must sit left of {edge_thin_aabb:?}"
    );
}

#[test]
fn c05_scenario_4_category_band_seamless_slot_adjacency_and_no_clip_vertical_horizontal() {
    use crate::charts::{
        BandMark, BandScale, BandSpan, HORIZONTAL_BARS_BAND_PADDING, TIMELINE_BARS_BAND_PADDING,
    };

    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(413.0), pt(247.0)).unwrap();
    let cats: Vec<String> = ["C0", "C1", "C2", "C3"]
        .into_iter()
        .map(str::to_owned)
        .collect();
    let c_left = rgb(37, 99, 235);
    let c_right = rgb(16, 185, 129);
    let c_single = rgb(245, 158, 11);

    let marks = vec![
        ChartMark::Band(BandMark {
            span: BandSpan::Category {
                start_index: 0,
                end_index: 1,
            },
            label: None,
            label_placement: None,
            color: Some(c_left),
            opacity: Some(0.2),
            edge_style: None,
        }),
        ChartMark::Band(BandMark {
            span: BandSpan::Category {
                start_index: 2,
                end_index: 3,
            },
            label: None,
            label_placement: None,
            color: Some(c_right),
            opacity: Some(0.2),
            edge_style: None,
        }),
        ChartMark::Band(BandMark {
            span: BandSpan::Category {
                start_index: 1,
                end_index: 1,
            },
            label: None,
            label_placement: None,
            color: Some(c_single),
            opacity: Some(0.2),
            edge_style: None,
        }),
    ];

    // Vertical: seamless x seam at slot_end(1) == slot_start(2), exact plot_box.right() at endIndex=3,
    // and never triggers Clipped under explicit yLim (in-range bars).
    let tb = TimelineBarsInput {
        categories: cats.clone(),
        values: vec![10.0, 20.0, 30.0, 40.0],
        forecast_start: None,
        actual_color: None,
        forecast_color: None,
        actual_label: None,
        forecast_label: None,
        axis_label: None,
        value_fmt: None,
        y_lim: Some((0.0, 50.0)),
        show_values: false,
        legend_loc: None,
        legend_ncol: None,
        marks: marks.clone(),
    };
    let v_out = render_timeline_bars(&tb, vp, &theme, &shaper).unwrap();
    assert_eq!(v_out.scene.clip_state, ChartClipState::Unclipped);
    let v_plot = v_out.scene.plot_box;
    let v_scale = BandScale::new(
        &cats,
        (v_plot.x(), v_plot.right().unwrap()),
        TIMELINE_BARS_BAND_PADDING,
    )
    .unwrap();
    let v_clipped = clipped_children_for_plot(&v_out.scene.primitives, v_plot);
    let (
        ChartPrimitive::Rect { rect: r01, .. },
        ChartPrimitive::Rect { rect: r23, .. },
        ChartPrimitive::Rect { rect: r11, .. },
    ) = (
        v_clipped[0].clone(),
        v_clipped[1].clone(),
        v_clipped[2].clone(),
    )
    else {
        panic!("expected 3 category band rects strictly before series bars");
    };
    assert_eq!(r01.x(), v_scale.slot_start(0).unwrap());
    assert_eq!(
        v_scale.slot_end(1).unwrap().get().to_bits(),
        v_scale.slot_start(2).unwrap().get().to_bits()
    );
    assert_eq!(r23.x(), v_scale.slot_start(2).unwrap());
    assert!(
        (f64::from(r01.x().get()) + f64::from(r01.width().get()) - f64::from(r23.x().get())).abs()
            < 1e-4
    );
    assert!(
        (f64::from(r23.x().get()) + f64::from(r23.width().get())
            - f64::from(v_plot.right().unwrap().get()))
        .abs()
            < 1e-4
    );
    assert_eq!(r11.x(), v_scale.slot_start(1).unwrap());
    assert_eq!(r01.height(), v_plot.height());

    // Zero contribution to auto-domain.
    assert!(collect_mark_domain_values(&marks).unwrap().is_empty());

    // Horizontal: HorizontalStrip spanning [slot_start(s), slot_end(e)] along Y.
    let hb = HorizontalBarsInput {
        categories: cats.clone(),
        values: vec![10.0, 20.0, 30.0, 40.0],
        highlight_index: None,
        bar_color: None,
        highlight_color: None,
        bar_label: None,
        highlight_label: None,
        axis_label: None,
        value_fmt: None,
        x_lim: Some((0.0, 50.0)),
        show_values: false,
        legend_loc: None,
        legend_ncol: None,
        marks,
    };
    let h_out = render_horizontal_bars(&hb, vp, &theme, &shaper).unwrap();
    assert_eq!(h_out.scene.clip_state, ChartClipState::Unclipped);
    let h_plot = h_out.scene.plot_box;
    let h_scale = BandScale::new(
        &cats,
        (h_plot.y(), h_plot.bottom().unwrap()),
        HORIZONTAL_BARS_BAND_PADDING,
    )
    .unwrap();
    let h_clipped = clipped_children_for_plot(&h_out.scene.primitives, h_plot);
    let (ChartPrimitive::Rect { rect: hr01, .. }, ChartPrimitive::Rect { rect: hr23, .. }) =
        (h_clipped[0].clone(), h_clipped[1].clone())
    else {
        panic!("expected horizontal category band rects before series");
    };
    assert_eq!(hr01.y(), h_scale.slot_start(0).unwrap());
    assert_eq!(hr23.y(), h_scale.slot_start(2).unwrap());
    assert_eq!(
        h_scale.slot_end(1).unwrap().get().to_bits(),
        h_scale.slot_start(2).unwrap().get().to_bits()
    );
    assert!(
        (f64::from(hr23.y().get()) + f64::from(hr23.height().get())
            - f64::from(h_plot.bottom().unwrap().get()))
        .abs()
            < 1e-4
    );
    assert_eq!(hr01.width(), h_plot.width());
}

#[test]
fn c05_scenario_5_explicit_limit_clipping_extreme_spans_and_zero_size_dedup() {
    use crate::charts::{BandMark, BandSpan, PointMarkerMark};

    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(400.0), pt(240.0)).unwrap();

    // 1. Extreme finite [-1e308, 1e308] value band clamps cleanly to full plot_box with zero edge lines.
    let extreme_color = rgb(16, 185, 129);
    let tb_extreme = TimelineBarsInput {
        categories: vec!["A".to_owned(), "B".to_owned()],
        values: vec![20.0, 40.0],
        forecast_start: None,
        actual_color: None,
        forecast_color: None,
        actual_label: None,
        forecast_label: None,
        axis_label: None,
        value_fmt: None,
        y_lim: Some((0.0, 100.0)),
        show_values: false,
        legend_loc: None,
        legend_ncol: None,
        marks: vec![ChartMark::Band(BandMark {
            span: BandSpan::Value {
                start: -1.0e308,
                end: 1.0e308,
            },
            label: Some("Huge".to_owned()),
            label_placement: None,
            color: Some(extreme_color),
            opacity: Some(0.2),
            edge_style: Some(StrokeStyle::Solid),
        })],
    };
    let out_ext = render_timeline_bars(&tb_extreme, vp, &theme, &shaper).unwrap();
    assert_eq!(out_ext.scene.clip_state, ChartClipState::Clipped);
    let clipped_ext = clipped_children_for_plot(&out_ext.scene.primitives, out_ext.scene.plot_box);
    let ChartPrimitive::Rect { rect: ext_rect, .. } = clipped_ext[0] else {
        panic!("expected clamped band rect");
    };
    assert_eq!(ext_rect, out_ext.scene.plot_box);
    // Both endpoints were clamped outside [0, 100] -> zero edge lines emitted.
    assert!(!clipped_ext.iter().any(
        |p| matches!(p, ChartPrimitive::Line { stroke, .. } if stroke.color == extreme_color)
    ));

    // 2. Partial one-sided clamps (both upper and lower bounds) emit only the un-clamped edge line.
    use crate::charts::LinearScale;
    let partial_color = rgb(37, 99, 235);
    let tb_partial = TimelineBarsInput {
        marks: vec![ChartMark::Band(BandMark {
            span: BandSpan::Value {
                start: 60.0,
                end: 150.0,
            },
            label: None,
            label_placement: None,
            color: Some(partial_color),
            opacity: Some(0.2),
            edge_style: Some(StrokeStyle::Dashed),
        })],
        ..tb_extreme.clone()
    };
    let out_part = render_timeline_bars(&tb_partial, vp, &theme, &shaper).unwrap();
    assert_eq!(out_part.scene.clip_state, ChartClipState::Clipped);
    let part_scale = LinearScale::new(
        (0.0, 100.0),
        (
            out_part.scene.plot_box.bottom().unwrap(),
            out_part.scene.plot_box.y(),
        ),
    )
    .unwrap();
    let clipped_part =
        clipped_children_for_plot(&out_part.scene.primitives, out_part.scene.plot_box);
    let upper_edges: Vec<Pt> = clipped_part
        .iter()
        .filter_map(|p| match p {
            ChartPrimitive::Line { start, stroke, .. } if stroke.color == partial_color => {
                Some(start.y)
            }
            _ => None,
        })
        .collect();
    assert_eq!(
        upper_edges,
        vec![part_scale.map(60.0).unwrap()],
        "only start=60 edge should be emitted on upper clamp"
    );

    // Lower-bound partial clamp: `!emit_start && emit_end` emits only end=40 edge line.
    let tb_partial_lo = TimelineBarsInput {
        marks: vec![ChartMark::Band(BandMark {
            span: BandSpan::Value {
                start: -20.0,
                end: 40.0,
            },
            label: None,
            label_placement: None,
            color: Some(partial_color),
            opacity: Some(0.2),
            edge_style: Some(StrokeStyle::Dashed),
        })],
        ..tb_extreme.clone()
    };
    let out_part_lo = render_timeline_bars(&tb_partial_lo, vp, &theme, &shaper).unwrap();
    assert_eq!(out_part_lo.scene.clip_state, ChartClipState::Clipped);
    let part_lo_scale = LinearScale::new(
        (0.0, 100.0),
        (
            out_part_lo.scene.plot_box.bottom().unwrap(),
            out_part_lo.scene.plot_box.y(),
        ),
    )
    .unwrap();
    let clipped_part_lo =
        clipped_children_for_plot(&out_part_lo.scene.primitives, out_part_lo.scene.plot_box);
    let lower_edges: Vec<Pt> = clipped_part_lo
        .iter()
        .filter_map(|p| match p {
            ChartPrimitive::Line { start, stroke, .. } if stroke.color == partial_color => {
                Some(start.y)
            }
            _ => None,
        })
        .collect();
    assert_eq!(
        lower_edges,
        vec![part_lo_scale.map(40.0).unwrap()],
        "only end=40 edge should be emitted on lower clamp"
    );

    // Symmetric horizontal (`xLim`) lower-bound partial band clamp & lower-bound OOB pointMarker.
    let hb_lo_clip = HorizontalBarsInput {
        categories: vec!["A".to_owned(), "B".to_owned()],
        values: vec![20.0, 40.0],
        highlight_index: None,
        bar_color: None,
        highlight_color: None,
        bar_label: None,
        highlight_label: None,
        axis_label: None,
        value_fmt: None,
        x_lim: Some((0.0, 100.0)),
        show_values: false,
        legend_loc: None,
        legend_ncol: None,
        marks: vec![
            ChartMark::Band(BandMark {
                span: BandSpan::Value {
                    start: -20.0,
                    end: 40.0,
                },
                label: None,
                label_placement: None,
                color: Some(partial_color),
                opacity: Some(0.2),
                edge_style: Some(StrokeStyle::Dashed),
            }),
            ChartMark::PointMarker(PointMarkerMark {
                category_index: 0,
                value: -10.0,
                shape: None,
                label: Some("HiddenHorizontalMarker".to_owned()),
                label_placement: None,
                color: Some(rgb(220, 38, 38)),
            }),
        ],
    };
    let hb_lo_out = render_horizontal_bars(&hb_lo_clip, vp, &theme, &shaper).unwrap();
    assert_eq!(hb_lo_out.scene.clip_state, ChartClipState::Clipped);
    let hb_scale = LinearScale::new(
        (0.0, 100.0),
        (
            hb_lo_out.scene.plot_box.x(),
            hb_lo_out.scene.plot_box.right().unwrap(),
        ),
    )
    .unwrap();
    let hb_clipped =
        clipped_children_for_plot(&hb_lo_out.scene.primitives, hb_lo_out.scene.plot_box);
    let hb_edges: Vec<Pt> = hb_clipped
        .iter()
        .filter_map(|p| match p {
            ChartPrimitive::Line { start, stroke, .. } if stroke.color == partial_color => {
                Some(start.x)
            }
            _ => None,
        })
        .collect();
    assert_eq!(hb_edges, vec![hb_scale.map(40.0).unwrap()]);
    assert!(!hb_clipped.iter().any(|p| matches!(
        p,
        ChartPrimitive::Polygon { fill, .. } if *fill == Some(rgb(220, 38, 38))
    )));
    assert!(!hb_lo_out.scene.primitives.iter().any(|p| matches!(
        p,
        ChartPrimitive::Text(t) if t.content == "HiddenHorizontalMarker"
    )));

    // 3. Wholly out-of-range & boundary-touching bands + out-of-range pointMarker omit primitives & labels.
    let oob_color = rgb(220, 38, 38);
    for bad_band in [
        BandSpan::Value {
            start: -50.0,
            end: -10.0,
        },
        BandSpan::Value {
            start: -50.0,
            end: 0.0,
        },
        BandSpan::Value {
            start: 100.0,
            end: 140.0,
        },
        BandSpan::Value {
            start: 120.0,
            end: 160.0,
        },
    ] {
        let tb_oob = TimelineBarsInput {
            marks: vec![ChartMark::Band(BandMark {
                span: bad_band,
                label: Some("HiddenBand".to_owned()),
                label_placement: None,
                color: Some(oob_color),
                opacity: Some(0.3),
                edge_style: Some(StrokeStyle::Solid),
            })],
            ..tb_extreme.clone()
        };
        let out_oob = render_timeline_bars(&tb_oob, vp, &theme, &shaper).unwrap();
        assert_eq!(out_oob.scene.clip_state, ChartClipState::Clipped);
        let clipped_oob =
            clipped_children_for_plot(&out_oob.scene.primitives, out_oob.scene.plot_box);
        assert!(!clipped_oob.iter().any(|p| matches!(
            p,
            ChartPrimitive::Rect { fill: Some(c), .. } if c.r == 220 && c.g == 38 && c.b == 38
        )));
        assert!(!clipped_oob.iter().any(
            |p| matches!(p, ChartPrimitive::Line { stroke, .. } if stroke.color == oob_color)
        ));
        assert!(
            !out_oob
                .scene
                .primitives
                .iter()
                .any(|p| matches!(p, ChartPrimitive::Text(t) if t.content == "HiddenBand"))
        );
    }

    for oob_val in [-10.0, 150.0] {
        let tb_pm_oob = TimelineBarsInput {
            marks: vec![ChartMark::PointMarker(PointMarkerMark {
                category_index: 0,
                value: oob_val,
                shape: None,
                label: Some("HiddenMarker".to_owned()),
                label_placement: None,
                color: Some(oob_color),
            })],
            ..tb_extreme.clone()
        };
        let out_pm_oob = render_timeline_bars(&tb_pm_oob, vp, &theme, &shaper).unwrap();
        assert_eq!(out_pm_oob.scene.clip_state, ChartClipState::Clipped);
        let clipped_pm_oob =
            clipped_children_for_plot(&out_pm_oob.scene.primitives, out_pm_oob.scene.plot_box);
        assert!(!clipped_pm_oob.iter().any(
            |p| matches!(p, ChartPrimitive::Polygon { fill, .. } if *fill == Some(oob_color))
        ));
        assert!(
            !out_pm_oob
                .scene
                .primitives
                .iter()
                .any(|p| matches!(p, ChartPrimitive::Text(t) if t.content == "HiddenMarker"))
        );
    }

    // 4. Quantized zero-size value band omits fill Rect and deduplicates coincident edge Lines to 1.
    let tiny_color = rgb(147, 51, 234);
    let tb_tiny = TimelineBarsInput {
        marks: vec![ChartMark::Band(BandMark {
            span: BandSpan::Value {
                start: 50.0,
                end: 50.0 + 1.0e-12,
            },
            label: None,
            label_placement: None,
            color: Some(tiny_color),
            opacity: Some(0.5),
            edge_style: Some(StrokeStyle::Solid),
        })],
        ..tb_extreme
    };
    let out_tiny = render_timeline_bars(&tb_tiny, vp, &theme, &shaper).unwrap();
    assert_eq!(out_tiny.scene.clip_state, ChartClipState::Unclipped);
    let clipped_tiny =
        clipped_children_for_plot(&out_tiny.scene.primitives, out_tiny.scene.plot_box);
    assert!(
        !clipped_tiny.iter().any(|p| matches!(
            p,
            ChartPrimitive::Rect { fill: Some(c), .. } if c.r == 147 && c.g == 51 && c.b == 234
        )),
        "zero-size quantized band must skip fill Rect"
    );
    let tiny_edges = clipped_tiny
        .iter()
        .filter(|p| matches!(p, ChartPrimitive::Line { stroke, .. } if stroke.color == tiny_color))
        .count();
    assert_eq!(
        tiny_edges, 1,
        "coincident quantized band edges must deduplicate to a single Line"
    );
}

#[test]
fn c05_scenario_6_point_marker_rendering_shapes_obstacles_and_inline_labels() {
    use super::measure_chart_text_aabb;
    use crate::charts::{
        BandScale, ChartMarkerShape, HORIZONTAL_BARS_BAND_PADDING, LinearScale, PointMarkerMark,
        TIMELINE_BARS_BAND_PADDING,
    };

    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let regular_vp = ChartViewport::new(pt(420.0), pt(250.0)).unwrap();
    let compact_vp = ChartViewport::new(pt(240.0), pt(160.0)).unwrap();

    // 1. Vertical: auto-domain encloses value, default Diamond + theme.reference_line_color, 3.5pt regular /
    //    2.75pt compact radius, 0.75pt solid markerHaloColor stroke, strictly after series & refLine.
    let explicit_color = rgb(220, 38, 38);
    let tb = TimelineBarsInput {
        categories: ["A", "B", "C"].into_iter().map(str::to_owned).collect(),
        values: vec![40.0, 60.0, 50.0],
        forecast_start: None,
        actual_color: None,
        forecast_color: None,
        actual_label: None,
        forecast_label: None,
        axis_label: None,
        value_fmt: None,
        y_lim: None,
        show_values: false,
        legend_loc: None,
        legend_ncol: None,
        marks: vec![
            ChartMark::ReferenceLine(ReferenceLineMark {
                value: 80.0,
                label: None,
                label_placement: None,
                color: None,
                line_style: None,
            }),
            ChartMark::PointMarker(PointMarkerMark {
                category_index: 1,
                value: 140.0,
                shape: None,
                label: Some("Peak".to_owned()),
                label_placement: None,
                color: None,
            }),
            ChartMark::PointMarker(PointMarkerMark {
                category_index: 2,
                value: 110.0,
                shape: Some(ChartMarkerShape::Circle),
                label: None,
                label_placement: None,
                color: Some(explicit_color),
            }),
        ],
    };
    let out = render_timeline_bars(&tb, regular_vp, &theme, &shaper).unwrap();
    let clipped = clipped_children_for_plot(&out.scene.primitives, out.scene.plot_box);
    let ref_idx = clipped
        .iter()
        .position(|p| matches!(p, ChartPrimitive::Line { .. }))
        .expect("expected referenceLine");
    let diamond_idx = clipped
        .iter()
        .position(|p| matches!(p, ChartPrimitive::Polygon { points, fill, .. } if points.len() == 4 && *fill == Some(theme.reference_line_color)))
        .expect("expected default diamond pointMarker with theme.reference_line_color");
    let circle_idx = clipped
        .iter()
        .position(
            |p| matches!(p, ChartPrimitive::Circle { fill, .. } if *fill == Some(explicit_color)),
        )
        .expect("expected circle pointMarker");
    assert!(diamond_idx > ref_idx && circle_idx > diamond_idx);

    let ChartPrimitive::Circle { radius, stroke, .. } = clipped[circle_idx] else {
        panic!("expected circle");
    };
    assert!((f64::from(radius.get()) - 3.5).abs() < 1e-4);
    let halo = stroke.expect("expected marker halo stroke");
    assert_eq!(halo.color, theme.marker_halo_color);
    assert!((f64::from(halo.width.get()) - 0.75).abs() < 1e-4);
    assert_eq!(halo.style, StrokeStyle::Solid);

    // Compact radius == 2.75pt.
    let out_c = render_timeline_bars(&tb, compact_vp, &theme, &shaper).unwrap();
    let clipped_c = clipped_children_for_plot(&out_c.scene.primitives, out_c.scene.plot_box);
    let c_radius = clipped_c
        .iter()
        .find_map(|p| match p {
            ChartPrimitive::Circle { radius, fill, .. } if *fill == Some(explicit_color) => {
                Some(*radius)
            }
            _ => None,
        })
        .expect("expected compact circle marker");
    assert!((f64::from(c_radius.get()) - 2.75).abs() < 1e-4);

    // 2. Horizontal transposition: (value, categoryIndex) exact coordinates.
    let cats: Vec<String> = ["R0", "R1", "R2"].into_iter().map(str::to_owned).collect();
    let hb = HorizontalBarsInput {
        categories: cats.clone(),
        values: vec![20.0, 40.0, 30.0],
        highlight_index: None,
        bar_color: None,
        highlight_color: None,
        bar_label: None,
        highlight_label: None,
        axis_label: None,
        value_fmt: None,
        x_lim: Some((0.0, 100.0)),
        show_values: false,
        legend_loc: None,
        legend_ncol: None,
        marks: vec![ChartMark::PointMarker(PointMarkerMark {
            category_index: 2,
            value: 75.0,
            shape: Some(ChartMarkerShape::Circle),
            label: Some("Goal".to_owned()),
            label_placement: None,
            color: Some(explicit_color),
        })],
    };
    let h_out = render_horizontal_bars(&hb, regular_vp, &theme, &shaper).unwrap();
    let h_plot = h_out.scene.plot_box;
    let h_cat = BandScale::new(
        &cats,
        (h_plot.y(), h_plot.bottom().unwrap()),
        HORIZONTAL_BARS_BAND_PADDING,
    )
    .unwrap();
    let h_val = LinearScale::new((0.0, 100.0), (h_plot.x(), h_plot.right().unwrap())).unwrap();
    let h_clipped = clipped_children_for_plot(&h_out.scene.primitives, h_plot);
    let h_center = h_clipped
        .iter()
        .find_map(|p| match p {
            ChartPrimitive::Circle { center, fill, .. } if *fill == Some(explicit_color) => {
                Some(*center)
            }
            _ => None,
        })
        .expect("expected horizontal circle marker");
    assert_eq!(h_center.x, h_val.map(75.0).unwrap());
    assert_eq!(h_center.y, h_cat.center(2).unwrap());

    // 3. Obstacle registration: second pointMarker placed directly north of first forces first's
    //    inline label away from N slot, and a callout avoids a nearby pointMarker obstacle.
    let v_obs = TimelineBarsInput {
        categories: cats.clone(),
        values: vec![10.0, 10.0, 10.0],
        forecast_start: None,
        actual_color: None,
        forecast_color: None,
        actual_label: None,
        forecast_label: None,
        axis_label: None,
        value_fmt: None,
        y_lim: Some((0.0, 100.0)),
        show_values: false,
        legend_loc: None,
        legend_ncol: None,
        marks: vec![
            ChartMark::PointMarker(PointMarkerMark {
                category_index: 1,
                value: 50.0,
                shape: Some(ChartMarkerShape::Square),
                label: Some("M1".to_owned()),
                label_placement: None,
                color: Some(rgb(37, 99, 235)),
            }),
            ChartMark::PointMarker(PointMarkerMark {
                category_index: 1,
                value: 56.0,
                shape: Some(ChartMarkerShape::Square),
                label: None,
                label_placement: None,
                color: Some(rgb(16, 185, 129)),
            }),
            ChartMark::Callout(CalloutMark {
                category_index: 1,
                value: 35.0,
                text: "Note".to_owned(),
                color: None,
            }),
        ],
    };
    let obs_out = render_timeline_bars(&v_obs, regular_vp, &theme, &shaper).unwrap();
    let v_plot = obs_out.scene.plot_box;
    let v_cat = BandScale::new(
        &cats,
        (v_plot.x(), v_plot.right().unwrap()),
        TIMELINE_BARS_BAND_PADDING,
    )
    .unwrap();
    let v_val = LinearScale::new((0.0, 100.0), (v_plot.bottom().unwrap(), v_plot.y())).unwrap();
    let m2_x = f64::from(v_cat.center(1).unwrap().get());
    let m2_y = f64::from(v_val.map(56.0).unwrap().get());
    let m2_aabb = Aabb::from_ltrb(m2_x - 3.875, m2_y - 3.875, m2_x + 3.875, m2_y + 3.875);
    let m1_txt = obs_out
        .scene
        .primitives
        .iter()
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "M1" => Some(t),
            _ => None,
        })
        .expect("expected M1 label");
    let m1_aabb = Aabb::from_rect(measure_chart_text_aabb(
        &shaper,
        &theme.font_families,
        m1_txt,
    ));
    assert!(
        !m1_aabb.overlaps(m2_aabb),
        "M1 inline label {m1_aabb:?} should avoid neighboring pointMarker M2 {m2_aabb:?}"
    );
    assert!(obs_out.diagnostics.is_empty(), "{:?}", obs_out.diagnostics);

    // Callout avoids a pointMarker directly in its preferred tier-1 N slot.
    let co_only = TimelineBarsInput {
        marks: vec![ChartMark::Callout(CalloutMark {
            category_index: 1,
            value: 40.0,
            text: "Callout".to_owned(),
            color: None,
        })],
        ..v_obs.clone()
    };
    let co_only_out = render_timeline_bars(&co_only, regular_vp, &theme, &shaper).unwrap();
    let find_card = |prims: &[ChartPrimitive]| -> Rect {
        prims
            .iter()
            .find_map(|p| match p {
                ChartPrimitive::Rect {
                    rect,
                    stroke: Some(_),
                    fill,
                    ..
                } if *fill == Some(theme.callout_fill) => Some(*rect),
                _ => None,
            })
            .expect("expected callout card rect")
    };
    let card_free = find_card(&co_only_out.scene.primitives);
    // Compute data value at the center of card_free and place a pointMarker there.
    let free_cy = f64::from(card_free.y().get()) + 0.5 * f64::from(card_free.height().get());
    let plot_bot_f = f64::from(co_only_out.scene.plot_box.bottom().unwrap().get());
    let plot_top_f = f64::from(co_only_out.scene.plot_box.y().get());
    let blocker_val = ((plot_bot_f - free_cy) / (plot_bot_f - plot_top_f)) * 100.0;
    let co_blocked = TimelineBarsInput {
        marks: vec![
            ChartMark::PointMarker(PointMarkerMark {
                category_index: 1,
                value: blocker_val,
                shape: Some(ChartMarkerShape::Square),
                label: None,
                label_placement: None,
                color: None,
            }),
            ChartMark::Callout(CalloutMark {
                category_index: 1,
                value: 40.0,
                text: "Callout".to_owned(),
                color: None,
            }),
        ],
        ..v_obs.clone()
    };
    let co_blocked_out = render_timeline_bars(&co_blocked, regular_vp, &theme, &shaper).unwrap();
    let card_blocked = find_card(&co_blocked_out.scene.primitives);
    assert_ne!(
        card_blocked, card_free,
        "callout must relocate away from pointMarker obstacle placed in its preferred slot"
    );

    // pointMarker inline label emits callout_fill backdrop pill iff crossing series bars.
    let pm_overlap_bar = TimelineBarsInput {
        categories: vec!["A".to_owned(), "B".to_owned()],
        values: vec![100.0, 100.0],
        y_lim: Some((0.0, 100.0)),
        marks: vec![ChartMark::PointMarker(PointMarkerMark {
            category_index: 0,
            value: 50.0,
            shape: None,
            label: Some("Wide Inline Marker Label".to_owned()),
            label_placement: None,
            color: None,
        })],
        ..v_obs.clone()
    };
    let pm_ov_out = render_timeline_bars(&pm_overlap_bar, regular_vp, &theme, &shaper).unwrap();
    assert!(pm_ov_out.scene.primitives.iter().any(|p| matches!(
        p,
        ChartPrimitive::Rect { fill, stroke: None, radius, .. }
            if *fill == Some(theme.callout_fill) && radius.is_positive()
    )));
    assert!(!out.scene.primitives.iter().any(|p| matches!(
        p,
        ChartPrimitive::Rect { fill, stroke: None, radius, .. }
            if *fill == Some(theme.callout_fill) && radius.is_positive()
    )));

    // 4. All 6 shapes lower cleanly without error.
    let all_shapes = [
        ChartMarkerShape::Circle,
        ChartMarkerShape::TriangleUp,
        ChartMarkerShape::Square,
        ChartMarkerShape::Diamond,
        ChartMarkerShape::TriangleDown,
        ChartMarkerShape::Plus,
    ];
    let shape_tb = TimelineBarsInput {
        marks: all_shapes
            .into_iter()
            .enumerate()
            .map(|(i, shape)| {
                ChartMark::PointMarker(PointMarkerMark {
                    category_index: i % 3,
                    value: 20.0 + (i as f64) * 12.0,
                    shape: Some(shape),
                    label: None,
                    label_placement: None,
                    color: None,
                })
            })
            .collect(),
        ..v_obs
    };
    let shape_out = render_timeline_bars(&shape_tb, regular_vp, &theme, &shaper).unwrap();
    assert!(shape_out.diagnostics.is_empty());
}

#[test]
fn c05_scenario_7_mark_legend_placement_swatches_and_all_eight_preset_defaults() {
    use super::measure_chart_text_aabb;
    use crate::charts::marks::scale_rgba_alpha;
    use crate::charts::{
        BandMark, BandSpan, BarSeriesInput, ChartMarkerShape, DEFAULT_POINT_MARKER_SHAPE,
        FootballFieldInput, FootballFieldRangeInput, GroupedBarsInput, GroupedHorizontalBarsInput,
        LegendEntry, LegendSwatch, MarkLabelPlacement, PointMarkerMark, StackedTimelineBarsInput,
        VarianceBridgeInput, VarianceBridgeStepInput, collect_mark_legend_entries,
        render_football_field, render_grouped_bars, render_grouped_horizontal_bars,
        render_stacked_timeline_bars, render_variance_bridge,
    };
    use crate::spec::BridgeStepKind;

    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(460.0), pt(260.0)).unwrap();

    let legend_marks = vec![
        ChartMark::ReferenceLine(ReferenceLineMark {
            value: 500.0, // intentionally clipped when y_lim is (0, 100)
            label: Some("Ref Entry".to_owned()),
            label_placement: Some(MarkLabelPlacement::Legend),
            color: Some(rgb(220, 38, 38)),
            line_style: Some(StrokeStyle::Dotted),
        }),
        ChartMark::Band(BandMark {
            span: BandSpan::Value {
                start: 200.0,
                end: 300.0, // intentionally clipped when y_lim is (0, 100)
            },
            label: Some("Band Entry".to_owned()),
            label_placement: Some(MarkLabelPlacement::Legend),
            color: Some(rgb(16, 185, 129)),
            opacity: None,
            edge_style: None,
        }),
        ChartMark::PointMarker(PointMarkerMark {
            category_index: 0,
            value: 400.0, // intentionally clipped when y_lim is (0, 100)
            shape: None,
            label: Some("Marker Entry".to_owned()),
            label_placement: Some(MarkLabelPlacement::Legend),
            color: None,
        }),
        ChartMark::Band(BandMark {
            span: BandSpan::Category {
                start_index: 0,
                end_index: 0,
            },
            label: Some("Band Entry".to_owned()), // duplicate kept without deduplication
            label_placement: Some(MarkLabelPlacement::Legend),
            color: Some(rgb(16, 185, 129)),
            opacity: Some(0.5),
            edge_style: None,
        }),
    ];

    // Direct collect_mark_legend_entries swatch & order contract.
    let collected = collect_mark_legend_entries(&legend_marks, &theme);
    assert_eq!(
        collected,
        vec![
            LegendEntry {
                label: "Ref Entry".to_owned(),
                color: rgb(220, 38, 38),
                swatch: LegendSwatch::Line {
                    style: StrokeStyle::Dotted,
                    marker: None,
                },
            },
            LegendEntry {
                label: "Band Entry".to_owned(),
                color: scale_rgba_alpha(rgb(16, 185, 129), 0.30),
                swatch: LegendSwatch::Band {
                    stroke: Some(rgb(16, 185, 129)),
                },
            },
            LegendEntry {
                label: "Marker Entry".to_owned(),
                color: theme.reference_line_color,
                swatch: LegendSwatch::Marker {
                    shape: DEFAULT_POINT_MARKER_SHAPE,
                    stroke: Some(theme.marker_halo_color),
                },
            },
            LegendEntry {
                label: "Band Entry".to_owned(),
                color: scale_rgba_alpha(rgb(16, 185, 129), 0.5),
                swatch: LegendSwatch::Band {
                    stroke: Some(rgb(16, 185, 129)),
                },
            },
        ]
    );

    // Default-option ReferenceLine (color: None, line_style: None) & Band (color: None, opacity: None).
    let default_collected = collect_mark_legend_entries(
        &[
            ChartMark::ReferenceLine(ReferenceLineMark {
                value: 50.0,
                label: Some("Default Ref".to_owned()),
                label_placement: Some(MarkLabelPlacement::Legend),
                color: None,
                line_style: None,
            }),
            ChartMark::Band(BandMark {
                span: BandSpan::Value {
                    start: 20.0,
                    end: 40.0,
                },
                label: Some("Default Band".to_owned()),
                label_placement: Some(MarkLabelPlacement::Legend),
                color: None,
                opacity: None,
                edge_style: None,
            }),
        ],
        &theme,
    );
    assert_eq!(
        default_collected,
        vec![
            LegendEntry {
                label: "Default Ref".to_owned(),
                color: theme.reference_line_color,
                swatch: LegendSwatch::Line {
                    style: StrokeStyle::Dashed,
                    marker: None,
                },
            },
            LegendEntry {
                label: "Default Band".to_owned(),
                color: scale_rgba_alpha(theme.actual_color, 0.30),
                swatch: LegendSwatch::Band {
                    stroke: Some(theme.actual_color),
                },
            },
        ]
    );

    let text_contents = |prims: &[ChartPrimitive]| -> Vec<String> {
        prims
            .iter()
            .filter_map(|p| match p {
                ChartPrimitive::Text(t) => Some(t.content.clone()),
                _ => None,
            })
            .collect()
    };

    let three_marks = legend_marks[..3].to_vec();

    // 1. ShowWhenNonEmpty: timelineBars with omitted legendLoc -> renders Top legend with clipped marks
    //    and reserves top margin vs no-legend chart; no inline label emitted.
    let tb_base = TimelineBarsInput {
        categories: vec!["Q1".to_owned(), "Q2".to_owned()],
        values: vec![40.0, 60.0],
        forecast_start: Some(1),
        actual_color: None,
        forecast_color: None,
        actual_label: None,
        forecast_label: None,
        axis_label: None,
        value_fmt: None,
        y_lim: Some((0.0, 100.0)),
        show_values: false,
        legend_loc: None,
        legend_ncol: None,
        marks: three_marks.clone(),
    };
    let tb_out = render_timeline_bars(&tb_base, vp, &theme, &shaper).unwrap();
    let tb_texts = text_contents(&tb_out.scene.primitives);
    for expected in [
        "Actual",
        "Forecast",
        "Ref Entry",
        "Band Entry",
        "Marker Entry",
    ] {
        assert_eq!(
            tb_texts.iter().filter(|t| t.as_str() == expected).count(),
            1,
            "expected exactly one legend text `{expected}` (no duplicate inline label)"
        );
    }
    let tb_none = render_timeline_bars(
        &TimelineBarsInput {
            legend_loc: Some(ChartLegendLoc::None),
            ..tb_base.clone()
        },
        vp,
        &theme,
        &shaper,
    )
    .unwrap();
    let tb_none_texts = text_contents(&tb_none.scene.primitives);
    for suppressed in [
        "Actual",
        "Forecast",
        "Ref Entry",
        "Band Entry",
        "Marker Entry",
    ] {
        assert!(!tb_none_texts.iter().any(|t| t == suppressed));
    }
    assert!(
        tb_out.scene.plot_box.y() > tb_none.scene.plot_box.y(),
        "Top legend with marks must reserve plot_box top margin"
    );

    // Explicit bottom legend works too.
    let tb_bot = render_timeline_bars(
        &TimelineBarsInput {
            legend_loc: Some(ChartLegendLoc::Bottom),
            ..tb_base
        },
        vp,
        &theme,
        &shaper,
    )
    .unwrap();
    assert!(tb_bot.scene.plot_box.height() < tb_none.scene.plot_box.height());
    assert!(text_contents(&tb_bot.scene.primitives).contains(&"Ref Entry".to_owned()));

    // 2. SuppressByDefault: varianceBridge
    let vb_base = VarianceBridgeInput {
        steps: vec![
            VarianceBridgeStepInput {
                label: "Start".to_owned(),
                kind: BridgeStepKind::Total,
                value: 100.0,
            },
            VarianceBridgeStepInput {
                label: "Gain".to_owned(),
                kind: BridgeStepKind::Delta,
                value: 25.0,
            },
        ],
        total_color: None,
        positive_color: None,
        negative_color: None,
        total_label: None,
        positive_label: None,
        negative_label: None,
        axis_label: None,
        value_fmt: None,
        y_lim: None,
        show_values: false,
        legend_loc: None,
        legend_ncol: None,
        marks: Vec::new(),
    };
    let vb_no_marks = render_variance_bridge(&vb_base, vp, &theme, &shaper).unwrap();
    assert!(!text_contents(&vb_no_marks.scene.primitives).contains(&"Total".to_owned()));

    let vb_auto_marks = render_variance_bridge(
        &VarianceBridgeInput {
            marks: vec![three_marks[0].clone()],
            y_lim: Some((0.0, 150.0)),
            ..vb_base.clone()
        },
        vp,
        &theme,
        &shaper,
    )
    .unwrap();
    let vb_auto_texts = text_contents(&vb_auto_marks.scene.primitives);
    assert!(vb_auto_texts.contains(&"Ref Entry".to_owned()));
    assert!(
        !vb_auto_texts.contains(&"Total".to_owned())
            && !vb_auto_texts.contains(&"Positive".to_owned()),
        "SuppressByDefault with omitted legendLoc must emit marks-only Top legend"
    );

    let vb_explicit = render_variance_bridge(
        &VarianceBridgeInput {
            marks: vec![three_marks[0].clone()],
            y_lim: Some((0.0, 150.0)),
            legend_loc: Some(ChartLegendLoc::Top),
            ..vb_base
        },
        vp,
        &theme,
        &shaper,
    )
    .unwrap();
    let vb_exp_texts = text_contents(&vb_explicit.scene.primitives);
    assert!(vb_exp_texts.contains(&"Total".to_owned()));
    assert!(vb_exp_texts.contains(&"Positive".to_owned()));
    assert!(vb_exp_texts.contains(&"Ref Entry".to_owned()));

    // 3. SuppressByDefault -> ShowWhenNonEmpty: multiScenarioLines (PAV endLabels clear Top mark legend).
    let msl_base = MultiScenarioLinesInput {
        categories: vec!["Y1".to_owned(), "Y2".to_owned()],
        series: vec![
            LineSeriesInput {
                name: "Bull".to_owned(),
                values: vec![Some(80.0), Some(100.0)],
                color: None,
                line_style: None,
                marker: SeriesMarker::Auto,
            },
            LineSeriesInput {
                name: "Base".to_owned(),
                values: vec![Some(75.0), Some(98.0)],
                color: None,
                line_style: None,
                marker: SeriesMarker::Auto,
            },
        ],
        forecast_start: None,
        axis_label: None,
        value_fmt: None,
        y_lim: Some((0.0, 100.0)),
        domain_mode: None,
        end_labels: EndLabelMode::NameAndValue,
        legend_loc: None,
        legend_ncol: None,
        marks: vec![ChartMark::PointMarker(PointMarkerMark {
            category_index: 0,
            value: 60.0,
            shape: Some(ChartMarkerShape::TriangleUp),
            label: Some("Consensus".to_owned()),
            label_placement: Some(MarkLabelPlacement::Legend),
            color: None,
        })],
    };
    let msl_auto = render_multi_scenario_lines(&msl_base, vp, &theme, &shaper).unwrap();
    let msl_texts = text_contents(&msl_auto.scene.primitives);
    assert!(msl_texts.contains(&"Consensus".to_owned()));
    assert!(!msl_texts.contains(&"Bull".to_owned())); // only "Bull 100" end label, not legend entry
    assert!(
        msl_auto.diagnostics.is_empty(),
        "PAV end labels should clear auto-shown Top mark legend: {:?}",
        msl_auto.diagnostics
    );
    let legend_box = msl_auto
        .scene
        .primitives
        .iter()
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "Consensus" => Some(Aabb::from_rect(
                measure_chart_text_aabb(&shaper, &theme.font_families, t),
            )),
            _ => None,
        })
        .unwrap();
    let bull_end_box = msl_auto
        .scene
        .primitives
        .iter()
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content.starts_with("Bull ") => Some(Aabb::from_rect(
                measure_chart_text_aabb(&shaper, &theme.font_families, t),
            )),
            _ => None,
        })
        .unwrap();
    assert!(bull_end_box.top >= legend_box.bottom);

    // With endLabels: None, multiScenarioLines defaults to ShowWhenNonEmpty ([Bull, Base, Consensus]).
    let msl_no_end = render_multi_scenario_lines(
        &MultiScenarioLinesInput {
            end_labels: EndLabelMode::None,
            ..msl_base
        },
        vp,
        &theme,
        &shaper,
    )
    .unwrap();
    let msl_no_end_texts = text_contents(&msl_no_end.scene.primitives);
    assert!(msl_no_end_texts.contains(&"Bull".to_owned()));
    assert!(msl_no_end_texts.contains(&"Base".to_owned()));
    assert!(msl_no_end_texts.contains(&"Consensus".to_owned()));

    // 4. Remaining 5 ShowWhenNonEmpty presets emit mark legend entries too.
    let single_mark = vec![three_marks[0].clone()];
    let bar_series = vec![BarSeriesInput {
        name: "S1".to_owned(),
        values: vec![20.0, 40.0],
        color: None,
    }];
    let stb_out = render_stacked_timeline_bars(
        &StackedTimelineBarsInput {
            categories: vec!["A".to_owned(), "B".to_owned()],
            series: bar_series.clone(),
            forecast_start: None,
            axis_label: None,
            value_fmt: None,
            y_lim: Some((0.0, 100.0)),
            show_totals: false,
            legend_loc: None,
            legend_ncol: None,
            marks: single_mark.clone(),
        },
        vp,
        &theme,
        &shaper,
    )
    .unwrap();
    assert!(text_contents(&stb_out.scene.primitives).contains(&"Ref Entry".to_owned()));

    let gb_out = render_grouped_bars(
        &GroupedBarsInput {
            categories: vec!["A".to_owned(), "B".to_owned()],
            series: bar_series.clone(),
            axis_label: None,
            value_fmt: None,
            y_lim: Some((0.0, 100.0)),
            show_values: false,
            legend_loc: Some(ChartLegendLoc::UpperRight),
            legend_ncol: None,
            marks: single_mark.clone(),
        },
        vp,
        &theme,
        &shaper,
    )
    .unwrap();
    assert!(text_contents(&gb_out.scene.primitives).contains(&"Ref Entry".to_owned()));

    let hb_out = render_horizontal_bars(
        &HorizontalBarsInput {
            categories: vec!["A".to_owned(), "B".to_owned()],
            values: vec![20.0, 40.0],
            highlight_index: None,
            bar_color: None,
            highlight_color: None,
            bar_label: None,
            highlight_label: None,
            axis_label: None,
            value_fmt: None,
            x_lim: Some((0.0, 100.0)),
            show_values: false,
            legend_loc: None,
            legend_ncol: None,
            marks: single_mark.clone(),
        },
        vp,
        &theme,
        &shaper,
    )
    .unwrap();
    assert!(text_contents(&hb_out.scene.primitives).contains(&"Ref Entry".to_owned()));

    let ghb_out = render_grouped_horizontal_bars(
        &GroupedHorizontalBarsInput {
            categories: vec!["A".to_owned(), "B".to_owned()],
            series: bar_series,
            axis_label: None,
            value_fmt: None,
            x_lim: Some((0.0, 100.0)),
            show_values: false,
            legend_loc: None,
            legend_ncol: None,
            marks: single_mark.clone(),
        },
        vp,
        &theme,
        &shaper,
    )
    .unwrap();
    assert!(text_contents(&ghb_out.scene.primitives).contains(&"Ref Entry".to_owned()));

    let ff_out = render_football_field(
        &FootballFieldInput {
            ranges: vec![FootballFieldRangeInput {
                label: "DCF".to_owned(),
                low: 20.0,
                high: 60.0,
                midpoint: None,
                color: None,
            }],
            bar_color: None,
            midpoint_color: None,
            range_label: Some("Range".to_owned()),
            midpoint_label: None,
            axis_label: None,
            value_fmt: None,
            x_lim: Some((0.0, 100.0)),
            domain_mode: None,
            show_values: false,
            legend_loc: None,
            legend_ncol: None,
            marks: single_mark,
        },
        vp,
        &theme,
        &shaper,
    )
    .unwrap();
    let ff_texts = text_contents(&ff_out.scene.primitives);
    assert!(ff_texts.contains(&"Range".to_owned()));
    assert!(ff_texts.contains(&"Ref Entry".to_owned()));
}

#[test]
fn c05_scenario_8_diagnostics_collision_missing_glyph_under_too_small_and_pdf_determinism() {
    use crate::charts::{BandMark, BandSpan, MarkLabelPlacement, PointMarkerMark};
    use crate::images::ImageAssets;
    use serde_json::json;

    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();

    // 1. CHART_LABEL_COLLISION from colliding inline band & pointMarker labels.
    let tight_vp = ChartViewport::new(pt(210.0), pt(120.0)).unwrap();
    let colliding = TimelineBarsInput {
        categories: vec!["A".to_owned()],
        values: vec![10.0],
        forecast_start: None,
        actual_color: None,
        forecast_color: None,
        actual_label: None,
        forecast_label: None,
        axis_label: None,
        value_fmt: None,
        y_lim: Some((0.0, 100.0)),
        show_values: false,
        legend_loc: None,
        legend_ncol: None,
        marks: (0..5)
            .map(|i| {
                ChartMark::Band(BandMark {
                    span: BandSpan::Value {
                        start: 40.0,
                        end: 42.0,
                    },
                    label: Some(format!("Long Overlapping Band Label {i}")),
                    label_placement: Some(MarkLabelPlacement::Inline),
                    color: None,
                    opacity: None,
                    edge_style: None,
                })
            })
            .collect(),
    };
    let col_out = render_timeline_bars(&colliding, tight_vp, &theme, &shaper).unwrap();
    assert!(
        col_out
            .diagnostics
            .iter()
            .any(|d| d.code == DiagnosticCode::ChartLabelCollision),
        "expected CHART_LABEL_COLLISION for stacked band labels, got {:?}",
        col_out.diagnostics
    );

    // Colliding inline pointMarker labels at the same anchor propagate through mark_label_boxes
    // into CHART_LABEL_COLLISION.
    let colliding_pm = TimelineBarsInput {
        marks: (0..9)
            .map(|i| {
                ChartMark::PointMarker(PointMarkerMark {
                    category_index: 0,
                    value: 50.0,
                    shape: None,
                    label: Some(format!("Marker Label {i}")),
                    label_placement: Some(MarkLabelPlacement::Inline),
                    color: None,
                })
            })
            .collect(),
        ..colliding.clone()
    };
    let col_pm_out = render_timeline_bars(&colliding_pm, tight_vp, &theme, &shaper).unwrap();
    assert!(
        col_pm_out
            .diagnostics
            .iter()
            .any(|d| d.code == DiagnosticCode::ChartLabelCollision),
        "expected CHART_LABEL_COLLISION for stacked pointMarker labels, got {:?}",
        col_pm_out.diagnostics
    );

    // 2. MISSING_GLYPH on inline band & pointMarker labels on readable viewport.
    let ok_vp = ChartViewport::new(pt(420.0), pt(240.0)).unwrap();
    let inline_missing = TimelineBarsInput {
        marks: vec![
            ChartMark::Band(BandMark {
                span: BandSpan::Value {
                    start: 20.0,
                    end: 40.0,
                },
                label: Some("Zone \u{4E2D}".to_owned()),
                label_placement: Some(MarkLabelPlacement::Inline),
                color: None,
                opacity: None,
                edge_style: None,
            }),
            ChartMark::PointMarker(PointMarkerMark {
                category_index: 0,
                value: 70.0,
                shape: None,
                label: Some("Mark \u{6587}".to_owned()),
                label_placement: Some(MarkLabelPlacement::Inline),
                color: None,
            }),
        ],
        ..colliding.clone()
    };
    let mg_out = render_timeline_bars(&inline_missing, ok_vp, &theme, &shaper).unwrap();
    let mg = mg_out
        .diagnostics
        .iter()
        .find(|d| d.code == DiagnosticCode::MissingGlyph)
        .expect("expected MISSING_GLYPH for inline mark labels");
    assert!(mg.message.contains("U+4E2D") && mg.message.contains("U+6587"));

    // 3. MISSING_GLYPH parity on legend-placed mark label under CHART_TOO_SMALL.
    let tiny_vp = ChartViewport::new(pt(60.0), pt(40.0)).unwrap();
    let legend_missing = TimelineBarsInput {
        marks: vec![ChartMark::Band(BandMark {
            span: BandSpan::Value {
                start: 20.0,
                end: 40.0,
            },
            label: Some("Legend \u{6D4B}".to_owned()),
            label_placement: Some(MarkLabelPlacement::Legend),
            color: None,
            opacity: None,
            edge_style: None,
        })],
        ..colliding
    };
    let tiny_out = render_timeline_bars(&legend_missing, tiny_vp, &theme, &shaper).unwrap();
    assert!(
        tiny_out
            .diagnostics
            .iter()
            .any(|d| d.code == DiagnosticCode::ChartTooSmall)
    );
    let tiny_mg = tiny_out
        .diagnostics
        .iter()
        .find(|d| d.code == DiagnosticCode::MissingGlyph)
        .expect("expected MISSING_GLYPH parity for legend mark label under CHART_TOO_SMALL");
    assert!(tiny_mg.message.contains("U+6D4B"));

    // 4. Full compile() + bit-for-bit deterministic PDF bytes across light & dark themes.
    let make_theme = |bg: &str, ink: &str, accent: &str| {
        json!({
            "colors": { "bg": bg, "ink": ink, "accent": accent },
            "fonts": { "sans": ["Instrument Sans"] },
            "textStyles": {},
            "tableStyles": {},
            "chart": {
                "fontRole": "sans",
                "series": [accent, "#10b981"],
                "actualColor": accent,
                "forecastColor": "#93c5fd",
                "positiveColor": "#166534",
                "negativeColor": "#991b1b",
                "mutedBarColor": "#a1a1a1",
                "axisColor": ink,
                "gridColor": "#cbd5e1",
                "labelColor": ink,
                "mutedLabelColor": "#64748b",
                "forecastZoneFill": "#f1f5f9",
                "legendCardFill": bg,
                "legendCardBorder": "#cbd5e1",
                "calloutFill": bg,
                "referenceLineColor": "#64748b",
                "markerHaloColor": bg,
                "compactThresholds": { "narrowWidth": 300.0, "shortHeight": 190.0 },
                "minPlotSize": { "width": 80.0, "height": 50.0 },
                "typography": {
                    "regular": { "tickSize": 8.5, "axisLabelSize": 9.0, "valueSize": 8.5, "legendSize": 8.5 },
                    "compact": { "tickSize": 7.0, "axisLabelSize": 7.5, "valueSize": 7.0, "legendSize": 7.0 }
                }
            }
        })
    };
    let chart_node = json!({
        "type": "chart",
        "spec": {
            "type": "timelineBars",
            "categories": ["Q1", "Q2", "Q3", "Q4"],
            "values": [40.0, 65.0, 55.0, 80.0],
            "showValues": false,
            "marks": [
                {
                    "type": "band",
                    "span": { "type": "value", "start": 50.0, "end": 75.0 },
                    "label": "Target Range",
                    "labelPlacement": "legend",
                    "color": "accent",
                    "edgeStyle": "dashed"
                },
                {
                    "type": "band",
                    "span": { "type": "category", "startIndex": 2, "endIndex": 3 },
                    "color": "#10b981",
                    "opacity": 0.14
                },
                {
                    "type": "referenceLine",
                    "value": 60.0,
                    "label": "Avg",
                    "labelPlacement": "legend"
                },
                {
                    "type": "pointMarker",
                    "categoryIndex": 3,
                    "value": 88.0,
                    "shape": "diamond",
                    "label": "Peak",
                    "labelPlacement": "legend",
                    "color": "accent"
                }
            ]
        }
    });
    let doc_json = json!({
        "defaultPageSize": { "width": 640.0, "height": 360.0 },
        "themes": {
            "light": make_theme("#ffffff", "#111827", "#2563eb"),
            "dark": make_theme("#0f172a", "#f8fafc", "#38bdf8")
        },
        "defaultTheme": "light",
        "pages": [
            { "type": "page", "root": chart_node.clone() },
            { "type": "page", "theme": "dark", "root": chart_node }
        ]
    })
    .to_string();
    let images = ImageAssets::new();
    let c1 = crate::compile(&doc_json, &fonts, &images).unwrap();
    let c2 = crate::compile(&doc_json, &fonts, &images).unwrap();
    assert!(c1.diagnostics().is_empty(), "{:?}", c1.diagnostics());
    let pdf1 = c1.emit_pdf().unwrap();
    let pdf2 = c2.emit_pdf().unwrap();
    assert!(!pdf1.is_empty());
    assert_eq!(
        pdf1, pdf2,
        "emitted PDF bytes must be bit-for-bit identical"
    );
}

#[test]
fn polish_scenario_8_invisible_band_suppresses_inline_label() {
    use crate::charts::{BandMark, BandSpan};
    use crate::spec::Rgba;

    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(400.0), pt(220.0)).unwrap();
    let clear_blue = Rgba {
        r: 12,
        g: 95,
        b: 160,
        a: 0,
    };

    let render_with_band = |band: BandMark, y_lim: Option<(f64, f64)>| {
        let input = TimelineBarsInput {
            categories: vec!["Q1".to_owned(), "Q2".to_owned(), "Q3".to_owned()],
            values: vec![20.0, 50.0, 80.0],
            forecast_start: None,
            actual_color: None,
            forecast_color: None,
            actual_label: None,
            forecast_label: None,
            axis_label: None,
            value_fmt: None,
            y_lim,
            show_values: false,
            legend_loc: Some(ChartLegendLoc::None),
            legend_ncol: None,
            marks: vec![ChartMark::Band(band)],
        };
        render_timeline_bars(&input, vp, &theme, &shaper).unwrap()
    };
    let has_label = |out: &crate::charts::ChartOutput, text: &str| {
        out.scene
            .primitives
            .iter()
            .any(|p| matches!(p, ChartPrimitive::Text(t) if t.content == text))
    };

    // opacity == 0.0, edge_style == None -> suppressed.
    let ghost = render_with_band(
        BandMark {
            span: BandSpan::Value {
                start: 30.0,
                end: 60.0,
            },
            label: Some("Ghost Band".to_owned()),
            label_placement: None,
            color: None,
            opacity: Some(0.0),
            edge_style: None,
        },
        None,
    );
    assert!(
        !has_label(&ghost, "Ghost Band"),
        "invisible opacity=0 edgeless band must suppress its inline label"
    );

    // Positive control: opacity == 0.0 with visible in-domain edge_style -> emitted (`emitted_edge`).
    let edged_zero_fill = render_with_band(
        BandMark {
            span: BandSpan::Value {
                start: 30.0,
                end: 60.0,
            },
            label: Some("Edged Zero Fill".to_owned()),
            label_placement: None,
            color: None,
            opacity: Some(0.0),
            edge_style: Some(StrokeStyle::Solid),
        },
        None,
    );
    assert!(
        has_label(&edged_zero_fill, "Edged Zero Fill"),
        "opacity=0 band with visible boundary edges must emit its inline label"
    );

    // opacity == 0.0, edge_style == Some(Solid), both endpoints clamped outside y_lim -> suppressed.
    let clamped_edged = render_with_band(
        BandMark {
            span: BandSpan::Value {
                start: 10.0,
                end: 120.0,
            },
            label: Some("Clamped Edged".to_owned()),
            label_placement: None,
            color: None,
            opacity: Some(0.0),
            edge_style: Some(StrokeStyle::Solid),
        },
        Some((20.0, 80.0)),
    );
    assert!(
        !has_label(&clamped_edged, "Clamped Edged"),
        "opacity=0 band whose edges are both clamped outside y_lim must suppress its inline label"
    );

    // Quantized zero-height edgeless band -> suppressed.
    let zero_height = render_with_band(
        BandMark {
            span: BandSpan::Value {
                start: 50.0,
                end: 50.0 + 1e-12,
            },
            label: Some("Zero Height".to_owned()),
            label_placement: None,
            color: None,
            opacity: Some(0.25),
            edge_style: None,
        },
        Some((0.0, 100.0)),
    );
    assert!(
        !has_label(&zero_height, "Zero Height"),
        "quantized zero-height edgeless band must suppress its inline label"
    );

    // Transparent base color (#RRGGBB00) edgeless -> suppressed.
    let clear_edgeless = render_with_band(
        BandMark {
            span: BandSpan::Value {
                start: 30.0,
                end: 60.0,
            },
            label: Some("Clear Edgeless".to_owned()),
            label_placement: None,
            color: Some(clear_blue),
            opacity: Some(0.5),
            edge_style: None,
        },
        None,
    );
    assert!(
        !has_label(&clear_edgeless, "Clear Edgeless"),
        "transparent base color edgeless band must suppress its inline label"
    );

    // Transparent base color (#RRGGBB00) with edge_style -> omits edges and suppresses inline label.
    let clear_edged = render_with_band(
        BandMark {
            span: BandSpan::Value {
                start: 30.0,
                end: 60.0,
            },
            label: Some("Clear Edged".to_owned()),
            label_placement: None,
            color: Some(clear_blue),
            opacity: Some(0.5),
            edge_style: Some(StrokeStyle::Solid),
        },
        None,
    );
    assert!(
        !has_label(&clear_edged, "Clear Edged"),
        "transparent base color edged band must suppress its inline label"
    );
    let clear_clipped =
        clipped_children_for_plot(&clear_edged.scene.primitives, clear_edged.scene.plot_box);
    assert!(
        !clear_clipped.iter().any(
            |p| matches!(p, ChartPrimitive::Line { stroke, .. } if stroke.color == clear_blue)
        ),
        "transparent base color edged band must omit alpha=0 edge lines"
    );
}

#[test]
fn polish_scenario_9_unclipped_callout_leaders_and_diagonal_clearance() {
    use crate::charts::{ChartMarkerShape, PointMarkerMark};

    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let accent = rgb(192, 57, 43);

    // Anchor at top-right (y=100) with a referenceLine at y=95 (~8.6pt below plot_top, outside
    // diagonal/vertical anchor trim_start and inside E/W card half-height) plus Top legend +
    // axis_label creating headroom above plot_top so the callout card and its leader exit plot_box
    // cleanly across plot_top.
    let input = MultiScenarioLinesInput {
        categories: vec!["Q1".to_owned(), "Q2".to_owned(), "Q3".to_owned()],
        series: vec![LineSeriesInput {
            name: "Base".to_owned(),
            values: vec![Some(5.0), Some(10.0), Some(12.0)],
            color: Some(rgb(30, 58, 138)),
            line_style: None,
            marker: SeriesMarker::None,
        }],
        forecast_start: None,
        axis_label: Some("Index".to_owned()),
        value_fmt: None,
        y_lim: Some((0.0, 100.0)),
        domain_mode: None,
        end_labels: EndLabelMode::None,
        legend_loc: Some(ChartLegendLoc::Top),
        legend_ncol: None,
        marks: vec![
            ChartMark::ReferenceLine(ReferenceLineMark {
                value: 95.0,
                label: None,
                label_placement: None,
                color: Some(rgb(120, 120, 120)),
                line_style: Some(StrokeStyle::Solid),
            }),
            ChartMark::PointMarker(PointMarkerMark {
                category_index: 2,
                value: 100.0,
                shape: Some(ChartMarkerShape::Diamond),
                label: None,
                label_placement: None,
                color: Some(accent),
            }),
            ChartMark::Callout(CalloutMark {
                category_index: 2,
                value: 100.0,
                text: "Peak note".to_owned(),
                color: Some(accent),
            }),
        ],
    };
    let out = render_multi_scenario_lines(
        &input,
        ChartViewport::new(pt(420.0), pt(240.0)).unwrap(),
        &theme,
        &shaper,
    )
    .unwrap();
    let clipped = clipped_children_for_plot(&out.scene.primitives, out.scene.plot_box);
    assert!(
        !clipped
            .iter()
            .any(|p| matches!(p, ChartPrimitive::Circle { fill: Some(c), .. } if *c == accent)),
        "callout anchor dot must be emitted in unclipped primitives, not ClipRect"
    );
    assert!(
        !clipped
            .iter()
            .any(|p| matches!(p, ChartPrimitive::Line { stroke, .. } if stroke.color == accent)),
        "callout leader line must be emitted in unclipped primitives, not ClipRect"
    );
    let card_idx = out
        .scene
        .primitives
        .iter()
        .position(
            |p| matches!(p, ChartPrimitive::Rect { stroke: Some(s), .. } if s.color == accent),
        )
        .expect("expected unclipped callout card");
    let ChartPrimitive::Rect {
        rect: card_rect, ..
    } = out.scene.primitives[card_idx]
    else {
        unreachable!();
    };
    let plot_aabb = Aabb::from_rect(out.scene.plot_box);
    assert!(
        Aabb::from_rect(card_rect).exceeds(plot_aabb),
        "expected callout card {card_rect:?} to land outside plot_box {:?}",
        out.scene.plot_box
    );
    assert!(
        out.diagnostics.is_empty(),
        "expected zero diagnostics on clean out-of-plot callout, got {:?}",
        out.diagnostics
    );
    assert!(
        card_idx >= 2
            && card_idx + 1 < out.scene.primitives.len()
            && matches!(&out.scene.primitives[card_idx - 2], ChartPrimitive::Line { end, stroke, .. } if stroke.color == accent && f64::from(end.y.get()) < plot_aabb.top)
            && matches!(&out.scene.primitives[card_idx - 1], ChartPrimitive::Circle { fill: Some(c), .. } if *c == accent)
            && matches!(&out.scene.primitives[card_idx + 1], ChartPrimitive::Text(t) if t.content == "Peak note"),
        "expected unclipped leader Line exiting plot_top, anchor Circle, card Rect, and callout Text in order"
    );
}

#[test]
fn polish_scenario_10_ref_line_obstacles_and_deferred_gap_breaking() {
    use crate::charts::{ChartMarkerShape, PointMarkerMark};

    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let ref_color = rgb(180, 40, 40);
    let pm_color = rgb(20, 120, 90);

    // Place a pointMarker anchored at y=50 on a referenceLine at y=50 so its inline label crosses
    // adjacent reference lines, verifying deferred gap-breaking AND z-order before pointMarker shape.
    let input = MultiScenarioLinesInput {
        categories: vec!["A".to_owned(), "B".to_owned(), "C".to_owned()],
        series: vec![LineSeriesInput {
            name: "S".to_owned(),
            values: vec![Some(10.0), Some(15.0), Some(12.0)],
            color: Some(rgb(30, 58, 138)),
            line_style: None,
            marker: SeriesMarker::None,
        }],
        forecast_start: None,
        axis_label: None,
        value_fmt: None,
        y_lim: Some((0.0, 100.0)),
        domain_mode: None,
        end_labels: EndLabelMode::None,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: vec![
            ChartMark::ReferenceLine(ReferenceLineMark {
                value: 50.0,
                label: Some("Target".to_owned()),
                label_placement: None,
                color: Some(ref_color),
                line_style: Some(StrokeStyle::Dashed),
            }),
            ChartMark::ReferenceLine(ReferenceLineMark {
                value: 52.0,
                label: Some("Second".to_owned()),
                label_placement: None,
                color: Some(rgb(90, 90, 200)),
                line_style: Some(StrokeStyle::Solid),
            }),
            // Horizontal cluster right on top of y=50 so inline label must either move away from y=50
            // or break the ref line & emit a backdrop.
            ChartMark::PointMarker(PointMarkerMark {
                category_index: 1,
                value: 50.0,
                shape: Some(ChartMarkerShape::Diamond),
                label: Some("Cross".to_owned()),
                label_placement: None,
                color: Some(pm_color),
            }),
        ],
    };
    let out = render_multi_scenario_lines(
        &input,
        ChartViewport::new(pt(400.0), pt(220.0)).unwrap(),
        &theme,
        &shaper,
    )
    .unwrap();
    let clipped = clipped_children_for_plot(&out.scene.primitives, out.scene.plot_box);
    let series_idx = clipped
        .iter()
        .position(|p| matches!(p, ChartPrimitive::Path { .. }))
        .expect("expected polyline path");
    let ref_indices: Vec<usize> = clipped
        .iter()
        .enumerate()
        .filter_map(|(i, p)| {
            matches!(p, ChartPrimitive::Line { stroke, .. } if stroke.color == ref_color)
                .then_some(i)
        })
        .collect();
    let pm_idx = clipped
        .iter()
        .position(|p| matches!(p, ChartPrimitive::Polygon { fill: Some(c), .. } if *c == pm_color))
        .expect("expected pointMarker polygon");
    assert!(!ref_indices.is_empty());
    assert!(ref_indices.iter().all(|&i| i > series_idx && i < pm_idx));

    // With two dense ref lines at y=50 and y=52, force a label directly across y=50 by placing
    // vertical chart pointMarker at y=46 with dense bar-free gap and assert either no overlap or broken line.
    let mut forced = input;
    forced.marks = vec![
        ChartMark::ReferenceLine(ReferenceLineMark {
            value: 56.0,
            label: None,
            label_placement: None,
            color: Some(ref_color),
            line_style: Some(StrokeStyle::Dashed),
        }),
        ChartMark::ReferenceLine(ReferenceLineMark {
            value: 50.0,
            label: None,
            label_placement: None,
            color: Some(ref_color),
            line_style: Some(StrokeStyle::Dashed),
        }),
        ChartMark::ReferenceLine(ReferenceLineMark {
            value: 44.0,
            label: None,
            label_placement: None,
            color: Some(ref_color),
            line_style: Some(StrokeStyle::Dashed),
        }),
        ChartMark::PointMarker(PointMarkerMark {
            category_index: 1,
            value: 50.0,
            shape: Some(ChartMarkerShape::Circle),
            label: Some("ForcedCross".to_owned()),
            label_placement: None,
            color: Some(pm_color),
        }),
    ];
    let out_forced = render_multi_scenario_lines(
        &forced,
        ChartViewport::new(pt(360.0), pt(160.0)).unwrap(),
        &theme,
        &shaper,
    )
    .unwrap();
    let pm_label_idx = out_forced
        .scene
        .primitives
        .iter()
        .position(|p| matches!(p, ChartPrimitive::Text(t) if t.content == "ForcedCross"))
        .expect("expected ForcedCross label");
    assert!(
        pm_label_idx > 0
            && matches!(
                &out_forced.scene.primitives[pm_label_idx - 1],
                ChartPrimitive::Rect { fill: Some(c), stroke: None, .. } if *c == theme.callout_fill
            ),
        "pointMarker label crossing referenceLine must emit callout_fill backdrop"
    );
    let forced_clipped =
        clipped_children_for_plot(&out_forced.scene.primitives, out_forced.scene.plot_box);
    let broken_segs = forced_clipped
        .iter()
        .filter(|p| matches!(p, ChartPrimitive::Line { stroke, .. } if stroke.color == ref_color))
        .count();
    assert!(
        broken_segs > 3,
        "referenceLine strokes must defer gap-breaking around pointMarker inline labels (got {broken_segs} segments for 3 ref lines)"
    );

    // Band inline label and second referenceLine inline label intersecting prior referenceLines
    // score against them (emit callout_fill backdrop) and defer-break EACH intersected line individually.
    let ref_top = rgb(190, 30, 30);
    let ref_bot = rgb(160, 70, 20);
    let ref_b = rgb(30, 90, 190);
    let band_ref_input = MultiScenarioLinesInput {
        categories: vec!["A".to_owned(), "B".to_owned(), "C".to_owned()],
        series: vec![LineSeriesInput {
            name: "S".to_owned(),
            values: vec![Some(5.0), Some(8.0), Some(6.0)],
            color: Some(rgb(30, 58, 138)),
            line_style: None,
            marker: SeriesMarker::None,
        }],
        forecast_start: None,
        axis_label: None,
        value_fmt: None,
        y_lim: Some((0.0, 100.0)),
        domain_mode: None,
        end_labels: EndLabelMode::None,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: vec![
            // Prior reference lines with distinct colors straddling ref_b (60) and BandMid (50..70).
            ChartMark::ReferenceLine(ReferenceLineMark {
                value: 66.0,
                label: None,
                label_placement: None,
                color: Some(ref_top),
                line_style: Some(StrokeStyle::Solid),
            }),
            ChartMark::ReferenceLine(ReferenceLineMark {
                value: 54.0,
                label: None,
                label_placement: None,
                color: Some(ref_bot),
                line_style: Some(StrokeStyle::Solid),
            }),
            ChartMark::ReferenceLine(ReferenceLineMark {
                value: 60.0,
                label: Some("RefB".to_owned()),
                label_placement: None,
                color: Some(ref_b),
                line_style: Some(StrokeStyle::Dashed),
            }),
            ChartMark::Band(crate::charts::BandMark {
                span: crate::charts::BandSpan::Value {
                    start: 50.0,
                    end: 70.0,
                },
                label: Some("BandMid".to_owned()),
                label_placement: None,
                color: Some(rgb(16, 120, 180)),
                opacity: Some(0.15),
                edge_style: None,
            }),
        ],
    };
    let br_vp = ChartViewport::new(pt(360.0), pt(140.0)).unwrap();
    let out_br = render_multi_scenario_lines(&band_ref_input, br_vp, &theme, &shaper).unwrap();
    let br_resolved_vp = theme.resolve_viewport(br_vp).unwrap();
    let br_band_half = 0.5 * crate::charts::marks::ref_line_stroke_width_pt(br_resolved_vp) + 0.5;
    let br_clipped = clipped_children_for_plot(&out_br.scene.primitives, out_br.scene.plot_box);
    let mut label_pills: Vec<(&str, Aabb)> = Vec::new();
    for label_text in ["RefB", "BandMid"] {
        let idx = out_br
            .scene
            .primitives
            .iter()
            .position(|p| matches!(p, ChartPrimitive::Text(t) if t.content == label_text))
            .unwrap_or_else(|| panic!("expected `{label_text}` label"));
        assert!(
            idx > 0,
            "`{label_text}` overlapping prior referenceLine must emit callout_fill backdrop"
        );
        let ChartPrimitive::Rect {
            rect: pill_rect,
            fill: Some(c),
            stroke: None,
            ..
        } = out_br.scene.primitives[idx - 1]
        else {
            panic!("`{label_text}` must be preceded by an unstroked callout_fill backdrop Rect");
        };
        assert_eq!(c, theme.callout_fill);
        label_pills.push((label_text, Aabb::from_rect(pill_rect)));
    }
    struct RefLineSegments {
        name: &'static str,
        y: f64,
        spans: Vec<(f64, f64)>,
    }
    let ref_line_segs: Vec<RefLineSegments> = [("ref_top", ref_top), ("ref_bot", ref_bot)]
        .into_iter()
        .map(|(name, line_color)| {
            let segs: Vec<(f64, f64, f64)> = br_clipped
                .iter()
                .filter_map(|p| match p {
                    ChartPrimitive::Line { start, end, stroke } if stroke.color == line_color => {
                        let x0 = f64::from(start.x.get()).min(f64::from(end.x.get()));
                        let x1 = f64::from(start.x.get()).max(f64::from(end.x.get()));
                        Some((f64::from(start.y.get()), x0, x1))
                    }
                    _ => None,
                })
                .collect();
            assert!(!segs.is_empty(), "expected segments for `{name}`");
            let y = segs[0].0;
            RefLineSegments {
                name,
                y,
                spans: segs.into_iter().map(|(_, x0, x1)| (x0, x1)).collect(),
            }
        })
        .collect();
    for &(label_text, pill) in &label_pills {
        let mut crossed_lines = 0_usize;
        for line in &ref_line_segs {
            if pill.bottom > line.y - br_band_half && pill.top < line.y + br_band_half {
                crossed_lines += 1;
                for &(x0, x1) in &line.spans {
                    assert!(
                        x1 <= pill.left + 1e-3 || x0 >= pill.right - 1e-3,
                        "`{}` segment [{x0:.2}, {x1:.2}] must break clear of `{label_text}` backdrop [{:.2}, {:.2}]",
                        line.name,
                        pill.left,
                        pill.right
                    );
                }
            }
        }
        assert!(
            crossed_lines >= 1,
            "expected `{label_text}` backdrop {pill:?} to intersect at least one prior referenceLine band (band_half={br_band_half})"
        );
    }

    // Horizontal orientation (`horizontalBars`): vertical referenceLine defers gap-breaking around
    // a pointMarker inline label and keeps z-order between bar rects and pointMarker shapes.
    let h_ref_color = rgb(185, 35, 35);
    let h_pm_color = rgb(20, 120, 90);
    let h_input = crate::charts::HorizontalBarsInput {
        categories: vec!["R1".to_owned(), "R2".to_owned(), "R3".to_owned()],
        values: vec![10.0, 12.0, 8.0],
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
        marks: vec![
            ChartMark::ReferenceLine(ReferenceLineMark {
                value: 46.0,
                label: None,
                label_placement: None,
                color: Some(h_ref_color),
                line_style: Some(StrokeStyle::Dashed),
            }),
            ChartMark::ReferenceLine(ReferenceLineMark {
                value: 50.0,
                label: None,
                label_placement: None,
                color: Some(h_ref_color),
                line_style: Some(StrokeStyle::Dashed),
            }),
            ChartMark::ReferenceLine(ReferenceLineMark {
                value: 54.0,
                label: None,
                label_placement: None,
                color: Some(h_ref_color),
                line_style: Some(StrokeStyle::Dashed),
            }),
            ChartMark::PointMarker(PointMarkerMark {
                category_index: 1,
                value: 50.0,
                shape: Some(ChartMarkerShape::Diamond),
                label: Some("HCross".to_owned()),
                label_placement: None,
                color: Some(h_pm_color),
            }),
        ],
    };
    let h_out = crate::charts::render_horizontal_bars(
        &h_input,
        ChartViewport::new(pt(320.0), pt(180.0)).unwrap(),
        &theme,
        &shaper,
    )
    .unwrap();
    let h_lbl_idx = h_out
        .scene
        .primitives
        .iter()
        .position(|p| matches!(p, ChartPrimitive::Text(t) if t.content == "HCross"))
        .expect("expected HCross horizontal pointMarker label");
    assert!(
        h_lbl_idx > 0
            && matches!(
                &h_out.scene.primitives[h_lbl_idx - 1],
                ChartPrimitive::Rect { fill: Some(c), stroke: None, .. } if *c == theme.callout_fill
            ),
        "horizontal pointMarker label crossing vertical referenceLine must emit callout_fill backdrop"
    );
    let h_clipped = clipped_children_for_plot(&h_out.scene.primitives, h_out.scene.plot_box);
    let h_last_bar = h_clipped
        .iter()
        .rposition(|p| matches!(p, ChartPrimitive::Rect { .. }))
        .expect("expected horizontal bar rect");
    let h_pm_idx = h_clipped
        .iter()
        .position(
            |p| matches!(p, ChartPrimitive::Polygon { fill: Some(c), .. } if *c == h_pm_color),
        )
        .expect("expected horizontal pointMarker polygon");
    let h_ref_entries: Vec<(usize, Point, Point)> = h_clipped
        .iter()
        .enumerate()
        .filter_map(|(i, p)| match p {
            ChartPrimitive::Line { start, end, stroke } if stroke.color == h_ref_color => {
                Some((i, *start, *end))
            }
            _ => None,
        })
        .collect();
    assert!(
        h_ref_entries
            .iter()
            .all(|(i, _, _)| *i > h_last_bar && *i < h_pm_idx)
    );
    assert!(
        h_ref_entries.len() > 3,
        "horizontal vertical-stroke referenceLines must defer gap-breaking around pointMarker label (got {} segments for 3 lines)",
        h_ref_entries.len()
    );

    // Combined clipped z-order when all three clipped mark layers coexist:
    // band fill/edges (prepended at 0..0) < series bars < deferred refLine < pointMarker shape.
    let z_band = rgb(20, 90, 170);
    let z_bar = rgb(50, 70, 90);
    let z_ref = rgb(190, 35, 35);
    let z_pm = rgb(20, 130, 80);
    let z_out = render_timeline_bars(
        &TimelineBarsInput {
            categories: vec!["Q1".to_owned(), "Q2".to_owned(), "Q3".to_owned()],
            values: vec![30.0, 60.0, 45.0],
            forecast_start: None,
            actual_color: Some(z_bar),
            forecast_color: None,
            actual_label: None,
            forecast_label: None,
            axis_label: None,
            value_fmt: None,
            y_lim: Some((0.0, 100.0)),
            show_values: false,
            legend_loc: Some(ChartLegendLoc::None),
            legend_ncol: None,
            marks: vec![
                ChartMark::PointMarker(PointMarkerMark {
                    category_index: 1,
                    value: 60.0,
                    shape: Some(ChartMarkerShape::Diamond),
                    label: None,
                    label_placement: None,
                    color: Some(z_pm),
                }),
                ChartMark::ReferenceLine(ReferenceLineMark {
                    value: 50.0,
                    label: None,
                    label_placement: None,
                    color: Some(z_ref),
                    line_style: Some(StrokeStyle::Solid),
                }),
                ChartMark::Band(crate::charts::BandMark {
                    span: crate::charts::BandSpan::Value {
                        start: 20.0,
                        end: 80.0,
                    },
                    label: None,
                    label_placement: None,
                    color: Some(z_band),
                    opacity: Some(0.2),
                    edge_style: Some(StrokeStyle::Dashed),
                }),
            ],
        },
        ChartViewport::new(pt(360.0), pt(220.0)).unwrap(),
        &theme,
        &shaper,
    )
    .unwrap();
    let z_clipped = clipped_children_for_plot(&z_out.scene.primitives, z_out.scene.plot_box);
    let last_band_idx = z_clipped
        .iter()
        .rposition(|p| {
            matches!(
                p,
                ChartPrimitive::Rect { fill: Some(c), .. }
                    if c.r == z_band.r && c.g == z_band.g && c.b == z_band.b
            ) || matches!(p, ChartPrimitive::Line { stroke, .. } if stroke.color == z_band)
        })
        .expect("expected band fill/edges");
    let first_bar_idx = z_clipped
        .iter()
        .position(|p| matches!(p, ChartPrimitive::Rect { fill: Some(c), .. } if *c == z_bar))
        .expect("expected first bar rect");
    let last_bar_idx = z_clipped
        .iter()
        .rposition(|p| matches!(p, ChartPrimitive::Rect { fill: Some(c), .. } if *c == z_bar))
        .expect("expected last bar rect");
    let ref_idx = z_clipped
        .iter()
        .position(|p| matches!(p, ChartPrimitive::Line { stroke, .. } if stroke.color == z_ref))
        .expect("expected deferred referenceLine segment");
    let pm_idx = z_clipped
        .iter()
        .position(|p| matches!(p, ChartPrimitive::Polygon { fill: Some(c), .. } if *c == z_pm))
        .expect("expected pointMarker polygon");
    assert!(
        last_band_idx < first_bar_idx && last_bar_idx < ref_idx && ref_idx < pm_idx,
        "expected band ({last_band_idx}) < bars ({first_bar_idx}..={last_bar_idx}) < refLine ({ref_idx}) < pointMarker ({pm_idx})"
    );
}

#[test]
fn polish_scenario_10_callout_avoids_unlabeled_reference_line() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(420.0), pt(240.0)).unwrap();
    let accent = rgb(192, 57, 43);

    let make_input = |marks: Vec<ChartMark>| MultiScenarioLinesInput {
        categories: vec!["Q1".to_owned(), "Q2".to_owned(), "Q3".to_owned()],
        // Keep series far at bottom so NO series obstacle sits near y=50..70.
        series: vec![LineSeriesInput {
            name: "Low".to_owned(),
            values: vec![Some(5.0), Some(5.0), Some(5.0)],
            color: Some(rgb(30, 58, 138)),
            line_style: None,
            marker: SeriesMarker::None,
        }],
        forecast_start: None,
        axis_label: None,
        value_fmt: None,
        y_lim: Some((0.0, 100.0)),
        domain_mode: None,
        end_labels: EndLabelMode::None,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks,
    };

    let co = ChartMark::Callout(CalloutMark {
        category_index: 1,
        value: 50.0,
        text: "Focus".to_owned(),
        color: Some(accent),
    });

    // Baseline without referenceLine: callout picks preferred Tier-0 `N` directly above anchor.
    let out_base =
        render_multi_scenario_lines(&make_input(vec![co.clone()]), vp, &theme, &shaper).unwrap();
    let (base_start, base_end) = out_base
        .scene
        .primitives
        .iter()
        .find_map(|p| match p {
            ChartPrimitive::Line { start, end, stroke } if stroke.color == accent => {
                Some((*start, *end))
            }
            _ => None,
        })
        .expect("expected baseline callout leader");
    assert!(
        (base_end.x.get() - base_start.x.get()).abs() < 1e-2
            && base_end.y.get() < base_start.y.get() - 10.0,
        "expected baseline Tier-0 N leader, got {base_start:?} -> {base_end:?}"
    );

    // Add an UNLABELED referenceLine at y=58 (cutting directly across Tier-0 N ray/card).
    let ref_color = rgb(100, 116, 139);
    let out_blocked = render_multi_scenario_lines(
        &make_input(vec![
            ChartMark::ReferenceLine(ReferenceLineMark {
                value: 58.0,
                label: None,
                label_placement: None,
                color: Some(ref_color),
                line_style: Some(StrokeStyle::Dashed),
            }),
            co,
        ]),
        vp,
        &theme,
        &shaper,
    )
    .unwrap();
    let blocked_clipped =
        clipped_children_for_plot(&out_blocked.scene.primitives, out_blocked.scene.plot_box);
    let ref_y = blocked_clipped
        .iter()
        .find_map(|p| match p {
            ChartPrimitive::Line { start, stroke, .. } if stroke.color == ref_color => {
                Some(start.y.get())
            }
            _ => None,
        })
        .expect("expected unlabeled referenceLine segment");
    let (blk_start, blk_end) = out_blocked
        .scene
        .primitives
        .iter()
        .find_map(|p| match p {
            ChartPrimitive::Line { start, end, stroke } if stroke.color == accent => {
                Some((*start, *end))
            }
            _ => None,
        })
        .expect("expected relocated callout leader");
    assert!(
        ref_y < blk_start.y.get() && ref_y > base_end.y.get() - 10.0,
        "sanity: unlabeled ref_y={ref_y} must intersect baseline N zone ({}..{})",
        base_end.y.get(),
        blk_start.y.get()
    );
    assert!(
        blk_end.y.get() > ref_y,
        "callout must relocate below/beside unlabeled referenceLine at y={ref_y} (got {blk_start:?} -> {blk_end:?})"
    );
    let card_rect = out_blocked
        .scene
        .primitives
        .iter()
        .find_map(|p| match p {
            ChartPrimitive::Rect {
                rect,
                stroke: Some(s),
                ..
            } if s.color == accent => Some(*rect),
            _ => None,
        })
        .expect("expected callout card");
    assert!(
        card_rect.y().get() > ref_y,
        "relocated callout card top ({}) must clear unlabeled referenceLine y={ref_y}",
        card_rect.y().get()
    );
}

#[test]
fn polish_scenario_8_default_mark_colors_and_band_swatch_edge_cases() {
    use crate::charts::{
        BandMark, BandSpan, ChartMarkerShape, LegendSwatch, MarkLabelPlacement, PointMarkerMark,
        collect_mark_legend_entries,
    };

    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let mut theme = sample_theme();
    theme.actual_color = rgb(10, 80, 140);
    theme.reference_line_color = rgb(180, 45, 30);
    theme.series[0] = rgb(40, 130, 70);

    let input = MultiScenarioLinesInput {
        categories: vec!["A".to_owned(), "B".to_owned(), "C".to_owned()],
        series: vec![LineSeriesInput {
            name: "S".to_owned(),
            values: vec![Some(20.0), Some(40.0), Some(30.0)],
            color: Some(rgb(90, 90, 90)),
            line_style: None,
            marker: SeriesMarker::None,
        }],
        forecast_start: None,
        axis_label: None,
        value_fmt: None,
        y_lim: Some((0.0, 100.0)),
        domain_mode: None,
        end_labels: EndLabelMode::None,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: vec![
            ChartMark::Band(BandMark {
                span: BandSpan::Value {
                    start: 10.0,
                    end: 25.0,
                },
                label: Some("BandLbl".to_owned()),
                label_placement: None,
                color: None,
                opacity: None,
                edge_style: None,
            }),
            ChartMark::ReferenceLine(ReferenceLineMark {
                value: 75.0,
                label: Some("RefLbl".to_owned()),
                label_placement: None,
                color: None,
                line_style: None,
            }),
            ChartMark::PointMarker(PointMarkerMark {
                category_index: 1,
                value: 40.0,
                shape: Some(ChartMarkerShape::Circle),
                label: None,
                label_placement: None,
                color: None,
            }),
            ChartMark::Callout(CalloutMark {
                category_index: 2,
                value: 30.0,
                text: "CalloutLbl".to_owned(),
                color: None,
            }),
        ],
    };
    let out = render_multi_scenario_lines(
        &input,
        ChartViewport::new(pt(420.0), pt(240.0)).unwrap(),
        &theme,
        &shaper,
    )
    .unwrap();
    let clipped = clipped_children_for_plot(&out.scene.primitives, out.scene.plot_box);
    assert!(clipped.iter().any(|p| matches!(
        p,
        ChartPrimitive::Rect { fill: Some(c), .. }
            if c.r == theme.actual_color.r && c.g == theme.actual_color.g && c.b == theme.actual_color.b && c.a > 0
    )));
    assert!(clipped.iter().any(|p| matches!(
        p,
        ChartPrimitive::Line { stroke, .. } if stroke.color == theme.reference_line_color
    )));
    assert!(clipped.iter().any(|p| matches!(
        p,
        ChartPrimitive::Circle { fill: Some(c), .. } if *c == theme.reference_line_color
    )));
    assert!(out.scene.primitives.iter().any(|p| matches!(
        p,
        ChartPrimitive::Rect { stroke: Some(s), .. } if s.color == theme.series[0]
    )));

    // LegendSwatch::Band edge cases: opacity == 0.0 -> a == 0 with base stroke;
    // transparent base color (#RRGGBB00) with opacity > 0 -> stays a == 0.
    let base = rgb(12, 95, 160);
    let transparent_base = crate::spec::Rgba {
        r: 12,
        g: 95,
        b: 160,
        a: 0,
    };
    let entries = collect_mark_legend_entries(
        &[
            ChartMark::Band(BandMark {
                span: BandSpan::Value {
                    start: 0.0,
                    end: 10.0,
                },
                label: Some("ZeroOpacity".to_owned()),
                label_placement: Some(MarkLabelPlacement::Legend),
                color: Some(base),
                opacity: Some(0.0),
                edge_style: None,
            }),
            ChartMark::Band(BandMark {
                span: BandSpan::Value {
                    start: 0.0,
                    end: 10.0,
                },
                label: Some("ClearBase".to_owned()),
                label_placement: Some(MarkLabelPlacement::Legend),
                color: Some(transparent_base),
                opacity: Some(0.5),
                edge_style: None,
            }),
        ],
        &theme,
    );
    assert_eq!(entries.len(), 2);
    assert_eq!(entries[0].color.a, 0);
    assert_eq!(entries[0].swatch, LegendSwatch::Band { stroke: Some(base) });
    assert_eq!(entries[1].color.a, 0);
    assert_eq!(
        entries[1].swatch,
        LegendSwatch::Band {
            stroke: Some(transparent_base)
        }
    );
}

#[test]
fn polish_scenario_9_diagonal_leader_clears_host_diamond_point_marker() {
    use crate::charts::{ChartMarkerShape, PointMarkerMark};

    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let accent = rgb(192, 57, 43);

    // Block cardinal `N`'s card (directly north of y=50) without obstructing the 45-degree `NE`
    // ray so diagonal `NE` (2nd in CalloutDirection::ALL) is preferred at Tier 0 (`dist = 14pt`)
    // with 0 bogus self-crossings against the optically-scaled (1.15x) Diamond pointMarker corner.
    let input = MultiScenarioLinesInput {
        categories: vec!["Q1".to_owned(), "Q2".to_owned(), "Q3".to_owned()],
        series: vec![LineSeriesInput {
            name: "Flat".to_owned(),
            values: vec![Some(5.0), Some(5.0), Some(5.0)],
            color: Some(rgb(30, 58, 138)),
            line_style: None,
            marker: SeriesMarker::None,
        }],
        forecast_start: None,
        axis_label: None,
        value_fmt: None,
        y_lim: Some((0.0, 100.0)),
        domain_mode: None,
        end_labels: EndLabelMode::None,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: vec![
            ChartMark::PointMarker(PointMarkerMark {
                category_index: 1,
                value: 50.0,
                shape: Some(ChartMarkerShape::Diamond),
                label: None,
                label_placement: None,
                color: Some(accent),
            }),
            ChartMark::PointMarker(PointMarkerMark {
                category_index: 1,
                value: 60.0,
                shape: Some(ChartMarkerShape::Circle),
                label: Some("N".to_owned()),
                label_placement: None,
                color: Some(rgb(70, 70, 70)),
            }),
            ChartMark::Callout(CalloutMark {
                category_index: 1,
                value: 50.0,
                text: "Diag".to_owned(),
                color: Some(accent),
            }),
        ],
    };
    let out = render_multi_scenario_lines(
        &input,
        ChartViewport::new(pt(460.0), pt(260.0)).unwrap(),
        &theme,
        &shaper,
    )
    .unwrap();
    let (start, end) = out
        .scene
        .primitives
        .iter()
        .find_map(|p| match p {
            ChartPrimitive::Line { start, end, stroke } if stroke.color == accent => {
                Some((*start, *end))
            }
            _ => None,
        })
        .expect("expected unclipped diagonal callout leader");
    let dx = f64::from(end.x.get() - start.x.get());
    let dy = f64::from(end.y.get() - start.y.get());
    assert!(
        dx > 5.0 && dy < -5.0,
        "expected NE diagonal leader (0 self-crossings at Tier 0), got dx={dx}, dy={dy}"
    );
    let len = dx.hypot(dy);
    assert!(
        (len - 14.0).abs() < 1.0,
        "expected Tier-0 leader length ~14pt, got {len}"
    );
}
