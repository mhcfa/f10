//! Pass 1 ingest validation tests for `sankey` staged flow charts (Scenario 7).

use super::*;
use crate::compiler::ingest::chart::ValidatedChartSpec;
use crate::spec::{ColorSpec, SankeyLinkColorMode, SankeyNodeLabelMode};

fn sankey_doc(spec: Value) -> Value {
    let mut doc = chart_doc_base();
    doc["pages"][0]["root"] = json!({
        "type": "chart",
        "label": "sankey-test",
        "spec": spec
    });
    doc
}

fn minimal_sankey_spec() -> Value {
    json!({
        "type": "sankey",
        "stages": [
            { "label": "Sources", "nodes": [{ "id": "a", "label": "Alpha" }] },
            { "label": "Targets", "nodes": [{ "id": "b", "label": "Beta" }] }
        ],
        "links": [
            { "source": "a", "target": "b", "value": 100.0 }
        ]
    })
}

#[test]
fn sankey_pass1_accepts_defaults_explicit_value_skip_column_and_normalizes_neg_zero_opacity() {
    let doc = sankey_doc(json!({
        "type": "sankey",
        "stages": [
            {
                "label": "Acquisition",
                "nodes": [{ "id": "vis", "label": "Visitors", "value": 1000.0, "color": "accent" }]
            },
            {
                "nodes": [{ "id": "sig", "label": "Signups", "color": "#10b981cc" }]
            },
            {
                "label": "Conversion",
                "nodes": [{ "id": "paid", "label": "Paid" }]
            }
        ],
        "links": [
            { "source": "vis", "target": "sig", "value": 400.0, "color": "lightOnly" },
            { "source": "vis", "target": "paid", "value": 50.0, "color": "#f59e0b" },
            { "source": "sig", "target": "paid", "value": 180.0 }
        ],
        "valueFmt": "${:,.0f}",
        "percentFmt": "{:.1%}",
        "nodeLabels": "nameValueAndPercent",
        "linkColorMode": "target",
        "fillOpacity": -0.0
    }));

    let validated = ingest_value(&doc).expect("valid sankey should ingest");
    let ValidatedNode::Chart(chart_node) = &validated.node(NodeId::new(0)).unwrap().kind else {
        panic!("expected Chart node at root");
    };
    let ValidatedChartSpec::Sankey(ref sankey) = chart_node.spec else {
        panic!("expected ValidatedChartSpec::Sankey");
    };
    assert_eq!(sankey.stages.len(), 3);
    assert_eq!(sankey.stages[0].label.as_deref(), Some("Acquisition"));
    assert_eq!(sankey.stages[1].label, None);
    assert_eq!(sankey.stages[0].nodes[0].value, Some(1000.0));
    assert!(matches!(
        sankey.stages[0].nodes[0].color,
        Some(ColorSpec::Token(ref id)) if id.as_str() == "accent"
    ));
    assert!(matches!(
        sankey.links[0].color,
        Some(ColorSpec::Token(ref id)) if id.as_str() == "lightOnly"
    ));
    assert_eq!(sankey.node_labels, SankeyNodeLabelMode::NameValueAndPercent);
    assert_eq!(sankey.link_color_mode, SankeyLinkColorMode::Target);
    // `-0.0` normalized to positive `0.0`.
    let opacity = sankey.fill_opacity.expect("fillOpacity present");
    assert_eq!(opacity.to_bits(), 0.0_f32.to_bits());

    // Minimal defaults also ingest cleanly.
    let min_val = ingest_value(&sankey_doc(minimal_sankey_spec())).expect("minimal sankey");
    let ValidatedNode::Chart(min_chart) = &min_val.node(NodeId::new(0)).unwrap().kind else {
        panic!("expected Chart node at root");
    };
    let ValidatedChartSpec::Sankey(ref min_sankey) = min_chart.spec else {
        panic!("expected ValidatedChartSpec::Sankey");
    };
    assert_eq!(min_sankey.node_labels, SankeyNodeLabelMode::NameAndValue);
    assert_eq!(min_sankey.link_color_mode, SankeyLinkColorMode::Source);
    assert_eq!(min_sankey.fill_opacity, None);
}

#[test]
fn sankey_pass1_requires_chart_theme_in_active_scope() {
    let mut doc = sankey_doc(minimal_sankey_spec());
    doc["pages"][0]["theme"] = json!("dark"); // dark lacks `chart` in `chart_doc_base()`
    let err = ingest_value(&doc).unwrap_err();
    assert_eq!(err.code(), ErrorCode::MissingChartTheme);
    assert_eq!(err.ast_path(), Some("pages[0].root"));
}

#[test]
fn sankey_pass1_rejects_disallowed_marks_and_unknown_fields() {
    let mut spec = minimal_sankey_spec();
    spec["marks"] = json!([{ "type": "referenceLine", "value": 50.0 }]);
    let err = ingest_value(&sankey_doc(spec)).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidJson);

    let mut stage_extra = minimal_sankey_spec();
    stage_extra["stages"][0]["extra"] = json!(true);
    let err = ingest_value(&sankey_doc(stage_extra)).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidJson);

    let mut node_extra = minimal_sankey_spec();
    node_extra["stages"][0]["nodes"][0]["extra"] = json!(true);
    let err = ingest_value(&sankey_doc(node_extra)).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidJson);

    let mut link_extra = minimal_sankey_spec();
    link_extra["links"][0]["extra"] = json!(true);
    let err = ingest_value(&sankey_doc(link_extra)).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidJson);
}

#[test]
fn sankey_pass1_scenario_7_rejects_cardinality_text_topology_and_value_violations() {
    let cases: Vec<(&str, Value, ErrorCode, &str)> = vec![
        (
            "fewer than 2 stages",
            json!({
                "type": "sankey",
                "stages": [{ "nodes": [{ "id": "a", "label": "A" }] }],
                "links": [{ "source": "a", "target": "b", "value": 10.0 }]
            }),
            ErrorCode::InvalidChart,
            "pages[0].root.spec.stages",
        ),
        (
            "empty stage nodes",
            json!({
                "type": "sankey",
                "stages": [
                    { "nodes": [{ "id": "a", "label": "A" }] },
                    { "nodes": [] }
                ],
                "links": [{ "source": "a", "target": "b", "value": 10.0 }]
            }),
            ErrorCode::InvalidChart,
            "pages[0].root.spec.stages[1].nodes",
        ),
        (
            "empty links",
            json!({
                "type": "sankey",
                "stages": [
                    { "nodes": [{ "id": "a", "label": "A" }] },
                    { "nodes": [{ "id": "b", "label": "B" }] }
                ],
                "links": []
            }),
            ErrorCode::InvalidChart,
            "pages[0].root.spec.links",
        ),
        (
            "blank stage label",
            json!({
                "type": "sankey",
                "stages": [
                    { "label": "   ", "nodes": [{ "id": "a", "label": "A" }] },
                    { "nodes": [{ "id": "b", "label": "B" }] }
                ],
                "links": [{ "source": "a", "target": "b", "value": 10.0 }]
            }),
            ErrorCode::InvalidValue,
            "pages[0].root.spec.stages[0].label",
        ),
        (
            "control char in stage label",
            json!({
                "type": "sankey",
                "stages": [
                    { "label": "Col\r1", "nodes": [{ "id": "a", "label": "A" }] },
                    { "nodes": [{ "id": "b", "label": "B" }] }
                ],
                "links": [{ "source": "a", "target": "b", "value": 10.0 }]
            }),
            ErrorCode::ControlCharacter,
            "pages[0].root.spec.stages[0].label",
        ),
        (
            "blank line in stage label",
            json!({
                "type": "sankey",
                "stages": [
                    { "label": "Col\n\n1", "nodes": [{ "id": "a", "label": "A" }] },
                    { "nodes": [{ "id": "b", "label": "B" }] }
                ],
                "links": [{ "source": "a", "target": "b", "value": 10.0 }]
            }),
            ErrorCode::InvalidValue,
            "pages[0].root.spec.stages[0].label",
        ),
        (
            "blank node id",
            json!({
                "type": "sankey",
                "stages": [
                    { "nodes": [{ "id": " ", "label": "A" }] },
                    { "nodes": [{ "id": "b", "label": "B" }] }
                ],
                "links": [{ "source": " ", "target": "b", "value": 10.0 }]
            }),
            ErrorCode::InvalidValue,
            "pages[0].root.spec.stages[0].nodes[0].id",
        ),
        (
            "control char in node id",
            json!({
                "type": "sankey",
                "stages": [
                    { "nodes": [{ "id": "a\t1", "label": "A" }] },
                    { "nodes": [{ "id": "b", "label": "B" }] }
                ],
                "links": [{ "source": "a\t1", "target": "b", "value": 10.0 }]
            }),
            ErrorCode::ControlCharacter,
            "pages[0].root.spec.stages[0].nodes[0].id",
        ),
        (
            "blank node label",
            json!({
                "type": "sankey",
                "stages": [
                    { "nodes": [{ "id": "a", "label": "" }] },
                    { "nodes": [{ "id": "b", "label": "B" }] }
                ],
                "links": [{ "source": "a", "target": "b", "value": 10.0 }]
            }),
            ErrorCode::InvalidValue,
            "pages[0].root.spec.stages[0].nodes[0].label",
        ),
        (
            "control char in node label",
            json!({
                "type": "sankey",
                "stages": [
                    { "nodes": [{ "id": "a", "label": "Alpha\u{0007}" }] },
                    { "nodes": [{ "id": "b", "label": "B" }] }
                ],
                "links": [{ "source": "a", "target": "b", "value": 10.0 }]
            }),
            ErrorCode::ControlCharacter,
            "pages[0].root.spec.stages[0].nodes[0].label",
        ),
        (
            "blank link source",
            json!({
                "type": "sankey",
                "stages": [
                    { "nodes": [{ "id": "a", "label": "A" }] },
                    { "nodes": [{ "id": "b", "label": "B" }] }
                ],
                "links": [{ "source": "", "target": "b", "value": 10.0 }]
            }),
            ErrorCode::InvalidValue,
            "pages[0].root.spec.links[0].source",
        ),
        (
            "control char in link target",
            json!({
                "type": "sankey",
                "stages": [
                    { "nodes": [{ "id": "a", "label": "A" }] },
                    { "nodes": [{ "id": "b", "label": "B" }] }
                ],
                "links": [{ "source": "a", "target": "b\n", "value": 10.0 }]
            }),
            ErrorCode::ControlCharacter,
            "pages[0].root.spec.links[0].target",
        ),
        (
            "duplicate node id across stages",
            json!({
                "type": "sankey",
                "stages": [
                    { "nodes": [{ "id": "dup", "label": "A" }] },
                    { "nodes": [{ "id": "dup", "label": "B" }] }
                ],
                "links": [{ "source": "dup", "target": "dup", "value": 10.0 }]
            }),
            ErrorCode::InvalidChart,
            "pages[0].root.spec.stages[1].nodes[0].id",
        ),
        (
            "duplicate node id within same stage",
            json!({
                "type": "sankey",
                "stages": [
                    { "nodes": [{ "id": "a", "label": "A1" }, { "id": "a", "label": "A2" }] },
                    { "nodes": [{ "id": "b", "label": "B" }] }
                ],
                "links": [{ "source": "a", "target": "b", "value": 10.0 }]
            }),
            ErrorCode::InvalidChart,
            "pages[0].root.spec.stages[0].nodes[1].id",
        ),
        (
            "unknown link source",
            json!({
                "type": "sankey",
                "stages": [
                    { "nodes": [{ "id": "a", "label": "A" }] },
                    { "nodes": [{ "id": "b", "label": "B" }] }
                ],
                "links": [{ "source": "missing", "target": "b", "value": 10.0 }]
            }),
            ErrorCode::InvalidChart,
            "pages[0].root.spec.links[0].source",
        ),
        (
            "unknown link target",
            json!({
                "type": "sankey",
                "stages": [
                    { "nodes": [{ "id": "a", "label": "A" }] },
                    { "nodes": [{ "id": "b", "label": "B" }] }
                ],
                "links": [{ "source": "a", "target": "missing", "value": 10.0 }]
            }),
            ErrorCode::InvalidChart,
            "pages[0].root.spec.links[0].target",
        ),
        (
            "self-loop link",
            json!({
                "type": "sankey",
                "stages": [
                    { "nodes": [{ "id": "a", "label": "A" }] },
                    { "nodes": [{ "id": "b", "label": "B" }] }
                ],
                "links": [{ "source": "a", "target": "a", "value": 10.0 }]
            }),
            ErrorCode::InvalidChart,
            "pages[0].root.spec.links[0]",
        ),
        (
            "same-stage link",
            json!({
                "type": "sankey",
                "stages": [
                    { "nodes": [{ "id": "a1", "label": "A1" }, { "id": "a2", "label": "A2" }] },
                    { "nodes": [{ "id": "b", "label": "B" }] }
                ],
                "links": [
                    { "source": "a1", "target": "b", "value": 10.0 },
                    { "source": "a1", "target": "a2", "value": 5.0 }
                ]
            }),
            ErrorCode::InvalidChart,
            "pages[0].root.spec.links[1]",
        ),
        (
            "backward link",
            json!({
                "type": "sankey",
                "stages": [
                    { "nodes": [{ "id": "a", "label": "A" }] },
                    { "nodes": [{ "id": "b", "label": "B" }] }
                ],
                "links": [
                    { "source": "a", "target": "b", "value": 10.0 },
                    { "source": "b", "target": "a", "value": 5.0 }
                ]
            }),
            ErrorCode::InvalidChart,
            "pages[0].root.spec.links[1]",
        ),
        (
            "duplicate (source, target) link",
            json!({
                "type": "sankey",
                "stages": [
                    { "nodes": [{ "id": "a", "label": "A" }] },
                    { "nodes": [{ "id": "b", "label": "B" }] }
                ],
                "links": [
                    { "source": "a", "target": "b", "value": 10.0 },
                    { "source": "a", "target": "b", "value": 20.0 }
                ]
            }),
            ErrorCode::InvalidChart,
            "pages[0].root.spec.links[1]",
        ),
        (
            "isolated node even with explicit value",
            json!({
                "type": "sankey",
                "stages": [
                    { "nodes": [{ "id": "a", "label": "A" }, { "id": "iso", "label": "Orphan", "value": 50.0 }] },
                    { "nodes": [{ "id": "b", "label": "B" }] }
                ],
                "links": [{ "source": "a", "target": "b", "value": 10.0 }]
            }),
            ErrorCode::InvalidChart,
            "pages[0].root.spec.stages[0].nodes[1]",
        ),
        (
            "zero link value",
            json!({
                "type": "sankey",
                "stages": [
                    { "nodes": [{ "id": "a", "label": "A" }] },
                    { "nodes": [{ "id": "b", "label": "B" }] }
                ],
                "links": [{ "source": "a", "target": "b", "value": 0.0 }]
            }),
            ErrorCode::InvalidChart,
            "pages[0].root.spec.links[0].value",
        ),
        (
            "negative link value",
            json!({
                "type": "sankey",
                "stages": [
                    { "nodes": [{ "id": "a", "label": "A" }] },
                    { "nodes": [{ "id": "b", "label": "B" }] }
                ],
                "links": [{ "source": "a", "target": "b", "value": -5.0 }]
            }),
            ErrorCode::InvalidChart,
            "pages[0].root.spec.links[0].value",
        ),
        (
            "zero explicit node value",
            json!({
                "type": "sankey",
                "stages": [
                    { "nodes": [{ "id": "a", "label": "A", "value": 0.0 }] },
                    { "nodes": [{ "id": "b", "label": "B" }] }
                ],
                "links": [{ "source": "a", "target": "b", "value": 10.0 }]
            }),
            ErrorCode::InvalidChart,
            "pages[0].root.spec.stages[0].nodes[0].value",
        ),
        (
            "explicit node value below max(sum_in, sum_out)",
            json!({
                "type": "sankey",
                "stages": [
                    { "nodes": [{ "id": "a", "label": "A", "value": 9.5 }] },
                    { "nodes": [{ "id": "b", "label": "B" }] }
                ],
                "links": [{ "source": "a", "target": "b", "value": 10.0 }]
            }),
            ErrorCode::InvalidChart,
            "pages[0].root.spec.stages[0].nodes[0].value",
        ),
        (
            "link sum overflow on source node",
            json!({
                "type": "sankey",
                "stages": [
                    { "nodes": [{ "id": "a", "label": "A" }] },
                    { "nodes": [{ "id": "b", "label": "B" }, { "id": "c", "label": "C" }] }
                ],
                "links": [
                    { "source": "a", "target": "b", "value": 1.0e308 },
                    { "source": "a", "target": "c", "value": 1.0e308 }
                ]
            }),
            ErrorCode::InvalidChart,
            "pages[0].root.spec.links[1].value",
        ),
        (
            "stage sum overflow",
            json!({
                "type": "sankey",
                "stages": [
                    { "nodes": [{ "id": "a1", "label": "A1" }, { "id": "a2", "label": "A2" }] },
                    { "nodes": [{ "id": "b1", "label": "B1" }, { "id": "b2", "label": "B2" }] }
                ],
                "links": [
                    { "source": "a1", "target": "b1", "value": 1.0e308 },
                    { "source": "a2", "target": "b2", "value": 1.0e308 }
                ]
            }),
            ErrorCode::InvalidChart,
            "pages[0].root.spec.stages[0].nodes[1]",
        ),
        (
            "total inflow overflow across stages",
            json!({
                "type": "sankey",
                "stages": [
                    { "nodes": [{ "id": "a", "label": "A", "value": 1.0e308 }] },
                    { "nodes": [{ "id": "b", "label": "B", "value": 1.0e308 }] },
                    { "nodes": [{ "id": "c", "label": "C" }] }
                ],
                "links": [
                    { "source": "a", "target": "c", "value": 1.0 },
                    { "source": "b", "target": "c", "value": 1.0 }
                ]
            }),
            ErrorCode::InvalidChart,
            "pages[0].root.spec.stages[1].nodes[0]",
        ),
        (
            "node share underflow to 0",
            json!({
                "type": "sankey",
                "stages": [
                    { "nodes": [{ "id": "big", "label": "Big" }, { "id": "tiny", "label": "Tiny" }] },
                    { "nodes": [{ "id": "b", "label": "B" }, { "id": "c", "label": "C" }] }
                ],
                "links": [
                    { "source": "big", "target": "b", "value": 1.0e200 },
                    { "source": "tiny", "target": "c", "value": 1.0e-200 }
                ]
            }),
            ErrorCode::InvalidChart,
            "pages[0].root.spec.stages[0].nodes[1]",
        ),
        (
            "link ratio underflow against max stage sum",
            json!({
                "type": "sankey",
                "stages": [
                    { "nodes": [{ "id": "a", "label": "A", "value": 1.0e200 }] },
                    { "nodes": [{ "id": "b", "label": "B", "value": 1.0e100 }] }
                ],
                "links": [
                    { "source": "a", "target": "b", "value": 1.0e-200 }
                ]
            }),
            ErrorCode::InvalidChart,
            "pages[0].root.spec.links[0].value",
        ),
        (
            "fillOpacity above 1.0",
            json!({
                "type": "sankey",
                "stages": [
                    { "nodes": [{ "id": "a", "label": "A" }] },
                    { "nodes": [{ "id": "b", "label": "B" }] }
                ],
                "links": [{ "source": "a", "target": "b", "value": 10.0 }],
                "fillOpacity": 1.2
            }),
            ErrorCode::InvalidValue,
            "pages[0].root.spec.fillOpacity",
        ),
        (
            "fillOpacity below 0.0",
            json!({
                "type": "sankey",
                "stages": [
                    { "nodes": [{ "id": "a", "label": "A" }] },
                    { "nodes": [{ "id": "b", "label": "B" }] }
                ],
                "links": [{ "source": "a", "target": "b", "value": 10.0 }],
                "fillOpacity": -0.1
            }),
            ErrorCode::InvalidValue,
            "pages[0].root.spec.fillOpacity",
        ),
        (
            "invalid valueFmt even when nodeLabels is none",
            json!({
                "type": "sankey",
                "stages": [
                    { "nodes": [{ "id": "a", "label": "A" }] },
                    { "nodes": [{ "id": "b", "label": "B" }] }
                ],
                "links": [{ "source": "a", "target": "b", "value": 10.0 }],
                "nodeLabels": "none",
                "valueFmt": "{bad}"
            }),
            ErrorCode::InvalidChart,
            "pages[0].root.spec.valueFmt",
        ),
        (
            "control char in percentFmt even when nodeLabels is none",
            json!({
                "type": "sankey",
                "stages": [
                    { "nodes": [{ "id": "a", "label": "A" }] },
                    { "nodes": [{ "id": "b", "label": "B" }] }
                ],
                "links": [{ "source": "a", "target": "b", "value": 10.0 }],
                "nodeLabels": "none",
                "percentFmt": "{:.0%}\n"
            }),
            ErrorCode::ControlCharacter,
            "pages[0].root.spec.percentFmt",
        ),
        (
            "valueFmt percentage overflow on large node value even when nodeLabels is none",
            json!({
                "type": "sankey",
                "stages": [
                    { "nodes": [{ "id": "a", "label": "A" }] },
                    { "nodes": [{ "id": "b", "label": "B" }] }
                ],
                "links": [{ "source": "a", "target": "b", "value": 1.0e307 }],
                "nodeLabels": "none",
                "valueFmt": "{:.0%}"
            }),
            ErrorCode::InvalidChart,
            "pages[0].root.spec.stages[0].nodes[0]",
        ),
        (
            "invalid percentFmt precision even when nodeLabels is name",
            json!({
                "type": "sankey",
                "stages": [
                    { "nodes": [{ "id": "a", "label": "A" }] },
                    { "nodes": [{ "id": "b", "label": "B" }] }
                ],
                "links": [{ "source": "a", "target": "b", "value": 10.0 }],
                "nodeLabels": "name",
                "percentFmt": "{:.101%}"
            }),
            ErrorCode::InvalidChart,
            "pages[0].root.spec.percentFmt",
        ),
        (
            "unknown color token on node",
            json!({
                "type": "sankey",
                "stages": [
                    { "nodes": [{ "id": "a", "label": "A", "color": "nopeToken" }] },
                    { "nodes": [{ "id": "b", "label": "B" }] }
                ],
                "links": [{ "source": "a", "target": "b", "value": 10.0 }]
            }),
            ErrorCode::UnknownColorToken,
            "pages[0].root.spec.stages[0].nodes[0].color",
        ),
        (
            "unknown color token on link",
            json!({
                "type": "sankey",
                "stages": [
                    { "nodes": [{ "id": "a", "label": "A" }] },
                    { "nodes": [{ "id": "b", "label": "B" }] }
                ],
                "links": [{ "source": "a", "target": "b", "value": 10.0, "color": "nopeLink" }]
            }),
            ErrorCode::UnknownColorToken,
            "pages[0].root.spec.links[0].color",
        ),
        (
            "malformed hex color on link",
            json!({
                "type": "sankey",
                "stages": [
                    { "nodes": [{ "id": "a", "label": "A" }] },
                    { "nodes": [{ "id": "b", "label": "B" }] }
                ],
                "links": [{ "source": "a", "target": "b", "value": 10.0, "color": "#12345" }]
            }),
            ErrorCode::InvalidColor,
            "pages[0].root.spec.links[0].color",
        ),
    ];

    for (name, spec, expected_code, expected_path) in cases {
        let err = ingest_value(&sankey_doc(spec))
            .expect_err(&format!("case `{name}` must fail Pass 1 ingest"));
        assert_eq!(err.code(), expected_code, "case `{name}` wrong error code");
        assert_eq!(
            err.ast_path(),
            Some(expected_path),
            "case `{name}` wrong astPath"
        );
    }
}
