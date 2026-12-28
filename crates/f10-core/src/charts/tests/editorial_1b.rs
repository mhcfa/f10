//! Comprehensive Increment 2 (Tier 1b) falsifiable unit & integration tests covering
//! Scenarios 1–7: inside-bar value labels, single-probe Pass A + Pass B fallback pads,
//! chart-internal multi-line text (`\n`), per-datum bar label overrides, auto-domain multi-line
//! vertical headroom guarding, multi-leaf relocation, borderless/curved/pointer `callout`,
//! borderless `growthArrow`, and layout markdown telemetry.

#[cfg(feature = "raster")]
use std::num::NonZeroU32;
use std::num::NonZeroUsize;

use serde_json::json;

use super::{bundled_latin_fonts, pt, rgb, sample_theme};
use crate::charts::bars::ValueLabelMode;
use crate::charts::cartesian::{CartesianChrome, ChartLegendLoc, XyChrome};
use crate::charts::marks::{
    CalloutMark, ChartMark, GrowthArrowMark, LineOverlayAxis, LineOverlayMark, PointMarkerMark,
    ReferenceLineMark, XyCalloutMark, XyChartMark,
};
use crate::charts::polar::{DonutInput, PieInput, PieSliceInput, render_donut, render_pie};
use crate::charts::sankey::{
    SankeyInput, SankeyLinkInput, SankeyNodeInput, SankeyStageInput, render_sankey,
};
use crate::charts::scene::{
    ChartClipState, ChartPrimitive, ChartText, ChartTextAnchor, ChartTextBaseline,
    ChartValueLabelStats, ChartViewport, PathCommand, chart_text_aabb, chart_text_block_aabb,
    layout_multiline_text, measure_multiline_text,
};
use crate::charts::tag::{ChartPart, ChartTag, ChartTarget};
use crate::charts::treemap::{
    GroupedTreemapInput, TreemapGroupInput, TreemapInput, TreemapItemInput, render_grouped_treemap,
    render_treemap,
};
use crate::charts::{
    BarColorMode, BarHighlightInput, BarSeriesInput, BridgeStepKind, BubbleInput, BubblePointInput,
    BubbleSeriesInput, ChartMarkerShape, ChartVisibility, FootballFieldInput, FootballFieldMode,
    FootballFieldRangeInput, GroupedBarsInput, GroupedHorizontalBarsInput, HorizontalBarsInput,
    LineGapMode, LineSeriesInput, MultiScenarioLinesInput, PieLegendLoc, SankeyLinkColorMode,
    SankeyNodeLabelMode, ScatterInput, ScatterPointInput, ScatterSeriesInput, SegmentLabelMode,
    SeriesEmphasis, SeriesMarker, SliceLabelMode, SliceLabelPlacement, StackedHorizontalBarsInput,
    StackedTimelineBarsInput, TimelineBarsInput, TreemapLabelMode, TreemapLegendLoc, TreemapSort,
    VarianceBridgeInput, VarianceBridgeStepInput, XAxisPosition, render_bubble,
    render_football_field, render_grouped_bars, render_grouped_horizontal_bars,
    render_horizontal_bars, render_multi_scenario_lines, render_scatter,
    render_stacked_horizontal_bars, render_stacked_timeline_bars, render_timeline_bars,
    render_variance_bridge,
};
#[cfg(feature = "raster")]
use crate::compiler::PageSelector;
use crate::compiler::{CompiledDocument, MarkdownOptions, MarkdownView, compile};
use crate::diagnostic::DiagnosticCode;
use crate::error::{ErrorCode, F10Error};
use crate::fonts::FontSet;
use crate::format::ValueFormatSpec;
use crate::geometry::{Point, Pt, Rect};
use crate::images::ImageAssets;
use crate::spec::{CalloutLeaderStyle, CalloutPointer, CalloutStyle, GrowthArrowStyle};
use crate::text::{TextMeasureStyle, TextShaper};

fn compile_json(raw_json: &str, fonts: &FontSet) -> Result<CompiledDocument, F10Error> {
    compile(raw_json, fonts, &ImageAssets::new())
}

fn tag_matches(tag: &ChartTag, expected_target: &ChartTarget, expected_part: ChartPart) -> bool {
    matches!(
        tag,
        ChartTag::Target { target, part, .. }
            if target == expected_target && *part == expected_part
    )
}

fn find_tagged_groups<'a>(
    primitives: &'a [ChartPrimitive],
    pred: &impl Fn(&ChartTag) -> bool,
) -> Vec<(&'a ChartTag, &'a [ChartPrimitive])> {
    let mut out = Vec::new();
    for prim in primitives {
        match prim {
            ChartPrimitive::Tagged { tag, children } => {
                if pred(tag) {
                    out.push((tag, children.as_slice()));
                }
                out.extend(find_tagged_groups(children, pred));
            }
            ChartPrimitive::ClipRect { children, .. } => {
                out.extend(find_tagged_groups(children, pred));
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

fn bar_shape_rect(primitives: &[ChartPrimitive], target: &ChartTarget) -> Option<Rect> {
    find_tagged_groups(primitives, &|tag| {
        tag_matches(tag, target, ChartPart::Shape)
    })
    .into_iter()
    .flat_map(|(_, children)| children.iter())
    .find_map(|p| match p {
        ChartPrimitive::Rect { rect, .. } => Some(*rect),
        _ => None,
    })
}

fn label_texts_for_target<'a>(
    primitives: &'a [ChartPrimitive],
    target: &ChartTarget,
) -> Vec<&'a ChartText> {
    find_tagged_groups(primitives, &|tag| {
        tag_matches(tag, target, ChartPart::Label)
    })
    .into_iter()
    .flat_map(|(_, children)| children.iter())
    .filter_map(|p| match p {
        ChartPrimitive::Text(t) => Some(t),
        _ => None,
    })
    .collect()
}

fn chart_doc_json(spec: serde_json::Value) -> String {
    json!({
        "defaultPageSize": { "width": 520.0, "height": 300.0 },
        "themes": {
            "light": {
                "colors": {
                    "bg": "#ffffff",
                    "ink": "#111827",
                    "accent": "#1d4ed8",
                    "soft": "#dbeafe",
                    "dark": "#0f172a",
                    "pos": "#166534",
                    "neg": "#991b1b"
                },
                "fonts": { "sans": ["Instrument Sans"] },
                "textStyles": {},
                "tableStyles": {},
                "chart": {
                    "fontRole": "sans",
                    "series": ["accent", "#0f766e", "#b45309"],
                    "actualColor": "accent",
                    "forecastColor": "soft",
                    "positiveColor": "pos",
                    "negativeColor": "neg",
                    "mutedBarColor": "#94a3b8",
                    "axisColor": "ink",
                    "gridColor": "#e5e7eb",
                    "labelColor": "ink",
                    "mutedLabelColor": "#475569",
                    "forecastZoneFill": "#f1f5f9",
                    "legendCardFill": "#ffffffeb",
                    "legendCardBorder": "#cbd5e1",
                    "calloutFill": "#ffffff",
                    "referenceLineColor": "#64748b",
                    "markerHaloColor": "#ffffff",
                    "compactThresholds": { "narrowWidth": 300.0, "shortHeight": 190.0 },
                    "minPlotSize": { "width": 80.0, "height": 50.0 },
                    "typography": {
                        "regular": { "tickSize": 8.5, "axisLabelSize": 9.0, "valueSize": 8.5, "legendSize": 8.5 },
                        "compact": { "tickSize": 7.0, "axisLabelSize": 7.5, "valueSize": 7.0, "legendSize": 7.0 }
                    }
                }
            }
        },
        "defaultTheme": "light",
        "pages": [{
            "type": "page",
            "id": "p1",
            "fill": { "type": "solid", "color": "bg" },
            "root": {
                "type": "box",
                "padding": { "top": 16.0, "right": 16.0, "bottom": 16.0, "left": 16.0 },
                "child": {
                    "type": "chart",
                    "id": "c1",
                    "spec": spec
                }
            }
        }]
    })
    .to_string()
}

fn compile_with_bundled(raw_json: &str) -> CompiledDocument {
    let fonts = bundled_latin_fonts();
    compile_json(raw_json, &fonts).expect("expected chart document to compile")
}

#[test]
fn scenario_1_inside_bar_fit_contrast_weights_headroom_and_telemetry() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(460.0), pt(260.0)).unwrap();

    let dark_bar = rgb(15, 23, 42);
    let light_bar = rgb(219, 234, 254);

    // 1. timelineBars: InsideCenter + InsideEnd, highlights retain weight 600, WCAG contrast
    // flips between light and dark bars, 12% auto-domain headroom disabled, telemetry populated.
    let make_tb = |mode: ValueLabelMode| TimelineBarsInput {
        style: crate::spec::BarStyle::Bar,
        categories: ["Q1", "Q2", "Q3"].into_iter().map(str::to_owned).collect(),
        values: vec![100.0, 80.0, 90.0],
        forecast_start: None,
        actual_color: Some(dark_bar),
        forecast_color: None,
        actual_label: None,
        forecast_label: None,
        highlights: vec![BarHighlightInput {
            indices: vec![1],
            color: light_bar,
            label: None,
        }],
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("{:.0f}").unwrap()),
        y_lim: None,
        value_label_mode: mode,
        value_labels: None,
        category_tick_step: None,
        legend_loc: None,
        legend_ncol: None,
        chrome: CartesianChrome::default(),
        marks: Vec::new(),
    };

    let tb_out =
        render_timeline_bars(&make_tb(ValueLabelMode::Outside), vp, &theme, &shaper).unwrap();
    let tb_center =
        render_timeline_bars(&make_tb(ValueLabelMode::InsideCenter), vp, &theme, &shaper).unwrap();
    let tb_end =
        render_timeline_bars(&make_tb(ValueLabelMode::InsideEnd), vp, &theme, &shaper).unwrap();

    assert!(
        tb_center.diagnostics.is_empty(),
        "{:?}",
        tb_center.diagnostics
    );
    assert!(tb_end.diagnostics.is_empty(), "{:?}", tb_end.diagnostics);
    assert_eq!(tb_out.scene.value_labels, None);
    assert_eq!(
        tb_center.scene.value_labels,
        Some(ChartValueLabelStats::new(3, 0).unwrap())
    );
    assert_eq!(
        tb_end.scene.value_labels,
        Some(ChartValueLabelStats::new(3, 0).unwrap())
    );

    // Disabled 12% headroom: Outside raises y_max above 100 while InsideCenter/InsideEnd keep 100.
    let y_max_of = |d: Option<crate::charts::ChartResolvedDomains>| match d {
        Some(crate::charts::ChartResolvedDomains::Vertical { y, .. }) => y.max(),
        other => panic!("expected vertical domain, got {other:?}"),
    };
    assert!(y_max_of(tb_out.scene.domains) > 100.0);
    assert!((y_max_of(tb_center.scene.domains) - 100.0).abs() < 1e-6);
    assert!((y_max_of(tb_end.scene.domains) - 100.0).abs() < 1e-6);

    // Verify WCAG contrast & highlight weight 600 vs default 500, and InsideEnd sits near bar top.
    for (label_mode, scene) in [
        (ValueLabelMode::InsideCenter, &tb_center.scene),
        (ValueLabelMode::InsideEnd, &tb_end.scene),
    ] {
        let bar0 =
            bar_shape_rect(&scene.primitives, &ChartTarget::Bar { category_index: 0 }).unwrap();
        let bar1 =
            bar_shape_rect(&scene.primitives, &ChartTarget::Bar { category_index: 1 }).unwrap();
        let lbl0 =
            label_texts_for_target(&scene.primitives, &ChartTarget::Bar { category_index: 0 })[0];
        let lbl1 =
            label_texts_for_target(&scene.primitives, &ChartTarget::Bar { category_index: 1 })[0];
        assert_eq!(
            lbl0.color, theme.marker_halo_color,
            "dark bar needs light ink"
        );
        assert_eq!(lbl0.weight, 500);
        assert_eq!(lbl1.color, theme.label_color, "light bar needs dark ink");
        assert_eq!(lbl1.weight, 600, "highlighted bar retains weight 600");
        let y0 = f64::from(lbl0.position.y.get());
        let bar0_top = f64::from(bar0.y().get());
        let bar0_bot = bar0_top + f64::from(bar0.height().get());
        assert!(y0 > bar0_top && y0 < bar0_bot, "label must sit inside bar");
        let bar1_top = f64::from(bar1.y().get());
        let bar1_mid = bar1_top + 0.5 * f64::from(bar1.height().get());
        if label_mode == ValueLabelMode::InsideEnd {
            assert!(
                f64::from(lbl1.position.y.get()) < bar1_mid,
                "InsideEnd must sit near top half of positive bar"
            );
        }
    }

    // 2. horizontalBars with highlightIndex + xAxisPosition: Top: margins reclaimed vs Outside.
    let make_hb = |mode: ValueLabelMode| HorizontalBarsInput {
        style: crate::spec::BarStyle::Bar,
        categories: ["Alpha", "Beta", "Gamma"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        values: vec![100.0, 85.0, 70.0],
        color_mode: BarColorMode::Uniform,
        highlight_index: Some(0),
        bar_color: Some(dark_bar),
        positive_color: None,
        negative_color: None,
        highlight_color: Some(light_bar),
        bar_label: None,
        positive_label: None,
        negative_label: None,
        highlight_label: None,
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("${:.0f}M").unwrap()),
        x_lim: None,
        value_label_mode: mode,
        value_labels: None,
        legend_loc: None,
        legend_ncol: None,
        chrome: CartesianChrome {
            x_axis_position: XAxisPosition::Top,
            ..CartesianChrome::default()
        },
        marks: Vec::new(),
    };
    let hb_out =
        render_horizontal_bars(&make_hb(ValueLabelMode::Outside), vp, &theme, &shaper).unwrap();
    let hb_in =
        render_horizontal_bars(&make_hb(ValueLabelMode::InsideEnd), vp, &theme, &shaper).unwrap();
    assert!(hb_in.diagnostics.is_empty(), "{:?}", hb_in.diagnostics);
    assert_eq!(
        hb_in.scene.value_labels,
        Some(ChartValueLabelStats::new(3, 0).unwrap())
    );
    assert!(
        hb_in.scene.plot_box.width() > hb_out.scene.plot_box.width(),
        "horizontal inside placement must reclaim right margin vs Outside"
    );
    let hb_lbl0 = label_texts_for_target(
        &hb_in.scene.primitives,
        &ChartTarget::Bar { category_index: 0 },
    )[0];
    let hb_lbl1 = label_texts_for_target(
        &hb_in.scene.primitives,
        &ChartTarget::Bar { category_index: 1 },
    )[0];
    assert_eq!(hb_lbl0.weight, 600);
    assert_eq!(hb_lbl0.color, theme.label_color);
    assert_eq!(hb_lbl0.anchor, ChartTextAnchor::End);
    assert_eq!(hb_lbl1.weight, 500);
    assert_eq!(hb_lbl1.color, theme.marker_halo_color);

    // 3. groupedBars + groupedHorizontalBars + varianceBridge (with per-step color).
    let gb = render_grouped_bars(
        &GroupedBarsInput {
            categories: ["Q1", "Q2"].into_iter().map(str::to_owned).collect(),
            series: vec![
                BarSeriesInput {
                    name: "A".to_owned(),
                    values: vec![80.0, 95.0],
                    color: Some(dark_bar),
                    value_labels: None,
                },
                BarSeriesInput {
                    name: "B".to_owned(),
                    values: vec![65.0, 75.0],
                    color: Some(light_bar),
                    value_labels: None,
                },
            ],
            axis_label: None,
            value_fmt: Some(ValueFormatSpec::parse("{:.0f}").unwrap()),
            y_lim: None,
            value_label_mode: ValueLabelMode::InsideCenter,
            category_tick_step: None,
            legend_loc: None,
            legend_ncol: None,
            chrome: CartesianChrome::default(),
            marks: Vec::new(),
        },
        vp,
        &theme,
        &shaper,
    )
    .unwrap();
    assert!(gb.diagnostics.is_empty(), "{:?}", gb.diagnostics);
    assert_eq!(
        gb.scene.value_labels,
        Some(ChartValueLabelStats::new(4, 0).unwrap())
    );

    let ghb = render_grouped_horizontal_bars(
        &GroupedHorizontalBarsInput {
            categories: ["North", "South"].into_iter().map(str::to_owned).collect(),
            series: vec![
                BarSeriesInput {
                    name: "A".to_owned(),
                    values: vec![90.0, 80.0],
                    color: Some(dark_bar),
                    value_labels: None,
                },
                BarSeriesInput {
                    name: "B".to_owned(),
                    values: vec![70.0, 60.0],
                    color: Some(light_bar),
                    value_labels: None,
                },
            ],
            axis_label: None,
            value_fmt: Some(ValueFormatSpec::parse("{:.0f}").unwrap()),
            x_lim: None,
            value_label_mode: ValueLabelMode::InsideCenter,
            legend_loc: None,
            legend_ncol: None,
            chrome: CartesianChrome::default(),
            marks: Vec::new(),
        },
        vp,
        &theme,
        &shaper,
    )
    .unwrap();
    assert!(ghb.diagnostics.is_empty(), "{:?}", ghb.diagnostics);
    assert_eq!(
        ghb.scene.value_labels,
        Some(ChartValueLabelStats::new(4, 0).unwrap())
    );

    let vb = render_variance_bridge(
        &VarianceBridgeInput {
            steps: vec![
                VarianceBridgeStepInput {
                    label: "Start".to_owned(),
                    kind: BridgeStepKind::Total,
                    value: 100.0,
                    color: Some(dark_bar),
                    value_label: None,
                },
                VarianceBridgeStepInput {
                    label: "Growth".to_owned(),
                    kind: BridgeStepKind::Delta,
                    value: 45.0,
                    color: Some(light_bar),
                    value_label: None,
                },
                VarianceBridgeStepInput {
                    label: "End".to_owned(),
                    kind: BridgeStepKind::Total,
                    value: 145.0,
                    color: Some(dark_bar),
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
            value_label_mode: ValueLabelMode::InsideCenter,
            category_tick_step: None,
            legend_loc: None,
            legend_ncol: None,
            chrome: CartesianChrome::default(),
            marks: Vec::new(),
        },
        vp,
        &theme,
        &shaper,
    )
    .unwrap();
    assert!(vb.diagnostics.is_empty(), "{:?}", vb.diagnostics);
    assert_eq!(
        vb.scene.value_labels,
        Some(ChartValueLabelStats::new(3, 0).unwrap())
    );
    let vb_lbl0 = label_texts_for_target(
        &vb.scene.primitives,
        &ChartTarget::BridgeStep { step_index: 0 },
    )[0];
    let vb_lbl1 = label_texts_for_target(
        &vb.scene.primitives,
        &ChartTarget::BridgeStep { step_index: 1 },
    )[0];
    assert_eq!(vb_lbl0.weight, 600, "Total step retains weight 600");
    assert_eq!(vb_lbl0.color, theme.marker_halo_color);
    assert_eq!(vb_lbl1.weight, 500, "Delta step retains weight 500");
    assert_eq!(
        vb_lbl1.color, theme.label_color,
        "per-step light color contrasts with dark ink"
    );

    // 4. Layout markdown telemetry (`| valLabels: 3in/0out`) present iff inside placement active.
    let compiled_in = compile_with_bundled(&chart_doc_json(json!({
        "type": "timelineBars",
        "categories": ["Q1", "Q2", "Q3"],
        "values": [100, 80, 90],
        "valueLabelPlacement": "insideCenter"
    })));
    assert!(compiled_in.diagnostics().is_empty());
    let md_in = compiled_in
        .to_markdown(MarkdownView::Layout, &MarkdownOptions::default())
        .unwrap();
    assert!(md_in.contains("| valLabels: 3in/0out"), "got:\n{md_in}");

    let compiled_out = compile_with_bundled(&chart_doc_json(json!({
        "type": "timelineBars",
        "categories": ["Q1", "Q2", "Q3"],
        "values": [100, 80, 90],
        "valueLabelPlacement": "outside"
    })));
    let md_out = compiled_out
        .to_markdown(MarkdownView::Layout, &MarkdownOptions::default())
        .unwrap();
    assert!(
        !md_out.contains("valLabels:"),
        "Outside must omit valLabels telemetry:\n{md_out}"
    );
}

#[test]
fn scenario_2_inside_bar_fallbacks_occluders_tick_marks_pass_b_and_bridge_flip() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(460.0), pt(250.0)).unwrap();

    // 1. Mix of tall bar, short bar, zero bar, clipped bar, pointMarker occluder, and negative
    //    short bar with `tickMarks: Visible` under explicit yLim and auto-domain.
    for y_lim in [None, Some((-10.0, 100.0))] {
        let out = render_timeline_bars(
            &TimelineBarsInput {
                style: crate::spec::BarStyle::Bar,
                categories: ["Tall", "Short", "Zero", "Occl", "Neg"]
                    .into_iter()
                    .map(str::to_owned)
                    .collect(),
                values: vec![100.0, 2.0, 0.0, 85.0, -3.0],
                forecast_start: None,
                actual_color: None,
                forecast_color: None,
                actual_label: None,
                forecast_label: None,
                highlights: Vec::new(),
                axis_label: None,
                value_fmt: Some(ValueFormatSpec::parse("{:.0f}").unwrap()),
                y_lim,
                value_label_mode: ValueLabelMode::InsideCenter,
                value_labels: None,
                category_tick_step: None,
                legend_loc: None,
                legend_ncol: None,
                chrome: CartesianChrome {
                    tick_marks: ChartVisibility::Visible,
                    ..CartesianChrome::default()
                },
                marks: vec![ChartMark::PointMarker(PointMarkerMark {
                    category_index: 3,
                    value: 42.5,
                    shape: Some(ChartMarkerShape::Diamond),
                    label: None,
                    label_placement: None,
                    color: None,
                })],
            },
            vp,
            &theme,
            &shaper,
        )
        .unwrap();
        assert!(
            out.diagnostics.is_empty(),
            "y_lim={y_lim:?} diagnostics={:?}",
            out.diagnostics
        );
        let stats = out.scene.value_labels.expect("expected value_labels stats");
        assert_eq!(stats.inside() + stats.outside(), 5);
        assert_eq!(stats.inside(), 1, "only Tall fits unoccluded inside");
        assert_eq!(
            stats.outside(),
            4,
            "Short, Zero, Occl, Neg fall back outside"
        );
    }

    // 2. Wholly clipped bar falls back outside cleanly and marks ClipState::Clipped.
    let clipped = render_timeline_bars(
        &TimelineBarsInput {
            style: crate::spec::BarStyle::Bar,
            categories: ["In", "Clipped"].into_iter().map(str::to_owned).collect(),
            values: vec![80.0, -25.0],
            forecast_start: None,
            actual_color: None,
            forecast_color: None,
            actual_label: None,
            forecast_label: None,
            highlights: Vec::new(),
            axis_label: None,
            value_fmt: None,
            y_lim: Some((0.0, 100.0)),
            value_label_mode: ValueLabelMode::InsideEnd,
            value_labels: None,
            category_tick_step: None,
            legend_loc: None,
            legend_ncol: None,
            chrome: CartesianChrome::default(),
            marks: Vec::new(),
        },
        vp,
        &theme,
        &shaper,
    )
    .unwrap();
    assert!(clipped.diagnostics.is_empty(), "{:?}", clipped.diagnostics);
    assert_eq!(clipped.scene.clip_state, ChartClipState::Clipped);
    assert_eq!(
        clipped.scene.value_labels,
        Some(ChartValueLabelStats::new(1, 1).unwrap())
    );

    // 3. Callout occluder asymmetry: Card callout at bar center forces fallback; Plain+None does NOT.
    let make_co_bar = |style: CalloutStyle| {
        render_timeline_bars(
            &TimelineBarsInput {
                style: crate::spec::BarStyle::Bar,
                categories: ["A", "B"].into_iter().map(str::to_owned).collect(),
                values: vec![100.0, 100.0],
                forecast_start: None,
                actual_color: None,
                forecast_color: None,
                actual_label: None,
                forecast_label: None,
                highlights: Vec::new(),
                axis_label: None,
                value_fmt: None,
                y_lim: Some((0.0, 100.0)),
                value_label_mode: ValueLabelMode::InsideCenter,
                value_labels: None,
                category_tick_step: None,
                legend_loc: None,
                legend_ncol: None,
                chrome: CartesianChrome::default(),
                marks: vec![ChartMark::Callout(CalloutMark {
                    category_index: 0,
                    value: 50.0,
                    text: "Note".to_owned(),
                    color: None,
                    style,
                    leader_style: CalloutLeaderStyle::Straight,
                    pointer: CalloutPointer::None,
                })],
            },
            vp,
            &theme,
            &shaper,
        )
        .unwrap()
    };
    let card_co = make_co_bar(CalloutStyle::Card);
    let plain_co = make_co_bar(CalloutStyle::Plain);
    assert_eq!(
        card_co.scene.value_labels,
        Some(ChartValueLabelStats::new(1, 1).unwrap()),
        "card callout anchor dot must occlude center label"
    );
    assert_eq!(
        plain_co.scene.value_labels,
        Some(ChartValueLabelStats::new(2, 0).unwrap()),
        "plain dotless callout must not occlude center label"
    );

    // 4. Horizontal Pass A + Pass B fallback pad reservation: wide bar + short bar + occluded
    //    borderline bar at x_max with corner legend — zero collisions across auto and explicit xLim.
    for x_lim in [None, Some((0.0, 100.0))] {
        let hb = render_horizontal_bars(
            &HorizontalBarsInput {
                style: crate::spec::BarStyle::Bar,
                categories: ["OcclMax", "Border", "Tiny", "Zero"]
                    .into_iter()
                    .map(str::to_owned)
                    .collect(),
                values: vec![100.0, 26.0, 2.0, 0.0],
                color_mode: BarColorMode::Uniform,
                highlight_index: None,
                bar_color: None,
                positive_color: None,
                negative_color: None,
                highlight_color: None,
                bar_label: Some("Series".to_owned()),
                positive_label: None,
                negative_label: None,
                highlight_label: None,
                axis_label: None,
                value_fmt: Some(ValueFormatSpec::parse("${:,.0f}M").unwrap()),
                x_lim,
                value_label_mode: ValueLabelMode::InsideEnd,
                value_labels: None,
                legend_loc: Some(ChartLegendLoc::UpperRight),
                legend_ncol: None,
                chrome: CartesianChrome::default(),
                marks: Vec::new(),
            },
            ChartViewport::new(pt(320.0), pt(210.0)).unwrap(),
            &theme,
            &shaper,
        )
        .unwrap();
        assert!(
            hb.diagnostics.is_empty(),
            "horizontal fallback x_lim={x_lim:?} diagnostics={:?}",
            hb.diagnostics
        );
        let stats = hb.scene.value_labels.unwrap();
        assert!(stats.outside() >= 2, "expected fallbacks, got {stats:?}");
    }

    // 5. varianceBridge zero-spine flip skips inside-placed negative delta step.
    let vb = render_variance_bridge(
        &VarianceBridgeInput {
            steps: vec![
                VarianceBridgeStepInput {
                    label: "Start".to_owned(),
                    kind: BridgeStepKind::Total,
                    value: 100.0,
                    color: None,
                    value_label: None,
                },
                VarianceBridgeStepInput {
                    label: "DropToZero".to_owned(),
                    kind: BridgeStepKind::Delta,
                    value: -100.0,
                    color: None,
                    value_label: None,
                },
                VarianceBridgeStepInput {
                    label: "TinyLift".to_owned(),
                    kind: BridgeStepKind::Delta,
                    value: 2.0,
                    color: None,
                    value_label: None,
                },
                VarianceBridgeStepInput {
                    label: "End".to_owned(),
                    kind: BridgeStepKind::Total,
                    value: 2.0,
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
            value_label_mode: ValueLabelMode::InsideCenter,
            category_tick_step: None,
            legend_loc: None,
            legend_ncol: None,
            chrome: CartesianChrome::default(),
            marks: Vec::new(),
        },
        vp,
        &theme,
        &shaper,
    )
    .unwrap();
    assert!(vb.diagnostics.is_empty(), "{:?}", vb.diagnostics);
    let vb_stats = vb.scene.value_labels.unwrap();
    assert_eq!(vb_stats.inside(), 2, "Start and DropToZero fit inside");
    assert_eq!(vb_stats.outside(), 2, "TinyLift and End fall back outside");
    // DropToZero label stays inside its bar (y strictly between bar top and bottom, not flipped above).
    let drop_bar = bar_shape_rect(
        &vb.scene.primitives,
        &ChartTarget::BridgeStep { step_index: 1 },
    )
    .unwrap();
    let drop_lbl = label_texts_for_target(
        &vb.scene.primitives,
        &ChartTarget::BridgeStep { step_index: 1 },
    )[0];
    let drop_y = f64::from(drop_lbl.position.y.get());
    assert!(
        drop_y > f64::from(drop_bar.y().get())
            && drop_y < f64::from(drop_bar.y().get()) + f64::from(drop_bar.height().get()),
        "inside-placed DropToZero must not flip above bar"
    );
}

#[test]
fn scenario_3_validation_conflicts_stats_invariants_and_missing_glyph_parity() {
    // 1. ChartValueLabelStats rejects 0/0 and overflow.
    assert!(ChartValueLabelStats::new(0, 0).is_err());
    assert!(ChartValueLabelStats::new(usize::MAX, 1).is_err());
    let ok_stats = ChartValueLabelStats::new(2, 1).unwrap();
    assert_eq!((ok_stats.inside(), ok_stats.outside()), (2, 1));

    // 2. Pass 1 rejects showValues: false + explicit valueLabelPlacement (including "outside")
    //    across all 5 non-stacked bar presets.
    let fonts = bundled_latin_fonts();
    for placement in ["outside", "insideCenter", "insideEnd"] {
        for (name, spec) in [
            (
                "timelineBars",
                json!({
                    "type": "timelineBars",
                    "categories": ["A"],
                    "values": [10],
                    "showValues": false,
                    "valueLabelPlacement": placement
                }),
            ),
            (
                "groupedBars",
                json!({
                    "type": "groupedBars",
                    "categories": ["A"],
                    "series": [{ "name": "S", "values": [10] }],
                    "showValues": false,
                    "valueLabelPlacement": placement
                }),
            ),
            (
                "horizontalBars",
                json!({
                    "type": "horizontalBars",
                    "categories": ["A"],
                    "values": [10],
                    "showValues": false,
                    "valueLabelPlacement": placement
                }),
            ),
            (
                "groupedHorizontalBars",
                json!({
                    "type": "groupedHorizontalBars",
                    "categories": ["A"],
                    "series": [{ "name": "S", "values": [10] }],
                    "showValues": false,
                    "valueLabelPlacement": placement
                }),
            ),
            (
                "varianceBridge",
                json!({
                    "type": "varianceBridge",
                    "steps": [{ "label": "Start", "kind": "total", "value": 10 }],
                    "showValues": false,
                    "valueLabelPlacement": placement
                }),
            ),
        ] {
            let err = compile_json(&chart_doc_json(spec), &fonts).unwrap_err();
            assert_eq!(err.code(), ErrorCode::InvalidChart, "{name}/{placement}");
            assert_eq!(
                err.ast_path(),
                Some("pages[0].root.child.spec.valueLabelPlacement"),
                "{name}/{placement}"
            );
        }
    }

    // 3. Pass 1 override conflicts & length mismatches & stackedArea rejecting valueLabels.
    for (label, spec, expected_code, expected_path) in [
        (
            "timelineBars showValues=false + valueLabels",
            json!({
                "type": "timelineBars",
                "categories": ["A"],
                "values": [10],
                "showValues": false,
                "valueLabels": ["10"]
            }),
            ErrorCode::InvalidChart,
            Some("pages[0].root.child.spec.valueLabels"),
        ),
        (
            "timelineBars valueLabels length mismatch",
            json!({
                "type": "timelineBars",
                "categories": ["A", "B"],
                "values": [10, 20],
                "valueLabels": ["10"]
            }),
            ErrorCode::InvalidChart,
            Some("pages[0].root.child.spec.valueLabels"),
        ),
        (
            "stackedTimelineBars segmentLabels=none + series.valueLabels",
            json!({
                "type": "stackedTimelineBars",
                "categories": ["A"],
                "series": [{ "name": "S", "values": [10], "valueLabels": ["10"] }],
                "segmentLabels": "none"
            }),
            ErrorCode::InvalidChart,
            Some("pages[0].root.child.spec.series[0].valueLabels"),
        ),
        (
            "stackedTimelineBars showTotals=false + totalLabels",
            json!({
                "type": "stackedTimelineBars",
                "categories": ["A"],
                "series": [{ "name": "S", "values": [10] }],
                "showTotals": false,
                "totalLabels": ["10"]
            }),
            ErrorCode::InvalidChart,
            Some("pages[0].root.child.spec.totalLabels"),
        ),
        (
            "varianceBridge showValues=false + step.valueLabel",
            json!({
                "type": "varianceBridge",
                "steps": [{ "label": "Start", "kind": "total", "value": 10, "valueLabel": "10" }],
                "showValues": false
            }),
            ErrorCode::InvalidChart,
            Some("pages[0].root.child.spec.steps[0].valueLabel"),
        ),
    ] {
        let err = compile_json(&chart_doc_json(spec), &fonts).unwrap_err();
        assert_eq!(err.code(), expected_code, "{label}");
        assert_eq!(err.ast_path(), expected_path, "{label}");
    }

    // stackedArea denies unknown field `valueLabels` on AreaSeriesSpec.
    let sa_err = compile_json(
        &chart_doc_json(json!({
            "type": "stackedArea",
            "categories": ["Q1"],
            "series": [{ "name": "S", "values": [10], "valueLabels": ["10"] }]
        })),
        &fonts,
    )
    .unwrap_err();
    assert_eq!(sa_err.code(), ErrorCode::InvalidJson);

    // 4. MISSING_GLYPH parity under CHART_TOO_SMALL for InsideCenter (auto-domain AND explicit).
    let latin = bundled_latin_fonts();
    let shaper = TextShaper::new(&latin);
    let theme = sample_theme();
    let tiny_vp = ChartViewport::new(pt(60.0), pt(40.0)).unwrap();

    for y_lim in [None, Some((0.0, 100.0))] {
        let out = render_timeline_bars(
            &TimelineBarsInput {
                style: crate::spec::BarStyle::Bar,
                categories: vec!["Q1".to_owned()],
                values: vec![80.0],
                forecast_start: None,
                actual_color: None,
                forecast_color: None,
                actual_label: None,
                forecast_label: None,
                highlights: Vec::new(),
                axis_label: None,
                value_fmt: None,
                y_lim,
                value_label_mode: ValueLabelMode::InsideCenter,
                value_labels: Some(vec![Some("80\n中文".to_owned())]),
                category_tick_step: None,
                legend_loc: None,
                legend_ncol: None,
                chrome: CartesianChrome::default(),
                marks: Vec::new(),
            },
            tiny_vp,
            &theme,
            &shaper,
        )
        .unwrap();
        assert!(
            out.diagnostics
                .iter()
                .any(|d| d.code == DiagnosticCode::ChartTooSmall),
            "expected CHART_TOO_SMALL"
        );
        assert!(
            out.diagnostics.iter().any(|d| {
                d.code == DiagnosticCode::MissingGlyph
                    && d.message.contains("U+4E2D")
                    && d.message.contains("U+6587")
            }),
            "expected MISSING_GLYPH parity under CHART_TOO_SMALL (y_lim={y_lim:?}), got {:?}",
            out.diagnostics
        );
    }

    for x_lim in [None, Some((0.0, 100.0))] {
        let out = render_horizontal_bars(
            &HorizontalBarsInput {
                style: crate::spec::BarStyle::Bar,
                categories: vec!["Q1".to_owned()],
                values: vec![80.0],
                color_mode: BarColorMode::Uniform,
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
                x_lim,
                value_label_mode: ValueLabelMode::InsideEnd,
                value_labels: Some(vec![Some("80\n中文".to_owned())]),
                legend_loc: None,
                legend_ncol: None,
                chrome: CartesianChrome::default(),
                marks: Vec::new(),
            },
            tiny_vp,
            &theme,
            &shaper,
        )
        .unwrap();
        assert!(
            out.diagnostics
                .iter()
                .any(|d| d.code == DiagnosticCode::ChartTooSmall)
        );
        assert!(
            out.diagnostics.iter().any(|d| {
                d.code == DiagnosticCode::MissingGlyph && d.message.contains("U+4E2D")
            }),
            "horizontal inside mode missing glyph parity (x_lim={x_lim:?}): {:?}",
            out.diagnostics
        );
    }
}

#[test]
fn scenario_4_multiline_text_across_presets_horizontal_tick_collision_and_legend_flattening() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(460.0), pt(260.0)).unwrap();

    // 1. Unit check of measure_multiline_text + chart_text_block_aabb + layout_multiline_text.
    let style = TextMeasureStyle {
        families: &["Instrument Sans"],
        size: pt(10.0),
        weight: 500,
        italic: false,
        letter_spacing: Pt::ZERO,
        tnum: false,
    };
    let mut mg = Vec::new();
    let measured =
        measure_multiline_text("Line 1\nLine 2\nLine 3", &style, &shaper, &mut mg).unwrap();
    assert_eq!(measured.block.line_count, 3);
    for baseline in [
        ChartTextBaseline::Hanging,
        ChartTextBaseline::Alphabetic,
        ChartTextBaseline::CapCenter,
    ] {
        let pos = Point {
            x: pt(100.0),
            y: pt(80.0),
        };
        let expected_rect =
            chart_text_block_aabb(pos, ChartTextAnchor::Middle, baseline, measured.block).unwrap();
        let (leaves, rect) = layout_multiline_text(
            &measured,
            pos,
            ChartTextAnchor::Middle,
            baseline,
            crate::charts::scene::ChartTextRenderStyle {
                size: pt(10.0),
                weight: 500,
                italic: false,
                tnum: false,
                color: theme.label_color,
            },
        )
        .unwrap();
        assert_eq!(rect, expected_rect);
        assert_eq!(leaves.len(), 3);
        let mut prev_y = f64::NEG_INFINITY;
        for leaf in &leaves {
            let ChartPrimitive::Text(t) = leaf else {
                panic!("expected Text leaf");
            };
            assert_eq!(t.baseline, ChartTextBaseline::Alphabetic);
            assert!(f64::from(t.position.y.get()) > prev_y);
            prev_y = f64::from(t.position.y.get());
        }
    }

    // 2. Horizontal multi-line category ticks collide when cramped -> CHART_LABEL_COLLISION!
    let cramped_h = render_horizontal_bars(
        &HorizontalBarsInput {
            style: crate::spec::BarStyle::Bar,
            categories: vec![
                "North\nAmerica\nRegion".to_owned(),
                "Europe\nMiddle East\nAfrica".to_owned(),
                "Asia\nPacific\nRegion".to_owned(),
                "Latin\nAmerica\nSouth".to_owned(),
            ],
            values: vec![40.0, 50.0, 60.0, 70.0],
            color_mode: BarColorMode::Uniform,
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
            value_label_mode: ValueLabelMode::None,
            value_labels: None,
            legend_loc: None,
            legend_ncol: None,
            chrome: CartesianChrome::default(),
            marks: Vec::new(),
        },
        ChartViewport::new(pt(360.0), pt(120.0)).unwrap(),
        &theme,
        &shaper,
    )
    .unwrap();
    assert!(
        cramped_h.diagnostics.iter().any(|d| {
            d.code == DiagnosticCode::ChartLabelCollision && d.message.contains("category tick")
        }),
        "expected horizontal multi-line category tick collision, got {:?}",
        cramped_h.diagnostics
    );

    // 3. Multi-line footballField ranges, scatter/bubble points, pie/donut (+ legend flattening),
    //    treemap (+ legend flattening), and sankey stages + nodes.
    let ff = render_football_field(
        &FootballFieldInput {
            style: crate::spec::FootballFieldStyle::Bar,
            mode: FootballFieldMode::Uniform {
                ranges: vec![FootballFieldRangeInput {
                    label: "EV / EBITDA\n(NTM)".to_owned(),
                    low: 8.0,
                    high: 12.0,
                    midpoint: Some(10.0),
                    color: None,
                }],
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
            chrome: CartesianChrome::default(),
            marks: Vec::new(),
        },
        vp,
        &theme,
        &shaper,
    )
    .unwrap();
    assert!(ff.diagnostics.is_empty(), "{:?}", ff.diagnostics);

    let sc = render_scatter(
        &ScatterInput {
            series: vec![ScatterSeriesInput {
                name: "Cohort A".to_owned(),
                points: vec![ScatterPointInput {
                    x: 50.0,
                    y: 50.0,
                    label: Some("Acme\nCorp".to_owned()),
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
            x_domain_mode: None,
            y_domain_mode: None,
            x_scale: crate::spec::NumericScaleKind::Linear,
            y_scale: crate::spec::NumericScaleKind::Linear,
            legend_loc: None,
            legend_ncol: None,
            chrome: XyChrome::default(),
            marks: Vec::new(),
        },
        vp,
        &theme,
        &shaper,
    )
    .unwrap();
    let sc_leaves = label_texts_for_target(
        &sc.scene.primitives,
        &ChartTarget::XyPoint {
            series_index: 0,
            point_index: 0,
        },
    );
    assert_eq!(sc_leaves.len(), 2);
    assert_eq!(sc_leaves[0].content, "Acme");
    assert_eq!(sc_leaves[1].content, "Corp");

    let bb = render_bubble(
        &BubbleInput {
            size_legend_style: None,
            series: vec![BubbleSeriesInput {
                name: "Tier 1".to_owned(),
                points: vec![BubblePointInput {
                    x: 50.0,
                    y: 50.0,
                    size: 100.0,
                    label: Some("Big\nCo".to_owned()),
                }],
                color: None,
            }],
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
            size_legend_loc: None,
            fill_opacity: None,
            legend_loc: None,
            legend_ncol: None,
            chrome: XyChrome::default(),
            marks: Vec::new(),
        },
        vp,
        &theme,
        &shaper,
    )
    .unwrap();
    let bb_leaves = label_texts_for_target(
        &bb.scene.primitives,
        &ChartTarget::XyPoint {
            series_index: 0,
            point_index: 0,
        },
    );
    assert_eq!(bb_leaves.len(), 2);

    // Pie & Donut: multi-line slice label flattens `\n -> ' '` in legend; donut centerLabel stacks.
    let pie = render_pie(
        &PieInput {
            slices: vec![
                PieSliceInput {
                    label: "Cloud\nSaaS".to_owned(),
                    value: 60.0,
                    color: None,
                },
                PieSliceInput {
                    label: "Core\nOn-Prem".to_owned(),
                    value: 40.0,
                    color: None,
                },
            ],
            value_fmt: None,
            percent_fmt: None,
            slice_labels: SliceLabelMode::NameAndPercent,
            label_placement: SliceLabelPlacement::Outside,
            legend_loc: Some(PieLegendLoc::Right),
            legend_ncol: None,
        },
        vp,
        &theme,
        &shaper,
    )
    .unwrap();
    assert!(pie.diagnostics.is_empty(), "{:?}", pie.diagnostics);
    // Slice 0 label stacks `"Cloud"`, `"SaaS"`, `"60%"` under one Tagged wrapper!
    let slice0_leaves = label_texts_for_target(
        &pie.scene.primitives,
        &ChartTarget::Slice { slice_index: 0 },
    );
    assert_eq!(slice0_leaves.len(), 3);
    assert_eq!(slice0_leaves[0].content, "Cloud");
    assert_eq!(slice0_leaves[1].content, "SaaS");
    // Legend contains flattened `"Cloud SaaS"` (zero `\n`).
    let all_texts: Vec<&str> = ChartPrimitive::iter_leaves(&pie.scene.primitives)
        .filter_map(|p| match p {
            ChartPrimitive::Text(t) => Some(t.content.as_str()),
            _ => None,
        })
        .collect();
    assert!(all_texts.contains(&"Cloud SaaS"));
    assert!(!all_texts.iter().any(|t| t.contains('\n')));

    let donut = render_donut(
        &DonutInput {
            slices: vec![
                PieSliceInput {
                    label: "A".to_owned(),
                    value: 70.0,
                    color: None,
                },
                PieSliceInput {
                    label: "B".to_owned(),
                    value: 30.0,
                    color: None,
                },
            ],
            inner_radius_ratio: Some(0.62),
            center_value: Some("$100M".to_owned()),
            center_label: Some("Total\nARR".to_owned()),
            value_fmt: None,
            percent_fmt: None,
            slice_labels: SliceLabelMode::Percent,
            label_placement: SliceLabelPlacement::Auto,
            legend_loc: Some(PieLegendLoc::None),
            legend_ncol: None,
        },
        vp,
        &theme,
        &shaper,
    )
    .unwrap();
    assert!(donut.diagnostics.is_empty(), "{:?}", donut.diagnostics);
    let center_leaves =
        label_texts_for_target(&donut.scene.primitives, &ChartTarget::DonutCenter {});
    assert_eq!(center_leaves.len(), 3);
    assert_eq!(center_leaves[0].content, "$100M");
    assert_eq!(center_leaves[1].content, "Total");
    assert_eq!(center_leaves[2].content, "ARR");

    // Flat treemap with multi-line item label flattens legend label to `' '`.
    let tm = render_treemap(
        &TreemapInput {
            items: vec![
                TreemapItemInput {
                    label: "Core\nPlatform".to_owned(),
                    value: 65.0,
                    color: None,
                },
                TreemapItemInput {
                    label: "Data\nCloud".to_owned(),
                    value: 35.0,
                    color: None,
                },
            ],
            sort: TreemapSort::Descending,
            value_fmt: None,
            percent_fmt: None,
            tile_labels: TreemapLabelMode::NameAndPercent,
            legend_loc: Some(TreemapLegendLoc::Bottom),
            legend_ncol: None,
        },
        vp,
        &theme,
        &shaper,
    )
    .unwrap();
    assert!(tm.diagnostics.is_empty(), "{:?}", tm.diagnostics);
    let tm_texts: Vec<&str> = ChartPrimitive::iter_leaves(&tm.scene.primitives)
        .filter_map(|p| match p {
            ChartPrimitive::Text(t) => Some(t.content.as_str()),
            _ => None,
        })
        .collect();
    assert!(tm_texts.contains(&"Core Platform"));
    assert!(!tm_texts.iter().any(|t| t.contains('\n')));

    // Grouped treemap rejects `\n` in group label while allowing `\n` in item label.
    let gtm_bad_group = render_grouped_treemap(
        &GroupedTreemapInput {
            tiling: crate::spec::TreemapTiling::Squarified,
            tile_percent_base: crate::spec::TreemapPercentBase::Total,
            show_group_totals: false,
            groups: vec![TreemapGroupInput {
                label: "Bad\nGroup".to_owned(),
                items: vec![TreemapItemInput {
                    label: "Ok\nItem".to_owned(),
                    value: 10.0,
                    color: None,
                }],
                color: None,
            }],
            sort: TreemapSort::Descending,
            value_fmt: None,
            percent_fmt: None,
            tile_labels: TreemapLabelMode::Name,
            group_labels: TreemapLabelMode::Name,
            legend_loc: Some(TreemapLegendLoc::None),
            legend_ncol: None,
        },
        vp,
        &theme,
        &shaper,
    );
    assert!(gtm_bad_group.is_err());

    // Sankey multi-line stage & node labels.
    let sk = render_sankey(
        &SankeyInput {
            stages: vec![
                SankeyStageInput {
                    label: Some("Stage 1\nRevenue".to_owned()),
                    nodes: vec![SankeyNodeInput {
                        id: "rev".to_owned(),
                        label: "Gross\nRevenue".to_owned(),
                        color: None,
                        value: None,
                    }],
                },
                SankeyStageInput {
                    label: Some("Stage 2\nProfit".to_owned()),
                    nodes: vec![SankeyNodeInput {
                        id: "net".to_owned(),
                        label: "Net\nIncome".to_owned(),
                        color: None,
                        value: None,
                    }],
                },
            ],
            links: vec![SankeyLinkInput {
                source: "rev".to_owned(),
                target: "net".to_owned(),
                value: 100.0,
                color: None,
            }],
            value_fmt: None,
            percent_fmt: None,
            node_labels: SankeyNodeLabelMode::NameAndValue,
            link_color_mode: SankeyLinkColorMode::Source,
            fill_opacity: None,
        },
        vp,
        &theme,
        &shaper,
    )
    .unwrap();
    assert!(sk.diagnostics.is_empty(), "{:?}", sk.diagnostics);
    let rev_leaves = label_texts_for_target(
        &sk.scene.primitives,
        &ChartTarget::SankeyNode {
            node_id: "rev".to_owned(),
        },
    );
    assert_eq!(rev_leaves.len(), 3, "2 name lines + 1 metric line");
    assert_eq!(rev_leaves[0].content, "Gross");
    assert_eq!(rev_leaves[1].content, "Revenue");

    // 4. Pass 1 rejects blank lines, `\r`/`\t`, and `\n` in strictly single-line fields.
    let font_set = bundled_latin_fonts();
    for blank in ["", "\nA", "A\n", "A\n\nB", "A\n \nB"] {
        let err = compile_json(
            &chart_doc_json(json!({
                "type": "timelineBars",
                "categories": [blank],
                "values": [10]
            })),
            &font_set,
        )
        .unwrap_err();
        assert_eq!(err.code(), ErrorCode::InvalidValue, "blank={blank:?}");
    }
    for ctrl in ["A\rB", "A\tB", "A\0B"] {
        let err = compile_json(
            &chart_doc_json(json!({
                "type": "timelineBars",
                "categories": [ctrl],
                "values": [10]
            })),
            &font_set,
        )
        .unwrap_err();
        assert_eq!(err.code(), ErrorCode::ControlCharacter, "ctrl={ctrl:?}");
    }
    for (label, spec) in [
        (
            "axisLabel",
            json!({ "type": "timelineBars", "categories": ["A"], "values": [10], "axisLabel": "Rev\n$M" }),
        ),
        (
            "series.name",
            json!({ "type": "groupedBars", "categories": ["A"], "series": [{ "name": "S1\nS2", "values": [10] }] }),
        ),
        (
            "donut.centerValue",
            json!({ "type": "donut", "slices": [{ "label": "A", "value": 10 }], "centerValue": "$10\nM" }),
        ),
        (
            "growthArrow.label",
            json!({
                "type": "timelineBars",
                "categories": ["A", "B"],
                "values": [10, 20],
                "marks": [{ "type": "growthArrow", "startIndex": 0, "endIndex": 1, "startValue": 10, "endValue": 20, "label": "+100%\nYoY" }]
            }),
        ),
    ] {
        let err = compile_json(&chart_doc_json(spec), &font_set).unwrap_err();
        assert_eq!(
            err.code(),
            ErrorCode::ControlCharacter,
            "single-line field {label} must reject \\n"
        );
    }
}

#[test]
fn scenario_5_multiline_bar_overrides_headroom_guard_relocation_and_backdrop() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(460.0), pt(220.0)).unwrap();

    // 1. Auto-domain multi-line outside vertical pad guard: 2-line tall label reserves exact
    //    deficit padding when exceeding 12% headroom without overflowing plot_box/viewport.
    let tall_ml = render_timeline_bars(
        &TimelineBarsInput {
            style: crate::spec::BarStyle::Bar,
            categories: ["Q1", "Q2"].into_iter().map(str::to_owned).collect(),
            values: vec![100.0, 50.0],
            forecast_start: None,
            actual_color: None,
            forecast_color: None,
            actual_label: None,
            forecast_label: None,
            highlights: Vec::new(),
            axis_label: None,
            value_fmt: Some(ValueFormatSpec::parse("${:.0f}M").unwrap()),
            y_lim: None,
            value_label_mode: ValueLabelMode::Outside,
            value_labels: Some(vec![Some("$100M\n(+35%)\nBeat".to_owned()), None]),
            category_tick_step: None,
            legend_loc: None,
            legend_ncol: None,
            chrome: CartesianChrome::default(),
            marks: Vec::new(),
        },
        ChartViewport::new(pt(360.0), pt(160.0)).unwrap(),
        &theme,
        &shaper,
    )
    .unwrap();
    assert!(tall_ml.diagnostics.is_empty(), "{:?}", tall_ml.diagnostics);
    let b0_leaves = label_texts_for_target(
        &tall_ml.scene.primitives,
        &ChartTarget::Bar { category_index: 0 },
    );
    let b1_leaves = label_texts_for_target(
        &tall_ml.scene.primitives,
        &ChartTarget::Bar { category_index: 1 },
    );
    assert_eq!(b0_leaves.len(), 3);
    assert_eq!(b0_leaves[0].content, "$100M");
    assert_eq!(b0_leaves[2].content, "Beat");
    assert_eq!(b1_leaves.len(), 1);
    assert_eq!(
        b1_leaves[0].content, "$50M",
        "null slot falls back to valueFmt"
    );
    // Top leaf stays strictly inside viewport (>= 0).
    assert!(f64::from(b0_leaves[0].position.y.get()) > 0.0);

    // 2. Multi-leaf relocation off a lineOverlay marker + segment backdrop re-coloring!
    let reloc_v = render_timeline_bars(
        &TimelineBarsInput {
            style: crate::spec::BarStyle::Bar,
            categories: ["Q1", "Q2", "Q3"].into_iter().map(str::to_owned).collect(),
            values: vec![80.0, 80.0, 80.0],
            forecast_start: None,
            actual_color: Some(rgb(15, 23, 42)),
            forecast_color: None,
            actual_label: None,
            forecast_label: None,
            highlights: Vec::new(),
            axis_label: None,
            value_fmt: None,
            y_lim: Some((0.0, 100.0)),
            value_label_mode: ValueLabelMode::Outside,
            value_labels: Some(vec![
                Some("80\n(+10%)".to_owned()),
                Some("80\n(+15%)".to_owned()),
                Some("80\n(+20%)".to_owned()),
            ]),
            category_tick_step: None,
            legend_loc: None,
            legend_ncol: None,
            chrome: CartesianChrome::default(),
            marks: vec![ChartMark::LineOverlay(LineOverlayMark {
                interpolation: crate::spec::LineInterpolation::Linear,
                values: vec![Some(87.0), Some(87.0), Some(87.0)],
                axis: LineOverlayAxis::Primary,
                label: None,
                color: None,
                line_style: None,
                marker: SeriesMarker::Auto,
                emphasis: SeriesEmphasis::Primary,
                marker_placement: None,
                show_values: false,
            })],
        },
        vp,
        &theme,
        &shaper,
    )
    .unwrap();
    assert!(reloc_v.diagnostics.is_empty(), "{:?}", reloc_v.diagnostics);
    // All 3 bars' 2-line labels relocated cleanly into their dark crowns (both leaves recolored light!).
    for idx in 0..3 {
        let bar = bar_shape_rect(
            &reloc_v.scene.primitives,
            &ChartTarget::Bar {
                category_index: idx,
            },
        )
        .unwrap();
        let leaves = label_texts_for_target(
            &reloc_v.scene.primitives,
            &ChartTarget::Bar {
                category_index: idx,
            },
        );
        assert_eq!(leaves.len(), 2);
        assert_eq!(leaves[0].color, theme.marker_halo_color);
        assert_eq!(leaves[1].color, theme.marker_halo_color);
        assert_eq!(leaves[0].baseline, ChartTextBaseline::Alphabetic);
        assert_eq!(leaves[1].baseline, ChartTextBaseline::Alphabetic);
        let y0 = f64::from(leaves[0].position.y.get());
        let y1 = f64::from(leaves[1].position.y.get());
        assert!(y1 > y0, "leaf vertical ordering preserved after relocation");
        assert!(y0 > f64::from(bar.y().get()), "relocated into bar crown");
    }

    // 3. Horizontal multi-leaf crown anchor flip (`Start -> End`) off a vertical referenceLine!
    let reloc_h = render_horizontal_bars(
        &HorizontalBarsInput {
            style: crate::spec::BarStyle::Bar,
            categories: ["Alpha", "Beta"].into_iter().map(str::to_owned).collect(),
            values: vec![80.0, 40.0],
            color_mode: BarColorMode::Uniform,
            highlight_index: None,
            bar_color: Some(rgb(15, 23, 42)),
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
            value_label_mode: ValueLabelMode::Outside,
            value_labels: Some(vec![Some("80\n(+25%)".to_owned()), None]),
            legend_loc: None,
            legend_ncol: None,
            chrome: CartesianChrome::default(),
            marks: vec![ChartMark::ReferenceLine(ReferenceLineMark {
                value: 83.0,
                label: None,
                label_placement: None,
                color: None,
                line_style: None,
            })],
        },
        vp,
        &theme,
        &shaper,
    )
    .unwrap();
    assert!(reloc_h.diagnostics.is_empty(), "{:?}", reloc_h.diagnostics);
    let h_leaves = label_texts_for_target(
        &reloc_h.scene.primitives,
        &ChartTarget::Bar { category_index: 0 },
    );
    assert_eq!(h_leaves.len(), 2);
    assert_eq!(h_leaves[0].anchor, ChartTextAnchor::End);
    assert_eq!(h_leaves[1].anchor, ChartTextAnchor::End);
    assert_eq!(h_leaves[0].position.x, h_leaves[1].position.x);
    assert_eq!(h_leaves[0].color, theme.marker_halo_color);
    assert_eq!(h_leaves[1].color, theme.marker_halo_color);

    // 4. Stacked bars (vertical + horizontal) with totalLabels + segment valueLabels (including
    //    zero-value segment override ignored cleanly on render while valid in Pass 3) + varianceBridge
    //    verbatim delta override (no auto `+`).
    let stb = render_stacked_timeline_bars(
        &StackedTimelineBarsInput {
            end_labels: crate::spec::EndLabelMode::None,
            categories: ["Q1", "Q2"].into_iter().map(str::to_owned).collect(),
            series: vec![
                BarSeriesInput {
                    name: "Core".to_owned(),
                    values: vec![60.0, 0.0],
                    color: None,
                    value_labels: Some(vec![
                        Some("60\n(60%)".to_owned()),
                        Some("ZeroSkip".to_owned()),
                    ]),
                },
                BarSeriesInput {
                    name: "Cloud".to_owned(),
                    values: vec![40.0, 80.0],
                    color: None,
                    value_labels: Some(vec![None, Some("80\n(100%)".to_owned())]),
                },
            ],
            forecast_start: None,
            axis_label: None,
            value_fmt: Some(ValueFormatSpec::parse("{:.0f}").unwrap()),
            y_lim: None,
            show_totals: true,
            total_labels: Some(vec![Some("100\nTotal".to_owned()), None]),
            segment_labels: SegmentLabelMode::Fit,
            category_tick_step: None,
            legend_loc: None,
            legend_ncol: None,
            chrome: CartesianChrome::default(),
            marks: Vec::new(),
        },
        vp,
        &theme,
        &shaper,
    )
    .unwrap();
    assert!(stb.diagnostics.is_empty(), "{:?}", stb.diagnostics);
    let seg00 = label_texts_for_target(
        &stb.scene.primitives,
        &ChartTarget::StackedSegment {
            category_index: 0,
            series_index: 0,
        },
    );
    assert_eq!(seg00.len(), 2);
    assert_eq!(seg00[0].content, "60");
    assert_eq!(seg00[1].content, "(60%)");
    // Zero-value segment (c=1, s=0) did not draw or emit "ZeroSkip".
    assert!(
        label_texts_for_target(
            &stb.scene.primitives,
            &ChartTarget::StackedSegment {
                category_index: 1,
                series_index: 0,
            }
        )
        .is_empty()
    );
    let tot0 = label_texts_for_target(
        &stb.scene.primitives,
        &ChartTarget::StackCategory { category_index: 0 },
    );
    assert_eq!(tot0.len(), 2);
    assert_eq!(tot0[0].content, "100");
    assert_eq!(tot0[1].content, "Total");

    let shb = render_stacked_horizontal_bars(
        &StackedHorizontalBarsInput {
            categories: ["North", "South"].into_iter().map(str::to_owned).collect(),
            series: vec![BarSeriesInput {
                name: "Core".to_owned(),
                values: vec![80.0, 90.0],
                color: None,
                value_labels: Some(vec![Some("80\n(A)".to_owned()), None]),
            }],
            axis_label: None,
            value_fmt: Some(ValueFormatSpec::parse("{:.0f}").unwrap()),
            x_lim: None,
            show_totals: true,
            total_labels: Some(vec![Some("80\nNet".to_owned()), None]),
            segment_labels: SegmentLabelMode::Fit,
            legend_loc: None,
            legend_ncol: None,
            chrome: CartesianChrome::default(),
            marks: Vec::new(),
        },
        vp,
        &theme,
        &shaper,
    )
    .unwrap();
    assert!(shb.diagnostics.is_empty(), "{:?}", shb.diagnostics);

    // varianceBridge delta valueLabel renders verbatim WITHOUT auto-prepending `+`.
    let vb = render_variance_bridge(
        &VarianceBridgeInput {
            steps: vec![
                VarianceBridgeStepInput {
                    label: "Start".to_owned(),
                    kind: BridgeStepKind::Total,
                    value: 100.0,
                    color: None,
                    value_label: None,
                },
                VarianceBridgeStepInput {
                    label: "Price".to_owned(),
                    kind: BridgeStepKind::Delta,
                    value: 25.0,
                    color: None,
                    value_label: Some("25\n(mix)".to_owned()),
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
            value_label_mode: ValueLabelMode::Outside,
            category_tick_step: None,
            legend_loc: None,
            legend_ncol: None,
            chrome: CartesianChrome::default(),
            marks: Vec::new(),
        },
        vp,
        &theme,
        &shaper,
    )
    .unwrap();
    assert!(vb.diagnostics.is_empty(), "{:?}", vb.diagnostics);
    let delta_leaves = label_texts_for_target(
        &vb.scene.primitives,
        &ChartTarget::BridgeStep { step_index: 1 },
    );
    assert_eq!(delta_leaves.len(), 2);
    assert_eq!(delta_leaves[0].content, "25", "verbatim without auto +");
    assert_eq!(delta_leaves[1].content, "(mix)");
}

#[test]
fn scenario_6_borderless_callout_curved_cubic_and_pointers_cartesian_and_xy() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(460.0), pt(260.0)).unwrap();

    // 1. All 6 (style, pointer) combinations x (straight, curved) on Cartesian line chart!
    for style in [CalloutStyle::Card, CalloutStyle::Plain] {
        for pointer in [
            CalloutPointer::None,
            CalloutPointer::Anchor,
            CalloutPointer::Label,
        ] {
            for leader_style in [CalloutLeaderStyle::Straight, CalloutLeaderStyle::Curved] {
                let out = render_multi_scenario_lines(
                    &MultiScenarioLinesInput {
                        interpolation: crate::spec::LineInterpolation::Linear,
                        categories: ["Q1", "Q2", "Q3", "Q4"]
                            .into_iter()
                            .map(str::to_owned)
                            .collect(),
                        series: vec![LineSeriesInput {
                            name: "Base".to_owned(),
                            values: vec![Some(30.0), Some(55.0), Some(45.0), Some(70.0)],
                            color: None,
                            line_style: None,
                            marker: SeriesMarker::Auto,
                            emphasis: SeriesEmphasis::Primary,
                            marker_placement: None,
                        }],
                        forecast_start: None,
                        axis_label: None,
                        value_fmt: None,
                        y_lim: Some((0.0, 100.0)),
                        domain_mode: None,
                        gap_mode: LineGapMode::Break,
                        end_labels: crate::charts::EndLabelMode::None,
                        category_tick_step: None,
                        legend_loc: Some(ChartLegendLoc::None),
                        legend_ncol: None,
                        chrome: CartesianChrome::default(),
                        marks: vec![ChartMark::Callout(CalloutMark {
                            category_index: 1,
                            value: 55.0,
                            text: "Peak\nNote".to_owned(),
                            color: None,
                            style,
                            leader_style,
                            pointer,
                        })],
                    },
                    vp,
                    &theme,
                    &shaper,
                )
                .unwrap();
                assert!(
                    out.diagnostics.is_empty(),
                    "({style:?}, {pointer:?}, {leader_style:?}) diags={:?}",
                    out.diagnostics
                );

                let mark_target = ChartTarget::Mark { mark_index: 0 };
                let leaders = find_tagged_groups(&out.scene.primitives, &|tag| {
                    tag_matches(tag, &mark_target, ChartPart::Leader)
                });
                let markers = find_tagged_groups(&out.scene.primitives, &|tag| {
                    tag_matches(tag, &mark_target, ChartPart::Marker)
                });
                let backdrops = find_tagged_groups(&out.scene.primitives, &|tag| {
                    tag_matches(tag, &mark_target, ChartPart::Backdrop)
                });
                let arrowheads = find_tagged_groups(&out.scene.primitives, &|tag| {
                    tag_matches(tag, &mark_target, ChartPart::Arrowhead)
                });
                let labels = label_texts_for_target(&out.scene.primitives, &mark_target);

                assert_eq!(labels.len(), 2, "multi-line callout emits 2 leaves");
                assert_eq!(leaders.len(), 1);
                match leader_style {
                    CalloutLeaderStyle::Straight => {
                        assert!(matches!(leaders[0].1[0], ChartPrimitive::Line { .. }));
                    }
                    CalloutLeaderStyle::Curved => {
                        let ChartPrimitive::Path { commands, .. } = &leaders[0].1[0] else {
                            panic!("expected curved Path leader");
                        };
                        assert_eq!(commands.len(), 2);
                        assert!(matches!(commands[0], PathCommand::MoveTo(_)));
                        assert!(matches!(commands[1], PathCommand::CubicTo { .. }));
                    }
                }
                match style {
                    CalloutStyle::Card => assert_eq!(backdrops.len(), 1),
                    CalloutStyle::Plain => assert_eq!(backdrops.len(), 0),
                }
                match (style, pointer) {
                    (CalloutStyle::Card, CalloutPointer::None | CalloutPointer::Label) => {
                        assert_eq!(markers.len(), 1);
                        assert!(matches!(markers[0].1[0], ChartPrimitive::Circle { .. }));
                    }
                    (CalloutStyle::Card | CalloutStyle::Plain, CalloutPointer::Anchor) => {
                        assert_eq!(markers.len(), 1);
                        let ChartPrimitive::Polygon { points, .. } = &markers[0].1[0] else {
                            panic!("expected anchor Polygon triangle");
                        };
                        assert_eq!(points.len(), 3);
                        // Verify base midpoint matches leader start S0 cleanly!
                        let base_mid_x =
                            0.5 * (f64::from(points[1].x.get()) + f64::from(points[2].x.get()));
                        let base_mid_y =
                            0.5 * (f64::from(points[1].y.get()) + f64::from(points[2].y.get()));
                        let leader_start = match &leaders[0].1[0] {
                            ChartPrimitive::Line { start, .. } => *start,
                            ChartPrimitive::Path { commands, .. } => match commands[0] {
                                PathCommand::MoveTo(p) => p,
                                _ => panic!("expected MoveTo"),
                            },
                            _ => panic!("unexpected leader prim"),
                        };
                        assert!((base_mid_x - f64::from(leader_start.x.get())).abs() < 1e-2);
                        assert!((base_mid_y - f64::from(leader_start.y.get())).abs() < 1e-2);
                    }
                    (CalloutStyle::Plain, CalloutPointer::None | CalloutPointer::Label) => {
                        assert_eq!(markers.len(), 0, "dotless plain callout must omit Marker");
                    }
                }
                match pointer {
                    CalloutPointer::Label => {
                        assert_eq!(arrowheads.len(), 1);
                        assert!(matches!(arrowheads[0].1[0], ChartPrimitive::Polygon { .. }));
                    }
                    CalloutPointer::None | CalloutPointer::Anchor => {
                        assert_eq!(arrowheads.len(), 0);
                    }
                }
            }
        }
    }

    // 2. XY callouts (scatter with xAxisPosition: Top + hidden axes, and bubble dotless plain
    //    vs card obstacle asymmetry!).
    let xy_top_hidden = render_scatter(
        &ScatterInput {
            series: vec![ScatterSeriesInput {
                name: "S".to_owned(),
                points: vec![
                    ScatterPointInput {
                        x: 20.0,
                        y: 40.0,
                        label: None,
                    },
                    ScatterPointInput {
                        x: 80.0,
                        y: 60.0,
                        label: None,
                    },
                ],
                color: None,
                shape: None,
            }],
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
            legend_loc: Some(ChartLegendLoc::None),
            legend_ncol: None,
            chrome: XyChrome {
                x_axis: ChartVisibility::Hidden,
                y_axis: ChartVisibility::Hidden,
                x_axis_position: XAxisPosition::Top,
                ..XyChrome::default()
            },
            marks: vec![
                XyChartMark::Callout(XyCalloutMark {
                    x: 20.0,
                    y: 40.0,
                    text: "Left\nBow".to_owned(),
                    color: None,
                    style: CalloutStyle::Plain,
                    leader_style: CalloutLeaderStyle::Curved,
                    pointer: CalloutPointer::Anchor,
                }),
                XyChartMark::Callout(XyCalloutMark {
                    x: 80.0,
                    y: 60.0,
                    text: "Right\nPtr".to_owned(),
                    color: None,
                    style: CalloutStyle::Plain,
                    leader_style: CalloutLeaderStyle::Curved,
                    pointer: CalloutPointer::Label,
                }),
            ],
        },
        vp,
        &theme,
        &shaper,
    )
    .unwrap();
    assert!(
        xy_top_hidden.diagnostics.is_empty(),
        "{:?}",
        xy_top_hidden.diagnostics
    );

    // Bubble dotless plain callout at bubble center allows inside bubble label; card callout pushes it out.
    let make_bubble_co = |style: CalloutStyle| {
        render_bubble(
            &BubbleInput {
                size_legend_style: None,
                series: vec![BubbleSeriesInput {
                    name: "B".to_owned(),
                    points: vec![BubblePointInput {
                        x: 50.0,
                        y: 50.0,
                        size: 100.0,
                        label: Some("A".to_owned()),
                    }],
                    color: None,
                }],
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
                size_legend_loc: Some(crate::charts::BubbleSizeLegendLoc::None),
                fill_opacity: None,
                legend_loc: Some(ChartLegendLoc::None),
                legend_ncol: None,
                chrome: XyChrome::default(),
                marks: vec![XyChartMark::Callout(XyCalloutMark {
                    x: 50.0,
                    y: 50.0,
                    text: "Note".to_owned(),
                    color: None,
                    style,
                    leader_style: CalloutLeaderStyle::Straight,
                    pointer: CalloutPointer::None,
                })],
            },
            vp,
            &theme,
            &shaper,
        )
        .unwrap()
    };
    let bubble_plain = make_bubble_co(CalloutStyle::Plain);
    let bubble_card = make_bubble_co(CalloutStyle::Card);
    let circle_center = |primitives: &[ChartPrimitive]| {
        let pt_target = ChartTarget::XyPoint {
            series_index: 0,
            point_index: 0,
        };
        find_tagged_groups(primitives, &|tag| {
            tag_matches(tag, &pt_target, ChartPart::Shape)
        })[0]
            .1
            .iter()
            .find_map(|p| match p {
                ChartPrimitive::Circle { center, .. } => Some(*center),
                _ => None,
            })
            .unwrap()
    };
    let bp_c = circle_center(&bubble_plain.scene.primitives);
    let bp_lbl = label_texts_for_target(
        &bubble_plain.scene.primitives,
        &ChartTarget::XyPoint {
            series_index: 0,
            point_index: 0,
        },
    )[0];
    let bc_c = circle_center(&bubble_card.scene.primitives);
    let bc_lbl = label_texts_for_target(
        &bubble_card.scene.primitives,
        &ChartTarget::XyPoint {
            series_index: 0,
            point_index: 0,
        },
    )[0];
    assert_eq!(
        bp_lbl.position, bp_c,
        "plain dotless callout keeps bubble label centered"
    );
    assert_ne!(
        bc_lbl.position, bc_c,
        "card callout dot forces bubble label to perimeter"
    );

    // 3. Stage 2 lifted stem omits anchor pointer triangle even when `pointer: Anchor`!
    // Narrow bar (too narrow for Stage 1 crown relocation) with outside label at bar top forces Stage 2.
    let lifted = render_timeline_bars(
        &TimelineBarsInput {
            style: crate::spec::BarStyle::Bar,
            categories: (0..10).map(|i| format!("C{i}")).collect(),
            values: vec![50.0, 50.0, 50.0, 50.0, 70.0, 50.0, 50.0, 50.0, 50.0, 50.0],
            forecast_start: None,
            actual_color: None,
            forecast_color: None,
            actual_label: None,
            forecast_label: None,
            highlights: Vec::new(),
            axis_label: None,
            value_fmt: Some(ValueFormatSpec::parse("${:.0f}M").unwrap()),
            y_lim: Some((0.0, 100.0)),
            value_label_mode: ValueLabelMode::Outside,
            value_labels: None,
            category_tick_step: Some(NonZeroUsize::new(2).unwrap()),
            legend_loc: None,
            legend_ncol: None,
            chrome: CartesianChrome::default(),
            marks: vec![ChartMark::Callout(CalloutMark {
                category_index: 4,
                value: 70.0,
                text: "Peak".to_owned(),
                color: None,
                style: CalloutStyle::Plain,
                leader_style: CalloutLeaderStyle::Curved,
                pointer: CalloutPointer::Anchor,
            })],
        },
        ChartViewport::new(pt(300.0), pt(220.0)).unwrap(),
        &theme,
        &shaper,
    )
    .unwrap();
    let lifted_markers = find_tagged_groups(&lifted.scene.primitives, &|tag| {
        tag_matches(tag, &ChartTarget::Mark { mark_index: 0 }, ChartPart::Marker)
    });
    assert_eq!(
        lifted_markers.len(),
        0,
        "Stage 2 lifted stem must omit anchor pointer triangle"
    );
}

#[test]
fn scenario_7_borderless_growth_arrow_and_mixed_pill_plain() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let mut theme = sample_theme();
    // Dark canvas halo (with light dark-mode label_color) vs white callout pill fill so Plain
    // and Pill contrast-gate differently!
    theme.marker_halo_color = rgb(15, 23, 42);
    theme.callout_fill = rgb(255, 255, 255);
    theme.label_color = rgb(241, 245, 249);
    let dark_accent = rgb(30, 58, 138); // high contrast on white pill, low contrast on dark halo!

    let vp = ChartViewport::new(pt(460.0), pt(260.0)).unwrap();

    // 1. Mixed vertical chart with Straddle (index 0..3) and Outside (index 0..1), Pill + Plain.
    let v_out = render_timeline_bars(
        &TimelineBarsInput {
            style: crate::spec::BarStyle::Bar,
            categories: ["FY22", "FY23", "FY24", "FY25"]
                .into_iter()
                .map(str::to_owned)
                .collect(),
            values: vec![40.0, 55.0, 75.0, 95.0],
            forecast_start: None,
            actual_color: None,
            forecast_color: None,
            actual_label: None,
            forecast_label: None,
            highlights: Vec::new(),
            axis_label: None,
            value_fmt: None,
            y_lim: None,
            value_label_mode: ValueLabelMode::Outside,
            value_labels: None,
            category_tick_step: None,
            legend_loc: None,
            legend_ncol: None,
            chrome: CartesianChrome::default(),
            marks: vec![
                ChartMark::GrowthArrow(GrowthArrowMark {
                    start_index: 0,
                    end_index: 3,
                    start_series_index: None,
                    end_series_index: None,
                    start_value: 40.0,
                    end_value: 95.0,
                    label: "+138%".to_owned(),
                    color: Some(dark_accent),
                    style: GrowthArrowStyle::Plain,
                }),
                ChartMark::GrowthArrow(GrowthArrowMark {
                    start_index: 0,
                    end_index: 1,
                    start_series_index: None,
                    end_series_index: None,
                    start_value: 40.0,
                    end_value: 55.0,
                    label: "+38%".to_owned(),
                    color: Some(dark_accent),
                    style: GrowthArrowStyle::Pill,
                }),
            ],
        },
        vp,
        &theme,
        &shaper,
    )
    .unwrap();
    assert!(v_out.diagnostics.is_empty(), "{:?}", v_out.diagnostics);

    let m0_backdrops = find_tagged_groups(&v_out.scene.primitives, &|tag| {
        tag_matches(
            tag,
            &ChartTarget::Mark { mark_index: 0 },
            ChartPart::Backdrop,
        )
    });
    let m1_backdrops = find_tagged_groups(&v_out.scene.primitives, &|tag| {
        tag_matches(
            tag,
            &ChartTarget::Mark { mark_index: 1 },
            ChartPart::Backdrop,
        )
    });
    assert_eq!(
        m0_backdrops.len(),
        0,
        "Plain growthArrow must omit Backdrop"
    );
    assert_eq!(m1_backdrops.len(), 1, "Pill growthArrow must emit Backdrop");

    let m0_lbl = label_texts_for_target(
        &v_out.scene.primitives,
        &ChartTarget::Mark { mark_index: 0 },
    )[0];
    let m1_lbl = label_texts_for_target(
        &v_out.scene.primitives,
        &ChartTarget::Mark { mark_index: 1 },
    )[0];
    // Pill keeps dark_accent against white callout_fill; Plain falls back away from low-contrast dark_accent on dark marker_halo_color.
    assert_eq!(m1_lbl.color, dark_accent);
    assert_ne!(m0_lbl.color, dark_accent);

    // 2. Horizontal mixed Pill + Plain growth arrows (Outside layout).
    let h_out = render_horizontal_bars(
        &HorizontalBarsInput {
            style: crate::spec::BarStyle::Bar,
            categories: ["Q1", "Q2", "Q3"].into_iter().map(str::to_owned).collect(),
            values: vec![40.0, 65.0, 90.0],
            color_mode: BarColorMode::Uniform,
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
            value_label_mode: ValueLabelMode::Outside,
            value_labels: None,
            legend_loc: None,
            legend_ncol: None,
            chrome: CartesianChrome::default(),
            marks: vec![
                ChartMark::GrowthArrow(GrowthArrowMark {
                    start_index: 0,
                    end_index: 2,
                    start_series_index: None,
                    end_series_index: None,
                    start_value: 40.0,
                    end_value: 90.0,
                    label: "+125%".to_owned(),
                    color: Some(dark_accent),
                    style: GrowthArrowStyle::Plain,
                }),
                ChartMark::GrowthArrow(GrowthArrowMark {
                    start_index: 0,
                    end_index: 1,
                    start_series_index: None,
                    end_series_index: None,
                    start_value: 40.0,
                    end_value: 65.0,
                    label: "+63%".to_owned(),
                    color: Some(dark_accent),
                    style: GrowthArrowStyle::Pill,
                }),
            ],
        },
        vp,
        &theme,
        &shaper,
    )
    .unwrap();
    assert!(h_out.diagnostics.is_empty(), "{:?}", h_out.diagnostics);
    assert_eq!(
        find_tagged_groups(&h_out.scene.primitives, &|tag| {
            tag_matches(
                tag,
                &ChartTarget::Mark { mark_index: 0 },
                ChartPart::Backdrop,
            )
        })
        .len(),
        0
    );
    assert_eq!(
        find_tagged_groups(&h_out.scene.primitives, &|tag| {
            tag_matches(
                tag,
                &ChartTarget::Mark { mark_index: 1 },
                ChartPart::Backdrop,
            )
        })
        .len(),
        1
    );
}

#[test]
fn scenario_2_and_5_pass_b_shrink_chained_relocation_backdrop_and_fixed_inside_immunity() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();

    // 1. Falsifiable vertical Pass B shrink:
    //    Without occluder, both bars fit inside (`2in/0out`, zero top/bottom pad).
    //    Adding a `pointMarker` at `(0, 90)` occludes bar 0's `insideEnd` 3-line label so Pass A
    //    reserves large `high_pad` (`top_pad > 0`, shrinking plot height while bar 1 still fits in
    //    Pass A). Pass B re-projects bar 1 (`-12`) at the shrunk plot height, sees it newly fail
    //    inside-fit, and expands `low_pad` (`bottom_pad` + visible bottom tick clearance) so both
    //    bars fall back cleanly (`0in/2out`) with expanded top + bottom margins and 0 diagnostics.
    let vp_v = ChartViewport::new(pt(340.0), pt(155.0)).unwrap();
    let build_v_pass_b = |marks: Vec<ChartMark>| TimelineBarsInput {
        style: crate::spec::BarStyle::Bar,
        categories: ["Tall", "NegBorder"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        values: vec![100.0, -12.0],
        forecast_start: None,
        actual_color: None,
        forecast_color: None,
        actual_label: None,
        forecast_label: None,
        highlights: Vec::new(),
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("${:.0f}M").unwrap()),
        y_lim: Some((-12.0, 100.0)),
        value_label_mode: ValueLabelMode::InsideEnd,
        value_labels: Some(vec![
            Some("$100M\nLine2\nLine3".to_owned()),
            Some("-12".to_owned()),
        ]),
        category_tick_step: None,
        legend_loc: None,
        legend_ncol: None,
        chrome: CartesianChrome {
            tick_marks: ChartVisibility::Visible,
            ..CartesianChrome::default()
        },
        marks,
    };
    let v_base = render_timeline_bars(&build_v_pass_b(Vec::new()), vp_v, &theme, &shaper).unwrap();
    assert!(v_base.diagnostics.is_empty(), "{:?}", v_base.diagnostics);
    assert_eq!(
        v_base.scene.value_labels,
        Some(ChartValueLabelStats::new(2, 0).unwrap()),
        "without occluder both vertical bars must fit inside (2in/0out)"
    );

    let v_occ = render_timeline_bars(
        &build_v_pass_b(vec![ChartMark::PointMarker(PointMarkerMark {
            category_index: 0,
            value: 90.0,
            shape: Some(ChartMarkerShape::Circle),
            label: None,
            label_placement: None,
            color: None,
        })]),
        vp_v,
        &theme,
        &shaper,
    )
    .unwrap();
    assert!(
        v_occ.diagnostics.is_empty(),
        "vertical Pass B shrink must produce 0 diagnostics: {:?}",
        v_occ.diagnostics
    );
    assert_eq!(
        v_occ.scene.value_labels,
        Some(ChartValueLabelStats::new(0, 2).unwrap()),
        "Pass A top_pad shrink must force borderline negative bar 1 outside in Pass B (0in/2out)"
    );
    assert!(
        v_occ.scene.plot_box.y() > v_base.scene.plot_box.y(),
        "Pass A must expand top_pad: occ y={} <= base y={}",
        v_occ.scene.plot_box.y().get(),
        v_base.scene.plot_box.y().get()
    );
    let v_base_bottom_margin =
        f64::from(vp_v.height().get()) - f64::from(v_base.scene.plot_box.bottom().unwrap().get());
    let v_occ_bottom_margin =
        f64::from(vp_v.height().get()) - f64::from(v_occ.scene.plot_box.bottom().unwrap().get());
    assert!(
        v_occ_bottom_margin > v_base_bottom_margin + 5.0,
        "Pass B must expand bottom_pad + tick clearance: occ bottom margin={v_occ_bottom_margin}, base={v_base_bottom_margin}"
    );

    // 2. Falsifiable horizontal Pass B shrink:
    //    Without occluder, both horizontal bars fit inside (`2in/0out`).
    //    Adding a `pointMarker` at `(0, 95)` occludes bar 0's wide `insideEnd` label so Pass A
    //    reserves large `high_pad` (`right_pad > 0`, shrinking plot width while bar 1 still fits
    //    in Pass A). Pass B re-projects bar 1 (`-10`) at the shrunk plot width, sees it newly fail
    //    inside-fit, and expands `low_pad` (`left_pad`, increasing `plot_box.x()`) cleanly.
    let vp_h = ChartViewport::new(pt(300.0), pt(180.0)).unwrap();
    let build_h_pass_b = |marks: Vec<ChartMark>| HorizontalBarsInput {
        style: crate::spec::BarStyle::Bar,
        categories: ["Wide", "NegBorder"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        values: vec![100.0, -10.0],
        color_mode: BarColorMode::Uniform,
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
        value_fmt: Some(ValueFormatSpec::parse("${:.0f}M").unwrap()),
        x_lim: Some((-10.0, 100.0)),
        value_label_mode: ValueLabelMode::InsideEnd,
        value_labels: Some(vec![
            Some("$100M Very Wide Fallback Label".to_owned()),
            Some("-10".to_owned()),
        ]),
        legend_loc: None,
        legend_ncol: None,
        chrome: CartesianChrome::default(),
        marks,
    };
    let h_base =
        render_horizontal_bars(&build_h_pass_b(Vec::new()), vp_h, &theme, &shaper).unwrap();
    assert!(h_base.diagnostics.is_empty(), "{:?}", h_base.diagnostics);
    assert_eq!(
        h_base.scene.value_labels,
        Some(ChartValueLabelStats::new(2, 0).unwrap()),
        "without occluder both horizontal bars must fit inside (2in/0out)"
    );

    let h_occ = render_horizontal_bars(
        &build_h_pass_b(vec![ChartMark::PointMarker(PointMarkerMark {
            category_index: 0,
            value: 95.0,
            shape: Some(ChartMarkerShape::Circle),
            label: None,
            label_placement: None,
            color: None,
        })]),
        vp_h,
        &theme,
        &shaper,
    )
    .unwrap();
    assert!(
        h_occ.diagnostics.is_empty(),
        "horizontal Pass B shrink must produce 0 diagnostics: {:?}",
        h_occ.diagnostics
    );
    assert_eq!(
        h_occ.scene.value_labels,
        Some(ChartValueLabelStats::new(0, 2).unwrap()),
        "Pass A right_pad shrink must force borderline negative bar 1 outside in Pass B (0in/2out)"
    );
    assert!(
        h_occ.scene.plot_box.right().unwrap() < h_base.scene.plot_box.right().unwrap(),
        "Pass A must expand right_pad: occ right={} >= base right={}",
        h_occ.scene.plot_box.right().unwrap().get(),
        h_base.scene.plot_box.right().unwrap().get()
    );
    assert!(
        h_occ.scene.plot_box.x() > h_base.scene.plot_box.x(),
        "Pass B must expand left_pad (`plot_box.x()`): occ x={} <= base x={}",
        h_occ.scene.plot_box.x().get(),
        h_base.scene.plot_box.x().get()
    );

    // 3a. Dark-bar `FixedInside` 2-line label crossed by a `lineOverlay` segment:
    //     Must emit `ChartPart::Backdrop` pill AND flip ALL leaves from `theme.marker_halo_color`
    //     (light) to `theme.label_color` (dark) via `ChartPrimitive::for_each_text_mut`.
    let vp = ChartViewport::new(pt(460.0), pt(260.0)).unwrap();
    let build_dark_fixed_inside = |marks: Vec<ChartMark>| TimelineBarsInput {
        style: crate::spec::BarStyle::Bar,
        categories: ["Q1", "Q2", "Q3"].into_iter().map(str::to_owned).collect(),
        values: vec![80.0, 80.0, 80.0],
        forecast_start: None,
        actual_color: Some(rgb(15, 23, 42)),
        forecast_color: None,
        actual_label: None,
        forecast_label: None,
        highlights: Vec::new(),
        axis_label: None,
        value_fmt: None,
        y_lim: Some((0.0, 100.0)),
        value_label_mode: ValueLabelMode::InsideCenter,
        value_labels: Some(vec![
            Some("80\n(A)".to_owned()),
            Some("80\n(B)".to_owned()),
            Some("80\n(C)".to_owned()),
        ]),
        category_tick_step: None,
        legend_loc: None,
        legend_ncol: None,
        chrome: CartesianChrome::default(),
        marks,
    };
    let dark_base =
        render_timeline_bars(&build_dark_fixed_inside(Vec::new()), vp, &theme, &shaper).unwrap();
    assert!(
        dark_base.diagnostics.is_empty(),
        "{:?}",
        dark_base.diagnostics
    );
    assert_eq!(
        find_tagged_groups(&dark_base.scene.primitives, &|tag| {
            tag_matches(
                tag,
                &ChartTarget::Bar { category_index: 1 },
                ChartPart::Backdrop,
            )
        })
        .len(),
        0
    );
    let base_leaves_1 = label_texts_for_target(
        &dark_base.scene.primitives,
        &ChartTarget::Bar { category_index: 1 },
    );
    assert_eq!(base_leaves_1.len(), 2);
    for leaf in &base_leaves_1 {
        assert_eq!(
            leaf.color, theme.marker_halo_color,
            "uncrossed dark-bar FixedInside leaf must use light marker_halo_color"
        );
    }

    let dark_crossed = render_timeline_bars(
        &build_dark_fixed_inside(vec![ChartMark::LineOverlay(LineOverlayMark {
            interpolation: crate::spec::LineInterpolation::Linear,
            values: vec![Some(35.0), Some(40.0), Some(45.0)],
            axis: LineOverlayAxis::Primary,
            label: None,
            color: None,
            line_style: None,
            marker: SeriesMarker::None,
            emphasis: SeriesEmphasis::Primary,
            marker_placement: None,
            show_values: false,
        })]),
        vp,
        &theme,
        &shaper,
    )
    .unwrap();
    assert!(
        dark_crossed.diagnostics.is_empty(),
        "{:?}",
        dark_crossed.diagnostics
    );
    assert_eq!(
        find_tagged_groups(&dark_crossed.scene.primitives, &|tag| {
            tag_matches(
                tag,
                &ChartTarget::Bar { category_index: 1 },
                ChartPart::Backdrop,
            )
        })
        .len(),
        1,
        "lineOverlay segment crossing dark-bar FixedInside 2-line label must emit ChartPart::Backdrop pill"
    );
    let crossed_leaves_1 = label_texts_for_target(
        &dark_crossed.scene.primitives,
        &ChartTarget::Bar { category_index: 1 },
    );
    assert_eq!(crossed_leaves_1.len(), 2);
    for (idx, leaf) in crossed_leaves_1.iter().enumerate() {
        assert_eq!(
            leaf.color, theme.label_color,
            "dark-bar FixedInside leaf {idx} must flip to theme.label_color over light backdrop via for_each_text_mut"
        );
    }

    // 3b. Chained 2-move multi-leaf relocation (`lineOverlay` marker -> Move 1 inside crown ->
    //     `pointMarker` inside crown -> Move 2 outward above both markers):
    //     Verifies exact leaf coordinates, preserved `Alphabetic` baseline, leaf-to-leaf spacing,
    //     and union AABB consistency across both sequential moves.
    let build_chained_reloc = |marks: Vec<ChartMark>| TimelineBarsInput {
        style: crate::spec::BarStyle::Bar,
        categories: ["Q1", "Q2"].into_iter().map(str::to_owned).collect(),
        values: vec![50.0, 20.0],
        forecast_start: None,
        actual_color: Some(rgb(15, 23, 42)),
        forecast_color: None,
        actual_label: None,
        forecast_label: None,
        highlights: Vec::new(),
        axis_label: None,
        value_fmt: None,
        y_lim: Some((0.0, 100.0)),
        value_label_mode: ValueLabelMode::Outside,
        value_labels: Some(vec![Some("50\n(+10%)".to_owned()), Some("20".to_owned())]),
        category_tick_step: None,
        legend_loc: None,
        legend_ncol: None,
        chrome: CartesianChrome::default(),
        marks,
    };
    let resolved_vp = theme.resolve_viewport(vp).unwrap();
    let family_refs: Vec<&str> = theme.font_families.iter().map(String::as_str).collect();
    let value_style = TextMeasureStyle {
        families: &family_refs,
        size: resolved_vp.typography.value_size,
        weight: 500,
        italic: false,
        letter_spacing: Pt::ZERO,
        tnum: true,
    };
    let mut dummy_missing = Vec::new();
    let measured_two =
        measure_multiline_text("50\n(+10%)", &value_style, &shaper, &mut dummy_missing).unwrap();
    let expected_leaf_dy = measured_two.lines[1].rel_base - measured_two.lines[0].rel_base;
    let leaf_union_aabb = |leaves: &[&ChartText]| -> Rect {
        assert_eq!(leaves.len(), measured_two.lines.len());
        let mut min_l = f64::INFINITY;
        let mut min_t = f64::INFINITY;
        let mut max_r = f64::NEG_INFINITY;
        let mut max_b = f64::NEG_INFINITY;
        for (leaf, line) in leaves.iter().zip(&measured_two.lines) {
            let r =
                chart_text_aabb(leaf.position, leaf.anchor, leaf.baseline, line.metrics).unwrap();
            let l = f64::from(r.x().get());
            let t = f64::from(r.y().get());
            min_l = min_l.min(l);
            min_t = min_t.min(t);
            max_r = max_r.max(l + f64::from(r.width().get()));
            max_b = max_b.max(t + f64::from(r.height().get()));
        }
        Rect::new(
            pt(min_l as f32),
            pt(min_t as f32),
            pt((max_r - min_l) as f32),
            pt((max_b - min_t) as f32),
        )
        .unwrap()
    };

    let reloc_orig =
        render_timeline_bars(&build_chained_reloc(Vec::new()), vp, &theme, &shaper).unwrap();
    let orig_bar0 = bar_shape_rect(
        &reloc_orig.scene.primitives,
        &ChartTarget::Bar { category_index: 0 },
    )
    .unwrap();
    let orig_leaves = label_texts_for_target(
        &reloc_orig.scene.primitives,
        &ChartTarget::Bar { category_index: 0 },
    );
    assert_eq!(orig_leaves.len(), 2);
    assert!(
        f64::from(orig_leaves[1].position.y.get()) < f64::from(orig_bar0.y().get()),
        "initial outside 2-line label must sit above bar 0"
    );

    // Move 1 only: lineOverlay marker hits initial outside label at (0, 56) -> moves into bar 0 crown.
    let lo_mark = ChartMark::LineOverlay(LineOverlayMark {
        interpolation: crate::spec::LineInterpolation::Linear,
        values: vec![Some(56.0), Some(10.0)],
        axis: LineOverlayAxis::Primary,
        label: None,
        color: None,
        line_style: None,
        marker: SeriesMarker::Auto,
        emphasis: SeriesEmphasis::Primary,
        marker_placement: None,
        show_values: false,
    });
    let reloc_move1 = render_timeline_bars(
        &build_chained_reloc(vec![lo_mark.clone()]),
        vp,
        &theme,
        &shaper,
    )
    .unwrap();
    assert!(
        reloc_move1.diagnostics.is_empty(),
        "{:?}",
        reloc_move1.diagnostics
    );
    let move1_bar0 = bar_shape_rect(
        &reloc_move1.scene.primitives,
        &ChartTarget::Bar { category_index: 0 },
    )
    .unwrap();
    let move1_leaves = label_texts_for_target(
        &reloc_move1.scene.primitives,
        &ChartTarget::Bar { category_index: 0 },
    );
    assert_eq!(move1_leaves.len(), 2);
    assert_eq!(move1_leaves[0].color, theme.marker_halo_color);
    assert_eq!(move1_leaves[1].color, theme.marker_halo_color);
    assert_eq!(move1_leaves[0].baseline, ChartTextBaseline::Alphabetic);
    assert_eq!(move1_leaves[1].baseline, ChartTextBaseline::Alphabetic);
    assert!(
        f64::from(move1_leaves[0].position.y.get()) > f64::from(move1_bar0.y().get()),
        "Move 1 must relocate 2-line label inside bar 0 crown"
    );
    let move1_union = leaf_union_aabb(&move1_leaves);
    assert!(
        (f64::from(move1_union.height().get()) - f64::from(measured_two.block.height.get())).abs()
            < 1e-3,
        "Move 1 union AABB height must match block height"
    );
    let move1_dy =
        f64::from(move1_leaves[1].position.y.get()) - f64::from(move1_leaves[0].position.y.get());
    assert!(
        (move1_dy - expected_leaf_dy).abs() < 1e-3,
        "Move 1 leaf vertical spacing drifted: got {move1_dy}, expected {expected_leaf_dy}"
    );

    // Move 2 (chained on top of Move 1): pointMarker at (0, 42) hits the Move-1 crown label,
    // forcing a second relocation outward above BOTH markers.
    let pm_mark = ChartMark::PointMarker(PointMarkerMark {
        category_index: 0,
        value: 42.0,
        shape: Some(ChartMarkerShape::Circle),
        label: None,
        label_placement: None,
        color: None,
    });
    let reloc_move2 = render_timeline_bars(
        &build_chained_reloc(vec![lo_mark, pm_mark]),
        vp,
        &theme,
        &shaper,
    )
    .unwrap();
    assert!(
        reloc_move2.diagnostics.is_empty(),
        "chained 2-move relocation must resolve with 0 diagnostics: {:?}",
        reloc_move2.diagnostics
    );
    let move2_leaves = label_texts_for_target(
        &reloc_move2.scene.primitives,
        &ChartTarget::Bar { category_index: 0 },
    );
    assert_eq!(move2_leaves.len(), 2);
    assert_eq!(move2_leaves[0].color, theme.label_color);
    assert_eq!(move2_leaves[1].color, theme.label_color);
    assert_eq!(move2_leaves[0].baseline, ChartTextBaseline::Alphabetic);
    assert_eq!(move2_leaves[1].baseline, ChartTextBaseline::Alphabetic);
    assert_eq!(move2_leaves[0].position.x, orig_leaves[0].position.x);
    assert_eq!(move2_leaves[1].position.x, orig_leaves[1].position.x);
    assert!(
        f64::from(move2_leaves[1].position.y.get()) < f64::from(orig_leaves[1].position.y.get()),
        "Move 2 must shift both leaves strictly above the initial outside position to clear both markers"
    );
    let move2_dy =
        f64::from(move2_leaves[1].position.y.get()) - f64::from(move2_leaves[0].position.y.get());
    assert!(
        (move2_dy - expected_leaf_dy).abs() < 1e-3,
        "Move 2 leaf vertical spacing drifted across chained moves: got {move2_dy}, expected {expected_leaf_dy}"
    );
    let move2_union = leaf_union_aabb(&move2_leaves);
    let expected_move2_block = chart_text_block_aabb(
        Point {
            x: move2_leaves[1].position.x,
            y: move2_leaves[1].position.y,
        },
        ChartTextAnchor::Middle,
        ChartTextBaseline::Alphabetic,
        measured_two.block,
    )
    .unwrap();
    assert!(
        (f64::from(move2_union.x().get()) - f64::from(expected_move2_block.x().get())).abs() < 1e-3
            && (f64::from(move2_union.y().get()) - f64::from(expected_move2_block.y().get())).abs()
                < 1e-3
            && (f64::from(move2_union.width().get())
                - f64::from(expected_move2_block.width().get()))
            .abs()
                < 1e-3
            && (f64::from(move2_union.height().get())
                - f64::from(expected_move2_block.height().get()))
            .abs()
                < 1e-3,
        "Move 2 leaf union AABB ({move2_union:?}) must match chart_text_block_aabb ({expected_move2_block:?})"
    );

    // 4. FixedInside immunity: an already inside-placed bar label is NEVER relocated by a callout!
    let fixed_inside = render_timeline_bars(
        &TimelineBarsInput {
            style: crate::spec::BarStyle::Bar,
            categories: ["Q1", "Q2"].into_iter().map(str::to_owned).collect(),
            values: vec![80.0, 80.0],
            forecast_start: None,
            actual_color: Some(rgb(15, 23, 42)),
            forecast_color: None,
            actual_label: None,
            forecast_label: None,
            highlights: Vec::new(),
            axis_label: None,
            value_fmt: None,
            y_lim: Some((0.0, 100.0)),
            value_label_mode: ValueLabelMode::InsideCenter,
            value_labels: Some(vec![Some("80\n(In)".to_owned()), None]),
            category_tick_step: None,
            legend_loc: None,
            legend_ncol: None,
            chrome: CartesianChrome::default(),
            marks: vec![ChartMark::Callout(CalloutMark {
                category_index: 0,
                value: 80.0,
                text: "Top\nNote".to_owned(),
                color: None,
                style: CalloutStyle::Plain,
                leader_style: CalloutLeaderStyle::Straight,
                pointer: CalloutPointer::None,
            })],
        },
        vp,
        &theme,
        &shaper,
    )
    .unwrap();
    assert!(
        fixed_inside.diagnostics.is_empty(),
        "{:?}",
        fixed_inside.diagnostics
    );
    let bar0 = bar_shape_rect(
        &fixed_inside.scene.primitives,
        &ChartTarget::Bar { category_index: 0 },
    )
    .unwrap();
    let bar0_mid = f64::from(bar0.y().get()) + 0.5 * f64::from(bar0.height().get());
    let leaves0 = label_texts_for_target(
        &fixed_inside.scene.primitives,
        &ChartTarget::Bar { category_index: 0 },
    );
    assert_eq!(leaves0.len(), 2);
    let avg_y =
        0.5 * (f64::from(leaves0[0].position.y.get()) + f64::from(leaves0[1].position.y.get()));
    assert!(
        (avg_y - bar0_mid).abs() < 8.0,
        "FixedInside center label must remain centered inside bar (not relocated to crown)"
    );
}

#[test]
fn scenario_8_rust_e2e_emit_pdf_pptx_raster_editorial_1b() {
    let compiled = compile_with_bundled(&chart_doc_json(json!({
        "type": "timelineBars",
        "categories": ["FY22\nAct", "FY23\nAct", "FY24E\nEst", "FY25E\nEst"],
        "values": [80, 100, 125, 160],
        "valueLabelPlacement": "insideEnd",
        "valueLabels": ["$80M", "$100M\n(+25%)", "$125M\n(+25%)", "$160M\n(+28%)"],
        "marks": [
            {
                "type": "callout",
                "categoryIndex": 2,
                "value": 125,
                "text": "Inflection\nPoint",
                "style": "plain",
                "leaderStyle": "curved",
                "pointer": "anchor"
            },
            {
                "type": "growthArrow",
                "startIndex": 0,
                "endIndex": 3,
                "startValue": 80,
                "endValue": 160,
                "label": "+100%",
                "style": "plain"
            }
        ]
    })));
    assert!(
        compiled.diagnostics().is_empty(),
        "unexpected diagnostics: {:?}",
        compiled.diagnostics()
    );
    let md = compiled
        .to_markdown(MarkdownView::Layout, &MarkdownOptions::default())
        .unwrap();
    assert!(
        md.contains("| valLabels: "),
        "expected valLabels telemetry:\n{md}"
    );
    let pdf = compiled.emit_pdf().expect("PDF emit must succeed");
    assert!(pdf.starts_with(b"%PDF-"));
    #[cfg(feature = "pptx")]
    {
        let pptx = compiled
            .emit_pptx(&crate::compiler::PptxOptions::default())
            .expect("PPTX emit must succeed");
        assert!(pptx.starts_with(b"PK"));
    }
    #[cfg(feature = "raster")]
    {
        let png = compiled
            .emit_png(
                &PageSelector::Number(NonZeroU32::MIN),
                &crate::compiler::RasterOptions::default(),
            )
            .expect("Raster PNG emit must succeed");
        assert!(png.starts_with(b"\x89PNG"));
    }
}
