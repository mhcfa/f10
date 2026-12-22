//! Exhaustive Pass 3 layout solver tests covering Scenarios 2–7.

use std::collections::BTreeMap;
use std::num::NonZeroU32;

use f10_fonts::DEFAULT_LATIN_FONTS;
use serde_json::{Value, json};

use crate::compiler::bind::{BoundDocument, BoundNode, bind_document};
use crate::compiler::ingest::{ValidatedGridItems, ingest_json};
use crate::compiler::layout::{
    AxisConstraint, LaidOutGridItemPlacement, LaidOutGridRows, LaidOutListMarker, LaidOutNode,
    LaidOutNodeKind, LayoutOutput, layout_document,
};
use crate::diagnostic::{Diagnostic, DiagnosticCode, Severity, sort_diagnostics};
use crate::fonts::FontSet;
use crate::geometry::{Pt, Rect, Size};
use crate::id::NodeId;
use crate::text::{FontMeasurer, TextMeasureStyle, TextShaper};

fn default_latin_fonts() -> FontSet {
    let mut font_set = FontSet::new();
    for bundled in DEFAULT_LATIN_FONTS {
        font_set.register(bundled.bytes).unwrap();
    }
    font_set
}

fn pt(value: f32) -> Pt {
    Pt::new("test", value).unwrap()
}

fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::new(pt(x), pt(y), pt(w), pt(h)).unwrap()
}

fn size(w: f32, h: f32) -> Size {
    Size::new(pt(w), pt(h)).unwrap()
}

fn base_doc(default_w: f32, default_h: f32, pages: Value) -> Value {
    json!({
        "defaultPageSize": { "width": default_w, "height": default_h },
        "themes": {
            "light": {
                "colors": {
                    "bg": "#ffffff",
                    "ink": "#111827",
                    "accent": "#2563eb",
                    "border": "#d1d5db"
                },
                "fonts": {
                    "sans": ["Instrument Sans"],
                    "mono": ["JetBrains Mono"]
                },
                "textStyles": {
                    "body": {
                        "fontRole": "sans",
                        "size": 10.0,
                        "weight": 400,
                        "leading": 14.0,
                        "color": "ink"
                    },
                    "mono": {
                        "fontRole": "mono",
                        "size": 10.0,
                        "weight": 400,
                        "leading": 12.0,
                        "color": "ink"
                    }
                },
                "tableStyles": {}
            }
        },
        "defaultTheme": "light",
        "pages": pages
    })
}

fn bind_value(value: &Value, fonts: &FontSet) -> BoundDocument {
    bind_value_with_images(value, fonts, &crate::images::ImageAssets::new())
}

fn bind_value_with_images(
    value: &Value,
    fonts: &FontSet,
    images: &crate::images::ImageAssets,
) -> BoundDocument {
    let raw = serde_json::to_string(value).unwrap();
    let validated = ingest_json(&raw).unwrap();
    bind_document(validated, fonts, images).unwrap()
}

fn layout_value(value: &Value, fonts: &FontSet) -> (BoundDocument, LayoutOutput) {
    let bound = bind_value(value, fonts);
    let output = layout_document(&bound, fonts).unwrap();
    assert_arena_invariants(&bound, &output);
    (bound, output)
}

fn layout_value_with_images(
    value: &Value,
    fonts: &FontSet,
    images: &crate::images::ImageAssets,
) -> (BoundDocument, LayoutOutput) {
    let bound = bind_value_with_images(value, fonts, images);
    let output = layout_document(&bound, fonts).unwrap();
    assert_arena_invariants(&bound, &output);
    (bound, output)
}

fn node_by_label<'a>(
    bound: &BoundDocument,
    output: &'a LayoutOutput,
    label: &str,
) -> &'a LaidOutNode {
    let id = node_id_by_label(bound, label);
    output
        .layout
        .node(id)
        .unwrap_or_else(|| panic!("missing laid out node for label {label:?}"))
}

fn node_id_by_label(bound: &BoundDocument, label: &str) -> NodeId {
    bound
        .nodes()
        .iter()
        .find(|n| n.label.as_deref() == Some(label))
        .unwrap_or_else(|| panic!("missing node with label {label:?}"))
        .id
}

fn inner_rect_of(node: &LaidOutNode) -> Rect {
    match &node.kind {
        LaidOutNodeKind::Box { inner_rect } => *inner_rect,
        other => panic!("expected Box node {}, got {other:?}", node.id),
    }
}

fn assert_no_neg_zero_pt(val: Pt) {
    assert!(val.get().is_finite());
    assert_ne!(val.get().to_bits(), (-0.0_f32).to_bits());
}

fn assert_no_neg_zero_rect(rect: Rect) {
    assert_no_neg_zero_pt(rect.x());
    assert_no_neg_zero_pt(rect.y());
    assert_no_neg_zero_pt(rect.width());
    assert_no_neg_zero_pt(rect.height());
}

fn assert_arena_invariants(bound: &BoundDocument, output: &LayoutOutput) {
    assert_eq!(output.layout.pages.len(), bound.pages.len());
    assert_eq!(output.layout.node_count(), bound.node_count());
    assert_eq!(output.layout.nodes().len(), bound.node_count());

    for (idx, bound_node) in bound.nodes().iter().enumerate() {
        let id = NodeId::new(u32::try_from(idx).unwrap());
        let laid_out = output.layout.node(id).unwrap();
        assert_eq!(laid_out.id, bound_node.id);
        assert_no_neg_zero_pt(laid_out.rect.x());
        assert_no_neg_zero_pt(laid_out.rect.y());
        assert_no_neg_zero_pt(laid_out.rect.width());
        assert_no_neg_zero_pt(laid_out.rect.height());
        assert_no_neg_zero_pt(laid_out.content_size.width());
        assert_no_neg_zero_pt(laid_out.content_size.height());
        match &bound_node.kind {
            BoundNode::Box(_) => {
                let LaidOutNodeKind::Box { inner_rect } = laid_out.kind else {
                    panic!(
                        "node {} kind mismatch: expected Box, got {:?}",
                        bound_node.id, laid_out.kind
                    );
                };
                assert_no_neg_zero_pt(inner_rect.x());
                assert_no_neg_zero_pt(inner_rect.y());
                assert_no_neg_zero_pt(inner_rect.width());
                assert_no_neg_zero_pt(inner_rect.height());
            }
            BoundNode::Stack(_) => assert!(
                matches!(laid_out.kind, LaidOutNodeKind::Stack),
                "node {} kind mismatch: expected Stack, got {:?}",
                bound_node.id,
                laid_out.kind
            ),
            BoundNode::Row(_) => assert!(
                matches!(laid_out.kind, LaidOutNodeKind::Row),
                "node {} kind mismatch: expected Row, got {:?}",
                bound_node.id,
                laid_out.kind
            ),
            BoundNode::Grid(grid) => {
                let LaidOutNodeKind::Grid(ref laid_out_grid) = laid_out.kind else {
                    panic!(
                        "node {} kind mismatch: expected Grid, got {:?}",
                        bound_node.id, laid_out.kind
                    );
                };
                assert_eq!(laid_out_grid.col_widths.len(), grid.columns.len());
                let expected_item_count = match &grid.items {
                    ValidatedGridItems::Pinned(items) => items.len(),
                    ValidatedGridItems::Auto(items) => items.len(),
                };
                assert_eq!(laid_out_grid.item_placements.len(), expected_item_count);
                for &w in &laid_out_grid.col_widths {
                    assert_no_neg_zero_pt(w);
                }
                match &laid_out_grid.rows {
                    LaidOutGridRows::Explicit(heights) => {
                        assert_eq!(
                            Some(heights.len()),
                            grid.rows.as_ref().map(Vec::len),
                            "explicit grid row count mismatch on node {}",
                            bound_node.id
                        );
                        for &h in heights {
                            assert_no_neg_zero_pt(h);
                        }
                    }
                    LaidOutGridRows::Implicit(map) => {
                        assert!(
                            grid.rows.is_none(),
                            "implicit LaidOutGridRows on explicit grid node {}",
                            bound_node.id
                        );
                        for &h in map.values() {
                            assert_no_neg_zero_pt(h);
                        }
                    }
                }
                for placement in &laid_out_grid.item_placements {
                    match placement {
                        LaidOutGridItemPlacement::Placed { cell_size, .. } => {
                            assert_no_neg_zero_pt(cell_size.width());
                            assert_no_neg_zero_pt(cell_size.height());
                        }
                        LaidOutGridItemPlacement::OutOfBounds => {}
                    }
                }
            }
            BoundNode::Layer(_) => assert!(
                matches!(laid_out.kind, LaidOutNodeKind::Layer),
                "node {} kind mismatch: expected Layer, got {:?}",
                bound_node.id,
                laid_out.kind
            ),
            BoundNode::Diagram(diagram) => {
                use crate::compiler::bind::BoundConnector;
                use crate::compiler::layout::{LaidOutConnector, LaidOutConnectorCollision};

                let LaidOutNodeKind::Diagram(ref laid_out_diagram) = laid_out.kind else {
                    panic!(
                        "node {} kind mismatch: expected Diagram, got {:?}",
                        bound_node.id, laid_out.kind
                    );
                };
                assert_eq!(laid_out_diagram.connectors.len(), diagram.connectors.len());
                for (bound_conn, laid_conn) in
                    diagram.connectors.iter().zip(&laid_out_diagram.connectors)
                {
                    match (bound_conn, laid_conn) {
                        (
                            BoundConnector::Edge(edge),
                            LaidOutConnector::Edge {
                                from_point,
                                to_point,
                                projected: _,
                                overflowed: _,
                                render_points,
                                label_nodes,
                            },
                        ) => {
                            assert_no_neg_zero_pt(from_point.x);
                            assert_no_neg_zero_pt(from_point.y);
                            assert_no_neg_zero_pt(to_point.x);
                            assert_no_neg_zero_pt(to_point.y);
                            assert_eq!(label_nodes.len(), edge.labels.len());
                            for pt in render_points {
                                assert_no_neg_zero_pt(pt.x);
                                assert_no_neg_zero_pt(pt.y);
                            }
                            for pair in render_points.windows(2) {
                                assert_ne!(
                                    pair[0], pair[1],
                                    "collapsed render_points must never contain duplicate consecutive points"
                                );
                            }
                        }
                        (
                            BoundConnector::Bus(bus),
                            LaidOutConnector::Bus {
                                from_point,
                                branch_points,
                                bar_coord,
                                overflowed: _,
                                trunk,
                                crossbar,
                                drops,
                                trunk_label_nodes,
                                branch_label_nodes,
                            },
                        ) => {
                            assert_no_neg_zero_pt(from_point.x);
                            assert_no_neg_zero_pt(from_point.y);
                            assert_no_neg_zero_pt(*bar_coord);
                            assert_eq!(branch_points.len(), bus.branches.len());
                            for pt in branch_points {
                                assert_no_neg_zero_pt(pt.x);
                                assert_no_neg_zero_pt(pt.y);
                            }
                            assert_eq!(drops.len(), bus.branches.len());
                            assert_eq!(trunk_label_nodes.len(), bus.labels.len());
                            assert_eq!(branch_label_nodes.len(), bus.branches.len());
                            for (branch, nodes) in bus.branches.iter().zip(branch_label_nodes) {
                                assert_eq!(nodes.len(), branch.labels.len());
                            }
                            for &(a, b) in trunk
                                .iter()
                                .chain(crossbar.iter())
                                .chain(drops.iter().flatten())
                            {
                                assert_no_neg_zero_pt(a.x);
                                assert_no_neg_zero_pt(a.y);
                                assert_no_neg_zero_pt(b.x);
                                assert_no_neg_zero_pt(b.y);
                                assert_ne!(
                                    a, b,
                                    "non-collapsed bus segment must never have coincident endpoints"
                                );
                            }
                        }
                        (BoundConnector::Edge(_), LaidOutConnector::Bus { .. })
                        | (BoundConnector::Bus(_), LaidOutConnector::Edge { .. }) => {
                            panic!("connector kind mismatch between bound and laid-out diagram");
                        }
                    }
                }
                for collision in &laid_out_diagram.collisions {
                    match collision {
                        LaidOutConnectorCollision::SegmentObstacle {
                            connector_index,
                            segments,
                            obstacle_node: _,
                            obstacle_rect,
                        } => {
                            assert!(*connector_index < diagram.connectors.len());
                            assert!(!segments.is_empty());
                            for &(a, b) in segments {
                                assert_no_neg_zero_pt(a.x);
                                assert_no_neg_zero_pt(a.y);
                                assert_no_neg_zero_pt(b.x);
                                assert_no_neg_zero_pt(b.y);
                                assert_ne!(a, b);
                            }
                            assert_no_neg_zero_rect(*obstacle_rect);
                        }
                        LaidOutConnectorCollision::LabelObstacle {
                            connector_index,
                            label_node,
                            obstacle_node: _,
                            obstacle_rect,
                            overlap_rect,
                        } => {
                            assert!(*connector_index < diagram.connectors.len());
                            let label_laid = output.layout.node(*label_node).unwrap();
                            assert_no_neg_zero_rect(label_laid.rect);
                            assert_no_neg_zero_rect(*obstacle_rect);
                            assert_no_neg_zero_rect(*overlap_rect);
                        }
                        LaidOutConnectorCollision::LabelLabel {
                            connector_a,
                            label_a: _,
                            rect_a,
                            connector_b,
                            label_b: _,
                            rect_b,
                            overlap_rect,
                        } => {
                            assert!(*connector_a < diagram.connectors.len());
                            assert!(*connector_b < diagram.connectors.len());
                            assert_no_neg_zero_rect(*rect_a);
                            assert_no_neg_zero_rect(*rect_b);
                            assert_no_neg_zero_rect(*overlap_rect);
                        }
                    }
                }
            }
            BoundNode::Text(_) => assert!(
                matches!(laid_out.kind, LaidOutNodeKind::Text(_)),
                "node {} kind mismatch: expected Text, got {:?}",
                bound_node.id,
                laid_out.kind
            ),
            BoundNode::List(_) => assert!(
                matches!(laid_out.kind, LaidOutNodeKind::List(_)),
                "node {} kind mismatch: expected List, got {:?}",
                bound_node.id,
                laid_out.kind
            ),
            BoundNode::Table(_) => assert!(
                matches!(laid_out.kind, LaidOutNodeKind::Table(_)),
                "node {} kind mismatch: expected Table, got {:?}",
                bound_node.id,
                laid_out.kind
            ),
            BoundNode::Image(_) => {
                let LaidOutNodeKind::Image { draw_rect } = laid_out.kind else {
                    panic!(
                        "node {} kind mismatch: expected Image, got {:?}",
                        bound_node.id, laid_out.kind
                    );
                };
                assert_no_neg_zero_pt(draw_rect.x());
                assert_no_neg_zero_pt(draw_rect.y());
                assert_no_neg_zero_pt(draw_rect.width());
                assert_no_neg_zero_pt(draw_rect.height());
            }
            BoundNode::Chart(_) => {
                let LaidOutNodeKind::Chart(ref scene) = laid_out.kind else {
                    panic!(
                        "node {} kind mismatch: expected Chart, got {:?}",
                        bound_node.id, laid_out.kind
                    );
                };
                assert_no_neg_zero_pt(scene.plot_box.x());
                assert_no_neg_zero_pt(scene.plot_box.y());
                assert_no_neg_zero_pt(scene.plot_box.width());
                assert_no_neg_zero_pt(scene.plot_box.height());
            }
            BoundNode::Rule(_) => assert!(
                matches!(laid_out.kind, LaidOutNodeKind::Rule),
                "node {} kind mismatch: expected Rule, got {:?}",
                bound_node.id,
                laid_out.kind
            ),
        }
    }

    let mut resorted = output.diagnostics.clone();
    sort_diagnostics(&mut resorted);
    assert_eq!(output.diagnostics, resorted);
}

fn assert_rect_approx(actual: Rect, expected: Rect) {
    let eps = 1e-4;
    assert!(
        (actual.x().get() - expected.x().get()).abs() < eps
            && (actual.y().get() - expected.y().get()).abs() < eps
            && (actual.width().get() - expected.width().get()).abs() < eps
            && (actual.height().get() - expected.height().get()).abs() < eps,
        "rect mismatch:\n  actual:   {actual:?}\n  expected: {expected:?}"
    );
}

#[test]
fn axis_constraint_helpers_preserve_core_law_3_semantics() {
    assert_eq!(
        AxisConstraint::Tight(pt(100.0)).max_bound(),
        Some(pt(100.0))
    );
    assert_eq!(
        AxisConstraint::Loose(pt(100.0)).max_bound(),
        Some(pt(100.0))
    );
    assert_eq!(AxisConstraint::Unbounded.max_bound(), None);

    assert_eq!(
        AxisConstraint::Tight(pt(200.0)).cap_max(pt(120.0)),
        AxisConstraint::Tight(pt(120.0))
    );
    assert_eq!(
        AxisConstraint::Tight(pt(80.0)).cap_max(pt(120.0)),
        AxisConstraint::Tight(pt(80.0))
    );
    assert_eq!(
        AxisConstraint::Loose(pt(200.0)).cap_max(pt(120.0)),
        AxisConstraint::Loose(pt(120.0))
    );
    assert_eq!(
        AxisConstraint::Unbounded.cap_max(pt(120.0)),
        AxisConstraint::Loose(pt(120.0))
    );
}

// ---------------------------------------------------------------------------
// Scenario 2: Page root layout, empty pages, and multi-page spatial isolation
// ---------------------------------------------------------------------------

#[test]
fn scenario_2_page_root_empty_pages_determinism_and_spatial_isolation() {
    let fonts = default_latin_fonts();

    let make_doc = |page4_height: f32| {
        base_doc(
            792.0,
            612.0,
            json!([
                {
                    "type": "page",
                    "id": "p-empty"
                },
                {
                    "type": "page",
                    "id": "p-full-bleed",
                    "root": {
                        "type": "box",
                        "label": "full-bleed-root",
                        "padding": { "top": 20.0, "right": 30.0, "bottom": 40.0, "left": 50.0 },
                        "align": "stretch",
                        "valign": "start",
                        "child": {
                            "type": "text",
                            "label": "p2-title",
                            "textStyle": "body",
                            "runs": [{ "type": "text", "text": "Full bleed page" }]
                        }
                    }
                },
                {
                    "type": "page",
                    "id": "p-explicit",
                    "size": { "width": 612.0, "height": 792.0 },
                    "root": {
                        "type": "box",
                        "label": "explicit-root",
                        "width": 400.0,
                        "height": 300.0
                    }
                },
                {
                    "type": "page",
                    "id": "p-overflow",
                    "root": {
                        "type": "box",
                        "label": "overflow-root",
                        "width": 200.0,
                        "height": page4_height
                    }
                }
            ]),
        )
    };

    let bound_a = bind_value(&make_doc(700.0), &fonts);
    let out_a1 = layout_document(&bound_a, &fonts).unwrap();
    let out_a2 = layout_document(&bound_a, &fonts).unwrap();
    assert_arena_invariants(&bound_a, &out_a1);

    // Bit-for-bit determinism across repeated runs.
    assert_eq!(out_a1, out_a2);

    // 1:1 LaidOutPage entries.
    assert_eq!(out_a1.layout.pages.len(), 4);
    assert_eq!(out_a1.layout.pages[0].page_index, 0);
    assert_eq!(out_a1.layout.pages[0].size, size(792.0, 612.0));
    assert_eq!(out_a1.layout.pages[0].root, None);

    assert_eq!(out_a1.layout.pages[1].page_index, 1);
    assert_eq!(out_a1.layout.pages[1].size, size(792.0, 612.0));
    assert!(out_a1.layout.pages[1].root.is_some());

    assert_eq!(out_a1.layout.pages[2].page_index, 2);
    assert_eq!(out_a1.layout.pages[2].size, size(612.0, 792.0));
    assert!(out_a1.layout.pages[2].root.is_some());

    // Page 2: full-bleed box fills 792x612, inner_rect inset by padding, stretched text gets inner width 712.
    let p2_root = node_by_label(&bound_a, &out_a1, "full-bleed-root");
    assert_eq!(p2_root.rect, rect(0.0, 0.0, 792.0, 612.0));
    assert_eq!(inner_rect_of(p2_root), rect(50.0, 20.0, 712.0, 552.0));
    let p2_title = node_by_label(&bound_a, &out_a1, "p2-title");
    assert_eq!(p2_title.rect, rect(50.0, 20.0, 712.0, 14.0));

    // Page 3: explicit 400x300 box stays 400x300 at (0, 0) on 612x792 page.
    let p3_root = node_by_label(&bound_a, &out_a1, "explicit-root");
    assert_eq!(p3_root.rect, rect(0.0, 0.0, 400.0, 300.0));
    assert_eq!(inner_rect_of(p3_root), rect(0.0, 0.0, 400.0, 300.0));
    assert_eq!(p3_root.content_size, size(400.0, 300.0));

    // Page 4: height 700 overflows 612 by +88.0pt.
    assert_eq!(out_a1.diagnostics.len(), 1);
    let p4_diag = &out_a1.diagnostics[0];
    assert_eq!(p4_diag.code, DiagnosticCode::Overflow);
    assert_eq!(p4_diag.severity, Severity::Error);
    assert_eq!(p4_diag.page, NonZeroU32::new(4));
    assert_eq!(p4_diag.page_id.as_deref(), Some("p-overflow"));
    assert_eq!(p4_diag.label.as_deref(), Some("overflow-root"));
    assert_eq!(p4_diag.message, "vertical overflow by +88pt");

    // Mutate page 4 to 800pt (changing its overflow to +188.0pt): pages 1–3 must be bit-for-bit identical.
    let (bound_b, out_b) = layout_value(&make_doc(800.0), &fonts);
    assert_eq!(out_b.diagnostics.len(), 1);
    assert_eq!(out_b.diagnostics[0].message, "vertical overflow by +188pt");

    for page_idx in 0..3 {
        assert_eq!(out_a1.layout.pages[page_idx], out_b.layout.pages[page_idx]);
    }
    for label in ["full-bleed-root", "p2-title", "explicit-root"] {
        assert_eq!(
            node_by_label(&bound_a, &out_a1, label),
            node_by_label(&bound_b, &out_b, label)
        );
    }
    let p1_to_3_diags_a: Vec<&Diagnostic> = out_a1
        .diagnostics
        .iter()
        .filter(|d| d.page.is_some_and(|p| p.get() <= 3))
        .collect();
    let p1_to_3_diags_b: Vec<&Diagnostic> = out_b
        .diagnostics
        .iter()
        .filter(|d| d.page.is_some_and(|p| p.get() <= 3))
        .collect();
    assert_eq!(p1_to_3_diags_a, p1_to_3_diags_b);
    assert!(p1_to_3_diags_a.is_empty());
}

// ---------------------------------------------------------------------------
// Scenario 3: box border-box sizing, insets, maxWidth, align/valign, aspect
// ---------------------------------------------------------------------------

#[test]
fn scenario_3_box_border_box_insets_max_width_align_and_aspect() {
    let fonts = default_latin_fonts();

    // (a) Uniform + PerSide strokes combined with padding; (b) insets > width & height;
    // (c) maxWidth capping Tight, Loose, and Unbounded; (d) align/valign inside inner_rect.
    let doc = base_doc(
        500.0,
        500.0,
        json!([
            {
                "type": "page",
                "id": "p-box-core",
                "root": {
                    "type": "stack",
                    "align": "start",
                    "children": [
                        {
                            "node": {
                                "type": "box",
                                "label": "uniform-stroke-box",
                                "width": 120.0,
                                "height": 80.0,
                                "padding": { "top": 5.0, "right": 6.0, "bottom": 7.0, "left": 8.0 },
                                "stroke": {
                                    "top": { "weight": 2.0, "color": "border" },
                                    "right": { "weight": 2.0, "color": "border" },
                                    "bottom": { "weight": 2.0, "color": "border" },
                                    "left": { "weight": 2.0, "color": "border" }
                                },
                                "align": "center",
                                "valign": "end",
                                "child": {
                                    "type": "box",
                                    "label": "uniform-child",
                                    "width": 40.0,
                                    "height": 20.0
                                }
                            }
                        },
                        {
                            "node": {
                                "type": "box",
                                "label": "perside-stroke-box",
                                "width": 100.0,
                                "height": 60.0,
                                "padding": { "top": 4.0, "right": 5.0, "bottom": 6.0, "left": 7.0 },
                                "stroke": {
                                    "top": { "weight": 3.0, "color": "border" },
                                    "left": { "weight": 1.0, "color": "border" }
                                },
                                "align": "stretch",
                                "valign": "stretch",
                                "child": {
                                    "type": "box",
                                    "label": "perside-stretched-child"
                                }
                            }
                        },
                        {
                            "node": {
                                "type": "box",
                                "label": "insets-overflow-box",
                                "width": 20.0,
                                "height": 15.0,
                                "padding": { "top": 10.0, "right": 12.0, "bottom": 10.0, "left": 12.0 },
                                "stroke": {
                                    "left": { "weight": 2.0, "color": "border" },
                                    "right": { "weight": 2.0, "color": "border" }
                                },
                                "child": {
                                    "type": "box",
                                    "label": "insets-overflow-child"
                                }
                            }
                        },
                        {
                            "node": {
                                "type": "box",
                                "label": "loose-shrink-stretch-box",
                                "padding": { "top": 4.0, "right": 4.0, "bottom": 4.0, "left": 4.0 },
                                "align": "stretch",
                                "valign": "stretch",
                                "child": {
                                    "type": "box",
                                    "label": "loose-shrink-child",
                                    "width": 30.0,
                                    "height": 10.0
                                }
                            }
                        }
                    ]
                }
            },
            {
                "type": "page",
                "id": "p-maxwidth",
                "root": {
                    "type": "stack",
                    "align": "stretch",
                    "children": [
                        {
                            "node": {
                                "type": "box",
                                "label": "mw-tight-capped",
                                "maxWidth": 150.0,
                                "height": 20.0
                            }
                        },
                        {
                            "node": {
                                "type": "box",
                                "label": "mw-tight-uncapped",
                                "maxWidth": 800.0,
                                "height": 20.0
                            }
                        },
                        {
                            "node": {
                                "type": "box",
                                "label": "mw-loose-parent",
                                "align": "center",
                                "height": 40.0,
                                "child": {
                                    "type": "box",
                                    "label": "mw-loose-capped",
                                    "maxWidth": 100.0,
                                    "child": {
                                        "type": "box",
                                        "label": "mw-loose-inner",
                                        "width": 60.0,
                                        "height": 20.0
                                    }
                                }
                            }
                        },
                        {
                            "node": {
                                "type": "row",
                                "children": [
                                    {
                                        "node": {
                                            "type": "box",
                                            "label": "mw-unbounded-capped",
                                            "maxWidth": 40.0,
                                            "child": {
                                                "type": "text",
                                                "label": "mw-unbounded-text",
                                                "textStyle": "mono",
                                                "runs": [{ "type": "text", "text": "alpha beta gamma" }]
                                            }
                                        }
                                    }
                                ]
                            }
                        }
                    ]
                }
            },
            {
                "type": "page",
                "id": "p-aspect",
                "root": {
                    "type": "stack",
                    "align": "start",
                    "children": [
                        {
                            "node": {
                                "type": "box",
                                "label": "aspect-from-width",
                                "width": 160.0,
                                "aspect": 2.0
                            }
                        },
                        {
                            "node": {
                                "type": "box",
                                "label": "aspect-from-height",
                                "height": 50.0,
                                "aspect": 2.0,
                                "maxWidth": 80.0
                            }
                        },
                        {
                            "node": {
                                "type": "box",
                                "label": "aspect-inscribed-parent-w",
                                "width": 200.0,
                                "height": 120.0,
                                "align": "center",
                                "valign": "center",
                                "child": {
                                    "type": "box",
                                    "label": "aspect-inscribed-wide",
                                    "aspect": 2.0
                                }
                            }
                        },
                        {
                            "node": {
                                "type": "box",
                                "label": "aspect-inscribed-parent-h",
                                "width": 200.0,
                                "height": 60.0,
                                "align": "end",
                                "valign": "center",
                                "child": {
                                    "type": "box",
                                    "label": "aspect-inscribed-tall",
                                    "aspect": 2.0
                                }
                            }
                        },
                        {
                            "node": {
                                "type": "box",
                                "label": "aspect-one-axis-w",
                                "width": 120.0,
                                "child": {
                                    "type": "box",
                                    "label": "aspect-derived-h-from-bound",
                                    "aspect": 3.0
                                }
                            }
                        },
                        {
                            "node": {
                                "type": "row",
                                "children": [
                                    {
                                        "node": {
                                            "type": "box",
                                            "label": "aspect-one-axis-h",
                                            "height": 40.0,
                                            "child": {
                                                "type": "box",
                                                "label": "aspect-derived-w-from-bound",
                                                "aspect": 2.5
                                            }
                                        }
                                    },
                                    {
                                        "node": {
                                            "type": "box",
                                            "label": "aspect-unbounded-both",
                                            "aspect": 2.0,
                                            "child": {
                                                "type": "box",
                                                "label": "aspect-unbounded-child",
                                                "width": 30.0,
                                                "height": 15.0
                                            }
                                        }
                                    }
                                ]
                            }
                        }
                    ]
                }
            }
        ]),
    );

    let (bound, out) = layout_value(&doc, &fonts);

    // (a) Uniform stroke: insets L=10, R=8, T=7, B=9 -> inner_w=102, inner_h=64.
    // Child 40x20 centered horizontally (+31) and bottom-aligned vertically (+44).
    let uniform = node_by_label(&bound, &out, "uniform-stroke-box");
    assert_eq!(uniform.rect, rect(0.0, 0.0, 120.0, 80.0));
    assert_eq!(inner_rect_of(uniform), rect(10.0, 7.0, 102.0, 64.0));
    let uniform_child = node_by_label(&bound, &out, "uniform-child");
    assert_eq!(uniform_child.rect, rect(41.0, 51.0, 40.0, 20.0));

    // PerSide stroke: insets L=8, R=5, T=7, B=6 -> inner_w=87, inner_h=47.
    let perside = node_by_label(&bound, &out, "perside-stroke-box");
    assert_eq!(perside.rect, rect(0.0, 80.0, 100.0, 60.0));
    assert_eq!(inner_rect_of(perside), rect(8.0, 87.0, 87.0, 47.0));
    let perside_child = node_by_label(&bound, &out, "perside-stretched-child");
    assert_eq!(perside_child.rect, rect(8.0, 87.0, 87.0, 47.0));

    // (b) Insets > width (28 > 20, +8.0pt) and > height (20 > 15, +5.0pt): inner clamped to 0x0.
    let inset_ov = node_by_label(&bound, &out, "insets-overflow-box");
    assert_eq!(inset_ov.rect, rect(0.0, 140.0, 20.0, 15.0));
    assert_eq!(inner_rect_of(inset_ov), rect(14.0, 150.0, 0.0, 0.0));
    assert_eq!(inset_ov.content_size, size(28.0, 20.0));
    let inset_child = node_by_label(&bound, &out, "insets-overflow-child");
    assert_eq!(inset_child.rect, rect(14.0, 150.0, 0.0, 0.0));

    // Shrink-wrapping box with align/valign: stretch under Loose does NOT expand to parent 500pt.
    let loose_shrink = node_by_label(&bound, &out, "loose-shrink-stretch-box");
    assert_eq!(loose_shrink.rect, rect(0.0, 155.0, 38.0, 18.0));
    assert_eq!(inner_rect_of(loose_shrink), rect(4.0, 159.0, 30.0, 10.0));

    // (c) maxWidth capping Tight(500), Loose(500), and Unbounded.
    assert_eq!(
        node_by_label(&bound, &out, "mw-tight-capped").rect,
        rect(0.0, 0.0, 150.0, 20.0)
    );
    assert_eq!(
        node_by_label(&bound, &out, "mw-tight-uncapped").rect,
        rect(0.0, 20.0, 500.0, 20.0)
    );
    // Centered inside 500pt parent: child shrink-wraps to 60pt (< maxWidth 100), centered at x=220.
    assert_eq!(
        node_by_label(&bound, &out, "mw-loose-capped").rect,
        rect(220.0, 40.0, 60.0, 20.0)
    );
    // Unbounded parent capped to Loose(40): mono text wraps within 40pt across multiple lines.
    let mw_unbounded = node_by_label(&bound, &out, "mw-unbounded-capped");
    assert!(mw_unbounded.rect.width() <= pt(40.0));
    assert!(mw_unbounded.rect.height() >= pt(24.0));

    // (e) Aspect ratios:
    // explicit width 160, aspect 2.0 -> 160x80.
    assert_eq!(
        node_by_label(&bound, &out, "aspect-from-width").rect,
        rect(0.0, 0.0, 160.0, 80.0)
    );
    // explicit height 50, aspect 2.0 -> derived width 100 > maxWidth 80 (emits +20.0pt horizontal OVERFLOW).
    assert_eq!(
        node_by_label(&bound, &out, "aspect-from-height").rect,
        rect(0.0, 80.0, 100.0, 50.0)
    );
    // Inscribed inside 200x120 (width-limited: 200/2 = 100 <= 120), centered vertically -> y offset +10.
    assert_eq!(
        node_by_label(&bound, &out, "aspect-inscribed-wide").rect,
        rect(0.0, 140.0, 200.0, 100.0)
    );
    // Inscribed inside 200x60 (height-limited: 60*2 = 120 <= 200), right-aligned -> x offset +80.
    assert_eq!(
        node_by_label(&bound, &out, "aspect-inscribed-tall").rect,
        rect(80.0, 250.0, 120.0, 60.0)
    );
    // One axis bounded (width=120, height=Unbounded) -> 120x40.
    assert_eq!(
        node_by_label(&bound, &out, "aspect-derived-h-from-bound").rect,
        rect(0.0, 310.0, 120.0, 40.0)
    );
    // One axis bounded (width=Unbounded, height=40) -> 100x40.
    assert_eq!(
        node_by_label(&bound, &out, "aspect-derived-w-from-bound").rect,
        rect(0.0, 350.0, 100.0, 40.0)
    );
    // Both axes unbounded -> UNBOUNDED_SIZE and recovers by shrink-wrapping child 30x15.
    assert_eq!(
        node_by_label(&bound, &out, "aspect-unbounded-both").rect,
        rect(100.0, 350.0, 30.0, 15.0)
    );

    // Exact diagnostics check across all 3 pages.
    let messages: Vec<(Option<&str>, DiagnosticCode, &str)> = out
        .diagnostics
        .iter()
        .map(|d| (d.label.as_deref(), d.code, d.message.as_str()))
        .collect();
    assert_eq!(
        messages,
        vec![
            (
                Some("insets-overflow-box"),
                DiagnosticCode::Overflow,
                "horizontal overflow by +8pt"
            ),
            (
                Some("insets-overflow-box"),
                DiagnosticCode::Overflow,
                "vertical overflow by +5pt"
            ),
            (
                Some("aspect-from-height"),
                DiagnosticCode::Overflow,
                "horizontal overflow by +20pt"
            ),
            (
                Some("aspect-unbounded-both"),
                DiagnosticCode::UnboundedSize,
                "unbounded both axis on box: aspect requires at least one bounded axis"
            ),
        ]
    );
}

// ---------------------------------------------------------------------------
// Scenario 4: stack & row auto/flex, gap, justify, Core Law 4 stretch
// ---------------------------------------------------------------------------

#[test]
fn scenario_4_stack_and_row_auto_flex_gap_justify_and_core_law_4_stretch() {
    let fonts = default_latin_fonts();

    let doc = base_doc(
        400.0,
        300.0,
        json!([
            {
                "type": "page",
                "id": "p-flex-and-stretch",
                "root": {
                    "type": "stack",
                    "label": "main-stack",
                    "gap": 10.0,
                    "align": "stretch",
                    "children": [
                        {
                            "size": { "type": "auto" },
                            "node": {
                                "type": "box",
                                "label": "auto-header",
                                "height": 40.0
                            }
                        },
                        {
                            "size": { "type": "flex", "weight": 1.0 },
                            "node": {
                                "type": "row",
                                "label": "flex-row",
                                "gap": 10.0,
                                "valign": "stretch",
                                "children": [
                                    {
                                        "size": { "type": "auto" },
                                        "node": {
                                            "type": "box",
                                            "label": "row-auto",
                                            "width": 50.0
                                        }
                                    },
                                    {
                                        "size": { "type": "flex", "weight": 1.0 },
                                        "node": {
                                            "type": "box",
                                            "label": "row-flex-1"
                                        }
                                    },
                                    {
                                        "size": { "type": "flex", "weight": 2.0 },
                                        "node": {
                                            "type": "box",
                                            "label": "row-flex-2",
                                            "height": 30.0
                                        }
                                    }
                                ]
                            }
                        },
                        {
                            "size": { "type": "flex", "weight": 2.0 },
                            "node": {
                                "type": "box",
                                "label": "explicit-in-stretch",
                                "width": 120.0
                            }
                        }
                    ]
                }
            },
            {
                "type": "page",
                "id": "p-justify",
                "root": {
                    "type": "stack",
                    "align": "stretch",
                    "children": [
                        {
                            "node": {
                                "type": "row",
                                "label": "row-center",
                                "justify": "center",
                                "gap": 10.0,
                                "children": [
                                    { "node": { "type": "box", "label": "rc-0", "width": 50.0, "height": 20.0 } },
                                    { "node": { "type": "box", "label": "rc-1", "width": 50.0, "height": 20.0 } }
                                ]
                            }
                        },
                        {
                            "node": {
                                "type": "row",
                                "label": "row-end",
                                "justify": "end",
                                "children": [
                                    { "node": { "type": "box", "label": "re-0", "width": 80.0, "height": 20.0 } }
                                ]
                            }
                        },
                        {
                            "node": {
                                "type": "row",
                                "label": "row-sb-0",
                                "justify": "space-between",
                                "children": []
                            }
                        },
                        {
                            "node": {
                                "type": "row",
                                "label": "row-sb-1",
                                "justify": "space-between",
                                "children": [
                                    { "node": { "type": "box", "label": "sb1-0", "width": 60.0, "height": 20.0 } }
                                ]
                            }
                        },
                        {
                            "node": {
                                "type": "row",
                                "label": "row-sb-3",
                                "justify": "space-between",
                                "gap": 10.0,
                                "children": [
                                    { "node": { "type": "box", "label": "sb3-0", "width": 40.0, "height": 20.0 } },
                                    { "node": { "type": "box", "label": "sb3-1", "width": 60.0, "height": 20.0 } },
                                    { "node": { "type": "box", "label": "sb3-2", "width": 40.0, "height": 20.0 } }
                                ]
                            }
                        },
                        {
                            "node": {
                                "type": "box",
                                "width": 200.0,
                                "height": 40.0,
                                "child": {
                                    "type": "row",
                                    "label": "loose-justify-end",
                                    "justify": "end",
                                    "children": [
                                        { "node": { "type": "box", "label": "lje-0", "width": 50.0, "height": 20.0 } }
                                    ]
                                }
                            }
                        },
                        {
                            "node": {
                                "type": "box",
                                "width": 200.0,
                                "height": 40.0,
                                "child": {
                                    "type": "row",
                                    "label": "loose-justify-start",
                                    "justify": "start",
                                    "children": [
                                        { "node": { "type": "box", "label": "ljs-0", "width": 50.0, "height": 20.0 } }
                                    ]
                                }
                            }
                        }
                    ]
                }
            },
            {
                "type": "page",
                "id": "p-row-overflow-and-explicit-ov",
                "size": { "width": 100.0, "height": 200.0 },
                "root": {
                    "type": "stack",
                    "align": "stretch",
                    "children": [
                        {
                            "node": {
                                "type": "row",
                                "label": "row-auto-text-ov",
                                "children": [
                                    {
                                        "node": {
                                            "type": "text",
                                            "label": "unwrapped-auto-text",
                                            "textStyle": "mono",
                                            "runs": [{ "type": "text", "text": "01234567890123456789" }]
                                        }
                                    }
                                ]
                            }
                        },
                        {
                            "node": {
                                "type": "box",
                                "label": "explicit-wider-than-stretch",
                                "width": 140.0,
                                "height": 20.0
                            }
                        }
                    ]
                }
            }
        ]),
    );

    let (bound, out) = layout_value(&doc, &fonts);

    // Page 1: height 300, auto=40, total_gap=20 -> remaining=240 -> flex(1)=80, flex(2)=160.
    assert_eq!(
        node_by_label(&bound, &out, "auto-header").rect,
        rect(0.0, 0.0, 400.0, 40.0)
    );
    // flex-row: y=50, h=80, width=400, auto=50, total_gap=20 -> remaining=330 -> flex(1)=110, flex(2)=220.
    assert_eq!(
        node_by_label(&bound, &out, "flex-row").rect,
        rect(0.0, 50.0, 400.0, 80.0)
    );
    assert_eq!(
        node_by_label(&bound, &out, "row-auto").rect,
        rect(0.0, 50.0, 50.0, 80.0)
    );
    assert_eq!(
        node_by_label(&bound, &out, "row-flex-1").rect,
        rect(60.0, 50.0, 110.0, 80.0)
    );
    // Core Law 4: explicit height 30 inside 80pt stretched row stays 30pt tall!
    assert_eq!(
        node_by_label(&bound, &out, "row-flex-2").rect,
        rect(180.0, 50.0, 220.0, 30.0)
    );
    // Core Law 4: explicit width 120 inside 400pt stretched stack stays 120pt wide, fills flex height 160pt.
    assert_eq!(
        node_by_label(&bound, &out, "explicit-in-stretch").rect,
        rect(0.0, 140.0, 120.0, 160.0)
    );

    // Page 2: justify checks across 400pt width.
    // Center: 2x50 + 10 = 110 -> start = (400-110)/2 = 145.
    assert_eq!(
        node_by_label(&bound, &out, "rc-0").rect,
        rect(145.0, 0.0, 50.0, 20.0)
    );
    assert_eq!(
        node_by_label(&bound, &out, "rc-1").rect,
        rect(205.0, 0.0, 50.0, 20.0)
    );
    // End: 80 -> start = 320.
    assert_eq!(
        node_by_label(&bound, &out, "re-0").rect,
        rect(320.0, 20.0, 80.0, 20.0)
    );
    // SpaceBetween 0 children: 400x0, zero panic/division.
    assert_eq!(
        node_by_label(&bound, &out, "row-sb-0").rect,
        rect(0.0, 40.0, 400.0, 0.0)
    );
    // SpaceBetween 1 child: anchored at x=0.
    assert_eq!(
        node_by_label(&bound, &out, "sb1-0").rect,
        rect(0.0, 40.0, 60.0, 20.0)
    );
    // SpaceBetween 3 children: 40 + 60 + 40 = 140, total_gap = 20 -> free = 240 -> extra_gap = 120 -> step = 130.
    // x0=0..40, x1=170..230, x2=360..400.
    assert_eq!(
        node_by_label(&bound, &out, "sb3-0").rect,
        rect(0.0, 60.0, 40.0, 20.0)
    );
    assert_eq!(
        node_by_label(&bound, &out, "sb3-1").rect,
        rect(170.0, 60.0, 60.0, 20.0)
    );
    assert_eq!(
        node_by_label(&bound, &out, "sb3-2").rect,
        rect(360.0, 60.0, 40.0, 20.0)
    );
    // Loose(200) expands when justify != start, shrink-wraps when justify == start.
    assert_eq!(
        node_by_label(&bound, &out, "loose-justify-end").rect,
        rect(0.0, 80.0, 200.0, 20.0)
    );
    assert_eq!(
        node_by_label(&bound, &out, "lje-0").rect,
        rect(150.0, 80.0, 50.0, 20.0)
    );
    assert_eq!(
        node_by_label(&bound, &out, "loose-justify-start").rect,
        rect(0.0, 120.0, 50.0, 20.0)
    );

    // Page 3: row auto text (20 mono chars @ 6pt = 120pt) stays unwrapped on 1 line,
    // overflowing 100pt row by +20.0pt; explicit 140pt box keeps width 140 and overflows by +40.0pt.
    let unwrapped_text = node_by_label(&bound, &out, "unwrapped-auto-text");
    assert_eq!(unwrapped_text.rect, rect(0.0, 0.0, 120.0, 12.0));
    assert_eq!(unwrapped_text.content_size, size(120.0, 12.0));
    let row_ov = node_by_label(&bound, &out, "row-auto-text-ov");
    assert_eq!(row_ov.rect, rect(0.0, 0.0, 100.0, 12.0));
    assert_eq!(row_ov.content_size, size(120.0, 12.0));

    let explicit_ov = node_by_label(&bound, &out, "explicit-wider-than-stretch");
    assert_eq!(explicit_ov.rect, rect(0.0, 12.0, 140.0, 20.0));
    assert_eq!(explicit_ov.content_size, size(140.0, 20.0));

    let diags: Vec<(Option<&str>, DiagnosticCode, &str)> = out
        .diagnostics
        .iter()
        .map(|d| (d.label.as_deref(), d.code, d.message.as_str()))
        .collect();
    assert_eq!(
        diags,
        vec![
            (
                Some("row-auto-text-ov"),
                DiagnosticCode::Overflow,
                "horizontal overflow by +20pt"
            ),
            (
                Some("explicit-wider-than-stretch"),
                DiagnosticCode::Overflow,
                "horizontal overflow by +40pt"
            ),
        ]
    );
}

// ---------------------------------------------------------------------------
// Scenario 5: Single-pass auto-row valign: stretch & auto-width stack align: stretch
// ---------------------------------------------------------------------------

#[test]
fn scenario_5_single_pass_auto_cross_stretch_in_row_and_stack() {
    let fonts = default_latin_fonts();

    let doc = base_doc(
        500.0,
        400.0,
        json!([
            {
                "type": "page",
                "id": "p-auto-row",
                "root": {
                    "type": "stack",
                    "align": "stretch",
                    "children": [
                        {
                            "node": {
                                "type": "row",
                                "label": "auto-stretch-row",
                                "valign": "stretch",
                                "children": [
                                    {
                                        "node": {
                                            "type": "box",
                                            "label": "tall-sibling",
                                            "width": 50.0,
                                            "height": 100.0
                                        }
                                    },
                                    {
                                        "node": {
                                            "type": "box",
                                            "label": "center-card",
                                            "width": 80.0,
                                            "padding": { "top": 5.0, "right": 5.0, "bottom": 5.0, "left": 5.0 },
                                            "valign": "center",
                                            "child": {
                                                "type": "box",
                                                "label": "center-card-child",
                                                "width": 20.0,
                                                "height": 10.0
                                            }
                                        }
                                    },
                                    {
                                        "node": {
                                            "type": "box",
                                            "label": "end-card",
                                            "width": 80.0,
                                            "padding": { "top": 5.0, "right": 5.0, "bottom": 5.0, "left": 5.0 },
                                            "valign": "end",
                                            "child": {
                                                "type": "box",
                                                "label": "end-card-child",
                                                "width": 20.0,
                                                "height": 10.0
                                            }
                                        }
                                    },
                                    {
                                        "node": {
                                            "type": "box",
                                            "label": "explicit-height-card",
                                            "width": 40.0,
                                            "height": 20.0
                                        }
                                    },
                                    {
                                        "node": {
                                            "type": "rule",
                                            "label": "stretched-vrule",
                                            "direction": "vertical",
                                            "weight": 2.0,
                                            "color": "border"
                                        }
                                    },
                                    {
                                        "node": {
                                            "type": "box",
                                            "label": "card-with-internal-flex",
                                            "width": 60.0,
                                            "child": {
                                                "type": "stack",
                                                "label": "internal-vflex-stack",
                                                "children": [
                                                    {
                                                        "size": { "type": "flex", "weight": 1.0 },
                                                        "node": {
                                                            "type": "box",
                                                            "label": "internal-flex-child",
                                                            "height": 12.0
                                                        }
                                                    }
                                                ]
                                            }
                                        }
                                    }
                                ]
                            }
                        },
                        {
                            "node": {
                                "type": "box",
                                "label": "loose-row-wrapper",
                                "width": 200.0,
                                "height": 200.0,
                                "valign": "start",
                                "child": {
                                    "type": "row",
                                    "label": "loose-auto-stretch-row",
                                    "valign": "stretch",
                                    "children": [
                                        {
                                            "node": {
                                                "type": "box",
                                                "label": "loose-tall",
                                                "width": 40.0,
                                                "height": 60.0
                                            }
                                        },
                                        {
                                            "node": {
                                                "type": "rule",
                                                "label": "loose-vrule",
                                                "direction": "vertical",
                                                "weight": 1.0,
                                                "color": "border"
                                            }
                                        }
                                    ]
                                }
                            }
                        }
                    ]
                }
            },
            {
                "type": "page",
                "id": "p-auto-stack",
                "root": {
                    "type": "row",
                    "valign": "stretch",
                    "children": [
                        {
                            "node": {
                                "type": "stack",
                                "label": "auto-width-stretch-stack",
                                "align": "stretch",
                                "children": [
                                    {
                                        "node": {
                                            "type": "box",
                                            "label": "wide-sibling",
                                            "width": 200.0,
                                            "height": 20.0
                                        }
                                    },
                                    {
                                        "node": {
                                            "type": "box",
                                            "label": "stack-center-card",
                                            "height": 30.0,
                                            "padding": { "top": 0.0, "right": 10.0, "bottom": 0.0, "left": 10.0 },
                                            "align": "center",
                                            "child": {
                                                "type": "box",
                                                "label": "stack-center-child",
                                                "width": 40.0,
                                                "height": 10.0
                                            }
                                        }
                                    },
                                    {
                                        "node": {
                                            "type": "box",
                                            "label": "stack-maxw-card",
                                            "maxWidth": 120.0,
                                            "height": 30.0,
                                            "padding": { "top": 0.0, "right": 10.0, "bottom": 0.0, "left": 10.0 },
                                            "align": "end",
                                            "child": {
                                                "type": "box",
                                                "label": "stack-maxw-child",
                                                "width": 40.0,
                                                "height": 10.0
                                            }
                                        }
                                    },
                                    {
                                        "node": {
                                            "type": "box",
                                            "label": "stack-explicit-w",
                                            "width": 60.0,
                                            "height": 15.0
                                        }
                                    },
                                    {
                                        "node": {
                                            "type": "rule",
                                            "label": "stretched-hrule",
                                            "direction": "horizontal",
                                            "weight": 1.5,
                                            "color": "border"
                                        }
                                    }
                                ]
                            }
                        }
                    ]
                }
            }
        ]),
    );

    let (bound, out) = layout_value(&doc, &fonts);

    // Page 1: auto-height row stretches unsized boxes + vertical rule to 100pt in one pass.
    assert_eq!(
        node_by_label(&bound, &out, "auto-stretch-row").rect,
        rect(0.0, 0.0, 500.0, 100.0)
    );
    let center_card = node_by_label(&bound, &out, "center-card");
    assert_eq!(center_card.rect, rect(50.0, 0.0, 80.0, 100.0));
    assert_eq!(inner_rect_of(center_card), rect(55.0, 5.0, 70.0, 90.0));
    // Centered vertically in 90pt inner_h: y = 5 + (90 - 10)/2 = 45.
    assert_eq!(
        node_by_label(&bound, &out, "center-card-child").rect,
        rect(55.0, 45.0, 20.0, 10.0)
    );

    let end_card = node_by_label(&bound, &out, "end-card");
    assert_eq!(end_card.rect, rect(130.0, 0.0, 80.0, 100.0));
    assert_eq!(inner_rect_of(end_card), rect(135.0, 5.0, 70.0, 90.0));
    // End-aligned vertically in 90pt inner_h: y = 5 + (90 - 10) = 85.
    assert_eq!(
        node_by_label(&bound, &out, "end-card-child").rect,
        rect(135.0, 85.0, 20.0, 10.0)
    );

    // Explicit-height card stays 20pt tall.
    assert_eq!(
        node_by_label(&bound, &out, "explicit-height-card").rect,
        rect(210.0, 0.0, 40.0, 20.0)
    );
    // Vertical rule stretches to 100pt with zero UNBOUNDED_SIZE.
    assert_eq!(
        node_by_label(&bound, &out, "stretched-vrule").rect,
        rect(250.0, 0.0, 2.0, 100.0)
    );
    // Outer card with internal vertical flex still stretches to 100pt, while internal flex emits UNBOUNDED_SIZE.
    assert_eq!(
        node_by_label(&bound, &out, "card-with-internal-flex").rect,
        rect(252.0, 0.0, 60.0, 100.0)
    );

    // Loose(200)-cross auto-stretch row: vertical rule matches sibling (60pt), NOT 200pt!
    assert_eq!(
        node_by_label(&bound, &out, "loose-auto-stretch-row").rect,
        rect(0.0, 100.0, 41.0, 60.0)
    );
    assert_eq!(
        node_by_label(&bound, &out, "loose-vrule").rect,
        rect(40.0, 100.0, 1.0, 60.0)
    );

    // Page 2: symmetric auto-width stack(align: stretch).
    assert_eq!(
        node_by_label(&bound, &out, "auto-width-stretch-stack").rect,
        rect(0.0, 0.0, 200.0, 400.0)
    );
    let stack_center = node_by_label(&bound, &out, "stack-center-card");
    assert_eq!(stack_center.rect, rect(0.0, 20.0, 200.0, 30.0));
    assert_eq!(inner_rect_of(stack_center), rect(10.0, 20.0, 180.0, 30.0));
    // Child width 40 centered inside 180: x = 10 + (180 - 40)/2 = 80.
    assert_eq!(
        node_by_label(&bound, &out, "stack-center-child").rect,
        rect(80.0, 20.0, 40.0, 10.0)
    );
    // maxWidth 120 caps stretch from 200 to 120; child end-aligned inside 100: x = 10 + 60 = 70.
    let stack_maxw = node_by_label(&bound, &out, "stack-maxw-card");
    assert_eq!(stack_maxw.rect, rect(0.0, 50.0, 120.0, 30.0));
    assert_eq!(inner_rect_of(stack_maxw), rect(10.0, 50.0, 100.0, 30.0));
    assert_eq!(
        node_by_label(&bound, &out, "stack-maxw-child").rect,
        rect(70.0, 50.0, 40.0, 10.0)
    );
    // Explicit width stays 60pt.
    assert_eq!(
        node_by_label(&bound, &out, "stack-explicit-w").rect,
        rect(0.0, 80.0, 60.0, 15.0)
    );
    // Horizontal rule stretches to 200pt with zero UNBOUNDED_SIZE.
    assert_eq!(
        node_by_label(&bound, &out, "stretched-hrule").rect,
        rect(0.0, 95.0, 200.0, 1.5)
    );

    // Strictly ONE diagnostic: internal-vflex-stack UNBOUNDED_SIZE!
    assert_eq!(out.diagnostics.len(), 1);
    let d = &out.diagnostics[0];
    assert_eq!(d.code, DiagnosticCode::UnboundedSize);
    assert_eq!(d.severity, Severity::Error);
    assert_eq!(d.label.as_deref(), Some("internal-vflex-stack"));
    assert_eq!(
        d.message,
        "unbounded vertical axis on stack: flex children require a bounded main axis"
    );
}

// ---------------------------------------------------------------------------
// Scenario 6: rule boundedness and sizing
// ---------------------------------------------------------------------------

#[test]
fn scenario_6_rule_boundedness_and_sizing() {
    let fonts = default_latin_fonts();

    let doc = base_doc(
        300.0,
        200.0,
        json!([
            {
                "type": "page",
                "id": "p-rules",
                "root": {
                    "type": "stack",
                    "align": "stretch",
                    "children": [
                        {
                            "node": {
                                "type": "rule",
                                "label": "tight-hrule",
                                "direction": "horizontal",
                                "weight": 2.0,
                                "color": "border"
                            }
                        },
                        {
                            "node": {
                                "type": "box",
                                "width": 150.0,
                                "height": 10.0,
                                "align": "start",
                                "valign": "center",
                                "child": {
                                    "type": "rule",
                                    "label": "loose-hrule",
                                    "direction": "horizontal",
                                    "weight": 1.5,
                                    "color": "border"
                                }
                            }
                        },
                        {
                            "node": {
                                "type": "box",
                                "width": 100.0,
                                "height": 40.0,
                                "align": "center",
                                "valign": "start",
                                "child": {
                                    "type": "rule",
                                    "label": "loose-vrule",
                                    "direction": "vertical",
                                    "weight": 3.0,
                                    "color": "border"
                                }
                            }
                        },
                        {
                            "node": {
                                "type": "box",
                                "width": 80.0,
                                "height": 2.0,
                                "child": {
                                    "type": "rule",
                                    "label": "thick-hrule-ov",
                                    "direction": "horizontal",
                                    "weight": 5.0,
                                    "color": "border"
                                }
                            }
                        },
                        {
                            "node": {
                                "type": "box",
                                "width": 2.0,
                                "height": 20.0,
                                "child": {
                                    "type": "rule",
                                    "label": "thick-vrule-ov",
                                    "direction": "vertical",
                                    "weight": 6.0,
                                    "color": "border"
                                }
                            }
                        },
                        {
                            "node": {
                                "type": "row",
                                "valign": "start",
                                "children": [
                                    {
                                        "node": {
                                            "type": "rule",
                                            "label": "unbounded-hrule",
                                            "direction": "horizontal",
                                            "weight": 1.0,
                                            "color": "border"
                                        }
                                    },
                                    {
                                        "node": {
                                            "type": "rule",
                                            "label": "unbounded-vrule",
                                            "direction": "vertical",
                                            "weight": 1.0,
                                            "color": "border"
                                        }
                                    }
                                ]
                            }
                        }
                    ]
                }
            }
        ]),
    );

    let (bound, out) = layout_value(&doc, &fonts);

    assert_eq!(
        node_by_label(&bound, &out, "tight-hrule").rect,
        rect(0.0, 0.0, 300.0, 2.0)
    );
    // Loose 150x10, valign: center -> y = 2 + (10 - 1.5)/2 = 6.25.
    assert_rect_approx(
        node_by_label(&bound, &out, "loose-hrule").rect,
        rect(0.0, 6.25, 150.0, 1.5),
    );
    // Loose 100x40, align: center -> x = (100 - 3)/2 = 48.5.
    assert_rect_approx(
        node_by_label(&bound, &out, "loose-vrule").rect,
        rect(48.5, 12.0, 3.0, 40.0),
    );
    // Cross-axis weight > max: resolves to (slot, weight) and emits OVERFLOW.
    assert_eq!(
        node_by_label(&bound, &out, "thick-hrule-ov").rect,
        rect(0.0, 52.0, 80.0, 5.0)
    );
    assert_eq!(
        node_by_label(&bound, &out, "thick-vrule-ov").rect,
        rect(0.0, 54.0, 6.0, 20.0)
    );
    // Unbounded rules resolve to 0pt on main axis and emit UNBOUNDED_SIZE.
    assert_eq!(
        node_by_label(&bound, &out, "unbounded-hrule").rect,
        rect(0.0, 74.0, 0.0, 1.0)
    );
    assert_eq!(
        node_by_label(&bound, &out, "unbounded-vrule").rect,
        rect(0.0, 74.0, 1.0, 0.0)
    );

    let diags: Vec<(Option<&str>, DiagnosticCode, &str)> = out
        .diagnostics
        .iter()
        .map(|d| (d.label.as_deref(), d.code, d.message.as_str()))
        .collect();
    assert_eq!(
        diags,
        vec![
            (
                Some("thick-hrule-ov"),
                DiagnosticCode::Overflow,
                "vertical overflow by +3pt"
            ),
            (
                Some("thick-vrule-ov"),
                DiagnosticCode::Overflow,
                "horizontal overflow by +4pt"
            ),
            (
                Some("unbounded-hrule"),
                DiagnosticCode::UnboundedSize,
                "unbounded horizontal axis on rule: rule requires a bounded main axis"
            ),
            (
                Some("unbounded-vrule"),
                DiagnosticCode::UnboundedSize,
                "unbounded vertical axis on rule: rule requires a bounded main axis"
            ),
        ]
    );
}

// ---------------------------------------------------------------------------
// Scenario 7: Single-point OVERFLOW, UNBOUNDED_SIZE, MISSING_GLYPH & sorting
// ---------------------------------------------------------------------------

#[test]
fn scenario_7_single_point_overflow_unbounded_recovery_missing_glyph_and_sorting() {
    let fonts = default_latin_fonts();

    let doc = base_doc(
        300.0,
        200.0,
        json!([
            {
                "type": "page",
                "id": "p-diags-2",
                "root": {
                    "type": "stack",
                    "align": "start",
                    "children": [
                        {
                            "node": {
                                "type": "box",
                                "label": "text-ov-box-plural",
                                "width": 200.0,
                                "height": 40.0,
                                "child": {
                                    "type": "text",
                                    "label": "text-ov-plural",
                                    "textStyle": "body",
                                    "runs": [{ "type": "text", "text": "L1\nL2\nL3\nL4\nL5" }]
                                }
                            }
                        },
                        {
                            "node": {
                                "type": "box",
                                "label": "text-ov-box-singular",
                                "width": 200.0,
                                "height": 20.0,
                                "child": {
                                    "type": "text",
                                    "label": "text-ov-singular",
                                    "textStyle": "body",
                                    "runs": [{ "type": "text", "text": "L1\nL2" }]
                                }
                            }
                        },
                        {
                            "node": {
                                "type": "box",
                                "label": "stack-ov-wrapper",
                                "width": 100.0,
                                "height": 50.0,
                                "child": {
                                    "type": "stack",
                                    "label": "overflowing-stack",
                                    "gap": 10.0,
                                    "children": [
                                        { "node": { "type": "box", "height": 30.0 } },
                                        { "node": { "type": "box", "height": 30.0 } }
                                    ]
                                }
                            }
                        },
                        {
                            "node": {
                                "type": "box",
                                "label": "row-ov-wrapper",
                                "width": 60.0,
                                "height": 20.0,
                                "child": {
                                    "type": "row",
                                    "label": "overflowing-row",
                                    "gap": 5.0,
                                    "children": [
                                        { "node": { "type": "box", "width": 40.0, "height": 10.0 } },
                                        { "node": { "type": "box", "width": 40.0, "height": 10.0 } }
                                    ]
                                }
                            }
                        }
                    ]
                }
            },
            {
                "type": "page",
                "id": "p-recovery-and-glyphs",
                "root": {
                    "type": "stack",
                    "align": "start",
                    "children": [
                        {
                            "node": {
                                "type": "stack",
                                "label": "unbounded-stack-both",
                                "justify": "space-between",
                                "children": [
                                    {
                                        "size": { "type": "flex", "weight": 1.0 },
                                        "node": {
                                            "type": "text",
                                            "label": "missing-single-in-recovery",
                                            "textStyle": "body",
                                            "runs": [{ "type": "text", "text": "Hi 世世" }]
                                        }
                                    }
                                ]
                            }
                        },
                        {
                            "node": {
                                "type": "row",
                                "children": [
                                    {
                                        "node": {
                                            "type": "row",
                                            "label": "unbounded-row-justify",
                                            "justify": "center",
                                            "children": [
                                                {
                                                    "node": {
                                                        "type": "text",
                                                        "label": "missing-two-dedup",
                                                        "textStyle": "body",
                                                        "runs": [{ "type": "text", "text": "世界世!" }]
                                                    }
                                                }
                                            ]
                                        }
                                    }
                                ]
                            }
                        },
                        {
                            "node": {
                                "type": "text",
                                "label": "missing-ten-unique",
                                "textStyle": "body",
                                "runs": [{
                                    "type": "text",
                                    "text": "一二三四五六七八九十一"
                                }]
                            }
                        }
                    ]
                }
            }
        ]),
    );

    let (bound, out) = layout_value(&doc, &fonts);

    // Every single NodeId in 0..doc.node_count() is populated even after UNBOUNDED_SIZE recovery.
    assert_eq!(out.layout.node_count(), bound.node_count());
    assert!(out.layout.node_count() > 10);

    // Text overflow rect vs content_size check.
    let text_ov_plural = node_by_label(&bound, &out, "text-ov-plural");
    assert_eq!(text_ov_plural.rect.height(), pt(40.0));
    assert_eq!(text_ov_plural.content_size.height(), pt(70.0));

    // Overflowing stack & row clamp rect to parent max while preserving unclipped content_size.
    let ov_stack = node_by_label(&bound, &out, "overflowing-stack");
    assert_eq!(ov_stack.rect.height(), pt(50.0));
    assert_eq!(ov_stack.content_size.height(), pt(70.0));
    let ov_row = node_by_label(&bound, &out, "overflowing-row");
    assert_eq!(ov_row.rect.width(), pt(60.0));
    assert_eq!(ov_row.content_size.width(), pt(85.0));

    // Zero duplicate ancestor OVERFLOWs on wrappers!
    for wrapper in [
        "text-ov-box-plural",
        "text-ov-box-singular",
        "stack-ov-wrapper",
        "row-ov-wrapper",
    ] {
        assert!(
            out.diagnostics
                .iter()
                .all(|d| d.label.as_deref() != Some(wrapper)),
            "unexpected duplicate diagnostic on wrapper {wrapper}"
        );
    }

    // Verify every diagnostic field (1-based page, page_id, node_id, 0-based ast_path, label, severity, message).
    for d in &out.diagnostics {
        assert_eq!(d.severity, Severity::Error);
        assert!(d.page.is_some());
        assert!(d.page_id.is_some());
        assert!(d.node_id.is_some());
        assert!(d.ast_path.is_some());
    }

    let summary: Vec<(u32, &str, &str, &str, DiagnosticCode, &str)> = out
        .diagnostics
        .iter()
        .map(|d| {
            (
                d.page.unwrap().get(),
                d.page_id.as_deref().unwrap(),
                d.ast_path.as_deref().unwrap(),
                d.label.as_deref().unwrap(),
                d.code,
                d.message.as_str(),
            )
        })
        .collect();

    assert_eq!(
        summary,
        vec![
            (
                1,
                "p-diags-2",
                "pages[0].root.children[0].node.child",
                "text-ov-plural",
                DiagnosticCode::Overflow,
                "vertical overflow by +30pt (~3 lines)"
            ),
            (
                1,
                "p-diags-2",
                "pages[0].root.children[1].node.child",
                "text-ov-singular",
                DiagnosticCode::Overflow,
                "vertical overflow by +8pt (~1 line)"
            ),
            (
                1,
                "p-diags-2",
                "pages[0].root.children[2].node.child",
                "overflowing-stack",
                DiagnosticCode::Overflow,
                "vertical overflow by +20pt"
            ),
            (
                1,
                "p-diags-2",
                "pages[0].root.children[3].node.child",
                "overflowing-row",
                DiagnosticCode::Overflow,
                "horizontal overflow by +25pt"
            ),
            (
                2,
                "p-recovery-and-glyphs",
                "pages[1].root.children[0].node",
                "unbounded-stack-both",
                DiagnosticCode::UnboundedSize,
                "unbounded vertical axis on stack: flex children and non-start justify require a bounded main axis"
            ),
            (
                2,
                "p-recovery-and-glyphs",
                "pages[1].root.children[0].node.children[0].node",
                "missing-single-in-recovery",
                DiagnosticCode::MissingGlyph,
                "missing glyph: U+4E16"
            ),
            (
                2,
                "p-recovery-and-glyphs",
                "pages[1].root.children[1].node.children[0].node",
                "unbounded-row-justify",
                DiagnosticCode::UnboundedSize,
                "unbounded horizontal axis on row: non-start justify requires a bounded main axis"
            ),
            (
                2,
                "p-recovery-and-glyphs",
                "pages[1].root.children[1].node.children[0].node.children[0].node",
                "missing-two-dedup",
                DiagnosticCode::MissingGlyph,
                "missing glyphs: U+4E16, U+754C"
            ),
            (
                2,
                "p-recovery-and-glyphs",
                "pages[1].root.children[2].node",
                "missing-ten-unique",
                DiagnosticCode::MissingGlyph,
                "missing 10 unique glyphs: U+4E00, U+4E8C, U+4E09, U+56DB, U+4E94, U+516D, U+4E03, U+516B (+2 more)"
            ),
        ]
    );
}

#[test]
fn overflow_anchoring_flex_zero_budget_text_alignment_and_horizontal_text_overflow() {
    let fonts = default_latin_fonts();

    let doc = base_doc(
        200.0,
        240.0,
        json!([
            {
                "type": "page",
                "id": "p-edge",
                "root": {
                    "type": "stack",
                    "align": "center",
                    "children": [
                        {
                            "node": {
                                "type": "box",
                                "label": "centered-ov-child",
                                "width": 240.0,
                                "height": 20.0
                            }
                        },
                        {
                            "node": {
                                "type": "box",
                                "label": "aspect-h-ov-parent",
                                "width": 200.0,
                                "height": 40.0,
                                "align": "end",
                                "child": {
                                    "type": "box",
                                    "label": "aspect-h-ov-child",
                                    "width": 160.0,
                                    "aspect": 2.0
                                }
                            }
                        },
                        {
                            "node": {
                                "type": "row",
                                "label": "row-auto-starves-flex",
                                "gap": 10.0,
                                "children": [
                                    {
                                        "size": { "type": "auto" },
                                        "node": {
                                            "type": "box",
                                            "label": "starve-auto",
                                            "width": 220.0,
                                            "height": 20.0
                                        }
                                    },
                                    {
                                        "size": { "type": "flex", "weight": 1.0 },
                                        "node": {
                                            "type": "box",
                                            "label": "starved-flex"
                                        }
                                    }
                                ]
                            }
                        },
                        {
                            "node": {
                                "type": "box",
                                "label": "narrow-text-wrap",
                                "width": 30.0,
                                "height": 40.0,
                                "child": {
                                    "type": "text",
                                    "label": "horiz-text-ov",
                                    "textStyle": "mono",
                                    "runs": [{ "type": "text", "text": "ABCDEFGHIJ" }]
                                }
                            }
                        }
                    ]
                }
            },
            {
                "type": "page",
                "id": "p-text-align-integration",
                "root": {
                    "type": "stack",
                    "align": "end",
                    "children": [
                        {
                            "node": {
                                "type": "text",
                                "label": "loose-end-text",
                                "textStyle": "mono",
                                "align": "end",
                                "runs": [{ "type": "text", "text": "Hi\nLonger" }]
                            }
                        },
                        {
                            "node": {
                                "type": "box",
                                "width": 200.0,
                                "align": "stretch",
                                "child": {
                                    "type": "text",
                                    "label": "tight-center-text",
                                    "textStyle": "mono",
                                    "align": "center",
                                    "runs": [{ "type": "text", "text": "Hi\nLonger" }]
                                }
                            }
                        }
                    ]
                }
            }
        ]),
    );

    let (bound, out) = layout_value(&doc, &fonts);

    // Overflowing child in stack(align: center) anchors at x=0 (not -20).
    assert_eq!(
        node_by_label(&bound, &out, "centered-ov-child").rect,
        rect(0.0, 0.0, 240.0, 20.0)
    );
    // width=160, aspect=2.0 -> height=80 > parent 40 (+40.0pt vertical OVERFLOW); aligned at end x=40.
    assert_eq!(
        node_by_label(&bound, &out, "aspect-h-ov-child").rect,
        rect(40.0, 20.0, 160.0, 80.0)
    );
    // Row auto (220) + gap (10) = 230 > 200 (+30.0pt horizontal OVERFLOW); flex slot receives 0pt.
    assert_eq!(
        node_by_label(&bound, &out, "row-auto-starves-flex").rect,
        rect(0.0, 60.0, 200.0, 20.0)
    );
    assert_eq!(
        node_by_label(&bound, &out, "starved-flex").rect,
        rect(230.0, 60.0, 0.0, 0.0)
    );
    // Horizontal text overflow (10 mono chars = 60pt > 30pt -> +30.0pt, NO line hint).
    let horiz_text = node_by_label(&bound, &out, "horiz-text-ov");
    assert_eq!(horiz_text.rect.width(), pt(30.0));
    assert_eq!(horiz_text.content_size.width(), pt(60.0));

    // Page 2: Loose(200) end-aligned text shrink-wraps to 36pt (6 chars * 6pt) positioned at x=164;
    // line 0 ("Hi", 12pt) has offset_x = 24pt (36 - 12), line 1 ("Longer", 36pt) has offset_x = 0pt!
    let loose_end = node_by_label(&bound, &out, "loose-end-text");
    assert_eq!(loose_end.rect, rect(164.0, 0.0, 36.0, 24.0));
    let LaidOutNodeKind::Text(loose_shaped) = &loose_end.kind else {
        panic!("expected Text node");
    };
    assert_eq!(loose_shaped.lines[0].offset_x, pt(24.0));
    assert_eq!(loose_shaped.lines[1].offset_x, Pt::ZERO);

    // Tight(200) center-aligned text fills 200pt width; line 0 (12pt) at 94pt, line 1 (36pt) at 82pt.
    let tight_center = node_by_label(&bound, &out, "tight-center-text");
    assert_eq!(tight_center.rect, rect(0.0, 24.0, 200.0, 24.0));
    let LaidOutNodeKind::Text(tight_shaped) = &tight_center.kind else {
        panic!("expected Text node");
    };
    assert_eq!(tight_shaped.lines[0].offset_x, pt(94.0));
    assert_eq!(tight_shaped.lines[1].offset_x, pt(82.0));

    let diags: Vec<(Option<&str>, DiagnosticCode, &str)> = out
        .diagnostics
        .iter()
        .map(|d| (d.label.as_deref(), d.code, d.message.as_str()))
        .collect();
    assert_eq!(
        diags,
        vec![
            (
                Some("centered-ov-child"),
                DiagnosticCode::Overflow,
                "horizontal overflow by +40pt"
            ),
            (
                Some("aspect-h-ov-child"),
                DiagnosticCode::Overflow,
                "vertical overflow by +40pt"
            ),
            (
                Some("row-auto-starves-flex"),
                DiagnosticCode::Overflow,
                "horizontal overflow by +30pt"
            ),
            (
                Some("horiz-text-ov"),
                DiagnosticCode::Overflow,
                "horizontal overflow by +30pt"
            ),
        ]
    );
}

#[test]
fn extreme_f32_overflow_saturates_without_dropping_diagnostics() {
    let fonts = default_latin_fonts();
    let max_pt = Pt::non_negative("max", f32::MAX).unwrap();

    let doc = base_doc(
        100.0,
        100.0,
        json!([
            {
                "type": "page",
                "id": "p-extreme-stack",
                "root": {
                    "type": "stack",
                    "label": "huge-stack",
                    "children": [
                        { "node": { "type": "box", "height": 2.0e38 } },
                        { "node": { "type": "box", "height": 2.0e38 } }
                    ]
                }
            },
            {
                "type": "page",
                "id": "p-extreme-flex-stack",
                "root": {
                    "type": "stack",
                    "label": "huge-flex-stack",
                    "children": [
                        { "size": { "type": "auto" }, "node": { "type": "box", "height": 2.0e38 } },
                        { "size": { "type": "auto" }, "node": { "type": "box", "height": 2.0e38 } },
                        { "size": { "type": "flex", "weight": 1.0 }, "node": { "type": "box", "label": "starved-huge-flex" } }
                    ]
                }
            },
            {
                "type": "page",
                "id": "p-extreme-aspect",
                "root": {
                    "type": "box",
                    "label": "huge-aspect-box",
                    "width": 100.0,
                    "aspect": 1.0e-37
                }
            },
            {
                "type": "page",
                "id": "p-extreme-insets",
                "size": { "width": 3.0e38, "height": 100.0 },
                "root": {
                    "type": "box",
                    "label": "huge-insets-box",
                    "width": 3.0e38,
                    "height": 50.0,
                    "padding": { "top": 0.0, "right": 2.0e38, "bottom": 0.0, "left": 2.0e38 }
                }
            },
            {
                "type": "page",
                "id": "p-extreme-insets-max",
                "size": { "width": f32::MAX, "height": 100.0 },
                "root": {
                    "type": "box",
                    "label": "max-width-insets-box",
                    "width": f32::MAX,
                    "height": 50.0,
                    "padding": { "top": 0.0, "right": f32::MAX, "bottom": 0.0, "left": f32::MAX }
                }
            },
            {
                "type": "page",
                "id": "p-extreme-unbounded-sum",
                "root": {
                    "type": "stack",
                    "children": [
                        {
                            "node": {
                                "type": "stack",
                                "label": "unbounded-huge-inner",
                                "children": [
                                    { "node": { "type": "box", "height": 2.0e38 } },
                                    { "node": { "type": "box", "height": 2.0e38 } }
                                ]
                            }
                        }
                    ]
                }
            }
        ]),
    );

    let (bound, out) = layout_value(&doc, &fonts);

    // Extreme aspect saturates height to f32::MAX (never collapses to 0pt).
    let aspect_box = node_by_label(&bound, &out, "huge-aspect-box");
    assert_eq!(aspect_box.rect.width(), pt(100.0));
    assert_eq!(aspect_box.rect.height(), max_pt);

    // Extreme padding sum (4e38 > 3e38 and 2*f32::MAX > f32::MAX) clamps inner width to 0pt.
    let insets_box = node_by_label(&bound, &out, "huge-insets-box");
    assert_eq!(inner_rect_of(insets_box).width(), Pt::ZERO);
    let max_insets_box = node_by_label(&bound, &out, "max-width-insets-box");
    assert_eq!(inner_rect_of(max_insets_box).width(), Pt::ZERO);

    // Unbounded inner stack saturates to f32::MAX (never collapses to 0pt).
    let unbounded_inner = node_by_label(&bound, &out, "unbounded-huge-inner");
    assert_eq!(unbounded_inner.rect.height(), max_pt);
    assert_eq!(unbounded_inner.content_size.height(), max_pt);

    // All 5 bounded overflow sources + the parent of unbounded-huge-inner emit OVERFLOW.
    let ov_labels: Vec<(Option<&str>, DiagnosticCode)> = out
        .diagnostics
        .iter()
        .map(|d| (d.label.as_deref(), d.code))
        .collect();
    assert_eq!(
        ov_labels,
        vec![
            (Some("huge-stack"), DiagnosticCode::Overflow),
            (Some("huge-flex-stack"), DiagnosticCode::Overflow),
            (Some("huge-aspect-box"), DiagnosticCode::Overflow),
            (Some("huge-insets-box"), DiagnosticCode::Overflow),
            (Some("max-width-insets-box"), DiagnosticCode::Overflow),
            (None, DiagnosticCode::Overflow),
        ]
    );
    for d in &out.diagnostics {
        assert_eq!(d.severity, Severity::Error);
    }
}

// -----------------------------------------------------------------------------
// S07 Scenario 3: Closed-form tracks, spans, Core Law 4 alignment & 12x6 seams
// -----------------------------------------------------------------------------

#[test]
fn s07_scenario_3_closed_form_tracks_spans_alignment_and_exact_12x6_seams() {
    let fonts = default_latin_fonts();

    // Page 0: Mixed pt(0) + pt + unequal fr columns, mixed pt + auto + unequal fr rows,
    // pinned single-cell & multi-cell spans, and Core Law 4 stretch vs explicit box sizing.
    // Width = 510pt, colGap = 10pt (3 gaps = 30pt), pt = 0 + 80 = 80pt -> fr budget = 400pt -> 100pt, 300pt.
    // Col edges: [0..0], [10..90], [100..200], [210..510].
    // Height = 240pt, rowGap = 10pt (3 gaps = 30pt), pt = 30pt, auto row 1 = 30pt -> fr budget = 150pt -> 50pt, 100pt.
    // Row edges: [0..30], [40..70], [80..130], [140..240].
    let page_mixed = json!({
        "type": "page",
        "id": "mixed",
        "size": { "width": 510.0, "height": 240.0 },
        "root": {
            "type": "grid",
            "label": "mixed-grid",
            "columns": [
                { "type": "pt", "value": 0.0 },
                { "type": "pt", "value": 80.0 },
                { "type": "fr", "weight": 1.0 },
                { "type": "fr", "weight": 3.0 }
            ],
            "rows": [
                { "type": "pt", "value": 30.0 },
                { "type": "auto" },
                { "type": "fr", "weight": 1.0 },
                { "type": "fr", "weight": 2.0 }
            ],
            "colGap": 10.0,
            "rowGap": 10.0,
            "align": "stretch",
            "valign": "stretch",
            "children": [
                {
                    "col": 0,
                    "row": 0,
                    "node": { "type": "box", "label": "zero-col-box" }
                },
                {
                    "col": 1,
                    "row": 0,
                    "colSpan": 2,
                    "node": { "type": "box", "label": "col-span-stretched" }
                },
                {
                    "col": 1,
                    "row": 1,
                    "node": { "type": "box", "label": "auto-row-driver", "height": 30.0 }
                },
                {
                    "col": 2,
                    "row": 2,
                    "node": { "type": "box", "label": "explicit-in-stretch", "width": 40.0, "height": 20.0 }
                },
                {
                    "col": 3,
                    "row": 2,
                    "rowSpan": 2,
                    "node": { "type": "box", "label": "row-span-stretched" }
                }
            ]
        }
    });

    // Page 1: Alignments (start, center, end) + Loose constraint shrink-to-fit on pt-only vs fr expansion.
    let page_align = json!({
        "type": "page",
        "id": "align-and-loose",
        "size": { "width": 400.0, "height": 300.0 },
        "root": {
            "type": "box",
            "align": "start",
            "valign": "start",
            "child": {
                "type": "stack",
                "gap": 10.0,
                "children": [
                    {
                        "node": {
                            "type": "grid",
                            "label": "center-grid",
                            "columns": [
                                { "type": "pt", "value": 100.0 },
                                { "type": "pt", "value": 100.0 }
                            ],
                            "rows": [{ "type": "pt", "value": 60.0 }],
                            "colGap": 20.0,
                            "align": "center",
                            "valign": "end",
                            "children": [
                                {
                                    "col": 0,
                                    "row": 0,
                                    "node": { "type": "box", "label": "c0", "width": 40.0, "height": 20.0 }
                                },
                                {
                                    "col": 1,
                                    "row": 0,
                                    "node": { "type": "box", "label": "c1", "width": 60.0, "height": 10.0 }
                                }
                            ]
                        }
                    },
                    {
                        "node": {
                            "type": "grid",
                            "label": "end-grid",
                            "columns": [
                                { "type": "fr", "weight": 1.0 },
                                { "type": "fr", "weight": 1.0 }
                            ],
                            "rows": [{ "type": "pt", "value": 40.0 }],
                            "align": "end",
                            "valign": "center",
                            "children": [
                                {
                                    "col": 0,
                                    "row": 0,
                                    "node": { "type": "box", "label": "e0", "width": 50.0, "height": 10.0 }
                                }
                            ]
                        }
                    }
                ]
            }
        }
    });

    // Page 2: 12x6 1fr gap: 0 consulting hairline grid on non-divisible A4 dimensions (595 x 842).
    let mut cells_12x6 = Vec::with_capacity(72);
    for r in 0..6_u32 {
        for c in 0..12_u32 {
            cells_12x6.push(json!({
                "col": c,
                "row": r,
                "node": {
                    "type": "box",
                    "label": format!("cell-{r}-{c}")
                }
            }));
        }
    }
    let page_12x6 = json!({
        "type": "page",
        "id": "hairline-12x6",
        "size": { "width": 595.0, "height": 842.0 },
        "root": {
            "type": "grid",
            "label": "grid-12x6",
            "columns": vec![json!({ "type": "fr", "weight": 1.0 }); 12],
            "rows": vec![json!({ "type": "fr", "weight": 1.0 }); 6],
            "align": "stretch",
            "valign": "stretch",
            "children": cells_12x6
        }
    });

    let doc = base_doc(510.0, 240.0, json!([page_mixed, page_align, page_12x6]));
    let (bound, out) = layout_value(&doc, &fonts);
    assert!(out.diagnostics.is_empty(), "diags: {:?}", out.diagnostics);

    // Page 0 checks.
    assert_eq!(
        node_by_label(&bound, &out, "mixed-grid").rect,
        rect(0.0, 0.0, 510.0, 240.0)
    );
    assert_eq!(
        node_by_label(&bound, &out, "zero-col-box").rect,
        rect(0.0, 0.0, 0.0, 30.0)
    );
    assert_eq!(
        node_by_label(&bound, &out, "col-span-stretched").rect,
        rect(10.0, 0.0, 190.0, 30.0)
    );
    assert_eq!(
        node_by_label(&bound, &out, "auto-row-driver").rect,
        rect(10.0, 40.0, 80.0, 30.0)
    );
    // Core Law 4: explicit box inside stretch cell keeps 40x20 and aligns at slot start (100, 80).
    assert_eq!(
        node_by_label(&bound, &out, "explicit-in-stretch").rect,
        rect(100.0, 80.0, 40.0, 20.0)
    );
    assert_eq!(
        node_by_label(&bound, &out, "row-span-stretched").rect,
        rect(210.0, 80.0, 300.0, 160.0)
    );

    // Page 1 checks: pt-only grid shrinks to 220pt under Loose(400); fr grid expands to 400pt under Loose(400).
    assert_eq!(
        node_by_label(&bound, &out, "center-grid").rect,
        rect(0.0, 0.0, 220.0, 60.0)
    );
    assert_eq!(
        node_by_label(&bound, &out, "c0").rect,
        rect(30.0, 40.0, 40.0, 20.0)
    );
    assert_eq!(
        node_by_label(&bound, &out, "c1").rect,
        rect(140.0, 50.0, 60.0, 10.0)
    );
    assert_eq!(
        node_by_label(&bound, &out, "end-grid").rect,
        rect(0.0, 70.0, 400.0, 40.0)
    );
    assert_eq!(
        node_by_label(&bound, &out, "e0").rect,
        rect(150.0, 85.0, 50.0, 10.0)
    );

    // Page 2 checks: exact bit-for-bit edge-to-edge seams on 12x6 1fr gap: 0 hairline grid.
    let grid_12x6 = node_by_label(&bound, &out, "grid-12x6");
    assert_eq!(grid_12x6.rect, rect(0.0, 0.0, 595.0, 842.0));
    for r in 0..6_u32 {
        let first_col = node_by_label(&bound, &out, &format!("cell-{r}-0")).rect;
        assert_eq!(first_col.x(), Pt::ZERO);
        for c in 0..11_u32 {
            let left = node_by_label(&bound, &out, &format!("cell-{r}-{c}")).rect;
            let right = node_by_label(&bound, &out, &format!("cell-{r}-{}", c + 1)).rect;
            assert_eq!(
                left.right(),
                Some(right.x()),
                "horizontal seam mismatch between ({r},{c}) and ({r},{})",
                c + 1
            );
        }
        let last_col = node_by_label(&bound, &out, &format!("cell-{r}-11")).rect;
        assert_eq!(last_col.right(), Some(pt(595.0)));
    }
    for c in 0..12_u32 {
        let first_row = node_by_label(&bound, &out, &format!("cell-0-{c}")).rect;
        assert_eq!(first_row.y(), Pt::ZERO);
        for r in 0..5_u32 {
            let top = node_by_label(&bound, &out, &format!("cell-{r}-{c}")).rect;
            let bottom = node_by_label(&bound, &out, &format!("cell-{}-{c}", r + 1)).rect;
            assert_eq!(
                top.bottom(),
                Some(bottom.y()),
                "vertical seam mismatch between ({r},{c}) and ({},{c})",
                r + 1
            );
        }
        let last_row = node_by_label(&bound, &out, &format!("cell-5-{c}")).rect;
        assert_eq!(last_row.bottom(), Some(pt(842.0)));
    }
}

// -----------------------------------------------------------------------------
// S07 Scenario 4: All-auto wrapping & single-pass auto-row valign: stretch
// -----------------------------------------------------------------------------

#[test]
fn s07_scenario_4_auto_wrapping_no_phantom_row_and_auto_row_valign_stretch() {
    let fonts = default_latin_fonts();

    // Page 0: All-auto row-major wrapping with exact last-column fill (no phantom trailing row)
    // and colSpan wrapping onto a second row.
    let page_wrap = json!({
        "type": "page",
        "id": "auto-wrap",
        "size": { "width": 320.0, "height": 300.0 },
        "root": {
            "type": "stack",
            "gap": 10.0,
            "children": [
                {
                    "node": {
                        "type": "grid",
                        "label": "exact-fill-grid",
                        "columns": [
                            { "type": "fr", "weight": 1.0 },
                            { "type": "fr", "weight": 1.0 },
                            { "type": "fr", "weight": 1.0 }
                        ],
                        "colGap": 10.0,
                        "rowGap": 20.0,
                        "align": "stretch",
                        "children": [
                            { "colSpan": 2, "node": { "type": "box", "label": "ef-0", "height": 25.0 } },
                            { "colSpan": 1, "node": { "type": "box", "label": "ef-1", "height": 15.0 } }
                        ]
                    }
                },
                {
                    "node": {
                        "type": "grid",
                        "label": "wrap-grid",
                        "columns": [
                            { "type": "pt", "value": 100.0 },
                            { "type": "pt", "value": 100.0 },
                            { "type": "pt", "value": 100.0 }
                        ],
                        "rows": [
                            { "type": "auto" },
                            { "type": "auto" }
                        ],
                        "colGap": 10.0,
                        "rowGap": 12.0,
                        "align": "stretch",
                        "children": [
                            { "colSpan": 2, "node": { "type": "box", "label": "w-0", "height": 20.0 } },
                            { "colSpan": 2, "node": { "type": "box", "label": "w-1", "height": 30.0 } },
                            { "colSpan": 1, "node": { "type": "box", "label": "w-2", "height": 18.0 } }
                        ]
                    }
                }
            ]
        }
    });

    // Page 1: Auto-row `valign: stretch` on implicit (`rows: None`) and explicit (`rows: [auto]`) rows:
    // - unsized box with `box.valign: end` stretches to tallest sibling (80pt) and aligns its child at bottom;
    // - explicit-height box stays unstretched (24pt);
    // - direct vertical rule stretches to 80pt without emitting UNBOUNDED_SIZE.
    let page_stretch = json!({
        "type": "page",
        "id": "auto-stretch",
        "size": { "width": 400.0, "height": 300.0 },
        "root": {
            "type": "stack",
            "gap": 10.0,
            "children": [
                {
                    "node": {
                        "type": "grid",
                        "label": "stretch-grid",
                        "columns": [
                            { "type": "pt", "value": 100.0 },
                            { "type": "pt", "value": 100.0 },
                            { "type": "pt", "value": 100.0 },
                            { "type": "pt", "value": 100.0 }
                        ],
                        "align": "stretch",
                        "valign": "stretch",
                        "children": [
                            {
                                "node": {
                                    "type": "box",
                                    "label": "stretched-card",
                                    "padding": { "top": 4.0, "right": 4.0, "bottom": 6.0, "left": 4.0 },
                                    "align": "stretch",
                                    "valign": "end",
                                    "child": {
                                        "type": "box",
                                        "label": "card-inner",
                                        "height": 16.0
                                    }
                                }
                            },
                            {
                                "node": {
                                    "type": "box",
                                    "label": "explicit-short-box",
                                    "height": 24.0
                                }
                            },
                            {
                                "node": {
                                    "type": "box",
                                    "label": "tall-sibling",
                                    "height": 80.0
                                }
                            },
                            {
                                "node": {
                                    "type": "rule",
                                    "label": "stretched-vrule",
                                    "direction": "vertical",
                                    "weight": 2.0,
                                    "color": "ink"
                                }
                            }
                        ]
                    }
                },
                {
                    "node": {
                        "type": "grid",
                        "label": "explicit-auto-stretch-grid",
                        "columns": [
                            { "type": "pt", "value": 100.0 },
                            { "type": "pt", "value": 100.0 },
                            { "type": "pt", "value": 100.0 }
                        ],
                        "rows": [
                            { "type": "auto" },
                            { "type": "pt", "value": 30.0 }
                        ],
                        "align": "stretch",
                        "valign": "stretch",
                        "children": [
                            {
                                "node": {
                                    "type": "box",
                                    "label": "exp-stretched-card",
                                    "align": "stretch",
                                    "valign": "center",
                                    "child": {
                                        "type": "box",
                                        "label": "exp-card-inner",
                                        "height": 20.0
                                    }
                                }
                            },
                            {
                                "node": {
                                    "type": "box",
                                    "label": "exp-tall-sibling",
                                    "height": 60.0
                                }
                            },
                            {
                                "node": {
                                    "type": "rule",
                                    "label": "exp-stretched-vrule",
                                    "direction": "vertical",
                                    "weight": 1.5,
                                    "color": "ink"
                                }
                            }
                        ]
                    }
                }
            ]
        }
    });

    // Page 2: Internal vertical flex stack inside an auto row emits UNBOUNDED_SIZE (zero 2-pass re-layout).
    let page_unbounded_inner = json!({
        "type": "page",
        "id": "auto-row-inner-flex",
        "size": { "width": 300.0, "height": 200.0 },
        "root": {
            "type": "grid",
            "columns": [
                { "type": "fr", "weight": 1.0 },
                { "type": "fr", "weight": 1.0 }
            ],
            "rows": [{ "type": "auto" }],
            "align": "stretch",
            "valign": "stretch",
            "children": [
                {
                    "node": {
                        "type": "box",
                        "height": 60.0
                    }
                },
                {
                    "node": {
                        "type": "box",
                        "child": {
                            "type": "stack",
                            "label": "inner-flex-stack",
                            "children": [
                                {
                                    "size": { "type": "flex", "weight": 1.0 },
                                    "node": { "type": "box", "height": 10.0 }
                                }
                            ]
                        }
                    }
                }
            ]
        }
    });

    let doc = base_doc(
        400.0,
        300.0,
        json!([page_wrap, page_stretch, page_unbounded_inner]),
    );
    let (bound, out) = layout_value(&doc, &fonts);

    // Page 0: No phantom trailing row when final item fills last column.
    let ef_grid = node_by_label(&bound, &out, "exact-fill-grid");
    assert_eq!(ef_grid.rect, rect(0.0, 0.0, 320.0, 25.0));
    assert_eq!(ef_grid.content_size, size(320.0, 25.0));
    assert_eq!(
        node_by_label(&bound, &out, "ef-0").rect,
        rect(0.0, 0.0, 210.0, 25.0)
    );
    assert_eq!(
        node_by_label(&bound, &out, "ef-1").rect,
        rect(220.0, 0.0, 100.0, 15.0)
    );

    // Wrap grid: w-0 at (0,0) span 2, w-1 wraps to (1,0) span 2, w-2 at (1,2) span 1.
    let w_grid = node_by_label(&bound, &out, "wrap-grid");
    assert_eq!(w_grid.rect, rect(0.0, 35.0, 320.0, 62.0));
    assert_eq!(
        node_by_label(&bound, &out, "w-0").rect,
        rect(0.0, 35.0, 210.0, 20.0)
    );
    assert_eq!(
        node_by_label(&bound, &out, "w-1").rect,
        rect(0.0, 67.0, 210.0, 30.0)
    );
    assert_eq!(
        node_by_label(&bound, &out, "w-2").rect,
        rect(220.0, 67.0, 100.0, 18.0)
    );

    // Page 1: O(1) post-measure stretch on auto row.
    let stretched_card = node_by_label(&bound, &out, "stretched-card");
    assert_eq!(stretched_card.rect, rect(0.0, 0.0, 100.0, 80.0));
    assert_eq!(inner_rect_of(stretched_card), rect(4.0, 4.0, 92.0, 70.0));
    // box.valign: end -> inner_y (4) + (70 - 16) = 58pt.
    assert_eq!(
        node_by_label(&bound, &out, "card-inner").rect,
        rect(4.0, 58.0, 92.0, 16.0)
    );
    // Explicit-height box stays unstretched.
    assert_eq!(
        node_by_label(&bound, &out, "explicit-short-box").rect,
        rect(100.0, 0.0, 100.0, 24.0)
    );
    // Direct vertical rule stretches to 80pt height.
    assert_eq!(
        node_by_label(&bound, &out, "stretched-vrule").rect,
        rect(300.0, 0.0, 2.0, 80.0)
    );

    // Explicit `rows: [auto, pt(30)]` auto-row stretch (starts at y = 80 + 10 = 90pt).
    assert_eq!(
        node_by_label(&bound, &out, "explicit-auto-stretch-grid").rect,
        rect(0.0, 90.0, 300.0, 90.0)
    );
    assert_eq!(
        node_by_label(&bound, &out, "exp-stretched-card").rect,
        rect(0.0, 90.0, 100.0, 60.0)
    );
    assert_eq!(
        node_by_label(&bound, &out, "exp-card-inner").rect,
        rect(0.0, 110.0, 100.0, 20.0)
    );
    assert_eq!(
        node_by_label(&bound, &out, "exp-stretched-vrule").rect,
        rect(200.0, 90.0, 1.5, 60.0)
    );

    // Page 2: Only one diagnostic across all 3 pages — UNBOUNDED_SIZE on inner-flex-stack.
    assert_eq!(out.diagnostics.len(), 1, "diags: {:?}", out.diagnostics);
    let diag = &out.diagnostics[0];
    assert_eq!(diag.code, DiagnosticCode::UnboundedSize);
    assert_eq!(diag.severity, Severity::Error);
    assert_eq!(diag.page, Some(NonZeroU32::new(3).unwrap()));
    assert_eq!(diag.label.as_deref(), Some("inner-flex-stack"));
}

// -----------------------------------------------------------------------------
// S07 Scenario 5: Grid diagnostics (OOB, collision, unbounded, overflow) & recovery
// -----------------------------------------------------------------------------

#[test]
fn s07_scenario_5_grid_diagnostics_recovery_and_sparse_rows() {
    let fonts = default_latin_fonts();

    // Page 0: Pinned OOB (col OOB, row OOB, u32::MAX overflow-safe OOB, OOB does not claim cells)
    // and multi-cell + transitive GRID_COLLISION.
    let page_pinned_errors = json!({
        "type": "page",
        "id": "pinned-errs",
        "size": { "width": 300.0, "height": 200.0 },
        "root": {
            "type": "grid",
            "label": "pinned-err-grid",
            "columns": [
                { "type": "pt", "value": 100.0 },
                { "type": "pt", "value": 100.0 },
                { "type": "pt", "value": 100.0 }
            ],
            "rows": [
                { "type": "pt", "value": 50.0 },
                { "type": "pt", "value": 50.0 }
            ],
            "align": "stretch",
            "valign": "stretch",
            "children": [
                // 0: col-only OOB spanning col 0..5 -> must NOT claim (0, 0).
                {
                    "col": 0,
                    "row": 0,
                    "colSpan": 5,
                    "node": { "type": "box", "label": "oob-wide", "width": 12.0, "height": 12.0 }
                },
                // 1: row-only OOB (in-bounds col 0, row 1 + rowSpan 2 = 3 > 2) -> must NOT claim (1, 0).
                {
                    "col": 0,
                    "row": 1,
                    "rowSpan": 2,
                    "node": { "type": "box", "label": "oob-row-only", "width": 18.0, "height": 14.0 }
                },
                // 2: u32::MAX overflow-safe col & row OOB.
                {
                    "col": u32::MAX,
                    "row": u32::MAX,
                    "colSpan": 2,
                    "rowSpan": 2,
                    "node": { "type": "box", "label": "oob-u32max", "width": 15.0, "height": 15.0 }
                },
                // 3: valid owner occupying (0,0), (0,1), (1,0), (1,1).
                {
                    "col": 0,
                    "row": 0,
                    "colSpan": 2,
                    "rowSpan": 2,
                    "node": { "type": "box", "label": "owner-0" }
                },
                // 4: collides at (col=1, row=0) AND (col=1, row=1) with children[3], and claims (col=2, row=0), (col=2, row=1).
                // Must emit ONLY ONE GRID_COLLISION citing (col=1, row=0) and children[3].
                {
                    "col": 1,
                    "row": 0,
                    "colSpan": 2,
                    "rowSpan": 2,
                    "node": { "type": "box", "label": "collider-1" }
                },
                // 5: transitive collision at (col=2, row=1) with children[4].
                {
                    "col": 2,
                    "row": 1,
                    "node": { "type": "box", "label": "collider-2" }
                }
            ]
        }
    });

    // Page 1: Auto mode OOB (`colSpan > cols` without advancing cursor, and explicit row overflow).
    let page_auto_oob = json!({
        "type": "page",
        "id": "auto-oob",
        "size": { "width": 200.0, "height": 100.0 },
        "root": {
            "type": "grid",
            "label": "auto-oob-grid",
            "columns": [
                { "type": "pt", "value": 100.0 },
                { "type": "pt", "value": 100.0 }
            ],
            "rows": [{ "type": "pt", "value": 40.0 }],
            "align": "stretch",
            "valign": "stretch",
            "children": [
                { "colSpan": 1, "node": { "type": "box", "label": "auto-ok-0" } },
                // colSpan > 2 -> OOB, cursor stays at (0, 1).
                { "colSpan": 3, "node": { "type": "box", "label": "auto-too-wide", "width": 25.0, "height": 10.0 } },
                // Places at (0, 1), proving cursor did NOT advance on auto-too-wide.
                { "colSpan": 1, "node": { "type": "box", "label": "auto-ok-1" } },
                // Wraps to row 1 >= 1 -> OOB.
                { "colSpan": 1, "node": { "type": "box", "label": "auto-row-overflow", "width": 30.0, "height": 10.0 } }
            ]
        }
    });

    // Page 2: Unbounded `fr` columns and `fr` rows (both inside an auto-sized row inside a stack).
    let page_unbounded = json!({
        "type": "page",
        "id": "unbounded-fr",
        "size": { "width": 400.0, "height": 300.0 },
        "root": {
            "type": "stack",
            "children": [
                {
                    "node": {
                        "type": "row",
                        "children": [
                            {
                                "node": {
                                    "type": "grid",
                                    "label": "both-fr-unbounded",
                                    "columns": [
                                        { "type": "pt", "value": 40.0 },
                                        { "type": "fr", "weight": 1.0 }
                                    ],
                                    "rows": [
                                        { "type": "pt", "value": 20.0 },
                                        { "type": "fr", "weight": 2.0 }
                                    ],
                                    "align": "stretch",
                                    "valign": "stretch",
                                    "children": [
                                        { "col": 1, "row": 1, "node": { "type": "box", "label": "zeroed-fr-cell" } }
                                    ]
                                }
                            }
                        ]
                    }
                }
            ]
        }
    });

    // Page 3: Fixed tracks + gaps overflow (clamping fr to 0pt) & auto rows overflow under rows: None.
    let page_overflow = json!({
        "type": "page",
        "id": "track-overflow",
        "size": { "width": 120.0, "height": 100.0 },
        "root": {
            "type": "grid",
            "label": "overflow-grid",
            "columns": [
                { "type": "pt", "value": 100.0 },
                { "type": "pt", "value": 30.0 },
                { "type": "fr", "weight": 1.0 }
            ],
            "rows": [
                { "type": "pt", "value": 60.0 },
                { "type": "auto" },
                { "type": "fr", "weight": 1.0 }
            ],
            "colGap": 10.0,
            "rowGap": 10.0,
            "align": "stretch",
            "valign": "stretch",
            "children": [
                { "col": 2, "row": 0, "node": { "type": "box", "label": "clamped-col-fr" } },
                { "col": 0, "row": 1, "node": { "type": "box", "label": "auto-tall", "height": 50.0 } },
                { "col": 0, "row": 2, "node": { "type": "box", "label": "clamped-row-fr" } }
            ]
        }
    });

    // Page 4: Sparse pinned row under rows: None (`row = 1_000_000` with rowGap: 10.0 -> no OOM, exact OVERFLOW).
    let page_sparse = json!({
        "type": "page",
        "id": "sparse-pinned",
        "size": { "width": 200.0, "height": 500.0 },
        "root": {
            "type": "grid",
            "label": "sparse-grid",
            "columns": [{ "type": "pt", "value": 100.0 }],
            "rowGap": 10.0,
            "children": [
                { "col": 0, "row": 0, "node": { "type": "box", "label": "sparse-top", "height": 20.0 } },
                { "col": 0, "row": 1_000_000, "node": { "type": "box", "label": "sparse-far", "height": 30.0 } }
            ]
        }
    });

    // Page 5: Sparse pinned row under rows: None with rowGap: 0.0 -> zero vertical overflow.
    let page_sparse_zero_gap = json!({
        "type": "page",
        "id": "sparse-zero-gap",
        "size": { "width": 200.0, "height": 500.0 },
        "root": {
            "type": "grid",
            "label": "sparse-zero-gap-grid",
            "columns": [{ "type": "pt", "value": 100.0 }],
            "rowGap": 0.0,
            "children": [
                { "col": 0, "row": 0, "node": { "type": "box", "label": "sz-top", "height": 20.0 } },
                { "col": 0, "row": 1_000_000, "node": { "type": "box", "label": "sz-far", "height": 30.0 } }
            ]
        }
    });

    // Page 6: Loose parent with `rows: None` and all children OOB (`outer_h == 0pt`).
    // OOB fallback uses parent `Loose(max_bound)` (200x100), emitting ONLY GRID_OUT_OF_BOUNDS
    // with zero spurious secondary OVERFLOW on the 40x30 OOB child.
    let page_loose_all_oob = json!({
        "type": "page",
        "id": "loose-all-oob",
        "size": { "width": 200.0, "height": 100.0 },
        "root": {
            "type": "box",
            "align": "start",
            "valign": "start",
            "child": {
                "type": "grid",
                "label": "loose-all-oob-grid",
                "columns": [{ "type": "pt", "value": 100.0 }],
                "children": [
                    {
                        "col": 2,
                        "row": 0,
                        "node": { "type": "box", "label": "loose-oob-child", "width": 40.0, "height": 30.0 }
                    }
                ]
            }
        }
    });

    let doc = base_doc(
        300.0,
        200.0,
        json!([
            page_pinned_errors,
            page_auto_oob,
            page_unbounded,
            page_overflow,
            page_sparse,
            page_sparse_zero_gap,
            page_loose_all_oob
        ]),
    );
    let (bound, out) = layout_value(&doc, &fonts);

    // Page 0 geometry & recovery checks.
    assert_eq!(
        node_by_label(&bound, &out, "oob-wide").rect,
        rect(0.0, 0.0, 12.0, 12.0)
    );
    assert_eq!(
        node_by_label(&bound, &out, "oob-row-only").rect,
        rect(0.0, 0.0, 18.0, 14.0)
    );
    assert_eq!(
        node_by_label(&bound, &out, "oob-u32max").rect,
        rect(0.0, 0.0, 15.0, 15.0)
    );
    assert_eq!(
        node_by_label(&bound, &out, "owner-0").rect,
        rect(0.0, 0.0, 200.0, 100.0)
    );
    // Colliding items still place at their declared in-bounds cell rects.
    assert_eq!(
        node_by_label(&bound, &out, "collider-1").rect,
        rect(100.0, 0.0, 200.0, 100.0)
    );
    assert_eq!(
        node_by_label(&bound, &out, "collider-2").rect,
        rect(200.0, 50.0, 100.0, 50.0)
    );

    // Page 1 geometry & recovery checks.
    assert_eq!(
        node_by_label(&bound, &out, "auto-ok-0").rect,
        rect(0.0, 0.0, 100.0, 40.0)
    );
    assert_eq!(
        node_by_label(&bound, &out, "auto-too-wide").rect,
        rect(0.0, 0.0, 25.0, 10.0)
    );
    assert_eq!(
        node_by_label(&bound, &out, "auto-ok-1").rect,
        rect(100.0, 0.0, 100.0, 40.0)
    );
    assert_eq!(
        node_by_label(&bound, &out, "auto-row-overflow").rect,
        rect(0.0, 0.0, 30.0, 10.0)
    );

    // Page 2: unbounded fr tracks resolve to 0pt while pt tracks remain intact.
    assert_eq!(
        node_by_label(&bound, &out, "both-fr-unbounded").rect,
        rect(0.0, 0.0, 40.0, 20.0)
    );
    assert_eq!(
        node_by_label(&bound, &out, "zeroed-fr-cell").rect,
        rect(40.0, 20.0, 0.0, 0.0)
    );

    // Page 3: overflow clamps fr tracks to 0pt; content_size reflects full tracks_total.
    let ov_grid = node_by_label(&bound, &out, "overflow-grid");
    assert_eq!(ov_grid.rect, rect(0.0, 0.0, 120.0, 100.0));
    assert_eq!(ov_grid.content_size, size(150.0, 130.0));
    assert_eq!(
        node_by_label(&bound, &out, "clamped-col-fr").rect,
        rect(150.0, 0.0, 0.0, 60.0)
    );
    assert_eq!(
        node_by_label(&bound, &out, "clamped-row-fr").rect,
        rect(0.0, 130.0, 100.0, 0.0)
    );

    // Page 4 & 5: sparse pinned rows preserve exact `row_gap * row` spacing without OOM.
    assert_eq!(
        node_by_label(&bound, &out, "sparse-top").rect,
        rect(0.0, 0.0, 0.0, 20.0)
    );
    assert_eq!(
        node_by_label(&bound, &out, "sparse-far").rect,
        rect(0.0, 10_000_020.0, 0.0, 30.0)
    );
    assert_eq!(
        node_by_label(&bound, &out, "sz-top").rect,
        rect(0.0, 0.0, 0.0, 20.0)
    );
    assert_eq!(
        node_by_label(&bound, &out, "sz-far").rect,
        rect(0.0, 20.0, 0.0, 30.0)
    );

    // Page 6: Loose parent with outer_h == 0pt recovers OOB child without spurious OVERFLOW.
    assert_eq!(
        node_by_label(&bound, &out, "loose-all-oob-grid").rect,
        rect(0.0, 0.0, 100.0, 0.0)
    );
    assert_eq!(
        node_by_label(&bound, &out, "loose-oob-child").rect,
        rect(0.0, 0.0, 40.0, 30.0)
    );

    // Verify exact collected diagnostics across pages 1–7 (zero on page 6; only GRID_OUT_OF_BOUNDS on page 7).
    let summary: Vec<_> = out
        .diagnostics
        .iter()
        .map(|d| {
            assert_eq!(d.severity, Severity::Error);
            (
                d.page.unwrap().get(),
                d.code,
                d.node_id,
                d.ast_path.as_deref(),
                d.label.as_deref(),
            )
        })
        .collect();
    assert_eq!(
        summary,
        vec![
            (
                1,
                DiagnosticCode::GridOutOfBounds,
                Some(node_id_by_label(&bound, "oob-wide")),
                Some("pages[0].root.children[0].node"),
                Some("oob-wide"),
            ),
            (
                1,
                DiagnosticCode::GridOutOfBounds,
                Some(node_id_by_label(&bound, "oob-row-only")),
                Some("pages[0].root.children[1].node"),
                Some("oob-row-only"),
            ),
            (
                1,
                DiagnosticCode::GridOutOfBounds,
                Some(node_id_by_label(&bound, "oob-u32max")),
                Some("pages[0].root.children[2].node"),
                Some("oob-u32max"),
            ),
            (
                1,
                DiagnosticCode::GridCollision,
                Some(node_id_by_label(&bound, "collider-1")),
                Some("pages[0].root.children[4].node"),
                Some("collider-1"),
            ),
            (
                1,
                DiagnosticCode::GridCollision,
                Some(node_id_by_label(&bound, "collider-2")),
                Some("pages[0].root.children[5].node"),
                Some("collider-2"),
            ),
            (
                2,
                DiagnosticCode::GridOutOfBounds,
                Some(node_id_by_label(&bound, "auto-too-wide")),
                Some("pages[1].root.children[1].node"),
                Some("auto-too-wide"),
            ),
            (
                2,
                DiagnosticCode::GridOutOfBounds,
                Some(node_id_by_label(&bound, "auto-row-overflow")),
                Some("pages[1].root.children[3].node"),
                Some("auto-row-overflow"),
            ),
            (
                3,
                DiagnosticCode::UnboundedSize,
                Some(node_id_by_label(&bound, "both-fr-unbounded")),
                Some("pages[2].root.children[0].node.children[0].node"),
                Some("both-fr-unbounded"),
            ),
            (
                3,
                DiagnosticCode::UnboundedSize,
                Some(node_id_by_label(&bound, "both-fr-unbounded")),
                Some("pages[2].root.children[0].node.children[0].node"),
                Some("both-fr-unbounded"),
            ),
            (
                4,
                DiagnosticCode::Overflow,
                Some(node_id_by_label(&bound, "overflow-grid")),
                Some("pages[3].root"),
                Some("overflow-grid"),
            ),
            (
                4,
                DiagnosticCode::Overflow,
                Some(node_id_by_label(&bound, "overflow-grid")),
                Some("pages[3].root"),
                Some("overflow-grid"),
            ),
            (
                5,
                DiagnosticCode::Overflow,
                Some(node_id_by_label(&bound, "sparse-grid")),
                Some("pages[4].root"),
                Some("sparse-grid"),
            ),
            (
                7,
                DiagnosticCode::GridOutOfBounds,
                Some(node_id_by_label(&bound, "loose-oob-child")),
                Some("pages[6].root.child.children[0].node"),
                Some("loose-oob-child"),
            ),
        ]
    );

    // Check specific diagnostic messages for OOB variants, collisions, unbounded axes, and overflow excess.
    assert!(out.diagnostics[0].message.contains("col 0"));
    assert!(out.diagnostics[0].message.contains("colSpan 5"));
    assert!(out.diagnostics[0].message.contains("3 columns"));
    assert!(!out.diagnostics[0].message.contains("rows"));

    assert!(out.diagnostics[1].message.contains("row 1"));
    assert!(out.diagnostics[1].message.contains("rowSpan 2"));
    assert!(out.diagnostics[1].message.contains("2 rows"));
    assert!(!out.diagnostics[1].message.contains("columns"));

    let u32_max_str = u32::MAX.to_string();
    assert!(out.diagnostics[2].message.contains(&u32_max_str));
    assert!(out.diagnostics[2].message.contains("2 rows"));
    assert!(out.diagnostics[2].message.contains("3 columns"));

    assert_eq!(
        out.diagnostics[3].message,
        "grid item collides at cell (col=1, row=0) with children[3]"
    );
    assert_eq!(
        out.diagnostics[4].message,
        "grid item collides at cell (col=2, row=1) with children[4]"
    );

    assert!(out.diagnostics[7].message.contains("horizontal"));
    assert!(out.diagnostics[7].message.contains("grid"));
    assert!(out.diagnostics[8].message.contains("vertical"));
    assert!(out.diagnostics[8].message.contains("grid"));

    assert_eq!(out.diagnostics[9].message, "horizontal overflow by +30pt");
    assert_eq!(out.diagnostics[10].message, "vertical overflow by +30pt");
    assert!(
        out.diagnostics[11]
            .message
            .contains("vertical overflow by +9999550pt"),
        "actual message: {}",
        out.diagnostics[11].message
    );
}

// -----------------------------------------------------------------------------
// S08 Scenario 3: `layer` bounded positioning, alignment, inset, Core Law 4 & overflow
// -----------------------------------------------------------------------------

#[test]
fn s08_scenario_3_layer_bounded_positioning_alignment_insets_core_law_4_and_overflow() {
    let fonts = default_latin_fonts();

    // Page 0: Tight page root (400 x 300) exercising full-bleed scrim, width-stretched bottom stack,
    // corner badge, centered item, Core Law 4 explicit width/height & aspect boxes, and horizontal/vertical rules.
    let page_tight = json!({
        "type": "page",
        "id": "layer-tight",
        "size": { "width": 400.0, "height": 300.0 },
        "root": {
            "type": "layer",
            "label": "tight-layer",
            "children": [
                {
                    "align": "stretch",
                    "valign": "stretch",
                    "node": { "type": "box", "label": "scrim" }
                },
                {
                    "align": "stretch",
                    "valign": "end",
                    "inset": { "top": 20.0, "right": 30.0, "bottom": 25.0, "left": 15.0 },
                    "node": {
                        "type": "stack",
                        "label": "bottom-stack",
                        "gap": 6.0,
                        "align": "stretch",
                        "children": [
                            {
                                "node": {
                                    "type": "text",
                                    "label": "bottom-copy",
                                    "textStyle": "body",
                                    "runs": [{ "type": "text", "text": "Cover Headline" }]
                                }
                            },
                            {
                                "node": { "type": "box", "label": "bottom-bar", "height": 10.0 }
                            }
                        ]
                    }
                },
                {
                    "align": "end",
                    "valign": "start",
                    "inset": { "top": 10.0, "right": 12.0, "bottom": 0.0, "left": 0.0 },
                    "node": { "type": "box", "label": "corner-badge", "width": 60.0, "height": 24.0 }
                },
                {
                    "align": "center",
                    "valign": "center",
                    "inset": { "top": 10.0, "right": 20.0, "bottom": 30.0, "left": 40.0 },
                    "node": { "type": "box", "label": "centered-mark", "width": 100.0, "height": 40.0 }
                },
                {
                    "align": "stretch",
                    "valign": "stretch",
                    "inset": { "top": 15.0, "right": 10.0, "bottom": 10.0, "left": 20.0 },
                    "node": { "type": "box", "label": "explicit-in-stretch", "width": 80.0, "height": 30.0 }
                },
                {
                    "align": "stretch",
                    "valign": "stretch",
                    "inset": { "top": 50.0, "right": 50.0, "bottom": 50.0, "left": 50.0 },
                    "node": { "type": "box", "label": "aspect-in-stretch", "aspect": 2.0 }
                },
                {
                    "align": "stretch",
                    "valign": "end",
                    "inset": { "top": 0.0, "right": 20.0, "bottom": 8.0, "left": 20.0 },
                    "node": {
                        "type": "rule",
                        "label": "bottom-hrule",
                        "direction": "horizontal",
                        "weight": 2.0,
                        "color": "ink"
                    }
                },
                {
                    "align": "center",
                    "valign": "stretch",
                    "inset": { "top": 10.0, "right": 0.0, "bottom": 10.0, "left": 0.0 },
                    "node": {
                        "type": "rule",
                        "label": "center-vrule",
                        "direction": "vertical",
                        "weight": 1.5,
                        "color": "ink"
                    }
                }
            ]
        }
    });

    // Page 1: Loose bounded parent box (`align: start, valign: start`, padding 20) + empty layer.
    let page_loose = json!({
        "type": "page",
        "id": "layer-loose",
        "size": { "width": 300.0, "height": 200.0 },
        "root": {
            "type": "box",
            "width": 240.0,
            "height": 160.0,
            "padding": { "top": 20.0, "right": 20.0, "bottom": 20.0, "left": 20.0 },
            "align": "start",
            "valign": "start",
            "child": {
                "type": "layer",
                "label": "loose-layer",
                "children": [
                    {
                        "align": "end",
                        "valign": "end",
                        "inset": { "top": 5.0, "right": 10.0, "bottom": 15.0, "left": 5.0 },
                        "node": {
                            "type": "box",
                            "label": "empty-holder",
                            "width": 80.0,
                            "height": 50.0,
                            "align": "start",
                            "valign": "start",
                            "child": {
                                "type": "layer",
                                "label": "empty-layer",
                                "children": []
                            }
                        }
                    }
                ]
            }
        }
    });

    // Page 2: Child overflow inside inset slot vs. oversized inset sum on layer.
    let page_overflow = json!({
        "type": "page",
        "id": "layer-overflow",
        "size": { "width": 200.0, "height": 100.0 },
        "root": {
            "type": "layer",
            "label": "overflow-layer",
            "children": [
                {
                    "align": "start",
                    "valign": "start",
                    "inset": { "top": 10.0, "right": 20.0, "bottom": 10.0, "left": 20.0 },
                    "node": {
                        "type": "box",
                        "label": "oversized-child",
                        "width": 190.0,
                        "height": 95.0
                    }
                },
                {
                    "align": "stretch",
                    "valign": "stretch",
                    "inset": { "top": 60.0, "right": 150.0, "bottom": 65.0, "left": 90.0 },
                    "node": {
                        "type": "box",
                        "label": "clamped-inset-child"
                    }
                }
            ]
        }
    });

    let doc = base_doc(400.0, 300.0, json!([page_tight, page_loose, page_overflow]));
    let (bound, out) = layout_value(&doc, &fonts);

    // Page 0 geometry assertions.
    let tight_layer = node_by_label(&bound, &out, "tight-layer");
    assert_eq!(tight_layer.rect, rect(0.0, 0.0, 400.0, 300.0));
    assert_eq!(
        node_by_label(&bound, &out, "scrim").rect,
        rect(0.0, 0.0, 400.0, 300.0)
    );

    let bottom_copy = node_by_label(&bound, &out, "bottom-copy");
    let expected_stack_h = bottom_copy.rect.height().get() + 6.0 + 10.0;
    let bottom_stack = node_by_label(&bound, &out, "bottom-stack");
    assert_eq!(
        bottom_stack.rect,
        rect(
            15.0,
            300.0 - 25.0 - expected_stack_h,
            355.0,
            expected_stack_h
        )
    );
    assert_eq!(
        node_by_label(&bound, &out, "bottom-bar").rect.width(),
        pt(355.0)
    );

    assert_eq!(
        node_by_label(&bound, &out, "corner-badge").rect,
        rect(328.0, 10.0, 60.0, 24.0)
    );
    assert_eq!(
        node_by_label(&bound, &out, "centered-mark").rect,
        rect(160.0, 120.0, 100.0, 40.0)
    );
    assert_eq!(
        node_by_label(&bound, &out, "explicit-in-stretch").rect,
        rect(20.0, 15.0, 80.0, 30.0)
    );
    assert_eq!(
        node_by_label(&bound, &out, "aspect-in-stretch").rect,
        rect(50.0, 50.0, 300.0, 150.0)
    );
    assert_eq!(
        node_by_label(&bound, &out, "bottom-hrule").rect,
        rect(20.0, 290.0, 360.0, 2.0)
    );
    assert_eq!(
        node_by_label(&bound, &out, "center-vrule").rect,
        rect(199.25, 10.0, 1.5, 280.0)
    );

    // Page 1 geometry assertions: Loose parent box -> layer fills inner (200x120); empty layer fills (80x50) with 0 content.
    let loose_layer = node_by_label(&bound, &out, "loose-layer");
    assert_eq!(loose_layer.rect, rect(20.0, 20.0, 200.0, 120.0));
    // Child at align: end, valign: end inside inset {5, 10, 15, 5} -> slot (185x100) at (25, 25):
    // dx = 25 + (185 - 80) = 130, dy = 25 + (100 - 50) = 75.
    assert_eq!(
        node_by_label(&bound, &out, "empty-holder").rect,
        rect(130.0, 75.0, 80.0, 50.0)
    );
    let empty_layer = node_by_label(&bound, &out, "empty-layer");
    assert_eq!(empty_layer.rect, rect(130.0, 75.0, 80.0, 50.0));
    assert_eq!(empty_layer.content_size, size(0.0, 0.0));

    // Page 2 geometry & diagnostic assertions.
    let ov_layer = node_by_label(&bound, &out, "overflow-layer");
    assert_eq!(ov_layer.rect, rect(0.0, 0.0, 200.0, 100.0));
    // Child 0: inset_w (40) + content_w (190) = 230, inset_h (20) + content_h (95) = 115.
    // Child 1: inset_w (240) + content_w (0) = 240, inset_h (125) + content_h (0) = 125 (strictly dominates Child 0).
    assert_eq!(ov_layer.content_size, size(240.0, 125.0));
    assert_eq!(
        node_by_label(&bound, &out, "oversized-child").rect,
        rect(20.0, 10.0, 190.0, 95.0)
    );
    assert_eq!(
        node_by_label(&bound, &out, "clamped-inset-child").rect,
        rect(90.0, 60.0, 0.0, 0.0)
    );

    // Zero diagnostics on Pages 0 and 1; exactly 4 diagnostics on Page 2 (2 on layer for children[1].inset, 2 on oversized-child).
    let actual: Vec<(u32, DiagnosticCode, Option<&str>, &str)> = out
        .diagnostics
        .iter()
        .map(|d| {
            (
                d.page.map_or(0, NonZeroU32::get),
                d.code,
                d.label.as_deref(),
                d.message.as_str(),
            )
        })
        .collect();
    assert_eq!(
        actual,
        vec![
            (
                3,
                DiagnosticCode::Overflow,
                Some("overflow-layer"),
                "horizontal overflow by +40pt (children[1].inset)",
            ),
            (
                3,
                DiagnosticCode::Overflow,
                Some("overflow-layer"),
                "vertical overflow by +25pt (children[1].inset)",
            ),
            (
                3,
                DiagnosticCode::Overflow,
                Some("oversized-child"),
                "horizontal overflow by +30pt",
            ),
            (
                3,
                DiagnosticCode::Overflow,
                Some("oversized-child"),
                "vertical overflow by +15pt",
            ),
        ]
    );
}

// -----------------------------------------------------------------------------
// S08 Scenario 4: `layer` unbounded axis rejection, child recovery & EmitBlocked
// -----------------------------------------------------------------------------

#[test]
fn s08_scenario_4_layer_unbounded_rejection_recovery_and_emit_blocked() {
    let fonts = default_latin_fonts();

    // Page 0: Horizontal unbounded (`auto` child of `row` on bounded page -> W=Unbounded, H=Tight(200)).
    let page_unbounded_h = json!({
        "type": "page",
        "id": "unbounded-h",
        "size": { "width": 300.0, "height": 200.0 },
        "root": {
            "type": "row",
            "valign": "stretch",
            "children": [{
                "node": {
                    "type": "layer",
                    "label": "layer-unbounded-h",
                    "children": [
                        {
                            "inset": { "top": 10.0, "right": 15.0, "bottom": 10.0, "left": 12.0 },
                            "node": { "type": "box", "label": "h-desc-box", "width": 80.0, "height": 40.0 }
                        },
                        {
                            "node": {
                                "type": "text",
                                "label": "h-desc-text",
                                "textStyle": "body",
                                "runs": [{ "type": "text", "text": "Miss:中" }]
                            }
                        }
                    ]
                }
            }]
        }
    });

    // Page 1: Vertical unbounded (`auto` child of `stack` on bounded page -> W=Tight(300), H=Unbounded).
    let page_unbounded_v = json!({
        "type": "page",
        "id": "unbounded-v",
        "size": { "width": 300.0, "height": 200.0 },
        "root": {
            "type": "stack",
            "align": "stretch",
            "children": [{
                "node": {
                    "type": "layer",
                    "label": "layer-unbounded-v",
                    "children": [
                        {
                            "inset": { "top": 8.0, "right": 10.0, "bottom": 8.0, "left": 10.0 },
                            "node": { "type": "box", "label": "v-desc-box", "width": 50.0, "height": 60.0 }
                        },
                        {
                            "node": {
                                "type": "text",
                                "label": "v-desc-text",
                                "textStyle": "body",
                                "runs": [{ "type": "text", "text": "Miss:日" }]
                            }
                        }
                    ]
                }
            }]
        }
    });

    // Page 2: Both axes unbounded (`auto` child of `row` inside `auto` child of `stack`).
    let page_unbounded_both = json!({
        "type": "page",
        "id": "unbounded-both",
        "size": { "width": 300.0, "height": 200.0 },
        "root": {
            "type": "stack",
            "children": [{
                "node": {
                    "type": "row",
                    "children": [{
                        "node": {
                            "type": "layer",
                            "label": "layer-unbounded-both",
                            "children": [
                                {
                                    "inset": { "top": 6.0, "right": 5.0, "bottom": 6.0, "left": 4.0 },
                                    "node": { "type": "box", "label": "both-desc-box", "width": 45.0, "height": 35.0 }
                                },
                                {
                                    "node": {
                                        "type": "text",
                                        "label": "both-desc-text",
                                        "textStyle": "body",
                                        "runs": [{ "type": "text", "text": "Miss:文" }]
                                    }
                                }
                            ]
                        }
                    }]
                }
            }]
        }
    });

    let doc = base_doc(
        300.0,
        200.0,
        json!([page_unbounded_h, page_unbounded_v, page_unbounded_both]),
    );
    let (bound, out) = layout_value(&doc, &fonts);

    // Unbounded outer axes recover to 0pt while bounded axes keep their bound.
    assert_eq!(
        node_by_label(&bound, &out, "layer-unbounded-h").rect,
        rect(0.0, 0.0, 0.0, 200.0)
    );
    assert_eq!(
        node_by_label(&bound, &out, "h-desc-box").rect,
        rect(12.0, 10.0, 80.0, 40.0)
    );

    assert_eq!(
        node_by_label(&bound, &out, "layer-unbounded-v").rect,
        rect(0.0, 0.0, 300.0, 0.0)
    );
    assert_eq!(
        node_by_label(&bound, &out, "v-desc-box").rect,
        rect(10.0, 8.0, 50.0, 60.0)
    );

    assert_eq!(
        node_by_label(&bound, &out, "layer-unbounded-both").rect,
        rect(0.0, 0.0, 0.0, 0.0)
    );
    assert_eq!(
        node_by_label(&bound, &out, "both-desc-box").rect,
        rect(4.0, 6.0, 45.0, 35.0)
    );

    // Every descendant NodeId resolved, zero spurious 0pt OVERFLOW, and all 3 UNBOUNDED_SIZE + 3 MISSING_GLYPH collected.
    assert_eq!(out.diagnostics.len(), 6, "diags: {:?}", out.diagnostics);
    assert!(
        out.diagnostics
            .iter()
            .all(|d| d.severity == Severity::Error)
    );
    assert!(
        !out.diagnostics
            .iter()
            .any(|d| d.code == DiagnosticCode::Overflow),
        "unbounded layer recovery must not trigger spurious 0pt child OVERFLOW: {:?}",
        out.diagnostics
    );

    let summary: Vec<(u32, DiagnosticCode, Option<&str>)> = out
        .diagnostics
        .iter()
        .map(|d| {
            (
                d.page.map_or(0, NonZeroU32::get),
                d.code,
                d.label.as_deref(),
            )
        })
        .collect();
    assert_eq!(
        summary,
        vec![
            (1, DiagnosticCode::UnboundedSize, Some("layer-unbounded-h")),
            (1, DiagnosticCode::MissingGlyph, Some("h-desc-text")),
            (2, DiagnosticCode::UnboundedSize, Some("layer-unbounded-v")),
            (2, DiagnosticCode::MissingGlyph, Some("v-desc-text")),
            (
                3,
                DiagnosticCode::UnboundedSize,
                Some("layer-unbounded-both"),
            ),
            (3, DiagnosticCode::MissingGlyph, Some("both-desc-text")),
        ]
    );
    assert!(out.diagnostics[0].message.contains("horizontal"));
    assert!(out.diagnostics[0].message.contains("layer"));
    assert!(out.diagnostics[2].message.contains("vertical"));
    assert!(out.diagnostics[2].message.contains("layer"));
    assert!(out.diagnostics[4].message.contains("both"));
    assert!(out.diagnostics[4].message.contains("layer"));

    // CompiledDocument::emit_pdf() must refuse emission with EmitBlocked.
    let compiled = crate::compile(
        &serde_json::to_string(&doc).unwrap(),
        &fonts,
        &crate::images::ImageAssets::new(),
    )
    .unwrap();
    assert!(compiled.has_errors());
    let err = compiled.emit_pdf().unwrap_err();
    assert!(matches!(
        err,
        crate::error::F10Error::EmitBlocked {
            target: crate::error::EmitTarget::Pdf,
            error_count,
        } if error_count.get() == 6
    ));
}

// -----------------------------------------------------------------------------
// S09 Scenario 3: `list` optical alignment, hanging/sub-indent, empty & unbounded
// -----------------------------------------------------------------------------

#[test]
fn s09_scenario_3_list_optical_alignment_nesting_empty_and_unbounded() {
    let fonts = default_latin_fonts();
    let shaper = TextShaper::new(&fonts);
    let body_families = ["Instrument Sans"];
    let base_cap_height = shaper.cap_height_pt(&TextMeasureStyle {
        families: &body_families,
        size: pt(10.0),
        weight: 400,
        italic: false,
        letter_spacing: Pt::ZERO,
        tnum: false,
    });
    assert!(base_cap_height.is_positive());

    // Page 0: disc (with strong/sup/empty-run siblings + 3-level nesting + multi-line wrapping),
    //         square, dash, and number (default + larger markerTextStyle + smaller markerTextStyle + u32::MAX start).
    let disc_nested = json!({
        "type": "box",
        "width": 160.0,
        "child": {
            "type": "list",
            "label": "disc-nested",
            "textStyle": "body",
            "marker": { "type": "disc", "size": 4.0 },
            "indent": 12.0,
            "subIndent": 16.0,
            "itemGap": 4.0,
            "items": [
                {
                    "runs": [{ "type": "text", "text": "Plain wrapped body item that clearly spans two lines" }],
                    "children": [
                        {
                            "runs": [
                                { "type": "strong", "runs": [{ "type": "text", "text": "Bold start" }] }
                            ],
                            "children": [
                                {
                                    "runs": [
                                        { "type": "sup", "runs": [{ "type": "text", "text": "1" }] },
                                        { "type": "text", "text": " Deep leaf" }
                                    ]
                                }
                            ]
                        }
                    ]
                },
                { "runs": [] },
                { "runs": [{ "type": "text", "text": "" }] }
            ]
        }
    });
    let square_list = json!({
        "type": "list",
        "label": "square-list",
        "textStyle": "body",
        "marker": { "type": "square", "size": 3.0 },
        "indent": 10.0,
        "subIndent": 14.0,
        "items": [{ "runs": [{ "type": "text", "text": "Square item" }] }]
    });
    let dash_list = json!({
        "type": "list",
        "label": "dash-list",
        "textStyle": "body",
        "marker": { "type": "dash", "width": 6.0, "thickness": 1.5 },
        "indent": 12.0,
        "subIndent": 14.0,
        "items": [{ "runs": [{ "type": "text", "text": "Dash item" }] }]
    });
    let num_large_marker = json!({
        "type": "list",
        "label": "num-large-marker",
        "textStyle": "body",
        "marker": { "type": "number", "start": 2, "suffix": ")" },
        "markerTextStyle": "largeMarker",
        "indent": 32.0,
        "subIndent": 16.0,
        "itemGap": 2.0,
        "items": [
            {
                "runs": [{ "type": "text", "text": "Parent A" }],
                "children": [
                    { "runs": [{ "type": "text", "text": "Child A1" }] },
                    { "runs": [{ "type": "text", "text": "Child A2" }] }
                ]
            },
            { "runs": [{ "type": "text", "text": "Parent B" }] }
        ]
    });
    let num_small_marker = json!({
        "type": "list",
        "label": "num-small-marker",
        "textStyle": "body",
        "marker": { "type": "number", "start": 4294967295_u64, "suffix": "." },
        "markerTextStyle": "smallMarker",
        "indent": 80.0,
        "subIndent": 16.0,
        "items": [
            { "runs": [{ "type": "text", "text": "At u32::MAX" }] },
            { "runs": [{ "type": "text", "text": "Past u32::MAX" }] }
        ]
    });
    let empty_loose = json!({
        "type": "list",
        "label": "empty-loose",
        "textStyle": "body",
        "marker": { "type": "disc", "size": 10.0 },
        "indent": 2.0,
        "subIndent": 8.0,
        "items": []
    });
    let empty_tight = json!({
        "type": "box",
        "width": 120.0,
        "height": 30.0,
        "align": "stretch",
        "valign": "stretch",
        "child": {
            "type": "list",
            "label": "empty-tight",
            "textStyle": "body",
            "marker": { "type": "disc", "size": 4.0 },
            "indent": 10.0,
            "subIndent": 10.0,
            "items": []
        }
    });
    let unbounded_row = json!({
        "type": "row",
        "children": [
            {
                "node": {
                    "type": "list",
                    "label": "unbounded-list",
                    "textStyle": "body",
                    "marker": { "type": "disc", "size": 4.0 },
                    "indent": 12.0,
                    "subIndent": 14.0,
                    "items": [
                        { "runs": [{ "type": "text", "text": "Unwrapped line inside auto row" }] }
                    ]
                }
            }
        ]
    });

    let mut doc = base_doc(
        500.0,
        900.0,
        json!([
            {
                "type": "page",
                "id": "lists-p1",
                "root": {
                    "type": "stack",
                    "gap": 10.0,
                    "children": [
                        { "node": disc_nested },
                        { "node": square_list },
                        { "node": dash_list },
                        { "node": num_large_marker },
                        { "node": num_small_marker },
                        { "node": empty_loose },
                        { "node": empty_tight },
                        { "node": unbounded_row }
                    ]
                }
            }
        ]),
    );

    doc["themes"]["light"]["textStyles"]["largeMarker"] = json!({
        "fontRole": "sans",
        "size": 16.0,
        "weight": 700,
        "leading": 22.0,
        "color": "accent",
        "tnum": true
    });
    doc["themes"]["light"]["textStyles"]["smallMarker"] = json!({
        "fontRole": "mono",
        "size": 7.0,
        "weight": 400,
        "leading": 9.0,
        "color": "ink",
        "tnum": true
    });

    let (bound, out) = layout_value(&doc, &fonts);
    assert!(
        out.diagnostics.is_empty(),
        "expected zero diagnostics in Scenario 3, got {:?}",
        out.diagnostics
    );

    // 1. Disc nested list: DFS pre-order (5 flattened items), hanging indent, subIndent, itemGap,
    //    multi-line wrap, strong/sup optical center invariance, and empty-run root-strut baseline.
    let disc_node = node_by_label(&bound, &out, "disc-nested");
    let LaidOutNodeKind::List(disc_list) = &disc_node.kind else {
        panic!("expected LaidOutNodeKind::List for disc-nested");
    };
    assert_eq!(disc_list.items.len(), 5);
    assert_eq!(disc_list.items[0].depth, 0);
    assert_eq!(disc_list.items[1].depth, 1);
    assert_eq!(disc_list.items[2].depth, 2);
    assert_eq!(disc_list.items[3].depth, 0);
    assert_eq!(disc_list.items[4].depth, 0);

    // Item 0 wraps inside 160 - 12 = 148pt -> >= 2 lines, height = lines * 14pt.
    assert!(
        disc_list.items[0].paragraph.lines.len() >= 2,
        "expected item 0 to wrap inside 148pt, got {} lines",
        disc_list.items[0].paragraph.lines.len()
    );
    let item0_h = disc_list.items[0].paragraph.height.get();
    let item0_bl = disc_list.items[0].paragraph.first_baseline().unwrap().get();
    let expected_center_offset = item0_bl - base_cap_height.get() * 0.5;

    // Verify exact x, y, and optical disc center for all 5 items (including strong, sup, empty runs).
    let expected_depths = [0_u32, 1, 2, 0, 0];
    let mut expected_y = 0.0_f32;
    for (idx, item) in disc_list.items.iter().enumerate() {
        let depth = expected_depths[idx];
        let expected_marker_x = (depth as f32) * 16.0;
        let expected_text_x = expected_marker_x + 12.0;
        assert_eq!(item.text_origin.x, pt(expected_text_x));
        assert!((item.text_origin.y.get() - expected_y).abs() < 1e-4);

        let LaidOutListMarker::Disc { center, diameter } = item.marker else {
            panic!("expected Disc marker on item {idx}");
        };
        assert_eq!(diameter, pt(4.0));
        assert!((center.x.get() - (expected_marker_x + 2.0)).abs() < 1e-4);
        assert!(
            (center.y.get() - (expected_y + expected_center_offset)).abs() < 1e-4,
            "item {idx} disc center.y={} must equal row_y + first_baseline - base_cap_height/2 ({})",
            center.y.get(),
            expected_y + expected_center_offset
        );

        let row_h = if item.paragraph.lines.is_empty() {
            14.0
        } else {
            item.paragraph.height.get()
        };
        expected_y += row_h;
        if idx + 1 < disc_list.items.len() {
            expected_y += 4.0; // itemGap
        }
    }
    // Empty-run items 3 and 4 have 0 lines and occupy exactly 14pt leading each.
    assert!(disc_list.items[3].paragraph.lines.is_empty());
    assert!(disc_list.items[4].paragraph.lines.is_empty());
    let expected_total_h = item0_h + 4.0 + 14.0 + 4.0 + 14.0 + 4.0 + 14.0 + 4.0 + 14.0;
    assert!((disc_node.content_size.height().get() - expected_total_h).abs() < 1e-4);

    // 2. Square marker: flush-left at x = 0, vertically centered at first_baseline - cap_height / 2.
    let sq_node = node_by_label(&bound, &out, "square-list");
    let LaidOutNodeKind::List(sq_list) = &sq_node.kind else {
        panic!("expected square-list");
    };
    let sq_bl = sq_list.items[0].paragraph.first_baseline().unwrap().get();
    let LaidOutListMarker::Square { rect: sq_rect } = sq_list.items[0].marker else {
        panic!("expected Square marker");
    };
    assert_eq!(sq_rect.x(), Pt::ZERO);
    assert_eq!(sq_rect.width(), pt(3.0));
    assert_eq!(sq_rect.height(), pt(3.0));
    assert!(
        ((sq_rect.y().get() + 1.5) - (sq_bl - base_cap_height.get() * 0.5)).abs() < 1e-4,
        "square marker must center on cap midpoint"
    );

    // 3. Dash marker: flush-left at x = 0, vertically centered at first_baseline - cap_height / 2.
    let dash_node = node_by_label(&bound, &out, "dash-list");
    let LaidOutNodeKind::List(dash_list) = &dash_node.kind else {
        panic!("expected dash-list");
    };
    let dash_bl = dash_list.items[0].paragraph.first_baseline().unwrap().get();
    let LaidOutListMarker::Dash { rect: dash_rect } = dash_list.items[0].marker else {
        panic!("expected Dash marker");
    };
    assert_eq!(dash_rect.x(), Pt::ZERO);
    assert_eq!(dash_rect.width(), pt(6.0));
    assert_eq!(dash_rect.height(), pt(1.5));
    assert!(
        ((dash_rect.y().get() + 0.75) - (dash_bl - base_cap_height.get() * 0.5)).abs() < 1e-4,
        "dash marker must center on cap midpoint"
    );

    // 4. Number list with larger markerTextStyle (16pt / leading 22pt vs body 10pt / leading 14pt):
    //    restarts at start=2 per sibling group ("2)", "2)", "3)", "3)"), baseline matches body first_baseline.
    let num_large = node_by_label(&bound, &out, "num-large-marker");
    let LaidOutNodeKind::List(large_list) = &num_large.kind else {
        panic!("expected num-large-marker");
    };
    let expected_large_markers = [("2)", 0_u32), ("2)", 1), ("3)", 1), ("3)", 0)];
    assert_eq!(large_list.items.len(), expected_large_markers.len());
    for (idx, (item, (expected_text, expected_depth))) in large_list
        .items
        .iter()
        .zip(expected_large_markers)
        .enumerate()
    {
        assert_eq!(item.depth, expected_depth);
        let LaidOutListMarker::Number { origin, paragraph } = &item.marker else {
            panic!("expected Number marker on item {idx}");
        };
        assert_eq!(paragraph.text, expected_text);
        assert_eq!(origin.x, pt((expected_depth as f32) * 16.0));
        let marker_bl = origin.y.get() + paragraph.first_baseline().unwrap().get();
        let body_bl = item.text_origin.y.get() + item.paragraph.first_baseline().unwrap().get();
        assert!(
            (marker_bl - body_bl).abs() < 1e-4,
            "large number marker baseline ({marker_bl}) must equal body first_baseline ({body_bl})"
        );
        // Item 0 has markerTextStyle leading 22 > body leading 14, so origin.y < 0 on row 0!
        if idx == 0 {
            assert!(
                origin.y.get() < 0.0,
                "expected negative list-local marker origin.y for taller markerTextStyle on row 0, got {}",
                origin.y.get()
            );
        }
    }
    // `largeMarker` enables `tnum: true` on proportional `Instrument Sans`, so "2)" and "3)" have equal widths.
    let (
        LaidOutListMarker::Number { paragraph: m2, .. },
        LaidOutListMarker::Number { paragraph: m3, .. },
    ) = (&large_list.items[0].marker, &large_list.items[2].marker)
    else {
        panic!("expected Number markers");
    };
    assert_eq!(m2.width, m3.width);

    // 5. Number list with smaller markerTextStyle and start = u32::MAX (u64 arithmetic, no overflow).
    let num_small = node_by_label(&bound, &out, "num-small-marker");
    let LaidOutNodeKind::List(small_list) = &num_small.kind else {
        panic!("expected num-small-marker");
    };
    assert_eq!(small_list.items.len(), 2);
    let expected_u64_markers = ["4294967295.", "4294967296."];
    for (item, expected_text) in small_list.items.iter().zip(expected_u64_markers) {
        let LaidOutListMarker::Number { origin, paragraph } = &item.marker else {
            panic!("expected Number marker");
        };
        assert_eq!(paragraph.text, expected_text);
        let marker_bl = origin.y.get() + paragraph.first_baseline().unwrap().get();
        let body_bl = item.text_origin.y.get() + item.paragraph.first_baseline().unwrap().get();
        assert!(
            (marker_bl - body_bl).abs() < 1e-4,
            "small number marker baseline ({marker_bl}) must equal body first_baseline ({body_bl})"
        );
    }

    // 6. Empty lists: loose -> 0x0, tight -> 120x30 with content_size 0x0.
    let empty_loose = node_by_label(&bound, &out, "empty-loose");
    assert_eq!(empty_loose.rect.size(), size(0.0, 0.0));
    assert_eq!(empty_loose.content_size, size(0.0, 0.0));

    let empty_tight = node_by_label(&bound, &out, "empty-tight");
    assert_eq!(empty_tight.rect.size(), size(120.0, 30.0));
    assert_eq!(empty_tight.content_size, size(0.0, 0.0));

    // 7. Unbounded list inside auto row slot measures unwrapped natural width & height cleanly.
    let unbounded = node_by_label(&bound, &out, "unbounded-list");
    let LaidOutNodeKind::List(unbounded_list) = &unbounded.kind else {
        panic!("expected unbounded-list");
    };
    assert_eq!(unbounded_list.items[0].paragraph.lines.len(), 1);
    assert_eq!(
        unbounded.rect.width(),
        pt(12.0 + unbounded_list.items[0].paragraph.width.get())
    );
    assert_eq!(unbounded.rect.height(), pt(14.0));
}

// -----------------------------------------------------------------------------
// S09 Scenario 4: `list` overflow & deduplicated `MISSING_GLYPH` diagnostics
// -----------------------------------------------------------------------------

#[test]
fn s09_scenario_4_list_overflow_and_deduplicated_missing_glyphs() {
    let fonts = default_latin_fonts();

    // Page 0:
    //  - Unbounded row auto slot holding a `number` list whose 10th item marker exceeds indent (marker gutter overflow even unbounded!).
    //  - Vector `dash` marker wider than indent (width 14 > indent 8 -> +6.0pt).
    // Page 1:
    //  - Bounded box (80 x 35) with deep nesting + unbreakable long word -> outer horizontal overflow + outer vertical overflow (no `(~N lines)` suffix!).
    // Page 2:
    //  - `number` list with missing glyph in suffix AND > 8 unique missing glyphs across nested items + duplicates -> ONE deduplicated MISSING_GLYPH in DFS marker-then-body order truncated after 8.
    let doc = base_doc(
        400.0,
        300.0,
        json!([
            {
                "type": "page",
                "id": "p-gutter",
                "root": {
                    "type": "stack",
                    "children": [
                        {
                            "node": {
                                "type": "row",
                                "children": [
                                    {
                                        "node": {
                                            "type": "list",
                                            "label": "unbounded-gutter",
                                            "textStyle": "body",
                                            "marker": { "type": "number", "start": 9, "suffix": "." },
                                            "indent": 8.0,
                                            "subIndent": 12.0,
                                            "items": [
                                                { "runs": [{ "type": "text", "text": "Nine" }] },
                                                { "runs": [{ "type": "text", "text": "Ten" }] },
                                                { "runs": [{ "type": "text", "text": "Eleven" }] }
                                            ]
                                        }
                                    }
                                ]
                            }
                        },
                        {
                            "node": {
                                "type": "list",
                                "label": "dash-gutter",
                                "textStyle": "body",
                                "marker": { "type": "dash", "width": 14.0, "thickness": 1.0 },
                                "indent": 8.0,
                                "subIndent": 12.0,
                                "items": [
                                    { "runs": [{ "type": "text", "text": "Item A" }] },
                                    { "runs": [{ "type": "text", "text": "Item B" }] }
                                ]
                            }
                        }
                    ]
                }
            },
            {
                "type": "page",
                "id": "p-outer-overflow",
                "root": {
                    "type": "box",
                    "width": 80.0,
                    "height": 35.0,
                    "child": {
                        "type": "list",
                        "label": "bounded-overflow",
                        "textStyle": "body",
                        "marker": { "type": "disc", "size": 4.0 },
                        "indent": 12.0,
                        "subIndent": 30.0,
                        "itemGap": 4.0,
                        "items": [
                            {
                                "runs": [{ "type": "text", "text": "Top" }],
                                "children": [
                                    {
                                        "runs": [{ "type": "text", "text": "Supercalifragilistic" }],
                                        "children": [
                                            { "runs": [{ "type": "text", "text": "Deep" }] }
                                        ]
                                    }
                                ]
                            }
                        ]
                    }
                }
            },
            {
                "type": "page",
                "id": "p-missing-glyph",
                "root": {
                    "type": "list",
                    "label": "missing-glyph-list",
                    "textStyle": "body",
                    "marker": { "type": "number", "start": 1, "suffix": "中" },
                    "indent": 40.0,
                    "subIndent": 16.0,
                    "items": [
                        {
                            "runs": [{ "type": "text", "text": "A文中字" }],
                            "children": [
                                { "runs": [{ "type": "text", "text": "B测中试一二" }] },
                                { "runs": [{ "type": "text", "text": "C三四五六" }] }
                            ]
                        }
                    ]
                }
            }
        ]),
    );

    let (bound, out) = layout_value(&doc, &fonts);

    // Every diagnostic must be Severity::Error and zero UNBOUNDED_SIZE.
    assert!(
        out.diagnostics
            .iter()
            .all(|d| d.severity == Severity::Error)
    );
    assert!(
        !out.diagnostics
            .iter()
            .any(|d| d.code == DiagnosticCode::UnboundedSize),
        "list must never emit UNBOUNDED_SIZE: {:?}",
        out.diagnostics
    );

    // Page 1 (index 0): two gutter overflows (one per list, even for the unbounded-width number list!).
    let p1_diags: Vec<&Diagnostic> = out
        .diagnostics
        .iter()
        .filter(|d| d.page == NonZeroU32::new(1))
        .collect();
    assert_eq!(
        p1_diags.len(),
        2,
        "expected 2 gutter overflows: {p1_diags:?}"
    );

    assert_eq!(p1_diags[0].code, DiagnosticCode::Overflow);
    assert_eq!(p1_diags[0].label.as_deref(), Some("unbounded-gutter"));
    assert_eq!(
        p1_diags[0].node_id,
        Some(node_id_by_label(&bound, "unbounded-gutter"))
    );
    assert_eq!(
        p1_diags[0].ast_path.as_deref(),
        Some("pages[0].root.children[0].node.children[0].node")
    );
    let unbounded_gutter_node = node_by_label(&bound, &out, "unbounded-gutter");
    let LaidOutNodeKind::List(unbounded_gutter_list) = &unbounded_gutter_node.kind else {
        panic!("expected LaidOutNodeKind::List for unbounded-gutter");
    };
    let marker_width_of = |idx: usize, expected_text: &str| -> f32 {
        let LaidOutListMarker::Number { paragraph, .. } = &unbounded_gutter_list.items[idx].marker
        else {
            panic!("expected Number marker on item {idx}");
        };
        assert_eq!(paragraph.text, expected_text);
        paragraph.width.get()
    };
    let w_9 = marker_width_of(0, "9.");
    let w_10 = marker_width_of(1, "10.");
    let w_11 = marker_width_of(2, "11.");
    // Proportional Instrument Sans renders "10." strictly wider than the trailing "11.",
    // falsifying any implementation that overwrites max gutter excess with the last item.
    assert!(
        w_10 > w_11 && w_11 > 8.0 && w_10 > w_9,
        "expected width(\"10.\")={w_10} > width(\"11.\")={w_11} > 8.0 and > width(\"9.\")={w_9}"
    );
    let expected_gutter_excess = f64::from(w_10) - 8.0;
    let last_item_excess = f64::from(w_11) - 8.0;
    assert_ne!(
        crate::geometry::format_pt_f64(expected_gutter_excess),
        crate::geometry::format_pt_f64(last_item_excess),
        "formatted 10. excess must differ from 11. excess to falsify last-item overwrite"
    );
    assert_eq!(
        p1_diags[0].message,
        format!(
            "horizontal overflow by +{}pt (marker exceeds indent)",
            crate::geometry::format_pt_f64(expected_gutter_excess)
        )
    );

    assert_eq!(p1_diags[1].code, DiagnosticCode::Overflow);
    assert_eq!(p1_diags[1].label.as_deref(), Some("dash-gutter"));
    assert_eq!(
        p1_diags[1].message,
        "horizontal overflow by +6pt (marker exceeds indent)"
    );

    // Page 2 (index 1): outer horizontal overflow AND outer vertical overflow (NO `(~N lines)` suffix!).
    let p2_diags: Vec<&Diagnostic> = out
        .diagnostics
        .iter()
        .filter(|d| d.page == NonZeroU32::new(2))
        .collect();
    assert_eq!(p2_diags.len(), 2, "expected H + V overflow: {p2_diags:?}");
    assert_eq!(p2_diags[0].code, DiagnosticCode::Overflow);
    assert_eq!(p2_diags[0].label.as_deref(), Some("bounded-overflow"));
    assert_eq!(
        p2_diags[0].node_id,
        Some(node_id_by_label(&bound, "bounded-overflow"))
    );
    assert_eq!(p2_diags[0].ast_path.as_deref(), Some("pages[1].root.child"));
    let bounded_node = node_by_label(&bound, &out, "bounded-overflow");
    let expected_outer_h_excess = f64::from(bounded_node.content_size.width().get()) - 80.0;
    assert!(
        expected_outer_h_excess > 0.0,
        "expected positive outer horizontal excess, got {expected_outer_h_excess}"
    );
    assert_eq!(
        p2_diags[0].message,
        format!(
            "horizontal overflow by +{}pt",
            crate::geometry::format_pt_f64(expected_outer_h_excess)
        )
    );

    assert_eq!(p2_diags[1].code, DiagnosticCode::Overflow);
    assert_eq!(p2_diags[1].label.as_deref(), Some("bounded-overflow"));
    // Height = 14 + 4 + 14 + 4 + 14 = 50pt > 35pt -> +15.0pt, NO `(~N lines)` suffix!
    assert_eq!(p2_diags[1].message, "vertical overflow by +15pt");

    // Page 3 (index 2): ONE deduplicated MISSING_GLYPH in DFS marker-then-body order truncated after 8.
    // Unique CJK codepoints in DFS marker-then-body order:
    //   1. '中' (U+4E2D) from item 0 marker suffix (duplicated in item 0 body, child 0 marker/body, child 1 marker)
    //   2. '文' (U+6587) from item 0 body
    //   3. '字' (U+5B57) from item 0 body
    //   4. '测' (U+6D4B) from child 0 body
    //   5. '试' (U+8BD5) from child 0 body
    //   6. '一' (U+4E00) from child 0 body
    //   7. '二' (U+4E8C) from child 0 body
    //   8. '三' (U+4E09) from child 1 body
    //   9. '四' (U+56DB) from child 1 body
    //  10. '五' (U+4E94) from child 1 body
    //  11. '六' (U+516D) from child 1 body
    // Total 11 unique -> first 8 + `(+3 more)`.
    let p3_diags: Vec<&Diagnostic> = out
        .diagnostics
        .iter()
        .filter(|d| d.page == NonZeroU32::new(3))
        .collect();
    assert_eq!(p3_diags.len(), 1, "expected 1 MISSING_GLYPH: {p3_diags:?}");
    assert_eq!(p3_diags[0].code, DiagnosticCode::MissingGlyph);
    assert_eq!(p3_diags[0].label.as_deref(), Some("missing-glyph-list"));
    assert_eq!(
        p3_diags[0].node_id,
        Some(node_id_by_label(&bound, "missing-glyph-list"))
    );
    assert_eq!(p3_diags[0].ast_path.as_deref(), Some("pages[2].root"));
    assert_eq!(
        p3_diags[0].message,
        "missing 11 unique glyphs: U+4E2D, U+6587, U+5B57, U+6D4B, U+8BD5, U+4E00, U+4E8C, U+4E09 (+3 more)"
    );

    // CompiledDocument::emit_pdf() fails with EmitBlocked reporting all 5 errors.
    let compiled = crate::compile(
        &serde_json::to_string(&doc).unwrap(),
        &fonts,
        &crate::images::ImageAssets::new(),
    )
    .unwrap();
    assert!(compiled.has_errors());
    let err = compiled.emit_pdf().unwrap_err();
    assert!(matches!(
        err,
        crate::error::F10Error::EmitBlocked {
            target: crate::error::EmitTarget::Pdf,
            error_count,
        } if error_count.get() == 5
    ));
}

#[test]
fn s09_extreme_f32_list_overflow_preserves_f64_excess_and_diagnostics() {
    let fonts = default_latin_fonts();
    let max_f32 = f32::MAX;
    let bound_3e38 = 3.0e38_f32;
    let step_2e38 = 2.0e38_f32;

    let doc = base_doc(
        max_f32,
        max_f32,
        json!([
            {
                "type": "page",
                "id": "p-f32-max-list",
                "size": { "width": max_f32, "height": max_f32 },
                "root": {
                    "type": "list",
                    "label": "max-bound-list",
                    "textStyle": "body",
                    "marker": { "type": "disc", "size": 4.0 },
                    "indent": max_f32,
                    "subIndent": max_f32,
                    "itemGap": max_f32,
                    "items": [
                        {
                            "runs": [{ "type": "text", "text": "Parent" }],
                            "children": [
                                { "runs": [{ "type": "text", "text": "Child 1" }] },
                                { "runs": [{ "type": "text", "text": "Child 2" }] }
                            ]
                        }
                    ]
                }
            },
            {
                "type": "page",
                "id": "p-non-truncated-excess",
                "size": { "width": bound_3e38, "height": bound_3e38 },
                "root": {
                    "type": "list",
                    "label": "non-truncated-excess-list",
                    "textStyle": "body",
                    "marker": { "type": "disc", "size": 4.0 },
                    "indent": step_2e38,
                    "subIndent": step_2e38,
                    "itemGap": step_2e38,
                    "items": [
                        {
                            "runs": [{ "type": "text", "text": "Parent" }],
                            "children": [
                                { "runs": [{ "type": "text", "text": "Child 1" }] },
                                { "runs": [{ "type": "text", "text": "Child 2" }] }
                            ]
                        }
                    ]
                }
            }
        ]),
    );

    let (bound, out) = layout_value(&doc, &fonts);

    // Page 1: f32::MAX bounds with 2 * f32::MAX list extents MUST still emit both H and V OVERFLOW.
    let p1_diags: Vec<&Diagnostic> = out
        .diagnostics
        .iter()
        .filter(|d| d.page == NonZeroU32::new(1))
        .collect();
    assert_eq!(
        p1_diags.len(),
        2,
        "expected both H and V overflow at f32::MAX bounds, got {p1_diags:?}"
    );
    assert_eq!(p1_diags[0].code, DiagnosticCode::Overflow);
    assert_eq!(p1_diags[0].label.as_deref(), Some("max-bound-list"));
    assert_eq!(
        p1_diags[0].node_id,
        Some(node_id_by_label(&bound, "max-bound-list"))
    );
    assert_eq!(
        p1_diags[0].message,
        format!(
            "horizontal overflow by +{}pt",
            crate::geometry::format_pt_f64(f64::from(max_f32))
        )
    );
    assert_eq!(p1_diags[1].code, DiagnosticCode::Overflow);
    assert_eq!(
        p1_diags[1].message,
        format!(
            "vertical overflow by +{}pt",
            crate::geometry::format_pt_f64(f64::from(max_f32))
        )
    );

    // Page 2: 3.0e38 bounds with 4.0e38 list extents MUST report exact 1.0e38 excess (not f32::MAX - 3.0e38).
    let expected_1e38_f64 = f64::from(step_2e38) * 2.0 - f64::from(bound_3e38);
    let p2_diags: Vec<&Diagnostic> = out
        .diagnostics
        .iter()
        .filter(|d| d.page == NonZeroU32::new(2))
        .collect();
    assert_eq!(
        p2_diags.len(),
        2,
        "expected both H and V overflow at 3.0e38 bounds, got {p2_diags:?}"
    );
    assert_eq!(p2_diags[0].code, DiagnosticCode::Overflow);
    assert_eq!(
        p2_diags[0].label.as_deref(),
        Some("non-truncated-excess-list")
    );
    assert_eq!(
        p2_diags[0].message,
        format!(
            "horizontal overflow by +{}pt",
            crate::geometry::format_pt_f64(expected_1e38_f64)
        )
    );
    assert_eq!(p2_diags[1].code, DiagnosticCode::Overflow);
    assert_eq!(
        p2_diags[1].message,
        format!(
            "vertical overflow by +{}pt",
            crate::geometry::format_pt_f64(expected_1e38_f64)
        )
    );
}

// -----------------------------------------------------------------------------
// S10 Scenario 7 & Scenario 4: Pass 3 `image` constraint classes, fit draw_rect,
// EXIF natural aspect, container composition, zero-area & UNBOUNDED_SIZE
// -----------------------------------------------------------------------------

fn image_draw_rect_of(node: &LaidOutNode) -> Rect {
    match &node.kind {
        LaidOutNodeKind::Image { draw_rect } => *draw_rect,
        other => panic!("expected Image node {}, got {other:?}", node.id),
    }
}

#[test]
fn s10_scenario_7_image_all_constraint_classes_fit_modes_and_unbounded() {
    use crate::images::ImageAssets;
    use crate::test_support::image_fixtures::make_png_rgb;

    let fonts = default_latin_fonts();
    let mut images = ImageAssets::new();
    // 2:1 natural aspect ratio (200 x 100 px)
    images.insert("wide", make_png_rgb(200, 100));

    // Page 1: (Tight(200), Tight(200)) for contain, cover, fill via stretched boxes inside stack.
    // Page 2: (Tight(200), Loose(300)), (Tight(200), Loose(50)), (Loose(300), Tight(100)), (Loose(100), Tight(100)).
    // Page 3: (Loose(200), Loose(300)), (Loose(300), Loose(100)), (Loose(200), Unbounded),
    //         (Tight(200), Unbounded), (Unbounded, Loose(100)), (Unbounded, Tight(100)).
    // Page 4: (Unbounded, Unbounded) -> UNBOUNDED_SIZE + 0x0 recovery.
    let doc = base_doc(
        700.0,
        300.0,
        json!([
            {
                "type": "page",
                "size": { "width": 700.0, "height": 300.0 },
                "root": {
                    "type": "row",
                    "gap": 20.0,
                    "children": [
                        {
                            "node": {
                                "type": "box",
                                "width": 200.0,
                                "height": 200.0,
                                "align": "stretch",
                                "valign": "stretch",
                                "child": { "type": "image", "key": "wide", "fit": "contain", "label": "tt-contain" }
                            }
                        },
                        {
                            "node": {
                                "type": "box",
                                "width": 200.0,
                                "height": 200.0,
                                "align": "stretch",
                                "valign": "stretch",
                                "child": { "type": "image", "key": "wide", "fit": "cover", "label": "tt-cover" }
                            }
                        },
                        {
                            "node": {
                                "type": "box",
                                "width": 200.0,
                                "height": 200.0,
                                "align": "stretch",
                                "valign": "stretch",
                                "child": { "type": "image", "key": "wide", "fit": "fill", "label": "tt-fill" }
                            }
                        }
                    ]
                }
            },
            {
                "type": "page",
                "size": { "width": 900.0, "height": 400.0 },
                "root": {
                    "type": "row",
                    "gap": 10.0,
                    "children": [
                        // (Tight(200), Loose(300)) -> (200, 100)
                        {
                            "node": {
                                "type": "box",
                                "width": 200.0,
                                "height": 300.0,
                                "align": "stretch",
                                "valign": "start",
                                "child": { "type": "image", "key": "wide", "fit": "contain", "label": "tl-300" }
                            }
                        },
                        // (Tight(200), Loose(50)) -> clamps to (200, 50) with no OVERFLOW; contain centers 100x50
                        {
                            "node": {
                                "type": "box",
                                "width": 200.0,
                                "height": 50.0,
                                "align": "stretch",
                                "valign": "start",
                                "child": { "type": "image", "key": "wide", "fit": "contain", "label": "tl-50" }
                            }
                        },
                        // (Loose(300), Tight(100)) -> (200, 100)
                        {
                            "node": {
                                "type": "box",
                                "width": 300.0,
                                "height": 100.0,
                                "align": "start",
                                "valign": "stretch",
                                "child": { "type": "image", "key": "wide", "fit": "contain", "label": "lt-300" }
                            }
                        },
                        // (Loose(100), Tight(100)) -> clamps to (100, 100) with no OVERFLOW
                        {
                            "node": {
                                "type": "box",
                                "width": 100.0,
                                "height": 100.0,
                                "align": "start",
                                "valign": "stretch",
                                "child": { "type": "image", "key": "wide", "fit": "cover", "label": "lt-100" }
                            }
                        }
                    ]
                }
            },
            {
                "type": "page",
                "size": { "width": 900.0, "height": 800.0 },
                "root": {
                    "type": "stack",
                    "gap": 10.0,
                    "children": [
                        // (Loose(200), Loose(300)) -> (200, 100) [width-limited]
                        {
                            "node": {
                                "type": "box",
                                "width": 200.0,
                                "height": 300.0,
                                "child": { "type": "image", "key": "wide", "label": "ll-200x300" }
                            }
                        },
                        // (Loose(300), Loose(100)) -> (200, 100) [height-limited]
                        {
                            "node": {
                                "type": "box",
                                "width": 300.0,
                                "height": 100.0,
                                "child": { "type": "image", "key": "wide", "label": "ll-300x100" }
                            }
                        },
                        // (Loose(200), Unbounded) via auto stack child box(width=200)
                        {
                            "node": {
                                "type": "box",
                                "width": 200.0,
                                "child": { "type": "image", "key": "wide", "label": "lu-200" }
                            }
                        },
                        // (Tight(200), Unbounded) via auto stack child box(width=200, align=stretch)
                        {
                            "node": {
                                "type": "box",
                                "width": 200.0,
                                "align": "stretch",
                                "child": { "type": "image", "key": "wide", "label": "tu-200" }
                            }
                        },
                        // (Unbounded, Loose(100)) and (Unbounded, Tight(100)) inside auto row children
                        {
                            "node": {
                                "type": "row",
                                "gap": 10.0,
                                "children": [
                                    {
                                        "node": {
                                            "type": "box",
                                            "height": 100.0,
                                            "child": { "type": "image", "key": "wide", "label": "ul-100" }
                                        }
                                    },
                                    {
                                        "node": {
                                            "type": "box",
                                            "height": 100.0,
                                            "valign": "stretch",
                                            "child": { "type": "image", "key": "wide", "label": "ut-100" }
                                        }
                                    }
                                ]
                            }
                        }
                    ]
                }
            }
        ]),
    );

    let (bound, out) = layout_value_with_images(&doc, &fonts, &images);
    assert!(
        out.diagnostics.is_empty(),
        "expected zero diagnostics on bounded image cases, got {:?}",
        out.diagnostics
    );

    // Page 1: Tight(200) x Tight(200)
    let tt_contain = node_by_label(&bound, &out, "tt-contain");
    assert_rect_approx(tt_contain.rect, rect(0.0, 0.0, 200.0, 200.0));
    assert_eq!(tt_contain.content_size, tt_contain.rect.size());
    assert_rect_approx(
        image_draw_rect_of(tt_contain),
        rect(0.0, 50.0, 200.0, 100.0),
    );

    let tt_cover = node_by_label(&bound, &out, "tt-cover");
    assert_rect_approx(tt_cover.rect, rect(220.0, 0.0, 200.0, 200.0));
    assert_eq!(tt_cover.content_size, tt_cover.rect.size());
    assert_rect_approx(image_draw_rect_of(tt_cover), rect(120.0, 0.0, 400.0, 200.0));

    let tt_fill = node_by_label(&bound, &out, "tt-fill");
    assert_rect_approx(tt_fill.rect, rect(440.0, 0.0, 200.0, 200.0));
    assert_eq!(tt_fill.content_size, tt_fill.rect.size());
    assert_rect_approx(image_draw_rect_of(tt_fill), rect(440.0, 0.0, 200.0, 200.0));

    // Page 2: Tight/Loose combinations
    let tl_300 = node_by_label(&bound, &out, "tl-300");
    assert_rect_approx(tl_300.rect, rect(0.0, 0.0, 200.0, 100.0));
    assert_rect_approx(image_draw_rect_of(tl_300), rect(0.0, 0.0, 200.0, 100.0));

    let tl_50 = node_by_label(&bound, &out, "tl-50");
    assert_rect_approx(tl_50.rect, rect(210.0, 0.0, 200.0, 50.0));
    assert_rect_approx(image_draw_rect_of(tl_50), rect(260.0, 0.0, 100.0, 50.0));

    let lt_300 = node_by_label(&bound, &out, "lt-300");
    assert_rect_approx(lt_300.rect, rect(420.0, 0.0, 200.0, 100.0));
    assert_rect_approx(image_draw_rect_of(lt_300), rect(420.0, 0.0, 200.0, 100.0));

    let lt_100 = node_by_label(&bound, &out, "lt-100");
    assert_rect_approx(lt_100.rect, rect(730.0, 0.0, 100.0, 100.0));
    assert_rect_approx(image_draw_rect_of(lt_100), rect(680.0, 0.0, 200.0, 100.0));

    // Page 3: Loose/Loose (both width-limited & height-limited) and single-bounded axes
    for label in [
        "ll-200x300",
        "ll-300x100",
        "lu-200",
        "tu-200",
        "ul-100",
        "ut-100",
    ] {
        let node = node_by_label(&bound, &out, label);
        assert_eq!(
            node.rect.size(),
            size(200.0, 100.0),
            "size mismatch for {label}"
        );
        assert_rect_approx(image_draw_rect_of(node), node.rect);
    }

    // (Unbounded, Unbounded) inside auto row inside auto stack -> UNBOUNDED_SIZE + 0x0 + EmitBlocked.
    let unbounded_doc = base_doc(
        500.0,
        500.0,
        json!([{
            "type": "page",
            "size": { "width": 500.0, "height": 500.0 },
            "root": {
                "type": "stack",
                "children": [{
                    "node": {
                        "type": "row",
                        "children": [{
                            "node": { "type": "image", "key": "wide", "label": "unbounded-img" }
                        }]
                    }
                }]
            }
        }]),
    );
    let (u_bound, u_out) = layout_value_with_images(&unbounded_doc, &fonts, &images);
    let u_node = node_by_label(&u_bound, &u_out, "unbounded-img");
    assert_eq!(u_node.rect.size(), Size::ZERO);
    assert_eq!(u_node.content_size, Size::ZERO);
    assert_eq!(image_draw_rect_of(u_node).size(), Size::ZERO);
    assert_eq!(u_out.diagnostics.len(), 1);
    assert_eq!(u_out.diagnostics[0].code, DiagnosticCode::UnboundedSize);
    assert_eq!(
        u_out.diagnostics[0].message,
        "unbounded both axis on image: image requires at least one bounded axis"
    );

    let compiled = crate::compile(
        &serde_json::to_string(&unbounded_doc).unwrap(),
        &fonts,
        &images,
    )
    .unwrap();
    assert!(compiled.has_errors());
    assert!(matches!(
        compiled.emit_pdf().unwrap_err(),
        crate::error::F10Error::EmitBlocked {
            target: crate::error::EmitTarget::Pdf,
            error_count,
        } if error_count.get() == 1
    ));
}

#[test]
fn s10_image_exif_swapped_aspect_containers_and_zero_area_slot() {
    use crate::images::ImageAssets;
    use crate::test_support::image_fixtures::{TiffByteOrder, make_jpeg_with_orientation};

    let fonts = default_latin_fonts();
    let mut images = ImageAssets::new();
    // Raw 4x2: Normal stays 4x2 (2:1); Rotate90Cw swaps to 2x4 (1:2).
    images.insert(
        "normal",
        make_jpeg_with_orientation(4, 2, TiffByteOrder::Little, 1),
    );
    images.insert(
        "rot90",
        make_jpeg_with_orientation(4, 2, TiffByteOrder::Big, 6),
    );

    let doc = base_doc(
        600.0,
        500.0,
        json!([{
            "type": "page",
            "size": { "width": 600.0, "height": 500.0 },
            "root": {
                "type": "layer",
                "children": [
                    // Full-bleed stretched background image in layer (Tight x Tight)
                    {
                        "align": "stretch",
                        "valign": "stretch",
                        "node": { "type": "image", "key": "normal", "fit": "cover", "label": "bg-layer" }
                    },
                    // Corner logo in layer (Loose x Loose inside box width=80)
                    {
                        "align": "end",
                        "valign": "start",
                        "inset": { "top": 12.0, "right": 16.0, "bottom": 0.0, "left": 0.0 },
                        "node": {
                            "type": "box",
                            "width": 80.0,
                            "child": { "type": "image", "key": "normal", "label": "corner-logo" }
                        }
                    },
                    // Grid with EXIF-rotated vs normal images in auto row + zero-area slot
                    {
                        "align": "start",
                        "valign": "end",
                        "inset": { "top": 0.0, "right": 0.0, "bottom": 10.0, "left": 10.0 },
                        "node": {
                            "type": "grid",
                            "columns": [
                                { "type": "pt", "value": 100.0 },
                                { "type": "pt", "value": 100.0 },
                                { "type": "pt", "value": 0.0 }
                            ],
                            "children": [
                                { "node": { "type": "image", "key": "normal", "label": "grid-normal" } },
                                { "node": { "type": "image", "key": "rot90", "label": "grid-rot90" } },
                                { "node": { "type": "image", "key": "normal", "fit": "fill", "label": "grid-zero" } }
                            ]
                        }
                    }
                ]
            }
        }]),
    );

    let (bound, out) = layout_value_with_images(&doc, &fonts, &images);
    assert!(out.diagnostics.is_empty(), "got {:?}", out.diagnostics);

    // Full-bleed 600x500 with 2:1 cover -> draw_rect 1000x500 centered at x = -200
    let bg = node_by_label(&bound, &out, "bg-layer");
    assert_rect_approx(bg.rect, rect(0.0, 0.0, 600.0, 500.0));
    assert_rect_approx(image_draw_rect_of(bg), rect(-200.0, 0.0, 1000.0, 500.0));

    // Corner logo: 80x40 positioned at top-right (600 - 16 - 80 = 504, y = 12)
    let corner = node_by_label(&bound, &out, "corner-logo");
    assert_rect_approx(corner.rect, rect(504.0, 12.0, 80.0, 40.0));

    // Grid auto row: normal 4x2 at width 100 -> 100x50; rot90 (swapped 2x4) at width 100 -> 100x200!
    let grid_normal = node_by_label(&bound, &out, "grid-normal");
    assert_eq!(grid_normal.rect.size(), size(100.0, 50.0));
    let grid_rot90 = node_by_label(&bound, &out, "grid-rot90");
    assert_eq!(grid_rot90.rect.size(), size(100.0, 200.0));

    // Zero-area slot produces zero-sized draw_rect.
    let grid_zero = node_by_label(&bound, &out, "grid-zero");
    assert_eq!(grid_zero.rect.size(), Size::ZERO);
    assert_eq!(image_draw_rect_of(grid_zero).size(), Size::ZERO);
}

#[test]
fn s12_scenario_3_table_layout_in_page_box_stack_row_grid_and_stretch() {
    let fonts = default_latin_fonts();
    let table_styles = json!({
        "fin": {
            "cellPadding": { "top": 4.0, "right": 6.0, "bottom": 4.0, "left": 6.0 },
            "textStyle": "body",
            "topRule": { "type": "solid", "weight": 1.0, "color": "ink" },
            "headerBottom": { "type": "solid", "weight": 0.75, "color": "ink" },
            "bottomRule": { "type": "double", "weight": 0.5, "gap": 1.0, "color": "ink" },
            "colRule": { "type": "solid", "weight": 0.5, "color": "border" }
        }
    });

    let mut doc = base_doc(
        400.0,
        300.0,
        json!([
            {
                "type": "page",
                "id": "root-tbl",
                "size": { "width": 400.0, "height": 200.0 },
                "root": {
                    "type": "table",
                    "tableStyle": "fin",
                    "label": "page-root-table",
                    "columns": [
                        { "width": { "type": "pt", "value": 100.0 } },
                        { "width": { "type": "fr", "weight": 1.0 }, "align": "end" }
                    ],
                    "headers": [{
                        "cells": [
                            { "runs": [{ "type": "text", "text": "Metric" }] },
                            { "runs": [{ "type": "text", "text": "FY25" }] }
                        ]
                    }],
                    "rows": [{
                        "cells": [
                            { "runs": [{ "type": "text", "text": "Revenue" }] },
                            { "runs": [{ "type": "text", "text": "1,250" }] }
                        ]
                    }]
                }
            },
            {
                "type": "page",
                "id": "containers",
                "root": {
                    "type": "stack",
                    "gap": 10.0,
                    "align": "stretch",
                    "children": [
                        {
                            "node": {
                                "type": "box",
                                "width": 240.0,
                                "padding": { "top": 10.0, "right": 12.0, "bottom": 10.0, "left": 12.0 },
                                "clip": true,
                                "align": "stretch",
                                "child": {
                                    "type": "table",
                                    "tableStyle": "fin",
                                    "label": "box-stretched-tbl",
                                    "columns": [
                                        { "width": { "type": "auto" } },
                                        { "width": { "type": "fr", "weight": 1.0 }, "align": "end" }
                                    ],
                                    "rows": [{
                                        "cells": [
                                            { "runs": [{ "type": "text", "text": "A" }] },
                                            { "runs": [{ "type": "text", "text": "10" }] }
                                        ]
                                    }]
                                }
                            }
                        },
                        {
                            "node": {
                                "type": "box",
                                "width": 240.0,
                                "align": "start",
                                "child": {
                                    "type": "table",
                                    "tableStyle": "fin",
                                    "label": "box-loose-auto-tbl",
                                    "columns": [
                                        { "width": { "type": "auto" } },
                                        { "width": { "type": "pt", "value": 40.0 } }
                                    ],
                                    "rows": [{
                                        "cells": [
                                            { "runs": [{ "type": "text", "text": "Hi" }] },
                                            { "runs": [{ "type": "text", "text": "1" }] }
                                        ]
                                    }]
                                }
                            }
                        },
                        {
                            "node": {
                                "type": "row",
                                "gap": 10.0,
                                "valign": "start",
                                "children": [
                                    {
                                        "size": { "type": "auto" },
                                        "node": {
                                            "type": "table",
                                            "tableStyle": "fin",
                                            "label": "row-unbounded-auto-tbl",
                                            "columns": [
                                                { "width": { "type": "pt", "value": 50.0 } },
                                                { "width": { "type": "auto" } }
                                            ],
                                            "rows": [{
                                                "cells": [
                                                    { "runs": [{ "type": "text", "text": "K" }] },
                                                    { "runs": [{ "type": "text", "text": "Val" }] }
                                                ]
                                            }]
                                        }
                                    },
                                    {
                                        "size": { "type": "flex", "weight": 1.0 },
                                        "node": {
                                            "type": "table",
                                            "tableStyle": "fin",
                                            "label": "row-flex-fr-tbl",
                                            "columns": [
                                                { "width": { "type": "fr", "weight": 1.0 } },
                                                { "width": { "type": "fr", "weight": 1.0 } }
                                            ],
                                            "rows": [{
                                                "cells": [
                                                    { "runs": [{ "type": "text", "text": "L" }] },
                                                    { "runs": [{ "type": "text", "text": "R" }] }
                                                ]
                                            }]
                                        }
                                    }
                                ]
                            }
                        },
                        {
                            "node": {
                                "type": "grid",
                                "columns": [
                                    { "type": "fr", "weight": 1.0 },
                                    { "type": "fr", "weight": 1.0 }
                                ],
                                "colGap": 12.0,
                                "align": "stretch",
                                "children": [
                                    {
                                        "node": {
                                            "type": "table",
                                            "tableStyle": "fin",
                                            "label": "grid-stretched-tbl",
                                            "columns": [
                                                { "width": { "type": "fr", "weight": 1.0 } },
                                                { "width": { "type": "fr", "weight": 2.0 } }
                                            ],
                                            "rows": [{
                                                "cells": [
                                                    { "runs": [{ "type": "text", "text": "G1" }] },
                                                    { "runs": [{ "type": "text", "text": "G2" }] }
                                                ]
                                            }]
                                        }
                                    }
                                ]
                            }
                        }
                    ]
                }
            }
        ]),
    );
    doc["themes"]["light"]["tableStyles"] = table_styles;

    let (bound, out) = layout_value(&doc, &fonts);
    assert!(out.diagnostics.is_empty(), "got {:?}", out.diagnostics);

    // 1. Page root table acts as unsized (`is_explicitly_sized == false`) under page Tight stretch.
    let root_tbl = node_by_label(&bound, &out, "page-root-table");
    assert_eq!(root_tbl.rect, rect(0.0, 0.0, 400.0, 200.0));
    let LaidOutNodeKind::Table(root_lo) = &root_tbl.kind else {
        panic!("expected LaidOutNodeKind::Table for page-root-table");
    };
    assert_eq!(root_lo.tracks_total_width, pt(400.0));
    assert_eq!(root_lo.col_starts, vec![pt(0.0), pt(100.5)]);
    assert_eq!(root_lo.col_ends, vec![pt(100.0), pt(400.0)]);
    assert_eq!(root_lo.rows.len(), 2);
    assert_eq!(root_lo.horizontal_rules.len(), 3);
    assert_eq!(root_lo.vertical_rules.len(), 1);
    // Content height: 1.0 (top) + 22 (hdr) + 0.75 (headerBottom) + 22 (row) + 2.0 (double bottom) = 47.75pt
    assert_eq!(root_tbl.content_size, size(400.0, 47.75));

    // 2. Box-stretched table receives Tight(240 - 24 = 216) and places at (12, 10).
    let box_stretched = node_by_label(&bound, &out, "box-stretched-tbl");
    assert_eq!(box_stretched.rect.x(), pt(12.0));
    assert_eq!(box_stretched.rect.y(), pt(10.0));
    assert_eq!(box_stretched.rect.width(), pt(216.0));
    let LaidOutNodeKind::Table(box_lo) = &box_stretched.kind else {
        panic!("expected LaidOutNodeKind::Table");
    };
    assert_eq!(box_lo.tracks_total_width, pt(216.0));

    // 3. Loose auto-only table shrink-wraps narrower than parent box width 240.
    let box_loose = node_by_label(&bound, &out, "box-loose-auto-tbl");
    assert!(box_loose.rect.width().get() < 240.0);
    assert_eq!(box_loose.rect.width(), box_loose.content_size.width());

    // 4. Row auto slot passes Unbounded width -> pt+auto table works without UNBOUNDED_SIZE;
    //    row flex(1) slot stretches fr table to remaining row width.
    let row_auto = node_by_label(&bound, &out, "row-unbounded-auto-tbl");
    let row_flex = node_by_label(&bound, &out, "row-flex-fr-tbl");
    assert!(
        ((row_auto.rect.width().get() + 10.0 + row_flex.rect.width().get()) - 400.0).abs() < 0.02
    );
    assert!((row_flex.rect.x().get() - (row_auto.rect.width().get() + 10.0)).abs() < 0.02);

    // 5. Grid stretched table fills first fr column (`(400 - 12) / 2 = 194pt`).
    let grid_tbl = node_by_label(&bound, &out, "grid-stretched-tbl");
    assert_eq!(grid_tbl.rect.width(), pt(194.0));
    let LaidOutNodeKind::Table(grid_lo) = &grid_tbl.kind else {
        panic!("expected LaidOutNodeKind::Table");
    };
    assert_eq!(grid_lo.tracks_total_width, pt(194.0));
}

#[test]
fn s12_scenario_3_table_diagnostics_unbounded_overflow_missing_glyph_and_spatial_isolation() {
    let fonts = default_latin_fonts();
    let table_styles = json!({
        "fin": {
            "cellPadding": { "top": 4.0, "right": 6.0, "bottom": 4.0, "left": 6.0 },
            "textStyle": "body",
            "topRule": { "type": "solid", "weight": 1.0, "color": "ink" },
            "bottomRule": { "type": "solid", "weight": 1.0, "color": "ink" }
        }
    });

    let build_doc = |extra_rows: usize| {
        let mut overflow_rows = vec![
            json!({
                "cells": [{ "runs": [{ "type": "text", "text": "Supercalifragilistic \u{4E2D}" }] }]
            }),
            json!({
                "cells": [{ "runs": [{ "type": "text", "text": "Second row" }] }]
            }),
        ];
        for i in 0..extra_rows {
            overflow_rows.push(json!({
                "cells": [{ "runs": [{ "type": "text", "text": format!("Extra {i}") }] }]
            }));
        }

        let mut d = base_doc(
            300.0,
            200.0,
            json!([
                {
                    "type": "page",
                    "id": "failing-tables",
                    "root": {
                        "type": "stack",
                        "gap": 8.0,
                        "children": [
                            {
                                "node": {
                                    "type": "row",
                                    "children": [{
                                        "size": { "type": "auto" },
                                        "node": {
                                            "type": "table",
                                            "tableStyle": "fin",
                                            "label": "unbounded-fr-tbl",
                                            "columns": [{ "width": { "type": "fr", "weight": 1.0 } }],
                                            "rows": [{ "cells": [{ "runs": [{ "type": "text", "text": "X" }] }] }]
                                        }
                                    }]
                                }
                            },
                            {
                                "node": {
                                    "type": "box",
                                    "width": 40.0,
                                    "height": 20.0,
                                    "child": {
                                        "type": "table",
                                        "tableStyle": "fin",
                                        "label": "overflow-glyph-tbl",
                                        "columns": [{ "width": { "type": "pt", "value": 60.0 } }],
                                        "rows": overflow_rows
                                    }
                                }
                            }
                        ]
                    }
                },
                {
                    "type": "page",
                    "id": "clean-sibling",
                    "root": {
                        "type": "box",
                        "padding": { "top": 12.0, "right": 12.0, "bottom": 12.0, "left": 12.0 },
                        "align": "stretch",
                        "child": {
                            "type": "table",
                            "tableStyle": "fin",
                            "label": "sibling-tbl",
                            "columns": [
                                { "width": { "type": "auto" } },
                                { "width": { "type": "fr", "weight": 1.0 }, "align": "end" }
                            ],
                            "rows": [{
                                "cells": [
                                    { "runs": [{ "type": "text", "text": "Isolated" }] },
                                    { "runs": [{ "type": "text", "text": "42" }] }
                                ]
                            }]
                        }
                    }
                }
            ]),
        );
        d["themes"]["light"]["tableStyles"] = table_styles.clone();
        d
    };

    let (bound_a, out_a) = layout_value(&build_doc(0), &fonts);

    let unbounded_id = node_id_by_label(&bound_a, "unbounded-fr-tbl");
    let overflow_id = node_id_by_label(&bound_a, "overflow-glyph-tbl");

    // Verify UNBOUNDED_SIZE diagnostic on `unbounded-fr-tbl`.
    let unbounded_diag = out_a
        .diagnostics
        .iter()
        .find(|d| d.code == DiagnosticCode::UnboundedSize)
        .expect("expected UNBOUNDED_SIZE diagnostic");
    assert_eq!(unbounded_diag.severity, Severity::Error);
    assert_eq!(unbounded_diag.page, Some(NonZeroU32::new(1).unwrap()));
    assert_eq!(unbounded_diag.page_id.as_deref(), Some("failing-tables"));
    assert_eq!(unbounded_diag.node_id, Some(unbounded_id));
    assert_eq!(
        unbounded_diag.ast_path.as_deref(),
        Some("pages[0].root.children[0].node.children[0].node")
    );
    assert_eq!(unbounded_diag.label.as_deref(), Some("unbounded-fr-tbl"));
    assert!(
        unbounded_diag
            .message
            .contains("unbounded horizontal axis on table")
    );

    // Verify horizontal OVERFLOW, vertical OVERFLOW, and MISSING_GLYPH on `overflow-glyph-tbl`.
    let tbl_diags: Vec<_> = out_a
        .diagnostics
        .iter()
        .filter(|d| d.node_id == Some(overflow_id))
        .collect();
    assert!(
        tbl_diags.iter().any(|d| d.code == DiagnosticCode::Overflow
            && d.message.starts_with("horizontal overflow by +")),
        "expected horizontal OVERFLOW on overflow-glyph-tbl, got {tbl_diags:?}"
    );
    assert!(
        tbl_diags.iter().any(|d| d.code == DiagnosticCode::Overflow
            && d.message.starts_with("vertical overflow by +")),
        "expected vertical OVERFLOW on overflow-glyph-tbl, got {tbl_diags:?}"
    );
    let mg_diag = tbl_diags
        .iter()
        .find(|d| d.code == DiagnosticCode::MissingGlyph)
        .expect("expected MISSING_GLYPH on overflow-glyph-tbl");
    assert_eq!(mg_diag.severity, Severity::Error);
    assert_eq!(mg_diag.page, Some(NonZeroU32::new(1).unwrap()));
    assert_eq!(mg_diag.page_id.as_deref(), Some("failing-tables"));
    assert_eq!(
        mg_diag.ast_path.as_deref(),
        Some("pages[0].root.children[1].node.child")
    );
    assert_eq!(mg_diag.label.as_deref(), Some("overflow-glyph-tbl"));
    assert!(mg_diag.message.contains("U+4E2D"));

    // Zero diagnostics on sibling page 2.
    assert!(
        out_a
            .diagnostics
            .iter()
            .all(|d| d.page == Some(NonZeroU32::new(1).unwrap()))
    );

    // Spatial isolation: adding heavy extra overflow rows to page 0 never changes a single coordinate on page 1.
    let (bound_b, out_b) = layout_value(&build_doc(6), &fonts);
    let sibling_a = node_by_label(&bound_a, &out_a, "sibling-tbl");
    let sibling_b = node_by_label(&bound_b, &out_b, "sibling-tbl");
    assert_eq!(sibling_a.rect, sibling_b.rect);
    assert_eq!(sibling_a.content_size, sibling_b.content_size);
    assert_eq!(sibling_a.kind, sibling_b.kind);
}

#[test]
fn grid_layout_metadata_records_tracks_and_auto_pinned_oob_sparse_placements() {
    let fonts = default_latin_fonts();
    let doc = base_doc(
        500.0,
        400.0,
        json!([
            {
                "type": "page",
                "id": "pinned-explicit",
                "root": {
                    "type": "grid",
                    "label": "explicit-grid",
                    "columns": [
                        { "type": "pt", "value": 100.0 },
                        { "type": "fr", "weight": 1.0 },
                        { "type": "fr", "weight": 2.0 }
                    ],
                    "rows": [
                        { "type": "auto" },
                        { "type": "pt", "value": 50.0 },
                        { "type": "fr", "weight": 1.0 }
                    ],
                    "colGap": 10.0,
                    "rowGap": 20.0,
                    "align": "stretch",
                    "valign": "stretch",
                    "children": [
                        {
                            "col": 0,
                            "row": 0,
                            "colSpan": 3,
                            "rowSpan": 1,
                            "node": { "type": "box", "height": 30.0 }
                        },
                        {
                            "col": 1,
                            "row": 1,
                            "colSpan": 2,
                            "rowSpan": 2,
                            "node": { "type": "box" }
                        },
                        {
                            "col": 3,
                            "row": 0,
                            "colSpan": 1,
                            "rowSpan": 1,
                            "node": { "type": "box", "width": 10.0, "height": 10.0 }
                        }
                    ]
                }
            },
            {
                "type": "page",
                "id": "auto-wrapped",
                "root": {
                    "type": "grid",
                    "label": "auto-grid",
                    "columns": [
                        { "type": "fr", "weight": 1.0 },
                        { "type": "fr", "weight": 1.0 }
                    ],
                    "rows": [
                        { "type": "pt", "value": 40.0 },
                        { "type": "pt", "value": 60.0 }
                    ],
                    "children": [
                        { "colSpan": 1, "node": { "type": "box", "height": 20.0 } },
                        { "colSpan": 2, "node": { "type": "box", "height": 20.0 } },
                        { "colSpan": 1, "node": { "type": "box", "height": 20.0 } }
                    ]
                }
            },
            {
                "type": "page",
                "id": "sparse-implicit",
                "root": {
                    "type": "grid",
                    "label": "sparse-grid",
                    "columns": [
                        { "type": "pt", "value": 120.0 },
                        { "type": "pt", "value": 180.0 }
                    ],
                    "children": [
                        {
                            "col": 0,
                            "row": 0,
                            "node": { "type": "box", "height": 25.0 }
                        },
                        {
                            "col": 1,
                            "row": 1000,
                            "node": { "type": "box", "height": 42.0 }
                        },
                        {
                            "col": 2,
                            "row": 5,
                            "node": { "type": "box", "height": 10.0 }
                        }
                    ]
                }
            }
        ]),
    );

    let (bound, out) = layout_value(&doc, &fonts);

    // 1. Explicit grid: col widths [100, 126.6667, 253.3333] (remaining = 500 - 100 - 20 = 380 -> 1/3 & 2/3),
    // row heights [30, 50, 280] (remaining = 400 - 30 - 50 - 40 = 280).
    let explicit_node = node_by_label(&bound, &out, "explicit-grid");
    let LaidOutNodeKind::Grid(ref explicit) = explicit_node.kind else {
        panic!("expected Grid");
    };
    assert_eq!(explicit.col_widths.len(), 3);
    assert_eq!(explicit.col_widths[0], pt(100.0));
    assert!((explicit.col_widths[1].get() - (380.0 / 3.0)).abs() < 0.01);
    assert!((explicit.col_widths[2].get() - (760.0 / 3.0)).abs() < 0.01);
    assert_eq!(
        explicit.rows,
        LaidOutGridRows::Explicit(vec![pt(30.0), pt(50.0), pt(280.0)])
    );
    assert_eq!(explicit.item_placements.len(), 3);
    assert_eq!(
        explicit.item_placements[0],
        LaidOutGridItemPlacement::Placed {
            col: 0,
            row: 0,
            col_span: 3,
            row_span: 1,
            cell_size: size(500.0, 30.0),
        }
    );
    match explicit.item_placements[1] {
        LaidOutGridItemPlacement::Placed {
            col,
            row,
            col_span,
            row_span,
            cell_size,
        } => {
            assert_eq!((col, row, col_span, row_span), (1, 1, 2, 2));
            // Spans col 1 + gap(10) + col 2 = 390pt; row 1 (50) + gap(20) + row 2 (280) = 350pt.
            assert!((cell_size.width().get() - 390.0).abs() < 0.01);
            assert_eq!(cell_size.height(), pt(350.0));
        }
        LaidOutGridItemPlacement::OutOfBounds => panic!("expected Placed for item 1"),
    }
    assert_eq!(
        explicit.item_placements[2],
        LaidOutGridItemPlacement::OutOfBounds
    );

    // 2. Auto-placed grid: item 0 at (0,0 1x1), item 1 wraps to (0,1 2x1), item 2 wraps to row 2 -> OutOfBounds.
    let auto_node = node_by_label(&bound, &out, "auto-grid");
    let LaidOutNodeKind::Grid(ref auto_grid) = auto_node.kind else {
        panic!("expected Grid");
    };
    assert_eq!(auto_grid.col_widths, vec![pt(250.0), pt(250.0)]);
    assert_eq!(
        auto_grid.rows,
        LaidOutGridRows::Explicit(vec![pt(40.0), pt(60.0)])
    );
    assert_eq!(
        auto_grid.item_placements,
        vec![
            LaidOutGridItemPlacement::Placed {
                col: 0,
                row: 0,
                col_span: 1,
                row_span: 1,
                cell_size: size(250.0, 40.0),
            },
            LaidOutGridItemPlacement::Placed {
                col: 0,
                row: 1,
                col_span: 2,
                row_span: 1,
                cell_size: size(500.0, 60.0),
            },
            LaidOutGridItemPlacement::OutOfBounds,
        ]
    );

    // 3. Sparse pinned implicit grid: only populated rows {0: 25, 1000: 42} stored (no dense allocation).
    let sparse_node = node_by_label(&bound, &out, "sparse-grid");
    let LaidOutNodeKind::Grid(ref sparse) = sparse_node.kind else {
        panic!("expected Grid");
    };
    assert_eq!(sparse.col_widths, vec![pt(120.0), pt(180.0)]);
    let mut expected_rows = BTreeMap::new();
    expected_rows.insert(0, pt(25.0));
    expected_rows.insert(1000, pt(42.0));
    assert_eq!(sparse.rows, LaidOutGridRows::Implicit(expected_rows));
    assert_eq!(
        sparse.item_placements,
        vec![
            LaidOutGridItemPlacement::Placed {
                col: 0,
                row: 0,
                col_span: 1,
                row_span: 1,
                cell_size: size(120.0, 25.0),
            },
            LaidOutGridItemPlacement::Placed {
                col: 1,
                row: 1000,
                col_span: 1,
                row_span: 1,
                cell_size: size(180.0, 42.0),
            },
            LaidOutGridItemPlacement::OutOfBounds,
        ]
    );
}

#[test]
fn overflow_f64_rounding_parity_integer_and_sub_tenth_delta() {
    let fonts = default_latin_fonts();
    let images = crate::images::ImageAssets::new();
    let doc = json!({
        "defaultPageSize": { "width": 300.0, "height": 200.0 },
        "themes": {
            "light": {
                "colors": { "ink": "#111111", "bg": "#ffffff" },
                "fonts": { "sans": ["Instrument Sans"] },
                "textStyles": {
                    "tight": {
                        "fontRole": "sans",
                        "size": 10.0,
                        "weight": 400,
                        "leading": 14.75,
                        "color": "ink"
                    },
                    "body": {
                        "fontRole": "sans",
                        "size": 10.0,
                        "weight": 400,
                        "leading": 12.0,
                        "color": "ink"
                    }
                },
                "tableStyles": {
                    "basic": {
                        "cellPadding": { "top": 0.0, "right": 2.0, "bottom": 0.0, "left": 2.0 },
                        "textStyle": "body"
                    }
                }
            }
        },
        "defaultTheme": "light",
        "pages": [
            {
                "type": "page",
                "id": "p-parity",
                "root": {
                    "type": "stack",
                    "children": [
                        {
                            "node": {
                                "type": "box",
                                "width": 200.0,
                                "height": 32.8,
                                "child": {
                                    "type": "text",
                                    "label": "err-text-v-overflow",
                                    "textStyle": "tight",
                                    "runs": [{ "type": "text", "text": "L1\nL2\nL3\nL4\nL5\nL6\nL7" }]
                                }
                            }
                        },
                        {
                            "node": {
                                "type": "box",
                                "width": 100.0,
                                "height": 20.0,
                                "child": {
                                    "type": "box",
                                    "label": "int-overflow",
                                    "width": 100.0,
                                    "height": 35.0
                                }
                            }
                        },
                        {
                            "node": {
                                "type": "box",
                                "width": 100.0,
                                "height": 10.0,
                                "child": {
                                    "type": "box",
                                    "label": "tiny-overflow",
                                    "width": 100.0,
                                    "height": 10.02
                                }
                            }
                        },
                        {
                            "node": {
                                "type": "box",
                                "width": 100.0,
                                "height": 100.0,
                                "child": {
                                    "type": "stack",
                                    "label": "sub-ulp-overflow",
                                    "children": [
                                        { "node": { "type": "box", "height": 100.0 } },
                                        { "node": { "type": "box", "height": 0.000001 } }
                                    ]
                                }
                            }
                        }
                    ]
                }
            },
            {
                "type": "page",
                "id": "p-primitives",
                "root": {
                    "type": "stack",
                    "children": [
                        {
                            "node": {
                                "type": "box",
                                "width": 50.0,
                                "height": 20.0,
                                "child": {
                                    "type": "layer",
                                    "label": "tiny-layer",
                                    "children": [
                                        {
                                            "inset": { "top": 0.0, "right": 25.02, "bottom": 0.0, "left": 25.0 },
                                            "node": { "type": "box" }
                                        }
                                    ]
                                }
                            }
                        },
                        {
                            "node": {
                                "type": "box",
                                "width": 200.0,
                                "height": 20.0,
                                "child": {
                                    "type": "list",
                                    "label": "tiny-list-gutter",
                                    "textStyle": "body",
                                    "marker": { "type": "square", "size": 4.02 },
                                    "indent": 4.0,
                                    "subIndent": 0.0,
                                    "items": [{ "runs": [{ "type": "text", "text": "A" }] }]
                                }
                            }
                        },
                        {
                            "node": {
                                "type": "box",
                                "width": 200.0,
                                "height": 11.98,
                                "child": {
                                    "type": "list",
                                    "label": "tiny-list-outer",
                                    "textStyle": "body",
                                    "marker": { "type": "square", "size": 3.0 },
                                    "indent": 6.0,
                                    "subIndent": 0.0,
                                    "items": [{ "runs": [{ "type": "text", "text": "A" }] }]
                                }
                            }
                        },
                        {
                            "node": {
                                "type": "box",
                                "width": 100.0,
                                "height": 20.0,
                                "child": {
                                    "type": "table",
                                    "label": "tiny-track-table",
                                    "tableStyle": "basic",
                                    "columns": [
                                        { "width": { "type": "pt", "value": 50.0 } },
                                        { "width": { "type": "pt", "value": 50.02 } }
                                    ],
                                    "rows": [
                                        {
                                            "kind": "data",
                                            "cells": [
                                                { "runs": [{ "type": "text", "text": "A" }] },
                                                { "runs": [{ "type": "text", "text": "B" }] }
                                            ]
                                        }
                                    ]
                                }
                            }
                        },
                        {
                            "node": {
                                "type": "box",
                                "width": 100.0,
                                "height": 20.0,
                                "child": {
                                    "type": "grid",
                                    "label": "half-tenth-grid",
                                    "columns": [
                                        { "type": "pt", "value": 103.25 }
                                    ],
                                    "rows": [
                                        { "type": "pt", "value": 20.02 }
                                    ],
                                    "children": []
                                }
                            }
                        },
                        {
                            "node": {
                                "type": "box",
                                "width": 100.0,
                                "height": 20.0,
                                "child": {
                                    "type": "rule",
                                    "label": "tiny-rule",
                                    "direction": "horizontal",
                                    "weight": 20.02,
                                    "color": "ink"
                                }
                            }
                        },
                        {
                            "node": {
                                "type": "box",
                                "width": 205.0,
                                "height": 11.98,
                                "child": {
                                    "type": "table",
                                    "label": "narrow-col-table",
                                    "tableStyle": "basic",
                                    "columns": [
                                        { "width": { "type": "pt", "value": 10.0 } },
                                        { "width": { "type": "pt", "value": 200.0 } }
                                    ],
                                    "rows": [
                                        {
                                            "kind": "data",
                                            "cells": [
                                                { "runs": [], "indent": 16.25 },
                                                { "runs": [{ "type": "text", "text": "ok" }] }
                                            ]
                                        }
                                    ]
                                }
                            }
                        }
                    ]
                }
            }
        ]
    });

    let compiled = crate::compile(&serde_json::to_string(&doc).unwrap(), &fonts, &images).unwrap();
    let msg_of = |label: &str| -> Vec<&str> {
        compiled
            .diagnostics()
            .iter()
            .filter(|d| d.label.as_deref() == Some(label))
            .map(|d| d.message.as_str())
            .collect()
    };

    // Scenario 1: 103.25 - 32.8 in f64 rounds half-away-from-zero to +70.5pt (not f32 +70.4pt).
    assert_eq!(
        msg_of("err-text-v-overflow"),
        vec!["vertical overflow by +70.5pt (~5 lines)"]
    );
    let md = compiled
        .to_markdown(
            crate::MarkdownView::Layout,
            &crate::MarkdownOptions::default(),
        )
        .unwrap();
    assert!(
        md.contains("`err-text-v-overflow`") && md.contains("| overflow: +70.5pt v"),
        "expected +70.5pt parity in layout markdown:\n{md}"
    );
    assert_eq!(msg_of("int-overflow"), vec!["vertical overflow by +15pt"]);
    assert_eq!(msg_of("tiny-overflow"), vec!["vertical overflow by <0.1pt"]);
    assert_eq!(
        msg_of("sub-ulp-overflow"),
        vec!["vertical overflow by <0.1pt"]
    );

    // Scenario 2: uniform format across layer, list, grid, rule, and narrow-col table.
    assert_eq!(
        msg_of("tiny-layer"),
        vec!["horizontal overflow by <0.1pt (children[0].inset)"]
    );
    assert_eq!(
        msg_of("tiny-list-gutter"),
        vec!["horizontal overflow by <0.1pt (marker exceeds indent)"]
    );
    assert_eq!(
        msg_of("tiny-list-outer"),
        vec!["vertical overflow by <0.1pt"]
    );
    assert_eq!(
        msg_of("tiny-track-table"),
        vec!["horizontal overflow by <0.1pt"]
    );
    assert_eq!(
        msg_of("half-tenth-grid"),
        vec![
            "horizontal overflow by +3.3pt",
            "vertical overflow by <0.1pt",
        ]
    );
    assert_eq!(msg_of("tiny-rule"), vec!["vertical overflow by <0.1pt"]);
    // `0 < table_excess (5.0pt) < worst_cell_excess (20.25 - 10.0 = 10.25pt)`:
    // falsifies both outer_w masking (+5pt) and banker's rounding (+10.2pt).
    assert_eq!(
        msg_of("narrow-col-table"),
        vec![
            "horizontal overflow by +10.3pt",
            "vertical overflow by <0.1pt",
        ]
    );
}

#[test]
fn rule_arrowheads_cross_axis_sizing_and_overflow_direct_and_deferred() {
    let fonts = default_latin_fonts();

    // Direct `measure_rule` cases: auto-height row, thick weight scaling, exact-fit 5.6pt,
    // constrained 4.0pt overflow (+1.6pt), valign centering, and arrowless baseline.
    let direct_doc = base_doc(
        300.0,
        240.0,
        json!([{
            "type": "page",
            "id": "p-direct",
            "root": {
                "type": "stack",
                "align": "start",
                "children": [
                    {
                        "node": {
                            "type": "box",
                            "width": 100.0,
                            "child": {
                                "type": "row",
                                "label": "row-arrow",
                                "children": [{
                                    "size": { "type": "flex", "weight": 1.0 },
                                    "node": {
                                        "type": "rule",
                                        "label": "hrule-arrow",
                                        "direction": "horizontal",
                                        "weight": 1.5,
                                        "color": "border",
                                        "endArrow": "triangle"
                                    }
                                }]
                            }
                        }
                    },
                    {
                        "node": {
                            "type": "box",
                            "width": 100.0,
                            "child": {
                                "type": "row",
                                "label": "row-plain",
                                "children": [{
                                    "size": { "type": "flex", "weight": 1.0 },
                                    "node": {
                                        "type": "rule",
                                        "label": "hrule-plain",
                                        "direction": "horizontal",
                                        "weight": 1.5,
                                        "color": "border"
                                    }
                                }]
                            }
                        }
                    },
                    {
                        "node": {
                            "type": "box",
                            "width": 100.0,
                            "child": {
                                "type": "rule",
                                "label": "hrule-thick-arrow",
                                "direction": "horizontal",
                                "weight": 3.0,
                                "color": "border",
                                "startArrow": "triangle"
                            }
                        }
                    },
                    {
                        "node": {
                            "type": "box",
                            "width": 80.0,
                            "height": 5.6,
                            "child": {
                                "type": "rule",
                                "label": "hrule-exact-fit",
                                "direction": "horizontal",
                                "weight": 1.5,
                                "color": "border",
                                "endArrow": "triangle"
                            }
                        }
                    },
                    {
                        "node": {
                            "type": "box",
                            "width": 80.0,
                            "height": 4.0,
                            "child": {
                                "type": "rule",
                                "label": "hrule-overflow",
                                "direction": "horizontal",
                                "weight": 1.5,
                                "color": "border",
                                "endArrow": "triangle"
                            }
                        }
                    },
                    {
                        "node": {
                            "type": "box",
                            "width": 100.0,
                            "child": {
                                "type": "row",
                                "valign": "center",
                                "children": [
                                    {
                                        "size": { "type": "flex", "weight": 1.0 },
                                        "node": {
                                            "type": "rule",
                                            "label": "hrule-centered",
                                            "direction": "horizontal",
                                            "weight": 1.5,
                                            "color": "border",
                                            "startArrow": "triangle",
                                            "endArrow": "triangle"
                                        }
                                    },
                                    { "node": { "type": "box", "width": 20.0, "height": 20.0 } }
                                ]
                            }
                        }
                    }
                ]
            }
        }]),
    );

    let (direct_bound, direct_out) = layout_value(&direct_doc, &fonts);
    assert_rect_approx(
        node_by_label(&direct_bound, &direct_out, "row-arrow").rect,
        rect(0.0, 0.0, 100.0, 5.6),
    );
    assert_rect_approx(
        node_by_label(&direct_bound, &direct_out, "hrule-arrow").rect,
        rect(0.0, 0.0, 100.0, 5.6),
    );
    assert_rect_approx(
        node_by_label(&direct_bound, &direct_out, "row-plain").rect,
        rect(0.0, 5.6, 100.0, 1.5),
    );
    assert_rect_approx(
        node_by_label(&direct_bound, &direct_out, "hrule-plain").rect,
        rect(0.0, 5.6, 100.0, 1.5),
    );
    assert_rect_approx(
        node_by_label(&direct_bound, &direct_out, "hrule-thick-arrow").rect,
        rect(0.0, 7.1, 100.0, 8.4),
    );
    assert_rect_approx(
        node_by_label(&direct_bound, &direct_out, "hrule-exact-fit").rect,
        rect(0.0, 15.5, 80.0, 5.6),
    );
    assert_rect_approx(
        node_by_label(&direct_bound, &direct_out, "hrule-overflow").rect,
        rect(0.0, 21.1, 80.0, 5.6),
    );
    // Centered inside 20pt row starting at y = 25.1: offset = (20 - 5.6) / 2 = 7.2 -> y = 32.3.
    assert_rect_approx(
        node_by_label(&direct_bound, &direct_out, "hrule-centered").rect,
        rect(0.0, 32.3, 80.0, 5.6),
    );

    let direct_diags: Vec<(Option<&str>, DiagnosticCode, &str)> = direct_out
        .diagnostics
        .iter()
        .map(|d| (d.label.as_deref(), d.code, d.message.as_str()))
        .collect();
    assert_eq!(
        direct_diags,
        vec![(
            Some("hrule-overflow"),
            DiagnosticCode::Overflow,
            "vertical overflow by +1.6pt"
        )]
    );

    // Deferred `measure_deferred_cross_rule` cases across `row`, `stack`, and `grid` auto-row.
    let deferred_doc = base_doc(
        300.0,
        300.0,
        json!([{
            "type": "page",
            "id": "p-deferred",
            "root": {
                "type": "stack",
                "align": "start",
                "children": [
                    {
                        "node": {
                            "type": "row",
                            "label": "deferred-row",
                            "valign": "stretch",
                            "children": [
                                { "node": { "type": "box", "width": 20.0, "height": 40.0 } },
                                {
                                    "node": {
                                        "type": "rule",
                                        "label": "row-vrule-arrow",
                                        "direction": "vertical",
                                        "weight": 1.5,
                                        "color": "border",
                                        "endArrow": "triangle"
                                    }
                                },
                                {
                                    "node": {
                                        "type": "rule",
                                        "label": "row-vrule-plain",
                                        "direction": "vertical",
                                        "weight": 1.5,
                                        "color": "border"
                                    }
                                }
                            ]
                        }
                    },
                    {
                        "node": {
                            "type": "box",
                            "width": 24.0,
                            "child": {
                                "type": "row",
                                "valign": "stretch",
                                "children": [
                                    { "node": { "type": "box", "width": 20.0, "height": 20.0 } },
                                    {
                                        "size": { "type": "flex", "weight": 1.0 },
                                        "node": {
                                            "type": "rule",
                                            "label": "row-vrule-overflow",
                                            "direction": "vertical",
                                            "weight": 1.5,
                                            "color": "border",
                                            "startArrow": "triangle"
                                        }
                                    }
                                ]
                            }
                        }
                    },
                    {
                        "node": {
                            "type": "stack",
                            "label": "deferred-stack",
                            "align": "stretch",
                            "children": [
                                { "node": { "type": "box", "width": 80.0, "height": 10.0 } },
                                {
                                    "node": {
                                        "type": "rule",
                                        "label": "stack-hrule-arrow",
                                        "direction": "horizontal",
                                        "weight": 1.5,
                                        "color": "border",
                                        "startArrow": "triangle"
                                    }
                                },
                                {
                                    "node": {
                                        "type": "rule",
                                        "label": "stack-hrule-plain",
                                        "direction": "horizontal",
                                        "weight": 1.5,
                                        "color": "border"
                                    }
                                }
                            ]
                        }
                    },
                    {
                        "node": {
                            "type": "box",
                            "height": 14.0,
                            "child": {
                                "type": "stack",
                                "align": "stretch",
                                "children": [
                                    { "node": { "type": "box", "width": 50.0, "height": 10.0 } },
                                    {
                                        "size": { "type": "flex", "weight": 1.0 },
                                        "node": {
                                            "type": "rule",
                                            "label": "stack-hrule-overflow",
                                            "direction": "horizontal",
                                            "weight": 1.5,
                                            "color": "border",
                                            "endArrow": "triangle"
                                        }
                                    }
                                ]
                            }
                        }
                    },
                    {
                        "node": {
                            "type": "grid",
                            "label": "deferred-grid",
                            "columns": [
                                { "type": "pt", "value": 20.0 },
                                { "type": "pt", "value": 5.6 },
                                { "type": "pt", "value": 4.0 },
                                { "type": "pt", "value": 1.5 }
                            ],
                            "rows": [{ "type": "auto" }],
                            "valign": "stretch",
                            "children": [
                                { "node": { "type": "box", "width": 20.0, "height": 30.0 } },
                                {
                                    "node": {
                                        "type": "rule",
                                        "label": "grid-vrule-exact",
                                        "direction": "vertical",
                                        "weight": 1.5,
                                        "color": "border",
                                        "endArrow": "triangle"
                                    }
                                },
                                {
                                    "node": {
                                        "type": "rule",
                                        "label": "grid-vrule-overflow",
                                        "direction": "vertical",
                                        "weight": 1.5,
                                        "color": "border",
                                        "endArrow": "triangle"
                                    }
                                },
                                {
                                    "node": {
                                        "type": "rule",
                                        "label": "grid-vrule-plain",
                                        "direction": "vertical",
                                        "weight": 1.5,
                                        "color": "border"
                                    }
                                }
                            ]
                        }
                    }
                ]
            }
        }]),
    );

    let (deferred_bound, deferred_out) = layout_value(&deferred_doc, &fonts);
    assert_rect_approx(
        node_by_label(&deferred_bound, &deferred_out, "row-vrule-arrow").rect,
        rect(20.0, 0.0, 5.6, 40.0),
    );
    assert_rect_approx(
        node_by_label(&deferred_bound, &deferred_out, "row-vrule-plain").rect,
        rect(25.6, 0.0, 1.5, 40.0),
    );
    assert_rect_approx(
        node_by_label(&deferred_bound, &deferred_out, "row-vrule-overflow").rect,
        rect(20.0, 40.0, 5.6, 20.0),
    );
    assert_rect_approx(
        node_by_label(&deferred_bound, &deferred_out, "stack-hrule-arrow").rect,
        rect(0.0, 70.0, 80.0, 5.6),
    );
    assert_rect_approx(
        node_by_label(&deferred_bound, &deferred_out, "stack-hrule-plain").rect,
        rect(0.0, 75.6, 80.0, 1.5),
    );
    assert_rect_approx(
        node_by_label(&deferred_bound, &deferred_out, "stack-hrule-overflow").rect,
        rect(0.0, 87.1, 50.0, 5.6),
    );
    assert_rect_approx(
        node_by_label(&deferred_bound, &deferred_out, "grid-vrule-exact").rect,
        rect(20.0, 91.1, 5.6, 30.0),
    );
    assert_rect_approx(
        node_by_label(&deferred_bound, &deferred_out, "grid-vrule-overflow").rect,
        rect(25.6, 91.1, 5.6, 30.0),
    );
    assert_rect_approx(
        node_by_label(&deferred_bound, &deferred_out, "grid-vrule-plain").rect,
        rect(29.6, 91.1, 1.5, 30.0),
    );

    let deferred_diags: Vec<(Option<&str>, DiagnosticCode, &str)> = deferred_out
        .diagnostics
        .iter()
        .map(|d| (d.label.as_deref(), d.code, d.message.as_str()))
        .collect();
    assert_eq!(
        deferred_diags,
        vec![
            (
                Some("row-vrule-overflow"),
                DiagnosticCode::Overflow,
                "horizontal overflow by +1.6pt"
            ),
            (
                Some("stack-hrule-overflow"),
                DiagnosticCode::Overflow,
                "vertical overflow by +1.6pt"
            ),
            (
                Some("grid-vrule-overflow"),
                DiagnosticCode::Overflow,
                "horizontal overflow by +1.6pt"
            ),
        ]
    );
}

fn single_page_diagram_doc((w, h): (f32, f32), root: Value) -> Value {
    base_doc(w, h, json!([{ "type": "page", "root": root }]))
}

#[test]
fn scenario_4_diagram_identity_passthrough_and_automatic_overlap_projection() {
    use crate::compiler::layout::LaidOutNodeKind;

    let fonts = default_latin_fonts();
    // Place boxes at exact coordinates via a `layer` inside a 300x200 box wrapped in `diagram`.
    // - `a`: (0, 0) 50x60   (y in [0, 60])
    // - `b`: (90, 20) 50x80 (y in [20, 100]) -> strictly overlaps `a` on [20, 60] -> mid y = 40
    // - `c`: (90, 60) 50x40 (y in [60, 100]) -> flush boundary-touching `a` at y = 60 (`lo == hi`) -> no snap!
    // - `d`: (90, 110) 50x40 (y in [110, 150]) -> disjoint from `a` -> no snap!
    // - `e`: (20, 130) 80x30 (x in [20, 100]) -> strictly overlaps `a` (x in [0, 50]) on [20, 50] -> mid x = 35
    let doc = single_page_diagram_doc(
        (300.0, 200.0),
        json!({
            "type": "diagram",
            "label": "overlap-diag",
            "child": {
                "type": "box",
                "label": "diag-canvas",
                "width": 300.0,
                "height": 200.0,
                "child": {
                    "type": "layer",
                    "children": [
                        { "inset": { "top": 0.0, "right": 0.0, "bottom": 0.0, "left": 0.0 }, "node": { "type": "box", "anchor": "a", "width": 50.0, "height": 60.0 } },
                        { "inset": { "top": 20.0, "right": 0.0, "bottom": 0.0, "left": 90.0 }, "node": { "type": "box", "anchor": "b", "width": 50.0, "height": 80.0 } },
                        { "inset": { "top": 60.0, "right": 0.0, "bottom": 0.0, "left": 90.0 }, "node": { "type": "box", "anchor": "c", "width": 50.0, "height": 40.0 } },
                        { "inset": { "top": 110.0, "right": 0.0, "bottom": 0.0, "left": 90.0 }, "node": { "type": "box", "anchor": "d", "width": 50.0, "height": 40.0 } },
                        { "inset": { "top": 130.0, "right": 0.0, "bottom": 0.0, "left": 20.0 }, "node": { "type": "box", "anchor": "e", "width": 80.0, "height": 30.0 } }
                    ]
                }
            },
            "connectors": [
                // 0: strictly overlapping horizontal opposite -> snaps to y = 40 (dead-flat).
                {
                    "type": "edge",
                    "from": { "anchor": "a", "side": "right" },
                    "to": { "anchor": "b", "side": "left" },
                    "stroke": { "weight": 1.0, "color": "ink" }
                },
                // 1: flush boundary-touching (`lo == hi == 60`) -> independent 0.5 -> (50, 30) to (90, 80).
                {
                    "type": "edge",
                    "from": { "anchor": "a", "side": "right" },
                    "to": { "anchor": "c", "side": "left" },
                    "stroke": { "weight": 1.0, "color": "ink" }
                },
                // 2: disjoint -> independent 0.5 -> (50, 30) to (90, 130).
                {
                    "type": "edge",
                    "from": { "anchor": "a", "side": "right" },
                    "to": { "anchor": "d", "side": "left" },
                    "stroke": { "weight": 1.0, "color": "ink" }
                },
                // 3: partial `at` (`from.at = 0.25`, `to.at` omitted) -> NO projection -> (50, 15) to (90, 60).
                {
                    "type": "edge",
                    "from": { "anchor": "a", "side": "right", "at": 0.25 },
                    "to": { "anchor": "b", "side": "left" },
                    "stroke": { "weight": 1.0, "color": "ink" }
                },
                // 4: vertical opposite (`bottom` -> `top`) strictly overlapping x in [20, 50] -> snaps to x = 35.
                {
                    "type": "edge",
                    "from": { "anchor": "a", "side": "bottom" },
                    "to": { "anchor": "e", "side": "top" },
                    "stroke": { "weight": 1.0, "color": "ink" }
                }
            ]
        }),
    );

    let (bound, out) = layout_value(&doc, &fonts);
    assert!(
        out.diagnostics.is_empty(),
        "unexpected diagnostics: {:?}",
        out.diagnostics
    );

    let diag_node = node_by_label(&bound, &out, "overlap-diag");
    let canvas_node = node_by_label(&bound, &out, "diag-canvas");
    assert_eq!(diag_node.rect, canvas_node.rect);

    let LaidOutNodeKind::Diagram(ref laid_diag) = diag_node.kind else {
        panic!("expected LaidOutNodeKind::Diagram");
    };
    let pts = |i: usize| -> Vec<(f32, f32)> {
        let crate::compiler::layout::LaidOutConnector::Edge { render_points, .. } =
            &laid_diag.connectors[i]
        else {
            panic!("expected LaidOutConnector::Edge");
        };
        render_points
            .iter()
            .map(|p| (p.x.get(), p.y.get()))
            .collect()
    };

    assert_eq!(pts(0), vec![(50.0, 40.0), (90.0, 40.0)]);
    assert_eq!(pts(1), vec![(50.0, 30.0), (90.0, 80.0)]);
    assert_eq!(pts(2), vec![(50.0, 30.0), (90.0, 130.0)]);
    assert_eq!(pts(3), vec![(50.0, 15.0), (90.0, 60.0)]);
    assert_eq!(pts(4), vec![(35.0, 60.0), (35.0, 130.0)]);
}

#[test]
fn scenario_5_elbow_corridor_collapse_and_connector_label_placement() {
    use crate::compiler::layout::LaidOutNodeKind;

    let fonts = default_latin_fonts();
    // 400x300 canvas with boxes:
    // - `a`: (60, 60) 60x40   (right=120, bottom=100, center=(90, 80))
    // - `b`: (220, 140) 60x40 (left=220, top=140, right=280, bottom=180, center=(250, 160))
    // - `c`: (220, 60) 60x40  (same y as `a` -> flat alignment for opposite elbow!)
    // - `d`: (120, 60) 60x40  (abuts `a`'s right edge at x=120, same y -> zero-length straight!)
    let doc = single_page_diagram_doc(
        (400.0, 300.0),
        json!({
            "type": "diagram",
            "label": "geom-diag",
            "child": {
                "type": "box",
                "width": 400.0,
                "height": 300.0,
                "child": {
                    "type": "layer",
                    "children": [
                        { "inset": { "top": 60.0, "right": 0.0, "bottom": 0.0, "left": 60.0 }, "node": { "type": "box", "anchor": "a", "width": 60.0, "height": 40.0 } },
                        { "inset": { "top": 140.0, "right": 0.0, "bottom": 0.0, "left": 220.0 }, "node": { "type": "box", "anchor": "b", "width": 60.0, "height": 40.0 } },
                        { "inset": { "top": 60.0, "right": 0.0, "bottom": 0.0, "left": 220.0 }, "node": { "type": "box", "anchor": "c", "width": 60.0, "height": 40.0 } },
                        { "inset": { "top": 60.0, "right": 0.0, "bottom": 0.0, "left": 120.0 }, "node": { "type": "box", "anchor": "d", "width": 60.0, "height": 40.0 } }
                    ]
                }
            },
            "connectors": [
                // 0: Perpendicular elbow `a.right (120,80)` -> `b.top (250,140)` -> [(120,80), (250,80), (250,140)].
                //    Length = 130 + 60 = 190. Half arc-length = 95 -> along seg 0 at (215, 80).
                //    Label with offset (+5, -10) -> centered at (220, 70) with size 20x10 -> rect (210, 65, 20, 10).
                {
                    "type": "edge",
                    "from": { "anchor": "a", "side": "right" },
                    "to": { "anchor": "b", "side": "top" },
                    "route": { "type": "elbow" },
                    "stroke": { "weight": 1.0, "color": "ink" },
                    "labels": [{
                        "at": 0.5,
                        "offset": { "x": 5.0, "y": -10.0 },
                        "node": { "type": "box", "label": "lbl-arc", "width": 20.0, "height": 10.0 }
                    }]
                },
                // 1: Opposite elbow `a.right (120,80)` -> `b.left (220,160)` with ratio 0.25 -> x_mid = 145.
                //    Polyline [(120,80), (145,80), (145,160), (220,160)].
                //    Label on segment 1 at 0.25 -> (145, 100), size 10x10 -> rect (140, 95, 10, 10).
                {
                    "type": "edge",
                    "from": { "anchor": "a", "side": "right" },
                    "to": { "anchor": "b", "side": "left" },
                    "route": { "type": "elbow", "bend": { "type": "ratio", "value": 0.25 } },
                    "stroke": { "weight": 1.0, "color": "ink" },
                    "labels": [{
                        "segment": 1,
                        "at": 0.25,
                        "node": { "type": "box", "label": "lbl-seg", "width": 10.0, "height": 10.0 }
                    }]
                },
                // 2: Opposite elbow `b.left (220,160)` -> `a.right (120,80)` with offset 15 (exit_sign Left = -1 -> x_mid = 205).
                {
                    "type": "edge",
                    "from": { "anchor": "b", "side": "left" },
                    "to": { "anchor": "a", "side": "right" },
                    "route": { "type": "elbow", "bend": { "type": "offset", "value": 15.0 } },
                    "stroke": { "weight": 1.0, "color": "ink" }
                },
                // 3: Opposite elbow flat alignment degeneracy: `a.right (120,80)` -> `c.left (220,80)` with ratio 0.3 -> x_mid = 150.
                //    Logical polyline [(120,80), (150,80), (150,80), (220,80)] collapses to 2 render_points [(120,80), (220,80)],
                //    while label with `segment: 1` evaluates uncollapsed segment 1 -> (150, 80)!
                {
                    "type": "edge",
                    "from": { "anchor": "a", "side": "right" },
                    "to": { "anchor": "c", "side": "left" },
                    "route": { "type": "elbow", "bend": { "type": "ratio", "value": 0.3 } },
                    "stroke": { "weight": 1.0, "color": "ink" },
                    "labels": [{
                        "segment": 1,
                        "at": 0.5,
                        "node": { "type": "box", "label": "lbl-flat-seg1", "width": 12.0, "height": 8.0 }
                    }]
                },
                // 4: Corridor top (clearance 20): a.top (90,60) -> b.top (250,140), lane_y = 60 - 20 = 40.
                {
                    "type": "edge",
                    "from": { "anchor": "a", "side": "top" },
                    "to": { "anchor": "b", "side": "top" },
                    "route": { "type": "corridor", "clearance": 20.0 },
                    "stroke": { "weight": 1.0, "color": "ink" }
                },
                // 5: Corridor bottom (clearance 20): a.bottom (90,100) -> b.bottom (250,180), lane_y = 180 + 20 = 200.
                {
                    "type": "edge",
                    "from": { "anchor": "a", "side": "bottom" },
                    "to": { "anchor": "b", "side": "bottom" },
                    "route": { "type": "corridor", "clearance": 20.0 },
                    "stroke": { "weight": 1.0, "color": "ink" }
                },
                // 6: Corridor left (clearance 20): a.left (60,80) -> b.left (220,160), lane_x = 60 - 20 = 40.
                {
                    "type": "edge",
                    "from": { "anchor": "a", "side": "left" },
                    "to": { "anchor": "b", "side": "left" },
                    "route": { "type": "corridor", "clearance": 20.0 },
                    "stroke": { "weight": 1.0, "color": "ink" }
                },
                // 7: Corridor right (clearance 20): a.right (120,80) -> b.right (280,160), lane_x = 280 + 20 = 300.
                {
                    "type": "edge",
                    "from": { "anchor": "a", "side": "right" },
                    "to": { "anchor": "b", "side": "right" },
                    "route": { "type": "corridor", "clearance": 20.0 },
                    "stroke": { "weight": 1.0, "color": "ink" }
                },
                // 8: Zero-length collapsed straight edge: `a.right (120,80)` -> `d.left (120,80)`.
                //    Collapses to 1 point (len < 2), label still centers at (120, 80) without 0/0 NaN.
                {
                    "type": "edge",
                    "from": { "anchor": "a", "side": "right" },
                    "to": { "anchor": "d", "side": "left" },
                    "stroke": { "weight": 1.0, "color": "ink" },
                    "labels": [{
                        "at": 0.5,
                        "node": { "type": "box", "label": "lbl-zero", "width": 16.0, "height": 10.0 }
                    }]
                }
            ]
        }),
    );

    let (bound, out) = layout_value(&doc, &fonts);
    assert!(
        out.diagnostics.is_empty(),
        "unexpected diagnostics: {:?}",
        out.diagnostics
    );

    let diag_node = node_by_label(&bound, &out, "geom-diag");
    let LaidOutNodeKind::Diagram(ref laid_diag) = diag_node.kind else {
        panic!("expected LaidOutNodeKind::Diagram");
    };
    let pts = |i: usize| -> Vec<(f32, f32)> {
        let crate::compiler::layout::LaidOutConnector::Edge { render_points, .. } =
            &laid_diag.connectors[i]
        else {
            panic!("expected LaidOutConnector::Edge");
        };
        render_points
            .iter()
            .map(|p| (p.x.get(), p.y.get()))
            .collect()
    };

    assert_eq!(pts(0), vec![(120.0, 80.0), (250.0, 80.0), (250.0, 140.0)]);
    assert_eq!(
        pts(1),
        vec![(120.0, 80.0), (145.0, 80.0), (145.0, 160.0), (220.0, 160.0)]
    );
    assert_eq!(
        pts(2),
        vec![(220.0, 160.0), (205.0, 160.0), (205.0, 80.0), (120.0, 80.0)]
    );
    assert_eq!(pts(3), vec![(120.0, 80.0), (220.0, 80.0)]);
    assert_eq!(
        pts(4),
        vec![(90.0, 60.0), (90.0, 40.0), (250.0, 40.0), (250.0, 140.0)]
    );
    assert_eq!(
        pts(5),
        vec![(90.0, 100.0), (90.0, 200.0), (250.0, 200.0), (250.0, 180.0)]
    );
    assert_eq!(
        pts(6),
        vec![(60.0, 80.0), (40.0, 80.0), (40.0, 160.0), (220.0, 160.0)]
    );
    assert_eq!(
        pts(7),
        vec![(120.0, 80.0), (300.0, 80.0), (300.0, 160.0), (280.0, 160.0)]
    );
    assert!(
        pts(8).len() < 2,
        "zero-length edge should collapse below 2 points, got {:?}",
        pts(8)
    );

    assert_rect_approx(
        node_by_label(&bound, &out, "lbl-arc").rect,
        rect(210.0, 65.0, 20.0, 10.0),
    );
    assert_rect_approx(
        node_by_label(&bound, &out, "lbl-seg").rect,
        rect(140.0, 95.0, 10.0, 10.0),
    );
    assert_rect_approx(
        node_by_label(&bound, &out, "lbl-flat-seg1").rect,
        rect(144.0, 76.0, 12.0, 8.0),
    );
    assert_rect_approx(
        node_by_label(&bound, &out, "lbl-zero").rect,
        rect(112.0, 75.0, 16.0, 10.0),
    );
}

#[test]
fn scenario_6_pass3b_hard_diagnostics_unbounded_missing_glyph_overflow_and_label_inheritance() {
    use crate::compiler::compile;
    use crate::{ErrorCode, ImageAssets};

    let fonts = default_latin_fonts();
    let images = ImageAssets::new();

    // 1. Polyline overflow (both axes) + mutual exclusivity of label/ancestor_label +
    //    label rect overflow + bare flex/fr/rule/layer UNBOUNDED_SIZE + MISSING_GLYPH.
    let diag_doc = single_page_diagram_doc(
        (200.0, 120.0),
        json!({
            "type": "box",
            "label": "outer-box",
            "width": 200.0,
            "height": 120.0,
            "child": {
                "type": "diagram",
                "label": "main-diag",
                "child": {
                    "type": "row",
                    "gap": 40.0,
                    "children": [
                        { "node": { "type": "box", "anchor": "a", "width": 60.0, "height": 40.0 } },
                        { "node": { "type": "box", "anchor": "b", "width": 60.0, "height": 40.0 } }
                    ]
                },
                "connectors": [
                    // 0: Corridor top exceeds top of diagram_rect (y = 0 - 15 = -15 -> +15pt vertical overflow).
                    {
                        "type": "edge",
                        "from": { "anchor": "a", "side": "top" },
                        "to": { "anchor": "b", "side": "top" },
                        "route": { "type": "corridor", "clearance": 15.0 },
                        "stroke": { "weight": 1.0, "color": "ink" }
                    },
                    // 1: Label pushed outside both horizontal and vertical bounds -> 2 OVERFLOW diagnostics on label root.
                    {
                        "type": "edge",
                        "from": { "anchor": "a", "side": "right" },
                        "to": { "anchor": "b", "side": "left" },
                        "stroke": { "weight": 1.0, "color": "ink" },
                        "labels": [
                            {
                                "offset": { "x": 150.0, "y": -30.0 },
                                "node": { "type": "box", "label": "oob-label", "width": 40.0, "height": 20.0 }
                            },
                            // Bare flex inside label -> UNBOUNDED_SIZE.
                            {
                                "node": {
                                    "type": "row",
                                    "label": "bare-flex-label",
                                    "children": [
                                        { "size": { "type": "flex", "weight": 1.0 }, "node": { "type": "box", "height": 10.0 } }
                                    ]
                                }
                            },
                            // Bare fr grid inside label -> UNBOUNDED_SIZE.
                            {
                                "node": {
                                    "type": "grid",
                                    "label": "bare-fr-label",
                                    "columns": [{ "type": "fr", "weight": 1.0 }],
                                    "children": [
                                        { "node": { "type": "box", "height": 10.0 } }
                                    ]
                                }
                            },
                            // Bare rule inside label -> UNBOUNDED_SIZE.
                            {
                                "node": {
                                    "type": "rule",
                                    "label": "bare-rule-label",
                                    "direction": "horizontal",
                                    "weight": 1.0,
                                    "color": "ink"
                                }
                            },
                            // Missing glyph inside label -> MISSING_GLYPH.
                            {
                                "node": {
                                    "type": "text",
                                    "label": "cjk-label",
                                    "textStyle": "body",
                                    "runs": [{ "type": "text", "text": "\u{4E2D}" }]
                                }
                            }
                        ]
                    }
                ]
            }
        }),
    );

    let (bound, out) = layout_value(&diag_doc, &fonts);
    let diag_id = bound
        .nodes()
        .iter()
        .find(|n| n.label.as_deref() == Some("main-diag"))
        .unwrap()
        .id;

    // Polyline overflow has node_id = diagram_id, ast_path = "...connectors[0]", label = Some("main-diag"), ancestor_label = None.
    let conn_ov = out
        .diagnostics
        .iter()
        .find(|d| {
            d.code == DiagnosticCode::Overflow
                && d.ast_path.as_deref() == Some("pages[0].root.child.connectors[0]")
        })
        .expect("expected connector polyline OVERFLOW");
    assert_eq!(conn_ov.severity, Severity::Error);
    assert_eq!(conn_ov.node_id, Some(diag_id));
    assert_eq!(conn_ov.label.as_deref(), Some("main-diag"));
    assert_eq!(conn_ov.ancestor_label, None);
    assert_eq!(conn_ov.message, "vertical overflow by +15pt");

    // Label overflow on both axes carries `label = Some("oob-label")` and `ancestor_label = None`.
    let lbl_ovs: Vec<&str> = out
        .diagnostics
        .iter()
        .filter(|d| d.code == DiagnosticCode::Overflow && d.label.as_deref() == Some("oob-label"))
        .map(|d| d.message.as_str())
        .collect();
    assert_eq!(
        lbl_ovs.len(),
        2,
        "expected both H and V overflow on oob-label, got {lbl_ovs:?}"
    );

    // Unbounded size on bare flex, fr grid, and rule inside labels.
    for lbl in ["bare-flex-label", "bare-fr-label", "bare-rule-label"] {
        assert!(
            out.diagnostics
                .iter()
                .any(|d| d.code == DiagnosticCode::UnboundedSize && d.label.as_deref() == Some(lbl)),
            "expected UNBOUNDED_SIZE for `{lbl}`, diagnostics: {:?}",
            out.diagnostics
        );
    }

    // Missing glyph inside connector label.
    let mg = out
        .diagnostics
        .iter()
        .find(|d| d.code == DiagnosticCode::MissingGlyph && d.label.as_deref() == Some("cjk-label"))
        .expect("expected MISSING_GLYPH on cjk-label");
    assert_eq!(mg.severity, Severity::Error);

    // Unlabeled diagram inside labeled box populates `ancestor_label = Some("outer-box")` on connector overflow,
    // and unlabeled label root inside labeled diagram populates `ancestor_label = Some("main-diag")`.
    let unlabeled_doc = single_page_diagram_doc(
        (200.0, 120.0),
        json!({
            "type": "box",
            "label": "outer-box",
            "width": 200.0,
            "height": 120.0,
            "child": {
                "type": "diagram",
                "child": {
                    "type": "row",
                    "gap": 40.0,
                    "children": [
                        { "node": { "type": "box", "anchor": "a", "width": 60.0, "height": 40.0 } },
                        { "node": { "type": "box", "anchor": "b", "width": 60.0, "height": 40.0 } }
                    ]
                },
                "connectors": [{
                    "type": "edge",
                    "from": { "anchor": "a", "side": "top" },
                    "to": { "anchor": "b", "side": "top" },
                    "route": { "type": "corridor", "clearance": 12.0 },
                    "stroke": { "weight": 1.0, "color": "ink" }
                }]
            }
        }),
    );
    let (_, unlabeled_out) = layout_value(&unlabeled_doc, &fonts);
    let inherited_ov = unlabeled_out
        .diagnostics
        .iter()
        .find(|d| d.code == DiagnosticCode::Overflow)
        .expect("expected inherited ancestor_label overflow");
    assert_eq!(inherited_ov.label, None);
    assert_eq!(inherited_ov.ancestor_label.as_deref(), Some("outer-box"));

    // Verify Pass 3b errors block emit_pdf / emit_pptx via EMIT_BLOCKED.
    let compiled_err = compile(
        &serde_json::to_string(&unlabeled_doc).unwrap(),
        &fonts,
        &images,
    )
    .unwrap();
    assert_eq!(
        compiled_err.emit_pdf().unwrap_err().code(),
        ErrorCode::EmitBlocked
    );
    #[cfg(feature = "pptx")]
    assert_eq!(
        compiled_err
            .emit_pptx(&crate::PptxOptions::default())
            .unwrap_err()
            .code(),
        ErrorCode::EmitBlocked
    );

    // Unlabeled label root inside labeled diagram populates `ancestor_label = Some("main-diag")`.
    let unlabeled_lbl_doc = single_page_diagram_doc(
        (200.0, 120.0),
        json!({
            "type": "diagram",
            "label": "main-diag",
            "child": {
                "type": "row",
                "gap": 40.0,
                "children": [
                    { "node": { "type": "box", "anchor": "a", "width": 60.0, "height": 40.0 } },
                    { "node": { "type": "box", "anchor": "b", "width": 60.0, "height": 40.0 } }
                ]
            },
            "connectors": [{
                "type": "edge",
                "from": { "anchor": "a", "side": "right" },
                "to": { "anchor": "b", "side": "left" },
                "stroke": { "weight": 1.0, "color": "ink" },
                "labels": [{
                    "offset": { "x": 0.0, "y": -50.0 },
                    "node": { "type": "box", "width": 20.0, "height": 12.0 }
                }]
            }]
        }),
    );
    let (_, unlabeled_lbl_out) = layout_value(&unlabeled_lbl_doc, &fonts);
    let lbl_anc = unlabeled_lbl_out
        .diagnostics
        .iter()
        .find(|d| d.code == DiagnosticCode::Overflow)
        .expect("expected label overflow");
    assert_eq!(lbl_anc.label, None);
    assert_eq!(lbl_anc.ancestor_label.as_deref(), Some("main-diag"));

    // 2. Fatal Pass 3b error (`INVALID_CHART`) inside a connector label propagates out of `layout_document`.
    let mut chart_err_doc = single_page_diagram_doc(
        (300.0, 200.0),
        json!({
            "type": "diagram",
            "child": {
                "type": "row",
                "gap": 40.0,
                "children": [
                    { "node": { "type": "box", "anchor": "a", "width": 60.0, "height": 40.0 } },
                    { "node": { "type": "box", "anchor": "b", "width": 60.0, "height": 40.0 } }
                ]
            },
            "connectors": [{
                "type": "edge",
                "from": { "anchor": "a", "side": "right" },
                "to": { "anchor": "b", "side": "left" },
                "stroke": { "weight": 1.0, "color": "ink" },
                "labels": [{
                    "node": {
                        "type": "box",
                        "width": 120.0,
                        "height": 80.0,
                        "child": {
                            "type": "chart",
                            "label": "label-chart",
                            "spec": {
                                "type": "timelineBars",
                                "categories": ["Q1"],
                                "values": [10.0]
                            }
                        }
                    }
                }]
            }]
        }),
    );
    chart_err_doc["themes"]["light"]["chart"] = json!({
        "fontRole": "sans",
        "series": ["ink"],
        "actualColor": "ink",
        "forecastColor": "ink",
        "positiveColor": "ink",
        "negativeColor": "ink",
        "mutedBarColor": "ink",
        "axisColor": "ink",
        "gridColor": "ink",
        "labelColor": "ink",
        "mutedLabelColor": "ink",
        "forecastZoneFill": "#ffffff",
        "legendCardFill": "#ffffff",
        "legendCardBorder": "border",
        "calloutFill": "#ffffff",
        "referenceLineColor": "ink",
        "markerHaloColor": "#ffffff",
        "compactThresholds": { "narrowWidth": 120.0, "shortHeight": 80.0 },
        "minPlotSize": { "width": 20.0, "height": 20.0 },
        "typography": {
            "regular": { "tickSize": 8.0, "axisLabelSize": 8.0, "valueSize": 8.0, "legendSize": 8.0 },
            "compact": { "tickSize": 7.0, "axisLabelSize": 7.0, "valueSize": 7.0, "legendSize": 7.0 }
        }
    });
    let mut chart_bound = bind_value(&chart_err_doc, &fonts);
    let chart_node_id = node_id_by_label(&chart_bound, "label-chart");
    let BoundNode::Chart(ref mut bound_chart) =
        chart_bound.nodes_mut()[chart_node_id.as_usize()].kind
    else {
        panic!("expected BoundNode::Chart");
    };
    let crate::charts::ChartRenderSpec::TimelineBars(ref mut tb) = bound_chart.spec else {
        panic!("expected TimelineBars");
    };
    tb.values.pop();
    let err = layout_document(&chart_bound, &fonts).unwrap_err();
    assert_eq!(err.code(), ErrorCode::InvalidChart);
    assert_eq!(
        err.ast_path(),
        Some("pages[0].root.connectors[0].labels[0].node.child")
    );
}

#[test]
fn regression_diagram_render_points_recollapse_after_f32_quantization() {
    use crate::compiler::layout::LaidOutNodeKind;

    let fonts = default_latin_fonts();
    // Exact f32 values whose f64 midpoint (200.00000381469727) exceeds COLLAPSE_EPS (1e-6)
    // yet rounds back to 200.0_f32 after Pt(f32) quantization:
    let third_500 = 500.0_f32 / 3.0_f32;
    let third_200 = 200.0_f32 / 3.0_f32;

    let doc = single_page_diagram_doc(
        (400.0, 300.0),
        json!({
            "type": "diagram",
            "label": "quant-diag",
            "child": {
                "type": "box",
                "width": 400.0,
                "height": 300.0,
                "child": {
                    "type": "layer",
                    "children": [
                        { "inset": { "top": 60.0, "right": 0.0, "bottom": 0.0, "left": 100.0 }, "node": { "type": "box", "anchor": "a", "width": 100.0, "height": 40.0 } },
                        { "inset": { "top": 180.0, "right": 0.0, "bottom": 0.0, "left": third_500 }, "node": { "type": "box", "anchor": "b", "width": third_200, "height": 40.0 } },
                        { "inset": { "top": 180.0, "right": 0.0, "bottom": 0.0, "left": 40.0 }, "node": { "type": "box", "anchor": "c", "width": 60.0, "height": 40.0 } },
                        { "inset": { "top": third_500, "right": 0.0, "bottom": 0.0, "left": 200.0 }, "node": { "type": "box", "anchor": "d", "width": 60.0, "height": third_200 } }
                    ]
                }
            },
            "connectors": [
                // 0: Perpendicular elbow whose first horizontal leg (3.81e-6 pt) collapses in f32.
                {
                    "type": "edge",
                    "from": { "anchor": "a", "side": "right" },
                    "to": { "anchor": "b", "side": "top" },
                    "route": { "type": "elbow" },
                    "stroke": { "weight": 1.5, "color": "ink" },
                    "startArrow": "triangle",
                    "endArrow": "triangle"
                },
                // 1: Opposite-side elbow (explicit `at: 0.5` disables overlap projection) whose
                //    middle vertical leg (3.81e-6 pt) collapses in f32 into a flat collinear line.
                {
                    "type": "edge",
                    "from": { "anchor": "c", "side": "right", "at": 0.5 },
                    "to": { "anchor": "d", "side": "left", "at": 0.5 },
                    "route": { "type": "elbow" },
                    "stroke": { "weight": 1.5, "color": "ink" },
                    "startArrow": "triangle",
                    "endArrow": "triangle"
                }
            ]
        }),
    );

    let (bound, out) = layout_value(&doc, &fonts);
    assert!(
        out.diagnostics.is_empty(),
        "unexpected diagnostics: {:?}",
        out.diagnostics
    );

    let diag_node = node_by_label(&bound, &out, "quant-diag");
    let LaidOutNodeKind::Diagram(ref laid_diag) = diag_node.kind else {
        panic!("expected LaidOutNodeKind::Diagram");
    };
    let pts = |i: usize| -> Vec<(f32, f32)> {
        let crate::compiler::layout::LaidOutConnector::Edge { render_points, .. } =
            &laid_diag.connectors[i]
        else {
            panic!("expected LaidOutConnector::Edge");
        };
        render_points
            .iter()
            .map(|p| (p.x.get(), p.y.get()))
            .collect()
    };

    assert_eq!(pts(0), vec![(200.0, 80.0), (200.0, 180.0)]);
    assert_eq!(pts(1), vec![(100.0, 200.0), (200.0, 200.0)]);
}

#[test]
fn bus_scenario_3_and_5_all_four_directions_staggered_off_center_n1_and_distinct_at() {
    use crate::Point;
    use crate::compiler::layout::{LaidOutConnector, LaidOutNodeKind};

    let fonts = default_latin_fonts();
    let make_box = |anchor: &str, left: f64, top: f64, w: f64, h: f64| -> Value {
        json!({
            "inset": { "top": top, "right": 0.0, "bottom": 0.0, "left": left },
            "node": { "type": "box", "anchor": anchor, "width": w, "height": h }
        })
    };

    let doc = single_page_diagram_doc(
        (600.0, 500.0),
        json!({
            "type": "diagram",
            "label": "bus-dir-diag",
            "child": {
                "type": "box",
                "width": 600.0,
                "height": 500.0,
                "child": {
                    "type": "layer",
                    "children": [
                        // Vertical Bottom fan-out (off-center hub left of all 3 staggered branches):
                        // hub_b: (20, 20, 40, 20) -> bottom@0.5 = (40, 40)
                        // vb1: (100, 100, 40, 20) -> top@0.5 = (120, 100) [nearest y = 100]
                        // vb2: (200, 140, 40, 20) -> top@0.5 = (220, 140)
                        // vb3: (300, 120, 40, 20) -> top@0.5 = (320, 120)
                        make_box("hub_b", 20.0, 20.0, 40.0, 20.0),
                        make_box("vb1", 100.0, 100.0, 40.0, 20.0),
                        make_box("vb2", 200.0, 140.0, 40.0, 20.0),
                        make_box("vb3", 300.0, 120.0, 40.0, 20.0),
                        // Vertical Top fan-out (hub below, off-center right of all 3 staggered branches):
                        // hub_t: (340, 260, 40, 20) -> top@0.5 = (360, 260)
                        // vt1: (60, 180, 40, 20) -> bottom@0.5 = (80, 200) [nearest y = max = 200]
                        // vt2: (160, 160, 40, 20) -> bottom@0.5 = (180, 180)
                        // vt3: (260, 170, 40, 20) -> bottom@0.5 = (280, 190)
                        make_box("hub_t", 340.0, 260.0, 40.0, 20.0),
                        make_box("vt1", 60.0, 180.0, 40.0, 20.0),
                        make_box("vt2", 160.0, 160.0, 40.0, 20.0),
                        make_box("vt3", 260.0, 170.0, 40.0, 20.0),
                        // Horizontal Right fan-out (off-center hub above all 3 staggered branches):
                        // hub_r: (20, 300, 40, 20) -> right@0.5 = (60, 310)
                        // hr1: (140, 340, 40, 20) -> left@0.5 = (140, 350) [nearest x = min = 140]
                        // hr2: (180, 380, 40, 20) -> left@0.5 = (180, 390)
                        // hr3: (160, 420, 40, 20) -> left@0.5 = (160, 430)
                        make_box("hub_r", 20.0, 300.0, 40.0, 20.0),
                        make_box("hr1", 140.0, 340.0, 40.0, 20.0),
                        make_box("hr2", 180.0, 380.0, 40.0, 20.0),
                        make_box("hr3", 160.0, 420.0, 40.0, 20.0),
                        // Horizontal Left fan-out (off-center hub below all 3 staggered branches):
                        // hub_l: (520, 440, 40, 20) -> left@0.5 = (520, 450)
                        // hl1: (400, 320, 40, 20) -> right@0.5 = (440, 330) [nearest x = max = 440]
                        // hl2: (360, 360, 40, 20) -> right@0.5 = (400, 370)
                        // hl3: (380, 400, 40, 20) -> right@0.5 = (420, 410)
                        make_box("hub_l", 520.0, 440.0, 40.0, 20.0),
                        make_box("hl1", 400.0, 320.0, 40.0, 20.0),
                        make_box("hl2", 360.0, 360.0, 40.0, 20.0),
                        make_box("hl3", 380.0, 400.0, 40.0, 20.0),
                        // N=1 overlapping boxes (must NOT perform cross-axis overlap projection!) & distinct `at` target:
                        // n1_hub: (420, 20, 100, 20) -> bottom@0.5 = (470, 40)
                        // n1_dst: (440, 100, 120, 20) -> top@0.5 = (500, 100), top@0.25 = (470, 100), top@0.75 = (530, 100)
                        make_box("n1_hub", 420.0, 20.0, 100.0, 20.0),
                        make_box("n1_dst", 440.0, 100.0, 120.0, 20.0)
                    ]
                }
            },
            "connectors": [
                // 0: Bottom Ratio(0.5): y_bar = 40 + (100 - 40)*0.5 = 70; x in [40, 320].
                {
                    "type": "bus",
                    "from": { "anchor": "hub_b", "side": "bottom" },
                    "branches": [
                        { "to": { "anchor": "vb1", "side": "top" } },
                        { "to": { "anchor": "vb2", "side": "top" } },
                        { "to": { "anchor": "vb3", "side": "top" } }
                    ],
                    "stroke": { "weight": 1.0, "color": "ink" }
                },
                // 1: Bottom Offset(15): y_bar = 40 + 15 = 55; x in [40, 320].
                {
                    "type": "bus",
                    "from": { "anchor": "hub_b", "side": "bottom" },
                    "branches": [
                        { "to": { "anchor": "vb1", "side": "top" } },
                        { "to": { "anchor": "vb3", "side": "top" } }
                    ],
                    "bend": { "type": "offset", "value": 15.0 },
                    "stroke": { "weight": 1.0, "color": "ink" }
                },
                // 2: Top Ratio(0.25): ref_y = max(200, 180, 190) = 200 -> y_bar = 260 + (200 - 260)*0.25 = 245; x in [80, 360].
                {
                    "type": "bus",
                    "from": { "anchor": "hub_t", "side": "top" },
                    "branches": [
                        { "to": { "anchor": "vt1", "side": "bottom" } },
                        { "to": { "anchor": "vt2", "side": "bottom" } },
                        { "to": { "anchor": "vt3", "side": "bottom" } }
                    ],
                    "bend": { "type": "ratio", "value": 0.25 },
                    "stroke": { "weight": 1.0, "color": "ink" }
                },
                // 3: Top Offset(20): y_bar = 260 - 20 = 240.
                {
                    "type": "bus",
                    "from": { "anchor": "hub_t", "side": "top" },
                    "branches": [
                        { "to": { "anchor": "vt1", "side": "bottom" } }
                    ],
                    "bend": { "type": "offset", "value": 20.0 },
                    "stroke": { "weight": 1.0, "color": "ink" }
                },
                // 4: Right Ratio(0.5): ref_x = min(140, 180, 160) = 140 -> x_bar = 60 + 40 = 100; y in [310, 430].
                {
                    "type": "bus",
                    "from": { "anchor": "hub_r", "side": "right" },
                    "branches": [
                        { "to": { "anchor": "hr1", "side": "left" } },
                        { "to": { "anchor": "hr2", "side": "left" } },
                        { "to": { "anchor": "hr3", "side": "left" } }
                    ],
                    "stroke": { "weight": 1.0, "color": "ink" }
                },
                // 5: Left Ratio(0.5): ref_x = max(440, 400, 420) = 440 -> x_bar = 520 + (440 - 520)*0.5 = 480; y in [330, 450].
                {
                    "type": "bus",
                    "from": { "anchor": "hub_l", "side": "left" },
                    "branches": [
                        { "to": { "anchor": "hl1", "side": "right" } },
                        { "to": { "anchor": "hl2", "side": "right" } },
                        { "to": { "anchor": "hl3", "side": "right" } }
                    ],
                    "stroke": { "weight": 1.0, "color": "ink" }
                },
                // 6: Left Offset(30): x_bar = 520 - 30 = 490.
                {
                    "type": "bus",
                    "from": { "anchor": "hub_l", "side": "left" },
                    "branches": [
                        { "to": { "anchor": "hl1", "side": "right" } }
                    ],
                    "bend": { "type": "offset", "value": 30.0 },
                    "stroke": { "weight": 1.0, "color": "ink" }
                },
                // 7: N=1 bus with overlapping boxes -> uses uniform at=0.5 ((470,40) & (500,100)), NOT overlap projection!
                {
                    "type": "bus",
                    "from": { "anchor": "n1_hub", "side": "bottom" },
                    "branches": [
                        { "to": { "anchor": "n1_dst", "side": "top" } }
                    ],
                    "stroke": { "weight": 1.0, "color": "ink" }
                },
                // 8: Scenario 3: two branches targeting same anchor `n1_dst` at 0.25 (x=470) and 0.75 (x=530).
                {
                    "type": "bus",
                    "from": { "anchor": "n1_hub", "side": "bottom" },
                    "branches": [
                        { "to": { "anchor": "n1_dst", "side": "top", "at": 0.25 } },
                        { "to": { "anchor": "n1_dst", "side": "top", "at": 0.75 } }
                    ],
                    "stroke": { "weight": 1.0, "color": "ink" }
                }
            ]
        }),
    );

    let (bound, out) = layout_value(&doc, &fonts);
    assert!(
        out.diagnostics.is_empty(),
        "unexpected diagnostics: {:?}",
        out.diagnostics
    );

    let diag_node = node_by_label(&bound, &out, "bus-dir-diag");
    let LaidOutNodeKind::Diagram(ref laid_diag) = diag_node.kind else {
        panic!("expected LaidOutNodeKind::Diagram");
    };
    type SegF32 = Option<((f32, f32), (f32, f32))>;
    let seg_f32 = |s: Option<(Point, Point)>| -> SegF32 {
        s.map(|(a, b)| ((a.x.get(), a.y.get()), (b.x.get(), b.y.get())))
    };
    let get_bus = |i: usize| -> (SegF32, SegF32, Vec<SegF32>) {
        let LaidOutConnector::Bus {
            trunk,
            crossbar,
            drops,
            ..
        } = &laid_diag.connectors[i]
        else {
            panic!("expected LaidOutConnector::Bus at {i}");
        };
        (
            seg_f32(*trunk),
            seg_f32(*crossbar),
            drops.iter().copied().map(seg_f32).collect(),
        )
    };

    // 0: Bottom Ratio(0.5)
    assert_eq!(
        get_bus(0),
        (
            Some(((40.0, 40.0), (40.0, 70.0))),
            Some(((40.0, 70.0), (320.0, 70.0))),
            vec![
                Some(((120.0, 70.0), (120.0, 100.0))),
                Some(((220.0, 70.0), (220.0, 140.0))),
                Some(((320.0, 70.0), (320.0, 120.0))),
            ]
        )
    );
    // Bit-identical quantized y_bar across trunk, crossbar, and every drop.
    let LaidOutConnector::Bus {
        trunk: Some((_, tb)),
        crossbar: Some((cb0, cb1)),
        drops,
        ..
    } = &laid_diag.connectors[0]
    else {
        panic!("expected non-collapsed bus 0");
    };
    assert_eq!(tb.y, cb0.y);
    assert_eq!(cb0.y, cb1.y);
    for drop in drops {
        assert_eq!(drop.unwrap().0.y, cb0.y);
    }

    // 1: Bottom Offset(15)
    assert_eq!(
        get_bus(1),
        (
            Some(((40.0, 40.0), (40.0, 55.0))),
            Some(((40.0, 55.0), (320.0, 55.0))),
            vec![
                Some(((120.0, 55.0), (120.0, 100.0))),
                Some(((320.0, 55.0), (320.0, 120.0))),
            ]
        )
    );
    // 2: Top Ratio(0.25)
    assert_eq!(
        get_bus(2),
        (
            Some(((360.0, 260.0), (360.0, 245.0))),
            Some(((80.0, 245.0), (360.0, 245.0))),
            vec![
                Some(((80.0, 245.0), (80.0, 200.0))),
                Some(((180.0, 245.0), (180.0, 180.0))),
                Some(((280.0, 245.0), (280.0, 190.0))),
            ]
        )
    );
    // 3: Top Offset(20)
    assert_eq!(
        get_bus(3),
        (
            Some(((360.0, 260.0), (360.0, 240.0))),
            Some(((80.0, 240.0), (360.0, 240.0))),
            vec![Some(((80.0, 240.0), (80.0, 200.0)))]
        )
    );
    // 4: Right Ratio(0.5)
    assert_eq!(
        get_bus(4),
        (
            Some(((60.0, 310.0), (100.0, 310.0))),
            Some(((100.0, 310.0), (100.0, 430.0))),
            vec![
                Some(((100.0, 350.0), (140.0, 350.0))),
                Some(((100.0, 390.0), (180.0, 390.0))),
                Some(((100.0, 430.0), (160.0, 430.0))),
            ]
        )
    );
    // 5: Left Ratio(0.5)
    assert_eq!(
        get_bus(5),
        (
            Some(((520.0, 450.0), (480.0, 450.0))),
            Some(((480.0, 330.0), (480.0, 450.0))),
            vec![
                Some(((480.0, 330.0), (440.0, 330.0))),
                Some(((480.0, 370.0), (400.0, 370.0))),
                Some(((480.0, 410.0), (420.0, 410.0))),
            ]
        )
    );
    // 6: Left Offset(30)
    assert_eq!(
        get_bus(6),
        (
            Some(((520.0, 450.0), (490.0, 450.0))),
            Some(((490.0, 330.0), (490.0, 450.0))),
            vec![Some(((490.0, 330.0), (440.0, 330.0)))]
        )
    );
    // 7: N=1 overlapping boxes (uniform at=0.5, no cross-axis overlap projection)
    assert_eq!(
        get_bus(7),
        (
            Some(((470.0, 40.0), (470.0, 70.0))),
            Some(((470.0, 70.0), (500.0, 70.0))),
            vec![Some(((500.0, 70.0), (500.0, 100.0)))]
        )
    );
    // 8: Scenario 3 distinct `at` ports (0.25 and 0.75) on one anchor
    assert_eq!(
        get_bus(8),
        (
            Some(((470.0, 40.0), (470.0, 70.0))),
            Some(((470.0, 70.0), (530.0, 70.0))),
            vec![
                Some(((470.0, 70.0), (470.0, 100.0))),
                Some(((530.0, 70.0), (530.0, 100.0))),
            ]
        )
    );
}

#[test]
fn bus_scenario_6_zero_length_segment_collapse_and_collapsed_labels() {
    use crate::compiler::layout::{LaidOutConnector, LaidOutNodeKind};

    let fonts = default_latin_fonts();
    let doc = single_page_diagram_doc(
        (300.0, 220.0),
        json!({
            "type": "diagram",
            "label": "collapse-bus",
            "child": {
                "type": "box",
                "width": 300.0,
                "height": 220.0,
                "child": {
                    "type": "layer",
                    "children": [
                        { "inset": { "top": 20.0, "right": 0.0, "bottom": 0.0, "left": 80.0 }, "node": { "type": "box", "anchor": "hub", "width": 60.0, "height": 20.0 } },
                        { "inset": { "top": 100.0, "right": 0.0, "bottom": 0.0, "left": 80.0 }, "node": { "type": "box", "anchor": "collinear", "width": 60.0, "height": 20.0 } },
                        { "inset": { "top": 140.0, "right": 0.0, "bottom": 0.0, "left": 180.0 }, "node": { "type": "box", "anchor": "far", "width": 60.0, "height": 20.0 } }
                    ]
                }
            },
            "connectors": [
                // 0: N=1 collinear (x0 == x1 == 110) -> crossbar = None, trunk and drop kept.
                {
                    "type": "bus",
                    "from": { "anchor": "hub", "side": "bottom" },
                    "branches": [{ "to": { "anchor": "collinear", "side": "top" } }],
                    "stroke": { "weight": 1.0, "color": "ink" }
                },
                // 1: bend = Ratio(0.0) -> trunk = None, trunk label places at p0 (110, 40).
                {
                    "type": "bus",
                    "from": { "anchor": "hub", "side": "bottom" },
                    "branches": [
                        { "to": { "anchor": "collinear", "side": "top" } },
                        { "to": { "anchor": "far", "side": "top" } }
                    ],
                    "bend": { "type": "ratio", "value": 0.0 },
                    "stroke": { "weight": 1.0, "color": "ink" },
                    "labels": [{
                        "at": 0.5,
                        "node": { "type": "box", "label": "lbl-zero-trunk", "width": 20.0, "height": 10.0 }
                    }]
                },
                // 2: bend = Offset(0.0) -> trunk = None.
                {
                    "type": "bus",
                    "from": { "anchor": "hub", "side": "bottom" },
                    "branches": [
                        { "to": { "anchor": "collinear", "side": "top" } },
                        { "to": { "anchor": "far", "side": "top" } }
                    ],
                    "bend": { "type": "offset", "value": 0.0 },
                    "stroke": { "weight": 1.0, "color": "ink" }
                },
                // 3: bend = Ratio(1.0) -> y_bar = 100 -> drops[0] = None, drops[1] = Some((210,100)->(210,140)),
                //    branch 0 label still places cleanly at (110, 100).
                {
                    "type": "bus",
                    "from": { "anchor": "hub", "side": "bottom" },
                    "branches": [
                        {
                            "to": { "anchor": "collinear", "side": "top" },
                            "labels": [{
                                "at": 0.5,
                                "node": { "type": "box", "label": "lbl-zero-drop", "width": 16.0, "height": 8.0 }
                            }]
                        },
                        { "to": { "anchor": "far", "side": "top" } }
                    ],
                    "bend": { "type": "ratio", "value": 1.0 },
                    "stroke": { "weight": 1.0, "color": "ink" }
                }
            ]
        }),
    );

    let (bound, out) = layout_value(&doc, &fonts);
    assert!(
        out.diagnostics.is_empty(),
        "unexpected diagnostics: {:?}",
        out.diagnostics
    );

    let diag_node = node_by_label(&bound, &out, "collapse-bus");
    let LaidOutNodeKind::Diagram(ref laid_diag) = diag_node.kind else {
        panic!("expected LaidOutNodeKind::Diagram");
    };

    let LaidOutConnector::Bus {
        trunk: t0,
        crossbar: c0,
        drops: d0,
        ..
    } = &laid_diag.connectors[0]
    else {
        panic!("expected Bus 0");
    };
    assert!(t0.is_some());
    assert_eq!(*c0, None, "collinear N=1 crossbar must collapse to None");
    assert_eq!(d0.len(), 1);
    assert!(d0[0].is_some());

    let LaidOutConnector::Bus {
        trunk: t1,
        crossbar: c1,
        drops: d1,
        ..
    } = &laid_diag.connectors[1]
    else {
        panic!("expected Bus 1");
    };
    assert_eq!(*t1, None, "Ratio(0.0) trunk must collapse to None");
    assert!(c1.is_some());
    assert!(d1[0].is_some() && d1[1].is_some());

    let LaidOutConnector::Bus { trunk: t2, .. } = &laid_diag.connectors[2] else {
        panic!("expected Bus 2");
    };
    assert_eq!(*t2, None, "Offset(0.0) trunk must collapse to None");

    let LaidOutConnector::Bus {
        trunk: t3,
        crossbar: c3,
        drops: d3,
        ..
    } = &laid_diag.connectors[3]
    else {
        panic!("expected Bus 3");
    };
    assert!(t3.is_some());
    assert!(c3.is_some());
    assert_eq!(
        *d3.first().unwrap(),
        None,
        "Ratio(1.0) nearest drop must collapse to None"
    );
    assert!(d3[1].is_some());

    // Labels on collapsed segments center cleanly at collapsed anchor points.
    assert_rect_approx(
        node_by_label(&bound, &out, "lbl-zero-trunk").rect,
        rect(100.0, 35.0, 20.0, 10.0),
    );
    assert_rect_approx(
        node_by_label(&bound, &out, "lbl-zero-drop").rect,
        rect(102.0, 96.0, 16.0, 8.0),
    );
}

#[test]
fn bus_scenario_7_label_placement_and_pass3_hard_diagnostics() {
    use crate::compiler::compile;
    use crate::{ErrorCode, ImageAssets};

    let fonts = default_latin_fonts();
    let images = ImageAssets::new();

    // 1. Valid trunk and per-branch label placement.
    // hub: (120, 20, 60, 20) -> bottom@0.5 = (150, 40)
    // b1: (40, 120, 60, 20) -> top@0.5 = (70, 120)
    // b2: (200, 120, 60, 20) -> top@0.5 = (230, 120)
    // y_bar = 80. Trunk: (150, 40)->(150, 80). Drop0: (70, 80)->(70, 120). Drop1: (230, 80)->(230, 120).
    let valid_doc = single_page_diagram_doc(
        (300.0, 180.0),
        json!({
            "type": "diagram",
            "label": "lbl-bus",
            "child": {
                "type": "box",
                "width": 300.0,
                "height": 180.0,
                "child": {
                    "type": "layer",
                    "children": [
                        { "inset": { "top": 20.0, "right": 0.0, "bottom": 0.0, "left": 120.0 }, "node": { "type": "box", "anchor": "hub", "width": 60.0, "height": 20.0 } },
                        { "inset": { "top": 120.0, "right": 0.0, "bottom": 0.0, "left": 40.0 }, "node": { "type": "box", "anchor": "b1", "width": 60.0, "height": 20.0 } },
                        { "inset": { "top": 120.0, "right": 0.0, "bottom": 0.0, "left": 200.0 }, "node": { "type": "box", "anchor": "b2", "width": 60.0, "height": 20.0 } }
                    ]
                }
            },
            "connectors": [{
                "type": "bus",
                "from": { "anchor": "hub", "side": "bottom" },
                "branches": [
                    {
                        "to": { "anchor": "b1", "side": "top" },
                        "labels": [
                            { "at": 0.0, "node": { "type": "box", "label": "b1-bar", "width": 20.0, "height": 10.0 } },
                            { "at": 0.5, "segment": 0, "offset": { "x": 6.0, "y": -4.0 }, "node": { "type": "box", "label": "b1-mid", "width": 20.0, "height": 10.0 } }
                        ]
                    },
                    {
                        "to": { "anchor": "b2", "side": "top" },
                        "labels": [
                            { "at": 0.5, "node": { "type": "box", "label": "b2-mid", "width": 16.0, "height": 8.0 } }
                        ]
                    }
                ],
                "stroke": { "weight": 1.0, "color": "ink" },
                "labels": [
                    { "at": 0.5, "offset": { "x": 10.0, "y": 0.0 }, "node": { "type": "box", "label": "trunk-mid", "width": 20.0, "height": 10.0 } },
                    { "at": 1.0, "node": { "type": "box", "label": "trunk-bar", "width": 20.0, "height": 10.0 } }
                ]
            }]
        }),
    );

    let (bound, out) = layout_value(&valid_doc, &fonts);
    assert!(
        out.diagnostics.is_empty(),
        "unexpected diagnostics: {:?}",
        out.diagnostics
    );
    // trunk-mid: anchor (150, 60) + (10, 0) = (160, 60), 20x10 -> (150, 55, 20, 10)
    assert_rect_approx(
        node_by_label(&bound, &out, "trunk-mid").rect,
        rect(150.0, 55.0, 20.0, 10.0),
    );
    // trunk-bar: anchor (150, 80), 20x10 -> (140, 75, 20, 10)
    assert_rect_approx(
        node_by_label(&bound, &out, "trunk-bar").rect,
        rect(140.0, 75.0, 20.0, 10.0),
    );
    // b1-bar: anchor (70, 80), 20x10 -> (60, 75, 20, 10)
    assert_rect_approx(
        node_by_label(&bound, &out, "b1-bar").rect,
        rect(60.0, 75.0, 20.0, 10.0),
    );
    // b1-mid: anchor (70, 100) + (6, -4) = (76, 96), 20x10 -> (66, 91, 20, 10)
    assert_rect_approx(
        node_by_label(&bound, &out, "b1-mid").rect,
        rect(66.0, 91.0, 20.0, 10.0),
    );
    // b2-mid: anchor (230, 100), 16x8 -> (222, 96, 16, 8)
    assert_rect_approx(
        node_by_label(&bound, &out, "b2-mid").rect,
        rect(222.0, 96.0, 16.0, 8.0),
    );

    // 2. Offset bend pushing crossbar past diagram_rect -> OVERFLOW at connectors[0].
    let bend_ov_doc = single_page_diagram_doc(
        (200.0, 120.0),
        json!({
            "type": "diagram",
            "label": "ov-bus-diag",
            "child": {
                "type": "box",
                "width": 200.0,
                "height": 120.0,
                "child": {
                    "type": "layer",
                    "children": [
                        { "inset": { "top": 20.0, "right": 0.0, "bottom": 0.0, "left": 80.0 }, "node": { "type": "box", "anchor": "hub", "width": 40.0, "height": 20.0 } },
                        { "inset": { "top": 80.0, "right": 0.0, "bottom": 0.0, "left": 40.0 }, "node": { "type": "box", "anchor": "b1", "width": 40.0, "height": 20.0 } },
                        { "inset": { "top": 80.0, "right": 0.0, "bottom": 0.0, "left": 120.0 }, "node": { "type": "box", "anchor": "b2", "width": 40.0, "height": 20.0 } }
                    ]
                }
            },
            "connectors": [{
                "type": "bus",
                "from": { "anchor": "hub", "side": "bottom" },
                "branches": [
                    { "to": { "anchor": "b1", "side": "top" } },
                    { "to": { "anchor": "b2", "side": "top" } }
                ],
                "bend": { "type": "offset", "value": 100.0 },
                "stroke": { "weight": 1.0, "color": "ink" }
            }]
        }),
    );
    let (_, bend_out) = layout_value(&bend_ov_doc, &fonts);
    let conn_ov = bend_out
        .diagnostics
        .iter()
        .find(|d| {
            d.code == DiagnosticCode::Overflow
                && d.ast_path.as_deref() == Some("pages[0].root.connectors[0]")
        })
        .expect("expected bus connector OVERFLOW");
    assert_eq!(conn_ov.severity, Severity::Error);
    assert_eq!(conn_ov.message, "vertical overflow by +20pt");

    // 3. Branch label overflow, bare rule / bare layer UNBOUNDED_SIZE, and trunk/branch MISSING_GLYPH.
    let lbl_err_doc = single_page_diagram_doc(
        (200.0, 120.0),
        json!({
            "type": "diagram",
            "label": "lbl-err-diag",
            "child": {
                "type": "box",
                "width": 200.0,
                "height": 120.0,
                "child": {
                    "type": "layer",
                    "children": [
                        { "inset": { "top": 10.0, "right": 0.0, "bottom": 0.0, "left": 80.0 }, "node": { "type": "box", "anchor": "hub", "width": 40.0, "height": 20.0 } },
                        { "inset": { "top": 80.0, "right": 0.0, "bottom": 0.0, "left": 40.0 }, "node": { "type": "box", "anchor": "b1", "width": 40.0, "height": 20.0 } }
                    ]
                }
            },
            "connectors": [{
                "type": "bus",
                "from": { "anchor": "hub", "side": "bottom" },
                "branches": [{
                    "to": { "anchor": "b1", "side": "top" },
                    "labels": [
                        {
                            "offset": { "x": -100.0, "y": 0.0 },
                            "node": { "type": "box", "label": "oob-branch-lbl", "width": 30.0, "height": 12.0 }
                        },
                        {
                            "node": {
                                "type": "rule",
                                "label": "bare-rule-branch",
                                "direction": "horizontal",
                                "weight": 1.0,
                                "color": "ink"
                            }
                        },
                        {
                            "node": {
                                "type": "layer",
                                "label": "bare-layer-branch",
                                "children": []
                            }
                        },
                        {
                            "node": {
                                "type": "text",
                                "label": "cjk-branch",
                                "textStyle": "body",
                                "runs": [{ "type": "text", "text": "\u{4E2D}" }]
                            }
                        }
                    ]
                }],
                "stroke": { "weight": 1.0, "color": "ink" },
                "labels": [{
                    "node": {
                        "type": "text",
                        "label": "cjk-trunk",
                        "textStyle": "body",
                        "runs": [{ "type": "text", "text": "\u{6587}" }]
                    }
                }]
            }]
        }),
    );
    let (_, lbl_out) = layout_value(&lbl_err_doc, &fonts);
    let has_diag = |code: DiagnosticCode, path: &str| -> bool {
        lbl_out
            .diagnostics
            .iter()
            .any(|d| d.code == code && d.ast_path.as_deref() == Some(path))
    };
    assert!(
        has_diag(
            DiagnosticCode::Overflow,
            "pages[0].root.connectors[0].branches[0].labels[0].node"
        ),
        "missing branch label OVERFLOW in {:?}",
        lbl_out.diagnostics
    );
    assert!(
        has_diag(
            DiagnosticCode::UnboundedSize,
            "pages[0].root.connectors[0].branches[0].labels[1].node"
        ),
        "missing bare rule UNBOUNDED_SIZE in {:?}",
        lbl_out.diagnostics
    );
    assert!(
        has_diag(
            DiagnosticCode::UnboundedSize,
            "pages[0].root.connectors[0].branches[0].labels[2].node"
        ),
        "missing bare layer UNBOUNDED_SIZE in {:?}",
        lbl_out.diagnostics
    );
    assert!(
        has_diag(
            DiagnosticCode::MissingGlyph,
            "pages[0].root.connectors[0].branches[0].labels[3].node"
        ),
        "missing branch MISSING_GLYPH in {:?}",
        lbl_out.diagnostics
    );
    assert!(
        has_diag(
            DiagnosticCode::MissingGlyph,
            "pages[0].root.connectors[0].labels[0].node"
        ),
        "missing trunk MISSING_GLYPH in {:?}",
        lbl_out.diagnostics
    );

    // emit_pdf and emit_pptx block with EMIT_BLOCKED on bus Pass 3b errors.
    let compiled_err = compile(
        &serde_json::to_string(&bend_ov_doc).unwrap(),
        &fonts,
        &images,
    )
    .unwrap();
    assert_eq!(
        compiled_err.emit_pdf().unwrap_err().code(),
        ErrorCode::EmitBlocked
    );
    #[cfg(feature = "pptx")]
    assert_eq!(
        compiled_err
            .emit_pptx(&crate::PptxOptions::default())
            .unwrap_err()
            .code(),
        ErrorCode::EmitBlocked
    );
}

fn placed_layer_item(x: f64, y: f64, node: Value) -> Value {
    json!({
        "inset": { "top": y, "right": 0.0, "bottom": 0.0, "left": x },
        "node": node
    })
}

fn painted_anchor_box(anchor: &str, w: f64, h: f64) -> Value {
    json!({
        "type": "box",
        "anchor": anchor,
        "width": w,
        "height": h,
        "fill": { "type": "solid", "color": "border" }
    })
}

#[test]
fn diagram_collision_scenario_2_edge_segment_obstacles_dedup_and_cap() {
    use crate::compiler::layout::{LaidOutConnectorCollision, LaidOutNodeKind};

    let fonts = default_latin_fonts();
    // Canvas 500x300:
    // (a) conn 0: `a1` [10,20 30x20] -> `b1` [450,20 30x20] at y=30, piercing 4 distinct obstacles:
    //     1. anchored+labeled painted box `obs-anchor` at [80,15 30x30]
    //     2. labeled painted box `obs-card` at [150,15 30x30]
    //     3. unlabeled text `"MidLabel"` at [220,24]
    //     4. unlabeled vertical rule at [320,10 1x40] (wrapped in 10x40 box)
    // (b) conn 1: `a2` [10,100 30x20] (right=(40,110)) -> `b2` [150,160 30x20] (top=(165,160))
    //     ElbowPerpendicular: (40,110) -> (165,110) -> (165,160).
    //     Painted card `corner-card` at [130,90 60x40] contains a text leaf and is pierced by BOTH segments!
    // (c) conn 2: `a3` [10,200 20x20] (right=(30,210)) -> `b3` [130,260 20x20] (left=(130,270))
    //     Diagonal passes through (80,240); painted box `diag-hit` at [65,225 30x30] is pierced.
    // (d) conn 3: `a4` [250,200 20x20] (right=(270,210)) -> `b4` [370,260 20x20] (left=(370,270))
    //     AABB of segment is [270,210]..[370,270]; painted box `aabb-miss` at [330,212 30x18] lies inside
    //     segment AABB (y in [212,230], x in [330,360]) while segment at x=330..360 has y=246..264 -> clear!
    let doc = single_page_diagram_doc(
        (500.0, 300.0),
        json!({
            "type": "diagram",
            "label": "s2-edge",
            "child": {
                "type": "box",
                "width": 500.0,
                "height": 300.0,
                "child": {
                    "type": "layer",
                    "children": [
                        // (a)
                        placed_layer_item(10.0, 20.0, painted_anchor_box("a1", 30.0, 20.0)),
                        placed_layer_item(80.0, 15.0, json!({
                            "type": "box",
                            "anchor": "obs-anchor",
                            "label": "ignored-because-anchor-wins",
                            "width": 30.0,
                            "height": 30.0,
                            "fill": { "type": "solid", "color": "border" }
                        })),
                        placed_layer_item(150.0, 15.0, json!({
                            "type": "box",
                            "label": "obs-card",
                            "width": 30.0,
                            "height": 30.0,
                            "fill": { "type": "solid", "color": "border" }
                        })),
                        placed_layer_item(220.0, 24.0, json!({
                            "type": "text",
                            "textStyle": "body",
                            "runs": [{ "type": "text", "text": "MidLabel" }]
                        })),
                        placed_layer_item(320.0, 10.0, json!({
                            "type": "box",
                            "width": 10.0,
                            "height": 40.0,
                            "child": {
                                "type": "rule",
                                "direction": "vertical",
                                "weight": 2.0,
                                "color": "ink"
                            }
                        })),
                        placed_layer_item(450.0, 20.0, painted_anchor_box("b1", 30.0, 20.0)),
                        // (b)
                        placed_layer_item(10.0, 100.0, painted_anchor_box("a2", 30.0, 20.0)),
                        placed_layer_item(130.0, 90.0, json!({
                            "type": "box",
                            "anchor": "corner-card",
                            "width": 60.0,
                            "height": 40.0,
                            "fill": { "type": "solid", "color": "border" },
                            "child": {
                                "type": "text",
                                "label": "inner-card-txt",
                                "textStyle": "body",
                                "runs": [{ "type": "text", "text": "Inside" }]
                            }
                        })),
                        placed_layer_item(150.0, 160.0, painted_anchor_box("b2", 30.0, 20.0)),
                        // (c)
                        placed_layer_item(10.0, 200.0, painted_anchor_box("a3", 20.0, 20.0)),
                        placed_layer_item(65.0, 225.0, painted_anchor_box("diag-hit", 30.0, 30.0)),
                        placed_layer_item(130.0, 260.0, painted_anchor_box("b3", 20.0, 20.0)),
                        // (d)
                        placed_layer_item(250.0, 200.0, painted_anchor_box("a4", 20.0, 20.0)),
                        placed_layer_item(330.0, 212.0, painted_anchor_box("aabb-miss", 30.0, 18.0)),
                        placed_layer_item(370.0, 260.0, painted_anchor_box("b4", 20.0, 20.0))
                    ]
                }
            },
            "connectors": [
                {
                    "type": "edge",
                    "from": { "anchor": "a1", "side": "right" },
                    "to": { "anchor": "b1", "side": "left" },
                    "route": { "type": "straight" },
                    "stroke": { "weight": 1.0, "color": "ink" }
                },
                {
                    "type": "edge",
                    "from": { "anchor": "a2", "side": "right" },
                    "to": { "anchor": "b2", "side": "top" },
                    "route": { "type": "elbow" },
                    "stroke": { "weight": 1.0, "color": "ink" }
                },
                {
                    "type": "edge",
                    "from": { "anchor": "a3", "side": "right", "at": 0.5 },
                    "to": { "anchor": "b3", "side": "left", "at": 0.5 },
                    "route": { "type": "straight" },
                    "stroke": { "weight": 1.0, "color": "ink" }
                },
                {
                    "type": "edge",
                    "from": { "anchor": "a4", "side": "right", "at": 0.5 },
                    "to": { "anchor": "b4", "side": "left", "at": 0.5 },
                    "route": { "type": "straight" },
                    "stroke": { "weight": 1.0, "color": "ink" }
                }
            ]
        }),
    );

    let (bound, out) = layout_value(&doc, &fonts);
    assert_eq!(
        out.diagnostics.len(),
        3,
        "expected exactly 3 ConnectorCollision warnings (connectors 0, 1, 2; none for 3), got: {:?}",
        out.diagnostics
    );
    for d in &out.diagnostics {
        assert_eq!(d.code, DiagnosticCode::ConnectorCollision);
        assert_eq!(d.severity, Severity::Warning);
        assert!(!d.is_error());
    }

    // (a) conn 0: 4 obstacles capped at 3 + `+1 more`.
    let d0 = out
        .diagnostics
        .iter()
        .find(|d| d.ast_path.as_deref() == Some("pages[0].root.connectors[0]"))
        .expect("missing conn 0 warning");
    assert_eq!(
        d0.message,
        r#"connector edge (a1 -> b1) intersects 4 obstacles [anchor "obs-anchor", box "obs-card", text "MidLabel", +1 more]"#
    );

    // (b) conn 1: corner-card counted once, child text not spammed, BOTH piercing segments retained.
    let d1 = out
        .diagnostics
        .iter()
        .find(|d| d.ast_path.as_deref() == Some("pages[0].root.connectors[1]"))
        .expect("missing conn 1 warning");
    assert_eq!(
        d1.message,
        r#"connector edge (a2 -> b2) intersects 1 obstacle [anchor "corner-card"]"#
    );
    let diag_node = node_by_label(&bound, &out, "s2-edge");
    let LaidOutNodeKind::Diagram(ref laid_diag) = diag_node.kind else {
        panic!("expected LaidOutNodeKind::Diagram");
    };
    let conn1_collisions: Vec<_> = laid_diag
        .collisions
        .iter()
        .filter(|c| {
            matches!(
                c,
                LaidOutConnectorCollision::SegmentObstacle {
                    connector_index: 1,
                    ..
                }
            )
        })
        .collect();
    assert_eq!(conn1_collisions.len(), 1);
    let LaidOutConnectorCollision::SegmentObstacle { segments, .. } = conn1_collisions[0] else {
        panic!("expected SegmentObstacle");
    };
    assert_eq!(
        segments.len(),
        2,
        "both elbow segments piercing corner-card must be preserved on SegmentObstacle"
    );

    // (c) conn 2: diagonal hit.
    let d2 = out
        .diagnostics
        .iter()
        .find(|d| d.ast_path.as_deref() == Some("pages[0].root.connectors[2]"))
        .expect("missing conn 2 warning");
    assert_eq!(
        d2.message,
        r#"connector edge (a3 -> b3) intersects 1 obstacle [anchor "diag-hit"]"#
    );

    // (d) conn 3: diagonal miss despite AABB overlap.
    assert!(
        out.diagnostics
            .iter()
            .all(|d| d.ast_path.as_deref() != Some("pages[0].root.connectors[3]")),
        "conn 3 diagonal passing clear of aabb-miss must emit zero warnings"
    );
}

#[test]
fn diagram_collision_scenario_3_bus_segment_obstacles_and_part_exclusions() {
    use crate::compiler::layout::{LaidOutConnectorCollision, LaidOutNodeKind};

    let fonts = default_latin_fonts();
    // (a) conn 0: bus trunk pierces `trunk-blocker`.
    // (b) conn 1: staggered bus with Offset(50) pushing crossbar (y=70) AND drop[1] (x=150, y=70..120)
    //     through sibling branch `b0` ([100,50 80x40], y=50..90).
    // (c) conn 2 & conn 3: clean buses with Ratio(0.0) (crossbar flush on hub bottom) and Ratio(1.0)
    //     (crossbar flush on nearest branch top).
    let doc = single_page_diagram_doc(
        (500.0, 260.0),
        json!({
            "type": "diagram",
            "label": "s3-bus",
            "child": {
                "type": "box",
                "width": 500.0,
                "height": 260.0,
                "child": {
                    "type": "layer",
                    "children": [
                        // (a)
                        placed_layer_item(10.0, 10.0, painted_anchor_box("hub-a", 40.0, 20.0)),
                        placed_layer_item(10.0, 50.0, painted_anchor_box("trunk-blocker", 40.0, 20.0)),
                        placed_layer_item(10.0, 150.0, painted_anchor_box("dst-a", 40.0, 20.0)),
                        // (b) hub-b bottom = (100, 30); offset 40 -> y_bar = 70.
                        //     b0 = [140, 50, 80, 40] (top=(180,50)); b1 = [160, 120, 60, 20] (top=(190,120)).
                        //     crossbar (100,70)->(190,70) pierces b0; drop[1] (190,70)->(190,120) pierces b0!
                        placed_layer_item(80.0, 10.0, painted_anchor_box("hub-b", 40.0, 20.0)),
                        placed_layer_item(140.0, 50.0, painted_anchor_box("b0", 80.0, 40.0)),
                        placed_layer_item(160.0, 120.0, painted_anchor_box("b1", 60.0, 20.0)),
                        // (c1) Ratio(0.0) clean bus: hub-c0 [280,10 40x20], c0a [250,80 40x20], c0b [310,80 40x20]
                        placed_layer_item(280.0, 10.0, painted_anchor_box("hub-c0", 40.0, 20.0)),
                        placed_layer_item(250.0, 80.0, painted_anchor_box("c0a", 40.0, 20.0)),
                        placed_layer_item(310.0, 80.0, painted_anchor_box("c0b", 40.0, 20.0)),
                        // (c2) Ratio(1.0) clean bus: hub-c1 [400,10 40x20], c1a [370,80 40x20], c1b [430,110 40x20]
                        placed_layer_item(400.0, 10.0, painted_anchor_box("hub-c1", 40.0, 20.0)),
                        placed_layer_item(370.0, 80.0, painted_anchor_box("c1a", 40.0, 20.0)),
                        placed_layer_item(430.0, 110.0, painted_anchor_box("c1b", 40.0, 20.0))
                    ]
                }
            },
            "connectors": [
                {
                    "type": "bus",
                    "from": { "anchor": "hub-a", "side": "bottom" },
                    "branches": [{ "to": { "anchor": "dst-a", "side": "top" } }],
                    "bend": { "type": "ratio", "value": 0.5 },
                    "stroke": { "weight": 1.0, "color": "ink" }
                },
                {
                    "type": "bus",
                    "from": { "anchor": "hub-b", "side": "bottom" },
                    "branches": [
                        { "to": { "anchor": "b0", "side": "top" } },
                        { "to": { "anchor": "b1", "side": "top" } }
                    ],
                    "bend": { "type": "offset", "value": 40.0 },
                    "stroke": { "weight": 1.0, "color": "ink" }
                },
                {
                    "type": "bus",
                    "from": { "anchor": "hub-c0", "side": "bottom" },
                    "branches": [
                        { "to": { "anchor": "c0a", "side": "top" } },
                        { "to": { "anchor": "c0b", "side": "top" } }
                    ],
                    "bend": { "type": "ratio", "value": 0.0 },
                    "stroke": { "weight": 1.0, "color": "ink" }
                },
                {
                    "type": "bus",
                    "from": { "anchor": "hub-c1", "side": "bottom" },
                    "branches": [
                        { "to": { "anchor": "c1a", "side": "top" } },
                        { "to": { "anchor": "c1b", "side": "top" } }
                    ],
                    "bend": { "type": "ratio", "value": 1.0 },
                    "stroke": { "weight": 1.0, "color": "ink" }
                }
            ]
        }),
    );

    let (bound, out) = layout_value(&doc, &fonts);
    assert_eq!(
        out.diagnostics.len(),
        2,
        "expected warnings only on conn 0 and conn 1 (none on Ratio 0.0 / Ratio 1.0), got: {:?}",
        out.diagnostics
    );

    let d0 = out
        .diagnostics
        .iter()
        .find(|d| d.ast_path.as_deref() == Some("pages[0].root.connectors[0]"))
        .expect("missing bus 0 warning");
    assert_eq!(
        d0.message,
        r#"connector bus (hub-a -> 1 branch) intersects 1 obstacle [anchor "trunk-blocker"]"#
    );

    let d1 = out
        .diagnostics
        .iter()
        .find(|d| d.ast_path.as_deref() == Some("pages[0].root.connectors[1]"))
        .expect("missing bus 1 warning");
    assert_eq!(
        d1.message,
        r#"connector bus (hub-b -> 2 branches) intersects 1 obstacle [anchor "b0"]"#
    );

    let diag_node = node_by_label(&bound, &out, "s3-bus");
    let LaidOutNodeKind::Diagram(ref laid_diag) = diag_node.kind else {
        panic!("expected LaidOutNodeKind::Diagram");
    };
    let conn1_seg = laid_diag
        .collisions
        .iter()
        .find_map(|c| match c {
            LaidOutConnectorCollision::SegmentObstacle {
                connector_index: 1,
                segments,
                ..
            } => Some(segments),
            _ => None,
        })
        .expect("expected SegmentObstacle for conn 1");
    assert_eq!(
        conn1_seg.len(),
        3,
        "expected crossbar, backtracking drop[0], and drop[1] piercing b0, got {conn1_seg:?}"
    );
}

#[test]
fn diagram_collision_scenario_4_exclusions_and_nested_anchors() {
    let fonts = default_latin_fonts();
    // Covers (a)-(f):
    // (a) Self-piercing straight self-loop `self-a.right -> self-a.top` -> CAUGHT on `self-a`,
    //     while a painted descendant `endpoint-badge` overlapped by `self-lbl` hits painted `self-a`
    //     once (stopping before child spam) instead of being silently ignored.
    // (b1) Painted ancestor swimlane wrapping `lane-l`, `lane-mid`, `lane-r` (edge crosses `lane-mid`,
    //      swimlane itself excluded via `proper_ancestors`).
    // (b2) Nested-anchor edge `inner-a -> group` where painted `group` wraps `inner-a` and `inner-mid`:
    //      `group` is a proper ancestor -> `group` excluded, `inner-mid` CAUGHT!
    // (d) Unpainted box spacer crossed by elbow -> excluded; unpainted wrapper holding crossed text `"UnwrappedTxt"` -> text CAUGHT!
    // (e) Zero-area (`UNBOUNDED_SIZE`) bare rule + `GRID_OUT_OF_BOUNDS` painted box in connector path -> zero CONNECTOR_COLLISION!
    // (f) Two perpendicular connectors crossing each other -> zero CONNECTOR_COLLISION!
    let doc = single_page_diagram_doc(
        (520.0, 340.0),
        json!({
            "type": "diagram",
            "label": "s4-exclusions",
            "child": {
                "type": "box",
                "width": 520.0,
                "height": 340.0,
                "child": {
                    "type": "layer",
                    "children": [
                        // (a) self-loop + (c) painted descendant badge inside endpoint
                        placed_layer_item(10.0, 10.0, json!({
                            "type": "box",
                            "anchor": "self-a",
                            "width": 60.0,
                            "height": 40.0,
                            "fill": { "type": "solid", "color": "border" },
                            "child": {
                                "type": "box",
                                "label": "endpoint-badge",
                                "width": 20.0,
                                "height": 14.0,
                                "fill": { "type": "solid", "color": "accent" }
                            }
                        })),
                        // (b1) Painted swimlane wrapping lane-l, lane-mid, lane-r
                        placed_layer_item(100.0, 10.0, json!({
                            "type": "box",
                            "label": "swimlane",
                            "width": 220.0,
                            "height": 50.0,
                            "padding": { "top": 10.0, "right": 10.0, "bottom": 10.0, "left": 10.0 },
                            "fill": { "type": "solid", "color": "border" },
                            "child": {
                                "type": "row",
                                "gap": 25.0,
                                "children": [
                                    { "node": painted_anchor_box("lane-l", 50.0, 30.0) },
                                    { "node": painted_anchor_box("lane-mid", 50.0, 30.0) },
                                    { "node": painted_anchor_box("lane-r", 50.0, 30.0) }
                                ]
                            }
                        })),
                        // (b2) Painted `group` wrapping `inner-a` and `inner-mid`
                        placed_layer_item(10.0, 80.0, json!({
                            "type": "box",
                            "anchor": "group",
                            "width": 200.0,
                            "height": 50.0,
                            "padding": { "top": 10.0, "right": 10.0, "bottom": 10.0, "left": 10.0 },
                            "fill": { "type": "solid", "color": "border" },
                            "child": {
                                "type": "row",
                                "gap": 30.0,
                                "children": [
                                    { "node": painted_anchor_box("inner-a", 40.0, 30.0) },
                                    { "node": painted_anchor_box("inner-mid", 40.0, 30.0) }
                                ]
                            }
                        })),
                        // (d) Unpainted spacer crossed by elbow + unpainted wrapper holding crossed text
                        placed_layer_item(10.0, 160.0, painted_anchor_box("d-from", 40.0, 20.0)),
                        placed_layer_item(100.0, 155.0, json!({
                            "type": "box",
                            "label": "unpainted-spacer",
                            "width": 50.0,
                            "height": 50.0
                        })),
                        placed_layer_item(100.0, 210.0, painted_anchor_box("d-to", 40.0, 20.0)),
                        placed_layer_item(240.0, 160.0, painted_anchor_box("t-from", 40.0, 20.0)),
                        placed_layer_item(300.0, 162.0, json!({
                            "type": "box",
                            "label": "unpainted-wrap",
                            "child": {
                                "type": "text",
                                "textStyle": "body",
                                "runs": [{ "type": "text", "text": "UnwrappedTxt" }]
                            }
                        })),
                        placed_layer_item(420.0, 160.0, painted_anchor_box("t-to", 40.0, 20.0)),
                        // (f) Perpendicular crossing wires (clean)
                        placed_layer_item(250.0, 240.0, painted_anchor_box("x-l", 30.0, 20.0)),
                        placed_layer_item(370.0, 240.0, painted_anchor_box("x-r", 30.0, 20.0)),
                        placed_layer_item(310.0, 200.0, painted_anchor_box("y-t", 30.0, 20.0)),
                        placed_layer_item(310.0, 280.0, painted_anchor_box("y-b", 30.0, 20.0))
                    ]
                }
            },
            "connectors": [
                // conn 0: self-loop on `self-a` with label directly overlapping its own descendant badge -> clean
                {
                    "type": "edge",
                    "from": { "anchor": "self-a", "side": "right" },
                    "to": { "anchor": "self-a", "side": "top" },
                    "route": { "type": "straight" },
                    "stroke": { "weight": 1.0, "color": "ink" },
                    "labels": [{
                        "at": 0.5,
                        "offset": { "x": -35.0, "y": -3.0 },
                        "node": { "type": "box", "label": "self-lbl", "width": 24.0, "height": 12.0 }
                    }]
                },
                // conn 1: inside swimlane -> catches `lane-mid` only, NOT `swimlane`
                {
                    "type": "edge",
                    "from": { "anchor": "lane-l", "side": "right" },
                    "to": { "anchor": "lane-r", "side": "left" },
                    "stroke": { "weight": 1.0, "color": "ink" }
                },
                // conn 2: nested-anchor `inner-a -> group` -> catches `inner-mid` only, NOT `group`
                {
                    "type": "edge",
                    "from": { "anchor": "inner-a", "side": "right" },
                    "to": { "anchor": "group", "side": "right" },
                    "route": { "type": "straight" },
                    "stroke": { "weight": 1.0, "color": "ink" }
                },
                // conn 3: elbow crossing unpainted spacer -> clean
                {
                    "type": "edge",
                    "from": { "anchor": "d-from", "side": "right" },
                    "to": { "anchor": "d-to", "side": "top" },
                    "route": { "type": "elbow" },
                    "stroke": { "weight": 1.0, "color": "ink" }
                },
                // conn 4: crosses unpainted wrapper holding text -> catches text only
                {
                    "type": "edge",
                    "from": { "anchor": "t-from", "side": "right" },
                    "to": { "anchor": "t-to", "side": "left" },
                    "stroke": { "weight": 1.0, "color": "ink" }
                },
                // conn 5 & 6: perpendicular wire-vs-wire crossing -> clean
                {
                    "type": "edge",
                    "from": { "anchor": "x-l", "side": "right" },
                    "to": { "anchor": "x-r", "side": "left" },
                    "stroke": { "weight": 1.0, "color": "ink" }
                },
                {
                    "type": "edge",
                    "from": { "anchor": "y-t", "side": "bottom" },
                    "to": { "anchor": "y-b", "side": "top" },
                    "stroke": { "weight": 1.0, "color": "ink" }
                }
            ]
        }),
    );

    let (bound, out) = layout_value(&doc, &fonts);
    // Falsifiably verify clause (c) label rect strictly overlaps `endpoint-badge` inside `self-a`.
    let badge_rect = node_by_label(&bound, &out, "endpoint-badge").rect;
    let self_lbl_rect = node_by_label(&bound, &out, "self-lbl").rect;
    let ov_w = self_lbl_rect
        .right()
        .unwrap()
        .min(badge_rect.right().unwrap())
        .get()
        - self_lbl_rect.x().max(badge_rect.x()).get();
    let ov_h = self_lbl_rect
        .bottom()
        .unwrap()
        .min(badge_rect.bottom().unwrap())
        .get()
        - self_lbl_rect.y().max(badge_rect.y()).get();
    assert!(
        ov_w > 1.0 && ov_h > 1.0,
        "clause (c) fixture must place self-lbl ({self_lbl_rect:?}) overlapping endpoint-badge ({badge_rect:?})"
    );
    let collision_diags: Vec<_> = out
        .diagnostics
        .iter()
        .filter(|d| d.code == DiagnosticCode::ConnectorCollision)
        .collect();
    assert_eq!(
        collision_diags.len(),
        5,
        "expected exactly 5 collision warnings (conn 0 seg + conn 0 lbl, conn 1, conn 2, conn 4), got: {collision_diags:?}"
    );
    assert_eq!(
        collision_diags[0].ast_path.as_deref(),
        Some("pages[0].root.connectors[0]")
    );
    assert_eq!(
        collision_diags[0].message,
        r#"connector edge (self-a -> self-a) intersects 1 obstacle [anchor "self-a"]"#
    );
    assert_eq!(
        collision_diags[1].ast_path.as_deref(),
        Some("pages[0].root.connectors[0].labels[0].node")
    );
    assert_eq!(
        collision_diags[1].message,
        r#"connector label (conn 0 label 0 ("self-lbl")) overlaps 1 obstacle [anchor "self-a"]"#
    );
    assert_eq!(
        collision_diags[2].ast_path.as_deref(),
        Some("pages[0].root.connectors[1]")
    );
    assert_eq!(
        collision_diags[2].message,
        r#"connector edge (lane-l -> lane-r) intersects 1 obstacle [anchor "lane-mid"]"#
    );
    assert_eq!(
        collision_diags[3].ast_path.as_deref(),
        Some("pages[0].root.connectors[2]")
    );
    assert_eq!(
        collision_diags[3].message,
        r#"connector edge (inner-a -> group) intersects 1 obstacle [anchor "inner-mid"]"#
    );
    assert_eq!(
        collision_diags[4].ast_path.as_deref(),
        Some("pages[0].root.connectors[4]")
    );
    assert_eq!(
        collision_diags[4].message,
        r#"connector edge (t-from -> t-to) intersects 1 obstacle [text "UnwrappedTxt"]"#
    );

    // (e) Error-recovered nodes: zero-area (`UNBOUNDED_SIZE` bare rule + empty text) and `GRID_OUT_OF_BOUNDS`
    // painted box at col 5 (laid out at (0,0) in recovery) must produce zero CONNECTOR_COLLISION warnings.
    let err_recovery_doc = single_page_diagram_doc(
        (240.0, 120.0),
        json!({
            "type": "diagram",
            "label": "s4-err-rec",
            "child": {
                "type": "box",
                "width": 240.0,
                "height": 120.0,
                "child": {
                    "type": "layer",
                    "children": [
                        placed_layer_item(0.0, 0.0, json!({
                            "type": "grid",
                            "columns": [{ "type": "pt", "value": 80.0 }, { "type": "pt", "value": 80.0 }],
                            "rows": [{ "type": "pt", "value": 40.0 }],
                            "children": [
                                {
                                    "col": 5,
                                    "row": 0,
                                    "node": {
                                        "type": "box",
                                        "label": "oob-painted-card",
                                        "width": 180.0,
                                        "height": 80.0,
                                        "fill": { "type": "solid", "color": "border" }
                                    }
                                }
                            ]
                        })),
                        placed_layer_item(10.0, 10.0, painted_anchor_box("e-from", 30.0, 20.0)),
                        placed_layer_item(100.0, 20.0, json!({
                            "type": "text",
                            "textStyle": "body",
                            "runs": [{ "type": "text", "text": "" }]
                        })),
                        placed_layer_item(120.0, 20.0, json!({
                            "type": "box",
                            "child": {
                                "type": "stack",
                                "children": [{
                                    "node": {
                                        "type": "rule",
                                        "direction": "vertical",
                                        "weight": 2.0,
                                        "color": "ink"
                                    }
                                }]
                            }
                        })),
                        placed_layer_item(180.0, 10.0, painted_anchor_box("e-to", 30.0, 20.0))
                    ]
                }
            },
            "connectors": [{
                "type": "edge",
                "from": { "anchor": "e-from", "side": "right" },
                "to": { "anchor": "e-to", "side": "left" },
                "stroke": { "weight": 1.0, "color": "ink" }
            }]
        }),
    );

    let (_, err_out) = layout_value(&err_recovery_doc, &fonts);
    assert!(
        err_out
            .diagnostics
            .iter()
            .any(|d| d.code == DiagnosticCode::GridOutOfBounds),
        "expected hard GRID_OUT_OF_BOUNDS on OOB grid child: {:?}",
        err_out.diagnostics
    );
    assert!(
        err_out
            .diagnostics
            .iter()
            .any(|d| d.code == DiagnosticCode::UnboundedSize),
        "expected hard UNBOUNDED_SIZE on vertical rule inside stack: {:?}",
        err_out.diagnostics
    );
    assert!(
        err_out
            .diagnostics
            .iter()
            .all(|d| d.code != DiagnosticCode::ConnectorCollision),
        "error-recovered OOB / zero-area nodes must never trigger CONNECTOR_COLLISION: {:?}",
        err_out.diagnostics
    );
}

#[test]
fn diagram_collision_scenario_5_tolerance_thin_rule_and_collapsed_connectors() {
    let fonts = default_latin_fonts();
    // (a) Segment sliding flush along obstacle top edge (y=20) AND another penetrating 5e-4 pt (< 1e-3 pt) -> clean.
    // (b) Diagonal segment grazing obstacle corner (100, 90) exactly -> clean.
    // (c) Two labels abutting flush (0pt gap) AND two labels overlapping by 5e-4 pt (< 1e-3 pt) -> clean.
    // (d) Vertical segment piercing a 0.5pt horizontal rule -> CONNECTOR_COLLISION!
    // (e) Collapsed zero-length edge & bus: collapsed segments emit zero SegmentObstacle warnings,
    //     while labels overlapping touching/own endpoints emit advisory LabelObstacle warnings
    //     (and label offset onto `side-card` catches `side-card`).
    let doc = single_page_diagram_doc(
        (460.0, 320.0),
        json!({
            "type": "diagram",
            "label": "s5-tol",
            "child": {
                "type": "box",
                "width": 460.0,
                "height": 320.0,
                "child": {
                    "type": "layer",
                    "children": [
                        // (a1) flush slide at y=20 along top edge of obs-flush [80, 20, 40, 20]
                        placed_layer_item(10.0, 10.0, painted_anchor_box("f-a", 30.0, 20.0)),
                        placed_layer_item(80.0, 20.0, painted_anchor_box("obs-flush", 40.0, 20.0)),
                        placed_layer_item(160.0, 10.0, painted_anchor_box("f-b", 30.0, 20.0)),
                        // (a2) sub-tolerance penetration: segment at y=60.00048828125 (5e-4 pt into obs at y=60)
                        placed_layer_item(10.0, 50.000_488_281_25, painted_anchor_box("t-a", 30.0, 20.0)),
                        placed_layer_item(80.0, 60.0, painted_anchor_box("obs-subtol", 40.0, 20.0)),
                        placed_layer_item(160.0, 50.000_488_281_25, painted_anchor_box("t-b", 30.0, 20.0)),
                        // (b) diagonal from (250, 50) to (290, 10) grazes corner (270, 30) of obs [270, 30, 30, 30]
                        placed_layer_item(230.0, 40.0, painted_anchor_box("g-a", 20.0, 20.0)),
                        placed_layer_item(270.0, 30.0, painted_anchor_box("obs-corner", 30.0, 30.0)),
                        placed_layer_item(290.0, 0.0, painted_anchor_box("g-b", 20.0, 20.0)),
                        // (c) label flush & sub-tol anchor pair at y=120
                        placed_layer_item(10.0, 110.0, painted_anchor_box("lc-a", 20.0, 20.0)),
                        placed_layer_item(210.0, 110.0, painted_anchor_box("lc-b", 20.0, 20.0)),
                        // (d) vertical segment piercing 0.5pt horizontal rule
                        placed_layer_item(350.0, 10.0, painted_anchor_box("r-top", 40.0, 20.0)),
                        placed_layer_item(330.0, 60.0, json!({
                            "type": "box",
                            "width": 80.0,
                            "child": {
                                "type": "rule",
                                "label": "thin-rule",
                                "direction": "horizontal",
                                "weight": 0.5,
                                "color": "ink"
                            }
                        })),
                        placed_layer_item(350.0, 90.0, painted_anchor_box("r-bot", 40.0, 20.0)),
                        // (e) collapsed zero-length edge (touching at x=60), collapsed Ratio(0.0) trunk bus,
                        //     collapsed Ratio(1.0) drop bus, and fully collapsed bus + side-card
                        placed_layer_item(20.0, 180.0, painted_anchor_box("ce-a", 40.0, 20.0)),
                        placed_layer_item(60.0, 180.0, painted_anchor_box("ce-b", 40.0, 20.0)),
                        placed_layer_item(130.0, 180.0, painted_anchor_box("cb-hub", 40.0, 20.0)),
                        placed_layer_item(130.0, 240.0, painted_anchor_box("cb-dst", 40.0, 20.0)),
                        placed_layer_item(200.0, 180.0, painted_anchor_box("cb2-hub", 40.0, 20.0)),
                        placed_layer_item(200.0, 200.0, painted_anchor_box("cb2-dst", 40.0, 20.0)),
                        placed_layer_item(280.0, 190.0, painted_anchor_box("side-card", 50.0, 40.0))
                    ]
                }
            },
            "connectors": [
                // conn 0: flush slide along obs-flush top -> clean
                {
                    "type": "edge",
                    "from": { "anchor": "f-a", "side": "right" },
                    "to": { "anchor": "f-b", "side": "left" },
                    "stroke": { "weight": 1.0, "color": "ink" }
                },
                // conn 1: sub-tolerance penetration (< 1e-3 pt) -> clean
                {
                    "type": "edge",
                    "from": { "anchor": "t-a", "side": "right" },
                    "to": { "anchor": "t-b", "side": "left" },
                    "stroke": { "weight": 1.0, "color": "ink" }
                },
                // conn 2: diagonal corner graze -> clean
                {
                    "type": "edge",
                    "from": { "anchor": "g-a", "side": "right", "at": 0.5 },
                    "to": { "anchor": "g-b", "side": "left", "at": 0.5 },
                    "route": { "type": "straight" },
                    "stroke": { "weight": 1.0, "color": "ink" }
                },
                // conn 3: labels flush (x=[50,70] and [70,90]) AND sub-tol overlap (x=[120,140] and [139.9995,159.9995]) -> clean
                {
                    "type": "edge",
                    "from": { "anchor": "lc-a", "side": "right" },
                    "to": { "anchor": "lc-b", "side": "left" },
                    "stroke": { "weight": 1.0, "color": "ink" },
                    "labels": [
                        { "at": 0.0, "offset": { "x": 30.0, "y": 0.0 }, "node": { "type": "box", "width": 20.0, "height": 10.0 } },
                        { "at": 0.0, "offset": { "x": 50.0, "y": 0.0 }, "node": { "type": "box", "width": 20.0, "height": 10.0 } },
                        { "at": 0.0, "offset": { "x": 100.0, "y": 0.0 }, "node": { "type": "box", "width": 20.0, "height": 10.0 } },
                        { "at": 0.0, "offset": { "x": 119.999_511_718_75, "y": 0.0 }, "node": { "type": "box", "width": 20.0, "height": 10.0 } }
                    ]
                },
                // conn 4: vertical segment piercing 0.5pt rule -> CONNECTOR_COLLISION!
                {
                    "type": "edge",
                    "from": { "anchor": "r-top", "side": "bottom" },
                    "to": { "anchor": "r-bot", "side": "top" },
                    "stroke": { "weight": 1.0, "color": "ink" }
                },
                // conn 5: collapsed zero-length edge with label centered on own endpoints -> clean
                {
                    "type": "edge",
                    "from": { "anchor": "ce-a", "side": "right" },
                    "to": { "anchor": "ce-b", "side": "left" },
                    "stroke": { "weight": 1.0, "color": "ink" },
                    "labels": [
                        { "at": 0.5, "node": { "type": "box", "width": 20.0, "height": 10.0 } }
                    ]
                },
                // conn 6: Ratio(0.0) collapsed trunk (trunk label on cb-hub) + Ratio(1.0) collapsed drop on conn 7 (branch label on cb-dst) -> both clean
                {
                    "type": "bus",
                    "from": { "anchor": "cb-hub", "side": "bottom" },
                    "branches": [{ "to": { "anchor": "cb-dst", "side": "top" } }],
                    "bend": { "type": "ratio", "value": 0.0 },
                    "stroke": { "weight": 1.0, "color": "ink" },
                    "labels": [
                        { "at": 0.5, "node": { "type": "box", "width": 16.0, "height": 8.0 } }
                    ]
                },
                {
                    "type": "bus",
                    "from": { "anchor": "cb-hub", "side": "bottom" },
                    "branches": [{
                        "to": { "anchor": "cb-dst", "side": "top" },
                        "labels": [
                            { "at": 0.5, "node": { "type": "box", "width": 16.0, "height": 8.0 } }
                        ]
                    }],
                    "bend": { "type": "ratio", "value": 1.0 },
                    "stroke": { "weight": 1.0, "color": "ink" }
                },
                // conn 8: fully collapsed zero-length bus (cb2-hub touching cb2-dst) with trunk label inside cb2-hub (clean)
                // and branch label offset onto side-card (COLLISION)
                {
                    "type": "bus",
                    "from": { "anchor": "cb2-hub", "side": "bottom" },
                    "branches": [{
                        "to": { "anchor": "cb2-dst", "side": "top" },
                        "labels": [
                            { "at": 0.5, "offset": { "x": 85.0, "y": 5.0 }, "node": { "type": "box", "label": "offset-lbl", "width": 20.0, "height": 10.0 } }
                        ]
                    }],
                    "stroke": { "weight": 1.0, "color": "ink" },
                    "labels": [
                        { "at": 0.5, "offset": { "x": 0.0, "y": -6.0 }, "node": { "type": "box", "width": 16.0, "height": 8.0 } }
                    ]
                }
            ]
        }),
    );

    let (_, out) = layout_value(&doc, &fonts);
    assert_eq!(
        out.diagnostics.len(),
        6,
        "expected 6 warnings (conn 4 thin rule + 5 LabelObstacle hits on own endpoints / side-card), got: {:?}",
        out.diagnostics
    );

    let find_diag = |path: &str| {
        out.diagnostics
            .iter()
            .find(|d| d.ast_path.as_deref() == Some(path))
            .unwrap_or_else(|| panic!("missing diagnostic at {path} in {:?}", out.diagnostics))
    };

    assert_eq!(
        find_diag("pages[0].root.connectors[4]").message,
        r#"connector edge (r-top -> r-bot) intersects 1 obstacle [rule "thin-rule"]"#
    );
    assert_eq!(
        find_diag("pages[0].root.connectors[5].labels[0].node").message,
        r#"connector label (conn 5 label 0) overlaps 2 obstacles [anchor "ce-a", anchor "ce-b"]"#
    );
    assert_eq!(
        find_diag("pages[0].root.connectors[6].labels[0].node").message,
        r#"connector label (conn 6 label 0) overlaps 1 obstacle [anchor "cb-hub"]"#
    );
    assert_eq!(
        find_diag("pages[0].root.connectors[7].branches[0].labels[0].node").message,
        r#"connector label (conn 7 branch 0 label 0) overlaps 1 obstacle [anchor "cb-dst"]"#
    );
    assert_eq!(
        find_diag("pages[0].root.connectors[8].labels[0].node").message,
        r#"connector label (conn 8 label 0) overlaps 1 obstacle [anchor "cb2-hub"]"#
    );
    assert_eq!(
        find_diag("pages[0].root.connectors[8].branches[0].labels[0].node").message,
        r#"connector label (conn 8 branch 0 label 0 ("offset-lbl")) overlaps 1 obstacle [anchor "side-card"]"#
    );
}

#[test]
fn diagram_collision_scenario_6_label_collisions_attachment_and_exclusivity() {
    let fonts = default_latin_fonts();

    // (a) 4 overlapping label pairs across same-connector split labels, same-bus trunk+branch labels,
    //     and cross-connector edge+bus labels (all stacked around (150, 80) in 3 distinct combinations + 1 extra):
    //     Slot 0: conn 0 label 0 (edge, at (150, 80))
    //     Slot 1: conn 0 label 1 (edge, at (150, 80)) -> overlaps Slot 0 (pair 1: same-connector edge)
    //     Slot 2: conn 1 label 0 (bus trunk, at (150, 80)) -> overlaps Slot 0 (pair 2: cross edge+bus) and Slot 1 (pair 3: cross edge+bus)
    //     Slot 3: conn 1 branch 0 label 0 (bus branch, at (150, 86)) -> overlaps Slot 2 only if we position cleanly!
    //     Even cleaner: make Slots 0, 1, 2 at (150, 80) [3 pairs: (0,1), (0,2), (1,2)] and Slot 3 at (150, 96) with Slot 2 tall enough?
    //     Or place Slot 0 at y=80 (h=12 -> 74..86), Slot 1 at y=80 (h=12 -> 74..86), Slot 2 at y=84 (h=20 -> 74..94),
    //     Slot 3 at y=92 (h=12 -> 86..98) ->
    //     Pairs:
    //       (0,1): 74..86 vs 74..86 -> overlap 12pt (same-connector edge)
    //       (0,2): 74..86 vs 74..94 -> overlap 12pt (cross-connector edge+bus)
    //       (1,2): 74..86 vs 74..94 -> overlap 12pt (cross-connector edge+bus)
    //       (2,3): 74..94 vs 86..98 -> overlap 8pt  (same-bus trunk+branch)
    //       (0,3): 74..86 vs 86..98 -> flush 0pt (NO overlap!)
    //       (1,3): 74..86 vs 86..98 -> flush 0pt (NO overlap!)
    //     EXACTLY 4 pairs!
    let doc_a = single_page_diagram_doc(
        (320.0, 200.0),
        json!({
            "type": "diagram",
            "label": "lbl-pairs-diag",
            "child": {
                "type": "box",
                "width": 320.0,
                "height": 200.0,
                "child": {
                    "type": "layer",
                    "children": [
                        placed_layer_item(20.0, 70.0, painted_anchor_box("e-a", 30.0, 20.0)),
                        placed_layer_item(250.0, 70.0, painted_anchor_box("e-b", 30.0, 20.0)),
                        placed_layer_item(135.0, 10.0, painted_anchor_box("b-hub", 30.0, 20.0)),
                        placed_layer_item(135.0, 150.0, painted_anchor_box("b-dst", 30.0, 20.0))
                    ]
                }
            },
            "connectors": [
                {
                    "type": "edge",
                    "from": { "anchor": "e-a", "side": "right" },
                    "to": { "anchor": "e-b", "side": "left" },
                    "stroke": { "weight": 1.0, "color": "ink" },
                    "labels": [
                        { "at": 0.5, "node": { "type": "box", "label": "e0", "width": 30.0, "height": 12.0 } },
                        { "at": 0.5, "node": { "type": "box", "width": 30.0, "height": 12.0 } }
                    ]
                },
                {
                    "type": "bus",
                    "from": { "anchor": "b-hub", "side": "bottom" },
                    "branches": [{
                        "to": { "anchor": "b-dst", "side": "top" },
                        "labels": [
                            { "at": 0.0, "offset": { "x": 0.0, "y": 2.0 }, "node": { "type": "box", "label": "br0", "width": 30.0, "height": 12.0 } }
                        ]
                    }],
                    "bend": { "type": "ratio", "value": 0.5 },
                    "stroke": { "weight": 1.0, "color": "ink" },
                    "labels": [
                        { "at": 1.0, "offset": { "x": 0.0, "y": -6.0 }, "node": { "type": "box", "label": "tr0", "width": 30.0, "height": 20.0 } }
                    ]
                }
            ]
        }),
    );
    // Check coords:
    // e-a.right = (50, 80), e-b.left = (250, 80) -> mid = (150, 80).
    // e0: [135, 74, 30, 12] -> y=74..86.
    // conn 0 label 1: [135, 74, 30, 12] -> y=74..86.
    // b-hub.bottom = (150, 30), b-dst.top = (150, 150) -> y_bar = 90.
    // tr0: anchor (150, 90) + (0, -6) = (150, 84), h=20 -> y=74..94!
    // br0: anchor (150, 90) + (0, 2) = (150, 92), h=12 -> y=86..98!
    let (bound_a, out_a) = layout_value(&doc_a, &fonts);
    assert_eq!(
        out_a.diagnostics.len(),
        1,
        "expected exactly 1 aggregated LabelLabel warning, got: {:?}",
        out_a.diagnostics
    );
    let diag_ll = &out_a.diagnostics[0];
    let diag_a_node = node_by_label(&bound_a, &out_a, "lbl-pairs-diag");
    assert_eq!(diag_ll.code, DiagnosticCode::ConnectorCollision);
    assert_eq!(diag_ll.severity, Severity::Warning);
    assert_eq!(diag_ll.node_id, Some(diag_a_node.id));
    assert_eq!(diag_ll.ast_path.as_deref(), Some("pages[0].root"));
    assert_eq!(diag_ll.label.as_deref(), Some("lbl-pairs-diag"));
    assert_eq!(diag_ll.ancestor_label, None);
    assert_eq!(
        diag_ll.message,
        r#"connector labels overlap (4 overlapping label pairs [conn 0 label 0 ("e0") vs conn 0 label 1, conn 0 label 0 ("e0") vs conn 1 label 0 ("tr0"), conn 0 label 1 vs conn 1 label 0 ("tr0"), +1 more])"#
    );

    // (b) Labeled & unlabeled label roots overlapping painted cards across:
    //     1. labeled diagram (`labeled-diag`)
    //     2. unlabeled diagram inside labeled parent box (`outer-panel`)
    let doc_b = single_page_diagram_doc(
        (420.0, 240.0),
        json!({
            "type": "stack",
            "gap": 20.0,
            "children": [
                {
                    "node": {
                        "type": "diagram",
                        "label": "labeled-diag",
                        "child": {
                            "type": "box",
                            "width": 420.0,
                            "height": 100.0,
                            "child": {
                                "type": "layer",
                                "children": [
                                    placed_layer_item(10.0, 10.0, painted_anchor_box("la", 30.0, 20.0)),
                                    placed_layer_item(200.0, 10.0, painted_anchor_box("lb", 30.0, 20.0)),
                                    placed_layer_item(90.0, 45.0, painted_anchor_box("card-1", 60.0, 30.0))
                                ]
                            }
                        },
                        "connectors": [{
                            "type": "edge",
                            "from": { "anchor": "la", "side": "right" },
                            "to": { "anchor": "lb", "side": "left" },
                            "stroke": { "weight": 1.0, "color": "ink" },
                            "labels": [
                                { "at": 0.4, "offset": { "x": 0.0, "y": 40.0 }, "node": { "type": "box", "label": "named-lbl-1", "width": 24.0, "height": 12.0 } },
                                { "at": 0.6, "offset": { "x": 0.0, "y": 40.0 }, "node": { "type": "box", "width": 24.0, "height": 12.0 } }
                            ]
                        }]
                    }
                },
                {
                    "node": {
                        "type": "box",
                        "label": "outer-panel",
                        "width": 420.0,
                        "height": 100.0,
                        "child": {
                            "type": "diagram",
                            "child": {
                                "type": "box",
                                "width": 420.0,
                                "height": 100.0,
                                "child": {
                                    "type": "layer",
                                    "children": [
                                        placed_layer_item(10.0, 10.0, painted_anchor_box("ua", 30.0, 20.0)),
                                        placed_layer_item(200.0, 10.0, painted_anchor_box("ub", 30.0, 20.0)),
                                        placed_layer_item(90.0, 45.0, painted_anchor_box("card-2", 60.0, 30.0))
                                    ]
                                }
                            },
                            "connectors": [{
                                "type": "edge",
                                "from": { "anchor": "ua", "side": "right" },
                                "to": { "anchor": "ub", "side": "left" },
                                "stroke": { "weight": 1.0, "color": "ink" },
                                "labels": [
                                    { "at": 0.4, "offset": { "x": 0.0, "y": 40.0 }, "node": { "type": "box", "label": "named-lbl-2", "width": 24.0, "height": 12.0 } },
                                    { "at": 0.6, "offset": { "x": 0.0, "y": 40.0 }, "node": { "type": "box", "width": 24.0, "height": 12.0 } }
                                ]
                            }]
                        }
                    }
                }
            ]
        }),
    );

    let (_, out_b) = layout_value(&doc_b, &fonts);
    assert_eq!(
        out_b.diagnostics.len(),
        4,
        "expected 4 LabelObstacle warnings, got: {:?}",
        out_b.diagnostics
    );
    for d in &out_b.diagnostics {
        assert_eq!(d.code, DiagnosticCode::ConnectorCollision);
        assert_eq!(d.severity, Severity::Warning);
        assert!(
            !(d.label.is_some() && d.ancestor_label.is_some()),
            "label and ancestor_label must be strictly mutually exclusive: {d:?}"
        );
    }

    let find_by_path = |path: &str| {
        out_b
            .diagnostics
            .iter()
            .find(|d| d.ast_path.as_deref() == Some(path))
            .unwrap_or_else(|| panic!("missing diagnostic at {path} in {:?}", out_b.diagnostics))
    };

    let l1_named = find_by_path("pages[0].root.children[0].node.connectors[0].labels[0].node");
    assert_eq!(l1_named.label.as_deref(), Some("named-lbl-1"));
    assert_eq!(l1_named.ancestor_label, None);

    let l1_unlabeled = find_by_path("pages[0].root.children[0].node.connectors[0].labels[1].node");
    assert_eq!(l1_unlabeled.label, None);
    assert_eq!(l1_unlabeled.ancestor_label.as_deref(), Some("labeled-diag"));

    let l2_named =
        find_by_path("pages[0].root.children[1].node.child.connectors[0].labels[0].node");
    assert_eq!(l2_named.label.as_deref(), Some("named-lbl-2"));
    assert_eq!(l2_named.ancestor_label, None);

    let l2_unlabeled =
        find_by_path("pages[0].root.children[1].node.child.connectors[0].labels[1].node");
    assert_eq!(l2_unlabeled.label, None);
    assert_eq!(l2_unlabeled.ancestor_label.as_deref(), Some("outer-panel"));
}

#[test]
fn diagram_collision_scenario_7_nested_diagrams_two_phase_audit() {
    use crate::compiler::layout::LaidOutNodeKind;

    let fonts = default_latin_fonts();
    // Outer diagram (anchors: out-l, out-r -> anchor_count == 2):
    // - Sibling nested diagram `inner-sibling` (anchors: in-a, in-b -> anchor_count == 2):
    //   - `in-a` painted card at [110, 20, 40, 30] is crossed by outer edge `out-l -> out-r` (y=35).
    //   - inner edge `in-a -> in-b` places painted label `in-pill` at (170, 80); outer edge's label
    //     `out-pill` is offset to (170, 80) and overlaps `in-pill`!
    // - Nested diagram `inner-in-endpoint` (anchors: ep-a, ep-b -> anchor_count == 2) INSIDE painted
    //   outer endpoint `out-r`: outer segment terminating on `out-r.left` must NOT warn against `out-r`
    //   or its children, while `over-endpoint-child` shifted onto `out-r` warns once against painted
    //   `out-r` and stops descending (zero spam from `ep-a` / `ep-pill`).
    let doc = single_page_diagram_doc(
        (460.0, 180.0),
        json!({
            "type": "diagram",
            "label": "outer-diag",
            "child": {
                "type": "box",
                "width": 460.0,
                "height": 180.0,
                "child": {
                    "type": "layer",
                    "children": [
                        placed_layer_item(10.0, 20.0, painted_anchor_box("out-l", 40.0, 30.0)),
                        placed_layer_item(110.0, 20.0, json!({
                            "type": "diagram",
                            "label": "inner-sibling",
                            "child": {
                                "type": "box",
                                "width": 160.0,
                                "height": 120.0,
                                "child": {
                                    "type": "layer",
                                    "children": [
                                        placed_layer_item(0.0, 0.0, painted_anchor_box("in-a", 40.0, 30.0)),
                                        placed_layer_item(0.0, 80.0, painted_anchor_box("in-b", 40.0, 30.0))
                                    ]
                                }
                            },
                            "connectors": [{
                                "type": "edge",
                                "from": { "anchor": "in-a", "side": "bottom" },
                                "to": { "anchor": "in-b", "side": "top" },
                                "stroke": { "weight": 1.0, "color": "ink" },
                                "labels": [{
                                    "at": 0.5,
                                    "offset": { "x": 40.0, "y": 0.0 },
                                    "node": {
                                        "type": "box",
                                        "label": "in-pill",
                                        "width": 40.0,
                                        "height": 16.0,
                                        "fill": { "type": "solid", "color": "border" }
                                    }
                                }]
                            }]
                        })),
                        placed_layer_item(300.0, 10.0, json!({
                            "type": "box",
                            "anchor": "out-r",
                            "width": 140.0,
                            "height": 100.0,
                            "fill": { "type": "solid", "color": "border" },
                            "child": {
                                "type": "diagram",
                                "label": "inner-in-endpoint",
                                "child": {
                                    "type": "box",
                                    "width": 140.0,
                                    "height": 100.0,
                                    "child": {
                                        "type": "layer",
                                        "children": [
                                            placed_layer_item(10.0, 10.0, painted_anchor_box("ep-a", 30.0, 20.0)),
                                            placed_layer_item(80.0, 10.0, painted_anchor_box("ep-b", 30.0, 20.0))
                                        ]
                                    }
                                },
                                "connectors": [{
                                    "type": "edge",
                                    "from": { "anchor": "ep-a", "side": "right" },
                                    "to": { "anchor": "ep-b", "side": "left" },
                                    "stroke": { "weight": 1.0, "color": "ink" },
                                    "labels": [{
                                        "at": 0.5,
                                        "node": {
                                            "type": "box",
                                            "label": "ep-pill",
                                            "width": 20.0,
                                            "height": 12.0,
                                            "fill": { "type": "solid", "color": "accent" }
                                        }
                                    }]
                                }]
                            }
                        }))
                    ]
                }
            },
            "connectors": [{
                "type": "edge",
                "from": { "anchor": "out-l", "side": "right", "at": 0.5 },
                "to": { "anchor": "out-r", "side": "left", "at": 0.25 },
                "route": { "type": "straight" },
                "stroke": { "weight": 1.0, "color": "ink" },
                "labels": [
                    // in-a bottom = (130, 50), in-b top = (130, 100), mid = (130, 75), in-pill center = (170, 75).
                    // outer edge runs from (50, 35) to (300, 35), mid = (175, 35) -> offset (0, 40) puts out-pill at (175, 75)!
                    {
                        "at": 0.5,
                        "offset": { "x": 0.0, "y": 40.0 },
                        "node": {
                            "type": "box",
                            "label": "out-pill",
                            "width": 40.0,
                            "height": 16.0,
                            "fill": { "type": "solid", "color": "border" }
                        }
                    },
                    // Label shifted inside excluded endpoint `out-r` directly over `ep-a` and `ep-pill` -> MUST NOT warn!
                    {
                        "at": 1.0,
                        "offset": { "x": 45.0, "y": -5.0 },
                        "node": {
                            "type": "box",
                            "label": "over-endpoint-child",
                            "width": 80.0,
                            "height": 40.0
                        }
                    }
                ]
            }]
        }),
    );

    let (bound, out) = layout_value(&doc, &fonts);

    let diag_payload = |label: &str| {
        let node = node_by_label(&bound, &out, label);
        match &node.kind {
            LaidOutNodeKind::Diagram(d) => d,
            other => panic!("expected Diagram for {label}, got {other:?}"),
        }
    };
    let outer = diag_payload("outer-diag");
    let inner_sib = diag_payload("inner-sibling");
    let inner_ep = diag_payload("inner-in-endpoint");

    assert_eq!(outer.anchor_count, 2, "outer counts only out-l and out-r");
    assert_eq!(inner_sib.anchor_count, 2, "inner-sibling counts in-a, in-b");
    assert_eq!(
        inner_ep.anchor_count, 2,
        "inner-in-endpoint counts ep-a, ep-b"
    );
    assert!(
        inner_sib.collisions.is_empty(),
        "inner-sibling must not duplicate outer collisions: {:?}",
        inner_sib.collisions
    );
    assert!(
        inner_ep.collisions.is_empty(),
        "inner-in-endpoint must have zero collisions: {:?}",
        inner_ep.collisions
    );
    assert_eq!(
        outer.collisions.len(),
        3,
        "outer must record 1 SegmentObstacle (in-a) + 2 LabelObstacle (in-pill, out-r), got: {:?}",
        outer.collisions
    );

    assert_eq!(
        out.diagnostics.len(),
        3,
        "expected exactly 3 outer warnings (in-a, in-pill, out-r; zero spam from nested ep-a/ep-pill), got: {:?}",
        out.diagnostics
    );
    let seg_warn = out
        .diagnostics
        .iter()
        .find(|d| d.ast_path.as_deref() == Some("pages[0].root.connectors[0]"))
        .expect("missing outer segment warning against in-a");
    assert_eq!(
        seg_warn.message,
        r#"connector edge (out-l -> out-r) intersects 1 obstacle [anchor "in-a"]"#
    );

    let lbl_warn = out
        .diagnostics
        .iter()
        .find(|d| d.ast_path.as_deref() == Some("pages[0].root.connectors[0].labels[0].node"))
        .expect("missing outer label warning against inner-sibling's placed connector label");
    assert_eq!(
        lbl_warn.message,
        r#"connector label (conn 0 label 0 ("out-pill")) overlaps 1 obstacle [box "in-pill"]"#
    );

    let ep_lbl_warn = out
        .diagnostics
        .iter()
        .find(|d| d.ast_path.as_deref() == Some("pages[0].root.connectors[0].labels[1].node"))
        .expect("missing outer label warning against painted endpoint out-r");
    assert_eq!(
        ep_lbl_warn.message,
        r#"connector label (conn 0 label 1 ("over-endpoint-child")) overlaps 1 obstacle [anchor "out-r"]"#
    );
}

#[test]
fn diagram_collision_text_ink_bounds_stretched_headings_align_and_empty() {
    use crate::compiler::layout::{LaidOutConnectorCollision, LaidOutNodeKind};

    let fonts = default_latin_fonts();
    // Inside a Tight 460pt stretched stack, short headings (`start`, `center`, `end`) have
    // `rect.width == 460pt` even though visible text ink is narrow (~40–60pt).
    // - Connectors in open channels beside the text ink must emit ZERO warnings.
    // - Connectors crossing the actual visible ink must warn with `obstacle_rect` tightly matching ink.
    // - Whitespace-only stretched text must emit ZERO warnings.
    let doc = single_page_diagram_doc(
        (460.0, 320.0),
        json!({
            "type": "diagram",
            "label": "text-ink-diag",
            "child": {
                "type": "box",
                "width": 460.0,
                "height": 320.0,
                "align": "stretch",
                "child": {
                    "type": "stack",
                    "gap": 16.0,
                    "align": "stretch",
                    "children": [
                        {
                            "node": {
                                "type": "row",
                                "justify": "space-between",
                                "children": [
                                    { "node": painted_anchor_box("tl", 60.0, 24.0) },
                                    { "node": painted_anchor_box("tc", 60.0, 24.0) },
                                    { "node": painted_anchor_box("tr", 60.0, 24.0) }
                                ]
                            }
                        },
                        {
                            "node": {
                                "type": "text",
                                "textStyle": "body",
                                "align": "start",
                                "runs": [{ "type": "text", "text": "Left Heading" }]
                            }
                        },
                        {
                            "node": {
                                "type": "text",
                                "textStyle": "body",
                                "align": "center",
                                "runs": [{ "type": "text", "text": "Center Heading" }]
                            }
                        },
                        {
                            "node": {
                                "type": "text",
                                "textStyle": "body",
                                "align": "end",
                                "runs": [{ "type": "text", "text": "Right Heading" }]
                            }
                        },
                        {
                            "node": {
                                "type": "text",
                                "textStyle": "body",
                                "align": "start",
                                "runs": [{ "type": "text", "text": "   " }]
                            }
                        },
                        {
                            "node": {
                                "type": "row",
                                "justify": "space-between",
                                "children": [
                                    { "node": painted_anchor_box("bl", 60.0, 24.0) },
                                    { "node": painted_anchor_box("bc", 60.0, 24.0) },
                                    { "node": painted_anchor_box("br", 60.0, 24.0) }
                                ]
                            }
                        }
                    ]
                }
            },
            "connectors": [
                // conn 0: left channel (x=30) -> hits "Left" only (misses "Mid", "Right", whitespace)
                {
                    "type": "edge",
                    "from": { "anchor": "tl", "side": "bottom" },
                    "to": { "anchor": "bl", "side": "top" },
                    "stroke": { "weight": 1.0, "color": "ink" }
                },
                // conn 1: center channel (x=230) -> hits "Mid" only (misses "Left", "Right", whitespace)
                {
                    "type": "edge",
                    "from": { "anchor": "tc", "side": "bottom" },
                    "to": { "anchor": "bc", "side": "top" },
                    "stroke": { "weight": 1.0, "color": "ink" }
                },
                // conn 2: right channel (x=430) -> hits "Right" only (misses "Left", "Mid", whitespace)
                {
                    "type": "edge",
                    "from": { "anchor": "tr", "side": "bottom" },
                    "to": { "anchor": "br", "side": "top" },
                    "stroke": { "weight": 1.0, "color": "ink" }
                },
                // conn 3: open channel at x=130 (between "Left" and "Mid") -> ZERO hits!
                {
                    "type": "edge",
                    "from": { "anchor": "tl", "side": "right" },
                    "to": { "anchor": "bc", "side": "left" },
                    "route": { "type": "elbow", "bend": { "type": "offset", "value": 70.0 } },
                    "stroke": { "weight": 1.0, "color": "ink" }
                }
            ]
        }),
    );

    let (bound, out) = layout_value(&doc, &fonts);
    assert_eq!(
        out.diagnostics.len(),
        3,
        "expected exactly 3 ink-rect text hits (conn 0 Left, conn 1 Mid, conn 2 Right; zero on open channel conn 3 or whitespace), got: {:?}",
        out.diagnostics
    );

    let msg_for = |path: &str| {
        out.diagnostics
            .iter()
            .find(|d| d.ast_path.as_deref() == Some(path))
            .unwrap_or_else(|| panic!("missing diagnostic at {path} in {:?}", out.diagnostics))
            .message
            .as_str()
    };
    assert_eq!(
        msg_for("pages[0].root.connectors[0]"),
        r#"connector edge (tl -> bl) intersects 1 obstacle [text "Left Heading"]"#
    );
    assert_eq!(
        msg_for("pages[0].root.connectors[1]"),
        r#"connector edge (tc -> bc) intersects 1 obstacle [text "Center Heading"]"#
    );
    assert_eq!(
        msg_for("pages[0].root.connectors[2]"),
        r#"connector edge (tr -> br) intersects 1 obstacle [text "Right Heading"]"#
    );

    // Verify stored obstacle_rect uses narrow ink width (< 120pt), NOT the full 460pt stretched slot.
    let diag_node = node_by_label(&bound, &out, "text-ink-diag");
    let LaidOutNodeKind::Diagram(ref laid_diag) = diag_node.kind else {
        panic!("expected Diagram");
    };
    for c in &laid_diag.collisions {
        if let LaidOutConnectorCollision::SegmentObstacle { obstacle_rect, .. } = c {
            assert!(
                obstacle_rect.width().get() < 120.0,
                "text obstacle_rect must reflect narrow ink width, got {obstacle_rect:?}"
            );
        }
    }
}

#[test]
fn diagram_collision_sibling_labels_self_piercing_endpoints_and_outward_self_loop() {
    let fonts = default_latin_fonts();
    let doc = single_page_diagram_doc(
        (520.0, 260.0),
        json!({
            "type": "diagram",
            "label": "unified-audit",
            "child": {
                "type": "box",
                "width": 520.0,
                "height": 260.0,
                "child": {
                    "type": "layer",
                    "children": [
                        // (a) Crossing pair where conn 1 slices through conn 0's painted pill label
                        placed_layer_item(10.0, 50.0, painted_anchor_box("hl", 40.0, 24.0)),
                        placed_layer_item(170.0, 50.0, painted_anchor_box("hr", 40.0, 24.0)),
                        placed_layer_item(90.0, 10.0, painted_anchor_box("vt", 40.0, 24.0)),
                        placed_layer_item(90.0, 90.0, painted_anchor_box("vb", 40.0, 24.0)),
                        // (b) Same-row perpendicular elbow (p1.right -> p2.top) piercing p2 interior
                        placed_layer_item(240.0, 20.0, painted_anchor_box("p1", 50.0, 30.0)),
                        placed_layer_item(350.0, 20.0, painted_anchor_box("p2", 50.0, 30.0)),
                        // (c) Reversed opposite edge (r2.right -> r1.left) piercing both r1 and r2
                        placed_layer_item(240.0, 90.0, painted_anchor_box("r1", 50.0, 30.0)),
                        placed_layer_item(350.0, 90.0, painted_anchor_box("r2", 50.0, 30.0)),
                        // (d) Clean outward corridor self-loop on `loop-ok` -> ZERO warnings!
                        placed_layer_item(430.0, 50.0, painted_anchor_box("loop-ok", 60.0, 30.0)),
                        // (e) Horizontal bus whose branch label spills onto own target `bt`
                        placed_layer_item(10.0, 170.0, painted_anchor_box("bh", 40.0, 30.0)),
                        placed_layer_item(110.0, 170.0, painted_anchor_box("bt", 60.0, 30.0))
                    ]
                }
            },
            "connectors": [
                // conn 0: horizontal edge with painted pill at (110, 62) -> clean against own segment!
                {
                    "type": "edge",
                    "from": { "anchor": "hl", "side": "right" },
                    "to": { "anchor": "hr", "side": "left" },
                    "stroke": { "weight": 1.0, "color": "ink" },
                    "labels": [{
                        "at": 0.5,
                        "node": {
                            "type": "box",
                            "label": "h-pill",
                            "width": 50.0,
                            "height": 16.0,
                            "fill": { "type": "solid", "color": "border" }
                        }
                    }]
                },
                // conn 1: vertical edge at x=110 slicing straight through conn 0's `h-pill`!
                {
                    "type": "edge",
                    "from": { "anchor": "vt", "side": "bottom" },
                    "to": { "anchor": "vb", "side": "top" },
                    "stroke": { "weight": 1.0, "color": "ink" }
                },
                // conn 2: same-row perpendicular elbow piercing `p2`
                {
                    "type": "edge",
                    "from": { "anchor": "p1", "side": "right" },
                    "to": { "anchor": "p2", "side": "top" },
                    "route": { "type": "elbow" },
                    "stroke": { "weight": 1.0, "color": "ink" }
                },
                // conn 3: reversed opposite edge piercing both `r1` and `r2`
                {
                    "type": "edge",
                    "from": { "anchor": "r2", "side": "right" },
                    "to": { "anchor": "r1", "side": "left" },
                    "stroke": { "weight": 1.0, "color": "ink" }
                },
                // conn 4: outward corridor self-loop on `loop-ok` -> clean!
                {
                    "type": "edge",
                    "from": { "anchor": "loop-ok", "side": "top", "at": 0.25 },
                    "to": { "anchor": "loop-ok", "side": "top", "at": 0.75 },
                    "route": { "type": "corridor", "clearance": 14.0 },
                    "stroke": { "weight": 1.0, "color": "ink" }
                },
                // conn 5: horizontal bus (gap 60pt, ratio=0.5 -> drop 30pt) with 44pt pill spilling onto `bt`
                {
                    "type": "bus",
                    "from": { "anchor": "bh", "side": "right" },
                    "branches": [{
                        "to": { "anchor": "bt", "side": "left" },
                        "labels": [{
                            "at": 0.5,
                            "node": {
                                "type": "box",
                                "label": "wide-pill",
                                "width": 44.0,
                                "height": 14.0,
                                "fill": { "type": "solid", "color": "border" }
                            }
                        }]
                    }],
                    "bend": { "type": "ratio", "value": 0.5 },
                    "stroke": { "weight": 1.0, "color": "ink" }
                }
            ]
        }),
    );

    let (_, out) = layout_value(&doc, &fonts);
    assert_eq!(
        out.diagnostics.len(),
        4,
        "expected 4 warnings (conn 1 sibling pill, conn 2 p2, conn 3 r1+r2, conn 5 wide-pill; zero on conn 0 / conn 4), got: {:?}",
        out.diagnostics
    );

    let msg_for = |path: &str| {
        out.diagnostics
            .iter()
            .find(|d| d.ast_path.as_deref() == Some(path))
            .unwrap_or_else(|| panic!("missing diagnostic at {path} in {:?}", out.diagnostics))
            .message
            .as_str()
    };
    assert_eq!(
        msg_for("pages[0].root.connectors[1]"),
        r#"connector edge (vt -> vb) intersects 1 obstacle [conn 0 label 0 ("h-pill")]"#
    );
    assert_eq!(
        msg_for("pages[0].root.connectors[2]"),
        r#"connector edge (p1 -> p2) intersects 1 obstacle [anchor "p2"]"#
    );
    assert_eq!(
        msg_for("pages[0].root.connectors[3]"),
        r#"connector edge (r2 -> r1) intersects 2 obstacles [anchor "r1", anchor "r2"]"#
    );
    assert_eq!(
        msg_for("pages[0].root.connectors[5].branches[0].labels[0].node"),
        r#"connector label (conn 5 branch 0 label 0 ("wide-pill")) overlaps 1 obstacle [anchor "bt"]"#
    );
}

#[test]
fn diagram_corridor_collision_clearance_hint_all_sides_and_leg_blockers() {
    let fonts = default_latin_fonts();

    // 600x400 diagram exercising:
    // - conn 0 (Top): `t-a` (x=20..60, y=140..170) -> `t-b` (x=220..260, y=140..170), clearance 20 (lane y=120).
    //   Hits `t-mid1` (x=90..130, y=90..130 => needs 50pt) and `t-mid2` (x=150..190, y=79.75..130 => needs 60.25 -> 60.3pt).
    // - conn 1 (Bottom): `b-a` (x=20..60, y=220..250) -> `b-b` (x=220..260, y=220..250), clearance 20 (lane y=270).
    //   Hits `b-mid` (x=110..170, y=260..305 => bottom=305, base=250 => needs 55pt).
    // - conn 2 (Left): `l-a` (x=420..450, y=20..50) -> `l-b` (x=420..450, y=170..200), clearance 20 (lane x=400).
    //   Hits `l-mid` (x=370..410, y=80..140 => left=370, base=420 => needs 50pt).
    // - conn 3 (Right): `r-a` (x=490..520, y=20..50) -> `r-b` (x=490..520, y=170..200), clearance 20 (lane x=540).
    //   Hits `r-mid` (x=530..575, y=80..140 => right=575, base=520 => needs 55pt).
    // - conn 4 (Top, leg-blocked): `leg-a` (x=300..340, y=340..370) -> `leg-b` (x=460..500, y=340..370), clearance 50 (lane y=290).
    //   `leg-cap` (x=295..345, y=300..325) blocks the vertical leg above `leg-a` (not the lane) -> NO clearance hint!
    let doc = single_page_diagram_doc(
        (600.0, 400.0),
        json!({
            "type": "diagram",
            "child": {
                "type": "box",
                "width": 600.0,
                "height": 400.0,
                "child": {
                    "type": "layer",
                    "children": [
                        placed_layer_item(20.0, 140.0, painted_anchor_box("t-a", 40.0, 30.0)),
                        placed_layer_item(220.0, 140.0, painted_anchor_box("t-b", 40.0, 30.0)),
                        placed_layer_item(90.0, 90.0, painted_anchor_box("t-mid1", 40.0, 40.0)),
                        placed_layer_item(150.0, 79.75, painted_anchor_box("t-mid2", 40.0, 50.25)),
                        placed_layer_item(20.0, 220.0, painted_anchor_box("b-a", 40.0, 30.0)),
                        placed_layer_item(220.0, 220.0, painted_anchor_box("b-b", 40.0, 30.0)),
                        placed_layer_item(110.0, 260.0, painted_anchor_box("b-mid", 60.0, 45.0)),
                        placed_layer_item(420.0, 20.0, painted_anchor_box("l-a", 30.0, 30.0)),
                        placed_layer_item(420.0, 170.0, painted_anchor_box("l-b", 30.0, 30.0)),
                        placed_layer_item(370.0, 80.0, painted_anchor_box("l-mid", 40.0, 60.0)),
                        placed_layer_item(490.0, 20.0, painted_anchor_box("r-a", 30.0, 30.0)),
                        placed_layer_item(490.0, 170.0, painted_anchor_box("r-b", 30.0, 30.0)),
                        placed_layer_item(530.0, 80.0, painted_anchor_box("r-mid", 45.0, 60.0)),
                        placed_layer_item(300.0, 340.0, painted_anchor_box("leg-a", 40.0, 30.0)),
                        placed_layer_item(460.0, 340.0, painted_anchor_box("leg-b", 40.0, 30.0)),
                        placed_layer_item(295.0, 300.0, painted_anchor_box("leg-cap", 50.0, 25.0))
                    ]
                }
            },
            "connectors": [
                {
                    "type": "edge",
                    "from": { "anchor": "t-a", "side": "top" },
                    "to": { "anchor": "t-b", "side": "top" },
                    "route": { "type": "corridor", "clearance": 20.0 },
                    "stroke": { "weight": 1.0, "color": "ink" }
                },
                {
                    "type": "edge",
                    "from": { "anchor": "b-a", "side": "bottom" },
                    "to": { "anchor": "b-b", "side": "bottom" },
                    "route": { "type": "corridor", "clearance": 20.0 },
                    "stroke": { "weight": 1.0, "color": "ink" }
                },
                {
                    "type": "edge",
                    "from": { "anchor": "l-a", "side": "left" },
                    "to": { "anchor": "l-b", "side": "left" },
                    "route": { "type": "corridor", "clearance": 20.0 },
                    "stroke": { "weight": 1.0, "color": "ink" }
                },
                {
                    "type": "edge",
                    "from": { "anchor": "r-a", "side": "right" },
                    "to": { "anchor": "r-b", "side": "right" },
                    "route": { "type": "corridor", "clearance": 20.0 },
                    "stroke": { "weight": 1.0, "color": "ink" }
                },
                {
                    "type": "edge",
                    "from": { "anchor": "leg-a", "side": "top" },
                    "to": { "anchor": "leg-b", "side": "top" },
                    "route": { "type": "corridor", "clearance": 50.0 },
                    "stroke": { "weight": 1.0, "color": "ink" }
                }
            ]
        }),
    );

    let (_, out) = layout_value(&doc, &fonts);
    let msg_for = |path: &str| {
        out.diagnostics
            .iter()
            .find(|d| d.ast_path.as_deref() == Some(path))
            .unwrap_or_else(|| panic!("missing diagnostic at {path} in {:?}", out.diagnostics))
            .message
            .as_str()
    };

    assert_eq!(
        msg_for("pages[0].root.connectors[0]"),
        r#"connector edge (t-a -> t-b) intersects 2 obstacles [anchor "t-mid1", anchor "t-mid2"]; increase corridor clearance above 60.3pt to clear"#
    );
    assert_eq!(
        msg_for("pages[0].root.connectors[1]"),
        r#"connector edge (b-a -> b-b) intersects 1 obstacle [anchor "b-mid"]; increase corridor clearance above 55pt to clear"#
    );
    assert_eq!(
        msg_for("pages[0].root.connectors[2]"),
        r#"connector edge (l-a -> l-b) intersects 1 obstacle [anchor "l-mid"]; increase corridor clearance above 50pt to clear"#
    );
    assert_eq!(
        msg_for("pages[0].root.connectors[3]"),
        r#"connector edge (r-a -> r-b) intersects 1 obstacle [anchor "r-mid"]; increase corridor clearance above 55pt to clear"#
    );
    assert_eq!(
        msg_for("pages[0].root.connectors[4]"),
        r#"connector edge (leg-a -> leg-b) intersects 1 obstacle [anchor "leg-cap"]"#
    );

    // Applying the hinted clearances clears all 4 lane-colliding corridors (leaving only conn 4 leg blocker).
    let mut cleared_doc = doc;
    let conns = cleared_doc["pages"][0]["root"]["connectors"]
        .as_array_mut()
        .unwrap();
    conns[0]["route"]["clearance"] = json!(60.3);
    conns[1]["route"]["clearance"] = json!(55.0);
    conns[2]["route"]["clearance"] = json!(50.0);
    conns[3]["route"]["clearance"] = json!(55.0);
    let (_, cleared_out) = layout_value(&cleared_doc, &fonts);
    assert_eq!(
        cleared_out.diagnostics.len(),
        1,
        "applying hinted corridor clearances must clear conn 0..=3, got: {:?}",
        cleared_out.diagnostics
    );
    assert_eq!(
        cleared_out.diagnostics[0].ast_path.as_deref(),
        Some("pages[0].root.connectors[4]")
    );
}

mod charts;
