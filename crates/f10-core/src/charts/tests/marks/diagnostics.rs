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
fn scenario_6a_categorical_callout_leader_or_anchor_collision_blocks_pdf_emission() {
    use crate::charts::{
        CalloutMark, ChartLegendLoc, EndLabelMode, LineSeriesInput, MultiScenarioLinesInput,
        ReferenceLineMark, SeriesMarker, render_multi_scenario_lines,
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
            },
            LineSeriesInput {
                name: "Secondary Margin Series".to_owned(),
                values: vec![Some(8.0), Some(12.0), Some(14.0), Some(18.0)],
                color: None,
                line_style: None,
                marker: SeriesMarker::Square,
            },
        ],
        forecast_start: None,
        axis_label: None,
        value_fmt: None,
        y_lim: Some((0.0, 100.0)),
        domain_mode: None,
        end_labels: EndLabelMode::None,
        legend_loc: Some(ChartLegendLoc::UpperLeft),
        legend_ncol: Some(std::num::NonZeroUsize::new(1).unwrap()),
        marks: vec![ChartMark::Callout(CalloutMark {
            category_index: 0,
            value: 92.0,
            text: "Note".to_owned(),
            color: None,
        })],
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
        categories: ["Q1", "Q2", "Q3"].into_iter().map(str::to_owned).collect(),
        series: vec![LineSeriesInput {
            name: "S".to_owned(),
            values: vec![Some(10.0), Some(10.0), Some(10.0)],
            color: None,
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
            }),
        ],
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
        CalloutMark, ChartLegendLoc, ChartPrimitive, EndLabelMode, LineSeriesInput,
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
        categories: ["Q1", "Q2", "Q3"].into_iter().map(str::to_owned).collect(),
        series: vec![LineSeriesInput {
            name: "Flat".to_owned(),
            values: vec![Some(5.0), Some(5.0), Some(5.0)],
            color: None,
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
            }),
        ],
    };

    let out = render_multi_scenario_lines(&spec, vp, &theme, &shaper).unwrap();

    // Locate emitted callout anchor dot and leader line.
    let dot = out
        .scene
        .primitives
        .iter()
        .find_map(|p| match p {
            ChartPrimitive::Circle { center, radius, .. } if (radius.get() - 2.5).abs() < 1e-3 => {
                Some(*center)
            }
            _ => None,
        })
        .expect("expected callout anchor dot");
    let (l_start, l_end) = out
        .scene
        .primitives
        .iter()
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
    for prim in &out.scene.primitives {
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
