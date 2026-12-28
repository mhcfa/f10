//! Structural invariant tests for layer-preserving chart semantic tagging (Scenarios 4 & 5).

use super::{bundled_latin_fonts, pt, rgb, sample_theme};
use crate::charts::marks::{
    BandMark, BandSpan, CalloutMark, CategoryLineMark, CategoryLinePosition, ChartMark,
    GrowthArrowMark, LineOverlayAxis, LineOverlayMark, MarkLabelPlacement, PointMarkerMark,
    ReferenceLineMark, XyBandMark, XyBandSpan, XyCalloutMark, XyChartMark, XyPointMarkerMark,
    XyReferenceLineMark,
};
use crate::charts::tag::{
    ChartChromeKind, ChartGeometryAnchor, ChartPart, ChartRole, ChartTag, ChartTarget,
};
use crate::charts::{
    AreaSeriesInput, BarColorMode, BarSeriesInput, BubbleInput, BubblePointInput,
    BubbleSeriesInput, BubbleSizeLegendLoc, ChartLegendLoc, ChartMarkerShape, ChartPrimitive,
    ChartScene, ChartViewport, DivergingFootballFieldRangeInput, DonutInput, EndLabelMode,
    FootballFieldInput, FootballFieldMode, FootballFieldRangeInput, GroupedBarsInput,
    GroupedHorizontalBarsInput, GroupedTreemapInput, HorizontalBarsInput, LineGapMode,
    LineSeriesInput, MultiScenarioLinesInput, PieInput, PieLegendLoc, PieSliceInput, SankeyInput,
    SankeyLinkInput, SankeyNodeInput, SankeyNodeLabelMode, SankeyStageInput, ScatterInput,
    ScatterPointInput, ScatterSeriesInput, SegmentLabelMode, SeriesMarker, SliceLabelMode,
    SliceLabelPlacement, StackMode, StackedAreaInput, StackedHorizontalBarsInput,
    StackedTimelineBarsInput, TimelineBarsInput, TreemapGroupInput, TreemapInput, TreemapItemInput,
    TreemapLabelMode, TreemapLegendLoc, TreemapSort, VarianceBridgeInput, VarianceBridgeStepInput,
    XyLinePointInput, XyLineSeriesInput, XyLinesInput, render_bubble, render_donut,
    render_football_field, render_grouped_bars, render_grouped_horizontal_bars,
    render_grouped_treemap, render_horizontal_bars, render_multi_scenario_lines, render_pie,
    render_sankey, render_scatter, render_stacked_area, render_stacked_horizontal_bars,
    render_stacked_timeline_bars, render_timeline_bars, render_treemap, render_variance_bridge,
    render_xy_lines,
};
use crate::format::ValueFormatSpec;
use crate::spec::{BridgeStepKind, StrokeStyle, XyAxis};
use crate::text::TextShaper;

/// Walks `scene.primitives` asserting exact depth-1 tagging, zero empty or nested `Tagged`
/// wrappers, `ChartTag::role()` separation, backdrop target parity, and leaf-iterator consistency.
fn audit_scene_tagging<'a>(
    name: &str,
    scene: &'a ChartScene,
) -> Vec<(&'a ChartTag, &'a ChartPrimitive)> {
    fn walk<'a>(
        name: &str,
        primitives: &'a [ChartPrimitive],
        enclosing: Option<&'a ChartTag>,
        out: &mut Vec<(&'a ChartTag, &'a ChartPrimitive)>,
        clipped_count: &mut usize,
        inside_clip: bool,
    ) {
        for prim in primitives {
            match prim {
                ChartPrimitive::ClipRect { children, .. } => {
                    assert!(
                        enclosing.is_none(),
                        "{name}: ClipRect must not appear inside a Tagged wrapper"
                    );
                    assert!(
                        !inside_clip,
                        "{name}: ClipRect must not be nested inside another ClipRect"
                    );
                    walk(name, children, None, out, clipped_count, true);
                }
                ChartPrimitive::Tagged { tag, children } => {
                    assert!(
                        enclosing.is_none(),
                        "{name}: nested Tagged wrapper found ({tag:?} inside {enclosing:?})"
                    );
                    assert!(
                        !children.is_empty(),
                        "{name}: empty Tagged wrapper found for {tag:?}"
                    );
                    walk(name, children, Some(tag), out, clipped_count, inside_clip);
                }
                ChartPrimitive::Rect { .. }
                | ChartPrimitive::Line { .. }
                | ChartPrimitive::Path { .. }
                | ChartPrimitive::Polygon { .. }
                | ChartPrimitive::Circle { .. }
                | ChartPrimitive::Text(_) => {
                    let tag = enclosing.unwrap_or_else(|| {
                        panic!("{name}: untagged leaf primitive found: {prim:?}")
                    });
                    match tag {
                        ChartTag::Chrome(_) => assert_eq!(tag.role(), ChartRole::Chrome),
                        ChartTag::Target {
                            target: ChartTarget::Mark { .. },
                            ..
                        } => assert_eq!(tag.role(), ChartRole::Mark),
                        ChartTag::Target { .. } => assert_eq!(tag.role(), ChartRole::Data),
                    }
                    out.push((tag, prim));
                    if inside_clip {
                        *clipped_count += 1;
                    }
                }
            }
        }
    }

    let mut tagged_leaves = Vec::new();
    let mut clipped_count = 0_usize;
    walk(
        name,
        &scene.primitives,
        None,
        &mut tagged_leaves,
        &mut clipped_count,
        false,
    );

    assert_eq!(
        scene.iter_leaves().count(),
        tagged_leaves.len(),
        "{name}: ChartScene::iter_leaves count mismatch"
    );
    assert_eq!(
        scene.iter_clipped_leaves().count(),
        clipped_count,
        "{name}: ChartScene::iter_clipped_leaves count mismatch"
    );

    // Every emitted Backdrop must belong to a target that also emits a Label.
    for (tag, _) in &tagged_leaves {
        if let ChartTag::Target {
            target,
            part: ChartPart::Backdrop,
            ..
        } = tag
        {
            let has_matching_label = tagged_leaves.iter().any(|(other, _)| {
                matches!(
                    other,
                    ChartTag::Target {
                        target: other_target,
                        part: ChartPart::Label,
                        ..
                    } if other_target == target
                )
            });
            assert!(
                has_matching_label,
                "{name}: Backdrop for {target:?} has no matching Label primitive"
            );
        }
    }

    tagged_leaves
}

fn has_target_part(
    leaves: &[(&ChartTag, &ChartPrimitive)],
    expected_target: &ChartTarget,
    expected_part: ChartPart,
) -> bool {
    leaves.iter().any(|(tag, _)| {
        matches!(
            tag,
            ChartTag::Target { target, part, .. }
                if target == expected_target && *part == expected_part
        )
    })
}

fn has_chrome(leaves: &[(&ChartTag, &ChartPrimitive)], expected_kind: ChartChromeKind) -> bool {
    leaves
        .iter()
        .any(|(tag, _)| matches!(tag, ChartTag::Chrome(kind) if *kind == expected_kind))
}

#[test]
fn scenario_4_all_17_chart_presets_tagging_roles_anchors_and_zero_baseline() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(460.0), pt(260.0)).unwrap();

    // 1. timelineBars (positive + negative + forecast zone + divider + legend)
    let tb = TimelineBarsInput {
        style: crate::spec::BarStyle::Bar,
        categories: ["FY22", "FY23", "FY24E", "FY25E"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        values: vec![-20.0, 45.0, 80.0, 110.0],
        forecast_start: Some(2),
        actual_color: None,
        forecast_color: None,
        actual_label: None,
        forecast_label: None,
        axis_label: Some("Revenue".to_owned()),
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
    let out_tb = render_timeline_bars(&tb, vp, &theme, &shaper).unwrap();
    let leaves_tb = audit_scene_tagging("timelineBars", &out_tb.scene);
    let Some(ChartGeometryAnchor::BaselineY(tb_y0)) = out_tb.scene.zero_baseline else {
        panic!("timelineBars must expose Some(BaselineY)");
    };
    assert!(has_chrome(&leaves_tb, ChartChromeKind::ForecastZone));
    assert!(has_chrome(&leaves_tb, ChartChromeKind::Grid));
    assert!(has_chrome(&leaves_tb, ChartChromeKind::Axis));
    assert!(has_chrome(&leaves_tb, ChartChromeKind::Legend));
    for c in 0..4 {
        let tgt = ChartTarget::Bar { category_index: c };
        assert!(leaves_tb.iter().any(|(t, _)| {
            *t == &ChartTag::target(
                tgt.clone(),
                ChartPart::Shape,
                Some(ChartGeometryAnchor::BaselineY(tb_y0)),
            )
        }));
        assert!(has_target_part(&leaves_tb, &tgt, ChartPart::Label));
    }

    // 2. horizontalBars
    let hb = HorizontalBarsInput {
        style: crate::spec::BarStyle::Bar,
        categories: ["A", "B", "C"].into_iter().map(str::to_owned).collect(),
        values: vec![-15.0, 40.0, 75.0],
        color_mode: BarColorMode::BySign,
        highlight_index: Some(1),
        bar_color: None,
        positive_color: None,
        negative_color: None,
        highlight_color: None,
        bar_label: None,
        positive_label: Some("Gain".to_owned()),
        negative_label: Some("Loss".to_owned()),
        highlight_label: Some("Focus".to_owned()),
        axis_label: Some("Delta".to_owned()),
        value_fmt: None,
        x_lim: None,
        value_label_mode: crate::charts::ValueLabelMode::Outside,
        value_labels: None,
        legend_loc: None,
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::CartesianChrome::default(),
    };
    let out_hb = render_horizontal_bars(&hb, vp, &theme, &shaper).unwrap();
    let leaves_hb = audit_scene_tagging("horizontalBars", &out_hb.scene);
    let Some(ChartGeometryAnchor::BaselineX(hb_x0)) = out_hb.scene.zero_baseline else {
        panic!("horizontalBars must expose Some(BaselineX)");
    };
    for c in 0..3 {
        let tgt = ChartTarget::Bar { category_index: c };
        assert!(leaves_hb.iter().any(|(t, _)| {
            *t == &ChartTag::target(
                tgt.clone(),
                ChartPart::Shape,
                Some(ChartGeometryAnchor::BaselineX(hb_x0)),
            )
        }));
        assert!(has_target_part(&leaves_hb, &tgt, ChartPart::Label));
    }

    // 3. groupedBars
    let gb = GroupedBarsInput {
        categories: ["Q1", "Q2"].into_iter().map(str::to_owned).collect(),
        series: vec![
            BarSeriesInput {
                name: "S0".to_owned(),
                values: vec![30.0, 50.0],
                color: None,
                value_labels: None,
            },
            BarSeriesInput {
                name: "S1".to_owned(),
                values: vec![40.0, 60.0],
                color: None,
                value_labels: None,
            },
        ],
        axis_label: None,
        value_fmt: None,
        y_lim: None,
        value_label_mode: crate::charts::ValueLabelMode::Outside,
        category_tick_step: None,
        legend_loc: None,
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::CartesianChrome::default(),
    };
    let out_gb = render_grouped_bars(&gb, vp, &theme, &shaper).unwrap();
    let leaves_gb = audit_scene_tagging("groupedBars", &out_gb.scene);
    let Some(ChartGeometryAnchor::BaselineY(gb_y0)) = out_gb.scene.zero_baseline else {
        panic!("groupedBars must expose Some(BaselineY)");
    };
    for c in 0..2 {
        for s in 0..2 {
            let tgt = ChartTarget::GroupedBar {
                category_index: c,
                series_index: s,
            };
            assert!(leaves_gb.iter().any(|(t, _)| {
                *t == &ChartTag::target(
                    tgt.clone(),
                    ChartPart::Shape,
                    Some(ChartGeometryAnchor::BaselineY(gb_y0)),
                )
            }));
            assert!(has_target_part(&leaves_gb, &tgt, ChartPart::Label));
        }
    }

    // 4. groupedHorizontalBars
    let ghb = GroupedHorizontalBarsInput {
        categories: ["R1", "R2"].into_iter().map(str::to_owned).collect(),
        series: gb.series.clone(),
        axis_label: None,
        value_fmt: None,
        x_lim: None,
        value_label_mode: crate::charts::ValueLabelMode::Outside,
        legend_loc: None,
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::CartesianChrome::default(),
    };
    let out_ghb = render_grouped_horizontal_bars(&ghb, vp, &theme, &shaper).unwrap();
    let leaves_ghb = audit_scene_tagging("groupedHorizontalBars", &out_ghb.scene);
    let Some(ChartGeometryAnchor::BaselineX(ghb_x0)) = out_ghb.scene.zero_baseline else {
        panic!("groupedHorizontalBars must expose Some(BaselineX)");
    };
    for c in 0..2 {
        for s in 0..2 {
            let tgt = ChartTarget::GroupedBar {
                category_index: c,
                series_index: s,
            };
            assert!(leaves_ghb.iter().any(|(t, _)| {
                *t == &ChartTag::target(
                    tgt.clone(),
                    ChartPart::Shape,
                    Some(ChartGeometryAnchor::BaselineX(ghb_x0)),
                )
            }));
            assert!(has_target_part(&leaves_ghb, &tgt, ChartPart::Label));
        }
    }

    // 5. stackedTimelineBars (with separators + inside segment labels + totals)
    let stb = StackedTimelineBarsInput {
        end_labels: crate::spec::EndLabelMode::None,
        categories: ["FY23", "FY24"].into_iter().map(str::to_owned).collect(),
        series: vec![
            BarSeriesInput {
                name: "Core".to_owned(),
                values: vec![40.0, 50.0],
                color: None,
                value_labels: None,
            },
            BarSeriesInput {
                name: "Cloud".to_owned(),
                values: vec![30.0, 45.0],
                color: None,
                value_labels: None,
            },
        ],
        forecast_start: Some(1),
        axis_label: None,
        value_fmt: None,
        y_lim: None,
        show_totals: true,
        segment_labels: SegmentLabelMode::Fit,
        category_tick_step: None,
        legend_loc: None,
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::CartesianChrome::default(),
        total_labels: None,
    };
    let out_stb = render_stacked_timeline_bars(&stb, vp, &theme, &shaper).unwrap();
    let leaves_stb = audit_scene_tagging("stackedTimelineBars", &out_stb.scene);
    let Some(ChartGeometryAnchor::BaselineY(stb_y0)) = out_stb.scene.zero_baseline else {
        panic!("stackedTimelineBars must expose Some(BaselineY)");
    };
    for c in 0..2 {
        let cat_tgt = ChartTarget::StackCategory { category_index: c };
        assert!(leaves_stb.iter().any(|(t, _)| {
            *t == &ChartTag::target(
                cat_tgt.clone(),
                ChartPart::Stroke,
                Some(ChartGeometryAnchor::BaselineY(stb_y0)),
            )
        }));
        assert!(has_target_part(&leaves_stb, &cat_tgt, ChartPart::Label));
        for s in 0..2 {
            let seg_tgt = ChartTarget::StackedSegment {
                category_index: c,
                series_index: s,
            };
            assert!(leaves_stb.iter().any(|(t, _)| {
                *t == &ChartTag::target(
                    seg_tgt.clone(),
                    ChartPart::Shape,
                    Some(ChartGeometryAnchor::BaselineY(stb_y0)),
                )
            }));
            assert!(has_target_part(&leaves_stb, &seg_tgt, ChartPart::Label));
        }
    }

    // 6. stackedHorizontalBars
    let shb = StackedHorizontalBarsInput {
        categories: ["NA", "EMEA"].into_iter().map(str::to_owned).collect(),
        series: stb.series.clone(),
        axis_label: None,
        value_fmt: None,
        x_lim: None,
        show_totals: true,
        segment_labels: SegmentLabelMode::Fit,
        legend_loc: None,
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::CartesianChrome::default(),
        total_labels: None,
    };
    let out_shb = render_stacked_horizontal_bars(&shb, vp, &theme, &shaper).unwrap();
    let leaves_shb = audit_scene_tagging("stackedHorizontalBars", &out_shb.scene);
    let Some(ChartGeometryAnchor::BaselineX(shb_x0)) = out_shb.scene.zero_baseline else {
        panic!("stackedHorizontalBars must expose Some(BaselineX)");
    };
    for c in 0..2 {
        let cat_tgt = ChartTarget::StackCategory { category_index: c };
        assert!(leaves_shb.iter().any(|(t, _)| {
            *t == &ChartTag::target(
                cat_tgt.clone(),
                ChartPart::Stroke,
                Some(ChartGeometryAnchor::BaselineX(shb_x0)),
            )
        }));
        assert!(has_target_part(&leaves_shb, &cat_tgt, ChartPart::Label));
        for s in 0..2 {
            let seg_tgt = ChartTarget::StackedSegment {
                category_index: c,
                series_index: s,
            };
            assert!(leaves_shb.iter().any(|(t, _)| {
                *t == &ChartTag::target(
                    seg_tgt.clone(),
                    ChartPart::Shape,
                    Some(ChartGeometryAnchor::BaselineX(shb_x0)),
                )
            }));
            assert!(has_target_part(&leaves_shb, &seg_tgt, ChartPart::Label));
        }
    }

    // 7. varianceBridge (delta BaselineY(y_step_start) + connector i -> i+1 tagged BridgeStep(i+1))
    let vb = VarianceBridgeInput {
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
                label: "FX".to_owned(),
                kind: BridgeStepKind::Delta,
                value: -15.0,
                color: None,
                value_label: None,
            },
            VarianceBridgeStepInput {
                label: "FY25".to_owned(),
                kind: BridgeStepKind::Total,
                value: 120.0,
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
        value_label_mode: crate::charts::ValueLabelMode::Outside,
        category_tick_step: None,
        legend_loc: None,
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::CartesianChrome::default(),
    };
    let out_vb = render_variance_bridge(&vb, vp, &theme, &shaper).unwrap();
    let leaves_vb = audit_scene_tagging("varianceBridge", &out_vb.scene);
    let Some(ChartGeometryAnchor::BaselineY(vb_y0)) = out_vb.scene.zero_baseline else {
        panic!("varianceBridge must expose Some(BaselineY)");
    };
    // Step 0 (Total) anchors at y_zero; Step 1 (Delta starting at 100) anchors strictly above y_zero.
    let step1_anchor = leaves_vb.iter().find_map(|(t, _)| match t {
        ChartTag::Target {
            target: ChartTarget::BridgeStep { step_index: 1 },
            part: ChartPart::Shape,
            anchor: Some(ChartGeometryAnchor::BaselineY(y)),
        } => Some(*y),
        _ => None,
    });
    assert!(
        step1_anchor.is_some_and(|y| y < vb_y0),
        "varianceBridge delta step 1 must anchor at y_step_start < y_zero"
    );
    // Connectors 0->1, 1->2, 2->3 tag BridgeStep(1), BridgeStep(2), BridgeStep(3) as Connector.
    assert!(!has_target_part(
        &leaves_vb,
        &ChartTarget::BridgeStep { step_index: 0 },
        ChartPart::Connector
    ));
    for step_index in 1..4 {
        assert!(has_target_part(
            &leaves_vb,
            &ChartTarget::BridgeStep { step_index },
            ChartPart::Connector
        ));
    }

    // 8. multiScenarioLines (both 0-in-domain and 0-outside-domain; PAV leaders + early-ending backdrop)
    let msl_with_zero = MultiScenarioLinesInput {
        interpolation: crate::spec::LineInterpolation::Linear,
        categories: ["Q1", "Q2", "Q3"].into_iter().map(str::to_owned).collect(),
        series: vec![
            LineSeriesInput {
                name: "Early".to_owned(),
                values: vec![Some(50.0), Some(50.0), None],
                color: Some(rgb(30, 58, 138)),
                line_style: None,
                marker: SeriesMarker::Circle,
                emphasis: crate::spec::SeriesEmphasis::Secondary,
                marker_placement: None,
            },
            LineSeriesInput {
                name: "CrossA".to_owned(),
                values: vec![Some(-10.0), Some(50.0), Some(50.0)],
                color: None,
                line_style: None,
                marker: SeriesMarker::Auto,
                emphasis: crate::spec::SeriesEmphasis::Secondary,
                marker_placement: None,
            },
            LineSeriesInput {
                name: "CrossB".to_owned(),
                values: vec![Some(53.0), Some(53.0), Some(50.5)],
                color: None,
                line_style: None,
                marker: SeriesMarker::Auto,
                emphasis: crate::spec::SeriesEmphasis::Secondary,
                marker_placement: None,
            },
            LineSeriesInput {
                name: "CrossC".to_owned(),
                values: vec![Some(47.0), Some(47.0), Some(49.5)],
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
        y_lim: Some((-20.0, 100.0)),
        domain_mode: None,
        gap_mode: LineGapMode::Break,
        end_labels: EndLabelMode::Name,
        category_tick_step: None,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::CartesianChrome::default(),
    };
    let out_msl_zero = render_multi_scenario_lines(&msl_with_zero, vp, &theme, &shaper).unwrap();
    let leaves_msl_zero = audit_scene_tagging("multiScenarioLines(zero)", &out_msl_zero.scene);
    assert!(matches!(
        out_msl_zero.scene.zero_baseline,
        Some(ChartGeometryAnchor::BaselineY(_))
    ));
    assert!(has_target_part(
        &leaves_msl_zero,
        &ChartTarget::Series { series_index: 0 },
        ChartPart::Stroke
    ));
    assert!(has_target_part(
        &leaves_msl_zero,
        &ChartTarget::Series { series_index: 0 },
        ChartPart::Marker
    ));
    assert!(has_target_part(
        &leaves_msl_zero,
        &ChartTarget::Series { series_index: 0 },
        ChartPart::Backdrop
    ));
    assert!(leaves_msl_zero.iter().any(|(t, _)| {
        matches!(
            t,
            ChartTag::Target {
                target: ChartTarget::Series { .. },
                part: ChartPart::Leader,
                anchor: None
            }
        )
    }));

    let mut msl_no_zero = msl_with_zero;
    msl_no_zero.y_lim = Some((20.0, 80.0));
    let out_msl_no_zero = render_multi_scenario_lines(&msl_no_zero, vp, &theme, &shaper).unwrap();
    audit_scene_tagging("multiScenarioLines(no_zero)", &out_msl_no_zero.scene);
    assert_eq!(out_msl_no_zero.scene.zero_baseline, None);

    // 9. stackedArea (bands + top strokes + PAV leaders + end labels)
    let sa = StackedAreaInput {
        categories: ["Q1", "Q2", "Q3"].into_iter().map(str::to_owned).collect(),
        series: vec![
            AreaSeriesInput {
                name: "Base".to_owned(),
                values: vec![60.0, 70.0, 80.0],
                color: None,
            },
            AreaSeriesInput {
                name: "Mid".to_owned(),
                values: vec![10.0, 5.0, 0.0],
                color: None,
            },
            AreaSeriesInput {
                name: "Top".to_owned(),
                values: vec![5.0, 2.0, 0.0],
                color: None,
            },
        ],
        forecast_start: None,
        axis_label: None,
        value_fmt: None,
        y_lim: None,
        fill_opacity: None,
        stack_mode: StackMode::Absolute,
        end_labels: EndLabelMode::NameAndValue,
        category_tick_step: None,
        legend_loc: None,
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::CartesianChrome::default(),
    };
    let out_sa = render_stacked_area(&sa, vp, &theme, &shaper).unwrap();
    let leaves_sa = audit_scene_tagging("stackedArea", &out_sa.scene);
    let Some(ChartGeometryAnchor::BaselineY(sa_y0)) = out_sa.scene.zero_baseline else {
        panic!("stackedArea must expose Some(BaselineY)");
    };
    assert!(leaves_sa.iter().any(|(t, _)| {
        *t == &ChartTag::target(
            ChartTarget::Series { series_index: 0 },
            ChartPart::Shape,
            Some(ChartGeometryAnchor::BaselineY(sa_y0)),
        )
    }));
    let sa_strokes: Vec<Option<ChartGeometryAnchor>> = leaves_sa
        .iter()
        .filter_map(|(t, _)| match t {
            ChartTag::Target {
                target: ChartTarget::Series { .. },
                part: ChartPart::Stroke,
                anchor,
            } => Some(*anchor),
            _ => None,
        })
        .collect();
    assert!(!sa_strokes.is_empty());
    for stroke_anchor in &sa_strokes {
        assert_eq!(
            *stroke_anchor,
            Some(ChartGeometryAnchor::BaselineY(sa_y0)),
            "stackedArea ChartPart::Stroke must carry BaselineY(y_zero) matching Shape"
        );
    }
    assert!(leaves_sa.iter().any(|(t, _)| {
        *t == &ChartTag::target(
            ChartTarget::Series { series_index: 0 },
            ChartPart::Stroke,
            Some(ChartGeometryAnchor::BaselineY(sa_y0)),
        )
    }));

    let mut sa_clamped = sa;
    sa_clamped.y_lim = Some((20.0, 100.0));
    let out_sa_clamped = render_stacked_area(&sa_clamped, vp, &theme, &shaper).unwrap();
    let leaves_sa_clamped = audit_scene_tagging("stackedArea(clamped)", &out_sa_clamped.scene);
    let shape_anchor_clamped = leaves_sa_clamped
        .iter()
        .find_map(|(t, _)| match t {
            ChartTag::Target {
                target: ChartTarget::Series { series_index: 0 },
                part: ChartPart::Shape,
                anchor,
            } => *anchor,
            _ => None,
        })
        .expect("clamped stackedArea Shape must carry BaselineY anchor");
    let stroke_anchor_clamped = leaves_sa_clamped.iter().find_map(|(t, _)| match t {
        ChartTag::Target {
            target: ChartTarget::Series { series_index: 0 },
            part: ChartPart::Stroke,
            anchor,
        } => *anchor,
        _ => None,
    });
    assert_eq!(stroke_anchor_clamped, Some(shape_anchor_clamped));
    assert!(leaves_sa.iter().any(|(t, _)| {
        matches!(
            t,
            ChartTag::Target {
                target: ChartTarget::Series { .. },
                part: ChartPart::Leader,
                anchor: None
            }
        )
    }));

    // 10. footballField (normal bar + midpoint diamond + degenerate low==high tick; both 0 outside & inside domain)
    let ff_no_zero = FootballFieldInput {
        style: crate::spec::FootballFieldStyle::Bar,
        mode: FootballFieldMode::Uniform {
            ranges: vec![
                FootballFieldRangeInput {
                    label: "DCF".to_owned(),
                    low: 80.0,
                    high: 140.0,
                    midpoint: Some(110.0),
                    color: None,
                },
                FootballFieldRangeInput {
                    label: "Spot".to_owned(),
                    low: 105.0,
                    high: 105.0,
                    midpoint: None,
                    color: None,
                },
            ],
            bar_color: None,
            range_label: Some("Range".to_owned()),
        },
        midpoint_color: None,
        midpoint_label: Some("Mid".to_owned()),
        axis_label: None,
        value_fmt: None,
        x_lim: Some((60.0, 160.0)),
        domain_mode: None,
        show_values: true,
        legend_loc: None,
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::CartesianChrome::default(),
    };
    let out_ff_no_zero = render_football_field(&ff_no_zero, vp, &theme, &shaper).unwrap();
    let leaves_ff = audit_scene_tagging("footballField(no_zero)", &out_ff_no_zero.scene);
    assert_eq!(out_ff_no_zero.scene.zero_baseline, None);
    // Normal range 0: Shape+Center, Marker+Center, Label
    assert!(leaves_ff.iter().any(|(t, _)| {
        matches!(
            t,
            ChartTag::Target {
                target: ChartTarget::Range { range_index: 0 },
                part: ChartPart::Shape,
                anchor: Some(ChartGeometryAnchor::Center(_)),
            }
        )
    }));
    assert!(leaves_ff.iter().any(|(t, _)| {
        matches!(
            t,
            ChartTag::Target {
                target: ChartTarget::Range { range_index: 0 },
                part: ChartPart::Marker,
                anchor: Some(ChartGeometryAnchor::Center(_)),
            }
        )
    }));
    // Degenerate point-tick range 1: Line tagged Shape+Center
    assert!(leaves_ff.iter().any(|(t, p)| {
        matches!(p, ChartPrimitive::Line { .. })
            && matches!(
                t,
                ChartTag::Target {
                    target: ChartTarget::Range { range_index: 1 },
                    part: ChartPart::Shape,
                    anchor: Some(ChartGeometryAnchor::Center(_)),
                }
            )
    }));

    let mut ff_with_zero = ff_no_zero;
    ff_with_zero.x_lim = Some((-20.0, 160.0));
    let out_ff_zero = render_football_field(&ff_with_zero, vp, &theme, &shaper).unwrap();
    audit_scene_tagging("footballField(zero)", &out_ff_zero.scene);
    assert!(matches!(
        out_ff_zero.scene.zero_baseline,
        Some(ChartGeometryAnchor::BaselineX(_))
    ));

    // 10b. footballField diverging mode: single Tagged Shape wrapper with BaselineX(x_mid)
    //      holding 2 contiguous rects for two-sided, 1 rect for one-sided, and 0 wrappers when clipped out.
    let ff_div = FootballFieldInput {
        style: crate::spec::FootballFieldStyle::Bar,
        mode: FootballFieldMode::Diverging {
            ranges: vec![
                DivergingFootballFieldRangeInput {
                    label: "TwoSided".to_owned(),
                    low: 70.0,
                    high: 150.0,
                    midpoint: 100.0,
                    low_color: None,
                    high_color: None,
                },
                DivergingFootballFieldRangeInput {
                    label: "OneSided".to_owned(),
                    low: 100.0,
                    high: 135.0,
                    midpoint: 100.0,
                    low_color: None,
                    high_color: None,
                },
                DivergingFootballFieldRangeInput {
                    label: "ClippedOut".to_owned(),
                    low: 10.0,
                    high: 40.0,
                    midpoint: 25.0,
                    low_color: None,
                    high_color: None,
                },
            ],
            low_color: None,
            high_color: None,
            low_label: Some("Downside".to_owned()),
            high_label: Some("Upside".to_owned()),
        },
        midpoint_color: None,
        midpoint_label: Some("Base".to_owned()),
        axis_label: None,
        value_fmt: None,
        x_lim: Some((60.0, 160.0)),
        domain_mode: None,
        show_values: true,
        legend_loc: None,
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::CartesianChrome::default(),
    };
    let out_ff_div = render_football_field(&ff_div, vp, &theme, &shaper).unwrap();
    let leaves_ff_div = audit_scene_tagging("footballField(diverging)", &out_ff_div.scene);
    let marker0_x = leaves_ff_div
        .iter()
        .find_map(|(t, _)| match t {
            ChartTag::Target {
                target: ChartTarget::Range { range_index: 0 },
                part: ChartPart::Marker,
                anchor: Some(ChartGeometryAnchor::Center(pt)),
            } => Some(pt.x),
            _ => None,
        })
        .expect("expected midpoint diamond marker on diverging row 0");

    fn collect_range_shape_groups<'a>(
        prims: &'a [ChartPrimitive],
        idx: usize,
        out: &mut Vec<(Option<ChartGeometryAnchor>, &'a [ChartPrimitive])>,
    ) {
        for p in prims {
            match p {
                ChartPrimitive::ClipRect { children, .. } => {
                    collect_range_shape_groups(children, idx, out);
                }
                ChartPrimitive::Tagged { tag, children } => {
                    if let ChartTag::Target {
                        target: ChartTarget::Range { range_index },
                        part: ChartPart::Shape,
                        anchor,
                    } = tag
                        && *range_index == idx
                    {
                        out.push((*anchor, children.as_slice()));
                    }
                }
                ChartPrimitive::Rect { .. }
                | ChartPrimitive::Line { .. }
                | ChartPrimitive::Path { .. }
                | ChartPrimitive::Polygon { .. }
                | ChartPrimitive::Circle { .. }
                | ChartPrimitive::Text(_) => {}
            }
        }
    }

    let mut r0_groups = Vec::new();
    collect_range_shape_groups(&out_ff_div.scene.primitives, 0, &mut r0_groups);
    assert_eq!(
        r0_groups.len(),
        1,
        "diverging two-sided row must emit strictly one Tagged Shape group"
    );
    assert_eq!(
        r0_groups[0].0,
        Some(ChartGeometryAnchor::BaselineX(marker0_x))
    );
    let [
        ChartPrimitive::Rect { rect: rl, .. },
        ChartPrimitive::Rect { rect: rh, .. },
    ] = r0_groups[0].1
    else {
        panic!("expected 2 half Rects inside single Tagged Shape group");
    };
    assert_eq!(rl.right(), Some(rh.x()));

    let mut r1_groups = Vec::new();
    collect_range_shape_groups(&out_ff_div.scene.primitives, 1, &mut r1_groups);
    assert_eq!(r1_groups.len(), 1);
    assert_eq!(r1_groups[0].1.len(), 1);
    assert_eq!(
        r1_groups[0].0,
        Some(ChartGeometryAnchor::BaselineX(marker0_x))
    );

    let mut r2_groups = Vec::new();
    collect_range_shape_groups(&out_ff_div.scene.primitives, 2, &mut r2_groups);
    assert!(
        r2_groups.is_empty(),
        "clipped-out diverging row must emit zero Tagged Shape wrappers"
    );

    // 11. scatter (with crowded points forcing pre-emitted label backdrop)
    let mut crowded_pts = vec![ScatterPointInput {
        x: 50.0,
        y: 50.0,
        label: Some("Crowded".to_owned()),
    }];
    for dx in -6..=6 {
        for dy in -6..=6 {
            if dx == 0 && dy == 0 {
                continue;
            }
            crowded_pts.push(ScatterPointInput {
                x: 50.0 + f64::from(dx) * 2.5,
                y: 50.0 + f64::from(dy) * 3.0,
                label: None,
            });
        }
    }
    let sc = ScatterInput {
        series: vec![ScatterSeriesInput {
            name: "Cohort".to_owned(),
            points: crowded_pts,
            color: None,
            shape: None,
        }],
        x_axis_label: Some("X".to_owned()),
        y_axis_label: Some("Y".to_owned()),
        x_value_fmt: None,
        y_value_fmt: None,
        x_lim: Some((0.0, 100.0)),
        y_lim: Some((0.0, 100.0)),
        x_domain_mode: None,
        y_domain_mode: None,
        x_scale: crate::spec::NumericScaleKind::Linear,
        y_scale: crate::spec::NumericScaleKind::Linear,
        legend_loc: None,
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::XyChrome::default(),
    };
    let out_sc = render_scatter(&sc, vp, &theme, &shaper).unwrap();
    let leaves_sc = audit_scene_tagging("scatter", &out_sc.scene);
    assert_eq!(out_sc.scene.zero_baseline, None);
    let sc_pt0 = ChartTarget::XyPoint {
        series_index: 0,
        point_index: 0,
    };
    assert!(leaves_sc.iter().any(|(t, _)| {
        matches!(
            t,
            ChartTag::Target {
                target,
                part: ChartPart::Marker,
                anchor: Some(ChartGeometryAnchor::Center(_)),
            } if target == &sc_pt0
        )
    }));
    assert!(has_target_part(&leaves_sc, &sc_pt0, ChartPart::Backdrop));
    assert!(has_target_part(&leaves_sc, &sc_pt0, ChartPart::Label));

    // 12. bubble (with size legend + inside & perimeter labels)
    let bub = BubbleInput {
        size_legend_style: None,
        series: vec![BubbleSeriesInput {
            name: "EMEA".to_owned(),
            points: vec![
                BubblePointInput {
                    x: 30.0,
                    y: 40.0,
                    size: 100.0,
                    label: Some("DE".to_owned()),
                },
                BubblePointInput {
                    x: 70.0,
                    y: 60.0,
                    size: 10.0,
                    label: Some("Nordics".to_owned()),
                },
            ],
            color: None,
        }],
        x_axis_label: Some("Growth".to_owned()),
        y_axis_label: Some("Margin".to_owned()),
        x_value_fmt: None,
        y_value_fmt: None,
        x_lim: Some((0.0, 100.0)),
        y_lim: Some((0.0, 100.0)),
        x_domain_mode: None,
        y_domain_mode: None,
        x_scale: crate::spec::NumericScaleKind::Linear,
        y_scale: crate::spec::NumericScaleKind::Linear,
        size_label: Some("Revenue".to_owned()),
        size_fmt: None,
        size_max: None,
        size_legend_loc: Some(BubbleSizeLegendLoc::Bottom),
        fill_opacity: None,
        legend_loc: Some(ChartLegendLoc::Top),
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::XyChrome::default(),
    };
    let out_bub = render_bubble(&bub, vp, &theme, &shaper).unwrap();
    let leaves_bub = audit_scene_tagging("bubble", &out_bub.scene);
    assert_eq!(out_bub.scene.zero_baseline, None);
    assert!(has_chrome(&leaves_bub, ChartChromeKind::Legend));
    for p_idx in 0..2 {
        let tgt = ChartTarget::XyPoint {
            series_index: 0,
            point_index: p_idx,
        };
        assert!(leaves_bub.iter().any(|(t, _)| {
            matches!(
                t,
                ChartTag::Target {
                    target,
                    part: ChartPart::Shape,
                    anchor: Some(ChartGeometryAnchor::Center(_)),
                } if target == &tgt
            )
        }));
        assert!(has_target_part(&leaves_bub, &tgt, ChartPart::Label));
    }

    // 13. pie (with tiny slice triggering outside leader)
    let pie = PieInput {
        slices: vec![
            PieSliceInput {
                label: "Major".to_owned(),
                value: 80.0,
                color: None,
            },
            PieSliceInput {
                label: "Mid".to_owned(),
                value: 16.0,
                color: None,
            },
            PieSliceInput {
                label: "Tiny".to_owned(),
                value: 4.0,
                color: None,
            },
        ],
        value_fmt: None,
        percent_fmt: None,
        slice_labels: SliceLabelMode::NameAndPercent,
        label_placement: SliceLabelPlacement::Auto,
        legend_loc: Some(PieLegendLoc::Right),
        legend_ncol: None,
    };
    let out_pie = render_pie(&pie, vp, &theme, &shaper).unwrap();
    let leaves_pie = audit_scene_tagging("pie", &out_pie.scene);
    assert_eq!(out_pie.scene.zero_baseline, None);
    assert!(has_chrome(&leaves_pie, ChartChromeKind::Legend));
    assert!(leaves_pie.iter().any(|(t, _)| {
        matches!(
            t,
            ChartTag::Target {
                target: ChartTarget::Slice { slice_index: 2 },
                part: ChartPart::Leader,
                anchor: None,
            }
        )
    }));

    // 14. donut (with center value & label)
    let donut = DonutInput {
        slices: pie.slices,
        value_fmt: None,
        percent_fmt: None,
        slice_labels: SliceLabelMode::Percent,
        label_placement: SliceLabelPlacement::Auto,
        legend_loc: Some(PieLegendLoc::Bottom),
        legend_ncol: None,
        inner_radius_ratio: Some(0.62),
        center_value: Some("$100M".to_owned()),
        center_label: Some("Total".to_owned()),
    };
    let out_donut = render_donut(&donut, vp, &theme, &shaper).unwrap();
    let leaves_donut = audit_scene_tagging("donut", &out_donut.scene);
    assert_eq!(out_donut.scene.zero_baseline, None);
    assert!(leaves_donut.iter().any(|(t, _)| {
        matches!(
            t,
            ChartTag::Target {
                target: ChartTarget::DonutCenter {},
                part: ChartPart::Label,
                anchor: Some(ChartGeometryAnchor::Center(_)),
            }
        )
    }));

    // 15. treemap
    let tm = TreemapInput {
        items: vec![
            TreemapItemInput {
                label: "Alpha".to_owned(),
                value: 50.0,
                color: None,
            },
            TreemapItemInput {
                label: "Beta".to_owned(),
                value: 30.0,
                color: None,
            },
            TreemapItemInput {
                label: "Gamma".to_owned(),
                value: 20.0,
                color: None,
            },
        ],
        value_fmt: None,
        percent_fmt: None,
        tile_labels: TreemapLabelMode::NameAndPercent,
        sort: TreemapSort::Descending,
        legend_loc: Some(TreemapLegendLoc::Bottom),
        legend_ncol: None,
    };
    let out_tm = render_treemap(&tm, vp, &theme, &shaper).unwrap();
    let leaves_tm = audit_scene_tagging("treemap", &out_tm.scene);
    assert_eq!(out_tm.scene.zero_baseline, None);
    assert!(has_chrome(&leaves_tm, ChartChromeKind::Legend));
    for i in 0..3 {
        let tgt = ChartTarget::Tile {
            group_index: None,
            item_index: i,
        };
        assert!(leaves_tm.iter().any(|(t, _)| {
            matches!(
                t,
                ChartTag::Target {
                    target,
                    part: ChartPart::Shape,
                    anchor: Some(ChartGeometryAnchor::Center(_)),
                } if target == &tgt
            )
        }));
    }

    // 16. groupedTreemap
    let gtm = GroupedTreemapInput {
        tiling: crate::spec::TreemapTiling::Squarified,
        tile_percent_base: crate::spec::TreemapPercentBase::Total,
        show_group_totals: false,
        groups: vec![
            TreemapGroupInput {
                label: "Tech".to_owned(),
                color: None,
                items: vec![
                    TreemapItemInput {
                        label: "Cloud".to_owned(),
                        value: 60.0,
                        color: None,
                    },
                    TreemapItemInput {
                        label: "AI".to_owned(),
                        value: 40.0,
                        color: None,
                    },
                ],
            },
            TreemapGroupInput {
                label: "Ops".to_owned(),
                color: None,
                items: vec![TreemapItemInput {
                    label: "Support".to_owned(),
                    value: 50.0,
                    color: None,
                }],
            },
        ],
        value_fmt: None,
        percent_fmt: None,
        tile_labels: TreemapLabelMode::NameAndPercent,
        group_labels: TreemapLabelMode::NameAndPercent,
        sort: TreemapSort::Descending,
        legend_loc: Some(TreemapLegendLoc::Top),
        legend_ncol: None,
    };
    let out_gtm = render_grouped_treemap(&gtm, vp, &theme, &shaper).unwrap();
    let leaves_gtm = audit_scene_tagging("groupedTreemap", &out_gtm.scene);
    assert_eq!(out_gtm.scene.zero_baseline, None);
    assert!(leaves_gtm.iter().any(|(t, _)| {
        matches!(
            t,
            ChartTag::Target {
                target: ChartTarget::TreemapGroup { group_index: 0 },
                part: ChartPart::Shape,
                anchor: Some(ChartGeometryAnchor::Center(_)),
            }
        )
    }));
    assert!(has_target_part(
        &leaves_gtm,
        &ChartTarget::TreemapGroup { group_index: 0 },
        ChartPart::Label
    ));

    // 17. sankey (with stage headers, interior backdrop pills, and thin-node displaced leaders)
    let sk = SankeyInput {
        stages: vec![
            SankeyStageInput {
                label: Some("Source".to_owned()),
                nodes: vec![SankeyNodeInput {
                    id: "rev".to_owned(),
                    label: "Revenue".to_owned(),
                    value: None,
                    color: None,
                }],
            },
            SankeyStageInput {
                label: Some("Split".to_owned()),
                nodes: vec![
                    SankeyNodeInput {
                        id: "main".to_owned(),
                        label: "Main".to_owned(),
                        value: None,
                        color: None,
                    },
                    SankeyNodeInput {
                        id: "tiny_a".to_owned(),
                        label: "Tiny A".to_owned(),
                        value: None,
                        color: None,
                    },
                    SankeyNodeInput {
                        id: "tiny_b".to_owned(),
                        label: "Tiny B".to_owned(),
                        value: None,
                        color: None,
                    },
                ],
            },
            SankeyStageInput {
                label: Some("End".to_owned()),
                nodes: vec![SankeyNodeInput {
                    id: "net".to_owned(),
                    label: "Net".to_owned(),
                    value: None,
                    color: None,
                }],
            },
        ],
        links: vec![
            SankeyLinkInput {
                source: "rev".to_owned(),
                target: "main".to_owned(),
                value: 96.0,
                color: None,
            },
            SankeyLinkInput {
                source: "rev".to_owned(),
                target: "tiny_a".to_owned(),
                value: 2.0,
                color: None,
            },
            SankeyLinkInput {
                source: "rev".to_owned(),
                target: "tiny_b".to_owned(),
                value: 2.0,
                color: None,
            },
            SankeyLinkInput {
                source: "main".to_owned(),
                target: "net".to_owned(),
                value: 96.0,
                color: None,
            },
            SankeyLinkInput {
                source: "tiny_a".to_owned(),
                target: "net".to_owned(),
                value: 2.0,
                color: None,
            },
            SankeyLinkInput {
                source: "tiny_b".to_owned(),
                target: "net".to_owned(),
                value: 2.0,
                color: None,
            },
        ],
        value_fmt: None,
        percent_fmt: None,
        node_labels: SankeyNodeLabelMode::NameAndValue,
        link_color_mode: crate::charts::SankeyLinkColorMode::Source,
        fill_opacity: None,
    };
    let out_sk = render_sankey(&sk, vp, &theme, &shaper).unwrap();
    let leaves_sk = audit_scene_tagging("sankey", &out_sk.scene);
    assert_eq!(out_sk.scene.zero_baseline, None);
    assert!(has_chrome(&leaves_sk, ChartChromeKind::StageHeader));
    assert!(has_target_part(
        &leaves_sk,
        &ChartTarget::SankeyLink {
            source_id: "rev".to_owned(),
            target_id: "main".to_owned(),
        },
        ChartPart::Shape
    ));
    assert!(has_target_part(
        &leaves_sk,
        &ChartTarget::SankeyNode {
            node_id: "main".to_owned(),
        },
        ChartPart::Backdrop
    ));
    assert!(leaves_sk.iter().any(|(t, _)| {
        matches!(
            t,
            ChartTag::Target {
                target: ChartTarget::SankeyNode { .. },
                part: ChartPart::Leader,
                anchor: None,
            }
        )
    }));

    // 18. Too-small error-recovered scene has zero_baseline == None and empty primitives.
    let tiny_vp = ChartViewport::new(pt(40.0), pt(30.0)).unwrap();
    let out_small = render_timeline_bars(&tb, tiny_vp, &theme, &shaper).unwrap();
    assert_eq!(out_small.scene.zero_baseline, None);
    assert!(out_small.scene.primitives.is_empty());
}

#[test]
fn scenario_4_all_11_marks_tagging_empty_segment_guards_and_backdrops() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(520.0), pt(300.0)).unwrap();

    // All 7 Cartesian marks on timelineBars:
    // 0: Band (fill + edges + occluded inline label backdrop)
    // 1: CategoryLine (stroke + occluded inline label backdrop)
    // 2: ReferenceLine (stroke + occluded inline label backdrop)
    // 3: PointMarker (marker + occluded inline label backdrop)
    // 4: GrowthArrow (arm strokes + arrowhead + pill backdrop + text)
    // 5: Callout (leader + anchor dot + card backdrop + text)
    // 6: LineOverlay (primary polyline crossing primary bar label -> deferred PrimaryLabelTable backdrop + relocation)
    // 7: LineOverlay (secondary Y-axis with showValues: true)
    let tb_marks = TimelineBarsInput {
        style: crate::spec::BarStyle::Bar,
        categories: ["Q1", "Q2", "Q3", "Q4"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        values: vec![92.0, 50.0, 92.0, 92.0],
        forecast_start: None,
        actual_color: None,
        forecast_color: None,
        actual_label: None,
        forecast_label: None,
        axis_label: Some("Revenue".to_owned()),
        value_fmt: Some(ValueFormatSpec::parse("{:.0f}").unwrap()),
        y_lim: Some((0.0, 120.0)),
        value_label_mode: crate::charts::ValueLabelMode::Outside,
        value_labels: None,
        category_tick_step: None,
        legend_loc: Some(ChartLegendLoc::Top),
        legend_ncol: None,
        marks: vec![
            ChartMark::Band(BandMark {
                span: BandSpan::Value {
                    start: 15.0,
                    end: 45.0,
                },
                label: Some("Target Band Across Bars".to_owned()),
                label_placement: Some(MarkLabelPlacement::Inline),
                color: Some(rgb(37, 99, 235)),
                opacity: Some(0.15),
                edge_style: Some(StrokeStyle::Dashed),
            }),
            ChartMark::CategoryLine(CategoryLineMark {
                category_index: 2,
                position: CategoryLinePosition::Center,
                label: Some("Launch".to_owned()),
                label_placement: Some(MarkLabelPlacement::Inline),
                color: Some(rgb(180, 83, 9)),
                line_style: Some(StrokeStyle::Dashed),
            }),
            ChartMark::ReferenceLine(ReferenceLineMark {
                value: 70.0,
                label: Some("Benchmark Target Line".to_owned()),
                label_placement: Some(MarkLabelPlacement::Inline),
                color: Some(rgb(100, 116, 139)),
                line_style: Some(StrokeStyle::Dashed),
            }),
            ChartMark::PointMarker(PointMarkerMark {
                category_index: 0,
                value: 30.0,
                shape: Some(ChartMarkerShape::Diamond),
                label: Some("Checkpoint Wide Label".to_owned()),
                label_placement: Some(MarkLabelPlacement::Inline),
                color: Some(rgb(220, 38, 38)),
            }),
            ChartMark::GrowthArrow(GrowthArrowMark {
                start_index: 0,
                end_index: 3,
                start_series_index: None,
                end_series_index: None,
                start_value: 92.0,
                end_value: 92.0,
                label: "Flat".to_owned(),
                color: None,
                style: crate::spec::GrowthArrowStyle::Pill,
            }),
            ChartMark::Callout(CalloutMark {
                category_index: 1,
                value: 50.0,
                text: "Trough".to_owned(),
                color: Some(rgb(15, 23, 42)),
                style: crate::spec::CalloutStyle::Card,
                leader_style: crate::spec::CalloutLeaderStyle::Straight,
                pointer: crate::spec::CalloutPointer::None,
            }),
            ChartMark::LineOverlay(LineOverlayMark {
                interpolation: crate::spec::LineInterpolation::Linear,
                values: vec![Some(53.0), Some(53.0), Some(53.0), Some(53.0)],
                axis: LineOverlayAxis::Primary,
                label: Some("Avg".to_owned()),
                color: Some(rgb(16, 185, 129)),
                line_style: Some(StrokeStyle::Solid),
                marker: SeriesMarker::Circle,
                show_values: false,
                emphasis: crate::spec::SeriesEmphasis::Secondary,
                marker_placement: None,
            }),
            ChartMark::LineOverlay(LineOverlayMark {
                interpolation: crate::spec::LineInterpolation::Linear,
                values: vec![Some(0.2), Some(0.3), Some(0.25), Some(0.4)],
                axis: LineOverlayAxis::Secondary {
                    axis_label: Some("Margin".to_owned()),
                    value_fmt: Some(ValueFormatSpec::parse("{:.0%}").unwrap()),
                    y_lim: Some((0.0, 0.5)),
                    domain_mode: None,
                },
                label: Some("Margin".to_owned()),
                color: Some(rgb(124, 58, 237)),
                line_style: Some(StrokeStyle::Dashed),
                marker: SeriesMarker::Square,
                show_values: true,
                emphasis: crate::spec::SeriesEmphasis::Secondary,
                marker_placement: None,
            }),
        ],
        chrome: crate::charts::CartesianChrome::default(),
        highlights: Vec::new(),
    };
    let out_m = render_timeline_bars(&tb_marks, vp, &theme, &shaper).unwrap();
    let leaves_m = audit_scene_tagging("timelineBars+all_7_marks", &out_m.scene);

    // Mark 0: Band
    assert!(has_target_part(
        &leaves_m,
        &ChartTarget::Mark { mark_index: 0 },
        ChartPart::Shape
    ));
    assert!(has_target_part(
        &leaves_m,
        &ChartTarget::Mark { mark_index: 0 },
        ChartPart::Stroke
    ));
    assert!(has_target_part(
        &leaves_m,
        &ChartTarget::Mark { mark_index: 0 },
        ChartPart::Backdrop
    ));
    assert!(has_target_part(
        &leaves_m,
        &ChartTarget::Mark { mark_index: 0 },
        ChartPart::Label
    ));
    // Mark 1: CategoryLine
    assert!(has_target_part(
        &leaves_m,
        &ChartTarget::Mark { mark_index: 1 },
        ChartPart::Stroke
    ));
    assert!(has_target_part(
        &leaves_m,
        &ChartTarget::Mark { mark_index: 1 },
        ChartPart::Label
    ));
    // Mark 2: ReferenceLine
    assert!(has_target_part(
        &leaves_m,
        &ChartTarget::Mark { mark_index: 2 },
        ChartPart::Stroke
    ));
    assert!(has_target_part(
        &leaves_m,
        &ChartTarget::Mark { mark_index: 2 },
        ChartPart::Backdrop
    ));
    assert!(has_target_part(
        &leaves_m,
        &ChartTarget::Mark { mark_index: 2 },
        ChartPart::Label
    ));
    // Mark 3: PointMarker
    assert!(leaves_m.iter().any(|(t, _)| {
        matches!(
            t,
            ChartTag::Target {
                target: ChartTarget::Mark { mark_index: 3 },
                part: ChartPart::Marker,
                anchor: Some(ChartGeometryAnchor::Center(_)),
            }
        )
    }));
    assert!(has_target_part(
        &leaves_m,
        &ChartTarget::Mark { mark_index: 3 },
        ChartPart::Label
    ));
    // Mark 4: GrowthArrow
    assert!(has_target_part(
        &leaves_m,
        &ChartTarget::Mark { mark_index: 4 },
        ChartPart::Stroke
    ));
    assert!(has_target_part(
        &leaves_m,
        &ChartTarget::Mark { mark_index: 4 },
        ChartPart::Arrowhead
    ));
    assert!(has_target_part(
        &leaves_m,
        &ChartTarget::Mark { mark_index: 4 },
        ChartPart::Backdrop
    ));
    assert!(has_target_part(
        &leaves_m,
        &ChartTarget::Mark { mark_index: 4 },
        ChartPart::Label
    ));
    // Mark 5: Callout
    assert!(has_target_part(
        &leaves_m,
        &ChartTarget::Mark { mark_index: 5 },
        ChartPart::Leader
    ));
    assert!(has_target_part(
        &leaves_m,
        &ChartTarget::Mark { mark_index: 5 },
        ChartPart::Backdrop
    ));
    assert!(has_target_part(
        &leaves_m,
        &ChartTarget::Mark { mark_index: 5 },
        ChartPart::Label
    ));
    // Mark 6 & 7: LineOverlay
    assert!(has_target_part(
        &leaves_m,
        &ChartTarget::Mark { mark_index: 6 },
        ChartPart::Stroke
    ));
    assert!(has_target_part(
        &leaves_m,
        &ChartTarget::Mark { mark_index: 6 },
        ChartPart::Marker
    ));
    assert!(has_target_part(
        &leaves_m,
        &ChartTarget::Mark { mark_index: 7 },
        ChartPart::Stroke
    ));
    assert!(has_target_part(
        &leaves_m,
        &ChartTarget::Mark { mark_index: 7 },
        ChartPart::Marker
    ));
    assert!(has_target_part(
        &leaves_m,
        &ChartTarget::Mark { mark_index: 7 },
        ChartPart::Label
    ));

    // Deferred PrimaryLabelTable backdrop test: polyline crossing bar 1's label tags Bar(1) Backdrop.
    let deferred_tb = TimelineBarsInput {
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
        marks: vec![ChartMark::LineOverlay(LineOverlayMark {
            interpolation: crate::spec::LineInterpolation::Linear,
            values: vec![Some(53.0), Some(53.0), Some(53.0)],
            axis: LineOverlayAxis::Primary,
            label: None,
            color: None,
            line_style: None,
            marker: SeriesMarker::None,
            show_values: false,
            emphasis: crate::spec::SeriesEmphasis::Secondary,
            marker_placement: None,
        })],
        chrome: crate::charts::CartesianChrome::default(),
        highlights: Vec::new(),
    };
    let out_def = render_timeline_bars(&deferred_tb, vp, &theme, &shaper).unwrap();
    let leaves_def = audit_scene_tagging("deferred_primary_backdrop", &out_def.scene);
    assert!(has_target_part(
        &leaves_def,
        &ChartTarget::Bar { category_index: 1 },
        ChartPart::Backdrop
    ));

    // Fully occluded gap-broken growthArrow & referenceLine must emit ZERO empty Tagged wrappers.
    let giant = crate::geometry::Rect::new(pt(0.0), pt(0.0), pt(520.0), pt(300.0)).unwrap();
    let frame = crate::charts::CartesianFrameSpec {
        orientation: crate::charts::ChartOrientation::Vertical,
        categories: ["A", "B"].into_iter().map(str::to_owned).collect(),
        domain_values: vec![0.0, 100.0],
        extra_domain_values: Vec::new(),
        domain_mode: crate::charts::ValueDomainMode::ZeroAnchored,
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
        top_pad: pt(40.0),
        bottom_pad: crate::geometry::Pt::ZERO,
        right_pad: crate::geometry::Pt::ZERO,
        left_pad: crate::geometry::Pt::ZERO,
        chrome: crate::charts::CartesianChrome::default(),
    };
    let occ_marks = vec![
        ChartMark::ReferenceLine(ReferenceLineMark {
            value: 50.0,
            label: None,
            label_placement: None,
            color: None,
            line_style: None,
        }),
        ChartMark::Band(BandMark {
            span: BandSpan::Value {
                start: 20.0,
                end: 80.0,
            },
            label: None,
            label_placement: None,
            color: None,
            opacity: Some(0.15),
            edge_style: Some(StrokeStyle::Solid),
        }),
        ChartMark::GrowthArrow(GrowthArrowMark {
            start_index: 0,
            end_index: 1,
            start_series_index: None,
            end_series_index: None,
            start_value: 50.0,
            end_value: 50.0,
            label: "0%".to_owned(),
            color: None,
            style: crate::spec::GrowthArrowStyle::Pill,
        }),
    ];
    let out_occ = crate::charts::render_cartesian_frame_with(&frame, vp, &theme, &shaper, |ctx| {
        crate::charts::marks::finalize_overlay_marks_and_collisions(
            ctx,
            &occ_marks,
            crate::charts::marks::AxisLimitKind::Explicit,
            "overlap",
            &mut [crate::charts::marks::PrimaryLabelEntry::obstacle_only(
                giant,
            )],
            &crate::charts::marks::SeriesObstacles::default(),
            crate::charts::marks::PrimaryOverlayContext::default(),
        )
    })
    .unwrap();
    audit_scene_tagging("fully_occluded_marks", &out_occ.scene);

    // All 4 XY marks on scatter:
    // 0: XyBand (fill + edges + inline label)
    // 1: XyReferenceLine (stroke + inline label)
    // 2: XyPointMarker (marker + inline label)
    // 3: XyCallout (leader + anchor dot + card + label)
    let sc_marks = ScatterInput {
        series: vec![ScatterSeriesInput {
            name: "Peers".to_owned(),
            points: vec![
                ScatterPointInput {
                    x: 20.0,
                    y: 30.0,
                    label: Some("P0".to_owned()),
                },
                ScatterPointInput {
                    x: 80.0,
                    y: 70.0,
                    label: Some("P1".to_owned()),
                },
            ],
            color: None,
            shape: None,
        }],
        x_axis_label: Some("X".to_owned()),
        y_axis_label: Some("Y".to_owned()),
        x_value_fmt: None,
        y_value_fmt: None,
        x_lim: Some((0.0, 100.0)),
        y_lim: Some((0.0, 100.0)),
        x_domain_mode: None,
        y_domain_mode: None,
        x_scale: crate::spec::NumericScaleKind::Linear,
        y_scale: crate::spec::NumericScaleKind::Linear,
        legend_loc: Some(ChartLegendLoc::Top),
        legend_ncol: None,
        marks: vec![
            XyChartMark::Band(XyBandMark {
                span: XyBandSpan::Y {
                    start: 20.0,
                    end: 40.0,
                },
                label: Some("Band".to_owned()),
                label_placement: Some(MarkLabelPlacement::Inline),
                color: Some(rgb(37, 99, 235)),
                opacity: Some(0.15),
                edge_style: Some(StrokeStyle::Solid),
            }),
            XyChartMark::ReferenceLine(XyReferenceLineMark {
                axis: XyAxis::X,
                value: 50.0,
                label: Some("MidX".to_owned()),
                label_placement: Some(MarkLabelPlacement::Inline),
                color: Some(rgb(100, 116, 139)),
                line_style: Some(StrokeStyle::Dashed),
            }),
            XyChartMark::PointMarker(XyPointMarkerMark {
                x: 60.0,
                y: 50.0,
                shape: Some(ChartMarkerShape::Diamond),
                label: Some("Pin".to_owned()),
                label_placement: Some(MarkLabelPlacement::Inline),
                color: Some(rgb(220, 38, 38)),
            }),
            XyChartMark::Callout(XyCalloutMark {
                x: 80.0,
                y: 70.0,
                text: "Leader".to_owned(),
                color: Some(rgb(15, 23, 42)),
                style: crate::spec::CalloutStyle::Card,
                leader_style: crate::spec::CalloutLeaderStyle::Straight,
                pointer: crate::spec::CalloutPointer::None,
            }),
        ],
        chrome: crate::charts::XyChrome::default(),
    };
    let out_xy_m = render_scatter(&sc_marks, vp, &theme, &shaper).unwrap();
    let leaves_xy_m = audit_scene_tagging("scatter+all_4_xy_marks", &out_xy_m.scene);
    assert!(has_target_part(
        &leaves_xy_m,
        &ChartTarget::Mark { mark_index: 0 },
        ChartPart::Shape
    ));
    assert!(has_target_part(
        &leaves_xy_m,
        &ChartTarget::Mark { mark_index: 0 },
        ChartPart::Stroke
    ));
    assert!(has_target_part(
        &leaves_xy_m,
        &ChartTarget::Mark { mark_index: 0 },
        ChartPart::Label
    ));
    assert!(has_target_part(
        &leaves_xy_m,
        &ChartTarget::Mark { mark_index: 1 },
        ChartPart::Stroke
    ));
    assert!(has_target_part(
        &leaves_xy_m,
        &ChartTarget::Mark { mark_index: 1 },
        ChartPart::Label
    ));
    assert!(has_target_part(
        &leaves_xy_m,
        &ChartTarget::Mark { mark_index: 2 },
        ChartPart::Marker
    ));
    assert!(has_target_part(
        &leaves_xy_m,
        &ChartTarget::Mark { mark_index: 2 },
        ChartPart::Label
    ));
    assert!(has_target_part(
        &leaves_xy_m,
        &ChartTarget::Mark { mark_index: 3 },
        ChartPart::Leader
    ));
    assert!(has_target_part(
        &leaves_xy_m,
        &ChartTarget::Mark { mark_index: 3 },
        ChartPart::Marker
    ));
    assert!(has_target_part(
        &leaves_xy_m,
        &ChartTarget::Mark { mark_index: 3 },
        ChartPart::Backdrop
    ));
    assert!(has_target_part(
        &leaves_xy_m,
        &ChartTarget::Mark { mark_index: 3 },
        ChartPart::Label
    ));
}

#[test]
fn scenario_5_declaration_order_index_stability_across_reordered_presets_and_marks() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(460.0), pt(260.0)).unwrap();

    // 1. treemap with sort: Descending preserves original authored declaration indices [0, 1, 2].
    let tm = TreemapInput {
        items: vec![
            TreemapItemInput {
                label: "Small".to_owned(),
                value: 10.0,
                color: None,
            },
            TreemapItemInput {
                label: "Largest".to_owned(),
                value: 60.0,
                color: None,
            },
            TreemapItemInput {
                label: "Medium".to_owned(),
                value: 30.0,
                color: None,
            },
        ],
        value_fmt: None,
        percent_fmt: None,
        tile_labels: TreemapLabelMode::Name,
        sort: TreemapSort::Descending,
        legend_loc: Some(TreemapLegendLoc::None),
        legend_ncol: None,
    };
    let out_tm = render_treemap(&tm, vp, &theme, &shaper).unwrap();
    let leaves_tm = audit_scene_tagging("treemap_sorted", &out_tm.scene);
    // In Descending order, shapes are emitted Largest (idx 1), Medium (idx 2), Small (idx 0).
    let tile_shape_order: Vec<usize> = leaves_tm
        .iter()
        .filter_map(|(tag, _)| match tag {
            ChartTag::Target {
                target:
                    ChartTarget::Tile {
                        group_index: None,
                        item_index,
                    },
                part: ChartPart::Shape,
                ..
            } => Some(*item_index),
            _ => None,
        })
        .collect();
    assert_eq!(tile_shape_order, vec![1, 2, 0]);
    for (idx, expected_lbl) in [(0, "Small"), (1, "Largest"), (2, "Medium")] {
        assert!(leaves_tm.iter().any(|(tag, prim)| {
            matches!(
                (tag, prim),
                (
                    ChartTag::Target {
                        target: ChartTarget::Tile { group_index: None, item_index },
                        part: ChartPart::Label,
                        ..
                    },
                    ChartPrimitive::Text(t)
                ) if *item_index == idx && t.content == expected_lbl
            )
        }));
    }

    // 2. groupedTreemap with sort: Descending preserves authored group_index and item_index.
    let gtm = GroupedTreemapInput {
        tiling: crate::spec::TreemapTiling::Squarified,
        tile_percent_base: crate::spec::TreemapPercentBase::Total,
        show_group_totals: false,
        groups: vec![
            TreemapGroupInput {
                label: "SmallGrp".to_owned(),
                color: None,
                items: vec![
                    TreemapItemInput {
                        label: "S_Tiny".to_owned(),
                        value: 10.0,
                        color: None,
                    },
                    TreemapItemInput {
                        label: "S_Bigger".to_owned(),
                        value: 20.0,
                        color: None,
                    },
                ],
            },
            TreemapGroupInput {
                label: "BigGrp".to_owned(),
                color: None,
                items: vec![
                    TreemapItemInput {
                        label: "B_Small".to_owned(),
                        value: 15.0,
                        color: None,
                    },
                    TreemapItemInput {
                        label: "B_Huge".to_owned(),
                        value: 85.0,
                        color: None,
                    },
                ],
            },
        ],
        value_fmt: None,
        percent_fmt: None,
        tile_labels: TreemapLabelMode::Name,
        group_labels: TreemapLabelMode::Name,
        sort: TreemapSort::Descending,
        legend_loc: Some(TreemapLegendLoc::None),
        legend_ncol: None,
    };
    let out_gtm = render_grouped_treemap(&gtm, vp, &theme, &shaper).unwrap();
    let leaves_gtm = audit_scene_tagging("groupedTreemap_sorted", &out_gtm.scene);
    let group_order: Vec<usize> = leaves_gtm
        .iter()
        .filter_map(|(tag, _)| match tag {
            ChartTag::Target {
                target: ChartTarget::TreemapGroup { group_index },
                part: ChartPart::Shape,
                ..
            } => Some(*group_index),
            _ => None,
        })
        .collect();
    assert_eq!(group_order, vec![1, 0]);
    let tile_order: Vec<(usize, usize)> = leaves_gtm
        .iter()
        .filter_map(|(tag, _)| match tag {
            ChartTag::Target {
                target:
                    ChartTarget::Tile {
                        group_index: Some(g),
                        item_index: i,
                    },
                part: ChartPart::Shape,
                ..
            } => Some((*g, *i)),
            _ => None,
        })
        .collect();
    assert_eq!(tile_order, vec![(1, 1), (1, 0), (0, 1), (0, 0)]);

    // 3. bubble painter's order (descending radius) preserves authored (series_index, point_index).
    let bub = BubbleInput {
        size_legend_style: None,
        series: vec![
            BubbleSeriesInput {
                name: "S0".to_owned(),
                points: vec![
                    BubblePointInput {
                        x: 20.0,
                        y: 20.0,
                        size: 10.0,
                        label: Some("Tiny00".to_owned()),
                    },
                    BubblePointInput {
                        x: 80.0,
                        y: 80.0,
                        size: 100.0,
                        label: Some("Huge01".to_owned()),
                    },
                ],
                color: None,
            },
            BubbleSeriesInput {
                name: "S1".to_owned(),
                points: vec![BubblePointInput {
                    x: 50.0,
                    y: 50.0,
                    size: 40.0,
                    label: Some("Med10".to_owned()),
                }],
                color: None,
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
        size_label: None,
        size_fmt: None,
        size_max: None,
        size_legend_loc: Some(BubbleSizeLegendLoc::None),
        fill_opacity: None,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::XyChrome::default(),
    };
    let out_bub = render_bubble(&bub, vp, &theme, &shaper).unwrap();
    let leaves_bub = audit_scene_tagging("bubble_painters_order", &out_bub.scene);
    let bubble_paint_order: Vec<(usize, usize)> = leaves_bub
        .iter()
        .filter_map(|(tag, _)| match tag {
            ChartTag::Target {
                target:
                    ChartTarget::XyPoint {
                        series_index,
                        point_index,
                    },
                part: ChartPart::Shape,
                ..
            } => Some((*series_index, *point_index)),
            _ => None,
        })
        .collect();
    assert_eq!(bubble_paint_order, vec![(0, 1), (1, 0), (0, 0)]);

    // 4. Crossing multiScenarioLines & stackedArea preserve authored Series(s) indices on labels.
    let crossing_msl = MultiScenarioLinesInput {
        interpolation: crate::spec::LineInterpolation::Linear,
        categories: ["Q1", "Q2"].into_iter().map(str::to_owned).collect(),
        series: vec![
            LineSeriesInput {
                name: "StartHighEndLow".to_owned(),
                values: vec![Some(90.0), Some(10.0)],
                color: None,
                line_style: None,
                marker: SeriesMarker::None,
                emphasis: crate::spec::SeriesEmphasis::Secondary,
                marker_placement: None,
            },
            LineSeriesInput {
                name: "StartLowEndHigh".to_owned(),
                values: vec![Some(10.0), Some(90.0)],
                color: None,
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
        marks: Vec::new(),
        chrome: crate::charts::CartesianChrome::default(),
    };
    let out_cmsl = render_multi_scenario_lines(&crossing_msl, vp, &theme, &shaper).unwrap();
    let leaves_cmsl = audit_scene_tagging("crossing_msl", &out_cmsl.scene);
    for (s_idx, expected_name) in [(0, "StartHighEndLow"), (1, "StartLowEndHigh")] {
        assert!(leaves_cmsl.iter().any(|(tag, prim)| {
            matches!(
                (tag, prim),
                (
                    ChartTag::Target {
                        target: ChartTarget::Series { series_index },
                        part: ChartPart::Label,
                        ..
                    },
                    ChartPrimitive::Text(t)
                ) if *series_index == s_idx && t.content == expected_name
            )
        }));
    }

    let sa_labels = StackedAreaInput {
        categories: ["Q1", "Q2"].into_iter().map(str::to_owned).collect(),
        series: vec![
            AreaSeriesInput {
                name: "BottomBand".to_owned(),
                values: vec![40.0, 40.0],
                color: None,
            },
            AreaSeriesInput {
                name: "TopBand".to_owned(),
                values: vec![10.0, 0.0],
                color: None,
            },
        ],
        forecast_start: None,
        axis_label: None,
        value_fmt: None,
        y_lim: None,
        fill_opacity: None,
        stack_mode: StackMode::Absolute,
        end_labels: EndLabelMode::Name,
        category_tick_step: None,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::CartesianChrome::default(),
    };
    let out_sa_l = render_stacked_area(&sa_labels, vp, &theme, &shaper).unwrap();
    let leaves_sa_l = audit_scene_tagging("stacked_area_end_labels", &out_sa_l.scene);
    for (s_idx, expected_name) in [(0, "BottomBand"), (1, "TopBand")] {
        assert!(leaves_sa_l.iter().any(|(tag, prim)| {
            matches!(
                (tag, prim),
                (
                    ChartTag::Target {
                        target: ChartTarget::Series { series_index },
                        part: ChartPart::Label,
                        ..
                    },
                    ChartPrimitive::Text(t)
                ) if *series_index == s_idx && t.content == expected_name
            )
        }));
    }

    // 5. Interleaved marks [band (0), growthArrow (1), referenceLine (2), callout (3)]
    //    preserve original authored mark_index across rendering partition passes.
    let interleaved = TimelineBarsInput {
        style: crate::spec::BarStyle::Bar,
        categories: ["Q1", "Q2", "Q3"].into_iter().map(str::to_owned).collect(),
        values: vec![40.0, 60.0, 80.0],
        forecast_start: None,
        actual_color: None,
        forecast_color: None,
        actual_label: None,
        forecast_label: None,
        axis_label: None,
        value_fmt: None,
        y_lim: Some((0.0, 120.0)),
        value_label_mode: crate::charts::ValueLabelMode::None,
        value_labels: None,
        category_tick_step: None,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: vec![
            ChartMark::Band(BandMark {
                span: BandSpan::Value {
                    start: 10.0,
                    end: 30.0,
                },
                label: Some("B0".to_owned()),
                label_placement: Some(MarkLabelPlacement::Inline),
                color: None,
                opacity: Some(0.15),
                edge_style: None,
            }),
            ChartMark::GrowthArrow(GrowthArrowMark {
                start_index: 0,
                end_index: 2,
                start_series_index: None,
                end_series_index: None,
                start_value: 40.0,
                end_value: 80.0,
                label: "+100%".to_owned(),
                color: None,
                style: crate::spec::GrowthArrowStyle::Pill,
            }),
            ChartMark::ReferenceLine(ReferenceLineMark {
                value: 50.0,
                label: Some("R2".to_owned()),
                label_placement: Some(MarkLabelPlacement::Inline),
                color: None,
                line_style: None,
            }),
            ChartMark::Callout(CalloutMark {
                category_index: 1,
                value: 60.0,
                text: "C3".to_owned(),
                color: None,
                style: crate::spec::CalloutStyle::Card,
                leader_style: crate::spec::CalloutLeaderStyle::Straight,
                pointer: crate::spec::CalloutPointer::None,
            }),
        ],
        chrome: crate::charts::CartesianChrome::default(),
        highlights: Vec::new(),
    };
    let out_im = render_timeline_bars(&interleaved, vp, &theme, &shaper).unwrap();
    let leaves_im = audit_scene_tagging("interleaved_marks", &out_im.scene);
    assert!(has_target_part(
        &leaves_im,
        &ChartTarget::Mark { mark_index: 0 },
        ChartPart::Shape
    ));
    assert!(has_target_part(
        &leaves_im,
        &ChartTarget::Mark { mark_index: 1 },
        ChartPart::Arrowhead
    ));
    assert!(has_target_part(
        &leaves_im,
        &ChartTarget::Mark { mark_index: 2 },
        ChartPart::Stroke
    ));
    assert!(has_target_part(
        &leaves_im,
        &ChartTarget::Mark { mark_index: 3 },
        ChartPart::Leader
    ));
    for (idx, expected_text) in [(0, "B0"), (1, "+100%"), (2, "R2"), (3, "C3")] {
        assert!(leaves_im.iter().any(|(tag, prim)| {
            matches!(
                (tag, prim),
                (
                    ChartTag::Target {
                        target: ChartTarget::Mark { mark_index },
                        part: ChartPart::Label,
                        ..
                    },
                    ChartPrimitive::Text(t)
                ) if *mark_index == idx && t.content == expected_text
            )
        }));
    }

    // 6. `xyLines` semantic tagging: Stroke, Marker (with Center anchor), PAV Leader, Label,
    //    early-ending Backdrop, XY Marks, zero empty Tagged wrappers, and zero_baseline == None.
    let xl = XyLinesInput {
        interpolation: crate::spec::LineInterpolation::Linear,
        series: vec![
            XyLineSeriesInput {
                name: "Early".to_owned(),
                points: vec![
                    XyLinePointInput { x: 0.0, y: 50.0 },
                    XyLinePointInput { x: 10.0, y: 50.0 },
                ],
                color: Some(rgb(30, 58, 138)),
                line_style: None,
                marker: SeriesMarker::Circle,
                emphasis: crate::spec::SeriesEmphasis::Secondary,
                marker_placement: None,
            },
            XyLineSeriesInput {
                name: "CrossA".to_owned(),
                points: vec![
                    XyLinePointInput { x: 0.0, y: 40.0 },
                    XyLinePointInput { x: 10.0, y: 50.0 },
                    XyLinePointInput { x: 19.0, y: 50.0 },
                ],
                color: None,
                line_style: None,
                marker: SeriesMarker::Auto,
                emphasis: crate::spec::SeriesEmphasis::Secondary,
                marker_placement: None,
            },
            XyLineSeriesInput {
                name: "CrossB".to_owned(),
                points: vec![
                    XyLinePointInput { x: 0.0, y: 53.0 },
                    XyLinePointInput { x: 10.0, y: 53.0 },
                    XyLinePointInput { x: 19.0, y: 50.5 },
                ],
                color: None,
                line_style: None,
                marker: SeriesMarker::Auto,
                emphasis: crate::spec::SeriesEmphasis::Secondary,
                marker_placement: None,
            },
            XyLineSeriesInput {
                name: "CrossC".to_owned(),
                points: vec![
                    XyLinePointInput { x: 0.0, y: 47.0 },
                    XyLinePointInput { x: 10.0, y: 47.0 },
                    XyLinePointInput { x: 19.0, y: 49.5 },
                ],
                color: None,
                line_style: None,
                marker: SeriesMarker::Auto,
                emphasis: crate::spec::SeriesEmphasis::Secondary,
                marker_placement: None,
            },
        ],
        x_axis_label: Some("Lag".to_owned()),
        y_axis_label: Some("Rate".to_owned()),
        x_value_fmt: None,
        y_value_fmt: None,
        x_lim: Some((0.0, 20.0)),
        y_lim: Some((0.0, 100.0)),
        x_domain_mode: None,
        y_domain_mode: None,
        x_scale: crate::spec::NumericScaleKind::Linear,
        y_scale: crate::spec::NumericScaleKind::Linear,
        end_labels: EndLabelMode::Name,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: vec![
            XyChartMark::ReferenceLine(XyReferenceLineMark {
                axis: XyAxis::X,
                value: 15.0,
                label: Some("Cutoff".to_owned()),
                label_placement: Some(MarkLabelPlacement::Inline),
                color: None,
                line_style: None,
            }),
            XyChartMark::Band(XyBandMark {
                span: XyBandSpan::Y {
                    start: 10.0,
                    end: 30.0,
                },
                label: None,
                label_placement: None,
                color: None,
                opacity: Some(0.12),
                edge_style: None,
            }),
            XyChartMark::PointMarker(XyPointMarkerMark {
                x: 5.0,
                y: 80.0,
                shape: Some(ChartMarkerShape::Diamond),
                label: Some("RefPt".to_owned()),
                label_placement: Some(MarkLabelPlacement::Inline),
                color: None,
            }),
            XyChartMark::Callout(XyCalloutMark {
                x: 10.0,
                y: 25.0,
                text: "Note".to_owned(),
                color: None,
                style: crate::spec::CalloutStyle::Card,
                leader_style: crate::spec::CalloutLeaderStyle::Straight,
                pointer: crate::spec::CalloutPointer::None,
            }),
        ],
        chrome: crate::charts::XyChrome::default(),
    };
    let out_xl = render_xy_lines(&xl, vp, &theme, &shaper).unwrap();
    let leaves_xl = audit_scene_tagging("xyLines", &out_xl.scene);
    assert_eq!(out_xl.scene.zero_baseline, None);
    assert!(has_chrome(&leaves_xl, ChartChromeKind::Grid));
    assert!(has_chrome(&leaves_xl, ChartChromeKind::Axis));
    assert!(has_target_part(
        &leaves_xl,
        &ChartTarget::Series { series_index: 0 },
        ChartPart::Stroke
    ));
    assert!(leaves_xl.iter().any(|(tag, _)| matches!(
        tag,
        ChartTag::Target {
            target: ChartTarget::Series { series_index: 0 },
            part: ChartPart::Marker,
            anchor: Some(ChartGeometryAnchor::Center(_)),
        }
    )));
    assert!(has_target_part(
        &leaves_xl,
        &ChartTarget::Series { series_index: 0 },
        ChartPart::Backdrop
    ));
    assert!(leaves_xl.iter().any(|(tag, _)| matches!(
        tag,
        ChartTag::Target {
            target: ChartTarget::Series { .. },
            part: ChartPart::Leader,
            anchor: None,
        }
    )));
    for mark_index in 0..4 {
        assert!(
            leaves_xl.iter().any(|(tag, _)| matches!(
                tag,
                ChartTag::Target {
                    target: ChartTarget::Mark { mark_index: idx },
                    ..
                } if *idx == mark_index
            )),
            "expected tagged primitives for xyLines mark {mark_index}"
        );
    }
}
