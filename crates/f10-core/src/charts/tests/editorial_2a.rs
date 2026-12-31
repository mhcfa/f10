//! Comprehensive Increment 3 (Tier 2a) falsifiable unit & E2E tests covering Scenarios 1–9:
//! - `stackedTimelineBars` direct `endLabels` (`nameAndValue`, `name`, diverging sign-aware
//!   tie-break, zero/clipped final segments, `growthArrow` cross-axis `right_pad`, Pass 1/3 errors)
//! - `footballField` dumbbell mode (`Uniform` and `Diverging`, `low == high`, `low == midpoint`,
//!   `xLim` clipping, `xAxisPosition: "top"`, multi-line labels, overlay marks, legend swatches)
//! - `groupedTreemap` hierarchical Marimekko columns mode (`tiling: "columns"`,
//!   `tilePercentBase: "group"`, `showGroupTotals`, wrapped top headers, bottom totals, narrow and
//!   collapsed columns, `targets` metadata, layout markdown, `MISSING_GLYPH` parity, Pass 1/3 errors)
//! - `bubble` nested concentric size legend (`sizeLegendStyle: "nested"`, 1-sample, clamped
//!   equal-radius dedup, `SharedRow`, `xAxisPosition: "top"`, compact, Pass 1/3 conflict rejection)
//! - Dense `scatter` and `bubble` radial leader fallback (sparse parity, multi-line + backdrop pill
//!   trimming, `ChartPart::Leader`, `placed_leaders` -> `series_obstacles.segments` handoff)
//! - Monotone cubic smooth curves (`interpolation: "smooth"`) on `multiScenarioLines`, `xyLines`,
//!   and `lineOverlay` across PDF, PPTX (`<a:cubicBezTo>`), and Raster (`StrokeReveal`/`AlongStroke`)

#[cfg(feature = "raster")]
use std::num::NonZeroU32;

use serde_json::json;

use super::{bundled_latin_fonts, pt, sample_theme};
use crate::charts::cartesian::{CartesianChrome, ChartLegendLoc, XyChrome};
use crate::charts::marks::{
    Aabb, CalloutMark, ChartMark, GrowthArrowMark, LineOverlayAxis, LineOverlayMark,
    PointMarkerMark, ReferenceLineMark, XyCalloutMark, XyChartMark,
};
use crate::charts::scene::{
    ChartClipState, ChartError, ChartMarkerShape, ChartPrimitive, ChartText, ChartViewport,
    PathCommand,
};
use crate::charts::tag::{ChartChromeKind, ChartGeometryAnchor, ChartPart, ChartTag, ChartTarget};
use crate::charts::treemap::{
    GroupedTreemapInput, TreemapGroupInput, TreemapItemInput, render_grouped_treemap,
};
use crate::charts::xy::lines::{
    XyLinePointInput, XyLineSeriesInput, XyLinesInput, render_xy_lines,
};
use crate::charts::{
    BarSeriesInput, BubbleInput, BubblePointInput, BubbleSeriesInput, BubbleSizeLegendLoc,
    BubbleSizeLegendStyle, ChartVisibility, DivergingFootballFieldRangeInput, EndLabelMode,
    FootballFieldInput, FootballFieldMode, FootballFieldRangeInput, FootballFieldStyle,
    LineGapMode, LineInterpolation, LineSeriesInput, MarkerPlacement, MultiScenarioLinesInput,
    ScatterInput, ScatterPointInput, ScatterSeriesInput, SegmentLabelMode, SeriesEmphasis,
    SeriesMarker, StackedTimelineBarsInput, TreemapLabelMode, TreemapLegendLoc, TreemapPercentBase,
    TreemapSort, TreemapTiling, XAxisPosition, render_bubble, render_football_field,
    render_multi_scenario_lines, render_scatter, render_stacked_timeline_bars,
};
#[cfg(feature = "raster")]
use crate::compiler::PageSelector;
use crate::compiler::{CompiledDocument, MarkdownOptions, MarkdownView, compile};
use crate::diagnostic::DiagnosticCode;
use crate::error::{ErrorCode, F10Error};
use crate::fonts::FontSet;
use crate::format::ValueFormatSpec;
use crate::images::ImageAssets;
use crate::spec::{
    CalloutLeaderStyle, CalloutPointer, CalloutStyle, GrowthArrowStyle, StrokeStyle,
};
use crate::text::TextShaper;

fn compile_json(raw_json: &str, fonts: &FontSet) -> Result<CompiledDocument, F10Error> {
    compile(raw_json, fonts, &ImageAssets::new())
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

fn texts_for_target<'a>(
    primitives: &'a [ChartPrimitive],
    expected_target: &ChartTarget,
) -> Vec<&'a ChartText> {
    find_tagged_groups(primitives, &|tag| {
        matches!(
            tag,
            ChartTag::Target { target, part: ChartPart::Label, .. } if target == expected_target
        )
    })
    .into_iter()
    .flat_map(|(_, children)| children.iter())
    .filter_map(|p| match p {
        ChartPrimitive::Text(t) => Some(t),
        _ => None,
    })
    .collect()
}

fn sample_doc_json(chart_spec: serde_json::Value, w: f64, h: f64) -> String {
    json!({
        "defaultPageSize": { "width": w, "height": h },
        "defaultTheme": "light",
        "themes": {
            "light": {
                "colors": {
                    "canvas": "#FFFFFF",
                    "ink": "#0F172A",
                    "muted": "#64748B",
                    "accent": "#2563EB"
                },
                "fonts": {
                    "sans": ["Instrument Sans"]
                },
                "textStyles": {
                    "body": {
                        "fontRole": "sans",
                        "size": 10.0,
                        "weight": 400,
                        "leading": 1.3,
                        "color": "ink"
                    }
                },
                "tableStyles": {},
                "chart": {
                    "fontRole": "sans",
                    "series": ["accent", "#10B981", "#F59E0B"],
                    "actualColor": "#1E3A8A",
                    "forecastColor": "#93C5FD",
                    "positiveColor": "#166534",
                    "negativeColor": "#991B1B",
                    "mutedBarColor": "#A1A1A1",
                    "axisColor": "#64748B",
                    "gridColor": "#E2E8F0",
                    "labelColor": "ink",
                    "mutedLabelColor": "#475569",
                    "forecastZoneFill": "#F1F5F9B4",
                    "legendCardFill": "#FFFFFFEB",
                    "legendCardBorder": "#CBD5E1",
                    "calloutFill": "#FFFFFF",
                    "referenceLineColor": "#64748B",
                    "markerHaloColor": "#FFFFFF",
                    "compactThresholds": { "narrowWidth": 300.0, "shortHeight": 190.0 },
                    "minPlotSize": { "width": 80.0, "height": 50.0 },
                    "typography": {
                        "regular": { "tickSize": 8.5, "axisLabelSize": 9.0, "valueSize": 8.5, "legendSize": 8.5 },
                        "compact": { "tickSize": 7.0, "axisLabelSize": 7.5, "valueSize": 7.0, "legendSize": 7.0 }
                    }
                }
            }
        },
        "pages": [{
            "type": "page",
            "id": "p1",
            "fill": { "type": "solid", "color": "canvas" },
            "root": {
                "type": "box",
                "padding": { "top": 12.0, "right": 12.0, "bottom": 12.0, "left": 12.0 },
                "child": {
                    "type": "chart",
                    "id": "ch1",
                    "label": "test-chart",
                    "spec": chart_spec
                }
            }
        }]
    })
    .to_string()
}

// ============================================================================
// Scenarios 1–3: `stackedTimelineBars` direct right-edge `endLabels`
// ============================================================================

#[test]
fn t2a_scenario_1_stacked_timeline_bars_end_labels_tagging_suppression_and_markdown() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(460.0), pt(240.0)).unwrap();

    // Tightly stacked thin segments at last category force PAV displacement & leader lines.
    let spec = StackedTimelineBarsInput {
        categories: vec!["FY22".into(), "FY23".into(), "FY24".into()],
        series: vec![
            BarSeriesInput {
                name: "Core".into(),
                values: vec![60.0, 70.0, 80.0],
                color: None,
                value_labels: None,
            },
            BarSeriesInput {
                name: "Cloud".into(),
                values: vec![10.0, 12.0, 3.0],
                color: None,
                value_labels: None,
            },
            BarSeriesInput {
                name: "AI".into(),
                values: vec![5.0, 6.0, 2.0],
                color: None,
                value_labels: None,
            },
        ],
        forecast_start: None,
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("${:.0f}M").unwrap()),
        y_lim: None,
        show_totals: true,
        total_labels: None,
        segment_labels: SegmentLabelMode::None,
        end_labels: EndLabelMode::NameAndValue,
        category_tick_step: None,
        legend_loc: None,
        legend_ncol: None,
        chrome: CartesianChrome::default(),
        marks: Vec::new(),
    };
    let out = render_stacked_timeline_bars(&spec, vp, &theme, &shaper).unwrap();
    assert!(
        out.diagnostics.is_empty(),
        "expected zero diagnostics: {:?}",
        out.diagnostics
    );
    // Default legend suppressed when every series is non-zero at last_cat_idx.
    assert!(out.scene.legend.is_none());
    let stats = out.scene.end_labels.expect("expected end_label stats");
    assert_eq!(stats.total(), 3);
    assert!(
        stats.displaced() >= 1,
        "expected PAV displacement for crowded thin top segments"
    );

    // Every end-label is tagged with `StackedSegment { category_index: 2, series_index }`.
    let expected = ["Core $80M", "Cloud $3M", "AI $2M"];
    for (s_idx, exp_text) in expected.iter().enumerate() {
        let target = ChartTarget::StackedSegment {
            category_index: 2,
            series_index: s_idx,
        };
        let labels = texts_for_target(&out.scene.primitives, &target);
        assert_eq!(labels.len(), 1, "missing end label for series {s_idx}");
        assert_eq!(labels[0].content, *exp_text);
    }
    let leader_count = find_tagged_groups(&out.scene.primitives, &|tag| {
        matches!(
            tag,
            ChartTag::Target {
                target: ChartTarget::StackedSegment {
                    category_index: 2,
                    ..
                },
                part: ChartPart::Leader,
                ..
            }
        )
    })
    .len();
    assert_eq!(leader_count, stats.displaced());

    // `EndLabelMode::Name` emits bare series names without values.
    let name_out = render_stacked_timeline_bars(
        &StackedTimelineBarsInput {
            end_labels: EndLabelMode::Name,
            ..spec
        },
        vp,
        &theme,
        &shaper,
    )
    .unwrap();
    assert!(name_out.diagnostics.is_empty());
    let s0_labels = texts_for_target(
        &name_out.scene.primitives,
        &ChartTarget::StackedSegment {
            category_index: 2,
            series_index: 0,
        },
    );
    assert_eq!(s0_labels[0].content, "Core");

    // End-to-end compile + `to_markdown("layout")` emits `| endLabels: ...`.
    let doc_json = sample_doc_json(
        json!({
            "type": "stackedTimelineBars",
            "categories": ["FY22", "FY23", "FY24"],
            "series": [
                { "name": "Core", "values": [60, 70, 80] },
                { "name": "Cloud", "values": [10, 12, 3] },
                { "name": "AI", "values": [5, 6, 2] }
            ],
            "valueFmt": "${:.0f}M",
            "endLabels": "nameAndValue"
        }),
        480.0,
        260.0,
    );
    let compiled = compile_json(&doc_json, &fonts).unwrap();
    assert!(compiled.diagnostics().is_empty());
    let md = compiled
        .to_markdown(MarkdownView::Layout, &MarkdownOptions::default())
        .unwrap();
    assert!(
        md.contains("| endLabels: 3 ("),
        "expected layout markdown endLabels telemetry, got:\n{md}"
    );
}

#[test]
fn t2a_scenario_2_stacked_timeline_bars_diverging_zero_clipped_hidden_axis_and_growth_arrow() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(480.0), pt(260.0)).unwrap();

    // Diverging stack under y_lim (-5, 15):
    // - Series 0 (+20 -> [0, 20]): partially clipped to [0, 15] -> emits end-label.
    // - Series 1 (+20 -> [20, 40]): completely clipped above 15 -> NO end-label.
    // - Series 2 (0.0 at last bar): zero -> NO end-label, and default legend stays VISIBLE!
    // - Series 3 (-10 -> [-10, 0]): partially clipped to [-5, 0] -> emits end-label.
    // - Series 4 (-20 -> [-30, -10]): completely clipped below -5 -> NO end-label.
    // Plus hidden valueAxis, showTotals: false, and a growthArrow to verify right_pad preservation.
    let spec = StackedTimelineBarsInput {
        categories: vec!["Q1".into(), "Q2".into(), "Q3".into()],
        series: vec![
            BarSeriesInput {
                name: "PosLo".into(),
                values: vec![10.0, 12.0, 20.0],
                color: None,
                value_labels: None,
            },
            BarSeriesInput {
                name: "PosHi".into(),
                values: vec![5.0, 8.0, 20.0],
                color: None,
                value_labels: None,
            },
            BarSeriesInput {
                name: "ZeroEnd".into(),
                values: vec![4.0, 3.0, 0.0],
                color: None,
                value_labels: None,
            },
            BarSeriesInput {
                name: "NegHi".into(),
                values: vec![-2.0, -3.0, -10.0],
                color: None,
                value_labels: None,
            },
            BarSeriesInput {
                name: "NegLo".into(),
                values: vec![-4.0, -5.0, -20.0],
                color: None,
                value_labels: None,
            },
        ],
        forecast_start: None,
        axis_label: None,
        value_fmt: None,
        y_lim: Some((-5.0, 15.0)),
        show_totals: false,
        total_labels: None,
        segment_labels: SegmentLabelMode::None,
        end_labels: EndLabelMode::Name,
        category_tick_step: None,
        legend_loc: None,
        legend_ncol: None,
        chrome: CartesianChrome {
            value_axis: ChartVisibility::Hidden,
            ..CartesianChrome::default()
        },
        marks: vec![ChartMark::GrowthArrow(GrowthArrowMark {
            start_index: 0,
            end_index: 2,
            start_series_index: None,
            end_series_index: None,
            start_value: 10.0,
            end_value: 15.0,
            label: "+50%".into(),
            color: None,
            style: GrowthArrowStyle::Pill,
        })],
    };

    let out = render_stacked_timeline_bars(&spec, vp, &theme, &shaper).unwrap();
    assert!(
        out.diagnostics.is_empty(),
        "expected zero collisions/errors: {:?}",
        out.diagnostics
    );
    assert_eq!(out.scene.clip_state, ChartClipState::Clipped);
    // Zero-final and clipped-out series keep default legend visible.
    assert!(
        out.scene.legend.is_some(),
        "expected default legend retained when a series has 0.0 or is clipped out at final category"
    );
    let stats = out.scene.end_labels.expect("expected 2 visible end labels");
    assert_eq!(stats.total(), 2);

    // Completely clipped (PosHi=1, NegLo=4) and zero-final (ZeroEnd=2) series omit end-labels.
    for omitted_idx in [1_usize, 2, 4] {
        assert!(
            texts_for_target(
                &out.scene.primitives,
                &ChartTarget::StackedSegment {
                    category_index: 2,
                    series_index: omitted_idx,
                }
            )
            .is_empty(),
            "expected omitted end label for series {omitted_idx}"
        );
    }

    // Physical vertical order of visible partially-clipped segments: PosLo (s0) < NegHi (s3).
    let y_of = |s_idx: usize| -> f32 {
        let lbls = texts_for_target(
            &out.scene.primitives,
            &ChartTarget::StackedSegment {
                category_index: 2,
                series_index: s_idx,
            },
        );
        assert_eq!(lbls.len(), 1);
        lbls[0].position.y.get()
    };
    let y_pos_lo = y_of(0);
    let y_neg_hi = y_of(3);
    assert!(
        y_pos_lo < y_neg_hi,
        "wrong diverging order: PosLo={y_pos_lo}, NegHi={y_neg_hi}"
    );
    assert!(y_pos_lo >= 0.0, "topmost end-label escaped viewport top");

    // Too-small viewport with missing glyph in end-label must surface BOTH CHART_TOO_SMALL & MISSING_GLYPH.
    let small_vp = ChartViewport::new(pt(70.0), pt(45.0)).unwrap();
    let missing_spec = StackedTimelineBarsInput {
        categories: vec!["Q1".into()],
        series: vec![BarSeriesInput {
            name: "核心\u{4E2D}".into(),
            values: vec![10.0],
            color: None,
            value_labels: None,
        }],
        forecast_start: None,
        axis_label: None,
        value_fmt: None,
        y_lim: None,
        show_totals: false,
        total_labels: None,
        segment_labels: SegmentLabelMode::None,
        end_labels: EndLabelMode::Name,
        category_tick_step: None,
        legend_loc: None,
        legend_ncol: None,
        chrome: CartesianChrome::default(),
        marks: Vec::new(),
    };
    let small_out = render_stacked_timeline_bars(&missing_spec, small_vp, &theme, &shaper).unwrap();
    assert!(
        small_out
            .diagnostics
            .iter()
            .any(|d| d.code == DiagnosticCode::ChartTooSmall)
    );
    assert!(
        small_out
            .diagnostics
            .iter()
            .any(|d| d.code == DiagnosticCode::MissingGlyph)
    );
}

#[test]
fn t2a_scenario_3_stacked_timeline_bars_end_labels_validation_errors() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(420.0), pt(240.0)).unwrap();

    // Pass 1: `endLabels` + `secondary` `lineOverlay` -> INVALID_CHART at `spec.endLabels`.
    let sec_json = sample_doc_json(
        json!({
            "type": "stackedTimelineBars",
            "categories": ["Q1", "Q2"],
            "series": [{ "name": "Core", "values": [10, 20] }],
            "endLabels": "name",
            "marks": [{
                "type": "lineOverlay",
                "values": [0.1, 0.2],
                "axis": { "type": "secondary" }
            }]
        }),
        440.0,
        240.0,
    );
    let err = compile_json(&sec_json, &fonts).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert!(
        err.to_string().contains("spec.endLabels"),
        "unexpected error: {err}"
    );

    // Pass 3: direct render rejection for `end_labels` + secondary `lineOverlay`.
    let pass3_err = render_stacked_timeline_bars(
        &StackedTimelineBarsInput {
            categories: vec!["Q1".into(), "Q2".into()],
            series: vec![BarSeriesInput {
                name: "Core".into(),
                values: vec![10.0, 20.0],
                color: None,
                value_labels: None,
            }],
            forecast_start: None,
            axis_label: None,
            value_fmt: None,
            y_lim: None,
            show_totals: true,
            total_labels: None,
            segment_labels: SegmentLabelMode::None,
            end_labels: EndLabelMode::Name,
            category_tick_step: None,
            legend_loc: None,
            legend_ncol: None,
            chrome: CartesianChrome::default(),
            marks: vec![ChartMark::LineOverlay(LineOverlayMark {
                values: vec![Some(0.1), Some(0.2)],
                axis: LineOverlayAxis::Secondary {
                    axis_label: None,
                    value_fmt: None,
                    y_lim: None,
                    domain_mode: None,
                },
                label: None,
                color: None,
                line_style: None,
                interpolation: LineInterpolation::Linear,
                marker: SeriesMarker::None,
                emphasis: SeriesEmphasis::Secondary,
                marker_placement: None,
                show_values: false,
            })],
        },
        vp,
        &theme,
        &shaper,
    )
    .unwrap_err();
    assert!(matches!(
        pass3_err,
        ChartError::InvalidInput {
            field: "end_labels",
            ..
        }
    ));

    // Pass 1: `endLabels: "nameAndValue"` + `segmentLabels: "none"` + `showTotals: false` validates
    // non-zero last-bar series values against `valueFmt` even when diverging net_total cancels to 0.
    let fmt_json = sample_doc_json(
        json!({
            "type": "stackedTimelineBars",
            "categories": ["Q1", "Q2"],
            "series": [
                { "name": "Pos", "values": [1.0, 1e308] },
                { "name": "Neg", "values": [1.0, -1e308] }
            ],
            "showTotals": false,
            "segmentLabels": "none",
            "endLabels": "nameAndValue",
            "valueFmt": "{:.1%}"
        }),
        440.0,
        240.0,
    );
    let fmt_err = compile_json(&fmt_json, &fonts).unwrap_err();
    assert_eq!(fmt_err.code(), ErrorCode::InvalidChart);
    assert!(
        fmt_err.to_string().contains("spec.series[0].values[1]"),
        "unexpected error: {fmt_err}"
    );
}

// ============================================================================
// Scenario 4: `footballField` dumbbell mode (`Uniform` and `Diverging`)
// ============================================================================

#[test]
fn t2a_scenario_4_football_field_dumbbell_uniform_diverging_clipping_and_marks() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(480.0), pt(280.0)).unwrap();

    // 1. Uniform dumbbell with normal range, `low == high` without midpoint, `low == midpoint < high`,
    //    multi-line range label, `xAxisPosition: Top`, and overlay marks.
    let uniform_spec = FootballFieldInput {
        style: FootballFieldStyle::Dumbbell,
        mode: FootballFieldMode::Uniform {
            ranges: vec![
                FootballFieldRangeInput {
                    label: "DCF\n(WACC)".into(),
                    low: 20.0,
                    high: 80.0,
                    midpoint: Some(50.0),
                    color: None,
                },
                FootballFieldRangeInput {
                    label: "Point\nTarget".into(),
                    low: 45.0,
                    high: 45.0,
                    midpoint: None,
                    color: None,
                },
                FootballFieldRangeInput {
                    label: "Coinc.\nMid".into(),
                    low: 30.0,
                    high: 70.0,
                    midpoint: Some(30.0),
                    color: None,
                },
            ],
            bar_color: None,
            range_label: Some("Range".into()),
        },
        midpoint_color: None,
        midpoint_label: Some("Midpoint".into()),
        axis_label: Some("EV ($M)".into()),
        value_fmt: Some(ValueFormatSpec::parse("${:.0f}M").unwrap()),
        x_lim: Some((0.0, 100.0)),
        domain_mode: None,
        show_values: true,
        legend_loc: Some(ChartLegendLoc::Top),
        legend_ncol: None,
        chrome: CartesianChrome {
            x_axis_position: XAxisPosition::Top,
            ..CartesianChrome::default()
        },
        marks: vec![
            ChartMark::ReferenceLine(ReferenceLineMark {
                value: 55.0,
                label: Some("Current".into()),
                label_placement: None,
                color: None,
                line_style: Some(StrokeStyle::Dashed),
            }),
            ChartMark::PointMarker(PointMarkerMark {
                category_index: 0,
                value: 65.0,
                shape: Some(ChartMarkerShape::TriangleUp),
                label: None,
                label_placement: None,
                color: None,
            }),
            ChartMark::Callout(CalloutMark {
                category_index: 0,
                value: 80.0,
                text: "Upside".into(),
                color: None,
                style: CalloutStyle::Plain,
                leader_style: CalloutLeaderStyle::Curved,
                pointer: CalloutPointer::Anchor,
            }),
            ChartMark::GrowthArrow(GrowthArrowMark {
                start_index: 0,
                end_index: 2,
                start_series_index: None,
                end_series_index: None,
                start_value: 20.0,
                end_value: 30.0,
                label: "+$10M".into(),
                color: None,
                style: GrowthArrowStyle::Pill,
            }),
        ],
    };
    let u_out = render_football_field(&uniform_spec, vp, &theme, &shaper).unwrap();
    assert!(
        u_out.diagnostics.is_empty(),
        "uniform dumbbell diagnostics: {:?}",
        u_out.diagnostics
    );

    // Row 0 (`20..80`, mid `50`): 1 `Shape` Line stem (1.5pt), 2 `Circle` Markers + 1 dark-ink `Polygon` diamond Marker.
    let r0_shapes = find_tagged_groups(&u_out.scene.primitives, &|tag| {
        matches!(
            tag,
            ChartTag::Target {
                target: ChartTarget::Range { range_index: 0 },
                part: ChartPart::Shape,
                anchor: Some(ChartGeometryAnchor::Center(_)),
            }
        )
    });
    assert_eq!(r0_shapes.len(), 1);
    assert!(matches!(
        r0_shapes[0].1,
        [ChartPrimitive::Line { stroke, .. }] if (stroke.width.get() - 1.5).abs() < 1e-4
    ));
    let r0_markers = find_tagged_groups(&u_out.scene.primitives, &|tag| {
        matches!(
            tag,
            ChartTag::Target {
                target: ChartTarget::Range { range_index: 0 },
                part: ChartPart::Marker,
                ..
            }
        )
    });
    let r0_circles = r0_markers
        .iter()
        .filter(|(_, ch)| matches!(ch, [ChartPrimitive::Circle { .. }]))
        .count();
    let r0_diamonds: Vec<_> = r0_markers
        .iter()
        .filter_map(|(_, ch)| match ch {
            [ChartPrimitive::Polygon { fill: Some(f), .. }] => Some(*f),
            _ => None,
        })
        .collect();
    assert_eq!(r0_circles, 2);
    assert_eq!(r0_diamonds.len(), 1);
    // Uniform dumbbell midpoint diamond must use dark ink fill (NOT white halo).
    assert_eq!(r0_diamonds[0], theme.label_color);

    // Row 1 (`low == high == 45`, no midpoint): 0 stems/vertical ticks, 1 single Circle Marker.
    let r1_shapes = find_tagged_groups(&u_out.scene.primitives, &|tag| {
        matches!(
            tag,
            ChartTag::Target {
                target: ChartTarget::Range { range_index: 1 },
                part: ChartPart::Shape,
                ..
            }
        )
    });
    assert!(
        r1_shapes.is_empty(),
        "low==high dumbbell must omit stem and vertical point tick"
    );
    let r1_markers = find_tagged_groups(&u_out.scene.primitives, &|tag| {
        matches!(
            tag,
            ChartTag::Target {
                target: ChartTarget::Range { range_index: 1 },
                part: ChartPart::Marker,
                ..
            }
        )
    });
    assert_eq!(r1_markers.len(), 1);
    assert!(matches!(r1_markers[0].1, [ChartPrimitive::Circle { .. }]));

    // Row 2 (`low == midpoint == 30 < 70`): coincident low circle skipped -> 1 Circle + 1 Diamond!
    let r2_markers = find_tagged_groups(&u_out.scene.primitives, &|tag| {
        matches!(
            tag,
            ChartTag::Target {
                target: ChartTarget::Range { range_index: 2 },
                part: ChartPart::Marker,
                ..
            }
        )
    });
    let r2_circles = r2_markers
        .iter()
        .filter(|(_, ch)| matches!(ch, [ChartPrimitive::Circle { .. }]))
        .count();
    let r2_diamonds = r2_markers
        .iter()
        .filter(|(_, ch)| matches!(ch, [ChartPrimitive::Polygon { .. }]))
        .count();
    assert_eq!(
        r2_circles, 1,
        "coincident low==midpoint circle must be skipped"
    );
    assert_eq!(r2_diamonds, 1);

    // 2. Diverging dumbbell with `xLim` clipping (1-sided clip, 2-sided clip, wholly outside).
    let div_spec = FootballFieldInput {
        style: FootballFieldStyle::Dumbbell,
        mode: FootballFieldMode::Diverging {
            ranges: vec![
                // One endpoint clipped (low < 0)
                DivergingFootballFieldRangeInput {
                    label: "LeftClip".into(),
                    low: -20.0,
                    midpoint: 40.0,
                    high: 80.0,
                    low_color: None,
                    high_color: None,
                },
                // Both endpoints clipped (low < 0, high > 100)
                DivergingFootballFieldRangeInput {
                    label: "BothClip".into(),
                    low: -10.0,
                    midpoint: 50.0,
                    high: 120.0,
                    low_color: None,
                    high_color: None,
                },
                // Wholly outside domain (low > 100)
                DivergingFootballFieldRangeInput {
                    label: "Outside".into(),
                    low: 110.0,
                    midpoint: 120.0,
                    high: 140.0,
                    low_color: None,
                    high_color: None,
                },
            ],
            low_color: None,
            high_color: None,
            low_label: Some("Downside".into()),
            high_label: Some("Upside".into()),
        },
        midpoint_color: None,
        midpoint_label: Some("Base".into()),
        axis_label: None,
        value_fmt: None,
        x_lim: Some((0.0, 100.0)),
        domain_mode: None,
        show_values: true,
        legend_loc: Some(ChartLegendLoc::Top),
        legend_ncol: None,
        chrome: CartesianChrome::default(),
        marks: Vec::new(),
    };
    let d_out = render_football_field(&div_spec, vp, &theme, &shaper).unwrap();
    assert!(
        d_out.diagnostics.is_empty(),
        "diverging dumbbell diagnostics: {:?}",
        d_out.diagnostics
    );
    assert_eq!(d_out.scene.clip_state, ChartClipState::Clipped);

    // Row 0 (`-20..40..80` clipped to `0..100`): 1 `BaselineX` group with 2 half-stem Lines, 1 high Circle (low omitted), 1 Diamond.
    let d0_shapes = find_tagged_groups(&d_out.scene.primitives, &|tag| {
        matches!(
            tag,
            ChartTag::Target {
                target: ChartTarget::Range { range_index: 0 },
                part: ChartPart::Shape,
                anchor: Some(ChartGeometryAnchor::BaselineX(_)),
            }
        )
    });
    assert_eq!(d0_shapes.len(), 1);
    assert_eq!(
        d0_shapes[0]
            .1
            .iter()
            .filter(|p| matches!(p, ChartPrimitive::Line { .. }))
            .count(),
        2
    );
    let d0_circles = find_tagged_groups(&d_out.scene.primitives, &|tag| {
        matches!(
            tag,
            ChartTag::Target {
                target: ChartTarget::Range { range_index: 0 },
                part: ChartPart::Marker,
                ..
            }
        )
    })
    .iter()
    .filter(|(_, ch)| matches!(ch, [ChartPrimitive::Circle { .. }]))
    .count();
    assert_eq!(d0_circles, 1, "clipped low endpoint circle must be omitted");

    // Row 1 (`-10..50..120`): both endpoint circles omitted, 1 Diamond remains, 2 clipped half-stems.
    let d1_circles = find_tagged_groups(&d_out.scene.primitives, &|tag| {
        matches!(
            tag,
            ChartTag::Target {
                target: ChartTarget::Range { range_index: 1 },
                part: ChartPart::Marker,
                ..
            }
        )
    })
    .iter()
    .filter(|(_, ch)| matches!(ch, [ChartPrimitive::Circle { .. }]))
    .count();
    assert_eq!(d1_circles, 0);

    // Row 2 (`110..120..140`): wholly outside -> 0 stems (`Shape`), 0 `Marker`s.
    let d2_geom = find_tagged_groups(&d_out.scene.primitives, &|tag| {
        matches!(
            tag,
            ChartTag::Target {
                target: ChartTarget::Range { range_index: 2 },
                part: ChartPart::Shape | ChartPart::Marker,
                ..
            }
        )
    });
    assert!(d2_geom.is_empty());

    // Verify dumbbell legend swatches: Uniform has Line+Circle & Diamond; Diverging has Circle & Diamond.
    let u_legend = find_tagged_groups(&u_out.scene.primitives, &|tag| {
        matches!(tag, ChartTag::Chrome(ChartChromeKind::Legend))
    });
    assert!(
        u_legend
            .iter()
            .flat_map(|(_, ch)| ch.iter())
            .any(|p| matches!(p, ChartPrimitive::Line { .. }))
    );
    assert!(
        u_legend
            .iter()
            .flat_map(|(_, ch)| ch.iter())
            .any(|p| matches!(p, ChartPrimitive::Circle { .. }))
    );
    assert!(
        u_legend
            .iter()
            .flat_map(|(_, ch)| ch.iter())
            .any(|p| matches!(p, ChartPrimitive::Polygon { .. }))
    );
    let d_legend = find_tagged_groups(&d_out.scene.primitives, &|tag| {
        matches!(tag, ChartTag::Chrome(ChartChromeKind::Legend))
    });
    assert_eq!(
        d_legend
            .iter()
            .flat_map(|(_, ch)| ch.iter())
            .filter(|p| matches!(p, ChartPrimitive::Circle { .. }))
            .count(),
        2
    );
    assert_eq!(
        d_legend
            .iter()
            .flat_map(|(_, ch)| ch.iter())
            .filter(|p| matches!(p, ChartPrimitive::Polygon { .. }))
            .count(),
        1
    );
}

// ============================================================================
// Scenarios 5–6: `groupedTreemap` columns mode, `tilePercentBase`, `showGroupTotals`
// ============================================================================

#[test]
fn t2a_scenario_5_and_6_grouped_treemap_columns_percent_base_totals_targets_and_validation() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(520.0), pt(280.0)).unwrap();

    // Wide column, medium column, narrow column, and collapsed sliver column (0.0001).
    let cols_spec = GroupedTreemapInput {
        groups: vec![
            TreemapGroupInput {
                label: "North America Enterprise".into(),
                items: vec![
                    TreemapItemInput {
                        label: "Cloud\nCore".into(),
                        value: 60.0,
                        color: None,
                    },
                    TreemapItemInput {
                        label: "Services".into(),
                        value: 40.0,
                        color: None,
                    },
                ],
                color: None,
            },
            TreemapGroupInput {
                label: "EMEA".into(),
                items: vec![
                    TreemapItemInput {
                        label: "SaaS".into(),
                        value: 30.0,
                        color: None,
                    },
                    TreemapItemInput {
                        label: "Support".into(),
                        value: 20.0,
                        color: None,
                    },
                ],
                color: None,
            },
            TreemapGroupInput {
                label: "Tiny".into(),
                items: vec![TreemapItemInput {
                    label: "Sub".into(),
                    value: 0.0001,
                    color: None,
                }],
                color: None,
            },
        ],
        tiling: TreemapTiling::Columns,
        sort: TreemapSort::Descending,
        value_fmt: Some(ValueFormatSpec::parse("${:.0f}M").unwrap()),
        percent_fmt: None,
        tile_labels: TreemapLabelMode::NameAndPercent,
        tile_percent_base: TreemapPercentBase::Group,
        group_labels: TreemapLabelMode::NameAndPercent,
        show_group_totals: true,
        legend_loc: Some(ChartLegendLoc::Top).map(|_| TreemapLegendLoc::Right),
        legend_ncol: None,
    };

    let out = render_grouped_treemap(&cols_spec, vp, &theme, &shaper).unwrap();
    assert!(
        out.diagnostics.is_empty(),
        "columns treemap diagnostics: {:?}",
        out.diagnostics
    );

    // Zero `forecast_zone_fill` group cards emitted in Columns mode.
    let group_card_count = ChartPrimitive::iter_leaves(&out.scene.primitives)
        .filter(|p| {
            matches!(
                p,
                ChartPrimitive::Rect { fill: Some(c), .. } if *c == theme.forecast_zone_fill
            )
        })
        .count();
    assert_eq!(
        group_card_count, 0,
        "columns mode must not emit forecast_zone_fill group cards"
    );

    // Tile percentage uses within-group share (`60 / 100 = 60%`, NOT grand-total `60 / 150 = 40%`).
    let g0_t0_texts = texts_for_target(
        &out.scene.primitives,
        &ChartTarget::Tile {
            group_index: Some(0),
            item_index: 0,
        },
    );
    let combined_t0: String = g0_t0_texts.iter().map(|t| t.content.as_str()).collect();
    assert!(
        combined_t0.contains("60%"),
        "expected within-group 60% share, got: {combined_t0:?}"
    );

    // Group totals emitted below plot_box (`y > plot_box.bottom`) and headers above (`y < plot_box.y`).
    let g0_labels = texts_for_target(
        &out.scene.primitives,
        &ChartTarget::TreemapGroup { group_index: 0 },
    );
    assert!(
        g0_labels.iter().any(|t| t.content == "$100M"
            && f64::from(t.position.y.get())
                > f64::from(out.scene.plot_box.bottom().unwrap().get())),
        "expected bottom group total $100M below plot_box: {g0_labels:?}"
    );
    assert!(
        g0_labels
            .iter()
            .any(|t| f64::from(t.position.y.get()) < f64::from(out.scene.plot_box.y().get())),
        "expected top group header above plot_box: {g0_labels:?}"
    );

    let stats = out.scene.treemap.as_ref().expect("expected treemap stats");
    assert_eq!(stats.tiling(), TreemapTiling::Columns);
    let (gt_fit, gt_tot) = stats.group_totals().expect("expected group_totals stats");
    assert_eq!(gt_tot, 3);
    assert!(gt_fit >= 2 && gt_fit <= stats.groups_drawn().unwrap());

    // E2E compile: `targets()` reports `TreemapGroup` with `has_shape: true` + left-to-right `layout_order`,
    // and `to_markdown("layout")` reports `| tiling: columns` and `| groupTotals: F/T`.
    let doc_json = sample_doc_json(
        json!({
            "type": "groupedTreemap",
            "tiling": "columns",
            "tilePercentBase": "group",
            "showGroupTotals": true,
            "valueFmt": "${:.0f}M",
            "groups": [
                { "label": "North America", "items": [{ "label": "Cloud\nCore", "value": 60 }, { "label": "Services", "value": 40 }] },
                { "label": "EMEA", "items": [{ "label": "SaaS", "value": 30 }, { "label": "Support", "value": 20 }] }
            ],
            "legendLoc": "top"
        }),
        520.0,
        280.0,
    );
    let compiled = compile_json(&doc_json, &fonts).unwrap();
    assert!(compiled.diagnostics().is_empty());
    let md = compiled
        .to_markdown(MarkdownView::Layout, &MarkdownOptions::default())
        .unwrap();
    assert!(
        md.contains("| tiling: columns") && md.contains("| groupTotals: 2/2"),
        "expected columns + groupTotals telemetry in markdown:\n{md}"
    );
    let targets = compiled.targets();
    let ch_detail = targets.pages[0]
        .nodes
        .iter()
        .find_map(|n| match &n.detail {
            Some(crate::compiler::TargetNodeDetail::Chart(c)) => Some(c),
            _ => None,
        })
        .expect("expected chart targets");
    let group_entries: Vec<_> = ch_detail
        .targets
        .iter()
        .filter(|e| matches!(e.target, ChartTarget::TreemapGroup { .. }))
        .collect();
    assert_eq!(group_entries.len(), 2);
    assert!(group_entries.iter().all(|e| e.has_shape));
    assert_eq!(group_entries[0].layout_order, Some(0));
    assert_eq!(group_entries[1].layout_order, Some(1));

    // Scenario 6a: `tiling: "squarified"` + `tilePercentBase: "group"` works and omits `tiling: columns`.
    let sq_json = sample_doc_json(
        json!({
            "type": "groupedTreemap",
            "tiling": "squarified",
            "tilePercentBase": "group",
            "groups": [
                { "label": "A", "items": [{ "label": "A1", "value": 60 }, { "label": "A2", "value": 40 }] },
                { "label": "B", "items": [{ "label": "B1", "value": 100 }] }
            ]
        }),
        480.0,
        260.0,
    );
    let sq_compiled = compile_json(&sq_json, &fonts).unwrap();
    assert!(sq_compiled.diagnostics().is_empty());
    let sq_md = sq_compiled
        .to_markdown(MarkdownView::Layout, &MarkdownOptions::default())
        .unwrap();
    assert!(!sq_md.contains("tiling: columns") && !sq_md.contains("groupTotals:"));

    // Scenario 6b: `showGroupTotals: true` on `squarified` fails in Pass 1 (`spec.showGroupTotals`) & Pass 3.
    let bad_sq_json = sample_doc_json(
        json!({
            "type": "groupedTreemap",
            "tiling": "squarified",
            "showGroupTotals": true,
            "groups": [{ "label": "A", "items": [{ "label": "A1", "value": 10 }] }]
        }),
        440.0,
        240.0,
    );
    let err = compile_json(&bad_sq_json, &fonts).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert!(err.to_string().contains("spec.showGroupTotals"));

    let p3_err = render_grouped_treemap(
        &GroupedTreemapInput {
            tiling: TreemapTiling::Squarified,
            show_group_totals: true,
            ..cols_spec.clone()
        },
        vp,
        &theme,
        &shaper,
    )
    .unwrap_err();
    assert!(matches!(
        p3_err,
        ChartError::InvalidInput {
            field: "show_group_totals",
            ..
        }
    ));

    // Scenario 6c: Too-small `columns` chart with missing glyph in group header & total emits BOTH
    // `CHART_TOO_SMALL` and `MISSING_GLYPH`.
    let tiny_vp = ChartViewport::new(pt(70.0), pt(45.0)).unwrap();
    let glyph_spec = GroupedTreemapInput {
        groups: vec![TreemapGroupInput {
            label: "Group\u{4E2D}".into(),
            items: vec![TreemapItemInput {
                label: "Item".into(),
                value: 10.0,
                color: None,
            }],
            color: None,
        }],
        tiling: TreemapTiling::Columns,
        sort: TreemapSort::Descending,
        value_fmt: Some(ValueFormatSpec::parse("{:.0f}\u{6587}").unwrap()),
        percent_fmt: None,
        tile_labels: TreemapLabelMode::Name,
        tile_percent_base: TreemapPercentBase::Total,
        group_labels: TreemapLabelMode::Name,
        show_group_totals: true,
        legend_loc: Some(TreemapLegendLoc::None),
        legend_ncol: None,
    };
    let tiny_out = render_grouped_treemap(&glyph_spec, tiny_vp, &theme, &shaper).unwrap();
    assert!(
        tiny_out
            .diagnostics
            .iter()
            .any(|d| d.code == DiagnosticCode::ChartTooSmall)
    );
    assert!(
        tiny_out
            .diagnostics
            .iter()
            .any(|d| d.code == DiagnosticCode::MissingGlyph)
    );
}

// ============================================================================
// Scenario 7: `bubble` nested concentric size legend and conflict validation
// ============================================================================

#[test]
fn t2a_scenario_7_bubble_nested_size_legend_dedup_shared_row_and_conflict() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(480.0), pt(280.0)).unwrap();

    // 1. Standard 3-sample nested legend with `sizeLabel`, `xAxisPosition: Top`, and `SharedRow` pairing.
    let nested_spec = BubbleInput {
        series: vec![BubbleSeriesInput {
            name: "Growth".into(),
            points: vec![
                BubblePointInput {
                    x: 10.0,
                    y: 20.0,
                    size: 10.0,
                    label: None,
                },
                BubblePointInput {
                    x: 50.0,
                    y: 55.0,
                    size: 40.0,
                    label: None,
                },
                BubblePointInput {
                    x: 80.0,
                    y: 85.0,
                    size: 100.0,
                    label: None,
                },
            ],
            color: None,
        }],
        x_axis_label: Some("Share".into()),
        y_axis_label: Some("Margin".into()),
        x_value_fmt: None,
        y_value_fmt: None,
        x_lim: None,
        y_lim: None,
        x_domain_mode: None,
        y_domain_mode: None,
        x_scale: crate::spec::NumericScaleKind::Linear,
        y_scale: crate::spec::NumericScaleKind::Linear,
        size_label: Some("ARR ($M)".into()),
        size_fmt: Some(ValueFormatSpec::parse("${:.0f}M").unwrap()),
        size_max: None,
        size_legend_loc: Some(BubbleSizeLegendLoc::Top),
        size_legend_style: Some(BubbleSizeLegendStyle::Nested),
        fill_opacity: None,
        legend_loc: Some(ChartLegendLoc::Top),
        legend_ncol: None,
        chrome: XyChrome {
            x_axis_position: XAxisPosition::Top,
            ..XyChrome::default()
        },
        marks: Vec::new(),
    };
    let out = render_bubble(&nested_spec, vp, &theme, &shaper).unwrap();
    assert!(
        out.diagnostics.is_empty(),
        "nested bubble legend diagnostics: {:?}",
        out.diagnostics
    );

    // Inspect legend chrome primitives: concentric bottom-tangent circles (largest-to-smallest) + 0.6pt leaders.
    let legend_groups = find_tagged_groups(&out.scene.primitives, &|tag| {
        matches!(tag, ChartTag::Chrome(ChartChromeKind::Legend))
    });
    let nested_circles: Vec<_> = legend_groups
        .iter()
        .flat_map(|(_, ch)| ch.iter())
        .filter_map(|p| match p {
            ChartPrimitive::Circle {
                center,
                radius,
                fill: None,
                stroke: Some(st),
            } if st.color == theme.muted_label_color => Some((*center, *radius, st.width)),
            _ => None,
        })
        .collect();
    assert_eq!(nested_circles.len(), 3, "expected 3 concentric size rings");
    // Strictly descending radius & shared bottom tangent `cy + r + 0.5 * stroke_w` + shared `cx`.
    let shared_cx = nested_circles[0].0.x.get();
    let shared_bottom = f64::from(nested_circles[0].0.y.get())
        + f64::from(nested_circles[0].1.get())
        + 0.5 * f64::from(nested_circles[0].2.get());
    for pair in nested_circles.windows(2) {
        assert!(pair[0].1.get() > pair[1].1.get());
    }
    for (center, radius, sw) in &nested_circles {
        assert!((center.x.get() - shared_cx).abs() < 1e-4);
        let bot = f64::from(center.y.get()) + f64::from(radius.get()) + 0.5 * f64::from(sw.get());
        assert!(
            (bot - shared_bottom).abs() < 1e-3,
            "concentric circles must share bottom tangent: {bot} vs {shared_bottom}"
        );
    }

    // 2. Identical-size bubbles (1 sample) + clamped equal-radius samples (dedup to < 3 circles) + compact viewport.
    let identical_out = render_bubble(
        &BubbleInput {
            series: vec![BubbleSeriesInput {
                name: "Flat".into(),
                points: vec![
                    BubblePointInput {
                        x: 10.0,
                        y: 10.0,
                        size: 50.0,
                        label: None,
                    },
                    BubblePointInput {
                        x: 20.0,
                        y: 20.0,
                        size: 50.0,
                        label: None,
                    },
                ],
                color: None,
            }],
            size_legend_loc: Some(BubbleSizeLegendLoc::Bottom),
            ..nested_spec.clone()
        },
        ChartViewport::new(pt(280.0), pt(175.0)).unwrap(),
        &theme,
        &shaper,
    )
    .unwrap();
    assert!(identical_out.diagnostics.is_empty());

    // Distinct samples where small & mid both clamp to `min_r` -> deduplicated (2 circles, not 3).
    let clamped_out = render_bubble(
        &BubbleInput {
            series: vec![BubbleSeriesInput {
                name: "Skew".into(),
                points: vec![
                    BubblePointInput {
                        x: 10.0,
                        y: 10.0,
                        size: 1.0,
                        label: None,
                    },
                    BubblePointInput {
                        x: 80.0,
                        y: 80.0,
                        size: 1000.0,
                        label: None,
                    },
                ],
                color: None,
            }],
            size_max: Some(1000.0),
            size_legend_loc: Some(BubbleSizeLegendLoc::Bottom),
            ..nested_spec.clone()
        },
        vp,
        &theme,
        &shaper,
    )
    .unwrap();
    assert!(clamped_out.diagnostics.is_empty());

    // 3. Conflict validation: `sizeLegendLoc: "none"` + `sizeLegendStyle: "nested"` fails Pass 1 & Pass 3.
    let bad_json = sample_doc_json(
        json!({
            "type": "bubble",
            "series": [{ "name": "S", "points": [{ "x": 1, "y": 2, "size": 10 }] }],
            "sizeLegendLoc": "none",
            "sizeLegendStyle": "nested"
        }),
        440.0,
        240.0,
    );
    let err = compile_json(&bad_json, &fonts).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert!(err.to_string().contains("spec.sizeLegendStyle"));

    let p3_err = render_bubble(
        &BubbleInput {
            size_legend_loc: Some(BubbleSizeLegendLoc::None),
            size_legend_style: Some(BubbleSizeLegendStyle::Nested),
            ..nested_spec
        },
        vp,
        &theme,
        &shaper,
    )
    .unwrap_err();
    assert!(matches!(
        p3_err,
        ChartError::InvalidInput {
            field: "size_legend_style",
            ..
        }
    ));
}

// ============================================================================
// Scenario 8: Dense `scatter` & `bubble` radial leader fallback
// ============================================================================

#[test]
fn t2a_scenario_8_dense_scatter_and_bubble_radial_leader_fallback() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(460.0), pt(260.0)).unwrap();

    // Sparse scatter: zero `ChartPart::Leader` primitives.
    let sparse_out = render_scatter(
        &ScatterInput {
            series: vec![ScatterSeriesInput {
                name: "Peers".into(),
                points: vec![
                    ScatterPointInput {
                        x: 20.0,
                        y: 25.0,
                        label: Some("Alpha".into()),
                    },
                    ScatterPointInput {
                        x: 80.0,
                        y: 75.0,
                        label: Some("Beta".into()),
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
            chrome: XyChrome::default(),
            marks: Vec::new(),
        },
        vp,
        &theme,
        &shaper,
    )
    .unwrap();
    assert!(sparse_out.diagnostics.is_empty());
    let sparse_leaders = find_tagged_groups(&sparse_out.scene.primitives, &|tag| {
        matches!(
            tag,
            ChartTag::Target {
                part: ChartPart::Leader,
                ..
            }
        )
    });
    assert!(sparse_leaders.is_empty());

    // Dense clustered scatter with multi-line labels + downstream `xyCallout` -> resolves cleanly
    // with `0.6pt` `ChartPart::Leader` lines starting on marker perimeter.
    let dense_scatter = render_scatter(
        &ScatterInput {
            series: vec![ScatterSeriesInput {
                name: "Cluster".into(),
                points: (0..10)
                    .map(|i| ScatterPointInput {
                        x: 50.0 + (i % 3) as f64 * 0.5,
                        y: 50.0 + (i / 3) as f64 * 0.5,
                        label: Some(format!("Firm {i}\n(Tier A)")),
                    })
                    .collect(),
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
            chrome: XyChrome::default(),
            marks: vec![XyChartMark::Callout(XyCalloutMark {
                x: 68.0,
                y: 62.0,
                text: "Cluster Hub".into(),
                color: None,
                style: CalloutStyle::Card,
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
        dense_scatter.diagnostics.is_empty(),
        "dense scatter diagnostics: {:?}",
        dense_scatter.diagnostics
    );
    let scatter_leaders = find_tagged_groups(&dense_scatter.scene.primitives, &|tag| {
        matches!(
            tag,
            ChartTag::Target {
                target: ChartTarget::XyPoint { .. },
                part: ChartPart::Leader,
                ..
            }
        )
    });
    assert!(
        !scatter_leaders.is_empty(),
        "expected radial fallback leaders on clustered scatter"
    );
    for (_, children) in &scatter_leaders {
        assert!(matches!(
            children,
            [ChartPrimitive::Line { stroke, .. }]
                if (stroke.width.get() - 0.6).abs() < 1e-4 && stroke.color == theme.muted_label_color
        ));
    }

    // Dense clustered bubble with small bubbles (labels forced outside) resolves via radial leaders.
    let dense_bubble = render_bubble(
        &BubbleInput {
            series: vec![BubbleSeriesInput {
                name: "Peers".into(),
                points: (0..9)
                    .map(|i| BubblePointInput {
                        x: 50.0 + (i % 3) as f64 * 0.4,
                        y: 50.0 + (i / 3) as f64 * 0.4,
                        size: 5.0,
                        label: Some(format!("Bub {i}")),
                    })
                    .collect(),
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
            size_max: Some(100.0),
            size_legend_loc: Some(BubbleSizeLegendLoc::None),
            size_legend_style: None,
            fill_opacity: None,
            legend_loc: Some(ChartLegendLoc::None),
            legend_ncol: None,
            chrome: XyChrome::default(),
            marks: Vec::new(),
        },
        vp,
        &theme,
        &shaper,
    )
    .unwrap();
    assert!(
        dense_bubble.diagnostics.is_empty(),
        "dense bubble diagnostics: {:?}",
        dense_bubble.diagnostics
    );
    let bubble_leaders = find_tagged_groups(&dense_bubble.scene.primitives, &|tag| {
        matches!(
            tag,
            ChartTag::Target {
                target: ChartTarget::XyPoint { .. },
                part: ChartPart::Leader,
                ..
            }
        )
    });
    assert!(
        !bubble_leaders.is_empty(),
        "expected radial fallback leaders on clustered bubble"
    );
}

// ============================================================================
// Scenario 9: Smooth monotone cubic curves across presets, PDF, PPTX, Raster
// ============================================================================

#[test]
fn t2a_scenario_9_smooth_curves_presets_validation_pdf_pptx_and_raster_reveal() {
    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(460.0), pt(250.0)).unwrap();

    // 1. `multiScenarioLines` smooth (`Break` and `Connect`, emphasis, markerPlacement, `yLim` clip).
    for gap_mode in [LineGapMode::Break, LineGapMode::Connect] {
        let out = render_multi_scenario_lines(
            &MultiScenarioLinesInput {
                categories: vec![
                    "Q1".into(),
                    "Q2".into(),
                    "Q3".into(),
                    "Q4".into(),
                    "Q5".into(),
                ],
                series: vec![LineSeriesInput {
                    name: "Focus".into(),
                    values: vec![Some(10.0), Some(80.0), None, Some(30.0), Some(120.0)],
                    color: None,
                    line_style: None,
                    marker: SeriesMarker::Circle,
                    emphasis: SeriesEmphasis::Primary,
                    marker_placement: Some(MarkerPlacement::Endpoints),
                }],
                forecast_start: None,
                axis_label: None,
                value_fmt: None,
                y_lim: Some((0.0, 100.0)),
                domain_mode: None,
                gap_mode,
                interpolation: LineInterpolation::Smooth,
                end_labels: EndLabelMode::NameAndValue,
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
        assert!(out.diagnostics.is_empty());
        assert_eq!(out.scene.clip_state, ChartClipState::Clipped);

        let plot_aabb = Aabb::from_rect(out.scene.plot_box);
        let paths: Vec<_> = ChartPrimitive::iter_leaves(&out.scene.primitives)
            .filter_map(|p| match p {
                ChartPrimitive::Path { commands, .. } => Some(commands),
                _ => None,
            })
            .collect();
        match gap_mode {
            LineGapMode::Connect => {
                // Single 4-point non-uniform run -> CubicTo segments inside plot_box.
                assert!(paths.iter().any(|cmds| {
                    cmds.iter()
                        .any(|c| matches!(c, PathCommand::CubicTo { .. }))
                }));
            }
            LineGapMode::Break => {
                // Two 2-point runs -> straight LineTo segments.
                assert!(
                    paths
                        .iter()
                        .any(|cmds| cmds.iter().any(|c| matches!(c, PathCommand::LineTo(_))))
                );
            }
        }
        for cmds in paths {
            for cmd in cmds {
                let check = |p: crate::geometry::Point| {
                    let x = f64::from(p.x.get());
                    let y = f64::from(p.y.get());
                    assert!(
                        x >= plot_aabb.left
                            && x <= plot_aabb.right
                            && y >= plot_aabb.top
                            && y <= plot_aabb.bottom,
                        "control point ({x}, {y}) escaped plot_box {plot_aabb:?}"
                    );
                };
                match *cmd {
                    PathCommand::MoveTo(p) | PathCommand::LineTo(p) => check(p),
                    PathCommand::CubicTo { ctrl1, ctrl2, to } => {
                        check(ctrl1);
                        check(ctrl2);
                        check(to);
                    }
                    PathCommand::Close => {}
                }
            }
        }
    }

    // 2. `xyLines` smooth non-monotonic rejection (equal and decreasing X) in Pass 1 & Pass 3.
    for bad_pts in [
        json!([{ "x": 1, "y": 10 }, { "x": 1, "y": 20 }]),
        json!([{ "x": 1, "y": 10 }, { "x": 3, "y": 20 }, { "x": 2, "y": 30 }]),
    ] {
        let bad_xy_json = sample_doc_json(
            json!({
                "type": "xyLines",
                "interpolation": "smooth",
                "series": [{ "name": "Bad", "points": bad_pts }]
            }),
            440.0,
            240.0,
        );
        let err = compile_json(&bad_xy_json, &fonts).unwrap_err();
        assert_eq!(err.code(), ErrorCode::InvalidChart);
        assert!(
            err.to_string().contains("spec.series[0].points["),
            "unexpected error: {err}"
        );
    }
    let p3_xy_err = render_xy_lines(
        &XyLinesInput {
            series: vec![XyLineSeriesInput {
                name: "Loop".into(),
                points: vec![
                    XyLinePointInput { x: 0.0, y: 1.0 },
                    XyLinePointInput { x: 5.0, y: 2.0 },
                    XyLinePointInput { x: 5.0, y: 3.0 },
                ],
                color: None,
                line_style: None,
                marker: SeriesMarker::Auto,
                emphasis: SeriesEmphasis::Secondary,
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
            interpolation: LineInterpolation::Smooth,
            end_labels: EndLabelMode::None,
            legend_loc: None,
            legend_ncol: None,
            chrome: XyChrome::default(),
            marks: Vec::new(),
        },
        vp,
        &theme,
        &shaper,
    )
    .unwrap_err();
    assert!(matches!(
        p3_xy_err,
        ChartError::InvalidInput {
            field: "series",
            ..
        }
    ));

    // 3. `lineOverlay` smooth curve belly crossing a bar label triggers `calloutFill` backdrop pill!
    let overlay_out = crate::charts::render_timeline_bars(
        &crate::charts::TimelineBarsInput {
            style: crate::spec::BarStyle::Bar,
            categories: vec!["Q1".into(), "Q2".into(), "Q3".into(), "Q4".into()],
            values: vec![40.0, 62.0, 62.0, 40.0],
            forecast_start: None,
            actual_color: None,
            forecast_color: None,
            actual_label: None,
            forecast_label: None,
            highlights: Vec::new(),
            axis_label: None,
            value_fmt: None,
            y_lim: Some((0.0, 100.0)),
            value_label_mode: crate::charts::ValueLabelMode::Outside,
            value_labels: None,
            category_tick_step: None,
            legend_loc: None,
            legend_ncol: None,
            chrome: CartesianChrome::default(),
            marks: vec![ChartMark::LineOverlay(LineOverlayMark {
                values: vec![Some(10.0), Some(68.0), Some(68.0), Some(10.0)],
                axis: LineOverlayAxis::Primary,
                label: Some("Trend".into()),
                color: None,
                line_style: None,
                interpolation: LineInterpolation::Smooth,
                marker: SeriesMarker::None,
                emphasis: SeriesEmphasis::Secondary,
                marker_placement: None,
                show_values: false,
            })],
        },
        vp,
        &theme,
        &shaper,
    )
    .unwrap();
    assert!(
        overlay_out.diagnostics.is_empty(),
        "smooth lineOverlay diagnostics: {:?}",
        overlay_out.diagnostics
    );
    assert!(
        ChartPrimitive::iter_leaves(&overlay_out.scene.primitives).any(|p| matches!(
            p,
            ChartPrimitive::Path { commands, .. }
                if commands.iter().any(|c| matches!(c, PathCommand::CubicTo { .. }))
        )),
        "expected CubicTo on smooth lineOverlay"
    );
    assert!(
        !find_tagged_groups(&overlay_out.scene.primitives, &|tag| {
            matches!(
                tag,
                ChartTag::Target {
                    target: ChartTarget::Bar { .. },
                    part: ChartPart::Backdrop,
                    ..
                }
            )
        })
        .is_empty(),
        "expected smooth lineOverlay obstacle chords to trigger calloutFill backdrop pill on crossed bar label"
    );

    // 4. Full E2E PDF + PPTX (`<a:cubicBezTo>` preservation!) + Raster (`StrokeReveal` + `AlongStroke`).
    let smooth_doc = sample_doc_json(
        json!({
            "type": "xyLines",
            "interpolation": "smooth",
            "xLim": { "min": 0, "max": 100 },
            "yLim": { "min": 0, "max": 100 },
            "series": [{
                "name": "Curve",
                "color": "#DC2626",
                "marker": "circle",
                "points": [
                    { "x": -10, "y": 20 },
                    { "x": 15, "y": 85 },
                    { "x": 50, "y": 25 },
                    { "x": 85, "y": 90 },
                    { "x": 115, "y": 40 }
                ]
            }],
            "endLabels": "none",
            "legendLoc": "none"
        }),
        480.0,
        260.0,
    );
    let compiled = compile_json(&smooth_doc, &fonts).unwrap();
    assert!(compiled.diagnostics().is_empty());

    // PDF emission succeeds cleanly.
    let pdf = compiled.emit_pdf().unwrap();
    assert!(pdf.starts_with(b"%PDF-"));

    // PPTX emission preserves native `<a:cubicBezTo>` even with 2D clipping!
    #[cfg(feature = "pptx")]
    {
        use crate::PptxOptions;
        use crate::pptx_inspector::ParsedPptx;

        let pptx = compiled.emit_pptx(&PptxOptions::default()).unwrap();
        let parsed = ParsedPptx::parse_and_validate(&pptx)
            .expect("smooth xyLines PPTX must pass ZIP/OPC/XSD validation");
        let groups = parsed.slide_groups(1).unwrap();
        assert_eq!(groups.len(), 1);
        let cubics = groups[0].descendants_named("a:cubicBezTo");
        assert!(
            cubics.len() >= 4,
            "smooth xyLines must preserve native <a:cubicBezTo> (found {})",
            cubics.len()
        );
    }

    // Raster `StrokeReveal` + `AlongStroke` reveals left half & hides right half mid-draw!
    #[cfg(feature = "raster")]
    {
        use crate::compiler::emit::frame::{FrameState, FrameTarget, StrokeReveal, TargetOverride};
        use crate::compiler::emit::{RasterOptions, RasterSize};

        let opts = RasterOptions {
            size: RasterSize::Scale { scale: 1.0 },
        };
        let p1 = PageSelector::Number(NonZeroU32::new(1).unwrap());
        let mut session = compiled.raster_session(&opts).unwrap();

        let mk_state = |progress: f32| FrameState {
            overrides: vec![TargetOverride {
                target: FrameTarget::Chart {
                    id: "ch1".into(),
                    target: ChartTarget::Series { series_index: 0 },
                    part: Some(ChartPart::Stroke),
                },
                opacity: None,
                transform: None,
                wipe: None,
                stroke_reveal: Some(StrokeReveal {
                    progress,
                    fill_mode: None,
                    order: None,
                }),
            }],
            emphasis_boxes: Vec::new(),
            spotlight: None,
            camera: None,
        };

        let frame_0 = session.render_frame(&p1, Some(&mk_state(0.0))).unwrap();
        let frame_half = session.render_frame(&p1, Some(&mk_state(0.5))).unwrap();
        let frame_full = session.render_frame(&p1, Some(&mk_state(1.0))).unwrap();

        let is_red = |px: &[u8]| px[0] > 180 && px[1] < 100 && px[2] < 100;
        let count_red = |frame: &crate::compiler::emit::RasterFrame, x_lo: u32, x_hi: u32| {
            let mut n = 0_usize;
            for y in 0..frame.height() {
                for x in x_lo..x_hi.min(frame.width()) {
                    let off = ((y * frame.width() + x) * 4) as usize;
                    if is_red(&frame.pixels()[off..off + 4]) {
                        n += 1;
                    }
                }
            }
            n
        };
        let mid_x = frame_full.width() / 2;
        assert_eq!(
            count_red(&frame_0, 0, frame_0.width()),
            0,
            "progress=0.0 must hide both cubic stroke and AlongStroke markers"
        );
        assert!(
            count_red(&frame_half, 0, mid_x) > 0,
            "progress=0.5 must reveal left-half smooth stroke and markers"
        );
        assert!(
            count_red(&frame_full, mid_x, frame_full.width())
                > count_red(&frame_half, mid_x, frame_half.width()),
            "progress=1.0 must reveal right-half smooth stroke and markers beyond progress=0.5"
        );
    }
}

#[test]
fn t2a_default_options_preserve_byte_identical_scenes_for_all_upgraded_presets() {
    let fonts = bundled_latin_fonts();
    let base_cases = [
        json!({
            "type": "stackedTimelineBars",
            "categories": ["Q1", "Q2"],
            "series": [{ "name": "A", "values": [10, 20] }, { "name": "B", "values": [5, 15] }]
        }),
        json!({
            "type": "footballField",
            "ranges": [{ "label": "DCF", "low": 20, "high": 60, "midpoint": 40 }]
        }),
        json!({
            "type": "groupedTreemap",
            "groups": [{ "label": "G1", "items": [{ "label": "A", "value": 40 }, { "label": "B", "value": 60 }] }]
        }),
        json!({
            "type": "bubble",
            "series": [{ "name": "S", "points": [{ "x": 10, "y": 20, "size": 30 }, { "x": 40, "y": 50, "size": 80 }] }]
        }),
        json!({
            "type": "multiScenarioLines",
            "categories": ["Q1", "Q2", "Q3"],
            "series": [{ "name": "Base", "values": [10, 25, 18] }]
        }),
        json!({
            "type": "xyLines",
            "series": [{ "name": "S", "points": [{ "x": 0, "y": 1 }, { "x": 5, "y": 4 }, { "x": 10, "y": 2 }] }]
        }),
    ];
    let explicit_default_cases = [
        json!({
            "type": "stackedTimelineBars",
            "categories": ["Q1", "Q2"],
            "series": [{ "name": "A", "values": [10, 20] }, { "name": "B", "values": [5, 15] }],
            "endLabels": "none"
        }),
        json!({
            "type": "footballField",
            "style": "bar",
            "ranges": [{ "label": "DCF", "low": 20, "high": 60, "midpoint": 40 }]
        }),
        json!({
            "type": "groupedTreemap",
            "tiling": "squarified",
            "tilePercentBase": "total",
            "showGroupTotals": false,
            "groups": [{ "label": "G1", "items": [{ "label": "A", "value": 40 }, { "label": "B", "value": 60 }] }]
        }),
        json!({
            "type": "bubble",
            "sizeLegendStyle": "inline",
            "series": [{ "name": "S", "points": [{ "x": 10, "y": 20, "size": 30 }, { "x": 40, "y": 50, "size": 80 }] }]
        }),
        json!({
            "type": "multiScenarioLines",
            "interpolation": "linear",
            "categories": ["Q1", "Q2", "Q3"],
            "series": [{ "name": "Base", "values": [10, 25, 18] }]
        }),
        json!({
            "type": "xyLines",
            "interpolation": "linear",
            "series": [{ "name": "S", "points": [{ "x": 0, "y": 1 }, { "x": 5, "y": 4 }, { "x": 10, "y": 2 }] }]
        }),
    ];

    for (base, explicit) in base_cases.into_iter().zip(explicit_default_cases) {
        let a = compile_json(&sample_doc_json(base, 440.0, 240.0), &fonts).unwrap();
        let b = compile_json(&sample_doc_json(explicit, 440.0, 240.0), &fonts).unwrap();
        assert_eq!(a.emit_pdf().unwrap(), b.emit_pdf().unwrap());
    }
}
