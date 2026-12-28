//! Pass 1 ingest & validation tests for `scatter`, `bubble`, and `XyChartMarkSpec` (Scenario 10).

use super::*;
use crate::compiler::ingest::chart::ValidatedChartSpec;
use crate::spec::{ChartSpec, DocumentSpec, NodeSpec, PageEntrySpec};

fn scatter_doc(spec: Value) -> Value {
    let mut doc = chart_doc_base();
    doc["pages"][0]["root"]["spec"] = spec;
    doc
}

fn valid_scatter_spec() -> Value {
    json!({
        "type": "scatter",
        "series": [
            {
                "name": "Alpha",
                "points": [
                    { "x": -0.0, "y": 10.0, "label": "P1" },
                    { "x": 20.0, "y": -0.0 }
                ],
                "color": "accent",
                "shape": "diamond"
            }
        ],
        "xAxisLabel": "Risk",
        "yAxisLabel": "Return",
        "xValueFmt": "{:.1f}",
        "yValueFmt": "{:.1f}",
        "legendLoc": "top",
        "legendNcol": 1,
        "marks": [
            { "type": "referenceLine", "axis": "x", "value": -0.0, "label": "Zero", "color": "ink" },
            { "type": "band", "span": { "type": "y", "start": 0.0, "end": 5.0 }, "opacity": -0.0 },
            { "type": "pointMarker", "x": 5.0, "y": 5.0, "label": "Mark", "labelPlacement": "legend" },
            { "type": "callout", "x": 10.0, "y": 8.0, "text": "Note" }
        ]
    })
}

fn valid_bubble_spec() -> Value {
    json!({
        "type": "bubble",
        "series": [
            {
                "name": "EMEA",
                "points": [
                    { "x": -0.0, "y": 15.0, "size": 25.0, "label": "DE" },
                    { "x": 30.0, "y": -0.0, "size": 100.0 }
                ],
                "color": "accent"
            }
        ],
        "xAxisLabel": "Growth",
        "yAxisLabel": "Margin",
        "sizeLabel": "Revenue",
        "sizeFmt": "${:,.0f}M",
        "sizeMax": 200.0,
        "sizeLegendLoc": "bottom",
        "fillOpacity": -0.0,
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
fn c08_scenario_10_scatter_and_bubble_valid_ingest_and_negative_zero_normalization() {
    let sc_doc = scatter_doc(valid_scatter_spec());
    let validated = ingest_json(&serde_json::to_string(&sc_doc).unwrap()).unwrap();
    let ValidatedNode::Chart(chart) = &validated.node(NodeId::new(0)).unwrap().kind else {
        panic!("expected Chart node");
    };
    let ValidatedChartSpec::Scatter(ref sc) = chart.spec else {
        panic!("expected Scatter");
    };
    assert!(sc.series[0].points[0].x.is_sign_positive() && sc.series[0].points[0].x == 0.0);
    assert!(sc.series[0].points[1].y.is_sign_positive() && sc.series[0].points[1].y == 0.0);

    let bb_doc = scatter_doc(valid_bubble_spec());
    let b_validated = ingest_json(&serde_json::to_string(&bb_doc).unwrap()).unwrap();
    let ValidatedNode::Chart(b_chart) = &b_validated.node(NodeId::new(0)).unwrap().kind else {
        panic!("expected Chart node");
    };
    let ValidatedChartSpec::Bubble(ref bb) = b_chart.spec else {
        panic!("expected Bubble");
    };
    assert!(bb.series[0].points[0].x.is_sign_positive());
    assert!(bb.series[0].points[1].y.is_sign_positive());
    assert!(bb.fill_opacity.unwrap().is_sign_positive() && bb.fill_opacity.unwrap() == 0.0);
}

#[test]
fn c08_scenario_10_pass1_fail_fast_error_codes_and_ast_paths() {
    // Missing Theme.chart on dark page.
    let mut no_chart_theme = scatter_doc(valid_scatter_spec());
    no_chart_theme["pages"][0]["theme"] = json!("dark");
    assert_ingest_err(
        &no_chart_theme,
        ErrorCode::MissingChartTheme,
        "pages[0].root",
    );

    // Empty series / empty points.
    let mut empty_sc = valid_scatter_spec();
    empty_sc["series"] = json!([]);
    assert_ingest_err(
        &scatter_doc(empty_sc),
        ErrorCode::InvalidChart,
        "pages[0].root.spec.series",
    );

    let mut empty_pts = valid_scatter_spec();
    empty_pts["series"][0]["points"] = json!([]);
    assert_ingest_err(
        &scatter_doc(empty_pts),
        ErrorCode::InvalidChart,
        "pages[0].root.spec.series[0].points",
    );

    let mut empty_bb = valid_bubble_spec();
    empty_bb["series"] = json!([]);
    assert_ingest_err(
        &scatter_doc(empty_bb),
        ErrorCode::InvalidChart,
        "pages[0].root.spec.series",
    );

    let mut empty_bb_pts = valid_bubble_spec();
    empty_bb_pts["series"][0]["points"] = json!([]);
    assert_ingest_err(
        &scatter_doc(empty_bb_pts),
        ErrorCode::InvalidChart,
        "pages[0].root.spec.series[0].points",
    );

    // size <= 0, sizeMax <= 0, sizeMax < max_data_size.
    for bad_size in [0.0, -0.0, -5.0] {
        let mut s = valid_bubble_spec();
        s["series"][0]["points"][0]["size"] = json!(bad_size);
        assert_ingest_err(
            &scatter_doc(s),
            ErrorCode::InvalidChart,
            "pages[0].root.spec.series[0].points[0].size",
        );
    }
    for bad_max in [0.0, -10.0, 99.9] {
        let mut s = valid_bubble_spec();
        s["sizeMax"] = json!(bad_max);
        assert_ingest_err(
            &scatter_doc(s),
            ErrorCode::InvalidChart,
            "pages[0].root.spec.sizeMax",
        );
    }

    // fillOpacity and band.opacity outside 0.0..=1.0.
    for bad_op in [-0.01, 1.01] {
        let mut s = valid_bubble_spec();
        s["fillOpacity"] = json!(bad_op);
        assert_ingest_err(
            &scatter_doc(s),
            ErrorCode::InvalidValue,
            "pages[0].root.spec.fillOpacity",
        );
        let mut sc = valid_scatter_spec();
        sc["marks"][1]["opacity"] = json!(bad_op);
        assert_ingest_err(
            &scatter_doc(sc),
            ErrorCode::InvalidValue,
            "pages[0].root.spec.marks[1].opacity",
        );
    }

    // Blank and control-char text hygiene (control char checked first).
    let mut ctrl_name = valid_scatter_spec();
    ctrl_name["series"][0]["name"] = json!(" \n ");
    assert_ingest_err(
        &scatter_doc(ctrl_name),
        ErrorCode::ControlCharacter,
        "pages[0].root.spec.series[0].name",
    );
    let mut blank_pt_label = valid_scatter_spec();
    blank_pt_label["series"][0]["points"][0]["label"] = json!("   ");
    assert_ingest_err(
        &scatter_doc(blank_pt_label),
        ErrorCode::InvalidValue,
        "pages[0].root.spec.series[0].points[0].label",
    );
    let mut blank_x_axis = valid_scatter_spec();
    blank_x_axis["xAxisLabel"] = json!("");
    assert_ingest_err(
        &scatter_doc(blank_x_axis),
        ErrorCode::InvalidValue,
        "pages[0].root.spec.xAxisLabel",
    );
    let mut ctrl_y_axis = valid_scatter_spec();
    ctrl_y_axis["yAxisLabel"] = json!("Y\tBad");
    assert_ingest_err(
        &scatter_doc(ctrl_y_axis),
        ErrorCode::ControlCharacter,
        "pages[0].root.spec.yAxisLabel",
    );
    // sizeLabel validated even when sizeLegendLoc is "none".
    let mut bad_size_label = valid_bubble_spec();
    bad_size_label["sizeLegendLoc"] = json!("none");
    bad_size_label["sizeLabel"] = json!("   ");
    assert_ingest_err(
        &scatter_doc(bad_size_label),
        ErrorCode::InvalidValue,
        "pages[0].root.spec.sizeLabel",
    );

    // Invalid format specs and control characters.
    let mut bad_xfmt = valid_scatter_spec();
    bad_xfmt["xValueFmt"] = json!("bad");
    assert_ingest_err(
        &scatter_doc(bad_xfmt),
        ErrorCode::InvalidChart,
        "pages[0].root.spec.xValueFmt",
    );
    let mut ctrl_yfmt = valid_scatter_spec();
    ctrl_yfmt["yValueFmt"] = json!("{:.0f}\n");
    assert_ingest_err(
        &scatter_doc(ctrl_yfmt),
        ErrorCode::ControlCharacter,
        "pages[0].root.spec.yValueFmt",
    );
    let mut bad_sfmt = valid_bubble_spec();
    bad_sfmt["sizeLegendLoc"] = json!("none");
    bad_sfmt["sizeFmt"] = json!("{:.2d}");
    assert_ingest_err(
        &scatter_doc(bad_sfmt),
        ErrorCode::InvalidChart,
        "pages[0].root.spec.sizeFmt",
    );

    // xyLines Pass 1 validation: empty series, empty points, invalid x/y valueFmt, xLim/yLim ordering,
    // legendNcol == 0, non-finite values, -0.0 normalization, and 0% auto-domain headroom.
    let valid_xy_lines = json!({
        "type": "xyLines",
        "series": [
            {
                "name": "Curve A",
                "points": [
                    { "x": -0.0, "y": -0.0 },
                    { "x": 4.0, "y": 0.14 },
                    { "x": 13.0, "y": 0.31 },
                    { "x": 19.0, "y": 0.42 }
                ],
                "color": "accent",
                "lineStyle": "dashed",
                "marker": "diamond"
            }
        ],
        "xAxisLabel": "Lag Months",
        "yAxisLabel": "Loss Rate",
        "xValueFmt": "{:.0f} mo",
        "yValueFmt": "{:.1%}",
        "endLabels": "nameAndValue",
        "legendNcol": 2,
        "marks": [
            { "type": "referenceLine", "axis": "x", "value": 12.0, "label": "1Y" }
        ]
    });
    let validated_xl =
        ingest_json(&serde_json::to_string(&scatter_doc(valid_xy_lines.clone())).unwrap()).unwrap();
    let ValidatedNode::Chart(xl_chart) = &validated_xl.node(NodeId::new(0)).unwrap().kind else {
        panic!("expected Chart node");
    };
    let ValidatedChartSpec::XyLines(ref xl) = xl_chart.spec else {
        panic!("expected ValidatedChartSpec::XyLines");
    };
    assert!(xl.series[0].points[0].x.is_sign_positive() && xl.series[0].points[0].x == 0.0);
    assert!(xl.series[0].points[0].y.is_sign_positive() && xl.series[0].points[0].y == 0.0);

    let mut xl_empty_series = valid_xy_lines.clone();
    xl_empty_series["series"] = json!([]);
    assert_ingest_err(
        &scatter_doc(xl_empty_series),
        ErrorCode::InvalidChart,
        "pages[0].root.spec.series",
    );

    let mut xl_empty_pts = valid_xy_lines.clone();
    xl_empty_pts["series"][0]["points"] = json!([]);
    assert_ingest_err(
        &scatter_doc(xl_empty_pts),
        ErrorCode::InvalidChart,
        "pages[0].root.spec.series[0].points",
    );

    let mut xl_bad_xfmt = valid_xy_lines.clone();
    xl_bad_xfmt["xValueFmt"] = json!("bad");
    assert_ingest_err(
        &scatter_doc(xl_bad_xfmt),
        ErrorCode::InvalidChart,
        "pages[0].root.spec.xValueFmt",
    );

    let mut xl_bad_yfmt = valid_xy_lines.clone();
    xl_bad_yfmt["yValueFmt"] = json!("{:.2d}");
    assert_ingest_err(
        &scatter_doc(xl_bad_yfmt),
        ErrorCode::InvalidChart,
        "pages[0].root.spec.yValueFmt",
    );

    let mut xl_bad_xlim = valid_xy_lines.clone();
    xl_bad_xlim["xLim"] = json!({ "min": 20.0, "max": 10.0 });
    assert_ingest_err(
        &scatter_doc(xl_bad_xlim),
        ErrorCode::InvalidChart,
        "pages[0].root.spec.xLim",
    );

    let mut xl_bad_ncol = valid_xy_lines.clone();
    xl_bad_ncol["legendNcol"] = json!(0);
    assert_ingest_err(
        &scatter_doc(xl_bad_ncol),
        ErrorCode::InvalidValue,
        "pages[0].root.spec.legendNcol",
    );

    let mut xl_blank_name = valid_xy_lines.clone();
    xl_blank_name["series"][0]["name"] = json!("   ");
    assert_ingest_err(
        &scatter_doc(xl_blank_name),
        ErrorCode::InvalidValue,
        "pages[0].root.spec.series[0].name",
    );

    // Programmatic non-finite x/y fails fast with INVALID_VALUE at exact astPath.
    let mut doc_nan: DocumentSpec = serde_json::from_value(scatter_doc(valid_xy_lines)).unwrap();
    let PageEntrySpec::Page(ref mut p0) = doc_nan.pages[0];
    let Some(NodeSpec::Chart(ref mut cn)) = p0.root else {
        panic!("expected Chart");
    };
    let ChartSpec::XyLines(ref mut xl_spec) = cn.spec else {
        panic!("expected XyLines");
    };
    xl_spec.series[0].points[1].x = f64::NAN;
    let err_nan = validate_document(&doc_nan).unwrap_err();
    assert_eq!(err_nan.code(), ErrorCode::InvalidValue);
    assert_eq!(
        err_nan.ast_path(),
        Some("pages[0].root.spec.series[0].points[1].x")
    );

    // Percentage format overflow on values and sizeMax.
    let mut pct_x = valid_scatter_spec();
    pct_x["xValueFmt"] = json!("{:.0%}");
    pct_x["series"][0]["points"][0]["x"] = json!(1e307);
    assert_ingest_err(
        &scatter_doc(pct_x),
        ErrorCode::InvalidChart,
        "pages[0].root.spec.series[0].points[0].x",
    );
    let mut pct_smax = valid_bubble_spec();
    pct_smax["sizeFmt"] = json!("{:.0%}");
    pct_smax["sizeMax"] = json!(1e307);
    assert_ingest_err(
        &scatter_doc(pct_smax),
        ErrorCode::InvalidChart,
        "pages[0].root.spec.sizeMax",
    );

    // Precision Note 1: eager bubble size legend sample & format_fixed_grouped checks even when sizeFmt is None!
    let mut subnormal_size = valid_bubble_spec();
    subnormal_size.as_object_mut().unwrap().remove("sizeFmt");
    subnormal_size.as_object_mut().unwrap().remove("sizeMax");
    subnormal_size["series"][0]["points"] = json!([{ "x": 1.0, "y": 2.0, "size": 5e-324 }]);
    assert_ingest_err(
        &scatter_doc(subnormal_size),
        ErrorCode::InvalidChart,
        "pages[0].root.spec.series",
    );

    let mut overflow_size = valid_bubble_spec();
    overflow_size.as_object_mut().unwrap().remove("sizeFmt");
    overflow_size.as_object_mut().unwrap().remove("sizeMax");
    overflow_size["series"][0]["points"] =
        json!([{ "x": 1.0, "y": 2.0, "size": 1.7976931348623157e308 }]);
    assert_ingest_err(
        &scatter_doc(overflow_size),
        ErrorCode::InvalidChart,
        "pages[0].root.spec.series",
    );

    let mut overflow_smax = valid_bubble_spec();
    overflow_smax.as_object_mut().unwrap().remove("sizeFmt");
    overflow_smax["sizeLegendLoc"] = json!("none");
    overflow_smax["sizeMax"] = json!(1.7976931348623157e308);
    assert_ingest_err(
        &scatter_doc(overflow_smax),
        ErrorCode::InvalidChart,
        "pages[0].root.spec.sizeMax",
    );

    // xLim / yLim min >= max and infinite span.
    let mut bad_xlim = valid_scatter_spec();
    bad_xlim["xLim"] = json!({ "min": 10.0, "max": 10.0 });
    assert_ingest_err(
        &scatter_doc(bad_xlim),
        ErrorCode::InvalidChart,
        "pages[0].root.spec.xLim",
    );
    let mut inf_ylim = valid_scatter_spec();
    inf_ylim["yLim"] = json!({ "min": -1e308, "max": 1e308 });
    assert_ingest_err(
        &scatter_doc(inf_ylim),
        ErrorCode::InvalidChart,
        "pages[0].root.spec.yLim",
    );

    // Auto-domain overflow attribution: data vs marks.
    let mut data_overflow = valid_scatter_spec();
    data_overflow["marks"] = json!([]);
    data_overflow["series"][0]["points"] =
        json!([{ "x": -1e308, "y": 0.0 }, { "x": 1e308, "y": 1.0 }]);
    assert_ingest_err(
        &scatter_doc(data_overflow),
        ErrorCode::InvalidChart,
        "pages[0].root.spec.series",
    );

    let mut mark_overflow = valid_scatter_spec();
    mark_overflow["marks"] =
        json!([{ "type": "referenceLine", "axis": "y", "value": 1.7976931348623157e308 }]);
    assert_ingest_err(
        &scatter_doc(mark_overflow),
        ErrorCode::InvalidChart,
        "pages[0].root.spec.marks",
    );

    // Band start >= end, labelPlacement without label, legendNcol == 0, unknown color token.
    let mut bad_band = valid_scatter_spec();
    bad_band["marks"] =
        json!([{ "type": "band", "span": { "type": "x", "start": 5.0, "end": 5.0 } }]);
    assert_ingest_err(
        &scatter_doc(bad_band),
        ErrorCode::InvalidChart,
        "pages[0].root.spec.marks[0].span",
    );

    let mut bad_lp = valid_scatter_spec();
    bad_lp["marks"] =
        json!([{ "type": "pointMarker", "x": 1.0, "y": 2.0, "labelPlacement": "legend" }]);
    assert_ingest_err(
        &scatter_doc(bad_lp),
        ErrorCode::InvalidChart,
        "pages[0].root.spec.marks[0].labelPlacement",
    );

    let mut zero_ncol = valid_scatter_spec();
    zero_ncol["legendNcol"] = json!(0);
    assert_ingest_err(
        &scatter_doc(zero_ncol),
        ErrorCode::InvalidValue,
        "pages[0].root.spec.legendNcol",
    );

    let mut bad_token = valid_scatter_spec();
    bad_token["series"][0]["color"] = json!("missingToken");
    assert_ingest_err(
        &scatter_doc(bad_token),
        ErrorCode::UnknownColorToken,
        "pages[0].root.spec.series[0].color",
    );

    // Non-finite f64 via direct DocumentSpec validation (JSON cannot carry NaN/Inf).
    let mut parsed_doc: DocumentSpec =
        serde_json::from_value(scatter_doc(valid_bubble_spec())).unwrap();
    let PageEntrySpec::Page(ref mut page) = parsed_doc.pages[0];
    let Some(NodeSpec::Chart(ref mut node)) = page.root else {
        panic!("expected Chart");
    };
    let ChartSpec::Bubble(ref mut bb) = node.spec else {
        panic!("expected Bubble");
    };
    bb.series[0].points[0].size = f64::NAN;
    let err = validate_document(&parsed_doc).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidValue);
    assert_eq!(
        err.ast_path(),
        Some("pages[0].root.spec.series[0].points[0].size")
    );
}

#[test]
fn editorial_tier_1a_pass1_xy_chrome_and_xy_lines_marker_placement() {
    use crate::compiler::ingest::chart::ValidatedChartSpec;
    use crate::spec::{
        ChartVisibility, MarkerPlacement, SeriesEmphasis, TickUnitMode, XAxisPosition,
        XyGridlinesMode, XyTickMarksMode, XyZeroBaselineMode,
    };

    let templates = [
        valid_scatter_spec(),
        valid_bubble_spec(),
        json!({
            "type": "xyLines",
            "series": [{
                "name": "Lead",
                "points": [{ "x": 0.0, "y": 10.0 }, { "x": 10.0, "y": 25.0 }],
                "emphasis": "primary",
                "markerPlacement": "endpoints"
            }]
        }),
    ];

    for template in templates {
        // Valid: xAxis hidden + tickMarks: "y" (and yAxis hidden + tickMarks: "x").
        let mut x_hidden = template.clone();
        x_hidden["xAxis"] = json!("hidden");
        x_hidden["tickMarks"] = json!("y");
        x_hidden["gridlines"] = json!("horizontal");
        x_hidden["zeroBaseline"] = json!("vertical");
        x_hidden["xAxisPosition"] = json!("top");
        x_hidden["tickUnits"] = json!("topOnly");
        let validated = ingest_value(&scatter_doc(x_hidden)).unwrap();
        let ValidatedNode::Chart(ref chart) = validated.node(NodeId::new(0)).unwrap().kind else {
            panic!("expected Chart");
        };
        let chrome = match &chart.spec {
            ValidatedChartSpec::Scatter(s) => s.chrome,
            ValidatedChartSpec::Bubble(s) => s.chrome,
            ValidatedChartSpec::XyLines(s) => {
                assert_eq!(s.series[0].emphasis, SeriesEmphasis::Primary);
                assert_eq!(
                    s.series[0].marker_placement,
                    Some(MarkerPlacement::Endpoints)
                );
                s.chrome
            }
            other => panic!("unexpected preset {other:?}"),
        };
        assert_eq!(chrome.x_axis, ChartVisibility::Hidden);
        assert_eq!(chrome.y_axis, ChartVisibility::Visible);
        assert_eq!(chrome.tick_marks, XyTickMarksMode::Y);
        assert_eq!(chrome.gridlines, XyGridlinesMode::Horizontal);
        assert_eq!(chrome.zero_baseline, XyZeroBaselineMode::Vertical);
        assert_eq!(chrome.x_axis_position, XAxisPosition::Top);
        assert_eq!(chrome.tick_units, TickUnitMode::TopOnly);

        let mut y_hidden = template.clone();
        y_hidden["yAxis"] = json!("hidden");
        y_hidden["tickMarks"] = json!("x");
        assert!(ingest_value(&scatter_doc(y_hidden)).is_ok());

        // Invalid hidden axis + enabled tick marks on that axis -> INVALID_CHART at `...spec.tickMarks`.
        for (axis_key, bad_tm) in [
            ("xAxis", "x"),
            ("xAxis", "both"),
            ("yAxis", "y"),
            ("yAxis", "both"),
        ] {
            let mut bad = template.clone();
            bad[axis_key] = json!("hidden");
            bad["tickMarks"] = json!(bad_tm);
            assert_ingest_err(
                &scatter_doc(bad),
                ErrorCode::InvalidChart,
                "pages[0].root.spec.tickMarks",
            );
        }
    }

    // xyLines rejects marker: "none" + explicit markerPlacement at `...series[0].markerPlacement`.
    for placement in ["all", "last", "endpoints"] {
        let bad_xy_lines = json!({
            "type": "xyLines",
            "series": [{
                "name": "NoMarker",
                "points": [{ "x": 0.0, "y": 1.0 }, { "x": 1.0, "y": 2.0 }],
                "marker": "none",
                "markerPlacement": placement
            }]
        });
        assert_ingest_err(
            &scatter_doc(bad_xy_lines),
            ErrorCode::InvalidChart,
            "pages[0].root.spec.series[0].markerPlacement",
        );
    }
}

#[test]
fn editorial_2b_scenario_2_pass1_log10_validation_and_attribution() {
    use crate::spec::NumericScaleKind;

    let templates = [
        json!({
            "type": "scatter",
            "xScale": "log10",
            "yScale": "log10",
            "series": [{
                "name": "Alpha",
                "points": [{ "x": 1.0, "y": 10.0 }, { "x": 100.0, "y": 1000.0 }]
            }]
        }),
        json!({
            "type": "bubble",
            "xScale": "log10",
            "yScale": "log10",
            "series": [{
                "name": "EMEA",
                "points": [{ "x": 1.0, "y": 10.0, "size": 25.0 }, { "x": 100.0, "y": 1000.0, "size": 100.0 }]
            }]
        }),
        json!({
            "type": "xyLines",
            "xScale": "log10",
            "yScale": "log10",
            "series": [{
                "name": "Ramp",
                "points": [{ "x": 1.0, "y": 10.0 }, { "x": 100.0, "y": 1000.0 }]
            }]
        }),
    ];

    for template in &templates {
        // 1. Valid log10 round-trips into ValidatedChartSpec with x_scale == y_scale == Log10.
        let validated = ingest_value(&scatter_doc(template.clone())).unwrap();
        let ValidatedNode::Chart(ref chart) = validated.node(NodeId::new(0)).unwrap().kind else {
            panic!("expected Chart");
        };
        let (xs, ys) = match &chart.spec {
            ValidatedChartSpec::Scatter(s) => (s.x_scale, s.y_scale),
            ValidatedChartSpec::Bubble(s) => (s.x_scale, s.y_scale),
            ValidatedChartSpec::XyLines(s) => (s.x_scale, s.y_scale),
            other => panic!("unexpected preset {other:?}"),
        };
        assert_eq!((xs, ys), (NumericScaleKind::Log10, NumericScaleKind::Log10));

        // 2. `zeroAnchored` + `log10` fails at `xDomainMode` / `yDomainMode` BOTH without and with
        //    explicit `xLim`/`yLim` (validated before limit checks).
        for (mode_key, lim_key) in [("xDomainMode", "xLim"), ("yDomainMode", "yLim")] {
            let mut no_lim = template.clone();
            no_lim[mode_key] = json!("zeroAnchored");
            assert_ingest_err(
                &scatter_doc(no_lim),
                ErrorCode::InvalidChart,
                &format!("pages[0].root.spec.{mode_key}"),
            );

            let mut with_lim = template.clone();
            with_lim[mode_key] = json!("zeroAnchored");
            with_lim[lim_key] = json!({ "min": 1.0, "max": 100.0 });
            assert_ingest_err(
                &scatter_doc(with_lim),
                ErrorCode::InvalidChart,
                &format!("pages[0].root.spec.{mode_key}"),
            );
        }

        // 3. Non-positive (`0.0`, `-0.0`, `-5.0`) series coordinates fail at exact `points[j].x`/`.y`.
        for bad_val in [0.0, -0.0, -5.0] {
            let mut bad_x = template.clone();
            bad_x["series"][0]["points"][0]["x"] = json!(bad_val);
            assert_ingest_err(
                &scatter_doc(bad_x),
                ErrorCode::InvalidChart,
                "pages[0].root.spec.series[0].points[0].x",
            );

            let mut bad_y = template.clone();
            bad_y["series"][0]["points"][1]["y"] = json!(bad_val);
            assert_ingest_err(
                &scatter_doc(bad_y),
                ErrorCode::InvalidChart,
                "pages[0].root.spec.series[0].points[1].y",
            );
        }

        // 4. Non-positive explicit `xLim` / `yLim` fail at `.min` / `.max`, and collapsed log limits
        //    (`1e15..1e15+1`) fail at `xLim` / `yLim`.
        for lim_key in ["xLim", "yLim"] {
            let mut bad_min = template.clone();
            bad_min[lim_key] = json!({ "min": 0.0, "max": 100.0 });
            assert_ingest_err(
                &scatter_doc(bad_min),
                ErrorCode::InvalidChart,
                &format!("pages[0].root.spec.{lim_key}.min"),
            );

            let mut bad_max = template.clone();
            bad_max[lim_key] = json!({ "min": 1.0, "max": -5.0 });
            assert_ingest_err(
                &scatter_doc(bad_max),
                ErrorCode::InvalidChart,
                &format!("pages[0].root.spec.{lim_key}.max"),
            );

            let mut collapsed = template.clone();
            collapsed[lim_key] = json!({ "min": 1e15, "max": 1e15 + 1.0 });
            assert_ingest_err(
                &scatter_doc(collapsed),
                ErrorCode::InvalidChart,
                &format!("pages[0].root.spec.{lim_key}"),
            );
        }

        // 5. Non-positive marks across all 4 `XyChartMarkSpec` variants fail at exact mark path
        //    EVEN when explicit limits are set and the mark lies outside them.
        let bad_marks = [
            (
                json!({ "type": "referenceLine", "axis": "x", "value": 0.0 }),
                "pages[0].root.spec.marks[0].value",
            ),
            (
                json!({ "type": "referenceLine", "axis": "y", "value": -2.0 }),
                "pages[0].root.spec.marks[0].value",
            ),
            (
                json!({ "type": "band", "span": { "type": "x", "start": 0.0, "end": 5.0 } }),
                "pages[0].root.spec.marks[0].span.start",
            ),
            (
                json!({ "type": "band", "span": { "type": "y", "start": -5.0, "end": -1.0 } }),
                "pages[0].root.spec.marks[0].span.start",
            ),
            (
                json!({ "type": "band", "span": { "type": "x", "start": 1.0, "end": -1.0 } }),
                "pages[0].root.spec.marks[0].span.end",
            ),
            (
                json!({ "type": "pointMarker", "x": -0.0, "y": 10.0 }),
                "pages[0].root.spec.marks[0].x",
            ),
            (
                json!({ "type": "pointMarker", "x": 10.0, "y": -1.0 }),
                "pages[0].root.spec.marks[0].y",
            ),
            (
                json!({ "type": "callout", "x": 0.0, "y": 10.0, "text": "Bad" }),
                "pages[0].root.spec.marks[0].x",
            ),
            (
                json!({ "type": "callout", "x": 10.0, "y": -5.0, "text": "Bad" }),
                "pages[0].root.spec.marks[0].y",
            ),
        ];
        for (mark, expected_path) in bad_marks {
            let mut doc_spec = template.clone();
            doc_spec["xLim"] = json!({ "min": 1.0, "max": 1000.0 });
            doc_spec["yLim"] = json!({ "min": 1.0, "max": 1000.0 });
            doc_spec["marks"] = json!([mark]);
            assert_ingest_err(
                &scatter_doc(doc_spec),
                ErrorCode::InvalidChart,
                expected_path,
            );
        }

        // 6. `ValueFormatSpec` `PercentageOverflow` on solved log ticks attributes accurately to
        //    `series`, `marks`, and `xLim`/`yLim`.
        let mut pct_lim = template.clone();
        pct_lim["xValueFmt"] = json!("{:.0%}");
        pct_lim["xLim"] = json!({ "min": 1e305, "max": 1e307 });
        assert_ingest_err(
            &scatter_doc(pct_lim),
            ErrorCode::InvalidChart,
            "pages[0].root.spec.xLim",
        );

        let mut pct_series = template.clone();
        pct_series["yValueFmt"] = json!("{:.0%}");
        pct_series["series"][0]["points"][1]["y"] = json!(1e306);
        assert_ingest_err(
            &scatter_doc(pct_series),
            ErrorCode::InvalidChart,
            "pages[0].root.spec.series",
        );

        let mut pct_mark = template.clone();
        pct_mark["yValueFmt"] = json!("{:.0%}");
        pct_mark["marks"] = json!([{ "type": "referenceLine", "axis": "y", "value": 1e306 }]);
        assert_ingest_err(
            &scatter_doc(pct_mark),
            ErrorCode::InvalidChart,
            "pages[0].root.spec.marks",
        );
    }

    // 7. `xyLines` `interpolation: "smooth"` with `xScale: "log10"`:
    //    - collapsed log10 X pair (`1e15`, `1e15 + 1.0`) fails at `series[0].points[1].x`
    //    - non-increasing X (`10.0`, `10.0`) fails at `series[0].points[1].x`
    //    - non-positive point (`0.0`, `10.0`) still attributes to `series[0].points[0].x` first!
    let smooth_collapsed = json!({
        "type": "xyLines",
        "xScale": "log10",
        "interpolation": "smooth",
        "series": [{
            "name": "Collapsed",
            "points": [{ "x": 1e15, "y": 1.0 }, { "x": 1e15 + 1.0, "y": 2.0 }]
        }]
    });
    assert_ingest_err(
        &scatter_doc(smooth_collapsed),
        ErrorCode::InvalidChart,
        "pages[0].root.spec.series[0].points[1].x",
    );

    let smooth_non_inc = json!({
        "type": "xyLines",
        "xScale": "log10",
        "interpolation": "smooth",
        "series": [{
            "name": "Flat",
            "points": [{ "x": 10.0, "y": 1.0 }, { "x": 10.0, "y": 2.0 }]
        }]
    });
    assert_ingest_err(
        &scatter_doc(smooth_non_inc),
        ErrorCode::InvalidChart,
        "pages[0].root.spec.series[0].points[1].x",
    );

    let smooth_nonpos_first = json!({
        "type": "xyLines",
        "xScale": "log10",
        "interpolation": "smooth",
        "series": [{
            "name": "ZeroFirst",
            "points": [{ "x": 0.0, "y": 1.0 }, { "x": 10.0, "y": 2.0 }]
        }]
    });
    assert_ingest_err(
        &scatter_doc(smooth_nonpos_first),
        ErrorCode::InvalidChart,
        "pages[0].root.spec.series[0].points[0].x",
    );

    // 8. Semi-log permits non-positive values on the linear companion axis.
    let semilog_ok = json!({
        "type": "scatter",
        "xScale": "log10",
        "yScale": "linear",
        "yDomainMode": "zeroAnchored",
        "series": [{
            "name": "Semi",
            "points": [{ "x": 1.0, "y": -10.0 }, { "x": 100.0, "y": 0.0 }]
        }],
        "marks": [
            { "type": "referenceLine", "axis": "y", "value": 0.0 }
        ]
    });
    assert!(ingest_value(&scatter_doc(semilog_ok)).is_ok());
}
