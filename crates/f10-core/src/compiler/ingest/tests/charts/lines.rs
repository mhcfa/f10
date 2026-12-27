use super::*;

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
    let bound_plain = bind_document(validated_plain, &fonts, &images).unwrap();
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
    let bound_pct = bind_document(validated_pct, &fonts, &images).unwrap();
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
fn multi_scenario_lines_gap_mode_pass1_validation_and_line_overlay_isolation() {
    use crate::compiler::ingest::chart::ValidatedChartSpec;
    use crate::spec::LineGapMode;

    // 1. Omitted `gapMode` defaults to `LineGapMode::Break`.
    let base = multi_scenario_doc_base();
    let validated_default = ingest_value(&base).unwrap();
    let ValidatedNode::Chart(ref chart_default) =
        validated_default.node(NodeId::new(0)).unwrap().kind
    else {
        panic!("expected ValidatedNode::Chart");
    };
    let ValidatedChartSpec::MultiScenarioLines(ref msl_default) = chart_default.spec else {
        panic!("expected ValidatedChartSpec::MultiScenarioLines");
    };
    assert_eq!(msl_default.gap_mode, LineGapMode::Break);

    // 2. Explicit `"break"` and `"connect"` preserve `gap_mode`.
    for (raw_mode, expected) in [
        ("break", LineGapMode::Break),
        ("connect", LineGapMode::Connect),
    ] {
        let mut doc = base.clone();
        doc["pages"][0]["root"]["spec"]["gapMode"] = json!(raw_mode);
        let validated = ingest_value(&doc).unwrap();
        let ValidatedNode::Chart(ref chart) = validated.node(NodeId::new(0)).unwrap().kind else {
            panic!("expected ValidatedNode::Chart");
        };
        let ValidatedChartSpec::MultiScenarioLines(ref msl) = chart.spec else {
            panic!("expected ValidatedChartSpec::MultiScenarioLines");
        };
        assert_eq!(msl.gap_mode, expected);
    }

    // 3. All-null series under `"gapMode": "connect"` still fails with `INVALID_CHART`.
    let mut all_null_connect = base.clone();
    all_null_connect["pages"][0]["root"]["spec"]["gapMode"] = json!("connect");
    all_null_connect["pages"][0]["root"]["spec"]["series"][2]["values"] =
        json!([null, null, null, null]);
    let err = ingest_value(&all_null_connect).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.series[2].values"));

    // 4. Invalid `gapMode` string, snake_case `gap_mode`, and `lineOverlay.gapMode` fail with `INVALID_JSON`.
    let mut bad_enum = base.clone();
    bad_enum["pages"][0]["root"]["spec"]["gapMode"] = json!("bridge");
    assert_eq!(
        ingest_value(&bad_enum).unwrap_err().code(),
        ErrorCode::InvalidJson
    );

    let mut snake_case = base.clone();
    snake_case["pages"][0]["root"]["spec"]["gap_mode"] = json!("connect");
    assert_eq!(
        ingest_value(&snake_case).unwrap_err().code(),
        ErrorCode::InvalidJson
    );

    let mut overlay_gap_mode = base;
    overlay_gap_mode["pages"][0]["root"]["spec"]["marks"] = json!([{
        "type": "lineOverlay",
        "values": [90.0, null, 110.0, 120.0],
        "axis": { "type": "primary" },
        "gapMode": "connect"
    }]);
    assert_eq!(
        ingest_value(&overlay_gap_mode).unwrap_err().code(),
        ErrorCode::InvalidJson
    );
}

#[test]
fn editorial_tier_1a_pass1_multi_scenario_lines_emphasis_and_marker_placement() {
    use crate::compiler::ingest::chart::ValidatedChartSpec;
    use crate::spec::{MarkerPlacement, SeriesEmphasis};

    let base = chart_doc_base();

    let mut ok_doc = base.clone();
    ok_doc["pages"][0]["root"]["spec"] = json!({
        "type": "multiScenarioLines",
        "categories": ["Q1", "Q2", "Q3"],
        "series": [
            { "name": "Lead", "values": [10.0, 20.0, 30.0], "emphasis": "primary", "markerPlacement": "last" },
            { "name": "Peer", "values": [8.0, 15.0, 22.0], "emphasis": "muted", "marker": "none" },
            { "name": "Base", "values": [9.0, 18.0, 25.0], "marker": "circle", "markerPlacement": "endpoints" }
        ]
    });
    let validated = ingest_value(&ok_doc).unwrap();
    let ValidatedNode::Chart(ref chart) = validated.node(NodeId::new(0)).unwrap().kind else {
        panic!("expected Chart");
    };
    let ValidatedChartSpec::MultiScenarioLines(ref msl) = chart.spec else {
        panic!("expected MultiScenarioLines");
    };
    assert_eq!(msl.series[0].emphasis, SeriesEmphasis::Primary);
    assert_eq!(msl.series[0].marker_placement, Some(MarkerPlacement::Last));
    assert_eq!(msl.series[1].emphasis, SeriesEmphasis::Muted);
    assert_eq!(msl.series[1].marker_placement, None);
    assert_eq!(msl.series[2].emphasis, SeriesEmphasis::Secondary);
    assert_eq!(
        msl.series[2].marker_placement,
        Some(MarkerPlacement::Endpoints)
    );

    // Reject marker: "none" + explicit markerPlacement across all 3 placement values.
    for placement in ["all", "last", "endpoints"] {
        let mut bad = ok_doc.clone();
        bad["pages"][0]["root"]["spec"]["series"][1]["markerPlacement"] = json!(placement);
        let err = ingest_value(&bad).unwrap_err();
        assert_eq!(err.code(), ErrorCode::InvalidChart);
        assert_eq!(
            err.ast_path(),
            Some("pages[0].root.spec.series[1].markerPlacement")
        );
    }
}
