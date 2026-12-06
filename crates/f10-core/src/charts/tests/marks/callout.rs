use super::super::{bundled_latin_fonts, clipped_children_for_plot, pt, rgb, sample_theme};
use crate::charts::marks::{
    Aabb, Segment2D, segment_interior_overlap_length, segment_intersects_aabb, segments_intersect,
};
use crate::charts::scene::{TextBoxMetrics, chart_text_aabb};
use crate::charts::{
    CalloutMark, ChartClipState, ChartError, ChartLegendLoc, ChartMark, ChartPrimitive,
    ChartViewport, EndLabelMode, HorizontalBarsInput, LineSeriesInput, MultiScenarioLinesInput,
    PathCommand, ReferenceLineMark, SeriesMarker, TimelineBarsInput, render_horizontal_bars,
    render_multi_scenario_lines, render_timeline_bars,
};
use crate::diagnostic::{DiagnosticCode, Severity};
use crate::format::ValueFormatSpec;
use crate::geometry::{Pt, Rect};
use crate::spec::StrokeStyle;
use crate::text::{FontMeasurer, TextMeasureStyle, TextShaper};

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
