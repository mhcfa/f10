//! Pass 1 eager validation tests for `treemap` and `groupedTreemap` (Scenario 8).

use super::*;
use crate::compiler::ingest::chart::ValidatedChartSpec;
use crate::spec::{
    ChartSpec, DocumentSpec, NodeSpec, PageEntrySpec, TreemapLabelMode, TreemapSort,
};

fn treemap_doc(spec: Value) -> Value {
    let mut doc = chart_doc_base();
    doc["pages"][0]["root"]["spec"] = spec;
    doc
}

fn valid_treemap_spec() -> Value {
    json!({
        "type": "treemap",
        "items": [
            { "label": "Equities", "value": 60.0, "color": "accent" },
            { "label": "Bonds", "value": 30.0, "color": "#10b981cc" },
            { "label": "Equities", "value": 10.0 }
        ],
        "sort": "descending",
        "valueFmt": "${:,.0f}M",
        "percentFmt": "{:.1%}",
        "tileLabels": "nameAndPercent",
        "legendLoc": "top",
        "legendNcol": 2
    })
}

fn valid_grouped_treemap_spec() -> Value {
    json!({
        "type": "groupedTreemap",
        "groups": [
            {
                "label": "Technology",
                "color": "accent",
                "items": [
                    { "label": "Cloud", "value": 250.0 },
                    { "label": "AI", "value": 150.0, "color": "#f59e0b" }
                ]
            },
            {
                "label": "Operations",
                "items": [
                    { "label": "Support", "value": 100.0 }
                ]
            }
        ],
        "sort": "none",
        "valueFmt": "${:,.0f}M",
        "percentFmt": "{:.0%}",
        "tileLabels": "nameValueAndPercent",
        "groupLabels": "nameAndPercent",
        "legendLoc": "right",
        "legendNcol": 1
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
fn scenario_8_treemap_and_grouped_treemap_valid_ingest_allows_duplicate_labels() {
    let tm_validated =
        ingest_json(&serde_json::to_string(&treemap_doc(valid_treemap_spec())).unwrap())
            .expect("valid treemap (including duplicate labels) must ingest cleanly");
    let ValidatedNode::Chart(tm_node) = &tm_validated.node(NodeId::new(0)).unwrap().kind else {
        panic!("expected Chart node");
    };
    let ValidatedChartSpec::Treemap(ref tm) = tm_node.spec else {
        panic!("expected ValidatedChartSpec::Treemap");
    };
    assert_eq!(tm.items.len(), 3);
    assert_eq!(tm.sort, TreemapSort::Descending);
    assert_eq!(tm.tile_labels, TreemapLabelMode::NameAndPercent);

    let gtm_validated =
        ingest_json(&serde_json::to_string(&treemap_doc(valid_grouped_treemap_spec())).unwrap())
            .expect("valid groupedTreemap must ingest cleanly");
    let ValidatedNode::Chart(gtm_node) = &gtm_validated.node(NodeId::new(0)).unwrap().kind else {
        panic!("expected Chart node");
    };
    let ValidatedChartSpec::GroupedTreemap(ref gtm) = gtm_node.spec else {
        panic!("expected ValidatedChartSpec::GroupedTreemap");
    };
    assert_eq!(gtm.groups.len(), 2);
    assert_eq!(gtm.sort, TreemapSort::None);
    assert_eq!(gtm.group_labels, TreemapLabelMode::NameAndPercent);
}

#[test]
fn scenario_8_pass1_fail_fast_errors_and_exact_ast_paths() {
    // 1. Missing chart theme on scoped page/box.
    let mut no_chart_theme = treemap_doc(valid_treemap_spec());
    no_chart_theme["pages"][0]["theme"] = json!("dark");
    assert_ingest_err(
        &no_chart_theme,
        ErrorCode::MissingChartTheme,
        "pages[0].root",
    );

    // 2. Empty `items` / `groups` / `groups[g].items`.
    let mut empty_items = valid_treemap_spec();
    empty_items["items"] = json!([]);
    assert_ingest_err(
        &treemap_doc(empty_items),
        ErrorCode::InvalidChart,
        "pages[0].root.spec.items",
    );

    let mut empty_groups = valid_grouped_treemap_spec();
    empty_groups["groups"] = json!([]);
    assert_ingest_err(
        &treemap_doc(empty_groups),
        ErrorCode::InvalidChart,
        "pages[0].root.spec.groups",
    );

    let mut empty_group_items = valid_grouped_treemap_spec();
    empty_group_items["groups"][1]["items"] = json!([]);
    assert_ingest_err(
        &treemap_doc(empty_group_items),
        ErrorCode::InvalidChart,
        "pages[0].root.spec.groups[1].items",
    );

    // 3. Blank or `\n`-containing labels on items, groups, and grouped items.
    let mut blank_item = valid_treemap_spec();
    blank_item["items"][1]["label"] = json!("   ");
    assert_ingest_err(
        &treemap_doc(blank_item),
        ErrorCode::InvalidValue,
        "pages[0].root.spec.items[1].label",
    );
    let mut ctrl_item = valid_treemap_spec();
    ctrl_item["items"][0]["label"] = json!("Line1\rLine2");
    assert_ingest_err(
        &treemap_doc(ctrl_item),
        ErrorCode::ControlCharacter,
        "pages[0].root.spec.items[0].label",
    );
    let mut blank_line_item = valid_treemap_spec();
    blank_line_item["items"][0]["label"] = json!("Line1\n\nLine2");
    assert_ingest_err(
        &treemap_doc(blank_line_item),
        ErrorCode::InvalidValue,
        "pages[0].root.spec.items[0].label",
    );

    let mut blank_group = valid_grouped_treemap_spec();
    blank_group["groups"][0]["label"] = json!("");
    assert_ingest_err(
        &treemap_doc(blank_group),
        ErrorCode::InvalidValue,
        "pages[0].root.spec.groups[0].label",
    );
    let mut ctrl_group = valid_grouped_treemap_spec();
    ctrl_group["groups"][1]["label"] = json!("Ops\nTeam");
    assert_ingest_err(
        &treemap_doc(ctrl_group),
        ErrorCode::ControlCharacter,
        "pages[0].root.spec.groups[1].label",
    );
    let mut ctrl_group_item = valid_grouped_treemap_spec();
    ctrl_group_item["groups"][0]["items"][1]["label"] = json!("AI\tOps");
    assert_ingest_err(
        &treemap_doc(ctrl_group_item),
        ErrorCode::ControlCharacter,
        "pages[0].root.spec.groups[0].items[1].label",
    );

    // 4. `value <= 0` or non-finite.
    for bad_val in [0.0_f64, -0.0_f64, -10.0_f64] {
        let mut bad_tm = valid_treemap_spec();
        bad_tm["items"][2]["value"] = json!(bad_val);
        assert_ingest_err(
            &treemap_doc(bad_tm),
            ErrorCode::InvalidChart,
            "pages[0].root.spec.items[2].value",
        );

        let mut bad_gtm = valid_grouped_treemap_spec();
        bad_gtm["groups"][0]["items"][1]["value"] = json!(bad_val);
        assert_ingest_err(
            &treemap_doc(bad_gtm),
            ErrorCode::InvalidChart,
            "pages[0].root.spec.groups[0].items[1].value",
        );
    }

    for non_finite in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        let mut doc: DocumentSpec =
            serde_json::from_value(treemap_doc(valid_treemap_spec())).unwrap();
        let PageEntrySpec::Page(page) = &mut doc.pages[0];
        let Some(NodeSpec::Chart(chart_node)) = page.root.as_mut() else {
            panic!("expected Chart node");
        };
        let ChartSpec::Treemap(ref mut tm) = chart_node.spec else {
            panic!("expected Treemap");
        };
        tm.items[1].value = non_finite;
        let err = validate_document(&doc).unwrap_err();
        assert_eq!(err.code(), ErrorCode::InvalidValue);
        assert_eq!(err.ast_path(), Some("pages[0].root.spec.items[1].value"));

        let mut gdoc: DocumentSpec =
            serde_json::from_value(treemap_doc(valid_grouped_treemap_spec())).unwrap();
        let PageEntrySpec::Page(gpage) = &mut gdoc.pages[0];
        let Some(NodeSpec::Chart(gnode)) = gpage.root.as_mut() else {
            panic!("expected Chart node");
        };
        let ChartSpec::GroupedTreemap(ref mut gtm) = gnode.spec else {
            panic!("expected GroupedTreemap");
        };
        gtm.groups[0].items[0].value = non_finite;
        let gerr = validate_document(&gdoc).unwrap_err();
        assert_eq!(gerr.code(), ErrorCode::InvalidValue);
        assert_eq!(
            gerr.ast_path(),
            Some("pages[0].root.spec.groups[0].items[0].value")
        );
    }

    // 5. f64 sum overflow & share underflow (flat, within-group, grand-total group, grand-total item).
    let mut flat_overflow = valid_treemap_spec();
    flat_overflow["items"] = json!([
        { "label": "A", "value": 1e308 },
        { "label": "B", "value": 1e308 }
    ]);
    assert_ingest_err(
        &treemap_doc(flat_overflow),
        ErrorCode::InvalidChart,
        "pages[0].root.spec.items[1].value",
    );

    let mut flat_underflow = valid_treemap_spec();
    flat_underflow["items"] = json!([
        { "label": "Huge", "value": 1e308 },
        { "label": "Tiny", "value": 1e-308 }
    ]);
    assert_ingest_err(
        &treemap_doc(flat_underflow),
        ErrorCode::InvalidChart,
        "pages[0].root.spec.items[1].value",
    );

    let mut group_sum_overflow = valid_grouped_treemap_spec();
    group_sum_overflow["groups"] = json!([
        {
            "label": "Big",
            "items": [
                { "label": "A", "value": 1e308 },
                { "label": "B", "value": 1e308 }
            ]
        }
    ]);
    assert_ingest_err(
        &treemap_doc(group_sum_overflow),
        ErrorCode::InvalidChart,
        "pages[0].root.spec.groups[0].items[1].value",
    );

    let mut within_group_underflow = valid_grouped_treemap_spec();
    within_group_underflow["groups"] = json!([
        {
            "label": "Wide",
            "items": [
                { "label": "Huge", "value": 1e308 },
                { "label": "Tiny", "value": 1e-308 }
            ]
        }
    ]);
    assert_ingest_err(
        &treemap_doc(within_group_underflow),
        ErrorCode::InvalidChart,
        "pages[0].root.spec.groups[0].items[1].value",
    );

    let mut grand_total_overflow = valid_grouped_treemap_spec();
    grand_total_overflow["groups"] = json!([
        { "label": "G0", "items": [{ "label": "A", "value": 1e308 }] },
        { "label": "G1", "items": [{ "label": "B", "value": 1e308 }] }
    ]);
    assert_ingest_err(
        &treemap_doc(grand_total_overflow),
        ErrorCode::InvalidChart,
        "pages[0].root.spec.groups[1]",
    );

    let mut group_share_underflow = valid_grouped_treemap_spec();
    group_share_underflow["groups"] = json!([
        { "label": "Giant", "items": [{ "label": "A", "value": 1e308 }] },
        { "label": "Micro", "items": [{ "label": "B", "value": 1e-308 }] }
    ]);
    assert_ingest_err(
        &treemap_doc(group_share_underflow),
        ErrorCode::InvalidChart,
        "pages[0].root.spec.groups[1]",
    );

    // Within-group share succeeds (`1e-100 / 1e200 = 1e-300 > 0`), group share succeeds (`1e200 / 1e308 = 1e-108 > 0`),
    // but grand-total item share underflows (`1e-100 / 1e308 == 0.0`).
    let mut grand_item_underflow = valid_grouped_treemap_spec();
    grand_item_underflow["groups"] = json!([
        { "label": "Giant", "items": [{ "label": "A", "value": 1e308 }] },
        {
            "label": "Mixed",
            "items": [
                { "label": "M1", "value": 1e200 },
                { "label": "M2", "value": 1e-100 }
            ]
        }
    ]);
    assert_ingest_err(
        &treemap_doc(grand_item_underflow),
        ErrorCode::InvalidChart,
        "pages[0].root.spec.groups[1].items[1].value",
    );

    // 6. Eager `valueFmt` & `percentFmt` validation even when `tileLabels == "none"` & `groupLabels == "none"`.
    let mut bad_vfmt = valid_treemap_spec();
    bad_vfmt["tileLabels"] = json!("none");
    bad_vfmt["valueFmt"] = json!("plain");
    assert_ingest_err(
        &treemap_doc(bad_vfmt),
        ErrorCode::InvalidChart,
        "pages[0].root.spec.valueFmt",
    );

    let mut bad_pfmt = valid_grouped_treemap_spec();
    bad_pfmt["tileLabels"] = json!("none");
    bad_pfmt["groupLabels"] = json!("none");
    bad_pfmt["percentFmt"] = json!("{:.101f}");
    assert_ingest_err(
        &treemap_doc(bad_pfmt),
        ErrorCode::InvalidChart,
        "pages[0].root.spec.percentFmt",
    );

    let mut ctrl_pfmt = valid_treemap_spec();
    ctrl_pfmt["tileLabels"] = json!("none");
    ctrl_pfmt["percentFmt"] = json!("{:.0%}\n");
    assert_ingest_err(
        &treemap_doc(ctrl_pfmt),
        ErrorCode::ControlCharacter,
        "pages[0].root.spec.percentFmt",
    );

    // `%` overflow on item.value when `tileLabels == "none"`.
    let mut overflow_item_vfmt = valid_treemap_spec();
    overflow_item_vfmt["tileLabels"] = json!("none");
    overflow_item_vfmt["items"] = json!([{ "label": "Huge", "value": 1e307 }]);
    overflow_item_vfmt["valueFmt"] = json!("{:.0%}");
    assert_ingest_err(
        &treemap_doc(overflow_item_vfmt),
        ErrorCode::InvalidChart,
        "pages[0].root.spec.items[0].value",
    );

    // `%` overflow on `group_sum` even when individual items (`1e306 * 100 = 1e308`) do NOT overflow
    // and both `tileLabels` & `groupLabels` are `"none"`!
    let mut overflow_group_vfmt = valid_grouped_treemap_spec();
    overflow_group_vfmt["tileLabels"] = json!("none");
    overflow_group_vfmt["groupLabels"] = json!("none");
    overflow_group_vfmt["groups"] = json!([
        {
            "label": "BigSum",
            "items": [
                { "label": "A", "value": 1e306 },
                { "label": "B", "value": 1e306 }
            ]
        }
    ]);
    overflow_group_vfmt["valueFmt"] = json!("{:.0%}");
    assert_ingest_err(
        &treemap_doc(overflow_group_vfmt),
        ErrorCode::InvalidChart,
        "pages[0].root.spec.groups[0]",
    );

    // 7. `legendNcol: 0`.
    let mut zero_ncol = valid_treemap_spec();
    zero_ncol["legendNcol"] = json!(0);
    assert_ingest_err(
        &treemap_doc(zero_ncol),
        ErrorCode::InvalidValue,
        "pages[0].root.spec.legendNcol",
    );

    // 8. Unknown color token & invalid hex literal.
    let mut unknown_item_color = valid_treemap_spec();
    unknown_item_color["items"][0]["color"] = json!("noSuchToken");
    assert_ingest_err(
        &treemap_doc(unknown_item_color),
        ErrorCode::UnknownColorToken,
        "pages[0].root.spec.items[0].color",
    );

    let mut unknown_group_color = valid_grouped_treemap_spec();
    unknown_group_color["groups"][0]["color"] = json!("noSuchToken");
    assert_ingest_err(
        &treemap_doc(unknown_group_color),
        ErrorCode::UnknownColorToken,
        "pages[0].root.spec.groups[0].color",
    );

    let mut bad_hex = valid_grouped_treemap_spec();
    bad_hex["groups"][0]["items"][0]["color"] = json!("#123");
    assert_ingest_err(
        &treemap_doc(bad_hex),
        ErrorCode::InvalidColor,
        "pages[0].root.spec.groups[0].items[0].color",
    );

    // 9. Forbidden unknown keys (`marks`, `groups` on `treemap`, `items` on `groupedTreemap`) fail JSON deserialization.
    for bad_spec in [
        json!({ "type": "treemap", "items": [{ "label": "A", "value": 1.0 }], "marks": [] }),
        json!({ "type": "treemap", "items": [{ "label": "A", "value": 1.0 }], "groups": [] }),
        json!({ "type": "groupedTreemap", "groups": [{ "label": "G", "items": [{ "label": "A", "value": 1.0 }] }], "marks": [] }),
        json!({ "type": "groupedTreemap", "groups": [{ "label": "G", "items": [{ "label": "A", "value": 1.0 }] }], "items": [] }),
    ] {
        let raw = serde_json::to_string(&treemap_doc(bad_spec)).unwrap();
        let err = ingest_json(&raw).unwrap_err();
        assert_eq!(err.code(), ErrorCode::InvalidJson);
    }
}
