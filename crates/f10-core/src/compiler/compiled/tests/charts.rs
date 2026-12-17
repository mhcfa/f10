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
            && chart_line.ends_with("pt | y: [0, 250]")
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
            && bb_line.contains("pt | x: [0, 100] | y: [")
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
        v_tb.ends_with("pt | y: [0, 100]")
            && !v_tb.contains("| x:")
            && !v_tb.contains("| y2:")
            && !v_tb.contains("| segLabels:"),
        "unexpected v-tb: {v_tb}"
    );
    for (label, expected_y) in [
        ("v-stb", "[0, 100]"),
        ("v-gb", "[0, 80]"),
        ("v-vb", "[0, 150]"),
        ("v-msl", "[10, 30]"),
    ] {
        let line = line_in(&presets_md, label);
        assert!(
            line.ends_with(&format!("pt | y: {expected_y}"))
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
            line.ends_with(&format!("pt | y: {expected_y} | y2: {expected_y2}"))
                && !line.contains("| x:")
                && !line.contains("| segLabels:"),
            "unexpected {label}: {line}"
        );
    }

    // Scenario 2 checks (horizontal presets)
    for (label, expected_tail) in [
        ("h-hb-auto", "pt | x: [0, 100]"),
        ("h-hb-clip", "pt | x: [0, 100] | clipped"),
        ("h-ghb-auto", "pt | x: [0, 80]"),
        ("h-shb-auto", "pt | x: [0, 1]"),
        ("h-ff-auto", "pt | x: [100, 150]"),
        ("h-ff-clip", "pt | x: [100, 160] | clipped"),
    ] {
        let line = line_in(&presets_md, label);
        assert!(
            line.ends_with(expected_tail)
                && !line.contains("| y:")
                && !line.contains("| y2:")
                && !line.contains("| segLabels:"),
            "unexpected {label}: {line}"
        );
    }

    // Scenario 3 checks (XY presets)
    let xy_sc = line_in(&presets_md, "xy-sc");
    assert!(
        xy_sc.ends_with("pt | x: [0, 50] | y: [10, 60]")
            && !xy_sc.contains("| y2:")
            && !xy_sc.contains("| segLabels:"),
        "unexpected xy-sc: {xy_sc}"
    );
    let xy_bb = line_in(&presets_md, "xy-bb-cc");
    assert!(
        xy_bb.ends_with("pt | x: [0, 100] | y: [0, 80] | compact(narrow, short) | clipped")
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
        line_in(&seg_md, "stb-full").ends_with("pt | y: [0, 100] | segLabels: 4/4"),
        "unexpected stb-full: {}",
        line_in(&seg_md, "stb-full")
    );
    assert!(
        line_in(&seg_md, "shb-full").ends_with("pt | x: [0, 1] | segLabels: 4/4"),
        "unexpected shb-full: {}",
        line_in(&seg_md, "shb-full")
    );
    assert!(
        line_in(&seg_md, "stb-partial").ends_with("pt | y: [0, 100] | segLabels: 2/4"),
        "unexpected stb-partial: {}",
        line_in(&seg_md, "stb-partial")
    );
    assert!(
        line_in(&seg_md, "shb-legend-occ").ends_with("pt | x: [0, 100] | segLabels: 5/6"),
        "unexpected shb-legend-occ: {}",
        line_in(&seg_md, "shb-legend-occ")
    );
    assert!(
        line_in(&seg_md, "shb-legend-control").ends_with("pt | x: [0, 100] | segLabels: 6/6"),
        "unexpected shb-legend-control: {}",
        line_in(&seg_md, "shb-legend-control")
    );
    assert!(
        line_in(&seg_md, "stb-zeros").ends_with("pt | y: [0, 100] | segLabels: 2/2"),
        "unexpected stb-zeros: {}",
        line_in(&seg_md, "stb-zeros")
    );
    assert!(
        line_in(&seg_md, "shb-all-zero").ends_with("pt | x: [0, 100] | segLabels: 0/0"),
        "unexpected shb-all-zero: {}",
        line_in(&seg_md, "shb-all-zero")
    );
    assert!(
        line_in(&seg_md, "stb-clip-order").ends_with(
            "pt | y: [0, 50] | y2: [0, 0.5] | segLabels: 2/2 | compact(narrow, short) | clipped"
        ),
        "unexpected stb-clip-order: {}",
        line_in(&seg_md, "stb-clip-order")
    );
    assert!(
        line_in(&seg_md, "shb-wholly-clipped")
            .ends_with("pt | x: [50, 100] | segLabels: 0/0 | clipped"),
        "unexpected shb-wholly-clipped: {}",
        line_in(&seg_md, "shb-wholly-clipped")
    );
    let shb_none = line_in(&seg_md, "shb-none");
    assert!(
        shb_none.ends_with("pt | x: [0, 100]") && !shb_none.contains("| segLabels:"),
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
        s5_small.contains(
            "pt | y: [20, 100] | y2: [0, 0.4] | compact(narrow, short) | !CHART_TOO_SMALL"
        ) && !s5_small.contains("| segLabels:")
            && !s5_small.contains("| clipped"),
        "unexpected s5-too-small: {s5_small}"
    );

    let s5_unbounded = line_in(&extreme_md, "s5-unbounded");
    assert!(
        s5_unbounded.contains("| stackedTimelineBars | plotBox: 0x0pt | !UNBOUNDED_SIZE")
            && !s5_unbounded.contains("| x:")
            && !s5_unbounded.contains("| y:")
            && !s5_unbounded.contains("| y2:")
            && !s5_unbounded.contains("| segLabels:")
            && !s5_unbounded.contains("| compact(")
            && !s5_unbounded.contains("| clipped"),
        "unexpected s5-unbounded: {s5_unbounded}"
    );

    let s5_1e16 = line_in(&extreme_md, "s5-1e16");
    assert!(
        s5_1e16.ends_with("pt | y: [0, 1e16]") && !s5_1e16.contains("!CHART_TOO_SMALL"),
        "unexpected s5-1e16: {s5_1e16}"
    );

    let s5_5e307 = line_in(&extreme_md, "s5-5e307");
    assert!(
        s5_5e307.contains("pt | y: [-5e307, 5e307] | !CHART_TOO_SMALL")
            && !s5_5e307.contains("| clipped")
            && !s5_5e307.contains("| segLabels:"),
        "unexpected s5-5e307: {s5_5e307}"
    );

    let s5_1e_9 = line_in(&extreme_md, "s5-1e-9");
    assert!(
        s5_1e_9.ends_with("pt | y: [0, 1e-9]") && !s5_1e_9.contains("-0"),
        "unexpected s5-1e-9: {s5_1e_9}"
    );

    let s5_threshold = line_in(&extreme_md, "s5-threshold");
    assert!(
        s5_threshold.ends_with("pt | x: [0, 0.000001] | y: [0, 1e15]"),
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
            && all_in_pie.contains("pt | r: ")
            && all_in_pie.ends_with("pt | sliceLabels: 3in/0out"),
        "unexpected all-in-pie: {all_in_pie}"
    );

    let all_in_donut = line_for("all-in-donut");
    assert_no_cartesian_cues(all_in_donut);
    assert!(
        all_in_donut.contains("| donut | plotBox: ")
            && all_in_donut.contains("pt | r: ")
            && all_in_donut.ends_with("pt | sliceLabels: 2in/0out"),
        "unexpected all-in-donut: {all_in_donut}"
    );

    // (b) Mixed inside/outside `auto`
    let mixed_pie = line_for("mixed-pie");
    assert_no_cartesian_cues(mixed_pie);
    assert!(
        mixed_pie.contains("| pie | plotBox: ") && mixed_pie.contains("pt | r: "),
        "unexpected mixed-pie: {mixed_pie}"
    );
    let (mixed_in, mixed_out) = parse_polar_counts(mixed_pie);
    assert!(mixed_in >= 2 && mixed_out >= 2 && mixed_in + mixed_out == 6);

    // (c) All-outside compact donut: `| r: <R>pt | sliceLabels: 0in/3out | compact(narrow, short)`
    let all_out_donut = line_for("all-out-donut");
    assert_no_cartesian_cues(all_out_donut);
    assert!(
        all_out_donut.contains("| donut | plotBox: ")
            && all_out_donut.contains("pt | r: ")
            && all_out_donut.ends_with("pt | sliceLabels: 0in/3out | compact(narrow, short)"),
        "unexpected all-out-donut: {all_out_donut}"
    );

    // (d) `sliceLabels: "none"` emits `| r: <R>pt` without `| sliceLabels:`
    let none_pie = line_for("none-pie");
    assert_no_cartesian_cues(none_pie);
    assert!(
        none_pie.contains("| pie | plotBox: ")
            && none_pie.contains("pt | r: ")
            && none_pie.ends_with("pt")
            && !none_pie.contains("| sliceLabels:"),
        "unexpected none-pie: {none_pie}"
    );

    let none_donut = line_for("none-donut");
    assert_no_cartesian_cues(none_donut);
    assert!(
        none_donut.contains("| donut | plotBox: ")
            && none_donut.contains("pt | r: ")
            && none_donut.ends_with("pt | compact(narrow, short)")
            && !none_donut.contains("| sliceLabels:"),
        "unexpected none-donut: {none_donut}"
    );

    // (e) `labelPlacement: "inside"` overflow (`CHART_LABEL_COLLISION`) still emits `| r:` & `| sliceLabels:`
    let inside_col = line_for("inside-collision");
    assert_no_cartesian_cues(inside_col);
    assert!(
        inside_col.contains("| pie | plotBox: ")
            && inside_col.contains("pt | r: ")
            && inside_col.contains("pt | sliceLabels: 2in/0out | !CHART_LABEL_COLLISION"),
        "unexpected inside-collision: {inside_col}"
    );

    // (f) CHART_TOO_SMALL (tiny viewport, diameter floor, tall right legend): omit `| r:` & `| sliceLabels:`
    for label in ["small-vp-pie", "small-diam-donut", "small-legend-pie"] {
        let line = line_for(label);
        assert_no_cartesian_cues(line);
        assert!(
            line.contains("| !CHART_TOO_SMALL")
                && !line.contains("| r:")
                && !line.contains("| sliceLabels:"),
            "CHART_TOO_SMALL `{label}` must omit polar cues: {line}"
        );
    }

    // (g) UNBOUNDED_SIZE: omits `| r:`, `| sliceLabels:`, `| compact(`, `| clipped`
    let unbounded = line_for("unbounded-donut");
    assert_no_cartesian_cues(unbounded);
    assert!(
        unbounded.contains("| donut | plotBox: 0x0pt | !UNBOUNDED_SIZE")
            && !unbounded.contains("| r:")
            && !unbounded.contains("| sliceLabels:")
            && !unbounded.contains("| compact(")
            && !unbounded.contains("| clipped"),
        "unexpected unbounded-donut: {unbounded}"
    );

    // Cartesian & XY controls remain completely unchanged and free of polar cues.
    let cart_ctrl = line_for("cartesian-ctrl");
    assert!(
        cart_ctrl.ends_with("pt | x: [0, 100] | segLabels: 4/4")
            && !cart_ctrl.contains("| r:")
            && !cart_ctrl.contains("| sliceLabels:"),
        "unexpected cartesian-ctrl: {cart_ctrl}"
    );
    let xy_ctrl = line_for("xy-ctrl");
    assert!(
        xy_ctrl.ends_with("pt | x: [0, 50] | y: [0, 80]")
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
            && basic.ends_with("pt | y: [0, 100]")
            && !basic.contains("| x:")
            && !basic.contains("| y2:")
            && !basic.contains("| clipped"),
        "unexpected area-basic line: {basic}"
    );

    let secondary = line_for("area-secondary");
    assert!(
        secondary.contains("| stackedArea | plotBox: ")
            && secondary.ends_with("pt | y: [0, 100] | y2: [0, 0.5]")
            && !secondary.contains("| clipped"),
        "unexpected area-secondary line: {secondary}"
    );

    let clipped = line_for("area-clipped");
    assert!(
        clipped.contains("| stackedArea | plotBox: ")
            && clipped.ends_with("pt | y: [0, 50] | clipped"),
        "unexpected area-clipped line: {clipped}"
    );

    let share = line_for("area-share");
    assert!(
        share.contains("| stackedArea | plotBox: ")
            && share.ends_with("pt | y: [0, 1]")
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
            && pnl_line.ends_with("pt | stages: 5 | nodes: 12 | links: 11")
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
        tiny_line.contains("| sankey | plotBox: ") && !tiny_line.contains("| stages:"),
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
            && flat.ends_with("pt | tiles: 3 | tileLabels: 3/3")
            && !flat.contains("| groups:")
            && !flat.contains("| groupLabels:")
            && !flat.contains("| x:")
            && !flat.contains("| y:"),
        "unexpected tm-flat: {flat}"
    );

    let flat_none = line_for("tm-flat-none");
    assert!(
        flat_none.contains("| treemap | plotBox: ")
            && flat_none.ends_with("pt | tiles: 2")
            && !flat_none.contains("| tileLabels:"),
        "unexpected tm-flat-none: {flat_none}"
    );

    let gtm_both = line_for("gtm-both");
    assert!(
        gtm_both.contains("| groupedTreemap | plotBox: ")
            && gtm_both.ends_with("pt | groups: 2 | tiles: 5 | groupLabels: 2/2 | tileLabels: 5/5"),
        "unexpected gtm-both: {gtm_both}"
    );

    let gtm_no_hdr = line_for("gtm-no-hdr");
    assert!(
        gtm_no_hdr.contains("| groupedTreemap | plotBox: ")
            && gtm_no_hdr.ends_with("pt | groups: 2 | tiles: 5 | tileLabels: 5/5")
            && !gtm_no_hdr.contains("| groupLabels:"),
        "unexpected gtm-no-hdr: {gtm_no_hdr}"
    );

    let gtm_no_tile = line_for("gtm-no-tile");
    assert!(
        gtm_no_tile.contains("| groupedTreemap | plotBox: ")
            && gtm_no_tile.ends_with("pt | groups: 2 | tiles: 5 | groupLabels: 2/2")
            && !gtm_no_tile.contains("| tileLabels:"),
        "unexpected gtm-no-tile: {gtm_no_tile}"
    );

    let gtm_none_both = line_for("gtm-none-both");
    assert!(
        gtm_none_both.contains("| groupedTreemap | plotBox: ")
            && gtm_none_both.ends_with("pt | groups: 2 | tiles: 5 | compact(narrow, short)")
            && !gtm_none_both.contains("| groupLabels:")
            && !gtm_none_both.contains("| tileLabels:"),
        "unexpected gtm-none-both: {gtm_none_both}"
    );

    let tiny = line_for("tm-too-small");
    assert!(
        tiny.contains("| groupedTreemap | plotBox: ")
            && tiny.contains("| !CHART_TOO_SMALL")
            && !tiny.contains("| groups:")
            && !tiny.contains("| tiles:")
            && !tiny.contains("| groupLabels:")
            && !tiny.contains("| tileLabels:"),
        "CHART_TOO_SMALL must omit all treemap telemetry: {tiny}"
    );
}
