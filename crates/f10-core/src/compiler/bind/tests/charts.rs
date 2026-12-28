//! Pass 2 chart theme and preset binding tests.

use super::*;

#[test]
fn s20_scenario_3_pass2_scoped_chart_theme_and_color_override_binding() {
    use crate::charts::ChartRenderSpec;
    use std::sync::Arc;

    let fonts = default_latin_fonts();
    let mut doc = two_theme_base_doc(json!([
        {
            "type": "page",
            "id": "charts",
            "root": {
                "type": "stack",
                "gap": 12.0,
                "children": [
                    {
                        "node": {
                            "type": "chart",
                            "label": "light-chart",
                            "spec": {
                                "type": "timelineBars",
                                "categories": ["FY23", "FY24E"],
                                "values": [100.0, 130.0],
                                "forecastStart": 1
                            }
                        }
                    },
                    {
                        "node": {
                            "type": "box",
                            "theme": "dark",
                            "child": {
                                "type": "chart",
                                "label": "dark-chart",
                                "spec": {
                                    "type": "timelineBars",
                                    "categories": ["FY23", "FY24E"],
                                    "values": [100.0, 130.0],
                                    "forecastStart": 1,
                                    "actualColor": "darkOnly",
                                    "forecastColor": "#38bdf8cc",
                                    "legendLoc": "upperLeft"
                                }
                            }
                        }
                    }
                ]
            }
        }
    ]));

    doc["themes"]["light"]["chart"] = json!({
        "fontRole": "sans",
        "series": ["accent", "#10b981"],
        "actualColor": "accent",
        "forecastColor": "#93c5fd",
        "positiveColor": "#166534",
        "negativeColor": "#991b1b",
        "mutedBarColor": "#a1a1a1",
        "axisColor": "border",
        "gridColor": "lightOnly",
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
    doc["themes"]["dark"]["chart"] = json!({
        "fontRole": "mono",
        "series": ["darkOnly", "#fbbf24"],
        "actualColor": "ink",
        "forecastColor": "darkOnly",
        "positiveColor": "#4ade80",
        "negativeColor": "#f87171",
        "mutedBarColor": "#737373",
        "axisColor": "border",
        "gridColor": "border",
        "labelColor": "ink",
        "mutedLabelColor": "#94a3b8",
        "forecastZoneFill": "#1e293b99",
        "legendCardFill": "#0f172ae6",
        "legendCardBorder": "border",
        "calloutFill": "bg",
        "referenceLineColor": "#94a3b8",
        "markerHaloColor": "bg",
        "compactThresholds": { "narrowWidth": 280.0, "shortHeight": 170.0 },
        "minPlotSize": { "width": 70.0, "height": 45.0 },
        "typography": {
            "regular": { "tickSize": 8.0, "axisLabelSize": 8.5, "valueSize": 8.0, "legendSize": 8.0 },
            "compact": { "tickSize": 6.5, "axisLabelSize": 7.0, "valueSize": 6.5, "legendSize": 6.5 }
        },
        "lineWidths": {
            "regular": { "primary": 2.6, "secondary": 1.8, "muted": 1.05 },
            "compact": { "primary": 2.0, "secondary": 1.35, "muted": 0.85 }
        }
    });

    let bound_a = bind_value(&doc, &fonts).unwrap();
    let bound_b = bind_value(&doc, &fonts).unwrap();
    assert_eq!(bound_a, bound_b);

    let light_theme_chart = bound_a.themes["light"]
        .chart
        .as_ref()
        .expect("light BoundTheme.chart");
    let dark_theme_chart = bound_a.themes["dark"]
        .chart
        .as_ref()
        .expect("dark BoundTheme.chart");

    // NodeIds: 0=stack, 1=light-chart, 2=dark-box, 3=dark-chart.
    let BoundNode::Chart(light_chart) = &bound_a.node(NodeId::new(1)).unwrap().kind else {
        panic!("expected BoundNode::Chart at node 1");
    };
    assert!(Arc::ptr_eq(&light_chart.theme, light_theme_chart));
    assert_eq!(
        light_chart.theme.font_families,
        vec!["Instrument Sans".to_owned()]
    );
    assert_eq!(light_chart.theme.actual_color, rgba(0x25, 0x63, 0xeb, 0xff));
    assert_eq!(light_chart.theme.label_color, rgba(0x11, 0x18, 0x27, 0xff));
    assert_eq!(
        light_chart.theme.line_widths,
        crate::charts::ChartLineWidths::default()
    );
    let ChartRenderSpec::TimelineBars(ref light_tb) = light_chart.spec else {
        panic!("expected ChartRenderSpec::TimelineBars");
    };
    assert_eq!(light_tb.actual_color, None);
    assert_eq!(light_tb.forecast_color, None);

    let BoundNode::Chart(dark_chart) = &bound_a.node(NodeId::new(3)).unwrap().kind else {
        panic!("expected BoundNode::Chart at node 3");
    };
    assert!(Arc::ptr_eq(&dark_chart.theme, dark_theme_chart));
    assert_eq!(
        dark_chart.theme.font_families,
        vec!["JetBrains Mono".to_owned()]
    );
    assert_eq!(dark_chart.theme.label_color, rgba(0xf8, 0xfa, 0xfc, 0xff));
    assert_eq!(dark_chart.theme.callout_fill, rgba(0x0f, 0x17, 0x2a, 0xff));
    assert_eq!(dark_chart.theme.min_plot_size.width, pt(70.0));
    assert_eq!(dark_chart.theme.line_widths.regular.primary, pt(2.6));
    assert_eq!(dark_chart.theme.line_widths.regular.secondary, pt(1.8));
    assert_eq!(dark_chart.theme.line_widths.regular.muted, pt(1.05));
    assert_eq!(dark_chart.theme.line_widths.compact.primary, pt(2.0));
    assert_eq!(dark_chart.theme.line_widths.compact.secondary, pt(1.35));
    assert_eq!(dark_chart.theme.line_widths.compact.muted, pt(0.85));
    let ChartRenderSpec::TimelineBars(ref dark_tb) = dark_chart.spec else {
        panic!("expected ChartRenderSpec::TimelineBars");
    };
    // `actualColor: "darkOnly"` resolves against `dark.colors["darkOnly"]` (#22c55e in two_theme_base_doc),
    // `forecastColor: "#38bdf8cc"` resolves to concrete RGBA with alpha 0xcc.
    assert_eq!(dark_tb.actual_color, Some(rgba(0x22, 0xc5, 0x5e, 0xff)));
    assert_eq!(dark_tb.forecast_color, Some(rgba(0x38, 0xbd, 0xf8, 0xcc)));
    assert_eq!(
        dark_tb.legend_loc,
        Some(crate::spec::ChartLegendLoc::UpperLeft)
    );
}

#[test]
fn s21_scenario_2_pass2_scoped_multi_scenario_lines_and_marks_color_binding() {
    use crate::charts::{ChartMark, ChartRenderSpec};
    use std::sync::Arc;

    let fonts = default_latin_fonts();
    let mut doc = two_theme_base_doc(json!([
        {
            "type": "page",
            "id": "scenarios",
            "root": {
                "type": "stack",
                "gap": 12.0,
                "children": [
                    {
                        "node": {
                            "type": "chart",
                            "label": "light-lines",
                            "spec": {
                                "type": "multiScenarioLines",
                                "categories": ["FY23", "FY24", "FY25E"],
                                "series": [
                                    {
                                        "name": "Base",
                                        "values": [100.0, 110.0, 120.0],
                                        "color": "accent"
                                    },
                                    {
                                        "name": "Bear",
                                        "values": [100.0, 98.0, 95.0]
                                    }
                                ],
                                "marks": [
                                    {
                                        "type": "referenceLine",
                                        "value": 105.0,
                                        "label": "Target",
                                        "color": "lightOnly"
                                    },
                                    {
                                        "type": "callout",
                                        "categoryIndex": 2,
                                        "value": 120.0,
                                        "text": "Peak"
                                    }
                                ]
                            }
                        }
                    },
                    {
                        "node": {
                            "type": "box",
                            "theme": "dark",
                            "child": {
                                "type": "chart",
                                "label": "dark-lines",
                                "spec": {
                                    "type": "multiScenarioLines",
                                    "categories": ["FY23", "FY24", "FY25E"],
                                    "series": [
                                        {
                                            "name": "Bull",
                                            "values": [null, 110.0, 140.0],
                                            "color": "darkOnly",
                                            "lineStyle": "dashed",
                                            "marker": "diamond"
                                        }
                                    ],
                                    "marks": [
                                        {
                                            "type": "referenceLine",
                                            "value": 125.0
                                        },
                                        {
                                            "type": "callout",
                                            "categoryIndex": 2,
                                            "value": 140.0,
                                            "text": "Upside",
                                            "color": "#f59e0bcc"
                                        }
                                    ]
                                }
                            }
                        }
                    }
                ]
            }
        }
    ]));

    doc["themes"]["light"]["chart"] = json!({
        "fontRole": "sans",
        "series": ["accent", "#10b981"],
        "actualColor": "accent",
        "forecastColor": "#93c5fd",
        "positiveColor": "#166534",
        "negativeColor": "#991b1b",
        "mutedBarColor": "#a1a1a1",
        "axisColor": "border",
        "gridColor": "lightOnly",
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
    doc["themes"]["dark"]["chart"] = json!({
        "fontRole": "mono",
        "series": ["darkOnly", "#fbbf24"],
        "actualColor": "ink",
        "forecastColor": "darkOnly",
        "positiveColor": "#4ade80",
        "negativeColor": "#f87171",
        "mutedBarColor": "#737373",
        "axisColor": "border",
        "gridColor": "border",
        "labelColor": "ink",
        "mutedLabelColor": "#94a3b8",
        "forecastZoneFill": "#1e293b99",
        "legendCardFill": "#0f172ae6",
        "legendCardBorder": "border",
        "calloutFill": "bg",
        "referenceLineColor": "#94a3b8",
        "markerHaloColor": "bg",
        "compactThresholds": { "narrowWidth": 280.0, "shortHeight": 170.0 },
        "minPlotSize": { "width": 70.0, "height": 45.0 },
        "typography": {
            "regular": { "tickSize": 8.0, "axisLabelSize": 8.5, "valueSize": 8.0, "legendSize": 8.0 },
            "compact": { "tickSize": 6.5, "axisLabelSize": 7.0, "valueSize": 6.5, "legendSize": 6.5 }
        }
    });

    let bound_a = bind_value(&doc, &fonts).unwrap();
    let bound_b = bind_value(&doc, &fonts).unwrap();
    assert_eq!(bound_a, bound_b);

    let light_theme_chart = bound_a.themes["light"].chart.as_ref().unwrap();
    let dark_theme_chart = bound_a.themes["dark"].chart.as_ref().unwrap();

    // Node 1: light-lines.
    let BoundNode::Chart(light_chart) = &bound_a.node(NodeId::new(1)).unwrap().kind else {
        panic!("expected BoundNode::Chart at node 1");
    };
    assert!(Arc::ptr_eq(&light_chart.theme, light_theme_chart));
    assert_eq!(light_chart.spec.preset_name(), "multiScenarioLines");
    let ChartRenderSpec::MultiScenarioLines(ref light_msl) = light_chart.spec else {
        panic!("expected MultiScenarioLines");
    };
    assert_eq!(
        light_msl.series[0].color,
        Some(rgba(0x25, 0x63, 0xeb, 0xff))
    );
    assert_eq!(light_msl.series[1].color, None);
    let ChartMark::ReferenceLine(ref l_rl) = light_msl.marks[0] else {
        panic!("expected ReferenceLine");
    };
    assert_eq!(l_rl.color, Some(rgba(0xe5, 0xe7, 0xeb, 0xff)));
    let ChartMark::Callout(ref l_co) = light_msl.marks[1] else {
        panic!("expected Callout");
    };
    assert_eq!(l_co.color, None);

    // Node 3: dark-lines inside dark box.
    let BoundNode::Chart(dark_chart) = &bound_a.node(NodeId::new(3)).unwrap().kind else {
        panic!("expected BoundNode::Chart at node 3");
    };
    assert!(Arc::ptr_eq(&dark_chart.theme, dark_theme_chart));
    assert_eq!(dark_chart.spec.preset_name(), "multiScenarioLines");
    let ChartRenderSpec::MultiScenarioLines(ref dark_msl) = dark_chart.spec else {
        panic!("expected MultiScenarioLines");
    };
    assert_eq!(dark_msl.series[0].color, Some(rgba(0x22, 0xc5, 0x5e, 0xff)));
    let ChartMark::ReferenceLine(ref d_rl) = dark_msl.marks[0] else {
        panic!("expected ReferenceLine");
    };
    assert_eq!(d_rl.color, None);
    let ChartMark::Callout(ref d_co) = dark_msl.marks[1] else {
        panic!("expected Callout");
    };
    assert_eq!(d_co.color, Some(rgba(0xf5, 0x9e, 0x0b, 0xcc)));
}

#[test]
fn stacked_timeline_bars_pass2_hydrates_scoped_theme_colors_and_marks() {
    use crate::charts::{ChartMark, ChartRenderSpec};
    use std::sync::Arc;

    let fonts = default_latin_fonts();
    let mut doc = two_theme_base_doc(json!([
        {
            "type": "page",
            "root": {
                "type": "stack",
                "children": [
                    {
                        "node": {
                            "type": "chart",
                            "label": "light-stacked",
                            "spec": {
                                "type": "stackedTimelineBars",
                                "categories": ["Q1", "Q2"],
                                "series": [
                                    { "name": "Core", "values": [40.0, 50.0], "color": "accent" },
                                    { "name": "Cloud", "values": [20.0, 30.0] }
                                ],
                                "marks": [
                                    { "type": "referenceLine", "value": 90.0, "color": "lightOnly" },
                                    { "type": "callout", "categoryIndex": 1, "value": 80.0, "text": "Peak" }
                                ]
                            }
                        }
                    },
                    {
                        "node": {
                            "type": "box",
                            "theme": "dark",
                            "child": {
                                "type": "chart",
                                "label": "dark-stacked",
                                "spec": {
                                    "type": "stackedTimelineBars",
                                    "categories": ["Q1", "Q2"],
                                    "series": [
                                        { "name": "Core", "values": [30.0, 40.0], "color": "darkOnly" },
                                        { "name": "Cloud", "values": [10.0, 15.0], "color": "#f59e0bcc" }
                                    ],
                                    "showTotals": false,
                                    "marks": [
                                        { "type": "callout", "categoryIndex": 0, "value": 40.0, "text": "Base", "color": "#22c55e" }
                                    ]
                                }
                            }
                        }
                    }
                ]
            }
        }
    ]));

    let chart_theme = json!({
        "fontRole": "sans",
        "series": ["ink", "#10b981"],
        "actualColor": "ink",
        "forecastColor": "#93c5fd",
        "positiveColor": "#166534",
        "negativeColor": "#991b1b",
        "mutedBarColor": "#a1a1a1",
        "axisColor": "border",
        "gridColor": "border",
        "labelColor": "ink",
        "mutedLabelColor": "#94a3b8",
        "forecastZoneFill": "#f1f5f9b4",
        "legendCardFill": "#ffffffeb",
        "legendCardBorder": "border",
        "calloutFill": "bg",
        "referenceLineColor": "#94a3b8",
        "markerHaloColor": "bg",
        "compactThresholds": { "narrowWidth": 280.0, "shortHeight": 180.0 },
        "minPlotSize": { "width": 70.0, "height": 45.0 },
        "typography": {
            "regular": { "tickSize": 8.0, "axisLabelSize": 8.5, "valueSize": 8.0, "legendSize": 8.0 },
            "compact": { "tickSize": 6.5, "axisLabelSize": 7.0, "valueSize": 6.5, "legendSize": 6.5 }
        }
    });
    doc["themes"]["light"]["chart"] = chart_theme.clone();
    doc["themes"]["dark"]["chart"] = chart_theme;

    let bound_a = bind_value(&doc, &fonts).unwrap();
    let bound_b = bind_value(&doc, &fonts).unwrap();
    assert_eq!(bound_a, bound_b);

    let BoundNode::Chart(light_chart) = &bound_a.node(NodeId::new(1)).unwrap().kind else {
        panic!("expected BoundNode::Chart at node 1");
    };
    assert!(Arc::ptr_eq(
        &light_chart.theme,
        bound_a.themes["light"].chart.as_ref().unwrap()
    ));
    assert_eq!(light_chart.spec.preset_name(), "stackedTimelineBars");
    let ChartRenderSpec::StackedTimelineBars(ref l_stb) = light_chart.spec else {
        panic!("expected StackedTimelineBars");
    };
    assert!(l_stb.show_totals);
    assert_eq!(l_stb.series[0].color, Some(rgba(0x25, 0x63, 0xeb, 0xff)));
    assert_eq!(l_stb.series[1].color, None);
    let ChartMark::ReferenceLine(ref l_rl) = l_stb.marks[0] else {
        panic!("expected ReferenceLine");
    };
    assert_eq!(l_rl.color, Some(rgba(0xe5, 0xe7, 0xeb, 0xff)));

    let BoundNode::Chart(dark_chart) = &bound_a.node(NodeId::new(3)).unwrap().kind else {
        panic!("expected BoundNode::Chart at node 3");
    };
    assert!(Arc::ptr_eq(
        &dark_chart.theme,
        bound_a.themes["dark"].chart.as_ref().unwrap()
    ));
    let ChartRenderSpec::StackedTimelineBars(ref d_stb) = dark_chart.spec else {
        panic!("expected StackedTimelineBars");
    };
    assert!(!d_stb.show_totals);
    assert_eq!(d_stb.series[0].color, Some(rgba(0x22, 0xc5, 0x5e, 0xff)));
    assert_eq!(d_stb.series[1].color, Some(rgba(0xf5, 0x9e, 0x0b, 0xcc)));
    let ChartMark::Callout(ref d_co) = d_stb.marks[0] else {
        panic!("expected Callout");
    };
    assert_eq!(d_co.color, Some(rgba(0x22, 0xc5, 0x5e, 0xff)));
}

#[test]
fn grouped_bars_pass2_hydrates_scoped_theme_colors_and_marks() {
    use crate::charts::{ChartMark, ChartRenderSpec};
    use std::sync::Arc;

    let fonts = default_latin_fonts();
    let mut doc = two_theme_base_doc(json!([
        {
            "type": "page",
            "root": {
                "type": "stack",
                "children": [
                    {
                        "node": {
                            "type": "chart",
                            "label": "light-grouped",
                            "spec": {
                                "type": "groupedBars",
                                "categories": ["Q1", "Q2"],
                                "series": [
                                    { "name": "FY23", "values": [40.0, 50.0], "color": "accent" },
                                    { "name": "FY24", "values": [45.0, 58.0] }
                                ],
                                "marks": [
                                    { "type": "referenceLine", "value": 55.0, "color": "lightOnly" },
                                    { "type": "callout", "categoryIndex": 1, "value": 58.0, "text": "Peak" }
                                ]
                            }
                        }
                    },
                    {
                        "node": {
                            "type": "box",
                            "theme": "dark",
                            "child": {
                                "type": "chart",
                                "label": "dark-grouped",
                                "spec": {
                                    "type": "groupedBars",
                                    "categories": ["Q1", "Q2"],
                                    "series": [
                                        { "name": "FY23", "values": [30.0, 40.0], "color": "darkOnly" },
                                        { "name": "FY24", "values": [35.0, 48.0], "color": "#f59e0bcc" },
                                        { "name": "FY25", "values": [42.0, 52.0], "color": "#10b981" }
                                    ],
                                    "showValues": false,
                                    "marks": [
                                        { "type": "callout", "categoryIndex": 0, "value": 42.0, "text": "Base", "color": "darkOnly" }
                                    ]
                                }
                            }
                        }
                    }
                ]
            }
        }
    ]));

    let chart_theme = json!({
        "fontRole": "sans",
        "series": ["ink", "#10b981"],
        "actualColor": "ink",
        "forecastColor": "#93c5fd",
        "positiveColor": "#166534",
        "negativeColor": "#991b1b",
        "mutedBarColor": "#a1a1a1",
        "axisColor": "border",
        "gridColor": "border",
        "labelColor": "ink",
        "mutedLabelColor": "#94a3b8",
        "forecastZoneFill": "#f1f5f9b4",
        "legendCardFill": "#ffffffeb",
        "legendCardBorder": "border",
        "calloutFill": "bg",
        "referenceLineColor": "#94a3b8",
        "markerHaloColor": "bg",
        "compactThresholds": { "narrowWidth": 280.0, "shortHeight": 180.0 },
        "minPlotSize": { "width": 70.0, "height": 45.0 },
        "typography": {
            "regular": { "tickSize": 8.0, "axisLabelSize": 8.5, "valueSize": 8.0, "legendSize": 8.0 },
            "compact": { "tickSize": 6.5, "axisLabelSize": 7.0, "valueSize": 6.5, "legendSize": 6.5 }
        }
    });
    doc["themes"]["light"]["chart"] = chart_theme.clone();
    doc["themes"]["dark"]["chart"] = chart_theme;

    let bound_a = bind_value(&doc, &fonts).unwrap();
    let bound_b = bind_value(&doc, &fonts).unwrap();
    assert_eq!(bound_a, bound_b);

    let BoundNode::Chart(light_chart) = &bound_a.node(NodeId::new(1)).unwrap().kind else {
        panic!("expected BoundNode::Chart at node 1");
    };
    assert!(Arc::ptr_eq(
        &light_chart.theme,
        bound_a.themes["light"].chart.as_ref().unwrap()
    ));
    assert_eq!(light_chart.spec.preset_name(), "groupedBars");
    let ChartRenderSpec::GroupedBars(ref l_gb) = light_chart.spec else {
        panic!("expected GroupedBars");
    };
    assert_eq!(
        l_gb.value_label_mode,
        crate::charts::ValueLabelMode::Outside
    );
    assert_eq!(l_gb.series[0].color, Some(rgba(0x25, 0x63, 0xeb, 0xff)));
    assert_eq!(l_gb.series[1].color, None);
    let ChartMark::ReferenceLine(ref l_rl) = l_gb.marks[0] else {
        panic!("expected ReferenceLine");
    };
    assert_eq!(l_rl.color, Some(rgba(0xe5, 0xe7, 0xeb, 0xff)));

    let BoundNode::Chart(dark_chart) = &bound_a.node(NodeId::new(3)).unwrap().kind else {
        panic!("expected BoundNode::Chart at node 3");
    };
    assert!(Arc::ptr_eq(
        &dark_chart.theme,
        bound_a.themes["dark"].chart.as_ref().unwrap()
    ));
    let ChartRenderSpec::GroupedBars(ref d_gb) = dark_chart.spec else {
        panic!("expected GroupedBars");
    };
    assert_eq!(d_gb.value_label_mode, crate::charts::ValueLabelMode::None);
    assert_eq!(d_gb.series[0].color, Some(rgba(0x22, 0xc5, 0x5e, 0xff)));
    assert_eq!(d_gb.series[1].color, Some(rgba(0xf5, 0x9e, 0x0b, 0xcc)));
    assert_eq!(d_gb.series[2].color, Some(rgba(0x10, 0xb9, 0x81, 0xff)));
    let ChartMark::Callout(ref d_co) = d_gb.marks[0] else {
        panic!("expected Callout");
    };
    assert_eq!(d_co.color, Some(rgba(0x22, 0xc5, 0x5e, 0xff)));
}

#[test]
fn c02_scenario_8_variance_bridge_lexical_theme_scoping_and_new_theme_slots() {
    use std::sync::Arc;

    use crate::charts::{ChartMark, ChartRenderSpec};

    let fonts = default_latin_fonts();
    let mut doc = two_theme_base_doc(json!([
        {
            "type": "page",
            "root": {
                "type": "stack",
                "children": [
                    {
                        "node": {
                            "type": "chart",
                            "label": "light-bridge",
                            "spec": {
                                "type": "varianceBridge",
                                "steps": [
                                    { "label": "FY25", "kind": "total", "value": 100.0 },
                                    { "label": "Vol", "kind": "delta", "value": 25.0 },
                                    { "label": "Mix", "kind": "delta", "value": -10.0 },
                                    { "label": "FY26", "kind": "total", "value": 115.0 }
                                ],
                                "totalColor": "accent",
                                "positiveColor": "lightOnly",
                                "marks": [
                                    { "type": "referenceLine", "value": 120.0, "color": "lightOnly" }
                                ]
                            }
                        }
                    },
                    {
                        "node": {
                            "type": "box",
                            "theme": "dark",
                            "child": {
                                "type": "chart",
                                "label": "dark-bridge",
                                "spec": {
                                    "type": "varianceBridge",
                                    "steps": [
                                        { "label": "FY25", "kind": "total", "value": 80.0 },
                                        { "label": "Drop", "kind": "delta", "value": -15.0 }
                                    ],
                                    "negativeColor": "darkOnly",
                                    "showValues": false,
                                    "legendLoc": "top",
                                    "marks": [
                                        { "type": "callout", "categoryIndex": 1, "value": 65.0, "text": "Dip", "color": "darkOnly" }
                                    ]
                                }
                            }
                        }
                    }
                ]
            }
        }
    ]));

    doc["themes"]["light"]["chart"] = json!({
        "fontRole": "sans",
        "series": ["ink"],
        "actualColor": "accent",
        "forecastColor": "#93c5fd",
        "positiveColor": "#166534",
        "negativeColor": "#991b1b",
        "mutedBarColor": "#a1a1a1",
        "axisColor": "border",
        "gridColor": "border",
        "labelColor": "ink",
        "mutedLabelColor": "#64748b",
        "forecastZoneFill": "#f1f5f9",
        "legendCardFill": "#ffffff",
        "legendCardBorder": "border",
        "calloutFill": "bg",
        "referenceLineColor": "#64748b",
        "markerHaloColor": "bg",
        "compactThresholds": { "narrowWidth": 280.0, "shortHeight": 180.0 },
        "minPlotSize": { "width": 70.0, "height": 45.0 },
        "typography": {
            "regular": { "tickSize": 8.0, "axisLabelSize": 8.5, "valueSize": 8.0, "legendSize": 8.0 },
            "compact": { "tickSize": 6.5, "axisLabelSize": 7.0, "valueSize": 6.5, "legendSize": 6.5 }
        }
    });
    doc["themes"]["dark"]["chart"] = json!({
        "fontRole": "sans",
        "series": ["ink"],
        "actualColor": "ink",
        "forecastColor": "darkOnly",
        "positiveColor": "darkOnly",
        "negativeColor": "#f87171",
        "mutedBarColor": "#737373",
        "axisColor": "border",
        "gridColor": "border",
        "labelColor": "ink",
        "mutedLabelColor": "#94a3b8",
        "forecastZoneFill": "#1e293b",
        "legendCardFill": "#0f172a",
        "legendCardBorder": "border",
        "calloutFill": "bg",
        "referenceLineColor": "#94a3b8",
        "markerHaloColor": "bg",
        "compactThresholds": { "narrowWidth": 280.0, "shortHeight": 180.0 },
        "minPlotSize": { "width": 70.0, "height": 45.0 },
        "typography": {
            "regular": { "tickSize": 8.0, "axisLabelSize": 8.5, "valueSize": 8.0, "legendSize": 8.0 },
            "compact": { "tickSize": 6.5, "axisLabelSize": 7.0, "valueSize": 6.5, "legendSize": 6.5 }
        }
    });

    let bound_a = bind_value(&doc, &fonts).unwrap();
    let bound_b = bind_value(&doc, &fonts).unwrap();
    assert_eq!(bound_a, bound_b);

    let BoundNode::Chart(light_chart) = &bound_a.node(NodeId::new(1)).unwrap().kind else {
        panic!("expected BoundNode::Chart at node 1");
    };
    assert_eq!(
        light_chart.theme.positive_color,
        rgba(0x16, 0x65, 0x34, 0xff)
    );
    assert_eq!(
        light_chart.theme.negative_color,
        rgba(0x99, 0x1b, 0x1b, 0xff)
    );
    assert_eq!(
        light_chart.theme.muted_bar_color,
        rgba(0xa1, 0xa1, 0xa1, 0xff)
    );
    assert_eq!(light_chart.spec.preset_name(), "varianceBridge");
    let ChartRenderSpec::VarianceBridge(ref l_vb) = light_chart.spec else {
        panic!("expected VarianceBridge");
    };
    assert_eq!(
        l_vb.value_label_mode,
        crate::charts::ValueLabelMode::Outside
    );
    assert_eq!(l_vb.total_color, Some(rgba(0x25, 0x63, 0xeb, 0xff)));
    assert_eq!(l_vb.positive_color, Some(rgba(0xe5, 0xe7, 0xeb, 0xff)));
    assert_eq!(l_vb.negative_color, None);

    let BoundNode::Chart(dark_chart) = &bound_a.node(NodeId::new(3)).unwrap().kind else {
        panic!("expected BoundNode::Chart at node 3");
    };
    assert!(Arc::ptr_eq(
        &dark_chart.theme,
        bound_a.themes["dark"].chart.as_ref().unwrap()
    ));
    assert_eq!(
        dark_chart.theme.positive_color,
        rgba(0x22, 0xc5, 0x5e, 0xff)
    );
    assert_eq!(
        dark_chart.theme.negative_color,
        rgba(0xf8, 0x71, 0x71, 0xff)
    );
    assert_eq!(
        dark_chart.theme.muted_bar_color,
        rgba(0x73, 0x73, 0x73, 0xff)
    );
    let ChartRenderSpec::VarianceBridge(ref d_vb) = dark_chart.spec else {
        panic!("expected VarianceBridge");
    };
    assert_eq!(d_vb.value_label_mode, crate::charts::ValueLabelMode::None);
    assert_eq!(d_vb.negative_color, Some(rgba(0x22, 0xc5, 0x5e, 0xff)));
    let ChartMark::Callout(ref d_co) = d_vb.marks[0] else {
        panic!("expected Callout");
    };
    assert_eq!(d_co.color, Some(rgba(0x22, 0xc5, 0x5e, 0xff)));
}

#[test]
fn c03_scenario_8_horizontal_bars_and_grouped_horizontal_bars_lexical_theme_binding() {
    use std::sync::Arc;

    use crate::charts::{ChartMark, ChartRenderSpec};

    let fonts = default_latin_fonts();
    let mut doc = two_theme_base_doc(json!([
        {
            "type": "page",
            "root": {
                "type": "stack",
                "children": [
                    {
                        "node": {
                            "type": "chart",
                            "label": "light-hb",
                            "spec": {
                                "type": "horizontalBars",
                                "categories": ["A", "B"],
                                "values": [40.0, 80.0],
                                "highlightIndex": 1,
                                "barColor": "lightOnly",
                                "highlightColor": "accent",
                                "barLabel": "Peers",
                                "highlightLabel": "Focus",
                                "marks": [
                                    { "type": "referenceLine", "value": 60.0, "color": "lightOnly" }
                                ]
                            }
                        }
                    },
                    {
                        "node": {
                            "type": "box",
                            "theme": "dark",
                            "child": {
                                "type": "chart",
                                "label": "dark-ghb",
                                "spec": {
                                    "type": "groupedHorizontalBars",
                                    "categories": ["X", "Y"],
                                    "series": [
                                        { "name": "S1", "values": [10.0, 20.0], "color": "darkOnly" },
                                        { "name": "S2", "values": [30.0, 40.0] }
                                    ],
                                    "showValues": false,
                                    "marks": [
                                        { "type": "callout", "categoryIndex": 0, "value": 10.0, "text": "Note", "color": "darkOnly" }
                                    ]
                                }
                            }
                        }
                    }
                ]
            }
        }
    ]));
    let chart_light = json!({
        "fontRole": "sans",
        "series": ["accent", "lightOnly"],
        "actualColor": "accent",
        "forecastColor": "#93c5fd",
        "positiveColor": "#166534",
        "negativeColor": "#991b1b",
        "mutedBarColor": "#a1a1a1",
        "axisColor": "border",
        "gridColor": "border",
        "labelColor": "ink",
        "mutedLabelColor": "#64748b",
        "forecastZoneFill": "#f1f5f9",
        "legendCardFill": "#ffffff",
        "legendCardBorder": "border",
        "calloutFill": "bg",
        "referenceLineColor": "#64748b",
        "markerHaloColor": "bg",
        "compactThresholds": { "narrowWidth": 280.0, "shortHeight": 180.0 },
        "minPlotSize": { "width": 70.0, "height": 45.0 },
        "typography": {
            "regular": { "tickSize": 8.0, "axisLabelSize": 8.5, "valueSize": 8.0, "legendSize": 8.0 },
            "compact": { "tickSize": 6.5, "axisLabelSize": 7.0, "valueSize": 6.5, "legendSize": 6.5 }
        }
    });
    let mut chart_dark = chart_light.clone();
    chart_dark["series"] = json!(["darkOnly", "ink"]);
    chart_dark["actualColor"] = json!("ink");
    chart_dark["mutedBarColor"] = json!("#525252");
    doc["themes"]["light"]["chart"] = chart_light;
    doc["themes"]["dark"]["chart"] = chart_dark;

    let bound = bind_value(&doc, &fonts).unwrap();

    let BoundNode::Chart(light_chart) = &bound.node(NodeId::new(1)).unwrap().kind else {
        panic!("expected light chart at node 1");
    };
    assert!(Arc::ptr_eq(
        &light_chart.theme,
        bound.themes["light"].chart.as_ref().unwrap()
    ));
    assert_eq!(light_chart.theme.actual_color, rgba(0x25, 0x63, 0xeb, 0xff));
    assert_eq!(
        light_chart.theme.muted_bar_color,
        rgba(0xa1, 0xa1, 0xa1, 0xff)
    );
    assert_eq!(light_chart.spec.preset_name(), "horizontalBars");
    let ChartRenderSpec::HorizontalBars(ref hb) = light_chart.spec else {
        panic!("expected HorizontalBars");
    };
    assert_eq!(hb.highlight_index, Some(1));
    assert_eq!(hb.bar_color, Some(rgba(0xe5, 0xe7, 0xeb, 0xff)));
    assert_eq!(hb.highlight_color, Some(rgba(0x25, 0x63, 0xeb, 0xff)));
    assert!(matches!(
        hb.marks[0],
        ChartMark::ReferenceLine(ref rl) if rl.color == Some(rgba(0xe5, 0xe7, 0xeb, 0xff))
    ));

    let BoundNode::Chart(dark_chart) = &bound.node(NodeId::new(3)).unwrap().kind else {
        panic!("expected dark chart at node 3");
    };
    assert!(Arc::ptr_eq(
        &dark_chart.theme,
        bound.themes["dark"].chart.as_ref().unwrap()
    ));
    assert_eq!(
        dark_chart.theme.muted_bar_color,
        rgba(0x52, 0x52, 0x52, 0xff)
    );
    assert_eq!(dark_chart.theme.series[0], rgba(0x22, 0xc5, 0x5e, 0xff));
    assert_eq!(dark_chart.spec.preset_name(), "groupedHorizontalBars");
    let ChartRenderSpec::GroupedHorizontalBars(ref ghb) = dark_chart.spec else {
        panic!("expected GroupedHorizontalBars");
    };
    assert_eq!(ghb.value_label_mode, crate::charts::ValueLabelMode::None);
    assert_eq!(ghb.series[0].color, Some(rgba(0x22, 0xc5, 0x5e, 0xff)));
    assert_eq!(ghb.series[1].color, None);
    assert!(matches!(
        ghb.marks[0],
        ChartMark::Callout(ref co) if co.color == Some(rgba(0x22, 0xc5, 0x5e, 0xff))
    ));

    // FB-007: `horizontalBars` `colorMode: "bySign"` binds scoped `positiveColor` / `negativeColor`.
    let mut sign_doc = doc.clone();
    sign_doc["pages"][0]["root"] = json!({
        "type": "box",
        "theme": "dark",
        "child": {
            "type": "chart",
            "label": "dark-sign-hb",
            "spec": {
                "type": "horizontalBars",
                "categories": ["Gain", "Loss"],
                "values": [0.03, -0.047],
                "colorMode": "bySign",
                "positiveColor": "darkOnly",
                "negativeColor": "#b91c1c",
                "positiveLabel": "Up",
                "negativeLabel": "Down"
            }
        }
    });
    let bound_sign = bind_value(&sign_doc, &fonts).unwrap();
    let BoundNode::Chart(sign_chart) = &bound_sign.node(NodeId::new(1)).unwrap().kind else {
        panic!("expected dark sign chart at node 1");
    };
    let ChartRenderSpec::HorizontalBars(ref hb_sign) = sign_chart.spec else {
        panic!("expected HorizontalBars");
    };
    assert_eq!(hb_sign.color_mode, crate::charts::BarColorMode::BySign);
    assert_eq!(hb_sign.positive_color, Some(rgba(0x22, 0xc5, 0x5e, 0xff)));
    assert_eq!(hb_sign.negative_color, Some(rgba(0xb9, 0x1c, 0x1c, 0xff)));
    assert_eq!(hb_sign.positive_label.as_deref(), Some("Up"));
    assert_eq!(hb_sign.negative_label.as_deref(), Some("Down"));
}

#[test]
fn c04_scenario_3_football_field_scoped_theme_binding_and_missing_chart_theme() {
    use std::sync::Arc;

    use crate::charts::{ChartMark, ChartRenderSpec};

    let fonts = default_latin_fonts();
    let mut doc = two_theme_base_doc(json!([
        {
            "type": "page",
            "root": {
                "type": "stack",
                "children": [
                    {
                        "node": {
                            "type": "chart",
                            "label": "light-ff",
                            "spec": {
                                "type": "footballField",
                                "ranges": [
                                    { "label": "DCF", "low": 100.0, "high": 160.0, "midpoint": 130.0, "color": "lightOnly" },
                                    { "label": "Comps", "low": 110.0, "high": 145.0, "color": "#112233" }
                                ],
                                "barColor": "accent",
                                "midpointColor": "#d97706",
                                "marks": [
                                    { "type": "referenceLine", "value": 125.0, "color": "lightOnly" }
                                ]
                            }
                        }
                    },
                    {
                        "node": {
                            "type": "box",
                            "theme": "dark",
                            "child": {
                                "type": "chart",
                                "label": "dark-ff",
                                "spec": {
                                    "type": "footballField",
                                    "ranges": [
                                        { "label": "LBO", "low": 95.0, "high": 135.0, "color": "darkOnly" },
                                        { "label": "52W", "low": 90.0, "high": 150.0 }
                                    ],
                                    "barColor": "#404040",
                                    "midpointColor": "ink",
                                    "marks": [
                                        { "type": "callout", "categoryIndex": 0, "value": 135.0, "text": "High", "color": "darkOnly" }
                                    ]
                                }
                            }
                        }
                    }
                ]
            }
        }
    ]));
    let chart_light = json!({
        "fontRole": "sans",
        "series": ["accent", "lightOnly"],
        "actualColor": "accent",
        "forecastColor": "#93c5fd",
        "positiveColor": "#166534",
        "negativeColor": "#991b1b",
        "mutedBarColor": "#a1a1a1",
        "axisColor": "border",
        "gridColor": "border",
        "labelColor": "ink",
        "mutedLabelColor": "#64748b",
        "forecastZoneFill": "#f1f5f9",
        "legendCardFill": "#ffffff",
        "legendCardBorder": "border",
        "calloutFill": "bg",
        "referenceLineColor": "#64748b",
        "markerHaloColor": "bg",
        "compactThresholds": { "narrowWidth": 280.0, "shortHeight": 180.0 },
        "minPlotSize": { "width": 70.0, "height": 45.0 },
        "typography": {
            "regular": { "tickSize": 8.0, "axisLabelSize": 8.5, "valueSize": 8.0, "legendSize": 8.0 },
            "compact": { "tickSize": 6.5, "axisLabelSize": 7.0, "valueSize": 6.5, "legendSize": 6.5 }
        }
    });
    let mut chart_dark = chart_light.clone();
    chart_dark["series"] = json!(["darkOnly", "ink"]);
    chart_dark["actualColor"] = json!("ink");
    doc["themes"]["light"]["chart"] = chart_light;
    doc["themes"]["dark"]["chart"] = chart_dark;

    let bound = bind_value(&doc, &fonts).unwrap();
    let BoundNode::Chart(light_chart) = &bound.node(NodeId::new(1)).unwrap().kind else {
        panic!("expected light chart at node 1");
    };
    assert!(Arc::ptr_eq(
        &light_chart.theme,
        bound.themes["light"].chart.as_ref().unwrap()
    ));
    assert_eq!(light_chart.spec.preset_name(), "footballField");
    let ChartRenderSpec::FootballField(ref lff) = light_chart.spec else {
        panic!("expected FootballField");
    };
    let crate::charts::FootballFieldMode::Uniform {
        ranges: ref l_ranges,
        bar_color: l_bar_color,
        ..
    } = lff.mode
    else {
        panic!("expected Uniform");
    };
    assert_eq!(l_bar_color, Some(rgba(0x25, 0x63, 0xeb, 0xff)));
    assert_eq!(lff.midpoint_color, Some(rgba(0xd9, 0x77, 0x06, 0xff)));
    assert_eq!(l_ranges[0].color, Some(rgba(0xe5, 0xe7, 0xeb, 0xff)));
    assert_eq!(l_ranges[1].color, Some(rgba(0x11, 0x22, 0x33, 0xff)));
    assert!(matches!(
        lff.marks[0],
        ChartMark::ReferenceLine(ref rl) if rl.color == Some(rgba(0xe5, 0xe7, 0xeb, 0xff))
    ));

    let BoundNode::Chart(dark_chart) = &bound.node(NodeId::new(3)).unwrap().kind else {
        panic!("expected dark chart at node 3");
    };
    assert!(Arc::ptr_eq(
        &dark_chart.theme,
        bound.themes["dark"].chart.as_ref().unwrap()
    ));
    assert_eq!(dark_chart.spec.preset_name(), "footballField");
    let ChartRenderSpec::FootballField(ref dff) = dark_chart.spec else {
        panic!("expected FootballField");
    };
    let crate::charts::FootballFieldMode::Uniform {
        ranges: ref d_ranges,
        bar_color: d_bar_color,
        ..
    } = dff.mode
    else {
        panic!("expected Uniform");
    };
    assert_eq!(d_bar_color, Some(rgba(0x40, 0x40, 0x40, 0xff)));
    assert_eq!(dff.midpoint_color, Some(bound.themes["dark"].colors["ink"]));
    assert_eq!(d_ranges[0].color, Some(rgba(0x22, 0xc5, 0x5e, 0xff)));
    assert_eq!(d_ranges[1].color, None);
    assert!(matches!(
        dff.marks[0],
        ChartMark::Callout(ref co) if co.color == Some(rgba(0x22, 0xc5, 0x5e, 0xff))
    ));

    // Omitting `chart` from dark theme fails fast with MISSING_CHART_THEME in Pass 1 and Pass 2.
    let mut missing = doc.clone();
    missing["themes"]["dark"]
        .as_object_mut()
        .unwrap()
        .remove("chart");
    let p1_err = crate::compiler::ingest::ingest_json(&serde_json::to_string(&missing).unwrap())
        .unwrap_err();
    assert_eq!(p1_err.code(), ErrorCode::MissingChartTheme);
    assert_eq!(
        p1_err.ast_path(),
        Some("pages[0].root.children[1].node.child")
    );

    let mut validated =
        crate::compiler::ingest::ingest_json(&serde_json::to_string(&doc).unwrap()).unwrap();
    validated.themes.get_mut("dark").unwrap().chart = None;
    let images = crate::images::ImageAssets::new();
    let p2_err = crate::compiler::bind::bind_document(validated, &fonts, &images).unwrap_err();
    assert_eq!(p2_err.code(), ErrorCode::MissingChartTheme);
    assert_eq!(
        p2_err.ast_path(),
        Some("pages[0].root.children[1].node.child")
    );
}

#[test]
fn football_field_diverging_scoped_theme_binding() {
    use crate::charts::{ChartRenderSpec, FootballFieldMode};

    let fonts = default_latin_fonts();
    let mut doc = two_theme_base_doc(json!([
        {
            "type": "page",
            "root": {
                "type": "stack",
                "children": [
                    {
                        "node": {
                            "type": "chart",
                            "label": "light-ff-div",
                            "spec": {
                                "type": "footballField",
                                "colorMode": "diverging",
                                "ranges": [
                                    {
                                        "label": "Growth",
                                        "low": 90.0,
                                        "high": 150.0,
                                        "midpoint": 120.0,
                                        "lowColor": "lightOnly",
                                        "highColor": "#15803d"
                                    },
                                    {
                                        "label": "Margin",
                                        "low": 100.0,
                                        "high": 135.0,
                                        "midpoint": 120.0
                                    }
                                ],
                                "lowColor": "accent",
                                "highColor": "#16a34a",
                                "midpointColor": "ink",
                                "lowLabel": "Downside",
                                "highLabel": "Upside",
                                "midpointLabel": "Base"
                            }
                        }
                    },
                    {
                        "node": {
                            "type": "box",
                            "theme": "dark",
                            "child": {
                                "type": "chart",
                                "label": "dark-ff-div",
                                "spec": {
                                    "type": "footballField",
                                    "colorMode": "diverging",
                                    "ranges": [
                                        {
                                            "label": "WACC",
                                            "low": 80.0,
                                            "high": 140.0,
                                            "midpoint": 110.0,
                                            "lowColor": "darkOnly",
                                            "highColor": "ink"
                                        }
                                    ],
                                    "lowColor": "#dc2626",
                                    "highColor": "darkOnly"
                                }
                            }
                        }
                    }
                ]
            }
        }
    ]));
    let chart_light = json!({
        "fontRole": "sans",
        "series": ["accent", "lightOnly"],
        "actualColor": "accent",
        "forecastColor": "#93c5fd",
        "positiveColor": "#166534",
        "negativeColor": "#991b1b",
        "mutedBarColor": "#a1a1a1",
        "axisColor": "border",
        "gridColor": "border",
        "labelColor": "ink",
        "mutedLabelColor": "#64748b",
        "forecastZoneFill": "#f1f5f9",
        "legendCardFill": "#ffffff",
        "legendCardBorder": "border",
        "calloutFill": "bg",
        "referenceLineColor": "#64748b",
        "markerHaloColor": "bg",
        "compactThresholds": { "narrowWidth": 280.0, "shortHeight": 180.0 },
        "minPlotSize": { "width": 70.0, "height": 45.0 },
        "typography": {
            "regular": { "tickSize": 8.0, "axisLabelSize": 8.5, "valueSize": 8.0, "legendSize": 8.0 },
            "compact": { "tickSize": 6.5, "axisLabelSize": 7.0, "valueSize": 6.5, "legendSize": 6.5 }
        }
    });
    let mut chart_dark = chart_light.clone();
    chart_dark["series"] = json!(["darkOnly", "ink"]);
    chart_dark["actualColor"] = json!("ink");
    doc["themes"]["light"]["chart"] = chart_light;
    doc["themes"]["dark"]["chart"] = chart_dark;

    let bound = bind_value(&doc, &fonts).unwrap();
    let BoundNode::Chart(light_chart) = &bound.node(NodeId::new(1)).unwrap().kind else {
        panic!("expected light chart at node 1");
    };
    let ChartRenderSpec::FootballField(ref lff) = light_chart.spec else {
        panic!("expected FootballField");
    };
    let FootballFieldMode::Diverging {
        ranges: ref l_ranges,
        low_color: l_low,
        high_color: l_high,
        low_label: ref l_low_lbl,
        high_label: ref l_high_lbl,
    } = lff.mode
    else {
        panic!("expected Diverging");
    };
    assert_eq!(l_low, Some(rgba(0x25, 0x63, 0xeb, 0xff)));
    assert_eq!(l_high, Some(rgba(0x16, 0xa3, 0x4a, 0xff)));
    assert_eq!(l_low_lbl.as_deref(), Some("Downside"));
    assert_eq!(l_high_lbl.as_deref(), Some("Upside"));
    assert_eq!(
        lff.midpoint_color,
        Some(bound.themes["light"].colors["ink"])
    );
    assert_eq!(l_ranges[0].low_color, Some(rgba(0xe5, 0xe7, 0xeb, 0xff)));
    assert_eq!(l_ranges[0].high_color, Some(rgba(0x15, 0x80, 0x3d, 0xff)));
    assert_eq!(l_ranges[1].low_color, None);
    assert_eq!(l_ranges[1].high_color, None);

    let BoundNode::Chart(dark_chart) = &bound.node(NodeId::new(3)).unwrap().kind else {
        panic!("expected dark chart at node 3");
    };
    let ChartRenderSpec::FootballField(ref dff) = dark_chart.spec else {
        panic!("expected FootballField");
    };
    let FootballFieldMode::Diverging {
        ranges: ref d_ranges,
        low_color: d_low,
        high_color: d_high,
        ..
    } = dff.mode
    else {
        panic!("expected Diverging");
    };
    assert_eq!(d_low, Some(rgba(0xdc, 0x26, 0x26, 0xff)));
    assert_eq!(d_high, Some(rgba(0x22, 0xc5, 0x5e, 0xff)));
    assert_eq!(d_ranges[0].low_color, Some(rgba(0x22, 0xc5, 0x5e, 0xff)));
    assert_eq!(
        d_ranges[0].high_color,
        Some(bound.themes["dark"].colors["ink"])
    );
}

#[test]
fn c05_pass2_binds_band_point_marker_and_label_placement_under_scoped_themes() {
    use crate::charts::{
        BandSpan, ChartMark, ChartMarkerShape, ChartRenderSpec, MarkLabelPlacement,
    };
    use crate::spec::StrokeStyle;

    let fonts = default_latin_fonts();
    let mut doc = two_theme_base_doc(json!([
        {
            "type": "page",
            "root": {
                "type": "stack",
                "children": [
                    {
                        "node": {
                            "type": "chart",
                            "spec": {
                                "type": "timelineBars",
                                "categories": ["Q1", "Q2", "Q3"],
                                "values": [10.0, 20.0, 30.0],
                                "marks": [
                                    {
                                        "type": "referenceLine",
                                        "value": 25.0,
                                        "label": "Plan",
                                        "labelPlacement": "legend",
                                        "color": "lightOnly"
                                    },
                                    {
                                        "type": "band",
                                        "span": { "type": "value", "start": 10.0, "end": 25.0 },
                                        "label": "Target",
                                        "labelPlacement": "inline",
                                        "color": "lightOnly",
                                        "opacity": 0.2,
                                        "edgeStyle": "dashed"
                                    },
                                    {
                                        "type": "pointMarker",
                                        "categoryIndex": 1,
                                        "value": 22.0,
                                        "shape": "square",
                                        "label": "Actual",
                                        "labelPlacement": "legend",
                                        "color": "#11223380"
                                    }
                                ]
                            }
                        }
                    },
                    {
                        "node": {
                            "type": "box",
                            "theme": "dark",
                            "child": {
                                "type": "chart",
                                "spec": {
                                    "type": "timelineBars",
                                    "categories": ["Q1", "Q2"],
                                    "values": [10.0, 20.0],
                                    "marks": [
                                        {
                                            "type": "band",
                                            "span": { "type": "category", "startIndex": 0, "endIndex": 1 },
                                            "color": "darkOnly"
                                        },
                                        {
                                            "type": "pointMarker",
                                            "categoryIndex": 0,
                                            "value": 15.0,
                                            "color": "darkOnly"
                                        }
                                    ]
                                }
                            }
                        }
                    }
                ]
            }
        }
    ]));
    let chart_theme = |series_tok: &str| {
        json!({
            "fontRole": "sans",
            "series": ["accent", series_tok],
            "actualColor": "accent",
            "forecastColor": "#93c5fd",
            "positiveColor": "#166534",
            "negativeColor": "#991b1b",
            "mutedBarColor": "#a1a1a1",
            "axisColor": "border",
            "gridColor": "border",
            "labelColor": "ink",
            "mutedLabelColor": "#64748b",
            "forecastZoneFill": "#f1f5f9",
            "legendCardFill": "#ffffff",
            "legendCardBorder": "border",
            "calloutFill": "bg",
            "referenceLineColor": "#64748b",
            "markerHaloColor": "#ffffff",
            "compactThresholds": { "narrowWidth": 300.0, "shortHeight": 190.0 },
            "minPlotSize": { "width": 80.0, "height": 50.0 },
            "typography": {
                "regular": { "tickSize": 8.5, "axisLabelSize": 9.0, "valueSize": 8.5, "legendSize": 8.5 },
                "compact": { "tickSize": 7.0, "axisLabelSize": 7.5, "valueSize": 7.0, "legendSize": 7.0 }
            }
        })
    };
    doc["themes"]["light"]["chart"] = chart_theme("lightOnly");
    doc["themes"]["dark"]["chart"] = chart_theme("darkOnly");

    let validated =
        crate::compiler::ingest::ingest_json(&serde_json::to_string(&doc).unwrap()).unwrap();
    let images = crate::images::ImageAssets::new();
    let bound = crate::compiler::bind::bind_document(validated, &fonts, &images).unwrap();

    let BoundNode::Chart(light_chart) = &bound.node(NodeId::new(1)).unwrap().kind else {
        panic!("expected light chart");
    };
    let ChartRenderSpec::TimelineBars(ref ltb) = light_chart.spec else {
        panic!("expected timelineBars");
    };
    assert!(matches!(
        &ltb.marks[0],
        ChartMark::ReferenceLine(rl)
            if rl.label_placement == Some(MarkLabelPlacement::Legend)
                && rl.color == Some(rgba(0xe5, 0xe7, 0xeb, 0xff))
    ));
    assert!(matches!(
        &ltb.marks[1],
        ChartMark::Band(b)
            if b.span == BandSpan::Value { start: 10.0, end: 25.0 }
                && b.label_placement == Some(MarkLabelPlacement::Inline)
                && b.color == Some(rgba(0xe5, 0xe7, 0xeb, 0xff))
                && b.opacity == Some(0.2)
                && b.edge_style == Some(StrokeStyle::Dashed)
    ));
    assert!(matches!(
        &ltb.marks[2],
        ChartMark::PointMarker(pm)
            if pm.category_index == 1
                && pm.value == 22.0
                && pm.shape == Some(ChartMarkerShape::Square)
                && pm.label_placement == Some(MarkLabelPlacement::Legend)
                && pm.color == Some(rgba(0x11, 0x22, 0x33, 0x80))
    ));

    let BoundNode::Chart(dark_chart) = &bound.node(NodeId::new(3)).unwrap().kind else {
        panic!("expected dark chart");
    };
    let ChartRenderSpec::TimelineBars(ref dtb) = dark_chart.spec else {
        panic!("expected timelineBars");
    };
    assert!(matches!(
        &dtb.marks[0],
        ChartMark::Band(b)
            if b.span == BandSpan::Category { start_index: 0, end_index: 1 }
                && b.color == Some(rgba(0x22, 0xc5, 0x5e, 0xff))
    ));
    assert!(matches!(
        &dtb.marks[1],
        ChartMark::PointMarker(pm) if pm.color == Some(rgba(0x22, 0xc5, 0x5e, 0xff))
    ));
}

#[test]
fn c06_scenario_3_growth_arrow_lexical_theme_color_binding() {
    use crate::charts::{ChartMark, ChartRenderSpec};

    let fonts = default_latin_fonts();
    let mut doc = two_theme_base_doc(json!([
        {
            "type": "page",
            "root": {
                "type": "stack",
                "children": [
                    {
                        "node": {
                            "type": "chart",
                            "spec": {
                                "type": "timelineBars",
                                "categories": ["A", "B", "C"],
                                "values": [10.0, 20.0, 30.0],
                                "marks": [
                                    { "type": "growthArrow", "startIndex": 0, "endIndex": 2, "startValue": 10.0, "endValue": 30.0, "label": "+200%" },
                                    { "type": "growthArrow", "startIndex": 0, "endIndex": 1, "startValue": 10.0, "endValue": 20.0, "label": "tok", "color": "lightOnly" },
                                    { "type": "growthArrow", "startIndex": 2, "endIndex": 1, "startValue": 30.0, "endValue": 20.0, "label": "hex", "color": "#112233cc" }
                                ]
                            }
                        }
                    },
                    {
                        "node": {
                            "type": "box",
                            "theme": "dark",
                            "child": {
                                "type": "chart",
                                "spec": {
                                    "type": "horizontalBars",
                                    "categories": ["A", "B"],
                                    "values": [40.0, 80.0],
                                    "marks": [
                                        { "type": "growthArrow", "startIndex": 0, "endIndex": 1, "startValue": 40.0, "endValue": 80.0, "label": "dark-tok", "color": "darkOnly" }
                                    ]
                                }
                            }
                        }
                    }
                ]
            }
        }
    ]));
    let chart_theme = |actual: &str| {
        json!({
            "fontRole": "sans",
            "series": ["accent"],
            "actualColor": actual,
            "forecastColor": "#93c5fd",
            "positiveColor": "#166534",
            "negativeColor": "#991b1b",
            "mutedBarColor": "#a1a1a1",
            "axisColor": "border",
            "gridColor": "border",
            "labelColor": "ink",
            "mutedLabelColor": "#64748b",
            "forecastZoneFill": "#f1f5f9",
            "legendCardFill": "#ffffff",
            "legendCardBorder": "border",
            "calloutFill": "bg",
            "referenceLineColor": "#64748b",
            "markerHaloColor": "#ffffff",
            "compactThresholds": { "narrowWidth": 300.0, "shortHeight": 190.0 },
            "minPlotSize": { "width": 80.0, "height": 50.0 },
            "typography": {
                "regular": { "tickSize": 8.5, "axisLabelSize": 9.0, "valueSize": 8.5, "legendSize": 8.5 },
                "compact": { "tickSize": 7.0, "axisLabelSize": 7.5, "valueSize": 7.0, "legendSize": 7.0 }
            }
        })
    };
    doc["themes"]["light"]["chart"] = chart_theme("lightOnly");
    doc["themes"]["dark"]["chart"] = chart_theme("darkOnly");

    let bound = bind_value(&doc, &fonts).unwrap();
    let BoundNode::Chart(light_chart) = &bound.node(NodeId::new(1)).unwrap().kind else {
        panic!("expected light chart");
    };
    let ChartRenderSpec::TimelineBars(ref ltb) = light_chart.spec else {
        panic!("expected timelineBars");
    };
    assert!(matches!(
        &ltb.marks[0],
        ChartMark::GrowthArrow(ga)
            if ga.start_index == 0 && ga.end_index == 2 && ga.color.is_none() && ga.label == "+200%"
    ));
    assert!(matches!(
        &ltb.marks[1],
        ChartMark::GrowthArrow(ga) if ga.color == Some(rgba(0xe5, 0xe7, 0xeb, 0xff))
    ));
    assert!(matches!(
        &ltb.marks[2],
        ChartMark::GrowthArrow(ga)
            if ga.start_index == 2
                && ga.end_index == 1
                && ga.color == Some(rgba(0x11, 0x22, 0x33, 0xcc))
    ));

    let BoundNode::Chart(dark_chart) = &bound.node(NodeId::new(3)).unwrap().kind else {
        panic!("expected dark chart");
    };
    let ChartRenderSpec::HorizontalBars(ref dhb) = dark_chart.spec else {
        panic!("expected horizontalBars");
    };
    assert!(matches!(
        &dhb.marks[0],
        ChartMark::GrowthArrow(ga) if ga.color == Some(rgba(0x22, 0xc5, 0x5e, 0xff))
    ));
}

#[test]
fn c07_pass2_line_overlay_lexical_theme_color_and_axis_binding() {
    use crate::charts::{ChartMark, ChartRenderSpec, LineOverlayAxis, SeriesMarker};
    use crate::spec::{StrokeStyle, ValueDomainMode};

    let fonts = default_latin_fonts();
    let mut doc = two_theme_base_doc(json!([
        {
            "type": "page",
            "root": {
                "type": "stack",
                "children": [
                    {
                        "node": {
                            "type": "chart",
                            "spec": {
                                "type": "timelineBars",
                                "categories": ["FY23", "FY24", "FY25"],
                                "values": [100.0, 120.0, 140.0],
                                "marks": [
                                    {
                                        "type": "lineOverlay",
                                        "values": [95.0, null, 138.0],
                                        "axis": { "type": "primary" },
                                        "label": "Budget",
                                        "color": "lightOnly",
                                        "lineStyle": "dotted",
                                        "marker": "square"
                                    },
                                    {
                                        "type": "lineOverlay",
                                        "values": [0.20, 0.24, 0.27],
                                        "axis": {
                                            "type": "secondary",
                                            "axisLabel": "Margin (%)",
                                            "valueFmt": "{:.1%}",
                                            "yLim": { "min": 0.0, "max": 0.4 },
                                            "domainMode": "zeroAnchored"
                                        },
                                        "label": "Margin",
                                        "color": "#112233aa",
                                        "showValues": true
                                    }
                                ]
                            }
                        }
                    },
                    {
                        "node": {
                            "type": "box",
                            "theme": "dark",
                            "child": {
                                "type": "chart",
                                "spec": {
                                    "type": "varianceBridge",
                                    "steps": [
                                        { "label": "Start", "kind": "total", "value": 80.0 },
                                        { "label": "End", "kind": "total", "value": 100.0 }
                                    ],
                                    "marks": [
                                        {
                                            "type": "lineOverlay",
                                            "values": [0.15, 0.22],
                                            "axis": { "type": "secondary" },
                                            "color": "darkOnly"
                                        }
                                    ]
                                }
                            }
                        }
                    }
                ]
            }
        }
    ]));
    let chart_theme = |actual: &str| {
        json!({
            "fontRole": "sans",
            "series": ["accent"],
            "actualColor": actual,
            "forecastColor": "#93c5fd",
            "positiveColor": "#166534",
            "negativeColor": "#991b1b",
            "mutedBarColor": "#a1a1a1",
            "axisColor": "border",
            "gridColor": "border",
            "labelColor": "ink",
            "mutedLabelColor": "#64748b",
            "forecastZoneFill": "#f1f5f9",
            "legendCardFill": "#ffffff",
            "legendCardBorder": "border",
            "calloutFill": "bg",
            "referenceLineColor": "#64748b",
            "markerHaloColor": "#ffffff",
            "compactThresholds": { "narrowWidth": 300.0, "shortHeight": 190.0 },
            "minPlotSize": { "width": 80.0, "height": 50.0 },
            "typography": {
                "regular": { "tickSize": 8.5, "axisLabelSize": 9.0, "valueSize": 8.5, "legendSize": 8.5 },
                "compact": { "tickSize": 7.0, "axisLabelSize": 7.5, "valueSize": 7.0, "legendSize": 7.0 }
            }
        })
    };
    doc["themes"]["light"]["chart"] = chart_theme("lightOnly");
    doc["themes"]["dark"]["chart"] = chart_theme("darkOnly");

    let bound = bind_value(&doc, &fonts).unwrap();
    let BoundNode::Chart(light_chart) = &bound.node(NodeId::new(1)).unwrap().kind else {
        panic!("expected light chart");
    };
    let ChartRenderSpec::TimelineBars(ref ltb) = light_chart.spec else {
        panic!("expected timelineBars");
    };
    assert!(matches!(
        &ltb.marks[0],
        ChartMark::LineOverlay(lo)
            if lo.values == vec![Some(95.0), None, Some(138.0)]
                && lo.axis == LineOverlayAxis::Primary
                && lo.label.as_deref() == Some("Budget")
                && lo.color == Some(rgba(0xe5, 0xe7, 0xeb, 0xff))
                && lo.line_style == Some(StrokeStyle::Dotted)
                && lo.marker == SeriesMarker::Square
                && !lo.show_values
    ));
    assert!(matches!(
        &ltb.marks[1],
        ChartMark::LineOverlay(lo)
            if matches!(
                &lo.axis,
                LineOverlayAxis::Secondary {
                    axis_label: Some(lbl),
                    value_fmt: Some(_),
                    y_lim: Some((0.0, 0.4)),
                    domain_mode: Some(ValueDomainMode::ZeroAnchored),
                } if lbl == "Margin (%)"
            )
            && lo.color == Some(rgba(0x11, 0x22, 0x33, 0xaa))
            && lo.marker == SeriesMarker::Auto
            && lo.show_values
    ));

    let BoundNode::Chart(dark_chart) = &bound.node(NodeId::new(3)).unwrap().kind else {
        panic!("expected dark chart");
    };
    let ChartRenderSpec::VarianceBridge(ref dvb) = dark_chart.spec else {
        panic!("expected varianceBridge");
    };
    assert!(matches!(
        &dvb.marks[0],
        ChartMark::LineOverlay(lo)
            if matches!(lo.axis, LineOverlayAxis::Secondary { axis_label: None, value_fmt: None, y_lim: None, domain_mode: None })
                && lo.color == Some(rgba(0x22, 0xc5, 0x5e, 0xff))
    ));
}

#[test]
fn c08_scenario_10_scatter_and_bubble_lexical_theme_binding() {
    use crate::charts::{
        BubbleSizeLegendLoc, ChartMarkerShape, ChartRenderSpec, MarkLabelPlacement, XyAxis,
        XyBandSpan, XyChartMark,
    };

    let fonts = default_latin_fonts();
    let mut doc = two_theme_base_doc(json!([
        {
            "type": "page",
            "root": {
                "type": "stack",
                "children": [
                    {
                        "node": {
                            "type": "chart",
                            "spec": {
                                "type": "scatter",
                                "series": [{
                                    "name": "Light",
                                    "points": [{ "x": 1.0, "y": 2.0, "label": "L1" }],
                                    "color": "lightOnly",
                                    "shape": "plus"
                                }],
                                "marks": [
                                    { "type": "referenceLine", "axis": "x", "value": 0.0, "color": "accent" },
                                    { "type": "band", "span": { "type": "y", "start": 0.0, "end": 5.0 }, "color": "ink", "label": "Zone", "labelPlacement": "legend" },
                                    { "type": "pointMarker", "x": 1.0, "y": 2.0, "color": "#112233aa" },
                                    { "type": "callout", "x": 1.0, "y": 2.0, "text": "Hi", "color": "lightOnly" }
                                ]
                            }
                        }
                    },
                    {
                        "node": {
                            "type": "box",
                            "theme": "dark",
                            "child": {
                                "type": "chart",
                                "spec": {
                                    "type": "bubble",
                                    "series": [{
                                        "name": "Dark",
                                        "points": [{ "x": 3.0, "y": 4.0, "size": 25.0 }],
                                        "color": "darkOnly"
                                    }],
                                    "sizeLegendLoc": "top",
                                    "fillOpacity": 0.5,
                                    "marks": [
                                        { "type": "band", "span": { "type": "x", "start": 1.0, "end": 5.0 }, "color": "accent" }
                                    ]
                                }
                            }
                        }
                    }
                ]
            }
        }
    ]));
    let chart_theme = |grid_token: &str| {
        json!({
            "fontRole": "sans",
            "series": ["accent", "#10b981"],
            "actualColor": "accent",
            "forecastColor": "#93c5fd",
            "positiveColor": "#166534",
            "negativeColor": "#991b1b",
            "mutedBarColor": "#a1a1a1",
            "axisColor": "ink",
            "gridColor": grid_token,
            "labelColor": "ink",
            "mutedLabelColor": "#475569",
            "forecastZoneFill": "#f1f5f9b4",
            "legendCardFill": "#ffffffeb",
            "legendCardBorder": "#cbd5e1",
            "calloutFill": "bg",
            "referenceLineColor": "ink",
            "markerHaloColor": "bg",
            "compactThresholds": { "narrowWidth": 300.0, "shortHeight": 190.0 },
            "minPlotSize": { "width": 80.0, "height": 50.0 },
            "typography": {
                "regular": { "tickSize": 8.5, "axisLabelSize": 9.0, "valueSize": 8.5, "legendSize": 8.5 },
                "compact": { "tickSize": 7.0, "axisLabelSize": 7.5, "valueSize": 7.0, "legendSize": 7.0 }
            }
        })
    };
    doc["themes"]["light"]["chart"] = chart_theme("lightOnly");
    doc["themes"]["dark"]["chart"] = chart_theme("darkOnly");

    let bound = bind_value(&doc, &fonts).unwrap();
    let BoundNode::Chart(light_chart) = &bound.node(NodeId::new(1)).unwrap().kind else {
        panic!("expected light scatter chart");
    };
    let ChartRenderSpec::Scatter(ref sc) = light_chart.spec else {
        panic!("expected ChartRenderSpec::Scatter");
    };
    assert_eq!(sc.series[0].color, Some(rgba(0xe5, 0xe7, 0xeb, 0xff)));
    assert_eq!(sc.series[0].shape, Some(ChartMarkerShape::Plus));
    assert!(matches!(
        &sc.marks[0],
        XyChartMark::ReferenceLine(rl) if rl.axis == XyAxis::X && rl.color == Some(rgba(0x25, 0x63, 0xeb, 0xff))
    ));
    assert!(matches!(
        &sc.marks[1],
        XyChartMark::Band(b) if b.span == XyBandSpan::Y { start: 0.0, end: 5.0 } && b.label_placement == Some(MarkLabelPlacement::Legend)
    ));
    assert!(matches!(
        &sc.marks[2],
        XyChartMark::PointMarker(pm) if pm.color == Some(rgba(0x11, 0x22, 0x33, 0xaa))
    ));
    assert!(matches!(
        &sc.marks[3],
        XyChartMark::Callout(co) if co.color == Some(rgba(0xe5, 0xe7, 0xeb, 0xff))
    ));

    let BoundNode::Chart(dark_chart) = &bound.node(NodeId::new(3)).unwrap().kind else {
        panic!("expected dark bubble chart");
    };
    let ChartRenderSpec::Bubble(ref bb) = dark_chart.spec else {
        panic!("expected ChartRenderSpec::Bubble");
    };
    assert_eq!(bb.series[0].color, Some(rgba(0x22, 0xc5, 0x5e, 0xff)));
    assert_eq!(bb.size_legend_loc, Some(BubbleSizeLegendLoc::Top));
    assert_eq!(bb.fill_opacity, Some(0.5));
    assert!(matches!(
        &bb.marks[0],
        XyChartMark::Band(b) if b.span == XyBandSpan::X { start: 1.0, end: 5.0 } && b.color == Some(rgba(0x38, 0xbd, 0xf8, 0xff))
    ));
}

#[test]
fn xy_lines_pass2_lexical_theme_binding() {
    use crate::charts::{
        ChartLegendLoc, ChartRenderSpec, EndLabelMode, SeriesMarker, XyAxis, XyChartMark,
    };

    let fonts = default_latin_fonts();
    let mut doc = two_theme_base_doc(json!([
        {
            "type": "page",
            "root": {
                "type": "stack",
                "children": [
                    {
                        "node": {
                            "type": "chart",
                            "spec": {
                                "type": "xyLines",
                                "series": [{
                                    "name": "LightCurve",
                                    "points": [{ "x": 0.0, "y": 1.0 }, { "x": 10.0, "y": 5.0 }],
                                    "color": "lightOnly",
                                    "lineStyle": "dashed",
                                    "marker": "diamond"
                                }],
                                "endLabels": "name",
                                "legendLoc": "top",
                                "marks": [
                                    { "type": "referenceLine", "axis": "x", "value": 5.0, "color": "accent" }
                                ]
                            }
                        }
                    },
                    {
                        "node": {
                            "type": "box",
                            "theme": "dark",
                            "child": {
                                "type": "chart",
                                "spec": {
                                    "type": "xyLines",
                                    "series": [{
                                        "name": "DarkCurve",
                                        "points": [{ "x": 0.0, "y": 2.0 }, { "x": 12.0, "y": 8.0 }],
                                        "color": "darkOnly"
                                    }]
                                }
                            }
                        }
                    }
                ]
            }
        }
    ]));
    let chart_theme = |grid_token: &str| {
        json!({
            "fontRole": "sans",
            "series": ["accent", "#10b981"],
            "actualColor": "accent",
            "forecastColor": "#93c5fd",
            "positiveColor": "#166534",
            "negativeColor": "#991b1b",
            "mutedBarColor": "#a1a1a1",
            "axisColor": "ink",
            "gridColor": grid_token,
            "labelColor": "ink",
            "mutedLabelColor": "#475569",
            "forecastZoneFill": "#f1f5f9b4",
            "legendCardFill": "#ffffffeb",
            "legendCardBorder": "#cbd5e1",
            "calloutFill": "bg",
            "referenceLineColor": "ink",
            "markerHaloColor": "bg",
            "compactThresholds": { "narrowWidth": 300.0, "shortHeight": 190.0 },
            "minPlotSize": { "width": 80.0, "height": 50.0 },
            "typography": {
                "regular": { "tickSize": 8.5, "axisLabelSize": 9.0, "valueSize": 8.5, "legendSize": 8.5 },
                "compact": { "tickSize": 7.0, "axisLabelSize": 7.5, "valueSize": 7.0, "legendSize": 7.0 }
            }
        })
    };
    doc["themes"]["light"]["chart"] = chart_theme("lightOnly");
    doc["themes"]["dark"]["chart"] = chart_theme("darkOnly");

    let bound = bind_value(&doc, &fonts).unwrap();
    let BoundNode::Chart(light_chart) = &bound.node(NodeId::new(1)).unwrap().kind else {
        panic!("expected light xyLines chart");
    };
    let ChartRenderSpec::XyLines(ref l_xl) = light_chart.spec else {
        panic!("expected ChartRenderSpec::XyLines");
    };
    assert_eq!(l_xl.series[0].color, Some(rgba(0xe5, 0xe7, 0xeb, 0xff)));
    assert_eq!(l_xl.series[0].marker, SeriesMarker::Diamond);
    assert_eq!(l_xl.end_labels, EndLabelMode::Name);
    assert_eq!(l_xl.legend_loc, Some(ChartLegendLoc::Top));
    assert!(matches!(
        &l_xl.marks[0],
        XyChartMark::ReferenceLine(rl) if rl.axis == XyAxis::X && rl.color == Some(rgba(0x25, 0x63, 0xeb, 0xff))
    ));

    let BoundNode::Chart(dark_chart) = &bound.node(NodeId::new(3)).unwrap().kind else {
        panic!("expected dark xyLines chart");
    };
    let ChartRenderSpec::XyLines(ref d_xl) = dark_chart.spec else {
        panic!("expected ChartRenderSpec::XyLines");
    };
    assert_eq!(d_xl.series[0].color, Some(rgba(0x22, 0xc5, 0x5e, 0xff)));
    assert_eq!(d_xl.end_labels, EndLabelMode::NameAndValue);
}

#[test]
fn stacked_horizontal_and_timeline_bars_scenario_4_pass2_theme_binding_and_segment_labels() {
    use std::sync::Arc;

    use crate::charts::{ChartMark, ChartRenderSpec, SegmentLabelMode};

    let fonts = default_latin_fonts();
    let mut doc = two_theme_base_doc(json!([
        {
            "type": "page",
            "root": {
                "type": "stack",
                "children": [
                    {
                        "node": {
                            "type": "chart",
                            "label": "light-shb",
                            "spec": {
                                "type": "stackedHorizontalBars",
                                "categories": ["Eng", "GTM"],
                                "series": [
                                    { "name": "Core", "values": [60.0, 45.0], "color": "lightOnly" },
                                    { "name": "Growth", "values": [40.0, 55.0], "color": "#112233cc" },
                                    { "name": "Other", "values": [10.0, 5.0] }
                                ],
                                "showTotals": false,
                                "segmentLabels": "fit",
                                "marks": [
                                    { "type": "referenceLine", "value": 50.0, "color": "accent" },
                                    { "type": "callout", "categoryIndex": 0, "value": 100.0, "text": "Cap", "color": "lightOnly" }
                                ]
                            }
                        }
                    },
                    {
                        "node": {
                            "type": "box",
                            "theme": "dark",
                            "child": {
                                "type": "chart",
                                "label": "dark-stb",
                                "spec": {
                                    "type": "stackedTimelineBars",
                                    "categories": ["FY24", "FY25"],
                                    "series": [
                                        { "name": "Core", "values": [30.0, 40.0], "color": "darkOnly" },
                                        { "name": "Cloud", "values": [20.0, 30.0] }
                                    ],
                                    "segmentLabels": "fit"
                                }
                            }
                        }
                    }
                ]
            }
        }
    ]));

    // Missing `theme.chart` triggers MISSING_CHART_THEME in Pass 1 before chart themes are set.
    let p1_err =
        crate::compiler::ingest::ingest_json(&serde_json::to_string(&doc).unwrap()).unwrap_err();
    assert_eq!(p1_err.code(), ErrorCode::MissingChartTheme);
    assert_eq!(p1_err.ast_path(), Some("pages[0].root.children[0].node"));

    let chart_light = json!({
        "fontRole": "sans",
        "series": ["accent", "lightOnly"],
        "actualColor": "accent",
        "forecastColor": "#93c5fd",
        "positiveColor": "#166534",
        "negativeColor": "#991b1b",
        "mutedBarColor": "#a1a1a1",
        "axisColor": "ink",
        "gridColor": "#e2e8f0",
        "labelColor": "ink",
        "mutedLabelColor": "#475569",
        "forecastZoneFill": "#f1f5f9",
        "legendCardFill": "bg",
        "legendCardBorder": "#cbd5e1",
        "calloutFill": "bg",
        "referenceLineColor": "#64748b",
        "markerHaloColor": "bg",
        "compactThresholds": { "narrowWidth": 280.0, "shortHeight": 180.0 },
        "minPlotSize": { "width": 70.0, "height": 45.0 },
        "typography": {
            "regular": { "tickSize": 8.0, "axisLabelSize": 8.5, "valueSize": 8.0, "legendSize": 8.0 },
            "compact": { "tickSize": 6.5, "axisLabelSize": 7.0, "valueSize": 6.5, "legendSize": 6.5 }
        }
    });
    let mut chart_dark = chart_light.clone();
    chart_dark["series"] = json!(["darkOnly", "ink"]);
    doc["themes"]["light"]["chart"] = chart_light;
    doc["themes"]["dark"]["chart"] = chart_dark;

    let bound = bind_value(&doc, &fonts).unwrap();

    let BoundNode::Chart(light_chart) = &bound.node(NodeId::new(1)).unwrap().kind else {
        panic!("expected light stackedHorizontalBars chart at node 1");
    };
    assert!(Arc::ptr_eq(
        &light_chart.theme,
        bound.themes["light"].chart.as_ref().unwrap()
    ));
    assert_eq!(light_chart.spec.preset_name(), "stackedHorizontalBars");
    let ChartRenderSpec::StackedHorizontalBars(ref shb) = light_chart.spec else {
        panic!("expected ChartRenderSpec::StackedHorizontalBars");
    };
    assert!(!shb.show_totals);
    assert_eq!(shb.segment_labels, SegmentLabelMode::Fit);
    assert_eq!(shb.series[0].color, Some(rgba(0xe5, 0xe7, 0xeb, 0xff)));
    assert_eq!(shb.series[1].color, Some(rgba(0x11, 0x22, 0x33, 0xcc)));
    assert_eq!(shb.series[2].color, None);
    assert!(matches!(
        &shb.marks[0],
        ChartMark::ReferenceLine(rl) if rl.color == Some(rgba(0x25, 0x63, 0xeb, 0xff))
    ));
    assert!(matches!(
        &shb.marks[1],
        ChartMark::Callout(co) if co.color == Some(rgba(0xe5, 0xe7, 0xeb, 0xff))
    ));

    let BoundNode::Chart(dark_chart) = &bound.node(NodeId::new(3)).unwrap().kind else {
        panic!("expected dark stackedTimelineBars chart at node 3");
    };
    assert!(Arc::ptr_eq(
        &dark_chart.theme,
        bound.themes["dark"].chart.as_ref().unwrap()
    ));
    let ChartRenderSpec::StackedTimelineBars(ref stb) = dark_chart.spec else {
        panic!("expected ChartRenderSpec::StackedTimelineBars");
    };
    assert_eq!(stb.segment_labels, SegmentLabelMode::Fit);
    assert_eq!(stb.series[0].color, Some(rgba(0x22, 0xc5, 0x5e, 0xff)));
    assert_eq!(stb.series[1].color, None);

    // Removing `chart` on the validated light theme triggers MISSING_CHART_THEME in Pass 2 directly.
    let mut validated =
        crate::compiler::ingest::ingest_json(&serde_json::to_string(&doc).unwrap()).unwrap();
    validated.themes.get_mut("light").unwrap().chart = None;
    let images = crate::images::ImageAssets::new();
    let p2_err = crate::compiler::bind::bind_document(validated, &fonts, &images).unwrap_err();
    assert_eq!(p2_err.code(), ErrorCode::MissingChartTheme);
    assert_eq!(p2_err.ast_path(), Some("pages[0].root.children[0].node"));
}

#[test]
fn c10_scenario_2_pass2_scoped_pie_and_donut_color_token_binding() {
    use crate::charts::{ChartRenderSpec, PieLegendLoc, SliceLabelMode, SliceLabelPlacement};
    use std::num::NonZeroUsize;
    use std::sync::Arc;

    let fonts = default_latin_fonts();
    let mut doc = two_theme_base_doc(json!([
        {
            "type": "page",
            "id": "polar",
            "root": {
                "type": "stack",
                "gap": 12.0,
                "children": [
                    {
                        "node": {
                            "type": "chart",
                            "label": "light-pie",
                            "spec": {
                                "type": "pie",
                                "slices": [
                                    { "label": "Equities", "value": 60.0, "color": "lightOnly" },
                                    { "label": "Bonds", "value": 40.0, "color": "#10b981cc" }
                                ],
                                "percentFmt": "{:.1%}",
                                "sliceLabels": "percent",
                                "labelPlacement": "auto",
                                "legendLoc": "right",
                                "legendNcol": 1
                            }
                        }
                    },
                    {
                        "node": {
                            "type": "box",
                            "theme": "dark",
                            "child": {
                                "type": "chart",
                                "label": "dark-donut",
                                "spec": {
                                    "type": "donut",
                                    "slices": [
                                        { "label": "Core", "value": 75.0, "color": "darkOnly" },
                                        { "label": "Other", "value": 25.0 }
                                    ],
                                    "innerRadiusRatio": 0.6,
                                    "centerValue": "$4.2B",
                                    "centerLabel": "Total AUM",
                                    "valueFmt": "${:,.0f}M",
                                    "sliceLabels": "nameAndValue",
                                    "labelPlacement": "outside",
                                    "legendLoc": "none"
                                }
                            }
                        }
                    }
                ]
            }
        }
    ]));

    let mut chart_light = json!({
        "fontRole": "sans",
        "series": ["accent", "#10b981"],
        "actualColor": "accent",
        "forecastColor": "#93c5fd",
        "positiveColor": "#166534",
        "negativeColor": "#991b1b",
        "mutedBarColor": "#a1a1a1",
        "axisColor": "border",
        "gridColor": "lightOnly",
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
    let mut chart_dark = chart_light.clone();
    chart_dark["gridColor"] = json!("border");
    chart_dark["mutedLabelColor"] = json!("#94a3b8");
    chart_dark["referenceLineColor"] = json!("#94a3b8");
    chart_dark["series"] = json!(["darkOnly", "ink"]);
    chart_light["series"] = json!(["accent", "lightOnly"]);
    doc["themes"]["light"]["chart"] = chart_light;
    doc["themes"]["dark"]["chart"] = chart_dark;

    let bound_a = bind_value(&doc, &fonts).unwrap();
    let bound_b = bind_value(&doc, &fonts).unwrap();
    assert_eq!(bound_a, bound_b);

    let BoundNode::Chart(light_chart) = &bound_a.node(NodeId::new(1)).unwrap().kind else {
        panic!("expected light pie chart at node 1");
    };
    assert!(Arc::ptr_eq(
        &light_chart.theme,
        bound_a.themes["light"].chart.as_ref().unwrap()
    ));
    assert_eq!(light_chart.spec.preset_name(), "pie");
    let ChartRenderSpec::Pie(ref pie) = light_chart.spec else {
        panic!("expected ChartRenderSpec::Pie");
    };
    assert_eq!(pie.slices[0].color, Some(rgba(0xe5, 0xe7, 0xeb, 0xff)));
    assert_eq!(pie.slices[1].color, Some(rgba(0x10, 0xb9, 0x81, 0xcc)));
    assert_eq!(pie.slice_labels, SliceLabelMode::Percent);
    assert_eq!(pie.label_placement, SliceLabelPlacement::Auto);
    assert_eq!(pie.legend_loc, Some(PieLegendLoc::Right));
    assert_eq!(pie.legend_ncol, NonZeroUsize::new(1));

    let BoundNode::Chart(dark_chart) = &bound_a.node(NodeId::new(3)).unwrap().kind else {
        panic!("expected dark donut chart at node 3");
    };
    assert!(Arc::ptr_eq(
        &dark_chart.theme,
        bound_a.themes["dark"].chart.as_ref().unwrap()
    ));
    assert_eq!(dark_chart.spec.preset_name(), "donut");
    let ChartRenderSpec::Donut(ref donut) = dark_chart.spec else {
        panic!("expected ChartRenderSpec::Donut");
    };
    assert_eq!(donut.slices[0].color, Some(rgba(0x22, 0xc5, 0x5e, 0xff)));
    assert_eq!(donut.slices[1].color, None);
    assert_eq!(donut.inner_radius_ratio, Some(0.6));
    assert_eq!(donut.center_value.as_deref(), Some("$4.2B"));
    assert_eq!(donut.center_label.as_deref(), Some("Total AUM"));
    assert_eq!(donut.slice_labels, SliceLabelMode::NameAndValue);
    assert_eq!(donut.label_placement, SliceLabelPlacement::Outside);
    assert_eq!(donut.legend_loc, Some(PieLegendLoc::None));
}

#[test]
fn category_line_scenario_2_pass2_scoped_light_and_dark_theme_color_binding() {
    use crate::charts::{
        CategoryLineMark, CategoryLinePosition, ChartMark, ChartRenderSpec, MarkLabelPlacement,
    };
    use crate::spec::StrokeStyle;

    let fonts = default_latin_fonts();
    let mut doc = two_theme_base_doc(json!([
        {
            "type": "page",
            "id": "cat-lines",
            "root": {
                "type": "stack",
                "gap": 12.0,
                "children": [
                    {
                        "node": {
                            "type": "chart",
                            "label": "light-tb",
                            "spec": {
                                "type": "timelineBars",
                                "categories": ["Q1", "Q2", "Q3"],
                                "values": [10.0, 20.0, 30.0],
                                "marks": [
                                    {
                                        "type": "categoryLine",
                                        "categoryIndex": 1,
                                        "position": "start",
                                        "label": "Launch",
                                        "labelPlacement": "inline",
                                        "color": "lightOnly",
                                        "lineStyle": "solid"
                                    },
                                    {
                                        "type": "categoryLine",
                                        "categoryIndex": 2,
                                        "label": "Cutoff",
                                        "labelPlacement": "legend",
                                        "color": "#10b981cc"
                                    },
                                    {
                                        "type": "categoryLine",
                                        "categoryIndex": 0,
                                        "position": "end"
                                    }
                                ]
                            }
                        }
                    },
                    {
                        "node": {
                            "type": "box",
                            "theme": "dark",
                            "child": {
                                "type": "chart",
                                "label": "dark-ff",
                                "spec": {
                                    "type": "footballField",
                                    "ranges": [
                                        { "label": "DCF", "low": 10.0, "high": 20.0 },
                                        { "label": "Comps", "low": 15.0, "high": 25.0 }
                                    ],
                                    "marks": [
                                        {
                                            "type": "categoryLine",
                                            "categoryIndex": 1,
                                            "position": "start",
                                            "label": "Market vs Intrinsic",
                                            "color": "darkOnly",
                                            "lineStyle": "dotted"
                                        }
                                    ]
                                }
                            }
                        }
                    }
                ]
            }
        }
    ]));

    let chart_light = json!({
        "fontRole": "sans",
        "series": ["accent", "#10b981"],
        "actualColor": "accent",
        "forecastColor": "#93c5fd",
        "positiveColor": "#166534",
        "negativeColor": "#991b1b",
        "mutedBarColor": "#a1a1a1",
        "axisColor": "border",
        "gridColor": "lightOnly",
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
    let mut chart_dark = chart_light.clone();
    chart_dark["gridColor"] = json!("border");
    chart_dark["mutedLabelColor"] = json!("#94a3b8");
    chart_dark["referenceLineColor"] = json!("#94a3b8");
    chart_dark["series"] = json!(["darkOnly", "ink"]);
    doc["themes"]["light"]["chart"] = chart_light;
    doc["themes"]["dark"]["chart"] = chart_dark;

    let bound_a = bind_value(&doc, &fonts).unwrap();
    let bound_b = bind_value(&doc, &fonts).unwrap();
    assert_eq!(bound_a, bound_b);

    let BoundNode::Chart(light_chart) = &bound_a.node(NodeId::new(1)).unwrap().kind else {
        panic!("expected light timelineBars chart at node 1");
    };
    let ChartRenderSpec::TimelineBars(ref tb) = light_chart.spec else {
        panic!("expected ChartRenderSpec::TimelineBars");
    };
    assert_eq!(
        tb.marks,
        vec![
            ChartMark::CategoryLine(CategoryLineMark {
                category_index: 1,
                position: CategoryLinePosition::Start,
                label: Some("Launch".to_owned()),
                label_placement: Some(MarkLabelPlacement::Inline),
                color: Some(rgba(0xe5, 0xe7, 0xeb, 0xff)),
                line_style: Some(StrokeStyle::Solid),
            }),
            ChartMark::CategoryLine(CategoryLineMark {
                category_index: 2,
                position: CategoryLinePosition::Center,
                label: Some("Cutoff".to_owned()),
                label_placement: Some(MarkLabelPlacement::Legend),
                color: Some(rgba(0x10, 0xb9, 0x81, 0xcc)),
                line_style: None,
            }),
            ChartMark::CategoryLine(CategoryLineMark {
                category_index: 0,
                position: CategoryLinePosition::End,
                label: None,
                label_placement: None,
                color: None,
                line_style: None,
            }),
        ]
    );

    let BoundNode::Chart(dark_chart) = &bound_a.node(NodeId::new(3)).unwrap().kind else {
        panic!("expected dark footballField chart at node 3");
    };
    let ChartRenderSpec::FootballField(ref ff) = dark_chart.spec else {
        panic!("expected ChartRenderSpec::FootballField");
    };
    assert_eq!(
        ff.marks,
        vec![ChartMark::CategoryLine(CategoryLineMark {
            category_index: 1,
            position: CategoryLinePosition::Start,
            label: Some("Market vs Intrinsic".to_owned()),
            label_placement: None,
            color: Some(rgba(0x22, 0xc5, 0x5e, 0xff)),
            line_style: Some(StrokeStyle::Dotted),
        })]
    );
}

#[test]
fn c11_scenario_3_stacked_area_pass2_scoped_light_dark_theme_and_marks_binding() {
    use std::num::NonZeroUsize;
    use std::sync::Arc;

    use crate::charts::{ChartMark, ChartRenderSpec};
    use crate::spec::{ChartLegendLoc, EndLabelMode};

    let fonts = default_latin_fonts();
    let mut doc = two_theme_base_doc(json!([
        {
            "type": "page",
            "id": "light-page",
            "root": {
                "type": "chart",
                "label": "light-area",
                "spec": {
                    "type": "stackedArea",
                    "categories": ["Q1", "Q2", "Q3"],
                    "series": [
                        { "name": "Core", "values": [40.0, 45.0, 50.0], "color": "accent" },
                        { "name": "Cloud", "values": [15.0, 22.0, 30.0] }
                    ],
                    "forecastStart": 2,
                    "fillOpacity": 0.7,
                    "marks": [
                        { "type": "referenceLine", "value": 75.0, "label": "Target", "color": "lightOnly" },
                        { "type": "callout", "categoryIndex": 2, "value": 80.0, "text": "Peak" }
                    ]
                }
            }
        },
        {
            "type": "page",
            "id": "dark-page",
            "theme": "dark",
            "root": {
                "type": "chart",
                "label": "dark-area",
                "spec": {
                    "type": "stackedArea",
                    "categories": ["Q1", "Q2", "Q3"],
                    "series": [
                        { "name": "Core", "values": [30.0, 35.0, 40.0], "color": "darkOnly" },
                        { "name": "AI", "values": [5.0, 12.0, 24.0], "color": "#f59e0bcc" }
                    ],
                    "yLim": { "min": 0.0, "max": 80.0 },
                    "endLabels": "none",
                    "legendLoc": "bottom",
                    "legendNcol": 2,
                    "marks": [
                        {
                            "type": "band",
                            "span": { "type": "value", "start": 50.0, "end": 70.0 },
                            "color": "darkOnly"
                        },
                        {
                            "type": "lineOverlay",
                            "values": [0.2, 0.25, 0.3],
                            "axis": { "type": "secondary", "axisLabel": "Margin" },
                            "color": "darkOnly"
                        }
                    ]
                }
            }
        }
    ]));

    let chart_theme = json!({
        "fontRole": "sans",
        "series": ["ink", "#10b981"],
        "actualColor": "ink",
        "forecastColor": "#93c5fd",
        "positiveColor": "#166534",
        "negativeColor": "#991b1b",
        "mutedBarColor": "#a1a1a1",
        "axisColor": "border",
        "gridColor": "border",
        "labelColor": "ink",
        "mutedLabelColor": "#94a3b8",
        "forecastZoneFill": "#f1f5f9b4",
        "legendCardFill": "#ffffffeb",
        "legendCardBorder": "border",
        "calloutFill": "bg",
        "referenceLineColor": "#94a3b8",
        "markerHaloColor": "bg",
        "compactThresholds": { "narrowWidth": 280.0, "shortHeight": 180.0 },
        "minPlotSize": { "width": 70.0, "height": 45.0 },
        "typography": {
            "regular": { "tickSize": 8.0, "axisLabelSize": 8.5, "valueSize": 8.0, "legendSize": 8.0 },
            "compact": { "tickSize": 6.5, "axisLabelSize": 7.0, "valueSize": 6.5, "legendSize": 6.5 }
        }
    });
    doc["themes"]["light"]["chart"] = chart_theme.clone();
    doc["themes"]["dark"]["chart"] = chart_theme;

    let bound_a = bind_value(&doc, &fonts).unwrap();
    let bound_b = bind_value(&doc, &fonts).unwrap();
    assert_eq!(bound_a, bound_b);

    // Page 0 root (NodeId 0): light stackedArea.
    let BoundNode::Chart(light_chart) = &bound_a.node(NodeId::new(0)).unwrap().kind else {
        panic!("expected light stackedArea chart at node 0");
    };
    assert!(Arc::ptr_eq(
        &light_chart.theme,
        bound_a.themes["light"].chart.as_ref().unwrap()
    ));
    assert_eq!(light_chart.spec.preset_name(), "stackedArea");
    let ChartRenderSpec::StackedArea(ref light_sa) = light_chart.spec else {
        panic!("expected ChartRenderSpec::StackedArea");
    };
    assert_eq!(light_sa.forecast_start, Some(2));
    assert_eq!(light_sa.fill_opacity, Some(0.7));
    assert_eq!(light_sa.end_labels, EndLabelMode::NameAndValue);
    assert_eq!(light_sa.series[0].color, Some(rgba(0x25, 0x63, 0xeb, 0xff)));
    assert_eq!(light_sa.series[1].color, None);
    let ChartMark::ReferenceLine(ref l_rl) = light_sa.marks[0] else {
        panic!("expected ReferenceLine");
    };
    assert_eq!(l_rl.color, Some(rgba(0xe5, 0xe7, 0xeb, 0xff)));

    // Page 1 root (NodeId 1): dark stackedArea.
    let BoundNode::Chart(dark_chart) = &bound_a.node(NodeId::new(1)).unwrap().kind else {
        panic!("expected dark stackedArea chart at node 1");
    };
    assert!(Arc::ptr_eq(
        &dark_chart.theme,
        bound_a.themes["dark"].chart.as_ref().unwrap()
    ));
    assert_eq!(dark_chart.spec.preset_name(), "stackedArea");
    let ChartRenderSpec::StackedArea(ref dark_sa) = dark_chart.spec else {
        panic!("expected ChartRenderSpec::StackedArea");
    };
    assert_eq!(dark_sa.y_lim, Some((0.0, 80.0)));
    assert_eq!(dark_sa.end_labels, EndLabelMode::None);
    assert_eq!(dark_sa.legend_loc, Some(ChartLegendLoc::Bottom));
    assert_eq!(dark_sa.legend_ncol, NonZeroUsize::new(2));
    assert_eq!(dark_sa.series[0].color, Some(rgba(0x22, 0xc5, 0x5e, 0xff)));
    assert_eq!(dark_sa.series[1].color, Some(rgba(0xf5, 0x9e, 0x0b, 0xcc)));
    let ChartMark::Band(ref d_band) = dark_sa.marks[0] else {
        panic!("expected Band mark");
    };
    assert_eq!(d_band.color, Some(rgba(0x22, 0xc5, 0x5e, 0xff)));
    let ChartMark::LineOverlay(ref d_lo) = dark_sa.marks[1] else {
        panic!("expected LineOverlay mark");
    };
    assert_eq!(d_lo.color, Some(rgba(0x22, 0xc5, 0x5e, 0xff)));
}

#[test]
fn sankey_pass2_hydrates_scoped_theme_colors_and_is_deterministic() {
    use crate::charts::ChartRenderSpec;
    use crate::spec::{SankeyLinkColorMode, SankeyNodeLabelMode};
    use std::sync::Arc;

    let fonts = default_latin_fonts();
    let mut doc = two_theme_base_doc(json!([
        {
            "type": "page",
            "id": "light-sankey-page",
            "root": {
                "type": "chart",
                "label": "light-sankey",
                "spec": {
                    "type": "sankey",
                    "stages": [
                        {
                            "label": "In",
                            "nodes": [{ "id": "a", "label": "Alpha", "color": "accent", "value": 100.0 }]
                        },
                        {
                            "label": "Out",
                            "nodes": [{ "id": "b", "label": "Beta" }]
                        }
                    ],
                    "links": [
                        { "source": "a", "target": "b", "value": 60.0, "color": "lightOnly" }
                    ],
                    "valueFmt": "${:.0f}M",
                    "percentFmt": "{:.1%}",
                    "nodeLabels": "nameValueAndPercent",
                    "linkColorMode": "source",
                    "fillOpacity": 0.4
                }
            }
        },
        {
            "type": "page",
            "id": "dark-sankey-page",
            "theme": "dark",
            "root": {
                "type": "chart",
                "label": "dark-sankey",
                "spec": {
                    "type": "sankey",
                    "stages": [
                        { "nodes": [{ "id": "s", "label": "Source", "color": "darkOnly" }] },
                        { "nodes": [{ "id": "t", "label": "Target", "color": "#f59e0bcc" }] }
                    ],
                    "links": [
                        { "source": "s", "target": "t", "value": 42.0 }
                    ],
                    "nodeLabels": "none",
                    "linkColorMode": "neutral"
                }
            }
        }
    ]));

    let chart_theme = json!({
        "fontRole": "sans",
        "series": ["ink", "#10b981"],
        "actualColor": "ink",
        "forecastColor": "#93c5fd",
        "positiveColor": "#166534",
        "negativeColor": "#991b1b",
        "mutedBarColor": "#a1a1a1",
        "axisColor": "border",
        "gridColor": "border",
        "labelColor": "ink",
        "mutedLabelColor": "#94a3b8",
        "forecastZoneFill": "#f1f5f9b4",
        "legendCardFill": "#ffffffeb",
        "legendCardBorder": "border",
        "calloutFill": "bg",
        "referenceLineColor": "#94a3b8",
        "markerHaloColor": "bg",
        "compactThresholds": { "narrowWidth": 280.0, "shortHeight": 180.0 },
        "minPlotSize": { "width": 70.0, "height": 45.0 },
        "typography": {
            "regular": { "tickSize": 8.0, "axisLabelSize": 8.5, "valueSize": 8.0, "legendSize": 8.0 },
            "compact": { "tickSize": 6.5, "axisLabelSize": 7.0, "valueSize": 6.5, "legendSize": 6.5 }
        }
    });
    doc["themes"]["light"]["chart"] = chart_theme.clone();
    doc["themes"]["dark"]["chart"] = chart_theme;

    let bound_a = bind_value(&doc, &fonts).unwrap();
    let bound_b = bind_value(&doc, &fonts).unwrap();
    assert_eq!(bound_a, bound_b);

    let BoundNode::Chart(light_chart) = &bound_a.node(NodeId::new(0)).unwrap().kind else {
        panic!("expected light sankey chart at node 0");
    };
    assert!(Arc::ptr_eq(
        &light_chart.theme,
        bound_a.themes["light"].chart.as_ref().unwrap()
    ));
    assert_eq!(light_chart.spec.preset_name(), "sankey");
    let ChartRenderSpec::Sankey(ref light_sk) = light_chart.spec else {
        panic!("expected ChartRenderSpec::Sankey");
    };
    assert_eq!(light_sk.stages.len(), 2);
    assert_eq!(light_sk.stages[0].label.as_deref(), Some("In"));
    assert_eq!(
        light_sk.stages[0].nodes[0].color,
        Some(rgba(0x25, 0x63, 0xeb, 0xff))
    );
    assert_eq!(light_sk.stages[0].nodes[0].value, Some(100.0));
    assert_eq!(light_sk.stages[1].nodes[0].color, None);
    assert_eq!(light_sk.links[0].color, Some(rgba(0xe5, 0xe7, 0xeb, 0xff)));
    assert_eq!(
        light_sk.node_labels,
        SankeyNodeLabelMode::NameValueAndPercent
    );
    assert_eq!(light_sk.link_color_mode, SankeyLinkColorMode::Source);
    assert_eq!(light_sk.fill_opacity, Some(0.4));

    let BoundNode::Chart(dark_chart) = &bound_a.node(NodeId::new(1)).unwrap().kind else {
        panic!("expected dark sankey chart at node 1");
    };
    assert!(Arc::ptr_eq(
        &dark_chart.theme,
        bound_a.themes["dark"].chart.as_ref().unwrap()
    ));
    assert_eq!(dark_chart.spec.preset_name(), "sankey");
    let ChartRenderSpec::Sankey(ref dark_sk) = dark_chart.spec else {
        panic!("expected ChartRenderSpec::Sankey");
    };
    assert_eq!(
        dark_sk.stages[0].nodes[0].color,
        Some(rgba(0x22, 0xc5, 0x5e, 0xff))
    );
    assert_eq!(
        dark_sk.stages[1].nodes[0].color,
        Some(rgba(0xf5, 0x9e, 0x0b, 0xcc))
    );
    assert_eq!(dark_sk.links[0].color, None);
    assert_eq!(dark_sk.node_labels, SankeyNodeLabelMode::None);
    assert_eq!(dark_sk.link_color_mode, SankeyLinkColorMode::Neutral);
    assert_eq!(dark_sk.fill_opacity, None);
}

#[test]
fn treemap_scenario_8_pass2_lexical_theme_binding_and_box_theme_switching() {
    use std::num::NonZeroUsize;
    use std::sync::Arc;

    use crate::charts::{ChartRenderSpec, TreemapLabelMode, TreemapLegendLoc, TreemapSort};

    let fonts = default_latin_fonts();
    let mut doc = two_theme_base_doc(json!([
        {
            "type": "page",
            "id": "tm-themes",
            "root": {
                "type": "stack",
                "gap": 12.0,
                "children": [
                    {
                        "node": {
                            "type": "chart",
                            "label": "light-treemap",
                            "spec": {
                                "type": "treemap",
                                "items": [
                                    { "label": "Equities", "value": 65.0, "color": "lightOnly" },
                                    { "label": "Bonds", "value": 35.0, "color": "#10b981cc" }
                                ],
                                "sort": "none",
                                "valueFmt": "${:,.0f}M",
                                "percentFmt": "{:.1%}",
                                "tileLabels": "nameValueAndPercent",
                                "legendLoc": "bottom",
                                "legendNcol": 2
                            }
                        }
                    },
                    {
                        "node": {
                            "type": "box",
                            "theme": "dark",
                            "child": {
                                "type": "chart",
                                "label": "dark-grouped-treemap",
                                "spec": {
                                    "type": "groupedTreemap",
                                    "groups": [
                                        {
                                            "label": "Tech",
                                            "color": "darkOnly",
                                            "items": [
                                                { "label": "Cloud", "value": 60.0 },
                                                { "label": "AI", "value": 40.0, "color": "accent" }
                                            ]
                                        }
                                    ],
                                    "tileLabels": "name",
                                    "groupLabels": "nameAndPercent",
                                    "legendLoc": "right",
                                    "legendNcol": 1
                                }
                            }
                        }
                    }
                ]
            }
        }
    ]));

    let chart_theme = json!({
        "fontRole": "sans",
        "series": ["ink", "#10b981"],
        "actualColor": "ink",
        "forecastColor": "#93c5fd",
        "positiveColor": "#166534",
        "negativeColor": "#991b1b",
        "mutedBarColor": "#a1a1a1",
        "axisColor": "border",
        "gridColor": "border",
        "labelColor": "ink",
        "mutedLabelColor": "#94a3b8",
        "forecastZoneFill": "#f1f5f9b4",
        "legendCardFill": "#ffffffeb",
        "legendCardBorder": "border",
        "calloutFill": "bg",
        "referenceLineColor": "#94a3b8",
        "markerHaloColor": "bg",
        "compactThresholds": { "narrowWidth": 280.0, "shortHeight": 180.0 },
        "minPlotSize": { "width": 70.0, "height": 45.0 },
        "typography": {
            "regular": { "tickSize": 8.0, "axisLabelSize": 8.5, "valueSize": 8.0, "legendSize": 8.0 },
            "compact": { "tickSize": 6.5, "axisLabelSize": 7.0, "valueSize": 6.5, "legendSize": 6.5 }
        }
    });
    doc["themes"]["light"]["chart"] = chart_theme.clone();
    doc["themes"]["dark"]["chart"] = chart_theme;

    let bound_a = bind_value(&doc, &fonts).unwrap();
    let bound_b = bind_value(&doc, &fonts).unwrap();
    assert_eq!(bound_a, bound_b);

    // Node 1: light treemap inside page default theme ("light").
    let BoundNode::Chart(light_chart) = &bound_a.node(NodeId::new(1)).unwrap().kind else {
        panic!("expected light treemap at node 1");
    };
    assert!(Arc::ptr_eq(
        &light_chart.theme,
        bound_a.themes["light"].chart.as_ref().unwrap()
    ));
    assert_eq!(light_chart.spec.preset_name(), "treemap");
    let ChartRenderSpec::Treemap(ref tm) = light_chart.spec else {
        panic!("expected ChartRenderSpec::Treemap");
    };
    assert_eq!(tm.items[0].color, Some(rgba(0xe5, 0xe7, 0xeb, 0xff)));
    assert_eq!(tm.items[1].color, Some(rgba(0x10, 0xb9, 0x81, 0xcc)));
    assert_eq!(tm.sort, TreemapSort::None);
    assert_eq!(tm.tile_labels, TreemapLabelMode::NameValueAndPercent);
    assert_eq!(tm.legend_loc, Some(TreemapLegendLoc::Bottom));
    assert_eq!(tm.legend_ncol, NonZeroUsize::new(2));

    // Node 3: dark groupedTreemap inside `box.theme = "dark"`.
    let BoundNode::Chart(dark_chart) = &bound_a.node(NodeId::new(3)).unwrap().kind else {
        panic!("expected dark groupedTreemap at node 3");
    };
    assert!(Arc::ptr_eq(
        &dark_chart.theme,
        bound_a.themes["dark"].chart.as_ref().unwrap()
    ));
    assert_eq!(dark_chart.spec.preset_name(), "groupedTreemap");
    let ChartRenderSpec::GroupedTreemap(ref gtm) = dark_chart.spec else {
        panic!("expected ChartRenderSpec::GroupedTreemap");
    };
    assert_eq!(gtm.groups[0].color, Some(rgba(0x22, 0xc5, 0x5e, 0xff)));
    assert_eq!(gtm.groups[0].items[0].color, None);
    assert_eq!(
        gtm.groups[0].items[1].color,
        Some(rgba(0x38, 0xbd, 0xf8, 0xff))
    );
    assert_eq!(gtm.sort, TreemapSort::Descending);
    assert_eq!(gtm.tile_labels, TreemapLabelMode::Name);
    assert_eq!(gtm.group_labels, TreemapLabelMode::NameAndPercent);
    assert_eq!(gtm.legend_loc, Some(TreemapLegendLoc::Right));
    assert_eq!(gtm.legend_ncol, NonZeroUsize::new(1));
}

#[test]
fn multi_scenario_lines_pass2_binds_gap_mode() {
    use crate::charts::ChartRenderSpec;
    use crate::spec::LineGapMode;

    let fonts = default_latin_fonts();
    let mut doc = two_theme_base_doc(json!([
        {
            "type": "page",
            "id": "p1",
            "root": {
                "type": "stack",
                "children": [
                    {
                        "node": {
                            "type": "chart",
                            "label": "default-break",
                            "spec": {
                                "type": "multiScenarioLines",
                                "categories": ["Q1", "Q2", "Q3"],
                                "series": [{ "name": "Base", "values": [10.0, null, 30.0] }]
                            }
                        }
                    },
                    {
                        "node": {
                            "type": "chart",
                            "label": "explicit-connect",
                            "spec": {
                                "type": "multiScenarioLines",
                                "categories": ["Q1", "Q2", "Q3"],
                                "series": [{ "name": "Base", "values": [10.0, null, 30.0] }],
                                "gapMode": "connect"
                            }
                        }
                    }
                ]
            }
        }
    ]));
    doc["themes"]["light"]["chart"] = json!({
        "fontRole": "sans",
        "series": ["accent", "#10b981"],
        "actualColor": "accent",
        "forecastColor": "#93c5fd",
        "positiveColor": "#166534",
        "negativeColor": "#991b1b",
        "mutedBarColor": "#a1a1a1",
        "axisColor": "border",
        "gridColor": "lightOnly",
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

    let bound = bind_value(&doc, &fonts).unwrap();
    let BoundNode::Chart(default_chart) = &bound.node(NodeId::new(1)).unwrap().kind else {
        panic!("expected default-break chart");
    };
    let ChartRenderSpec::MultiScenarioLines(ref default_msl) = default_chart.spec else {
        panic!("expected MultiScenarioLines");
    };
    assert_eq!(default_msl.gap_mode, LineGapMode::Break);

    let BoundNode::Chart(connect_chart) = &bound.node(NodeId::new(2)).unwrap().kind else {
        panic!("expected explicit-connect chart");
    };
    let ChartRenderSpec::MultiScenarioLines(ref connect_msl) = connect_chart.spec else {
        panic!("expected MultiScenarioLines");
    };
    assert_eq!(connect_msl.gap_mode, LineGapMode::Connect);
}

#[test]
fn editorial_tier_1a_pass2_binds_chrome_highlights_step_colors_and_emphasis() {
    use crate::charts::{ChartMark, ChartRenderSpec};
    use crate::spec::{
        ChartVisibility, MarkerPlacement, SeriesEmphasis, TickUnitMode, XAxisPosition,
        XyGridlinesMode, XyTickMarksMode, XyZeroBaselineMode,
    };

    let fonts = default_latin_fonts();
    let mut doc = two_theme_base_doc(json!([
        {
            "type": "page",
            "id": "editorial-bind",
            "root": {
                "type": "stack",
                "children": [
                    {
                        "node": {
                            "type": "box",
                            "theme": "dark",
                            "child": {
                                "type": "chart",
                                "spec": {
                                    "type": "timelineBars",
                                    "categories": ["Q1", "Q2", "Q3"],
                                    "values": [10.0, 20.0, 30.0],
                                    "highlights": [
                                        { "indices": [1], "color": "darkOnly", "label": "Spike" }
                                    ],
                                    "valueAxis": "hidden",
                                    "gridlines": "hidden",
                                    "axisSpine": "hidden",
                                    "zeroBaseline": "visible",
                                    "tickMarks": "visible",
                                    "tickUnits": "topOnly",
                                    "marks": [{
                                        "type": "lineOverlay",
                                        "values": [5.0, 15.0, 25.0],
                                        "axis": { "type": "primary" },
                                        "emphasis": "primary",
                                        "markerPlacement": "endpoints"
                                    }]
                                }
                            }
                        }
                    },
                    {
                        "node": {
                            "type": "chart",
                            "spec": {
                                "type": "varianceBridge",
                                "steps": [
                                    { "label": "Start", "kind": "total", "value": 100.0, "color": "accent" },
                                    { "label": "FX", "kind": "delta", "value": -10.0, "color": "#dc2626" }
                                ],
                                "axisSpine": "hidden",
                                "zeroBaseline": "hidden"
                            }
                        }
                    },
                    {
                        "node": {
                            "type": "chart",
                            "spec": {
                                "type": "horizontalBars",
                                "categories": ["A", "B"],
                                "values": [10.0, 20.0],
                                "xAxisPosition": "top",
                                "tickMarks": "visible",
                                "tickUnits": "topOnly"
                            }
                        }
                    },
                    {
                        "node": {
                            "type": "chart",
                            "spec": {
                                "type": "xyLines",
                                "series": [{
                                    "name": "Focus",
                                    "points": [{ "x": 0.0, "y": 1.0 }, { "x": 2.0, "y": 3.0 }],
                                    "emphasis": "muted",
                                    "markerPlacement": "last"
                                }],
                                "xAxis": "hidden",
                                "yAxis": "visible",
                                "gridlines": "horizontal",
                                "xSpine": "hidden",
                                "ySpine": "visible",
                                "zeroBaseline": "vertical",
                                "tickMarks": "y",
                                "xAxisPosition": "top",
                                "tickUnits": "topOnly"
                            }
                        }
                    }
                ]
            }
        }
    ]));
    let chart_theme = json!({
        "fontRole": "sans",
        "series": ["ink", "#10b981"],
        "actualColor": "ink",
        "forecastColor": "#93c5fd",
        "positiveColor": "#166534",
        "negativeColor": "#991b1b",
        "mutedBarColor": "#a1a1a1",
        "axisColor": "border",
        "gridColor": "border",
        "labelColor": "ink",
        "mutedLabelColor": "#94a3b8",
        "forecastZoneFill": "#f1f5f9",
        "legendCardFill": "#ffffff",
        "legendCardBorder": "border",
        "calloutFill": "bg",
        "referenceLineColor": "#94a3b8",
        "markerHaloColor": "bg",
        "compactThresholds": { "narrowWidth": 280.0, "shortHeight": 180.0 },
        "minPlotSize": { "width": 70.0, "height": 45.0 },
        "typography": {
            "regular": { "tickSize": 8.0, "axisLabelSize": 8.5, "valueSize": 8.0, "legendSize": 8.0 },
            "compact": { "tickSize": 6.5, "axisLabelSize": 7.0, "valueSize": 6.5, "legendSize": 6.5 }
        }
    });
    doc["themes"]["light"]["chart"] = chart_theme.clone();
    doc["themes"]["dark"]["chart"] = chart_theme;

    let bound = bind_value(&doc, &fonts).unwrap();

    // Node 2: dark timelineBars inside dark box (Node 0=stack, Node 1=box, Node 2=chart).
    let BoundNode::Chart(tb_chart) = &bound.node(NodeId::new(2)).unwrap().kind else {
        panic!("expected dark timelineBars chart at node 2");
    };
    let ChartRenderSpec::TimelineBars(ref tb) = tb_chart.spec else {
        panic!("expected TimelineBars");
    };
    assert_eq!(tb.highlights.len(), 1);
    assert_eq!(tb.highlights[0].indices, vec![1]);
    assert_eq!(tb.highlights[0].color, rgba(0x22, 0xc5, 0x5e, 0xff)); // darkOnly
    assert_eq!(tb.highlights[0].label.as_deref(), Some("Spike"));
    assert_eq!(tb.chrome.value_axis, ChartVisibility::Hidden);
    assert_eq!(tb.chrome.tick_marks, ChartVisibility::Visible);
    assert_eq!(tb.chrome.tick_units, TickUnitMode::TopOnly);
    let ChartMark::LineOverlay(ref lo) = tb.marks[0] else {
        panic!("expected LineOverlay");
    };
    assert_eq!(lo.emphasis, SeriesEmphasis::Primary);
    assert_eq!(lo.marker_placement, Some(MarkerPlacement::Endpoints));

    // Node 3: varianceBridge.
    let BoundNode::Chart(vb_chart) = &bound.node(NodeId::new(3)).unwrap().kind else {
        panic!("expected varianceBridge at node 3");
    };
    let ChartRenderSpec::VarianceBridge(ref vb) = vb_chart.spec else {
        panic!("expected VarianceBridge");
    };
    assert_eq!(vb.steps[0].color, Some(rgba(0x25, 0x63, 0xeb, 0xff))); // light accent
    assert_eq!(vb.steps[1].color, Some(rgba(0xdc, 0x26, 0x26, 0xff)));
    assert_eq!(vb.chrome.axis_spine, ChartVisibility::Hidden);
    assert_eq!(vb.chrome.zero_baseline, ChartVisibility::Hidden);

    // Node 4: horizontalBars.
    let BoundNode::Chart(hb_chart) = &bound.node(NodeId::new(4)).unwrap().kind else {
        panic!("expected horizontalBars at node 4");
    };
    let ChartRenderSpec::HorizontalBars(ref hb) = hb_chart.spec else {
        panic!("expected HorizontalBars");
    };
    assert_eq!(hb.chrome.x_axis_position, XAxisPosition::Top);
    assert_eq!(hb.chrome.tick_marks, ChartVisibility::Visible);
    assert_eq!(hb.chrome.tick_units, TickUnitMode::TopOnly);

    // Node 5: xyLines.
    let BoundNode::Chart(xy_chart) = &bound.node(NodeId::new(5)).unwrap().kind else {
        panic!("expected xyLines at node 5");
    };
    let ChartRenderSpec::XyLines(ref xl) = xy_chart.spec else {
        panic!("expected XyLines");
    };
    assert_eq!(xl.series[0].emphasis, SeriesEmphasis::Muted);
    assert_eq!(xl.series[0].marker_placement, Some(MarkerPlacement::Last));
    assert_eq!(xl.chrome.x_axis, ChartVisibility::Hidden);
    assert_eq!(xl.chrome.gridlines, XyGridlinesMode::Horizontal);
    assert_eq!(xl.chrome.x_spine, ChartVisibility::Hidden);
    assert_eq!(xl.chrome.zero_baseline, XyZeroBaselineMode::Vertical);
    assert_eq!(xl.chrome.tick_marks, XyTickMarksMode::Y);
    assert_eq!(xl.chrome.x_axis_position, XAxisPosition::Top);
    assert_eq!(xl.chrome.tick_units, TickUnitMode::TopOnly);
}

#[test]
fn editorial_2b_pass2_binds_log10_xy_scales() {
    use crate::charts::ChartRenderSpec;
    use crate::spec::NumericScaleKind;

    let fonts = default_latin_fonts();
    let mut doc = two_theme_base_doc(json!([
        {
            "type": "page",
            "id": "log-scales-bind",
            "root": {
                "type": "stack",
                "children": [
                    {
                        "node": {
                            "type": "chart",
                            "spec": {
                                "type": "scatter",
                                "series": [{ "name": "S", "points": [{ "x": 1.0, "y": 10.0 }] }]
                            }
                        }
                    },
                    {
                        "node": {
                            "type": "chart",
                            "spec": {
                                "type": "scatter",
                                "xScale": "log10",
                                "yScale": "linear",
                                "series": [{ "name": "S", "points": [{ "x": 1.0, "y": -5.0 }] }]
                            }
                        }
                    },
                    {
                        "node": {
                            "type": "chart",
                            "spec": {
                                "type": "bubble",
                                "xScale": "linear",
                                "yScale": "log10",
                                "series": [{ "name": "B", "points": [{ "x": -2.0, "y": 5.0, "size": 10.0 }] }]
                            }
                        }
                    },
                    {
                        "node": {
                            "type": "chart",
                            "spec": {
                                "type": "xyLines",
                                "xScale": "log10",
                                "yScale": "log10",
                                "series": [{ "name": "L", "points": [{ "x": 1.0, "y": 2.0 }, { "x": 10.0, "y": 20.0 }] }]
                            }
                        }
                    }
                ]
            }
        }
    ]));
    let chart_theme = json!({
        "fontRole": "sans",
        "series": ["ink", "#10b981"],
        "actualColor": "ink",
        "forecastColor": "#93c5fd",
        "positiveColor": "#166534",
        "negativeColor": "#991b1b",
        "mutedBarColor": "#a1a1a1",
        "axisColor": "border",
        "gridColor": "border",
        "labelColor": "ink",
        "mutedLabelColor": "#94a3b8",
        "forecastZoneFill": "#f1f5f9",
        "legendCardFill": "#ffffff",
        "legendCardBorder": "border",
        "calloutFill": "bg",
        "referenceLineColor": "#94a3b8",
        "markerHaloColor": "bg",
        "compactThresholds": { "narrowWidth": 280.0, "shortHeight": 180.0 },
        "minPlotSize": { "width": 70.0, "height": 45.0 },
        "typography": {
            "regular": { "tickSize": 8.0, "axisLabelSize": 8.5, "valueSize": 8.0, "legendSize": 8.0 },
            "compact": { "tickSize": 6.5, "axisLabelSize": 7.0, "valueSize": 6.5, "legendSize": 6.5 }
        }
    });
    doc["themes"]["light"]["chart"] = chart_theme.clone();
    doc["themes"]["dark"]["chart"] = chart_theme;

    let bound = bind_value(&doc, &fonts).unwrap();

    let BoundNode::Chart(c1) = &bound.node(NodeId::new(1)).unwrap().kind else {
        panic!("expected default scatter at node 1");
    };
    let ChartRenderSpec::Scatter(ref s_def) = c1.spec else {
        panic!("expected Scatter");
    };
    assert_eq!(s_def.x_scale, NumericScaleKind::Linear);
    assert_eq!(s_def.y_scale, NumericScaleKind::Linear);

    let BoundNode::Chart(c2) = &bound.node(NodeId::new(2)).unwrap().kind else {
        panic!("expected semilog scatter at node 2");
    };
    let ChartRenderSpec::Scatter(ref s_semi) = c2.spec else {
        panic!("expected Scatter");
    };
    assert_eq!(s_semi.x_scale, NumericScaleKind::Log10);
    assert_eq!(s_semi.y_scale, NumericScaleKind::Linear);

    let BoundNode::Chart(c3) = &bound.node(NodeId::new(3)).unwrap().kind else {
        panic!("expected semilog bubble at node 3");
    };
    let ChartRenderSpec::Bubble(ref b_semi) = c3.spec else {
        panic!("expected Bubble");
    };
    assert_eq!(b_semi.x_scale, NumericScaleKind::Linear);
    assert_eq!(b_semi.y_scale, NumericScaleKind::Log10);

    let BoundNode::Chart(c4) = &bound.node(NodeId::new(4)).unwrap().kind else {
        panic!("expected loglog xyLines at node 4");
    };
    let ChartRenderSpec::XyLines(ref xl_log) = c4.spec else {
        panic!("expected XyLines");
    };
    assert_eq!(xl_log.x_scale, NumericScaleKind::Log10);
    assert_eq!(xl_log.y_scale, NumericScaleKind::Log10);
}

#[test]
fn lollipop_scenario_1_pass2_binds_bar_style_for_timeline_and_horizontal_bars() {
    use crate::charts::ChartRenderSpec;
    use crate::spec::BarStyle;

    let fonts = default_latin_fonts();
    let mut doc = two_theme_base_doc(json!([
        {
            "type": "page",
            "id": "lollipop-bind",
            "root": {
                "type": "stack",
                "children": [
                    {
                        "node": {
                            "type": "chart",
                            "spec": {
                                "type": "timelineBars",
                                "categories": ["Q1", "Q2"],
                                "values": [10.0, 20.0]
                            }
                        }
                    },
                    {
                        "node": {
                            "type": "chart",
                            "spec": {
                                "type": "timelineBars",
                                "style": "lollipop",
                                "categories": ["Q1", "Q2"],
                                "values": [10.0, 20.0]
                            }
                        }
                    },
                    {
                        "node": {
                            "type": "chart",
                            "spec": {
                                "type": "horizontalBars",
                                "categories": ["North", "South"],
                                "values": [40.0, -10.0]
                            }
                        }
                    },
                    {
                        "node": {
                            "type": "chart",
                            "spec": {
                                "type": "horizontalBars",
                                "style": "lollipop",
                                "categories": ["North", "South"],
                                "values": [40.0, -10.0]
                            }
                        }
                    }
                ]
            }
        }
    ]));
    let chart_theme = json!({
        "fontRole": "sans",
        "series": ["ink", "#10b981"],
        "actualColor": "ink",
        "forecastColor": "#93c5fd",
        "positiveColor": "#166534",
        "negativeColor": "#991b1b",
        "mutedBarColor": "#a1a1a1",
        "axisColor": "border",
        "gridColor": "border",
        "labelColor": "ink",
        "mutedLabelColor": "#94a3b8",
        "forecastZoneFill": "#f1f5f9",
        "legendCardFill": "#ffffff",
        "legendCardBorder": "border",
        "calloutFill": "bg",
        "referenceLineColor": "#94a3b8",
        "markerHaloColor": "bg",
        "compactThresholds": { "narrowWidth": 280.0, "shortHeight": 180.0 },
        "minPlotSize": { "width": 70.0, "height": 45.0 },
        "typography": {
            "regular": { "tickSize": 8.0, "axisLabelSize": 8.5, "valueSize": 8.0, "legendSize": 8.0 },
            "compact": { "tickSize": 6.5, "axisLabelSize": 7.0, "valueSize": 6.5, "legendSize": 6.5 }
        }
    });
    doc["themes"]["light"]["chart"] = chart_theme.clone();
    doc["themes"]["dark"]["chart"] = chart_theme;

    let bound = bind_value(&doc, &fonts).unwrap();

    let BoundNode::Chart(c1) = &bound.node(NodeId::new(1)).unwrap().kind else {
        panic!("expected default timelineBars at node 1");
    };
    let ChartRenderSpec::TimelineBars(ref tb_bar) = c1.spec else {
        panic!("expected TimelineBars");
    };
    assert_eq!(tb_bar.style, BarStyle::Bar);

    let BoundNode::Chart(c2) = &bound.node(NodeId::new(2)).unwrap().kind else {
        panic!("expected lollipop timelineBars at node 2");
    };
    let ChartRenderSpec::TimelineBars(ref tb_lolli) = c2.spec else {
        panic!("expected TimelineBars");
    };
    assert_eq!(tb_lolli.style, BarStyle::Lollipop);

    let BoundNode::Chart(c3) = &bound.node(NodeId::new(3)).unwrap().kind else {
        panic!("expected default horizontalBars at node 3");
    };
    let ChartRenderSpec::HorizontalBars(ref hb_bar) = c3.spec else {
        panic!("expected HorizontalBars");
    };
    assert_eq!(hb_bar.style, BarStyle::Bar);

    let BoundNode::Chart(c4) = &bound.node(NodeId::new(4)).unwrap().kind else {
        panic!("expected lollipop horizontalBars at node 4");
    };
    let ChartRenderSpec::HorizontalBars(ref hb_lolli) = c4.spec else {
        panic!("expected HorizontalBars");
    };
    assert_eq!(hb_lolli.style, BarStyle::Lollipop);
}
