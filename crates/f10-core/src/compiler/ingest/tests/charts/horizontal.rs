use super::*;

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

    // 9b. FB-007: `colorMode: "bySign"` valid baseline, mutual exclusion, and eager validation.
    let mut hb_by_sign = base.clone();
    hb_by_sign["pages"][0]["root"]["spec"] = json!({
        "type": "horizontalBars",
        "categories": ["Queenstown", "Auckland"],
        "values": [0.03, -0.047],
        "colorMode": "bySign",
        "highlightIndex": 1,
        "positiveColor": "#15803d",
        "negativeColor": "accent",
        "highlightColor": "#991b1b",
        "positiveLabel": "Gain",
        "negativeLabel": "Decline",
        "highlightLabel": "Auckland"
    });
    let validated_sign = ingest_value(&hb_by_sign).unwrap();
    let ValidatedNode::Chart(ref chart_sign) = validated_sign.node(NodeId::new(0)).unwrap().kind
    else {
        panic!("expected Chart node");
    };
    let ValidatedChartSpec::HorizontalBars(ref hb_sign) = chart_sign.spec else {
        panic!("expected ValidatedChartSpec::HorizontalBars");
    };
    assert_eq!(hb_sign.color_mode, crate::spec::BarColorMode::BySign);
    assert_eq!(hb_sign.positive_label.as_deref(), Some("Gain"));
    assert_eq!(hb_sign.negative_label.as_deref(), Some("Decline"));

    // Default / `"uniform"` rejects positive/negative color & label fields (`INVALID_CHART`).
    for (field, val) in [
        ("positiveColor", json!("accent")),
        ("negativeColor", json!("#991b1b")),
        ("positiveLabel", json!("Gain")),
        ("negativeLabel", json!("Loss")),
    ] {
        let mut bad = base.clone();
        bad["pages"][0]["root"]["spec"] = json!({
            "type": "horizontalBars",
            "categories": ["A"],
            "values": [1.0],
            field: val
        });
        let err = ingest_value(&bad).unwrap_err();
        assert_eq!(err.code(), ErrorCode::InvalidChart, "field={field}");
        assert_eq!(
            err.ast_path(),
            Some(format!("pages[0].root.spec.{field}").as_str())
        );
    }

    // `"bySign"` rejects `barColor` and `barLabel` (`INVALID_CHART`).
    for (field, val) in [("barColor", json!("accent")), ("barLabel", json!("All"))] {
        let mut bad = base.clone();
        bad["pages"][0]["root"]["spec"] = json!({
            "type": "horizontalBars",
            "categories": ["A"],
            "values": [1.0],
            "colorMode": "bySign",
            field: val
        });
        let err = ingest_value(&bad).unwrap_err();
        assert_eq!(err.code(), ErrorCode::InvalidChart, "field={field}");
        assert_eq!(
            err.ast_path(),
            Some(format!("pages[0].root.spec.{field}").as_str())
        );
    }

    // `"bySign"` eagerly validates unknown color tokens and invalid labels.
    let mut bad_pos_tok = base.clone();
    bad_pos_tok["pages"][0]["root"]["spec"] = json!({
        "type": "horizontalBars",
        "categories": ["A"],
        "values": [-1.0],
        "colorMode": "bySign",
        "positiveColor": "noSuchToken"
    });
    let err = ingest_value(&bad_pos_tok).unwrap_err();
    assert_eq!(err.code(), ErrorCode::UnknownColorToken);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.positiveColor"));

    let mut bad_neg_lbl = base.clone();
    bad_neg_lbl["pages"][0]["root"]["spec"] = json!({
        "type": "horizontalBars",
        "categories": ["A"],
        "values": [1.0],
        "colorMode": "bySign",
        "negativeLabel": "  "
    });
    let err = ingest_value(&bad_neg_lbl).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidValue);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.negativeLabel"));

    let mut bad_pos_ctrl = base.clone();
    bad_pos_ctrl["pages"][0]["root"]["spec"] = json!({
        "type": "horizontalBars",
        "categories": ["A"],
        "values": [1.0],
        "colorMode": "bySign",
        "positiveLabel": "Gain\nNow"
    });
    let err = ingest_value(&bad_pos_ctrl).unwrap_err();
    assert_eq!(err.code(), ErrorCode::ControlCharacter);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.positiveLabel"));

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
    let crate::compiler::ingest::chart::ValidatedFootballFieldMode::Uniform { ref ranges, .. } =
        ff.mode
    else {
        panic!("expected ValidatedFootballFieldMode::Uniform");
    };
    assert_eq!(ranges[0].low.to_bits(), 0.0_f64.to_bits());
    assert_eq!(ranges[0].midpoint.unwrap().to_bits(), 0.0_f64.to_bits());
    assert_eq!(ranges[1].low.to_bits(), 0.0_f64.to_bits());
    assert_eq!(ranges[1].high.to_bits(), 0.0_f64.to_bits());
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
            json!({ "type": "footballField", "ranges": [{ "label": " \r ", "low": 1.0, "high": 2.0 }] }),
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
    let mut bad_ncol = base.clone();
    bad_ncol["pages"][0]["root"]["spec"] = json!({
        "type": "footballField",
        "ranges": [{ "label": "A", "low": 10.0, "high": 20.0 }],
        "legendNcol": 0
    });
    let err = ingest_value(&bad_ncol).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidValue);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.legendNcol"));

    // 13. Diverging mode valid baseline: lowers to `ValidatedFootballFieldMode::Diverging`,
    //     normalizes `-0.0` to `+0.0`, and accepts per-range lowColor / highColor overrides.
    let mut div_valid = base.clone();
    div_valid["pages"][0]["root"]["spec"] = json!({
        "type": "footballField",
        "colorMode": "diverging",
        "ranges": [
            {
                "label": "Revenue Growth",
                "low": -0.0,
                "high": 140.0,
                "midpoint": -0.0,
                "lowColor": "accent",
                "highColor": "#15803d"
            },
            {
                "label": "Spot",
                "low": 100.0,
                "high": 100.0,
                "midpoint": 100.0
            }
        ],
        "lowColor": "#b91c1c",
        "highColor": "ink",
        "midpointColor": "accent",
        "lowLabel": "Downside",
        "highLabel": "Upside",
        "midpointLabel": "Base"
    });
    let validated_div = ingest_value(&div_valid).unwrap();
    let ValidatedNode::Chart(ref div_chart) = validated_div.node(NodeId::new(0)).unwrap().kind
    else {
        panic!("expected Chart node");
    };
    let ValidatedChartSpec::FootballField(ref div_ff) = div_chart.spec else {
        panic!("expected ValidatedChartSpec::FootballField");
    };
    let crate::compiler::ingest::chart::ValidatedFootballFieldMode::Diverging {
        ranges: ref div_ranges,
        low_label: ref div_low_label,
        high_label: ref div_high_label,
        ..
    } = div_ff.mode
    else {
        panic!("expected ValidatedFootballFieldMode::Diverging");
    };
    assert_eq!(div_ranges.len(), 2);
    assert_eq!(div_ranges[0].low.to_bits(), 0.0_f64.to_bits());
    assert_eq!(div_ranges[0].midpoint.to_bits(), 0.0_f64.to_bits());
    assert_eq!(div_low_label.as_deref(), Some("Downside"));
    assert_eq!(div_high_label.as_deref(), Some("Upside"));

    // 14. Scenario 3: `colorMode: "uniform"` (omitted or explicit) rejects diverging-only fields
    //     with `INVALID_CHART` at the exact offending `astPath`.
    for (spec_obj, expected_path) in [
        (
            json!({ "type": "footballField", "ranges": [{ "label": "A", "low": 10.0, "high": 20.0, "midpoint": 15.0 }], "lowColor": "#b91c1c" }),
            "pages[0].root.spec.lowColor",
        ),
        (
            json!({ "type": "footballField", "colorMode": "uniform", "ranges": [{ "label": "A", "low": 10.0, "high": 20.0, "midpoint": 15.0 }], "highColor": "#15803d" }),
            "pages[0].root.spec.highColor",
        ),
        (
            json!({ "type": "footballField", "ranges": [{ "label": "A", "low": 10.0, "high": 20.0 }], "lowLabel": "Down" }),
            "pages[0].root.spec.lowLabel",
        ),
        (
            json!({ "type": "footballField", "ranges": [{ "label": "A", "low": 10.0, "high": 20.0 }], "highLabel": "Up" }),
            "pages[0].root.spec.highLabel",
        ),
        (
            json!({ "type": "footballField", "ranges": [{ "label": "A", "low": 10.0, "high": 20.0, "lowColor": "#b91c1c" }] }),
            "pages[0].root.spec.ranges[0].lowColor",
        ),
        (
            json!({ "type": "footballField", "colorMode": "uniform", "ranges": [{ "label": "A", "low": 10.0, "high": 20.0, "highColor": "#15803d" }] }),
            "pages[0].root.spec.ranges[0].highColor",
        ),
    ] {
        let mut doc = base.clone();
        doc["pages"][0]["root"]["spec"] = spec_obj;
        let err = ingest_value(&doc).unwrap_err();
        assert_eq!(err.code(), ErrorCode::InvalidChart, "{expected_path}");
        assert_eq!(err.ast_path(), Some(expected_path));
    }

    // 15. Scenario 3: `colorMode: "diverging"` rejects uniform-only fields and missing midpoints
    //     with `INVALID_CHART` at the exact offending `astPath`.
    for (spec_obj, expected_path) in [
        (
            json!({ "type": "footballField", "colorMode": "diverging", "ranges": [{ "label": "A", "low": 10.0, "high": 20.0, "midpoint": 15.0 }], "barColor": "accent" }),
            "pages[0].root.spec.barColor",
        ),
        (
            json!({ "type": "footballField", "colorMode": "diverging", "ranges": [{ "label": "A", "low": 10.0, "high": 20.0, "midpoint": 15.0 }], "rangeLabel": "Range" }),
            "pages[0].root.spec.rangeLabel",
        ),
        (
            json!({ "type": "footballField", "colorMode": "diverging", "ranges": [{ "label": "A", "low": 10.0, "high": 20.0, "midpoint": 15.0, "color": "accent" }] }),
            "pages[0].root.spec.ranges[0].color",
        ),
        (
            json!({
                "type": "footballField",
                "colorMode": "diverging",
                "ranges": [
                    { "label": "Ok", "low": 10.0, "high": 20.0, "midpoint": 15.0 },
                    { "label": "MissingMid", "low": 10.0, "high": 20.0 }
                ]
            }),
            "pages[0].root.spec.ranges[1].midpoint",
        ),
        (
            json!({ "type": "footballField", "colorMode": "diverging", "ranges": [{ "label": "OOB", "low": 10.0, "high": 20.0, "midpoint": 25.0 }] }),
            "pages[0].root.spec.ranges[0].midpoint",
        ),
    ] {
        let mut doc = base.clone();
        doc["pages"][0]["root"]["spec"] = spec_obj;
        let err = ingest_value(&doc).unwrap_err();
        assert_eq!(err.code(), ErrorCode::InvalidChart, "{expected_path}");
        assert_eq!(err.ast_path(), Some(expected_path));
    }

    // 16. Eager color & label validation in diverging mode (even on degenerate rows or filtered legends).
    for (spec_obj, expected_code, expected_path) in [
        (
            json!({
                "type": "footballField",
                "colorMode": "diverging",
                "ranges": [{ "label": "Degen", "low": 10.0, "high": 10.0, "midpoint": 10.0, "lowColor": "missingTok" }]
            }),
            ErrorCode::UnknownColorToken,
            "pages[0].root.spec.ranges[0].lowColor",
        ),
        (
            json!({
                "type": "footballField",
                "colorMode": "diverging",
                "ranges": [{ "label": "Degen", "low": 10.0, "high": 10.0, "midpoint": 10.0, "highColor": "#zzzzzz" }]
            }),
            ErrorCode::InvalidColor,
            "pages[0].root.spec.ranges[0].highColor",
        ),
        (
            json!({
                "type": "footballField",
                "colorMode": "diverging",
                "ranges": [{ "label": "A", "low": 10.0, "high": 20.0, "midpoint": 15.0 }],
                "lowColor": "missingLow"
            }),
            ErrorCode::UnknownColorToken,
            "pages[0].root.spec.lowColor",
        ),
        (
            json!({
                "type": "footballField",
                "colorMode": "diverging",
                "ranges": [{ "label": "A", "low": 10.0, "high": 20.0, "midpoint": 15.0 }],
                "highColor": "#badhex"
            }),
            ErrorCode::InvalidColor,
            "pages[0].root.spec.highColor",
        ),
        (
            json!({
                "type": "footballField",
                "colorMode": "diverging",
                "ranges": [{ "label": "DownOnly", "low": 10.0, "high": 20.0, "midpoint": 20.0 }],
                "highLabel": "   ",
                "legendLoc": "none"
            }),
            ErrorCode::InvalidValue,
            "pages[0].root.spec.highLabel",
        ),
        (
            json!({
                "type": "footballField",
                "colorMode": "diverging",
                "ranges": [{ "label": "UpOnly", "low": 10.0, "high": 20.0, "midpoint": 10.0 }],
                "lowLabel": "Bad\nLabel"
            }),
            ErrorCode::ControlCharacter,
            "pages[0].root.spec.lowLabel",
        ),
    ] {
        let mut doc = base.clone();
        doc["pages"][0]["root"]["spec"] = spec_obj;
        let err = ingest_value(&doc).unwrap_err();
        assert_eq!(err.code(), expected_code, "{expected_path}");
        assert_eq!(err.ast_path(), Some(expected_path));
    }

    // Non-finite midpoint in diverging mode -> INVALID_VALUE at `...ranges[0].midpoint`.
    let mut div_nan: DocumentSpec = serde_json::from_value(div_valid).unwrap();
    let PageEntrySpec::Page(page) = &mut div_nan.pages[0];
    let Some(NodeSpec::Chart(node)) = &mut page.root else {
        panic!("expected chart");
    };
    let ChartSpec::FootballField(ff_mut) = &mut node.spec else {
        panic!("expected footballField");
    };
    ff_mut.ranges[0].midpoint = Some(f64::NAN);
    let err = validate_document(&div_nan).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidValue);
    assert_eq!(
        err.ast_path(),
        Some("pages[0].root.spec.ranges[0].midpoint")
    );
}

#[test]
fn stacked_horizontal_bars_scenario_2_and_3_pass1_validation_ast_paths_and_value_fmt_gating() {
    use crate::compiler::ingest::chart::ValidatedChartSpec;
    use crate::spec::{ChartSpec, DocumentSpec, NodeSpec, PageEntrySpec, SegmentLabelMode};

    let base = chart_doc_base();

    // 1. Valid baseline: normalizes `-0.0` to `+0.0`, propagates `segmentLabels`, and uses
    //    `ValueLabelHeadroom::Disabled` (so `1.45e308` with `showTotals: true` does NOT overflow).
    let mut valid = base.clone();
    valid["pages"][0]["root"]["spec"] = json!({
        "type": "stackedHorizontalBars",
        "categories": ["Eng", "GTM"],
        "series": [
            { "name": "Core", "values": [60.0, -0.0], "color": "accent" },
            { "name": "Growth", "values": [40.0, 50.0] }
        ],
        "axisLabel": "Share",
        "valueFmt": "{:.0f}",
        "xLim": { "min": 0.0, "max": 100.0 },
        "showTotals": true,
        "segmentLabels": "fit",
        "legendLoc": "top",
        "legendNcol": 2
    });
    let validated = ingest_value(&valid).unwrap();
    let ValidatedNode::Chart(ref chart) = validated.node(NodeId::new(0)).unwrap().kind else {
        panic!("expected Chart node");
    };
    let ValidatedChartSpec::StackedHorizontalBars(ref shb) = chart.spec else {
        panic!("expected ValidatedChartSpec::StackedHorizontalBars");
    };
    assert_eq!(shb.series[0].values[1].to_bits(), 0.0_f64.to_bits());
    assert_eq!(shb.segment_labels, SegmentLabelMode::Fit);
    assert!(shb.show_totals);

    // Zero headroom under auto-domain (`ValueLabelHeadroom::Disabled`): `1.45e308` passes with `showTotals: true`.
    let mut no_headroom = base.clone();
    no_headroom["pages"][0]["root"]["spec"] = json!({
        "type": "stackedHorizontalBars",
        "categories": ["Max"],
        "series": [{ "name": "S0", "values": [1.45e308] }],
        "showTotals": true
    });
    assert!(ingest_value(&no_headroom).is_ok());

    // 2. Empty categories / empty series / mismatched value length / unknown color token.
    let mut empty_cats = valid.clone();
    empty_cats["pages"][0]["root"]["spec"]["categories"] = json!([]);
    let err = ingest_value(&empty_cats).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.categories"));

    let mut empty_series = valid.clone();
    empty_series["pages"][0]["root"]["spec"]["series"] = json!([]);
    let err = ingest_value(&empty_series).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.series"));

    let mut len_mismatch = valid.clone();
    len_mismatch["pages"][0]["root"]["spec"]["series"][1]["values"] = json!([10.0]);
    let err = ingest_value(&len_mismatch).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.series[1].values"));

    let mut unknown_token = valid.clone();
    unknown_token["pages"][0]["root"]["spec"]["series"][0]["color"] = json!("doesNotExist");
    let err = ingest_value(&unknown_token).unwrap_err();
    assert_eq!(err.code(), ErrorCode::UnknownColorToken);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.series[0].color"));

    // 3. Non-finite entry via programmatic `validate_document`.
    let mut doc_nan: DocumentSpec = serde_json::from_value(valid.clone()).unwrap();
    if let PageEntrySpec::Page(page) = &mut doc_nan.pages[0]
        && let Some(NodeSpec::Chart(chart_node)) = &mut page.root
    {
        let ChartSpec::StackedHorizontalBars(ref mut shb_mut) = chart_node.spec else {
            panic!("expected StackedHorizontalBars");
        };
        shb_mut.series[1].values[0] = f64::INFINITY;
    }
    let err = validate_document(&doc_nan).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidValue);
    assert_eq!(
        err.ast_path(),
        Some("pages[0].root.spec.series[1].values[0]")
    );

    // 4. Cumulative positive and negative `f64` overflow -> exact `...series[s].values[c]`.
    let mut pos_ovf = base.clone();
    pos_ovf["pages"][0]["root"]["spec"] = json!({
        "type": "stackedHorizontalBars",
        "categories": ["R0", "R1"],
        "series": [
            { "name": "A", "values": [10.0, 1.0e308] },
            { "name": "B", "values": [10.0, 1.0e308] }
        ]
    });
    let err = ingest_value(&pos_ovf).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(
        err.ast_path(),
        Some("pages[0].root.spec.series[1].values[1]")
    );

    let mut neg_ovf = base.clone();
    neg_ovf["pages"][0]["root"]["spec"] = json!({
        "type": "stackedHorizontalBars",
        "categories": ["R0"],
        "series": [
            { "name": "A", "values": [-1.0e308] },
            { "name": "B", "values": [-1.0e308] }
        ]
    });
    let err = ingest_value(&neg_ovf).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(
        err.ast_path(),
        Some("pages[0].root.spec.series[1].values[0]")
    );

    // 5. Rejects vertical-only `lineOverlay` and clustered-only `growthArrow` series indices.
    let mut bad_lo = valid.clone();
    bad_lo["pages"][0]["root"]["spec"]["marks"] = json!([
        { "type": "lineOverlay", "values": [10.0, 20.0], "axis": { "type": "primary" } }
    ]);
    let err = ingest_value(&bad_lo).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.marks[0]"));

    let mut bad_ga_start = valid.clone();
    bad_ga_start["pages"][0]["root"]["spec"]["marks"] = json!([
        {
            "type": "growthArrow",
            "startIndex": 0,
            "endIndex": 1,
            "startSeriesIndex": 0,
            "startValue": 10.0,
            "endValue": 20.0,
            "label": "+10"
        }
    ]);
    let err = ingest_value(&bad_ga_start).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(
        err.ast_path(),
        Some("pages[0].root.spec.marks[0].startSeriesIndex")
    );

    let mut bad_ga_end = valid.clone();
    bad_ga_end["pages"][0]["root"]["spec"]["marks"] = json!([
        {
            "type": "growthArrow",
            "startIndex": 0,
            "endIndex": 1,
            "endSeriesIndex": 1,
            "startValue": 10.0,
            "endValue": 20.0,
            "label": "+10"
        }
    ]);
    let err = ingest_value(&bad_ga_end).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(
        err.ast_path(),
        Some("pages[0].root.spec.marks[0].endSeriesIndex")
    );

    // 6. Invalid `xLim` and net-total `%` overflow even with `showTotals: false`.
    for bad_xlim in [
        json!({ "min": 50.0, "max": 50.0 }),
        json!({ "min": -1.0e308, "max": 1.0e308 }),
    ] {
        let mut doc = valid.clone();
        doc["pages"][0]["root"]["spec"]["xLim"] = bad_xlim;
        let err = ingest_value(&doc).unwrap_err();
        assert_eq!(err.code(), ErrorCode::InvalidChart);
        assert_eq!(err.ast_path(), Some("pages[0].root.spec.xLim"));
    }

    let mut bad_net_pct = base.clone();
    bad_net_pct["pages"][0]["root"]["spec"] = json!({
        "type": "stackedHorizontalBars",
        "categories": ["R0"],
        "series": [
            { "name": "A", "values": [1.0e306] },
            { "name": "B", "values": [1.0e306] }
        ],
        "valueFmt": "{:.0%}",
        "xLim": { "min": 0.0, "max": 1.0 },
        "showTotals": false
    });
    let err = ingest_value(&bad_net_pct).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.series"));

    // 7. Scenario 3: cancelling extreme values `[1e308]` and `[-1e308]` with `valueFmt: "{:.0%}"`
    //    and explicit `xLim: [-1, 1]` pass with `segmentLabels: "none"` and fail with `"fit"` at `...series[0].values[0]`.
    let mut cancel_none = base.clone();
    cancel_none["pages"][0]["root"]["spec"] = json!({
        "type": "stackedHorizontalBars",
        "categories": ["R0"],
        "series": [
            { "name": "Pos", "values": [1.0e308] },
            { "name": "Neg", "values": [-1.0e308] }
        ],
        "valueFmt": "{:.0%}",
        "xLim": { "min": -1.0, "max": 1.0 },
        "segmentLabels": "none"
    });
    ingest_value(&cancel_none)
        .expect("stackedHorizontalBars cancelling extremes must pass when segmentLabels is none");

    let mut cancel_fit = cancel_none;
    cancel_fit["pages"][0]["root"]["spec"]["segmentLabels"] = json!("fit");
    let err = ingest_value(&cancel_fit).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(
        err.ast_path(),
        Some("pages[0].root.spec.series[0].values[0]")
    );
}

#[test]
fn editorial_tier_1a_pass1_horizontal_chrome_validation() {
    use crate::compiler::ingest::chart::ValidatedChartSpec;
    use crate::spec::{ChartVisibility, TickUnitMode, XAxisPosition};

    let base = chart_doc_base();

    let templates = [
        json!({ "type": "horizontalBars", "categories": ["A", "B"], "values": [10.0, 20.0] }),
        json!({ "type": "groupedHorizontalBars", "categories": ["A", "B"], "series": [{ "name": "S", "values": [10.0, 20.0] }] }),
        json!({ "type": "stackedHorizontalBars", "categories": ["A", "B"], "series": [{ "name": "S", "values": [10.0, 20.0] }] }),
        json!({ "type": "footballField", "ranges": [{ "label": "DCF", "low": 10.0, "high": 20.0 }] }),
    ];

    for template in templates {
        // Valid: top X-axis + tick marks + tickUnits: topOnly.
        let mut ok_doc = base.clone();
        let mut ok_spec = template.clone();
        ok_spec["xAxisPosition"] = json!("top");
        ok_spec["tickMarks"] = json!("visible");
        ok_spec["tickUnits"] = json!("topOnly");
        ok_spec["gridlines"] = json!("hidden");
        ok_doc["pages"][0]["root"]["spec"] = ok_spec;
        let validated = ingest_value(&ok_doc).unwrap();
        let ValidatedNode::Chart(ref chart) = validated.node(NodeId::new(0)).unwrap().kind else {
            panic!("expected Chart");
        };
        let chrome = match &chart.spec {
            ValidatedChartSpec::HorizontalBars(s) => s.chrome,
            ValidatedChartSpec::GroupedHorizontalBars(s) => s.chrome,
            ValidatedChartSpec::StackedHorizontalBars(s) => s.chrome,
            ValidatedChartSpec::FootballField(s) => s.chrome,
            other => panic!("unexpected preset {other:?}"),
        };
        assert_eq!(chrome.x_axis_position, XAxisPosition::Top);
        assert_eq!(chrome.tick_marks, ChartVisibility::Visible);
        assert_eq!(chrome.tick_units, TickUnitMode::TopOnly);
        assert_eq!(chrome.gridlines, ChartVisibility::Hidden);

        // Invalid: valueAxis: hidden + tickMarks: visible rejected at `...spec.tickMarks`.
        let mut bad_doc = base.clone();
        let mut bad_spec = template;
        bad_spec["valueAxis"] = json!("hidden");
        bad_spec["tickMarks"] = json!("visible");
        bad_doc["pages"][0]["root"]["spec"] = bad_spec;
        let err = ingest_value(&bad_doc).unwrap_err();
        assert_eq!(err.code(), ErrorCode::InvalidChart);
        assert_eq!(err.ast_path(), Some("pages[0].root.spec.tickMarks"));
    }
}

#[test]
fn lollipop_scenario_1_horizontal_bars_serde_pass1_ordering_and_headroom() {
    use crate::charts::ValueLabelMode;
    use crate::compiler::ingest::chart::ValidatedChartSpec;
    use crate::spec::{BarStyle, ChartSpec, HorizontalBarsSpec};

    let base = chart_doc_base();

    // 1. Serde default omission and round-trip.
    let parsed_default: ChartSpec = serde_json::from_value(json!({
        "type": "horizontalBars",
        "categories": ["North", "South"],
        "values": [40.0, 20.0]
    }))
    .unwrap();
    let ChartSpec::HorizontalBars(ref hb_default) = parsed_default else {
        panic!("expected HorizontalBars");
    };
    assert_eq!(hb_default.style, BarStyle::Bar);
    assert!(
        serde_json::to_value(&parsed_default)
            .unwrap()
            .get("style")
            .is_none()
    );

    let parsed_lollipop: HorizontalBarsSpec = serde_json::from_value(json!({
        "categories": ["North"],
        "values": [40.0],
        "style": "lollipop"
    }))
    .unwrap();
    assert_eq!(parsed_lollipop.style, BarStyle::Lollipop);
    assert_eq!(
        serde_json::to_value(&parsed_lollipop).unwrap()["style"],
        json!("lollipop")
    );

    // 2. Unknown runtime `style` -> `INVALID_JSON`.
    let mut bad_style = base.clone();
    bad_style["pages"][0]["root"]["spec"] = json!({
        "type": "horizontalBars",
        "categories": ["North"],
        "values": [40.0],
        "style": "dot"
    });
    let err = ingest_value(&bad_style).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidJson);

    // 3. Valid `lollipop` with omitted or explicit `outside` placement; `insideCenter`/`insideEnd` rejected.
    for placement in [None, Some("outside")] {
        let mut doc = base.clone();
        let mut spec = json!({
            "type": "horizontalBars",
            "categories": ["North", "South"],
            "values": [40.0, -10.0],
            "style": "lollipop",
            "colorMode": "bySign",
            "showValues": true
        });
        if let Some(p) = placement {
            spec["valueLabelPlacement"] = json!(p);
        }
        doc["pages"][0]["root"]["spec"] = spec;
        let validated = ingest_value(&doc).unwrap();
        let ValidatedNode::Chart(ref chart) = validated.node(NodeId::new(0)).unwrap().kind else {
            panic!("expected Chart");
        };
        let ValidatedChartSpec::HorizontalBars(ref hb) = chart.spec else {
            panic!("expected HorizontalBars");
        };
        assert_eq!(hb.style, BarStyle::Lollipop);
        assert_eq!(hb.value_label_mode, ValueLabelMode::Outside);
    }

    for bad_placement in ["insideCenter", "insideEnd"] {
        let mut doc = base.clone();
        doc["pages"][0]["root"]["spec"] = json!({
            "type": "horizontalBars",
            "categories": ["North"],
            "values": [40.0],
            "style": "lollipop",
            "valueLabelPlacement": bad_placement
        });
        let err = ingest_value(&doc).unwrap_err();
        assert_eq!(err.code(), ErrorCode::InvalidChart);
        assert_eq!(
            err.ast_path(),
            Some("pages[0].root.spec.valueLabelPlacement")
        );
    }

    // 4. `showValues: false` + `valueLabelPlacement: "outside"` rejected.
    let mut hidden_outside = base.clone();
    hidden_outside["pages"][0]["root"]["spec"] = json!({
        "type": "horizontalBars",
        "categories": ["North"],
        "values": [40.0],
        "style": "lollipop",
        "showValues": false,
        "valueLabelPlacement": "outside"
    });
    let err = ingest_value(&hidden_outside).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(
        err.ast_path(),
        Some("pages[0].root.spec.valueLabelPlacement")
    );

    // 5. Pass 1 ordering parity with `vertical.rs`: `valueLabelPlacement` and `valueLabels`
    //    are validated BEFORE `xLim`.
    let mut ordering_placement = base.clone();
    ordering_placement["pages"][0]["root"]["spec"] = json!({
        "type": "horizontalBars",
        "categories": ["North"],
        "values": [40.0],
        "style": "lollipop",
        "valueLabelPlacement": "insideEnd",
        "xLim": { "min": 50.0, "max": 50.0 }
    });
    let err = ingest_value(&ordering_placement).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(
        err.ast_path(),
        Some("pages[0].root.spec.valueLabelPlacement")
    );

    let mut ordering_labels = base.clone();
    ordering_labels["pages"][0]["root"]["spec"] = json!({
        "type": "horizontalBars",
        "categories": ["North", "South"],
        "values": [40.0, 20.0],
        "valueLabels": ["only-one"],
        "xLim": { "min": 50.0, "max": 50.0 }
    });
    let err = ingest_value(&ordering_labels).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.valueLabels"));

    // 6. Auto-domain 12% headroom enabled for `horizontalBars` lollipop even with `showValues: false`,
    //    while `style: "bar"` keeps `ValueLabelHeadroom::Disabled`.
    let mut bar_max = base.clone();
    bar_max["pages"][0]["root"]["spec"] = json!({
        "type": "horizontalBars",
        "categories": ["Max"],
        "values": [1.45e308],
        "showValues": false
    });
    assert!(ingest_value(&bar_max).is_ok());

    let mut lolli_max = bar_max;
    lolli_max["pages"][0]["root"]["spec"]["style"] = json!("lollipop");
    let err = ingest_value(&lolli_max).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.values"));
}
