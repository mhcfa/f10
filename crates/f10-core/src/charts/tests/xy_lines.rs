//! Direct unit and rendering tests for the `xyLines` numeric-X chart preset (Scenarios 1–3).

use super::{
    RecordingMeasurer, bundled_latin_fonts, clipped_children_for_plot, iter_unclipped_leaves,
    measure_chart_text_aabb, pt, rgb, sample_theme,
};
use crate::charts::{
    ChartClipState, ChartError, ChartLegendLoc, ChartMarkerShape, ChartPrimitive, ChartRenderSpec,
    ChartResolvedDomains, ChartText, ChartViewport, EndLabelMode, PathCommand, SeriesMarker,
    XyAxis, XyBandMark, XyBandSpan, XyCalloutMark, XyChartMark, XyLinePointInput,
    XyLineSeriesInput, XyLinesInput, XyPointMarkerMark, XyReferenceLineMark, clip_segment_2d,
    render_chart, render_xy_lines,
};
use crate::format::ValueFormatSpec;
use crate::spec::StrokeStyle;
use crate::text::TextShaper;

fn rects_overlap_strict(a: crate::geometry::Rect, b: crate::geometry::Rect) -> bool {
    let al = f64::from(a.x().get());
    let at = f64::from(a.y().get());
    let ar = al + f64::from(a.width().get());
    let ab = at + f64::from(a.height().get());
    let bl = f64::from(b.x().get());
    let bt = f64::from(b.y().get());
    let br = bl + f64::from(b.width().get());
    let bb = bt + f64::from(b.height().get());
    al < br && ar > bl && at < bb && ab > bt
}

fn find_text<'a>(scene: &'a crate::charts::ChartScene, needle: &str) -> &'a ChartText {
    scene
        .iter_leaves()
        .find_map(|prim| match prim {
            ChartPrimitive::Text(t) if t.content == needle => Some(t),
            _ => None,
        })
        .unwrap_or_else(|| {
            let texts: Vec<&str> = scene
                .iter_leaves()
                .filter_map(|p| match p {
                    ChartPrimitive::Text(t) => Some(t.content.as_str()),
                    _ => None,
                })
                .collect();
            panic!("expected text `{needle}`, got {texts:?}")
        })
}

fn find_unclipped_text<'a>(scene: &'a crate::charts::ChartScene, needle: &str) -> &'a ChartText {
    iter_unclipped_leaves(&scene.primitives)
        .find_map(|prim| match prim {
            ChartPrimitive::Text(t) if t.content == needle => Some(t),
            _ => None,
        })
        .unwrap_or_else(|| panic!("expected unclipped text `{needle}`"))
}

#[test]
fn scenario_1_irregular_numeric_x_proportional_zero_headroom_and_bottom_right_tick_clearance() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let c0 = rgb(37, 99, 235);
    let c1 = rgb(16, 185, 129);

    let input = XyLinesInput {
        interpolation: crate::spec::LineInterpolation::Linear,
        series: vec![
            XyLineSeriesInput {
                name: "Vintage 24".to_owned(),
                points: vec![
                    XyLinePointInput { x: 0.0, y: 0.0 },
                    XyLinePointInput { x: 4.0, y: 0.14 },
                    XyLinePointInput { x: 13.0, y: 0.31 },
                    XyLinePointInput { x: 19.0, y: 0.42 },
                ],
                color: Some(c0),
                line_style: None,
                marker: SeriesMarker::Circle,
                emphasis: crate::spec::SeriesEmphasis::Secondary,
                marker_placement: None,
            },
            XyLineSeriesInput {
                name: "Baseline".to_owned(),
                points: vec![
                    XyLinePointInput { x: 0.0, y: 0.0 },
                    XyLinePointInput { x: 4.0, y: 0.05 },
                    XyLinePointInput { x: 13.0, y: 0.02 },
                    XyLinePointInput { x: 19.0, y: 0.0 },
                ],
                color: Some(c1),
                line_style: Some(StrokeStyle::Dashed),
                marker: SeriesMarker::Square,
                emphasis: crate::spec::SeriesEmphasis::Secondary,
                marker_placement: None,
            },
        ],
        x_axis_label: Some("Months Since Origination".to_owned()),
        y_axis_label: Some("Cumulative Loss".to_owned()),
        x_value_fmt: Some(ValueFormatSpec::parse("{:.0f} mo").unwrap()),
        y_value_fmt: Some(ValueFormatSpec::parse("{:.1%}").unwrap()),
        x_lim: None,
        y_lim: None,
        x_domain_mode: None,
        y_domain_mode: None,
        x_scale: crate::spec::NumericScaleKind::Linear,
        y_scale: crate::spec::NumericScaleKind::Linear,
        end_labels: EndLabelMode::NameAndValue,
        legend_loc: None,
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::XyChrome::default(),
    };

    for (label, vp) in [
        ("regular", ChartViewport::new(pt(460.0), pt(260.0)).unwrap()),
        ("compact", ChartViewport::new(pt(260.0), pt(165.0)).unwrap()),
    ] {
        let out = render_xy_lines(&input, vp, &theme, &shaper).unwrap();
        assert!(
            out.diagnostics.is_empty(),
            "{label}: expected 0 diagnostics, got {:?}",
            out.diagnostics
        );

        // Auto-fit X domain snaps cleanly to [0, 20] with 0% headroom (zero negative spillover).
        let Some(ChartResolvedDomains::Xy {
            x,
            y,
            x_scale,
            y_scale,
        }) = out.scene.domains
        else {
            panic!("{label}: expected Xy domains");
        };
        assert_eq!(x_scale, crate::spec::NumericScaleKind::Linear);
        assert_eq!(y_scale, crate::spec::NumericScaleKind::Linear);
        assert_eq!(x.min(), 0.0, "{label}: X min must be non-negative 0.0");
        assert_eq!(x.max(), 20.0, "{label}: X max must snap cleanly to 20.0");
        assert_eq!(y.min(), 0.0, "{label}: Y min must remain non-negative 0.0");

        // Series 0 circle markers scale proportionally to x = [0, 4, 13, 19]:
        // distance (4 -> 13) == 2.25 * distance (0 -> 4).
        let mut s0_marker_xs: Vec<f64> = out
            .scene
            .iter_clipped_leaves()
            .filter_map(|p| match p {
                ChartPrimitive::Circle {
                    center,
                    fill: Some(fill),
                    ..
                } if *fill == c0 => Some(f64::from(center.x.get())),
                _ => None,
            })
            .collect();
        assert_eq!(
            s0_marker_xs.len(),
            4,
            "{label}: expected 4 markers for series 0"
        );
        s0_marker_xs.sort_by(f64::total_cmp);
        let d01 = s0_marker_xs[1] - s0_marker_xs[0];
        let d12 = s0_marker_xs[2] - s0_marker_xs[1];
        let d23 = s0_marker_xs[3] - s0_marker_xs[2];
        assert!(
            ((d12 / d01) - 2.25).abs() < 1e-3,
            "{label}: expected (13-4)/(4-0) = 2.25, got {}",
            d12 / d01
        );
        assert!(
            ((d23 / d01) - 1.5).abs() < 1e-3,
            "{label}: expected (19-13)/(4-0) = 1.5, got {}",
            d23 / d01
        );

        // Bottom-right right-edge end label ("Baseline 0.0%") lifts cleanly clear of the wide
        // rightmost X-axis tick ("20 mo").
        let baseline_lbl = find_unclipped_text(&out.scene, "Baseline 0.0%");
        let tick_20 = find_text(&out.scene, "20 mo");
        let baseline_rect =
            measure_chart_text_aabb(&shaper, &out.scene.font_families, baseline_lbl);
        let tick_20_rect = measure_chart_text_aabb(&shaper, &out.scene.font_families, tick_20);
        assert!(
            !rects_overlap_strict(baseline_rect, tick_20_rect),
            "{label}: Baseline 0.0% ({baseline_rect:?}) must clear `20 mo` tick ({tick_20_rect:?})"
        );

        // Right-edge end_labels telemetry populated, and series legend suppressed by default.
        let stats = out
            .scene
            .end_labels
            .expect("expected ChartEndLabelStats for right-edge end labels");
        assert_eq!(stats.total(), 2);
        assert!(
            out.scene.legend.is_none(),
            "{label}: legend must be suppressed by default when endLabels != none"
        );

        // ChartRenderSpec::XyLines dispatch matches render_xy_lines bit-for-bit.
        let wrapped = ChartRenderSpec::XyLines(input.clone());
        assert_eq!(wrapped.preset_name(), "xyLines");
        let via_dispatch = render_chart(&wrapped, vp, &theme, &shaper).unwrap();
        assert_eq!(via_dispatch, out);
    }

    // When `endLabels == None`, series legend defaults to Top with Line swatch.
    let mut no_end_labels = input;
    no_end_labels.end_labels = EndLabelMode::None;
    let out_legend = render_xy_lines(
        &no_end_labels,
        ChartViewport::new(pt(460.0), pt(260.0)).unwrap(),
        &theme,
        &shaper,
    )
    .unwrap();
    assert!(out_legend.diagnostics.is_empty());
    assert!(out_legend.scene.end_labels.is_none());
    assert!(out_legend.scene.legend.is_some());
}

#[test]
fn scenario_2_early_ending_clustered_pav_marks_wide_gap_and_looping_phase_trajectory() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(480.0), pt(280.0)).unwrap();

    // (a) Early-ending series at x=13, two tightly clustered right-edge series at x=19, and all 4 XY marks.
    let spec_a = XyLinesInput {
        interpolation: crate::spec::LineInterpolation::Linear,
        series: vec![
            XyLineSeriesInput {
                name: "Short".to_owned(),
                points: vec![
                    XyLinePointInput { x: 0.0, y: 12.0 },
                    XyLinePointInput { x: 6.0, y: 22.0 },
                    XyLinePointInput { x: 13.0, y: 34.0 },
                ],
                color: None,
                line_style: None,
                marker: SeriesMarker::Circle,
                emphasis: crate::spec::SeriesEmphasis::Secondary,
                marker_placement: None,
            },
            XyLineSeriesInput {
                name: "HighA".to_owned(),
                points: vec![
                    XyLinePointInput { x: 0.0, y: 15.0 },
                    XyLinePointInput { x: 10.0, y: 40.0 },
                    XyLinePointInput { x: 19.0, y: 60.5 },
                ],
                color: None,
                line_style: None,
                marker: SeriesMarker::TriangleUp,
                emphasis: crate::spec::SeriesEmphasis::Secondary,
                marker_placement: None,
            },
            XyLineSeriesInput {
                name: "HighB".to_owned(),
                points: vec![
                    XyLinePointInput { x: 0.0, y: 18.0 },
                    XyLinePointInput { x: 10.0, y: 48.0 },
                    XyLinePointInput { x: 19.0, y: 60.0 },
                ],
                color: None,
                line_style: Some(StrokeStyle::Dashed),
                marker: SeriesMarker::Square,
                emphasis: crate::spec::SeriesEmphasis::Secondary,
                marker_placement: None,
            },
        ],
        x_axis_label: Some("Month".to_owned()),
        y_axis_label: Some("Index".to_owned()),
        x_value_fmt: Some(ValueFormatSpec::parse("{:.0f}").unwrap()),
        y_value_fmt: Some(ValueFormatSpec::parse("{:.1f}").unwrap()),
        x_lim: None,
        y_lim: None,
        x_domain_mode: None,
        y_domain_mode: None,
        x_scale: crate::spec::NumericScaleKind::Linear,
        y_scale: crate::spec::NumericScaleKind::Linear,
        end_labels: EndLabelMode::NameAndValue,
        legend_loc: None,
        legend_ncol: None,
        marks: vec![
            XyChartMark::ReferenceLine(XyReferenceLineMark {
                axis: XyAxis::X,
                value: 10.0,
                label: Some("Inflection".to_owned()),
                label_placement: None,
                color: None,
                line_style: Some(StrokeStyle::Dashed),
            }),
            XyChartMark::Band(XyBandMark {
                span: XyBandSpan::Y {
                    start: 20.0,
                    end: 40.0,
                },
                label: Some("Target Band".to_owned()),
                label_placement: Some(crate::charts::MarkLabelPlacement::Legend),
                color: None,
                opacity: Some(0.12),
                edge_style: None,
            }),
            XyChartMark::PointMarker(XyPointMarkerMark {
                x: 6.0,
                y: 80.0, // feeds Y auto-domain above series max 60.5
                shape: Some(ChartMarkerShape::Diamond),
                label: Some("Peak".to_owned()),
                label_placement: None,
                color: None,
            }),
            XyChartMark::Callout(XyCalloutMark {
                x: 10.0,
                y: 48.0,
                text: "Breakout".to_owned(),
                color: None,
                style: crate::spec::CalloutStyle::Card,
                leader_style: crate::spec::CalloutLeaderStyle::Straight,
                pointer: crate::spec::CalloutPointer::None,
            }),
        ],
        chrome: crate::charts::XyChrome::default(),
    };

    let out_a = render_xy_lines(&spec_a, vp, &theme, &shaper).unwrap();
    assert!(
        out_a.diagnostics.is_empty(),
        "scenario 2a must have 0 diagnostics, got {:?}",
        out_a.diagnostics
    );
    let Some(ChartResolvedDomains::Xy { y, .. }) = out_a.scene.domains else {
        panic!("expected Xy domains");
    };
    assert!(
        y.max() >= 80.0,
        "xyPointMarker at y=80 must feed Y auto-domain (got y_max={})",
        y.max()
    );
    let stats_a = out_a
        .scene
        .end_labels
        .expect("expected right-edge PAV stats");
    assert_eq!(
        stats_a.total(),
        2,
        "only x=19 pair belongs to right-edge PAV"
    );
    assert!(
        stats_a.displaced() >= 1,
        "tightly clustered x=19 pair (60.5 vs 60.0) must displace via PAV with connectors"
    );
    let pb_right = f64::from(out_a.scene.plot_box.right().unwrap().get());
    let short_lbl = find_unclipped_text(&out_a.scene, "Short 34.0");
    assert!(
        f64::from(short_lbl.position.x.get()) < pb_right,
        "early-ending series at x=13 must place inline inside plot_box"
    );
    let high_a_lbl = find_unclipped_text(&out_a.scene, "HighA 60.5");
    assert!(
        f64::from(high_a_lbl.position.x.get()) > pb_right,
        "x=19 series must place outside plot_right"
    );
    // Marks with labelPlacement=Legend auto-show marks-only Top legend even while series legend is suppressed.
    assert!(out_a.scene.legend.is_some());

    // (b1) Wide right-side gap (`xLim: [0, 30]` with data ending at `x = 19`):
    //      label stays inline and reserves zero right_pad.
    let wide_gap = XyLinesInput {
        interpolation: crate::spec::LineInterpolation::Linear,
        series: vec![XyLineSeriesInput {
            name: "Series".to_owned(),
            points: vec![
                XyLinePointInput { x: 0.0, y: 10.0 },
                XyLinePointInput { x: 19.0, y: 40.0 },
            ],
            color: None,
            line_style: None,
            marker: SeriesMarker::Circle,
            emphasis: crate::spec::SeriesEmphasis::Secondary,
            marker_placement: None,
        }],
        x_axis_label: None,
        y_axis_label: None,
        x_value_fmt: None,
        y_value_fmt: None,
        x_lim: Some((0.0, 30.0)),
        y_lim: None,
        x_domain_mode: None,
        y_domain_mode: None,
        x_scale: crate::spec::NumericScaleKind::Linear,
        y_scale: crate::spec::NumericScaleKind::Linear,
        end_labels: EndLabelMode::NameAndValue,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::XyChrome::default(),
    };
    let mut wide_gap_none = wide_gap.clone();
    wide_gap_none.end_labels = EndLabelMode::None;
    let out_wide = render_xy_lines(&wide_gap, vp, &theme, &shaper).unwrap();
    let out_wide_none = render_xy_lines(&wide_gap_none, vp, &theme, &shaper).unwrap();
    assert!(out_wide.diagnostics.is_empty());
    assert!(out_wide.scene.end_labels.is_none());
    assert_eq!(
        out_wide.scene.plot_box, out_wide_none.scene.plot_box,
        "wide right-side gap must reserve zero right_pad/top_pad"
    );
    let wide_lbl = find_unclipped_text(&out_wide.scene, "Series 40");
    assert!(
        f64::from(wide_lbl.position.x.get())
            < f64::from(out_wide.scene.plot_box.right().unwrap().get()),
        "wide right-side gap label must stay inline near x=19"
    );

    // (b2) Looping phase trajectory peaking at x=19 and returning to x=2:
    //      terminal x != rightmost plotted x -> stays inline, zero right_pad.
    let phase = XyLinesInput {
        interpolation: crate::spec::LineInterpolation::Linear,
        series: vec![XyLineSeriesInput {
            name: "Cycle".to_owned(),
            points: vec![
                XyLinePointInput { x: 0.0, y: 10.0 },
                XyLinePointInput { x: 19.0, y: 50.0 },
                XyLinePointInput { x: 10.0, y: 70.0 },
                XyLinePointInput { x: 2.0, y: 30.0 },
            ],
            color: None,
            line_style: None,
            marker: SeriesMarker::Circle,
            emphasis: crate::spec::SeriesEmphasis::Secondary,
            marker_placement: None,
        }],
        x_axis_label: None,
        y_axis_label: None,
        x_value_fmt: None,
        y_value_fmt: None,
        x_lim: None,
        y_lim: None,
        x_domain_mode: None,
        y_domain_mode: None,
        x_scale: crate::spec::NumericScaleKind::Linear,
        y_scale: crate::spec::NumericScaleKind::Linear,
        end_labels: EndLabelMode::Name,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::XyChrome::default(),
    };
    let mut phase_none = phase.clone();
    phase_none.end_labels = EndLabelMode::None;
    let out_phase = render_xy_lines(&phase, vp, &theme, &shaper).unwrap();
    let out_phase_none = render_xy_lines(&phase_none, vp, &theme, &shaper).unwrap();
    assert!(out_phase.diagnostics.is_empty());
    assert!(out_phase.scene.end_labels.is_none());
    assert_eq!(
        out_phase.scene.plot_box, out_phase_none.scene.plot_box,
        "looping phase trajectory must reserve zero right_pad/top_pad"
    );

    // (b3) Proximity threshold check: 11 in [0, 12.5] (12% <= 15%) promotes to right-edge PAV,
    //      whereas 11 in [0, 15] (26.7% > 15%) stays inline.
    let make_prox = |x_max: f64| XyLinesInput {
        interpolation: crate::spec::LineInterpolation::Linear,
        series: vec![XyLineSeriesInput {
            name: "Curve".to_owned(),
            points: vec![
                XyLinePointInput { x: 0.0, y: 10.0 },
                XyLinePointInput { x: 11.0, y: 25.0 },
            ],
            color: None,
            line_style: None,
            marker: SeriesMarker::Circle,
            emphasis: crate::spec::SeriesEmphasis::Secondary,
            marker_placement: None,
        }],
        x_axis_label: None,
        y_axis_label: None,
        x_value_fmt: None,
        y_value_fmt: None,
        x_lim: Some((0.0, x_max)),
        y_lim: None,
        x_domain_mode: None,
        y_domain_mode: None,
        x_scale: crate::spec::NumericScaleKind::Linear,
        y_scale: crate::spec::NumericScaleKind::Linear,
        end_labels: EndLabelMode::Name,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::XyChrome::default(),
    };
    assert!(
        render_xy_lines(&make_prox(12.5), vp, &theme, &shaper)
            .unwrap()
            .scene
            .end_labels
            .is_some(),
        "12% gap must promote to right-edge PAV"
    );
    assert!(
        render_xy_lines(&make_prox(15.0), vp, &theme, &shaper)
            .unwrap()
            .scene
            .end_labels
            .is_none(),
        "26.7% gap must route to inline early-ending"
    );

    // (c) Negative + positive early-ending terminal X coordinates order left-to-right by `total_cmp`
    //     (verifying negative IEEE-754 bits are not reversed after positives).
    let neg_early = XyLinesInput {
        interpolation: crate::spec::LineInterpolation::Linear,
        series: vec![
            XyLineSeriesInput {
                name: "NegA".to_owned(),
                points: vec![
                    XyLinePointInput { x: -20.0, y: 10.0 },
                    XyLinePointInput { x: -10.0, y: 20.0 },
                ],
                color: None,
                line_style: None,
                marker: SeriesMarker::Circle,
                emphasis: crate::spec::SeriesEmphasis::Secondary,
                marker_placement: None,
            },
            XyLineSeriesInput {
                name: "NegB".to_owned(),
                points: vec![
                    XyLinePointInput { x: -20.0, y: 30.0 },
                    XyLinePointInput { x: -10.0, y: 22.0 },
                ],
                color: None,
                line_style: None,
                marker: SeriesMarker::Square,
                emphasis: crate::spec::SeriesEmphasis::Secondary,
                marker_placement: None,
            },
            XyLineSeriesInput {
                name: "Pos".to_owned(),
                points: vec![
                    XyLinePointInput { x: -20.0, y: 40.0 },
                    XyLinePointInput { x: 5.0, y: 45.0 },
                ],
                color: None,
                line_style: None,
                marker: SeriesMarker::Diamond,
                emphasis: crate::spec::SeriesEmphasis::Secondary,
                marker_placement: None,
            },
        ],
        x_axis_label: None,
        y_axis_label: None,
        x_value_fmt: None,
        y_value_fmt: None,
        x_lim: Some((-20.0, 20.0)),
        y_lim: None,
        x_domain_mode: None,
        y_domain_mode: None,
        x_scale: crate::spec::NumericScaleKind::Linear,
        y_scale: crate::spec::NumericScaleKind::Linear,
        end_labels: EndLabelMode::Name,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::XyChrome::default(),
    };
    let out_neg = render_xy_lines(&neg_early, vp, &theme, &shaper).unwrap();
    assert!(
        out_neg.diagnostics.is_empty(),
        "negative+positive early-ending groups must resolve cleanly, got {:?}",
        out_neg.diagnostics
    );
    let label_order: Vec<&str> = iter_unclipped_leaves(&out_neg.scene.primitives)
        .filter_map(|p| match p {
            ChartPrimitive::Text(t) if matches!(t.content.as_str(), "NegA" | "NegB" | "Pos") => {
                Some(t.content.as_str())
            }
            _ => None,
        })
        .collect();
    assert_eq!(
        label_order.last().copied(),
        Some("Pos"),
        "negative group (-10.0) must emit before positive group (+5.0), got {label_order:?}"
    );
}

#[test]
fn scenario_3_overflow_free_2d_clipping_degenerate_segments_and_out_of_range_omission() {
    // 1. Direct unit tests on `clip_segment_2d` across extreme magnitudes, steep slopes,
    //    direction preservation, and degenerate/corner-touching cases.
    let clipped_huge =
        clip_segment_2d((-1e308, -1e308), (1e308, 1e308), (0.0, 100.0), (0.0, 100.0))
            .expect("extreme diagonal must intersect [0, 100]^2");
    assert_eq!(clipped_huge, ((0.0, 0.0), (100.0, 100.0)));

    let clipped_max = clip_segment_2d(
        (-f64::MAX, -f64::MAX),
        (f64::MAX, f64::MAX),
        (0.0, 100.0),
        (0.0, 100.0),
    )
    .expect("±f64::MAX diagonal must intersect [0, 100]^2");
    assert_eq!(clipped_max, ((0.0, 0.0), (100.0, 100.0)));

    let clipped_asym =
        clip_segment_2d((-1e308, -1e308), (5e307, 5e307), (0.0, 100.0), (0.0, 100.0))
            .expect("asymmetric huge diagonal must preserve exact slope");
    assert_eq!(clipped_asym, ((0.0, 0.0), (100.0, 100.0)));

    // Direction preserved when traversing right-to-left.
    let clipped_rev =
        clip_segment_2d((1e308, 1e308), (-1e308, -1e308), (0.0, 100.0), (0.0, 100.0)).unwrap();
    assert_eq!(clipped_rev, ((100.0, 100.0), (0.0, 0.0)));

    // Y-dominant steep diagonal crossing both slabs.
    let clipped_steep = clip_segment_2d(
        (-1e307, -1e308),
        (1e307, 1e308),
        (-50.0, 50.0),
        (0.0, 100.0),
    )
    .unwrap();
    assert!((clipped_steep.0.0 - 0.0).abs() < 1e-9 && (clipped_steep.0.1 - 0.0).abs() < 1e-9);
    assert!((clipped_steep.1.0 - 10.0).abs() < 1e-9 && (clipped_steep.1.1 - 100.0).abs() < 1e-9);

    // Segment crossing both X and Y boundaries.
    let clipped_both =
        clip_segment_2d((-20.0, 10.0), (120.0, 150.0), (0.0, 100.0), (0.0, 100.0)).unwrap();
    assert!((clipped_both.0.0 - 0.0).abs() < 1e-9 && (clipped_both.0.1 - 30.0).abs() < 1e-9);
    assert!((clipped_both.1.0 - 70.0).abs() < 1e-9 && (clipped_both.1.1 - 100.0).abs() < 1e-9);

    // Completely outside diagonal misses box.
    assert_eq!(
        clip_segment_2d(
            (-1e308, -1e308),
            (1e308, 1e308),
            (0.0, 100.0),
            (200.0, 300.0)
        ),
        None
    );

    // 2. Full `render_xy_lines` check: extreme diagonal, degenerate zero-length & corner-touch
    //    series, out-of-X-range terminal end label omitted (zero pre-measurement/pad/glyph),
    //    and `clip_state == Clipped`.
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let spy = RecordingMeasurer::new(&shaper);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(440.0), pt(260.0)).unwrap();
    let diag_color = rgb(37, 99, 235);

    let spec = XyLinesInput {
        interpolation: crate::spec::LineInterpolation::Linear,
        series: vec![
            // Extreme diagonal + terminal outside xLim -> stroke clips cleanly to (0,0)->(100,100),
            // out-of-bounds markers omitted, out-of-X-range end label omitted (never measured).
            XyLineSeriesInput {
                name: "ExtremeOob\u{1F680}".to_owned(),
                points: vec![
                    XyLinePointInput {
                        x: -1e308,
                        y: -1e308,
                    },
                    XyLinePointInput { x: 1e308, y: 1e308 },
                ],
                color: Some(diag_color),
                line_style: None,
                marker: SeriesMarker::Circle,
                emphasis: crate::spec::SeriesEmphasis::Secondary,
                marker_placement: None,
            },
            // Zero-length + corner-touching segments only -> emits zero Path primitives and no empty Tagged.
            XyLineSeriesInput {
                name: "Corner".to_owned(),
                points: vec![
                    XyLinePointInput { x: -10.0, y: 10.0 },
                    XyLinePointInput { x: 10.0, y: -10.0 },
                ],
                color: Some(rgb(16, 185, 129)),
                line_style: None,
                marker: SeriesMarker::None,
                emphasis: crate::spec::SeriesEmphasis::Secondary,
                marker_placement: None,
            },
            // In-X-range series whose last_y is outside yLim -> end label clamps to plot_top,
            // zero marker drawn at terminal.
            XyLineSeriesInput {
                name: "ClampedY".to_owned(),
                points: vec![
                    XyLinePointInput { x: 20.0, y: 50.0 },
                    XyLinePointInput { x: 95.0, y: 250.0 },
                ],
                color: Some(rgb(245, 158, 11)),
                line_style: None,
                marker: SeriesMarker::Circle,
                emphasis: crate::spec::SeriesEmphasis::Secondary,
                marker_placement: None,
            },
        ],
        x_axis_label: None,
        y_axis_label: None,
        x_value_fmt: None,
        y_value_fmt: None,
        x_lim: Some((0.0, 100.0)),
        y_lim: Some((0.0, 100.0)),
        x_domain_mode: None,
        y_domain_mode: None,
        x_scale: crate::spec::NumericScaleKind::Linear,
        y_scale: crate::spec::NumericScaleKind::Linear,
        end_labels: EndLabelMode::Name,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::XyChrome::default(),
    };

    let out = render_xy_lines(&spec, vp, &theme, &spy).unwrap();
    assert!(
        out.diagnostics.is_empty(),
        "out-of-X-range unmeasured emoji label must not emit MISSING_GLYPH, got {:?}",
        out.diagnostics
    );
    assert_eq!(out.scene.clip_state, ChartClipState::Clipped);

    // Out-of-X-range series end label was never measured or emitted.
    assert!(
        !spy.queries
            .borrow()
            .iter()
            .any(|(txt, _)| txt.contains("ExtremeOob")),
        "out-of-X-range end label must not be pre-measured"
    );

    // Extreme diagonal clipped cleanly from plot_box bottom-left (0, 0) to top-right (100, 100).
    let pb = out.scene.plot_box;
    let diag_cmds: Vec<&[PathCommand]> = out
        .scene
        .iter_clipped_leaves()
        .filter_map(|p| match p {
            ChartPrimitive::Path {
                commands,
                stroke: Some(s),
                ..
            } if s.color == diag_color => Some(commands.as_slice()),
            _ => None,
        })
        .collect();
    assert_eq!(diag_cmds.len(), 1);
    let [PathCommand::MoveTo(p0), PathCommand::LineTo(p1)] = diag_cmds[0] else {
        panic!(
            "expected 2-point clipped diagonal path, got {:?}",
            diag_cmds[0]
        );
    };
    assert!(
        (p0.x.get() - pb.x().get()).abs() < 1e-2
            && (p0.y.get() - pb.bottom().unwrap().get()).abs() < 1e-2
            && (p1.x.get() - pb.right().unwrap().get()).abs() < 1e-2
            && (p1.y.get() - pb.y().get()).abs() < 1e-2,
        "expected extreme diagonal clipped to exact corners of {pb:?}, got ({p0:?}, {p1:?})"
    );

    // Corner-touching series emitted zero paths, and zero empty Tagged wrappers exist anywhere.
    let corner_paths = out
        .scene
        .iter_clipped_leaves()
        .filter(|p| matches!(p, ChartPrimitive::Path { stroke: Some(s), .. } if s.color == rgb(16, 185, 129)))
        .count();
    assert_eq!(corner_paths, 0, "corner-touching segment must emit 0 paths");

    fn assert_no_empty_tagged(prims: &[ChartPrimitive]) {
        for prim in prims {
            match prim {
                ChartPrimitive::Tagged { children, .. } => {
                    assert!(!children.is_empty(), "found empty Tagged wrapper");
                    assert_no_empty_tagged(children);
                }
                ChartPrimitive::ClipRect { children, .. } => assert_no_empty_tagged(children),
                ChartPrimitive::Rect { .. }
                | ChartPrimitive::Line { .. }
                | ChartPrimitive::Path { .. }
                | ChartPrimitive::Polygon { .. }
                | ChartPrimitive::Circle { .. }
                | ChartPrimitive::Text(_) => {}
            }
        }
    }
    assert_no_empty_tagged(&out.scene.primitives);

    // Only ClampedY's in-bounds point (20, 50) emitted a marker (0 for ExtremeOob, 0 for ClampedY's y=250).
    let marker_count = out
        .scene
        .iter_clipped_leaves()
        .filter(|p| matches!(p, ChartPrimitive::Circle { .. }))
        .count();
    assert_eq!(marker_count, 1);

    // ClampedY's right-edge label emitted, while 0.0 exclusion on positive explicit yLim does NOT set Clipped.
    let _ = find_unclipped_text(&out.scene, "ClampedY");
    let positive_only = XyLinesInput {
        interpolation: crate::spec::LineInterpolation::Linear,
        series: vec![XyLineSeriesInput {
            name: "Pos".to_owned(),
            points: vec![
                XyLinePointInput { x: 10.0, y: 20.0 },
                XyLinePointInput { x: 20.0, y: 40.0 },
            ],
            color: None,
            line_style: None,
            marker: SeriesMarker::Circle,
            emphasis: crate::spec::SeriesEmphasis::Secondary,
            marker_placement: None,
        }],
        x_axis_label: None,
        y_axis_label: None,
        x_value_fmt: None,
        y_value_fmt: None,
        x_lim: Some((10.0, 20.0)),
        y_lim: Some((20.0, 40.0)),
        x_domain_mode: None,
        y_domain_mode: None,
        x_scale: crate::spec::NumericScaleKind::Linear,
        y_scale: crate::spec::NumericScaleKind::Linear,
        end_labels: EndLabelMode::None,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::XyChrome::default(),
    };
    let out_pos = render_xy_lines(&positive_only, vp, &theme, &shaper).unwrap();
    assert_eq!(
        out_pos.scene.clip_state,
        ChartClipState::Unclipped,
        "explicit limits excluding 0.0 must stay Unclipped when all points lie within limits"
    );
}

#[test]
fn right_edge_pav_clamps_against_overlapping_wide_y_axis_label_without_corrupting_bottom() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(300.0), pt(220.0)).unwrap();

    // Very wide yAxisLabel extends horizontally past plot_right + end_label_gap, sitting above plot_top;
    // top-right series sits at y = 100 (plot_top), bottom-right series sits at y = 0 (plot_bottom).
    let spec = XyLinesInput {
        interpolation: crate::spec::LineInterpolation::Linear,
        series: vec![
            XyLineSeriesInput {
                name: "TopSeries".to_owned(),
                points: vec![
                    XyLinePointInput { x: 0.0, y: 50.0 },
                    XyLinePointInput { x: 10.0, y: 100.0 },
                ],
                color: None,
                line_style: None,
                marker: SeriesMarker::Circle,
                emphasis: crate::spec::SeriesEmphasis::Secondary,
                marker_placement: None,
            },
            XyLineSeriesInput {
                name: "BotSeries".to_owned(),
                points: vec![
                    XyLinePointInput { x: 0.0, y: 20.0 },
                    XyLinePointInput { x: 10.0, y: 0.0 },
                ],
                color: None,
                line_style: None,
                marker: SeriesMarker::Square,
                emphasis: crate::spec::SeriesEmphasis::Secondary,
                marker_placement: None,
            },
        ],
        x_axis_label: None,
        y_axis_label: Some(
            "Very Wide Y-Axis Label Reaching Across The Right Margin Band".to_owned(),
        ),
        x_value_fmt: None,
        y_value_fmt: None,
        x_lim: Some((0.0, 10.0)),
        y_lim: Some((0.0, 100.0)),
        x_domain_mode: None,
        y_domain_mode: None,
        x_scale: crate::spec::NumericScaleKind::Linear,
        y_scale: crate::spec::NumericScaleKind::Linear,
        end_labels: EndLabelMode::Name,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::XyChrome::default(),
    };

    let out = render_xy_lines(&spec, vp, &theme, &shaper).unwrap();
    assert!(
        out.diagnostics.is_empty(),
        "wide yAxisLabel must clamp allowed_top cleanly without colliding or corrupting allowed_bottom, got {:?}",
        out.diagnostics
    );
    let top_lbl = find_unclipped_text(&out.scene, "TopSeries");
    let bot_lbl = find_unclipped_text(&out.scene, "BotSeries");
    assert!(
        top_lbl.position.y < bot_lbl.position.y,
        "TopSeries must remain cleanly above BotSeries"
    );
}

#[test]
fn clip_segment_2d_underflowing_and_subnormal_slopes_preserve_precision_and_symmetry() {
    // 1. X-dominant underflow (`|m| == 0.0` despite non-constant `y`).
    let x_dom_fwd = clip_segment_2d((-1e308, -1e-20), (1e308, 2e-20), (0.0, 100.0), (0.0, 1e-20))
        .expect("X-dominant underflowing segment must intersect [0, 100] x [0, 1e-20]");
    assert_eq!(x_dom_fwd.0.0, 0.0);
    assert_eq!(x_dom_fwd.1.0, 100.0);
    assert!(
        (x_dom_fwd.0.1 - 5e-21).abs() < 1e-34 && (x_dom_fwd.1.1 - 5e-21).abs() < 1e-34,
        "expected y ~= 5e-21, got {x_dom_fwd:?}"
    );
    let x_dom_rev = clip_segment_2d((1e308, 2e-20), (-1e308, -1e-20), (0.0, 100.0), (0.0, 1e-20))
        .expect("reversed X-dominant underflowing segment must intersect");
    assert_eq!(x_dom_rev, (x_dom_fwd.1, x_dom_fwd.0));

    // 2. Y-dominant underflow mirror.
    let y_dom_fwd = clip_segment_2d((-1e-20, -1e308), (2e-20, 1e308), (0.0, 1e-20), (0.0, 100.0))
        .expect("Y-dominant underflowing segment must intersect [0, 1e-20] x [0, 100]");
    assert_eq!(y_dom_fwd.0.1, 0.0);
    assert_eq!(y_dom_fwd.1.1, 100.0);
    assert!(
        (y_dom_fwd.0.0 - 5e-21).abs() < 1e-34 && (y_dom_fwd.1.0 - 5e-21).abs() < 1e-34,
        "expected x ~= 5e-21, got {y_dom_fwd:?}"
    );
    let y_dom_rev = clip_segment_2d((2e-20, 1e308), (-1e-20, -1e308), (0.0, 1e-20), (0.0, 100.0))
        .expect("reversed Y-dominant underflowing segment must intersect");
    assert_eq!(y_dom_rev, (y_dom_fwd.1, y_dom_fwd.0));

    // 3. Subnormal non-zero slope (`0 < |m| < f64::MIN_POSITIVE`) forward & reversed.
    let sub_fwd = clip_segment_2d(
        (-6e307, -4.2e-16),
        (1.2e308, 8.4e-16),
        (0.0, 100.0),
        (0.0, 1e-16),
    )
    .expect("subnormal-slope segment through origin must intersect [0, 100] x [0, 1e-16]");
    assert_eq!(sub_fwd.0.0, 0.0);
    assert_eq!(sub_fwd.1.0, 100.0);
    assert!(
        sub_fwd.0.1 >= 0.0 && sub_fwd.0.1 < 1e-30 && sub_fwd.1.1 >= 0.0 && sub_fwd.1.1 < 1e-30,
        "expected subnormal-slope y near 0.0, got {sub_fwd:?}"
    );
    let sub_rev = clip_segment_2d(
        (1.2e308, 8.4e-16),
        (-6e307, -4.2e-16),
        (0.0, 100.0),
        (0.0, 1e-16),
    )
    .expect("reversed subnormal-slope segment must intersect");
    assert_eq!(sub_rev, (sub_fwd.1, sub_fwd.0));

    // 4. Close large secondary endpoints (`far_b - near_b = 0.5` exact via Sterbenz + FMA).
    let close_fwd = clip_segment_2d(
        (-6e307, 1e15),
        (1.2e308, 1e15 + 0.5),
        (0.0, 100.0),
        (1e15, 1e15 + 0.5),
    )
    .expect("close large endpoints segment must intersect [0, 100] x [1e15, 1e15 + 0.5]");
    assert_eq!(close_fwd.0.0, 0.0);
    assert_eq!(close_fwd.1.0, 100.0);
    let expected_y = 1e15 + 0.125; // nearest f64 to 1e15 + 1/6 (1 ULP = 0.125)
    assert_eq!(
        close_fwd.0.1, expected_y,
        "FMA must preserve exact Sterbenz difference without extra ULP loss"
    );
    assert_eq!(close_fwd.1.1, expected_y);
    let close_rev = clip_segment_2d(
        (1.2e308, 1e15 + 0.5),
        (-6e307, 1e15),
        (0.0, 100.0),
        (1e15, 1e15 + 0.5),
    )
    .expect("reversed close large endpoints segment must intersect");
    assert_eq!(close_rev, (close_fwd.1, close_fwd.0));
}

#[test]
fn right_edge_pav_lifts_clear_of_compact_large_hanging_x_tick_above_plot_bottom() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let mut theme = sample_theme();
    // JetBrains Mono has (ascent - cap_height) / em = 0.29, so at compact tickSize = 16pt
    // ascent - cap_height = 4.64pt > compact tick_gap (4.0pt), causing Hanging tick box.top < plot_bottom.
    theme.font_families = vec!["JetBrains Mono".to_owned()];
    theme.typography.compact.tick_size = pt(16.0);
    let vp = ChartViewport::new(pt(240.0), pt(160.0)).unwrap();

    let spec = XyLinesInput {
        interpolation: crate::spec::LineInterpolation::Linear,
        series: vec![
            XyLineSeriesInput {
                name: "Top".to_owned(),
                points: vec![
                    XyLinePointInput { x: 0.0, y: 20.0 },
                    XyLinePointInput { x: 19.0, y: 100.0 },
                ],
                color: None,
                line_style: None,
                marker: SeriesMarker::Circle,
                emphasis: crate::spec::SeriesEmphasis::Secondary,
                marker_placement: None,
            },
            XyLineSeriesInput {
                name: "Bot".to_owned(),
                points: vec![
                    XyLinePointInput { x: 0.0, y: 15.0 },
                    XyLinePointInput { x: 19.0, y: 0.0 },
                ],
                color: None,
                line_style: None,
                marker: SeriesMarker::Square,
                emphasis: crate::spec::SeriesEmphasis::Secondary,
                marker_placement: None,
            },
        ],
        x_axis_label: None,
        y_axis_label: None,
        x_value_fmt: Some(ValueFormatSpec::parse("{:.0f} mo").unwrap()),
        y_value_fmt: Some(ValueFormatSpec::parse("{:.0f}").unwrap()),
        x_lim: None,
        y_lim: None,
        x_domain_mode: None,
        y_domain_mode: None,
        x_scale: crate::spec::NumericScaleKind::Linear,
        y_scale: crate::spec::NumericScaleKind::Linear,
        end_labels: EndLabelMode::NameAndValue,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::XyChrome::default(),
    };

    let out = render_xy_lines(&spec, vp, &theme, &shaper).unwrap();
    let plot_bottom = out.scene.plot_box.bottom().unwrap();
    let tick_20 = find_text(&out.scene, "20 mo");
    let tick_20_rect = measure_chart_text_aabb(&shaper, &out.scene.font_families, tick_20);
    assert!(
        tick_20_rect.y() < plot_bottom,
        "repro precondition: compact tickSize=16 Hanging X-tick top ({:?}) must dip above plot_bottom ({plot_bottom:?})",
        tick_20_rect.y()
    );
    assert!(
        out.diagnostics.is_empty(),
        "Bot 0 must lift clear of `20 mo` with 0 diagnostics, got {:?}",
        out.diagnostics
    );

    let bot_lbl = find_unclipped_text(&out.scene, "Bot 0");
    let bot_rect = measure_chart_text_aabb(&shaper, &out.scene.font_families, bot_lbl);
    assert!(
        !rects_overlap_strict(bot_rect, tick_20_rect),
        "Bot 0 ({bot_rect:?}) must not overlap `20 mo` ({tick_20_rect:?})"
    );
    assert!(
        bot_rect.bottom().unwrap() <= tick_20_rect.y(),
        "Bot 0 bottom ({:?}) must sit above `20 mo` top ({:?})",
        bot_rect.bottom().unwrap(),
        tick_20_rect.y()
    );
}

#[test]
fn editorial_tier_1a_xy_lines_top_x_axis_bottom_pad_emphasis_and_marker_placement() {
    use crate::charts::{
        ChartVisibility, MarkerPlacement, SeriesEmphasis, XAxisPosition, XyChrome, XyTickMarksMode,
    };

    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(460.0), pt(240.0)).unwrap();

    // 1. Scenario 5: xAxisPosition: Top (and xAxis: Hidden) with right-edge endLabels including
    //    a series ending at y = d_min reserves bottom_pad so lowest end label stays unclamped.
    for chrome in [
        XyChrome {
            x_axis_position: XAxisPosition::Top,
            tick_marks: XyTickMarksMode::X,
            ..XyChrome::default()
        },
        XyChrome {
            x_axis: ChartVisibility::Hidden,
            ..XyChrome::default()
        },
    ] {
        let spec = XyLinesInput {
            interpolation: crate::spec::LineInterpolation::Linear,
            series: vec![
                XyLineSeriesInput {
                    name: "TopEnd".to_owned(),
                    points: vec![
                        XyLinePointInput { x: 0.0, y: 50.0 },
                        XyLinePointInput { x: 10.0, y: 100.0 },
                    ],
                    color: Some(rgb(30, 58, 138)),
                    line_style: None,
                    marker: SeriesMarker::Circle,
                    emphasis: SeriesEmphasis::Primary,
                    marker_placement: Some(MarkerPlacement::Last),
                },
                XyLineSeriesInput {
                    name: "BotEnd".to_owned(),
                    points: vec![
                        XyLinePointInput { x: 0.0, y: 40.0 },
                        XyLinePointInput { x: 10.0, y: 0.0 },
                    ],
                    color: Some(rgb(15, 118, 110)),
                    line_style: None,
                    marker: SeriesMarker::Square,
                    emphasis: SeriesEmphasis::Secondary,
                    marker_placement: Some(MarkerPlacement::Endpoints),
                },
            ],
            x_axis_label: Some("Months".to_owned()),
            y_axis_label: Some("Rate".to_owned()),
            x_value_fmt: None,
            y_value_fmt: None,
            x_lim: Some((0.0, 10.0)),
            y_lim: Some((0.0, 100.0)),
            x_domain_mode: None,
            y_domain_mode: None,
            x_scale: crate::spec::NumericScaleKind::Linear,
            y_scale: crate::spec::NumericScaleKind::Linear,
            end_labels: EndLabelMode::NameAndValue,
            legend_loc: Some(ChartLegendLoc::Bottom),
            legend_ncol: None,
            marks: Vec::new(),
            chrome,
        };
        let out = render_xy_lines(&spec, vp, &theme, &shaper).unwrap();
        assert!(
            out.diagnostics.is_empty(),
            "chrome={chrome:?}: {:?}",
            out.diagnostics
        );
        let bot_lbl = find_unclipped_text(&out.scene, "BotEnd 0");
        let plot_bot = out.scene.plot_box.bottom().unwrap().get();
        assert!(
            (bot_lbl.position.y.get() - plot_bot).abs() <= 1.0,
            "BotEnd 0 must stay unclamped at plot_bottom ({plot_bot}), got {}",
            bot_lbl.position.y.get()
        );
    }

    // 2. Scenario 7: Tier paint order (Muted -> Secondary -> Primary, strokes then markers per tier),
    //    exact stroke widths/marker radii/weights/muted alpha/contrast fallback, and markerPlacement.
    let c_pri = rgb(30, 58, 138);
    let c_mut = rgb(140, 140, 140); // dimmed at 0.50 alpha fails 3:1 over #FFFFFF -> muted_label_color
    let c_sec = rgb(13, 115, 119);
    let emph_spec = XyLinesInput {
        interpolation: crate::spec::LineInterpolation::Linear,
        series: vec![
            XyLineSeriesInput {
                name: "Primary".to_owned(),
                points: vec![
                    XyLinePointInput { x: 0.0, y: 20.0 },
                    XyLinePointInput { x: 5.0, y: 55.0 },
                    XyLinePointInput { x: 10.0, y: 90.0 },
                ],
                color: Some(c_pri),
                line_style: None,
                marker: SeriesMarker::Circle,
                emphasis: SeriesEmphasis::Primary,
                marker_placement: Some(MarkerPlacement::Last),
            },
            XyLineSeriesInput {
                name: "Muted".to_owned(),
                points: vec![
                    XyLinePointInput { x: 0.0, y: 10.0 },
                    XyLinePointInput { x: 5.0, y: 40.0 },
                    XyLinePointInput { x: 10.0, y: 45.0 },
                ],
                color: Some(c_mut),
                line_style: None,
                marker: SeriesMarker::Circle,
                emphasis: SeriesEmphasis::Muted,
                marker_placement: Some(MarkerPlacement::Endpoints),
            },
            XyLineSeriesInput {
                name: "Secondary".to_owned(),
                points: vec![XyLinePointInput { x: 5.0, y: 65.0 }], // 1-point series with Endpoints -> 1 marker
                color: Some(c_sec),
                line_style: None,
                marker: SeriesMarker::Circle,
                emphasis: SeriesEmphasis::Secondary,
                marker_placement: Some(MarkerPlacement::Endpoints),
            },
        ],
        x_axis_label: None,
        y_axis_label: None,
        x_value_fmt: None,
        y_value_fmt: None,
        x_lim: Some((0.0, 10.0)),
        y_lim: Some((0.0, 100.0)),
        x_domain_mode: None,
        y_domain_mode: None,
        x_scale: crate::spec::NumericScaleKind::Linear,
        y_scale: crate::spec::NumericScaleKind::Linear,
        end_labels: EndLabelMode::Name,
        legend_loc: Some(ChartLegendLoc::Top),
        legend_ncol: None,
        marks: Vec::new(),
        chrome: XyChrome::default(),
    };
    let out_e = render_xy_lines(&emph_spec, vp, &theme, &shaper).unwrap();
    assert!(out_e.diagnostics.is_empty(), "{:?}", out_e.diagnostics);

    // Check paint order inside ClipRect: Muted stroke/markers before Secondary marker before Primary stroke/marker.
    let clipped = clipped_children_for_plot(&out_e.scene.primitives, out_e.scene.plot_box);
    let mut kinds: Vec<(&'static str, f32)> = Vec::new();
    for prim in &clipped {
        match prim {
            ChartPrimitive::Path {
                stroke: Some(s), ..
            } => kinds.push(("stroke", s.width.get())),
            ChartPrimitive::Circle { radius, .. } => kinds.push(("marker", radius.get())),
            _ => {}
        }
    }
    // Muted: 1 stroke (0.95), 2 endpoint markers (2.25)
    // Secondary: 0 strokes (1-point), 1 marker (3.0)
    // Primary: 1 stroke (2.0), 1 last marker (3.5)
    assert_eq!(
        kinds,
        vec![
            ("stroke", 0.95),
            ("marker", 2.25),
            ("marker", 2.25),
            ("marker", 3.0),
            ("stroke", 2.0),
            ("marker", 3.5),
        ]
    );
    // Muted end label uses weight 400 and falls back to theme.muted_label_color; Primary uses weight 600.
    let pri_lbl = find_unclipped_text(&out_e.scene, "Primary");
    let mut_lbl = find_unclipped_text(&out_e.scene, "Muted");
    assert_eq!(pri_lbl.weight, 600);
    assert_eq!(mut_lbl.weight, 400);
    assert_eq!(mut_lbl.color, theme.muted_label_color);

    // 3. Pass 3 rejects marker: None + explicit markerPlacement.
    let mut bad_mp = emph_spec;
    bad_mp.series[0].marker = SeriesMarker::None;
    bad_mp.series[0].marker_placement = Some(MarkerPlacement::Last);
    assert!(matches!(
        render_xy_lines(&bad_mp, vp, &theme, &shaper),
        Err(ChartError::InvalidInput {
            field: "series",
            ..
        })
    ));
}

#[test]
fn xy_lines_applies_default_and_custom_theme_line_widths_across_viewports() {
    use crate::charts::{ChartLineWidthScale, ChartLineWidths, SeriesEmphasis};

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

    let spec = XyLinesInput {
        interpolation: crate::spec::LineInterpolation::Linear,
        series: vec![
            XyLineSeriesInput {
                name: "Primary".to_owned(),
                points: vec![
                    XyLinePointInput { x: 0.0, y: 60.0 },
                    XyLinePointInput { x: 10.0, y: 90.0 },
                ],
                color: Some(rgb(30, 58, 138)),
                line_style: None,
                marker: SeriesMarker::None,
                emphasis: SeriesEmphasis::Primary,
                marker_placement: None,
            },
            XyLineSeriesInput {
                name: "Secondary".to_owned(),
                points: vec![
                    XyLinePointInput { x: 0.0, y: 35.0 },
                    XyLinePointInput { x: 10.0, y: 55.0 },
                ],
                color: Some(rgb(16, 185, 129)),
                line_style: None,
                marker: SeriesMarker::None,
                emphasis: SeriesEmphasis::Secondary,
                marker_placement: None,
            },
            XyLineSeriesInput {
                name: "Muted".to_owned(),
                points: vec![
                    XyLinePointInput { x: 0.0, y: 10.0 },
                    XyLinePointInput { x: 10.0, y: 20.0 },
                ],
                color: Some(rgb(100, 116, 139)),
                line_style: None,
                marker: SeriesMarker::None,
                emphasis: SeriesEmphasis::Muted,
                marker_placement: None,
            },
        ],
        x_axis_label: None,
        y_axis_label: None,
        x_value_fmt: None,
        y_value_fmt: None,
        x_lim: Some((0.0, 10.0)),
        y_lim: Some((0.0, 100.0)),
        x_domain_mode: None,
        y_domain_mode: None,
        x_scale: crate::spec::NumericScaleKind::Linear,
        y_scale: crate::spec::NumericScaleKind::Linear,
        end_labels: EndLabelMode::None,
        legend_loc: Some(ChartLegendLoc::Top),
        legend_ncol: None,
        chrome: crate::charts::XyChrome::default(),
        marks: Vec::new(),
    };

    let reg_vp = ChartViewport::new(pt(460.0), pt(250.0)).unwrap();
    let cmp_vp = ChartViewport::new(pt(240.0), pt(160.0)).unwrap();

    for (theme, vp, expected_strokes, expected_swatches) in [
        (
            &default_theme,
            reg_vp,
            vec![0.95_f32, 1.4_f32, 2.0_f32],
            vec![2.0_f32, 1.4_f32, 0.95_f32],
        ),
        (
            &default_theme,
            cmp_vp,
            vec![0.8_f32, 1.15_f32, 1.6_f32],
            vec![2.0_f32, 1.4_f32, 0.95_f32],
        ),
        (
            &custom_theme,
            reg_vp,
            vec![1.2_f32, 2.2_f32, 4.0_f32],
            vec![3.0_f32, 2.2_f32, 1.2_f32],
        ),
        (
            &custom_theme,
            cmp_vp,
            vec![0.9_f32, 1.5_f32, 2.2_f32],
            vec![3.0_f32, 2.2_f32, 1.2_f32],
        ),
    ] {
        let out = render_xy_lines(&spec, vp, theme, &shaper).unwrap();
        assert!(out.diagnostics.is_empty(), "{:?}", out.diagnostics);
        let strokes: Vec<f32> =
            clipped_children_for_plot(&out.scene.primitives, out.scene.plot_box)
                .iter()
                .filter_map(|p| match p {
                    ChartPrimitive::Path {
                        stroke: Some(s), ..
                    } => Some(s.width.get()),
                    _ => None,
                })
                .collect();
        assert_eq!(strokes, expected_strokes);

        let swatches: Vec<f32> = iter_unclipped_leaves(&out.scene.primitives)
            .filter_map(|p| match p {
                ChartPrimitive::Line { start, end, stroke }
                    if start.y == end.y
                        && start.y.get() < out.scene.plot_box.y().get()
                        && (end.x.get() - start.x.get() - 16.0).abs() < 1e-2 =>
                {
                    Some(stroke.width.get())
                }
                _ => None,
            })
            .collect();
        assert_eq!(swatches, expected_swatches);
    }
}
