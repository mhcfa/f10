use super::*;

fn stacked_area_doc_base() -> Value {
    let mut doc = chart_doc_base();
    doc["pages"][0]["root"] = json!({
        "type": "chart",
        "label": "arr-mix",
        "spec": {
            "type": "stackedArea",
            "categories": ["Q1", "Q2", "Q3", "Q4E"],
            "series": [
                {
                    "name": "Core",
                    "values": [40.0, -0.0, 50.0, 60.0],
                    "color": "accent"
                },
                {
                    "name": "Cloud",
                    "values": [15.0, 25.0, 35.0, 45.0],
                    "color": "#10b981"
                }
            ],
            "forecastStart": 3,
            "axisLabel": "ARR ($M)",
            "valueFmt": "${:.0f}M",
            "fillOpacity": -0.0,
            "endLabels": "nameAndValue",
            "legendLoc": "top",
            "legendNcol": 2,
            "marks": [
                {
                    "type": "referenceLine",
                    "value": -0.0,
                    "label": "Floor",
                    "color": "ink"
                },
                {
                    "type": "callout",
                    "categoryIndex": 3,
                    "value": 105.0,
                    "text": "Peak"
                }
            ]
        }
    });
    doc
}

#[test]
fn c11_scenario_2_pass1_stacked_area_validation_normalization_and_exact_error_paths() {
    use crate::compiler::ingest::chart::{ValidatedChartMark, ValidatedChartSpec};

    // 1. Valid `stackedArea` normalizes `-0.0 -> +0.0` on series values, `fillOpacity`, and marks.
    let base = stacked_area_doc_base();
    let validated = ingest_value(&base).unwrap();
    let root = validated.node(NodeId::new(0)).unwrap();
    let ValidatedNode::Chart(ref chart) = root.kind else {
        panic!("expected ValidatedNode::Chart");
    };
    let ValidatedChartSpec::StackedArea(ref sa) = chart.spec else {
        panic!("expected ValidatedChartSpec::StackedArea");
    };
    assert_eq!(sa.series[0].values[1], 0.0);
    assert!(sa.series[0].values[1].is_sign_positive());
    assert_eq!(sa.fill_opacity, Some(0.0));
    assert!(sa.fill_opacity.unwrap().is_sign_positive());
    let ValidatedChartMark::ReferenceLine(ref rl) = sa.marks[0] else {
        panic!("expected ReferenceLine mark");
    };
    assert_eq!(rl.value, 0.0);
    assert!(rl.value.is_sign_positive());

    // 2. Missing `ThemeSpec.chart` under scoped theme emits `MISSING_CHART_THEME`.
    let mut missing_theme = base.clone();
    missing_theme["pages"][0]["root"] = json!({
        "type": "box",
        "theme": "dark",
        "child": base["pages"][0]["root"].clone()
    });
    let err = ingest_value(&missing_theme).unwrap_err();
    assert_eq!(err.code(), ErrorCode::MissingChartTheme);
    assert_eq!(err.ast_path(), Some("pages[0].root.child"));

    // 3. `< 2` categories (`[]` and `["Q1"]`) rejected as `INVALID_CHART`.
    let mut empty_cats = base.clone();
    empty_cats["pages"][0]["root"]["spec"]["categories"] = json!([]);
    let err = ingest_value(&empty_cats).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.categories"));

    let mut single_cat = base.clone();
    single_cat["pages"][0]["root"]["spec"]["categories"] = json!(["Q1"]);
    single_cat["pages"][0]["root"]["spec"]["series"][0]["values"] = json!([10.0]);
    single_cat["pages"][0]["root"]["spec"]["series"][1]["values"] = json!([5.0]);
    single_cat["pages"][0]["root"]["spec"]["forecastStart"] = json!(0);
    single_cat["pages"][0]["root"]["spec"]["marks"] = json!([]);
    let err = ingest_value(&single_cat).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.categories"));

    // 4. Empty `series`, mismatched `values.len()`, negative value `< 0.0`.
    let mut empty_series = base.clone();
    empty_series["pages"][0]["root"]["spec"]["series"] = json!([]);
    let err = ingest_value(&empty_series).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.series"));

    let mut len_mismatch = base.clone();
    len_mismatch["pages"][0]["root"]["spec"]["series"][1]["values"] = json!([15.0, 25.0]);
    let err = ingest_value(&len_mismatch).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.series[1].values"));

    let mut neg_val = base.clone();
    neg_val["pages"][0]["root"]["spec"]["series"][1]["values"][2] = json!(-0.001);
    let err = ingest_value(&neg_val).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(
        err.ast_path(),
        Some("pages[0].root.spec.series[1].values[2]")
    );

    // 5. Non-finite series value & non-finite `fillOpacity` via programmatic `validate_document`.
    let mut doc_nan: DocumentSpec = serde_json::from_value(base.clone()).unwrap();
    if let PageEntrySpec::Page(page) = &mut doc_nan.pages[0]
        && let Some(NodeSpec::Chart(chart_node)) = &mut page.root
    {
        let crate::spec::ChartSpec::StackedArea(sa_mut) = &mut chart_node.spec else {
            panic!("expected StackedArea");
        };
        sa_mut.series[0].values[2] = f64::NAN;
    }
    let err = validate_document(&doc_nan).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidValue);
    assert_eq!(
        err.ast_path(),
        Some("pages[0].root.spec.series[0].values[2]")
    );

    let mut doc_inf_opacity: DocumentSpec = serde_json::from_value(base.clone()).unwrap();
    if let PageEntrySpec::Page(page) = &mut doc_inf_opacity.pages[0]
        && let Some(NodeSpec::Chart(chart_node)) = &mut page.root
    {
        let crate::spec::ChartSpec::StackedArea(sa_mut) = &mut chart_node.spec else {
            panic!("expected StackedArea");
        };
        sa_mut.fill_opacity = Some(f32::INFINITY);
    }
    let err = validate_document(&doc_inf_opacity).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidValue);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.fillOpacity"));

    // 6. Cumulative column sum overflow (`INVALID_CHART` at overflowing cell).
    let mut sum_overflow = base.clone();
    sum_overflow["pages"][0]["root"]["spec"]["series"][0]["values"] =
        json!([1e308, 10.0, 20.0, 30.0]);
    sum_overflow["pages"][0]["root"]["spec"]["series"][1]["values"] =
        json!([1e308, 10.0, 20.0, 30.0]);
    let err = ingest_value(&sum_overflow).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(
        err.ast_path(),
        Some("pages[0].root.spec.series[1].values[0]")
    );

    // 7. `fillOpacity` outside `0.0..=1.0`, `forecastStart >= categories.len()`, `legendNcol == 0`.
    for bad_op in [-0.01_f32, 1.01_f32] {
        let mut bad = base.clone();
        bad["pages"][0]["root"]["spec"]["fillOpacity"] = json!(bad_op);
        let err = ingest_value(&bad).unwrap_err();
        assert_eq!(err.code(), ErrorCode::InvalidValue);
        assert_eq!(err.ast_path(), Some("pages[0].root.spec.fillOpacity"));
    }

    let mut bad_forecast = base.clone();
    bad_forecast["pages"][0]["root"]["spec"]["forecastStart"] = json!(4);
    let err = ingest_value(&bad_forecast).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.forecastStart"));

    let mut zero_ncol = base.clone();
    zero_ncol["pages"][0]["root"]["spec"]["legendNcol"] = json!(0);
    let err = ingest_value(&zero_ncol).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidValue);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.legendNcol"));

    // 8. Invalid `valueFmt` syntax, `%` overflow on individual series value, `%` overflow on
    //    column cumulative total, and `%` overflow on snapped candidate ticks.
    let mut bad_fmt = base.clone();
    bad_fmt["pages"][0]["root"]["spec"]["valueFmt"] = json!("{:.2z}");
    let err = ingest_value(&bad_fmt).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.valueFmt"));

    let mut pct_val_overflow = base.clone();
    pct_val_overflow["pages"][0]["root"]["spec"]["valueFmt"] = json!("{:.0%}");
    pct_val_overflow["pages"][0]["root"]["spec"]["marks"] = json!([]);
    pct_val_overflow["pages"][0]["root"]["spec"]["series"][0]["values"] =
        json!([0.1, 2e306, 0.2, 0.3]);
    let err = ingest_value(&pct_val_overflow).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(
        err.ast_path(),
        Some("pages[0].root.spec.series[0].values[1]")
    );

    // Each individual series value `1e306` formats in `{:.0%}` (`1e308 < f64::MAX`), while their
    // column cumulative total `2e306` overflows `%` (`2e308 > f64::MAX`).
    let mut pct_total_overflow = base.clone();
    pct_total_overflow["pages"][0]["root"]["spec"]["valueFmt"] = json!("{:.0%}");
    pct_total_overflow["pages"][0]["root"]["spec"]["marks"] = json!([]);
    pct_total_overflow["pages"][0]["root"]["spec"]["series"][0]["values"] =
        json!([1e306, 0.1, 0.1, 0.1]);
    pct_total_overflow["pages"][0]["root"]["spec"]["series"][1]["values"] =
        json!([1e306, 0.1, 0.1, 0.1]);
    let err = ingest_value(&pct_total_overflow).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.series"));

    // Individual values & totals (`1.78e306`) format in `{:.0%}`, while nice domain ticks snap to
    // `>= 1.8e306` which overflows `%` (`> f64::MAX`).
    let mut pct_tick_overflow = base.clone();
    pct_tick_overflow["pages"][0]["root"]["spec"]["valueFmt"] = json!("{:.0%}");
    pct_tick_overflow["pages"][0]["root"]["spec"]["marks"] = json!([]);
    pct_tick_overflow["pages"][0]["root"]["spec"]["series"][0]["values"] =
        json!([1.0e306, 0.1, 0.1, 0.1]);
    pct_tick_overflow["pages"][0]["root"]["spec"]["series"][1]["values"] =
        json!([0.78e306, 0.1, 0.1, 0.1]);
    let err = ingest_value(&pct_tick_overflow).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.series"));

    // 9. `secondary` `lineOverlay` combined with `endLabels != "none"` rejected at `...spec.endLabels`,
    //    and accepted when `endLabels == "none"`.
    let secondary_mark = json!({
        "type": "lineOverlay",
        "values": [0.2, 0.25, 0.3, 0.35],
        "axis": { "type": "secondary", "axisLabel": "Margin", "valueFmt": "{:.0%}" },
        "label": "GM%"
    });
    for bad_end_labels in [None, Some("nameAndValue"), Some("name")] {
        let mut sec_bad = base.clone();
        if let Some(mode) = bad_end_labels {
            sec_bad["pages"][0]["root"]["spec"]["endLabels"] = json!(mode);
        } else {
            sec_bad["pages"][0]["root"]["spec"]
                .as_object_mut()
                .unwrap()
                .remove("endLabels");
        }
        sec_bad["pages"][0]["root"]["spec"]["marks"] = json!([secondary_mark]);
        let err = ingest_value(&sec_bad).unwrap_err();
        assert_eq!(err.code(), ErrorCode::InvalidChart);
        assert_eq!(err.ast_path(), Some("pages[0].root.spec.endLabels"));
    }

    let mut sec_ok = base.clone();
    sec_ok["pages"][0]["root"]["spec"]["endLabels"] = json!("none");
    sec_ok["pages"][0]["root"]["spec"]["marks"] = json!([secondary_mark]);
    assert!(ingest_value(&sec_ok).is_ok());

    // 10. `growthArrow` with `startSeriesIndex` or `endSeriesIndex` rejected as `INVALID_CHART`.
    let mut ga_start_series = base.clone();
    ga_start_series["pages"][0]["root"]["spec"]["marks"] = json!([{
        "type": "growthArrow",
        "startIndex": 0,
        "endIndex": 3,
        "startSeriesIndex": 0,
        "startValue": 55.0,
        "endValue": 105.0,
        "label": "+91%"
    }]);
    let err = ingest_value(&ga_start_series).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(
        err.ast_path(),
        Some("pages[0].root.spec.marks[0].startSeriesIndex")
    );

    let mut ga_end_series = base.clone();
    ga_end_series["pages"][0]["root"]["spec"]["marks"] = json!([{
        "type": "growthArrow",
        "startIndex": 0,
        "endIndex": 3,
        "endSeriesIndex": 1,
        "startValue": 55.0,
        "endValue": 105.0,
        "label": "+91%"
    }]);
    let err = ingest_value(&ga_end_series).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(
        err.ast_path(),
        Some("pages[0].root.spec.marks[0].endSeriesIndex")
    );

    // 11. Unknown color token on series & invalid `yLim`.
    let mut bad_color = base.clone();
    bad_color["pages"][0]["root"]["spec"]["series"][0]["color"] = json!("darkOnly");
    let err = ingest_value(&bad_color).unwrap_err();
    assert_eq!(err.code(), ErrorCode::UnknownColorToken);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.series[0].color"));

    let mut bad_ylim = base;
    bad_ylim["pages"][0]["root"]["spec"]["yLim"] = json!({ "min": 100.0, "max": 100.0 });
    let err = ingest_value(&bad_ylim).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.yLim"));
}

#[test]
fn scenario_2_and_3_pass1_stacked_area_percent_mode_validation() {
    // 1. Huge raw values (`1e307`) succeed under `stackMode: "percent"` both with omitted
    //    `valueFmt` (default `"{:.0%}"`) and explicit `"{:.0%}"` — Pass 1 validates normalized shares.
    for explicit_fmt in [None, Some("{:.0%}"), Some("{:.1%}")] {
        let mut huge = stacked_area_doc_base();
        let spec = huge["pages"][0]["root"]["spec"].as_object_mut().unwrap();
        spec.insert("stackMode".to_owned(), json!("percent"));
        spec.insert("marks".to_owned(), json!([]));
        spec.remove("forecastStart");
        spec["series"] = json!([
            { "name": "BigA", "values": [1e307, 0.0, 1e307, 2e307] },
            { "name": "BigB", "values": [1e307, 1e307, 3e307, 2e307] }
        ]);
        if let Some(fmt) = explicit_fmt {
            spec.insert("valueFmt".to_owned(), json!(fmt));
        } else {
            spec.remove("valueFmt");
        }
        assert!(
            ingest_value(&huge).is_ok(),
            "1e307 raw values with valueFmt={explicit_fmt:?} must pass Pass 1 under percent mode"
        );
    }

    // 2. Primary `lineOverlay` with `1e307` STILL fails Pass 1 `PercentageOverflow` even when
    //    `valueFmt` is omitted (effective default `"{:.0%}"` validates primary mark values).
    let mut bad_overlay = stacked_area_doc_base();
    {
        let spec = bad_overlay["pages"][0]["root"]["spec"]
            .as_object_mut()
            .unwrap();
        spec.insert("stackMode".to_owned(), json!("percent"));
        spec.remove("valueFmt");
        spec.remove("forecastStart");
        spec.insert(
            "marks".to_owned(),
            json!([{
                "type": "lineOverlay",
                "values": [0.2, 1e307, 0.4, 0.5],
                "axis": { "type": "primary" },
                "label": "HugeOverlay"
            }]),
        );
    }
    let err = ingest_value(&bad_overlay).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(
        err.ast_path(),
        Some("pages[0].root.spec.marks[0].values[1]")
    );

    // 3. Explicit `yLim: { min: 0, max: 1e307 }` fails Pass 1 `PercentageOverflow` under default `"{:.0%}"`.
    let mut bad_ylim = stacked_area_doc_base();
    {
        let spec = bad_ylim["pages"][0]["root"]["spec"]
            .as_object_mut()
            .unwrap();
        spec.insert("stackMode".to_owned(), json!("percent"));
        spec.remove("valueFmt");
        spec.remove("forecastStart");
        spec.insert("marks".to_owned(), json!([]));
        spec.insert("yLim".to_owned(), json!({ "min": 0.0, "max": 1e307 }));
    }
    let err = ingest_value(&bad_ylim).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.yLim"));

    // 4. Scenario 3a: All-zero column at category 1 fails Pass 1 with `INVALID_CHART`.
    let mut zero_col = stacked_area_doc_base();
    {
        let spec = zero_col["pages"][0]["root"]["spec"]
            .as_object_mut()
            .unwrap();
        spec.insert("stackMode".to_owned(), json!("percent"));
        spec.remove("valueFmt");
        spec.remove("forecastStart");
        spec.insert("marks".to_owned(), json!([]));
        spec["series"] = json!([
            { "name": "Core", "values": [10.0, 0.0, 20.0, 30.0] },
            { "name": "Cloud", "values": [5.0, 0.0, 15.0, 25.0] }
        ]);
    }
    let err = ingest_value(&zero_col).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.series"));
    assert!(
        err.to_string().contains("category 1"),
        "expected error message to name category 1, got: {err}"
    );

    // 5. Scenario 3b: Positive share underflow fails Pass 1 with exact series cell `astPath`.
    let mut underflow = stacked_area_doc_base();
    {
        let spec = underflow["pages"][0]["root"]["spec"]
            .as_object_mut()
            .unwrap();
        spec.insert("stackMode".to_owned(), json!("percent"));
        spec.remove("valueFmt");
        spec.remove("forecastStart");
        spec.insert("marks".to_owned(), json!([]));
        spec["series"] = json!([
            { "name": "Huge", "values": [10.0, 1e200, 20.0, 30.0] },
            { "name": "Tiny", "values": [10.0, 1e-200, 15.0, 25.0] }
        ]);
    }
    let err = ingest_value(&underflow).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(
        err.ast_path(),
        Some("pages[0].root.spec.series[1].values[1]")
    );
}

#[test]
fn scenario_5_and_6_pass1_category_tick_step_validation_across_all_presets() {
    let vertical_specs: [(&str, Value); 6] = [
        (
            "timelineBars",
            json!({
                "type": "timelineBars",
                "categories": ["Q1", "Q2", "Q3", "Q4"],
                "values": [10.0, 20.0, 30.0, 40.0]
            }),
        ),
        (
            "stackedTimelineBars",
            json!({
                "type": "stackedTimelineBars",
                "categories": ["Q1", "Q2", "Q3", "Q4"],
                "series": [{ "name": "A", "values": [10.0, 20.0, 30.0, 40.0] }]
            }),
        ),
        (
            "groupedBars",
            json!({
                "type": "groupedBars",
                "categories": ["Q1", "Q2", "Q3", "Q4"],
                "series": [
                    { "name": "A", "values": [10.0, 20.0, 30.0, 40.0] },
                    { "name": "B", "values": [15.0, 25.0, 35.0, 45.0] }
                ]
            }),
        ),
        (
            "varianceBridge",
            json!({
                "type": "varianceBridge",
                "steps": [
                    { "label": "Start", "kind": "total", "value": 100.0 },
                    { "label": "Price", "kind": "delta", "value": 15.0 },
                    { "label": "End", "kind": "total", "value": 115.0 }
                ]
            }),
        ),
        (
            "multiScenarioLines",
            json!({
                "type": "multiScenarioLines",
                "categories": ["Q1", "Q2", "Q3", "Q4"],
                "series": [{ "name": "Base", "values": [10.0, 20.0, 30.0, 40.0] }]
            }),
        ),
        (
            "stackedArea",
            json!({
                "type": "stackedArea",
                "categories": ["Q1", "Q2", "Q3", "Q4"],
                "series": [{ "name": "Core", "values": [10.0, 20.0, 30.0, 40.0] }]
            }),
        ),
    ];

    for (name, spec) in vertical_specs {
        // Valid positive step passes Pass 1.
        let mut valid_doc = chart_doc_base();
        let mut ok_spec = spec.clone();
        ok_spec["categoryTickStep"] = json!(3);
        valid_doc["pages"][0]["root"] = json!({ "type": "chart", "spec": ok_spec });
        assert!(
            ingest_value(&valid_doc).is_ok(),
            "{name}: valid categoryTickStep: 3 should succeed"
        );

        // `categoryTickStep: 0` fails Pass 1 with `INVALID_VALUE` at exact `astPath`.
        let mut zero_doc = chart_doc_base();
        let mut zero_spec = spec.clone();
        zero_spec["categoryTickStep"] = json!(0);
        zero_doc["pages"][0]["root"] = json!({ "type": "chart", "spec": zero_spec });
        let err = ingest_value(&zero_doc).unwrap_err();
        assert_eq!(
            err.code(),
            ErrorCode::InvalidValue,
            "{name}: expected INVALID_VALUE for categoryTickStep: 0, got {err:?}"
        );
        assert_eq!(
            err.ast_path(),
            Some("pages[0].root.spec.categoryTickStep"),
            "{name}: wrong astPath"
        );

        // Negative and fractional numbers fail JSON parse with `INVALID_JSON` (no astPath).
        for bad_step in [json!(-1), json!(1.5)] {
            let mut bad_doc = chart_doc_base();
            let mut bad_spec = spec.clone();
            bad_spec["categoryTickStep"] = bad_step.clone();
            bad_doc["pages"][0]["root"] = json!({ "type": "chart", "spec": bad_spec });
            let err = ingest_value(&bad_doc).unwrap_err();
            assert_eq!(
                err.code(),
                ErrorCode::InvalidJson,
                "{name}: expected INVALID_JSON for categoryTickStep={bad_step}, got {err:?}"
            );
            assert_eq!(err.ast_path(), None);
        }
    }

    // Horizontal presets reject `categoryTickStep` at JSON parse (`deny_unknown_fields`).
    let horizontal_specs: [(&str, Value); 4] = [
        (
            "horizontalBars",
            json!({
                "type": "horizontalBars",
                "categories": ["A", "B"],
                "values": [10.0, 20.0],
                "categoryTickStep": 2
            }),
        ),
        (
            "groupedHorizontalBars",
            json!({
                "type": "groupedHorizontalBars",
                "categories": ["A", "B"],
                "series": [{ "name": "S1", "values": [10.0, 20.0] }],
                "categoryTickStep": 2
            }),
        ),
        (
            "stackedHorizontalBars",
            json!({
                "type": "stackedHorizontalBars",
                "categories": ["A", "B"],
                "series": [{ "name": "S1", "values": [10.0, 20.0] }],
                "categoryTickStep": 2
            }),
        ),
        (
            "footballField",
            json!({
                "type": "footballField",
                "ranges": [{ "label": "DCF", "low": 10.0, "high": 20.0 }],
                "categoryTickStep": 2
            }),
        ),
    ];
    for (name, spec) in horizontal_specs {
        let mut doc = chart_doc_base();
        doc["pages"][0]["root"] = json!({ "type": "chart", "spec": spec });
        let err = ingest_value(&doc).unwrap_err();
        assert_eq!(
            err.code(),
            ErrorCode::InvalidJson,
            "{name}: horizontal preset must reject categoryTickStep"
        );
    }

    // Pass 1 still eagerly rejects blank and control-char category strings on skipped indices (`idx = 1` with step 3).
    let mut blank_skipped = stacked_area_doc_base();
    blank_skipped["pages"][0]["root"]["spec"]["categoryTickStep"] = json!(3);
    blank_skipped["pages"][0]["root"]["spec"]["categories"][1] = json!("   ");
    let err = ingest_value(&blank_skipped).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidValue);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.categories[1]"));

    let mut ctrl_skipped = stacked_area_doc_base();
    ctrl_skipped["pages"][0]["root"]["spec"]["categoryTickStep"] = json!(3);
    ctrl_skipped["pages"][0]["root"]["spec"]["categories"][1] = json!("Feb\n25");
    let err = ingest_value(&ctrl_skipped).unwrap_err();
    assert_eq!(err.code(), ErrorCode::ControlCharacter);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.categories[1]"));
}
