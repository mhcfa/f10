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
            start_series_index: None,
            end_series_index: None,
            start_value: bad_start,
            end_value: bad_end,
            label: "+1".to_owned(),
            color: None,
            style: crate::spec::GrowthArrowStyle::Pill,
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

#[test]
fn c07_scenario_2_and_3_pass1_line_overlay_validation_and_multi_scenario_end_labels() {
    use crate::compiler::ingest::chart::{
        ValidatedChartMark, ValidatedChartSpec, ValidatedLineOverlayAxis,
    };
    use crate::spec::{
        AxisLimitsSpec, ChartMarkSpec, ChartSpec, LineOverlayAxisSpec, LineOverlayMarkSpec,
        SeriesMarker, ValueDomainMode,
    };

    let base = chart_doc_base();

    // 1. Valid primary + secondary marks with `-0.0` normalized to `+0.0` in values and axis.yLim.
    let mut valid_doc = base.clone();
    valid_doc["pages"][0]["root"]["spec"] = json!({
        "type": "timelineBars",
        "categories": ["FY23", "FY24", "FY25"],
        "values": [100.0, 120.0, 145.0],
        "valueFmt": "${:.0f}M",
        "marks": [
            {
                "type": "lineOverlay",
                "values": [-0.0, null, 130.0],
                "axis": { "type": "primary" },
                "label": "Prior Plan",
                "color": "accent"
            },
            {
                "type": "lineOverlay",
                "values": [0.22, -0.0, 0.28],
                "axis": {
                    "type": "secondary",
                    "axisLabel": "Margin (%)",
                    "valueFmt": "{:.0%}",
                    "yLim": { "min": -0.0, "max": 0.5 },
                    "domainMode": "zeroAnchored"
                },
                "label": "EBITDA Margin",
                "showValues": true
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
    assert_eq!(tb.marks.len(), 2);
    let ValidatedChartMark::LineOverlay(ref primary_lo) = tb.marks[0] else {
        panic!("expected primary lineOverlay");
    };
    assert_eq!(primary_lo.values[0].unwrap().to_bits(), 0.0_f64.to_bits());
    assert_eq!(primary_lo.values[1], None);
    assert_eq!(primary_lo.axis, ValidatedLineOverlayAxis::Primary);

    let ValidatedChartMark::LineOverlay(ref sec_lo) = tb.marks[1] else {
        panic!("expected secondary lineOverlay");
    };
    assert_eq!(sec_lo.values[1].unwrap().to_bits(), 0.0_f64.to_bits());
    match &sec_lo.axis {
        ValidatedLineOverlayAxis::Secondary {
            axis_label,
            value_fmt,
            y_lim,
            domain_mode,
        } => {
            assert_eq!(axis_label.as_deref(), Some("Margin (%)"));
            assert!(value_fmt.is_some());
            let (lo_lim, hi_lim) = y_lim.expect("expected y_lim");
            assert_eq!(lo_lim.to_bits(), 0.0_f64.to_bits());
            assert_eq!(hi_lim, 0.5);
            assert_eq!(*domain_mode, Some(ValueDomainMode::ZeroAnchored));
        }
        ValidatedLineOverlayAxis::Primary => panic!("expected secondary axis"),
    }

    // 2. Horizontal presets reject both `primary` and `secondary` lineOverlay at `...marks[0]`
    //    (even when values length is wrong, proving orientation check runs first).
    for axis_json in [json!({ "type": "primary" }), json!({ "type": "secondary" })] {
        for horiz_spec in [
            json!({
                "type": "horizontalBars",
                "categories": ["A", "B"],
                "values": [10.0, 20.0],
                "marks": [{ "type": "lineOverlay", "values": [1.0], "axis": axis_json }]
            }),
            json!({
                "type": "groupedHorizontalBars",
                "categories": ["A", "B"],
                "series": [{ "name": "S1", "values": [10.0, 20.0] }],
                "marks": [{ "type": "lineOverlay", "values": [1.0, 2.0], "axis": axis_json }]
            }),
            json!({
                "type": "footballField",
                "ranges": [{ "label": "DCF", "low": 10.0, "high": 20.0 }],
                "marks": [{ "type": "lineOverlay", "values": [15.0], "axis": axis_json }]
            }),
        ] {
            let mut doc = base.clone();
            doc["pages"][0]["root"]["spec"] = horiz_spec;
            let err = ingest_value(&doc).unwrap_err();
            assert_eq!(err.code(), ErrorCode::InvalidChart);
            assert_eq!(err.ast_path(), Some("pages[0].root.spec.marks[0]"));
        }
    }

    // 3. Mismatched `values` length cites `categories` on timelineBars and `steps` on varianceBridge.
    for (spec_json, expected_slot_word) in [
        (
            json!({
                "type": "timelineBars",
                "categories": ["Q1", "Q2"],
                "values": [10.0, 20.0],
                "marks": [{ "type": "lineOverlay", "values": [10.0], "axis": { "type": "primary" } }]
            }),
            "`categories`",
        ),
        (
            json!({
                "type": "varianceBridge",
                "steps": [
                    { "label": "Start", "kind": "total", "value": 100.0 },
                    { "label": "Delta", "kind": "delta", "value": 20.0 }
                ],
                "marks": [{ "type": "lineOverlay", "values": [10.0, 20.0, 30.0], "axis": { "type": "primary" } }]
            }),
            "`steps`",
        ),
    ] {
        let mut doc = base.clone();
        doc["pages"][0]["root"]["spec"] = spec_json;
        let err = ingest_value(&doc).unwrap_err();
        assert_eq!(err.code(), ErrorCode::InvalidChart);
        assert_eq!(err.ast_path(), Some("pages[0].root.spec.marks[0].values"));
        assert!(
            err.to_string().contains(expected_slot_word),
            "expected {expected_slot_word} in {err}"
        );
    }

    // 4. All-null `values` rejected at `...marks[0].values`.
    let mut all_null = base.clone();
    all_null["pages"][0]["root"]["spec"] = json!({
        "type": "timelineBars",
        "categories": ["Q1", "Q2"],
        "values": [10.0, 20.0],
        "marks": [{ "type": "lineOverlay", "values": [null, null], "axis": { "type": "primary" } }]
    });
    let err = ingest_value(&all_null).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.marks[0].values"));

    // 5. Non-finite `Some(v)` rejected via validate_document at `...marks[0].values[v]`.
    let base_parsed: DocumentSpec = serde_json::from_value(valid_doc.clone()).unwrap();
    for bad_val in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        let mut parsed = base_parsed.clone();
        let PageEntrySpec::Page(page) = &mut parsed.pages[0];
        let Some(NodeSpec::Chart(node)) = &mut page.root else {
            panic!();
        };
        let ChartSpec::TimelineBars(tb_mut) = &mut node.spec else {
            panic!();
        };
        tb_mut.marks = vec![ChartMarkSpec::LineOverlay(LineOverlayMarkSpec {
            interpolation: crate::spec::LineInterpolation::Linear,
            values: vec![Some(10.0), None, Some(bad_val)],
            axis: LineOverlayAxisSpec::Primary {},
            label: None,
            color: None,
            line_style: None,
            marker: SeriesMarker::Auto,
            emphasis: crate::spec::SeriesEmphasis::Secondary,
            marker_placement: None,
            show_values: false,
        })];
        let err = validate_document(&parsed).unwrap_err();
        assert_eq!(err.code(), ErrorCode::InvalidValue);
        assert_eq!(
            err.ast_path(),
            Some("pages[0].root.spec.marks[0].values[2]")
        );
    }

    // 6. Second `secondary` lineOverlay rejected at `...marks[2].axis` (multiple `primary` allowed).
    let mut dup_sec = base.clone();
    dup_sec["pages"][0]["root"]["spec"] = json!({
        "type": "timelineBars",
        "categories": ["Q1", "Q2"],
        "values": [10.0, 20.0],
        "marks": [
            { "type": "lineOverlay", "values": [12.0, 18.0], "axis": { "type": "primary" } },
            { "type": "lineOverlay", "values": [0.2, 0.3], "axis": { "type": "secondary" } },
            { "type": "lineOverlay", "values": [0.4, 0.5], "axis": { "type": "secondary" } }
        ]
    });
    let err = ingest_value(&dup_sec).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.marks[2].axis"));

    // 7. Control char checked before blank on `axis.axisLabel` and `label`.
    for (bad_text, expected_code) in [
        ("\t", ErrorCode::ControlCharacter),
        (" \n ", ErrorCode::ControlCharacter),
        ("", ErrorCode::InvalidValue),
        ("   ", ErrorCode::InvalidValue),
    ] {
        let mut doc_axis = base.clone();
        doc_axis["pages"][0]["root"]["spec"] = json!({
            "type": "timelineBars",
            "categories": ["Q1", "Q2"],
            "values": [10.0, 20.0],
            "marks": [{
                "type": "lineOverlay",
                "values": [0.2, 0.3],
                "axis": { "type": "secondary", "axisLabel": bad_text }
            }]
        });
        let err = ingest_value(&doc_axis).unwrap_err();
        assert_eq!(err.code(), expected_code);
        assert_eq!(
            err.ast_path(),
            Some("pages[0].root.spec.marks[0].axis.axisLabel")
        );

        let mut doc_lbl = base.clone();
        doc_lbl["pages"][0]["root"]["spec"] = json!({
            "type": "timelineBars",
            "categories": ["Q1", "Q2"],
            "values": [10.0, 20.0],
            "marks": [{
                "type": "lineOverlay",
                "values": [10.0, 20.0],
                "axis": { "type": "primary" },
                "label": bad_text
            }]
        });
        let err = ingest_value(&doc_lbl).unwrap_err();
        assert_eq!(err.code(), expected_code);
        assert_eq!(err.ast_path(), Some("pages[0].root.spec.marks[0].label"));
    }

    // 8. Invalid & control-char `axis.valueFmt` syntax at `...marks[0].axis.valueFmt`.
    for (bad_fmt, expected_code) in [
        ("{:.0%}\t", ErrorCode::ControlCharacter),
        ("{:bad}", ErrorCode::InvalidChart),
    ] {
        let mut doc = base.clone();
        doc["pages"][0]["root"]["spec"] = json!({
            "type": "timelineBars",
            "categories": ["Q1", "Q2"],
            "values": [10.0, 20.0],
            "marks": [{
                "type": "lineOverlay",
                "values": [0.2, 0.3],
                "axis": { "type": "secondary", "valueFmt": bad_fmt }
            }]
        });
        let err = ingest_value(&doc).unwrap_err();
        assert_eq!(err.code(), expected_code);
        assert_eq!(
            err.ast_path(),
            Some("pages[0].root.spec.marks[0].axis.valueFmt")
        );
    }

    // 9. Eager `PercentageOverflow` check (even with `showValues: false`) on both primary (preset
    //    `valueFmt`) and secondary (`axis.valueFmt`) attributed to `...marks[0].values[1]`.
    let mut pct_primary = base.clone();
    pct_primary["pages"][0]["root"]["spec"] = json!({
        "type": "timelineBars",
        "categories": ["Q1", "Q2"],
        "values": [0.1, 0.2],
        "valueFmt": "{:.0%}",
        "yLim": { "min": 0.0, "max": 1.0 },
        "marks": [{
            "type": "lineOverlay",
            "values": [0.1, 1.0e307],
            "axis": { "type": "primary" },
            "showValues": false
        }]
    });
    let err = ingest_value(&pct_primary).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(
        err.ast_path(),
        Some("pages[0].root.spec.marks[0].values[1]")
    );

    let mut pct_sec = base.clone();
    pct_sec["pages"][0]["root"]["spec"] = json!({
        "type": "timelineBars",
        "categories": ["Q1", "Q2"],
        "values": [10.0, 20.0],
        "marks": [{
            "type": "lineOverlay",
            "values": [0.1, 1.0e307],
            "axis": {
                "type": "secondary",
                "valueFmt": "{:.0%}",
                "yLim": { "min": 0.0, "max": 1.0 }
            },
            "showValues": false
        }]
    });
    let err = ingest_value(&pct_sec).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(
        err.ast_path(),
        Some("pages[0].root.spec.marks[0].values[1]")
    );

    // 10. Inverted, overflowing, and non-finite `axis.yLim`.
    for bad_lim in [
        json!({ "min": 0.5, "max": 0.5 }),
        json!({ "min": 0.8, "max": 0.2 }),
        json!({ "min": -1.0e308, "max": 1.0e308 }),
    ] {
        let mut doc = base.clone();
        doc["pages"][0]["root"]["spec"] = json!({
            "type": "timelineBars",
            "categories": ["Q1", "Q2"],
            "values": [10.0, 20.0],
            "marks": [{
                "type": "lineOverlay",
                "values": [0.2, 0.4],
                "axis": { "type": "secondary", "yLim": bad_lim }
            }]
        });
        let err = ingest_value(&doc).unwrap_err();
        assert_eq!(err.code(), ErrorCode::InvalidChart);
        assert_eq!(
            err.ast_path(),
            Some("pages[0].root.spec.marks[0].axis.yLim")
        );
    }

    for (min, max, expected_path) in [
        (f64::NAN, 1.0, "pages[0].root.spec.marks[0].axis.yLim.min"),
        (
            0.0,
            f64::INFINITY,
            "pages[0].root.spec.marks[0].axis.yLim.max",
        ),
    ] {
        let mut parsed = base_parsed.clone();
        let PageEntrySpec::Page(page) = &mut parsed.pages[0];
        let Some(NodeSpec::Chart(node)) = &mut page.root else {
            panic!();
        };
        let ChartSpec::TimelineBars(tb_mut) = &mut node.spec else {
            panic!();
        };
        tb_mut.marks = vec![ChartMarkSpec::LineOverlay(LineOverlayMarkSpec {
            interpolation: crate::spec::LineInterpolation::Linear,
            values: vec![Some(0.2), Some(0.3), Some(0.4)],
            axis: LineOverlayAxisSpec::Secondary {
                axis_label: None,
                value_fmt: None,
                y_lim: Some(AxisLimitsSpec { min, max }),
                domain_mode: None,
            },
            label: None,
            color: None,
            line_style: None,
            marker: SeriesMarker::Auto,
            emphasis: crate::spec::SeriesEmphasis::Secondary,
            marker_placement: None,
            show_values: false,
        })];
        let err = validate_document(&parsed).unwrap_err();
        assert_eq!(err.code(), ErrorCode::InvalidValue);
        assert_eq!(err.ast_path(), Some(expected_path));
    }

    // 11. Auto-domain overflow: secondary attributes to `...marks[0].values`; primary attributes
    //     to `...spec.marks` (and both succeed under their respective explicit `yLim`).
    let mut ovf_sec = base.clone();
    ovf_sec["pages"][0]["root"]["spec"] = json!({
        "type": "timelineBars",
        "categories": ["Q1", "Q2"],
        "values": [10.0, 20.0],
        "marks": [{
            "type": "lineOverlay",
            "values": [-1.0e308, 1.0e308],
            "axis": { "type": "secondary" }
        }]
    });
    let err = ingest_value(&ovf_sec).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.marks[0].values"));
    ovf_sec["pages"][0]["root"]["spec"]["marks"][0]["axis"]["yLim"] =
        json!({ "min": 0.0, "max": 1.0 });
    assert!(ingest_value(&ovf_sec).is_ok());

    let mut ovf_prim = base.clone();
    ovf_prim["pages"][0]["root"]["spec"] = json!({
        "type": "timelineBars",
        "categories": ["Q1", "Q2"],
        "values": [10.0, 20.0],
        "marks": [{
            "type": "lineOverlay",
            "values": [-1.0e308, 1.0e308],
            "axis": { "type": "primary" }
        }]
    });
    let err = ingest_value(&ovf_prim).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.marks"));
    ovf_prim["pages"][0]["root"]["spec"]["yLim"] = json!({ "min": 0.0, "max": 30.0 });
    assert!(ingest_value(&ovf_prim).is_ok());

    // 12. Unknown / invalid color token attribution at `...marks[0].color`.
    for (bad_color, expected_code) in [
        ("missingToken", ErrorCode::UnknownColorToken),
        ("#badhex", ErrorCode::InvalidColor),
    ] {
        let mut doc = base.clone();
        doc["pages"][0]["root"]["spec"] = json!({
            "type": "timelineBars",
            "categories": ["Q1", "Q2"],
            "values": [10.0, 20.0],
            "marks": [{
                "type": "lineOverlay",
                "values": [10.0, 20.0],
                "axis": { "type": "primary" },
                "color": bad_color
            }]
        });
        let err = ingest_value(&doc).unwrap_err();
        assert_eq!(err.code(), expected_code);
        assert_eq!(err.ast_path(), Some("pages[0].root.spec.marks[0].color"));
    }

    // 13. Scenario 3: `multiScenarioLines` rejects secondary `lineOverlay` when `endLabels` is
    //     default (`nameAndValue`) or explicit (`name`), accepts `endLabels: "none"`, and accepts
    //     `primary` `lineOverlay` with default `endLabels`.
    for end_labels_opt in [None, Some("nameAndValue"), Some("name")] {
        let mut doc = base.clone();
        let mut msl_spec = json!({
            "type": "multiScenarioLines",
            "categories": ["Q1", "Q2"],
            "series": [{ "name": "Base", "values": [100.0, 120.0] }],
            "marks": [{
                "type": "lineOverlay",
                "values": [0.2, 0.25],
                "axis": { "type": "secondary" },
                "label": "Margin"
            }]
        });
        if let Some(mode) = end_labels_opt {
            msl_spec["endLabels"] = json!(mode);
        }
        doc["pages"][0]["root"]["spec"] = msl_spec;
        let err = ingest_value(&doc).unwrap_err();
        assert_eq!(err.code(), ErrorCode::InvalidChart);
        assert_eq!(err.ast_path(), Some("pages[0].root.spec.endLabels"));
    }

    let mut msl_none = base.clone();
    msl_none["pages"][0]["root"]["spec"] = json!({
        "type": "multiScenarioLines",
        "categories": ["Q1", "Q2"],
        "series": [{ "name": "Base", "values": [100.0, 120.0] }],
        "endLabels": "none",
        "marks": [{
            "type": "lineOverlay",
            "values": [0.2, 0.25],
            "axis": { "type": "secondary", "valueFmt": "{:.0%}" },
            "label": "Margin"
        }]
    });
    assert!(ingest_value(&msl_none).is_ok());

    let mut msl_prim = base;
    msl_prim["pages"][0]["root"]["spec"] = json!({
        "type": "multiScenarioLines",
        "categories": ["Q1", "Q2"],
        "series": [{ "name": "Base", "values": [100.0, 120.0] }],
        "marks": [{
            "type": "lineOverlay",
            "values": [105.0, 118.0],
            "axis": { "type": "primary" },
            "label": "Consensus"
        }]
    });
    assert!(ingest_value(&msl_prim).is_ok());
}

#[test]
fn growth_arrow_series_anchors_validation_scenarios_5_and_6() {
    use crate::compiler::ingest::chart::{ValidatedChartMark, ValidatedChartSpec};

    let base = chart_doc_base();

    // Scenario 5: valid cross-category same-series, intra-category cross-series, and mixed Some/None
    // on both `groupedBars` and `groupedHorizontalBars`.
    for chart_type in ["groupedBars", "groupedHorizontalBars"] {
        let mut doc = base.clone();
        doc["pages"][0]["root"]["spec"] = json!({
            "type": chart_type,
            "categories": ["FY24", "FY25", "FY26"],
            "series": [
                { "name": "GP", "values": [100.0, 130.0, 160.0] },
                { "name": "EBITDA", "values": [50.0, 70.0, 95.0] }
            ],
            "marks": [
                {
                    "type": "growthArrow",
                    "startIndex": 0,
                    "endIndex": 2,
                    "startSeriesIndex": 0,
                    "endSeriesIndex": 0,
                    "startValue": 100.0,
                    "endValue": 160.0,
                    "label": "+60 GP"
                },
                {
                    "type": "growthArrow",
                    "startIndex": 1,
                    "endIndex": 1,
                    "startSeriesIndex": 0,
                    "endSeriesIndex": 1,
                    "startValue": 130.0,
                    "endValue": 70.0,
                    "label": "-60"
                },
                {
                    "type": "growthArrow",
                    "startIndex": 0,
                    "endIndex": 2,
                    "startSeriesIndex": 1,
                    "startValue": 50.0,
                    "endValue": 120.0,
                    "label": "Mixed S"
                },
                {
                    "type": "growthArrow",
                    "startIndex": 0,
                    "endIndex": 2,
                    "endSeriesIndex": 1,
                    "startValue": 80.0,
                    "endValue": 95.0,
                    "label": "Mixed E"
                }
            ]
        });
        let validated = ingest_value(&doc).unwrap();
        let ValidatedNode::Chart(chart) = &validated.node(NodeId::new(0)).unwrap().kind else {
            panic!("expected chart");
        };
        let marks = match &chart.spec {
            ValidatedChartSpec::GroupedBars(gb) => &gb.marks,
            ValidatedChartSpec::GroupedHorizontalBars(ghb) => &ghb.marks,
            other => panic!("unexpected spec: {other:?}"),
        };
        let pairs: Vec<(Option<usize>, Option<usize>)> = marks
            .iter()
            .map(|m| match m {
                ValidatedChartMark::GrowthArrow(ga) => (ga.start_series_index, ga.end_series_index),
                other => panic!("unexpected mark: {other:?}"),
            })
            .collect();
        assert_eq!(
            pairs,
            vec![
                (Some(0), Some(0)),
                (Some(0), Some(1)),
                (Some(1), None),
                (None, Some(1))
            ]
        );
    }

    // Scenario 6(a): all 6 non-grouped presets reject startSeriesIndex (checked first) and endSeriesIndex.
    let non_grouped_specs = [
        json!({ "type": "timelineBars", "categories": ["A", "B"], "values": [10.0, 20.0] }),
        json!({
            "type": "stackedTimelineBars",
            "categories": ["A", "B"],
            "series": [{ "name": "S1", "values": [10.0, 20.0] }]
        }),
        json!({
            "type": "multiScenarioLines",
            "categories": ["A", "B"],
            "series": [{ "name": "S1", "values": [10.0, 20.0] }]
        }),
        json!({
            "type": "varianceBridge",
            "steps": [
                { "label": "Start", "kind": "total", "value": 10.0 },
                { "label": "End", "kind": "delta", "value": 5.0 }
            ]
        }),
        json!({ "type": "horizontalBars", "categories": ["A", "B"], "values": [10.0, 20.0] }),
        json!({
            "type": "footballField",
            "ranges": [
                { "label": "R1", "low": 10.0, "high": 20.0 },
                { "label": "R2", "low": 15.0, "high": 25.0 }
            ]
        }),
    ];
    for template in non_grouped_specs {
        for (mark, expected_suffix) in [
            (
                json!({
                    "type": "growthArrow",
                    "startIndex": 0,
                    "endIndex": 1,
                    "startSeriesIndex": 0,
                    "endSeriesIndex": 0,
                    "startValue": 10.0,
                    "endValue": 20.0,
                    "label": "+10"
                }),
                "startSeriesIndex",
            ),
            (
                json!({
                    "type": "growthArrow",
                    "startIndex": 0,
                    "endIndex": 1,
                    "endSeriesIndex": 0,
                    "startValue": 10.0,
                    "endValue": 20.0,
                    "label": "+10"
                }),
                "endSeriesIndex",
            ),
        ] {
            let mut doc = base.clone();
            let mut spec = template.clone();
            spec["marks"] = json!([mark]);
            doc["pages"][0]["root"]["spec"] = spec;
            let err = ingest_value(&doc).unwrap_err();
            assert_eq!(err.code(), ErrorCode::InvalidChart);
            assert_eq!(
                err.ast_path(),
                Some(format!("pages[0].root.spec.marks[0].{expected_suffix}").as_str())
            );
        }
    }

    // Scenario 6(b) & 6(c): out-of-range series indices and degenerate equal-category endpoints.
    for chart_type in ["groupedBars", "groupedHorizontalBars"] {
        for (mark, expected_path) in [
            (
                json!({
                    "type": "growthArrow",
                    "startIndex": 0,
                    "endIndex": 1,
                    "startSeriesIndex": 2,
                    "endSeriesIndex": 3,
                    "startValue": 10.0,
                    "endValue": 20.0,
                    "label": "oob-start"
                }),
                "pages[0].root.spec.marks[0].startSeriesIndex",
            ),
            (
                json!({
                    "type": "growthArrow",
                    "startIndex": 0,
                    "endIndex": 1,
                    "startSeriesIndex": 0,
                    "endSeriesIndex": 2,
                    "startValue": 10.0,
                    "endValue": 20.0,
                    "label": "oob-end"
                }),
                "pages[0].root.spec.marks[0].endSeriesIndex",
            ),
            (
                json!({
                    "type": "growthArrow",
                    "startIndex": 1,
                    "endIndex": 1,
                    "startSeriesIndex": 1,
                    "endSeriesIndex": 1,
                    "startValue": 10.0,
                    "endValue": 20.0,
                    "label": "same-series"
                }),
                "pages[0].root.spec.marks[0]",
            ),
            (
                json!({
                    "type": "growthArrow",
                    "startIndex": 1,
                    "endIndex": 1,
                    "startSeriesIndex": 0,
                    "startValue": 10.0,
                    "endValue": 20.0,
                    "label": "only-start"
                }),
                "pages[0].root.spec.marks[0]",
            ),
            (
                json!({
                    "type": "growthArrow",
                    "startIndex": 1,
                    "endIndex": 1,
                    "endSeriesIndex": 1,
                    "startValue": 10.0,
                    "endValue": 20.0,
                    "label": "only-end"
                }),
                "pages[0].root.spec.marks[0]",
            ),
            (
                json!({
                    "type": "growthArrow",
                    "startIndex": 1,
                    "endIndex": 1,
                    "startValue": 10.0,
                    "endValue": 20.0,
                    "label": "neither"
                }),
                "pages[0].root.spec.marks[0]",
            ),
        ] {
            let mut doc = base.clone();
            doc["pages"][0]["root"]["spec"] = json!({
                "type": chart_type,
                "categories": ["A", "B"],
                "series": [
                    { "name": "S0", "values": [10.0, 20.0] },
                    { "name": "S1", "values": [15.0, 25.0] }
                ],
                "marks": [mark]
            });
            let err = ingest_value(&doc).unwrap_err();
            assert_eq!(err.code(), ErrorCode::InvalidChart);
            assert_eq!(err.ast_path(), Some(expected_path));
        }
    }

    // Odd series count (3): `Some(1)` vs `None` on equal startIndex/endIndex is rejected (zero-span).
    let mut odd_doc = base.clone();
    odd_doc["pages"][0]["root"]["spec"] = json!({
        "type": "groupedBars",
        "categories": ["A", "B"],
        "series": [
            { "name": "S0", "values": [10.0, 20.0] },
            { "name": "S1", "values": [15.0, 25.0] },
            { "name": "S2", "values": [18.0, 28.0] }
        ],
        "marks": [{
            "type": "growthArrow",
            "startIndex": 0,
            "endIndex": 0,
            "startSeriesIndex": 1,
            "startValue": 15.0,
            "endValue": 25.0,
            "label": "zero-span"
        }]
    });
    let odd_err = ingest_value(&odd_doc).unwrap_err();
    assert_eq!(odd_err.code(), ErrorCode::InvalidChart);
    assert_eq!(odd_err.ast_path(), Some("pages[0].root.spec.marks[0]"));

    // Existing error message preserved when both series indices are None and startIndex == endIndex.
    let mut eq_none = base;
    eq_none["pages"][0]["root"]["spec"] = json!({
        "type": "groupedBars",
        "categories": ["A", "B"],
        "series": [{ "name": "S0", "values": [10.0, 20.0] }],
        "marks": [{
            "type": "growthArrow",
            "startIndex": 0,
            "endIndex": 0,
            "startValue": 10.0,
            "endValue": 20.0,
            "label": "eq"
        }]
    });
    let eq_err = ingest_value(&eq_none).unwrap_err();
    assert!(
        eq_err
            .to_string()
            .contains("growthArrow `startIndex` (0) must differ from `endIndex` (0)"),
        "{eq_err}"
    );
}

#[test]
fn category_line_scenario_2_pass1_validation_across_presets_and_xy_rejection() {
    use crate::compiler::ingest::chart::{ValidatedChartMark, ValidatedChartSpec};
    use crate::spec::{CategoryLinePosition, MarkLabelPlacement, StrokeStyle};

    let base = chart_doc_base();

    // 1. Valid categoryLine marks validate across all 9 categorical Cartesian presets.
    let valid_mark = json!({
        "type": "categoryLine",
        "categoryIndex": 1,
        "position": "start",
        "label": "Launch",
        "labelPlacement": "legend",
        "color": "accent",
        "lineStyle": "dotted"
    });
    let default_mark = json!({
        "type": "categoryLine",
        "categoryIndex": 0
    });
    let all_categorical_specs = [
        json!({ "type": "timelineBars", "categories": ["Q1", "Q2"], "values": [10.0, 20.0] }),
        json!({ "type": "stackedTimelineBars", "categories": ["Q1", "Q2"], "series": [{ "name": "S", "values": [10.0, 20.0] }] }),
        json!({ "type": "groupedBars", "categories": ["Q1", "Q2"], "series": [{ "name": "S", "values": [10.0, 20.0] }] }),
        json!({ "type": "multiScenarioLines", "categories": ["Q1", "Q2"], "series": [{ "name": "S", "values": [10.0, 20.0] }] }),
        json!({ "type": "stackedArea", "categories": ["Q1", "Q2"], "series": [{ "name": "S", "values": [10.0, 20.0] }] }),
        json!({
            "type": "varianceBridge",
            "steps": [
                { "label": "Start", "kind": "total", "value": 10.0 },
                { "label": "Delta", "kind": "delta", "value": 5.0 }
            ]
        }),
        json!({ "type": "horizontalBars", "categories": ["A", "B"], "values": [10.0, 20.0] }),
        json!({ "type": "groupedHorizontalBars", "categories": ["A", "B"], "series": [{ "name": "S", "values": [10.0, 20.0] }] }),
        json!({ "type": "stackedHorizontalBars", "categories": ["A", "B"], "series": [{ "name": "S", "values": [10.0, 20.0] }] }),
        json!({
            "type": "footballField",
            "ranges": [
                { "label": "R1", "low": 10.0, "high": 20.0 },
                { "label": "R2", "low": 15.0, "high": 25.0 }
            ]
        }),
    ];
    for mut spec in all_categorical_specs {
        spec["marks"] = json!([valid_mark, default_mark]);
        let mut doc = base.clone();
        doc["pages"][0]["root"]["spec"] = spec;
        let validated = ingest_value(&doc).unwrap();
        let ValidatedNode::Chart(chart) = &validated.nodes()[0].kind else {
            panic!("expected chart node");
        };
        let marks: &[ValidatedChartMark] = match &chart.spec {
            ValidatedChartSpec::TimelineBars(s) => &s.marks,
            ValidatedChartSpec::StackedTimelineBars(s) => &s.marks,
            ValidatedChartSpec::GroupedBars(s) => &s.marks,
            ValidatedChartSpec::MultiScenarioLines(s) => &s.marks,
            ValidatedChartSpec::StackedArea(s) => &s.marks,
            ValidatedChartSpec::VarianceBridge(s) => &s.marks,
            ValidatedChartSpec::HorizontalBars(s) => &s.marks,
            ValidatedChartSpec::GroupedHorizontalBars(s) => &s.marks,
            ValidatedChartSpec::StackedHorizontalBars(s) => &s.marks,
            ValidatedChartSpec::FootballField(s) => &s.marks,
            ValidatedChartSpec::Scatter(_)
            | ValidatedChartSpec::Bubble(_)
            | ValidatedChartSpec::XyLines(_)
            | ValidatedChartSpec::Pie(_)
            | ValidatedChartSpec::Donut(_)
            | ValidatedChartSpec::Sankey(_)
            | ValidatedChartSpec::Treemap(_)
            | ValidatedChartSpec::GroupedTreemap(_) => {
                panic!("expected categorical chart preset")
            }
        };
        assert_eq!(marks.len(), 2);
        assert!(matches!(
            &marks[0],
            ValidatedChartMark::CategoryLine(cl)
                if cl.category_index == 1
                    && cl.position == CategoryLinePosition::Start
                    && cl.label.as_deref() == Some("Launch")
                    && cl.label_placement == Some(MarkLabelPlacement::Legend)
                    && cl.line_style == Some(StrokeStyle::Dotted)
        ));
        assert!(matches!(
            &marks[1],
            ValidatedChartMark::CategoryLine(cl)
                if cl.category_index == 0
                    && cl.position == CategoryLinePosition::Center
                    && cl.label.is_none()
                    && cl.label_placement.is_none()
                    && cl.color.is_none()
                    && cl.line_style.is_none()
        ));
    }

    // 2. Out-of-range categoryIndex fails with INVALID_CHART naming categories/steps/ranges length.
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
        let mut doc = base.clone();
        doc["pages"][0]["root"]["spec"] = preset_spec;
        doc["pages"][0]["root"]["spec"]["marks"] = json!([
            { "type": "categoryLine", "categoryIndex": 0 },
            { "type": "categoryLine", "categoryIndex": 2 }
        ]);
        let err = ingest_value(&doc).unwrap_err();
        assert_eq!(err.code(), ErrorCode::InvalidChart);
        assert_eq!(
            err.ast_path(),
            Some("pages[0].root.spec.marks[1].categoryIndex")
        );
        assert!(
            err.to_string().contains(expected_slot_field),
            "expected `{expected_slot_field}` in `{err}`"
        );
    }

    // 3. labelPlacement without label fails with INVALID_CHART at ...marks[0].labelPlacement.
    for placement in ["inline", "legend"] {
        let mut doc = base.clone();
        doc["pages"][0]["root"]["spec"] = json!({
            "type": "timelineBars",
            "categories": ["Q1", "Q2"],
            "values": [10.0, 20.0],
            "marks": [{ "type": "categoryLine", "categoryIndex": 0, "labelPlacement": placement }]
        });
        let err = ingest_value(&doc).unwrap_err();
        assert_eq!(err.code(), ErrorCode::InvalidChart);
        assert_eq!(
            err.ast_path(),
            Some("pages[0].root.spec.marks[0].labelPlacement")
        );
    }

    // 4. Blank label -> INVALID_VALUE; control-char label -> CONTROL_CHARACTER at ...marks[0].label.
    for (bad_label, expected_code) in [
        ("", ErrorCode::InvalidValue),
        ("   ", ErrorCode::InvalidValue),
        ("Line\nBreak", ErrorCode::ControlCharacter),
        ("\t", ErrorCode::ControlCharacter),
    ] {
        let mut doc = base.clone();
        doc["pages"][0]["root"]["spec"] = json!({
            "type": "timelineBars",
            "categories": ["Q1", "Q2"],
            "values": [10.0, 20.0],
            "marks": [{ "type": "categoryLine", "categoryIndex": 0, "label": bad_label }]
        });
        let err = ingest_value(&doc).unwrap_err();
        assert_eq!(err.code(), expected_code);
        assert_eq!(err.ast_path(), Some("pages[0].root.spec.marks[0].label"));
    }

    // 5. Unknown color token and malformed hex literal fail at ...marks[0].color.
    for (bad_color, expected_code) in [
        ("missingToken", ErrorCode::UnknownColorToken),
        ("#xyz", ErrorCode::InvalidColor),
    ] {
        let mut doc = base.clone();
        doc["pages"][0]["root"]["spec"] = json!({
            "type": "timelineBars",
            "categories": ["Q1", "Q2"],
            "values": [10.0, 20.0],
            "marks": [{ "type": "categoryLine", "categoryIndex": 0, "color": bad_color }]
        });
        let err = ingest_value(&doc).unwrap_err();
        assert_eq!(err.code(), expected_code);
        assert_eq!(err.ast_path(), Some("pages[0].root.spec.marks[0].color"));
    }

    // 6. categoryLine on scatter fails deserialization with INVALID_JSON.
    let mut scatter_doc = base;
    scatter_doc["pages"][0]["root"]["spec"] = json!({
        "type": "scatter",
        "series": [{ "name": "S", "points": [{ "x": 1.0, "y": 2.0 }] }],
        "marks": [{ "type": "categoryLine", "categoryIndex": 0 }]
    });
    let scatter_err = ingest_value(&scatter_doc).unwrap_err();
    assert_eq!(scatter_err.code(), ErrorCode::InvalidJson);
}

#[test]
fn editorial_tier_1a_pass1_line_overlay_emphasis_marker_placement_and_secondary_tick_units() {
    use crate::compiler::ingest::chart::{ValidatedChartMark, ValidatedChartSpec};
    use crate::spec::{MarkerPlacement, SeriesEmphasis};

    let base = chart_doc_base();

    let mut ok_doc = base.clone();
    ok_doc["pages"][0]["root"]["spec"] = json!({
        "type": "timelineBars",
        "categories": ["Q1", "Q2", "Q3"],
        "values": [10.0, 20.0, 30.0],
        "tickUnits": "topOnly",
        "marks": [{
            "type": "lineOverlay",
            "values": [0.1, 0.2, 0.3],
            "axis": { "type": "secondary", "valueFmt": "{:.0%}" },
            "emphasis": "primary",
            "marker": "circle",
            "markerPlacement": "endpoints"
        }]
    });
    let validated = ingest_value(&ok_doc).unwrap();
    let ValidatedNode::Chart(ref chart) = validated.node(NodeId::new(0)).unwrap().kind else {
        panic!("expected Chart");
    };
    let ValidatedChartSpec::TimelineBars(ref tb) = chart.spec else {
        panic!("expected TimelineBars");
    };
    let ValidatedChartMark::LineOverlay(ref lo) = tb.marks[0] else {
        panic!("expected LineOverlay");
    };
    assert_eq!(lo.emphasis, SeriesEmphasis::Primary);
    assert_eq!(lo.marker_placement, Some(MarkerPlacement::Endpoints));

    // Reject marker: "none" + explicit markerPlacement at `...marks[0].markerPlacement`.
    for placement in ["all", "last", "endpoints"] {
        let mut bad = ok_doc.clone();
        bad["pages"][0]["root"]["spec"]["marks"][0]["marker"] = json!("none");
        bad["pages"][0]["root"]["spec"]["marks"][0]["markerPlacement"] = json!(placement);
        let err = ingest_value(&bad).unwrap_err();
        assert_eq!(err.code(), ErrorCode::InvalidChart);
        assert_eq!(
            err.ast_path(),
            Some("pages[0].root.spec.marks[0].markerPlacement")
        );
    }

    // Secondary lineOverlay inherits tickUnits: "topOnly" and still catches eager percent overflow.
    let mut sec_ovf = base;
    sec_ovf["pages"][0]["root"]["spec"] = json!({
        "type": "timelineBars",
        "categories": ["Q1", "Q2"],
        "values": [10.0, 20.0],
        "tickUnits": "topOnly",
        "marks": [{
            "type": "lineOverlay",
            "values": [0.1, 0.2],
            "axis": {
                "type": "secondary",
                "valueFmt": "{:.0%}",
                "yLim": { "min": -1.0e307, "max": 1.0 }
            }
        }]
    });
    let err = ingest_value(&sec_ovf).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(
        err.ast_path(),
        Some("pages[0].root.spec.marks[0].axis.yLim")
    );
}
