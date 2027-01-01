//! Pass 1 ingest & validation tests for `pie` and `donut` polar charts (Scenario 2).

use super::*;
use crate::compiler::ingest::chart::ValidatedChartSpec;
use crate::spec::{ChartSpec, DocumentSpec, NodeSpec, PageEntrySpec};

fn polar_doc(spec: Value) -> Value {
    let mut doc = chart_doc_base();
    doc["pages"][0]["root"]["spec"] = spec;
    doc
}

fn valid_pie_spec() -> Value {
    json!({
        "type": "pie",
        "slices": [
            { "label": "Equities", "value": 55.0, "color": "accent" },
            { "label": "Bonds", "value": 30.0, "color": "#10b981cc" },
            { "label": "Cash", "value": 15.0 }
        ],
        "valueFmt": "${:,.0f}M",
        "percentFmt": "{:.1%}",
        "sliceLabels": "percent",
        "labelPlacement": "auto",
        "legendLoc": "right",
        "legendNcol": 1
    })
}

fn valid_donut_spec() -> Value {
    json!({
        "type": "donut",
        "slices": [
            { "label": "Americas", "value": 420.0, "color": "accent" },
            { "label": "EMEA", "value": 280.0 }
        ],
        "innerRadiusRatio": 0.58,
        "centerValue": "$700M",
        "centerLabel": "Total ARR",
        "valueFmt": "${:,.0f}M",
        "percentFmt": "{:.0%}",
        "sliceLabels": "nameAndPercent",
        "labelPlacement": "outside",
        "legendLoc": "bottom",
        "legendNcol": 2
    })
}

fn assert_ingest_err(doc: &Value, expected_code: ErrorCode, expected_path: &str) {
    let raw = serde_json::to_string(doc).unwrap();
    let err = ingest_json(&raw).unwrap_err();
    assert_eq!(
        err.code(),
        expected_code,
        "expected {expected_code:?} at `{expected_path}`, got {err:?}"
    );
    assert_eq!(
        err.ast_path(),
        Some(expected_path),
        "expected astPath `{expected_path}`, got {err:?}"
    );
}

#[test]
fn c10_scenario_2_pie_and_donut_valid_ingest_and_inner_radius_boundaries() {
    let pie_validated = ingest_json(&serde_json::to_string(&polar_doc(valid_pie_spec())).unwrap())
        .expect("valid pie must ingest cleanly");
    let ValidatedNode::Chart(pie_node) = &pie_validated.node(NodeId::new(0)).unwrap().kind else {
        panic!("expected Chart node");
    };
    let ValidatedChartSpec::Pie(ref pie) = pie_node.spec else {
        panic!("expected ValidatedChartSpec::Pie");
    };
    assert_eq!(pie.slices.len(), 3);
    assert_eq!(pie.slices[0].value, 55.0);

    for boundary in [0.25_f32, 0.85_f32] {
        let mut donut = valid_donut_spec();
        donut["innerRadiusRatio"] = json!(boundary);
        let validated = ingest_json(&serde_json::to_string(&polar_doc(donut)).unwrap())
            .expect("boundary innerRadiusRatio must ingest cleanly");
        let ValidatedNode::Chart(d_node) = &validated.node(NodeId::new(0)).unwrap().kind else {
            panic!("expected Chart node");
        };
        let ValidatedChartSpec::Donut(ref d) = d_node.spec else {
            panic!("expected ValidatedChartSpec::Donut");
        };
        assert_eq!(d.inner_radius_ratio, Some(boundary));
    }
}

#[test]
fn c10_scenario_2_pass1_fail_fast_errors_and_exact_ast_paths() {
    // Theme missing `chart`.
    let mut no_chart_theme = polar_doc(valid_pie_spec());
    no_chart_theme["pages"][0]["theme"] = json!("dark");
    assert_ingest_err(
        &no_chart_theme,
        ErrorCode::MissingChartTheme,
        "pages[0].root",
    );

    // Empty slices on both pie and donut.
    for mut spec in [valid_pie_spec(), valid_donut_spec()] {
        spec["slices"] = json!([]);
        assert_ingest_err(
            &polar_doc(spec),
            ErrorCode::InvalidChart,
            "pages[0].root.spec.slices",
        );
    }

    // Blank / control-char slice label.
    let mut blank_label = valid_pie_spec();
    blank_label["slices"][1]["label"] = json!("   ");
    assert_ingest_err(
        &polar_doc(blank_label),
        ErrorCode::InvalidValue,
        "pages[0].root.spec.slices[1].label",
    );
    let mut ctrl_label = valid_pie_spec();
    ctrl_label["slices"][0]["label"] = json!("Bad\rLabel");
    assert_ingest_err(
        &polar_doc(ctrl_label),
        ErrorCode::ControlCharacter,
        "pages[0].root.spec.slices[0].label",
    );
    let mut blank_line_label = valid_pie_spec();
    blank_line_label["slices"][0]["label"] = json!("Bad\n\nLabel");
    assert_ingest_err(
        &polar_doc(blank_line_label),
        ErrorCode::InvalidValue,
        "pages[0].root.spec.slices[0].label",
    );

    // Blank / control-char donut centerValue and centerLabel.
    let mut blank_cv = valid_donut_spec();
    blank_cv["centerValue"] = json!("  ");
    assert_ingest_err(
        &polar_doc(blank_cv),
        ErrorCode::InvalidValue,
        "pages[0].root.spec.centerValue",
    );
    let mut ctrl_cv = valid_donut_spec();
    ctrl_cv["centerValue"] = json!("$700M\t");
    assert_ingest_err(
        &polar_doc(ctrl_cv),
        ErrorCode::ControlCharacter,
        "pages[0].root.spec.centerValue",
    );
    let mut blank_cl = valid_donut_spec();
    blank_cl["centerLabel"] = json!("");
    assert_ingest_err(
        &polar_doc(blank_cl),
        ErrorCode::InvalidValue,
        "pages[0].root.spec.centerLabel",
    );
    let mut ctrl_cl = valid_donut_spec();
    ctrl_cl["centerLabel"] = json!("ARR\rTotal");
    assert_ingest_err(
        &polar_doc(ctrl_cl),
        ErrorCode::ControlCharacter,
        "pages[0].root.spec.centerLabel",
    );
    let mut blank_line_cl = valid_donut_spec();
    blank_line_cl["centerLabel"] = json!("ARR\n\nTotal");
    assert_ingest_err(
        &polar_doc(blank_line_cl),
        ErrorCode::InvalidValue,
        "pages[0].root.spec.centerLabel",
    );

    // Zero, -0.0, and negative slice values rejected as InvalidChart.
    for bad_val in [0.0_f64, -0.0_f64, -12.5_f64] {
        let mut bad = valid_pie_spec();
        bad["slices"][2]["value"] = json!(bad_val);
        assert_ingest_err(
            &polar_doc(bad),
            ErrorCode::InvalidChart,
            "pages[0].root.spec.slices[2].value",
        );
    }

    // Non-finite slice value and non-finite innerRadiusRatio via direct DocumentSpec ingestion.
    for non_finite in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        let mut doc: DocumentSpec = serde_json::from_value(polar_doc(valid_pie_spec())).unwrap();
        let PageEntrySpec::Page(page) = &mut doc.pages[0];
        let Some(NodeSpec::Chart(chart_node)) = page.root.as_mut() else {
            panic!("expected Chart node");
        };
        let ChartSpec::Pie(ref mut pie) = chart_node.spec else {
            panic!("expected Pie");
        };
        pie.slices[1].value = non_finite;
        let err = validate_document(&doc).unwrap_err();
        assert_eq!(err.code(), ErrorCode::InvalidValue);
        assert_eq!(err.ast_path(), Some("pages[0].root.spec.slices[1].value"));
    }

    for non_finite_r in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        let mut doc: DocumentSpec = serde_json::from_value(polar_doc(valid_donut_spec())).unwrap();
        let PageEntrySpec::Page(page) = &mut doc.pages[0];
        let Some(NodeSpec::Chart(chart_node)) = page.root.as_mut() else {
            panic!("expected Chart node");
        };
        let ChartSpec::Donut(ref mut donut) = chart_node.spec else {
            panic!("expected Donut");
        };
        donut.inner_radius_ratio = Some(non_finite_r);
        let err = validate_document(&doc).unwrap_err();
        assert_eq!(err.code(), ErrorCode::InvalidValue);
        assert_eq!(err.ast_path(), Some("pages[0].root.spec.innerRadiusRatio"));
    }

    // Out-of-range innerRadiusRatio (< 0.25 or > 0.85).
    for bad_ratio in [0.0, 0.24, 0.86, 1.0, -0.5] {
        let mut bad = valid_donut_spec();
        bad["innerRadiusRatio"] = json!(bad_ratio);
        assert_ingest_err(
            &polar_doc(bad),
            ErrorCode::InvalidValue,
            "pages[0].root.spec.innerRadiusRatio",
        );
    }

    // Overflowing slice sum (`1e308 + 1e308`).
    let mut sum_overflow = valid_pie_spec();
    sum_overflow["slices"] = json!([
        { "label": "Big A", "value": 1e308 },
        { "label": "Big B", "value": 1e308 }
    ]);
    assert_ingest_err(
        &polar_doc(sum_overflow),
        ErrorCode::InvalidChart,
        "pages[0].root.spec.slices[1].value",
    );

    // Underflowing share (`1e-308 / 1e308 == 0.0`).
    let mut share_underflow = valid_donut_spec();
    share_underflow["slices"] = json!([
        { "label": "Huge", "value": 1e308 },
        { "label": "Tiny", "value": 1e-308 }
    ]);
    assert_ingest_err(
        &polar_doc(share_underflow),
        ErrorCode::InvalidChart,
        "pages[0].root.spec.slices[1].value",
    );

    // Malformed / control-char / overflowing valueFmt & percentFmt.
    let mut bad_vfmt = valid_pie_spec();
    bad_vfmt["valueFmt"] = json!("plain");
    assert_ingest_err(
        &polar_doc(bad_vfmt),
        ErrorCode::InvalidChart,
        "pages[0].root.spec.valueFmt",
    );
    let mut ctrl_pfmt = valid_pie_spec();
    ctrl_pfmt["percentFmt"] = json!("{:.0%}\n");
    assert_ingest_err(
        &polar_doc(ctrl_pfmt),
        ErrorCode::ControlCharacter,
        "pages[0].root.spec.percentFmt",
    );
    let mut bad_pfmt = valid_donut_spec();
    bad_pfmt["percentFmt"] = json!("{:.101f}");
    assert_ingest_err(
        &polar_doc(bad_pfmt),
        ErrorCode::InvalidChart,
        "pages[0].root.spec.percentFmt",
    );
    let mut overflow_vfmt = valid_pie_spec();
    overflow_vfmt["slices"] = json!([{ "label": "Huge", "value": 1e308 }]);
    overflow_vfmt["valueFmt"] = json!("{:.0%}");
    assert_ingest_err(
        &polar_doc(overflow_vfmt),
        ErrorCode::InvalidChart,
        "pages[0].root.spec.slices[0].value",
    );

    // legendNcol == 0.
    let mut zero_ncol = valid_pie_spec();
    zero_ncol["legendNcol"] = json!(0);
    assert_ingest_err(
        &polar_doc(zero_ncol),
        ErrorCode::InvalidValue,
        "pages[0].root.spec.legendNcol",
    );

    // Unknown color token & invalid hex literal.
    let mut unknown_tok = valid_pie_spec();
    unknown_tok["slices"][1]["color"] = json!("noSuchToken");
    assert_ingest_err(
        &polar_doc(unknown_tok),
        ErrorCode::UnknownColorToken,
        "pages[0].root.spec.slices[1].color",
    );
    let mut bad_hex = valid_donut_spec();
    bad_hex["slices"][0]["color"] = json!("#fff");
    assert_ingest_err(
        &polar_doc(bad_hex),
        ErrorCode::InvalidColor,
        "pages[0].root.spec.slices[0].color",
    );
}

#[test]
fn phase2_scenario_5_pass1_rejects_unrepresentable_polar_sweeps_and_accepts_valid_extremes() {
    let invalid_cases: &[(&[f64], usize)] = &[
        (&[1e17, 1.0], 1),
        (&[1.0, 1e17], 0),
        (&[1e16, 1.0], 1),
        (&[5e15, 5e15, 1.0], 2),
        (&[1e13, 1.0], 1),
        (&[1e-11, 1.591_579_008_406_408_3e-13, 1.0], 1),
    ];

    for &(values, offending_idx) in invalid_cases {
        let expected_path = format!("pages[0].root.spec.slices[{offending_idx}].value");
        let slices_json: Vec<Value> = values
            .iter()
            .enumerate()
            .map(|(i, &v)| json!({ "label": format!("S{i}"), "value": v }))
            .collect();
        for mut spec in [valid_pie_spec(), valid_donut_spec()] {
            spec["slices"] = json!(slices_json);
            assert_ingest_err(&polar_doc(spec), ErrorCode::InvalidChart, &expected_path);
        }
    }

    // Valid extreme dynamic ratios and small equal slices still ingest cleanly.
    let valid_cases: Vec<Vec<f64>> = vec![
        vec![1e12, 1.0],
        vec![1.0, 1e12],
        vec![1e-308, 1e-308],
        vec![5e-324, 5e-324],
        vec![1e-308; 32],
    ];
    for values in valid_cases {
        let slices_json: Vec<Value> = values
            .iter()
            .enumerate()
            .map(|(i, &v)| json!({ "label": format!("S{i}"), "value": v }))
            .collect();
        for mut spec in [valid_pie_spec(), valid_donut_spec()] {
            spec["slices"] = json!(slices_json);
            spec["valueFmt"] = json!("{:.2f}");
            let raw = serde_json::to_string(&polar_doc(spec)).unwrap();
            ingest_json(&raw).unwrap_or_else(|err| {
                panic!("valid polar values {values:?} must ingest cleanly, got {err:?}")
            });
        }
    }
}
