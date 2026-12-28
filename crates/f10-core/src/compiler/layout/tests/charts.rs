//! Pass 3 chart boundedness, diagnostic, and error-propagation tests.

use super::*;

fn chart_theme_value() -> Value {
    json!({
        "fontRole": "sans",
        "series": ["accent", "#10b981"],
        "actualColor": "accent",
        "forecastColor": "#93c5fd",
        "positiveColor": "#166534",
        "negativeColor": "#991b1b",
        "mutedBarColor": "#a1a1a1",
        "axisColor": "border",
        "gridColor": "#e2e8f0",
        "labelColor": "ink",
        "mutedLabelColor": "#475569",
        "forecastZoneFill": "#f1f5f9b4",
        "legendCardFill": "#ffffffeb",
        "legendCardBorder": "border",
        "calloutFill": "bg",
        "referenceLineColor": "#64748b",
        "markerHaloColor": "bg",
        "compactThresholds": { "narrowWidth": 300.0, "shortHeight": 190.0 },
        "minPlotSize": { "width": 80.0, "height": 50.0 },
        "typography": {
            "regular": { "tickSize": 8.5, "axisLabelSize": 9.0, "valueSize": 8.5, "legendSize": 8.5 },
            "compact": { "tickSize": 7.0, "axisLabelSize": 7.5, "valueSize": 7.0, "legendSize": 7.0 }
        }
    })
}

fn chart_base_doc(default_w: f32, default_h: f32, pages: Value) -> Value {
    let mut doc = base_doc(default_w, default_h, pages);
    doc["themes"]["light"]["chart"] = chart_theme_value();
    doc
}

#[test]
fn s20_scenario_5_pass3_chart_boundedness_too_small_collisions_and_missing_glyph_block_pdf() {
    let fonts = default_latin_fonts();
    let images = crate::images::ImageAssets::new();
    let sample_chart = |label: &str| {
        json!({
            "type": "chart",
            "label": label,
            "spec": {
                "type": "timelineBars",
                "categories": ["FY22", "FY23", "FY24E"],
                "values": [120.0, 150.0, 190.0],
                "forecastStart": 2,
                "valueFmt": "${:.0f}M"
            }
        })
    };

    // (a) Unbounded `chart` inside `stack` (Vertical), `row` (Horizontal), and `row` inside `stack` (Both):
    // must emit UNBOUNDED_SIZE without cascading CHART_TOO_SMALL, recover unbounded axis to 0pt, and block emit_pdf.
    let unbounded_doc = chart_base_doc(
        400.0,
        300.0,
        json!([
            {
                "type": "page",
                "id": "unbounded-v",
                "root": {
                    "type": "stack",
                    "children": [{ "node": sample_chart("chart-v") }]
                }
            },
            {
                "type": "page",
                "id": "unbounded-h",
                "root": {
                    "type": "row",
                    "children": [{ "node": sample_chart("chart-h") }]
                }
            },
            {
                "type": "page",
                "id": "unbounded-both",
                "root": {
                    "type": "stack",
                    "children": [{
                        "node": {
                            "type": "row",
                            "children": [{ "node": sample_chart("chart-both") }]
                        }
                    }]
                }
            }
        ]),
    );
    let (bound_u, out_u) = layout_value(&unbounded_doc, &fonts);
    assert!(
        !out_u
            .diagnostics
            .iter()
            .any(|d| d.code == DiagnosticCode::ChartTooSmall),
        "UNBOUNDED_SIZE chart must NOT cascade CHART_TOO_SMALL: {:?}",
        out_u.diagnostics
    );
    let u_diags: Vec<&Diagnostic> = out_u
        .diagnostics
        .iter()
        .filter(|d| d.code == DiagnosticCode::UnboundedSize)
        .collect();
    assert_eq!(
        u_diags.len(),
        3,
        "expected 3 UNBOUNDED_SIZE diagnostics: {u_diags:?}"
    );
    assert!(u_diags[0].message.contains("vertical"));
    assert!(u_diags[1].message.contains("horizontal"));
    assert!(u_diags[2].message.contains("both"));

    let v_node = node_by_label(&bound_u, &out_u, "chart-v");
    assert_eq!(v_node.rect.width(), pt(400.0));
    assert_eq!(v_node.rect.height(), Pt::ZERO);
    assert!(matches!(v_node.kind, LaidOutNodeKind::Chart(ref s) if s.primitives.is_empty()));

    let h_node = node_by_label(&bound_u, &out_u, "chart-h");
    assert_eq!(h_node.rect.width(), Pt::ZERO);
    assert_eq!(h_node.rect.height(), pt(300.0));
    assert!(matches!(h_node.kind, LaidOutNodeKind::Chart(ref s) if s.primitives.is_empty()));

    let both_node = node_by_label(&bound_u, &out_u, "chart-both");
    assert_eq!(both_node.rect.width(), Pt::ZERO);
    assert_eq!(both_node.rect.height(), Pt::ZERO);
    assert!(matches!(both_node.kind, LaidOutNodeKind::Chart(ref s) if s.primitives.is_empty()));

    let compiled_u = crate::compile(
        &serde_json::to_string(&unbounded_doc).unwrap(),
        &fonts,
        &images,
    )
    .unwrap();
    assert!(matches!(
        compiled_u.emit_pdf(),
        Err(crate::error::F10Error::EmitBlocked {
            target: crate::error::EmitTarget::Pdf,
            error_count,
        }) if error_count.get() == 3
    ));

    // (b) Bounded chart slot too small for `minPlotSize` (80x50pt) -> CHART_TOO_SMALL + EmitBlocked.
    let small_doc = chart_base_doc(
        400.0,
        300.0,
        json!([{
            "type": "page",
            "root": {
                "type": "box",
                "width": 95.0,
                "height": 65.0,
                "child": sample_chart("tiny-chart")
            }
        }]),
    );
    let (_, out_s) = layout_value(&small_doc, &fonts);
    assert_eq!(out_s.diagnostics.len(), 1);
    assert_eq!(out_s.diagnostics[0].code, DiagnosticCode::ChartTooSmall);
    assert_eq!(out_s.diagnostics[0].severity, Severity::Error);
    assert!(
        out_s.diagnostics[0]
            .message
            .contains("below minimum 80x50pt"),
        "unexpected CHART_TOO_SMALL message: {}",
        out_s.diagnostics[0].message
    );
    let compiled_s =
        crate::compile(&serde_json::to_string(&small_doc).unwrap(), &fonts, &images).unwrap();
    assert!(matches!(
        compiled_s.emit_pdf(),
        Err(crate::error::F10Error::EmitBlocked {
            target: crate::error::EmitTarget::Pdf,
            error_count,
        }) if error_count.get() == 1
    ));

    // (c) Narrow chart overlapping adjacent value labels AND corner `upperRight` legend card collision ->
    // each emits one deterministic CHART_LABEL_COLLISION (Severity::Error) and blocks emit_pdf.
    let collision_doc = chart_base_doc(
        400.0,
        300.0,
        json!([
            {
                "type": "page",
                "id": "adj-collision",
                "root": {
                    "type": "box",
                    "width": 180.0,
                    "height": 160.0,
                    "child": {
                        "type": "chart",
                        "label": "crowded-bars",
                        "spec": {
                            "type": "timelineBars",
                            "categories": ["A", "B", "C", "D", "E", "F", "G", "H"],
                            "values": [123456.0, 123456.0, 123456.0, 123456.0, 123456.0, 123456.0, 123456.0, 123456.0],
                            "valueFmt": "${:,.2f}",
                            "legendLoc": "none"
                        }
                    }
                }
            },
            {
                "type": "page",
                "id": "legend-collision",
                "root": {
                    "type": "box",
                    "width": 240.0,
                    "height": 160.0,
                    "child": {
                        "type": "chart",
                        "label": "legend-overlap",
                        "spec": {
                            "type": "timelineBars",
                            "categories": ["Q1", "Q2"],
                            "values": [10.0, 88.0],
                            "forecastStart": 1,
                            "actualLabel": "Actual Series",
                            "forecastLabel": "Forecast Series",
                            "valueFmt": "${:.0f}M",
                            "yLim": { "min": 0.0, "max": 100.0 },
                            "legendLoc": "upperRight"
                        }
                    }
                }
            }
        ]),
    );
    let (_, out_c) = layout_value(&collision_doc, &fonts);
    assert_eq!(out_c.diagnostics.len(), 2, "got {:?}", out_c.diagnostics);
    for d in &out_c.diagnostics {
        assert_eq!(d.code, DiagnosticCode::ChartLabelCollision);
        assert_eq!(d.severity, Severity::Error);
    }
    let compiled_c = crate::compile(
        &serde_json::to_string(&collision_doc).unwrap(),
        &fonts,
        &images,
    )
    .unwrap();
    assert!(matches!(
        compiled_c.emit_pdf(),
        Err(crate::error::F10Error::EmitBlocked {
            target: crate::error::EmitTarget::Pdf,
            error_count,
        }) if error_count.get() == 2
    ));

    // (d) Unmapped CJK characters across categories/valueFmt/axisLabel under Latin-only font ->
    // deduplicated MISSING_GLYPH (Severity::Error) blocking emit_pdf.
    let missing_glyph_doc = chart_base_doc(
        420.0,
        240.0,
        json!([{
            "type": "page",
            "root": {
                "type": "chart",
                "label": "cjk-missing",
                "spec": {
                    "type": "timelineBars",
                    "categories": ["中文", "中文"],
                    "values": [10.0, 20.0],
                    "axisLabel": "收入",
                    "valueFmt": "{:.0f}元",
                    "legendLoc": "none"
                }
            }
        }]),
    );
    let (_, out_mg) = layout_value(&missing_glyph_doc, &fonts);
    assert_eq!(out_mg.diagnostics.len(), 1, "got {:?}", out_mg.diagnostics);
    assert_eq!(out_mg.diagnostics[0].code, DiagnosticCode::MissingGlyph);
    assert_eq!(out_mg.diagnostics[0].severity, Severity::Error);
    assert!(
        out_mg.diagnostics[0].message.starts_with("missing glyphs:"),
        "expected deduplicated missing glyphs message, got `{}`",
        out_mg.diagnostics[0].message
    );
    for codepoint in ["U+4E2D", "U+6587", "U+6536", "U+5165", "U+5143"] {
        assert_eq!(
            out_mg.diagnostics[0].message.matches(codepoint).count(),
            1,
            "expected deduplicated `{codepoint}` once in `{}`",
            out_mg.diagnostics[0].message
        );
    }
    let compiled_mg = crate::compile(
        &serde_json::to_string(&missing_glyph_doc).unwrap(),
        &fonts,
        &images,
    )
    .unwrap();
    assert!(matches!(
        compiled_mg.emit_pdf(),
        Err(crate::error::F10Error::EmitBlocked {
            target: crate::error::EmitTarget::Pdf,
            error_count,
        }) if error_count.get() == 1
    ));
}

#[test]
fn s20_regression_pass3_chart_error_propagates_invalid_chart_instead_of_swallowing() {
    let fonts = default_latin_fonts();
    let doc = chart_base_doc(
        400.0,
        300.0,
        json!([{
            "type": "page",
            "root": {
                "type": "box",
                "child": {
                    "type": "chart",
                    "label": "broken-chart",
                    "spec": {
                        "type": "timelineBars",
                        "categories": ["FY22", "FY23"],
                        "values": [10.0, 20.0]
                    }
                }
            }
        }]),
    );

    // Mutate the bound chart node to force an internal `ChartError` in `render_chart` during Pass 3.
    let mut bound = bind_value(&doc, &fonts);
    let BoundNode::Chart(ref mut bound_chart) = bound.nodes_mut()[1].kind else {
        panic!("expected BoundNode::Chart at node 1");
    };
    let crate::charts::ChartRenderSpec::TimelineBars(ref mut tb) = bound_chart.spec else {
        panic!("expected ChartRenderSpec::TimelineBars");
    };
    tb.values.pop();

    let err = layout_document(&bound, &fonts).unwrap_err();
    assert_eq!(err.code(), crate::error::ErrorCode::InvalidChart);
    assert_eq!(err.ast_path(), Some("pages[0].root.child"));
    assert!(matches!(err, crate::error::F10Error::InvalidChart { .. }));
}

#[test]
fn stacked_timeline_bars_pass3_unbounded_recovery_and_chart_error_propagation() {
    let fonts = default_latin_fonts();
    let images = crate::images::ImageAssets::new();

    let unbounded_doc = chart_base_doc(
        400.0,
        300.0,
        json!([{
            "type": "page",
            "root": {
                "type": "stack",
                "children": [{
                    "node": {
                        "type": "chart",
                        "label": "unbounded-stacked",
                        "spec": {
                            "type": "stackedTimelineBars",
                            "categories": ["Q1", "Q2"],
                            "series": [{ "name": "A", "values": [10.0, 20.0] }]
                        }
                    }
                }]
            }
        }]),
    );
    let compiled = crate::compile(
        &serde_json::to_string(&unbounded_doc).unwrap(),
        &fonts,
        &images,
    )
    .unwrap();
    assert!(
        compiled
            .diagnostics()
            .iter()
            .any(|d| d.code == DiagnosticCode::UnboundedSize)
    );
    assert!(
        !compiled
            .diagnostics()
            .iter()
            .any(|d| d.code == DiagnosticCode::ChartTooSmall)
    );

    let bounded_doc = chart_base_doc(
        400.0,
        300.0,
        json!([{
            "type": "page",
            "root": {
                "type": "box",
                "child": {
                    "type": "chart",
                    "label": "broken-stacked",
                    "spec": {
                        "type": "stackedTimelineBars",
                        "categories": ["Q1", "Q2"],
                        "series": [{ "name": "A", "values": [10.0, 20.0] }]
                    }
                }
            }
        }]),
    );
    let mut bound = bind_value(&bounded_doc, &fonts);
    let BoundNode::Chart(ref mut bound_chart) = bound.nodes_mut()[1].kind else {
        panic!("expected BoundNode::Chart");
    };
    let crate::charts::ChartRenderSpec::StackedTimelineBars(ref mut stb) = bound_chart.spec else {
        panic!("expected StackedTimelineBars");
    };
    stb.series[0].values.pop();
    let err = layout_document(&bound, &fonts).unwrap_err();
    assert_eq!(err.code(), crate::error::ErrorCode::InvalidChart);
    assert_eq!(err.ast_path(), Some("pages[0].root.child"));
}

#[test]
fn grouped_bars_pass3_unbounded_recovery_and_chart_error_propagation() {
    let fonts = default_latin_fonts();
    let images = crate::images::ImageAssets::new();

    let unbounded_doc = chart_base_doc(
        400.0,
        300.0,
        json!([{
            "type": "page",
            "root": {
                "type": "stack",
                "children": [{
                    "node": {
                        "type": "chart",
                        "label": "unbounded-grouped",
                        "spec": {
                            "type": "groupedBars",
                            "categories": ["Q1", "Q2"],
                            "series": [{ "name": "A", "values": [10.0, 20.0] }]
                        }
                    }
                }]
            }
        }]),
    );
    let compiled = crate::compile(
        &serde_json::to_string(&unbounded_doc).unwrap(),
        &fonts,
        &images,
    )
    .unwrap();
    assert!(
        compiled
            .diagnostics()
            .iter()
            .any(|d| d.code == DiagnosticCode::UnboundedSize)
    );
    assert!(
        !compiled
            .diagnostics()
            .iter()
            .any(|d| d.code == DiagnosticCode::ChartTooSmall)
    );

    let bounded_doc = chart_base_doc(
        400.0,
        300.0,
        json!([{
            "type": "page",
            "root": {
                "type": "box",
                "child": {
                    "type": "chart",
                    "label": "broken-grouped",
                    "spec": {
                        "type": "groupedBars",
                        "categories": ["Q1", "Q2"],
                        "series": [{ "name": "A", "values": [10.0, 20.0] }]
                    }
                }
            }
        }]),
    );
    let mut bound = bind_value(&bounded_doc, &fonts);
    let BoundNode::Chart(ref mut bound_chart) = bound.nodes_mut()[1].kind else {
        panic!("expected BoundNode::Chart");
    };
    let crate::charts::ChartRenderSpec::GroupedBars(ref mut gb) = bound_chart.spec else {
        panic!("expected GroupedBars");
    };
    gb.series[0].values.pop();
    let err = layout_document(&bound, &fonts).unwrap_err();
    assert_eq!(err.code(), crate::error::ErrorCode::InvalidChart);
    assert_eq!(err.ast_path(), Some("pages[0].root.child"));
}

#[test]
fn c02_variance_bridge_pass3_unbounded_recovery_and_chart_error_propagation() {
    let fonts = default_latin_fonts();
    let images = crate::images::ImageAssets::new();

    let unbounded_doc = chart_base_doc(
        400.0,
        300.0,
        json!([{
            "type": "page",
            "root": {
                "type": "stack",
                "children": [{
                    "node": {
                        "type": "chart",
                        "label": "unbounded-bridge",
                        "spec": {
                            "type": "varianceBridge",
                            "steps": [
                                { "label": "FY25", "kind": "total", "value": 100.0 },
                                { "label": "Delta", "kind": "delta", "value": 20.0 }
                            ]
                        }
                    }
                }]
            }
        }]),
    );
    let compiled = crate::compile(
        &serde_json::to_string(&unbounded_doc).unwrap(),
        &fonts,
        &images,
    )
    .unwrap();
    assert!(
        compiled
            .diagnostics()
            .iter()
            .any(|d| d.code == DiagnosticCode::UnboundedSize)
    );
    assert!(
        !compiled
            .diagnostics()
            .iter()
            .any(|d| d.code == DiagnosticCode::ChartTooSmall)
    );

    let bounded_doc = chart_base_doc(
        400.0,
        300.0,
        json!([{
            "type": "page",
            "root": {
                "type": "box",
                "child": {
                    "type": "chart",
                    "label": "broken-bridge",
                    "spec": {
                        "type": "varianceBridge",
                        "steps": [{ "label": "FY25", "kind": "total", "value": 100.0 }]
                    }
                }
            }
        }]),
    );
    let mut bound = bind_value(&bounded_doc, &fonts);
    let BoundNode::Chart(ref mut bound_chart) = bound.nodes_mut()[1].kind else {
        panic!("expected BoundNode::Chart");
    };
    let crate::charts::ChartRenderSpec::VarianceBridge(ref mut vb) = bound_chart.spec else {
        panic!("expected VarianceBridge");
    };
    vb.steps.clear();
    let err = layout_document(&bound, &fonts).unwrap_err();
    assert_eq!(err.code(), crate::error::ErrorCode::InvalidChart);
    assert_eq!(err.ast_path(), Some("pages[0].root.child"));
}

#[test]
fn c03_scenario_9_horizontal_bars_unbounded_recovery_and_chart_error_propagation() {
    let fonts = default_latin_fonts();
    let images = crate::images::ImageAssets::new();

    for (label, spec_json) in [
        (
            "unbounded-hb",
            json!({
                "type": "horizontalBars",
                "categories": ["A", "B"],
                "values": [40.0, 80.0]
            }),
        ),
        (
            "unbounded-ghb",
            json!({
                "type": "groupedHorizontalBars",
                "categories": ["A", "B"],
                "series": [{ "name": "S", "values": [40.0, 80.0] }]
            }),
        ),
    ] {
        let unbounded_doc = chart_base_doc(
            400.0,
            300.0,
            json!([{
                "type": "page",
                "root": {
                    "type": "stack",
                    "children": [{
                        "node": { "type": "chart", "label": label, "spec": spec_json }
                    }]
                }
            }]),
        );
        let compiled = crate::compile(
            &serde_json::to_string(&unbounded_doc).unwrap(),
            &fonts,
            &images,
        )
        .unwrap();
        assert!(
            compiled
                .diagnostics()
                .iter()
                .any(|d| d.code == DiagnosticCode::UnboundedSize),
            "{label}: expected UNBOUNDED_SIZE"
        );
        assert!(
            !compiled
                .diagnostics()
                .iter()
                .any(|d| d.code == DiagnosticCode::ChartTooSmall),
            "{label}: must not cascade CHART_TOO_SMALL"
        );
    }

    // Mutated invalid HorizontalBars BoundChart propagates as F10Error::InvalidChart.
    let hb_doc = chart_base_doc(
        400.0,
        300.0,
        json!([{
            "type": "page",
            "root": {
                "type": "box",
                "child": {
                    "type": "chart",
                    "spec": { "type": "horizontalBars", "categories": ["A"], "values": [10.0] }
                }
            }
        }]),
    );
    let mut hb_bound = bind_value(&hb_doc, &fonts);
    let BoundNode::Chart(ref mut bc) = hb_bound.nodes_mut()[1].kind else {
        panic!("expected Chart");
    };
    let crate::charts::ChartRenderSpec::HorizontalBars(ref mut hb) = bc.spec else {
        panic!("expected HorizontalBars");
    };
    hb.highlight_index = Some(5);
    let err = layout_document(&hb_bound, &fonts).unwrap_err();
    assert_eq!(err.code(), crate::error::ErrorCode::InvalidChart);
    assert_eq!(err.ast_path(), Some("pages[0].root.child"));

    // Mutated invalid GroupedHorizontalBars BoundChart propagates as F10Error::InvalidChart.
    let ghb_doc = chart_base_doc(
        400.0,
        300.0,
        json!([{
            "type": "page",
            "root": {
                "type": "box",
                "child": {
                    "type": "chart",
                    "spec": {
                        "type": "groupedHorizontalBars",
                        "categories": ["A"],
                        "series": [{ "name": "S", "values": [10.0] }]
                    }
                }
            }
        }]),
    );
    let mut ghb_bound = bind_value(&ghb_doc, &fonts);
    let BoundNode::Chart(ref mut bc) = ghb_bound.nodes_mut()[1].kind else {
        panic!("expected Chart");
    };
    let crate::charts::ChartRenderSpec::GroupedHorizontalBars(ref mut ghb) = bc.spec else {
        panic!("expected GroupedHorizontalBars");
    };
    ghb.series.clear();
    let err = layout_document(&ghb_bound, &fonts).unwrap_err();
    assert_eq!(err.code(), crate::error::ErrorCode::InvalidChart);
    assert_eq!(err.ast_path(), Some("pages[0].root.child"));
}

#[test]
fn c04_scenario_8_football_field_unbounded_recovery_and_chart_error_propagation() {
    let fonts = default_latin_fonts();
    let images = crate::images::ImageAssets::new();

    let unbounded_doc = chart_base_doc(
        400.0,
        300.0,
        json!([{
            "type": "page",
            "root": {
                "type": "stack",
                "children": [{
                    "node": {
                        "type": "chart",
                        "label": "unbounded-ff",
                        "spec": {
                            "type": "footballField",
                            "ranges": [{ "label": "DCF", "low": 100.0, "high": 150.0 }]
                        }
                    }
                }]
            }
        }]),
    );
    let compiled = crate::compile(
        &serde_json::to_string(&unbounded_doc).unwrap(),
        &fonts,
        &images,
    )
    .unwrap();
    assert!(
        compiled
            .diagnostics()
            .iter()
            .any(|d| d.code == DiagnosticCode::UnboundedSize)
    );
    assert!(
        !compiled
            .diagnostics()
            .iter()
            .any(|d| d.code == DiagnosticCode::ChartTooSmall)
    );

    // Mutated invalid FootballField BoundChart propagates as F10Error::InvalidChart.
    let ff_doc = chart_base_doc(
        400.0,
        300.0,
        json!([{
            "type": "page",
            "root": {
                "type": "box",
                "child": {
                    "type": "chart",
                    "spec": {
                        "type": "footballField",
                        "ranges": [{ "label": "DCF", "low": 100.0, "high": 150.0 }]
                    }
                }
            }
        }]),
    );
    let mut ff_bound = bind_value(&ff_doc, &fonts);
    let BoundNode::Chart(ref mut bc) = ff_bound.nodes_mut()[1].kind else {
        panic!("expected Chart");
    };
    let crate::charts::ChartRenderSpec::FootballField(ref mut ff) = bc.spec else {
        panic!("expected FootballField");
    };
    let crate::charts::FootballFieldMode::Uniform { ref mut ranges, .. } = ff.mode else {
        panic!("expected Uniform");
    };
    ranges[0].low = 200.0;
    let err = layout_document(&ff_bound, &fonts).unwrap_err();
    assert_eq!(err.code(), crate::error::ErrorCode::InvalidChart);
    assert_eq!(err.ast_path(), Some("pages[0].root.child"));

    // Mutated invalid Diverging FootballField BoundChart also propagates as F10Error::InvalidChart.
    let div_doc = chart_base_doc(
        400.0,
        300.0,
        json!([{
            "type": "page",
            "root": {
                "type": "box",
                "child": {
                    "type": "chart",
                    "spec": {
                        "type": "footballField",
                        "colorMode": "diverging",
                        "ranges": [{ "label": "WACC", "low": 100.0, "high": 150.0, "midpoint": 125.0 }]
                    }
                }
            }
        }]),
    );
    let mut div_bound = bind_value(&div_doc, &fonts);
    let BoundNode::Chart(ref mut bc) = div_bound.nodes_mut()[1].kind else {
        panic!("expected Chart");
    };
    let crate::charts::ChartRenderSpec::FootballField(ref mut ff) = bc.spec else {
        panic!("expected FootballField");
    };
    let crate::charts::FootballFieldMode::Diverging { ref mut ranges, .. } = ff.mode else {
        panic!("expected Diverging");
    };
    ranges[0].midpoint = 180.0;
    let err = layout_document(&div_bound, &fonts).unwrap_err();
    assert_eq!(err.code(), crate::error::ErrorCode::InvalidChart);
    assert_eq!(err.ast_path(), Some("pages[0].root.child"));
}

#[test]
fn c08_scenario_9_scatter_and_bubble_unbounded_too_small_emit_blocked_and_error_propagation() {
    let fonts = default_latin_fonts();
    let images = crate::images::ImageAssets::new();

    for (label, spec_json) in [
        (
            "unbounded-sc",
            json!({
                "type": "scatter",
                "series": [{ "name": "S", "points": [{ "x": 1.0, "y": 2.0 }] }]
            }),
        ),
        (
            "unbounded-bb",
            json!({
                "type": "bubble",
                "series": [{ "name": "B", "points": [{ "x": 1.0, "y": 2.0, "size": 10.0 }] }]
            }),
        ),
    ] {
        let unbounded_doc = chart_base_doc(
            400.0,
            300.0,
            json!([{
                "type": "page",
                "root": {
                    "type": "stack",
                    "children": [{
                        "node": { "type": "chart", "label": label, "spec": spec_json }
                    }]
                }
            }]),
        );
        let compiled = crate::compile(
            &serde_json::to_string(&unbounded_doc).unwrap(),
            &fonts,
            &images,
        )
        .unwrap();
        assert!(
            compiled
                .diagnostics()
                .iter()
                .any(|d| d.code == DiagnosticCode::UnboundedSize),
            "{label}: expected UNBOUNDED_SIZE"
        );
        assert!(
            !compiled
                .diagnostics()
                .iter()
                .any(|d| d.code == DiagnosticCode::ChartTooSmall),
            "{label}: must not cascade CHART_TOO_SMALL"
        );
    }

    // End-to-end Scenario 9: undersized bubble with missing glyphs emits both diagnostics and blocks PDF emit.
    let tiny_doc = chart_base_doc(
        400.0,
        300.0,
        json!([{
            "type": "page",
            "root": {
                "type": "box",
                "width": 60.0,
                "height": 40.0,
                "child": {
                    "type": "chart",
                    "label": "tiny-bubble",
                    "spec": {
                        "type": "bubble",
                        "series": [{
                            "name": "S \u{4E2D}",
                            "points": [{ "x": 1.0, "y": 2.0, "size": 10.0, "label": "P \u{6587}" }]
                        }],
                        "sizeLabel": "Sz \u{5B57}"
                    }
                }
            }
        }]),
    );
    let compiled =
        crate::compile(&serde_json::to_string(&tiny_doc).unwrap(), &fonts, &images).unwrap();
    assert!(
        compiled
            .diagnostics()
            .iter()
            .any(|d| d.code == DiagnosticCode::ChartTooSmall)
    );
    assert!(
        compiled
            .diagnostics()
            .iter()
            .any(|d| d.code == DiagnosticCode::MissingGlyph)
    );
    assert_eq!(
        compiled.emit_pdf().unwrap_err().code(),
        crate::error::ErrorCode::EmitBlocked
    );

    // Mutated invalid BoundChart propagates InvalidChart.
    let bb_doc = chart_base_doc(
        400.0,
        300.0,
        json!([{
            "type": "page",
            "root": {
                "type": "box",
                "child": {
                    "type": "chart",
                    "spec": {
                        "type": "bubble",
                        "series": [{ "name": "B", "points": [{ "x": 1.0, "y": 2.0, "size": 10.0 }] }]
                    }
                }
            }
        }]),
    );
    let mut bb_bound = bind_value(&bb_doc, &fonts);
    let BoundNode::Chart(ref mut bc) = bb_bound.nodes_mut()[1].kind else {
        panic!("expected Chart");
    };
    let crate::charts::ChartRenderSpec::Bubble(ref mut bb) = bc.spec else {
        panic!("expected Bubble");
    };
    bb.series[0].points[0].size = 0.0;
    let err = layout_document(&bb_bound, &fonts).unwrap_err();
    assert_eq!(err.code(), crate::error::ErrorCode::InvalidChart);
    assert_eq!(err.ast_path(), Some("pages[0].root.child"));
}

#[test]
fn stacked_horizontal_bars_and_segment_labels_full_compile_emit_markdown_and_error_recovery() {
    let fonts = default_latin_fonts();
    let images = crate::images::ImageAssets::new();

    // 1. Clean full `compile()` + `to_markdown("layout")` + bit-for-bit deterministic `emit_pdf()`
    //    covering both `stackedHorizontalBars` (Scenario 7 marks + segmentLabels: "fit") and
    //    `stackedTimelineBars` (Scenario 8 lineOverlay + segmentLabels: "fit").
    let full_doc = chart_base_doc(
        640.0,
        420.0,
        json!([
            {
                "type": "page",
                "id": "p-shb",
                "root": {
                    "type": "box",
                    "padding": { "top": 24.0, "right": 24.0, "bottom": 24.0, "left": 24.0 },
                    "child": {
                        "type": "chart",
                        "label": "budget-split",
                        "spec": {
                            "type": "stackedHorizontalBars",
                            "categories": ["Engineering", "Go-to-Market", "Operations"],
                            "series": [
                                { "name": "Core", "values": [0.58, 0.45, 0.65], "color": "#1e3a8a" },
                                { "name": "Growth", "values": [0.40, 0.55, 0.35], "color": "#facc15" },
                                { "name": "Reserve", "values": [0.02, 0.0, 0.0], "color": "#0d9488" }
                            ],
                            "axisLabel": "Share of Budget",
                            "valueFmt": "{:.0%}",
                            "xLim": { "min": 0.0, "max": 1.0 },
                            "showTotals": false,
                            "segmentLabels": "fit",
                            "legendLoc": "top",
                            "marks": [
                                { "type": "referenceLine", "value": 0.5, "label": "50%" },
                                { "type": "callout", "categoryIndex": 0, "value": 0.29, "text": "Core focus" }
                            ]
                        }
                    }
                }
            },
            {
                "type": "page",
                "id": "p-stb",
                "root": {
                    "type": "box",
                    "padding": { "top": 24.0, "right": 24.0, "bottom": 24.0, "left": 24.0 },
                    "child": {
                        "type": "chart",
                        "label": "vertical-mix",
                        "spec": {
                            "type": "stackedTimelineBars",
                            "categories": ["FY24", "FY25", "FY26E"],
                            "series": [
                                { "name": "Core", "values": [50.0, 60.0, 70.0], "color": "#1e3a8a" },
                                { "name": "Cloud", "values": [30.0, 35.0, 45.0], "color": "#facc15" }
                            ],
                            "valueFmt": "{:.0f}",
                            "yLim": { "min": 0.0, "max": 140.0 },
                            "showTotals": true,
                            "segmentLabels": "fit",
                            "marks": [
                                {
                                    "type": "lineOverlay",
                                    "values": [25.0, null, 35.0],
                                    "axis": { "type": "primary" },
                                    "label": "Floor"
                                }
                            ]
                        }
                    }
                }
            }
        ]),
    );
    let spec_json = serde_json::to_string(&full_doc).unwrap();
    let compiled_a = crate::compile(&spec_json, &fonts, &images).unwrap();
    let compiled_b = crate::compile(&spec_json, &fonts, &images).unwrap();
    assert!(
        compiled_a.diagnostics().is_empty(),
        "expected zero diagnostics: {:?}",
        compiled_a.diagnostics()
    );
    let md = compiled_a
        .to_markdown(
            crate::MarkdownView::Layout,
            &crate::MarkdownOptions::default(),
        )
        .unwrap();
    assert!(
        md.contains("stackedHorizontalBars"),
        "expected layout markdown to report stackedHorizontalBars:\n{md}"
    );
    assert!(
        md.contains("stackedTimelineBars"),
        "expected layout markdown to report stackedTimelineBars:\n{md}"
    );
    let pdf_a = compiled_a.emit_pdf().unwrap();
    let pdf_b = compiled_b.emit_pdf().unwrap();
    assert!(pdf_a.starts_with(b"%PDF-1.7"));
    assert_eq!(pdf_a, pdf_b);

    // 2. Unbounded container emits UNBOUNDED_SIZE without CHART_TOO_SMALL.
    let unbounded_doc = chart_base_doc(
        400.0,
        300.0,
        json!([{
            "type": "page",
            "root": {
                "type": "stack",
                "children": [{
                    "node": {
                        "type": "chart",
                        "label": "unbounded-shb",
                        "spec": {
                            "type": "stackedHorizontalBars",
                            "categories": ["A"],
                            "series": [{ "name": "S", "values": [10.0] }]
                        }
                    }
                }]
            }
        }]),
    );
    let compiled_unbounded = crate::compile(
        &serde_json::to_string(&unbounded_doc).unwrap(),
        &fonts,
        &images,
    )
    .unwrap();
    assert!(
        compiled_unbounded
            .diagnostics()
            .iter()
            .any(|d| d.code == DiagnosticCode::UnboundedSize)
    );
    assert!(
        !compiled_unbounded
            .diagnostics()
            .iter()
            .any(|d| d.code == DiagnosticCode::ChartTooSmall)
    );

    // 3. Mutated invalid StackedHorizontalBars BoundChart propagates F10Error::InvalidChart.
    let shb_doc = chart_base_doc(
        400.0,
        300.0,
        json!([{
            "type": "page",
            "root": {
                "type": "box",
                "child": {
                    "type": "chart",
                    "spec": {
                        "type": "stackedHorizontalBars",
                        "categories": ["A"],
                        "series": [{ "name": "S", "values": [10.0] }]
                    }
                }
            }
        }]),
    );
    let mut shb_bound = bind_value(&shb_doc, &fonts);
    let BoundNode::Chart(ref mut bc) = shb_bound.nodes_mut()[1].kind else {
        panic!("expected Chart");
    };
    let crate::charts::ChartRenderSpec::StackedHorizontalBars(ref mut shb) = bc.spec else {
        panic!("expected StackedHorizontalBars");
    };
    shb.series.clear();
    let err = layout_document(&shb_bound, &fonts).unwrap_err();
    assert_eq!(err.code(), crate::error::ErrorCode::InvalidChart);
    assert_eq!(err.ast_path(), Some("pages[0].root.child"));
}

#[test]
fn c10_scenario_9_pie_and_donut_pass3_unbounded_too_small_collision_and_error_propagation() {
    let fonts = default_latin_fonts();
    let images = crate::images::ImageAssets::new();

    // 1. Unbounded pie & donut recover without cascading CHART_TOO_SMALL and block emit.
    let unbounded_doc = chart_base_doc(
        400.0,
        300.0,
        json!([{
            "type": "page",
            "id": "unbounded-polar",
            "root": {
                "type": "stack",
                "children": [
                    {
                        "node": {
                            "type": "chart",
                            "label": "unbounded-pie",
                            "spec": {
                                "type": "pie",
                                "slices": [{ "label": "A", "value": 60.0 }, { "label": "B", "value": 40.0 }]
                            }
                        }
                    },
                    {
                        "node": {
                            "type": "chart",
                            "label": "unbounded-donut",
                            "spec": {
                                "type": "donut",
                                "slices": [{ "label": "A", "value": 60.0 }, { "label": "B", "value": 40.0 }],
                                "centerValue": "$100M"
                            }
                        }
                    }
                ]
            }
        }]),
    );
    let compiled_u = crate::compile(
        &serde_json::to_string(&unbounded_doc).unwrap(),
        &fonts,
        &images,
    )
    .unwrap();
    assert_eq!(compiled_u.diagnostics().len(), 2);
    assert!(
        compiled_u
            .diagnostics()
            .iter()
            .all(|d| d.code == DiagnosticCode::UnboundedSize)
    );
    assert!(matches!(
        compiled_u.emit_pdf(),
        Err(crate::error::F10Error::EmitBlocked {
            target: crate::error::EmitTarget::Pdf,
            error_count,
        }) if error_count.get() == 2
    ));
    #[cfg(feature = "pptx")]
    assert!(matches!(
        compiled_u.emit_pptx(&crate::PptxOptions::default()),
        Err(crate::error::F10Error::EmitBlocked {
            target: crate::error::EmitTarget::Pptx,
            error_count,
        }) if error_count.get() == 2
    ));

    // 2. Tiny pie -> CHART_TOO_SMALL; overflowing donut center -> CHART_LABEL_COLLISION.
    let diag_doc = chart_base_doc(
        400.0,
        300.0,
        json!([
            {
                "type": "page",
                "id": "tiny-pie",
                "root": {
                    "type": "box",
                    "width": 75.0,
                    "height": 55.0,
                    "child": {
                        "type": "chart",
                        "label": "small-pie",
                        "spec": {
                            "type": "pie",
                            "slices": [{ "label": "Core", "value": 100.0 }]
                        }
                    }
                }
            },
            {
                "type": "page",
                "id": "center-overflow",
                "root": {
                    "type": "box",
                    "width": 260.0,
                    "height": 180.0,
                    "child": {
                        "type": "chart",
                        "label": "overflow-donut",
                        "spec": {
                            "type": "donut",
                            "slices": [{ "label": "Core", "value": 60.0 }, { "label": "Other", "value": 40.0 }],
                            "innerRadiusRatio": 0.25,
                            "centerValue": "$999,999,999.99M",
                            "centerLabel": "Way Too Wide Center Subtitle"
                        }
                    }
                }
            }
        ]),
    );
    let compiled_d =
        crate::compile(&serde_json::to_string(&diag_doc).unwrap(), &fonts, &images).unwrap();
    assert_eq!(compiled_d.diagnostics().len(), 2);
    assert_eq!(
        compiled_d.diagnostics()[0].code,
        DiagnosticCode::ChartTooSmall
    );
    assert_eq!(
        compiled_d.diagnostics()[1].code,
        DiagnosticCode::ChartLabelCollision
    );

    // 3. Mutated invalid BoundChart propagates F10Error::InvalidChart cleanly.
    let pie_doc = chart_base_doc(
        400.0,
        300.0,
        json!([{
            "type": "page",
            "root": {
                "type": "box",
                "child": {
                    "type": "chart",
                    "spec": {
                        "type": "pie",
                        "slices": [{ "label": "A", "value": 10.0 }]
                    }
                }
            }
        }]),
    );
    let mut pie_bound = bind_value(&pie_doc, &fonts);
    let BoundNode::Chart(ref mut bc) = pie_bound.nodes_mut()[1].kind else {
        panic!("expected Chart");
    };
    let crate::charts::ChartRenderSpec::Pie(ref mut pie) = bc.spec else {
        panic!("expected Pie");
    };
    pie.slices.clear();
    let err = layout_document(&pie_bound, &fonts).unwrap_err();
    assert_eq!(err.code(), crate::error::ErrorCode::InvalidChart);
    assert_eq!(err.ast_path(), Some("pages[0].root.child"));
}

#[test]
fn c11_stacked_area_pass3_layout_unbounded_too_small_collision_and_error_propagation() {
    let fonts = default_latin_fonts();
    let images = crate::images::ImageAssets::new();

    // 1. Unbounded `stackedArea` inside `stack` recovers to 0pt height without cascading
    //    `CHART_TOO_SMALL`, and blocks both PDF and PPTX emission.
    let unbounded_doc = chart_base_doc(
        440.0,
        300.0,
        json!([{
            "type": "page",
            "id": "unbounded-area",
            "root": {
                "type": "stack",
                "children": [{
                    "node": {
                        "type": "chart",
                        "label": "unbounded-stacked-area",
                        "spec": {
                            "type": "stackedArea",
                            "categories": ["Q1", "Q2", "Q3"],
                            "series": [
                                { "name": "Core", "values": [40.0, 45.0, 50.0] },
                                { "name": "Cloud", "values": [20.0, 30.0, 40.0] }
                            ]
                        }
                    }
                }]
            }
        }]),
    );
    let (bound_u, out_u) = layout_value(&unbounded_doc, &fonts);
    assert_eq!(out_u.diagnostics.len(), 1);
    assert_eq!(out_u.diagnostics[0].code, DiagnosticCode::UnboundedSize);
    let area_node = node_by_label(&bound_u, &out_u, "unbounded-stacked-area");
    assert_eq!(area_node.rect.width(), pt(440.0));
    assert_eq!(area_node.rect.height(), Pt::ZERO);
    assert!(matches!(area_node.kind, LaidOutNodeKind::Chart(ref s) if s.primitives.is_empty()));

    let compiled_u = crate::compile(
        &serde_json::to_string(&unbounded_doc).unwrap(),
        &fonts,
        &images,
    )
    .unwrap();
    assert!(matches!(
        compiled_u.emit_pdf(),
        Err(crate::error::F10Error::EmitBlocked {
            target: crate::error::EmitTarget::Pdf,
            error_count,
        }) if error_count.get() == 1
    ));
    #[cfg(feature = "pptx")]
    assert!(matches!(
        compiled_u.emit_pptx(&crate::PptxOptions::default()),
        Err(crate::error::F10Error::EmitBlocked {
            target: crate::error::EmitTarget::Pptx,
            error_count,
        }) if error_count.get() == 1
    ));

    // 2. Tiny slot -> `CHART_TOO_SMALL`; cramped 9-series slot -> `CHART_LABEL_COLLISION`.
    let many_series: Vec<Value> = (0..9)
        .map(|i| json!({ "name": format!("Band {i}"), "values": [10.0, 10.0] }))
        .collect();
    let diag_doc = chart_base_doc(
        420.0,
        300.0,
        json!([
            {
                "type": "page",
                "id": "tiny-area",
                "root": {
                    "type": "box",
                    "width": 95.0,
                    "height": 65.0,
                    "child": {
                        "type": "chart",
                        "label": "small-area",
                        "spec": {
                            "type": "stackedArea",
                            "categories": ["Q1", "Q2"],
                            "series": [{ "name": "Core", "values": [40.0, 60.0] }]
                        }
                    }
                }
            },
            {
                "type": "page",
                "id": "crowded-area",
                "root": {
                    "type": "box",
                    "width": 360.0,
                    "height": 92.0,
                    "child": {
                        "type": "chart",
                        "label": "crowded-area-chart",
                        "spec": {
                            "type": "stackedArea",
                            "categories": ["Q1", "Q2"],
                            "series": many_series
                        }
                    }
                }
            }
        ]),
    );
    let compiled_d =
        crate::compile(&serde_json::to_string(&diag_doc).unwrap(), &fonts, &images).unwrap();
    assert_eq!(compiled_d.diagnostics().len(), 2);
    assert_eq!(
        compiled_d.diagnostics()[0].code,
        DiagnosticCode::ChartTooSmall
    );
    assert_eq!(
        compiled_d.diagnostics()[1].code,
        DiagnosticCode::ChartLabelCollision
    );

    // 3. Mutated invalid `BoundChart` (`ChartRenderSpec::StackedArea`) propagates `F10Error::InvalidChart`.
    let area_doc = chart_base_doc(
        400.0,
        260.0,
        json!([{
            "type": "page",
            "root": {
                "type": "box",
                "child": {
                    "type": "chart",
                    "spec": {
                        "type": "stackedArea",
                        "categories": ["Q1", "Q2"],
                        "series": [{ "name": "Core", "values": [10.0, 20.0] }]
                    }
                }
            }
        }]),
    );
    let mut area_bound = bind_value(&area_doc, &fonts);
    let BoundNode::Chart(ref mut bc) = area_bound.nodes_mut()[1].kind else {
        panic!("expected Chart");
    };
    let crate::charts::ChartRenderSpec::StackedArea(ref mut sa) = bc.spec else {
        panic!("expected StackedArea");
    };
    sa.categories.truncate(1);
    let err = layout_document(&area_bound, &fonts).unwrap_err();
    assert_eq!(err.code(), crate::error::ErrorCode::InvalidChart);
    assert_eq!(err.ast_path(), Some("pages[0].root.child"));
}

#[test]
fn sankey_pass3_layout_unbounded_too_small_collision_and_error_propagation() {
    let fonts = default_latin_fonts();
    let images = crate::images::ImageAssets::new();

    // 1. Unbounded `sankey` inside `stack` recovers to 0pt height without cascading
    //    `CHART_TOO_SMALL`, and blocks both PDF and PPTX emission.
    let unbounded_doc = chart_base_doc(
        440.0,
        300.0,
        json!([{
            "type": "page",
            "id": "unbounded-sankey",
            "root": {
                "type": "stack",
                "children": [{
                    "node": {
                        "type": "chart",
                        "label": "unbounded-sankey-chart",
                        "spec": {
                            "type": "sankey",
                            "stages": [
                                { "nodes": [{ "id": "a", "label": "Alpha" }] },
                                { "nodes": [{ "id": "b", "label": "Beta" }] }
                            ],
                            "links": [{ "source": "a", "target": "b", "value": 100.0 }]
                        }
                    }
                }]
            }
        }]),
    );
    let (bound_u, out_u) = layout_value(&unbounded_doc, &fonts);
    assert_eq!(out_u.diagnostics.len(), 1);
    assert_eq!(out_u.diagnostics[0].code, DiagnosticCode::UnboundedSize);
    let sk_node = node_by_label(&bound_u, &out_u, "unbounded-sankey-chart");
    assert_eq!(sk_node.rect.width(), pt(440.0));
    assert_eq!(sk_node.rect.height(), Pt::ZERO);
    assert!(matches!(sk_node.kind, LaidOutNodeKind::Chart(ref s) if s.primitives.is_empty()));

    let compiled_u = crate::compile(
        &serde_json::to_string(&unbounded_doc).unwrap(),
        &fonts,
        &images,
    )
    .unwrap();
    assert!(matches!(
        compiled_u.emit_pdf(),
        Err(crate::error::F10Error::EmitBlocked {
            target: crate::error::EmitTarget::Pdf,
            error_count,
        }) if error_count.get() == 1
    ));
    #[cfg(feature = "pptx")]
    assert!(matches!(
        compiled_u.emit_pptx(&crate::PptxOptions::default()),
        Err(crate::error::F10Error::EmitBlocked {
            target: crate::error::EmitTarget::Pptx,
            error_count,
        }) if error_count.get() == 1
    ));

    // 2. Tiny slot -> `CHART_TOO_SMALL`; cramped 8-node slot -> `CHART_LABEL_COLLISION`.
    let many_nodes: Vec<Value> = (0..8)
        .map(|i| json!({ "id": format!("n{i}"), "label": format!("Node {i}") }))
        .collect();
    let many_links: Vec<Value> = (0..8)
        .map(|i| json!({ "source": "root", "target": format!("n{i}"), "value": 10.0 }))
        .collect();
    let diag_doc = chart_base_doc(
        460.0,
        300.0,
        json!([
            {
                "type": "page",
                "id": "tiny-sankey",
                "root": {
                    "type": "box",
                    "width": 95.0,
                    "height": 60.0,
                    "child": {
                        "type": "chart",
                        "label": "small-sankey",
                        "spec": {
                            "type": "sankey",
                            "stages": [
                                { "nodes": [{ "id": "a", "label": "Alpha" }] },
                                { "nodes": [{ "id": "b", "label": "Beta" }] }
                            ],
                            "links": [{ "source": "a", "target": "b", "value": 50.0 }]
                        }
                    }
                }
            },
            {
                "type": "page",
                "id": "crowded-sankey",
                "root": {
                    "type": "box",
                    "width": 420.0,
                    "height": 100.0,
                    "child": {
                        "type": "chart",
                        "label": "crowded-sankey-chart",
                        "spec": {
                            "type": "sankey",
                            "stages": [
                                { "nodes": [{ "id": "root", "label": "Root" }] },
                                { "nodes": many_nodes }
                            ],
                            "links": many_links
                        }
                    }
                }
            }
        ]),
    );
    let compiled_d =
        crate::compile(&serde_json::to_string(&diag_doc).unwrap(), &fonts, &images).unwrap();
    assert_eq!(compiled_d.diagnostics().len(), 2);
    assert_eq!(
        compiled_d.diagnostics()[0].code,
        DiagnosticCode::ChartTooSmall
    );
    assert_eq!(
        compiled_d.diagnostics()[1].code,
        DiagnosticCode::ChartLabelCollision
    );

    // 3. Mutated invalid `BoundChart` (`ChartRenderSpec::Sankey`) propagates `F10Error::InvalidChart`.
    let sk_doc = chart_base_doc(
        420.0,
        240.0,
        json!([{
            "type": "page",
            "root": {
                "type": "box",
                "child": {
                    "type": "chart",
                    "spec": {
                        "type": "sankey",
                        "stages": [
                            { "nodes": [{ "id": "a", "label": "Alpha" }] },
                            { "nodes": [{ "id": "b", "label": "Beta" }] }
                        ],
                        "links": [{ "source": "a", "target": "b", "value": 10.0 }]
                    }
                }
            }
        }]),
    );
    let mut sk_bound = bind_value(&sk_doc, &fonts);
    let BoundNode::Chart(ref mut bc) = sk_bound.nodes_mut()[1].kind else {
        panic!("expected Chart");
    };
    let crate::charts::ChartRenderSpec::Sankey(ref mut sk) = bc.spec else {
        panic!("expected Sankey");
    };
    sk.stages.truncate(1);
    let err = layout_document(&sk_bound, &fonts).unwrap_err();
    assert_eq!(err.code(), crate::error::ErrorCode::InvalidChart);
    assert_eq!(err.ast_path(), Some("pages[0].root.child"));
}

#[test]
fn treemap_scenario_9_layout_unbounded_too_small_legend_collision_and_error_propagation() {
    let fonts = default_latin_fonts();
    let images = crate::images::ImageAssets::new();

    // 1. Unbounded height in stack -> UNBOUNDED_SIZE and blocked strict PDF/PPTX emission.
    let unbounded_doc = chart_base_doc(
        440.0,
        240.0,
        json!([{
            "type": "page",
            "id": "unbounded-treemap",
            "root": {
                "type": "stack",
                "children": [{
                    "node": {
                        "type": "chart",
                        "label": "unbounded-tm",
                        "spec": {
                            "type": "treemap",
                            "items": [
                                { "label": "A", "value": 60.0 },
                                { "label": "B", "value": 40.0 }
                            ]
                        }
                    }
                }]
            }
        }]),
    );
    let (bound_u, out_u) = layout_value(&unbounded_doc, &fonts);
    assert_eq!(out_u.diagnostics.len(), 1);
    assert_eq!(out_u.diagnostics[0].code, DiagnosticCode::UnboundedSize);
    let tm_node = node_by_label(&bound_u, &out_u, "unbounded-tm");
    assert_eq!(tm_node.rect.width(), pt(440.0));
    assert_eq!(tm_node.rect.height(), Pt::ZERO);
    assert!(matches!(
        tm_node.kind,
        LaidOutNodeKind::Chart(ref s) if s.primitives.is_empty() && s.treemap.is_none()
    ));

    let compiled_u = crate::compile(
        &serde_json::to_string(&unbounded_doc).unwrap(),
        &fonts,
        &images,
    )
    .unwrap();
    assert!(matches!(
        compiled_u.emit_pdf(),
        Err(crate::error::F10Error::EmitBlocked {
            target: crate::error::EmitTarget::Pdf,
            error_count,
        }) if error_count.get() == 1
    ));

    // 2. Tiny slot -> CHART_TOO_SMALL; overflowing top legend -> CHART_LABEL_COLLISION.
    let diag_doc = chart_base_doc(
        460.0,
        300.0,
        json!([
            {
                "type": "page",
                "id": "tiny-tm",
                "root": {
                    "type": "box",
                    "width": 60.0,
                    "height": 40.0,
                    "child": {
                        "type": "chart",
                        "label": "small-tm",
                        "spec": {
                            "type": "groupedTreemap",
                            "groups": [
                                { "label": "G1", "items": [{ "label": "A", "value": 60.0 }] }
                            ]
                        }
                    }
                }
            },
            {
                "type": "page",
                "id": "overflow-legend-tm",
                "root": {
                    "type": "box",
                    "width": 140.0,
                    "height": 140.0,
                    "child": {
                        "type": "chart",
                        "label": "overflow-leg-tm",
                        "spec": {
                            "type": "treemap",
                            "items": [
                                { "label": "AnExtraordinarilyLongLegendLabelThatOverflowsTheViewport", "value": 70.0 },
                                { "label": "Other", "value": 30.0 }
                            ],
                            "legendLoc": "top"
                        }
                    }
                }
            }
        ]),
    );
    let compiled_d =
        crate::compile(&serde_json::to_string(&diag_doc).unwrap(), &fonts, &images).unwrap();
    assert_eq!(compiled_d.diagnostics().len(), 2);
    assert_eq!(
        compiled_d.diagnostics()[0].code,
        DiagnosticCode::ChartTooSmall
    );
    assert_eq!(
        compiled_d.diagnostics()[1].code,
        DiagnosticCode::ChartLabelCollision
    );

    // 3. Mutated invalid BoundChart (`ChartRenderSpec::Treemap` empty items) propagates F10Error::InvalidChart.
    let tm_doc = chart_base_doc(
        420.0,
        240.0,
        json!([{
            "type": "page",
            "root": {
                "type": "box",
                "child": {
                    "type": "chart",
                    "spec": {
                        "type": "treemap",
                        "items": [{ "label": "A", "value": 10.0 }]
                    }
                }
            }
        }]),
    );
    let mut tm_bound = bind_value(&tm_doc, &fonts);
    let BoundNode::Chart(ref mut bc) = tm_bound.nodes_mut()[1].kind else {
        panic!("expected Chart");
    };
    let crate::charts::ChartRenderSpec::Treemap(ref mut tm) = bc.spec else {
        panic!("expected Treemap");
    };
    tm.items.clear();
    let err = layout_document(&tm_bound, &fonts).unwrap_err();
    assert_eq!(err.code(), crate::error::ErrorCode::InvalidChart);
    assert_eq!(err.ast_path(), Some("pages[0].root.child"));
}
