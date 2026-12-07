use super::*;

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
