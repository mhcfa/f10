//! Falsifiable unit and pixel-level raster tests for Increment 4 (`morph-charts-core`),
//! covering Scenarios 1–8 from `docs/specs/drafts/2026-12-29-morph-charts-core.md`.

use f10_fonts::DEFAULT_LATIN_FONTS;
use indexmap::IndexMap;
use serde_json::{Value, json};
use tiny_skia::{Color, Pixmap};

use super::{
    ChartMorphArgs, align_closed_winding, best_cyclic_shift, chart_has_partial_visible_override,
    render_chart_actor, resample_closed_polygon, signed_area,
};
use crate::charts::{
    ChartClipState, ChartCompactMode, ChartPart, ChartPrimitive, ChartRole, ChartScene,
    ChartStroke, ChartTag, ChartTarget, ChartViewport, PathCommand,
};
use crate::compile;
use crate::compiler::emit::frame::{
    FrameState, FrameTarget, MorphPair, StrokeReveal, TargetOverride, Transform2D, TransitionKind,
    TransitionSpec, ValidatedChartOverrides, ValidatedMorphOverrides, ValidatedTargetOverride,
    WipeBounds, WipeReveal, validate_frame_state,
};
use crate::compiler::emit::raster::morph::{
    MorphActorMode, MorphTopology, resolve_morph_frame_for_test,
};
use crate::compiler::emit::raster::paint::{MaskPool, RenderTarget};
use crate::compiler::emit::raster::text::GlyphOutlineCache;
use crate::compiler::emit::{RasterFrame, RasterOptions, RasterSize};
use crate::compiler::inspect::PageSelector;
use crate::compiler::layout::LaidOutNodeKind;
use crate::fonts::FontSet;
use crate::geometry::{Point, Pt, Rect};
use crate::images::ImageAssets;
use crate::spec::{Rgba, StrokeStyle};
use crate::targets::{TargetNodeDetail, TargetNodeKind};

fn latin_fonts() -> FontSet {
    let mut fonts = FontSet::new();
    for bundled in DEFAULT_LATIN_FONTS {
        fonts.register(bundled.bytes).unwrap();
    }
    fonts
}

fn chart_themes() -> Value {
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
                }
            },
            "tableStyles": {},
            "chart": {
                "fontRole": "sans",
                "series": ["#2563eb", "#dc2626", "#16a34a", "#f59e0b"],
                "actualColor": "#2563eb",
                "forecastColor": "#93c5fd",
                "positiveColor": "#16a34a",
                "negativeColor": "#dc2626",
                "mutedBarColor": "#94a3b8",
                "axisColor": "#111827",
                "gridColor": "#d1d5db",
                "labelColor": "#111827",
                "mutedLabelColor": "#6b7280",
                "forecastZoneFill": "#f3f4f6",
                "legendCardFill": "#ffffff",
                "legendCardBorder": "#111827",
                "calloutFill": "#fffbeb",
                "referenceLineColor": "#dc2626",
                "markerHaloColor": "#ffffff",
                "compactThresholds": { "narrowWidth": 150.0, "shortHeight": 90.0 },
                "minPlotSize": { "width": 50.0, "height": 30.0 },
                "typography": {
                    "regular": { "tickSize": 8.0, "axisLabelSize": 8.5, "valueSize": 8.0, "legendSize": 8.0 },
                    "compact": { "tickSize": 7.0, "axisLabelSize": 7.5, "valueSize": 7.0, "legendSize": 7.0 }
                }
            }
        }
    })
}

fn two_page_doc(w: f32, h: f32, root_a: Value, root_b: Value) -> Value {
    json!({
        "defaultPageSize": { "width": w, "height": h },
        "themes": chart_themes(),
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

fn mean_abs_diff(a: &RasterFrame, b: &RasterFrame) -> f64 {
    assert_eq!(a.width(), b.width());
    assert_eq!(a.height(), b.height());
    let mut sum = 0_u64;
    for (&ca, &cb) in a.pixels().iter().zip(b.pixels().iter()) {
        sum += u64::from(ca.abs_diff(cb));
    }
    (sum as f64) / (a.pixels().len() as f64)
}

fn max_channel_diff_in_rect(
    a: &RasterFrame,
    b: &RasterFrame,
    x0: u32,
    y0: u32,
    x1: u32,
    y1: u32,
) -> (u8, u32, u32, [u8; 4], [u8; 4]) {
    assert_eq!(a.width(), b.width());
    assert_eq!(a.height(), b.height());
    let mut best = (0_u8, 0_u32, 0_u32, [0_u8; 4], [0_u8; 4]);
    for y in y0.min(a.height())..y1.min(a.height()) {
        for x in x0.min(a.width())..x1.min(a.width()) {
            let pa = pixel_at(a, x, y);
            let pb = pixel_at(b, x, y);
            let d = pa[0]
                .abs_diff(pb[0])
                .max(pa[1].abs_diff(pb[1]))
                .max(pa[2].abs_diff(pb[2]))
                .max(pa[3].abs_diff(pb[3]));
            if d > best.0 {
                best = (d, x, y, pa, pb);
            }
        }
    }
    best
}

fn find_chart_target_rect(
    compiled: &crate::CompiledDocument,
    page_idx: usize,
    node_id: &str,
    want: &ChartTarget,
) -> Rect {
    let targets = compiled.targets();
    let node = targets.pages[page_idx]
        .nodes
        .iter()
        .find(|n| n.id == node_id && n.kind == TargetNodeKind::Chart)
        .unwrap();
    let Some(TargetNodeDetail::Chart(ct)) = &node.detail else {
        panic!("expected Chart detail");
    };
    ct.targets
        .iter()
        .find(|e| &e.target == want)
        .and_then(|e| e.rect)
        .unwrap_or_else(|| panic!("missing rect for target {want:?} on page {page_idx}"))
}

fn morph_actor_mode_for(
    compiled: &crate::CompiledDocument,
    from_idx: usize,
    to_idx: usize,
    from_state: Option<&FrameState>,
    to_state: Option<&FrameState>,
    element_id: &str,
) -> MorphActorMode {
    let doc = compiled.doc();
    let layout = compiled.layout();
    let topology = MorphTopology::build(doc, from_idx, to_idx, &ValidatedMorphOverrides::default());
    let from_sz = doc.pages[from_idx].size;
    let to_sz = doc.pages[to_idx].size;
    let vf = from_state.map(|st| {
        validate_frame_state(
            doc,
            from_idx,
            (
                f64::from(from_sz.width().get()),
                f64::from(from_sz.height().get()),
            ),
            st,
        )
        .unwrap()
    });
    let vt = to_state.map(|st| {
        validate_frame_state(
            doc,
            to_idx,
            (
                f64::from(to_sz.width().get()),
                f64::from(to_sz.height().get()),
            ),
            st,
        )
        .unwrap()
    });
    let resolved = resolve_morph_frame_for_test(
        doc,
        layout,
        &topology,
        from_idx,
        to_idx,
        vf.as_ref().filter(|fs| !fs.is_resting_fast_path()),
        vt.as_ref().filter(|fs| !fs.is_resting_fast_path()),
    )
    .expect("expected active resolved morph frame");
    let to_node = *doc.pages[to_idx]
        .node_by_element_id
        .get(element_id)
        .unwrap();
    resolved.actors_by_to_node.get(&to_node).unwrap().mode
}

// ============================================================================
// Scenario 1: Eligibility gating, fallback safety, outer clip/opacity, MaskPool
// ============================================================================

#[test]
fn scenario1_eligibility_gating_chart_vs_view_transition() {
    let fonts = latin_fonts();
    let images = ImageAssets::new();

    // Chart with bars + line series with markers + growthArrow mark so we can test all override gates.
    let line_chart = |id: &str| {
        json!({
            "type": "box",
            "width": 320.0,
            "height": 200.0,
            "child": {
                "type": "chart",
                "id": id,
                "spec": {
                    "type": "multiScenarioLines",
                    "categories": ["Q1", "Q2", "Q3"],
                    "series": [{
                        "name": "Base",
                        "values": [20.0, 50.0, 80.0],
                        "marker": "circle",
                        "emphasis": "primary"
                    }],
                    "yLim": [0.0, 100.0],
                    "marks": [{
                        "type": "growthArrow",
                        "startIndex": 0,
                        "endIndex": 2,
                        "startValue": 20.0,
                        "endValue": 80.0,
                        "label": "+300%"
                    }]
                }
            }
        })
    };

    let doc = two_page_doc(360.0, 240.0, line_chart("ch"), line_chart("ch"));
    let compiled = compile(&doc.to_string(), &fonts, &images).unwrap();
    assert!(!compiled.has_errors(), "{:?}", compiled.diagnostics());

    // 1. Resting -> MorphActorMode::Chart
    assert_eq!(
        morph_actor_mode_for(&compiled, 0, 1, None, None, "ch"),
        MorphActorMode::Chart
    );

    // 2. Dimmed Data + dimmed Chrome + pure-translation sub-target -> MorphActorMode::Chart
    let dimmed_and_shifted = FrameState {
        overrides: vec![
            TargetOverride {
                target: FrameTarget::ChartRole {
                    id: "ch".to_owned(),
                    role: ChartRole::Data,
                },
                opacity: Some(0.25),
                transform: Some(Transform2D {
                    translate_x: 6.0,
                    translate_y: -4.0,
                    ..Default::default()
                }),
                wipe: None,
                stroke_reveal: None,
            },
            TargetOverride {
                target: FrameTarget::ChartRole {
                    id: "ch".to_owned(),
                    role: ChartRole::Chrome,
                },
                opacity: Some(0.6),
                transform: None,
                wipe: None,
                stroke_reveal: None,
            },
        ],
        ..Default::default()
    };
    assert_eq!(
        morph_actor_mode_for(&compiled, 0, 1, Some(&dimmed_and_shifted), None, "ch"),
        MorphActorMode::Chart
    );

    // 3. Visibility-first hidden beat-0 tags (even carrying non-unit scale + partial wipe) -> Chart!
    for hidden_ov in [
        TargetOverride {
            target: FrameTarget::ChartRole {
                id: "ch".to_owned(),
                role: ChartRole::Data,
            },
            opacity: Some(0.0),
            transform: Some(Transform2D {
                scale_y: 0.4,
                ..Default::default()
            }),
            wipe: Some(WipeReveal {
                progress: 0.5,
                bounds: WipeBounds::Target,
            }),
            stroke_reveal: None,
        },
        TargetOverride {
            target: FrameTarget::ChartRole {
                id: "ch".to_owned(),
                role: ChartRole::Data,
            },
            opacity: None,
            transform: Some(Transform2D {
                scale_y: 0.0,
                ..Default::default()
            }),
            wipe: Some(WipeReveal {
                progress: 0.5,
                bounds: WipeBounds::PlotBox,
            }),
            stroke_reveal: None,
        },
        TargetOverride {
            target: FrameTarget::ChartRole {
                id: "ch".to_owned(),
                role: ChartRole::Data,
            },
            opacity: None,
            transform: Some(Transform2D {
                scale_x: 0.5,
                ..Default::default()
            }),
            wipe: Some(WipeReveal {
                progress: 0.0,
                bounds: WipeBounds::PlotBox,
            }),
            stroke_reveal: None,
        },
        TargetOverride {
            target: FrameTarget::Chart {
                id: "ch".to_owned(),
                target: ChartTarget::Series { series_index: 0 },
                part: Some(ChartPart::Stroke),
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
    ] {
        let st = FrameState {
            overrides: vec![hidden_ov],
            ..Default::default()
        };
        assert_eq!(
            morph_actor_mode_for(&compiled, 0, 1, None, Some(&st), "ch"),
            MorphActorMode::Chart
        );
    }

    // 4. Hidden GrowthArrow Stroke (opacity: 0) with stroke_reveal: 0.85 hides Arrowhead too -> Chart,
    //    whereas stroke_reveal: 0.92 leaves Arrowhead partially visible -> ViewTransition!
    let ga_hidden_85 = FrameState {
        overrides: vec![TargetOverride {
            target: FrameTarget::Chart {
                id: "ch".to_owned(),
                target: ChartTarget::Mark { mark_index: 0 },
                part: Some(ChartPart::Stroke),
            },
            opacity: Some(0.0),
            transform: None,
            wipe: None,
            stroke_reveal: Some(StrokeReveal {
                progress: 0.85,
                fill_mode: None,
                order: None,
            }),
        }],
        ..Default::default()
    };
    assert_eq!(
        morph_actor_mode_for(&compiled, 0, 1, None, Some(&ga_hidden_85), "ch"),
        MorphActorMode::Chart
    );

    let ga_partial_92 = FrameState {
        overrides: vec![TargetOverride {
            target: FrameTarget::Chart {
                id: "ch".to_owned(),
                target: ChartTarget::Mark { mark_index: 0 },
                part: Some(ChartPart::Stroke),
            },
            opacity: Some(0.0),
            transform: None,
            wipe: None,
            stroke_reveal: Some(StrokeReveal {
                progress: 0.92,
                fill_mode: None,
                order: None,
            }),
        }],
        ..Default::default()
    };
    assert_eq!(
        morph_actor_mode_for(&compiled, 0, 1, None, Some(&ga_partial_92), "ch"),
        MorphActorMode::ViewTransition
    );

    // 5. Partial visible overrides -> MorphActorMode::ViewTransition
    for partial_st in [
        // Node-level non-unit scale
        FrameState {
            overrides: vec![TargetOverride {
                target: FrameTarget::Node {
                    id: "ch".to_owned(),
                },
                opacity: None,
                transform: Some(Transform2D {
                    scale_x: 1.2,
                    ..Default::default()
                }),
                wipe: None,
                stroke_reveal: None,
            }],
            ..Default::default()
        },
        // Visible target wipe 0 < p < 1
        FrameState {
            overrides: vec![TargetOverride {
                target: FrameTarget::ChartRole {
                    id: "ch".to_owned(),
                    role: ChartRole::Data,
                },
                opacity: None,
                transform: None,
                wipe: Some(WipeReveal {
                    progress: 0.5,
                    bounds: WipeBounds::Target,
                }),
                stroke_reveal: None,
            }],
            ..Default::default()
        },
        // Visible plotBox wipe 0 < p < 1
        FrameState {
            overrides: vec![TargetOverride {
                target: FrameTarget::ChartRole {
                    id: "ch".to_owned(),
                    role: ChartRole::Data,
                },
                opacity: None,
                transform: None,
                wipe: Some(WipeReveal {
                    progress: 0.4,
                    bounds: WipeBounds::PlotBox,
                }),
                stroke_reveal: None,
            }],
            ..Default::default()
        },
        // Visible Chrome non-unit scale
        FrameState {
            overrides: vec![TargetOverride {
                target: FrameTarget::ChartRole {
                    id: "ch".to_owned(),
                    role: ChartRole::Chrome,
                },
                opacity: None,
                transform: Some(Transform2D {
                    scale_x: 0.9,
                    ..Default::default()
                }),
                wipe: None,
                stroke_reveal: None,
            }],
            ..Default::default()
        },
        // Visible Series Stroke with 0 < stroke_reveal < 1
        FrameState {
            overrides: vec![TargetOverride {
                target: FrameTarget::Chart {
                    id: "ch".to_owned(),
                    target: ChartTarget::Series { series_index: 0 },
                    part: Some(ChartPart::Stroke),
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
        },
        // Hidden Stroke (opacity: 0) with 0 < stroke_reveal < 1 still leaves paired Marker partial!
        FrameState {
            overrides: vec![TargetOverride {
                target: FrameTarget::Chart {
                    id: "ch".to_owned(),
                    target: ChartTarget::Series { series_index: 0 },
                    part: Some(ChartPart::Stroke),
                },
                opacity: Some(0.0),
                transform: None,
                wipe: None,
                stroke_reveal: Some(StrokeReveal {
                    progress: 0.5,
                    fill_mode: None,
                    order: None,
                }),
            }],
            ..Default::default()
        },
        // Visible Data non-unit scale
        FrameState {
            overrides: vec![TargetOverride {
                target: FrameTarget::Chart {
                    id: "ch".to_owned(),
                    target: ChartTarget::Series { series_index: 0 },
                    part: None,
                },
                opacity: None,
                transform: Some(Transform2D {
                    scale_y: 0.6,
                    ..Default::default()
                }),
                wipe: None,
                stroke_reveal: None,
            }],
            ..Default::default()
        },
    ] {
        assert_eq!(
            morph_actor_mode_for(&compiled, 0, 1, Some(&partial_st), None, "ch"),
            MorphActorMode::ViewTransition
        );
    }

    // 6. Differing-size pages -> ViewTransition
    let mixed_doc = json!({
        "defaultPageSize": { "width": 360.0, "height": 240.0 },
        "themes": chart_themes(),
        "defaultTheme": "light",
        "pages": [
            { "type": "page", "id": "p1", "root": line_chart("ch") },
            { "type": "page", "id": "p2", "size": { "width": 400.0, "height": 240.0 }, "root": line_chart("ch") }
        ]
    });
    let mixed_compiled = compile(&mixed_doc.to_string(), &fonts, &images).unwrap();
    assert_eq!(
        morph_actor_mode_for(&mixed_compiled, 0, 1, None, None, "ch"),
        MorphActorMode::ViewTransition
    );

    // 7. Direct synthetic test: filled+stroked Path under Stroke at stroke_reveal == 0 is NOT hidden
    //    (still paints fill in chart.rs) -> routes to partial=true (ViewTransition).
    let pt = |v: f32| Pt::new("t", v).unwrap();
    let scene_filled_stroke = ChartScene {
        viewport: ChartViewport::new(pt(100.0), pt(100.0)).unwrap(),
        plot_box: Rect::new(Pt::ZERO, Pt::ZERO, pt(100.0), pt(100.0)).unwrap(),
        font_families: Vec::new(),
        primitives: vec![ChartPrimitive::Tagged {
            tag: ChartTag::target(
                ChartTarget::Series { series_index: 0 },
                ChartPart::Stroke,
                None,
            ),
            children: vec![ChartPrimitive::Path {
                commands: vec![
                    crate::charts::PathCommand::MoveTo(Point {
                        x: pt(10.0),
                        y: pt(10.0),
                    }),
                    crate::charts::PathCommand::LineTo(Point {
                        x: pt(80.0),
                        y: pt(10.0),
                    }),
                    crate::charts::PathCommand::LineTo(Point {
                        x: pt(80.0),
                        y: pt(80.0),
                    }),
                    crate::charts::PathCommand::Close,
                ],
                fill: Some(Rgba {
                    r: 255,
                    g: 0,
                    b: 0,
                    a: 255,
                }),
                stroke: Some(ChartStroke {
                    color: Rgba {
                        r: 0,
                        g: 0,
                        b: 0,
                        a: 255,
                    },
                    width: pt(2.0),
                    style: StrokeStyle::Solid,
                }),
            }],
        }],
        zero_baseline: None,
        compact_mode: ChartCompactMode::Regular,
        clip_state: ChartClipState::Unclipped,
        domains: None,
        category_ticks: None,
        legend: None,
        value_labels: None,
        segment_labels: None,
        end_labels: None,
        stacked_area: None,
        polar: None,
        sankey: None,
        treemap: None,
    };
    let mut t_ov = IndexMap::new();
    t_ov.insert(
        (
            ChartTarget::Series { series_index: 0 },
            Some(ChartPart::Stroke),
        ),
        ValidatedTargetOverride {
            opacity: None,
            transform: None,
            wipe: None,
            stroke_reveal: Some(StrokeReveal {
                progress: 0.0,
                fill_mode: None,
                order: None,
            }),
        },
    );
    let ov_zero = ValidatedChartOverrides {
        role_overrides: [None, None, None],
        target_overrides: t_ov,
        sankey_node_stage: IndexMap::new(),
        has_active: true,
    };
    assert!(chart_has_partial_visible_override(
        &scene_filled_stroke,
        &ov_zero
    ));
}

#[test]
fn scenario1_outer_node_opacity_clip_box_subtarget_translation_and_mask_pool_zero_leak() {
    let fonts = latin_fonts();
    let images = ImageAssets::new();

    let bar_page = |clip_x: f32, bar_val: f64| {
        json!({
            "type": "layer",
            "children": [{
                "inset": { "top": 20.0, "right": 0.0, "bottom": 0.0, "left": clip_x },
                "node": {
                    "type": "box",
                    "id": "clip-wrap",
                    "width": 160.0,
                    "height": 180.0,
                    "clip": true,
                    "child": {
                        "type": "chart",
                        "id": "ch",
                        "spec": {
                            "type": "timelineBars",
                            "categories": ["A", "B"],
                            "values": [bar_val, 80.0],
                            "actualColor": "#dc2626",
                            "yLim": [0.0, 100.0]
                        }
                    }
                }
            }]
        })
    };

    let doc = two_page_doc(360.0, 220.0, bar_page(20.0, 90.0), bar_page(100.0, 90.0));
    let compiled = compile(&doc.to_string(), &fonts, &images).unwrap();
    assert!(!compiled.has_errors(), "{:?}", compiled.diagnostics());
    let mut session = compiled
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.0 },
        })
        .unwrap();

    // Outer node opacity 0.4 -> 0.8 + node-level translate_x: 60 (shifts chart past clip-wrap
    // right edge so Box(clip: true) must clip it!) + sub-target Bar 0 translate_y: -80 (pushes
    // top of bar A above plot_box top so ClipRect must clip it without shifting ClipRect!).
    let from_state = FrameState {
        overrides: vec![
            TargetOverride {
                target: FrameTarget::Node {
                    id: "ch".to_owned(),
                },
                opacity: Some(0.4),
                transform: Some(Transform2D {
                    translate_x: 60.0,
                    ..Default::default()
                }),
                wipe: None,
                stroke_reveal: None,
            },
            TargetOverride {
                target: FrameTarget::Chart {
                    id: "ch".to_owned(),
                    target: ChartTarget::Bar { category_index: 0 },
                    part: Some(ChartPart::Shape),
                },
                opacity: None,
                transform: Some(Transform2D {
                    translate_y: -80.0,
                    ..Default::default()
                }),
                wipe: None,
                stroke_reveal: None,
            },
        ],
        ..Default::default()
    };
    let to_state = FrameState {
        overrides: vec![
            TargetOverride {
                target: FrameTarget::Node {
                    id: "ch".to_owned(),
                },
                opacity: Some(0.8),
                transform: Some(Transform2D {
                    translate_x: 60.0,
                    ..Default::default()
                }),
                wipe: None,
                stroke_reveal: None,
            },
            TargetOverride {
                target: FrameTarget::Chart {
                    id: "ch".to_owned(),
                    target: ChartTarget::Bar { category_index: 0 },
                    part: Some(ChartPart::Shape),
                },
                opacity: None,
                transform: Some(Transform2D {
                    translate_y: -80.0,
                    ..Default::default()
                }),
                wipe: None,
                stroke_reveal: None,
            },
        ],
        ..Default::default()
    };

    let f0 = session
        .render_transition(
            &page_id("p1"),
            &page_id("p2"),
            &TransitionSpec {
                kind: TransitionKind::Morph {
                    exclude: Vec::new(),
                    pairs: Vec::new(),
                },
                progress: 0.0,
                from_state: Some(from_state.clone()),
                to_state: Some(to_state.clone()),
            },
        )
        .unwrap();
    let f_near0 = session
        .render_transition(
            &page_id("p1"),
            &page_id("p2"),
            &TransitionSpec {
                kind: TransitionKind::Morph {
                    exclude: Vec::new(),
                    pairs: Vec::new(),
                },
                progress: 0.001,
                from_state: Some(from_state.clone()),
                to_state: Some(to_state.clone()),
            },
        )
        .unwrap();
    let f_mid = session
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
                to_state: Some(to_state.clone()),
            },
        )
        .unwrap();
    let pool_after_first = session.mask_pool_len();
    let f_near1 = session
        .render_transition(
            &page_id("p1"),
            &page_id("p2"),
            &TransitionSpec {
                kind: TransitionKind::Morph {
                    exclude: Vec::new(),
                    pairs: Vec::new(),
                },
                progress: 0.999,
                from_state: Some(from_state.clone()),
                to_state: Some(to_state.clone()),
            },
        )
        .unwrap();
    let f1 = session
        .render_transition(
            &page_id("p1"),
            &page_id("p2"),
            &TransitionSpec {
                kind: TransitionKind::Morph {
                    exclude: Vec::new(),
                    pairs: Vec::new(),
                },
                progress: 1.0,
                from_state: Some(from_state),
                to_state: Some(to_state),
            },
        )
        .unwrap();

    assert_all_opaque(&f_mid);
    // At p=0.5 clip-wrap is at x in [60, 220]; anything to the right of x=224 must be pure white
    // (proving outer Box(clip: true) clipped Bar B cleanly).
    let leaked_right = count_pixels_in_rect(&f_mid, 226, 20, 355, 200, |px| {
        px[0] < 252 || px[1] < 252 || px[2] < 252
    });
    assert_eq!(leaked_right, 0, "outer Box(clip: true) must clip chart");

    // Top margin above plot_box (y in 0..18) must have zero red pixels despite Bar 0 translate_y=-80.
    let leaked_top = count_pixels_in_rect(&f_mid, 60, 0, 220, 18, |px| px[0] > 180 && px[2] < 200);
    assert_eq!(
        leaked_top, 0,
        "sub-target translate_y must be clipped inside unshifted plot_box"
    );

    // Endpoint convergence: whole-frame mean abs diff stays tiny (< 0.8) and bar interior pixels
    // converge strictly without atomic-opacity snap (resting tick labels snap_baseline_y=true vs
    // morph snap_baseline_y=false only differs on fractional glyph AA edges).
    assert!(
        mean_abs_diff(&f0, &f_near0) < 0.8,
        "p=0.001 diverged from p=0.0: mean_diff={}",
        mean_abs_diff(&f0, &f_near0)
    );
    assert!(
        mean_abs_diff(&f1, &f_near1) < 0.8,
        "p=0.999 diverged from p=1.0: mean_diff={}",
        mean_abs_diff(&f1, &f_near1)
    );
    let d_bar0 = max_channel_diff_in_rect(&f0, &f_near0, 130, 80, 155, 140);
    let d_bar1 = max_channel_diff_in_rect(&f1, &f_near1, 210, 80, 235, 140);
    assert!(
        d_bar0.0 <= 12 && d_bar1.0 <= 12,
        "bar interior must converge tightly at p=0.001/0.999 (d0={d_bar0:?}, d1={d_bar1:?})"
    );

    // MaskPool invariance across repeated renders.
    assert_eq!(session.mask_pool_len(), pool_after_first);

    // Direct MaskPool zero-leak verification with pre-seeded masks.
    let mut pool = MaskPool::new();
    let pre_masks: Vec<_> = (0..4).map(|_| pool.acquire(360, 220).unwrap()).collect();
    for m in pre_masks {
        pool.release(m);
    }
    assert_eq!(pool.pooled_sizes().len(), 4);
    let node_a = *compiled.doc().pages[0]
        .node_by_element_id
        .get("ch")
        .unwrap();
    let node_b = *compiled.doc().pages[1]
        .node_by_element_id
        .get("ch")
        .unwrap();
    let crate::compiler::bind::BoundNode::Chart(chart_a) =
        &compiled.doc().node(node_a).unwrap().kind
    else {
        panic!("expected chart");
    };
    let crate::compiler::bind::BoundNode::Chart(chart_b) =
        &compiled.doc().node(node_b).unwrap().kind
    else {
        panic!("expected chart");
    };
    let LaidOutNodeKind::Chart(scene_a) = &compiled.layout().node(node_a).unwrap().kind else {
        panic!("expected chart scene");
    };
    let LaidOutNodeKind::Chart(scene_b) = &compiled.layout().node(node_b).unwrap().kind else {
        panic!("expected chart scene");
    };
    let mut pm = Pixmap::new(360, 220).unwrap();
    pm.fill(Color::WHITE);
    let mut glyph_cache = GlyphOutlineCache::new();
    let mut chart_texts = IndexMap::new();
    let mut tick_shaper = None;
    let mut tick_texts = crate::compiler::emit::raster::TickTextCache::new();
    let mut run_once = |p_pool: &mut MaskPool| {
        let mut rt = RenderTarget::new(&mut pm, p_pool, 1.0, 0.0, 0.0);
        render_chart_actor(
            &mut rt,
            ChartMorphArgs {
                fonts: &fonts,
                glyph_cache: &mut glyph_cache,
                chart_texts: &mut chart_texts,
                tick_shaper: &mut tick_shaper,
                tick_texts: &mut tick_texts,
                base_scale: 1.0,
                from_node: node_a,
                to_node: node_b,
                chart_a,
                chart_b,
                scene_a,
                scene_b,
                origin_a: (20.0, 20.0),
                origin_b: (100.0, 20.0),
                eff_op_a: 0.5,
                eff_op_b: 0.9,
                resting_snap_baseline_y: true,
                ov_a: None,
                ov_b: None,
                progress: 0.5,
            },
        )
        .unwrap();
        rt.finish();
    };
    run_once(&mut pool);
    let after_first = pool.pooled_sizes().len();
    assert!(
        after_first >= 4,
        "MaskPool must retain all pre-seeded masks plus any newly created pooled masks (got {after_first})"
    );
    run_once(&mut pool);
    assert_eq!(
        pool.pooled_sizes().len(),
        after_first,
        "MaskPool must leak zero masks and reuse pooled masks across repeated render_chart_actor calls"
    );
}

// ============================================================================
// Scenario 2: Bar rank reorder, rock-solid Chrome, corner Legend z-order & text_slot
// ============================================================================

#[test]
fn scenario2_bar_rank_reorder_midpoint_rect_solid_chrome_and_corner_legend_zorder() {
    let fonts = latin_fonts();
    let images = ImageAssets::new();

    // 3 bars where "Alpha" moves from slot 0 (left, red #ff0000, value 90) to slot 2 (right, blue #0000ff, value 90),
    // and "Gamma" moves from slot 2 (value 30) to slot 0 (value 30).
    // Corner legend at upperRight overlaps the top of slot 2's tall bar!
    let make_page = |cats: [&str; 3], vals: [f64; 3], alpha_idx: usize, alpha_color: &str| {
        json!({
            "type": "box",
            "padding": { "top": 10.0, "right": 10.0, "bottom": 10.0, "left": 10.0 },
            "child": {
                "type": "box",
                "width": 380.0,
                "height": 220.0,
                "child": {
                    "type": "chart",
                    "id": "bars",
                    "spec": {
                        "type": "timelineBars",
                        "categories": cats,
                        "values": vals,
                        "actualColor": "#16a34a",
                        "actualLabel": "Other",
                        "highlights": [{
                            "indices": [alpha_idx],
                            "color": alpha_color,
                            "label": "Alpha Series"
                        }],
                        "yLim": [0.0, 140.0],
                        "showValues": true,
                        "legendLoc": "upperRight"
                    }
                }
            }
        })
    };

    let doc = two_page_doc(
        400.0,
        240.0,
        make_page(["Alpha", "Beta", "Gamma"], [90.0, 20.0, 20.0], 0, "#ff0000"),
        make_page(["Gamma", "Beta", "Alpha"], [20.0, 20.0, 90.0], 2, "#0000ff"),
    );
    let compiled = compile(&doc.to_string(), &fonts, &images).unwrap();
    assert!(!compiled.has_errors(), "{:?}", compiled.diagnostics());
    assert_eq!(
        morph_actor_mode_for(&compiled, 0, 1, None, None, "bars"),
        MorphActorMode::Chart
    );

    let r_a = find_chart_target_rect(
        &compiled,
        0,
        "bars",
        &ChartTarget::Bar { category_index: 0 },
    );
    let r_b = find_chart_target_rect(
        &compiled,
        1,
        "bars",
        &ChartTarget::Bar { category_index: 2 },
    );
    let mid_x = (0.5 * (r_a.x().get() + r_b.x().get()) + 0.5 * r_a.width().get()).round() as u32;
    let mid_y = (r_a.y().get() + 0.5 * r_a.height().get()).round() as u32;

    let mut session = compiled
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.0 },
        })
        .unwrap();

    // Hide bar value labels before Legend on page 1 so we also verify Legend text_slot alignment
    // after skipped preceding Text leaves!
    let hide_bar_labels = FrameState {
        overrides: vec![TargetOverride {
            target: FrameTarget::Chart {
                id: "bars".to_owned(),
                target: ChartTarget::Bar { category_index: 0 },
                part: Some(ChartPart::Label),
            },
            opacity: Some(0.0),
            transform: None,
            wipe: None,
            stroke_reveal: None,
        }],
        ..Default::default()
    };

    let mid_frame = session
        .render_transition(
            &page_id("p1"),
            &page_id("p2"),
            &TransitionSpec {
                kind: TransitionKind::Morph {
                    exclude: Vec::new(),
                    pairs: Vec::new(),
                },
                progress: 0.5,
                from_state: Some(hide_bar_labels),
                to_state: None,
            },
        )
        .unwrap();
    assert_all_opaque(&mid_frame);

    // At p=0.5, Alpha (value 90, tall) sits right in the middle slot (where Beta is short=20)
    // with interpolated purple color [128, 0, 128, 255] — falsifying ViewTransition which would
    // leave empty white at (mid_x, mid_y) above Beta!
    let px = pixel_at(&mid_frame, mid_x, mid_y);
    assert!(
        (i32::from(px[0]) - 128).abs() <= 4
            && px[1] <= 4
            && (i32::from(px[2]) - 128).abs() <= 4
            && px[3] == 255,
        "expected morphed Alpha bar purple ~[128,0,128,255] at ({mid_x},{mid_y}), got {px:?}"
    );

    // Left endpoint (where Alpha started) at tall height must now be clean background (no ghost bar!).
    let left_x = (r_a.x().get() + 0.5 * r_a.width().get()).round() as u32;
    let left_px = pixel_at(&mid_frame, left_x, mid_y);
    assert!(
        left_px[0] > 200 && left_px[1] > 200 && left_px[2] > 200,
        "old Alpha slot ({left_x},{mid_y}) must not have ghost bar, got {left_px:?}"
    );

    // Shared X-axis spine pixel at scale=2.0 (where 0.75pt stroke is 1.5px wide -> solid dark ink
    // alpha==255!) must stay identical dark ink at p=0.5 with zero midpoint alpha dip!
    let mut sess_2x = compiled
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 2.0 },
        })
        .unwrap();
    let resting_a_2x = sess_2x.render_frame(&page_id("p1"), None).unwrap();
    let mid_2x = sess_2x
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
    let node_a = *compiled.doc().pages[0]
        .node_by_element_id
        .get("bars")
        .unwrap();
    let lo_a = compiled.layout().node(node_a).unwrap();
    let LaidOutNodeKind::Chart(scene_a) = &lo_a.kind else {
        panic!("expected chart");
    };
    let axis_y = ((lo_a.rect.y().get()
        + scene_a.plot_box.y().get()
        + scene_a.plot_box.height().get())
        * 2.0)
        .round() as u32;
    let axis_x = ((lo_a.rect.x().get() + scene_a.plot_box.x().get() + 4.0) * 2.0).round() as u32;
    let mut best_y = axis_y;
    let mut darkest = 255_u8;
    for dy in axis_y.saturating_sub(3)..=(axis_y + 3).min(479) {
        let p = pixel_at(&resting_a_2x, axis_x, dy);
        if p[0] < darkest {
            darkest = p[0];
            best_y = dy;
        }
    }
    assert!(
        darkest < 60,
        "expected solid dark baseline axis pixel at 2x scale (got darkest={darkest})"
    );
    let mid_axis_px = pixel_at(&mid_2x, axis_x, best_y);
    let rest_axis_px = pixel_at(&resting_a_2x, axis_x, best_y);
    assert!(
        mid_axis_px[0].abs_diff(rest_axis_px[0]) <= 2
            && mid_axis_px[1].abs_diff(rest_axis_px[1]) <= 2
            && mid_axis_px[2].abs_diff(rest_axis_px[2]) <= 2,
        "identical axis pixel must stay solid at p=0.5 (rest={rest_axis_px:?}, mid={mid_axis_px:?})"
    );

    // Corner legend card at upperRight: test on a 2-bar chart where tall red Bar 0 is shifted
    // horizontally via sub-target Transform2D right BEHIND the upperRight corner legend card while
    // preceding bar value labels are hidden (opacity: 0), proving BOTH Tier 10 Foreground Legend
    // z-order AND exact Legend `text_slot` indexing!
    let legend_page = json!({
        "type": "box",
        "width": 360.0,
        "height": 220.0,
        "child": {
            "type": "chart",
            "id": "lg",
            "spec": {
                "type": "timelineBars",
                "categories": ["Tall", "Short"],
                "values": [95.0, 10.0],
                "actualColor": "#ff0000",
                "actualLabel": "Revenue",
                "showValues": true,
                "yLim": [0.0, 100.0],
                "legendLoc": "upperRight"
            }
        }
    });
    let lg_doc = two_page_doc(360.0, 220.0, legend_page.clone(), legend_page);
    let lg_compiled = compile(&lg_doc.to_string(), &fonts, &images).unwrap();
    assert!(!lg_compiled.has_errors(), "{:?}", lg_compiled.diagnostics());
    let lg_node = *lg_compiled.doc().pages[0]
        .node_by_element_id
        .get("lg")
        .unwrap();
    let lg_lo = lg_compiled.layout().node(lg_node).unwrap();
    let LaidOutNodeKind::Chart(lg_scene) = &lg_lo.kind else {
        panic!("expected chart");
    };
    // Find Legend card Rect and Bar 0 Shape Rect to compute exact overlap shift!
    let mut legend_rect = None;
    let mut bar0_rect = None;
    for p in &lg_scene.primitives {
        if let ChartPrimitive::Tagged {
            tag: ChartTag::Chrome(super::ChartChromeKind::Legend),
            children,
        } = p
        {
            for c in children {
                if let ChartPrimitive::Rect { rect, .. } = c
                    && rect.width().get() > 25.0
                {
                    legend_rect = Some(*rect);
                    break;
                }
            }
        } else if let ChartPrimitive::ClipRect { children, .. } = p {
            for c in children {
                if let ChartPrimitive::Tagged {
                    tag:
                        ChartTag::Target {
                            target: ChartTarget::Bar { category_index: 0 },
                            part: ChartPart::Shape,
                            ..
                        },
                    children: leaves,
                } = c
                    && let Some(ChartPrimitive::Rect { rect, .. }) = leaves.first()
                {
                    bar0_rect = Some(*rect);
                }
            }
        }
    }
    let leg_r = legend_rect.expect("expected Legend card rect");
    let b0_r = bar0_rect.expect("expected Bar 0 rect");
    let shift_x =
        (leg_r.x().get() + 0.5 * leg_r.width().get()) - (b0_r.x().get() + 0.5 * b0_r.width().get());
    let lg_ov = FrameState {
        overrides: vec![
            TargetOverride {
                target: FrameTarget::Chart {
                    id: "lg".to_owned(),
                    target: ChartTarget::Bar { category_index: 0 },
                    part: Some(ChartPart::Shape),
                },
                opacity: None,
                transform: Some(Transform2D {
                    translate_x: shift_x,
                    ..Default::default()
                }),
                wipe: None,
                stroke_reveal: None,
            },
            TargetOverride {
                target: FrameTarget::Chart {
                    id: "lg".to_owned(),
                    target: ChartTarget::Bar { category_index: 0 },
                    part: Some(ChartPart::Label),
                },
                opacity: Some(0.0),
                transform: None,
                wipe: None,
                stroke_reveal: None,
            },
        ],
        ..Default::default()
    };
    let mut lg_sess = lg_compiled
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.0 },
        })
        .unwrap();
    let lg_mid = lg_sess
        .render_transition(
            &page_id("p1"),
            &page_id("p2"),
            &TransitionSpec {
                kind: TransitionKind::Morph {
                    exclude: Vec::new(),
                    pairs: Vec::new(),
                },
                progress: 0.5,
                from_state: Some(lg_ov.clone()),
                to_state: Some(lg_ov),
            },
        )
        .unwrap();
    let lx0 = (lg_lo.rect.x().get() + leg_r.x().get()) as u32;
    let ly0 = (lg_lo.rect.y().get() + leg_r.y().get()) as u32;
    let lx1 = (lg_lo.rect.x().get() + leg_r.x().get() + leg_r.width().get()) as u32;
    let ly1 = (lg_lo.rect.y().get() + leg_r.y().get() + leg_r.height().get()) as u32;
    // Right half of the Legend card (where "Revenue" text sits over white card fill) MUST have
    // zero red pixels from the shifted bar behind it AND must contain crisp Legend text ink
    // matching the resting legend text area!
    let lg_rest = lg_sess.render_frame(&page_id("p1"), None).unwrap();
    let text_x0 = lx0 + 18;
    let red_over_legend = count_pixels_in_rect(&lg_mid, text_x0, ly0 + 2, lx1 - 2, ly1 - 2, |px| {
        px[0] > 200 && px[1] < 100 && px[2] < 100
    });
    assert_eq!(
        red_over_legend, 0,
        "bar must paint strictly BEHIND corner legend card (found {red_over_legend} red px on legend text area)"
    );
    let dark_legend_text =
        count_pixels_in_rect(&lg_mid, text_x0, ly0 + 2, lx1 - 2, ly1 - 2, |px| {
            px[0] < 180 && px[1] < 180 && px[2] < 180
        });
    assert!(
        dark_legend_text >= 20,
        "Legend text must render with accurate text_slot after skipped preceding labels (got {dark_legend_text} dark px)"
    );
    let leg_rest_dark = count_pixels_in_rect(&lg_rest, text_x0, ly0 + 2, lx1 - 2, ly1 - 2, |px| {
        px[0] < 180 && px[1] < 180 && px[2] < 180
    });
    assert!(
        dark_legend_text.abs_diff(leg_rest_dark) <= 10,
        "Legend text ink count must match resting (mid={dark_legend_text}, rest={leg_rest_dark})"
    );
    // Immediately BELOW the legend card, the shifted red bar IS visible red (proving overlap was real!).
    let red_below_legend =
        count_pixels_in_rect(&lg_mid, lx0 + 4, ly1 + 8, lx1 - 4, ly1 + 40, |px| {
            px[0] > 200 && px[1] < 40 && px[2] < 40
        });
    assert!(
        red_below_legend > 200,
        "shifted red bar must be visibly painted right beneath the corner legend card (got {red_below_legend} red px)"
    );

    // Also verify `horizontalBars` rank reorder (Alpha swaps vertically from row 0 to row 2).
    let make_hpage = |cats: [&str; 3], vals: [f64; 3], hl_idx: usize, hl_color: &str| {
        json!({
            "type": "box",
            "width": 360.0,
            "height": 220.0,
            "child": {
                "type": "chart",
                "id": "hbars",
                "spec": {
                    "type": "horizontalBars",
                    "categories": cats,
                    "values": vals,
                    "barColor": "#94a3b8",
                    "highlightIndex": hl_idx,
                    "highlightColor": hl_color,
                    "xLim": [0.0, 100.0]
                }
            }
        })
    };
    let hdoc = two_page_doc(
        360.0,
        220.0,
        make_hpage(["Alpha", "Beta", "Gamma"], [90.0, 20.0, 20.0], 0, "#ff0000"),
        make_hpage(["Gamma", "Beta", "Alpha"], [20.0, 20.0, 90.0], 2, "#0000ff"),
    );
    let hcomp = compile(&hdoc.to_string(), &fonts, &images).unwrap();
    assert!(!hcomp.has_errors(), "{:?}", hcomp.diagnostics());
    let hr_a = find_chart_target_rect(&hcomp, 0, "hbars", &ChartTarget::Bar { category_index: 0 });
    let hr_b = find_chart_target_rect(&hcomp, 1, "hbars", &ChartTarget::Bar { category_index: 2 });
    let hmx = (hr_a.x().get() + 0.75 * hr_a.width().get()).round() as u32;
    let hmy = (0.5 * (hr_a.y().get() + hr_b.y().get()) + 0.5 * hr_a.height().get()).round() as u32;
    let mut hsess = hcomp
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.0 },
        })
        .unwrap();
    let hmid = hsess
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
    let hpx = pixel_at(&hmid, hmx, hmy);
    assert!(
        (i32::from(hpx[0]) - 128).abs() <= 4 && hpx[1] <= 4 && (i32::from(hpx[2]) - 128).abs() <= 4,
        "horizontalBars Alpha reorder must land purple ~[128,0,128] at ({hmx},{hmy}), got {hpx:?}"
    );
}

// ============================================================================
// Scenario 3: Grouped <-> Stacked bars, varianceBridge, diverging/dumbbell footballField
// ============================================================================

#[test]
fn scenario3_grouped_to_stacked_bars_vertical_and_horizontal() {
    let fonts = latin_fonts();
    let images = ImageAssets::new();

    // Vertical: groupedBars -> stackedTimelineBars
    let grouped_v = json!({
        "type": "box",
        "width": 360.0,
        "height": 220.0,
        "child": {
            "type": "chart",
            "id": "bars",
            "spec": {
                "type": "groupedBars",
                "categories": ["Q1", "Q2"],
                "series": [
                    { "name": "North", "values": [40.0, 30.0], "color": "#2563eb" },
                    { "name": "South", "values": [40.0, 50.0], "color": "#dc2626" }
                ],
                "yLim": [0.0, 100.0]
            }
        }
    });
    let stacked_v = json!({
        "type": "box",
        "width": 360.0,
        "height": 220.0,
        "child": {
            "type": "chart",
            "id": "bars",
            "spec": {
                "type": "stackedTimelineBars",
                "categories": ["Q1", "Q2"],
                "series": [
                    { "name": "North", "values": [40.0, 30.0], "color": "#2563eb" },
                    { "name": "South", "values": [40.0, 50.0], "color": "#dc2626" }
                ],
                "yLim": [0.0, 100.0],
                "showTotals": true,
                "endLabels": "nameAndValue"
            }
        }
    });

    let doc_v = two_page_doc(360.0, 220.0, grouped_v, stacked_v);
    let comp_v = compile(&doc_v.to_string(), &fonts, &images).unwrap();
    assert!(!comp_v.has_errors(), "{:?}", comp_v.diagnostics());
    assert_eq!(
        morph_actor_mode_for(&comp_v, 0, 1, None, None, "bars"),
        MorphActorMode::Chart
    );

    // (Q1, South) moves from side-by-side right column [0..40] UP onto top of North [40..80]!
    let r_south_a = find_chart_target_rect(
        &comp_v,
        0,
        "bars",
        &ChartTarget::GroupedBar {
            category_index: 0,
            series_index: 1,
        },
    );
    let r_south_b = find_chart_target_rect(
        &comp_v,
        1,
        "bars",
        &ChartTarget::StackedSegment {
            category_index: 0,
            series_index: 1,
        },
    );
    let mx = (0.5 * (r_south_a.x().get() + r_south_b.x().get())
        + 0.25 * (r_south_a.width().get() + r_south_b.width().get()))
    .round() as u32;
    let my = (0.5 * (r_south_a.y().get() + r_south_b.y().get())
        + 0.25 * (r_south_a.height().get() + r_south_b.height().get()))
    .round() as u32;

    let mut sess_v = comp_v
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.0 },
        })
        .unwrap();
    let mid_v = sess_v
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
    assert_all_opaque(&mid_v);
    let px = pixel_at(&mid_v, mx, my);
    assert!(
        px[0] > 180 && px[1] < 80 && px[2] < 80,
        "expected morphed red South segment at exact midpoint ({mx},{my}), got {px:?}"
    );

    // Horizontal: groupedHorizontalBars -> stackedHorizontalBars
    let grouped_h = json!({
        "type": "box",
        "width": 360.0,
        "height": 220.0,
        "child": {
            "type": "chart",
            "id": "hbars",
            "spec": {
                "type": "groupedHorizontalBars",
                "categories": ["Q1", "Q2"],
                "series": [
                    { "name": "North", "values": [40.0, 30.0], "color": "#2563eb" },
                    { "name": "South", "values": [40.0, 50.0], "color": "#dc2626" }
                ],
                "xLim": [0.0, 100.0]
            }
        }
    });
    let stacked_h = json!({
        "type": "box",
        "width": 360.0,
        "height": 220.0,
        "child": {
            "type": "chart",
            "id": "hbars",
            "spec": {
                "type": "stackedHorizontalBars",
                "categories": ["Q1", "Q2"],
                "series": [
                    { "name": "North", "values": [40.0, 30.0], "color": "#2563eb" },
                    { "name": "South", "values": [40.0, 50.0], "color": "#dc2626" }
                ],
                "xLim": [0.0, 100.0],
                "showTotals": true
            }
        }
    });
    let doc_h = two_page_doc(360.0, 220.0, grouped_h, stacked_h);
    let comp_h = compile(&doc_h.to_string(), &fonts, &images).unwrap();
    assert!(!comp_h.has_errors(), "{:?}", comp_h.diagnostics());
    let rh_a = find_chart_target_rect(
        &comp_h,
        0,
        "hbars",
        &ChartTarget::GroupedBar {
            category_index: 0,
            series_index: 1,
        },
    );
    let rh_b = find_chart_target_rect(
        &comp_h,
        1,
        "hbars",
        &ChartTarget::StackedSegment {
            category_index: 0,
            series_index: 1,
        },
    );
    let hmx = (0.5 * (rh_a.x().get() + rh_b.x().get())
        + 0.25 * (rh_a.width().get() + rh_b.width().get()))
    .round() as u32;
    let hmy = (0.5 * (rh_a.y().get() + rh_b.y().get())
        + 0.25 * (rh_a.height().get() + rh_b.height().get()))
    .round() as u32;

    let mut sess_h = comp_h
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.0 },
        })
        .unwrap();
    let mid_h = sess_h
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
    let hpx = pixel_at(&mid_h, hmx, hmy);
    assert!(
        hpx[0] > 180 && hpx[1] < 80 && hpx[2] < 80,
        "expected morphed horizontal red South segment at ({hmx},{hmy}), got {hpx:?}"
    );
}

#[test]
fn scenario3_variance_bridge_and_football_field_diverging_and_dumbbell() {
    let fonts = latin_fonts();
    let images = ImageAssets::new();

    // 1. varianceBridge: changed delta moves step bar and connector line smoothly.
    let bridge = |delta: f64, end_val: f64| {
        json!({
            "type": "box",
            "width": 360.0,
            "height": 220.0,
            "child": {
                "type": "chart",
                "id": "vb",
                "spec": {
                    "type": "varianceBridge",
                    "steps": [
                        { "label": "Start", "kind": "total", "value": 40.0 },
                        { "label": "Growth", "kind": "delta", "value": delta },
                        { "label": "End", "kind": "total", "value": end_val }
                    ],
                    "showValues": false,
                    "yLim": [0.0, 120.0]
                }
            }
        })
    };
    let doc_vb = two_page_doc(360.0, 220.0, bridge(20.0, 60.0), bridge(60.0, 100.0));
    let comp_vb = compile(&doc_vb.to_string(), &fonts, &images).unwrap();
    assert!(!comp_vb.has_errors(), "{:?}", comp_vb.diagnostics());
    assert_eq!(
        morph_actor_mode_for(&comp_vb, 0, 1, None, None, "vb"),
        MorphActorMode::Chart
    );
    let r_end_a = find_chart_target_rect(
        &comp_vb,
        0,
        "vb",
        &ChartTarget::BridgeStep { step_index: 2 },
    );
    let r_end_b = find_chart_target_rect(
        &comp_vb,
        1,
        "vb",
        &ChartTarget::BridgeStep { step_index: 2 },
    );
    let mut sess_vb = comp_vb
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.0 },
        })
        .unwrap();
    let mid_vb = sess_vb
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
    let end_cx = (r_end_a.x().get() + 0.5 * r_end_a.width().get()).round() as u32;
    let mid_top_y = (0.5 * (r_end_a.y().get() + r_end_b.y().get())).round() as u32;
    // Just below midpoint top must be solid blue total bar; just above must be white!
    let below = pixel_at(&mid_vb, end_cx, mid_top_y + 4);
    let above = pixel_at(&mid_vb, end_cx, mid_top_y.saturating_sub(4));
    assert!(
        below[2] > 180 && below[0] < 100,
        "expected morphed bridge total bar below midpoint top, got {below:?}"
    );
    assert!(
        above[0] > 235 && above[1] > 235 && above[2] > 235,
        "expected clean background above midpoint bridge top, got {above:?}"
    );
    // Verify dotted Connector line between Growth (step 1) and End (step 2) glides to exact
    // midpoint top Y (`mid_top_y`) across the gap between step 1 Shape Rect and step 2 Shape Rect!
    let node_vb = *comp_vb.doc().pages[0].node_by_element_id.get("vb").unwrap();
    let lo_vb = comp_vb.layout().node(node_vb).unwrap();
    let LaidOutNodeKind::Chart(sc_vb) = &lo_vb.kind else {
        panic!("expected chart");
    };
    let mut step1_right = 0.0_f32;
    let mut step2_left = 0.0_f32;
    for p in &sc_vb.primitives {
        if let ChartPrimitive::ClipRect { children, .. } = p {
            for c in children {
                if let ChartPrimitive::Tagged {
                    tag:
                        ChartTag::Target {
                            target: ChartTarget::BridgeStep { step_index },
                            part: ChartPart::Shape,
                            ..
                        },
                    children: leaves,
                } = c
                    && let Some(ChartPrimitive::Rect { rect, .. }) = leaves.first()
                {
                    if *step_index == 1 {
                        step1_right = lo_vb.rect.x().get() + rect.x().get() + rect.width().get();
                    } else if *step_index == 2 {
                        step2_left = lo_vb.rect.x().get() + rect.x().get();
                    }
                }
            }
        }
    }
    let gap_x0 = (step1_right + 2.0) as u32;
    let gap_x1 = (step2_left - 2.0) as u32;
    assert!(
        gap_x1 > gap_x0 + 4,
        "expected open gap between step 1 and step 2 ({gap_x0}..{gap_x1})"
    );
    let conn_px = count_pixels_in_rect(
        &mid_vb,
        gap_x0,
        mid_top_y.saturating_sub(2),
        gap_x1,
        mid_top_y + 3,
        |px| px[0] < 220 || px[1] < 220 || px[2] < 220,
    );
    assert!(
        conn_px >= 4,
        "varianceBridge dotted Connector line must glide to midpoint Y={mid_top_y} across gap [{gap_x0}..{gap_x1}] (got {conn_px}px)"
    );

    // 2. footballField diverging + dumbbell with midpoint diamond added/removed.
    let ff_dumbbell_a = json!({
        "type": "box",
        "width": 360.0,
        "height": 220.0,
        "child": {
            "type": "chart",
            "id": "ff",
            "spec": {
                "type": "footballField",
                "style": "dumbbell",
                "ranges": [
                    { "label": "DCF", "low": 20.0, "high": 60.0, "color": "#2563eb" },
                    { "label": "Comps", "low": 30.0, "high": 80.0, "midpoint": 55.0, "color": "#16a34a" }
                ],
                "midpointColor": "#dc2626",
                "xLim": [0.0, 100.0],
                "showValues": true
            }
        }
    });
    let ff_dumbbell_b = json!({
        "type": "box",
        "width": 360.0,
        "height": 220.0,
        "child": {
            "type": "chart",
            "id": "ff",
            "spec": {
                "type": "footballField",
                "style": "dumbbell",
                "ranges": [
                    { "label": "DCF", "low": 40.0, "high": 90.0, "midpoint": 65.0, "color": "#2563eb" },
                    { "label": "Comps", "low": 15.0, "high": 70.0, "color": "#16a34a" }
                ],
                "midpointColor": "#dc2626",
                "xLim": [0.0, 100.0],
                "showValues": true
            }
        }
    });
    let doc_ff = two_page_doc(360.0, 220.0, ff_dumbbell_a, ff_dumbbell_b);
    let comp_ff = compile(&doc_ff.to_string(), &fonts, &images).unwrap();
    assert!(!comp_ff.has_errors(), "{:?}", comp_ff.diagnostics());
    let mut sess_ff = comp_ff
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.0 },
        })
        .unwrap();
    let mid_ff = sess_ff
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
    assert_all_opaque(&mid_ff);
    // Extract exact dot centers from scene_a & scene_b for DCF (range 0):
    // If diamonds were naively paired against dots, dot 0 (low: 20 -> 40) would warp into midpoint
    // diamond (65) instead of landing cleanly at x_val=30! Verify blue circle ink at x_val=30!
    let node_ff_a = *comp_ff.doc().pages[0].node_by_element_id.get("ff").unwrap();
    let node_ff_b = *comp_ff.doc().pages[1].node_by_element_id.get("ff").unwrap();
    let lo_ff_a = comp_ff.layout().node(node_ff_a).unwrap();
    let lo_ff_b = comp_ff.layout().node(node_ff_b).unwrap();
    let (LaidOutNodeKind::Chart(sc_a), LaidOutNodeKind::Chart(sc_b)) =
        (&lo_ff_a.kind, &lo_ff_b.kind)
    else {
        panic!("expected chart scenes");
    };
    let collect_range0_circles = |sc: &ChartScene, ox: f32, oy: f32| -> Vec<(f32, f32)> {
        let mut pts = Vec::new();
        for p in &sc.primitives {
            if let ChartPrimitive::ClipRect { children, .. } = p {
                for c in children {
                    if let ChartPrimitive::Tagged {
                        tag:
                            ChartTag::Target {
                                target: ChartTarget::Range { range_index: 0 },
                                part: ChartPart::Marker,
                                ..
                            },
                        children: leaves,
                    } = c
                    {
                        for l in leaves {
                            if let ChartPrimitive::Circle { center, .. } = l {
                                pts.push((ox + center.x.get(), oy + center.y.get()));
                            }
                        }
                    }
                }
            }
        }
        pts
    };
    let dots_a = collect_range0_circles(sc_a, lo_ff_a.rect.x().get(), lo_ff_a.rect.y().get());
    let dots_b = collect_range0_circles(sc_b, lo_ff_b.rect.x().get(), lo_ff_b.rect.y().get());
    assert_eq!(dots_a.len(), 2);
    assert_eq!(dots_b.len(), 2);
    let low_mid_x = (0.5 * (dots_a[0].0 + dots_b[0].0)).round() as u32;
    let low_mid_y = (0.5 * (dots_a[0].1 + dots_b[0].1)).round() as u32;
    let blue_near_low_mid = count_pixels_in_rect(
        &mid_ff,
        low_mid_x.saturating_sub(3),
        low_mid_y.saturating_sub(3),
        low_mid_x + 4,
        low_mid_y + 4,
        |px| px[2] > 180 && px[0] < 120,
    );
    assert!(
        blue_near_low_mid >= 5,
        "kind-partitioned dumbbell low dot must morph Circle<->Circle to ({low_mid_x},{low_mid_y}), found {blue_near_low_mid} blue px"
    );

    // 3. footballField diverging (2-Rect Shape -> 1-Rect Shape when midpoint == low on page 2).
    let ff_div_a = json!({
        "type": "box",
        "width": 360.0,
        "height": 180.0,
        "child": {
            "type": "chart",
            "id": "ffd",
            "spec": {
                "type": "footballField",
                "style": "bar",
                "colorMode": "diverging",
                "ranges": [
                    { "label": "Rate", "low": 20.0, "midpoint": 50.0, "high": 90.0 }
                ],
                "lowColor": "#dc2626",
                "highColor": "#2563eb",
                "xLim": [0.0, 100.0],
                "showValues": false,
                "gridlines": "hidden"
            }
        }
    });
    let ff_div_b = json!({
        "type": "box",
        "width": 360.0,
        "height": 180.0,
        "child": {
            "type": "chart",
            "id": "ffd",
            "spec": {
                "type": "footballField",
                "style": "bar",
                "colorMode": "diverging",
                "ranges": [
                    { "label": "Rate", "low": 50.0, "midpoint": 50.0, "high": 90.0 }
                ],
                "lowColor": "#dc2626",
                "highColor": "#2563eb",
                "xLim": [0.0, 100.0],
                "showValues": false,
                "gridlines": "hidden"
            }
        }
    });
    let doc_ffd = two_page_doc(360.0, 180.0, ff_div_a, ff_div_b);
    let comp_ffd = compile(&doc_ffd.to_string(), &fonts, &images).unwrap();
    assert!(!comp_ffd.has_errors(), "{:?}", comp_ffd.diagnostics());
    let mut sess_ffd = comp_ffd
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.0 },
        })
        .unwrap();
    let mid_ffd = sess_ffd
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
    let fade_ffd = sess_ffd
        .render_transition(
            &page_id("p1"),
            &page_id("p2"),
            &TransitionSpec {
                kind: TransitionKind::Fade {},
                progress: 0.5,
                from_state: None,
                to_state: None,
            },
        )
        .unwrap();
    assert_all_opaque(&mid_ffd);

    // Locate exact bar vertical band and plot_box x-mapping for values in [0, 100].
    let node_ffd = *comp_ffd.doc().pages[0]
        .node_by_element_id
        .get("ffd")
        .unwrap();
    let lo_ffd = comp_ffd.layout().node(node_ffd).unwrap();
    let LaidOutNodeKind::Chart(sc_ffd) = &lo_ffd.kind else {
        panic!("expected chart");
    };
    let mut bar_rect_ffd = None;
    for p in &sc_ffd.primitives {
        if let ChartPrimitive::ClipRect { children, .. } = p {
            for c in children {
                if let ChartPrimitive::Tagged {
                    tag:
                        ChartTag::Target {
                            target: ChartTarget::Range { range_index: 0 },
                            part: ChartPart::Shape,
                            ..
                        },
                    children: leaves,
                } = c
                    && let Some(ChartPrimitive::Rect { rect, .. }) = leaves.first()
                {
                    bar_rect_ffd = Some(*rect);
                }
            }
        }
    }
    let bar_rect_ffd = bar_rect_ffd.expect("expected diverging footballField Shape rect");
    let px_for_val = |v: f32| -> u32 {
        (lo_ffd.rect.x().get()
            + sc_ffd.plot_box.x().get()
            + (v / 100.0) * sc_ffd.plot_box.width().get())
        .round() as u32
    };
    let bar_y0 = (lo_ffd.rect.y().get() + bar_rect_ffd.y().get() + 3.0).ceil() as u32;
    let bar_y1 = (lo_ffd.rect.y().get() + bar_rect_ffd.y().get() + bar_rect_ffd.height().get()
        - 3.0)
        .floor() as u32;
    assert!(bar_y1 > bar_y0 + 4, "expected tall bar interior band");

    // 1) Midpoint bar span (values 35..70): index-0 rect morphed [20..50] -> [50..90] to [35..70]
    //    (blended red->blue, px[1] < 160), overlaid in [50..70] by excess half shrunk to [50..70].
    //    Sample both sides of the white-haloed midpoint diamond at x=50 (`37..46` and `54..68`).
    for (label, v0, v1) in [
        ("left half (37..46)", 37.0, 46.0),
        ("right half (54..68)", 54.0, 68.0),
    ] {
        let sx0 = px_for_val(v0);
        let sx1 = px_for_val(v1);
        let area = ((sx1 - sx0) * (bar_y1 - bar_y0)) as usize;
        let ink = count_pixels_in_rect(&mid_ffd, sx0, bar_y0, sx1, bar_y1, |px| px[1] < 160);
        assert_eq!(
            ink, area,
            "every pixel inside midpoint bar {label} must carry non-white blended ink (px[1] < 160), got {ink}/{area}"
        );
    }

    // 2) Departed left region (values 20..30): must be clean white background in Morph,
    //    whereas Fade leaves 50% red ink here!
    let left_x0 = px_for_val(21.0);
    let left_x1 = px_for_val(29.0);
    let non_white_left_morph =
        count_pixels_in_rect(&mid_ffd, left_x0, bar_y0, left_x1, bar_y1, |px| {
            !(px[0] > 235 && px[1] > 235 && px[2] > 235)
        });
    assert_eq!(
        non_white_left_morph, 0,
        "departed left region (21..29) must be clean white background under Morph, got {non_white_left_morph} non-white px"
    );
    let non_white_left_fade =
        count_pixels_in_rect(&fade_ffd, left_x0, bar_y0, left_x1, bar_y1, |px| {
            !(px[0] > 235 && px[1] > 235 && px[2] > 235)
        });
    assert!(
        non_white_left_fade > 50,
        "falsifiability check: Fade must leave non-white ink in departed left region (got {non_white_left_fade})"
    );

    // 3) Shrunk right tail (values 75..90): excess [50..90] half shrunk 50% toward BaselineX(50)
    //    into [50..70], leaving [75..89] 100% clean white background under Morph (whereas Fade
    //    and unshrunk excess paint blue ink here!).
    let right_x0 = px_for_val(75.0);
    let right_x1 = px_for_val(89.0);
    let non_white_right_morph =
        count_pixels_in_rect(&mid_ffd, right_x0, bar_y0, right_x1, bar_y1, |px| {
            !(px[0] > 235 && px[1] > 235 && px[2] > 235)
        });
    assert_eq!(
        non_white_right_morph, 0,
        "shrunk right tail (75..89) must be clean white background proving BaselineX(50) shrink, got {non_white_right_morph} non-white px"
    );
    let non_white_right_fade =
        count_pixels_in_rect(&fade_ffd, right_x0, bar_y0, right_x1, bar_y1, |px| {
            !(px[0] > 235 && px[1] > 235 && px[2] > 235)
        });
    assert!(
        non_white_right_fade > 50,
        "falsifiability check: Fade must leave non-white blue ink in right tail (got {non_white_right_fade})"
    );
}

// ============================================================================
// Scenario 4: stackedArea Polygon & Stroke morph + beat-0 wipe: 0 continuity
// ============================================================================

#[test]
fn scenario4_stacked_area_equal_and_differing_categories_plus_beat0_wipe_zero() {
    let fonts = latin_fonts();
    let images = ImageAssets::new();

    // Differing category counts (3 -> 5) exercising resampled closed Polygon + open Path morphing.
    let area_3 = json!({
        "type": "box",
        "width": 360.0,
        "height": 220.0,
        "child": {
            "type": "chart",
            "id": "area",
            "spec": {
                "type": "stackedArea",
                "categories": ["2022", "2023", "2024"],
                "series": [
                    { "name": "Core", "values": [40.0, 50.0, 60.0], "color": "#2563eb" },
                    { "name": "Cloud", "values": [20.0, 25.0, 30.0], "color": "#16a34a" }
                ],
                "yLim": [0.0, 100.0]
            }
        }
    });
    let area_5 = json!({
        "type": "box",
        "width": 360.0,
        "height": 220.0,
        "child": {
            "type": "chart",
            "id": "area",
            "spec": {
                "type": "stackedArea",
                "categories": ["2021", "2022", "2023", "2024", "2025"],
                "series": [
                    { "name": "Core", "values": [30.0, 40.0, 50.0, 60.0, 70.0], "color": "#2563eb" },
                    { "name": "Cloud", "values": [10.0, 15.0, 20.0, 25.0, 20.0], "color": "#16a34a" }
                ],
                "yLim": [0.0, 100.0]
            }
        }
    });

    let doc_diff = two_page_doc(360.0, 220.0, area_3.clone(), area_5);
    let comp_diff = compile(&doc_diff.to_string(), &fonts, &images).unwrap();
    assert!(!comp_diff.has_errors(), "{:?}", comp_diff.diagnostics());
    assert_eq!(
        morph_actor_mode_for(&comp_diff, 0, 1, None, None, "area"),
        MorphActorMode::Chart
    );
    let mut sess_diff = comp_diff
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.0 },
        })
        .unwrap();
    let mid_diff = sess_diff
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
    assert_all_opaque(&mid_diff);
    // Blue Core band fills center-bottom without bow-tie collapse.
    let blue_px = count_pixels_in_rect(&mid_diff, 140, 120, 220, 175, |px| {
        px[2] > 150 && px[2] > px[0].saturating_add(40)
    });
    assert!(
        blue_px > 500,
        "resampled stackedArea Core band must remain solidly filled (got {blue_px} blue px)"
    );

    // Equal category count (3 -> 3) with changed Core height [20, 20, 20] -> [80, 80, 80] exercises
    // equal-count Polygon<->Polygon & exact verb Path<->Path morphing directly!
    let area_eq_lo = json!({
        "type": "box",
        "width": 360.0,
        "height": 220.0,
        "child": {
            "type": "chart",
            "id": "area",
            "spec": {
                "type": "stackedArea",
                "categories": ["2022", "2023", "2024"],
                "series": [{ "name": "Core", "values": [20.0, 20.0, 20.0], "color": "#2563eb" }],
                "yLim": [0.0, 100.0]
            }
        }
    });
    let area_eq_hi = json!({
        "type": "box",
        "width": 360.0,
        "height": 220.0,
        "child": {
            "type": "chart",
            "id": "area",
            "spec": {
                "type": "stackedArea",
                "categories": ["2022", "2023", "2024"],
                "series": [{ "name": "Core", "values": [80.0, 80.0, 80.0], "color": "#2563eb" }],
                "yLim": [0.0, 100.0]
            }
        }
    });
    let doc_eq_val = two_page_doc(360.0, 220.0, area_eq_lo, area_eq_hi);
    let comp_eq_val = compile(&doc_eq_val.to_string(), &fonts, &images).unwrap();
    let mut sess_eq_val = comp_eq_val
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.0 },
        })
        .unwrap();
    let mid_eq_val = sess_eq_val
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
    let node_ev = *comp_eq_val.doc().pages[0]
        .node_by_element_id
        .get("area")
        .unwrap();
    let lo_ev = comp_eq_val.layout().node(node_ev).unwrap();
    let LaidOutNodeKind::Chart(sc_ev) = &lo_ev.kind else {
        panic!("expected chart");
    };
    let ev_mid_x =
        (lo_ev.rect.x().get() + sc_ev.plot_box.x().get() + 0.5 * sc_ev.plot_box.width().get())
            .round() as u32;
    let ev_y50 =
        (lo_ev.rect.y().get() + sc_ev.plot_box.y().get() + 0.5 * sc_ev.plot_box.height().get())
            .round() as u32;
    let below_50 = pixel_at(&mid_eq_val, ev_mid_x, ev_y50 + 8);
    let above_50 = pixel_at(&mid_eq_val, ev_mid_x, ev_y50.saturating_sub(8));
    assert!(
        below_50[2] > below_50[0].saturating_add(40),
        "equal-count stackedArea must be filled just below midpoint y=50, got {below_50:?}"
    );
    assert!(
        above_50[0] > 235 && above_50[1] > 235 && above_50[2] > 235,
        "equal-count stackedArea must be clean above midpoint y=50, got {above_50:?}"
    );

    // Beat-0 wipe: 0 on to_state: outgoing stackedArea shrinks toward BaselineY and converges cleanly.
    let doc_eq = two_page_doc(360.0, 220.0, area_3.clone(), area_3);
    let comp_eq = compile(&doc_eq.to_string(), &fonts, &images).unwrap();
    let wipe_zero_to = FrameState {
        overrides: vec![TargetOverride {
            target: FrameTarget::ChartRole {
                id: "area".to_owned(),
                role: ChartRole::Data,
            },
            opacity: None,
            transform: None,
            wipe: Some(WipeReveal {
                progress: 0.0,
                bounds: WipeBounds::PlotBox,
            }),
            stroke_reveal: None,
        }],
        ..Default::default()
    };
    assert_eq!(
        morph_actor_mode_for(&comp_eq, 0, 1, None, Some(&wipe_zero_to), "area"),
        MorphActorMode::Chart
    );
    let mut sess_eq = comp_eq
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.0 },
        })
        .unwrap();
    let f_mid = sess_eq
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
                to_state: Some(wipe_zero_to.clone()),
            },
        )
        .unwrap();
    let f_near1 = sess_eq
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
                to_state: Some(wipe_zero_to.clone()),
            },
        )
        .unwrap();
    let f1 = sess_eq
        .render_transition(
            &page_id("p1"),
            &page_id("p2"),
            &TransitionSpec {
                kind: TransitionKind::Morph {
                    exclude: Vec::new(),
                    pairs: Vec::new(),
                },
                progress: 1.0,
                from_state: None,
                to_state: Some(wipe_zero_to),
            },
        )
        .unwrap();
    // At p=0.5, top region (y=60..90 where Cloud sat at y=60..80% of plot height) must be empty
    // because BaselineY scaling shrunk the bands down to 50% height toward the bottom baseline!
    let top_green = count_pixels_in_rect(&f_mid, 100, 50, 260, 85, |px| {
        px[1] > px[0].saturating_add(15) && px[1] > px[2].saturating_add(15)
    });
    assert_eq!(
        top_green, 0,
        "beat-0 wipe:0 stackedArea must shrink down toward BaselineY at p=0.5"
    );
    let bottom_blue = count_pixels_in_rect(&f_mid, 100, 145, 260, 185, |px| {
        px[2] > px[0].saturating_add(15)
    });
    assert!(
        bottom_blue > 200,
        "shrunk stackedArea band near BaselineY must remain visible at p=0.5 (got {bottom_blue})"
    );
    // Inside plot_box interior, outgoing stackedArea converges tightly to p=1.0 (zero pop!),
    // and whole-frame mean abs diff (including axis tick baseline snapping) stays < 0.5.
    let node_area = *comp_eq.doc().pages[0]
        .node_by_element_id
        .get("area")
        .unwrap();
    let lo_area = comp_eq.layout().node(node_area).unwrap();
    let LaidOutNodeKind::Chart(sc_area) = &lo_area.kind else {
        panic!("expected chart");
    };
    let pb_x0 = (lo_area.rect.x().get() + sc_area.plot_box.x().get()) as u32;
    let pb_y0 = (lo_area.rect.y().get() + sc_area.plot_box.y().get()) as u32;
    let pb_x1 = (lo_area.rect.x().get()
        + sc_area.plot_box.x().get()
        + sc_area.plot_box.width().get()) as u32;
    let pb_y1 = (lo_area.rect.y().get()
        + sc_area.plot_box.y().get()
        + sc_area.plot_box.height().get()) as u32;
    let plot_diff = max_channel_diff_in_rect(&f_near1, &f1, pb_x0, pb_y0, pb_x1, pb_y1);
    assert!(
        plot_diff.0 <= 10 && mean_abs_diff(&f_near1, &f1) < 0.5,
        "beat-0 wipe:0 must converge smoothly at p=0.99 -> p=1.0 (plot_diff={plot_diff:?}, mean={})",
        mean_abs_diff(&f_near1, &f1)
    );
}

// ============================================================================
// Scenario 5: scatter <-> bubble, TriangleUp <-> TriangleDown, bar <-> lollipop
// ============================================================================

#[test]
fn scenario5_scatter_to_bubble_and_triangle_up_to_down_non_collapse() {
    let fonts = latin_fonts();
    let images = ImageAssets::new();

    // Direct unit test falsifying naive shift=0 collapse on TriangleUp <-> TriangleDown!
    let tri_up = vec![(0.0, -10.0), (8.66, 5.0), (-8.66, 5.0)];
    let mut tri_down = vec![(0.0, 10.0), (-8.66, -5.0), (8.66, -5.0)];
    align_closed_winding(&tri_up, &mut tri_down);
    let shift = best_cyclic_shift(&tri_up, &tri_down);
    assert_ne!(
        shift, 0,
        "opposite triangles must pick non-zero cyclic shift"
    );
    let (tail, head) = tri_down.split_at(shift);
    let mid_tri: Vec<(f64, f64)> = tri_up
        .iter()
        .zip(head.iter().chain(tail.iter()))
        .map(|(&(ax, ay), &(bx, by))| (0.5 * (ax + bx), 0.5 * (ay + by)))
        .collect();
    assert!(
        signed_area(&mid_tri).abs() > 0.5 * signed_area(&tri_up).abs(),
        "TriangleUp <-> TriangleDown midpoint must preserve large non-zero area"
    );
    // Also verify resampled polygon path preserves perimeter & non-collapse.
    let res = resample_closed_polygon(&tri_up, 64).unwrap();
    assert_eq!(res.len(), 64);

    // 1. Single-series labeled scatter (Circle) -> single-series labeled bubble (Circle)
    let scatter_p = json!({
        "type": "box",
        "width": 360.0,
        "height": 220.0,
        "child": {
            "type": "chart",
            "id": "xy",
            "spec": {
                "type": "scatter",
                "series": [{
                    "name": "Firms",
                    "color": "#ff0000",
                    "shape": "circle",
                    "points": [{ "x": 20.0, "y": 20.0, "label": "Acme" }]
                }],
                "xLim": [0.0, 100.0],
                "yLim": [0.0, 100.0]
            }
        }
    });
    let bubble_p = json!({
        "type": "box",
        "width": 360.0,
        "height": 220.0,
        "child": {
            "type": "chart",
            "id": "xy",
            "spec": {
                "type": "bubble",
                "series": [{
                    "name": "Portfolio",
                    "color": "#0000ff",
                    "points": [{ "x": 80.0, "y": 80.0, "size": 100.0, "label": "Acme" }]
                }],
                "xLim": [0.0, 100.0],
                "yLim": [0.0, 100.0],
                "fillOpacity": 1.0
            }
        }
    });
    let doc_sb = two_page_doc(360.0, 220.0, scatter_p, bubble_p);
    let comp_sb = compile(&doc_sb.to_string(), &fonts, &images).unwrap();
    assert!(!comp_sb.has_errors(), "{:?}", comp_sb.diagnostics());

    let node_a = *comp_sb.doc().pages[0].node_by_element_id.get("xy").unwrap();
    let node_b = *comp_sb.doc().pages[1].node_by_element_id.get("xy").unwrap();
    let lo_a = comp_sb.layout().node(node_a).unwrap();
    let lo_b = comp_sb.layout().node(node_b).unwrap();
    let (LaidOutNodeKind::Chart(sc_a), LaidOutNodeKind::Chart(sc_b)) = (&lo_a.kind, &lo_b.kind)
    else {
        panic!("expected charts");
    };
    let find_first_circle = |sc: &ChartScene, ox: f32, oy: f32| -> (f32, f32) {
        for p in &sc.primitives {
            if let ChartPrimitive::ClipRect { children, .. } = p {
                for c in children {
                    if let ChartPrimitive::Tagged {
                        tag:
                            ChartTag::Target {
                                target: ChartTarget::XyPoint { .. },
                                ..
                            },
                        children: leaves,
                    } = c
                    {
                        for l in leaves {
                            if let ChartPrimitive::Circle { center, .. } = l {
                                return (ox + center.x.get(), oy + center.y.get());
                            }
                        }
                    }
                }
            }
        }
        panic!("expected XyPoint Circle");
    };
    let c_a = find_first_circle(sc_a, lo_a.rect.x().get(), lo_a.rect.y().get());
    let c_b = find_first_circle(sc_b, lo_b.rect.x().get(), lo_b.rect.y().get());
    let mid_cx = (0.5 * (c_a.0 + c_b.0)).round() as u32;
    let mid_cy = (0.5 * (c_a.1 + c_b.1)).round() as u32;

    let mut sess_sb = comp_sb
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.0 },
        })
        .unwrap();
    let mid_sb = sess_sb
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
    let cpx = pixel_at(&mid_sb, mid_cx, mid_cy);
    assert!(
        (i32::from(cpx[0]) - 128).abs() <= 6 && cpx[1] <= 6 && (i32::from(cpx[2]) - 128).abs() <= 6,
        "scatter <-> bubble must morph Circle<->Circle to purple midpoint at ({mid_cx},{mid_cy}), got {cpx:?}"
    );

    // 2. End-to-end raster test: scatter TriangleUp -> TriangleDown at identical (50, 50)
    let tri_scatter = |shape: &str| {
        json!({
            "type": "box",
            "width": 320.0,
            "height": 220.0,
            "child": {
                "type": "chart",
                "id": "tri",
                "spec": {
                    "type": "scatter",
                    "series": [{
                        "name": "S",
                        "color": "#dc2626",
                        "shape": shape,
                        "points": [{ "x": 50.0, "y": 50.0, "label": "P1" }]
                    }],
                    "xLim": [0.0, 100.0],
                    "yLim": [0.0, 100.0]
                }
            }
        })
    };
    let doc_tri = two_page_doc(
        320.0,
        220.0,
        tri_scatter("triangleUp"),
        tri_scatter("triangleDown"),
    );
    let comp_tri = compile(&doc_tri.to_string(), &fonts, &images).unwrap();
    let mut sess_tri = comp_tri
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 2.0 },
        })
        .unwrap();
    let mid_tri_frame = sess_tri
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
    let red_px = count_pixels_in_rect(&mid_tri_frame, 0, 0, 640, 440, |px| {
        px[0] > 180 && px[1] < 100 && px[2] < 100
    });
    assert!(
        red_px >= 40,
        "TriangleUp <-> TriangleDown must retain substantial painted red area at p=0.5 (got {red_px}px)"
    );
}

#[test]
fn scenario5_bar_to_lollipop_and_lollipop_to_lollipop() {
    let fonts = latin_fonts();
    let images = ImageAssets::new();

    let bar_page = |style: &str, v0: f64, color: &str| {
        json!({
            "type": "box",
            "width": 320.0,
            "height": 220.0,
            "child": {
                "type": "chart",
                "id": "bl",
                "spec": {
                    "type": "timelineBars",
                    "style": style,
                    "categories": ["Alpha", "Beta"],
                    "values": [v0, 40.0],
                    "actualColor": color,
                    "yLim": [0.0, 100.0]
                }
            }
        })
    };

    // 1. lollipop <-> lollipop: stem Line + dot Circle morph directly.
    let doc_ll = two_page_doc(
        320.0,
        220.0,
        bar_page("lollipop", 20.0, "#ff0000"),
        bar_page("lollipop", 80.0, "#0000ff"),
    );
    let comp_ll = compile(&doc_ll.to_string(), &fonts, &images).unwrap();
    let mut sess_ll = comp_ll
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.0 },
        })
        .unwrap();
    let mid_ll = sess_ll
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
    let node_a = *comp_ll.doc().pages[0].node_by_element_id.get("bl").unwrap();
    let node_b = *comp_ll.doc().pages[1].node_by_element_id.get("bl").unwrap();
    let (LaidOutNodeKind::Chart(sa), LaidOutNodeKind::Chart(sb)) = (
        &comp_ll.layout().node(node_a).unwrap().kind,
        &comp_ll.layout().node(node_b).unwrap().kind,
    ) else {
        panic!("expected charts");
    };
    let find_dot = |sc: &ChartScene| -> (f32, f32) {
        for p in &sc.primitives {
            if let ChartPrimitive::Tagged {
                tag:
                    ChartTag::Target {
                        target: ChartTarget::Bar { category_index: 0 },
                        part: ChartPart::Marker,
                        ..
                    },
                children,
            } = p
                && let Some(ChartPrimitive::Circle { center, .. }) = children.first()
            {
                return (center.x.get(), center.y.get());
            }
        }
        panic!("expected lollipop dot");
    };
    let d_a = find_dot(sa);
    let d_b = find_dot(sb);
    let dmx = (0.5 * (d_a.0 + d_b.0)).round() as u32;
    let dmy = (0.5 * (d_a.1 + d_b.1)).round() as u32;
    let dot_px = pixel_at(&mid_ll, dmx, dmy);
    assert!(
        (i32::from(dot_px[0]) - 128).abs() <= 10
            && dot_px[1] <= 12
            && (i32::from(dot_px[2]) - 128).abs() <= 10,
        "lollipop <-> lollipop dot must morph Circle<->Circle to purple at ({dmx},{dmy}), got {dot_px:?}"
    );

    // 2. bar <-> lollipop: bar Rect pairs with dot Circle via cross-kind centroid crossfade,
    //    and stem Line grows from BaselineY behind the dot!
    let doc_bl = two_page_doc(
        320.0,
        220.0,
        bar_page("bar", 80.0, "#ff0000"),
        bar_page("lollipop", 80.0, "#0000ff"),
    );
    let comp_bl = compile(&doc_bl.to_string(), &fonts, &images).unwrap();
    let mut sess_bl = comp_bl
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.0 },
        })
        .unwrap();
    let mid_bl = sess_bl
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
    assert_all_opaque(&mid_bl);
    // Midpoint between bar Rect centroid (~y for val=40) and dot Circle center (~y for val=80)
    // sits at ~y for val=60, where cross-kind centroid crossfade paints blended ink!
    let bar_rect =
        find_chart_target_rect(&comp_bl, 0, "bl", &ChartTarget::Bar { category_index: 0 });
    let bar_cy = bar_rect.y().get() + 0.5 * bar_rect.height().get();
    let dot_y_b = bar_rect.y().get(); // top of bar == value 80 dot center!
    let cross_cx = (bar_rect.x().get() + 0.5 * bar_rect.width().get()).round() as u32;
    let cross_cy = (0.5 * (bar_cy + dot_y_b)).round() as u32;
    let cross_px = pixel_at(&mid_bl, cross_cx, cross_cy);
    assert!(
        cross_px[0] > 100 && cross_px[2] > 100 && cross_px[1] < 180,
        "bar <-> lollipop must crossfade bar Rect and dot Circle at midpoint centroid ({cross_cx},{cross_cy}), got {cross_px:?}"
    );
    // Right above the baseline (value ~5, well below the gliding bar's bottom edge ~value 20!),
    // the entering LollipopStem Line grown from BaselineY to 50% height MUST be visibly tinted
    // on the centerline while white 10px to the side!
    let stem_y = (bar_rect.y().get() + bar_rect.height().get() - 8.0).round() as u32;
    let stem_blue = count_pixels_in_rect(
        &mid_bl,
        cross_cx.saturating_sub(2),
        stem_y.saturating_sub(4),
        cross_cx + 3,
        stem_y + 4,
        |px| px[2] > px[0].saturating_add(20),
    );
    assert!(
        stem_blue >= 4,
        "entering lollipop stem must grow from BaselineY at ({cross_cx},{stem_y}), got {stem_blue} blue px"
    );
    let side_px = pixel_at(&mid_bl, cross_cx + 12, stem_y);
    assert!(
        side_px[0] > 240 && side_px[1] > 240 && side_px[2] > 240,
        "beside lollipop stem near baseline must be clean white, got {side_px:?}"
    );
}

// ============================================================================
// Scenario 6: Line series Path<->Path, emphasis z-order, style crossfade,
//             gapMode: "break", multi-marker center scaling, paired stroke_reveal: 0
// ============================================================================

#[test]
fn scenario6_line_series_emphasis_style_breaks_markers_and_stroke_reveal_zero() {
    let fonts = latin_fonts();
    let images = ImageAssets::new();

    // 1. Muted red series (with circle markers) crossing Primary blue series + Solid->Dashed +
    //    differing category count (4 -> 6) smooth spline resampling!
    let lines_a = json!({
        "type": "box",
        "width": 360.0,
        "height": 220.0,
        "child": {
            "type": "chart",
            "id": "ln",
            "spec": {
                "type": "multiScenarioLines",
                "interpolation": "smooth",
                "categories": ["A", "B", "C", "D"],
                "series": [
                    {
                        "name": "PrimaryLine",
                        "values": [50.0, 50.0, 50.0, 50.0],
                        "color": "#0000ff",
                        "emphasis": "primary",
                        "marker": "none",
                        "lineStyle": "solid"
                    },
                    {
                        "name": "SecondaryLine",
                        "values": [35.0, 45.0, 60.0, 70.0],
                        "color": "#16a34a",
                        "emphasis": "secondary",
                        "lineStyle": "solid"
                    },
                    {
                        "name": "MutedLine",
                        "values": [20.0, 50.0, 50.0, 80.0],
                        "color": "#ff0000",
                        "emphasis": "muted",
                        "marker": "circle",
                        "lineStyle": "solid"
                    }
                ],
                "yLim": [0.0, 100.0]
            }
        }
    });
    let lines_b = json!({
        "type": "box",
        "width": 360.0,
        "height": 220.0,
        "child": {
            "type": "chart",
            "id": "ln",
            "spec": {
                "type": "multiScenarioLines",
                "interpolation": "smooth",
                "categories": ["A", "B", "C", "D", "E", "F"],
                "series": [
                    {
                        "name": "PrimaryLine",
                        "values": [50.0, 50.0, 50.0, 50.0, 50.0, 50.0],
                        "color": "#0000ff",
                        "emphasis": "primary",
                        "marker": "none",
                        "lineStyle": "dashed"
                    },
                    {
                        "name": "SecondaryLine",
                        "values": [35.0, 42.0, 50.0, 58.0, 65.0, 70.0],
                        "color": "#16a34a",
                        "emphasis": "secondary",
                        "lineStyle": "solid"
                    },
                    {
                        "name": "MutedLine",
                        "values": [20.0, 50.0, 50.0, 50.0, 50.0, 80.0],
                        "color": "#ff0000",
                        "emphasis": "muted",
                        "marker": "circle",
                        "lineStyle": "solid"
                    }
                ],
                "yLim": [0.0, 100.0]
            }
        }
    });
    let doc_ln = two_page_doc(360.0, 220.0, lines_a, lines_b);
    let comp_ln = compile(&doc_ln.to_string(), &fonts, &images).unwrap();
    assert!(!comp_ln.has_errors(), "{:?}", comp_ln.diagnostics());
    let mut sess_ln = comp_ln
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 2.0 },
        })
        .unwrap();
    let mid_ln = sess_ln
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
    assert_all_opaque(&mid_ln);

    // At y == 50% of plot height (crossing of Muted red markers and Primary blue stroke),
    // verify BOTH:
    // 1) Exact MutedLine marker crossings on y = 50 have Primary blue painted ABOVE Muted red
    //    (zero red-dominant centerline pixels at the crossing, Primary blue dominates, while
    //    red marker petals remain clearly visible above/below the 2pt Primary stroke at 2x scale).
    // 2) Along y_mid, Solid -> Dashed cross-fade renders BOTH solid dash-overlap pixels
    //    (`px[2] > 230 && px[0] < 30`) AND half-blended dash-gap pixels
    //    (`px[2] > 230 && px[0] > 90 && px[0] < 170`).
    let scale_ln = 2.0_f32;
    let node_ln_a = *comp_ln.doc().pages[0].node_by_element_id.get("ln").unwrap();
    let node_ln_b = *comp_ln.doc().pages[1].node_by_element_id.get("ln").unwrap();
    let lo_ln = comp_ln.layout().node(node_ln_a).unwrap();
    let lo_ln_b = comp_ln.layout().node(node_ln_b).unwrap();
    let LaidOutNodeKind::Chart(sc_ln) = &lo_ln.kind else {
        panic!("expected chart");
    };
    let LaidOutNodeKind::Chart(sc_ln_b) = &lo_ln_b.kind else {
        panic!("expected chart");
    };
    let y_mid =
        ((lo_ln.rect.y().get() + sc_ln.plot_box.y().get() + 0.5 * sc_ln.plot_box.height().get())
            * scale_ln)
            .round() as u32;
    let extract_muted_markers = |lo_rect: Rect, sc: &ChartScene| -> Vec<(f32, f32)> {
        let mut pts = Vec::new();
        for p in &sc.primitives {
            if let ChartPrimitive::ClipRect { children, .. } = p {
                for c in children {
                    if let ChartPrimitive::Tagged {
                        tag:
                            ChartTag::Target {
                                target: ChartTarget::Series { series_index: 2 },
                                part: ChartPart::Marker,
                                ..
                            },
                        children: leaves,
                    } = c
                    {
                        for leaf in leaves {
                            if let ChartPrimitive::Circle { center, .. } = leaf {
                                pts.push((
                                    (lo_rect.x().get() + center.x.get()) * scale_ln,
                                    (lo_rect.y().get() + center.y.get()) * scale_ln,
                                ));
                            }
                        }
                    }
                }
            }
        }
        pts
    };
    let muted_a = extract_muted_markers(lo_ln.rect, sc_ln);
    let muted_b = extract_muted_markers(lo_ln_b.rect, sc_ln_b);
    assert!(
        muted_a.len() >= 4 && muted_b.len() >= 6,
        "expected MutedLine circle markers on both endpoints (a={}, b={})",
        muted_a.len(),
        muted_b.len()
    );
    // Markers at index 1 and 2 lie on y = 50 on both endpoints -> morphed midpoints sit directly
    // on y_mid under the Primary blue stroke.
    let mut blue_dominant_crossings = 0_usize;
    for idx in [1_usize, 2_usize] {
        let mx = (0.5 * (muted_a[idx].0 + muted_b[idx].0)).round() as u32;
        let my = (0.5 * (muted_a[idx].1 + muted_b[idx].1)).round() as u32;
        assert!(
            my.abs_diff(y_mid) <= 2,
            "MutedLine marker {idx} must cross y_mid={y_mid} (got my={my})"
        );
        // Confirm the MutedLine red marker petals actually occupy (mx, y_mid ± 4) off-centerline.
        let red_marker_off_center = count_pixels_in_rect(
            &mid_ln,
            mx.saturating_sub(4),
            y_mid.saturating_sub(6),
            mx + 5,
            y_mid + 7,
            |px| px[0] > px[2].saturating_add(40),
        );
        assert!(
            red_marker_off_center >= 8,
            "expected visible MutedLine red marker around crossing ({mx},{y_mid}), got {red_marker_off_center} red px"
        );
        // Right on the centerline across the marker crossing, Muted red must NEVER dominate!
        let red_on_crossing_center = count_pixels_in_rect(
            &mid_ln,
            mx.saturating_sub(3),
            y_mid,
            mx + 4,
            y_mid + 1,
            |px| px[0] > px[2].saturating_add(40),
        );
        assert_eq!(
            red_on_crossing_center, 0,
            "Muted red marker must never paint above Primary blue centerline at crossing ({mx},{y_mid})"
        );
        let crossing_px = pixel_at(&mid_ln, mx, y_mid);
        if crossing_px[2] > crossing_px[0].saturating_add(40) {
            blue_dominant_crossings += 1;
        }
    }
    assert!(
        blue_dominant_crossings >= 1,
        "Primary blue must dominate (px[2] > px[0] + 40) at a MutedLine marker crossing on y_mid={y_mid}"
    );

    let plot_x0 = ((lo_ln.rect.x().get() + sc_ln.plot_box.x().get() + 4.0) * scale_ln) as u32;
    let plot_x1 = ((lo_ln.rect.x().get() + sc_ln.plot_box.x().get() + sc_ln.plot_box.width().get()
        - 4.0)
        * scale_ln) as u32;
    let solid_dash_overlap =
        count_pixels_in_rect(&mid_ln, plot_x0, y_mid, plot_x1, y_mid + 1, |px| {
            px[2] > 230 && px[0] < 30
        });
    let half_blended_dash_gap =
        count_pixels_in_rect(&mid_ln, plot_x0, y_mid, plot_x1, y_mid + 1, |px| {
            px[2] > 230 && px[0] > 90 && px[0] < 170
        });
    assert!(
        solid_dash_overlap >= 160 && half_blended_dash_gap >= 20,
        "Solid->Dashed cross-fade along y_mid must render both solid dash overlaps (>=160, got {solid_dash_overlap}) and half-blended dash gaps (>=20, got {half_blended_dash_gap})"
    );

    // 2. gapMode: "break" multi-Path series + unmatched multi-marker per-point Center(pt_i) scaling!
    let gap_a = json!({
        "type": "box",
        "width": 360.0,
        "height": 220.0,
        "child": {
            "type": "chart",
            "id": "gap",
            "spec": {
                "type": "multiScenarioLines",
                "gapMode": "break",
                "categories": ["C0", "C1", "C2", "C3", "C4"],
                "series": [
                    { "name": "Broken", "values": [20.0, 40.0, null, 60.0, 80.0], "color": "#2563eb" }
                ],
                "yLim": [0.0, 100.0]
            }
        }
    });
    let gap_b = json!({
        "type": "box",
        "width": 360.0,
        "height": 220.0,
        "child": {
            "type": "chart",
            "id": "gap",
            "spec": {
                "type": "multiScenarioLines",
                "gapMode": "break",
                "categories": ["C0", "C1", "C2", "C3", "C4"],
                "series": [
                    { "name": "Broken", "values": [25.0, 45.0, 55.0, 65.0, 85.0], "color": "#2563eb" },
                    { "name": "Entering", "values": [85.0, null, null, null, 15.0], "color": "#dc2626", "marker": "circle" }
                ],
                "yLim": [0.0, 100.0]
            }
        }
    });
    let doc_gap = two_page_doc(360.0, 220.0, gap_a, gap_b);
    let comp_gap = compile(&doc_gap.to_string(), &fonts, &images).unwrap();
    assert!(!comp_gap.has_errors(), "{:?}", comp_gap.diagnostics());
    let mut sess_gap = comp_gap
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.0 },
        })
        .unwrap();
    let mid_gap = sess_gap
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
    // Locate Entering series's second marker center (at C4, value 15, far right bottom):
    // If all markers wrongly scaled around marker 0 (C0, value 85, far left top), marker 1 would
    // slide ~25px toward top-left! Verify red ink sits right at marker 1's own center!
    let node_gb = *comp_gap.doc().pages[1]
        .node_by_element_id
        .get("gap")
        .unwrap();
    let lo_gb = comp_gap.layout().node(node_gb).unwrap();
    let LaidOutNodeKind::Chart(sc_gb) = &lo_gb.kind else {
        panic!("expected chart");
    };
    let mut entering_centers = Vec::new();
    for p in &sc_gb.primitives {
        if let ChartPrimitive::ClipRect { children, .. } = p {
            for c in children {
                if let ChartPrimitive::Tagged {
                    tag:
                        ChartTag::Target {
                            target: ChartTarget::Series { series_index: 1 },
                            part: ChartPart::Marker,
                            ..
                        },
                    children: leaves,
                } = c
                {
                    for l in leaves {
                        if let ChartPrimitive::Circle { center, .. } = l {
                            entering_centers.push((
                                lo_gb.rect.x().get() + center.x.get(),
                                lo_gb.rect.y().get() + center.y.get(),
                            ));
                        }
                    }
                }
            }
        }
    }
    assert_eq!(entering_centers.len(), 2);
    let (m1x, m1y) = (
        entering_centers[1].0.round() as u32,
        entering_centers[1].1.round() as u32,
    );
    let red_at_m1 = count_pixels_in_rect(
        &mid_gap,
        m1x.saturating_sub(2),
        m1y.saturating_sub(2),
        m1x + 3,
        m1y + 3,
        |px| px[0] > 180 && px[0] > px[2].saturating_add(30),
    );
    assert!(
        red_at_m1 >= 4,
        "entering marker 1 must scale around its own Center ({m1x},{m1y}), found {red_at_m1} red px"
    );

    // 3. xyLines with paired stroke_reveal: 0 on to_state hides both stroke AND markers without pop.
    let xy_lines = json!({
        "type": "box",
        "width": 340.0,
        "height": 220.0,
        "child": {
            "type": "chart",
            "id": "xyl",
            "spec": {
                "type": "xyLines",
                "series": [{
                    "name": "Curve",
                    "color": "#dc2626",
                    "marker": "circle",
                    "points": [
                        { "x": 10.0, "y": 20.0 },
                        { "x": 50.0, "y": 75.0 },
                        { "x": 90.0, "y": 40.0 }
                    ]
                }],
                "xLim": [0.0, 100.0],
                "yLim": [0.0, 100.0]
            }
        }
    });
    let doc_xy = two_page_doc(340.0, 220.0, xy_lines.clone(), xy_lines);
    let comp_xy = compile(&doc_xy.to_string(), &fonts, &images).unwrap();
    let sr_zero = FrameState {
        overrides: vec![TargetOverride {
            target: FrameTarget::Chart {
                id: "xyl".to_owned(),
                target: ChartTarget::Series { series_index: 0 },
                part: Some(ChartPart::Stroke),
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
    assert_eq!(
        morph_actor_mode_for(&comp_xy, 0, 1, None, Some(&sr_zero), "xyl"),
        MorphActorMode::Chart
    );
    let mut sess_xy = comp_xy
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.0 },
        })
        .unwrap();
    let f_xy_near1 = sess_xy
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
                to_state: Some(sr_zero.clone()),
            },
        )
        .unwrap();
    let f_xy_1 = sess_xy
        .render_transition(
            &page_id("p1"),
            &page_id("p2"),
            &TransitionSpec {
                kind: TransitionKind::Morph {
                    exclude: Vec::new(),
                    pairs: Vec::new(),
                },
                progress: 1.0,
                from_state: None,
                to_state: Some(sr_zero),
            },
        )
        .unwrap();
    let node_xy = *comp_xy.doc().pages[0]
        .node_by_element_id
        .get("xyl")
        .unwrap();
    let lo_xy = comp_xy.layout().node(node_xy).unwrap();
    let LaidOutNodeKind::Chart(sc_xy) = &lo_xy.kind else {
        panic!("expected chart");
    };
    let xy_x0 = (lo_xy.rect.x().get() + sc_xy.plot_box.x().get()) as u32;
    let xy_y0 = (lo_xy.rect.y().get() + sc_xy.plot_box.y().get()) as u32;
    let xy_x1 =
        (lo_xy.rect.x().get() + sc_xy.plot_box.x().get() + sc_xy.plot_box.width().get()) as u32;
    let xy_y1 =
        (lo_xy.rect.y().get() + sc_xy.plot_box.y().get() + sc_xy.plot_box.height().get()) as u32;
    let xy_plot_diff = max_channel_diff_in_rect(&f_xy_near1, &f_xy_1, xy_x0, xy_y0, xy_x1, xy_y1);
    assert!(
        xy_plot_diff.0 <= 10 && mean_abs_diff(&f_xy_near1, &f_xy_1) < 0.5,
        "paired stroke_reveal:0 must hide both stroke and markers with zero pop at p=1 (plot_diff={xy_plot_diff:?}, mean={})",
        mean_abs_diff(&f_xy_near1, &f_xy_1)
    );
}

// ============================================================================
// Scenario 7: Treemap / GroupedTreemap, Sankey + SankeyStage, Pie <-> Donut
// ============================================================================

#[test]
fn scenario7_treemap_and_grouped_treemap_squarified_and_columns() {
    let fonts = latin_fonts();
    let images = ImageAssets::new();

    // Flat treemap with sort: "descending" where Alpha and Beta swap rank across slides!
    let tm_page = |a_val: f64, b_val: f64| {
        json!({
            "type": "box",
            "width": 320.0,
            "height": 200.0,
            "child": {
                "type": "chart",
                "id": "tm",
                "spec": {
                    "type": "treemap",
                    "sort": "descending",
                    "items": [
                        { "label": "Alpha", "value": a_val, "color": "#ff0000" },
                        { "label": "Beta", "value": b_val, "color": "#0000ff" }
                    ]
                }
            }
        })
    };
    let doc_tm = two_page_doc(320.0, 200.0, tm_page(80.0, 20.0), tm_page(20.0, 80.0));
    let comp_tm = compile(&doc_tm.to_string(), &fonts, &images).unwrap();
    assert!(!comp_tm.has_errors(), "{:?}", comp_tm.diagnostics());

    let ra = find_chart_target_rect(
        &comp_tm,
        0,
        "tm",
        &ChartTarget::Tile {
            group_index: None,
            item_index: 0,
        },
    );
    let rb = find_chart_target_rect(
        &comp_tm,
        1,
        "tm",
        &ChartTarget::Tile {
            group_index: None,
            item_index: 0,
        },
    );
    assert!(
        (ra.x().get() - rb.x().get()).abs() > 80.0,
        "sort:descending must flip Alpha's horizontal position across slides"
    );

    let mut sess_tm = comp_tm
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.0 },
        })
        .unwrap();
    let mid_tm = sess_tm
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
    // Alpha (item 0) morphs from left (width ~80%) to right (width ~20%): at p=0.5, midpoint rect
    // sits centered horizontally with pure red fill (not purple blended with Beta!).
    let mid_x = (0.5 * (ra.x().get() + rb.x().get()) + 0.25 * (ra.width().get() + rb.width().get()))
        .round() as u32;
    let mid_y = (ra.y().get() + 0.8 * ra.height().get()).round() as u32;
    let px = pixel_at(&mid_tm, mid_x, mid_y);
    assert!(
        px[0] > 200 && px[1] < 40 && px[2] < 40,
        "treemap tile Alpha must morph geometrically as red to ({mid_x},{mid_y}), got {px:?}"
    );

    // GroupedTreemap in both squarified and columns modes: group frame strictly behind child tiles!
    let gtm_page = |tiling: &str, v1: f64, v2: f64| {
        json!({
            "type": "box",
            "width": 360.0,
            "height": 220.0,
            "child": {
                "type": "chart",
                "id": "gtm",
                "spec": {
                    "type": "groupedTreemap",
                    "tiling": tiling,
                    "sort": "descending",
                    "showGroupTotals": tiling == "columns",
                    "groups": [
                        {
                            "label": "EMEA",
                            "color": "#2563eb",
                            "items": [
                                { "label": "UK", "value": v1 },
                                { "label": "DE", "value": v2 }
                            ]
                        },
                        {
                            "label": "APAC",
                            "color": "#16a34a",
                            "items": [
                                { "label": "JP", "value": v2 },
                                { "label": "AU", "value": v1 }
                            ]
                        }
                    ]
                }
            }
        })
    };
    for tiling in ["squarified", "columns"] {
        let doc_g = two_page_doc(
            360.0,
            220.0,
            gtm_page(tiling, 60.0, 20.0),
            gtm_page(tiling, 25.0, 75.0),
        );
        let comp_g = compile(&doc_g.to_string(), &fonts, &images).unwrap();
        assert!(!comp_g.has_errors(), "{:?}", comp_g.diagnostics());
        let mut sess_g = comp_g
            .raster_session(&RasterOptions {
                size: RasterSize::Scale { scale: 1.0 },
            })
            .unwrap();
        let mid_g = sess_g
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
        assert_all_opaque(&mid_g);
        let blue_tiles =
            count_pixels_in_rect(&mid_g, 0, 0, 360, 220, |px| px[2] > 180 && px[0] < 90);
        let green_tiles =
            count_pixels_in_rect(&mid_g, 0, 0, 360, 220, |px| px[1] > 130 && px[0] < 80);
        assert!(
            blue_tiles > 1000 && green_tiles > 1000,
            "groupedTreemap ({tiling}) child tiles must paint strictly above group frames (blue={blue_tiles}, green={green_tiles})"
        );
    }
}

#[test]
fn scenario7_sankey_ribbons_and_virtual_sankey_stage_override() {
    let fonts = latin_fonts();
    let images = ImageAssets::new();

    let sankey_page = |v_top: f64, v_bot: f64| {
        json!({
            "type": "box",
            "width": 360.0,
            "height": 220.0,
            "child": {
                "type": "chart",
                "id": "sk",
                "spec": {
                    "type": "sankey",
                    "stages": [
                        {
                            "label": "Input",
                            "nodes": [
                                { "id": "rev", "label": "Revenue", "color": "#2563eb" }
                            ]
                        },
                        {
                            "label": "Split",
                            "nodes": [
                                { "id": "cost", "label": "COGS", "color": "#dc2626" },
                                { "id": "gp", "label": "Profit", "color": "#16a34a" }
                            ]
                        }
                    ],
                    "links": [
                        { "source": "rev", "target": "cost", "value": v_top },
                        { "source": "rev", "target": "gp", "value": v_bot }
                    ],
                    "fillOpacity": 0.45
                }
            }
        })
    };

    let doc_sk = two_page_doc(
        360.0,
        220.0,
        sankey_page(30.0, 70.0),
        sankey_page(70.0, 30.0),
    );
    let comp_sk = compile(&doc_sk.to_string(), &fonts, &images).unwrap();
    assert!(!comp_sk.has_errors(), "{:?}", comp_sk.diagnostics());
    assert_eq!(
        morph_actor_mode_for(&comp_sk, 0, 1, None, None, "sk"),
        MorphActorMode::Chart
    );

    // Hide entire Stage 1 via virtual `ChartTarget::SankeyStage { stage_index: 1 }` on to_state!
    let hide_stage1 = FrameState {
        overrides: vec![TargetOverride {
            target: FrameTarget::Chart {
                id: "sk".to_owned(),
                target: ChartTarget::SankeyStage { stage_index: 1 },
                part: None,
            },
            opacity: Some(0.0),
            transform: None,
            wipe: None,
            stroke_reveal: None,
        }],
        ..Default::default()
    };
    assert_eq!(
        morph_actor_mode_for(&comp_sk, 0, 1, None, Some(&hide_stage1), "sk"),
        MorphActorMode::Chart
    );

    let mut sess_sk = comp_sk
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.0 },
        })
        .unwrap();
    let f_rest_mid = sess_sk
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
    let f_stage_hidden_mid = sess_sk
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
                to_state: Some(hide_stage1.clone()),
            },
        )
        .unwrap();
    let f_stage_hidden_near1 = sess_sk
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
                to_state: Some(hide_stage1.clone()),
            },
        )
        .unwrap();
    let f_stage_hidden_1 = sess_sk
        .render_transition(
            &page_id("p1"),
            &page_id("p2"),
            &TransitionSpec {
                kind: TransitionKind::Morph {
                    exclude: Vec::new(),
                    pairs: Vec::new(),
                },
                progress: 1.0,
                from_state: None,
                to_state: Some(hide_stage1),
            },
        )
        .unwrap();

    // Locate the actual SankeyNode Shape Rect for "cost" (distinct from targets() union with label).
    let node_sk_a = *comp_sk.doc().pages[0].node_by_element_id.get("sk").unwrap();
    let lo_sk_a = comp_sk.layout().node(node_sk_a).unwrap();
    let LaidOutNodeKind::Chart(sc_sk_a) = &lo_sk_a.kind else {
        panic!("expected sankey chart");
    };
    let mut cogs_shape_rect = None;
    for p in &sc_sk_a.primitives {
        if let ChartPrimitive::Tagged {
            tag:
                ChartTag::Target {
                    target: ChartTarget::SankeyNode { node_id },
                    part: ChartPart::Shape,
                    ..
                },
            children,
        } = p
            && node_id == "cost"
            && let Some(ChartPrimitive::Rect { rect, .. }) = children.first()
        {
            cogs_shape_rect = Some(*rect);
        }
    }
    let cogs_rect = cogs_shape_rect.expect("expected SankeyNode cost Shape Rect");
    let rx = (lo_sk_a.rect.x().get() + cogs_rect.x().get() + 0.5 * cogs_rect.width().get()).round()
        as u32;
    let ry = (lo_sk_a.rect.y().get() + cogs_rect.y().get() + 0.5 * cogs_rect.height().get()).round()
        as u32;
    let rest_px = pixel_at(&f_rest_mid, rx, ry);
    let hid_px = pixel_at(&f_stage_hidden_mid, rx, ry);
    assert!(
        rest_px[0] > 180 && rest_px[1] < 80,
        "expected red COGS node in resting morph at ({rx},{ry}), got {rest_px:?}"
    );
    assert!(
        hid_px[1] > rest_px[1].saturating_add(40),
        "virtual SankeyStage opacity:0 must fade stage-1 node (rest={rest_px:?}, hidden_mid={hid_px:?})"
    );
    assert!(
        mean_abs_diff(&f_stage_hidden_near1, &f_stage_hidden_1) < 0.5
            && max_channel_diff_in_rect(
                &f_stage_hidden_near1,
                &f_stage_hidden_1,
                rx.saturating_sub(4),
                ry.saturating_sub(10),
                rx + 4,
                ry + 10,
            )
            .0 <= 8,
        "virtual SankeyStage override must converge smoothly at p=0.99 -> 1.0"
    );
}

#[test]
fn scenario7_pie_to_donut_wedges_and_single_slice_hollow_donut() {
    let fonts = latin_fonts();
    let images = ImageAssets::new();

    // 1. Multi-slice pie <-> donut with DonutCenter value + label
    let pie_multi = json!({
        "type": "box",
        "width": 280.0,
        "height": 220.0,
        "child": {
            "type": "chart",
            "id": "pol",
            "spec": {
                "type": "pie",
                "slices": [
                    { "label": "A", "value": 50.0, "color": "#dc2626" },
                    { "label": "B", "value": 30.0, "color": "#2563eb" },
                    { "label": "C", "value": 20.0, "color": "#16a34a" }
                ],
                "legendLoc": "none"
            }
        }
    });
    let donut_multi = json!({
        "type": "box",
        "width": 280.0,
        "height": 220.0,
        "child": {
            "type": "chart",
            "id": "pol",
            "spec": {
                "type": "donut",
                "innerRadiusRatio": 0.58,
                "centerValue": "$100M",
                "centerLabel": "Total",
                "slices": [
                    { "label": "A", "value": 50.0, "color": "#dc2626" },
                    { "label": "B", "value": 30.0, "color": "#2563eb" },
                    { "label": "C", "value": 20.0, "color": "#16a34a" }
                ],
                "legendLoc": "none"
            }
        }
    });
    let doc_pd = two_page_doc(280.0, 220.0, pie_multi, donut_multi);
    let comp_pd = compile(&doc_pd.to_string(), &fonts, &images).unwrap();
    assert!(!comp_pd.has_errors(), "{:?}", comp_pd.diagnostics());
    let mut sess_pd = comp_pd
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.0 },
        })
        .unwrap();
    let mid_pd = sess_pd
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
    assert_all_opaque(&mid_pd);
    // Slice A (right half, red) must have clean substantial solid red pixels on the right ring!
    let right_red = count_pixels_in_rect(&mid_pd, 155, 60, 220, 160, |px| {
        px[0] > 180 && px[1] < 80 && px[2] < 80
    });
    assert!(
        right_red > 1500,
        "multi-slice pie <-> donut wedge must morph cleanly without twisting (got {right_red} red px)"
    );

    // 2. 1-slice donut <-> 1-slice donut preserves hollow white center via exact 2-subpath verb morph!
    let donut_one = |ratio: f32, color: &str| {
        json!({
            "type": "box",
            "width": 240.0,
            "height": 220.0,
            "child": {
                "type": "chart",
                "id": "d1",
                "spec": {
                    "type": "donut",
                    "innerRadiusRatio": ratio,
                    "slices": [{ "label": "Only", "value": 100.0, "color": color }],
                    "sliceLabels": "none",
                    "legendLoc": "none"
                }
            }
        })
    };
    let doc_d1 = two_page_doc(
        240.0,
        220.0,
        donut_one(0.45, "#ff0000"),
        donut_one(0.75, "#0000ff"),
    );
    let comp_d1 = compile(&doc_d1.to_string(), &fonts, &images).unwrap();
    assert!(!comp_d1.has_errors(), "{:?}", comp_d1.diagnostics());
    let mut sess_d1 = comp_d1
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.0 },
        })
        .unwrap();
    let mid_d1 = sess_d1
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
    // Center of 240x220 donut is (120, 110) — MUST be pure white [255, 255, 255, 255]!
    assert_eq!(
        pixel_at(&mid_d1, 120, 110),
        [255, 255, 255, 255],
        "1-slice donut <-> donut must preserve its hollow center"
    );
    // Ring wall at radius ~0.8 * r_outer (purple [128, 0, 128, 255]) must be painted!
    let ring_purple = count_pixels_in_rect(&mid_d1, 160, 95, 220, 125, |px| {
        (i32::from(px[0]) - 128).abs() <= 6 && px[1] <= 6 && (i32::from(px[2]) - 128).abs() <= 6
    });
    assert!(
        ring_purple > 300,
        "1-slice donut <-> donut ring wall must interpolate to purple (got {ring_purple}px)"
    );

    // 3. 1-slice pie (Circle) <-> 1-slice donut (2-subpath Path) cross-fades smoothly without collapsing hole!
    let pie_one = json!({
        "type": "box",
        "width": 240.0,
        "height": 220.0,
        "child": {
            "type": "chart",
            "id": "d1",
            "spec": {
                "type": "pie",
                "slices": [{ "label": "Only", "value": 100.0, "color": "#ff0000" }],
                "sliceLabels": "none",
                "legendLoc": "none"
            }
        }
    });
    let doc_p1d1 = two_page_doc(240.0, 220.0, pie_one, donut_one(0.6, "#ff0000"));
    let comp_p1d1 = compile(&doc_p1d1.to_string(), &fonts, &images).unwrap();
    let mut sess_p1d1 = comp_p1d1
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.0 },
        })
        .unwrap();
    let mid_p1d1 = sess_p1d1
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
    // Center is 50% red (pie) blended with 50% white (donut hole) -> ~[255, 128, 128, 255]!
    let center_px = pixel_at(&mid_p1d1, 120, 110);
    assert!(
        center_px[0] > 240 && (i32::from(center_px[1]) - 128).abs() <= 10,
        "1-slice pie <-> donut center must cross-fade cleanly (~[255,128,128]), got {center_px:?}"
    );
}

// ============================================================================
// Scenario 8: Marks, highlight continuity, ClipRect continuity, duplicates vs
//             same-page stability, labels, and enter/exit anchors
// ============================================================================

#[test]
fn scenario8_marks_matching_callout_zorder_and_duplicate_unlabeled_marks() {
    let fonts = latin_fonts();
    let images = ImageAssets::new();

    // 1. All 7 Cartesian marks: Band (behind series), ReferenceLine (unique unlabeled match),
    //    CategoryLine, PointMarker, LineOverlay, GrowthArrow, and Callout (card + label pointer:
    //    Backdrop strictly behind Arrowhead and above GrowthArrow / inline mark labels).
    let mark_page = |ref_val: f64, cat_idx: usize, pm_val: f64, ov_mid: f64| {
        json!({
            "type": "box",
            "width": 400.0,
            "height": 250.0,
            "child": {
                "type": "chart",
                "id": "mk",
                "spec": {
                    "type": "timelineBars",
                    "categories": ["Q1", "Q2", "Q3", "Q4"],
                    "values": [30.0, 75.0, 45.0, 60.0],
                    "actualColor": "#2563eb",
                    "yLim": [0.0, 120.0],
                    "legendLoc": "none",
                    "marks": [
                        {
                            "type": "band",
                            "span": { "type": "value", "start": 0.0, "end": 90.0 },
                            "color": "#f59e0b",
                            "opacity": 0.4
                        },
                        {
                            "type": "referenceLine",
                            "value": ref_val,
                            "color": "#dc2626",
                            "lineStyle": "solid"
                        },
                        {
                            "type": "categoryLine",
                            "categoryIndex": cat_idx,
                            "position": "center",
                            "label": "Split",
                            "color": "#7c3aed",
                            "lineStyle": "dashed"
                        },
                        {
                            "type": "pointMarker",
                            "categoryIndex": 2,
                            "value": pm_val,
                            "shape": "circle",
                            "color": "#0891b2"
                        },
                        {
                            "type": "lineOverlay",
                            "axis": { "type": "primary" },
                            "values": [25.0, ov_mid, 55.0, 70.0],
                            "label": "Trend",
                            "color": "#111827",
                            "marker": "circle"
                        },
                        {
                            "type": "growthArrow",
                            "startIndex": 0,
                            "endIndex": 3,
                            "startValue": 30.0,
                            "endValue": 60.0,
                            "label": "+100%",
                            "color": "#0f766e"
                        },
                        {
                            "type": "callout",
                            "categoryIndex": 1,
                            "value": 75.0,
                            "text": "Peak",
                            "color": "#16a34a",
                            "style": "card",
                            "pointer": "label"
                        }
                    ]
                }
            }
        })
    };

    let doc_mk = two_page_doc(
        400.0,
        250.0,
        mark_page(20.0, 0, 20.0, 30.0),
        mark_page(80.0, 2, 80.0, 85.0),
    );
    let comp_mk = compile(&doc_mk.to_string(), &fonts, &images).unwrap();
    assert!(!comp_mk.has_errors(), "{:?}", comp_mk.diagnostics());
    let mut sess_mk = comp_mk
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.0 },
        })
        .unwrap();
    let mid_mk = sess_mk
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

    // Unique unlabeled referenceLine moved from y=20 -> y=80, so at p=0.5 red line sits at y=50!
    let node_mk = *comp_mk.doc().pages[0].node_by_element_id.get("mk").unwrap();
    let lo_mk = comp_mk.layout().node(node_mk).unwrap();
    let LaidOutNodeKind::Chart(sc_mk) = &lo_mk.kind else {
        panic!("expected chart");
    };
    let y50 = (lo_mk.rect.y().get()
        + sc_mk.plot_box.y().get()
        + (1.0 - 50.0 / 120.0) * sc_mk.plot_box.height().get())
    .round() as u32;
    let red_at_y50 = count_pixels_in_rect(
        &mid_mk,
        (lo_mk.rect.x().get() + sc_mk.plot_box.x().get() + 4.0) as u32,
        y50.saturating_sub(2),
        (lo_mk.rect.x().get() + sc_mk.plot_box.x().get() + sc_mk.plot_box.width().get() - 4.0)
            as u32,
        y50 + 3,
        |px| px[0] > 180 && px[1] < 100 && px[2] < 100,
    );
    assert!(
        red_at_y50 > 80,
        "unique unlabeled referenceLine must match and glide to midpoint y=50 (got {red_at_y50} red px)"
    );

    // Band stays strictly behind Bar 1 (pure blue #2563eb at center of Bar 1, NOT amber-tinted!).
    let bar1 = find_chart_target_rect(&comp_mk, 0, "mk", &ChartTarget::Bar { category_index: 1 });
    let b1_px = pixel_at(
        &mid_mk,
        (bar1.x().get() + 0.5 * bar1.width().get()).round() as u32,
        (bar1.y().get() + 0.75 * bar1.height().get()).round() as u32,
    );
    assert!(
        b1_px[0] < 60 && b1_px[2] > 210,
        "Band must paint strictly behind Bar 1 (got {b1_px:?})"
    );

    // Verify Callout Backdrop paints BEHIND its CalloutPointer::Label Arrowhead (green triangle)
    // and ABOVE GrowthArrow when shifted on top of GrowthArrow's horizontal bracket!
    let node_mk_b = *comp_mk.doc().pages[1].node_by_element_id.get("mk").unwrap();
    let lo_mk_b = comp_mk.layout().node(node_mk_b).unwrap();
    let LaidOutNodeKind::Chart(sc_mk_b) = &lo_mk_b.kind else {
        panic!("expected chart");
    };
    let extract_callout_geom = |sc: &ChartScene| -> (Rect, (f32, f32)) {
        let mut bd = None;
        let mut ah = None;
        for p in &sc.primitives {
            if let ChartPrimitive::Tagged {
                tag:
                    ChartTag::Target {
                        target: ChartTarget::Mark { mark_index: 6 },
                        part,
                        ..
                    },
                children,
            } = p
            {
                if *part == ChartPart::Backdrop {
                    if let Some(ChartPrimitive::Rect { rect, .. }) = children.first() {
                        bd = Some(*rect);
                    }
                } else if *part == ChartPart::Arrowhead
                    && let Some(ChartPrimitive::Polygon { points, .. }) = children.first()
                {
                    let cx = points.iter().map(|pt| pt.x.get()).sum::<f32>() / points.len() as f32;
                    let cy = points.iter().map(|pt| pt.y.get()).sum::<f32>() / points.len() as f32;
                    ah = Some((cx, cy));
                }
            }
        }
        (
            bd.expect("expected Callout Backdrop rect"),
            ah.expect("expected Callout Arrowhead polygon"),
        )
    };
    let (cb_rect_a, ah_a) = extract_callout_geom(sc_mk);
    let (cb_rect_b, ah_b) = extract_callout_geom(sc_mk_b);
    let ah_cx = (lo_mk.rect.x().get() + 0.5 * (ah_a.0 + ah_b.0)).round() as u32;
    let ah_cy = (lo_mk.rect.y().get() + 0.5 * (ah_a.1 + ah_b.1)).round() as u32;
    let green_ah_px = count_pixels_in_rect(
        &mid_mk,
        ah_cx.saturating_sub(3),
        ah_cy.saturating_sub(3),
        ah_cx + 4,
        ah_cy + 4,
        |px| px[1] > px[0].saturating_add(30) && px[1] > px[2].saturating_add(30),
    );
    assert!(
        green_ah_px >= 3,
        "Callout Arrowhead must paint on top of Callout Backdrop at midpoint ({ah_cx},{ah_cy}), got {green_ah_px} green px"
    );
    // Find an actual horizontal teal stroke segment of GrowthArrow (excluding its own pill
    // Backdrop) on BOTH endpoints, compute its exact morphed midpoint `(gx_mid, gy_mid)`, and
    // shift Callout's cream card margin directly onto `(gx_a, gy_a)` / `(gx_b, gy_b)` so the
    // morphed Callout covers the morphed GrowthArrow bracket at `p = 0.5`!
    let extract_ga_stroke_point = |sc: &ChartScene| -> (f32, f32) {
        let mut ga_backdrop: Option<Rect> = None;
        let mut ga_horiz_seg: Option<(f32, f32, f32)> = None;
        for p in &sc.primitives {
            if let ChartPrimitive::Tagged {
                tag:
                    ChartTag::Target {
                        target: ChartTarget::Mark { mark_index: 5 },
                        part,
                        ..
                    },
                children,
            } = p
            {
                if *part == ChartPart::Backdrop
                    && let Some(ChartPrimitive::Rect { rect, .. }) = children.first()
                {
                    ga_backdrop = Some(*rect);
                } else if *part == ChartPart::Stroke
                    && let Some(ChartPrimitive::Path { commands, .. }) = children.first()
                {
                    let mut cur: Option<(f32, f32)> = None;
                    for cmd in commands {
                        match cmd {
                            crate::charts::PathCommand::MoveTo(pt) => {
                                cur = Some((pt.x.get(), pt.y.get()));
                            }
                            crate::charts::PathCommand::LineTo(pt) => {
                                let next = (pt.x.get(), pt.y.get());
                                if let Some(prev) = cur
                                    && (prev.1 - next.1).abs() < 0.5
                                {
                                    let xl = prev.0.min(next.0);
                                    let xr = prev.0.max(next.0);
                                    let len = xr - xl;
                                    if ga_horiz_seg.is_none_or(|(bx0, bx1, _)| len > (bx1 - bx0)) {
                                        ga_horiz_seg = Some((xl, xr, prev.1));
                                    }
                                }
                                cur = Some(next);
                            }
                            crate::charts::PathCommand::CubicTo { to, .. } => {
                                cur = Some((to.x.get(), to.y.get()));
                            }
                            crate::charts::PathCommand::Close => {}
                        }
                    }
                }
            }
        }
        let (seg_xl, seg_xr, gy) =
            ga_horiz_seg.expect("expected GrowthArrow horizontal bracket stroke segment");
        let gx = match ga_backdrop {
            Some(pill) if pill.x().get() - seg_xl >= 12.0 => seg_xl + 8.0,
            Some(pill) if seg_xr - (pill.x().get() + pill.width().get()) >= 12.0 => seg_xr - 8.0,
            _ => 0.5 * (seg_xl + seg_xr),
        };
        (gx, gy)
    };
    let (gx_a, gy_a) = extract_ga_stroke_point(sc_mk);
    let (gx_b, gy_b) = extract_ga_stroke_point(sc_mk_b);
    let gx_mid = 0.5 * (gx_a + gx_b);
    let gy_mid = 0.5 * (gy_a + gy_b);
    let sample_x = (lo_mk.rect.x().get() + gx_mid).round() as u32;
    let sample_y = (lo_mk.rect.y().get() + gy_mid).round() as u32;
    let pre_shift_px = pixel_at(&mid_mk, sample_x, sample_y);
    assert!(
        pre_shift_px[0] < 160 && pre_shift_px[1] > pre_shift_px[0].saturating_add(30),
        "before shifting Callout, GrowthArrow bracket at ({sample_x},{sample_y}) must be teal, got {pre_shift_px:?}"
    );
    // Align Callout card's left inner cream padding (`cb_r.x + 3.0, cb_r.y + 0.5*h`, strictly
    // inside the border and outside the centered text) directly onto `(gx, gy)` on each endpoint!
    let shift_for = |cb_r: Rect, target_x: f32, target_y: f32| FrameState {
        overrides: vec![TargetOverride {
            target: FrameTarget::Chart {
                id: "mk".to_owned(),
                target: ChartTarget::Mark { mark_index: 6 },
                part: None,
            },
            opacity: None,
            transform: Some(Transform2D {
                translate_x: target_x - (cb_r.x().get() + 3.0),
                translate_y: target_y - (cb_r.y().get() + 0.5 * cb_r.height().get()),
                ..Default::default()
            }),
            wipe: None,
            stroke_reveal: None,
        }],
        ..Default::default()
    };
    let shifted_mk = sess_mk
        .render_transition(
            &page_id("p1"),
            &page_id("p2"),
            &TransitionSpec {
                kind: TransitionKind::Morph {
                    exclude: Vec::new(),
                    pairs: Vec::new(),
                },
                progress: 0.5,
                from_state: Some(shift_for(cb_rect_a, gx_a, gy_a)),
                to_state: Some(shift_for(cb_rect_b, gx_b, gy_b)),
            },
        )
        .unwrap();
    // Right at `(sample_x, sample_y)`, Callout card cream surface (`calloutFill`: #fffbeb =
    // [255, 251, 235]) wins over dark teal GrowthArrow (#0f766e).
    let card_px = pixel_at(&shifted_mk, sample_x, sample_y);
    assert!(
        card_px[0] > 245 && card_px[1] > 240 && card_px[2] > 220 && card_px[2] < 245,
        "Callout Backdrop cream (#fffbeb, tier 9c) must paint strictly above GrowthArrow (tier 9b) at ({sample_x},{sample_y}), got {card_px:?}"
    );

    // 2. Duplicate unlabeled referenceLines (2 on page 1 -> 2 on page 2) must NOT match & glide to
    //    midpoint y=50; they must fade cleanly at their endpoint positions!
    let dup_ref_page = |v1: f64, v2: f64| {
        json!({
            "type": "box",
            "width": 320.0,
            "height": 220.0,
            "child": {
                "type": "chart",
                "id": "dm",
                "spec": {
                    "type": "timelineBars",
                    "categories": ["Q1"],
                    "values": [10.0],
                    "yLim": [0.0, 100.0],
                    "marks": [
                        { "type": "referenceLine", "value": v1, "color": "#dc2626", "lineStyle": "solid" },
                        { "type": "referenceLine", "value": v2, "color": "#dc2626", "lineStyle": "solid" }
                    ]
                }
            }
        })
    };
    let doc_dm = two_page_doc(
        320.0,
        220.0,
        dup_ref_page(20.0, 25.0),
        dup_ref_page(80.0, 85.0),
    );
    let comp_dm = compile(&doc_dm.to_string(), &fonts, &images).unwrap();
    let mut sess_dm = comp_dm
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.0 },
        })
        .unwrap();
    let mid_dm = sess_dm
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
    let node_dm = *comp_dm.doc().pages[0].node_by_element_id.get("dm").unwrap();
    let lo_dm = comp_dm.layout().node(node_dm).unwrap();
    let LaidOutNodeKind::Chart(sc_dm) = &lo_dm.kind else {
        panic!("expected chart");
    };
    let dm_y50 =
        (lo_dm.rect.y().get() + sc_dm.plot_box.y().get() + 0.5 * sc_dm.plot_box.height().get())
            .round() as u32;
    let red_at_dm_mid = count_pixels_in_rect(
        &mid_dm,
        (lo_dm.rect.x().get() + sc_dm.plot_box.x().get() + 5.0) as u32,
        dm_y50.saturating_sub(4),
        (lo_dm.rect.x().get() + sc_dm.plot_box.x().get() + sc_dm.plot_box.width().get() - 5.0)
            as u32,
        dm_y50 + 5,
        |px| px[0] > 180 && px[2] < 150,
    );
    assert_eq!(
        red_at_dm_mid, 0,
        "duplicate unlabeled referenceLines must not glide across midpoint y=50"
    );
}

#[test]
fn scenario8_xy_chart_marks_matching_zorder_and_duplicate_unlabeled_fallback() {
    let fonts = latin_fonts();
    let images = ImageAssets::new();

    // 1. Bubble chart with all 4 XyChartMark variants:
    //    - Band (y: 0..80, amber) strictly behind blue data bubble at (70, 30)
    //    - Unique unlabeled ReferenceLine (y: 20 -> 80, red) gliding to y = 50
    //    - Labeled PointMarker ("Target", (20, 20) -> (80, 80), cyan) gliding to (50, 50)
    //    - Callout ("Peak", card + label pointer, green Arrowhead over cream Backdrop)
    let xy_mark_page = |ref_y: f64, pm_x: f64, pm_y: f64| {
        json!({
            "type": "box",
            "width": 380.0,
            "height": 240.0,
            "child": {
                "type": "chart",
                "id": "xym",
                "spec": {
                    "type": "bubble",
                    "series": [{
                        "name": "Core",
                        "color": "#2563eb",
                        "points": [
                            { "x": 70.0, "y": 30.0, "size": 50.0, "label": "Blue" }
                        ]
                    }],
                    "xLim": [0.0, 100.0],
                    "yLim": [0.0, 100.0],
                    "legendLoc": "none",
                    "sizeLegendLoc": "none",
                    "gridlines": "none",
                    "marks": [
                        {
                            "type": "band",
                            "span": { "type": "y", "start": 0.0, "end": 80.0 },
                            "color": "#f59e0b",
                            "opacity": 0.45
                        },
                        {
                            "type": "referenceLine",
                            "axis": "y",
                            "value": ref_y,
                            "color": "#dc2626",
                            "lineStyle": "solid"
                        },
                        {
                            "type": "pointMarker",
                            "x": pm_x,
                            "y": pm_y,
                            "shape": "circle",
                            "label": "Target",
                            "color": "#0891b2"
                        },
                        {
                            "type": "callout",
                            "x": 25.0,
                            "y": 75.0,
                            "text": "Peak",
                            "color": "#16a34a",
                            "style": "card",
                            "pointer": "label"
                        }
                    ]
                }
            }
        })
    };
    let doc_xy = two_page_doc(
        380.0,
        240.0,
        xy_mark_page(20.0, 20.0, 20.0),
        xy_mark_page(80.0, 80.0, 80.0),
    );
    let comp_xy = compile(&doc_xy.to_string(), &fonts, &images).unwrap();
    assert!(!comp_xy.has_errors(), "{:?}", comp_xy.diagnostics());
    let mut sess_xy = comp_xy
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.0 },
        })
        .unwrap();
    let mid_xy = sess_xy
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
    assert_all_opaque(&mid_xy);

    let node_xy = *comp_xy.doc().pages[0]
        .node_by_element_id
        .get("xym")
        .unwrap();
    let lo_xy = comp_xy.layout().node(node_xy).unwrap();
    let LaidOutNodeKind::Chart(sc_xy) = &lo_xy.kind else {
        panic!("expected chart");
    };
    let px_x = |v: f32| -> u32 {
        (lo_xy.rect.x().get()
            + sc_xy.plot_box.x().get()
            + (v / 100.0) * sc_xy.plot_box.width().get())
        .round() as u32
    };
    let px_y = |v: f32| -> u32 {
        (lo_xy.rect.y().get()
            + sc_xy.plot_box.y().get()
            + (1.0 - v / 100.0) * sc_xy.plot_box.height().get())
        .round() as u32
    };

    // Unique unlabeled XY referenceLine (20 -> 80) must glide to y = 50 (and vacate y = 20, y = 80).
    let y50 = px_y(50.0);
    let y20 = px_y(20.0);
    let y80 = px_y(80.0);
    let plot_l = px_x(5.0);
    let plot_r = px_x(95.0);
    let red_at_y50 = count_pixels_in_rect(
        &mid_xy,
        plot_l,
        y50.saturating_sub(2),
        plot_r,
        y50 + 3,
        |px| px[0] > 180 && px[1] < 100 && px[2] < 100,
    );
    assert!(
        red_at_y50 > 80,
        "unique unlabeled XY referenceLine must glide to midpoint y=50 (got {red_at_y50} red px)"
    );
    let red_at_y20 = count_pixels_in_rect(
        &mid_xy,
        plot_l,
        y20.saturating_sub(1),
        plot_r,
        y20 + 2,
        |px| px[0] > 180 && px[1] < 100 && px[2] < 100,
    );
    let red_at_y80 = count_pixels_in_rect(
        &mid_xy,
        plot_l,
        y80.saturating_sub(1),
        plot_r,
        y80 + 2,
        |px| px[0] > 180 && px[1] < 100 && px[2] < 100,
    );
    assert_eq!(
        red_at_y20 + red_at_y80,
        0,
        "gliding XY referenceLine must leave old endpoints y=20 and y=80 clean"
    );

    // Labeled XY pointMarker ("Target") glides from (20, 20) -> (80, 80) to exact midpoint (50, 50).
    let pm_mid_x = px_x(50.0);
    let pm_mid_y = px_y(50.0);
    let cyan_at_mid = count_pixels_in_rect(
        &mid_xy,
        pm_mid_x.saturating_sub(5),
        pm_mid_y.saturating_sub(5),
        pm_mid_x + 6,
        pm_mid_y + 6,
        |px| px[0] < 80 && px[1] > 110 && px[2] > 140,
    );
    assert!(
        cyan_at_mid >= 6,
        "XY pointMarker 'Target' must glide to midpoint (50,50) (got {cyan_at_mid} cyan px)"
    );

    // XY Band (y: 0..80) paints amber in open plot space and strictly BEHIND the semi-transparent
    // blue bubble at (70, 30): bubble (~0.72 alpha #2563eb) over amber band yields blue-dominant
    // ~[97, 130, 211] (B > 195, R < 110, B - R > 100), whereas Band above Bubble would yield
    // amber-brown ~[164, 150, 138] (R > B).
    let open_band_px = pixel_at(&mid_xy, px_x(15.0), px_y(35.0));
    assert!(
        open_band_px[0] > 240 && open_band_px[1] > 180 && open_band_px[2] < 180,
        "XY band must tint open plot space amber, got {open_band_px:?}"
    );
    let bubble_px = pixel_at(&mid_xy, px_x(70.0), px_y(30.0) + 6);
    assert!(
        bubble_px[2] > 195 && bubble_px[0] < 110 && bubble_px[2] > bubble_px[0].saturating_add(100),
        "XY Band must paint strictly behind data bubble at (70,30) (expected blue-dominant ~[97,130,211], got {bubble_px:?})"
    );
    // XY Callout ("Peak", mark_index 3): green Arrowhead paints over cream Backdrop at its
    // morphed midpoint position between p1 and p2.
    let node_xy_b = *comp_xy.doc().pages[1]
        .node_by_element_id
        .get("xym")
        .unwrap();
    let lo_xy_b = comp_xy.layout().node(node_xy_b).unwrap();
    let LaidOutNodeKind::Chart(sc_xy_b) = &lo_xy_b.kind else {
        panic!("expected chart");
    };
    let extract_xy_callout = |sc: &ChartScene| -> (Rect, (f32, f32)) {
        let mut ah = None;
        let mut bd = None;
        for p in &sc.primitives {
            if let ChartPrimitive::Tagged {
                tag:
                    ChartTag::Target {
                        target: ChartTarget::Mark { mark_index: 3 },
                        part,
                        ..
                    },
                children,
            } = p
            {
                if *part == ChartPart::Backdrop
                    && let Some(ChartPrimitive::Rect { rect, .. }) = children.first()
                {
                    bd = Some(*rect);
                } else if *part == ChartPart::Arrowhead
                    && let Some(ChartPrimitive::Polygon { points, .. }) = children.first()
                {
                    let cx = points.iter().map(|pt| pt.x.get()).sum::<f32>() / points.len() as f32;
                    let cy = points.iter().map(|pt| pt.y.get()).sum::<f32>() / points.len() as f32;
                    ah = Some((cx, cy));
                }
            }
        }
        (
            bd.expect("expected XY Callout Backdrop rect"),
            ah.expect("expected XY Callout Arrowhead polygon"),
        )
    };
    let (xy_bd_a, xy_ah_a) = extract_xy_callout(sc_xy);
    let (xy_bd_b, xy_ah_b) = extract_xy_callout(sc_xy_b);
    let xy_bd_mid_x = 0.5 * (xy_bd_a.x().get() + xy_bd_b.x().get()) + 3.0;
    let xy_bd_mid_y = 0.5
        * ((xy_bd_a.y().get() + 0.5 * xy_bd_a.height().get())
            + (xy_bd_b.y().get() + 0.5 * xy_bd_b.height().get()));
    let xy_bd_px = pixel_at(
        &mid_xy,
        (lo_xy.rect.x().get() + xy_bd_mid_x).round() as u32,
        (lo_xy.rect.y().get() + xy_bd_mid_y).round() as u32,
    );
    assert!(
        xy_bd_px[0] > 245 && xy_bd_px[1] > 240 && xy_bd_px[2] > 220 && xy_bd_px[2] < 245,
        "XY Callout card must paint calloutFill cream (#fffbeb) at midpoint, got {xy_bd_px:?}"
    );
    let xy_ah_cx = (lo_xy.rect.x().get() + 0.5 * (xy_ah_a.0 + xy_ah_b.0)).round() as u32;
    let xy_ah_cy = (lo_xy.rect.y().get() + 0.5 * (xy_ah_a.1 + xy_ah_b.1)).round() as u32;
    let xy_green_ah = count_pixels_in_rect(
        &mid_xy,
        xy_ah_cx.saturating_sub(3),
        xy_ah_cy.saturating_sub(3),
        xy_ah_cx + 4,
        xy_ah_cy + 4,
        |px| px[1] > px[0].saturating_add(30) && px[1] > px[2].saturating_add(30),
    );
    assert!(
        xy_green_ah >= 3,
        "XY Callout Arrowhead must paint green above Backdrop at midpoint ({xy_ah_cx},{xy_ah_cy}), got {xy_green_ah}px"
    );

    // 2. Duplicate unlabeled XY referenceLines on scatter (2 on p1 -> 2 on p2) must NOT glide
    //    across midpoint y=50; they must fade in place at their endpoint y-positions.
    let dup_xy_page = |v1: f64, v2: f64| {
        json!({
            "type": "box",
            "width": 320.0,
            "height": 220.0,
            "child": {
                "type": "chart",
                "id": "dxy",
                "spec": {
                    "type": "scatter",
                    "series": [{
                        "name": "S",
                        "color": "#2563eb",
                        "points": [{ "x": 10.0, "y": 10.0, "label": "P" }]
                    }],
                    "xLim": [0.0, 100.0],
                    "yLim": [0.0, 100.0],
                    "legendLoc": "none",
                    "gridlines": "none",
                    "marks": [
                        { "type": "referenceLine", "axis": "y", "value": v1, "color": "#dc2626", "lineStyle": "solid" },
                        { "type": "referenceLine", "axis": "y", "value": v2, "color": "#dc2626", "lineStyle": "solid" }
                    ]
                }
            }
        })
    };
    let doc_dxy = two_page_doc(
        320.0,
        220.0,
        dup_xy_page(20.0, 25.0),
        dup_xy_page(80.0, 85.0),
    );
    let comp_dxy = compile(&doc_dxy.to_string(), &fonts, &images).unwrap();
    assert!(!comp_dxy.has_errors(), "{:?}", comp_dxy.diagnostics());
    let mut sess_dxy = comp_dxy
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.0 },
        })
        .unwrap();
    let mid_dxy = sess_dxy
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
    let node_dxy = *comp_dxy.doc().pages[0]
        .node_by_element_id
        .get("dxy")
        .unwrap();
    let lo_dxy = comp_dxy.layout().node(node_dxy).unwrap();
    let LaidOutNodeKind::Chart(sc_dxy) = &lo_dxy.kind else {
        panic!("expected chart");
    };
    let dxy_y = |v: f32| -> u32 {
        (lo_dxy.rect.y().get()
            + sc_dxy.plot_box.y().get()
            + (1.0 - v / 100.0) * sc_dxy.plot_box.height().get())
        .round() as u32
    };
    let dxy_x0 = (lo_dxy.rect.x().get() + sc_dxy.plot_box.x().get() + 5.0) as u32;
    let dxy_x1 = (lo_dxy.rect.x().get() + sc_dxy.plot_box.x().get() + sc_dxy.plot_box.width().get()
        - 5.0) as u32;
    let red_at_dxy_y50 = count_pixels_in_rect(
        &mid_dxy,
        dxy_x0,
        dxy_y(50.0).saturating_sub(4),
        dxy_x1,
        dxy_y(50.0) + 5,
        |px| px[0] > 180 && px[2] < 210,
    );
    assert_eq!(
        red_at_dxy_y50, 0,
        "duplicate unlabeled XY referenceLines must not glide across midpoint y=50"
    );
    let faded_at_y20 = count_pixels_in_rect(
        &mid_dxy,
        dxy_x0,
        dxy_y(20.0).saturating_sub(2),
        dxy_x1,
        dxy_y(20.0) + 3,
        |px| px[0] > 210 && px[1] < 220 && px[2] < 220,
    );
    let faded_at_y80 = count_pixels_in_rect(
        &mid_dxy,
        dxy_x0,
        dxy_y(80.0).saturating_sub(2),
        dxy_x1,
        dxy_y(80.0) + 3,
        |px| px[0] > 210 && px[1] < 220 && px[2] < 220,
    );
    assert!(
        faded_at_y20 > 50 && faded_at_y80 > 50,
        "duplicate unlabeled XY referenceLines must fade at their endpoints (y20={faded_at_y20}, y80={faded_at_y80})"
    );

    // 3. xyLines with vertical XY referenceLine (axis: "x", 20 -> 80) exercising the XyLines arm.
    let xyl_page = |ref_x: f64| {
        json!({
            "type": "box",
            "width": 320.0,
            "height": 200.0,
            "child": {
                "type": "chart",
                "id": "xylm",
                "spec": {
                    "type": "xyLines",
                    "series": [{
                        "name": "Curve",
                        "color": "#2563eb",
                        "points": [{ "x": 10.0, "y": 20.0 }, { "x": 90.0, "y": 80.0 }]
                    }],
                    "xLim": [0.0, 100.0],
                    "yLim": [0.0, 100.0],
                    "legendLoc": "none",
                    "gridlines": "none",
                    "marks": [
                        { "type": "referenceLine", "axis": "x", "value": ref_x, "color": "#dc2626", "lineStyle": "solid" }
                    ]
                }
            }
        })
    };
    let doc_xyl = two_page_doc(320.0, 200.0, xyl_page(20.0), xyl_page(80.0));
    let comp_xyl = compile(&doc_xyl.to_string(), &fonts, &images).unwrap();
    assert!(!comp_xyl.has_errors(), "{:?}", comp_xyl.diagnostics());
    let mut sess_xyl = comp_xyl
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.0 },
        })
        .unwrap();
    let mid_xyl = sess_xyl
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
    let node_xyl = *comp_xyl.doc().pages[0]
        .node_by_element_id
        .get("xylm")
        .unwrap();
    let lo_xyl = comp_xyl.layout().node(node_xyl).unwrap();
    let LaidOutNodeKind::Chart(sc_xyl) = &lo_xyl.kind else {
        panic!("expected chart");
    };
    let xyl_x50 =
        (lo_xyl.rect.x().get() + sc_xyl.plot_box.x().get() + 0.5 * sc_xyl.plot_box.width().get())
            .round() as u32;
    let red_at_xyl_x50 = count_pixels_in_rect(
        &mid_xyl,
        xyl_x50.saturating_sub(2),
        (lo_xyl.rect.y().get() + sc_xyl.plot_box.y().get() + 5.0) as u32,
        xyl_x50 + 3,
        (lo_xyl.rect.y().get() + sc_xyl.plot_box.y().get() + sc_xyl.plot_box.height().get() - 5.0)
            as u32,
        |px| px[0] > 180 && px[1] < 100 && px[2] < 100,
    );
    assert!(
        red_at_xyl_x50 > 40,
        "xyLines XY referenceLine (x: 20->80) must glide to midpoint x=50 (got {red_at_xyl_x50} red px)"
    );
}

#[test]
fn scenario8_dimmed_highlight_continuity_without_fill_stroke_bleed() {
    let fonts = latin_fonts();
    let images = ImageAssets::new();

    let bubble_doc = json!({
        "type": "box",
        "width": 320.0,
        "height": 220.0,
        "child": {
            "type": "chart",
            "id": "bub",
            "spec": {
                "type": "bubble",
                "series": [{
                    "name": "S",
                    "color": "#ff0000",
                    "points": [
                        { "x": 30.0, "y": 50.0, "size": 100.0, "label": "Focus" },
                        { "x": 70.0, "y": 50.0, "size": 100.0, "label": "Peer" }
                    ]
                }],
                "xLim": [0.0, 100.0],
                "yLim": [0.0, 100.0],
                "fillOpacity": 1.0,
                "legendLoc": "none"
            }
        }
    });
    let doc = two_page_doc(320.0, 220.0, bubble_doc.clone(), bubble_doc);
    let comp = compile(&doc.to_string(), &fonts, &images).unwrap();
    let from_hi = FrameState {
        overrides: vec![
            TargetOverride {
                target: FrameTarget::ChartRole {
                    id: "bub".to_owned(),
                    role: ChartRole::Data,
                },
                opacity: Some(0.25),
                transform: None,
                wipe: None,
                stroke_reveal: None,
            },
            TargetOverride {
                target: FrameTarget::Chart {
                    id: "bub".to_owned(),
                    target: ChartTarget::XyPoint {
                        series_index: 0,
                        point_index: 0,
                    },
                    part: None,
                },
                opacity: Some(1.0),
                transform: None,
                wipe: None,
                stroke_reveal: None,
            },
        ],
        ..Default::default()
    };

    let mut sess = comp
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.0 },
        })
        .unwrap();
    let f0 = sess
        .render_transition(
            &page_id("p1"),
            &page_id("p2"),
            &TransitionSpec {
                kind: TransitionKind::Morph {
                    exclude: Vec::new(),
                    pairs: Vec::new(),
                },
                progress: 0.0,
                from_state: Some(from_hi.clone()),
                to_state: None,
            },
        )
        .unwrap();
    let f01 = sess
        .render_transition(
            &page_id("p1"),
            &page_id("p2"),
            &TransitionSpec {
                kind: TransitionKind::Morph {
                    exclude: Vec::new(),
                    pairs: Vec::new(),
                },
                progress: 0.01,
                from_state: Some(from_hi.clone()),
                to_state: None,
            },
        )
        .unwrap();
    let f50 = sess
        .render_transition(
            &page_id("p1"),
            &page_id("p2"),
            &TransitionSpec {
                kind: TransitionKind::Morph {
                    exclude: Vec::new(),
                    pairs: Vec::new(),
                },
                progress: 0.5,
                from_state: Some(from_hi.clone()),
                to_state: None,
            },
        )
        .unwrap();
    let f99 = sess
        .render_transition(
            &page_id("p1"),
            &page_id("p2"),
            &TransitionSpec {
                kind: TransitionKind::Morph {
                    exclude: Vec::new(),
                    pairs: Vec::new(),
                },
                progress: 0.99,
                from_state: Some(from_hi.clone()),
                to_state: None,
            },
        )
        .unwrap();
    let f1 = sess
        .render_transition(
            &page_id("p1"),
            &page_id("p2"),
            &TransitionSpec {
                kind: TransitionKind::Morph {
                    exclude: Vec::new(),
                    pairs: Vec::new(),
                },
                progress: 1.0,
                from_state: Some(from_hi),
                to_state: None,
            },
        )
        .unwrap();

    // Locate Focus (point 0) and Peer (point 1) bubble centers.
    let node_a = *comp.doc().pages[0].node_by_element_id.get("bub").unwrap();
    let lo_a = comp.layout().node(node_a).unwrap();
    let LaidOutNodeKind::Chart(sc) = &lo_a.kind else {
        panic!("expected chart");
    };
    let mut centers = Vec::new();
    for p in &sc.primitives {
        if let ChartPrimitive::ClipRect { children, .. } = p {
            for c in children {
                if let ChartPrimitive::Tagged {
                    tag:
                        ChartTag::Target {
                            target: ChartTarget::XyPoint { .. },
                            part: ChartPart::Shape,
                            ..
                        },
                    children: leaves,
                } = c
                    && let Some(ChartPrimitive::Circle { center, .. }) = leaves.first()
                {
                    centers.push((
                        (lo_a.rect.x().get() + center.x.get()).round() as u32,
                        (lo_a.rect.y().get() + center.y.get()).round() as u32,
                    ));
                }
            }
        }
    }
    assert_eq!(centers.len(), 2);
    // Sample at (cx, cy + 8) inside the r=14 bubble below its centered label text!
    let focus_mid = pixel_at(&f50, centers[0].0, centers[0].1 + 8);
    assert_eq!(focus_mid, [255, 0, 0, 255]);
    // Peer brightens linearly: 0.25 -> 0.625 -> 1.0 (over white: G = round(255 * (1 - op)):
    // ~191 at p=0, ~96 at p=0.5, 0 at p=1).
    let peer_0 = pixel_at(&f0, centers[1].0, centers[1].1 + 8);
    let peer_50 = pixel_at(&f50, centers[1].0, centers[1].1 + 8);
    let peer_1 = pixel_at(&f1, centers[1].0, centers[1].1 + 8);
    assert!((i32::from(peer_0[1]) - 191).abs() <= 4);
    assert!((i32::from(peer_50[1]) - 96).abs() <= 4);
    assert_eq!(peer_1, [255, 0, 0, 255]);

    // Check top and bottom arcs of BOTH bubbles (excluding the centered "Focus"/"Peer" glyph row
    // where resting snap_baseline_y=true vs morph snap_baseline_y=false differs on 0.5px text edges)
    // covering full fill + white halo stroke border for zero fill+stroke double-bleed!
    for &(cx, cy) in &centers {
        let top0 = max_channel_diff_in_rect(&f0, &f01, cx - 16, cy - 16, cx + 16, cy - 6);
        let bot0 = max_channel_diff_in_rect(&f0, &f01, cx - 16, cy + 6, cx + 16, cy + 16);
        let top1 = max_channel_diff_in_rect(&f99, &f1, cx - 16, cy - 16, cx + 16, cy - 6);
        let bot1 = max_channel_diff_in_rect(&f99, &f1, cx - 16, cy + 6, cx + 16, cy + 16);
        assert!(
            top0.0 <= 8 && bot0.0 <= 8 && top1.0 <= 8 && bot1.0 <= 8,
            "bubble ({cx},{cy}) snapped at endpoint (top0={top0:?}, bot0={bot0:?}, top1={top1:?}, bot1={bot1:?})"
        );
    }
    assert!(
        mean_abs_diff(&f0, &f01) < 1.0 && mean_abs_diff(&f99, &f1) < 1.0,
        "whole-frame highlight convergence failed (d0={}, d1={})",
        mean_abs_diff(&f0, &f01),
        mean_abs_diff(&f99, &f1)
    );
}

#[test]
fn scenario8_clip_rect_disjoint_both_clipped_edge_cropped_and_one_sided() {
    let fonts = latin_fonts();
    let images = ImageAssets::new();

    // 1. Disjoint plot_boxes (left half vs right half of 600x220 page) with an edge-cropped bubble
    //    sitting right on x=100 (xLim: [0, 100], where clip_state == Unclipped yet circle radius
    //    extends past right edge of plot_box!).
    let bubble_at = |left: f32| {
        json!({
            "type": "layer",
            "children": [{
                "inset": { "top": 10.0, "right": 0.0, "bottom": 0.0, "left": left },
                "node": {
                    "type": "box",
                    "width": 200.0,
                    "height": 200.0,
                    "child": {
                        "type": "chart",
                        "id": "cb",
                        "spec": {
                            "type": "bubble",
                            "series": [{
                                "name": "S",
                                "color": "#dc2626",
                                "points": [
                                    { "x": 100.0, "y": 50.0, "size": 100.0, "label": "Edge" },
                                    { "x": 50.0, "y": 50.0, "size": 25.0, "label": "Mid" }
                                ]
                            }],
                            "xLim": [0.0, 100.0],
                            "yLim": [0.0, 100.0],
                            "fillOpacity": 1.0,
                            "legendLoc": "none"
                        }
                    }
                }
            }]
        })
    };
    let doc_disjoint = two_page_doc(600.0, 220.0, bubble_at(10.0), bubble_at(380.0));
    let comp_dj = compile(&doc_disjoint.to_string(), &fonts, &images).unwrap();
    assert!(!comp_dj.has_errors(), "{:?}", comp_dj.diagnostics());

    let node_a = *comp_dj.doc().pages[0].node_by_element_id.get("cb").unwrap();
    let node_b = *comp_dj.doc().pages[1].node_by_element_id.get("cb").unwrap();
    let lo_a = comp_dj.layout().node(node_a).unwrap();
    let lo_b = comp_dj.layout().node(node_b).unwrap();
    let (LaidOutNodeKind::Chart(sc_a), LaidOutNodeKind::Chart(sc_b)) = (&lo_a.kind, &lo_b.kind)
    else {
        panic!("expected charts");
    };
    assert_eq!(sc_a.clip_state, ChartClipState::Unclipped);
    let pb_a_right = lo_a.rect.x().get() + sc_a.plot_box.x().get() + sc_a.plot_box.width().get();
    let pb_b_left = lo_b.rect.x().get() + sc_b.plot_box.x().get();
    assert!(
        pb_a_right < pb_b_left,
        "plot_box_a ({pb_a_right}) and plot_box_b ({pb_b_left}) must be strictly disjoint"
    );

    let mut sess_dj = comp_dj
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.0 },
        })
        .unwrap();
    let mid_dj = sess_dj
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

    // Midpoint plot_box right edge is 0.5 * (pb_a_right + pb_b_right):
    let pb_b_right = lo_b.rect.x().get() + sc_b.plot_box.x().get() + sc_b.plot_box.width().get();
    let pb_mid_right = (0.5 * (pb_a_right + pb_b_right)).round() as u32;
    let pb_mid_cy = (lo_a.rect.y().get()
        + sc_a.plot_box.y().get()
        + 0.5 * sc_a.plot_box.height().get())
    .round() as u32;

    // Inside left of pb_mid_right: Edge bubble is visible (NOT culled despite disjoint plot boxes!).
    let inside_red = count_pixels_in_rect(
        &mid_dj,
        pb_mid_right.saturating_sub(12),
        pb_mid_cy.saturating_sub(8),
        pb_mid_right.saturating_sub(1),
        pb_mid_cy + 8,
        |px| px[0] > 180 && px[1] < 80,
    );
    assert!(
        inside_red >= 40,
        "disjoint both-clipped chart bubble must render inside interpolated plot_box_p (got {inside_red} red px)"
    );
    // Strictly right of pb_mid_right + 1: Edge bubble's right half MUST stay cropped!
    let leaked_outside = count_pixels_in_rect(
        &mid_dj,
        pb_mid_right + 2,
        pb_mid_cy.saturating_sub(15),
        pb_mid_right + 18,
        pb_mid_cy + 15,
        |px| px[0] > 180 && px[1] < 120,
    );
    assert_eq!(
        leaked_outside, 0,
        "edge-cropped bubble must stay clipped against interpolated plot_box_p even when clip_state == Unclipped"
    );

    // 2. One-sided uncropped cross-family morph: timelineBars (clipped, placed left) -> pie
    //    (unclipped, placed right) relaxes plot_box_a mid-flight so morphing item renders freely
    //    in the gap outside plot_box_a!
    let bar_left = json!({
        "type": "layer",
        "children": [{
            "inset": { "top": 10.0, "right": 0.0, "bottom": 0.0, "left": 10.0 },
            "node": {
                "type": "box",
                "width": 160.0,
                "height": 180.0,
                "child": {
                    "type": "chart",
                    "id": "xf",
                    "spec": {
                        "type": "timelineBars",
                        "categories": ["Alpha"],
                        "values": [80.0],
                        "actualColor": "#dc2626",
                        "yLim": [0.0, 100.0]
                    }
                }
            }
        }]
    });
    let pie_right = json!({
        "type": "layer",
        "children": [{
            "inset": { "top": 10.0, "right": 0.0, "bottom": 0.0, "left": 320.0 },
            "node": {
                "type": "box",
                "width": 160.0,
                "height": 180.0,
                "child": {
                    "type": "chart",
                    "id": "xf",
                    "spec": {
                        "type": "pie",
                        "slices": [{ "label": "Alpha", "value": 100.0, "color": "#dc2626" }],
                        "sliceLabels": "none",
                        "legendLoc": "none"
                    }
                }
            }
        }]
    });
    let doc_xf = two_page_doc(500.0, 200.0, bar_left, pie_right.clone());
    let comp_xf = compile(&doc_xf.to_string(), &fonts, &images).unwrap();
    let mut sess_xf = comp_xf
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.0 },
        })
        .unwrap();
    let mid_xf = sess_xf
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
    // Midpoint between x~90 and x~400 is x~245, strictly OUTSIDE plot_box_a [10..170]!
    let red_in_gap = count_pixels_in_rect(&mid_xf, 180, 30, 310, 170, |px| {
        px[0] > 180 && px[1] < 160 && px[2] < 160
    });
    assert!(
        red_in_gap > 400,
        "one-sided uncropped bar -> pie must relax plot_box_a clip mid-flight (got {red_in_gap} red px in x=180..310)"
    );

    // 3. One-sided CROPPED morph: edge-cropped bubble (x=100, clipped on right edge of plot_box_a)
    //    morphing to unclipped pie (placed right) must NOT snap open at p=0.01 — the right half
    //    outside plot_box_a.right + 4 must still remain cropped near p=0.01!
    let cropped_bub_left = json!({
        "type": "layer",
        "children": [{
            "inset": { "top": 10.0, "right": 0.0, "bottom": 0.0, "left": 10.0 },
            "node": {
                "type": "box",
                "width": 160.0,
                "height": 180.0,
                "child": {
                    "type": "chart",
                    "id": "xf",
                    "spec": {
                        "type": "bubble",
                        "series": [{
                            "name": "S",
                            "color": "#dc2626",
                            "points": [{ "x": 100.0, "y": 50.0, "size": 100.0, "label": "Alpha" }]
                        }],
                        "xLim": [0.0, 100.0],
                        "yLim": [0.0, 100.0],
                        "fillOpacity": 1.0,
                        "legendLoc": "none"
                    }
                }
            }
        }]
    });
    let doc_xf_crop = two_page_doc(500.0, 200.0, cropped_bub_left, pie_right);
    let comp_xf_crop = compile(&doc_xf_crop.to_string(), &fonts, &images).unwrap();
    let node_xc = *comp_xf_crop.doc().pages[0]
        .node_by_element_id
        .get("xf")
        .unwrap();
    let lo_xc = comp_xf_crop.layout().node(node_xc).unwrap();
    let LaidOutNodeKind::Chart(sc_xc) = &lo_xc.kind else {
        panic!("expected chart");
    };
    let xc_right = (lo_xc.rect.x().get() + sc_xc.plot_box.x().get() + sc_xc.plot_box.width().get())
        .round() as u32;
    let xc_cy =
        (lo_xc.rect.y().get() + sc_xc.plot_box.y().get() + 0.5 * sc_xc.plot_box.height().get())
            .round() as u32;
    let mut sess_xc = comp_xf_crop
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.0 },
        })
        .unwrap();
    let near0_xc = sess_xc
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
    let snapped_open = count_pixels_in_rect(
        &near0_xc,
        xc_right + 6,
        xc_cy.saturating_sub(14),
        xc_right + 20,
        xc_cy + 14,
        |px| px[0] > 180 && px[1] < 120,
    );
    assert_eq!(
        snapped_open, 0,
        "cropped one-sided bubble -> pie must expand clip smoothly without snapping open at p=0.01"
    );
}

#[test]
fn scenario8_duplicate_labels_unlabeled_xy_vs_same_page_stability() {
    let fonts = latin_fonts();
    let images = ImageAssets::new();

    // Unlabeled scatter point moves from x=20 to x=80 on distinct pages -> must NOT glide to x=50!
    let sc_page = |x: f64| {
        json!({
            "type": "box",
            "width": 320.0,
            "height": 200.0,
            "child": {
                "type": "chart",
                "id": "sc",
                "spec": {
                    "type": "scatter",
                    "series": [{
                        "name": "S",
                        "color": "#dc2626",
                        "shape": "circle",
                        "points": [
                            { "x": x, "y": 50.0 },
                            { "x": 10.0, "y": 90.0, "label": "Anchor" }
                        ]
                    }],
                    "xLim": [0.0, 100.0],
                    "yLim": [0.0, 100.0],
                    "legendLoc": "none"
                }
            }
        })
    };
    let doc_u = two_page_doc(320.0, 200.0, sc_page(20.0), sc_page(80.0));
    let comp_u = compile(&doc_u.to_string(), &fonts, &images).unwrap();
    let mut sess_u = comp_u
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.0 },
        })
        .unwrap();
    let mid_u = sess_u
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
    let node_sc = *comp_u.doc().pages[0].node_by_element_id.get("sc").unwrap();
    let lo_sc = comp_u.layout().node(node_sc).unwrap();
    let LaidOutNodeKind::Chart(scene_sc) = &lo_sc.kind else {
        panic!("expected chart");
    };
    let mid_x50 = (lo_sc.rect.x().get()
        + scene_sc.plot_box.x().get()
        + 0.5 * scene_sc.plot_box.width().get())
    .round() as u32;
    let mid_y50 = (lo_sc.rect.y().get()
        + scene_sc.plot_box.y().get()
        + 0.5 * scene_sc.plot_box.height().get())
    .round() as u32;
    let red_at_center = count_pixels_in_rect(
        &mid_u,
        mid_x50.saturating_sub(8),
        mid_y50.saturating_sub(8),
        mid_x50 + 9,
        mid_y50 + 9,
        |px| px[0] > 180 && px[1] < 150,
    );
    assert_eq!(
        red_at_center, 0,
        "unlabeled XyPoint on distinct pages must fade instead of gliding to midpoint"
    );

    // Same-page transition (`p1 -> p1`) with highlight change on "Anchor" (point 1) MUST keep
    // unlabeled point 0 AND unchanged Chrome rock-solid (bit-identical, zero enter/exit blink)!
    let hi_anchor = FrameState {
        overrides: vec![TargetOverride {
            target: FrameTarget::Chart {
                id: "sc".to_owned(),
                target: ChartTarget::XyPoint {
                    series_index: 0,
                    point_index: 1,
                },
                part: None,
            },
            opacity: Some(0.2),
            transform: None,
            wipe: None,
            stroke_reveal: None,
        }],
        ..Default::default()
    };
    let rest_p1 = sess_u.render_frame(&page_id("p1"), None).unwrap();
    let same_mid = sess_u
        .render_transition(
            &page_id("p1"),
            &page_id("p1"),
            &TransitionSpec {
                kind: TransitionKind::Morph {
                    exclude: Vec::new(),
                    pairs: Vec::new(),
                },
                progress: 0.5,
                from_state: Some(hi_anchor),
                to_state: None,
            },
        )
        .unwrap();
    // Extract exact unlabeled point 0 center on p1:
    let mut pt0 = (0_u32, 0_u32);
    for p in &scene_sc.primitives {
        if let ChartPrimitive::ClipRect { children, .. } = p {
            for c in children {
                if let ChartPrimitive::Tagged {
                    tag:
                        ChartTag::Target {
                            target:
                                ChartTarget::XyPoint {
                                    series_index: 0,
                                    point_index: 0,
                                },
                            ..
                        },
                    children: leaves,
                } = c
                    && let Some(ChartPrimitive::Circle { center, .. }) = leaves.first()
                {
                    pt0 = (
                        (lo_sc.rect.x().get() + center.x.get()).round() as u32,
                        (lo_sc.rect.y().get() + center.y.get()).round() as u32,
                    );
                }
            }
        }
    }
    assert_eq!(
        pixel_at(&same_mid, pt0.0, pt0.1),
        pixel_at(&rest_p1, pt0.0, pt0.1),
        "same-page morph must keep unlabeled XyPoint pixel bit-identical (zero blink)"
    );
    // Bit-exact resting Chrome parity on stationary identical-page highlight morph:
    // both the left Y-axis/tick region and the bottom X-axis/tick region must contain dark
    // axis/tick ink and match `rest_p1` pixel-for-pixel (0 channel diff).
    let plot_x0 = (lo_sc.rect.x().get() + scene_sc.plot_box.x().get()).floor() as u32;
    let plot_y1 =
        (lo_sc.rect.y().get() + scene_sc.plot_box.y().get() + scene_sc.plot_box.height().get())
            .ceil() as u32;
    let y_axis_ink = count_pixels_in_rect(&rest_p1, 0, 0, plot_x0, 200, |px| {
        px[0] < 235 || px[1] < 235 || px[2] < 235
    });
    let x_axis_ink = count_pixels_in_rect(&rest_p1, 0, plot_y1, 320, 200, |px| {
        px[0] < 235 || px[1] < 235 || px[2] < 235
    });
    assert!(
        y_axis_ink >= 30 && x_axis_ink >= 30,
        "expected visible Y/X axis & tick ink in Chrome bands (y_ink={y_axis_ink}, x_ink={x_axis_ink})"
    );
    let y_chrome_diff = max_channel_diff_in_rect(&rest_p1, &same_mid, 0, 0, plot_x0, 200);
    let x_chrome_diff = max_channel_diff_in_rect(&rest_p1, &same_mid, 0, plot_y1, 320, 200);
    assert_eq!(
        y_chrome_diff.0, 0,
        "stationary same-node highlight morph must preserve bit-exact Y-axis & tick Chrome against rest_p1, got diff={y_chrome_diff:?}"
    );
    assert_eq!(
        x_chrome_diff.0, 0,
        "stationary same-node highlight morph must preserve bit-exact X-axis & tick Chrome against rest_p1, got diff={x_chrome_diff:?}"
    );

    // Same-page highlight morph under an active CameraSpec zoom (`has_camera_zoom == true`) must
    // keep `snap_baseline_y = false` on Chrome so it matches the resting zoomed frame bit-for-bit!
    let zoom_cam = Some(crate::compiler::emit::frame::CameraSpec {
        rect: crate::compiler::emit::frame::CameraRect {
            x: 0.0,
            y: 0.0,
            width: 160.0,
            height: 100.0,
        },
    });
    let zoom_rest_state = FrameState {
        camera: zoom_cam,
        ..Default::default()
    };
    let zoom_from_state = FrameState {
        camera: zoom_cam,
        overrides: vec![TargetOverride {
            target: FrameTarget::Chart {
                id: "sc".to_owned(),
                target: ChartTarget::XyPoint {
                    series_index: 0,
                    point_index: 1,
                },
                part: None,
            },
            opacity: Some(0.2),
            transform: None,
            wipe: None,
            stroke_reveal: None,
        }],
        ..Default::default()
    };
    let rest_p1_zoom = sess_u
        .render_frame(&page_id("p1"), Some(&zoom_rest_state))
        .unwrap();
    let same_mid_zoom = sess_u
        .render_transition(
            &page_id("p1"),
            &page_id("p1"),
            &TransitionSpec {
                kind: TransitionKind::Morph {
                    exclude: Vec::new(),
                    pairs: Vec::new(),
                },
                progress: 0.5,
                from_state: Some(zoom_from_state),
                to_state: Some(zoom_rest_state),
            },
        )
        .unwrap();
    // Zoomed [0..160, 0..100] maps Y-axis Chrome [0..plot_x0] into [0..2*plot_x0] on the 320x200 frame.
    let zoom_y_chrome_diff =
        max_channel_diff_in_rect(&rest_p1_zoom, &same_mid_zoom, 0, 0, plot_x0 * 2, 200);
    assert_eq!(
        zoom_y_chrome_diff.0, 0,
        "zoomed same-node highlight morph must keep unsnapped Chrome bit-exact against zoomed resting frame, got diff={zoom_y_chrome_diff:?}"
    );

    // Duplicate bar category labels ["Dup", "Dup", "Keep"] on distinct pages must NOT match:
    // on p1 the first "Dup" is tall red (90) on the left and second "Dup" is short (10) in the
    // middle; on p2 they swap to [10, 90] blue. Because "Dup" has authored count == 2, neither
    // glides horizontally — instead both fade cleanly in place!
    let dup_bar_page = |v0: f64, v1: f64, hl: usize, col: &str| {
        json!({
            "type": "box",
            "width": 320.0,
            "height": 200.0,
            "child": {
                "type": "chart",
                "id": "db",
                "spec": {
                    "type": "timelineBars",
                    "categories": ["Dup", "Keep", "Dup"],
                    "values": [v0, 20.0, v1],
                    "actualColor": "#94a3b8",
                    "highlights": [{ "indices": [hl], "color": col }],
                    "yLim": [0.0, 100.0]
                }
            }
        })
    };
    let doc_db = two_page_doc(
        320.0,
        200.0,
        dup_bar_page(90.0, 10.0, 0, "#ff0000"),
        dup_bar_page(10.0, 90.0, 2, "#0000ff"),
    );
    let comp_db = compile(&doc_db.to_string(), &fonts, &images).unwrap();
    let r_keep = find_chart_target_rect(&comp_db, 0, "db", &ChartTarget::Bar { category_index: 1 });
    let mut sess_db = comp_db
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.0 },
        })
        .unwrap();
    let mid_db = sess_db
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
    // Above the short middle "Keep" bar (value 20 -> height ~30px), the middle column MUST be
    // clean white (no duplicate "Dup" bar gliding across the center slot!).
    let mid_col_x = (r_keep.x().get() + 0.5 * r_keep.width().get()).round() as u32;
    let above_keep_px = pixel_at(&mid_db, mid_col_x, (r_keep.y().get() - 30.0).round() as u32);
    assert!(
        above_keep_px[0] > 235 && above_keep_px[1] > 235 && above_keep_px[2] > 235,
        "duplicate bar label 'Dup' must not match & glide across middle slot, got {above_keep_px:?}"
    );
}

#[test]
fn scenario8_labels_direct_vs_crossfade_and_anchor_enter_exit_with_subtarget_translation() {
    let fonts = latin_fonts();
    let images = ImageAssets::new();

    // 1. Direct label glide (identical multi-line label "42\npts" moving horizontally) + changed
    //    label centroid cross-fade ("10" -> "99" moving across isolated slots with clean white
    //    background) + cache-reuse stability check!
    let lbl_page = |cats: [&str; 3], vals: [f64; 3], labels: [&str; 3]| {
        json!({
            "type": "box",
            "width": 360.0,
            "height": 220.0,
            "child": {
                "type": "chart",
                "id": "lb",
                "spec": {
                    "type": "timelineBars",
                    "categories": cats,
                    "values": vals,
                    "yLim": [0.0, 100.0],
                    "gridlines": "hidden",
                    "showValues": true,
                    "valueLabels": labels
                }
            }
        })
    };
    let doc_lb = two_page_doc(
        360.0,
        220.0,
        lbl_page(
            ["Same", "Diff", "Spacer"],
            [60.0, 20.0, 5.0],
            ["42\npts", "10", "5"],
        ),
        lbl_page(
            ["Spacer", "Same", "Diff"],
            [5.0, 60.0, 80.0],
            ["5", "42\npts", "99"],
        ),
    );
    let comp_lb = compile(&doc_lb.to_string(), &fonts, &images).unwrap();
    assert!(!comp_lb.has_errors(), "{:?}", comp_lb.diagnostics());
    let mut sess_lb = comp_lb
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.0 },
        })
        .unwrap();
    let mid_lb1 = sess_lb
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
    let stats_after_1 = sess_lb.cache_stats();
    let mid_lb2 = sess_lb
        .render_transition(
            &page_id("p1"),
            &page_id("p2"),
            &TransitionSpec {
                kind: TransitionKind::Morph {
                    exclude: Vec::new(),
                    pairs: Vec::new(),
                },
                progress: 0.35,
                from_state: None,
                to_state: None,
            },
        )
        .unwrap();
    let stats_after_2 = sess_lb.cache_stats();
    assert_all_opaque(&mid_lb1);
    assert_all_opaque(&mid_lb2);
    // Pre-shaped chart_texts and glyph instances must be reused without growth across frames!
    assert_eq!(stats_after_1.3, stats_after_2.3);
    assert_eq!(stats_after_1.0, stats_after_2.0);

    // Identical multi-line "42\npts" label glided to exact horizontal center above bar top!
    // Full-opacity #111827 ink reaches < 120 (impossible for a single 50%-faded glyph over white,
    // whose minimum channel is ~136).
    let bar_same_a =
        find_chart_target_rect(&comp_lb, 0, "lb", &ChartTarget::Bar { category_index: 0 });
    let bar_same_b =
        find_chart_target_rect(&comp_lb, 1, "lb", &ChartTarget::Bar { category_index: 1 });
    let label_mid_x = (0.5 * (bar_same_a.x().get() + bar_same_b.x().get())
        + 0.5 * bar_same_a.width().get())
    .round() as u32;
    let label_y_band_top = bar_same_a.y().get().floor() as u32;
    let label_y_band_bot = (bar_same_a.y().get() + 26.0).ceil() as u32;
    let dark_label_ink = count_pixels_in_rect(
        &mid_lb1,
        label_mid_x.saturating_sub(18),
        label_y_band_top,
        label_mid_x + 18,
        label_y_band_bot,
        |px| px[0] < 120 && px[1] < 120 && px[2] < 120,
    );
    assert!(
        dark_label_ink >= 15,
        "identical multi-line label must glide directly with full crisp dark ink at midpoint x={label_mid_x} (got {dark_label_ink}px)"
    );

    // Changed label ("10" -> "99") cross-fades at its midpoint centroid and vacates both old
    // endpoint positions! Extract exact page-space label coordinates from both scenes.
    let extract_bar_label_pos = |page_idx: usize, category_index: usize| -> (f32, f32) {
        let nid = *comp_lb.doc().pages[page_idx]
            .node_by_element_id
            .get("lb")
            .unwrap();
        let lo = comp_lb.layout().node(nid).unwrap();
        let LaidOutNodeKind::Chart(sc) = &lo.kind else {
            panic!("expected chart");
        };
        for p in &sc.primitives {
            if let ChartPrimitive::Tagged {
                tag:
                    ChartTag::Target {
                        target: ChartTarget::Bar { category_index: c },
                        part: ChartPart::Label,
                        ..
                    },
                children,
            } = p
                && *c == category_index
                && let Some(ChartPrimitive::Text(t)) = children.first()
            {
                return (
                    lo.rect.x().get() + t.position.x.get(),
                    lo.rect.y().get() + t.position.y.get(),
                );
            }
        }
        panic!("missing bar label for page {page_idx} category {category_index}");
    };
    let diff_a = extract_bar_label_pos(0, 1); // "10" on p1 (value 20, middle slot)
    let diff_b = extract_bar_label_pos(1, 2); // "99" on p2 (value 80, right slot)
    let diff_mid_x = (0.5 * (diff_a.0 + diff_b.0)).round() as u32;
    let diff_mid_y = (0.5 * (diff_a.1 + diff_b.1)).round() as u32;
    // Around the midpoint centroid (with Baseline::Bottom/Alphabetic, glyphs extend ~9px above y):
    let diff_mid_ink = count_pixels_in_rect(
        &mid_lb1,
        diff_mid_x.saturating_sub(14),
        diff_mid_y.saturating_sub(12),
        diff_mid_x + 14,
        diff_mid_y + 4,
        |px| px[0] < 210 && px[1] < 210 && px[2] < 210,
    );
    let diff_mid_half_blended = count_pixels_in_rect(
        &mid_lb1,
        diff_mid_x.saturating_sub(14),
        diff_mid_y.saturating_sub(12),
        diff_mid_x + 14,
        diff_mid_y + 4,
        |px| {
            (100..=210).contains(&px[0])
                && (100..=210).contains(&px[1])
                && (100..=210).contains(&px[2])
        },
    );
    assert!(
        diff_mid_ink >= 15 && diff_mid_half_blended >= 10,
        "changed label '10'->'99' must render cross-faded ink at midpoint centroid ({diff_mid_x},{diff_mid_y}) (ink={diff_mid_ink}, blended={diff_mid_half_blended})"
    );
    // Both old endpoint positions must be clean white background (proving centroid glide, not in-place fade).
    let old_a_ink = count_pixels_in_rect(
        &mid_lb1,
        (diff_a.0.round() as u32).saturating_sub(10),
        (diff_a.1.round() as u32).saturating_sub(10),
        diff_a.0.round() as u32 + 10,
        diff_a.1.round() as u32 + 2,
        |px| !(px[0] > 235 && px[1] > 235 && px[2] > 235),
    );
    let old_b_ink = count_pixels_in_rect(
        &mid_lb1,
        (diff_b.0.round() as u32).saturating_sub(10),
        (diff_b.1.round() as u32).saturating_sub(10),
        diff_b.0.round() as u32 + 10,
        diff_b.1.round() as u32 + 2,
        |px| !(px[0] > 235 && px[1] > 235 && px[2] > 235),
    );
    assert_eq!(
        old_a_ink, 0,
        "changed label '10' must vacate old endpoint A ({diff_a:?}), got {old_a_ink} non-white px"
    );
    assert_eq!(
        old_b_ink, 0,
        "changed label '99' must vacate old endpoint B ({diff_b:?}), got {old_b_ink} non-white px"
    );

    // 2. Entering BaselineY bar with sub-target translate_y: -20 scales strictly to 50% height
    //    toward its translated baseline (y_zero - 20)!
    let enter_a = json!({
        "type": "box",
        "width": 320.0,
        "height": 220.0,
        "child": {
            "type": "chart",
            "id": "anc",
            "spec": {
                "type": "timelineBars",
                "categories": ["Keep"],
                "values": [40.0],
                "actualColor": "#2563eb",
                "yLim": [0.0, 100.0]
            }
        }
    });
    let enter_b = json!({
        "type": "box",
        "width": 320.0,
        "height": 220.0,
        "child": {
            "type": "chart",
            "id": "anc",
            "spec": {
                "type": "timelineBars",
                "categories": ["Keep", "NewBar"],
                "values": [40.0, 80.0],
                "actualColor": "#2563eb",
                "highlights": [{ "indices": [1], "color": "#dc2626" }],
                "yLim": [0.0, 100.0]
            }
        }
    });
    let doc_anc = two_page_doc(320.0, 220.0, enter_a, enter_b);
    let comp_anc = compile(&doc_anc.to_string(), &fonts, &images).unwrap();
    let new_bar_rect =
        find_chart_target_rect(&comp_anc, 1, "anc", &ChartTarget::Bar { category_index: 1 });
    let sub_shift = FrameState {
        overrides: vec![TargetOverride {
            target: FrameTarget::Chart {
                id: "anc".to_owned(),
                target: ChartTarget::Bar { category_index: 1 },
                part: Some(ChartPart::Shape),
            },
            opacity: None,
            transform: Some(Transform2D {
                translate_y: -20.0,
                ..Default::default()
            }),
            wipe: None,
            stroke_reveal: None,
        }],
        ..Default::default()
    };
    let mut sess_anc = comp_anc
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.0 },
        })
        .unwrap();
    let mid_anc = sess_anc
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
                to_state: Some(sub_shift),
            },
        )
        .unwrap();
    // Resting NewBar spans [y_top, y_base]; shifted by -20 it spans [y_top - 20, y_base - 20].
    // Scaled by u=0.5 around translated baseline (y_base - 20), it spans [y_base - 20 - 0.5*h, y_base - 20]!
    let y_base_shifted = new_bar_rect.y().get() + new_bar_rect.height().get() - 20.0;
    let half_top = y_base_shifted - 0.5 * new_bar_rect.height().get();
    let bx = (new_bar_rect.x().get() + 0.5 * new_bar_rect.width().get()).round() as u32;
    let inside_half = pixel_at(&mid_anc, bx, (y_base_shifted - 6.0).round() as u32);
    let above_half = pixel_at(&mid_anc, bx, (half_top - 6.0).round() as u32);
    let below_shifted_base = pixel_at(&mid_anc, bx, (y_base_shifted + 6.0).round() as u32);
    assert!(
        inside_half[0] > 200 && inside_half[2] < 200,
        "entering BaselineY bar must be painted just above shifted baseline, got {inside_half:?}"
    );
    assert!(
        above_half[0] > 230 && above_half[1] > 230 && above_half[2] > 230,
        "above 50% scaled height must be clean background, got {above_half:?}"
    );
    assert!(
        below_shifted_base[0] > 230 && below_shifted_base[1] > 230 && below_shifted_base[2] > 230,
        "below translated baseline (y_base - 20) must be clean background, got {below_shifted_base:?}"
    );

    // 3. Entering BaselineX horizontal bar scales strictly to 50% width toward x_base!
    let hb_a = json!({
        "type": "box",
        "width": 320.0,
        "height": 200.0,
        "child": {
            "type": "chart",
            "id": "hb",
            "spec": {
                "type": "horizontalBars",
                "categories": ["Keep"],
                "values": [40.0],
                "barColor": "#2563eb",
                "xLim": [0.0, 100.0]
            }
        }
    });
    let hb_b = json!({
        "type": "box",
        "width": 320.0,
        "height": 200.0,
        "child": {
            "type": "chart",
            "id": "hb",
            "spec": {
                "type": "horizontalBars",
                "categories": ["Keep", "NewH"],
                "values": [40.0, 80.0],
                "barColor": "#2563eb",
                "highlightIndex": 1,
                "highlightColor": "#dc2626",
                "xLim": [0.0, 100.0]
            }
        }
    });
    let doc_hb = two_page_doc(320.0, 200.0, hb_a, hb_b);
    let comp_hb = compile(&doc_hb.to_string(), &fonts, &images).unwrap();
    let nh_rect =
        find_chart_target_rect(&comp_hb, 1, "hb", &ChartTarget::Bar { category_index: 1 });
    let mut sess_hb = comp_hb
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.0 },
        })
        .unwrap();
    let mid_hb = sess_hb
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
    let nh_cy = (nh_rect.y().get() + 0.5 * nh_rect.height().get()).round() as u32;
    let nh_in = pixel_at(
        &mid_hb,
        (nh_rect.x().get() + 0.25 * nh_rect.width().get()).round() as u32,
        nh_cy,
    );
    let nh_out = pixel_at(
        &mid_hb,
        (nh_rect.x().get() + 0.75 * nh_rect.width().get()).round() as u32,
        nh_cy,
    );
    assert!(
        nh_in[0] > 200 && nh_in[2] < 200,
        "entering BaselineX horizontal bar must paint inside 0..50% width, got {nh_in:?}"
    );
    assert!(
        nh_out[0] > 235 && nh_out[1] > 235 && nh_out[2] > 235,
        "beyond 50% width of entering BaselineX horizontal bar must be clean white, got {nh_out:?}"
    );

    // 4. Entering Center treemap tile scales to 0.925 around its own center + entering None-anchored
    //    referenceLine mark pure-fades in place with zero shift!
    let cn_a = json!({
        "type": "box",
        "width": 320.0,
        "height": 200.0,
        "child": {
            "type": "chart",
            "id": "cn",
            "spec": {
                "type": "treemap",
                "items": [{ "label": "Keep", "value": 50.0, "color": "#2563eb" }]
            }
        }
    });
    let cn_b = json!({
        "type": "box",
        "width": 320.0,
        "height": 200.0,
        "child": {
            "type": "chart",
            "id": "cn",
            "spec": {
                "type": "treemap",
                "items": [
                    { "label": "Keep", "value": 50.0, "color": "#2563eb" },
                    { "label": "EnterTile", "value": 50.0, "color": "#dc2626" }
                ]
            }
        }
    });
    let doc_cn = two_page_doc(320.0, 200.0, cn_a, cn_b);
    let comp_cn = compile(&doc_cn.to_string(), &fonts, &images).unwrap();
    let tile_r = find_chart_target_rect(
        &comp_cn,
        1,
        "cn",
        &ChartTarget::Tile {
            group_index: None,
            item_index: 1,
        },
    );
    let mut sess_cn = comp_cn
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.0 },
        })
        .unwrap();
    let mid_cn = sess_cn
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
    // At s = 0.925 around center, tile shrinks by 3.75% (~5.5px) from its right edge while center
    // is 50% red over white (~[238, 146, 146])!
    let tile_cx = (tile_r.x().get() + 0.5 * tile_r.width().get()).round() as u32;
    let tile_cy = (tile_r.y().get() + 0.75 * tile_r.height().get()).round() as u32;
    let center_px = pixel_at(&mid_cn, tile_cx, tile_cy);
    let edge_px = pixel_at(
        &mid_cn,
        (tile_r.x().get() + tile_r.width().get() - 1.5).round() as u32,
        tile_cy,
    );
    assert!(
        center_px[0] > 200 && center_px[1] < 180 && center_px[2] < 180,
        "entering Center tile must be faded red at center, got {center_px:?}"
    );
    assert!(
        edge_px[0] > 240 && edge_px[1] > 240 && edge_px[2] > 240,
        "entering Center tile must shrink inward to 0.925 leaving its outer 1.5px edge white, got {edge_px:?}"
    );

    // Entering None-anchored ReferenceLine mark pure-fades in place at its exact resting Y!
    let nl_a = json!({
        "type": "box",
        "width": 320.0,
        "height": 200.0,
        "child": {
            "type": "chart",
            "id": "nl",
            "spec": {
                "type": "timelineBars",
                "categories": ["A"],
                "values": [20.0],
                "yLim": [0.0, 100.0]
            }
        }
    });
    let nl_b = json!({
        "type": "box",
        "width": 320.0,
        "height": 200.0,
        "child": {
            "type": "chart",
            "id": "nl",
            "spec": {
                "type": "timelineBars",
                "categories": ["A"],
                "values": [20.0],
                "yLim": [0.0, 100.0],
                "marks": [{ "type": "referenceLine", "value": 80.0, "color": "#dc2626", "lineStyle": "solid" }]
            }
        }
    });
    let doc_nl = two_page_doc(320.0, 200.0, nl_a, nl_b);
    let comp_nl = compile(&doc_nl.to_string(), &fonts, &images).unwrap();
    let node_nl = *comp_nl.doc().pages[1].node_by_element_id.get("nl").unwrap();
    let lo_nl = comp_nl.layout().node(node_nl).unwrap();
    let LaidOutNodeKind::Chart(sc_nl) = &lo_nl.kind else {
        panic!("expected chart");
    };
    let y80 =
        (lo_nl.rect.y().get() + sc_nl.plot_box.y().get() + 0.2 * sc_nl.plot_box.height().get())
            .round() as u32;
    let mut sess_nl = comp_nl
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.0 },
        })
        .unwrap();
    let mid_nl = sess_nl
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
    let faded_red = count_pixels_in_rect(
        &mid_nl,
        (lo_nl.rect.x().get() + sc_nl.plot_box.x().get() + 5.0) as u32,
        y80.saturating_sub(1),
        (lo_nl.rect.x().get() + sc_nl.plot_box.x().get() + sc_nl.plot_box.width().get() - 5.0)
            as u32,
        y80 + 2,
        |px| px[0] > 210 && px[1] > 100 && px[1] < 210 && px[2] > 100 && px[2] < 210,
    );
    assert!(
        faded_red > 80,
        "entering None-anchored referenceLine must pure-fade at exact resting y=80 (got {faded_red} px)"
    );
}

// ============================================================================
// Increment 5 — Scenario 2: Cross-family bar <-> pie, bar <-> donut,
//               treemap <-> pie, treemap <-> horizontalBars contour morphing
// ============================================================================

#[test]
fn inc5_scenario2_cross_family_bar_pie_donut_and_treemap_contour_morphing() {
    let fonts = latin_fonts();
    let images = ImageAssets::new();

    // 1. Rounded timelineBars (`Rect`, radius > 0) <-> multi-slice `pie` (`Path` + separator stroke)
    //    using `#ff0000 -> #0000ff`: at p=0.5, Tier 2 closed-contour morph paints a single OPAQUE
    //    solid purple (`[128, 0, 128, 255]`) contour with ZERO translucent double-ghosting!
    let bar_rounded = json!({
        "type": "box",
        "width": 320.0,
        "height": 220.0,
        "child": {
            "type": "chart",
            "id": "bp",
            "spec": {
                "type": "timelineBars",
                "categories": ["Alpha", "Beta"],
                "values": [85.0, 40.0],
                "actualColor": "#ff0000",
                "yLim": [0.0, 100.0],
                "gridlines": "hidden",
                "showValues": false
            }
        }
    });
    let pie_multi = json!({
        "type": "box",
        "width": 320.0,
        "height": 220.0,
        "child": {
            "type": "chart",
            "id": "bp",
            "spec": {
                "type": "pie",
                "slices": [
                    { "label": "Alpha", "value": 65.0, "color": "#0000ff" },
                    { "label": "Beta", "value": 35.0, "color": "#16a34a" }
                ],
                "sliceLabels": "none",
                "legendLoc": "none"
            }
        }
    });
    let doc_bp = two_page_doc(320.0, 220.0, bar_rounded, pie_multi);
    let comp_bp = compile(&doc_bp.to_string(), &fonts, &images).unwrap();
    assert!(!comp_bp.has_errors(), "{:?}", comp_bp.diagnostics());
    assert_eq!(
        morph_actor_mode_for(&comp_bp, 0, 1, None, None, "bp"),
        MorphActorMode::Chart
    );

    let mut sess_bp = comp_bp
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.0 },
        })
        .unwrap();
    let f0 = sess_bp.render_frame(&page_id("p1"), None).unwrap();
    let f1 = sess_bp.render_frame(&page_id("p2"), None).unwrap();
    let t0 = sess_bp
        .render_transition(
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
        .unwrap();
    let t1 = sess_bp
        .render_transition(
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
        .unwrap();
    assert_eq!(t0.pixels(), f0.pixels(), "p=0.0 must be byte-identical");
    assert_eq!(t1.pixels(), f1.pixels(), "p=1.0 must be byte-identical");

    let mid_bp = sess_bp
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
    assert_all_opaque(&mid_bp);
    // Count solid opaque purple pixels (`[128, 0, 128, 255]` within ±6):
    // Cross-fade fallback over white would yield pale translucent `[191, 128, 191]` everywhere
    // outside a tiny overlap and ZERO pure `[128, 0, 128]` where bar & wedge diverge!
    let solid_purple = count_pixels_in_rect(&mid_bp, 0, 0, 320, 220, |px| {
        (i32::from(px[0]) - 128).abs() <= 6 && px[1] <= 8 && (i32::from(px[2]) - 128).abs() <= 6
    });
    assert!(
        solid_purple >= 1500,
        "bar <-> multi-slice pie must render large solid purple morphed contour (>=1500px, got {solid_purple})"
    );
    // Also verify uncropped bar morphs out of plot_box cleanly (pie sits vertically/rightward beyond
    // bar's plot_box top/bottom — check Beta/Alpha pixels outside bar's top/right plot_box margin if any,
    // and specifically verify NO translucent pale-red `[255, 128, 128]` ghost bar!).
    let ghost_pink = count_pixels_in_rect(&mid_bp, 0, 0, 320, 220, |px| {
        px[0] > 235 && px[1] > 100 && px[1] < 160 && px[2] > 100 && px[2] < 160
    });
    assert!(
        ghost_pink < 40,
        "closed-contour bar <-> pie must not leave translucent ghost bar pixels (got {ghost_pink})"
    );

    // 2. timelineBars (`Rect`) <-> 1-slice `pie` (`Circle`) — tests `Rect <-> Circle` contour!
    let bar_single = json!({
        "type": "box",
        "width": 280.0,
        "height": 220.0,
        "child": {
            "type": "chart",
            "id": "bc",
            "spec": {
                "type": "timelineBars",
                "categories": ["Only"],
                "values": [80.0],
                "actualColor": "#ff0000",
                "yLim": [0.0, 100.0],
                "gridlines": "hidden",
                "showValues": false
            }
        }
    });
    let pie_single = json!({
        "type": "box",
        "width": 280.0,
        "height": 220.0,
        "child": {
            "type": "chart",
            "id": "bc",
            "spec": {
                "type": "pie",
                "slices": [{ "label": "Only", "value": 100.0, "color": "#0000ff" }],
                "sliceLabels": "none",
                "legendLoc": "none"
            }
        }
    });
    let doc_bc = two_page_doc(280.0, 220.0, bar_single, pie_single);
    let comp_bc = compile(&doc_bc.to_string(), &fonts, &images).unwrap();
    assert!(!comp_bc.has_errors(), "{:?}", comp_bc.diagnostics());
    let mut sess_bc = comp_bc
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.0 },
        })
        .unwrap();
    let mid_bc = sess_bc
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
    let solid_purple_bc = count_pixels_in_rect(&mid_bc, 0, 0, 280, 220, |px| {
        (i32::from(px[0]) - 128).abs() <= 6 && px[1] <= 8 && (i32::from(px[2]) - 128).abs() <= 6
    });
    assert!(
        solid_purple_bc >= 2500,
        "bar <-> 1-slice pie (Rect <-> Circle) must morph as solid purple contour (got {solid_purple_bc})"
    );

    // 3. yLim-cropped bar <-> multi-slice pie: cropped bar smoothly expands its one-sided ClipRect
    //    without popping at p -> 0+!
    let bar_cropped = json!({
        "type": "box",
        "width": 280.0,
        "height": 220.0,
        "child": {
            "type": "chart",
            "id": "crop",
            "spec": {
                "type": "timelineBars",
                "categories": ["Big", "Small"],
                "values": [160.0, 40.0],
                "actualColor": "#ff0000",
                "yLim": [0.0, 100.0],
                "gridlines": "hidden",
                "showValues": false
            }
        }
    });
    let pie_crop_target = json!({
        "type": "box",
        "width": 280.0,
        "height": 220.0,
        "child": {
            "type": "chart",
            "id": "crop",
            "spec": {
                "type": "pie",
                "slices": [
                    { "label": "Big", "value": 80.0, "color": "#0000ff" },
                    { "label": "Small", "value": 20.0, "color": "#16a34a" }
                ],
                "sliceLabels": "none",
                "legendLoc": "none"
            }
        }
    });
    let doc_crop = two_page_doc(280.0, 220.0, bar_cropped, pie_crop_target);
    let comp_crop = compile(&doc_crop.to_string(), &fonts, &images).unwrap();
    assert!(!comp_crop.has_errors(), "{:?}", comp_crop.diagnostics());
    let mut sess_crop = comp_crop
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.0 },
        })
        .unwrap();
    let crop_0 = sess_crop.render_frame(&page_id("p1"), None).unwrap();
    let crop_near0 = sess_crop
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
    let node_crop = *comp_crop.doc().pages[0]
        .node_by_element_id
        .get("crop")
        .unwrap();
    let lo_crop = comp_crop.layout().node(node_crop).unwrap();
    let LaidOutNodeKind::Chart(sc_crop) = &lo_crop.kind else {
        panic!("expected chart");
    };
    let top_margin_y = (lo_crop.rect.y().get() + sc_crop.plot_box.y().get()).floor() as u32;
    assert!(top_margin_y >= 4, "expected top margin above plot_box");
    // Just above plot_box at p=0.01, cropped bar MUST NOT pop out above top_margin_y!
    let popped_red_above = count_pixels_in_rect(
        &crop_near0,
        0,
        0,
        280,
        top_margin_y.saturating_sub(2),
        |px| px[0] > 180 && px[1] < 100 && px[2] < 100,
    );
    assert_eq!(
        popped_red_above, 0,
        "yLim-cropped bar must not pop out above plot_box at p=0.01 (got {popped_red_above} px)"
    );
    assert!(
        mean_abs_diff(&crop_0, &crop_near0) < 3.0,
        "yLim-cropped bar <-> pie must converge smoothly near p=0 (mean={})",
        mean_abs_diff(&crop_0, &crop_near0)
    );

    // 4. horizontalBars <-> multi-slice donut (`Rect <-> Path`) AND treemap <-> pie (`Rect <-> Path`)
    //    AND treemap <-> horizontalBars (Tier 1 `Rect <-> Rect` retained).
    let hbar = json!({
        "type": "box",
        "width": 300.0,
        "height": 220.0,
        "child": {
            "type": "chart",
            "id": "hb-dn",
            "spec": {
                "type": "horizontalBars",
                "categories": ["North", "South"],
                "values": [70.0, 30.0],
                "barColor": "#ff0000",
                "xLim": [0.0, 100.0],
                "gridlines": "hidden",
                "showValues": false
            }
        }
    });
    let donut_multi = json!({
        "type": "box",
        "width": 300.0,
        "height": 220.0,
        "child": {
            "type": "chart",
            "id": "hb-dn",
            "spec": {
                "type": "donut",
                "innerRadiusRatio": 0.55,
                "slices": [
                    { "label": "North", "value": 70.0, "color": "#0000ff" },
                    { "label": "South", "value": 30.0, "color": "#16a34a" }
                ],
                "sliceLabels": "none",
                "legendLoc": "none"
            }
        }
    });
    let doc_hd = two_page_doc(300.0, 220.0, hbar.clone(), donut_multi);
    let comp_hd = compile(&doc_hd.to_string(), &fonts, &images).unwrap();
    assert!(!comp_hd.has_errors(), "{:?}", comp_hd.diagnostics());
    let mut sess_hd = comp_hd
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.0 },
        })
        .unwrap();
    let mid_hd = sess_hd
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
    let solid_purple_hd = count_pixels_in_rect(&mid_hd, 0, 0, 300, 220, |px| {
        (i32::from(px[0]) - 128).abs() <= 6 && px[1] <= 8 && (i32::from(px[2]) - 128).abs() <= 6
    });
    assert!(
        solid_purple_hd >= 1000,
        "horizontalBars <-> multi-slice donut must morph as solid purple contour (got {solid_purple_hd})"
    );

    // treemap <-> pie (`Rect <-> Path`)
    let tm = json!({
        "type": "box",
        "width": 300.0,
        "height": 220.0,
        "child": {
            "type": "chart",
            "id": "tm-p",
            "spec": {
                "type": "treemap",
                "items": [
                    { "label": "North", "value": 70.0, "color": "#ff0000" },
                    { "label": "South", "value": 30.0, "color": "#16a34a" }
                ]
            }
        }
    });
    let pie_tm = json!({
        "type": "box",
        "width": 300.0,
        "height": 220.0,
        "child": {
            "type": "chart",
            "id": "tm-p",
            "spec": {
                "type": "pie",
                "slices": [
                    { "label": "North", "value": 70.0, "color": "#0000ff" },
                    { "label": "South", "value": 30.0, "color": "#16a34a" }
                ],
                "sliceLabels": "none",
                "legendLoc": "none"
            }
        }
    });
    let doc_tp = two_page_doc(300.0, 220.0, tm.clone(), pie_tm);
    let comp_tp = compile(&doc_tp.to_string(), &fonts, &images).unwrap();
    assert!(!comp_tp.has_errors(), "{:?}", comp_tp.diagnostics());
    let mut sess_tp = comp_tp
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.0 },
        })
        .unwrap();
    let mid_tp = sess_tp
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
    let solid_purple_tp = count_pixels_in_rect(&mid_tp, 0, 0, 300, 220, |px| {
        (i32::from(px[0]) - 128).abs() <= 6 && px[1] <= 8 && (i32::from(px[2]) - 128).abs() <= 6
    });
    assert!(
        solid_purple_tp >= 2000,
        "treemap <-> pie must morph as solid purple contour (got {solid_purple_tp})"
    );

    // treemap <-> horizontalBars (retains Tier 1 `Rect <-> Rect`)
    let mut hbar_tm = hbar;
    hbar_tm["child"]["id"] = json!("tm-p");
    let doc_th = two_page_doc(300.0, 220.0, tm, hbar_tm);
    let comp_th = compile(&doc_th.to_string(), &fonts, &images).unwrap();
    assert!(!comp_th.has_errors(), "{:?}", comp_th.diagnostics());
    let ra_tile = find_chart_target_rect(
        &comp_th,
        0,
        "tm-p",
        &ChartTarget::Tile {
            group_index: None,
            item_index: 0,
        },
    );
    let rb_bar =
        find_chart_target_rect(&comp_th, 1, "tm-p", &ChartTarget::Bar { category_index: 0 });
    let mut sess_th = comp_th
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.0 },
        })
        .unwrap();
    let mid_th = sess_th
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
    // Exact Tier 1 Rect midpoint corner interior must be solid red (`#ff0000 -> #ff0000`)!
    let mx0 = (0.5 * (ra_tile.x().get() + rb_bar.x().get())).round() as u32;
    let my0 = (0.5 * (ra_tile.y().get() + rb_bar.y().get())).round() as u32;
    let mx1 = (0.5
        * ((ra_tile.x().get() + ra_tile.width().get()) + (rb_bar.x().get() + rb_bar.width().get())))
    .round() as u32;
    let my1 = (0.5
        * ((ra_tile.y().get() + ra_tile.height().get())
            + (rb_bar.y().get() + rb_bar.height().get())))
    .round() as u32;
    // Sample near bottom-left corner (away from any tile label at top-left)
    let corner_px = pixel_at(&mid_th, mx0 + 3, my1.saturating_sub(3));
    let opposite_corner_px = pixel_at(&mid_th, mx1.saturating_sub(3), my0 + 3);
    assert!(
        corner_px[0] > 240 && corner_px[1] < 15 && corner_px[2] < 15,
        "treemap <-> horizontalBars must retain sharp Tier 1 Rect corner at ({},{}), got {corner_px:?}",
        mx0 + 3,
        my1.saturating_sub(3)
    );
    assert!(
        opposite_corner_px[0] > 240 && opposite_corner_px[1] < 15 && opposite_corner_px[2] < 15,
        "treemap <-> horizontalBars must retain sharp Tier 1 Rect opposite corner, got {opposite_corner_px:?}"
    );

    // 5. Direct pixel verification of rounded `Rect { radius: 12.0 }` <-> single-subpath closed
    //    `Path` via `render_chart_actor`: proves rounded-rect Bezier contour sampling renders a
    //    solid purple (`[128, 0, 128, 255]`) morphed interior while rounding corners cleanly!
    let dummy_doc = two_page_doc(
        160.0,
        160.0,
        json!({
            "type": "box",
            "width": 160.0,
            "height": 160.0,
            "child": {
                "type": "chart",
                "id": "rc",
                "spec": {
                    "type": "timelineBars",
                    "categories": ["Only"],
                    "values": [50.0],
                    "yLim": [0.0, 100.0]
                }
            }
        }),
        json!({
            "type": "box",
            "width": 160.0,
            "height": 160.0,
            "child": {
                "type": "chart",
                "id": "rc",
                "spec": {
                    "type": "pie",
                    "slices": [{ "label": "Only", "value": 100.0 }],
                    "sliceLabels": "none",
                    "legendLoc": "none"
                }
            }
        }),
    );
    let comp_rc = compile(&dummy_doc.to_string(), &fonts, &images).unwrap();
    let n_rc_a = *comp_rc.doc().pages[0].node_by_element_id.get("rc").unwrap();
    let n_rc_b = *comp_rc.doc().pages[1].node_by_element_id.get("rc").unwrap();
    let (
        crate::compiler::bind::BoundNode::Chart(bc_a),
        crate::compiler::bind::BoundNode::Chart(bc_b),
    ) = (
        &comp_rc.doc().node(n_rc_a).unwrap().kind,
        &comp_rc.doc().node(n_rc_b).unwrap().kind,
    )
    else {
        panic!("expected charts");
    };
    let pt = |v: f32| Pt::new("rc", v).unwrap();
    let full_vp = Rect::new(pt(0.0), pt(0.0), pt(160.0), pt(160.0)).unwrap();
    let scene_rounded_rect = ChartScene {
        viewport: ChartViewport::new(pt(160.0), pt(160.0)).unwrap(),
        plot_box: full_vp,
        font_families: Vec::new(),
        primitives: vec![ChartPrimitive::Tagged {
            tag: ChartTag::target(
                ChartTarget::Bar { category_index: 0 },
                ChartPart::Shape,
                None,
            ),
            children: vec![ChartPrimitive::Rect {
                rect: Rect::new(pt(20.0), pt(20.0), pt(120.0), pt(120.0)).unwrap(),
                radius: pt(24.0),
                fill: Some(Rgba {
                    r: 255,
                    g: 0,
                    b: 0,
                    a: 255,
                }),
                stroke: None,
            }],
        }],
        zero_baseline: None,
        compact_mode: ChartCompactMode::Regular,
        clip_state: ChartClipState::Unclipped,
        domains: None,
        category_ticks: None,
        legend: None,
        value_labels: None,
        segment_labels: None,
        end_labels: None,
        stacked_area: None,
        polar: None,
        sankey: None,
        treemap: None,
    };
    let scene_closed_path = ChartScene {
        viewport: ChartViewport::new(pt(160.0), pt(160.0)).unwrap(),
        plot_box: full_vp,
        font_families: Vec::new(),
        primitives: vec![ChartPrimitive::Tagged {
            tag: ChartTag::target(
                ChartTarget::Slice { slice_index: 0 },
                ChartPart::Shape,
                None,
            ),
            children: vec![ChartPrimitive::Path {
                commands: vec![
                    crate::charts::PathCommand::MoveTo(Point {
                        x: pt(80.0),
                        y: pt(20.0),
                    }),
                    crate::charts::PathCommand::LineTo(Point {
                        x: pt(140.0),
                        y: pt(80.0),
                    }),
                    crate::charts::PathCommand::LineTo(Point {
                        x: pt(80.0),
                        y: pt(140.0),
                    }),
                    crate::charts::PathCommand::LineTo(Point {
                        x: pt(20.0),
                        y: pt(80.0),
                    }),
                    crate::charts::PathCommand::Close,
                ],
                fill: Some(Rgba {
                    r: 0,
                    g: 0,
                    b: 255,
                    a: 255,
                }),
                stroke: None,
            }],
        }],
        zero_baseline: None,
        compact_mode: ChartCompactMode::Regular,
        clip_state: ChartClipState::Unclipped,
        domains: None,
        category_ticks: None,
        legend: None,
        value_labels: None,
        segment_labels: None,
        end_labels: None,
        stacked_area: None,
        polar: None,
        sankey: None,
        treemap: None,
    };
    let mut pm = Pixmap::new(160, 160).unwrap();
    pm.fill(Color::WHITE);
    let mut pool = MaskPool::new();
    let mut gc = GlyphOutlineCache::new();
    let mut ct = IndexMap::new();
    let mut tick_shaper = None;
    let mut tick_texts = crate::compiler::emit::raster::TickTextCache::new();
    {
        let mut target = RenderTarget::new(&mut pm, &mut pool, 1.0, 0.0, 0.0);
        render_chart_actor(
            &mut target,
            ChartMorphArgs {
                fonts: &fonts,
                glyph_cache: &mut gc,
                chart_texts: &mut ct,
                tick_shaper: &mut tick_shaper,
                tick_texts: &mut tick_texts,
                base_scale: 1.0,
                from_node: n_rc_a,
                to_node: n_rc_b,
                chart_a: bc_a,
                chart_b: bc_b,
                scene_a: &scene_rounded_rect,
                scene_b: &scene_closed_path,
                origin_a: (0.0, 0.0),
                origin_b: (0.0, 0.0),
                eff_op_a: 1.0,
                eff_op_b: 1.0,
                resting_snap_baseline_y: true,
                ov_a: None,
                ov_b: None,
                progress: 0.5,
            },
        )
        .unwrap();
        target.finish();
    }
    let idx = (80 * 160 + 80) * 4;
    let center = &pm.data()[idx..idx + 4];
    assert!(
        (i32::from(center[0]) - 128).abs() <= 4
            && center[1] <= 4
            && (i32::from(center[2]) - 128).abs() <= 4
            && center[3] == 255,
        "rounded Rect <-> closed Path must morph cleanly to solid purple at center, got {center:?}"
    );
    // Outer sharp corner (22, 22) must stay pure white!
    let c_idx = (22 * 160 + 22) * 4;
    assert_eq!(&pm.data()[c_idx..c_idx + 4], &[255, 255, 255, 255]);
}

// ============================================================================
// Increment 5 — Scenario 3: Cross-family bar <-> scatter, scatter <-> bubble,
//               and bar <-> lollipop closed-contour morphing
// ============================================================================

#[test]
fn inc5_scenario3_bar_scatter_bubble_and_bar_lollipop_contour_morphing() {
    let fonts = latin_fonts();
    let images = ImageAssets::new();

    // 1. bar (`Rect`, `#ff0000`) <-> labeled single-series `scatter` across `circle`,
    //    `diamond`, `triangleUp`, and `plus` (`#0000ff` with halo stroke):
    //    every shape renders solid purple `[128, 0, 128, 255]` contour interior at p=0.5!
    for shape in ["circle", "diamond", "triangleUp", "plus"] {
        let bar_p = json!({
            "type": "box",
            "width": 300.0,
            "height": 220.0,
            "child": {
                "type": "chart",
                "id": "bs",
                "spec": {
                    "type": "timelineBars",
                    "categories": ["Acme"],
                    "values": [80.0],
                    "actualColor": "#ff0000",
                    "yLim": [0.0, 100.0],
                    "gridlines": "hidden",
                    "showValues": false
                }
            }
        });
        let scatter_p = json!({
            "type": "box",
            "width": 300.0,
            "height": 220.0,
            "child": {
                "type": "chart",
                "id": "bs",
                "spec": {
                    "type": "scatter",
                    "series": [{
                        "name": "Firms",
                        "color": "#0000ff",
                        "shape": shape,
                        "points": [{ "x": 50.0, "y": 80.0, "label": "Acme" }]
                    }],
                    "xLim": [0.0, 100.0],
                    "yLim": [0.0, 100.0],
                    "gridlines": "none"
                }
            }
        });
        let doc = two_page_doc(300.0, 220.0, bar_p, scatter_p);
        let comp = compile(&doc.to_string(), &fonts, &images).unwrap();
        assert!(!comp.has_errors(), "{shape}: {:?}", comp.diagnostics());
        let mut sess = comp
            .raster_session(&RasterOptions {
                size: RasterSize::Scale { scale: 2.0 },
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
                    from_state: None,
                    to_state: None,
                },
            )
            .unwrap();
        assert_all_opaque(&mid);
        let solid_purple = count_pixels_in_rect(&mid, 0, 0, 600, 440, |px| {
            (i32::from(px[0]) - 128).abs() <= 8
                && px[1] <= 10
                && (i32::from(px[2]) - 128).abs() <= 8
        });
        assert!(
            solid_purple >= 400,
            "bar <-> scatter({shape}) must morph as solid purple contour (got {solid_purple} px)"
        );
    }

    // 2. scatter (`Polygon` diamond, `#ff0000`) <-> bubble (`Circle`, `#0000ff`, fillOpacity: 1.0)
    let sc_diamond = json!({
        "type": "box",
        "width": 320.0,
        "height": 220.0,
        "child": {
            "type": "chart",
            "id": "db",
            "spec": {
                "type": "scatter",
                "series": [{
                    "name": "S",
                    "color": "#ff0000",
                    "shape": "diamond",
                    "points": [{ "x": 20.0, "y": 20.0, "label": "Acme" }]
                }],
                "xLim": [0.0, 100.0],
                "yLim": [0.0, 100.0],
                "gridlines": "none"
            }
        }
    });
    let bub_circle = json!({
        "type": "box",
        "width": 320.0,
        "height": 220.0,
        "child": {
            "type": "chart",
            "id": "db",
            "spec": {
                "type": "bubble",
                "series": [{
                    "name": "B",
                    "color": "#0000ff",
                    "points": [{ "x": 80.0, "y": 80.0, "size": 100.0, "label": "Acme" }]
                }],
                "xLim": [0.0, 100.0],
                "yLim": [0.0, 100.0],
                "fillOpacity": 1.0,
                "gridlines": "none"
            }
        }
    });
    let doc_db = two_page_doc(320.0, 220.0, sc_diamond, bub_circle);
    let comp_db = compile(&doc_db.to_string(), &fonts, &images).unwrap();
    assert!(!comp_db.has_errors(), "{:?}", comp_db.diagnostics());
    let mut sess_db = comp_db
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 2.0 },
        })
        .unwrap();
    let mid_db = sess_db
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
    let solid_purple_db = count_pixels_in_rect(&mid_db, 0, 0, 640, 440, |px| {
        (i32::from(px[0]) - 128).abs() <= 8 && px[1] <= 10 && (i32::from(px[2]) - 128).abs() <= 8
    });
    assert!(
        solid_purple_db >= 120,
        "scatter(diamond Polygon) <-> bubble(Circle) must morph as solid purple contour (got {solid_purple_db} px)"
    );

    // 3. bar <-> lollipop: strict solid `[128, 0, 128, 255]` contour interior (falsifying old
    //    centroid cross-fade) while LollipopStem Line grows behind from BaselineY & BaselineX!
    let vbar = json!({
        "type": "box",
        "width": 320.0,
        "height": 220.0,
        "child": {
            "type": "chart",
            "id": "vl",
            "spec": {
                "type": "timelineBars",
                "style": "bar",
                "categories": ["Alpha", "Beta"],
                "values": [80.0, 40.0],
                "actualColor": "#ff0000",
                "yLim": [0.0, 100.0],
                "gridlines": "hidden"
            }
        }
    });
    let vlol = json!({
        "type": "box",
        "width": 320.0,
        "height": 220.0,
        "child": {
            "type": "chart",
            "id": "vl",
            "spec": {
                "type": "timelineBars",
                "style": "lollipop",
                "categories": ["Alpha", "Beta"],
                "values": [80.0, 40.0],
                "actualColor": "#0000ff",
                "yLim": [0.0, 100.0],
                "gridlines": "hidden"
            }
        }
    });
    let doc_vl = two_page_doc(320.0, 220.0, vbar, vlol);
    let comp_vl = compile(&doc_vl.to_string(), &fonts, &images).unwrap();
    let bar_rect =
        find_chart_target_rect(&comp_vl, 0, "vl", &ChartTarget::Bar { category_index: 0 });
    let mut sess_vl = comp_vl
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.0 },
        })
        .unwrap();
    let mid_vl = sess_vl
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
    let bar_cy = bar_rect.y().get() + 0.5 * bar_rect.height().get();
    let dot_y = bar_rect.y().get();
    let cx = (bar_rect.x().get() + 0.5 * bar_rect.width().get()).round() as u32;
    let cy = (0.5 * (bar_cy + dot_y)).round() as u32;
    let cpx = pixel_at(&mid_vl, cx, cy);
    assert!(
        (i32::from(cpx[0]) - 128).abs() <= 6 && cpx[1] <= 8 && (i32::from(cpx[2]) - 128).abs() <= 6,
        "bar <-> lollipop contour interior at ({cx},{cy}) must be solid purple [128,0,128], got {cpx:?}"
    );
    // Stem grows upward from BaselineY below the morphed contour:
    let stem_y = (bar_rect.y().get() + bar_rect.height().get() - 8.0).round() as u32;
    let stem_blue = count_pixels_in_rect(
        &mid_vl,
        cx.saturating_sub(2),
        stem_y.saturating_sub(4),
        cx + 3,
        stem_y + 4,
        |px| px[2] > px[0].saturating_add(20),
    );
    assert!(
        stem_blue >= 4,
        "vertical lollipop stem must grow from BaselineY below contour (got {stem_blue} blue px)"
    );

    // 4. horizontalBars (`Rect`) <-> horizontal `lollipop` (`Circle` + `BaselineX` stem)!
    let hbar = json!({
        "type": "box",
        "width": 320.0,
        "height": 180.0,
        "child": {
            "type": "chart",
            "id": "hl",
            "spec": {
                "type": "horizontalBars",
                "style": "bar",
                "categories": ["Alpha", "Beta"],
                "values": [80.0, 40.0],
                "barColor": "#ff0000",
                "xLim": [0.0, 100.0],
                "gridlines": "hidden"
            }
        }
    });
    let hlol = json!({
        "type": "box",
        "width": 320.0,
        "height": 180.0,
        "child": {
            "type": "chart",
            "id": "hl",
            "spec": {
                "type": "horizontalBars",
                "style": "lollipop",
                "categories": ["Alpha", "Beta"],
                "values": [80.0, 40.0],
                "barColor": "#0000ff",
                "xLim": [0.0, 100.0],
                "gridlines": "hidden"
            }
        }
    });
    let doc_hl = two_page_doc(320.0, 180.0, hbar, hlol);
    let comp_hl = compile(&doc_hl.to_string(), &fonts, &images).unwrap();
    let hbar_rect =
        find_chart_target_rect(&comp_hl, 0, "hl", &ChartTarget::Bar { category_index: 0 });
    let mut sess_hl = comp_hl
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.0 },
        })
        .unwrap();
    let mid_hl = sess_hl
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
    let hbar_cx = hbar_rect.x().get() + 0.5 * hbar_rect.width().get();
    let hdot_x = hbar_rect.x().get() + hbar_rect.width().get();
    let hmx = (0.5 * (hbar_cx + hdot_x)).round() as u32;
    let hmy = (hbar_rect.y().get() + 0.5 * hbar_rect.height().get()).round() as u32;
    let hcpx = pixel_at(&mid_hl, hmx, hmy);
    assert!(
        (i32::from(hcpx[0]) - 128).abs() <= 6
            && hcpx[1] <= 8
            && (i32::from(hcpx[2]) - 128).abs() <= 6,
        "horizontal bar <-> lollipop contour interior at ({hmx},{hmy}) must be solid purple, got {hcpx:?}"
    );
    let hstem_x = (hbar_rect.x().get() + 8.0).round() as u32;
    let hstem_blue = count_pixels_in_rect(
        &mid_hl,
        hstem_x.saturating_sub(4),
        hmy.saturating_sub(2),
        hstem_x + 4,
        hmy + 3,
        |px| px[2] > px[0].saturating_add(20),
    );
    assert!(
        hstem_blue >= 4,
        "horizontal lollipop stem must grow from BaselineX left of contour (got {hstem_blue} blue px)"
    );
}

// ============================================================================
// Increment 5 — Scenario 4: Multi-subpath hollow 1-slice donut non-collapse guard
// ============================================================================

#[test]
fn inc5_scenario4_hollow_single_slice_donut_non_collapse_guard() {
    let fonts = latin_fonts();
    let images = ImageAssets::new();

    let hollow_donut = |id: &str| {
        json!({
            "type": "box",
            "width": 280.0,
            "height": 220.0,
            "child": {
                "type": "chart",
                "id": id,
                "spec": {
                    "type": "donut",
                    "innerRadiusRatio": 0.55,
                    "slices": [{ "label": "Only", "value": 100.0, "color": "#0000ff" }],
                    "sliceLabels": "none",
                    "legendLoc": "none"
                }
            }
        })
    };

    let counterparts: [(&str, Value); 3] = [
        (
            "bar-Rect",
            json!({
                "type": "box",
                "width": 280.0,
                "height": 220.0,
                "child": {
                    "type": "chart",
                    "id": "hd",
                    "spec": {
                        "type": "timelineBars",
                        "categories": ["Only"],
                        "values": [80.0],
                        "actualColor": "#ff0000",
                        "yLim": [0.0, 100.0],
                        "gridlines": "hidden",
                        "showValues": false
                    }
                }
            }),
        ),
        (
            "pie-Circle",
            json!({
                "type": "box",
                "width": 280.0,
                "height": 220.0,
                "child": {
                    "type": "chart",
                    "id": "hd",
                    "spec": {
                        "type": "pie",
                        "slices": [{ "label": "Only", "value": 100.0, "color": "#ff0000" }],
                        "sliceLabels": "none",
                        "legendLoc": "none"
                    }
                }
            }),
        ),
        (
            "scatter-Polygon",
            json!({
                "type": "box",
                "width": 280.0,
                "height": 220.0,
                "child": {
                    "type": "chart",
                    "id": "hd",
                    "spec": {
                        "type": "scatter",
                        "series": [{
                            "name": "S",
                            "color": "#ff0000",
                            "shape": "diamond",
                            "points": [{ "x": 50.0, "y": 50.0, "label": "Only" }]
                        }],
                        "xLim": [0.0, 100.0],
                        "yLim": [0.0, 100.0],
                        "gridlines": "none"
                    }
                }
            }),
        ),
    ];

    for (label, page_a_root) in counterparts {
        let doc = two_page_doc(280.0, 220.0, page_a_root, hollow_donut("hd"));
        let comp = compile(&doc.to_string(), &fonts, &images).unwrap();
        assert!(!comp.has_errors(), "{label}: {:?}", comp.diagnostics());

        // Compute exact interpolated centroid where the 1-slice hollow donut ring sits at p=0.5!
        let ra = match label {
            "bar-Rect" => {
                find_chart_target_rect(&comp, 0, "hd", &ChartTarget::Bar { category_index: 0 })
            }
            "pie-Circle" => {
                find_chart_target_rect(&comp, 0, "hd", &ChartTarget::Slice { slice_index: 0 })
            }
            _ => {
                // Use the exact Polygon bbox from scene_a (target rect includes point label).
                let n0 = *comp.doc().pages[0].node_by_element_id.get("hd").unwrap();
                let lo0 = comp.layout().node(n0).unwrap();
                let LaidOutNodeKind::Chart(sc0) = &lo0.kind else {
                    panic!("expected chart");
                };
                let mut poly_rect = None;
                for p in &sc0.primitives {
                    if let ChartPrimitive::ClipRect { children, .. } = p {
                        for c in children {
                            if let ChartPrimitive::Tagged {
                                tag:
                                    ChartTag::Target {
                                        target: ChartTarget::XyPoint { .. },
                                        ..
                                    },
                                children: leaves,
                            } = c
                                && let Some(ChartPrimitive::Polygon { points, .. }) = leaves.first()
                            {
                                let mut min_x = f32::INFINITY;
                                let mut min_y = f32::INFINITY;
                                let mut max_x = f32::NEG_INFINITY;
                                let mut max_y = f32::NEG_INFINITY;
                                for pt in points {
                                    min_x = min_x.min(lo0.rect.x().get() + pt.x.get());
                                    min_y = min_y.min(lo0.rect.y().get() + pt.y.get());
                                    max_x = max_x.max(lo0.rect.x().get() + pt.x.get());
                                    max_y = max_y.max(lo0.rect.y().get() + pt.y.get());
                                }
                                poly_rect = Some(
                                    Rect::new(
                                        Pt::new("x", min_x).unwrap(),
                                        Pt::new("y", min_y).unwrap(),
                                        Pt::new("w", max_x - min_x).unwrap(),
                                        Pt::new("h", max_y - min_y).unwrap(),
                                    )
                                    .unwrap(),
                                );
                            }
                        }
                    }
                }
                poly_rect.expect("expected scatter diamond Polygon")
            }
        };
        let rb = find_chart_target_rect(&comp, 1, "hd", &ChartTarget::Slice { slice_index: 0 });
        let cx_a = ra.x().get() + 0.5 * ra.width().get();
        let cy_a = ra.y().get() + 0.5 * ra.height().get();
        let cx_b = rb.x().get() + 0.5 * rb.width().get();
        let cy_b = rb.y().get() + 0.5 * rb.height().get();
        let mid_cx = (0.5 * (cx_a + cx_b)).round() as u32;
        let mid_cy = (0.5 * (cy_a + cy_b)).round() as u32;
        let ring_r = 0.39 * rb.width().get(); // mid-ring radius between 0.55*R and 1.0*R (0.775 * R)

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
                    from_state: None,
                    to_state: None,
                },
            )
            .unwrap();
        assert_all_opaque(&mid);

        // At the exact center of the hollow ring:
        // - If 2-subpath guard works (centroid crossfade), donut contributes 0 alpha here, so the
        //   center pixel is 50% red over white (~[255, 128, 128, 255]): R > 235, G >= 115, B >= 115!
        // - If outer-contour collapse had occurred, center would be solid purple [128, 0, 128, 255]!
        let center_px = pixel_at(&mid, mid_cx, mid_cy);
        assert!(
            center_px[0] > 230 && center_px[1] >= 115 && center_px[2] >= 115,
            "{label} <-> 1-slice hollow donut MUST preserve hollow center via crossfade fallback (got {center_px:?} at ({mid_cx},{mid_cy}))"
        );
        // Meanwhile, on the ring band at (mid_cx + ring_r, mid_cy), blue from the hollow ring MUST be present!
        let ring_x = (f64::from(mid_cx) + f64::from(ring_r)).round() as u32;
        let ring_px = pixel_at(&mid, ring_x, mid_cy);
        assert!(
            ring_px[2] > ring_px[1].saturating_add(30),
            "{label} <-> 1-slice hollow donut ring band at ({ring_x},{mid_cy}) must show blue ring ink (got {ring_px:?})"
        );
    }
}

#[test]
fn unmatched_stack_category_separators_avoid_baseline_collapse_and_midflight_ghosting() {
    let fonts = latin_fonts();
    let images = ImageAssets::new();

    // 1. stackedTimelineBars -> groupedTreemap (`columns` mode, matching vertical order):
    //    Bottom ("Low", solid red #dc2626) + Top ("High", solid blue #2563eb) with a white
    //    (`markerHaloColor: #ffffff`) StackCategory separator line between them.
    let stacked = json!({
        "type": "box",
        "width": 320.0,
        "height": 240.0,
        "child": {
            "type": "chart",
            "id": "sc",
            "spec": {
                "type": "stackedTimelineBars",
                "categories": ["G1"],
                "series": [
                    { "name": "Low", "values": [50.0], "color": "#dc2626" },
                    { "name": "High", "values": [50.0], "color": "#2563eb" }
                ],
                "yLim": [0.0, 200.0],
                "showTotals": false,
                "valueAxis": "hidden",
                "gridlines": "hidden",
                "axisSpine": "hidden",
                "zeroBaseline": "hidden",
                "legendLoc": "none"
            }
        }
    });
    let treemap = json!({
        "type": "box",
        "width": 320.0,
        "height": 240.0,
        "child": {
            "type": "chart",
            "id": "sc",
            "spec": {
                "type": "groupedTreemap",
                "tiling": "columns",
                "sort": "none",
                "groupLabels": "none",
                "tileLabels": "none",
                "groups": [
                    {
                        "label": "G1",
                        "color": "#dc2626",
                        "items": [
                            { "label": "High", "value": 50.0, "color": "#2563eb" },
                            { "label": "Low", "value": 50.0, "color": "#dc2626" }
                        ]
                    }
                ]
            }
        }
    });

    let doc = two_page_doc(320.0, 240.0, stacked.clone(), treemap);
    let comp = compile(&doc.to_string(), &fonts, &images).unwrap();
    assert!(!comp.has_errors(), "{:?}", comp.diagnostics());

    // Locate the exact resting StackCategory Stroke separator line and the bottom red bar rect.
    let n0 = *comp.doc().pages[0].node_by_element_id.get("sc").unwrap();
    let lo0 = comp.layout().node(n0).unwrap();
    let LaidOutNodeKind::Chart(sc0) = &lo0.kind else {
        panic!("expected stacked chart");
    };
    let mut sep_line: Option<(f32, f32, f32)> = None;
    let mut low_rect_a: Option<Rect> = None;
    fn scan_stacked(
        prims: &[ChartPrimitive],
        ox: f32,
        oy: f32,
        sep_line: &mut Option<(f32, f32, f32)>,
        low_rect: &mut Option<Rect>,
    ) {
        for p in prims {
            match p {
                ChartPrimitive::ClipRect { children, .. } => {
                    scan_stacked(children, ox, oy, sep_line, low_rect);
                }
                ChartPrimitive::Tagged { tag, children } => {
                    if let ChartTag::Target { target, part, .. } = tag {
                        if *target == (ChartTarget::StackCategory { category_index: 0 })
                            && *part == ChartPart::Stroke
                        {
                            for c in children {
                                if let ChartPrimitive::Line { start, end, .. } = c {
                                    *sep_line = Some((
                                        ox + start.x.get().min(end.x.get()),
                                        ox + start.x.get().max(end.x.get()),
                                        oy + start.y.get(),
                                    ));
                                }
                            }
                        } else if *target
                            == (ChartTarget::StackedSegment {
                                category_index: 0,
                                series_index: 0,
                            })
                            && *part == ChartPart::Shape
                        {
                            for c in children {
                                if let ChartPrimitive::Rect { rect, .. } = c {
                                    *low_rect = Some(
                                        Rect::new(
                                            Pt::new("x", ox + rect.x().get()).unwrap(),
                                            Pt::new("y", oy + rect.y().get()).unwrap(),
                                            rect.width(),
                                            rect.height(),
                                        )
                                        .unwrap(),
                                    );
                                }
                            }
                        }
                    }
                    scan_stacked(children, ox, oy, sep_line, low_rect);
                }
                _ => {}
            }
        }
    }
    scan_stacked(
        &sc0.primitives,
        lo0.rect.x().get(),
        lo0.rect.y().get(),
        &mut sep_line,
        &mut low_rect_a,
    );
    let (sep_x0, sep_x1, sep_y) = sep_line.expect("expected StackCategory separator line");
    let low_a = low_rect_a.expect("expected Low segment rect");
    let y_base = low_a.y().get() + low_a.height().get();
    let sample_x = ((sep_x0 + sep_x1) * 0.5).round() as u32;

    let mut sess = comp
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.0 },
        })
        .unwrap();

    // Exact endpoint parity at p=0.0 and p=1.0.
    let rest_a = sess.render_frame(&page_id("p1"), None).unwrap();
    let rest_b = sess.render_frame(&page_id("p2"), None).unwrap();
    let p0 = sess
        .render_transition(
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
        .unwrap();
    let p1 = sess
        .render_transition(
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
        .unwrap();
    assert_eq!(p0.pixels(), rest_a.pixels());
    assert_eq!(p1.pixels(), rest_b.pixels());

    // At p=0.5, the collapsed baseline midpoint y = y_base - 0.5*(y_base - sep_y) lies strictly
    // inside the solid red Low bar; there MUST be ZERO faded-white separator pixels inside Low!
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
    let collapsed_mid_y = (y_base - 0.5 * (y_base - sep_y)).round() as u32;
    for dy in -2_i32..=2_i32 {
        let y = (collapsed_mid_y as i32 + dy) as u32;
        let px = pixel_at(&mid, sample_x, y);
        assert!(
            px[0] > 205 && px[1] < 50 && px[2] < 50,
            "at p=0.5, Low red interior at ({sample_x},{y}) must stay pure red with zero collapsed separator line (got {px:?})"
        );
    }

    // At p=0.10 (inside early-exit window 0..0.14), the bottom red Low bar expands upward
    // significantly (`stacked` 50/200 bar -> `treemap` 50% full-height tile), so its moving seam
    // moves well above `sep_y`. The exiting white separator line MUST ride the moving seam rather
    // than lingering detached at the old resting `sep_y` inside the expanded red Low tile!
    let early = sess
        .render_transition(
            &page_id("p1"),
            &page_id("p2"),
            &TransitionSpec {
                kind: TransitionKind::Morph {
                    exclude: Vec::new(),
                    pairs: Vec::new(),
                },
                progress: 0.10,
                from_state: None,
                to_state: None,
            },
        )
        .unwrap();
    // Locate the High tile bottom Y on page 2 to compute the exact moving seam at p=0.07.
    let n1 = *comp.doc().pages[1].node_by_element_id.get("sc").unwrap();
    let lo1 = comp.layout().node(n1).unwrap();
    let LaidOutNodeKind::Chart(sc1) = &lo1.kind else {
        panic!("expected treemap chart");
    };
    let mut low_rect_b: Option<Rect> = None;
    fn scan_treemap_low(prims: &[ChartPrimitive], ox: f32, oy: f32, out: &mut Option<Rect>) {
        for p in prims {
            match p {
                ChartPrimitive::ClipRect { children, .. } => {
                    scan_treemap_low(children, ox, oy, out)
                }
                ChartPrimitive::Tagged { tag, children } => {
                    if let ChartTag::Target {
                        target:
                            ChartTarget::Tile {
                                group_index: Some(0),
                                item_index: 1,
                            },
                        part: ChartPart::Shape,
                        ..
                    } = tag
                    {
                        for c in children {
                            if let ChartPrimitive::Rect { rect, .. } = c {
                                *out = Some(
                                    Rect::new(
                                        Pt::new("x", ox + rect.x().get()).unwrap(),
                                        Pt::new("y", oy + rect.y().get()).unwrap(),
                                        rect.width(),
                                        rect.height(),
                                    )
                                    .unwrap(),
                                );
                            }
                        }
                    }
                    scan_treemap_low(children, ox, oy, out);
                }
                _ => {}
            }
        }
    }
    scan_treemap_low(
        &sc1.primitives,
        lo1.rect.x().get(),
        lo1.rect.y().get(),
        &mut low_rect_b,
    );
    let low_b = low_rect_b.expect("expected Low treemap tile rect");
    let moving_seam_y = sep_y + 0.10 * (low_b.y().get() - sep_y);
    assert!(
        (sep_y - moving_seam_y).abs() > 2.5,
        "expected moving seam ({moving_seam_y}) to separate clearly from resting sep_y ({sep_y})"
    );
    // Old resting `sep_y` now sits strictly inside the expanded red Low bar -> MUST stay pure red!
    let detached_px = pixel_at(&early, sample_x, sep_y.round() as u32);
    assert!(
        detached_px[0] > 205 && detached_px[1] < 50 && detached_px[2] < 50,
        "at p=0.10, old resting sep_y={} must stay pure red with zero detached separator line (got {detached_px:?}, moving_seam_y={moving_seam_y})",
        sep_y.round()
    );

    // 2. groupedBars -> stackedTimelineBars at p=0.93 (inside late-enter window 0.86..1.0):
    //    High (blue) rises from baseline onto Low (red); because High's bottom edge is still
    //    slightly below resting `sep_y`, the entering white separator MUST track High's moving
    //    bottom edge rather than cutting across the interior of the blue High bar at resting `sep_y`!
    let grouped = json!({
        "type": "box",
        "width": 320.0,
        "height": 240.0,
        "child": {
            "type": "chart",
            "id": "sc",
            "spec": {
                "type": "groupedBars",
                "categories": ["G1"],
                "series": [
                    { "name": "Low", "values": [50.0], "color": "#dc2626" },
                    { "name": "High", "values": [50.0], "color": "#2563eb" }
                ],
                "yLim": [0.0, 100.0],
                "showValues": false,
                "valueAxis": "hidden",
                "gridlines": "hidden",
                "axisSpine": "hidden",
                "zeroBaseline": "hidden",
                "legendLoc": "none"
            }
        }
    });
    let doc_gs = two_page_doc(320.0, 240.0, grouped, stacked);
    let comp_gs = compile(&doc_gs.to_string(), &fonts, &images).unwrap();
    assert!(!comp_gs.has_errors(), "{:?}", comp_gs.diagnostics());
    let n_gs1 = *comp_gs.doc().pages[1].node_by_element_id.get("sc").unwrap();
    let lo_gs1 = comp_gs.layout().node(n_gs1).unwrap();
    let LaidOutNodeKind::Chart(sc_gs1) = &lo_gs1.kind else {
        panic!("expected stacked chart");
    };
    let mut gs_sep: Option<(f32, f32, f32)> = None;
    let mut gs_low: Option<Rect> = None;
    scan_stacked(
        &sc_gs1.primitives,
        lo_gs1.rect.x().get(),
        lo_gs1.rect.y().get(),
        &mut gs_sep,
        &mut gs_low,
    );
    let (gs_x0, gs_x1, gs_sep_y) = gs_sep.expect("expected stacked separator line");
    let gs_sample_x = ((gs_x0 + gs_x1) * 0.5).round() as u32;
    let mut sess_gs = comp_gs
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.0 },
        })
        .unwrap();
    let late_gs = sess_gs
        .render_transition(
            &page_id("p1"),
            &page_id("p2"),
            &TransitionSpec {
                kind: TransitionKind::Morph {
                    exclude: Vec::new(),
                    pairs: Vec::new(),
                },
                progress: 0.93,
                from_state: None,
                to_state: None,
            },
        )
        .unwrap();
    // At p=0.93, resting `gs_sep_y` sits strictly inside the blue High bar (above High's bottom);
    // it MUST stay pure blue (#2563eb -> [37, 99, 235]) with ZERO white separator cutting through!
    let inside_blue_px = pixel_at(&late_gs, gs_sample_x, gs_sep_y.round() as u32);
    assert!(
        inside_blue_px[0] < 60 && inside_blue_px[1] < 120 && inside_blue_px[2] > 215,
        "at p=0.93, resting gs_sep_y={} inside blue High bar must stay pure blue with zero off-seam separator (got {inside_blue_px:?})",
        gs_sep_y.round()
    );
}

#[test]
fn unmatched_donut_leaders_and_callout_arrows_use_early_exit_and_late_enter() {
    let fonts = latin_fonts();
    let images = ImageAssets::new();

    // timelineBars with a bright green Callout -> donut with outside gray Leader lines & DonutCenter.
    let bars = json!({
        "type": "box",
        "width": 360.0,
        "height": 240.0,
        "child": {
            "type": "chart",
            "id": "dl",
            "spec": {
                "type": "timelineBars",
                "categories": ["Alpha", "Beta", "Gamma", "Delta"],
                "values": [40.0, 30.0, 20.0, 10.0],
                "yLim": [0.0, 60.0],
                "showValues": false,
                "valueAxis": "hidden",
                "gridlines": "hidden",
                "axisSpine": "hidden",
                "zeroBaseline": "hidden",
                "legendLoc": "none",
                "marks": [
                    {
                        "type": "callout",
                        "categoryIndex": 0,
                        "value": 40.0,
                        "text": "Peak",
                        "color": "#16a34a"
                    }
                ]
            }
        }
    });
    let donut = json!({
        "type": "box",
        "width": 360.0,
        "height": 240.0,
        "child": {
            "type": "chart",
            "id": "dl",
            "spec": {
                "type": "donut",
                "innerRadiusRatio": 0.56,
                "centerValue": "100",
                "centerLabel": "TOTAL",
                "sliceLabels": "nameAndPercent",
                "labelPlacement": "outside",
                "legendLoc": "none",
                "slices": [
                    { "label": "Alpha", "value": 40.0, "color": "#2563eb" },
                    { "label": "Beta", "value": 30.0, "color": "#dc2626" },
                    { "label": "Gamma", "value": 20.0, "color": "#16a34a" },
                    { "label": "Delta", "value": 10.0, "color": "#f59e0b" }
                ]
            }
        }
    });

    let doc = two_page_doc(360.0, 240.0, bars, donut);
    let comp = compile(&doc.to_string(), &fonts, &images).unwrap();
    assert!(!comp.has_errors(), "{:?}", comp.diagnostics());

    // Locate an exact leader endpoint segment on page 2 (`donut`) that sits in clean white margin
    // on page 1 (`bars`) and is well outside the morphing contours at p=0.5.
    let n1 = *comp.doc().pages[1].node_by_element_id.get("dl").unwrap();
    let lo1 = comp.layout().node(n1).unwrap();
    let LaidOutNodeKind::Chart(sc1) = &lo1.kind else {
        panic!("expected donut chart");
    };
    let mut leader_horiz_mid: Option<(u32, u32)> = None;
    fn find_leader_pt(prims: &[ChartPrimitive], ox: f32, oy: f32, out: &mut Option<(u32, u32)>) {
        for p in prims {
            if out.is_some() {
                return;
            }
            match p {
                ChartPrimitive::ClipRect { children, .. } => find_leader_pt(children, ox, oy, out),
                ChartPrimitive::Tagged { tag, children } => {
                    if let ChartTag::Target {
                        part: ChartPart::Leader,
                        ..
                    } = tag
                    {
                        for c in children {
                            if let ChartPrimitive::Path { commands, .. } = c
                                && commands.len() >= 3
                                && let (
                                    Some(PathCommand::LineTo(elbow)),
                                    Some(PathCommand::LineTo(tip)),
                                ) = (commands.get(1), commands.get(2))
                            {
                                let mx = (ox + 0.5 * (elbow.x.get() + tip.x.get())).round() as u32;
                                let my = (oy + 0.5 * (elbow.y.get() + tip.y.get())).round() as u32;
                                *out = Some((mx, my));
                                return;
                            }
                        }
                    }
                    find_leader_pt(children, ox, oy, out);
                }
                _ => {}
            }
        }
    }
    find_leader_pt(
        &sc1.primitives,
        lo1.rect.x().get(),
        lo1.rect.y().get(),
        &mut leader_horiz_mid,
    );
    let (lx, ly) = leader_horiz_mid.expect("expected outside donut leader elbow->tip segment");

    let mut sess = comp
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.0 },
        })
        .unwrap();

    // Confirm the leader ink genuinely exists at (lx, ly) in the resting donut (p=1.0).
    let rest_b = sess.render_frame(&page_id("p2"), None).unwrap();
    let rest_leader_ink = count_pixels_in_rect(
        &rest_b,
        lx.saturating_sub(2),
        ly.saturating_sub(2),
        lx + 3,
        ly + 3,
        |px| px[0] < 245 || px[1] < 245 || px[2] < 245,
    );
    assert!(
        rest_leader_ink > 0,
        "resting donut must paint outside leader at ({lx},{ly})"
    );

    // At p=0.5, the entering donut outside leader MUST NOT paint disembodied ink in the margin!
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
    let mid_leader_ink = count_pixels_in_rect(
        &mid,
        lx.saturating_sub(2),
        ly.saturating_sub(2),
        lx + 3,
        ly + 3,
        |px| px[0] < 245 || px[1] < 245 || px[2] < 245,
    );
    assert_eq!(
        mid_leader_ink, 0,
        "entering donut outside leader at ({lx},{ly}) must stay hidden at p=0.5 (got {mid_leader_ink} px)"
    );

    // At p=0.85 (late enter window 0.70..1.0), the leader smoothly fades in at (lx, ly).
    let late = sess
        .render_transition(
            &page_id("p1"),
            &page_id("p2"),
            &TransitionSpec {
                kind: TransitionKind::Morph {
                    exclude: Vec::new(),
                    pairs: Vec::new(),
                },
                progress: 0.85,
                from_state: None,
                to_state: None,
            },
        )
        .unwrap();
    let late_leader_ink = count_pixels_in_rect(
        &late,
        lx.saturating_sub(2),
        ly.saturating_sub(2),
        lx + 3,
        ly + 3,
        |px| px[0] < 250 || px[1] < 250 || px[2] < 250,
    );
    assert!(
        late_leader_ink > 0,
        "entering donut outside leader at ({lx},{ly}) must fade in during late window p=0.85"
    );

    // Reverse direction (donut -> bars): at p=0.15 (early exit window 0.0..0.30) leader is still
    // gently fading out, and at p=0.5 ZERO leader pixels remain!
    let rev_early = sess
        .render_transition(
            &page_id("p2"),
            &page_id("p1"),
            &TransitionSpec {
                kind: TransitionKind::Morph {
                    exclude: Vec::new(),
                    pairs: Vec::new(),
                },
                progress: 0.15,
                from_state: None,
                to_state: None,
            },
        )
        .unwrap();
    let rev_early_ink = count_pixels_in_rect(
        &rev_early,
        lx.saturating_sub(2),
        ly.saturating_sub(2),
        lx + 3,
        ly + 3,
        |px| px[0] < 250 || px[1] < 250 || px[2] < 250,
    );
    assert!(
        rev_early_ink > 0,
        "exiting donut outside leader at ({lx},{ly}) must fade out during early window p=0.15"
    );
    let rev_mid = sess
        .render_transition(
            &page_id("p2"),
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
    let rev_mid_ink = count_pixels_in_rect(
        &rev_mid,
        lx.saturating_sub(2),
        ly.saturating_sub(2),
        lx + 3,
        ly + 3,
        |px| px[0] < 245 || px[1] < 245 || px[2] < 245,
    );
    assert_eq!(
        rev_mid_ink, 0,
        "exiting donut outside leader at ({lx},{ly}) must be gone by p=0.5 (got {rev_mid_ink} px)"
    );

    // Outgoing Callout card/leader on page 1 must also exit cleanly by p=0.5!
    let callout_rect = find_chart_target_rect(&comp, 0, "dl", &ChartTarget::Mark { mark_index: 0 });
    let cx = (callout_rect.x().get() + 0.5 * callout_rect.width().get()).round() as u32;
    let cy = (callout_rect.y().get() + 0.5 * callout_rect.height().get()).round() as u32;
    let rest_a = sess.render_frame(&page_id("p1"), None).unwrap();
    let rest_callout_green = count_pixels_in_rect(
        &rest_a,
        cx.saturating_sub(8),
        cy.saturating_sub(8),
        cx + 9,
        cy + 9,
        |px| px[1] > px[0].saturating_add(20) && px[1] > px[2].saturating_add(20),
    );
    assert!(
        rest_callout_green > 0,
        "resting page 1 must paint green callout near ({cx},{cy})"
    );
    let mid_callout_green = count_pixels_in_rect(
        &mid,
        cx.saturating_sub(8),
        cy.saturating_sub(8),
        cx + 9,
        cy + 9,
        |px| px[1] > px[0].saturating_add(20) && px[1] > px[2].saturating_add(20),
    );
    assert_eq!(
        mid_callout_green, 0,
        "exiting green callout near ({cx},{cy}) must finish exiting before p=0.5 (got {mid_callout_green} green px)"
    );
}

#[test]
fn morph_pair_overrides_scenario_4_cross_id_chart_morph() {
    use crate::compiler::emit::frame::validate_morph_overrides;
    use crate::compiler::emit::raster::morph::MorphPairOrigin;

    let fonts = latin_fonts();
    let images = ImageAssets::new();
    let make_chart = |id: &str, v0: f64, v1: f64, color: &str| {
        json!({
            "type": "box",
            "width": 260.0,
            "height": 180.0,
            "child": {
                "type": "chart",
                "id": id,
                "spec": {
                    "type": "timelineBars",
                    "categories": ["Q1", "Q2"],
                    "values": [v0, v1],
                    "actualColor": color,
                    "yLim": [0.0, 100.0],
                    "showValues": false
                }
            }
        })
    };

    // Document A: distinct chart IDs (`rev-2024` -> `rev-2030`) paired explicitly.
    let spec_cross = json!({
        "defaultPageSize": { "width": 280.0, "height": 200.0 },
        "themes": chart_themes(),
        "defaultTheme": "light",
        "pages": [
            { "type": "page", "id": "p1", "fill": { "type": "solid", "color": "#ffffff" }, "root": make_chart("rev-2024", 20.0, 40.0, "#dc2626") },
            { "type": "page", "id": "p2", "fill": { "type": "solid", "color": "#ffffff" }, "root": make_chart("rev-2030", 80.0, 90.0, "#2563eb") }
        ]
    });
    // Document B: identical chart ID (`rev`) for byte-exact semantic chart morph reference.
    let spec_same = json!({
        "defaultPageSize": { "width": 280.0, "height": 200.0 },
        "themes": chart_themes(),
        "defaultTheme": "light",
        "pages": [
            { "type": "page", "id": "p1", "fill": { "type": "solid", "color": "#ffffff" }, "root": make_chart("rev", 20.0, 40.0, "#dc2626") },
            { "type": "page", "id": "p2", "fill": { "type": "solid", "color": "#ffffff" }, "root": make_chart("rev", 80.0, 90.0, "#2563eb") }
        ]
    });

    let comp_cross = compile(&spec_cross.to_string(), &fonts, &images).unwrap();
    assert!(!comp_cross.has_errors(), "{:?}", comp_cross.diagnostics());
    let comp_same = compile(&spec_same.to_string(), &fonts, &images).unwrap();
    assert!(!comp_same.has_errors(), "{:?}", comp_same.diagnostics());

    let doc = comp_cross.doc();
    let layout = comp_cross.layout();
    let ov = validate_morph_overrides(
        doc,
        0,
        1,
        &[],
        &[MorphPair {
            from: "rev-2024".to_owned(),
            to: "rev-2030".to_owned(),
        }],
    )
    .unwrap();
    let topo = MorphTopology::build(doc, 0, 1, &ov);
    assert_eq!(topo.pairs.len(), 1);
    assert_eq!(topo.pairs[0].origin, MorphPairOrigin::ExplicitPair);
    let resolved = resolve_morph_frame_for_test(doc, layout, &topo, 0, 1, None, None).unwrap();
    let to_chart = doc.pages[1].node_by_element_id["rev-2030"];
    assert_eq!(
        resolved.actors_by_to_node[&to_chart].mode,
        MorphActorMode::Chart
    );

    let opts = RasterOptions {
        size: RasterSize::Scale { scale: 1.0 },
    };
    let mut sess_cross = comp_cross.raster_session(&opts).unwrap();
    let mut sess_same = comp_same.raster_session(&opts).unwrap();

    let mid_cross = sess_cross
        .render_transition(
            &page_id("p1"),
            &page_id("p2"),
            &TransitionSpec {
                kind: TransitionKind::Morph {
                    exclude: Vec::new(),
                    pairs: vec![MorphPair {
                        from: "rev-2024".to_owned(),
                        to: "rev-2030".to_owned(),
                    }],
                },
                progress: 0.5,
                from_state: None,
                to_state: None,
            },
        )
        .unwrap();
    let mid_same = sess_same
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
    assert_eq!(
        mid_cross.pixels(),
        mid_same.pixels(),
        "cross-ID paired chart morph must render byte-identically to same-ID semantic chart morph"
    );
}

// ============================================================================
// Spec 7 (`morph-chart-numeric-ticking`) — Scenarios 1–8
// ============================================================================

fn morph_only_spec(progress: f32) -> TransitionSpec {
    TransitionSpec {
        kind: TransitionKind::Morph {
            exclude: Vec::new(),
            pairs: Vec::new(),
        },
        progress,
        from_state: None,
        to_state: None,
    }
}

fn find_chart_part_rects(
    compiled: &crate::CompiledDocument,
    page_idx: usize,
    chart_id: &str,
    want_target: &ChartTarget,
    want_part: ChartPart,
) -> Vec<[f32; 4]> {
    fn walk(
        prims: &[ChartPrimitive],
        ox: f32,
        oy: f32,
        want_target: &ChartTarget,
        want_part: ChartPart,
        out: &mut Vec<[f32; 4]>,
    ) {
        for prim in prims {
            match prim {
                ChartPrimitive::ClipRect { children, .. } => {
                    walk(children, ox, oy, want_target, want_part, out);
                }
                ChartPrimitive::Tagged { tag, children } => {
                    if let ChartTag::Target { target, part, .. } = tag
                        && target == want_target
                        && *part == want_part
                    {
                        for leaf in children {
                            if let ChartPrimitive::Rect { rect, .. } = leaf {
                                let x0 = ox + rect.x().get();
                                let y0 = oy + rect.y().get();
                                out.push([
                                    x0,
                                    y0,
                                    x0 + rect.width().get(),
                                    y0 + rect.height().get(),
                                ]);
                            }
                        }
                    } else {
                        walk(children, ox, oy, want_target, want_part, out);
                    }
                }
                ChartPrimitive::Rect { .. }
                | ChartPrimitive::Line { .. }
                | ChartPrimitive::Path { .. }
                | ChartPrimitive::Polygon { .. }
                | ChartPrimitive::Circle { .. }
                | ChartPrimitive::Text(_) => {}
            }
        }
    }

    let node_id = compiled.doc().pages[page_idx].node_by_element_id[chart_id];
    let laid = compiled.layout().node(node_id).unwrap();
    let LaidOutNodeKind::Chart(scene) = &laid.kind else {
        panic!("expected LaidOutNodeKind::Chart for {chart_id}");
    };
    let mut out = Vec::new();
    walk(
        &scene.primitives,
        laid.rect.x().get(),
        laid.rect.y().get(),
        want_target,
        want_part,
        &mut out,
    );
    out
}

fn find_chart_label_texts(
    compiled: &crate::CompiledDocument,
    page_idx: usize,
    chart_id: &str,
    want_target: &ChartTarget,
) -> Vec<(String, f32, f32, f32, crate::charts::ChartTextAnchor)> {
    fn walk(
        prims: &[ChartPrimitive],
        ox: f32,
        oy: f32,
        want_target: &ChartTarget,
        out: &mut Vec<(String, f32, f32, f32, crate::charts::ChartTextAnchor)>,
    ) {
        for prim in prims {
            match prim {
                ChartPrimitive::ClipRect { children, .. } => {
                    walk(children, ox, oy, want_target, out);
                }
                ChartPrimitive::Tagged { tag, children } => {
                    if let ChartTag::Target {
                        target,
                        part: ChartPart::Label,
                        ..
                    } = tag
                        && target == want_target
                    {
                        for leaf in children {
                            if let ChartPrimitive::Text(t) = leaf {
                                out.push((
                                    t.content.clone(),
                                    ox + t.position.x.get(),
                                    oy + t.position.y.get(),
                                    t.size.get(),
                                    t.anchor,
                                ));
                            }
                        }
                    } else {
                        walk(children, ox, oy, want_target, out);
                    }
                }
                ChartPrimitive::Rect { .. }
                | ChartPrimitive::Line { .. }
                | ChartPrimitive::Path { .. }
                | ChartPrimitive::Polygon { .. }
                | ChartPrimitive::Circle { .. }
                | ChartPrimitive::Text(_) => {}
            }
        }
    }

    let node_id = compiled.doc().pages[page_idx].node_by_element_id[chart_id];
    let laid = compiled.layout().node(node_id).unwrap();
    let LaidOutNodeKind::Chart(scene) = &laid.kind else {
        panic!("expected LaidOutNodeKind::Chart for {chart_id}");
    };
    let mut out = Vec::new();
    walk(
        &scene.primitives,
        laid.rect.x().get(),
        laid.rect.y().get(),
        want_target,
        &mut out,
    );
    out
}

fn find_chart_label_weights(
    compiled: &crate::CompiledDocument,
    page_idx: usize,
    chart_id: &str,
    want_target: &ChartTarget,
) -> Vec<u16> {
    fn walk(prims: &[ChartPrimitive], want_target: &ChartTarget, out: &mut Vec<u16>) {
        for prim in prims {
            match prim {
                ChartPrimitive::ClipRect { children, .. } => walk(children, want_target, out),
                ChartPrimitive::Tagged { tag, children } => {
                    if let ChartTag::Target {
                        target,
                        part: ChartPart::Label,
                        ..
                    } = tag
                        && target == want_target
                    {
                        for leaf in children {
                            if let ChartPrimitive::Text(t) = leaf {
                                out.push(t.weight);
                            }
                        }
                    } else {
                        walk(children, want_target, out);
                    }
                }
                ChartPrimitive::Rect { .. }
                | ChartPrimitive::Line { .. }
                | ChartPrimitive::Path { .. }
                | ChartPrimitive::Polygon { .. }
                | ChartPrimitive::Circle { .. }
                | ChartPrimitive::Text(_) => {}
            }
        }
    }

    let node_id = compiled.doc().pages[page_idx].node_by_element_id[chart_id];
    let laid = compiled.layout().node(node_id).unwrap();
    let LaidOutNodeKind::Chart(scene) = &laid.kind else {
        panic!("expected LaidOutNodeKind::Chart for {chart_id}");
    };
    let mut out = Vec::new();
    walk(&scene.primitives, want_target, &mut out);
    out
}

fn horizontal_ink_span(
    frame: &RasterFrame,
    x0: u32,
    y0: u32,
    x1: u32,
    y1: u32,
    pred: impl Fn([u8; 4]) -> bool,
) -> Option<(u32, u32)> {
    let mut min_x = u32::MAX;
    let mut max_x = 0_u32;
    let mut any = false;
    let max_xw = x1.min(frame.width());
    let max_yh = y1.min(frame.height());
    for y in y0.min(max_yh)..max_yh {
        for x in x0.min(max_xw)..max_xw {
            if pred(pixel_at(frame, x, y)) {
                min_x = min_x.min(x);
                max_x = max_x.max(x);
                any = true;
            }
        }
    }
    any.then_some((min_x, max_x))
}

fn walk_scene_numeric_invariants(scene: &ChartScene) -> usize {
    fn walk(prims: &[ChartPrimitive], in_chrome: bool, count: &mut usize) {
        for prim in prims {
            match prim {
                ChartPrimitive::Text(t) => {
                    if in_chrome {
                        assert!(
                            t.numeric.is_none(),
                            "chrome text {:?} must not carry numeric provenance",
                            t.content
                        );
                    }
                    if let Some(num) = t.numeric.as_deref() {
                        assert_eq!(
                            num.format().unwrap(),
                            t.content,
                            "Pass 3 content drift for {:?}",
                            t.content
                        );
                        *count += 1;
                    }
                }
                ChartPrimitive::ClipRect { children, .. } => walk(children, in_chrome, count),
                ChartPrimitive::Tagged { tag, children } => {
                    walk(
                        children,
                        in_chrome || matches!(tag, ChartTag::Chrome { .. }),
                        count,
                    );
                }
                ChartPrimitive::Rect { .. }
                | ChartPrimitive::Line { .. }
                | ChartPrimitive::Path { .. }
                | ChartPrimitive::Polygon { .. }
                | ChartPrimitive::Circle { .. } => {}
            }
        }
    }
    let mut count = 0;
    walk(&scene.primitives, false, &mut count);
    count
}

#[test]
fn spec7_scenario1_byte_exact_static_and_endpoint_invariance_all_18_presets() {
    let fonts = latin_fonts();
    let images = ImageAssets::new();

    let cell = |x: f64, y: f64, w: f64, h: f64, id: &str, spec: Value| {
        json!({
            "inset": { "top": y, "right": 0.0, "bottom": 0.0, "left": x },
            "node": {
                "type": "box",
                "width": w,
                "height": h,
                "child": { "type": "chart", "id": id, "spec": spec }
            }
        })
    };

    let make_pair = |idx: usize, a_specs: [(&str, Value); 3], b_specs: [(&str, Value); 3]| {
        let mk_page = |pid: String, specs: [(&str, Value); 3]| {
            json!({
                "type": "page",
                "id": pid,
                "fill": { "type": "solid", "color": "#ffffff" },
                "root": {
                    "type": "layer",
                    "children": [
                        cell(10.0, 10.0, 300.0, 165.0, specs[0].0, specs[0].1.clone()),
                        cell(320.0, 10.0, 300.0, 165.0, specs[1].0, specs[1].1.clone()),
                        cell(10.0, 185.0, 610.0, 165.0, specs[2].0, specs[2].1.clone()),
                    ]
                }
            })
        };
        (
            mk_page(format!("from-{idx}"), a_specs),
            mk_page(format!("to-{idx}"), b_specs),
        )
    };

    let pairs = [
        // Group 0: timelineBars (+lineOverlay showValues), horizontalBars, groupedBars
        make_pair(
            0,
            [
                (
                    "c1",
                    json!({
                        "type": "timelineBars",
                        "categories": ["A", "B"],
                        "values": [100.0, 140.0],
                        "yLim": [0.0, 260.0],
                        "showValues": true,
                        "marks": [{
                            "type": "lineOverlay",
                            "values": [60.0, 90.0],
                            "axis": { "type": "primary" },
                            "showValues": true
                        }]
                    }),
                ),
                (
                    "c2",
                    json!({
                        "type": "horizontalBars",
                        "categories": ["N", "S"],
                        "values": [80.0, 120.0],
                        "xLim": [0.0, 250.0],
                        "showValues": true
                    }),
                ),
                (
                    "c3",
                    json!({
                        "type": "groupedBars",
                        "categories": ["Q1", "Q2"],
                        "series": [
                            { "name": "S1", "values": [40.0, 60.0] },
                            { "name": "S2", "values": [55.0, 75.0] }
                        ],
                        "yLim": [0.0, 120.0],
                        "showValues": true
                    }),
                ),
            ],
            [
                (
                    "c1",
                    json!({
                        "type": "timelineBars",
                        "categories": ["A", "B"],
                        "values": [200.0, 180.0],
                        "yLim": [0.0, 260.0],
                        "showValues": true,
                        "marks": [{
                            "type": "lineOverlay",
                            "values": [100.0, 150.0],
                            "axis": { "type": "primary" },
                            "showValues": true
                        }]
                    }),
                ),
                (
                    "c2",
                    json!({
                        "type": "horizontalBars",
                        "categories": ["N", "S"],
                        "values": [160.0, 200.0],
                        "xLim": [0.0, 250.0],
                        "showValues": true
                    }),
                ),
                (
                    "c3",
                    json!({
                        "type": "groupedBars",
                        "categories": ["Q1", "Q2"],
                        "series": [
                            { "name": "S1", "values": [70.0, 90.0] },
                            { "name": "S2", "values": [85.0, 95.0] }
                        ],
                        "yLim": [0.0, 120.0],
                        "showValues": true
                    }),
                ),
            ],
        ),
        // Group 1: groupedHorizontalBars, stackedTimelineBars, stackedHorizontalBars
        make_pair(
            1,
            [
                (
                    "c4",
                    json!({
                        "type": "groupedHorizontalBars",
                        "categories": ["Q1", "Q2"],
                        "series": [
                            { "name": "S1", "values": [30.0, 50.0] },
                            { "name": "S2", "values": [40.0, 60.0] }
                        ],
                        "xLim": [0.0, 120.0],
                        "showValues": true
                    }),
                ),
                (
                    "c5",
                    json!({
                        "type": "stackedTimelineBars",
                        "categories": ["FY24", "FY25"],
                        "series": [
                            { "name": "Core", "values": [40.0, 50.0] },
                            { "name": "Cloud", "values": [20.0, 30.0] }
                        ],
                        "yLim": [0.0, 120.0],
                        "showTotals": true,
                        "segmentLabels": "fit",
                        "endLabels": "nameAndValue",
                        "legendLoc": "none"
                    }),
                ),
                (
                    "c6",
                    json!({
                        "type": "stackedHorizontalBars",
                        "categories": ["FY24", "FY25"],
                        "series": [
                            { "name": "Core", "values": [40.0, 50.0] },
                            { "name": "Cloud", "values": [20.0, 30.0] }
                        ],
                        "xLim": [0.0, 120.0],
                        "showTotals": true,
                        "segmentLabels": "fit",
                        "legendLoc": "none"
                    }),
                ),
            ],
            [
                (
                    "c4",
                    json!({
                        "type": "groupedHorizontalBars",
                        "categories": ["Q1", "Q2"],
                        "series": [
                            { "name": "S1", "values": [60.0, 80.0] },
                            { "name": "S2", "values": [70.0, 90.0] }
                        ],
                        "xLim": [0.0, 120.0],
                        "showValues": true
                    }),
                ),
                (
                    "c5",
                    json!({
                        "type": "stackedTimelineBars",
                        "categories": ["FY24", "FY25"],
                        "series": [
                            { "name": "Core", "values": [50.0, 60.0] },
                            { "name": "Cloud", "values": [40.0, 50.0] }
                        ],
                        "yLim": [0.0, 120.0],
                        "showTotals": true,
                        "segmentLabels": "fit",
                        "endLabels": "nameAndValue",
                        "legendLoc": "none"
                    }),
                ),
                (
                    "c6",
                    json!({
                        "type": "stackedHorizontalBars",
                        "categories": ["FY24", "FY25"],
                        "series": [
                            { "name": "Core", "values": [50.0, 60.0] },
                            { "name": "Cloud", "values": [40.0, 50.0] }
                        ],
                        "xLim": [0.0, 120.0],
                        "showTotals": true,
                        "segmentLabels": "fit",
                        "legendLoc": "none"
                    }),
                ),
            ],
        ),
        // Group 2: varianceBridge, footballField, multiScenarioLines
        make_pair(
            2,
            [
                (
                    "c7",
                    json!({
                        "type": "varianceBridge",
                        "valueFmt": "${:,.0f}M",
                        "steps": [
                            { "label": "Start", "kind": "total", "value": 100.0 },
                            { "label": "Swing", "kind": "delta", "value": -20.0 },
                            { "label": "End", "kind": "total", "value": 80.0 }
                        ]
                    }),
                ),
                (
                    "c8",
                    json!({
                        "type": "footballField",
                        "ranges": [{ "label": "DCF", "low": 20.0, "high": 60.0 }],
                        "xLim": [0.0, 100.0]
                    }),
                ),
                (
                    "c9",
                    json!({
                        "type": "multiScenarioLines",
                        "categories": ["Q1", "Q2", "Q3"],
                        "series": [{ "name": "Base", "values": [20.0, 40.0, 60.0] }],
                        "endLabels": "nameAndValue",
                        "legendLoc": "none"
                    }),
                ),
            ],
            [
                (
                    "c7",
                    json!({
                        "type": "varianceBridge",
                        "valueFmt": "${:,.0f}M",
                        "steps": [
                            { "label": "Start", "kind": "total", "value": 100.0 },
                            { "label": "Swing", "kind": "delta", "value": 40.0 },
                            { "label": "End", "kind": "total", "value": 140.0 }
                        ]
                    }),
                ),
                (
                    "c8",
                    json!({
                        "type": "footballField",
                        "ranges": [{ "label": "DCF", "low": 40.0, "high": 90.0 }],
                        "xLim": [0.0, 100.0]
                    }),
                ),
                (
                    "c9",
                    json!({
                        "type": "multiScenarioLines",
                        "categories": ["Q1", "Q2", "Q3"],
                        "series": [{ "name": "Base", "values": [30.0, 55.0, 80.0] }],
                        "endLabels": "nameAndValue",
                        "legendLoc": "none"
                    }),
                ),
            ],
        ),
        // Group 3: stackedArea, xyLines, pie
        make_pair(
            3,
            [
                (
                    "c10",
                    json!({
                        "type": "stackedArea",
                        "categories": ["Q1", "Q2", "Q3"],
                        "series": [
                            { "name": "Core", "values": [20.0, 30.0, 40.0] },
                            { "name": "AI", "values": [10.0, 15.0, 20.0] }
                        ],
                        "endLabels": "nameAndValue",
                        "legendLoc": "none"
                    }),
                ),
                (
                    "c11",
                    json!({
                        "type": "xyLines",
                        "series": [{
                            "name": "Curve",
                            "points": [{ "x": 1.0, "y": 20.0 }, { "x": 3.0, "y": 60.0 }]
                        }],
                        "endLabels": "nameAndValue",
                        "legendLoc": "none"
                    }),
                ),
                (
                    "c12",
                    json!({
                        "type": "pie",
                        "slices": [
                            { "label": "NA", "value": 40.0 },
                            { "label": "EU", "value": 60.0 }
                        ],
                        "sliceLabels": "nameAndPercent",
                        "labelPlacement": "outside",
                        "legendLoc": "none"
                    }),
                ),
            ],
            [
                (
                    "c10",
                    json!({
                        "type": "stackedArea",
                        "categories": ["Q1", "Q2", "Q3"],
                        "series": [
                            { "name": "Core", "values": [30.0, 45.0, 60.0] },
                            { "name": "AI", "values": [15.0, 25.0, 35.0] }
                        ],
                        "endLabels": "nameAndValue",
                        "legendLoc": "none"
                    }),
                ),
                (
                    "c11",
                    json!({
                        "type": "xyLines",
                        "series": [{
                            "name": "Curve",
                            "points": [{ "x": 1.0, "y": 30.0 }, { "x": 3.0, "y": 90.0 }]
                        }],
                        "endLabels": "nameAndValue",
                        "legendLoc": "none"
                    }),
                ),
                (
                    "c12",
                    json!({
                        "type": "pie",
                        "slices": [
                            { "label": "NA", "value": 70.0 },
                            { "label": "EU", "value": 30.0 }
                        ],
                        "sliceLabels": "nameAndPercent",
                        "labelPlacement": "outside",
                        "legendLoc": "none"
                    }),
                ),
            ],
        ),
        // Group 4: donut, treemap, groupedTreemap
        make_pair(
            4,
            [
                (
                    "c13",
                    json!({
                        "type": "donut",
                        "centerValue": "$100M",
                        "slices": [
                            { "label": "Core", "value": 40.0 },
                            { "label": "Cloud", "value": 60.0 }
                        ],
                        "sliceLabels": "nameAndPercent",
                        "labelPlacement": "outside",
                        "legendLoc": "none"
                    }),
                ),
                (
                    "c14",
                    json!({
                        "type": "treemap",
                        "valueFmt": "${:,.0f}M",
                        "tileLabels": "nameValueAndPercent",
                        "items": [
                            { "label": "Alpha", "value": 100.0 },
                            { "label": "Beta", "value": 300.0 }
                        ]
                    }),
                ),
                (
                    "c15",
                    json!({
                        "type": "groupedTreemap",
                        "tiling": "columns",
                        "valueFmt": "${:,.0f}M",
                        "tileLabels": "nameValueAndPercent",
                        "groupLabels": "nameAndValue",
                        "showGroupTotals": true,
                        "groups": [
                            { "label": "G1", "items": [{ "label": "A", "value": 80.0 }, { "label": "B", "value": 40.0 }] },
                            { "label": "G2", "items": [{ "label": "C", "value": 100.0 }] }
                        ]
                    }),
                ),
            ],
            [
                (
                    "c13",
                    json!({
                        "type": "donut",
                        "centerValue": "$200M",
                        "slices": [
                            { "label": "Core", "value": 70.0 },
                            { "label": "Cloud", "value": 30.0 }
                        ],
                        "sliceLabels": "nameAndPercent",
                        "labelPlacement": "outside",
                        "legendLoc": "none"
                    }),
                ),
                (
                    "c14",
                    json!({
                        "type": "treemap",
                        "valueFmt": "${:,.0f}M",
                        "tileLabels": "nameValueAndPercent",
                        "items": [
                            { "label": "Alpha", "value": 200.0 },
                            { "label": "Beta", "value": 200.0 }
                        ]
                    }),
                ),
                (
                    "c15",
                    json!({
                        "type": "groupedTreemap",
                        "tiling": "columns",
                        "valueFmt": "${:,.0f}M",
                        "tileLabels": "nameValueAndPercent",
                        "groupLabels": "nameAndValue",
                        "showGroupTotals": true,
                        "groups": [
                            { "label": "G1", "items": [{ "label": "A", "value": 120.0 }, { "label": "B", "value": 60.0 }] },
                            { "label": "G2", "items": [{ "label": "C", "value": 140.0 }] }
                        ]
                    }),
                ),
            ],
        ),
        // Group 5: sankey, scatter, bubble
        make_pair(
            5,
            [
                (
                    "c16",
                    json!({
                        "type": "sankey",
                        "valueFmt": "${:,.0f}M",
                        "nodeLabels": "nameValueAndPercent",
                        "stages": [
                            { "nodes": [{ "id": "rev", "label": "Rev" }] },
                            { "nodes": [{ "id": "a", "label": "A" }, { "id": "b", "label": "B" }] }
                        ],
                        "links": [
                            { "source": "rev", "target": "a", "value": 100.0 },
                            { "source": "rev", "target": "b", "value": 300.0 }
                        ]
                    }),
                ),
                (
                    "c17",
                    json!({
                        "type": "scatter",
                        "series": [{
                            "name": "Pts",
                            "points": [{ "x": 10.0, "y": 20.0, "label": "P1" }]
                        }]
                    }),
                ),
                (
                    "c18",
                    json!({
                        "type": "bubble",
                        "series": [{
                            "name": "Bubbles",
                            "points": [{ "x": 10.0, "y": 20.0, "size": 30.0, "label": "B1" }]
                        }]
                    }),
                ),
            ],
            [
                (
                    "c16",
                    json!({
                        "type": "sankey",
                        "valueFmt": "${:,.0f}M",
                        "nodeLabels": "nameValueAndPercent",
                        "stages": [
                            { "nodes": [{ "id": "rev", "label": "Rev" }] },
                            { "nodes": [{ "id": "a", "label": "A" }, { "id": "b", "label": "B" }] }
                        ],
                        "links": [
                            { "source": "rev", "target": "a", "value": 200.0 },
                            { "source": "rev", "target": "b", "value": 200.0 }
                        ]
                    }),
                ),
                (
                    "c17",
                    json!({
                        "type": "scatter",
                        "series": [{
                            "name": "Pts",
                            "points": [{ "x": 40.0, "y": 70.0, "label": "P1" }]
                        }]
                    }),
                ),
                (
                    "c18",
                    json!({
                        "type": "bubble",
                        "series": [{
                            "name": "Bubbles",
                            "points": [{ "x": 40.0, "y": 70.0, "size": 60.0, "label": "B1" }]
                        }]
                    }),
                ),
            ],
        ),
    ];

    let mut pages = Vec::new();
    for (a, b) in pairs {
        pages.push(a);
        pages.push(b);
    }
    let doc_json = json!({
        "defaultPageSize": { "width": 630.0, "height": 360.0 },
        "themes": chart_themes(),
        "defaultTheme": "light",
        "pages": pages
    });

    let compiled = compile(&doc_json.to_string(), &fonts, &images).unwrap();
    assert!(!compiled.has_errors(), "{:?}", compiled.diagnostics());

    // Zero Pass 3 content drift on every chart across all 12 pages.
    let mut total_numeric = 0_usize;
    for node in compiled.doc().nodes() {
        let laid = compiled.layout().node(node.id).unwrap();
        if let LaidOutNodeKind::Chart(scene) = &laid.kind {
            total_numeric += walk_scene_numeric_invariants(scene);
        }
    }
    assert!(
        total_numeric >= 60,
        "expected >=60 numeric chart texts across all 18 presets, got {total_numeric}"
    );

    // Deterministic static emitters.
    assert_eq!(compiled.emit_pdf().unwrap(), compiled.emit_pdf().unwrap());
    let dbg_opts = crate::DebugPdfOptions::default();
    assert_eq!(
        compiled.emit_debug_pdf(&dbg_opts).unwrap(),
        compiled.emit_debug_pdf(&dbg_opts).unwrap()
    );
    #[cfg(feature = "pptx")]
    {
        let pptx_opts = crate::PptxOptions::default();
        assert_eq!(
            compiled.emit_pptx(&pptx_opts).unwrap(),
            compiled.emit_pptx(&pptx_opts).unwrap()
        );
    }

    let opts = RasterOptions {
        size: RasterSize::Scale { scale: 1.0 },
    };
    let mut sess = compiled.raster_session(&opts).unwrap();
    for idx in 0..6 {
        let fa = page_id(&format!("from-{idx}"));
        let fb = page_id(&format!("to-{idx}"));
        let rest_a = sess.render_frame(&fa, None).unwrap();
        let rest_b = sess.render_frame(&fb, None).unwrap();
        let png_a = compiled.emit_png(&fa, &opts).unwrap();
        assert_eq!(png_a, sess.render_png(&fa, None).unwrap());

        let trans_0 = sess
            .render_transition(&fa, &fb, &morph_only_spec(0.0))
            .unwrap();
        let trans_1 = sess
            .render_transition(&fa, &fb, &morph_only_spec(1.0))
            .unwrap();
        assert_eq!(
            trans_0.pixels(),
            rest_a.pixels(),
            "group {idx}: progress=0.0 must match render_frame(from) bit-for-bit"
        );
        assert_eq!(
            trans_1.pixels(),
            rest_b.pixels(),
            "group {idx}: progress=1.0 must match render_frame(to) bit-for-bit"
        );
    }
    assert_eq!(
        sess.tick_cache_stats(),
        (false, 0),
        "endpoint-only renders must not initialize tick_shaper or tick_texts"
    );
}

#[test]
fn spec7_scenario2_midpoint_live_vector_numeric_ticking_100_to_200() {
    let fonts = latin_fonts();
    let images = ImageAssets::new();

    let bar_page = |val: f64, override_label: Option<&str>| {
        let mut spec = json!({
            "type": "timelineBars",
            "categories": ["A"],
            "values": [val],
            "yLim": [0.0, 250.0],
            "showValues": true,
            "gridlines": "hidden",
            "legendLoc": "none"
        });
        if let Some(ov) = override_label {
            spec.as_object_mut()
                .unwrap()
                .insert("valueLabels".to_owned(), json!([ov]));
        }
        json!({
            "type": "box",
            "width": 320.0,
            "height": 220.0,
            "child": { "type": "chart", "id": "tb", "spec": spec }
        })
    };

    let doc_morph = two_page_doc(320.0, 220.0, bar_page(100.0, None), bar_page(200.0, None));
    let doc_ref150 = two_page_doc(320.0, 220.0, bar_page(150.0, None), bar_page(150.0, None));
    let doc_xfade = two_page_doc(
        320.0,
        220.0,
        bar_page(100.0, Some("100")),
        bar_page(200.0, Some("200")),
    );

    let comp_morph = compile(&doc_morph.to_string(), &fonts, &images).unwrap();
    let comp_ref = compile(&doc_ref150.to_string(), &fonts, &images).unwrap();
    let comp_xfade = compile(&doc_xfade.to_string(), &fonts, &images).unwrap();
    let opts = RasterOptions {
        size: RasterSize::Scale { scale: 2.0 },
    };

    let mut sess_morph = comp_morph.raster_session(&opts).unwrap();
    let mut sess_ref = comp_ref.raster_session(&opts).unwrap();
    let mut sess_xfade = comp_xfade.raster_session(&opts).unwrap();

    let mid_live = sess_morph
        .render_transition(&page_id("p1"), &page_id("p2"), &morph_only_spec(0.5))
        .unwrap();
    assert_all_opaque(&mid_live);
    assert_eq!(sess_morph.tick_cache_stats(), (true, 1));

    // Reference `150 -> 150` morph at p = 0.5 uses the exact same snap_baseline_y = false path.
    let mid_ref = sess_ref
        .render_transition(&page_id("p1"), &page_id("p2"), &morph_only_spec(0.5))
        .unwrap();
    let mid_xfade = sess_xfade
        .render_transition(&page_id("p1"), &page_id("p2"), &morph_only_spec(0.5))
        .unwrap();
    assert_eq!(sess_xfade.tick_cache_stats(), (false, 0));

    let labels =
        find_chart_label_texts(&comp_ref, 0, "tb", &ChartTarget::Bar { category_index: 0 });
    assert_eq!(labels.len(), 1);
    assert_eq!(labels[0].0, "150");
    let (_, lx, ly, sz, _) = labels[0];
    let x0 = ((lx - 24.0).max(0.0) * 2.0).floor() as u32;
    let y0 = ((ly - sz * 1.6).max(0.0) * 2.0).floor() as u32;
    let x1 = ((lx + 24.0) * 2.0).ceil() as u32;
    let y1 = ((ly + sz * 0.8) * 2.0).ceil() as u32;

    let (max_d_ref, rx, ry, pa, pb) = max_channel_diff_in_rect(&mid_live, &mid_ref, x0, y0, x1, y1);
    assert!(
        max_d_ref <= 1,
        "live midpoint '150' label region must match reference 150 chart (max_d={max_d_ref} at ({rx},{ry}): {pa:?} vs {pb:?})"
    );

    // Must have crisp full-opacity dark ink (not faded 50% grey cross-fade) and differ strongly from xfade.
    let dark_px = count_pixels_in_rect(&mid_live, x0, y0, x1, y1, |px| {
        px[0] < 45 && px[1] < 45 && px[2] < 45
    });
    assert!(
        dark_px >= 20,
        "expected crisp dark vector ink for '150', got {dark_px} px"
    );
    let (max_d_xfade, _, _, _, _) = max_channel_diff_in_rect(&mid_live, &mid_xfade, x0, y0, x1, y1);
    assert!(
        max_d_xfade >= 80,
        "live ticking '150' must visibly differ from 50% cross-faded '100'/'200' (max_d={max_d_xfade})"
    );
}

#[test]
fn spec7_scenario3_variance_bridge_sign_crossing_and_total_delta_fallback() {
    let fonts = latin_fonts();
    let images = ImageAssets::new();

    let bridge_page = |fmt: &str,
                       swing: f64,
                       swing_ov: Option<&str>,
                       switch_kind: &str,
                       switch_ov: Option<&str>| {
        let mut swing_step = json!({ "label": "Swing", "kind": "delta", "value": swing });
        if let Some(ov) = swing_ov {
            swing_step
                .as_object_mut()
                .unwrap()
                .insert("valueLabel".to_owned(), json!(ov));
        }
        let mut switch_step = json!({ "label": "Switch", "kind": switch_kind, "value": 40.0 });
        if let Some(ov) = switch_ov {
            switch_step
                .as_object_mut()
                .unwrap()
                .insert("valueLabel".to_owned(), json!(ov));
        }
        json!({
            "type": "box",
            "width": 420.0,
            "height": 220.0,
            "child": {
                "type": "chart",
                "id": "vb",
                "spec": {
                    "type": "varianceBridge",
                    "valueFmt": fmt,
                    "yLim": [-20.0, 200.0],
                    "gridlines": "hidden",
                    "steps": [
                        { "label": "Start", "kind": "total", "value": 100.0 },
                        swing_step,
                        switch_step,
                        { "label": "End", "kind": "total", "value": 100.0 + swing }
                    ]
                }
            }
        })
    };

    // 1. Standard `"${:,.0f}M"` crossing `-40 -> +60` + `Switch` changing `total <-> delta`.
    let doc_std = two_page_doc(
        420.0,
        220.0,
        bridge_page("${:,.0f}M", -40.0, None, "total", None),
        bridge_page("${:,.0f}M", 60.0, None, "delta", None),
    );
    let comp_std = compile(&doc_std.to_string(), &fonts, &images).unwrap();
    assert!(!comp_std.has_errors(), "{:?}", comp_std.diagnostics());
    let opts = RasterOptions {
        size: RasterSize::Scale { scale: 1.0 },
    };
    let mut sess = comp_std.raster_session(&opts).unwrap();

    // Reference docs with identical geometry/bars/connectors where `Swing` has static authored
    // text `"$0M"` or `"+$10M"` (gliding along the exact same interpolated trajectory).
    let comp_ref_zero = compile(
        &two_page_doc(
            420.0,
            220.0,
            bridge_page("${:,.0f}M", -40.0, Some("$0M"), "total", None),
            bridge_page("${:,.0f}M", 60.0, Some("$0M"), "delta", None),
        )
        .to_string(),
        &fonts,
        &images,
    )
    .unwrap();
    let comp_ref_p10 = compile(
        &two_page_doc(
            420.0,
            220.0,
            bridge_page("${:,.0f}M", -40.0, Some("+$10M"), "total", None),
            bridge_page("${:,.0f}M", 60.0, Some("+$10M"), "delta", None),
        )
        .to_string(),
        &fonts,
        &images,
    )
    .unwrap();
    let comp_ref_sw_xfade = compile(
        &two_page_doc(
            420.0,
            220.0,
            bridge_page("${:,.0f}M", -40.0, None, "total", Some("$40M")),
            bridge_page("${:,.0f}M", 60.0, None, "delta", Some("+$40M")),
        )
        .to_string(),
        &fonts,
        &images,
    )
    .unwrap();

    let mut sess_zero = comp_ref_zero.raster_session(&opts).unwrap();
    let mut sess_p10 = comp_ref_p10.raster_session(&opts).unwrap();
    let mut sess_sw_xfade = comp_ref_sw_xfade.raster_session(&opts).unwrap();

    let swing_target = ChartTarget::BridgeStep { step_index: 1 };
    let a_lbl = find_chart_label_texts(&comp_std, 0, "vb", &swing_target);
    let b_lbl = find_chart_label_texts(&comp_std, 1, "vb", &swing_target);
    assert_eq!(a_lbl[0].0, "-$40M");
    assert_eq!(b_lbl[0].0, "+$60M");
    let swing_x = a_lbl[0].1;

    // Verify p = 0.399, 0.4, 0.401 all render exact unsigned `"$0M"` (never `"-$0M"` or `"+$0M"`).
    for &p in &[0.399_f32, 0.4, 0.401] {
        let actual = sess
            .render_transition(&page_id("p1"), &page_id("p2"), &morph_only_spec(p))
            .unwrap();
        let expected = sess_zero
            .render_transition(&page_id("p1"), &page_id("p2"), &morph_only_spec(p))
            .unwrap();
        assert_all_opaque(&actual);
        let y_p = a_lbl[0].2 + (b_lbl[0].2 - a_lbl[0].2) * p;
        let (max_d, rx, ry, pa, pb) = max_channel_diff_in_rect(
            &actual,
            &expected,
            (swing_x - 32.0).max(0.0) as u32,
            (y_p - 16.0).max(0.0) as u32,
            (swing_x + 32.0) as u32,
            (y_p + 16.0) as u32,
        );
        assert!(
            max_d <= 1,
            "varianceBridge crossing delta at p={p} must match unsigned '$0M' (max_d={max_d} at ({rx},{ry}): {pa:?} vs {pb:?})"
        );
    }

    // Verify p = 0.5 renders exact `"+$10M"` AND `Total <-> Delta` (`Switch`) falls back bit-for-bit to cross-fade.
    let f_050 = sess
        .render_transition(&page_id("p1"), &page_id("p2"), &morph_only_spec(0.5))
        .unwrap();
    let exp_p10 = sess_p10
        .render_transition(&page_id("p1"), &page_id("p2"), &morph_only_spec(0.5))
        .unwrap();
    let y_050 = a_lbl[0].2 + (b_lbl[0].2 - a_lbl[0].2) * 0.5;
    let (max_d_p10, rx, ry, pa, pb) = max_channel_diff_in_rect(
        &f_050,
        &exp_p10,
        (swing_x - 32.0).max(0.0) as u32,
        (y_050 - 16.0).max(0.0) as u32,
        (swing_x + 32.0) as u32,
        (y_050 + 16.0) as u32,
    );
    assert!(
        max_d_p10 <= 1,
        "varianceBridge crossing delta at p=0.5 must match '+$10M' (max_d={max_d_p10} at ({rx},{ry}): {pa:?} vs {pb:?})"
    );
    let exp_sw_xfade = sess_sw_xfade
        .render_transition(&page_id("p1"), &page_id("p2"), &morph_only_spec(0.5))
        .unwrap();
    assert_eq!(
        f_050.pixels(),
        exp_sw_xfade.pixels(),
        "Total <-> Delta Switch step must fall back bit-for-bit to authored-override centroid cross-fade"
    );

    // 2. Accounting-parens variant `"${:(,.0f}M"` crossing `-40 -> +60`:
    //    `($40M)` -> `($20M)` at p=0.2 -> `$0M` at p=0.4 -> `+$10M` at p=0.5.
    let comp_acct = compile(
        &two_page_doc(
            420.0,
            220.0,
            bridge_page("${:(,.0f}M", -40.0, None, "total", None),
            bridge_page("${:(,.0f}M", 60.0, None, "total", None),
        )
        .to_string(),
        &fonts,
        &images,
    )
    .unwrap();
    assert!(!comp_acct.has_errors(), "{:?}", comp_acct.diagnostics());
    let mut sess_acct = comp_acct.raster_session(&opts).unwrap();
    let ac_a = find_chart_label_texts(&comp_acct, 0, "vb", &swing_target);
    let ac_b = find_chart_label_texts(&comp_acct, 1, "vb", &swing_target);
    assert_eq!(ac_a[0].0, "($40M)");
    assert_eq!(ac_b[0].0, "+$60M");
    for (p, want_str) in [(0.2_f32, "($20M)"), (0.4_f32, "$0M"), (0.5_f32, "+$10M")] {
        let comp_ref_acct = compile(
            &two_page_doc(
                420.0,
                220.0,
                bridge_page("${:(,.0f}M", -40.0, Some(want_str), "total", None),
                bridge_page("${:(,.0f}M", 60.0, Some(want_str), "total", None),
            )
            .to_string(),
            &fonts,
            &images,
        )
        .unwrap();
        let mut sess_ref_acct = comp_ref_acct.raster_session(&opts).unwrap();
        let actual = sess_acct
            .render_transition(&page_id("p1"), &page_id("p2"), &morph_only_spec(p))
            .unwrap();
        let expected = sess_ref_acct
            .render_transition(&page_id("p1"), &page_id("p2"), &morph_only_spec(p))
            .unwrap();
        let y_p = ac_a[0].2 + (ac_b[0].2 - ac_a[0].2) * p;
        let (max_d, rx, ry, pa, pb) = max_channel_diff_in_rect(
            &actual,
            &expected,
            (ac_a[0].1 - 32.0).max(0.0) as u32,
            (y_p - 16.0).max(0.0) as u32,
            (ac_a[0].1 + 32.0) as u32,
            (y_p + 16.0) as u32,
        );
        assert!(
            max_d <= 1,
            "accounting-parens delta at p={p} must match {want_str:?} (max_d={max_d} at ({rx},{ry}): {pa:?} vs {pb:?})"
        );
    }
}

#[test]
fn spec7_scenario4_decimals_none_precision_capping_in_raster() {
    let fonts = latin_fonts();
    let images = ImageAssets::new();
    let opts = RasterOptions {
        size: RasterSize::Scale { scale: 1.0 },
    };

    let make_bar = |val: f64, y_max: f64, fmt: Option<&str>| {
        let mut spec = json!({
            "type": "timelineBars",
            "categories": ["A"],
            "values": [val],
            "yLim": [0.0, y_max],
            "showValues": true,
            "gridlines": "hidden",
            "legendLoc": "none"
        });
        if let Some(f) = fmt {
            spec.as_object_mut()
                .unwrap()
                .insert("valueFmt".to_owned(), json!(f));
        }
        json!({
            "type": "box",
            "width": 320.0,
            "height": 220.0,
            "child": { "type": "chart", "id": "tb", "spec": spec }
        })
    };

    // 1. Omitted valueFmt: 10 -> 25 at p = 0.30548 (raw 14.5822) must cap at 0 decimals -> `"15"`.
    let doc_int = two_page_doc(
        320.0,
        220.0,
        make_bar(10.0, 30.0, None),
        make_bar(25.0, 30.0, None),
    );
    let ref_15 = two_page_doc(
        320.0,
        220.0,
        make_bar(15.0, 30.0, None),
        make_bar(15.0, 30.0, None),
    );
    let comp_int = compile(&doc_int.to_string(), &fonts, &images).unwrap();
    let comp_15 = compile(&ref_15.to_string(), &fonts, &images).unwrap();
    let mut sess_int = comp_int.raster_session(&opts).unwrap();
    let mut sess_15 = comp_15.raster_session(&opts).unwrap();
    let f_int = sess_int
        .render_transition(&page_id("p1"), &page_id("p2"), &morph_only_spec(0.30548))
        .unwrap();
    let f_15 = sess_15
        .render_transition(&page_id("p1"), &page_id("p2"), &morph_only_spec(0.5))
        .unwrap();
    let a_lbl = find_chart_label_texts(&comp_int, 0, "tb", &ChartTarget::Bar { category_index: 0 });
    let b_lbl = find_chart_label_texts(&comp_int, 1, "tb", &ChartTarget::Bar { category_index: 0 });
    let r_lbl = find_chart_label_texts(&comp_15, 0, "tb", &ChartTarget::Bar { category_index: 0 });
    let lx = a_lbl[0].1;
    let ly_p = a_lbl[0].2 + (b_lbl[0].2 - a_lbl[0].2) * 0.30548;
    let span_int = horizontal_ink_span(
        &f_int,
        (lx - 40.0) as u32,
        (ly_p - 12.0) as u32,
        (lx + 40.0) as u32,
        (ly_p + 10.0) as u32,
        |px| px[0] < 150 && px[1] < 150 && px[2] < 150,
    )
    .expect("expected dark ink for capped '15'");
    let span_15 = horizontal_ink_span(
        &f_15,
        (lx - 40.0) as u32,
        (r_lbl[0].2 - 12.0) as u32,
        (lx + 40.0) as u32,
        (r_lbl[0].2 + 10.0) as u32,
        |px| px[0] < 150 && px[1] < 150 && px[2] < 150,
    )
    .expect("expected dark ink for ref '15'");
    assert!(
        span_int.0.abs_diff(span_15.0) <= 1 && span_int.1.abs_diff(span_15.1) <= 1,
        "10->25 at p=0.30548 must cap to 2-digit '15' ({span_int:?} vs ref {span_15:?})"
    );

    // 2. Mixed precision: 10 -> 12.5 at p = 0.4 (exact 11.0) must strip trailing zeros -> `"11"`.
    let doc_mix = two_page_doc(
        320.0,
        220.0,
        make_bar(10.0, 20.0, None),
        make_bar(12.5, 20.0, None),
    );
    let ref_11 = two_page_doc(
        320.0,
        220.0,
        make_bar(11.0, 20.0, None),
        make_bar(11.0, 20.0, None),
    );
    let comp_mix = compile(&doc_mix.to_string(), &fonts, &images).unwrap();
    let comp_11 = compile(&ref_11.to_string(), &fonts, &images).unwrap();
    let mut sess_mix = comp_mix.raster_session(&opts).unwrap();
    let mut sess_11 = comp_11.raster_session(&opts).unwrap();
    let f_mix = sess_mix
        .render_transition(&page_id("p1"), &page_id("p2"), &morph_only_spec(0.4))
        .unwrap();
    let f_11 = sess_11
        .render_transition(&page_id("p1"), &page_id("p2"), &morph_only_spec(0.5))
        .unwrap();
    let r11_lbl =
        find_chart_label_texts(&comp_11, 0, "tb", &ChartTarget::Bar { category_index: 0 });
    let x0 = (r11_lbl[0].1 - 30.0) as u32;
    let y0 = (r11_lbl[0].2 - 12.0) as u32;
    let x1 = (r11_lbl[0].1 + 30.0) as u32;
    let y1 = (r11_lbl[0].2 + 6.0) as u32;
    let (max_d_11, _, _, _, _) = max_channel_diff_in_rect(&f_mix, &f_11, x0, y0, x1, y1);
    assert!(
        max_d_11 <= 1,
        "10->12.5 at p=0.4 must render exact '11' (not '11.0'), max_d={max_d_11}"
    );

    // 3. Percent omitted precision: `{:%}` 0.14 -> 0.29 at p = 0.30548 -> `"19%"`.
    let doc_pct = two_page_doc(
        320.0,
        220.0,
        make_bar(0.14, 0.4, Some("{:%}")),
        make_bar(0.29, 0.4, Some("{:%}")),
    );
    let ref_19 = two_page_doc(
        320.0,
        220.0,
        make_bar(0.19, 0.4, Some("{:%}")),
        make_bar(0.19, 0.4, Some("{:%}")),
    );
    let comp_pct = compile(&doc_pct.to_string(), &fonts, &images).unwrap();
    let comp_19 = compile(&ref_19.to_string(), &fonts, &images).unwrap();
    let mut sess_pct = comp_pct.raster_session(&opts).unwrap();
    let mut sess_19 = comp_19.raster_session(&opts).unwrap();
    let f_pct = sess_pct
        .render_transition(&page_id("p1"), &page_id("p2"), &morph_only_spec(0.30548))
        .unwrap();
    let f_19 = sess_19
        .render_transition(&page_id("p1"), &page_id("p2"), &morph_only_spec(0.5))
        .unwrap();
    let pa_lbl =
        find_chart_label_texts(&comp_pct, 0, "tb", &ChartTarget::Bar { category_index: 0 });
    let pb_lbl =
        find_chart_label_texts(&comp_pct, 1, "tb", &ChartTarget::Bar { category_index: 0 });
    let r19_lbl =
        find_chart_label_texts(&comp_19, 0, "tb", &ChartTarget::Bar { category_index: 0 });
    assert_eq!(r19_lbl[0].0, "19%");
    let ly_pct = pa_lbl[0].2 + (pb_lbl[0].2 - pa_lbl[0].2) * 0.30548;
    let span_pct = horizontal_ink_span(
        &f_pct,
        (pa_lbl[0].1 - 40.0) as u32,
        (ly_pct - 12.0) as u32,
        (pa_lbl[0].1 + 40.0) as u32,
        (ly_pct + 10.0) as u32,
        |px| px[0] < 150 && px[1] < 150 && px[2] < 150,
    )
    .expect("expected dark ink for '19%'");
    let span_19 = horizontal_ink_span(
        &f_19,
        (pa_lbl[0].1 - 40.0) as u32,
        (r19_lbl[0].2 - 12.0) as u32,
        (pa_lbl[0].1 + 40.0) as u32,
        (r19_lbl[0].2 + 10.0) as u32,
        |px| px[0] < 150 && px[1] < 150 && px[2] < 150,
    )
    .expect("expected dark ink for ref '19%'");
    assert!(
        span_pct.0.abs_diff(span_19.0) <= 1 && span_pct.1.abs_diff(span_19.1) <= 1,
        "{{:%}} 0.14->0.29 at p=0.30548 must cap to '19%' ({span_pct:?} vs ref {span_19:?})"
    );
}

#[test]
fn spec7_scenario5_pair_ticking_football_field_line_overlay_end_labels_polar() {
    let fonts = latin_fonts();
    let images = ImageAssets::new();
    let opts = RasterOptions {
        size: RasterSize::Scale { scale: 1.0 },
    };

    // (a1) Treemap `NameValueAndPercent`: Alpha `$100M (20%) -> $300M (60%)`, midpoint `$200M (40%)`.
    let tm_page = |a_val: f64, b_val: f64| {
        json!({
            "type": "box",
            "width": 360.0,
            "height": 220.0,
            "child": {
                "type": "chart",
                "id": "tm",
                "spec": {
                    "type": "treemap",
                    "sort": "none",
                    "valueFmt": "${:,.0f}M",
                    "tileLabels": "nameValueAndPercent",
                    "items": [
                        { "label": "Alpha", "value": a_val, "color": "#2563eb" },
                        { "label": "Beta", "value": b_val, "color": "#16a34a" }
                    ]
                }
            }
        })
    };
    let comp_tm = compile(
        &two_page_doc(360.0, 220.0, tm_page(100.0, 400.0), tm_page(300.0, 200.0)).to_string(),
        &fonts,
        &images,
    )
    .unwrap();
    let comp_tm_ref = compile(
        &two_page_doc(360.0, 220.0, tm_page(200.0, 300.0), tm_page(200.0, 300.0)).to_string(),
        &fonts,
        &images,
    )
    .unwrap();
    let mut sess_tm = comp_tm.raster_session(&opts).unwrap();
    let mut sess_tm_ref = comp_tm_ref.raster_session(&opts).unwrap();
    let tm_mid = sess_tm
        .render_transition(&page_id("p1"), &page_id("p2"), &morph_only_spec(0.5))
        .unwrap();
    let tm_ref = sess_tm_ref
        .render_transition(&page_id("p1"), &page_id("p2"), &morph_only_spec(0.5))
        .unwrap();
    assert_eq!(sess_tm.tick_cache_stats(), (true, 2));
    let alpha_labels = find_chart_label_texts(
        &comp_tm_ref,
        0,
        "tm",
        &ChartTarget::Tile {
            group_index: None,
            item_index: 0,
        },
    );
    assert_eq!(alpha_labels.len(), 2);
    assert_eq!(alpha_labels[0].0, "Alpha");
    assert_eq!(alpha_labels[1].0, "$200M (40%)");
    let (_, _, ay0, _, _) = alpha_labels[0];
    let (_, ax1, ay1, _, _) = alpha_labels[1];
    let (max_d_tm, _, _, _, _) = max_channel_diff_in_rect(
        &tm_mid,
        &tm_ref,
        (ax1 - 6.0).max(0.0) as u32,
        (ay0 - 12.0).max(0.0) as u32,
        (ax1 + 85.0) as u32,
        (ay1 + 6.0) as u32,
    );
    assert!(
        max_d_tm <= 2,
        "treemap NameValueAndPercent midpoint (static 'Alpha' + Pair '$200M (40%)') must match reference (max_d={max_d_tm})"
    );

    // (a2) Sankey `NameValueAndPercent`: live ticking on all 3 nodes.
    let sk_page = |v1: f64, v2: f64| {
        json!({
            "type": "box",
            "width": 400.0,
            "height": 220.0,
            "child": {
                "type": "chart",
                "id": "sk",
                "spec": {
                    "type": "sankey",
                    "valueFmt": "${:,.0f}M",
                    "nodeLabels": "nameValueAndPercent",
                    "stages": [
                        { "nodes": [{ "id": "rev", "label": "Rev" }] },
                        { "nodes": [{ "id": "a", "label": "A" }, { "id": "b", "label": "B" }] }
                    ],
                    "links": [
                        { "source": "rev", "target": "a", "value": v1 },
                        { "source": "rev", "target": "b", "value": v2 }
                    ]
                }
            }
        })
    };
    let comp_sk = compile(
        &two_page_doc(400.0, 220.0, sk_page(100.0, 400.0), sk_page(300.0, 200.0)).to_string(),
        &fonts,
        &images,
    )
    .unwrap();
    let mut sess_sk = comp_sk.raster_session(&opts).unwrap();
    let sk_mid = sess_sk
        .render_transition(&page_id("p1"), &page_id("p2"), &morph_only_spec(0.5))
        .unwrap();
    assert_all_opaque(&sk_mid);
    assert_eq!(sess_sk.tick_cache_stats(), (true, 2));

    // (b) FootballField `[20, 60] -> [40, 90]`: independent low (`30`) and high (`75`) ticking.
    let ff_page = |lo: f64, hi: f64| {
        json!({
            "type": "box",
            "width": 380.0,
            "height": 180.0,
            "child": {
                "type": "chart",
                "id": "ff",
                "spec": {
                    "type": "footballField",
                    "valueFmt": "${:,.0f}",
                    "xLim": [0.0, 120.0],
                    "gridlines": "hidden",
                    "ranges": [{ "label": "DCF", "low": lo, "high": hi }]
                }
            }
        })
    };
    let comp_ff = compile(
        &two_page_doc(380.0, 180.0, ff_page(20.0, 60.0), ff_page(40.0, 90.0)).to_string(),
        &fonts,
        &images,
    )
    .unwrap();
    let comp_ff_ref = compile(
        &two_page_doc(380.0, 180.0, ff_page(30.0, 75.0), ff_page(30.0, 75.0)).to_string(),
        &fonts,
        &images,
    )
    .unwrap();
    let mut sess_ff = comp_ff.raster_session(&opts).unwrap();
    let mut sess_ff_ref = comp_ff_ref.raster_session(&opts).unwrap();
    let ff_mid = sess_ff
        .render_transition(&page_id("p1"), &page_id("p2"), &morph_only_spec(0.5))
        .unwrap();
    let ff_ref = sess_ff_ref
        .render_transition(&page_id("p1"), &page_id("p2"), &morph_only_spec(0.5))
        .unwrap();
    assert_eq!(sess_ff.tick_cache_stats(), (true, 2));
    let ff_labels = find_chart_label_texts(
        &comp_ff_ref,
        0,
        "ff",
        &ChartTarget::Range { range_index: 0 },
    );
    assert_eq!(ff_labels.len(), 2);
    for (text, lx, ly, _, _) in &ff_labels {
        assert!(text == "$30" || text == "$75");
        let (max_d, _, _, _, _) = max_channel_diff_in_rect(
            &ff_mid,
            &ff_ref,
            (lx - 24.0).max(0.0) as u32,
            (ly - 12.0).max(0.0) as u32,
            (lx + 24.0) as u32,
            (ly + 8.0) as u32,
        );
        assert!(
            max_d <= 2,
            "footballField endpoint {text:?} must tick independently to match reference (max_d={max_d})"
        );
    }

    // (c) `lineOverlay` `showValues: true`: live midpoint ticking.
    let lo_page = |v0: f64, v1: f64| {
        json!({
            "type": "box",
            "width": 340.0,
            "height": 220.0,
            "child": {
                "type": "chart",
                "id": "lo",
                "spec": {
                    "type": "timelineBars",
                    "categories": ["Q1", "Q2"],
                    "values": [20.0, 20.0],
                    "yLim": [0.0, 140.0],
                    "showValues": false,
                    "gridlines": "hidden",
                    "marks": [{
                        "type": "lineOverlay",
                        "values": [v0, v1],
                        "axis": { "type": "primary" },
                        "showValues": true
                    }]
                }
            }
        })
    };
    let comp_lo = compile(
        &two_page_doc(340.0, 220.0, lo_page(40.0, 80.0), lo_page(80.0, 120.0)).to_string(),
        &fonts,
        &images,
    )
    .unwrap();
    let comp_lo_ref = compile(
        &two_page_doc(340.0, 220.0, lo_page(60.0, 100.0), lo_page(60.0, 100.0)).to_string(),
        &fonts,
        &images,
    )
    .unwrap();
    let mut sess_lo = comp_lo.raster_session(&opts).unwrap();
    let mut sess_lo_ref = comp_lo_ref.raster_session(&opts).unwrap();
    let lo_mid = sess_lo
        .render_transition(&page_id("p1"), &page_id("p2"), &morph_only_spec(0.5))
        .unwrap();
    let lo_ref = sess_lo_ref
        .render_transition(&page_id("p1"), &page_id("p2"), &morph_only_spec(0.5))
        .unwrap();
    assert_eq!(sess_lo.tick_cache_stats(), (true, 2));
    let lo_labels =
        find_chart_label_texts(&comp_lo_ref, 0, "lo", &ChartTarget::Mark { mark_index: 0 });
    assert_eq!(lo_labels.len(), 2);
    for (text, lx, ly, _, _) in &lo_labels {
        let (max_d, _, _, _, _) = max_channel_diff_in_rect(
            &lo_mid,
            &lo_ref,
            (lx - 18.0).max(0.0) as u32,
            (ly - 12.0).max(0.0) as u32,
            (lx + 18.0) as u32,
            (ly + 6.0) as u32,
        );
        assert!(
            max_d <= 2,
            "lineOverlay showValues label {text:?} must tick live to match reference (max_d={max_d})"
        );
    }

    // (d) `multiScenarioLines`, `stackedArea`, `xyLines` `endLabels: "nameAndValue"`.
    for (kind, spec_a, spec_b) in [
        (
            "multiScenarioLines",
            json!({
                "type": "multiScenarioLines",
                "categories": ["Q1", "Q2", "Q3"],
                "series": [{ "name": "Base", "values": [20.0, 40.0, 60.0] }],
                "yLim": [0.0, 120.0],
                "endLabels": "nameAndValue",
                "legendLoc": "none"
            }),
            json!({
                "type": "multiScenarioLines",
                "categories": ["Q1", "Q2", "Q3"],
                "series": [{ "name": "Base", "values": [30.0, 60.0, 100.0] }],
                "yLim": [0.0, 120.0],
                "endLabels": "nameAndValue",
                "legendLoc": "none"
            }),
        ),
        (
            "stackedArea",
            json!({
                "type": "stackedArea",
                "categories": ["Q1", "Q2", "Q3"],
                "series": [
                    { "name": "Core", "values": [20.0, 30.0, 40.0] },
                    { "name": "AI", "values": [10.0, 15.0, 20.0] }
                ],
                "yLim": [0.0, 120.0],
                "endLabels": "nameAndValue",
                "legendLoc": "none"
            }),
            json!({
                "type": "stackedArea",
                "categories": ["Q1", "Q2", "Q3"],
                "series": [
                    { "name": "Core", "values": [30.0, 45.0, 60.0] },
                    { "name": "AI", "values": [20.0, 30.0, 40.0] }
                ],
                "yLim": [0.0, 120.0],
                "endLabels": "nameAndValue",
                "legendLoc": "none"
            }),
        ),
        (
            "xyLines",
            json!({
                "type": "xyLines",
                "series": [{
                    "name": "Curve",
                    "points": [{ "x": 1.0, "y": 20.0 }, { "x": 3.0, "y": 60.0 }]
                }],
                "yLim": [0.0, 120.0],
                "endLabels": "nameAndValue",
                "legendLoc": "none"
            }),
            json!({
                "type": "xyLines",
                "series": [{
                    "name": "Curve",
                    "points": [{ "x": 1.0, "y": 30.0 }, { "x": 3.0, "y": 100.0 }]
                }],
                "yLim": [0.0, 120.0],
                "endLabels": "nameAndValue",
                "legendLoc": "none"
            }),
        ),
    ] {
        let wrap = |sp: Value| {
            json!({
                "type": "box",
                "width": 380.0,
                "height": 220.0,
                "child": { "type": "chart", "id": "el", "spec": sp }
            })
        };
        let comp = compile(
            &two_page_doc(380.0, 220.0, wrap(spec_a), wrap(spec_b)).to_string(),
            &fonts,
            &images,
        )
        .unwrap();
        let mut sess = comp.raster_session(&opts).unwrap();
        let frame = sess
            .render_transition(&page_id("p1"), &page_id("p2"), &morph_only_spec(0.5))
            .unwrap();
        assert_all_opaque(&frame);
        let (init, cnt) = sess.tick_cache_stats();
        assert!(
            init && cnt >= 1,
            "{kind} endLabels: 'nameAndValue' must activate live ticking, got ({init}, {cnt})"
        );
    }

    // (e) Single-line and multi-line `\n` `pie` and `donut` slice labels.
    for chart_type in ["pie", "donut"] {
        let polar_page = |v0: f64, v1: f64| {
            json!({
                "type": "box",
                "width": 380.0,
                "height": 240.0,
                "child": {
                    "type": "chart",
                    "id": "pol",
                    "spec": {
                        "type": chart_type,
                        "slices": [
                            { "label": "North\nAmerica", "value": v0 },
                            { "label": "Europe", "value": v1 }
                        ],
                        "sliceLabels": "nameAndPercent",
                        "labelPlacement": "outside",
                        "legendLoc": "none"
                    }
                }
            })
        };
        let comp = compile(
            &two_page_doc(380.0, 240.0, polar_page(30.0, 70.0), polar_page(70.0, 30.0)).to_string(),
            &fonts,
            &images,
        )
        .unwrap();
        let mut sess = comp.raster_session(&opts).unwrap();
        let frame = sess
            .render_transition(&page_id("p1"), &page_id("p2"), &morph_only_spec(0.5))
            .unwrap();
        assert_all_opaque(&frame);
        assert_eq!(
            sess.tick_cache_stats(),
            (true, 2),
            "{chart_type} must tick both multi-line and single-line slice labels"
        );
    }
}

#[test]
fn spec7_scenario6_incompatible_overrides_and_subset_font_missing_glyphs() {
    let fonts = latin_fonts();
    let images = ImageAssets::new();
    let opts = RasterOptions {
        size: RasterSize::Scale { scale: 1.0 },
    };

    let assert_zero_tick = |label: &str, root_a: Value, root_b: Value| {
        let comp = compile(
            &two_page_doc(380.0, 220.0, root_a, root_b).to_string(),
            &fonts,
            &images,
        )
        .unwrap();
        assert!(!comp.has_errors(), "{label}: {:?}", comp.diagnostics());
        let mut sess = comp.raster_session(&opts).unwrap();
        let frame = sess
            .render_transition(&page_id("p1"), &page_id("p2"), &morph_only_spec(0.5))
            .unwrap();
        assert_all_opaque(&frame);
        assert_eq!(
            sess.tick_cache_stats(),
            (false, 0),
            "{label}: incompatible/override morph must not activate live ticking"
        );
    };

    let box_chart = |spec: Value| {
        json!({
            "type": "box",
            "width": 380.0,
            "height": 220.0,
            "child": { "type": "chart", "id": "c", "spec": spec }
        })
    };

    // (a) `timelineBars` `"{:.0f} TWh"` <-> `donut` `"{:.0%}"`.
    assert_zero_tick(
        "timelineBars TWh <-> donut pct",
        box_chart(json!({
            "type": "timelineBars",
            "categories": ["Solar", "Wind"],
            "values": [100.0, 200.0],
            "valueFmt": "{:.0f} TWh",
            "showValues": true
        })),
        box_chart(json!({
            "type": "donut",
            "slices": [
                { "label": "Solar", "value": 40.0 },
                { "label": "Wind", "value": 60.0 }
            ],
            "sliceLabels": "nameAndPercent",
            "percentFmt": "{:.0%}",
            "labelPlacement": "outside",
            "legendLoc": "none"
        })),
    );

    // (b) Unit flip `"${:,.0f}M"` <-> `"${:,.0f}B"`.
    assert_zero_tick(
        "unit flip M <-> B",
        box_chart(json!({
            "type": "timelineBars",
            "categories": ["A"],
            "values": [100.0],
            "valueFmt": "${:,.0f}M",
            "yLim": [0.0, 250.0],
            "showValues": true
        })),
        box_chart(json!({
            "type": "timelineBars",
            "categories": ["A"],
            "values": [200.0],
            "valueFmt": "${:,.0f}B",
            "yLim": [0.0, 250.0],
            "showValues": true
        })),
    );

    // (c) Authored overrides: valueLabels, totalLabels, step.valueLabel, donut.centerValue, growthArrow, scatter, bubble.
    assert_zero_tick(
        "valueLabels + growthArrow overrides",
        box_chart(json!({
            "type": "timelineBars",
            "categories": ["A", "B"],
            "values": [100.0, 140.0],
            "valueLabels": ["$100M", "$140M"],
            "yLim": [0.0, 260.0],
            "showValues": true,
            "marks": [{
                "type": "growthArrow",
                "startIndex": 0,
                "endIndex": 1,
                "startValue": 100.0,
                "endValue": 140.0,
                "label": "+40%"
            }]
        })),
        box_chart(json!({
            "type": "timelineBars",
            "categories": ["A", "B"],
            "values": [200.0, 240.0],
            "valueLabels": ["$200M", "$240M"],
            "yLim": [0.0, 260.0],
            "showValues": true,
            "marks": [{
                "type": "growthArrow",
                "startIndex": 0,
                "endIndex": 1,
                "startValue": 200.0,
                "endValue": 240.0,
                "label": "+20%"
            }]
        })),
    );
    assert_zero_tick(
        "totalLabels override",
        box_chart(json!({
            "type": "stackedTimelineBars",
            "categories": ["A"],
            "series": [
                { "name": "S1", "values": [40.0] },
                { "name": "S2", "values": [60.0] }
            ],
            "yLim": [0.0, 250.0],
            "showTotals": true,
            "totalLabels": ["100"],
            "legendLoc": "none"
        })),
        box_chart(json!({
            "type": "stackedTimelineBars",
            "categories": ["A"],
            "series": [
                { "name": "S1", "values": [80.0] },
                { "name": "S2", "values": [120.0] }
            ],
            "yLim": [0.0, 250.0],
            "showTotals": true,
            "totalLabels": ["200"],
            "legendLoc": "none"
        })),
    );
    assert_zero_tick(
        "varianceBridge step.valueLabel override",
        box_chart(json!({
            "type": "varianceBridge",
            "steps": [{ "label": "S", "kind": "total", "value": 100.0, "valueLabel": "$100M" }]
        })),
        box_chart(json!({
            "type": "varianceBridge",
            "steps": [{ "label": "S", "kind": "total", "value": 200.0, "valueLabel": "$200M" }]
        })),
    );
    assert_zero_tick(
        "donut centerValue",
        box_chart(json!({
            "type": "donut",
            "centerValue": "$100M",
            "slices": [{ "label": "A", "value": 50.0 }, { "label": "B", "value": 50.0 }],
            "sliceLabels": "none",
            "legendLoc": "none"
        })),
        box_chart(json!({
            "type": "donut",
            "centerValue": "$200M",
            "slices": [{ "label": "A", "value": 50.0 }, { "label": "B", "value": 50.0 }],
            "sliceLabels": "none",
            "legendLoc": "none"
        })),
    );
    assert_zero_tick(
        "scatter point labels",
        box_chart(json!({
            "type": "scatter",
            "series": [{ "name": "S", "points": [{ "x": 10.0, "y": 20.0, "label": "100" }] }]
        })),
        box_chart(json!({
            "type": "scatter",
            "series": [{ "name": "S", "points": [{ "x": 40.0, "y": 80.0, "label": "200" }] }]
        })),
    );
    assert_zero_tick(
        "bubble point labels",
        box_chart(json!({
            "type": "bubble",
            "series": [{ "name": "S", "points": [{ "x": 10.0, "y": 20.0, "size": 20.0, "label": "100" }] }]
        })),
        box_chart(json!({
            "type": "bubble",
            "series": [{ "name": "S", "points": [{ "x": 40.0, "y": 80.0, "size": 60.0, "label": "200" }] }]
        })),
    );

    // (d) Synthetic subset font containing `0,1,2,$,M,A, ` while omitting `5` on `"$100M" -> "$200M"`.
    use crate::test_support::font_fixtures::{
        build_format4_cmap, build_sfnt, build_utf16_name_table, read_sfnt_tables,
        strip_variation_tables,
    };
    use skrifa::MetadataProvider as _;

    let base_bytes = DEFAULT_LATIN_FONTS[0].bytes;
    let base_ref = skrifa::FontRef::new(base_bytes).unwrap();
    let charmap = base_ref.charmap();
    let mut mappings = Vec::new();
    for ch in [' ', '$', '0', '1', '2', 'A', 'M'] {
        let gid = charmap
            .map(ch)
            .expect("Instrument Sans must map ASCII test char");
        let gid_u16 = u16::try_from(gid.to_u32()).unwrap();
        mappings.push((u16::try_from(u32::from(ch)).unwrap(), gid_u16));
    }
    let (version, mut tables) = read_sfnt_tables(base_bytes);
    strip_variation_tables(&mut tables);
    tables.retain(|(tag, _)| tag != b"name" && tag != b"cmap");
    tables.push((
        *b"name",
        build_utf16_name_table("Subset Sans", "Regular", "SubsetSans-Regular"),
    ));
    tables.push((*b"cmap", build_format4_cmap(&mappings)));
    let subset_ttf = build_sfnt(version, tables);

    let mut subset_fonts = FontSet::new();
    subset_fonts.register(subset_ttf).unwrap();

    let mut sub_themes = chart_themes();
    sub_themes["light"]["fonts"]["sans"] = json!(["Subset Sans"]);
    sub_themes["light"]["fonts"]["mono"] = json!(["Subset Sans"]);

    let sub_bar_page = |val: f64, ov: Option<&str>| {
        let mut spec = json!({
            "type": "timelineBars",
            "categories": ["A"],
            "values": [val],
            "valueFmt": "${:,.0f}M",
            "yLim": [0.0, 250.0],
            "valueAxis": "hidden",
            "gridlines": "hidden",
            "showValues": true,
            "legendLoc": "none"
        });
        if let Some(o) = ov {
            spec.as_object_mut()
                .unwrap()
                .insert("valueLabels".to_owned(), json!([o]));
        }
        json!({
            "type": "box",
            "width": 320.0,
            "height": 220.0,
            "child": { "type": "chart", "id": "sb", "spec": spec }
        })
    };
    let make_sub_doc = |ra: Value, rb: Value| {
        json!({
            "defaultPageSize": { "width": 320.0, "height": 220.0 },
            "themes": sub_themes,
            "defaultTheme": "light",
            "pages": [
                { "type": "page", "id": "p1", "fill": { "type": "solid", "color": "#ffffff" }, "root": ra },
                { "type": "page", "id": "p2", "fill": { "type": "solid", "color": "#ffffff" }, "root": rb }
            ]
        })
    };

    let comp_sub_live = compile(
        &make_sub_doc(sub_bar_page(100.0, None), sub_bar_page(200.0, None)).to_string(),
        &subset_fonts,
        &images,
    )
    .unwrap();
    assert!(
        comp_sub_live.diagnostics().is_empty(),
        "resting subset-font pages must compile with ZERO diagnostics (no MISSING_GLYPH), got {:?}",
        comp_sub_live.diagnostics()
    );

    let comp_sub_xfade = compile(
        &make_sub_doc(
            sub_bar_page(100.0, Some("$100M")),
            sub_bar_page(200.0, Some("$200M")),
        )
        .to_string(),
        &subset_fonts,
        &images,
    )
    .unwrap();
    assert!(comp_sub_xfade.diagnostics().is_empty());

    let mut sess_sub_live = comp_sub_live.raster_session(&opts).unwrap();
    let mut sess_sub_xfade = comp_sub_xfade.raster_session(&opts).unwrap();
    let frame_sub_live = sess_sub_live
        .render_transition(&page_id("p1"), &page_id("p2"), &morph_only_spec(0.5))
        .unwrap();
    let frame_sub_xfade = sess_sub_xfade
        .render_transition(&page_id("p1"), &page_id("p2"), &morph_only_spec(0.5))
        .unwrap();

    // Must abort ticking cleanly to endpoint centroid cross-fade (exact byte parity, zero .notdef boxes)
    // and cache `None` for `"$150M"`.
    assert_eq!(
        frame_sub_live.pixels(),
        frame_sub_xfade.pixels(),
        "missing-glyph midpoint '$150M' must abort cleanly to endpoint centroid cross-fade"
    );
    // Read the actual ChartText style from the compiled scene to query `TickTextCache` accurately.
    let sub_node = comp_sub_live.doc().pages[0].node_by_element_id["sb"];
    let LaidOutNodeKind::Chart(sub_scene) = &comp_sub_live.layout().node(sub_node).unwrap().kind
    else {
        panic!("expected Chart");
    };
    let mut sub_style: Option<(Pt, u16, bool, bool)> = None;
    for prim in &sub_scene.primitives {
        if let ChartPrimitive::Tagged {
            tag:
                ChartTag::Target {
                    target: ChartTarget::Bar { category_index: 0 },
                    part: ChartPart::Label,
                    ..
                },
            children,
        } = prim
        {
            for child in children {
                if let ChartPrimitive::Text(t) = child {
                    sub_style = Some((t.size, t.weight, t.italic, t.tnum));
                }
            }
        }
    }
    let (sub_size, sub_weight, sub_italic, sub_tnum) =
        sub_style.expect("expected bar 0 label ChartText");
    let sub_families = vec!["Subset Sans".to_owned()];
    assert!(
        sess_sub_live.tick_cache_contains_none(crate::compiler::emit::raster::TickTextRequest {
            content: "$150M",
            families: &sub_families,
            size: sub_size,
            weight: sub_weight,
            italic: sub_italic,
            tnum: sub_tnum,
        }),
        "missing-glyph abort must cache None in TickTextCache for '$150M'"
    );
}

#[test]
fn spec7_scenario7_zero_change_cache_cap_dual_style_and_send_sync() {
    fn assert_send_sync_static<T: Send + Sync + 'static>() {}
    assert_send_sync_static::<crate::raster::RasterSession>();
    assert_send_sync_static::<crate::text::OwnedTextShaper>();
    assert_send_sync_static::<crate::compiler::emit::raster::TickTextCache>();

    let fonts = latin_fonts();
    let images = ImageAssets::new();
    let opts = RasterOptions {
        size: RasterSize::Scale { scale: 1.0 },
    };

    // (a) Unchanged numeric values (`100 -> 100`) leave `tick_shaper` uninitialized and `tick_texts.len() == 0`.
    let static_bar = json!({
        "type": "box",
        "width": 320.0,
        "height": 220.0,
        "child": {
            "type": "chart",
            "id": "sb",
            "spec": {
                "type": "timelineBars",
                "categories": ["A"],
                "values": [100.0],
                "yLim": [0.0, 200.0],
                "showValues": true,
                "legendLoc": "none"
            }
        }
    });
    let comp_unchanged = compile(
        &two_page_doc(320.0, 220.0, static_bar.clone(), static_bar).to_string(),
        &fonts,
        &images,
    )
    .unwrap();
    let mut sess_unchanged = comp_unchanged.raster_session(&opts).unwrap();
    let _ = sess_unchanged
        .render_transition(&page_id("p1"), &page_id("p2"), &morph_only_spec(0.5))
        .unwrap();
    assert_eq!(sess_unchanged.tick_cache_stats(), (false, 0));

    // (b) > 520 distinct intermediate progress steps cap `TickTextCache` at 512 entries.
    let bar_v = |val: f64| {
        json!({
            "type": "box",
            "width": 240.0,
            "height": 160.0,
            "child": {
                "type": "chart",
                "id": "cap",
                "spec": {
                    "type": "timelineBars",
                    "categories": ["A"],
                    "values": [val],
                    "valueFmt": "{:.0f}",
                    "yLim": [0.0, 1100.0],
                    "showValues": true,
                    "gridlines": "hidden",
                    "legendLoc": "none"
                }
            }
        })
    };
    let comp_cap = compile(
        &two_page_doc(240.0, 160.0, bar_v(0.0), bar_v(1000.0)).to_string(),
        &fonts,
        &images,
    )
    .unwrap();
    let mut sess_cap = comp_cap.raster_session(&opts).unwrap();
    for step in 1..=530_u32 {
        let p = (step as f32) / 531.0;
        let _ = sess_cap
            .render_transition(&page_id("p1"), &page_id("p2"), &morph_only_spec(p))
            .unwrap();
        let (_, len) = sess_cap.tick_cache_stats();
        assert!(
            len <= 512,
            "TickTextCache len {len} exceeded 512 at step {step}"
        );
    }
    assert_eq!(sess_cap.tick_cache_stats(), (true, 512));

    // (c) Weight flip (`500 -> 600` via highlight toggle): falsifiable `DualStyleLive` rendering
    //     + dual-style cache population + constant `GlyphOutlineCache::instance_count()`.
    let opts_2x = RasterOptions {
        size: RasterSize::Scale { scale: 2.0 },
    };
    let wt_bar = |val: f64, highlighted: bool, override_label: Option<&str>| {
        let hl = if highlighted {
            json!([{ "indices": [0], "color": "#dc2626" }])
        } else {
            json!([])
        };
        let mut spec = json!({
            "type": "timelineBars",
            "categories": ["A"],
            "values": [val],
            "highlights": hl,
            "yLim": [0.0, 250.0],
            "showValues": true,
            "gridlines": "hidden",
            "legendLoc": "none"
        });
        if let Some(ov) = override_label {
            spec.as_object_mut()
                .unwrap()
                .insert("valueLabels".to_owned(), json!([ov]));
        }
        json!({
            "type": "box",
            "width": 320.0,
            "height": 220.0,
            "child": {
                "type": "chart",
                "id": "wt",
                "spec": spec
            }
        })
    };
    let bar0 = ChartTarget::Bar { category_index: 0 };
    let comp_wt = compile(
        &two_page_doc(
            320.0,
            220.0,
            wt_bar(100.0, false, None),
            wt_bar(200.0, true, None),
        )
        .to_string(),
        &fonts,
        &images,
    )
    .unwrap();
    let wt_weights_a = find_chart_label_weights(&comp_wt, 0, "wt", &bar0);
    let wt_weights_b = find_chart_label_weights(&comp_wt, 1, "wt", &bar0);
    assert_eq!(wt_weights_a, vec![500]);
    assert_eq!(wt_weights_b, vec![600]);
    let comp_wt_ref150 = compile(
        &two_page_doc(
            320.0,
            220.0,
            wt_bar(150.0, false, Some("150")),
            wt_bar(150.0, true, Some("150")),
        )
        .to_string(),
        &fonts,
        &images,
    )
    .unwrap();
    let comp_wt_xfade = compile(
        &two_page_doc(
            320.0,
            220.0,
            wt_bar(100.0, false, Some("100")),
            wt_bar(200.0, true, Some("200")),
        )
        .to_string(),
        &fonts,
        &images,
    )
    .unwrap();

    let mut sess_wt = comp_wt.raster_session(&opts_2x).unwrap();
    let _ = sess_wt
        .render_transition(&page_id("p1"), &page_id("p2"), &morph_only_spec(0.25))
        .unwrap();
    let (wt_init, wt_entries_first) = sess_wt.tick_cache_stats();
    assert!(
        wt_init && wt_entries_first >= 2,
        "weight flip must shape live text under both resting styles on first frame, got ({wt_init}, {wt_entries_first})"
    );
    let inst_wt_first = sess_wt.cache_stats().0;
    let mut wt_mid_frame = None;
    for &p in &[0.35_f32, 0.45, 0.5, 0.65, 0.75] {
        let frame = sess_wt
            .render_transition(&page_id("p1"), &page_id("p2"), &morph_only_spec(p))
            .unwrap();
        assert_all_opaque(&frame);
        assert_eq!(
            sess_wt.cache_stats().0,
            inst_wt_first,
            "weight flip must keep GlyphOutlineCache instance_count constant across p={p}"
        );
        if (p - 0.5).abs() < 1e-6 {
            wt_mid_frame = Some(frame);
        }
    }
    let wt_mid = wt_mid_frame.expect("captured p=0.5 weight-flip frame");
    let mut sess_wt_ref = comp_wt_ref150.raster_session(&opts_2x).unwrap();
    let wt_ref_mid = sess_wt_ref
        .render_transition(&page_id("p1"), &page_id("p2"), &morph_only_spec(0.5))
        .unwrap();
    assert_eq!(sess_wt_ref.tick_cache_stats(), (false, 0));
    let mut sess_wt_xfade = comp_wt_xfade.raster_session(&opts_2x).unwrap();
    let wt_xfade_mid = sess_wt_xfade
        .render_transition(&page_id("p1"), &page_id("p2"), &morph_only_spec(0.5))
        .unwrap();
    assert_eq!(sess_wt_xfade.tick_cache_stats(), (false, 0));

    let wt_ref_lbl = find_chart_label_texts(&comp_wt_ref150, 0, "wt", &bar0);
    let (_, wt_lx, wt_ly, wt_sz, _) = wt_ref_lbl[0];
    let wt_x0 = ((wt_lx - 24.0).max(0.0) * 2.0).floor() as u32;
    let wt_y0 = ((wt_ly - wt_sz * 1.6).max(0.0) * 2.0).floor() as u32;
    let wt_x1 = ((wt_lx + 24.0) * 2.0).ceil() as u32;
    let wt_y1 = ((wt_ly + wt_sz * 0.8) * 2.0).ceil() as u32;
    let (wt_max_d_ref, rx, ry, pa, pb) =
        max_channel_diff_in_rect(&wt_mid, &wt_ref_mid, wt_x0, wt_y0, wt_x1, wt_y1);
    assert!(
        wt_max_d_ref <= 2,
        "weight-flip DualStyleLive '150' must match static '150' weight-flip morph (max_d={wt_max_d_ref} at ({rx},{ry}): {pa:?} vs {pb:?})"
    );
    let wt_crisp_px = count_pixels_in_rect(&wt_mid, wt_x0, wt_y0, wt_x1, wt_y1, |px| {
        px[1] < 90 && px[2] < 90
    });
    assert!(
        wt_crisp_px >= 25,
        "expected crisp midpoint ink for weight-flip '150', got {wt_crisp_px} px"
    );
    let (wt_max_d_xfade, _, _, _, _) =
        max_channel_diff_in_rect(&wt_mid, &wt_xfade_mid, wt_x0, wt_y0, wt_x1, wt_y1);
    assert!(
        wt_max_d_xfade >= 80,
        "weight-flip DualStyleLive '150' must diverge sharply from authored '100'/'200' cross-fade (max_d={wt_max_d_xfade})"
    );

    // (d) Size flip (`8pt -> 10pt` via theme typography): falsifiable `DualStyleLive` uniform-scale
    //     rendering + dual-style cache population + constant `GlyphOutlineCache::instance_count()`.
    let mut themes_sz = chart_themes();
    let mut light_big = themes_sz["light"].clone();
    light_big["chart"]["typography"]["regular"]["valueSize"] = json!(10.0);
    themes_sz["lightBig"] = light_big;
    let mut light_mid = themes_sz["light"].clone();
    light_mid["chart"]["typography"]["regular"]["valueSize"] = json!(9.0);
    themes_sz["lightMid"] = light_mid;
    let make_sz_doc = |theme_a: &str, root_a: Value, theme_b: &str, root_b: Value| {
        json!({
            "defaultPageSize": { "width": 320.0, "height": 220.0 },
            "themes": themes_sz,
            "defaultTheme": "light",
            "pages": [
                {
                    "type": "page",
                    "id": "p1",
                    "theme": theme_a,
                    "fill": { "type": "solid", "color": "#ffffff" },
                    "root": root_a
                },
                {
                    "type": "page",
                    "id": "p2",
                    "theme": theme_b,
                    "fill": { "type": "solid", "color": "#ffffff" },
                    "root": root_b
                }
            ]
        })
    };
    let comp_sz = compile(
        &make_sz_doc(
            "light",
            wt_bar(100.0, false, None),
            "lightBig",
            wt_bar(200.0, false, None),
        )
        .to_string(),
        &fonts,
        &images,
    )
    .unwrap();
    let sz_lbl_a = find_chart_label_texts(&comp_sz, 0, "wt", &bar0);
    let sz_lbl_b = find_chart_label_texts(&comp_sz, 1, "wt", &bar0);
    assert!((sz_lbl_a[0].3 - 8.0).abs() < 1e-3);
    assert!((sz_lbl_b[0].3 - 10.0).abs() < 1e-3);

    let comp_sz_xfade = compile(
        &make_sz_doc(
            "light",
            wt_bar(100.0, false, Some("100")),
            "lightBig",
            wt_bar(200.0, false, Some("200")),
        )
        .to_string(),
        &fonts,
        &images,
    )
    .unwrap();
    let comp_sz_ref9 = compile(
        &make_sz_doc(
            "lightMid",
            wt_bar(150.0, false, None),
            "lightMid",
            wt_bar(150.0, false, None),
        )
        .to_string(),
        &fonts,
        &images,
    )
    .unwrap();

    let mut sess_sz = comp_sz.raster_session(&opts_2x).unwrap();
    let _ = sess_sz
        .render_transition(&page_id("p1"), &page_id("p2"), &morph_only_spec(0.25))
        .unwrap();
    let (sz_init, sz_entries_first) = sess_sz.tick_cache_stats();
    assert!(
        sz_init && sz_entries_first >= 2,
        "size flip must shape live text under both resting sizes on first frame, got ({sz_init}, {sz_entries_first})"
    );
    let inst_sz_first = sess_sz.cache_stats().0;
    let mut sz_mid_frame = None;
    for &p in &[0.35_f32, 0.45, 0.5, 0.65, 0.75] {
        let frame = sess_sz
            .render_transition(&page_id("p1"), &page_id("p2"), &morph_only_spec(p))
            .unwrap();
        assert_all_opaque(&frame);
        assert_eq!(
            sess_sz.cache_stats().0,
            inst_sz_first,
            "size flip must render resting outlines uniformly scaled without creating new GlyphOutlineCache instances at p={p}"
        );
        if (p - 0.5).abs() < 1e-6 {
            sz_mid_frame = Some(frame);
        }
    }
    let sz_mid = sz_mid_frame.expect("captured p=0.5 size-flip frame");
    let mut sess_sz_xfade = comp_sz_xfade.raster_session(&opts_2x).unwrap();
    let sz_xfade_mid = sess_sz_xfade
        .render_transition(&page_id("p1"), &page_id("p2"), &morph_only_spec(0.5))
        .unwrap();
    assert_eq!(sess_sz_xfade.tick_cache_stats(), (false, 0));
    let mut sess_sz_ref9 = comp_sz_ref9.raster_session(&opts_2x).unwrap();
    let sz_ref9_mid = sess_sz_ref9
        .render_transition(&page_id("p1"), &page_id("p2"), &morph_only_spec(0.5))
        .unwrap();

    let sz_ref9_lbl = find_chart_label_texts(&comp_sz_ref9, 0, "wt", &bar0);
    let (_, sz_lx, sz_ly, sz_9, _) = sz_ref9_lbl[0];
    let sz_x0 = ((sz_lx - 24.0).max(0.0) * 2.0).floor() as u32;
    let sz_y0 = ((sz_ly - sz_9 * 1.6).max(0.0) * 2.0).floor() as u32;
    let sz_x1 = ((sz_lx + 24.0) * 2.0).ceil() as u32;
    let sz_y1 = ((sz_ly + sz_9 * 0.8) * 2.0).ceil() as u32;
    let is_dark_sz = |px: [u8; 4]| px[0] < 45 && px[1] < 45 && px[2] < 45;
    let sz_crisp_px = count_pixels_in_rect(&sz_mid, sz_x0, sz_y0, sz_x1, sz_y1, is_dark_sz);
    assert!(
        sz_crisp_px >= 25,
        "expected crisp dark ink for size-flip DualStyleLive '150' at 9pt, got {sz_crisp_px} px"
    );
    let sz_span_mid = horizontal_ink_span(&sz_mid, sz_x0, sz_y0, sz_x1, sz_y1, |px| {
        px[0] < 140 && px[1] < 140 && px[2] < 140
    })
    .expect("expected dark ink span for size-flip DualStyleLive '150'");
    let sz_span_ref9 = horizontal_ink_span(&sz_ref9_mid, sz_x0, sz_y0, sz_x1, sz_y1, |px| {
        px[0] < 140 && px[1] < 140 && px[2] < 140
    })
    .expect("expected dark ink span for 9pt reference '150'");
    assert!(
        sz_span_mid.0.abs_diff(sz_span_ref9.0) <= 2 && sz_span_mid.1.abs_diff(sz_span_ref9.1) <= 2,
        "size-flip DualStyleLive '150' ink span {sz_span_mid:?} must match 9pt reference '150' {sz_span_ref9:?}"
    );
    let (sz_max_d_xfade, _, _, _, _) =
        max_channel_diff_in_rect(&sz_mid, &sz_xfade_mid, sz_x0, sz_y0, sz_x1, sz_y1);
    assert!(
        sz_max_d_xfade >= 80,
        "size-flip DualStyleLive '150' must diverge sharply from authored '100'/'200' cross-fade (max_d={sz_max_d_xfade})"
    );

    // (e) Multi-line `StaticDualStyle` + `DualStyleLive` (regular-to-compact `sankey` node):
    //     name leaf `"Revenue"` (`8pt -> 7pt`) uses `StaticDualStyle`, metric leaf `"100" -> "200"`
    //     (`8pt -> 7pt`) uses `DualStyleLive`, with crisp live rendering and constant outline cache.
    let sk_ds_root = |box_h: f64, val: f64, fmt: &str| {
        json!({
            "type": "box",
            "width": 360.0,
            "height": box_h,
            "child": {
                "type": "chart",
                "id": "sk_ds",
                "spec": {
                    "type": "sankey",
                    "valueFmt": fmt,
                    "nodeLabels": "nameAndValue",
                    "stages": [
                        { "nodes": [{ "id": "src", "label": "Revenue", "color": "#2563eb" }] },
                        { "nodes": [{ "id": "dst", "label": "Margin", "color": "#16a34a" }] }
                    ],
                    "links": [
                        { "source": "src", "target": "dst", "value": val }
                    ]
                }
            }
        })
    };
    let comp_sk_ds = compile(
        &two_page_doc(
            360.0,
            180.0,
            sk_ds_root(180.0, 100.0, "{:,.0f}"),
            sk_ds_root(85.0, 200.0, "{:,.0f}"),
        )
        .to_string(),
        &fonts,
        &images,
    )
    .unwrap();
    assert!(!comp_sk_ds.has_errors(), "{:?}", comp_sk_ds.diagnostics());
    // Format-spec mismatch (`"{:,.0f}"` vs `"{:.0f}"`) keeps identical endpoint strings ("100"/"200")
    // and identical geometry while forcing `LabelBlockPlan::CrossFade`.
    let comp_sk_xfade = compile(
        &two_page_doc(
            360.0,
            180.0,
            sk_ds_root(180.0, 100.0, "{:,.0f}"),
            sk_ds_root(85.0, 200.0, "{:.0f}"),
        )
        .to_string(),
        &fonts,
        &images,
    )
    .unwrap();
    assert!(
        !comp_sk_xfade.has_errors(),
        "{:?}",
        comp_sk_xfade.diagnostics()
    );

    let sk_node_a = comp_sk_ds.doc().pages[0].node_by_element_id["sk_ds"];
    let sk_node_b = comp_sk_ds.doc().pages[1].node_by_element_id["sk_ds"];
    let (LaidOutNodeKind::Chart(sk_scene_a), LaidOutNodeKind::Chart(sk_scene_b)) = (
        &comp_sk_ds.layout().node(sk_node_a).unwrap().kind,
        &comp_sk_ds.layout().node(sk_node_b).unwrap().kind,
    ) else {
        panic!("expected LaidOutNodeKind::Chart for sk_ds");
    };
    assert_eq!(sk_scene_a.compact_mode, ChartCompactMode::Regular);
    assert_ne!(sk_scene_b.compact_mode, ChartCompactMode::Regular);

    let src_target = ChartTarget::SankeyNode {
        node_id: "src".to_owned(),
    };
    let src_a = find_chart_label_texts(&comp_sk_ds, 0, "sk_ds", &src_target);
    let src_b = find_chart_label_texts(&comp_sk_ds, 1, "sk_ds", &src_target);
    assert_eq!(src_a.len(), 2);
    assert_eq!(src_b.len(), 2);
    assert_eq!(src_a[0].0, "Revenue");
    assert_eq!(src_b[0].0, "Revenue");
    assert!((src_a[0].3 - 8.0).abs() < 1e-3 && (src_b[0].3 - 7.0).abs() < 1e-3);
    assert_eq!(src_a[1].0, "100");
    assert_eq!(src_b[1].0, "200");
    assert!((src_a[1].3 - 8.0).abs() < 1e-3 && (src_b[1].3 - 7.0).abs() < 1e-3);

    let mut sess_sk_ds = comp_sk_ds.raster_session(&opts_2x).unwrap();
    let _ = sess_sk_ds
        .render_transition(&page_id("p1"), &page_id("p2"), &morph_only_spec(0.25))
        .unwrap();
    let (sk_init, sk_entries_first) = sess_sk_ds.tick_cache_stats();
    assert!(
        sk_init && sk_entries_first >= 2,
        "regular-to-compact sankey must shape metric under both 8pt and 7pt styles on first frame, got ({sk_init}, {sk_entries_first})"
    );
    let inst_sk_first = sess_sk_ds.cache_stats().0;
    let mut sk_mid_frame = None;
    for &p in &[0.35_f32, 0.45, 0.5, 0.65, 0.75] {
        let frame = sess_sk_ds
            .render_transition(&page_id("p1"), &page_id("p2"), &morph_only_spec(p))
            .unwrap();
        assert_all_opaque(&frame);
        assert_eq!(
            sess_sk_ds.cache_stats().0,
            inst_sk_first,
            "regular-to-compact sankey StaticDualStyle + DualStyleLive must keep GlyphOutlineCache instance_count constant at p={p}"
        );
        if (p - 0.5).abs() < 1e-6 {
            sk_mid_frame = Some(frame);
        }
    }
    let sk_ds_mid = sk_mid_frame.expect("captured p=0.5 sankey dual-style frame");
    let mut sess_sk_xfade = comp_sk_xfade.raster_session(&opts_2x).unwrap();
    let sk_xfade_mid = sess_sk_xfade
        .render_transition(&page_id("p1"), &page_id("p2"), &morph_only_spec(0.5))
        .unwrap();
    assert_eq!(sess_sk_xfade.tick_cache_stats(), (false, 0));

    // Stage 0 `"src"` is End-anchored on white background to the left of the node bar.
    let name_x = 0.5 * (src_a[0].1 + src_b[0].1);
    let name_y = 0.5 * (src_a[0].2 + src_b[0].2);
    let name_x0 = ((name_x - 42.0).max(0.0) * 2.0).floor() as u32;
    let name_y0 = ((name_y - 8.0).max(0.0) * 2.0).floor() as u32;
    let name_x1 = ((name_x + 2.0) * 2.0).ceil() as u32;
    let name_y1 = ((name_y + 8.0) * 2.0).ceil() as u32;
    let name_crisp_px =
        count_pixels_in_rect(&sk_ds_mid, name_x0, name_y0, name_x1, name_y1, |px| {
            px[0] < 50 && px[1] < 50 && px[2] < 50
        });
    assert!(
        name_crisp_px >= 30,
        "StaticDualStyle 'Revenue' leaf must render crisp dark ink, got {name_crisp_px} px"
    );
    let name_span = horizontal_ink_span(&sk_ds_mid, name_x0, name_y0, name_x1, name_y1, |px| {
        px[0] < 140 && px[1] < 140 && px[2] < 140
    })
    .expect("expected dark ink span for StaticDualStyle 'Revenue'");
    assert!(
        (f32::from(name_span.1 as u16) - name_x * 2.0).abs() <= 4.0,
        "End-anchored StaticDualStyle 'Revenue' right edge ({}) must track anchor_x_p ({:.1})",
        name_span.1,
        name_x * 2.0
    );

    let met_x = 0.5 * (src_a[1].1 + src_b[1].1);
    let met_y = 0.5 * (src_a[1].2 + src_b[1].2);
    let met_x0 = ((met_x - 24.0).max(0.0) * 2.0).floor() as u32;
    let met_y0 = ((met_y - 6.0).max(0.0) * 2.0).floor() as u32;
    let met_x1 = ((met_x + 2.0) * 2.0).ceil() as u32;
    let met_y1 = ((met_y + 6.0) * 2.0).ceil() as u32;
    // Full-opacity `#6b7280` (`rgb(107,114,128)`) cannot be matched by 50% white cross-fade (`>= 181`).
    let met_crisp_px = count_pixels_in_rect(&sk_ds_mid, met_x0, met_y0, met_x1, met_y1, |px| {
        px[0] < 130 && px[1] < 130 && px[2] < 145
    });
    assert!(
        met_crisp_px >= 20,
        "DualStyleLive '150' metric leaf must render crisp full-opacity ink (not 50% cross-fade), got {met_crisp_px} px"
    );
    let met_span = horizontal_ink_span(&sk_ds_mid, met_x0, met_y0, met_x1, met_y1, |px| {
        px[0] < 160 && px[1] < 160 && px[2] < 170
    })
    .expect("expected live ink span for DualStyleLive '150'");
    assert!(
        (f32::from(met_span.1 as u16) - met_x * 2.0).abs() <= 4.0,
        "End-anchored DualStyleLive '150' right edge ({}) must track anchor_x_p ({:.1})",
        met_span.1,
        met_x * 2.0
    );
    let (sk_max_d_xfade, _, _, _, _) =
        max_channel_diff_in_rect(&sk_ds_mid, &sk_xfade_mid, met_x0, met_y0, met_x1, met_y1);
    assert!(
        sk_max_d_xfade >= 80,
        "regular-to-compact sankey DualStyleLive '150' must differ sharply from '100'/'200' cross-fade (max_d={sk_max_d_xfade})"
    );
}

#[test]
fn spec7_scenario8_anchor_preservation_and_backdrop_horizontal_expansion() {
    let fonts = latin_fonts();
    let images = ImageAssets::new();
    let opts = RasterOptions {
        size: RasterSize::Scale { scale: 1.0 },
    };

    // (a) `horizontalBars` `Start` (positive bar) and `End` (negative bar) growing `"98" -> "1,240"`:
    //     bar-facing anchor edge stays glued while digit width expands away from the bar!
    let hb_page_ov = |v_pos: f64, v_neg: f64, overrides: Option<[&str; 2]>| {
        let mut spec = json!({
            "type": "horizontalBars",
            "categories": ["Pos", "Neg"],
            "values": [v_pos, v_neg],
            "valueFmt": "{:,.0f}",
            "xLim": [-1600.0, 1600.0],
            "showValues": true,
            "gridlines": "hidden",
            "legendLoc": "none"
        });
        if let Some(ovs) = overrides {
            spec.as_object_mut()
                .unwrap()
                .insert("valueLabels".to_owned(), json!(ovs));
        }
        json!({
            "type": "box",
            "width": 440.0,
            "height": 180.0,
            "child": {
                "type": "chart",
                "id": "hb",
                "spec": spec
            }
        })
    };
    let hb_page = |v_pos: f64, v_neg: f64| hb_page_ov(v_pos, v_neg, None);
    let comp_hb = compile(
        &two_page_doc(440.0, 180.0, hb_page(98.0, -98.0), hb_page(1240.0, -1240.0)).to_string(),
        &fonts,
        &images,
    )
    .unwrap();
    let pos_a = find_chart_label_texts(&comp_hb, 0, "hb", &ChartTarget::Bar { category_index: 0 });
    let pos_b = find_chart_label_texts(&comp_hb, 1, "hb", &ChartTarget::Bar { category_index: 0 });
    let neg_a = find_chart_label_texts(&comp_hb, 0, "hb", &ChartTarget::Bar { category_index: 1 });
    let neg_b = find_chart_label_texts(&comp_hb, 1, "hb", &ChartTarget::Bar { category_index: 1 });
    assert_eq!(pos_a[0].4, crate::charts::ChartTextAnchor::Start);
    assert_eq!(pos_b[0].4, crate::charts::ChartTextAnchor::Start);
    assert_eq!(neg_a[0].4, crate::charts::ChartTextAnchor::End);
    assert_eq!(neg_b[0].4, crate::charts::ChartTextAnchor::End);

    let mut sess_hb = comp_hb.raster_session(&opts).unwrap();
    let hb_080 = sess_hb
        .render_transition(&page_id("p1"), &page_id("p2"), &morph_only_spec(0.8))
        .unwrap();
    let pos_anchor_x = pos_a[0].1 + (pos_b[0].1 - pos_a[0].1) * 0.8;
    let pos_span = horizontal_ink_span(
        &hb_080,
        (pos_anchor_x - 8.0) as u32,
        (pos_a[0].2 - 10.0) as u32,
        (pos_anchor_x + 40.0) as u32,
        (pos_a[0].2 + 10.0) as u32,
        |px| px[0] < 150 && px[1] < 150 && px[2] < 150,
    )
    .expect("expected dark ink for Start-anchored '1,012'");
    assert!(
        (f32::from(pos_span.0 as u16) - pos_anchor_x).abs() <= 2.5,
        "Start-anchored '1,012' left edge ({}) must stay glued to anchor_x_p ({pos_anchor_x})",
        pos_span.0
    );

    let neg_anchor_x = neg_a[0].1 + (neg_b[0].1 - neg_a[0].1) * 0.8;
    let neg_span = horizontal_ink_span(
        &hb_080,
        (neg_anchor_x - 42.0) as u32,
        (neg_a[0].2 - 10.0) as u32,
        (neg_anchor_x + 8.0) as u32,
        (neg_a[0].2 + 10.0) as u32,
        |px| px[0] < 150 && px[1] < 150 && px[2] < 150,
    )
    .expect("expected dark ink for End-anchored '-1,012'");
    assert!(
        (f32::from(neg_span.1 as u16) - neg_anchor_x).abs() <= 2.5,
        "End-anchored '-1,012' right edge ({}) must stay glued to anchor_x_p ({neg_anchor_x})",
        neg_span.1
    );

    // (b) Anchor flip (`End -> Start`): negative bar flipping to positive glides cleanly via visual center.
    let comp_flip = compile(
        &two_page_doc(440.0, 180.0, hb_page(-98.0, -98.0), hb_page(1240.0, -98.0)).to_string(),
        &fonts,
        &images,
    )
    .unwrap();
    let comp_flip_xfade = compile(
        &two_page_doc(
            440.0,
            180.0,
            hb_page_ov(-98.0, -98.0, Some(["-98", "-98"])),
            hb_page_ov(1240.0, -98.0, Some(["1,240", "-98"])),
        )
        .to_string(),
        &fonts,
        &images,
    )
    .unwrap();
    let fl_a = find_chart_label_texts(&comp_flip, 0, "hb", &ChartTarget::Bar { category_index: 0 });
    let fl_b = find_chart_label_texts(&comp_flip, 1, "hb", &ChartTarget::Bar { category_index: 0 });
    assert_eq!(fl_a[0].0, "-98");
    assert_eq!(fl_b[0].0, "1,240");
    assert_eq!(fl_a[0].4, crate::charts::ChartTextAnchor::End);
    assert_eq!(fl_b[0].4, crate::charts::ChartTextAnchor::Start);
    let mut sess_flip = comp_flip.raster_session(&opts).unwrap();
    let fl_rest_a = sess_flip.render_frame(&page_id("p1"), None).unwrap();
    let fl_rest_b = sess_flip.render_frame(&page_id("p2"), None).unwrap();
    let fl_mid = sess_flip
        .render_transition(&page_id("p1"), &page_id("p2"), &morph_only_spec(0.5))
        .unwrap();
    assert_all_opaque(&fl_mid);
    assert_eq!(sess_flip.tick_cache_stats(), (true, 1));

    let mut sess_flip_xfade = comp_flip_xfade.raster_session(&opts).unwrap();
    let fl_xfade = sess_flip_xfade
        .render_transition(&page_id("p1"), &page_id("p2"), &morph_only_spec(0.5))
        .unwrap();
    assert_eq!(sess_flip_xfade.tick_cache_stats(), (false, 0));

    let is_dark_hb = |px: [u8; 4]| px[0] < 120 && px[1] < 120 && px[2] < 120;
    let fl_y0 = (fl_a[0].2 - 10.0).max(0.0) as u32;
    let fl_y1 = (fl_a[0].2 + 10.0) as u32;
    let fl_span_a = horizontal_ink_span(
        &fl_rest_a,
        (fl_a[0].1 - 30.0).max(0.0) as u32,
        fl_y0,
        (fl_a[0].1 + 2.0) as u32,
        fl_y1,
        is_dark_hb,
    )
    .expect("expected dark ink for End-anchored '-98' on page A");
    let fl_span_b = horizontal_ink_span(
        &fl_rest_b,
        (fl_b[0].1 - 2.0).max(0.0) as u32,
        fl_y0,
        (fl_b[0].1 + 36.0) as u32,
        fl_y1,
        is_dark_hb,
    )
    .expect("expected dark ink for Start-anchored '1,240' on page B");
    let cx_a = 0.5 * (f32::from(fl_span_a.0 as u16) + f32::from(fl_span_a.1 as u16));
    let cx_b = 0.5 * (f32::from(fl_span_b.0 as u16) + f32::from(fl_span_b.1 as u16));
    let expected_cx_mid = 0.5 * (cx_a + cx_b);
    let fl_mid_x0 = (expected_cx_mid - 26.0).max(0.0) as u32;
    let fl_mid_x1 = (expected_cx_mid + 26.0) as u32;
    let fl_span_mid = horizontal_ink_span(&fl_mid, fl_mid_x0, fl_y0, fl_mid_x1, fl_y1, is_dark_hb)
        .expect("expected dark ink for flipped-anchor midpoint '571'");
    let actual_cx_mid = 0.5 * (f32::from(fl_span_mid.0 as u16) + f32::from(fl_span_mid.1 as u16));
    assert!(
        (actual_cx_mid - expected_cx_mid).abs() <= 2.5,
        "flipped-anchor midpoint '571' visual center ({actual_cx_mid:.2}) must match lerp(cx_a, cx_b, 0.5) ({expected_cx_mid:.2}, span={fl_span_mid:?})"
    );
    let (fl_max_d_xfade, _, _, _, _) =
        max_channel_diff_in_rect(&fl_mid, &fl_xfade, fl_mid_x0, fl_y0, fl_mid_x1, fl_y1);
    assert!(
        fl_max_d_xfade >= 80,
        "flipped-anchor midpoint '571' must differ sharply from authored '-98'/'1,240' cross-fade (max_d={fl_max_d_xfade})"
    );

    // (c1) 1:1 `lineOverlay`-backed bar label growing `"98" -> "1,240"` at p = 0.8 (`"1,012"`):
    //      unclamped 1:1 pill must expand horizontally beyond linear rect lerp so `"1,012"` is enclosed!
    let mut bd_themes = chart_themes();
    bd_themes["light"]["chart"]["calloutFill"] = json!("#fde047"); // vivid yellow bar/mark backdrop pill
    bd_themes["light"]["chart"]["markerHaloColor"] = json!("#fde047"); // vivid yellow sankey backdrop pill
    let is_yellow = |px: [u8; 4]| px[0] > 180 && px[1] > 185 && px[2] < 130;
    let is_dark = |px: [u8; 4]| px[0] < 120 && px[1] < 120 && px[2] < 120;

    let make_bd_doc = |w: f32, h: f32, ra: Value, rb: Value| {
        json!({
            "defaultPageSize": { "width": w, "height": h },
            "themes": bd_themes,
            "defaultTheme": "light",
            "pages": [
                { "type": "page", "id": "p1", "fill": { "type": "solid", "color": "#ffffff" }, "root": ra },
                { "type": "page", "id": "p2", "fill": { "type": "solid", "color": "#ffffff" }, "root": rb }
            ]
        })
    };

    let backed_bar = |w: f64, val: f64, y_max: f64, line_y: f64, n_cats: usize| {
        let cats: Vec<String> = (0..n_cats).map(|i| format!("C{i}")).collect();
        let vals = vec![val; n_cats];
        let lvals = vec![line_y; n_cats];
        json!({
            "type": "box",
            "width": w,
            "height": 220.0,
            "child": {
                "type": "chart",
                "id": "bd",
                "spec": {
                    "type": "timelineBars",
                    "categories": cats,
                    "values": vals,
                    "valueFmt": "{:,.0f}",
                    "yLim": [0.0, y_max],
                    "valueLabelPlacement": "insideCenter",
                    "actualColor": "#2563eb",
                    "showValues": true,
                    "gridlines": "hidden",
                    "legendLoc": "none",
                    "marks": [{
                        "type": "lineOverlay",
                        "values": lvals,
                        "axis": { "type": "primary" },
                        "marker": "none",
                        "color": "#dc2626"
                    }]
                }
            }
        })
    };

    // Keep bars at ~80% of plot height on both pages with 3 categories so the interior bar (index 1)
    // is cleanly crossed by the marker-free `lineOverlay` right through its `insideCenter` label!
    let comp_bd = compile(
        &make_bd_doc(
            360.0,
            220.0,
            backed_bar(360.0, 98.0, 120.0, 49.0, 3),
            backed_bar(360.0, 1240.0, 1500.0, 620.0, 3),
        )
        .to_string(),
        &fonts,
        &images,
    )
    .unwrap();
    let bd_a = find_chart_part_rects(
        &comp_bd,
        0,
        "bd",
        &ChartTarget::Bar { category_index: 1 },
        ChartPart::Backdrop,
    );
    let bd_b = find_chart_part_rects(
        &comp_bd,
        1,
        "bd",
        &ChartTarget::Bar { category_index: 1 },
        ChartPart::Backdrop,
    );
    assert_eq!(bd_a.len(), 1, "page A must emit 1:1 bar backdrop pill");
    assert_eq!(bd_b.len(), 1, "page B must emit 1:1 bar backdrop pill");

    let mut sess_bd = comp_bd.raster_session(&opts).unwrap();
    let f_bd_080 = sess_bd
        .render_transition(&page_id("p1"), &page_id("p2"), &morph_only_spec(0.8))
        .unwrap();
    let base_l = bd_a[0][0] + (bd_b[0][0] - bd_a[0][0]) * 0.8;
    let base_r = bd_a[0][2] + (bd_b[0][2] - bd_a[0][2]) * 0.8;
    let y_mid_top = (bd_a[0][1] + (bd_b[0][1] - bd_a[0][1]) * 0.8).floor() as u32;
    let y_mid_bot = (bd_a[0][3] + (bd_b[0][3] - bd_a[0][3]) * 0.8).ceil() as u32;

    let ink_span = horizontal_ink_span(
        &f_bd_080,
        (base_l - 25.0).max(0.0) as u32,
        y_mid_top,
        (base_r + 25.0) as u32,
        y_mid_bot,
        is_dark,
    )
    .expect("expected dark ink for '1,012' inside bar backdrop");
    let pill_span = horizontal_ink_span(
        &f_bd_080,
        (base_l - 25.0).max(0.0) as u32,
        y_mid_top,
        (base_r + 25.0) as u32,
        y_mid_bot,
        is_yellow,
    )
    .expect("expected yellow pill pixels around '1,012'");
    assert!(
        pill_span.0 < ink_span.0 && pill_span.1 > ink_span.1,
        "1:1 bar backdrop pill {pill_span:?} must completely enclose live '1,012' ink {ink_span:?}"
    );
    let actual_pill_w = f32::from((pill_span.1 - pill_span.0 + 1) as u16);
    let linear_pill_w = base_r - base_l;
    assert!(
        actual_pill_w > linear_pill_w + 1.0,
        "unclamped 1:1 pill width ({actual_pill_w}px) must expand strictly wider than linear lerp ({linear_pill_w:.2}px)"
    );

    // (c2) Interior `sankey` node growing `"9" -> "1,240,000"` at p = 0.2 (`"248,007"`):
    //      pill encloses live `"248,007"` AND expands strictly wider than linear rect interpolation!
    let sk_bd_page = |val: f64| {
        json!({
            "type": "box",
            "width": 380.0,
            "height": 200.0,
            "child": {
                "type": "chart",
                "id": "skbd",
                "spec": {
                    "type": "sankey",
                    "valueFmt": "{:,.0f}",
                    "nodeLabels": "nameAndValue",
                    "stages": [
                        { "nodes": [{ "id": "src", "label": "In", "color": "#2563eb" }] },
                        { "nodes": [{ "id": "mid", "label": "M", "color": "#16a34a" }] },
                        { "nodes": [{ "id": "dst", "label": "Out", "color": "#f59e0b" }] }
                    ],
                    "links": [
                        { "source": "src", "target": "mid", "value": val },
                        { "source": "mid", "target": "dst", "value": val }
                    ]
                }
            }
        })
    };
    let comp_skbd = compile(
        &make_bd_doc(380.0, 200.0, sk_bd_page(9.0), sk_bd_page(1_240_000.0)).to_string(),
        &fonts,
        &images,
    )
    .unwrap();
    let sk_target = ChartTarget::SankeyNode {
        node_id: "mid".to_owned(),
    };
    let sk_bd_a = find_chart_part_rects(&comp_skbd, 0, "skbd", &sk_target, ChartPart::Backdrop);
    let sk_bd_b = find_chart_part_rects(&comp_skbd, 1, "skbd", &sk_target, ChartPart::Backdrop);
    assert_eq!(sk_bd_a.len(), 1);
    assert_eq!(sk_bd_b.len(), 1);
    let mut sess_skbd = comp_skbd.raster_session(&opts).unwrap();
    let f_sk_020 = sess_skbd
        .render_transition(&page_id("p1"), &page_id("p2"), &morph_only_spec(0.2))
        .unwrap();
    let sk_l = sk_bd_a[0][0] + (sk_bd_b[0][0] - sk_bd_a[0][0]) * 0.2;
    let sk_r = sk_bd_a[0][2] + (sk_bd_b[0][2] - sk_bd_a[0][2]) * 0.2;
    let sk_t = (sk_bd_a[0][1] + (sk_bd_b[0][1] - sk_bd_a[0][1]) * 0.2).floor() as u32;
    let sk_b = (sk_bd_a[0][3] + (sk_bd_b[0][3] - sk_bd_a[0][3]) * 0.2).ceil() as u32;
    let sk_ink = horizontal_ink_span(
        &f_sk_020,
        (sk_l - 30.0).max(0.0) as u32,
        sk_t,
        (sk_r + 30.0) as u32,
        sk_b,
        is_dark,
    )
    .expect("expected dark ink for interior sankey node '248,007'");
    let sk_pill = horizontal_ink_span(
        &f_sk_020,
        (sk_l - 30.0).max(0.0) as u32,
        sk_t,
        (sk_r + 30.0) as u32,
        sk_b,
        is_yellow,
    )
    .expect("expected yellow pill for interior sankey node '248,007'");
    assert!(
        sk_pill.0 < sk_ink.0 && sk_pill.1 > sk_ink.1,
        "interior sankey backdrop pill {sk_pill:?} must completely enclose live '248,007' ink {sk_ink:?}"
    );
    let sk_actual_w = f32::from((sk_pill.1 - sk_pill.0 + 1) as u16);
    let sk_linear_w = sk_r - sk_l;
    assert!(
        sk_actual_w > sk_linear_w + 1.0,
        "interior sankey backdrop pill width ({sk_actual_w}px) must expand strictly wider than linear lerp ({sk_linear_w:.2}px)"
    );

    // (d) Clamped narrow-bar backdrop (7 bars on 300pt width so bar width is ~23pt: wide enough
    //     for `"1,240"` (~19.5pt) inside the bar, yet narrower than `19.5 + 2*2.5 = 24.5pt` so
    //     page B's backdrop pill is horizontally clamped to the bar rect):
    //     must keep standard `lerp(rect_a, rect_b, p)` without expanding past the narrow bar!
    let comp_clamped = compile(
        &make_bd_doc(
            300.0,
            220.0,
            backed_bar(300.0, 98.0, 120.0, 49.0, 7),
            backed_bar(300.0, 1240.0, 1500.0, 620.0, 7),
        )
        .to_string(),
        &fonts,
        &images,
    )
    .unwrap();
    let cl_bd_a = find_chart_part_rects(
        &comp_clamped,
        0,
        "bd",
        &ChartTarget::Bar { category_index: 3 },
        ChartPart::Backdrop,
    );
    let cl_bd_b = find_chart_part_rects(
        &comp_clamped,
        1,
        "bd",
        &ChartTarget::Bar { category_index: 3 },
        ChartPart::Backdrop,
    );
    let cl_bar_b = find_chart_part_rects(
        &comp_clamped,
        1,
        "bd",
        &ChartTarget::Bar { category_index: 3 },
        ChartPart::Shape,
    );
    assert_eq!(cl_bd_a.len(), 1);
    assert_eq!(cl_bd_b.len(), 1);
    assert!(
        ((cl_bd_b[0][2] - cl_bd_b[0][0]) - (cl_bar_b[0][2] - cl_bar_b[0][0])).abs() <= 0.1,
        "page B backdrop must actually be clamped to narrow bar width (pill={:?}, bar={:?})",
        cl_bd_b[0],
        cl_bar_b[0]
    );
    let mut sess_cl = comp_clamped.raster_session(&opts).unwrap();
    let f_cl_080 = sess_cl
        .render_transition(&page_id("p1"), &page_id("p2"), &morph_only_spec(0.8))
        .unwrap();
    let cl_base_l = cl_bd_a[0][0] + (cl_bd_b[0][0] - cl_bd_a[0][0]) * 0.8;
    let cl_base_r = cl_bd_a[0][2] + (cl_bd_b[0][2] - cl_bd_a[0][2]) * 0.8;
    let cl_t = (cl_bd_a[0][1] + (cl_bd_b[0][1] - cl_bd_a[0][1]) * 0.8).floor() as u32;
    let cl_b = (cl_bd_a[0][3] + (cl_bd_b[0][3] - cl_bd_a[0][3]) * 0.8).ceil() as u32;
    let cl_pill = horizontal_ink_span(
        &f_cl_080,
        (cl_base_l - 12.0).max(0.0) as u32,
        cl_t,
        (cl_base_r + 12.0) as u32,
        cl_b,
        is_yellow,
    )
    .expect("expected clamped yellow backdrop pixels");
    let cl_actual_w = f32::from((cl_pill.1 - cl_pill.0 + 1) as u16);
    let cl_linear_w = cl_base_r - cl_base_l;
    assert!(
        (cl_actual_w - cl_linear_w).abs() <= 1.5,
        "clamped narrow-bar backdrop must keep standard linear lerp ({cl_actual_w}px vs linear {cl_linear_w:.2}px)"
    );

    // (e) M-to-N `lineOverlay` with multiple `showValues` labels keeps standard `lerp(rect_a, rect_b, p)`.
    let multi_lo_page = |v0: f64, v1: f64, v2: f64| {
        json!({
            "type": "box",
            "width": 360.0,
            "height": 220.0,
            "child": {
                "type": "chart",
                "id": "mlo",
                "spec": {
                    "type": "timelineBars",
                    "categories": ["A", "B", "C"],
                    "values": [1400.0, 1400.0, 1400.0],
                    "yLim": [0.0, 1500.0],
                    "showValues": false,
                    "gridlines": "hidden",
                    "legendLoc": "none",
                    "marks": [{
                        "type": "lineOverlay",
                        "values": [v0, v1, v2],
                        "axis": { "type": "primary" },
                        "showValues": true
                    }]
                }
            }
        })
    };
    let comp_mlo = compile(
        &make_bd_doc(
            360.0,
            220.0,
            multi_lo_page(98.0, 98.0, 98.0),
            multi_lo_page(1240.0, 1240.0, 1240.0),
        )
        .to_string(),
        &fonts,
        &images,
    )
    .unwrap();
    let mlo_bd_a = find_chart_part_rects(
        &comp_mlo,
        0,
        "mlo",
        &ChartTarget::Mark { mark_index: 0 },
        ChartPart::Backdrop,
    );
    let mlo_bd_b = find_chart_part_rects(
        &comp_mlo,
        1,
        "mlo",
        &ChartTarget::Mark { mark_index: 0 },
        ChartPart::Backdrop,
    );
    assert!(
        mlo_bd_a.len() >= 2 && mlo_bd_b.len() >= 2,
        "expected M-to-N lineOverlay backdrops, got {} / {}",
        mlo_bd_a.len(),
        mlo_bd_b.len()
    );
    let mut sess_mlo = comp_mlo.raster_session(&opts).unwrap();
    let f_mlo = sess_mlo
        .render_transition(&page_id("p1"), &page_id("p2"), &morph_only_spec(0.8))
        .unwrap();
    assert_all_opaque(&f_mlo);
    let mb_l = mlo_bd_a[0][0] + (mlo_bd_b[0][0] - mlo_bd_a[0][0]) * 0.8;
    let mb_r = mlo_bd_a[0][2] + (mlo_bd_b[0][2] - mlo_bd_a[0][2]) * 0.8;
    let mb_t = (mlo_bd_a[0][1] + (mlo_bd_b[0][1] - mlo_bd_a[0][1]) * 0.8).floor() as u32;
    let mb_b = (mlo_bd_a[0][3] + (mlo_bd_b[0][3] - mlo_bd_a[0][3]) * 0.8).ceil() as u32;
    let mb_pill = horizontal_ink_span(
        &f_mlo,
        (mb_l - 12.0).max(0.0) as u32,
        mb_t,
        (mb_r + 12.0) as u32,
        mb_b,
        is_yellow,
    )
    .expect("expected yellow pill on M-to-N lineOverlay label 0");
    let mb_actual_w = f32::from((mb_pill.1 - mb_pill.0 + 1) as u16);
    let mb_linear_w = mb_r - mb_l;
    assert!(
        (mb_actual_w - mb_linear_w).abs() <= 1.5,
        "M-to-N lineOverlay backdrop must keep standard linear lerp ({mb_actual_w}px vs linear {mb_linear_w:.2}px)"
    );
}

// ============================================================================
// Spec 8 (`morph-chart-split-merge-rect`) falsifiable tests — Scenarios 1–8
// ============================================================================

fn extract_split_plan_for_test(
    compiled: &crate::CompiledDocument,
    from_idx: usize,
    to_idx: usize,
    node_id: &str,
    ov_a: Option<&ValidatedChartOverrides>,
    ov_b: Option<&ValidatedChartOverrides>,
) -> crate::compiler::emit::raster::morph_chart_split::SplitMergePlan {
    use indexmap::IndexSet;

    let node_a = *compiled.doc().pages[from_idx]
        .node_by_element_id
        .get(node_id)
        .expect("missing node on from_page");
    let node_b = *compiled.doc().pages[to_idx]
        .node_by_element_id
        .get(node_id)
        .expect("missing node on to_page");
    let crate::compiler::bind::BoundNode::Chart(chart_a) =
        &compiled.doc().node(node_a).unwrap().kind
    else {
        panic!("expected Chart on from_page");
    };
    let crate::compiler::bind::BoundNode::Chart(chart_b) =
        &compiled.doc().node(node_b).unwrap().kind
    else {
        panic!("expected Chart on to_page");
    };
    let lo_a = compiled.layout().node(node_a).unwrap();
    let lo_b = compiled.layout().node(node_b).unwrap();
    let LaidOutNodeKind::Chart(scene_a) = &lo_a.kind else {
        panic!("expected laid-out Chart on from_page");
    };
    let LaidOutNodeKind::Chart(scene_b) = &lo_b.kind else {
        panic!("expected laid-out Chart on to_page");
    };
    let same_node = node_a == node_b;
    let amb_a = if same_node {
        IndexSet::new()
    } else {
        super::collect_ambiguous_keys(&chart_a.spec)
    };
    let amb_b = if same_node {
        IndexSet::new()
    } else {
        super::collect_ambiguous_keys(&chart_b.spec)
    };
    let ext_a = super::extract_chart_scene(
        node_a,
        &chart_a.spec,
        scene_a,
        (
            f64::from(lo_a.rect.x().get()),
            f64::from(lo_a.rect.y().get()),
        ),
        ov_a,
        same_node,
        &amb_a,
    );
    let ext_b = super::extract_chart_scene(
        node_b,
        &chart_b.spec,
        scene_b,
        (
            f64::from(lo_b.rect.x().get()),
            f64::from(lo_b.rect.y().get()),
        ),
        ov_b,
        same_node,
        &amb_b,
    );
    let mut matched_a = IndexSet::new();
    let mut matched_b = IndexSet::new();
    for (idx_a, grp_a) in ext_a.groups.iter().enumerate() {
        if let Some(mk) = &grp_a.match_key
            && let Some(&idx_b) = ext_b.matchable_index.get(mk)
        {
            matched_a.insert(idx_a);
            matched_b.insert(idx_b);
        }
    }
    if same_node {
        crate::compiler::emit::raster::morph_chart_split::SplitMergePlan::empty()
    } else {
        crate::compiler::emit::raster::morph_chart_split::plan_chart_split_merge(
            &chart_a.spec,
            &chart_b.spec,
            &ext_a,
            &ext_b,
            &matched_a,
            &matched_b,
        )
    }
}

fn expect_rect_plan(
    geom: &crate::compiler::emit::raster::morph_chart_split::SplitGeometryPlan,
) -> (
    crate::compiler::emit::raster::morph_chart_split::RectF64,
    &[crate::compiler::emit::raster::morph_chart_split::RectSplitSlice],
    bool,
) {
    use crate::compiler::emit::raster::morph_chart_split::SplitGeometryPlan;
    match geom {
        SplitGeometryPlan::Rect {
            parent_rect,
            slices,
            all_guillotine,
        } => (*parent_rect, slices.as_slice(), *all_guillotine),
        SplitGeometryPlan::Contour { .. } => {
            panic!("expected SplitGeometryPlan::Rect, got Contour")
        }
        SplitGeometryPlan::SingleContourFallback { .. } => {
            panic!("expected SplitGeometryPlan::Rect, got SingleContourFallback")
        }
    }
}

fn assert_plan_slices_sat_disjoint(
    plan: &crate::compiler::emit::raster::morph_chart_split::SplitMergePlan,
) {
    use crate::compiler::emit::raster::morph_chart_split::{GUILLOTINE_EPS_PT, RectF64};
    for grp in &plan.groups {
        let (_, slices, all_guillotine) = expect_rect_plan(&grp.geometry);
        if !all_guillotine {
            continue;
        }
        for step in 0..=100 {
            let p = (step as f64) / 100.0;
            for (i, si) in slices.iter().enumerate() {
                let ri = RectF64::lerp(si.start_rect, si.target_rect, p);
                for (j, sj) in slices.iter().enumerate().skip(i + 1) {
                    let rj = RectF64::lerp(sj.start_rect, sj.target_rect, p);
                    let ox = ri.x1.min(rj.x1) - ri.x0.max(rj.x0);
                    let oy = ri.y1.min(rj.y1) - ri.y0.max(rj.y0);
                    assert!(
                        ox <= GUILLOTINE_EPS_PT + 1e-6 || oy <= GUILLOTINE_EPS_PT + 1e-6,
                        "SAT violated at p={p} slices {i} vs {j}: ox={ox}, oy={oy}"
                    );
                }
            }
        }
    }
}

fn two_page_doc_bg(w: f32, h: f32, bg: &str, root_a: Value, root_b: Value) -> Value {
    json!({
        "defaultPageSize": { "width": w, "height": h },
        "themes": chart_themes(),
        "defaultTheme": "light",
        "pages": [
            {
                "type": "page",
                "id": "p1",
                "fill": { "type": "solid", "color": bg },
                "root": root_a
            },
            {
                "type": "page",
                "id": "p2",
                "fill": { "type": "solid", "color": bg },
                "root": root_b
            }
        ]
    })
}

fn find_chart_label_bboxes(
    compiled: &crate::CompiledDocument,
    page_idx: usize,
    chart_id: &str,
    want_target: &ChartTarget,
) -> Vec<[f32; 4]> {
    find_chart_label_texts(compiled, page_idx, chart_id, want_target)
        .into_iter()
        .map(|(text, x, y, sz, anchor)| {
            let est_w = (text.chars().count().max(1) as f32) * sz * 0.62;
            let (x0, x1) = match anchor {
                crate::charts::ChartTextAnchor::Start => (x, x + est_w),
                crate::charts::ChartTextAnchor::Middle => (x - 0.5 * est_w, x + 0.5 * est_w),
                crate::charts::ChartTextAnchor::End => (x - est_w, x),
            };
            [x0, y - sz, x1, y + sz * 0.35]
        })
        .collect()
}

fn validate_chart_ov_for_test(
    compiled: &crate::CompiledDocument,
    page_idx: usize,
    node_id: &str,
    state: &FrameState,
) -> ValidatedChartOverrides {
    let page = &compiled.doc().pages[page_idx];
    let vf = validate_frame_state(
        compiled.doc(),
        page_idx,
        (
            f64::from(page.size.width().get()),
            f64::from(page.size.height().get()),
        ),
        state,
    )
    .unwrap();
    let nid = *page.node_by_element_id.get(node_id).unwrap();
    vf.chart_overrides.get(&nid).cloned().unwrap_or_default()
}

#[test]
fn spec8_scenario1_stacked_bars_seam_free_light_dark_dimmed_diverging_and_moving_seams() {
    use crate::compiler::emit::raster::morph_chart_split::{SplitAxisMode, SplitDirection};

    let fonts = latin_fonts();
    let images = ImageAssets::new();

    // (a) Vertical stackedTimelineBars: 3 equal segments [33, 33, 33] force fractional 1/3 Y seams.
    //     Test both light (#ffffff) and dark (#0f172a) backgrounds, opaque (1.0) and dimmed (0.25),
    //     plus heterogeneous per-segment highlight opacity (seg 0 = 1.0, peers = 0.25).
    for bg in ["#ffffff", "#0f172a"] {
        let bar_color = if bg == "#ffffff" {
            "#1d4ed8"
        } else {
            "#facc15"
        };
        let root_a = json!({
            "type": "box",
            "width": 320.0,
            "height": 200.0,
            "child": {
                "type": "chart",
                "id": "st",
                "spec": {
                    "type": "timelineBars",
                    "categories": ["Q1", "Q2"],
                    "values": [99.0, 99.0],
                    "actualColor": bar_color,
                    "yLim": [0.0, 120.0],
                    "showValues": false,
                    "gridlines": "hidden",
                    "legendLoc": "none"
                }
            }
        });
        let root_b = json!({
            "type": "box",
            "width": 320.0,
            "height": 200.0,
            "child": {
                "type": "chart",
                "id": "st",
                "spec": {
                    "type": "stackedTimelineBars",
                    "categories": ["Q1", "Q2"],
                    "series": [
                        { "name": "S1", "values": [33.0, 20.0], "color": bar_color },
                        { "name": "S2", "values": [33.0, 40.0], "color": bar_color },
                        { "name": "S3", "values": [33.0, 39.0], "color": bar_color }
                    ],
                    "yLim": [0.0, 120.0],
                    "showTotals": false,
                    "gridlines": "hidden",
                    "legendLoc": "none"
                }
            }
        });
        let doc = two_page_doc_bg(320.0, 200.0, bg, root_a, root_b);
        let compiled = compile(&doc.to_string(), &fonts, &images).unwrap();
        assert!(!compiled.has_errors(), "{:?}", compiled.diagnostics());

        let plan = extract_split_plan_for_test(&compiled, 0, 1, "st", None, None);
        assert_eq!(plan.groups.len(), 2);
        assert_eq!(plan.groups[0].direction, SplitDirection::Split);
        assert_eq!(plan.groups[0].axis_mode, SplitAxisMode::Axis1ParentGroup);
        assert_plan_slices_sat_disjoint(&plan);

        // Non-integer scale 1.5 guarantees fractional pixel seam rows inside the bar.
        let opts = RasterOptions {
            size: RasterSize::Scale { scale: 1.5 },
        };
        let mut sess = compiled.raster_session(&opts).unwrap();
        let bar_rect =
            find_chart_target_rect(&compiled, 0, "st", &ChartTarget::Bar { category_index: 0 });
        let ix0 = ((bar_rect.x().get() + 3.0) * 1.5).ceil() as u32;
        let ix1 = ((bar_rect.x().get() + bar_rect.width().get() - 3.0) * 1.5).floor() as u32;
        let iy0 = ((bar_rect.y().get() + 3.0) * 1.5).ceil() as u32;
        let iy1 = ((bar_rect.y().get() + bar_rect.height().get() - 3.0) * 1.5).floor() as u32;
        assert!(ix1 > ix0 + 4 && iy1 > iy0 + 20);

        // Opaque 1.0: p=0.005 Split and p=0.995 Merge must have ZERO hairline cracks across interior seams.
        let ref_a = sess.render_frame(&page_id("p1"), None).unwrap();
        for p in [0.005_f32, 0.25, 0.5, 0.75, 0.90, 0.995] {
            let f_split = sess
                .render_transition(&page_id("p1"), &page_id("p2"), &morph_only_spec(p))
                .unwrap();
            assert_all_opaque(&f_split);
            let f_merge = sess
                .render_transition(&page_id("p2"), &page_id("p1"), &morph_only_spec(1.0 - p))
                .unwrap();
            assert_all_opaque(&f_merge);
            if (p - 0.005).abs() < 1e-6 {
                let (max_d_s, sx, sy, ps, pr) =
                    max_channel_diff_in_rect(&f_split, &ref_a, ix0, iy0, ix1, iy1);
                assert!(
                    max_d_s <= 2,
                    "opaque Split p=0.005 hairline crack on {bg} at ({sx},{sy}): {ps:?} vs {pr:?}"
                );
                let (max_d_m, mx, my, pm, pr2) =
                    max_channel_diff_in_rect(&f_merge, &ref_a, ix0, iy0, ix1, iy1);
                assert!(
                    max_d_m <= 2,
                    "opaque Merge p=0.995 hairline crack on {bg} at ({mx},{my}): {pm:?} vs {pr2:?}"
                );
            }
        }

        // Dimmed uniform 0.25 opacity: uniform-opacity hoisting eliminates seam cracks & double-darkening.
        let dim_state = FrameState {
            overrides: vec![TargetOverride {
                target: FrameTarget::ChartRole {
                    id: "st".to_owned(),
                    role: ChartRole::Data,
                },
                opacity: Some(0.25),
                transform: None,
                wipe: None,
                stroke_reveal: None,
            }],
            emphasis_boxes: Vec::new(),
            spotlight: None,
            camera: None,
        };
        let ref_dim = sess.render_frame(&page_id("p1"), Some(&dim_state)).unwrap();
        let dim_split_005 = sess
            .render_transition(
                &page_id("p1"),
                &page_id("p2"),
                &TransitionSpec {
                    kind: TransitionKind::Morph {
                        exclude: Vec::new(),
                        pairs: Vec::new(),
                    },
                    progress: 0.005,
                    from_state: Some(dim_state.clone()),
                    to_state: Some(dim_state.clone()),
                },
            )
            .unwrap();
        let (max_d_dim, dx, dy, p_dim, p_ref) =
            max_channel_diff_in_rect(&dim_split_005, &ref_dim, ix0, iy0, ix1, iy1);
        assert!(
            max_d_dim <= 2,
            "dimmed 0.25 Split p=0.005 seam artifact on {bg} at ({dx},{dy}): {p_dim:?} vs {p_ref:?}"
        );

        // Heterogeneous child opacity: seg 0 = 1.0, seg 1 & 2 = 0.25.
        let hetero_to = FrameState {
            overrides: vec![
                TargetOverride {
                    target: FrameTarget::ChartRole {
                        id: "st".to_owned(),
                        role: ChartRole::Data,
                    },
                    opacity: Some(0.25),
                    transform: None,
                    wipe: None,
                    stroke_reveal: None,
                },
                TargetOverride {
                    target: FrameTarget::Chart {
                        id: "st".to_owned(),
                        target: ChartTarget::StackedSegment {
                            category_index: 0,
                            series_index: 0,
                        },
                        part: None,
                    },
                    opacity: Some(1.0),
                    transform: None,
                    wipe: None,
                    stroke_reveal: None,
                },
            ],
            emphasis_boxes: Vec::new(),
            spotlight: None,
            camera: None,
        };
        let hetero_005 = sess
            .render_transition(
                &page_id("p1"),
                &page_id("p2"),
                &TransitionSpec {
                    kind: TransitionKind::Morph {
                        exclude: Vec::new(),
                        pairs: Vec::new(),
                    },
                    progress: 0.005,
                    from_state: None,
                    to_state: Some(hetero_to),
                },
            )
            .unwrap();
        let (max_d_het, hx, hy, p_het, p_ref_h) =
            max_channel_diff_in_rect(&hetero_005, &ref_a, ix0, iy0, ix1, iy1);
        assert!(
            max_d_het <= 3,
            "heterogeneous Split p=0.005 hairline crack on {bg} at ({hx},{hy}): {p_het:?} vs {p_ref_h:?}"
        );
    }

    // (b) Horizontal sibling pair (`horizontalBars <-> stackedHorizontalBars`), light + dark,
    //     with sum(segments) != bar_value AND N == 1 degenerate stack.
    let h_root_a = json!({
        "type": "box",
        "width": 320.0,
        "height": 200.0,
        "child": {
            "type": "chart",
            "id": "hst",
            "spec": {
                "type": "horizontalBars",
                "categories": ["Alpha", "Beta"],
                "values": [100.0, 80.0],
                "barColor": "#1d4ed8",
                "xLim": [0.0, 160.0],
                "showValues": false,
                "gridlines": "hidden",
                "legendLoc": "none"
            }
        }
    });
    let h_root_b = json!({
        "type": "box",
        "width": 320.0,
        "height": 200.0,
        "child": {
            "type": "chart",
            "id": "hst",
            "spec": {
                "type": "stackedHorizontalBars",
                "categories": ["Alpha", "Beta"],
                "series": [
                    { "name": "S1", "values": [20.0, 50.0], "color": "#1d4ed8" },
                    { "name": "S2", "values": [40.0, 0.0], "color": "#1d4ed8" },
                    { "name": "S3", "values": [15.0, 0.0], "color": "#1d4ed8" }
                ],
                "xLim": [0.0, 160.0],
                "showTotals": false,
                "gridlines": "hidden",
                "legendLoc": "none"
            }
        }
    });
    let h_comp = compile(
        &two_page_doc(320.0, 200.0, h_root_a, h_root_b).to_string(),
        &fonts,
        &images,
    )
    .unwrap();
    assert!(!h_comp.has_errors(), "{:?}", h_comp.diagnostics());
    let h_plan = extract_split_plan_for_test(&h_comp, 0, 1, "hst", None, None);
    assert_eq!(h_plan.groups.len(), 2);
    // Alpha: sum(segments)=75 != bar_value=100 -> 3 slices tiling full parent width; Beta: N==1 degenerate.
    let (alpha_pr, alpha_slices, _) = expect_rect_plan(&h_plan.groups[0].geometry);
    assert_eq!(alpha_slices.len(), 3);
    let alpha_width_sum: f64 = alpha_slices.iter().map(|s| s.start_rect.width()).sum();
    assert!(
        (alpha_width_sum - alpha_pr.width()).abs() < 1e-6,
        "sum(segments) != bar_value must still normalize to exact parent width"
    );
    let (_, beta_slices, _) = expect_rect_plan(&h_plan.groups[1].geometry);
    assert_eq!(
        beta_slices.len(),
        1,
        "Beta must exercise N==1 degenerate fast path"
    );
    assert_plan_slices_sat_disjoint(&h_plan);

    let mut h_sess = h_comp
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.5 },
        })
        .unwrap();
    let h_ref_a = h_sess.render_frame(&page_id("p1"), None).unwrap();
    let h_s005 = h_sess
        .render_transition(&page_id("p1"), &page_id("p2"), &morph_only_spec(0.005))
        .unwrap();
    let h_bar0 = find_chart_target_rect(&h_comp, 0, "hst", &ChartTarget::Bar { category_index: 0 });
    let (h_diff, hx, hy, hp, hr) = max_channel_diff_in_rect(
        &h_s005,
        &h_ref_a,
        ((h_bar0.x().get() + 3.0) * 1.5).ceil() as u32,
        ((h_bar0.y().get() + 3.0) * 1.5).ceil() as u32,
        ((h_bar0.x().get() + h_bar0.width().get() - 3.0) * 1.5).floor() as u32,
        ((h_bar0.y().get() + h_bar0.height().get() - 3.0) * 1.5).floor() as u32,
    );
    assert!(
        h_diff <= 2,
        "horizontal Split p=0.005 seam crack at ({hx},{hy}): {hp:?} vs {hr:?}"
    );
    // N == 1 + N == 3 exact Split(0.5) == Merge(0.5) symmetry:
    let h_split_05 = h_sess
        .render_transition(&page_id("p1"), &page_id("p2"), &morph_only_spec(0.5))
        .unwrap();
    let h_merge_05 = h_sess
        .render_transition(&page_id("p2"), &page_id("p1"), &morph_only_spec(0.5))
        .unwrap();
    assert_eq!(h_split_05.pixels(), h_merge_05.pixels());

    // Dark-background dimmed (0.25) horizontal sibling pair seam-free verification.
    let h_dark_a = json!({
        "type": "box",
        "width": 320.0,
        "height": 200.0,
        "child": {
            "type": "chart",
            "id": "hstd",
            "spec": {
                "type": "horizontalBars",
                "categories": ["Alpha"],
                "values": [99.0],
                "barColor": "#facc15",
                "xLim": [0.0, 120.0],
                "showValues": false,
                "gridlines": "hidden",
                "legendLoc": "none"
            }
        }
    });
    let h_dark_b = json!({
        "type": "box",
        "width": 320.0,
        "height": 200.0,
        "child": {
            "type": "chart",
            "id": "hstd",
            "spec": {
                "type": "stackedHorizontalBars",
                "categories": ["Alpha"],
                "series": [
                    { "name": "S1", "values": [33.0], "color": "#facc15" },
                    { "name": "S2", "values": [33.0], "color": "#facc15" },
                    { "name": "S3", "values": [33.0], "color": "#facc15" }
                ],
                "xLim": [0.0, 120.0],
                "showTotals": false,
                "gridlines": "hidden",
                "legendLoc": "none"
            }
        }
    });
    let h_dark_comp = compile(
        &two_page_doc_bg(320.0, 200.0, "#0f172a", h_dark_a, h_dark_b).to_string(),
        &fonts,
        &images,
    )
    .unwrap();
    let mut h_dark_sess = h_dark_comp
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.5 },
        })
        .unwrap();
    let h_dim_state = FrameState {
        overrides: vec![TargetOverride {
            target: FrameTarget::ChartRole {
                id: "hstd".to_owned(),
                role: ChartRole::Data,
            },
            opacity: Some(0.25),
            transform: None,
            wipe: None,
            stroke_reveal: None,
        }],
        emphasis_boxes: Vec::new(),
        spotlight: None,
        camera: None,
    };
    let h_dark_ref = h_dark_sess
        .render_frame(&page_id("p1"), Some(&h_dim_state))
        .unwrap();
    let h_dark_005 = h_dark_sess
        .render_transition(
            &page_id("p1"),
            &page_id("p2"),
            &TransitionSpec {
                kind: TransitionKind::Morph {
                    exclude: Vec::new(),
                    pairs: Vec::new(),
                },
                progress: 0.005,
                from_state: Some(h_dim_state.clone()),
                to_state: Some(h_dim_state),
            },
        )
        .unwrap();
    let hd_bar = find_chart_target_rect(
        &h_dark_comp,
        0,
        "hstd",
        &ChartTarget::Bar { category_index: 0 },
    );
    let (hd_diff, hdx, hdy, hdp, hdr) = max_channel_diff_in_rect(
        &h_dark_005,
        &h_dark_ref,
        ((hd_bar.x().get() + 3.0) * 1.5).ceil() as u32,
        ((hd_bar.y().get() + 3.0) * 1.5).ceil() as u32,
        ((hd_bar.x().get() + hd_bar.width().get() - 3.0) * 1.5).floor() as u32,
        ((hd_bar.y().get() + hd_bar.height().get() - 3.0) * 1.5).floor() as u32,
    );
    assert!(
        hd_diff <= 2,
        "dark dimmed horizontal Split p=0.005 seam artifact at ({hdx},{hdy}): {hdp:?} vs {hdr:?}"
    );

    // (c) Diverging positive+negative stacked bars + f0d73ac moving-seam separator tracking.
    let div_a = json!({
        "type": "box",
        "width": 320.0,
        "height": 220.0,
        "child": {
            "type": "chart",
            "id": "divst",
            "spec": {
                "type": "timelineBars",
                "categories": ["Q1", "Q2"],
                "values": [30.0, 120.0],
                "actualColor": "#1d4ed8",
                "yLim": [-50.0, 140.0],
                "showValues": false,
                "gridlines": "hidden",
                "legendLoc": "none"
            }
        }
    });
    let div_b = json!({
        "type": "box",
        "width": 320.0,
        "height": 220.0,
        "child": {
            "type": "chart",
            "id": "divst",
            "spec": {
                "type": "stackedTimelineBars",
                "categories": ["Q1", "Q2"],
                "series": [
                    { "name": "Pos", "values": [60.0, 30.0], "color": "#1d4ed8" },
                    { "name": "Neg", "values": [-30.0, 30.0], "color": "#1d4ed8" }
                ],
                "yLim": [-50.0, 140.0],
                "showTotals": false,
                "gridlines": "hidden",
                "legendLoc": "none"
            }
        }
    });
    let div_comp = compile(
        &two_page_doc(320.0, 220.0, div_a, div_b).to_string(),
        &fonts,
        &images,
    )
    .unwrap();
    assert!(!div_comp.has_errors(), "{:?}", div_comp.diagnostics());
    let div_plan = extract_split_plan_for_test(&div_comp, 0, 1, "divst", None, None);
    assert_eq!(div_plan.groups.len(), 2);
    assert_plan_slices_sat_disjoint(&div_plan);

    // Check Q2's moving-seam white separator line at p = 0.90 (Split) vs p = 0.10 (Merge):
    // In Q2, parent bar is [0..120], stacked segments are [0..30] & [30..60], so seam moves
    // downward from y(60) at p=0 toward y(30) at p=1!
    let (_, q2_slices, _) = expect_rect_plan(&div_plan.groups[1].geometry);
    assert_eq!(q2_slices.len(), 2);
    let seam_start_y = q2_slices[0].start_rect.y1.min(q2_slices[1].start_rect.y1);
    let seam_end_y = q2_slices[0].target_rect.y1.min(q2_slices[1].target_rect.y1);
    assert!(
        (seam_end_y - seam_start_y).abs() > 8.0,
        "Q2 seam must move significantly ({seam_start_y} -> {seam_end_y})"
    );
    let mut div_sess = div_comp
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 2.0 },
        })
        .unwrap();
    let f_div_050 = div_sess
        .render_transition(&page_id("p1"), &page_id("p2"), &morph_only_spec(0.5))
        .unwrap();
    let f_div_090 = div_sess
        .render_transition(&page_id("p1"), &page_id("p2"), &morph_only_spec(0.90))
        .unwrap();
    let f_div_merge_010 = div_sess
        .render_transition(&page_id("p2"), &page_id("p1"), &morph_only_spec(0.10))
        .unwrap();

    let bar_mid_x =
        ((q2_slices[0].target_rect.x0 + q2_slices[0].target_rect.x1) * 0.5 * 2.0).round() as u32;
    let moved_y_px = ((seam_start_y + (seam_end_y - seam_start_y) * 0.90) * 2.0).round() as u32;
    let end_y_px = (seam_end_y * 2.0).round() as u32;
    let is_light_seam = |px: [u8; 4]| px[0] > 45 && px[1] > 95;
    // At p=0.50, separator is invisible inside the blue bar.
    let seam_at_050 = count_pixels_in_rect(
        &f_div_050,
        bar_mid_x - 4,
        moved_y_px.saturating_sub(2),
        bar_mid_x + 4,
        moved_y_px + 2,
        is_light_seam,
    );
    assert_eq!(seam_at_050, 0, "separator must be invisible at p=0.50");
    // At p=0.90 Split & p=0.10 Merge, separator tracks the moving seam (NOT resting end_y_px!).
    let seam_at_moved_split = count_pixels_in_rect(
        &f_div_090,
        bar_mid_x - 4,
        moved_y_px.saturating_sub(2),
        bar_mid_x + 4,
        moved_y_px + 2,
        is_light_seam,
    );
    let seam_at_moved_merge = count_pixels_in_rect(
        &f_div_merge_010,
        bar_mid_x - 4,
        moved_y_px.saturating_sub(2),
        bar_mid_x + 4,
        moved_y_px + 2,
        is_light_seam,
    );
    assert!(
        seam_at_moved_split > 0 && seam_at_moved_merge > 0,
        "moving seam separator must paint at interpolated seam y={moved_y_px} (split={seam_at_moved_split}, merge={seam_at_moved_merge}, resting_y={end_y_px})"
    );
}

#[test]
fn spec8_scenario2_stack_total_label_ticking_and_line_overlay_backdrop_expansion() {
    let fonts = latin_fonts();
    let images = ImageAssets::new();

    // (a) $100M (weight 500) -> $140M (weight 600): live numeric ticking renders "$120M" at p=0.5
    //     without ghost double-labels, while matching-total $100M -> $100M does NOT shape any tick text.
    let make_pair = |stacked_vals: [f64; 2]| {
        let root_a = json!({
            "type": "box",
            "width": 320.0,
            "height": 200.0,
            "child": {
                "type": "chart",
                "id": "tot",
                "spec": {
                    "type": "timelineBars",
                    "categories": ["Q1"],
                    "values": [100.0],
                    "valueFmt": "${:,.0f}M",
                    "yLim": [0.0, 180.0],
                    "showValues": true,
                    "gridlines": "hidden",
                    "legendLoc": "none"
                }
            }
        });
        let root_b = json!({
            "type": "box",
            "width": 320.0,
            "height": 200.0,
            "child": {
                "type": "chart",
                "id": "tot",
                "spec": {
                    "type": "stackedTimelineBars",
                    "categories": ["Q1"],
                    "series": [
                        { "name": "A", "values": [stacked_vals[0]], "color": "#2563eb" },
                        { "name": "B", "values": [stacked_vals[1]], "color": "#16a34a" }
                    ],
                    "valueFmt": "${:,.0f}M",
                    "yLim": [0.0, 180.0],
                    "showTotals": true,
                    "gridlines": "hidden",
                    "legendLoc": "none"
                }
            }
        });
        compile(
            &two_page_doc(320.0, 200.0, root_a, root_b).to_string(),
            &fonts,
            &images,
        )
        .unwrap()
    };

    // Changing total: $100M -> $140M (live ticks "$120M" across weight 500 <-> 600).
    let comp_tick = make_pair([80.0, 60.0]);
    assert!(!comp_tick.has_errors(), "{:?}", comp_tick.diagnostics());
    let plan_tick = extract_split_plan_for_test(&comp_tick, 0, 1, "tot", None, None);
    assert_eq!(plan_tick.matched_companion_labels.len(), 1);
    assert!(plan_tick.tracked_parent_a.is_empty());

    let opts = RasterOptions {
        size: RasterSize::Scale { scale: 2.0 },
    };
    let mut sess_tick = comp_tick.raster_session(&opts).unwrap();
    let f_split_05 = sess_tick
        .render_transition(&page_id("p1"), &page_id("p2"), &morph_only_spec(0.5))
        .unwrap();
    let f_merge_05 = sess_tick
        .render_transition(&page_id("p2"), &page_id("p1"), &morph_only_spec(0.5))
        .unwrap();
    assert_all_opaque(&f_split_05);
    assert_eq!(
        f_split_05.pixels(),
        f_merge_05.pixels(),
        "Split(0.5) and Merge(0.5) with live DualStyleLive ticking must be bit-identical"
    );
    let (shaper_init, tick_entries) = sess_tick.tick_cache_stats();
    assert!(
        shaper_init && tick_entries >= 2,
        "DualStyleLive ticking across weight 500<->600 must shape '$120M' in both styles (got {tick_entries})"
    );

    // Compare against a control single-page bar chart at 120.0 ("$120M") at the exact same bar height:
    // label ink in the midpoint header band must align closely with "$120M" (NOT double-ghosted at 100 & 140).
    let ctrl_page = json!({
        "type": "box",
        "width": 320.0,
        "height": 200.0,
        "child": {
            "type": "chart",
            "id": "tot",
            "spec": {
                "type": "timelineBars",
                "categories": ["Q1"],
                "values": [120.0],
                "valueFmt": "${:,.0f}M",
                "yLim": [0.0, 180.0],
                "showValues": true,
                "gridlines": "hidden",
                "legendLoc": "none"
            }
        }
    });
    let comp_ctrl = compile(
        &two_page_doc(320.0, 200.0, ctrl_page.clone(), ctrl_page).to_string(),
        &fonts,
        &images,
    )
    .unwrap();
    let mut sess_ctrl = comp_ctrl.raster_session(&opts).unwrap();
    let f_ctrl = sess_ctrl.render_frame(&page_id("p1"), None).unwrap();
    let lbl_ctrl = find_chart_label_bboxes(
        &comp_ctrl,
        0,
        "tot",
        &ChartTarget::Bar { category_index: 0 },
    );
    assert_eq!(lbl_ctrl.len(), 1);
    let [lx0, ly0, lx1, ly1] = lbl_ctrl[0];
    let is_dark = |px: [u8; 4]| px[0] < 140 && px[1] < 140 && px[2] < 140;
    let mid_ink = count_pixels_in_rect(
        &f_split_05,
        ((lx0 - 4.0).max(0.0) * 2.0) as u32,
        ((ly0 - 4.0).max(0.0) * 2.0) as u32,
        ((lx1 + 4.0) * 2.0) as u32,
        ((ly1 + 4.0) * 2.0) as u32,
        is_dark,
    );
    let ctrl_ink = count_pixels_in_rect(
        &f_ctrl,
        ((lx0 - 4.0).max(0.0) * 2.0) as u32,
        ((ly0 - 4.0).max(0.0) * 2.0) as u32,
        ((lx1 + 4.0) * 2.0) as u32,
        ((ly1 + 4.0) * 2.0) as u32,
        is_dark,
    );
    assert!(
        mid_ink > 40 && (mid_ink as i32 - ctrl_ink as i32).abs() < (ctrl_ink as i32 / 2),
        "live ticked '$120M' ink ({mid_ink}) should match control '$120M' ink ({ctrl_ink})"
    );
    // Resting $100M label region (well below $120M) and resting $140M region (well above $120M) must have ZERO ghost ink!
    let lbl_a = find_chart_label_bboxes(
        &comp_tick,
        0,
        "tot",
        &ChartTarget::Bar { category_index: 0 },
    )[0];
    let lbl_b = find_chart_label_bboxes(
        &comp_tick,
        1,
        "tot",
        &ChartTarget::StackCategory { category_index: 0 },
    )[0];
    let ghost_above = count_pixels_in_rect(
        &f_split_05,
        (lbl_b[0] * 2.0) as u32,
        (lbl_b[1] * 2.0) as u32,
        (lbl_b[2] * 2.0) as u32,
        ((lbl_b[3] - 2.0).max(lbl_b[1]) * 2.0) as u32,
        is_dark,
    );
    assert_eq!(
        ghost_above, 0,
        "must not leave ghost '$140M' ink at resting top position (lbl_a={lbl_a:?}, lbl_b={lbl_b:?})"
    );

    // Matching total: $100M -> $100M must NOT invoke live tick shaper!
    let comp_same = make_pair([60.0, 40.0]);
    let mut sess_same = comp_same.raster_session(&opts).unwrap();
    let f_same = sess_same
        .render_transition(&page_id("p1"), &page_id("p2"), &morph_only_spec(0.5))
        .unwrap();
    assert_all_opaque(&f_same);
    let (_, same_tick_entries) = sess_same.tick_cache_stats();
    assert_eq!(
        same_tick_entries, 0,
        "unchanged total ($100M -> $100M) must not re-shape tick text"
    );

    // (b) `lineOverlay` companion Backdrop pairing + horizontal expansion around live ticked label:
    //     Put a `lineOverlay` crossing through the above-bar value label on page A (98) and
    //     through the above-stack total label on page B (1,240) so BOTH emit `ChartPart::Backdrop`.
    let mut bd_themes = chart_themes();
    bd_themes["light"]["chart"]["calloutFill"] = json!("#fde047");
    let bd_root_a = json!({
        "type": "box",
        "width": 360.0,
        "height": 220.0,
        "child": {
            "type": "chart",
            "id": "totbd",
            "spec": {
                "type": "timelineBars",
                "categories": ["Q1", "Q2", "Q3"],
                "values": [40.0, 98.0, 40.0],
                "valueFmt": "{:,.0f}",
                "yLim": [0.0, 140.0],
                "actualColor": "#2563eb",
                "showValues": true,
                "gridlines": "hidden",
                "legendLoc": "none",
                "marks": [{
                    "type": "lineOverlay",
                    "values": [105.0, 105.0, 105.0],
                    "axis": { "type": "primary" },
                    "marker": "none",
                    "color": "#dc2626"
                }]
            }
        }
    });
    let bd_root_b = json!({
        "type": "box",
        "width": 360.0,
        "height": 220.0,
        "child": {
            "type": "chart",
            "id": "totbd",
            "spec": {
                "type": "stackedTimelineBars",
                "categories": ["Q1", "Q2", "Q3"],
                "series": [
                    { "name": "A", "values": [200.0, 740.0, 200.0], "color": "#2563eb" },
                    { "name": "B", "values": [200.0, 500.0, 200.0], "color": "#16a34a" }
                ],
                "valueFmt": "{:,.0f}",
                "yLim": [0.0, 1800.0],
                "showTotals": true,
                "gridlines": "hidden",
                "legendLoc": "none",
                "marks": [{
                    "type": "lineOverlay",
                    "values": [1330.0, 1330.0, 1330.0],
                    "axis": { "type": "primary" },
                    "marker": "none",
                    "color": "#dc2626"
                }]
            }
        }
    });
    let bd_doc = json!({
        "defaultPageSize": { "width": 360.0, "height": 220.0 },
        "themes": bd_themes,
        "defaultTheme": "light",
        "pages": [
            { "type": "page", "id": "p1", "fill": { "type": "solid", "color": "#ffffff" }, "root": bd_root_a },
            { "type": "page", "id": "p2", "fill": { "type": "solid", "color": "#ffffff" }, "root": bd_root_b }
        ]
    });
    let comp_bd = compile(&bd_doc.to_string(), &fonts, &images).unwrap();
    assert!(!comp_bd.has_errors(), "{:?}", comp_bd.diagnostics());
    let bd_a = find_chart_part_rects(
        &comp_bd,
        0,
        "totbd",
        &ChartTarget::Bar { category_index: 1 },
        ChartPart::Backdrop,
    );
    let bd_b = find_chart_part_rects(
        &comp_bd,
        1,
        "totbd",
        &ChartTarget::StackCategory { category_index: 1 },
        ChartPart::Backdrop,
    );
    assert_eq!(bd_a.len(), 1, "page A Q2 bar label must emit Backdrop pill");
    assert_eq!(
        bd_b.len(),
        1,
        "page B Q2 stack total label must emit Backdrop pill"
    );
    let bd_plan = extract_split_plan_for_test(&comp_bd, 0, 1, "totbd", None, None);
    assert!(
        !bd_plan.matched_companion_backdrops.is_empty(),
        "companion Backdrop pair must be formed for Q2"
    );

    let mut sess_bd = comp_bd
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.0 },
        })
        .unwrap();
    // At p=0.8: lerp(98, 1240, 0.8) = 1011.6 -> "1,012" (5 chars, wider than linear lerp between "98" and "1,240"!).
    let f_bd_08 = sess_bd
        .render_transition(&page_id("p1"), &page_id("p2"), &morph_only_spec(0.8))
        .unwrap();
    let is_yellow = |px: [u8; 4]| px[0] > 180 && px[1] > 185 && px[2] < 130;
    let base_l = bd_a[0][0] + (bd_b[0][0] - bd_a[0][0]) * 0.8;
    let base_r = bd_a[0][2] + (bd_b[0][2] - bd_a[0][2]) * 0.8;
    let yt = (bd_a[0][1] + (bd_b[0][1] - bd_a[0][1]) * 0.8).floor() as u32;
    let yb = (bd_a[0][3] + (bd_b[0][3] - bd_a[0][3]) * 0.8).ceil() as u32;
    let ink_span = horizontal_ink_span(
        &f_bd_08,
        (base_l - 25.0).max(0.0) as u32,
        yt,
        (base_r + 25.0) as u32,
        yb,
        is_dark,
    )
    .expect("expected live ticked '1,012' dark ink");
    let pill_span = horizontal_ink_span(
        &f_bd_08,
        (base_l - 25.0).max(0.0) as u32,
        yt,
        (base_r + 25.0) as u32,
        yb,
        is_yellow,
    )
    .expect("expected yellow companion backdrop pill");
    assert!(
        pill_span.0 < ink_span.0 && pill_span.1 > ink_span.1,
        "companion backdrop pill {pill_span:?} must enclose live '1,012' ink {ink_span:?}"
    );
    let actual_w = f32::from((pill_span.1 - pill_span.0 + 1) as u16);
    let linear_w = base_r - base_l;
    assert!(
        actual_w > linear_w + 0.5,
        "companion backdrop pill width ({actual_w}px) must expand wider than linear lerp ({linear_w:.2}px)"
    );
    // Verify Merge(0.2) companion backdrop expansion is also active and encloses live ticked ink!
    let f_bd_merge_02 = sess_bd
        .render_transition(&page_id("p2"), &page_id("p1"), &morph_only_spec(0.2))
        .unwrap();
    let m_ink_span = horizontal_ink_span(
        &f_bd_merge_02,
        (base_l - 25.0).max(0.0) as u32,
        yt,
        (base_r + 25.0) as u32,
        yb,
        is_dark,
    )
    .expect("expected live ticked '1,012' dark ink on Merge(0.2)");
    let m_pill_span = horizontal_ink_span(
        &f_bd_merge_02,
        (base_l - 25.0).max(0.0) as u32,
        yt,
        (base_r + 25.0) as u32,
        yb,
        is_yellow,
    )
    .expect("expected yellow companion backdrop pill on Merge(0.2)");
    assert!(
        m_pill_span.0 < m_ink_span.0 && m_pill_span.1 > m_ink_span.1,
        "Merge(0.2) companion backdrop pill {m_pill_span:?} must enclose live '1,012' ink {m_ink_span:?}"
    );
}

#[test]
fn spec8_scenario3_grouped_bars_vertical_horizontal_diverging_and_edge_tracked_labels() {
    let fonts = latin_fonts();
    let images = ImageAssets::new();

    // (a) Vertical groupedBars with skewed 3-series [100, 10, 50] + diverging 2-series [+60, -40].
    let root_a = json!({
        "type": "box",
        "width": 340.0,
        "height": 220.0,
        "child": {
            "type": "chart",
            "id": "gb",
            "spec": {
                "type": "timelineBars",
                "categories": ["Skew", "Div"],
                "values": [80.0, 60.0],
                "actualColor": "#2563eb",
                "yLim": [-60.0, 120.0],
                "showValues": true,
                "gridlines": "hidden",
                "legendLoc": "none"
            }
        }
    });
    let root_b = json!({
        "type": "box",
        "width": 340.0,
        "height": 220.0,
        "child": {
            "type": "chart",
            "id": "gb",
            "spec": {
                "type": "groupedBars",
                "categories": ["Skew", "Div"],
                "series": [
                    { "name": "S1", "values": [100.0, 60.0], "color": "#2563eb" },
                    { "name": "S2", "values": [10.0, -40.0], "color": "#dc2626" },
                    { "name": "S3", "values": [50.0, 0.0], "color": "#16a34a" }
                ],
                "yLim": [-60.0, 120.0],
                "showValues": true,
                "gridlines": "hidden",
                "legendLoc": "none"
            }
        }
    });
    let comp = compile(
        &two_page_doc(340.0, 220.0, root_a, root_b).to_string(),
        &fonts,
        &images,
    )
    .unwrap();
    assert!(!comp.has_errors(), "{:?}", comp.diagnostics());
    let plan = extract_split_plan_for_test(&comp, 0, 1, "gb", None, None);
    assert_eq!(plan.groups.len(), 2);
    assert_plan_slices_sat_disjoint(&plan);

    // Skew (3 series): slices must be 3 equal-width vertical strips (W_R / 3, full parent height).
    let (skew_pr, skew_slices, skew_guil) = expect_rect_plan(&plan.groups[0].geometry);
    assert!(skew_guil);
    assert_eq!(skew_slices.len(), 3);
    for s in skew_slices {
        assert!(
            (s.start_rect.width() - skew_pr.width() / 3.0).abs() < 0.05,
            "groupedBars must slice on X into W_R/3 strips (got {} vs {})",
            s.start_rect.width(),
            skew_pr.width() / 3.0
        );
        assert!((s.start_rect.height() - skew_pr.height()).abs() < 1e-6);
    }

    // Div (diverging 2 non-zero bars [+60, -40]): must slice strictly on X (W_R / 2), NEVER Y!
    let (div_pr, div_slices, div_guil) = expect_rect_plan(&plan.groups[1].geometry);
    assert!(div_guil);
    assert_eq!(div_slices.len(), 2);
    for s in div_slices {
        assert!(
            (s.start_rect.width() - div_pr.width() / 2.0).abs() < 0.05,
            "diverging 2-series groupedBars must slice strictly on X (got {} vs {})",
            s.start_rect.width(),
            div_pr.width() / 2.0
        );
        assert!((s.start_rect.height() - div_pr.height()).abs() < 1e-6);
    }

    // Unmatched parent labels exit 0.0..0.30 (visible at 0.10, absent at 0.50);
    // unmatched child labels enter 0.70..1.0 tracking moving bar top edges.
    assert_eq!(plan.tracked_parent_a.len(), 2);
    assert_eq!(plan.tracked_child_b.len(), 5);
    let opts = RasterOptions {
        size: RasterSize::Scale { scale: 2.0 },
    };
    let mut sess = comp.raster_session(&opts).unwrap();
    let f_010 = sess
        .render_transition(&page_id("p1"), &page_id("p2"), &morph_only_spec(0.10))
        .unwrap();
    let f_050 = sess
        .render_transition(&page_id("p1"), &page_id("p2"), &morph_only_spec(0.50))
        .unwrap();
    let f_085 = sess
        .render_transition(&page_id("p1"), &page_id("p2"), &morph_only_spec(0.85))
        .unwrap();
    let f_merge_090 = sess
        .render_transition(&page_id("p2"), &page_id("p1"), &morph_only_spec(0.90))
        .unwrap();
    let f_merge_015 = sess
        .render_transition(&page_id("p2"), &page_id("p1"), &morph_only_spec(0.15))
        .unwrap();

    // Parent label "80" sits above Skew bar: visible at Split(0.10) & Merge(0.90), absent at p=0.50.
    let par_lbl =
        find_chart_label_bboxes(&comp, 0, "gb", &ChartTarget::Bar { category_index: 0 })[0];
    let is_neutral_dark = |px: [u8; 4]| {
        px[0] < 160
            && px[1] < 160
            && px[2] < 160
            && px[0].abs_diff(px[1]) < 30
            && px[1].abs_diff(px[2]) < 30
    };
    let par_010 = count_pixels_in_rect(
        &f_010,
        ((par_lbl[0] - 8.0) * 2.0) as u32,
        ((par_lbl[1] - 10.0) * 2.0) as u32,
        ((par_lbl[2] + 8.0) * 2.0) as u32,
        ((par_lbl[3] + 6.0) * 2.0) as u32,
        is_neutral_dark,
    );
    let par_m090 = count_pixels_in_rect(
        &f_merge_090,
        ((par_lbl[0] - 8.0) * 2.0) as u32,
        ((par_lbl[1] - 10.0) * 2.0) as u32,
        ((par_lbl[2] + 8.0) * 2.0) as u32,
        ((par_lbl[3] + 6.0) * 2.0) as u32,
        is_neutral_dark,
    );
    assert!(
        par_010 > 20 && par_m090 > 20,
        "parent label must be visible at Split(0.10)={par_010} and Merge(0.90)={par_m090}"
    );
    // Child S2 ("10") in Skew sits far lower than parent top (80): at p=0.50 invisible, at p=0.85 tracked above resting y.
    let child_s2_lbl = find_chart_label_bboxes(
        &comp,
        1,
        "gb",
        &ChartTarget::GroupedBar {
            category_index: 0,
            series_index: 1,
        },
    )[0];
    let s2_slice = skew_slices[1];
    let dy_085 = (s2_slice.start_rect.y0
        + (s2_slice.target_rect.y0 - s2_slice.start_rect.y0) * 0.85)
        - s2_slice.target_rect.y0;
    assert!(
        dy_085 < -4.0,
        "S2 bar top must still be well above its resting y at p=0.85 (dy={dy_085})"
    );
    let child_050 = count_pixels_in_rect(
        &f_050,
        ((child_s2_lbl[0] - 12.0) * 2.0) as u32,
        ((child_s2_lbl[1] + dy_085 as f32 - 8.0) * 2.0) as u32,
        ((child_s2_lbl[2] + 12.0) * 2.0) as u32,
        ((child_s2_lbl[3] + 4.0) * 2.0) as u32,
        is_neutral_dark,
    );
    assert_eq!(
        child_050, 0,
        "unmatched child label must be invisible at p=0.50"
    );
    let tracked_y0 = ((child_s2_lbl[1] + dy_085 as f32 - 3.0) * 2.0) as u32;
    let tracked_y1 = ((child_s2_lbl[3] + dy_085 as f32 + 3.0) * 2.0) as u32;
    let child_tracked_s = count_pixels_in_rect(
        &f_085,
        ((child_s2_lbl[0] - 10.0) * 2.0) as u32,
        tracked_y0,
        ((child_s2_lbl[2] + 10.0) * 2.0) as u32,
        tracked_y1,
        is_neutral_dark,
    );
    let child_tracked_m = count_pixels_in_rect(
        &f_merge_015,
        ((child_s2_lbl[0] - 10.0) * 2.0) as u32,
        tracked_y0,
        ((child_s2_lbl[2] + 10.0) * 2.0) as u32,
        tracked_y1,
        is_neutral_dark,
    );
    assert!(
        child_tracked_s > 10 && child_tracked_m > 10,
        "child S2 label must track its moving bar top edge (split={child_tracked_s}, merge={child_tracked_m})"
    );

    // (b) Horizontal sibling pair: horizontalBars <-> groupedHorizontalBars slices on Y into H_R / N.
    let gh_a = json!({
        "type": "box",
        "width": 340.0,
        "height": 220.0,
        "child": {
            "type": "chart",
            "id": "ghb",
            "spec": {
                "type": "horizontalBars",
                "categories": ["East", "West"],
                "values": [70.0, 50.0],
                "xLim": [-50.0, 100.0],
                "showValues": false,
                "gridlines": "hidden",
                "legendLoc": "none"
            }
        }
    });
    let gh_b = json!({
        "type": "box",
        "width": 340.0,
        "height": 220.0,
        "child": {
            "type": "chart",
            "id": "ghb",
            "spec": {
                "type": "groupedHorizontalBars",
                "categories": ["East", "West"],
                "series": [
                    { "name": "S1", "values": [80.0, 40.0], "color": "#2563eb" },
                    { "name": "S2", "values": [-30.0, 60.0], "color": "#dc2626" }
                ],
                "xLim": [-50.0, 100.0],
                "showValues": false,
                "gridlines": "hidden",
                "legendLoc": "none"
            }
        }
    });
    let gh_comp = compile(
        &two_page_doc(340.0, 220.0, gh_a, gh_b).to_string(),
        &fonts,
        &images,
    )
    .unwrap();
    assert!(!gh_comp.has_errors(), "{:?}", gh_comp.diagnostics());
    let gh_plan = extract_split_plan_for_test(&gh_comp, 0, 1, "ghb", None, None);
    assert_eq!(gh_plan.groups.len(), 2);
    assert_plan_slices_sat_disjoint(&gh_plan);
    for grp in &gh_plan.groups {
        let (parent_rect, slices, all_guillotine) = expect_rect_plan(&grp.geometry);
        assert!(all_guillotine);
        assert_eq!(slices.len(), 2);
        for s in slices {
            assert!(
                (s.start_rect.height() - parent_rect.height() / 2.0).abs() < 0.05,
                "groupedHorizontalBars must slice on Y into H_R/2 strips"
            );
            assert!((s.start_rect.width() - parent_rect.width()).abs() < 1e-6);
        }
    }
}

#[test]
fn spec8_scenario4_treemap_squarified_columns_cards_headers_and_ambiguity_guards() {
    let fonts = latin_fonts();
    let images = ImageAssets::new();

    // (a) Flat treemap -> groupedTreemap (Squarified): gapless p=0.005, SAT disjoint,
    //     TreemapGroup card gliding behind tiles in DataBackdropBody, companion headers.
    let tm_a = json!({
        "type": "box",
        "width": 360.0,
        "height": 220.0,
        "child": {
            "type": "chart",
            "id": "tm",
            "spec": {
                "type": "treemap",
                "tileLabels": "name",
                "items": [
                    { "label": "US", "value": 120.0, "color": "#2563eb" },
                    { "label": "EU", "value": 80.0, "color": "#16a34a" }
                ]
            }
        }
    });
    let tm_sq_b = json!({
        "type": "box",
        "width": 360.0,
        "height": 220.0,
        "child": {
            "type": "chart",
            "id": "tm",
            "spec": {
                "type": "groupedTreemap",
                "tiling": "squarified",
                "groupLabels": "name",
                "tileLabels": "name",
                "groups": [
                    {
                        "label": "US",
                        "color": "#2563eb",
                        "items": [
                            { "label": "Cloud", "value": 60.0, "color": "#2563eb" },
                            { "label": "OnPrem", "value": 35.0, "color": "#2563eb" },
                            { "label": "Edge", "value": 25.0, "color": "#2563eb" }
                        ]
                    },
                    {
                        "label": "EU",
                        "color": "#16a34a",
                        "items": [
                            { "label": "Core", "value": 50.0, "color": "#16a34a" },
                            { "label": "Services", "value": 30.0, "color": "#16a34a" }
                        ]
                    }
                ]
            }
        }
    });
    let sq_comp = compile(
        &two_page_doc(360.0, 220.0, tm_a.clone(), tm_sq_b).to_string(),
        &fonts,
        &images,
    )
    .unwrap();
    assert!(!sq_comp.has_errors(), "{:?}", sq_comp.diagnostics());
    let sq_plan = extract_split_plan_for_test(&sq_comp, 0, 1, "tm", None, None);
    assert_eq!(sq_plan.groups.len(), 2);
    assert_eq!(
        sq_plan.treemap_cards.len(),
        2,
        "Squarified groupedTreemap must pair 2 TreemapGroup cards"
    );
    assert_eq!(
        sq_plan.matched_companion_labels.len(),
        2,
        "flat treemap tile labels must pair with Squarified group headers"
    );
    assert_plan_slices_sat_disjoint(&sq_plan);

    let opts = RasterOptions {
        size: RasterSize::Scale { scale: 1.5 },
    };
    let mut sq_sess = sq_comp.raster_session(&opts).unwrap();
    let sq_ref_a = sq_sess.render_frame(&page_id("p1"), None).unwrap();
    let sq_005 = sq_sess
        .render_transition(&page_id("p1"), &page_id("p2"), &morph_only_spec(0.005))
        .unwrap();
    let sq_050 = sq_sess
        .render_transition(&page_id("p1"), &page_id("p2"), &morph_only_spec(0.5))
        .unwrap();
    let sq_090 = sq_sess
        .render_transition(&page_id("p1"), &page_id("p2"), &morph_only_spec(0.9))
        .unwrap();
    assert_all_opaque(&sq_005);
    assert_all_opaque(&sq_050);
    assert_all_opaque(&sq_090);

    // At p=0.005, tiles cover parent US tile gaplessly (check interior strip away from label text).
    let us_tile = find_chart_target_rect(
        &sq_comp,
        0,
        "tm",
        &ChartTarget::Tile {
            group_index: None,
            item_index: 0,
        },
    );
    let sx0 = ((us_tile.x().get() + 6.0) * 1.5).ceil() as u32;
    let sx1 = ((us_tile.x().get() + us_tile.width().get() - 6.0) * 1.5).floor() as u32;
    let sy0 = ((us_tile.y().get() + us_tile.height().get() * 0.6) * 1.5).ceil() as u32;
    let sy1 = ((us_tile.y().get() + us_tile.height().get() - 6.0) * 1.5).floor() as u32;
    let (max_d_sq, qx, qy, qp, qr) =
        max_channel_diff_in_rect(&sq_005, &sq_ref_a, sx0, sy0, sx1, sy1);
    assert!(
        max_d_sq <= 4,
        "Squarified treemap p=0.005 hairline crack at ({qx},{qy}): {qp:?} vs {qr:?}"
    );

    // At p=0.5, tiles remain strictly above the light-gray TreemapGroup card (#f3f4f6 fill,
    // #d1d5db border): verify visible light-gray card header & top border pixels in sq_050
    // (absent in sq_ref_a), proving render_split_treemap_card renders behind tiles.
    let (_, us_slices, _) = expect_rect_plan(&sq_plan.groups[0].geometry);
    let us_card = sq_plan.treemap_cards[0];
    let card_mid = crate::compiler::emit::raster::morph_chart_split::RectF64::lerp(
        us_card.parent_rect,
        us_card.card_rect,
        0.5,
    );
    let min_tile_y0_mid = us_slices
        .iter()
        .map(|s| {
            crate::compiler::emit::raster::morph_chart_split::RectF64::lerp(
                s.start_rect,
                s.target_rect,
                0.5,
            )
            .y0
        })
        .fold(f64::INFINITY, f64::min);
    assert!(
        card_mid.y0 + 3.0 < min_tile_y0_mid,
        "Squarified TreemapGroup card must expose header band above splitting tiles at p=0.5 (card_y0={:.2}, tile_y0={:.2})",
        card_mid.y0,
        min_tile_y0_mid
    );
    let hdr_x0 = (card_mid.center_x() * 1.5).ceil() as u32;
    let hdr_x1 = ((card_mid.x1 - 3.0) * 1.5).floor() as u32;
    let hdr_y0 = ((card_mid.y0 - 1.0).max(0.0) * 1.5).floor() as u32;
    let hdr_y1 = ((min_tile_y0_mid - 1.0) * 1.5).floor() as u32;
    let is_light_gray_card = |px: [u8; 4]| {
        px[0] >= 210
            && px[0] <= 253
            && px[1] >= 210
            && px[1] <= 253
            && px[2] >= 210
            && px[2] <= 253
            && px[0].abs_diff(px[2]) <= 12
    };
    let card_px_ref_a = count_pixels_in_rect(
        &sq_ref_a,
        hdr_x0,
        hdr_y0,
        hdr_x1,
        hdr_y1,
        is_light_gray_card,
    );
    let card_px_050 =
        count_pixels_in_rect(&sq_050, hdr_x0, hdr_y0, hdr_x1, hdr_y1, is_light_gray_card);
    assert_eq!(
        card_px_ref_a, 0,
        "sq_ref_a must have zero light-gray TreemapGroup card pixels in US tile header strip"
    );
    assert!(
        card_px_050 > 40,
        "sq_050 must render visible light-gray TreemapGroup card header/border pixels (got {card_px_050})"
    );
    let border_y1 = ((card_mid.y0 + 2.0) * 1.5).ceil() as u32;
    let is_card_border = |px: [u8; 4]| {
        px[0] >= 210
            && px[0] <= 246
            && px[1] >= 210
            && px[1] <= 246
            && px[2] >= 210
            && px[2] <= 248
            && px[0].abs_diff(px[2]) <= 12
    };
    let border_px_050 =
        count_pixels_in_rect(&sq_050, hdr_x0, hdr_y0, hdr_x1, border_y1, is_card_border);
    assert!(
        border_px_050 > 10,
        "sq_050 must render visible TreemapGroup top card border pixels (got {border_px_050})"
    );

    let s0_mid = crate::compiler::emit::raster::morph_chart_split::RectF64::lerp(
        us_slices[0].start_rect,
        us_slices[0].target_rect,
        0.5,
    );
    let tile_px = pixel_at(
        &sq_050,
        (s0_mid.center_x() * 1.5) as u32,
        ((s0_mid.y1 - 8.0) * 1.5) as u32,
    );
    assert!(
        tile_px[2] > 180 && tile_px[0] < 90,
        "splitting US tile must paint ABOVE TreemapGroup card at p=0.5 (got {tile_px:?})"
    );
    // Verify Squarified Split(p) == Merge(1-p) symmetry across dyadic progress values.
    for p in [0.25_f32, 0.5, 0.75] {
        let fs = sq_sess
            .render_transition(&page_id("p1"), &page_id("p2"), &morph_only_spec(p))
            .unwrap();
        let fm = sq_sess
            .render_transition(&page_id("p2"), &page_id("p1"), &morph_only_spec(1.0 - p))
            .unwrap();
        assert_eq!(
            fs.pixels(),
            fm.pixels(),
            "Squarified groupedTreemap Split({p}) must equal Merge({}) bit-for-bit",
            1.0 - p
        );
    }

    // (b) Flat treemap -> groupedTreemap (Columns with showGroupTotals: true):
    //     block 0 (header) pairs with flat tile label, block 1 (bottom total) fades cleanly;
    //     exact Split(p) == Merge(1-p) symmetry!
    let tm_col_b = json!({
        "type": "box",
        "width": 360.0,
        "height": 220.0,
        "child": {
            "type": "chart",
            "id": "tm",
            "spec": {
                "type": "groupedTreemap",
                "tiling": "columns",
                "groupLabels": "name",
                "showGroupTotals": true,
                "tileLabels": "name",
                "groups": [
                    {
                        "label": "US",
                        "color": "#2563eb",
                        "items": [
                            { "label": "Cloud", "value": 70.0, "color": "#2563eb" },
                            { "label": "OnPrem", "value": 50.0, "color": "#60a5fa" }
                        ]
                    },
                    {
                        "label": "EU",
                        "color": "#16a34a",
                        "items": [
                            { "label": "Core", "value": 50.0, "color": "#16a34a" },
                            { "label": "Services", "value": 30.0, "color": "#4ade80" }
                        ]
                    }
                ]
            }
        }
    });
    let col_comp = compile(
        &two_page_doc(360.0, 220.0, tm_a.clone(), tm_col_b).to_string(),
        &fonts,
        &images,
    )
    .unwrap();
    assert!(!col_comp.has_errors(), "{:?}", col_comp.diagnostics());
    let col_plan = extract_split_plan_for_test(&col_comp, 0, 1, "tm", None, None);
    assert_eq!(col_plan.groups.len(), 2);
    assert!(col_plan.treemap_cards.is_empty());
    assert_eq!(col_plan.matched_companion_labels.len(), 2);
    assert_plan_slices_sat_disjoint(&col_plan);

    let mut col_sess = col_comp.raster_session(&opts).unwrap();
    let col_us_lbls = find_chart_label_bboxes(
        &col_comp,
        1,
        "tm",
        &ChartTarget::TreemapGroup { group_index: 0 },
    );
    assert_eq!(
        col_us_lbls.len(),
        2,
        "Columns groupedTreemap(showGroupTotals: true) must emit [header, bottom_total] blocks"
    );
    assert!(
        col_us_lbls[0][1] < col_us_lbls[1][1],
        "block 0 header ({:?}) must sit above block 1 bottom total ({:?})",
        col_us_lbls[0],
        col_us_lbls[1]
    );
    let col_lbl_a = find_chart_label_bboxes(
        &col_comp,
        0,
        "tm",
        &ChartTarget::Tile {
            group_index: None,
            item_index: 0,
        },
    )[0];
    let col_050 = col_sess
        .render_transition(&page_id("p1"), &page_id("p2"), &morph_only_spec(0.5))
        .unwrap();
    let col_090 = col_sess
        .render_transition(&page_id("p1"), &page_id("p2"), &morph_only_spec(0.9))
        .unwrap();
    let is_col_text_ink = |px: [u8; 4]| {
        let is_white = px[0] > 238 && px[1] > 238 && px[2] > 238;
        let is_us_blue = px[0] < 55 && px[1] > 80 && px[1] < 120 && px[2] > 215;
        let is_onprem_blue = px[0] > 80 && px[0] < 115 && px[1] > 145 && px[1] < 185 && px[2] > 235;
        !is_white && !is_us_blue && !is_onprem_blue
    };
    let is_dark_label = |px: [u8; 4]| {
        px[0] < 190
            && px[1] < 190
            && px[2] < 190
            && px[0].abs_diff(px[1]) < 35
            && px[1].abs_diff(px[2]) < 35
    };
    // Paired block 0 (header) glides from col_lbl_a -> col_us_lbls[0]: visible ink at p=0.5 and p=0.9!
    let hdr_050_ink = count_pixels_in_rect(
        &col_050,
        ((0.5 * (col_lbl_a[0] + col_us_lbls[0][0]) - 4.0).max(0.0) * 1.5) as u32,
        ((0.5 * (col_lbl_a[1] + col_us_lbls[0][1]) - 4.0).max(0.0) * 1.5) as u32,
        ((0.5 * (col_lbl_a[2] + col_us_lbls[0][2]) + 4.0) * 1.5) as u32,
        ((0.5 * (col_lbl_a[3] + col_us_lbls[0][3]) + 4.0) * 1.5) as u32,
        is_col_text_ink,
    );
    let hdr_090_ink = count_pixels_in_rect(
        &col_090,
        ((col_us_lbls[0][0] - 4.0).max(0.0) * 1.5) as u32,
        ((col_us_lbls[0][1] - 4.0).max(0.0) * 1.5) as u32,
        ((col_us_lbls[0][2] + 4.0) * 1.5) as u32,
        ((col_us_lbls[0][3] + 4.0) * 1.5) as u32,
        is_dark_label,
    );
    assert!(
        hdr_050_ink > 15 && hdr_090_ink > 15,
        "Columns block 0 header must render visible ink at p=0.5 ({hdr_050_ink}) and p=0.9 ({hdr_090_ink})"
    );
    // Unpaired excess block 1 (bottom-strip total) fades in cleanly via FullAnchored at p=0.5 and p=0.9!
    let bot_050_ink = count_pixels_in_rect(
        &col_050,
        ((col_us_lbls[1][0] - 4.0).max(0.0) * 1.5) as u32,
        ((col_us_lbls[1][1] - 4.0).max(0.0) * 1.5) as u32,
        ((col_us_lbls[1][2] + 4.0) * 1.5) as u32,
        ((col_us_lbls[1][3] + 4.0) * 1.5) as u32,
        is_col_text_ink,
    );
    let bot_090_ink = count_pixels_in_rect(
        &col_090,
        ((col_us_lbls[1][0] - 4.0).max(0.0) * 1.5) as u32,
        ((col_us_lbls[1][1] - 4.0).max(0.0) * 1.5) as u32,
        ((col_us_lbls[1][2] + 4.0) * 1.5) as u32,
        ((col_us_lbls[1][3] + 4.0) * 1.5) as u32,
        is_dark_label,
    );
    assert!(
        bot_050_ink > 15 && bot_090_ink > 20,
        "Columns block 1 bottom-strip total must fade in with visible ink at p=0.5 ({bot_050_ink}) and p=0.9 ({bot_090_ink})"
    );
    // Sanity check: adjacent empty area of the bottom strip stays blank at p=0.9.
    let bot_blank = count_pixels_in_rect(
        &col_090,
        ((col_us_lbls[1][2] + 20.0) * 1.5) as u32,
        ((col_us_lbls[1][1] - 2.0).max(0.0) * 1.5) as u32,
        ((col_us_lbls[1][2] + 40.0) * 1.5) as u32,
        ((col_us_lbls[1][3] + 2.0) * 1.5) as u32,
        is_dark_label,
    );
    assert_eq!(
        bot_blank, 0,
        "empty region of Columns bottom strip must have zero spurious ink"
    );

    for p in [0.25_f32, 0.5, 0.75] {
        let fs = col_sess
            .render_transition(&page_id("p1"), &page_id("p2"), &morph_only_spec(p))
            .unwrap();
        let fm = col_sess
            .render_transition(&page_id("p2"), &page_id("p1"), &morph_only_spec(1.0 - p))
            .unwrap();
        assert_eq!(
            fs.pixels(),
            fm.pixels(),
            "Columns groupedTreemap Split({p}) must equal Merge({}) bit-for-bit",
            1.0 - p
        );
    }

    // (c) Ambiguous duplicate group names ["US", "US"] rejected cleanly without guessing;
    //     intra-group duplicate tile labels ["Other", "Other"] inside unique "EU" STILL split!
    let tm_dup_b = json!({
        "type": "box",
        "width": 360.0,
        "height": 220.0,
        "child": {
            "type": "chart",
            "id": "tm",
            "spec": {
                "type": "groupedTreemap",
                "tiling": "squarified",
                "groupLabels": "name",
                "tileLabels": "none",
                "groups": [
                    {
                        "label": "US",
                        "items": [{ "label": "A", "value": 60.0 }]
                    },
                    {
                        "label": "US",
                        "items": [{ "label": "B", "value": 60.0 }]
                    },
                    {
                        "label": "EU",
                        "items": [
                            { "label": "Other", "value": 40.0 },
                            { "label": "Other", "value": 40.0 }
                        ]
                    }
                ]
            }
        }
    });
    let dup_comp = compile(
        &two_page_doc(360.0, 220.0, tm_a, tm_dup_b).to_string(),
        &fonts,
        &images,
    )
    .unwrap();
    assert!(!dup_comp.has_errors(), "{:?}", dup_comp.diagnostics());
    let dup_plan = extract_split_plan_for_test(&dup_comp, 0, 1, "tm", None, None);
    assert_eq!(
        dup_plan.groups.len(),
        1,
        "duplicate group 'US' must be rejected while unique 'EU' with duplicate child labels splits"
    );
    let (_, eu_slices, _) = expect_rect_plan(&dup_plan.groups[0].geometry);
    assert_eq!(
        eu_slices.len(),
        2,
        "both duplicate-labeled child tiles inside unique 'EU' must split cleanly"
    );
}

#[test]
fn spec8_scenario5_axis2_series_over_time_fallback_and_axis1_precedence() {
    use crate::compiler::emit::raster::morph_chart_split::SplitAxisMode;

    let fonts = latin_fonts();
    let images = ImageAssets::new();

    // (a) Pure Axis 2 series-over-time: timelineBars(["Enterprise", "SMB"]) ->
    //     stackedTimelineBars(categories: ["Q1".."Q4"], series: ["Enterprise", "SMB"]).
    let a2_bars_a = json!({
        "type": "box",
        "width": 340.0,
        "height": 220.0,
        "child": {
            "type": "chart",
            "id": "a2",
            "spec": {
                "type": "timelineBars",
                "categories": ["Enterprise", "SMB"],
                "values": [200.0, 120.0],
                "showValues": true,
                "gridlines": "hidden",
                "legendLoc": "none"
            }
        }
    });
    let a2_bars_b = json!({
        "type": "box",
        "width": 340.0,
        "height": 220.0,
        "child": {
            "type": "chart",
            "id": "a2",
            "spec": {
                "type": "stackedTimelineBars",
                "categories": ["Q1", "Q2", "Q3", "Q4"],
                "series": [
                    { "name": "Enterprise", "values": [40.0, 50.0, 55.0, 55.0], "color": "#2563eb" },
                    { "name": "SMB", "values": [25.0, 30.0, 35.0, 30.0], "color": "#16a34a" }
                ],
                "showTotals": false,
                "gridlines": "hidden",
                "legendLoc": "none"
            }
        }
    });
    let a2_comp = compile(
        &two_page_doc(340.0, 220.0, a2_bars_a.clone(), a2_bars_b).to_string(),
        &fonts,
        &images,
    )
    .unwrap();
    assert!(!a2_comp.has_errors(), "{:?}", a2_comp.diagnostics());
    let a2_plan = extract_split_plan_for_test(&a2_comp, 0, 1, "a2", None, None);
    assert_eq!(a2_plan.groups.len(), 2);
    for grp in &a2_plan.groups {
        assert_eq!(grp.axis_mode, SplitAxisMode::Axis2SeriesExpansion);
        let (parent_rect, slices, all_guillotine) = expect_rect_plan(&grp.geometry);
        assert!(all_guillotine);
        assert_eq!(slices.len(), 4);
        // Must slice along X into 4 vertical strips spanning full parent height!
        for s in slices {
            assert!((s.start_rect.height() - parent_rect.height()).abs() < 1e-6);
            assert!(s.start_rect.width() < parent_rect.width() * 0.5);
        }
    }
    assert_plan_slices_sat_disjoint(&a2_plan);
    // Verify Axis 2 Split(p) == Merge(1-p) symmetry AND flat treemap -> groupedBars Axis 2!
    let mut a2_sess = a2_comp
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.5 },
        })
        .unwrap();
    for p in [0.25_f32, 0.5, 0.75] {
        let fs = a2_sess
            .render_transition(&page_id("p1"), &page_id("p2"), &morph_only_spec(p))
            .unwrap();
        let fm = a2_sess
            .render_transition(&page_id("p2"), &page_id("p1"), &morph_only_spec(1.0 - p))
            .unwrap();
        assert_eq!(
            fs.pixels(),
            fm.pixels(),
            "Axis 2 Split({p}) must equal Merge({}) bit-for-bit",
            1.0 - p
        );
    }
    let a2_tm_comp = compile(
        &two_page_doc(
            340.0,
            220.0,
            json!({
                "type": "box",
                "width": 340.0,
                "height": 220.0,
                "child": {
                    "type": "chart",
                    "id": "a2tm",
                    "spec": {
                        "type": "treemap",
                        "tileLabels": "none",
                        "items": [
                            { "label": "Enterprise", "value": 200.0 },
                            { "label": "SMB", "value": 120.0 }
                        ]
                    }
                }
            }),
            json!({
                "type": "box",
                "width": 340.0,
                "height": 220.0,
                "child": {
                    "type": "chart",
                    "id": "a2tm",
                    "spec": {
                        "type": "groupedBars",
                        "categories": ["Q1", "Q2", "Q3"],
                        "series": [
                            { "name": "Enterprise", "values": [60.0, 70.0, 70.0] },
                            { "name": "SMB", "values": [35.0, 40.0, 45.0] }
                        ],
                        "showValues": false,
                        "gridlines": "hidden",
                        "legendLoc": "none"
                    }
                }
            }),
        )
        .to_string(),
        &fonts,
        &images,
    )
    .unwrap();
    let a2_tm_plan = extract_split_plan_for_test(&a2_tm_comp, 0, 1, "a2tm", None, None);
    assert_eq!(a2_tm_plan.groups.len(), 2);
    for grp in &a2_tm_plan.groups {
        assert_eq!(grp.axis_mode, SplitAxisMode::Axis2SeriesExpansion);
    }
    assert_plan_slices_sat_disjoint(&a2_tm_plan);

    // Axis 2 horizontal sibling: horizontalBars -> stackedHorizontalBars slices along Y!
    let a2_h_a = json!({
        "type": "box",
        "width": 340.0,
        "height": 220.0,
        "child": {
            "type": "chart",
            "id": "a2h",
            "spec": {
                "type": "horizontalBars",
                "categories": ["Enterprise", "SMB"],
                "values": [200.0, 120.0],
                "showValues": false,
                "gridlines": "hidden",
                "legendLoc": "none"
            }
        }
    });
    let a2_h_b = json!({
        "type": "box",
        "width": 340.0,
        "height": 220.0,
        "child": {
            "type": "chart",
            "id": "a2h",
            "spec": {
                "type": "stackedHorizontalBars",
                "categories": ["Q1", "Q2", "Q3"],
                "series": [
                    { "name": "Enterprise", "values": [60.0, 70.0, 70.0], "color": "#2563eb" },
                    { "name": "SMB", "values": [40.0, 40.0, 40.0], "color": "#16a34a" }
                ],
                "showTotals": false,
                "gridlines": "hidden",
                "legendLoc": "none"
            }
        }
    });
    let a2_h_comp = compile(
        &two_page_doc(340.0, 220.0, a2_h_a, a2_h_b).to_string(),
        &fonts,
        &images,
    )
    .unwrap();
    let a2_h_plan = extract_split_plan_for_test(&a2_h_comp, 0, 1, "a2h", None, None);
    assert_eq!(a2_h_plan.groups.len(), 2);
    for grp in &a2_h_plan.groups {
        assert_eq!(grp.axis_mode, SplitAxisMode::Axis2SeriesExpansion);
        let (parent_rect, slices, _) = expect_rect_plan(&grp.geometry);
        assert_eq!(slices.len(), 3);
        for s in slices {
            assert!((s.start_rect.width() - parent_rect.width()).abs() < 1e-6);
            assert!(s.start_rect.height() < parent_rect.height() * 0.5);
        }
    }

    // (b) Duplicate categories on stackedTimelineBars MUST NOT drop segments of unambiguous Axis 2 series!
    let dup_cat_b = json!({
        "type": "box",
        "width": 340.0,
        "height": 220.0,
        "child": {
            "type": "chart",
            "id": "a2",
            "spec": {
                "type": "stackedTimelineBars",
                "categories": ["Q1", "Q1", "Q2"],
                "series": [
                    { "name": "Enterprise", "values": [50.0, 60.0, 70.0] },
                    { "name": "SMB", "values": [30.0, 40.0, 50.0] }
                ],
                "showTotals": false,
                "gridlines": "hidden",
                "legendLoc": "none"
            }
        }
    });
    let dup_cat_comp = compile(
        &two_page_doc(340.0, 220.0, a2_bars_a.clone(), dup_cat_b).to_string(),
        &fonts,
        &images,
    )
    .unwrap();
    let dup_cat_plan = extract_split_plan_for_test(&dup_cat_comp, 0, 1, "a2", None, None);
    assert_eq!(dup_cat_plan.groups.len(), 2);
    for grp in &dup_cat_plan.groups {
        let (_, slices, _) = expect_rect_plan(&grp.geometry);
        assert_eq!(
            slices.len(),
            3,
            "unambiguous Axis 2 series must match ALL 3 segments even when categories duplicate"
        );
    }

    // (c) Mixed-overlap Axis 1 precedence: "Q1" matches Axis 1 -> "Enterprise" MUST NOT activate Axis 2!
    let mixed_a = json!({
        "type": "box",
        "width": 340.0,
        "height": 220.0,
        "child": {
            "type": "chart",
            "id": "mix",
            "spec": {
                "type": "timelineBars",
                "categories": ["Q1", "Enterprise"],
                "values": [100.0, 80.0],
                "showValues": false,
                "gridlines": "hidden",
                "legendLoc": "none"
            }
        }
    });
    let mixed_b = json!({
        "type": "box",
        "width": 340.0,
        "height": 220.0,
        "child": {
            "type": "chart",
            "id": "mix",
            "spec": {
                "type": "stackedTimelineBars",
                "categories": ["Q1", "Q2"],
                "series": [
                    { "name": "Enterprise", "values": [60.0, 50.0] },
                    { "name": "SMB", "values": [40.0, 30.0] }
                ],
                "showTotals": false,
                "gridlines": "hidden",
                "legendLoc": "none"
            }
        }
    });
    let mixed_comp = compile(
        &two_page_doc(340.0, 220.0, mixed_a, mixed_b).to_string(),
        &fonts,
        &images,
    )
    .unwrap();
    let mixed_plan = extract_split_plan_for_test(&mixed_comp, 0, 1, "mix", None, None);
    assert_eq!(
        mixed_plan.groups.len(),
        1,
        "mixed-overlap chart must activate ONLY Axis 1 for 'Q1' and strictly skip Axis 2 for 'Enterprise'"
    );
    assert_eq!(
        mixed_plan.groups[0].axis_mode,
        SplitAxisMode::Axis1ParentGroup
    );

    // (d) Duplicate authored series names ["Enterprise", "Enterprise"] rejected by collect_ambiguous_axis2_keys.
    let dup_ser_b = json!({
        "type": "box",
        "width": 340.0,
        "height": 220.0,
        "child": {
            "type": "chart",
            "id": "a2",
            "spec": {
                "type": "stackedTimelineBars",
                "categories": ["Q1", "Q2"],
                "series": [
                    { "name": "Enterprise", "values": [40.0, 50.0] },
                    { "name": "Enterprise", "values": [30.0, 20.0] }
                ],
                "showTotals": false,
                "gridlines": "hidden",
                "legendLoc": "none"
            }
        }
    });
    let dup_ser_comp = compile(
        &two_page_doc(340.0, 220.0, a2_bars_a, dup_ser_b).to_string(),
        &fonts,
        &images,
    )
    .unwrap();
    let dup_ser_plan = extract_split_plan_for_test(&dup_ser_comp, 0, 1, "a2", None, None);
    assert!(
        dup_ser_plan.groups.is_empty(),
        "duplicate series names must be rejected cleanly on Axis 2"
    );
}

#[test]
fn spec8_scenario6_rounded_corners_outer_strokes_kdtree_scatter_leaders_and_multiblock_labels() {
    let fonts = latin_fonts();
    let images = ImageAssets::new();

    // (a) Synthetic Rect split scenes testing:
    //     - Pre-clamped outer corner radius preserved at p=0.005 while interior seam corners stay sharp (0.0)
    //     - Parent stroke appears strictly on outer edges with intact sharp miter joins (zero interior stroke pop)
    //     - Dimmed 0.25 hoisted layer with Solid <-> Dashed mismatched stroke styles preserves exact alpha
    let base_doc = compile(
        &two_page_doc(
            240.0,
            200.0,
            json!({
                "type": "box",
                "width": 240.0,
                "height": 200.0,
                "child": {
                    "type": "chart",
                    "id": "syn",
                    "spec": {
                        "type": "timelineBars",
                        "categories": ["A"],
                        "values": [100.0],
                        "showValues": false,
                        "legendLoc": "none"
                    }
                }
            }),
            json!({
                "type": "box",
                "width": 240.0,
                "height": 200.0,
                "child": {
                    "type": "chart",
                    "id": "syn",
                    "spec": {
                        "type": "stackedTimelineBars",
                        "categories": ["A"],
                        "series": [
                            { "name": "Top", "values": [50.0] },
                            { "name": "Bot", "values": [50.0] }
                        ],
                        "showTotals": false,
                        "legendLoc": "none"
                    }
                }
            }),
        )
        .to_string(),
        &fonts,
        &images,
    )
    .unwrap();
    let node_a = *base_doc.doc().pages[0]
        .node_by_element_id
        .get("syn")
        .unwrap();
    let node_b = *base_doc.doc().pages[1]
        .node_by_element_id
        .get("syn")
        .unwrap();
    let crate::compiler::bind::BoundNode::Chart(chart_a) =
        &base_doc.doc().node(node_a).unwrap().kind
    else {
        panic!("expected chart");
    };
    let crate::compiler::bind::BoundNode::Chart(chart_b) =
        &base_doc.doc().node(node_b).unwrap().kind
    else {
        panic!("expected chart");
    };

    let render_synth = |parent_r: f32,
                        parent_stroke: Option<ChartStroke>,
                        child_r: f32,
                        child_stroke: Option<ChartStroke>,
                        op_parent: f32,
                        op_child: f32,
                        progress: f32|
     -> Pixmap {
        let vp = ChartViewport::new(
            Pt::positive("w", 240.0).unwrap(),
            Pt::positive("h", 200.0).unwrap(),
        )
        .unwrap();
        let parent_rect = Rect::new(
            Pt::new("x", 40.0).unwrap(),
            Pt::new("y", 40.0).unwrap(),
            Pt::non_negative("w", 80.0).unwrap(),
            Pt::non_negative("h", 100.0).unwrap(),
        )
        .unwrap();
        let child0_rect = Rect::new(
            Pt::new("x", 40.0).unwrap(),
            Pt::new("y", 20.0).unwrap(),
            Pt::non_negative("w", 80.0).unwrap(),
            Pt::non_negative("h", 50.0).unwrap(),
        )
        .unwrap();
        let child1_rect = Rect::new(
            Pt::new("x", 40.0).unwrap(),
            Pt::new("y", 110.0).unwrap(),
            Pt::non_negative("w", 80.0).unwrap(),
            Pt::non_negative("h", 50.0).unwrap(),
        )
        .unwrap();
        let scene_a = ChartScene {
            viewport: vp,
            plot_box: parent_rect,
            font_families: vec!["Instrument Sans".to_owned()],
            primitives: vec![ChartPrimitive::tagged_one(
                ChartTag::target(
                    ChartTarget::Bar { category_index: 0 },
                    ChartPart::Shape,
                    None,
                ),
                ChartPrimitive::Rect {
                    rect: parent_rect,
                    radius: Pt::non_negative("r", parent_r).unwrap(),
                    fill: Some(Rgba {
                        r: 37,
                        g: 99,
                        b: 235,
                        a: 255,
                    }),
                    stroke: parent_stroke,
                },
            )],
            zero_baseline: None,
            compact_mode: ChartCompactMode::Regular,
            clip_state: ChartClipState::Unclipped,
            domains: None,
            category_ticks: None,
            legend: None,
            value_labels: None,
            segment_labels: None,
            end_labels: None,
            stacked_area: None,
            polar: None,
            sankey: None,
            treemap: None,
        };
        let scene_b = ChartScene {
            viewport: vp,
            plot_box: parent_rect,
            font_families: vec!["Instrument Sans".to_owned()],
            primitives: vec![
                ChartPrimitive::tagged_one(
                    ChartTag::target(
                        ChartTarget::StackedSegment {
                            category_index: 0,
                            series_index: 0,
                        },
                        ChartPart::Shape,
                        None,
                    ),
                    ChartPrimitive::Rect {
                        rect: child0_rect,
                        radius: Pt::non_negative("r", child_r).unwrap(),
                        fill: Some(Rgba {
                            r: 37,
                            g: 99,
                            b: 235,
                            a: 255,
                        }),
                        stroke: child_stroke,
                    },
                ),
                ChartPrimitive::tagged_one(
                    ChartTag::target(
                        ChartTarget::StackedSegment {
                            category_index: 0,
                            series_index: 1,
                        },
                        ChartPart::Shape,
                        None,
                    ),
                    ChartPrimitive::Rect {
                        rect: child1_rect,
                        radius: Pt::non_negative("r", child_r).unwrap(),
                        fill: Some(Rgba {
                            r: 37,
                            g: 99,
                            b: 235,
                            a: 255,
                        }),
                        stroke: child_stroke,
                    },
                ),
            ],
            zero_baseline: None,
            compact_mode: ChartCompactMode::Regular,
            clip_state: ChartClipState::Unclipped,
            domains: None,
            category_ticks: None,
            legend: None,
            value_labels: None,
            segment_labels: None,
            end_labels: None,
            stacked_area: None,
            polar: None,
            sankey: None,
            treemap: None,
        };

        let make_ov = |page_idx: usize, op: f32| {
            if op < 1.0 {
                let st = FrameState {
                    overrides: vec![TargetOverride {
                        target: FrameTarget::ChartRole {
                            id: "syn".to_owned(),
                            role: ChartRole::Data,
                        },
                        opacity: Some(op),
                        transform: None,
                        wipe: None,
                        stroke_reveal: None,
                    }],
                    emphasis_boxes: Vec::new(),
                    spotlight: None,
                    camera: None,
                };
                Some(validate_chart_ov_for_test(&base_doc, page_idx, "syn", &st))
            } else {
                None
            }
        };
        let ov_a = make_ov(0, op_parent);
        let ov_b = make_ov(1, op_child);

        let mut pm = Pixmap::new(240, 200).unwrap();
        pm.fill(Color::WHITE);
        let mut mask_pool = MaskPool::new();
        let mut glyph_cache = GlyphOutlineCache::new();
        let mut chart_texts = IndexMap::new();
        let mut tick_shaper = None;
        let mut tick_texts = crate::compiler::emit::raster::TickTextCache::new();
        {
            let mut rt = RenderTarget::new(&mut pm, &mut mask_pool, 1.0, 0.0, 0.0);
            render_chart_actor(
                &mut rt,
                ChartMorphArgs {
                    fonts: &fonts,
                    glyph_cache: &mut glyph_cache,
                    chart_texts: &mut chart_texts,
                    tick_shaper: &mut tick_shaper,
                    tick_texts: &mut tick_texts,
                    base_scale: 1.0,
                    from_node: node_a,
                    to_node: node_b,
                    chart_a,
                    chart_b,
                    scene_a: &scene_a,
                    scene_b: &scene_b,
                    origin_a: (0.0, 0.0),
                    origin_b: (0.0, 0.0),
                    eff_op_a: 1.0,
                    eff_op_b: 1.0,
                    resting_snap_baseline_y: true,
                    ov_a: ov_a.as_ref(),
                    ov_b: ov_b.as_ref(),
                    progress,
                },
            )
            .unwrap();
            rt.finish();
        }
        pm
    };

    let red_solid = ChartStroke {
        color: Rgba {
            r: 220,
            g: 38,
            b: 38,
            a: 255,
        },
        width: Pt::positive("w", 4.0).unwrap(),
        style: StrokeStyle::Solid,
    };
    let green_dashed = ChartStroke {
        color: Rgba {
            r: 22,
            g: 163,
            b: 74,
            a: 255,
        },
        width: Pt::positive("w", 4.0).unwrap(),
        style: StrokeStyle::Dashed,
    };

    // 1. Rounded parent (r=12) + red outer stroke at p=0.005:
    //    - Top-left outer corner (41, 41) stays WHITE (outside radius 12 arc!)
    //    - Interior seam center (80, 90) stays pure BLUE (zero red interior stroke pop!)
    //    - Outer top edge midpoint (80, 40) is RED (outer stroke present!)
    let pm_round = render_synth(
        12.0,
        Some(red_solid),
        6.0,
        Some(green_dashed),
        1.0,
        1.0,
        0.005,
    );
    let px = |pm: &Pixmap, x: u32, y: u32| -> [u8; 4] {
        let i = ((y * pm.width() + x) * 4) as usize;
        [
            pm.data()[i],
            pm.data()[i + 1],
            pm.data()[i + 2],
            pm.data()[i + 3],
        ]
    };
    let outer_corner = px(&pm_round, 41, 41);
    assert!(
        outer_corner[0] > 240 && outer_corner[1] > 240 && outer_corner[2] > 240,
        "outer corner (41,41) must preserve parent r=12 rounding (got {outer_corner:?})"
    );
    let seam_mid = px(&pm_round, 80, 90);
    assert!(
        seam_mid[0] < 45 && seam_mid[2] > 220,
        "interior seam (80,90) must stay solid blue with zero interior stroke pop (got {seam_mid:?})"
    );
    let top_edge = px(&pm_round, 80, 40);
    assert!(
        top_edge[0] > 200 && top_edge[2] < 60,
        "outer top edge (80,40) must carry parent red stroke (got {top_edge:?})"
    );

    // 2. Sharp outer corners (r=0) with 4pt red stroke at p=0.005:
    //    Verify mitered outer corner (39, 39) is RED (proving cyclic-run subpath merging -> miter join,
    //    zero w/2 x w/2 corner notch!).
    let pm_sharp = render_synth(0.0, Some(red_solid), 0.0, Some(red_solid), 1.0, 1.0, 0.005);
    let miter_corner = px(&pm_sharp, 39, 39);
    assert!(
        miter_corner[0] > 200 && miter_corner[2] < 60,
        "sharp outer corner (39,39) must be filled by intact miter join (got {miter_corner:?})"
    );

    let px_matches_rgb = |got: [u8; 4], exp: [u8; 3]| -> bool {
        got[0].abs_diff(exp[0]) <= 3 && got[1].abs_diff(exp[1]) <= 3 && got[2].abs_diff(exp[2]) <= 3
    };
    let mix_rgb = |w_w: f64, w_r: f64, w_g: f64, w_b: f64| -> [u8; 3] {
        [
            (255.0 * w_w + 220.0 * w_r + 22.0 * w_g + 37.0 * w_b).round() as u8,
            (255.0 * w_w + 38.0 * w_r + 163.0 * w_g + 99.0 * w_b).round() as u8,
            (255.0 * w_w + 38.0 * w_r + 74.0 * w_g + 235.0 * w_b).round() as u8,
        ]
    };

    // 3. Uniform dimmed 0.25 hoisted layer with Solid <-> Dashed stroke crossfade at p=0.5:
    //    Verify interior fill AND actual outer top-edge stroke pixels at y=29 (over white) and
    //    y=31 (over blue fill) on BOTH dash and gap pixels!
    let pm_dim_stroke = render_synth(
        0.0,
        Some(red_solid),
        0.0,
        Some(green_dashed),
        0.25,
        0.25,
        0.5,
    );
    let dim_fill = px(&pm_dim_stroke, 80, 50);
    let exp_dim_fill = mix_rgb(0.75, 0.0, 0.0, 0.25);
    assert!(
        px_matches_rgb(dim_fill, exp_dim_fill),
        "dimmed 0.25 hoisted Solid<->Dashed fill {dim_fill:?} must match exact 0.25 alpha {exp_dim_fill:?}"
    );
    // At p=0.5 with op_parent=0.25, op_child=0.25 -> op_group=0.25, t_sub=0.5:
    //   dash over white/fill: 0.75 white + 0.125 red + 0.125 green (opaque stroke covers fill atomically!)
    //   gap over white (y=29): 0.875 white + 0.125 red
    //   gap over blue fill (y=31): 0.75 white + 0.125 red + 0.125 blue
    let exp_dim_dash = mix_rgb(0.75, 0.125, 0.125, 0.0);
    let exp_dim_gap_white = mix_rgb(0.875, 0.125, 0.0, 0.0);
    let exp_dim_gap_fill = mix_rgb(0.75, 0.125, 0.0, 0.125);
    let mut dim_dash_white = 0_usize;
    let mut dim_gap_white = 0_usize;
    let mut dim_dash_fill = 0_usize;
    let mut dim_gap_fill = 0_usize;
    for x in 44..116 {
        let pw = px(&pm_dim_stroke, x, 29);
        if px_matches_rgb(pw, exp_dim_dash) {
            dim_dash_white += 1;
        } else if px_matches_rgb(pw, exp_dim_gap_white) {
            dim_gap_white += 1;
        }
        let pf = px(&pm_dim_stroke, x, 31);
        if px_matches_rgb(pf, exp_dim_dash) {
            dim_dash_fill += 1;
        } else if px_matches_rgb(pf, exp_dim_gap_fill) {
            dim_gap_fill += 1;
        }
    }
    assert!(
        dim_dash_white >= 10 && dim_gap_white >= 10 && dim_dash_fill >= 10 && dim_gap_fill >= 10,
        "dimmed 0.25 outer stroke must hit exact dash/gap alphas over white ({dim_dash_white} dash, {dim_gap_white} gap) and fill ({dim_dash_fill} dash, {dim_gap_fill} gap); expected dash={exp_dim_dash:?}, gap_w={exp_dim_gap_white:?}, gap_f={exp_dim_gap_fill:?}"
    );

    // 4. Asymmetric opacity (op_parent=1.0, op_child=0.25) hoisted Solid <-> Dashed at p=0.5:
    //    op_group = 0.625, t_sub = (0.5 * 0.25) / 0.625 = 0.2.
    //    Exact stroke contributions: (1 - 0.5) * 1.0 = 0.5 red + 0.5 * 0.25 = 0.125 green!
    //    (Fails by ~37-40 channels if t_sub hoisting is broken or omitted.)
    let pm_asym_stroke = render_synth(
        0.0,
        Some(red_solid),
        0.0,
        Some(green_dashed),
        1.0,
        0.25,
        0.5,
    );
    let asym_fill = px(&pm_asym_stroke, 80, 50);
    let exp_asym_fill = mix_rgb(0.375, 0.0, 0.0, 0.625);
    assert!(
        px_matches_rgb(asym_fill, exp_asym_fill),
        "asymmetric hoisted fill {asym_fill:?} must match exact 0.625 alpha {exp_asym_fill:?}"
    );
    let exp_asym_dash = mix_rgb(0.375, 0.5, 0.125, 0.0);
    let exp_asym_gap_white = mix_rgb(0.5, 0.5, 0.0, 0.0);
    let exp_asym_gap_fill = mix_rgb(0.375, 0.5, 0.0, 0.125);
    let mut asym_dash_white = 0_usize;
    let mut asym_gap_white = 0_usize;
    let mut asym_dash_fill = 0_usize;
    let mut asym_gap_fill = 0_usize;
    for x in 44..116 {
        let pw = px(&pm_asym_stroke, x, 29);
        if px_matches_rgb(pw, exp_asym_dash) {
            asym_dash_white += 1;
        } else if px_matches_rgb(pw, exp_asym_gap_white) {
            asym_gap_white += 1;
        }
        let pf = px(&pm_asym_stroke, x, 31);
        if px_matches_rgb(pf, exp_asym_dash) {
            asym_dash_fill += 1;
        } else if px_matches_rgb(pf, exp_asym_gap_fill) {
            asym_gap_fill += 1;
        }
    }
    assert!(
        asym_dash_white >= 10
            && asym_gap_white >= 10
            && asym_dash_fill >= 10
            && asym_gap_fill >= 10,
        "asymmetric (1.0 -> 0.25) hoisted Solid<->Dashed stroke must match exact 0.5 red + 0.125 green via t_sub=0.2: white=({asym_dash_white} dash, {asym_gap_white} gap), fill=({asym_dash_fill} dash, {asym_gap_fill} gap); expected dash={exp_asym_dash:?}, gap_w={exp_asym_gap_white:?}, gap_f={exp_asym_gap_fill:?}"
    );

    // (b) Overlapping multi-series scatter (ChartMarkerShape::Square) triggering KD-tree fallback,
    //     unlabeled points, Leader-paired perimeter labels, and duplicate series rejection!
    let sc_a = json!({
        "type": "box",
        "width": 360.0,
        "height": 220.0,
        "child": {
            "type": "chart",
            "id": "sc",
            "spec": {
                "type": "timelineBars",
                "categories": ["Alpha", "Dup"],
                "values": [80.0, 40.0],
                "actualColor": "#2563eb",
                "showValues": false,
                "gridlines": "hidden",
                "legendLoc": "none"
            }
        }
    });
    let sc_b = json!({
        "type": "box",
        "width": 360.0,
        "height": 220.0,
        "child": {
            "type": "chart",
            "id": "sc",
            "spec": {
                "type": "scatter",
                "xLim": [0.0, 100.0],
                "yLim": [0.0, 100.0],
                "gridlines": "none",
                "legendLoc": "none",
                "series": [
                    {
                        "name": "Alpha",
                        "shape": "square",
                        "color": "#dc2626",
                        "points": [
                            { "x": 50.0, "y": 50.0, "label": "P1" },
                            { "x": 50.6, "y": 50.4, "label": "P2" },
                            { "x": 50.3, "y": 50.8, "label": "P3" },
                            { "x": 50.9, "y": 50.2, "label": "P4" },
                            { "x": 50.2, "y": 50.1 }
                        ]
                    },
                    {
                        "name": "Dup",
                        "shape": "square",
                        "color": "#16a34a",
                        "points": [{ "x": 20.0, "y": 20.0 }]
                    },
                    {
                        "name": "Dup",
                        "shape": "square",
                        "color": "#f59e0b",
                        "points": [{ "x": 80.0, "y": 80.0 }]
                    }
                ]
            }
        }
    });
    let sc_comp = compile(
        &two_page_doc(360.0, 220.0, sc_a, sc_b).to_string(),
        &fonts,
        &images,
    )
    .unwrap();
    let sc_plan = extract_split_plan_for_test(&sc_comp, 0, 1, "sc", None, None);
    assert_eq!(
        sc_plan.groups.len(),
        1,
        "only unique 'Alpha' must split while duplicate scatter series 'Dup' is rejected"
    );
    let (_, sc_slices, sc_guil) = expect_rect_plan(&sc_plan.groups[0].geometry);
    assert!(
        !sc_guil,
        "tightly overlapping scatter squares must trigger KD-tree centroid fallback (all_guillotine=false)"
    );
    assert_eq!(
        sc_slices.len(),
        5,
        "all 5 Alpha points INCLUDING the unlabeled 5th point must be grouped under 'Alpha'"
    );
    // Verify slices are sorted in resting child_group_idx order:
    assert!(
        sc_slices
            .windows(2)
            .all(|w| w[0].child_group_idx < w[1].child_group_idx),
        "KD-tree slices must be sorted by resting child_group_idx"
    );
    // Dense 4-point cluster forces at least one perimeter leader -> verify has_leader == true.
    let leader_target = sc_plan
        .tracked_child_b
        .iter()
        .find(|(_, tr)| tr.has_leader)
        .map(|(t, _)| t.clone());
    assert!(
        leader_target.is_some(),
        "dense labeled scatter cluster must trigger at least one has_leader=true tracked child"
    );

    // Render KD-tree scatter split at p=0.5 (must NOT blow out to white via BlendMode::Plus)
    // and at p=0.85 (leader-paired label stays pinned at its resting leader endpoint!).
    let mut sc_sess = sc_comp
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 2.0 },
        })
        .unwrap();
    let f_sc_050 = sc_sess
        .render_transition(&page_id("p1"), &page_id("p2"), &morph_only_spec(0.5))
        .unwrap();
    let f_sc_085 = sc_sess
        .render_transition(&page_id("p1"), &page_id("p2"), &morph_only_spec(0.85))
        .unwrap();
    assert_all_opaque(&f_sc_050);
    assert_all_opaque(&f_sc_085);

    // Check overlap center of the 5 squares at p=0.5: blended blue (#2563eb) -> red (#dc2626)
    // must be purplish (low green), NEVER white (255,255,255) blowout!
    let mid_sq = crate::compiler::emit::raster::morph_chart_split::RectF64::lerp(
        sc_slices[0].start_rect,
        sc_slices[0].target_rect,
        0.5,
    );
    let ov_px = pixel_at(
        &f_sc_050,
        (mid_sq.center_x() * 2.0) as u32,
        (mid_sq.center_y() * 2.0) as u32,
    );
    assert!(
        ov_px[1] < 160,
        "overlapping KD-tree scatter squares must use SourceOver without BlendMode::Plus white blowout (got {ov_px:?})"
    );

    if let Some(lt) = leader_target {
        let lbl_rect = find_chart_label_bboxes(&sc_comp, 1, "sc", &lt)[0];
        let is_dark = |px: [u8; 4]| px[0] < 180 && px[1] < 180 && px[2] < 180;
        let pinned_ink = count_pixels_in_rect(
            &f_sc_085,
            ((lbl_rect[0] - 2.0).max(0.0) * 2.0) as u32,
            ((lbl_rect[1] - 2.0).max(0.0) * 2.0) as u32,
            ((lbl_rect[2] + 2.0) * 2.0) as u32,
            ((lbl_rect[3] + 2.0) * 2.0) as u32,
            is_dark,
        );
        assert!(
            pinned_ink > 8,
            "Leader-paired scatter label must stay pinned in place at p=0.85 (got {pinned_ink} ink px)"
        );
    }

    // (c) Multi-block tracked labels:
    //     1. footballField (Uniform + Bar, showValues: true -> 2 blocks [low, high]) -> groupedHorizontalBars
    let ff_a = json!({
        "type": "box",
        "width": 360.0,
        "height": 200.0,
        "child": {
            "type": "chart",
            "id": "ffmb",
            "spec": {
                "type": "footballField",
                "style": "bar",
                "colorMode": "uniform",
                "ranges": [{ "label": "DCF", "low": 40.0, "high": 80.0 }],
                "xLim": [0.0, 120.0],
                "showValues": true,
                "gridlines": "hidden",
                "legendLoc": "none"
            }
        }
    });
    let ff_b = json!({
        "type": "box",
        "width": 360.0,
        "height": 200.0,
        "child": {
            "type": "chart",
            "id": "ffmb",
            "spec": {
                "type": "groupedHorizontalBars",
                "categories": ["DCF"],
                "series": [
                    { "name": "Bear", "values": [20.0] },
                    { "name": "Bull", "values": [100.0] }
                ],
                "xLim": [0.0, 120.0],
                "showValues": false,
                "gridlines": "hidden",
                "legendLoc": "none"
            }
        }
    });
    let ff_comp = compile(
        &two_page_doc(360.0, 200.0, ff_a, ff_b).to_string(),
        &fonts,
        &images,
    )
    .unwrap();
    assert!(!ff_comp.has_errors(), "{:?}", ff_comp.diagnostics());
    let ff_plan = extract_split_plan_for_test(&ff_comp, 0, 1, "ffmb", None, None);
    assert_eq!(ff_plan.groups.len(), 1);
    let ff_tracked = ff_plan
        .tracked_parent_a
        .get(&ChartTarget::Range { range_index: 0 })
        .expect("footballField parent label must be tracked");
    assert!(
        ff_tracked.paired_label_group_idx.is_none(),
        "2-block footballField [low, high] label must track each block independently"
    );
    let mut ff_sess = ff_comp
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 2.0 },
        })
        .unwrap();
    let f_ff_015 = ff_sess
        .render_transition(&page_id("p1"), &page_id("p2"), &morph_only_spec(0.15))
        .unwrap();
    assert_all_opaque(&f_ff_015);
    // Low label ("40") shifts left toward children_union.x0; high label ("80") shifts right toward children_union.x1!
    let ff_lbls =
        find_chart_label_bboxes(&ff_comp, 0, "ffmb", &ChartTarget::Range { range_index: 0 });
    assert_eq!(
        ff_lbls.len(),
        2,
        "footballField Uniform+Bar must emit [low, high] labels"
    );
    let low_dx = (ff_tracked.children_union_rect.x0 - ff_tracked.parent_rect.x0) * 0.15;
    let high_dx = (ff_tracked.children_union_rect.x1 - ff_tracked.parent_rect.x1) * 0.15;
    assert!(
        low_dx < -3.0 && high_dx > 3.0,
        "low label must shift left ({low_dx:.2}) and high label must shift right ({high_dx:.2})"
    );
    let is_neutral_dark = |px: [u8; 4]| {
        px[0] < 180
            && px[1] < 180
            && px[2] < 180
            && px[0].abs_diff(px[1]) < 30
            && px[1].abs_diff(px[2]) < 30
    };
    let low_ink = count_pixels_in_rect(
        &f_ff_015,
        ((ff_lbls[0][0] + low_dx as f32 - 3.0).max(0.0) * 2.0) as u32,
        ((ff_lbls[0][1] - 3.0).max(0.0) * 2.0) as u32,
        ((ff_lbls[0][2] + low_dx as f32 + 3.0) * 2.0) as u32,
        ((ff_lbls[0][3] + 3.0) * 2.0) as u32,
        is_neutral_dark,
    );
    let high_ink = count_pixels_in_rect(
        &f_ff_015,
        ((ff_lbls[1][0] + high_dx as f32 - 3.0).max(0.0) * 2.0) as u32,
        ((ff_lbls[1][1] - 3.0).max(0.0) * 2.0) as u32,
        ((ff_lbls[1][2] + high_dx as f32 + 3.0) * 2.0) as u32,
        ((ff_lbls[1][3] + 3.0) * 2.0) as u32,
        is_neutral_dark,
    );
    assert!(
        low_ink > 10 && high_ink > 10,
        "both footballField low ({low_ink}) and high ({high_ink}) blocks must track their respective edges"
    );

    //     2. stackedTimelineBars with BOTH segmentLabels: "fit" AND endLabels: "nameAndValue"
    //        (emitting 2 label blocks on the last category's segment: center-tracked inside segment
    //        label AND right-edge-tracked outside end label with distinct horizontal offsets).
    let sb_a = json!({
        "type": "box",
        "width": 200.0,
        "height": 200.0,
        "child": {
            "type": "chart",
            "id": "sbmb",
            "spec": {
                "type": "timelineBars",
                "categories": ["Q1", "Q2", "Q3", "Q4"],
                "values": [80.0, 90.0, 100.0, 110.0],
                "actualColor": "#1d4ed8",
                "yLim": [0.0, 130.0],
                "showValues": false,
                "gridlines": "hidden",
                "legendLoc": "none"
            }
        }
    });
    let sb_b = json!({
        "type": "box",
        "width": 360.0,
        "height": 200.0,
        "child": {
            "type": "chart",
            "id": "sbmb",
            "spec": {
                "type": "stackedTimelineBars",
                "categories": ["Q1", "Q2", "Q3", "Q4"],
                "series": [
                    { "name": "Alpha", "values": [50.0, 55.0, 60.0, 70.0], "color": "#1d4ed8" },
                    { "name": "Beta", "values": [30.0, 35.0, 40.0, 40.0], "color": "#16a34a" }
                ],
                "yLim": [0.0, 130.0],
                "showTotals": false,
                "segmentLabels": "fit",
                "endLabels": "nameAndValue",
                "gridlines": "hidden",
                "legendLoc": "none"
            }
        }
    });
    let sb_comp = compile(
        &two_page_doc(360.0, 200.0, sb_a, sb_b).to_string(),
        &fonts,
        &images,
    )
    .unwrap();
    assert!(!sb_comp.has_errors(), "{:?}", sb_comp.diagnostics());
    let sb_plan = extract_split_plan_for_test(&sb_comp, 0, 1, "sbmb", None, None);
    assert_eq!(sb_plan.groups.len(), 4);
    let seg0 = ChartTarget::StackedSegment {
        category_index: 3,
        series_index: 0,
    };
    let seg0_tr = sb_plan
        .tracked_child_b
        .get(&seg0)
        .expect("Q4 segment 0 must be tracked");
    assert!(
        seg0_tr.paired_label_group_idx.is_none(),
        "2-block stackedTimelineBars [segment, end] label must track each block independently"
    );
    let seg0_lbls = find_chart_label_bboxes(&sb_comp, 1, "sbmb", &seg0);
    assert_eq!(
        seg0_lbls.len(),
        2,
        "Q4 segment 0 must emit both inside segment label and outside end label"
    );
    let (inside_lbl, end_lbl) = if 0.5 * (f64::from(seg0_lbls[0][0]) + f64::from(seg0_lbls[0][2]))
        <= seg0_tr.target_rect.x1
    {
        (seg0_lbls[0], seg0_lbls[1])
    } else {
        (seg0_lbls[1], seg0_lbls[0])
    };
    let inside_cx = 0.5 * (f64::from(inside_lbl[0]) + f64::from(inside_lbl[2]));
    let inside_cy = 0.5 * (f64::from(inside_lbl[1]) + f64::from(inside_lbl[3]));
    let end_cx = 0.5 * (f64::from(end_lbl[0]) + f64::from(end_lbl[2]));
    let end_cy = 0.5 * (f64::from(end_lbl[1]) + f64::from(end_lbl[3]));
    assert!(
        inside_cx >= seg0_tr.target_rect.x0 && inside_cx <= seg0_tr.target_rect.x1,
        "inside segment label center ({inside_cx:.2}) must lie inside target rect {:?}",
        seg0_tr.target_rect
    );
    assert!(
        end_cx > seg0_tr.target_rect.x1,
        "outside end label center ({end_cx:.2}) must lie right of target rect x1 ({:.2})",
        seg0_tr.target_rect.x1
    );

    let edge_offset = |base: crate::compiler::emit::raster::morph_chart_split::RectF64,
                       cur: crate::compiler::emit::raster::morph_chart_split::RectF64,
                       cx: f64,
                       cy: f64|
     -> (f64, f64) {
        let ux = ((cx - base.x0) / base.width()).clamp(0.0, 1.0);
        let uy = ((cy - base.y0) / base.height()).clamp(0.0, 1.0);
        (
            (cur.x0 + (cur.x1 - cur.x0) * ux) - (base.x0 + (base.x1 - base.x0) * ux),
            (cur.y0 + (cur.y1 - cur.y0) * uy) - (base.y0 + (base.y1 - base.y0) * uy),
        )
    };
    let cur_085 = crate::compiler::emit::raster::morph_chart_split::RectF64::lerp(
        seg0_tr.start_rect,
        seg0_tr.target_rect,
        0.85,
    );
    let (dx_in, dy_in) = edge_offset(seg0_tr.target_rect, cur_085, inside_cx, inside_cy);
    let (dx_end, dy_end) = edge_offset(seg0_tr.target_rect, cur_085, end_cx, end_cy);
    assert!(
        (dx_end - dx_in).abs() > 1.0 && dx_in.abs() > 5.0 && dx_end.abs() > 5.0,
        "inside segment label (dx={dx_in:.2}) and right-edge end label (dx={dx_end:.2}) must track with distinct substantial horizontal offsets"
    );

    let mut sb_sess = sb_comp
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 2.0 },
        })
        .unwrap();
    let f_sb_085 = sb_sess
        .render_transition(&page_id("p1"), &page_id("p2"), &morph_only_spec(0.85))
        .unwrap();
    assert_all_opaque(&f_sb_085);
    // Inside segment label renders light/white text over dark blue (#1d4ed8 -> [29, 78, 216]) at shifted pos:
    let is_light_over_blue = |px: [u8; 4]| px[0] > 75 && px[1] > 115;
    let seg_ink_shifted = count_pixels_in_rect(
        &f_sb_085,
        ((inside_lbl[0] + dx_in as f32 - 3.0).max(0.0) * 2.0) as u32,
        ((inside_lbl[1] + dy_in as f32 - 3.0).max(0.0) * 2.0) as u32,
        ((inside_lbl[2] + dx_in as f32 + 3.0) * 2.0) as u32,
        ((inside_lbl[3] + dy_in as f32 + 3.0) * 2.0) as u32,
        is_light_over_blue,
    );
    assert!(
        seg_ink_shifted > 15,
        "inside segment label must render unclipped white ink at center-shifted pos dx={dx_in:.2} (got {seg_ink_shifted})"
    );
    // Outside end label ("Alpha 70") renders in series blue (#1d4ed8) at u_alpha=0.5 over white
    // (~ [142, 167, 236]) at right-edge-shifted pos (checking left & right halves for unclipped rendering):
    let is_blue_end_label = |px: [u8; 4]| px[0] < 215 && px[2] > 220 && px[2] > px[0] + 35;
    let end_shift_x0 = ((end_lbl[0] + dx_end as f32 - 3.0).max(0.0) * 2.0) as u32;
    let end_shift_x1 = ((end_lbl[2] + dx_end as f32 + 3.0) * 2.0) as u32;
    let end_shift_xm = (end_shift_x0 + end_shift_x1) / 2;
    let end_shift_y0 = ((end_lbl[1] + dy_end as f32 - 3.0).max(0.0) * 2.0) as u32;
    let end_shift_y1 = ((end_lbl[3] + dy_end as f32 + 3.0) * 2.0) as u32;
    let end_ink_left = count_pixels_in_rect(
        &f_sb_085,
        end_shift_x0,
        end_shift_y0,
        end_shift_xm,
        end_shift_y1,
        is_blue_end_label,
    );
    let end_ink_right = count_pixels_in_rect(
        &f_sb_085,
        end_shift_xm,
        end_shift_y0,
        end_shift_x1,
        end_shift_y1,
        is_blue_end_label,
    );
    assert!(
        end_ink_left > 15 && end_ink_right > 10,
        "outside end label must render unclipped ink across full shifted bbox dx={dx_end:.2} (left={end_ink_left}, right={end_ink_right})"
    );
    // Confirm the end label actually shifted left (not stuck at its resting right tail):
    let end_resting_tail = count_pixels_in_rect(
        &f_sb_085,
        ((end_lbl[2] - 10.0).max(0.0) * 2.0) as u32,
        ((end_lbl[1] - 2.0).max(0.0) * 2.0) as u32,
        ((end_lbl[2] + 2.0) * 2.0) as u32,
        ((end_lbl[3] + 2.0) * 2.0) as u32,
        is_blue_end_label,
    );
    assert_eq!(
        end_resting_tail, 0,
        "outside end label must shift with right edge (dx={dx_end:.2}), leaving resting right tail blank"
    );
    // Verify Split(0.875) == Merge(0.125) bit-for-bit symmetry on 2-block tracked child labels!
    let f_sb_s875 = sb_sess
        .render_transition(&page_id("p1"), &page_id("p2"), &morph_only_spec(0.875))
        .unwrap();
    let f_sb_m125 = sb_sess
        .render_transition(&page_id("p2"), &page_id("p1"), &morph_only_spec(0.125))
        .unwrap();
    assert_eq!(
        f_sb_s875.pixels(),
        f_sb_m125.pixels(),
        "stackedTimelineBars 2-block [segment, end] Split(0.875) must equal Merge(0.125) bit-for-bit"
    );
}

#[test]
fn spec8_unmatched_edge_tracked_backdrop_pills_zero_drift_and_symmetry() {
    use crate::compiler::emit::raster::morph_chart_split::RectF64;

    let fonts = latin_fonts();
    let images = ImageAssets::new();
    let mut bd_themes = chart_themes();
    bd_themes["light"]["chart"]["calloutFill"] = json!("#fde047");

    // Page A: timelineBars(showValues: true, lineOverlay crossing Q1 "40" label -> unmatched parent Backdrop).
    // Page B: groupedBars(showValues: true, lineOverlay crossing Q1 S1 "120" label -> unmatched child Backdrop).
    let root_a = json!({
        "type": "box",
        "width": 360.0,
        "height": 220.0,
        "child": {
            "type": "chart",
            "id": "utbd",
            "spec": {
                "type": "timelineBars",
                "categories": ["Q0", "Q1", "Q2"],
                "values": [90.0, 40.0, 90.0],
                "yLim": [0.0, 150.0],
                "actualColor": "#2563eb",
                "showValues": true,
                "gridlines": "hidden",
                "legendLoc": "none",
                "marks": [{
                    "type": "lineOverlay",
                    "values": [47.0, 47.0, 47.0],
                    "axis": { "type": "primary" },
                    "marker": "none",
                    "color": "#dc2626"
                }]
            }
        }
    });
    let root_b = json!({
        "type": "box",
        "width": 360.0,
        "height": 220.0,
        "child": {
            "type": "chart",
            "id": "utbd",
            "spec": {
                "type": "groupedBars",
                "categories": ["Q0", "Q1", "Q2"],
                "series": [
                    { "name": "S1", "values": [90.0, 120.0, 90.0], "color": "#2563eb" },
                    { "name": "S2", "values": [40.0, 20.0, 40.0], "color": "#16a34a" }
                ],
                "yLim": [0.0, 150.0],
                "showValues": true,
                "gridlines": "hidden",
                "legendLoc": "none",
                "marks": [{
                    "type": "lineOverlay",
                    "values": [127.0, 127.0, 127.0],
                    "axis": { "type": "primary" },
                    "marker": "none",
                    "color": "#dc2626"
                }]
            }
        }
    });
    let doc = json!({
        "defaultPageSize": { "width": 360.0, "height": 220.0 },
        "themes": bd_themes,
        "defaultTheme": "light",
        "pages": [
            { "type": "page", "id": "p1", "fill": { "type": "solid", "color": "#ffffff" }, "root": root_a },
            { "type": "page", "id": "p2", "fill": { "type": "solid", "color": "#ffffff" }, "root": root_b }
        ]
    });
    let comp = compile(&doc.to_string(), &fonts, &images).unwrap();
    assert!(!comp.has_errors(), "{:?}", comp.diagnostics());

    let par_target = ChartTarget::Bar { category_index: 1 };
    let ch_target = ChartTarget::GroupedBar {
        category_index: 1,
        series_index: 0,
    };
    let bd_par = find_chart_part_rects(&comp, 0, "utbd", &par_target, ChartPart::Backdrop);
    let bd_ch = find_chart_part_rects(&comp, 1, "utbd", &ch_target, ChartPart::Backdrop);
    assert_eq!(
        bd_par.len(),
        1,
        "unmatched parent Q1 label must emit Backdrop pill"
    );
    assert_eq!(
        bd_ch.len(),
        1,
        "unmatched child Q1 S1 label must emit Backdrop pill"
    );

    let plan = extract_split_plan_for_test(&comp, 0, 1, "utbd", None, None);
    assert_eq!(plan.groups.len(), 3);
    assert!(
        plan.matched_companion_backdrops.is_empty(),
        "groupedBars split must NOT companion-pair backdrops; both must route through unmatched edge tracking"
    );
    let par_tr = plan
        .tracked_parent_a
        .get(&par_target)
        .expect("Q1 parent must be tracked in tracked_parent_a");
    let ch_tr = plan
        .tracked_child_b
        .get(&ch_target)
        .expect("Q1 S1 child must be tracked in tracked_child_b");
    assert!(
        par_tr.paired_label_group_idx.is_some(),
        "parent Backdrop must lock to its paired single-block Label group"
    );
    assert!(
        ch_tr.paired_label_group_idx.is_some(),
        "child Backdrop must lock to its paired single-block Label group"
    );

    let par_lbl = find_chart_label_bboxes(&comp, 0, "utbd", &par_target)[0];
    let ch_lbl = find_chart_label_bboxes(&comp, 1, "utbd", &ch_target)[0];
    let edge_offset = |base: RectF64, cur: RectF64, lbl: [f32; 4]| -> (f64, f64) {
        let cx = 0.5 * (f64::from(lbl[0]) + f64::from(lbl[2]));
        let cy = 0.5 * (f64::from(lbl[1]) + f64::from(lbl[3]));
        let ux = ((cx - base.x0) / base.width()).clamp(0.0, 1.0);
        let uy = ((cy - base.y0) / base.height()).clamp(0.0, 1.0);
        (
            (cur.x0 + (cur.x1 - cur.x0) * ux) - (base.x0 + (base.x1 - base.x0) * ux),
            (cur.y0 + (cur.y1 - cur.y0) * uy) - (base.y0 + (base.y1 - base.y0) * uy),
        )
    };
    let (dx_par, dy_par) = edge_offset(
        par_tr.parent_rect,
        RectF64::lerp(par_tr.parent_rect, par_tr.children_union_rect, 0.125),
        par_lbl,
    );
    let (dx_ch, dy_ch) = edge_offset(
        ch_tr.target_rect,
        RectF64::lerp(ch_tr.start_rect, ch_tr.target_rect, 0.875),
        ch_lbl,
    );
    assert!(
        dy_par < -4.0 && dy_ch > 4.0,
        "parent pill must track upward (dy={dy_par:.2}) and child pill must track downward from resting top (dy={dy_ch:.2})"
    );

    let mut sess = comp
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 2.0 },
        })
        .unwrap();
    let f_125 = sess
        .render_transition(&page_id("p1"), &page_id("p2"), &morph_only_spec(0.125))
        .unwrap();
    let f_500 = sess
        .render_transition(&page_id("p1"), &page_id("p2"), &morph_only_spec(0.5))
        .unwrap();
    let f_875 = sess
        .render_transition(&page_id("p1"), &page_id("p2"), &morph_only_spec(0.875))
        .unwrap();

    // Blended #fde047 at u_alpha=0.583 over white gives ~(254, 237, 151): high R/G, low B.
    let is_yellow_pill =
        |px: [u8; 4]| px[0] > 210 && px[1] > 205 && px[2] < 195 && px[1] > px[2] + 35;
    let is_dark_text = |px: [u8; 4]| {
        px[0] < 175
            && px[1] < 175
            && px[2] < 175
            && px[0].abs_diff(px[1]) < 35
            && px[1].abs_diff(px[2]) < 35
    };
    let pixel_bbox = |frame: &RasterFrame,
                      x0: u32,
                      y0: u32,
                      x1: u32,
                      y1: u32,
                      pred: &dyn Fn([u8; 4]) -> bool|
     -> Option<[u32; 4]> {
        let mut min_x = u32::MAX;
        let mut min_y = u32::MAX;
        let mut max_x = 0_u32;
        let mut max_y = 0_u32;
        let x1 = x1.min(frame.width());
        let y1 = y1.min(frame.height());
        for y in y0..y1 {
            for x in x0..x1 {
                if pred(pixel_at(frame, x, y)) {
                    min_x = min_x.min(x);
                    min_y = min_y.min(y);
                    max_x = max_x.max(x);
                    max_y = max_y.max(y);
                }
            }
        }
        (min_x <= max_x).then_some([min_x, min_y, max_x, max_y])
    };

    // 1. Unmatched parent Backdrop at p=0.125: tracks moving bar & encloses shifted text with zero drift.
    let par_sh_x0 = ((bd_par[0][0] + dx_par as f32 - 6.0).max(0.0) * 2.0) as u32;
    let par_sh_y0 = ((bd_par[0][1] + dy_par as f32 - 6.0).max(0.0) * 2.0) as u32;
    let par_sh_x1 = ((bd_par[0][2] + dx_par as f32 + 6.0) * 2.0) as u32;
    let par_sh_y1 = ((bd_par[0][3] + dy_par as f32 + 6.0) * 2.0) as u32;
    let par_pill_bb = pixel_bbox(
        &f_125,
        par_sh_x0,
        par_sh_y0,
        par_sh_x1,
        par_sh_y1,
        &is_yellow_pill,
    )
    .expect("unmatched parent yellow backdrop pill must render at shifted p=0.125 position");
    let par_text_bb = pixel_bbox(
        &f_125,
        par_sh_x0,
        par_sh_y0,
        par_sh_x1,
        par_sh_y1,
        &is_dark_text,
    )
    .expect("unmatched parent label text must render at shifted p=0.125 position");
    assert!(
        par_pill_bb[0] <= par_text_bb[0]
            && par_pill_bb[2] >= par_text_bb[2]
            && par_pill_bb[1] <= par_text_bb[1]
            && par_pill_bb[3] >= par_text_bb[3],
        "unmatched parent backdrop pill {par_pill_bb:?} must fully enclose shifted label text {par_text_bb:?}"
    );
    let exp_par_cx = ((0.5 * (bd_par[0][0] + bd_par[0][2]) + dx_par as f32) * 2.0).round() as i32;
    let exp_par_cy = ((0.5 * (bd_par[0][1] + bd_par[0][3]) + dy_par as f32) * 2.0).round() as i32;
    let got_par_cx = ((par_pill_bb[0] + par_pill_bb[2]) / 2) as i32;
    let got_par_cy = ((par_pill_bb[1] + par_pill_bb[3]) / 2) as i32;
    assert!(
        (got_par_cx - exp_par_cx).abs() <= 2 && (got_par_cy - exp_par_cy).abs() <= 2,
        "unmatched parent backdrop pill center ({got_par_cx},{got_par_cy}) drifted from expected ({exp_par_cx},{exp_par_cy})"
    );
    // Mid-transition p=0.5: both unmatched parent and child backdrops are invisible (AnnotationFade).
    assert_eq!(
        count_pixels_in_rect(
            &f_500,
            par_sh_x0,
            par_sh_y0,
            par_sh_x1,
            par_sh_y1,
            is_yellow_pill
        ),
        0,
        "unmatched parent backdrop must be invisible at p=0.5"
    );

    // 2. Unmatched child Backdrop at p=0.875: tracks moving bar & encloses shifted text with zero drift.
    let ch_sh_x0 = ((bd_ch[0][0] + dx_ch as f32 - 6.0).max(0.0) * 2.0) as u32;
    let ch_sh_y0 = ((bd_ch[0][1] + dy_ch as f32 - 6.0).max(0.0) * 2.0) as u32;
    let ch_sh_x1 = ((bd_ch[0][2] + dx_ch as f32 + 6.0) * 2.0) as u32;
    let ch_sh_y1 = ((bd_ch[0][3] + dy_ch as f32 + 6.0) * 2.0) as u32;
    assert_eq!(
        count_pixels_in_rect(
            &f_500,
            ch_sh_x0,
            ch_sh_y0,
            ch_sh_x1,
            ch_sh_y1,
            is_yellow_pill
        ),
        0,
        "unmatched child backdrop must be invisible at p=0.5"
    );
    let ch_pill_bb = pixel_bbox(
        &f_875,
        ch_sh_x0,
        ch_sh_y0,
        ch_sh_x1,
        ch_sh_y1,
        &is_yellow_pill,
    )
    .expect("unmatched child yellow backdrop pill must render at shifted p=0.875 position");
    let ch_text_bb = pixel_bbox(
        &f_875,
        ch_sh_x0,
        ch_sh_y0,
        ch_sh_x1,
        ch_sh_y1,
        &is_dark_text,
    )
    .expect("unmatched child label text must render at shifted p=0.875 position");
    assert!(
        ch_pill_bb[0] <= ch_text_bb[0]
            && ch_pill_bb[2] >= ch_text_bb[2]
            && ch_pill_bb[1] <= ch_text_bb[1]
            && ch_pill_bb[3] >= ch_text_bb[3],
        "unmatched child backdrop pill {ch_pill_bb:?} must fully enclose shifted label text {ch_text_bb:?}"
    );
    let exp_ch_cx = ((0.5 * (bd_ch[0][0] + bd_ch[0][2]) + dx_ch as f32) * 2.0).round() as i32;
    let exp_ch_cy = ((0.5 * (bd_ch[0][1] + bd_ch[0][3]) + dy_ch as f32) * 2.0).round() as i32;
    let got_ch_cx = ((ch_pill_bb[0] + ch_pill_bb[2]) / 2) as i32;
    let got_ch_cy = ((ch_pill_bb[1] + ch_pill_bb[3]) / 2) as i32;
    assert!(
        (got_ch_cx - exp_ch_cx).abs() <= 2 && (got_ch_cy - exp_ch_cy).abs() <= 2,
        "unmatched child backdrop pill center ({got_ch_cx},{got_ch_cy}) drifted from expected ({exp_ch_cx},{exp_ch_cy})"
    );

    // 3. Exact Split(p) == Merge(1 - p) parity across dyadic progress values.
    for p in [0.125_f32, 0.5, 0.875] {
        let fs = sess
            .render_transition(&page_id("p1"), &page_id("p2"), &morph_only_spec(p))
            .unwrap();
        let fm = sess
            .render_transition(&page_id("p2"), &page_id("p1"), &morph_only_spec(1.0 - p))
            .unwrap();
        assert_eq!(
            fs.pixels(),
            fm.pixels(),
            "unmatched edge-tracked Backdrop Split({p}) must equal Merge({}) bit-for-bit",
            1.0 - p
        );
    }
}

#[test]
fn spec8_scenario7_hidden_subsets_ylim_clipping_symmetry_and_endpoint_exactness() {
    let fonts = latin_fonts();
    let images = ImageAssets::new();

    // (a) & (b) Partial hidden child subset (N_vis = 2) and all-hidden (N_vis = 0) via to_state.
    let base_a = json!({
        "type": "box",
        "width": 320.0,
        "height": 200.0,
        "child": {
            "type": "chart",
            "id": "hid",
            "spec": {
                "type": "timelineBars",
                "categories": ["Q1"],
                "values": [90.0],
                "actualColor": "#1d4ed8",
                "yLim": [0.0, 110.0],
                "showValues": false,
                "gridlines": "hidden",
                "legendLoc": "none"
            }
        }
    });
    let base_b = json!({
        "type": "box",
        "width": 320.0,
        "height": 200.0,
        "child": {
            "type": "chart",
            "id": "hid",
            "spec": {
                "type": "stackedTimelineBars",
                "categories": ["Q1"],
                "series": [
                    { "name": "S1", "values": [30.0], "color": "#1d4ed8" },
                    { "name": "S2", "values": [30.0], "color": "#1d4ed8" },
                    { "name": "S3", "values": [30.0], "color": "#1d4ed8" }
                ],
                "yLim": [0.0, 110.0],
                "showTotals": false,
                "gridlines": "hidden",
                "legendLoc": "none"
            }
        }
    });
    let comp_hid = compile(
        &two_page_doc(320.0, 200.0, base_a, base_b).to_string(),
        &fonts,
        &images,
    )
    .unwrap();
    assert!(!comp_hid.has_errors(), "{:?}", comp_hid.diagnostics());

    // Hide 1 of 3 segments -> N_vis = 2 partitions parent gaplessly with zero hole at p=0.005!
    let hide_one = FrameState {
        overrides: vec![TargetOverride {
            target: FrameTarget::Chart {
                id: "hid".to_owned(),
                target: ChartTarget::StackedSegment {
                    category_index: 0,
                    series_index: 1,
                },
                part: None,
            },
            opacity: Some(0.0),
            transform: None,
            wipe: None,
            stroke_reveal: None,
        }],
        emphasis_boxes: Vec::new(),
        spotlight: None,
        camera: None,
    };
    let ov_hide_one = validate_chart_ov_for_test(&comp_hid, 1, "hid", &hide_one);
    let plan_n2 = extract_split_plan_for_test(&comp_hid, 0, 1, "hid", None, Some(&ov_hide_one));
    assert_eq!(plan_n2.groups.len(), 1);
    let (parent_rect, slices, _) = expect_rect_plan(&plan_n2.groups[0].geometry);
    assert_eq!(slices.len(), 2);
    let h_sum: f64 = slices.iter().map(|s| s.start_rect.height()).sum();
    assert!((h_sum - parent_rect.height()).abs() < 1e-6);

    let mut sess_hid = comp_hid
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.5 },
        })
        .unwrap();
    let ref_hid_a = sess_hid.render_frame(&page_id("p1"), None).unwrap();
    // At p=0.0001 (near 0+), hiding the middle segment still partitions parent R gaplessly with
    // zero missing middle chunk! (At larger p, S1 and S3 smoothly separate to open the hidden gap.)
    let f_n2_0001 = sess_hid
        .render_transition(
            &page_id("p1"),
            &page_id("p2"),
            &TransitionSpec {
                kind: TransitionKind::Morph {
                    exclude: Vec::new(),
                    pairs: Vec::new(),
                },
                progress: 0.0001,
                from_state: None,
                to_state: Some(hide_one.clone()),
            },
        )
        .unwrap();
    let bar0 = find_chart_target_rect(&comp_hid, 0, "hid", &ChartTarget::Bar { category_index: 0 });
    let bx0 = ((bar0.x().get() + 3.0) * 1.5).ceil() as u32;
    let by0 = ((bar0.y().get() + 3.0) * 1.5).ceil() as u32;
    let bx1 = ((bar0.x().get() + bar0.width().get() - 3.0) * 1.5).floor() as u32;
    let by1 = ((bar0.y().get() + bar0.height().get() - 3.0) * 1.5).floor() as u32;
    let (hole_diff, hx, hy, hp, hr) =
        max_channel_diff_in_rect(&f_n2_0001, &ref_hid_a, bx0, by0, bx1, by1);
    assert!(
        hole_diff <= 2,
        "N_vis=2 must partition parent gaplessly with zero hole at p->0+ ({hx},{hy}): {hp:?} vs {hr:?}"
    );
    // Hiding the top segment leaves 2 touching visible segments whose seam stays crack-free at p=0.005!
    let hide_top = FrameState {
        overrides: vec![TargetOverride {
            target: FrameTarget::Chart {
                id: "hid".to_owned(),
                target: ChartTarget::StackedSegment {
                    category_index: 0,
                    series_index: 2,
                },
                part: None,
            },
            opacity: Some(0.0),
            transform: None,
            wipe: None,
            stroke_reveal: None,
        }],
        emphasis_boxes: Vec::new(),
        spotlight: None,
        camera: None,
    };
    let f_n2_top_005 = sess_hid
        .render_transition(
            &page_id("p1"),
            &page_id("p2"),
            &TransitionSpec {
                kind: TransitionKind::Morph {
                    exclude: Vec::new(),
                    pairs: Vec::new(),
                },
                progress: 0.005,
                from_state: None,
                to_state: Some(hide_top),
            },
        )
        .unwrap();
    let (top_diff, tx, ty, tp, tr) =
        max_channel_diff_in_rect(&f_n2_top_005, &ref_hid_a, bx0, by0, bx1, by1);
    assert!(
        top_diff <= 2,
        "N_vis=2 touching subset must have zero hairline crack at p=0.005 ({tx},{ty}): {tp:?} vs {tr:?}"
    );

    // Hide ALL 3 segments -> N_vis = 0 skips splitting cleanly!
    let hide_all = FrameState {
        overrides: vec![TargetOverride {
            target: FrameTarget::ChartRole {
                id: "hid".to_owned(),
                role: ChartRole::Data,
            },
            opacity: Some(0.0),
            transform: None,
            wipe: None,
            stroke_reveal: None,
        }],
        emphasis_boxes: Vec::new(),
        spotlight: None,
        camera: None,
    };
    let ov_hide_all = validate_chart_ov_for_test(&comp_hid, 1, "hid", &hide_all);
    let plan_n0 = extract_split_plan_for_test(&comp_hid, 0, 1, "hid", None, Some(&ov_hide_all));
    assert!(
        plan_n0.groups.is_empty(),
        "N_vis=0 must skip splitting and exit parent cleanly"
    );

    // (c) Explicit y_lim clipping: BOTH-clipped AND ONE-SIDED clipped (including TreemapGroup card!).
    let clip_bar = json!({
        "type": "box",
        "padding": { "top": 24.0, "right": 12.0, "bottom": 12.0, "left": 12.0 },
        "child": {
            "type": "box",
            "width": 296.0,
            "height": 164.0,
            "child": {
                "type": "chart",
                "id": "cl",
                "spec": {
                    "type": "timelineBars",
                    "categories": ["US", "EU"],
                    "values": [140.0, 120.0],
                    "actualColor": "#dc2626",
                    "yLim": [0.0, 50.0],
                    "showValues": false,
                    "gridlines": "hidden",
                    "legendLoc": "none"
                }
            }
        }
    });
    let clip_stacked = json!({
        "type": "box",
        "padding": { "top": 24.0, "right": 12.0, "bottom": 12.0, "left": 12.0 },
        "child": {
            "type": "box",
            "width": 296.0,
            "height": 164.0,
            "child": {
                "type": "chart",
                "id": "cl",
                "spec": {
                    "type": "stackedTimelineBars",
                    "categories": ["US", "EU"],
                    "series": [
                        { "name": "S1", "values": [70.0, 60.0], "color": "#dc2626" },
                        { "name": "S2", "values": [70.0, 60.0], "color": "#2563eb" }
                    ],
                    "yLim": [0.0, 50.0],
                    "showTotals": false,
                    "gridlines": "hidden",
                    "legendLoc": "none"
                }
            }
        }
    });
    let comp_both_clip = compile(
        &two_page_doc(320.0, 200.0, clip_bar.clone(), clip_stacked.clone()).to_string(),
        &fonts,
        &images,
    )
    .unwrap();
    let mut sess_bc = comp_both_clip
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.0 },
        })
        .unwrap();
    let is_bar_paint = |px: [u8; 4]| px[0] < 245 || px[1] < 245 || px[2] < 245;
    for p in [0.005_f32, 0.25, 0.5, 0.75, 0.995] {
        let f = sess_bc
            .render_transition(&page_id("p1"), &page_id("p2"), &morph_only_spec(p))
            .unwrap();
        // Top margin strip [y=0..18] is strictly above the y_lim plot box -> zero bar leak!
        let leak = count_pixels_in_rect(&f, 40, 0, 280, 18, is_bar_paint);
        assert_eq!(
            leak, 0,
            "both-clipped y_lim split must not leak bar paint into top margin at p={p}"
        );
    }

    // One-sided clip: clipped timelineBars(yLim:[0,50]) -> unclipped groupedTreemap(Squarified)
    // protects BOTH splitting tiles AND companion TreemapGroup cards at p=0.005!
    let clip_gtm = json!({
        "type": "box",
        "padding": { "top": 24.0, "right": 12.0, "bottom": 12.0, "left": 12.0 },
        "child": {
            "type": "box",
            "width": 296.0,
            "height": 164.0,
            "child": {
                "type": "chart",
                "id": "cl",
                "spec": {
                    "type": "groupedTreemap",
                    "tiling": "squarified",
                    "groupLabels": "none",
                    "tileLabels": "none",
                    "groups": [
                        { "label": "US", "items": [{ "label": "A", "value": 60.0 }, { "label": "B", "value": 40.0 }] },
                        { "label": "EU", "items": [{ "label": "C", "value": 50.0 }, { "label": "D", "value": 50.0 }] }
                    ]
                }
            }
        }
    });
    let comp_one_clip = compile(
        &two_page_doc(320.0, 200.0, clip_bar, clip_gtm).to_string(),
        &fonts,
        &images,
    )
    .unwrap();
    let mut sess_oc = comp_one_clip
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.0 },
        })
        .unwrap();
    let f_oc_005 = sess_oc
        .render_transition(&page_id("p1"), &page_id("p2"), &morph_only_spec(0.005))
        .unwrap();
    let leak_oc = count_pixels_in_rect(&f_oc_005, 40, 0, 280, 16, is_bar_paint);
    assert_eq!(
        leak_oc, 0,
        "one-sided clipped timelineBars(yLim) -> groupedTreemap must not leak above clip at p=0.005"
    );

    // Reverse one-sided clip (None, Some(r_many)): unclipped treemap -> clipped stackedTimelineBars(yLim:[0,50])!
    let clip_tm = json!({
        "type": "box",
        "padding": { "top": 24.0, "right": 12.0, "bottom": 12.0, "left": 12.0 },
        "child": {
            "type": "box",
            "width": 296.0,
            "height": 164.0,
            "child": {
                "type": "chart",
                "id": "cl",
                "spec": {
                    "type": "treemap",
                    "tileLabels": "none",
                    "items": [
                        { "label": "US", "value": 140.0, "color": "#dc2626" },
                        { "label": "EU", "value": 120.0, "color": "#2563eb" }
                    ]
                }
            }
        }
    });
    let comp_rev_clip = compile(
        &two_page_doc(320.0, 200.0, clip_tm, clip_stacked).to_string(),
        &fonts,
        &images,
    )
    .unwrap();
    let mut sess_rc = comp_rev_clip
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.0 },
        })
        .unwrap();
    let f_rc_995 = sess_rc
        .render_transition(&page_id("p1"), &page_id("p2"), &morph_only_spec(0.995))
        .unwrap();
    let leak_rc = count_pixels_in_rect(&f_rc_995, 40, 0, 280, 16, is_bar_paint);
    assert_eq!(
        leak_rc, 0,
        "one-sided clipped treemap -> stackedTimelineBars(yLim) must not leak above clip at p=0.995"
    );

    // (d) & (e) Exact Split(p) == Merge(1-p) for dyadic p in {0.25, 0.5, 0.75} AND byte-exact p=0/1.
    let sym_a = json!({
        "type": "box",
        "width": 320.0,
        "height": 200.0,
        "child": {
            "type": "chart",
            "id": "sym",
            "spec": {
                "type": "timelineBars",
                "categories": ["Q1", "Q2"],
                "values": [100.0, 80.0],
                "valueFmt": "${:,.0f}M",
                "yLim": [0.0, 160.0],
                "showValues": true,
                "legendLoc": "none"
            }
        }
    });
    let sym_b = json!({
        "type": "box",
        "width": 320.0,
        "height": 200.0,
        "child": {
            "type": "chart",
            "id": "sym",
            "spec": {
                "type": "stackedTimelineBars",
                "categories": ["Q1", "Q2"],
                "series": [
                    { "name": "A", "values": [70.0, 50.0] },
                    { "name": "B", "values": [50.0, 30.0] }
                ],
                "valueFmt": "${:,.0f}M",
                "yLim": [0.0, 160.0],
                "showTotals": true,
                "segmentLabels": "fit",
                "legendLoc": "none"
            }
        }
    });
    let comp_sym = compile(
        &two_page_doc(320.0, 200.0, sym_a, sym_b).to_string(),
        &fonts,
        &images,
    )
    .unwrap();
    let mut sess_sym = comp_sym
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 2.0 },
        })
        .unwrap();
    let end_p1 = sess_sym.render_frame(&page_id("p1"), None).unwrap();
    let end_p2 = sess_sym.render_frame(&page_id("p2"), None).unwrap();
    assert_eq!(
        sess_sym
            .render_transition(&page_id("p1"), &page_id("p2"), &morph_only_spec(0.0))
            .unwrap()
            .pixels(),
        end_p1.pixels()
    );
    assert_eq!(
        sess_sym
            .render_transition(&page_id("p1"), &page_id("p2"), &morph_only_spec(1.0))
            .unwrap()
            .pixels(),
        end_p2.pixels()
    );
    assert_eq!(
        sess_sym
            .render_transition(&page_id("p2"), &page_id("p1"), &morph_only_spec(0.0))
            .unwrap()
            .pixels(),
        end_p2.pixels()
    );
    assert_eq!(
        sess_sym
            .render_transition(&page_id("p2"), &page_id("p1"), &morph_only_spec(1.0))
            .unwrap()
            .pixels(),
        end_p1.pixels()
    );
    for p in [0.25_f32, 0.5, 0.75] {
        let s = sess_sym
            .render_transition(&page_id("p1"), &page_id("p2"), &morph_only_spec(p))
            .unwrap();
        let m = sess_sym
            .render_transition(&page_id("p2"), &page_id("p1"), &morph_only_spec(1.0 - p))
            .unwrap();
        assert_eq!(
            s.pixels(),
            m.pixels(),
            "Split({p}) must equal Merge({}) byte-for-bit",
            1.0 - p
        );
    }
}

#[test]
fn spec8_scenario8_non_heuristic_rejections_football_field_variance_bridge_and_same_node() {
    let fonts = latin_fonts();
    let images = ImageAssets::new();

    let wrap = |spec: Value| {
        json!({
            "type": "box",
            "width": 320.0,
            "height": 200.0,
            "child": {
                "type": "chart",
                "id": "c",
                "spec": spec
            }
        })
    };

    // (a) Heuristic-free: timelineBars(["Total"]) -> timelineBars(["Q1".."Q4"]) => 0 split groups.
    let comp_a = compile(
        &two_page_doc(
            320.0,
            200.0,
            wrap(json!({
                "type": "timelineBars",
                "categories": ["Total"],
                "values": [100.0],
                "showValues": false,
                "legendLoc": "none"
            })),
            wrap(json!({
                "type": "timelineBars",
                "categories": ["Q1", "Q2", "Q3", "Q4"],
                "values": [20.0, 25.0, 30.0, 25.0],
                "showValues": false,
                "legendLoc": "none"
            })),
        )
        .to_string(),
        &fonts,
        &images,
    )
    .unwrap();
    assert!(
        extract_split_plan_for_test(&comp_a, 0, 1, "c", None, None)
            .groups
            .is_empty()
    );

    // (b) multiScenarioLines -> stackedArea => 0 split groups.
    let comp_b = compile(
        &two_page_doc(
            320.0,
            200.0,
            wrap(json!({
                "type": "multiScenarioLines",
                "categories": ["Q1", "Q2"],
                "series": [{ "name": "Total", "values": [50.0, 80.0] }],
                "legendLoc": "none"
            })),
            wrap(json!({
                "type": "stackedArea",
                "categories": ["Q1", "Q2"],
                "series": [
                    { "name": "A", "values": [30.0, 50.0] },
                    { "name": "B", "values": [20.0, 30.0] }
                ],
                "legendLoc": "none"
            })),
        )
        .to_string(),
        &fonts,
        &images,
    )
    .unwrap();
    assert!(
        extract_split_plan_for_test(&comp_b, 0, 1, "c", None, None)
            .groups
            .is_empty()
    );

    // (c) sankey -> sankey => 0 split groups.
    let sk_spec = json!({
        "type": "sankey",
        "stages": [
            { "nodes": [{ "id": "a", "label": "A" }] },
            { "nodes": [{ "id": "b", "label": "B" }] }
        ],
        "links": [{ "source": "a", "target": "b", "value": 50.0 }]
    });
    let comp_c = compile(
        &two_page_doc(320.0, 200.0, wrap(sk_spec.clone()), wrap(sk_spec)).to_string(),
        &fonts,
        &images,
    )
    .unwrap();
    assert!(
        extract_split_plan_for_test(&comp_c, 0, 1, "c", None, None)
            .groups
            .is_empty()
    );

    // (d) footballField Uniform+Bar (eligible) vs Diverging+Bar (ineligible, EVEN WHEN xLim clips
    //     one diverging half leaving only 1 Rect!) vs Dumbbell (ineligible), plus varianceBridge (eligible).
    let gh_target = wrap(json!({
        "type": "groupedHorizontalBars",
        "categories": ["DCF"],
        "series": [
            { "name": "Low", "values": [40.0] },
            { "name": "High", "values": [80.0] }
        ],
        "xLim": [0.0, 100.0],
        "showValues": false,
        "legendLoc": "none"
    }));
    let comp_ff_uniform = compile(
        &two_page_doc(
            320.0,
            200.0,
            wrap(json!({
                "type": "footballField",
                "style": "bar",
                "colorMode": "uniform",
                "ranges": [{ "label": "DCF", "low": 40.0, "high": 80.0 }],
                "xLim": [0.0, 100.0],
                "showValues": false,
                "legendLoc": "none"
            })),
            gh_target.clone(),
        )
        .to_string(),
        &fonts,
        &images,
    )
    .unwrap();
    assert_eq!(
        extract_split_plan_for_test(&comp_ff_uniform, 0, 1, "c", None, None)
            .groups
            .len(),
        1,
        "footballField Uniform+Bar must be eligible"
    );

    // Diverging with xLim clipping the low half away -> still NonSplit!
    let comp_ff_div_clipped = compile(
        &two_page_doc(
            320.0,
            200.0,
            wrap(json!({
                "type": "footballField",
                "style": "bar",
                "colorMode": "diverging",
                "ranges": [{ "label": "DCF", "low": -20.0, "midpoint": 0.0, "high": 80.0 }],
                "xLim": [0.0, 100.0],
                "showValues": false,
                "legendLoc": "none"
            })),
            gh_target.clone(),
        )
        .to_string(),
        &fonts,
        &images,
    )
    .unwrap();
    assert!(
        extract_split_plan_for_test(&comp_ff_div_clipped, 0, 1, "c", None, None)
            .groups
            .is_empty(),
        "footballField Diverging must remain NonSplit even when xLim clips one half down to 1 Rect"
    );

    let comp_ff_dumbbell = compile(
        &two_page_doc(
            320.0,
            200.0,
            wrap(json!({
                "type": "footballField",
                "style": "dumbbell",
                "colorMode": "uniform",
                "ranges": [{ "label": "DCF", "low": 40.0, "high": 80.0 }],
                "xLim": [0.0, 100.0],
                "showValues": false,
                "legendLoc": "none"
            })),
            gh_target,
        )
        .to_string(),
        &fonts,
        &images,
    )
    .unwrap();
    assert!(
        extract_split_plan_for_test(&comp_ff_dumbbell, 0, 1, "c", None, None)
            .groups
            .is_empty(),
        "footballField Dumbbell must remain NonSplit"
    );

    // varianceBridge BridgeStep -> stackedTimelineBars is eligible!
    let comp_bridge = compile(
        &two_page_doc(
            320.0,
            200.0,
            wrap(json!({
                "type": "varianceBridge",
                "steps": [
                    { "label": "Start", "kind": "total", "value": 80.0 },
                    { "label": "End", "kind": "total", "value": 100.0 }
                ],
                "showValues": false,
                "legendLoc": "none"
            })),
            wrap(json!({
                "type": "stackedTimelineBars",
                "categories": ["Start", "End"],
                "series": [
                    { "name": "S1", "values": [50.0, 60.0] },
                    { "name": "S2", "values": [30.0, 40.0] }
                ],
                "showTotals": false,
                "legendLoc": "none"
            })),
        )
        .to_string(),
        &fonts,
        &images,
    )
    .unwrap();
    assert_eq!(
        extract_split_plan_for_test(&comp_bridge, 0, 1, "c", None, None)
            .groups
            .len(),
        2,
        "varianceBridge BridgeStep must participate in Spec 8 Rect splitting"
    );

    // (e) Non-rect shapes handled by Spec 9 Contour splitting while pure-Rect pairs stay on Rect.
    let stacked_target = wrap(json!({
        "type": "stackedTimelineBars",
        "categories": ["A", "B"],
        "series": [
            { "name": "S1", "values": [30.0, 40.0] },
            { "name": "S2", "values": [20.0, 10.0] }
        ],
        "showTotals": false,
        "legendLoc": "none"
    }));
    for non_rect_spec in [
        json!({
            "type": "pie",
            "slices": [{ "label": "A", "value": 50.0 }, { "label": "B", "value": 50.0 }],
            "sliceLabels": "none",
            "legendLoc": "none"
        }),
        json!({
            "type": "donut",
            "slices": [{ "label": "A", "value": 50.0 }, { "label": "B", "value": 50.0 }],
            "sliceLabels": "none",
            "legendLoc": "none"
        }),
        json!({
            "type": "timelineBars",
            "style": "lollipop",
            "categories": ["A", "B"],
            "values": [50.0, 50.0],
            "showValues": false,
            "legendLoc": "none"
        }),
    ] {
        let comp_nr = compile(
            &two_page_doc(320.0, 200.0, wrap(non_rect_spec), stacked_target.clone()).to_string(),
            &fonts,
            &images,
        )
        .unwrap();
        let nr_plan = extract_split_plan_for_test(&comp_nr, 0, 1, "c", None, None);
        assert_eq!(
            nr_plan.groups.len(),
            2,
            "pie/donut/lollipop parents must plan 2 Spec 9 Contour split groups"
        );
        for grp in &nr_plan.groups {
            match &grp.geometry {
                crate::compiler::emit::raster::morph_chart_split::SplitGeometryPlan::Contour {
                    slices,
                    ..
                } => assert_eq!(slices.len(), 2),
                crate::compiler::emit::raster::morph_chart_split::SplitGeometryPlan::Rect {
                    ..
                }
                | crate::compiler::emit::raster::morph_chart_split::SplitGeometryPlan::SingleContourFallback {
                    ..
                } => panic!("expected SplitGeometryPlan::Contour for pie/donut/lollipop"),
            }
        }
    }

    // Bar -> multi-series scatter: Circle series 'Alpha' plans Contour while Square series 'Beta' stays Rect!
    let comp_circ_sc = compile(
        &two_page_doc(
            320.0,
            200.0,
            wrap(json!({
                "type": "timelineBars",
                "categories": ["Alpha", "Beta"],
                "values": [50.0, 50.0],
                "showValues": false,
                "legendLoc": "none"
            })),
            wrap(json!({
                "type": "scatter",
                "legendLoc": "none",
                "series": [
                    { "name": "Alpha", "shape": "circle", "points": [{ "x": 1.0, "y": 2.0 }, { "x": 3.0, "y": 4.0 }] },
                    { "name": "Beta", "shape": "square", "points": [{ "x": 2.0, "y": 3.0 }, { "x": 4.0, "y": 5.0 }] }
                ]
            })),
        )
        .to_string(),
        &fonts,
        &images,
    )
    .unwrap();
    let plan_circ = extract_split_plan_for_test(&comp_circ_sc, 0, 1, "c", None, None);
    assert_eq!(
        plan_circ.groups.len(),
        2,
        "Circle series 'Alpha' must plan Contour while Square series 'Beta' stays Rect"
    );
    match &plan_circ.groups[0].geometry {
        crate::compiler::emit::raster::morph_chart_split::SplitGeometryPlan::Contour {
            slices,
            ..
        } => assert_eq!(slices.len(), 2),
        crate::compiler::emit::raster::morph_chart_split::SplitGeometryPlan::Rect { .. }
        | crate::compiler::emit::raster::morph_chart_split::SplitGeometryPlan::SingleContourFallback {
            ..
        } => panic!("Circle series 'Alpha' must plan Contour"),
    }
    let (_, beta_sc_slices, _) = expect_rect_plan(&plan_circ.groups[1].geometry);
    assert_eq!(beta_sc_slices.len(), 2);

    // Axis 2 mixed Square + Circle children under one parent: P1 has Square (S1) + Circle (S2) ->
    // plans Spec 9 Contour, while pure-Square P2 (S1 + S3) stays on Spec 8 Rect!
    let comp_mixed_sc = compile(
        &two_page_doc(
            320.0,
            200.0,
            wrap(json!({
                "type": "timelineBars",
                "categories": ["P1", "P2"],
                "values": [50.0, 50.0],
                "showValues": false,
                "legendLoc": "none"
            })),
            wrap(json!({
                "type": "scatter",
                "legendLoc": "none",
                "series": [
                    {
                        "name": "S1",
                        "shape": "square",
                        "points": [
                            { "x": 1.0, "y": 2.0, "label": "P1" },
                            { "x": 2.0, "y": 3.0, "label": "P2" }
                        ]
                    },
                    {
                        "name": "S2",
                        "shape": "circle",
                        "points": [
                            { "x": 3.0, "y": 4.0, "label": "P1" }
                        ]
                    },
                    {
                        "name": "S3",
                        "shape": "square",
                        "points": [
                            { "x": 4.0, "y": 5.0, "label": "P2" }
                        ]
                    }
                ]
            })),
        )
        .to_string(),
        &fonts,
        &images,
    )
    .unwrap();
    let plan_mixed = extract_split_plan_for_test(&comp_mixed_sc, 0, 1, "c", None, None);
    assert_eq!(
        plan_mixed.groups.len(),
        2,
        "mixed Square+Circle 'P1' must plan Contour while pure-Square 'P2' stays Rect"
    );
    assert_eq!(
        plan_mixed.groups[0].axis_mode,
        crate::compiler::emit::raster::morph_chart_split::SplitAxisMode::Axis2SeriesExpansion
    );
    assert_eq!(
        plan_mixed.groups[1].axis_mode,
        crate::compiler::emit::raster::morph_chart_split::SplitAxisMode::Axis2SeriesExpansion
    );
    match &plan_mixed.groups[0].geometry {
        crate::compiler::emit::raster::morph_chart_split::SplitGeometryPlan::Contour {
            slices: p1_slices,
            ..
        } => assert_eq!(p1_slices.len(), 2, "P1 must split into both Square+Circle children"),
        crate::compiler::emit::raster::morph_chart_split::SplitGeometryPlan::Rect { .. }
        | crate::compiler::emit::raster::morph_chart_split::SplitGeometryPlan::SingleContourFallback {
            ..
        } => panic!("mixed Square+Circle P1 must plan Contour"),
    }
    let (_, p2_slices, _) = expect_rect_plan(&plan_mixed.groups[1].geometry);
    assert_eq!(
        p2_slices.len(),
        2,
        "P2 must split into both Square children via Spec 8 Rect"
    );
    assert_eq!(plan_mixed.claimed_a.len(), 2);
    assert_eq!(plan_mixed.claimed_b.len(), 4);
    assert!(
        plan_mixed
            .tracked_parent_a
            .contains_key(&ChartTarget::Bar { category_index: 0 })
            && plan_mixed
                .tracked_parent_a
                .contains_key(&ChartTarget::Bar { category_index: 1 }),
        "both P1 and P2 parents must appear in tracked_parent_a"
    );
    assert!(
        plan_mixed
            .tracked_child_b
            .contains_key(&ChartTarget::XyPoint {
                series_index: 0,
                point_index: 0,
            })
            && plan_mixed
                .tracked_child_b
                .contains_key(&ChartTarget::XyPoint {
                    series_index: 1,
                    point_index: 0,
                })
            && plan_mixed
                .tracked_child_b
                .contains_key(&ChartTarget::XyPoint {
                    series_index: 0,
                    point_index: 1,
                })
            && plan_mixed
                .tracked_child_b
                .contains_key(&ChartTarget::XyPoint {
                    series_index: 2,
                    point_index: 0,
                }),
        "all 4 P1 & P2 children must be tracked"
    );

    // (f) same_node == true skips Pass 2 completely and renders byte-exact resting output.
    assert!(
        extract_split_plan_for_test(&comp_bridge, 0, 0, "c", None, None)
            .groups
            .is_empty()
    );
    let mut sess_same = comp_bridge
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.0 },
        })
        .unwrap();
    let rest = sess_same.render_frame(&page_id("p1"), None).unwrap();
    let mid_same = sess_same
        .render_transition(&page_id("p1"), &page_id("p1"), &morph_only_spec(0.5))
        .unwrap();
    assert_eq!(rest.pixels(), mid_same.pixels());
}

// ============================================================================
// Spec 9: 1-to-N Chart Split & N-to-1 Merge Contour Morphing pixel-level tests
// ============================================================================

fn expect_contour_plan(
    geom: &crate::compiler::emit::raster::morph_chart_split::SplitGeometryPlan,
) -> (
    crate::compiler::emit::raster::morph_chart_split::RectF64,
    &[crate::compiler::emit::raster::morph_chart_split::ContourSplitSlice],
    bool,
) {
    use crate::compiler::emit::raster::morph_chart_split::SplitGeometryPlan;
    match geom {
        SplitGeometryPlan::Contour {
            parent_bbox,
            slices,
            targets_pairwise_disjoint,
            ..
        } => (*parent_bbox, slices.as_slice(), *targets_pairwise_disjoint),
        SplitGeometryPlan::Rect { .. } => {
            panic!("expected SplitGeometryPlan::Contour, got Rect")
        }
        SplitGeometryPlan::SingleContourFallback { .. } => {
            panic!("expected SplitGeometryPlan::Contour, got SingleContourFallback")
        }
    }
}

fn contour_centroid(pts: &[(f64, f64)]) -> (f64, f64) {
    let n = pts.len() as f64;
    let sx: f64 = pts.iter().map(|p| p.0).sum();
    let sy: f64 = pts.iter().map(|p| p.1).sum();
    (sx / n, sy / n)
}

#[test]
fn spec9_scenario1_pie_donut_axis1_axis2_stacked_grouped_treemap() {
    use crate::compiler::emit::raster::morph_chart_split::{
        RectF64, SplitAxisMode, SplitGeometryPlan, diamond_angle_cw,
    };

    let fonts = latin_fonts();
    let images = ImageAssets::new();

    // (a) Multi-slice pie (dominant 270° slice + 24% slice + tiny 3.6° slice with outside leader)
    //     -> Axis 1 stackedTimelineBars with companion StackCategory total labels (Spec 7 ticking)
    //     and seam separators.
    let pie_a = json!({
        "type": "box",
        "width": 360.0,
        "height": 220.0,
        "child": {
            "type": "chart",
            "id": "ps",
            "spec": {
                "type": "pie",
                "slices": [
                    { "label": "Alpha", "value": 75.0, "color": "#2563eb" },
                    { "label": "Beta", "value": 24.0, "color": "#16a34a" },
                    { "label": "Gamma", "value": 1.0, "color": "#f59e0b" }
                ],
                "valueFmt": "${:,.0f}M",
                "sliceLabels": "value",
                "labelPlacement": "outside",
                "legendLoc": "none"
            }
        }
    });
    let stacked_b = json!({
        "type": "box",
        "width": 360.0,
        "height": 220.0,
        "child": {
            "type": "chart",
            "id": "ps",
            "spec": {
                "type": "stackedTimelineBars",
                "categories": ["Alpha", "Beta", "Gamma"],
                "series": [
                    { "name": "Core", "values": [60.0, 20.0, 15.0], "color": "#2563eb" },
                    { "name": "Cloud", "values": [50.0, 15.0, 10.0], "color": "#16a34a" },
                    { "name": "Edge", "values": [40.0, 10.0, 5.0], "color": "#f59e0b" }
                ],
                "valueFmt": "${:,.0f}M",
                "showTotals": true,
                "segmentLabels": "none",
                "gridlines": "hidden",
                "legendLoc": "none"
            }
        }
    });
    let comp_ps = compile(
        &two_page_doc(360.0, 220.0, pie_a, stacked_b).to_string(),
        &fonts,
        &images,
    )
    .unwrap();
    assert!(!comp_ps.has_errors(), "{:?}", comp_ps.diagnostics());

    let plan_ps = extract_split_plan_for_test(&comp_ps, 0, 1, "ps", None, None);
    assert_eq!(
        plan_ps.groups.len(),
        3,
        "all 3 pie slices including tiny 3.6° Gamma must plan Contour"
    );
    assert_eq!(
        plan_ps.matched_companion_labels.len(),
        3,
        "pie outside labels must pair with StackCategory totals for Spec 7 ticking"
    );

    // Dominant 270° Alpha: verify 3 non-degenerate 64-vertex slices ordered monotonically along stacked Y.
    let (alpha_pb, alpha_slices, alpha_disjoint) = expect_contour_plan(&plan_ps.groups[0].geometry);
    assert!(alpha_disjoint);
    assert_eq!(alpha_slices.len(), 3);
    for s in alpha_slices {
        assert_eq!(s.start_points.len(), 64);
        assert_eq!(s.target_points.len(), 64);
    }
    // Assert monotonic 1D stacked-Y ordering along the dominant 270° Alpha wedge (starting at 12:00):
    // sorting target bars ascending by center_y (top -> bottom) must yield strictly increasing
    // clockwise start sub-wedge angles around the pie center without scrambling!
    let alpha_center = alpha_slices[0].start_points[0];
    let mut alpha_by_y: Vec<usize> = (0..alpha_slices.len()).collect();
    alpha_by_y.sort_by(|&a, &b| {
        alpha_slices[a]
            .target_bbox
            .center_y()
            .total_cmp(&alpha_slices[b].target_bbox.center_y())
    });
    let alpha_start_angles: Vec<f64> = alpha_by_y
        .iter()
        .map(|&idx| {
            let (cx, cy) = contour_centroid(&alpha_slices[idx].start_points);
            diamond_angle_cw(cx - alpha_center.0, cy - alpha_center.1, (0.0, -1.0))
        })
        .collect();
    assert!(
        alpha_start_angles.windows(2).all(|w| w[0] < w[1]),
        "270° Alpha 1D stacked-Y sub-wedges must sweep monotonically CW without scrambling: {alpha_start_angles:?}"
    );
    // Tiny 3.6° Gamma must also yield 3 non-degenerate 64-vertex slices.
    let (_, gamma_slices, _) = expect_contour_plan(&plan_ps.groups[2].geometry);
    assert_eq!(gamma_slices.len(), 3);
    for s in gamma_slices {
        assert_eq!(s.start_points.len(), 64);
        assert!(crate::compiler::emit::raster::contour::has_non_degenerate_area(&s.start_points));
    }

    let opts = RasterOptions {
        size: RasterSize::Scale { scale: 2.0 },
    };
    let mut sess_ps = comp_ps.raster_session(&opts).unwrap();
    let ref_a = sess_ps.render_frame(&page_id("p1"), None).unwrap();
    let ref_b = sess_ps.render_frame(&page_id("p2"), None).unwrap();
    let f_000 = sess_ps
        .render_transition(&page_id("p1"), &page_id("p2"), &morph_only_spec(0.0))
        .unwrap();
    let f_001 = sess_ps
        .render_transition(&page_id("p1"), &page_id("p2"), &morph_only_spec(0.01))
        .unwrap();
    let f_050 = sess_ps
        .render_transition(&page_id("p1"), &page_id("p2"), &morph_only_spec(0.5))
        .unwrap();
    let f_100 = sess_ps
        .render_transition(&page_id("p1"), &page_id("p2"), &morph_only_spec(1.0))
        .unwrap();
    assert_eq!(
        f_000.pixels(),
        ref_a.pixels(),
        "p=0.0 must match resting Page A bit-for-bit"
    );
    assert_eq!(
        f_100.pixels(),
        ref_b.pixels(),
        "p=1.0 must match resting Page B bit-for-bit"
    );

    // At p=0.01, check pixels along the interior radial seam of dominant 270° Alpha wedge:
    // zero white hairline cracks (must stay close to blue #2563eb resting wedge interior).
    let (sc0x, sc0y) = contour_centroid(&alpha_slices[0].start_points);
    let (sc1x, sc1y) = contour_centroid(&alpha_slices[1].start_points);
    let seam_mid_x = (0.5 * (sc0x + sc1x) * 2.0).round() as u32;
    let seam_mid_y = (0.5 * (sc0y + sc1y) * 2.0).round() as u32;
    let (max_d_opaque, qx, qy, qp, qr) = max_channel_diff_in_rect(
        &f_001,
        &ref_a,
        seam_mid_x.saturating_sub(3),
        seam_mid_y.saturating_sub(3),
        seam_mid_x + 3,
        seam_mid_y + 3,
    );
    assert!(
        max_d_opaque <= 14,
        "pie->stacked p=0.01 opaque radial seam hairline crack at ({qx},{qy}): {qp:?} vs {qr:?}"
    );

    // Same interior seam check under dimmed 0.25 ChartRole::Data override!
    let dim_state = FrameState {
        overrides: vec![TargetOverride {
            target: FrameTarget::ChartRole {
                id: "ps".to_owned(),
                role: ChartRole::Data,
            },
            opacity: Some(0.25),
            transform: None,
            wipe: None,
            stroke_reveal: None,
        }],
        emphasis_boxes: Vec::new(),
        spotlight: None,
        camera: None,
    };
    let ref_a_dim = sess_ps
        .render_frame(&page_id("p1"), Some(&dim_state))
        .unwrap();
    let f_001_dim = sess_ps
        .render_transition(
            &page_id("p1"),
            &page_id("p2"),
            &TransitionSpec {
                kind: TransitionKind::Morph {
                    exclude: Vec::new(),
                    pairs: Vec::new(),
                },
                progress: 0.01,
                from_state: Some(dim_state.clone()),
                to_state: Some(dim_state),
            },
        )
        .unwrap();
    let (max_d_dim, dqx, dqy, dqp, dqr) = max_channel_diff_in_rect(
        &f_001_dim,
        &ref_a_dim,
        seam_mid_x.saturating_sub(3),
        seam_mid_y.saturating_sub(3),
        seam_mid_x + 3,
        seam_mid_y + 3,
    );
    assert!(
        max_d_dim <= 10,
        "pie->stacked p=0.01 dimmed 0.25 seam crack/darkening at ({dqx},{dqy}): {dqp:?} vs {dqr:?}"
    );

    // At p=0.5, non-background ink occupies the interpolated mid-flight region of Alpha's slices!
    let mid_rect = RectF64::lerp(alpha_pb, alpha_slices[0].target_bbox, 0.5);
    let mid_ink = count_pixels_in_rect(
        &f_050,
        (mid_rect.x0 * 2.0).floor().max(0.0) as u32,
        (mid_rect.y0 * 2.0).floor().max(0.0) as u32,
        (mid_rect.x1 * 2.0).ceil() as u32,
        (mid_rect.y1 * 2.0).ceil() as u32,
        |px| px[0] < 235 || px[1] < 235 || px[2] < 235,
    );
    assert!(
        mid_ink > 200,
        "mid-flight region at p=0.5 must contain substantial interpolated slice ink (got {mid_ink}px)"
    );

    // (b) Multi-slice exact 180° donut -> Axis 2 groupedBars (series-over-time expansion).
    let donut_a = json!({
        "type": "box",
        "width": 360.0,
        "height": 220.0,
        "child": {
            "type": "chart",
            "id": "dg",
            "spec": {
                "type": "donut",
                "innerRadiusRatio": 0.55,
                "slices": [
                    { "label": "Enterprise", "value": 50.0, "color": "#2563eb" },
                    { "label": "SMB", "value": 50.0, "color": "#16a34a" }
                ],
                "sliceLabels": "none",
                "legendLoc": "none"
            }
        }
    });
    let grouped_b = json!({
        "type": "box",
        "width": 360.0,
        "height": 220.0,
        "child": {
            "type": "chart",
            "id": "dg",
            "spec": {
                "type": "groupedBars",
                "categories": ["Q1", "Q2", "Q3"],
                "series": [
                    { "name": "Enterprise", "values": [40.0, 50.0, 60.0], "color": "#2563eb" },
                    { "name": "SMB", "values": [30.0, 35.0, 45.0], "color": "#16a34a" }
                ],
                "showValues": false,
                "gridlines": "hidden",
                "legendLoc": "none"
            }
        }
    });
    let comp_dg = compile(
        &two_page_doc(360.0, 220.0, donut_a, grouped_b).to_string(),
        &fonts,
        &images,
    )
    .unwrap();
    assert!(!comp_dg.has_errors(), "{:?}", comp_dg.diagnostics());
    let plan_dg = extract_split_plan_for_test(&comp_dg, 0, 1, "dg", None, None);
    assert_eq!(plan_dg.groups.len(), 2);
    for grp in &plan_dg.groups {
        assert_eq!(grp.axis_mode, SplitAxisMode::Axis2SeriesExpansion);
        let (_, slices, disjoint) = expect_contour_plan(&grp.geometry);
        assert!(disjoint);
        assert_eq!(slices.len(), 3);
    }
    let mut sess_dg = comp_dg.raster_session(&opts).unwrap();
    let dg_001 = sess_dg
        .render_transition(&page_id("p1"), &page_id("p2"), &morph_only_spec(0.01))
        .unwrap();
    // Center hole of the 180°+180° donut stays completely clean white at p=0.01!
    let (ent_pb, _, _) = expect_contour_plan(&plan_dg.groups[0].geometry);
    let (smb_pb, _, _) = expect_contour_plan(&plan_dg.groups[1].geometry);
    let ring_union = ent_pb.union(smb_pb);
    let hole_px = pixel_at(
        &dg_001,
        (ring_union.center_x() * 2.0).round() as u32,
        (ring_union.center_y() * 2.0).round() as u32,
    );
    assert_eq!(
        hole_px,
        [255, 255, 255, 255],
        "180° donut center hole must stay empty at p=0.01"
    );

    // (c) Multi-slice pie (270° dominant US + 90° EU) -> groupedTreemap (Squarified + Columns),
    //     verifying SplitTreemapCard companion for non-rect parents and 2D clockwise ordering!
    let pie_tm_a = json!({
        "type": "box",
        "width": 360.0,
        "height": 220.0,
        "child": {
            "type": "chart",
            "id": "ptm",
            "spec": {
                "type": "pie",
                "slices": [
                    { "label": "US", "value": 75.0, "color": "#2563eb" },
                    { "label": "EU", "value": 25.0, "color": "#16a34a" }
                ],
                "sliceLabels": "nameAndPercent",
                "legendLoc": "none"
            }
        }
    });
    for tiling in ["squarified", "columns"] {
        let gtm_b = json!({
            "type": "box",
            "width": 360.0,
            "height": 220.0,
            "child": {
                "type": "chart",
                "id": "ptm",
                "spec": {
                    "type": "groupedTreemap",
                    "tiling": tiling,
                    "groupLabels": "name",
                    "tileLabels": "name",
                    "groups": [
                        {
                            "label": "US",
                            "color": "#2563eb",
                            "items": [
                                { "label": "Cloud", "value": 30.0, "color": "#2563eb" },
                                { "label": "SaaS", "value": 20.0, "color": "#1d4ed8" },
                                { "label": "Data", "value": 15.0, "color": "#3b82f6" },
                                { "label": "Edge", "value": 10.0, "color": "#60a5fa" }
                            ]
                        },
                        {
                            "label": "EU",
                            "color": "#16a34a",
                            "items": [
                                { "label": "Core", "value": 15.0, "color": "#16a34a" },
                                { "label": "Ops", "value": 10.0, "color": "#22c55e" }
                            ]
                        }
                    ]
                }
            }
        });
        let comp_ptm = compile(
            &two_page_doc(360.0, 220.0, pie_tm_a.clone(), gtm_b).to_string(),
            &fonts,
            &images,
        )
        .unwrap();
        assert!(!comp_ptm.has_errors(), "{:?}", comp_ptm.diagnostics());
        let plan_ptm = extract_split_plan_for_test(&comp_ptm, 0, 1, "ptm", None, None);
        assert_eq!(plan_ptm.groups.len(), 2);
        assert_eq!(plan_ptm.matched_companion_labels.len(), 2);
        let (_, us_slices, _) = expect_contour_plan(&plan_ptm.groups[0].geometry);
        assert_eq!(us_slices.len(), 4);
        // Assert monotonic slice ordering on dominant 270° US wedge:
        // - Squarified (genuine 2D targets): clockwise around union center from 12:00
        // - Columns (1D vertical targets): monotonic ascending target center_y
        let us_center = us_slices[0].start_points[0];
        if tiling == "squarified" {
            let mut us_union = us_slices[0].target_bbox;
            for s in &us_slices[1..] {
                us_union = us_union.union(s.target_bbox);
            }
            let (ref_x, ref_y) = (us_union.center_x(), us_union.center_y());
            let mut us_by_2d_cw: Vec<usize> = (0..us_slices.len()).collect();
            us_by_2d_cw.sort_by(|&a, &b| {
                let ang_a = diamond_angle_cw(
                    us_slices[a].target_bbox.center_x() - ref_x,
                    us_slices[a].target_bbox.center_y() - ref_y,
                    (0.0, -1.0),
                );
                let ang_b = diamond_angle_cw(
                    us_slices[b].target_bbox.center_x() - ref_x,
                    us_slices[b].target_bbox.center_y() - ref_y,
                    (0.0, -1.0),
                );
                ang_a.total_cmp(&ang_b)
            });
            let us_start_angles: Vec<f64> = us_by_2d_cw
                .iter()
                .map(|&idx| {
                    let (cx, cy) = contour_centroid(&us_slices[idx].start_points);
                    diamond_angle_cw(cx - us_center.0, cy - us_center.1, (0.0, -1.0))
                })
                .collect();
            assert!(
                us_start_angles.windows(2).all(|w| w[0] < w[1]),
                "270° US 2D Squarified sub-wedges must sweep monotonically CW from 12:00: {us_start_angles:?}"
            );
        } else {
            let mut us_by_y: Vec<usize> = (0..us_slices.len()).collect();
            us_by_y.sort_by(|&a, &b| {
                us_slices[a]
                    .target_bbox
                    .center_y()
                    .total_cmp(&us_slices[b].target_bbox.center_y())
            });
            let us_start_angles: Vec<f64> = us_by_y
                .iter()
                .map(|&idx| {
                    let (cx, cy) = contour_centroid(&us_slices[idx].start_points);
                    diamond_angle_cw(cx - us_center.0, cy - us_center.1, (0.0, -1.0))
                })
                .collect();
            assert!(
                us_start_angles.windows(2).all(|w| w[0] < w[1]),
                "270° US 1D Columns sub-wedges must sweep monotonically CW: {us_start_angles:?}"
            );
        }
        if tiling == "squarified" {
            assert_eq!(
                plan_ptm.treemap_cards.len(),
                2,
                "pie -> Squarified groupedTreemap must attach 2 SplitTreemapCards with parent_radius=0"
            );
            assert_eq!(plan_ptm.treemap_cards[0].parent_radius, 0.0);
            let mut sess_ptm = comp_ptm.raster_session(&opts).unwrap();
            let ptm_050 = sess_ptm
                .render_transition(&page_id("p1"), &page_id("p2"), &morph_only_spec(0.5))
                .unwrap();
            assert_all_opaque(&ptm_050);
            // Verify non-white SplitTreemapCard header band renders behind tiles at p=0.5.
            let card = plan_ptm.treemap_cards[0];
            let card_mid = RectF64::lerp(card.parent_rect, card.card_rect, 0.5);
            let card_ink = count_pixels_in_rect(
                &ptm_050,
                (card_mid.x0 * 2.0).floor().max(0.0) as u32,
                (card_mid.y0 * 2.0).floor().max(0.0) as u32,
                (card_mid.x1 * 2.0).ceil() as u32,
                ((card_mid.y0 + 16.0) * 2.0).ceil() as u32,
                |px| px[0] < 252 || px[1] < 252 || px[2] < 252,
            );
            assert!(
                card_ink > 50,
                "pie -> Squarified groupedTreemap must render card behind tiles at p=0.5 (got {card_ink}px)"
            );
        }
    }

    // (d) Tracked StackCategory seam separator verification at p = 0.90 (strictly BEFORE untracked
    //     SeamFade's 0.92 onset so stubbing `morph_chart.rs` matched_segments registration fails!)
    //     and p = 0.99 continuity for BOTH `SplitGeometryPlan::Contour` AND
    //     `SplitGeometryPlan::SingleContourFallback`.
    let mut mag_themes = chart_themes();
    if let Some(chart_obj) = mag_themes
        .get_mut("light")
        .and_then(|t| t.get_mut("chart"))
        .and_then(Value::as_object_mut)
    {
        chart_obj.insert("markerHaloColor".to_owned(), json!("#ff00ff"));
    }
    let make_mag_doc = |page1_spec: Value, page2_spec: Value| {
        json!({
            "defaultPageSize": { "width": 320.0, "height": 200.0 },
            "themes": mag_themes,
            "defaultTheme": "light",
            "pages": [
                {
                    "type": "page",
                    "id": "p1",
                    "fill": { "type": "solid", "color": "#ffffff" },
                    "root": {
                        "type": "box",
                        "width": 320.0,
                        "height": 200.0,
                        "child": { "type": "chart", "id": "seam", "spec": page1_spec }
                    }
                },
                {
                    "type": "page",
                    "id": "p2",
                    "fill": { "type": "solid", "color": "#ffffff" },
                    "root": {
                        "type": "box",
                        "width": 320.0,
                        "height": 200.0,
                        "child": { "type": "chart", "id": "seam", "spec": page2_spec }
                    }
                }
            ]
        })
    };
    let is_tracked_magenta =
        |px: [u8; 4]| px[0] > px[1].saturating_add(25) && px[2] > px[1].saturating_add(25);
    let is_strong_magenta =
        |px: [u8; 4]| px[0] > px[1].saturating_add(120) && px[2] > px[1].saturating_add(120);
    let seam_scale = 3.0_f32;
    let seam_opts = RasterOptions {
        size: RasterSize::Scale { scale: seam_scale },
    };

    // d1: Multi-slice pie -> 2-series stackedTimelineBars (`SplitGeometryPlan::Contour`)
    let comp_seam_pie = compile(
        &make_mag_doc(
            json!({
                "type": "pie",
                "slices": [
                    { "label": "Alpha", "value": 60.0, "color": "#202020" },
                    { "label": "Beta", "value": 40.0, "color": "#202020" }
                ],
                "sliceLabels": "none",
                "legendLoc": "none"
            }),
            json!({
                "type": "stackedTimelineBars",
                "categories": ["Alpha", "Beta"],
                "series": [
                    { "name": "S1", "values": [30.0, 20.0], "color": "#202020" },
                    { "name": "S2", "values": [30.0, 20.0], "color": "#202020" }
                ],
                "showTotals": false,
                "segmentLabels": "none",
                "gridlines": "hidden",
                "legendLoc": "none"
            }),
        )
        .to_string(),
        &fonts,
        &images,
    )
    .unwrap();
    assert!(
        !comp_seam_pie.has_errors(),
        "{:?}",
        comp_seam_pie.diagnostics()
    );
    let plan_seam_pie = extract_split_plan_for_test(&comp_seam_pie, 0, 1, "seam", None, None);
    let (_, pie_seam_slices, _) = expect_contour_plan(&plan_seam_pie.groups[0].geometry);
    assert_eq!(pie_seam_slices.len(), 2);
    // S2 (top segment, higher paint_order_b) tracks the seam via its bottom edge y1 (`edge_idx == 3`).
    let top_seg = &pie_seam_slices[1];
    let mut sess_seam_pie = comp_seam_pie.raster_session(&seam_opts).unwrap();
    let sp_085 = sess_seam_pie
        .render_transition(&page_id("p1"), &page_id("p2"), &morph_only_spec(0.85))
        .unwrap();
    let sp_090 = sess_seam_pie
        .render_transition(&page_id("p1"), &page_id("p2"), &morph_only_spec(0.90))
        .unwrap();
    let sp_099 = sess_seam_pie
        .render_transition(&page_id("p1"), &page_id("p2"), &morph_only_spec(0.99))
        .unwrap();
    let sample_seam_band = |frame: &crate::raster::RasterFrame,
                            a: RectF64,
                            b: RectF64,
                            p: f64,
                            use_top: bool,
                            pred: fn([u8; 4]) -> bool| {
        let s = f64::from(seam_scale);
        let x0 = (a.x0 + (b.x0 - a.x0) * p) * s;
        let x1 = (a.x1 + (b.x1 - a.x1) * p) * s;
        let y = if use_top {
            (a.y0 + (b.y0 - a.y0) * p) * s
        } else {
            (a.y1 + (b.y1 - a.y1) * p) * s
        };
        // Inset horizontally by 8px so we strictly avoid any fading outer contour edge.
        let ix0 = (x0 + 8.0).floor().max(0.0) as u32;
        let ix1 = (x1 - 8.0).ceil().max(f64::from(ix0)) as u32;
        let iy = y.round() as u32;
        count_pixels_in_rect(frame, ix0, iy.saturating_sub(2), ix1, iy + 2, pred)
    };
    assert_eq!(
        sample_seam_band(
            &sp_085,
            top_seg.start_bbox,
            top_seg.target_bbox,
            0.85,
            false,
            is_tracked_magenta
        ),
        0,
        "Contour tracked StackCategory seam must be invisible at p=0.85 (before 0.86 onset)"
    );
    let contour_mag_090 = sample_seam_band(
        &sp_090,
        top_seg.start_bbox,
        top_seg.target_bbox,
        0.90,
        false,
        is_tracked_magenta,
    );
    assert!(
        contour_mag_090 > 40,
        "Contour tracked StackCategory seam MUST render at p=0.90 (before untracked 0.92 SeamFade onset), got {contour_mag_090}px"
    );
    let contour_mag_099 = sample_seam_band(
        &sp_099,
        top_seg.start_bbox,
        top_seg.target_bbox,
        0.99,
        false,
        is_strong_magenta,
    );
    assert!(
        contour_mag_099 > 40,
        "Contour tracked StackCategory seam must continue strongly at p=0.99, got {contour_mag_099}px"
    );

    // d2: 1-slice hollow donut (stroke: None) -> 2-series stackedTimelineBars:
    //     - Without overrides (`N_vis == 2` -> `SplitGeometryPlan::Contour`, zero parent stroke!)
    //     - With S2 hidden (`N_vis == 1` -> `SplitGeometryPlan::SingleContourFallback`)
    let comp_seam_sc = compile(
        &make_mag_doc(
            json!({
                "type": "donut",
                "innerRadiusRatio": 0.55,
                "slices": [{ "label": "Total", "value": 100.0, "color": "#202020" }],
                "sliceLabels": "none",
                "legendLoc": "none"
            }),
            json!({
                "type": "stackedTimelineBars",
                "categories": ["Total"],
                "series": [
                    { "name": "S1", "values": [50.0], "color": "#202020" },
                    { "name": "S2", "values": [50.0], "color": "#202020" }
                ],
                "showTotals": false,
                "segmentLabels": "none",
                "gridlines": "hidden",
                "legendLoc": "none"
            }),
        )
        .to_string(),
        &fonts,
        &images,
    )
    .unwrap();
    assert!(
        !comp_seam_sc.has_errors(),
        "{:?}",
        comp_seam_sc.diagnostics()
    );
    let plan_seam_donut_c = extract_split_plan_for_test(&comp_seam_sc, 0, 1, "seam", None, None);
    let (_, donut_c_slices, _) = expect_contour_plan(&plan_seam_donut_c.groups[0].geometry);
    let mut sess_seam_sc = comp_seam_sc.raster_session(&seam_opts).unwrap();
    let dc_050 = sess_seam_sc
        .render_transition(&page_id("p1"), &page_id("p2"), &morph_only_spec(0.50))
        .unwrap();
    let dc_090 = sess_seam_sc
        .render_transition(&page_id("p1"), &page_id("p2"), &morph_only_spec(0.90))
        .unwrap();
    let dc_099 = sess_seam_sc
        .render_transition(&page_id("p1"), &page_id("p2"), &morph_only_spec(0.99))
        .unwrap();
    assert_eq!(
        sample_seam_band(
            &dc_050,
            donut_c_slices[1].start_bbox,
            donut_c_slices[1].target_bbox,
            0.50,
            false,
            is_tracked_magenta
        ),
        0,
        "hollow-donut Contour tracked StackCategory seam must be invisible at p=0.50"
    );
    let dc_mag_090 = sample_seam_band(
        &dc_090,
        donut_c_slices[1].start_bbox,
        donut_c_slices[1].target_bbox,
        0.90,
        false,
        is_tracked_magenta,
    );
    assert!(
        dc_mag_090 > 20,
        "hollow-donut Contour tracked StackCategory seam MUST render at p=0.90, got {dc_mag_090}px"
    );
    let dc_mag_099 = sample_seam_band(
        &dc_099,
        donut_c_slices[1].start_bbox,
        donut_c_slices[1].target_bbox,
        0.99,
        false,
        is_strong_magenta,
    );
    assert!(
        dc_mag_099 > 20,
        "hollow-donut Contour tracked StackCategory seam must continue strongly at p=0.99, got {dc_mag_099}px"
    );

    let hide_s2_state = FrameState {
        overrides: vec![TargetOverride {
            target: FrameTarget::Chart {
                id: "seam".to_owned(),
                target: ChartTarget::StackedSegment {
                    category_index: 0,
                    series_index: 1,
                },
                part: None,
            },
            opacity: Some(0.0),
            transform: None,
            wipe: None,
            stroke_reveal: None,
        }],
        emphasis_boxes: Vec::new(),
        spotlight: None,
        camera: None,
    };
    let ov_hide_s2 = validate_chart_ov_for_test(&comp_seam_sc, 1, "seam", &hide_s2_state);
    let plan_seam_sc =
        extract_split_plan_for_test(&comp_seam_sc, 0, 1, "seam", None, Some(&ov_hide_s2));
    assert_eq!(plan_seam_sc.groups.len(), 1);
    let SplitGeometryPlan::SingleContourFallback {
        parent_bbox: sc_pb,
        target_bbox: sc_tb,
        ..
    } = plan_seam_sc.groups[0].geometry
    else {
        panic!(
            "1-slice hollow donut with 1 visible stacked segment MUST plan SingleContourFallback"
        );
    };
    let render_sc = |sess: &mut crate::raster::RasterSession, p: f32| {
        sess.render_transition(
            &page_id("p1"),
            &page_id("p2"),
            &TransitionSpec {
                kind: TransitionKind::Morph {
                    exclude: Vec::new(),
                    pairs: Vec::new(),
                },
                progress: p,
                from_state: None,
                to_state: Some(hide_s2_state.clone()),
            },
        )
        .unwrap()
    };
    let sc_050 = render_sc(&mut sess_seam_sc, 0.50);
    let sc_090 = render_sc(&mut sess_seam_sc, 0.90);
    let sc_099 = render_sc(&mut sess_seam_sc, 0.99);
    // Visible S1 is the bottom segment whose TOP edge (`y0`, `edge_idx == 1`) sits on the seam.
    assert_eq!(
        sample_seam_band(&sc_050, sc_pb, sc_tb, 0.50, true, is_tracked_magenta),
        0,
        "SingleContourFallback tracked StackCategory seam must be invisible at p=0.50"
    );
    let sc_mag_090 = sample_seam_band(&sc_090, sc_pb, sc_tb, 0.90, true, is_tracked_magenta);
    assert!(
        sc_mag_090 > 20,
        "SingleContourFallback tracked StackCategory seam MUST render at p=0.90 (before untracked 0.92 SeamFade onset), got {sc_mag_090}px"
    );
    let sc_mag_099 = sample_seam_band(&sc_099, sc_pb, sc_tb, 0.99, true, is_strong_magenta);
    assert!(
        sc_mag_099 > 20,
        "SingleContourFallback tracked StackCategory seam must continue strongly at p=0.99, got {sc_mag_099}px"
    );

    // (e) Outside pie label (`labelPlacement: "outside"`) splitting into stackedTimelineBars
    //     WITHOUT companion totals (`showTotals: false`): `tracked_parent_a` must record
    //     `has_leader == true` and keep the outside label anchored right at its leader at p = 0.10.
    let pie_lead_a = json!({
        "type": "box",
        "width": 360.0,
        "height": 220.0,
        "child": {
            "type": "chart",
            "id": "pl",
            "spec": {
                "type": "pie",
                "slices": [
                    { "label": "Alpha", "value": 55.0, "color": "#2563eb" },
                    { "label": "Beta", "value": 30.0, "color": "#16a34a" },
                    { "label": "Gamma", "value": 15.0, "color": "#f59e0b" }
                ],
                "valueFmt": "${:,.0f}M",
                "sliceLabels": "nameAndValue",
                "labelPlacement": "outside",
                "legendLoc": "none"
            }
        }
    });
    let stacked_no_tot_b = json!({
        "type": "box",
        "width": 360.0,
        "height": 220.0,
        "child": {
            "type": "chart",
            "id": "pl",
            "spec": {
                "type": "stackedTimelineBars",
                "categories": ["Alpha", "Beta", "Gamma"],
                "series": [
                    { "name": "Core", "values": [35.0, 20.0, 10.0], "color": "#2563eb" },
                    { "name": "Cloud", "values": [20.0, 10.0, 5.0], "color": "#16a34a" }
                ],
                "showTotals": false,
                "segmentLabels": "none",
                "gridlines": "hidden",
                "legendLoc": "none"
            }
        }
    });
    let comp_pl = compile(
        &two_page_doc(360.0, 220.0, pie_lead_a, stacked_no_tot_b).to_string(),
        &fonts,
        &images,
    )
    .unwrap();
    assert!(!comp_pl.has_errors(), "{:?}", comp_pl.diagnostics());
    let plan_pl = extract_split_plan_for_test(&comp_pl, 0, 1, "pl", None, None);
    assert_eq!(plan_pl.groups.len(), 3);
    assert!(
        plan_pl.matched_companion_labels.is_empty(),
        "showTotals: false must not pair pie outside labels as companion totals"
    );
    for slice_index in 0..3 {
        let tgt = ChartTarget::Slice { slice_index };
        let tr = plan_pl
            .tracked_parent_a
            .get(&tgt)
            .expect("outside pie slice without companion total must populate tracked_parent_a");
        assert!(
            tr.has_leader,
            "outside pie slice {slice_index} must set tracked_parent_a.has_leader == true"
        );
    }
    // Slice 0 ("Alpha", right side of pie -> far-left stacked column): huge horizontal displacement
    // so an unanchored label would shift significantly by p=0.10, while leader-anchored stays put!
    let alpha_tgt = ChartTarget::Slice { slice_index: 0 };
    let alpha_tr = &plan_pl.tracked_parent_a[&alpha_tgt];
    assert!(
        (alpha_tr.children_union_rect.center_x() - alpha_tr.parent_rect.center_x()).abs() > 40.0,
        "Alpha must have large horizontal displacement so unanchored drift would be unmistakable"
    );
    let alpha_lbl = find_chart_label_bboxes(&comp_pl, 0, "pl", &alpha_tgt)[0];
    let mut sess_pl = comp_pl.raster_session(&opts).unwrap();
    let pl_ref_a = sess_pl.render_frame(&page_id("p1"), None).unwrap();
    let pl_010 = sess_pl
        .render_transition(&page_id("p1"), &page_id("p2"), &morph_only_spec(0.10))
        .unwrap();
    let pl_035 = sess_pl
        .render_transition(&page_id("p1"), &page_id("p2"), &morph_only_spec(0.35))
        .unwrap();
    let lx0 = ((alpha_lbl[0] - 2.0).max(0.0) * 2.0).floor() as u32;
    let ly0 = ((alpha_lbl[1] - 2.0).max(0.0) * 2.0).floor() as u32;
    let lx1 = ((alpha_lbl[2] + 2.0) * 2.0)
        .ceil()
        .min(f32::from(pl_010.width() as u16 - 1)) as u32;
    let ly1 = ((alpha_lbl[3] + 2.0) * 2.0)
        .ceil()
        .min(f32::from(pl_010.height() as u16 - 1)) as u32;
    let is_dark_txt = |px: [u8; 4]| px[0] < 190 && px[1] < 190 && px[2] < 190;
    let mut ref_dark = 0_usize;
    let mut anchored_dark = 0_usize;
    let mut displaced_dark = 0_usize;
    for y in ly0..=ly1 {
        for x in lx0..=lx1 {
            let r_dark = is_dark_txt(pixel_at(&pl_ref_a, x, y));
            let p_dark = is_dark_txt(pixel_at(&pl_010, x, y));
            if r_dark {
                ref_dark += 1;
                if p_dark {
                    anchored_dark += 1;
                }
            } else if p_dark {
                displaced_dark += 1;
            }
        }
    }
    assert!(
        ref_dark > 20 && anchored_dark * 10 >= ref_dark * 8 && displaced_dark * 5 <= ref_dark,
        "leader-paired outside pie label must remain anchored at its resting leader at p=0.10 (ref_dark={ref_dark}, anchored={anchored_dark}, displaced={displaced_dark})"
    );
    let gone_035 = count_pixels_in_rect(&pl_035, lx0, ly0, lx1, ly1, is_dark_txt);
    assert_eq!(
        gone_035, 0,
        "outside pie label must finish exiting via AnnotationFade by p=0.35 (got {gone_035}px)"
    );
}

#[test]
fn spec9_scenario2_perimeter_only_sep_stroke_zero_interior_radials() {
    let fonts = latin_fonts();
    let images = ImageAssets::new();

    // High-contrast magenta markerHaloColor (#ff00ff) makes sep_stroke unmistakably distinct from
    // dark blue (#1e3a8a) slice fill and white (#ffffff) background.
    let mut themes = chart_themes();
    if let Some(chart_obj) = themes
        .get_mut("light")
        .and_then(|t| t.get_mut("chart"))
        .and_then(Value::as_object_mut)
    {
        chart_obj.insert("markerHaloColor".to_owned(), json!("#ff00ff"));
    }

    let stacked_b = json!({
        "type": "box",
        "width": 320.0,
        "height": 220.0,
        "child": {
            "type": "chart",
            "id": "sep",
            "spec": {
                "type": "stackedTimelineBars",
                "categories": ["A", "B"],
                "series": [
                    { "name": "S1", "values": [20.0, 15.0], "color": "#1e3a8a" },
                    { "name": "S2", "values": [20.0, 15.0], "color": "#1e3a8a" },
                    { "name": "S3", "values": [20.0, 10.0], "color": "#1e3a8a" }
                ],
                "showTotals": false,
                "segmentLabels": "none",
                "gridlines": "hidden",
                "legendLoc": "none"
            }
        }
    });

    for (kind, polar_spec) in [
        (
            "pie",
            json!({
                "type": "pie",
                "slices": [
                    { "label": "A", "value": 60.0, "color": "#1e3a8a" },
                    { "label": "B", "value": 40.0, "color": "#1e3a8a" }
                ],
                "sliceLabels": "none",
                "legendLoc": "none"
            }),
        ),
        (
            "donut",
            json!({
                "type": "donut",
                "innerRadiusRatio": 0.50,
                "slices": [
                    { "label": "A", "value": 60.0, "color": "#1e3a8a" },
                    { "label": "B", "value": 40.0, "color": "#1e3a8a" }
                ],
                "sliceLabels": "none",
                "legendLoc": "none"
            }),
        ),
    ] {
        let doc = json!({
            "defaultPageSize": { "width": 320.0, "height": 220.0 },
            "themes": themes,
            "defaultTheme": "light",
            "pages": [
                {
                    "type": "page",
                    "id": "p1",
                    "fill": { "type": "solid", "color": "#ffffff" },
                    "root": {
                        "type": "box",
                        "width": 320.0,
                        "height": 220.0,
                        "child": { "type": "chart", "id": "sep", "spec": polar_spec }
                    }
                },
                {
                    "type": "page",
                    "id": "p2",
                    "fill": { "type": "solid", "color": "#ffffff" },
                    "root": stacked_b
                }
            ]
        });
        let comp = compile(&doc.to_string(), &fonts, &images).unwrap();
        assert!(!comp.has_errors(), "{kind}: {:?}", comp.diagnostics());
        let plan = extract_split_plan_for_test(&comp, 0, 1, "sep", None, None);
        assert_eq!(plan.groups.len(), 2);
        let (_, slices_a, _) = expect_contour_plan(&plan.groups[0].geometry);
        assert_eq!(slices_a.len(), 3);

        let scale = 3.0_f32;
        let mut sess = comp
            .raster_session(&RasterOptions {
                size: RasterSize::Scale { scale },
            })
            .unwrap();

        for p in [0.01_f32, 0.10_f32] {
            let frame = sess
                .render_transition(&page_id("p1"), &page_id("p2"), &morph_only_spec(p))
                .unwrap();

            // 1. Collect interior cut edge midpoints (edge_is_outer == false) away from outer edge
            //    and verify ZERO magenta sep_stroke pixels appear along any interior radial seam!
            let mut checked_interior = 0_usize;
            for slice in slices_a {
                let n = slice.start_points.len();
                let (tail_b, head_b) = slice.target_points.split_at(slice.cyclic_shift);
                let morphed: Vec<(f64, f64)> = slice
                    .start_points
                    .iter()
                    .zip(head_b.iter().chain(tail_b.iter()))
                    .map(|(&(ax, ay), &(bx, by))| {
                        (ax + (bx - ax) * f64::from(p), ay + (by - ay) * f64::from(p))
                    })
                    .collect();
                // Find contiguous runs of inner edges (`!edge_is_outer`) and sample strictly at the
                // middle edge of each inner run (far from outer corners!).
                let mut idx = 0_usize;
                while idx < n {
                    if !slice.edge_is_outer[idx] {
                        let start = idx;
                        while idx < n && !slice.edge_is_outer[idx] {
                            idx += 1;
                        }
                        let run_len = idx - start;
                        if run_len >= 3 {
                            let mid_e = start + run_len / 2;
                            let a = morphed[mid_e];
                            let b = morphed[(mid_e + 1) % n];
                            let px_x = (0.5 * (a.0 + b.0) * f64::from(scale)).round() as u32;
                            let px_y = (0.5 * (a.1 + b.1) * f64::from(scale)).round() as u32;
                            let px = pixel_at(&frame, px_x, px_y);
                            // Pure blue #1e3a8a = (30, 58, 138); magenta sep_stroke would spike R >> 80!
                            assert!(
                                px[0] < 70 && px[2] > 110,
                                "{kind} p={p}: fake interior sep_stroke detected at ({px_x},{px_y}): {px:?}"
                            );
                            checked_interior += 1;
                        }
                    } else {
                        idx += 1;
                    }
                }
            }
            assert!(
                checked_interior >= 4,
                "{kind} p={p}: expected to sample >= 4 interior radial cuts (checked {checked_interior})"
            );

            // 2. Verify original outer radial / outer arc edges DO retain fading magenta sep_stroke tint!
            let mut found_outer_magenta = 0_usize;
            for slice in slices_a {
                let n = slice.start_points.len();
                let (tail_b, head_b) = slice.target_points.split_at(slice.cyclic_shift);
                let morphed: Vec<(f64, f64)> = slice
                    .start_points
                    .iter()
                    .zip(head_b.iter().chain(tail_b.iter()))
                    .map(|(&(ax, ay), &(bx, by))| {
                        (ax + (bx - ax) * f64::from(p), ay + (by - ay) * f64::from(p))
                    })
                    .collect();
                for e in 0..n {
                    if !slice.edge_is_outer[e] {
                        continue;
                    }
                    let a = morphed[e];
                    let b = morphed[(e + 1) % n];
                    let cx = (0.5 * (a.0 + b.0) * f64::from(scale)).round() as u32;
                    let cy = (0.5 * (a.1 + b.1) * f64::from(scale)).round() as u32;
                    let mag = count_pixels_in_rect(
                        &frame,
                        cx.saturating_sub(2),
                        cy.saturating_sub(2),
                        cx + 2,
                        cy + 2,
                        |px| px[0] > px[1].saturating_add(45) && px[2] > px[1].saturating_add(45),
                    );
                    if mag > 0 {
                        found_outer_magenta += 1;
                    }
                }
            }
            assert!(
                found_outer_magenta >= 10,
                "{kind} p={p}: original outer boundary must retain fading magenta sep_stroke (found {found_outer_magenta} edges)"
            );
        }
    }
}

#[test]
fn spec9_scenario3_single_slice_pie_and_hollow_donut_n0_n1_n2() {
    use crate::compiler::emit::raster::morph_chart_split::SplitGeometryPlan;

    let fonts = latin_fonts();
    let images = ImageAssets::new();
    let opts = RasterOptions {
        size: RasterSize::Scale { scale: 2.0 },
    };

    // (a) 1-slice pie (Circle) -> 3-series stackedTimelineBars (N_vis >= 2).
    let pie1_a = json!({
        "type": "box",
        "width": 320.0,
        "height": 200.0,
        "child": {
            "type": "chart",
            "id": "p1c",
            "spec": {
                "type": "pie",
                "slices": [{ "label": "Total", "value": 100.0, "color": "#2563eb" }],
                "sliceLabels": "none",
                "legendLoc": "none"
            }
        }
    });
    let stacked3_b = json!({
        "type": "box",
        "width": 320.0,
        "height": 200.0,
        "child": {
            "type": "chart",
            "id": "p1c",
            "spec": {
                "type": "stackedTimelineBars",
                "categories": ["Total"],
                "series": [
                    { "name": "S1", "values": [40.0], "color": "#2563eb" },
                    { "name": "S2", "values": [35.0], "color": "#16a34a" },
                    { "name": "S3", "values": [25.0], "color": "#f59e0b" }
                ],
                "showTotals": true,
                "segmentLabels": "none",
                "gridlines": "hidden",
                "legendLoc": "none"
            }
        }
    });
    let comp_p1 = compile(
        &two_page_doc(320.0, 200.0, pie1_a, stacked3_b.clone()).to_string(),
        &fonts,
        &images,
    )
    .unwrap();
    assert!(!comp_p1.has_errors(), "{:?}", comp_p1.diagnostics());
    let plan_p1 = extract_split_plan_for_test(&comp_p1, 0, 1, "p1c", None, None);
    assert_eq!(plan_p1.groups.len(), 1);
    let (p1_pb, p1_slices, _) = expect_contour_plan(&plan_p1.groups[0].geometry);
    assert_eq!(p1_slices.len(), 3);
    let mut sess_p1 = comp_p1.raster_session(&opts).unwrap();
    let p1_ref_a = sess_p1.render_frame(&page_id("p1"), None).unwrap();
    let p1_001 = sess_p1
        .render_transition(&page_id("p1"), &page_id("p2"), &morph_only_spec(0.01))
        .unwrap();
    // Center apex of 3-way circle split must have ZERO hairline crack at p=0.01!
    let cx_px = (p1_pb.center_x() * 2.0).round() as u32;
    let cy_px = (p1_pb.center_y() * 2.0).round() as u32;
    let (apex_d, ax, ay, ap, ar) = max_channel_diff_in_rect(
        &p1_001,
        &p1_ref_a,
        cx_px.saturating_sub(6),
        cy_px.saturating_sub(6),
        cx_px + 6,
        cy_px + 6,
    );
    assert!(
        apex_d <= 10,
        "1-slice pie 3-way center apex hairline crack at ({ax},{ay}): {ap:?} vs {ar:?}"
    );

    // (b) 1-slice hollow donut (innerRadiusRatio: 0.58) with N_vis == 0, N_vis == 1, and N_vis >= 2!
    let make_donut1 = |with_center_text: bool| {
        let mut spec = json!({
            "type": "donut",
            "innerRadiusRatio": 0.58,
            "slices": [{ "label": "Total", "value": 100.0, "color": "#2563eb" }],
            "sliceLabels": "none",
            "legendLoc": "none"
        });
        if with_center_text {
            spec.as_object_mut()
                .unwrap()
                .insert("centerValue".to_owned(), json!("100%"));
            spec.as_object_mut()
                .unwrap()
                .insert("centerLabel".to_owned(), json!("Total"));
        }
        json!({
            "type": "box",
            "width": 320.0,
            "height": 200.0,
            "child": { "type": "chart", "id": "p1c", "spec": spec }
        })
    };

    // b1: N_vis >= 2 (no center text) -> Contour annular sub-wedges, center pixel strictly #ffffff at p=0.01!
    let comp_d_n3 = compile(
        &two_page_doc(320.0, 200.0, make_donut1(false), stacked3_b.clone()).to_string(),
        &fonts,
        &images,
    )
    .unwrap();
    assert!(!comp_d_n3.has_errors(), "{:?}", comp_d_n3.diagnostics());
    let plan_d_n3 = extract_split_plan_for_test(&comp_d_n3, 0, 1, "p1c", None, None);
    assert_eq!(plan_d_n3.groups.len(), 1);
    let (d_pb, d_slices, _) = expect_contour_plan(&plan_d_n3.groups[0].geometry);
    assert_eq!(d_slices.len(), 3);
    let mut sess_d_n3 = comp_d_n3.raster_session(&opts).unwrap();
    let d_ref_a = sess_d_n3.render_frame(&page_id("p1"), None).unwrap();
    let d_001 = sess_d_n3
        .render_transition(&page_id("p1"), &page_id("p2"), &morph_only_spec(0.01))
        .unwrap();
    let d_050 = sess_d_n3
        .render_transition(&page_id("p1"), &page_id("p2"), &morph_only_spec(0.5))
        .unwrap();
    let d_cx = (d_pb.center_x() * 2.0).round() as u32;
    let d_cy = (d_pb.center_y() * 2.0).round() as u32;
    assert_eq!(
        pixel_at(&d_001, d_cx, d_cy),
        [255, 255, 255, 255],
        "1-slice hollow donut N>=2 center hole MUST remain strictly page background at p=0.01"
    );
    // Verify ring band at 12-o'clock wrap-around seam has zero hairline crack at p=0.01!
    let r_mid = 0.5 * (0.5 * d_pb.width()) * (1.0 + 0.58);
    let top_band_y = ((d_pb.center_y() - r_mid) * 2.0).round() as u32;
    let (seam12_d, sx, sy, spx, srx) = max_channel_diff_in_rect(
        &d_001,
        &d_ref_a,
        d_cx.saturating_sub(4),
        top_band_y.saturating_sub(4),
        d_cx + 4,
        top_band_y + 4,
    );
    assert!(
        seam12_d <= 12,
        "1-slice hollow donut 12-o'clock wrap seam crack at ({sx},{sy}): {spx:?} vs {srx:?}"
    );
    // Verify mid-flight ink uncurls at p=0.5!
    let mid_band_ink = count_pixels_in_rect(
        &d_050,
        0,
        0,
        d_050.width().saturating_sub(1),
        d_050.height().saturating_sub(1),
        |px| px[2] > px[0].saturating_add(40) || px[1] > px[0].saturating_add(40),
    );
    assert!(
        mid_band_ink > 500,
        "hollow donut sub-wedges must render clearly at p=0.5"
    );

    // b2: N_vis >= 2 WITH centerValue/centerLabel -> DonutCenter fades via AnnotationFade (present at 0.05, gone at 0.45)!
    let comp_d_ctr = compile(
        &two_page_doc(320.0, 200.0, make_donut1(true), stacked3_b.clone()).to_string(),
        &fonts,
        &images,
    )
    .unwrap();
    assert!(!comp_d_ctr.has_errors(), "{:?}", comp_d_ctr.diagnostics());
    let mut sess_d_ctr = comp_d_ctr.raster_session(&opts).unwrap();
    let ctr_005 = sess_d_ctr
        .render_transition(&page_id("p1"), &page_id("p2"), &morph_only_spec(0.05))
        .unwrap();
    let ctr_045 = sess_d_ctr
        .render_transition(&page_id("p1"), &page_id("p2"), &morph_only_spec(0.45))
        .unwrap();
    let ctr_ink_005 = count_pixels_in_rect(
        &ctr_005,
        d_cx.saturating_sub(24),
        d_cy.saturating_sub(18),
        d_cx + 24,
        d_cy + 18,
        |px| px[0] < 180 && px[1] < 180 && px[2] < 180,
    );
    let ctr_ink_045 = count_pixels_in_rect(
        &ctr_045,
        d_cx.saturating_sub(24),
        d_cy.saturating_sub(18),
        d_cx + 24,
        d_cy + 18,
        |px| px[0] < 180 && px[1] < 180 && px[2] < 180,
    );
    assert!(
        ctr_ink_005 > 30,
        "DonutCenter must be visible at p=0.05 (got {ctr_ink_005}px)"
    );
    assert_eq!(
        ctr_ink_045, 0,
        "DonutCenter must have completely exited via AnnotationFade by p=0.45"
    );

    // b3: N_vis == 1 via ChartOverrides hiding 2 of 3 series -> SingleContourFallback!
    let hide_two = FrameState {
        overrides: vec![
            TargetOverride {
                target: FrameTarget::Chart {
                    id: "p1c".to_owned(),
                    target: ChartTarget::StackedSegment {
                        category_index: 0,
                        series_index: 1,
                    },
                    part: None,
                },
                opacity: Some(0.0),
                transform: None,
                wipe: None,
                stroke_reveal: None,
            },
            TargetOverride {
                target: FrameTarget::Chart {
                    id: "p1c".to_owned(),
                    target: ChartTarget::StackedSegment {
                        category_index: 0,
                        series_index: 2,
                    },
                    part: None,
                },
                opacity: Some(0.0),
                transform: None,
                wipe: None,
                stroke_reveal: None,
            },
        ],
        emphasis_boxes: Vec::new(),
        spotlight: None,
        camera: None,
    };
    let ov_n1 = validate_chart_ov_for_test(&comp_d_n3, 1, "p1c", &hide_two);
    let plan_d_n1 = extract_split_plan_for_test(&comp_d_n3, 0, 1, "p1c", None, Some(&ov_n1));
    assert_eq!(plan_d_n1.groups.len(), 1);
    match &plan_d_n1.groups[0].geometry {
        SplitGeometryPlan::SingleContourFallback { .. } => {}
        SplitGeometryPlan::Rect { .. } | SplitGeometryPlan::Contour { .. } => {
            panic!("1-slice hollow donut with N_vis==1 MUST plan SingleContourFallback")
        }
    }
    assert!(
        plan_d_n1
            .tracked_child_b
            .contains_key(&ChartTarget::StackedSegment {
                category_index: 0,
                series_index: 0,
            }),
        "SingleContourFallback must still populate tracked_child_b"
    );

    // Verify center hole stays strictly #ffffff at p = 0.01, 0.5, 0.99 for N_vis == 1!
    // (Use a groupedTreemap positioned away from donut center OR check donut's own center when
    // single child bar is offset right of donut center so child bar doesn't sit on donut center.)
    let stacked1_offset_b = json!({
        "type": "box",
        "width": 320.0,
        "height": 200.0,
        "child": {
            "type": "chart",
            "id": "p1c",
            "spec": {
                "type": "stackedTimelineBars",
                "categories": ["Other", "Total"],
                "series": [
                    { "name": "S1", "values": [20.0, 60.0], "color": "#16a34a" }
                ],
                "showTotals": true,
                "segmentLabels": "none",
                "gridlines": "hidden",
                "legendLoc": "none"
            }
        }
    });
    let comp_d_n1_off = compile(
        &two_page_doc(320.0, 200.0, make_donut1(false), stacked1_offset_b).to_string(),
        &fonts,
        &images,
    )
    .unwrap();
    let plan_n1_off = extract_split_plan_for_test(&comp_d_n1_off, 0, 1, "p1c", None, None);
    assert_eq!(plan_n1_off.groups.len(), 1);
    let SplitGeometryPlan::SingleContourFallback {
        parent_bbox: d1_pb,
        target_bbox: d1_tb,
        ..
    } = plan_n1_off.groups[0].geometry
    else {
        panic!("expected SingleContourFallback for 1-series stackedTimelineBars");
    };
    let mut sess_d_n1 = comp_d_n1_off.raster_session(&opts).unwrap();
    let ring_r_px = 0.39 * d1_pb.width() * 2.0; // mid-ring radius between 0.58*R and 1.0*R
    for p in [0.01_f32, 0.5, 0.99] {
        let f = sess_d_n1
            .render_transition(&page_id("p1"), &page_id("p2"), &morph_only_spec(p))
            .unwrap();
        let mid_cx = ((d1_pb.center_x() + (d1_tb.center_x() - d1_pb.center_x()) * f64::from(p))
            * 2.0)
            .round() as u32;
        let mid_cy = ((d1_pb.center_y() + (d1_tb.center_y() - d1_pb.center_y()) * f64::from(p))
            * 2.0)
            .round() as u32;
        // Spec 5 centroid cross-fade: hollow donut (#2563eb) contributes ZERO alpha at its center
        // hole (mid_cx, mid_cy), so the center pixel equals pure `p`-weighted green bar (#16a34a =
        // [22, 163, 74]) over white #ffffff! (If hole collapse occurred, blue #2563eb would
        // dominate at p=0.01 and p=0.5!)
        let exp_r = (255.0 + (22.0 - 255.0) * f64::from(p)).round() as u8;
        let exp_g = (255.0 + (163.0 - 255.0) * f64::from(p)).round() as u8;
        let exp_b = (255.0 + (74.0 - 255.0) * f64::from(p)).round() as u8;
        let center_px = pixel_at(&f, mid_cx, mid_cy);
        assert!(
            center_px[0].abs_diff(exp_r) <= 3
                && center_px[1].abs_diff(exp_g) <= 3
                && center_px[2].abs_diff(exp_b) <= 3,
            "SingleContourFallback hollow donut center hole must carry ZERO donut fill at p={p}: got {center_px:?}, expected ~[{exp_r},{exp_g},{exp_b},255]"
        );
        // On the ring band at p=0.01 and p=0.5, blue donut ink MUST be present!
        if p <= 0.5 {
            let ring_x = (f64::from(mid_cx) + ring_r_px).round() as u32;
            let ring_px = pixel_at(&f, ring_x, mid_cy);
            assert!(
                ring_px[2] > ring_px[0].saturating_add(40),
                "SingleContourFallback hollow donut ring band must show blue ring ink at p={p}, got {ring_px:?}"
            );
        }
    }

    // b4: N_vis == 0 (hide all 3 children) -> ZERO split groups!
    let hide_all = FrameState {
        overrides: (0..3)
            .map(|series_index| TargetOverride {
                target: FrameTarget::Chart {
                    id: "p1c".to_owned(),
                    target: ChartTarget::StackedSegment {
                        category_index: 0,
                        series_index,
                    },
                    part: None,
                },
                opacity: Some(0.0),
                transform: None,
                wipe: None,
                stroke_reveal: None,
            })
            .collect(),
        emphasis_boxes: Vec::new(),
        spotlight: None,
        camera: None,
    };
    let ov_n0 = validate_chart_ov_for_test(&comp_d_n3, 1, "p1c", &hide_all);
    let plan_d_n0 = extract_split_plan_for_test(&comp_d_n3, 0, 1, "p1c", None, Some(&ov_n0));
    assert!(
        plan_d_n0.groups.is_empty(),
        "N_vis == 0 must produce zero split groups"
    );
}

#[test]
fn spec9_scenario4_bar_pie_donut_treemap_lollipop_scatter_bubble_compositor() {
    use crate::compiler::emit::raster::morph_chart_split::{
        SplitAxisMode, SplitRenderCtx, render_split_merge_group,
    };
    use crate::compiler::emit::raster::paint::{MaskPool, RenderTarget};
    use tiny_skia::Pixmap;

    let fonts = latin_fonts();
    let images = ImageAssets::new();
    let opts = RasterOptions {
        size: RasterSize::Scale { scale: 2.0 },
    };

    // (a) Bar -> multi-series Axis 2 Auto-cycle scatter ([Circle, TriangleUp, Square, Diamond])
    //     plus Lollipop (vertical & horizontal), Treemap, 1-series Plus scatter -> multi-series scatter!
    let auto_scatter_b = json!({
        "type": "box",
        "width": 340.0,
        "height": 220.0,
        "child": {
            "type": "chart",
            "id": "sc",
            "spec": {
                "type": "scatter",
                "gridlines": "none",
                "legendLoc": "none",
                "series": [
                    { "name": "S1", "points": [{ "x": 1.0, "y": 2.0, "label": "Alpha" }, { "x": 2.0, "y": 5.0, "label": "Beta" }] },
                    { "name": "S2", "points": [{ "x": 3.0, "y": 3.0, "label": "Alpha" }, { "x": 4.0, "y": 6.0, "label": "Beta" }] },
                    { "name": "S3", "points": [{ "x": 5.0, "y": 4.0, "label": "Alpha" }, { "x": 6.0, "y": 2.0, "label": "Beta" }] },
                    { "name": "S4", "points": [{ "x": 7.0, "y": 5.0, "label": "Alpha" }, { "x": 8.0, "y": 3.0, "label": "Beta" }] }
                ]
            }
        }
    });
    for (case_name, parent_spec) in [
        (
            "bar",
            json!({
                "type": "timelineBars",
                "categories": ["Alpha", "Beta"],
                "values": [60.0, 40.0],
                "showValues": false,
                "gridlines": "hidden",
                "legendLoc": "none"
            }),
        ),
        (
            "v_lollipop",
            json!({
                "type": "timelineBars",
                "style": "lollipop",
                "categories": ["Alpha", "Beta"],
                "values": [60.0, 40.0],
                "showValues": false,
                "gridlines": "hidden",
                "legendLoc": "none"
            }),
        ),
        (
            "h_lollipop",
            json!({
                "type": "horizontalBars",
                "style": "lollipop",
                "categories": ["Alpha", "Beta"],
                "values": [60.0, 40.0],
                "showValues": false,
                "gridlines": "hidden",
                "legendLoc": "none"
            }),
        ),
        (
            "treemap",
            json!({
                "type": "treemap",
                "tileLabels": "none",
                "items": [{ "label": "Alpha", "value": 60.0 }, { "label": "Beta", "value": 40.0 }]
            }),
        ),
        (
            "plus_scatter",
            json!({
                "type": "scatter",
                "gridlines": "none",
                "legendLoc": "none",
                "series": [{
                    "name": "All",
                    "shape": "plus",
                    "points": [
                        { "x": 2.0, "y": 3.0, "label": "Alpha" },
                        { "x": 6.0, "y": 5.0, "label": "Beta" }
                    ]
                }]
            }),
        ),
    ] {
        let comp = compile(
            &two_page_doc(
                340.0,
                220.0,
                json!({
                    "type": "box",
                    "width": 340.0,
                    "height": 220.0,
                    "child": { "type": "chart", "id": "sc", "spec": parent_spec }
                }),
                auto_scatter_b.clone(),
            )
            .to_string(),
            &fonts,
            &images,
        )
        .unwrap();
        assert!(!comp.has_errors(), "{case_name}: {:?}", comp.diagnostics());
        let plan = extract_split_plan_for_test(&comp, 0, 1, "sc", None, None);
        assert_eq!(plan.groups.len(), 2);
        for grp in &plan.groups {
            assert_eq!(grp.axis_mode, SplitAxisMode::Axis2SeriesExpansion);
            let (_, slices, _) = expect_contour_plan(&grp.geometry);
            assert_eq!(
                slices.len(),
                4,
                "{case_name}: all 4 Auto-cycle shapes must split via Contour"
            );
        }
        let mut sess = comp.raster_session(&opts).unwrap();
        let f_mid = sess
            .render_transition(&page_id("p1"), &page_id("p2"), &morph_only_spec(0.5))
            .unwrap();
        assert_all_opaque(&f_mid);

        // Verify lollipop stems fade cleanly via FullAnchored across p = 0.01, 0.5, 0.99 while the
        // circular dot splits via Contour!
        if case_name == "v_lollipop" || case_name == "h_lollipop" {
            let (dot_bbox, _, _) = expect_contour_plan(&plan.groups[0].geometry);
            let node_a = *comp.doc().pages[0].node_by_element_id.get("sc").unwrap();
            let lo_a = comp.layout().node(node_a).unwrap();
            let LaidOutNodeKind::Chart(scene_a) = &lo_a.kind else {
                panic!("expected chart scene");
            };
            let ox = f64::from(lo_a.rect.x().get());
            let oy = f64::from(lo_a.rect.y().get());
            fn find_bar0_stem_line(
                prims: &[ChartPrimitive],
                ox: f64,
                oy: f64,
            ) -> Option<((f64, f64), (f64, f64))> {
                for prim in prims {
                    match prim {
                        ChartPrimitive::ClipRect { children, .. } => {
                            if let Some(found) = find_bar0_stem_line(children, ox, oy) {
                                return Some(found);
                            }
                        }
                        ChartPrimitive::Tagged { tag, children } => {
                            if let crate::charts::ChartTag::Target {
                                target: ChartTarget::Bar { category_index: 0 },
                                part: ChartPart::Shape,
                                ..
                            } = tag
                            {
                                for p in children {
                                    if let ChartPrimitive::Line { start, end, .. } = p {
                                        return Some((
                                            (
                                                ox + f64::from(start.x.get()),
                                                oy + f64::from(start.y.get()),
                                            ),
                                            (
                                                ox + f64::from(end.x.get()),
                                                oy + f64::from(end.y.get()),
                                            ),
                                        ));
                                    }
                                }
                            }
                            if let Some(found) = find_bar0_stem_line(children, ox, oy) {
                                return Some(found);
                            }
                        }
                        ChartPrimitive::Rect { .. }
                        | ChartPrimitive::Line { .. }
                        | ChartPrimitive::Circle { .. }
                        | ChartPrimitive::Polygon { .. }
                        | ChartPrimitive::Path { .. }
                        | ChartPrimitive::Text(_) => {}
                    }
                }
                None
            }
            let (ep0, ep1) = find_bar0_stem_line(&scene_a.primitives, ox, oy)
                .expect("lollipop must emit ChartPart::Shape stem Line for Bar 0");
            let dot_c = (dot_bbox.center_x(), dot_bbox.center_y());
            let d0 = (ep0.0 - dot_c.0).hypot(ep0.1 - dot_c.1);
            let d1 = (ep1.0 - dot_c.0).hypot(ep1.1 - dot_c.1);
            let (base_pt, tip_pt) = if d0 > d1 { (ep0, ep1) } else { (ep1, ep0) };
            // Sample 25% from baseline toward dot tip so FullAnchored shrinking (u_geom = 1 - p)
            // still covers this point at p = 0.01 (99%) and p = 0.50 (50%) while vanishing by 0.99.
            let sample_x = ((base_pt.0 + 0.25 * (tip_pt.0 - base_pt.0)) * 2.0).round() as u32;
            let sample_y = ((base_pt.1 + 0.25 * (tip_pt.1 - base_pt.1)) * 2.0).round() as u32;
            let max_ink_depth = |frame: &crate::raster::RasterFrame| -> u8 {
                let mut best = 0_u8;
                for y in sample_y.saturating_sub(1)..=(sample_y + 1) {
                    for x in sample_x.saturating_sub(1)..=(sample_x + 1) {
                        let px = pixel_at(frame, x, y);
                        let depth = 255_u8.saturating_sub(px[0].min(px[1]).min(px[2]));
                        best = best.max(depth);
                    }
                }
                best
            };
            let ref_a = sess.render_frame(&page_id("p1"), None).unwrap();
            let f_001 = sess
                .render_transition(&page_id("p1"), &page_id("p2"), &morph_only_spec(0.01))
                .unwrap();
            let f_099 = sess
                .render_transition(&page_id("p1"), &page_id("p2"), &morph_only_spec(0.99))
                .unwrap();
            let d_ref = max_ink_depth(&ref_a);
            let d_001 = max_ink_depth(&f_001);
            let d_050 = max_ink_depth(&f_mid);
            let d_099 = max_ink_depth(&f_099);
            assert!(
                d_ref > 40 && d_001 >= d_ref.saturating_sub(15),
                "{case_name}: lollipop stem must be clearly present at p=0.01 (ref={d_ref}, p001={d_001})"
            );
            assert!(
                d_050 >= 12 && u16::from(d_050) * 3 < u16::from(d_001) * 2,
                "{case_name}: lollipop stem must be clearly dimmed at p=0.50 (p001={d_001}, p050={d_050})"
            );
            assert!(
                d_099 <= 4,
                "{case_name}: lollipop stem must be gone at p=0.99 (p099={d_099})"
            );
        }

        // Sample non-convex Plus interior spoke seams at p = 0.0001 and p = 0.01 against resting
        // Page A (both opaque 1.0 and dimmed 0.25) to falsify hairline cracks or seam darkening!
        if case_name == "plus_scatter" {
            let plus_scale = 4.0_f32;
            let mut plus_sess = comp
                .raster_session(&RasterOptions {
                    size: RasterSize::Scale { scale: plus_scale },
                })
                .unwrap();
            let (_, plus_slices, _) = expect_contour_plan(&plan.groups[0].geometry);
            let plus_center = plus_slices[0].start_points[0];
            let dim_plus = FrameState {
                overrides: vec![TargetOverride {
                    target: FrameTarget::ChartRole {
                        id: "sc".to_owned(),
                        role: ChartRole::Data,
                    },
                    opacity: Some(0.25),
                    transform: None,
                    wipe: None,
                    stroke_reveal: None,
                }],
                emphasis_boxes: Vec::new(),
                spotlight: None,
                camera: None,
            };
            let plus_ref_a = plus_sess.render_frame(&page_id("p1"), None).unwrap();
            let plus_00001 = plus_sess
                .render_transition(&page_id("p1"), &page_id("p2"), &morph_only_spec(0.00001))
                .unwrap();
            let plus_0001 = plus_sess
                .render_transition(&page_id("p1"), &page_id("p2"), &morph_only_spec(0.0001))
                .unwrap();
            let plus_001 = plus_sess
                .render_transition(&page_id("p1"), &page_id("p2"), &morph_only_spec(0.01))
                .unwrap();
            let plus_ref_dim = plus_sess
                .render_frame(&page_id("p1"), Some(&dim_plus))
                .unwrap();
            let plus_00001_dim = plus_sess
                .render_transition(
                    &page_id("p1"),
                    &page_id("p2"),
                    &TransitionSpec {
                        kind: TransitionKind::Morph {
                            exclude: Vec::new(),
                            pairs: Vec::new(),
                        },
                        progress: 0.00001,
                        from_state: Some(dim_plus.clone()),
                        to_state: Some(dim_plus.clone()),
                    },
                )
                .unwrap();
            let plus_0001_dim = plus_sess
                .render_transition(
                    &page_id("p1"),
                    &page_id("p2"),
                    &TransitionSpec {
                        kind: TransitionKind::Morph {
                            exclude: Vec::new(),
                            pairs: Vec::new(),
                        },
                        progress: 0.0001,
                        from_state: Some(dim_plus.clone()),
                        to_state: Some(dim_plus),
                    },
                )
                .unwrap();

            let pcx = (plus_center.0 * f64::from(plus_scale)).round() as u32;
            let pcy = (plus_center.1 * f64::from(plus_scale)).round() as u32;
            let (hub_d0, h0x, h0y, h0p, h0r) = max_channel_diff_in_rect(
                &plus_00001,
                &plus_ref_a,
                pcx.saturating_sub(2),
                pcy.saturating_sub(2),
                pcx + 2,
                pcy + 2,
            );
            let (hub_dim_d0, dh0x, dh0y, dh0p, dh0r) = max_channel_diff_in_rect(
                &plus_00001_dim,
                &plus_ref_dim,
                pcx.saturating_sub(2),
                pcy.saturating_sub(2),
                pcx + 2,
                pcy + 2,
            );
            let (hub_d, hx, hy, hp, hr) = max_channel_diff_in_rect(
                &plus_0001,
                &plus_ref_a,
                pcx.saturating_sub(2),
                pcy.saturating_sub(2),
                pcx + 2,
                pcy + 2,
            );
            let (hub_dim_d, dhx, dhy, dhp, dhr) = max_channel_diff_in_rect(
                &plus_0001_dim,
                &plus_ref_dim,
                pcx.saturating_sub(2),
                pcy.saturating_sub(2),
                pcx + 2,
                pcy + 2,
            );
            assert!(
                hub_d0 <= 2 && hub_dim_d0 <= 2,
                "Plus 4-way center hub touching seam at p=0.00001 (pcx={pcx}, pcy={pcy}): opaque ({h0x},{h0y}) {h0p:?} vs {h0r:?} (d={hub_d0}), dim ({dh0x},{dh0y}) {dh0p:?} vs {dh0r:?} (d={hub_dim_d0})"
            );
            // At p=0.0001 across a 215pt (~860px @ 4x) travel span, opposite-moving sectors open
            // by ~0.06px (~13/255 opaque, ~4/255 dimmed 0.25); verify zero darkening or hairline
            // artifact beyond that sub-tenth-pixel motion!
            assert!(
                hub_d <= 16 && hub_dim_d <= 5,
                "Plus 4-way center hub at p=0.0001 (pcx={pcx}, pcy={pcy}): opaque ({hx},{hy}) {hp:?} vs {hr:?} (d={hub_d}), dim ({dhx},{dhy}) {dhp:?} vs {dhr:?} (d={hub_dim_d})"
            );

            // Sample every interior spoke seam (`!edge_is_outer` runs) at 40% out from center (well
            // inside the Plus hub/arms away from outer halo) at p=0.00001 & p=0.0001 (opaque +
            // dimmed 0.25) and verify morphed spoke interior at p=0.01 has zero white hairline crack!
            let rest_fill_px = pixel_at(&plus_ref_a, pcx, pcy);
            let mut checked_spokes = 0_usize;
            for slice in plus_slices {
                let n = slice.start_points.len();
                let (tail_b, head_b) = slice.target_points.split_at(slice.cyclic_shift);
                let target_rot: Vec<(f64, f64)> =
                    head_b.iter().chain(tail_b.iter()).copied().collect();
                let mut idx = 0_usize;
                while idx < n {
                    if !slice.edge_is_outer[idx] {
                        let start = idx;
                        while idx < n && !slice.edge_is_outer[idx] {
                            idx += 1;
                        }
                        let run_end = idx;
                        // Pick the interior spoke point 40% from plus_center toward the outer cut.
                        let a_pt = slice.start_points[start];
                        let b_pt = slice.start_points[run_end % n];
                        let da = (a_pt.0 - plus_center.0).hypot(a_pt.1 - plus_center.1);
                        let db = (b_pt.0 - plus_center.0).hypot(b_pt.1 - plus_center.1);
                        let outer_cut = if db > da { b_pt } else { a_pt };
                        let sx = plus_center.0 + 0.40 * (outer_cut.0 - plus_center.0);
                        let sy = plus_center.1 + 0.40 * (outer_cut.1 - plus_center.1);
                        let spx_x = (sx * f64::from(plus_scale)).round() as u32;
                        let spx_y = (sy * f64::from(plus_scale)).round() as u32;

                        let p00001 = pixel_at(&plus_00001, spx_x, spx_y);
                        let pref = pixel_at(&plus_ref_a, spx_x, spx_y);
                        let diff_op0 = p00001[0]
                            .abs_diff(pref[0])
                            .max(p00001[1].abs_diff(pref[1]))
                            .max(p00001[2].abs_diff(pref[2]));
                        assert!(
                            diff_op0 <= 2,
                            "Plus opaque interior spoke crack/darkening at p=0.00001 ({spx_x},{spx_y}): {p00001:?} vs {pref:?}"
                        );

                        let p00001_dim = pixel_at(&plus_00001_dim, spx_x, spx_y);
                        let pref_dim = pixel_at(&plus_ref_dim, spx_x, spx_y);
                        let diff_dim0 = p00001_dim[0]
                            .abs_diff(pref_dim[0])
                            .max(p00001_dim[1].abs_diff(pref_dim[1]))
                            .max(p00001_dim[2].abs_diff(pref_dim[2]));
                        assert!(
                            diff_dim0 <= 2,
                            "Plus dimmed 0.25 interior spoke crack/darkening at p=0.00001 ({spx_x},{spx_y}): {p00001_dim:?} vs {pref_dim:?}"
                        );

                        let p0001 = pixel_at(&plus_0001, spx_x, spx_y);
                        let diff_op = p0001[0]
                            .abs_diff(pref[0])
                            .max(p0001[1].abs_diff(pref[1]))
                            .max(p0001[2].abs_diff(pref[2]));
                        assert!(
                            diff_op <= 16,
                            "Plus opaque interior spoke crack/darkening at p=0.0001 ({spx_x},{spx_y}): {p0001:?} vs {pref:?}"
                        );

                        let p0001_dim = pixel_at(&plus_0001_dim, spx_x, spx_y);
                        let diff_dim = p0001_dim[0]
                            .abs_diff(pref_dim[0])
                            .max(p0001_dim[1].abs_diff(pref_dim[1]))
                            .max(p0001_dim[2].abs_diff(pref_dim[2]));
                        assert!(
                            diff_dim <= 6
                                && p0001_dim[0].saturating_add(2) >= pref_dim[0]
                                && p0001_dim[1].saturating_add(2) >= pref_dim[1]
                                && p0001_dim[2].saturating_add(2) >= pref_dim[2],
                            "Plus dimmed 0.25 interior spoke crack/darkening at p=0.0001 ({spx_x},{spx_y}): {p0001_dim:?} vs {pref_dim:?}"
                        );
                        checked_spokes += 1;
                    } else {
                        idx += 1;
                    }
                }
                // At p = 0.01, each morphed Plus sector's bbox carries solid blue marker fill.
                let morphed_001: Vec<(f64, f64)> = slice
                    .start_points
                    .iter()
                    .zip(target_rot.iter())
                    .map(|(&(ax, ay), &(bx, by))| (ax + 0.01 * (bx - ax), ay + 0.01 * (by - ay)))
                    .collect();
                let mut mx0 = f64::INFINITY;
                let mut my0 = f64::INFINITY;
                let mut mx1 = f64::NEG_INFINITY;
                let mut my1 = f64::NEG_INFINITY;
                for &(x, y) in &morphed_001 {
                    mx0 = mx0.min(x);
                    my0 = my0.min(y);
                    mx1 = mx1.max(x);
                    my1 = my1.max(y);
                }
                let sector_blue = count_pixels_in_rect(
                    &plus_001,
                    (mx0 * f64::from(plus_scale)).floor().max(0.0) as u32,
                    (my0 * f64::from(plus_scale)).floor().max(0.0) as u32,
                    (mx1 * f64::from(plus_scale)).ceil() as u32,
                    (my1 * f64::from(plus_scale)).ceil() as u32,
                    |px| px[2] > px[0].saturating_add(120) && px[0].abs_diff(rest_fill_px[0]) <= 30,
                );
                assert!(
                    sector_blue >= 16,
                    "Plus morphed sector at p=0.01 must carry solid marker fill (got {sector_blue}px)"
                );
            }
            assert!(
                checked_spokes >= 8,
                "expected to sample >= 8 Plus interior spoke seams (checked {checked_spokes})"
            );

            // Also verify a short-travel Plus split stays gaplessly fused at p = 0.01 (opaque +
            // dimmed 0.25) across BOTH the 4-way center hub AND all 8 interior spoke seams
            // against resting Page A!
            let close_plus_comp = compile(
                &two_page_doc(
                    340.0,
                    220.0,
                    json!({
                        "type": "box",
                        "width": 340.0,
                        "height": 220.0,
                        "child": {
                            "type": "chart",
                            "id": "sc",
                            "spec": {
                                "type": "scatter",
                                "xLim": [0.0, 10.0],
                                "yLim": [0.0, 10.0],
                                "gridlines": "none",
                                "legendLoc": "none",
                                "series": [{
                                    "name": "All",
                                    "shape": "plus",
                                    "color": "#2563eb",
                                    "points": [{ "x": 5.0, "y": 5.0, "label": "Alpha" }]
                                }]
                            }
                        }
                    }),
                    json!({
                        "type": "box",
                        "width": 340.0,
                        "height": 220.0,
                        "child": {
                            "type": "chart",
                            "id": "sc",
                            "spec": {
                                "type": "scatter",
                                "xLim": [0.0, 10.0],
                                "yLim": [0.0, 10.0],
                                "gridlines": "none",
                                "legendLoc": "none",
                                "series": [
                                    { "name": "S1", "color": "#2563eb", "points": [{ "x": 4.8, "y": 4.7, "label": "Alpha" }] },
                                    { "name": "S2", "color": "#2563eb", "points": [{ "x": 5.2, "y": 4.7, "label": "Alpha" }] },
                                    { "name": "S3", "color": "#2563eb", "points": [{ "x": 5.2, "y": 5.3, "label": "Alpha" }] },
                                    { "name": "S4", "color": "#2563eb", "points": [{ "x": 4.8, "y": 5.3, "label": "Alpha" }] }
                                ]
                            }
                        }
                    }),
                )
                .to_string(),
                &fonts,
                &images,
            )
            .unwrap();
            let close_plan = extract_split_plan_for_test(&close_plus_comp, 0, 1, "sc", None, None);
            let (_, close_slices, close_disjoint) =
                expect_contour_plan(&close_plan.groups[0].geometry);
            assert!(
                close_disjoint,
                "short-travel Plus targets must be pairwise disjoint (Mode A)"
            );
            let close_center = close_slices[0].start_points[0];
            let ccx = (close_center.0 * f64::from(plus_scale)).round() as u32;
            let ccy = (close_center.1 * f64::from(plus_scale)).round() as u32;
            let mut close_sess = close_plus_comp
                .raster_session(&RasterOptions {
                    size: RasterSize::Scale { scale: plus_scale },
                })
                .unwrap();
            let c_ref_a = close_sess.render_frame(&page_id("p1"), None).unwrap();
            let c_0001 = close_sess
                .render_transition(&page_id("p1"), &page_id("p2"), &morph_only_spec(0.0001))
                .unwrap();
            let c_001 = close_sess
                .render_transition(&page_id("p1"), &page_id("p2"), &morph_only_spec(0.01))
                .unwrap();
            let dim_close = FrameState {
                overrides: vec![TargetOverride {
                    target: FrameTarget::ChartRole {
                        id: "sc".to_owned(),
                        role: ChartRole::Data,
                    },
                    opacity: Some(0.25),
                    transform: None,
                    wipe: None,
                    stroke_reveal: None,
                }],
                emphasis_boxes: Vec::new(),
                spotlight: None,
                camera: None,
            };
            let c_ref_dim = close_sess
                .render_frame(&page_id("p1"), Some(&dim_close))
                .unwrap();
            let c_0001_dim = close_sess
                .render_transition(
                    &page_id("p1"),
                    &page_id("p2"),
                    &TransitionSpec {
                        kind: TransitionKind::Morph {
                            exclude: Vec::new(),
                            pairs: Vec::new(),
                        },
                        progress: 0.0001,
                        from_state: Some(dim_close.clone()),
                        to_state: Some(dim_close.clone()),
                    },
                )
                .unwrap();
            let c_001_dim = close_sess
                .render_transition(
                    &page_id("p1"),
                    &page_id("p2"),
                    &TransitionSpec {
                        kind: TransitionKind::Morph {
                            exclude: Vec::new(),
                            pairs: Vec::new(),
                        },
                        progress: 0.01,
                        from_state: Some(dim_close.clone()),
                        to_state: Some(dim_close),
                    },
                )
                .unwrap();
            let (cd0_op, cx0, cy0, cp0, cr0) = max_channel_diff_in_rect(
                &c_0001,
                &c_ref_a,
                ccx.saturating_sub(2),
                ccy.saturating_sub(2),
                ccx + 2,
                ccy + 2,
            );
            let (cd0_dim, dcx0, dcy0, dcp0, dcr0) = max_channel_diff_in_rect(
                &c_0001_dim,
                &c_ref_dim,
                ccx.saturating_sub(2),
                ccy.saturating_sub(2),
                ccx + 2,
                ccy + 2,
            );
            assert!(
                cd0_op <= 2 && cd0_dim <= 2,
                "short-travel Plus spoke hub at p=0.0001 must stay crack/darkening-free: opaque ({cx0},{cy0}) {cp0:?} vs {cr0:?} (d={cd0_op}), dim ({dcx0},{dcy0}) {dcp0:?} vs {dcr0:?} (d={cd0_dim})"
            );
            let mut close_spokes = 0_usize;
            for slice in close_slices {
                let n = slice.start_points.len();
                let mut idx = 0_usize;
                while idx < n {
                    if !slice.edge_is_outer[idx] {
                        let start = idx;
                        while idx < n && !slice.edge_is_outer[idx] {
                            idx += 1;
                        }
                        let a_pt = slice.start_points[start];
                        let b_pt = slice.start_points[idx % n];
                        let da = (a_pt.0 - close_center.0).hypot(a_pt.1 - close_center.1);
                        let db = (b_pt.0 - close_center.0).hypot(b_pt.1 - close_center.1);
                        let outer_cut = if db > da { b_pt } else { a_pt };
                        let sx = ((close_center.0 + 0.40 * (outer_cut.0 - close_center.0))
                            * f64::from(plus_scale))
                        .round() as u32;
                        let sy = ((close_center.1 + 0.40 * (outer_cut.1 - close_center.1))
                            * f64::from(plus_scale))
                        .round() as u32;
                        let cop0 = pixel_at(&c_0001, sx, sy);
                        let cref = pixel_at(&c_ref_a, sx, sy);
                        let dop0 = cop0[0]
                            .abs_diff(cref[0])
                            .max(cop0[1].abs_diff(cref[1]))
                            .max(cop0[2].abs_diff(cref[2]));
                        let cdim0 = pixel_at(&c_0001_dim, sx, sy);
                        let cref_dim = pixel_at(&c_ref_dim, sx, sy);
                        let ddim0 = cdim0[0]
                            .abs_diff(cref_dim[0])
                            .max(cdim0[1].abs_diff(cref_dim[1]))
                            .max(cdim0[2].abs_diff(cref_dim[2]));
                        assert!(
                            dop0 <= 2 && ddim0 <= 2,
                            "short-travel Plus interior spoke at p=0.0001 ({sx},{sy}): opaque {cop0:?} vs {cref:?} (d={dop0}), dim {cdim0:?} vs {cref_dim:?} (d={ddim0})"
                        );
                        // At p = 0.01, sectors begin separating by ~0.5px at 4x; verify zero seam
                        // darkening on dimmed 0.25 (every channel >= resting dimmed Page A - 2).
                        let cdim1 = pixel_at(&c_001_dim, sx, sy);
                        assert!(
                            cdim1[0].saturating_add(2) >= cref_dim[0]
                                && cdim1[1].saturating_add(2) >= cref_dim[1]
                                && cdim1[2].saturating_add(2) >= cref_dim[2],
                            "short-travel Plus interior spoke at p=0.01 ({sx},{sy}) must not darken: {cdim1:?} vs {cref_dim:?}"
                        );
                        close_spokes += 1;
                    } else {
                        idx += 1;
                    }
                }
            }
            assert!(
                close_spokes >= 8,
                "expected to sample >= 8 short-travel Plus interior spokes (checked {close_spokes})"
            );
            assert_all_opaque(&c_001);
        }
    }

    // (b) Overlapping 0.72-opacity bubble compositor verification (Mode C!):
    //     1-series bubble (0.72 opacity) -> multi-series overlapping bubbles (with unlabeled points
    //     under Axis 1!). Large blue bubble (#2563eb, size 100) overlapped by smaller red bubble
    //     (#dc2626, size 25) right across the large bubble's 1.0pt solid blue rim AND interior!
    let bubble1_a = json!({
        "type": "box",
        "width": 340.0,
        "height": 220.0,
        "child": {
            "type": "chart",
            "id": "bub",
            "spec": {
                "type": "bubble",
                "xLim": [0.0, 10.0],
                "yLim": [0.0, 10.0],
                "sizeMax": 100.0,
                "sizeLegendLoc": "none",
                "gridlines": "none",
                "legendLoc": "none",
                "series": [{
                    "name": "All",
                    "color": "#2563eb",
                    "points": [
                        { "x": 4.0, "y": 5.0, "size": 100.0, "label": "Cluster" },
                        { "x": 8.0, "y": 5.0, "size": 60.0, "label": "Peer" }
                    ]
                }]
            }
        }
    });
    let bubble_multi_b = json!({
        "type": "box",
        "width": 340.0,
        "height": 220.0,
        "child": {
            "type": "chart",
            "id": "bub",
            "spec": {
                "type": "bubble",
                "xLim": [0.0, 10.0],
                "yLim": [0.0, 10.0],
                "sizeMax": 100.0,
                "sizeLegendLoc": "none",
                "gridlines": "none",
                "legendLoc": "none",
                "series": [
                    {
                        "name": "Cluster",
                        "color": "#dc2626",
                        "points": [
                            { "x": 4.0, "y": 5.0, "size": 100.0 },
                            { "x": 4.55, "y": 5.0, "size": 30.0 }
                        ]
                    },
                    {
                        "name": "Peer",
                        "color": "#16a34a",
                        "points": [
                            { "x": 8.8, "y": 4.2, "size": 50.0 },
                            { "x": 7.2, "y": 5.8, "size": 25.0 }
                        ]
                    }
                ]
            }
        }
    });
    let comp_bub = compile(
        &two_page_doc(340.0, 220.0, bubble1_a, bubble_multi_b).to_string(),
        &fonts,
        &images,
    )
    .unwrap();
    assert!(!comp_bub.has_errors(), "{:?}", comp_bub.diagnostics());
    let plan_bub = extract_split_plan_for_test(&comp_bub, 0, 1, "bub", None, None);
    assert_eq!(plan_bub.groups.len(), 2);
    let (cl_pb, cl_slices, cl_disjoint) = expect_contour_plan(&plan_bub.groups[0].geometry);
    let (pr_pb, pr_slices, pr_disjoint) = expect_contour_plan(&plan_bub.groups[1].geometry);
    assert_eq!(
        cl_slices.len(),
        2,
        "unlabeled multi-series bubbles must group under Cluster"
    );
    assert_eq!(
        pr_slices.len(),
        2,
        "unlabeled multi-series bubbles must group under Peer"
    );
    assert!(
        !cl_disjoint,
        "overlapping Cluster bubbles must set targets_pairwise_disjoint = false (Mode C)"
    );
    assert!(
        pr_disjoint,
        "disjoint Peer bubbles must set targets_pairwise_disjoint = true (Mode A)"
    );

    let mut sess_bub = comp_bub.raster_session(&opts).unwrap();
    let bub_ref_a = sess_bub.render_frame(&page_id("p1"), None).unwrap();
    let bub_ref_b = sess_bub.render_frame(&page_id("p2"), None).unwrap();
    let bub_0001 = sess_bub
        .render_transition(&page_id("p1"), &page_id("p2"), &morph_only_spec(0.0001))
        .unwrap();
    let bub_001 = sess_bub
        .render_transition(&page_id("p1"), &page_id("p2"), &morph_only_spec(0.01))
        .unwrap();
    let bub_099 = sess_bub
        .render_transition(&page_id("p1"), &page_id("p2"), &morph_only_spec(0.99))
        .unwrap();

    // 1. Touching seams inside 0.72-opacity parent bubbles have ZERO hairline crack AND ZERO
    //    opacity darkening buildup vs resting Page A:
    //    - Mode C overlapping Cluster at p=0.0001 (true touching seam before target overlap starts)
    //    - Mode A disjoint Peer at p=0.0001 and p=0.01 (slices separate cleanly without overlapping)
    let bcx = (cl_pb.center_x() * 2.0).round() as u32;
    let bcy = (cl_pb.center_y() * 2.0).round() as u32;
    let (seam_c_d, sx, sy, spx, srx) = max_channel_diff_in_rect(
        &bub_0001,
        &bub_ref_a,
        bcx.saturating_sub(3),
        bcy.saturating_sub(8),
        bcx + 3,
        bcy + 8,
    );
    assert!(
        seam_c_d <= 3,
        "Mode C 0.72-alpha bubble touching seam crack/darkening at p=0.0001 ({sx},{sy}): {spx:?} vs {srx:?}"
    );
    let pcx = (pr_pb.center_x() * 2.0).round() as u32;
    let pcy = (pr_pb.center_y() * 2.0).round() as u32;
    let (seam_a_d, psx, psy, pspx, psrx) = max_channel_diff_in_rect(
        &bub_0001,
        &bub_ref_a,
        pcx.saturating_sub(2),
        pcy.saturating_sub(5),
        pcx + 2,
        pcy + 5,
    );
    assert!(
        seam_a_d <= 3,
        "Mode A 0.72-alpha bubble touching seam crack/darkening at p=0.0001 ({psx},{psy}): {pspx:?} vs {psrx:?}"
    );
    // At p=0.01, disjoint NE/SW Peer bubbles start separating smoothly without darkening.
    assert_all_opaque(&bub_001);

    // 2. At p=0.99: overlapping 0.72-opacity bubbles match resting SourceOver (ZERO BlendMode::Plus
    //    white/cyan blowout!) at the true overlap lens midpoint inside BOTH bubbles!
    let b_large = cl_slices[0].target_bbox;
    let b_small = cl_slices[1].target_bbox;
    let lens_x0 = b_large.x0.max(b_small.x0);
    let lens_x1 = b_large.x1.min(b_small.x1);
    assert!(
        lens_x1 > lens_x0 + 4.0,
        "Cluster bubbles must have a clear overlap lens ([{lens_x0}, {lens_x1}])"
    );
    let ov_cx = (0.5 * (lens_x0 + lens_x1) * 2.0).round() as u32;
    let ov_cy = (b_small.center_y() * 2.0).round() as u32;
    let (ov_d, ox, oy, opx, orx) = max_channel_diff_in_rect(
        &bub_099,
        &bub_ref_b,
        ov_cx.saturating_sub(2),
        ov_cy.saturating_sub(2),
        ov_cx + 2,
        ov_cy + 2,
    );
    assert!(
        ov_d <= 8,
        "overlapping 0.72 bubbles at p=0.99 must match resting SourceOver ({ox},{oy}): {opx:?} vs {orx:?}"
    );
    // Verify the overlap lens pixel is rich 0.92-alpha red (~[223, 55, 55], NOT blown out white/cyan!).
    let ov_px = pixel_at(&bub_099, ov_cx, ov_cy);
    assert!(
        ov_px[0] > 200 && ov_px[1] < 70 && ov_px[2] < 70,
        "overlapping red bubbles must stay 0.92-alpha red hue without additive blowout, got {ov_px:?}"
    );

    // 3. Direct transparent-Pixmap Mode C raw-alpha verification (both full 1.0 AND dimmed 0.25)
    //    PLUS MaskPool zero-leak verification!
    let dim_bub = FrameState {
        overrides: vec![TargetOverride {
            target: FrameTarget::ChartRole {
                id: "bub".to_owned(),
                role: ChartRole::Data,
            },
            opacity: Some(0.25),
            transform: None,
            wipe: None,
            stroke_reveal: None,
        }],
        emphasis_boxes: Vec::new(),
        spotlight: None,
        camera: None,
    };
    let ref_b_dim = sess_bub
        .render_frame(&page_id("p2"), Some(&dim_bub))
        .unwrap();
    let bub_099_dim = sess_bub
        .render_transition(
            &page_id("p1"),
            &page_id("p2"),
            &TransitionSpec {
                kind: TransitionKind::Morph {
                    exclude: Vec::new(),
                    pairs: Vec::new(),
                },
                progress: 0.99,
                from_state: Some(dim_bub.clone()),
                to_state: Some(dim_bub.clone()),
            },
        )
        .unwrap();
    // Check left rim of large bubble (where it doesn't overlap small bubble): dimmed 0.25 solid
    // red rim has G = 255 - 0.25*(255 - 38) = 201 (atomic alpha 64); a non-atomic rim pop
    // (alpha 98) would darken G down to 171! Verify every pixel in the 5x5 rim neighborhood keeps
    // G >= 196 and matches resting dimmed Page B within <= 10 (allowing 1% p=0.99 AA motion).
    let rim_x = (b_large.x0 * 2.0).round() as u32;
    let rim_y = (b_large.center_y() * 2.0).round() as u32;
    let (rim_d, rx, ry, rpx, rrx) = max_channel_diff_in_rect(
        &bub_099_dim,
        &ref_b_dim,
        rim_x.saturating_sub(2),
        rim_y.saturating_sub(2),
        rim_x + 2,
        rim_y + 2,
    );
    let mut min_rim_g = 255_u8;
    for y in rim_y.saturating_sub(2)..=(rim_y + 2) {
        for x in rim_x.saturating_sub(2)..=(rim_x + 2) {
            min_rim_g = min_rim_g.min(pixel_at(&bub_099_dim, x, y)[1]);
        }
    }
    assert!(
        rim_d <= 12 && min_rim_g >= 196,
        "dimmed 0.25 overlapping bubble rim pop at ({rx},{ry}): {rpx:?} vs {rrx:?} (min_rim_g={min_rim_g})"
    );

    // Direct transparent-canvas raw-alpha probe for Mode C (verifying alpha <= 236 on 0.72 overlap
    // and alpha <= 66 on dimmed 0.25 atomic rim + zero leaked MaskPool masks!).
    for (label, dim_ov) in [("full", None), ("dim25", Some(&dim_bub))] {
        let ov_a = dim_ov.map(|fs| validate_chart_ov_for_test(&comp_bub, 0, "bub", fs));
        let ov_b = dim_ov.map(|fs| validate_chart_ov_for_test(&comp_bub, 1, "bub", fs));
        let node_a = *comp_bub.doc().pages[0]
            .node_by_element_id
            .get("bub")
            .unwrap();
        let node_b = *comp_bub.doc().pages[1]
            .node_by_element_id
            .get("bub")
            .unwrap();
        let crate::compiler::bind::BoundNode::Chart(chart_a) =
            &comp_bub.doc().node(node_a).unwrap().kind
        else {
            panic!("expected chart");
        };
        let crate::compiler::bind::BoundNode::Chart(chart_b) =
            &comp_bub.doc().node(node_b).unwrap().kind
        else {
            panic!("expected chart");
        };
        let lo_a = comp_bub.layout().node(node_a).unwrap();
        let lo_b = comp_bub.layout().node(node_b).unwrap();
        let LaidOutNodeKind::Chart(scene_a) = &lo_a.kind else {
            panic!("expected chart scene");
        };
        let LaidOutNodeKind::Chart(scene_b) = &lo_b.kind else {
            panic!("expected chart scene");
        };
        let amb_a = super::collect_ambiguous_keys(&chart_a.spec);
        let amb_b = super::collect_ambiguous_keys(&chart_b.spec);
        let ext_a = super::extract_chart_scene(
            node_a,
            &chart_a.spec,
            scene_a,
            (
                f64::from(lo_a.rect.x().get()),
                f64::from(lo_a.rect.y().get()),
            ),
            ov_a.as_ref(),
            false,
            &amb_a,
        );
        let ext_b = super::extract_chart_scene(
            node_b,
            &chart_b.spec,
            scene_b,
            (
                f64::from(lo_b.rect.x().get()),
                f64::from(lo_b.rect.y().get()),
            ),
            ov_b.as_ref(),
            false,
            &amb_b,
        );
        let plan_dir = crate::compiler::emit::raster::morph_chart_split::plan_chart_split_merge(
            &chart_a.spec,
            &chart_b.spec,
            &ext_a,
            &ext_b,
            &indexmap::IndexSet::new(),
            &indexmap::IndexSet::new(),
        );
        let mut pm = Pixmap::new(680, 440).unwrap();
        let mut mask_pool = MaskPool::new();
        {
            let mut rt = RenderTarget::new(&mut pm, &mut mask_pool, 2.0, 0.0, 0.0);
            let sctx = SplitRenderCtx {
                base_scale: 2.0,
                ext_a: &ext_a,
                ext_b: &ext_b,
                pre_a: &[],
                pre_b: &[],
                p_geom: 0.99,
                p_color: 0.99,
            };
            render_split_merge_group(&mut rt, &sctx, &plan_dir.groups[0]).unwrap();
            rt.finish();
        }
        assert!(
            !mask_pool.pooled_sizes().is_empty(),
            "{label}: MaskPool must have received released reused mask with zero leak"
        );
        let px_ov = pm.pixel(ov_cx, ov_cy).unwrap();
        if dim_ov.is_none() {
            assert!(
                (220..=236).contains(&px_ov.alpha()),
                "overlapping 0.72 bubbles raw premul alpha must be ~235 (<= 236), got {}",
                px_ov.alpha()
            );
        } else {
            let mut max_rim_a = 0_u8;
            for dy in -2_i32..=2 {
                for dx in -2_i32..=2 {
                    let p = pm
                        .pixel((rim_x as i32 + dx) as u32, (rim_y as i32 + dy) as u32)
                        .unwrap();
                    max_rim_a = max_rim_a.max(p.alpha());
                }
            }
            assert!(
                (58..=66).contains(&max_rim_a),
                "dimmed 0.25 overlapping bubble atomic rim alpha must be ~64 (<= 66, NOT 98), got {max_rim_a}"
            );
        }
    }

    // (c) Hollow `fillOpacity: 0.0` bubbles render cleanly with empty white interior and solid stroke!
    let hollow_bub_b = json!({
        "type": "box",
        "width": 340.0,
        "height": 220.0,
        "child": {
            "type": "chart",
            "id": "hb",
            "spec": {
                "type": "bubble",
                "fillOpacity": 0.0,
                "xLim": [0.0, 10.0],
                "yLim": [0.0, 10.0],
                "sizeMax": 100.0,
                "sizeLegendLoc": "none",
                "gridlines": "none",
                "legendLoc": "none",
                "series": [
                    { "name": "A", "color": "#2563eb", "points": [{ "x": 3.0, "y": 5.0, "size": 100.0 }, { "x": 4.0, "y": 5.0, "size": 40.0 }] },
                    { "name": "B", "color": "#16a34a", "points": [{ "x": 7.0, "y": 5.0, "size": 80.0 }, { "x": 8.0, "y": 5.0, "size": 30.0 }] }
                ]
            }
        }
    });
    let comp_hb = compile(
        &two_page_doc(
            340.0,
            220.0,
            json!({
                "type": "box",
                "width": 340.0,
                "height": 220.0,
                "child": {
                    "type": "chart",
                    "id": "hb",
                    "spec": {
                        "type": "pie",
                        "slices": [{ "label": "A", "value": 60.0 }, { "label": "B", "value": 40.0 }],
                        "sliceLabels": "none",
                        "legendLoc": "none"
                    }
                }
            }),
            hollow_bub_b,
        )
        .to_string(),
        &fonts,
        &images,
    )
    .unwrap();
    assert!(!comp_hb.has_errors(), "{:?}", comp_hb.diagnostics());
    let plan_hb = extract_split_plan_for_test(&comp_hb, 0, 1, "hb", None, None);
    assert_eq!(plan_hb.groups.len(), 2);
    let mut sess_hb = comp_hb.raster_session(&opts).unwrap();
    let hb_099 = sess_hb
        .render_transition(&page_id("p1"), &page_id("p2"), &morph_only_spec(0.99))
        .unwrap();
    let hb_ref_b = sess_hb.render_frame(&page_id("p2"), None).unwrap();
    let (_, hb_a_slices, _) = expect_contour_plan(&plan_hb.groups[0].geometry);
    let hb_b0 = hb_a_slices[0].target_bbox;
    // Interior of hollow bubble A0 (away from A1 overlap) must be near-white at p=0.99!
    let hb_px = pixel_at(
        &hb_099,
        ((hb_b0.x0 + 4.0) * 2.0).round() as u32,
        (hb_b0.center_y() * 2.0).round() as u32,
    );
    let hb_ref_px = pixel_at(
        &hb_ref_b,
        ((hb_b0.x0 + 4.0) * 2.0).round() as u32,
        (hb_b0.center_y() * 2.0).round() as u32,
    );
    assert!(
        hb_px[0] > 240 && hb_px[1] > 240 && hb_px[2] > 240 && hb_ref_px == [255, 255, 255, 255],
        "hollow fillOpacity=0.0 bubble interior must clear to white at p=0.99 (got {hb_px:?} vs {hb_ref_px:?})"
    );

    // (d) Mode C painter's-order border z-order proof (Axis 2): large blue bubble (#2563eb, size 100)
    //     overlapped across its solid blue rim by a smaller red bubble (#dc2626, size 30).
    //     At p=0.99, the smaller red bubble's 0.72 fill MUST paint OVER the large blue bubble's
    //     solid border (`r > b`, matching resting Page B), falsifying any fill-then-stroke ordering!
    let zorder_comp = compile(
        &two_page_doc(
            340.0,
            220.0,
            json!({
                "type": "box",
                "width": 340.0,
                "height": 220.0,
                "child": {
                    "type": "chart",
                    "id": "zo",
                    "spec": {
                        "type": "timelineBars",
                        "categories": ["Spot"],
                        "values": [100.0],
                        "showValues": false,
                        "gridlines": "hidden",
                        "legendLoc": "none"
                    }
                }
            }),
            json!({
                "type": "box",
                "width": 340.0,
                "height": 220.0,
                "child": {
                    "type": "chart",
                    "id": "zo",
                    "spec": {
                        "type": "bubble",
                        "xLim": [0.0, 10.0],
                        "yLim": [0.0, 10.0],
                        "sizeMax": 100.0,
                        "sizeLegendLoc": "none",
                        "gridlines": "none",
                        "legendLoc": "none",
                        "series": [
                            { "name": "LargeBlue", "color": "#2563eb", "points": [{ "x": 4.5, "y": 5.0, "size": 100.0, "label": "Spot" }] },
                            { "name": "SmallRed", "color": "#dc2626", "points": [{ "x": 5.05, "y": 5.0, "size": 30.0, "label": "Spot" }] }
                        ]
                    }
                }
            }),
        )
        .to_string(),
        &fonts,
        &images,
    )
    .unwrap();
    assert!(!zorder_comp.has_errors(), "{:?}", zorder_comp.diagnostics());
    let zo_plan = extract_split_plan_for_test(&zorder_comp, 0, 1, "zo", None, None);
    let (_, zo_slices, zo_disjoint) = expect_contour_plan(&zo_plan.groups[0].geometry);
    assert!(!zo_disjoint);
    let blue_bbox = zo_slices[0].target_bbox;
    let red_bbox = zo_slices[1].target_bbox;
    // Right rim of LargeBlue sits at x = blue_bbox.x1, strictly inside SmallRed's interior!
    assert!(
        blue_bbox.x1 > red_bbox.x0 + 2.0 && blue_bbox.x1 < red_bbox.x1 - 2.0,
        "LargeBlue right rim ({}) must sit inside SmallRed [{}, {}]",
        blue_bbox.x1,
        red_bbox.x0,
        red_bbox.x1
    );
    let mut zo_sess = zorder_comp.raster_session(&opts).unwrap();
    let zo_ref_b = zo_sess.render_frame(&page_id("p2"), None).unwrap();
    let zo_099 = zo_sess
        .render_transition(&page_id("p1"), &page_id("p2"), &morph_only_spec(0.99))
        .unwrap();
    let rim_cross_x = (blue_bbox.x1 * 2.0).round() as u32;
    let rim_cross_y = (blue_bbox.center_y() * 2.0).round() as u32;
    let cross_px = pixel_at(&zo_099, rim_cross_x, rim_cross_y);
    let cross_ref = pixel_at(&zo_ref_b, rim_cross_x, rim_cross_y);
    assert!(
        cross_px[0] > cross_px[2]
            && cross_px[0].abs_diff(cross_ref[0]) <= 8
            && cross_px[2].abs_diff(cross_ref[2]) <= 8,
        "SmallRed 0.72 fill MUST paint OVER LargeBlue solid rim at ({rim_cross_x},{rim_cross_y}): got {cross_px:?} vs resting {cross_ref:?}"
    );

    // (e) Mode B (fill-only + heterogeneous child opacities): 1-slice pie (no stroke) ->
    //     stackedTimelineBars (no stroke) with S1 highlighted at 1.0 and S2 dimmed to 0.25!
    let mode_b_comp = compile(
        &two_page_doc(
            320.0,
            200.0,
            json!({
                "type": "box",
                "width": 320.0,
                "height": 200.0,
                "child": {
                    "type": "chart",
                    "id": "mb",
                    "spec": {
                        "type": "pie",
                        "slices": [{ "label": "Total", "value": 100.0, "color": "#2563eb" }],
                        "sliceLabels": "none",
                        "legendLoc": "none"
                    }
                }
            }),
            json!({
                "type": "box",
                "width": 320.0,
                "height": 200.0,
                "child": {
                    "type": "chart",
                    "id": "mb",
                    "spec": {
                        "type": "stackedTimelineBars",
                        "categories": ["Total"],
                        "series": [
                            { "name": "S1", "values": [50.0], "color": "#2563eb" },
                            { "name": "S2", "values": [50.0], "color": "#16a34a" }
                        ],
                        "showTotals": false,
                        "segmentLabels": "none",
                        "gridlines": "hidden",
                        "legendLoc": "none"
                    }
                }
            }),
        )
        .to_string(),
        &fonts,
        &images,
    )
    .unwrap();
    let dim_s2 = FrameState {
        overrides: vec![TargetOverride {
            target: FrameTarget::Chart {
                id: "mb".to_owned(),
                target: ChartTarget::StackedSegment {
                    category_index: 0,
                    series_index: 1,
                },
                part: None,
            },
            opacity: Some(0.25),
            transform: None,
            wipe: None,
            stroke_reveal: None,
        }],
        emphasis_boxes: Vec::new(),
        spotlight: None,
        camera: None,
    };
    let mut mb_sess = mode_b_comp.raster_session(&opts).unwrap();
    let mb_ref_a = mb_sess.render_frame(&page_id("p1"), None).unwrap();
    let mb_ref_b = mb_sess.render_frame(&page_id("p2"), Some(&dim_s2)).unwrap();
    let mb_0001 = mb_sess
        .render_transition(
            &page_id("p1"),
            &page_id("p2"),
            &TransitionSpec {
                kind: TransitionKind::Morph {
                    exclude: Vec::new(),
                    pairs: Vec::new(),
                },
                progress: 0.0001,
                from_state: None,
                to_state: Some(dim_s2.clone()),
            },
        )
        .unwrap();
    let mb_099 = mb_sess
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
                to_state: Some(dim_s2),
            },
        )
        .unwrap();
    let mb_plan = extract_split_plan_for_test(&mode_b_comp, 0, 1, "mb", None, None);
    let (mb_pb, mb_slices, _) = expect_contour_plan(&mb_plan.groups[0].geometry);
    let (mb_d0, mx, my, mp, mr) = max_channel_diff_in_rect(
        &mb_0001,
        &mb_ref_a,
        ((mb_pb.center_x() - 4.0) * 2.0).round() as u32,
        ((mb_pb.center_y() - 4.0) * 2.0).round() as u32,
        ((mb_pb.center_x() + 4.0) * 2.0).round() as u32,
        ((mb_pb.center_y() + 4.0) * 2.0).round() as u32,
    );
    assert!(
        mb_d0 <= 4,
        "Mode B heterogeneous fill-only touching seam at p=0.0001 ({mx},{my}): {mp:?} vs {mr:?}"
    );
    // At p=0.99, S1 is opaque blue and S2 is dimmed 0.25 green, matching resting Page B!
    let s2_cx = (mb_slices[1].target_bbox.center_x() * 2.0).round() as u32;
    let s2_cy = (mb_slices[1].target_bbox.center_y() * 2.0).round() as u32;
    let s2_px = pixel_at(&mb_099, s2_cx, s2_cy);
    let s2_ref = pixel_at(&mb_ref_b, s2_cx, s2_cy);
    assert!(
        s2_px[0].abs_diff(s2_ref[0]) <= 5
            && s2_px[1].abs_diff(s2_ref[1]) <= 5
            && s2_px[2].abs_diff(s2_ref[2]) <= 5,
        "Mode B dimmed S2 at p=0.99 must match resting Page B: got {s2_px:?} vs {s2_ref:?}"
    );
}

#[test]
fn spec9_scenario5_time_reversal_symmetry_and_ylim_clip_continuity() {
    let fonts = latin_fonts();
    let images = ImageAssets::new();
    let opts = RasterOptions {
        size: RasterSize::Scale { scale: 1.5 },
    };

    let wrap = |spec: Value| {
        json!({
            "type": "box",
            "width": 340.0,
            "height": 220.0,
            "child": { "type": "chart", "id": "sym", "spec": spec }
        })
    };

    let dim_state = FrameState {
        overrides: vec![TargetOverride {
            target: FrameTarget::ChartRole {
                id: "sym".to_owned(),
                role: ChartRole::Data,
            },
            opacity: Some(0.25),
            transform: None,
            wipe: None,
            stroke_reveal: None,
        }],
        emphasis_boxes: Vec::new(),
        spotlight: None,
        camera: None,
    };

    let hide_one_tile = FrameState {
        overrides: vec![TargetOverride {
            target: FrameTarget::Chart {
                id: "sym".to_owned(),
                target: ChartTarget::Tile {
                    group_index: Some(0),
                    item_index: 1,
                },
                part: None,
            },
            opacity: Some(0.0),
            transform: None,
            wipe: None,
            stroke_reveal: None,
        }],
        emphasis_boxes: Vec::new(),
        spotlight: None,
        camera: None,
    };

    type SymmetryCase = (
        &'static str,
        Value,
        Value,
        Option<FrameState>,
        Option<FrameState>,
    );
    let cases: [SymmetryCase; 6] = [
        (
            "pie_vs_stacked_ylim_clipped",
            json!({
                "type": "pie",
                "slices": [
                    { "label": "Q1", "value": 90.0, "color": "#2563eb" },
                    { "label": "Q2", "value": 40.0, "color": "#16a34a" }
                ],
                "sliceLabels": "none",
                "legendLoc": "none"
            }),
            json!({
                "type": "stackedTimelineBars",
                "categories": ["Q1", "Q2"],
                "series": [
                    { "name": "S1", "values": [50.0, 20.0], "color": "#2563eb" },
                    { "name": "S2", "values": [40.0, 20.0], "color": "#16a34a" }
                ],
                "yLim": [0.0, 60.0],
                "showTotals": false,
                "segmentLabels": "none",
                "gridlines": "hidden",
                "legendLoc": "none"
            }),
            None,
            None,
        ),
        (
            "donut_vs_grouped_bars",
            json!({
                "type": "donut",
                "innerRadiusRatio": 0.55,
                "slices": [
                    { "label": "Q1", "value": 60.0, "color": "#2563eb" },
                    { "label": "Q2", "value": 40.0, "color": "#16a34a" }
                ],
                "sliceLabels": "none",
                "legendLoc": "none"
            }),
            json!({
                "type": "groupedBars",
                "categories": ["Q1", "Q2"],
                "series": [
                    { "name": "S1", "values": [35.0, 25.0], "color": "#2563eb" },
                    { "name": "S2", "values": [25.0, 15.0], "color": "#f59e0b" }
                ],
                "showValues": false,
                "gridlines": "hidden",
                "legendLoc": "none"
            }),
            None,
            None,
        ),
        (
            "hollow_donut1_vs_grouped_treemap_n2",
            json!({
                "type": "donut",
                "innerRadiusRatio": 0.58,
                "slices": [{ "label": "Total", "value": 100.0, "color": "#2563eb" }],
                "sliceLabels": "none",
                "legendLoc": "none"
            }),
            json!({
                "type": "groupedTreemap",
                "tiling": "squarified",
                "groupLabels": "name",
                "tileLabels": "none",
                "groups": [{
                    "label": "Total",
                    "color": "#2563eb",
                    "items": [
                        { "label": "A", "value": 60.0, "color": "#2563eb" },
                        { "label": "B", "value": 40.0, "color": "#16a34a" }
                    ]
                }]
            }),
            None,
            None,
        ),
        (
            "hollow_donut1_vs_grouped_treemap_n1_fallback",
            json!({
                "type": "donut",
                "innerRadiusRatio": 0.58,
                "slices": [{ "label": "Total", "value": 100.0, "color": "#2563eb" }],
                "sliceLabels": "none",
                "legendLoc": "none"
            }),
            json!({
                "type": "groupedTreemap",
                "tiling": "squarified",
                "groupLabels": "name",
                "tileLabels": "none",
                "groups": [{
                    "label": "Total",
                    "color": "#2563eb",
                    "items": [
                        { "label": "A", "value": 60.0, "color": "#2563eb" },
                        { "label": "B", "value": 40.0, "color": "#16a34a" }
                    ]
                }]
            }),
            None,
            Some(hide_one_tile),
        ),
        (
            "bar_vs_overlapping_bubble_ylim_dimmed",
            json!({
                "type": "timelineBars",
                "categories": ["Alpha", "Beta"],
                "values": [80.0, 50.0],
                "yLim": [0.0, 60.0],
                "showValues": false,
                "gridlines": "hidden",
                "legendLoc": "none"
            }),
            json!({
                "type": "bubble",
                "xLim": [0.0, 10.0],
                "yLim": [0.0, 10.0],
                "sizeMax": 100.0,
                "sizeLegendLoc": "none",
                "gridlines": "none",
                "legendLoc": "none",
                "series": [
                    {
                        "name": "Alpha",
                        "color": "#2563eb",
                        "points": [
                            { "x": 3.0, "y": 5.0, "size": 90.0 },
                            { "x": 3.6, "y": 5.2, "size": 45.0 }
                        ]
                    },
                    {
                        "name": "Beta",
                        "color": "#dc2626",
                        "points": [
                            { "x": 7.0, "y": 6.0, "size": 70.0 },
                            { "x": 7.5, "y": 5.8, "size": 30.0 }
                        ]
                    }
                ]
            }),
            Some(dim_state.clone()),
            Some(dim_state),
        ),
        (
            "lollipop_vs_grouped_treemap_squarified",
            json!({
                "type": "timelineBars",
                "style": "lollipop",
                "categories": ["US", "EU"],
                "values": [120.0, 80.0],
                "showValues": false,
                "gridlines": "hidden",
                "legendLoc": "none"
            }),
            json!({
                "type": "groupedTreemap",
                "tiling": "squarified",
                "groupLabels": "name",
                "tileLabels": "none",
                "groups": [
                    {
                        "label": "US",
                        "color": "#2563eb",
                        "items": [
                            { "label": "Core", "value": 70.0, "color": "#2563eb" },
                            { "label": "Cloud", "value": 50.0, "color": "#16a34a" }
                        ]
                    },
                    {
                        "label": "EU",
                        "color": "#f59e0b",
                        "items": [
                            { "label": "Pro", "value": 50.0, "color": "#f59e0b" },
                            { "label": "Ops", "value": 30.0, "color": "#dc2626" }
                        ]
                    }
                ]
            }),
            None,
            None,
        ),
    ];

    for (name, spec_a, spec_b, state_a, state_b) in cases {
        let comp = compile(
            &two_page_doc(340.0, 220.0, wrap(spec_a), wrap(spec_b)).to_string(),
            &fonts,
            &images,
        )
        .unwrap();
        assert!(!comp.has_errors(), "{name}: {:?}", comp.diagnostics());
        let mut sess = comp.raster_session(&opts).unwrap();
        for p in [0.25_f32, 0.5, 0.75] {
            let f_split = sess
                .render_transition(
                    &page_id("p1"),
                    &page_id("p2"),
                    &TransitionSpec {
                        kind: TransitionKind::Morph {
                            exclude: Vec::new(),
                            pairs: Vec::new(),
                        },
                        progress: p,
                        from_state: state_a.clone(),
                        to_state: state_b.clone(),
                    },
                )
                .unwrap();
            let f_merge = sess
                .render_transition(
                    &page_id("p2"),
                    &page_id("p1"),
                    &TransitionSpec {
                        kind: TransitionKind::Morph {
                            exclude: Vec::new(),
                            pairs: Vec::new(),
                        },
                        progress: 1.0 - p,
                        from_state: state_b.clone(),
                        to_state: state_a.clone(),
                    },
                )
                .unwrap();
            assert_eq!(
                f_split.pixels(),
                f_merge.pixels(),
                "{name}: Split({p}) must match Merge({}) bit-for-bit",
                1.0 - p
            );
        }

        // For the yLim-clipped pie -> stackedTimelineBars case, verify zero bar ink leaks above
        // the plot_box top edge at p = 0.90 (smooth clip continuity without pop).
        if name == "pie_vs_stacked_ylim_clipped" {
            let node_b = *comp.doc().pages[1].node_by_element_id.get("sym").unwrap();
            let lo_b = comp.layout().node(node_b).unwrap();
            let LaidOutNodeKind::Chart(scene_b) = &lo_b.kind else {
                panic!("expected laid-out chart");
            };
            let plot_top_y = f64::from(lo_b.rect.y().get() + scene_b.plot_box.y().get());
            let f_090 = sess
                .render_transition(&page_id("p1"), &page_id("p2"), &morph_only_spec(0.90))
                .unwrap();
            let leaked = count_pixels_in_rect(
                &f_090,
                0,
                0,
                f_090.width().saturating_sub(1),
                ((plot_top_y - 4.0).max(0.0) * 1.5).floor() as u32,
                |px| px[0] < 220 || px[1] < 220 || px[2] < 220,
            );
            assert_eq!(
                leaked, 0,
                "yLim-clipped pie -> stackedTimelineBars must leak zero clipped ink above plot_box top at p=0.90"
            );
        }
    }
}

#[test]
fn spec9_synthetic_all_or_nothing_gate_rejects_open_path_line_and_zero_area_n1_and_n2() {
    use crate::charts::{
        BarSeriesInput, CartesianChrome, ChartClipState, ChartCompactMode, ChartPrimitive,
        ChartRenderSpec, ChartScene, ChartStroke, ChartTag, ChartViewport, PathCommand, PieInput,
        PieSliceInput, StackedTimelineBarsInput,
    };
    use crate::geometry::{Point, Pt, Rect};
    use crate::id::NodeId;
    use crate::spec::{
        EndLabelMode, Rgba, SegmentLabelMode, SliceLabelMode, SliceLabelPlacement, StrokeStyle,
    };
    use indexmap::IndexSet;

    let pt = |v: f32| Pt::new("test", v).unwrap();
    let p2 = |x: f32, y: f32| Point { x: pt(x), y: pt(y) };
    let fill = Some(Rgba {
        r: 37,
        g: 99,
        b: 235,
        a: 255,
    });
    let stroke = ChartStroke {
        color: Rgba {
            r: 17,
            g: 24,
            b: 39,
            a: 255,
        },
        width: Pt::positive("w", 1.5).unwrap(),
        style: StrokeStyle::Solid,
    };
    let spec_one = ChartRenderSpec::Pie(PieInput {
        slices: vec![PieSliceInput {
            label: "Alpha".to_owned(),
            value: 100.0,
            color: None,
        }],
        value_fmt: None,
        percent_fmt: None,
        slice_labels: SliceLabelMode::None,
        label_placement: SliceLabelPlacement::Auto,
        legend_loc: None,
        legend_ncol: None,
    });
    let spec_many = ChartRenderSpec::StackedTimelineBars(StackedTimelineBarsInput {
        categories: vec!["Alpha".to_owned()],
        series: vec![
            BarSeriesInput {
                name: "S1".to_owned(),
                values: vec![50.0],
                color: None,
                value_labels: None,
            },
            BarSeriesInput {
                name: "S2".to_owned(),
                values: vec![50.0],
                color: None,
                value_labels: None,
            },
        ],
        forecast_start: None,
        axis_label: None,
        value_fmt: None,
        y_lim: None,
        show_totals: false,
        total_labels: None,
        segment_labels: SegmentLabelMode::None,
        end_labels: EndLabelMode::None,
        category_tick_step: None,
        legend_loc: None,
        legend_ncol: None,
        chrome: CartesianChrome::default(),
        marks: Vec::new(),
    });

    let vp = ChartViewport::new(pt(200.0), pt(200.0)).unwrap();
    let plot_box = Rect::new(pt(10.0), pt(10.0), pt(180.0), pt(180.0)).unwrap();

    let make_scene = |primitives: Vec<ChartPrimitive>| ChartScene {
        viewport: vp,
        plot_box,
        font_families: vec!["Instrument Sans".to_owned()],
        primitives,
        zero_baseline: None,
        compact_mode: ChartCompactMode::Regular,
        clip_state: ChartClipState::Unclipped,
        domains: None,
        category_ticks: None,
        legend: None,
        value_labels: None,
        segment_labels: None,
        end_labels: None,
        stacked_area: None,
        polar: None,
        sankey: None,
        treemap: None,
    };

    let scene_one = make_scene(vec![ChartPrimitive::tagged_one(
        ChartTag::target(
            ChartTarget::Slice { slice_index: 0 },
            crate::charts::ChartPart::Shape,
            None,
        ),
        ChartPrimitive::Circle {
            center: p2(100.0, 100.0),
            radius: pt(50.0),
            fill,
            stroke: None,
        },
    )]);

    let good_child = ChartPrimitive::Rect {
        rect: Rect::new(pt(20.0), pt(20.0), pt(40.0), pt(60.0)).unwrap(),
        radius: Pt::ZERO,
        fill,
        stroke: None,
    };
    let bad_children = [
        ChartPrimitive::Line {
            start: p2(10.0, 10.0),
            end: p2(80.0, 10.0),
            stroke,
        },
        ChartPrimitive::Path {
            commands: vec![
                PathCommand::MoveTo(p2(10.0, 10.0)),
                PathCommand::LineTo(p2(80.0, 10.0)),
                PathCommand::LineTo(p2(80.0, 80.0)),
            ],
            fill: None,
            stroke: Some(stroke),
        },
        ChartPrimitive::Polygon {
            points: vec![p2(10.0, 10.0), p2(40.0, 10.0), p2(80.0, 10.0)],
            fill,
            stroke: None,
        },
    ];

    let amb_one = super::collect_ambiguous_keys(&spec_one);
    let amb_many = super::collect_ambiguous_keys(&spec_many);
    let ext_one = super::extract_chart_scene(
        NodeId::new(0),
        &spec_one,
        &scene_one,
        (0.0, 0.0),
        None,
        false,
        &amb_one,
    );

    for bad in bad_children {
        for n_vis in [1_usize, 2_usize] {
            let mut prims = Vec::new();
            if n_vis == 2 {
                prims.push(ChartPrimitive::tagged_one(
                    ChartTag::target(
                        ChartTarget::StackedSegment {
                            category_index: 0,
                            series_index: 0,
                        },
                        crate::charts::ChartPart::Shape,
                        None,
                    ),
                    good_child.clone(),
                ));
            }
            prims.push(ChartPrimitive::tagged_one(
                ChartTag::target(
                    ChartTarget::StackedSegment {
                        category_index: 0,
                        series_index: n_vis - 1,
                    },
                    crate::charts::ChartPart::Shape,
                    None,
                ),
                bad.clone(),
            ));
            let scene_many = make_scene(prims);
            let ext_many = super::extract_chart_scene(
                NodeId::new(1),
                &spec_many,
                &scene_many,
                (0.0, 0.0),
                None,
                false,
                &amb_many,
            );
            let plan = crate::compiler::emit::raster::morph_chart_split::plan_chart_split_merge(
                &spec_one,
                &spec_many,
                &ext_one,
                &ext_many,
                &IndexSet::new(),
                &IndexSet::new(),
            );
            assert!(
                plan.groups.is_empty()
                    && plan.claimed_a.is_empty()
                    && plan.claimed_b.is_empty()
                    && plan.tracked_parent_a.is_empty()
                    && plan.tracked_child_b.is_empty(),
                "open Path / Line / zero-area Polygon child must trigger all-or-nothing rejection with ZERO claims (n_vis={n_vis})"
            );
        }
    }
}

#[test]
fn polar_1to1_diametric_rotation_preserves_area_and_donut_hole() {
    let fonts = latin_fonts();
    let images = ImageAssets::new();
    let is_red = |px: [u8; 4]| px[0] > 180 && px[1] < 80 && px[2] < 80;

    let make_polar_node = |chart_type: &str, slices: Value| -> Value {
        let mut spec = json!({
            "type": chart_type,
            "slices": slices,
            "sliceLabels": "none",
            "legendLoc": "none"
        });
        if chart_type == "donut" {
            spec["innerRadiusRatio"] = json!(0.55);
        }
        json!({
            "type": "box",
            "width": 240.0,
            "height": 240.0,
            "child": {
                "type": "chart",
                "id": "pol",
                "spec": spec
            }
        })
    };

    // Matched 25% red slice rotates 180° diametrically: [0°, 90°] -> [180°, 270°].
    let slices_a = json!([
        { "label": "Red", "value": 25.0, "color": "#dc2626" },
        { "label": "Blue", "value": 25.0, "color": "#2563eb" },
        { "label": "Green", "value": 50.0, "color": "#16a34a" }
    ]);
    let slices_b = json!([
        { "label": "Green", "value": 50.0, "color": "#16a34a" },
        { "label": "Red", "value": 25.0, "color": "#dc2626" },
        { "label": "Blue", "value": 25.0, "color": "#2563eb" }
    ]);

    for chart_type in ["pie", "donut"] {
        let doc = two_page_doc(
            240.0,
            240.0,
            make_polar_node(chart_type, slices_a.clone()),
            make_polar_node(chart_type, slices_b.clone()),
        );
        let compiled = compile(&doc.to_string(), &fonts, &images).unwrap();
        let mut sess = compiled
            .raster_session(&RasterOptions {
                size: RasterSize::Scale { scale: 1.0 },
            })
            .unwrap();

        let rest_a = sess.render_frame(&page_id("p1"), None).unwrap();
        let rest_b = sess.render_frame(&page_id("p2"), None).unwrap();
        let rest_red = count_pixels_in_rect(&rest_a, 0, 0, 240, 240, is_red);
        assert!(
            rest_red > 500,
            "{chart_type}: expected substantial resting red slice area, got {rest_red}"
        );

        let morph = |progress: f32| TransitionSpec {
            kind: TransitionKind::Morph {
                exclude: Vec::new(),
                pairs: Vec::new(),
            },
            progress,
            from_state: None,
            to_state: None,
        };

        let f0 = sess
            .render_transition(&page_id("p1"), &page_id("p2"), &morph(0.0))
            .unwrap();
        let f1 = sess
            .render_transition(&page_id("p1"), &page_id("p2"), &morph(1.0))
            .unwrap();
        assert_eq!(
            f0.pixels(),
            rest_a.pixels(),
            "{chart_type}: p=0.0 must match resting page 1 bit-for-bit"
        );
        assert_eq!(
            f1.pixels(),
            rest_b.pixels(),
            "{chart_type}: p=1.0 must match resting page 2 bit-for-bit"
        );

        for p in [0.25_f32, 0.5, 0.75] {
            let f = sess
                .render_transition(&page_id("p1"), &page_id("p2"), &morph(p))
                .unwrap();
            assert_all_opaque(&f);
            let red_px = count_pixels_in_rect(&f, 0, 0, 240, 240, is_red);
            let rel_err = ((red_px as f64) - (rest_red as f64)).abs() / (rest_red as f64);
            assert!(
                rel_err <= 0.05,
                "{chart_type} at p={p}: red slice area {red_px} drifted {:.1}% from resting {rest_red} (must stay within 5%)",
                rel_err * 100.0
            );

            if chart_type == "donut" {
                // Donut center hole (20x20 box around center (120, 120)) must remain pure white.
                for y in 110..=130 {
                    for x in 110..=130 {
                        assert_eq!(
                            pixel_at(&f, x, y),
                            [255, 255, 255, 255],
                            "donut center hole leaked color at ({x},{y}) for p={p}"
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn polar_1to1_large_share_shift_12_oclock_stability_and_cross_family_transitions() {
    let fonts = latin_fonts();
    let images = ImageAssets::new();
    let is_red = |px: [u8; 4]| px[0] > 180 && px[1] < 80 && px[2] < 80;
    let is_blue = |px: [u8; 4]| px[2] > 180 && px[0] < 80 && px[1] < 130;
    let is_green = |px: [u8; 4]| px[1] > 130 && px[0] < 80 && px[2] < 100;
    let is_colored = |px: [u8; 4]| px != [255, 255, 255, 255];

    let morph = |progress: f32| TransitionSpec {
        kind: TransitionKind::Morph {
            exclude: Vec::new(),
            pairs: Vec::new(),
        },
        progress,
        from_state: None,
        to_state: None,
    };

    // 1. 3-slice pie and donut where slice 0 grows 5% -> 65%, pushing slice 1 by +216° (> 180°).
    //    At p=0.5: A=[0°, 126°], B=[126°, 198°], C=[198°, 360°] with zero radial overlap or gap.
    for chart_type in ["pie", "donut"] {
        let make_node = |a: f64, b: f64, c: f64| {
            let mut spec = json!({
                "type": chart_type,
                "slices": [
                    { "label": "A", "value": a, "color": "#dc2626" },
                    { "label": "B", "value": b, "color": "#2563eb" },
                    { "label": "C", "value": c, "color": "#16a34a" }
                ],
                "sliceLabels": "none",
                "legendLoc": "none"
            });
            if chart_type == "donut" {
                spec["innerRadiusRatio"] = json!(0.55);
            }
            json!({
                "type": "box",
                "width": 240.0,
                "height": 240.0,
                "child": { "type": "chart", "id": "pol", "spec": spec }
            })
        };

        let doc = two_page_doc(
            240.0,
            240.0,
            make_node(5.0, 20.0, 75.0),
            make_node(65.0, 20.0, 15.0),
        );
        let compiled = compile(&doc.to_string(), &fonts, &images).unwrap();
        let mut sess = compiled
            .raster_session(&RasterOptions {
                size: RasterSize::Scale { scale: 1.0 },
            })
            .unwrap();
        let rest_a = sess.render_frame(&page_id("p1"), None).unwrap();
        let mid = sess
            .render_transition(&page_id("p1"), &page_id("p2"), &morph(0.5))
            .unwrap();

        let rest_colored = count_pixels_in_rect(&rest_a, 0, 0, 240, 240, is_colored);
        let mid_colored = count_pixels_in_rect(&mid, 0, 0, 240, 240, is_colored);
        let area_rel_err =
            ((mid_colored as f64) - (rest_colored as f64)).abs() / (rest_colored as f64);
        assert!(
            area_rel_err <= 0.03,
            "{chart_type} >180° shift at p=0.5: colored area {mid_colored} vs resting {rest_colored} (gap/overlap error {:.1}%)",
            area_rel_err * 100.0
        );

        // Sample midpoints of A (63°), B (162°), C (279°) at r = 80pt from center (120, 120).
        let sample_cw = |deg: f64| -> [u8; 4] {
            let theta = deg.to_radians() - std::f64::consts::FRAC_PI_2;
            let x = (120.0 + 80.0 * theta.cos()).round() as u32;
            let y = (120.0 + 80.0 * theta.sin()).round() as u32;
            pixel_at(&mid, x, y)
        };
        assert!(
            is_red(sample_cw(63.0)),
            "{chart_type} A midpoint must be red"
        );
        assert!(
            is_blue(sample_cw(162.0)),
            "{chart_type} B midpoint (+216° shift) must be blue"
        );
        assert!(
            is_green(sample_cw(279.0)),
            "{chart_type} C midpoint must be green"
        );
    }

    // 2. 12-o'clock slice with sub-pixel center perturbation does NOT spin 360°.
    let make_perturbed = |left: f64| {
        json!({
            "type": "layer",
            "children": [{
                "inset": { "top": 0.0, "left": left, "right": 0.0, "bottom": 0.0 },
                "node": {
                    "type": "box",
                    "width": 200.0,
                    "height": 200.0,
                    "child": {
                        "type": "chart",
                        "id": "pol",
                        "spec": {
                            "type": "pie",
                            "slices": [
                                { "label": "Top", "value": 25.0, "color": "#dc2626" },
                                { "label": "Rest", "value": 75.0, "color": "#2563eb" }
                            ],
                            "sliceLabels": "none",
                            "legendLoc": "none"
                        }
                    }
                }
            }]
        })
    };
    let doc_pert = two_page_doc(220.0, 200.0, make_perturbed(10.0), make_perturbed(10.03));
    let compiled_pert = compile(&doc_pert.to_string(), &fonts, &images).unwrap();
    let mut sess_pert = compiled_pert
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.0 },
        })
        .unwrap();
    let pert_mid = sess_pert
        .render_transition(&page_id("p1"), &page_id("p2"), &morph(0.5))
        .unwrap();
    assert!(
        count_pixels_in_rect(&pert_mid, 115, 10, 210, 95, is_red) > 500,
        "12-o'clock slice must stay in NE quadrant"
    );
    assert_eq!(
        count_pixels_in_rect(&pert_mid, 10, 105, 105, 195, is_red),
        0,
        "12-o'clock slice must not spin into SW quadrant"
    );

    // 3. PieWedge <-> DonutWedge smoothly opens the donut hole while preserving exact endpoints.
    let pie_3 = json!({
        "type": "box",
        "width": 240.0,
        "height": 240.0,
        "child": {
            "type": "chart",
            "id": "pol",
            "spec": {
                "type": "pie",
                "slices": [
                    { "label": "A", "value": 30.0, "color": "#dc2626" },
                    { "label": "B", "value": 30.0, "color": "#2563eb" },
                    { "label": "C", "value": 40.0, "color": "#16a34a" }
                ],
                "sliceLabels": "none",
                "legendLoc": "none"
            }
        }
    });
    let donut_3 = json!({
        "type": "box",
        "width": 240.0,
        "height": 240.0,
        "child": {
            "type": "chart",
            "id": "pol",
            "spec": {
                "type": "donut",
                "innerRadiusRatio": 0.60,
                "slices": [
                    { "label": "A", "value": 30.0, "color": "#dc2626" },
                    { "label": "B", "value": 30.0, "color": "#2563eb" },
                    { "label": "C", "value": 40.0, "color": "#16a34a" }
                ],
                "sliceLabels": "none",
                "legendLoc": "none"
            }
        }
    });
    let doc_p2d = two_page_doc(240.0, 240.0, pie_3, donut_3);
    let compiled_p2d = compile(&doc_p2d.to_string(), &fonts, &images).unwrap();
    let mut sess_p2d = compiled_p2d
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.0 },
        })
        .unwrap();
    let rest_pie = sess_p2d.render_frame(&page_id("p1"), None).unwrap();
    let rest_donut = sess_p2d.render_frame(&page_id("p2"), None).unwrap();
    assert_eq!(
        sess_p2d
            .render_transition(&page_id("p1"), &page_id("p2"), &morph(0.0))
            .unwrap()
            .pixels(),
        rest_pie.pixels()
    );
    assert_eq!(
        sess_p2d
            .render_transition(&page_id("p1"), &page_id("p2"), &morph(1.0))
            .unwrap()
            .pixels(),
        rest_donut.pixels()
    );
    let mid_p2d = sess_p2d
        .render_transition(&page_id("p1"), &page_id("p2"), &morph(0.5))
        .unwrap();
    // At p=0.5, r_inner is ~0.30 * r_outer (~32pt) -> exact center (120, 120) is open white,
    // while mid-radius (r = 75pt along A at 54°) is solid red.
    assert_eq!(pixel_at(&mid_p2d, 120, 120), [255, 255, 255, 255]);
    let a_theta = 54.0_f64.to_radians() - std::f64::consts::FRAC_PI_2;
    assert!(is_red(pixel_at(
        &mid_p2d,
        (120.0 + 75.0 * a_theta.cos()).round() as u32,
        (120.0 + 75.0 * a_theta.sin()).round() as u32,
    )));

    // 4. HollowDonutRing (1-slice donut) <-> DonutWedge (matched slice A + entering slice B):
    //    opens cleanly from 360° -> 180° (270° at p=0.5) while keeping its center hole pure white.
    let donut_1 = json!({
        "type": "box",
        "width": 240.0,
        "height": 240.0,
        "child": {
            "type": "chart",
            "id": "pol",
            "spec": {
                "type": "donut",
                "innerRadiusRatio": 0.55,
                "slices": [{ "label": "A", "value": 100.0, "color": "#dc2626" }],
                "sliceLabels": "none",
                "legendLoc": "none"
            }
        }
    });
    let donut_2 = json!({
        "type": "box",
        "width": 240.0,
        "height": 240.0,
        "child": {
            "type": "chart",
            "id": "pol",
            "spec": {
                "type": "donut",
                "innerRadiusRatio": 0.55,
                "slices": [
                    { "label": "A", "value": 50.0, "color": "#dc2626" },
                    { "label": "B", "value": 50.0, "color": "#2563eb" }
                ],
                "sliceLabels": "none",
                "legendLoc": "none"
            }
        }
    });
    let doc_h2w = two_page_doc(240.0, 240.0, donut_1, donut_2);
    let compiled_h2w = compile(&doc_h2w.to_string(), &fonts, &images).unwrap();
    let mut sess_h2w = compiled_h2w
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.0 },
        })
        .unwrap();
    let rest_h1 = sess_h2w.render_frame(&page_id("p1"), None).unwrap();
    let rest_h2 = sess_h2w.render_frame(&page_id("p2"), None).unwrap();
    assert_eq!(
        sess_h2w
            .render_transition(&page_id("p1"), &page_id("p2"), &morph(0.0))
            .unwrap()
            .pixels(),
        rest_h1.pixels()
    );
    assert_eq!(
        sess_h2w
            .render_transition(&page_id("p1"), &page_id("p2"), &morph(1.0))
            .unwrap()
            .pixels(),
        rest_h2.pixels()
    );
    let mid_h2w = sess_h2w
        .render_transition(&page_id("p1"), &page_id("p2"), &morph(0.5))
        .unwrap();
    // Center hole remains pure white throughout.
    for y in 110..=130 {
        for x in 110..=130 {
            assert_eq!(
                pixel_at(&mid_h2w, x, y),
                [255, 255, 255, 255],
                "HollowDonutRing <-> DonutWedge leaked into center hole at ({x},{y})"
            );
        }
    }
    // Matched slice A sweeps [0°, 270°] at p=0.5:
    // - 45° and 135° are pure red (slice A alone).
    // - 225° blends entering 50% blue slice B over opaque red slice A -> purple (strong red + blue, low green).
    // - 315° has no slice A behind entering 50% blue slice B -> pale blue over white (high green/blue).
    for deg in [45.0_f64, 135.0] {
        let th = deg.to_radians() - std::f64::consts::FRAC_PI_2;
        let x = (120.0 + 80.0 * th.cos()).round() as u32;
        let y = (120.0 + 80.0 * th.sin()).round() as u32;
        assert!(
            is_red(pixel_at(&mid_h2w, x, y)),
            "expected matched HollowDonutRing->DonutWedge slice A red at {deg}° ({x},{y}), got {:?}",
            pixel_at(&mid_h2w, x, y)
        );
    }
    let sample_h2w = |deg: f64| {
        let th = deg.to_radians() - std::f64::consts::FRAC_PI_2;
        let x = (120.0 + 80.0 * th.cos()).round() as u32;
        let y = (120.0 + 80.0 * th.sin()).round() as u32;
        pixel_at(&mid_h2w, x, y)
    };
    let px_225 = sample_h2w(225.0);
    assert!(
        px_225[0] > 100 && px_225[2] > 100 && px_225[1] < 90,
        "expected matched A (red) beneath entering B (50% blue) at 225°, got {px_225:?}"
    );
    let px_315 = sample_h2w(315.0);
    assert!(
        px_315[2] > 200 && px_315[1] > 150,
        "expected opened gap past 270° at 315° (entering B over white, no red A), got {px_315:?}"
    );
}

#[test]
fn polar_1to1_tiny_2e8_donut_sliver_does_not_flash_full_ring() {
    let fonts = latin_fonts();
    let images = ImageAssets::new();
    let is_red = |px: [u8; 4]| px[0] > 180 && px[1] < 80 && px[2] < 80;

    let morph = |progress: f32| TransitionSpec {
        kind: TransitionKind::Morph {
            exclude: Vec::new(),
            pairs: Vec::new(),
        },
        progress,
        from_state: None,
        to_state: None,
    };

    for chart_type in ["donut", "pie"] {
        let mut spec = json!({
            "type": chart_type,
            "slices": [
                { "label": "Pre", "value": 0.695, "color": "#2563eb" },
                { "label": "Tiny", "value": 2e-8, "color": "#dc2626" },
                { "label": "Post", "value": 0.305, "color": "#16a34a" }
            ],
            "sliceLabels": "none",
            "legendLoc": "none"
        });
        if chart_type == "donut" {
            spec["innerRadiusRatio"] = json!(0.55);
        }
        let node = json!({
            "type": "box",
            "width": 240.0,
            "height": 240.0,
            "child": {
                "type": "chart",
                "id": "pol",
                "spec": spec
            }
        });

        let doc = two_page_doc(240.0, 240.0, node.clone(), node);
        let compiled = compile(&doc.to_string(), &fonts, &images).unwrap();
        assert!(!compiled.has_errors(), "{:?}", compiled.diagnostics());
        let mut sess = compiled
            .raster_session(&RasterOptions {
                size: RasterSize::Scale { scale: 1.0 },
            })
            .unwrap();

        let rest = sess.render_frame(&page_id("p1"), None).unwrap();
        let rest_red = count_pixels_in_rect(&rest, 0, 0, 240, 240, is_red);
        assert_eq!(
            rest_red, 0,
            "{chart_type}: resting 2e-8 tiny sliver should render 0 red pixels"
        );

        for p in [0.0_f32, 0.25, 0.50, 0.75, 1.0] {
            let f = sess
                .render_transition(&page_id("p1"), &page_id("p2"), &morph(p))
                .unwrap();
            assert_all_opaque(&f);
            let red_px = count_pixels_in_rect(&f, 0, 0, 240, 240, is_red);
            assert_eq!(
                red_px, 0,
                "{chart_type} at p={p}: tiny 2e-8 sliver flashed {red_px} red pixels (wrapped full ring!)"
            );
            let mad = mean_abs_diff(&f, &rest);
            assert!(
                mad < 0.2,
                "{chart_type} at p={p}: identical-page morph drifted from resting frame (mean_abs_diff={mad:.4})"
            );
        }
    }
}
