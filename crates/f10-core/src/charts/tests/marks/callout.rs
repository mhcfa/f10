use super::super::{bundled_latin_fonts, clipped_children_for_plot, pt, rgb, sample_theme};
use crate::charts::marks::{
    Aabb, Segment2D, segment_interior_overlap_length, segment_intersects_aabb, segments_intersect,
};
use crate::charts::scene::{TextBoxMetrics, chart_text_aabb};
use crate::charts::{
    CalloutMark, ChartClipState, ChartError, ChartLegendLoc, ChartMark, ChartPrimitive,
    ChartViewport, EndLabelMode, HorizontalBarsInput, LineGapMode, LineSeriesInput,
    MultiScenarioLinesInput, PathCommand, ReferenceLineMark, SeriesMarker, TimelineBarsInput,
    render_horizontal_bars, render_multi_scenario_lines, render_timeline_bars,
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
        interpolation: crate::spec::LineInterpolation::Linear,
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
                emphasis: crate::spec::SeriesEmphasis::Secondary,
                marker_placement: None,
            },
            LineSeriesInput {
                name: "Bear Scenario".to_owned(),
                values: vec![Some(80.0), Some(75.0), Some(70.0), Some(60.0), Some(50.0)],
                color: Some(rgb(239, 68, 68)),
                line_style: None,
                marker: SeriesMarker::Square,
                emphasis: crate::spec::SeriesEmphasis::Secondary,
                marker_placement: None,
            },
        ],
        forecast_start: Some(3),
        axis_label: Some("Revenue ($M)".to_owned()),
        value_fmt: Some(ValueFormatSpec::parse("${:.0f}M").unwrap()),
        y_lim: Some((20.0, 220.0)),
        domain_mode: None,
        gap_mode: LineGapMode::Break,
        end_labels: EndLabelMode::None,
        category_tick_step: None,
        legend_loc: Some(ChartLegendLoc::UpperLeft), // corner legend card obstacle!
        legend_ncol: None,
        marks: vec![
            // Anchor right below/near UpperLeft legend card -> must steer around legend_card_box!
            ChartMark::Callout(CalloutMark {
                category_index: 1,
                value: 155.0,
                text: "Guidance".to_owned(),
                color: Some(accent_red),
                style: crate::spec::CalloutStyle::Card,
                leader_style: crate::spec::CalloutLeaderStyle::Straight,
                pointer: crate::spec::CalloutPointer::None,
            }),
            // Second callout near first -> must also steer clear of first callout & lines!
            ChartMark::Callout(CalloutMark {
                category_index: 2,
                value: 120.0,
                text: "Inflection".to_owned(),
                color: None,
                style: crate::spec::CalloutStyle::Card,
                leader_style: crate::spec::CalloutLeaderStyle::Straight,
                pointer: crate::spec::CalloutPointer::None,
            }),
        ],
        chrome: crate::charts::CartesianChrome::default(),
    };

    let out_ok = render_multi_scenario_lines(&msl_callouts, vp, &theme, &shaper).unwrap();
    assert!(
        out_ok.diagnostics.is_empty(),
        "unobstructed callouts must avoid legend_card_box and series with 0 collisions, got {:?}",
        out_ok.diagnostics
    );

    // Find legend card box and callout card boxes and prove strict non-overlap.
    let legend_card = crate::charts::tests::iter_unclipped_leaves(&out_ok.scene.primitives)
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

    let callout_cards: Vec<Rect> =
        crate::charts::tests::iter_unclipped_leaves(&out_ok.scene.primitives)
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
    let target_dots = crate::charts::tests::iter_unclipped_leaves(&out_ok.scene.primitives)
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
    let leaders = crate::charts::tests::iter_unclipped_leaves(&out_ok.scene.primitives)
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
        interpolation: crate::spec::LineInterpolation::Linear,
        categories: ["A", "B", "C"].into_iter().map(str::to_owned).collect(),
        series: vec![LineSeriesInput {
            name: "Barrier".to_owned(),
            values: vec![Some(112.0), Some(112.0), Some(112.0)],
            color: Some(rgb(37, 99, 235)),
            line_style: None,
            marker: SeriesMarker::None,
            emphasis: crate::spec::SeriesEmphasis::Secondary,
            marker_placement: None,
        }],
        forecast_start: None,
        axis_label: None,
        value_fmt: None,
        y_lim: Some((0.0, 200.0)),
        domain_mode: None,
        gap_mode: LineGapMode::Break,
        end_labels: EndLabelMode::None,
        category_tick_step: None,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: vec![ChartMark::Callout(CalloutMark {
            category_index: 1,
            value: 100.0,
            text: "Clear".to_owned(),
            color: Some(accent_red),
            style: crate::spec::CalloutStyle::Card,
            leader_style: crate::spec::CalloutLeaderStyle::Straight,
            pointer: crate::spec::CalloutPointer::None,
        })],
        chrome: crate::charts::CartesianChrome::default(),
    };
    let out_ray = render_multi_scenario_lines(&ray_test_input, vp, &theme, &shaper).unwrap();
    assert!(out_ray.diagnostics.is_empty());
    let ray_clipped = clipped_children_for_plot(&out_ray.scene.primitives, out_ray.scene.plot_box);
    let (leader_start, leader_end) =
        crate::charts::tests::iter_unclipped_leaves(&out_ray.scene.primitives)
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
        style: crate::spec::BarStyle::Bar,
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
        value_label_mode: crate::charts::ValueLabelMode::Outside,
        value_labels: None,
        category_tick_step: None,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: vec![
            ChartMark::Callout(CalloutMark {
                category_index: 1,
                value: 50.0,
                text: "Long Callout Annotation One".to_owned(),
                color: None,
                style: crate::spec::CalloutStyle::Card,
                leader_style: crate::spec::CalloutLeaderStyle::Straight,
                pointer: crate::spec::CalloutPointer::None,
            }),
            ChartMark::Callout(CalloutMark {
                category_index: 2,
                value: 50.0,
                text: "Long Callout Annotation Two".to_owned(),
                color: None,
                style: crate::spec::CalloutStyle::Card,
                leader_style: crate::spec::CalloutLeaderStyle::Straight,
                pointer: crate::spec::CalloutPointer::None,
            }),
        ],
        chrome: crate::charts::CartesianChrome::default(),
        highlights: Vec::new(),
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
        value_label_mode: crate::charts::ValueLabelMode::None,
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
        interpolation: crate::spec::LineInterpolation::Linear,
        categories: vec!["Q1".to_owned(), "Q2".to_owned()],
        series: vec![LineSeriesInput {
            name: "乐观".to_owned(),
            values: vec![Some(10.0), Some(20.0)],
            color: None,
            line_style: None,
            marker: SeriesMarker::Circle,
            emphasis: crate::spec::SeriesEmphasis::Secondary,
            marker_placement: None,
        }],
        forecast_start: None,
        axis_label: None,
        value_fmt: None,
        y_lim: None,
        domain_mode: None,
        gap_mode: LineGapMode::Break,
        end_labels: EndLabelMode::NameAndValue,
        category_tick_step: None,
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
                style: crate::spec::CalloutStyle::Card,
                leader_style: crate::spec::CalloutLeaderStyle::Straight,
                pointer: crate::spec::CalloutPointer::None,
            }),
        ],
        chrome: crate::charts::CartesianChrome::default(),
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
        style: crate::spec::CalloutStyle::Card,
        leader_style: crate::spec::CalloutLeaderStyle::Straight,
        pointer: crate::spec::CalloutPointer::None,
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
    // has `$426M` sitting directly above the bar top within the callout dot outer radius.
    // Stage 1 relocates `$426M` into the FY25E bar crown (clearing both anchor dot and leader),
    // achieving 0 diagnostics and zero leader/dot intersection with `$426M`.
    let spec = TimelineBarsInput {
        style: crate::spec::BarStyle::Bar,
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
        value_label_mode: crate::charts::ValueLabelMode::Outside,
        value_labels: None,
        category_tick_step: None,
        legend_loc: Some(ChartLegendLoc::Top),
        legend_ncol: None,
        marks: vec![ChartMark::Callout(CalloutMark {
            category_index: 4,
            value: 426.0,
            text: "Copilot GA (+28% YoY)".to_owned(),
            color: Some(callout_color),
            style: crate::spec::CalloutStyle::Card,
            leader_style: crate::spec::CalloutLeaderStyle::Straight,
            pointer: crate::spec::CalloutPointer::None,
        })],
        chrome: crate::charts::CartesianChrome::default(),
        highlights: Vec::new(),
    };
    let out = render_timeline_bars(&spec, vp, &theme, &shaper).unwrap();
    assert!(
        out.diagnostics.is_empty(),
        "expected 0 diagnostics, got {:?}",
        out.diagnostics
    );
    let (start, end) = crate::charts::tests::iter_unclipped_leaves(&out.scene.primitives)
        .find_map(|p| match p {
            ChartPrimitive::Line { start, end, stroke } if stroke.color == callout_color => {
                Some((*start, *end))
            }
            _ => None,
        })
        .expect("expected callout leader line");
    let val_lbl = out
        .scene
        .iter_leaves()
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
    let val_aabb = Aabb::from_rect(val_rect);
    let leader_seg = crate::charts::marks::Segment2D {
        x1: f64::from(start.x.get()),
        y1: f64::from(start.y.get()),
        x2: f64::from(end.x.get()),
        y2: f64::from(end.y.get()),
    };
    assert!(
        !crate::charts::marks::segment_intersects_aabb(leader_seg, val_aabb),
        "callout leader ({start:?} -> {end:?}) must not cross `$426M` label ({val_rect:?})"
    );
    assert!(
        !val_aabb.intersects_circle(
            f64::from(start.x.get()),
            f64::from(start.y.get()),
            crate::charts::marks::callout_dot_outer_radius_pt(false),
        ),
        "callout anchor dot must not intersect relocated `$426M` label ({val_rect:?})"
    );
    assert!(
        val_aabb.top >= f64::from(start.y.get()) + 3.5 - 1e-3,
        "expected `$426M` relocated inside FY25E crown below bar top {}, got {val_aabb:?}",
        start.y.get()
    );

    // 2. Dedicated bar-top graze assertion: with `show_values: false` and an unlabeled
    // referenceLine directly above FY25E blocking N/NE/NW, horizontal West leader grazing the
    // FY25E bar top (`y == bar_top`) incurs zero series-crossing penalty and routes cleanly West.
    let graze_spec = TimelineBarsInput {
        value_label_mode: crate::charts::ValueLabelMode::None,
        marks: vec![
            ChartMark::ReferenceLine(ReferenceLineMark {
                value: 460.0,
                label: None,
                label_placement: None,
                color: None,
                line_style: Some(StrokeStyle::Solid),
            }),
            ChartMark::Callout(CalloutMark {
                category_index: 4,
                value: 426.0,
                text: "Copilot GA (+28% YoY)".to_owned(),
                color: Some(callout_color),
                style: crate::spec::CalloutStyle::Card,
                leader_style: crate::spec::CalloutLeaderStyle::Straight,
                pointer: crate::spec::CalloutPointer::None,
            }),
        ],
        ..spec
    };
    let out_graze = render_timeline_bars(&graze_spec, vp, &theme, &shaper).unwrap();
    assert!(
        out_graze.diagnostics.is_empty(),
        "expected 0 diagnostics on bar-top graze, got {:?}",
        out_graze.diagnostics
    );
    let (g_start, g_end) = crate::charts::tests::iter_unclipped_leaves(&out_graze.scene.primitives)
        .find_map(|p| match p {
            ChartPrimitive::Line { start, end, stroke } if stroke.color == callout_color => {
                Some((*start, *end))
            }
            _ => None,
        })
        .expect("expected bar-top graze callout leader");
    assert!(
        g_end.x.get() < g_start.x.get() && (g_end.y.get() - g_start.y.get()).abs() < 0.05,
        "expected horizontal West leader grazing bar top without penalty, got ({g_start:?} -> {g_end:?})"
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
        interpolation: crate::spec::LineInterpolation::Linear,
        categories: ["Q1", "Q2", "Q3"].into_iter().map(str::to_owned).collect(),
        series: vec![
            LineSeriesInput {
                name: "Mid".to_owned(),
                values: vec![Some(50.0), Some(50.0), Some(50.0)],
                color: None,
                line_style: None,
                marker: SeriesMarker::None,
                emphasis: crate::spec::SeriesEmphasis::Secondary,
                marker_placement: None,
            },
            LineSeriesInput {
                name: "Below".to_owned(),
                values: vec![Some(44.0), Some(44.0), Some(44.0)],
                color: None,
                line_style: None,
                marker: SeriesMarker::None,
                emphasis: crate::spec::SeriesEmphasis::Secondary,
                marker_placement: None,
            },
        ],
        forecast_start: None,
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("{:.0f}").unwrap()),
        y_lim: Some((0.0, 100.0)),
        domain_mode: None,
        gap_mode: LineGapMode::Break,
        end_labels: EndLabelMode::None,
        category_tick_step: None,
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
                style: crate::spec::CalloutStyle::Card,
                leader_style: crate::spec::CalloutLeaderStyle::Straight,
                pointer: crate::spec::CalloutPointer::None,
            }),
        ],
        chrome: crate::charts::CartesianChrome::default(),
    };
    let out = render_multi_scenario_lines(&spec, vp, &theme, &shaper).unwrap();
    let (start, end) = crate::charts::tests::iter_unclipped_leaves(&out.scene.primitives)
        .find_map(|p| match p {
            ChartPrimitive::Line { start, end, stroke } if stroke.color == callout_color => {
                Some((*start, *end))
            }
            _ => None,
        })
        .expect("expected callout leader line");
    let ref_lbl = out
        .scene
        .iter_leaves()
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
        style: crate::spec::BarStyle::Bar,
        categories: ["Row A", "Row B", "Row C", "Row D"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        values: vec![30.0, 45.0, 25.0, 20.0],
        color_mode: crate::charts::BarColorMode::Uniform,
        highlight_index: Some(1),
        bar_color: None,
        positive_color: None,
        negative_color: None,
        highlight_color: None,
        bar_label: Some("Peers".to_owned()),
        positive_label: None,
        negative_label: None,
        highlight_label: Some("Focus".to_owned()),
        axis_label: Some("Score".to_owned()),
        value_fmt: Some(ValueFormatSpec::parse("{:.0f}").unwrap()),
        x_lim: Some((0.0, 100.0)),
        value_label_mode: crate::charts::ValueLabelMode::Outside,
        value_labels: None,
        legend_loc: Some(ChartLegendLoc::UpperRight),
        legend_ncol: None,
        marks: vec![
            ChartMark::Callout(CalloutMark {
                category_index: 1,
                value: 45.0,
                text: "Peak".to_owned(),
                color: Some(accent),
                style: crate::spec::CalloutStyle::Card,
                leader_style: crate::spec::CalloutLeaderStyle::Straight,
                pointer: crate::spec::CalloutPointer::None,
            }),
            ChartMark::Callout(CalloutMark {
                category_index: 2,
                value: 25.0,
                text: "Secondary".to_owned(),
                color: None,
                style: crate::spec::CalloutStyle::Card,
                leader_style: crate::spec::CalloutLeaderStyle::Straight,
                pointer: crate::spec::CalloutPointer::None,
            }),
            ChartMark::Callout(CalloutMark {
                category_index: 0,
                value: 150.0,
                text: "ClippedOut".to_owned(),
                color: None,
                style: crate::spec::CalloutStyle::Card,
                leader_style: crate::spec::CalloutLeaderStyle::Straight,
                pointer: crate::spec::CalloutPointer::None,
            }),
        ],
        chrome: crate::charts::CartesianChrome::default(),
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

    let dot = crate::charts::tests::iter_unclipped_leaves(&out.scene.primitives)
        .find_map(|p| match p {
            ChartPrimitive::Circle { center, fill, .. } if *fill == Some(accent) => Some(*center),
            _ => None,
        })
        .expect("expected Peak callout dot");
    assert!((f64::from(dot.x.get()) - expected_ax).abs() < 0.05);
    assert!((f64::from(dot.y.get()) - expected_ay).abs() < 0.05);

    let leader_start = crate::charts::tests::iter_unclipped_leaves(&out.scene.primitives)
        .find_map(|p| match p {
            ChartPrimitive::Line { start, stroke, .. } if stroke.color == accent => Some(*start),
            _ => None,
        })
        .expect("expected Peak leader line");
    assert_eq!(leader_start, dot);

    // Out-of-range callout is omitted.
    assert!(
        !out.scene
            .iter_leaves()
            .any(|p| matches!(p, ChartPrimitive::Text(t) if t.content == "ClippedOut"))
    );

    // 2. Crowded small horizontal chart forces residual overlap / viewport exit -> CHART_LABEL_COLLISION.
    let cramped_vp = ChartViewport::new(pt(210.0), pt(120.0)).unwrap();
    let hb_cramped = HorizontalBarsInput {
        style: crate::spec::BarStyle::Bar,
        categories: ["A", "B", "C"].into_iter().map(str::to_owned).collect(),
        values: vec![95.0, 95.0, 95.0],
        color_mode: crate::charts::BarColorMode::Uniform,
        highlight_index: None,
        bar_color: None,
        positive_color: None,
        negative_color: None,
        highlight_color: None,
        bar_label: None,
        positive_label: None,
        negative_label: None,
        highlight_label: None,
        axis_label: None,
        value_fmt: None,
        x_lim: Some((0.0, 100.0)),
        value_label_mode: crate::charts::ValueLabelMode::None,
        value_labels: None,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: vec![ChartMark::Callout(CalloutMark {
            category_index: 1,
            value: 50.0,
            text: "Very Long Unavoidable Callout Card Text".to_owned(),
            color: None,
            style: crate::spec::CalloutStyle::Card,
            leader_style: crate::spec::CalloutLeaderStyle::Straight,
            pointer: crate::spec::CalloutPointer::None,
        })],
        chrome: crate::charts::CartesianChrome::default(),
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
        interpolation: crate::spec::LineInterpolation::Linear,
        categories: vec!["Q1".to_owned(), "Q2".to_owned(), "Q3".to_owned()],
        series: vec![LineSeriesInput {
            name: "Base".to_owned(),
            values: vec![Some(5.0), Some(10.0), Some(12.0)],
            color: Some(rgb(30, 58, 138)),
            line_style: None,
            marker: SeriesMarker::None,
            emphasis: crate::spec::SeriesEmphasis::Secondary,
            marker_placement: None,
        }],
        forecast_start: None,
        axis_label: Some("Index".to_owned()),
        value_fmt: None,
        y_lim: Some((0.0, 100.0)),
        domain_mode: None,
        gap_mode: LineGapMode::Break,
        end_labels: EndLabelMode::None,
        category_tick_step: None,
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
                style: crate::spec::CalloutStyle::Card,
                leader_style: crate::spec::CalloutLeaderStyle::Straight,
                pointer: crate::spec::CalloutPointer::None,
            }),
        ],
        chrome: crate::charts::CartesianChrome::default(),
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
    let leaves: Vec<_> =
        crate::charts::tests::iter_unclipped_leaves(&out.scene.primitives).collect();
    let card_idx = leaves
        .iter()
        .position(
            |p| matches!(p, ChartPrimitive::Rect { stroke: Some(s), .. } if s.color == accent),
        )
        .expect("expected unclipped callout card");
    let ChartPrimitive::Rect {
        rect: card_rect, ..
    } = *leaves[card_idx]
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
            && card_idx + 1 < leaves.len()
            && matches!(leaves[card_idx - 2], ChartPrimitive::Line { end, stroke, .. } if stroke.color == accent && f64::from(end.y.get()) < plot_aabb.top)
            && matches!(leaves[card_idx - 1], ChartPrimitive::Circle { fill: Some(c), .. } if *c == accent)
            && matches!(leaves[card_idx + 1], ChartPrimitive::Text(t) if t.content == "Peak note"),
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
        interpolation: crate::spec::LineInterpolation::Linear,
        categories: vec!["Q1".to_owned(), "Q2".to_owned(), "Q3".to_owned()],
        // Keep series far at bottom so NO series obstacle sits near y=50..70.
        series: vec![LineSeriesInput {
            name: "Low".to_owned(),
            values: vec![Some(5.0), Some(5.0), Some(5.0)],
            color: Some(rgb(30, 58, 138)),
            line_style: None,
            marker: SeriesMarker::None,
            emphasis: crate::spec::SeriesEmphasis::Secondary,
            marker_placement: None,
        }],
        forecast_start: None,
        axis_label: None,
        value_fmt: None,
        y_lim: Some((0.0, 100.0)),
        domain_mode: None,
        gap_mode: LineGapMode::Break,
        end_labels: EndLabelMode::None,
        category_tick_step: None,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks,
        chrome: crate::charts::CartesianChrome::default(),
    };

    let co = ChartMark::Callout(CalloutMark {
        category_index: 1,
        value: 50.0,
        text: "Focus".to_owned(),
        color: Some(accent),
        style: crate::spec::CalloutStyle::Card,
        leader_style: crate::spec::CalloutLeaderStyle::Straight,
        pointer: crate::spec::CalloutPointer::None,
    });

    // Baseline without referenceLine: callout picks preferred Tier-0 `N` directly above anchor.
    let out_base =
        render_multi_scenario_lines(&make_input(vec![co.clone()]), vp, &theme, &shaper).unwrap();
    let (base_start, base_end) =
        crate::charts::tests::iter_unclipped_leaves(&out_base.scene.primitives)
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
    let (blk_start, blk_end) =
        crate::charts::tests::iter_unclipped_leaves(&out_blocked.scene.primitives)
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
    let card_rect = crate::charts::tests::iter_unclipped_leaves(&out_blocked.scene.primitives)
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
        interpolation: crate::spec::LineInterpolation::Linear,
        categories: vec!["Q1".to_owned(), "Q2".to_owned(), "Q3".to_owned()],
        series: vec![LineSeriesInput {
            name: "Flat".to_owned(),
            values: vec![Some(5.0), Some(5.0), Some(5.0)],
            color: Some(rgb(30, 58, 138)),
            line_style: None,
            marker: SeriesMarker::None,
            emphasis: crate::spec::SeriesEmphasis::Secondary,
            marker_placement: None,
        }],
        forecast_start: None,
        axis_label: None,
        value_fmt: None,
        y_lim: Some((0.0, 100.0)),
        domain_mode: None,
        gap_mode: LineGapMode::Break,
        end_labels: EndLabelMode::None,
        category_tick_step: None,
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
                style: crate::spec::CalloutStyle::Card,
                leader_style: crate::spec::CalloutLeaderStyle::Straight,
                pointer: crate::spec::CalloutPointer::None,
            }),
        ],
        chrome: crate::charts::CartesianChrome::default(),
    };
    let out = render_multi_scenario_lines(
        &input,
        ChartViewport::new(pt(460.0), pt(260.0)).unwrap(),
        &theme,
        &shaper,
    )
    .unwrap();
    let (start, end) = crate::charts::tests::iter_unclipped_leaves(&out.scene.primitives)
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

fn measure_text_aabb(
    text: &crate::charts::ChartText,
    theme: &crate::charts::ChartTheme,
    shaper: &TextShaper<'_>,
) -> Aabb {
    let families: Vec<&str> = theme.font_families.iter().map(String::as_str).collect();
    let measured = shaper.measure_text(
        &text.content,
        &TextMeasureStyle {
            families: &families,
            size: text.size,
            weight: text.weight,
            italic: text.italic,
            letter_spacing: Pt::ZERO,
            tnum: text.tnum,
        },
    );
    let rect = chart_text_aabb(
        text.position,
        text.anchor,
        text.baseline,
        TextBoxMetrics::from_measured(&measured),
    )
    .unwrap();
    Aabb::from_rect(rect)
}

fn find_callout_leader(
    primitives: &[ChartPrimitive],
    accent: crate::spec::Rgba,
) -> (crate::geometry::Point, crate::geometry::Point) {
    crate::charts::tests::iter_unclipped_leaves(primitives)
        .find_map(|p| match p {
            ChartPrimitive::Line { start, end, stroke }
                if stroke.color == accent && (stroke.width.get() - 0.75).abs() < 1e-3 =>
            {
                Some((*start, *end))
            }
            _ => None,
        })
        .expect("expected callout leader line")
}

fn find_callout_dot(
    primitives: &[ChartPrimitive],
    accent: crate::spec::Rgba,
) -> Option<crate::geometry::Point> {
    crate::charts::tests::iter_unclipped_leaves(primitives).find_map(|p| match p {
        ChartPrimitive::Circle {
            center,
            fill: Some(c),
            ..
        } if *c == accent => Some(*center),
        _ => None,
    })
}

fn find_callout_card(primitives: &[ChartPrimitive], accent: crate::spec::Rgba) -> Aabb {
    let rect = crate::charts::tests::iter_unclipped_leaves(primitives)
        .find_map(|p| match p {
            ChartPrimitive::Rect {
                rect,
                stroke: Some(s),
                ..
            } if s.color == accent => Some(*rect),
            _ => None,
        })
        .expect("expected callout card");
    Aabb::from_rect(rect)
}

fn find_text_prim<'a>(
    primitives: &'a [ChartPrimitive],
    content: &str,
) -> &'a crate::charts::ChartText {
    let start_idx = primitives
        .iter()
        .position(|p| matches!(p, ChartPrimitive::ClipRect { .. }))
        .map_or(0, |idx| idx + 1);
    ChartPrimitive::iter_leaves(&primitives[start_idx..])
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == content => Some(t),
            _ => None,
        })
        .unwrap_or_else(|| panic!("expected unclipped text primitive `{content}`"))
}

fn assert_leader_and_dot_clear_labels(
    primitives: &[ChartPrimitive],
    accent: crate::spec::Rgba,
    label_contents: &[&str],
    is_compact: bool,
    theme: &crate::charts::ChartTheme,
    shaper: &TextShaper<'_>,
) {
    let (start, end) = find_callout_leader(primitives, accent);
    let leader_seg = Segment2D {
        x1: f64::from(start.x.get()),
        y1: f64::from(start.y.get()),
        x2: f64::from(end.x.get()),
        y2: f64::from(end.y.get()),
    };
    let dot = find_callout_dot(primitives, accent);
    let dot_r = crate::charts::marks::callout_dot_outer_radius_pt(is_compact);

    for &content in label_contents {
        let lbl = find_text_prim(primitives, content);
        let aabb = measure_text_aabb(lbl, theme, shaper);
        assert!(
            !segment_intersects_aabb(leader_seg, aabb),
            "callout leader ({start:?} -> {end:?}) intersected label `{content}` ({aabb:?})"
        );
        if let Some(center) = dot {
            assert!(
                !aabb.intersects_circle(
                    f64::from(center.x.get()),
                    f64::from(center.y.get()),
                    dot_r
                ),
                "callout anchor dot ({center:?}, r={dot_r}) intersected label `{content}` ({aabb:?})"
            );
        }
    }
}

#[test]
fn scenario_1_flanked_vertical_bar_callout_crown_relocation_regular_and_compact() {
    use crate::charts::ChartTextBaseline;

    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let accent = rgb(217, 119, 6);

    let spec = TimelineBarsInput {
        style: crate::spec::BarStyle::Bar,
        categories: ["2026", "2027", "2028", "2029", "2030"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        values: vec![7950.0, 5274.0, 6100.0, 4800.0, 6200.0],
        forecast_start: None,
        actual_color: None,
        forecast_color: None,
        actual_label: None,
        forecast_label: None,
        axis_label: Some("Debt Maturity ($M)".to_owned()),
        value_fmt: Some(ValueFormatSpec::parse("${:,.0f}M").unwrap()),
        y_lim: None,
        value_label_mode: crate::charts::ValueLabelMode::Outside,
        value_labels: None,
        category_tick_step: None,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: vec![ChartMark::Callout(CalloutMark {
            category_index: 1,
            value: 5274.0,
            text: "$14.9B due 2026-2028".to_owned(),
            color: Some(accent),
            style: crate::spec::CalloutStyle::Card,
            leader_style: crate::spec::CalloutLeaderStyle::Straight,
            pointer: crate::spec::CalloutPointer::None,
        })],
        chrome: crate::charts::CartesianChrome::default(),
        highlights: Vec::new(),
    };
    let all_labels = ["$7,950M", "$5,274M", "$6,100M", "$4,800M", "$6,200M"];

    // Regular (`420x220pt`) and compact (`NarrowAndShort`, `290x160pt`) where `"$5,274M"` fits inside the 2027 bar crown.
    for (w, h, expect_compact, expected_gap) in
        [(420.0, 220.0, false, 3.5), (290.0, 160.0, true, 2.5)]
    {
        let vp = ChartViewport::new(pt(w), pt(h)).unwrap();
        let resolved_vp = theme.resolve_viewport(vp).unwrap();
        assert_eq!(resolved_vp.is_compact, expect_compact);

        let out = render_timeline_bars(&spec, vp, &theme, &shaper).unwrap();
        assert!(
            out.diagnostics.is_empty(),
            "viewport {w}x{h} must resolve with 0 diagnostics, got {:?}",
            out.diagnostics
        );

        let clipped = clipped_children_for_plot(&out.scene.primitives, out.scene.plot_box);
        let bars: Vec<Aabb> = clipped
            .iter()
            .filter_map(|p| match p {
                ChartPrimitive::Rect { rect, .. } => Some(Aabb::from_rect(*rect)),
                _ => None,
            })
            .collect();
        assert_eq!(bars.len(), 5);
        let bar_2027 = bars[1];
        let bar_cx = 0.5 * (bar_2027.left + bar_2027.right);

        let dot = find_callout_dot(&out.scene.primitives, accent)
            .expect("expected Stage 1 callout anchor dot on bar top");
        assert!((f64::from(dot.x.get()) - bar_cx).abs() < 0.05);
        assert!((f64::from(dot.y.get()) - bar_2027.top).abs() < 0.05);

        let val_lbl = find_text_prim(&out.scene.primitives, "$5,274M");
        let val_aabb = measure_text_aabb(val_lbl, &theme, &shaper);
        assert_eq!(val_lbl.baseline, ChartTextBaseline::Hanging);
        assert_eq!(
            val_lbl.color, theme.marker_halo_color,
            "expected WCAG light contrasting color on dark actual bar"
        );
        assert!(
            val_aabb.top >= bar_2027.top + expected_gap - 1e-3
                && val_aabb.bottom <= bar_2027.bottom,
            "expected `$5,274M` inside 2027 crown (top >= {}, bottom <= {}), got {val_aabb:?}",
            bar_2027.top + expected_gap,
            bar_2027.bottom
        );
        assert_leader_and_dot_clear_labels(
            &out.scene.primitives,
            accent,
            &all_labels,
            expect_compact,
            &theme,
            &shaper,
        );
    }

    // Narrower compact (`260x150pt`): resolves cleanly via Stage 1 or Stage 2 with 0 diagnostics.
    let narrow_vp = ChartViewport::new(pt(260.0), pt(150.0)).unwrap();
    let out_narrow = render_timeline_bars(&spec, narrow_vp, &theme, &shaper).unwrap();
    assert!(
        out_narrow.diagnostics.is_empty(),
        "narrow compact viewport 260x150 must resolve cleanly, got {:?}",
        out_narrow.diagnostics
    );
    assert_leader_and_dot_clear_labels(
        &out_narrow.scene.primitives,
        accent,
        &all_labels,
        true,
        &theme,
        &shaper,
    );
}

#[test]
fn scenario_2_short_and_zero_vertical_bars_fall_back_to_dotless_lifted_stem() {
    use crate::charts::ChartTextBaseline;

    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(420.0), pt(220.0)).unwrap();
    let accent = rgb(217, 119, 6);

    for (val, val_text) in [(18.0, "$18M"), (0.0, "$0M")] {
        let spec = TimelineBarsInput {
            style: crate::spec::BarStyle::Bar,
            categories: ["2026", "2027", "2028", "2029"]
                .into_iter()
                .map(str::to_owned)
                .collect(),
            values: vec![900.0, val, 850.0, 700.0],
            forecast_start: None,
            actual_color: None,
            forecast_color: None,
            actual_label: None,
            forecast_label: None,
            axis_label: None,
            value_fmt: Some(ValueFormatSpec::parse("${:,.0f}M").unwrap()),
            y_lim: Some((0.0, 1000.0)),
            value_label_mode: crate::charts::ValueLabelMode::Outside,
            value_labels: None,
            category_tick_step: None,
            legend_loc: Some(ChartLegendLoc::None),
            legend_ncol: None,
            marks: vec![ChartMark::Callout(CalloutMark {
                category_index: 1,
                value: val,
                text: "Refinanced trough".to_owned(),
                color: Some(accent),
                style: crate::spec::CalloutStyle::Card,
                leader_style: crate::spec::CalloutLeaderStyle::Straight,
                pointer: crate::spec::CalloutPointer::None,
            })],
            chrome: crate::charts::CartesianChrome::default(),
            highlights: Vec::new(),
        };
        let out = render_timeline_bars(&spec, vp, &theme, &shaper).unwrap();
        assert!(
            out.diagnostics.is_empty(),
            "short/zero bar (val={val}) must resolve cleanly via Stage 2, got {:?}",
            out.diagnostics
        );
        assert!(
            find_callout_dot(&out.scene.primitives, accent).is_none(),
            "Stage 2 lifted stem for val={val} must omit anchor dot Circle"
        );

        let val_lbl = find_text_prim(&out.scene.primitives, val_text);
        assert_eq!(val_lbl.baseline, ChartTextBaseline::Alphabetic);
        let val_aabb = measure_text_aabb(val_lbl, &theme, &shaper);
        let (start, end) = find_callout_leader(&out.scene.primitives, accent);
        let expected_y = val_aabb.top - crate::charts::marks::mark_label_gap_pt(false);
        assert!(
            (f64::from(start.y.get()) - expected_y).abs() < 0.05,
            "expected Stage 2 leader origin at y={expected_y}pt above `{val_text}` top={}, got {:?}",
            val_aabb.top,
            start
        );
        assert!(
            !segment_intersects_aabb(
                Segment2D {
                    x1: f64::from(start.x.get()),
                    y1: f64::from(start.y.get()),
                    x2: f64::from(end.x.get()),
                    y2: f64::from(end.y.get()),
                },
                val_aabb,
            ),
            "Stage 2 lifted leader must not intersect outside value label `{val_text}`"
        );
    }
}

#[test]
fn scenario_3_vertical_presets_stacked_grouped_bridge_and_negative_bars() {
    use crate::charts::{
        BarSeriesInput, BridgeStepKind, ChartTextBaseline, GroupedBarsInput,
        StackedTimelineBarsInput, VarianceBridgeInput, VarianceBridgeStepInput,
        render_grouped_bars, render_stacked_timeline_bars, render_variance_bridge,
    };

    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(440.0), pt(240.0)).unwrap();
    let accent = rgb(220, 38, 38);

    // 1. `stackedTimelineBars`: positive flanked stack with a light outermost segment so WCAG
    // contrast selects dark `theme.label_color` on the outermost segment rather than light text.
    let light_top = rgb(226, 232, 240);
    let stacked_pos = StackedTimelineBarsInput {
        end_labels: crate::spec::EndLabelMode::None,
        categories: ["FY23", "FY24", "FY25", "FY26"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        series: vec![
            BarSeriesInput {
                name: "Core".to_owned(),
                values: vec![300.0, 200.0, 320.0, 290.0],
                color: Some(rgb(30, 58, 138)),
                value_labels: None,
            },
            BarSeriesInput {
                name: "Cloud".to_owned(),
                values: vec![220.0, 180.0, 240.0, 210.0],
                color: Some(light_top),
                value_labels: None,
            },
        ],
        forecast_start: None,
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("${:.0f}M").unwrap()),
        y_lim: None,
        show_totals: true,
        segment_labels: crate::spec::SegmentLabelMode::None,
        category_tick_step: None,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: vec![ChartMark::Callout(CalloutMark {
            category_index: 1,
            value: 380.0,
            text: "Mix shift".to_owned(),
            color: Some(accent),
            style: crate::spec::CalloutStyle::Card,
            leader_style: crate::spec::CalloutLeaderStyle::Straight,
            pointer: crate::spec::CalloutPointer::None,
        })],
        chrome: crate::charts::CartesianChrome::default(),
        total_labels: None,
    };
    let out_stack_pos = render_stacked_timeline_bars(&stacked_pos, vp, &theme, &shaper).unwrap();
    assert!(
        out_stack_pos.diagnostics.is_empty(),
        "stackedTimelineBars positive callout must be clean, got {:?}",
        out_stack_pos.diagnostics
    );
    let total_lbl = find_text_prim(&out_stack_pos.scene.primitives, "$380M");
    assert_eq!(total_lbl.baseline, ChartTextBaseline::Hanging);
    assert_eq!(
        total_lbl.color, theme.label_color,
        "expected dark WCAG label color on light outermost stacked segment"
    );
    assert_leader_and_dot_clear_labels(
        &out_stack_pos.scene.primitives,
        accent,
        &["$520M", "$380M", "$560M", "$500M"],
        false,
        &theme,
        &shaper,
    );

    // 1b. `stackedTimelineBars`: flanked all-negative stack relocates net total into bottom crown
    // of the outermost negative segment.
    let stacked_neg = StackedTimelineBarsInput {
        series: vec![
            BarSeriesInput {
                name: "Core".to_owned(),
                values: vec![-300.0, -200.0, -320.0, -290.0],
                color: Some(rgb(30, 58, 138)),
                value_labels: None,
            },
            BarSeriesInput {
                name: "Drag".to_owned(),
                values: vec![-220.0, -180.0, -240.0, -210.0],
                color: Some(rgb(153, 27, 27)),
                value_labels: None,
            },
        ],
        marks: vec![ChartMark::Callout(CalloutMark {
            category_index: 1,
            value: -380.0,
            text: "Outflow".to_owned(),
            color: Some(accent),
            style: crate::spec::CalloutStyle::Card,
            leader_style: crate::spec::CalloutLeaderStyle::Straight,
            pointer: crate::spec::CalloutPointer::None,
        })],
        ..stacked_pos
    };
    let out_stack_neg = render_stacked_timeline_bars(&stacked_neg, vp, &theme, &shaper).unwrap();
    assert!(
        out_stack_neg.diagnostics.is_empty(),
        "stackedTimelineBars negative callout must be clean, got {:?}",
        out_stack_neg.diagnostics
    );
    let neg_total_lbl = find_text_prim(&out_stack_neg.scene.primitives, "-$380M");
    assert_eq!(neg_total_lbl.baseline, ChartTextBaseline::Alphabetic);
    assert_eq!(neg_total_lbl.color, theme.marker_halo_color);
    assert_leader_and_dot_clear_labels(
        &out_stack_neg.scene.primitives,
        accent,
        &["-$520M", "-$380M", "-$560M", "-$500M"],
        false,
        &theme,
        &shaper,
    );

    // 2. Negative `timelineBars`: tall negative bar relocates into bottom crown, short negative
    // bar lifts downward without an anchor dot.
    let neg_tall = TimelineBarsInput {
        style: crate::spec::BarStyle::Bar,
        categories: ["Q1", "Q2", "Q3", "Q4"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        values: vec![-900.0, -520.0, -820.0, -760.0],
        forecast_start: None,
        actual_color: None,
        forecast_color: None,
        actual_label: None,
        forecast_label: None,
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("{:.0f}").unwrap()),
        y_lim: Some((-1000.0, 0.0)),
        value_label_mode: crate::charts::ValueLabelMode::Outside,
        value_labels: None,
        category_tick_step: None,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: vec![ChartMark::Callout(CalloutMark {
            category_index: 1,
            value: -520.0,
            text: "Charge".to_owned(),
            color: Some(accent),
            style: crate::spec::CalloutStyle::Card,
            leader_style: crate::spec::CalloutLeaderStyle::Straight,
            pointer: crate::spec::CalloutPointer::None,
        })],
        chrome: crate::charts::CartesianChrome::default(),
        highlights: Vec::new(),
    };
    let out_neg_tall = render_timeline_bars(&neg_tall, vp, &theme, &shaper).unwrap();
    assert!(
        out_neg_tall.diagnostics.is_empty(),
        "{:?}",
        out_neg_tall.diagnostics
    );
    let neg_lbl = find_text_prim(&out_neg_tall.scene.primitives, "-520");
    assert_eq!(neg_lbl.baseline, ChartTextBaseline::Alphabetic);
    assert_eq!(neg_lbl.color, theme.marker_halo_color);
    assert_leader_and_dot_clear_labels(
        &out_neg_tall.scene.primitives,
        accent,
        &["-900", "-520", "-820", "-760"],
        false,
        &theme,
        &shaper,
    );

    let neg_short = TimelineBarsInput {
        values: vec![-900.0, -15.0, -820.0, -760.0],
        marks: vec![ChartMark::Callout(CalloutMark {
            category_index: 1,
            value: -15.0,
            text: "Minor drag".to_owned(),
            color: Some(accent),
            style: crate::spec::CalloutStyle::Card,
            leader_style: crate::spec::CalloutLeaderStyle::Straight,
            pointer: crate::spec::CalloutPointer::None,
        })],
        ..neg_tall
    };
    let out_neg_short = render_timeline_bars(&neg_short, vp, &theme, &shaper).unwrap();
    assert!(
        out_neg_short.diagnostics.is_empty(),
        "{:?}",
        out_neg_short.diagnostics
    );
    assert!(
        find_callout_dot(&out_neg_short.scene.primitives, accent).is_none(),
        "short negative bar must fall back to dotless downward lifted stem"
    );
    let short_neg_aabb = measure_text_aabb(
        find_text_prim(&out_neg_short.scene.primitives, "-15"),
        &theme,
        &shaper,
    );
    let (ns_start, _) = find_callout_leader(&out_neg_short.scene.primitives, accent);
    let expected_down_y = short_neg_aabb.bottom + crate::charts::marks::mark_label_gap_pt(false);
    assert!(
        (f64::from(ns_start.y.get()) - expected_down_y).abs() < 0.05,
        "expected downward lifted origin below `-15` bottom={} at y={expected_down_y}, got {ns_start:?}",
        short_neg_aabb.bottom
    );

    // 3. `groupedBars` with flanked clustered bars and bar-endpoint callout.
    let grouped = GroupedBarsInput {
        categories: ["Q1", "Q2", "Q3"].into_iter().map(str::to_owned).collect(),
        series: vec![
            BarSeriesInput {
                name: "A".to_owned(),
                values: vec![80.0, 55.0, 85.0],
                color: None,
                value_labels: None,
            },
            BarSeriesInput {
                name: "B".to_owned(),
                values: vec![90.0, 60.0, 95.0],
                color: None,
                value_labels: None,
            },
            BarSeriesInput {
                name: "C".to_owned(),
                values: vec![75.0, 58.0, 80.0],
                color: None,
                value_labels: None,
            },
        ],
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("{:.0f}").unwrap()),
        y_lim: None,
        value_label_mode: crate::charts::ValueLabelMode::Outside,
        category_tick_step: None,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: vec![ChartMark::Callout(CalloutMark {
            category_index: 1,
            value: 60.0,
            text: "Mid trough".to_owned(),
            color: Some(accent),
            style: crate::spec::CalloutStyle::Card,
            leader_style: crate::spec::CalloutLeaderStyle::Straight,
            pointer: crate::spec::CalloutPointer::None,
        })],
        chrome: crate::charts::CartesianChrome::default(),
    };
    let out_grouped = render_grouped_bars(&grouped, vp, &theme, &shaper).unwrap();
    assert!(
        out_grouped.diagnostics.is_empty(),
        "groupedBars callout must resolve cleanly, got {:?}",
        out_grouped.diagnostics
    );
    assert_leader_and_dot_clear_labels(
        &out_grouped.scene.primitives,
        accent,
        &["80", "90", "75", "55", "60", "58", "85", "95", "80"],
        false,
        &theme,
        &shaper,
    );

    // 4. `varianceBridge` with flanked positive delta step.
    let bridge = VarianceBridgeInput {
        steps: vec![
            VarianceBridgeStepInput {
                label: "FY24".to_owned(),
                kind: BridgeStepKind::Total,
                value: 100.0,
                color: None,
                value_label: None,
            },
            VarianceBridgeStepInput {
                label: "Volume".to_owned(),
                kind: BridgeStepKind::Delta,
                value: 35.0,
                color: None,
                value_label: None,
            },
            VarianceBridgeStepInput {
                label: "Mix".to_owned(),
                kind: BridgeStepKind::Delta,
                value: -20.0,
                color: None,
                value_label: None,
            },
            VarianceBridgeStepInput {
                label: "FY25".to_owned(),
                kind: BridgeStepKind::Total,
                value: 115.0,
                color: None,
                value_label: None,
            },
        ],
        total_color: None,
        positive_color: None,
        negative_color: None,
        total_label: None,
        positive_label: None,
        negative_label: None,
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("{:.0f}").unwrap()),
        y_lim: None,
        value_label_mode: crate::charts::ValueLabelMode::Outside,
        category_tick_step: None,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: vec![ChartMark::Callout(CalloutMark {
            category_index: 1,
            value: 135.0,
            text: "Pricing lift".to_owned(),
            color: Some(accent),
            style: crate::spec::CalloutStyle::Card,
            leader_style: crate::spec::CalloutLeaderStyle::Straight,
            pointer: crate::spec::CalloutPointer::None,
        })],
        chrome: crate::charts::CartesianChrome::default(),
    };
    let out_bridge = render_variance_bridge(&bridge, vp, &theme, &shaper).unwrap();
    assert!(
        out_bridge.diagnostics.is_empty(),
        "varianceBridge callout must resolve cleanly, got {:?}",
        out_bridge.diagnostics
    );
    assert_leader_and_dot_clear_labels(
        &out_bridge.scene.primitives,
        accent,
        &["100", "+35", "-20", "115"],
        false,
        &theme,
        &shaper,
    );
}

#[test]
fn scenario_4_horizontal_bar_symmetry_and_football_field_edge_cases() {
    use crate::charts::{
        BarSeriesInput, ChartTextAnchor, FootballFieldInput, FootballFieldMode,
        FootballFieldRangeInput, GroupedHorizontalBarsInput, render_football_field,
        render_grouped_horizontal_bars,
    };

    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(460.0), pt(240.0)).unwrap();
    let accent = rgb(217, 119, 6);

    // (a) Non-colliding horizontal bar callout (top bar with open N/NE space): Stage 0 commits
    // cleanly with `leader_series_crossings == 0` leaving the outside value label untouched.
    let hb_clear = HorizontalBarsInput {
        style: crate::spec::BarStyle::Bar,
        categories: ["Alpha", "Beta", "Gamma"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        values: vec![45.0, 20.0, 25.0],
        color_mode: crate::charts::BarColorMode::Uniform,
        highlight_index: None,
        bar_color: None,
        positive_color: None,
        negative_color: None,
        highlight_color: None,
        bar_label: None,
        positive_label: None,
        negative_label: None,
        highlight_label: None,
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("{:.0f}").unwrap()),
        x_lim: Some((0.0, 100.0)),
        value_label_mode: crate::charts::ValueLabelMode::Outside,
        value_labels: None,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: vec![ChartMark::Callout(CalloutMark {
            category_index: 0,
            value: 45.0,
            text: "Leader".to_owned(),
            color: Some(accent),
            style: crate::spec::CalloutStyle::Card,
            leader_style: crate::spec::CalloutLeaderStyle::Straight,
            pointer: crate::spec::CalloutPointer::None,
        })],
        chrome: crate::charts::CartesianChrome::default(),
    };
    let out_clear = render_horizontal_bars(&hb_clear, vp, &theme, &shaper).unwrap();
    assert!(
        out_clear.diagnostics.is_empty(),
        "{:?}",
        out_clear.diagnostics
    );
    let alpha_lbl = find_text_prim(&out_clear.scene.primitives, "45");
    assert_eq!(
        alpha_lbl.anchor,
        ChartTextAnchor::Start,
        "unobstructed Stage 0 horizontal bar callout must leave outside value label untouched"
    );
    assert_eq!(alpha_lbl.color, theme.label_color);

    // (b) Vertically flanked horizontal bar callout (positive bar flanked tightly by longer bars
    // above & below so N/NE/NW/S/SE/SW cross neighboring bars and only E is series-clear): Stage 1
    // relocates `"42"` inside the bar right end (`ChartTextAnchor::End`) with contrasting color
    // and routes E cleanly.
    let hb_flanked = HorizontalBarsInput {
        categories: ["R1", "R2", "R3", "R4", "R5", "R6", "R7"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        values: vec![92.0, 90.0, 88.0, 42.0, 86.0, 89.0, 91.0],
        marks: vec![ChartMark::Callout(CalloutMark {
            category_index: 3,
            value: 42.0,
            text: "Trough".to_owned(),
            color: Some(accent),
            style: crate::spec::CalloutStyle::Card,
            leader_style: crate::spec::CalloutLeaderStyle::Straight,
            pointer: crate::spec::CalloutPointer::None,
        })],
        ..hb_clear.clone()
    };
    let out_flanked = render_horizontal_bars(&hb_flanked, vp, &theme, &shaper).unwrap();
    assert!(
        out_flanked.diagnostics.is_empty(),
        "flanked horizontal bar callout must resolve cleanly, got {:?}",
        out_flanked.diagnostics
    );
    let mid_lbl = find_text_prim(&out_flanked.scene.primitives, "42");
    assert_eq!(
        mid_lbl.anchor,
        ChartTextAnchor::End,
        "expected flanked positive horizontal bar label relocated inside with End anchor"
    );
    assert_eq!(mid_lbl.color, theme.marker_halo_color);
    let (fl_start, fl_end) = find_callout_leader(&out_flanked.scene.primitives, accent);
    assert!(
        fl_end.x.get() > fl_start.x.get(),
        "expected flanked positive horizontal callout routing East, got ({fl_start:?} -> {fl_end:?})"
    );
    assert_leader_and_dot_clear_labels(
        &out_flanked.scene.primitives,
        accent,
        &["92", "90", "88", "42", "86", "89", "91"],
        false,
        &theme,
        &shaper,
    );

    // Negative vertically flanked horizontal bar routes West with inside Start anchor.
    let hb_neg = HorizontalBarsInput {
        categories: ["R1", "R2", "R3", "R4", "R5", "R6", "R7"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        values: vec![-92.0, -90.0, -88.0, -42.0, -86.0, -89.0, -91.0],
        x_lim: Some((-100.0, 0.0)),
        marks: vec![ChartMark::Callout(CalloutMark {
            category_index: 3,
            value: -42.0,
            text: "Drag".to_owned(),
            color: Some(accent),
            style: crate::spec::CalloutStyle::Card,
            leader_style: crate::spec::CalloutLeaderStyle::Straight,
            pointer: crate::spec::CalloutPointer::None,
        })],
        ..hb_clear
    };
    let out_neg = render_horizontal_bars(&hb_neg, vp, &theme, &shaper).unwrap();
    assert!(out_neg.diagnostics.is_empty(), "{:?}", out_neg.diagnostics);
    let neg_mid_lbl = find_text_prim(&out_neg.scene.primitives, "-42");
    assert_eq!(neg_mid_lbl.anchor, ChartTextAnchor::Start);
    assert_eq!(neg_mid_lbl.color, theme.marker_halo_color);
    assert_leader_and_dot_clear_labels(
        &out_neg.scene.primitives,
        accent,
        &["-92", "-90", "-88", "-42", "-86", "-89", "-91"],
        false,
        &theme,
        &shaper,
    );

    // (c) `groupedHorizontalBars` 3-series flanked callout: middle series (`FY25`) aligns with
    // `category_scale.center(1)` and is vertically flanked by longer `FY24`/`FY26` peer bars so
    // only `E` is series-clear -> Stage 1 relocates `"44"` inside its bar (`ChartTextAnchor::End`,
    // contrasting color) with zero diagnostics and zero leader/dot-vs-label intersections.
    let ghb = GroupedHorizontalBarsInput {
        categories: ["North", "Central", "South"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        series: vec![
            BarSeriesInput {
                name: "FY24".to_owned(),
                values: vec![85.0, 88.0, 82.0],
                color: Some(rgb(100, 116, 139)),
                value_labels: None,
            },
            BarSeriesInput {
                name: "FY25".to_owned(),
                values: vec![90.0, 44.0, 88.0],
                color: Some(rgb(30, 58, 138)),
                value_labels: None,
            },
            BarSeriesInput {
                name: "FY26".to_owned(),
                values: vec![86.0, 89.0, 84.0],
                color: Some(rgb(71, 85, 105)),
                value_labels: None,
            },
        ],
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("{:.0f}").unwrap()),
        x_lim: Some((0.0, 100.0)),
        value_label_mode: crate::charts::ValueLabelMode::Outside,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: vec![ChartMark::Callout(CalloutMark {
            category_index: 1,
            value: 44.0,
            text: "Gap".to_owned(),
            color: Some(accent),
            style: crate::spec::CalloutStyle::Card,
            leader_style: crate::spec::CalloutLeaderStyle::Straight,
            pointer: crate::spec::CalloutPointer::None,
        })],
        chrome: crate::charts::CartesianChrome::default(),
    };
    let out_ghb = render_grouped_horizontal_bars(&ghb, vp, &theme, &shaper).unwrap();
    assert!(out_ghb.diagnostics.is_empty(), "{:?}", out_ghb.diagnostics);
    let ghb_44 = find_text_prim(&out_ghb.scene.primitives, "44");
    assert_eq!(
        ghb_44.anchor,
        ChartTextAnchor::End,
        "expected flanked 3-series groupedHorizontalBars label `44` relocated inside with End anchor"
    );
    assert_eq!(ghb_44.color, theme.marker_halo_color);
    assert!(find_callout_dot(&out_ghb.scene.primitives, accent).is_some());
    assert_leader_and_dot_clear_labels(
        &out_ghb.scene.primitives,
        accent,
        &["85", "90", "86", "88", "44", "89", "82", "88", "84"],
        false,
        &theme,
        &shaper,
    );

    // (d) `footballField`:
    // - Flanked wide range with midpoint diamond -> high label moves inside clearing diamond by
    //   `bar_label_gap_pt` (`ChartTextAnchor::End`, contrasting color).
    // - Flanked narrow range (`width <= 4.5pt`, low=49, high=50 on [0, 100]) -> Stage 2 lifts
    //   rightward without cross-matching `49`.
    // - Flanked point range (`low == high == 45`) -> Stage 2 lifts rightward past `"45"`.
    let make_flanked_ff =
        |mid_range: FootballFieldRangeInput, callout_val: f64, callout_text: &str| {
            FootballFieldInput {
                style: crate::spec::FootballFieldStyle::Bar,
                mode: FootballFieldMode::Uniform {
                    ranges: vec![
                        FootballFieldRangeInput {
                            label: "Peer 1".to_owned(),
                            low: 10.0,
                            high: 92.0,
                            midpoint: None,
                            color: None,
                        },
                        FootballFieldRangeInput {
                            label: "Peer 2".to_owned(),
                            low: 10.0,
                            high: 90.0,
                            midpoint: None,
                            color: None,
                        },
                        FootballFieldRangeInput {
                            label: "Peer 3".to_owned(),
                            low: 10.0,
                            high: 91.0,
                            midpoint: None,
                            color: None,
                        },
                        mid_range,
                        FootballFieldRangeInput {
                            label: "Peer 4".to_owned(),
                            low: 10.0,
                            high: 90.0,
                            midpoint: None,
                            color: None,
                        },
                        FootballFieldRangeInput {
                            label: "Peer 5".to_owned(),
                            low: 10.0,
                            high: 91.0,
                            midpoint: None,
                            color: None,
                        },
                        FootballFieldRangeInput {
                            label: "Peer 6".to_owned(),
                            low: 10.0,
                            high: 92.0,
                            midpoint: None,
                            color: None,
                        },
                    ],
                    bar_color: None,
                    range_label: None,
                },
                midpoint_color: None,
                midpoint_label: None,
                axis_label: None,
                value_fmt: Some(ValueFormatSpec::parse("{:.0f}").unwrap()),
                x_lim: Some((0.0, 100.0)),
                domain_mode: None,
                show_values: true,
                legend_loc: Some(ChartLegendLoc::None),
                legend_ncol: None,
                marks: vec![ChartMark::Callout(CalloutMark {
                    category_index: 3,
                    value: callout_val,
                    text: callout_text.to_owned(),
                    color: Some(accent),
                    style: crate::spec::CalloutStyle::Card,
                    leader_style: crate::spec::CalloutLeaderStyle::Straight,
                    pointer: crate::spec::CalloutPointer::None,
                })],
                chrome: crate::charts::CartesianChrome::default(),
            }
        };

    let ff = make_flanked_ff(
        FootballFieldRangeInput {
            label: "DCF".to_owned(),
            low: 15.0,
            high: 55.0,
            midpoint: Some(30.0),
            color: None,
        },
        55.0,
        "Base high",
    );
    let out_ff = render_football_field(&ff, vp, &theme, &shaper).unwrap();
    assert!(out_ff.diagnostics.is_empty(), "{:?}", out_ff.diagnostics);
    let high_55 = find_text_prim(&out_ff.scene.primitives, "55");
    assert_eq!(high_55.anchor, ChartTextAnchor::End);
    assert_eq!(high_55.color, theme.marker_halo_color);
    assert_leader_and_dot_clear_labels(
        &out_ff.scene.primitives,
        accent,
        &["15", "55"],
        false,
        &theme,
        &shaper,
    );

    // Midpoint diamond positioned close to `high` blocks Stage 1 crown relocation (enforcing
    // `bar_label_gap_pt` separation from the diamond) and falls back cleanly to Stage 2.
    let ff_mid_blocked = make_flanked_ff(
        FootballFieldRangeInput {
            label: "DCF".to_owned(),
            low: 15.0,
            high: 55.0,
            midpoint: Some(52.0),
            color: None,
        },
        55.0,
        "Near mid",
    );
    let out_ff_mid_blocked = render_football_field(&ff_mid_blocked, vp, &theme, &shaper).unwrap();
    assert!(
        out_ff_mid_blocked.diagnostics.is_empty(),
        "diamond-blocked footballField crown must fall back cleanly to Stage 2, got {:?}",
        out_ff_mid_blocked.diagnostics
    );
    assert!(find_callout_dot(&out_ff_mid_blocked.scene.primitives, accent).is_none());
    assert_eq!(
        find_text_prim(&out_ff_mid_blocked.scene.primitives, "55").anchor,
        ChartTextAnchor::Start
    );

    // Dual-inside `inner_obstacle_x` integration (`midpoint: None`): a vertical `referenceLine` at
    // `value = 12.0` crosses `"15"` outside `low`, pushing `"15"` inside (`EndpointPlacement::In`,
    // `None` in `bar_label_hosts`, passing `"15"`'s X-span as `inner_obstacle_x` to `high`).
    // (1) Wide bar `[15, 55]` fits both inside labels with `>= bar_label_gap_pt` separation -> Stage 1 succeeds.
    let mut ff_dual_ok = make_flanked_ff(
        FootballFieldRangeInput {
            label: "DCF".to_owned(),
            low: 15.0,
            high: 55.0,
            midpoint: None,
            color: None,
        },
        55.0,
        "Dual in",
    );
    ff_dual_ok.marks.insert(
        0,
        ChartMark::ReferenceLine(ReferenceLineMark {
            value: 12.0,
            label: None,
            label_placement: None,
            color: None,
            line_style: Some(StrokeStyle::Dashed),
        }),
    );
    let out_ff_dual_ok = render_football_field(&ff_dual_ok, vp, &theme, &shaper).unwrap();
    assert!(
        out_ff_dual_ok.diagnostics.is_empty(),
        "dual-inside footballField with sufficient width must resolve via Stage 1, got {:?}",
        out_ff_dual_ok.diagnostics
    );
    let dual_low = find_text_prim(&out_ff_dual_ok.scene.primitives, "15");
    let dual_high = find_text_prim(&out_ff_dual_ok.scene.primitives, "55");
    assert_eq!(dual_low.anchor, ChartTextAnchor::Start);
    assert_eq!(dual_low.color, theme.marker_halo_color);
    assert_eq!(dual_high.anchor, ChartTextAnchor::End);
    assert_eq!(dual_high.color, theme.marker_halo_color);
    assert!(find_callout_dot(&out_ff_dual_ok.scene.primitives, accent).is_some());
    let dual_low_aabb = measure_text_aabb(dual_low, &theme, &shaper);
    let dual_high_aabb = measure_text_aabb(dual_high, &theme, &shaper);
    assert!(
        dual_high_aabb.left >= dual_low_aabb.right + 3.5 - 1e-3,
        "expected >= bar_label_gap_pt (3.5pt) separation between dual inside labels: low={dual_low_aabb:?}, high={dual_high_aabb:?}"
    );

    // (2) Narrower bar `[15, 22]` fits `"15"` inside alone, yet placing `"22"` inside would violate
    // `bar_label_gap_pt` against `"15"` -> `inner_obstacle_x` rejects Stage 1 and falls back cleanly to Stage 2.
    let mut ff_dual_tight = make_flanked_ff(
        FootballFieldRangeInput {
            label: "DCF".to_owned(),
            low: 15.0,
            high: 22.0,
            midpoint: None,
            color: None,
        },
        22.0,
        "Too tight",
    );
    ff_dual_tight.marks.insert(
        0,
        ChartMark::ReferenceLine(ReferenceLineMark {
            value: 12.0,
            label: None,
            label_placement: None,
            color: None,
            line_style: Some(StrokeStyle::Dashed),
        }),
    );
    let out_ff_dual_tight = render_football_field(&ff_dual_tight, vp, &theme, &shaper).unwrap();
    assert!(
        out_ff_dual_tight.diagnostics.is_empty(),
        "tight dual-inside footballField must fall back cleanly to Stage 2, got {:?}",
        out_ff_dual_tight.diagnostics
    );
    let tight_low = find_text_prim(&out_ff_dual_tight.scene.primitives, "15");
    let tight_high = find_text_prim(&out_ff_dual_tight.scene.primitives, "22");
    assert_eq!(
        tight_low.anchor,
        ChartTextAnchor::Start,
        "sanity: `15` must be placed inside bar by referenceLine avoidance"
    );
    assert_eq!(tight_low.color, theme.marker_halo_color);
    assert_eq!(
        tight_high.anchor,
        ChartTextAnchor::Start,
        "`22` must remain outside because inner_obstacle_x (`15`) blocks Stage 1 crown relocation"
    );
    assert_eq!(tight_high.color, theme.label_color);
    assert!(
        find_callout_dot(&out_ff_dual_tight.scene.primitives, accent).is_none(),
        "expected Stage 2 dotless lifted stem when dual-inside inner_obstacle_x blocks Stage 1"
    );

    // Narrow range (`width <= 4.5pt`) + point range (`low == high`): both fall back to dotless
    // lifted stem rightward without cross-matching opposite endpoint.
    let ff_narrow = make_flanked_ff(
        FootballFieldRangeInput {
            label: "Narrow".to_owned(),
            low: 49.0,
            high: 50.0,
            midpoint: None,
            color: None,
        },
        50.0,
        "Tight",
    );
    let out_ff_narrow = render_football_field(&ff_narrow, vp, &theme, &shaper).unwrap();
    assert!(
        out_ff_narrow.diagnostics.is_empty(),
        "narrow footballField range must fall back cleanly to Stage 2, got {:?}",
        out_ff_narrow.diagnostics
    );
    assert!(find_callout_dot(&out_ff_narrow.scene.primitives, accent).is_none());
    let lbl_50 = measure_text_aabb(
        find_text_prim(&out_ff_narrow.scene.primitives, "50"),
        &theme,
        &shaper,
    );
    let (nf_start, _) = find_callout_leader(&out_ff_narrow.scene.primitives, accent);
    assert!(
        f64::from(nf_start.x.get()) >= lbl_50.right + 2.9,
        "expected rightward lifted stem past `50` right={}, got {nf_start:?}",
        lbl_50.right
    );

    // Point range (`low == high == 5.0` near left edge where W hits category labels and N/S hit
    // flanking bars `[2, 90]`): only E is series-clear, so Stage 2 lifts rightward past `"5"`
    // without an anchor dot.
    let ff_point = FootballFieldInput {
        mode: FootballFieldMode::Uniform {
            ranges: vec![
                FootballFieldRangeInput {
                    label: "Peer 1".to_owned(),
                    low: 2.0,
                    high: 92.0,
                    midpoint: None,
                    color: None,
                },
                FootballFieldRangeInput {
                    label: "Peer 2".to_owned(),
                    low: 2.0,
                    high: 90.0,
                    midpoint: None,
                    color: None,
                },
                FootballFieldRangeInput {
                    label: "Peer 3".to_owned(),
                    low: 2.0,
                    high: 91.0,
                    midpoint: None,
                    color: None,
                },
                FootballFieldRangeInput {
                    label: "Spot".to_owned(),
                    low: 5.0,
                    high: 5.0,
                    midpoint: Some(5.0),
                    color: None,
                },
                FootballFieldRangeInput {
                    label: "Peer 4".to_owned(),
                    low: 2.0,
                    high: 90.0,
                    midpoint: None,
                    color: None,
                },
                FootballFieldRangeInput {
                    label: "Peer 5".to_owned(),
                    low: 2.0,
                    high: 91.0,
                    midpoint: None,
                    color: None,
                },
                FootballFieldRangeInput {
                    label: "Peer 6".to_owned(),
                    low: 2.0,
                    high: 92.0,
                    midpoint: None,
                    color: None,
                },
            ],
            bar_color: None,
            range_label: None,
        },
        marks: vec![ChartMark::Callout(CalloutMark {
            category_index: 3,
            value: 5.0,
            text: "Current".to_owned(),
            color: Some(accent),
            style: crate::spec::CalloutStyle::Card,
            leader_style: crate::spec::CalloutLeaderStyle::Straight,
            pointer: crate::spec::CalloutPointer::None,
        })],
        ..ff
    };
    let out_ff_point = render_football_field(&ff_point, vp, &theme, &shaper).unwrap();
    assert!(
        out_ff_point.diagnostics.is_empty(),
        "footballField point range must fall back cleanly to Stage 2, got {:?}",
        out_ff_point.diagnostics
    );
    assert!(find_callout_dot(&out_ff_point.scene.primitives, accent).is_none());
    assert_leader_and_dot_clear_labels(
        &out_ff_point.scene.primitives,
        accent,
        &["5"],
        false,
        &theme,
        &shaper,
    );
}

#[test]
fn scenario_5_edge_bar_cross_axis_viewport_clamping() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp_w = 340.0;
    let vp_h = 220.0;
    let vp = ChartViewport::new(pt(vp_w), pt(vp_h)).unwrap();
    let accent = rgb(37, 99, 235);

    // 1. Plot-box clamping on both `categoryIndex == 0` (clearing left Y-axis ticks!) and final
    // category (`categoryIndex == 4`) with a wide card that fits inside `plot_box`: Tier-0 cardinal
    // `N` pins directly onto `plot.left` / `plot.right` with `plot_outside_area == 0` and attaches
    // the leader at `card.closest_point(start.x, start.y)`.
    for (cat_idx, label, pin_left) in [
        (0_usize, "Wide left-edge maturity commentary", true),
        (4_usize, "Wide right-edge maturity commentary", false),
    ] {
        let spec = TimelineBarsInput {
            style: crate::spec::BarStyle::Bar,
            categories: ["2026", "2027", "2028", "2029", "2030"]
                .into_iter()
                .map(str::to_owned)
                .collect(),
            values: vec![45.0, 50.0, 55.0, 50.0, 45.0],
            forecast_start: None,
            actual_color: None,
            forecast_color: None,
            actual_label: None,
            forecast_label: None,
            axis_label: None,
            value_fmt: Some(ValueFormatSpec::parse("{:.0f}").unwrap()),
            y_lim: Some((0.0, 100.0)),
            value_label_mode: crate::charts::ValueLabelMode::Outside,
            value_labels: None,
            category_tick_step: None,
            legend_loc: Some(ChartLegendLoc::None),
            legend_ncol: None,
            marks: vec![ChartMark::Callout(CalloutMark {
                category_index: cat_idx,
                value: 45.0,
                text: label.to_owned(),
                color: Some(accent),
                style: crate::spec::CalloutStyle::Card,
                leader_style: crate::spec::CalloutLeaderStyle::Straight,
                pointer: crate::spec::CalloutPointer::None,
            })],
            chrome: crate::charts::CartesianChrome::default(),
            highlights: Vec::new(),
        };
        let out = render_timeline_bars(&spec, vp, &theme, &shaper).unwrap();
        assert!(
            out.diagnostics.is_empty(),
            "edge bar cat_idx={cat_idx} must clamp cleanly inside plot_box, got {:?}",
            out.diagnostics
        );
        let plot = Aabb::from_rect(out.scene.plot_box);
        let card = find_callout_card(&out.scene.primitives, accent);
        let (start, end) = find_callout_leader(&out.scene.primitives, accent);
        let sx = f64::from(start.x.get());
        let sy = f64::from(start.y.get());
        if pin_left {
            assert!(
                (card.left - plot.left).abs() < 0.05,
                "expected left-edge card pinned to plot.left={}, got {card:?}",
                plot.left
            );
        } else {
            assert!(
                (card.right - plot.right).abs() < 0.05,
                "expected right-edge card pinned to plot.right={}, got {card:?}",
                plot.right
            );
        }
        assert!(
            card.left < sx && card.right > sx && card.bottom < sy,
            "expected cardinal N card directly above anchor ({sx}, {sy}), got {card:?}"
        );
        let (cx, cy) = card.closest_point(sx, sy);
        assert!(
            (f64::from(end.x.get()) - cx).abs() < 0.05
                && (f64::from(end.y.get()) - cy).abs() < 0.05,
            "leader end {end:?} must match card.closest_point(start) = ({cx}, {cy}) on {card:?}"
        );
    }

    // 2. Viewport-clamped `N` fallback when the card is wider than `plot_box` yet fits inside
    // `[vp.left + 4.0, vp.right - 4.0]`: pins cleanly to `4.0pt` / `vp_w - 4.0pt` and attaches the
    // leader at `card.closest_point(start.x, start.y)`.
    let wide_vp = ChartViewport::new(pt(340.0), pt(220.0)).unwrap();
    for (cat_idx, pin_left) in [(0_usize, true), (2_usize, false)] {
        let wide_spec = TimelineBarsInput {
            style: crate::spec::BarStyle::Bar,
            categories: ["2026", "2027", "2028"]
                .into_iter()
                .map(str::to_owned)
                .collect(),
            values: vec![68.0, 62.0, 68.0],
            forecast_start: None,
            actual_color: None,
            forecast_color: None,
            actual_label: None,
            forecast_label: None,
            axis_label: Some("Debt ($M)".to_owned()),
            value_fmt: Some(ValueFormatSpec::parse("${:,.0f}M").unwrap()),
            y_lim: Some((0.0, 100.0)),
            value_label_mode: crate::charts::ValueLabelMode::Outside,
            value_labels: None,
            category_tick_step: None,
            legend_loc: Some(ChartLegendLoc::None),
            legend_ncol: None,
            marks: vec![ChartMark::Callout(CalloutMark {
                category_index: cat_idx,
                value: 68.0,
                text: "Extended multi-year debt refinancing commentary spanning full chart width"
                    .to_owned(),
                color: Some(accent),
                style: crate::spec::CalloutStyle::Card,
                leader_style: crate::spec::CalloutLeaderStyle::Straight,
                pointer: crate::spec::CalloutPointer::None,
            })],
            chrome: crate::charts::CartesianChrome::default(),
            highlights: Vec::new(),
        };
        let out_wide = render_timeline_bars(&wide_spec, wide_vp, &theme, &shaper).unwrap();
        assert!(
            out_wide.diagnostics.is_empty(),
            "viewport-clamped wide card cat_idx={cat_idx} must resolve cleanly, got {:?}",
            out_wide.diagnostics
        );
        let plot = Aabb::from_rect(out_wide.scene.plot_box);
        let card = find_callout_card(&out_wide.scene.primitives, accent);
        assert!(
            (card.right - card.left) > (plot.right - plot.left),
            "sanity: card width {} must exceed plot width {} to exercise viewport clamp fallback",
            card.right - card.left,
            plot.right - plot.left
        );
        if pin_left {
            assert!(
                (card.left - 4.0).abs() < 0.05,
                "expected viewport-clamped card pinned to 4.0pt, got {card:?}"
            );
        } else {
            assert!(
                (card.right - (f64::from(vp_w) - 4.0)).abs() < 0.05,
                "expected viewport-clamped card pinned to {}pt, got {card:?}",
                vp_w - 4.0
            );
        }
        let (start, end) = find_callout_leader(&out_wide.scene.primitives, accent);
        let sx = f64::from(start.x.get());
        let sy = f64::from(start.y.get());
        assert!(
            card.left < sx && card.right > sx && card.bottom < sy,
            "expected cardinal N viewport-clamped card above anchor ({sx}, {sy}), got {card:?}"
        );
        let (cx, cy) = card.closest_point(sx, sy);
        assert!(
            (f64::from(end.x.get()) - cx).abs() < 0.05
                && (f64::from(end.y.get()) - cy).abs() < 0.05,
            "leader end {end:?} must match card.closest_point(start) = ({cx}, {cy}) on {card:?}"
        );
    }
}

#[test]
fn scenario_7_deferred_line_overlay_backdrop_and_stroke_gap_breaking_parity() {
    use crate::charts::{BandMark, BandSpan, LineOverlayAxis, LineOverlayMark};

    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(440.0), pt(240.0)).unwrap();
    let accent = rgb(217, 119, 6);
    let ref_color = rgb(16, 185, 129);
    let band_color = rgb(99, 102, 241);

    // 1. LineOverlay polyline crosses outside value label `"50"` on bar 1 (would normally get a
    // `calloutFill` backdrop pill at the old outside spot), while a `referenceLine` and a `band`
    // edge pass through bar 1's crown (where Stage 1 relocates `"50"`).
    // First probe bar 1's outside label y and crown y via a baseline render without callout.
    let base_spec = TimelineBarsInput {
        style: crate::spec::BarStyle::Bar,
        categories: ["2026", "2027", "2028", "2029"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        values: vec![90.0, 55.0, 88.0, 85.0],
        forecast_start: None,
        actual_color: None,
        forecast_color: None,
        actual_label: None,
        forecast_label: None,
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("{:.0f}").unwrap()),
        y_lim: Some((0.0, 100.0)),
        value_label_mode: crate::charts::ValueLabelMode::Outside,
        value_labels: None,
        category_tick_step: None,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::CartesianChrome::default(),
        highlights: Vec::new(),
    };
    let out_base = render_timeline_bars(&base_spec, vp, &theme, &shaper).unwrap();
    let old_lbl_aabb = measure_text_aabb(
        find_text_prim(&out_base.scene.primitives, "55"),
        &theme,
        &shaper,
    );
    let pb = out_base.scene.plot_box;
    let y_to_val = |y: f64| -> f64 {
        100.0 * (f64::from(pb.bottom().unwrap().get()) - y) / f64::from(pb.height().get())
    };
    // Value passing straight through the old outside `"55"` label midpoint.
    let outside_mid_val = y_to_val(0.5 * (old_lbl_aabb.top + old_lbl_aabb.bottom));
    // Value passing straight through the relocated inside-crown `"55"` label (~55 -> 49).
    let crown_ref_val = 49.0;

    let combined_spec = TimelineBarsInput {
        marks: vec![
            ChartMark::Band(BandMark {
                span: BandSpan::Value {
                    start: 30.0,
                    end: crown_ref_val,
                },
                label: None,
                label_placement: None,
                color: Some(band_color),
                opacity: Some(0.12),
                edge_style: Some(StrokeStyle::Dashed),
            }),
            ChartMark::LineOverlay(LineOverlayMark {
                interpolation: crate::spec::LineInterpolation::Linear,
                values: vec![
                    Some(outside_mid_val),
                    Some(outside_mid_val),
                    Some(outside_mid_val),
                    Some(outside_mid_val),
                ],
                axis: LineOverlayAxis::Primary,
                label: None,
                color: Some(rgb(14, 165, 233)),
                line_style: Some(StrokeStyle::Solid),
                marker: SeriesMarker::None,
                show_values: false,
                emphasis: crate::spec::SeriesEmphasis::Secondary,
                marker_placement: None,
            }),
            ChartMark::ReferenceLine(ReferenceLineMark {
                value: crown_ref_val,
                label: None,
                label_placement: None,
                color: Some(ref_color),
                line_style: Some(StrokeStyle::Dashed),
            }),
            ChartMark::Callout(CalloutMark {
                category_index: 1,
                value: 55.0,
                text: "Crown reloc".to_owned(),
                color: Some(accent),
                style: crate::spec::CalloutStyle::Card,
                leader_style: crate::spec::CalloutLeaderStyle::Straight,
                pointer: crate::spec::CalloutPointer::None,
            }),
        ],
        ..base_spec.clone()
    };
    let out_comb = render_timeline_bars(&combined_spec, vp, &theme, &shaper).unwrap();
    assert!(
        out_comb.diagnostics.is_empty(),
        "combined lineOverlay + refLine + band + callout must be clean, got {:?}",
        out_comb.diagnostics
    );

    // Zero orphaned `calloutFill` backdrop pills overlapping the vacated outside label position.
    let orphaned_pills = crate::charts::tests::iter_unclipped_leaves(&out_comb.scene.primitives)
        .filter(|p| {
            matches!(
                p,
                ChartPrimitive::Rect {
                    rect,
                    fill: Some(f),
                    stroke: None,
                    ..
                } if *f == theme.callout_fill && Aabb::from_rect(*rect).overlaps(old_lbl_aabb)
            )
        })
        .count();
    assert_eq!(
        orphaned_pills, 0,
        "relocating bar label into crown must leave zero orphaned calloutFill backdrop pills at old outside position"
    );

    // Both `referenceLine` and top `band` edge break around the relocated inside-crown `"55"` label
    // (splitting into >= 2 segments across the relocated label's x-span).
    let relocated_aabb = measure_text_aabb(
        find_text_prim(&out_comb.scene.primitives, "55"),
        &theme,
        &shaper,
    );
    let comb_clipped =
        clipped_children_for_plot(&out_comb.scene.primitives, out_comb.scene.plot_box);
    let ref_segs: Vec<(f64, f64)> = comb_clipped
        .iter()
        .filter_map(|p| match p {
            ChartPrimitive::Line { start, end, stroke } if stroke.color == ref_color => {
                Some((f64::from(start.x.get()), f64::from(end.x.get())))
            }
            _ => None,
        })
        .collect();
    assert!(
        ref_segs.len() >= 2,
        "referenceLine passing through relocated inside-crown label must break into >= 2 segments, got {ref_segs:?}"
    );
    for &(x1, x2) in &ref_segs {
        assert!(
            x2 <= relocated_aabb.left || x1 >= relocated_aabb.right,
            "referenceLine segment [{x1}, {x2}] must not cross relocated label [{}, {}]",
            relocated_aabb.left,
            relocated_aabb.right
        );
    }

    let band_top_y = f64::from(
        comb_clipped
            .iter()
            .find_map(|p| match p {
                ChartPrimitive::Line { start, stroke, .. } if stroke.color == ref_color => {
                    Some(start.y)
                }
                _ => None,
            })
            .unwrap()
            .get(),
    );
    let band_top_segs: Vec<(f64, f64)> = comb_clipped
        .iter()
        .filter_map(|p| match p {
            ChartPrimitive::Line { start, end, stroke }
                if stroke.color == band_color
                    && (f64::from(start.y.get()) - band_top_y).abs() < 0.1 =>
            {
                Some((f64::from(start.x.get()), f64::from(end.x.get())))
            }
            _ => None,
        })
        .collect();
    assert!(
        band_top_segs.len() >= 2,
        "band top edge passing through relocated inside-crown label must break into >= 2 segments, got {band_top_segs:?}"
    );

    // 2. A `lineOverlay` marker sitting right inside bar 1's crown blocks Stage 1 crown relocation,
    // causing clean fallback to Stage 2 (dotless lifted stem above `"55"`).
    let blocked_crown_spec = TimelineBarsInput {
        marks: vec![
            ChartMark::LineOverlay(LineOverlayMark {
                interpolation: crate::spec::LineInterpolation::Linear,
                values: vec![Some(80.0), Some(crown_ref_val), Some(80.0), Some(80.0)],
                axis: LineOverlayAxis::Primary,
                label: None,
                color: Some(rgb(14, 165, 233)),
                line_style: Some(StrokeStyle::Solid),
                marker: SeriesMarker::Circle,
                show_values: false,
                emphasis: crate::spec::SeriesEmphasis::Secondary,
                marker_placement: None,
            }),
            ChartMark::Callout(CalloutMark {
                category_index: 1,
                value: 55.0,
                text: "Blocked crown".to_owned(),
                color: Some(accent),
                style: crate::spec::CalloutStyle::Card,
                leader_style: crate::spec::CalloutLeaderStyle::Straight,
                pointer: crate::spec::CalloutPointer::None,
            }),
        ],
        ..base_spec
    };
    let out_blocked = render_timeline_bars(&blocked_crown_spec, vp, &theme, &shaper).unwrap();
    assert!(
        out_blocked.diagnostics.is_empty(),
        "lineOverlay marker blocking crown must fall back cleanly to Stage 2, got {:?}",
        out_blocked.diagnostics
    );
    assert!(
        find_callout_dot(&out_blocked.scene.primitives, accent).is_none(),
        "expected Stage 2 dotless lifted stem when lineOverlay marker blocks bar crown"
    );
}

#[test]
fn hardening_multi_callout_stage1_crown_protects_prior_callout_dot_and_leader() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(420.0), pt(220.0)).unwrap();
    let red = rgb(220, 38, 38);
    let amber = rgb(217, 119, 6);

    // Callout 0 sits inside Bar 1's crown (`value = 49` on bar height `55`); Callout 1 sits at
    // Bar 1's top (`value = 55`). Callout 1 must NOT relocate `"55"` onto Callout 0's anchor dot
    // or leader line—it must reject Stage 1 and fall back cleanly to Stage 2 (dotless lifted stem).
    let spec = TimelineBarsInput {
        style: crate::spec::BarStyle::Bar,
        categories: ["2026", "2027", "2028", "2029"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        values: vec![20.0, 55.0, 20.0, 20.0],
        forecast_start: None,
        actual_color: None,
        forecast_color: None,
        actual_label: None,
        forecast_label: None,
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("{:.0f}").unwrap()),
        y_lim: Some((0.0, 100.0)),
        value_label_mode: crate::charts::ValueLabelMode::Outside,
        value_labels: None,
        category_tick_step: None,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: vec![
            ChartMark::Callout(CalloutMark {
                category_index: 1,
                value: 49.0,
                text: "Target".to_owned(),
                color: Some(red),
                style: crate::spec::CalloutStyle::Card,
                leader_style: crate::spec::CalloutLeaderStyle::Straight,
                pointer: crate::spec::CalloutPointer::None,
            }),
            ChartMark::Callout(CalloutMark {
                category_index: 1,
                value: 55.0,
                text: "Peak".to_owned(),
                color: Some(amber),
                style: crate::spec::CalloutStyle::Card,
                leader_style: crate::spec::CalloutLeaderStyle::Straight,
                pointer: crate::spec::CalloutPointer::None,
            }),
        ],
        chrome: crate::charts::CartesianChrome::default(),
        highlights: Vec::new(),
    };

    let out = render_timeline_bars(&spec, vp, &theme, &shaper).unwrap();
    assert!(
        out.diagnostics.is_empty(),
        "multi-callout chart must resolve cleanly with 0 diagnostics, got {:?}",
        out.diagnostics
    );

    // Verify Callout 0's anchor dot and leader have ZERO intersection with every bar label
    // (especially `"55"`), AND Callout 1's leader/dot clear every bar label.
    assert_leader_and_dot_clear_labels(
        &out.scene.primitives,
        red,
        &["20", "55"],
        false,
        &theme,
        &shaper,
    );
    assert_leader_and_dot_clear_labels(
        &out.scene.primitives,
        amber,
        &["20", "55"],
        false,
        &theme,
        &shaper,
    );
    assert!(
        find_callout_dot(&out.scene.primitives, amber).is_none(),
        "Callout 1 must reject crown blocked by Callout 0's dot/leader and fall back to Stage 2"
    );
}

#[test]
fn hardening_football_field_dual_out_two_callouts_enforce_bar_label_gap() {
    use crate::charts::{
        ChartTextAnchor, FootballFieldInput, FootballFieldMode, FootballFieldRangeInput,
        render_football_field,
    };

    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(440.0), pt(220.0)).unwrap();
    let red = rgb(220, 38, 38);
    let amber = rgb(217, 119, 6);

    // Midpoint-less range `[40, 47.5]` where both `"40"` and `"48"` initially place `Out`.
    // Bar width fits one inside label cleanly, but placing BOTH inside would leave < 3.5pt gap.
    // Callout 0 moves `"40"` inside; Callout 1 must reject Stage 1 and lift via Stage 2.
    let spec = FootballFieldInput {
        style: crate::spec::FootballFieldStyle::Bar,
        mode: FootballFieldMode::Uniform {
            ranges: vec![
                FootballFieldRangeInput {
                    label: "P1".to_owned(),
                    low: 10.0,
                    high: 92.0,
                    midpoint: None,
                    color: None,
                },
                FootballFieldRangeInput {
                    label: "P2".to_owned(),
                    low: 10.0,
                    high: 92.0,
                    midpoint: None,
                    color: None,
                },
                FootballFieldRangeInput {
                    label: "P3".to_owned(),
                    low: 10.0,
                    high: 92.0,
                    midpoint: None,
                    color: None,
                },
                FootballFieldRangeInput {
                    label: "Target".to_owned(),
                    low: 40.0,
                    high: 47.5,
                    midpoint: None,
                    color: None,
                },
                FootballFieldRangeInput {
                    label: "P4".to_owned(),
                    low: 10.0,
                    high: 92.0,
                    midpoint: None,
                    color: None,
                },
                FootballFieldRangeInput {
                    label: "P5".to_owned(),
                    low: 10.0,
                    high: 92.0,
                    midpoint: None,
                    color: None,
                },
                FootballFieldRangeInput {
                    label: "P6".to_owned(),
                    low: 10.0,
                    high: 92.0,
                    midpoint: None,
                    color: None,
                },
            ],
            bar_color: None,
            range_label: None,
        },
        midpoint_color: None,
        midpoint_label: None,
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("{:.0f}").unwrap()),
        x_lim: Some((0.0, 100.0)),
        domain_mode: None,
        show_values: true,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: vec![
            ChartMark::Callout(CalloutMark {
                category_index: 3,
                value: 40.0,
                text: "Low end".to_owned(),
                color: Some(red),
                style: crate::spec::CalloutStyle::Card,
                leader_style: crate::spec::CalloutLeaderStyle::Straight,
                pointer: crate::spec::CalloutPointer::None,
            }),
            ChartMark::Callout(CalloutMark {
                category_index: 3,
                value: 47.5,
                text: "High end".to_owned(),
                color: Some(amber),
                style: crate::spec::CalloutStyle::Card,
                leader_style: crate::spec::CalloutLeaderStyle::Straight,
                pointer: crate::spec::CalloutPointer::None,
            }),
        ],
        chrome: crate::charts::CartesianChrome::default(),
    };

    let out = render_football_field(&spec, vp, &theme, &shaper).unwrap();
    assert!(
        out.diagnostics.is_empty(),
        "dual-Out footballField two-callout chart must resolve cleanly, got {:?}",
        out.diagnostics
    );
    let lbl_40 = find_text_prim(&out.scene.primitives, "40");
    let lbl_48 = find_text_prim(&out.scene.primitives, "48");
    let aabb_40 = measure_text_aabb(lbl_40, &theme, &shaper);
    let aabb_48 = measure_text_aabb(lbl_48, &theme, &shaper);
    assert!(
        aabb_48.left >= aabb_40.right + 3.5 - 1e-3,
        "dual-Out footballField labels must preserve >= bar_label_gap_pt (3.5pt) separation: 40={aabb_40:?}, 48={aabb_48:?}"
    );
    // `"40"` relocated inside (`Start`), while `"48"` stayed outside (`Start`) with dotless Stage 2.
    assert_eq!(lbl_40.anchor, ChartTextAnchor::Start);
    assert_eq!(lbl_40.color, theme.marker_halo_color);
    assert_eq!(lbl_48.anchor, ChartTextAnchor::Start);
    assert_eq!(lbl_48.color, theme.label_color);
    assert!(find_callout_dot(&out.scene.primitives, amber).is_none());
}

#[test]
fn hardening_deferred_growth_arrow_bracket_breaks_around_callout_relocated_crown() {
    use crate::charts::{
        BarSeriesInput, GrowthArrowMark, PathCommand, StackedTimelineBarsInput,
        render_stacked_timeline_bars,
    };

    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(420.0), pt(220.0)).unwrap();
    let teal = rgb(15, 118, 110);
    let amber = rgb(217, 119, 6);

    // `stackedTimelineBars`: `growthArrow` tracks base-series growth from `(cat 1, 25)` to
    // `(cat 2, 35)` so its left vertical stem rises straight through Bar 1's upper crown (`25..65`),
    // while a `callout` on Bar 1's net total (`65`) relocates `"65"` into Bar 1's upper crown.
    // Deferring `growthArrow` bracket gap-breaking to Step 9 ensures the stem breaks around the
    // relocated inside-crown `"65"` label (with zero orphaned gap at the vacated outside spot)
    // while keeping `growthArrow` primitives strictly before `callout` primitives in z-order.
    let spec = StackedTimelineBarsInput {
        end_labels: crate::spec::EndLabelMode::None,
        categories: ["2026", "2027", "2028", "2029"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        series: vec![
            BarSeriesInput {
                name: "Base".to_owned(),
                values: vec![20.0, 25.0, 35.0, 30.0],
                color: Some(rgb(30, 58, 138)),
                value_labels: None,
            },
            BarSeriesInput {
                name: "Add".to_owned(),
                values: vec![60.0, 40.0, 50.0, 55.0],
                color: Some(rgb(15, 23, 42)),
                value_labels: None,
            },
        ],
        forecast_start: None,
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("{:.0f}").unwrap()),
        y_lim: Some((0.0, 100.0)),
        show_totals: true,
        segment_labels: crate::spec::SegmentLabelMode::None,
        category_tick_step: None,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: vec![
            ChartMark::GrowthArrow(GrowthArrowMark {
                start_index: 1,
                end_index: 2,
                start_series_index: None,
                end_series_index: None,
                start_value: 25.0,
                end_value: 35.0,
                label: "+40%".to_owned(),
                color: Some(teal),
                style: crate::spec::GrowthArrowStyle::Pill,
            }),
            ChartMark::Callout(CalloutMark {
                category_index: 1,
                value: 65.0,
                text: "Mix peak".to_owned(),
                color: Some(amber),
                style: crate::spec::CalloutStyle::Card,
                leader_style: crate::spec::CalloutLeaderStyle::Straight,
                pointer: crate::spec::CalloutPointer::None,
            }),
        ],
        chrome: crate::charts::CartesianChrome::default(),
        total_labels: None,
    };
    let out = render_stacked_timeline_bars(&spec, vp, &theme, &shaper).unwrap();
    assert!(
        out.diagnostics.is_empty(),
        "stacked growthArrow + callout chart must resolve cleanly, got {:?}",
        out.diagnostics
    );

    let lbl_65 = find_text_prim(&out.scene.primitives, "65");
    assert_eq!(
        lbl_65.color, theme.marker_halo_color,
        "sanity: `65` must relocate inside Bar 1 upper segment crown"
    );
    let aabb_65 = measure_text_aabb(lbl_65, &theme, &shaper);

    // Every emitted `growthArrow` bracket stroke segment must break around the relocated `"65"`
    // box, AND `growthArrow` primitives must strictly precede `callout` primitives in z-order.
    let mut last_growth_idx = 0_usize;
    let mut first_callout_idx = usize::MAX;
    let mut saw_vertical_stem_x = false;
    for (idx, prim) in
        crate::charts::tests::iter_unclipped_leaves(&out.scene.primitives).enumerate()
    {
        match prim {
            ChartPrimitive::Path {
                commands,
                stroke: Some(s),
                ..
            } if s.color == teal => {
                last_growth_idx = last_growth_idx.max(idx);
                let mut cur: Option<crate::geometry::Point> = None;
                for cmd in commands {
                    match *cmd {
                        PathCommand::MoveTo(p) => cur = Some(p),
                        PathCommand::LineTo(p) => {
                            if let Some(prev) = cur {
                                let seg = Segment2D {
                                    x1: f64::from(prev.x.get()),
                                    y1: f64::from(prev.y.get()),
                                    x2: f64::from(p.x.get()),
                                    y2: f64::from(p.y.get()),
                                };
                                if (seg.x1 - seg.x2).abs() < 0.05
                                    && seg.x1 >= aabb_65.left
                                    && seg.x1 <= aabb_65.right
                                {
                                    saw_vertical_stem_x = true;
                                }
                                assert!(
                                    !segment_intersects_aabb(seg, aabb_65),
                                    "deferred growthArrow bracket segment {seg:?} must break around relocated crown label `65` ({aabb_65:?})"
                                );
                            }
                            cur = Some(p);
                        }
                        PathCommand::CubicTo { to, .. } => {
                            cur = Some(to);
                        }
                        PathCommand::Close => {}
                    }
                }
            }
            ChartPrimitive::Line { stroke, .. } if stroke.color == amber => {
                first_callout_idx = first_callout_idx.min(idx);
            }
            _ => {}
        }
    }
    assert!(
        saw_vertical_stem_x,
        "sanity: growthArrow left stem must pass through Bar 1's horizontal span"
    );
    assert!(
        last_growth_idx < first_callout_idx,
        "deferred growthArrow primitives ({last_growth_idx}) must strictly precede callout primitives ({first_callout_idx}) in z-order"
    );
}

#[test]
fn hardening_line_overlay_crown_relocation_clears_same_bar_callout_dot() {
    use crate::charts::{ChartTextBaseline, LineOverlayAxis, LineOverlayMark};

    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let amber = rgb(217, 119, 6);
    let sky = rgb(14, 165, 233);

    // When a `lineOverlay` marker overlaps Bar 1's outside value label `"55"`, Step 3 relocates
    // `"55"` into Bar 1's crown using unified `bar_label_gap_pt` (`3.5pt` regular / `2.5pt`
    // compact), clearing a same-bar `callout` anchor dot (`2.875pt` / `2.375pt`) by construction.
    for (w, h, expect_compact, overlay_val, expected_gap) in [
        (420.0, 220.0, false, 60.0, 3.5),
        (290.0, 160.0, true, 62.0, 2.5),
    ] {
        let vp = ChartViewport::new(pt(w), pt(h)).unwrap();
        let resolved_vp = theme.resolve_viewport(vp).unwrap();
        assert_eq!(resolved_vp.is_compact, expect_compact);

        let overlay_mark = ChartMark::LineOverlay(LineOverlayMark {
            interpolation: crate::spec::LineInterpolation::Linear,
            values: vec![Some(40.0), Some(overlay_val), Some(40.0), Some(40.0)],
            axis: LineOverlayAxis::Primary,
            label: None,
            color: Some(sky),
            line_style: Some(StrokeStyle::Solid),
            marker: SeriesMarker::Circle,
            show_values: false,
            emphasis: crate::spec::SeriesEmphasis::Secondary,
            marker_placement: None,
        });

        let overlay_only = TimelineBarsInput {
            style: crate::spec::BarStyle::Bar,
            categories: ["2026", "2027", "2028", "2029"]
                .into_iter()
                .map(str::to_owned)
                .collect(),
            values: vec![90.0, 55.0, 88.0, 85.0],
            forecast_start: None,
            actual_color: None,
            forecast_color: None,
            actual_label: None,
            forecast_label: None,
            axis_label: None,
            value_fmt: Some(ValueFormatSpec::parse("{:.0f}").unwrap()),
            y_lim: Some((0.0, 100.0)),
            value_label_mode: crate::charts::ValueLabelMode::Outside,
            value_labels: None,
            category_tick_step: None,
            legend_loc: Some(ChartLegendLoc::None),
            legend_ncol: None,
            marks: vec![overlay_mark.clone()],
            chrome: crate::charts::CartesianChrome::default(),
            highlights: Vec::new(),
        };
        let out_overlay = render_timeline_bars(&overlay_only, vp, &theme, &shaper).unwrap();
        assert!(
            out_overlay.diagnostics.is_empty(),
            "sanity ({w}x{h}): overlay-only must relocate cleanly, got {:?}",
            out_overlay.diagnostics
        );
        let ov_lbl = find_text_prim(&out_overlay.scene.primitives, "55");
        assert_eq!(
            ov_lbl.baseline,
            ChartTextBaseline::Hanging,
            "sanity ({w}x{h}): lineOverlay marker must relocate `55` into Bar 1 crown"
        );

        let combined = TimelineBarsInput {
            marks: vec![
                overlay_mark,
                ChartMark::Callout(CalloutMark {
                    category_index: 1,
                    value: 55.0,
                    text: "Peak margin".to_owned(),
                    color: Some(amber),
                    style: crate::spec::CalloutStyle::Card,
                    leader_style: crate::spec::CalloutLeaderStyle::Straight,
                    pointer: crate::spec::CalloutPointer::None,
                }),
            ],
            ..overlay_only
        };
        let out = render_timeline_bars(&combined, vp, &theme, &shaper).unwrap();
        assert!(
            out.diagnostics.is_empty(),
            "viewport {w}x{h}: lineOverlay crown relocation + same-bar callout must resolve with 0 diagnostics, got {:?}",
            out.diagnostics
        );

        let clipped = clipped_children_for_plot(&out.scene.primitives, out.scene.plot_box);
        let bars: Vec<Aabb> = clipped
            .iter()
            .filter_map(|p| match p {
                ChartPrimitive::Rect { rect, .. } => Some(Aabb::from_rect(*rect)),
                _ => None,
            })
            .collect();
        assert_eq!(bars.len(), 4);
        let bar_1 = bars[1];

        let dot = find_callout_dot(&out.scene.primitives, amber)
            .expect("expected anchored callout dot on Bar 1 top");
        assert!((f64::from(dot.y.get()) - bar_1.top).abs() < 0.05);

        let lbl_55 = find_text_prim(&out.scene.primitives, "55");
        let aabb_55 = measure_text_aabb(lbl_55, &theme, &shaper);
        assert_eq!(lbl_55.baseline, ChartTextBaseline::Hanging);
        assert_eq!(lbl_55.color, theme.marker_halo_color);
        assert!(
            aabb_55.top >= bar_1.top + expected_gap - 1e-3,
            "viewport {w}x{h}: relocated `55` must clear bar top {} by >= {expected_gap}pt, got {aabb_55:?}",
            bar_1.top
        );
        assert_leader_and_dot_clear_labels(
            &out.scene.primitives,
            amber,
            &["90", "55", "88", "85"],
            expect_compact,
            &theme,
            &shaper,
        );
    }
}

#[test]
fn hardening_mid_bar_callout_near_top_does_not_detach_via_stage2() {
    use crate::diagnostic::{DiagnosticCode, Severity};

    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(420.0), pt(220.0)).unwrap();
    let accent = rgb(220, 38, 38);

    // Mid-bar callout at `value = 99.2` on a `100.0` bar (`~1.2pt` below `bar.top`, outside
    // `HOST_ENDPOINT_TOL_PT = 0.5pt`): its haloed dot touches the outside `"100"` label's descender
    // box, and relocating `"100"` into the crown (`bar.top + 3.5pt`) still intersects the dot.
    // Stage 2 must NOT silently detach a mid-bar anchor upward above `"100"` — it must keep the
    // dot and leader origin at `value = 99.2` and report `CHART_LABEL_COLLISION`.
    let mid_bar_spec = TimelineBarsInput {
        style: crate::spec::BarStyle::Bar,
        categories: ["A", "B", "C", "D"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        values: vec![90.0, 100.0, 90.0, 90.0],
        forecast_start: None,
        actual_color: None,
        forecast_color: None,
        actual_label: None,
        forecast_label: None,
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("{:.0f}").unwrap()),
        y_lim: Some((0.0, 120.0)),
        value_label_mode: crate::charts::ValueLabelMode::Outside,
        value_labels: None,
        category_tick_step: None,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: vec![ChartMark::Callout(CalloutMark {
            category_index: 1,
            value: 99.2,
            text: "Mid".to_owned(),
            color: Some(accent),
            style: crate::spec::CalloutStyle::Card,
            leader_style: crate::spec::CalloutLeaderStyle::Straight,
            pointer: crate::spec::CalloutPointer::None,
        })],
        chrome: crate::charts::CartesianChrome::default(),
        highlights: Vec::new(),
    };
    let out_mid = render_timeline_bars(&mid_bar_spec, vp, &theme, &shaper).unwrap();
    let dot = find_callout_dot(&out_mid.scene.primitives, accent)
        .expect("mid-bar callout must keep its anchor dot instead of detaching via Stage 2");
    let (leader_start, _) = find_callout_leader(&out_mid.scene.primitives, accent);
    assert_eq!(
        leader_start, dot,
        "mid-bar callout leader must start at its true anchor dot rather than a lifted stem"
    );
    let clipped = clipped_children_for_plot(&out_mid.scene.primitives, out_mid.scene.plot_box);
    let bar_b = clipped
        .iter()
        .filter_map(|p| match p {
            ChartPrimitive::Rect { rect, .. } => Some(Aabb::from_rect(*rect)),
            _ => None,
        })
        .nth(1)
        .expect("expected bar B rect");
    assert!(
        f64::from(dot.y.get()) > bar_b.top + 0.5,
        "expected mid-bar anchor dot strictly below bar top {} + 0.5pt, got {:?}",
        bar_b.top,
        dot
    );
    assert!(
        out_mid.diagnostics.iter().any(|d| {
            d.code == DiagnosticCode::ChartLabelCollision
                && d.severity == Severity::Error
                && d.message
                    .contains("1 callout with leader or anchor overlapping labels")
        }),
        "expected honest CHART_LABEL_COLLISION on colliding mid-bar callout, got {:?}",
        out_mid.diagnostics
    );

    // Control 1: true bar-endpoint callout (`value = 100.0`) on the exact same chart still resolves
    // cleanly via Stage 1 crown relocation with 0 diagnostics.
    let endpoint_spec = TimelineBarsInput {
        marks: vec![ChartMark::Callout(CalloutMark {
            category_index: 1,
            value: 100.0,
            text: "Top".to_owned(),
            color: Some(accent),
            style: crate::spec::CalloutStyle::Card,
            leader_style: crate::spec::CalloutLeaderStyle::Straight,
            pointer: crate::spec::CalloutPointer::None,
        })],
        ..mid_bar_spec.clone()
    };
    let out_top = render_timeline_bars(&endpoint_spec, vp, &theme, &shaper).unwrap();
    assert!(
        out_top.diagnostics.is_empty(),
        "endpoint callout must still resolve cleanly, got {:?}",
        out_top.diagnostics
    );
    assert!(find_callout_dot(&out_top.scene.primitives, accent).is_some());

    // Control 2: true short-bar endpoint callout (`value = 2.0` on a `2.0` bar) still resolves
    // cleanly via Stage 2 dotless lifted stem with 0 diagnostics.
    let short_endpoint_spec = TimelineBarsInput {
        values: vec![90.0, 2.0, 90.0, 90.0],
        marks: vec![ChartMark::Callout(CalloutMark {
            category_index: 1,
            value: 2.0,
            text: "Trough".to_owned(),
            color: Some(accent),
            style: crate::spec::CalloutStyle::Card,
            leader_style: crate::spec::CalloutLeaderStyle::Straight,
            pointer: crate::spec::CalloutPointer::None,
        })],
        ..mid_bar_spec
    };
    let out_short = render_timeline_bars(&short_endpoint_spec, vp, &theme, &shaper).unwrap();
    assert!(
        out_short.diagnostics.is_empty(),
        "short-bar endpoint callout must still resolve cleanly via Stage 2, got {:?}",
        out_short.diagnostics
    );
    assert!(find_callout_dot(&out_short.scene.primitives, accent).is_none());
}

#[test]
fn stage1_crown_relocation_rejects_line_overlay_backdrop_overlapping_adjacent_bar() {
    use crate::charts::{
        BarSeriesInput, ChartTextBaseline, GroupedBarsInput, LineOverlayAxis, LineOverlayMark,
        render_grouped_bars,
    };
    use crate::spec::SeriesMarker;

    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(254.0), pt(185.0)).unwrap();
    let accent = rgb(217, 119, 6);

    // Compact 8-category x 3-series `groupedBars` (`bar_w ~ 6.3pt`, inter-bar gap `~0.85pt`):
    // tabular `"1"` (`~4.2pt`) fits inside the middle bar's crown (`inset_x = 1.0pt`) when unbacked,
    // clearing both taller adjacent bars, so Stage 1 succeeds cleanly.
    let base = GroupedBarsInput {
        categories: ["C0", "C1", "C2", "C3", "C4", "C5", "C6", "C7"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        series: vec![
            BarSeriesInput {
                name: "Left".to_owned(),
                values: vec![0.4, 0.4, 0.4, 1.6, 0.4, 0.4, 0.4, 0.4],
                color: Some(rgb(71, 85, 105)),
                value_labels: None,
            },
            BarSeriesInput {
                name: "Mid".to_owned(),
                values: vec![0.4, 0.4, 0.4, 1.0, 0.4, 0.4, 0.4, 0.4],
                color: Some(rgb(30, 58, 138)),
                value_labels: None,
            },
            BarSeriesInput {
                name: "Right".to_owned(),
                values: vec![0.4, 0.4, 0.4, 1.6, 0.4, 0.4, 0.4, 0.4],
                color: Some(rgb(100, 116, 139)),
                value_labels: None,
            },
        ],
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("{:.0f}").unwrap()),
        y_lim: Some((0.0, 3.0)),
        value_label_mode: crate::charts::ValueLabelMode::Outside,
        category_tick_step: None,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: vec![ChartMark::Callout(CalloutMark {
            category_index: 3,
            value: 1.0,
            text: "Dip".to_owned(),
            color: Some(accent),
            style: crate::spec::CalloutStyle::Card,
            leader_style: crate::spec::CalloutLeaderStyle::Straight,
            pointer: crate::spec::CalloutPointer::None,
        })],
        chrome: crate::charts::CartesianChrome::default(),
    };
    let out_unbacked = render_grouped_bars(&base, vp, &theme, &shaper).unwrap();
    assert!(
        out_unbacked.diagnostics.is_empty(),
        "unbacked Stage 1 crown relocation must resolve cleanly, got {:?}",
        out_unbacked.diagnostics
    );
    assert!(
        find_callout_dot(&out_unbacked.scene.primitives, accent).is_some(),
        "expected anchored Stage 1 callout dot when unbacked crown clears adjacent bars"
    );
    let crown_lbl = out_unbacked
        .scene
        .iter_leaves()
        .find_map(|p| match p {
            ChartPrimitive::Text(t)
                if t.content == "1" && t.baseline == ChartTextBaseline::Hanging =>
            {
                Some(t)
            }
            _ => None,
        })
        .expect("expected middle bar `1` relocated into crown (`Hanging`) without lineOverlay");
    let crown_aabb = measure_text_aabb(crown_lbl, &theme, &shaper);
    let crown_mid_y = 0.5 * (crown_aabb.top + crown_aabb.bottom);
    let pb = out_unbacked.scene.plot_box;
    let seg_val =
        3.0 * (f64::from(pb.bottom().unwrap().get()) - crown_mid_y) / f64::from(pb.height().get());

    // Adding an unmarked horizontal `lineOverlay` segment right through the crown expands a
    // `calloutFill` backdrop pill (`pad_x = 2.0pt` compact) past the narrow inter-bar gap into
    // both taller adjacent bars -> `callout.rs` `series_bar_rects` must reject Stage 1 and fall
    // back cleanly to Stage 2 (dotless lifted stem, `"1"` stays outside `Alphabetic`).
    let mut with_seg = base;
    with_seg.marks.insert(
        0,
        ChartMark::LineOverlay(LineOverlayMark {
            interpolation: crate::spec::LineInterpolation::Linear,
            values: vec![Some(seg_val); 8],
            axis: LineOverlayAxis::Primary,
            label: None,
            color: None,
            line_style: Some(StrokeStyle::Solid),
            marker: SeriesMarker::None,
            show_values: false,
            emphasis: crate::spec::SeriesEmphasis::Secondary,
            marker_placement: None,
        }),
    );
    let out_seg = render_grouped_bars(&with_seg, vp, &theme, &shaper).unwrap();
    assert!(
        out_seg.diagnostics.is_empty(),
        "segment-backdrop-blocked Stage 1 must fall back cleanly to Stage 2, got {:?}",
        out_seg.diagnostics
    );
    assert!(
        find_callout_dot(&out_seg.scene.primitives, accent).is_none(),
        "expected Stage 2 dotless lifted stem once expanded crown backdrop hits adjacent bars"
    );
    assert!(
        !out_seg.scene.iter_leaves().any(|p| matches!(
            p,
            ChartPrimitive::Text(t) if t.content == "1" && t.baseline == ChartTextBaseline::Hanging
        )),
        "middle bar `1` must NOT relocate into crown when its expanded backdrop pill overlaps adjacent bars"
    );
}

#[test]
fn phase2_scenario_1_and_2_callout_label_pointer_clamped_narrow_and_all_directions() {
    use crate::charts::marks::{XyCalloutMark, XyChartMark};
    use crate::charts::tag::{ChartPart, ChartTag, ChartTarget};
    use crate::charts::{
        ChartText, ScatterInput, ScatterPointInput, ScatterSeriesInput, ValueDomainMode,
        render_scatter,
    };
    use crate::spec::{CalloutLeaderStyle, CalloutPointer, CalloutStyle, NumericScaleKind};

    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(420.0), pt(260.0)).unwrap();
    let accent = rgb(220, 38, 38);

    fn collect_mark_parts(
        primitives: &[ChartPrimitive],
        mark_index: usize,
    ) -> Vec<(ChartPart, &[ChartPrimitive])> {
        let mut out = Vec::new();
        for prim in primitives {
            match prim {
                ChartPrimitive::Tagged { tag, children } => {
                    if let ChartTag::Target {
                        target: ChartTarget::Mark { mark_index: idx },
                        part,
                        ..
                    } = tag
                        && *idx == mark_index
                    {
                        out.push((*part, children.as_slice()));
                    }
                    out.extend(collect_mark_parts(children, mark_index));
                }
                ChartPrimitive::ClipRect { children, .. } => {
                    out.extend(collect_mark_parts(children, mark_index));
                }
                ChartPrimitive::Rect { .. }
                | ChartPrimitive::Line { .. }
                | ChartPrimitive::Path { .. }
                | ChartPrimitive::Polygon { .. }
                | ChartPrimitive::Circle { .. }
                | ChartPrimitive::Text(_) => {}
            }
        }
        out
    }

    fn extract_leader_end(parts: &[(ChartPart, &[ChartPrimitive])]) -> (f64, f64) {
        let (_, children) = parts
            .iter()
            .find(|(p, _)| *p == ChartPart::Leader)
            .expect("expected ChartPart::Leader");
        match children.first().expect("leader leaf") {
            ChartPrimitive::Line { end, .. } => (f64::from(end.x.get()), f64::from(end.y.get())),
            ChartPrimitive::Path { commands, .. } => match commands.last().expect("path cmd") {
                PathCommand::CubicTo { to, .. } => (f64::from(to.x.get()), f64::from(to.y.get())),
                other => panic!("unexpected leader path command: {other:?}"),
            },
            other => panic!("unexpected leader primitive: {other:?}"),
        }
    }

    fn extract_arrowhead_verts(parts: &[(ChartPart, &[ChartPrimitive])]) -> [(f64, f64); 3] {
        let (_, children) = parts
            .iter()
            .find(|(p, _)| *p == ChartPart::Arrowhead)
            .expect("expected ChartPart::Arrowhead");
        let Some(ChartPrimitive::Polygon { points, .. }) = children.first() else {
            panic!("expected Polygon for ChartPart::Arrowhead");
        };
        assert_eq!(points.len(), 3);
        [
            (f64::from(points[0].x.get()), f64::from(points[0].y.get())),
            (f64::from(points[1].x.get()), f64::from(points[1].y.get())),
            (f64::from(points[2].x.get()), f64::from(points[2].y.get())),
        ]
    }

    fn extract_backdrop_aabb(parts: &[(ChartPart, &[ChartPrimitive])]) -> Option<Aabb> {
        parts.iter().find_map(|(p, children)| {
            if *p == ChartPart::Backdrop
                && let Some(ChartPrimitive::Rect { rect, .. }) = children.first()
            {
                Some(Aabb::from_rect(*rect))
            } else {
                None
            }
        })
    }

    fn extract_label_text<'a>(parts: &'a [(ChartPart, &'a [ChartPrimitive])]) -> &'a ChartText {
        parts
            .iter()
            .find_map(|(p, children)| {
                if *p == ChartPart::Label
                    && let Some(ChartPrimitive::Text(t)) = children.first()
                {
                    Some(t)
                } else {
                    None
                }
            })
            .expect("expected ChartPart::Label")
    }

    let assert_leader_attaches_to_tip = |parts: &[(ChartPart, &[ChartPrimitive])],
                                         ctx_msg: &str| {
        let verts = extract_arrowhead_verts(parts);
        let tip = verts[2];
        let leader_end = extract_leader_end(parts);
        let dist = (leader_end.0 - tip.0).hypot(leader_end.1 - tip.1);
        assert!(
            dist < 1e-3,
            "{ctx_msg}: leader end {leader_end:?} diverged from arrowhead tip {tip:?} by {dist}pt"
        );
        // Verify z-order: Leader -> [Marker] -> [Backdrop] -> Arrowhead -> Label.
        let part_seq: Vec<ChartPart> = parts.iter().map(|(p, _)| *p).collect();
        let pos = |p: ChartPart| part_seq.iter().position(|&x| x == p);
        let i_lead = pos(ChartPart::Leader).expect("missing Leader");
        let i_arrow = pos(ChartPart::Arrowhead).expect("missing Arrowhead");
        let i_label = pos(ChartPart::Label).expect("missing Label");
        assert!(
            i_lead < i_arrow && i_arrow < i_label,
            "{ctx_msg}: bad z-order {part_seq:?}"
        );
        if let Some(i_bg) = pos(ChartPart::Backdrop) {
            assert!(
                i_lead < i_bg && i_bg < i_arrow,
                "{ctx_msg}: bad backdrop z-order {part_seq:?}"
            );
        }
        verts
    };

    // Scenario 1: Clamped N near left & right plot edges (Card & Plain) + narrow 1-char Plain card.
    for (x_pos, side_label) in [(2.0, "left_edge"), (98.0, "right_edge")] {
        for style in [CalloutStyle::Card, CalloutStyle::Plain] {
            let spec = ScatterInput {
                series: vec![ScatterSeriesInput {
                    name: "Data".to_owned(),
                    points: vec![ScatterPointInput {
                        x: 50.0,
                        y: 10.0,
                        label: None,
                    }],
                    color: None,
                    shape: None,
                }],
                x_axis_label: None,
                y_axis_label: None,
                x_value_fmt: None,
                y_value_fmt: None,
                x_lim: Some((0.0, 100.0)),
                y_lim: Some((0.0, 100.0)),
                x_domain_mode: Some(ValueDomainMode::AutoFit),
                y_domain_mode: Some(ValueDomainMode::AutoFit),
                x_scale: NumericScaleKind::Linear,
                y_scale: NumericScaleKind::Linear,
                legend_loc: Some(ChartLegendLoc::None),
                legend_ncol: None,
                chrome: crate::charts::XyChrome::default(),
                marks: vec![XyChartMark::Callout(XyCalloutMark {
                    x: x_pos,
                    y: 50.0,
                    text: "Wide Clamped Edge Callout Note".to_owned(),
                    color: Some(accent),
                    style,
                    leader_style: CalloutLeaderStyle::Straight,
                    pointer: CalloutPointer::Label,
                })],
            };
            let out = render_scatter(&spec, vp, &theme, &shaper).unwrap();
            assert!(
                out.diagnostics.is_empty(),
                "{side_label}/{style:?}: {:?}",
                out.diagnostics
            );
            let parts = collect_mark_parts(&out.scene.primitives, 0);
            let verts =
                assert_leader_attaches_to_tip(&parts, &format!("clamped_n/{side_label}/{style:?}"));
            // Downward triangle on bottom edge: tip.y > base.y.
            assert!(verts[2].1 > verts[0].1 && verts[2].1 > verts[1].1);
            let label_aabb = measure_text_aabb(extract_label_text(&parts), &theme, &shaper);
            let card_box = extract_backdrop_aabb(&parts).unwrap_or(label_aabb);
            let card_cx = 0.5 * (card_box.left + card_box.right);
            // Pointer shifted horizontally toward plot edge (away from card center) while staying inside card x bounds.
            assert!(verts[0].0 >= card_box.left - 0.01 && verts[1].0 <= card_box.right + 0.01);
            if x_pos < 50.0 {
                assert!(
                    verts[2].0 < card_cx - 10.0,
                    "left-clamped pointer must shift left"
                );
            } else {
                assert!(
                    verts[2].0 > card_cx + 10.0,
                    "right-clamped pointer must shift right"
                );
            }
        }
    }

    // Narrow 1-char Plain card (`"I"` where `content_w < 2 * half_w`) stays centered & attaches cleanly.
    let narrow_spec = ScatterInput {
        series: vec![ScatterSeriesInput {
            name: "Data".to_owned(),
            points: vec![ScatterPointInput {
                x: 50.0,
                y: 10.0,
                label: None,
            }],
            color: None,
            shape: None,
        }],
        x_axis_label: None,
        y_axis_label: None,
        x_value_fmt: None,
        y_value_fmt: None,
        x_lim: Some((0.0, 100.0)),
        y_lim: Some((0.0, 100.0)),
        x_domain_mode: Some(ValueDomainMode::AutoFit),
        y_domain_mode: Some(ValueDomainMode::AutoFit),
        x_scale: NumericScaleKind::Linear,
        y_scale: NumericScaleKind::Linear,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        chrome: crate::charts::XyChrome::default(),
        marks: vec![XyChartMark::Callout(XyCalloutMark {
            x: 50.0,
            y: 50.0,
            text: "I".to_owned(),
            color: Some(accent),
            style: CalloutStyle::Plain,
            leader_style: CalloutLeaderStyle::Straight,
            pointer: CalloutPointer::Label,
        })],
    };
    let narrow_out = render_scatter(&narrow_spec, vp, &theme, &shaper).unwrap();
    assert!(
        narrow_out.diagnostics.is_empty(),
        "{:?}",
        narrow_out.diagnostics
    );
    let narrow_parts = collect_mark_parts(&narrow_out.scene.primitives, 0);
    let narrow_verts = assert_leader_attaches_to_tip(&narrow_parts, "narrow_plain");
    let narrow_lbl = extract_label_text(&narrow_parts);
    assert!((narrow_verts[2].0 - f64::from(narrow_lbl.position.x.get())).abs() < 0.05);

    // Scenario 2: Force callouts into S, E (including vertically clamped near top), W (near top/right),
    // and diagonal NE/NW/SE/SW placements across Card/Plain and Straight/Curved styles.
    let render_xy_case = |x: f64,
                          y: f64,
                          text: &str,
                          style: CalloutStyle,
                          leader_style: CalloutLeaderStyle,
                          blockers: Vec<ScatterPointInput>| {
        let mut pts = vec![ScatterPointInput {
            x: 50.0,
            y: 50.0,
            label: None,
        }];
        pts.extend(blockers);
        let spec = ScatterInput {
            series: vec![ScatterSeriesInput {
                name: "S".to_owned(),
                points: pts,
                color: None,
                shape: None,
            }],
            x_axis_label: None,
            y_axis_label: None,
            x_value_fmt: None,
            y_value_fmt: None,
            x_lim: Some((0.0, 100.0)),
            y_lim: Some((0.0, 100.0)),
            x_domain_mode: Some(ValueDomainMode::AutoFit),
            y_domain_mode: Some(ValueDomainMode::AutoFit),
            x_scale: NumericScaleKind::Linear,
            y_scale: NumericScaleKind::Linear,
            legend_loc: Some(ChartLegendLoc::None),
            legend_ncol: None,
            chrome: crate::charts::XyChrome::default(),
            marks: vec![XyChartMark::Callout(XyCalloutMark {
                x,
                y,
                text: text.to_owned(),
                color: Some(accent),
                style,
                leader_style,
                pointer: CalloutPointer::Label,
            })],
        };
        render_scatter(&spec, vp, &theme, &shaper).unwrap()
    };

    // Helper: points dense along a grid rectangle to block specific directions.
    let blocker_grid = |xs: &[f64], ys: &[f64]| -> Vec<ScatterPointInput> {
        let mut out = Vec::new();
        for &bx in xs {
            for &by in ys {
                out.push(ScatterPointInput {
                    x: bx,
                    y: by,
                    label: None,
                });
            }
        }
        out
    };

    // (a) Forced `E` (anchor near top-left edge -> N/NE/NW overflow top, W overflows left -> E chosen
    //     and vertically clamped!).
    for style in [CalloutStyle::Card, CalloutStyle::Plain] {
        for leader_style in [CalloutLeaderStyle::Straight, CalloutLeaderStyle::Curved] {
            let out = render_xy_case(2.0, 99.0, "East", style, leader_style, Vec::new());
            assert!(
                out.diagnostics.is_empty(),
                "E/{style:?}/{leader_style:?}: {:?}",
                out.diagnostics
            );
            let parts = collect_mark_parts(&out.scene.primitives, 0);
            let verts =
                assert_leader_attaches_to_tip(&parts, &format!("E/{style:?}/{leader_style:?}"));
            let card_box = extract_backdrop_aabb(&parts)
                .unwrap_or_else(|| measure_text_aabb(extract_label_text(&parts), &theme, &shaper));
            let card_cy = 0.5 * (card_box.top + card_box.bottom);
            // Left-pointing triangle on left edge of content_box: tip.x < base.x < card_box.left.
            assert!(
                verts[2].0 < verts[0].0 && verts[0].0 < card_box.left + 0.05,
                "E/{style:?}/{leader_style:?}: expected left-pointing triangle on left of {card_box:?}, got {verts:?}"
            );
            // Vertically clamped near top edge: base stays within card vertical bounds and tip shifts upward toward ay.
            assert!(
                verts[0].1 >= card_box.top - 0.01
                    && verts[0].1 <= card_box.bottom + 0.01
                    && verts[1].1 >= card_box.top - 0.01
                    && verts[1].1 <= card_box.bottom + 0.01,
                "E/{style:?}/{leader_style:?}: pointer base y ({}, {}) outside card y bounds [{}, {}]",
                verts[0].1,
                verts[1].1,
                card_box.top,
                card_box.bottom
            );
            assert!(
                verts[2].1 < card_cy,
                "E/{style:?}/{leader_style:?}: vertically clamped tip.y ({}) must shift above card center ({card_cy})",
                verts[2].1
            );
        }
    }

    // (b) Forced `W` (anchor near top-right edge -> N/NE/NW overflow top, E overflows right -> W chosen
    //     and vertically clamped!).
    for style in [CalloutStyle::Card, CalloutStyle::Plain] {
        for leader_style in [CalloutLeaderStyle::Straight, CalloutLeaderStyle::Curved] {
            let out = render_xy_case(98.0, 99.0, "West", style, leader_style, Vec::new());
            assert!(
                out.diagnostics.is_empty(),
                "W/{style:?}/{leader_style:?}: {:?}",
                out.diagnostics
            );
            let parts = collect_mark_parts(&out.scene.primitives, 0);
            let verts =
                assert_leader_attaches_to_tip(&parts, &format!("W/{style:?}/{leader_style:?}"));
            let card_box = extract_backdrop_aabb(&parts)
                .unwrap_or_else(|| measure_text_aabb(extract_label_text(&parts), &theme, &shaper));
            let card_cy = 0.5 * (card_box.top + card_box.bottom);
            // Right-pointing triangle on right edge of content_box: tip.x > base.x > card_box.right.
            assert!(
                verts[2].0 > verts[0].0 && verts[0].0 > card_box.right - 0.05,
                "W/{style:?}/{leader_style:?}: expected right-pointing triangle on right of {card_box:?}, got {verts:?}"
            );
            // Vertically clamped near top edge: base stays within card vertical bounds and tip shifts upward toward ay.
            assert!(
                verts[0].1 >= card_box.top - 0.01
                    && verts[0].1 <= card_box.bottom + 0.01
                    && verts[1].1 >= card_box.top - 0.01
                    && verts[1].1 <= card_box.bottom + 0.01,
                "W/{style:?}/{leader_style:?}: pointer base y ({}, {}) outside card y bounds [{}, {}]",
                verts[0].1,
                verts[1].1,
                card_box.top,
                card_box.bottom
            );
            assert!(
                verts[2].1 < card_cy,
                "W/{style:?}/{leader_style:?}: vertically clamped tip.y ({}) must shift above card center ({card_cy})",
                verts[2].1
            );
        }
    }

    // (c) Forced `S` (anchor at top center with E and W blocked -> S chosen!).
    let s_blockers = blocker_grid(&[20.0, 30.0, 40.0, 60.0, 70.0, 80.0], &[90.0, 95.0, 99.0]);
    for style in [CalloutStyle::Card, CalloutStyle::Plain] {
        for leader_style in [CalloutLeaderStyle::Straight, CalloutLeaderStyle::Curved] {
            let out = render_xy_case(50.0, 99.0, "South", style, leader_style, s_blockers.clone());
            assert!(
                out.diagnostics.is_empty(),
                "S/{style:?}/{leader_style:?}: {:?}",
                out.diagnostics
            );
            let parts = collect_mark_parts(&out.scene.primitives, 0);
            let verts =
                assert_leader_attaches_to_tip(&parts, &format!("S/{style:?}/{leader_style:?}"));
            let card_box = extract_backdrop_aabb(&parts)
                .unwrap_or_else(|| measure_text_aabb(extract_label_text(&parts), &theme, &shaper));
            // Upward triangle on top edge of content_box: tip.y < base.y < card_box.top.
            assert!(
                verts[2].1 < verts[0].1 && verts[0].1 < card_box.top + 0.05,
                "S/{style:?}/{leader_style:?}: expected up-pointing triangle above {card_box:?}, got {verts:?}"
            );
        }
    }

    // (d) Forced diagonal `NE` (block directly above N at x=50 so NE wins at tier 0).
    let ne_blockers = blocker_grid(&[50.0], &[58.0, 63.0, 68.0]);
    for leader_style in [CalloutLeaderStyle::Straight, CalloutLeaderStyle::Curved] {
        let out = render_xy_case(
            50.0,
            50.0,
            "NE",
            CalloutStyle::Card,
            leader_style,
            ne_blockers.clone(),
        );
        assert!(
            out.diagnostics.is_empty(),
            "NE/{leader_style:?}: {:?}",
            out.diagnostics
        );
        let parts = collect_mark_parts(&out.scene.primitives, 0);
        let verts = assert_leader_attaches_to_tip(&parts, &format!("NE/{leader_style:?}"));
        let card_box = extract_backdrop_aabb(&parts).expect("Card backdrop");
        // NE sits strictly right of anchor (x > plot_mid) and above, with downward bottom pointer
        // clamped left toward ax.
        let card_cx = 0.5 * (card_box.left + card_box.right);
        assert!(verts[2].1 > verts[0].1 && verts[0].1 > card_box.bottom - 0.05);
        assert!(
            verts[0].0 >= card_box.left - 0.01
                && verts[0].0 <= card_box.right + 0.01
                && verts[1].0 >= card_box.left - 0.01
                && verts[1].0 <= card_box.right + 0.01
        );
        assert!(
            verts[2].0 < card_cx,
            "NE/{leader_style:?}: expected pointer tip.x ({}) < card_cx ({card_cx})",
            verts[2].0
        );
        assert!(
            card_box.left
                > f64::from(out.scene.plot_box.x().get())
                    + 0.5 * f64::from(out.scene.plot_box.width().get())
        );
    }

    // (e) Forced diagonal `NW` (block N and NE so NW wins at tier 0).
    let nw_blockers = [
        blocker_grid(&[50.0], &[58.0, 63.0, 68.0]),
        blocker_grid(&[55.0, 60.0], &[58.0, 63.0, 68.0]),
    ]
    .concat();
    for leader_style in [CalloutLeaderStyle::Straight, CalloutLeaderStyle::Curved] {
        let out = render_xy_case(
            50.0,
            50.0,
            "NW",
            CalloutStyle::Card,
            leader_style,
            nw_blockers.clone(),
        );
        assert!(
            out.diagnostics.is_empty(),
            "NW/{leader_style:?}: {:?}",
            out.diagnostics
        );
        let parts = collect_mark_parts(&out.scene.primitives, 0);
        let verts = assert_leader_attaches_to_tip(&parts, &format!("NW/{leader_style:?}"));
        let card_box = extract_backdrop_aabb(&parts).expect("Card backdrop");
        // NW sits strictly left of anchor and above, with downward bottom pointer clamped right toward ax.
        let card_cx = 0.5 * (card_box.left + card_box.right);
        assert!(verts[2].1 > verts[0].1 && verts[0].1 > card_box.bottom - 0.05);
        assert!(
            verts[0].0 >= card_box.left - 0.01
                && verts[0].0 <= card_box.right + 0.01
                && verts[1].0 >= card_box.left - 0.01
                && verts[1].0 <= card_box.right + 0.01
        );
        assert!(
            verts[2].0 > card_cx,
            "NW/{leader_style:?}: expected pointer tip.x ({}) > card_cx ({card_cx})",
            verts[2].0
        );
        assert!(
            card_box.right
                < f64::from(out.scene.plot_box.x().get())
                    + 0.5 * f64::from(out.scene.plot_box.width().get())
        );
    }

    // (f) Forced diagonal `SE` (top edge + E + W blocked, leaving SE clear!).
    let se_blockers = [
        blocker_grid(&[20.0, 30.0, 40.0, 60.0, 70.0, 80.0], &[90.0, 95.0, 99.0]),
        blocker_grid(&[50.0], &[75.0, 82.0, 88.0]),
    ]
    .concat();
    for leader_style in [CalloutLeaderStyle::Straight, CalloutLeaderStyle::Curved] {
        let out = render_xy_case(
            50.0,
            99.0,
            "SE",
            CalloutStyle::Card,
            leader_style,
            se_blockers.clone(),
        );
        assert!(
            out.diagnostics.is_empty(),
            "SE/{leader_style:?}: {:?}",
            out.diagnostics
        );
        let parts = collect_mark_parts(&out.scene.primitives, 0);
        let verts = assert_leader_attaches_to_tip(&parts, &format!("SE/{leader_style:?}"));
        let card_box = extract_backdrop_aabb(&parts).expect("Card backdrop");
        // SE sits below & right of anchor, so pointer is upward on top edge clamped left toward ax.
        let card_cx = 0.5 * (card_box.left + card_box.right);
        assert!(verts[2].1 < verts[0].1 && verts[0].1 < card_box.top + 0.05);
        assert!(
            verts[0].0 >= card_box.left - 0.01
                && verts[0].0 <= card_box.right + 0.01
                && verts[1].0 >= card_box.left - 0.01
                && verts[1].0 <= card_box.right + 0.01
        );
        assert!(
            verts[2].0 < card_cx,
            "SE/{leader_style:?}: expected pointer tip.x ({}) < card_cx ({card_cx})",
            verts[2].0
        );
        assert!(
            card_box.left
                > f64::from(out.scene.plot_box.x().get())
                    + 0.5 * f64::from(out.scene.plot_box.width().get())
        );
    }

    // (g) Forced diagonal `SW` (top edge + E + W + SE blocked, leaving SW clear!).
    let sw_blockers = [
        blocker_grid(&[20.0, 30.0, 40.0, 60.0, 70.0, 80.0], &[90.0, 95.0, 99.0]),
        blocker_grid(&[50.0, 55.0, 60.0], &[75.0, 82.0, 88.0]),
    ]
    .concat();
    for leader_style in [CalloutLeaderStyle::Straight, CalloutLeaderStyle::Curved] {
        let out = render_xy_case(
            50.0,
            99.0,
            "SW",
            CalloutStyle::Card,
            leader_style,
            sw_blockers.clone(),
        );
        assert!(
            out.diagnostics.is_empty(),
            "SW/{leader_style:?}: {:?}",
            out.diagnostics
        );
        let parts = collect_mark_parts(&out.scene.primitives, 0);
        let verts = assert_leader_attaches_to_tip(&parts, &format!("SW/{leader_style:?}"));
        let card_box = extract_backdrop_aabb(&parts).expect("Card backdrop");
        // SW sits below & left of anchor, so pointer is upward on top edge clamped right toward ax.
        let card_cx = 0.5 * (card_box.left + card_box.right);
        assert!(verts[2].1 < verts[0].1 && verts[0].1 < card_box.top + 0.05);
        assert!(
            verts[0].0 >= card_box.left - 0.01
                && verts[0].0 <= card_box.right + 0.01
                && verts[1].0 >= card_box.left - 0.01
                && verts[1].0 <= card_box.right + 0.01
        );
        assert!(
            verts[2].0 > card_cx,
            "SW/{leader_style:?}: expected pointer tip.x ({}) > card_cx ({card_cx})",
            verts[2].0
        );
        assert!(
            card_box.right
                < f64::from(out.scene.plot_box.x().get())
                    + 0.5 * f64::from(out.scene.plot_box.width().get())
        );
    }
}
