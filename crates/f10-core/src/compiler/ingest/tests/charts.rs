//! Pass 1 chart theme and preset validation tests.

use super::*;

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

#[test]
fn s20_scenario_2_pass1_chart_and_chart_theme_fail_fast_validation_and_exact_paths() {
    // Baseline succeeds and normalizes `-0.0` to `+0.0`.
    let base = chart_doc_base();
    let validated = ingest_value(&base).unwrap();
    let root = validated.node(NodeId::new(0)).unwrap();
    assert_eq!(root.ast_path, "pages[0].root");
    assert_eq!(root.label.as_deref(), Some("rev-chart"));
    let ValidatedNode::Chart(ref chart) = root.kind else {
        panic!("expected ValidatedNode::Chart");
    };
    let crate::compiler::ingest::chart::ValidatedChartSpec::TimelineBars(ref tb) = chart.spec
    else {
        panic!("expected ValidatedChartSpec::TimelineBars");
    };
    assert_eq!(tb.values[1], 0.0);
    assert!(
        tb.values[1].is_sign_positive(),
        "-0.0 must normalize to +0.0"
    );

    // (a) `chart` node under a theme omitting `chart` -> MISSING_CHART_THEME at exact ast_path.
    let mut no_chart_root = base.clone();
    no_chart_root["themes"]["light"]
        .as_object_mut()
        .unwrap()
        .remove("chart");
    let err = ingest_value(&no_chart_root).unwrap_err();
    assert_eq!(err.code(), ErrorCode::MissingChartTheme);
    assert_eq!(err.ast_path(), Some("pages[0].root"));
    assert!(matches!(
        err,
        F10Error::MissingChartTheme { ref theme, .. } if theme == "light"
    ));

    // Scoped `box({ theme: "dark" })` where `dark` omits `chart` fails at child ast_path.
    let mut scoped_missing = base.clone();
    scoped_missing["pages"][0]["root"] = json!({
        "type": "box",
        "theme": "dark",
        "child": base["pages"][0]["root"].clone()
    });
    let err = ingest_value(&scoped_missing).unwrap_err();
    assert_eq!(err.code(), ErrorCode::MissingChartTheme);
    assert_eq!(err.ast_path(), Some("pages[0].root.child"));
    assert!(matches!(
        err,
        F10Error::MissingChartTheme { ref theme, .. } if theme == "dark"
    ));

    // (b) Eager validation of unused theme's `chart`: bad fontRole, empty series, non-positive minPlotSize/compactThresholds/typography, unknown color token.
    let mut bad_font_role = base.clone();
    bad_font_role["themes"]["unused"]["chart"]["fontRole"] = json!("missingRole");
    let err = ingest_value(&bad_font_role).unwrap_err();
    assert_eq!(err.code(), ErrorCode::UnknownFontRole);
    assert_eq!(err.ast_path(), Some("themes[\"unused\"].chart.fontRole"));

    let mut empty_series = base.clone();
    empty_series["themes"]["unused"]["chart"]["series"] = json!([]);
    let err = ingest_value(&empty_series).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidValue);
    assert_eq!(err.ast_path(), Some("themes[\"unused\"].chart.series"));

    let mut bad_min_plot = base.clone();
    bad_min_plot["themes"]["unused"]["chart"]["minPlotSize"]["width"] = json!(0.0);
    let err = ingest_value(&bad_min_plot).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidValue);
    assert_eq!(
        err.ast_path(),
        Some("themes[\"unused\"].chart.minPlotSize.width")
    );

    let mut bad_compact = base.clone();
    bad_compact["themes"]["unused"]["chart"]["compactThresholds"]["shortHeight"] = json!(-1.0);
    let err = ingest_value(&bad_compact).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidValue);
    assert_eq!(
        err.ast_path(),
        Some("themes[\"unused\"].chart.compactThresholds.shortHeight")
    );

    let mut bad_typo = base.clone();
    bad_typo["themes"]["unused"]["chart"]["typography"]["compact"]["valueSize"] = json!(0.0);
    let err = ingest_value(&bad_typo).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidValue);
    assert_eq!(
        err.ast_path(),
        Some("themes[\"unused\"].chart.typography.compact.valueSize")
    );

    let mut bad_color_tok = base.clone();
    bad_color_tok["themes"]["unused"]["chart"]["gridColor"] = json!("nopeToken");
    let err = ingest_value(&bad_color_tok).unwrap_err();
    assert_eq!(err.code(), ErrorCode::UnknownColorToken);
    assert_eq!(err.ast_path(), Some("themes[\"unused\"].chart.gridColor"));

    // (c) `timelineBars` structural/numeric/format errors -> INVALID_CHART with exact 0-based ast_path.
    let mut empty_cats = base.clone();
    empty_cats["pages"][0]["root"]["spec"]["categories"] = json!([]);
    let err = ingest_value(&empty_cats).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.categories"));

    let mut len_mismatch = base.clone();
    len_mismatch["pages"][0]["root"]["spec"]["values"] = json!([100.0, 200.0]);
    let err = ingest_value(&len_mismatch).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.values"));

    let mut bad_forecast = base.clone();
    bad_forecast["pages"][0]["root"]["spec"]["forecastStart"] = json!(3);
    let err = ingest_value(&bad_forecast).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.forecastStart"));

    let mut bad_ylim = base.clone();
    bad_ylim["pages"][0]["root"]["spec"]["yLim"] = json!({ "min": 100.0, "max": 100.0 });
    let err = ingest_value(&bad_ylim).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.yLim"));

    let mut overflow_ylim = base.clone();
    overflow_ylim["pages"][0]["root"]["spec"]["yLim"] = json!({ "min": -1e308, "max": 1e308 });
    let err = ingest_value(&overflow_ylim).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.yLim"));

    // Auto-domain (`yLim` omitted): zero-to-value span overflow and `showValues: true` headroom overflow.
    let mut overflow_auto_span = base.clone();
    overflow_auto_span["pages"][0]["root"]["spec"]
        .as_object_mut()
        .unwrap()
        .remove("yLim");
    overflow_auto_span["pages"][0]["root"]["spec"]
        .as_object_mut()
        .unwrap()
        .remove("forecastStart");
    overflow_auto_span["pages"][0]["root"]["spec"]["categories"] = json!(["A", "B"]);
    overflow_auto_span["pages"][0]["root"]["spec"]["values"] = json!([-1e308, 1e308]);
    overflow_auto_span["pages"][0]["root"]["spec"]["showValues"] = json!(false);
    let err = ingest_value(&overflow_auto_span).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.values"));

    let mut overflow_headroom = base.clone();
    overflow_headroom["pages"][0]["root"]["spec"]
        .as_object_mut()
        .unwrap()
        .remove("yLim");
    overflow_headroom["pages"][0]["root"]["spec"]
        .as_object_mut()
        .unwrap()
        .remove("forecastStart");
    overflow_headroom["pages"][0]["root"]["spec"]["categories"] = json!(["A"]);
    overflow_headroom["pages"][0]["root"]["spec"]["values"] = json!([1.7e308]);
    overflow_headroom["pages"][0]["root"]["spec"]["showValues"] = json!(true);
    let err = ingest_value(&overflow_headroom).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.values"));

    let mut bad_fmt = base.clone();
    bad_fmt["pages"][0]["root"]["spec"]["valueFmt"] = json!("{:.2q}");
    let err = ingest_value(&bad_fmt).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.valueFmt"));

    let mut pct_overflow = base.clone();
    pct_overflow["pages"][0]["root"]["spec"]["valueFmt"] = json!("{:.1%}");
    pct_overflow["pages"][0]["root"]["spec"]["values"] = json!([1.0, 1e308, 2.0]);
    let err = ingest_value(&pct_overflow).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.values[1]"));

    let mut unknown_actual_color = base.clone();
    unknown_actual_color["pages"][0]["root"]["spec"]["actualColor"] = json!("darkOnly");
    let err = ingest_value(&unknown_actual_color).unwrap_err();
    assert_eq!(err.code(), ErrorCode::UnknownColorToken);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.actualColor"));

    // (d) Control chars (before format/blank), blank strings, `legendNcol: 0`, and non-finite `values`/`yLim`.
    let mut ctrl_cat = base.clone();
    ctrl_cat["pages"][0]["root"]["spec"]["categories"][1] = json!("FY\n23");
    let err = ingest_value(&ctrl_cat).unwrap_err();
    assert_eq!(err.code(), ErrorCode::ControlCharacter);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.categories[1]"));

    let mut ctrl_axis = base.clone();
    ctrl_axis["pages"][0]["root"]["spec"]["axisLabel"] = json!("Rev\t($M)");
    let err = ingest_value(&ctrl_axis).unwrap_err();
    assert_eq!(err.code(), ErrorCode::ControlCharacter);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.axisLabel"));

    let mut ctrl_fmt = base.clone();
    ctrl_fmt["pages"][0]["root"]["spec"]["valueFmt"] = json!("{:.0f}\x07");
    let err = ingest_value(&ctrl_fmt).unwrap_err();
    assert_eq!(err.code(), ErrorCode::ControlCharacter);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.valueFmt"));

    let mut blank_cat = base.clone();
    blank_cat["pages"][0]["root"]["spec"]["categories"][0] = json!("   ");
    let err = ingest_value(&blank_cat).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidValue);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.categories[0]"));

    let mut blank_actual_label = base.clone();
    blank_actual_label["pages"][0]["root"]["spec"]["actualLabel"] = json!(" ");
    let err = ingest_value(&blank_actual_label).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidValue);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.actualLabel"));

    let mut zero_ncol = base.clone();
    zero_ncol["pages"][0]["root"]["spec"]["legendNcol"] = json!(0);
    let err = ingest_value(&zero_ncol).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidValue);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.legendNcol"));

    // Non-finite values and yLim via programmatic `validate_document`.
    let mut doc_nan: DocumentSpec = serde_json::from_value(base.clone()).unwrap();
    if let PageEntrySpec::Page(page) = &mut doc_nan.pages[0]
        && let Some(NodeSpec::Chart(chart)) = &mut page.root
    {
        let crate::spec::ChartSpec::TimelineBars(tb) = &mut chart.spec else {
            panic!("expected ChartSpec::TimelineBars");
        };
        tb.values[2] = f64::NAN;
    }
    let err = validate_document(&doc_nan).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidValue);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.values[2]"));

    let mut doc_inf_lim: DocumentSpec = serde_json::from_value(base).unwrap();
    if let PageEntrySpec::Page(page) = &mut doc_inf_lim.pages[0]
        && let Some(NodeSpec::Chart(chart)) = &mut page.root
    {
        let crate::spec::ChartSpec::TimelineBars(tb) = &mut chart.spec else {
            panic!("expected ChartSpec::TimelineBars");
        };
        tb.y_lim = Some(crate::spec::AxisLimitsSpec {
            min: 0.0,
            max: f64::INFINITY,
        });
    }
    let err = validate_document(&doc_inf_lim).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidValue);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.yLim.max"));
}

fn multi_scenario_doc_base() -> Value {
    let mut doc = chart_doc_base();
    doc["pages"][0]["root"] = json!({
        "type": "chart",
        "label": "scenarios",
        "spec": {
            "type": "multiScenarioLines",
            "categories": ["FY23", "FY24", "FY25E", "FY26E"],
            "series": [
                {
                    "name": "Historical",
                    "values": [95.0, -0.0, null, null],
                    "color": "ink",
                    "lineStyle": "solid",
                    "marker": "circle"
                },
                {
                    "name": "Bull",
                    "values": [null, 100.0, 125.0, 150.0],
                    "color": "#10b981",
                    "lineStyle": "dashed",
                    "marker": "auto"
                },
                {
                    "name": "Bear",
                    "values": [null, 100.0, 90.0, 80.0],
                    "marker": "none"
                }
            ],
            "forecastStart": 2,
            "axisLabel": "Revenue ($M)",
            "valueFmt": "${:.0f}M",
            "domainMode": "autoFit",
            "endLabels": "nameAndValue",
            "legendLoc": "none",
            "legendNcol": 2,
            "marks": [
                {
                    "type": "referenceLine",
                    "value": -0.0,
                    "label": "Baseline",
                    "color": "accent",
                    "lineStyle": "dashed"
                },
                {
                    "type": "callout",
                    "categoryIndex": 2,
                    "value": -0.0,
                    "text": "Inflection",
                    "color": "#ef4444"
                }
            ]
        }
    });
    doc
}

#[test]
fn s21_scenario_1_pass1_multi_scenario_lines_and_marks_validation_and_exact_paths() {
    use crate::compiler::ingest::chart::{ValidatedChartMark, ValidatedChartSpec};

    // 1. Valid multiScenarioLines + marks normalizes `-0.0 -> +0.0` everywhere.
    let base = multi_scenario_doc_base();
    let validated = ingest_value(&base).unwrap();
    let root = validated.node(NodeId::new(0)).unwrap();
    let ValidatedNode::Chart(ref chart) = root.kind else {
        panic!("expected ValidatedNode::Chart");
    };
    let ValidatedChartSpec::MultiScenarioLines(ref msl) = chart.spec else {
        panic!("expected ValidatedChartSpec::MultiScenarioLines");
    };
    assert_eq!(msl.series[0].values[1], Some(0.0));
    assert!(msl.series[0].values[1].unwrap().is_sign_positive());
    let ValidatedChartMark::ReferenceLine(ref rl) = msl.marks[0] else {
        panic!("expected ReferenceLine mark");
    };
    assert_eq!(rl.value, 0.0);
    assert!(rl.value.is_sign_positive());
    let ValidatedChartMark::Callout(ref co) = msl.marks[1] else {
        panic!("expected Callout mark");
    };
    assert_eq!(co.value, 0.0);
    assert!(co.value.is_sign_positive());

    // Valid timelineBars with marks also lowers cleanly and normalizes `-0.0`.
    let mut tb_with_marks = chart_doc_base();
    tb_with_marks["pages"][0]["root"]["spec"]["marks"] = json!([
        { "type": "referenceLine", "value": -0.0, "label": "Zero" },
        { "type": "callout", "categoryIndex": 1, "value": 100.0, "text": "Note" }
    ]);
    let tb_validated = ingest_value(&tb_with_marks).unwrap();
    let ValidatedNode::Chart(ref tb_chart) = tb_validated.node(NodeId::new(0)).unwrap().kind else {
        panic!("expected ValidatedNode::Chart");
    };
    let ValidatedChartSpec::TimelineBars(ref tb) = tb_chart.spec else {
        panic!("expected ValidatedChartSpec::TimelineBars");
    };
    assert_eq!(tb.marks.len(), 2);
    let ValidatedChartMark::ReferenceLine(ref tb_rl) = tb.marks[0] else {
        panic!("expected ReferenceLine");
    };
    assert!(tb_rl.value.is_sign_positive());

    // 2. Empty `categories` / `series`, mismatched `values.len()`, all-null series.
    let mut empty_cats = base.clone();
    empty_cats["pages"][0]["root"]["spec"]["categories"] = json!([]);
    let err = ingest_value(&empty_cats).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.categories"));

    let mut empty_series = base.clone();
    empty_series["pages"][0]["root"]["spec"]["series"] = json!([]);
    let err = ingest_value(&empty_series).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.series"));

    let mut len_mismatch = base.clone();
    len_mismatch["pages"][0]["root"]["spec"]["series"][1]["values"] = json!([100.0, 120.0]);
    let err = ingest_value(&len_mismatch).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.series[1].values"));

    let mut all_null = base.clone();
    all_null["pages"][0]["root"]["spec"]["series"][2]["values"] = json!([null, null, null, null]);
    let err = ingest_value(&all_null).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.series[2].values"));

    // 3. Out-of-range `forecastStart` and `callout.categoryIndex`.
    let mut bad_forecast = base.clone();
    bad_forecast["pages"][0]["root"]["spec"]["forecastStart"] = json!(4);
    let err = ingest_value(&bad_forecast).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.forecastStart"));

    let mut bad_callout_idx = base.clone();
    bad_callout_idx["pages"][0]["root"]["spec"]["marks"][1]["categoryIndex"] = json!(4);
    let err = ingest_value(&bad_callout_idx).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(
        err.ast_path(),
        Some("pages[0].root.spec.marks[1].categoryIndex")
    );

    let mut bad_tb_callout_idx = tb_with_marks.clone();
    bad_tb_callout_idx["pages"][0]["root"]["spec"]["marks"][1]["categoryIndex"] = json!(3);
    let err = ingest_value(&bad_tb_callout_idx).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(
        err.ast_path(),
        Some("pages[0].root.spec.marks[1].categoryIndex")
    );

    // 4. Control-char checks (before blank/format) and blank string rejections.
    let mut ctrl_series_name = base.clone();
    ctrl_series_name["pages"][0]["root"]["spec"]["series"][0]["name"] = json!("Hist\n24");
    let err = ingest_value(&ctrl_series_name).unwrap_err();
    assert_eq!(err.code(), ErrorCode::ControlCharacter);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.series[0].name"));

    let mut blank_series_name = base.clone();
    blank_series_name["pages"][0]["root"]["spec"]["series"][1]["name"] = json!("   ");
    let err = ingest_value(&blank_series_name).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidValue);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.series[1].name"));

    let mut ctrl_ref_label = base.clone();
    ctrl_ref_label["pages"][0]["root"]["spec"]["marks"][0]["label"] = json!("Target\t1");
    let err = ingest_value(&ctrl_ref_label).unwrap_err();
    assert_eq!(err.code(), ErrorCode::ControlCharacter);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.marks[0].label"));

    let mut blank_ref_label = base.clone();
    blank_ref_label["pages"][0]["root"]["spec"]["marks"][0]["label"] = json!(" ");
    let err = ingest_value(&blank_ref_label).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidValue);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.marks[0].label"));

    let mut ctrl_callout_text = base.clone();
    ctrl_callout_text["pages"][0]["root"]["spec"]["marks"][1]["text"] = json!("Peak\x07");
    let err = ingest_value(&ctrl_callout_text).unwrap_err();
    assert_eq!(err.code(), ErrorCode::ControlCharacter);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.marks[1].text"));

    let mut blank_callout_text = base.clone();
    blank_callout_text["pages"][0]["root"]["spec"]["marks"][1]["text"] = json!("  ");
    let err = ingest_value(&blank_callout_text).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidValue);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.marks[1].text"));

    // 5. Unknown color tokens on series & marks, and `legendNcol: 0`.
    let mut bad_series_color = base.clone();
    bad_series_color["pages"][0]["root"]["spec"]["series"][0]["color"] = json!("darkOnly");
    let err = ingest_value(&bad_series_color).unwrap_err();
    assert_eq!(err.code(), ErrorCode::UnknownColorToken);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.series[0].color"));

    let mut bad_ref_color = base.clone();
    bad_ref_color["pages"][0]["root"]["spec"]["marks"][0]["color"] = json!("missingToken");
    let err = ingest_value(&bad_ref_color).unwrap_err();
    assert_eq!(err.code(), ErrorCode::UnknownColorToken);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.marks[0].color"));

    let mut bad_callout_color = base.clone();
    bad_callout_color["pages"][0]["root"]["spec"]["marks"][1]["color"] = json!("missingToken");
    let err = ingest_value(&bad_callout_color).unwrap_err();
    assert_eq!(err.code(), ErrorCode::UnknownColorToken);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.marks[1].color"));

    let mut zero_ncol = base.clone();
    zero_ncol["pages"][0]["root"]["spec"]["legendNcol"] = json!(0);
    let err = ingest_value(&zero_ncol).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidValue);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.legendNcol"));

    // 6. Unformattable series value (`{:.1%}` on `1e308`), overflowing series domain, and overflowing mark domain.
    let mut pct_overflow_series = base.clone();
    pct_overflow_series["pages"][0]["root"]["spec"]["valueFmt"] = json!("{:.1%}");
    pct_overflow_series["pages"][0]["root"]["spec"]["series"][1]["values"][2] = json!(1e308);
    let err = ingest_value(&pct_overflow_series).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(
        err.ast_path(),
        Some("pages[0].root.spec.series[1].values[2]")
    );

    let mut overflow_series_domain = base.clone();
    overflow_series_domain["pages"][0]["root"]["spec"]["marks"] = json!([]);
    overflow_series_domain["pages"][0]["root"]["spec"]["series"][0]["values"] =
        json!([-1e308, 1e308, null, null]);
    let err = ingest_value(&overflow_series_domain).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.series"));

    let mut overflow_mark_domain = base.clone();
    overflow_mark_domain["pages"][0]["root"]["spec"]["marks"] = json!([
        { "type": "referenceLine", "value": -1e308 },
        { "type": "callout", "categoryIndex": 0, "value": 1e308, "text": "Huge" }
    ]);
    let err = ingest_value(&overflow_mark_domain).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.marks"));

    let mut overflow_tb_mark_domain = tb_with_marks;
    overflow_tb_mark_domain["pages"][0]["root"]["spec"]
        .as_object_mut()
        .unwrap()
        .remove("yLim");
    overflow_tb_mark_domain["pages"][0]["root"]["spec"]["marks"] = json!([
        { "type": "referenceLine", "value": -1e308 },
        { "type": "referenceLine", "value": 1e308 }
    ]);
    let err = ingest_value(&overflow_tb_mark_domain).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.marks"));

    // 7. Non-finite series and mark values via programmatic `validate_document`.
    let mut doc_nan_series: DocumentSpec = serde_json::from_value(base.clone()).unwrap();
    if let PageEntrySpec::Page(page) = &mut doc_nan_series.pages[0]
        && let Some(NodeSpec::Chart(chart)) = &mut page.root
    {
        let crate::spec::ChartSpec::MultiScenarioLines(msl) = &mut chart.spec else {
            panic!("expected MultiScenarioLines");
        };
        msl.series[1].values[3] = Some(f64::NAN);
    }
    let err = validate_document(&doc_nan_series).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidValue);
    assert_eq!(
        err.ast_path(),
        Some("pages[0].root.spec.series[1].values[3]")
    );

    let mut doc_inf_mark: DocumentSpec = serde_json::from_value(base).unwrap();
    if let PageEntrySpec::Page(page) = &mut doc_inf_mark.pages[0]
        && let Some(NodeSpec::Chart(chart)) = &mut page.root
    {
        let crate::spec::ChartSpec::MultiScenarioLines(msl) = &mut chart.spec else {
            panic!("expected MultiScenarioLines");
        };
        let crate::spec::ChartMarkSpec::Callout(co) = &mut msl.marks[1] else {
            panic!("expected Callout");
        };
        co.value = f64::INFINITY;
    }
    let err = validate_document(&doc_inf_mark).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidValue);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.marks[1].value"));
}

#[test]
fn s21_regression_pass1_auto_domain_parity_with_marks_resolving_degenerate_near_max_series() {
    use crate::charts::{ChartViewport, render_chart};
    use crate::compiler::bind::bind_document;
    use crate::fonts::FontSet;
    use crate::geometry::Pt;
    use crate::images::ImageAssets;
    use crate::text::TextShaper;
    use f10_fonts::DEFAULT_LATIN_FONTS;

    let mut fonts = FontSet::new();
    for bundled in DEFAULT_LATIN_FONTS {
        fonts.register(bundled.bytes).unwrap();
    }
    let shaper = TextShaper::new(&fonts);
    let images = ImageAssets::new();
    let vp =
        ChartViewport::new(Pt::new("w", 400.0).unwrap(), Pt::new("h", 240.0).unwrap()).unwrap();

    // 1. Constant near-max series `[1.65e308, 1.65e308]` alone is degenerate (+10% overflows f64::MAX),
    // but `referenceLine(1.5e308)` resolves the combined AutoFit domain `[1.5e308, 1.65e308]` cleanly!
    let mut near_max_plain = multi_scenario_doc_base();
    near_max_plain["pages"][0]["root"]["spec"] = json!({
        "type": "multiScenarioLines",
        "categories": ["Q1", "Q2"],
        "series": [{
            "name": "A",
            "values": [1.65e308, 1.65e308],
            "marker": "none"
        }],
        "domainMode": "autoFit",
        "endLabels": "name",
        "marks": [{ "type": "referenceLine", "value": 1.5e308 }]
    });
    let validated_plain = ingest_value(&near_max_plain)
        .expect("Pass 1 must accept constant near-max series resolved by mark extent");
    let bound_plain = bind_document(&validated_plain, &fonts, &images).unwrap();
    let crate::compiler::bind::BoundNode::Chart(ref chart_plain) =
        bound_plain.node(NodeId::new(0)).unwrap().kind
    else {
        panic!("expected BoundNode::Chart");
    };
    render_chart(&chart_plain.spec, vp, &chart_plain.theme, &shaper)
        .expect("Pass 3 must render the same near-max mark-resolved spec cleanly");

    // 2. Same with `{:.0%}`: `[1.65e306, 1.65e306]` alone would expand/snap above `f64::MAX / 100`,
    // whereas `referenceLine(1.5e306)` keeps combined domain & ticks formattable in `{:.0%}`.
    let mut near_max_pct = multi_scenario_doc_base();
    near_max_pct["pages"][0]["root"]["spec"] = json!({
        "type": "multiScenarioLines",
        "categories": ["Q1", "Q2"],
        "series": [{
            "name": "A",
            "values": [1.65e306, 1.65e306],
            "marker": "none"
        }],
        "valueFmt": "{:.0%}",
        "domainMode": "autoFit",
        "endLabels": "name",
        "marks": [{ "type": "referenceLine", "value": 1.5e306 }]
    });
    let validated_pct = ingest_value(&near_max_pct)
        .expect("Pass 1 must accept `{:.0%}` constant near-max series resolved by mark extent");
    let bound_pct = bind_document(&validated_pct, &fonts, &images).unwrap();
    let crate::compiler::bind::BoundNode::Chart(ref chart_pct) =
        bound_pct.node(NodeId::new(0)).unwrap().kind
    else {
        panic!("expected BoundNode::Chart");
    };
    render_chart(&chart_pct.spec, vp, &chart_pct.theme, &shaper)
        .expect("Pass 3 must render `{:.0%}` near-max mark-resolved spec cleanly");

    // 3. Error-path attribution parity:
    // - When series alone fails AND combined fails -> `...series`
    // - When series alone succeeds AND mark pushes combined domain into overflow -> `...marks`
    let mut both_fail_msl = near_max_plain.clone();
    both_fail_msl["pages"][0]["root"]["spec"]["series"][0]["values"] = json!([-1e308, 1e308]);
    both_fail_msl["pages"][0]["root"]["spec"]["marks"] =
        json!([{ "type": "referenceLine", "value": 0.0 }]);
    let err = ingest_value(&both_fail_msl).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.series"));

    let mut mark_causes_fail_msl = near_max_plain;
    mark_causes_fail_msl["pages"][0]["root"]["spec"]["series"][0]["values"] = json!([10.0, 20.0]);
    mark_causes_fail_msl["pages"][0]["root"]["spec"]["marks"] = json!([
        { "type": "referenceLine", "value": -1e308 },
        { "type": "referenceLine", "value": 1e308 }
    ]);
    let err = ingest_value(&mark_causes_fail_msl).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.marks"));

    // 4. Symmetric `timelineBars` attribution: values-caused overflow -> `...values`, mark-caused -> `...marks`.
    let mut tb_values_fail = chart_doc_base();
    tb_values_fail["pages"][0]["root"]["spec"]
        .as_object_mut()
        .unwrap()
        .remove("yLim");
    tb_values_fail["pages"][0]["root"]["spec"]["categories"] = json!(["A", "B"]);
    tb_values_fail["pages"][0]["root"]["spec"]["values"] = json!([-1e308, 1e308]);
    tb_values_fail["pages"][0]["root"]["spec"]["forecastStart"] = json!(1);
    tb_values_fail["pages"][0]["root"]["spec"]["showValues"] = json!(false);
    tb_values_fail["pages"][0]["root"]["spec"]["marks"] =
        json!([{ "type": "referenceLine", "value": 0.0 }]);
    let err = ingest_value(&tb_values_fail).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.values"));

    let mut tb_mark_fail = tb_values_fail;
    tb_mark_fail["pages"][0]["root"]["spec"]["values"] = json!([10.0, 20.0]);
    tb_mark_fail["pages"][0]["root"]["spec"]["marks"] = json!([
        { "type": "referenceLine", "value": -1e308 },
        { "type": "referenceLine", "value": 1e308 }
    ]);
    let err = ingest_value(&tb_mark_fail).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.marks"));
}

#[test]
fn stacked_timeline_bars_pass1_validation_and_exact_ast_paths() {
    use crate::compiler::ingest::chart::{ValidatedChartMark, ValidatedChartSpec};

    let mut base = chart_doc_base();
    base["pages"][0]["root"]["spec"] = json!({
        "type": "stackedTimelineBars",
        "categories": ["FY22", "FY23", "FY24E"],
        "series": [
            { "name": "Product", "values": [40.0, -0.0, 60.0], "color": "accent" },
            { "name": "Services", "values": [20.0, -10.0, 35.0], "color": "#10b981" },
            { "name": "Adj", "values": [-5.0, 0.0, -0.0] }
        ],
        "forecastStart": 2,
        "axisLabel": "Revenue ($M)",
        "valueFmt": "${:,.0f}M",
        "legendLoc": "top",
        "legendNcol": 3,
        "marks": [
            { "type": "referenceLine", "value": -0.0, "label": "Zero", "color": "ink" },
            { "type": "callout", "categoryIndex": 2, "value": 95.0, "text": "Target", "color": "#ef4444" }
        ]
    });

    // 1. Valid spec lowers cleanly, defaults `show_totals = true`, and normalizes `-0.0 -> +0.0`.
    let validated = ingest_value(&base).unwrap();
    let ValidatedNode::Chart(ref chart) = validated.node(NodeId::new(0)).unwrap().kind else {
        panic!("expected ValidatedNode::Chart");
    };
    let ValidatedChartSpec::StackedTimelineBars(ref stb) = chart.spec else {
        panic!("expected ValidatedChartSpec::StackedTimelineBars");
    };
    assert!(stb.show_totals);
    assert_eq!(stb.series[0].values[1], 0.0);
    assert!(stb.series[0].values[1].is_sign_positive());
    assert_eq!(stb.series[2].values[2], 0.0);
    assert!(stb.series[2].values[2].is_sign_positive());
    let ValidatedChartMark::ReferenceLine(ref rl) = stb.marks[0] else {
        panic!("expected ReferenceLine");
    };
    assert!(rl.value.is_sign_positive());

    // 2. Unknown field fails fast at JSON ingest.
    let mut unknown_field = base.clone();
    unknown_field["pages"][0]["root"]["spec"]["showValues"] = json!(true);
    let err = ingest_value(&unknown_field).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidJson);

    // 3. Empty/blank/control-char categories & series names, empty series, length mismatch.
    let mut empty_cats = base.clone();
    empty_cats["pages"][0]["root"]["spec"]["categories"] = json!([]);
    let err = ingest_value(&empty_cats).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.categories"));

    let mut blank_cat = base.clone();
    blank_cat["pages"][0]["root"]["spec"]["categories"][1] = json!("   ");
    let err = ingest_value(&blank_cat).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidValue);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.categories[1]"));

    let mut ctrl_cat = base.clone();
    ctrl_cat["pages"][0]["root"]["spec"]["categories"][0] = json!("FY\n22");
    let err = ingest_value(&ctrl_cat).unwrap_err();
    assert_eq!(err.code(), ErrorCode::ControlCharacter);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.categories[0]"));

    let mut empty_series = base.clone();
    empty_series["pages"][0]["root"]["spec"]["series"] = json!([]);
    let err = ingest_value(&empty_series).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.series"));

    let mut blank_name = base.clone();
    blank_name["pages"][0]["root"]["spec"]["series"][1]["name"] = json!("  ");
    let err = ingest_value(&blank_name).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidValue);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.series[1].name"));

    let mut ctrl_name = base.clone();
    ctrl_name["pages"][0]["root"]["spec"]["series"][0]["name"] = json!("Prod\tA");
    let err = ingest_value(&ctrl_name).unwrap_err();
    assert_eq!(err.code(), ErrorCode::ControlCharacter);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.series[0].name"));

    let mut len_mismatch = base.clone();
    len_mismatch["pages"][0]["root"]["spec"]["series"][1]["values"] = json!([10.0, 20.0]);
    let err = ingest_value(&len_mismatch).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.series[1].values"));

    // 4. Non-finite entry via programmatic `validate_document`.
    let mut doc_nan: DocumentSpec = serde_json::from_value(base.clone()).unwrap();
    if let PageEntrySpec::Page(page) = &mut doc_nan.pages[0]
        && let Some(NodeSpec::Chart(chart_node)) = &mut page.root
    {
        let crate::spec::ChartSpec::StackedTimelineBars(stb_mut) = &mut chart_node.spec else {
            panic!("expected StackedTimelineBars");
        };
        stb_mut.series[1].values[2] = f64::NAN;
    }
    let err = validate_document(&doc_nan).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidValue);
    assert_eq!(
        err.ast_path(),
        Some("pages[0].root.spec.series[1].values[2]")
    );

    // 5. Cumulative positive and negative f64 sum overflow -> exact `...series[s].values[i]`.
    let mut pos_overflow = base.clone();
    pos_overflow["pages"][0]["root"]["spec"]["valueFmt"] = json!("{:.0f}");
    pos_overflow["pages"][0]["root"]["spec"]["series"] = json!([
        { "name": "A", "values": [10.0, 1.0e308, 10.0] },
        { "name": "B", "values": [10.0, 1.0e308, 10.0] }
    ]);
    let err = ingest_value(&pos_overflow).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(
        err.ast_path(),
        Some("pages[0].root.spec.series[1].values[1]")
    );

    let mut neg_overflow = pos_overflow.clone();
    neg_overflow["pages"][0]["root"]["spec"]["series"] = json!([
        { "name": "A", "values": [-1.0e308, 0.0, 0.0] },
        { "name": "B", "values": [0.0, 0.0, 0.0] },
        { "name": "C", "values": [-1.0e308, 0.0, 0.0] }
    ]);
    let err = ingest_value(&neg_overflow).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(
        err.ast_path(),
        Some("pages[0].root.spec.series[2].values[0]")
    );

    // 6. `forecastStart`, `legendNcol`, `yLim`, `axisLabel`, and unknown color tokens.
    let mut bad_forecast = base.clone();
    bad_forecast["pages"][0]["root"]["spec"]["forecastStart"] = json!(3);
    let err = ingest_value(&bad_forecast).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.forecastStart"));

    let mut bad_ncol = base.clone();
    bad_ncol["pages"][0]["root"]["spec"]["legendNcol"] = json!(0);
    let err = ingest_value(&bad_ncol).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidValue);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.legendNcol"));

    let mut bad_ylim = base.clone();
    bad_ylim["pages"][0]["root"]["spec"]["yLim"] = json!({ "min": 50.0, "max": 50.0 });
    let err = ingest_value(&bad_ylim).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.yLim"));

    let mut huge_ylim = base.clone();
    huge_ylim["pages"][0]["root"]["spec"]["yLim"] = json!({ "min": -1.0e308, "max": 1.0e308 });
    let err = ingest_value(&huge_ylim).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.yLim"));

    let mut bad_color = base.clone();
    bad_color["pages"][0]["root"]["spec"]["series"][0]["color"] = json!("missingToken");
    let err = ingest_value(&bad_color).unwrap_err();
    assert_eq!(err.code(), ErrorCode::UnknownColorToken);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.series[0].color"));

    let mut blank_axis = base.clone();
    blank_axis["pages"][0]["root"]["spec"]["axisLabel"] = json!("  ");
    let err = ingest_value(&blank_axis).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidValue);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.axisLabel"));

    // 7. Invalid `valueFmt`, control char in `valueFmt`, and unconditional `net_totals[i]` check.
    let mut bad_fmt = base.clone();
    bad_fmt["pages"][0]["root"]["spec"]["valueFmt"] = json!("{:bad}");
    let err = ingest_value(&bad_fmt).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.valueFmt"));

    let mut ctrl_fmt = base.clone();
    ctrl_fmt["pages"][0]["root"]["spec"]["valueFmt"] = json!("{:.0f}\n");
    let err = ingest_value(&ctrl_fmt).unwrap_err();
    assert_eq!(err.code(), ErrorCode::ControlCharacter);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.valueFmt"));

    // Two individually formattable values whose net total exceeds `f64::MAX / 100.0` fail even with `showTotals: false` and explicit `yLim`.
    let mut bad_net_total = base.clone();
    bad_net_total["pages"][0]["root"]["spec"] = json!({
        "type": "stackedTimelineBars",
        "categories": ["Q1"],
        "series": [
            { "name": "A", "values": [1.0e306] },
            { "name": "B", "values": [1.0e306] }
        ],
        "valueFmt": "{:.0%}",
        "yLim": { "min": 0.0, "max": 1.0 },
        "showTotals": false
    });
    let err = ingest_value(&bad_net_total).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.series"));

    // Cancelling extreme positive & negative values yield `net_total == 0.0`, which passes under explicit `yLim`.
    let mut cancel_extremes = base.clone();
    cancel_extremes["pages"][0]["root"]["spec"] = json!({
        "type": "stackedTimelineBars",
        "categories": ["Q1"],
        "series": [
            { "name": "Pos", "values": [1.0e308] },
            { "name": "Neg", "values": [-1.0e308] }
        ],
        "valueFmt": "{:.0%}",
        "yLim": { "min": -1.0, "max": 1.0 },
        "showTotals": true
    });
    ingest_value(&cancel_extremes).expect("cancelling extremes with explicit yLim must pass");

    // 8. Two-step auto-domain overflow attribution: series+headroom -> `...series`, marks -> `...marks`.
    let mut series_domain_fail = base.clone();
    series_domain_fail["pages"][0]["root"]["spec"] = json!({
        "type": "stackedTimelineBars",
        "categories": ["Q1", "Q2"],
        "series": [
            { "name": "Pos", "values": [1.0e308, 0.0] },
            { "name": "Neg", "values": [0.0, -1.0e308] }
        ],
        "showTotals": false,
        "marks": [{ "type": "referenceLine", "value": 0.0 }]
    });
    let err = ingest_value(&series_domain_fail).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.series"));
    assert!(
        err.to_string().contains("`series`") && !err.to_string().contains("`values`"),
        "expected `series` field in error message, got: {err}"
    );

    // Headroom-only overflow (1.7e308 * 1.12 > f64::MAX) attributes to `...series` with field `series`.
    let mut headroom_fail = base.clone();
    headroom_fail["pages"][0]["root"]["spec"] = json!({
        "type": "stackedTimelineBars",
        "categories": ["Q1"],
        "series": [{ "name": "Pos", "values": [1.7e308] }],
        "showTotals": true
    });
    let err = ingest_value(&headroom_fail).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.series"));
    assert!(
        err.to_string().contains("`series`") && !err.to_string().contains("`values`"),
        "expected `series` field in headroom overflow message, got: {err}"
    );

    // Second-step `check_auto_domain_and_ticks` attribution when headroom passes (`showTotals: false`)
    // and marks are present, while nice-domain snapping of `1.7e308` overflows finite f64.
    let mut snap_overflow_with_mark = base.clone();
    snap_overflow_with_mark["pages"][0]["root"]["spec"] = json!({
        "type": "stackedTimelineBars",
        "categories": ["Q1"],
        "series": [{ "name": "Pos", "values": [1.7e308] }],
        "showTotals": false,
        "marks": [{ "type": "referenceLine", "value": 0.0 }]
    });
    let err = ingest_value(&snap_overflow_with_mark).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.series"));

    // Mark-caused auto-domain tick/span overflow attributes to `...marks`.
    let mut mark_domain_fail = base;
    mark_domain_fail["pages"][0]["root"]["spec"] = json!({
        "type": "stackedTimelineBars",
        "categories": ["Q1", "Q2"],
        "series": [{ "name": "A", "values": [10.0, 20.0] }],
        "marks": [
            { "type": "referenceLine", "value": -1.0e308 },
            { "type": "referenceLine", "value": 1.0e308 }
        ]
    });
    let err = ingest_value(&mark_domain_fail).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.marks"));
}

#[test]
fn grouped_bars_pass1_validation_and_exact_ast_paths() {
    use crate::compiler::ingest::chart::{ValidatedChartMark, ValidatedChartSpec};

    let mut base = chart_doc_base();
    base["pages"][0]["root"]["spec"] = json!({
        "type": "groupedBars",
        "categories": ["North", "South", "EMEA"],
        "series": [
            { "name": "FY23", "values": [40.0, -0.0, 60.0], "color": "accent" },
            { "name": "FY24", "values": [20.0, -10.0, -0.0], "color": "#10b981" }
        ],
        "axisLabel": "Revenue ($M)",
        "valueFmt": "${:,.0f}M",
        "legendLoc": "top",
        "legendNcol": 2,
        "marks": [
            { "type": "referenceLine", "value": -0.0, "label": "Zero", "color": "ink" },
            { "type": "callout", "categoryIndex": 2, "value": 60.0, "text": "Peak", "color": "#ef4444" }
        ]
    });

    // 1. Valid spec lowers cleanly, defaults `show_values = true`, and normalizes `-0.0 -> +0.0`.
    let validated = ingest_value(&base).unwrap();
    let ValidatedNode::Chart(ref chart) = validated.node(NodeId::new(0)).unwrap().kind else {
        panic!("expected ValidatedNode::Chart");
    };
    let ValidatedChartSpec::GroupedBars(ref gb) = chart.spec else {
        panic!("expected ValidatedChartSpec::GroupedBars");
    };
    assert!(gb.show_values);
    assert_eq!(gb.series[0].values[1], 0.0);
    assert!(gb.series[0].values[1].is_sign_positive());
    assert_eq!(gb.series[1].values[2], 0.0);
    assert!(gb.series[1].values[2].is_sign_positive());
    let ValidatedChartMark::ReferenceLine(ref rl) = gb.marks[0] else {
        panic!("expected ReferenceLine");
    };
    assert!(rl.value.is_sign_positive());

    // 2. Single-series (K == 1) passes.
    let mut k1 = base.clone();
    k1["pages"][0]["root"]["spec"] = json!({
        "type": "groupedBars",
        "categories": ["Q1"],
        "series": [{ "name": "Only", "values": [12.5] }]
    });
    assert!(ingest_value(&k1).is_ok());

    // 3. No cumulative stacking sum: two series holding 1e308 at same category with explicit yLim pass.
    let mut no_stack_sum = base.clone();
    no_stack_sum["pages"][0]["root"]["spec"] = json!({
        "type": "groupedBars",
        "categories": ["Q1"],
        "series": [
            { "name": "A", "values": [1.0e308] },
            { "name": "B", "values": [1.0e308] }
        ],
        "yLim": { "min": 0.0, "max": 1.5e308 }
    });
    assert!(ingest_value(&no_stack_sum).is_ok());

    // 4. Missing Theme.chart -> MISSING_CHART_THEME.
    let mut missing_theme = base.clone();
    missing_theme["themes"]["light"]
        .as_object_mut()
        .unwrap()
        .remove("chart");
    let err = ingest_value(&missing_theme).unwrap_err();
    assert_eq!(err.code(), ErrorCode::MissingChartTheme);
    assert_eq!(err.ast_path(), Some("pages[0].root"));

    // 5. Unknown fields (`forecastStart`, `showTotals`, `groups`) fail fast at JSON ingest.
    for unknown_key in ["forecastStart", "showTotals", "groups"] {
        let mut bad = base.clone();
        bad["pages"][0]["root"]["spec"][unknown_key] = json!(0);
        let err = ingest_value(&bad).unwrap_err();
        assert_eq!(err.code(), ErrorCode::InvalidJson);
    }

    // 6. Categories & series structural errors with exact astPaths.
    let mut empty_cats = base.clone();
    empty_cats["pages"][0]["root"]["spec"]["categories"] = json!([]);
    let err = ingest_value(&empty_cats).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.categories"));

    let mut blank_cat = base.clone();
    blank_cat["pages"][0]["root"]["spec"]["categories"][1] = json!("   ");
    let err = ingest_value(&blank_cat).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidValue);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.categories[1]"));

    let mut ctrl_cat = base.clone();
    ctrl_cat["pages"][0]["root"]["spec"]["categories"][0] = json!("No\nrth");
    let err = ingest_value(&ctrl_cat).unwrap_err();
    assert_eq!(err.code(), ErrorCode::ControlCharacter);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.categories[0]"));

    let mut empty_series = base.clone();
    empty_series["pages"][0]["root"]["spec"]["series"] = json!([]);
    let err = ingest_value(&empty_series).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.series"));

    let mut blank_name = base.clone();
    blank_name["pages"][0]["root"]["spec"]["series"][1]["name"] = json!("  ");
    let err = ingest_value(&blank_name).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidValue);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.series[1].name"));

    let mut ctrl_name = base.clone();
    ctrl_name["pages"][0]["root"]["spec"]["series"][0]["name"] = json!("FY\t23");
    let err = ingest_value(&ctrl_name).unwrap_err();
    assert_eq!(err.code(), ErrorCode::ControlCharacter);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.series[0].name"));

    let mut len_mismatch = base.clone();
    len_mismatch["pages"][0]["root"]["spec"]["series"][1]["values"] = json!([10.0, 20.0]);
    let err = ingest_value(&len_mismatch).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.series[1].values"));

    // 7. Non-finite entry via programmatic `validate_document`.
    let mut doc_nan: DocumentSpec = serde_json::from_value(base.clone()).unwrap();
    if let PageEntrySpec::Page(page) = &mut doc_nan.pages[0]
        && let Some(NodeSpec::Chart(chart_node)) = &mut page.root
    {
        let crate::spec::ChartSpec::GroupedBars(gb_mut) = &mut chart_node.spec else {
            panic!("expected GroupedBars");
        };
        gb_mut.series[1].values[2] = f64::NAN;
    }
    let err = validate_document(&doc_nan).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidValue);
    assert_eq!(
        err.ast_path(),
        Some("pages[0].root.spec.series[1].values[2]")
    );

    // 8. Unknown color token & malformed hex on series.color.
    let mut unknown_color = base.clone();
    unknown_color["pages"][0]["root"]["spec"]["series"][0]["color"] = json!("missingToken");
    let err = ingest_value(&unknown_color).unwrap_err();
    assert_eq!(err.code(), ErrorCode::UnknownColorToken);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.series[0].color"));

    let mut bad_hex = base.clone();
    bad_hex["pages"][0]["root"]["spec"]["series"][1]["color"] = json!("#zzzzzz");
    let err = ingest_value(&bad_hex).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidColor);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.series[1].color"));

    // 9. Blank/control-char axisLabel, invalid valueFmt, per-element valueFmt overflow.
    let mut blank_axis = base.clone();
    blank_axis["pages"][0]["root"]["spec"]["axisLabel"] = json!("   ");
    let err = ingest_value(&blank_axis).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidValue);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.axisLabel"));

    let mut ctrl_axis = base.clone();
    ctrl_axis["pages"][0]["root"]["spec"]["axisLabel"] = json!("Rev\n$M");
    let err = ingest_value(&ctrl_axis).unwrap_err();
    assert_eq!(err.code(), ErrorCode::ControlCharacter);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.axisLabel"));

    let mut bad_fmt = base.clone();
    bad_fmt["pages"][0]["root"]["spec"]["valueFmt"] = json!("{:bad}");
    let err = ingest_value(&bad_fmt).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.valueFmt"));

    let mut pct_overflow = base.clone();
    pct_overflow["pages"][0]["root"]["spec"] = json!({
        "type": "groupedBars",
        "categories": ["Q1", "Q2"],
        "series": [
            { "name": "A", "values": [1.0, 2.0] },
            { "name": "B", "values": [3.0, 1.0e307] }
        ],
        "valueFmt": "{:.0%}",
        "yLim": { "min": 0.0, "max": 100.0 }
    });
    let err = ingest_value(&pct_overflow).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(
        err.ast_path(),
        Some("pages[0].root.spec.series[1].values[1]")
    );

    // 10. yLim.min >= yLim.max, legendNcol == 0, out-of-range marks.
    let mut bad_ylim = base.clone();
    bad_ylim["pages"][0]["root"]["spec"]["yLim"] = json!({ "min": 50.0, "max": 50.0 });
    let err = ingest_value(&bad_ylim).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.yLim"));

    let mut zero_ncol = base.clone();
    zero_ncol["pages"][0]["root"]["spec"]["legendNcol"] = json!(0);
    let err = ingest_value(&zero_ncol).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidValue);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.legendNcol"));

    let mut oob_mark = base.clone();
    oob_mark["pages"][0]["root"]["spec"]["marks"] = json!([
        { "type": "callout", "categoryIndex": 3, "value": 10.0, "text": "OOB" }
    ]);
    let err = ingest_value(&oob_mark).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(
        err.ast_path(),
        Some("pages[0].root.spec.marks[0].categoryIndex")
    );

    // 11. Auto-domain span, headroom, nice-snap overflow -> `...series`; mark-caused -> `...marks`.
    let mut series_span_fail = base.clone();
    series_span_fail["pages"][0]["root"]["spec"] = json!({
        "type": "groupedBars",
        "categories": ["Q1", "Q2"],
        "series": [
            { "name": "Pos", "values": [1.0e308, 0.0] },
            { "name": "Neg", "values": [0.0, -1.0e308] }
        ],
        "showValues": false,
        "marks": [{ "type": "referenceLine", "value": 0.0 }]
    });
    let err = ingest_value(&series_span_fail).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.series"));
    assert!(err.to_string().contains("`series`"));

    let mut headroom_fail = base.clone();
    headroom_fail["pages"][0]["root"]["spec"] = json!({
        "type": "groupedBars",
        "categories": ["Q1"],
        "series": [{ "name": "Pos", "values": [1.7e308] }],
        "showValues": true
    });
    let err = ingest_value(&headroom_fail).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.series"));
    assert!(err.to_string().contains("`series`"));

    let mut snap_overflow_with_mark = base.clone();
    snap_overflow_with_mark["pages"][0]["root"]["spec"] = json!({
        "type": "groupedBars",
        "categories": ["Q1"],
        "series": [{ "name": "Pos", "values": [1.7e308] }],
        "showValues": false,
        "marks": [{ "type": "referenceLine", "value": 0.0 }]
    });
    let err = ingest_value(&snap_overflow_with_mark).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.series"));

    let mut mark_domain_fail = base;
    mark_domain_fail["pages"][0]["root"]["spec"] = json!({
        "type": "groupedBars",
        "categories": ["Q1", "Q2"],
        "series": [{ "name": "A", "values": [10.0, 20.0] }],
        "marks": [
            { "type": "referenceLine", "value": -1.0e308 },
            { "type": "referenceLine", "value": 1.0e308 }
        ]
    });
    let err = ingest_value(&mark_domain_fail).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.marks"));
}

#[test]
fn c02_scenario_1_and_7_theme_slots_and_variance_bridge_pass1_validation() {
    use crate::compiler::ingest::chart::ValidatedChartSpec;
    use crate::spec::BridgeStepKind;

    let base = chart_doc_base();

    // Scenario 1: unknown color tokens & invalid hex on positiveColor/negativeColor/mutedBarColor fail eagerly on unused theme.
    for slot in ["positiveColor", "negativeColor", "mutedBarColor"] {
        let mut unknown_tok = base.clone();
        unknown_tok["themes"]["unused"]["chart"][slot] = json!("missingToken");
        let err = ingest_value(&unknown_tok).unwrap_err();
        assert_eq!(err.code(), ErrorCode::UnknownColorToken);
        assert_eq!(
            err.ast_path(),
            Some(format!("themes[\"unused\"].chart.{slot}").as_str())
        );

        let mut bad_hex = base.clone();
        bad_hex["themes"]["unused"]["chart"][slot] = json!("#12345");
        let err = ingest_value(&bad_hex).unwrap_err();
        assert_eq!(err.code(), ErrorCode::InvalidColor);
        assert_eq!(
            err.ast_path(),
            Some(format!("themes[\"unused\"].chart.{slot}").as_str())
        );
    }

    // Valid varianceBridge baseline normalizes `-0.0` to `+0.0` and retains step kinds.
    let mut valid_doc = base.clone();
    valid_doc["pages"][0]["root"]["spec"] = json!({
        "type": "varianceBridge",
        "steps": [
            { "label": "FY25", "kind": "total", "value": 100.0 },
            { "label": "Flat", "kind": "delta", "value": -0.0 },
            { "label": "Vol", "kind": "delta", "value": 30.0 },
            { "label": "FY26", "kind": "total", "value": 130.0 }
        ],
        "totalColor": "accent",
        "positiveColor": "#166534",
        "negativeColor": "#991b1b",
        "totalLabel": "Totals",
        "positiveLabel": "Upside",
        "negativeLabel": "Downside",
        "axisLabel": "Revenue ($M)",
        "valueFmt": "${:,.0f}M",
        "legendLoc": "top",
        "legendNcol": 3,
        "marks": [
            { "type": "referenceLine", "value": 120.0, "label": "Target" },
            { "type": "callout", "categoryIndex": 3, "value": 130.0, "text": "Close" }
        ]
    });
    let validated = ingest_value(&valid_doc).unwrap();
    let ValidatedNode::Chart(ref chart) = validated.node(NodeId::new(0)).unwrap().kind else {
        panic!("expected ValidatedNode::Chart");
    };
    let ValidatedChartSpec::VarianceBridge(ref vb) = chart.spec else {
        panic!("expected ValidatedChartSpec::VarianceBridge");
    };
    assert_eq!(vb.steps.len(), 4);
    assert_eq!(vb.steps[0].kind, BridgeStepKind::Total);
    assert_eq!(vb.steps[1].kind, BridgeStepKind::Delta);
    assert_eq!(vb.steps[1].value, 0.0);
    assert!(vb.steps[1].value.is_sign_positive());
    assert!(vb.show_values);

    // 1. Empty `steps` -> InvalidChart at `...steps`.
    let mut empty = base.clone();
    empty["pages"][0]["root"]["spec"] = json!({ "type": "varianceBridge", "steps": [] });
    let err = ingest_value(&empty).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.steps"));

    // 2. Control character checked BEFORE blank on `steps[i].label`.
    let mut ctrl_label = base.clone();
    ctrl_label["pages"][0]["root"]["spec"] = json!({
        "type": "varianceBridge",
        "steps": [
            { "label": "FY25", "kind": "total", "value": 10.0 },
            { "label": "\t", "kind": "delta", "value": 5.0 }
        ]
    });
    let err = ingest_value(&ctrl_label).unwrap_err();
    assert_eq!(err.code(), ErrorCode::ControlCharacter);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.steps[1].label"));

    let mut blank_label = base.clone();
    blank_label["pages"][0]["root"]["spec"] = json!({
        "type": "varianceBridge",
        "steps": [{ "label": "   ", "kind": "total", "value": 10.0 }]
    });
    let err = ingest_value(&blank_label).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidValue);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.steps[0].label"));

    // 3. Non-finite `steps[i].value` via direct `DocumentSpec` ingest -> InvalidValue at `...steps[i].value`.
    let mut parsed_doc: crate::spec::DocumentSpec =
        serde_json::from_value(valid_doc.clone()).unwrap();
    let crate::spec::PageEntrySpec::Page(ref mut page0) = parsed_doc.pages[0];
    let Some(crate::spec::NodeSpec::Chart(ref mut chart_node)) = page0.root else {
        panic!("expected Chart node");
    };
    let crate::spec::ChartSpec::VarianceBridge(ref mut vb_mut) = chart_node.spec else {
        panic!("expected VarianceBridge");
    };
    vb_mut.steps[2].value = f64::NAN;
    let err = validate_document(&parsed_doc).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidValue);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.steps[2].value"));

    // 4. Cumulative `cursor + delta` f64 overflow -> InvalidChart at `...steps[1].value`.
    let mut overflow = base.clone();
    overflow["pages"][0]["root"]["spec"] = json!({
        "type": "varianceBridge",
        "steps": [
            { "label": "A", "kind": "total", "value": 1.0e308 },
            { "label": "B", "kind": "delta", "value": 1.0e308 }
        ]
    });
    let err = ingest_value(&overflow).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.steps[1].value"));

    // 5. Invalid `valueFmt` -> InvalidChart at `...valueFmt`; control char -> ControlCharacter.
    let mut bad_fmt = base.clone();
    bad_fmt["pages"][0]["root"]["spec"] = json!({
        "type": "varianceBridge",
        "steps": [{ "label": "A", "kind": "total", "value": 10.0 }],
        "valueFmt": "no-braces"
    });
    let err = ingest_value(&bad_fmt).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.valueFmt"));

    // 6. Eager `%` overflow even when `showValues: false` -> InvalidChart at `...steps[0].value`.
    let mut pct_overflow_delta = base.clone();
    pct_overflow_delta["pages"][0]["root"]["spec"] = json!({
        "type": "varianceBridge",
        "steps": [{ "label": "B", "kind": "delta", "value": 1.0e307 }],
        "valueFmt": "{:.0%}",
        "showValues": false
    });
    let err = ingest_value(&pct_overflow_delta).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.steps[0].value"));

    let mut pct_overflow_total = base.clone();
    pct_overflow_total["pages"][0]["root"]["spec"] = json!({
        "type": "varianceBridge",
        "steps": [{ "label": "A", "kind": "total", "value": 1.0e307 }],
        "valueFmt": "{:.0%}",
        "showValues": false
    });
    let err = ingest_value(&pct_overflow_total).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.steps[0].value"));

    // 7. Unknown color tokens on optional `totalColor` / `positiveColor` / `negativeColor`.
    for field in ["totalColor", "positiveColor", "negativeColor"] {
        let mut bad_color = base.clone();
        bad_color["pages"][0]["root"]["spec"] = json!({
            "type": "varianceBridge",
            "steps": [{ "label": "A", "kind": "total", "value": 10.0 }],
            field: "darkOnly"
        });
        let err = ingest_value(&bad_color).unwrap_err();
        assert_eq!(err.code(), ErrorCode::UnknownColorToken);
        assert_eq!(
            err.ast_path(),
            Some(format!("pages[0].root.spec.{field}").as_str())
        );
    }

    // 8. Eager blank/control-char checks on optional labels even when `legendLoc` is omitted.
    for field in ["totalLabel", "positiveLabel", "negativeLabel", "axisLabel"] {
        let mut blank = base.clone();
        blank["pages"][0]["root"]["spec"] = json!({
            "type": "varianceBridge",
            "steps": [{ "label": "A", "kind": "total", "value": 10.0 }],
            field: "   "
        });
        let err = ingest_value(&blank).unwrap_err();
        assert_eq!(err.code(), ErrorCode::InvalidValue);
        assert_eq!(
            err.ast_path(),
            Some(format!("pages[0].root.spec.{field}").as_str())
        );

        let mut ctrl = base.clone();
        ctrl["pages"][0]["root"]["spec"] = json!({
            "type": "varianceBridge",
            "steps": [{ "label": "A", "kind": "total", "value": 10.0 }],
            field: "Bad\nLine"
        });
        let err = ingest_value(&ctrl).unwrap_err();
        assert_eq!(err.code(), ErrorCode::ControlCharacter);
        assert_eq!(
            err.ast_path(),
            Some(format!("pages[0].root.spec.{field}").as_str())
        );
    }

    // 9. `callout.categoryIndex >= steps.len()` reports `` `steps` length `` (while `timelineBars` keeps `` `categories` length ``).
    let mut oob_callout = base.clone();
    oob_callout["pages"][0]["root"]["spec"] = json!({
        "type": "varianceBridge",
        "steps": [{ "label": "A", "kind": "total", "value": 10.0 }],
        "marks": [{ "type": "callout", "categoryIndex": 1, "value": 10.0, "text": "OOB" }]
    });
    let err = ingest_value(&oob_callout).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(
        err.ast_path(),
        Some("pages[0].root.spec.marks[0].categoryIndex")
    );
    assert!(
        err.to_string().contains("`steps` length (1)"),
        "expected `steps` length in error: {err}"
    );

    let mut tb_oob = base.clone();
    tb_oob["pages"][0]["root"]["spec"]["marks"] = json!([
        { "type": "callout", "categoryIndex": 3, "value": 10.0, "text": "OOB" }
    ]);
    let tb_err = ingest_value(&tb_oob).unwrap_err();
    assert!(
        tb_err.to_string().contains("`categories` length (3)"),
        "existing preset error text must remain `categories` length: {tb_err}"
    );

    // 10. `yLim.min >= yLim.max` and `legendNcol: 0`.
    let mut bad_ylim = base.clone();
    bad_ylim["pages"][0]["root"]["spec"] = json!({
        "type": "varianceBridge",
        "steps": [{ "label": "A", "kind": "total", "value": 10.0 }],
        "yLim": { "min": 20.0, "max": 20.0 }
    });
    let err = ingest_value(&bad_ylim).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.yLim"));

    let mut bad_ncol = base.clone();
    bad_ncol["pages"][0]["root"]["spec"] = json!({
        "type": "varianceBridge",
        "steps": [{ "label": "A", "kind": "total", "value": 10.0 }],
        "legendNcol": 0
    });
    let err = ingest_value(&bad_ncol).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidValue);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.legendNcol"));

    // 11. Auto-domain error attribution: step span/headroom -> `...steps`; mark-caused -> `...marks`.
    let mut step_span_fail = base.clone();
    step_span_fail["pages"][0]["root"]["spec"] = json!({
        "type": "varianceBridge",
        "steps": [
            { "label": "Hi", "kind": "total", "value": 1.0e308 },
            { "label": "Lo", "kind": "total", "value": -1.0e308 }
        ],
        "showValues": false,
        "marks": [{ "type": "referenceLine", "value": 0.0 }]
    });
    let err = ingest_value(&step_span_fail).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.steps"));

    let mut mark_domain_fail = base;
    mark_domain_fail["pages"][0]["root"]["spec"] = json!({
        "type": "varianceBridge",
        "steps": [
            { "label": "Start", "kind": "total", "value": 10.0 },
            { "label": "Delta", "kind": "delta", "value": 5.0 }
        ],
        "marks": [
            { "type": "referenceLine", "value": -1.0e308 },
            { "type": "referenceLine", "value": 1.0e308 }
        ]
    });
    let err = ingest_value(&mark_domain_fail).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.marks"));
}

#[test]
fn c03_scenario_8_horizontal_bars_and_grouped_horizontal_bars_pass1_validation() {
    use crate::compiler::ingest::chart::{ValidatedChartMark, ValidatedChartSpec};

    let base = chart_doc_base();

    // 1. Valid horizontalBars baseline normalizes `-0.0` to `+0.0`.
    let mut hb_valid = base.clone();
    hb_valid["pages"][0]["root"]["spec"] = json!({
        "type": "horizontalBars",
        "categories": ["Alpha", "Beta", "Gamma"],
        "values": [100.0, -0.0, -25.0],
        "highlightIndex": 0,
        "barColor": "#a1a1a1",
        "highlightColor": "accent",
        "barLabel": "Peers",
        "highlightLabel": "Focus",
        "axisLabel": "Revenue ($M)",
        "valueFmt": "${:,.0f}M",
        "legendLoc": "top",
        "legendNcol": 2,
        "marks": [
            { "type": "referenceLine", "value": -0.0, "label": "Zero", "color": "ink" },
            { "type": "callout", "categoryIndex": 2, "value": -25.0, "text": "Low" }
        ]
    });
    let validated = ingest_value(&hb_valid).unwrap();
    let ValidatedNode::Chart(ref chart) = validated.node(NodeId::new(0)).unwrap().kind else {
        panic!("expected Chart node");
    };
    let ValidatedChartSpec::HorizontalBars(ref hb) = chart.spec else {
        panic!("expected ValidatedChartSpec::HorizontalBars");
    };
    assert_eq!(hb.highlight_index, Some(0));
    assert_eq!(hb.values[1].to_bits(), 0.0_f64.to_bits());
    assert!(matches!(
        hb.marks[0],
        ValidatedChartMark::ReferenceLine(ref rl) if rl.value.to_bits() == 0.0_f64.to_bits()
    ));

    // 2. Zero 12% auto-domain headroom in Pass 1: 1.45e308 succeeds (snaps to [0, 1.5e308]),
    //    whereas 12% headroom (1.624e308 -> 2.0e308) would overflow finite f64.
    let mut no_headroom_ok = base.clone();
    no_headroom_ok["pages"][0]["root"]["spec"] = json!({
        "type": "horizontalBars",
        "categories": ["Max"],
        "values": [1.45e308],
        "showValues": true
    });
    assert!(ingest_value(&no_headroom_ok).is_ok());

    // 3. Unknown fields (`yLim`, `forecastStart`) rejected at serde boundary.
    for extra_key in ["yLim", "forecastStart"] {
        let mut bad = base.clone();
        bad["pages"][0]["root"]["spec"] = json!({
            "type": "horizontalBars",
            "categories": ["A"],
            "values": [10.0],
            extra_key: if extra_key == "yLim" { json!({ "min": 0.0, "max": 20.0 }) } else { json!(0) }
        });
        assert!(
            ingest_value(&bad).is_err(),
            "expected rejection for {extra_key}"
        );
    }

    // 4. highlightIndex >= categories.len() -> INVALID_CHART at `...highlightIndex`.
    let mut bad_hl = base.clone();
    bad_hl["pages"][0]["root"]["spec"] = json!({
        "type": "horizontalBars",
        "categories": ["A", "B"],
        "values": [10.0, 20.0],
        "highlightIndex": 2
    });
    let err = ingest_value(&bad_hl).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.highlightIndex"));

    // 5. Unused invalid highlightColor / highlightLabel eagerly validated even when highlightIndex == None.
    let mut bad_unused_color = base.clone();
    bad_unused_color["pages"][0]["root"]["spec"] = json!({
        "type": "horizontalBars",
        "categories": ["A"],
        "values": [10.0],
        "highlightColor": "missingToken"
    });
    let err = ingest_value(&bad_unused_color).unwrap_err();
    assert_eq!(err.code(), ErrorCode::UnknownColorToken);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.highlightColor"));

    let mut bad_unused_label = base.clone();
    bad_unused_label["pages"][0]["root"]["spec"] = json!({
        "type": "horizontalBars",
        "categories": ["A"],
        "values": [10.0],
        "highlightLabel": "   "
    });
    let err = ingest_value(&bad_unused_label).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidValue);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.highlightLabel"));

    // 6. Control char checked BEFORE blank / format rules (`CONTROL_CHARACTER`).
    let mut ctrl_label = base.clone();
    ctrl_label["pages"][0]["root"]["spec"] = json!({
        "type": "horizontalBars",
        "categories": ["A"],
        "values": [10.0],
        "barLabel": " \t "
    });
    let err = ingest_value(&ctrl_label).unwrap_err();
    assert_eq!(err.code(), ErrorCode::ControlCharacter);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.barLabel"));

    // 7. Eager valueFmt `%` overflow attributed to `...values[i]` even when `showValues: false`.
    let mut pct_overflow = base.clone();
    pct_overflow["pages"][0]["root"]["spec"] = json!({
        "type": "horizontalBars",
        "categories": ["Ok", "Huge"],
        "values": [0.5, 1.0e307],
        "valueFmt": "{:.0%}",
        "showValues": false
    });
    let err = ingest_value(&pct_overflow).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.values[1]"));

    // 8. Invalid xLim (`min >= max` and span overflow) attributed to `...xLim`.
    let mut bad_xlim = base.clone();
    bad_xlim["pages"][0]["root"]["spec"] = json!({
        "type": "horizontalBars",
        "categories": ["A"],
        "values": [10.0],
        "xLim": { "min": 50.0, "max": 50.0 }
    });
    let err = ingest_value(&bad_xlim).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.xLim"));
    assert!(err.to_string().contains("xLim"));

    let mut span_xlim = base.clone();
    span_xlim["pages"][0]["root"]["spec"] = json!({
        "type": "horizontalBars",
        "categories": ["A"],
        "values": [10.0],
        "xLim": { "min": -1.0e308, "max": 1.0e308 }
    });
    let err = ingest_value(&span_xlim).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.xLim"));

    // 9. Auto-domain overflow attribution: values vs marks.
    let mut data_overflow = base.clone();
    data_overflow["pages"][0]["root"]["spec"] = json!({
        "type": "horizontalBars",
        "categories": ["Lo", "Hi"],
        "values": [-1.0e308, 1.0e308],
        "marks": [{ "type": "referenceLine", "value": 0.0 }]
    });
    let err = ingest_value(&data_overflow).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.values"));

    let mut mark_overflow = base.clone();
    mark_overflow["pages"][0]["root"]["spec"] = json!({
        "type": "horizontalBars",
        "categories": ["A"],
        "values": [10.0],
        "marks": [
            { "type": "referenceLine", "value": -1.0e308 },
            { "type": "referenceLine", "value": 1.0e308 }
        ]
    });
    let err = ingest_value(&mark_overflow).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.marks"));

    let mut bad_ncol = base.clone();
    bad_ncol["pages"][0]["root"]["spec"] = json!({
        "type": "horizontalBars",
        "categories": ["A"],
        "values": [100.0],
        "legendNcol": 0
    });
    let err = ingest_value(&bad_ncol).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidValue);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.legendNcol"));

    // 10. groupedHorizontalBars valid baseline, zero headroom, `%` overflow -> `...series[s].values[v]`,
    //     invalid xLim, data-vs-mark overflow, legendNcol == 0, yLim rejection.
    let mut ghb_valid = base.clone();
    ghb_valid["pages"][0]["root"]["spec"] = json!({
        "type": "groupedHorizontalBars",
        "categories": ["Americas", "EMEA"],
        "series": [
            { "name": "FY25", "values": [40.0, -0.0], "color": "accent" },
            { "name": "FY26", "values": [60.0, 25.0] }
        ],
        "xLim": { "min": 0.0, "max": 80.0 },
        "legendNcol": 2
    });
    let ghb_val = ingest_value(&ghb_valid).unwrap();
    let ValidatedNode::Chart(ref gchart) = ghb_val.node(NodeId::new(0)).unwrap().kind else {
        panic!("expected Chart node");
    };
    let ValidatedChartSpec::GroupedHorizontalBars(ref ghb) = gchart.spec else {
        panic!("expected GroupedHorizontalBars");
    };
    assert_eq!(ghb.series[0].values[1].to_bits(), 0.0_f64.to_bits());

    let mut ghb_no_headroom = base.clone();
    ghb_no_headroom["pages"][0]["root"]["spec"] = json!({
        "type": "groupedHorizontalBars",
        "categories": ["Max"],
        "series": [{ "name": "S0", "values": [1.45e308] }],
        "showValues": true
    });
    assert!(ingest_value(&ghb_no_headroom).is_ok());

    let mut ghb_pct = base.clone();
    ghb_pct["pages"][0]["root"]["spec"] = json!({
        "type": "groupedHorizontalBars",
        "categories": ["R1", "R2"],
        "series": [
            { "name": "S0", "values": [0.1, 0.2] },
            { "name": "S1", "values": [0.3, 1.0e307] }
        ],
        "valueFmt": "{:.1%}",
        "showValues": false
    });
    let err = ingest_value(&ghb_pct).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(
        err.ast_path(),
        Some("pages[0].root.spec.series[1].values[1]")
    );

    let mut ghb_bad_xlim = base.clone();
    ghb_bad_xlim["pages"][0]["root"]["spec"] = json!({
        "type": "groupedHorizontalBars",
        "categories": ["R1"],
        "series": [{ "name": "S0", "values": [10.0] }],
        "xLim": { "min": 20.0, "max": 10.0 }
    });
    let err = ingest_value(&ghb_bad_xlim).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.xLim"));

    let mut ghb_data_ovf = base.clone();
    ghb_data_ovf["pages"][0]["root"]["spec"] = json!({
        "type": "groupedHorizontalBars",
        "categories": ["R1", "R2"],
        "series": [{ "name": "S0", "values": [-1.0e308, 1.0e308] }],
        "marks": [{ "type": "referenceLine", "value": 0.0 }]
    });
    let err = ingest_value(&ghb_data_ovf).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.series"));

    let mut ghb_mark_ovf = base.clone();
    ghb_mark_ovf["pages"][0]["root"]["spec"] = json!({
        "type": "groupedHorizontalBars",
        "categories": ["R1"],
        "series": [{ "name": "S0", "values": [10.0] }],
        "marks": [
            { "type": "referenceLine", "value": -1.0e308 },
            { "type": "referenceLine", "value": 1.0e308 }
        ]
    });
    let err = ingest_value(&ghb_mark_ovf).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.marks"));

    let mut ghb_ylim = base.clone();
    ghb_ylim["pages"][0]["root"]["spec"] = json!({
        "type": "groupedHorizontalBars",
        "categories": ["R1"],
        "series": [{ "name": "S0", "values": [10.0] }],
        "yLim": { "min": 0.0, "max": 20.0 }
    });
    assert!(ingest_value(&ghb_ylim).is_err());

    let mut ghb_ncol = base;
    ghb_ncol["pages"][0]["root"]["spec"] = json!({
        "type": "groupedHorizontalBars",
        "categories": ["R1"],
        "series": [{ "name": "S0", "values": [10.0] }],
        "legendNcol": 0
    });
    let err = ingest_value(&ghb_ncol).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidValue);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.legendNcol"));
}

#[test]
fn c04_scenario_2_football_field_pass1_validation_and_ast_paths() {
    use crate::compiler::ingest::chart::{ValidatedChartMark, ValidatedChartSpec};
    use crate::spec::{ChartSpec, DocumentSpec, NodeSpec, PageEntrySpec};

    let base = chart_doc_base();

    // 1. Valid baseline normalizes `-0.0` to `+0.0` on low/high/midpoint/marks.
    let mut valid = base.clone();
    valid["pages"][0]["root"]["spec"] = json!({
        "type": "footballField",
        "ranges": [
            { "label": "DCF", "low": -0.0, "high": 160.0, "midpoint": -0.0, "color": "accent" },
            { "label": "Spot", "low": -0.0, "high": -0.0 }
        ],
        "barColor": "#00356b",
        "midpointColor": "ink",
        "rangeLabel": "Valuation Range",
        "midpointLabel": "Midpoint",
        "axisLabel": "Share Price ($)",
        "valueFmt": "${:,.0f}",
        "domainMode": "autoFit",
        "legendLoc": "top",
        "legendNcol": 2,
        "marks": [
            { "type": "referenceLine", "value": -0.0, "label": "Zero", "color": "ink" },
            { "type": "callout", "categoryIndex": 1, "value": 0.0, "text": "Spot" }
        ]
    });
    let validated = ingest_value(&valid).unwrap();
    let ValidatedNode::Chart(ref chart) = validated.node(NodeId::new(0)).unwrap().kind else {
        panic!("expected Chart node");
    };
    let ValidatedChartSpec::FootballField(ref ff) = chart.spec else {
        panic!("expected ValidatedChartSpec::FootballField");
    };
    assert_eq!(ff.ranges[0].low.to_bits(), 0.0_f64.to_bits());
    assert_eq!(ff.ranges[0].midpoint.unwrap().to_bits(), 0.0_f64.to_bits());
    assert_eq!(ff.ranges[1].low.to_bits(), 0.0_f64.to_bits());
    assert_eq!(ff.ranges[1].high.to_bits(), 0.0_f64.to_bits());
    assert!(matches!(
        ff.marks[0],
        ValidatedChartMark::ReferenceLine(ref rl) if rl.value.to_bits() == 0.0_f64.to_bits()
    ));

    // Zero 12% headroom & AutoFit domain succeeds near f64 upper bound.
    let mut no_headroom = base.clone();
    no_headroom["pages"][0]["root"]["spec"] = json!({
        "type": "footballField",
        "ranges": [{ "label": "Max", "low": 1.0e308, "high": 1.45e308 }],
        "showValues": true
    });
    assert!(ingest_value(&no_headroom).is_ok());

    // 2. Empty ranges -> INVALID_CHART at `...ranges`.
    let mut empty = base.clone();
    empty["pages"][0]["root"]["spec"] = json!({
        "type": "footballField",
        "ranges": []
    });
    let err = ingest_value(&empty).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.ranges"));

    // 3. Control chars checked before blank on ranges[i].label, rangeLabel, midpointLabel (eager when unused), axisLabel.
    for (label_field, spec_obj, expected_path) in [
        (
            "ranges[0].label",
            json!({ "type": "footballField", "ranges": [{ "label": " \n ", "low": 1.0, "high": 2.0 }] }),
            "pages[0].root.spec.ranges[0].label",
        ),
        (
            "rangeLabel",
            json!({ "type": "footballField", "ranges": [{ "label": "A", "low": 1.0, "high": 2.0 }], "rangeLabel": " \t " }),
            "pages[0].root.spec.rangeLabel",
        ),
        (
            "midpointLabel",
            json!({ "type": "footballField", "ranges": [{ "label": "A", "low": 1.0, "high": 2.0 }], "midpointLabel": " \r " }),
            "pages[0].root.spec.midpointLabel",
        ),
        (
            "axisLabel",
            json!({ "type": "footballField", "ranges": [{ "label": "A", "low": 1.0, "high": 2.0 }], "axisLabel": " \x00 " }),
            "pages[0].root.spec.axisLabel",
        ),
    ] {
        let mut doc = base.clone();
        doc["pages"][0]["root"]["spec"] = spec_obj;
        let err = ingest_value(&doc).unwrap_err();
        assert_eq!(err.code(), ErrorCode::ControlCharacter, "{label_field}");
        assert_eq!(err.ast_path(), Some(expected_path), "{label_field}");
    }
    for (spec_obj, expected_path) in [
        (
            json!({ "type": "footballField", "ranges": [{ "label": "   ", "low": 1.0, "high": 2.0 }] }),
            "pages[0].root.spec.ranges[0].label",
        ),
        (
            json!({ "type": "footballField", "ranges": [{ "label": "A", "low": 1.0, "high": 2.0 }], "rangeLabel": "  " }),
            "pages[0].root.spec.rangeLabel",
        ),
        (
            json!({ "type": "footballField", "ranges": [{ "label": "A", "low": 1.0, "high": 2.0 }], "midpointLabel": "  " }),
            "pages[0].root.spec.midpointLabel",
        ),
        (
            json!({ "type": "footballField", "ranges": [{ "label": "A", "low": 1.0, "high": 2.0 }], "axisLabel": "" }),
            "pages[0].root.spec.axisLabel",
        ),
    ] {
        let mut doc = base.clone();
        doc["pages"][0]["root"]["spec"] = spec_obj;
        let err = ingest_value(&doc).unwrap_err();
        assert_eq!(err.code(), ErrorCode::InvalidValue);
        assert_eq!(err.ast_path(), Some(expected_path));
    }

    // 4. Non-finite low / high / midpoint -> INVALID_VALUE via validate_document.
    for (field, mutator, expected_path) in [
        (
            "low",
            (|r: &mut crate::spec::FootballFieldRangeSpec| r.low = f64::NAN)
                as fn(&mut crate::spec::FootballFieldRangeSpec),
            "pages[0].root.spec.ranges[0].low",
        ),
        (
            "high",
            |r| r.high = f64::INFINITY,
            "pages[0].root.spec.ranges[0].high",
        ),
        (
            "midpoint",
            |r| r.midpoint = Some(f64::NEG_INFINITY),
            "pages[0].root.spec.ranges[0].midpoint",
        ),
    ] {
        let mut parsed: DocumentSpec = serde_json::from_value(valid.clone()).unwrap();
        let PageEntrySpec::Page(page) = &mut parsed.pages[0];
        let Some(NodeSpec::Chart(node)) = &mut page.root else {
            panic!("expected chart");
        };
        let ChartSpec::FootballField(ff_mut) = &mut node.spec else {
            panic!("expected footballField");
        };
        mutator(&mut ff_mut.ranges[0]);
        let err = validate_document(&parsed).unwrap_err();
        assert_eq!(err.code(), ErrorCode::InvalidValue, "{field}");
        assert_eq!(err.ast_path(), Some(expected_path), "{field}");
    }

    // 5. low > high -> INVALID_CHART at `...ranges[i]`.
    let mut bad_order = base.clone();
    bad_order["pages"][0]["root"]["spec"] = json!({
        "type": "footballField",
        "ranges": [
            { "label": "Ok", "low": 10.0, "high": 20.0 },
            { "label": "Flipped", "low": 30.0, "high": 25.0 }
        ]
    });
    let err = ingest_value(&bad_order).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.ranges[1]"));

    // 6. midpoint < low || midpoint > high -> INVALID_CHART at `...ranges[i].midpoint`.
    for bad_mid in [9.9, 20.1] {
        let mut doc = base.clone();
        doc["pages"][0]["root"]["spec"] = json!({
            "type": "footballField",
            "ranges": [{ "label": "A", "low": 10.0, "high": 20.0, "midpoint": bad_mid }]
        });
        let err = ingest_value(&doc).unwrap_err();
        assert_eq!(err.code(), ErrorCode::InvalidChart);
        assert_eq!(
            err.ast_path(),
            Some("pages[0].root.spec.ranges[0].midpoint")
        );
    }

    // 7. Invalid / unknown color tokens (eager when unused: barColor when all rows override, midpointColor when no midpoints).
    for (spec_obj, expected_code, expected_path) in [
        (
            json!({ "type": "footballField", "ranges": [{ "label": "A", "low": 1.0, "high": 2.0, "color": "nope" }] }),
            ErrorCode::UnknownColorToken,
            "pages[0].root.spec.ranges[0].color",
        ),
        (
            json!({ "type": "footballField", "ranges": [{ "label": "A", "low": 1.0, "high": 2.0, "color": "#112233" }], "barColor": "missingBar" }),
            ErrorCode::UnknownColorToken,
            "pages[0].root.spec.barColor",
        ),
        (
            json!({ "type": "footballField", "ranges": [{ "label": "A", "low": 1.0, "high": 2.0 }], "midpointColor": "#zzzzzz" }),
            ErrorCode::InvalidColor,
            "pages[0].root.spec.midpointColor",
        ),
    ] {
        let mut doc = base.clone();
        doc["pages"][0]["root"]["spec"] = spec_obj;
        let err = ingest_value(&doc).unwrap_err();
        assert_eq!(err.code(), expected_code);
        assert_eq!(err.ast_path(), Some(expected_path));
    }

    // 8. Eager valueFmt `%` overflow attributed to `...ranges[i].low` and `...ranges[i].high` even with showValues: false.
    let mut low_pct = base.clone();
    low_pct["pages"][0]["root"]["spec"] = json!({
        "type": "footballField",
        "ranges": [
            { "label": "Ok", "low": 0.1, "high": 0.5 },
            { "label": "HugeLow", "low": 1.0e307, "high": 1.1e307 }
        ],
        "valueFmt": "{:.0%}",
        "showValues": false
    });
    let err = ingest_value(&low_pct).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.ranges[1].low"));

    let mut high_pct = base.clone();
    high_pct["pages"][0]["root"]["spec"] = json!({
        "type": "footballField",
        "ranges": [
            { "label": "Ok", "low": 0.1, "high": 0.5 },
            { "label": "HugeHigh", "low": 0.2, "high": 1.0e307 }
        ],
        "valueFmt": "{:.0%}",
        "showValues": false
    });
    let err = ingest_value(&high_pct).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.ranges[1].high"));

    // 9. Out-of-range callout.categoryIndex cites `` `ranges` length ``.
    let mut bad_co = base.clone();
    bad_co["pages"][0]["root"]["spec"] = json!({
        "type": "footballField",
        "ranges": [{ "label": "A", "low": 10.0, "high": 20.0 }],
        "marks": [{ "type": "callout", "categoryIndex": 1, "value": 15.0, "text": "OOB" }]
    });
    let err = ingest_value(&bad_co).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(
        err.ast_path(),
        Some("pages[0].root.spec.marks[0].categoryIndex")
    );
    assert!(err.to_string().contains("`ranges` length"), "got `{}`", err);

    // 10. Invalid xLim (min >= max and finite-span overflow) -> INVALID_CHART at `...xLim`.
    for bad_lim in [
        json!({ "min": 50.0, "max": 50.0 }),
        json!({ "min": -1.0e308, "max": 1.0e308 }),
    ] {
        let mut doc = base.clone();
        doc["pages"][0]["root"]["spec"] = json!({
            "type": "footballField",
            "ranges": [{ "label": "A", "low": 10.0, "high": 20.0 }],
            "xLim": bad_lim
        });
        let err = ingest_value(&doc).unwrap_err();
        assert_eq!(err.code(), ErrorCode::InvalidChart);
        assert_eq!(err.ast_path(), Some("pages[0].root.spec.xLim"));
    }

    // 11. Auto-domain overflow attribution: `...ranges` vs `...marks`.
    let mut range_ovf = base.clone();
    range_ovf["pages"][0]["root"]["spec"] = json!({
        "type": "footballField",
        "ranges": [{ "label": "Wide", "low": -1.0e308, "high": 1.0e308 }],
        "marks": [{ "type": "referenceLine", "value": 0.0 }]
    });
    let err = ingest_value(&range_ovf).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.ranges"));

    let mut mark_ovf = base.clone();
    mark_ovf["pages"][0]["root"]["spec"] = json!({
        "type": "footballField",
        "ranges": [{ "label": "Ok", "low": 10.0, "high": 20.0 }],
        "marks": [
            { "type": "referenceLine", "value": -1.0e308 },
            { "type": "referenceLine", "value": 1.0e308 }
        ]
    });
    let err = ingest_value(&mark_ovf).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.marks"));

    // 12. legendNcol == 0 -> INVALID_VALUE at `...legendNcol`.
    let mut bad_ncol = base;
    bad_ncol["pages"][0]["root"]["spec"] = json!({
        "type": "footballField",
        "ranges": [{ "label": "A", "low": 10.0, "high": 20.0 }],
        "legendNcol": 0
    });
    let err = ingest_value(&bad_ncol).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidValue);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.legendNcol"));
}

#[test]
fn c05_scenario_2_pass1_band_point_marker_and_label_placement_validation() {
    use crate::compiler::ingest::chart::{
        ValidatedBandSpan, ValidatedChartMark, ValidatedChartSpec,
    };
    use crate::spec::{BandSpanSpec, ChartMarkSpec, ChartSpec, MarkLabelPlacement};

    let base = chart_doc_base();

    // 1. Valid marks normalize `-0.0` to `+0.0` across value, band.span, band.opacity, pointMarker.value.
    let mut valid_doc = base.clone();
    valid_doc["pages"][0]["root"]["spec"] = json!({
        "type": "timelineBars",
        "categories": ["Q1", "Q2", "Q3"],
        "values": [10.0, 20.0, 30.0],
        "marks": [
            { "type": "referenceLine", "value": -0.0, "label": "Zero", "labelPlacement": "legend" },
            {
                "type": "band",
                "span": { "type": "value", "start": -0.0, "end": 15.0 },
                "label": "Zone",
                "labelPlacement": "inline",
                "color": "accent",
                "opacity": -0.0,
                "edgeStyle": "dashed"
            },
            {
                "type": "band",
                "span": { "type": "category", "startIndex": 1, "endIndex": 1 },
                "color": "#2563eb80",
                "opacity": 1.0
            },
            {
                "type": "pointMarker",
                "categoryIndex": 2,
                "value": -0.0,
                "shape": "triangleUp",
                "label": "Note",
                "labelPlacement": "legend",
                "color": "ink"
            }
        ]
    });
    let validated = ingest_value(&valid_doc).unwrap();
    let ValidatedNode::Chart(chart) = &validated.nodes()[0].kind else {
        panic!("expected chart");
    };
    let ValidatedChartSpec::TimelineBars(ref tb) = chart.spec else {
        panic!("expected timelineBars");
    };
    assert_eq!(tb.marks.len(), 4);
    assert!(matches!(
        &tb.marks[0],
        ValidatedChartMark::ReferenceLine(rl)
            if rl.value.to_bits() == 0.0_f64.to_bits()
                && rl.label_placement == Some(MarkLabelPlacement::Legend)
    ));
    assert!(matches!(
        &tb.marks[1],
        ValidatedChartMark::Band(b)
            if matches!(b.span, ValidatedBandSpan::Value { start, end } if start.to_bits() == 0.0_f64.to_bits() && end == 15.0)
                && b.opacity.is_some_and(|op| op.to_bits() == 0.0_f32.to_bits())
                && b.label_placement == Some(MarkLabelPlacement::Inline)
    ));
    assert!(matches!(
        &tb.marks[2],
        ValidatedChartMark::Band(b)
            if matches!(b.span, ValidatedBandSpan::Category { start_index: 1, end_index: 1 })
                && b.opacity == Some(1.0)
                && b.label_placement.is_none()
    ));
    assert!(matches!(
        &tb.marks[3],
        ValidatedChartMark::PointMarker(pm)
            if pm.category_index == 2
                && pm.value.to_bits() == 0.0_f64.to_bits()
                && pm.label_placement == Some(MarkLabelPlacement::Legend)
    ));

    // 2. labelPlacement without label fails fast on all 3 mark variants for both "inline" & "legend".
    for placement in ["inline", "legend"] {
        for mark in [
            json!({ "type": "referenceLine", "value": 10.0, "labelPlacement": placement }),
            json!({ "type": "band", "span": { "type": "value", "start": 0.0, "end": 10.0 }, "labelPlacement": placement }),
            json!({ "type": "pointMarker", "categoryIndex": 0, "value": 10.0, "labelPlacement": placement }),
        ] {
            let mut doc = base.clone();
            doc["pages"][0]["root"]["spec"] = json!({
                "type": "timelineBars",
                "categories": ["Q1", "Q2"],
                "values": [10.0, 20.0],
                "marks": [mark]
            });
            let err = ingest_value(&doc).unwrap_err();
            assert_eq!(err.code(), ErrorCode::InvalidChart);
            assert_eq!(
                err.ast_path(),
                Some("pages[0].root.spec.marks[0].labelPlacement")
            );
        }
    }

    // 3. Band value span start >= end -> INVALID_CHART at `...span`.
    for (start, end) in [(10.0, 10.0), (15.0, 10.0)] {
        let mut doc = base.clone();
        doc["pages"][0]["root"]["spec"] = json!({
            "type": "timelineBars",
            "categories": ["Q1"],
            "values": [10.0],
            "marks": [{ "type": "band", "span": { "type": "value", "start": start, "end": end } }]
        });
        let err = ingest_value(&doc).unwrap_err();
        assert_eq!(err.code(), ErrorCode::InvalidChart);
        assert_eq!(err.ast_path(), Some("pages[0].root.spec.marks[0].span"));
    }

    // 4. Band category span: out-of-range checked BEFORE startIndex > endIndex; slot_field attributed.
    for (preset_spec, expected_slot_field) in [
        (
            json!({ "type": "timelineBars", "categories": ["A", "B"], "values": [1.0, 2.0] }),
            "`categories` length",
        ),
        (
            json!({
                "type": "varianceBridge",
                "steps": [
                    { "label": "Start", "kind": "total", "value": 10.0 },
                    { "label": "Delta", "kind": "delta", "value": 5.0 }
                ]
            }),
            "`steps` length",
        ),
        (
            json!({
                "type": "footballField",
                "ranges": [
                    { "label": "R1", "low": 1.0, "high": 2.0 },
                    { "label": "R2", "low": 2.0, "high": 3.0 }
                ]
            }),
            "`ranges` length",
        ),
    ] {
        // startIndex out-of-range even when startIndex > endIndex.
        let mut s_oob = base.clone();
        s_oob["pages"][0]["root"]["spec"] = preset_spec.clone();
        s_oob["pages"][0]["root"]["spec"]["marks"] = json!([
            { "type": "band", "span": { "type": "category", "startIndex": 2, "endIndex": 0 } }
        ]);
        let err = ingest_value(&s_oob).unwrap_err();
        assert_eq!(err.code(), ErrorCode::InvalidChart);
        assert_eq!(
            err.ast_path(),
            Some("pages[0].root.spec.marks[0].span.startIndex")
        );
        assert!(err.to_string().contains(expected_slot_field), "got `{err}`");

        // endIndex out-of-range.
        let mut e_oob = base.clone();
        e_oob["pages"][0]["root"]["spec"] = preset_spec.clone();
        e_oob["pages"][0]["root"]["spec"]["marks"] = json!([
            { "type": "band", "span": { "type": "category", "startIndex": 0, "endIndex": 2 } }
        ]);
        let err = ingest_value(&e_oob).unwrap_err();
        assert_eq!(err.code(), ErrorCode::InvalidChart);
        assert_eq!(
            err.ast_path(),
            Some("pages[0].root.spec.marks[0].span.endIndex")
        );
        assert!(err.to_string().contains(expected_slot_field), "got `{err}`");

        // startIndex > endIndex when both are in bounds -> `...span`.
        let mut rev = base.clone();
        rev["pages"][0]["root"]["spec"] = preset_spec.clone();
        rev["pages"][0]["root"]["spec"]["marks"] = json!([
            { "type": "band", "span": { "type": "category", "startIndex": 1, "endIndex": 0 } }
        ]);
        let err = ingest_value(&rev).unwrap_err();
        assert_eq!(err.code(), ErrorCode::InvalidChart);
        assert_eq!(err.ast_path(), Some("pages[0].root.spec.marks[0].span"));

        // pointMarker.categoryIndex out-of-range cites active slot_field.
        let mut pm_oob = base.clone();
        pm_oob["pages"][0]["root"]["spec"] = preset_spec;
        pm_oob["pages"][0]["root"]["spec"]["marks"] = json!([
            { "type": "pointMarker", "categoryIndex": 2, "value": 1.5 }
        ]);
        let err = ingest_value(&pm_oob).unwrap_err();
        assert_eq!(err.code(), ErrorCode::InvalidChart);
        assert_eq!(
            err.ast_path(),
            Some("pages[0].root.spec.marks[0].categoryIndex")
        );
        assert!(err.to_string().contains(expected_slot_field), "got `{err}`");
    }

    // 5. band.opacity outside 0.0..=1.0 -> INVALID_VALUE at `...opacity`.
    for bad_opacity in [-0.01, 1.01] {
        let mut doc = base.clone();
        doc["pages"][0]["root"]["spec"] = json!({
            "type": "timelineBars",
            "categories": ["Q1"],
            "values": [10.0],
            "marks": [{
                "type": "band",
                "span": { "type": "value", "start": 0.0, "end": 5.0 },
                "opacity": bad_opacity
            }]
        });
        let err = ingest_value(&doc).unwrap_err();
        assert_eq!(err.code(), ErrorCode::InvalidValue);
        assert_eq!(err.ast_path(), Some("pages[0].root.spec.marks[0].opacity"));
    }

    // 6. Non-finite band.span.{start,end}, band.opacity, pointMarker.value via validate_document.
    let base_parsed: DocumentSpec = serde_json::from_value(valid_doc).unwrap();
    type MarkMutator = fn(&mut [ChartMarkSpec]);
    let cases: [(&str, MarkMutator, &str); 5] = [
        (
            "band.span.start NaN",
            |marks| {
                let ChartMarkSpec::Band(b) = &mut marks[1] else {
                    panic!();
                };
                b.span = BandSpanSpec::Value {
                    start: f64::NAN,
                    end: 15.0,
                };
            },
            "pages[0].root.spec.marks[1].span.start",
        ),
        (
            "band.span.end Inf",
            |marks| {
                let ChartMarkSpec::Band(b) = &mut marks[1] else {
                    panic!();
                };
                b.span = BandSpanSpec::Value {
                    start: 0.0,
                    end: f64::INFINITY,
                };
            },
            "pages[0].root.spec.marks[1].span.end",
        ),
        (
            "band.opacity NaN",
            |marks| {
                let ChartMarkSpec::Band(b) = &mut marks[1] else {
                    panic!();
                };
                b.opacity = Some(f32::NAN);
            },
            "pages[0].root.spec.marks[1].opacity",
        ),
        (
            "band.opacity Inf",
            |marks| {
                let ChartMarkSpec::Band(b) = &mut marks[1] else {
                    panic!();
                };
                b.opacity = Some(f32::INFINITY);
            },
            "pages[0].root.spec.marks[1].opacity",
        ),
        (
            "pointMarker.value -Inf",
            |marks| {
                let ChartMarkSpec::PointMarker(pm) = &mut marks[3] else {
                    panic!();
                };
                pm.value = f64::NEG_INFINITY;
            },
            "pages[0].root.spec.marks[3].value",
        ),
    ];
    for (desc, mutate, expected_path) in cases {
        let mut parsed = base_parsed.clone();
        let PageEntrySpec::Page(page) = &mut parsed.pages[0];
        let Some(NodeSpec::Chart(node)) = &mut page.root else {
            panic!();
        };
        let ChartSpec::TimelineBars(tb_mut) = &mut node.spec else {
            panic!();
        };
        mutate(&mut tb_mut.marks);
        let err = validate_document(&parsed).unwrap_err();
        assert_eq!(err.code(), ErrorCode::InvalidValue, "{desc}");
        assert_eq!(err.ast_path(), Some(expected_path), "{desc}");
    }

    // 7. Control-char checked BEFORE blank on band & pointMarker labels.
    for (label_val, expected_code) in [
        ("\t", ErrorCode::ControlCharacter),
        ("   \n  ", ErrorCode::ControlCharacter),
        ("   ", ErrorCode::InvalidValue),
        ("", ErrorCode::InvalidValue),
    ] {
        for mark in [
            json!({
                "type": "band",
                "span": { "type": "value", "start": 0.0, "end": 5.0 },
                "label": label_val,
                "labelPlacement": "legend"
            }),
            json!({
                "type": "pointMarker",
                "categoryIndex": 0,
                "value": 5.0,
                "label": label_val,
                "labelPlacement": "inline"
            }),
        ] {
            let mut doc = base.clone();
            doc["pages"][0]["root"]["spec"] = json!({
                "type": "timelineBars",
                "categories": ["Q1"],
                "values": [10.0],
                "marks": [mark]
            });
            let err = ingest_value(&doc).unwrap_err();
            assert_eq!(err.code(), expected_code);
            assert_eq!(err.ast_path(), Some("pages[0].root.spec.marks[0].label"));
        }
    }

    // 8. Extreme finite [-1e308, 1e308] value band overflows auto-domain at `...spec.marks`,
    //    but passes Pass 1 when explicit `yLim` is set.
    let mut band_ovf = base.clone();
    band_ovf["pages"][0]["root"]["spec"] = json!({
        "type": "timelineBars",
        "categories": ["Q1"],
        "values": [10.0],
        "marks": [{ "type": "band", "span": { "type": "value", "start": -1.0e308, "end": 1.0e308 } }]
    });
    let err = ingest_value(&band_ovf).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.marks"));

    band_ovf["pages"][0]["root"]["spec"]["yLim"] = json!({ "min": 0.0, "max": 20.0 });
    assert!(ingest_value(&band_ovf).is_ok());

    // 9. Unknown / invalid color tokens on band & pointMarker.
    for (mark, expected_code) in [
        (
            json!({ "type": "band", "span": { "type": "value", "start": 0.0, "end": 5.0 }, "color": "missing" }),
            ErrorCode::UnknownColorToken,
        ),
        (
            json!({ "type": "pointMarker", "categoryIndex": 0, "value": 5.0, "color": "#badhex" }),
            ErrorCode::InvalidColor,
        ),
    ] {
        let mut doc = base.clone();
        doc["pages"][0]["root"]["spec"] = json!({
            "type": "timelineBars",
            "categories": ["Q1"],
            "values": [10.0],
            "marks": [mark]
        });
        let err = ingest_value(&doc).unwrap_err();
        assert_eq!(err.code(), expected_code);
        assert_eq!(err.ast_path(), Some("pages[0].root.spec.marks[0].color"));
    }
}

#[test]
fn c06_scenario_2_growth_arrow_pass1_validation_normalization_and_attribution() {
    use crate::compiler::ingest::chart::{ValidatedChartMark, ValidatedChartSpec};
    use crate::spec::{ChartMarkSpec, ChartSpec, GrowthArrowMarkSpec};

    let base = chart_doc_base();

    // 1. Valid forward and reverse marks normalize -0.0 -> +0.0 on startValue / endValue.
    let mut valid = base.clone();
    valid["pages"][0]["root"]["spec"] = json!({
        "type": "timelineBars",
        "categories": ["Q1", "Q2", "Q3"],
        "values": [10.0, 20.0, 30.0],
        "marks": [
            { "type": "growthArrow", "startIndex": 0, "endIndex": 2, "startValue": -0.0, "endValue": 30.0, "label": "+30" },
            { "type": "growthArrow", "startIndex": 2, "endIndex": 0, "startValue": 30.0, "endValue": -0.0, "label": "-30", "color": "accent" }
        ]
    });
    let validated = ingest_value(&valid).unwrap();
    let ValidatedNode::Chart(chart) = &validated.node(NodeId::new(0)).unwrap().kind else {
        panic!("expected ValidatedNode::Chart");
    };
    let ValidatedChartSpec::TimelineBars(tb) = &chart.spec else {
        panic!("expected TimelineBars");
    };
    let ValidatedChartMark::GrowthArrow(ga0) = &tb.marks[0] else {
        panic!("expected GrowthArrow[0]");
    };
    assert_eq!(ga0.start_index, 0);
    assert_eq!(ga0.end_index, 2);
    assert_eq!(ga0.start_value.to_bits(), 0.0_f64.to_bits());
    assert_eq!(ga0.end_value, 30.0);
    assert!(ga0.color.is_none());
    let ValidatedChartMark::GrowthArrow(ga1) = &tb.marks[1] else {
        panic!("expected GrowthArrow[1]");
    };
    assert_eq!(ga1.start_index, 2);
    assert_eq!(ga1.end_index, 0);
    assert_eq!(ga1.end_value.to_bits(), 0.0_f64.to_bits());
    assert!(ga1.color.is_some());

    // 2. Out-of-range startIndex / endIndex across `categories`, `steps`, and `ranges`.
    for (spec, expected_field, expected_slot_word) in [
        (
            json!({
                "type": "timelineBars",
                "categories": ["Q1", "Q2"],
                "values": [10.0, 20.0],
                "marks": [{ "type": "growthArrow", "startIndex": 2, "endIndex": 0, "startValue": 10.0, "endValue": 20.0, "label": "+10" }]
            }),
            "startIndex",
            "`categories` length (2)",
        ),
        (
            json!({
                "type": "varianceBridge",
                "steps": [
                    { "label": "Start", "kind": "total", "value": 100.0 },
                    { "label": "Delta", "kind": "delta", "value": 20.0 }
                ],
                "marks": [{ "type": "growthArrow", "startIndex": 0, "endIndex": 2, "startValue": 100.0, "endValue": 120.0, "label": "+20" }]
            }),
            "endIndex",
            "`steps` length (2)",
        ),
        (
            json!({
                "type": "footballField",
                "ranges": [
                    { "label": "DCF", "low": 80.0, "high": 120.0 },
                    { "label": "Comps", "low": 90.0, "high": 130.0 }
                ],
                "marks": [{ "type": "growthArrow", "startIndex": 5, "endIndex": 1, "startValue": 120.0, "endValue": 130.0, "label": "+10" }]
            }),
            "startIndex",
            "`ranges` length (2)",
        ),
    ] {
        let mut doc = base.clone();
        doc["pages"][0]["root"]["spec"] = spec;
        let err = ingest_value(&doc).unwrap_err();
        assert_eq!(err.code(), ErrorCode::InvalidChart);
        assert_eq!(
            err.ast_path(),
            Some(format!("pages[0].root.spec.marks[0].{expected_field}").as_str())
        );
        assert!(err.to_string().contains(expected_slot_word), "{err}");
    }

    // 3. Equal startIndex == endIndex (including single-slot chart) attributed to `...marks[i]`.
    for (cats, vals, idx) in [
        (vec!["Q1", "Q2"], vec![10.0, 20.0], 1),
        (vec!["Only"], vec![10.0], 0),
    ] {
        let mut doc = base.clone();
        doc["pages"][0]["root"]["spec"] = json!({
            "type": "timelineBars",
            "categories": cats,
            "values": vals,
            "marks": [{ "type": "growthArrow", "startIndex": idx, "endIndex": idx, "startValue": 10.0, "endValue": 20.0, "label": "0" }]
        });
        let err = ingest_value(&doc).unwrap_err();
        assert_eq!(err.code(), ErrorCode::InvalidChart);
        assert_eq!(err.ast_path(), Some("pages[0].root.spec.marks[0]"));
    }

    // 4. Non-finite startValue / endValue rejected via validate_document with exact ast_path.
    let base_parsed: DocumentSpec = serde_json::from_value(valid).unwrap();
    for (bad_start, bad_end, expected_path) in [
        (f64::NAN, 10.0, "pages[0].root.spec.marks[0].startValue"),
        (
            f64::INFINITY,
            10.0,
            "pages[0].root.spec.marks[0].startValue",
        ),
        (
            10.0,
            f64::NEG_INFINITY,
            "pages[0].root.spec.marks[0].endValue",
        ),
        (10.0, f64::NAN, "pages[0].root.spec.marks[0].endValue"),
    ] {
        let mut parsed = base_parsed.clone();
        let PageEntrySpec::Page(page) = &mut parsed.pages[0];
        let Some(NodeSpec::Chart(node)) = &mut page.root else {
            panic!();
        };
        let ChartSpec::TimelineBars(tb_mut) = &mut node.spec else {
            panic!();
        };
        tb_mut.marks = vec![ChartMarkSpec::GrowthArrow(GrowthArrowMarkSpec {
            start_index: 0,
            end_index: 1,
            start_value: bad_start,
            end_value: bad_end,
            label: "+1".to_owned(),
            color: None,
        })];
        let err = validate_document(&parsed).unwrap_err();
        assert_eq!(err.code(), ErrorCode::InvalidValue);
        assert_eq!(err.ast_path(), Some(expected_path));
    }

    // 5. Control chars checked before blank on `label` (matches sibling marks via validate_non_blank_text).
    for (label_val, expected_code) in [
        ("\t", ErrorCode::ControlCharacter),
        ("  \n ", ErrorCode::ControlCharacter),
        ("", ErrorCode::InvalidValue),
        ("   ", ErrorCode::InvalidValue),
    ] {
        let mut doc = base.clone();
        doc["pages"][0]["root"]["spec"] = json!({
            "type": "timelineBars",
            "categories": ["Q1", "Q2"],
            "values": [10.0, 20.0],
            "marks": [{ "type": "growthArrow", "startIndex": 0, "endIndex": 1, "startValue": 10.0, "endValue": 20.0, "label": label_val }]
        });
        let err = ingest_value(&doc).unwrap_err();
        assert_eq!(err.code(), expected_code);
        assert_eq!(err.ast_path(), Some("pages[0].root.spec.marks[0].label"));
    }

    // 6. Unknown / invalid color token attribution.
    for (bad_color, expected_code) in [
        ("missingToken", ErrorCode::UnknownColorToken),
        ("#badhex", ErrorCode::InvalidColor),
    ] {
        let mut doc = base.clone();
        doc["pages"][0]["root"]["spec"] = json!({
            "type": "timelineBars",
            "categories": ["Q1", "Q2"],
            "values": [10.0, 20.0],
            "marks": [{ "type": "growthArrow", "startIndex": 0, "endIndex": 1, "startValue": 10.0, "endValue": 20.0, "label": "+100%", "color": bad_color }]
        });
        let err = ingest_value(&doc).unwrap_err();
        assert_eq!(err.code(), expected_code);
        assert_eq!(err.ast_path(), Some("pages[0].root.spec.marks[0].color"));
    }

    // 7. Auto-domain overflow `[-1e308, 1e308]` attributed to `...spec.marks`, allowed under explicit `yLim`.
    let mut ovf = base.clone();
    ovf["pages"][0]["root"]["spec"] = json!({
        "type": "timelineBars",
        "categories": ["Q1", "Q2"],
        "values": [10.0, 20.0],
        "marks": [{ "type": "growthArrow", "startIndex": 0, "endIndex": 1, "startValue": -1.0e308, "endValue": 1.0e308, "label": "huge" }]
    });
    let err = ingest_value(&ovf).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.marks"));

    ovf["pages"][0]["root"]["spec"]["yLim"] = json!({ "min": 0.0, "max": 30.0 });
    assert!(ingest_value(&ovf).is_ok());

    // 8. Validation order: out-of-range startIndex fires before equal-index / NaN / blank label / bad color.
    let mut order_doc = base;
    order_doc["pages"][0]["root"]["spec"] = json!({
        "type": "timelineBars",
        "categories": ["Q1", "Q2"],
        "values": [10.0, 20.0],
        "marks": [{ "type": "growthArrow", "startIndex": 0, "endIndex": 0, "startValue": 10.0, "endValue": 20.0, "label": "", "color": "nope" }]
    });
    let err = ingest_value(&order_doc).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.marks[0]"));
}
