use super::super::{bundled_latin_fonts, pt, sample_theme};
use crate::charts::{ChartMark, ChartViewport, TimelineBarsInput, render_timeline_bars};
use crate::diagnostic::DiagnosticCode;
use crate::text::TextShaper;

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
        style: crate::spec::BarStyle::Bar,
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
        value_label_mode: crate::charts::ValueLabelMode::None,
        value_labels: None,
        category_tick_step: None,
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
        chrome: crate::charts::CartesianChrome::default(),
        highlights: Vec::new(),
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
fn scenario_6a_categorical_callout_leader_or_anchor_collision_blocks_pdf_emission() {
    use crate::charts::{
        CalloutMark, ChartLegendLoc, EndLabelMode, LineGapMode, LineSeriesInput,
        MultiScenarioLinesInput, ReferenceLineMark, SeriesMarker, render_multi_scenario_lines,
    };
    use crate::diagnostic::Severity;
    use crate::error::ErrorCode;
    use crate::images::ImageAssets;
    use serde_json::json;

    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(420.0), pt(220.0)).unwrap();

    // 1. Anchor inside UpperLeft corner legend card -> anchor dot hits legend card across every
    // direction/tier -> emits CHART_LABEL_COLLISION reporting leader/anchor overlap.
    let anchor_in_legend = MultiScenarioLinesInput {
        interpolation: crate::spec::LineInterpolation::Linear,
        categories: ["Q1", "Q2", "Q3", "Q4"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        series: vec![
            LineSeriesInput {
                name: "Primary Revenue Series".to_owned(),
                values: vec![Some(10.0), Some(15.0), Some(20.0), Some(25.0)],
                color: None,
                line_style: None,
                marker: SeriesMarker::Circle,
                emphasis: crate::spec::SeriesEmphasis::Secondary,
                marker_placement: None,
            },
            LineSeriesInput {
                name: "Secondary Margin Series".to_owned(),
                values: vec![Some(8.0), Some(12.0), Some(14.0), Some(18.0)],
                color: None,
                line_style: None,
                marker: SeriesMarker::Square,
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
        end_labels: EndLabelMode::None,
        category_tick_step: None,
        legend_loc: Some(ChartLegendLoc::UpperLeft),
        legend_ncol: Some(std::num::NonZeroUsize::new(1).unwrap()),
        marks: vec![ChartMark::Callout(CalloutMark {
            category_index: 0,
            value: 92.0,
            text: "Note".to_owned(),
            color: None,
            style: crate::spec::CalloutStyle::Card,
            leader_style: crate::spec::CalloutLeaderStyle::Straight,
            pointer: crate::spec::CalloutPointer::None,
        })],
        chrome: crate::charts::CartesianChrome::default(),
    };
    let out_legend = render_multi_scenario_lines(&anchor_in_legend, vp, &theme, &shaper).unwrap();
    let diag_legend = out_legend
        .diagnostics
        .iter()
        .find(|d| d.code == DiagnosticCode::ChartLabelCollision && d.severity == Severity::Error)
        .expect("expected CHART_LABEL_COLLISION when callout anchor sits on corner legend card");
    assert!(
        diag_legend
            .message
            .contains("1 callout with leader or anchor overlapping labels"),
        "expected singular leader/anchor overlap reason, got `{}`",
        diag_legend.message
    );

    // 2. Untrimmed near-anchor (< 6.3pt) hard-obstacle ray crossing: place a wide referenceLine
    // inline label just above AND just below a callout anchor in a narrow vertical band so every
    // direction's ray intersects a hard label inside the untrimmed zone (even when the anchor dot
    // itself is clear of the labels, or intersects via short rays).
    let enclosed_msl = MultiScenarioLinesInput {
        interpolation: crate::spec::LineInterpolation::Linear,
        categories: ["Q1", "Q2", "Q3"].into_iter().map(str::to_owned).collect(),
        series: vec![LineSeriesInput {
            name: "S".to_owned(),
            values: vec![Some(10.0), Some(10.0), Some(10.0)],
            color: None,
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
            ChartMark::ReferenceLine(ReferenceLineMark {
                value: 52.0,
                label: Some("WIDE UPPER HARD REFERENCE BARRIER LABEL TEXT".to_owned()),
                label_placement: None,
                color: None,
                line_style: None,
            }),
            ChartMark::ReferenceLine(ReferenceLineMark {
                value: 44.0,
                label: Some("WIDE LOWER HARD REFERENCE BARRIER LABEL TEXT".to_owned()),
                label_placement: None,
                color: None,
                line_style: None,
            }),
            ChartMark::Callout(CalloutMark {
                category_index: 1,
                value: 52.0,
                text: "Pin".to_owned(),
                color: None,
                style: crate::spec::CalloutStyle::Card,
                leader_style: crate::spec::CalloutLeaderStyle::Straight,
                pointer: crate::spec::CalloutPointer::None,
            }),
        ],
        chrome: crate::charts::CartesianChrome::default(),
    };
    let out_enclosed = render_multi_scenario_lines(
        &enclosed_msl,
        ChartViewport::new(pt(240.0), pt(160.0)).unwrap(),
        &theme,
        &shaper,
    )
    .unwrap();
    let diag_enclosed = out_enclosed
        .diagnostics
        .iter()
        .find(|d| d.code == DiagnosticCode::ChartLabelCollision && d.severity == Severity::Error)
        .expect("expected CHART_LABEL_COLLISION for untrimmed near-anchor leader/anchor overlap");
    assert!(
        diag_enclosed
            .message
            .contains("with leader or anchor overlapping labels"),
        "expected leader/anchor overlap reason, got `{}`",
        diag_enclosed.message
    );

    // 3. Full `compile()` + `emit_pdf()` blocks with `ErrorCode::EmitBlocked` on unresolved
    // callout leader/anchor collision.
    let doc_json = json!({
        "defaultPageSize": { "width": 460.0, "height": 260.0 },
        "themes": {
            "light": {
                "colors": { "bg": "#ffffff", "ink": "#111827", "accent": "#2563eb" },
                "fonts": { "sans": ["Instrument Sans"] },
                "textStyles": {},
                "tableStyles": {},
                "chart": {
                    "fontRole": "sans",
                    "series": ["accent", "#10b981"],
                    "actualColor": "accent",
                    "forecastColor": "#93c5fd",
                    "positiveColor": "#166534",
                    "negativeColor": "#991b1b",
                    "mutedBarColor": "#a1a1a1",
                    "axisColor": "ink",
                    "gridColor": "#cbd5e1",
                    "labelColor": "ink",
                    "mutedLabelColor": "#64748b",
                    "forecastZoneFill": "#f1f5f9",
                    "legendCardFill": "bg",
                    "legendCardBorder": "#cbd5e1",
                    "calloutFill": "bg",
                    "referenceLineColor": "#64748b",
                    "markerHaloColor": "bg",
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
            "root": {
                "type": "chart",
                "spec": {
                    "type": "multiScenarioLines",
                    "categories": ["Q1", "Q2", "Q3", "Q4"],
                    "series": [
                        { "name": "Primary Revenue Series", "values": [10.0, 15.0, 20.0, 25.0] },
                        { "name": "Secondary Margin Series", "values": [8.0, 12.0, 14.0, 18.0] }
                    ],
                    "yLim": [0.0, 100.0],
                    "endLabels": "none",
                    "legendLoc": "upperLeft",
                    "legendNcol": 1,
                    "marks": [
                        { "type": "callout", "categoryIndex": 0, "value": 92.0, "text": "Blocked" }
                    ]
                }
            }
        }]
    })
    .to_string();
    let compiled = crate::compile(&doc_json, &fonts, &ImageAssets::new()).unwrap();
    assert!(compiled.diagnostics().iter().any(|d| {
        d.code == DiagnosticCode::ChartLabelCollision
            && d.message
                .contains("1 callout with leader or anchor overlapping labels")
    }));
    let emit_err = compiled
        .emit_pdf()
        .expect_err("unresolved callout leader/anchor collision must block emit_pdf()");
    assert_eq!(emit_err.code(), ErrorCode::EmitBlocked);
}

#[test]
fn scenario_6a_isolated_untrimmed_leader_hard_crossing_with_clear_anchor_dot_blocks_pdf() {
    use crate::charts::marks::{
        Aabb, Segment2D, callout_dot_outer_radius_pt, segment_intersects_aabb,
    };
    use crate::charts::scene::{TextBoxMetrics, chart_text_aabb};
    use crate::charts::{
        CalloutMark, ChartLegendLoc, ChartPrimitive, EndLabelMode, LineGapMode, LineSeriesInput,
        MultiScenarioLinesInput, PointMarkerMark, ReferenceLineMark, SeriesMarker,
        render_multi_scenario_lines,
    };
    use crate::diagnostic::Severity;
    use crate::error::ErrorCode;
    use crate::geometry::Pt;
    use crate::images::ImageAssets;
    use crate::text::{FontMeasurer, TextMeasureStyle};
    use serde_json::json;

    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let vp = ChartViewport::new(pt(320.0), pt(220.0)).unwrap();
    let dot_r = callout_dot_outer_radius_pt(false); // 2.875pt
    let trim_start = 6.3_f64;

    // Anchor at `(Q2, 50.0)`:
    // - Upper referenceLine at `52.0` puts its full-width inline label above `y(52)` so its bottom
    //   edge sits strictly inside `(dot_r = 2.875, trim_start = 6.3]` above `y(50)` -> blocks N/NE/NW.
    // - Lower referenceLine at `40.5` puts its full-width inline label above `y(40.5)` so its top
    //   edge sits strictly inside `(dot_r = 2.875, trim_start = 6.3]` below `y(50)` -> blocks S/SE/SW.
    // - Left & right pointMarkers at `(Q1, 43.0)` and `(Q3, 43.0)` place their `N` inline labels
    //   straddling `y(50)` to the left and right -> blocks E/W without touching the anchor dot.
    let spec = MultiScenarioLinesInput {
        interpolation: crate::spec::LineInterpolation::Linear,
        categories: ["Q1", "Q2", "Q3"].into_iter().map(str::to_owned).collect(),
        series: vec![LineSeriesInput {
            name: "Flat".to_owned(),
            values: vec![Some(5.0), Some(5.0), Some(5.0)],
            color: None,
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
            ChartMark::ReferenceLine(ReferenceLineMark {
                value: 52.0,
                label: Some("UPPER HARD BARRIER LABEL ACROSS PLOT WIDTH".to_owned()),
                label_placement: None,
                color: None,
                line_style: None,
            }),
            ChartMark::ReferenceLine(ReferenceLineMark {
                value: 40.5,
                label: Some("LOWER HARD BARRIER LABEL ACROSS PLOT WIDTH".to_owned()),
                label_placement: None,
                color: None,
                line_style: None,
            }),
            ChartMark::PointMarker(PointMarkerMark {
                category_index: 0,
                value: 43.0,
                shape: None,
                label: Some("LEFTWALL".to_owned()),
                label_placement: None,
                color: None,
            }),
            ChartMark::PointMarker(PointMarkerMark {
                category_index: 2,
                value: 43.0,
                shape: None,
                label: Some("RIGHTWALL".to_owned()),
                label_placement: None,
                color: None,
            }),
            ChartMark::Callout(CalloutMark {
                category_index: 1,
                value: 50.0,
                text: "Pinned".to_owned(),
                color: None,
                style: crate::spec::CalloutStyle::Card,
                leader_style: crate::spec::CalloutLeaderStyle::Straight,
                pointer: crate::spec::CalloutPointer::None,
            }),
        ],
        chrome: crate::charts::CartesianChrome::default(),
    };

    let out = render_multi_scenario_lines(&spec, vp, &theme, &shaper).unwrap();

    // Locate emitted callout anchor dot and leader line.
    let dot = crate::charts::tests::iter_unclipped_leaves(&out.scene.primitives)
        .find_map(|p| match p {
            ChartPrimitive::Circle { center, radius, .. } if (radius.get() - 2.5).abs() < 1e-3 => {
                Some(*center)
            }
            _ => None,
        })
        .expect("expected callout anchor dot");
    let (l_start, l_end) = crate::charts::tests::iter_unclipped_leaves(&out.scene.primitives)
        .find_map(|p| match p {
            ChartPrimitive::Line { start, end, stroke }
                if *start == dot && (stroke.width.get() - 0.75).abs() < 1e-3 =>
            {
                Some((*start, *end))
            }
            _ => None,
        })
        .expect("expected callout leader line");

    let ax = f64::from(dot.x.get());
    let ay = f64::from(dot.y.get());
    let families: Vec<&str> = theme.font_families.iter().map(String::as_str).collect();

    // Verify EVERY non-callout hard label in the scene is strictly clear of the anchor dot
    // (`anchor_dot_hard_hits == 0`), AND at least one barrier label sits inside `(dot_r, trim_start]`.
    let mut hard_label_aabbs = Vec::new();
    let mut has_untrimmed_zone_barrier = false;
    for prim in out.scene.iter_leaves() {
        if let ChartPrimitive::Text(t) = prim {
            if t.content == "Pinned" {
                continue;
            }
            let measured = shaper.measure_text(
                &t.content,
                &TextMeasureStyle {
                    families: &families,
                    size: t.size,
                    weight: t.weight,
                    italic: t.italic,
                    letter_spacing: Pt::ZERO,
                    tnum: t.tnum,
                },
            );
            let rect = chart_text_aabb(
                t.position,
                t.anchor,
                t.baseline,
                TextBoxMetrics::from_measured(&measured),
            )
            .unwrap();
            let aabb = Aabb::from_rect(rect);
            let (qx, qy) = aabb.closest_point(ax, ay);
            let dist = (ax - qx).hypot(ay - qy);
            assert!(
                !aabb.intersects_circle(ax, ay, dot_r) && dist > dot_r,
                "expected anchor dot ({ax}, {ay}, r={dot_r}) strictly clear of hard label `{}` ({aabb:?}), dist={dist}",
                t.content
            );
            if dist <= trim_start {
                has_untrimmed_zone_barrier = true;
            }
            hard_label_aabbs.push((t.content.as_str(), aabb));
        }
    }
    assert!(
        has_untrimmed_zone_barrier,
        "expected at least one hard barrier label strictly inside (dot_r={dot_r}, trim_start={trim_start}]"
    );

    // Emitted leader must intersect at least one hard label (isolating `leader_hard_crossings > 0`
    // with `anchor_dot_hard_hits == 0`).
    let leader_seg = Segment2D {
        x1: f64::from(l_start.x.get()),
        y1: f64::from(l_start.y.get()),
        x2: f64::from(l_end.x.get()),
        y2: f64::from(l_end.y.get()),
    };
    assert!(
        hard_label_aabbs
            .iter()
            .any(|&(_, aabb)| segment_intersects_aabb(leader_seg, aabb)),
        "expected emitted leader ({l_start:?} -> {l_end:?}) to intersect a hard obstacle"
    );

    let diag = out
        .diagnostics
        .iter()
        .find(|d| d.code == DiagnosticCode::ChartLabelCollision && d.severity == Severity::Error)
        .expect("expected CHART_LABEL_COLLISION for isolated leader_hard_crossings > 0");
    assert!(
        diag.message
            .contains("1 callout with leader or anchor overlapping labels"),
        "expected leader/anchor overlap diagnostic, got `{}`",
        diag.message
    );

    // End-to-end compile() + emit_pdf() blocks with ErrorCode::EmitBlocked.
    let doc_json = json!({
        "defaultPageSize": { "width": 320.0, "height": 220.0 },
        "themes": {
            "light": {
                "colors": { "bg": "#ffffff", "ink": "#111827", "accent": "#2563eb" },
                "fonts": { "sans": ["Instrument Sans"] },
                "textStyles": {},
                "tableStyles": {},
                "chart": {
                    "fontRole": "sans",
                    "series": ["accent"],
                    "actualColor": "accent",
                    "forecastColor": "#93c5fd",
                    "positiveColor": "#166534",
                    "negativeColor": "#991b1b",
                    "mutedBarColor": "#a1a1a1",
                    "axisColor": "ink",
                    "gridColor": "#cbd5e1",
                    "labelColor": "ink",
                    "mutedLabelColor": "#64748b",
                    "forecastZoneFill": "#f1f5f9",
                    "legendCardFill": "bg",
                    "legendCardBorder": "#cbd5e1",
                    "calloutFill": "bg",
                    "referenceLineColor": "#64748b",
                    "markerHaloColor": "bg",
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
            "root": {
                "type": "chart",
                "spec": {
                    "type": "multiScenarioLines",
                    "categories": ["Q1", "Q2", "Q3"],
                    "series": [{ "name": "Flat", "values": [5.0, 5.0, 5.0], "marker": "none" }],
                    "yLim": [0.0, 100.0],
                    "endLabels": "none",
                    "legendLoc": "none",
                    "marks": [
                        { "type": "referenceLine", "value": 52.0, "label": "UPPER HARD BARRIER LABEL ACROSS PLOT WIDTH" },
                        { "type": "referenceLine", "value": 40.5, "label": "LOWER HARD BARRIER LABEL ACROSS PLOT WIDTH" },
                        { "type": "pointMarker", "categoryIndex": 0, "value": 43.0, "label": "LEFTWALL" },
                        { "type": "pointMarker", "categoryIndex": 2, "value": 43.0, "label": "RIGHTWALL" },
                        { "type": "callout", "categoryIndex": 1, "value": 50.0, "text": "Pinned" }
                    ]
                }
            }
        }]
    })
    .to_string();
    let compiled = crate::compile(&doc_json, &fonts, &ImageAssets::new()).unwrap();
    assert!(compiled.diagnostics().iter().any(|d| {
        d.code == DiagnosticCode::ChartLabelCollision
            && d.message
                .contains("1 callout with leader or anchor overlapping labels")
    }));
    let emit_err = compiled
        .emit_pdf()
        .expect_err("isolated leader_hard_crossings > 0 must block emit_pdf()");
    assert_eq!(emit_err.code(), ErrorCode::EmitBlocked);
}

#[test]
fn bar_value_labels_overlapping_non_host_bars_across_all_bar_presets_and_non_false_positives() {
    use crate::charts::{
        BarSeriesInput, BridgeStepKind, ChartLegendLoc, ChartPrimitive, ChartTextAnchor,
        FootballFieldInput, FootballFieldMode, FootballFieldRangeInput, GroupedHorizontalBarsInput,
        HorizontalBarsInput, LineOverlayAxis, LineOverlayMark, ReferenceLineMark,
        StackedTimelineBarsInput, VarianceBridgeInput, VarianceBridgeStepInput,
        render_football_field, render_grouped_horizontal_bars, render_horizontal_bars,
        render_stacked_timeline_bars, render_variance_bridge,
    };
    use crate::diagnostic::Severity;
    use crate::error::ErrorCode;
    use crate::format::ValueFormatSpec;
    use crate::images::ImageAssets;
    use crate::spec::SeriesMarker;
    use serde_json::json;

    let fonts = bundled_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let theme = sample_theme();
    let narrow_v = ChartViewport::new(pt(240.0), pt(180.0)).unwrap();
    let wide_v = ChartViewport::new(pt(520.0), pt(220.0)).unwrap();

    // 1. `timelineBars`: short bars alternating with tall bars in a narrow slot.
    let tl = TimelineBarsInput {
        style: crate::spec::BarStyle::Bar,
        categories: ["19", "20", "21", "22", "23", "24", "25", "26"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        values: vec![
            28_000.0, 10_094.5, 31_000.0, 11_181.5, 29_500.0, 12_250.5, 32_000.0, 13_340.5,
        ],
        forecast_start: None,
        actual_color: None,
        forecast_color: None,
        actual_label: None,
        forecast_label: None,
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("${:,.1f}M").unwrap()),
        y_lim: None,
        value_label_mode: crate::charts::ValueLabelMode::Outside,
        value_labels: None,
        category_tick_step: None,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::CartesianChrome::default(),
        highlights: Vec::new(),
    };
    let tl_narrow = render_timeline_bars(&tl, narrow_v, &theme, &shaper).unwrap();
    let tl_diag = tl_narrow
        .diagnostics
        .iter()
        .find(|d| d.code == DiagnosticCode::ChartLabelCollision && d.severity == Severity::Error)
        .expect("expected CHART_LABEL_COLLISION on narrow timelineBars overlapping adjacent bars");
    assert!(
        tl_diag.message.contains("labels overlapping bars"),
        "expected bar-overlap reason on timelineBars, got `{}`",
        tl_diag.message
    );
    let tl_wide = render_timeline_bars(&tl, wide_v, &theme, &shaper).unwrap();
    assert!(tl_wide.diagnostics.is_empty(), "{:?}", tl_wide.diagnostics);

    // 2. `stackedTimelineBars`: multi-segment short stack total overlapping adjacent tall stack,
    //    while crown-relocated total inside its own outermost segment does NOT false-positive.
    let stacked = StackedTimelineBarsInput {
        end_labels: crate::spec::EndLabelMode::None,
        categories: ["19", "20", "21", "22", "23", "24", "25", "26"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        series: vec![
            BarSeriesInput {
                name: "Core".to_owned(),
                values: vec![
                    16_000.0, 5_000.0, 18_000.0, 5_500.0, 17_000.0, 6_000.0, 19_000.0, 6_400.0,
                ],
                color: None,
                value_labels: None,
            },
            BarSeriesInput {
                name: "Add-on".to_owned(),
                values: vec![
                    12_000.0, 5_094.5, 13_000.0, 5_681.5, 12_500.0, 6_250.5, 13_000.0, 6_940.5,
                ],
                color: None,
                value_labels: None,
            },
        ],
        forecast_start: None,
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("${:,.1f}M").unwrap()),
        y_lim: None,
        show_totals: true,
        segment_labels: crate::spec::SegmentLabelMode::None,
        category_tick_step: None,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::CartesianChrome::default(),
        total_labels: None,
    };
    let st_narrow = render_stacked_timeline_bars(&stacked, narrow_v, &theme, &shaper).unwrap();
    let st_diag = st_narrow
        .diagnostics
        .iter()
        .find(|d| d.code == DiagnosticCode::ChartLabelCollision)
        .expect("expected CHART_LABEL_COLLISION on narrow stackedTimelineBars");
    assert!(
        st_diag.message.contains("labels overlapping bars"),
        "expected bar-overlap reason on stackedTimelineBars, got `{}`",
        st_diag.message
    );
    // Multi-segment stacked bar with a `lineOverlay` marker forcing crown relocation into its own
    // outermost segment must stay clean (own column's segments excluded).
    let stacked_crown = StackedTimelineBarsInput {
        end_labels: crate::spec::EndLabelMode::None,
        categories: vec!["FY24".to_owned(), "FY25".to_owned(), "FY26".to_owned()],
        series: vec![
            BarSeriesInput {
                name: "Core".to_owned(),
                values: vec![40.0, 50.0, 60.0],
                color: None,
                value_labels: None,
            },
            BarSeriesInput {
                name: "Add-on".to_owned(),
                values: vec![30.0, 40.0, 50.0],
                color: None,
                value_labels: None,
            },
        ],
        forecast_start: None,
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("{:.0f}").unwrap()),
        y_lim: Some((0.0, 130.0)),
        show_totals: true,
        segment_labels: crate::spec::SegmentLabelMode::None,
        category_tick_step: None,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: vec![ChartMark::LineOverlay(LineOverlayMark {
            interpolation: crate::spec::LineInterpolation::Linear,
            values: vec![Some(75.0), Some(95.0), Some(115.0)],
            axis: LineOverlayAxis::Primary,
            label: None,
            color: None,
            line_style: None,
            marker: SeriesMarker::Auto,
            show_values: false,
            emphasis: crate::spec::SeriesEmphasis::Secondary,
            marker_placement: None,
        })],
        chrome: crate::charts::CartesianChrome::default(),
        total_labels: None,
    };
    let st_crown_out =
        render_stacked_timeline_bars(&stacked_crown, wide_v, &theme, &shaper).unwrap();
    assert!(
        st_crown_out.diagnostics.is_empty(),
        "stackedTimelineBars crown relocation must not false-positive against own stack: {:?}",
        st_crown_out.diagnostics
    );

    // 3. `varianceBridge`: narrow step label overlapping taller adjacent step bar.
    let bridge = VarianceBridgeInput {
        steps: vec![
            VarianceBridgeStepInput {
                label: "S0".to_owned(),
                kind: BridgeStepKind::Total,
                value: 10_094.5,
                color: None,
                value_label: None,
            },
            VarianceBridgeStepInput {
                label: "S1".to_owned(),
                kind: BridgeStepKind::Delta,
                value: 15_000.0,
                color: None,
                value_label: None,
            },
            VarianceBridgeStepInput {
                label: "S2".to_owned(),
                kind: BridgeStepKind::Delta,
                value: -14_000.0,
                color: None,
                value_label: None,
            },
            VarianceBridgeStepInput {
                label: "S3".to_owned(),
                kind: BridgeStepKind::Delta,
                value: 17_000.0,
                color: None,
                value_label: None,
            },
            VarianceBridgeStepInput {
                label: "S4".to_owned(),
                kind: BridgeStepKind::Delta,
                value: -16_000.0,
                color: None,
                value_label: None,
            },
            VarianceBridgeStepInput {
                label: "S5".to_owned(),
                kind: BridgeStepKind::Total,
                value: 12_094.5,
                color: None,
                value_label: None,
            },
            VarianceBridgeStepInput {
                label: "S6".to_owned(),
                kind: BridgeStepKind::Total,
                value: 29_000.0,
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
        value_fmt: Some(ValueFormatSpec::parse("${:,.1f}M").unwrap()),
        y_lim: None,
        value_label_mode: crate::charts::ValueLabelMode::Outside,
        category_tick_step: None,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::CartesianChrome::default(),
    };
    let vb_narrow = render_variance_bridge(&bridge, narrow_v, &theme, &shaper).unwrap();
    let vb_diag = vb_narrow
        .diagnostics
        .iter()
        .find(|d| d.code == DiagnosticCode::ChartLabelCollision)
        .expect("expected CHART_LABEL_COLLISION on narrow varianceBridge");
    assert!(
        vb_diag.message.contains("overlapping bars"),
        "expected bar-overlap reason on varianceBridge, got `{}`",
        vb_diag.message
    );
    let vb_wide = render_variance_bridge(&bridge, wide_v, &theme, &shaper).unwrap();
    assert!(vb_wide.diagnostics.is_empty(), "{:?}", vb_wide.diagnostics);

    // 4. `horizontalBars` & `groupedHorizontalBars`: thin horizontal bar label height spilling
    //    vertically into an adjacent longer bar.
    let short_h = ChartViewport::new(pt(340.0), pt(90.0)).unwrap();
    let tall_h = ChartViewport::new(pt(340.0), pt(260.0)).unwrap();
    let hbars = HorizontalBarsInput {
        style: crate::spec::BarStyle::Bar,
        categories: (0..12).map(|i| format!("R{i}")).collect(),
        values: (0..12)
            .map(|i| if i % 2 == 0 { 100.0 } else { 10.0 })
            .collect(),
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
        x_lim: None,
        value_label_mode: crate::charts::ValueLabelMode::Outside,
        value_labels: None,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::CartesianChrome::default(),
    };
    let hb_short = render_horizontal_bars(&hbars, short_h, &theme, &shaper).unwrap();
    let hb_diag = hb_short
        .diagnostics
        .iter()
        .find(|d| d.code == DiagnosticCode::ChartLabelCollision)
        .expect("expected CHART_LABEL_COLLISION on cramped horizontalBars");
    assert!(
        hb_diag.message.contains("labels overlapping bars"),
        "expected bar-overlap reason on horizontalBars, got `{}`",
        hb_diag.message
    );
    let hb_tall = render_horizontal_bars(&hbars, tall_h, &theme, &shaper).unwrap();
    assert!(hb_tall.diagnostics.is_empty(), "{:?}", hb_tall.diagnostics);

    let ghbars = GroupedHorizontalBarsInput {
        categories: vec!["North".to_owned(), "South".to_owned(), "EMEA".to_owned()],
        series: vec![
            BarSeriesInput {
                name: "Short".to_owned(),
                values: vec![12.0, 15.0, 18.0],
                color: None,
                value_labels: None,
            },
            BarSeriesInput {
                name: "Long".to_owned(),
                values: vec![100.0, 95.0, 90.0],
                color: None,
                value_labels: None,
            },
            BarSeriesInput {
                name: "Mid".to_owned(),
                values: vec![14.0, 16.0, 20.0],
                color: None,
                value_labels: None,
            },
        ],
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("{:.0f}").unwrap()),
        x_lim: None,
        value_label_mode: crate::charts::ValueLabelMode::Outside,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: Vec::new(),
        chrome: crate::charts::CartesianChrome::default(),
    };
    let ghb_short = render_grouped_horizontal_bars(&ghbars, short_h, &theme, &shaper).unwrap();
    let ghb_diag = ghb_short
        .diagnostics
        .iter()
        .find(|d| d.code == DiagnosticCode::ChartLabelCollision)
        .expect("expected CHART_LABEL_COLLISION on cramped groupedHorizontalBars");
    assert!(
        ghb_diag.message.contains("labels overlapping bars"),
        "expected bar-overlap reason on groupedHorizontalBars, got `{}`",
        ghb_diag.message
    );
    let ghb_tall = render_grouped_horizontal_bars(&ghbars, tall_h, &theme, &shaper).unwrap();
    assert!(
        ghb_tall.diagnostics.is_empty(),
        "{:?}",
        ghb_tall.diagnostics
    );

    // 5. `footballField`:
    //    (a) `EndpointPlacement::In` flipped inside its own bar (clearing a vertical referenceLine)
    //        must NOT false-positive against its own bar;
    //    (b) Tight-height rows whose endpoint labels spill vertically onto adjacent row bars emit
    //        `CHART_LABEL_COLLISION` (`overlapping bars`).
    let ff_inside = FootballFieldInput {
        style: crate::spec::FootballFieldStyle::Bar,
        mode: FootballFieldMode::Uniform {
            ranges: vec![
                FootballFieldRangeInput {
                    label: "DCF".to_owned(),
                    low: 40.0,
                    high: 120.0,
                    midpoint: Some(80.0),
                    color: None,
                },
                FootballFieldRangeInput {
                    label: "Comps".to_owned(),
                    low: 50.0,
                    high: 110.0,
                    midpoint: Some(78.0),
                    color: None,
                },
            ],
            bar_color: None,
            range_label: None,
        },
        midpoint_color: None,
        midpoint_label: None,
        axis_label: None,
        value_fmt: Some(ValueFormatSpec::parse("${:.0f}").unwrap()),
        x_lim: Some((20.0, 140.0)),
        domain_mode: None,
        show_values: true,
        legend_loc: Some(ChartLegendLoc::None),
        legend_ncol: None,
        marks: vec![ChartMark::ReferenceLine(ReferenceLineMark {
            value: 123.0,
            label: None,
            label_placement: None,
            color: None,
            line_style: None,
        })],
        chrome: crate::charts::CartesianChrome::default(),
    };
    let ff_in_out = render_football_field(&ff_inside, tall_h, &theme, &shaper).unwrap();
    assert!(
        ff_in_out.diagnostics.is_empty(),
        "footballField inside-bar labels must not false-positive against own bar: {:?}",
        ff_in_out.diagnostics
    );
    let high_120 = ff_in_out
        .scene
        .iter_leaves()
        .find_map(|p| match p {
            ChartPrimitive::Text(t) if t.content == "$120" => Some(t),
            _ => None,
        })
        .expect("expected `$120` endpoint label");
    assert_eq!(
        high_120.anchor,
        ChartTextAnchor::End,
        "expected `$120` flipped inside its bar (`EndpointPlacement::In` -> `FixedInside`)"
    );
    assert_eq!(high_120.color, theme.marker_halo_color);

    let ff_cramped = FootballFieldInput {
        mode: FootballFieldMode::Uniform {
            ranges: (0..12)
                .map(|i| {
                    if i % 2 == 0 {
                        FootballFieldRangeInput {
                            label: format!("M{i}"),
                            low: 20.0,
                            high: 100.0,
                            midpoint: None,
                            color: None,
                        }
                    } else {
                        FootballFieldRangeInput {
                            label: format!("M{i}"),
                            low: 50.0,
                            high: 65.0,
                            midpoint: None,
                            color: None,
                        }
                    }
                })
                .collect(),
            bar_color: None,
            range_label: None,
        },
        marks: Vec::new(),
        ..ff_inside
    };
    let ff_short_out = render_football_field(&ff_cramped, short_h, &theme, &shaper).unwrap();
    let ff_diag = ff_short_out
        .diagnostics
        .iter()
        .find(|d| d.code == DiagnosticCode::ChartLabelCollision)
        .expect("expected CHART_LABEL_COLLISION on cramped footballField");
    assert!(
        ff_diag.message.contains("labels overlapping bars"),
        "expected bar-overlap reason on footballField, got `{}`",
        ff_diag.message
    );

    //    (c) Cramped rows whose labels overlap adjacent barless point-range midpoint diamonds
    //        (stored in `SeriesObstacles::rects`) also emit `overlapping bars`, whereas identical
    //        rows without midpoints (point ticks in `segments`) stay clean.
    let make_ff_point_rows = |with_midpoint: bool| FootballFieldInput {
        mode: FootballFieldMode::Uniform {
            ranges: (0..12)
                .map(|i| {
                    if i % 2 == 0 {
                        FootballFieldRangeInput {
                            label: format!("P{i}"),
                            low: 60.0,
                            high: 60.0,
                            midpoint: with_midpoint.then_some(60.0),
                            color: None,
                        }
                    } else {
                        FootballFieldRangeInput {
                            label: format!("R{i}"),
                            low: 40.0,
                            high: 56.0,
                            midpoint: None,
                            color: None,
                        }
                    }
                })
                .collect(),
            bar_color: None,
            range_label: None,
        },
        x_lim: Some((20.0, 100.0)),
        ..ff_cramped.clone()
    };
    let ff_diamond_vp = ChartViewport::new(pt(340.0), pt(85.0)).unwrap();
    let ff_diamond_out =
        render_football_field(&make_ff_point_rows(true), ff_diamond_vp, &theme, &shaper).unwrap();
    let ff_diamond_diag = ff_diamond_out
        .diagnostics
        .iter()
        .find(|d| d.code == DiagnosticCode::ChartLabelCollision)
        .expect(
            "expected CHART_LABEL_COLLISION when cramped labels overlap adjacent midpoint diamonds",
        );
    assert!(
        ff_diamond_diag.message.contains("labels overlapping bars"),
        "expected bar-overlap reason on adjacent midpoint diamonds, got `{}`",
        ff_diamond_diag.message
    );
    let ff_tick_only_out =
        render_football_field(&make_ff_point_rows(false), ff_diamond_vp, &theme, &shaper).unwrap();
    assert!(
        !ff_tick_only_out
            .diagnostics
            .iter()
            .any(|d| d.message.contains("labels overlapping bars")),
        "expected point ticks without midpoint diamonds not to emit bar-overlap collision, got {:?}",
        ff_tick_only_out.diagnostics
    );

    // 6. End-to-end compile() + emit_pdf() on the FB-003 narrow groupedBars document blocks
    //    strict PDF emission with ErrorCode::EmitBlocked and reports `overlapping bars`.
    let doc_json = json!({
        "defaultPageSize": { "width": 595.28, "height": 841.89 },
        "themes": {
            "light": {
                "colors": { "bg": "#ffffff", "ink": "#111827", "s1": "#00356b", "s2": "#2984d1" },
                "fonts": { "sans": ["Instrument Sans"] },
                "textStyles": {},
                "tableStyles": {},
                "chart": {
                    "fontRole": "sans",
                    "series": ["s1", "s2"],
                    "actualColor": "s1",
                    "forecastColor": "s2",
                    "positiveColor": "#166534",
                    "negativeColor": "#991b1b",
                    "mutedBarColor": "#a1a1a1",
                    "axisColor": "ink",
                    "gridColor": "#cbd5e1",
                    "labelColor": "ink",
                    "mutedLabelColor": "#64748b",
                    "forecastZoneFill": "#f1f5f9",
                    "legendCardFill": "bg",
                    "legendCardBorder": "#cbd5e1",
                    "calloutFill": "bg",
                    "referenceLineColor": "#64748b",
                    "markerHaloColor": "bg",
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
            "root": {
                "type": "box",
                "width": 255.0,
                "height": 185.0,
                "label": "narrow-grouped",
                "child": {
                    "type": "chart",
                    "spec": {
                        "type": "groupedBars",
                        "categories": ["FY21", "FY22", "FY23", "FY24", "FY25"],
                        "valueFmt": "{:,.0f}",
                        "showValues": true,
                        "series": [
                            { "name": "Series A", "values": [980.0, 1094.0, 1181.0, 1320.0, 1450.0] },
                            { "name": "Series B", "values": [1850.0, 2150.0, 2480.0, 2790.0, 3100.0] }
                        ]
                    }
                }
            }
        }]
    })
    .to_string();
    let compiled = crate::compile(&doc_json, &fonts, &ImageAssets::new()).unwrap();
    let diag = compiled
        .diagnostics()
        .iter()
        .find(|d| d.code == DiagnosticCode::ChartLabelCollision)
        .expect("expected CHART_LABEL_COLLISION from compile() on FB-003 groupedBars");
    assert!(
        diag.message.contains("4 labels overlapping bars"),
        "expected `4 labels overlapping bars`, got `{}`",
        diag.message
    );
    use crate::MarkdownOptions;
    use crate::MarkdownView;
    let md = compiled
        .to_markdown(MarkdownView::Layout, &MarkdownOptions::default())
        .unwrap();
    assert!(md.contains("`CHART_LABEL_COLLISION`"));
    assert!(md.contains("4 labels overlapping bars"));
    let emit_err = compiled
        .emit_pdf()
        .expect_err("bar-overlapping value labels must block emit_pdf()");
    assert_eq!(emit_err.code(), ErrorCode::EmitBlocked);
}
