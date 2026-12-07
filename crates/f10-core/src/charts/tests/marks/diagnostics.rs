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
