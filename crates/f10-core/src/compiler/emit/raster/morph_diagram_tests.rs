//! Falsifiable unit and pixel-level raster tests for Increment 5 Part B
//! (semantic diagram morphing: `MorphTopology` diagram-scoped pairing, 3-stage
//! `MorphActorMode::Diagram` scheduling, `Edge` polyline & `Bus` unit morphing,
//! and `ValidatedDiagramOverrides` continuity), covering Scenarios 5–9.

use f10_fonts::DEFAULT_LATIN_FONTS;
use serde_json::{Value, json};

use super::{Pt2, align_open_polylines, match_diagram_connectors};
use crate::compile;
use crate::compiler::bind::BoundNode;
use crate::compiler::emit::frame::{
    FrameState, FrameTarget, MorphPair, StrokeReveal, TargetOverride, Transform2D, TransitionKind,
    TransitionSpec, ValidatedMorphOverrides, validate_frame_state, validate_morph_overrides,
};
use crate::compiler::emit::raster::morph::{
    MorphActorMode, MorphPairOrigin, MorphTopology, resolve_morph_frame_for_test,
};
use crate::compiler::emit::{RasterFrame, RasterOptions, RasterSize};
use crate::compiler::inspect::PageSelector;
use crate::compiler::layout::{LaidOutConnector, LaidOutNodeKind};
use crate::fonts::FontSet;
use crate::images::ImageAssets;

fn latin_fonts() -> FontSet {
    let mut fonts = FontSet::new();
    for bundled in DEFAULT_LATIN_FONTS {
        fonts.register(bundled.bytes).unwrap();
    }
    fonts
}

fn diagram_themes() -> Value {
    json!({
        "light": {
            "colors": {
                "bg": "#ffffff",
                "surface": "#f3f4f6",
                "ink": "#111827",
                "muted": "#6b7280",
                "accent": "#2563eb",
                "border": "#e5e7eb"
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
                "label": {
                    "fontRole": "sans",
                    "size": 9.0,
                    "weight": 600,
                    "leading": 11.0,
                    "color": "ink"
                }
            },
            "tableStyles": {}
        }
    })
}

fn two_page_doc(w: f32, h: f32, root_a: Value, root_b: Value) -> Value {
    json!({
        "defaultPageSize": { "width": w, "height": h },
        "themes": diagram_themes(),
        "defaultTheme": "light",
        "pages": [
            {
                "type": "page",
                "id": "p1",
                "fill": { "type": "solid", "color": "#ffffff" },
                "root": root_a
            },
            {
                "type": "page",
                "id": "p2",
                "fill": { "type": "solid", "color": "#ffffff" },
                "root": root_b
            }
        ]
    })
}

fn page_id(id: &str) -> PageSelector {
    PageSelector::Id(id.to_owned())
}

fn pixel_at(frame: &RasterFrame, x: u32, y: u32) -> [u8; 4] {
    let idx = ((y * frame.width() + x) * 4) as usize;
    let p = frame.pixels();
    [p[idx], p[idx + 1], p[idx + 2], p[idx + 3]]
}

fn assert_all_opaque(frame: &RasterFrame) {
    assert!(
        frame
            .pixels()
            .as_chunks::<4>()
            .0
            .iter()
            .all(|px| px[3] == 255),
        "all pixels in RasterFrame must have alpha == 255"
    );
}

fn count_pixels_in_rect(
    frame: &RasterFrame,
    x0: u32,
    y0: u32,
    x1: u32,
    y1: u32,
    pred: impl Fn([u8; 4]) -> bool,
) -> usize {
    let mut count = 0_usize;
    let max_x = x1.min(frame.width());
    let max_y = y1.min(frame.height());
    for y in y0.min(max_y)..max_y {
        for x in x0.min(max_x)..max_x {
            if pred(pixel_at(frame, x, y)) {
                count += 1;
            }
        }
    }
    count
}

fn placed_box(
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    color: &str,
    id: Option<&str>,
    anchor: Option<&str>,
) -> Value {
    let mut node = json!({
        "type": "box",
        "width": w,
        "height": h,
        "fill": { "type": "solid", "color": color }
    });
    if let Some(id_val) = id {
        node["id"] = json!(id_val);
    }
    if let Some(anc_val) = anchor {
        node["anchor"] = json!(anc_val);
    }
    json!({
        "inset": { "top": y, "right": 0.0, "bottom": 0.0, "left": x },
        "node": node
    })
}

fn pill_label(text: &str, bg: &str, id: Option<&str>) -> Value {
    let mut node = json!({
        "type": "box",
        "width": 36.0,
        "height": 18.0,
        "fill": { "type": "solid", "color": bg },
        "align": "center",
        "valign": "center",
        "child": {
            "type": "text",
            "textStyle": "label",
            "runs": [{ "type": "text", "text": text }]
        }
    });
    if let Some(id_val) = id {
        node["id"] = json!(id_val);
    }
    node
}

// ============================================================================
// Scenario 5: MorphTopology diagram-scoped pairing, NodeSpec.id > anchor
//             precedence, lexical nested scope isolation, and fallback gating
// ============================================================================

#[test]
fn scenario5_topology_precedence_nested_scope_isolation_and_fallback_gating() {
    let fonts = latin_fonts();
    let images = ImageAssets::new();

    // Build a 3-page document:
    // - Page 0 (360x240) & Page 1 (360x240):
    //   - Outer `diagram(id: "d")` with:
    //     (a) anchor-only box `anchor: "only"`
    //     (b) dual-tagged `id: "dual", anchor: "dual"`
    //     (c) diverging `id: "x"`: on Page 0 has `anchor: "a"` (with another box `anchor: "b"`);
    //         on Page 1 `id: "x"` has `anchor: "b"` (with another box `anchor: "a"`)!
    //     (d) unique `Edge(only -> dual)` with connector label + unique `Bus(only -> [dual])` with trunk & branch labels
    //     (e) nested `diagram(id: "inner")` reusing anchor name `"a"` inside its own lexical scope!
    //     (h) ExplicitId wrapper `stack(id: "wrap")` holding only anchored box `"wrapped-anc"`
    // - Page 2 (480x240, differing size): same `diagram(id: "d")` with `anchor: "only"`
    let page0 = json!({
        "type": "page",
        "id": "p0",
        "fill": { "type": "solid", "color": "#ffffff" },
        "root": {
            "type": "diagram",
            "id": "d",
            "child": {
                "type": "layer",
                "children": [
                    placed_box(10.0, 10.0, 40.0, 30.0, "#ff0000", None, Some("only")),
                    placed_box(120.0, 10.0, 40.0, 30.0, "#00ff00", Some("dual"), Some("dual")),
                    // Diverging id: "x" is on anchor "a" on page 0; separate box has anchor "b".
                    placed_box(10.0, 80.0, 40.0, 30.0, "#0000ff", Some("x"), Some("a")),
                    placed_box(120.0, 80.0, 40.0, 30.0, "#f59e0b", None, Some("b")),
                    // ExplicitId layout wrapper containing anchored box.
                    {
                        "inset": { "top": 140.0, "right": 0.0, "bottom": 0.0, "left": 10.0 },
                        "node": {
                            "type": "stack",
                            "id": "wrap",
                            "children": [{
                                "node": {
                                    "type": "box",
                                    "anchor": "wrapped-anc",
                                    "width": 40.0,
                                    "height": 20.0,
                                    "fill": { "type": "solid", "color": "#9333ea" }
                                }
                            }]
                        }
                    },
                    // Nested diagram reusing anchor name `"a"` inside its own lexical scope!
                    {
                        "inset": { "top": 140.0, "right": 0.0, "bottom": 0.0, "left": 200.0 },
                        "node": {
                            "type": "diagram",
                            "id": "inner",
                            "child": {
                                "type": "box",
                                "width": 120.0,
                                "height": 70.0,
                                "child": {
                                    "type": "layer",
                                    "children": [
                                        placed_box(4.0, 4.0, 30.0, 20.0, "#14b8a6", None, Some("a")),
                                        placed_box(70.0, 4.0, 30.0, 20.0, "#ec4899", None, Some("in2"))
                                    ]
                                }
                            },
                            "connectors": [{
                                "type": "edge",
                                "from": { "anchor": "a", "side": "right" },
                                "to": { "anchor": "in2", "side": "left" },
                                "stroke": { "weight": 2.0, "color": "#111827" }
                            }]
                        }
                    }
                ]
            },
            "connectors": [
                {
                    "type": "edge",
                    "from": { "anchor": "only", "side": "right" },
                    "to": { "anchor": "dual", "side": "left" },
                    "stroke": { "weight": 2.0, "color": "#2563eb" },
                    "labels": [{
                        "node": pill_label("E1", "#fde047", None)
                    }]
                },
                {
                    "type": "bus",
                    "from": { "anchor": "only", "side": "bottom" },
                    "branches": [{
                        "to": { "anchor": "dual", "side": "top" },
                        "labels": [{
                            "node": pill_label("B1", "#bbf7d0", None)
                        }]
                    }],
                    "stroke": { "weight": 2.0, "color": "#16a34a" },
                    "labels": [{
                        "node": pill_label("T1", "#fed7aa", None)
                    }]
                }
            ]
        }
    });

    let page1 = json!({
        "type": "page",
        "id": "p1",
        "fill": { "type": "solid", "color": "#ffffff" },
        "root": {
            "type": "diagram",
            "id": "d",
            "child": {
                "type": "layer",
                "children": [
                    placed_box(40.0, 10.0, 40.0, 30.0, "#ff0000", None, Some("only")),
                    placed_box(200.0, 10.0, 40.0, 30.0, "#00ff00", Some("dual"), Some("dual")),
                    // Diverging id: "x" moved to anchor "b" on page 1; separate box has anchor "a"!
                    placed_box(200.0, 80.0, 40.0, 30.0, "#0000ff", Some("x"), Some("b")),
                    placed_box(40.0, 80.0, 40.0, 30.0, "#f59e0b", None, Some("a")),
                    {
                        "inset": { "top": 140.0, "right": 0.0, "bottom": 0.0, "left": 50.0 },
                        "node": {
                            "type": "stack",
                            "id": "wrap",
                            "children": [{
                                "node": {
                                    "type": "box",
                                    "anchor": "wrapped-anc",
                                    "width": 40.0,
                                    "height": 20.0,
                                    "fill": { "type": "solid", "color": "#9333ea" }
                                }
                            }]
                        }
                    },
                    {
                        "inset": { "top": 140.0, "right": 0.0, "bottom": 0.0, "left": 210.0 },
                        "node": {
                            "type": "diagram",
                            "id": "inner",
                            "child": {
                                "type": "box",
                                "width": 120.0,
                                "height": 70.0,
                                "child": {
                                    "type": "layer",
                                    "children": [
                                        placed_box(14.0, 20.0, 30.0, 20.0, "#14b8a6", None, Some("a")),
                                        placed_box(80.0, 20.0, 30.0, 20.0, "#ec4899", None, Some("in2"))
                                    ]
                                }
                            },
                            "connectors": [{
                                "type": "edge",
                                "from": { "anchor": "a", "side": "right" },
                                "to": { "anchor": "in2", "side": "left" },
                                "stroke": { "weight": 2.0, "color": "#111827" }
                            }]
                        }
                    }
                ]
            },
            "connectors": [
                {
                    "type": "edge",
                    "from": { "anchor": "only", "side": "right" },
                    "to": { "anchor": "dual", "side": "left" },
                    "stroke": { "weight": 2.0, "color": "#2563eb" },
                    "labels": [{
                        "node": pill_label("E1", "#fde047", None)
                    }]
                },
                {
                    "type": "bus",
                    "from": { "anchor": "only", "side": "bottom" },
                    "branches": [{
                        "to": { "anchor": "dual", "side": "top" },
                        "labels": [{
                            "node": pill_label("B1", "#bbf7d0", None)
                        }]
                    }],
                    "stroke": { "weight": 2.0, "color": "#16a34a" },
                    "labels": [{
                        "node": pill_label("T1", "#fed7aa", None)
                    }]
                }
            ]
        }
    });

    let page2_diff_size = json!({
        "type": "page",
        "id": "p2",
        "size": { "width": 480.0, "height": 240.0 },
        "fill": { "type": "solid", "color": "#ffffff" },
        "root": {
            "type": "diagram",
            "id": "d",
            "child": {
                "type": "layer",
                "children": [
                    placed_box(10.0, 10.0, 40.0, 30.0, "#ff0000", None, Some("only"))
                ]
            },
            "connectors": []
        }
    });

    let spec = json!({
        "defaultPageSize": { "width": 360.0, "height": 240.0 },
        "themes": diagram_themes(),
        "defaultTheme": "light",
        "pages": [page0, page1, page2_diff_size]
    });
    let compiled = compile(&spec.to_string(), &fonts, &images).unwrap();
    assert!(!compiled.has_errors(), "{:?}", compiled.diagnostics());
    let doc = compiled.doc();
    let layout = compiled.layout();

    let topo = MorphTopology::build(doc, 0, 1, &ValidatedMorphOverrides::default());

    // Strict 1:1 bijection: zero duplicate from_node or to_node!
    assert_eq!(topo.pairs.len(), topo.from_matched.len());
    assert_eq!(topo.pairs.len(), topo.to_matched.len());

    let d_a = *doc.pages[0].node_by_element_id.get("d").unwrap();
    let d_b = *doc.pages[1].node_by_element_id.get("d").unwrap();
    let inner_a = *doc.pages[0].node_by_element_id.get("inner").unwrap();
    let inner_b = *doc.pages[1].node_by_element_id.get("inner").unwrap();
    let x_a = *doc.pages[0].node_by_element_id.get("x").unwrap();
    let x_b = *doc.pages[1].node_by_element_id.get("x").unwrap();
    let dual_a = *doc.pages[0].node_by_element_id.get("dual").unwrap();
    let dual_b = *doc.pages[1].node_by_element_id.get("dual").unwrap();
    let wrap_b = *doc.pages[1].node_by_element_id.get("wrap").unwrap();

    let BoundNode::Diagram(bd_a) = &doc.node(d_a).unwrap().kind else {
        panic!("expected diagram");
    };
    let BoundNode::Diagram(bd_b) = &doc.node(d_b).unwrap().kind else {
        panic!("expected diagram");
    };
    let BoundNode::Diagram(bin_a) = &doc.node(inner_a).unwrap().kind else {
        panic!("expected nested diagram");
    };
    let BoundNode::Diagram(bin_b) = &doc.node(inner_b).unwrap().kind else {
        panic!("expected nested diagram");
    };

    let only_a = *bd_a.anchors.get("only").unwrap();
    let only_b = *bd_b.anchors.get("only").unwrap();
    let outer_b_on_p0 = *bd_a.anchors.get("b").unwrap();
    let outer_a_on_p1 = *bd_b.anchors.get("a").unwrap();
    let inner_anc_a0 = *bin_a.anchors.get("a").unwrap();
    let inner_anc_a1 = *bin_b.anchors.get("a").unwrap();

    // (a) anchor-only box paired via DiagramScoped under outer diagram.
    assert!(topo.pairs.iter().any(|p| p.from_node == only_a
        && p.to_node == only_b
        && p.origin
            == MorphPairOrigin::DiagramScoped {
                from_diagram: d_a,
                to_diagram: d_b
            }));
    // (b) dual-tagged `dual` paired ONCE as ExplicitId.
    assert_eq!(
        topo.pairs
            .iter()
            .filter(|p| p.from_node == dual_a || p.to_node == dual_b)
            .count(),
        1
    );
    assert!(topo.pairs.iter().any(|p| p.from_node == dual_a
        && p.to_node == dual_b
        && p.origin == MorphPairOrigin::ExplicitId));
    // (c) diverging `id: "x"` paired strictly as ExplicitId; neither `"b"` on p0 nor `"a"` on p1
    //     is paired!
    assert!(topo.pairs.iter().any(|p| p.from_node == x_a
        && p.to_node == x_b
        && p.origin == MorphPairOrigin::ExplicitId));
    assert!(!topo.from_matched.contains(&outer_b_on_p0));
    assert!(!topo.to_matched.contains(&outer_a_on_p1));
    // (d) Edge label, Bus trunk label, and Bus branch label paired as DiagramScoped!
    let LaidOutNodeKind::Diagram(ld_a) = &layout.node(d_a).unwrap().kind else {
        panic!("expected laid out diagram");
    };
    let LaidOutNodeKind::Diagram(ld_b) = &layout.node(d_b).unwrap().kind else {
        panic!("expected laid out diagram");
    };
    let (
        LaidOutConnector::Edge {
            label_nodes: e_la, ..
        },
        LaidOutConnector::Edge {
            label_nodes: e_lb, ..
        },
    ) = (&ld_a.connectors[0], &ld_b.connectors[0])
    else {
        panic!("expected edge");
    };
    assert!(topo.pairs.iter().any(|p| p.from_node == e_la[0]
        && p.to_node == e_lb[0]
        && p.origin
            == MorphPairOrigin::DiagramScoped {
                from_diagram: d_a,
                to_diagram: d_b
            }));
    let (
        LaidOutConnector::Bus {
            trunk_label_nodes: b_ta,
            branch_label_nodes: b_ba,
            ..
        },
        LaidOutConnector::Bus {
            trunk_label_nodes: b_tb,
            branch_label_nodes: b_bb,
            ..
        },
    ) = (&ld_a.connectors[1], &ld_b.connectors[1])
    else {
        panic!("expected bus");
    };
    assert!(topo.pairs.iter().any(|p| p.from_node == b_ta[0]
        && p.to_node == b_tb[0]
        && p.origin
            == MorphPairOrigin::DiagramScoped {
                from_diagram: d_a,
                to_diagram: d_b
            }));
    assert!(topo.pairs.iter().any(|p| p.from_node == b_ba[0][0]
        && p.to_node == b_bb[0][0]
        && p.origin
            == MorphPairOrigin::DiagramScoped {
                from_diagram: d_a,
                to_diagram: d_b
            }));
    // (e) Nested diagram's `"a"` pairs strictly within `inner`, NEVER crossing outer scope!
    assert!(topo.pairs.iter().any(|p| p.from_node == inner_anc_a0
        && p.to_node == inner_anc_a1
        && p.origin
            == MorphPairOrigin::DiagramScoped {
                from_diagram: inner_a,
                to_diagram: inner_b
            }));

    // Resting resolve_morph_frame: outer & inner Diagrams are `MorphActorMode::Diagram`,
    // `only` is `VectorBox`, and `wrap` elides (`ElidedWrapper`) because its anchored child is active!
    let resolved = resolve_morph_frame_for_test(doc, layout, &topo, 0, 1, None, None).unwrap();
    assert_eq!(
        resolved.actors_by_to_node.get(&d_b).unwrap().mode,
        MorphActorMode::Diagram
    );
    assert_eq!(
        resolved.actors_by_to_node.get(&inner_b).unwrap().mode,
        MorphActorMode::Diagram
    );
    assert_eq!(
        resolved.actors_by_to_node.get(&only_b).unwrap().mode,
        MorphActorMode::VectorBox
    );
    assert_eq!(
        resolved.actors_by_to_node.get(&wrap_b).unwrap().mode,
        MorphActorMode::ElidedWrapper
    );

    // (f) Differing-size pages synthesize ZERO DiagramScoped pairs and classify Diagram as ViewTransition.
    let topo_diff = MorphTopology::build(doc, 0, 2, &ValidatedMorphOverrides::default());
    assert!(
        topo_diff
            .pairs
            .iter()
            .all(|p| p.origin == MorphPairOrigin::ExplicitId),
        "differing-size pages must not synthesize DiagramScoped pairs"
    );
    let d_p2 = *doc.pages[2].node_by_element_id.get("d").unwrap();
    let res_diff = resolve_morph_frame_for_test(doc, layout, &topo_diff, 0, 2, None, None).unwrap();
    assert_eq!(
        res_diff.actors_by_to_node.get(&d_p2).unwrap().mode,
        MorphActorMode::ViewTransition
    );

    // (g) Non-unit Transform2D scale on outer Diagram forces ViewTransition AND deactivates ALL
    //     DiagramScoped pairs (including nested diagram whose inherited scale is also non-unit)!
    let scaled_state = FrameState {
        overrides: vec![TargetOverride {
            target: FrameTarget::Node { id: "d".to_owned() },
            opacity: None,
            transform: Some(Transform2D {
                scale_x: 1.25,
                ..Default::default()
            }),
            wipe: None,
            stroke_reveal: None,
        }],
        ..Default::default()
    };
    let vf = validate_frame_state(doc, 0, (360.0, 240.0), &scaled_state).unwrap();
    let res_scaled =
        resolve_morph_frame_for_test(doc, layout, &topo, 0, 1, Some(&vf), None).unwrap();
    assert_eq!(
        res_scaled.actors_by_to_node.get(&d_b).unwrap().mode,
        MorphActorMode::ViewTransition
    );
    assert_eq!(
        res_scaled.actors_by_to_node.get(&inner_b).unwrap().mode,
        MorphActorMode::ViewTransition
    );
    assert!(
        !res_scaled.actors_by_to_node.contains_key(&only_b),
        "DiagramScoped anchor box must be deactivated when owning Diagram falls back to ViewTransition"
    );
    assert!(!res_scaled.active_excluded_to.contains(&only_b));
    assert!(!res_scaled.actors_by_to_node.contains_key(&e_lb[0]));
    assert!(!res_scaled.actors_by_to_node.contains_key(&inner_anc_a1));
}

// ============================================================================
// Scenario 6: 3-stage MorphActorMode::Diagram z-order, opacity, clipping,
//             reparenting, and same-page zero-blink parity
// ============================================================================

#[test]
fn scenario6_three_stage_z_order_opacity_clip_reparent_and_same_page_parity() {
    let fonts = latin_fonts();
    let images = ImageAssets::new();

    // 1. Z-order, translated unmatched label pill, outer Layer foreground badge, reparented box,
    //    and fading Diagram (`opacity: 0.5 -> 1.0`, `translate_x: 0 -> 20`).
    //
    // Layout geometry (360x240):
    // - `src` (anchor "src", red `#ff0000`) at (20, 40, 40x40) on p1 -> (20, 40, 40x40) on p2
    // - `mid-box` (unmatched green `#16a34a` box at (100, 40, 60x40)) sitting right across the
    //   connector path `(60, 60) -> (200, 60)`!
    // - `dst` (anchor "dst", red `#ff0000`) at (200, 40, 40x40)
    // - Edge `(src -> dst)` in pure blue `#0000ff` weight 8pt crossing right over `mid-box` at y=60!
    // - Matched Edge label pill (`#fde047` bright yellow) placed at midpoint `(130, 60)` right on
    //   top of the blue connector!
    // - Unmatched exiting connector (orange) with an unmatched label pill (`#22d3ee` cyan) that
    //   gets translated +60pt downward via `FrameTarget::DiagramConnectorLabel`!
    // - Outer Layer foreground badge (`#9333ea` purple) at (120, 50, 20x20) covering part of the
    //   matched yellow label pill!
    // - `rep` (ExplicitId `#00ff00` bright green 24x24) inside Diagram on p1 at (20, 150) and
    //   reparented OUTSIDE the Diagram on p2 at (220, 150)!
    let page_a = json!({
        "type": "layer",
        "children": [
            {
                "node": {
                    "type": "diagram",
                    "id": "d",
                    "child": {
                        "type": "layer",
                        "children": [
                            placed_box(20.0, 40.0, 40.0, 40.0, "#ff0000", None, Some("src")),
                            placed_box(100.0, 40.0, 60.0, 40.0, "#16a34a", None, None),
                            placed_box(200.0, 40.0, 40.0, 40.0, "#ff0000", None, Some("dst")),
                            placed_box(20.0, 200.0, 24.0, 24.0, "#00ff00", Some("rep"), None),
                            placed_box(260.0, 120.0, 20.0, 20.0, "#94a3b8", None, Some("exit-end"))
                        ]
                    },
                    "connectors": [
                        {
                            "type": "edge",
                            "from": { "anchor": "src", "side": "right" },
                            "to": { "anchor": "dst", "side": "left" },
                            "stroke": { "weight": 8.0, "color": "#0000ff" },
                            "labels": [{
                                "at": 0.5,
                                "node": pill_label("M", "#fde047", None)
                            }]
                        },
                        {
                            "type": "edge",
                            "from": { "anchor": "dst", "side": "bottom" },
                            "to": { "anchor": "exit-end", "side": "left" },
                            "stroke": { "weight": 4.0, "color": "#f97316" },
                            "labels": [{
                                "at": 0.5,
                                "node": pill_label("U", "#22d3ee", None)
                            }]
                        }
                    ]
                }
            },
            // Outer Layer foreground badge strictly AFTER `diagram`!
            placed_box(122.0, 52.0, 16.0, 16.0, "#9333ea", None, None)
        ]
    });

    let page_b = json!({
        "type": "layer",
        "children": [
            {
                "node": {
                    "type": "diagram",
                    "id": "d",
                    "child": {
                        "type": "layer",
                        "children": [
                            placed_box(20.0, 40.0, 40.0, 40.0, "#ff0000", None, Some("src")),
                            placed_box(100.0, 40.0, 60.0, 40.0, "#16a34a", None, None),
                            placed_box(200.0, 40.0, 40.0, 40.0, "#ff0000", None, Some("dst"))
                        ]
                    },
                    "connectors": [
                        {
                            "type": "edge",
                            "from": { "anchor": "src", "side": "right" },
                            "to": { "anchor": "dst", "side": "left" },
                            "stroke": { "weight": 8.0, "color": "#0000ff" },
                            "labels": [{
                                "at": 0.5,
                                "node": pill_label("M", "#fde047", None)
                            }]
                        }
                    ]
                }
            },
            // Reparented box moved OUTSIDE Diagram on Page B!
            placed_box(220.0, 200.0, 24.0, 24.0, "#00ff00", Some("rep"), None),
            // Outer Layer foreground badge strictly AFTER `diagram`!
            placed_box(122.0, 52.0, 16.0, 16.0, "#9333ea", None, None)
        ]
    });

    let doc = two_page_doc(360.0, 240.0, page_a, page_b);
    let comp = compile(&doc.to_string(), &fonts, &images).unwrap();
    assert!(!comp.has_errors(), "{:?}", comp.diagnostics());

    // Translate the unmatched cyan label pill +60pt down on from_state, fade Diagram 0.5 -> 1.0,
    // and translate Diagram `translate_x: 0 -> 20` on to_state!
    let from_state = FrameState {
        overrides: vec![
            TargetOverride {
                target: FrameTarget::Node { id: "d".to_owned() },
                opacity: Some(0.5),
                transform: None,
                wipe: None,
                stroke_reveal: None,
            },
            TargetOverride {
                target: FrameTarget::DiagramConnectorLabel {
                    id: "d".to_owned(),
                    connector_index: 1,
                    branch_index: None,
                    label_index: 0,
                },
                opacity: None,
                transform: Some(Transform2D {
                    translate_y: 60.0,
                    ..Default::default()
                }),
                wipe: None,
                stroke_reveal: None,
            },
        ],
        ..Default::default()
    };
    let to_state = FrameState {
        overrides: vec![TargetOverride {
            target: FrameTarget::Node { id: "d".to_owned() },
            opacity: None,
            transform: Some(Transform2D {
                translate_x: 20.0,
                ..Default::default()
            }),
            wipe: None,
            stroke_reveal: None,
        }],
        ..Default::default()
    };

    let mut sess = comp
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.0 },
        })
        .unwrap();
    let mid = sess
        .render_transition(
            &page_id("p1"),
            &page_id("p2"),
            &TransitionSpec {
                kind: TransitionKind::Morph {
                    exclude: Vec::new(),
                    pairs: Vec::new(),
                },
                progress: 0.5,
                from_state: Some(from_state.clone()),
                to_state: Some(to_state),
            },
        )
        .unwrap();
    assert_all_opaque(&mid);

    // Check 1: Zero opacity squaring AND pure `translate_x: 0 -> 20` (+10pt midpoint) on Diagram!
    // `src` is solid red `#ff0000` over white `#ffffff`, shifting x=20..60 -> 40..80 (mid 30..70),
    // with Diagram opacity `0.5 -> 1.0` -> `0.75` at p=0.5!
    // Expected: [255, 64, 64, 255] (±6). Squared opacity `0.75*0.75=0.5625` would give [255, 112, 112]!
    assert_eq!(
        pixel_at(&mid, 24, 60),
        [255, 255, 255, 255],
        "translated Diagram (`translate_x: 0->20`) must move `src` past x=24 to x=30..70"
    );
    let src_px = pixel_at(&mid, 65, 60);
    assert!(
        src_px[0] > 245
            && (i32::from(src_px[1]) - 64).abs() <= 6
            && (i32::from(src_px[2]) - 64).abs() <= 6,
        "fading+translating Diagram must shift `src` to (65,60) with opacity applied once (0.75 -> [255,64,64]), got {src_px:?}"
    );
    let dst_px = pixel_at(&mid, 245, 60);
    assert!(
        dst_px[0] > 245
            && (i32::from(dst_px[1]) - 64).abs() <= 6
            && (i32::from(dst_px[2]) - 64).abs() <= 6,
        "fading+translating Diagram must shift `dst` to (245,60) with opacity 0.75, got {dst_px:?}"
    );
    // Unmatched `mid-box` on Page B shifts +20pt to x=120..180: (170, 48) (past old x=160, above
    // y=60 connector) must show green tint from Page B's shifted unmatched child!
    let shifted_unmatched_b = pixel_at(&mid, 170, 48);
    assert!(
        shifted_unmatched_b[1] > shifted_unmatched_b[0].saturating_add(15)
            && shifted_unmatched_b[1] > shifted_unmatched_b[2].saturating_add(10),
        "Diagram `translate_x: 0->20` must shift Page B unmatched child `mid-box` to (170,48), got {shifted_unmatched_b:?}"
    );

    // Check 2: Connector (blue, shifted +10pt to x=70..210) paints strictly ABOVE unmatched
    // `mid-box` (green) at (105, 60) and extends past old x=200 at (205, 60)!
    let conn_over_box = pixel_at(&mid, 105, 60);
    assert!(
        conn_over_box[2] > 180 && conn_over_box[2] > conn_over_box[1].saturating_add(60),
        "Stage 2 connector (blue) must paint strictly above Stage 1 unmatched box (green) at (105,60), got {conn_over_box:?}"
    );
    let shifted_conn = pixel_at(&mid, 205, 60);
    assert!(
        shifted_conn[2] > 180 && shifted_conn[2] > shifted_conn[0].saturating_add(80),
        "Diagram `translate_x: 0->20` must shift Stage 2 connector to (205,60), got {shifted_conn:?}"
    );

    // Check 3: Matched label pill (yellow `#fde047`, shifted +10pt to x=122..158 at Diagram opacity
    // 0.75 over blue connector) paints strictly ABOVE blue connector at (152, 56) (past old x=148
    // and right of outer badge x=122..138): expected ~[201, 182, 114] (yellow-dominant, NOT blue)!
    let pill_over_conn = pixel_at(&mid, 152, 56);
    assert!(
        pill_over_conn[0] > 190
            && pill_over_conn[1] > 170
            && pill_over_conn[0] > pill_over_conn[2].saturating_add(70),
        "Stage 3 shifted label pill (yellow at 0.75 over blue) must paint strictly above Stage 2 connector at (152,56), got {pill_over_conn:?}"
    );

    // Check 4: Outer Layer unmatched foreground badge (purple `#9333ea` at x=122..138, y=52..68,
    // composited in page Foreground pass) paints strictly ABOVE Stage 3 shifted yellow label pill!
    let badge_over_pill = pixel_at(&mid, 130, 60);
    assert!(
        badge_over_pill[2] > 145
            && badge_over_pill[1] < 130
            && badge_over_pill[2] > pill_over_conn[2].saturating_add(25),
        "outer Layer foreground badge (purple) must paint strictly above Stage 3 label pill at (130,60), got {badge_over_pill:?} vs pill {pill_over_conn:?}"
    );

    // Check 5: Translated unmatched cyan label pill (`translate_y: +60`) is NOT clipped by
    // `with_opacity_layer`! Verify cyan tint (`px[2] > px[0] + 15 && px[1] > px[0] + 10`) around its
    // shifted Y position!
    let d_node_a = *comp.doc().pages[0].node_by_element_id.get("d").unwrap();
    let LaidOutNodeKind::Diagram(ld_a) = &comp.layout().node(d_node_a).unwrap().kind else {
        panic!("expected diagram");
    };
    let LaidOutConnector::Edge {
        label_nodes: u_lbls,
        ..
    } = &ld_a.connectors[1]
    else {
        panic!("expected edge 1");
    };
    let u_rect = comp.layout().node(u_lbls[0]).unwrap().rect;
    let shifted_ux = (u_rect.x().get() + 0.5 * u_rect.width().get()).round() as u32;
    let shifted_uy = (u_rect.y().get() + 0.5 * u_rect.height().get() + 60.0).round() as u32;
    let cyan_px = count_pixels_in_rect(
        &mid,
        shifted_ux.saturating_sub(14),
        shifted_uy.saturating_sub(6),
        shifted_ux + 15,
        shifted_uy + 7,
        |px| px[2] > px[0].saturating_add(12) && px[1] > px[0].saturating_add(10),
    );
    assert!(
        cyan_px >= 40,
        "translated unmatched connector label pill must not be clipped at ({shifted_ux},{shifted_uy}), got {cyan_px} cyan px"
    );

    // Check 6: Reparented box `rep` glides to midpoint x=120..144, y=200..224 with ZERO double-paint
    // at old (20..44) or new (220..244) resting locations!
    let rep_mid = pixel_at(&mid, 132, 212);
    assert!(
        rep_mid[1] > 230 && rep_mid[0] < 90 && rep_mid[2] < 90,
        "reparented box must glide cleanly to midpoint (132,212), got {rep_mid:?}"
    );
    let rep_old = pixel_at(&mid, 32, 212);
    let rep_new = pixel_at(&mid, 232, 212);
    assert_eq!(
        rep_old,
        [255, 255, 255, 255],
        "old reparented location must be clean white (zero double-paint)"
    );
    assert_eq!(
        rep_new,
        [255, 255, 255, 255],
        "new reparented location must be clean white (zero double-paint)"
    );

    // Check 7: `from_state` pure translation (`translate_x: 20 -> 0`) on Diagram `"d"` shifts
    // Page A's anchored boxes, connector, unmatched child, translated exiting label pill (+20 X,
    // +60 Y), and reparented box (`40 -> 220` => midpoint `130..154`)!
    let from_translated = FrameState {
        overrides: vec![
            TargetOverride {
                target: FrameTarget::Node { id: "d".to_owned() },
                opacity: Some(0.5),
                transform: Some(Transform2D {
                    translate_x: 20.0,
                    ..Default::default()
                }),
                wipe: None,
                stroke_reveal: None,
            },
            TargetOverride {
                target: FrameTarget::DiagramConnectorLabel {
                    id: "d".to_owned(),
                    connector_index: 1,
                    branch_index: None,
                    label_index: 0,
                },
                opacity: None,
                transform: Some(Transform2D {
                    translate_y: 60.0,
                    ..Default::default()
                }),
                wipe: None,
                stroke_reveal: None,
            },
        ],
        ..Default::default()
    };
    let mid_from_tr = sess
        .render_transition(
            &page_id("p1"),
            &page_id("p2"),
            &TransitionSpec {
                kind: TransitionKind::Morph {
                    exclude: Vec::new(),
                    pairs: Vec::new(),
                },
                progress: 0.5,
                from_state: Some(from_translated),
                to_state: None,
            },
        )
        .unwrap();
    assert_all_opaque(&mid_from_tr);
    let from_tr_src = pixel_at(&mid_from_tr, 65, 60);
    assert!(
        from_tr_src[0] > 245 && (i32::from(from_tr_src[1]) - 64).abs() <= 6,
        "from_state Diagram `translate_x: 20->0` must shift `src` to (65,60), got {from_tr_src:?}"
    );
    let from_tr_unmatched = pixel_at(&mid_from_tr, 170, 48);
    assert!(
        from_tr_unmatched[1] > from_tr_unmatched[0].saturating_add(8),
        "from_state Diagram `translate_x: 20->0` must shift Page A unmatched `mid-box` to (170,48), got {from_tr_unmatched:?}"
    );
    let from_tr_cyan = count_pixels_in_rect(
        &mid_from_tr,
        (shifted_ux + 20).saturating_sub(14),
        shifted_uy.saturating_sub(6),
        shifted_ux + 35,
        shifted_uy + 7,
        |px| px[2] > px[0].saturating_add(12) && px[1] > px[0].saturating_add(10),
    );
    assert!(
        from_tr_cyan >= 40,
        "from_state Diagram `translate_x: 20` + label `translate_y: +60` must compose cleanly at ({},{shifted_uy}), got {from_tr_cyan} cyan px",
        shifted_ux + 20
    );
    // Reparented `rep` starts at 20+20=40 on A (inside translated `d`) and ends at 220 on B
    // (outside `d`), so midpoint is 130..154: (148, 212) is green and (124, 212) is white!
    let rep_tr_mid = pixel_at(&mid_from_tr, 148, 212);
    assert!(
        rep_tr_mid[1] > 230 && rep_tr_mid[0] < 90 && rep_tr_mid[2] < 90,
        "reparented box must inherit from_state Diagram `translate_x: 20` to midpoint x=130..154, got {rep_tr_mid:?}"
    );
    assert_eq!(
        pixel_at(&mid_from_tr, 124, 212),
        [255, 255, 255, 255],
        "reparented box shifted midpoint x=130..154 must leave x=124 clean white"
    );

    // 2. Rounded `box(clip: true, radius: 24)` clipping boxes, connectors, and labels cleanly!
    let clipped_page = |dx: f32| {
        json!({
            "type": "layer",
            "children": [{
                "inset": { "top": 20.0, "right": 0.0, "bottom": 0.0, "left": 20.0 + dx },
                "node": {
                    "type": "box",
                    "id": "clipper",
                    "width": 160.0,
                    "height": 120.0,
                    "radius": 28.0,
                    "clip": true,
                    "child": {
                        "type": "diagram",
                        "id": "cd",
                        "child": {
                            "type": "layer",
                            "children": [
                                placed_box(0.0, 0.0, 50.0, 50.0, "#ff0000", None, Some("a")),
                                placed_box(110.0, 0.0, 50.0, 50.0, "#0000ff", None, Some("b"))
                            ]
                        },
                        "connectors": [{
                            "type": "edge",
                            "from": { "anchor": "a", "side": "right" },
                            "to": { "anchor": "b", "side": "left" },
                            "stroke": { "weight": 8.0, "color": "#16a34a" }
                        }]
                    }
                }
            }]
        })
    };
    let doc_clip = two_page_doc(260.0, 160.0, clipped_page(0.0), clipped_page(40.0));
    let comp_clip = compile(&doc_clip.to_string(), &fonts, &images).unwrap();
    assert!(!comp_clip.has_errors(), "{:?}", comp_clip.diagnostics());
    let mut sess_clip = comp_clip
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.0 },
        })
        .unwrap();
    let mid_clip = sess_clip
        .render_transition(
            &page_id("p1"),
            &page_id("p2"),
            &TransitionSpec {
                kind: TransitionKind::Morph {
                    exclude: Vec::new(),
                    pairs: Vec::new(),
                },
                progress: 0.5,
                from_state: None,
                to_state: None,
            },
        )
        .unwrap();
    // At p=0.5, clipper sits at x=40..200, y=20..140 with radius 28:
    // Top-left outer corner (42, 22) is OUTSIDE the r=28 rounded corner arc -> must be pure white!
    // Interior of anchor box "a" (60, 40) is INSIDE the rounded corner -> must be solid red!
    assert_eq!(
        pixel_at(&mid_clip, 42, 22),
        [255, 255, 255, 255],
        "rounded clip:true ancestor must clip anchored diagram box outside corner arc"
    );
    let inside_red = pixel_at(&mid_clip, 65, 45);
    assert!(
        inside_red[0] > 240 && inside_red[1] < 15 && inside_red[2] < 15,
        "inside rounded clip ancestor must paint solid red anchor box, got {inside_red:?}"
    );

    // 3. Same-page (`from_idx == to_idx`) static diagram content & duplicate connectors render
    //    with ZERO midpoint blink!
    let same_page_root = json!({
        "type": "diagram",
        "id": "sd",
        "child": {
            "type": "layer",
            "children": [
                placed_box(20.0, 40.0, 50.0, 40.0, "#ff0000", None, Some("a")),
                placed_box(160.0, 40.0, 50.0, 40.0, "#0000ff", None, Some("b")),
                placed_box(20.0, 110.0, 60.0, 30.0, "#16a34a", None, None)
            ]
        },
        "connectors": [
            {
                "type": "edge",
                "from": { "anchor": "a", "side": "right" },
                "to": { "anchor": "b", "side": "left" },
                "stroke": { "weight": 4.0, "color": "#111827" }
            },
            {
                "type": "edge",
                "from": { "anchor": "a", "side": "right" },
                "to": { "anchor": "b", "side": "left" },
                "route": { "type": "elbow", "bend": { "type": "offset", "value": 24.0 } },
                "stroke": { "weight": 4.0, "color": "#dc2626" }
            }
        ]
    });
    let doc_same = two_page_doc(260.0, 180.0, same_page_root.clone(), same_page_root);
    let comp_same = compile(&doc_same.to_string(), &fonts, &images).unwrap();
    assert!(!comp_same.has_errors(), "{:?}", comp_same.diagnostics());
    let mut sess_same = comp_same
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.0 },
        })
        .unwrap();
    let rest_p1 = sess_same.render_frame(&page_id("p1"), None).unwrap();
    let mid_same = sess_same
        .render_transition(
            &page_id("p1"),
            &page_id("p1"),
            &TransitionSpec {
                kind: TransitionKind::Morph {
                    exclude: Vec::new(),
                    pairs: Vec::new(),
                },
                progress: 0.5,
                from_state: None,
                to_state: None,
            },
        )
        .unwrap();
    assert_eq!(
        mid_same.pixels(),
        rest_p1.pixels(),
        "same-page (from_idx == to_idx) static diagram + duplicate connectors must match resting frame bit-for-bit with zero blink!"
    );

    // 4. Same-page (`from_idx == to_idx`) WITH an unmatched child `node_override` (`0.0 -> 1.0`)
    //    blends smoothly via tight-bbox `/ 256` without blinking static connectors!
    let same_ov_root = json!({
        "type": "diagram",
        "id": "sd",
        "child": {
            "type": "layer",
            "children": [
                placed_box(20.0, 40.0, 40.0, 30.0, "#ff0000", None, Some("a")),
                placed_box(160.0, 40.0, 40.0, 30.0, "#0000ff", None, Some("b")),
                placed_box(80.0, 110.0, 50.0, 30.0, "#16a34a", Some("fade-box"), None)
            ]
        },
        "connectors": [{
            "type": "edge",
            "from": { "anchor": "a", "side": "right" },
            "to": { "anchor": "b", "side": "left" },
            "stroke": { "weight": 4.0, "color": "#111827" }
        }]
    });
    let doc_same_ov = two_page_doc(240.0, 160.0, same_ov_root.clone(), same_ov_root);
    let comp_same_ov = compile(&doc_same_ov.to_string(), &fonts, &images).unwrap();
    let hide_unmatched = FrameState {
        overrides: vec![TargetOverride {
            target: FrameTarget::Node {
                id: "fade-box".to_owned(),
            },
            opacity: Some(0.0),
            transform: None,
            wipe: None,
            stroke_reveal: None,
        }],
        ..Default::default()
    };
    let mut sess_same_ov = comp_same_ov
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.0 },
        })
        .unwrap();
    let mid_same_ov = sess_same_ov
        .render_transition(
            &page_id("p1"),
            &page_id("p1"),
            &TransitionSpec {
                kind: TransitionKind::Morph {
                    exclude: Vec::new(),
                    pairs: Vec::new(),
                },
                progress: 0.5,
                from_state: Some(hide_unmatched),
                to_state: None,
            },
        )
        .unwrap();
    let faded_green = pixel_at(&mid_same_ov, 105, 125);
    assert!(
        faded_green[1] > 180 && faded_green[0] > 110 && faded_green[0] < 170,
        "same-page unmatched child override 0->1 must fade smoothly to ~50% green at p=0.5, got {faded_green:?}"
    );
    // Static edge at (110, 55) stays crisp full-opacity `#111827` (zero blink!).
    let static_edge_px = pixel_at(&mid_same_ov, 110, 55);
    assert!(
        static_edge_px[0] < 30 && static_edge_px[1] < 40 && static_edge_px[2] < 50,
        "static edge on same-page diagram must stay full opacity, got {static_edge_px:?}"
    );

    // 5. Nested matched `Diagram` inside an outer matched `Diagram`: outer Stage 2 connector
    //    (blue `#0000ff`) crossing over nested diagram's matched box AND nested connector (red
    //    `#ff0000`) paints strictly ABOVE the nested diagram!
    let nested_page = |dx: f32| {
        json!({
            "type": "diagram",
            "id": "outer-d",
            "child": {
                "type": "layer",
                "children": [
                    placed_box(10.0, 50.0, 30.0, 30.0, "#cbd5e1", None, Some("os")),
                    placed_box(220.0, 50.0, 30.0, 30.0, "#cbd5e1", None, Some("ot")),
                    {
                        "inset": { "top": 20.0, "right": 0.0, "bottom": 0.0, "left": 60.0 + dx },
                        "node": {
                            "type": "diagram",
                            "id": "inner-d",
                            "child": {
                                "type": "box",
                                "width": 130.0,
                                "height": 90.0,
                                "child": {
                                    "type": "layer",
                                    "children": [
                                        placed_box(50.0, 4.0, 30.0, 20.0, "#16a34a", None, Some("is")),
                                        placed_box(50.0, 66.0, 30.0, 20.0, "#16a34a", None, Some("it"))
                                    ]
                                }
                            },
                            "connectors": [{
                                "type": "edge",
                                "from": { "anchor": "is", "side": "bottom" },
                                "to": { "anchor": "it", "side": "top" },
                                "stroke": { "weight": 8.0, "color": "#ff0000" }
                            }]
                        }
                    }
                ]
            },
            "connectors": [{
                "type": "edge",
                "from": { "anchor": "os", "side": "right" },
                "to": { "anchor": "ot", "side": "left" },
                "stroke": { "weight": 8.0, "color": "#0000ff" }
            }]
        })
    };
    let doc_nested = two_page_doc(260.0, 130.0, nested_page(0.0), nested_page(20.0));
    let comp_nested = compile(&doc_nested.to_string(), &fonts, &images).unwrap();
    assert!(!comp_nested.has_errors(), "{:?}", comp_nested.diagnostics());
    let mut sess_nested = comp_nested
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.0 },
        })
        .unwrap();
    let mid_nested = sess_nested
        .render_transition(
            &page_id("p1"),
            &page_id("p2"),
            &TransitionSpec {
                kind: TransitionKind::Morph {
                    exclude: Vec::new(),
                    pairs: Vec::new(),
                },
                progress: 0.5,
                from_state: None,
                to_state: None,
            },
        )
        .unwrap();
    // At p=0.5, inner vertical red connector sits at x = 60 + 10 + 65 = 135, y = 44..86;
    // outer horizontal blue connector crosses directly across (135, 65)!
    // Outer Stage 2 blue MUST dominate at crossing (135, 65), while inner red stays crisp at (135, 50)!
    let cross_px = pixel_at(&mid_nested, 135, 65);
    assert!(
        cross_px[2] > 240 && cross_px[0] < 15 && cross_px[1] < 15,
        "outer Stage 2 blue connector must paint strictly above nested Diagram red connector at (135,65), got {cross_px:?}"
    );
    let inner_only_px = pixel_at(&mid_nested, 135, 50);
    assert!(
        inner_only_px[0] > 240 && inner_only_px[2] < 15,
        "nested Diagram red connector must remain crisp outside crossing at (135,50), got {inner_only_px:?}"
    );
}

// ============================================================================
// Scenario 7: Edge polyline morphing, bend-count changes, style/arrowhead
//             crossfade, and duplicate safeguard
// ============================================================================

#[test]
fn scenario7_edge_polyline_alignment_bends_style_crossfade_and_duplicates() {
    let fonts = latin_fonts();
    let images = ImageAssets::new();

    // Unit tests for `align_open_polylines`:
    // 1. Equal count 4-pt -> preserves 1:1 verbatim
    let elbow_a: Vec<Pt2> = vec![(0.0, 0.0), (50.0, 0.0), (50.0, 100.0), (100.0, 100.0)];
    let elbow_b: Vec<Pt2> = vec![(0.0, 20.0), (80.0, 20.0), (80.0, 120.0), (140.0, 120.0)];
    let (al_a, al_b) = align_open_polylines(&elbow_a, &elbow_b);
    assert_eq!(al_a, elbow_a);
    assert_eq!(al_b, elbow_b);

    // 2. Differing count 2-pt Straight <-> 4-pt ElbowOpposite: preserves exact bend vertices!
    let straight: Vec<Pt2> = vec![(0.0, 0.0), (100.0, 0.0)];
    let (sa, sb) = align_open_polylines(&straight, &elbow_a);
    assert_eq!(sa.len(), 4);
    assert_eq!(sb, elbow_a);
    assert_eq!(sa[0], (0.0, 0.0));
    assert_eq!(sa[3], (100.0, 0.0));
    // elbow_a has segment lengths 50, 100, 50 (total 200) -> u = [0.0, 0.25, 0.75, 1.0]!
    assert!((sa[1].0 - 25.0).abs() < 1e-6);
    assert!((sa[2].0 - 75.0).abs() < 1e-6);

    // 3. Collapsed side expands from anchor point; both collapsed -> empty; non-finite -> empty!
    let (ca, cb) = align_open_polylines(&[(10.0, 20.0)], &straight);
    assert_eq!(ca, vec![(10.0, 20.0), (10.0, 20.0)]);
    assert_eq!(cb, straight);
    assert!(
        align_open_polylines(&[(10.0, 20.0)], &[(5.0, 5.0)])
            .0
            .is_empty()
    );
    assert!(
        align_open_polylines(&[(f64::NAN, 0.0), (10.0, 0.0)], &straight)
            .0
            .is_empty()
    );

    // End-to-end raster test:
    // (a) Equal-count 4-pt orthogonal `ElbowOpposite <-> ElbowOpposite` preserves crisp 90° bend!
    // (b) Differing-count `Straight (2pt) <-> ElbowOpposite (4pt)` with Triangle arrowheads.
    // (c) `Solid <-> Dashed` & `Triangle <-> None` style/arrow crossfade + color/weight change.
    // (d) Duplicate `(dup_a -> dup_b)` edges stay unmatched.
    // (e) Opposite-direction `(opp_a -> opp_b)` & `(opp_b -> opp_a)` pair strictly by ordered pair!
    let page_a = json!({
        "type": "diagram",
        "id": "d",
        "child": {
            "type": "layer",
            "children": [
                // (a) ElbowOpposite pair: (20,20) right -> (220,80) left (bend ratio 0.3 -> x=104)
                placed_box(20.0, 20.0, 40.0, 24.0, "#cbd5e1", None, Some("e1a")),
                placed_box(220.0, 80.0, 40.0, 24.0, "#cbd5e1", None, Some("e1b")),
                // (b) Straight (2pt) -> ElbowOpposite (4pt) with Triangle arrowhead
                placed_box(20.0, 140.0, 40.0, 24.0, "#cbd5e1", None, Some("e2a")),
                placed_box(220.0, 140.0, 40.0, 24.0, "#cbd5e1", None, Some("e2b")),
                // (c) Style Solid -> Dashed + Triangle -> None
                placed_box(20.0, 200.0, 40.0, 24.0, "#cbd5e1", None, Some("e3a")),
                placed_box(220.0, 200.0, 40.0, 24.0, "#cbd5e1", None, Some("e3b")),
                // (d) Duplicate edges + (e) Opposite-direction edges
                placed_box(20.0, 250.0, 30.0, 20.0, "#cbd5e1", None, Some("dup_a")),
                placed_box(120.0, 250.0, 30.0, 20.0, "#cbd5e1", None, Some("dup_b")),
                placed_box(200.0, 250.0, 30.0, 20.0, "#cbd5e1", None, Some("opp_a")),
                placed_box(300.0, 250.0, 30.0, 20.0, "#cbd5e1", None, Some("opp_b"))
            ]
        },
        "connectors": [
            {
                "type": "edge",
                "from": { "anchor": "e1a", "side": "right" },
                "to": { "anchor": "e1b", "side": "left" },
                "route": { "type": "elbow", "bend": { "type": "ratio", "value": 0.25 } },
                "stroke": { "weight": 4.0, "color": "#ff0000" },
                "endArrow": "triangle"
            },
            {
                "type": "edge",
                "from": { "anchor": "e2a", "side": "right" },
                "to": { "anchor": "e2b", "side": "left" },
                "route": { "type": "straight" },
                "stroke": { "weight": 4.0, "color": "#ff0000" },
                "endArrow": "triangle"
            },
            {
                "type": "edge",
                "from": { "anchor": "e3a", "side": "right" },
                "to": { "anchor": "e3b", "side": "left" },
                "route": { "type": "straight" },
                "stroke": { "weight": 4.0, "color": "#0000ff", "style": "solid" },
                "endArrow": "triangle"
            },
            // Duplicate edges (dup_a -> dup_b) x 2
            {
                "type": "edge",
                "from": { "anchor": "dup_a", "side": "right" },
                "to": { "anchor": "dup_b", "side": "left" },
                "stroke": { "weight": 2.0, "color": "#111827" }
            },
            {
                "type": "edge",
                "from": { "anchor": "dup_a", "side": "bottom" },
                "to": { "anchor": "dup_b", "side": "bottom" },
                "stroke": { "weight": 2.0, "color": "#111827" }
            },
            // Opposite-direction edges (opp_a -> opp_b) and (opp_b -> opp_a)
            {
                "type": "edge",
                "from": { "anchor": "opp_a", "side": "top" },
                "to": { "anchor": "opp_b", "side": "top" },
                "stroke": { "weight": 2.0, "color": "#dc2626" }
            },
            {
                "type": "edge",
                "from": { "anchor": "opp_b", "side": "bottom" },
                "to": { "anchor": "opp_a", "side": "bottom" },
                "stroke": { "weight": 2.0, "color": "#16a34a" }
            }
        ]
    });

    let page_b = json!({
        "type": "diagram",
        "id": "d",
        "child": {
            "type": "layer",
            "children": [
                placed_box(20.0, 20.0, 40.0, 24.0, "#cbd5e1", None, Some("e1a")),
                placed_box(220.0, 80.0, 40.0, 24.0, "#cbd5e1", None, Some("e1b")),
                placed_box(20.0, 140.0, 40.0, 24.0, "#cbd5e1", None, Some("e2a")),
                placed_box(220.0, 170.0, 40.0, 24.0, "#cbd5e1", None, Some("e2b")),
                placed_box(20.0, 200.0, 40.0, 24.0, "#cbd5e1", None, Some("e3a")),
                placed_box(220.0, 200.0, 40.0, 24.0, "#cbd5e1", None, Some("e3b")),
                placed_box(20.0, 250.0, 30.0, 20.0, "#cbd5e1", None, Some("dup_a")),
                placed_box(120.0, 250.0, 30.0, 20.0, "#cbd5e1", None, Some("dup_b")),
                placed_box(200.0, 250.0, 30.0, 20.0, "#cbd5e1", None, Some("opp_a")),
                placed_box(300.0, 250.0, 30.0, 20.0, "#cbd5e1", None, Some("opp_b"))
            ]
        },
        "connectors": [
            {
                "type": "edge",
                "from": { "anchor": "e1a", "side": "right" },
                "to": { "anchor": "e1b", "side": "left" },
                "route": { "type": "elbow", "bend": { "type": "ratio", "value": 0.75 } },
                "stroke": { "weight": 4.0, "color": "#0000ff" },
                "endArrow": "triangle"
            },
            {
                "type": "edge",
                "from": { "anchor": "e2a", "side": "right" },
                "to": { "anchor": "e2b", "side": "left" },
                "route": { "type": "elbow", "bend": { "type": "ratio", "value": 0.5 } },
                "stroke": { "weight": 4.0, "color": "#0000ff" },
                "endArrow": "triangle"
            },
            {
                "type": "edge",
                "from": { "anchor": "e3a", "side": "right" },
                "to": { "anchor": "e3b", "side": "left" },
                "route": { "type": "straight" },
                "stroke": { "weight": 4.0, "color": "#0000ff", "style": "dashed" },
                "endArrow": "none"
            },
            {
                "type": "edge",
                "from": { "anchor": "dup_a", "side": "right" },
                "to": { "anchor": "dup_b", "side": "left" },
                "stroke": { "weight": 2.0, "color": "#111827" }
            },
            {
                "type": "edge",
                "from": { "anchor": "dup_a", "side": "bottom" },
                "to": { "anchor": "dup_b", "side": "bottom" },
                "stroke": { "weight": 2.0, "color": "#111827" }
            },
            // Reversed order on page B to prove matching is by ordered (from, to), NOT index!
            {
                "type": "edge",
                "from": { "anchor": "opp_b", "side": "bottom" },
                "to": { "anchor": "opp_a", "side": "bottom" },
                "stroke": { "weight": 2.0, "color": "#16a34a" }
            },
            {
                "type": "edge",
                "from": { "anchor": "opp_a", "side": "top" },
                "to": { "anchor": "opp_b", "side": "top" },
                "stroke": { "weight": 2.0, "color": "#dc2626" }
            }
        ]
    });

    let doc = two_page_doc(360.0, 300.0, page_a, page_b);
    let comp = compile(&doc.to_string(), &fonts, &images).unwrap();
    assert!(!comp.has_errors(), "{:?}", comp.diagnostics());

    // Verify `match_diagram_connectors` semantics directly!
    let da_id = *comp.doc().pages[0].node_by_element_id.get("d").unwrap();
    let db_id = *comp.doc().pages[1].node_by_element_id.get("d").unwrap();
    let (BoundNode::Diagram(da), BoundNode::Diagram(db)) = (
        &comp.doc().node(da_id).unwrap().kind,
        &comp.doc().node(db_id).unwrap().kind,
    ) else {
        panic!("expected diagrams");
    };
    let matching = match_diagram_connectors(da, db, false);
    // Connectors 3 & 4 (duplicate dup_a -> dup_b) MUST NOT match!
    assert!(!matching.from_matched_connectors.contains(&3));
    assert!(!matching.from_matched_connectors.contains(&4));
    assert!(!matching.to_matched_connectors.contains(&3));
    assert!(!matching.to_matched_connectors.contains(&4));
    // Opposite-direction connectors 5 (opp_a->opp_b) & 6 (opp_b->opp_a) swapped indices on Page B:
    // must match 5 -> 6 and 6 -> 5 strictly by ordered `(from, to)`!
    assert!(
        matching
            .matched_edges
            .iter()
            .any(|e| e.from_conn_idx == 5 && e.to_conn_idx == 6)
    );
    assert!(
        matching
            .matched_edges
            .iter()
            .any(|e| e.from_conn_idx == 6 && e.to_conn_idx == 5)
    );

    let mut sess = comp
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.0 },
        })
        .unwrap();
    let f0 = sess.render_frame(&page_id("p1"), None).unwrap();
    let f1 = sess.render_frame(&page_id("p2"), None).unwrap();
    assert_eq!(
        sess.render_transition(
            &page_id("p1"),
            &page_id("p2"),
            &TransitionSpec {
                kind: TransitionKind::Morph {
                    exclude: Vec::new(),
                    pairs: Vec::new(),
                },
                progress: 0.0,
                from_state: None,
                to_state: None,
            },
        )
        .unwrap()
        .pixels(),
        f0.pixels()
    );
    assert_eq!(
        sess.render_transition(
            &page_id("p1"),
            &page_id("p2"),
            &TransitionSpec {
                kind: TransitionKind::Morph {
                    exclude: Vec::new(),
                    pairs: Vec::new(),
                },
                progress: 1.0,
                from_state: None,
                to_state: None,
            },
        )
        .unwrap()
        .pixels(),
        f1.pixels()
    );

    let mid = sess
        .render_transition(
            &page_id("p1"),
            &page_id("p2"),
            &TransitionSpec {
                kind: TransitionKind::Morph {
                    exclude: Vec::new(),
                    pairs: Vec::new(),
                },
                progress: 0.5,
                from_state: None,
                to_state: None,
            },
        )
        .unwrap();
    assert_all_opaque(&mid);

    // (a) Equal-count 4-pt orthogonal elbow (ratio 0.25 -> 0.75 => midpoint ratio 0.5 -> x = 60 + 80 = 140)!
    // Vertical leg MUST sit crisp at x=140 from y=32..92 with solid purple `[128, 0, 128, 255]`,
    // while diagonal shortcut (100, 62) is clean white!
    let elbow_mid_px = pixel_at(&mid, 140, 62);
    assert!(
        (i32::from(elbow_mid_px[0]) - 128).abs() <= 6
            && elbow_mid_px[1] <= 8
            && (i32::from(elbow_mid_px[2]) - 128).abs() <= 6,
        "4-pt orthogonal ElbowOpposite must preserve crisp vertical leg at x=140 with solid purple, got {elbow_mid_px:?}"
    );
    assert_eq!(
        pixel_at(&mid, 100, 62),
        [255, 255, 255, 255],
        "4-pt orthogonal ElbowOpposite must not cut diagonally across (100,62)"
    );

    // (b) Differing-count Straight (2pt) <-> ElbowOpposite (4pt) at y ~ 152..182:
    // Verify solid purple `[128, 0, 128, 255]` along the morphed path!
    let e2_purple = count_pixels_in_rect(&mid, 65, 140, 218, 190, |px| {
        (i32::from(px[0]) - 128).abs() <= 8 && px[1] <= 10 && (i32::from(px[2]) - 128).abs() <= 8
    });
    assert!(
        e2_purple >= 300,
        "Straight <-> ElbowOpposite differing-count edge must render solid purple morphed polyline (got {e2_purple} px)"
    );

    // (c) Solid -> Dashed crossfade on e3 at y=212 (x=65..215): must show BOTH solid blue dash
    //     overlaps (`px[2] > 240 && px[0] < 20`) AND half-blended dash gaps (`px[2] > 240 && 95..160`)!
    let solid_overlap = count_pixels_in_rect(&mid, 65, 212, 200, 213, |px| {
        px[2] > 240 && px[0] < 20 && px[1] < 20
    });
    let half_gap = count_pixels_in_rect(&mid, 65, 212, 200, 213, |px| {
        px[2] > 240 && px[0] > 95 && px[0] < 160
    });
    assert!(
        solid_overlap >= 40 && half_gap >= 15,
        "Solid <-> Dashed edge crossfade must render solid overlaps (>=40, got {solid_overlap}) and half-blended gaps (>=15, got {half_gap})"
    );

    // (f) Differing-count `ElbowPerpendicular` (3-pt) <-> `ElbowOpposite` (4-pt) edge with Triangle arrow!
    let perp_a = json!({
        "type": "diagram",
        "id": "d",
        "child": {
            "type": "layer",
            "children": [
                placed_box(20.0, 20.0, 40.0, 24.0, "#cbd5e1", None, Some("s")),
                placed_box(180.0, 100.0, 40.0, 24.0, "#cbd5e1", None, Some("t"))
            ]
        },
        "connectors": [{
            "type": "edge",
            "from": { "anchor": "s", "side": "right" },
            "to": { "anchor": "t", "side": "top" },
            "route": { "type": "elbow" },
            "stroke": { "weight": 4.0, "color": "#ff0000" },
            "endArrow": "triangle"
        }]
    });
    let opp_b = json!({
        "type": "diagram",
        "id": "d",
        "child": {
            "type": "layer",
            "children": [
                placed_box(20.0, 20.0, 40.0, 24.0, "#cbd5e1", None, Some("s")),
                placed_box(180.0, 100.0, 40.0, 24.0, "#cbd5e1", None, Some("t"))
            ]
        },
        "connectors": [{
            "type": "edge",
            "from": { "anchor": "s", "side": "right" },
            "to": { "anchor": "t", "side": "left" },
            "route": { "type": "elbow", "bend": { "type": "ratio", "value": 0.5 } },
            "stroke": { "weight": 4.0, "color": "#0000ff" },
            "endArrow": "triangle"
        }]
    });
    let doc_34 = two_page_doc(260.0, 160.0, perp_a, opp_b);
    let comp_34 = compile(&doc_34.to_string(), &fonts, &images).unwrap();
    assert!(!comp_34.has_errors(), "{:?}", comp_34.diagnostics());
    let mut sess_34 = comp_34
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.0 },
        })
        .unwrap();
    let mid_34 = sess_34
        .render_transition(
            &page_id("p1"),
            &page_id("p2"),
            &TransitionSpec {
                kind: TransitionKind::Morph {
                    exclude: Vec::new(),
                    pairs: Vec::new(),
                },
                progress: 0.5,
                from_state: None,
                to_state: None,
            },
        )
        .unwrap();
    assert_all_opaque(&mid_34);
    let purple_34 = count_pixels_in_rect(&mid_34, 60, 20, 210, 120, |px| {
        (i32::from(px[0]) - 128).abs() <= 8 && px[1] <= 10 && (i32::from(px[2]) - 128).abs() <= 8
    });
    assert!(
        purple_34 >= 300,
        "ElbowPerpendicular(3pt) <-> ElbowOpposite(4pt) must render solid purple polyline (got {purple_34} px)"
    );
}

// ============================================================================
// Scenario 8: Bus unit morphing, attached exiting/entering drops, per-branch
//             opacity propagation, color change, and safe fallbacks
// ============================================================================

#[test]
fn scenario8_bus_unit_morphing_attached_drops_opacity_groups_color_and_fallbacks() {
    let fonts = latin_fonts();
    let images = ImageAssets::new();

    // 1. Same-color Bus with matched branches + exiting branch + entering branch +
    //    per-branch dimming (`0.25 -> 1.0`, verifying ZERO T-junction double-paint dot!) +
    //    pure branch translation!
    let bus_a = json!({
        "type": "diagram",
        "id": "d",
        "child": {
            "type": "layer",
            "children": [
                placed_box(130.0, 20.0, 60.0, 24.0, "#cbd5e1", None, Some("root")),
                placed_box(20.0, 140.0, 40.0, 24.0, "#cbd5e1", None, Some("exit-b")),
                placed_box(100.0, 140.0, 40.0, 24.0, "#cbd5e1", None, Some("keep1")),
                placed_box(200.0, 140.0, 40.0, 24.0, "#cbd5e1", None, Some("keep2"))
            ]
        },
        "connectors": [{
            "type": "bus",
            "from": { "anchor": "root", "side": "bottom" },
            "bend": { "type": "offset", "value": 36.0 },
            "branches": [
                { "to": { "anchor": "exit-b", "side": "top" } },
                { "to": { "anchor": "keep1", "side": "top" } },
                { "to": { "anchor": "keep2", "side": "top" } }
            ],
            "stroke": { "weight": 4.0, "color": "#0000ff" },
            "endArrow": "triangle"
        }]
    });
    let bus_b = json!({
        "type": "diagram",
        "id": "d",
        "child": {
            "type": "layer",
            "children": [
                placed_box(130.0, 20.0, 60.0, 24.0, "#cbd5e1", None, Some("root")),
                placed_box(80.0, 140.0, 40.0, 24.0, "#cbd5e1", None, Some("keep1")),
                placed_box(180.0, 140.0, 40.0, 24.0, "#cbd5e1", None, Some("keep2")),
                placed_box(260.0, 140.0, 40.0, 24.0, "#cbd5e1", None, Some("enter-b"))
            ]
        },
        "connectors": [{
            "type": "bus",
            "from": { "anchor": "root", "side": "bottom" },
            "bend": { "type": "offset", "value": 56.0 },
            "branches": [
                { "to": { "anchor": "keep1", "side": "top" } },
                { "to": { "anchor": "keep2", "side": "top" } },
                { "to": { "anchor": "enter-b", "side": "top" } }
            ],
            "stroke": { "weight": 4.0, "color": "#0000ff" },
            "endArrow": "triangle"
        }]
    });

    let doc_bus = two_page_doc(340.0, 200.0, bus_a, bus_b);
    let comp_bus = compile(&doc_bus.to_string(), &fonts, &images).unwrap();
    assert!(!comp_bus.has_errors(), "{:?}", comp_bus.diagnostics());

    // Dim keep2 (branch 2 on p1, branch 1 on p2) from 0.25 -> 0.50 (so at p=0.5 it's dimmed 0.375
    // while keep1 is dimmed 0.375 too -> uniform dimmed bus testing T-junction zero double-paint!).
    let dim_from = FrameState {
        overrides: vec![
            TargetOverride {
                target: FrameTarget::DiagramBusBranch {
                    id: "d".to_owned(),
                    connector_index: 0,
                    branch_index: 1,
                },
                opacity: Some(0.25),
                transform: None,
                wipe: None,
                stroke_reveal: None,
            },
            TargetOverride {
                target: FrameTarget::DiagramBusBranch {
                    id: "d".to_owned(),
                    connector_index: 0,
                    branch_index: 2,
                },
                opacity: Some(0.25),
                transform: None,
                wipe: None,
                stroke_reveal: None,
            },
        ],
        ..Default::default()
    };
    let dim_to = FrameState {
        overrides: vec![
            TargetOverride {
                target: FrameTarget::DiagramBusBranch {
                    id: "d".to_owned(),
                    connector_index: 0,
                    branch_index: 0,
                },
                opacity: Some(0.75),
                transform: None,
                wipe: None,
                stroke_reveal: None,
            },
            TargetOverride {
                target: FrameTarget::DiagramBusBranch {
                    id: "d".to_owned(),
                    connector_index: 0,
                    branch_index: 1,
                },
                opacity: Some(0.75),
                transform: None,
                wipe: None,
                stroke_reveal: None,
            },
        ],
        ..Default::default()
    };

    let mut sess_bus = comp_bus
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.0 },
        })
        .unwrap();
    let mid_bus = sess_bus
        .render_transition(
            &page_id("p1"),
            &page_id("p2"),
            &TransitionSpec {
                kind: TransitionKind::Morph {
                    exclude: Vec::new(),
                    pairs: Vec::new(),
                },
                progress: 0.5,
                from_state: Some(dim_from),
                to_state: Some(dim_to),
            },
        )
        .unwrap();
    assert_all_opaque(&mid_bus);

    // Crossbar moves from y = 44 + 36 = 80 to y = 44 + 56 = 100 -> midpoint bar_p = 90!
    // Junction is at x = 160, y = 90.
    // keep1 glides from x=120 -> x=100 => midpoint x=110.
    // keep2 glides from x=220 -> x=200 => midpoint x=210.
    // Both keep1 and keep2 have opacity 0.5 at p=0.5, so trunk + crossbar + keep1 + keep2 share ONE
    // opacity layer at 0.5 -> T-junction pixel at (160, 90) MUST match crossbar pixel at (140, 90)
    // with ZERO double-paint darkening dot!
    let tjunc_px = pixel_at(&mid_bus, 160, 90);
    let bar_px = pixel_at(&mid_bus, 140, 90);
    assert!(
        tjunc_px[2] > 240 && (i32::from(tjunc_px[0]) - 128).abs() <= 8,
        "dimmed bus T-junction at (160,90) must be 50% blue over white [128,128,255], got {tjunc_px:?}"
    );
    assert_eq!(
        tjunc_px, bar_px,
        "T-junction (160,90) must have zero double-paint darkening relative to adjacent crossbar (140,90)"
    );
    // Exiting drop at x=40 attaches cleanly to moving crossbar y=90 (not stuck at old y=80!):
    // At (40, 82) above bar_p=90 must be pure white, while at (40, 105) below bar_p=90 must have
    // faded blue ink!
    assert_eq!(
        pixel_at(&mid_bus, 40, 82),
        [255, 255, 255, 255],
        "attached exiting drop must start cleanly at moving bar_p=90, leaving y=82 white"
    );
    let exit_drop_px = pixel_at(&mid_bus, 40, 105);
    assert!(
        exit_drop_px[2] > exit_drop_px[0].saturating_add(20),
        "attached exiting drop must render faded blue ink at (40,105), got {exit_drop_px:?}"
    );
    // Entering drop at x=280 attaches cleanly to moving crossbar y=90!
    let enter_drop_px = pixel_at(&mid_bus, 280, 105);
    assert!(
        enter_drop_px[2] > enter_drop_px[0].saturating_add(20),
        "attached entering drop must render faded blue ink at (280,105), got {enter_drop_px:?}"
    );

    // 2. Heterogeneous color change (`#ff0000 -> #0000ff`) with exiting/entering drops:
    //    routes to `/ 256` crossfade without double-fading exiting/entering drops!
    //    At p=0.5, exiting drop is at `(1 - p) = 0.5` red over white (`[255, 128, 128]`),
    //    NOT double-faded `0.5 * alpha_a = 0.115` (`[255, 226, 226]`)!
    let mut bus_col_a = json!({
        "type": "diagram",
        "id": "d",
        "child": {
            "type": "layer",
            "children": [
                placed_box(130.0, 20.0, 60.0, 24.0, "#cbd5e1", None, Some("root")),
                placed_box(20.0, 140.0, 40.0, 24.0, "#cbd5e1", None, Some("exit-b")),
                placed_box(130.0, 140.0, 60.0, 24.0, "#cbd5e1", None, Some("keep"))
            ]
        },
        "connectors": [{
            "type": "bus",
            "from": { "anchor": "root", "side": "bottom" },
            "bend": { "type": "offset", "value": 40.0 },
            "branches": [
                { "to": { "anchor": "exit-b", "side": "top" } },
                { "to": { "anchor": "keep", "side": "top" } }
            ],
            "stroke": { "weight": 4.0, "color": "#ff0000" },
            "endArrow": "triangle"
        }]
    });
    let bus_col_b = json!({
        "type": "diagram",
        "id": "d",
        "child": {
            "type": "layer",
            "children": [
                placed_box(130.0, 20.0, 60.0, 24.0, "#cbd5e1", None, Some("root")),
                placed_box(130.0, 140.0, 60.0, 24.0, "#cbd5e1", None, Some("keep")),
                placed_box(240.0, 140.0, 40.0, 24.0, "#cbd5e1", None, Some("enter-b"))
            ]
        },
        "connectors": [{
            "type": "bus",
            "from": { "anchor": "root", "side": "bottom" },
            "bend": { "type": "offset", "value": 40.0 },
            "branches": [
                { "to": { "anchor": "keep", "side": "top" } },
                { "to": { "anchor": "enter-b", "side": "top" } }
            ],
            "stroke": { "weight": 4.0, "color": "#0000ff" },
            "endArrow": "triangle"
        }]
    });
    let doc_col = two_page_doc(320.0, 200.0, bus_col_a.clone(), bus_col_b);
    let comp_col = compile(&doc_col.to_string(), &fonts, &images).unwrap();
    let mut sess_col = comp_col
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.0 },
        })
        .unwrap();
    let mid_col = sess_col
        .render_transition(
            &page_id("p1"),
            &page_id("p2"),
            &TransitionSpec {
                kind: TransitionKind::Morph {
                    exclude: Vec::new(),
                    pairs: Vec::new(),
                },
                progress: 0.5,
                from_state: None,
                to_state: None,
            },
        )
        .unwrap();
    let exit_red = pixel_at(&mid_col, 40, 105);
    assert!(
        exit_red[0] > 245
            && (i32::from(exit_red[1]) - 128).abs() <= 8
            && (i32::from(exit_red[2]) - 128).abs() <= 8,
        "heterogeneous-color bus crossfade must fade exiting drop at 50% red [255,128,128] without double-fading, got {exit_red:?}"
    );
    let trunk_purple = pixel_at(&mid_col, 160, 64);
    assert!(
        (i32::from(trunk_purple[0]) - 128).abs() <= 6
            && trunk_purple[1] <= 8
            && (i32::from(trunk_purple[2]) - 128).abs() <= 6,
        "matched trunk must crossfade cleanly to solid purple [128,0,128] with zero alpha dip, got {trunk_purple:?}"
    );

    // 3. Orientation flip (`Bottom <-> Right`) + duplicate Bus / duplicate branch safeguards!
    let bus_orient_b = json!({
        "type": "diagram",
        "id": "d",
        "child": {
            "type": "layer",
            "children": [
                placed_box(20.0, 70.0, 40.0, 40.0, "#cbd5e1", None, Some("root")),
                placed_box(200.0, 30.0, 40.0, 24.0, "#cbd5e1", None, Some("exit-b")),
                placed_box(200.0, 110.0, 40.0, 24.0, "#cbd5e1", None, Some("keep"))
            ]
        },
        "connectors": [{
            "type": "bus",
            "from": { "anchor": "root", "side": "right" },
            "bend": { "type": "offset", "value": 40.0 },
            "branches": [
                { "to": { "anchor": "exit-b", "side": "left" } },
                { "to": { "anchor": "keep", "side": "left" } }
            ],
            "stroke": { "weight": 4.0, "color": "#0000ff" },
            "endArrow": "triangle"
        }]
    });
    let doc_orient = two_page_doc(300.0, 200.0, bus_col_a.clone(), bus_orient_b);
    let comp_orient = compile(&doc_orient.to_string(), &fonts, &images).unwrap();
    let mut sess_orient = comp_orient
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.0 },
        })
        .unwrap();
    let mid_orient = sess_orient
        .render_transition(
            &page_id("p1"),
            &page_id("p2"),
            &TransitionSpec {
                kind: TransitionKind::Morph {
                    exclude: Vec::new(),
                    pairs: Vec::new(),
                },
                progress: 0.5,
                from_state: None,
                to_state: None,
            },
        )
        .unwrap();
    assert_all_opaque(&mid_orient);
    // Horizontal bus trunk from Page B (y=90, x=65..95) must crossfade blue, and vertical bus
    // trunk from Page A (x=160, y=50..80) must crossfade red!
    assert!(pixel_at(&mid_orient, 80, 90)[2] > 230 && pixel_at(&mid_orient, 80, 90)[0] < 160);
    assert!(pixel_at(&mid_orient, 160, 64)[0] > 230 && pixel_at(&mid_orient, 160, 64)[2] < 160);

    // Duplicate `from_anchor` Bus and duplicate `to_anchor` branch safeguard in `match_diagram_connectors`:
    bus_col_a["connectors"].as_array_mut().unwrap().push(json!({
        "type": "bus",
        "from": { "anchor": "root", "side": "top" },
        "branches": [{ "to": { "anchor": "keep", "side": "bottom" } }],
        "stroke": { "weight": 2.0, "color": "#111827" }
    }));
    let dup_bus_doc = two_page_doc(320.0, 200.0, bus_col_a.clone(), bus_col_a);
    let comp_dup = compile(&dup_bus_doc.to_string(), &fonts, &images).unwrap();
    let d0 = *comp_dup.doc().pages[0].node_by_element_id.get("d").unwrap();
    let d1 = *comp_dup.doc().pages[1].node_by_element_id.get("d").unwrap();
    let (BoundNode::Diagram(bd0), BoundNode::Diagram(bd1)) = (
        &comp_dup.doc().node(d0).unwrap().kind,
        &comp_dup.doc().node(d1).unwrap().kind,
    ) else {
        panic!("expected diagram");
    };
    let dup_match = match_diagram_connectors(bd0, bd1, false);
    assert!(
        dup_match.matched_buses.is_empty(),
        "duplicate from_anchor buses must fall back unmatched"
    );

    // 4. Duplicate `to_anchor` branch safeguard + detached exiting drop (bar_p crosses past exiting
    //    tip -> detached fallback keeps arrowhead pointing down and crossbar does NOT stretch!) +
    //    Bus `Solid <-> Dashed` crossfade + pure `DiagramBusBranch` translation!
    let detached_a = json!({
        "type": "diagram",
        "id": "d",
        "child": {
            "type": "layer",
            "children": [
                placed_box(130.0, 10.0, 60.0, 20.0, "#cbd5e1", None, Some("root")),
                // Exiting box sits high at y=60 (bar_a = 30+15 = 45 < 60), whereas on Page B
                // bar_b = 30+105 = 135 -> bar_p = 90 > 60 so `(tip_axis - bar_a)*(tip_axis - bar_p) < 0`!
                placed_box(10.0, 60.0, 40.0, 20.0, "#cbd5e1", None, Some("high-exit")),
                placed_box(130.0, 150.0, 60.0, 20.0, "#cbd5e1", None, Some("keep"))
            ]
        },
        "connectors": [{
            "type": "bus",
            "from": { "anchor": "root", "side": "bottom" },
            "bend": { "type": "offset", "value": 15.0 },
            "branches": [
                { "to": { "anchor": "high-exit", "side": "top" } },
                { "to": { "anchor": "keep", "side": "top" } }
            ],
            "stroke": { "weight": 4.0, "color": "#0000ff", "style": "solid" },
            "endArrow": "triangle"
        }]
    });
    let detached_b = json!({
        "type": "diagram",
        "id": "d",
        "child": {
            "type": "layer",
            "children": [
                placed_box(130.0, 10.0, 60.0, 20.0, "#cbd5e1", None, Some("root")),
                placed_box(130.0, 150.0, 60.0, 20.0, "#cbd5e1", None, Some("keep"))
            ]
        },
        "connectors": [{
            "type": "bus",
            "from": { "anchor": "root", "side": "bottom" },
            "bend": { "type": "offset", "value": 105.0 },
            "branches": [
                { "to": { "anchor": "keep", "side": "top" } }
            ],
            "stroke": { "weight": 4.0, "color": "#0000ff", "style": "dashed" },
            "endArrow": "triangle"
        }]
    });
    let doc_det = two_page_doc(260.0, 190.0, detached_a, detached_b);
    let comp_det = compile(&doc_det.to_string(), &fonts, &images).unwrap();
    assert!(!comp_det.has_errors(), "{:?}", comp_det.diagnostics());
    let mut sess_det = comp_det
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.0 },
        })
        .unwrap();
    let mid_det = sess_det
        .render_transition(
            &page_id("p1"),
            &page_id("p2"),
            &TransitionSpec {
                kind: TransitionKind::Morph {
                    exclude: Vec::new(),
                    pairs: Vec::new(),
                },
                progress: 0.5,
                from_state: None,
                to_state: None,
            },
        )
        .unwrap();
    assert_all_opaque(&mid_det);
    // At p=0.5, bar_p = 90. Because `high-exit` detached (`tip_y = 60 < bar_p = 90`),
    // crossbar at y=90 MUST NOT stretch left to x=30..100!
    let stretched_bar = count_pixels_in_rect(&mid_det, 30, 88, 120, 93, |px| {
        px[2] > px[0].saturating_add(10)
    });
    assert_eq!(
        stretched_bar, 0,
        "detached exiting drop must not stretch moving crossbar at y=90 (got {stretched_bar} px)"
    );
    // Detached drop still paints cleanly at its resting y=45..60 at x=30!
    let detached_drop_px = pixel_at(&mid_det, 30, 52);
    assert!(
        detached_drop_px[2] > detached_drop_px[0].saturating_add(40),
        "detached exiting drop must paint at resting y=52, got {detached_drop_px:?}"
    );
    // Solid <-> Dashed crossfade along matched `keep` trunk (x=160, y=34..86): shows both solid
    // blue overlaps and half-blended dash gaps!
    let bus_solid_px =
        count_pixels_in_rect(&mid_det, 160, 34, 161, 86, |px| px[2] > 240 && px[0] < 20);
    let bus_half_gap_px = count_pixels_in_rect(&mid_det, 160, 34, 161, 86, |px| {
        px[2] > 240 && px[0] > 95 && px[0] < 160
    });
    assert!(
        bus_solid_px >= 15 && bus_half_gap_px >= 6,
        "Bus Solid <-> Dashed crossfade must render solid overlaps (>=15, got {bus_solid_px}) and half-blended gaps (>=6, got {bus_half_gap_px})"
    );

    // 5. Pure `DiagramBusBranch` translation (`translate_x: +20` on from_state -> midpoint +10)
    //    AND duplicate `to_anchor` branch safeguard in `match_diagram_connectors`!
    let tr_bus_from = FrameState {
        overrides: vec![TargetOverride {
            target: FrameTarget::DiagramBusBranch {
                id: "d".to_owned(),
                connector_index: 0,
                branch_index: 1,
            },
            opacity: None,
            transform: Some(Transform2D {
                translate_x: 20.0,
                ..Default::default()
            }),
            wipe: None,
            stroke_reveal: None,
        }],
        ..Default::default()
    };
    let mid_tr_bus = sess_det
        .render_transition(
            &page_id("p1"),
            &page_id("p2"),
            &TransitionSpec {
                kind: TransitionKind::Morph {
                    exclude: Vec::new(),
                    pairs: Vec::new(),
                },
                progress: 0.5,
                from_state: Some(tr_bus_from),
                to_state: None,
            },
        )
        .unwrap();
    // `keep` drop base x=160 shifted by +20 on A -> +10 at p=0.5 => x=170 (y=115)!
    let shifted_drop_px = pixel_at(&mid_tr_bus, 170, 115);
    assert!(
        shifted_drop_px[2] > shifted_drop_px[0].saturating_add(40),
        "pure-translated Bus branch drop must glide to x=170, got {shifted_drop_px:?}"
    );
    assert_eq!(
        pixel_at(&mid_tr_bus, 160, 115),
        [255, 255, 255, 255],
        "original unshifted drop column x=160 must be clean white"
    );

    // Duplicate `to_anchor` branch inside a unique `from_anchor` Bus: duplicate branch excluded,
    // unique branch still matched!
    let dup_br = json!({
        "type": "diagram",
        "id": "d",
        "child": {
            "type": "layer",
            "children": [
                placed_box(100.0, 10.0, 40.0, 20.0, "#cbd5e1", None, Some("root")),
                placed_box(20.0, 100.0, 40.0, 20.0, "#cbd5e1", None, Some("dup-t")),
                placed_box(180.0, 100.0, 40.0, 20.0, "#cbd5e1", None, Some("uniq-t"))
            ]
        },
        "connectors": [{
            "type": "bus",
            "from": { "anchor": "root", "side": "bottom" },
            "branches": [
                { "to": { "anchor": "dup-t", "side": "top", "at": 0.3 } },
                { "to": { "anchor": "dup-t", "side": "top", "at": 0.7 } },
                { "to": { "anchor": "uniq-t", "side": "top" } }
            ],
            "stroke": { "weight": 2.0, "color": "#111827" }
        }]
    });
    let doc_dup_br = two_page_doc(260.0, 140.0, dup_br.clone(), dup_br);
    let comp_dup_br = compile(&doc_dup_br.to_string(), &fonts, &images).unwrap();
    let dbr0 = *comp_dup_br.doc().pages[0]
        .node_by_element_id
        .get("d")
        .unwrap();
    let dbr1 = *comp_dup_br.doc().pages[1]
        .node_by_element_id
        .get("d")
        .unwrap();
    let (BoundNode::Diagram(b_dbr0), BoundNode::Diagram(b_dbr1)) = (
        &comp_dup_br.doc().node(dbr0).unwrap().kind,
        &comp_dup_br.doc().node(dbr1).unwrap().kind,
    ) else {
        panic!("expected diagram");
    };
    let br_match = match_diagram_connectors(b_dbr0, b_dbr1, false);
    assert_eq!(br_match.matched_buses.len(), 1);
    assert_eq!(br_match.matched_buses[0].matched_branches.len(), 1);
    assert_eq!(
        br_match.matched_buses[0].matched_branches[0].from_branch_idx,
        2
    );
    assert_eq!(
        br_match.matched_buses[0].matched_branches[0].to_branch_idx,
        2
    );
}

// ============================================================================
// Scenario 9: diagram_overrides continuity and resting knockout exactness
// ============================================================================

#[test]
fn scenario9_diagram_overrides_continuity_and_resting_knockout_exactness() {
    let fonts = latin_fonts();
    let images = ImageAssets::new();

    // Two-page diagram where boxes `a` and `b` glide +80pt downward (y=20 -> y=100), connected by:
    // - Edge 0 (`a -> b`, red `#ff0000`, 6pt): tested with hidden (`opacity: 0.0` / `stroke_reveal: 0.0`),
    //   dimmed (`0.25 -> 1.0`), and partial visible `stroke_reveal: 0.5`!
    // - Edge 1 (`c -> d`, blue `#0000ff`, 4pt) with opaque white label pill dimmed to `0.5` (triggers
    //   resting `LabelKnockoutShape` at endpoints!).
    let make_page = |y_ab: f32| {
        json!({
            "type": "diagram",
            "id": "d",
            "child": {
                "type": "layer",
                "children": [
                    placed_box(20.0, y_ab, 40.0, 30.0, "#16a34a", None, Some("a")),
                    placed_box(200.0, y_ab, 40.0, 30.0, "#16a34a", None, Some("b")),
                    placed_box(20.0, 160.0, 40.0, 30.0, "#94a3b8", None, Some("c")),
                    placed_box(200.0, 160.0, 40.0, 30.0, "#94a3b8", None, Some("d"))
                ]
            },
            "connectors": [
                {
                    "type": "edge",
                    "from": { "anchor": "a", "side": "right" },
                    "to": { "anchor": "b", "side": "left" },
                    "stroke": { "weight": 6.0, "color": "#ff0000" }
                },
                {
                    "type": "edge",
                    "from": { "anchor": "c", "side": "right" },
                    "to": { "anchor": "d", "side": "left" },
                    "stroke": { "weight": 4.0, "color": "#0000ff" },
                    "labels": [{
                        "at": 0.5,
                        "node": pill_label("KO", "#ffffff", None)
                    }]
                }
            ]
        })
    };

    let doc = two_page_doc(280.0, 220.0, make_page(20.0), make_page(100.0));
    let comp = compile(&doc.to_string(), &fonts, &images).unwrap();
    assert!(!comp.has_errors(), "{:?}", comp.diagnostics());
    let mut sess = comp
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.0 },
        })
        .unwrap();

    // 1. Hidden Edge 0 (`stroke_reveal: 0.0` on from_state) fades 0 -> 1 WHILE tracking gliding
    //    anchors (midpoint y = 75 = (35 + 115)/2)!
    let hide_from = FrameState {
        overrides: vec![
            TargetOverride {
                target: FrameTarget::DiagramConnector {
                    id: "d".to_owned(),
                    index: 0,
                },
                opacity: None,
                transform: None,
                wipe: None,
                stroke_reveal: Some(StrokeReveal {
                    progress: 0.0,
                    fill_mode: None,
                    order: None,
                }),
            },
            // Dimmed opaque label pill on Edge 1 triggering resting LabelKnockoutShape at endpoints!
            TargetOverride {
                target: FrameTarget::DiagramConnectorLabel {
                    id: "d".to_owned(),
                    connector_index: 1,
                    branch_index: None,
                    label_index: 0,
                },
                opacity: Some(0.5),
                transform: None,
                wipe: None,
                stroke_reveal: None,
            },
        ],
        ..Default::default()
    };
    let knockout_to = FrameState {
        overrides: vec![TargetOverride {
            target: FrameTarget::DiagramConnectorLabel {
                id: "d".to_owned(),
                connector_index: 1,
                branch_index: None,
                label_index: 0,
            },
            opacity: Some(0.5),
            transform: None,
            wipe: None,
            stroke_reveal: None,
        }],
        ..Default::default()
    };

    // Exact endpoint parity including resting LabelKnockoutShape!
    let rest_0 = sess.render_frame(&page_id("p1"), Some(&hide_from)).unwrap();
    let rest_1 = sess
        .render_frame(&page_id("p2"), Some(&knockout_to))
        .unwrap();
    assert_eq!(
        sess.render_transition(
            &page_id("p1"),
            &page_id("p2"),
            &TransitionSpec {
                kind: TransitionKind::Morph {
                    exclude: Vec::new(),
                    pairs: Vec::new(),
                },
                progress: 0.0,
                from_state: Some(hide_from.clone()),
                to_state: Some(knockout_to.clone()),
            },
        )
        .unwrap()
        .pixels(),
        rest_0.pixels(),
        "p=0.0 must match render_frame (including resting LabelKnockoutShape) bit-for-bit"
    );
    assert_eq!(
        sess.render_transition(
            &page_id("p1"),
            &page_id("p2"),
            &TransitionSpec {
                kind: TransitionKind::Morph {
                    exclude: Vec::new(),
                    pairs: Vec::new(),
                },
                progress: 1.0,
                from_state: Some(hide_from.clone()),
                to_state: Some(knockout_to.clone()),
            },
        )
        .unwrap()
        .pixels(),
        rest_1.pixels(),
        "p=1.0 must match render_frame (including resting LabelKnockoutShape) bit-for-bit"
    );

    let mid_hidden = sess
        .render_transition(
            &page_id("p1"),
            &page_id("p2"),
            &TransitionSpec {
                kind: TransitionKind::Morph {
                    exclude: Vec::new(),
                    pairs: Vec::new(),
                },
                progress: 0.5,
                from_state: Some(hide_from),
                to_state: Some(knockout_to),
            },
        )
        .unwrap();
    assert_all_opaque(&mid_hidden);
    // At p=0.5, hidden Edge 0 MUST track gliding anchors to y = 75 (50% red `[255, 128, 128]`),
    // NOT stay frozen at y=115!
    let tracked_px = pixel_at(&mid_hidden, 130, 75);
    assert!(
        tracked_px[0] > 245
            && (i32::from(tracked_px[1]) - 128).abs() <= 8
            && (i32::from(tracked_px[2]) - 128).abs() <= 8,
        "hidden connector must fade 0->1 while tracking gliding anchors at y=75, got {tracked_px:?}"
    );
    assert_eq!(
        pixel_at(&mid_hidden, 130, 115),
        [255, 255, 255, 255],
        "hidden connector must not leave static ghost ink at y=115"
    );

    // 2. Partial visible `stroke_reveal: 0.5` on Edge 0 routes ONLY Edge 0 to tight-bbox endpoint
    //    `/ 256` crossfade while anchored boxes `a` & `b` STILL morph vectorially to midpoint y=60..90!
    let partial_sr = FrameState {
        overrides: vec![TargetOverride {
            target: FrameTarget::DiagramConnector {
                id: "d".to_owned(),
                index: 0,
            },
            opacity: None,
            transform: None,
            wipe: None,
            stroke_reveal: Some(StrokeReveal {
                progress: 0.5,
                fill_mode: None,
                order: None,
            }),
        }],
        ..Default::default()
    };
    let mid_partial = sess
        .render_transition(
            &page_id("p1"),
            &page_id("p2"),
            &TransitionSpec {
                kind: TransitionKind::Morph {
                    exclude: Vec::new(),
                    pairs: Vec::new(),
                },
                progress: 0.5,
                from_state: Some(partial_sr),
                to_state: None,
            },
        )
        .unwrap();
    assert_all_opaque(&mid_partial);
    // Anchored box `a` still morphed vectorially to y=60..90 (solid opaque green `#16a34a`,
    // NOT faded at y=20 or y=100!):
    let box_a_mid = pixel_at(&mid_partial, 40, 75);
    assert!(
        box_a_mid[1] > 150 && box_a_mid[0] < 40,
        "anchored box `a` must continue morphing vectorially even when Edge 0 has partial stroke_reveal, got {box_a_mid:?}"
    );
    // Meanwhile Edge 0 fell back to endpoint `/ 256` crossfade: left half of A's resting y=35
    // (x=80, inside 0..50% reveal) has 50% red ink, while right half of A's resting y=35
    // (x=180, beyond 50% reveal) is pure white!
    let rev_left = pixel_at(&mid_partial, 80, 35);
    let rev_right = pixel_at(&mid_partial, 180, 35);
    assert!(
        rev_left[0] > 245 && rev_left[1] < 160,
        "partial stroke_reveal fallback must render revealed left half at y=35, got {rev_left:?}"
    );
    assert_eq!(
        rev_right,
        [255, 255, 255, 255],
        "partial stroke_reveal fallback must keep unrevealed right half at y=35 white"
    );
    // And B's resting y=115 is crossfaded at 50% red across the full span!
    let b_full = pixel_at(&mid_partial, 180, 115);
    assert!(
        b_full[0] > 245 && (i32::from(b_full[1]) - 128).abs() <= 8,
        "partial stroke_reveal fallback must crossfade endpoint B at y=115, got {b_full:?}"
    );

    // 3. Dimmed connector (`0.25 -> 1.0` -> `0.625` at p=0.5) + pure translation (`translate_y: +20`
    //    on from_state -> shifted y_a = 35+20 = 55 -> midpoint y = (55 + 115)/2 = 85)!
    let dim_shift_from = FrameState {
        overrides: vec![TargetOverride {
            target: FrameTarget::DiagramConnector {
                id: "d".to_owned(),
                index: 0,
            },
            opacity: Some(0.25),
            transform: Some(Transform2D {
                translate_y: 20.0,
                ..Default::default()
            }),
            wipe: None,
            stroke_reveal: None,
        }],
        ..Default::default()
    };
    let mid_dim_shift = sess
        .render_transition(
            &page_id("p1"),
            &page_id("p2"),
            &TransitionSpec {
                kind: TransitionKind::Morph {
                    exclude: Vec::new(),
                    pairs: Vec::new(),
                },
                progress: 0.5,
                from_state: Some(dim_shift_from),
                to_state: None,
            },
        )
        .unwrap();
    // At y=85, 0.625 red over white = [255, round(0.375*255)=96, 96, 255]!
    let ds_px = pixel_at(&mid_dim_shift, 130, 85);
    assert!(
        ds_px[0] > 245
            && (i32::from(ds_px[1]) - 96).abs() <= 8
            && (i32::from(ds_px[2]) - 96).abs() <= 8,
        "dimmed+translated connector must interpolate opacity 0.25->1.0 (0.625 -> [255,96,96]) at y=85, got {ds_px:?}"
    );

    // 4. Non-unit scale (`scale_x: 1.5`) on Edge 0 routes ONLY Edge 0 to tight-bbox endpoint
    //    crossfade while anchored box `a` continues morphing vectorially!
    let scale_edge = FrameState {
        overrides: vec![TargetOverride {
            target: FrameTarget::DiagramConnector {
                id: "d".to_owned(),
                index: 0,
            },
            opacity: None,
            transform: Some(Transform2D {
                scale_x: 1.5,
                ..Default::default()
            }),
            wipe: None,
            stroke_reveal: None,
        }],
        ..Default::default()
    };
    let mid_scale = sess
        .render_transition(
            &page_id("p1"),
            &page_id("p2"),
            &TransitionSpec {
                kind: TransitionKind::Morph {
                    exclude: Vec::new(),
                    pairs: Vec::new(),
                },
                progress: 0.5,
                from_state: Some(scale_edge),
                to_state: None,
            },
        )
        .unwrap();
    let box_a_vec = pixel_at(&mid_scale, 40, 75);
    assert!(
        box_a_vec[1] > 150 && box_a_vec[0] < 40,
        "anchored box `a` must stay vector when Edge 0 has non-unit scale, got {box_a_vec:?}"
    );
    // Scaled Edge 0 fell back to endpoint crossfade at y=35 & y=115, leaving midpoint y=75 clean white!
    assert_eq!(
        pixel_at(&mid_scale, 130, 75),
        [255, 255, 255, 255],
        "non-unit scaled Edge 0 must crossfade at resting endpoints rather than morphing to y=75"
    );
}

#[test]
fn bus_one_sided_hidden_zero_matched_branches_monotonic_trunk_opacity() {
    let fonts = latin_fonts();
    let images = ImageAssets::new();

    // Unique `from.anchor == "root"` matches across pages, while the branch target anchor changes
    // (`t_a` on p1 -> `t_b` on p2), leaving ZERO matched branches.
    // Trunk runs vertically at x=120 from y=34 down to bar_y=77; probe midpoint (120, 55).
    let make_bus_page = |target_x: f32, target_anchor: &str| {
        json!({
            "type": "diagram",
            "id": "d",
            "child": {
                "type": "layer",
                "children": [
                    placed_box(100.0, 10.0, 40.0, 24.0, "#cbd5e1", None, Some("root")),
                    placed_box(target_x, 120.0, 40.0, 24.0, "#cbd5e1", None, Some(target_anchor))
                ]
            },
            "connectors": [{
                "type": "bus",
                "from": { "anchor": "root", "side": "bottom" },
                "branches": [{
                    "to": { "anchor": target_anchor, "side": "top" }
                }],
                "stroke": { "weight": 6.0, "color": "#ff0000" }
            }]
        })
    };

    let doc = two_page_doc(
        240.0,
        180.0,
        make_bus_page(30.0, "t_a"),
        make_bus_page(170.0, "t_b"),
    );
    let comp = compile(&doc.to_string(), &fonts, &images).unwrap();
    assert!(!comp.has_errors(), "{:?}", comp.diagnostics());
    let mut sess = comp
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.0 },
        })
        .unwrap();

    // Beat-0 `draw` hides the Bus via `stroke_reveal: 0.0`.
    let hide_bus = FrameState {
        overrides: vec![TargetOverride {
            target: FrameTarget::DiagramConnector {
                id: "d".to_owned(),
                index: 0,
            },
            opacity: None,
            transform: None,
            wipe: None,
            stroke_reveal: Some(StrokeReveal {
                progress: 0.0,
                fill_mode: None,
                order: None,
            }),
        }],
        ..Default::default()
    };

    // 1. Exiting one-sided hidden Bus (`hidden_b == true`):
    //    Trunk opacity must decay monotonically across p = 0.64 -> 0.65 and be pure background
    //    white at p = 0.65 (NOT flashing back up to 35% opacity!).
    let exit_steps = [0.0_f32, 0.20, 0.50, 0.64, 0.65, 0.66, 0.70, 0.85, 1.0];
    let mut prev_redness = u8::MAX;
    for p in exit_steps {
        let frame = sess
            .render_transition(
                &page_id("p1"),
                &page_id("p2"),
                &TransitionSpec {
                    kind: TransitionKind::Morph {
                        exclude: Vec::new(),
                        pairs: Vec::new(),
                    },
                    progress: p,
                    from_state: None,
                    to_state: Some(hide_bus.clone()),
                },
            )
            .unwrap();
        assert_all_opaque(&frame);
        let px = pixel_at(&frame, 120, 55);
        let redness = 255_u8.saturating_sub(px[1]);
        assert!(
            redness <= prev_redness,
            "exiting one-sided hidden Bus trunk must decay monotonically at p={p}: redness {redness} > prev {prev_redness} (px={px:?})"
        );
        if p >= 0.65 {
            assert_eq!(
                px,
                [255, 255, 255, 255],
                "exiting one-sided hidden Bus trunk at p={p} must be pure background white (zero 35% fallback flash), got {px:?}"
            );
        }
        prev_redness = redness;
    }

    // 2. Entering one-sided hidden Bus (`hidden_a == true`):
    //    Trunk opacity must rise monotonically across p = 0.35 -> 0.36 and remain pure background
    //    white through p = 0.35 (NOT ramping to 35% at p = 0.35 and dropping to 1.5% at p = 0.36!).
    let enter_steps = [0.0_f32, 0.15, 0.30, 0.35, 0.36, 0.50, 0.80, 1.0];
    let mut prev_redness = 0_u8;
    for p in enter_steps {
        let frame = sess
            .render_transition(
                &page_id("p1"),
                &page_id("p2"),
                &TransitionSpec {
                    kind: TransitionKind::Morph {
                        exclude: Vec::new(),
                        pairs: Vec::new(),
                    },
                    progress: p,
                    from_state: Some(hide_bus.clone()),
                    to_state: None,
                },
            )
            .unwrap();
        assert_all_opaque(&frame);
        let px = pixel_at(&frame, 120, 55);
        let redness = 255_u8.saturating_sub(px[1]);
        assert!(
            redness >= prev_redness,
            "entering one-sided hidden Bus trunk must rise monotonically at p={p}: redness {redness} < prev {prev_redness} (px={px:?})"
        );
        if p <= 0.35 {
            assert_eq!(
                px,
                [255, 255, 255, 255],
                "entering one-sided hidden Bus trunk at p={p} must stay pure background white (zero 35% fallback flash), got {px:?}"
            );
        }
        prev_redness = redness;
    }
}

#[test]
fn one_sided_clip_box_wrapping_diagram_with_overflowing_connector_and_label() {
    let fonts = latin_fonts();
    let images = ImageAssets::new();

    // 1. Resting overflowing connector (thick stroke + arrowhead along bottom boundary of Diagram)
    //    wrapped in a one-sided unmatched `box(clip: true)`:
    //    - `box(width: 160, height: 70, clip: true)` sits at (40, 20) -> covers x=40..200, y=20..90.
    //    - Diagram `d` has `laid_out.rect == (40, 20, 160x70)`, tightly contained inside `box`!
    //    - Anchors `a` (50..80, 60..90) and `b` (160..190, 60..90) have a horizontal edge at
    //      `at: 1.0` -> centerline sits right at y=90 (zero Pass 3 OVERFLOW!), while the 16pt
    //      stroke (y=82..98) and triangle arrowhead protrude below y=90!
    //    - Page 1 wraps `d` in unmatched `box(clip: true)`; Page 2 has `d` unclipped.
    let make_resting_diagram = || {
        json!({
            "type": "diagram",
            "id": "d",
            "child": {
                "type": "box",
                "width": 160.0,
                "height": 70.0,
                "child": {
                    "type": "layer",
                    "children": [
                        placed_box(10.0, 40.0, 30.0, 30.0, "#16a34a", None, Some("a")),
                        placed_box(120.0, 40.0, 30.0, 30.0, "#16a34a", None, Some("b"))
                    ]
                }
            },
            "connectors": [{
                "type": "edge",
                "from": { "anchor": "a", "side": "right", "at": 1.0 },
                "to": { "anchor": "b", "side": "left", "at": 1.0 },
                "stroke": { "weight": 16.0, "color": "#ff0000" },
                "endArrow": "triangle"
            }]
        })
    };

    let page_clipped = json!({
        "type": "layer",
        "children": [{
            "inset": { "top": 20.0, "right": 0.0, "bottom": 0.0, "left": 40.0 },
            "node": {
                "type": "box",
                "width": 160.0,
                "height": 70.0,
                "clip": true,
                "child": make_resting_diagram()
            }
        }]
    });
    let page_unclipped = json!({
        "type": "layer",
        "children": [{
            "inset": { "top": 20.0, "right": 0.0, "bottom": 0.0, "left": 40.0 },
            "node": make_resting_diagram()
        }]
    });

    let doc = two_page_doc(240.0, 180.0, page_clipped, page_unclipped);
    let comp = compile(&doc.to_string(), &fonts, &images).unwrap();
    assert!(!comp.has_errors(), "{:?}", comp.diagnostics());
    let mut sess = comp
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.0 },
        })
        .unwrap();

    // Resting p1 clips everything below y=90; resting p2 shows bright red protruding stroke at (120, 95).
    let rest_p1 = sess.render_frame(&page_id("p1"), None).unwrap();
    let rest_p2 = sess.render_frame(&page_id("p2"), None).unwrap();
    assert_eq!(pixel_at(&rest_p1, 120, 95), [255, 255, 255, 255]);
    assert_eq!(pixel_at(&rest_p2, 120, 95), [255, 0, 0, 255]);

    // Forward (`p1` clipped -> `p2` unclipped):
    // - At p = 0.01: protruding stroke at (120, 95) MUST remain strictly clipped to pure white!
    let f_001 = sess
        .render_transition(
            &page_id("p1"),
            &page_id("p2"),
            &TransitionSpec {
                kind: TransitionKind::Morph {
                    exclude: Vec::new(),
                    pairs: Vec::new(),
                },
                progress: 0.01,
                from_state: None,
                to_state: None,
            },
        )
        .unwrap();
    assert_eq!(
        pixel_at(&f_001, 120, 95),
        [255, 255, 255, 255],
        "protruding connector stroke at (120,95) must stay strictly clipped at p=0.01 (no clip pop!)"
    );

    // - At p = 0.50 and p = 0.99: clip expands open and reveals red stroke at (120, 95)!
    let f_050 = sess
        .render_transition(
            &page_id("p1"),
            &page_id("p2"),
            &TransitionSpec {
                kind: TransitionKind::Morph {
                    exclude: Vec::new(),
                    pairs: Vec::new(),
                },
                progress: 0.5,
                from_state: None,
                to_state: None,
            },
        )
        .unwrap();
    let f_099 = sess
        .render_transition(
            &page_id("p1"),
            &page_id("p2"),
            &TransitionSpec {
                kind: TransitionKind::Morph {
                    exclude: Vec::new(),
                    pairs: Vec::new(),
                },
                progress: 0.99,
                from_state: None,
                to_state: None,
            },
        )
        .unwrap();
    let mid_px = pixel_at(&f_050, 120, 95);
    assert!(
        mid_px[0] > 240 && mid_px[1] < 15 && mid_px[2] < 15,
        "expanding clip at p=0.5 must reveal protruding stroke at (120,95), got {mid_px:?}"
    );
    let end_px = pixel_at(&f_099, 120, 95);
    assert!(
        end_px[0] > 240 && end_px[1] < 15 && end_px[2] < 15,
        "nearly unclipped diagram at p=0.99 must reveal protruding stroke at (120,95), got {end_px:?}"
    );

    // Reverse (`p2` unclipped -> `p1` clipped):
    // - At p = 0.99: clip must crop (120, 95) back to pure white!
    let rev_099 = sess
        .render_transition(
            &page_id("p2"),
            &page_id("p1"),
            &TransitionSpec {
                kind: TransitionKind::Morph {
                    exclude: Vec::new(),
                    pairs: Vec::new(),
                },
                progress: 0.99,
                from_state: None,
                to_state: None,
            },
        )
        .unwrap();
    assert_eq!(
        pixel_at(&rev_099, 120, 95),
        [255, 255, 255, 255],
        "reverse one-sided clip at p=0.99 must crop protruding stroke at (120,95) to pure white"
    );

    // 2. Connector fully INSIDE `box(clip: true)` while an unmatched connector label (pushed
    //    65pt downward via `FrameTarget::DiagramConnectorLabel` transform) AND a connector
    //    (pushed 65pt downward via `FrameTarget::DiagramConnector` transform) protrude past
    //    `box.rect` bottom y=90:
    //    - Both must remain strictly clipped at p=0.01 (no clip pop!) and the matched translated
    //      connector must smoothly expand open across p=0.5 -> p=0.99!
    let label_diagram_a = json!({
        "type": "diagram",
        "id": "d",
        "child": {
            "type": "box",
            "width": 160.0,
            "height": 70.0,
            "child": {
                "type": "layer",
                "children": [
                    placed_box(10.0, 20.0, 30.0, 30.0, "#16a34a", None, Some("a")),
                    placed_box(120.0, 20.0, 30.0, 30.0, "#16a34a", None, Some("b"))
                ]
            }
        },
        "connectors": [{
            "type": "edge",
            "from": { "anchor": "a", "side": "right" },
            "to": { "anchor": "b", "side": "left" },
            "stroke": { "weight": 8.0, "color": "#0000ff" },
            "labels": [{
                "at": 0.5,
                "node": pill_label("OUT", "#ff0000", None)
            }]
        }]
    });
    let label_diagram_b = json!({
        "type": "diagram",
        "id": "d",
        "child": {
            "type": "box",
            "width": 160.0,
            "height": 70.0,
            "child": {
                "type": "layer",
                "children": [
                    placed_box(10.0, 20.0, 30.0, 30.0, "#16a34a", None, Some("a")),
                    placed_box(120.0, 20.0, 30.0, 30.0, "#16a34a", None, Some("b"))
                ]
            }
        },
        "connectors": [{
            "type": "edge",
            "from": { "anchor": "a", "side": "right" },
            "to": { "anchor": "b", "side": "left" },
            "stroke": { "weight": 8.0, "color": "#0000ff" }
        }]
    });
    let lbl_page_a = json!({
        "type": "layer",
        "children": [{
            "inset": { "top": 20.0, "right": 0.0, "bottom": 0.0, "left": 40.0 },
            "node": {
                "type": "box",
                "width": 160.0,
                "height": 70.0,
                "clip": true,
                "child": label_diagram_a
            }
        }]
    });
    let lbl_page_b = json!({
        "type": "layer",
        "children": [{
            "inset": { "top": 20.0, "right": 0.0, "bottom": 0.0, "left": 40.0 },
            "node": label_diagram_b
        }]
    });
    let doc_lbl = two_page_doc(240.0, 180.0, lbl_page_a, lbl_page_b);
    let comp_lbl = compile(&doc_lbl.to_string(), &fonts, &images).unwrap();
    assert!(!comp_lbl.has_errors(), "{:?}", comp_lbl.diagnostics());
    let mut sess_lbl = comp_lbl
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.0 },
        })
        .unwrap();

    // Case 2a: ONLY the unmatched label pill is translated +65pt down to y=120 (connector stays
    // strictly inside y=55 < 90). At p=0.01 the protruding label MUST stay clipped to pure white!
    let shift_label_only = FrameState {
        overrides: vec![TargetOverride {
            target: FrameTarget::DiagramConnectorLabel {
                id: "d".to_owned(),
                connector_index: 0,
                branch_index: None,
                label_index: 0,
            },
            opacity: None,
            transform: Some(Transform2D {
                translate_y: 65.0,
                ..Default::default()
            }),
            wipe: None,
            stroke_reveal: None,
        }],
        ..Default::default()
    };
    let lbl_001 = sess_lbl
        .render_transition(
            &page_id("p1"),
            &page_id("p2"),
            &TransitionSpec {
                kind: TransitionKind::Morph {
                    exclude: Vec::new(),
                    pairs: Vec::new(),
                },
                progress: 0.01,
                from_state: Some(shift_label_only),
                to_state: None,
            },
        )
        .unwrap();
    assert_eq!(
        pixel_at(&lbl_001, 120, 120),
        [255, 255, 255, 255],
        "unmatched protruding connector label at (120,120) must stay strictly clipped at p=0.01 (no clip pop!)"
    );

    // Case 2b: Connector translated +85pt down to y=140 on both pages (50pt below y=90):
    // - p = 0.01: strictly clipped to pure white at (120, 140)
    // - p = 0.50: clip bottom expanded halfway (~y=117) -> still white at (120, 140)
    // - p = 0.99: clip expanded past y=140 -> bright blue connector visible at (120, 140)!
    let shift_conn = FrameState {
        overrides: vec![TargetOverride {
            target: FrameTarget::DiagramConnector {
                id: "d".to_owned(),
                index: 0,
            },
            opacity: None,
            transform: Some(Transform2D {
                translate_y: 85.0,
                ..Default::default()
            }),
            wipe: None,
            stroke_reveal: None,
        }],
        ..Default::default()
    };
    let conn_001 = sess_lbl
        .render_transition(
            &page_id("p1"),
            &page_id("p2"),
            &TransitionSpec {
                kind: TransitionKind::Morph {
                    exclude: Vec::new(),
                    pairs: Vec::new(),
                },
                progress: 0.01,
                from_state: Some(shift_conn.clone()),
                to_state: Some(shift_conn.clone()),
            },
        )
        .unwrap();
    let conn_050 = sess_lbl
        .render_transition(
            &page_id("p1"),
            &page_id("p2"),
            &TransitionSpec {
                kind: TransitionKind::Morph {
                    exclude: Vec::new(),
                    pairs: Vec::new(),
                },
                progress: 0.5,
                from_state: Some(shift_conn.clone()),
                to_state: Some(shift_conn.clone()),
            },
        )
        .unwrap();
    let conn_099 = sess_lbl
        .render_transition(
            &page_id("p1"),
            &page_id("p2"),
            &TransitionSpec {
                kind: TransitionKind::Morph {
                    exclude: Vec::new(),
                    pairs: Vec::new(),
                },
                progress: 0.99,
                from_state: Some(shift_conn.clone()),
                to_state: Some(shift_conn),
            },
        )
        .unwrap();
    assert_eq!(
        pixel_at(&conn_001, 120, 140),
        [255, 255, 255, 255],
        "translated protruding connector at (120,140) must stay clipped at p=0.01"
    );
    assert_eq!(
        pixel_at(&conn_050, 120, 140),
        [255, 255, 255, 255],
        "translated protruding connector at (120,140) must stay clipped halfway through clip expansion at p=0.5"
    );
    let conn_end_px = pixel_at(&conn_099, 120, 140);
    assert!(
        conn_end_px[2] > 240 && conn_end_px[0] < 15 && conn_end_px[1] < 15,
        "translated protruding connector at (120,140) must expand open to blue by p=0.99, got {conn_end_px:?}"
    );
}

#[test]
fn morph_pair_overrides_scenario_4_cross_id_diagram_and_one_sided_phase2_exclude() {
    let fonts = latin_fonts();
    let images = ImageAssets::new();
    let box_node = |id: Option<&str>, anchor: &str, left: f64, top: f64, fill: &str| {
        let mut node = json!({
            "type": "box",
            "anchor": anchor,
            "width": 44.0,
            "height": 24.0,
            "fill": { "type": "solid", "color": fill }
        });
        if let Some(eid) = id
            && let Some(obj) = node.as_object_mut()
        {
            obj.insert("id".to_owned(), json!(eid));
        }
        json!({
            "inset": { "top": top, "right": 0.0, "bottom": 0.0, "left": left },
            "node": node
        })
    };
    let lbl_node = |id: Option<&str>, fill: &str| {
        let mut node = json!({
            "type": "box",
            "width": 24.0,
            "height": 12.0,
            "fill": { "type": "solid", "color": fill }
        });
        if let Some(eid) = id
            && let Some(obj) = node.as_object_mut()
        {
            obj.insert("id".to_owned(), json!(eid));
        }
        node
    };

    let spec = json!({
        "defaultPageSize": { "width": 280.0, "height": 160.0 },
        "themes": diagram_themes(),
        "defaultTheme": "light",
        "pages": [
            {
                "type": "page",
                "id": "p1",
                "fill": { "type": "solid", "color": "#ffffff" },
                "root": {
                    "type": "box",
                    "width": 280.0,
                    "height": 160.0,
                    "child": {
                        "type": "diagram",
                        "id": "arch-a",
                        "child": {
                            "type": "layer",
                            "children": [
                                box_node(Some("only-from-anchor"), "src", 16.0, 20.0, "#dc2626"),
                                box_node(None, "dst", 210.0, 20.0, "#2563eb"),
                                box_node(None, "mid", 110.0, 110.0, "#16a34a")
                            ]
                        },
                        "connectors": [{
                            "type": "edge",
                            "from": { "anchor": "src", "side": "right" },
                            "to": { "anchor": "dst", "side": "left" },
                            "route": { "type": "straight" },
                            "stroke": { "weight": 2.0, "color": "#111827" },
                            "labels": [
                                { "at": 0.35, "offset": { "x": 0.0, "y": 12.0 }, "node": lbl_node(Some("only-from-lbl"), "#f97316") },
                                { "at": 0.65, "offset": { "x": 0.0, "y": 12.0 }, "node": lbl_node(None, "#06b6d4") }
                            ]
                        }]
                    }
                }
            },
            {
                "type": "page",
                "id": "p2",
                "fill": { "type": "solid", "color": "#ffffff" },
                "root": {
                    "type": "box",
                    "width": 280.0,
                    "height": 160.0,
                    "child": {
                        "type": "diagram",
                        "id": "arch-b",
                        "child": {
                            "type": "layer",
                            "children": [
                                box_node(None, "src", 16.0, 60.0, "#dc2626"),
                                box_node(Some("only-to-anchor"), "dst", 210.0, 60.0, "#2563eb"),
                                box_node(None, "mid", 150.0, 110.0, "#16a34a")
                            ]
                        },
                        "connectors": [{
                            "type": "edge",
                            "from": { "anchor": "src", "side": "right" },
                            "to": { "anchor": "dst", "side": "left" },
                            "route": { "type": "straight" },
                            "stroke": { "weight": 2.0, "color": "#111827" },
                            "labels": [
                                { "at": 0.35, "offset": { "x": 0.0, "y": 12.0 }, "node": lbl_node(None, "#f97316") },
                                { "at": 0.65, "offset": { "x": 0.0, "y": 12.0 }, "node": lbl_node(None, "#06b6d4") }
                            ]
                        }]
                    }
                }
            }
        ]
    });

    let compiled = compile(&spec.to_string(), &fonts, &images).unwrap();
    assert!(!compiled.has_errors(), "{:?}", compiled.diagnostics());
    let doc = compiled.doc();
    let layout = compiled.layout();

    let diag_a_id = doc.pages[0].node_by_element_id["arch-a"];
    let diag_b_id = doc.pages[1].node_by_element_id["arch-b"];
    let BoundNode::Diagram(diag_a) = &doc.node(diag_a_id).unwrap().kind else {
        panic!("expected diagram a");
    };
    let BoundNode::Diagram(diag_b) = &doc.node(diag_b_id).unwrap().kind else {
        panic!("expected diagram b");
    };
    let LaidOutNodeKind::Diagram(laid_a) = &layout.node(diag_a_id).unwrap().kind else {
        panic!("expected laid diagram a");
    };
    let LaidOutNodeKind::Diagram(laid_b) = &layout.node(diag_b_id).unwrap().kind else {
        panic!("expected laid diagram b");
    };
    let (
        LaidOutConnector::Edge {
            label_nodes: lbls_a,
            ..
        },
        LaidOutConnector::Edge {
            label_nodes: lbls_b,
            ..
        },
    ) = (&laid_a.connectors[0], &laid_b.connectors[0])
    else {
        panic!("expected edge connectors");
    };

    // 1. Pairing `arch-a -> arch-b` activates Phase 2 DiagramScoped pairing for all 3 anchors + 2 labels.
    let ov_pair_only = validate_morph_overrides(
        doc,
        0,
        1,
        &[],
        &[MorphPair {
            from: "arch-a".to_owned(),
            to: "arch-b".to_owned(),
        }],
    )
    .unwrap();
    let topo_full = MorphTopology::build(doc, 0, 1, &ov_pair_only);
    assert_eq!(
        topo_full.pairs.len(),
        6,
        "1 diagram + 3 anchors + 2 labels should pair"
    );
    let expected_scope = MorphPairOrigin::DiagramScoped {
        from_diagram: diag_a_id,
        to_diagram: diag_b_id,
    };
    assert!(topo_full.pairs.iter().any(|p| p.from_node == diag_a_id
        && p.to_node == diag_b_id
        && p.origin == MorphPairOrigin::ExplicitPair));
    for anchor in ["src", "dst", "mid"] {
        assert!(
            topo_full
                .pairs
                .iter()
                .any(|p| p.from_node == diag_a.anchors[anchor]
                    && p.to_node == diag_b.anchors[anchor]
                    && p.origin == expected_scope)
        );
    }
    for i in 0..2 {
        assert!(topo_full.pairs.iter().any(|p| p.from_node == lbls_a[i]
            && p.to_node == lbls_b[i]
            && p.origin == expected_scope));
    }
    let resolved_full =
        resolve_morph_frame_for_test(doc, layout, &topo_full, 0, 1, None, None).unwrap();
    assert_eq!(
        resolved_full.actors_by_to_node[&diag_b_id].mode,
        MorphActorMode::Diagram
    );

    // 2. Excluding one-sided named anchors/labels validates cleanly and blocks ONLY those Phase 2 pairs.
    let ov_blocked = validate_morph_overrides(
        doc,
        0,
        1,
        &[
            "only-from-anchor".to_owned(),
            "only-to-anchor".to_owned(),
            "only-from-lbl".to_owned(),
        ],
        &[MorphPair {
            from: "arch-a".to_owned(),
            to: "arch-b".to_owned(),
        }],
    )
    .unwrap();
    let topo_blocked = MorphTopology::build(doc, 0, 1, &ov_blocked);
    assert_eq!(
        topo_blocked.pairs.len(),
        3,
        "only arch-a->arch-b + mid + label 1 should remain paired"
    );
    assert!(!topo_blocked.from_matched.contains(&diag_a.anchors["src"]));
    assert!(!topo_blocked.to_matched.contains(&diag_b.anchors["dst"]));
    assert!(!topo_blocked.from_matched.contains(&lbls_a[0]));
    assert!(
        topo_blocked
            .pairs
            .iter()
            .any(|p| p.from_node == diag_a.anchors["mid"]
                && p.to_node == diag_b.anchors["mid"]
                && p.origin == expected_scope)
    );
    assert!(
        topo_blocked.pairs.iter().any(|p| p.from_node == lbls_a[1]
            && p.to_node == lbls_b[1]
            && p.origin == expected_scope)
    );

    // 3. Pixel proof: at p=0.5, when `src` (y=20 -> y=60) is paired, midpoint y=40..64 paints solid red at (30, 52);
    //    when `only-from-anchor` is excluded, `src` cross-fades in place instead of gliding through y=48..56!
    let mut sess = compiled
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.0 },
        })
        .unwrap();
    let mid_paired = sess
        .render_transition(
            &page_id("p1"),
            &page_id("p2"),
            &TransitionSpec {
                kind: TransitionKind::Morph {
                    exclude: Vec::new(),
                    pairs: vec![MorphPair {
                        from: "arch-a".to_owned(),
                        to: "arch-b".to_owned(),
                    }],
                },
                progress: 0.5,
                from_state: None,
                to_state: None,
            },
        )
        .unwrap();
    let mid_blocked = sess
        .render_transition(
            &page_id("p1"),
            &page_id("p2"),
            &TransitionSpec {
                kind: TransitionKind::Morph {
                    exclude: vec![
                        "only-from-anchor".to_owned(),
                        "only-to-anchor".to_owned(),
                        "only-from-lbl".to_owned(),
                    ],
                    pairs: vec![MorphPair {
                        from: "arch-a".to_owned(),
                        to: "arch-b".to_owned(),
                    }],
                },
                progress: 0.5,
                from_state: None,
                to_state: None,
            },
        )
        .unwrap();
    let px_paired = pixel_at(&mid_paired, 30, 52);
    let px_blocked = pixel_at(&mid_blocked, 30, 52);
    assert!(
        px_paired[0] > 200 && px_paired[1] < 50 && px_paired[2] < 50,
        "paired src should glide solidly through y=52, got {px_paired:?}"
    );
    assert_eq!(
        px_blocked,
        [255, 255, 255, 255],
        "excluded src must not glide through y=52 (should stay white gap between y=20..44 and y=60..84), got {px_blocked:?}"
    );

    // 4. Two distinct diagrams on the SAME page paired via `pairs: [{ from: "d1", to: "d2" }]`
    //    must set `same_diag_node = false` (distinct-diagram unmatched alpha_a/alpha_b + connector matching).
    let same_page_two_diags = json!({
        "defaultPageSize": { "width": 280.0, "height": 160.0 },
        "themes": diagram_themes(),
        "defaultTheme": "light",
        "pages": [{
            "type": "page",
            "id": "sp",
            "fill": { "type": "solid", "color": "#ffffff" },
            "root": {
                "type": "layer",
                "children": [
                    {
                        "inset": { "top": 10.0, "right": 0.0, "bottom": 0.0, "left": 10.0 },
                        "node": {
                            "type": "box",
                            "width": 120.0,
                            "height": 140.0,
                            "child": {
                                "type": "diagram",
                                "id": "d1",
                                "child": {
                                    "type": "layer",
                                    "children": [
                                        box_node(None, "src", 8.0, 10.0, "#dc2626"),
                                        box_node(None, "dst", 68.0, 10.0, "#2563eb"),
                                        box_node(None, "only-d1", 8.0, 90.0, "#f59e0b")
                                    ]
                                },
                                "connectors": [{
                                    "type": "edge",
                                    "from": { "anchor": "src", "side": "right" },
                                    "to": { "anchor": "dst", "side": "left" },
                                    "route": { "type": "straight" },
                                    "stroke": { "weight": 2.0, "color": "#111827" }
                                }]
                            }
                        }
                    },
                    {
                        "inset": { "top": 10.0, "right": 0.0, "bottom": 0.0, "left": 150.0 },
                        "node": {
                            "type": "box",
                            "width": 120.0,
                            "height": 140.0,
                            "child": {
                                "type": "diagram",
                                "id": "d2",
                                "child": {
                                    "type": "layer",
                                    "children": [
                                        box_node(None, "src", 8.0, 40.0, "#dc2626"),
                                        box_node(None, "dst", 68.0, 40.0, "#2563eb"),
                                        box_node(None, "only-d2", 68.0, 90.0, "#16a34a")
                                    ]
                                },
                                "connectors": [{
                                    "type": "edge",
                                    "from": { "anchor": "src", "side": "right" },
                                    "to": { "anchor": "dst", "side": "left" },
                                    "route": { "type": "straight" },
                                    "stroke": { "weight": 2.0, "color": "#111827" }
                                }]
                            }
                        }
                    }
                ]
            }
        }]
    });
    let comp_sp = compile(&same_page_two_diags.to_string(), &fonts, &images).unwrap();
    assert!(!comp_sp.has_errors(), "{:?}", comp_sp.diagnostics());
    let doc_sp = comp_sp.doc();
    let layout_sp = comp_sp.layout();
    let ov_sp = validate_morph_overrides(
        doc_sp,
        0,
        0,
        &[],
        &[MorphPair {
            from: "d1".to_owned(),
            to: "d2".to_owned(),
        }],
    )
    .unwrap();
    let topo_sp = MorphTopology::build(doc_sp, 0, 0, &ov_sp);
    let res_sp =
        resolve_morph_frame_for_test(doc_sp, layout_sp, &topo_sp, 0, 0, None, None).unwrap();
    let d2_id = doc_sp.pages[0].node_by_element_id["d2"];
    assert_eq!(
        res_sp.actors_by_to_node[&d2_id].mode,
        MorphActorMode::Diagram
    );
    assert!(
        !res_sp.diagram_plans[&d2_id].child_has_unmatched_ov,
        "distinct same-page paired diagrams (from_node != to_node) must set same_diag_node=false"
    );
    let mut sess_sp = comp_sp
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.0 },
        })
        .unwrap();
    let sp_rest = sess_sp.render_frame(&page_id("sp"), None).unwrap();
    let sp_mid = sess_sp
        .render_transition(
            &page_id("sp"),
            &page_id("sp"),
            &TransitionSpec {
                kind: TransitionKind::Morph {
                    exclude: Vec::new(),
                    pairs: vec![MorphPair {
                        from: "d1".to_owned(),
                        to: "d2".to_owned(),
                    }],
                },
                progress: 0.5,
                from_state: None,
                to_state: None,
            },
        )
        .unwrap();
    assert_ne!(sp_mid.pixels(), sp_rest.pixels());
}
