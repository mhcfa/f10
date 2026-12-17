//! Pass 4 PDF, Debug X-ray PDF, and PPTX emission determinism tests for `treemap` and
//! `groupedTreemap` (Scenario 9).

use super::*;
use crate::{DebugPdfOptions, MarkdownOptions, MarkdownView};

#[test]
fn treemap_scenario_9_markdown_pdf_debug_pptx_and_bit_for_bit_determinism() {
    let fonts = default_latin_fonts();
    let images = ImageAssets::new();

    let spec = json!({
        "metadata": { "title": "Treemap & Grouped Treemap Charts" },
        "defaultPageSize": { "width": 560.0, "height": 300.0 },
        "themes": s20_chart_themes(false),
        "defaultTheme": "light",
        "pages": [
            {
                "type": "page",
                "id": "flat-light",
                "root": {
                    "type": "box",
                    "padding": { "top": 12.0, "right": 12.0, "bottom": 12.0, "left": 12.0 },
                    "child": {
                        "type": "chart",
                        "label": "portfolio-treemap",
                        "spec": {
                            "type": "treemap",
                            "items": [
                                { "label": "US Equity", "value": 340.0, "color": "accent" },
                                { "label": "Intl Equity", "value": 210.0 },
                                { "label": "Treasuries", "value": 160.0 },
                                { "label": "Corp Bonds", "value": 120.0 },
                                { "label": "Real Estate", "value": 85.0 },
                                { "label": "Commodities", "value": 55.0 },
                                { "label": "Cash", "value": 30.0 }
                            ],
                            "valueFmt": "${:,.0f}M",
                            "tileLabels": "nameAndPercent",
                            "legendLoc": "bottom"
                        }
                    }
                }
            },
            {
                "type": "page",
                "id": "grouped-dark",
                "theme": "dark",
                "root": {
                    "type": "box",
                    "fill": { "type": "solid", "color": "bg" },
                    "padding": { "top": 12.0, "right": 12.0, "bottom": 12.0, "left": 12.0 },
                    "child": {
                        "type": "chart",
                        "label": "sector-grouped",
                        "spec": {
                            "type": "groupedTreemap",
                            "groups": [
                                {
                                    "label": "Technology",
                                    "color": "accent",
                                    "items": [
                                        { "label": "Cloud", "value": 260.0 },
                                        { "label": "AI Infra", "value": 160.0, "color": "#f59e0b" },
                                        { "label": "Security", "value": 80.0 }
                                    ]
                                },
                                {
                                    "label": "Financials",
                                    "color": "#34d399",
                                    "items": [
                                        { "label": "Payments", "value": 180.0 },
                                        { "label": "Banking", "value": 120.0 }
                                    ]
                                },
                                {
                                    "label": "Healthcare",
                                    "items": [
                                        { "label": "Biotech", "value": 120.0 },
                                        { "label": "MedTech", "value": 80.0 }
                                    ]
                                }
                            ],
                            "valueFmt": "${:,.0f}M",
                            "tileLabels": "nameValueAndPercent",
                            "groupLabels": "nameAndPercent"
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
        "expected zero diagnostics on light & dark treemap pages, got {:?}",
        compiled_a.diagnostics()
    );

    let md = compiled_a
        .to_markdown(MarkdownView::Layout, &MarkdownOptions::default())
        .unwrap();
    assert!(md.contains("| treemap | plotBox:"));
    assert!(md.contains("| tiles: 7 | tileLabels:"));
    assert!(md.contains("| groupedTreemap | plotBox:"));
    assert!(md.contains("| groups: 3 | tiles: 7 | groupLabels: 3/3 | tileLabels:"));
    assert!(!md.contains("| x:"));
    assert!(!md.contains("| y:"));

    let pdf_a = compiled_a.emit_pdf().unwrap();
    let pdf_b = compiled_b.emit_pdf().unwrap();
    assert!(pdf_a.starts_with(b"%PDF-1.7"));
    assert_eq!(pdf_a, pdf_b, "PDF emission must be bit-for-bit identical");

    let debug_a = compiled_a
        .emit_debug_pdf(&DebugPdfOptions::default())
        .unwrap();
    let debug_b = compiled_b
        .emit_debug_pdf(&DebugPdfOptions::default())
        .unwrap();
    assert!(debug_a.starts_with(b"%PDF-1.7"));
    assert_eq!(
        debug_a, debug_b,
        "Debug X-ray PDF emission must be bit-for-bit identical"
    );

    #[cfg(feature = "pptx")]
    {
        use crate::PptxOptions;
        use crate::pptx_inspector::ParsedPptx;

        let pptx_a = compiled_a.emit_pptx(&PptxOptions::default()).unwrap();
        let pptx_b = compiled_b.emit_pptx(&PptxOptions::default()).unwrap();
        assert_eq!(
            pptx_a, pptx_b,
            "PPTX emission must be bit-for-bit identical"
        );

        let parsed = ParsedPptx::parse_and_validate(&pptx_a)
            .expect("treemap PPTX must pass full ZIP/OPC/XSD validation");

        let s1_groups = parsed.slide_groups(1).unwrap();
        assert_eq!(s1_groups.len(), 1);
        let s1_text = s1_groups[0].text_content();
        assert!(s1_text.contains("US Equity") && s1_text.contains("34%"));

        let s2_groups = parsed.slide_groups(2).unwrap();
        assert_eq!(s2_groups.len(), 1);
        let s2_text = s2_groups[0].text_content();
        assert!(
            s2_text.contains("Technology 50%")
                && s2_text.contains("Cloud")
                && s2_text.contains("$260M (26%)")
                && s2_text.contains("Financials 30%")
                && s2_text.contains("Healthcare 20%")
        );
    }

    // CHART_TOO_SMALL debug X-ray PDF case emits cleanly and deterministically while blocking strict emit.
    let tiny_doc = json!({
        "metadata": { "title": "Treemap Too Small Debug" },
        "defaultPageSize": { "width": 200.0, "height": 120.0 },
        "themes": s20_chart_themes(false),
        "defaultTheme": "light",
        "pages": [
            {
                "type": "page",
                "id": "tiny-tm",
                "root": {
                    "type": "box",
                    "width": 60.0,
                    "height": 40.0,
                    "child": {
                        "type": "chart",
                        "label": "too-small-tm",
                        "spec": {
                            "type": "treemap",
                            "items": [
                                { "label": "A", "value": 60.0 },
                                { "label": "B", "value": 40.0 }
                            ]
                        }
                    }
                }
            }
        ]
    });
    let compiled_tiny =
        crate::compile(&serde_json::to_string(&tiny_doc).unwrap(), &fonts, &images).unwrap();
    assert_eq!(compiled_tiny.diagnostics().len(), 1);
    assert_eq!(
        compiled_tiny.diagnostics()[0].code,
        crate::diagnostic::DiagnosticCode::ChartTooSmall
    );
    assert!(compiled_tiny.emit_pdf().is_err());
    let dbg_tiny_a = compiled_tiny
        .emit_debug_pdf(&DebugPdfOptions::default())
        .unwrap();
    let dbg_tiny_b = compiled_tiny
        .emit_debug_pdf(&DebugPdfOptions::default())
        .unwrap();
    assert!(dbg_tiny_a.starts_with(b"%PDF-1.7"));
    assert_eq!(dbg_tiny_a, dbg_tiny_b);
}

#[test]
fn treemap_wrapped_tile_labels_cjk_rtl_and_split_metric_pdf_pptx_determinism() {
    let mut fonts = default_latin_fonts();
    fonts.register(build_synthetic_cjk_font()).unwrap();
    fonts.register(build_synthetic_arabic_font()).unwrap();
    let images = ImageAssets::new();

    let mut themes = s20_chart_themes(true);
    themes["light"]["fonts"]["intl"] = json!(["Instrument Sans", "Test CJK", "Test Arabic"]);
    themes["light"]["chart"]["fontRole"] = json!("intl");
    themes["light"]["chart"]["minPlotSize"] = json!({ "width": 20.0, "height": 20.0 });

    let spec = json!({
        "metadata": { "title": "Treemap Wrapped Labels & Split Metric E2E" },
        "defaultPageSize": { "width": 492.0, "height": 226.0 },
        "themes": themes,
        "defaultTheme": "light",
        "pages": [
            {
                "type": "page",
                "id": "wrapped-latin",
                "root": {
                    "type": "box",
                    "padding": { "top": 12.0, "right": 12.0, "bottom": 12.0, "left": 12.0 },
                    "child": {
                        "type": "chart",
                        "label": "wrapped-freight",
                        "spec": {
                            "type": "treemap",
                            "items": [
                                { "label": "Core Infrastructure", "value": 174.5 },
                                { "label": "Freight Rail", "value": 20.5 }
                            ],
                            "valueFmt": "${:.1f}B",
                            "percentFmt": "{:.1%}",
                            "tileLabels": "nameValueAndPercent"
                        }
                    }
                }
            },
            {
                "type": "page",
                "id": "wrapped-cjk-rtl",
                "size": { "width": 60.0, "height": 200.0 },
                "root": {
                    "type": "box",
                    "padding": { "top": 10.0, "right": 10.0, "bottom": 10.0, "left": 10.0 },
                    "child": {
                        "type": "chart",
                        "label": "wrapped-intl",
                        "spec": {
                            "type": "treemap",
                            "items": [
                                { "label": "\u{4E2D}\u{6587}\u{6D4B}\u{8BD5}\u{4E2D}\u{6587}\u{6D4B}\u{8BD5}", "value": 55.0 },
                                { "label": "\u{0627}\u{0628} \u{062A}\u{0627} \u{0628}\u{062A} \u{0627}\u{0628}", "value": 45.0 }
                            ],
                            "tileLabels": "nameAndPercent"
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
        "expected zero diagnostics on wrapped treemap pages, got {:?}",
        compiled_a.diagnostics()
    );

    let md = compiled_a
        .to_markdown(MarkdownView::Layout, &MarkdownOptions::default())
        .unwrap();
    assert!(
        md.contains("| tiles: 2 | tileLabels: 2/2 | minTile:"),
        "expected both wrapped tiles fully labeled in markdown:\n{md}"
    );

    let pdf_a = compiled_a.emit_pdf().unwrap();
    let pdf_b = compiled_b.emit_pdf().unwrap();
    assert!(pdf_a.starts_with(b"%PDF-1.7"));
    assert_eq!(pdf_a, pdf_b, "wrapped treemap PDF must be deterministic");

    #[cfg(feature = "pptx")]
    {
        use crate::PptxOptions;
        use crate::pptx_inspector::ParsedPptx;

        // PPTX requires uniform page sizes; compile a uniform-size 2-slide deck covering both pages.
        let mut pptx_spec = spec;
        pptx_spec["pages"][1]["size"] = json!({ "width": 492.0, "height": 226.0 });
        pptx_spec["pages"][1]["root"] = json!({
            "type": "box",
            "width": 40.0,
            "height": 180.0,
            "child": {
                "type": "chart",
                "label": "wrapped-intl",
                "spec": {
                    "type": "treemap",
                    "items": [
                        { "label": "\u{4E2D}\u{6587}\u{6D4B}\u{8BD5}\u{4E2D}\u{6587}\u{6D4B}\u{8BD5}", "value": 55.0 },
                        { "label": "\u{0627}\u{0628} \u{062A}\u{0627} \u{0628}\u{062A} \u{0627}\u{0628}", "value": 45.0 }
                    ],
                    "tileLabels": "nameAndPercent"
                }
            }
        });
        let pptx_raw = serde_json::to_string(&pptx_spec).unwrap();
        let pptx_doc_a = crate::compile(&pptx_raw, &fonts, &images).unwrap();
        let pptx_doc_b = crate::compile(&pptx_raw, &fonts, &images).unwrap();
        assert!(pptx_doc_a.diagnostics().is_empty());

        let pptx_a = pptx_doc_a.emit_pptx(&PptxOptions::default()).unwrap();
        let pptx_b = pptx_doc_b.emit_pptx(&PptxOptions::default()).unwrap();
        assert_eq!(pptx_a, pptx_b, "wrapped treemap PPTX must be deterministic");

        let parsed = ParsedPptx::parse_and_validate(&pptx_a)
            .expect("wrapped treemap PPTX must pass ZIP/OPC/XSD validation");

        let shape_texts = |slide: usize| -> Vec<String> {
            parsed.slide_groups(slide).unwrap()[0]
                .children_named("p:sp")
                .into_iter()
                .map(|sp| sp.text_content())
                .filter(|t| !t.is_empty())
                .collect()
        };

        let s1_shapes = shape_texts(1);
        assert!(
            s1_shapes.iter().any(|t| t == "Freight")
                && s1_shapes.iter().any(|t| t == "Rail")
                && !s1_shapes.iter().any(|t| t == "Freight Rail")
                && s1_shapes.iter().any(|t| t == "$20.5B")
                && s1_shapes.iter().any(|t| t == "(10.5%)")
                && !s1_shapes.iter().any(|t| t == "$20.5B (10.5%)"),
            "expected wrapped Freight/Rail + split metric shapes in slide 1 PPTX, got: {s1_shapes:?}"
        );

        let full_cjk = "\u{4E2D}\u{6587}\u{6D4B}\u{8BD5}\u{4E2D}\u{6587}\u{6D4B}\u{8BD5}";
        let full_rtl = "\u{0627}\u{0628} \u{062A}\u{0627} \u{0628}\u{062A} \u{0627}\u{0628}";
        let s2_shapes = shape_texts(2);
        let cjk_lines = s2_shapes
            .iter()
            .filter(|t| t.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)))
            .count();
        let rtl_lines = s2_shapes
            .iter()
            .filter(|t| t.chars().any(|c| ('\u{0600}'..='\u{06FF}').contains(&c)))
            .count();
        assert!(
            cjk_lines >= 2
                && !s2_shapes.iter().any(|t| t == full_cjk)
                && s2_shapes.iter().any(|t| t == "55%")
                && rtl_lines >= 2
                && !s2_shapes.iter().any(|t| t == full_rtl)
                && s2_shapes.iter().any(|t| t == "45%"),
            "expected wrapped CJK (>=2 lines) & RTL (>=2 lines) tile label shapes in slide 2 PPTX, got: {s2_shapes:?}"
        );
    }
}
