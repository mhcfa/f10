//! Core unit tests for `CompiledDocument::targets()` covering Scenarios 1, 5, 6, and 7.

use std::num::NonZeroU32;

use serde_json::{Value, json};

use super::{default_latin_fonts, standard_themes};
use crate::charts::ChartTarget;
use crate::compiler::compile;
#[cfg(feature = "svg")]
use crate::compiler::compiled::SvgElementKind;
use crate::compiler::compiled::{
    ChartMarkKind, DiagramConnectorTargetInfo, TargetImageFormat, TargetNodeDetail, TargetNodeKind,
};
use crate::diagnostic::DiagnosticCode;
use crate::geometry::Pt;
use crate::images::ImageAssets;
use crate::spec::TableRowKind;
#[cfg(feature = "svg")]
use crate::test_support::image_fixtures::encode_base64;
use crate::test_support::image_fixtures::make_png_rgb;

fn themes_with_chart() -> Value {
    let mut themes = standard_themes();
    themes["light"]["chart"] = json!({
        "fontRole": "sans",
        "series": ["accent", "#10b981", "#f59e0b"],
        "actualColor": "accent",
        "forecastColor": "#93c5fd",
        "positiveColor": "#166534",
        "negativeColor": "#991b1b",
        "mutedBarColor": "#a1a1a1",
        "axisColor": "border",
        "gridColor": "#e2e8f0",
        "labelColor": "ink",
        "mutedLabelColor": "muted",
        "forecastZoneFill": "#f1f5f9b4",
        "legendCardFill": "#ffffffeb",
        "legendCardBorder": "border",
        "calloutFill": "bg",
        "referenceLineColor": "muted",
        "markerHaloColor": "bg",
        "compactThresholds": { "narrowWidth": 300.0, "shortHeight": 190.0 },
        "minPlotSize": { "width": 80.0, "height": 50.0 },
        "typography": {
            "regular": { "tickSize": 8.5, "axisLabelSize": 9.0, "valueSize": 8.5, "legendSize": 8.5 },
            "compact": { "tickSize": 7.0, "axisLabelSize": 7.5, "valueSize": 7.0, "legendSize": 7.0 }
        }
    });
    themes
}

fn item(node: Value) -> Value {
    json!({ "node": node })
}

fn text_node(text: &str) -> Value {
    json!({
        "type": "text",
        "textStyle": "body",
        "runs": [{ "type": "text", "text": text }]
    })
}

fn named_text_node(id: &str, text: &str) -> Value {
    json!({
        "type": "text",
        "id": id,
        "textStyle": "body",
        "runs": [{ "type": "text", "text": text }]
    })
}

fn compile_doc(doc_json: &Value, images: &ImageAssets) -> crate::CompiledDocument {
    let fonts = default_latin_fonts();
    compile(&doc_json.to_string(), &fonts, images).expect("document must compile")
}

#[test]
fn scenario_1_targets_covers_all_12_node_kinds_connector_labels_and_cross_page_id_reuse() {
    let mut images = ImageAssets::new();
    images.insert("logo", make_png_rgb(16, 16));

    let top_row = json!({
        "type": "row",
        "id": "top-row",
        "gap": 8.0,
        "children": [
            item(json!({
                "type": "box",
                "id": "hero-box",
                "label": "Hero Box",
                "width": 120.0,
                "height": 30.0,
                "child": named_text_node("hero-text", "Title")
            })),
            item(json!({
                "type": "box",
                "width": 16.0,
                "height": 16.0,
                "child": {
                    "type": "image",
                    "id": "hero-img",
                    "key": "logo",
                    "fit": "contain"
                }
            }))
        ]
    });
    let layout_grid = json!({
        "type": "grid",
        "id": "layout-grid",
        "columns": [{ "type": "fr", "weight": 1.0 }],
        "rows": [{ "type": "pt", "value": 36.0 }],
        "children": [
            {
                "col": 0,
                "row": 0,
                "node": {
                    "type": "layer",
                    "id": "badge-layer",
                    "children": [
                        {
                            "node": {
                                "type": "list",
                                "id": "bullet-list",
                                "textStyle": "body",
                                "marker": { "type": "disc", "size": 3.0 },
                                "indent": 12.0,
                                "subIndent": 12.0,
                                "items": [{ "runs": [{ "type": "text", "text": "Item A" }] }]
                            }
                        }
                    ]
                }
            }
        ]
    });
    let fin_table = json!({
        "type": "table",
        "id": "fin-table",
        "tableStyle": "financial",
        "columns": [{ "width": { "type": "fr", "weight": 1.0 } }],
        "headers": [{ "cells": [{ "runs": [{ "type": "text", "text": "Metric" }] }] }],
        "rows": [{ "cells": [{ "runs": [{ "type": "text", "text": "Rev" }] }] }]
    });
    let rev_chart = json!({
        "type": "box",
        "height": 180.0,
        "child": {
            "type": "chart",
            "id": "rev-chart",
            "spec": {
                "type": "timelineBars",
                "categories": ["FY24", "FY25"],
                "values": [100.0, 120.0]
            }
        }
    });
    let flow_diag = json!({
        "type": "diagram",
        "id": "flow-diag",
        "child": {
            "type": "row",
            "gap": 40.0,
            "children": [
                item(json!({
                    "type": "box",
                    "anchor": "a",
                    "width": 60.0,
                    "height": 24.0,
                    "child": text_node("A")
                })),
                item(json!({
                    "type": "box",
                    "anchor": "b",
                    "width": 60.0,
                    "height": 24.0,
                    "child": text_node("B")
                }))
            ]
        },
        "connectors": [
            {
                "type": "edge",
                "from": { "anchor": "a", "side": "right" },
                "to": { "anchor": "b", "side": "left" },
                "stroke": { "weight": 1.0, "color": "ink" },
                "labels": [
                    {
                        "node": named_text_node("conn-lbl", "flow")
                    }
                ]
            }
        ]
    });
    let spec = json!({
        "defaultPageSize": { "width": 612.0, "height": 792.0 },
        "defaultTheme": "light",
        "themes": themes_with_chart(),
        "pages": [
            {
                "type": "page",
                "id": "p1",
                "root": {
                    "type": "stack",
                    "id": "root-stack",
                    "label": "Main Stack",
                    "gap": 6.0,
                    "children": [
                        item(top_row),
                        item(json!({
                            "type": "rule",
                            "id": "divider",
                            "direction": "horizontal",
                            "weight": 1.0,
                            "color": "border"
                        })),
                        item(layout_grid),
                        item(fin_table),
                        item(rev_chart),
                        item(flow_diag)
                    ]
                }
            },
            {
                "type": "page",
                "id": "p2",
                "root": {
                    "type": "text",
                    "id": "hero-text",
                    "label": "Page 2 Reused ID",
                    "textStyle": "body",
                    "runs": [{ "type": "text", "text": "Second page" }]
                }
            }
        ]
    });

    let doc = compile_doc(&spec, &images);
    assert!(!doc.has_errors(), "{:?}", doc.diagnostics());

    let targets = doc.targets();
    assert_eq!(targets.pages.len(), doc.summary().page_count);
    assert_eq!(targets.pages[0].page, NonZeroU32::new(1).unwrap());
    assert_eq!(targets.pages[0].page_id.as_deref(), Some("p1"));
    assert_eq!(targets.pages[1].page, NonZeroU32::new(2).unwrap());
    assert_eq!(targets.pages[1].page_id.as_deref(), Some("p2"));

    // Page 1 must list all 12 node kinds + connector-label node in exact AST pre-order.
    let p1_ids_and_kinds: Vec<(&str, TargetNodeKind)> = targets.pages[0]
        .nodes
        .iter()
        .map(|n| (n.id.as_str(), n.kind))
        .collect();
    assert_eq!(
        p1_ids_and_kinds,
        vec![
            ("root-stack", TargetNodeKind::Stack),
            ("top-row", TargetNodeKind::Row),
            ("hero-box", TargetNodeKind::Box),
            ("hero-text", TargetNodeKind::Text),
            ("hero-img", TargetNodeKind::Image),
            ("divider", TargetNodeKind::Rule),
            ("layout-grid", TargetNodeKind::Grid),
            ("badge-layer", TargetNodeKind::Layer),
            ("bullet-list", TargetNodeKind::List),
            ("fin-table", TargetNodeKind::Table),
            ("rev-chart", TargetNodeKind::Chart),
            ("flow-diag", TargetNodeKind::Diagram),
            ("conn-lbl", TargetNodeKind::Text),
        ]
    );
    assert_eq!(targets.pages[0].nodes[0].ast_path, "pages[0].root");
    assert_eq!(
        targets.pages[0].nodes[0].label.as_deref(),
        Some("Main Stack")
    );
    assert!(targets.pages[0].nodes[2].rect.width().get() > 0.0);
    assert_eq!(
        targets.pages[0].nodes[12].ast_path,
        "pages[0].root.children[5].node.connectors[0].labels[0].node"
    );

    // Page 2 cleanly reuses `hero-text`.
    assert_eq!(targets.pages[1].nodes.len(), 1);
    assert_eq!(targets.pages[1].nodes[0].id, "hero-text");
    assert_eq!(targets.pages[1].nodes[0].kind, TargetNodeKind::Text);
    assert_eq!(targets.pages[1].nodes[0].ast_path, "pages[1].root");
    assert_eq!(
        targets.pages[1].nodes[0].label.as_deref(),
        Some("Page 2 Reused ID")
    );
    assert!(targets.pages[1].nodes[0].detail.is_none());
}

#[test]
fn scenario_5_targets_symmetric_container_aggregation_and_declaration_order_stability() {
    let images = ImageAssets::new();
    let gb_chart = json!({
        "type": "box",
        "height": 150.0,
        "child": {
            "type": "chart",
            "id": "gb-zero-series",
            "spec": {
                "type": "groupedBars",
                "categories": ["Q1", "Q2"],
                "series": [
                    { "name": "Active", "values": [30.0, 50.0] },
                    { "name": "ZeroSeries", "values": [0.0, 0.0] }
                ],
                "showValues": true,
                "marks": [
                    { "type": "band", "span": { "type": "value", "start": 10.0, "end": 20.0 }, "label": "Zone" },
                    { "type": "growthArrow", "startIndex": 0, "endIndex": 1, "startValue": 30.0, "endValue": 50.0, "label": "+67%" },
                    { "type": "referenceLine", "value": 40.0, "label": "Goal" },
                    { "type": "callout", "categoryIndex": 1, "value": 50.0, "text": "Peak" }
                ]
            }
        }
    });
    let stb_chart = json!({
        "type": "box",
        "height": 150.0,
        "child": {
            "type": "chart",
            "id": "stb-zero-cat",
            "spec": {
                "type": "stackedTimelineBars",
                "categories": ["FY24", "ZeroCat"],
                "series": [
                    { "name": "Core", "values": [40.0, 0.0] },
                    { "name": "Cloud", "values": [30.0, 0.0] }
                ],
                "showTotals": true,
                "segmentLabels": "fit"
            }
        }
    });
    let gtm_chart = json!({
        "type": "box",
        "height": 150.0,
        "child": {
            "type": "chart",
            "id": "gtm-sorted",
            "spec": {
                "type": "groupedTreemap",
                "sort": "descending",
                "tileLabels": "name",
                "groupLabels": "name",
                "groups": [
                    { "label": "Small", "items": [{ "label": "S0", "value": 10.0 }] },
                    { "label": "Big", "items": [{ "label": "B0", "value": 20.0 }, { "label": "B1", "value": 80.0 }] }
                ]
            }
        }
    });
    let sankey_chart = json!({
        "type": "box",
        "height": 150.0,
        "child": {
            "type": "chart",
            "id": "sankey-flow",
            "spec": {
                "type": "sankey",
                "stages": [
                    { "label": "In", "nodes": [{ "id": "n0", "label": "Rev" }] },
                    { "label": "Out", "nodes": [{ "id": "n1", "label": "Profit" }] }
                ],
                "links": [{ "source": "n0", "target": "n1", "value": 100.0 }]
            }
        }
    });
    let bubble_chart = json!({
        "type": "box",
        "height": 150.0,
        "child": {
            "type": "chart",
            "id": "bubble-mixed",
            "spec": {
                "type": "bubble",
                "series": [
                    {
                        "name": "Labeled",
                        "points": [
                            { "x": 20.0, "y": 30.0, "size": 10.0 },
                            { "x": 80.0, "y": 70.0, "size": 100.0, "label": "Big" }
                        ]
                    },
                    {
                        "name": "Unlabeled",
                        "points": [{ "x": 50.0, "y": 50.0, "size": 40.0 }]
                    }
                ]
            }
        }
    });
    let donut_chart = json!({
        "type": "box",
        "height": 120.0,
        "child": {
            "type": "chart",
            "id": "donut-center",
            "spec": {
                "type": "donut",
                "slices": [
                    { "label": "A", "value": 60.0 },
                    { "label": "B", "value": 40.0 }
                ],
                "centerValue": "$100M",
                "centerLabel": "Total"
            }
        }
    });
    let spec = json!({
        "defaultPageSize": { "width": 612.0, "height": 950.0 },
        "defaultTheme": "light",
        "themes": themes_with_chart(),
        "pages": [
            {
                "type": "page",
                "root": {
                    "type": "stack",
                    "gap": 8.0,
                    "children": [
                        item(gb_chart),
                        item(stb_chart),
                        item(gtm_chart),
                        item(sankey_chart),
                        item(bubble_chart),
                        item(donut_chart)
                    ]
                }
            }
        ]
    });

    let doc = compile_doc(&spec, &images);
    let targets = doc.targets();
    let find_chart = |id: &str| match &targets.pages[0]
        .nodes
        .iter()
        .find(|n| n.id == id)
        .unwrap()
        .detail
    {
        Some(TargetNodeDetail::Chart(ct)) => ct,
        other => panic!("expected ChartTargets for `{id}`, got {other:?}"),
    };

    // 1. groupedBars: ZeroSeries container aggregates has_shape=false, has_label=true;
    //    interleaved marks preserve exact authored order & kind.
    let gb = find_chart("gb-zero-series");
    assert_eq!(gb.preset, "groupedBars");
    assert_eq!(gb.categories, vec!["Q1", "Q2"]);
    assert_eq!(gb.series, vec!["Active", "ZeroSeries"]);
    assert_eq!(gb.sankey_stages, None);
    assert_eq!(
        gb.marks
            .iter()
            .map(|m| (m.mark_index, m.kind, m.label.as_deref()))
            .collect::<Vec<_>>(),
        vec![
            (0, ChartMarkKind::Band, Some("Zone")),
            (1, ChartMarkKind::GrowthArrow, Some("+67%")),
            (2, ChartMarkKind::ReferenceLine, Some("Goal")),
            (3, ChartMarkKind::Callout, Some("Peak")),
        ]
    );
    let s0 = gb
        .targets
        .iter()
        .find(|e| e.target == ChartTarget::Series { series_index: 0 })
        .unwrap();
    assert!(s0.has_shape && s0.has_label);
    let s1 = gb
        .targets
        .iter()
        .find(|e| e.target == ChartTarget::Series { series_index: 1 })
        .unwrap();
    assert!(!s1.has_shape && s1.has_label);
    let tail_marks: Vec<&ChartTarget> = gb.targets[gb.targets.len() - 4..]
        .iter()
        .map(|e| &e.target)
        .collect();
    assert_eq!(
        tail_marks,
        vec![
            &ChartTarget::Mark { mark_index: 0 },
            &ChartTarget::Mark { mark_index: 1 },
            &ChartTarget::Mark { mark_index: 2 },
            &ChartTarget::Mark { mark_index: 3 },
        ]
    );

    // 2. stackedTimelineBars: ZeroCat StackCategory has has_shape=false, has_label=true (total "0").
    let stb = find_chart("stb-zero-cat");
    let cat0 = stb
        .targets
        .iter()
        .find(|e| e.target == ChartTarget::StackCategory { category_index: 0 })
        .unwrap();
    assert!(cat0.has_shape && cat0.has_label);
    let cat1 = stb
        .targets
        .iter()
        .find(|e| e.target == ChartTarget::StackCategory { category_index: 1 })
        .unwrap();
    assert!(!cat1.has_shape && cat1.has_label);

    // 3. groupedTreemap: declaration-order targets preserved despite sort="descending".
    let gtm = find_chart("gtm-sorted");
    assert_eq!(gtm.series, vec!["Small", "Big"]);
    let gtm_targets: Vec<&ChartTarget> = gtm.targets.iter().map(|e| &e.target).collect();
    assert_eq!(
        gtm_targets,
        vec![
            &ChartTarget::TreemapGroup { group_index: 0 },
            &ChartTarget::TreemapGroup { group_index: 1 },
            &ChartTarget::Tile {
                group_index: Some(0),
                item_index: 0
            },
            &ChartTarget::Tile {
                group_index: Some(1),
                item_index: 0
            },
            &ChartTarget::Tile {
                group_index: Some(1),
                item_index: 1
            },
        ]
    );
    assert!(gtm.targets[0].has_shape && gtm.targets[0].has_label);
    assert!(gtm.targets[1].has_shape && gtm.targets[1].has_label);

    // 4. sankey: sankey_stages populated and SankeyStage aggregates member nodes.
    let sk = find_chart("sankey-flow");
    let stages = sk.sankey_stages.as_ref().expect("expected sankey_stages");
    assert_eq!(stages.len(), 2);
    assert_eq!(stages[0].node_ids, vec!["n0"]);
    assert_eq!(stages[1].node_ids, vec!["n1"]);
    let st0 = sk
        .targets
        .iter()
        .find(|e| e.target == ChartTarget::SankeyStage { stage_index: 0 })
        .unwrap();
    assert!(st0.has_shape && st0.has_label);

    // 5. bubble: Series(0) aggregates has_label=true from XyPoint(0, 1); Series(1) has_label=false.
    let bub = find_chart("bubble-mixed");
    let bub_s0 = bub
        .targets
        .iter()
        .find(|e| e.target == ChartTarget::Series { series_index: 0 })
        .unwrap();
    assert!(bub_s0.has_shape && bub_s0.has_label);
    let bub_s1 = bub
        .targets
        .iter()
        .find(|e| e.target == ChartTarget::Series { series_index: 1 })
        .unwrap();
    assert!(bub_s1.has_shape && !bub_s1.has_label);
    let pt01 = bub
        .targets
        .iter()
        .find(|e| {
            e.target
                == ChartTarget::XyPoint {
                    series_index: 0,
                    point_index: 1,
                }
        })
        .unwrap();
    assert_eq!(pt01.label.as_deref(), Some("Big"));
    assert!(pt01.has_shape && pt01.has_label);

    // 6. donut with centerValue & centerLabel exposes DonutCenter with center_label priority.
    let donut = find_chart("donut-center");
    let center = donut
        .targets
        .iter()
        .find(|e| e.target == ChartTarget::DonutCenter {})
        .expect("expected DonutCenter entry");
    assert_eq!(center.label.as_deref(), Some("Total"));
    assert!(!center.has_shape && center.has_label);
}

#[test]
fn scenario_6_targets_reports_zero_height_label_only_bar_and_error_recovered_charts() {
    let images = ImageAssets::new();
    let spec = json!({
        "defaultPageSize": { "width": 612.0, "height": 792.0 },
        "defaultTheme": "light",
        "themes": themes_with_chart(),
        "pages": [
            {
                "type": "page",
                "root": {
                    "type": "stack",
                    "gap": 10.0,
                    "children": [
                        item(json!({
                            "type": "box",
                            "height": 200.0,
                            "child": {
                                "type": "chart",
                                "id": "zero-bar-chart",
                                "spec": {
                                    "type": "timelineBars",
                                    "categories": ["FY24", "FY25", "FY26"],
                                    "values": [100.0, 0.0, 140.0],
                                    "showValues": true
                                }
                            }
                        })),
                        item(json!({
                            "type": "box",
                            "width": 40.0,
                            "height": 30.0,
                            "child": {
                                "type": "chart",
                                "id": "too-small-chart",
                                "spec": {
                                    "type": "timelineBars",
                                    "categories": ["A", "B"],
                                    "values": [10.0, 20.0],
                                    "showValues": true
                                }
                            }
                        })),
                        item(json!({
                            "type": "chart",
                            "id": "unbounded-chart",
                            "spec": {
                                "type": "horizontalBars",
                                "categories": ["X", "Y"],
                                "values": [5.0, 15.0],
                                "showValues": true
                            }
                        }))
                    ]
                }
            }
        ]
    });

    let doc = compile_doc(&spec, &images);
    assert!(doc.has_errors());
    assert!(
        doc.diagnostics()
            .iter()
            .any(|d| d.code == DiagnosticCode::ChartTooSmall)
    );
    assert!(
        doc.diagnostics()
            .iter()
            .any(|d| d.code == DiagnosticCode::UnboundedSize)
    );

    // targets() succeeds unconditionally despite Pass 3 errors.
    let targets = doc.targets();
    let find_chart = |id: &str| match &targets.pages[0]
        .nodes
        .iter()
        .find(|n| n.id == id)
        .unwrap()
        .detail
    {
        Some(TargetNodeDetail::Chart(ct)) => ct,
        other => panic!("expected ChartTargets for `{id}`, got {other:?}"),
    };

    let zb = find_chart("zero-bar-chart");
    assert_eq!(zb.targets.len(), 3);
    assert!(zb.targets[0].has_shape && zb.targets[0].has_label);
    assert!(
        !zb.targets[1].has_shape && zb.targets[1].has_label,
        "0-value bar with showValues: true must report has_shape=false, has_label=true"
    );
    assert!(zb.targets[2].has_shape && zb.targets[2].has_label);

    for failed_id in ["too-small-chart", "unbounded-chart"] {
        let failed = find_chart(failed_id);
        assert_eq!(failed.targets.len(), 2);
        for entry in &failed.targets {
            assert!(
                !entry.has_shape && !entry.has_label,
                "failed chart `{failed_id}` target {:?} must report has_shape=false, has_label=false",
                entry.target
            );
        }
    }
}

#[test]
fn scenario_7_targets_composite_table_list_and_diagram_inventories_and_json_contract() {
    let images = ImageAssets::new();
    let pl_table = json!({
        "type": "table",
        "id": "pl-table",
        "tableStyle": "financial",
        "columns": [
            { "width": { "type": "fr", "weight": 2.0 } },
            { "width": { "type": "fr", "weight": 1.0 } },
            { "width": { "type": "fr", "weight": 1.0 } }
        ],
        "headers": [
            {
                "cells": [
                    { "runs": [{ "type": "text", "text": "  Metric  " }] },
                    { "colSpan": 2, "runs": [{ "type": "text", "text": "FY25\u{2013}26" }] }
                ]
            },
            {
                "cells": [
                    { "runs": [{ "type": "text", "text": "" }] },
                    { "runs": [{ "type": "text", "text": "FY25" }] },
                    { "runs": [{ "type": "text", "text": "FY26" }] }
                ]
            }
        ],
        "rows": [
            {
                "kind": "section",
                "cells": [
                    { "colSpan": 3, "runs": [{ "type": "text", "text": "Operating\nLines" }] }
                ]
            },
            {
                "kind": "data",
                "cells": [
                    { "runs": [{ "type": "text", "text": "Revenue\n($M)" }] },
                    { "runs": [{ "type": "text", "text": "100" }] },
                    { "runs": [{ "type": "text", "text": "120" }] }
                ]
            },
            {
                "kind": "subtotal",
                "cells": [
                    { "runs": [{ "type": "text", "text": "Gross\nProfit" }] },
                    { "runs": [{ "type": "text", "text": "60" }] },
                    { "runs": [{ "type": "text", "text": "75" }] }
                ]
            },
            {
                "kind": "total",
                "cells": [
                    { "runs": [{ "type": "text", "text": "Net Income" }] },
                    { "runs": [{ "type": "text", "text": "20" }] },
                    { "runs": [{ "type": "text", "text": "28" }] }
                ]
            }
        ]
    });
    let key_points = json!({
        "type": "list",
        "id": "key-points",
        "textStyle": "body",
        "marker": { "type": "disc", "size": 3.0 },
        "indent": 12.0,
        "subIndent": 12.0,
        "items": [
            {
                "runs": [{ "type": "text", "text": "First\nline" }],
                "children": [
                    { "runs": [{ "type": "text", "text": "Sub\npoint" }] }
                ]
            },
            {
                "runs": [{ "type": "text", "text": "  Second point  " }]
            }
        ]
    });
    let org_diagram = json!({
        "type": "diagram",
        "id": "org-diagram",
        "child": {
            "type": "stack",
            "gap": 30.0,
            "children": [
                item(json!({
                    "type": "box",
                    "anchor": "src",
                    "width": 80.0,
                    "height": 24.0,
                    "child": text_node("Src")
                })),
                item(json!({
                    "type": "row",
                    "gap": 24.0,
                    "children": [
                        item(json!({
                            "type": "box",
                            "anchor": "dst1",
                            "width": 80.0,
                            "height": 24.0,
                            "child": text_node("Dst1")
                        })),
                        item(json!({
                            "type": "box",
                            "anchor": "dst2",
                            "width": 80.0,
                            "height": 24.0,
                            "child": text_node("Dst2")
                        }))
                    ]
                }))
            ]
        },
        "connectors": [
            {
                "type": "edge",
                "from": { "anchor": "src", "side": "bottom" },
                "to": { "anchor": "dst1", "side": "top" },
                "stroke": { "weight": 1.0, "color": "ink" },
                "labels": [
                    {
                        "node": named_text_node("edge-lbl", "Direct")
                    }
                ]
            },
            {
                "type": "bus",
                "from": { "anchor": "src", "side": "bottom" },
                "stroke": { "weight": 1.0, "color": "ink" },
                "labels": [
                    {
                        "node": text_node("Trunk")
                    }
                ],
                "branches": [
                    {
                        "to": { "anchor": "dst1", "side": "top" },
                        "labels": [
                            {
                                "node": named_text_node("branch-0-lbl", "B0")
                            }
                        ]
                    },
                    {
                        "to": { "anchor": "dst2", "side": "top" }
                    }
                ]
            }
        ]
    });
    let spec = json!({
        "defaultPageSize": { "width": 612.0, "height": 792.0 },
        "defaultTheme": "light",
        "themes": themes_with_chart(),
        "pages": [
            {
                "type": "page",
                "root": {
                    "type": "stack",
                    "gap": 12.0,
                    "children": [
                        item(pl_table),
                        item(key_points),
                        item(org_diagram)
                    ]
                }
            }
        ]
    });

    let doc = compile_doc(&spec, &images);
    assert!(!doc.has_errors(), "{:?}", doc.diagnostics());
    let targets = doc.targets();

    // 1. TableTargets
    let Some(TargetNodeDetail::Table(tbl)) = &targets.pages[0]
        .nodes
        .iter()
        .find(|n| n.id == "pl-table")
        .unwrap()
        .detail
    else {
        panic!("expected TableTargets");
    };
    assert_eq!(tbl.header_rows.len(), 2);
    assert_eq!(
        tbl.header_rows[0].first_cell_text.as_deref(),
        Some("Metric")
    );
    assert_eq!(tbl.header_rows[1].first_cell_text, None);
    assert_eq!(
        tbl.columns
            .iter()
            .map(|c| c.header_text.as_deref())
            .collect::<Vec<_>>(),
        vec![Some("Metric"), Some("FY25"), Some("FY26")]
    );
    assert_eq!(
        tbl.body_rows
            .iter()
            .map(|r| (r.index, r.kind, r.first_cell_text.as_deref()))
            .collect::<Vec<_>>(),
        vec![
            (0, TableRowKind::Section, Some("Operating Lines")),
            (1, TableRowKind::Data, Some("Revenue ($M)")),
            (2, TableRowKind::Subtotal, Some("Gross Profit")),
            (3, TableRowKind::Total, Some("Net Income")),
        ]
    );

    // 2. ListTargets (DFS pre-order with depth & normalized text)
    let Some(TargetNodeDetail::List(lst)) = &targets.pages[0]
        .nodes
        .iter()
        .find(|n| n.id == "key-points")
        .unwrap()
        .detail
    else {
        panic!("expected ListTargets");
    };
    assert_eq!(
        lst.items
            .iter()
            .map(|i| (i.index, i.depth, i.text.as_str()))
            .collect::<Vec<_>>(),
        vec![
            (0, 0, "First line"),
            (1, 1, "Sub point"),
            (2, 0, "Second point"),
        ]
    );

    // 3. DiagramTargets (edge + bus + label elementIds)
    let Some(TargetNodeDetail::Diagram(diag)) = &targets.pages[0]
        .nodes
        .iter()
        .find(|n| n.id == "org-diagram")
        .unwrap()
        .detail
    else {
        panic!("expected DiagramTargets");
    };
    assert_eq!(diag.connectors.len(), 2);
    match &diag.connectors[0] {
        DiagramConnectorTargetInfo::Edge {
            index,
            from_anchor,
            to_anchor,
            labels,
        } => {
            assert_eq!(*index, 0);
            assert_eq!(from_anchor, "src");
            assert_eq!(to_anchor, "dst1");
            assert_eq!(labels.len(), 1);
            assert_eq!(labels[0].index, 0);
            assert_eq!(labels[0].element_id.as_deref(), Some("edge-lbl"));
        }
        other => panic!("expected Edge, got {other:?}"),
    }
    match &diag.connectors[1] {
        DiagramConnectorTargetInfo::Bus {
            index,
            from_anchor,
            labels,
            branches,
        } => {
            assert_eq!(*index, 1);
            assert_eq!(from_anchor, "src");
            assert_eq!(labels.len(), 1);
            assert_eq!(labels[0].element_id, None);
            assert_eq!(branches.len(), 2);
            assert_eq!(branches[0].to_anchor, "dst1");
            assert_eq!(
                branches[0].labels[0].element_id.as_deref(),
                Some("branch-0-lbl")
            );
            assert_eq!(branches[1].to_anchor, "dst2");
            assert!(branches[1].labels.is_empty());
        }
        other => panic!("expected Bus, got {other:?}"),
    }

    // Named connector-label roots also appear in PageTargets.nodes in AST pre-order.
    let node_ids: Vec<&str> = targets.pages[0]
        .nodes
        .iter()
        .map(|n| n.id.as_str())
        .collect();
    assert_eq!(
        node_ids,
        vec![
            "pl-table",
            "key-points",
            "org-diagram",
            "edge-lbl",
            "branch-0-lbl",
        ]
    );

    // JSON wire shape spot-check: camelCase fields, tagged details, absent optional keys omitted.
    let json_val = serde_json::to_value(&targets).unwrap();
    let p0 = &json_val["pages"][0];
    assert!(p0.get("pageId").is_none());
    let diag_json = &p0["nodes"][2]["detail"];
    assert_eq!(diag_json["type"], "diagram");
    assert_eq!(diag_json["connectors"][0]["kind"], "edge");
    assert_eq!(
        diag_json["connectors"][0]["labels"][0]["elementId"],
        "edge-lbl"
    );
    assert!(
        diag_json["connectors"][1]["labels"][0]
            .get("elementId")
            .is_none()
    );
}

#[test]
fn scenario_3_treemap_targets_expose_squarified_layout_order_preserving_declaration_order() {
    use crate::charts::treemap_layout_ranks;
    use crate::spec::TreemapSort;

    // Direct single-source-of-truth rank helper checks (empty, descending, none, equal-value tie-break).
    assert!(treemap_layout_ranks(&[], TreemapSort::Descending).is_empty());
    assert!(treemap_layout_ranks(&[], TreemapSort::None).is_empty());
    assert_eq!(
        treemap_layout_ranks(&[10.0, 50.0, 30.0], TreemapSort::Descending),
        vec![2, 0, 1]
    );
    assert_eq!(
        treemap_layout_ranks(&[10.0, 50.0, 30.0], TreemapSort::None),
        vec![0, 1, 2]
    );
    assert_eq!(
        treemap_layout_ranks(&[30.0, 50.0, 30.0], TreemapSort::Descending),
        vec![1, 0, 2]
    );

    let images = ImageAssets::new();
    let spec = json!({
        "defaultPageSize": { "width": 612.0, "height": 900.0 },
        "defaultTheme": "light",
        "themes": themes_with_chart(),
        "pages": [{
            "type": "page",
            "id": "p1",
            "root": {
                "type": "stack",
                "gap": 8.0,
                "children": [
                    item(json!({
                        "type": "box",
                        "height": 140.0,
                        "child": {
                            "type": "chart",
                            "id": "tm-desc",
                            "spec": {
                                "type": "treemap",
                                "sort": "descending",
                                "items": [
                                    { "label": "Small", "value": 10.0 },
                                    { "label": "Big", "value": 50.0 },
                                    { "label": "Mid", "value": 30.0 }
                                ]
                            }
                        }
                    })),
                    item(json!({
                        "type": "box",
                        "height": 140.0,
                        "child": {
                            "type": "chart",
                            "id": "tm-none",
                            "spec": {
                                "type": "treemap",
                                "sort": "none",
                                "items": [
                                    { "label": "Small", "value": 10.0 },
                                    { "label": "Big", "value": 50.0 },
                                    { "label": "Mid", "value": 30.0 }
                                ]
                            }
                        }
                    })),
                    item(json!({
                        "type": "box",
                        "height": 140.0,
                        "child": {
                            "type": "chart",
                            "id": "tm-tie",
                            "spec": {
                                "type": "treemap",
                                "sort": "descending",
                                "items": [
                                    { "label": "First30", "value": 30.0 },
                                    { "label": "Top50", "value": 50.0 },
                                    { "label": "Second30", "value": 30.0 }
                                ]
                            }
                        }
                    })),
                    item(json!({
                        "type": "box",
                        "height": 140.0,
                        "child": {
                            "type": "chart",
                            "id": "gtm-desc",
                            "spec": {
                                "type": "groupedTreemap",
                                "sort": "descending",
                                "groups": [
                                    { "label": "Small", "items": [{ "label": "S0", "value": 10.0 }] },
                                    { "label": "Big", "items": [{ "label": "B0", "value": 20.0 }, { "label": "B1", "value": 60.0 }] }
                                ]
                            }
                        }
                    })),
                    item(json!({
                        "type": "box",
                        "height": 140.0,
                        "child": {
                            "type": "chart",
                            "id": "gtm-none",
                            "spec": {
                                "type": "groupedTreemap",
                                "sort": "none",
                                "groups": [
                                    { "label": "Small", "items": [{ "label": "S0", "value": 10.0 }] },
                                    { "label": "Big", "items": [{ "label": "B0", "value": 20.0 }, { "label": "B1", "value": 60.0 }] }
                                ]
                            }
                        }
                    })),
                    item(json!({
                        "type": "box",
                        "width": 30.0,
                        "height": 20.0,
                        "child": {
                            "type": "chart",
                            "id": "tm-too-small",
                            "spec": {
                                "type": "treemap",
                                "sort": "descending",
                                "items": [
                                    { "label": "A", "value": 10.0 },
                                    { "label": "B", "value": 50.0 },
                                    { "label": "C", "value": 30.0 }
                                ]
                            }
                        }
                    })),
                    item(json!({
                        "type": "box",
                        "height": 120.0,
                        "child": {
                            "type": "chart",
                            "id": "bars-non-tm",
                            "spec": {
                                "type": "timelineBars",
                                "categories": ["Q1", "Q2"],
                                "values": [10.0, 20.0]
                            }
                        }
                    }))
                ]
            }
        }]
    });

    let doc = compile_doc(&spec, &images);
    assert!(
        doc.diagnostics()
            .iter()
            .any(|d| d.code == DiagnosticCode::ChartTooSmall)
    );
    let targets = doc.targets();
    let find_chart = |id: &str| match &targets.pages[0]
        .nodes
        .iter()
        .find(|n| n.id == id)
        .unwrap()
        .detail
    {
        Some(TargetNodeDetail::Chart(ct)) => ct,
        other => panic!("expected ChartTargets for `{id}`, got {other:?}"),
    };

    // 1. Flat treemap descending: declaration order preserved, layout_order = [2, 0, 1].
    let tm_desc = find_chart("tm-desc");
    assert_eq!(
        tm_desc
            .targets
            .iter()
            .map(|e| (&e.target, e.layout_order))
            .collect::<Vec<_>>(),
        vec![
            (
                &ChartTarget::Tile {
                    group_index: None,
                    item_index: 0
                },
                Some(2)
            ),
            (
                &ChartTarget::Tile {
                    group_index: None,
                    item_index: 1
                },
                Some(0)
            ),
            (
                &ChartTarget::Tile {
                    group_index: None,
                    item_index: 2
                },
                Some(1)
            ),
        ]
    );

    // 2. Flat treemap sort: "none": layout_order = [0, 1, 2].
    let tm_none = find_chart("tm-none");
    assert_eq!(
        tm_none
            .targets
            .iter()
            .map(|e| e.layout_order)
            .collect::<Vec<_>>(),
        vec![Some(0), Some(1), Some(2)]
    );

    // 3. Equal-value tie-breaking: ascending declaration index wins ([1, 0, 2]).
    let tm_tie = find_chart("tm-tie");
    assert_eq!(
        tm_tie
            .targets
            .iter()
            .map(|e| e.layout_order)
            .collect::<Vec<_>>(),
        vec![Some(1), Some(0), Some(2)]
    );

    // 4. Grouped treemap descending: groups [1, 0], Small tiles [0], Big tiles [1, 0].
    let gtm_desc = find_chart("gtm-desc");
    assert_eq!(
        gtm_desc
            .targets
            .iter()
            .map(|e| (&e.target, e.layout_order))
            .collect::<Vec<_>>(),
        vec![
            (&ChartTarget::TreemapGroup { group_index: 0 }, Some(1)),
            (&ChartTarget::TreemapGroup { group_index: 1 }, Some(0)),
            (
                &ChartTarget::Tile {
                    group_index: Some(0),
                    item_index: 0
                },
                Some(0)
            ),
            (
                &ChartTarget::Tile {
                    group_index: Some(1),
                    item_index: 0
                },
                Some(1)
            ),
            (
                &ChartTarget::Tile {
                    group_index: Some(1),
                    item_index: 1
                },
                Some(0)
            ),
        ]
    );

    // 5. Grouped treemap sort: "none": groups [0, 1], Small tiles [0], Big tiles [0, 1].
    let gtm_none = find_chart("gtm-none");
    assert_eq!(
        gtm_none
            .targets
            .iter()
            .map(|e| e.layout_order)
            .collect::<Vec<_>>(),
        vec![Some(0), Some(1), Some(0), Some(0), Some(1)]
    );

    // 6. Error-recovered CHART_TOO_SMALL treemap still computes layout_order unconditionally.
    let tm_small = find_chart("tm-too-small");
    assert_eq!(
        tm_small
            .targets
            .iter()
            .map(|e| (e.has_shape, e.has_label, e.layout_order))
            .collect::<Vec<_>>(),
        vec![
            (false, false, Some(2)),
            (false, false, Some(0)),
            (false, false, Some(1)),
        ]
    );

    // 7. Non-treemap preset omits `layout_order` (None in Rust, absent key in JSON).
    let bars = find_chart("bars-non-tm");
    assert!(bars.targets.iter().all(|e| e.layout_order.is_none()));
    let json_val = serde_json::to_value(&targets).unwrap();
    let bars_json = json_val["pages"][0]["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|n| n["id"] == "bars-non-tm")
        .unwrap();
    for entry in bars_json["detail"]["targets"].as_array().unwrap() {
        assert!(entry.get("layoutOrder").is_none());
    }
    let tm_desc_json = json_val["pages"][0]["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|n| n["id"] == "tm-desc")
        .unwrap();
    assert_eq!(tm_desc_json["detail"]["targets"][0]["layoutOrder"], 2);
    assert_eq!(tm_desc_json["detail"]["targets"][1]["layoutOrder"], 0);
    assert_eq!(tm_desc_json["detail"]["targets"][2]["layoutOrder"], 1);
}

#[test]
fn track2_targets_export_page_space_rects_table_cells_and_nested_diagram_anchors() {
    let images = ImageAssets::new();
    let table = json!({
        "type": "table",
        "id": "fin-tbl",
        "tableStyle": "financial",
        "columns": [
            { "width": { "type": "pt", "value": 120.0 } },
            { "width": { "type": "pt", "value": 80.0 } },
            { "width": { "type": "pt", "value": 80.0 } }
        ],
        "headers": [
            {
                "cells": [
                    { "runs": [{ "type": "text", "text": "Metric" }] },
                    { "colSpan": 2, "runs": [{ "type": "text", "text": "Period" }] }
                ]
            }
        ],
        "rows": [
            {
                "kind": "section",
                "cells": [
                    { "colSpan": 3, "runs": [{ "type": "text", "text": "Revenue" }] }
                ]
            },
            {
                "kind": "data",
                "cells": [
                    { "runs": [{ "type": "text", "text": "Core" }] },
                    { "runs": [{ "type": "text", "text": "100" }] },
                    { "runs": [{ "type": "text", "text": "120" }] }
                ]
            }
        ]
    });
    let list = json!({
        "type": "list",
        "id": "bullet-list",
        "textStyle": "body",
        "marker": { "type": "disc", "size": 3.0 },
        "indent": 12.0,
        "subIndent": 14.0,
        "itemGap": 4.0,
        "items": [
            {
                "runs": [{ "type": "text", "text": "Top item" }],
                "children": [
                    { "runs": [{ "type": "text", "text": "Nested item" }] }
                ]
            }
        ]
    });
    let nested_diag = json!({
        "type": "diagram",
        "id": "outer-diag",
        "child": {
            "type": "row",
            "gap": 16.0,
            "children": [
                item(json!({
                    "type": "box",
                    "id": "parent-card",
                    "anchor": "parent",
                    "padding": { "top": 8.0, "right": 8.0, "bottom": 8.0, "left": 8.0 },
                    "child": {
                        "type": "box",
                        "child": {
                            "type": "stack",
                            "gap": 6.0,
                            "children": [
                                item(json!({
                                    "type": "box",
                                    "anchor": "child-a",
                                    "width": 70.0,
                                    "height": 24.0,
                                    "child": text_node("A")
                                })),
                                item(json!({
                                    "type": "box",
                                    "id": "child-b-id",
                                    "anchor": "child-b",
                                    "width": 70.0,
                                    "height": 24.0,
                                    "child": text_node("B")
                                }))
                            ]
                        }
                    }
                })),
                item(json!({
                    "type": "box",
                    "anchor": "peer",
                    "width": 80.0,
                    "height": 60.0,
                    "child": {
                        "type": "diagram",
                        "id": "inner-diag",
                        "child": {
                            "type": "box",
                            "anchor": "inner-only",
                            "width": 50.0,
                            "height": 20.0,
                            "child": text_node("Inner")
                        },
                        "connectors": []
                    }
                }))
            ]
        },
        "connectors": [
            {
                "type": "edge",
                "from": { "anchor": "parent", "side": "right" },
                "to": { "anchor": "peer", "side": "left" },
                "stroke": { "weight": 1.0, "color": "ink" },
                "labels": [
                    { "node": named_text_node("link-lbl", "edge") }
                ]
            }
        ]
    });
    let spec = json!({
        "defaultPageSize": { "width": 612.0, "height": 792.0 },
        "defaultTheme": "light",
        "themes": themes_with_chart(),
        "pages": [{
            "type": "page",
            "id": "p1",
            "root": {
                "type": "box",
                "padding": { "top": 24.0, "right": 24.0, "bottom": 24.0, "left": 30.0 },
                "child": {
                    "type": "stack",
                    "gap": 16.0,
                    "children": [item(table), item(list), item(nested_diag)]
                }
            }
        }]
    });

    let doc = compile_doc(&spec, &images);
    assert!(!doc.has_errors(), "{:?}", doc.diagnostics());
    let targets = doc.targets();
    let nodes = &targets.pages[0].nodes;

    // 1. Table cell rects & spans in page space (offset by 30pt x / 24pt y padding).
    let tbl_node = nodes.iter().find(|n| n.id == "fin-tbl").unwrap();
    let Some(TargetNodeDetail::Table(tbl)) = &tbl_node.detail else {
        panic!("expected TableTargets");
    };
    assert_eq!(tbl_node.rect.x().get(), 30.0);
    assert_eq!(tbl_node.rect.y().get(), 24.0);
    assert_eq!(tbl.header_rows.len(), 1);
    assert_eq!(tbl.header_rows[0].cells.len(), 2);
    assert_eq!(tbl.header_rows[0].cells[0].col_start, 0);
    assert_eq!(tbl.header_rows[0].cells[0].col_span.get(), 1);
    assert_eq!(tbl.header_rows[0].cells[1].col_start, 1);
    assert_eq!(tbl.header_rows[0].cells[1].col_span.get(), 2);
    assert!(tbl.header_rows[0].rect.width().get() > 250.0);
    assert!(tbl.header_rows[0].rect.height().get() > 0.0);
    assert_eq!(tbl.header_rows[0].cells[0].rect.x().get(), 30.0);
    assert_eq!(tbl.header_rows[0].cells[0].rect.width().get(), 120.0);
    assert!(tbl.header_rows[0].cells[1].rect.x().get() >= 150.0);
    assert!(tbl.header_rows[0].cells[1].rect.width().get() >= 160.0);

    // Body section row spans all 3 columns; data row has 3 single-span cells.
    assert_eq!(tbl.body_rows.len(), 2);
    assert_eq!(tbl.body_rows[0].cells.len(), 1);
    assert_eq!(tbl.body_rows[0].cells[0].col_start, 0);
    assert_eq!(tbl.body_rows[0].cells[0].col_span.get(), 3);
    assert_eq!(
        tbl.body_rows[0].cells[0].rect.width(),
        tbl.body_rows[0].rect.width()
    );
    assert_eq!(tbl.body_rows[1].cells.len(), 3);
    assert!(tbl.body_rows[1].rect.y() > tbl.body_rows[0].rect.y());
    for c in 0..3 {
        assert_eq!(tbl.columns[c].rect.y(), tbl_node.rect.y());
        assert_eq!(tbl.columns[c].rect.height(), tbl_node.rect.height());
        assert_eq!(tbl.columns[c].rect.x(), tbl.body_rows[1].cells[c].rect.x());
        assert_eq!(
            tbl.columns[c].rect.width(),
            tbl.body_rows[1].cells[c].rect.width()
        );
    }

    // 2. List item rects in page space (strictly ordered vertically, nested item indented).
    let list_node = nodes.iter().find(|n| n.id == "bullet-list").unwrap();
    let Some(TargetNodeDetail::List(lst)) = &list_node.detail else {
        panic!("expected ListTargets");
    };
    assert_eq!(lst.items.len(), 2);
    assert!(lst.items[0].rect.width().get() > 0.0);
    assert!(lst.items[0].rect.height().get() > 0.0);
    assert!(lst.items[1].rect.y() > lst.items[0].rect.y());
    assert!(lst.items[1].rect.x() > lst.items[0].rect.x());

    // 3. Outer diagram anchors: AST pre-order, lexical scoping (excludes inner-only),
    //    parentAnchor resolution across intermediate wrappers, dual-tagged elementId, and label rect.
    let outer_node = nodes.iter().find(|n| n.id == "outer-diag").unwrap();
    let Some(TargetNodeDetail::Diagram(outer_diag)) = &outer_node.detail else {
        panic!("expected DiagramTargets");
    };
    assert_eq!(
        outer_diag
            .anchors
            .iter()
            .map(|a| (
                a.name.as_str(),
                a.element_id.as_deref(),
                a.parent_anchor.as_deref()
            ))
            .collect::<Vec<_>>(),
        vec![
            ("parent", Some("parent-card"), None),
            ("child-a", None, Some("parent")),
            ("child-b", Some("child-b-id"), Some("parent")),
            ("peer", None, None),
        ]
    );
    let parent_node = nodes.iter().find(|n| n.id == "parent-card").unwrap();
    assert_eq!(outer_diag.anchors[0].rect, parent_node.rect);
    assert_eq!(outer_diag.anchors[1].rect.width().get(), 70.0);
    assert_eq!(outer_diag.anchors[1].rect.height().get(), 24.0);
    assert!(outer_diag.anchors[1].rect.x() >= parent_node.rect.x());
    assert!(outer_diag.anchors[1].rect.y() >= parent_node.rect.y());

    let lbl_node = nodes.iter().find(|n| n.id == "link-lbl").unwrap();
    match &outer_diag.connectors[0] {
        DiagramConnectorTargetInfo::Edge { labels, .. } => {
            assert_eq!(labels[0].rect, lbl_node.rect);
            assert!(labels[0].rect.width().get() > 0.0);
        }
        other => panic!("expected Edge, got {other:?}"),
    }

    // Inner diagram owns only `inner-only` with `parent_anchor == None` (lexical barrier).
    let inner_node = nodes.iter().find(|n| n.id == "inner-diag").unwrap();
    let Some(TargetNodeDetail::Diagram(inner_diag)) = &inner_node.detail else {
        panic!("expected inner DiagramTargets");
    };
    assert_eq!(inner_diag.anchors.len(), 1);
    assert_eq!(inner_diag.anchors[0].name, "inner-only");
    assert_eq!(inner_diag.anchors[0].parent_anchor, None);
    assert_eq!(inner_diag.anchors[0].element_id, None);
    assert_eq!(inner_diag.anchors[0].rect.width().get(), 50.0);

    // JSON wire shape spot-check: optional anchor fields omitted when None.
    let json_val = serde_json::to_value(&targets).unwrap();
    let outer_json = json_val["pages"][0]["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|n| n["id"] == "outer-diag")
        .unwrap();
    let anchors_json = outer_json["detail"]["anchors"].as_array().unwrap();
    assert_eq!(anchors_json[0]["name"], "parent");
    assert_eq!(anchors_json[0]["elementId"], "parent-card");
    assert!(anchors_json[0].get("parentAnchor").is_none());
    assert_eq!(anchors_json[1]["name"], "child-a");
    assert!(anchors_json[1].get("elementId").is_none());
    assert_eq!(anchors_json[1]["parentAnchor"], "parent");
}

#[test]
fn scenario_5_inline_span_ids_preserve_pdf_and_pptx_bytes_bit_for_bit() {
    let images = ImageAssets::new();
    let make_doc = |with_ids: bool| -> Value {
        let maybe_id = |id: &str| -> Value { if with_ids { json!(id) } else { Value::Null } };
        let span_run = |id: &str, style: Option<Value>, runs: Value| -> Value {
            let mut obj = serde_json::Map::new();
            obj.insert("type".to_owned(), json!("span"));
            if with_ids {
                obj.insert("id".to_owned(), maybe_id(id));
            }
            if let Some(s) = style {
                obj.insert("style".to_owned(), s);
            }
            obj.insert("runs".to_owned(), runs);
            Value::Object(obj)
        };

        let lead_text = json!({
            "type": "text",
            "id": "lead-copy",
            "textStyle": "body",
            "runs": [
                { "type": "text", "text": "Revenue " },
                span_run(
                    "outer-metric",
                    None,
                    json!([
                        { "type": "text", "text": "reached " },
                        span_run(
                            "inner-num",
                            Some(json!({ "weight": 700 })),
                            json!([{ "type": "text", "text": "$1.13B" }])
                        ),
                        { "type": "text", "text": " on p." },
                        { "type": "pageNumber" },
                        { "type": "text", "text": " (see p." },
                        { "type": "pageRef", "targetId": "p2" },
                        { "type": "text", "text": ")" }
                    ])
                )
            ]
        });
        let bullet_list = json!({
            "type": "list",
            "id": "bullet-list",
            "textStyle": "body",
            "marker": { "type": "disc", "size": 3.0 },
            "indent": 12.0,
            "subIndent": 12.0,
            "items": [
                {
                    "runs": [
                        { "type": "text", "text": "Backlog " },
                        span_run("list-span", None, json!([{ "type": "text", "text": "$4.1B" }]))
                    ]
                }
            ]
        });
        let fin_table = json!({
            "type": "table",
            "id": "fin-table",
            "tableStyle": "financial",
            "columns": [
                { "width": { "type": "pt", "value": 120.0 } },
                { "width": { "type": "pt", "value": 120.0 } }
            ],
            "headers": [{
                "cells": [
                    { "runs": [span_run("hdr-span", None, json!([{ "type": "text", "text": "Metric" }]))] },
                    { "runs": [{ "type": "text", "text": "FY26E" }] }
                ]
            }],
            "rows": [{
                "kind": "data",
                "cells": [
                    { "runs": [{ "type": "text", "text": "FCF" }] },
                    { "runs": [span_run("body-span", None, json!([{ "type": "text", "text": "$126M" }]))] }
                ]
            }]
        });
        let conn_label = json!({
            "type": "text",
            "textStyle": "body",
            "runs": [span_run("conn-span", None, json!([{ "type": "text", "text": "250 ms" }]))]
        });
        let arch_diag = json!({
            "type": "diagram",
            "id": "arch-diag",
            "child": {
                "type": "row",
                "gap": 40.0,
                "children": [
                    item(json!({ "type": "box", "anchor": "a", "width": 60.0, "height": 24.0 })),
                    item(json!({ "type": "box", "anchor": "b", "width": 60.0, "height": 24.0 }))
                ]
            },
            "connectors": [{
                "type": "edge",
                "from": { "anchor": "a", "side": "right" },
                "to": { "anchor": "b", "side": "left" },
                "stroke": { "weight": 1.0, "color": "ink" },
                "labels": [{ "node": conn_label }]
            }]
        });

        json!({
            "defaultPageSize": { "width": 612.0, "height": 792.0 },
            "defaultTheme": "light",
            "themes": standard_themes(),
            "pages": [
                {
                    "type": "page",
                    "id": "p1",
                    "root": {
                        "type": "box",
                        "padding": { "top": 24.0, "right": 24.0, "bottom": 24.0, "left": 24.0 },
                        "child": {
                            "type": "stack",
                            "gap": 12.0,
                            "children": [
                                item(lead_text),
                                item(bullet_list),
                                item(fin_table),
                                item(arch_diag)
                            ]
                        }
                    }
                },
                {
                    "type": "page",
                    "id": "p2",
                    "root": {
                        "type": "text",
                        "textStyle": "body",
                        "runs": [
                            // Same span ID on page 2 is valid (page-scoped uniqueness).
                            span_run("outer-metric", None, json!([{ "type": "text", "text": "Appendix" }]))
                        ]
                    }
                }
            ]
        })
    };

    let doc_with_ids = compile_doc(&make_doc(true), &images);
    let doc_without_ids = compile_doc(&make_doc(false), &images);
    assert!(
        !doc_with_ids.has_errors(),
        "{:?}",
        doc_with_ids.diagnostics()
    );
    assert!(
        !doc_without_ids.has_errors(),
        "{:?}",
        doc_without_ids.diagnostics()
    );

    // Zero shaping-run split: PDF and PPTX output bytes must be bit-for-bit identical.
    assert_eq!(
        doc_with_ids.emit_pdf().unwrap(),
        doc_without_ids.emit_pdf().unwrap(),
        "adding InlineSpec::Span.id must produce bit-for-bit identical PDF bytes"
    );
    #[cfg(feature = "pptx")]
    assert_eq!(
        doc_with_ids
            .emit_pptx(&crate::PptxOptions::default())
            .unwrap(),
        doc_without_ids
            .emit_pptx(&crate::PptxOptions::default())
            .unwrap(),
        "adding InlineSpec::Span.id must produce bit-for-bit identical PPTX bytes"
    );

    // Verify deterministic AST pre-order & nearest named owner_node_id resolution.
    let targets = doc_with_ids.targets();
    let p1_spans = &targets.pages[0].spans;
    assert_eq!(
        p1_spans
            .iter()
            .map(|s| (s.id.as_str(), s.owner_node_id.as_deref()))
            .collect::<Vec<_>>(),
        vec![
            ("outer-metric", Some("lead-copy")),
            ("inner-num", Some("lead-copy")),
            ("list-span", Some("bullet-list")),
            ("hdr-span", Some("fin-table")),
            ("body-span", Some("fin-table")),
            ("conn-span", Some("arch-diag")),
        ]
    );
    assert_eq!(p1_spans[0].text, "reached $1.13B on p.1 (see p.2)");
    assert_eq!(p1_spans[1].text, "$1.13B");
    assert_eq!(targets.pages[1].spans.len(), 1);
    assert_eq!(targets.pages[1].spans[0].id, "outer-metric");
    assert_eq!(targets.pages[1].spans[0].owner_node_id, None);
}

#[test]
fn scenario_6_targets_spans_extract_per_line_rects_and_edge_cases() {
    let images = ImageAssets::new();
    let spec = json!({
        "defaultPageSize": { "width": 400.0, "height": 500.0 },
        "defaultTheme": "light",
        "themes": standard_themes(),
        "pages": [{
            "type": "page",
            "id": "p1",
            "root": {
                "type": "box",
                "padding": { "top": 20.0, "right": 20.0, "bottom": 20.0, "left": 20.0 },
                "child": {
                    "type": "stack",
                    "gap": 10.0,
                    "children": [
                        // 1. Narrow box wrapping styled span across multiple lines (with trailing space at wrap)
                        //    under a named ancestor container (text itself is unnamed).
                        item(json!({
                            "type": "box",
                            "id": "ancestor-card",
                            "width": 120.0,
                            "child": {
                                "type": "text",
                                "textStyle": "body",
                                "runs": [
                                    { "type": "text", "text": "Intro " },
                                    {
                                        "type": "span",
                                        "id": "wrapped-styled",
                                        "runs": [
                                            { "type": "strong", "runs": [{ "type": "text", "text": "recurring software" }] },
                                            { "type": "text", "text": " " },
                                            { "type": "emph", "runs": [{ "type": "text", "text": "lifts blended margin" }] }
                                        ]
                                    },
                                    { "type": "text", "text": " steadily." }
                                ]
                            }
                        })),
                        // 2. Cross-boundary ligature: "of" + span("fice") where Instrument Sans forms "ffi"
                        item(json!({
                            "type": "text",
                            "id": "lig-text",
                            "textStyle": "body",
                            "runs": [
                                { "type": "text", "text": "of" },
                                {
                                    "type": "span",
                                    "id": "lig-tail",
                                    "runs": [{ "type": "text", "text": "fice" }]
                                },
                                { "type": "text", "text": " / " },
                                { "type": "text", "text": "offi" },
                                {
                                    "type": "span",
                                    "id": "post-lig",
                                    "runs": [{ "type": "text", "text": "ce" }]
                                }
                            ]
                        })),
                        // 3. Empty & whitespace-only spans with no named ancestor -> ownerNodeId omitted, rects: []
                        item(json!({
                            "type": "text",
                            "textStyle": "body",
                            "runs": [
                                { "type": "span", "id": "empty-span", "runs": [{ "type": "text", "text": "" }] },
                                { "type": "span", "id": "space-span", "runs": [{ "type": "text", "text": "   " }] },
                                { "type": "span", "id": "single-line", "runs": [{ "type": "text", "text": "exact" }] }
                            ]
                        }))
                    ]
                }
            }
        }]
    });

    let doc = compile_doc(&spec, &images);
    assert!(!doc.has_errors(), "{:?}", doc.diagnostics());
    let targets = doc.targets();
    let spans = &targets.pages[0].spans;
    assert_eq!(
        spans.iter().map(|s| s.id.as_str()).collect::<Vec<_>>(),
        vec![
            "wrapped-styled",
            "lig-tail",
            "post-lig",
            "empty-span",
            "space-span",
            "single-line"
        ]
    );

    // 1. Wrapped styled span merges strong/emph per line, spans >= 2 lines, and never overhangs 120pt box.
    let wrapped = &spans[0];
    assert_eq!(wrapped.owner_node_id.as_deref(), Some("ancestor-card"));
    assert_eq!(wrapped.text, "recurring software lifts blended margin");
    assert!(
        wrapped.rects.len() >= 2,
        "expected wrapped span >= 2 line rects, got {:?}",
        wrapped.rects
    );
    for (idx, rect) in wrapped.rects.iter().enumerate() {
        assert!(rect.width().get() > 0.0 && rect.height().get() > 0.0);
        // Tight typographic bounds: body size is 10pt, leading is 14pt -> rect height < 14pt.
        assert!(
            rect.height().get() < 14.0,
            "line {idx} height ({}) must be tighter than full leading 14pt",
            rect.height().get()
        );
        assert!(
            rect.x().get() + rect.width().get() <= 20.0 + 120.0 + 0.5,
            "line {idx} rect must not overhang right margin due to trailing whitespace"
        );
    }

    // 2. Cross-boundary ligature coverage: `lig-tail` ("fice") includes "ffi" so it is wider than `post-lig` ("ce").
    let lig_tail = &spans[1];
    let post_lig = &spans[2];
    assert_eq!(lig_tail.owner_node_id.as_deref(), Some("lig-text"));
    assert_eq!(lig_tail.rects.len(), 1);
    assert_eq!(post_lig.rects.len(), 1);
    assert!(
        lig_tail.rects[0].width() > post_lig.rects[0].width(),
        "ligature-overlapping span 'fice' must cover 'ffi' glyph and exceed 'ce' width"
    );

    // 3. Empty and whitespace-only spans emit rects: [], and unnamed owner omits `ownerNodeId` in JSON.
    assert!(spans[3].rects.is_empty());
    assert!(spans[4].rects.is_empty());
    assert_eq!(spans[5].rects.len(), 1);
    assert_eq!(spans[5].owner_node_id, None);

    let json_val = serde_json::to_value(&targets).unwrap();
    let spans_json = json_val["pages"][0]["spans"].as_array().unwrap();
    assert_eq!(spans_json.len(), 6);
    assert_eq!(spans_json[0]["ownerNodeId"], "ancestor-card");
    assert!(spans_json[3]["rects"].as_array().unwrap().is_empty());
    assert!(spans_json[5].get("ownerNodeId").is_none());
}

#[test]
fn scenario_1_targets_emits_raster_image_detail_omitting_svg_fields() {
    let mut images = ImageAssets::new();
    images.insert("photo", make_png_rgb(32, 16));

    let spec = json!({
        "defaultPageSize": { "width": 200.0, "height": 100.0 },
        "defaultTheme": "light",
        "themes": standard_themes(),
        "pages": [{
            "type": "page",
            "id": "p1",
            "root": {
                "type": "box",
                "width": 64.0,
                "height": 32.0,
                "child": {
                    "type": "image",
                    "id": "hero-png",
                    "key": "photo",
                    "fit": "contain"
                }
            }
        }]
    });

    let doc = compile_doc(&spec, &images);
    assert!(!doc.has_errors(), "{:?}", doc.diagnostics());
    let targets = doc.targets();
    let png_node = &targets.pages[0].nodes[0];
    assert_eq!(png_node.id, "hero-png");
    assert_eq!(png_node.kind, TargetNodeKind::Image);
    let Some(TargetNodeDetail::Image(img)) = &png_node.detail else {
        panic!(
            "expected image detail on PNG node, got {:?}",
            png_node.detail
        );
    };
    assert_eq!(img.format, TargetImageFormat::Png);
    assert!(img.svg_elements.is_none());
    assert!(img.duplicate_svg_ids.is_empty());

    let json_val = serde_json::to_value(&targets).unwrap();
    let detail_json = &json_val["pages"][0]["nodes"][0]["detail"];
    assert_eq!(detail_json["type"], "image");
    assert_eq!(detail_json["format"], "png");
    assert!(detail_json.get("svgElements").is_none());
    assert!(detail_json.get("duplicateSvgIds").is_none());
}

#[cfg(feature = "svg")]
#[test]
fn scenario_1_targets_indexes_svg_elements_clip_bounds_nested_image_and_duplicates() {
    let mut images = ImageAssets::new();
    let png_bytes = make_png_rgb(8, 8);
    let png_b64 = encode_base64(&png_bytes);
    images.insert("raster-png", png_bytes);

    let svg_with_dups = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100" width="100" height="100">
            <defs>
                <clipPath id="def-clip"><rect id="def-rect" x="0" y="0" width="50" height="50"/></clipPath>
                <mask id="def-mask"><rect id="def-mask-rect" x="0" y="0" width="50" height="50" fill="#ffffff"/></mask>
                <pattern id="def-pat" width="10" height="10" patternUnits="userSpaceOnUse">
                    <rect id="def-pat-rect" width="10" height="10" fill="#000000"/>
                </pattern>
            </defs>
            <g id="outer">
                <path id="line" d="M 10 20 L 60 20" stroke="#111827" stroke-width="4" fill="none"/>
                <text id="lbl" x="10" y="50" font-family="Instrument Sans" font-size="14" fill="#111827">HI</text>
                <image id="pic" x="65" y="10" width="20" height="20" href="data:image/png;base64,{png_b64}"/>
                <image id="pic-slice" x="65" y="40" width="20" height="10" preserveAspectRatio="xMidYMid slice" href="data:image/png;base64,{png_b64}"/>
            </g>
            <path id="bleed" d="M -20 10 L 30 10 L 30 40 L -20 40 Z" fill="#0f766e"/>
            <path id="offscreen" d="M -50 -50 L -10 -50 L -10 -10 L -50 -10 Z" fill="#dc2626"/>
            <rect id="hidden-el" x="10" y="70" width="20" height="10" fill="#2563eb" visibility="hidden"/>
            <rect id="none-el" x="40" y="70" width="20" height="10" fill="#2563eb" display="none"/>
            <rect id="dup" x="5" y="5" width="10" height="10" fill="#000000"/>
            <rect id="dup" x="25" y="5" width="10" height="10" fill="#000000"/>
        </svg>"##
    );
    images.insert("diagram-svg", svg_with_dups.into_bytes());

    let clean_svg = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100" width="100" height="100">
        <rect id="only" x="10" y="10" width="30" height="30" fill="#0f766e"/>
    </svg>"##;
    images.insert("clean-svg", clean_svg.to_vec());

    let spec = json!({
        "defaultPageSize": { "width": 400.0, "height": 200.0 },
        "defaultTheme": "light",
        "themes": standard_themes(),
        "pages": [{
            "type": "page",
            "id": "p1",
            "root": {
                "type": "row",
                "gap": 10.0,
                "children": [
                    item(json!({
                        "type": "box",
                        "width": 50.0,
                        "height": 50.0,
                        "child": {
                            "type": "image",
                            "id": "png-node",
                            "key": "raster-png",
                            "fit": "contain"
                        }
                    })),
                    item(json!({
                        "type": "box",
                        "width": 100.0,
                        "height": 100.0,
                        "child": {
                            "type": "image",
                            "id": "svg-node",
                            "key": "diagram-svg",
                            "fit": "contain"
                        }
                    })),
                    item(json!({
                        "type": "box",
                        "width": 50.0,
                        "height": 50.0,
                        "child": {
                            "type": "image",
                            "id": "clean-svg-node",
                            "key": "clean-svg",
                            "fit": "contain"
                        }
                    }))
                ]
            }
        }]
    });

    let doc = compile_doc(&spec, &images);
    assert!(!doc.has_errors(), "{:?}", doc.diagnostics());
    let targets = doc.targets();
    let p0 = &targets.pages[0];
    assert_eq!(p0.nodes.len(), 3);

    // 1. PNG node omits svgElements & duplicateSvgIds
    let Some(TargetNodeDetail::Image(png_detail)) = &p0.nodes[0].detail else {
        panic!("expected image detail on png-node");
    };
    assert_eq!(png_detail.format, TargetImageFormat::Png);
    assert!(png_detail.svg_elements.is_none());
    assert!(png_detail.duplicate_svg_ids.is_empty());

    // 2. SVG node with duplicates, nested image (both standard and slice), bleed, offscreen, visibility
    let svg_node = &p0.nodes[1];
    assert_eq!(svg_node.rect.x().get(), 60.0);
    assert_eq!(svg_node.rect.y().get(), 0.0);
    let Some(TargetNodeDetail::Image(svg_detail)) = &svg_node.detail else {
        panic!("expected image detail on svg-node");
    };
    assert_eq!(svg_detail.format, TargetImageFormat::Svg);
    assert_eq!(svg_detail.duplicate_svg_ids, vec!["dup".to_owned()]);
    let elems = svg_detail
        .svg_elements
        .as_ref()
        .expect("SVG node must populate svg_elements");
    let summary: Vec<(&str, SvgElementKind, Option<&str>)> = elems
        .iter()
        .map(|e| (e.id.as_str(), e.kind, e.parent_id.as_deref()))
        .collect();
    assert_eq!(
        summary,
        vec![
            ("outer", SvgElementKind::Group, None),
            ("line", SvgElementKind::Path, Some("outer")),
            ("lbl", SvgElementKind::Text, Some("outer")),
            ("pic", SvgElementKind::Image, Some("outer")),
            ("pic-slice", SvgElementKind::Image, Some("outer")),
            ("bleed", SvgElementKind::Path, None),
            ("offscreen", SvgElementKind::Path, None),
            ("hidden-el", SvgElementKind::Path, None),
        ]
    );

    // Verify bleed path [-20..30, 10..40] mapped into [60..160, 0..100] is clipped to x=60, width=30.
    let bleed = elems.iter().find(|e| e.id == "bleed").unwrap();
    assert!((bleed.rect.x().get() - 60.0).abs() < 1e-3);
    assert!((bleed.rect.y().get() - 10.0).abs() < 1e-3);
    assert!((bleed.rect.width().get() - 30.0).abs() < 1e-3);
    assert!((bleed.rect.height().get() - 30.0).abs() < 1e-3);

    // Completely off-viewport path clips to Rect::ZERO.
    let offscreen = elems.iter().find(|e| e.id == "offscreen").unwrap();
    assert_eq!(offscreen.rect, crate::Rect::ZERO);

    // 3. Clean SVG omits empty duplicateSvgIds in JSON.
    let json_val = serde_json::to_value(&targets).unwrap();
    let png_json = &json_val["pages"][0]["nodes"][0]["detail"];
    assert_eq!(png_json["type"], "image");
    assert_eq!(png_json["format"], "png");
    assert!(png_json.get("svgElements").is_none());
    assert!(png_json.get("duplicateSvgIds").is_none());

    let svg_json = &json_val["pages"][0]["nodes"][1]["detail"];
    assert_eq!(svg_json["format"], "svg");
    assert_eq!(svg_json["duplicateSvgIds"], json!(["dup"]));

    let clean_json = &json_val["pages"][0]["nodes"][2]["detail"];
    assert_eq!(clean_json["format"], "svg");
    assert_eq!(clean_json["svgElements"].as_array().unwrap().len(), 1);
    assert!(clean_json.get("duplicateSvgIds").is_none());
}

fn assert_rect_encloses(outer: crate::Rect, inner: crate::Rect, context: &str) {
    let eps = 1e-4_f32;
    let outer_x0 = outer.x().get();
    let outer_y0 = outer.y().get();
    let outer_x1 = outer.right().unwrap().get();
    let outer_y1 = outer.bottom().unwrap().get();
    let inner_x0 = inner.x().get();
    let inner_y0 = inner.y().get();
    let inner_x1 = inner.right().unwrap().get();
    let inner_y1 = inner.bottom().unwrap().get();
    assert!(
        outer_x0 <= inner_x0 + eps
            && outer_y0 <= inner_y0 + eps
            && outer_x1 + eps >= inner_x1
            && outer_y1 + eps >= inner_y1,
        "{context}: outer [{outer_x0}, {outer_y0}, {outer_x1}, {outer_y1}] must enclose inner [{inner_x0}, {inner_y0}, {inner_x1}, {inner_y1}]"
    );
}

#[test]
fn scenario_1_and_2_chart_target_rects_families_containers_parity_and_omission() {
    use crate::compiler::bind::BoundNode;
    use crate::compiler::inspect::chart::{
        ChartEmphasisFilter, bbox_to_positive_rect, collect_chart_target_bboxes,
        preshape_chart_scene, resolve_chart_emphasis_bbox, sankey_node_stage_map,
    };
    use crate::compiler::inspect::laid_out_chart_scene;

    let images = ImageAssets::new();
    let timeline_chart = json!({
        "type": "chart",
        "id": "c-timeline",
        "spec": {
            "type": "timelineBars",
            "categories": ["Q1", "Q2", "Q3"],
            "values": [120.0, 0.0, 180.0],
            "showValues": true,
            "marks": [
                { "type": "referenceLine", "value": 150.0, "label": "Target" }
            ]
        }
    });
    let grouped_chart = json!({
        "type": "chart",
        "id": "c-grouped",
        "spec": {
            "type": "groupedBars",
            "categories": ["FY24", "FY25"],
            "series": [
                { "name": "Actual", "values": [80.0, 110.0] },
                { "name": "Plan", "values": [90.0, 105.0] }
            ],
            "showValues": true
        }
    });
    let stacked_chart = json!({
        "type": "chart",
        "id": "c-stacked",
        "spec": {
            "type": "stackedTimelineBars",
            "categories": ["2024", "2025"],
            "series": [
                { "name": "Core", "values": [60.0, 75.0] },
                { "name": "Cloud", "values": [40.0, 65.0] }
            ],
            "showTotals": true
        }
    });
    let lines_chart = json!({
        "type": "chart",
        "id": "c-lines",
        "spec": {
            "type": "multiScenarioLines",
            "categories": ["Q1", "Q2", "Q3"],
            "series": [
                { "name": "Base", "values": [10.0, 14.0, 18.0] },
                { "name": "Upside", "values": [10.0, 17.0, 24.0] }
            ],
            "marks": [
                { "type": "band", "span": { "type": "value", "start": 12.0, "end": 20.0 }, "label": "Range" },
                { "type": "referenceLine", "value": 15.0, "label": "Mid" }
            ]
        }
    });
    let donut_chart = json!({
        "type": "chart",
        "id": "c-donut",
        "spec": {
            "type": "donut",
            "slices": [
                { "label": "North", "value": 60.0 },
                { "label": "South", "value": 40.0 }
            ],
            "centerValue": "$100M",
            "centerLabel": "Total"
        }
    });
    let treemap_chart = json!({
        "type": "chart",
        "id": "c-treemap",
        "spec": {
            "type": "groupedTreemap",
            "groups": [
                {
                    "label": "Software",
                    "items": [
                        { "label": "Core", "value": 50.0 },
                        { "label": "AI", "value": 30.0 }
                    ]
                },
                {
                    "label": "Services",
                    "items": [
                        { "label": "Support", "value": 20.0 }
                    ]
                }
            ]
        }
    });
    let sankey_chart = json!({
        "type": "chart",
        "id": "c-sankey",
        "spec": {
            "type": "sankey",
            "stages": [
                {
                    "label": "Inflow",
                    "nodes": [{ "id": "rev", "label": "Revenue" }]
                },
                {
                    "label": "Margin",
                    "nodes": [
                        { "id": "gp", "label": "Gross Profit" },
                        { "id": "cogs", "label": "COGS" }
                    ]
                },
                {
                    "label": "Net",
                    "nodes": [{ "id": "ebitda", "label": "EBITDA" }]
                }
            ],
            "links": [
                { "source": "rev", "target": "gp", "value": 70.0 },
                { "source": "rev", "target": "cogs", "value": 30.0 },
                { "source": "gp", "target": "ebitda", "value": 50.0 }
            ]
        }
    });
    let edge_charts_stack = json!({
        "type": "stack",
        "gap": 8.0,
        "children": [
            item(json!({
                "type": "box",
                "height": 150.0,
                "child": {
                    "type": "chart",
                    "id": "c-empty-zero-bar",
                    "spec": {
                        "type": "timelineBars",
                        "categories": ["NonZero", "EmptyZero"],
                        "values": [100.0, 0.0],
                        "showValues": false
                    }
                }
            })),
            item(json!({
                "type": "box",
                "width": 40.0,
                "height": 20.0,
                "child": {
                    "type": "chart",
                    "id": "c-too-small",
                    "spec": {
                        "type": "timelineBars",
                        "categories": ["A", "B"],
                        "values": [10.0, 20.0]
                    }
                }
            }))
        ]
    });
    let spec = json!({
        "defaultPageSize": { "width": 960.0, "height": 540.0 },
        "defaultTheme": "light",
        "themes": themes_with_chart(),
        "pages": [
            {
                "type": "page",
                "id": "p1",
                "root": {
                    "type": "box",
                    "padding": { "top": 24.0, "right": 24.0, "bottom": 24.0, "left": 24.0 },
                    "child": {
                        "type": "grid",
                        "columns": [{ "type": "fr", "weight": 1.0 }, { "type": "fr", "weight": 1.0 }],
                        "rows": [{ "type": "fr", "weight": 1.0 }, { "type": "fr", "weight": 1.0 }],
                        "colGap": 16.0,
                        "rowGap": 16.0,
                        "children": [
                            { "col": 0, "row": 0, "node": timeline_chart },
                            { "col": 1, "row": 0, "node": grouped_chart },
                            { "col": 0, "row": 1, "node": stacked_chart },
                            { "col": 1, "row": 1, "node": lines_chart }
                        ]
                    }
                }
            },
            {
                "type": "page",
                "id": "p2",
                "root": {
                    "type": "box",
                    "padding": { "top": 24.0, "right": 24.0, "bottom": 24.0, "left": 24.0 },
                    "child": {
                        "type": "grid",
                        "columns": [{ "type": "fr", "weight": 1.0 }, { "type": "fr", "weight": 1.0 }],
                        "rows": [{ "type": "fr", "weight": 1.0 }, { "type": "fr", "weight": 1.0 }],
                        "colGap": 16.0,
                        "rowGap": 16.0,
                        "children": [
                            { "col": 0, "row": 0, "node": donut_chart },
                            { "col": 1, "row": 0, "node": treemap_chart },
                            { "col": 0, "row": 1, "node": sankey_chart },
                            { "col": 1, "row": 1, "node": edge_charts_stack }
                        ]
                    }
                }
            }
        ]
    });

    let doc = compile_doc(&spec, &images);
    // Only `c-too-small` should emit CHART_TOO_SMALL.
    assert_eq!(doc.diagnostics().len(), 1, "{:?}", doc.diagnostics());
    assert_eq!(doc.diagnostics()[0].code, DiagnosticCode::ChartTooSmall);

    let targets = doc.targets();
    let json_val = serde_json::to_value(&targets).unwrap();

    // Helper to look up a named node + its JSON counterpart across pages.
    let mut chart_nodes = Vec::new();
    for (p_idx, page) in targets.pages.iter().enumerate() {
        for (n_idx, node) in page.nodes.iter().enumerate() {
            if let Some(TargetNodeDetail::Chart(ct)) = &node.detail {
                chart_nodes.push((p_idx, n_idx, node, ct));
            }
        }
    }
    assert_eq!(chart_nodes.len(), 9);

    // Scenario 2: Verify exact bit-for-bit [f32; 4] and Rect parity against
    // `resolve_chart_emphasis_bbox(..., part: None)` across every single chart and entry.
    let bound_doc = doc.doc();
    let layout = doc.layout();
    let fonts = doc.fonts();
    for &(p_idx, _n_idx, node, ct) in &chart_nodes {
        let page = &bound_doc.pages[p_idx];
        let node_id = *page
            .node_by_element_id
            .values()
            .find(|&&nid| {
                bound_doc
                    .node(nid)
                    .and_then(|n| n.element_id.as_ref())
                    .is_some_and(|id| id.as_str() == node.id)
            })
            .unwrap();
        let BoundNode::Chart(bound_chart) = &bound_doc.node(node_id).unwrap().kind else {
            panic!("expected BoundNode::Chart for {}", node.id);
        };
        let laid_out = layout.node(node_id).unwrap();
        let scene = laid_out_chart_scene(&laid_out.kind).unwrap();
        if scene.primitives.is_empty() {
            for entry in &ct.targets {
                assert!(
                    entry.rect.is_none(),
                    "failed chart {} target {:?} must omit rect",
                    node.id,
                    entry.target
                );
            }
            continue;
        }

        let ox = laid_out.rect.x().get();
        let oy = laid_out.rect.y().get();
        let pre_shaped = preshape_chart_scene(scene, fonts);
        let sankey_map = sankey_node_stage_map(&bound_chart.spec);
        let collected = collect_chart_target_bboxes(ox, oy, scene, &pre_shaped, &sankey_map);

        for entry in &ct.targets {
            let expected_bbox = resolve_chart_emphasis_bbox(
                ox,
                oy,
                scene,
                &pre_shaped,
                &sankey_map,
                &ChartEmphasisFilter::Target {
                    target: &entry.target,
                    part: None,
                },
            );
            assert_eq!(
                collected.get(&entry.target).map(|b| b.map(f32::to_bits)),
                expected_bbox.map(|b| b.map(f32::to_bits)),
                "bit-for-bit [f32; 4] mismatch on {} target {:?}",
                node.id,
                entry.target
            );
            assert_eq!(
                entry.rect,
                expected_bbox.and_then(bbox_to_positive_rect),
                "bit-for-bit Rect mismatch on {} target {:?}",
                node.id,
                entry.target
            );
        }
    }

    let find_chart = |id: &str| {
        chart_nodes
            .iter()
            .find(|&&(_, _, n, _)| n.id == id)
            .copied()
            .unwrap()
    };

    // Scenario 1: All 7 rendered charts carry positive-area rects aligned with their chart nodes.
    for id in [
        "c-timeline",
        "c-grouped",
        "c-stacked",
        "c-lines",
        "c-donut",
        "c-treemap",
        "c-sankey",
    ] {
        let (_, _, node, ct) = find_chart(id);
        let node_x0 = node.rect.x().get();
        let node_y0 = node.rect.y().get();
        let node_x1 = node.rect.right().unwrap().get();
        let node_y1 = node.rect.bottom().unwrap().get();
        for entry in &ct.targets {
            let r = entry.rect.unwrap_or_else(|| {
                panic!("{id} target {:?} must have positive rect", entry.target)
            });
            assert!(r.width().is_positive() && r.height().is_positive());
            // Page-space rect must intersect / lie within a small text-metric margin of the chart node.
            assert!(
                r.x().get() >= node_x0 - 20.0
                    && r.y().get() >= node_y0 - 20.0
                    && r.right().unwrap().get() <= node_x1 + 20.0
                    && r.bottom().unwrap().get() <= node_y1 + 20.0,
                "{id} target {:?} rect {r:?} out of alignment with chart node {:?}",
                entry.target,
                node.rect
            );
        }
    }

    // Scenario 1: Container target enclosure checks (`Series`, `StackCategory`, `TreemapGroup`, `SankeyStage`).
    // 1a. groupedBars Series encloses its GroupedBars
    let (_, _, _, grouped) = find_chart("c-grouped");
    for s in 0..2 {
        let s_rect = grouped
            .targets
            .iter()
            .find(|e| e.target == ChartTarget::Series { series_index: s })
            .unwrap()
            .rect
            .unwrap();
        for c in 0..2 {
            let b_rect = grouped
                .targets
                .iter()
                .find(|e| {
                    e.target
                        == ChartTarget::GroupedBar {
                            category_index: c,
                            series_index: s,
                        }
                })
                .unwrap()
                .rect
                .unwrap();
            assert_rect_encloses(s_rect, b_rect, "groupedBars Series -> GroupedBar");
        }
    }

    // 1b. stackedTimelineBars Series & StackCategory enclose their StackedSegments
    let (_, _, _, stacked) = find_chart("c-stacked");
    for s in 0..2 {
        let s_rect = stacked
            .targets
            .iter()
            .find(|e| e.target == ChartTarget::Series { series_index: s })
            .unwrap()
            .rect
            .unwrap();
        for c in 0..2 {
            let seg_rect = stacked
                .targets
                .iter()
                .find(|e| {
                    e.target
                        == ChartTarget::StackedSegment {
                            category_index: c,
                            series_index: s,
                        }
                })
                .unwrap()
                .rect
                .unwrap();
            assert_rect_encloses(s_rect, seg_rect, "stacked Series -> StackedSegment");
        }
    }
    for c in 0..2 {
        let cat_rect = stacked
            .targets
            .iter()
            .find(|e| e.target == ChartTarget::StackCategory { category_index: c })
            .unwrap()
            .rect
            .unwrap();
        for s in 0..2 {
            let seg_rect = stacked
                .targets
                .iter()
                .find(|e| {
                    e.target
                        == ChartTarget::StackedSegment {
                            category_index: c,
                            series_index: s,
                        }
                })
                .unwrap()
                .rect
                .unwrap();
            assert_rect_encloses(
                cat_rect,
                seg_rect,
                "stacked StackCategory -> StackedSegment",
            );
        }
    }

    // 1c. groupedTreemap TreemapGroup encloses its Tiles
    let (_, _, _, treemap) = find_chart("c-treemap");
    for (g, item_count) in [(0_usize, 2_usize), (1_usize, 1_usize)] {
        let g_rect = treemap
            .targets
            .iter()
            .find(|e| e.target == ChartTarget::TreemapGroup { group_index: g })
            .unwrap()
            .rect
            .unwrap();
        for item_index in 0..item_count {
            let tile_rect = treemap
                .targets
                .iter()
                .find(|e| {
                    e.target
                        == ChartTarget::Tile {
                            group_index: Some(g),
                            item_index,
                        }
                })
                .unwrap()
                .rect
                .unwrap();
            assert_rect_encloses(g_rect, tile_rect, "groupedTreemap TreemapGroup -> Tile");
        }
    }

    // 1d. sankey SankeyStage encloses its SankeyNodes
    let (_, _, _, sankey) = find_chart("c-sankey");
    for (stage_index, node_ids) in [
        (0_usize, &["rev"][..]),
        (1, &["gp", "cogs"]),
        (2, &["ebitda"]),
    ] {
        let st_rect = sankey
            .targets
            .iter()
            .find(|e| e.target == ChartTarget::SankeyStage { stage_index })
            .unwrap()
            .rect
            .unwrap();
        for &nid in node_ids {
            let n_rect = sankey
                .targets
                .iter()
                .find(|e| {
                    e.target
                        == ChartTarget::SankeyNode {
                            node_id: nid.to_owned(),
                        }
                })
                .unwrap()
                .rect
                .unwrap();
            assert_rect_encloses(st_rect, n_rect, "sankey SankeyStage -> SankeyNode");
        }
    }

    // Scenario 2: Labeled 0-value bar (`c-timeline` Q2) carries label rect;
    // empty 0-value bar (`c-empty-zero-bar` EmptyZero) and failed `c-too-small` omit `rect` in Rust & JSON.
    let (_, _, _, timeline) = find_chart("c-timeline");
    let zero_labeled = &timeline.targets[1];
    assert!(!zero_labeled.has_shape && zero_labeled.has_label);
    assert!(zero_labeled.rect.is_some());

    let (ez_p, ez_n, _, empty_zero) = find_chart("c-empty-zero-bar");
    assert!(empty_zero.targets[0].has_shape && empty_zero.targets[0].rect.is_some());
    assert!(!empty_zero.targets[1].has_shape && !empty_zero.targets[1].has_label);
    assert!(empty_zero.targets[1].rect.is_none());
    let ez_targets_json = &json_val["pages"][ez_p]["nodes"][ez_n]["detail"]["targets"];
    assert!(ez_targets_json[0].get("rect").is_some());
    assert!(
        ez_targets_json[1].get("rect").is_none(),
        "empty 0-value bar must omit `rect` in JSON"
    );

    let (ts_p, ts_n, _, too_small) = find_chart("c-too-small");
    assert_eq!(too_small.targets.len(), 2);
    let ts_targets_json = &json_val["pages"][ts_p]["nodes"][ts_n]["detail"]["targets"];
    for (idx, entry) in too_small.targets.iter().enumerate() {
        assert!(!entry.has_shape && !entry.has_label && entry.rect.is_none());
        assert!(
            ts_targets_json[idx].get("rect").is_none(),
            "CHART_TOO_SMALL target must omit `rect` in JSON"
        );
    }
}

#[test]
fn xy_lines_targets_and_markdown_audit_telemetry() {
    let fonts = default_latin_fonts();
    let images = ImageAssets::new();
    let doc = json!({
        "metadata": { "title": "XY Lines Audit" },
        "defaultPageSize": { "width": 520.0, "height": 320.0 },
        "themes": {
            "light": {
                "colors": {
                    "bg": "#ffffff",
                    "ink": "#0f172a",
                    "muted": "#64748b",
                    "grid": "#e2e8f0",
                    "accent": "#2563eb"
                },
                "fonts": { "sans": ["Instrument Sans"] },
                "textStyles": {
                    "body": { "fontRole": "sans", "size": 10.0, "weight": 400, "leading": 14.0, "color": "ink" }
                },
                "tableStyles": {},
                "chart": {
                    "fontRole": "sans",
                    "series": ["accent", "#10b981"],
                    "actualColor": "accent",
                    "forecastColor": "#93c5fd",
                    "positiveColor": "#166534",
                    "negativeColor": "#991b1b",
                    "mutedBarColor": "#a1a1a1",
                    "axisColor": "ink",
                    "gridColor": "grid",
                    "labelColor": "ink",
                    "mutedLabelColor": "muted",
                    "forecastZoneFill": "#f1f5f9b4",
                    "legendCardFill": "#ffffffeb",
                    "legendCardBorder": "grid",
                    "calloutFill": "bg",
                    "referenceLineColor": "muted",
                    "markerHaloColor": "bg",
                    "compactThresholds": { "narrowWidth": 260.0, "shortHeight": 160.0 },
                    "minPlotSize": { "width": 80.0, "height": 50.0 },
                    "typography": {
                        "regular": { "tickSize": 8.5, "axisLabelSize": 9.0, "valueSize": 8.5, "legendSize": 8.5 },
                        "compact": { "tickSize": 7.0, "axisLabelSize": 7.5, "valueSize": 7.0, "legendSize": 7.0 }
                    }
                }
            }
        },
        "defaultTheme": "light",
        "pages": [
            {
                "type": "page",
                "id": "p-xy-lines",
                "root": {
                    "type": "box",
                    "padding": { "top": 12.0, "right": 12.0, "bottom": 12.0, "left": 12.0 },
                    "child": {
                        "type": "chart",
                        "id": "vintage-curves",
                        "spec": {
                            "type": "xyLines",
                            "series": [
                                {
                                    "name": "Cohort 24",
                                    "points": [
                                        { "x": 0.0, "y": 0.0 },
                                        { "x": 4.0, "y": 0.14 },
                                        { "x": 13.0, "y": 0.31 },
                                        { "x": 19.0, "y": 0.42 }
                                    ]
                                },
                                {
                                    "name": "Baseline",
                                    "points": [
                                        { "x": 0.0, "y": 0.0 },
                                        { "x": 4.0, "y": 0.05 },
                                        { "x": 13.0, "y": 0.02 },
                                        { "x": 19.0, "y": 0.0 }
                                    ]
                                }
                            ],
                            "xValueFmt": "{:.0f} mo",
                            "yValueFmt": "{:.1%}",
                            "marks": [
                                { "type": "referenceLine", "axis": "x", "value": 12.0, "label": "1Y" },
                                { "type": "band", "span": { "type": "y", "start": 0.1, "end": 0.2 }, "label": "Band", "labelPlacement": "legend" }
                            ]
                        }
                    }
                }
            },
            {
                "type": "page",
                "id": "p-xy-clipped",
                "root": {
                    "type": "box",
                    "padding": { "top": 12.0, "right": 12.0, "bottom": 12.0, "left": 12.0 },
                    "child": {
                        "type": "chart",
                        "id": "clipped-curves",
                        "spec": {
                            "type": "xyLines",
                            "series": [
                                {
                                    "name": "Diag",
                                    "points": [
                                        { "x": -100.0, "y": -100.0 },
                                        { "x": 200.0, "y": 200.0 }
                                    ]
                                }
                            ],
                            "xLim": { "min": 0.0, "max": 100.0 },
                            "yLim": { "min": 0.0, "max": 100.0 }
                        }
                    }
                }
            }
        ]
    });

    let compiled = crate::compile(&doc.to_string(), &fonts, &images).unwrap();
    assert!(
        compiled.diagnostics().is_empty(),
        "expected clean compile, got {:?}",
        compiled.diagnostics()
    );

    let targets = compiled.targets();
    let chart_node = targets.pages[0]
        .nodes
        .iter()
        .find(|n| n.id == "vintage-curves")
        .expect("expected vintage-curves node");
    let Some(TargetNodeDetail::Chart(ct)) = &chart_node.detail else {
        panic!("expected Chart target detail");
    };
    assert_eq!(ct.preset, "xyLines");
    assert!(ct.categories.is_empty());
    assert_eq!(ct.series, vec!["Cohort 24", "Baseline"]);
    assert_eq!(ct.marks.len(), 2);
    assert_eq!(ct.marks[0].kind, ChartMarkKind::ReferenceLine);
    assert_eq!(ct.marks[1].kind, ChartMarkKind::Band);
    assert_eq!(ct.targets.len(), 4);
    for (idx, name) in [(0, "Cohort 24"), (1, "Baseline")] {
        let entry = &ct.targets[idx];
        assert_eq!(entry.target, ChartTarget::Series { series_index: idx });
        assert_eq!(entry.label.as_deref(), Some(name));
        assert!(entry.has_shape && entry.has_label);
        assert!(entry.rect.is_some());
    }
    assert_eq!(ct.targets[2].target, ChartTarget::Mark { mark_index: 0 });
    assert!(ct.targets[2].rect.is_some());
    assert_eq!(ct.targets[3].target, ChartTarget::Mark { mark_index: 1 });
    assert!(ct.targets[3].rect.is_some());

    let md = compiled
        .to_markdown(
            crate::MarkdownView::Layout,
            &crate::MarkdownOptions::default(),
        )
        .unwrap();
    assert!(
        md.contains("| xyLines | plotBox:") && md.contains("| endLabels: 2"),
        "expected xyLines plotBox and endLabels telemetry in layout markdown:\n{md}"
    );
    assert!(
        md.contains("| clipped"),
        "expected `| clipped` cue for clipped xyLines chart in layout markdown:\n{md}"
    );
}

#[test]
fn lollipop_scenario_5_targets_reports_has_shape_and_dot_rect_including_zero_value_bars() {
    let images = ImageAssets::new();
    let spec = json!({
        "defaultPageSize": { "width": 612.0, "height": 540.0 },
        "defaultTheme": "light",
        "themes": themes_with_chart(),
        "pages": [
            {
                "type": "page",
                "id": "p-lollipop-targets",
                "root": {
                    "type": "stack",
                    "gap": 12.0,
                    "children": [
                        item(json!({
                            "type": "box",
                            "height": 220.0,
                            "child": {
                                "type": "chart",
                                "id": "tb-lolli",
                                "spec": {
                                    "type": "timelineBars",
                                    "style": "lollipop",
                                    "categories": ["Pos", "Zero", "Neg"],
                                    "values": [80.0, 0.0, -35.0],
                                    "showValues": false
                                }
                            }
                        })),
                        item(json!({
                            "type": "box",
                            "height": 220.0,
                            "child": {
                                "type": "chart",
                                "id": "hb-lolli",
                                "spec": {
                                    "type": "horizontalBars",
                                    "style": "lollipop",
                                    "colorMode": "bySign",
                                    "categories": ["Gain", "Flat", "Loss"],
                                    "values": [95.0, 0.0, -40.0],
                                    "showValues": false
                                }
                            }
                        }))
                    ]
                }
            }
        ]
    });

    let doc = compile_doc(&spec, &images);
    assert!(
        doc.diagnostics().is_empty(),
        "unexpected diagnostics: {:?}",
        doc.diagnostics()
    );

    let targets = doc.targets();
    let find_chart = |id: &str| match &targets.pages[0]
        .nodes
        .iter()
        .find(|n| n.id == id)
        .unwrap()
        .detail
    {
        Some(TargetNodeDetail::Chart(ct)) => ct,
        other => panic!("expected ChartTargets for `{id}`, got {other:?}"),
    };

    // Regular dot outer diameter is `2 * (4.0 + 0.375) = 8.75pt`.
    let expected_dot_diameter = 8.75_f32;

    for (chart_id, expected_preset) in
        [("tb-lolli", "timelineBars"), ("hb-lolli", "horizontalBars")]
    {
        let ct = find_chart(chart_id);
        assert_eq!(ct.preset, expected_preset);
        assert_eq!(ct.targets.len(), 3);
        for (idx, entry) in ct.targets.iter().enumerate() {
            assert_eq!(
                entry.target,
                ChartTarget::Bar {
                    category_index: idx
                }
            );
            assert!(
                entry.has_shape,
                "{chart_id} bar {idx} (including val == 0) must report has_shape = true"
            );
            assert!(!entry.has_label, "showValues: false -> has_label = false");
            let rect = entry
                .rect
                .unwrap_or_else(|| panic!("{chart_id} bar {idx} must report a positive rect"));
            assert!(
                rect.width().get() >= expected_dot_diameter - 0.1
                    && rect.height().get() >= expected_dot_diameter - 0.1,
                "{chart_id} bar {idx} rect ({}x{}) must encompass the full dot ({expected_dot_diameter}pt)",
                rect.width().get(),
                rect.height().get()
            );
        }
        // Specifically for bar 1 (`val == 0`, no stem, no label): rect matches the dot bounding box 1:1.
        let zero_rect = ct.targets[1].rect.unwrap();
        assert!(
            (zero_rect.width().get() - expected_dot_diameter).abs() < 0.15
                && (zero_rect.height().get() - expected_dot_diameter).abs() < 0.15,
            "{chart_id} val == 0 dot rect ({}x{}) must match full dot outer diameter ({expected_dot_diameter}pt)",
            zero_rect.width().get(),
            zero_rect.height().get()
        );
    }
}

#[test]
fn phase1_scenario_1_targets_saturates_f32_overflowing_table_rows_and_list_items() {
    let images = ImageAssets::new();
    let mut themes = standard_themes();
    themes["light"]["tableStyles"]["hugePad"] = json!({
        "cellPadding": { "top": 2.0e38, "right": 4.0, "bottom": 4.0, "left": 4.0 },
        "textStyle": "body",
        "headerTextStyle": "headerCell"
    });

    let doc_json = json!({
        "defaultPageSize": { "width": 600.0, "height": 800.0 },
        "themes": themes,
        "defaultTheme": "light",
        "pages": [
            {
                "type": "page",
                "id": "p-table-overflow",
                "root": {
                    "type": "stack",
                    "children": [
                        item(json!({ "type": "box", "height": 2.0e38 })),
                        item(json!({
                            "type": "table",
                            "id": "overflow-table",
                            "tableStyle": "hugePad",
                            "columns": [{ "width": { "type": "fr", "weight": 1.0 } }],
                            "headers": [],
                            "rows": [
                                { "cells": [{ "runs": [{ "type": "text", "text": "Row 0" }] }] },
                                { "cells": [{ "runs": [{ "type": "text", "text": "Row 1" }] }] }
                            ]
                        }))
                    ]
                }
            },
            {
                "type": "page",
                "id": "p-list-overflow",
                "root": {
                    "type": "stack",
                    "children": [
                        item(json!({ "type": "box", "height": 2.0e38 })),
                        item(json!({
                            "type": "list",
                            "id": "overflow-list",
                            "textStyle": "body",
                            "marker": { "type": "disc", "size": 3.0 },
                            "indent": 12.0,
                            "subIndent": 12.0,
                            "itemGap": 2.0e38,
                            "items": [
                                { "runs": [{ "type": "text", "text": "Item 0" }] },
                                { "runs": [{ "type": "text", "text": "Item 1" }] }
                            ]
                        }))
                    ]
                }
            }
        ]
    });

    let doc = compile_doc(&doc_json, &images);
    let targets = doc.targets();

    let table_detail = match &targets.pages[0]
        .nodes
        .iter()
        .find(|n| n.id == "overflow-table")
        .unwrap()
        .detail
    {
        Some(TargetNodeDetail::Table(tbl)) => tbl,
        other => panic!("expected TableTargets, got {other:?}"),
    };
    assert_eq!(table_detail.body_rows.len(), 2);
    assert_eq!(
        table_detail.body_rows[1].rect.y(),
        Pt::MAX,
        "overflowing body_rows[1].rect.y() must saturate to Pt::MAX instead of collapsing to 0.0"
    );

    let list_detail = match &targets.pages[1]
        .nodes
        .iter()
        .find(|n| n.id == "overflow-list")
        .unwrap()
        .detail
    {
        Some(TargetNodeDetail::List(lst)) => lst,
        other => panic!("expected ListTargets, got {other:?}"),
    };
    assert_eq!(list_detail.items.len(), 2);
    assert_eq!(
        list_detail.items[1].rect.y(),
        Pt::MAX,
        "overflowing list items[1].rect.y() must saturate to Pt::MAX instead of collapsing to 0.0"
    );
}

#[test]
fn phase1_scenario_2_targets_reports_rtl_single_and_wrapped_list_item_rects() {
    use crate::test_support::font_fixtures::{
        build_format4_cmap, build_sfnt, build_utf16_name_table, read_sfnt_tables,
        strip_variation_tables,
    };

    let (version, mut tables) = read_sfnt_tables(f10_fonts::DEFAULT_LATIN_FONTS[2].bytes);
    strip_variation_tables(&mut tables);
    tables.retain(|(tag, _)| tag != b"name" && tag != b"cmap");
    tables.push((
        *b"name",
        build_utf16_name_table("Test Arabic", "Regular", "TestArabic-Regular"),
    ));
    tables.push((
        *b"cmap",
        build_format4_cmap(&[
            (0x0020, 3), // space
            (0x0627, 4), // ا (Alef, strong RTL)
            (0x0628, 5), // ب (Beh, strong RTL)
            (0x062A, 6), // ت (Teh, strong RTL)
        ]),
    ));
    let arabic_font_bytes = build_sfnt(version, tables);

    let mut fonts = default_latin_fonts();
    fonts.register(arabic_font_bytes).unwrap();

    let mut themes = standard_themes();
    themes["light"]["fonts"]["arabic"] = json!(["Test Arabic"]);
    themes["light"]["textStyles"]["arabicBody"] = json!({
        "fontRole": "arabic",
        "size": 10.0,
        "weight": 400,
        "leading": 14.0,
        "color": "ink"
    });

    // Short single-line Arabic word and long multi-word Arabic sentence guaranteed to wrap across
    // multiple lines inside the 384pt (400 - 16 indent) tight text column with hanging spaces.
    let single_rtl = "\u{0627}\u{0628}\u{062A}";
    let word = "\u{0627}\u{0628}\u{062A}\u{0627}\u{0628}\u{062A}";
    let wrapped_rtl = std::iter::repeat_n(word, 16).collect::<Vec<_>>().join(" ");

    let doc_json = json!({
        "defaultPageSize": { "width": 500.0, "height": 400.0 },
        "themes": themes,
        "defaultTheme": "light",
        "pages": [
            {
                "type": "page",
                "id": "p-rtl-list",
                "root": {
                    "type": "box",
                    "width": 400.0,
                    "align": "stretch",
                    "child": {
                        "type": "list",
                        "id": "rtl-list",
                        "textStyle": "arabicBody",
                        "marker": { "type": "disc", "size": 3.0 },
                        "indent": 16.0,
                        "subIndent": 16.0,
                        "items": [
                            { "runs": [{ "type": "text", "text": single_rtl }] },
                            { "runs": [{ "type": "text", "text": wrapped_rtl }] }
                        ]
                    }
                }
            }
        ]
    });

    let images = ImageAssets::new();
    let doc = compile(&doc_json.to_string(), &fonts, &images).expect("RTL list must compile");
    assert!(
        doc.diagnostics().is_empty(),
        "unexpected RTL list diagnostics: {:?}",
        doc.diagnostics()
    );

    let targets = doc.targets();
    let list_bound_node = doc
        .doc()
        .nodes()
        .iter()
        .find(|n| n.element_id.as_ref().map(|id| id.as_str()) == Some("rtl-list"))
        .expect("expected rtl-list bound node");
    let laid_out_list = match &doc.layout().node(list_bound_node.id).unwrap().kind {
        crate::compiler::layout::LaidOutNodeKind::List(lst) => lst,
        other => panic!("expected List layout node, got {other:?}"),
    };
    assert!(laid_out_list.items[0].paragraph.is_rtl);
    assert_eq!(laid_out_list.items[0].paragraph.lines.len(), 1);
    assert!(laid_out_list.items[1].paragraph.is_rtl);
    assert!(
        laid_out_list.items[1].paragraph.lines.len() >= 2,
        "expected wrapped multi-line RTL item, got {} lines",
        laid_out_list.items[1].paragraph.lines.len()
    );
    assert!(
        laid_out_list.items[1].paragraph.lines[0].advance
            > laid_out_list.items[1].paragraph.lines[0].visible_advance,
        "expected wrapped RTL line 0 to carry hanging whitespace"
    );

    let list_node = targets.pages[0]
        .nodes
        .iter()
        .find(|n| n.id == "rtl-list")
        .unwrap();
    let list_detail = match &list_node.detail {
        Some(TargetNodeDetail::List(lst)) => lst,
        other => panic!("expected ListTargets, got {other:?}"),
    };
    assert_eq!(list_detail.items.len(), 2);

    // Single-line RTL item must span all the way to the right edge of the 400pt tight box
    // (instead of collapsing near text_origin.x + paragraph.width ~ 34pt).
    let item0_rect = list_detail.items[0].rect;
    let item0_right = item0_rect.right().unwrap().get();
    assert!(
        (item0_right - 400.0).abs() < 1.0,
        "single-line RTL list item right edge ({item0_right}) must reach 400pt container edge"
    );

    // Wrapped multi-line RTL item must also span to the right edge (400pt) without hanging
    // whitespace on line 0 shifting tx1 left of visible glyphs, and have multi-line height.
    let item1_rect = list_detail.items[1].rect;
    let item1_right = item1_rect.right().unwrap().get();
    assert!(
        (item1_right - 400.0).abs() < 1.0,
        "wrapped RTL list item right edge ({item1_right}) must reach 400pt container edge"
    );
    assert!(
        item1_rect.height().get() >= 28.0 - 0.1,
        "wrapped RTL list item height ({}) must cover at least 2 lines (28pt)",
        item1_rect.height().get()
    );
}

#[test]
fn phase1_scenario_3_targets_clips_overhanging_bubble_chart_target_to_plot_box() {
    let images = ImageAssets::new();
    let doc_json = json!({
        "defaultPageSize": { "width": 500.0, "height": 400.0 },
        "themes": themes_with_chart(),
        "defaultTheme": "light",
        "pages": [
            {
                "type": "page",
                "id": "p-bubble-clip",
                "root": {
                    "type": "box",
                    "padding": { "top": 20.0, "right": 20.0, "bottom": 20.0, "left": 20.0 },
                    "child": {
                        "type": "box",
                        "width": 360.0,
                        "height": 240.0,
                        "child": {
                            "type": "chart",
                            "id": "clipped-bubble",
                            "spec": {
                                "type": "bubble",
                                "xLim": { "min": 0.0, "max": 100.0 },
                                "yLim": { "min": 0.0, "max": 100.0 },
                                "series": [
                                    {
                                        "name": "Corner",
                                        "points": [
                                            { "x": 0.0, "y": 100.0, "size": 100.0 },
                                            { "x": 50.0, "y": 50.0, "size": 10.0 }
                                        ]
                                    }
                                ]
                            }
                        }
                    }
                }
            }
        ]
    });

    let doc = compile_doc(&doc_json, &images);
    let targets = doc.targets();
    let chart_node = targets.pages[0]
        .nodes
        .iter()
        .find(|n| n.id == "clipped-bubble")
        .unwrap();
    let chart_detail = match &chart_node.detail {
        Some(TargetNodeDetail::Chart(ct)) => ct,
        other => panic!("expected ChartTargets, got {other:?}"),
    };

    let chart_bound_node = doc
        .doc()
        .nodes()
        .iter()
        .find(|n| n.element_id.as_ref().map(|id| id.as_str()) == Some("clipped-bubble"))
        .expect("expected clipped-bubble bound node");
    let chart_laid_out = doc.layout().node(chart_bound_node.id).unwrap();
    let scene = match &chart_laid_out.kind {
        crate::compiler::layout::LaidOutNodeKind::Chart(scene) => scene.as_ref(),
        other => panic!("expected Chart layout node, got {other:?}"),
    };
    let plot_left = chart_laid_out.rect.x().get() + scene.plot_box.x().get();
    let plot_top = chart_laid_out.rect.y().get() + scene.plot_box.y().get();
    let plot_right = plot_left + scene.plot_box.width().get();
    let plot_bottom = plot_top + scene.plot_box.height().get();
    let plot = [plot_left, plot_top, plot_right, plot_bottom];

    let corner_point = chart_detail
        .targets
        .iter()
        .find(|t| {
            t.target
                == ChartTarget::XyPoint {
                    series_index: 0,
                    point_index: 0,
                }
        })
        .expect("corner XyPoint target must exist");
    let rect = corner_point
        .rect
        .expect("corner XyPoint must have positive clipped rect");

    // Bubble centered at plot_box top-left corner (x=0, y=100) must clip strictly inside plot_box:
    // left == plot_left, top == plot_top, and right/bottom stay within plot_box.
    assert!(
        (rect.x().get() - plot_left).abs() < 1e-3,
        "corner bubble rect.x ({}) must clip flush to plot_box.x ({plot_left})",
        rect.x().get()
    );
    assert!(
        (rect.y().get() - plot_top).abs() < 1e-3,
        "corner bubble rect.y ({}) must clip flush to plot_box.y ({plot_top})",
        rect.y().get()
    );
    assert!(
        rect.right().unwrap().get() <= plot_right + 1e-3
            && rect.bottom().unwrap().get() <= plot_bottom + 1e-3,
        "corner bubble rect ({rect:?}) must not protrude outside plot_box ({plot:?})"
    );

    // Container Series target must likewise stay contained inside plot_box.
    let series_entry = chart_detail
        .targets
        .iter()
        .find(|t| t.target == ChartTarget::Series { series_index: 0 })
        .expect("Series target must exist");
    let srect = series_entry.rect.unwrap();
    assert!(
        srect.x().get() >= plot_left - 1e-3
            && srect.y().get() >= plot_top - 1e-3
            && srect.right().unwrap().get() <= plot_right + 1e-3
            && srect.bottom().unwrap().get() <= plot_bottom + 1e-3,
        "series rect ({srect:?}) must remain inside plot_box ({plot:?})"
    );
}
