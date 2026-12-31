//! Pass 3 single-source-of-truth `ChartNumericText` provenance invariant tests across all 18
//! chart presets, `lineOverlay`, overrides, and `ChartRole::Chrome`.

use serde_json::{Value, json};

use crate::charts::scene::{ChartNumericText, NumericSlot};
use crate::charts::{ChartPrimitive, ChartScene, ChartTag, ChartText};
use crate::compiler::bind::bind_document;
use crate::compiler::ingest::ingest_json;
use crate::compiler::layout::{LaidOutNodeKind, layout_document};
use crate::format::{NumericSignMode, ValueFormatSpec};
use crate::images::ImageAssets;

use super::bundled_latin_fonts;

fn chart_themes_json() -> Value {
    json!({
        "light": {
            "colors": {
                "bg": "#ffffff",
                "surface": "#f3f4f6",
                "ink": "#111827",
                "muted": "#6b7280",
                "accent": "#2563eb",
                "border": "#e5e7eb"
            },
            "fonts": {
                "sans": ["Instrument Sans"],
                "mono": ["JetBrains Mono"]
            },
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
                "fontRole": "sans",
                "series": ["#2563eb", "#dc2626", "#16a34a", "#f59e0b"],
                "actualColor": "#2563eb",
                "forecastColor": "#93c5fd",
                "positiveColor": "#16a34a",
                "negativeColor": "#dc2626",
                "mutedBarColor": "#94a3b8",
                "axisColor": "#111827",
                "gridColor": "#d1d5db",
                "labelColor": "#111827",
                "mutedLabelColor": "#6b7280",
                "forecastZoneFill": "#f3f4f6",
                "legendCardFill": "#ffffff",
                "legendCardBorder": "#111827",
                "calloutFill": "#fffbeb",
                "referenceLineColor": "#dc2626",
                "markerHaloColor": "#ffffff",
                "compactThresholds": { "narrowWidth": 150.0, "shortHeight": 90.0 },
                "minPlotSize": { "width": 50.0, "height": 30.0 },
                "typography": {
                    "regular": { "tickSize": 8.0, "axisLabelSize": 8.5, "valueSize": 8.0, "legendSize": 8.0 },
                    "compact": { "tickSize": 7.0, "axisLabelSize": 7.5, "valueSize": 7.0, "legendSize": 7.0 }
                }
            }
        }
    })
}

fn compile_chart_scene(spec: Value, w: f32, h: f32) -> ChartScene {
    let fonts = bundled_latin_fonts();
    let images = ImageAssets::new();
    let doc_json = json!({
        "defaultPageSize": { "width": w, "height": h },
        "themes": chart_themes_json(),
        "defaultTheme": "light",
        "pages": [{
            "type": "page",
            "id": "p1",
            "fill": { "type": "solid", "color": "#ffffff" },
            "root": {
                "type": "box",
                "width": w,
                "height": h,
                "child": {
                    "type": "chart",
                    "id": "c",
                    "spec": spec
                }
            }
        }]
    });
    let validated = ingest_json(&doc_json.to_string()).unwrap();
    let bound = bind_document(validated, &fonts, &images).unwrap();
    let output = layout_document(&bound, &fonts).unwrap();
    assert!(
        output.diagnostics.is_empty(),
        "unexpected compile diagnostics: {:?}",
        output.diagnostics
    );
    let node_id = bound.pages[0].node_by_element_id["c"];
    let laid = output.layout.node(node_id).unwrap();
    let LaidOutNodeKind::Chart(scene) = &laid.kind else {
        panic!("expected LaidOutNodeKind::Chart");
    };
    (**scene).clone()
}

fn walk_texts<'a>(
    prims: &'a [ChartPrimitive],
    in_chrome: bool,
    out: &mut Vec<(&'a ChartText, bool)>,
) {
    for prim in prims {
        match prim {
            ChartPrimitive::Text(t) => out.push((t, in_chrome)),
            ChartPrimitive::ClipRect { children, .. } => walk_texts(children, in_chrome, out),
            ChartPrimitive::Tagged { tag, children } => {
                let chrome = in_chrome || matches!(tag, ChartTag::Chrome { .. });
                walk_texts(children, chrome, out);
            }
            ChartPrimitive::Rect { .. }
            | ChartPrimitive::Line { .. }
            | ChartPrimitive::Path { .. }
            | ChartPrimitive::Polygon { .. }
            | ChartPrimitive::Circle { .. } => {}
        }
    }
}

/// Asserts zero Pass 3 content drift (`numeric.format().unwrap() == text.content`) and
/// `numeric.is_none()` on all `ChartTag::Chrome` texts; returns `(numeric_count, texts)`.
fn assert_scene_provenance_invariants<'a>(
    label: &str,
    scene: &'a ChartScene,
) -> (usize, Vec<(&'a ChartText, bool)>) {
    let mut texts = Vec::new();
    walk_texts(&scene.primitives, false, &mut texts);
    let mut numeric_count = 0_usize;
    for &(text, in_chrome) in &texts {
        if in_chrome {
            assert!(
                text.numeric.is_none(),
                "{label}: chrome text {:?} must have numeric = None, got {:?}",
                text.content,
                text.numeric
            );
        }
        if let Some(num) = text.numeric.as_deref() {
            let formatted = num.format().unwrap_or_else(|e| {
                panic!(
                    "{label}: numeric.format() failed for {:?}: {e:?}",
                    text.content
                )
            });
            assert_eq!(
                formatted, text.content,
                "{label}: Pass 3 content drift between numeric.format() and text.content"
            );
            numeric_count += 1;
        }
    }
    (numeric_count, texts)
}

#[test]
fn chart_numeric_text_compatibility_equality_and_lerp_contracts() {
    let fmt_m = Some(ValueFormatSpec::parse("${:,.0f}M").unwrap());
    let fmt_b = Some(ValueFormatSpec::parse("${:,.0f}B").unwrap());
    let fmt_pct = Some(ValueFormatSpec::parse("{:.0%}").unwrap());

    let s_100 = ChartNumericText::bare(100.0, fmt_m.clone(), NumericSignMode::Standard).unwrap();
    let s_200 = ChartNumericText::bare(200.0, fmt_m.clone(), NumericSignMode::Standard).unwrap();
    let s_100_dup =
        ChartNumericText::bare(100.0, fmt_m.clone(), NumericSignMode::Standard).unwrap();
    let s_b = ChartNumericText::bare(200.0, fmt_b, NumericSignMode::Standard).unwrap();
    let s_delta =
        ChartNumericText::bare(-40.0, fmt_m.clone(), NumericSignMode::SignedDelta).unwrap();
    let s_delta_hi =
        ChartNumericText::bare(60.0, fmt_m.clone(), NumericSignMode::SignedDelta).unwrap();

    assert!(s_100.is_compatible(&s_200));
    assert!(s_100.values_equal(&s_100_dup));
    assert!(!s_100.values_equal(&s_200));
    assert!(!s_100.is_compatible(&s_b));
    assert!(!s_100.is_compatible(&s_delta));
    assert!(s_delta.is_compatible(&s_delta_hi));

    assert_eq!(s_100.format_lerped(&s_200, 0.5).unwrap().unwrap(), "$150M");
    assert_eq!(
        s_100.format_lerped(&s_100_dup, 0.5).unwrap().unwrap(),
        "$100M"
    );
    assert!(s_100.format_lerped(&s_b, 0.5).is_none());
    assert!(s_100.format_lerped(&s_delta, 0.5).is_none());

    // SignedDelta crossing zero.
    assert_eq!(
        s_delta.format_lerped(&s_delta_hi, 0.4).unwrap().unwrap(),
        "$0M"
    );
    assert_eq!(
        s_delta.format_lerped(&s_delta_hi, 0.5).unwrap().unwrap(),
        "+$10M"
    );

    // Prefix mismatch breaks compatibility; matching prefix preserves it.
    let prefixed_a = s_100.clone().with_prefix("Alpha: ");
    let prefixed_b = s_200.clone().with_prefix("Alpha: ");
    let prefixed_other = s_200.clone().with_prefix("Beta: ");
    assert!(prefixed_a.is_compatible(&prefixed_b));
    assert!(!prefixed_a.is_compatible(&prefixed_other));
    assert_eq!(
        prefixed_a.format_lerped(&prefixed_b, 0.5).unwrap().unwrap(),
        "Alpha: $150M"
    );

    // Dual-number Pair compatibility and independent interpolation.
    let pair_a = ChartNumericText::pair(
        String::new(),
        NumericSlot::new(100.0, fmt_m.clone(), NumericSignMode::Standard).unwrap(),
        " (".to_owned(),
        NumericSlot::new(0.25, fmt_pct.clone(), NumericSignMode::Standard).unwrap(),
        ")".to_owned(),
    );
    let pair_b = ChartNumericText::pair(
        String::new(),
        NumericSlot::new(200.0, fmt_m, NumericSignMode::Standard).unwrap(),
        " (".to_owned(),
        NumericSlot::new(0.50, fmt_pct, NumericSignMode::Standard).unwrap(),
        ")".to_owned(),
    );
    assert!(pair_a.is_compatible(&pair_b));
    assert!(!pair_a.is_compatible(&s_100));
    assert_eq!(pair_a.format().unwrap(), "$100M (25%)");
    assert_eq!(
        pair_a.format_lerped(&pair_b, 0.5).unwrap().unwrap(),
        "$150M (38%)"
    );
}

#[test]
fn pass3_numeric_provenance_covers_all_18_presets_line_overlay_and_overrides() {
    // 1. timelineBars — explicit yLim (premeasure path) AND auto-domain (cache-miss path) + lineOverlay + marks + valueLabels override.
    let tb_explicit = compile_chart_scene(
        json!({
            "type": "timelineBars",
            "categories": ["A", "B", "C"],
            "values": [100.0, 150.0, 200.0],
            "valueFmt": "${:,.0f}M",
            "yLim": [0.0, 260.0],
            "showValues": true,
            "valueLabels": [null, "CUSTOM", null],
            "marks": [
                {
                    "type": "lineOverlay",
                    "values": [40.0, 80.0, 120.0],
                    "axis": { "type": "primary" },
                    "showValues": true
                },
                { "type": "referenceLine", "value": 90.0, "label": "Target 90" },
                { "type": "band", "span": { "type": "value", "start": 20.0, "end": 60.0 }, "label": "Zone 20-60" },
                { "type": "pointMarker", "categoryIndex": 0, "value": 100.0, "label": "Peak" },
                { "type": "growthArrow", "startIndex": 0, "endIndex": 2, "startValue": 100.0, "endValue": 200.0, "label": "+100%" }
            ]
        }),
        420.0,
        240.0,
    );
    let (tb_num, tb_texts) =
        assert_scene_provenance_invariants("timelineBars explicit", &tb_explicit);
    // 2 non-overridden bar values + 3 lineOverlay values = 5 numeric labels.
    assert_eq!(
        tb_num, 5,
        "timelineBars explicit should tag 2 bar values + 3 lineOverlay values"
    );
    for authored in ["CUSTOM", "Target 90", "Zone 20-60", "Peak", "+100%"] {
        for &(t, _) in &tb_texts {
            if t.content == authored {
                assert!(
                    t.numeric.is_none(),
                    "override/mark label {authored:?} must have numeric = None"
                );
            }
        }
    }

    let tb_auto = compile_chart_scene(
        json!({
            "type": "timelineBars",
            "categories": ["A", "B"],
            "values": [10.0, 25.0],
            "showValues": true
        }),
        360.0,
        220.0,
    );
    let (tb_auto_num, _) = assert_scene_provenance_invariants("timelineBars auto", &tb_auto);
    assert_eq!(tb_auto_num, 2);

    // 2. horizontalBars — explicit xLim + auto-domain + valueLabels override.
    let hb_explicit = compile_chart_scene(
        json!({
            "type": "horizontalBars",
            "categories": ["North", "South"],
            "values": [98.0, -45.0],
            "xLim": [-100.0, 150.0],
            "showValues": true,
            "valueLabels": [null, "OVERRIDE"]
        }),
        380.0,
        200.0,
    );
    let (hb_num, hb_texts) =
        assert_scene_provenance_invariants("horizontalBars explicit", &hb_explicit);
    assert_eq!(hb_num, 1);
    assert!(
        hb_texts
            .iter()
            .any(|(t, _)| t.content == "OVERRIDE" && t.numeric.is_none())
    );

    let hb_auto = compile_chart_scene(
        json!({
            "type": "horizontalBars",
            "categories": ["North", "South"],
            "values": [40.0, 85.0],
            "showValues": true
        }),
        380.0,
        200.0,
    );
    let (hb_auto_num, _) = assert_scene_provenance_invariants("horizontalBars auto", &hb_auto);
    assert_eq!(hb_auto_num, 2);

    // 3. groupedBars — explicit yLim + auto-domain.
    let gb_explicit = compile_chart_scene(
        json!({
            "type": "groupedBars",
            "categories": ["Q1", "Q2"],
            "series": [
                { "name": "S1", "values": [40.0, 60.0], "valueLabels": [null, "OVR"] },
                { "name": "S2", "values": [55.0, 75.0] }
            ],
            "yLim": [0.0, 100.0],
            "showValues": true
        }),
        380.0,
        220.0,
    );
    let (gb_num, gb_texts) =
        assert_scene_provenance_invariants("groupedBars explicit", &gb_explicit);
    assert_eq!(gb_num, 3);
    assert!(
        gb_texts
            .iter()
            .any(|(t, _)| t.content == "OVR" && t.numeric.is_none())
    );

    let gb_auto = compile_chart_scene(
        json!({
            "type": "groupedBars",
            "categories": ["Q1", "Q2"],
            "series": [
                { "name": "S1", "values": [40.0, 60.0] },
                { "name": "S2", "values": [55.0, 75.0] }
            ],
            "showValues": true
        }),
        380.0,
        220.0,
    );
    let (gb_auto_num, _) = assert_scene_provenance_invariants("groupedBars auto", &gb_auto);
    assert_eq!(gb_auto_num, 4);

    // 4. groupedHorizontalBars — explicit xLim + auto-domain.
    let ghb_explicit = compile_chart_scene(
        json!({
            "type": "groupedHorizontalBars",
            "categories": ["Q1", "Q2"],
            "series": [
                { "name": "S1", "values": [40.0, 60.0] },
                { "name": "S2", "values": [55.0, 75.0] }
            ],
            "xLim": [0.0, 100.0],
            "showValues": true
        }),
        380.0,
        220.0,
    );
    let (ghb_num, _) =
        assert_scene_provenance_invariants("groupedHorizontalBars explicit", &ghb_explicit);
    assert_eq!(ghb_num, 4);

    let ghb_auto = compile_chart_scene(
        json!({
            "type": "groupedHorizontalBars",
            "categories": ["Q1", "Q2"],
            "series": [
                { "name": "S1", "values": [40.0, 60.0] },
                { "name": "S2", "values": [55.0, 75.0] }
            ],
            "showValues": true
        }),
        380.0,
        220.0,
    );
    let (ghb_auto_num, _) =
        assert_scene_provenance_invariants("groupedHorizontalBars auto", &ghb_auto);
    assert_eq!(ghb_auto_num, 4);

    // 5. stackedTimelineBars — segments + totals + endLabels: "nameAndValue" + totalLabels override.
    let stb = compile_chart_scene(
        json!({
            "type": "stackedTimelineBars",
            "categories": ["FY24", "FY25"],
            "series": [
                { "name": "Core", "values": [40.0, 50.0] },
                { "name": "Cloud", "values": [35.0, 45.0] }
            ],
            "yLim": [0.0, 120.0],
            "showTotals": true,
            "totalLabels": ["TOT_OVR", null],
            "segmentLabels": "fit",
            "endLabels": "nameAndValue",
            "legendLoc": "none"
        }),
        420.0,
        240.0,
    );
    let (stb_num, stb_texts) = assert_scene_provenance_invariants("stackedTimelineBars", &stb);
    assert!(
        stb_num >= 5,
        "expected segments + total + endLabels numeric provenance, got {stb_num}"
    );
    assert!(
        stb_texts
            .iter()
            .any(|(t, _)| t.content == "TOT_OVR" && t.numeric.is_none())
    );

    // 6. stackedHorizontalBars — segments + totals + totalLabels override.
    let shb = compile_chart_scene(
        json!({
            "type": "stackedHorizontalBars",
            "categories": ["FY24", "FY25"],
            "series": [
                { "name": "Core", "values": [40.0, 50.0] },
                { "name": "Cloud", "values": [35.0, 45.0] }
            ],
            "xLim": [0.0, 120.0],
            "showTotals": true,
            "totalLabels": [null, "SHB_OVR"],
            "segmentLabels": "fit",
            "legendLoc": "none"
        }),
        420.0,
        220.0,
    );
    let (shb_num, shb_texts) = assert_scene_provenance_invariants("stackedHorizontalBars", &shb);
    assert!(
        shb_num >= 3,
        "expected segment + non-overridden total numeric provenance, got {shb_num}"
    );
    assert!(
        shb_texts
            .iter()
            .any(|(t, _)| t.content == "SHB_OVR" && t.numeric.is_none())
    );

    // 7. varianceBridge — Total (Standard), Delta (SignedDelta), and valueLabel override.
    let vb = compile_chart_scene(
        json!({
            "type": "varianceBridge",
            "valueFmt": "${:,.0f}M",
            "steps": [
                { "label": "Start", "kind": "total", "value": 100.0 },
                { "label": "Price", "kind": "delta", "value": 30.0 },
                { "label": "Cost", "kind": "delta", "value": -20.0 },
                { "label": "Adj", "kind": "delta", "value": 5.0, "valueLabel": "MANUAL" },
                { "label": "End", "kind": "total", "value": 115.0 }
            ]
        }),
        420.0,
        220.0,
    );
    let (vb_num, vb_texts) = assert_scene_provenance_invariants("varianceBridge", &vb);
    assert_eq!(vb_num, 4);
    assert!(
        vb_texts
            .iter()
            .any(|(t, _)| t.content == "MANUAL" && t.numeric.is_none())
    );
    assert!(vb_texts.iter().any(|(t, _)| {
        t.content == "+$30M"
            && matches!(
                t.numeric.as_deref(),
                Some(ChartNumericText::Single { slot, .. }) if slot.sign_mode == NumericSignMode::SignedDelta
            )
    }));
    assert!(vb_texts.iter().any(|(t, _)| {
        t.content == "$100M"
            && matches!(
                t.numeric.as_deref(),
                Some(ChartNumericText::Single { slot, .. }) if slot.sign_mode == NumericSignMode::Standard
            )
    }));

    // 8. footballField — range low/high + point labels.
    let ff = compile_chart_scene(
        json!({
            "type": "footballField",
            "valueFmt": "${:,.0f}",
            "ranges": [
                { "label": "DCF", "low": 20.0, "high": 60.0 },
                { "label": "Spot", "low": 42.0, "high": 42.0 }
            ],
            "xLim": [0.0, 100.0]
        }),
        400.0,
        200.0,
    );
    let (ff_num, _) = assert_scene_provenance_invariants("footballField", &ff);
    assert_eq!(
        ff_num, 3,
        "footballField should tag low, high, and point values"
    );

    // 9. multiScenarioLines — endLabels: "nameAndValue".
    let msl = compile_chart_scene(
        json!({
            "type": "multiScenarioLines",
            "categories": ["Q1", "Q2", "Q3"],
            "series": [
                { "name": "Base", "values": [20.0, 40.0, 60.0] },
                { "name": "Bull", "values": [25.0, 55.0, 85.0] }
            ],
            "endLabels": "nameAndValue",
            "legendLoc": "none"
        }),
        400.0,
        220.0,
    );
    let (msl_num, _) = assert_scene_provenance_invariants("multiScenarioLines", &msl);
    assert_eq!(msl_num, 2);

    // 10. stackedArea — endLabels: "nameAndValue".
    let sa = compile_chart_scene(
        json!({
            "type": "stackedArea",
            "categories": ["Q1", "Q2", "Q3"],
            "series": [
                { "name": "Core", "values": [30.0, 40.0, 50.0] },
                { "name": "New", "values": [10.0, 20.0, 30.0] }
            ],
            "endLabels": "nameAndValue",
            "legendLoc": "none"
        }),
        400.0,
        220.0,
    );
    let (sa_num, _) = assert_scene_provenance_invariants("stackedArea", &sa);
    assert_eq!(sa_num, 2);

    // 11. xyLines — endLabels: "nameAndValue".
    let xyl = compile_chart_scene(
        json!({
            "type": "xyLines",
            "series": [
                {
                    "name": "Alpha",
                    "points": [{ "x": 1.0, "y": 20.0 }, { "x": 3.0, "y": 70.0 }]
                },
                {
                    "name": "Beta",
                    "points": [{ "x": 1.0, "y": 10.0 }, { "x": 3.0, "y": 35.0 }]
                }
            ],
            "endLabels": "nameAndValue",
            "legendLoc": "none"
        }),
        400.0,
        220.0,
    );
    let (xyl_num, _) = assert_scene_provenance_invariants("xyLines", &xyl);
    assert_eq!(xyl_num, 2);

    // 12. pie — single-line and multi-line `\n` slice labels (last leaf carries numeric).
    let pie = compile_chart_scene(
        json!({
            "type": "pie",
            "slices": [
                { "label": "North\nAmerica", "value": 60.0 },
                { "label": "Europe", "value": 40.0 }
            ],
            "sliceLabels": "nameAndPercent",
            "labelPlacement": "outside",
            "legendLoc": "none"
        }),
        380.0,
        240.0,
    );
    let (pie_num, pie_texts) = assert_scene_provenance_invariants("pie", &pie);
    assert_eq!(pie_num, 2);
    assert!(
        pie_texts
            .iter()
            .any(|(t, _)| t.content == "North" && t.numeric.is_none())
    );

    // 13. donut — slice labels carry numeric; `centerValue` has numeric = None.
    let donut = compile_chart_scene(
        json!({
            "type": "donut",
            "centerValue": "$100M",
            "centerLabel": "Total",
            "slices": [
                { "label": "Core", "value": 65.0 },
                { "label": "Cloud", "value": 35.0 }
            ],
            "sliceLabels": "nameAndValue",
            "valueFmt": "${:,.0f}M",
            "labelPlacement": "outside",
            "legendLoc": "none"
        }),
        380.0,
        240.0,
    );
    let (donut_num, donut_texts) = assert_scene_provenance_invariants("donut", &donut);
    assert_eq!(donut_num, 2);
    assert!(
        donut_texts
            .iter()
            .any(|(t, _)| t.content == "$100M" && t.numeric.is_none())
    );

    // 14. treemap — NameValueAndPercent emits Pair or split Single leaves.
    let tm = compile_chart_scene(
        json!({
            "type": "treemap",
            "valueFmt": "${:,.0f}M",
            "tileLabels": "nameValueAndPercent",
            "items": [
                { "label": "Alpha", "value": 100.0 },
                { "label": "Beta", "value": 300.0 }
            ]
        }),
        420.0,
        240.0,
    );
    let (tm_num, tm_texts) = assert_scene_provenance_invariants("treemap", &tm);
    assert!(tm_num >= 2);
    assert!(
        tm_texts
            .iter()
            .any(|(t, _)| matches!(t.numeric.as_deref(), Some(ChartNumericText::Pair { .. }))),
        "wide treemap tile with nameValueAndPercent should emit Pair provenance"
    );

    // 15. groupedTreemap — squarified AND columns (including narrow split & group totals).
    let gtm_sq = compile_chart_scene(
        json!({
            "type": "groupedTreemap",
            "tiling": "squarified",
            "valueFmt": "${:,.0f}M",
            "tileLabels": "nameValueAndPercent",
            "groupLabels": "nameAndValue",
            "groups": [
                {
                    "label": "Americas",
                    "items": [
                        { "label": "US", "value": 120.0 },
                        { "label": "CA", "value": 40.0 }
                    ]
                },
                {
                    "label": "EMEA",
                    "items": [
                        { "label": "UK", "value": 80.0 },
                        { "label": "DE", "value": 60.0 }
                    ]
                }
            ]
        }),
        440.0,
        260.0,
    );
    let (gtm_sq_num, _) = assert_scene_provenance_invariants("groupedTreemap squarified", &gtm_sq);
    assert!(gtm_sq_num >= 4);

    let gtm_cols = compile_chart_scene(
        json!({
            "type": "groupedTreemap",
            "tiling": "columns",
            "valueFmt": "${:,.0f}M",
            "tileLabels": "nameValueAndPercent",
            "groupLabels": "nameAndValue",
            "showGroupTotals": true,
            "groups": [
                {
                    "label": "Americas",
                    "items": [
                        { "label": "US", "value": 120.0 },
                        { "label": "CA", "value": 40.0 }
                    ]
                },
                {
                    "label": "EMEA",
                    "items": [
                        { "label": "UK", "value": 80.0 },
                        { "label": "DE", "value": 60.0 }
                    ]
                }
            ]
        }),
        280.0,
        240.0,
    );
    let (gtm_cols_num, _) = assert_scene_provenance_invariants("groupedTreemap columns", &gtm_cols);
    assert!(gtm_cols_num >= 4);

    // 16. sankey — NameValueAndPercent emits Pair provenance.
    let sk = compile_chart_scene(
        json!({
            "type": "sankey",
            "valueFmt": "${:,.0f}M",
            "nodeLabels": "nameValueAndPercent",
            "stages": [
                { "nodes": [{ "id": "rev", "label": "Revenue" }] },
                { "nodes": [{ "id": "cogs", "label": "COGS" }, { "id": "gp", "label": "Gross Profit" }] }
            ],
            "links": [
                { "source": "rev", "target": "cogs", "value": 100.0 },
                { "source": "rev", "target": "gp", "value": 300.0 }
            ]
        }),
        440.0,
        240.0,
    );
    let (sk_num, sk_texts) = assert_scene_provenance_invariants("sankey", &sk);
    assert_eq!(sk_num, 3);
    assert!(
        sk_texts
            .iter()
            .any(|(t, _)| matches!(t.numeric.as_deref(), Some(ChartNumericText::Pair { .. })))
    );

    // 17. scatter — authored point labels must have numeric = None.
    let sc = compile_chart_scene(
        json!({
            "type": "scatter",
            "series": [{
                "name": "Pts",
                "points": [
                    { "x": 10.0, "y": 20.0, "label": "P1" },
                    { "x": 40.0, "y": 70.0, "label": "P2" }
                ]
            }]
        }),
        360.0,
        220.0,
    );
    let (sc_num, _) = assert_scene_provenance_invariants("scatter", &sc);
    assert_eq!(
        sc_num, 0,
        "scatter authored point labels must never carry numeric provenance"
    );

    // 18. bubble — authored point labels must have numeric = None.
    let bb = compile_chart_scene(
        json!({
            "type": "bubble",
            "series": [{
                "name": "Bubbles",
                "points": [
                    { "x": 10.0, "y": 20.0, "size": 30.0, "label": "B1" },
                    { "x": 40.0, "y": 70.0, "size": 60.0, "label": "B2" }
                ]
            }]
        }),
        360.0,
        220.0,
    );
    let (bb_num, _) = assert_scene_provenance_invariants("bubble", &bb);
    assert_eq!(
        bb_num, 0,
        "bubble authored point labels must never carry numeric provenance"
    );
}
