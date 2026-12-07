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

    // 1. Valid chart document: prints `chart` [x,y WxHpt] | timelineBars | plotBox: WpxHppt and zero diagnostics.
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
        chart_line.contains("| timelineBars | plotBox: ") && chart_line.ends_with("pt"),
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
        bb_line.contains("| bubble | plotBox: ") && bb_line.contains("| compact(narrow) | clipped"),
        "unexpected bubble line: {bb_line}"
    );
}
