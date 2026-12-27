//! Pass 4 PDF & debug X-ray determinism tests for `scatter`, `bubble`, and `xyLines` (Scenario 11).

use super::*;
use crate::{DebugPdfOptions, MarkdownOptions, MarkdownView};

#[test]
fn c08_scenario_11_scatter_and_bubble_pdf_debug_and_bit_exact_determinism() {
    let fonts = default_latin_fonts();
    let images = ImageAssets::new();

    let spec = json!({
        "metadata": { "title": "C08 Scatter & Bubble" },
        "defaultPageSize": { "width": 540.0, "height": 340.0 },
        "themes": s20_chart_themes(false),
        "defaultTheme": "light",
        "pages": [
            {
                "type": "page",
                "id": "scatter-light",
                "root": {
                    "type": "box",
                    "padding": { "top": 12.0, "right": 12.0, "bottom": 12.0, "left": 12.0 },
                    "child": {
                        "type": "chart",
                        "label": "sc-light",
                        "spec": {
                            "type": "scatter",
                            "series": [
                                {
                                    "name": "Core",
                                    "points": [
                                        { "x": -10.0, "y": 15.0, "label": "A" },
                                        { "x": 35.0, "y": 62.0, "label": "B" }
                                    ]
                                },
                                {
                                    "name": "Peers",
                                    "points": [
                                        { "x": 15.0, "y": -5.0 },
                                        { "x": 60.0, "y": 40.0 }
                                    ],
                                    "shape": "diamond"
                                }
                            ],
                            "xAxisLabel": "Risk (%)",
                            "yAxisLabel": "Return (%)",
                            "xValueFmt": "{:.0f}%",
                            "yValueFmt": "{:.0f}%",
                            "marks": [
                                { "type": "band", "span": { "type": "y", "start": 20.0, "end": 50.0 }, "label": "Target", "labelPlacement": "legend" },
                                { "type": "referenceLine", "axis": "x", "value": 25.0, "label": "Median" },
                                { "type": "pointMarker", "x": 20.0, "y": 30.0, "label": "Index" },
                                { "type": "callout", "x": 35.0, "y": 62.0, "text": "Leader" }
                            ]
                        }
                    }
                }
            },
            {
                "type": "page",
                "id": "bubble-dark",
                "theme": "dark",
                "root": {
                    "type": "box",
                    "fill": { "type": "solid", "color": "bg" },
                    "padding": { "top": 12.0, "right": 12.0, "bottom": 12.0, "left": 12.0 },
                    "child": {
                        "type": "chart",
                        "label": "bb-dark",
                        "spec": {
                            "type": "bubble",
                            "series": [
                                {
                                    "name": "EMEA",
                                    "points": [
                                        { "x": 12.0, "y": 24.0, "size": 100.0, "label": "DE" },
                                        { "x": 45.0, "y": 60.0, "size": 25.0, "label": "FR" }
                                    ]
                                },
                                {
                                    "name": "APAC",
                                    "points": [
                                        { "x": 75.0, "y": 42.0, "size": 64.0, "label": "JP" }
                                    ]
                                }
                            ],
                            "xAxisLabel": "Growth (%)",
                            "yAxisLabel": "EBITDA Margin (%)",
                            "sizeLabel": "Revenue",
                            "sizeFmt": "${:,.0f}M",
                            "sizeLegendLoc": "bottom"
                        }
                    }
                }
            },
            {
                "type": "page",
                "id": "bubble-hollow",
                "root": {
                    "type": "box",
                    "padding": { "top": 12.0, "right": 12.0, "bottom": 12.0, "left": 12.0 },
                    "child": {
                        "type": "chart",
                        "label": "bb-hollow",
                        "spec": {
                            "type": "bubble",
                            "series": [
                                {
                                    "name": "Outline",
                                    "points": [
                                        { "x": 20.0, "y": 30.0, "size": 50.0, "label": "O1" },
                                        { "x": 70.0, "y": 70.0, "size": 100.0 }
                                    ]
                                }
                            ],
                            "fillOpacity": 0.0,
                            "sizeLegendLoc": "top"
                        }
                    }
                }
            },
            {
                "type": "page",
                "id": "xy-lines-light",
                "root": {
                    "type": "box",
                    "padding": { "top": 12.0, "right": 12.0, "bottom": 12.0, "left": 12.0 },
                    "child": {
                        "type": "chart",
                        "label": "xl-light",
                        "spec": {
                            "type": "xyLines",
                            "series": [
                                {
                                    "name": "Cohort 24",
                                    "points": [
                                        { "x": 0.0, "y": 0.0 },
                                        { "x": 4.0, "y": 0.14 },
                                        { "x": 13.0, "y": 0.31 },
                                        { "x": 19.0, "y": 0.42 }
                                    ]
                                },
                                {
                                    "name": "Baseline",
                                    "points": [
                                        { "x": 0.0, "y": 0.0 },
                                        { "x": 4.0, "y": 0.05 },
                                        { "x": 13.0, "y": 0.02 },
                                        { "x": 19.0, "y": 0.0 }
                                    ],
                                    "lineStyle": "dashed"
                                }
                            ],
                            "xAxisLabel": "Lag Months",
                            "yAxisLabel": "Cumulative Loss",
                            "xValueFmt": "{:.0f} mo",
                            "yValueFmt": "{:.1%}",
                            "marks": [
                                { "type": "referenceLine", "axis": "x", "value": 12.0, "label": "12m" }
                            ]
                        }
                    }
                }
            }
        ]
    });

    let raw = serde_json::to_string(&spec).unwrap();
    let compiled_a = crate::compile(&raw, &fonts, &images).unwrap();
    let compiled_b = crate::compile(&raw, &fonts, &images).unwrap();
    assert!(
        compiled_a.diagnostics().is_empty(),
        "expected zero diagnostics, got {:?}",
        compiled_a.diagnostics()
    );

    let md = compiled_a
        .to_markdown(MarkdownView::Layout, &MarkdownOptions::default())
        .unwrap();
    assert!(md.contains("| scatter | plotBox:"));
    assert!(md.contains("| bubble | plotBox:"));
    assert!(md.contains("| xyLines | plotBox:"));
    assert!(md.contains("| endLabels: 2"));

    let pdf_a = compiled_a.emit_pdf().unwrap();
    let pdf_b = compiled_b.emit_pdf().unwrap();
    assert!(pdf_a.starts_with(b"%PDF-1.7"));
    assert_eq!(
        pdf_a, pdf_b,
        "strict PDF emission must be bit-for-bit deterministic"
    );

    let debug_pdf = compiled_a
        .emit_debug_pdf(&DebugPdfOptions::default())
        .unwrap();
    assert!(debug_pdf.starts_with(b"%PDF-1.7"));
}
