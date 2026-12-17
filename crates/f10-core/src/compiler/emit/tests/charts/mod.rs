//! Pass 4 chart PDF and debug X-ray emission tests.

use super::*;

mod debug;
mod horizontal;
mod polar;
mod primitives;
mod sankey;
mod treemap;
mod vertical;
mod xy;

fn s20_chart_themes(include_cjk: bool) -> Value {
    let mut themes = base_themes();
    let role = if include_cjk {
        themes["light"]["fonts"]["cjk"] = json!(["Instrument Sans", "Test CJK"]);
        "cjk"
    } else {
        "sans"
    };
    themes["light"]["chart"] = json!({
        "fontRole": role,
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
    let dark_fonts = if include_cjk {
        json!({
            "sans": ["Instrument Sans"],
            "cjk": ["Instrument Sans", "Test CJK"]
        })
    } else {
        json!({ "sans": ["Instrument Sans"] })
    };
    themes["dark"] = json!({
        "colors": {
            "bg": "#0f172a",
            "surface": "#1e293b",
            "ink": "#f8fafc",
            "muted": "#94a3b8",
            "accent": "#38bdf8",
            "border": "#334155"
        },
        "fonts": dark_fonts,
        "textStyles": {
            "body": {
                "fontRole": "sans",
                "size": 10.0,
                "weight": 400,
                "leading": 14.0,
                "color": "ink"
            }
        },
        "tableStyles": {},
        "chart": {
            "fontRole": role,
            "series": ["accent", "#34d399"],
            "actualColor": "accent",
            "forecastColor": "#818cf8",
            "positiveColor": "#4ade80",
            "negativeColor": "#f87171",
            "mutedBarColor": "#737373",
            "axisColor": "border",
            "gridColor": "#1e293b",
            "labelColor": "ink",
            "mutedLabelColor": "muted",
            "forecastZoneFill": "#1e293b99",
            "legendCardFill": "#0f172ae6",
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
        }
    });
    themes
}
