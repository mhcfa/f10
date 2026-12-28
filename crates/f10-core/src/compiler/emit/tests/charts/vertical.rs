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

#[test]
fn category_line_pdf_debug_and_pptx_deterministic_emission() {
    let fonts = default_latin_fonts();
    let images = ImageAssets::new();
    let build_spec = |with_marks: bool| {
        let tb_marks = if with_marks {
            json!([
                {
                    "type": "categoryLine",
                    "categoryIndex": 2,
                    "position": "start",
                    "label": "Pricing Reset",
                    "labelPlacement": "inline",
                    "color": "#E11D48",
                    "lineStyle": "dashed"
                },
                {
                    "type": "categoryLine",
                    "categoryIndex": 3,
                    "position": "end",
                    "label": "Year-End Cutoff",
                    "labelPlacement": "legend",
                    "color": "#0D9488",
                    "lineStyle": "dotted"
                }
            ])
        } else {
            json!([])
        };
        let ff_marks = if with_marks {
            json!([
                {
                    "type": "categoryLine",
                    "categoryIndex": 1,
                    "position": "start",
                    "label": "Intrinsic vs Market",
                    "labelPlacement": "inline",
                    "color": "#D97706",
                    "lineStyle": "solid"
                },
                {
                    "type": "categoryLine",
                    "categoryIndex": 1,
                    "position": "end",
                    "label": "Floor Cutoff",
                    "labelPlacement": "inline",
                    "color": "#7C3AED",
                    "lineStyle": "dashed"
                }
            ])
        } else {
            json!([])
        };
        json!({
            "metadata": { "title": "CategoryLine Vertical & Horizontal" },
            "defaultPageSize": { "width": 480.0, "height": 260.0 },
            "themes": s20_chart_themes(false),
            "defaultTheme": "light",
            "pages": [
                {
                    "type": "page",
                    "id": "vertical-cat-line",
                    "root": {
                        "type": "chart",
                        "label": "tb-cat-line",
                        "spec": {
                            "type": "timelineBars",
                            "categories": ["Q1", "Q2", "Q3", "Q4"],
                            "values": [32.0, 48.0, 44.0, 62.0],
                            "axisLabel": "Revenue ($M)",
                            "valueFmt": "${:.0f}M",
                            "marks": tb_marks
                        }
                    }
                },
                {
                    "type": "page",
                    "id": "horizontal-cat-line",
                    "theme": "dark",
                    "root": {
                        "type": "box",
                        "fill": { "type": "solid", "color": "bg" },
                        "child": {
                            "type": "chart",
                            "label": "ff-cat-line",
                            "spec": {
                                "type": "footballField",
                                "ranges": [
                                    { "label": "DCF", "low": 40.0, "high": 65.0, "midpoint": 52.0 },
                                    { "label": "Trading Comps", "low": 35.0, "high": 58.0, "midpoint": 46.0 }
                                ],
                                "axisLabel": "Implied Share Price ($)",
                                "valueFmt": "${:.0f}",
                                "marks": ff_marks
                            }
                        }
                    }
                }
            ]
        })
    };

    let raw = serde_json::to_string(&build_spec(true)).unwrap();
    let compiled_a = compile(&raw, &fonts, &images).unwrap();
    let compiled_b = compile(&raw, &fonts, &images).unwrap();
    assert!(
        compiled_a.diagnostics().is_empty(),
        "unexpected diagnostics on categoryLine doc: {:?}",
        compiled_a.diagnostics()
    );

    let pdf_a = compiled_a.emit_pdf().unwrap();
    let pdf_b = compiled_b.emit_pdf().unwrap();
    assert_eq!(
        pdf_a, pdf_b,
        "categoryLine PDF emission must be deterministic"
    );
    assert!(pdf_a.starts_with(b"%PDF-1.7"));

    let dbg_a = compiled_a
        .emit_debug_pdf(&DebugPdfOptions::default())
        .unwrap();
    let dbg_b = compiled_b
        .emit_debug_pdf(&DebugPdfOptions::default())
        .unwrap();
    assert_eq!(dbg_a, dbg_b, "categoryLine debug PDF must be deterministic");
    assert!(dbg_a.starts_with(b"%PDF-1.7"));

    let parsed = ParsedPdf::parse(&pdf_a);
    let pages = parsed.page_ids();
    assert_eq!(pages.len(), 2);
    let p0_text = parsed.extract_page_text(pages[0]);
    for expected in ["Pricing Reset", "Year-End Cutoff", "$32M", "$62M"] {
        assert!(
            p0_text.contains(expected),
            "missing `{expected}` on vertical categoryLine PDF page: {p0_text:?}"
        );
    }
    let p1_text = parsed.extract_page_text(pages[1]);
    for expected in [
        "Intrinsic vs Market",
        "Floor Cutoff",
        "DCF",
        "Trading Comps",
        "$40",
        "$65",
    ] {
        assert!(
            p1_text.contains(expected),
            "missing `{expected}` on horizontal categoryLine PDF page: {p1_text:?}"
        );
    }

    #[cfg(feature = "pptx")]
    {
        use crate::PptxOptions;
        use crate::pptx_inspector::{ParsedPptx, XmlElement};

        let pptx_a = compiled_a.emit_pptx(&PptxOptions::default()).unwrap();
        let pptx_b = compiled_b.emit_pptx(&PptxOptions::default()).unwrap();
        assert_eq!(
            pptx_a, pptx_b,
            "categoryLine PPTX emission must be deterministic"
        );
        let parsed_pptx = ParsedPptx::parse_and_validate(&pptx_a)
            .expect("categoryLine PPTX must pass full ZIP/OPC/XSD validation");

        let baseline_raw = serde_json::to_string(&build_spec(false)).unwrap();
        let baseline_compiled = compile(&baseline_raw, &fonts, &images).unwrap();
        let baseline_pptx = baseline_compiled
            .emit_pptx(&PptxOptions::default())
            .unwrap();
        let parsed_baseline = ParsedPptx::parse_and_validate(&baseline_pptx).unwrap();

        fn cxn_style(cxn: &XmlElement) -> (&str, &str, i64, i64) {
            let (_, _, cx, cy) = cxn.sp_pr_xfrm().expect("connector xfrm");
            let ln = cxn
                .child("p:spPr")
                .expect("connector spPr")
                .child("a:ln")
                .expect("connector ln");
            let color = ln
                .descendants_named("a:srgbClr")
                .first()
                .and_then(|n| n.attr("val"))
                .expect("connector srgbClr");
            let dash = ln
                .child("a:prstDash")
                .and_then(|n| n.attr("val"))
                .expect("connector prstDash");
            (color, dash, cx, cy)
        }

        // Slide 1: vertical categoryLine connectors (cx == 0, cy > 0) exclude horizontal legend
        // swatches and survive outer-right `position: "end"` clipping; baseline has 0 such colors.
        let s1_groups = parsed_pptx.slide_groups(1).unwrap();
        assert_eq!(s1_groups.len(), 1);
        let s1_text = s1_groups[0].text_content();
        assert!(
            s1_text.contains("Pricing Reset") && s1_text.contains("Year-End Cutoff"),
            "missing vertical categoryLine labels in PPTX slide 1: {s1_text:?}"
        );
        let s1_vert_cxns: Vec<(&str, &str)> = s1_groups[0]
            .descendants_named("p:cxnSp")
            .into_iter()
            .map(cxn_style)
            .filter(|&(_, _, cx, cy)| cx == 0 && cy > 0)
            .map(|(color, dash, _, _)| (color, dash))
            .collect();
        assert!(
            s1_vert_cxns.contains(&("E11D48", "dash")),
            "expected vertical dashed categoryLine connector #E11D48 on slide 1, got {s1_vert_cxns:?}"
        );
        assert!(
            s1_vert_cxns.contains(&("0D9488", "sysDot")),
            "expected outer-end vertical dotted categoryLine connector #0D9488 on slide 1, got {s1_vert_cxns:?}"
        );
        let s1_base_groups = parsed_baseline.slide_groups(1).unwrap();
        let s1_base_colors: Vec<&str> = s1_base_groups[0]
            .descendants_named("p:cxnSp")
            .into_iter()
            .map(cxn_style)
            .map(|(color, _, _, _)| color)
            .collect();
        assert!(
            !s1_base_colors.contains(&"E11D48") && !s1_base_colors.contains(&"0D9488"),
            "no-marks baseline slide 1 must emit zero connectors with categoryLine colors: {s1_base_colors:?}"
        );

        // Slide 2: horizontal categoryLine connectors (cy == 0, cx > 0) including outer-bottom
        // `position: "end"`; baseline has 0 such colors.
        let s2_groups = parsed_pptx.slide_groups(2).unwrap();
        assert_eq!(s2_groups.len(), 1);
        let s2_text = s2_groups[0].text_content();
        assert!(
            s2_text.contains("Intrinsic vs Market")
                && s2_text.contains("Floor Cutoff")
                && s2_text.contains("DCF"),
            "missing horizontal categoryLine labels in PPTX slide 2: {s2_text:?}"
        );
        let s2_horiz_cxns: Vec<(&str, &str)> = s2_groups[0]
            .descendants_named("p:cxnSp")
            .into_iter()
            .map(cxn_style)
            .filter(|&(_, _, cx, cy)| cy == 0 && cx > 0)
            .map(|(color, dash, _, _)| (color, dash))
            .collect();
        assert!(
            s2_horiz_cxns.contains(&("D97706", "solid")),
            "expected horizontal solid categoryLine connector #D97706 on slide 2, got {s2_horiz_cxns:?}"
        );
        assert!(
            s2_horiz_cxns.contains(&("7C3AED", "dash")),
            "expected outer-end horizontal dashed categoryLine connector #7C3AED on slide 2, got {s2_horiz_cxns:?}"
        );
        let s2_base_groups = parsed_baseline.slide_groups(2).unwrap();
        let s2_base_colors: Vec<&str> = s2_base_groups[0]
            .descendants_named("p:cxnSp")
            .into_iter()
            .map(cxn_style)
            .map(|(color, _, _, _)| color)
            .collect();
        assert!(
            !s2_base_colors.contains(&"D97706") && !s2_base_colors.contains(&"7C3AED"),
            "no-marks baseline slide 2 must emit zero connectors with categoryLine colors: {s2_base_colors:?}"
        );

        // Multi-viewport regression sweep across widths/heights confirming outer-end
        // vertical and horizontal `categoryLine` connectors survive PPTX emission.
        for (w, h) in [
            (360.0, 220.0),
            (400.0, 240.0),
            (440.0, 260.0),
            (512.0, 290.0),
            (540.0, 310.0),
        ] {
            let mut sweep_spec = build_spec(true);
            sweep_spec["defaultPageSize"] = json!({ "width": w, "height": h });
            let sweep_raw = serde_json::to_string(&sweep_spec).unwrap();
            let sweep_compiled = compile(&sweep_raw, &fonts, &images).unwrap();
            assert!(
                sweep_compiled.diagnostics().is_empty(),
                "sweep ({w}x{h}) unexpected diagnostics: {:?}",
                sweep_compiled.diagnostics()
            );
            let sweep_pptx = sweep_compiled.emit_pptx(&PptxOptions::default()).unwrap();
            let sweep_parsed = ParsedPptx::parse_and_validate(&sweep_pptx).unwrap();
            let v_cxns: Vec<(&str, &str)> = sweep_parsed.slide_groups(1).unwrap()[0]
                .descendants_named("p:cxnSp")
                .into_iter()
                .map(cxn_style)
                .filter(|&(_, _, cx, cy)| cx == 0 && cy > 0)
                .map(|(color, dash, _, _)| (color, dash))
                .collect();
            assert!(
                v_cxns.contains(&("0D9488", "sysDot")),
                "sweep ({w}x{h}): outer-end vertical categoryLine #0D9488 dropped from PPTX: {v_cxns:?}"
            );
            let h_cxns: Vec<(&str, &str)> = sweep_parsed.slide_groups(2).unwrap()[0]
                .descendants_named("p:cxnSp")
                .into_iter()
                .map(cxn_style)
                .filter(|&(_, _, cx, cy)| cy == 0 && cx > 0)
                .map(|(color, dash, _, _)| (color, dash))
                .collect();
            assert!(
                h_cxns.contains(&("7C3AED", "dash")),
                "sweep ({w}x{h}): outer-end horizontal categoryLine #7C3AED dropped from PPTX: {h_cxns:?}"
            );
        }

        // Direct E2E reproduction for f32 rounding-up plot_box.right() / plot_box.bottom()
        // (crossing the 256pt exponent boundary so (x + w) as f32 > f64::from(x) + f64::from(w)).
        let mut edge_themes = s20_chart_themes(false);
        edge_themes["light"]["chart"]["typography"]["regular"] =
            json!({ "tickSize": 8.0, "axisLabelSize": 8.5, "valueSize": 8.0, "legendSize": 8.0 });
        let edge_spec = json!({
            "defaultPageSize": { "width": 300.0, "height": 318.0 },
            "themes": edge_themes,
            "defaultTheme": "light",
            "pages": [
                {
                    "type": "page",
                    "id": "edge-vertical",
                    "root": {
                        "type": "chart",
                        "spec": {
                            "type": "timelineBars",
                            "categories": ["Q1", "Q2", "Q3", "Q4"],
                            "values": [20.0, 45.0, 60.0, 85.0],
                            "valueFmt": "${:.1f}M",
                            "yLim": { "min": 0.0, "max": 100.0 },
                            "showValues": false,
                            "legendLoc": "none",
                            "marks": [
                                {
                                    "type": "categoryLine",
                                    "categoryIndex": 3,
                                    "position": "end",
                                    "color": "#0D9488",
                                    "lineStyle": "dotted"
                                }
                            ]
                        }
                    }
                },
                {
                    "type": "page",
                    "id": "edge-horizontal",
                    "root": {
                        "type": "chart",
                        "spec": {
                            "type": "horizontalBars",
                            "categories": ["Alpha", "Beta", "Gamma"],
                            "values": [20.0, 45.0, 35.0],
                            "axisLabel": "Revenue ($M)",
                            "showValues": false,
                            "legendLoc": "top",
                            "marks": [
                                {
                                    "type": "categoryLine",
                                    "categoryIndex": 2,
                                    "position": "end",
                                    "label": "Bottom Edge",
                                    "labelPlacement": "legend",
                                    "color": "#7C3AED",
                                    "lineStyle": "dashed"
                                }
                            ]
                        }
                    }
                }
            ]
        });
        let edge_compiled =
            compile(&serde_json::to_string(&edge_spec).unwrap(), &fonts, &images).unwrap();
        assert!(edge_compiled.diagnostics().is_empty());
        let edge_plot_boxes: Vec<crate::geometry::Rect> = edge_compiled
            .layout()
            .nodes()
            .iter()
            .filter_map(|n| match &n.kind {
                crate::compiler::layout::LaidOutNodeKind::Chart(scene) => Some(scene.plot_box),
                _ => None,
            })
            .collect();
        assert_eq!(edge_plot_boxes.len(), 2);
        let pb_v = edge_plot_boxes[0];
        let pb_h = edge_plot_boxes[1];
        assert!(
            f64::from(pb_v.right().unwrap().get())
                > f64::from(pb_v.x().get()) + f64::from(pb_v.width().get()),
            "vertical E2E repro must hit f32 rounding-up plot_box.right(): pb={pb_v:?}"
        );
        assert!(
            f64::from(pb_h.bottom().unwrap().get())
                > f64::from(pb_h.y().get()) + f64::from(pb_h.height().get()),
            "horizontal E2E repro must hit f32 rounding-up plot_box.bottom(): pb={pb_h:?}"
        );
        let edge_pptx = edge_compiled.emit_pptx(&PptxOptions::default()).unwrap();
        let edge_parsed = ParsedPptx::parse_and_validate(&edge_pptx).unwrap();
        let edge_v_cxns: Vec<(&str, &str)> = edge_parsed.slide_groups(1).unwrap()[0]
            .descendants_named("p:cxnSp")
            .into_iter()
            .map(cxn_style)
            .filter(|&(_, _, cx, cy)| cx == 0 && cy > 0)
            .map(|(color, dash, _, _)| (color, dash))
            .collect();
        assert!(
            edge_v_cxns.contains(&("0D9488", "sysDot")),
            "outer-end vertical categoryLine #0D9488 dropped on rounding-up timelineBars: {edge_v_cxns:?}"
        );
        let edge_h_cxns: Vec<(&str, &str)> = edge_parsed.slide_groups(2).unwrap()[0]
            .descendants_named("p:cxnSp")
            .into_iter()
            .map(cxn_style)
            .filter(|&(_, _, cx, cy)| cy == 0 && cx > 1_000_000)
            .map(|(color, dash, _, _)| (color, dash))
            .collect();
        assert!(
            edge_h_cxns.contains(&("7C3AED", "dash")),
            "outer-end horizontal categoryLine #7C3AED dropped on rounding-up horizontalBars: {edge_h_cxns:?}"
        );

        // Complementary E2E check for f32 rounding-down plot_box.right() / plot_box.bottom()
        // using default 8.5/9.0 regular typography at 300x318.
        let mut down_spec = edge_spec;
        down_spec["themes"] = s20_chart_themes(false);
        let down_compiled =
            compile(&serde_json::to_string(&down_spec).unwrap(), &fonts, &images).unwrap();
        assert!(down_compiled.diagnostics().is_empty());
        let down_plot_boxes: Vec<crate::geometry::Rect> = down_compiled
            .layout()
            .nodes()
            .iter()
            .filter_map(|n| match &n.kind {
                crate::compiler::layout::LaidOutNodeKind::Chart(scene) => Some(scene.plot_box),
                _ => None,
            })
            .collect();
        assert_eq!(down_plot_boxes.len(), 2);
        let pb_v_dn = down_plot_boxes[0];
        let pb_h_dn = down_plot_boxes[1];
        assert!(
            f64::from(pb_v_dn.right().unwrap().get())
                < f64::from(pb_v_dn.x().get()) + f64::from(pb_v_dn.width().get()),
            "vertical E2E check must hit f32 rounding-down plot_box.right(): pb={pb_v_dn:?}"
        );
        assert!(
            f64::from(pb_h_dn.bottom().unwrap().get())
                < f64::from(pb_h_dn.y().get()) + f64::from(pb_h_dn.height().get()),
            "horizontal E2E check must hit f32 rounding-down plot_box.bottom(): pb={pb_h_dn:?}"
        );
        let down_pptx = down_compiled.emit_pptx(&PptxOptions::default()).unwrap();
        let down_parsed = ParsedPptx::parse_and_validate(&down_pptx).unwrap();
        let down_v_cxns: Vec<(&str, &str)> = down_parsed.slide_groups(1).unwrap()[0]
            .descendants_named("p:cxnSp")
            .into_iter()
            .map(cxn_style)
            .filter(|&(_, _, cx, cy)| cx == 0 && cy > 0)
            .map(|(color, dash, _, _)| (color, dash))
            .collect();
        assert!(
            down_v_cxns.contains(&("0D9488", "sysDot")),
            "outer-end vertical categoryLine #0D9488 dropped on rounding-down timelineBars: {down_v_cxns:?}"
        );
        let down_h_cxns: Vec<(&str, &str)> = down_parsed.slide_groups(2).unwrap()[0]
            .descendants_named("p:cxnSp")
            .into_iter()
            .map(cxn_style)
            .filter(|&(_, _, cx, cy)| cy == 0 && cx > 1_000_000)
            .map(|(color, dash, _, _)| (color, dash))
            .collect();
        assert!(
            down_h_cxns.contains(&("7C3AED", "dash")),
            "outer-end horizontal categoryLine #7C3AED dropped on rounding-down horizontalBars: {down_h_cxns:?}"
        );
    }
}

#[test]
fn c11_scenario_8_stacked_area_light_dark_cjk_clipped_marks_pdf_debug_pptx_and_determinism() {
    use crate::{MarkdownOptions, MarkdownView};

    let mut fonts = default_latin_fonts();
    fonts.register(build_synthetic_cjk_font()).unwrap();
    let images = ImageAssets::new();

    let spec = json!({
        "metadata": { "title": "C11 StackedArea Light Dark CJK E2E" },
        "defaultPageSize": { "width": 540.0, "height": 310.0 },
        "themes": s20_chart_themes(true),
        "defaultTheme": "light",
        "pages": [
            {
                "type": "page",
                "id": "light-area-marks",
                "root": {
                    "type": "box",
                    "padding": { "top": 12.0, "right": 12.0, "bottom": 12.0, "left": 12.0 },
                    "child": {
                        "type": "chart",
                        "label": "arr-mix-light",
                        "spec": {
                            "type": "stackedArea",
                            "categories": ["FY22", "FY23", "FY24", "FY25E", "FY26E"],
                            "series": [
                                { "name": "Core", "values": [40.0, 44.0, 48.0, 52.0, 56.0], "color": "accent" },
                                { "name": "Cloud", "values": [12.0, 20.0, 30.0, 42.0, 56.0], "color": "#10b981" },
                                { "name": "AI", "values": [0.0, 0.0, 6.0, 14.0, 24.0], "color": "#f59e0b" }
                            ],
                            "forecastStart": 3,
                            "axisLabel": "ARR ($M)",
                            "valueFmt": "${:.0f}M",
                            "yLim": { "min": 0.0, "max": 170.0 },
                            "marks": [
                                {
                                    "type": "band",
                                    "span": { "type": "value", "start": 140.0, "end": 160.0 },
                                    "label": "Target Zone",
                                    "labelPlacement": "legend",
                                    "color": "#10b981"
                                },
                                {
                                    "type": "referenceLine",
                                    "value": 125.0,
                                    "label": "Plan $125M",
                                    "lineStyle": "dashed"
                                },
                                {
                                    "type": "categoryLine",
                                    "categoryIndex": 2,
                                    "position": "center",
                                    "label": "AI Launch",
                                    "labelPlacement": "legend",
                                    "lineStyle": "dotted"
                                },
                                {
                                    "type": "growthArrow",
                                    "startIndex": 0,
                                    "endIndex": 4,
                                    "startValue": 52.0,
                                    "endValue": 136.0,
                                    "label": "+162%"
                                },
                                {
                                    "type": "callout",
                                    "categoryIndex": 3,
                                    "value": 108.0,
                                    "text": "Inflection"
                                },
                                {
                                    "type": "lineOverlay",
                                    "values": [50.0, 62.0, 80.0, 102.0, 128.0],
                                    "axis": { "type": "primary" },
                                    "label": "Prior Plan",
                                    "color": "ink",
                                    "lineStyle": "dashed",
                                    "marker": "none"
                                }
                            ]
                        }
                    }
                }
            },
            {
                "type": "page",
                "id": "dark-clipped-secondary",
                "theme": "dark",
                "root": {
                    "type": "box",
                    "fill": { "type": "solid", "color": "bg" },
                    "padding": { "top": 12.0, "right": 12.0, "bottom": 12.0, "left": 12.0 },
                    "child": {
                        "type": "chart",
                        "label": "arr-dark-clipped",
                        "spec": {
                            "type": "stackedArea",
                            "categories": ["Q1", "Q2", "Q3", "Q4"],
                            "series": [
                                { "name": "Enterprise", "values": [35.0, 65.0, 45.0, 50.0], "color": "accent" },
                                { "name": "SMB", "values": [20.0, 55.0, 25.0, 30.0], "color": "#10b981" }
                            ],
                            "axisLabel": "Bookings ($M)",
                            "valueFmt": "${:.0f}M",
                            "yLim": { "min": 0.0, "max": 90.0 },
                            "fillOpacity": 0.65,
                            "endLabels": "none",
                            "marks": [
                                {
                                    "type": "lineOverlay",
                                    "values": [0.22, 0.28, 0.31, 0.36],
                                    "axis": {
                                        "type": "secondary",
                                        "axisLabel": "Margin (%)",
                                        "valueFmt": "{:.0%}",
                                        "yLim": { "min": 0.0, "max": 0.5 }
                                    },
                                    "label": "Margin",
                                    "color": "#f59e0b",
                                    "showValues": true
                                }
                            ]
                        }
                    }
                }
            },
            {
                "type": "page",
                "id": "dark-cjk-area",
                "theme": "dark",
                "root": {
                    "type": "box",
                    "fill": { "type": "solid", "color": "bg" },
                    "padding": { "top": 12.0, "right": 12.0, "bottom": 12.0, "left": 12.0 },
                    "child": {
                        "type": "chart",
                        "label": "cjk-stacked-area",
                        "spec": {
                            "type": "stackedArea",
                            "categories": ["中文", "测试"],
                            "series": [
                                { "name": "中文", "values": [40.0, 60.0] },
                                { "name": "测试", "values": [20.0, 30.0] }
                            ],
                            "axisLabel": "中文",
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
        "expected 0 diagnostics on multi-page stackedArea doc, got {:?}",
        compiled_a.diagnostics()
    );

    let md = compiled_a
        .to_markdown(MarkdownView::Layout, &MarkdownOptions::default())
        .unwrap();
    assert_eq!(md.matches("| stackedArea | plotBox: ").count(), 3);
    assert!(
        md.contains("| y: [0, 90] | y2: [0, 0.5] | legend: top (1r) | minBand: ")
            && md.contains("pt | clipped"),
        "unexpected stackedArea markdown:\n{md}"
    );

    // PDF + Debug X-ray PDF determinism.
    let pdf_a = compiled_a.emit_pdf().unwrap();
    let pdf_b = compiled_b.emit_pdf().unwrap();
    assert_eq!(
        pdf_a, pdf_b,
        "stackedArea emit_pdf() must be byte-identical"
    );
    assert!(pdf_a.starts_with(b"%PDF-1.7"));

    let dbg_a = compiled_a
        .emit_debug_pdf(&DebugPdfOptions::default())
        .unwrap();
    let dbg_b = compiled_b
        .emit_debug_pdf(&DebugPdfOptions::default())
        .unwrap();
    assert_eq!(
        dbg_a, dbg_b,
        "stackedArea emit_debug_pdf() must be byte-identical"
    );
    assert!(dbg_a.starts_with(b"%PDF-1.7"));

    let parsed = ParsedPdf::parse(&pdf_a);
    let pages = parsed.page_ids();
    assert_eq!(pages.len(), 3);

    // Page 1 (light + marks): series end labels, axis label, ticks, marks.
    let p0_text = parsed.extract_page_text(pages[0]);
    for expected in [
        "FY22",
        "FY26E",
        "ARR ($M)",
        "Core $56M",
        "Cloud $56M",
        "AI $24M",
        "Plan $125M",
        "+162%",
        "Inflection",
        "Prior Plan",
    ] {
        assert!(
            p0_text.contains(expected),
            "missing `{expected}` on light stackedArea PDF page: {p0_text:?}"
        );
    }

    // Page 2 (dark + clipped + secondary): legend, ticks, secondary axis, PDF `W` clip operator.
    let p1_text = parsed.extract_page_text(pages[1]);
    for expected in [
        "Bookings ($M)",
        "Margin (%)",
        "Enterprise",
        "SMB",
        "22%",
        "36%",
    ] {
        assert!(
            p1_text.contains(expected),
            "missing `{expected}` on dark clipped stackedArea PDF page: {p1_text:?}"
        );
    }
    let p1_tokens = tokenize_content_stream(parsed.page_content_stream(pages[1]).as_bytes());
    assert!(
        p1_tokens
            .iter()
            .any(|tok| matches!(tok, StreamToken::Op(op) if op == "W")),
        "expected ClipRect (`W`) operator on clipped stackedArea PDF page"
    );

    // Page 3 (dark + CJK): CJK categories and end labels.
    let p2_text = parsed.extract_page_text(pages[2]);
    for expected in ["中文", "测试", "60", "30"] {
        assert!(
            p2_text.contains(expected),
            "missing `{expected}` on CJK stackedArea PDF page: {p2_text:?}"
        );
    }

    // PPTX emission, determinism, full ZIP/OPC/XSD validation, and translucent custom-geometry
    // band fills + crisp top-edge paths.
    #[cfg(feature = "pptx")]
    {
        use crate::PptxOptions;
        use crate::pptx_inspector::ParsedPptx;

        let pptx_a = compiled_a.emit_pptx(&PptxOptions::default()).unwrap();
        let pptx_b = compiled_b.emit_pptx(&PptxOptions::default()).unwrap();
        assert_eq!(
            pptx_a, pptx_b,
            "stackedArea emit_pptx() must be byte-identical"
        );
        let parsed_pptx = ParsedPptx::parse_and_validate(&pptx_a)
            .expect("stackedArea PPTX must pass full ZIP/OPC/XSD validation");

        // Slide 1: 3 translucent filled `<a:custGeom>` band polygons (`fillOpacity = 0.78`) and
        // >= 3 stroked `<a:custGeom>` open top-edge paths (`<a:noFill/>` + solid `<a:ln>`).
        let s1_groups = parsed_pptx.slide_groups(1).unwrap();
        assert_eq!(s1_groups.len(), 1);
        let s1_text = s1_groups[0].text_content();
        for expected in ["Core $56M", "Cloud $56M", "AI $24M", "+162%", "Inflection"] {
            assert!(
                s1_text.contains(expected),
                "missing `{expected}` in PPTX slide 1: {s1_text:?}"
            );
        }

        let mut filled_band_geoms = 0usize;
        let mut stroked_top_paths = 0usize;
        for sp in s1_groups[0].descendants_named("p:sp") {
            let Some(sp_pr) = sp.child("p:spPr") else {
                continue;
            };
            if sp_pr.child("a:custGeom").is_none() {
                continue;
            }
            let has_translucent_fill = sp_pr
                .child("a:solidFill")
                .and_then(|sf| sf.child("a:srgbClr"))
                .and_then(|clr| clr.child("a:alpha"))
                .and_then(|a| a.attr("val"))
                .and_then(|v| v.parse::<u32>().ok())
                .is_some_and(|val| (77_000..=79_000).contains(&val));
            let has_no_stroke = sp_pr
                .child("a:ln")
                .is_some_and(|ln| ln.child("a:noFill").is_some());
            if has_translucent_fill && has_no_stroke {
                filled_band_geoms += 1;
            }
            let has_no_fill = sp_pr.child("a:noFill").is_some();
            let has_solid_stroke = sp_pr
                .child("a:ln")
                .is_some_and(|ln| ln.child("a:solidFill").is_some());
            if has_no_fill && has_solid_stroke {
                stroked_top_paths += 1;
            }
        }
        assert_eq!(
            filled_band_geoms, 3,
            "expected 3 translucent custom-geometry band fills (~78% alpha) on PPTX slide 1"
        );
        assert!(
            stroked_top_paths >= 3,
            "expected >= 3 crisp stroked top-edge custom-geometry paths on PPTX slide 1, got {stroked_top_paths}"
        );

        // Slide 2 (dark clipped + fillOpacity 0.65): verify ~65% alpha band fills & CJK Slide 3 text.
        let s2_groups = parsed_pptx.slide_groups(2).unwrap();
        let s2_translucent = s2_groups[0]
            .descendants_named("p:sp")
            .into_iter()
            .filter(|sp| {
                sp.child("p:spPr").is_some_and(|sp_pr| {
                    sp_pr.child("a:custGeom").is_some()
                        && sp_pr
                            .child("a:solidFill")
                            .and_then(|sf| sf.child("a:srgbClr"))
                            .and_then(|clr| clr.child("a:alpha"))
                            .and_then(|a| a.attr("val"))
                            .and_then(|v| v.parse::<u32>().ok())
                            .is_some_and(|val| (64_000..=66_000).contains(&val))
                })
            })
            .count();
        assert!(
            s2_translucent >= 2,
            "expected >= 2 translucent ~65% alpha clipped band fills on PPTX slide 2, got {s2_translucent}"
        );

        let s3_text = parsed_pptx.slide_groups(3).unwrap()[0].text_content();
        assert!(
            s3_text.contains("中文") && s3_text.contains("测试"),
            "missing CJK text in PPTX slide 3: {s3_text:?}"
        );
    }
}

#[test]
fn lollipop_scenario_5_vertical_light_dark_pdf_debug_pptx_ellipse_png_determinism_and_bar_parity() {
    #[cfg(feature = "raster")]
    use std::num::NonZeroU32;

    #[cfg(feature = "raster")]
    use crate::PageSelector;
    #[cfg(feature = "raster")]
    use crate::raster::RasterOptions;

    let fonts = default_latin_fonts();
    let images = ImageAssets::new();

    // 1. Light & dark theme vertical lollipop document with positive, negative, and `val == 0` bars.
    let spec = json!({
        "metadata": { "title": "Vertical Lollipop E2E" },
        "defaultPageSize": { "width": 520.0, "height": 300.0 },
        "themes": s20_chart_themes(false),
        "defaultTheme": "light",
        "pages": [
            {
                "type": "page",
                "id": "light-lolli",
                "root": {
                    "type": "box",
                    "padding": { "top": 12.0, "right": 12.0, "bottom": 12.0, "left": 12.0 },
                    "child": {
                        "type": "chart",
                        "label": "tb-lolli-light",
                        "spec": {
                            "type": "timelineBars",
                            "style": "lollipop",
                            "categories": ["FY22", "FY23", "FY24", "FY25E"],
                            "values": [120.0, 0.0, -35.0, 180.0],
                            "forecastStart": 3,
                            "axisLabel": "Revenue ($M)",
                            "valueFmt": "${:.0f}M",
                            "marks": [
                                { "type": "referenceLine", "value": 100.0, "label": "Target", "lineStyle": "dashed" }
                            ]
                        }
                    }
                }
            },
            {
                "type": "page",
                "id": "dark-lolli",
                "theme": "dark",
                "root": {
                    "type": "box",
                    "fill": { "type": "solid", "color": "bg" },
                    "padding": { "top": 12.0, "right": 12.0, "bottom": 12.0, "left": 12.0 },
                    "child": {
                        "type": "chart",
                        "label": "tb-lolli-dark",
                        "spec": {
                            "type": "timelineBars",
                            "style": "lollipop",
                            "categories": ["Q1", "Q2", "Q3"],
                            "values": [0.0, 45.0, 90.0],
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
        "unexpected diagnostics on vertical lollipop E2E: {:?}",
        compiled_a.diagnostics()
    );

    // Deterministic PDF & debug X-ray PDF.
    let pdf_a = compiled_a.emit_pdf().unwrap();
    let pdf_b = compiled_b.emit_pdf().unwrap();
    assert_eq!(pdf_a, pdf_b, "vertical lollipop PDF must be byte-identical");
    assert!(pdf_a.starts_with(b"%PDF-1.7"));

    let parsed = ParsedPdf::parse(&pdf_a);
    let pages = parsed.page_ids();
    assert_eq!(pages.len(), 2);
    let p0_text = parsed.extract_page_text(pages[0]);
    for expected in [
        "FY22", "FY23", "FY24", "FY25E", "$120M", "$0M", "-$35M", "$180M", "Target",
    ] {
        assert!(
            p0_text.contains(expected),
            "missing `{expected}` on page 1: {p0_text:?}"
        );
    }
    let p1_text = parsed.extract_page_text(pages[1]);
    for expected in ["Q1", "Q2", "Q3", "0", "45", "90"] {
        assert!(
            p1_text.contains(expected),
            "missing `{expected}` on page 2: {p1_text:?}"
        );
    }

    let dbg_a = compiled_a
        .emit_debug_pdf(&DebugPdfOptions::default())
        .unwrap();
    let dbg_b = compiled_b
        .emit_debug_pdf(&DebugPdfOptions::default())
        .unwrap();
    assert_eq!(
        dbg_a, dbg_b,
        "vertical lollipop debug PDF must be byte-identical"
    );
    assert!(dbg_a.starts_with(b"%PDF-1.7"));

    // Deterministic PPTX with native `<a:ellipse>` (prstGeom prst="ellipse") for ALL dots including `val == 0`!
    #[cfg(feature = "pptx")]
    {
        use crate::PptxOptions;
        use crate::pptx_inspector::ParsedPptx;

        let pptx_a = compiled_a.emit_pptx(&PptxOptions::default()).unwrap();
        let pptx_b = compiled_b.emit_pptx(&PptxOptions::default()).unwrap();
        assert_eq!(
            pptx_a, pptx_b,
            "vertical lollipop PPTX must be byte-identical"
        );
        let parsed_pptx = ParsedPptx::parse_and_validate(&pptx_a)
            .expect("vertical lollipop PPTX must pass full ZIP/OPC/XSD validation");

        // Slide 1 has 4 data dots (including val == 0) + 2 legend circle swatches = 6 native ellipses.
        // Slide 2 has 3 data dots (including val == 0 on Q1) and no legend = 3 native ellipses.
        let count_ellipses = |slide_no: usize| -> usize {
            parsed_pptx
                .slide_groups(slide_no)
                .unwrap()
                .into_iter()
                .flat_map(|g| g.descendants_named("p:sp"))
                .filter(|sp| {
                    sp.child("p:spPr")
                        .and_then(|sp_pr| sp_pr.child("a:prstGeom"))
                        .and_then(|pg| pg.attr("prst"))
                        == Some("ellipse")
                })
                .count()
        };
        assert_eq!(
            count_ellipses(1),
            6,
            "slide 1 must emit 4 data dot ellipses (incl. val==0) + 2 legend circle swatches"
        );
        assert_eq!(
            count_ellipses(2),
            3,
            "slide 2 must emit 3 native ellipses (including val==0 dot on Q1)"
        );
    }

    // Deterministic static PNG rasterization.
    #[cfg(feature = "raster")]
    {
        let p1_sel = PageSelector::Number(NonZeroU32::new(1).unwrap());
        let p2_sel = PageSelector::Number(NonZeroU32::new(2).unwrap());
        let png1_a = compiled_a
            .emit_png(&p1_sel, &RasterOptions::default())
            .unwrap();
        let png1_b = compiled_b
            .emit_png(&p1_sel, &RasterOptions::default())
            .unwrap();
        assert_eq!(
            png1_a, png1_b,
            "vertical lollipop page 1 PNG must be byte-identical"
        );
        assert!(png1_a.starts_with(b"\x89PNG\r\n\x1a\n"));

        let png2_a = compiled_a
            .emit_png(&p2_sel, &RasterOptions::default())
            .unwrap();
        let png2_b = compiled_b
            .emit_png(&p2_sel, &RasterOptions::default())
            .unwrap();
        assert_eq!(
            png2_a, png2_b,
            "vertical lollipop page 2 PNG must be byte-identical"
        );
        assert!(png2_a.starts_with(b"\x89PNG\r\n\x1a\n"));
    }

    // 2. Default `style` omitted vs explicit `"bar"` produce bit-for-bit identical PDF/PPTX/PNG.
    let bar_omitted = json!({
        "defaultPageSize": { "width": 460.0, "height": 260.0 },
        "themes": s20_chart_themes(false),
        "defaultTheme": "light",
        "pages": [{
            "type": "page",
            "id": "bar-parity",
            "root": {
                "type": "box",
                "padding": { "top": 12.0, "right": 12.0, "bottom": 12.0, "left": 12.0 },
                "child": {
                    "type": "chart",
                    "spec": {
                        "type": "timelineBars",
                        "categories": ["Q1", "Q2", "Q3"],
                        "values": [40.0, 0.0, 85.0]
                    }
                }
            }
        }]
    });
    let mut bar_explicit = bar_omitted.clone();
    bar_explicit["pages"][0]["root"]["child"]["spec"]["style"] = json!("bar");

    let c_omitted = compile(&bar_omitted.to_string(), &fonts, &images).unwrap();
    let c_explicit = compile(&bar_explicit.to_string(), &fonts, &images).unwrap();
    assert_eq!(
        c_omitted.emit_pdf().unwrap(),
        c_explicit.emit_pdf().unwrap()
    );
    #[cfg(feature = "pptx")]
    {
        use crate::PptxOptions;
        assert_eq!(
            c_omitted.emit_pptx(&PptxOptions::default()).unwrap(),
            c_explicit.emit_pptx(&PptxOptions::default()).unwrap()
        );
    }
    #[cfg(feature = "raster")]
    {
        let p1_sel = PageSelector::Number(NonZeroU32::new(1).unwrap());
        assert_eq!(
            c_omitted
                .emit_png(&p1_sel, &RasterOptions::default())
                .unwrap(),
            c_explicit
                .emit_png(&p1_sel, &RasterOptions::default())
                .unwrap()
        );
    }
}
