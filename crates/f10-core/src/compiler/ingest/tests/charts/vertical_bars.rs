use super::*;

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

    // Optional `lineWidths`: omitted defaults to `ChartLineWidths::default()`, explicit parses,
    // non-positive fails with `INVALID_VALUE` at exact `astPath`, missing/unknown keys fail with `INVALID_JSON`.
    assert_eq!(
        validated.themes["light"]
            .chart
            .as_ref()
            .unwrap()
            .line_widths,
        crate::charts::ChartLineWidths::default()
    );
    let mut with_custom_lw = base.clone();
    with_custom_lw["themes"]["light"]["chart"]["lineWidths"] = json!({
        "regular": { "primary": 3.2, "secondary": 2.1, "muted": 1.1 },
        "compact": { "primary": 2.4, "secondary": 1.6, "muted": 0.85 }
    });
    let validated_lw = ingest_value(&with_custom_lw).unwrap();
    let lw = validated_lw.themes["light"]
        .chart
        .as_ref()
        .unwrap()
        .line_widths;
    assert_eq!(lw.regular.primary.get(), 3.2);
    assert_eq!(lw.regular.secondary.get(), 2.1);
    assert_eq!(lw.regular.muted.get(), 1.1);
    assert_eq!(lw.compact.primary.get(), 2.4);
    assert_eq!(lw.compact.secondary.get(), 1.6);
    assert_eq!(lw.compact.muted.get(), 0.85);

    for (scale, field, bad_val) in [
        ("regular", "primary", 0.0_f64),
        ("regular", "secondary", -0.5),
        ("regular", "muted", -0.0),
        ("compact", "primary", -2.0),
        ("compact", "secondary", 0.0),
        ("compact", "muted", -1.0),
    ] {
        let mut bad_lw = base.clone();
        bad_lw["themes"]["unused"]["chart"]["lineWidths"] = json!({
            "regular": { "primary": 2.0, "secondary": 1.4, "muted": 0.95 },
            "compact": { "primary": 1.6, "secondary": 1.15, "muted": 0.8 }
        });
        bad_lw["themes"]["unused"]["chart"]["lineWidths"][scale][field] = json!(bad_val);
        let err = ingest_value(&bad_lw).unwrap_err();
        assert_eq!(err.code(), ErrorCode::InvalidValue);
        assert_eq!(
            err.ast_path(),
            Some(format!("themes[\"unused\"].chart.lineWidths.{scale}.{field}").as_str())
        );
    }

    for bad_lw_json in [
        json!({ "regular": { "primary": 2.0, "secondary": 1.4, "muted": 0.95 } }),
        json!({
            "regular": { "primary": 2.0, "secondary": 1.4 },
            "compact": { "primary": 1.6, "secondary": 1.15, "muted": 0.8 }
        }),
        json!({
            "regular": { "primary": 2.0, "secondary": 1.4, "muted": 0.95, "extra": 1.0 },
            "compact": { "primary": 1.6, "secondary": 1.15, "muted": 0.8 }
        }),
        json!({
            "regular": { "primary": 2.0, "secondary": 1.4, "muted": 0.95 },
            "compact": { "primary": 1.6, "secondary": 1.15, "muted": 0.8 },
            "extra": true
        }),
    ] {
        let mut bad_lw = base.clone();
        bad_lw["themes"]["unused"]["chart"]["lineWidths"] = bad_lw_json;
        let err = ingest_value(&bad_lw).unwrap_err();
        assert_eq!(err.code(), ErrorCode::InvalidJson);
    }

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
    ctrl_cat["pages"][0]["root"]["spec"]["categories"][1] = json!("FY\r23");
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
    ctrl_cat["pages"][0]["root"]["spec"]["categories"][0] = json!("FY\r22");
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

    // Cancelling extreme positive & negative values yield `net_total == 0.0`, which passes under explicit `yLim`
    // when `segmentLabels: "none"`, while `segmentLabels: "fit"` fails Pass 1 at `...series[0].values[0]` (Scenario 3).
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
        "showTotals": true,
        "segmentLabels": "none"
    });
    ingest_value(&cancel_extremes).expect("cancelling extremes with explicit yLim must pass");

    let mut cancel_extremes_fit = cancel_extremes;
    cancel_extremes_fit["pages"][0]["root"]["spec"]["segmentLabels"] = json!("fit");
    let err = ingest_value(&cancel_extremes_fit).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(
        err.ast_path(),
        Some("pages[0].root.spec.series[0].values[0]")
    );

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
    assert_eq!(gb.value_label_mode, crate::charts::ValueLabelMode::Outside);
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
    ctrl_cat["pages"][0]["root"]["spec"]["categories"][0] = json!("No\rrth");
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
    assert_eq!(vb.value_label_mode, crate::charts::ValueLabelMode::Outside);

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
fn editorial_tier_1a_pass1_highlights_step_color_vertical_chrome_and_tick_units() {
    use crate::compiler::ingest::chart::ValidatedChartSpec;
    use crate::spec::{ChartVisibility, TickUnitMode, XAxisPosition};

    let base = chart_doc_base();

    // 1. Valid timelineBars with highlights, vertical chrome (including valueAxis: hidden + tickMarks: visible),
    //    and tickUnits: topOnly lowers cleanly.
    let mut valid_tb = base.clone();
    valid_tb["pages"][0]["root"]["spec"] = json!({
        "type": "timelineBars",
        "categories": ["Q1", "Q2", "Q3", "Q4"],
        "values": [10.0, 25.0, 18.0, 40.0],
        "forecastStart": 3,
        "highlights": [
            { "indices": [0, 2], "color": "accent", "label": "Promo" },
            { "indices": [3], "color": "#dc2626" }
        ],
        "valueFmt": "${:.0f}M",
        "valueAxis": "hidden",
        "gridlines": "hidden",
        "axisSpine": "hidden",
        "zeroBaseline": "visible",
        "tickMarks": "visible",
        "tickUnits": "topOnly"
    });
    let validated = ingest_value(&valid_tb).unwrap();
    let ValidatedNode::Chart(ref chart) = validated.node(NodeId::new(0)).unwrap().kind else {
        panic!("expected Chart");
    };
    let ValidatedChartSpec::TimelineBars(ref tb) = chart.spec else {
        panic!("expected TimelineBars");
    };
    assert_eq!(tb.highlights.len(), 2);
    assert_eq!(tb.highlights[0].indices, vec![0, 2]);
    assert_eq!(tb.highlights[0].label.as_deref(), Some("Promo"));
    assert_eq!(tb.highlights[1].indices, vec![3]);
    assert_eq!(tb.highlights[1].label, None);
    assert_eq!(tb.chrome.value_axis, ChartVisibility::Hidden);
    assert_eq!(tb.chrome.gridlines, ChartVisibility::Hidden);
    assert_eq!(tb.chrome.axis_spine, ChartVisibility::Hidden);
    assert_eq!(tb.chrome.zero_baseline, ChartVisibility::Visible);
    assert_eq!(tb.chrome.tick_marks, ChartVisibility::Visible);
    assert_eq!(tb.chrome.x_axis_position, XAxisPosition::Bottom);
    assert_eq!(tb.chrome.tick_units, TickUnitMode::TopOnly);

    // 2. timelineBars.highlights validation errors and exact astPaths.
    for (highlights_json, expected_code, expected_path) in [
        (
            json!([{ "indices": [], "color": "accent" }]),
            ErrorCode::InvalidChart,
            "pages[0].root.spec.highlights[0].indices",
        ),
        (
            json!([{ "indices": [0, 4], "color": "accent" }]),
            ErrorCode::InvalidChart,
            "pages[0].root.spec.highlights[0].indices[1]",
        ),
        (
            json!([{ "indices": [1, 1], "color": "accent" }]),
            ErrorCode::InvalidChart,
            "pages[0].root.spec.highlights[0].indices[1]",
        ),
        (
            json!([
                { "indices": [0, 2], "color": "accent" },
                { "indices": [2], "color": "#dc2626" }
            ]),
            ErrorCode::InvalidChart,
            "pages[0].root.spec.highlights[1].indices[0]",
        ),
        (
            json!([{ "indices": [0], "color": "noSuchToken" }]),
            ErrorCode::UnknownColorToken,
            "pages[0].root.spec.highlights[0].color",
        ),
        (
            json!([{ "indices": [0], "color": "#zzzzzz" }]),
            ErrorCode::InvalidColor,
            "pages[0].root.spec.highlights[0].color",
        ),
        (
            json!([{ "indices": [0], "color": "accent", "label": "Bad\nLine" }]),
            ErrorCode::ControlCharacter,
            "pages[0].root.spec.highlights[0].label",
        ),
        (
            json!([{ "indices": [0], "color": "accent", "label": "   " }]),
            ErrorCode::InvalidValue,
            "pages[0].root.spec.highlights[0].label",
        ),
    ] {
        let mut bad = valid_tb.clone();
        bad["pages"][0]["root"]["spec"]["highlights"] = highlights_json;
        let err = ingest_value(&bad).unwrap_err();
        assert_eq!(err.code(), expected_code, "{expected_path}");
        assert_eq!(err.ast_path(), Some(expected_path));
    }

    // 3. varianceBridge step `color` validation (token, hex, unknown token, malformed hex).
    let mut valid_vb = base.clone();
    valid_vb["pages"][0]["root"]["spec"] = json!({
        "type": "varianceBridge",
        "steps": [
            { "label": "Start", "kind": "total", "value": 100.0, "color": "accent" },
            { "label": "Shock", "kind": "delta", "value": -20.0, "color": "#dc2626" },
            { "label": "End", "kind": "total", "value": 80.0 }
        ],
        "tickUnits": "topOnly"
    });
    let validated_vb = ingest_value(&valid_vb).unwrap();
    let ValidatedNode::Chart(ref vb_chart) = validated_vb.node(NodeId::new(0)).unwrap().kind else {
        panic!("expected Chart");
    };
    let ValidatedChartSpec::VarianceBridge(ref vb) = vb_chart.spec else {
        panic!("expected VarianceBridge");
    };
    assert!(vb.steps[0].color.is_some());
    assert!(vb.steps[1].color.is_some());
    assert!(vb.steps[2].color.is_none());
    assert_eq!(vb.chrome.tick_units, TickUnitMode::TopOnly);

    for (bad_color, expected_code) in [
        ("missingColor", ErrorCode::UnknownColorToken),
        ("#12345", ErrorCode::InvalidColor),
    ] {
        let mut bad = valid_vb.clone();
        bad["pages"][0]["root"]["spec"]["steps"][1]["color"] = json!(bad_color);
        let err = ingest_value(&bad).unwrap_err();
        assert_eq!(err.code(), expected_code);
        assert_eq!(err.ast_path(), Some("pages[0].root.spec.steps[1].color"));
    }

    // 4. tickUnits: topOnly still catches eager percent overflow on non-terminal bare ticks.
    let mut pct_ovf = base;
    pct_ovf["pages"][0]["root"]["spec"] = json!({
        "type": "timelineBars",
        "categories": ["Q1"],
        "values": [0.5],
        "valueFmt": "{:.0%}",
        "yLim": { "min": -1.0e307, "max": 1.0 },
        "tickUnits": "topOnly"
    });
    let err = ingest_value(&pct_ovf).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.yLim"));
}

#[test]
fn lollipop_scenario_1_timeline_bars_serde_default_pass1_validation_and_headroom() {
    use crate::charts::ValueLabelMode;
    use crate::compiler::ingest::chart::ValidatedChartSpec;
    use crate::spec::{BarStyle, ChartSpec, TimelineBarsSpec};

    let base = chart_doc_base();

    // 1. Default omission on deserialization & serialization (`skip_serializing_if = "BarStyle::is_default"`).
    let parsed_default: ChartSpec = serde_json::from_value(json!({
        "type": "timelineBars",
        "categories": ["Q1", "Q2"],
        "values": [10.0, 20.0]
    }))
    .unwrap();
    let ChartSpec::TimelineBars(ref tb_default) = parsed_default else {
        panic!("expected TimelineBars");
    };
    assert_eq!(tb_default.style, BarStyle::Bar);
    let ser_default = serde_json::to_value(&parsed_default).unwrap();
    assert!(
        ser_default.get("style").is_none(),
        "default BarStyle::Bar must be omitted on serialization: {ser_default}"
    );

    let parsed_explicit_bar: TimelineBarsSpec = serde_json::from_value(json!({
        "categories": ["Q1"],
        "values": [10.0],
        "style": "bar"
    }))
    .unwrap();
    assert_eq!(parsed_explicit_bar.style, BarStyle::Bar);
    assert!(
        serde_json::to_value(&parsed_explicit_bar)
            .unwrap()
            .get("style")
            .is_none()
    );

    let parsed_lollipop: TimelineBarsSpec = serde_json::from_value(json!({
        "categories": ["Q1"],
        "values": [10.0],
        "style": "lollipop"
    }))
    .unwrap();
    assert_eq!(parsed_lollipop.style, BarStyle::Lollipop);
    assert_eq!(
        serde_json::to_value(&parsed_lollipop).unwrap()["style"],
        json!("lollipop")
    );

    // 2. Invalid runtime `style` string fails Pass 1 deserialization with `INVALID_JSON`.
    let mut bad_style = base.clone();
    bad_style["pages"][0]["root"]["spec"]["style"] = json!("dumbbell");
    let err = ingest_value(&bad_style).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidJson);

    // 3. Valid `style: "lollipop"` with omitted or explicit `valueLabelPlacement: "outside"` and `showValues: true`.
    for placement in [None, Some("outside")] {
        let mut doc = base.clone();
        doc["pages"][0]["root"]["spec"]["style"] = json!("lollipop");
        doc["pages"][0]["root"]["spec"]["showValues"] = json!(true);
        if let Some(p) = placement {
            doc["pages"][0]["root"]["spec"]["valueLabelPlacement"] = json!(p);
        }
        let validated = ingest_value(&doc).unwrap();
        let ValidatedNode::Chart(ref chart) = validated.node(NodeId::new(0)).unwrap().kind else {
            panic!("expected Chart");
        };
        let ValidatedChartSpec::TimelineBars(ref tb) = chart.spec else {
            panic!("expected TimelineBars");
        };
        assert_eq!(tb.style, BarStyle::Lollipop);
        assert_eq!(tb.value_label_mode, ValueLabelMode::Outside);
    }

    // 4. `style: "lollipop"` + `insideCenter` or `insideEnd` -> `INVALID_CHART` at `...valueLabelPlacement`.
    for bad_placement in ["insideCenter", "insideEnd"] {
        let mut doc = base.clone();
        doc["pages"][0]["root"]["spec"]["style"] = json!("lollipop");
        doc["pages"][0]["root"]["spec"]["valueLabelPlacement"] = json!(bad_placement);
        let err = ingest_value(&doc).unwrap_err();
        assert_eq!(err.code(), ErrorCode::InvalidChart);
        assert_eq!(
            err.ast_path(),
            Some("pages[0].root.spec.valueLabelPlacement")
        );
    }

    // 5. `showValues: false` + `valueLabelPlacement: "outside"` still rejected for both `bar` and `lollipop`.
    for style in ["bar", "lollipop"] {
        let mut doc = base.clone();
        doc["pages"][0]["root"]["spec"]["style"] = json!(style);
        doc["pages"][0]["root"]["spec"]["showValues"] = json!(false);
        doc["pages"][0]["root"]["spec"]["valueLabelPlacement"] = json!("outside");
        let err = ingest_value(&doc).unwrap_err();
        assert_eq!(err.code(), ErrorCode::InvalidChart);
        assert_eq!(
            err.ast_path(),
            Some("pages[0].root.spec.valueLabelPlacement")
        );
    }

    // 6. Auto-domain 12% headroom enabled under `style: "lollipop"` even with `showValues: false`:
    //    `1.45e308` passes with `style: "bar"` + `showValues: false`, but overflows 12% headroom
    //    (`1.45e308 * 1.12 = 1.624e308` -> snaps to `2.0e308` > f64::MAX) under `style: "lollipop"`.
    let mut bar_no_vals = base.clone();
    bar_no_vals["pages"][0]["root"]["spec"] = json!({
        "type": "timelineBars",
        "categories": ["A"],
        "values": [1.45e308],
        "showValues": false
    });
    assert!(ingest_value(&bar_no_vals).is_ok());

    let mut lolli_no_vals = bar_no_vals;
    lolli_no_vals["pages"][0]["root"]["spec"]["style"] = json!("lollipop");
    let err = ingest_value(&lolli_no_vals).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(err.ast_path(), Some("pages[0].root.spec.values"));
}
