use super::super::{bundled_latin_fonts, measure_chart_text_aabb, pt, rgb, sample_theme};
use crate::charts::marks::{
    Aabb, AxisLimitKind, SeriesObstacles, finalize_overlay_marks_and_collisions, validate_marks,
};
use crate::charts::theme::{contrast_ratio_over_bg, resolve_legible_label_color};
use crate::charts::{
    BandMark, BandSpan, BarSeriesInput, CalloutMark, CartesianFrameSpec, ChartClipState,
    ChartError, ChartLegendLoc, ChartMark, ChartMarkerShape, ChartOrientation, ChartPrimitive,
    ChartTextAnchor, ChartTextBaseline, ChartViewport, EndLabelMode, FootballFieldInput,
    FootballFieldMode, FootballFieldRangeInput, GroupedBarsInput, GroupedHorizontalBarsInput,
    GrowthArrowMark, HorizontalBarsInput, LegendSwatch, LineGapMode, LineOverlayAxis,
    LineOverlayMark, LineSeriesInput, MultiScenarioLinesInput, PathCommand, PointMarkerMark,
    ReferenceLineMark, SecondaryValueAxisSpec, SeriesMarker, StackedTimelineBarsInput,
    TimelineBarsInput, ValueDomainMode, VarianceBridgeInput, VarianceBridgeStepInput,
    collect_mark_domain_values, collect_mark_legend_entries, extract_secondary_axis_spec,
    render_cartesian_frame_with, render_football_field, render_grouped_bars,
    render_grouped_horizontal_bars, render_horizontal_bars, render_multi_scenario_lines,
    render_stacked_timeline_bars, render_timeline_bars, render_variance_bridge,
};
use crate::diagnostic::{DiagnosticCode, Severity};
use crate::format::ValueFormatSpec;
use crate::geometry::Pt;
use crate::spec::{BridgeStepKind, StrokeStyle};
use crate::text::TextShaper;

fn primary_overlay(values: Vec<Option<f64>>) -> LineOverlayMark {
    LineOverlayMark {
        interpolation: crate::spec::LineInterpolation::Linear,
        values,
        axis: LineOverlayAxis::Primary,
        label: None,
        color: None,
        line_style: None,
        marker: SeriesMarker::Auto,
        show_values: false,
        emphasis: crate::spec::SeriesEmphasis::Secondary,
        marker_placement: None,
    }
}

fn secondary_overlay(
    values: Vec<Option<f64>>,
    axis_label: Option<&str>,
    value_fmt: Option<&str>,
    y_lim: Option<(f64, f64)>,
) -> LineOverlayMark {
    LineOverlayMark {
        interpolation: crate::spec::LineInterpolation::Linear,
        values,
        axis: LineOverlayAxis::Secondary {
            axis_label: axis_label.map(str::to_owned),
            value_fmt: value_fmt.map(|f| ValueFormatSpec::parse(f).unwrap()),
            y_lim,
            domain_mode: None,
        },
        label: None,
        color: None,
        line_style: None,
        marker: SeriesMarker::Auto,
        show_values: false,
        emphasis: crate::spec::SeriesEmphasis::Secondary,
        marker_placement: None,
    }
}

fn clipped_children(primitives: &[ChartPrimitive]) -> Vec<&ChartPrimitive> {
    primitives
        .iter()
        .find_map(|p| match p {
            ChartPrimitive::ClipRect { children, .. } => {
                Some(ChartPrimitive::iter_leaves(children).collect())
            }
            _ => None,
        })
        .expect("expected ClipRect in ChartScene primitives")
}

#[test]
fn c07_scenario_3_direct_api_multi_scenario_lines_end_labels_and_legends() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(460.0), pt(260.0)).unwrap();

    let mut sec = secondary_overlay(
        vec![Some(0.20), Some(0.24), Some(0.29)],
        Some("Margin (%)"),
        Some("{:.0%}"),
        None,
    );
    sec.label = Some("EBITDA Margin".to_owned());

    // Direct API rejects secondary lineOverlay when end_labels != None.
    for mode in [EndLabelMode::NameAndValue, EndLabelMode::Name] {
        let input = MultiScenarioLinesInput {
            interpolation: crate::spec::LineInterpolation::Linear,
            categories: ["Q1", "Q2", "Q3"].into_iter().map(str::to_owned).collect(),
            series: vec![LineSeriesInput {
                name: "Base".to_owned(),
                values: vec![Some(100.0), Some(115.0), Some(130.0)],
                color: None,
                line_style: None,
                marker: SeriesMarker::Auto,
                emphasis: crate::spec::SeriesEmphasis::Secondary,
                marker_placement: None,
            }],
            forecast_start: None,
            axis_label: Some("Revenue ($M)".to_owned()),
            value_fmt: Some(ValueFormatSpec::parse("${:.0f}M").unwrap()),
            y_lim: None,
            domain_mode: None,
            gap_mode: LineGapMode::Break,
            end_labels: mode,
            category_tick_step: None,
            legend_loc: None,
            legend_ncol: None,
            marks: vec![ChartMark::LineOverlay(sec.clone())],
            chrome: crate::charts::CartesianChrome::default(),
        };
        assert!(matches!(
            render_multi_scenario_lines(&input, vp, &theme, &shaper),
            Err(ChartError::InvalidInput {
                field: "end_labels",
                ..
            })
        ));
    }

    // With end_labels == None, compiles cleanly with left+right axes and top legend [Base, EBITDA Margin].
    let valid_sec = MultiScenarioLinesInput {
        interpolation: crate::spec::LineInterpolation::Linear,
        categories: ["Q1", "Q2", "Q3"].into_iter().map(str::to_owned).collect(),
        series: vec![LineSeriesInput {
            name: "Base".to_owned(),
            values: vec![Some(100.0), Some(115.0), Some(130.0)],
            color: None,
            line_style: None,
            marker: SeriesMarker::Auto,
            emphasis: crate::spec::SeriesEmphasis::Secondary,
            marker_placement: None,
        }],
        forecast_start: None,
        axis_label: Some("Revenue ($M)".to_owned()),
        value_fmt: Some(ValueFormatSpec::parse("${:.0f}M").unwrap()),
        y_lim: None,
        domain_mode: None,
        gap_mode: LineGapMode::Break,
        end_labels: EndLabelMode::None,
        category_tick_step: None,
        legend_loc: None,
        legend_ncol: None,
        marks: vec![ChartMark::LineOverlay(sec)],
        chrome: crate::charts::CartesianChrome::default(),
    };
    let out_sec = render_multi_scenario_lines(&valid_sec, vp, &theme, &shaper).unwrap();
    assert!(out_sec.diagnostics.is_empty(), "{:?}", out_sec.diagnostics);
    let legend_texts: Vec<&str> = out_sec
        .scene
        .iter_leaves()
        .filter_map(|p| match p {
            ChartPrimitive::Text(t)
                if t.position.y < out_sec.scene.plot_box.y()
                    && (t.content == "Base" || t.content == "EBITDA Margin") =>
            {
                Some(t.content.as_str())
            }
            _ => None,
        })
        .collect();
    assert_eq!(legend_texts, vec!["Base", "EBITDA Margin"]);
    assert!(
        out_sec
            .scene
            .iter_leaves()
            .any(|p| matches!(p, ChartPrimitive::Text(t) if t.content == "Margin (%)"))
    );

    // Primary lineOverlay with default end_labels succeeds with right-edge end label + marks-only Top legend.
    let mut prim = primary_overlay(vec![Some(95.0), Some(110.0), Some(125.0)]);
    prim.label = Some("Consensus".to_owned());
    let valid_prim = MultiScenarioLinesInput {
        interpolation: crate::spec::LineInterpolation::Linear,
        categories: ["Q1", "Q2", "Q3"].into_iter().map(str::to_owned).collect(),
        series: vec![LineSeriesInput {
            name: "Base".to_owned(),
            values: vec![Some(100.0), Some(115.0), Some(130.0)],
            color: None,
            line_style: None,
            marker: SeriesMarker::Auto,
            emphasis: crate::spec::SeriesEmphasis::Secondary,
            marker_placement: None,
        }],
        forecast_start: None,
        axis_label: Some("Revenue ($M)".to_owned()),
        value_fmt: Some(ValueFormatSpec::parse("${:.0f}M").unwrap()),
        y_lim: None,
        domain_mode: None,
        gap_mode: LineGapMode::Break,
        end_labels: EndLabelMode::NameAndValue,
        category_tick_step: None,
        legend_loc: None,
        legend_ncol: None,
        marks: vec![ChartMark::LineOverlay(prim)],
        chrome: crate::charts::CartesianChrome::default(),
    };
    let out_prim = render_multi_scenario_lines(&valid_prim, vp, &theme, &shaper).unwrap();
    assert!(
        out_prim.diagnostics.is_empty(),
        "{:?}",
        out_prim.diagnostics
    );
    assert!(
        out_prim
            .scene
            .iter_leaves()
            .any(|p| matches!(p, ChartPrimitive::Text(t) if t.content == "Base $130M"))
    );
    let top_texts: Vec<&str> = out_prim
        .scene
        .iter_leaves()
        .filter_map(|p| match p {
            ChartPrimitive::Text(t)
                if t.position.y < out_prim.scene.plot_box.y()
                    && (t.content == "Base" || t.content == "Consensus") =>
            {
                Some(t.content.as_str())
            }
            _ => None,
        })
        .collect();
    assert_eq!(top_texts, vec!["Consensus"]);
}

#[test]
fn c07_scenario_5_direct_api_horizontal_rejection_and_missing_secondary_scale_guard() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(400.0), pt(240.0)).unwrap();

    for mark in [
        ChartMark::LineOverlay(primary_overlay(vec![Some(10.0), Some(20.0)])),
        ChartMark::LineOverlay(secondary_overlay(
            vec![Some(0.2), Some(0.3)],
            None,
            None,
            None,
        )),
    ] {
        assert!(matches!(
            validate_marks(
                std::slice::from_ref(&mark),
                2,
                ChartOrientation::Horizontal,
                None,
            ),
            Err(ChartError::InvalidInput { field: "marks", .. })
        ));

        let hb = HorizontalBarsInput {
            style: crate::spec::BarStyle::Bar,
            categories: vec!["A".to_owned(), "B".to_owned()],
            values: vec![10.0, 20.0],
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
            x_lim: None,
            value_label_mode: crate::charts::ValueLabelMode::Outside,
            value_labels: None,
            legend_loc: None,
            legend_ncol: None,
            marks: vec![mark.clone()],
            chrome: crate::charts::CartesianChrome::default(),
        };
        assert!(matches!(
            render_horizontal_bars(&hb, vp, &theme, &shaper),
            Err(ChartError::InvalidInput { field: "marks", .. })
        ));

        let ghb = GroupedHorizontalBarsInput {
            categories: vec!["A".to_owned(), "B".to_owned()],
            series: vec![BarSeriesInput {
                name: "S1".to_owned(),
                values: vec![10.0, 20.0],
                color: None,
                value_labels: None,
            }],
            axis_label: None,
            value_fmt: None,
            x_lim: None,
            value_label_mode: crate::charts::ValueLabelMode::Outside,
            legend_loc: None,
            legend_ncol: None,
            marks: vec![mark.clone()],
            chrome: crate::charts::CartesianChrome::default(),
        };
        assert!(matches!(
            render_grouped_horizontal_bars(&ghb, vp, &theme, &shaper),
            Err(ChartError::InvalidInput { field: "marks", .. })
        ));

        let ff = FootballFieldInput {
            style: crate::spec::FootballFieldStyle::Bar,
            mode: FootballFieldMode::Uniform {
                ranges: vec![
                    FootballFieldRangeInput {
                        label: "DCF".to_owned(),
                        low: 10.0,
                        high: 20.0,
                        midpoint: None,
                        color: None,
                    },
                    FootballFieldRangeInput {
                        label: "Comps".to_owned(),
                        low: 12.0,
                        high: 22.0,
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
            value_fmt: None,
            x_lim: None,
            domain_mode: None,
            show_values: true,
            legend_loc: None,
            legend_ncol: None,
            marks: vec![mark],
            chrome: crate::charts::CartesianChrome::default(),
        };
        assert!(matches!(
            render_football_field(&ff, vp, &theme, &shaper),
            Err(ChartError::InvalidInput { field: "marks", .. })
        ));
    }

    // extract_secondary_axis_spec rejects duplicate secondary overlays and defaults to AutoFit + reference_line_color.
    let dup = vec![
        ChartMark::LineOverlay(secondary_overlay(vec![Some(0.1)], None, None, None)),
        ChartMark::LineOverlay(secondary_overlay(vec![Some(0.2)], None, None, None)),
    ];
    assert!(matches!(
        extract_secondary_axis_spec(&dup, &theme),
        Err(ChartError::InvalidInput { field: "marks", .. })
    ));
    let single = vec![ChartMark::LineOverlay(secondary_overlay(
        vec![Some(-0.0), None, Some(0.4)],
        Some("Rate"),
        None,
        None,
    ))];
    let extracted = extract_secondary_axis_spec(&single, &theme)
        .unwrap()
        .expect("expected extracted spec");
    assert_eq!(extracted.domain_values, vec![0.0, 0.4]);
    assert_eq!(extracted.domain_values[0].to_bits(), 0.0_f64.to_bits());
    assert_eq!(extracted.domain_mode, ValueDomainMode::AutoFit);
    assert_eq!(extracted.color, theme.reference_line_color);

    // Rendering a secondary lineOverlay against a CartesianPlotContext without secondary_value_scale fails cleanly.
    let frame_without_sec = CartesianFrameSpec {
        orientation: ChartOrientation::Vertical,
        categories: vec!["A".to_owned(), "B".to_owned()],
        domain_values: vec![0.0, 100.0],
        extra_domain_values: Vec::new(),
        domain_mode: ValueDomainMode::ZeroAnchored,
        explicit_lim: Some((0.0, 100.0)),
        band_padding: 0.34,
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
    let sec_mark = [ChartMark::LineOverlay(secondary_overlay(
        vec![Some(0.2), Some(0.3)],
        None,
        None,
        None,
    ))];
    let err = render_cartesian_frame_with(&frame_without_sec, vp, &theme, &shaper, |ctx| {
        finalize_overlay_marks_and_collisions(
            ctx,
            &sec_mark,
            AxisLimitKind::Explicit,
            "chart labels overlap",
            &mut [],
            &SeriesObstacles::default(),
            crate::charts::marks::PrimaryOverlayContext::default(),
        )
    })
    .unwrap_err();
    assert!(matches!(
        err,
        ChartError::InvalidInput {
            field: "secondary_value_scale",
            ..
        }
    ));
}

#[test]
fn c07_scenario_6_multiple_primary_and_single_secondary_across_all_five_vertical_presets() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(480.0), pt(280.0)).unwrap();

    // Overlay 0 (primary, Circle via Auto): sparse gap in middle + expands primary auto-domain to 260.
    let mut ov0 = primary_overlay(vec![Some(110.0), Some(140.0), None, Some(260.0)]);
    ov0.label = Some("Plan A".to_owned());
    ov0.color = Some(rgb(20, 90, 160));
    // Overlay 1 (primary, TriangleUp via Auto): isolated single non-null point -> 0 degenerate Path, 1 marker + 1 value label.
    let mut ov1 = primary_overlay(vec![None, Some(190.0), None, None]);
    ov1.label = Some("Isolated".to_owned());
    ov1.color = Some(rgb(180, 90, 20));
    ov1.show_values = true;
    // Overlay 2 (secondary, Square via Auto): huge secondary value 5000 does NOT feed primary auto-domain.
    let mut ov2 = secondary_overlay(
        vec![Some(1000.0), Some(2500.0), Some(4000.0), Some(5000.0)],
        Some("Units"),
        Some("{:,.0f}"),
        None,
    );
    ov2.label = Some("Volume".to_owned());
    ov2.color = Some(rgb(15, 118, 110));

    let marks = vec![
        ChartMark::LineOverlay(ov0),
        ChartMark::LineOverlay(ov1),
        ChartMark::LineOverlay(ov2),
    ];

    // Primary domain collection includes ov0 & ov1 only, excluding ov2 (secondary).
    let mark_vals = collect_mark_domain_values(&marks).unwrap();
    assert_eq!(mark_vals, vec![110.0, 140.0, 260.0, 190.0]);

    // Legend entries cycle Auto markers: Circle, TriangleUp, Square.
    let legend = collect_mark_legend_entries(&marks, &theme);
    assert_eq!(legend.len(), 3);
    assert_eq!(
        legend[0].swatch,
        LegendSwatch::Line {
            style: StrokeStyle::Solid,
            marker: Some(ChartMarkerShape::Circle),
            stroke: crate::charts::LegendLineStroke::Emphasis(
                crate::spec::SeriesEmphasis::Secondary,
            ),
        }
    );
    assert_eq!(
        legend[1].swatch,
        LegendSwatch::Line {
            style: StrokeStyle::Solid,
            marker: Some(ChartMarkerShape::TriangleUp),
            stroke: crate::charts::LegendLineStroke::Emphasis(
                crate::spec::SeriesEmphasis::Secondary,
            ),
        }
    );
    assert_eq!(
        legend[2].swatch,
        LegendSwatch::Line {
            style: StrokeStyle::Solid,
            marker: Some(ChartMarkerShape::Square),
            stroke: crate::charts::LegendLineStroke::Emphasis(
                crate::spec::SeriesEmphasis::Secondary,
            ),
        }
    );

    // Unlabeled first lineOverlay still consumes Auto marker slot 0 (Circle), so a labeled second
    // lineOverlay with SeriesMarker::Auto receives slot 1 (TriangleUp).
    let unlabeled_first = vec![
        ChartMark::LineOverlay(primary_overlay(vec![
            Some(10.0),
            Some(20.0),
            Some(30.0),
            Some(40.0),
        ])),
        ChartMark::LineOverlay(LineOverlayMark {
            label: Some("Second Only".to_owned()),
            ..primary_overlay(vec![Some(20.0), Some(30.0), Some(40.0), Some(50.0)])
        }),
    ];
    let unlabeled_legend = collect_mark_legend_entries(&unlabeled_first, &theme);
    assert_eq!(unlabeled_legend.len(), 1);
    assert_eq!(unlabeled_legend[0].label, "Second Only");
    assert_eq!(
        unlabeled_legend[0].swatch,
        LegendSwatch::Line {
            style: StrokeStyle::Solid,
            marker: Some(ChartMarkerShape::TriangleUp),
            stroke: crate::charts::LegendLineStroke::Emphasis(
                crate::spec::SeriesEmphasis::Secondary,
            ),
        }
    );

    // 1. timelineBars: inspect exact clipped polyline-before-marker ordering, no degenerate Path
    //    for isolated point, isolated value label present, and primary domain expanded to >= 260 (not 5000).
    let tb = TimelineBarsInput {
        style: crate::spec::BarStyle::Bar,
        categories: ["Q1", "Q2", "Q3", "Q4"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        values: vec![80.0, 95.0, 105.0, 120.0],
        forecast_start: None,
        actual_color: None,
        forecast_color: None,
        actual_label: None,
        forecast_label: None,
        axis_label: Some("Rev ($M)".to_owned()),
        value_fmt: Some(ValueFormatSpec::parse("${:.0f}M").unwrap()),
        y_lim: None,
        value_label_mode: crate::charts::ValueLabelMode::None,
        value_labels: None,
        category_tick_step: None,
        legend_loc: None,
        legend_ncol: None,
        marks: marks.clone(),
        chrome: crate::charts::CartesianChrome::default(),
        highlights: Vec::new(),
    };
    let out_tb = render_timeline_bars(&tb, vp, &theme, &shaper).unwrap();
    assert!(out_tb.diagnostics.is_empty(), "{:?}", out_tb.diagnostics);
    let children = clipped_children(&out_tb.scene.primitives);
    let mut path_indices = Vec::new();
    let mut marker_indices = Vec::new();
    for (idx, prim) in children.iter().enumerate() {
        match prim {
            ChartPrimitive::Path { commands, .. } => {
                assert!(
                    commands.len() >= 2,
                    "degenerate polyline path with {} commands",
                    commands.len()
                );
                path_indices.push(idx);
            }
            ChartPrimitive::Circle { .. } | ChartPrimitive::Polygon { .. } => {
                marker_indices.push(idx);
            }
            ChartPrimitive::Rect {
                stroke: Some(_), ..
            } => {
                // Square markers carry marker_halo_color stroke, bar rects have stroke: None.
                marker_indices.push(idx);
            }
            _ => {}
        }
    }
    // Exactly 2 polylines: ov0 has [0->1] (index 3 is isolated after gap -> no path), ov1 is isolated -> no path, ov2 has [0->1->2->3].
    assert_eq!(path_indices.len(), 2);
    // Markers: ov0 (3 Circles) + ov1 (1 TriangleUp Polygon) + ov2 (4 stroked Square Rects) = 8.
    assert_eq!(marker_indices.len(), 8);
    assert!(
        path_indices.iter().max().unwrap() < marker_indices.iter().min().unwrap(),
        "all lineOverlay polylines must emit before all haloed markers"
    );
    assert!(
        out_tb
            .scene
            .iter_leaves()
            .any(|p| matches!(p, ChartPrimitive::Text(t) if t.content == "$190M" && t.tnum))
    );
    // Left Y ticks stay around [0..300], never scaled to 5000.
    let left_tick_texts: Vec<&str> = out_tb
        .scene
        .iter_leaves()
        .filter_map(|p| match p {
            ChartPrimitive::Text(t)
                if t.anchor == ChartTextAnchor::End
                    && t.baseline == ChartTextBaseline::CapCenter
                    && t.tnum =>
            {
                Some(t.content.as_str())
            }
            _ => None,
        })
        .collect();
    assert!(
        !left_tick_texts
            .iter()
            .any(|t| t.contains("5000") || t.contains("5,000")),
        "secondary values leaked into primary domain: {left_tick_texts:?}"
    );
    assert!(
        left_tick_texts
            .iter()
            .any(|t| *t == "$300M" || *t == "$260M" || *t == "$280M"),
        "expected primary overlay (260) to expand primary domain: {left_tick_texts:?}"
    );

    // 2. stackedTimelineBars
    let stb = StackedTimelineBarsInput {
        end_labels: crate::spec::EndLabelMode::None,
        categories: ["Q1", "Q2", "Q3", "Q4"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        series: vec![
            BarSeriesInput {
                name: "Core".to_owned(),
                values: vec![40.0, 50.0, 55.0, 60.0],
                color: None,
                value_labels: None,
            },
            BarSeriesInput {
                name: "Cloud".to_owned(),
                values: vec![20.0, 25.0, 30.0, 35.0],
                color: None,
                value_labels: None,
            },
        ],
        forecast_start: None,
        axis_label: Some("Rev".to_owned()),
        value_fmt: None,
        y_lim: None,
        show_totals: false,
        segment_labels: crate::spec::SegmentLabelMode::None,
        category_tick_step: None,
        legend_loc: None,
        legend_ncol: None,
        marks: marks.clone(),
        chrome: crate::charts::CartesianChrome::default(),
        total_labels: None,
    };
    let out_stb = render_stacked_timeline_bars(&stb, vp, &theme, &shaper).unwrap();
    assert!(out_stb.diagnostics.is_empty(), "{:?}", out_stb.diagnostics);

    // 3. groupedBars
    let gb = GroupedBarsInput {
        categories: ["Q1", "Q2", "Q3", "Q4"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        series: vec![
            BarSeriesInput {
                name: "FY24".to_owned(),
                values: vec![60.0, 70.0, 80.0, 90.0],
                color: None,
                value_labels: None,
            },
            BarSeriesInput {
                name: "FY25".to_owned(),
                values: vec![75.0, 85.0, 95.0, 110.0],
                color: None,
                value_labels: None,
            },
        ],
        axis_label: Some("Rev".to_owned()),
        value_fmt: None,
        y_lim: None,
        value_label_mode: crate::charts::ValueLabelMode::None,
        category_tick_step: None,
        legend_loc: None,
        legend_ncol: None,
        marks: marks.clone(),
        chrome: crate::charts::CartesianChrome::default(),
    };
    let out_gb = render_grouped_bars(&gb, vp, &theme, &shaper).unwrap();
    assert!(out_gb.diagnostics.is_empty(), "{:?}", out_gb.diagnostics);

    // 4. varianceBridge: omitted legend_loc auto-shows a marks-only Top legend (omitting Total/Positive/Negative).
    let vb = VarianceBridgeInput {
        steps: vec![
            VarianceBridgeStepInput {
                label: "Start".to_owned(),
                kind: BridgeStepKind::Total,
                value: 80.0,
                color: None,
                value_label: None,
            },
            VarianceBridgeStepInput {
                label: "Vol".to_owned(),
                kind: BridgeStepKind::Delta,
                value: 25.0,
                color: None,
                value_label: None,
            },
            VarianceBridgeStepInput {
                label: "Mix".to_owned(),
                kind: BridgeStepKind::Delta,
                value: -10.0,
                color: None,
                value_label: None,
            },
            VarianceBridgeStepInput {
                label: "End".to_owned(),
                kind: BridgeStepKind::Total,
                value: 95.0,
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
        axis_label: Some("EBITDA".to_owned()),
        value_fmt: None,
        y_lim: None,
        value_label_mode: crate::charts::ValueLabelMode::None,
        category_tick_step: None,
        legend_loc: None,
        legend_ncol: None,
        marks: marks.clone(),
        chrome: crate::charts::CartesianChrome::default(),
    };
    let out_vb = render_variance_bridge(&vb, vp, &theme, &shaper).unwrap();
    assert!(out_vb.diagnostics.is_empty(), "{:?}", out_vb.diagnostics);
    let vb_legend_texts: Vec<&str> = out_vb
        .scene
        .iter_leaves()
        .filter_map(|p| match p {
            ChartPrimitive::Text(t)
                if t.position.y < out_vb.scene.plot_box.y()
                    && matches!(
                        t.content.as_str(),
                        "Total" | "Positive" | "Negative" | "Plan A" | "Isolated" | "Volume"
                    ) =>
            {
                Some(t.content.as_str())
            }
            _ => None,
        })
        .collect();
    assert_eq!(vb_legend_texts, vec!["Plan A", "Isolated", "Volume"]);

    // Explicit legend_loc: None hides all legend entries.
    let mut vb_no_legend = vb;
    vb_no_legend.legend_loc = Some(ChartLegendLoc::None);
    let out_vb_none = render_variance_bridge(&vb_no_legend, vp, &theme, &shaper).unwrap();
    assert!(!out_vb_none.scene.iter_leaves().any(|p| matches!(
        p,
        ChartPrimitive::Text(t) if matches!(t.content.as_str(), "Plan A" | "Isolated" | "Volume")
    )));

    // 5. multiScenarioLines (with end_labels: None because marks includes a secondary overlay).
    let msl = MultiScenarioLinesInput {
        interpolation: crate::spec::LineInterpolation::Linear,
        categories: ["Q1", "Q2", "Q3", "Q4"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        series: vec![LineSeriesInput {
            name: "Base".to_owned(),
            values: vec![Some(80.0), Some(90.0), Some(100.0), Some(110.0)],
            color: None,
            line_style: None,
            marker: SeriesMarker::Auto,
            emphasis: crate::spec::SeriesEmphasis::Secondary,
            marker_placement: None,
        }],
        forecast_start: None,
        axis_label: Some("Rev".to_owned()),
        value_fmt: None,
        y_lim: None,
        domain_mode: None,
        gap_mode: LineGapMode::Break,
        end_labels: EndLabelMode::None,
        category_tick_step: None,
        legend_loc: None,
        legend_ncol: None,
        marks,
        chrome: crate::charts::CartesianChrome::default(),
    };
    let out_msl = render_multi_scenario_lines(&msl, vp, &theme, &shaper).unwrap();
    assert!(out_msl.diagnostics.is_empty(), "{:?}", out_msl.diagnostics);
}

#[test]
fn c07_scenario_7_independent_per_axis_clipping_and_extreme_f64_slab_stability() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(420.0), pt(240.0)).unwrap();

    // 7a. Primary Auto (y_lim: None) + Secondary Explicit (0.0, 0.5) with out-of-range 0.8 -> Clipped!
    let mut sec_oob = secondary_overlay(
        vec![Some(0.2), Some(0.8), Some(0.4)],
        None,
        Some("{:.0%}"),
        Some((0.0, 0.5)),
    );
    sec_oob.show_values = true;
    let tb_sec_clipped = TimelineBarsInput {
        style: crate::spec::BarStyle::Bar,
        categories: ["Q1", "Q2", "Q3"].into_iter().map(str::to_owned).collect(),
        values: vec![50.0, 60.0, 70.0],
        forecast_start: None,
        actual_color: None,
        forecast_color: None,
        actual_label: None,
        forecast_label: None,
        axis_label: None,
        value_fmt: None,
        y_lim: None,
        value_label_mode: crate::charts::ValueLabelMode::None,
        value_labels: None,
        category_tick_step: None,
        legend_loc: None,
        legend_ncol: None,
        marks: vec![ChartMark::LineOverlay(sec_oob)],
        chrome: crate::charts::CartesianChrome::default(),
        highlights: Vec::new(),
    };
    let out_sec = render_timeline_bars(&tb_sec_clipped, vp, &theme, &shaper).unwrap();
    assert_eq!(out_sec.scene.clip_state, ChartClipState::Clipped);
    // Clipped point (0.8 -> "80%") omits both its Circle marker (only 2 markers drawn) and value label.
    let circles = clipped_children(&out_sec.scene.primitives)
        .iter()
        .filter(|p| matches!(p, ChartPrimitive::Circle { .. }))
        .count();
    assert_eq!(circles, 2);
    assert!(
        !out_sec
            .scene
            .iter_leaves()
            .any(|p| matches!(p, ChartPrimitive::Text(t) if t.content == "80%"))
    );
    assert!(
        out_sec
            .scene
            .iter_leaves()
            .any(|p| matches!(p, ChartPrimitive::Text(t) if t.content == "20%"))
    );
    assert!(
        out_sec
            .scene
            .iter_leaves()
            .any(|p| matches!(p, ChartPrimitive::Text(t) if t.content == "40%"))
    );

    // 7b. Primary Explicit (0.0, 100.0) with primary overlay out-of-range 150.0 + Secondary Auto -> Clipped!
    let mut prim_oob = primary_overlay(vec![Some(40.0), Some(150.0), Some(60.0)]);
    prim_oob.show_values = true;
    let sec_auto = secondary_overlay(vec![Some(0.2), Some(0.3), Some(0.4)], None, None, None);
    let tb_prim_clipped = TimelineBarsInput {
        style: crate::spec::BarStyle::Bar,
        categories: ["Q1", "Q2", "Q3"].into_iter().map(str::to_owned).collect(),
        values: vec![40.0, 50.0, 60.0],
        forecast_start: None,
        actual_color: None,
        forecast_color: None,
        actual_label: None,
        forecast_label: None,
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("{:.0f}").unwrap()),
        y_lim: Some((0.0, 100.0)),
        value_label_mode: crate::charts::ValueLabelMode::None,
        value_labels: None,
        category_tick_step: None,
        legend_loc: None,
        legend_ncol: None,
        marks: vec![
            ChartMark::LineOverlay(prim_oob),
            ChartMark::LineOverlay(sec_auto),
        ],
        chrome: crate::charts::CartesianChrome::default(),
        highlights: Vec::new(),
    };
    let out_prim = render_timeline_bars(&tb_prim_clipped, vp, &theme, &shaper).unwrap();
    assert_eq!(out_prim.scene.clip_state, ChartClipState::Clipped);
    assert!(
        !out_prim
            .scene
            .iter_leaves()
            .any(|p| matches!(p, ChartPrimitive::Text(t) if t.content == "150"))
    );

    // 7c. Extreme f64 crossing segment [-1e308, 1e308] across explicit secondary [0.0, 1.0]:
    //     clips accurately without overflow/NaN, marks Clipped, and emits 0 markers & 0 value labels.
    let mut extreme_sec = secondary_overlay(
        vec![Some(-1.0e308), Some(1.0e308)],
        None,
        Some("{:.2f}"),
        Some((0.0, 1.0)),
    );
    extreme_sec.show_values = true;
    let tb_extreme = TimelineBarsInput {
        style: crate::spec::BarStyle::Bar,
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
        value_label_mode: crate::charts::ValueLabelMode::None,
        value_labels: None,
        category_tick_step: None,
        legend_loc: None,
        legend_ncol: None,
        marks: vec![ChartMark::LineOverlay(extreme_sec)],
        chrome: crate::charts::CartesianChrome::default(),
        highlights: Vec::new(),
    };
    let out_ext = render_timeline_bars(&tb_extreme, vp, &theme, &shaper).unwrap();
    assert_eq!(out_ext.scene.clip_state, ChartClipState::Clipped);
    let children = clipped_children(&out_ext.scene.primitives);
    let path = children
        .iter()
        .find_map(|p| match p {
            ChartPrimitive::Path { commands, .. } => Some(commands.as_slice()),
            _ => None,
        })
        .expect("expected clipped crossing segment Path");
    assert_eq!(path.len(), 2);
    let (PathCommand::MoveTo(p0), PathCommand::LineTo(p1)) = (path[0], path[1]) else {
        panic!("expected MoveTo + LineTo");
    };
    assert!(p0.x.get().is_finite() && p0.y.get().is_finite());
    assert!(p1.x.get().is_finite() && p1.y.get().is_finite());
    // Symmetric [-1e308, 1e308] crosses [0.0, 1.0] near midpoint x and spans bottom -> top of plot_box.
    let pb = out_ext.scene.plot_box;
    let mid_x = f64::from(pb.x().get()) + 0.5 * f64::from(pb.width().get());
    assert!((f64::from(p0.x.get()) - mid_x).abs() < 1e-2);
    assert!((f64::from(p1.x.get()) - mid_x).abs() < 1e-2);
    assert!((p0.y.get() - pb.bottom().unwrap().get()).abs() < 1e-2);
    assert!((p1.y.get() - pb.y().get()).abs() < 1e-2);
    assert_eq!(
        children
            .iter()
            .filter(|p| matches!(p, ChartPrimitive::Circle { .. }))
            .count(),
        0
    );

    // 7d. Negative Unclipped parity: primary Auto + secondary Explicit with all points in bounds.
    let sec_in_bounds = secondary_overlay(
        vec![Some(0.2), Some(0.5), Some(0.8)],
        None,
        Some("{:.0%}"),
        Some((0.0, 1.0)),
    );
    let tb_in_bounds = TimelineBarsInput {
        style: crate::spec::BarStyle::Bar,
        categories: ["Q1", "Q2", "Q3"].into_iter().map(str::to_owned).collect(),
        values: vec![50.0, 60.0, 70.0],
        forecast_start: None,
        actual_color: None,
        forecast_color: None,
        actual_label: None,
        forecast_label: None,
        axis_label: None,
        value_fmt: None,
        y_lim: None,
        value_label_mode: crate::charts::ValueLabelMode::None,
        value_labels: None,
        category_tick_step: None,
        legend_loc: None,
        legend_ncol: None,
        marks: vec![ChartMark::LineOverlay(sec_in_bounds)],
        chrome: crate::charts::CartesianChrome::default(),
        highlights: Vec::new(),
    };
    let out_in_bounds = render_timeline_bars(&tb_in_bounds, vp, &theme, &shaper).unwrap();
    assert_eq!(out_in_bounds.scene.clip_state, ChartClipState::Unclipped);

    // 7e. Negative Unclipped parity: primary Auto + secondary Auto.
    let sec_both_auto = secondary_overlay(
        vec![Some(0.2), Some(0.5), Some(0.8)],
        None,
        Some("{:.0%}"),
        None,
    );
    let tb_both_auto = TimelineBarsInput {
        marks: vec![ChartMark::LineOverlay(sec_both_auto)],
        ..tb_in_bounds
    };
    let out_both_auto = render_timeline_bars(&tb_both_auto, vp, &theme, &shaper).unwrap();
    assert_eq!(out_both_auto.scene.clip_state, ChartClipState::Unclipped);

    // 7f. Direct frame case: secondary overlay with y_lim: None against a narrower
    //     secondary_value_scale stays Unclipped even when primary_limit_kind is Explicit,
    //     pinning AxisLimitKind::from_explicit(*y_lim) on secondary lineOverlay.
    let frame_narrow_sec = CartesianFrameSpec {
        orientation: ChartOrientation::Vertical,
        categories: ["Q1", "Q2", "Q3"].into_iter().map(str::to_owned).collect(),
        domain_values: vec![0.0, 100.0],
        extra_domain_values: Vec::new(),
        domain_mode: ValueDomainMode::ZeroAnchored,
        explicit_lim: Some((0.0, 100.0)),
        band_padding: 0.34,
        axis_label: None,
        value_fmt: None,
        secondary_axis: Some(SecondaryValueAxisSpec {
            domain_values: vec![0.0, 0.5],
            domain_mode: ValueDomainMode::AutoFit,
            explicit_lim: Some((0.0, 0.5)),
            axis_label: None,
            value_fmt: None,
            color: theme.reference_line_color,
        }),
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
    let sec_auto_oob = [ChartMark::LineOverlay(secondary_overlay(
        vec![Some(0.2), Some(0.9), Some(0.4)],
        None,
        None,
        None,
    ))];
    let out_direct_auto =
        render_cartesian_frame_with(&frame_narrow_sec, vp, &theme, &shaper, |ctx| {
            finalize_overlay_marks_and_collisions(
                ctx,
                &sec_auto_oob,
                AxisLimitKind::Explicit,
                "chart labels overlap",
                &mut [],
                &SeriesObstacles::default(),
                crate::charts::marks::PrimaryOverlayContext::default(),
            )
        })
        .unwrap();
    assert_eq!(out_direct_auto.scene.clip_state, ChartClipState::Unclipped);
    // Flipping only `y_lim` to Some((0.0, 0.5)) switches the same render to Clipped.
    let sec_explicit_oob = [ChartMark::LineOverlay(secondary_overlay(
        vec![Some(0.2), Some(0.9), Some(0.4)],
        None,
        None,
        Some((0.0, 0.5)),
    ))];
    let out_direct_explicit =
        render_cartesian_frame_with(&frame_narrow_sec, vp, &theme, &shaper, |ctx| {
            finalize_overlay_marks_and_collisions(
                ctx,
                &sec_explicit_oob,
                AxisLimitKind::Auto,
                "chart labels overlap",
                &mut [],
                &SeriesObstacles::default(),
                crate::charts::marks::PrimaryOverlayContext::default(),
            )
        })
        .unwrap();
    assert_eq!(
        out_direct_explicit.scene.clip_state,
        ChartClipState::Clipped
    );
}

#[test]
fn c07_scenario_8_show_values_z_order_surface_contrast_and_ref_line_gap_breaking() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(520.0), pt(300.0)).unwrap();

    // Combo chart containing all 6 overlay mark kinds.
    let band_color = rgb(100, 149, 237);
    let ref_color = rgb(190, 24, 93);
    let pm_color = rgb(14, 116, 144);
    let lo_color = rgb(220, 38, 38);

    let mut sec = secondary_overlay(
        vec![Some(0.25), Some(0.30), Some(0.35), Some(0.32)],
        Some("Margin (%)"),
        Some("{:.0%}"),
        Some((0.0, 0.5)),
    );
    sec.label = Some("Margin".to_owned());
    sec.color = Some(lo_color);
    sec.show_values = true;

    let tb = TimelineBarsInput {
        style: crate::spec::BarStyle::Bar,
        categories: ["FY22", "FY23", "FY24", "FY25"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        values: vec![40.0, 55.0, 60.0, 50.0],
        forecast_start: None,
        actual_color: Some(rgb(30, 58, 138)),
        forecast_color: None,
        actual_label: Some("Revenue".to_owned()),
        forecast_label: None,
        axis_label: Some("Revenue ($M)".to_owned()),
        value_fmt: Some(ValueFormatSpec::parse("${:.0f}M").unwrap()),
        y_lim: Some((0.0, 120.0)),
        value_label_mode: crate::charts::ValueLabelMode::Outside,
        value_labels: None,
        category_tick_step: None,
        legend_loc: Some(ChartLegendLoc::Top),
        legend_ncol: None,
        marks: vec![
            ChartMark::Band(BandMark {
                span: BandSpan::Value {
                    start: 20.0,
                    end: 45.0,
                },
                label: Some("Target Band".to_owned()),
                label_placement: None,
                color: Some(band_color),
                opacity: Some(0.15),
                edge_style: None,
            }),
            ChartMark::LineOverlay(sec),
            ChartMark::ReferenceLine(ReferenceLineMark {
                value: 80.0,
                label: Some("Goal".to_owned()),
                label_placement: None,
                color: Some(ref_color),
                line_style: Some(StrokeStyle::Dashed),
            }),
            ChartMark::PointMarker(PointMarkerMark {
                category_index: 0,
                value: 95.0,
                shape: Some(ChartMarkerShape::Diamond),
                label: Some("Milestone".to_owned()),
                label_placement: None,
                color: Some(pm_color),
            }),
            ChartMark::GrowthArrow(GrowthArrowMark {
                start_index: 0,
                end_index: 3,
                start_series_index: None,
                end_series_index: None,
                start_value: 40.0,
                end_value: 50.0,
                label: "+25%".to_owned(),
                color: None,
                style: crate::spec::GrowthArrowStyle::Pill,
            }),
            ChartMark::Callout(CalloutMark {
                category_index: 3,
                value: 105.0,
                text: "Note".to_owned(),
                color: None,
                style: crate::spec::CalloutStyle::Card,
                leader_style: crate::spec::CalloutLeaderStyle::Straight,
                pointer: crate::spec::CalloutPointer::None,
            }),
        ],
        chrome: crate::charts::CartesianChrome::default(),
        highlights: Vec::new(),
    };
    let out = render_timeline_bars(&tb, vp, &theme, &shaper).unwrap();
    assert!(out.diagnostics.is_empty(), "{:?}", out.diagnostics);
    let children = clipped_children(&out.scene.primitives);

    let band_idx = children
        .iter()
        .position(|p| matches!(p, ChartPrimitive::Rect { fill: Some(c), .. } if c.r == band_color.r && c.g == band_color.g && c.b == band_color.b))
        .expect("expected band rect");
    let last_bar_idx = children
        .iter()
        .rposition(|p| matches!(p, ChartPrimitive::Rect { fill: Some(c), stroke: None, .. } if *c == rgb(30, 58, 138)))
        .expect("expected bar rects");
    let lo_path_idx = children
        .iter()
        .position(
            |p| matches!(p, ChartPrimitive::Path { stroke: Some(s), .. } if s.color == lo_color),
        )
        .expect("expected lineOverlay polyline");
    let last_lo_marker_idx = children
        .iter()
        .rposition(|p| matches!(p, ChartPrimitive::Circle { fill: Some(c), .. } if *c == lo_color))
        .expect("expected lineOverlay markers");
    let first_ref_line_idx = children
        .iter()
        .position(|p| matches!(p, ChartPrimitive::Line { stroke, .. } if stroke.color == ref_color))
        .expect("expected referenceLine segment");
    let pm_idx = children
        .iter()
        .position(|p| matches!(p, ChartPrimitive::Polygon { fill: Some(c), .. } if *c == pm_color))
        .expect("expected pointMarker diamond");

    assert!(band_idx < last_bar_idx, "band must precede bars");
    assert!(
        last_bar_idx < lo_path_idx,
        "bars must precede lineOverlay polylines"
    );
    assert!(
        lo_path_idx < last_lo_marker_idx,
        "lineOverlay polylines must precede lineOverlay markers"
    );
    assert!(
        last_lo_marker_idx < first_ref_line_idx,
        "lineOverlay markers must precede deferred referenceLine"
    );
    assert!(
        first_ref_line_idx < pm_idx,
        "deferred referenceLine must precede pointMarker"
    );

    // Secondary overlay without explicit `valueFmt` does NOT inherit primary `${:.0f}M` format.
    let mut sec_no_fmt = secondary_overlay(vec![Some(0.25), Some(0.5)], None, None, None);
    sec_no_fmt.show_values = true;
    let tb_no_inherit = TimelineBarsInput {
        style: crate::spec::BarStyle::Bar,
        categories: vec!["Q1".to_owned(), "Q2".to_owned()],
        values: vec![10.0, 20.0],
        forecast_start: None,
        actual_color: None,
        forecast_color: None,
        actual_label: None,
        forecast_label: None,
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("${:.0f}M").unwrap()),
        y_lim: None,
        value_label_mode: crate::charts::ValueLabelMode::None,
        value_labels: None,
        category_tick_step: None,
        legend_loc: None,
        legend_ncol: None,
        marks: vec![ChartMark::LineOverlay(sec_no_fmt)],
        chrome: crate::charts::CartesianChrome::default(),
        highlights: Vec::new(),
    };
    let out_ni = render_timeline_bars(&tb_no_inherit, vp, &theme, &shaper).unwrap();
    assert!(
        out_ni
            .scene
            .iter_leaves()
            .any(|p| matches!(p, ChartPrimitive::Text(t) if t.content == "0.25" && t.tnum))
    );
    assert!(
        !out_ni
            .scene
            .iter_leaves()
            .any(|p| matches!(p, ChartPrimitive::Text(t) if t.weight == 500 && t.content == "$0M"))
    );
    assert!(out_ni.scene.iter_leaves().any(
        |p| matches!(p, ChartPrimitive::Text(t) if t.weight == 500 && t.content == "0.5" && t.tnum)
    ));

    // Backdrop pill emitted iff series_overlap_score > 0 + surface-aware contrast-gated text color:
    // Use a custom theme where callout_fill is dark (so a light color passes contrast on backdrop)
    // and marker_halo_color is white (so the same light color falls back to dark label_color without backdrop).
    let mut surface_theme = sample_theme();
    surface_theme.marker_halo_color = rgb(255, 255, 255);
    surface_theme.callout_fill = rgb(20, 20, 30);
    surface_theme.label_color = rgb(17, 24, 39);
    let mid_light = rgb(210, 225, 255);
    assert_eq!(
        resolve_legible_label_color(
            mid_light,
            surface_theme.marker_halo_color,
            surface_theme.label_color
        ),
        surface_theme.label_color
    );
    assert_eq!(
        resolve_legible_label_color(
            mid_light,
            surface_theme.callout_fill,
            surface_theme.label_color
        ),
        mid_light
    );

    // Bar fills full plot height (100) so point at y=50 sits completely inside the wide bar ->
    // every 8-slot candidate overlaps the bar rect -> backdrop pill MUST emit and text uses mid_light!
    let mut occluded = primary_overlay(vec![Some(50.0)]);
    occluded.color = Some(mid_light);
    occluded.show_values = true;
    let tb_occluded = TimelineBarsInput {
        style: crate::spec::BarStyle::Bar,
        categories: vec!["Only".to_owned()],
        values: vec![100.0],
        forecast_start: None,
        actual_color: Some(rgb(30, 58, 138)),
        forecast_color: None,
        actual_label: None,
        forecast_label: None,
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("{:.0f}").unwrap()),
        y_lim: Some((0.0, 100.0)),
        value_label_mode: crate::charts::ValueLabelMode::None,
        value_labels: None,
        category_tick_step: None,
        legend_loc: None,
        legend_ncol: None,
        marks: vec![ChartMark::LineOverlay(occluded)],
        chrome: crate::charts::CartesianChrome::default(),
        highlights: Vec::new(),
    };
    let out_occ = render_timeline_bars(&tb_occluded, vp, &surface_theme, &shaper).unwrap();
    let has_backdrop =
        crate::charts::tests::iter_unclipped_leaves(&out_occ.scene.primitives).any(|p| {
            matches!(
                p,
                ChartPrimitive::Rect {
                    fill: Some(c),
                    radius,
                    ..
                } if *c == surface_theme.callout_fill && radius.is_positive()
            )
        });
    assert!(
        has_backdrop,
        "expected calloutFill backdrop pill when label overlaps bar rect"
    );
    let occ_lbl = out_occ
        .scene
        .iter_leaves()
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "50" && t.weight == 500 && t.tnum => Some(t),
            _ => None,
        })
        .expect("expected occluded lineOverlay value label");
    assert_eq!(
        occ_lbl.color, mid_light,
        "text on dark calloutFill backdrop must contrast-gate against calloutFill"
    );

    // Clear point at y=85 well above short bar (10) -> NO backdrop pill, N slot chosen, text falls
    // back to surface_theme.label_color against white marker_halo_color.
    let mut clear_ov = primary_overlay(vec![Some(85.0)]);
    clear_ov.color = Some(mid_light);
    clear_ov.show_values = true;
    let tb_clear = TimelineBarsInput {
        style: crate::spec::BarStyle::Bar,
        categories: vec!["Only".to_owned()],
        values: vec![10.0],
        forecast_start: None,
        actual_color: Some(rgb(30, 58, 138)),
        forecast_color: None,
        actual_label: None,
        forecast_label: None,
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("{:.0f}").unwrap()),
        y_lim: Some((0.0, 100.0)),
        value_label_mode: crate::charts::ValueLabelMode::None,
        value_labels: None,
        category_tick_step: None,
        legend_loc: None,
        legend_ncol: None,
        marks: vec![ChartMark::LineOverlay(clear_ov)],
        chrome: crate::charts::CartesianChrome::default(),
        highlights: Vec::new(),
    };
    let out_clear = render_timeline_bars(&tb_clear, vp, &surface_theme, &shaper).unwrap();
    assert!(
        !crate::charts::tests::iter_unclipped_leaves(&out_clear.scene.primitives).any(|p| {
            matches!(
                p,
                ChartPrimitive::Rect {
                    fill: Some(c),
                    radius,
                    ..
                } if *c == surface_theme.callout_fill && radius.is_positive()
            )
        })
    );
    let clear_lbl = out_clear
        .scene
        .iter_leaves()
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "85" && t.weight == 500 && t.tnum => Some(t),
            _ => None,
        })
        .expect("expected clear lineOverlay value label");
    assert_eq!(clear_lbl.anchor, ChartTextAnchor::Middle);
    assert_eq!(clear_lbl.baseline, ChartTextBaseline::Alphabetic); // N slot preferred first!
    assert_eq!(clear_lbl.color, surface_theme.label_color);

    // Reference line breaks around lineOverlay value label at its exact vertical band!
    let clear_lbl_aabb = Aabb::from_rect(measure_chart_text_aabb(
        &shaper,
        &theme.font_families,
        clear_lbl,
    ));
    let mid_lbl_y = 0.5 * (clear_lbl_aabb.top + clear_lbl_aabb.bottom);
    let pb = out_clear.scene.plot_box;
    let ref_val_through_lbl =
        100.0 * (f64::from(pb.bottom().unwrap().get()) - mid_lbl_y) / f64::from(pb.height().get());
    let mut tb_break = tb_clear;
    tb_break
        .marks
        .push(ChartMark::ReferenceLine(ReferenceLineMark {
            value: ref_val_through_lbl,
            label: None,
            label_placement: None,
            color: Some(ref_color),
            line_style: Some(StrokeStyle::Solid),
        }));
    let out_break = render_timeline_bars(&tb_break, vp, &surface_theme, &shaper).unwrap();
    let ref_segs: Vec<_> = clipped_children(&out_break.scene.primitives)
        .into_iter()
        .filter(|p| matches!(p, ChartPrimitive::Line { stroke, .. } if stroke.color == ref_color))
        .collect();
    assert_eq!(
        ref_segs.len(),
        2,
        "referenceLine passing through lineOverlay value label must split into 2 segments"
    );

    // When marker is None, label offset uses 0.5 * line_stroke_w + mark_label_gap_pt (smaller than Circle marker offset).
    let mut unmarked = primary_overlay(vec![Some(85.0)]);
    unmarked.marker = SeriesMarker::None;
    unmarked.show_values = true;
    let mut tb_unmarked = TimelineBarsInput {
        style: crate::spec::BarStyle::Bar,
        categories: vec!["Only".to_owned()],
        values: vec![10.0],
        forecast_start: None,
        actual_color: None,
        forecast_color: None,
        actual_label: None,
        forecast_label: None,
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("{:.0f}").unwrap()),
        y_lim: Some((0.0, 100.0)),
        value_label_mode: crate::charts::ValueLabelMode::None,
        value_labels: None,
        category_tick_step: None,
        legend_loc: None,
        legend_ncol: None,
        marks: vec![ChartMark::LineOverlay(unmarked)],
        chrome: crate::charts::CartesianChrome::default(),
        highlights: Vec::new(),
    };
    let out_unmarked = render_timeline_bars(&tb_unmarked, vp, &theme, &shaper).unwrap();
    let unmarked_y = out_unmarked
        .scene
        .iter_leaves()
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "85" && t.weight == 500 => {
                Some(t.position.y.get())
            }
            _ => None,
        })
        .unwrap();
    tb_unmarked.marks = vec![ChartMark::LineOverlay(LineOverlayMark {
        marker: SeriesMarker::Circle,
        show_values: true,
        ..primary_overlay(vec![Some(85.0)])
    })];
    let out_marked = render_timeline_bars(&tb_unmarked, vp, &theme, &shaper).unwrap();
    let marked_y = out_marked
        .scene
        .iter_leaves()
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "85" && t.weight == 500 => {
                Some(t.position.y.get())
            }
            _ => None,
        })
        .unwrap();
    // N slot sits at ay - offset, so unmarked label y is closer to anchor (larger y) by (3.0 + 0.375) - 0.7 = 2.675pt.
    assert!(
        ((unmarked_y - marked_y) - 2.675).abs() < 1e-3,
        "expected 2.675pt offset delta between marked and unmarked N label, got {}",
        unmarked_y - marked_y
    );

    // Boundary point at y_max (100.0) flips inward to S slot (Hanging) to stay inside plot_box.
    let mut top_pt = primary_overlay(vec![Some(100.0)]);
    top_pt.show_values = true;
    let tb_top = TimelineBarsInput {
        style: crate::spec::BarStyle::Bar,
        categories: vec!["Only".to_owned()],
        values: vec![10.0],
        forecast_start: None,
        actual_color: None,
        forecast_color: None,
        actual_label: None,
        forecast_label: None,
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("{:.0f}").unwrap()),
        y_lim: Some((0.0, 100.0)),
        value_label_mode: crate::charts::ValueLabelMode::None,
        value_labels: None,
        category_tick_step: None,
        legend_loc: None,
        legend_ncol: None,
        marks: vec![ChartMark::LineOverlay(top_pt)],
        chrome: crate::charts::CartesianChrome::default(),
        highlights: Vec::new(),
    };
    let out_top = render_timeline_bars(&tb_top, vp, &theme, &shaper).unwrap();
    let top_lbl = out_top
        .scene
        .iter_leaves()
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "100" && t.weight == 500 && t.tnum => Some(t),
            _ => None,
        })
        .unwrap();
    assert_eq!(top_lbl.anchor, ChartTextAnchor::Middle);
    assert_eq!(top_lbl.baseline, ChartTextBaseline::Hanging);

    // Colocated downstream marks (referenceLine, band, pointMarker, growthArrow, callout)
    // avoid placed lineOverlay showValues labels cleanly with zero CHART_LABEL_COLLISION.
    let mut coloc_lo = primary_overlay(vec![Some(60.0), Some(60.0), Some(60.0), Some(60.0)]);
    coloc_lo.color = Some(lo_color);
    coloc_lo.show_values = true;
    let tb_coloc = TimelineBarsInput {
        style: crate::spec::BarStyle::Bar,
        categories: ["Q1", "Q2", "Q3", "Q4"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        values: vec![5.0, 5.0, 5.0, 5.0],
        forecast_start: None,
        actual_color: Some(rgb(30, 58, 138)),
        forecast_color: None,
        actual_label: None,
        forecast_label: None,
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("{:.0f}").unwrap()),
        y_lim: Some((0.0, 100.0)),
        value_label_mode: crate::charts::ValueLabelMode::None,
        value_labels: None,
        category_tick_step: None,
        legend_loc: None,
        legend_ncol: None,
        marks: vec![
            ChartMark::LineOverlay(coloc_lo),
            ChartMark::ReferenceLine(ReferenceLineMark {
                value: 60.0,
                label: Some("Ref".to_owned()),
                label_placement: None,
                color: Some(ref_color),
                line_style: Some(StrokeStyle::Dashed),
            }),
            ChartMark::Band(BandMark {
                span: BandSpan::Value {
                    start: 56.0,
                    end: 72.0,
                },
                label: Some("Band".to_owned()),
                label_placement: None,
                color: Some(band_color),
                opacity: Some(0.15),
                edge_style: None,
            }),
            ChartMark::PointMarker(PointMarkerMark {
                category_index: 1,
                value: 60.0,
                shape: Some(ChartMarkerShape::Diamond),
                label: Some("PM".to_owned()),
                label_placement: None,
                color: Some(pm_color),
            }),
            ChartMark::GrowthArrow(GrowthArrowMark {
                start_index: 0,
                end_index: 2,
                start_series_index: None,
                end_series_index: None,
                start_value: 60.0,
                end_value: 60.0,
                label: "+0%".to_owned(),
                color: None,
                style: crate::spec::GrowthArrowStyle::Pill,
            }),
            ChartMark::Callout(CalloutMark {
                category_index: 2,
                value: 60.0,
                text: "Note".to_owned(),
                color: None,
                style: crate::spec::CalloutStyle::Card,
                leader_style: crate::spec::CalloutLeaderStyle::Straight,
                pointer: crate::spec::CalloutPointer::None,
            }),
        ],
        chrome: crate::charts::CartesianChrome::default(),
        highlights: Vec::new(),
    };
    let out_coloc = render_timeline_bars(&tb_coloc, vp, &theme, &shaper).unwrap();
    assert!(
        out_coloc.diagnostics.is_empty(),
        "expected colocated downstream marks to avoid lineOverlay showValues labels: {:?}",
        out_coloc.diagnostics
    );
    let lo_label_boxes: Vec<Aabb> = out_coloc
        .scene
        .iter_leaves()
        .filter_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "60" && t.weight == 500 && t.tnum => Some(
                Aabb::from_rect(measure_chart_text_aabb(&shaper, &theme.font_families, t)),
            ),
            _ => None,
        })
        .collect();
    assert_eq!(lo_label_boxes.len(), 4);
    for downstream_text in ["Ref", "Band", "PM", "+0%", "Note"] {
        let lbl = out_coloc
            .scene
            .iter_leaves()
            .find_map(|p| match p {
                ChartPrimitive::Text(t) if t.content == downstream_text => Some(t),
                _ => None,
            })
            .unwrap_or_else(|| panic!("expected downstream mark label `{downstream_text}`"));
        let lbl_box = Aabb::from_rect(measure_chart_text_aabb(&shaper, &theme.font_families, lbl));
        for (idx, lo_box) in lo_label_boxes.iter().enumerate() {
            assert!(
                !lbl_box.overlaps(*lo_box),
                "downstream `{downstream_text}` label overlapped lineOverlay label {idx}: {lbl_box:?} vs {lo_box:?}"
            );
        }
    }
    // Colocated pointMarker at (Q2, 60) must vacate its default N slot (occupied by lineOverlay's "60").
    let pm_lbl = out_coloc
        .scene
        .iter_leaves()
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "PM" => Some(t),
            _ => None,
        })
        .expect("expected PM label");
    assert_ne!(pm_lbl.baseline, ChartTextBaseline::Alphabetic);
}

#[test]
fn c07_scenario_8_active_obstacles_merges_line_overlay_segments_and_marker_rects() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(420.0), pt(240.0)).unwrap();

    // Direct frame with EMPTY primary SeriesObstacles (zero bar rects).
    let frame = CartesianFrameSpec {
        orientation: ChartOrientation::Vertical,
        categories: ["A", "B", "C"].into_iter().map(str::to_owned).collect(),
        domain_values: vec![0.0, 100.0],
        extra_domain_values: Vec::new(),
        domain_mode: ValueDomainMode::ZeroAnchored,
        explicit_lim: Some((0.0, 100.0)),
        band_padding: 0.34,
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
    let pm_mark = |label: &str| {
        ChartMark::PointMarker(PointMarkerMark {
            category_index: 1,
            value: 50.0,
            shape: Some(ChartMarkerShape::Diamond),
            label: Some(label.to_owned()),
            label_placement: None,
            color: Some(rgb(14, 116, 144)),
        })
    };

    // Baseline without any lineOverlay: downstream pointMarker picks preferred N slot (Alphabetic).
    let base_marks = [pm_mark("Probe")];
    let base_out = render_cartesian_frame_with(&frame, vp, &theme, &shaper, |ctx| {
        finalize_overlay_marks_and_collisions(
            ctx,
            &base_marks,
            AxisLimitKind::Explicit,
            "chart labels overlap",
            &mut [],
            &SeriesObstacles::default(),
            crate::charts::marks::PrimaryOverlayContext::default(),
        )
    })
    .unwrap();
    let base_lbl = base_out
        .scene
        .iter_leaves()
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "Probe" => Some(t),
            _ => None,
        })
        .expect("expected baseline Probe label");
    assert_eq!(base_lbl.anchor, ChartTextAnchor::Middle);
    assert_eq!(base_lbl.baseline, ChartTextBaseline::Alphabetic);
    let base_aabb = Aabb::from_rect(measure_chart_text_aabb(
        &shaper,
        &theme.font_families,
        base_lbl,
    ));
    let n_slot_mid_y = 0.5 * (base_aabb.top + base_aabb.bottom);
    let pb = base_out.scene.plot_box;
    let n_slot_val = 100.0 * (f64::from(pb.bottom().unwrap().get()) - n_slot_mid_y)
        / f64::from(pb.height().get());

    // Case A (segments.extend): unmarked horizontal lineOverlay (marker: None => 0 marker rects)
    // runs straight through the preferred N slot -> downstream label shifts off N to E (Start/CapCenter).
    let mut seg_only_overlay =
        primary_overlay(vec![Some(n_slot_val), Some(n_slot_val), Some(n_slot_val)]);
    seg_only_overlay.marker = SeriesMarker::None;
    let seg_marks = [ChartMark::LineOverlay(seg_only_overlay), pm_mark("HitSeg")];
    let seg_out = render_cartesian_frame_with(&frame, vp, &theme, &shaper, |ctx| {
        finalize_overlay_marks_and_collisions(
            ctx,
            &seg_marks,
            AxisLimitKind::Explicit,
            "chart labels overlap",
            &mut [],
            &SeriesObstacles::default(),
            crate::charts::marks::PrimaryOverlayContext::default(),
        )
    })
    .unwrap();
    assert!(seg_out.diagnostics.is_empty(), "{:?}", seg_out.diagnostics);
    let seg_lbl = seg_out
        .scene
        .iter_leaves()
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "HitSeg" => Some(t),
            _ => None,
        })
        .expect("expected HitSeg label");
    assert_eq!(
        (seg_lbl.anchor, seg_lbl.baseline),
        (ChartTextAnchor::Start, ChartTextBaseline::CapCenter),
        "downstream label must avoid merged lineOverlay polyline segment by shifting from N to E"
    );
    assert!(seg_lbl.position.x.get() > base_lbl.position.x.get());
    assert!(seg_lbl.position.y.get() > base_lbl.position.y.get());

    // Case B (rects.extend): isolated single-point lineOverlay (0 polyline segments, 1 Square marker rect)
    // sits directly inside the preferred N slot -> downstream label shifts off N to E (Start/CapCenter).
    let mut rect_only_overlay = primary_overlay(vec![None, Some(n_slot_val), None]);
    rect_only_overlay.marker = SeriesMarker::Square;
    let rect_marks = [ChartMark::LineOverlay(rect_only_overlay), pm_mark("HitMkr")];
    let rect_out = render_cartesian_frame_with(&frame, vp, &theme, &shaper, |ctx| {
        finalize_overlay_marks_and_collisions(
            ctx,
            &rect_marks,
            AxisLimitKind::Explicit,
            "chart labels overlap",
            &mut [],
            &SeriesObstacles::default(),
            crate::charts::marks::PrimaryOverlayContext::default(),
        )
    })
    .unwrap();
    assert!(
        rect_out.diagnostics.is_empty(),
        "{:?}",
        rect_out.diagnostics
    );
    assert!(
        !clipped_children(&rect_out.scene.primitives)
            .iter()
            .any(|p| matches!(p, ChartPrimitive::Path { .. })),
        "isolated point must emit zero polyline Path segments"
    );
    let rect_lbl = rect_out
        .scene
        .iter_leaves()
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "HitMkr" => Some(t),
            _ => None,
        })
        .expect("expected HitMkr label");
    assert_eq!(
        (rect_lbl.anchor, rect_lbl.baseline),
        (ChartTextAnchor::Start, ChartTextBaseline::CapCenter),
        "downstream label must avoid merged lineOverlay marker rect by shifting from N to E"
    );
    assert!(rect_lbl.position.x.get() > base_lbl.position.x.get());
    assert!(rect_lbl.position.y.get() > base_lbl.position.y.get());
}

#[test]
fn c07_scenario_9c_crowded_line_overlay_value_labels_emit_chart_label_collision() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(180.0), pt(120.0)).unwrap();

    // Stack 4 identical primary overlays with long formatted showValues labels at the exact same point.
    let mut marks = Vec::new();
    for _ in 0..4 {
        let mut lo = primary_overlay(vec![Some(50.0), Some(50.0), Some(50.0)]);
        lo.show_values = true;
        marks.push(ChartMark::LineOverlay(lo));
    }
    let tb = TimelineBarsInput {
        style: crate::spec::BarStyle::Bar,
        categories: ["A", "B", "C"].into_iter().map(str::to_owned).collect(),
        values: vec![10.0, 10.0, 10.0],
        forecast_start: None,
        actual_color: None,
        forecast_color: None,
        actual_label: None,
        forecast_label: None,
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("${:,.2f}M").unwrap()),
        y_lim: Some((0.0, 100.0)),
        value_label_mode: crate::charts::ValueLabelMode::None,
        value_labels: None,
        category_tick_step: None,
        legend_loc: None,
        legend_ncol: None,
        marks,
        chrome: crate::charts::CartesianChrome::default(),
        highlights: Vec::new(),
    };
    let out = render_timeline_bars(&tb, vp, &theme, &shaper).unwrap();
    let coll = out
        .diagnostics
        .iter()
        .find(|d| d.code == DiagnosticCode::ChartLabelCollision)
        .expect("expected CHART_LABEL_COLLISION on crowded lineOverlay value labels");
    assert_eq!(coll.severity, Severity::Error);
}

#[test]
fn c07_scenario_10_noop_parity_without_line_overlay() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(420.0), pt(240.0)).unwrap();

    let tb = TimelineBarsInput {
        style: crate::spec::BarStyle::Bar,
        categories: ["FY22", "FY23", "FY24E"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        values: vec![100.0, 130.0, 165.0],
        forecast_start: Some(2),
        actual_color: None,
        forecast_color: None,
        actual_label: None,
        forecast_label: None,
        axis_label: Some("Revenue ($M)".to_owned()),
        value_fmt: Some(ValueFormatSpec::parse("${:.0f}M").unwrap()),
        y_lim: None,
        value_label_mode: crate::charts::ValueLabelMode::Outside,
        value_labels: None,
        category_tick_step: None,
        legend_loc: None,
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::CartesianChrome::default(),
        highlights: Vec::new(),
    };
    let a = render_timeline_bars(&tb, vp, &theme, &shaper).unwrap();
    let b = render_timeline_bars(&tb, vp, &theme, &shaper).unwrap();
    assert_eq!(a.scene, b.scene);
    assert_eq!(a.diagnostics, b.diagnostics);
    // Right margin without secondary axis equals exact `pad_outer` (6.0pt regular).
    let right_margin = 420.0 - f64::from(a.scene.plot_box.right().unwrap().get());
    assert!((right_margin - 6.0).abs() < 1e-4);
}

#[test]
fn overlay_polish_scenario_5_primary_label_polyline_backdrop_and_contrast_gating() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    // Custom theme where callout_fill is dark while marker_halo_color is light so a dark-tinted
    // forecast label passes over marker_halo_color but must re-gate over callout_fill.
    let mut theme = sample_theme();
    theme.marker_halo_color = rgb(255, 255, 255);
    theme.callout_fill = rgb(24, 32, 48);
    theme.label_color = rgb(248, 250, 252);
    theme.forecast_color = rgb(20, 40, 90);
    let vp = ChartViewport::new(pt(420.0), pt(240.0)).unwrap();

    // (a) Bar 1's label sits right above value 50 (~51.5..55.5 in data space); a markerless primary
    // overlay running horizontally at 53.0 passes straight through bar 1's label interior.
    let mut ov = primary_overlay(vec![Some(53.0), Some(53.0), Some(53.0)]);
    ov.marker = SeriesMarker::None;
    let spec = TimelineBarsInput {
        style: crate::spec::BarStyle::Bar,
        categories: ["A", "B", "C"].into_iter().map(str::to_owned).collect(),
        values: vec![20.0, 50.0, 20.0],
        forecast_start: Some(1),
        actual_color: None,
        forecast_color: None,
        actual_label: None,
        forecast_label: None,
        axis_label: None,
        value_fmt: None,
        y_lim: Some((0.0, 100.0)),
        value_label_mode: crate::charts::ValueLabelMode::Outside,
        value_labels: None,
        category_tick_step: None,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: vec![ChartMark::LineOverlay(ov)],
        chrome: crate::charts::CartesianChrome::default(),
        highlights: Vec::new(),
    };
    let out = render_timeline_bars(&spec, vp, &theme, &shaper).unwrap();
    assert!(out.diagnostics.is_empty(), "{:?}", out.diagnostics);

    let clip_idx = out
        .scene
        .primitives
        .iter()
        .position(|p| matches!(p, ChartPrimitive::ClipRect { .. }))
        .unwrap();
    let unclipped: Vec<_> =
        ChartPrimitive::iter_leaves(&out.scene.primitives[clip_idx + 1..]).collect();
    let first_text_idx = unclipped
        .iter()
        .position(|p| matches!(p, ChartPrimitive::Text(_)))
        .unwrap();
    let backdrops: Vec<_> = unclipped[..first_text_idx]
        .iter()
        .filter_map(|p| match p {
            ChartPrimitive::Rect {
                rect,
                radius,
                fill,
                stroke,
            } => Some((*rect, *radius, *fill, *stroke)),
            _ => None,
        })
        .collect();
    assert_eq!(
        backdrops.len(),
        1,
        "expected exactly 1 calloutFill backdrop prepended before all primary texts, got {backdrops:?}"
    );
    let (bd_rect, bd_radius, bd_fill, bd_stroke) = backdrops[0];
    assert_eq!(bd_radius, pt(1.5));
    assert_eq!(bd_fill, Some(theme.callout_fill));
    assert!(bd_stroke.is_none());

    let text_50 = unclipped
        .iter()
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "50" => Some(t),
            _ => None,
        })
        .unwrap();
    let raw_50 = measure_chart_text_aabb(&shaper, &theme.font_families, text_50);
    let expected_bd = crate::charts::marks::expand_label_backdrop(Aabb::from_rect(raw_50), false)
        .to_rect("expected")
        .unwrap();
    assert_eq!(bd_rect, expected_bd);
    assert!(
        contrast_ratio_over_bg(text_50.color, theme.callout_fill) >= 3.0,
        "backed primary label color {:?} must meet WCAG >= 3.0 over callout_fill {:?}",
        text_50.color,
        theme.callout_fill
    );
    assert_eq!(text_50.color, theme.label_color);

    // (b) Adjacent primary bar labels whose expanded backdrops touch/overlap (raw text bounds clear)
    // do not trigger false `label_pairs` collisions, and all backdrops sit strictly before all Texts.
    let mut adj_ov = primary_overlay(vec![Some(53.0), Some(53.0), Some(53.0), Some(53.0)]);
    adj_ov.marker = SeriesMarker::None;
    let adj_spec = TimelineBarsInput {
        style: crate::spec::BarStyle::Bar,
        categories: ["A", "B", "C", "D"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        values: vec![20.0, 50000.0 / 1000.0, 50000.0 / 1000.0, 20.0],
        forecast_start: None,
        actual_color: None,
        forecast_color: None,
        actual_label: None,
        forecast_label: None,
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("${:,.2f}M").unwrap()),
        y_lim: Some((0.0, 100.0)),
        value_label_mode: crate::charts::ValueLabelMode::Outside,
        value_labels: None,
        category_tick_step: None,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: vec![ChartMark::LineOverlay(adj_ov)],
        chrome: crate::charts::CartesianChrome::default(),
        highlights: Vec::new(),
    };
    let tight_vp = ChartViewport::new(pt(170.0), pt(240.0)).unwrap();
    let adj_out = render_timeline_bars(&adj_spec, tight_vp, &theme, &shaper).unwrap();
    assert!(
        adj_out.diagnostics.is_empty(),
        "touching expanded primary backdrops must not cause false label_pairs collision: {:?}",
        adj_out.diagnostics
    );
    let adj_clip_idx = adj_out
        .scene
        .primitives
        .iter()
        .position(|p| matches!(p, ChartPrimitive::ClipRect { .. }))
        .unwrap();
    let adj_unclipped: Vec<_> =
        ChartPrimitive::iter_leaves(&adj_out.scene.primitives[adj_clip_idx + 1..]).collect();
    let adj_first_text = adj_unclipped
        .iter()
        .position(|p| matches!(p, ChartPrimitive::Text(_)))
        .unwrap();
    let adj_bds: Vec<Aabb> = adj_unclipped[..adj_first_text]
        .iter()
        .filter_map(|p| match p {
            ChartPrimitive::Rect { rect, .. } => Some(Aabb::from_rect(*rect)),
            _ => None,
        })
        .collect();
    assert_eq!(adj_bds.len(), 2, "expected 2 adjacent primary backdrops");
    assert!(
        adj_bds[0].overlaps(adj_bds[1]),
        "expected expanded backdrops to overlap so label_pairs immunity is falsifiably exercised: {adj_bds:?}"
    );

    // (c) `growthArrow` stem gap-breaking uses the upgraded expanded primary backdrop in `hard_obstacles`
    // (`pad_y = 0.75pt` + `SEGMENT_BREAK_PAD_ALONG_PT = 1.5pt` = `2.25pt` beyond raw text bounds).
    let mut ga_ov = primary_overlay(vec![Some(53.0), Some(53.0), Some(53.0)]);
    ga_ov.marker = SeriesMarker::None;
    let ga_spec = TimelineBarsInput {
        style: crate::spec::BarStyle::Bar,
        categories: ["A", "B", "C"].into_iter().map(str::to_owned).collect(),
        values: vec![20.0, 50.0, 90.0],
        forecast_start: None,
        actual_color: None,
        forecast_color: None,
        actual_label: None,
        forecast_label: None,
        axis_label: None,
        value_fmt: None,
        y_lim: Some((0.0, 100.0)),
        value_label_mode: crate::charts::ValueLabelMode::Outside,
        value_labels: None,
        category_tick_step: None,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: vec![
            ChartMark::LineOverlay(ga_ov),
            ChartMark::GrowthArrow(GrowthArrowMark {
                start_index: 1,
                end_index: 2,
                start_series_index: None,
                end_series_index: None,
                start_value: 20.0,
                end_value: 90.0,
                label: "+70".to_owned(),
                color: None,
                style: crate::spec::GrowthArrowStyle::Pill,
            }),
        ],
        chrome: crate::charts::CartesianChrome::default(),
        highlights: Vec::new(),
    };
    let ga_out = render_timeline_bars(&ga_spec, vp, &theme, &shaper).unwrap();
    assert!(ga_out.diagnostics.is_empty(), "{:?}", ga_out.diagnostics);
    let ga_clip_idx = ga_out
        .scene
        .primitives
        .iter()
        .position(|p| matches!(p, ChartPrimitive::ClipRect { .. }))
        .unwrap();
    let ga_unclipped: Vec<_> =
        ChartPrimitive::iter_leaves(&ga_out.scene.primitives[ga_clip_idx + 1..]).collect();
    let ChartPrimitive::Rect { rect: pill_50, .. } = *ga_unclipped[0] else {
        panic!("expected primary label backdrop at unclipped[0]");
    };
    let pill_50_aabb = Aabb::from_rect(pill_50);
    let ga_path = ga_unclipped
        .iter()
        .find_map(|p| match p {
            ChartPrimitive::Path { commands, .. } => Some(commands.as_slice()),
            _ => None,
        })
        .expect("expected growthArrow Path");
    let mut prev: Option<(f64, f64)> = None;
    let mut stem_pieces = Vec::new();
    for cmd in ga_path {
        match *cmd {
            PathCommand::MoveTo(p) => prev = Some((f64::from(p.x.get()), f64::from(p.y.get()))),
            PathCommand::LineTo(p) => {
                let cur = (f64::from(p.x.get()), f64::from(p.y.get()));
                if let Some(a) = prev
                    && (a.0 - cur.0).abs() < 1e-4
                    && a.0 > pill_50_aabb.left
                    && a.0 < pill_50_aabb.right
                {
                    stem_pieces.push((a.1.min(cur.1), a.1.max(cur.1)));
                }
                prev = Some(cur);
            }
            PathCommand::CubicTo { .. } | PathCommand::Close => {}
        }
    }
    assert!(
        stem_pieces.len() >= 2,
        "expected growthArrow stem to break around expanded primary backdrop: {stem_pieces:?}"
    );
    for (top, bot) in stem_pieces {
        assert!(
            bot <= pill_50_aabb.top - 1.5 + 0.05 || top >= pill_50_aabb.bottom + 1.5 - 0.05,
            "stem piece ({top}, {bot}) must respect expanded backdrop {pill_50_aabb:?} + 1.5pt"
        );
    }

    // (d) Already-backed `multiScenarioLines` early-ending label intersected by a primary
    // `lineOverlay` segment emits NO duplicate/double-expanded backdrop and re-gates text color.
    let mut msl_theme = sample_theme();
    msl_theme.marker_halo_color = rgb(255, 255, 255);
    msl_theme.callout_fill = rgb(24, 32, 48);
    msl_theme.label_color = rgb(248, 250, 252);
    // Series 0 ends early at slot 1 (`val = 50`) while dense crossing series force its early label
    // to emit an opaque backdrop `Rect` in `emit_early_label_with_backdrop`.
    let make_msl = |marks: Vec<ChartMark>| MultiScenarioLinesInput {
        interpolation: crate::spec::LineInterpolation::Linear,
        categories: ["A", "B", "C"].into_iter().map(str::to_owned).collect(),
        series: vec![
            LineSeriesInput {
                name: "Early".to_owned(),
                values: vec![Some(50.0), Some(50.0), None],
                color: Some(rgb(20, 40, 90)),
                line_style: None,
                marker: SeriesMarker::None,
                emphasis: crate::spec::SeriesEmphasis::Secondary,
                marker_placement: None,
            },
            LineSeriesInput {
                name: "CrossHi".to_owned(),
                values: vec![Some(53.0), Some(53.0), Some(53.0)],
                color: Some(rgb(120, 120, 120)),
                line_style: None,
                marker: SeriesMarker::None,
                emphasis: crate::spec::SeriesEmphasis::Secondary,
                marker_placement: None,
            },
            LineSeriesInput {
                name: "CrossLo".to_owned(),
                values: vec![Some(47.0), Some(47.0), Some(47.0)],
                color: Some(rgb(120, 120, 120)),
                line_style: None,
                marker: SeriesMarker::None,
                emphasis: crate::spec::SeriesEmphasis::Secondary,
                marker_placement: None,
            },
            LineSeriesInput {
                name: "CrossMid".to_owned(),
                values: vec![Some(50.0), Some(50.0), Some(50.0)],
                color: Some(rgb(120, 120, 120)),
                line_style: None,
                marker: SeriesMarker::None,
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
        end_labels: EndLabelMode::Name,
        category_tick_step: None,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks,
        chrome: crate::charts::CartesianChrome::default(),
    };
    let msl_base = render_multi_scenario_lines(&make_msl(vec![]), vp, &msl_theme, &shaper).unwrap();
    let base_clip = msl_base
        .scene
        .primitives
        .iter()
        .position(|p| matches!(p, ChartPrimitive::ClipRect { .. }))
        .unwrap();
    let base_rects: Vec<_> =
        ChartPrimitive::iter_leaves(&msl_base.scene.primitives[base_clip + 1..])
            .filter_map(|p| match p {
                ChartPrimitive::Rect { rect, .. } => Some(*rect),
                _ => None,
            })
            .collect();
    assert_eq!(
        base_rects.len(),
        1,
        "precondition: early-ending label must already have 1 backdrop before lineOverlay"
    );
    let early_rect = base_rects[0];
    let plot = msl_base.scene.plot_box;
    let mid_y = f64::from(early_rect.y().get()) + 0.5 * f64::from(early_rect.height().get());
    let frac = (f64::from(plot.bottom().unwrap().get()) - mid_y) / f64::from(plot.height().get());
    let ov_val = (frac * 100.0).clamp(1.0, 99.0);
    let mut msl_ov = primary_overlay(vec![Some(ov_val), Some(ov_val), Some(ov_val)]);
    msl_ov.marker = SeriesMarker::None;
    let msl_with = render_multi_scenario_lines(
        &make_msl(vec![ChartMark::LineOverlay(msl_ov)]),
        vp,
        &msl_theme,
        &shaper,
    )
    .unwrap();
    assert!(
        msl_with.diagnostics.is_empty(),
        "{:?}",
        msl_with.diagnostics
    );
    let with_clip = msl_with
        .scene
        .primitives
        .iter()
        .position(|p| matches!(p, ChartPrimitive::ClipRect { .. }))
        .unwrap();
    let with_rects: Vec<_> =
        ChartPrimitive::iter_leaves(&msl_with.scene.primitives[with_clip + 1..])
            .filter_map(|p| match p {
                ChartPrimitive::Rect { rect, .. } => Some(*rect),
                _ => None,
            })
            .collect();
    assert_eq!(
        with_rects, base_rects,
        "already-backed early-ending label must not get a duplicate or double-expanded backdrop"
    );
    let early_text = ChartPrimitive::iter_leaves(&msl_with.scene.primitives[with_clip + 1..])
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "Early" => Some(t),
            _ => None,
        })
        .unwrap();
    assert!(
        contrast_ratio_over_bg(early_text.color, msl_theme.callout_fill) >= 3.0,
        "already-backed early-ending label color {:?} must be re-gated against callout_fill {:?}",
        early_text.color,
        msl_theme.callout_fill
    );
    assert_eq!(early_text.color, msl_theme.label_color);

    // (e) Unoccluded lineOverlay leaves zero backdrop Rects in unclipped primitives.
    let mut clear_ov = primary_overlay(vec![Some(90.0), Some(90.0), Some(90.0)]);
    clear_ov.marker = SeriesMarker::None;
    let clear_spec = TimelineBarsInput {
        marks: vec![ChartMark::LineOverlay(clear_ov)],
        ..spec
    };
    let clear_out = render_timeline_bars(&clear_spec, vp, &theme, &shaper).unwrap();
    assert!(clear_out.diagnostics.is_empty());
    let clear_clip = clear_out
        .scene
        .primitives
        .iter()
        .position(|p| matches!(p, ChartPrimitive::ClipRect { .. }))
        .unwrap();
    assert!(
        !ChartPrimitive::iter_leaves(&clear_out.scene.primitives[clear_clip + 1..])
            .any(|p| matches!(p, ChartPrimitive::Rect { .. }))
    );
}

#[test]
fn overlay_polish_scenario_6_primary_label_marker_overlap_emits_diagnostic_singular_and_plural() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(420.0), pt(240.0)).unwrap();

    // Resolvable tall bar (50.0) with marker at 55.0 now relocates cleanly inside bar crown (0 diagnostics).
    let mut ov_resolvable = primary_overlay(vec![Some(90.0), Some(55.0), Some(90.0)]);
    ov_resolvable.marker = SeriesMarker::Circle;
    let spec_resolvable = TimelineBarsInput {
        style: crate::spec::BarStyle::Bar,
        categories: ["A", "B", "C"].into_iter().map(str::to_owned).collect(),
        values: vec![20.0, 50.0, 20.0],
        forecast_start: None,
        actual_color: None,
        forecast_color: None,
        actual_label: None,
        forecast_label: None,
        axis_label: None,
        value_fmt: None,
        y_lim: Some((0.0, 100.0)),
        value_label_mode: crate::charts::ValueLabelMode::Outside,
        value_labels: None,
        category_tick_step: None,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: vec![ChartMark::LineOverlay(ov_resolvable)],
        chrome: crate::charts::CartesianChrome::default(),
        highlights: Vec::new(),
    };
    let out_resolvable = render_timeline_bars(&spec_resolvable, vp, &theme, &shaper).unwrap();
    assert!(
        out_resolvable.diagnostics.is_empty(),
        "expected resolvable 50.0/55.0 marker overlap to relocate cleanly: {:?}",
        out_resolvable.diagnostics
    );
    let lbl_50 = out_resolvable
        .scene
        .iter_leaves()
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "50" => Some(t),
            _ => None,
        })
        .expect("expected bar label 50");
    assert_eq!(lbl_50.baseline, ChartTextBaseline::Hanging);

    // Unresolvable singular & plural: 9 narrow bars with `$88.00M` wider than `bar_w` (Candidate A
    // fails) and interior neighbors at 96.0 blocking Candidate B outward shift via `hard_obstacles`.
    let make_unresolvable = |vals: Vec<f64>, ov_vals: Vec<Option<f64>>| {
        let mut ov = primary_overlay(ov_vals);
        ov.marker = SeriesMarker::Circle;
        TimelineBarsInput {
            style: crate::spec::BarStyle::Bar,
            categories: ["A", "B", "C", "D", "E", "F", "G", "H", "I"]
                .into_iter()
                .map(str::to_owned)
                .collect(),
            values: vals,
            forecast_start: None,
            actual_color: None,
            forecast_color: None,
            actual_label: None,
            forecast_label: None,
            axis_label: None,
            value_fmt: Some(ValueFormatSpec::parse("${:.2f}M").unwrap()),
            y_lim: Some((0.0, 100.0)),
            value_label_mode: crate::charts::ValueLabelMode::Outside,
            value_labels: None,
            category_tick_step: None,
            legend_loc: Some(ChartLegendLoc::None),
            legend_ncol: None,
            marks: vec![ChartMark::LineOverlay(ov)],
            chrome: crate::charts::CartesianChrome::default(),
            highlights: Vec::new(),
        }
    };
    let tight_vp = ChartViewport::new(pt(300.0), pt(180.0)).unwrap();
    let find_unclipped_text = |out: &crate::charts::ChartOutput, content: &str| {
        let ci = out
            .scene
            .primitives
            .iter()
            .position(|p| matches!(p, ChartPrimitive::ClipRect { .. }))
            .unwrap();
        ChartPrimitive::iter_leaves(&out.scene.primitives[ci + 1..])
            .find_map(|p| match p {
                ChartPrimitive::Text(t) if t.content == content => Some(t.clone()),
                _ => None,
            })
            .unwrap_or_else(|| panic!("expected unclipped text {content:?}"))
    };
    let base_vals = vec![20.0, 96.0, 88.0, 96.0, 20.0, 40.0, 60.0, 40.0, 20.0];
    let base_one = render_timeline_bars(
        &TimelineBarsInput {
            marks: Vec::new(),
            ..make_unresolvable(base_vals.clone(), vec![None; 9])
        },
        tight_vp,
        &theme,
        &shaper,
    )
    .unwrap();
    assert!(
        base_one.diagnostics.is_empty(),
        "baseline without overlay must be collision-free: {:?}",
        base_one.diagnostics
    );
    let base_lbl_88 = find_unclipped_text(&base_one, "$88.00M");
    let base_lbl_aabb = Aabb::from_rect(measure_chart_text_aabb(
        &shaper,
        &theme.font_families,
        &base_lbl_88,
    ));
    let bpb = base_one.scene.plot_box;
    let marker_val = 100.0
        * (f64::from(bpb.bottom().unwrap().get())
            - 0.5 * (base_lbl_aabb.top + base_lbl_aabb.bottom))
        / f64::from(bpb.height().get());
    let spec_one = make_unresolvable(
        base_vals,
        vec![
            None,
            None,
            Some(marker_val),
            None,
            None,
            None,
            None,
            None,
            None,
        ],
    );
    let out_one = render_timeline_bars(&spec_one, tight_vp, &theme, &shaper).unwrap();
    let diag_one = out_one
        .diagnostics
        .iter()
        .find(|d| d.code == DiagnosticCode::ChartLabelCollision)
        .unwrap_or_else(|| {
            panic!(
                "expected ChartLabelCollision; base={base_lbl_aabb:?}, marker_val={marker_val}, moved={:?}, pb={bpb:?}",
                find_unclipped_text(&out_one, "$88.00M")
            )
        });
    assert_eq!(diag_one.severity, Severity::Error);
    assert!(
        diag_one
            .message
            .contains("1 label overlapping lineOverlay markers [\"$88.00M\"]"),
        "unexpected message: {}",
        diag_one.message
    );
    // Unresolvable marker-occluded primary label must NOT receive a backdrop pill and stays unmoved.
    let clip_idx = out_one
        .scene
        .primitives
        .iter()
        .position(|p| matches!(p, ChartPrimitive::ClipRect { .. }))
        .unwrap();
    let has_backdrop = ChartPrimitive::iter_leaves(&out_one.scene.primitives[clip_idx + 1..])
        .any(|p| matches!(p, ChartPrimitive::Rect { .. }));
    assert!(
        !has_backdrop,
        "unresolvable marker-occluded primary label must not emit a backdrop pill"
    );
    assert_eq!(
        find_unclipped_text(&out_one, "$88.00M").position,
        base_lbl_88.position
    );

    // Unresolvable plural: slots 2 and 6 both overlap markers and cannot relocate inside or outward.
    let spec_two = make_unresolvable(
        vec![20.0, 96.0, 88.0, 96.0, 20.0, 96.0, 88.0, 96.0, 20.0],
        vec![
            None,
            None,
            Some(marker_val),
            None,
            None,
            None,
            Some(marker_val),
            None,
            None,
        ],
    );
    let out_two = render_timeline_bars(&spec_two, tight_vp, &theme, &shaper).unwrap();
    let diag_two = out_two
        .diagnostics
        .iter()
        .find(|d| d.code == DiagnosticCode::ChartLabelCollision)
        .expect(
            "expected ChartLabelCollision for 2 unresolvable primary labels overlapping markers",
        );
    assert!(
        diag_two
            .message
            .contains("2 labels overlapping lineOverlay markers [\"$88.00M\", \"$88.00M\"]"),
        "unexpected message: {}",
        diag_two.message
    );
}

#[test]
fn bar_label_relocation_scenarios_1_2_and_3() {
    use crate::charts::theme::choose_contrasting_color;
    use crate::charts::{
        BarSeriesInput, LineSeriesInput, ReferenceLineMark, StackedTimelineBarsInput,
        VarianceBridgeInput, VarianceBridgeStepInput, render_grouped_bars,
        render_stacked_timeline_bars, render_variance_bridge,
    };
    use crate::spec::BridgeStepKind;

    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(440.0), pt(260.0)).unwrap();

    let find_text = |out: &crate::charts::ChartOutput, s: &str| {
        let ci = out
            .scene
            .primitives
            .iter()
            .position(|p| matches!(p, ChartPrimitive::ClipRect { .. }))
            .unwrap();
        ChartPrimitive::iter_leaves(&out.scene.primitives[ci + 1..])
            .find_map(|p| match p {
                ChartPrimitive::Text(t) if t.content == s => Some(t.clone()),
                _ => None,
            })
            .unwrap_or_else(|| panic!("missing unclipped text {s:?}"))
    };
    fn clipped_of(out: &crate::charts::ChartOutput) -> Vec<&ChartPrimitive> {
        out.scene
            .primitives
            .iter()
            .find_map(|p| match p {
                ChartPrimitive::ClipRect { children, .. } => {
                    Some(ChartPrimitive::iter_leaves(children).collect())
                }
                _ => None,
            })
            .expect("expected ClipRect")
    }

    // Scenario 1a: timelineBars Above + Below flip inside crown with WCAG contrast; sibling stays untouched;
    // downstream referenceLine breaks around the relocated inside box (not the old outside box).
    let dark_fill = rgb(20, 40, 80);
    let light_fill = rgb(235, 240, 248);
    let ref_color = rgb(180, 30, 30);
    let mut ov_pos = primary_overlay(vec![Some(90.0), Some(65.0), Some(90.0)]);
    ov_pos.marker = SeriesMarker::Circle;
    let base_tb = TimelineBarsInput {
        style: crate::spec::BarStyle::Bar,
        categories: ["A", "B", "C"].into_iter().map(str::to_owned).collect(),
        values: vec![20.0, 60.0, 25.0],
        forecast_start: None,
        actual_color: Some(dark_fill),
        forecast_color: None,
        actual_label: None,
        forecast_label: None,
        axis_label: None,
        value_fmt: None,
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
    let out_base_tb = render_timeline_bars(&base_tb, vp, &theme, &shaper).unwrap();
    let tb_dark = TimelineBarsInput {
        marks: vec![ChartMark::LineOverlay(ov_pos.clone())],
        ..base_tb.clone()
    };
    let out_dark = render_timeline_bars(&tb_dark, vp, &theme, &shaper).unwrap();
    assert!(
        out_dark.diagnostics.is_empty(),
        "{:?}",
        out_dark.diagnostics
    );
    // Unaffected siblings unchanged bit-for-bit.
    assert_eq!(find_text(&out_dark, "20"), find_text(&out_base_tb, "20"));
    assert_eq!(find_text(&out_dark, "25"), find_text(&out_base_tb, "25"));
    let relocated_60 = find_text(&out_dark, "60");
    assert_eq!(relocated_60.baseline, ChartTextBaseline::Hanging);
    assert_eq!(
        relocated_60.color,
        choose_contrasting_color(
            dark_fill,
            theme.marker_halo_color,
            theme.label_color,
            theme.marker_halo_color,
        )
    );
    assert_eq!(relocated_60.color, theme.marker_halo_color);

    // Check referenceLine placed right through the relocated inside box splits into >= 2 segments.
    let reloc_box = Aabb::from_rect(measure_chart_text_aabb(
        &shaper,
        &theme.font_families,
        &relocated_60,
    ));
    let pb = out_dark.scene.plot_box;
    let reloc_mid_y = 0.5 * (reloc_box.top + reloc_box.bottom);
    let reloc_val = 100.0 * (f64::from(pb.bottom().unwrap().get()) - reloc_mid_y)
        / f64::from(pb.height().get());
    let tb_with_ref = TimelineBarsInput {
        marks: vec![
            ChartMark::LineOverlay(ov_pos.clone()),
            ChartMark::ReferenceLine(ReferenceLineMark {
                value: reloc_val,
                label: None,
                label_placement: None,
                color: Some(ref_color),
                line_style: Some(StrokeStyle::Solid),
            }),
        ],
        ..base_tb.clone()
    };
    let out_ref = render_timeline_bars(&tb_with_ref, vp, &theme, &shaper).unwrap();
    assert!(out_ref.diagnostics.is_empty(), "{:?}", out_ref.diagnostics);
    let ref_segs = clipped_of(&out_ref)
        .iter()
        .filter(|p| matches!(p, ChartPrimitive::Line { stroke, .. } if stroke.color == ref_color))
        .count();
    assert!(
        ref_segs >= 2,
        "referenceLine through relocated bar label must gap-break (got {ref_segs} segment(s))"
    );

    // Light bar fill chooses dark label_color inside bar crown.
    let tb_light = TimelineBarsInput {
        actual_color: Some(light_fill),
        marks: vec![ChartMark::LineOverlay(ov_pos)],
        ..base_tb
    };
    let out_light = render_timeline_bars(&tb_light, vp, &theme, &shaper).unwrap();
    assert!(
        out_light.diagnostics.is_empty(),
        "{:?}",
        out_light.diagnostics
    );
    assert_eq!(find_text(&out_light, "60").color, theme.label_color);

    // Negative bar (`Below`) flips inside bottom crown with Alphabetic baseline.
    let mut ov_neg = primary_overlay(vec![Some(-10.0), Some(-65.0), Some(-10.0)]);
    ov_neg.marker = SeriesMarker::Circle;
    let tb_neg = TimelineBarsInput {
        style: crate::spec::BarStyle::Bar,
        categories: ["A", "B", "C"].into_iter().map(str::to_owned).collect(),
        values: vec![-20.0, -60.0, -25.0],
        forecast_start: None,
        actual_color: Some(dark_fill),
        forecast_color: None,
        actual_label: None,
        forecast_label: None,
        axis_label: None,
        value_fmt: None,
        y_lim: Some((-100.0, 0.0)),
        value_label_mode: crate::charts::ValueLabelMode::Outside,
        value_labels: None,
        category_tick_step: None,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: vec![ChartMark::LineOverlay(ov_neg)],
        chrome: crate::charts::CartesianChrome::default(),
        highlights: Vec::new(),
    };
    let out_neg = render_timeline_bars(&tb_neg, vp, &theme, &shaper).unwrap();
    assert!(out_neg.diagnostics.is_empty(), "{:?}", out_neg.diagnostics);
    let lbl_neg = find_text(&out_neg, "-60");
    assert_eq!(lbl_neg.baseline, ChartTextBaseline::Alphabetic);
    assert_eq!(lbl_neg.color, theme.marker_halo_color);

    // Scenario 1b: stackedTimelineBars uses outermost drawn segment color/height;
    // tall top segment fits inside (dark color -> white text), thin top segment shifts outward (Scenario 2).
    let mut ov_stk = primary_overlay(vec![Some(90.0), Some(65.0), Some(90.0)]);
    ov_stk.marker = SeriesMarker::Circle;
    let stk_tall = StackedTimelineBarsInput {
        end_labels: crate::spec::EndLabelMode::None,
        categories: ["A", "B", "C"].into_iter().map(str::to_owned).collect(),
        series: vec![
            BarSeriesInput {
                name: "Bot".to_owned(),
                values: vec![10.0, 20.0, 10.0],
                color: Some(light_fill),
                value_labels: None,
            },
            BarSeriesInput {
                name: "Top".to_owned(),
                values: vec![10.0, 40.0, 10.0],
                color: Some(dark_fill),
                value_labels: None,
            },
        ],
        forecast_start: None,
        axis_label: None,
        value_fmt: None,
        y_lim: Some((0.0, 100.0)),
        show_totals: true,
        segment_labels: crate::spec::SegmentLabelMode::None,
        category_tick_step: None,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: vec![ChartMark::LineOverlay(ov_stk.clone())],
        chrome: crate::charts::CartesianChrome::default(),
        total_labels: None,
    };
    let out_stk_tall = render_stacked_timeline_bars(&stk_tall, vp, &theme, &shaper).unwrap();
    assert!(
        out_stk_tall.diagnostics.is_empty(),
        "{:?}",
        out_stk_tall.diagnostics
    );
    let stk_lbl_tall = find_text(&out_stk_tall, "60");
    assert_eq!(stk_lbl_tall.baseline, ChartTextBaseline::Hanging);
    assert_eq!(stk_lbl_tall.color, theme.marker_halo_color);

    // Thin top segment (value 2 out of 60): Candidate A must fail, Candidate B shifts outward (Alphabetic).
    let stk_thin = StackedTimelineBarsInput {
        series: vec![
            BarSeriesInput {
                name: "Bot".to_owned(),
                values: vec![10.0, 58.0, 10.0],
                color: Some(light_fill),
                value_labels: None,
            },
            BarSeriesInput {
                name: "Top".to_owned(),
                values: vec![10.0, 2.0, 10.0],
                color: Some(dark_fill),
                value_labels: None,
            },
        ],
        ..stk_tall
    };
    let out_stk_thin = render_stacked_timeline_bars(&stk_thin, vp, &theme, &shaper).unwrap();
    assert!(
        out_stk_thin.diagnostics.is_empty(),
        "{:?}",
        out_stk_thin.diagnostics
    );
    let stk_lbl_thin = find_text(&out_stk_thin, "60");
    assert_eq!(stk_lbl_thin.baseline, ChartTextBaseline::Alphabetic);
    assert_eq!(stk_lbl_thin.color, theme.label_color);

    // Scenario 1c: groupedBars single-series (wide bar) & varianceBridge flip inside crown.
    let mut ov_gb = primary_overlay(vec![Some(90.0), Some(65.0), Some(90.0)]);
    ov_gb.marker = SeriesMarker::Circle;
    let gb = GroupedBarsInput {
        categories: ["A", "B", "C"].into_iter().map(str::to_owned).collect(),
        series: vec![BarSeriesInput {
            name: "Only".to_owned(),
            values: vec![20.0, 60.0, 20.0],
            color: Some(dark_fill),
            value_labels: None,
        }],
        axis_label: None,
        value_fmt: None,
        y_lim: Some((0.0, 100.0)),
        value_label_mode: crate::charts::ValueLabelMode::Outside,
        category_tick_step: None,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: vec![ChartMark::LineOverlay(ov_gb.clone())],
        chrome: crate::charts::CartesianChrome::default(),
    };
    let out_gb = render_grouped_bars(&gb, vp, &theme, &shaper).unwrap();
    assert!(out_gb.diagnostics.is_empty(), "{:?}", out_gb.diagnostics);
    assert_eq!(
        find_text(&out_gb, "60").baseline,
        ChartTextBaseline::Hanging
    );

    let vb = VarianceBridgeInput {
        steps: vec![
            VarianceBridgeStepInput {
                label: "Start".to_owned(),
                kind: BridgeStepKind::Total,
                value: 20.0,
                color: None,
                value_label: None,
            },
            VarianceBridgeStepInput {
                label: "Gain".to_owned(),
                kind: BridgeStepKind::Delta,
                value: 40.0,
                color: None,
                value_label: None,
            },
            VarianceBridgeStepInput {
                label: "End".to_owned(),
                kind: BridgeStepKind::Total,
                value: 20.0,
                color: None,
                value_label: None,
            },
        ],
        total_color: Some(dark_fill),
        positive_color: Some(dark_fill),
        negative_color: None,
        total_label: None,
        positive_label: None,
        negative_label: None,
        axis_label: None,
        value_fmt: None,
        y_lim: Some((0.0, 100.0)),
        value_label_mode: crate::charts::ValueLabelMode::Outside,
        category_tick_step: None,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: vec![ChartMark::LineOverlay(ov_gb)],
        chrome: crate::charts::CartesianChrome::default(),
    };
    let out_vb = render_variance_bridge(&vb, vp, &theme, &shaper).unwrap();
    assert!(out_vb.diagnostics.is_empty(), "{:?}", out_vb.diagnostics);
    assert_eq!(
        find_text(&out_vb, "+40").baseline,
        ChartTextBaseline::Hanging
    );

    // Scenario 2: short bar shifts iteratively past TWO stacked markers + backdrop only when crossing segment.
    let mut ov_m1 = primary_overlay(vec![None, Some(10.0), None]);
    ov_m1.marker = SeriesMarker::Circle;
    let mut ov_m2 = primary_overlay(vec![None, Some(17.0), None]);
    ov_m2.marker = SeriesMarker::Square;
    let tb_two_markers = TimelineBarsInput {
        style: crate::spec::BarStyle::Bar,
        categories: ["A", "B", "C"].into_iter().map(str::to_owned).collect(),
        values: vec![20.0, 5.0, 20.0],
        forecast_start: None,
        actual_color: Some(dark_fill),
        forecast_color: None,
        actual_label: None,
        forecast_label: None,
        axis_label: None,
        value_fmt: None,
        y_lim: Some((0.0, 100.0)),
        value_label_mode: crate::charts::ValueLabelMode::Outside,
        value_labels: None,
        category_tick_step: None,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: vec![ChartMark::LineOverlay(ov_m1), ChartMark::LineOverlay(ov_m2)],
        chrome: crate::charts::CartesianChrome::default(),
        highlights: Vec::new(),
    };
    let out_two_m = render_timeline_bars(&tb_two_markers, vp, &theme, &shaper).unwrap();
    assert!(
        out_two_m.diagnostics.is_empty(),
        "short bar must shift past both stacked markers: {:?}",
        out_two_m.diagnostics
    );
    let lbl_5 = find_text(&out_two_m, "5");
    assert_eq!(lbl_5.baseline, ChartTextBaseline::Alphabetic);
    // No segments in single-point overlays -> zero backdrop pills.
    let clip_idx = out_two_m
        .scene
        .primitives
        .iter()
        .position(|p| matches!(p, ChartPrimitive::ClipRect { .. }))
        .unwrap();
    assert!(
        !ChartPrimitive::iter_leaves(&out_two_m.scene.primitives[clip_idx + 1..])
            .any(|p| matches!(p, ChartPrimitive::Rect { .. })),
        "isolated marker shift must not emit backdrop pill"
    );

    // Adding an unmarked horizontal line right through the relocated `5` label adds a backdrop pill.
    let lbl_5_aabb = Aabb::from_rect(measure_chart_text_aabb(
        &shaper,
        &theme.font_families,
        &lbl_5,
    ));
    let pb2 = out_two_m.scene.plot_box;
    let mid_y_5 = 0.5 * (lbl_5_aabb.top + lbl_5_aabb.bottom);
    let seg_val =
        100.0 * (f64::from(pb2.bottom().unwrap().get()) - mid_y_5) / f64::from(pb2.height().get());
    let mut ov_seg = primary_overlay(vec![Some(seg_val), Some(seg_val), Some(seg_val)]);
    ov_seg.marker = SeriesMarker::None;
    let mut tb_two_with_seg = tb_two_markers;
    tb_two_with_seg.marks.push(ChartMark::LineOverlay(ov_seg));
    let out_two_seg = render_timeline_bars(&tb_two_with_seg, vp, &theme, &shaper).unwrap();
    assert!(
        out_two_seg.diagnostics.is_empty(),
        "{:?}",
        out_two_seg.diagnostics
    );
    let clip_idx_seg = out_two_seg
        .scene
        .primitives
        .iter()
        .position(|p| matches!(p, ChartPrimitive::ClipRect { .. }))
        .unwrap();
    assert!(
        ChartPrimitive::iter_leaves(&out_two_seg.scene.primitives[clip_idx_seg + 1..])
            .any(|p| matches!(p, ChartPrimitive::Rect { fill: Some(f), stroke: None, .. } if *f == theme.callout_fill)),
        "relocated label crossing polyline segment must receive calloutFill backdrop pill"
    );

    // Negative short bar (`Below`) shifts outward downward clearing marker and above-cap ascent.
    let mut ov_neg_short = primary_overlay(vec![None, Some(-10.0), None]);
    ov_neg_short.marker = SeriesMarker::Circle;
    let tb_neg_short = TimelineBarsInput {
        style: crate::spec::BarStyle::Bar,
        categories: ["A", "B", "C"].into_iter().map(str::to_owned).collect(),
        values: vec![-20.0, -5.0, -20.0],
        forecast_start: None,
        actual_color: Some(dark_fill),
        forecast_color: None,
        actual_label: None,
        forecast_label: None,
        axis_label: None,
        value_fmt: None,
        y_lim: Some((-100.0, 0.0)),
        value_label_mode: crate::charts::ValueLabelMode::Outside,
        value_labels: None,
        category_tick_step: None,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: vec![ChartMark::LineOverlay(ov_neg_short)],
        chrome: crate::charts::CartesianChrome::default(),
        highlights: Vec::new(),
    };
    let out_neg_short = render_timeline_bars(&tb_neg_short, vp, &theme, &shaper).unwrap();
    assert!(
        out_neg_short.diagnostics.is_empty(),
        "{:?}",
        out_neg_short.diagnostics
    );
    let lbl_neg_5 = find_text(&out_neg_short, "-5");
    assert_eq!(lbl_neg_5.baseline, ChartTextBaseline::Hanging);
    let base_neg_short = render_timeline_bars(
        &TimelineBarsInput {
            marks: Vec::new(),
            ..tb_neg_short
        },
        vp,
        &theme,
        &shaper,
    )
    .unwrap();
    assert!(
        lbl_neg_5.position.y > find_text(&base_neg_short, "-5").position.y,
        "Below label on short negative bar must shift downward past marker"
    );

    // Scenario 3: multiScenarioLines (`bar_label_hosts == None`) early-ending label overlapping
    // a lineOverlay marker stays unmoved and emits CHART_LABEL_COLLISION.
    let msl_base = MultiScenarioLinesInput {
        interpolation: crate::spec::LineInterpolation::Linear,
        categories: ["A", "B", "C"].into_iter().map(str::to_owned).collect(),
        series: vec![
            LineSeriesInput {
                name: "Early".to_owned(),
                values: vec![Some(40.0), Some(50.0), None],
                color: None,
                line_style: None,
                marker: SeriesMarker::Circle,
                emphasis: crate::spec::SeriesEmphasis::Secondary,
                marker_placement: None,
            },
            LineSeriesInput {
                name: "Full".to_owned(),
                values: vec![Some(10.0), Some(15.0), Some(20.0)],
                color: None,
                line_style: None,
                marker: SeriesMarker::Circle,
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
        end_labels: EndLabelMode::Name,
        category_tick_step: None,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::CartesianChrome::default(),
    };
    let out_msl_base = render_multi_scenario_lines(&msl_base, vp, &theme, &shaper).unwrap();
    let early_lbl = find_text(&out_msl_base, "Early");
    let early_aabb = Aabb::from_rect(measure_chart_text_aabb(
        &shaper,
        &theme.font_families,
        &early_lbl,
    ));
    let mpb = out_msl_base.scene.plot_box;
    let early_mid_y = 0.5 * (early_aabb.top + early_aabb.bottom);
    let hit_val = 100.0 * (f64::from(mpb.bottom().unwrap().get()) - early_mid_y)
        / f64::from(mpb.height().get());
    let mut msl_ov = primary_overlay(vec![None, Some(hit_val), None]);
    msl_ov.marker = SeriesMarker::Circle;
    let out_msl_hit = render_multi_scenario_lines(
        &MultiScenarioLinesInput {
            marks: vec![ChartMark::LineOverlay(msl_ov)],
            ..msl_base
        },
        vp,
        &theme,
        &shaper,
    )
    .unwrap();
    assert!(
        out_msl_hit.diagnostics.iter().any(|d| {
            d.code == DiagnosticCode::ChartLabelCollision
                && d.message
                    .contains("1 label overlapping lineOverlay markers")
        }),
        "expected unresolvable marker collision on multiScenarioLines: {:?}",
        out_msl_hit.diagnostics
    );
    assert_eq!(
        find_text(&out_msl_hit, "Early").position,
        early_lbl.position
    );
}

#[test]
fn regression_protect_primary_labels_two_pass_and_raw_box_symmetry() {
    use crate::charts::bars::VerticalLabelPlacement;
    use crate::charts::cartesian::{CartesianFrameSpec, render_cartesian_frame_with};
    use crate::charts::marks::{
        AxisLimitKind, BarLabelHost, BarLabelPlacement, BarObstacleSpan, PrimaryBarLabelHost,
        PrimaryOverlayContext, SeriesObstacles, finalize_overlay_marks_and_collisions,
    };
    use crate::charts::scene::{ChartTextAnchor, TextBoxMetrics, chart_text_aabb};
    use crate::geometry::Point;
    use crate::text::{FontMeasurer, TextMeasureStyle};

    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(360.0), pt(220.0)).unwrap();
    let frame = CartesianFrameSpec {
        orientation: ChartOrientation::Vertical,
        categories: ["A", "B", "C"].into_iter().map(str::to_owned).collect(),
        domain_values: vec![0.0, 100.0],
        extra_domain_values: Vec::new(),
        domain_mode: ValueDomainMode::ZeroAnchored,
        explicit_lim: Some((0.0, 100.0)),
        band_padding: 0.34,
        axis_label: None,
        value_fmt: None,
        secondary_axis: None,
        forecast_start: None,
        forecast_tick_color: None,
        category_tick_step: None,
        legend_entries: Vec::new(),
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        top_pad: Pt::ZERO,
        bottom_pad: Pt::ZERO,
        right_pad: Pt::ZERO,
        left_pad: Pt::ZERO,
        chrome: crate::charts::CartesianChrome::default(),
    };
    let fams: Vec<&str> = theme.font_families.iter().map(String::as_str).collect();
    let style = TextMeasureStyle {
        families: &fams,
        size: theme.typography.regular.value_size,
        weight: 500,
        italic: false,
        letter_spacing: Pt::ZERO,
        tnum: true,
    };
    let measure = |text: &str| {
        let m = shaper.measure_text(text, &style);
        TextBoxMetrics {
            width: m.width,
            ascent: m.ascent,
            descent: m.descent,
            cap_height: m.cap_height,
        }
    };

    // (a) Two-pass ordering: label 0 hits a marker and its Candidate B outward shift lands `0.4pt`
    // below label 1's raw bottom edge (clear of label 1's raw text, inside label 1's expanded
    // `calloutFill` backdrop pill because label 1 (`j > i`) crosses a polyline segment).
    let mut ov_marker = primary_overlay(vec![Some(40.0), None, None]);
    ov_marker.marker = SeriesMarker::Circle;
    let mut ov_seg = primary_overlay(vec![Some(80.0), Some(80.0), Some(80.0)]);
    ov_seg.marker = SeriesMarker::None;

    let out_two_pass = render_cartesian_frame_with(&frame, vp, &theme, &shaper, |ctx| {
        let x0 = ctx.category_scale.center(0).unwrap();
        let y_marker = f64::from(ctx.value_scale.map(40.0).unwrap().get());
        let m0 = measure("LBL0");
        let m1 = measure("LBL1");
        let desc0 = f64::from(m0.descent.get());
        let asc0 = f64::from(m0.ascent.get()).max(f64::from(m0.cap_height.get()));
        let desc1 = f64::from(m1.descent.get());
        // Candidate B shifts label 0 upward past circle marker at `y_marker` (radius 3.0 + half halo 0.375 = 3.375)
        // with regular `shift_gap = 3.0pt`: cand_bottom = y_marker - 3.375 - 3.0, cand_top = cand_bottom - (asc0 + desc0).
        let cand0_top = (y_marker - 3.375 - 3.0) - (asc0 + desc0);
        // Place label 1 (`x = x0`) strictly above `cand0_top` by `0.4pt` (no raw overlap, inside `1.0pt` backdrop pad),
        // and place an unmarked horizontal polyline straight through label 1's vertical midpoint.
        let pos1 = Point {
            x: x0,
            y: pt((cand0_top - 0.4 - desc1) as f32),
        };
        let rect1 = chart_text_aabb(
            pos1,
            ChartTextAnchor::Middle,
            ChartTextBaseline::Alphabetic,
            m1,
        )?;
        let mid1_y = f64::from(rect1.y().get()) + 0.5 * f64::from(rect1.height().get());
        let pb = ctx.plot_box;
        let seg_val =
            100.0 * (f64::from(pb.bottom().unwrap().get()) - mid1_y) / f64::from(pb.height().get());
        let mut seg_mark = ov_seg.clone();
        seg_mark.values = vec![Some(seg_val), Some(seg_val), Some(seg_val)];

        let pos0 = Point {
            x: x0,
            y: pt((y_marker + 0.5 * asc0) as f32),
        };
        let rect0 = chart_text_aabb(
            pos0,
            ChartTextAnchor::Middle,
            ChartTextBaseline::Alphabetic,
            m0,
        )?;
        let base_idx = ctx.unclipped_primitives.len();
        for (content, pos) in [("LBL0", pos0), ("LBL1", pos1)] {
            ctx.unclipped_primitives
                .push(ChartPrimitive::Text(crate::charts::scene::ChartText {
                    content: content.to_owned(),
                    position: pos,
                    anchor: ChartTextAnchor::Middle,
                    baseline: ChartTextBaseline::Alphabetic,
                    size: style.size,
                    weight: 500,
                    italic: false,
                    tnum: true,
                    color: theme.label_color,
                    numeric: None,
                }));
        }
        let hosts = [
            PrimaryBarLabelHost::Relocatable(BarLabelHost {
                bar_rect: crate::charts::marks::BarHostRect::Absent, // force Candidate B
                own_rects: BarObstacleSpan::default(),
                bar_color: theme.actual_color,
                placement: BarLabelPlacement::Vertical {
                    placement: VerticalLabelPlacement::Above,
                    x: x0,
                },
                metrics: crate::charts::scene::TextBlockMetrics::from_box(m0),
                color: theme.label_color,
            }),
            PrimaryBarLabelHost::Relocatable(BarLabelHost {
                bar_rect: crate::charts::marks::BarHostRect::Absent,
                own_rects: BarObstacleSpan::default(),
                bar_color: theme.actual_color,
                placement: BarLabelPlacement::Vertical {
                    placement: VerticalLabelPlacement::Above,
                    x: x0,
                },
                metrics: crate::charts::scene::TextBlockMetrics::from_box(m1),
                color: theme.label_color,
            }),
        ];
        let mut boxes = [
            crate::charts::marks::PrimaryLabelEntry::new(
                rect0,
                base_idx,
                "LBL0".to_owned(),
                crate::charts::tag::ChartTarget::Bar { category_index: 0 },
            ),
            crate::charts::marks::PrimaryLabelEntry::new(
                rect1,
                base_idx + 1,
                "LBL1".to_owned(),
                crate::charts::tag::ChartTarget::Bar { category_index: 1 },
            ),
        ];
        finalize_overlay_marks_and_collisions(
            ctx,
            &[
                ChartMark::LineOverlay(ov_marker.clone()),
                ChartMark::LineOverlay(seg_mark),
            ],
            AxisLimitKind::Explicit,
            "chart value labels overlap",
            &mut boxes,
            &SeriesObstacles::default(),
            PrimaryOverlayContext {
                bar_label_hosts: Some(&hosts),
                ..PrimaryOverlayContext::default()
            },
        )
    })
    .unwrap();
    assert!(
        out_two_pass.diagnostics.iter().any(|d| {
            d.code == DiagnosticCode::ChartLabelCollision
                && d.message
                    .contains("1 label overlapping lineOverlay markers")
        }),
        "label 0 must see label 1's expanded segment-only backdrop pill before committing Candidate B: {:?}",
        out_two_pass.diagnostics
    );

    // (b) Symmetry: a marker-relocated label that crosses a polyline segment keeps its raw text
    // rect in `primary_label_boxes[i]` (matching segment-only non-relocated labels), while still
    // emitting its `calloutFill` backdrop pill and expanding `hard_obstacles`.
    let mut recorded_reloc_box = None;
    let mut expected_raw_box = None;
    let out_sym = render_cartesian_frame_with(&frame, vp, &theme, &shaper, |ctx| {
        let x0 = ctx.category_scale.center(0).unwrap();
        let y_marker = f64::from(ctx.value_scale.map(40.0).unwrap().get());
        let m0 = measure("LBL0");
        let asc0 = f64::from(m0.ascent.get()).max(f64::from(m0.cap_height.get()));
        let desc0 = f64::from(m0.descent.get());
        let cand_pos = Point {
            x: x0,
            y: pt((y_marker - 3.375 - 3.0 - desc0) as f32),
        };
        let cand_raw = chart_text_aabb(
            cand_pos,
            ChartTextAnchor::Middle,
            ChartTextBaseline::Alphabetic,
            m0,
        )?;
        expected_raw_box = Some(cand_raw);
        let mid_y = f64::from(cand_raw.y().get()) + 0.5 * f64::from(cand_raw.height().get());
        let pb = ctx.plot_box;
        let seg_val =
            100.0 * (f64::from(pb.bottom().unwrap().get()) - mid_y) / f64::from(pb.height().get());
        let mut seg_mark = ov_seg.clone();
        seg_mark.values = vec![Some(seg_val), Some(seg_val), Some(seg_val)];

        let pos0 = Point {
            x: x0,
            y: pt((y_marker + 0.5 * asc0) as f32),
        };
        let rect0 = chart_text_aabb(
            pos0,
            ChartTextAnchor::Middle,
            ChartTextBaseline::Alphabetic,
            m0,
        )?;
        // Push a non-primary `Text` immediately before `LBL0` to verify `PrimaryLabelTable`
        // uses explicit `text_prim_idx` rather than scanning `ChartPrimitive::Text` positionally.
        ctx.unclipped_primitives
            .push(ChartPrimitive::Text(crate::charts::scene::ChartText {
                content: "DECOY".to_owned(),
                position: Point {
                    x: pt(10.0),
                    y: pt(10.0),
                },
                anchor: ChartTextAnchor::Start,
                baseline: ChartTextBaseline::Alphabetic,
                size: style.size,
                weight: 400,
                italic: false,
                tnum: false,
                color: theme.muted_label_color,
                numeric: None,
            }));
        let lbl0_idx = ctx.unclipped_primitives.len();
        ctx.unclipped_primitives
            .push(ChartPrimitive::Text(crate::charts::scene::ChartText {
                content: "LBL0".to_owned(),
                position: pos0,
                anchor: ChartTextAnchor::Middle,
                baseline: ChartTextBaseline::Alphabetic,
                size: style.size,
                weight: 500,
                italic: false,
                tnum: true,
                color: theme.label_color,
                numeric: None,
            }));
        let hosts = [PrimaryBarLabelHost::Relocatable(BarLabelHost {
            bar_rect: crate::charts::marks::BarHostRect::Absent,
            own_rects: BarObstacleSpan::default(),
            bar_color: theme.actual_color,
            placement: BarLabelPlacement::Vertical {
                placement: VerticalLabelPlacement::Above,
                x: x0,
            },
            metrics: crate::charts::scene::TextBlockMetrics::from_box(m0),
            color: theme.label_color,
        })];
        let mut boxes = [crate::charts::marks::PrimaryLabelEntry::new(
            rect0,
            lbl0_idx,
            "LBL0".to_owned(),
            crate::charts::tag::ChartTarget::Bar { category_index: 0 },
        )];
        finalize_overlay_marks_and_collisions(
            ctx,
            &[
                ChartMark::LineOverlay(ov_marker),
                ChartMark::LineOverlay(seg_mark),
            ],
            AxisLimitKind::Explicit,
            "chart value labels overlap",
            &mut boxes,
            &SeriesObstacles::default(),
            PrimaryOverlayContext {
                bar_label_hosts: Some(&hosts),
                ..PrimaryOverlayContext::default()
            },
        )?;
        recorded_reloc_box = Some(boxes[0].rect);
        Ok(())
    })
    .unwrap();
    assert!(out_sym.diagnostics.is_empty(), "{:?}", out_sym.diagnostics);
    assert_eq!(
        recorded_reloc_box, expected_raw_box,
        "relocated segment-backed label must record raw text bounds in primary_labels[i].rect"
    );
    let decoy = out_sym
        .scene
        .iter_leaves()
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "DECOY" => Some(t),
            _ => None,
        })
        .expect("expected untouched DECOY text primitive");
    assert_eq!(
        decoy.position,
        Point {
            x: pt(10.0),
            y: pt(10.0)
        }
    );

    // (c) Pass 1 segment-only protection (`hits_marker == false`): verify explicit
    // `LabelBackdrop` governs backdrop emission rather than inspecting `t_idx - 1`.
    let run_pass1_backdrop_case = |mark_as_initial_backdrop: bool| {
        let mut seg_only = ov_seg.clone();
        seg_only.values = vec![Some(50.0), Some(50.0), Some(50.0)];
        render_cartesian_frame_with(&frame, vp, &theme, &shaper, |ctx| {
            let x1 = ctx.category_scale.center(1).unwrap();
            let y_seg = f64::from(ctx.value_scale.map(50.0).unwrap().get());
            let m0 = measure("LBL0");
            let asc0 = f64::from(m0.ascent.get()).max(f64::from(m0.cap_height.get()));
            let pos0 = Point {
                x: x1,
                y: pt((y_seg + 0.5 * asc0) as f32),
            };
            let rect0 = chart_text_aabb(
                pos0,
                ChartTextAnchor::Middle,
                ChartTextBaseline::Alphabetic,
                m0,
            )?;
            ctx.unclipped_primitives.push(ChartPrimitive::Rect {
                rect: rect0,
                radius: Pt::ZERO,
                fill: Some(theme.actual_color),
                stroke: None,
            });
            let lbl0_idx = ctx.unclipped_primitives.len();
            ctx.unclipped_primitives
                .push(ChartPrimitive::Text(crate::charts::scene::ChartText {
                    content: "LBL0".to_owned(),
                    position: pos0,
                    anchor: ChartTextAnchor::Middle,
                    baseline: ChartTextBaseline::Alphabetic,
                    size: style.size,
                    weight: 500,
                    italic: false,
                    tnum: true,
                    // Start with low-contrast color over `callout_fill` to prove Pass 1 executed.
                    color: theme.callout_fill,
                    numeric: None,
                }));
            let entry = if mark_as_initial_backdrop {
                crate::charts::marks::PrimaryLabelEntry::with_backdrop(
                    rect0,
                    lbl0_idx,
                    crate::charts::marks::LabelBackdrop::PreEmitted,
                    "LBL0".to_owned(),
                    crate::charts::tag::ChartTarget::Bar { category_index: 1 },
                )
            } else {
                crate::charts::marks::PrimaryLabelEntry::new(
                    rect0,
                    lbl0_idx,
                    "LBL0".to_owned(),
                    crate::charts::tag::ChartTarget::Bar { category_index: 1 },
                )
            };
            let mut boxes = [entry];
            finalize_overlay_marks_and_collisions(
                ctx,
                &[ChartMark::LineOverlay(seg_only)],
                AxisLimitKind::Explicit,
                "chart value labels overlap",
                &mut boxes,
                &SeriesObstacles::default(),
                PrimaryOverlayContext::default(),
            )?;
            Ok(())
        })
        .unwrap()
    };

    let out_unbacked = run_pass1_backdrop_case(false);
    let unbacked_pills =
        crate::charts::tests::iter_unclipped_leaves(&out_unbacked.scene.primitives)
            .filter(|p| {
                matches!(
                    p,
                    ChartPrimitive::Rect {
                        fill: Some(fill),
                        stroke: None,
                        ..
                    } if *fill == theme.callout_fill
                )
            })
            .count();
    assert_eq!(
        unbacked_pills, 1,
        "Pass 1 must emit calloutFill backdrop pill when LabelBackdrop is None despite preceding same-rect filled Rect"
    );
    let unbacked_lbl = out_unbacked
        .scene
        .iter_leaves()
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "LBL0" => Some(t),
            _ => None,
        })
        .expect("expected LBL0 text in unbacked Pass 1 case");
    assert_eq!(
        unbacked_lbl.color, theme.label_color,
        "Pass 1 must contrast-regate LBL0 over callout_fill"
    );

    let out_backed = run_pass1_backdrop_case(true);
    let backed_pills = crate::charts::tests::iter_unclipped_leaves(&out_backed.scene.primitives)
        .filter(|p| {
            matches!(
                p,
                ChartPrimitive::Rect {
                    fill: Some(fill),
                    stroke: None,
                    ..
                } if *fill == theme.callout_fill
            )
        })
        .count();
    assert_eq!(
        backed_pills, 0,
        "Pass 1 must skip emitting a duplicate calloutFill backdrop when LabelBackdrop is PreEmitted"
    );
    let backed_lbl = out_backed
        .scene
        .iter_leaves()
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "LBL0" => Some(t),
            _ => None,
        })
        .expect("expected LBL0 text in already-backed Pass 1 case");
    assert_eq!(
        backed_lbl.color, theme.label_color,
        "Pass 1 must still execute contrast re-gating on already-backed LBL0"
    );
}

#[test]
fn line_overlay_relocation_rejects_candidate_b_overlapping_adjacent_taller_bars() {
    use crate::charts::{BarSeriesInput, ChartTextBaseline, GroupedBarsInput, render_grouped_bars};
    use crate::diagnostic::DiagnosticCode;

    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let narrow_vp = ChartViewport::new(pt(255.0), pt(185.0)).unwrap();

    let base = GroupedBarsInput {
        categories: ["FY21", "FY22", "FY23", "FY24", "FY25"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        series: vec![
            BarSeriesInput {
                name: "Short".to_owned(),
                values: vec![980.0, 1094.0, 1181.0, 1320.0, 1450.0],
                color: None,
                value_labels: None,
            },
            BarSeriesInput {
                name: "Tall".to_owned(),
                values: vec![1850.0, 1900.0, 1950.0, 1950.0, 1950.0],
                color: None,
                value_labels: None,
            },
        ],
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("{:,.0f}").unwrap()),
        y_lim: Some((0.0, 2000.0)),
        value_label_mode: crate::charts::ValueLabelMode::Outside,
        category_tick_step: None,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::CartesianChrome::default(),
    };
    let out_base = render_grouped_bars(&base, narrow_vp, &theme, &shaper).unwrap();
    let find_unclipped = |out: &crate::charts::ChartOutput, txt: &str| {
        let ci = out
            .scene
            .primitives
            .iter()
            .position(|p| matches!(p, ChartPrimitive::ClipRect { .. }))
            .unwrap();
        ChartPrimitive::iter_leaves(&out.scene.primitives[ci + 1..])
            .find_map(|p| match p {
                ChartPrimitive::Text(t) if t.content == txt => Some(t.clone()),
                _ => None,
            })
            .unwrap_or_else(|| panic!("missing unclipped text `{txt}`"))
    };

    let mut ov = primary_overlay(vec![
        Some(1080.0),
        Some(1190.0),
        Some(1280.0),
        Some(1420.0),
        Some(1550.0),
    ]);
    ov.marker = SeriesMarker::Circle;
    let with_ov = GroupedBarsInput {
        marks: vec![ChartMark::LineOverlay(ov)],
        ..base.clone()
    };
    let out_ov = render_grouped_bars(&with_ov, narrow_vp, &theme, &shaper).unwrap();

    // Candidate A (crown) does not fit on the narrow short bars, and Candidate B (outward shift)
    // still overlaps the adjacent taller bars -> `series_bar_rects` rejects relocation, leaving
    // each marker-hit label unmoved and emitting `overlapping lineOverlay markers`.
    for txt in ["1,094", "1,181", "1,320", "1,450"] {
        let orig = find_unclipped(&out_base, txt);
        let after = find_unclipped(&out_ov, txt);
        assert_eq!(
            after.position, orig.position,
            "marker-hit label `{txt}` must stay unmoved when Candidate B still overlaps adjacent taller bar"
        );
        assert_eq!(after.baseline, ChartTextBaseline::Alphabetic);
    }
    let diag = out_ov
        .diagnostics
        .iter()
        .find(|d| d.code == DiagnosticCode::ChartLabelCollision)
        .expect("expected CHART_LABEL_COLLISION when Candidate B is blocked by adjacent bars");
    assert!(
        diag.message
            .contains("4 labels overlapping lineOverlay markers"),
        "expected rejected Candidate B to emit lineOverlay marker collision, got `{}`",
        diag.message
    );
    assert!(
        diag.message.contains("4 labels overlapping bars"),
        "expected bar-overlap reason alongside marker collision, got `{}`",
        diag.message
    );

    // Control: widening the viewport so shifted labels clear the taller bars allows relocation
    // cleanly with zero diagnostics.
    let wide_vp = ChartViewport::new(pt(460.0), pt(220.0)).unwrap();
    let out_wide = render_grouped_bars(&with_ov, wide_vp, &theme, &shaper).unwrap();
    assert!(
        out_wide.diagnostics.is_empty(),
        "expected wide groupedBars + lineOverlay to relocate cleanly, got {:?}",
        out_wide.diagnostics
    );
}

#[test]
fn line_overlay_value_label_prefers_clearance_margin_over_near_kiss_bar_label() {
    use crate::charts::marks::expand_label_backdrop;
    use crate::charts::tests::measure_chart_text_aabb;

    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(433.5), pt(264.0)).unwrap();

    // Mirrors Meridian Grid Slide 7 Exhibit 4: groupedBars (`Gross Profit` vs `Adj. EBITDA`) +
    // primary `lineOverlay` (`Free Cash Flow`) with `showValues: true`. At FY24 (`$204` / `$74` /
    // `$18`), the `NE` slot kisses `$74` at <0.5pt while `NW` sits cleanly over the `$204` bar.
    let input = GroupedBarsInput {
        categories: ["FY24", "FY25", "FY26E", "FY27E", "FY28E"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        series: vec![
            BarSeriesInput {
                name: "Gross Profit".to_owned(),
                values: vec![204.0, 290.0, 432.0, 567.0, 742.0],
                color: None,
                value_labels: None,
            },
            BarSeriesInput {
                name: "Adj. EBITDA".to_owned(),
                values: vec![74.0, 128.0, 220.0, 315.0, 420.0],
                color: None,
                value_labels: None,
            },
        ],
        axis_label: Some("USD Millions".to_owned()),
        value_fmt: Some(ValueFormatSpec::parse("${:,.0f}").unwrap()),
        y_lim: None,
        value_label_mode: crate::charts::ValueLabelMode::Outside,
        category_tick_step: None,
        legend_loc: Some(ChartLegendLoc::Top),
        legend_ncol: None,
        marks: vec![ChartMark::LineOverlay(LineOverlayMark {
            interpolation: crate::spec::LineInterpolation::Linear,
            values: vec![
                Some(18.0),
                Some(58.0),
                Some(126.0),
                Some(205.0),
                Some(288.0),
            ],
            axis: LineOverlayAxis::Primary,
            label: Some("Free Cash Flow".to_owned()),
            color: Some(rgb(23, 120, 108)),
            line_style: Some(StrokeStyle::Dashed),
            marker: SeriesMarker::Diamond,
            show_values: true,
            emphasis: crate::spec::SeriesEmphasis::Secondary,
            marker_placement: None,
        })],
        chrome: crate::charts::CartesianChrome::default(),
    };

    let out = render_grouped_bars(&input, vp, &theme, &shaper).unwrap();
    assert!(
        out.diagnostics.is_empty(),
        "expected zero diagnostics, got {:?}",
        out.diagnostics
    );

    let find_text = |content: &str| {
        out.scene
            .iter_leaves()
            .find_map(|p| match p {
                ChartPrimitive::Text(t) if t.content == content => Some(t),
                _ => None,
            })
            .unwrap_or_else(|| panic!("missing text `{content}`"))
    };
    let bar_74 = Aabb::from_rect(measure_chart_text_aabb(
        &shaper,
        &theme.font_families,
        find_text("$74"),
    ));
    let fcf_18_raw = Aabb::from_rect(measure_chart_text_aabb(
        &shaper,
        &theme.font_families,
        find_text("$18"),
    ));
    let fcf_18_pill = expand_label_backdrop(fcf_18_raw, false);

    // Must maintain >= 2.0pt clearance (expanded pill does not overlap `$74`).
    assert!(
        !fcf_18_pill.expand(2.0, 2.0).overlaps(bar_74),
        "$18 pill {fcf_18_pill:?} must maintain >= 2.0pt clearance from $74 {bar_74:?}"
    );
}

#[test]
fn editorial_tier_1a_scenario_7_line_overlay_emphasis_marker_placement_secondary_axis_and_obstacles()
 {
    use crate::charts::{
        BarSeriesInput, CartesianChrome, GrowthArrowMark, MarkerPlacement, SegmentLabelMode,
        SeriesEmphasis, StackedTimelineBarsInput, render_stacked_timeline_bars,
    };

    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(460.0), pt(250.0)).unwrap();

    // 1. Secondary muted lineOverlay keeps secondary Y ticks UNMUTED (full alpha 255),
    //    renders stroke at 0.95pt with 0.50 alpha (128), showValues at weight 400 with muted_label_color
    //    fallback, and interior showValues uses stroke-only offset under markerPlacement: Endpoints.
    let c_mut = rgb(140, 140, 140);
    let mut sec_muted = LineOverlayMark {
        interpolation: crate::spec::LineInterpolation::Linear,
        values: vec![Some(0.20), Some(0.50), Some(0.80)],
        axis: LineOverlayAxis::Secondary {
            axis_label: Some("Margin".to_owned()),
            value_fmt: Some(ValueFormatSpec::parse("{:.0%}").unwrap()),
            y_lim: Some((0.0, 1.0)),
            domain_mode: None,
        },
        label: Some("MutedMargin".to_owned()),
        color: Some(c_mut),
        line_style: None,
        marker: SeriesMarker::Circle,
        emphasis: SeriesEmphasis::Muted,
        marker_placement: Some(MarkerPlacement::Endpoints),
        show_values: true,
    };
    let mut prim_pri = primary_overlay(vec![Some(30.0), Some(40.0), Some(60.0)]);
    prim_pri.emphasis = SeriesEmphasis::Primary;
    prim_pri.marker = SeriesMarker::Circle;
    prim_pri.marker_placement = Some(MarkerPlacement::Last);
    prim_pri.color = Some(rgb(30, 58, 138));
    prim_pri.show_values = true;

    let tb = TimelineBarsInput {
        style: crate::spec::BarStyle::Bar,
        categories: ["Q1", "Q2", "Q3"].into_iter().map(str::to_owned).collect(),
        values: vec![10.0, 10.0, 10.0],
        forecast_start: None,
        actual_color: None,
        forecast_color: None,
        actual_label: None,
        forecast_label: None,
        highlights: Vec::new(),
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("{:.0f}").unwrap()),
        y_lim: Some((0.0, 100.0)),
        value_label_mode: crate::charts::ValueLabelMode::None,
        value_labels: None,
        category_tick_step: None,
        legend_loc: Some(ChartLegendLoc::Top),
        legend_ncol: None,
        chrome: CartesianChrome::default(),
        marks: vec![
            ChartMark::LineOverlay(prim_pri.clone()),
            ChartMark::LineOverlay(sec_muted.clone()),
        ],
    };
    let out = render_timeline_bars(&tb, vp, &theme, &shaper).unwrap();
    assert!(out.diagnostics.is_empty(), "{:?}", out.diagnostics);

    // Secondary Y tick stays unmuted (c_mut with alpha 255, not 128).
    let sec_tick = out
        .scene
        .iter_leaves()
        .find_map(|p| match p {
            ChartPrimitive::Text(t)
                if t.content == "100%" && t.anchor == ChartTextAnchor::Start =>
            {
                Some(t)
            }
            _ => None,
        })
        .expect("expected secondary 100% tick");
    assert_eq!(sec_tick.color.a, 255);

    // Paint order in ClipRect: Muted stroke (0.95) & 2 endpoint markers (2.25) precede Primary stroke (2.0) & 1 last marker (3.5).
    let clipped = clipped_children(&out.scene.primitives);
    let overlay_prims: Vec<(&'static str, f32, u8)> = clipped
        .iter()
        .filter_map(|p| match p {
            ChartPrimitive::Path {
                stroke: Some(s), ..
            } => Some(("stroke", s.width.get(), s.color.a)),
            ChartPrimitive::Circle {
                radius,
                fill: Some(c),
                ..
            } => Some(("marker", radius.get(), c.a)),
            _ => None,
        })
        .collect();
    assert_eq!(
        overlay_prims,
        vec![
            ("stroke", 0.95, 128),
            ("marker", 2.25, 128),
            ("marker", 2.25, 128),
            ("stroke", 2.0, 255),
            ("marker", 3.5, 255),
        ]
    );

    // Muted showValues label uses weight 400 & muted_label_color fallback; Primary showValues uses weight 600.
    let plot_right = out.scene.plot_box.right().unwrap().get();
    let lbl_50pct = out
        .scene
        .iter_leaves()
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "50%" && t.position.x.get() < plot_right => {
                Some(t)
            }
            _ => None,
        })
        .expect("expected interior 50% showValues label");
    assert_eq!(lbl_50pct.weight, 400);
    assert_eq!(lbl_50pct.color, theme.muted_label_color);
    let lbl_60 = out
        .scene
        .iter_leaves()
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "60" && t.weight == 600 => Some(t),
            _ => None,
        })
        .expect("expected primary weight-600 showValues label");
    assert_eq!(lbl_60.weight, 600);

    // 2. Interior showValues offset under markerPlacement: Endpoints is strictly closer to the line
    //    than under markerPlacement: All (stroke-only offset vs marker-radius offset).
    let make_offset_probe = |mp: MarkerPlacement| TimelineBarsInput {
        style: crate::spec::BarStyle::Bar,
        categories: ["Q1", "Q2", "Q3"].into_iter().map(str::to_owned).collect(),
        values: vec![5.0, 5.0, 5.0],
        forecast_start: None,
        actual_color: None,
        forecast_color: None,
        actual_label: None,
        forecast_label: None,
        highlights: Vec::new(),
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("{:.0f}").unwrap()),
        y_lim: Some((0.0, 100.0)),
        value_label_mode: crate::charts::ValueLabelMode::None,
        value_labels: None,
        category_tick_step: None,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        chrome: CartesianChrome::default(),
        marks: vec![ChartMark::LineOverlay(LineOverlayMark {
            interpolation: crate::spec::LineInterpolation::Linear,
            values: vec![Some(50.0), Some(50.0), Some(50.0)],
            axis: LineOverlayAxis::Primary,
            label: None,
            color: Some(rgb(30, 58, 138)),
            line_style: None,
            marker: SeriesMarker::Circle,
            emphasis: SeriesEmphasis::Primary,
            marker_placement: Some(mp),
            show_values: true,
        })],
    };
    let out_ep = render_timeline_bars(
        &make_offset_probe(MarkerPlacement::Endpoints),
        vp,
        &theme,
        &shaper,
    )
    .unwrap();
    let out_all = render_timeline_bars(
        &make_offset_probe(MarkerPlacement::All),
        vp,
        &theme,
        &shaper,
    )
    .unwrap();
    let mid_label_y = |o: &crate::charts::ChartOutput| {
        let mut ys: Vec<(f32, f32)> = o
            .scene
            .iter_leaves()
            .filter_map(|p| match p {
                ChartPrimitive::Text(t) if t.content == "50" && t.weight == 600 => {
                    Some((t.position.x.get(), t.position.y.get()))
                }
                _ => None,
            })
            .collect();
        ys.sort_by(|a, b| a.0.total_cmp(&b.0));
        ys[1].1
    };
    // Unmarked interior N label sits closer to anchor (larger y) than marked N label by (3.5 + 0.375) - 1.0 = 2.875pt.
    assert!(
        ((mid_label_y(&out_ep) - mid_label_y(&out_all)) - 2.875).abs() < 1e-2,
        "expected 2.875pt interior showValues offset delta, got {}",
        mid_label_y(&out_ep) - mid_label_y(&out_all)
    );

    // 3. growthArrow pad reservation splits marked vs unmarked overlay extrema per point.
    let make_ga_probe = |mp: MarkerPlacement| TimelineBarsInput {
        style: crate::spec::BarStyle::Bar,
        categories: ["Q1", "Q2", "Q3"].into_iter().map(str::to_owned).collect(),
        values: vec![20.0, 20.0, 20.0],
        forecast_start: None,
        actual_color: None,
        forecast_color: None,
        actual_label: None,
        forecast_label: None,
        highlights: Vec::new(),
        axis_label: None,
        value_fmt: None,
        y_lim: Some((0.0, 100.0)),
        value_label_mode: crate::charts::ValueLabelMode::None,
        value_labels: None,
        category_tick_step: None,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        chrome: CartesianChrome::default(),
        marks: vec![
            ChartMark::LineOverlay(LineOverlayMark {
                interpolation: crate::spec::LineInterpolation::Linear,
                values: vec![Some(50.0), Some(92.0), Some(50.0)],
                axis: LineOverlayAxis::Primary,
                label: None,
                color: None,
                line_style: None,
                marker: SeriesMarker::Circle,
                emphasis: SeriesEmphasis::Primary,
                marker_placement: Some(mp),
                show_values: false,
            }),
            ChartMark::GrowthArrow(GrowthArrowMark {
                start_index: 0,
                end_index: 2,
                start_series_index: None,
                end_series_index: None,
                start_value: 20.0,
                end_value: 20.0,
                label: "+0%".to_owned(),
                color: None,
                style: crate::spec::GrowthArrowStyle::Pill,
            }),
        ],
    };
    let ga_ep = render_timeline_bars(
        &make_ga_probe(MarkerPlacement::Endpoints),
        vp,
        &theme,
        &shaper,
    )
    .unwrap();
    let ga_all =
        render_timeline_bars(&make_ga_probe(MarkerPlacement::All), vp, &theme, &shaper).unwrap();
    assert!(
        ga_ep.scene.plot_box.y().get() < ga_all.scene.plot_box.y().get(),
        "unmarked interior peak (Endpoints) must reserve strictly less growthArrow top_pad than marked peak (All)"
    );

    // 4. stackedTimelineBars segmentLabels: Fit honors filtered lineOverlay fixed marker obstacles:
    //    interior point without marker (Endpoints) does NOT occlude segment label, whereas All DOES.
    let make_stb = |mp: MarkerPlacement| StackedTimelineBarsInput {
        end_labels: crate::spec::EndLabelMode::None,
        categories: ["Q1", "Q2", "Q3"].into_iter().map(str::to_owned).collect(),
        series: vec![BarSeriesInput {
            name: "Core".to_owned(),
            values: vec![100.0, 100.0, 100.0],
            color: Some(rgb(30, 58, 138)),
            value_labels: None,
        }],
        forecast_start: None,
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("{:.0f}").unwrap()),
        y_lim: Some((0.0, 100.0)),
        show_totals: false,
        segment_labels: SegmentLabelMode::Fit,
        category_tick_step: None,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        chrome: CartesianChrome::default(),
        marks: vec![ChartMark::LineOverlay(LineOverlayMark {
            interpolation: crate::spec::LineInterpolation::Linear,
            values: vec![Some(50.0), Some(50.0), Some(50.0)],
            axis: LineOverlayAxis::Primary,
            label: None,
            color: Some(rgb(180, 40, 40)),
            line_style: None,
            marker: SeriesMarker::Circle,
            emphasis: SeriesEmphasis::Primary,
            marker_placement: Some(mp),
            show_values: false,
        })],
        total_labels: None,
    };
    let stb_ep =
        render_stacked_timeline_bars(&make_stb(MarkerPlacement::Endpoints), vp, &theme, &shaper)
            .unwrap();
    let stb_all =
        render_stacked_timeline_bars(&make_stb(MarkerPlacement::All), vp, &theme, &shaper).unwrap();
    assert_eq!(
        stb_ep.scene.segment_labels.unwrap().fitted(),
        1,
        "Q2 unmarked interior must show segment label"
    );
    assert_eq!(
        stb_all.scene.segment_labels.unwrap().fitted(),
        0,
        "All markers at bar centers must occlude all 3 segment labels"
    );

    // 5. Pass 3 rejects lineOverlay marker: None + explicit markerPlacement.
    sec_muted.marker = SeriesMarker::None;
    let bad_tb = TimelineBarsInput {
        marks: vec![ChartMark::LineOverlay(sec_muted)],
        ..tb
    };
    assert!(matches!(
        render_timeline_bars(&bad_tb, vp, &theme, &shaper),
        Err(ChartError::InvalidInput { field: "marks", .. })
    ));
}

#[test]
fn line_overlay_uses_custom_theme_line_widths_updates_label_offset_and_caps_legend_swatch() {
    use crate::charts::{CartesianChrome, ChartLineWidthScale, ChartLineWidths, SeriesEmphasis};

    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let default_theme = sample_theme();
    let mut custom_theme = sample_theme();
    custom_theme.line_widths = ChartLineWidths {
        regular: ChartLineWidthScale {
            primary: pt(4.0),
            secondary: pt(2.2),
            muted: pt(1.2),
        },
        compact: ChartLineWidthScale {
            primary: pt(2.2),
            secondary: pt(1.5),
            muted: pt(0.9),
        },
    };

    let mut pri_overlay = primary_overlay(vec![Some(60.0), Some(75.0), Some(85.0)]);
    pri_overlay.emphasis = SeriesEmphasis::Primary;
    pri_overlay.marker = SeriesMarker::None;
    pri_overlay.label = Some("Target".to_owned());
    pri_overlay.show_values = true;

    let tb = TimelineBarsInput {
        style: crate::spec::BarStyle::Bar,
        categories: ["Q1", "Q2", "Q3"].into_iter().map(str::to_owned).collect(),
        values: vec![15.0, 20.0, 25.0],
        forecast_start: None,
        actual_color: None,
        forecast_color: None,
        actual_label: None,
        forecast_label: None,
        highlights: Vec::new(),
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("{:.0f}").unwrap()),
        y_lim: Some((0.0, 100.0)),
        value_label_mode: crate::charts::ValueLabelMode::None,
        value_labels: None,
        category_tick_step: None,
        legend_loc: Some(ChartLegendLoc::Top),
        legend_ncol: None,
        chrome: CartesianChrome::default(),
        marks: vec![ChartMark::LineOverlay(pri_overlay)],
    };

    let reg_vp = ChartViewport::new(pt(460.0), pt(250.0)).unwrap();
    let cmp_vp = ChartViewport::new(pt(240.0), pt(160.0)).unwrap();

    let out_default_reg = render_timeline_bars(&tb, reg_vp, &default_theme, &shaper).unwrap();
    let out_custom_reg = render_timeline_bars(&tb, reg_vp, &custom_theme, &shaper).unwrap();
    let out_custom_cmp = render_timeline_bars(&tb, cmp_vp, &custom_theme, &shaper).unwrap();

    assert!(out_default_reg.diagnostics.is_empty());
    assert!(out_custom_reg.diagnostics.is_empty());
    assert!(out_custom_cmp.diagnostics.is_empty());

    let stroke_width_of = |scene: &crate::charts::ChartScene| {
        clipped_children(&scene.primitives)
            .iter()
            .find_map(|p| match p {
                ChartPrimitive::Path {
                    stroke: Some(s), ..
                } => Some(s.width.get()),
                _ => None,
            })
            .expect("expected lineOverlay Path stroke")
    };
    assert_eq!(stroke_width_of(&out_default_reg.scene), 2.0);
    assert_eq!(stroke_width_of(&out_custom_reg.scene), 4.0);
    assert_eq!(stroke_width_of(&out_custom_cmp.scene), 2.2);

    // Markerless showValues N-slot label moves upward by exact half-stroke delta: 0.5 * (4.0 - 2.0) = 1.0pt.
    let find_val_y = |scene: &crate::charts::ChartScene, content: &str| {
        scene
            .iter_leaves()
            .find_map(|p| match p {
                ChartPrimitive::Text(t) if t.content == content && t.weight == 600 => {
                    Some(t.position.y.get())
                }
                _ => None,
            })
            .unwrap_or_else(|| panic!("expected showValues label `{content}`"))
    };
    let default_y = find_val_y(&out_default_reg.scene, "75");
    let custom_y = find_val_y(&out_custom_reg.scene, "75");
    assert!(
        ((default_y - custom_y) - 1.0).abs() < 1e-3,
        "expected 1.0pt upward shift from 2.0pt -> 4.0pt stroke, got {}",
        default_y - custom_y
    );

    // Legend swatch for `regular.primary = 4.0pt` caps cleanly at `3.0pt`.
    let custom_swatch_w =
        crate::charts::tests::iter_unclipped_leaves(&out_custom_reg.scene.primitives)
            .find_map(|p| match p {
                ChartPrimitive::Line { start, end, stroke }
                    if start.y == end.y
                        && start.y.get() < out_custom_reg.scene.plot_box.y().get()
                        && (end.x.get() - start.x.get() - 16.0).abs() < 1e-2 =>
                {
                    Some(stroke.width.get())
                }
                _ => None,
            })
            .expect("expected Target legend line swatch");
    assert_eq!(custom_swatch_w, 3.0);

    // Thick custom stroke exceeding marker_obstacle_extent (`8.0pt` muted -> half_stroke 4.0pt >
    // circle muted outer radius `2.25 + 0.375 = 2.625pt`) clamps marked label clearance to
    // `half_stroke + label_gap`, matching unmarked clearance instead of dipping inside the stroke.
    let mut thick_muted_theme = sample_theme();
    thick_muted_theme.line_widths.regular.muted = pt(8.0);
    let make_muted_overlay = |marker: SeriesMarker| TimelineBarsInput {
        marks: vec![ChartMark::LineOverlay(LineOverlayMark {
            values: vec![Some(55.0), Some(65.0), Some(55.0)],
            axis: LineOverlayAxis::Primary,
            label: None,
            color: Some(rgb(30, 58, 138)),
            line_style: None,
            marker,
            emphasis: SeriesEmphasis::Muted,
            marker_placement: None,
            interpolation: crate::spec::LineInterpolation::Linear,
            show_values: true,
        })],
        legend_loc: Some(ChartLegendLoc::None),
        ..tb.clone()
    };
    let find_muted_mid_y = |scene: &crate::charts::ChartScene| {
        let plot_left = scene.plot_box.x().get();
        scene
            .iter_leaves()
            .find_map(|p| match p {
                ChartPrimitive::Text(t)
                    if t.content == "65" && t.weight == 400 && t.position.x.get() > plot_left =>
                {
                    Some(t.position.y.get())
                }
                _ => None,
            })
            .expect("expected muted showValues label `65`")
    };
    let marked_default = render_timeline_bars(
        &make_muted_overlay(SeriesMarker::Circle),
        reg_vp,
        &default_theme,
        &shaper,
    )
    .unwrap();
    let marked_thick = render_timeline_bars(
        &make_muted_overlay(SeriesMarker::Circle),
        reg_vp,
        &thick_muted_theme,
        &shaper,
    )
    .unwrap();
    let unmarked_thick = render_timeline_bars(
        &make_muted_overlay(SeriesMarker::None),
        reg_vp,
        &thick_muted_theme,
        &shaper,
    )
    .unwrap();
    let y_marked_default = find_muted_mid_y(&marked_default.scene);
    let y_marked_thick = find_muted_mid_y(&marked_thick.scene);
    let y_unmarked_thick = find_muted_mid_y(&unmarked_thick.scene);
    // Expected upward shift from marker extent (2.25 + 0.375 = 2.625pt) to half_stroke (4.0pt) is 1.375pt.
    assert!(
        ((y_marked_default - y_marked_thick) - 1.375).abs() < 1e-3,
        "expected marked N label to expand by 1.375pt when half_stroke (4.0pt) > marker_extent (2.625pt), got {}",
        y_marked_default - y_marked_thick
    );
    assert!(
        (y_marked_thick - y_unmarked_thick).abs() < 1e-3,
        "marked clearance ({y_marked_thick}) must match unmarked clearance ({y_unmarked_thick}) when half_stroke dominates"
    );
}
