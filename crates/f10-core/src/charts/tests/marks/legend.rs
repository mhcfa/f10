use super::super::{bundled_latin_fonts, clipped_children_for_plot, pt, rgb, sample_theme};
use crate::charts::marks::Aabb;
use crate::charts::{
    CalloutMark, ChartLegendLoc, ChartMark, ChartPrimitive, ChartViewport, EndLabelMode,
    HorizontalBarsInput, LineGapMode, LineSeriesInput, MultiScenarioLinesInput, ReferenceLineMark,
    SeriesMarker, TimelineBarsInput, render_horizontal_bars, render_multi_scenario_lines,
    render_timeline_bars,
};
use crate::spec::StrokeStyle;
use crate::text::TextShaper;

#[test]
fn c05_scenario_7_mark_legend_placement_swatches_and_all_eight_preset_defaults() {
    use super::super::measure_chart_text_aabb;
    use crate::charts::marks::scale_rgba_alpha;
    use crate::charts::{
        BandMark, BandSpan, BarSeriesInput, ChartMarkerShape, DEFAULT_POINT_MARKER_SHAPE,
        FootballFieldInput, FootballFieldMode, FootballFieldRangeInput, GroupedBarsInput,
        GroupedHorizontalBarsInput, LegendEntry, LegendSwatch, MarkLabelPlacement, PointMarkerMark,
        StackedTimelineBarsInput, VarianceBridgeInput, VarianceBridgeStepInput,
        collect_mark_legend_entries, render_football_field, render_grouped_bars,
        render_grouped_horizontal_bars, render_stacked_timeline_bars, render_variance_bridge,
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
                    stroke: crate::charts::LegendLineStroke::Fixed(
                        crate::charts::marks::REF_LINE_WIDTH_REGULAR,
                    ),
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
                    stroke: crate::charts::LegendLineStroke::Fixed(
                        crate::charts::marks::REF_LINE_WIDTH_REGULAR,
                    ),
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
        ChartPrimitive::iter_leaves(prims)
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
        style: crate::spec::BarStyle::Bar,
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
        value_label_mode: crate::charts::ValueLabelMode::None,
        value_labels: None,
        category_tick_step: None,
        legend_loc: None,
        legend_ncol: None,
        marks: three_marks.clone(),
        chrome: crate::charts::CartesianChrome::default(),
        highlights: Vec::new(),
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
                color: None,
                value_label: None,
            },
            VarianceBridgeStepInput {
                label: "Gain".to_owned(),
                kind: BridgeStepKind::Delta,
                value: 25.0,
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
        value_fmt: None,
        y_lim: None,
        value_label_mode: crate::charts::ValueLabelMode::None,
        category_tick_step: None,
        legend_loc: None,
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::CartesianChrome::default(),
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
        interpolation: crate::spec::LineInterpolation::Linear,
        categories: vec!["Y1".to_owned(), "Y2".to_owned()],
        series: vec![
            LineSeriesInput {
                name: "Bull".to_owned(),
                values: vec![Some(80.0), Some(100.0)],
                color: None,
                line_style: None,
                marker: SeriesMarker::Auto,
                emphasis: crate::spec::SeriesEmphasis::Secondary,
                marker_placement: None,
            },
            LineSeriesInput {
                name: "Base".to_owned(),
                values: vec![Some(75.0), Some(98.0)],
                color: None,
                line_style: None,
                marker: SeriesMarker::Auto,
                emphasis: crate::spec::SeriesEmphasis::Secondary,
                marker_placement: None,
            },
        ],
        forecast_start: None,
        axis_label: None,
        value_fmt: None,
        y_lim: Some((0.0, 100.0)),
        domain_mode: None,
        gap_mode: LineGapMode::Break,
        end_labels: EndLabelMode::NameAndValue,
        category_tick_step: None,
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
        chrome: crate::charts::CartesianChrome::default(),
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
        .iter_leaves()
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "Consensus" => Some(Aabb::from_rect(
                measure_chart_text_aabb(&shaper, &theme.font_families, t),
            )),
            _ => None,
        })
        .unwrap();
    let bull_end_box = msl_auto
        .scene
        .iter_leaves()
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
        value_labels: None,
    }];
    let stb_out = render_stacked_timeline_bars(
        &StackedTimelineBarsInput {
            end_labels: crate::spec::EndLabelMode::None,
            categories: vec!["A".to_owned(), "B".to_owned()],
            series: bar_series.clone(),
            forecast_start: None,
            axis_label: None,
            value_fmt: None,
            y_lim: Some((0.0, 100.0)),
            show_totals: false,
            segment_labels: crate::spec::SegmentLabelMode::None,
            category_tick_step: None,
            legend_loc: None,
            legend_ncol: None,
            marks: single_mark.clone(),
            chrome: crate::charts::CartesianChrome::default(),
            total_labels: None,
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
            value_label_mode: crate::charts::ValueLabelMode::None,
            category_tick_step: None,
            legend_loc: Some(ChartLegendLoc::UpperRight),
            legend_ncol: None,
            marks: single_mark.clone(),
            chrome: crate::charts::CartesianChrome::default(),
        },
        vp,
        &theme,
        &shaper,
    )
    .unwrap();
    assert!(text_contents(&gb_out.scene.primitives).contains(&"Ref Entry".to_owned()));

    let hb_out = render_horizontal_bars(
        &HorizontalBarsInput {
            style: crate::spec::BarStyle::Bar,
            categories: vec!["A".to_owned(), "B".to_owned()],
            values: vec![20.0, 40.0],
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
            legend_loc: None,
            legend_ncol: None,
            marks: single_mark.clone(),
            chrome: crate::charts::CartesianChrome::default(),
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
            value_label_mode: crate::charts::ValueLabelMode::None,
            legend_loc: None,
            legend_ncol: None,
            marks: single_mark.clone(),
            chrome: crate::charts::CartesianChrome::default(),
        },
        vp,
        &theme,
        &shaper,
    )
    .unwrap();
    assert!(text_contents(&ghb_out.scene.primitives).contains(&"Ref Entry".to_owned()));

    let ff_out = render_football_field(
        &FootballFieldInput {
            style: crate::spec::FootballFieldStyle::Bar,
            mode: FootballFieldMode::Uniform {
                ranges: vec![FootballFieldRangeInput {
                    label: "DCF".to_owned(),
                    low: 20.0,
                    high: 60.0,
                    midpoint: None,
                    color: None,
                }],
                bar_color: None,
                range_label: Some("Range".to_owned()),
            },
            midpoint_color: None,
            midpoint_label: None,
            axis_label: None,
            value_fmt: None,
            x_lim: Some((0.0, 100.0)),
            domain_mode: None,
            show_values: false,
            legend_loc: None,
            legend_ncol: None,
            marks: single_mark,
            chrome: crate::charts::CartesianChrome::default(),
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
        interpolation: crate::spec::LineInterpolation::Linear,
        categories: vec!["A".to_owned(), "B".to_owned(), "C".to_owned()],
        series: vec![LineSeriesInput {
            name: "S".to_owned(),
            values: vec![Some(20.0), Some(40.0), Some(30.0)],
            color: Some(rgb(90, 90, 90)),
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
    assert!(
        crate::charts::tests::iter_unclipped_leaves(&out.scene.primitives).any(|p| matches!(
            p,
            ChartPrimitive::Rect { stroke: Some(s), .. } if s.color == theme.series[0]
        ))
    );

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
fn custom_theme_line_widths_update_series_swatches_without_altering_ref_line_or_dumbbell_swatches()
{
    use crate::charts::{
        CartesianChrome, CategoryLineMark, CategoryLinePosition, FootballFieldInput,
        FootballFieldMode, FootballFieldRangeInput, FootballFieldStyle, LineSeriesInput,
        MultiScenarioLinesInput, render_football_field, render_multi_scenario_lines,
    };
    use crate::spec::{
        EndLabelMode, LineGapMode, LineInterpolation, MarkLabelPlacement, SeriesEmphasis,
        SeriesMarker,
    };

    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let default_theme = sample_theme();
    let mut custom_theme = sample_theme();
    custom_theme.line_widths.regular.secondary = pt(2.8);

    let vp = ChartViewport::new(pt(460.0), pt(240.0)).unwrap();

    // 1. Series line chart with referenceLine + categoryLine marks in legend:
    //    series swatch tracks `regular.secondary` (1.4 -> 2.8pt), while reference/category marks
    //    stay fixed at `REF_LINE_WIDTH_REGULAR` (1.0pt).
    let line_spec = MultiScenarioLinesInput {
        categories: ["Q1", "Q2", "Q3"].into_iter().map(str::to_owned).collect(),
        series: vec![LineSeriesInput {
            name: "Series".to_owned(),
            values: vec![Some(30.0), Some(50.0), Some(70.0)],
            color: Some(rgb(30, 58, 138)),
            line_style: None,
            marker: SeriesMarker::None,
            emphasis: SeriesEmphasis::Secondary,
            marker_placement: None,
        }],
        forecast_start: None,
        axis_label: None,
        value_fmt: None,
        y_lim: Some((0.0, 100.0)),
        domain_mode: None,
        gap_mode: LineGapMode::Break,
        interpolation: LineInterpolation::Linear,
        end_labels: EndLabelMode::None,
        category_tick_step: None,
        legend_loc: Some(ChartLegendLoc::Top),
        legend_ncol: None,
        chrome: CartesianChrome::default(),
        marks: vec![
            ChartMark::ReferenceLine(ReferenceLineMark {
                value: 60.0,
                label: Some("Target".to_owned()),
                label_placement: Some(MarkLabelPlacement::Legend),
                color: Some(rgb(220, 38, 38)),
                line_style: Some(StrokeStyle::Dashed),
            }),
            ChartMark::CategoryLine(CategoryLineMark {
                category_index: 1,
                position: CategoryLinePosition::Center,
                label: Some("Event".to_owned()),
                label_placement: Some(MarkLabelPlacement::Legend),
                color: Some(rgb(16, 185, 129)),
                line_style: Some(StrokeStyle::Dotted),
            }),
        ],
    };

    let extract_top_line_swatches = |scene: &crate::charts::ChartScene| -> Vec<f32> {
        crate::charts::tests::iter_unclipped_leaves(&scene.primitives)
            .filter_map(|p| match p {
                ChartPrimitive::Line { start, end, stroke }
                    if start.y == end.y
                        && start.y.get() < scene.plot_box.y().get()
                        && (end.x.get() - start.x.get() - 16.0).abs() < 1e-2 =>
                {
                    Some(stroke.width.get())
                }
                _ => None,
            })
            .collect()
    };

    let line_default =
        render_multi_scenario_lines(&line_spec, vp, &default_theme, &shaper).unwrap();
    let line_custom = render_multi_scenario_lines(&line_spec, vp, &custom_theme, &shaper).unwrap();
    assert_eq!(
        extract_top_line_swatches(&line_default.scene),
        vec![1.4, 1.0, 1.0]
    );
    assert_eq!(
        extract_top_line_swatches(&line_custom.scene),
        vec![2.8, 1.0, 1.0]
    );

    // 2. FootballFieldStyle::Dumbbell range legend swatch stays fixed at 1.5pt even when
    //    `theme.line_widths.regular.secondary` is customized to 2.8pt.
    let dumbbell_spec = FootballFieldInput {
        style: FootballFieldStyle::Dumbbell,
        mode: FootballFieldMode::Uniform {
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
                    high: 130.0,
                    midpoint: None,
                    color: None,
                },
            ],
            bar_color: None,
            range_label: Some("Range".to_owned()),
        },
        midpoint_color: None,
        midpoint_label: None,
        axis_label: None,
        value_fmt: None,
        x_lim: Some((60.0, 140.0)),
        domain_mode: None,
        show_values: true,
        legend_loc: Some(ChartLegendLoc::Top),
        legend_ncol: None,
        chrome: CartesianChrome::default(),
        marks: Vec::new(),
    };
    let ff_default = render_football_field(&dumbbell_spec, vp, &default_theme, &shaper).unwrap();
    let ff_custom = render_football_field(&dumbbell_spec, vp, &custom_theme, &shaper).unwrap();
    assert_eq!(extract_top_line_swatches(&ff_default.scene), vec![1.5]);
    assert_eq!(extract_top_line_swatches(&ff_custom.scene), vec![1.5]);
}
