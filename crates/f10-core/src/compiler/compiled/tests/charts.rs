//! Pass 4 chart Markdown layout audit tests.

use super::*;

#[test]
fn s20_scenario_7_chart_markdown_layout_plot_box_inline_badges_and_diagnostics() {
    let fonts = default_latin_fonts();
    let images = ImageAssets::new();

    let mut themes = standard_themes();
    themes["light"]["chart"] = json!({
        "fontRole": "sans",
        "series": ["accent", "#10b981"],
        "actualColor": "accent",
        "forecastColor": "#93c5fd",
        "positiveColor": "#166534",
        "negativeColor": "#991b1b",
        "mutedBarColor": "#a1a1a1",
        "axisColor": "border",
        "gridColor": "#e2e8f0",
        "labelColor": "ink",
        "mutedLabelColor": "muted",
        "forecastZoneFill": "#f1f5f9b4",
        "legendCardFill": "#ffffffeb",
        "legendCardBorder": "border",
        "calloutFill": "bg",
        "referenceLineColor": "muted",
        "markerHaloColor": "bg",
        "compactThresholds": { "narrowWidth": 300.0, "shortHeight": 190.0 },
        "minPlotSize": { "width": 80.0, "height": 50.0 },
        "typography": {
            "regular": { "tickSize": 8.5, "axisLabelSize": 9.0, "valueSize": 8.5, "legendSize": 8.5 },
            "compact": { "tickSize": 7.0, "axisLabelSize": 7.5, "valueSize": 7.0, "legendSize": 7.0 }
        }
    });

    // 1. Valid chart document: prints `chart` [x,y WxHpt] | timelineBars | plotBox: WpxHppt | y: [0, 250] and zero diagnostics.
    let valid_spec = json!({
        "metadata": { "title": "Chart Overview" },
        "defaultPageSize": { "width": 440.0, "height": 260.0 },
        "themes": themes.clone(),
        "defaultTheme": "light",
        "pages": [{
            "type": "page",
            "id": "valid-chart",
            "root": {
                "type": "box",
                "padding": { "top": 10.0, "right": 10.0, "bottom": 10.0, "left": 10.0 },
                "child": {
                    "type": "chart",
                    "spec": {
                        "type": "timelineBars",
                        "categories": ["FY22", "FY23", "FY24E", "FY25E"],
                        "values": [120.0, 145.0, 180.0, 215.0],
                        "forecastStart": 2,
                        "valueFmt": "${:.0f}M"
                    }
                }
            }
        }]
    });
    let valid_compiled = compile_value(&valid_spec, &fonts, &images);
    assert!(valid_compiled.summary().can_emit_pdf);
    assert_eq!(valid_compiled.summary().error_count, 0);
    let valid_md = valid_compiled
        .to_markdown(MarkdownView::Layout, &MarkdownOptions::default())
        .unwrap();
    let valid_md_2 = valid_compiled
        .to_markdown(MarkdownView::Layout, &MarkdownOptions::default())
        .unwrap();
    assert_eq!(valid_md, valid_md_2);
    assert!(valid_md.contains("Emit PDF: ok"));
    assert!(!valid_md.contains("## Diagnostics"));
    let chart_line = valid_md
        .lines()
        .find(|line| line.contains("`chart` [10,10 420x240pt]"))
        .unwrap_or_else(|| panic!("expected chart line in:\n{valid_md}"));
    assert!(
        chart_line.contains("| timelineBars | plotBox: ")
            && chart_line.contains("pt (L")
            && chart_line.ends_with(") | y: [0, 250] | legend: top (1r)")
            && !chart_line.contains("| x:")
            && !chart_line.contains("| y2:")
            && !chart_line.contains("| segLabels:"),
        "unexpected valid chart markdown line: {chart_line}"
    );

    // 2. Failing chart document with CHART_TOO_SMALL, CHART_LABEL_COLLISION, and UNBOUNDED_SIZE.
    let failing_spec = json!({
        "metadata": { "title": "Failing Charts" },
        "defaultPageSize": { "width": 400.0, "height": 260.0 },
        "themes": themes,
        "defaultTheme": "light",
        "pages": [
            {
                "type": "page",
                "id": "too-small",
                "root": {
                    "type": "box",
                    "width": 95.0,
                    "height": 65.0,
                    "child": {
                        "type": "chart",
                        "label": "tiny-chart",
                        "spec": {
                            "type": "timelineBars",
                            "categories": ["FY22", "FY23"],
                            "values": [100.0, 140.0]
                        }
                    }
                }
            },
            {
                "type": "page",
                "id": "collision",
                "root": {
                    "type": "box",
                    "width": 180.0,
                    "height": 160.0,
                    "child": {
                        "type": "chart",
                        "label": "crowded-chart",
                        "spec": {
                            "type": "timelineBars",
                            "categories": ["A", "B", "C", "D", "E", "F", "G", "H"],
                            "values": [123456.0, 123456.0, 123456.0, 123456.0, 123456.0, 123456.0, 123456.0, 123456.0],
                            "valueFmt": "${:,.2f}",
                            "legendLoc": "none"
                        }
                    }
                }
            },
            {
                "type": "page",
                "id": "unbounded",
                "root": {
                    "type": "stack",
                    "children": [{
                        "node": {
                            "type": "chart",
                            "label": "unbounded-chart",
                            "spec": {
                                "type": "timelineBars",
                                "categories": ["Q1", "Q2"],
                                "values": [10.0, 20.0]
                            }
                        }
                    }]
                }
            }
        ]
    });
    let failing_compiled = compile_value(&failing_spec, &fonts, &images);
    assert!(!failing_compiled.summary().can_emit_pdf);
    assert_eq!(failing_compiled.summary().error_count, 3);
    let failing_md = failing_compiled
        .to_markdown(MarkdownView::Layout, &MarkdownOptions::default())
        .unwrap();
    assert!(failing_md.contains("Emit PDF: blocked"));
    assert!(failing_md.contains("## Diagnostics"));
    assert!(failing_md.contains("`CHART_TOO_SMALL`"));
    assert!(failing_md.contains("`CHART_LABEL_COLLISION`"));
    assert!(failing_md.contains("`UNBOUNDED_SIZE`"));

    let tiny_line = failing_md
        .lines()
        .find(|line| line.contains("`chart` (`tiny-chart`)"))
        .expect("expected tiny-chart line");
    assert!(
        tiny_line.contains("| timelineBars | plotBox: ")
            && tiny_line.contains("| !CHART_TOO_SMALL")
    );

    let crowded_line = failing_md
        .lines()
        .find(|line| line.contains("`chart` (`crowded-chart`)"))
        .expect("expected crowded-chart line");
    assert!(
        crowded_line.contains("| timelineBars | plotBox: ")
            && crowded_line.contains("| !CHART_LABEL_COLLISION")
    );

    let unbounded_line = failing_md
        .lines()
        .find(|line| line.contains("`chart` (`unbounded-chart`)"))
        .expect("expected unbounded-chart line");
    assert!(
        unbounded_line.contains("| timelineBars | plotBox: 0x0pt")
            && unbounded_line.contains("| !UNBOUNDED_SIZE")
            && !unbounded_line.contains("!CHART_TOO_SMALL"),
        "unexpected unbounded chart line: {unbounded_line}"
    );
}

#[test]
fn scenario_8_chart_compact_mode_and_explicit_ylim_clip_state_markdown_cues() {
    let fonts = default_latin_fonts();
    let images = ImageAssets::new();
    let mut themes = standard_themes();
    themes["light"]["chart"] = json!({
        "fontRole": "sans",
        "series": ["accent", "#10b981"],
        "actualColor": "accent",
        "forecastColor": "#93c5fd",
        "positiveColor": "#166534",
        "negativeColor": "#991b1b",
        "mutedBarColor": "#a1a1a1",
        "axisColor": "border",
        "gridColor": "#e2e8f0",
        "labelColor": "ink",
        "mutedLabelColor": "muted",
        "forecastZoneFill": "#f1f5f9b4",
        "legendCardFill": "#ffffffeb",
        "legendCardBorder": "border",
        "calloutFill": "bg",
        "referenceLineColor": "muted",
        "markerHaloColor": "bg",
        "compactThresholds": { "narrowWidth": 300.0, "shortHeight": 190.0 },
        "minPlotSize": { "width": 80.0, "height": 50.0 },
        "typography": {
            "regular": { "tickSize": 8.5, "axisLabelSize": 9.0, "valueSize": 8.5, "legendSize": 8.5 },
            "compact": { "tickSize": 7.0, "axisLabelSize": 7.5, "valueSize": 7.0, "legendSize": 7.0 }
        }
    });

    let bars_spec = |values: Value, y_lim: Option<Value>, marks: Value| -> Value {
        let mut s = json!({
            "type": "timelineBars",
            "categories": ["Q1", "Q2"],
            "values": values,
            "marks": marks
        });
        if let Some(lim) = y_lim {
            s["yLim"] = lim;
        }
        s
    };

    let lines_spec = |values: Value, y_lim: Option<Value>, marks: Value| -> Value {
        let mut s = json!({
            "type": "multiScenarioLines",
            "categories": ["Q1", "Q2"],
            "series": [{ "name": "Base", "values": values }],
            "marks": marks
        });
        if let Some(lim) = y_lim {
            s["yLim"] = lim;
        }
        s
    };

    let chart_page = |id: &str, w: f64, h: f64, label: &str, spec: Value| -> Value {
        json!({
            "type": "page",
            "id": id,
            "size": { "width": w.max(400.0), "height": h.max(300.0) },
            "root": {
                "type": "box",
                "width": w,
                "height": h,
                "align": "stretch",
                "valign": "stretch",
                "child": {
                    "type": "chart",
                    "label": label,
                    "spec": spec
                }
            }
        })
    };

    let doc = json!({
        "metadata": { "title": "Chart Cues" },
        "defaultPageSize": { "width": 400.0, "height": 300.0 },
        "themes": themes,
        "defaultTheme": "light",
        "pages": [
            // 4 compact modes (thresholds 300 x 190, strict <)
            chart_page("p-reg", 300.0, 190.0, "c-regular", bars_spec(json!([10.0, 20.0]), None, json!([]))),
            chart_page("p-nar", 250.0, 220.0, "c-narrow", bars_spec(json!([10.0, 20.0]), None, json!([]))),
            chart_page("p-sht", 340.0, 150.0, "c-short", bars_spec(json!([10.0, 20.0]), None, json!([]))),
            chart_page("p-both", 250.0, 150.0, "c-both", bars_spec(json!([10.0, 20.0]), None, json!([]))),
            // Explicit yLim: in-bounds and exact boundary equality stay unclipped
            chart_page("p-bars-in", 340.0, 220.0, "c-bars-in", bars_spec(json!([10.0, 80.0]), Some(json!({ "min": 0.0, "max": 100.0 })), json!([]))),
            chart_page("p-bars-eq", 340.0, 220.0, "c-bars-eq", bars_spec(json!([0.0, 100.0]), Some(json!({ "min": 0.0, "max": 100.0 })), json!([
                { "type": "referenceLine", "value": 100.0 },
                { "type": "callout", "categoryIndex": 0, "value": 0.0, "text": "Zero" }
            ]))),
            // Explicit yLim: bar value clipped above, clipped below
            chart_page("p-bars-hi", 340.0, 220.0, "c-bars-hi", bars_spec(json!([10.0, 100.1]), Some(json!({ "min": 0.0, "max": 100.0 })), json!([]))),
            chart_page("p-bars-lo", 340.0, 220.0, "c-bars-lo", bars_spec(json!([-10.0, 50.0]), Some(json!({ "min": 0.0, "max": 100.0 })), json!([]))),
            // Truncated zero baseline: timelineBars clipped (0.0 < 20.0), negative range (0.0 > -10.0), multiScenarioLines unclipped!
            chart_page("p-bars-trunc-pos", 340.0, 220.0, "c-bars-trunc-pos", bars_spec(json!([50.0, 80.0]), Some(json!({ "min": 20.0, "max": 100.0 })), json!([]))),
            chart_page("p-bars-trunc-neg", 340.0, 220.0, "c-bars-trunc-neg", bars_spec(json!([-50.0, -20.0]), Some(json!({ "min": -100.0, "max": -10.0 })), json!([]))),
            chart_page("p-lines-notrunc", 340.0, 220.0, "c-lines-notrunc", lines_spec(json!([50.0, 80.0]), Some(json!({ "min": 20.0, "max": 100.0 })), json!([]))),
            // multiScenarioLines: boundary-equal unclipped, out-of-bounds single point clipped (with null neighbor)
            chart_page("p-lines-eq", 340.0, 220.0, "c-lines-eq", lines_spec(json!([20.0, 100.0]), Some(json!({ "min": 20.0, "max": 100.0 })), json!([]))),
            chart_page("p-lines-clip", 340.0, 220.0, "c-lines-clip", lines_spec(json!([null, 105.0]), Some(json!({ "min": 20.0, "max": 100.0 })), json!([]))),
            // Clipped overlay marks (referenceLine and callout) on both presets
            chart_page("p-ref-clip", 340.0, 220.0, "c-ref-clip", bars_spec(json!([10.0, 50.0]), Some(json!({ "min": 0.0, "max": 100.0 })), json!([
                { "type": "referenceLine", "value": 120.0, "label": "Target" }
            ]))),
            chart_page("p-co-clip", 340.0, 220.0, "c-co-clip", lines_spec(json!([40.0, 60.0]), Some(json!({ "min": 20.0, "max": 100.0 })), json!([
                { "type": "callout", "categoryIndex": 1, "value": 10.0, "text": "Low" }
            ]))),
            // Combined compact + clipped suffix order
            chart_page("p-both-clip", 250.0, 150.0, "c-both-clip", bars_spec(json!([10.0, 150.0]), Some(json!({ "min": 0.0, "max": 100.0 })), json!([]))),
            // CHART_TOO_SMALL: reports resolved compact(...) without | clipped even if yLim would clip
            chart_page("p-small-short", 340.0, 40.0, "c-small-short", bars_spec(json!([50.0, 150.0]), Some(json!({ "min": 20.0, "max": 100.0 })), json!([]))),
            chart_page("p-small-both", 60.0, 40.0, "c-small-both", bars_spec(json!([50.0, 150.0]), Some(json!({ "min": 20.0, "max": 100.0 })), json!([]))),
            // UNBOUNDED_SIZE: neither | compact(...) nor | clipped
            {
                "type": "page",
                "id": "p-unbounded",
                "root": {
                    "type": "stack",
                    "children": [{
                        "node": {
                            "type": "chart",
                            "label": "c-unbounded",
                            "spec": bars_spec(json!([50.0, 150.0]), Some(json!({ "min": 20.0, "max": 100.0 })), json!([]))
                        }
                    }]
                }
            }
        ]
    });

    let compiled = compile_value(&doc, &fonts, &images);
    let md = compiled
        .to_markdown(MarkdownView::Layout, &MarkdownOptions::default())
        .unwrap();

    let line_for = |label: &str| -> &str {
        let needle = format!("`chart` (`{label}`)");
        md.lines()
            .find(|l| l.contains(&needle))
            .unwrap_or_else(|| panic!("missing chart line for {label} in:\n{md}"))
    };

    assert!(!line_for("c-regular").contains("| compact("));
    assert!(!line_for("c-regular").contains("| clipped"));

    assert!(line_for("c-narrow").contains("| compact(narrow)"));
    assert!(!line_for("c-narrow").contains("| clipped"));

    assert!(line_for("c-short").contains("| compact(short)"));
    assert!(!line_for("c-short").contains("| clipped"));

    assert!(line_for("c-both").contains("| compact(narrow, short)"));
    assert!(!line_for("c-both").contains("| clipped"));

    assert!(!line_for("c-bars-in").contains("| clipped"));
    assert!(!line_for("c-bars-eq").contains("| clipped"));
    assert!(line_for("c-bars-hi").contains("| clipped"));
    assert!(line_for("c-bars-lo").contains("| clipped"));

    assert!(line_for("c-bars-trunc-pos").contains("| clipped"));
    assert!(line_for("c-bars-trunc-neg").contains("| clipped"));
    assert!(!line_for("c-lines-notrunc").contains("| clipped"));

    assert!(!line_for("c-lines-eq").contains("| clipped"));
    assert!(line_for("c-lines-clip").contains("| clipped"));

    assert!(line_for("c-ref-clip").contains("| clipped"));
    assert!(line_for("c-co-clip").contains("| clipped"));

    let both_clip = line_for("c-both-clip");
    assert!(
        both_clip.contains("| compact(narrow, short) | clipped"),
        "expected compact before clipped, got: {both_clip}"
    );

    let small_short = line_for("c-small-short");
    assert!(
        small_short.contains("| compact(short) | !CHART_TOO_SMALL")
            && !small_short.contains("| clipped"),
        "unexpected CHART_TOO_SMALL (short) line: {small_short}"
    );

    let small_both = line_for("c-small-both");
    assert!(
        small_both.contains("| compact(narrow, short) | !CHART_TOO_SMALL")
            && !small_both.contains("| clipped"),
        "unexpected CHART_TOO_SMALL (narrow, short) line: {small_both}"
    );

    let unbounded = line_for("c-unbounded");
    assert!(
        unbounded.contains("| plotBox: 0x0pt")
            && unbounded.contains("| !UNBOUNDED_SIZE")
            && !unbounded.contains("| compact(")
            && !unbounded.contains("| clipped"),
        "unexpected UNBOUNDED_SIZE line: {unbounded}"
    );
}

#[test]
fn stacked_timeline_bars_markdown_layout_reports_preset_compact_and_clipped_badges() {
    let fonts = default_latin_fonts();
    let images = ImageAssets::new();
    let mut themes = standard_themes();
    themes["light"]["chart"] = json!({
        "fontRole": "sans",
        "series": ["accent", "#10b981", "#f59e0b"],
        "actualColor": "accent",
        "forecastColor": "#93c5fd",
        "positiveColor": "#166534",
        "negativeColor": "#991b1b",
        "mutedBarColor": "#a1a1a1",
        "axisColor": "border",
        "gridColor": "#e2e8f0",
        "labelColor": "ink",
        "mutedLabelColor": "muted",
        "forecastZoneFill": "#f1f5f9b4",
        "legendCardFill": "#ffffffeb",
        "legendCardBorder": "border",
        "calloutFill": "bg",
        "referenceLineColor": "muted",
        "markerHaloColor": "bg",
        "compactThresholds": { "narrowWidth": 300.0, "shortHeight": 190.0 },
        "minPlotSize": { "width": 80.0, "height": 50.0 },
        "typography": {
            "regular": { "tickSize": 8.5, "axisLabelSize": 9.0, "valueSize": 8.5, "legendSize": 8.5 },
            "compact": { "tickSize": 7.0, "axisLabelSize": 7.5, "valueSize": 7.0, "legendSize": 7.0 }
        }
    });

    let spec = json!({
        "metadata": { "title": "Stacked Layout Badges" },
        "defaultPageSize": { "width": 460.0, "height": 280.0 },
        "themes": themes,
        "defaultTheme": "light",
        "pages": [
            {
                "type": "page",
                "id": "regular-unclipped",
                "root": {
                    "type": "chart",
                    "label": "stb-reg",
                    "spec": {
                        "type": "stackedTimelineBars",
                        "categories": ["Q1", "Q2"],
                        "series": [
                            { "name": "A", "values": [20.0, 30.0] },
                            { "name": "B", "values": [20.0, 30.0] }
                        ],
                        "yLim": { "min": 0.0, "max": 60.0 }
                    }
                }
            },
            {
                "type": "page",
                "id": "compact-clipped",
                "root": {
                    "type": "box",
                    "width": 240.0,
                    "height": 150.0,
                    "child": {
                        "type": "chart",
                        "label": "stb-compact-clip",
                        "spec": {
                            "type": "stackedTimelineBars",
                            "categories": ["Q1", "Q2"],
                            "series": [
                                { "name": "A", "values": [30.0, 40.0] },
                                { "name": "B", "values": [30.0, 40.0] }
                            ],
                            "yLim": { "min": 0.0, "max": 50.0 }
                        }
                    }
                }
            }
        ]
    });

    let compiled = compile_value(&spec, &fonts, &images);
    assert!(
        compiled.diagnostics().is_empty(),
        "{:?}",
        compiled.diagnostics()
    );
    let md = compiled
        .to_markdown(MarkdownView::Layout, &MarkdownOptions::default())
        .unwrap();

    let reg_line = md
        .lines()
        .find(|l| l.contains("(`stb-reg`)"))
        .expect("expected stb-reg line");
    assert!(
        reg_line.contains("| stackedTimelineBars | plotBox: ")
            && !reg_line.contains("| compact(")
            && !reg_line.contains("| clipped"),
        "unexpected regular line: {reg_line}"
    );

    let clip_line = md
        .lines()
        .find(|l| l.contains("(`stb-compact-clip`)"))
        .expect("expected stb-compact-clip line");
    assert!(
        clip_line.contains("| stackedTimelineBars | plotBox: ")
            && clip_line.contains("| compact(narrow, short) | clipped"),
        "unexpected compact+clipped line: {clip_line}"
    );
}

#[test]
fn grouped_bars_markdown_layout_reports_preset_plot_box_compact_and_clipped_badges() {
    let fonts = default_latin_fonts();
    let images = crate::images::ImageAssets::new();
    let mut themes = standard_themes();
    themes["light"]["chart"] = json!({
        "fontRole": "sans",
        "series": ["#2563eb", "#10b981", "#f59e0b"],
        "actualColor": "#1e3a8a",
        "forecastColor": "#93c5fd",
        "positiveColor": "#166534",
        "negativeColor": "#991b1b",
        "mutedBarColor": "#a1a1a1",
        "axisColor": "#64748b",
        "gridColor": "#e2e8f0",
        "labelColor": "#0f172a",
        "mutedLabelColor": "#475569",
        "forecastZoneFill": "#f1f5f9",
        "legendCardFill": "#ffffff",
        "legendCardBorder": "#cbd5e1",
        "calloutFill": "#f8fafc",
        "referenceLineColor": "#475569",
        "markerHaloColor": "#ffffff",
        "compactThresholds": { "narrowWidth": 280.0, "shortHeight": 180.0 },
        "minPlotSize": { "width": 80.0, "height": 50.0 },
        "typography": {
            "regular": { "tickSize": 8.5, "axisLabelSize": 9.0, "valueSize": 8.5, "legendSize": 8.5 },
            "compact": { "tickSize": 7.0, "axisLabelSize": 7.5, "valueSize": 7.0, "legendSize": 7.0 }
        }
    });

    let spec = json!({
        "metadata": { "title": "Grouped Layout Badges" },
        "defaultPageSize": { "width": 460.0, "height": 280.0 },
        "themes": themes,
        "defaultTheme": "light",
        "pages": [
            {
                "type": "page",
                "id": "regular-unclipped",
                "root": {
                    "type": "chart",
                    "label": "gb-reg",
                    "spec": {
                        "type": "groupedBars",
                        "categories": ["Q1", "Q2"],
                        "series": [
                            { "name": "A", "values": [20.0, 30.0] },
                            { "name": "B", "values": [25.0, 40.0] }
                        ],
                        "yLim": { "min": 0.0, "max": 50.0 }
                    }
                }
            },
            {
                "type": "page",
                "id": "compact-clipped",
                "root": {
                    "type": "box",
                    "width": 240.0,
                    "height": 150.0,
                    "child": {
                        "type": "chart",
                        "label": "gb-compact-clip",
                        "spec": {
                            "type": "groupedBars",
                            "categories": ["Q1", "Q2"],
                            "series": [
                                { "name": "A", "values": [30.0, 60.0] },
                                { "name": "B", "values": [25.0, 40.0] }
                            ],
                            "yLim": { "min": 0.0, "max": 50.0 }
                        }
                    }
                }
            }
        ]
    });

    let compiled = compile_value(&spec, &fonts, &images);
    assert!(
        compiled.diagnostics().is_empty(),
        "{:?}",
        compiled.diagnostics()
    );
    let md = compiled
        .to_markdown(MarkdownView::Layout, &MarkdownOptions::default())
        .unwrap();

    let reg_line = md
        .lines()
        .find(|l| l.contains("(`gb-reg`)"))
        .expect("expected gb-reg line");
    assert!(
        reg_line.contains("| groupedBars | plotBox: ")
            && !reg_line.contains("| compact(")
            && !reg_line.contains("| clipped"),
        "unexpected regular line: {reg_line}"
    );

    let clip_line = md
        .lines()
        .find(|l| l.contains("(`gb-compact-clip`)"))
        .expect("expected gb-compact-clip line");
    assert!(
        clip_line.contains("| groupedBars | plotBox: ")
            && clip_line.contains("| compact(narrow, short) | clipped"),
        "unexpected compact+clipped line: {clip_line}"
    );
}

#[test]
fn c02_scenario_8_variance_bridge_markdown_layout_reports_preset_plot_box_compact_and_clipped() {
    let fonts = default_latin_fonts();
    let images = crate::images::ImageAssets::new();
    let mut themes = standard_themes();
    themes["light"]["chart"] = json!({
        "fontRole": "sans",
        "series": ["#2563eb", "#10b981"],
        "actualColor": "#1e3a8a",
        "forecastColor": "#93c5fd",
        "positiveColor": "#166534",
        "negativeColor": "#991b1b",
        "mutedBarColor": "#a1a1a1",
        "axisColor": "#64748b",
        "gridColor": "#e2e8f0",
        "labelColor": "#0f172a",
        "mutedLabelColor": "#475569",
        "forecastZoneFill": "#f1f5f9",
        "legendCardFill": "#ffffff",
        "legendCardBorder": "#cbd5e1",
        "calloutFill": "#f8fafc",
        "referenceLineColor": "#475569",
        "markerHaloColor": "#ffffff",
        "compactThresholds": { "narrowWidth": 280.0, "shortHeight": 180.0 },
        "minPlotSize": { "width": 80.0, "height": 50.0 },
        "typography": {
            "regular": { "tickSize": 8.5, "axisLabelSize": 9.0, "valueSize": 8.5, "legendSize": 8.5 },
            "compact": { "tickSize": 7.0, "axisLabelSize": 7.5, "valueSize": 7.0, "legendSize": 7.0 }
        }
    });

    let spec = json!({
        "metadata": { "title": "Variance Bridge Layout Badges" },
        "defaultPageSize": { "width": 460.0, "height": 280.0 },
        "themes": themes,
        "defaultTheme": "light",
        "pages": [
            {
                "type": "page",
                "id": "regular-unclipped",
                "root": {
                    "type": "chart",
                    "label": "vb-reg",
                    "spec": {
                        "type": "varianceBridge",
                        "steps": [
                            { "label": "FY25", "kind": "total", "value": 100.0 },
                            { "label": "Vol", "kind": "delta", "value": 20.0 },
                            { "label": "FY26", "kind": "total", "value": 120.0 }
                        ],
                        "yLim": { "min": 0.0, "max": 120.0 }
                    }
                }
            },
            {
                "type": "page",
                "id": "compact-clipped",
                "root": {
                    "type": "box",
                    "width": 240.0,
                    "height": 150.0,
                    "child": {
                        "type": "chart",
                        "label": "vb-compact-clip",
                        "spec": {
                            "type": "varianceBridge",
                            "steps": [
                                { "label": "FY25", "kind": "total", "value": 100.0 },
                                { "label": "Vol", "kind": "delta", "value": 40.0 },
                                { "label": "FY26", "kind": "total", "value": 140.0 }
                            ],
                            "yLim": { "min": 0.0, "max": 120.0 }
                        }
                    }
                }
            }
        ]
    });

    let compiled = compile_value(&spec, &fonts, &images);
    assert!(
        compiled.diagnostics().is_empty(),
        "{:?}",
        compiled.diagnostics()
    );
    let md = compiled
        .to_markdown(MarkdownView::Layout, &MarkdownOptions::default())
        .unwrap();

    let reg_line = md
        .lines()
        .find(|l| l.contains("(`vb-reg`)"))
        .expect("expected vb-reg line");
    assert!(
        reg_line.contains("| varianceBridge | plotBox: ")
            && !reg_line.contains("| compact(")
            && !reg_line.contains("| clipped"),
        "unexpected regular line: {reg_line}"
    );

    let clip_line = md
        .lines()
        .find(|l| l.contains("(`vb-compact-clip`)"))
        .expect("expected vb-compact-clip line");
    assert!(
        clip_line.contains("| varianceBridge | plotBox: ")
            && clip_line.contains("| compact(narrow, short) | clipped"),
        "unexpected compact+clipped line: {clip_line}"
    );
}

#[test]
fn c03_scenario_9_horizontal_bars_markdown_layout_badges() {
    let fonts = default_latin_fonts();
    let images = crate::images::ImageAssets::new();
    let mut themes = standard_themes();
    themes["light"]["chart"] = json!({
        "fontRole": "sans",
        "series": ["#2563eb", "#10b981"],
        "actualColor": "#1e3a8a",
        "forecastColor": "#93c5fd",
        "positiveColor": "#166534",
        "negativeColor": "#991b1b",
        "mutedBarColor": "#a1a1a1",
        "axisColor": "#64748b",
        "gridColor": "#e2e8f0",
        "labelColor": "#0f172a",
        "mutedLabelColor": "#475569",
        "forecastZoneFill": "#f1f5f9",
        "legendCardFill": "#ffffff",
        "legendCardBorder": "#cbd5e1",
        "calloutFill": "#f8fafc",
        "referenceLineColor": "#475569",
        "markerHaloColor": "#ffffff",
        "compactThresholds": { "narrowWidth": 280.0, "shortHeight": 180.0 },
        "minPlotSize": { "width": 80.0, "height": 50.0 },
        "typography": {
            "regular": { "tickSize": 8.5, "axisLabelSize": 9.0, "valueSize": 8.5, "legendSize": 8.5 },
            "compact": { "tickSize": 7.0, "axisLabelSize": 7.5, "valueSize": 7.0, "legendSize": 7.0 }
        }
    });

    let spec = json!({
        "metadata": { "title": "Horizontal Bars Layout Badges" },
        "defaultPageSize": { "width": 460.0, "height": 280.0 },
        "themes": themes,
        "defaultTheme": "light",
        "pages": [
            {
                "type": "page",
                "id": "hb-regular",
                "root": {
                    "type": "chart",
                    "label": "hb-reg",
                    "spec": {
                        "type": "horizontalBars",
                        "categories": ["North", "South"],
                        "values": [40.0, 100.0],
                        "highlightIndex": 1,
                        "xLim": { "min": 0.0, "max": 100.0 }
                    }
                }
            },
            {
                "type": "page",
                "id": "ghb-compact-clipped",
                "root": {
                    "type": "box",
                    "width": 240.0,
                    "height": 220.0,
                    "child": {
                        "type": "chart",
                        "label": "ghb-narrow-clip",
                        "spec": {
                            "type": "groupedHorizontalBars",
                            "categories": ["A", "B"],
                            "series": [
                                { "name": "S1", "values": [50.0, 140.0] },
                                { "name": "S2", "values": [30.0, 80.0] }
                            ],
                            "xLim": { "min": 0.0, "max": 100.0 }
                        }
                    }
                }
            }
        ]
    });

    let compiled = compile_value(&spec, &fonts, &images);
    assert!(
        compiled.diagnostics().is_empty(),
        "{:?}",
        compiled.diagnostics()
    );
    let md = compiled
        .to_markdown(MarkdownView::Layout, &MarkdownOptions::default())
        .unwrap();

    let reg_line = md
        .lines()
        .find(|l| l.contains("(`hb-reg`)"))
        .expect("expected hb-reg line");
    assert!(
        reg_line.contains("| horizontalBars | plotBox: ")
            && !reg_line.contains("| compact(")
            && !reg_line.contains("| clipped"),
        "unexpected hb line: {reg_line}"
    );

    let clip_line = md
        .lines()
        .find(|l| l.contains("(`ghb-narrow-clip`)"))
        .expect("expected ghb-narrow-clip line");
    assert!(
        clip_line.contains("| groupedHorizontalBars | plotBox: ")
            && clip_line.contains("| compact(narrow) | clipped"),
        "unexpected ghb line: {clip_line}"
    );
}

#[test]
fn c04_scenario_8_football_field_layout_markdown_badges() {
    let fonts = default_latin_fonts();
    let images = crate::images::ImageAssets::new();
    let mut themes = standard_themes();
    themes["light"]["chart"] = json!({
        "fontRole": "sans",
        "series": ["#2563eb", "#10b981"],
        "actualColor": "#00356b",
        "forecastColor": "#93c5fd",
        "positiveColor": "#166534",
        "negativeColor": "#991b1b",
        "mutedBarColor": "#a1a1a1",
        "axisColor": "#64748b",
        "gridColor": "#e2e8f0",
        "labelColor": "#262626",
        "mutedLabelColor": "#475569",
        "forecastZoneFill": "#f1f5f9",
        "legendCardFill": "#ffffff",
        "legendCardBorder": "#cbd5e1",
        "calloutFill": "#f8fafc",
        "referenceLineColor": "#475569",
        "markerHaloColor": "#ffffff",
        "compactThresholds": { "narrowWidth": 280.0, "shortHeight": 180.0 },
        "minPlotSize": { "width": 80.0, "height": 50.0 },
        "typography": {
            "regular": { "tickSize": 8.5, "axisLabelSize": 9.0, "valueSize": 8.5, "legendSize": 8.5 },
            "compact": { "tickSize": 7.0, "axisLabelSize": 7.5, "valueSize": 7.0, "legendSize": 7.0 }
        }
    });

    let spec = json!({
        "metadata": { "title": "Football Field Layout Badges" },
        "defaultPageSize": { "width": 460.0, "height": 280.0 },
        "themes": themes,
        "defaultTheme": "light",
        "pages": [
            {
                "type": "page",
                "id": "ff-regular",
                "root": {
                    "type": "chart",
                    "label": "ff-reg",
                    "spec": {
                        "type": "footballField",
                        "ranges": [
                            { "label": "DCF", "low": 100.0, "high": 160.0, "midpoint": 130.0 },
                            { "label": "Comps", "low": 110.0, "high": 150.0 }
                        ],
                        "xLim": { "min": 100.0, "max": 160.0 }
                    }
                }
            },
            {
                "type": "page",
                "id": "ff-compact-clipped",
                "root": {
                    "type": "box",
                    "width": 240.0,
                    "height": 220.0,
                    "child": {
                        "type": "chart",
                        "label": "ff-narrow-clip",
                        "spec": {
                            "type": "footballField",
                            "ranges": [
                                { "label": "DCF", "low": 80.0, "high": 180.0, "midpoint": 130.0 },
                                { "label": "Spot", "low": 120.0, "high": 120.0 }
                            ],
                            "xLim": { "min": 100.0, "max": 160.0 }
                        }
                    }
                }
            }
        ]
    });

    let compiled = compile_value(&spec, &fonts, &images);
    assert!(
        compiled.diagnostics().is_empty(),
        "{:?}",
        compiled.diagnostics()
    );
    let md = compiled
        .to_markdown(MarkdownView::Layout, &MarkdownOptions::default())
        .unwrap();

    let reg_line = md
        .lines()
        .find(|l| l.contains("(`ff-reg`)"))
        .expect("expected ff-reg line");
    assert!(
        reg_line.contains("| footballField | plotBox: ")
            && !reg_line.contains("| compact(")
            && !reg_line.contains("| clipped"),
        "unexpected ff regular line: {reg_line}"
    );

    let clip_line = md
        .lines()
        .find(|l| l.contains("(`ff-narrow-clip`)"))
        .expect("expected ff-narrow-clip line");
    assert!(
        clip_line.contains("| footballField | plotBox: ")
            && clip_line.contains("| compact(narrow) | clipped"),
        "unexpected ff clipped line: {clip_line}"
    );
}

#[test]
fn c08_scenario_11_scatter_and_bubble_layout_markdown_badges() {
    let fonts = default_latin_fonts();
    let images = crate::images::ImageAssets::new();
    let mut themes = standard_themes();
    themes["light"]["chart"] = json!({
        "fontRole": "sans",
        "series": ["#2563eb", "#10b981"],
        "actualColor": "#00356b",
        "forecastColor": "#93c5fd",
        "positiveColor": "#166534",
        "negativeColor": "#991b1b",
        "mutedBarColor": "#a1a1a1",
        "axisColor": "#64748b",
        "gridColor": "#e2e8f0",
        "labelColor": "#262626",
        "mutedLabelColor": "#475569",
        "forecastZoneFill": "#f1f5f9",
        "legendCardFill": "#ffffff",
        "legendCardBorder": "#cbd5e1",
        "calloutFill": "#f8fafc",
        "referenceLineColor": "#475569",
        "markerHaloColor": "#ffffff",
        "compactThresholds": { "narrowWidth": 280.0, "shortHeight": 180.0 },
        "minPlotSize": { "width": 80.0, "height": 50.0 },
        "typography": {
            "regular": { "tickSize": 8.5, "axisLabelSize": 9.0, "valueSize": 8.5, "legendSize": 8.5 },
            "compact": { "tickSize": 7.0, "axisLabelSize": 7.5, "valueSize": 7.0, "legendSize": 7.0 }
        }
    });

    let spec = json!({
        "metadata": { "title": "XY Layout Badges" },
        "defaultPageSize": { "width": 460.0, "height": 280.0 },
        "themes": themes,
        "defaultTheme": "light",
        "pages": [
            {
                "type": "page",
                "id": "sc-regular",
                "root": {
                    "type": "chart",
                    "label": "sc-reg",
                    "spec": {
                        "type": "scatter",
                        "series": [{ "name": "Alpha", "points": [{ "x": 10.0, "y": 20.0 }, { "x": 40.0, "y": 50.0 }] }]
                    }
                }
            },
            {
                "type": "page",
                "id": "bb-compact-clipped",
                "root": {
                    "type": "box",
                    "width": 240.0,
                    "height": 220.0,
                    "child": {
                        "type": "chart",
                        "label": "bb-narrow-clip",
                        "spec": {
                            "type": "bubble",
                            "series": [{
                                "name": "EMEA",
                                "points": [
                                    { "x": 20.0, "y": 30.0, "size": 25.0 },
                                    { "x": 140.0, "y": 50.0, "size": 100.0 }
                                ]
                            }],
                            "xLim": { "min": 0.0, "max": 100.0 }
                        }
                    }
                }
            }
        ]
    });

    let compiled = compile_value(&spec, &fonts, &images);
    assert!(
        compiled.diagnostics().is_empty(),
        "{:?}",
        compiled.diagnostics()
    );
    let md = compiled
        .to_markdown(MarkdownView::Layout, &MarkdownOptions::default())
        .unwrap();

    let sc_line = md
        .lines()
        .find(|l| l.contains("(`sc-reg`)"))
        .expect("expected sc-reg line");
    assert!(
        sc_line.contains("| scatter | plotBox: ")
            && !sc_line.contains("| compact(")
            && !sc_line.contains("| clipped"),
        "unexpected scatter line: {sc_line}"
    );

    let bb_line = md
        .lines()
        .find(|l| l.contains("(`bb-narrow-clip`)"))
        .expect("expected bb-narrow-clip line");
    assert!(
        bb_line.contains("| bubble | plotBox: ")
            && bb_line.contains("pt (L")
            && bb_line.contains(") | x: [0, 100] | y: [")
            && bb_line.contains("| compact(narrow) | clipped"),
        "unexpected bubble line: {bb_line}"
    );
}

#[test]
fn chart_layout_audit_cues_scenarios_1_to_5_domains_seg_labels_failure_parity_and_extremes() {
    let fonts = default_latin_fonts();
    let images = ImageAssets::new();
    let mut themes = standard_themes();
    themes["light"]["chart"] = json!({
        "fontRole": "sans",
        "series": ["#2563eb", "#10b981", "#f59e0b"],
        "actualColor": "#1e3a8a",
        "forecastColor": "#93c5fd",
        "positiveColor": "#166534",
        "negativeColor": "#991b1b",
        "mutedBarColor": "#a1a1a1",
        "axisColor": "#64748b",
        "gridColor": "#e2e8f0",
        "labelColor": "#0f172a",
        "mutedLabelColor": "#475569",
        "forecastZoneFill": "#f1f5f9",
        "legendCardFill": "#ffffff",
        "legendCardBorder": "#cbd5e1",
        "calloutFill": "#f8fafc",
        "referenceLineColor": "#475569",
        "markerHaloColor": "#ffffff",
        "compactThresholds": { "narrowWidth": 280.0, "shortHeight": 180.0 },
        "minPlotSize": { "width": 80.0, "height": 50.0 },
        "typography": {
            "regular": { "tickSize": 8.5, "axisLabelSize": 9.0, "valueSize": 8.5, "legendSize": 8.5 },
            "compact": { "tickSize": 7.0, "axisLabelSize": 7.5, "valueSize": 7.0, "legendSize": 7.0 }
        }
    });

    let secondary_overlay = |values: Value, y_lim: Option<Value>| -> Value {
        let mut axis = json!({
            "type": "secondary",
            "valueFmt": "{:.0%}",
            "axisLabel": "Margin"
        });
        if let Some(lim) = y_lim {
            axis["yLim"] = lim;
        }
        json!({
            "type": "lineOverlay",
            "values": values,
            "axis": axis,
            "label": "Margin"
        })
    };

    let chart_page = |id: &str, w: f64, h: f64, label: &str, spec: Value| -> Value {
        json!({
            "type": "page",
            "id": id,
            "size": { "width": w.max(460.0), "height": h.max(280.0) },
            "root": {
                "type": "box",
                "width": w,
                "height": h,
                "align": "stretch",
                "valign": "stretch",
                "child": {
                    "type": "chart",
                    "label": label,
                    "spec": spec
                }
            }
        })
    };

    // Scenarios 1, 2, 3: All 11 presets (vertical w/ & w/o y2, horizontal auto & explicit xLim, XY).
    let presets_doc = json!({
        "metadata": { "title": "Chart Domain Cues All Presets" },
        "defaultPageSize": { "width": 460.0, "height": 280.0 },
        "themes": themes.clone(),
        "defaultTheme": "light",
        "pages": [
            // Scenario 1: 5 vertical presets without secondary axis
            chart_page("v-tb", 460.0, 280.0, "v-tb", json!({
                "type": "timelineBars",
                "categories": ["Q1", "Q2"],
                "values": [40.0, 80.0],
                "valueFmt": "${:.0f}M"
            })),
            chart_page("v-stb", 460.0, 280.0, "v-stb", json!({
                "type": "stackedTimelineBars",
                "categories": ["Q1", "Q2"],
                "series": [
                    { "name": "A", "values": [40.0, 60.0] },
                    { "name": "B", "values": [30.0, 40.0] }
                ],
                "yLim": { "min": 0.0, "max": 100.0 },
                "segmentLabels": "none"
            })),
            chart_page("v-gb", 460.0, 280.0, "v-gb", json!({
                "type": "groupedBars",
                "categories": ["Q1", "Q2"],
                "series": [
                    { "name": "A", "values": [20.0, 50.0] },
                    { "name": "B", "values": [30.0, 60.0] }
                ],
                "yLim": { "min": 0.0, "max": 80.0 }
            })),
            chart_page("v-vb", 460.0, 280.0, "v-vb", json!({
                "type": "varianceBridge",
                "steps": [
                    { "label": "Start", "kind": "total", "value": 100.0 },
                    { "label": "Delta", "kind": "delta", "value": 25.0 },
                    { "label": "End", "kind": "total", "value": 125.0 }
                ],
                "yLim": { "min": 0.0, "max": 150.0 }
            })),
            chart_page("v-msl", 460.0, 280.0, "v-msl", json!({
                "type": "multiScenarioLines",
                "categories": ["Q1", "Q2"],
                "series": [{ "name": "Base", "values": [12.5, 27.5] }],
                "yLim": { "min": 10.0, "max": 30.0 },
                "valueFmt": "{:.0f}%"
            })),
            // Scenario 1: all 5 vertical presets WITH secondary right axis (`y2`)
            chart_page("v-tb-sec", 460.0, 280.0, "v-tb-sec", json!({
                "type": "timelineBars",
                "categories": ["Q1", "Q2"],
                "values": [40.0, 80.0],
                "yLim": { "min": 0.0, "max": 100.0 },
                "marks": [secondary_overlay(json!([0.15, 0.30]), Some(json!({ "min": 0.0, "max": 0.4 })))]
            })),
            chart_page("v-stb-sec", 460.0, 280.0, "v-stb-sec", json!({
                "type": "stackedTimelineBars",
                "categories": ["Q1", "Q2"],
                "series": [
                    { "name": "A", "values": [40.0, 60.0] },
                    { "name": "B", "values": [30.0, 40.0] }
                ],
                "yLim": { "min": 0.0, "max": 100.0 },
                "marks": [secondary_overlay(json!([0.1, 0.25]), Some(json!({ "min": 0.0, "max": 0.5 })))]
            })),
            chart_page("v-gb-sec", 460.0, 280.0, "v-gb-sec", json!({
                "type": "groupedBars",
                "categories": ["Q1", "Q2"],
                "series": [
                    { "name": "A", "values": [20.0, 50.0] },
                    { "name": "B", "values": [30.0, 60.0] }
                ],
                "yLim": { "min": 0.0, "max": 80.0 },
                "marks": [secondary_overlay(json!([0.2, 0.35]), Some(json!({ "min": 0.0, "max": 0.5 })))]
            })),
            chart_page("v-vb-sec", 460.0, 280.0, "v-vb-sec", json!({
                "type": "varianceBridge",
                "steps": [
                    { "label": "Start", "kind": "total", "value": 100.0 },
                    { "label": "Delta", "kind": "delta", "value": 25.0 },
                    { "label": "End", "kind": "total", "value": 125.0 }
                ],
                "yLim": { "min": 0.0, "max": 150.0 },
                "marks": [secondary_overlay(json!([0.1, 0.2, 0.3]), Some(json!({ "min": 0.0, "max": 0.4 })))]
            })),
            chart_page("v-msl-sec", 460.0, 280.0, "v-msl-sec", json!({
                "type": "multiScenarioLines",
                "categories": ["Q1", "Q2"],
                "series": [{ "name": "Base", "values": [12.5, 27.5] }],
                "yLim": { "min": 10.0, "max": 30.0 },
                "endLabels": "none",
                "marks": [secondary_overlay(json!([0.15, 0.35]), Some(json!({ "min": 0.0, "max": 0.5 })))]
            })),
            // Scenario 2: 4 horizontal presets (auto-domain + explicit xLim clipped)
            chart_page("h-hb-auto", 460.0, 280.0, "h-hb-auto", json!({
                "type": "horizontalBars",
                "categories": ["North", "South"],
                "values": [40.0, 95.0]
            })),
            chart_page("h-hb-clip", 460.0, 280.0, "h-hb-clip", json!({
                "type": "horizontalBars",
                "categories": ["North", "South"],
                "values": [40.0, 120.0],
                "xLim": { "min": 0.0, "max": 100.0 }
            })),
            chart_page("h-ghb-auto", 460.0, 280.0, "h-ghb-auto", json!({
                "type": "groupedHorizontalBars",
                "categories": ["A", "B"],
                "series": [
                    { "name": "S1", "values": [30.0, 75.0] },
                    { "name": "S2", "values": [20.0, 50.0] }
                ]
            })),
            chart_page("h-shb-auto", 460.0, 280.0, "h-shb-auto", json!({
                "type": "stackedHorizontalBars",
                "categories": ["A", "B"],
                "series": [
                    { "name": "S1", "values": [0.6, 0.4] },
                    { "name": "S2", "values": [0.4, 0.6] }
                ],
                "valueFmt": "{:.0%}"
            })),
            chart_page("h-ff-auto", 460.0, 280.0, "h-ff-auto", json!({
                "type": "footballField",
                "ranges": [
                    { "label": "DCF", "low": 100.0, "high": 150.0, "midpoint": 125.0 },
                    { "label": "Comps", "low": 110.0, "high": 140.0 }
                ]
            })),
            chart_page("h-ff-clip", 460.0, 280.0, "h-ff-clip", json!({
                "type": "footballField",
                "ranges": [
                    { "label": "DCF", "low": 80.0, "high": 180.0, "midpoint": 125.0 }
                ],
                "xLim": { "min": 100.0, "max": 160.0 }
            })),
            // Scenario 3: Dual-numeric XY presets (scatter + bubble, regular and compact+clipped)
            chart_page("xy-sc", 460.0, 280.0, "xy-sc", json!({
                "type": "scatter",
                "series": [{ "name": "Alpha", "points": [{ "x": 10.0, "y": 20.0 }, { "x": 40.0, "y": 50.0 }] }],
                "xLim": { "min": 0.0, "max": 50.0 },
                "yLim": { "min": 10.0, "max": 60.0 }
            })),
            chart_page("xy-bb-cc", 240.0, 160.0, "xy-bb-cc", json!({
                "type": "bubble",
                "series": [{
                    "name": "EMEA",
                    "points": [
                        { "x": 20.0, "y": 30.0, "size": 25.0 },
                        { "x": 140.0, "y": 50.0, "size": 100.0 }
                    ]
                }],
                "xLim": { "min": 0.0, "max": 100.0 },
                "yLim": { "min": 0.0, "max": 80.0 }
            }))
        ]
    });

    let presets_compiled = compile_value(&presets_doc, &fonts, &images);
    assert!(
        presets_compiled.diagnostics().is_empty(),
        "{:?}",
        presets_compiled.diagnostics()
    );
    let presets_md = presets_compiled
        .to_markdown(MarkdownView::Layout, &MarkdownOptions::default())
        .unwrap();
    let presets_md_2 = presets_compiled
        .to_markdown(MarkdownView::Layout, &MarkdownOptions::default())
        .unwrap();
    assert_eq!(presets_md, presets_md_2);

    let line_in = |md: &str, label: &str| -> String {
        let needle = format!("`chart` (`{label}`)");
        md.lines()
            .find(|l| l.contains(&needle))
            .unwrap_or_else(|| panic!("missing chart line for {label} in:\n{md}"))
            .to_owned()
    };

    // Scenario 1 checks (vertical w/o y2)
    let v_tb = line_in(&presets_md, "v-tb");
    assert!(
        v_tb.contains("pt (L")
            && v_tb.ends_with(") | y: [0, 100]")
            && !v_tb.contains("| x:")
            && !v_tb.contains("| y2:")
            && !v_tb.contains("| segLabels:"),
        "unexpected v-tb: {v_tb}"
    );
    for (label, expected_tail) in [
        ("v-stb", ") | y: [0, 100] | legend: top (1r)"),
        ("v-gb", ") | y: [0, 80] | legend: top (1r)"),
        ("v-vb", ") | y: [0, 150]"),
        ("v-msl", ") | y: [10, 30] | endLabels: 1"),
    ] {
        let line = line_in(&presets_md, label);
        assert!(
            line.contains("pt (L")
                && line.ends_with(expected_tail)
                && !line.contains("| x:")
                && !line.contains("| y2:")
                && !line.contains("| segLabels:"),
            "unexpected {label}: {line}"
        );
    }

    // Scenario 1 checks (vertical WITH y2)
    for (label, expected_y, expected_y2) in [
        ("v-tb-sec", "[0, 100]", "[0, 0.4]"),
        ("v-stb-sec", "[0, 100]", "[0, 0.5]"),
        ("v-gb-sec", "[0, 80]", "[0, 0.5]"),
        ("v-vb-sec", "[0, 150]", "[0, 0.4]"),
        ("v-msl-sec", "[10, 30]", "[0, 0.5]"),
    ] {
        let line = line_in(&presets_md, label);
        assert!(
            line.contains("pt (L")
                && line.ends_with(&format!(
                    ") | y: {expected_y} | y2: {expected_y2} | legend: top (1r)"
                ))
                && !line.contains("| x:")
                && !line.contains("| segLabels:"),
            "unexpected {label}: {line}"
        );
    }

    // Scenario 2 checks (horizontal presets)
    for (label, expected_tail) in [
        ("h-hb-auto", ") | x: [0, 100]"),
        ("h-hb-clip", ") | x: [0, 100] | clipped"),
        ("h-ghb-auto", ") | x: [0, 80] | legend: top (1r)"),
        ("h-shb-auto", ") | x: [0, 1] | legend: top (1r)"),
        ("h-ff-auto", ") | x: [100, 150]"),
        ("h-ff-clip", ") | x: [100, 160] | clipped"),
    ] {
        let line = line_in(&presets_md, label);
        assert!(
            line.contains("pt (L")
                && line.ends_with(expected_tail)
                && !line.contains("| y:")
                && !line.contains("| y2:")
                && !line.contains("| segLabels:"),
            "unexpected {label}: {line}"
        );
    }

    // Scenario 3 checks (XY presets)
    let xy_sc = line_in(&presets_md, "xy-sc");
    assert!(
        xy_sc.contains("pt (L")
            && xy_sc.ends_with(") | x: [0, 50] | y: [10, 60] | legend: top (1r)")
            && !xy_sc.contains("| y2:")
            && !xy_sc.contains("| segLabels:"),
        "unexpected xy-sc: {xy_sc}"
    );
    let xy_bb = line_in(&presets_md, "xy-bb-cc");
    assert!(
        xy_bb.contains("pt (L")
            && xy_bb.ends_with(
                ") | x: [0, 100] | y: [0, 80] | legend: top (1r) | compact(narrow, short) | clipped"
            )
            && !xy_bb.contains("| y2:")
            && !xy_bb.contains("| segLabels:"),
        "unexpected xy-bb-cc: {xy_bb}"
    );

    // Scenario 4: Inside-segment label counts (`segLabels: <fitted>/<drawn>`) on both stacked presets.
    let seg_doc = json!({
        "metadata": { "title": "Stacked Segment Label Cues" },
        "defaultPageSize": { "width": 460.0, "height": 280.0 },
        "themes": themes.clone(),
        "defaultTheme": "light",
        "pages": [
            // (a) Full fit
            chart_page("stb-full", 460.0, 280.0, "stb-full", json!({
                "type": "stackedTimelineBars",
                "categories": ["Q1", "Q2"],
                "series": [
                    { "name": "Core", "values": [50.0, 60.0] },
                    { "name": "Cloud", "values": [50.0, 40.0] }
                ],
                "yLim": { "min": 0.0, "max": 100.0 },
                "showTotals": false,
                "segmentLabels": "fit",
                "legendLoc": "none"
            })),
            chart_page("shb-full", 460.0, 280.0, "shb-full", json!({
                "type": "stackedHorizontalBars",
                "categories": ["North", "South"],
                "series": [
                    { "name": "Core", "values": [0.55, 0.60] },
                    { "name": "Cloud", "values": [0.45, 0.40] }
                ],
                "valueFmt": "{:.0%}",
                "xLim": { "min": 0.0, "max": 1.0 },
                "showTotals": false,
                "segmentLabels": "fit",
                "legendLoc": "none"
            })),
            // (b) Partial omission (sliver + pointMarker occlusion + corner legend card occlusion)
            chart_page("stb-partial", 460.0, 280.0, "stb-partial", json!({
                "type": "stackedTimelineBars",
                "categories": ["Q1", "Q2"],
                "series": [
                    { "name": "Core", "values": [50.0, 50.0] },
                    { "name": "Cloud", "values": [1.0, 40.0] }
                ],
                "yLim": { "min": 0.0, "max": 100.0 },
                "showTotals": false,
                "segmentLabels": "fit",
                "legendLoc": "none",
                "marks": [{ "type": "pointMarker", "categoryIndex": 1, "value": 25.0 }]
            })),
            chart_page("shb-legend-occ", 460.0, 220.0, "shb-legend-occ", json!({
                "type": "stackedHorizontalBars",
                "categories": ["Top", "Mid", "Bottom"],
                "series": [
                    { "name": "Core Platform Segment", "values": [70.0, 50.0, 50.0] },
                    { "name": "Growth Segment", "values": [30.0, 50.0, 50.0] }
                ],
                "xLim": { "min": 0.0, "max": 100.0 },
                "showTotals": false,
                "segmentLabels": "fit",
                "legendLoc": "upperRight"
            })),
            chart_page("shb-legend-control", 460.0, 220.0, "shb-legend-control", json!({
                "type": "stackedHorizontalBars",
                "categories": ["Top", "Mid", "Bottom"],
                "series": [
                    { "name": "Core Platform Segment", "values": [70.0, 50.0, 50.0] },
                    { "name": "Growth Segment", "values": [30.0, 50.0, 50.0] }
                ],
                "xLim": { "min": 0.0, "max": 100.0 },
                "showTotals": false,
                "segmentLabels": "fit",
                "legendLoc": "none"
            })),
            // (c) Zero values excluded from drawn + all-zero emits 0/0
            chart_page("stb-zeros", 460.0, 280.0, "stb-zeros", json!({
                "type": "stackedTimelineBars",
                "categories": ["Q1", "Q2"],
                "series": [
                    { "name": "Core", "values": [50.0, 0.0] },
                    { "name": "Cloud", "values": [0.0, 50.0] }
                ],
                "yLim": { "min": 0.0, "max": 100.0 },
                "showTotals": false,
                "segmentLabels": "fit",
                "legendLoc": "none"
            })),
            chart_page("shb-all-zero", 460.0, 280.0, "shb-all-zero", json!({
                "type": "stackedHorizontalBars",
                "categories": ["North", "South"],
                "series": [{ "name": "Core", "values": [0.0, 0.0] }],
                "xLim": { "min": 0.0, "max": 100.0 },
                "showTotals": false,
                "segmentLabels": "fit",
                "legendLoc": "none"
            })),
            // (d) Explicit limit clipping: partial clip + wholly clipped -> 0/0 | clipped, plus full cue order
            chart_page("stb-clip-order", 240.0, 160.0, "stb-clip-order", json!({
                "type": "stackedTimelineBars",
                "categories": ["Q1", "Q2"],
                "series": [
                    { "name": "Core", "values": [60.0, 60.0] },
                    { "name": "Cloud", "values": [40.0, 40.0] }
                ],
                "yLim": { "min": 0.0, "max": 50.0 },
                "showTotals": false,
                "segmentLabels": "fit",
                "legendLoc": "none",
                "marks": [secondary_overlay(json!([0.1, 0.2]), Some(json!({ "min": 0.0, "max": 0.5 })))]
            })),
            chart_page("shb-wholly-clipped", 460.0, 280.0, "shb-wholly-clipped", json!({
                "type": "stackedHorizontalBars",
                "categories": ["North", "South"],
                "series": [{ "name": "Core", "values": [10.0, 20.0] }],
                "xLim": { "min": 50.0, "max": 100.0 },
                "showTotals": false,
                "segmentLabels": "fit",
                "legendLoc": "none"
            })),
            // (e) segmentLabels: "none" omits segLabels
            chart_page("shb-none", 460.0, 280.0, "shb-none", json!({
                "type": "stackedHorizontalBars",
                "categories": ["North", "South"],
                "series": [{ "name": "Core", "values": [50.0, 50.0] }],
                "xLim": { "min": 0.0, "max": 100.0 },
                "showTotals": false,
                "segmentLabels": "none",
                "legendLoc": "none"
            }))
        ]
    });

    let seg_compiled = compile_value(&seg_doc, &fonts, &images);
    assert!(
        seg_compiled.diagnostics().is_empty(),
        "{:?}",
        seg_compiled.diagnostics()
    );
    let seg_md = seg_compiled
        .to_markdown(MarkdownView::Layout, &MarkdownOptions::default())
        .unwrap();

    assert!(
        line_in(&seg_md, "stb-full").ends_with(") | y: [0, 100] | segLabels: 4/4"),
        "unexpected stb-full: {}",
        line_in(&seg_md, "stb-full")
    );
    assert!(
        line_in(&seg_md, "shb-full").ends_with(") | x: [0, 1] | segLabels: 4/4"),
        "unexpected shb-full: {}",
        line_in(&seg_md, "shb-full")
    );
    assert!(
        line_in(&seg_md, "stb-partial").ends_with(") | y: [0, 100] | segLabels: 2/4"),
        "unexpected stb-partial: {}",
        line_in(&seg_md, "stb-partial")
    );
    assert!(
        line_in(&seg_md, "shb-legend-occ")
            .ends_with(") | x: [0, 100] | legend: upperRight (overlaps series) | segLabels: 5/6"),
        "unexpected shb-legend-occ: {}",
        line_in(&seg_md, "shb-legend-occ")
    );
    assert!(
        line_in(&seg_md, "shb-legend-control").ends_with(") | x: [0, 100] | segLabels: 6/6"),
        "unexpected shb-legend-control: {}",
        line_in(&seg_md, "shb-legend-control")
    );
    assert!(
        line_in(&seg_md, "stb-zeros").ends_with(") | y: [0, 100] | segLabels: 2/2"),
        "unexpected stb-zeros: {}",
        line_in(&seg_md, "stb-zeros")
    );
    assert!(
        line_in(&seg_md, "shb-all-zero").ends_with(") | x: [0, 100] | segLabels: 0/0"),
        "unexpected shb-all-zero: {}",
        line_in(&seg_md, "shb-all-zero")
    );
    assert!(
        line_in(&seg_md, "stb-clip-order").ends_with(
            ") | y: [0, 50] | y2: [0, 0.5] | segLabels: 2/2 | compact(narrow, short) | clipped"
        ),
        "unexpected stb-clip-order: {}",
        line_in(&seg_md, "stb-clip-order")
    );
    assert!(
        line_in(&seg_md, "shb-wholly-clipped")
            .ends_with(") | x: [50, 100] | segLabels: 0/0 | clipped"),
        "unexpected shb-wholly-clipped: {}",
        line_in(&seg_md, "shb-wholly-clipped")
    );
    let shb_none = line_in(&seg_md, "shb-none");
    assert!(
        shb_none.ends_with(") | x: [0, 100]") && !shb_none.contains("| segLabels:"),
        "unexpected shb-none: {shb_none}"
    );

    // Scenario 5: Failure-state parity & extreme numeric formatting.
    let extreme_doc = json!({
        "metadata": { "title": "Failure Parity & Extreme Domains" },
        "defaultPageSize": { "width": 520.0, "height": 280.0 },
        "themes": themes,
        "defaultTheme": "light",
        "pages": [
            // (a) CHART_TOO_SMALL with segmentLabels: "fit", explicit yLim that would clip, and secondary axis
            chart_page("s5-too-small", 70.0, 45.0, "s5-too-small", json!({
                "type": "stackedTimelineBars",
                "categories": ["Q1", "Q2"],
                "series": [{ "name": "Core", "values": [50.0, 150.0] }],
                "yLim": { "min": 20.0, "max": 100.0 },
                "segmentLabels": "fit",
                "marks": [secondary_overlay(json!([0.1, 0.2]), Some(json!({ "min": 0.0, "max": 0.4 })))]
            })),
            // (b) UNBOUNDED_SIZE
            {
                "type": "page",
                "id": "s5-unbounded",
                "root": {
                    "type": "stack",
                    "children": [{
                        "node": {
                            "type": "chart",
                            "label": "s5-unbounded",
                            "spec": {
                                "type": "stackedTimelineBars",
                                "categories": ["Q1", "Q2"],
                                "series": [{ "name": "Core", "values": [50.0, 60.0] }],
                                "yLim": { "min": 0.0, "max": 100.0 },
                                "segmentLabels": "fit"
                            }
                        }
                    }]
                }
            },
            // (c1) [0, 1e16] readable -> formats compactly via {v:e}
            chart_page("s5-1e16", 520.0, 280.0, "s5-1e16", json!({
                "type": "timelineBars",
                "categories": ["Q1", "Q2"],
                "values": [4e15, 8e15],
                "yLim": { "min": 0.0, "max": 1e16 },
                "showValues": false
            })),
            // (c2) [-5e307, 5e307] extreme finite span triggering CHART_TOO_SMALL -> formats via {v:e}
            chart_page("s5-5e307", 520.0, 280.0, "s5-5e307", json!({
                "type": "timelineBars",
                "categories": ["Q1", "Q2"],
                "values": [-2e307, 2e307],
                "yLim": { "min": -5e307, "max": 5e307 },
                "showValues": false
            })),
            // (c3) [-0.0, 1e-9] -> -0.0 normalized to 0, 1e-9 via {v:e}
            chart_page("s5-1e-9", 520.0, 280.0, "s5-1e-9", json!({
                "type": "timelineBars",
                "categories": ["Q1", "Q2"],
                "values": [2e-10, 8e-10],
                "yLim": { "min": -0.0, "max": 1e-9 },
                "showValues": false
            })),
            // (c4) Threshold boundary checks: 1e-6 stays decimal (`0.000001`), 1e15 switches to `1e15`
            chart_page("s5-threshold", 520.0, 280.0, "s5-threshold", json!({
                "type": "scatter",
                "series": [{ "name": "S", "points": [{ "x": 5e-7, "y": 5e14 }] }],
                "xLim": { "min": 0.0, "max": 1e-6 },
                "yLim": { "min": 0.0, "max": 1e15 }
            }))
        ]
    });

    let extreme_compiled = compile_value(&extreme_doc, &fonts, &images);
    let extreme_md = extreme_compiled
        .to_markdown(MarkdownView::Layout, &MarkdownOptions::default())
        .unwrap();

    let s5_small = line_in(&extreme_md, "s5-too-small");
    assert!(
        s5_small.contains("pt (L")
            && s5_small.contains(
                ") | y: [20, 100] | y2: [0, 0.4] | compact(narrow, short) | !CHART_TOO_SMALL"
            )
            && !s5_small.contains("| legend:")
            && !s5_small.contains("| segLabels:")
            && !s5_small.contains("| clipped"),
        "unexpected s5-too-small: {s5_small}"
    );

    let s5_unbounded = line_in(&extreme_md, "s5-unbounded");
    assert!(
        s5_unbounded.contains("| stackedTimelineBars | plotBox: 0x0pt | !UNBOUNDED_SIZE")
            && !s5_unbounded.contains("| x:")
            && !s5_unbounded.contains("| y:")
            && !s5_unbounded.contains("| y2:")
            && !s5_unbounded.contains("| legend:")
            && !s5_unbounded.contains("| segLabels:")
            && !s5_unbounded.contains("| compact(")
            && !s5_unbounded.contains("| clipped"),
        "unexpected s5-unbounded: {s5_unbounded}"
    );

    let s5_1e16 = line_in(&extreme_md, "s5-1e16");
    assert!(
        s5_1e16.contains("pt (L")
            && s5_1e16.ends_with(") | y: [0, 1e16]")
            && !s5_1e16.contains("!CHART_TOO_SMALL"),
        "unexpected s5-1e16: {s5_1e16}"
    );

    let s5_5e307 = line_in(&extreme_md, "s5-5e307");
    assert!(
        s5_5e307.contains("pt (L")
            && s5_5e307.contains(") | y: [-5e307, 5e307] | !CHART_TOO_SMALL")
            && !s5_5e307.contains("| clipped")
            && !s5_5e307.contains("| segLabels:"),
        "unexpected s5-5e307: {s5_5e307}"
    );

    let s5_1e_9 = line_in(&extreme_md, "s5-1e-9");
    assert!(
        s5_1e_9.contains("pt (L")
            && s5_1e_9.ends_with(") | y: [0, 1e-9]")
            && !s5_1e_9.contains("-0"),
        "unexpected s5-1e-9: {s5_1e_9}"
    );

    let s5_threshold = line_in(&extreme_md, "s5-threshold");
    assert!(
        s5_threshold.contains("pt (L")
            && s5_threshold.ends_with(") | x: [0, 0.000001] | y: [0, 1e15] | legend: top (1r)"),
        "unexpected s5-threshold: {s5_threshold}"
    );
}

#[test]
fn c10_scenario_9_polar_markdown_layout_omits_axis_domains() {
    let fonts = default_latin_fonts();
    let images = ImageAssets::new();
    let mut themes = standard_themes();
    themes["light"]["chart"] = json!({
        "fontRole": "sans",
        "series": ["accent", "#10b981", "#f59e0b"],
        "actualColor": "accent",
        "forecastColor": "#93c5fd",
        "positiveColor": "#166534",
        "negativeColor": "#991b1b",
        "mutedBarColor": "#a1a1a1",
        "axisColor": "border",
        "gridColor": "#e2e8f0",
        "labelColor": "ink",
        "mutedLabelColor": "muted",
        "forecastZoneFill": "#f1f5f9b4",
        "legendCardFill": "#ffffffeb",
        "legendCardBorder": "border",
        "calloutFill": "bg",
        "referenceLineColor": "muted",
        "markerHaloColor": "bg",
        "compactThresholds": { "narrowWidth": 300.0, "shortHeight": 190.0 },
        "minPlotSize": { "width": 80.0, "height": 50.0 },
        "typography": {
            "regular": { "tickSize": 8.5, "axisLabelSize": 9.0, "valueSize": 8.5, "legendSize": 8.5 },
            "compact": { "tickSize": 7.0, "axisLabelSize": 7.5, "valueSize": 7.0, "legendSize": 7.0 }
        }
    });

    let spec = json!({
        "metadata": { "title": "Polar Audit" },
        "defaultPageSize": { "width": 480.0, "height": 260.0 },
        "themes": themes,
        "defaultTheme": "light",
        "pages": [
            {
                "type": "page",
                "id": "pie-page",
                "root": {
                    "type": "box",
                    "padding": { "top": 10.0, "right": 10.0, "bottom": 10.0, "left": 10.0 },
                    "child": {
                        "type": "chart",
                        "label": "asset-pie",
                        "spec": {
                            "type": "pie",
                            "slices": [
                                { "label": "Equities", "value": 55.0 },
                                { "label": "Bonds", "value": 30.0 },
                                { "label": "Cash", "value": 15.0 }
                            ]
                        }
                    }
                }
            },
            {
                "type": "page",
                "id": "donut-page",
                "root": {
                    "type": "box",
                    "padding": { "top": 10.0, "right": 10.0, "bottom": 10.0, "left": 10.0 },
                    "child": {
                        "type": "chart",
                        "label": "aum-donut",
                        "spec": {
                            "type": "donut",
                            "slices": [
                                { "label": "Americas", "value": 60.0 },
                                { "label": "EMEA", "value": 40.0 }
                            ],
                            "centerValue": "$4.2B",
                            "centerLabel": "Total AUM"
                        }
                    }
                }
            }
        ]
    });

    let compiled = compile_value(&spec, &fonts, &images);
    assert!(compiled.diagnostics().is_empty());
    let md_a = compiled
        .to_markdown(MarkdownView::Layout, &MarkdownOptions::default())
        .unwrap();
    let md_b = compiled
        .to_markdown(MarkdownView::Layout, &MarkdownOptions::default())
        .unwrap();
    assert_eq!(md_a, md_b);

    let pie_line = md_a
        .lines()
        .find(|l| l.contains("`chart` (`asset-pie`)"))
        .expect("expected asset-pie markdown line");
    assert!(
        pie_line.contains("| pie | plotBox: ")
            && pie_line.contains("| r: ")
            && pie_line.ends_with("| sliceLabels: 3in/0out")
            && !pie_line.contains("| x:")
            && !pie_line.contains("| y:")
            && !pie_line.contains("| y2:")
            && !pie_line.contains("| segLabels:"),
        "unexpected pie line: {pie_line}"
    );

    let donut_line = md_a
        .lines()
        .find(|l| l.contains("`chart` (`aum-donut`)"))
        .expect("expected aum-donut markdown line");
    assert!(
        donut_line.contains("| donut | plotBox: ")
            && donut_line.contains("| r: ")
            && donut_line.ends_with("| sliceLabels: 2in/0out")
            && !donut_line.contains("| x:")
            && !donut_line.contains("| y:")
            && !donut_line.contains("| y2:")
            && !donut_line.contains("| segLabels:"),
        "unexpected donut line: {donut_line}"
    );
}

#[test]
fn polar_markdown_scenario_2_cues_across_label_modes_error_states_and_cartesian_isolation() {
    let fonts = default_latin_fonts();
    let images = ImageAssets::new();
    let mut themes = standard_themes();
    themes["light"]["chart"] = json!({
        "fontRole": "sans",
        "series": ["accent", "#10b981", "#f59e0b", "#6366f1", "#ec4899", "#14b8a6"],
        "actualColor": "accent",
        "forecastColor": "#93c5fd",
        "positiveColor": "#166534",
        "negativeColor": "#991b1b",
        "mutedBarColor": "#a1a1a1",
        "axisColor": "border",
        "gridColor": "#e2e8f0",
        "labelColor": "ink",
        "mutedLabelColor": "muted",
        "forecastZoneFill": "#f1f5f9b4",
        "legendCardFill": "#ffffffeb",
        "legendCardBorder": "border",
        "calloutFill": "bg",
        "referenceLineColor": "muted",
        "markerHaloColor": "bg",
        "compactThresholds": { "narrowWidth": 300.0, "shortHeight": 190.0 },
        "minPlotSize": { "width": 80.0, "height": 50.0 },
        "typography": {
            "regular": { "tickSize": 8.5, "axisLabelSize": 9.0, "valueSize": 8.5, "legendSize": 8.5 },
            "compact": { "tickSize": 7.0, "axisLabelSize": 7.5, "valueSize": 7.0, "legendSize": 7.0 }
        }
    });

    let chart_page = |id: &str, w: f64, h: f64, label: &str, spec: Value| -> Value {
        json!({
            "type": "page",
            "id": id,
            "size": { "width": w.max(480.0), "height": h.max(280.0) },
            "root": {
                "type": "box",
                "width": w,
                "height": h,
                "child": {
                    "type": "chart",
                    "label": label,
                    "spec": spec
                }
            }
        })
    };

    let tall_legend_slices: Vec<Value> = (1..=12)
        .map(|i| json!({ "label": format!("Category {i}"), "value": 10.0 }))
        .collect();

    let spec = json!({
        "metadata": { "title": "Polar Markdown Cues" },
        "defaultPageSize": { "width": 480.0, "height": 280.0 },
        "themes": themes,
        "defaultTheme": "light",
        "pages": [
            // (a) All-inside pie & donut
            chart_page("p-all-in-pie", 420.0, 240.0, "all-in-pie", json!({
                "type": "pie",
                "slices": [
                    { "label": "Equities", "value": 55.0 },
                    { "label": "Bonds", "value": 30.0 },
                    { "label": "Cash", "value": 15.0 }
                ],
                "sliceLabels": "percent",
                "labelPlacement": "auto"
            })),
            chart_page("p-all-in-donut", 420.0, 240.0, "all-in-donut", json!({
                "type": "donut",
                "slices": [
                    { "label": "Americas", "value": 60.0 },
                    { "label": "EMEA", "value": 40.0 }
                ],
                "sliceLabels": "percent",
                "labelPlacement": "auto"
            })),
            // (b) Mixed inside/outside `auto`
            chart_page("p-mixed-pie", 420.0, 240.0, "mixed-pie", json!({
                "type": "pie",
                "slices": [
                    { "label": "Enterprise", "value": 50.0 },
                    { "label": "Mid-Market", "value": 35.0 },
                    { "label": "SMB", "value": 5.0 },
                    { "label": "Direct", "value": 4.0 },
                    { "label": "Partner", "value": 3.5 },
                    { "label": "Other", "value": 2.5 }
                ],
                "sliceLabels": "percent",
                "labelPlacement": "auto",
                "legendLoc": "right"
            })),
            // (c) All-outside donut (compact viewport to verify `r` + `sliceLabels` precede `compact(...)`)
            chart_page("p-all-out-donut", 280.0, 180.0, "all-out-donut", json!({
                "type": "donut",
                "slices": [
                    { "label": "North America", "value": 45.0 },
                    { "label": "EMEA", "value": 30.0 },
                    { "label": "APAC", "value": 25.0 }
                ],
                "sliceLabels": "nameAndPercent",
                "labelPlacement": "outside",
                "legendLoc": "none"
            })),
            // (d) `sliceLabels: "none"` (pie regular + donut compact to verify `r` precedes `compact(...)`)
            chart_page("p-none-pie", 420.0, 240.0, "none-pie", json!({
                "type": "pie",
                "slices": [
                    { "label": "Core", "value": 70.0 },
                    { "label": "Growth", "value": 30.0 }
                ],
                "sliceLabels": "none"
            })),
            chart_page("p-none-donut", 260.0, 170.0, "none-donut", json!({
                "type": "donut",
                "slices": [
                    { "label": "Core", "value": 70.0 },
                    { "label": "Growth", "value": 30.0 }
                ],
                "sliceLabels": "none",
                "legendLoc": "none"
            })),
            // (e) `labelPlacement: "inside"` overflow (`CHART_LABEL_COLLISION`) still emits `r` + `sliceLabels`
            chart_page("p-inside-collision", 420.0, 240.0, "inside-collision", json!({
                "type": "pie",
                "slices": [
                    { "label": "Major", "value": 97.0 },
                    { "label": "Tiny", "value": 3.0 }
                ],
                "sliceLabels": "percent",
                "labelPlacement": "inside",
                "legendLoc": "none"
            })),
            // (f1) CHART_TOO_SMALL: tiny viewport
            chart_page("p-small-vp", 70.0, 45.0, "small-vp-pie", json!({
                "type": "pie",
                "slices": [
                    { "label": "A", "value": 60.0 },
                    { "label": "B", "value": 40.0 }
                ]
            })),
            // (f2) CHART_TOO_SMALL: diameter floor via wide outside callouts
            chart_page("p-small-diam", 140.0, 120.0, "small-diam-donut", json!({
                "type": "donut",
                "slices": [
                    { "label": "VeryLongLeftHemisphereLabel", "value": 50.0 },
                    { "label": "VeryLongRightHemisphereLabel", "value": 50.0 }
                ],
                "sliceLabels": "nameAndPercent",
                "labelPlacement": "outside",
                "legendLoc": "none"
            })),
            // (f3) CHART_TOO_SMALL: tall right legend
            chart_page("p-small-legend", 360.0, 100.0, "small-legend-pie", json!({
                "type": "pie",
                "slices": tall_legend_slices,
                "sliceLabels": "none",
                "legendLoc": "right"
            })),
            // (g) UNBOUNDED_SIZE
            {
                "type": "page",
                "id": "p-unbounded-polar",
                "root": {
                    "type": "stack",
                    "children": [{
                        "node": {
                            "type": "chart",
                            "label": "unbounded-donut",
                            "spec": {
                                "type": "donut",
                                "slices": [
                                    { "label": "A", "value": 60.0 },
                                    { "label": "B", "value": 40.0 }
                                ]
                            }
                        }
                    }]
                }
            },
            // Cartesian + XY control charts: must NOT emit `| r:` or `| sliceLabels:`
            chart_page("p-cartesian-ctrl", 420.0, 240.0, "cartesian-ctrl", json!({
                "type": "stackedHorizontalBars",
                "categories": ["North", "South"],
                "series": [
                    { "name": "Core", "values": [60.0, 55.0] },
                    { "name": "Cloud", "values": [40.0, 45.0] }
                ],
                "xLim": { "min": 0.0, "max": 100.0 },
                "showTotals": false,
                "segmentLabels": "fit",
                "legendLoc": "none"
            })),
            chart_page("p-xy-ctrl", 420.0, 240.0, "xy-ctrl", json!({
                "type": "scatter",
                "series": [{ "name": "S", "points": [{ "x": 10.0, "y": 20.0 }, { "x": 40.0, "y": 60.0 }] }],
                "xLim": { "min": 0.0, "max": 50.0 },
                "yLim": { "min": 0.0, "max": 80.0 }
            }))
        ]
    });

    let compiled = compile_value(&spec, &fonts, &images);
    let md = compiled
        .to_markdown(MarkdownView::Layout, &MarkdownOptions::default())
        .unwrap();
    let md_repeat = compiled
        .to_markdown(MarkdownView::Layout, &MarkdownOptions::default())
        .unwrap();
    assert_eq!(md, md_repeat);

    let line_for = |label: &str| -> &str {
        let needle = format!("`chart` (`{label}`)");
        md.lines()
            .find(|line| line.contains(&needle))
            .unwrap_or_else(|| panic!("missing line for `{label}` in:\n{md}"))
    };

    let parse_polar_counts = |line: &str| -> (usize, usize) {
        let after = line
            .split("| sliceLabels: ")
            .nth(1)
            .unwrap_or_else(|| panic!("missing `| sliceLabels:` in: {line}"));
        let token = after.split(" | ").next().unwrap();
        let (in_part, out_part) = token
            .split_once('/')
            .unwrap_or_else(|| panic!("malformed sliceLabels token `{token}` in: {line}"));
        let inside: usize = in_part
            .strip_suffix("in")
            .unwrap_or_else(|| panic!("expected `in` suffix in `{token}`"))
            .parse()
            .unwrap();
        let outside: usize = out_part
            .strip_suffix("out")
            .unwrap_or_else(|| panic!("expected `out` suffix in `{token}`"))
            .parse()
            .unwrap();
        (inside, outside)
    };

    let assert_no_cartesian_cues = |line: &str| {
        assert!(!line.contains("| x:"), "unexpected | x: in {line}");
        assert!(!line.contains("| y:"), "unexpected | y: in {line}");
        assert!(!line.contains("| y2:"), "unexpected | y2: in {line}");
        assert!(
            !line.contains("| segLabels:"),
            "unexpected | segLabels: in {line}"
        );
    };

    // (a) All-inside pie & donut
    let all_in_pie = line_for("all-in-pie");
    assert_no_cartesian_cues(all_in_pie);
    assert!(
        all_in_pie.contains("| pie | plotBox: ")
            && all_in_pie.contains("pt (L")
            && all_in_pie.contains(") | legend: right (3r) | r: ")
            && all_in_pie.ends_with("pt | sliceLabels: 3in/0out"),
        "unexpected all-in-pie: {all_in_pie}"
    );

    let all_in_donut = line_for("all-in-donut");
    assert_no_cartesian_cues(all_in_donut);
    assert!(
        all_in_donut.contains("| donut | plotBox: ")
            && all_in_donut.contains("pt (L")
            && all_in_donut.contains(") | legend: right (2r) | r: ")
            && all_in_donut.ends_with("pt | sliceLabels: 2in/0out"),
        "unexpected all-in-donut: {all_in_donut}"
    );

    // (b) Mixed inside/outside `auto`
    let mixed_pie = line_for("mixed-pie");
    assert_no_cartesian_cues(mixed_pie);
    assert!(
        mixed_pie.contains("| pie | plotBox: ")
            && mixed_pie.contains(") | legend: right (6r) | r: "),
        "unexpected mixed-pie: {mixed_pie}"
    );
    let (mixed_in, mixed_out) = parse_polar_counts(mixed_pie);
    assert!(mixed_in >= 2 && mixed_out >= 2 && mixed_in + mixed_out == 6);

    // (c) All-outside compact donut: `| r: <R>pt | sliceLabels: 0in/3out | compact(narrow, short)`
    let all_out_donut = line_for("all-out-donut");
    assert_no_cartesian_cues(all_out_donut);
    assert!(
        all_out_donut.contains("| donut | plotBox: ")
            && all_out_donut.contains(") | r: ")
            && !all_out_donut.contains("| legend:")
            && all_out_donut.ends_with("pt | sliceLabels: 0in/3out | compact(narrow, short)"),
        "unexpected all-out-donut: {all_out_donut}"
    );

    // (d) `sliceLabels: "none"` emits `| r: <R>pt` without `| sliceLabels:`
    let none_pie = line_for("none-pie");
    assert_no_cartesian_cues(none_pie);
    assert!(
        none_pie.contains("| pie | plotBox: ")
            && none_pie.contains(") | legend: right (2r) | r: ")
            && none_pie.ends_with("pt")
            && !none_pie.contains("| sliceLabels:"),
        "unexpected none-pie: {none_pie}"
    );

    let none_donut = line_for("none-donut");
    assert_no_cartesian_cues(none_donut);
    assert!(
        none_donut.contains("| donut | plotBox: ")
            && none_donut.contains(") | r: ")
            && !none_donut.contains("| legend:")
            && none_donut.ends_with("pt | compact(narrow, short)")
            && !none_donut.contains("| sliceLabels:"),
        "unexpected none-donut: {none_donut}"
    );

    // (e) `labelPlacement: "inside"` overflow (`CHART_LABEL_COLLISION`) still emits `| r:` & `| sliceLabels:`
    let inside_col = line_for("inside-collision");
    assert_no_cartesian_cues(inside_col);
    assert!(
        inside_col.contains("| pie | plotBox: ")
            && inside_col.contains(") | r: ")
            && inside_col.contains("pt | sliceLabels: 2in/0out | !CHART_LABEL_COLLISION"),
        "unexpected inside-collision: {inside_col}"
    );

    // (f) CHART_TOO_SMALL (tiny viewport, diameter floor, tall right legend): omit `| r:` & `| sliceLabels:` & `| legend:`
    for label in ["small-vp-pie", "small-diam-donut", "small-legend-pie"] {
        let line = line_for(label);
        assert_no_cartesian_cues(line);
        assert!(
            line.contains("| !CHART_TOO_SMALL")
                && line.contains("pt (L")
                && !line.contains("| legend:")
                && !line.contains("| r:")
                && !line.contains("| sliceLabels:"),
            "CHART_TOO_SMALL `{label}` must omit polar cues: {line}"
        );
    }

    // (g) UNBOUNDED_SIZE: omits `| r:`, `| sliceLabels:`, `| legend:`, `| compact(`, `| clipped`
    let unbounded = line_for("unbounded-donut");
    assert_no_cartesian_cues(unbounded);
    assert!(
        unbounded.contains("| donut | plotBox: 0x0pt | !UNBOUNDED_SIZE")
            && !unbounded.contains("| legend:")
            && !unbounded.contains("| r:")
            && !unbounded.contains("| sliceLabels:")
            && !unbounded.contains("| compact(")
            && !unbounded.contains("| clipped"),
        "unexpected unbounded-donut: {unbounded}"
    );

    // Cartesian & XY controls remain completely unchanged and free of polar cues.
    let cart_ctrl = line_for("cartesian-ctrl");
    assert!(
        cart_ctrl.ends_with(") | x: [0, 100] | segLabels: 4/4")
            && !cart_ctrl.contains("| r:")
            && !cart_ctrl.contains("| sliceLabels:"),
        "unexpected cartesian-ctrl: {cart_ctrl}"
    );
    let xy_ctrl = line_for("xy-ctrl");
    assert!(
        xy_ctrl.ends_with(") | x: [0, 50] | y: [0, 80] | legend: top (1r)")
            && !xy_ctrl.contains("| r:")
            && !xy_ctrl.contains("| sliceLabels:"),
        "unexpected xy-ctrl: {xy_ctrl}"
    );
}

#[test]
fn c11_scenario_7_stacked_area_markdown_layout_domains_y2_and_clipped() {
    let fonts = default_latin_fonts();
    let images = ImageAssets::new();

    let mut themes = standard_themes();
    themes["light"]["chart"] = json!({
        "fontRole": "sans",
        "series": ["accent", "#10b981", "#f59e0b"],
        "actualColor": "accent",
        "forecastColor": "#93c5fd",
        "positiveColor": "#166534",
        "negativeColor": "#991b1b",
        "mutedBarColor": "#a1a1a1",
        "axisColor": "border",
        "gridColor": "#e2e8f0",
        "labelColor": "ink",
        "mutedLabelColor": "muted",
        "forecastZoneFill": "#f1f5f9b4",
        "legendCardFill": "#ffffffeb",
        "legendCardBorder": "border",
        "calloutFill": "bg",
        "referenceLineColor": "muted",
        "markerHaloColor": "bg",
        "compactThresholds": { "narrowWidth": 300.0, "shortHeight": 190.0 },
        "minPlotSize": { "width": 80.0, "height": 50.0 },
        "typography": {
            "regular": { "tickSize": 8.5, "axisLabelSize": 9.0, "valueSize": 8.5, "legendSize": 8.5 },
            "compact": { "tickSize": 7.0, "axisLabelSize": 7.5, "valueSize": 7.0, "legendSize": 7.0 }
        }
    });

    let chart_page = |id: &str, w: f32, h: f32, label: &str, chart_spec: Value| {
        json!({
            "type": "page",
            "id": id,
            "root": {
                "type": "box",
                "width": w,
                "height": h,
                "child": {
                    "type": "chart",
                    "label": label,
                    "spec": chart_spec
                }
            }
        })
    };

    let spec = json!({
        "metadata": { "title": "StackedArea Layout Audit" },
        "defaultPageSize": { "width": 520.0, "height": 300.0 },
        "themes": themes,
        "defaultTheme": "light",
        "pages": [
            chart_page("p-basic", 460.0, 250.0, "area-basic", json!({
                "type": "stackedArea",
                "categories": ["FY22", "FY23", "FY24", "FY25E"],
                "series": [
                    { "name": "Core", "values": [40.0, 45.0, 50.0, 55.0] },
                    { "name": "Cloud", "values": [15.0, 25.0, 35.0, 45.0] }
                ],
                "forecastStart": 3,
                "valueFmt": "${:.0f}M"
            })),
            chart_page("p-secondary", 480.0, 260.0, "area-secondary", json!({
                "type": "stackedArea",
                "categories": ["FY22", "FY23", "FY24", "FY25E"],
                "series": [
                    { "name": "Core", "values": [40.0, 45.0, 50.0, 55.0] },
                    { "name": "Cloud", "values": [15.0, 25.0, 35.0, 45.0] }
                ],
                "endLabels": "none",
                "marks": [{
                    "type": "lineOverlay",
                    "values": [0.20, 0.25, 0.30, 0.35],
                    "axis": {
                        "type": "secondary",
                        "axisLabel": "Margin",
                        "valueFmt": "{:.0%}",
                        "yLim": { "min": 0.0, "max": 0.5 }
                    },
                    "label": "GM%"
                }]
            })),
            chart_page("p-clipped", 460.0, 250.0, "area-clipped", json!({
                "type": "stackedArea",
                "categories": ["Q1", "Q2", "Q3"],
                "series": [
                    { "name": "Core", "values": [40.0, 60.0, 45.0] },
                    { "name": "Cloud", "values": [20.0, 40.0, 25.0] }
                ],
                "yLim": { "min": 0.0, "max": 50.0 }
            })),
            chart_page("p-share", 460.0, 250.0, "area-share", json!({
                "type": "stackedArea",
                "categories": ["FY23", "FY24", "FY25"],
                "series": [
                    { "name": "Cloud", "values": [0.45, 0.55, 0.65] },
                    { "name": "Legacy", "values": [0.55, 0.45, 0.35] }
                ],
                "valueFmt": "{:.0%}"
            }))
        ]
    });

    let compiled = compile_value(&spec, &fonts, &images);
    assert!(
        compiled.diagnostics().is_empty(),
        "expected 0 diagnostics, got {:?}",
        compiled.diagnostics()
    );
    let md = compiled
        .to_markdown(MarkdownView::Layout, &MarkdownOptions::default())
        .unwrap();
    let md_repeat = compiled
        .to_markdown(MarkdownView::Layout, &MarkdownOptions::default())
        .unwrap();
    assert_eq!(md, md_repeat);

    let line_for = |label: &str| -> &str {
        let needle = format!("`chart` (`{label}`)");
        md.lines()
            .find(|line| line.contains(&needle))
            .unwrap_or_else(|| panic!("missing line for `{label}` in:\n{md}"))
    };

    let basic = line_for("area-basic");
    assert!(
        basic.contains("| stackedArea | plotBox: ")
            && basic.contains("pt (L")
            && basic.contains(") | y: [0, 100] | endLabels: 2 | minBand: ")
            && basic.ends_with("pt")
            && !basic.contains("| x:")
            && !basic.contains("| y2:")
            && !basic.contains("| clipped"),
        "unexpected area-basic line: {basic}"
    );

    let secondary = line_for("area-secondary");
    assert!(
        secondary.contains("| stackedArea | plotBox: ")
            && secondary.contains("pt (L")
            && secondary.contains(") | y: [0, 100] | y2: [0, 0.5] | legend: top (1r) | minBand: ")
            && secondary.ends_with("pt")
            && !secondary.contains("| endLabels:")
            && !secondary.contains("| clipped"),
        "unexpected area-secondary line: {secondary}"
    );

    let clipped = line_for("area-clipped");
    assert!(
        clipped.contains("| stackedArea | plotBox: ")
            && clipped.contains("pt (L")
            && clipped.contains(") | y: [0, 50] | endLabels: 2")
            && clipped.contains("| minBand: ")
            && clipped.ends_with("pt | clipped"),
        "unexpected area-clipped line: {clipped}"
    );

    let share = line_for("area-share");
    assert!(
        share.contains("| stackedArea | plotBox: ")
            && share.contains("pt (L")
            && share.contains(") | y: [0, 1] | endLabels: 2 | minBand: ")
            && share.ends_with("pt")
            && !share.contains("| clipped"),
        "unexpected area-share line: {share}"
    );
}

#[test]
fn sankey_markdown_layout_reports_stage_node_link_telemetry_and_omits_on_too_small() {
    let fonts = default_latin_fonts();
    let images = crate::images::ImageAssets::new();
    let mut themes = standard_themes();
    themes["light"]["chart"] = json!({
        "fontRole": "sans",
        "series": ["#2563eb", "#10b981", "#f59e0b", "#6366f1"],
        "actualColor": "#1e3a8a",
        "forecastColor": "#93c5fd",
        "positiveColor": "#166534",
        "negativeColor": "#991b1b",
        "mutedBarColor": "#a1a1a1",
        "axisColor": "#64748b",
        "gridColor": "#e2e8f0",
        "labelColor": "#0f172a",
        "mutedLabelColor": "#475569",
        "forecastZoneFill": "#f1f5f9",
        "legendCardFill": "#ffffff",
        "legendCardBorder": "#cbd5e1",
        "calloutFill": "#f8fafc",
        "referenceLineColor": "#475569",
        "markerHaloColor": "#ffffff",
        "compactThresholds": { "narrowWidth": 300.0, "shortHeight": 190.0 },
        "minPlotSize": { "width": 80.0, "height": 50.0 },
        "typography": {
            "regular": { "tickSize": 8.5, "axisLabelSize": 9.0, "valueSize": 8.5, "legendSize": 8.5 },
            "compact": { "tickSize": 7.0, "axisLabelSize": 7.5, "valueSize": 7.0, "legendSize": 7.0 }
        }
    });

    let pnl_spec = json!({
        "type": "sankey",
        "stages": [
            {
                "label": "Segments",
                "nodes": [
                    { "id": "cloud", "label": "Cloud" },
                    { "id": "ent", "label": "Enterprise" },
                    { "id": "smb", "label": "SMB" },
                    { "id": "svcs", "label": "Services" }
                ]
            },
            { "label": "Revenue", "nodes": [{ "id": "rev", "label": "Total Rev" }] },
            {
                "label": "Gross",
                "nodes": [
                    { "id": "gp", "label": "Gross Profit" },
                    { "id": "cogs", "label": "COGS" }
                ]
            },
            {
                "label": "Operating",
                "nodes": [
                    { "id": "opinc", "label": "Operating Inc." },
                    { "id": "rd", "label": "R&D" },
                    { "id": "sga", "label": "SG&A" }
                ]
            },
            {
                "label": "Bottom Line",
                "nodes": [
                    { "id": "net", "label": "Net Income" },
                    { "id": "tax", "label": "Tax" }
                ]
            }
        ],
        "links": [
            { "source": "cloud", "target": "rev", "value": 420.0 },
            { "source": "ent", "target": "rev", "value": 310.0 },
            { "source": "smb", "target": "rev", "value": 170.0 },
            { "source": "svcs", "target": "rev", "value": 100.0 },
            { "source": "rev", "target": "gp", "value": 720.0 },
            { "source": "rev", "target": "cogs", "value": 280.0 },
            { "source": "gp", "target": "opinc", "value": 300.0 },
            { "source": "gp", "target": "rd", "value": 240.0 },
            { "source": "gp", "target": "sga", "value": 180.0 },
            { "source": "opinc", "target": "net", "value": 240.0 },
            { "source": "opinc", "target": "tax", "value": 60.0 }
        ],
        "valueFmt": "${:.0f}M",
        "nodeLabels": "nameValueAndPercent"
    });

    let doc = json!({
        "metadata": { "title": "Sankey Layout Audit" },
        "defaultPageSize": { "width": 560.0, "height": 260.0 },
        "themes": themes,
        "defaultTheme": "light",
        "pages": [
            {
                "type": "page",
                "id": "p-pnl",
                "root": {
                    "type": "box",
                    "width": 540.0,
                    "height": 240.0,
                    "child": {
                        "type": "chart",
                        "label": "pnl-sankey",
                        "spec": pnl_spec
                    }
                }
            },
            {
                "type": "page",
                "id": "p-tiny",
                "root": {
                    "type": "box",
                    "width": 70.0,
                    "height": 50.0,
                    "child": {
                        "type": "chart",
                        "label": "tiny-sankey",
                        "spec": {
                            "type": "sankey",
                            "stages": [
                                { "nodes": [{ "id": "a", "label": "Alpha" }] },
                                { "nodes": [{ "id": "b", "label": "Beta" }] }
                            ],
                            "links": [{ "source": "a", "target": "b", "value": 10.0 }]
                        }
                    }
                }
            }
        ]
    });

    let compiled = compile_value(&doc, &fonts, &images);
    assert_eq!(compiled.diagnostics().len(), 1);
    assert_eq!(
        compiled.diagnostics()[0].code,
        crate::diagnostic::DiagnosticCode::ChartTooSmall
    );

    let md_a = compiled
        .to_markdown(MarkdownView::Layout, &MarkdownOptions::default())
        .unwrap();
    let md_b = compiled
        .to_markdown(MarkdownView::Layout, &MarkdownOptions::default())
        .unwrap();
    assert_eq!(md_a, md_b);

    let pnl_line = md_a
        .lines()
        .find(|l| l.contains("`chart` (`pnl-sankey`)"))
        .expect("expected pnl-sankey line");
    assert!(
        pnl_line.contains("| sankey | plotBox: ")
            && pnl_line.contains("pt (L")
            && pnl_line.contains(") | stages: 5 | nodes: 12 | links: 11 | colGap: ")
            && pnl_line.contains("| minNode: ")
            && pnl_line.contains("| minLabelGap: ")
            && !pnl_line.contains("| displaced:")
            && !pnl_line.contains("| skipOcclusions:")
            && !pnl_line.contains("| x:")
            && !pnl_line.contains("| y:")
            && !pnl_line.contains("| clipped"),
        "unexpected pnl-sankey line: {pnl_line}"
    );

    let tiny_line = md_a
        .lines()
        .find(|l| l.contains("`chart` (`tiny-sankey`)"))
        .expect("expected tiny-sankey line");
    assert!(
        tiny_line.contains("| sankey | plotBox: ")
            && tiny_line.contains("pt (L")
            && !tiny_line.contains("| stages:"),
        "CHART_TOO_SMALL sankey must omit stage/node/link telemetry: {tiny_line}"
    );
}

#[test]
fn treemap_scenario_9_markdown_layout_telemetry_variants_and_too_small_omission() {
    let fonts = default_latin_fonts();
    let images = ImageAssets::new();
    let mut themes = standard_themes();
    themes["light"]["chart"] = json!({
        "fontRole": "sans",
        "series": ["accent", "#10b981", "#f59e0b", "#6366f1"],
        "actualColor": "accent",
        "forecastColor": "#93c5fd",
        "positiveColor": "#166534",
        "negativeColor": "#991b1b",
        "mutedBarColor": "#a1a1a1",
        "axisColor": "border",
        "gridColor": "#e2e8f0",
        "labelColor": "ink",
        "mutedLabelColor": "muted",
        "forecastZoneFill": "#f1f5f9b4",
        "legendCardFill": "#ffffffeb",
        "legendCardBorder": "border",
        "calloutFill": "bg",
        "referenceLineColor": "muted",
        "markerHaloColor": "bg",
        "compactThresholds": { "narrowWidth": 300.0, "shortHeight": 190.0 },
        "minPlotSize": { "width": 80.0, "height": 50.0 },
        "typography": {
            "regular": { "tickSize": 8.5, "axisLabelSize": 9.0, "valueSize": 8.5, "legendSize": 8.5 },
            "compact": { "tickSize": 7.0, "axisLabelSize": 7.5, "valueSize": 7.0, "legendSize": 7.0 }
        }
    });

    let chart_page = |id: &str, w: f64, h: f64, label: &str, spec: Value| -> Value {
        json!({
            "type": "page",
            "id": id,
            "size": { "width": w.max(480.0), "height": h.max(280.0) },
            "root": {
                "type": "box",
                "width": w,
                "height": h,
                "child": {
                    "type": "chart",
                    "label": label,
                    "spec": spec
                }
            }
        })
    };

    let sample_groups = json!([
        {
            "label": "Tech",
            "items": [
                { "label": "Cloud", "value": 300.0 },
                { "label": "AI", "value": 200.0 }
            ]
        },
        {
            "label": "Finance",
            "items": [
                { "label": "Payments", "value": 250.0 },
                { "label": "Risk", "value": 150.0 },
                { "label": "Treasury", "value": 100.0 }
            ]
        }
    ]);

    let doc = json!({
        "metadata": { "title": "Treemap Layout Audit" },
        "defaultPageSize": { "width": 480.0, "height": 280.0 },
        "themes": themes,
        "defaultTheme": "light",
        "pages": [
            chart_page("p-flat", 440.0, 240.0, "tm-flat", json!({
                "type": "treemap",
                "items": [
                    { "label": "Alpha", "value": 50.0 },
                    { "label": "Beta", "value": 30.0 },
                    { "label": "Gamma", "value": 20.0 }
                ]
            })),
            chart_page("p-flat-none", 440.0, 240.0, "tm-flat-none", json!({
                "type": "treemap",
                "items": [
                    { "label": "Alpha", "value": 50.0 },
                    { "label": "Beta", "value": 50.0 }
                ],
                "tileLabels": "none"
            })),
            chart_page("p-grouped-both", 440.0, 240.0, "gtm-both", json!({
                "type": "groupedTreemap",
                "groups": sample_groups
            })),
            chart_page("p-grouped-no-hdr", 440.0, 240.0, "gtm-no-hdr", json!({
                "type": "groupedTreemap",
                "groups": sample_groups,
                "groupLabels": "none"
            })),
            chart_page("p-grouped-no-tile", 440.0, 240.0, "gtm-no-tile", json!({
                "type": "groupedTreemap",
                "groups": sample_groups,
                "tileLabels": "none"
            })),
            chart_page("p-grouped-none-both", 260.0, 160.0, "gtm-none-both", json!({
                "type": "groupedTreemap",
                "groups": sample_groups,
                "groupLabels": "none",
                "tileLabels": "none"
            })),
            chart_page("p-too-small", 60.0, 40.0, "tm-too-small", json!({
                "type": "groupedTreemap",
                "groups": sample_groups
            }))
        ]
    });

    let compiled = compile_value(&doc, &fonts, &images);
    assert_eq!(compiled.diagnostics().len(), 1);
    assert_eq!(
        compiled.diagnostics()[0].code,
        crate::diagnostic::DiagnosticCode::ChartTooSmall
    );

    let md_a = compiled
        .to_markdown(MarkdownView::Layout, &MarkdownOptions::default())
        .unwrap();
    let md_b = compiled
        .to_markdown(MarkdownView::Layout, &MarkdownOptions::default())
        .unwrap();
    assert_eq!(md_a, md_b);

    let line_for = |label: &str| -> &str {
        let needle = format!("`chart` (`{label}`)");
        md_a.lines()
            .find(|line| line.contains(&needle))
            .unwrap_or_else(|| panic!("missing line for `{label}` in:\n{md_a}"))
    };

    let flat = line_for("tm-flat");
    assert!(
        flat.contains("| treemap | plotBox: ")
            && flat.contains("pt (L6 T6 R6 B6) | tiles: 3 | tileLabels: 3/3 | minTile: ")
            && flat.ends_with("pt")
            && !flat.contains("| groups:")
            && !flat.contains("| groupLabels:")
            && !flat.contains("| x:")
            && !flat.contains("| y:"),
        "unexpected tm-flat: {flat}"
    );

    let flat_none = line_for("tm-flat-none");
    assert!(
        flat_none.contains("| treemap | plotBox: ")
            && flat_none.contains("pt (L6 T6 R6 B6) | tiles: 2 | minTile: ")
            && flat_none.ends_with("pt")
            && !flat_none.contains("| tileLabels:"),
        "unexpected tm-flat-none: {flat_none}"
    );

    let gtm_both = line_for("gtm-both");
    assert!(
        gtm_both.contains("| groupedTreemap | plotBox: ")
            && gtm_both.contains(
                ") | groups: 2 | tiles: 5 | groupLabels: 2/2 | tileLabels: 5/5 | minTile: "
            )
            && gtm_both.ends_with("pt"),
        "unexpected gtm-both: {gtm_both}"
    );

    let gtm_no_hdr = line_for("gtm-no-hdr");
    assert!(
        gtm_no_hdr.contains("| groupedTreemap | plotBox: ")
            && gtm_no_hdr.contains(") | groups: 2 | tiles: 5 | tileLabels: 5/5 | minTile: ")
            && gtm_no_hdr.ends_with("pt")
            && !gtm_no_hdr.contains("| groupLabels:"),
        "unexpected gtm-no-hdr: {gtm_no_hdr}"
    );

    let gtm_no_tile = line_for("gtm-no-tile");
    assert!(
        gtm_no_tile.contains("| groupedTreemap | plotBox: ")
            && gtm_no_tile.contains(") | groups: 2 | tiles: 5 | groupLabels: 2/2 | minTile: ")
            && gtm_no_tile.ends_with("pt")
            && !gtm_no_tile.contains("| tileLabels:"),
        "unexpected gtm-no-tile: {gtm_no_tile}"
    );

    let gtm_none_both = line_for("gtm-none-both");
    assert!(
        gtm_none_both.contains("| groupedTreemap | plotBox: ")
            && gtm_none_both.contains(") | groups: 2 | tiles: 5 | minTile: ")
            && gtm_none_both.ends_with("pt | compact(narrow, short)")
            && !gtm_none_both.contains("| groupLabels:")
            && !gtm_none_both.contains("| tileLabels:"),
        "unexpected gtm-none-both: {gtm_none_both}"
    );

    let tiny = line_for("tm-too-small");
    assert!(
        tiny.contains("| groupedTreemap | plotBox: ")
            && tiny.contains("pt (L")
            && tiny.contains("| !CHART_TOO_SMALL")
            && !tiny.contains("| legend:")
            && !tiny.contains("| groups:")
            && !tiny.contains("| tiles:")
            && !tiny.contains("| groupLabels:")
            && !tiny.contains("| tileLabels:")
            && !tiny.contains("| minTile:"),
        "CHART_TOO_SMALL must omit all treemap telemetry: {tiny}"
    );
}

fn telemetry_test_themes() -> Value {
    let mut themes = standard_themes();
    themes["light"]["chart"] = json!({
        "fontRole": "sans",
        "series": ["#2563eb", "#10b981", "#f59e0b", "#6366f1", "#ec4899", "#14b8a6"],
        "actualColor": "#1e3a8a",
        "forecastColor": "#93c5fd",
        "positiveColor": "#166534",
        "negativeColor": "#991b1b",
        "mutedBarColor": "#a1a1a1",
        "axisColor": "#64748b",
        "gridColor": "#e2e8f0",
        "labelColor": "#0f172a",
        "mutedLabelColor": "#475569",
        "forecastZoneFill": "#f1f5f9",
        "legendCardFill": "#ffffff",
        "legendCardBorder": "#cbd5e1",
        "calloutFill": "#f8fafc",
        "referenceLineColor": "#475569",
        "markerHaloColor": "#ffffff",
        "compactThresholds": { "narrowWidth": 280.0, "shortHeight": 180.0 },
        "minPlotSize": { "width": 80.0, "height": 50.0 },
        "typography": {
            "regular": { "tickSize": 8.5, "axisLabelSize": 9.0, "valueSize": 8.5, "legendSize": 8.5 },
            "compact": { "tickSize": 7.0, "axisLabelSize": 7.5, "valueSize": 7.0, "legendSize": 7.0 }
        }
    });
    themes
}

fn telemetry_chart_page(id: &str, w: f64, h: f64, label: &str, spec: Value) -> Value {
    json!({
        "type": "page",
        "id": id,
        "size": { "width": w.max(480.0), "height": h.max(280.0) },
        "root": {
            "type": "box",
            "width": w,
            "height": h,
            "child": {
                "type": "chart",
                "label": label,
                "spec": spec
            }
        }
    })
}

#[test]
fn telemetry_scenario_1_plot_box_margins_and_legend_cues() {
    let fonts = default_latin_fonts();
    let images = ImageAssets::new();
    let doc = json!({
        "metadata": { "title": "Scenario 1 Margins and Legends" },
        "defaultPageSize": { "width": 480.0, "height": 280.0 },
        "themes": telemetry_test_themes(),
        "defaultTheme": "light",
        "pages": [
            // 1. Cartesian with 2-row top external legend
            telemetry_chart_page("p-top-2r", 420.0, 240.0, "cart-top-2r", json!({
                "type": "groupedBars",
                "categories": ["Q1", "Q2"],
                "series": [
                    { "name": "North America", "values": [40.0, 60.0] },
                    { "name": "Western Europe", "values": [30.0, 50.0] },
                    { "name": "Asia Pacific", "values": [20.0, 40.0] },
                    { "name": "Latin America", "values": [10.0, 25.0] }
                ],
                "legendLoc": "top",
                "legendNcol": 2
            })),
            // 2. Cartesian with upperLeft corner legend overlapping series
            telemetry_chart_page("p-corner-ov", 420.0, 240.0, "cart-corner-ov", json!({
                "type": "multiScenarioLines",
                "categories": ["Q1", "Q2", "Q3"],
                "series": [
                    { "name": "Revenue High", "values": [88.0, 90.0, 92.0] },
                    { "name": "Revenue Low", "values": [20.0, 25.0, 30.0] }
                ],
                "yLim": { "min": 0.0, "max": 100.0 },
                "endLabels": "none",
                "legendLoc": "upperLeft"
            })),
            // 3. Cartesian with clean lowerRight corner legend (no overlap)
            telemetry_chart_page("p-corner-clean", 420.0, 240.0, "cart-corner-clean", json!({
                "type": "multiScenarioLines",
                "categories": ["Q1", "Q2", "Q3"],
                "series": [
                    { "name": "Upper", "values": [80.0, 85.0, 90.0] },
                    { "name": "Mid", "values": [65.0, 70.0, 75.0] }
                ],
                "yLim": { "min": 0.0, "max": 100.0 },
                "endLabels": "none",
                "legendLoc": "lowerRight"
            })),
            // 4. Polar right legend
            telemetry_chart_page("p-polar", 420.0, 240.0, "polar-right", json!({
                "type": "pie",
                "slices": [
                    { "label": "Equities", "value": 55.0 },
                    { "label": "Bonds", "value": 30.0 },
                    { "label": "Cash", "value": 15.0 }
                ],
                "legendLoc": "right"
            })),
            // 5. Treemap bottom legend
            telemetry_chart_page("p-treemap", 420.0, 240.0, "tm-bottom", json!({
                "type": "treemap",
                "items": [
                    { "label": "Alpha", "value": 60.0 },
                    { "label": "Beta", "value": 40.0 }
                ],
                "legendLoc": "bottom"
            })),
            // 6. CHART_TOO_SMALL preserves (L T R B) margins and omits | legend:
            telemetry_chart_page("p-small", 70.0, 45.0, "cart-small", json!({
                "type": "groupedBars",
                "categories": ["Q1", "Q2"],
                "series": [
                    { "name": "A", "values": [10.0, 20.0] },
                    { "name": "B", "values": [15.0, 25.0] }
                ],
                "legendLoc": "top"
            })),
            // 7. 1-axis UNBOUNDED_SIZE (stack -> chart, viewport W x 0pt) omits margins & legend
            {
                "type": "page",
                "id": "p-unbounded-1axis",
                "root": {
                    "type": "stack",
                    "children": [{
                        "node": {
                            "type": "chart",
                            "label": "unbounded-1axis",
                            "spec": {
                                "type": "groupedBars",
                                "categories": ["Q1", "Q2"],
                                "series": [{ "name": "A", "values": [10.0, 20.0] }],
                                "legendLoc": "top"
                            }
                        }
                    }]
                }
            },
            // 8. 2-axis UNBOUNDED_SIZE (stack -> row -> chart, viewport 0x0pt) omits margins & legend
            {
                "type": "page",
                "id": "p-unbounded-2axis",
                "root": {
                    "type": "stack",
                    "children": [{
                        "node": {
                            "type": "row",
                            "children": [{
                                "node": {
                                    "type": "chart",
                                    "label": "unbounded-2axis",
                                    "spec": {
                                        "type": "groupedBars",
                                        "categories": ["Q1", "Q2"],
                                        "series": [{ "name": "A", "values": [10.0, 20.0] }],
                                        "legendLoc": "top"
                                    }
                                }
                            }]
                        }
                    }]
                }
            },
            // 9. Bounded 0x0 viewport emits CHART_TOO_SMALL (not UNBOUNDED_SIZE) and omits (L T R B) margins
            telemetry_chart_page("p-bounded-zero", 0.0, 0.0, "bounded-zero", json!({
                "type": "groupedBars",
                "categories": ["Q1", "Q2"],
                "series": [
                    { "name": "A", "values": [10.0, 20.0] },
                    { "name": "B", "values": [15.0, 25.0] }
                ],
                "legendLoc": "top"
            }))
        ]
    });

    let compiled = compile_value(&doc, &fonts, &images);
    let md = compiled
        .to_markdown(MarkdownView::Layout, &MarkdownOptions::default())
        .unwrap();
    let line_for = |label: &str| -> &str {
        let needle = format!("`chart` (`{label}`)");
        md.lines()
            .find(|l| l.contains(&needle))
            .unwrap_or_else(|| panic!("missing line for `{label}` in:\n{md}"))
    };

    // Verify exact derived (L T R B) arithmetic against the laid-out ChartScene for cart-top-2r.
    let top_2r_node = compiled
        .doc()
        .nodes()
        .iter()
        .find(|n| n.label.as_deref() == Some("cart-top-2r"))
        .expect("expected cart-top-2r node");
    let scene = match &compiled.layout().node(top_2r_node.id).unwrap().kind {
        crate::compiler::layout::LaidOutNodeKind::Chart(scene) => scene.as_ref(),
        other => panic!("expected Chart layout node, got {other:?}"),
    };
    let vw = f64::from(scene.viewport.width().get());
    let vh = f64::from(scene.viewport.height().get());
    let expected_margins = format!(
        "(L{} T{} R{} B{})",
        crate::geometry::format_pt_f64(f64::from(scene.plot_box.x().get())),
        crate::geometry::format_pt_f64(f64::from(scene.plot_box.y().get())),
        crate::geometry::format_pt_f64(
            (vw - f64::from(scene.plot_box.x().get()) - f64::from(scene.plot_box.width().get()))
                .max(0.0)
        ),
        crate::geometry::format_pt_f64(
            (vh - f64::from(scene.plot_box.y().get()) - f64::from(scene.plot_box.height().get()))
                .max(0.0)
        ),
    );
    let top_2r = line_for("cart-top-2r");
    assert!(
        top_2r.contains(&expected_margins) && top_2r.contains("| legend: top (2r)"),
        "expected exact margins `{expected_margins}` and 2-row top legend, got: {top_2r}"
    );

    let corner_ov = line_for("cart-corner-ov");
    assert!(
        corner_ov.contains("pt (L") && corner_ov.contains("| legend: upperLeft (overlaps series)"),
        "expected overlapping corner legend cue, got: {corner_ov}"
    );

    let corner_clean = line_for("cart-corner-clean");
    assert!(
        corner_clean.contains("pt (L")
            && corner_clean.contains("| legend: lowerRight")
            && !corner_clean.contains("(overlaps series)"),
        "expected clean corner legend without overlap warning, got: {corner_clean}"
    );

    let polar = line_for("polar-right");
    assert!(
        polar.contains("pt (L") && polar.contains("| legend: right (3r) | r: "),
        "expected polar margins + right legend cue, got: {polar}"
    );

    let tm = line_for("tm-bottom");
    assert!(
        tm.contains("pt (L") && tm.contains("| legend: bottom (1r) | tiles: 2"),
        "expected treemap margins + bottom legend cue, got: {tm}"
    );

    let small = line_for("cart-small");
    assert!(
        small.contains("pt (L")
            && small.contains("| !CHART_TOO_SMALL")
            && !small.contains("| legend:"),
        "CHART_TOO_SMALL must preserve (L T R B) margins and omit | legend:, got: {small}"
    );

    for label in ["unbounded-1axis", "unbounded-2axis"] {
        let line = line_for(label);
        assert!(
            line.contains("| plotBox: 0x0pt | !UNBOUNDED_SIZE")
                && !line.contains("(L")
                && !line.contains("| legend:"),
            "UNBOUNDED_SIZE `{label}` must omit margins and legend, got: {line}"
        );
    }

    let bounded_zero = line_for("bounded-zero");
    assert!(
        bounded_zero.contains("| plotBox: 0x0pt |")
            && bounded_zero.contains("| !CHART_TOO_SMALL")
            && !bounded_zero.contains("!UNBOUNDED_SIZE")
            && !bounded_zero.contains("(L")
            && !bounded_zero.contains("| legend:"),
        "bounded 0x0 viewport must emit CHART_TOO_SMALL without margins or legend, got: {bounded_zero}"
    );
}

#[test]
fn telemetry_scenario_2_stacked_area_and_multi_scenario_lines_end_labels_and_min_band() {
    let fonts = default_latin_fonts();
    let images = ImageAssets::new();
    let doc = json!({
        "metadata": { "title": "Scenario 2 EndLabels and MinBand" },
        "defaultPageSize": { "width": 480.0, "height": 280.0 },
        "themes": telemetry_test_themes(),
        "defaultTheme": "light",
        "pages": [
            telemetry_chart_page("p-area-thin", 440.0, 220.0, "area-thin", json!({
                "type": "stackedArea",
                "categories": ["FY22", "FY23", "FY24", "FY25"],
                "series": [
                    { "name": "Core", "values": [100.0, 120.0, 140.0, 160.0] },
                    { "name": "Cloud", "values": [0.0, 10.0, 20.0, 30.0] },
                    { "name": "Add-ons", "values": [0.0, 0.0, 1.5, 2.0] },
                    { "name": "Marketplace", "values": [0.0, 0.0, 0.5, 1.0] }
                ],
                "yLim": { "min": 0.0, "max": 200.0 },
                "valueFmt": "${:.0f}M"
            })),
            telemetry_chart_page("p-area-zero", 440.0, 220.0, "area-zero", json!({
                "type": "stackedArea",
                "categories": ["Q1", "Q2"],
                "series": [{ "name": "Zero", "values": [0.0, 0.0] }],
                "yLim": { "min": 0.0, "max": 100.0 },
                "endLabels": "none"
            })),
            telemetry_chart_page("p-msl-clean", 420.0, 220.0, "msl-clean", json!({
                "type": "multiScenarioLines",
                "categories": ["Q1", "Q2", "Q3"],
                "series": [
                    { "name": "High", "values": [80.0, 85.0, 90.0] },
                    { "name": "Low", "values": [20.0, 15.0, 10.0] }
                ],
                "yLim": { "min": 0.0, "max": 100.0 },
                "endLabels": "name"
            })),
            telemetry_chart_page("p-msl-disp", 420.0, 220.0, "msl-disp", json!({
                "type": "multiScenarioLines",
                "categories": ["Q1", "Q2", "Q3"],
                "series": [
                    { "name": "Alpha", "values": [40.0, 50.0, 50.0] },
                    { "name": "Beta", "values": [60.0, 50.0, 50.0] }
                ],
                "yLim": { "min": 0.0, "max": 100.0 },
                "endLabels": "name"
            })),
            telemetry_chart_page("p-msl-none", 420.0, 220.0, "msl-none", json!({
                "type": "multiScenarioLines",
                "categories": ["Q1", "Q2", "Q3"],
                "series": [{ "name": "Base", "values": [30.0, 40.0, 50.0] }],
                "yLim": { "min": 0.0, "max": 100.0 },
                "endLabels": "none"
            }))
        ]
    });

    let compiled = compile_value(&doc, &fonts, &images);
    assert!(
        compiled.diagnostics().is_empty(),
        "{:?}",
        compiled.diagnostics()
    );
    let md = compiled
        .to_markdown(MarkdownView::Layout, &MarkdownOptions::default())
        .unwrap();
    let line_for = |label: &str| -> &str {
        let needle = format!("`chart` (`{label}`)");
        md.lines()
            .find(|l| l.contains(&needle))
            .unwrap_or_else(|| panic!("missing line for `{label}` in:\n{md}"))
    };

    let area_thin = line_for("area-thin");
    assert!(
        area_thin.contains("| endLabels: 4 (")
            && area_thin.contains("displaced, max ")
            && area_thin.contains("pt) | minBand: "),
        "expected displaced endLabels + minBand on thin stackedArea, got: {area_thin}"
    );
    let min_band_str = area_thin
        .split("| minBand: ")
        .nth(1)
        .unwrap()
        .trim_end_matches("pt");
    let min_band_val: f64 = min_band_str.parse().expect("numeric minBand");
    assert!(
        min_band_val > 0.0 && min_band_val < 3.0,
        "expected Marketplace minBand < 3pt, got {min_band_val}"
    );

    let area_zero = line_for("area-zero");
    assert!(
        !area_zero.contains("| minBand:") && !area_zero.contains("| endLabels:"),
        "all-zero endLabels:none stackedArea must omit minBand and endLabels, got: {area_zero}"
    );

    let msl_clean = line_for("msl-clean");
    assert!(
        msl_clean.ends_with("| endLabels: 2") && !msl_clean.contains("displaced"),
        "clean multiScenarioLines must emit | endLabels: 2 without displaced suffix, got: {msl_clean}"
    );

    let msl_disp = line_for("msl-disp");
    assert!(
        msl_disp.contains("| endLabels: 2 (2 displaced, max ") && msl_disp.ends_with("pt)"),
        "displaced multiScenarioLines must emit displaced count and max shift, got: {msl_disp}"
    );

    let msl_none = line_for("msl-none");
    assert!(
        !msl_none.contains("| endLabels:"),
        "endLabels: none must omit | endLabels:, got: {msl_none}"
    );
}

#[test]
fn telemetry_scenario_3_sankey_solved_layout_telemetry() {
    let fonts = default_latin_fonts();
    let images = ImageAssets::new();
    let doc = json!({
        "metadata": { "title": "Scenario 3 Sankey Telemetry" },
        "defaultPageSize": { "width": 520.0, "height": 280.0 },
        "themes": telemetry_test_themes(),
        "defaultTheme": "light",
        "pages": [
            // 1. 3-stage Sankey with displaced labels + skip-stage occlusion + interior clearance
            telemetry_chart_page("p-sk-full", 440.0, 175.0, "sk-full", json!({
                "type": "sankey",
                "stages": [
                    { "label": "Sources", "nodes": [
                        { "id": "a", "label": "Source A" },
                        { "id": "b", "label": "Source B" },
                        { "id": "c", "label": "Source C" }
                    ]},
                    { "label": "Middle", "nodes": [
                        { "id": "m_top", "label": "Mid Top" },
                        { "id": "m_mid", "label": "Mid Blocker" },
                        { "id": "m_t1", "label": "Tiny 1" },
                        { "id": "m_t2", "label": "Tiny 2" },
                        { "id": "m_t3", "label": "Tiny 3" }
                    ]},
                    { "label": "End", "nodes": [
                        { "id": "d_top", "label": "Dest Top" },
                        { "id": "d_bot", "label": "Dest Bot" }
                    ]}
                ],
                "links": [
                    { "source": "a", "target": "d_bot", "value": 20.0 },
                    { "source": "a", "target": "m_top", "value": 25.0 },
                    { "source": "b", "target": "m_mid", "value": 40.0 },
                    { "source": "c", "target": "m_t1", "value": 1.0 },
                    { "source": "c", "target": "m_t2", "value": 1.0 },
                    { "source": "c", "target": "m_t3", "value": 1.0 },
                    { "source": "m_top", "target": "d_top", "value": 25.0 },
                    { "source": "m_mid", "target": "d_top", "value": 40.0 },
                    { "source": "m_t1", "target": "d_bot", "value": 1.0 },
                    { "source": "m_t2", "target": "d_bot", "value": 1.0 },
                    { "source": "m_t3", "target": "d_bot", "value": 1.0 }
                ],
                "nodeLabels": "nameAndValue"
            })),
            // 2. 2-stage Sankey -> omits minLabelGap, displaced, skipOcclusions
            telemetry_chart_page("p-sk-2st", 420.0, 200.0, "sk-2stage", json!({
                "type": "sankey",
                "stages": [
                    { "nodes": [{ "id": "s", "label": "Total" }] },
                    { "nodes": [{ "id": "x", "label": "East" }, { "id": "y", "label": "West" }] }
                ],
                "links": [
                    { "source": "s", "target": "x", "value": 60.0 },
                    { "source": "s", "target": "y", "value": 40.0 }
                ]
            })),
            // 3. 3-stage Sankey with nodeLabels: "none" -> omits minLabelGap & displaced
            telemetry_chart_page("p-sk-none", 440.0, 200.0, "sk-none", json!({
                "type": "sankey",
                "stages": [
                    { "nodes": [{ "id": "s", "label": "S" }] },
                    { "nodes": [{ "id": "m", "label": "M" }] },
                    { "nodes": [{ "id": "e", "label": "E" }] }
                ],
                "links": [
                    { "source": "s", "target": "m", "value": 50.0 },
                    { "source": "m", "target": "e", "value": 50.0 }
                ],
                "nodeLabels": "none"
            }))
        ]
    });

    let compiled = compile_value(&doc, &fonts, &images);
    let md = compiled
        .to_markdown(MarkdownView::Layout, &MarkdownOptions::default())
        .unwrap();
    let line_for = |label: &str| -> &str {
        let needle = format!("`chart` (`{label}`)");
        md.lines()
            .find(|l| l.contains(&needle))
            .unwrap_or_else(|| panic!("missing line for `{label}` in:\n{md}"))
    };

    let full = line_for("sk-full");
    assert!(
        full.contains("| stages: 3 | nodes: 10 | links: 11 | colGap: ")
            && full.contains("pt | minNode: ")
            && full.contains("pt | minLabelGap: ")
            && full.contains("pt | displaced: ")
            && full.contains("/10 (max ")
            && full.contains("pt) | skipOcclusions: "),
        "expected full sankey telemetry in fixed cue order, got: {full}"
    );
    // Verify strict cue order.
    let idx_col = full.find("| colGap:").unwrap();
    let idx_node = full.find("| minNode:").unwrap();
    let idx_gap = full.find("| minLabelGap:").unwrap();
    let idx_disp = full.find("| displaced:").unwrap();
    let idx_skip = full.find("| skipOcclusions:").unwrap();
    assert!(idx_col < idx_node && idx_node < idx_gap && idx_gap < idx_disp && idx_disp < idx_skip);

    let two_stage = line_for("sk-2stage");
    assert!(
        two_stage.contains("| stages: 2 | nodes: 3 | links: 2 | colGap: ")
            && two_stage.contains("| minNode: ")
            && !two_stage.contains("| minLabelGap:")
            && !two_stage.contains("| displaced:")
            && !two_stage.contains("| skipOcclusions:"),
        "2-stage clean sankey must omit minLabelGap, displaced, skipOcclusions, got: {two_stage}"
    );

    let none_labels = line_for("sk-none");
    assert!(
        none_labels.contains("| stages: 3 | nodes: 3 | links: 2 | colGap: ")
            && none_labels.contains("| minNode: ")
            && !none_labels.contains("| minLabelGap:")
            && !none_labels.contains("| displaced:"),
        "nodeLabels:none sankey must omit minLabelGap and displaced, got: {none_labels}"
    );
}

#[test]
fn telemetry_scenario_4_treemap_degradation_omitted_names_and_vanished_tiles() {
    let fonts = default_latin_fonts();
    let images = ImageAssets::new();
    let doc = json!({
        "metadata": { "title": "Scenario 4 Treemap Telemetry" },
        "defaultPageSize": { "width": 520.0, "height": 280.0 },
        "themes": telemetry_test_themes(),
        "defaultTheme": "light",
        "pages": [
            // (a) Flat treemap with nameValueAndPercent where smaller tiles degrade to name-only
            telemetry_chart_page("p-tm-degrade", 340.0, 200.0, "tm-degrade", json!({
                "type": "treemap",
                "items": [
                    { "label": "Cloud", "value": 300.0 },
                    { "label": "Payments", "value": 240.0 },
                    { "label": "Security", "value": 180.0 },
                    { "label": "Data", "value": 120.0 },
                    { "label": "Edge", "value": 70.0 },
                    { "label": "A", "value": 34.0 },
                    { "label": "B", "value": 30.0 },
                    { "label": "C", "value": 26.0 }
                ],
                "valueFmt": "${:,.0f}M",
                "tileLabels": "nameValueAndPercent"
            })),
            // (b) Grouped treemap with >3 omitted tiles verifying share sort + tie-break + cap + "+N more"
            telemetry_chart_page("p-gtm-omit", 340.0, 180.0, "gtm-omit", json!({
                "type": "groupedTreemap",
                "groups": [
                    {
                        "label": "Core",
                        "items": [
                            { "label": "Flagship", "value": 920.0 }
                        ]
                    },
                    {
                        "label": "Long Tail",
                        "items": [
                            { "label": "Tie Alpha Long Label", "value": 10.0 },
                            { "label": "Freight Rail", "value": 22.0 },
                            { "label": "Tie Beta Long Label", "value": 10.0 },
                            { "label": "Battery Metals", "value": 8.0 },
                            { "label": "Specialty Chem", "value": 15.0 }
                        ]
                    }
                ],
                "tileLabels": "nameAndPercent",
                "groupLabels": "nameAndPercent"
            })),
            // (c) Extreme-skew vanished tile -> `tiles: 1/2 drawn | tileLabels: 1/2 (omitted: "Tiny" <0.1%)`
            telemetry_chart_page("p-tm-vanish", 360.0, 220.0, "tm-vanish", json!({
                "type": "treemap",
                "items": [
                    { "label": "Giant", "value": 1e12 },
                    { "label": "Tiny", "value": 1.0 }
                ]
            })),
            // (d) Extreme-skew vanished group -> `groups: 1/2 drawn | tiles: 1/2 drawn`
            telemetry_chart_page("p-gtm-vanish", 360.0, 220.0, "gtm-vanish", json!({
                "type": "groupedTreemap",
                "groups": [
                    { "label": "Primary", "items": [{ "label": "Main", "value": 1e12 }] },
                    { "label": "Gone Group", "items": [{ "label": "Lost Tile", "value": 1.0 }] }
                ]
            }))
        ]
    });

    let compiled = compile_value(&doc, &fonts, &images);
    assert!(
        compiled.diagnostics().is_empty(),
        "{:?}",
        compiled.diagnostics()
    );
    let md = compiled
        .to_markdown(MarkdownView::Layout, &MarkdownOptions::default())
        .unwrap();
    let line_for = |label: &str| -> &str {
        let needle = format!("`chart` (`{label}`)");
        md.lines()
            .find(|l| l.contains(&needle))
            .unwrap_or_else(|| panic!("missing line for `{label}` in:\n{md}"))
    };

    let degrade = line_for("tm-degrade");
    assert!(
        degrade.contains("| tiles: 8 | tileLabels: 8/8 (")
            && degrade.contains("full, ")
            && degrade.contains("name-only) | minTile: "),
        "expected full + name-only tier breakdown + minTile, got: {degrade}"
    );

    let gtm_omit = line_for("gtm-omit");
    assert!(
        gtm_omit.contains("omitted: \"Freight Rail\" 2.2%, \"Specialty Chem\" 1.5%, \"Tie Alpha Long Label\" 1.0%, +2 more)")
            && gtm_omit.contains("| minTile: "),
        "expected descending share sort, ascending declaration tie-break, and +2 more cap, got: {gtm_omit}"
    );

    let vanish = line_for("tm-vanish");
    assert!(
        vanish
            .contains("| tiles: 1/2 drawn | tileLabels: 1/2 (omitted: \"Tiny\" <0.1%) | minTile: "),
        "expected vanished tile count and <0.1% share, got: {vanish}"
    );

    let g_vanish = line_for("gtm-vanish");
    assert!(
        g_vanish.contains("| groups: 1/2 drawn | tiles: 1/2 drawn | groupLabels: 1/2 (omitted: \"Gone Group\" <0.1%) | tileLabels: 1/2 (omitted: \"Lost Tile\" <0.1%) | minTile: "),
        "expected vanished group & tile telemetry, got: {g_vanish}"
    );
}

#[test]
fn telemetry_scenario_5_actionable_chart_label_collision_culprits_and_determinism() {
    let fonts = default_latin_fonts();
    let images = ImageAssets::new();
    let doc = json!({
        "metadata": { "title": "Scenario 5 Collision Culprits" },
        "defaultPageSize": { "width": 480.0, "height": 280.0 },
        "themes": telemetry_test_themes(),
        "defaultTheme": "light",
        "pages": [
            // 1. Colliding Sankey interior labels vs stage-2 bar (4 culprits -> capped at 3 + +1 more)
            telemetry_chart_page("p-sk-col", 240.0, 180.0, "sk-col", json!({
                "type": "sankey",
                "stages": [
                    { "label": "S0", "nodes": [{ "id": "s0", "label": "Start" }] },
                    { "label": "S1", "nodes": [
                        { "id": "m0", "label": "Wide Interior Node Alpha Label" },
                        { "id": "m1", "label": "Wide Interior Node Beta Label" },
                        { "id": "m2", "label": "Wide Interior Node Gamma Label" },
                        { "id": "m3", "label": "Wide Interior Node Delta Label" }
                    ]},
                    { "label": "S2", "nodes": [{ "id": "e0", "label": "End" }] }
                ],
                "links": [
                    { "source": "s0", "target": "m0", "value": 25.0 },
                    { "source": "s0", "target": "m1", "value": 25.0 },
                    { "source": "s0", "target": "m2", "value": 25.0 },
                    { "source": "s0", "target": "m3", "value": 25.0 },
                    { "source": "m0", "target": "e0", "value": 25.0 },
                    { "source": "m1", "target": "e0", "value": 25.0 },
                    { "source": "m2", "target": "e0", "value": 25.0 },
                    { "source": "m3", "target": "e0", "value": 25.0 }
                ],
                "nodeLabels": "name"
            })),
            // 2. Colliding Cartesian callout (forced residual overlap on tiny crowded chart)
            telemetry_chart_page("p-co-col", 190.0, 130.0, "co-col", json!({
                "type": "timelineBars",
                "categories": ["Q1", "Q2", "Q3"],
                "values": [80.0, 85.0, 80.0],
                "yLim": { "min": 0.0, "max": 100.0 },
                "marks": [
                    { "type": "callout", "categoryIndex": 1, "value": 50.0, "text": "Crowded Callout Banner Text" }
                ]
            })),
            // 3. Overflowing external legend on treemap
            telemetry_chart_page("p-tm-leg", 140.0, 160.0, "tm-leg", json!({
                "type": "treemap",
                "items": [
                    { "label": "Extremely Wide Overflowing Treemap Legend Entry", "value": 60.0 },
                    { "label": "Other", "value": 40.0 }
                ],
                "legendLoc": "bottom",
                "legendNcol": 1
            })),
            // 4. Colliding polar inside slice label
            telemetry_chart_page("p-polar-col", 320.0, 200.0, "polar-col", json!({
                "type": "pie",
                "slices": [
                    { "label": "Major", "value": 97.0 },
                    { "label": "Tiny", "value": 3.0 }
                ],
                "sliceLabels": "percent",
                "labelPlacement": "inside",
                "legendLoc": "none"
            })),
            // 5. Overlapping Cartesian endLabels (infeasible PAV height: 14 series in 105pt height)
            telemetry_chart_page("p-end-col", 260.0, 105.0, "end-col", json!({
                "type": "multiScenarioLines",
                "categories": ["Q1", "Q2"],
                "series": [
                    { "name": "S1", "values": [10.0, 50.0] },
                    { "name": "S2", "values": [15.0, 50.0] },
                    { "name": "S3", "values": [20.0, 50.0] },
                    { "name": "S4", "values": [25.0, 50.0] },
                    { "name": "S5", "values": [30.0, 50.0] },
                    { "name": "S6", "values": [35.0, 50.0] },
                    { "name": "S7", "values": [40.0, 50.0] },
                    { "name": "S8", "values": [45.0, 50.0] },
                    { "name": "S9", "values": [50.0, 50.0] },
                    { "name": "S10", "values": [55.0, 50.0] },
                    { "name": "S11", "values": [60.0, 50.0] },
                    { "name": "S12", "values": [65.0, 50.0] },
                    { "name": "S13", "values": [70.0, 50.0] },
                    { "name": "S14", "values": [75.0, 50.0] }
                ],
                "yLim": { "min": 0.0, "max": 100.0 },
                "endLabels": "name"
            }))
        ]
    });

    let compiled_a = compile_value(&doc, &fonts, &images);
    let compiled_b = compile_value(&doc, &fonts, &images);
    let md_a = compiled_a
        .to_markdown(MarkdownView::Layout, &MarkdownOptions::default())
        .unwrap();
    let md_b = compiled_b
        .to_markdown(MarkdownView::Layout, &MarkdownOptions::default())
        .unwrap();
    assert_eq!(
        md_a, md_b,
        "collision diagnostics & markdown must be deterministic"
    );

    let diag_for = |label: &str| -> &str {
        compiled_a
            .diagnostics()
            .iter()
            .find(|d| {
                d.code == crate::diagnostic::DiagnosticCode::ChartLabelCollision
                    && d.label.as_deref() == Some(label)
            })
            .unwrap_or_else(|| {
                panic!(
                    "expected CHART_LABEL_COLLISION for `{label}`, got: {:?}",
                    compiled_a.diagnostics()
                )
            })
            .message
            .as_str()
    };

    let sk_msg = diag_for("sk-col");
    assert!(
        sk_msg.starts_with("sankey chart labels collide (")
            && sk_msg.contains("4 node labels overlapping node bars [\"Wide Interior Node Alpha...\" (stage 1) -> stage 2")
            && sk_msg.contains(", +1 more]"),
        "unexpected sankey collision message: {sk_msg}"
    );

    let co_msg = diag_for("co-col");
    assert!(
        co_msg.contains("1 callout with residual overlap [\"Crowded Callout Banner T...\" -> "),
        "unexpected callout collision message: {co_msg}"
    );

    let tm_msg = diag_for("tm-leg");
    assert!(
        tm_msg.starts_with("treemap chart labels collide (")
            && tm_msg
                .contains("1 legend entry outside chart bounds [\"Extremely Wide Overflowi...\"]"),
        "unexpected treemap legend collision message: {tm_msg}"
    );

    let polar_msg = diag_for("polar-col");
    assert!(
        polar_msg.starts_with("polar chart labels collide (")
            && polar_msg.contains("1 inside slice label overflowing wedge [\"3%\"]"),
        "unexpected polar collision message: {polar_msg}"
    );

    let end_msg = diag_for("end-col");
    assert!(
        end_msg.starts_with("chart labels overlap (")
            && end_msg.contains("overlapping label pairs [")
            && end_msg.contains(" vs ")
            && end_msg.contains(", +")
            && end_msg.contains(" more]"),
        "unexpected endLabels collision message: {end_msg}"
    );
}

#[test]
fn scenarios_1_2_4_5_stacked_area_percent_float_roundtrip_tick_collision_and_xtick_cues() {
    use crate::compiler::compile;
    use crate::error::ErrorCode;

    let fonts = default_latin_fonts();
    let images = ImageAssets::new();
    let themes = telemetry_test_themes();

    let shares_101: Vec<f64> = [41.0, 23.0, 17.0, 13.0, 4.0, 3.0]
        .into_iter()
        .map(|v| v / 101.0)
        .collect();
    let shares_13: Vec<f64> = [5.0, 2.0, 2.0, 1.0, 0.0, 3.0]
        .into_iter()
        .map(|v| v / 13.0)
        .collect();
    let mk_series = |shares: &[f64]| -> Value {
        json!(
            shares
                .iter()
                .enumerate()
                .map(|(i, &s)| json!({ "name": format!("S{i}"), "values": [s, s] }))
                .collect::<Vec<_>>()
        )
    };

    // Scenario 1 + Scenario 2 end-to-end via real JSON string parse (`compile`, exercising serde_json/float_roundtrip).
    let s12_doc = json!({
        "metadata": { "title": "Scenario 1 & 2 E2E" },
        "defaultPageSize": { "width": 480.0, "height": 260.0 },
        "themes": themes.clone(),
        "defaultTheme": "light",
        "pages": [
            telemetry_chart_page("p-sa-101-auto", 480.0, 260.0, "sa-101-auto", json!({
                "type": "stackedArea",
                "categories": ["Q1", "Q2"],
                "series": mk_series(&shares_101),
                "valueFmt": "{:.0%}",
                "legendLoc": "none"
            })),
            telemetry_chart_page("p-sa-101-lim", 480.0, 260.0, "sa-101-lim", json!({
                "type": "stackedArea",
                "categories": ["Q1", "Q2"],
                "series": mk_series(&shares_101),
                "valueFmt": "{:.0%}",
                "yLim": { "min": 0.0, "max": 1.0 },
                "legendLoc": "none"
            })),
            telemetry_chart_page("p-sa-13-lim", 480.0, 260.0, "sa-13-lim", json!({
                "type": "stackedArea",
                "categories": ["Q1", "Q2"],
                "series": mk_series(&shares_13),
                "valueFmt": "{:.0%}",
                "yLim": { "min": 0.0, "max": 1.0 },
                "legendLoc": "none"
            })),
            telemetry_chart_page("p-sa-dec-lim", 480.0, 260.0, "sa-dec-lim", json!({
                "type": "stackedArea",
                "categories": ["Q1", "Q2"],
                "series": mk_series(&[0.33, 0.56, 0.11]),
                "valueFmt": "{:.0%}",
                "yLim": { "min": 0.0, "max": 1.0 },
                "legendLoc": "none"
            })),
            telemetry_chart_page("p-stb-dec-auto", 480.0, 260.0, "stb-dec-auto", json!({
                "type": "stackedTimelineBars",
                "categories": ["Q1", "Q2"],
                "series": mk_series(&[0.33, 0.56, 0.11]),
                "valueFmt": "{:.0%}",
                "showTotals": false,
                "legendLoc": "none"
            })),
            telemetry_chart_page("p-shb-dec-auto", 480.0, 260.0, "shb-dec-auto", json!({
                "type": "stackedHorizontalBars",
                "categories": ["Q1", "Q2"],
                "series": mk_series(&[0.33, 0.56, 0.11]),
                "valueFmt": "{:.0%}",
                "showTotals": false,
                "legendLoc": "none"
            })),
            telemetry_chart_page("p-sa-ov-clip", 480.0, 260.0, "sa-ov-clip", json!({
                "type": "stackedArea",
                "categories": ["Q1", "Q2"],
                "series": [
                    { "name": "A", "values": [0.50, 0.50] },
                    { "name": "B", "values": [0.501, 0.50] }
                ],
                "valueFmt": "{:.0%}",
                "yLim": { "min": 0.0, "max": 1.0 },
                "legendLoc": "none"
            })),
            telemetry_chart_page("p-sa-pct", 480.0, 260.0, "sa-pct", json!({
                "type": "stackedArea",
                "categories": ["FY24", "FY25"],
                "series": [
                    { "name": "S0", "values": [45.0, 33.0] },
                    { "name": "S1", "values": [25.0, 29.0] },
                    { "name": "S2", "values": [15.0, 17.0] },
                    { "name": "S3", "values": [8.0, 11.0] },
                    { "name": "S4", "values": [5.0, 7.0] },
                    { "name": "S5", "values": [2.0, 6.0] }
                ],
                "stackMode": "percent",
                "endLabels": "nameAndValue",
                "marks": [{ "type": "referenceLine", "value": 0.5, "label": "50%" }]
            })),
            telemetry_chart_page("p-sa-pct-clip", 480.0, 260.0, "sa-pct-clip", json!({
                "type": "stackedArea",
                "categories": ["FY24", "FY25"],
                "series": [
                    { "name": "S0", "values": [45.0, 33.0] },
                    { "name": "S1", "values": [55.0, 70.0] }
                ],
                "stackMode": "percent",
                "yLim": { "min": 0.0, "max": 0.5 },
                "legendLoc": "none"
            }))
        ]
    });
    let s12_json = serde_json::to_string(&s12_doc).unwrap();
    let s12_compiled = compile(&s12_json, &fonts, &images).unwrap();
    assert!(
        s12_compiled.diagnostics().is_empty(),
        "unexpected Scenario 1/2 diagnostics: {:?}",
        s12_compiled.diagnostics()
    );
    assert!(!s12_compiled.emit_pdf().unwrap().is_empty());
    #[cfg(feature = "pptx")]
    assert!(
        !s12_compiled
            .emit_pptx(&crate::PptxOptions::default())
            .unwrap()
            .is_empty()
    );

    let s12_md = s12_compiled
        .to_markdown(MarkdownView::Layout, &MarkdownOptions::default())
        .unwrap();
    let line_in = |md: &str, label: &str| -> String {
        let needle = format!("`chart` (`{label}`)");
        md.lines()
            .find(|l| l.contains(&needle))
            .unwrap_or_else(|| panic!("missing `{label}` in:\n{md}"))
            .to_owned()
    };

    for label in [
        "sa-101-auto",
        "sa-101-lim",
        "sa-13-lim",
        "sa-dec-lim",
        "stb-dec-auto",
    ] {
        let line = line_in(&s12_md, label);
        assert!(
            line.contains("| y: [0, 1]") && !line.contains("| clipped"),
            "{label} should snap to y: [0, 1] without clipping: {line}"
        );
    }
    let shb_line = line_in(&s12_md, "shb-dec-auto");
    assert!(
        shb_line.contains("| x: [0, 1]") && !shb_line.contains("| clipped"),
        "shb-dec-auto should snap to x: [0, 1] without clipping: {shb_line}"
    );
    let ov_line = line_in(&s12_md, "sa-ov-clip");
    assert!(
        ov_line.contains("| y: [0, 1]") && ov_line.contains("| clipped"),
        "sa-ov-clip (1.001) must emit | clipped: {ov_line}"
    );
    let pct_line = line_in(&s12_md, "sa-pct");
    assert!(
        pct_line.contains("| y: [0, 1]") && !pct_line.contains("| clipped"),
        "sa-pct must emit exact y: [0, 1]: {pct_line}"
    );
    let pct_clip_line = line_in(&s12_md, "sa-pct-clip");
    assert!(
        pct_clip_line.contains("| y: [0, 0.5]") && pct_clip_line.contains("| clipped"),
        "sa-pct-clip must emit y: [0, 0.5] | clipped: {pct_clip_line}"
    );

    // Scenario 4: 18-month `"Jan'25".."Jun'26"` in 410x218pt blocks BOTH emit_pdf and emit_pptx.
    let months_18 = [
        "Jan'25", "Feb'25", "Mar'25", "Apr'25", "May'25", "Jun'25", "Jul'25", "Aug'25", "Sep'25",
        "Oct'25", "Nov'25", "Dec'25", "Jan'26", "Feb'26", "Mar'26", "Apr'26", "May'26", "Jun'26",
    ];
    let s4_doc = json!({
        "metadata": { "title": "Scenario 4 Dense Tick Collision" },
        "defaultPageSize": { "width": 410.0, "height": 218.0 },
        "themes": themes.clone(),
        "defaultTheme": "light",
        "pages": [
            telemetry_chart_page("p-dense", 410.0, 218.0, "dense-18m", json!({
                "type": "stackedArea",
                "categories": months_18,
                "series": [
                    { "name": "Core", "values": vec![50.0; 18] },
                    { "name": "Cloud", "values": vec![50.0; 18] }
                ],
                "stackMode": "percent"
            }))
        ]
    });
    let s4_compiled = compile_value(&s4_doc, &fonts, &images);
    let s4_diag = s4_compiled
        .diagnostics()
        .iter()
        .find(|d| d.code == crate::diagnostic::DiagnosticCode::ChartLabelCollision)
        .expect("expected CHART_LABEL_COLLISION on 18-month dense stackedArea");
    assert!(
        s4_diag
            .message
            .contains("overlapping category tick pairs [")
            && s4_diag.message.contains("\"Jan'25\" vs \"Feb'25\""),
        "unexpected Scenario 4 diagnostic: {}",
        s4_diag.message
    );
    assert_eq!(
        s4_compiled.emit_pdf().unwrap_err().code(),
        ErrorCode::EmitBlocked
    );
    #[cfg(feature = "pptx")]
    assert_eq!(
        s4_compiled
            .emit_pptx(&crate::PptxOptions::default())
            .unwrap_err()
            .code(),
        ErrorCode::EmitBlocked
    );

    // Scenario 5: `categoryTickStep: 3` across ALL 6 vertical presets, exact cue position
    // (`| y: ... | y2: ... | xTicks: 6/18 | legend: ...`), step > len, omission cases, and
    // skipped-tick MISSING_GLYPH suppression.
    let bridge_steps: Vec<Value> = months_18
        .iter()
        .enumerate()
        .map(|(idx, &label)| {
            if idx == 0 {
                json!({ "label": label, "kind": "total", "value": 100.0 })
            } else if idx == 17 {
                json!({ "label": label, "kind": "total", "value": 116.0 })
            } else {
                json!({ "label": label, "kind": "delta", "value": 1.0 })
            }
        })
        .collect();
    let s5_doc = json!({
        "metadata": { "title": "Scenario 5 Category Tick Step" },
        "defaultPageSize": { "width": 440.0, "height": 240.0 },
        "themes": themes.clone(),
        "defaultTheme": "light",
        "pages": [
            telemetry_chart_page("p-tb", 440.0, 240.0, "v-tb", json!({
                "type": "timelineBars",
                "categories": months_18,
                "values": vec![50.0; 18],
                "showValues": false,
                "categoryTickStep": 3,
                "legendLoc": "top",
                "marks": [{
                    "type": "lineOverlay",
                    "values": vec![0.2; 18],
                    "axis": { "type": "secondary", "valueFmt": "{:.0%}", "yLim": { "min": 0.0, "max": 0.5 } },
                    "label": "Margin",
                    "showValues": false
                }]
            })),
            telemetry_chart_page("p-stb", 440.0, 240.0, "v-stb", json!({
                "type": "stackedTimelineBars",
                "categories": months_18,
                "series": [
                    { "name": "A", "values": vec![30.0; 18] },
                    { "name": "B", "values": vec![20.0; 18] }
                ],
                "showTotals": false,
                "categoryTickStep": 3
            })),
            telemetry_chart_page("p-gb", 440.0, 240.0, "v-gb", json!({
                "type": "groupedBars",
                "categories": months_18,
                "series": [
                    { "name": "A", "values": vec![30.0; 18] },
                    { "name": "B", "values": vec![20.0; 18] }
                ],
                "showValues": false,
                "categoryTickStep": 3
            })),
            telemetry_chart_page("p-vb", 440.0, 240.0, "v-vb", json!({
                "type": "varianceBridge",
                "steps": bridge_steps,
                "showValues": false,
                "categoryTickStep": 3
            })),
            telemetry_chart_page("p-msl", 440.0, 240.0, "v-msl", json!({
                "type": "multiScenarioLines",
                "categories": months_18,
                "series": [
                    { "name": "Base", "values": vec![40.0; 18] },
                    { "name": "Upside", "values": vec![60.0; 18] }
                ],
                "endLabels": "none",
                "categoryTickStep": 3
            })),
            telemetry_chart_page("p-sa", 410.0, 218.0, "v-sa", json!({
                "type": "stackedArea",
                "categories": months_18,
                "series": [
                    { "name": "Core", "values": vec![50.0; 18] },
                    { "name": "Cloud", "values": vec![50.0; 18] }
                ],
                "stackMode": "percent",
                "categoryTickStep": 3
            })),
            // step > categories.len() -> xTicks: 1/4
            telemetry_chart_page("p-huge-step", 440.0, 240.0, "v-huge-step", json!({
                "type": "timelineBars",
                "categories": ["Q1", "Q2", "Q3", "Q4"],
                "values": [10.0, 20.0, 30.0, 40.0],
                "categoryTickStep": 99
            })),
            // step == 1 -> omits | xTicks:
            telemetry_chart_page("p-step-one", 440.0, 240.0, "v-step-one", json!({
                "type": "timelineBars",
                "categories": ["Q1", "Q2", "Q3", "Q4"],
                "values": [10.0, 20.0, 30.0, 40.0],
                "categoryTickStep": 1
            })),
            // 1-category chart with step > 1 -> rendered == total == 1 -> omits | xTicks:
            telemetry_chart_page("p-single-cat", 440.0, 240.0, "v-single-cat", json!({
                "type": "timelineBars",
                "categories": ["Only"],
                "values": [40.0],
                "categoryTickStep": 3
            })),
            // Skipped tick containing missing CJK glyph does NOT emit MISSING_GLYPH
            telemetry_chart_page("p-skip-glyph", 440.0, 240.0, "v-skip-glyph", json!({
                "type": "timelineBars",
                "categories": ["Q1", "Q2\u{4E2D}", "Q3\u{4E2D}", "Q4"],
                "values": [10.0, 20.0, 30.0, 40.0],
                "categoryTickStep": 3
            }))
        ]
    });
    let s5_compiled = compile_value(&s5_doc, &fonts, &images);
    assert!(
        s5_compiled.diagnostics().is_empty(),
        "expected 0 diagnostics across all 6 vertical presets with categoryTickStep, got {:?}",
        s5_compiled.diagnostics()
    );
    assert!(!s5_compiled.emit_pdf().unwrap().is_empty());
    #[cfg(feature = "pptx")]
    assert!(
        !s5_compiled
            .emit_pptx(&crate::PptxOptions::default())
            .unwrap()
            .is_empty()
    );
    let s5_md = s5_compiled
        .to_markdown(MarkdownView::Layout, &MarkdownOptions::default())
        .unwrap();

    // Verify exact cue order: `| y: ... | y2: ... | xTicks: 6/18 | legend: ...`.
    let tb_line = line_in(&s5_md, "v-tb");
    assert!(
        tb_line.contains("| y: [0, 50] | y2: [0, 0.5] | xTicks: 6/18 | legend: top (1r)"),
        "unexpected v-tb cue order: {tb_line}"
    );
    for label in ["v-stb", "v-gb", "v-msl"] {
        let line = line_in(&s5_md, label);
        assert!(
            line.contains("| xTicks: 6/18 | legend:"),
            "{label} must place | xTicks: 6/18 immediately before | legend:: {line}"
        );
    }
    let sa_line = line_in(&s5_md, "v-sa");
    assert!(
        sa_line.contains("| y: [0, 1] | xTicks: 6/18 | endLabels: 2"),
        "v-sa (default endLabels suppresses legend) must place | xTicks: 6/18 immediately after | y: [0, 1]: {sa_line}"
    );
    let vb_line = line_in(&s5_md, "v-vb");
    assert!(
        vb_line.ends_with("| xTicks: 6/18"),
        "v-vb (no legend) must end with | xTicks: 6/18: {vb_line}"
    );
    assert!(line_in(&s5_md, "v-huge-step").contains("| xTicks: 1/4"));
    assert!(!line_in(&s5_md, "v-step-one").contains("| xTicks:"));
    assert!(!line_in(&s5_md, "v-single-cat").contains("| xTicks:"));
    assert!(line_in(&s5_md, "v-skip-glyph").contains("| xTicks: 2/4"));

    // Omission on CHART_TOO_SMALL and UNBOUNDED_SIZE.
    let omit_fail_doc = json!({
        "metadata": { "title": "xTicks Omission on Failure States" },
        "defaultPageSize": { "width": 440.0, "height": 240.0 },
        "themes": themes,
        "defaultTheme": "light",
        "pages": [
            telemetry_chart_page("p-small", 70.0, 45.0, "v-small", json!({
                "type": "stackedArea",
                "categories": months_18,
                "series": [{ "name": "Core", "values": vec![50.0; 18] }],
                "categoryTickStep": 3
            })),
            {
                "type": "page",
                "id": "p-unbounded",
                "root": {
                    "type": "stack",
                    "children": [{
                        "size": { "type": "auto" },
                        "node": {
                            "type": "chart",
                            "label": "v-unbounded",
                            "spec": {
                                "type": "stackedArea",
                                "categories": months_18,
                                "series": [{ "name": "Core", "values": vec![50.0; 18] }],
                                "categoryTickStep": 3
                            }
                        }
                    }]
                }
            }
        ]
    });
    let omit_compiled = compile_value(&omit_fail_doc, &fonts, &images);
    let omit_md = omit_compiled
        .to_markdown(MarkdownView::Layout, &MarkdownOptions::default())
        .unwrap();
    let small_line = line_in(&omit_md, "v-small");
    assert!(
        small_line.contains("CHART_TOO_SMALL") && !small_line.contains("| xTicks:"),
        "CHART_TOO_SMALL must omit | xTicks:: {small_line}"
    );
    let unbounded_line = line_in(&omit_md, "v-unbounded");
    assert!(
        unbounded_line.contains("UNBOUNDED_SIZE") && !unbounded_line.contains("| xTicks:"),
        "UNBOUNDED_SIZE must omit | xTicks:: {unbounded_line}"
    );
}

#[test]
fn editorial_2b_scenario_5_log10_xy_markdown_telemetry_and_linear_compat() {
    let fonts = default_latin_fonts();
    let images = ImageAssets::new();
    let mut themes = standard_themes();
    themes["light"]["chart"] = json!({
        "fontRole": "sans",
        "series": ["#2563eb", "#10b981", "#f59e0b"],
        "actualColor": "#1e3a8a",
        "forecastColor": "#93c5fd",
        "positiveColor": "#166534",
        "negativeColor": "#991b1b",
        "mutedBarColor": "#a1a1a1",
        "axisColor": "#64748b",
        "gridColor": "#e2e8f0",
        "labelColor": "#0f172a",
        "mutedLabelColor": "#475569",
        "forecastZoneFill": "#f1f5f9",
        "legendCardFill": "#ffffff",
        "legendCardBorder": "#cbd5e1",
        "calloutFill": "#f8fafc",
        "referenceLineColor": "#475569",
        "markerHaloColor": "#ffffff",
        "compactThresholds": { "narrowWidth": 280.0, "shortHeight": 180.0 },
        "minPlotSize": { "width": 80.0, "height": 50.0 },
        "typography": {
            "regular": { "tickSize": 8.5, "axisLabelSize": 9.0, "valueSize": 8.5, "legendSize": 8.5 },
            "compact": { "tickSize": 7.0, "axisLabelSize": 7.5, "valueSize": 7.0, "legendSize": 7.0 }
        }
    });

    let page_for = |id: &str, label: &str, spec: Value| -> Value {
        json!({
            "type": "page",
            "id": id,
            "root": {
                "type": "chart",
                "label": label,
                "spec": spec
            }
        })
    };

    let doc = json!({
        "metadata": { "title": "Log10 XY Telemetry" },
        "defaultPageSize": { "width": 440.0, "height": 260.0 },
        "themes": themes,
        "defaultTheme": "light",
        "pages": [
            page_for("p-lin-omit", "xy-lin-omit", json!({
                "type": "scatter",
                "xLim": { "min": 1.0, "max": 100.0 },
                "yLim": { "min": 1.0, "max": 100.0 },
                "series": [{ "name": "S", "points": [{ "x": 10.0, "y": 20.0 }] }]
            })),
            page_for("p-lin-exp", "xy-lin-exp", json!({
                "type": "scatter",
                "xScale": "linear",
                "yScale": "linear",
                "xLim": { "min": 1.0, "max": 100.0 },
                "yLim": { "min": 1.0, "max": 100.0 },
                "series": [{ "name": "S", "points": [{ "x": 10.0, "y": 20.0 }] }]
            })),
            page_for("p-semi-x", "xy-semi-x", json!({
                "type": "scatter",
                "xScale": "log10",
                "xLim": { "min": 1.0, "max": 1000.0 },
                "yLim": { "min": -20.0, "max": 80.0 },
                "series": [{ "name": "S", "points": [{ "x": 10.0, "y": 20.0 }] }]
            })),
            page_for("p-semi-y", "xy-semi-y", json!({
                "type": "bubble",
                "yScale": "log10",
                "xLim": { "min": -10.0, "max": 50.0 },
                "yLim": { "min": 1.0, "max": 1000.0 },
                "series": [{ "name": "B", "points": [{ "x": 10.0, "y": 20.0, "size": 25.0 }] }]
            })),
            page_for("p-log-log", "xy-log-log", json!({
                "type": "xyLines",
                "xScale": "log10",
                "yScale": "log10",
                "xLim": { "min": 1.0, "max": 1000.0 },
                "yLim": { "min": 10.0, "max": 10000.0 },
                "series": [{ "name": "L", "points": [{ "x": 1.0, "y": 10.0 }, { "x": 100.0, "y": 1000.0 }] }]
            }))
        ]
    });

    let compiled = compile_value(&doc, &fonts, &images);
    assert!(
        compiled.diagnostics().is_empty(),
        "{:?}",
        compiled.diagnostics()
    );
    let md = compiled
        .to_markdown(MarkdownView::Layout, &MarkdownOptions::default())
        .unwrap();

    let line_for = |label: &str| -> &str {
        let needle = format!("(`{label}`)");
        md.lines()
            .find(|l| l.contains(&needle))
            .unwrap_or_else(|| panic!("missing line for {label} in:\n{md}"))
    };

    let lin_omit = line_for("xy-lin-omit");
    let lin_exp = line_for("xy-lin-exp");
    assert!(
        lin_omit.contains("| x: [1, 100] | y: [1, 100]") && !lin_omit.contains("log10"),
        "default linear chart must emit plain `| x: [...] | y: [...]`, got: {lin_omit}"
    );
    assert_eq!(
        lin_omit.replace("xy-lin-omit", "LABEL"),
        lin_exp.replace("xy-lin-exp", "LABEL"),
        "explicit linear must produce byte-identical layout markdown to omitted scale"
    );

    let semi_x = line_for("xy-semi-x");
    assert!(
        semi_x.contains("| x(log10): [1, 1000] | y: [-20, 80]"),
        "semi-log X mismatch: {semi_x}"
    );

    let semi_y = line_for("xy-semi-y");
    assert!(
        semi_y.contains("| x: [-10, 50] | y(log10): [1, 1000]"),
        "semi-log Y mismatch: {semi_y}"
    );

    let log_log = line_for("xy-log-log");
    assert!(
        log_log.contains("| x(log10): [1, 1000] | y(log10): [10, 10000]"),
        "log-log mismatch: {log_log}"
    );
}
