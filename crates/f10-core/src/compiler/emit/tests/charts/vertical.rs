use super::*;

#[test]
fn s20_scenario_6_multi_page_light_dark_cjk_tnum_clipped_bars_and_determinism() {
    let mut fonts = default_latin_fonts();
    fonts.register(build_synthetic_cjk_font()).unwrap();
    let images = ImageAssets::new();

    let spec = json!({
        "metadata": { "title": "S20 Light & Dark Charts" },
        "defaultPageSize": { "width": 460.0, "height": 280.0 },
        "themes": s20_chart_themes(true),
        "defaultTheme": "light",
        "pages": [
            {
                "type": "page",
                "id": "light-chart",
                "root": {
                    "type": "box",
                    "padding": { "top": 12.0, "right": 12.0, "bottom": 12.0, "left": 12.0 },
                    "child": {
                        "type": "chart",
                        "label": "light-rev",
                        "spec": {
                            "type": "timelineBars",
                            "categories": ["FY22", "FY23", "FY24E", "FY25E"],
                            "values": [120.0, -35.0, 180.0, 215.0],
                            "forecastStart": 2,
                            "axisLabel": "Revenue ($M)",
                            "valueFmt": "${:.0f}M"
                        }
                    }
                }
            },
            {
                "type": "page",
                "id": "dark-cjk-chart",
                "theme": "dark",
                "root": {
                    "type": "box",
                    "fill": { "type": "solid", "color": "bg" },
                    "padding": { "top": 12.0, "right": 12.0, "bottom": 12.0, "left": 12.0 },
                    "child": {
                        "type": "chart",
                        "label": "dark-cjk",
                        "spec": {
                            "type": "timelineBars",
                            "categories": ["中文", "测试"],
                            "values": [60.0, 150.0],
                            "forecastStart": 1,
                            "actualLabel": "中文",
                            "forecastLabel": "测试",
                            "axisLabel": "中文",
                            "valueFmt": "{:.0f}",
                            "yLim": { "min": 0.0, "max": 100.0 },
                            "legendLoc": "upperLeft"
                        }
                    }
                }
            }
        ]
    });

    let raw = serde_json::to_string(&spec).unwrap();
    let compiled_a = compile(&raw, &fonts, &images).unwrap();
    let compiled_b = compile(&raw, &fonts, &images).unwrap();
    assert!(
        compiled_a.diagnostics().is_empty(),
        "expected zero diagnostics on valid multi-page light/dark/CJK charts, got {:?}",
        compiled_a.diagnostics()
    );

    let pdf_a = compiled_a.emit_pdf().unwrap();
    let pdf_b = compiled_b.emit_pdf().unwrap();
    assert_eq!(
        pdf_a, pdf_b,
        "chart PDF emission must be bit-for-bit deterministic"
    );
    assert!(
        pdf_a.starts_with(b"%PDF-1.7"),
        "expected valid PDF 1.7 header"
    );

    let parsed = ParsedPdf::parse(&pdf_a);
    let pages = parsed.page_ids();
    assert_eq!(pages.len(), 2);

    // Page 1 (light): ASCII categories, value labels, ticks, axis label, and auto Actual/Forecast legend.
    let p1_text = parsed.extract_page_text(pages[0]);
    for expected in [
        "FY22",
        "FY25E",
        "$120M",
        "-$35M",
        "$215M",
        "Actual",
        "Forecast",
        "Revenue ($M)",
    ] {
        assert!(
            p1_text.contains(expected),
            "expected `{expected}` in page 1 extracted text: {p1_text:?}"
        );
    }

    // Page 2 (dark + CJK + clipped bars under yLim): CJK strings and clipped bar value label recover cleanly.
    let p2_text = parsed.extract_page_text(pages[1]);
    for expected in ["中文", "测试", "60", "150", "100"] {
        assert!(
            p2_text.contains(expected),
            "expected `{expected}` in page 2 extracted text: {p2_text:?}"
        );
    }
    // Clipped plot_box bars must emit PDF clipping path (`W`) on both pages.
    let p2_tokens = tokenize_content_stream(parsed.page_content_stream(pages[1]).as_bytes());
    assert!(
        p2_tokens
            .iter()
            .any(|tok| matches!(tok, StreamToken::Op(op) if op == "W")),
        "expected ClipRect (`W`) operator in page 2 chart content stream"
    );
}

#[test]
fn s21_scenario_7_end_to_end_multi_scenario_lines_marks_light_dark_cjk_markdown_debug_and_pdf() {
    use crate::{MarkdownOptions, MarkdownView};

    let mut fonts = default_latin_fonts();
    fonts.register(build_synthetic_cjk_font()).unwrap();
    let images = ImageAssets::new();

    // 1. Clean 3-page document:
    //    - Page 1 (light): `multiScenarioLines` with branching Historical/Bull/Base/Bear, clustered
    //      PAV endpoint labels, forecast zone, `referenceLine`, and `callout`.
    //    - Page 2 (dark): `timelineBars` with `referenceLine` and `callout` marks.
    //    - Page 3 (dark + CJK): `multiScenarioLines` with CJK series, categories, and marks.
    let clean_spec = json!({
        "metadata": { "title": "S21 Multi-Scenario & Marks" },
        "defaultPageSize": { "width": 500.0, "height": 300.0 },
        "themes": s20_chart_themes(true),
        "defaultTheme": "light",
        "pages": [
            {
                "type": "page",
                "id": "light-scenarios",
                "root": {
                    "type": "box",
                    "padding": { "top": 12.0, "right": 12.0, "bottom": 12.0, "left": 12.0 },
                    "child": {
                        "type": "chart",
                        "label": "scenario-lines",
                        "spec": {
                            "type": "multiScenarioLines",
                            "categories": ["FY22", "FY23", "FY24", "FY25E", "FY26E"],
                            "series": [
                                {
                                    "name": "Historical",
                                    "values": [80.0, 92.0, 100.0, null, null],
                                    "color": "ink"
                                },
                                {
                                    "name": "Bull",
                                    "values": [null, null, 100.0, 128.0, 152.0],
                                    "color": "#10b981",
                                    "lineStyle": "dashed",
                                    "marker": "triangleUp"
                                },
                                {
                                    "name": "Base",
                                    "values": [null, null, 100.0, 118.0, 150.5],
                                    "color": "accent"
                                },
                                {
                                    "name": "Bear",
                                    "values": [null, null, 100.0, 94.0, 88.0],
                                    "color": "#ef4444",
                                    "lineStyle": "dotted",
                                    "marker": "diamond"
                                }
                            ],
                            "forecastStart": 3,
                            "axisLabel": "Revenue ($M)",
                            "valueFmt": "${:.1f}M",
                            "marks": [
                                {
                                    "type": "referenceLine",
                                    "value": 165.0,
                                    "label": "Target $165M",
                                    "color": "#64748b",
                                    "lineStyle": "dashed"
                                },
                                {
                                    "type": "callout",
                                    "categoryIndex": 3,
                                    "value": 128.0,
                                    "text": "Launch",
                                    "color": "#10b981"
                                }
                            ]
                        }
                    }
                }
            },
            {
                "type": "page",
                "id": "dark-bars-marks",
                "theme": "dark",
                "root": {
                    "type": "box",
                    "fill": { "type": "solid", "color": "bg" },
                    "padding": { "top": 12.0, "right": 12.0, "bottom": 12.0, "left": 12.0 },
                    "child": {
                        "type": "chart",
                        "label": "marked-bars",
                        "spec": {
                            "type": "timelineBars",
                            "categories": ["Q1", "Q2", "Q3", "Q4E"],
                            "values": [40.0, 55.0, 62.0, 78.0],
                            "forecastStart": 3,
                            "axisLabel": "EBITDA ($M)",
                            "valueFmt": "${:.0f}M",
                            "legendLoc": "upperLeft",
                            "marks": [
                                {
                                    "type": "referenceLine",
                                    "value": 100.0,
                                    "label": "Plan $100M"
                                },
                                {
                                    "type": "callout",
                                    "categoryIndex": 1,
                                    "value": 55.0,
                                    "text": "Inflection"
                                }
                            ]
                        }
                    }
                }
            },
            {
                "type": "page",
                "id": "dark-cjk-lines",
                "theme": "dark",
                "root": {
                    "type": "box",
                    "fill": { "type": "solid", "color": "bg" },
                    "padding": { "top": 12.0, "right": 12.0, "bottom": 12.0, "left": 12.0 },
                    "child": {
                        "type": "chart",
                        "label": "cjk-lines",
                        "spec": {
                            "type": "multiScenarioLines",
                            "categories": ["中文", "测试"],
                            "series": [
                                {
                                    "name": "中文",
                                    "values": [40.0, 80.0]
                                }
                            ],
                            "valueFmt": "{:.0f}",
                            "marks": [
                                {
                                    "type": "referenceLine",
                                    "value": 100.0,
                                    "label": "测试"
                                },
                                {
                                    "type": "callout",
                                    "categoryIndex": 0,
                                    "value": 40.0,
                                    "text": "中文"
                                }
                            ]
                        }
                    }
                }
            }
        ]
    });

    let raw_clean = serde_json::to_string(&clean_spec).unwrap();
    let compiled_a = compile(&raw_clean, &fonts, &images).unwrap();
    let compiled_b = compile(&raw_clean, &fonts, &images).unwrap();
    assert!(
        compiled_a.diagnostics().is_empty(),
        "expected 0 diagnostics on valid S21 multi-page doc, got {:?}",
        compiled_a.diagnostics()
    );

    // Markdown audit reports `multiScenarioLines | plotBox: ...` and `timelineBars | plotBox: ...`.
    let md = compiled_a
        .to_markdown(MarkdownView::Layout, &MarkdownOptions::default())
        .unwrap();
    assert!(
        md.contains("multiScenarioLines | plotBox:"),
        "expected `multiScenarioLines | plotBox:` in layout markdown:\n{md}"
    );
    assert!(
        md.contains("timelineBars | plotBox:"),
        "expected `timelineBars | plotBox:` in layout markdown:\n{md}"
    );

    // Deterministic bit-for-bit identical valid PDF output with extracted label text.
    let pdf_a = compiled_a.emit_pdf().unwrap();
    let pdf_b = compiled_b.emit_pdf().unwrap();
    assert_eq!(pdf_a, pdf_b, "S21 PDF output must be bit-for-bit identical");
    assert!(pdf_a.starts_with(b"%PDF-1.7"));

    let parsed = ParsedPdf::parse(&pdf_a);
    let pages = parsed.page_ids();
    assert_eq!(pages.len(), 3);

    let p0_text = parsed.extract_page_text(pages[0]);
    for expected in [
        "FY22",
        "FY26E",
        "Historical",
        "Bull $152.0M",
        "Base $150.5M",
        "Bear $88.0M",
        "Target $165M",
        "Launch",
        "Revenue ($M)",
    ] {
        assert!(
            p0_text.contains(expected),
            "expected `{expected}` in page 1 text: {p0_text:?}"
        );
    }

    let p1_text = parsed.extract_page_text(pages[1]);
    for expected in [
        "Q1",
        "Q4E",
        "$78M",
        "Plan $100M",
        "Inflection",
        "EBITDA ($M)",
    ] {
        assert!(
            p1_text.contains(expected),
            "expected `{expected}` in page 2 text: {p1_text:?}"
        );
    }

    let p2_text = parsed.extract_page_text(pages[2]);
    for expected in ["中文", "测试", "80", "100"] {
        assert!(
            p2_text.contains(expected),
            "expected `{expected}` in page 3 CJK text: {p2_text:?}"
        );
    }

    // Debug PDF emits deterministically on clean doc.
    let dbg_clean_a = compiled_a
        .emit_debug_pdf(&DebugPdfOptions::default())
        .unwrap();
    let dbg_clean_b = compiled_b
        .emit_debug_pdf(&DebugPdfOptions::default())
        .unwrap();
    assert_eq!(dbg_clean_a, dbg_clean_b);

    // 2. Failing doc: Page 1 has `CHART_LABEL_COLLISION` (overcrowded endpoint labels on short chart),
    //    Page 2 has `MISSING_GLYPH` inside mark/series labels under Latin-only fonts.
    //    `emit_pdf()` blocks with `EmitBlocked`, while `emit_debug_pdf()` renders cleanly.
    let latin_only = default_latin_fonts();
    let failing_spec = json!({
        "metadata": { "title": "S21 Failing Diagnostics" },
        "defaultPageSize": { "width": 380.0, "height": 220.0 },
        "themes": s20_chart_themes(false),
        "defaultTheme": "light",
        "pages": [
            {
                "type": "page",
                "id": "line-collision",
                "root": {
                    "type": "box",
                    "width": 340.0,
                    "height": 92.0,
                    "child": {
                        "type": "chart",
                        "label": "crowded-lines",
                        "spec": {
                            "type": "multiScenarioLines",
                            "categories": ["Q1", "Q2"],
                            "series": [
                                { "name": "S1", "values": [50.0, 50.1] },
                                { "name": "S2", "values": [50.0, 50.2] },
                                { "name": "S3", "values": [50.0, 50.3] },
                                { "name": "S4", "values": [50.0, 50.4] },
                                { "name": "S5", "values": [50.0, 50.5] },
                                { "name": "S6", "values": [50.0, 50.6] },
                                { "name": "S7", "values": [50.0, 50.7] },
                                { "name": "S8", "values": [50.0, 50.8] },
                                { "name": "S9", "values": [50.0, 50.9] }
                            ]
                        }
                    }
                }
            },
            {
                "type": "page",
                "id": "mark-missing-glyph",
                "root": {
                    "type": "chart",
                    "label": "missing-glyph-chart",
                    "spec": {
                        "type": "multiScenarioLines",
                        "categories": ["Q1", "Q2"],
                        "series": [
                            { "name": "乐观", "values": [10.0, 20.0] }
                        ],
                        "marks": [
                            { "type": "referenceLine", "value": 25.0, "label": "目标" },
                            { "type": "callout", "categoryIndex": 0, "value": 10.0, "text": "峰值" }
                        ]
                    }
                }
            }
        ]
    });

    let compiled_fail = compile(
        &serde_json::to_string(&failing_spec).unwrap(),
        &latin_only,
        &images,
    )
    .unwrap();
    let diags = compiled_fail.diagnostics();
    assert!(
        diags
            .iter()
            .any(|d| d.code == DiagnosticCode::ChartLabelCollision
                && d.page == std::num::NonZeroU32::new(1)),
        "expected CHART_LABEL_COLLISION on page 1, got {diags:?}"
    );
    assert!(
        diags
            .iter()
            .any(|d| d.code == DiagnosticCode::MissingGlyph
                && d.page == std::num::NonZeroU32::new(2)),
        "expected lifted MISSING_GLYPH on page 2 from series/mark labels, got {diags:?}"
    );
    assert!(matches!(
        compiled_fail.emit_pdf(),
        Err(F10Error::EmitBlocked {
            target: crate::error::EmitTarget::Pdf,
            error_count,
        }) if error_count.get() >= 2
    ));

    let dbg_fail_a = compiled_fail
        .emit_debug_pdf(&DebugPdfOptions::default())
        .unwrap();
    let dbg_fail_b = compiled_fail
        .emit_debug_pdf(&DebugPdfOptions::default())
        .unwrap();
    assert_eq!(dbg_fail_a, dbg_fail_b);
    let parsed_dbg = ParsedPdf::parse(&dbg_fail_a);
    let dbg_pages = parsed_dbg.page_ids();
    assert_eq!(dbg_pages.len(), 2);
    assert!(
        parsed_dbg
            .extract_page_text(dbg_pages[0])
            .contains("CHART_LABEL_COLLISION")
    );
    assert!(
        parsed_dbg
            .extract_page_text_allowing_notdef(dbg_pages[1])
            .contains("MISSING_GLYPH")
    );
}

#[test]
fn stacked_timeline_bars_scenario_8_light_dark_cjk_markdown_deterministic_pdf_and_debug() {
    use crate::{MarkdownOptions, MarkdownView};

    let mut fonts = default_latin_fonts();
    fonts.register(build_synthetic_cjk_font()).unwrap();
    let images = ImageAssets::new();

    let spec = json!({
        "metadata": { "title": "Stacked Timeline Bars E2E" },
        "defaultPageSize": { "width": 500.0, "height": 300.0 },
        "themes": s20_chart_themes(true),
        "defaultTheme": "light",
        "pages": [
            {
                "type": "page",
                "id": "light-stacked",
                "root": {
                    "type": "box",
                    "padding": { "top": 12.0, "right": 12.0, "bottom": 12.0, "left": 12.0 },
                    "child": {
                        "type": "chart",
                        "label": "light-mix",
                        "spec": {
                            "type": "stackedTimelineBars",
                            "categories": ["FY22", "FY23", "FY24E", "FY25E"],
                            "series": [
                                { "name": "Core", "values": [40.0, 50.0, 60.0, 75.0], "color": "accent" },
                                { "name": "Cloud", "values": [20.0, 30.0, 45.0, 60.0] },
                                { "name": "Rebates", "values": [-5.0, -8.0, 0.0, -10.0] }
                            ],
                            "forecastStart": 2,
                            "axisLabel": "Revenue ($M)",
                            "valueFmt": "${:.0f}M",
                            "marks": [
                                { "type": "referenceLine", "value": 120.0, "label": "Target", "lineStyle": "dashed" },
                                { "type": "callout", "categoryIndex": 3, "value": 135.0, "text": "Peak" }
                            ]
                        }
                    }
                }
            },
            {
                "type": "page",
                "id": "dark-stacked",
                "theme": "dark",
                "root": {
                    "type": "box",
                    "fill": { "type": "solid", "color": "bg" },
                    "padding": { "top": 12.0, "right": 12.0, "bottom": 12.0, "left": 12.0 },
                    "child": {
                        "type": "chart",
                        "label": "dark-cjk-mix",
                        "spec": {
                            "type": "stackedTimelineBars",
                            "categories": ["中文", "测试"],
                            "series": [
                                { "name": "中文", "values": [35.0, 55.0] },
                                { "name": "测试", "values": [15.0, -10.0] }
                            ],
                            "valueFmt": "{:.0f}"
                        }
                    }
                }
            }
        ]
    });

    let raw = serde_json::to_string(&spec).unwrap();
    let compiled_a = compile(&raw, &fonts, &images).unwrap();
    let compiled_b = compile(&raw, &fonts, &images).unwrap();
    assert!(
        compiled_a.diagnostics().is_empty(),
        "unexpected diagnostics: {:?}",
        compiled_a.diagnostics()
    );

    let md = compiled_a
        .to_markdown(MarkdownView::Layout, &MarkdownOptions::default())
        .unwrap();
    assert_eq!(md.matches("| stackedTimelineBars | plotBox:").count(), 2);

    let pdf_a = compiled_a.emit_pdf().unwrap();
    let pdf_b = compiled_b.emit_pdf().unwrap();
    assert_eq!(pdf_a, pdf_b, "repeated emit_pdf() must be byte-identical");
    assert!(pdf_a.starts_with(b"%PDF-1.7"));

    let parsed = ParsedPdf::parse(&pdf_a);
    let pages = parsed.page_ids();
    assert_eq!(pages.len(), 2);
    let p0_text = parsed.extract_page_text(pages[0]);
    for expected in [
        "Core", "Cloud", "Rebates", "$55M", "$72M", "$105M", "$125M", "Target", "Peak",
    ] {
        assert!(
            p0_text.contains(expected),
            "missing `{expected}` in page 1: {p0_text:?}"
        );
    }
    let p1_text = parsed.extract_page_text(pages[1]);
    for expected in ["中文", "测试", "50", "45"] {
        assert!(
            p1_text.contains(expected),
            "missing `{expected}` in page 2: {p1_text:?}"
        );
    }

    let dbg_a = compiled_a
        .emit_debug_pdf(&DebugPdfOptions::default())
        .unwrap();
    let dbg_b = compiled_b
        .emit_debug_pdf(&DebugPdfOptions::default())
        .unwrap();
    assert_eq!(dbg_a, dbg_b);
    assert!(dbg_a.starts_with(b"%PDF-1.7"));
}

#[test]
fn grouped_bars_scenario_9_light_dark_cjk_markdown_deterministic_pdf_and_debug() {
    use crate::{MarkdownOptions, MarkdownView};

    let mut fonts = default_latin_fonts();
    fonts.register(build_synthetic_cjk_font()).unwrap();
    let images = ImageAssets::new();

    let spec = json!({
        "metadata": { "title": "Grouped Bars E2E" },
        "defaultPageSize": { "width": 520.0, "height": 300.0 },
        "themes": s20_chart_themes(true),
        "defaultTheme": "light",
        "pages": [
            {
                "type": "page",
                "id": "light-grouped",
                "root": {
                    "type": "box",
                    "padding": { "top": 12.0, "right": 12.0, "bottom": 12.0, "left": 12.0 },
                    "child": {
                        "type": "chart",
                        "label": "light-cluster",
                        "spec": {
                            "type": "groupedBars",
                            "categories": ["North", "South", "EMEA"],
                            "series": [
                                { "name": "FY23", "values": [40.0, 50.0, 62.0], "color": "accent" },
                                { "name": "FY24", "values": [48.0, -12.0, 78.0] }
                            ],
                            "axisLabel": "Revenue ($M)",
                            "valueFmt": "${:.0f}M",
                            "marks": [
                                { "type": "referenceLine", "value": 70.0, "label": "Target", "lineStyle": "dashed" },
                                { "type": "callout", "categoryIndex": 2, "value": 78.0, "text": "Leader" }
                            ]
                        }
                    }
                }
            },
            {
                "type": "page",
                "id": "dark-grouped",
                "theme": "dark",
                "root": {
                    "type": "box",
                    "fill": { "type": "solid", "color": "bg" },
                    "padding": { "top": 12.0, "right": 12.0, "bottom": 12.0, "left": 12.0 },
                    "child": {
                        "type": "chart",
                        "label": "dark-cjk",
                        "spec": {
                            "type": "groupedBars",
                            "categories": ["中文", "测试"],
                            "series": [
                                { "name": "中文", "values": [35.0, 55.0] },
                                { "name": "测试", "values": [15.0, -10.0] }
                            ],
                            "valueFmt": "{:.0f}"
                        }
                    }
                }
            }
        ]
    });

    let raw = serde_json::to_string(&spec).unwrap();
    let compiled_a = compile(&raw, &fonts, &images).unwrap();
    let compiled_b = compile(&raw, &fonts, &images).unwrap();
    assert!(
        compiled_a.diagnostics().is_empty(),
        "unexpected diagnostics: {:?}",
        compiled_a.diagnostics()
    );

    let md = compiled_a
        .to_markdown(MarkdownView::Layout, &MarkdownOptions::default())
        .unwrap();
    assert_eq!(md.matches("| groupedBars | plotBox:").count(), 2);

    let pdf_a = compiled_a.emit_pdf().unwrap();
    let pdf_b = compiled_b.emit_pdf().unwrap();
    assert_eq!(pdf_a, pdf_b, "repeated emit_pdf() must be byte-identical");
    assert!(pdf_a.starts_with(b"%PDF-1.7"));

    let parsed = ParsedPdf::parse(&pdf_a);
    let pages = parsed.page_ids();
    assert_eq!(pages.len(), 2);
    let p0_text = parsed.extract_page_text(pages[0]);
    for expected in [
        "FY23", "FY24", "$40M", "$48M", "$50M", "-$12M", "$62M", "$78M", "Target", "Leader",
    ] {
        assert!(
            p0_text.contains(expected),
            "missing `{expected}` in page 1: {p0_text:?}"
        );
    }
    let p1_text = parsed.extract_page_text(pages[1]);
    for expected in ["中文", "测试", "35", "15", "55", "-10"] {
        assert!(
            p1_text.contains(expected),
            "missing `{expected}` in page 2: {p1_text:?}"
        );
    }

    let dbg_a = compiled_a
        .emit_debug_pdf(&DebugPdfOptions::default())
        .unwrap();
    let dbg_b = compiled_b
        .emit_debug_pdf(&DebugPdfOptions::default())
        .unwrap();
    assert_eq!(dbg_a, dbg_b);
    assert!(dbg_a.starts_with(b"%PDF-1.7"));
}

#[test]
fn c02_scenario_8_variance_bridge_scoped_theme_markdown_deterministic_pdf_and_dotted_connectors() {
    use crate::{MarkdownOptions, MarkdownView};

    let fonts = default_latin_fonts();
    let images = ImageAssets::new();

    let spec = json!({
        "metadata": { "title": "Variance Bridge E2E" },
        "defaultPageSize": { "width": 520.0, "height": 300.0 },
        "themes": s20_chart_themes(false),
        "defaultTheme": "light",
        "pages": [
            {
                "type": "page",
                "id": "light-bridge",
                "root": {
                    "type": "box",
                    "padding": { "top": 12.0, "right": 12.0, "bottom": 12.0, "left": 12.0 },
                    "child": {
                        "type": "chart",
                        "label": "vb-light",
                        "spec": {
                            "type": "varianceBridge",
                            "steps": [
                                { "label": "FY25", "kind": "total", "value": 100.0 },
                                { "label": "Vol", "kind": "delta", "value": 30.0 },
                                { "label": "Mix", "kind": "delta", "value": -12.0 },
                                { "label": "FY26", "kind": "total", "value": 118.0 }
                            ],
                            "axisLabel": "EBITDA ($M)",
                            "valueFmt": "${:,.0f}M",
                            "legendLoc": "top",
                            "totalLabel": "Totals",
                            "positiveLabel": "Gains",
                            "negativeLabel": "Drags",
                            "marks": [
                                { "type": "referenceLine", "value": 110.0, "label": "Plan", "lineStyle": "dashed" }
                            ]
                        }
                    }
                }
            },
            {
                "type": "page",
                "id": "scoped-dark-bridge",
                "root": {
                    "type": "box",
                    "theme": "dark",
                    "fill": { "type": "solid", "color": "bg" },
                    "padding": { "top": 12.0, "right": 12.0, "bottom": 12.0, "left": 12.0 },
                    "child": {
                        "type": "chart",
                        "label": "vb-dark-scoped",
                        "spec": {
                            "type": "varianceBridge",
                            "steps": [
                                { "label": "Base", "kind": "total", "value": 80.0 },
                                { "label": "FX", "kind": "delta", "value": -15.0 },
                                { "label": "Price", "kind": "delta", "value": 25.0 },
                                { "label": "End", "kind": "total", "value": 90.0 }
                            ],
                            "totalColor": "accent",
                            "valueFmt": "${:,.0f}M"
                        }
                    }
                }
            }
        ]
    });

    let raw = serde_json::to_string(&spec).unwrap();
    let compiled_a = compile(&raw, &fonts, &images).unwrap();
    let compiled_b = compile(&raw, &fonts, &images).unwrap();
    assert!(
        compiled_a.diagnostics().is_empty(),
        "unexpected diagnostics: {:?}",
        compiled_a.diagnostics()
    );

    let md = compiled_a
        .to_markdown(MarkdownView::Layout, &MarkdownOptions::default())
        .unwrap();
    assert_eq!(md.matches("| varianceBridge | plotBox: ").count(), 2);

    let pdf_a = compiled_a.emit_pdf().unwrap();
    let pdf_b = compiled_b.emit_pdf().unwrap();
    assert_eq!(pdf_a, pdf_b, "repeated emit_pdf() must be byte-identical");
    assert!(pdf_a.starts_with(b"%PDF-1.7"));

    let parsed = ParsedPdf::parse(&pdf_a);
    let pages = parsed.page_ids();
    assert_eq!(pages.len(), 2);

    let p0_text = parsed.extract_page_text(pages[0]);
    for expected in [
        "FY25", "Vol", "Mix", "FY26", "$100M", "+$30M", "-$12M", "$118M", "Totals", "Gains",
        "Drags", "Plan",
    ] {
        assert!(
            p0_text.contains(expected),
            "missing `{expected}` in page 1: {p0_text:?}"
        );
    }

    // Exactly 3 horizontal dotted 0.5pt connector strokes (`[w 2w] = [0.5, 1.0]`, phase `0.0`) appear on each emitted page.
    let count_dotted_connectors = |page_id| -> usize {
        extract_page_stroked_segments(&parsed, page_id)
            .into_iter()
            .filter(|s| {
                (s.y1 - s.y2).abs() < 0.001
                    && (s.x2 - s.x1).abs() > 1.0
                    && (s.line_width - 0.75).abs() < 0.001
                    && s.dash.as_ref().is_some_and(|(arr, phase)| {
                        arr.len() == 2
                            && (arr[0] - 0.75).abs() < 0.001
                            && (arr[1] - 1.5).abs() < 0.001
                            && phase.abs() < 0.001
                    })
            })
            .count()
    };
    assert_eq!(
        count_dotted_connectors(pages[0]),
        3,
        "expected 3 horizontal dotted 0.75pt connector strokes on page 1"
    );
    assert_eq!(
        count_dotted_connectors(pages[1]),
        3,
        "expected 3 horizontal dotted 0.75pt connector strokes on page 2"
    );
    let p1_text = parsed.extract_page_text(pages[1]);
    for expected in [
        "Base", "FX", "Price", "End", "$80M", "-$15M", "+$25M", "$90M",
    ] {
        assert!(
            p1_text.contains(expected),
            "missing `{expected}` in page 2: {p1_text:?}"
        );
    }
}

#[test]
fn c07_scenario_10_combo_chart_light_dark_deterministic_pdf_and_debug() {
    let fonts = default_latin_fonts();
    let images = ImageAssets::new();

    let spec = json!({
        "metadata": { "title": "C07 Line Overlay Combo E2E" },
        "defaultPageSize": { "width": 540.0, "height": 320.0 },
        "themes": s20_chart_themes(false),
        "defaultTheme": "light",
        "pages": [
            {
                "type": "page",
                "id": "light-combo",
                "root": {
                    "type": "box",
                    "padding": { "top": 12.0, "right": 12.0, "bottom": 12.0, "left": 12.0 },
                    "child": {
                        "type": "chart",
                        "label": "rev-margin-light",
                        "spec": {
                            "type": "timelineBars",
                            "categories": ["FY22", "FY23", "FY24E", "FY25E"],
                            "values": [120.0, 145.0, 180.0, 215.0],
                            "forecastStart": 2,
                            "axisLabel": "Revenue ($M)",
                            "valueFmt": "${:.0f}M",
                            "showValues": false,
                            "marks": [
                                {
                                    "type": "lineOverlay",
                                    "values": [110.0, null, 175.0, 200.0],
                                    "axis": { "type": "primary" },
                                    "label": "Prior Plan",
                                    "color": "ink",
                                    "lineStyle": "dashed"
                                },
                                {
                                    "type": "lineOverlay",
                                    "values": [0.22, 0.25, 0.29, 0.32],
                                    "axis": {
                                        "type": "secondary",
                                        "axisLabel": "EBITDA Margin (%)",
                                        "valueFmt": "{:.0%}",
                                        "yLim": { "min": 0.0, "max": 0.45 }
                                    },
                                    "label": "EBITDA Margin",
                                    "color": "#b45309",
                                    "showValues": true
                                }
                            ]
                        }
                    }
                }
            },
            {
                "type": "page",
                "id": "dark-combo",
                "theme": "dark",
                "root": {
                    "type": "box",
                    "fill": { "type": "solid", "color": "bg" },
                    "padding": { "top": 12.0, "right": 12.0, "bottom": 12.0, "left": 12.0 },
                    "child": {
                        "type": "chart",
                        "label": "rev-margin-dark",
                        "spec": {
                            "type": "groupedBars",
                            "categories": ["Q1", "Q2", "Q3", "Q4"],
                            "series": [
                                { "name": "FY24", "values": [40.0, 48.0, 52.0, 60.0], "color": "accent" },
                                { "name": "FY25", "values": [46.0, 55.0, 63.0, 74.0] }
                            ],
                            "axisLabel": "Revenue ($M)",
                            "valueFmt": "${:.0f}M",
                            "showValues": false,
                            "marks": [
                                {
                                    "type": "lineOverlay",
                                    "values": [0.18, 0.21, 0.24, 0.27],
                                    "axis": {
                                        "type": "secondary",
                                        "axisLabel": "Margin (%)",
                                        "valueFmt": "{:.0%}",
                                        "yLim": { "min": 0.0, "max": 0.4 }
                                    },
                                    "label": "Margin",
                                    "showValues": true
                                }
                            ]
                        }
                    }
                }
            }
        ]
    });

    let raw = serde_json::to_string(&spec).unwrap();
    let compiled_a = compile(&raw, &fonts, &images).unwrap();
    let compiled_b = compile(&raw, &fonts, &images).unwrap();
    assert!(
        compiled_a.diagnostics().is_empty(),
        "unexpected diagnostics on combo doc: {:?}",
        compiled_a.diagnostics()
    );

    let pdf_a = compiled_a.emit_pdf().unwrap();
    let pdf_b = compiled_b.emit_pdf().unwrap();
    assert_eq!(pdf_a, pdf_b, "combo chart emit_pdf() must be deterministic");
    assert!(pdf_a.starts_with(b"%PDF-1.7"));

    let dbg_a = compiled_a
        .emit_debug_pdf(&DebugPdfOptions::default())
        .unwrap();
    let dbg_b = compiled_b
        .emit_debug_pdf(&DebugPdfOptions::default())
        .unwrap();
    assert_eq!(dbg_a, dbg_b, "combo chart debug PDF must be deterministic");
    assert!(dbg_a.starts_with(b"%PDF-1.7"));

    let parsed = ParsedPdf::parse(&pdf_a);
    let pages = parsed.page_ids();
    assert_eq!(pages.len(), 2);

    let p0_text = parsed.extract_page_text(pages[0]);
    for expected in [
        "Revenue ($M)",
        "EBITDA Margin (%)",
        "Prior Plan",
        "EBITDA Margin",
        "22%",
        "25%",
        "29%",
        "32%",
    ] {
        assert!(
            p0_text.contains(expected),
            "missing `{expected}` on light combo page: {p0_text:?}"
        );
    }

    let p1_text = parsed.extract_page_text(pages[1]);
    for expected in [
        "Revenue ($M)",
        "Margin (%)",
        "FY24",
        "FY25",
        "Margin",
        "18%",
        "27%",
    ] {
        assert!(
            p1_text.contains(expected),
            "missing `{expected}` on dark combo page: {p1_text:?}"
        );
    }
}
