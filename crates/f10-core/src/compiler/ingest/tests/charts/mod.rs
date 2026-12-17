//! Pass 1 chart theme, preset, and overlay-mark validation tests.

use super::*;

mod horizontal;
mod lines;
mod marks;
mod polar;
mod sankey;
mod stacked_area;
mod treemap;
mod vertical_bars;
mod xy;

fn sample_chart_theme_json() -> Value {
    json!({
        "fontRole": "sans",
        "series": ["accent", "#10b981"],
        "actualColor": "accent",
        "forecastColor": "#93c5fd",
        "positiveColor": "#166534",
        "negativeColor": "#991b1b",
        "mutedBarColor": "#a1a1a1",
        "axisColor": "ink",
        "gridColor": "lightOnly",
        "labelColor": "ink",
        "mutedLabelColor": "#475569",
        "forecastZoneFill": "#f1f5f9b4",
        "legendCardFill": "#ffffffeb",
        "legendCardBorder": "#cbd5e1",
        "calloutFill": "#ffffff",
        "referenceLineColor": "#64748b",
        "markerHaloColor": "#ffffff",
        "compactThresholds": { "narrowWidth": 300.0, "shortHeight": 190.0 },
        "minPlotSize": { "width": 80.0, "height": 50.0 },
        "typography": {
            "regular": { "tickSize": 8.5, "axisLabelSize": 9.0, "valueSize": 8.5, "legendSize": 8.5 },
            "compact": { "tickSize": 7.0, "axisLabelSize": 7.5, "valueSize": 7.0, "legendSize": 7.0 }
        }
    })
}

fn chart_doc_base() -> Value {
    let mut doc = base_doc();
    doc["themes"]["light"]["chart"] = sample_chart_theme_json();
    // `dark` deliberately omits `chart` initially so we can test scoped MISSING_CHART_THEME.
    doc["themes"]["unused"] = json!({
        "colors": { "ink": "#111827", "accent": "#2563eb", "lightOnly": "#e5e7eb" },
        "fonts": { "sans": ["Instrument Sans"] },
        "textStyles": {},
        "tableStyles": {},
        "chart": sample_chart_theme_json()
    });
    doc["pages"][0]["root"] = json!({
        "type": "chart",
        "label": "rev-chart",
        "spec": {
            "type": "timelineBars",
            "categories": ["FY22", "FY23", "FY24E"],
            "values": [100.0, -0.0, 150.0],
            "forecastStart": 2,
            "actualColor": "accent",
            "forecastColor": "#93c5fdcc",
            "actualLabel": "Actual",
            "forecastLabel": "Forecast",
            "axisLabel": "Revenue ($M)",
            "valueFmt": "${:.0f}M",
            "yLim": { "min": 0.0, "max": 200.0 },
            "legendLoc": "upperLeft",
            "legendNcol": 2
        }
    });
    doc
}
