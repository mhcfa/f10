//! Integration tests for animated `FrameState` overrides, chart-only `WipeReveal`,
//! progressive stroke reveal, table vertical-rule Y-band clipping, `SpotlightSpec` washes,
//! single-pass vector `CameraSpec`, and cross-page `render_transition`.

use std::num::NonZeroU32;

#[cfg(feature = "raster")]
use serde_json::Value;
use serde_json::json;

use super::{base_themes, default_latin_fonts};
use crate::compile;
#[cfg(not(feature = "raster"))]
use crate::compiler::emit::RasterOptions;
#[cfg(feature = "raster")]
use crate::compiler::emit::frame::{
    CameraRect, CameraSpec, EmphasisBox, EmphasisBoxRegion, EmphasisFillBlend, EmphasisStyle,
    FrameState, FrameTarget, SlideDirection, SpotlightCutout, SpotlightSpec, StrokeReveal,
    TableSection, TargetOverride, Transform2D, TransformAnchor, TransitionKind, TransitionSpec,
    WipeBounds, WipeReveal,
};
#[cfg(all(feature = "raster", feature = "svg"))]
use crate::compiler::emit::frame::{SvgDrawFillMode, SvgDrawOrder};
#[cfg(feature = "raster")]
use crate::compiler::emit::{RasterFrame, RasterOptions, RasterSize};
use crate::compiler::inspect::PageSelector;
use crate::error::ErrorCode;
use crate::images::ImageAssets;
#[cfg(feature = "raster")]
use crate::{ChartPart, ChartRole, ChartTarget};

#[cfg(feature = "raster")]
use crate::test_support::image_fixtures::{JpegColorMode, TiffByteOrder, make_asymmetric_jpeg};

fn p1() -> PageSelector {
    PageSelector::Number(NonZeroU32::new(1).unwrap())
}

#[cfg(feature = "raster")]
fn p2() -> PageSelector {
    PageSelector::Number(NonZeroU32::new(2).unwrap())
}

#[cfg(feature = "raster")]
fn ov(target: FrameTarget) -> TargetOverride {
    TargetOverride {
        target,
        opacity: None,
        transform: None,
        wipe: None,
        stroke_reveal: None,
    }
}

#[cfg(feature = "raster")]
const fn stroke_rev(progress: f32) -> StrokeReveal {
    StrokeReveal {
        progress,
        fill_mode: None,
        order: None,
    }
}

#[cfg(feature = "raster")]
fn px(frame: &RasterFrame, x: u32, y: u32) -> [u8; 4] {
    let off = ((y * frame.width() + x) * 4) as usize;
    let d = frame.pixels();
    [d[off], d[off + 1], d[off + 2], d[off + 3]]
}

#[cfg(feature = "raster")]
fn assert_all_opaque(frame: &RasterFrame) {
    assert_eq!(
        frame.pixels().len(),
        (frame.width() as usize) * (frame.height() as usize) * 4
    );
    assert!(
        frame
            .pixels()
            .as_chunks::<4>()
            .0
            .iter()
            .all(|p| p[3] == 255),
        "every rendered pixel must have alpha == 255"
    );
}

#[cfg(feature = "raster")]
fn count_color_in_rect(
    frame: &RasterFrame,
    x0: u32,
    y0: u32,
    x1: u32,
    y1: u32,
    pred: impl Fn([u8; 4]) -> bool,
) -> usize {
    let mut count = 0_usize;
    for y in y0.min(frame.height())..y1.min(frame.height()) {
        for x in x0.min(frame.width())..x1.min(frame.width()) {
            if pred(px(frame, x, y)) {
                count += 1;
            }
        }
    }
    count
}

#[cfg(feature = "raster")]
fn rect_pixels_equal(a: &RasterFrame, b: &RasterFrame, x0: u32, y0: u32, x1: u32, y1: u32) -> bool {
    for y in y0.min(a.height())..y1.min(a.height()) {
        for x in x0.min(a.width())..x1.min(a.width()) {
            if px(a, x, y) != px(b, x, y) {
                return false;
            }
        }
    }
    true
}

#[cfg(feature = "raster")]
fn chart_themes() -> Value {
    let mut themes = base_themes();
    themes["light"]["textStyles"]["body"]["linkColor"] = json!("accent");
    themes["light"]["textStyles"]["body"]["linkUnderline"] = json!(true);
    themes["light"]["chart"] = json!({
        "fontRole": "sans",
        "series": ["accent", "#10b981", "#f59e0b", "#8b5cf6"],
        "actualColor": "accent",
        "forecastColor": "#93c5fd",
        "positiveColor": "#16a34a",
        "negativeColor": "#dc2626",
        "mutedBarColor": "#94a3b8",
        "axisColor": "#64748b",
        "gridColor": "#cbd5e1",
        "labelColor": "ink",
        "mutedLabelColor": "muted",
        "forecastZoneFill": "#f1f5f9b4",
        "legendCardFill": "#ffffffeb",
        "legendCardBorder": "border",
        "calloutFill": "bg",
        "referenceLineColor": "#dc2626",
        "markerHaloColor": "bg",
        "compactThresholds": { "narrowWidth": 200.0, "shortHeight": 120.0 },
        "minPlotSize": { "width": 60.0, "height": 40.0 },
        "typography": {
            "regular": { "tickSize": 8.0, "axisLabelSize": 8.5, "valueSize": 8.0, "legendSize": 8.0 },
            "compact": { "tickSize": 7.0, "axisLabelSize": 7.5, "valueSize": 7.0, "legendSize": 7.0 }
        }
    });
    themes["light"]["tableStyles"]["grid"] = json!({
        "cellPadding": { "top": 4.0, "right": 6.0, "bottom": 4.0, "left": 6.0 },
        "headerPadding": { "top": 4.0, "right": 6.0, "bottom": 4.0, "left": 6.0 },
        "valign": "center",
        "textStyle": "body",
        "headerTextStyle": "body",
        "sectionTextStyle": "body",
        "subtotalTextStyle": "body",
        "totalTextStyle": "body",
        "headerFill": { "type": "solid", "color": "#dbeafe" },
        "subtotalFill": { "type": "solid", "color": "#f1f5f9" },
        "totalFill": { "type": "solid", "color": "#e2e8f0" },
        "topRule": { "type": "solid", "weight": 2.0, "color": "#111827" },
        "headerBottom": { "type": "solid", "weight": 2.0, "color": "#1d4ed8" },
        "rowRule": { "type": "solid", "weight": 1.0, "color": "#64748b" },
        "totalTop": { "type": "solid", "weight": 2.0, "color": "#dc2626" },
        "bottomRule": { "type": "solid", "weight": 2.0, "color": "#111827" },
        "colRule": { "type": "solid", "weight": 2.0, "color": "#16a34a" }
    });
    themes["light"]["tableStyles"]["dashedGrid"] = json!({
        "cellPadding": { "top": 4.0, "right": 6.0, "bottom": 4.0, "left": 6.0 },
        "headerPadding": { "top": 4.0, "right": 6.0, "bottom": 4.0, "left": 6.0 },
        "valign": "center",
        "textStyle": "body",
        "headerTextStyle": "body",
        "sectionTextStyle": "body",
        "subtotalTextStyle": "body",
        "totalTextStyle": "body",
        "headerFill": { "type": "solid", "color": "#dbeafe" },
        "topRule": { "type": "solid", "weight": 1.5, "color": "#111827" },
        "headerBottom": { "type": "solid", "weight": 1.5, "color": "#111827" },
        "rowRule": { "type": "solid", "weight": 1.0, "color": "#cbd5e1" },
        "bottomRule": { "type": "solid", "weight": 1.5, "color": "#111827" },
        "colRule": { "type": "dashed", "weight": 2.0, "color": "#16a34a" }
    });
    themes
}

// ============================================================================
// Scenario 1: Resting-state pixel identity (`p = 1.0` == Increment 2 static)
// ============================================================================

#[cfg(feature = "raster")]
#[test]
fn inc3_scenario_1_resting_state_pixel_identity_across_all_primitives() {
    let fonts = default_latin_fonts();
    let mut images = ImageAssets::new();
    let jpeg = make_asymmetric_jpeg(JpegColorMode::Rgb, TiffByteOrder::Big, 6);
    images.insert("photo", jpeg);
    #[cfg(feature = "svg")]
    let svg_key = {
        let svg = br##"<svg xmlns="http://www.w3.org/2000/svg" width="40" height="40" viewBox="0 0 40 40">
            <rect x="0" y="0" width="40" height="40" fill="#2563eb"/>
            <circle cx="20" cy="20" r="12" fill="#f59e0b"/>
        </svg>"##;
        images.insert("badge", svg.as_slice());
        "badge"
    };
    #[cfg(not(feature = "svg"))]
    let svg_key = "photo";

    let hero_box = json!({
        "type": "box",
        "id": "hero-box",
        "width": 120.0,
        "height": 42.0,
        "radius": 6.0,
        "opacity": 0.85,
        "fill": {
            "type": "linearGradient",
            "start": { "x": 0.0, "y": 0.0 },
            "end": { "x": 1.0, "y": 0.0 },
            "stops": [
                { "offset": 0.0, "color": "#2563eb" },
                { "offset": 1.0, "color": "#16a34a" }
            ]
        },
        "stroke": {
            "top": { "weight": 1.5, "color": "#111827" },
            "right": { "weight": 1.5, "color": "#111827" },
            "bottom": { "weight": 1.5, "color": "#111827" },
            "left": { "weight": 1.5, "color": "#111827" }
        },
        "padding": { "top": 6.0, "right": 8.0, "bottom": 6.0, "left": 8.0 },
        "child": {
            "type": "text",
            "id": "hero-text",
            "textStyle": "body",
            "runs": [
                { "type": "text", "text": "Hello " },
                {
                    "type": "link",
                    "href": "https://example.com",
                    "runs": [{ "type": "text", "text": "link" }]
                }
            ]
        }
    });

    let top_row = json!({
        "type": "row",
        "gap": 10.0,
        "children": [
            { "node": hero_box },
            {
                "node": {
                    "type": "list",
                    "id": "bullets",
                    "textStyle": "body",
                    "marker": { "type": "disc", "size": 4.0 },
                    "indent": 14.0,
                    "subIndent": 14.0,
                    "items": [
                        { "runs": [{ "type": "text", "text": "Item A" }] },
                        { "runs": [{ "type": "text", "text": "Item B" }] }
                    ]
                }
            },
            {
                "node": {
                    "type": "box",
                    "width": 44.0,
                    "height": 42.0,
                    "child": { "type": "image", "id": "raster-img", "key": "photo", "fit": "cover" }
                }
            },
            {
                "node": {
                    "type": "box",
                    "width": 42.0,
                    "height": 42.0,
                    "child": { "type": "image", "id": "vec-img", "key": svg_key, "fit": "contain" }
                }
            }
        ]
    });

    let tbl_node = json!({
        "type": "table",
        "id": "tbl",
        "tableStyle": "grid",
        "columns": [
            { "width": { "type": "fr", "weight": 1.0 } },
            { "width": { "type": "fr", "weight": 1.0 } }
        ],
        "headers": [{
            "cells": [
                { "runs": [{ "type": "text", "text": "K" }] },
                { "runs": [{ "type": "text", "text": "V" }] }
            ]
        }],
        "rows": [
            {
                "kind": "data",
                "cells": [
                    { "runs": [{ "type": "text", "text": "A" }] },
                    { "runs": [{ "type": "text", "text": "10" }] }
                ]
            },
            {
                "kind": "total",
                "cells": [
                    { "runs": [{ "type": "text", "text": "Tot" }] },
                    { "runs": [{ "type": "text", "text": "10" }] }
                ]
            }
        ]
    });

    let bar_chart_node = json!({
        "type": "box",
        "width": 180.0,
        "height": 140.0,
        "child": {
            "type": "chart",
            "id": "bar-chart",
            "spec": {
                "type": "timelineBars",
                "categories": ["Q1", "Q2", "Q3"],
                "values": [20.0, 45.0, 30.0],
                "marks": [{
                    "type": "referenceLine",
                    "value": 25.0,
                    "label": "Target",
                    "lineStyle": "dashed"
                }]
            }
        }
    });

    let diag_node = json!({
        "type": "diagram",
        "id": "diag",
        "child": {
            "type": "stack",
            "gap": 24.0,
            "children": [
                {
                    "node": {
                        "type": "box",
                        "anchor": "top",
                        "width": 60.0,
                        "height": 22.0,
                        "fill": { "type": "solid", "color": "#dbeafe" }
                    }
                },
                {
                    "node": {
                        "type": "row",
                        "gap": 12.0,
                        "children": [
                            { "node": { "type": "box", "anchor": "b1", "width": 44.0, "height": 22.0, "fill": { "type": "solid", "color": "#e2e8f0" } } },
                            { "node": { "type": "box", "anchor": "b2", "width": 44.0, "height": 22.0, "fill": { "type": "solid", "color": "#e2e8f0" } } }
                        ]
                    }
                }
            ]
        },
        "connectors": [
            {
                "type": "edge",
                "from": { "anchor": "top", "side": "left" },
                "to": { "anchor": "b1", "side": "left" },
                "stroke": { "weight": 1.5, "color": "#111827" },
                "endArrow": "triangle"
            },
            {
                "type": "bus",
                "from": { "anchor": "top", "side": "bottom" },
                "branches": [
                    { "to": { "anchor": "b1", "side": "top" } },
                    { "to": { "anchor": "b2", "side": "top" } }
                ],
                "stroke": { "weight": 1.5, "color": "#2563eb" },
                "endArrow": "triangle"
            }
        ]
    });

    let spec = json!({
        "defaultPageSize": { "width": 560.0, "height": 340.0 },
        "themes": chart_themes(),
        "defaultTheme": "light",
        "pages": [{
            "type": "page",
            "id": "p1",
            "root": {
                "type": "box",
                "padding": { "top": 12.0, "right": 12.0, "bottom": 12.0, "left": 12.0 },
                "child": {
                    "type": "stack",
                    "gap": 8.0,
                    "children": [
                        { "node": top_row },
                        {
                            "node": {
                                "type": "rule",
                                "id": "divider",
                                "direction": "horizontal",
                                "weight": 2.0,
                                "color": "#111827",
                                "style": "dashed",
                                "endArrow": "triangle"
                            }
                        },
                        {
                            "node": {
                                "type": "row",
                                "gap": 10.0,
                                "children": [
                                    { "node": { "type": "box", "width": 170.0, "child": tbl_node } },
                                    { "node": bar_chart_node },
                                    { "node": { "type": "box", "width": 160.0, "child": diag_node } }
                                ]
                            }
                        }
                    ]
                }
            }
        }]
    });

    let compiled = compile(&spec.to_string(), &fonts, &images).unwrap();
    assert!(
        compiled.diagnostics().is_empty(),
        "unexpected diagnostics: {:?}",
        compiled.diagnostics()
    );
    let mut session = compiled
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.0 },
        })
        .unwrap();

    let resting_frame = session.render_frame(&p1(), None).unwrap();
    let resting_png = session.render_png(&p1(), None).unwrap();
    assert_all_opaque(&resting_frame);

    let default_state = FrameState::default();
    let default_frame = session.render_frame(&p1(), Some(&default_state)).unwrap();
    let default_png = session.render_png(&p1(), Some(&default_state)).unwrap();
    assert_eq!(default_frame, resting_frame);
    assert_eq!(default_png, resting_png);

    let explicit_identity = FrameState {
        overrides: vec![
            TargetOverride {
                opacity: Some(1.0),
                transform: Some(Transform2D::default()),
                ..ov(FrameTarget::Node {
                    id: "hero-box".to_owned(),
                })
            },
            TargetOverride {
                opacity: Some(1.0),
                transform: Some(Transform2D::default()),
                ..ov(FrameTarget::Node {
                    id: "hero-text".to_owned(),
                })
            },
            TargetOverride {
                opacity: Some(1.0),
                transform: Some(Transform2D::default()),
                ..ov(FrameTarget::ListItem {
                    id: "bullets".to_owned(),
                    index: 0,
                })
            },
            TargetOverride {
                opacity: Some(1.0),
                ..ov(FrameTarget::Node {
                    id: "raster-img".to_owned(),
                })
            },
            TargetOverride {
                opacity: Some(1.0),
                ..ov(FrameTarget::Node {
                    id: "vec-img".to_owned(),
                })
            },
            TargetOverride {
                opacity: Some(1.0),
                stroke_reveal: Some(stroke_rev(1.0)),
                ..ov(FrameTarget::Node {
                    id: "divider".to_owned(),
                })
            },
            TargetOverride {
                opacity: Some(1.0),
                transform: Some(Transform2D::default()),
                ..ov(FrameTarget::TableBodyRow {
                    id: "tbl".to_owned(),
                    index: 0,
                })
            },
            TargetOverride {
                opacity: Some(1.0),
                transform: Some(Transform2D::default()),
                wipe: Some(WipeReveal {
                    progress: 1.0,
                    bounds: WipeBounds::Target,
                }),
                ..ov(FrameTarget::ChartRole {
                    id: "bar-chart".to_owned(),
                    role: ChartRole::Data,
                })
            },
            TargetOverride {
                opacity: Some(1.0),
                wipe: Some(WipeReveal {
                    progress: 1.0,
                    bounds: WipeBounds::PlotBox,
                }),
                stroke_reveal: Some(stroke_rev(1.0)),
                ..ov(FrameTarget::Chart {
                    id: "bar-chart".to_owned(),
                    target: ChartTarget::Mark { mark_index: 0 },
                    part: None,
                })
            },
            TargetOverride {
                opacity: Some(1.0),
                stroke_reveal: Some(stroke_rev(1.0)),
                ..ov(FrameTarget::DiagramConnector {
                    id: "diag".to_owned(),
                    index: 0,
                })
            },
            TargetOverride {
                opacity: Some(1.0),
                stroke_reveal: Some(stroke_rev(1.0)),
                ..ov(FrameTarget::DiagramConnector {
                    id: "diag".to_owned(),
                    index: 1,
                })
            },
        ],
        emphasis_boxes: Vec::new(),
        spotlight: None,
        camera: None,
    };

    let identity_frame = session
        .render_frame(&p1(), Some(&explicit_identity))
        .unwrap();
    let identity_png = session.render_png(&p1(), Some(&explicit_identity)).unwrap();
    assert_eq!(identity_frame, resting_frame);
    assert_eq!(identity_png, resting_png);
}

// ============================================================================
// Scenario 2: Isolated tight-bbox opacity & chart highlight (`Chrome` crisp)
// ============================================================================

#[cfg(feature = "raster")]
#[test]
fn inc3_scenario_2_isolated_opacity_and_chart_highlight_preserves_chrome_and_text_cursor() {
    let fonts = default_latin_fonts();
    let images = ImageAssets::new();

    let spec = json!({
        "defaultPageSize": { "width": 600.0, "height": 420.0 },
        "themes": chart_themes(),
        "defaultTheme": "light",
        "pages": [{
            "type": "page",
            "id": "charts",
            "root": {
                "type": "grid",
                "columns": [
                    { "type": "fr", "weight": 1.0 },
                    { "type": "fr", "weight": 1.0 }
                ],
                "rows": [
                    { "type": "fr", "weight": 1.0 },
                    { "type": "fr", "weight": 1.0 }
                ],
                "colGap": 10.0,
                "rowGap": 10.0,
                "children": [
                    {
                        "node": {
                            "type": "chart",
                            "id": "tl",
                            "spec": {
                                "type": "timelineBars",
                                "categories": ["Q1", "Q2", "Q3"],
                                "values": [40.0, 80.0, 60.0],
                                "showValues": true,
                                "axisLabel": "Rev"
                            }
                        }
                    },
                    {
                        "node": {
                            "type": "chart",
                            "id": "gb",
                            "spec": {
                                "type": "groupedBars",
                                "categories": ["A", "B"],
                                "series": [
                                    { "name": "Alpha", "values": [50.0, 70.0] },
                                    { "name": "Beta", "values": [40.0, 60.0] }
                                ],
                                "legendLoc": "top"
                            }
                        }
                    },
                    {
                        "node": {
                            "type": "chart",
                            "id": "st",
                            "spec": {
                                "type": "stackedTimelineBars",
                                "categories": ["Y1", "Y2"],
                                "series": [
                                    { "name": "S1", "values": [30.0, 50.0] },
                                    { "name": "S2", "values": [25.0, 35.0] }
                                ],
                                "legendLoc": "top"
                            }
                        }
                    },
                    {
                        "node": {
                            "type": "chart",
                            "id": "sk",
                            "spec": {
                                "type": "sankey",
                                "stages": [
                                    { "label": "In", "nodes": [{ "id": "in1", "label": "In1" }] },
                                    { "label": "Mid", "nodes": [{ "id": "m1", "label": "M1" }, { "id": "m2", "label": "M2" }] },
                                    { "label": "Out", "nodes": [{ "id": "o1", "label": "O1" }] }
                                ],
                                "links": [
                                    { "source": "in1", "target": "m1", "value": 60.0 },
                                    { "source": "in1", "target": "m2", "value": 40.0 },
                                    { "source": "m1", "target": "o1", "value": 60.0 },
                                    { "source": "m2", "target": "o1", "value": 40.0 }
                                ]
                            }
                        }
                    }
                ]
            }
        }]
    });

    let compiled = compile(&spec.to_string(), &fonts, &images).unwrap();
    let mut session = compiled
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.0 },
        })
        .unwrap();

    let resting = session.render_frame(&p1(), None).unwrap();

    let highlight_state = FrameState {
        overrides: vec![
            TargetOverride {
                opacity: Some(0.25),
                ..ov(FrameTarget::ChartRole {
                    id: "tl".to_owned(),
                    role: ChartRole::Data,
                })
            },
            TargetOverride {
                opacity: Some(1.0),
                ..ov(FrameTarget::Chart {
                    id: "tl".to_owned(),
                    target: ChartTarget::Bar { category_index: 1 },
                    part: None,
                })
            },
            TargetOverride {
                opacity: Some(0.25),
                ..ov(FrameTarget::ChartRole {
                    id: "gb".to_owned(),
                    role: ChartRole::Data,
                })
            },
            TargetOverride {
                opacity: Some(1.0),
                ..ov(FrameTarget::Chart {
                    id: "gb".to_owned(),
                    target: ChartTarget::Series { series_index: 0 },
                    part: None,
                })
            },
            TargetOverride {
                opacity: Some(0.25),
                ..ov(FrameTarget::ChartRole {
                    id: "st".to_owned(),
                    role: ChartRole::Data,
                })
            },
            TargetOverride {
                opacity: Some(1.0),
                ..ov(FrameTarget::Chart {
                    id: "st".to_owned(),
                    target: ChartTarget::Series { series_index: 0 },
                    part: None,
                })
            },
            TargetOverride {
                opacity: Some(0.25),
                ..ov(FrameTarget::ChartRole {
                    id: "sk".to_owned(),
                    role: ChartRole::Data,
                })
            },
            TargetOverride {
                opacity: Some(1.0),
                ..ov(FrameTarget::Chart {
                    id: "sk".to_owned(),
                    target: ChartTarget::SankeyStage { stage_index: 1 },
                    part: None,
                })
            },
        ],
        ..Default::default()
    };

    let highlighted = session.render_frame(&p1(), Some(&highlight_state)).unwrap();
    assert_all_opaque(&highlighted);

    // 1. Left Y-axis label & ticks (`ChartRole::Chrome`, strictly left of `tl`'s plot_box) match resting bit-for-bit!
    assert!(
        rect_pixels_equal(&resting, &highlighted, 0, 0, 34, 205),
        "ChartRole::Chrome left axis/ticks must remain untouched when dimming ChartRole::Data"
    );
    // 2. Bottom X-axis category ticks (`y=185..205`) match resting bit-for-bit!
    assert!(
        rect_pixels_equal(&resting, &highlighted, 0, 185, 295, 205),
        "ChartRole::Chrome category ticks must remain untouched"
    );
    // 3. Highlighted Bar 1 matches resting saturation while dimmed Bar 0 has zero full-saturation blue.
    let is_full_accent = |p: [u8; 4]| p[0] < 80 && p[1] < 130 && p[2] > 200;
    let bar0_rest = count_color_in_rect(&resting, 55, 60, 125, 175, is_full_accent);
    let bar0_hi = count_color_in_rect(&highlighted, 55, 60, 125, 175, is_full_accent);
    let bar1_rest = count_color_in_rect(&resting, 130, 40, 210, 175, is_full_accent);
    let bar1_hi = count_color_in_rect(&highlighted, 130, 40, 210, 175, is_full_accent);
    assert!(bar0_rest > 200, "bar 0 resting blue count: {bar0_rest}");
    assert_eq!(
        bar0_hi, 0,
        "dimmed bar 0 at 0.25 must have zero full-saturation blue pixels"
    );
    assert!(bar1_rest > 400, "bar 1 resting blue count: {bar1_rest}");
    assert_eq!(
        bar1_hi, bar1_rest,
        "highlighted bar 1 must match resting full-saturation pixel count"
    );

    // 4. `gb` top legend (`ChartRole::Chrome`) matches resting bit-for-bit!
    assert!(
        rect_pixels_equal(&resting, &highlighted, 305, 0, 600, 28),
        "groupedBars top legend Chrome must remain untouched"
    );
    // 5. `sk` sankey highlight dims stage 0/2 while preserving stage 1.
    assert!(
        !rect_pixels_equal(&resting, &highlighted, 305, 215, 600, 420),
        "sankey highlight should dim non-stage-1 nodes/links"
    );

    // 6. Hiding Bar 0 (`opacity: 0.0`) completely hides Bar 0 while preserving Bar 1 & Bar 2 value labels!
    let hide_bar0 = FrameState {
        overrides: vec![TargetOverride {
            opacity: Some(0.0),
            ..ov(FrameTarget::Chart {
                id: "tl".to_owned(),
                target: ChartTarget::Bar { category_index: 0 },
                part: None,
            })
        }],
        ..Default::default()
    };
    let hidden_frame = session.render_frame(&p1(), Some(&hide_bar0)).unwrap();
    assert_eq!(
        count_color_in_rect(&hidden_frame, 55, 60, 125, 175, is_full_accent),
        0,
        "opacity 0.0 must completely hide Bar 0"
    );
    assert!(
        rect_pixels_equal(&resting, &hidden_frame, 130, 15, 290, 180),
        "hiding Bar 0 must keep Bar 1 and Bar 2 bars and value labels bit-for-bit identical"
    );
}

// ============================================================================
// Scenario 3: Affine transforms, baseline bar growth & unsnapped text + cache
// ============================================================================

#[cfg(feature = "raster")]
#[test]
fn inc3_scenario_3_affine_transforms_baseline_bar_growth_and_unsnapped_text_cache_stability() {
    let fonts = default_latin_fonts();
    let images = ImageAssets::new();

    let vbars_box = json!({
        "type": "box",
        "width": 168.0,
        "height": 150.0,
        "child": {
            "type": "chart",
            "id": "vbars",
            "spec": {
                "type": "timelineBars",
                "categories": ["Pos", "Neg"],
                "values": [60.0, -40.0],
                "showValues": true
            }
        }
    });
    let hbars_box = json!({
        "type": "box",
        "width": 168.0,
        "height": 150.0,
        "child": {
            "type": "chart",
            "id": "hbars",
            "spec": {
                "type": "horizontalBars",
                "categories": ["A", "B"],
                "values": [50.0, -30.0]
            }
        }
    });
    let bridge_box = json!({
        "type": "box",
        "width": 168.0,
        "height": 150.0,
        "child": {
            "type": "chart",
            "id": "bridge",
            "spec": {
                "type": "varianceBridge",
                "steps": [
                    { "label": "Base", "kind": "total", "value": 100.0 },
                    { "label": "Up", "kind": "delta", "value": 30.0 },
                    { "label": "End", "kind": "total", "value": 130.0 }
                ]
            }
        }
    });

    let spec = json!({
        "defaultPageSize": { "width": 520.0, "height": 340.0 },
        "themes": chart_themes(),
        "defaultTheme": "light",
        "pages": [{
            "type": "page",
            "id": "p1",
            "root": {
                "type": "stack",
                "gap": 8.0,
                "children": [
                    {
                        "node": {
                            "type": "row",
                            "gap": 8.0,
                            "children": [
                                { "node": vbars_box },
                                { "node": hbars_box },
                                { "node": bridge_box }
                            ]
                        }
                    },
                    {
                        "node": {
                            "type": "row",
                            "gap": 24.0,
                            "children": [
                                {
                                    "node": {
                                        "type": "box",
                                        "padding": { "top": 20.0, "right": 20.0, "bottom": 20.0, "left": 20.0 },
                                        "child": {
                                            "type": "box",
                                            "id": "rot-card",
                                            "width": 100.0,
                                            "height": 40.0,
                                            "fill": { "type": "solid", "color": "#2563eb" }
                                        }
                                    }
                                },
                                {
                                    "node": {
                                        "type": "box",
                                        "padding": { "top": 20.0, "right": 10.0, "bottom": 20.0, "left": 10.0 },
                                        "child": {
                                            "type": "text",
                                            "id": "motion-text",
                                            "textStyle": "body",
                                            "runs": [{ "type": "text", "text": "Smooth Vertical Motion 123" }]
                                        }
                                    }
                                }
                            ]
                        }
                    }
                ]
            }
        }]
    });

    let compiled = compile(&spec.to_string(), &fonts, &images).unwrap();
    let mut session = compiled
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.0 },
        })
        .unwrap();

    let resting = session.render_frame(&p1(), None).unwrap();
    let stats_resting = session.cache_stats();

    let is_bar_blue = |p: [u8; 4]| p[0] < 90 && p[1] < 140 && p[2] > 190;
    let y_extent_in_x = |frame: &RasterFrame, x0: u32, x1: u32| -> (u32, u32) {
        let mut min_y = u32::MAX;
        let mut max_y = 0_u32;
        for y in 0..150 {
            for x in x0..x1 {
                if is_bar_blue(px(frame, x, y)) {
                    min_y = min_y.min(y);
                    max_y = max_y.max(y);
                }
            }
        }
        (min_y, max_y)
    };
    let x_extent_in_y = |frame: &RasterFrame, y0: u32, y1: u32| -> (u32, u32) {
        let mut min_x = u32::MAX;
        let mut max_x = 0_u32;
        for y in y0..y1 {
            for x in 176..344 {
                if is_bar_blue(px(frame, x, y)) {
                    min_x = min_x.min(x);
                    max_x = max_x.max(x);
                }
            }
        }
        (min_x, max_x)
    };

    let (pos_rest_top, pos_rest_bot) = y_extent_in_x(&resting, 40, 100);
    let (neg_rest_top, neg_rest_bot) = y_extent_in_x(&resting, 102, 165);
    assert!(pos_rest_bot > pos_rest_top + 15);
    assert!(neg_rest_bot > neg_rest_top + 10);
    assert!(pos_rest_bot.abs_diff(neg_rest_top) <= 3);

    let (hpos_rest_l, hpos_rest_r) = x_extent_in_y(&resting, 10, 72);
    assert!(hpos_rest_r > hpos_rest_l + 15);

    let anim_state = FrameState {
        overrides: vec![
            TargetOverride {
                transform: Some(Transform2D {
                    scale_y: 0.5,
                    anchor: TransformAnchor::Baseline {},
                    ..Default::default()
                }),
                ..ov(FrameTarget::Chart {
                    id: "vbars".to_owned(),
                    target: ChartTarget::Bar { category_index: 0 },
                    part: Some(ChartPart::Shape),
                })
            },
            TargetOverride {
                opacity: Some(0.5),
                ..ov(FrameTarget::Chart {
                    id: "vbars".to_owned(),
                    target: ChartTarget::Bar { category_index: 0 },
                    part: Some(ChartPart::Label),
                })
            },
            TargetOverride {
                transform: Some(Transform2D {
                    scale_y: 0.5,
                    anchor: TransformAnchor::Baseline {},
                    ..Default::default()
                }),
                ..ov(FrameTarget::Chart {
                    id: "vbars".to_owned(),
                    target: ChartTarget::Bar { category_index: 1 },
                    part: Some(ChartPart::Shape),
                })
            },
            TargetOverride {
                transform: Some(Transform2D {
                    scale_x: 0.5,
                    anchor: TransformAnchor::Baseline {},
                    ..Default::default()
                }),
                ..ov(FrameTarget::Chart {
                    id: "hbars".to_owned(),
                    target: ChartTarget::Bar { category_index: 0 },
                    part: Some(ChartPart::Shape),
                })
            },
            TargetOverride {
                transform: Some(Transform2D {
                    scale_y: 0.5,
                    anchor: TransformAnchor::Baseline {},
                    ..Default::default()
                }),
                ..ov(FrameTarget::Chart {
                    id: "bridge".to_owned(),
                    target: ChartTarget::BridgeStep { step_index: 0 },
                    part: Some(ChartPart::Shape),
                })
            },
            TargetOverride {
                transform: Some(Transform2D {
                    scale_x: 1.08,
                    scale_y: 1.08,
                    anchor: TransformAnchor::Center {},
                    ..Default::default()
                }),
                ..ov(FrameTarget::Node {
                    id: "rot-card".to_owned(),
                })
            },
        ],
        ..Default::default()
    };

    let anim_frame = session.render_frame(&p1(), Some(&anim_state)).unwrap();
    assert_all_opaque(&anim_frame);

    let (pos_anim_top, pos_anim_bot) = y_extent_in_x(&anim_frame, 40, 100);
    let (neg_anim_top, neg_anim_bot) = y_extent_in_x(&anim_frame, 102, 165);

    assert!(
        pos_anim_bot.abs_diff(pos_rest_bot) <= 1,
        "positive bar bottom must stay anchored at baseline: rest={pos_rest_bot} anim={pos_anim_bot}"
    );
    assert!(
        pos_anim_top > pos_rest_top + 10,
        "positive bar top must shrink downward toward baseline: rest={pos_rest_top} anim={pos_anim_top}"
    );
    assert!(
        neg_anim_top.abs_diff(neg_rest_top) <= 1,
        "negative bar top must stay anchored at baseline: rest={neg_rest_top} anim={neg_anim_top}"
    );
    assert!(
        neg_anim_bot + 5 < neg_rest_bot,
        "negative bar bottom must shrink upward toward baseline: rest={neg_rest_bot} anim={neg_anim_bot}"
    );

    let (hpos_anim_l, hpos_anim_r) = x_extent_in_y(&anim_frame, 10, 72);
    assert!(
        hpos_anim_l.abs_diff(hpos_rest_l) <= 1,
        "horizontal bar baseline X must stay anchored: rest={hpos_rest_l} anim={hpos_anim_l}"
    );
    assert!(
        hpos_anim_r + 10 < hpos_rest_r,
        "horizontal bar right edge must shrink toward baseline X: rest={hpos_rest_r} anim={hpos_anim_r}"
    );
    assert!(
        !rect_pixels_equal(&resting, &anim_frame, 352, 0, 520, 150),
        "varianceBridge step 0 must shrink under Baseline scale_y=0.5"
    );
    assert!(
        !rect_pixels_equal(&resting, &anim_frame, 10, 165, 135, 235),
        "rot-card must scale around Center"
    );

    // Sub-pixel `translate_y: 0.0, 0.25, 0.50, 0.75, 1.00` on `motion-text` moves smoothly,
    // and scaling text across multiple scale factors NEVER grows `GlyphOutlineCache` instance count!
    let mut subpx_frames = Vec::new();
    for step in [0.0_f32, 0.25, 0.50, 0.75, 1.00] {
        let st = FrameState {
            overrides: vec![TargetOverride {
                transform: Some(Transform2D {
                    translate_y: step,
                    ..Default::default()
                }),
                ..ov(FrameTarget::Node {
                    id: "motion-text".to_owned(),
                })
            }],
            ..Default::default()
        };
        subpx_frames.push(session.render_frame(&p1(), Some(&st)).unwrap());
    }
    for i in 0..4 {
        assert!(
            !rect_pixels_equal(&subpx_frames[i], &subpx_frames[i + 1], 160, 160, 420, 230),
            "sub-pixel translate_y step {i} -> {} must produce distinct anti-aliased pixels",
            i + 1
        );
    }

    let instances_before_scales = session.cache_stats().0;
    assert_eq!(instances_before_scales, stats_resting.0);
    for sc in [0.85_f32, 1.05, 1.15, 1.30] {
        let st = FrameState {
            overrides: vec![TargetOverride {
                transform: Some(Transform2D {
                    scale_x: sc,
                    scale_y: sc,
                    ..Default::default()
                }),
                ..ov(FrameTarget::Node {
                    id: "motion-text".to_owned(),
                })
            }],
            ..Default::default()
        };
        let _ = session.render_frame(&p1(), Some(&st)).unwrap();
    }
    assert_eq!(
        session.cache_stats().0,
        instances_before_scales,
        "GlyphOutlineCache instance count must stay constant across animated scale steps"
    );
}

// ============================================================================
// Scenario 4: Chart-only `WipeReveal`, `stackedArea` Baseline anchor parity & `EmphasisBox`
// ============================================================================

#[cfg(feature = "raster")]
#[test]
fn inc3_scenario_4_chart_only_wipe_reveal_stacked_area_baseline_and_emphasis_box_overlays() {
    let fonts = default_latin_fonts();
    let images = ImageAssets::new();

    let area_box = json!({
        "type": "box",
        "width": 200.0,
        "height": 120.0,
        "child": {
            "type": "chart",
            "id": "area",
            "spec": {
                "type": "stackedArea",
                "categories": ["T1", "T2", "T3"],
                "series": [
                    { "name": "S1", "values": [40.0, 60.0, 80.0], "color": "#2563eb" },
                    { "name": "S2", "values": [20.0, 25.0, 30.0], "color": "#10b981" }
                ]
            }
        }
    });

    let sankey_box = json!({
        "type": "box",
        "width": 200.0,
        "height": 120.0,
        "child": {
            "type": "chart",
            "id": "flow",
            "spec": {
                "type": "sankey",
                "stages": [
                    { "label": "In", "nodes": [{ "id": "in1", "label": "In1" }] },
                    { "label": "Out", "nodes": [{ "id": "out1", "label": "Out1" }] }
                ],
                "links": [
                    { "source": "in1", "target": "out1", "value": 100.0 }
                ]
            }
        }
    });

    let nolabel_box = json!({
        "type": "box",
        "width": 200.0,
        "height": 120.0,
        "child": {
            "type": "chart",
            "id": "nolabel-bars",
            "spec": {
                "type": "timelineBars",
                "categories": ["A", "B"],
                "values": [30.0, 60.0],
                "showValues": false
            }
        }
    });

    let spec = json!({
        "defaultPageSize": { "width": 440.0, "height": 280.0 },
        "themes": chart_themes(),
        "defaultTheme": "light",
        "pages": [{
            "type": "page",
            "id": "p1",
            "root": {
                "type": "box",
                "padding": { "top": 10.0, "right": 10.0, "bottom": 10.0, "left": 10.0 },
                "child": {
                    "type": "stack",
                    "gap": 10.0,
                    "children": [
                        {
                            "node": {
                                "type": "row",
                                "gap": 16.0,
                                "children": [
                                    { "node": area_box },
                                    { "node": sankey_box }
                                ]
                            }
                        },
                        {
                            "node": {
                                "type": "row",
                                "gap": 16.0,
                                "children": [
                                    {
                                        "node": {
                                            "type": "box",
                                            "id": "focus-card",
                                            "width": 100.0,
                                            "height": 80.0,
                                            "fill": { "type": "solid", "color": "#2563eb" }
                                        }
                                    },
                                    { "node": nolabel_box }
                                ]
                            }
                        }
                    ]
                }
            }
        }]
    });

    let compiled = compile(&spec.to_string(), &fonts, &images).unwrap();
    let mut session = compiled
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.0 },
        })
        .unwrap();
    let resting = session.render_frame(&p1(), None).unwrap();

    // 1. Chart-only `WipeReveal` on `Chart` target (`sankey` link) and `ChartRole::Data` (`stackedArea`):
    //    `progress = 0.0` paints empty; `progress = 0.5` clips left-to-right at 50%; `progress = 1.0` matches resting.
    let is_blue_tint = |p: [u8; 4]| p[2] > 180 && p[2] > p[0].saturating_add(20);
    let sankey_link_target = FrameTarget::Chart {
        id: "flow".to_owned(),
        target: ChartTarget::SankeyLink {
            source_id: "in1".to_owned(),
            target_id: "out1".to_owned(),
        },
        part: None,
    };
    let link_0 = session
        .render_frame(
            &p1(),
            Some(&FrameState {
                overrides: vec![TargetOverride {
                    wipe: Some(WipeReveal {
                        progress: 0.0,
                        bounds: WipeBounds::Target,
                    }),
                    ..ov(sankey_link_target.clone())
                }],
                ..Default::default()
            }),
        )
        .unwrap();
    let link_50 = session
        .render_frame(
            &p1(),
            Some(&FrameState {
                overrides: vec![TargetOverride {
                    wipe: Some(WipeReveal {
                        progress: 0.5,
                        bounds: WipeBounds::Target,
                    }),
                    ..ov(sankey_link_target.clone())
                }],
                ..Default::default()
            }),
        )
        .unwrap();
    let link_100 = session
        .render_frame(
            &p1(),
            Some(&FrameState {
                overrides: vec![TargetOverride {
                    wipe: Some(WipeReveal {
                        progress: 1.0,
                        bounds: WipeBounds::Target,
                    }),
                    ..ov(sankey_link_target.clone())
                }],
                ..Default::default()
            }),
        )
        .unwrap();
    assert_eq!(link_100, resting);

    // Measure ribbon X-span in sankey slot (`x = 226..426, y = 10..130`) by diffing resting vs link_0.
    let mut rib_min_x = u32::MAX;
    let mut rib_max_x = 0_u32;
    for y in 10..130 {
        for x in 226..426 {
            if px(&resting, x, y) != px(&link_0, x, y) {
                rib_min_x = rib_min_x.min(x);
                rib_max_x = rib_max_x.max(x);
            }
        }
    }
    assert!(
        rib_max_x > rib_min_x + 30,
        "expected visible sankey link ribbon"
    );
    let rib_mid = (rib_min_x + rib_max_x) / 2;
    assert!(
        !rect_pixels_equal(&link_0, &link_50, rib_min_x, 10, rib_mid, 130),
        "sankey link wipe 0.5 must paint left half"
    );
    assert!(
        rect_pixels_equal(&link_0, &link_50, rib_mid + 2, 10, rib_max_x + 1, 130),
        "sankey link wipe 0.5 must leave right half empty"
    );

    // Tier composition: ChartRole::Data wipe(0.8) + Series 0 wipe(0.4) (and reverse order)
    // collapse via `min` to exact byte-for-byte parity with Series 0 wipe(0.4) alone.
    let hide_s1 = TargetOverride {
        opacity: Some(0.0),
        ..ov(FrameTarget::Chart {
            id: "area".to_owned(),
            target: ChartTarget::Series { series_index: 1 },
            part: None,
        })
    };
    let area_min_wipe = session
        .render_frame(
            &p1(),
            Some(&FrameState {
                overrides: vec![
                    hide_s1.clone(),
                    TargetOverride {
                        wipe: Some(WipeReveal {
                            progress: 0.8,
                            bounds: WipeBounds::Target,
                        }),
                        ..ov(FrameTarget::ChartRole {
                            id: "area".to_owned(),
                            role: ChartRole::Data,
                        })
                    },
                    TargetOverride {
                        wipe: Some(WipeReveal {
                            progress: 0.4,
                            bounds: WipeBounds::Target,
                        }),
                        ..ov(FrameTarget::Chart {
                            id: "area".to_owned(),
                            target: ChartTarget::Series { series_index: 0 },
                            part: None,
                        })
                    },
                ],
                ..Default::default()
            }),
        )
        .unwrap();
    let area_min_wipe_rev = session
        .render_frame(
            &p1(),
            Some(&FrameState {
                overrides: vec![
                    hide_s1.clone(),
                    TargetOverride {
                        wipe: Some(WipeReveal {
                            progress: 0.4,
                            bounds: WipeBounds::Target,
                        }),
                        ..ov(FrameTarget::ChartRole {
                            id: "area".to_owned(),
                            role: ChartRole::Data,
                        })
                    },
                    TargetOverride {
                        wipe: Some(WipeReveal {
                            progress: 0.8,
                            bounds: WipeBounds::Target,
                        }),
                        ..ov(FrameTarget::Chart {
                            id: "area".to_owned(),
                            target: ChartTarget::Series { series_index: 0 },
                            part: None,
                        })
                    },
                ],
                ..Default::default()
            }),
        )
        .unwrap();
    let area_40_only = session
        .render_frame(
            &p1(),
            Some(&FrameState {
                overrides: vec![
                    hide_s1,
                    TargetOverride {
                        wipe: Some(WipeReveal {
                            progress: 0.4,
                            bounds: WipeBounds::Target,
                        }),
                        ..ov(FrameTarget::Chart {
                            id: "area".to_owned(),
                            target: ChartTarget::Series { series_index: 0 },
                            part: None,
                        })
                    },
                ],
                ..Default::default()
            }),
        )
        .unwrap();
    assert_eq!(area_min_wipe, area_40_only);
    assert_eq!(area_min_wipe_rev, area_40_only);
    assert!(count_color_in_rect(&area_40_only, 40, 20, 195, 115, is_blue_tint) > 0);

    // 2. Scenario 4 (`stackedArea` `Stroke` anchor parity): scaling `Series { 0 }` with
    //    `TransformAnchor::Baseline` keeps top stroke aligned with its filled polygon (no orphan stroke!).
    let area_scaled = session
        .render_frame(
            &p1(),
            Some(&FrameState {
                overrides: vec![
                    TargetOverride {
                        opacity: Some(0.0),
                        ..ov(FrameTarget::Chart {
                            id: "area".to_owned(),
                            target: ChartTarget::Series { series_index: 1 },
                            part: None,
                        })
                    },
                    TargetOverride {
                        transform: Some(Transform2D {
                            scale_y: 0.5,
                            anchor: TransformAnchor::Baseline {},
                            ..Default::default()
                        }),
                        ..ov(FrameTarget::Chart {
                            id: "area".to_owned(),
                            target: ChartTarget::Series { series_index: 0 },
                            part: None,
                        })
                    },
                ],
                ..Default::default()
            }),
        )
        .unwrap();
    let area_s0_rest = session
        .render_frame(
            &p1(),
            Some(&FrameState {
                overrides: vec![TargetOverride {
                    opacity: Some(0.0),
                    ..ov(FrameTarget::Chart {
                        id: "area".to_owned(),
                        target: ChartTarget::Series { series_index: 1 },
                        part: None,
                    })
                }],
                ..Default::default()
            }),
        )
        .unwrap();
    // Find min_y of Series 0 blue pixels in plot interior (x = 60..140, excluding end label)
    // for resting vs baseline-scaled 0.5. If Stroke did not share BaselineY(y_zero), it would
    // pivot around its own Center and leave full-saturation blue stroke ink strictly ABOVE the scaled fill!
    let is_strong_blue = |p: [u8; 4]| p[2] > 200 && p[0] < 100 && p[1] < 140;
    let top_y_of = |frame: &RasterFrame, pred: &dyn Fn([u8; 4]) -> bool| -> u32 {
        for y in 12..118 {
            for x in 60..140 {
                if pred(px(frame, x, y)) {
                    return y;
                }
            }
        }
        u32::MAX
    };
    let rest_stroke_top = top_y_of(&area_s0_rest, &is_strong_blue);
    let scaled_stroke_top = top_y_of(&area_scaled, &is_strong_blue);
    let scaled_fill_top = top_y_of(&area_scaled, &is_blue_tint);
    assert!(rest_stroke_top < 90, "expected resting Series 0 top stroke");
    assert!(
        scaled_stroke_top > rest_stroke_top + 10,
        "baseline-scaled Series 0 stroke must move downward toward baseline (rest={rest_stroke_top}, scaled={scaled_stroke_top})"
    );
    assert!(
        scaled_stroke_top.abs_diff(scaled_fill_top) <= 2,
        "baseline-scaled Series 0 stroke ({scaled_stroke_top}) must stay aligned with its filled polygon ({scaled_fill_top})"
    );

    // 3. `EmphasisBox` (`Target` node + zero-primitive chart label skipped cleanly + explicit `Rect`).
    let emphasis_state = FrameState {
        overrides: Vec::new(),
        emphasis_boxes: vec![
            EmphasisBox {
                region: EmphasisBoxRegion::Target {
                    target: FrameTarget::Node {
                        id: "focus-card".to_owned(),
                    },
                },
                style: EmphasisStyle::Box,
                stroke_color: Some("#dc2626".to_owned()),
                stroke_width: 2.0,
                fill_color: None,
                fill_blend: EmphasisFillBlend::Auto,
                padding: 4.0,
                radius: 0.0,
                progress: 1.0,
                opacity: 1.0,
            },
            EmphasisBox {
                region: EmphasisBoxRegion::Target {
                    target: FrameTarget::Chart {
                        id: "nolabel-bars".to_owned(),
                        target: ChartTarget::Bar { category_index: 0 },
                        part: Some(ChartPart::Label),
                    },
                },
                style: EmphasisStyle::Box,
                stroke_color: Some("#16a34a".to_owned()),
                stroke_width: 2.0,
                fill_color: None,
                fill_blend: EmphasisFillBlend::Auto,
                padding: 4.0,
                radius: 0.0,
                progress: 1.0,
                opacity: 1.0,
            },
            EmphasisBox {
                region: EmphasisBoxRegion::Rect {
                    x: 340.0,
                    y: 160.0,
                    width: 80.0,
                    height: 50.0,
                },
                style: EmphasisStyle::Box,
                stroke_color: Some("#f59e0b".to_owned()),
                stroke_width: 2.0,
                fill_color: None,
                fill_blend: EmphasisFillBlend::Auto,
                padding: 0.0,
                radius: 4.0,
                progress: 1.0,
                opacity: 1.0,
            },
        ],
        spotlight: None,
        camera: None,
    };
    let emph_frame = session.render_frame(&p1(), Some(&emphasis_state)).unwrap();
    assert_all_opaque(&emph_frame);
    // `focus-card` is at x=10..110, y=140..220 -> padded by 4pt -> stroke at y=136, x=6.
    assert_eq!(px(&emph_frame, 60, 136), [0xdc, 0x26, 0x26, 255]);
    assert_eq!(px(&emph_frame, 6, 180), [0xdc, 0x26, 0x26, 255]);
    // Explicit rect stroke at (380, 160), interior stays pure white (no fillColor).
    assert_eq!(px(&emph_frame, 380, 160), [0xf5, 0x9e, 0x0b, 255]);
    assert_eq!(px(&emph_frame, 380, 185), [255, 255, 255, 255]);
}

// ============================================================================
// Scenario 5: Progressive solid & pre-dashed stroke reveal + `Bus` fan-out
// ============================================================================

#[cfg(feature = "raster")]
#[test]
fn inc3_scenario_5_progressive_stroke_reveal_zero_dash_drift_and_bus_fanout() {
    let fonts = default_latin_fonts();
    let images = ImageAssets::new();

    let lines_box = json!({
        "type": "box",
        "width": 265.0,
        "height": 150.0,
        "child": {
            "type": "chart",
            "id": "lines",
            "spec": {
                "type": "multiScenarioLines",
                "categories": ["C1", "C2", "C3", "C4", "C5"],
                "series": [
                    {
                        "name": "Solid",
                        "values": [20.0, 50.0, null, 40.0, 80.0],
                        "marker": "circle"
                    },
                    {
                        "name": "Dashed",
                        "values": [10.0, 30.0, 45.0, 60.0, 75.0],
                        "lineStyle": "dashed",
                        "marker": "circle"
                    }
                ]
            }
        }
    });

    let growth_box = json!({
        "type": "box",
        "width": 265.0,
        "height": 150.0,
        "child": {
            "type": "chart",
            "id": "growth",
            "spec": {
                "type": "timelineBars",
                "categories": ["2023", "2024", "2025"],
                "values": [30.0, 55.0, 85.0],
                "marks": [
                    { "type": "growthArrow", "startIndex": 0, "endIndex": 2, "startValue": 30.0, "endValue": 85.0, "label": "+183%" },
                    { "type": "referenceLine", "value": 50.0, "lineStyle": "dashed" }
                ]
            }
        }
    });

    let bus_diag = json!({
        "type": "diagram",
        "id": "bus-diag",
        "child": {
            "type": "stack",
            "gap": 50.0,
            "children": [
                {
                    "node": {
                        "type": "row",
                        "gap": 180.0,
                        "children": [
                            { "node": { "type": "box", "anchor": "hub", "width": 60.0, "height": 24.0, "fill": { "type": "solid", "color": "#e2e8f0" } } },
                            { "node": { "type": "box", "anchor": "e1", "width": 60.0, "height": 24.0, "fill": { "type": "solid", "color": "#e2e8f0" } } }
                        ]
                    }
                },
                {
                    "node": {
                        "type": "row",
                        "gap": 24.0,
                        "children": [
                            { "node": { "type": "box", "anchor": "d0", "width": 52.0, "height": 24.0, "fill": { "type": "solid", "color": "#e2e8f0" } } },
                            { "node": { "type": "box", "anchor": "d1", "width": 52.0, "height": 24.0, "fill": { "type": "solid", "color": "#e2e8f0" } } },
                            { "node": { "type": "box", "anchor": "d2", "width": 52.0, "height": 24.0, "fill": { "type": "solid", "color": "#e2e8f0" } } },
                            { "node": { "type": "box", "anchor": "e2", "width": 60.0, "height": 24.0, "fill": { "type": "solid", "color": "#e2e8f0" } } }
                        ]
                    }
                }
            ]
        },
        "connectors": [
            {
                "type": "bus",
                "from": { "anchor": "hub", "side": "bottom" },
                "branches": [
                    { "to": { "anchor": "d0", "side": "top" } },
                    { "to": { "anchor": "d1", "side": "top" } },
                    { "to": { "anchor": "d2", "side": "top" } }
                ],
                "stroke": { "weight": 3.0, "color": "#dc2626", "style": "dashed" },
                "endArrow": "triangle"
            },
            {
                "type": "edge",
                "from": { "anchor": "e1", "side": "bottom" },
                "to": { "anchor": "e2", "side": "top" },
                "stroke": { "weight": 3.0, "color": "#16a34a", "style": "dashed" },
                "endArrow": "triangle"
            }
        ]
    });

    let spec = json!({
        "defaultPageSize": { "width": 560.0, "height": 380.0 },
        "themes": chart_themes(),
        "defaultTheme": "light",
        "pages": [{
            "type": "page",
            "id": "p1",
            "root": {
                "type": "box",
                "padding": { "top": 10.0, "right": 10.0, "bottom": 10.0, "left": 10.0 },
                "child": {
                    "type": "stack",
                    "gap": 10.0,
                    "children": [
                        {
                            "node": {
                                "type": "rule",
                                "id": "dashed-rule",
                                "direction": "horizontal",
                                "weight": 3.0,
                                "color": "#2563eb",
                                "style": "dashed",
                                "endArrow": "triangle"
                            }
                        },
                        {
                            "node": {
                                "type": "row",
                                "gap": 10.0,
                                "children": [
                                    { "node": lines_box },
                                    { "node": growth_box }
                                ]
                            }
                        },
                        { "node": bus_diag }
                    ]
                }
            }
        }]
    });

    let compiled = compile(&spec.to_string(), &fonts, &images).unwrap();
    let mut session = compiled
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.0 },
        })
        .unwrap();
    let resting = session.render_frame(&p1(), None).unwrap();

    // 1. Dashed rule (`0 px` dash drift + fixed `LateFade` arrowhead + cache hit).
    let is_blue = |p: [u8; 4]| p[2] > 180 && p[0] < 100;
    let mut render_rule = |progress: f32| {
        session
            .render_frame(
                &p1(),
                Some(&FrameState {
                    overrides: vec![TargetOverride {
                        stroke_reveal: Some(stroke_rev(progress)),
                        ..ov(FrameTarget::Node {
                            id: "dashed-rule".to_owned(),
                        })
                    }],
                    ..Default::default()
                }),
            )
            .unwrap()
    };

    let rule_0 = render_rule(0.0);
    let rule_50 = render_rule(0.50);
    let rule_75 = render_rule(0.75);
    let rule_80 = render_rule(0.80);
    let rule_92 = render_rule(0.92);
    let rule_100 = render_rule(1.00);

    assert_eq!(count_color_in_rect(&rule_0, 0, 0, 560, 22, is_blue), 0);
    assert_eq!(rule_100, resting);
    assert!(
        rect_pixels_equal(&rule_50, &resting, 10, 0, 240, 22),
        "dashed rule drifted at p=0.50 vs resting"
    );
    assert!(
        rect_pixels_equal(&rule_75, &resting, 10, 0, 240, 22),
        "dashed rule drifted at p=0.75 vs resting"
    );
    let is_tinted_blue = |p: [u8; 4]| p[2] > 210 && p[0] < 200 && p[2] > p[0] + 40;
    let head_rest = count_color_in_rect(&resting, 538, 2, 554, 22, is_blue);
    assert!(head_rest > 10);
    assert_eq!(
        count_color_in_rect(&rule_80, 538, 2, 554, 22, is_tinted_blue),
        0
    );
    // At p=0.92, LateFade opacity is `(0.92 - 0.85) / 0.15 ≈ 0.47`: visible translucent blue, zero full-saturation blue.
    assert!(count_color_in_rect(&rule_92, 538, 2, 554, 22, is_tinted_blue) > 10);
    assert_eq!(count_color_in_rect(&rule_92, 538, 2, 554, 22, is_blue), 0);

    let (dash_len, dash_hits) = session.dashed_cache_stats();
    assert!(
        dash_len >= 1 && dash_hits >= 1,
        "expected dashed_paths cache hit, got len={dash_len} hits={dash_hits}"
    );

    // 2. `multiScenarioLines`: fixed `Sequential` stroke reveal + `AlongStroke` line markers.
    let mut render_series = |progress: f32| {
        session
            .render_frame(
                &p1(),
                Some(&FrameState {
                    overrides: vec![TargetOverride {
                        stroke_reveal: Some(stroke_rev(progress)),
                        ..ov(FrameTarget::Chart {
                            id: "lines".to_owned(),
                            target: ChartTarget::Series { series_index: 0 },
                            part: None,
                        })
                    }],
                    ..Default::default()
                }),
            )
            .unwrap()
    };
    let s0_0 = render_series(0.0);
    let s0_35 = render_series(0.35);
    let s0_full = render_series(1.0);
    assert_eq!(s0_full, resting);
    assert_eq!(
        count_color_in_rect(&s0_0, 35, 25, 218, 165, is_blue),
        0,
        "series 0 at p=0.0 must emit zero plot-box ink"
    );
    // Post-gap subpath (`C4..C5`, strictly inside plot box `x = 155..218`, excluding right-edge `"Solid"` end-label):
    assert_eq!(
        count_color_in_rect(&s0_35, 155, 25, 218, 165, is_blue),
        0,
        "Sequential + AlongStroke at p=0.35 must leave post-gap subpath and unreached markers blank"
    );
    // Left half (`x = 35..130`): verify both stroke AND reached C1 marker appear at p=0.35 (comparing against hiding Marker).
    let s0_35_no_markers = session
        .render_frame(
            &p1(),
            Some(&FrameState {
                overrides: vec![
                    TargetOverride {
                        stroke_reveal: Some(stroke_rev(0.35)),
                        ..ov(FrameTarget::Chart {
                            id: "lines".to_owned(),
                            target: ChartTarget::Series { series_index: 0 },
                            part: None,
                        })
                    },
                    TargetOverride {
                        opacity: Some(0.0),
                        ..ov(FrameTarget::Chart {
                            id: "lines".to_owned(),
                            target: ChartTarget::Series { series_index: 0 },
                            part: Some(ChartPart::Marker),
                        })
                    },
                ],
                ..Default::default()
            }),
        )
        .unwrap();
    assert!(
        count_color_in_rect(&s0_35, 35, 25, 130, 165, is_blue)
            > count_color_in_rect(&s0_35_no_markers, 35, 25, 130, 165, is_blue),
        "AlongStroke must reveal reached left-half markers before p=1.0"
    );

    // 2b. `multiScenarioLines` series 1 (`Dashed`, emerald `#10b981`): pre-dashed `0 px` dash drift.
    let is_emerald = |p: [u8; 4]| p[1] > 150 && p[0] < 80 && p[2] > 90 && p[2] < 165;
    let mut render_series1 = |progress: f32| {
        session
            .render_frame(
                &p1(),
                Some(&FrameState {
                    overrides: vec![TargetOverride {
                        stroke_reveal: Some(stroke_rev(progress)),
                        ..ov(FrameTarget::Chart {
                            id: "lines".to_owned(),
                            target: ChartTarget::Series { series_index: 1 },
                            part: None,
                        })
                    }],
                    ..Default::default()
                }),
            )
            .unwrap()
    };
    let s1_0 = render_series1(0.0);
    let s1_50 = render_series1(0.50);
    let s1_75 = render_series1(0.75);
    let s1_100 = render_series1(1.0);
    assert_eq!(
        count_color_in_rect(&s1_0, 35, 25, 218, 165, is_emerald),
        0,
        "dashed series 1 at p=0.0 must emit zero plot-box ink"
    );
    assert_eq!(s1_100, resting);
    assert!(
        count_color_in_rect(&s1_50, 35, 25, 135, 165, is_emerald) > 15,
        "dashed series 1 at p=0.50 must reveal left-half dashes"
    );
    assert_eq!(
        count_color_in_rect(&s1_50, 175, 25, 218, 165, is_emerald),
        0,
        "dashed series 1 at p=0.50 must leave unreached right tail blank"
    );
    assert!(
        count_color_in_rect(&s1_75, 35, 25, 218, 165, is_emerald)
            > count_color_in_rect(&s1_50, 35, 25, 218, 165, is_emerald),
        "dashed series 1 at p=0.75 must reveal more ink than p=0.50"
    );
    assert!(
        rect_pixels_equal(&s1_50, &s1_75, 35, 25, 110, 165),
        "dashed series 1 must exhibit 0 px dash drift across progressive reveal"
    );

    // 3. `growthArrow` (`mark_index: 0`, fixed `LateFade` arrowhead) & dashed `referenceLine` (`mark_index: 1`).
    let mut render_growth = |p: f32| {
        session
            .render_frame(
                &p1(),
                Some(&FrameState {
                    overrides: vec![
                        TargetOverride {
                            stroke_reveal: Some(stroke_rev(p)),
                            ..ov(FrameTarget::Chart {
                                id: "growth".to_owned(),
                                target: ChartTarget::Mark { mark_index: 0 },
                                part: None,
                            })
                        },
                        TargetOverride {
                            stroke_reveal: Some(stroke_rev(p)),
                            ..ov(FrameTarget::Chart {
                                id: "growth".to_owned(),
                                target: ChartTarget::Mark { mark_index: 1 },
                                part: None,
                            })
                        },
                    ],
                    ..Default::default()
                }),
            )
            .unwrap()
    };
    let growth_0 = render_growth(0.0);
    let growth_50 = render_growth(0.5);
    let growth_92 = render_growth(0.92);
    let growth_100 = render_growth(1.0);
    assert_eq!(growth_100, resting);
    assert!(!rect_pixels_equal(&growth_0, &growth_50, 285, 25, 550, 175));
    assert!(!rect_pixels_equal(
        &growth_50, &growth_92, 285, 25, 550, 175
    ));
    assert!(!rect_pixels_equal(&growth_92, &resting, 285, 25, 550, 175));

    // Verify `growthArrow` arrowhead is hidden at p=0.80 and fades in over [0.85, 1.0].
    let is_green = |p: [u8; 4]| p[1] > 140 && p[0] < 80 && p[2] < 100;
    let ga_80 = session
        .render_frame(
            &p1(),
            Some(&FrameState {
                overrides: vec![TargetOverride {
                    stroke_reveal: Some(stroke_rev(0.80)),
                    ..ov(FrameTarget::Chart {
                        id: "growth".to_owned(),
                        target: ChartTarget::Mark { mark_index: 0 },
                        part: None,
                    })
                }],
                ..Default::default()
            }),
        )
        .unwrap();
    let ga_92 = session
        .render_frame(
            &p1(),
            Some(&FrameState {
                overrides: vec![TargetOverride {
                    stroke_reveal: Some(stroke_rev(0.92)),
                    ..ov(FrameTarget::Chart {
                        id: "growth".to_owned(),
                        target: ChartTarget::Mark { mark_index: 0 },
                        part: None,
                    })
                }],
                ..Default::default()
            }),
        )
        .unwrap();
    let ga_80_green = count_color_in_rect(&ga_80, 285, 25, 550, 175, is_green);
    let ga_rest_green = count_color_in_rect(&resting, 285, 25, 550, 175, is_green);
    assert!(ga_80_green < ga_rest_green);
    assert!(!rect_pixels_equal(&ga_80, &ga_92, 285, 25, 550, 175));

    // 4. 3-branch dashed `Bus` per-subpath fan-out (zero floating drops + zero double-painted translucent junction).
    let is_red = |p: [u8; 4]| p[0] > 180 && p[1] < 100 && p[2] < 100;
    let bus_0 = session
        .render_frame(
            &p1(),
            Some(&FrameState {
                overrides: vec![TargetOverride {
                    stroke_reveal: Some(stroke_rev(0.0)),
                    ..ov(FrameTarget::DiagramConnector {
                        id: "bus-diag".to_owned(),
                        index: 0,
                    })
                }],
                ..Default::default()
            }),
        )
        .unwrap();
    let bus_25 = session
        .render_frame(
            &p1(),
            Some(&FrameState {
                overrides: vec![TargetOverride {
                    stroke_reveal: Some(stroke_rev(0.25)),
                    ..ov(FrameTarget::DiagramConnector {
                        id: "bus-diag".to_owned(),
                        index: 0,
                    })
                }],
                ..Default::default()
            }),
        )
        .unwrap();
    let bus_80 = session
        .render_frame(
            &p1(),
            Some(&FrameState {
                overrides: vec![TargetOverride {
                    stroke_reveal: Some(stroke_rev(0.80)),
                    ..ov(FrameTarget::DiagramConnector {
                        id: "bus-diag".to_owned(),
                        index: 0,
                    })
                }],
                ..Default::default()
            }),
        )
        .unwrap();
    let bus_100 = session
        .render_frame(
            &p1(),
            Some(&FrameState {
                overrides: vec![TargetOverride {
                    stroke_reveal: Some(stroke_rev(1.0)),
                    ..ov(FrameTarget::DiagramConnector {
                        id: "bus-diag".to_owned(),
                        index: 0,
                    })
                }],
                ..Default::default()
            }),
        )
        .unwrap();
    assert_eq!(count_color_in_rect(&bus_0, 0, 190, 260, 320, is_red), 0);
    assert_eq!(bus_100, resting);
    assert_eq!(
        count_color_in_rect(&bus_25, 170, 235, 220, 262, is_red),
        0,
        "unreached far branch drop must emit zero floating ink at p=0.25"
    );
    // Per-subpath bus fan-out at p=0.80 advances the far branch (`x = 120..220`) simultaneously with near branches.
    assert!(
        count_color_in_rect(&bus_80, 120, 220, 220, 265, is_red) > 0,
        "PerSubpath bus fan-out must advance far branch crossbar/drop by p=0.80"
    );

    let bus_half_op = session
        .render_frame(
            &p1(),
            Some(&FrameState {
                overrides: vec![TargetOverride {
                    opacity: Some(0.5),
                    stroke_reveal: Some(stroke_rev(0.75)),
                    ..ov(FrameTarget::DiagramConnector {
                        id: "bus-diag".to_owned(),
                        index: 0,
                    })
                }],
                ..Default::default()
            }),
        )
        .unwrap();
    let double_painted = count_color_in_rect(&bus_half_op, 0, 190, 260, 320, |p| {
        p[0] > 200 && p[1] < 95 && p[2] < 95
    });
    assert_eq!(
        double_painted, 0,
        "translucent Bus crossbar split must never double-paint junction pixels"
    );

    // 5. `bus-diag` connector 1 (`edge`, dashed green `#16a34a`, `endArrow: triangle`):
    //    `0 px` dash drift + fixed `LateFade` arrowhead.
    let mut render_edge1 = |progress: f32| {
        session
            .render_frame(
                &p1(),
                Some(&FrameState {
                    overrides: vec![TargetOverride {
                        stroke_reveal: Some(stroke_rev(progress)),
                        ..ov(FrameTarget::DiagramConnector {
                            id: "bus-diag".to_owned(),
                            index: 1,
                        })
                    }],
                    ..Default::default()
                }),
            )
            .unwrap()
    };
    let edge_0 = render_edge1(0.0);
    let edge_50 = render_edge1(0.50);
    let edge_75 = render_edge1(0.75);
    let edge_100 = render_edge1(1.00);
    assert_eq!(
        count_color_in_rect(&edge_0, 235, 195, 320, 275, is_green),
        0,
        "dashed edge connector 1 at p=0.0 must emit zero green pixels"
    );
    assert_eq!(edge_100, resting);
    let edge_50_px = count_color_in_rect(&edge_50, 235, 195, 320, 275, is_green);
    let edge_75_px = count_color_in_rect(&edge_75, 235, 195, 320, 275, is_green);
    assert!(edge_50_px > 10 && edge_75_px > edge_50_px);
    assert!(
        rect_pixels_equal(&edge_50, &edge_75, 235, 207, 320, 224),
        "dashed edge connector 1 must exhibit 0 px dash drift between p=0.50 and p=0.75"
    );
    assert!(
        rect_pixels_equal(&edge_50, &resting, 235, 207, 320, 224),
        "dashed edge connector 1 revealed top prefix must match resting bit-for-bit"
    );
}

// ============================================================================
// Scenario 7: Table sub-target overrides & vertical-rule Y-band clipping
// ============================================================================

#[cfg(feature = "raster")]
#[test]
fn inc3_scenario_7_table_subtargets_and_vertical_rule_yband_clipping() {
    let fonts = default_latin_fonts();
    let images = ImageAssets::new();

    let make_table_spec = |style_name: &str| {
        json!({
            "defaultPageSize": { "width": 320.0, "height": 220.0 },
            "themes": chart_themes(),
            "defaultTheme": "light",
            "pages": [{
                "type": "page",
                "id": "p1",
                "root": {
                    "type": "box",
                    "padding": { "top": 10.0, "right": 10.0, "bottom": 10.0, "left": 10.0 },
                    "child": {
                        "type": "table",
                        "id": "fin",
                        "tableStyle": style_name,
                        "columns": [
                            { "width": { "type": "fr", "weight": 1.0 } },
                            { "width": { "type": "fr", "weight": 1.0 } },
                            { "width": { "type": "fr", "weight": 1.0 } }
                        ],
                        "headers": [{
                            "cells": [
                                { "colSpan": 2, "runs": [{ "type": "text", "text": "Group Header" }] },
                                { "runs": [{ "type": "text", "text": "Col 2" }] }
                            ]
                        }],
                        "rows": [
                            {
                                "kind": "data",
                                "cells": [
                                    { "runs": [{ "type": "text", "text": "R0" }] },
                                    { "runs": [{ "type": "text", "text": "100" }] },
                                    { "runs": [{ "type": "text", "text": "200" }] }
                                ]
                            },
                            {
                                "kind": "subtotal",
                                "cells": [
                                    { "runs": [{ "type": "text", "text": "Sub" }] },
                                    { "runs": [{ "type": "text", "text": "100" }] },
                                    { "runs": [{ "type": "text", "text": "200" }] }
                                ]
                            },
                            {
                                "kind": "total",
                                "cells": [
                                    { "runs": [{ "type": "text", "text": "Tot" }] },
                                    { "runs": [{ "type": "text", "text": "100" }] },
                                    { "runs": [{ "type": "text", "text": "200" }] }
                                ]
                            }
                        ]
                    }
                }
            }]
        })
    };

    let is_green_colrule = |p: [u8; 4]| p[1] > 140 && p[0] < 80 && p[2] < 100;

    for style_name in ["grid", "dashedGrid"] {
        let compiled = compile(&make_table_spec(style_name).to_string(), &fonts, &images).unwrap();
        let mut session = compiled
            .raster_session(&RasterOptions {
                size: RasterSize::Scale { scale: 1.0 },
            })
            .unwrap();
        let resting = session.render_frame(&p1(), None).unwrap();

        let mut min_green_y = u32::MAX;
        let mut max_green_y = 0_u32;
        for y in 0..220 {
            for x in 10..310 {
                if is_green_colrule(px(&resting, x, y)) {
                    min_green_y = min_green_y.min(y);
                    max_green_y = max_green_y.max(y);
                }
            }
        }
        assert!(max_green_y > min_green_y + 40);
        let lower_y = min_green_y + ((max_green_y - min_green_y) * 2) / 3;

        // 1. `revealRows`: hide body rows 1 & 2 (`opacity: 0.0`) -> zero vertical-rule ink in hidden Y-band
        //    and exact resting dash alignment on visible rows!
        let reveal_rows = FrameState {
            overrides: vec![
                TargetOverride {
                    opacity: Some(0.0),
                    ..ov(FrameTarget::TableBodyRow {
                        id: "fin".to_owned(),
                        index: 1,
                    })
                },
                TargetOverride {
                    opacity: Some(0.0),
                    ..ov(FrameTarget::TableBodyRow {
                        id: "fin".to_owned(),
                        index: 2,
                    })
                },
            ],
            ..Default::default()
        };
        let revealed = session.render_frame(&p1(), Some(&reveal_rows)).unwrap();
        assert_eq!(
            count_color_in_rect(
                &revealed,
                10,
                lower_y,
                310,
                max_green_y + 2,
                is_green_colrule
            ),
            0,
            "{style_name}: hidden bottom table rows must emit ZERO vertical-rule pixels"
        );
        // Verify visible top band retains exact resting dash alignment (0 px shift; allow at most 1-LSB
        // tiny-skia mask-multiply rounding on fractional anti-aliased edge pixels).
        let mut max_diff = None;
        for y in min_green_y..(min_green_y + 20).min(resting.height()) {
            for x in 10..310 {
                let a = px(&resting, x, y);
                let b = px(&revealed, x, y);
                let delta = (0..4)
                    .map(|c| (i16::from(a[c]) - i16::from(b[c])).unsigned_abs())
                    .max()
                    .unwrap_or(0);
                if delta > 1 {
                    max_diff = Some((x, y, a, b, delta));
                    break;
                }
            }
            if max_diff.is_some() {
                break;
            }
        }
        assert!(
            max_diff.is_none(),
            "{style_name}: visible rows must preserve exact resting colRule dash alignment (0 px shift); min_green_y={min_green_y}, diff={max_diff:?}"
        );

        // 2. Row `highlight`: body row 2 (`total`) at `1.0`, siblings at `0.25` -> crisp `totalTop` border at `1.0`!
        if style_name == "grid" {
            let focus_total = FrameState {
                overrides: vec![
                    TargetOverride {
                        opacity: Some(0.25),
                        ..ov(FrameTarget::TableHeaderRow {
                            id: "fin".to_owned(),
                            index: 0,
                        })
                    },
                    TargetOverride {
                        opacity: Some(0.25),
                        ..ov(FrameTarget::TableBodyRow {
                            id: "fin".to_owned(),
                            index: 0,
                        })
                    },
                    TargetOverride {
                        opacity: Some(0.25),
                        ..ov(FrameTarget::TableBodyRow {
                            id: "fin".to_owned(),
                            index: 1,
                        })
                    },
                    TargetOverride {
                        opacity: Some(1.0),
                        ..ov(FrameTarget::TableBodyRow {
                            id: "fin".to_owned(),
                            index: 2,
                        })
                    },
                ],
                ..Default::default()
            };
            let focused = session.render_frame(&p1(), Some(&focus_total)).unwrap();
            let is_full_red = |p: [u8; 4]| p[0] > 200 && p[1] < 60 && p[2] < 60;
            let red_rest = count_color_in_rect(&resting, 10, 10, 310, 210, is_full_red);
            let red_focus = count_color_in_rect(&focused, 10, 10, 310, 210, is_full_red);
            assert!(red_rest > 200);
            assert_eq!(
                red_focus, red_rest,
                "focused total row's top horizontal rule must stay crisp at opacity 1.0"
            );
        }

        // 3. `TableColumn { index: 1 }` opacity=0.0 hides column 1 body cells without distorting `colSpan: 2` header cell!
        let col1_hidden = FrameState {
            overrides: vec![TargetOverride {
                opacity: Some(0.0),
                ..ov(FrameTarget::TableColumn {
                    id: "fin".to_owned(),
                    index: 1,
                })
            }],
            ..Default::default()
        };
        let col_frame = session.render_frame(&p1(), Some(&col1_hidden)).unwrap();
        assert!(
            rect_pixels_equal(&resting, &col_frame, 12, 12, 205, 28),
            "{style_name}: TableColumn override must NOT distort colSpan > 1 header cell"
        );
        assert!(
            !rect_pixels_equal(&resting, &col_frame, 115, 40, 200, 120),
            "{style_name}: TableColumn override must hide col 1 body cells"
        );
    }
}

// ============================================================================
// Scenario 8: Full-canvas cross-page `render_transition` (`Fade` & `Slide`)
// ============================================================================

#[cfg(feature = "raster")]
#[test]
fn inc3_scenario_8_cross_page_transitions_full_canvas() {
    let fonts = default_latin_fonts();
    let images = ImageAssets::new();

    let spec = json!({
        "defaultPageSize": { "width": 640.0, "height": 360.0 },
        "themes": chart_themes(),
        "defaultTheme": "light",
        "pages": [
            {
                "type": "page",
                "id": "slide1",
                "fill": { "type": "solid", "color": "#1e3a8a" },
                "root": {
                    "type": "box",
                    "id": "p1-card",
                    "width": 640.0,
                    "height": 360.0,
                    "fill": { "type": "solid", "color": "#2563eb" }
                }
            },
            {
                "type": "page",
                "id": "slide2",
                "fill": { "type": "solid", "color": "#14532d" },
                "root": {
                    "type": "box",
                    "id": "p2-card",
                    "width": 640.0,
                    "height": 360.0,
                    "fill": { "type": "solid", "color": "#16a34a" }
                }
            }
        ]
    });

    let compiled = compile(&spec.to_string(), &fonts, &images).unwrap();
    let mut session = compiled
        .raster_session(&RasterOptions {
            size: RasterSize::Canvas {
                width: 1280,
                height: 720,
            },
        })
        .unwrap();

    let from_state = FrameState {
        overrides: vec![TargetOverride {
            opacity: Some(0.8),
            ..ov(FrameTarget::Node {
                id: "p1-card".to_owned(),
            })
        }],
        ..Default::default()
    };
    let to_state = FrameState {
        overrides: vec![TargetOverride {
            opacity: Some(0.9),
            ..ov(FrameTarget::Node {
                id: "p2-card".to_owned(),
            })
        }],
        ..Default::default()
    };

    let expected_start = session.render_frame(&p1(), Some(&from_state)).unwrap();
    let expected_start_png = session.render_png(&p1(), Some(&from_state)).unwrap();
    let expected_end = session.render_frame(&p2(), Some(&to_state)).unwrap();
    let expected_end_png = session.render_png(&p2(), Some(&to_state)).unwrap();

    for kind in [
        TransitionKind::Fade {},
        TransitionKind::Slide {
            direction: SlideDirection::Left,
        },
        TransitionKind::Slide {
            direction: SlideDirection::Right,
        },
        TransitionKind::Slide {
            direction: SlideDirection::Up,
        },
        TransitionKind::Slide {
            direction: SlideDirection::Down,
        },
    ] {
        let t0 = TransitionSpec {
            kind: kind.clone(),
            progress: 0.0,
            from_state: Some(from_state.clone()),
            to_state: Some(to_state.clone()),
        };
        let t50 = TransitionSpec {
            kind: kind.clone(),
            progress: 0.5,
            from_state: Some(from_state.clone()),
            to_state: Some(to_state.clone()),
        };
        let t100 = TransitionSpec {
            kind: kind.clone(),
            progress: 1.0,
            from_state: Some(from_state.clone()),
            to_state: Some(to_state.clone()),
        };

        let f0 = session.render_transition(&p1(), &p2(), &t0).unwrap();
        let png0 = session.render_transition_png(&p1(), &p2(), &t0).unwrap();
        let f50 = session.render_transition(&p1(), &p2(), &t50).unwrap();
        let f100 = session.render_transition(&p1(), &p2(), &t100).unwrap();
        let png100 = session.render_transition_png(&p1(), &p2(), &t100).unwrap();

        assert_all_opaque(&f0);
        assert_all_opaque(&f50);
        assert_all_opaque(&f100);
        assert_eq!(f0, expected_start, "{kind:?} p=0.0 RGBA8 mismatch");
        assert_eq!(png0, expected_start_png, "{kind:?} p=0.0 PNG mismatch");
        assert_eq!(f100, expected_end, "{kind:?} p=1.0 RGBA8 mismatch");
        assert_eq!(png100, expected_end_png, "{kind:?} p=1.0 PNG mismatch");

        assert!(!rect_pixels_equal(&f50, &f0, 0, 0, 1280, 720));
        assert!(!rect_pixels_equal(&f50, &f100, 0, 0, 1280, 720));
        if matches!(kind, TransitionKind::Slide { .. }) {
            for x in 638..642 {
                assert_ne!(
                    px(&f50, x, 360),
                    [255, 255, 255, 255],
                    "{kind:?} Slide left white seam at ({x}, 360)"
                );
            }
        }
    }

    // Mixed-size 2-page doc under `RasterSize::Scale` fails fast with `RasterEmitFailed`.
    let mixed_spec = json!({
        "defaultPageSize": { "width": 320.0, "height": 180.0 },
        "themes": chart_themes(),
        "defaultTheme": "light",
        "pages": [
            { "type": "page", "id": "a" },
            { "type": "page", "id": "b", "size": { "width": 400.0, "height": 200.0 } }
        ]
    });
    let mixed_doc = compile(&mixed_spec.to_string(), &fonts, &images).unwrap();
    let mut mixed_sess = mixed_doc
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.0 },
        })
        .unwrap();
    let valid_t = TransitionSpec {
        kind: TransitionKind::Fade {},
        progress: 0.5,
        from_state: None,
        to_state: None,
    };
    for err in [
        mixed_sess
            .render_transition(&p1(), &p2(), &valid_t)
            .unwrap_err(),
        mixed_sess
            .render_transition_png(&p1(), &p2(), &valid_t)
            .unwrap_err(),
    ] {
        assert_eq!(err.code(), ErrorCode::RasterEmitFailed);
        assert_eq!(err.ast_path(), None);
    }
}

// ============================================================================
// Regression tests (Increment 3 remediation)
// ============================================================================

#[cfg(feature = "raster")]
#[test]
fn inc3_regression_chart_offcanvas_cull_preserves_text_cursor_no_ghost_labels() {
    let fonts = default_latin_fonts();
    let images = ImageAssets::new();

    let spec = json!({
        "defaultPageSize": { "width": 320.0, "height": 180.0 },
        "themes": chart_themes(),
        "defaultTheme": "light",
        "pages": [{
            "type": "page",
            "id": "p1",
            "root": {
                "type": "box",
                "padding": { "top": 10.0, "right": 10.0, "bottom": 10.0, "left": 10.0 },
                "child": {
                    "type": "chart",
                    "id": "bars",
                    "spec": {
                        "type": "timelineBars",
                        "categories": ["Q1", "Q2", "Q3"],
                        "values": [40.0, 65.0, 90.0],
                        "showValues": true
                    }
                }
            }
        }]
    });

    let compiled = compile(&spec.to_string(), &fonts, &images).unwrap();
    let mut session = compiled
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.0 },
        })
        .unwrap();
    let resting = session.render_frame(&p1(), None).unwrap();

    // Baseline: Bar 0 completely hidden (`opacity: 0.0`) advances `text_cursor` cleanly.
    let bar0_hidden = session
        .render_frame(
            &p1(),
            Some(&FrameState {
                overrides: vec![TargetOverride {
                    opacity: Some(0.0),
                    ..ov(FrameTarget::Chart {
                        id: "bars".to_owned(),
                        target: ChartTarget::Bar { category_index: 0 },
                        part: None,
                    })
                }],
                ..Default::default()
            }),
        )
        .unwrap();

    // Translate Bar 0 off-canvas with `opacity: 0.5` so `with_opacity_layer` culls it early.
    let bar0_culled = session
        .render_frame(
            &p1(),
            Some(&FrameState {
                overrides: vec![TargetOverride {
                    opacity: Some(0.5),
                    transform: Some(Transform2D {
                        translate_x: -5000.0,
                        ..Default::default()
                    }),
                    ..ov(FrameTarget::Chart {
                        id: "bars".to_owned(),
                        target: ChartTarget::Bar { category_index: 0 },
                        part: None,
                    })
                }],
                ..Default::default()
            }),
        )
        .unwrap();

    assert_all_opaque(&bar0_culled);

    // Find Bar 0's resting horizontal extent and Bar 1/2's starting X from blue bar fill pixels.
    let is_bar_blue = |p: [u8; 4]| p[0] < 90 && p[1] < 140 && p[2] > 190;
    // Excludes white background and `#cbd5e1` (203, 213, 225) gridlines while catching anti-aliased `#111827` labels.
    let is_dark_label = |p: [u8; 4]| p[0] < 180 && p[1] < 180 && p[2] < 180;

    let mut bar0_min_x = u32::MAX;
    let mut bar0_max_x = 0_u32;
    let mut bar0_min_y = u32::MAX;
    let mut bar0_max_y = 0_u32;
    for y in 10..160 {
        for x in 10..310 {
            if is_bar_blue(px(&resting, x, y)) && !is_bar_blue(px(&bar0_hidden, x, y)) {
                bar0_min_x = bar0_min_x.min(x);
                bar0_max_x = bar0_max_x.max(x);
                bar0_min_y = bar0_min_y.min(y);
                bar0_max_y = bar0_max_y.max(y);
            }
        }
    }
    assert!(
        bar0_max_x > bar0_min_x + 10 && bar0_max_y > bar0_min_y + 10,
        "expected Bar 0 blue fill in resting frame"
    );

    // Resting frame has Bar 0's value label ("40") above Bar 0; culled frame must have ZERO ghost label ink there.
    let label_y0 = bar0_min_y.saturating_sub(24);
    let label_y1 = bar0_min_y;
    assert!(
        count_color_in_rect(
            &resting,
            bar0_min_x,
            label_y0,
            bar0_max_x + 1,
            label_y1,
            is_dark_label
        ) > 5,
        "expected resting Bar 0 value label ink above Bar 0"
    );
    assert_eq!(
        count_color_in_rect(
            &bar0_culled,
            bar0_min_x,
            label_y0,
            bar0_max_x + 1,
            label_y1,
            is_dark_label
        ),
        0,
        "off-canvas culled Bar 0 must leave ZERO ghost label pixels in Bar 0's resting region"
    );

    // Remaining bars (Bar 1 & Bar 2) and their labels must match resting bit-for-bit,
    // and the entire frame must match `opacity: 0.0` bit-for-bit.
    assert!(
        rect_pixels_equal(&resting, &bar0_culled, bar0_max_x + 4, 0, 320, 180),
        "remaining bars and labels must match resting bit-for-bit after Bar 0 off-canvas cull"
    );
    assert_eq!(
        bar0_culled, bar0_hidden,
        "off-canvas Bar 0 with opacity 0.5 must match Bar 0 opacity 0.0 bit-for-bit"
    );
}

#[cfg(feature = "raster")]
#[test]
fn inc3_regression_scenario_7_fractional_offset_y_dashed_colrule_snapping() {
    let fonts = default_latin_fonts();
    let images = ImageAssets::new();

    // `320x161pt` page inside `Canvas { 320, 200 }` gives `scale = 1.0`, `offset_y = 19.5` (fractional).
    // Omit `rowRule` so interior body-row boundaries expose the dashed `colRule` directly across splits.
    let mut themes = chart_themes();
    themes["light"]["tableStyles"]["dashedNoRowRule"] = json!({
        "cellPadding": { "top": 4.0, "right": 6.0, "bottom": 4.0, "left": 6.0 },
        "headerPadding": { "top": 4.0, "right": 6.0, "bottom": 4.0, "left": 6.0 },
        "valign": "center",
        "textStyle": "body",
        "headerTextStyle": "body",
        "sectionTextStyle": "body",
        "subtotalTextStyle": "body",
        "totalTextStyle": "body",
        "headerFill": { "type": "solid", "color": "#dbeafe" },
        "topRule": { "type": "solid", "weight": 1.5, "color": "#111827" },
        "headerBottom": { "type": "solid", "weight": 1.5, "color": "#111827" },
        "bottomRule": { "type": "solid", "weight": 1.5, "color": "#111827" },
        "colRule": { "type": "dashed", "weight": 2.0, "color": "#16a34a" }
    });

    let spec = json!({
        "defaultPageSize": { "width": 320.0, "height": 161.0 },
        "themes": themes,
        "defaultTheme": "light",
        "pages": [{
            "type": "page",
            "id": "p1",
            "root": {
                "type": "box",
                "padding": { "top": 6.0, "right": 10.0, "bottom": 6.0, "left": 10.0 },
                "child": {
                    "type": "table",
                    "id": "fin",
                    "tableStyle": "dashedNoRowRule",
                    "columns": [
                        { "width": { "type": "fr", "weight": 1.0 } },
                        { "width": { "type": "fr", "weight": 1.0 } },
                        { "width": { "type": "fr", "weight": 1.0 } }
                    ],
                    "headers": [{
                        "cells": [
                            { "runs": [{ "type": "text", "text": "Metric" }] },
                            { "runs": [{ "type": "text", "text": "FY25" }] },
                            { "runs": [{ "type": "text", "text": "FY26" }] }
                        ]
                    }],
                    "rows": [
                        {
                            "kind": "data",
                            "cells": [
                                { "runs": [{ "type": "text", "text": "R0" }] },
                                { "runs": [{ "type": "text", "text": "100" }] },
                                { "runs": [{ "type": "text", "text": "120" }] }
                            ]
                        },
                        {
                            "kind": "data",
                            "cells": [
                                { "runs": [{ "type": "text", "text": "R1" }] },
                                { "runs": [{ "type": "text", "text": "130" }] },
                                { "runs": [{ "type": "text", "text": "150" }] }
                            ]
                        },
                        {
                            "kind": "data",
                            "cells": [
                                { "runs": [{ "type": "text", "text": "R2" }] },
                                { "runs": [{ "type": "text", "text": "160" }] },
                                { "runs": [{ "type": "text", "text": "180" }] }
                            ]
                        },
                        {
                            "kind": "data",
                            "cells": [
                                { "runs": [{ "type": "text", "text": "R3" }] },
                                { "runs": [{ "type": "text", "text": "190" }] },
                                { "runs": [{ "type": "text", "text": "210" }] }
                            ]
                        }
                    ]
                }
            }
        }]
    });

    let compiled = compile(&spec.to_string(), &fonts, &images).unwrap();
    let mut session = compiled
        .raster_session(&RasterOptions {
            size: RasterSize::Canvas {
                width: 320,
                height: 200,
            },
        })
        .unwrap();
    let resting = session.render_frame(&p1(), None).unwrap();

    let hide_trailing = FrameState {
        overrides: vec![TargetOverride {
            opacity: Some(0.0),
            ..ov(FrameTarget::TableBodyRow {
                id: "fin".to_owned(),
                index: 3,
            })
        }],
        ..Default::default()
    };
    let revealed = session.render_frame(&p1(), Some(&hide_trailing)).unwrap();
    assert_all_opaque(&revealed);

    let is_green_colrule = |p: [u8; 4]| p[1] > 140 && p[0] < 80 && p[2] < 100;
    let mut rest_min_y = u32::MAX;
    let mut rest_max_y = 0_u32;
    let mut rev_max_y = 0_u32;
    for y in 0..200 {
        for x in 10..310 {
            if is_green_colrule(px(&resting, x, y)) {
                rest_min_y = rest_min_y.min(y);
                rest_max_y = rest_max_y.max(y);
            }
            if is_green_colrule(px(&revealed, x, y)) {
                rev_max_y = rev_max_y.max(y);
            }
        }
    }
    assert!(rest_max_y > rest_min_y + 60);
    assert!(
        rev_max_y + 10 < rest_max_y,
        "hidden trailing body row must clip dashed colRule (rest_max_y={rest_max_y}, rev_max_y={rev_max_y})"
    );

    // Every visible row across all interior shared row boundaries must match resting within <= 1 LSB.
    let visible_end_y = rev_max_y.saturating_sub(2);
    assert!(visible_end_y > rest_min_y + 35);
    let mut worst_diff = None;
    for y in rest_min_y..visible_end_y {
        for x in 10..310 {
            let a = px(&resting, x, y);
            let b = px(&revealed, x, y);
            let delta = (0..4)
                .map(|c| (i16::from(a[c]) - i16::from(b[c])).unsigned_abs())
                .max()
                .unwrap_or(0);
            if delta > 1 && worst_diff.is_none_or(|(_, _, _, _, d)| delta > d) {
                worst_diff = Some((x, y, a, b, delta));
            }
        }
    }
    assert!(
        worst_diff.is_none(),
        "visible dashed colRule rows under fractional offset_y must have <= 1 LSB delta across shared row splits; worst={worst_diff:?}"
    );
}

#[cfg(feature = "raster")]
#[test]
fn inc3_regression_diagram_connector_transform_expands_unclipped_opacity_layer() {
    let fonts = default_latin_fonts();
    let images = ImageAssets::new();

    let spec = json!({
        "defaultPageSize": { "width": 420.0, "height": 180.0 },
        "themes": chart_themes(),
        "defaultTheme": "light",
        "pages": [{
            "type": "page",
            "id": "p1",
            "root": {
                "type": "box",
                "padding": { "top": 10.0, "right": 10.0, "bottom": 10.0, "left": 10.0 },
                "child": {
                    "type": "box",
                    "id": "outer",
                    "width": 160.0,
                    "opacity": 0.5,
                    "clip": false,
                    "child": {
                        "type": "diagram",
                        "id": "diag",
                        "child": {
                            "type": "stack",
                            "gap": 40.0,
                            "children": [
                                {
                                    "node": {
                                        "type": "box",
                                        "anchor": "a",
                                        "width": 60.0,
                                        "height": 24.0,
                                        "fill": { "type": "solid", "color": "#cbd5e1" }
                                    }
                                },
                                {
                                    "node": {
                                        "type": "box",
                                        "anchor": "b",
                                        "width": 60.0,
                                        "height": 24.0,
                                        "fill": { "type": "solid", "color": "#cbd5e1" }
                                    }
                                }
                            ]
                        },
                        "connectors": [
                            {
                                "type": "edge",
                                "from": { "anchor": "a", "side": "bottom" },
                                "to": { "anchor": "b", "side": "top" },
                                "stroke": { "weight": 4.0, "color": "#dc2626", "style": "solid" },
                                "endArrow": "triangle"
                            },
                            {
                                "type": "bus",
                                "from": { "anchor": "a", "side": "bottom" },
                                "branches": [
                                    { "to": { "anchor": "b", "side": "top" } }
                                ],
                                "stroke": { "weight": 4.0, "color": "#2563eb", "style": "solid" },
                                "endArrow": "triangle"
                            }
                        ]
                    }
                }
            }
        }]
    });

    let compiled = compile(&spec.to_string(), &fonts, &images).unwrap();
    let mut session = compiled
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.0 },
        })
        .unwrap();

    // Translate edge connector 0 past the unclipped `width: 160` outer box (`x = 10..170`) to `x ≈ 200`,
    // and compose bus connector 1 (`translateX: 120`) + branch 0 (`translateX: 120`) to `x ≈ 280`.
    let frame = session
        .render_frame(
            &p1(),
            Some(&FrameState {
                overrides: vec![
                    TargetOverride {
                        transform: Some(Transform2D {
                            translate_x: 160.0,
                            ..Default::default()
                        }),
                        ..ov(FrameTarget::DiagramConnector {
                            id: "diag".to_owned(),
                            index: 0,
                        })
                    },
                    TargetOverride {
                        transform: Some(Transform2D {
                            translate_x: 120.0,
                            ..Default::default()
                        }),
                        ..ov(FrameTarget::DiagramConnector {
                            id: "diag".to_owned(),
                            index: 1,
                        })
                    },
                    TargetOverride {
                        transform: Some(Transform2D {
                            translate_x: 120.0,
                            ..Default::default()
                        }),
                        ..ov(FrameTarget::DiagramBusBranch {
                            id: "diag".to_owned(),
                            connector_index: 1,
                            branch_index: 0,
                        })
                    },
                ],
                ..Default::default()
            }),
        )
        .unwrap();
    assert_all_opaque(&frame);

    // At opacity 0.5 over white, `#dc2626` blends to roughly `(238, 146, 146)` and `#2563eb` to `(146, 177, 245)`.
    let is_tinted_red = |p: [u8; 4]| p[0] > 215 && p[1] < 185 && p[2] < 185 && p[0] > p[1] + 40;
    let is_tinted_blue = |p: [u8; 4]| p[2] > 220 && p[0] < 185 && p[2] > p[0] + 40;

    let edge_px = count_color_in_rect(&frame, 180, 20, 230, 100, is_tinted_red);
    assert!(
        edge_px >= 60,
        "translated edge connector past unclipped opacity-box edge must render unclipped (got {edge_px} px)"
    );
    let bus_drop_px = count_color_in_rect(&frame, 255, 20, 310, 100, is_tinted_blue);
    assert!(
        bus_drop_px >= 30,
        "composed bus + branch transform past unclipped opacity-box edge must render unclipped (got {bus_drop_px} px)"
    );
}

#[cfg(feature = "raster")]
#[test]
fn inc3_regression_chart_arrowhead_late_fade_composes_with_opacity() {
    let fonts = default_latin_fonts();
    let images = ImageAssets::new();

    let spec = json!({
        "defaultPageSize": { "width": 320.0, "height": 180.0 },
        "themes": chart_themes(),
        "defaultTheme": "light",
        "pages": [{
            "type": "page",
            "id": "p1",
            "root": {
                "type": "box",
                "padding": { "top": 10.0, "right": 10.0, "bottom": 10.0, "left": 10.0 },
                "child": {
                    "type": "chart",
                    "id": "growth",
                    "spec": {
                        "type": "timelineBars",
                        "categories": ["2023", "2024", "2025"],
                        "values": [30.0, 55.0, 85.0],
                        "marks": [
                            {
                                "type": "growthArrow",
                                "startIndex": 0,
                                "endIndex": 2,
                                "startValue": 30.0,
                                "endValue": 85.0,
                                "label": "+183%"
                            }
                        ]
                    }
                }
            }
        }]
    });

    let compiled = compile(&spec.to_string(), &fonts, &images).unwrap();
    let mut session = compiled
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.0 },
        })
        .unwrap();

    let mut render_mark = |progress: f32| {
        session
            .render_frame(
                &p1(),
                Some(&FrameState {
                    overrides: vec![TargetOverride {
                        opacity: Some(0.5),
                        stroke_reveal: Some(stroke_rev(progress)),
                        ..ov(FrameTarget::Chart {
                            id: "growth".to_owned(),
                            target: ChartTarget::Mark { mark_index: 0 },
                            part: None,
                        })
                    }],
                    ..Default::default()
                }),
            )
            .unwrap()
    };

    let at_80 = render_mark(0.80);
    let at_95 = render_mark(0.95);
    let at_100 = render_mark(1.00);
    assert_all_opaque(&at_80);
    assert_all_opaque(&at_95);
    assert_all_opaque(&at_100);

    // At p=0.80, LateFade hides the arrowhead (opacity 0); at p=0.95 it fades in under opacity 0.5;
    // at p=1.00 it reaches full 0.5-composed arrowhead opacity.
    assert!(!rect_pixels_equal(&at_80, &at_95, 10, 10, 310, 170));
    assert!(!rect_pixels_equal(&at_95, &at_100, 10, 10, 310, 170));
}

#[cfg(feature = "raster")]
#[test]
fn inc3_regression_composed_diagram_connector_opacity_and_bus_branch_transform() {
    let fonts = default_latin_fonts();
    let images = ImageAssets::new();
    let is_tinted_blue = |p: [u8; 4]| p[2] > 215 && p[0] < 190 && p[2] > p[0] + 40;

    // (a) `DiagramConnector` (`opacity: 0.5`) + `DiagramBusBranch` (`translateX: 120`).
    let spec = json!({
        "defaultPageSize": { "width": 320.0, "height": 160.0 },
        "themes": chart_themes(),
        "defaultTheme": "light",
        "pages": [{
            "type": "page",
            "id": "p1",
            "root": {
                "type": "box",
                "padding": { "top": 10.0, "right": 10.0, "bottom": 10.0, "left": 10.0 },
                "child": {
                    "type": "diagram",
                    "id": "diag",
                    "child": {
                        "type": "stack",
                        "gap": 44.0,
                        "children": [
                            {
                                "node": {
                                    "type": "box",
                                    "anchor": "a",
                                    "width": 60.0,
                                    "height": 24.0,
                                    "fill": { "type": "solid", "color": "#cbd5e1" }
                                }
                            },
                            {
                                "node": {
                                    "type": "box",
                                    "anchor": "b",
                                    "width": 60.0,
                                    "height": 24.0,
                                    "fill": { "type": "solid", "color": "#cbd5e1" }
                                }
                            }
                        ]
                    },
                    "connectors": [{
                        "type": "bus",
                        "from": { "anchor": "a", "side": "bottom" },
                        "branches": [
                            { "to": { "anchor": "b", "side": "top" } }
                        ],
                        "stroke": { "weight": 4.0, "color": "#2563eb", "style": "solid" },
                        "endArrow": "triangle"
                    }]
                }
            }
        }]
    });
    let compiled = compile(&spec.to_string(), &fonts, &images).unwrap();
    let mut session = compiled
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.0 },
        })
        .unwrap();
    let frame = session
        .render_frame(
            &p1(),
            Some(&FrameState {
                overrides: vec![
                    TargetOverride {
                        opacity: Some(0.5),
                        ..ov(FrameTarget::DiagramConnector {
                            id: "diag".to_owned(),
                            index: 0,
                        })
                    },
                    TargetOverride {
                        transform: Some(Transform2D {
                            translate_x: 120.0,
                            ..Default::default()
                        }),
                        ..ov(FrameTarget::DiagramBusBranch {
                            id: "diag".to_owned(),
                            connector_index: 0,
                            branch_index: 0,
                        })
                    },
                ],
                ..Default::default()
            }),
        )
        .unwrap();
    assert_all_opaque(&frame);
    let drop_px = count_color_in_rect(&frame, 130, 30, 195, 100, is_tinted_blue);
    assert!(
        drop_px >= 30,
        "(a) DiagramConnector(opacity=0.5) + DiagramBusBranch(translateX=120) must not clip drop (got {drop_px} px)"
    );
}

#[cfg(feature = "raster")]
#[test]
fn inc3_regression_composed_table_row_opacity_and_column_transform() {
    let fonts = default_latin_fonts();
    let images = ImageAssets::new();
    let is_tinted_red = |p: [u8; 4]| p[0] > 215 && p[1] < 190 && p[2] < 190 && p[0] > p[1] + 40;

    // (b) `TableBodyRow` (`opacity: 0.5`) + `TableColumn` (`translateY: 60`).
    let spec = json!({
        "defaultPageSize": { "width": 260.0, "height": 200.0 },
        "themes": chart_themes(),
        "defaultTheme": "light",
        "pages": [{
            "type": "page",
            "id": "p1",
            "root": {
                "type": "box",
                "padding": { "top": 10.0, "right": 10.0, "bottom": 10.0, "left": 10.0 },
                "child": {
                    "type": "table",
                    "id": "tbl",
                    "tableStyle": "grid",
                    "columns": [
                        { "width": { "type": "pt", "value": 80.0 } },
                        {
                            "width": { "type": "pt", "value": 80.0 },
                            "fill": { "type": "solid", "color": "#dc2626" }
                        }
                    ],
                    "headers": [{
                        "cells": [
                            { "runs": [{ "type": "text", "text": "K" }] },
                            { "runs": [{ "type": "text", "text": "V" }] }
                        ]
                    }],
                    "rows": [{
                        "kind": "data",
                        "cells": [
                            { "runs": [{ "type": "text", "text": "R0" }] },
                            { "runs": [{ "type": "text", "text": "42" }] }
                        ]
                    }]
                }
            }
        }]
    });
    let compiled = compile(&spec.to_string(), &fonts, &images).unwrap();
    let mut session = compiled
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.0 },
        })
        .unwrap();
    let frame = session
        .render_frame(
            &p1(),
            Some(&FrameState {
                overrides: vec![
                    TargetOverride {
                        opacity: Some(0.5),
                        ..ov(FrameTarget::TableBodyRow {
                            id: "tbl".to_owned(),
                            index: 0,
                        })
                    },
                    TargetOverride {
                        transform: Some(Transform2D {
                            translate_y: 60.0,
                            ..Default::default()
                        }),
                        ..ov(FrameTarget::TableColumn {
                            id: "tbl".to_owned(),
                            index: 1,
                        })
                    },
                ],
                ..Default::default()
            }),
        )
        .unwrap();
    assert_all_opaque(&frame);
    let shifted_cell_px = count_color_in_rect(&frame, 85, 85, 175, 145, is_tinted_red);
    assert!(
        shifted_cell_px >= 200,
        "(b) TableBodyRow(opacity=0.5) + TableColumn(translateY=60) must not clip shifted cell (got {shifted_cell_px} px)"
    );
}

#[cfg(feature = "raster")]
#[test]
fn inc3_regression_composed_unclipped_box_and_table_row_plus_col_transforms() {
    let fonts = default_latin_fonts();
    let images = ImageAssets::new();
    let is_tinted_red = |p: [u8; 4]| p[0] > 215 && p[1] < 190 && p[2] < 190 && p[0] > p[1] + 40;

    // (c) `box(opacity: 0.5, clip: false)` + `Table` row `translateX: 100` + col `translateX: 100`.
    let spec = json!({
        "defaultPageSize": { "width": 440.0, "height": 140.0 },
        "themes": chart_themes(),
        "defaultTheme": "light",
        "pages": [{
            "type": "page",
            "id": "p1",
            "root": {
                "type": "box",
                "padding": { "top": 10.0, "right": 10.0, "bottom": 10.0, "left": 10.0 },
                "child": {
                    "type": "box",
                    "id": "outer",
                    "width": 120.0,
                    "opacity": 0.5,
                    "clip": false,
                    "child": {
                        "type": "table",
                        "id": "tbl",
                        "tableStyle": "grid",
                        "columns": [
                            { "width": { "type": "fr", "weight": 1.0 } },
                            {
                                "width": { "type": "fr", "weight": 1.0 },
                                "fill": { "type": "solid", "color": "#dc2626" }
                            }
                        ],
                        "headers": [{
                            "cells": [
                                { "runs": [{ "type": "text", "text": "K" }] },
                                { "runs": [{ "type": "text", "text": "V" }] }
                            ]
                        }],
                        "rows": [{
                            "kind": "data",
                            "cells": [
                                { "runs": [{ "type": "text", "text": "R0" }] },
                                { "runs": [{ "type": "text", "text": "99" }] }
                            ]
                        }]
                    }
                }
            }
        }]
    });
    let compiled = compile(&spec.to_string(), &fonts, &images).unwrap();
    let mut session = compiled
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.0 },
        })
        .unwrap();
    let frame = session
        .render_frame(
            &p1(),
            Some(&FrameState {
                overrides: vec![
                    TargetOverride {
                        transform: Some(Transform2D {
                            translate_x: 100.0,
                            ..Default::default()
                        }),
                        ..ov(FrameTarget::TableBodyRow {
                            id: "tbl".to_owned(),
                            index: 0,
                        })
                    },
                    TargetOverride {
                        transform: Some(Transform2D {
                            translate_x: 100.0,
                            ..Default::default()
                        }),
                        ..ov(FrameTarget::TableColumn {
                            id: "tbl".to_owned(),
                            index: 1,
                        })
                    },
                ],
                ..Default::default()
            }),
        )
        .unwrap();
    assert_all_opaque(&frame);
    // Resting col 1 is at x=70..130; composed row(+100) + col(+100) lands at x=270..330.
    let composed_cell_px = count_color_in_rect(&frame, 265, 20, 340, 90, is_tinted_red);
    assert!(
        composed_cell_px >= 200,
        "(c) box(opacity=0.5, clip=false) + Table row(+100) + col(+100) must not clip composed cell (got {composed_cell_px} px)"
    );
}

#[cfg(feature = "raster")]
#[test]
fn inc3_regression_composed_unclipped_box_and_chart_role_plus_bar_transforms() {
    let fonts = default_latin_fonts();
    let images = ImageAssets::new();
    let is_tinted_dark = |p: [u8; 4]| p[0] < 210 && p[1] < 210 && p[2] < 210;
    let is_tinted_blue = |p: [u8; 4]| p[2] > 215 && p[0] < 190 && p[2] > p[0] + 40;

    // (d.1) `box(opacity: 0.5, clip: false)` + `Chart` (`timelineBars`, `showValues: true`)
    // `ChartRole::Data` `translateX: 120` + `Bar { 0 }` `translateX: 120`.
    // Bar 0's unclipped value label ("80") composes both tiers (`+240pt`) past `150 + 120 = 270`.
    {
        let spec = json!({
            "defaultPageSize": { "width": 460.0, "height": 180.0 },
            "themes": chart_themes(),
            "defaultTheme": "light",
            "pages": [{
                "type": "page",
                "id": "p1",
                "root": {
                    "type": "box",
                    "padding": { "top": 10.0, "right": 10.0, "bottom": 10.0, "left": 10.0 },
                    "child": {
                        "type": "box",
                        "id": "outer",
                        "width": 140.0,
                        "height": 140.0,
                        "opacity": 0.5,
                        "clip": false,
                        "child": {
                            "type": "chart",
                            "id": "bars",
                            "spec": {
                                "type": "timelineBars",
                                "categories": ["Q1", "Q2"],
                                "values": [80.0, 40.0],
                                "showValues": true
                            }
                        }
                    }
                }
            }]
        });
        let compiled = compile(&spec.to_string(), &fonts, &images).unwrap();
        let mut session = compiled
            .raster_session(&RasterOptions {
                size: RasterSize::Scale { scale: 1.0 },
            })
            .unwrap();
        let frame = session
            .render_frame(
                &p1(),
                Some(&FrameState {
                    overrides: vec![
                        TargetOverride {
                            transform: Some(Transform2D {
                                translate_x: 120.0,
                                ..Default::default()
                            }),
                            ..ov(FrameTarget::ChartRole {
                                id: "bars".to_owned(),
                                role: ChartRole::Data,
                            })
                        },
                        TargetOverride {
                            transform: Some(Transform2D {
                                translate_x: 120.0,
                                ..Default::default()
                            }),
                            ..ov(FrameTarget::Chart {
                                id: "bars".to_owned(),
                                target: ChartTarget::Bar { category_index: 0 },
                                part: None,
                            })
                        },
                    ],
                    ..Default::default()
                }),
            )
            .unwrap();
        assert_all_opaque(&frame);
        // Box is x=10..150; independent +120 would stop at x=270, while composed Bar 0 label (+240)
        // lands past x=280.
        let composed_label_px = count_color_in_rect(&frame, 275, 10, 380, 160, is_tinted_dark);
        assert!(
            composed_label_px >= 12,
            "(d.1) box(opacity=0.5, clip=false) + ChartRole::Data(+120) + Bar 0(+120) must not clip composed Bar 0 label (got {composed_label_px} px)"
        );
    }

    // (d.2) `box(opacity: 0.5, clip: false)` + unclipped `treemap` `ChartRole::Data` `translateX: 120`
    // + `Tile { 0 }` `translateX: 120` (composing both tiers on a filled `ChartPart::Shape`).
    {
        let spec = json!({
            "defaultPageSize": { "width": 460.0, "height": 160.0 },
            "themes": chart_themes(),
            "defaultTheme": "light",
            "pages": [{
                "type": "page",
                "id": "p1",
                "root": {
                    "type": "box",
                    "padding": { "top": 10.0, "right": 10.0, "bottom": 10.0, "left": 10.0 },
                    "child": {
                        "type": "box",
                        "id": "outer",
                        "width": 120.0,
                        "height": 120.0,
                        "opacity": 0.5,
                        "clip": false,
                        "child": {
                            "type": "chart",
                            "id": "tm",
                            "spec": {
                                "type": "treemap",
                                "items": [
                                    { "label": "Alpha", "value": 60.0, "color": "#2563eb" },
                                    { "label": "Beta", "value": 40.0, "color": "#16a34a" }
                                ]
                            }
                        }
                    }
                }
            }]
        });
        let compiled = compile(&spec.to_string(), &fonts, &images).unwrap();
        let mut session = compiled
            .raster_session(&RasterOptions {
                size: RasterSize::Scale { scale: 1.0 },
            })
            .unwrap();
        let frame = session
            .render_frame(
                &p1(),
                Some(&FrameState {
                    overrides: vec![
                        TargetOverride {
                            transform: Some(Transform2D {
                                translate_x: 120.0,
                                ..Default::default()
                            }),
                            ..ov(FrameTarget::ChartRole {
                                id: "tm".to_owned(),
                                role: ChartRole::Data,
                            })
                        },
                        TargetOverride {
                            transform: Some(Transform2D {
                                translate_x: 120.0,
                                ..Default::default()
                            }),
                            ..ov(FrameTarget::Chart {
                                id: "tm".to_owned(),
                                target: ChartTarget::Tile {
                                    group_index: None,
                                    item_index: 0,
                                },
                                part: None,
                            })
                        },
                    ],
                    ..Default::default()
                }),
            )
            .unwrap();
        assert_all_opaque(&frame);
        // Box is x=10..130; independent +120 would stop at x=250, while composed Tile 0 (+240)
        // lands at x=250..325.
        let composed_tile_px = count_color_in_rect(&frame, 255, 10, 380, 140, is_tinted_blue);
        assert!(
            composed_tile_px >= 500,
            "(d.2) box(opacity=0.5, clip=false) + ChartRole::Data(+120) + Tile 0(+120) must not clip composed tile shape (got {composed_tile_px} px)"
        );
    }
}

#[cfg(feature = "raster")]
#[test]
fn inc3_regression_table_row_identity_transform_snaps_dashed_colrule() {
    let fonts = default_latin_fonts();
    let images = ImageAssets::new();

    let mut themes = chart_themes();
    themes["light"]["tableStyles"]["dashedNoRowRule"] = json!({
        "cellPadding": { "top": 6.0, "right": 6.0, "bottom": 6.0, "left": 6.0 },
        "headerPadding": { "top": 4.0, "right": 6.0, "bottom": 4.0, "left": 6.0 },
        "valign": "center",
        "textStyle": "body",
        "headerTextStyle": "body",
        "sectionTextStyle": "body",
        "subtotalTextStyle": "body",
        "totalTextStyle": "body",
        "headerFill": { "type": "solid", "color": "#dbeafe" },
        "topRule": { "type": "solid", "weight": 1.5, "color": "#111827" },
        "headerBottom": { "type": "solid", "weight": 1.5, "color": "#111827" },
        "bottomRule": { "type": "solid", "weight": 1.5, "color": "#111827" },
        "colRule": { "type": "dashed", "weight": 2.0, "color": "#16a34a" }
    });

    // `320x161pt` page inside `Canvas { 320, 200 }` gives `scale = 1.0`, `offset_y = 19.5` (fractional).
    let spec = json!({
        "defaultPageSize": { "width": 320.0, "height": 161.0 },
        "themes": themes,
        "defaultTheme": "light",
        "pages": [{
            "type": "page",
            "id": "p1",
            "root": {
                "type": "box",
                "padding": { "top": 6.0, "right": 10.0, "bottom": 6.0, "left": 10.0 },
                "child": {
                    "type": "table",
                    "id": "fin",
                    "tableStyle": "dashedNoRowRule",
                    "columns": [
                        { "width": { "type": "fr", "weight": 1.0 } },
                        { "width": { "type": "fr", "weight": 1.0 } },
                        { "width": { "type": "fr", "weight": 1.0 } }
                    ],
                    "headers": [{
                        "cells": [
                            { "runs": [{ "type": "text", "text": "Metric" }] },
                            { "runs": [{ "type": "text", "text": "FY25" }] },
                            { "runs": [{ "type": "text", "text": "FY26" }] }
                        ]
                    }],
                    "rows": [
                        {
                            "kind": "data",
                            "cells": [
                                { "runs": [{ "type": "text", "text": "R0" }] },
                                { "runs": [{ "type": "text", "text": "100" }] },
                                { "runs": [{ "type": "text", "text": "120" }] }
                            ]
                        },
                        {
                            "kind": "data",
                            "cells": [
                                { "runs": [{ "type": "text", "text": "R1" }] },
                                { "runs": [{ "type": "text", "text": "130" }] },
                                { "runs": [{ "type": "text", "text": "150" }] }
                            ]
                        },
                        {
                            "kind": "data",
                            "cells": [
                                { "runs": [{ "type": "text", "text": "R2" }] },
                                { "runs": [{ "type": "text", "text": "160" }] },
                                { "runs": [{ "type": "text", "text": "180" }] }
                            ]
                        },
                        {
                            "kind": "data",
                            "cells": [
                                { "runs": [{ "type": "text", "text": "R3" }] },
                                { "runs": [{ "type": "text", "text": "190" }] },
                                { "runs": [{ "type": "text", "text": "210" }] }
                            ]
                        }
                    ]
                }
            }
        }]
    });

    let compiled = compile(&spec.to_string(), &fonts, &images).unwrap();
    let mut session = compiled
        .raster_session(&RasterOptions {
            size: RasterSize::Canvas {
                width: 320,
                height: 200,
            },
        })
        .unwrap();
    let resting = session.render_frame(&p1(), None).unwrap();

    // `TableBodyRow(0)` has explicit identity `Transform2D::default()` (`translateY: 0.0`) adjacent
    // to untargeted `TableBodyRow(1)` while trailing `TableBodyRow(3)` is hidden.
    let state = FrameState {
        overrides: vec![
            TargetOverride {
                transform: Some(Transform2D::default()),
                ..ov(FrameTarget::TableBodyRow {
                    id: "fin".to_owned(),
                    index: 0,
                })
            },
            TargetOverride {
                opacity: Some(0.0),
                ..ov(FrameTarget::TableBodyRow {
                    id: "fin".to_owned(),
                    index: 3,
                })
            },
        ],
        ..Default::default()
    };
    let revealed = session.render_frame(&p1(), Some(&state)).unwrap();
    assert_all_opaque(&revealed);

    let is_green_colrule = |p: [u8; 4]| p[1] > 140 && p[0] < 80 && p[2] < 100;
    let mut rest_min_y = u32::MAX;
    let mut rev_max_y = 0_u32;
    for y in 0..200 {
        for x in 10..310 {
            if is_green_colrule(px(&resting, x, y)) {
                rest_min_y = rest_min_y.min(y);
            }
            if is_green_colrule(px(&revealed, x, y)) {
                rev_max_y = rev_max_y.max(y);
            }
        }
    }
    let visible_end_y = rev_max_y.saturating_sub(2);
    assert!(visible_end_y > rest_min_y + 35);

    let mut worst_diff = None;
    for y in rest_min_y..visible_end_y {
        for x in 10..310 {
            let a = px(&resting, x, y);
            let b = px(&revealed, x, y);
            let delta = (0..4)
                .map(|c| (i16::from(a[c]) - i16::from(b[c])).unsigned_abs())
                .max()
                .unwrap_or(0);
            if delta > 1 && worst_diff.is_none_or(|(_, _, _, _, d)| delta > d) {
                worst_diff = Some((x, y, a, b, delta));
            }
        }
    }
    assert!(
        worst_diff.is_none(),
        "explicit identity Transform2D on TableBodyRow(0) adjacent to untargeted TableBodyRow(1) must have <= 1 LSB delta on dashed colRule split; worst={worst_diff:?}"
    );
}

#[cfg(feature = "raster")]
#[test]
fn wipe_bounds_plot_box_synchronizes_leading_zero_stacked_area_and_composes_with_target() {
    let fonts = default_latin_fonts();
    let images = ImageAssets::new();

    let spec = json!({
        "defaultPageSize": { "width": 320.0, "height": 200.0 },
        "themes": chart_themes(),
        "defaultTheme": "light",
        "pages": [{
            "type": "page",
            "id": "p1",
            "root": {
                "type": "box",
                "padding": { "top": 10.0, "right": 10.0, "bottom": 10.0, "left": 10.0 },
                "child": {
                    "type": "box",
                    "width": 300.0,
                    "height": 180.0,
                    "child": {
                        "type": "chart",
                        "id": "area",
                        "spec": {
                            "type": "stackedArea",
                            "categories": ["Q1", "Q2", "Q3", "Q4"],
                            "series": [
                                { "name": "Base", "values": [50.0, 50.0, 50.0, 50.0], "color": "#2563eb" },
                                { "name": "Late", "values": [0.0, 0.0, 50.0, 50.0], "color": "#16a34a" }
                            ]
                        }
                    }
                }
            }
        }]
    });

    let compiled = compile(&spec.to_string(), &fonts, &images).unwrap();
    assert!(!compiled.has_errors());
    // Extract exact page-space `plot_box` directly from Pass 3 layout for exact pixel assertions.
    let (page_plot_x0, plot_w) = {
        let validated = crate::compiler::ingest::ingest_json(&spec.to_string()).unwrap();
        let bound = crate::compiler::bind::bind_document(validated, &fonts, &images).unwrap();
        let laid_out = crate::compiler::layout::layout_document(&bound, &fonts).unwrap();
        let chart_node_id = bound.pages[0].node_by_element_id["area"];
        let chart_node = laid_out.layout.node(chart_node_id).unwrap();
        let scene = crate::compiler::inspect::laid_out_chart_scene(&chart_node.kind).unwrap();
        (
            chart_node.rect.x().get() + scene.plot_box.x().get(),
            scene.plot_box.width().get(),
        )
    };
    let mut session = compiled
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.0 },
        })
        .unwrap();

    let resting = session.render_frame(&p1(), None).unwrap();
    assert_all_opaque(&resting);

    let s0_shape = FrameTarget::Chart {
        id: "area".to_owned(),
        target: ChartTarget::Series { series_index: 0 },
        part: Some(ChartPart::Shape),
    };
    let s0_stroke = FrameTarget::Chart {
        id: "area".to_owned(),
        target: ChartTarget::Series { series_index: 0 },
        part: Some(ChartPart::Stroke),
    };
    let s1_shape = FrameTarget::Chart {
        id: "area".to_owned(),
        target: ChartTarget::Series { series_index: 1 },
        part: Some(ChartPart::Shape),
    };
    let s1_stroke = FrameTarget::Chart {
        id: "area".to_owned(),
        target: ChartTarget::Series { series_index: 1 },
        part: Some(ChartPart::Stroke),
    };

    let is_blue = |p: [u8; 4]| p[2] > p[0].saturating_add(3) && p[2] > p[1].saturating_add(3);
    let is_green = |p: [u8; 4]| p[1] > p[0].saturating_add(3) && p[1] > p[2].saturating_add(3);

    // Compute baseline frame with Series 0 & Series 1 shapes+strokes hidden (leaving chrome + endLabels intact).
    let hidden_opacity = session
        .render_frame(
            &p1(),
            Some(&FrameState {
                overrides: vec![
                    TargetOverride {
                        opacity: Some(0.0),
                        ..ov(s0_shape.clone())
                    },
                    TargetOverride {
                        opacity: Some(0.0),
                        ..ov(s0_stroke.clone())
                    },
                    TargetOverride {
                        opacity: Some(0.0),
                        ..ov(s1_shape.clone())
                    },
                    TargetOverride {
                        opacity: Some(0.0),
                        ..ov(s1_stroke.clone())
                    },
                ],
                ..Default::default()
            }),
        )
        .unwrap();

    // Measure horizontal span of pixels newly painted relative to `hidden_opacity` (strictly area shapes/strokes).
    let x_span = |frame: &RasterFrame, pred: &dyn Fn([u8; 4]) -> bool| -> Option<(u32, u32)> {
        let mut min_x = u32::MAX;
        let mut max_x = 0_u32;
        let mut any = false;
        for y in 10..190 {
            for x in 10..310 {
                let p = px(frame, x, y);
                if p != px(&hidden_opacity, x, y) && pred(p) {
                    min_x = min_x.min(x);
                    max_x = max_x.max(x);
                    any = true;
                }
            }
        }
        any.then_some((min_x, max_x))
    };

    let (rest_s0_min, rest_s0_max) = x_span(&resting, &is_blue).expect("Series 0 blue pixels");
    let (rest_s1_min, rest_s1_max) = x_span(&resting, &is_green).expect("Series 1 green pixels");
    assert!(
        rest_s1_min > rest_s0_min + 20,
        "Series 1 with leading zeros must begin strictly right of Series 0 ({rest_s1_min} vs {rest_s0_min})"
    );
    assert!(
        rest_s0_max.abs_diff(rest_s1_max) <= 2,
        "Both series must share the same right edge at rest ({rest_s0_max} vs {rest_s1_max})"
    );
    // Confirm end-labels outside plot box remain visible in `hidden_opacity` (tests cursor preservation).
    assert!(
        count_color_in_rect(&hidden_opacity, rest_s0_max + 2, 10, 310, 190, is_blue) > 0,
        "expected Base end label right of plot box in hidden_opacity"
    );

    // 1. Resting identity with `WipeBounds::PlotBox` progress = 1.0.
    let wipe_100 = session
        .render_frame(
            &p1(),
            Some(&FrameState {
                overrides: vec![
                    TargetOverride {
                        wipe: Some(WipeReveal {
                            progress: 1.0,
                            bounds: WipeBounds::PlotBox,
                        }),
                        ..ov(s0_shape.clone())
                    },
                    TargetOverride {
                        wipe: Some(WipeReveal {
                            progress: 1.0,
                            bounds: WipeBounds::PlotBox,
                        }),
                        ..ov(s0_stroke.clone())
                    },
                    TargetOverride {
                        wipe: Some(WipeReveal {
                            progress: 1.0,
                            bounds: WipeBounds::PlotBox,
                        }),
                        ..ov(s1_shape.clone())
                    },
                    TargetOverride {
                        wipe: Some(WipeReveal {
                            progress: 1.0,
                            bounds: WipeBounds::PlotBox,
                        }),
                        ..ov(s1_stroke.clone())
                    },
                ],
                ..Default::default()
            }),
        )
        .unwrap();
    assert_eq!(wipe_100, resting);

    // 2. `-0.0` normalizes to `0.0`, culls both series completely, and preserves text cursors
    //    (matching opacity: 0.0 on shapes & strokes byte-for-byte, keeping end labels intact).
    let wipe_neg_zero = session
        .render_frame(
            &p1(),
            Some(&FrameState {
                overrides: vec![
                    TargetOverride {
                        wipe: Some(WipeReveal {
                            progress: -0.0,
                            bounds: WipeBounds::PlotBox,
                        }),
                        ..ov(s0_shape.clone())
                    },
                    TargetOverride {
                        wipe: Some(WipeReveal {
                            progress: -0.0,
                            bounds: WipeBounds::PlotBox,
                        }),
                        ..ov(s0_stroke.clone())
                    },
                    TargetOverride {
                        wipe: Some(WipeReveal {
                            progress: -0.0,
                            bounds: WipeBounds::PlotBox,
                        }),
                        ..ov(s1_shape.clone())
                    },
                    TargetOverride {
                        wipe: Some(WipeReveal {
                            progress: -0.0,
                            bounds: WipeBounds::PlotBox,
                        }),
                        ..ov(s1_stroke.clone())
                    },
                ],
                ..Default::default()
            }),
        )
        .unwrap();
    assert_eq!(wipe_neg_zero, hidden_opacity);
    assert!(x_span(&wipe_neg_zero, &is_blue).is_none());
    assert!(x_span(&wipe_neg_zero, &is_green).is_none());

    // 3. `progress: 0.25` with `PlotBox`: Series 1 paints zero pixels while Series 0 stops at
    //    `plot_box.x + 0.25 * plot_box.width`.
    let render_both_wipe =
        |session: &mut crate::compiler::emit::RasterSession, progress: f32, bounds: WipeBounds| {
            session
                .render_frame(
                    &p1(),
                    Some(&FrameState {
                        overrides: vec![
                            TargetOverride {
                                wipe: Some(WipeReveal { progress, bounds }),
                                ..ov(s0_shape.clone())
                            },
                            TargetOverride {
                                wipe: Some(WipeReveal { progress, bounds }),
                                ..ov(s0_stroke.clone())
                            },
                            TargetOverride {
                                wipe: Some(WipeReveal { progress, bounds }),
                                ..ov(s1_shape.clone())
                            },
                            TargetOverride {
                                wipe: Some(WipeReveal { progress, bounds }),
                                ..ov(s1_stroke.clone())
                            },
                        ],
                        ..Default::default()
                    }),
                )
                .unwrap()
        };

    let plot_25 = render_both_wipe(&mut session, 0.25, WipeBounds::PlotBox);
    assert!(
        x_span(&plot_25, &is_green).is_none(),
        "Series 1 with leading zeros must paint zero pixels at PlotBox progress 0.25"
    );
    let (_, s0_25_max) = x_span(&plot_25, &is_blue).expect("Series 0 visible at 0.25");
    let expected_25_x = page_plot_x0 + 0.25 * plot_w;
    assert!(
        (s0_25_max as f32 - expected_25_x).abs() <= 1.5,
        "Series 0 at PlotBox 0.25 must stop near {expected_25_x}, got {s0_25_max}"
    );

    // 4. `progress: 0.75` with `PlotBox` vs `Target`:
    //    Under `PlotBox`, both series terminate at the exact same pixel column;
    //    under `Target`, Series 1 starts further right so its local 75% advances further right!
    let plot_75 = render_both_wipe(&mut session, 0.75, WipeBounds::PlotBox);
    let (_, p75_s0_max) = x_span(&plot_75, &is_blue).expect("Series 0 visible at PlotBox 0.75");
    let (_, p75_s1_max) = x_span(&plot_75, &is_green).expect("Series 1 visible at PlotBox 0.75");
    assert_eq!(
        p75_s0_max, p75_s1_max,
        "PlotBox wipe at 0.75 must terminate Series 0 and Series 1 at the exact same pixel column"
    );

    let target_75 = render_both_wipe(&mut session, 0.75, WipeBounds::Target);
    let (_, t75_s0_max) = x_span(&target_75, &is_blue).expect("Series 0 visible at Target 0.75");
    let (_, t75_s1_max) = x_span(&target_75, &is_green).expect("Series 1 visible at Target 0.75");
    assert!(
        t75_s1_max > t75_s0_max + 8,
        "Target wipe at 0.75 advances leading-zero Series 1 further right than Series 0 ({t75_s1_max} vs {t75_s0_max})"
    );

    // 5. Scenario 2: Mixed-tier `ChartRole::Data` (`PlotBox` 0.6) + leaf `Series 1` (`Target` 0.5)
    //    intersects both horizontal wipe half-spaces; omitted `bounds` JSON equals `WipeBounds::Target`.
    let mixed_json = json!({
        "overrides": [
            {
                "target": { "type": "chartRole", "id": "area", "role": "data" },
                "wipe": { "progress": 0.6, "bounds": "plotBox" }
            },
            {
                "target": { "type": "chart", "id": "area", "target": { "kind": "series", "seriesIndex": 1 }, "part": "shape" },
                "wipe": { "progress": 0.5 }
            },
            {
                "target": { "type": "chart", "id": "area", "target": { "kind": "series", "seriesIndex": 1 }, "part": "stroke" },
                "wipe": { "progress": 0.5 }
            }
        ]
    });
    let mixed_from_json: FrameState = serde_json::from_value(mixed_json).unwrap();
    let mixed_explicit = FrameState {
        overrides: vec![
            TargetOverride {
                wipe: Some(WipeReveal {
                    progress: 0.6,
                    bounds: WipeBounds::PlotBox,
                }),
                ..ov(FrameTarget::ChartRole {
                    id: "area".to_owned(),
                    role: ChartRole::Data,
                })
            },
            TargetOverride {
                wipe: Some(WipeReveal {
                    progress: 0.5,
                    bounds: WipeBounds::Target,
                }),
                ..ov(s1_shape.clone())
            },
            TargetOverride {
                wipe: Some(WipeReveal {
                    progress: 0.5,
                    bounds: WipeBounds::Target,
                }),
                ..ov(s1_stroke.clone())
            },
        ],
        ..Default::default()
    };
    assert_eq!(mixed_from_json, mixed_explicit);
    let mixed_frame = session.render_frame(&p1(), Some(&mixed_from_json)).unwrap();
    let plot_60_only = session
        .render_frame(
            &p1(),
            Some(&FrameState {
                overrides: vec![TargetOverride {
                    wipe: Some(WipeReveal {
                        progress: 0.6,
                        bounds: WipeBounds::PlotBox,
                    }),
                    ..ov(FrameTarget::ChartRole {
                        id: "area".to_owned(),
                        role: ChartRole::Data,
                    })
                }],
                ..Default::default()
            }),
        )
        .unwrap();
    let s1_target_50_only = session
        .render_frame(
            &p1(),
            Some(&FrameState {
                overrides: vec![
                    TargetOverride {
                        wipe: Some(WipeReveal {
                            progress: 0.5,
                            bounds: WipeBounds::Target,
                        }),
                        ..ov(s1_shape.clone())
                    },
                    TargetOverride {
                        wipe: Some(WipeReveal {
                            progress: 0.5,
                            bounds: WipeBounds::Target,
                        }),
                        ..ov(s1_stroke.clone())
                    },
                ],
                ..Default::default()
            }),
        )
        .unwrap();

    let (_, s1_plot60_max) = x_span(&plot_60_only, &is_green).expect("S1 visible at plotBox 0.6");
    let (_, s1_target50_max) =
        x_span(&s1_target_50_only, &is_green).expect("S1 visible at target 0.5");
    let (_, s1_mixed_max) = x_span(&mixed_frame, &is_green).expect("S1 visible in mixed wipe");
    // Here PlotBox 0.6 is strictly left of Target 0.5 on Series 1 (since Series 1 starts at 1/3 of plot_w):
    // plot_x0 + 0.6 * plot_w < (plot_x0 + 0.33 * plot_w) + 0.5 * (0.67 * plot_w) = plot_x0 + 0.67 * plot_w.
    assert!(s1_plot60_max < s1_target50_max);
    assert_eq!(
        s1_mixed_max,
        s1_plot60_max.min(s1_target50_max),
        "mixed PlotBox + Target wipe must clamp to min right edge"
    );

    // Also test the opposite dominance: PlotBox 0.85 + Target 0.25 on Series 1 -> Target 0.25 wins!
    let mixed_target_wins = session
        .render_frame(
            &p1(),
            Some(&FrameState {
                overrides: vec![
                    TargetOverride {
                        wipe: Some(WipeReveal {
                            progress: 0.85,
                            bounds: WipeBounds::PlotBox,
                        }),
                        ..ov(FrameTarget::ChartRole {
                            id: "area".to_owned(),
                            role: ChartRole::Data,
                        })
                    },
                    TargetOverride {
                        wipe: Some(WipeReveal {
                            progress: 0.25,
                            bounds: WipeBounds::Target,
                        }),
                        ..ov(s1_shape.clone())
                    },
                    TargetOverride {
                        wipe: Some(WipeReveal {
                            progress: 0.25,
                            bounds: WipeBounds::Target,
                        }),
                        ..ov(s1_stroke.clone())
                    },
                ],
                ..Default::default()
            }),
        )
        .unwrap();
    let s1_target25_only = session
        .render_frame(
            &p1(),
            Some(&FrameState {
                overrides: vec![
                    TargetOverride {
                        wipe: Some(WipeReveal {
                            progress: 0.25,
                            bounds: WipeBounds::Target,
                        }),
                        ..ov(s1_shape)
                    },
                    TargetOverride {
                        wipe: Some(WipeReveal {
                            progress: 0.25,
                            bounds: WipeBounds::Target,
                        }),
                        ..ov(s1_stroke)
                    },
                ],
                ..Default::default()
            }),
        )
        .unwrap();
    let (_, s1_t25_max) = x_span(&s1_target25_only, &is_green).expect("S1 visible at target 0.25");
    let (_, s1_twins_max) =
        x_span(&mixed_target_wins, &is_green).expect("S1 visible when target wins");
    assert_eq!(s1_twins_max, s1_t25_max);
    let (_, s0_plot85_max) =
        x_span(&mixed_target_wins, &is_blue).expect("S0 visible at plotBox 0.85");
    assert!(
        s0_plot85_max > s1_twins_max + 20,
        "Series 0 follows PlotBox 0.85 while Series 1 is clamped by Target 0.25"
    );
}

#[cfg(feature = "raster")]
#[test]
fn camera_resting_identity_uniform_zoom_cache_reuse_and_mediabox_clip() {
    let fonts = default_latin_fonts();
    let mut images = ImageAssets::new();
    let jpeg_bytes = make_asymmetric_jpeg(JpegColorMode::Rgb, TiffByteOrder::Little, 1);
    images.insert("photo", jpeg_bytes);
    #[cfg(feature = "svg")]
    {
        let svg_bytes = br##"<svg xmlns="http://www.w3.org/2000/svg" width="40" height="40" viewBox="0 0 40 40"><rect x="4" y="4" width="32" height="32" fill="#059669"/><circle cx="20" cy="20" r="10" fill="#ffffff"/></svg>"##;
        images.insert("icon", svg_bytes.to_vec());
    }

    let row_children = vec![
        json!({
            "size": { "type": "auto" },
            "node": {
                "type": "box",
                "id": "red-card",
                "width": 60.0,
                "height": 40.0,
                "fill": { "type": "solid", "color": "#dc2626" },
                "child": {
                    "type": "text",
                    "id": "card-txt",
                    "textStyle": "body",
                    "runs": [{ "type": "text", "text": "Zoom" }]
                }
            }
        }),
        json!({
            "size": { "type": "auto" },
            "node": {
                "type": "box",
                "id": "photo-box",
                "width": 48.0,
                "height": 36.0,
                "child": { "type": "image", "key": "photo", "fit": "cover" }
            }
        }),
        #[cfg(feature = "svg")]
        json!({
            "size": { "type": "auto" },
            "node": {
                "type": "box",
                "id": "svg-box",
                "width": 40.0,
                "height": 40.0,
                "child": { "type": "image", "key": "icon", "fit": "contain" }
            }
        }),
    ];

    let chart_and_table_row = json!({
        "type": "row",
        "gap": 12.0,
        "children": [
            {
                "size": { "type": "auto" },
                "node": {
                    "type": "box",
                    "width": 160.0,
                    "height": 110.0,
                    "child": {
                        "type": "chart",
                        "id": "bars",
                        "spec": {
                            "type": "timelineBars",
                            "categories": ["Q1", "Q2"],
                            "values": [30.0, 70.0]
                        }
                    }
                }
            },
            {
                "size": { "type": "auto" },
                "node": {
                    "type": "table",
                    "id": "tbl",
                    "tableStyle": "grid",
                    "columns": [{ "width": { "type": "pt", "value": 100.0 } }],
                    "headers": [{ "cells": [{ "runs": [{ "type": "text", "text": "Col" }] }] }],
                    "rows": [{ "cells": [{ "runs": [{ "type": "text", "text": "Val" }] }] }]
                }
            }
        ]
    });

    let spec = json!({
        "defaultPageSize": { "width": 400.0, "height": 225.0 },
        "themes": chart_themes(),
        "defaultTheme": "light",
        "pages": [{
            "type": "page",
            "id": "p1",
            "root": {
                "type": "box",
                "padding": { "top": 20.0, "right": 20.0, "bottom": 20.0, "left": 20.0 },
                "child": {
                    "type": "stack",
                    "gap": 12.0,
                    "children": [
                        {
                            "node": {
                                "type": "row",
                                "gap": 12.0,
                                "children": row_children
                            }
                        },
                        {
                            "node": chart_and_table_row
                        }
                    ]
                }
            }
        }]
    });
    let compiled = compile(&spec.to_string(), &fonts, &images).unwrap();
    assert!(!compiled.has_errors(), "{:?}", compiled.diagnostics());
    let mut session = compiled
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.0 },
        })
        .unwrap();

    // 1. Resting fast-path byte identity for full-page camera.
    let resting = session.render_frame(&p1(), None).unwrap();
    let resting_png = session.render_png(&p1(), None).unwrap();
    let full_cam = FrameState {
        camera: Some(CameraSpec {
            rect: CameraRect {
                x: 0.0,
                y: 0.0,
                width: 400.0,
                height: 225.0,
            },
        }),
        ..FrameState::default()
    };
    assert_eq!(
        session.render_frame(&p1(), Some(&full_cam)).unwrap(),
        resting
    );
    assert_eq!(
        session.render_png(&p1(), Some(&full_cam)).unwrap(),
        resting_png
    );
    let base_glyph_instances = session.cache_stats().0;
    assert!(base_glyph_instances > 0);

    // 2. Uniform 2x zoom scales `red-card` (20..80, 20..60) -> (40..160, 40..120) uniformly (sx == sy)
    //    and zooms EmphasisBox in camera space without churning GlyphOutlineCache instances.
    let is_red = |p: [u8; 4]| p[0] > 180 && p[1] < 80 && p[2] < 80;
    let is_amber = |p: [u8; 4]| p[0] > 220 && p[1] > 130 && p[1] < 190 && p[2] < 40;
    let resting_red = count_color_in_rect(&resting, 0, 0, 400, 225, is_red);

    let zoom_2x = FrameState {
        emphasis_boxes: vec![EmphasisBox {
            region: EmphasisBoxRegion::Target {
                target: FrameTarget::Node {
                    id: "red-card".to_owned(),
                },
            },
            style: EmphasisStyle::Box,
            stroke_color: Some("#f59e0b".to_owned()),
            stroke_width: 2.0,
            fill_color: None,
            fill_blend: EmphasisFillBlend::Auto,
            padding: 4.0,
            radius: 0.0,
            progress: 1.0,
            opacity: 1.0,
        }],
        camera: Some(CameraSpec {
            rect: CameraRect {
                x: 0.0,
                y: 0.0,
                width: 200.0,
                height: 112.5,
            },
        }),
        ..FrameState::default()
    };
    let f2x = session.render_frame(&p1(), Some(&zoom_2x)).unwrap();
    assert_all_opaque(&f2x);
    // At 2x zoom from (0,0), red-card [20..80, 20..60] maps to [40..160, 40..120]: area ~4x.
    let zoomed_red = count_color_in_rect(&f2x, 40, 40, 160, 120, is_red);
    assert!(
        zoomed_red > resting_red * 3,
        "2x zoomed red card pixel count ({zoomed_red}) must be ~4x resting ({resting_red})"
    );
    assert_eq!(
        count_color_in_rect(&f2x, 0, 0, 38, 225, is_red),
        0,
        "red card must shift right to x=40 under 2x zoom"
    );
    // EmphasisBox around red-card (padding 4 -> y=16 -> 2x y=32) zooms into camera space.
    assert!(
        count_color_in_rect(&f2x, 30, 30, 170, 36, is_amber) > 80,
        "EmphasisBox top edge must appear at camera-mapped y=32"
    );

    // Non-page-aspect sub-rect + high zoom scales must NOT churn GlyphOutlineCache instances.
    for rect in [
        CameraRect {
            x: 10.0,
            y: 10.0,
            width: 100.0,
            height: 112.5,
        },
        CameraRect {
            x: 15.0,
            y: 15.0,
            width: 50.0,
            height: 28.125,
        },
        CameraRect {
            x: 10.0,
            y: 10.0,
            width: 160.0,
            height: 90.0,
        },
    ] {
        let f = session
            .render_frame(
                &p1(),
                Some(&FrameState {
                    camera: Some(CameraSpec { rect }),
                    ..FrameState::default()
                }),
            )
            .unwrap();
        assert_all_opaque(&f);
    }
    assert_eq!(
        session.cache_stats().0,
        base_glyph_instances,
        "GlyphOutlineCache instance count must stay constant across zoom scales"
    );

    // 3. Unsnapped Pass-1 vertical motion: standalone text-only page (zero box fills/strokes)
    //    shifted by two 0.30px screen steps (total 0.60px < 1.0px). At most one half-integer
    //    rounding boundary fits in 0.60px, so at least one adjacent pair would be identical if
    //    Pass-1 text baselines snapped to integer pixels.
    let text_only_spec = json!({
        "defaultPageSize": { "width": 200.0, "height": 100.0 },
        "themes": base_themes(),
        "defaultTheme": "light",
        "pages": [{
            "type": "page",
            "id": "p1",
            "root": {
                "type": "box",
                "padding": { "top": 30.0, "right": 20.0, "bottom": 20.0, "left": 20.0 },
                "child": {
                    "type": "text",
                    "textStyle": "heading",
                    "runs": [{ "type": "text", "text": "Subpixel Pan" }]
                }
            }
        }]
    });
    let text_only_compiled =
        compile(&text_only_spec.to_string(), &fonts, &ImageAssets::new()).unwrap();
    let mut text_only_sess = text_only_compiled
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.0 },
        })
        .unwrap();
    let render_text_pan = |sess: &mut crate::compiler::emit::RasterSession, y: f32| {
        sess.render_frame(
            &p1(),
            Some(&FrameState {
                camera: Some(CameraSpec {
                    rect: CameraRect {
                        x: 0.0,
                        y,
                        width: 100.0,
                        height: 50.0,
                    },
                }),
                ..FrameState::default()
            }),
        )
        .unwrap()
    };
    let pan_0 = render_text_pan(&mut text_only_sess, 10.0);
    let pan_1 = render_text_pan(&mut text_only_sess, 10.15);
    let pan_2 = render_text_pan(&mut text_only_sess, 10.30);
    let is_dark_ink = |p: [u8; 4]| p[0] < 100 && p[1] < 100 && p[2] < 100;
    assert!(
        count_color_in_rect(&pan_0, 0, 0, 200, 100, is_dark_ink) > 100,
        "text-only page must render visible glyph ink under 2x camera"
    );
    assert_ne!(
        pan_0.pixels(),
        pan_1.pixels(),
        "sub-pixel vertical camera pan (0.0 -> 0.30px) must shift glyph pixels without baseline snapping"
    );
    assert_ne!(
        pan_1.pixels(),
        pan_2.pixels(),
        "sub-pixel vertical camera pan (0.30 -> 0.60px) must shift glyph pixels without baseline snapping"
    );

    // 4. Fractional Scale MediaBox clip: 101x101pt at scale 1.5 -> placed 151.5px on 152px canvas.
    let frac_spec = json!({
        "defaultPageSize": { "width": 101.0, "height": 101.0 },
        "themes": base_themes(),
        "defaultTheme": "light",
        "pages": [{
            "type": "page",
            "id": "p1",
            "root": {
                "type": "box",
                "width": 101.0,
                "height": 101.0,
                "fill": { "type": "solid", "color": "#dc2626" }
            }
        }]
    });
    let frac_compiled = compile(&frac_spec.to_string(), &fonts, &ImageAssets::new()).unwrap();
    let mut frac_sess = frac_compiled
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.5 },
        })
        .unwrap();
    let frac_zoomed = frac_sess
        .render_frame(
            &p1(),
            Some(&FrameState {
                camera: Some(CameraSpec {
                    rect: CameraRect {
                        x: 0.0,
                        y: 0.0,
                        width: 50.5,
                        height: 50.5,
                    },
                }),
                ..FrameState::default()
            }),
        )
        .unwrap();
    assert_all_opaque(&frac_zoomed);
    assert_eq!((frac_zoomed.width(), frac_zoomed.height()), (152, 152));
    // Row 151 has 0.5px MediaBox coverage over white -> blended lighter than full interior red.
    let interior_px = px(&frac_zoomed, 75, 75);
    let edge_px = px(&frac_zoomed, 75, 151);
    assert_eq!(interior_px, [0xdc, 0x26, 0x26, 255]);
    assert!(
        edge_px[1] > interior_px[1] + 50,
        "fractional Scale right/bottom strip must clip to MediaBox instead of solid red bleed: {edge_px:?}"
    );

    // 5. Matted Canvas MediaBox clip & full-bleed expansion: 200x200pt page on 400x200 canvas
    //    (100px resting left/right mattes; 1.5x mid-zoom expands page to [50..350] with 50px mattes;
    //    2.0x full-bleed zoom fills [0..400] with zero mattes).
    let matte_spec = json!({
        "defaultPageSize": { "width": 200.0, "height": 200.0 },
        "themes": base_themes(),
        "defaultTheme": "light",
        "pages": [{
            "type": "page",
            "id": "p1",
            "fill": { "type": "solid", "color": "#10b981" },
            "root": {
                "type": "box",
                "width": 200.0,
                "height": 200.0,
                "fill": { "type": "solid", "color": "#dc2626" }
            }
        }]
    });
    let matte_compiled = compile(&matte_spec.to_string(), &fonts, &ImageAssets::new()).unwrap();
    let mut matte_sess = matte_compiled
        .raster_session(&RasterOptions {
            size: RasterSize::Canvas {
                width: 400,
                height: 200,
            },
        })
        .unwrap();
    let matte_mid_zoom = matte_sess
        .render_frame(
            &p1(),
            Some(&FrameState {
                camera: Some(CameraSpec {
                    rect: CameraRect {
                        x: 0.0,
                        y: 33.0,
                        width: 200.0,
                        height: 200.0 / 1.5,
                    },
                }),
                ..FrameState::default()
            }),
        )
        .unwrap();
    assert_all_opaque(&matte_mid_zoom);
    // At 1.5x zoom, page spans x=[50..350]; outer 50px mattes stay green, expanded interior is red.
    assert_eq!(px(&matte_mid_zoom, 20, 100), [0x10, 0xb9, 0x81, 255]);
    assert_eq!(px(&matte_mid_zoom, 380, 100), [0x10, 0xb9, 0x81, 255]);
    assert_eq!(px(&matte_mid_zoom, 75, 100), [0xdc, 0x26, 0x26, 255]);
    assert_eq!(px(&matte_mid_zoom, 325, 100), [0xdc, 0x26, 0x26, 255]);
    assert_eq!(px(&matte_mid_zoom, 200, 100), [0xdc, 0x26, 0x26, 255]);

    // At 2.0x zoom, page spans full [0..400] with zero left/right mattes.
    let matte_full_bleed = matte_sess
        .render_frame(
            &p1(),
            Some(&FrameState {
                camera: Some(CameraSpec {
                    rect: CameraRect {
                        x: 50.0,
                        y: 50.0,
                        width: 100.0,
                        height: 100.0,
                    },
                }),
                ..FrameState::default()
            }),
        )
        .unwrap();
    assert_all_opaque(&matte_full_bleed);
    assert_eq!(px(&matte_full_bleed, 10, 100), [0xdc, 0x26, 0x26, 255]);
    assert_eq!(px(&matte_full_bleed, 200, 100), [0xdc, 0x26, 0x26, 255]);
    assert_eq!(px(&matte_full_bleed, 390, 100), [0xdc, 0x26, 0x26, 255]);
}

#[cfg(feature = "raster")]
#[test]
fn camera_page_fill_linear_gradient_unmatted_matted_translucent_and_empty_root() {
    let fonts = default_latin_fonts();
    let make_grad_doc = |stops: Value, with_root: bool| {
        let mut page_obj = serde_json::Map::new();
        page_obj.insert("type".to_owned(), json!("page"));
        page_obj.insert("id".to_owned(), json!("p1"));
        page_obj.insert(
            "fill".to_owned(),
            json!({
                "type": "linearGradient",
                "start": { "x": 0.0, "y": 0.5 },
                "end": { "x": 1.0, "y": 0.5 },
                "stops": stops
            }),
        );
        if with_root {
            page_obj.insert(
                "root".to_owned(),
                json!({
                    "type": "box",
                    "width": 20.0,
                    "height": 20.0,
                    "fill": { "type": "solid", "color": "#111827" }
                }),
            );
        }
        let spec = json!({
            "defaultPageSize": { "width": 200.0, "height": 200.0 },
            "themes": base_themes(),
            "defaultTheme": "light",
            "pages": [Value::Object(page_obj)]
        });
        compile(&spec.to_string(), &fonts, &ImageAssets::new()).unwrap()
    };

    let right_half_cam = FrameState {
        camera: Some(CameraSpec {
            rect: CameraRect {
                x: 100.0,
                y: 0.0,
                width: 100.0,
                height: 100.0,
            },
        }),
        ..FrameState::default()
    };

    // 1. Opaque LinearGradient (black -> white): non-matted vs matted Canvas.
    let opaque_stops = json!([
        { "offset": 0.0, "color": "#000000" },
        { "offset": 1.0, "color": "#ffffff" }
    ]);
    let opaque_doc = make_grad_doc(opaque_stops, true);
    let mut unmatted = opaque_doc
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.0 },
        })
        .unwrap();
    let unmatted_zoomed = unmatted.render_frame(&p1(), Some(&right_half_cam)).unwrap();
    assert_all_opaque(&unmatted_zoomed);
    // Zoomed into right half [100..200]: x=0 should be ~128 gray, x=199 should be ~255 white.
    assert!((120..=136).contains(&px(&unmatted_zoomed, 1, 100)[0]));
    assert!(px(&unmatted_zoomed, 198, 100)[0] >= 250);

    // Mid-zoom camera (`1.5x` on 400x200 canvas -> page expands from [100..300] to [50..350],
    // leaving 50px resting left/right mattes while zooming the interior gradient).
    let mid_zoom_cam = FrameState {
        camera: Some(CameraSpec {
            rect: CameraRect {
                x: 0.0,
                y: 0.0,
                width: 200.0,
                height: 200.0 / 1.5,
            },
        }),
        ..FrameState::default()
    };

    let mut matted = opaque_doc
        .raster_session(&RasterOptions {
            size: RasterSize::Canvas {
                width: 400,
                height: 200,
            },
        })
        .unwrap();
    let matted_rest = matted.render_frame(&p1(), None).unwrap();
    let matted_zoomed = matted.render_frame(&p1(), Some(&mid_zoom_cam)).unwrap();
    assert_all_opaque(&matted_zoomed);
    // Outer mattes (x < 49 and x >= 351) stay identical to resting fill; expanded MediaBox [50..350] zooms.
    assert!(rect_pixels_equal(
        &matted_rest,
        &matted_zoomed,
        0,
        0,
        49,
        200
    ));
    assert!(rect_pixels_equal(
        &matted_rest,
        &matted_zoomed,
        351,
        0,
        400,
        200
    ));
    // Inside expanded [50..350], gradient spans black (x=50) -> mid-gray (x=200) -> white (x=350).
    assert!(px(&matted_zoomed, 52, 100)[0] <= 10);
    assert!((120..=136).contains(&px(&matted_zoomed, 200, 100)[0]));
    assert!(px(&matted_zoomed, 348, 100)[0] >= 248);

    // 2. Translucent LinearGradient (#ff000080 -> #0000ff80) on BOTH rooted and empty-root pages:
    //    must keep steady resting mattes AND avoid double-blending inside expanded MediaBox.
    let translucent_stops = json!([
        { "offset": 0.0, "color": "#ff000080" },
        { "offset": 1.0, "color": "#0000ff80" }
    ]);
    for with_root in [true, false] {
        let doc = make_grad_doc(translucent_stops.clone(), with_root);
        let mut s_ref = doc
            .raster_session(&RasterOptions {
                size: RasterSize::Scale { scale: 1.5 },
            })
            .unwrap();
        let ref_1_5x = s_ref.render_frame(&p1(), None).unwrap();

        let mut s_matted = doc
            .raster_session(&RasterOptions {
                size: RasterSize::Canvas {
                    width: 400,
                    height: 200,
                },
            })
            .unwrap();
        let rest_matted = s_matted.render_frame(&p1(), None).unwrap();
        let zoom_matted = s_matted.render_frame(&p1(), Some(&mid_zoom_cam)).unwrap();
        assert_all_opaque(&zoom_matted);

        // Outer 50px mattes remain steady resting gradient.
        assert!(rect_pixels_equal(&rest_matted, &zoom_matted, 0, 0, 49, 200));
        assert!(rect_pixels_equal(
            &rest_matted,
            &zoom_matted,
            351,
            0,
            400,
            200
        ));
        // Expanded [50..350] interior matches 1.5x unmatted gradient pixel-for-pixel (no double blend!).
        for sample_x in [5_u32, 75, 150, 225, 295] {
            assert_eq!(
                px(&zoom_matted, 50 + sample_x, 100),
                px(&ref_1_5x, sample_x, 100),
                "with_root={with_root} sample_x={sample_x}: translucent zoomed gradient must not double-blend"
            );
        }
    }
}

#[cfg(feature = "raster")]
#[test]
fn widescreen_portrait_camera_full_bleed_mid_zoom_gradient_and_transitions() {
    let fonts = default_latin_fonts();
    // Scenario 1 & 2: 612x792pt portrait Letter page on 1920x1080 (16:9) canvas with
    // a 548pt-wide exhibit box and LinearGradient Page.fill.
    let spec = json!({
        "defaultPageSize": { "width": 612.0, "height": 792.0 },
        "themes": base_themes(),
        "defaultTheme": "light",
        "pages": [
            {
                "type": "page",
                "id": "p1",
                "fill": {
                    "type": "linearGradient",
                    "start": { "x": 0.0, "y": 0.5 },
                    "end": { "x": 1.0, "y": 0.5 },
                    "stops": [
                        { "offset": 0.0, "color": "#dbeafe" },
                        { "offset": 1.0, "color": "#1e3a8a" }
                    ]
                },
                "root": {
                    "type": "box",
                    "padding": { "top": 240.0, "right": 32.0, "bottom": 32.0, "left": 32.0 },
                    "child": {
                        "type": "box",
                        "id": "exhibit",
                        "width": 548.0,
                        "height": 260.0,
                        "fill": { "type": "solid", "color": "#dc2626" }
                    }
                }
            },
            {
                "type": "page",
                "id": "p2",
                "fill": { "type": "solid", "color": "#10b981" }
            }
        ]
    });
    let compiled = compile(&spec.to_string(), &fonts, &ImageAssets::new()).unwrap();
    let mut session = compiled
        .raster_session(&RasterOptions {
            size: RasterSize::Canvas {
                width: 1920,
                height: 1080,
            },
        })
        .unwrap();

    // Scenario 1a: Resting zoom == 1.0 is bit-identical to None (pillarboxed on 1920x1080).
    let resting = session.render_frame(&p1(), None).unwrap();
    let resting_cam = session
        .render_frame(
            &p1(),
            Some(&FrameState {
                camera: Some(CameraSpec {
                    rect: CameraRect {
                        x: 0.0,
                        y: 0.0,
                        width: 612.0,
                        height: 792.0,
                    },
                }),
                ..FrameState::default()
            }),
        )
        .unwrap();
    assert_eq!(resting, resting_cam);

    // Scenario 1b: Zooming to padded 548pt-wide exhibit (~596x300pt) fills 1920px width edge-to-edge.
    let full_bleed = session
        .render_frame(
            &p1(),
            Some(&FrameState {
                camera: Some(CameraSpec {
                    rect: CameraRect {
                        x: 8.0,
                        y: 220.0,
                        width: 596.0,
                        height: 300.0,
                    },
                }),
                ..FrameState::default()
            }),
        )
        .unwrap();
    assert_all_opaque(&full_bleed);
    // Exhibit occupies x=[32..580] -> at eff_scale = 1920/596 ≈ 3.221, view_x = 8:
    // screen X = (32 - 8) * 3.221 ≈ 77px .. (580 - 8) * 3.221 ≈ 1843px (far outside resting [543..1377]).
    assert_eq!(px(&full_bleed, 120, 540), [0xdc, 0x26, 0x26, 255]);
    assert_eq!(px(&full_bleed, 960, 540), [0xdc, 0x26, 0x26, 255]);
    assert_eq!(px(&full_bleed, 1800, 540), [0xdc, 0x26, 0x26, 255]);

    // Scenario 2: Mid-zoom 1.5x (`~1252x1080px` centered at x=[334..1586]) clips page ink,
    // zoomed gradient, spotlight wash, and emphasis boxes cleanly while outer mattes stay steady.
    let mid_cam = CameraSpec {
        rect: CameraRect {
            x: 0.0,
            y: 132.0,
            width: 612.0,
            height: 528.0,
        },
    };
    let mid_zoom = session
        .render_frame(
            &p1(),
            Some(&FrameState {
                emphasis_boxes: vec![EmphasisBox {
                    region: EmphasisBoxRegion::Rect {
                        x: -20.0,
                        y: 200.0,
                        width: 652.0,
                        height: 100.0,
                    },
                    style: EmphasisStyle::Wash,
                    stroke_color: None,
                    stroke_width: 2.0,
                    fill_color: Some("#f59e0b80".to_owned()),
                    fill_blend: EmphasisFillBlend::SourceOver,
                    padding: 0.0,
                    radius: 0.0,
                    progress: 1.0,
                    opacity: 1.0,
                }],
                spotlight: Some(SpotlightSpec {
                    cutouts: vec![SpotlightCutout {
                        region: EmphasisBoxRegion::Target {
                            target: FrameTarget::Node {
                                id: "exhibit".to_owned(),
                            },
                        },
                        padding: 0.0,
                        radius: 0.0,
                        weight: 1.0,
                    }],
                    dim_opacity: 0.3,
                    opacity: 1.0,
                }),
                camera: Some(mid_cam),
                ..FrameState::default()
            }),
        )
        .unwrap();
    assert_all_opaque(&mid_zoom);
    // Outer mattes (x < 330 and x > 1590) match resting gradient pixel-for-pixel.
    assert!(rect_pixels_equal(&resting, &mid_zoom, 0, 0, 330, 1080));
    assert!(rect_pixels_equal(&resting, &mid_zoom, 1590, 0, 1920, 1080));
    // Expanded page interior beyond resting pillarbox [543..1377] shows exhibit red at x=450 & x=1470.
    // At 1.5x (eff_scale=2.04545, view_x=-163.33, view_y=132): exhibit x=[32..580] -> [399..1520],
    // y=[240..500] -> [221..753].
    assert_eq!(px(&mid_zoom, 450, 500), [0xdc, 0x26, 0x26, 255]);
    assert_eq!(px(&mid_zoom, 1470, 500), [0xdc, 0x26, 0x26, 255]);

    // Scenario 3: Transition with active widescreen camera endpoint validates against resolved
    // canvas viewport dims and preserves boundary exactness.
    let from_state = FrameState {
        camera: Some(CameraSpec {
            rect: CameraRect {
                x: 8.0,
                y: 220.0,
                width: 596.0,
                height: 300.0,
            },
        }),
        ..FrameState::default()
    };
    let t0 = session
        .render_transition(
            &p1(),
            &p2(),
            &TransitionSpec {
                kind: TransitionKind::Fade {},
                progress: 0.0,
                from_state: Some(from_state.clone()),
                to_state: None,
            },
        )
        .unwrap();
    assert_eq!(t0, full_bleed);

    // Invalid endpoint FrameState in transition still reports InvalidFrameState BEFORE mismatched-size RasterEmitFailed.
    let mixed_spec = json!({
        "defaultPageSize": { "width": 320.0, "height": 180.0 },
        "themes": base_themes(),
        "defaultTheme": "light",
        "pages": [
            { "type": "page", "id": "a" },
            { "type": "page", "id": "b", "size": { "width": 400.0, "height": 200.0 } }
        ]
    });
    let mixed_doc = compile(&mixed_spec.to_string(), &fonts, &ImageAssets::new()).unwrap();
    let mut mixed_sess = mixed_doc
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.0 },
        })
        .unwrap();
    let bad_t = TransitionSpec {
        kind: TransitionKind::Fade {},
        progress: 0.5,
        from_state: Some(FrameState {
            camera: Some(CameraSpec {
                rect: CameraRect {
                    x: -5.0,
                    y: 0.0,
                    width: 100.0,
                    height: 100.0,
                },
            }),
            ..FrameState::default()
        }),
        to_state: None,
    };
    assert_eq!(
        mixed_sess
            .render_transition(&p1(), &p2(), &bad_t)
            .unwrap_err()
            .code(),
        ErrorCode::InvalidFrameState
    );
}

#[test]
fn emit_png_and_emit_frame_reject_invalid_options_and_emit_blocked() {
    let latin = default_latin_fonts();
    let images = ImageAssets::new();
    let clean_spec = json!({
        "defaultPageSize": { "width": 100.0, "height": 40.0 },
        "themes": base_themes(),
        "defaultTheme": "light",
        "pages": [{
            "type": "page",
            "id": "p1",
            "root": { "type": "box", "id": "ok-box", "width": 50.0, "height": 20.0 }
        }]
    });
    let clean_doc = compile(&clean_spec.to_string(), &latin, &images).unwrap();
    assert!(!clean_doc.has_errors());

    #[cfg(not(feature = "raster"))]
    {
        assert_eq!(
            clean_doc
                .emit_png(&p1(), &RasterOptions::default())
                .unwrap_err()
                .code(),
            ErrorCode::RasterEmitFailed
        );
        assert_eq!(
            clean_doc
                .emit_frame(&p1(), &RasterOptions::default())
                .unwrap_err()
                .code(),
            ErrorCode::RasterEmitFailed
        );
    }

    #[cfg(feature = "raster")]
    {
        let bad_opts = RasterOptions {
            size: RasterSize::Scale { scale: 0.0 },
        };
        assert_eq!(
            clean_doc.emit_png(&p1(), &bad_opts).unwrap_err().code(),
            ErrorCode::InvalidRasterOptions
        );
        assert_eq!(
            clean_doc.emit_frame(&p1(), &bad_opts).unwrap_err().code(),
            ErrorCode::InvalidRasterOptions
        );

        let blocked_spec = json!({
            "defaultPageSize": { "width": 100.0, "height": 40.0 },
            "themes": base_themes(),
            "defaultTheme": "light",
            "pages": [{
                "type": "page",
                "id": "p1",
                "root": { "type": "box", "width": 100.0, "height": 80.0 }
            }]
        });
        let blocked_doc = compile(&blocked_spec.to_string(), &latin, &images).unwrap();
        assert!(blocked_doc.has_errors());
        let ok_opts = RasterOptions {
            size: RasterSize::Scale { scale: 1.0 },
        };
        assert_eq!(
            blocked_doc.emit_png(&p1(), &ok_opts).unwrap_err().code(),
            ErrorCode::EmitBlocked
        );
        assert_eq!(
            blocked_doc.emit_frame(&p1(), &ok_opts).unwrap_err().code(),
            ErrorCode::EmitBlocked
        );
    }
}

#[cfg(feature = "raster")]
#[test]
fn spotlight_wash_fills_overlaps_crossfade_zoom_matte_zorder_resting_and_errors() {
    let fonts = default_latin_fonts();
    let images = ImageAssets::new();

    let make_doc = |page_fill: Option<Value>| {
        let mut p1_obj = serde_json::Map::new();
        p1_obj.insert("type".to_owned(), json!("page"));
        p1_obj.insert("id".to_owned(), json!("p1"));
        if let Some(fill) = page_fill {
            p1_obj.insert("fill".to_owned(), fill);
        }
        p1_obj.insert(
            "root".to_owned(),
            json!({
                "type": "layer",
                "children": [
                    {
                        "inset": { "top": 20.0, "right": 0.0, "bottom": 0.0, "left": 20.0 },
                        "node": {
                            "type": "box",
                            "id": "card-a",
                            "width": 100.0,
                            "height": 80.0,
                            "fill": { "type": "solid", "color": "#dc2626" }
                        }
                    },
                    {
                        "inset": { "top": 40.0, "right": 0.0, "bottom": 0.0, "left": 80.0 },
                        "node": {
                            "type": "box",
                            "id": "card-b",
                            "width": 100.0,
                            "height": 80.0,
                            "fill": { "type": "solid", "color": "#2563eb" }
                        }
                    },
                    {
                        "inset": { "top": 120.0, "right": 0.0, "bottom": 0.0, "left": 240.0 },
                        "node": {
                            "type": "box",
                            "id": "card-c",
                            "width": 120.0,
                            "height": 80.0,
                            "fill": { "type": "solid", "color": "#111827" }
                        }
                    }
                ]
            }),
        );
        let spec = json!({
            "defaultPageSize": { "width": 400.0, "height": 225.0 },
            "themes": base_themes(),
            "defaultTheme": "light",
            "pages": [
                Value::Object(p1_obj),
                {
                    "type": "page",
                    "id": "p2",
                    "fill": { "type": "solid", "color": "#0f172a" },
                    "root": { "type": "box", "width": 400.0, "height": 225.0 }
                }
            ]
        });
        compile(&spec.to_string(), &fonts, &images).unwrap()
    };

    // 1. Page.fill: None (white wash), resting fast path, single cutout, overlapping cutouts,
    //    weighted cross-fade, EmphasisBox z-order, and invalid state non-corruption.
    let doc_none = make_doc(None);
    let mut sess = doc_none
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.0 },
        })
        .unwrap();
    let resting = sess.render_frame(&p1(), None).unwrap();
    let resting_png = sess.render_png(&p1(), None).unwrap();

    // Resting identity: opacity == 0.0 and dim_opacity == 1.0 match resting frame bit-for-bit.
    for resting_spot in [
        SpotlightSpec {
            cutouts: vec![SpotlightCutout {
                region: EmphasisBoxRegion::Target {
                    target: FrameTarget::Node {
                        id: "card-a".to_owned(),
                    },
                },
                padding: 4.0,
                radius: 4.0,
                weight: 1.0,
            }],
            dim_opacity: 0.25,
            opacity: 0.0,
        },
        SpotlightSpec {
            cutouts: vec![SpotlightCutout {
                region: EmphasisBoxRegion::Target {
                    target: FrameTarget::Node {
                        id: "card-a".to_owned(),
                    },
                },
                padding: 4.0,
                radius: 4.0,
                weight: 1.0,
            }],
            dim_opacity: 1.0,
            opacity: 1.0,
        },
    ] {
        let state = FrameState {
            spotlight: Some(resting_spot),
            ..FrameState::default()
        };
        assert_eq!(sess.render_frame(&p1(), Some(&state)).unwrap(), resting);
        assert_eq!(sess.render_png(&p1(), Some(&state)).unwrap(), resting_png);
    }

    // Single cutout on card-a (dim_opacity = 0.25, opacity = 1.0): card-a stays exact resting,
    // card-c blends 75% toward #FFFFFF (dark #111827 -> lightened).
    let single_spot = FrameState {
        spotlight: Some(SpotlightSpec {
            cutouts: vec![SpotlightCutout {
                region: EmphasisBoxRegion::Target {
                    target: FrameTarget::Node {
                        id: "card-a".to_owned(),
                    },
                },
                padding: 0.0,
                radius: 0.0,
                weight: 1.0,
            }],
            dim_opacity: 0.25,
            opacity: 1.0,
        }),
        ..FrameState::default()
    };
    let f_single = sess.render_frame(&p1(), Some(&single_spot)).unwrap();
    assert_all_opaque(&f_single);
    assert_eq!(px(&f_single, 50, 50), px(&resting, 50, 50)); // inside card-a
    // Outside cutout: card-c (#111827 = 17, 24, 39) blended 75% toward 255 -> ~(195, 197, 201)
    let c_dim = px(&f_single, 300, 160);
    assert!(
        (190..=202).contains(&c_dim[0])
            && (192..=204).contains(&c_dim[1])
            && (196..=208).contains(&c_dim[2]),
        "expected card-c dimmed ~75% toward white, got {c_dim:?}"
    );

    // Overlapping cutouts (card-a & card-b both weight=1.0): shared overlap [80..120, 40..100]
    // stays 100% resting brightness (zero EvenOdd inversion hole).
    let overlap_spot = FrameState {
        spotlight: Some(SpotlightSpec {
            cutouts: vec![
                SpotlightCutout {
                    region: EmphasisBoxRegion::Target {
                        target: FrameTarget::Node {
                            id: "card-a".to_owned(),
                        },
                    },
                    padding: 0.0,
                    radius: 0.0,
                    weight: 1.0,
                },
                SpotlightCutout {
                    region: EmphasisBoxRegion::Target {
                        target: FrameTarget::Node {
                            id: "card-b".to_owned(),
                        },
                    },
                    padding: 0.0,
                    radius: 0.0,
                    weight: 1.0,
                },
            ],
            dim_opacity: 0.25,
            opacity: 1.0,
        }),
        ..FrameState::default()
    };
    let f_overlap = sess.render_frame(&p1(), Some(&overlap_spot)).unwrap();
    assert_all_opaque(&f_overlap);
    assert_eq!(px(&f_overlap, 50, 50), px(&resting, 50, 50)); // card-a only
    assert_eq!(px(&f_overlap, 150, 80), px(&resting, 150, 80)); // card-b only
    assert_eq!(px(&f_overlap, 100, 70), px(&resting, 100, 70)); // A ∩ B overlap
    assert_eq!(px(&f_overlap, 300, 160), c_dim); // outside dimmed identically

    // Weighted cross-fade (A weight=0.5, B weight=0.5):
    // - Outside stays at full dim `c_dim` (zero flash)
    // - Shared overlap A ∩ B stays 100% resting (0.5 + 0.5 = 1.0 saturating)
    // - Exclusive A \ B and B \ A sit halfway between resting and dimmed!
    let xfade_spot = FrameState {
        spotlight: Some(SpotlightSpec {
            cutouts: vec![
                SpotlightCutout {
                    region: EmphasisBoxRegion::Target {
                        target: FrameTarget::Node {
                            id: "card-a".to_owned(),
                        },
                    },
                    padding: 0.0,
                    radius: 0.0,
                    weight: 0.5,
                },
                SpotlightCutout {
                    region: EmphasisBoxRegion::Target {
                        target: FrameTarget::Node {
                            id: "card-b".to_owned(),
                        },
                    },
                    padding: 0.0,
                    radius: 0.0,
                    weight: 0.5,
                },
            ],
            dim_opacity: 0.25,
            opacity: 1.0,
        }),
        ..FrameState::default()
    };
    let f_xfade = sess.render_frame(&p1(), Some(&xfade_spot)).unwrap();
    assert_all_opaque(&f_xfade);
    assert_eq!(px(&f_xfade, 300, 160), c_dim); // ambient unchanged
    assert_eq!(px(&f_xfade, 100, 70), px(&resting, 100, 70)); // A ∩ B stays 100% clear
    let a_half = px(&f_xfade, 50, 50);
    let a_rest = px(&resting, 50, 50);
    assert!(
        a_half[1] > a_rest[1] + 50 && a_half[1] < 200,
        "A \\ B should be partially dimmed during cross-fade: rest={a_rest:?}, half={a_half:?}"
    );

    // Paint z-order: EmphasisBox above dimmed surroundings stays full-saturation crisp.
    let z_order_state = FrameState {
        spotlight: Some(SpotlightSpec {
            cutouts: vec![SpotlightCutout {
                region: EmphasisBoxRegion::Target {
                    target: FrameTarget::Node {
                        id: "card-a".to_owned(),
                    },
                },
                padding: 0.0,
                radius: 0.0,
                weight: 1.0,
            }],
            dim_opacity: 0.2,
            opacity: 1.0,
        }),
        emphasis_boxes: vec![EmphasisBox {
            region: EmphasisBoxRegion::Target {
                target: FrameTarget::Node {
                    id: "card-c".to_owned(),
                },
            },
            style: EmphasisStyle::Box,
            stroke_color: Some("#f59e0b".to_owned()),
            stroke_width: 4.0,
            fill_color: None,
            fill_blend: EmphasisFillBlend::Auto,
            padding: 0.0,
            radius: 0.0,
            progress: 1.0,
            opacity: 1.0,
        }],
        ..FrameState::default()
    };
    let f_z = sess.render_frame(&p1(), Some(&z_order_state)).unwrap();
    assert_all_opaque(&f_z);
    // Top stroke of EmphasisBox on card-c sits at x=240..360, y=120 -> crisp #f59e0b above wash.
    assert_eq!(px(&f_z, 300, 120), [0xf5, 0x9e, 0x0b, 255]);

    // Invalid spotlight returns InvalidFrameState without mutating pixmap.
    let bad_spot = FrameState {
        spotlight: Some(SpotlightSpec {
            cutouts: vec![],
            dim_opacity: 0.25,
            opacity: 1.0,
        }),
        ..FrameState::default()
    };
    assert_eq!(
        sess.render_frame(&p1(), Some(&bad_spot))
            .unwrap_err()
            .code(),
        ErrorCode::InvalidFrameState
    );
    assert_eq!(sess.render_frame(&p1(), None).unwrap(), resting);

    // 2. Dark solid Page.fill (#0f172a): outside dims toward #0f172a, not white!
    let doc_dark = make_doc(Some(json!({ "type": "solid", "color": "#0f172a" })));
    let mut sess_dark = doc_dark
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.0 },
        })
        .unwrap();
    let dark_rest = sess_dark.render_frame(&p1(), None).unwrap();
    let dark_spot = sess_dark
        .render_frame(
            &p1(),
            Some(&FrameState {
                spotlight: Some(SpotlightSpec {
                    cutouts: vec![SpotlightCutout {
                        region: EmphasisBoxRegion::Target {
                            target: FrameTarget::Node {
                                id: "card-b".to_owned(),
                            },
                        },
                        padding: 0.0,
                        radius: 0.0,
                        weight: 1.0,
                    }],
                    dim_opacity: 0.0,
                    opacity: 1.0,
                }),
                ..FrameState::default()
            }),
        )
        .unwrap();
    assert_eq!(px(&dark_spot, 150, 80), px(&dark_rest, 150, 80));
    assert_eq!(px(&dark_spot, 50, 50), [0x0f, 0x17, 0x2a, 255]);

    // 3. Semi-transparent solid Page.fill (#2563eb80 over #ffffff): dim_opacity=0 matches bare canvas!
    let doc_trans = make_doc(Some(json!({ "type": "solid", "color": "#2563eb80" })));
    let mut sess_trans = doc_trans
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.0 },
        })
        .unwrap();
    let trans_rest = sess_trans.render_frame(&p1(), None).unwrap();
    let bare_bg = px(&trans_rest, 5, 5);
    let trans_spot = sess_trans
        .render_frame(
            &p1(),
            Some(&FrameState {
                spotlight: Some(SpotlightSpec {
                    cutouts: vec![SpotlightCutout {
                        region: EmphasisBoxRegion::Rect {
                            x: 20.0,
                            y: 20.0,
                            width: 100.0,
                            height: 80.0,
                        },
                        padding: 0.0,
                        radius: 0.0,
                        weight: 1.0,
                    }],
                    dim_opacity: 0.0,
                    opacity: 1.0,
                }),
                ..FrameState::default()
            }),
        )
        .unwrap();
    assert_eq!(px(&trans_spot, 50, 50), px(&trans_rest, 50, 50));
    assert_eq!(px(&trans_spot, 300, 160), bare_bg);

    // 4. LinearGradient Page.fill under CameraSpec mid-zoom + matted Canvas MediaBox clip:
    //    - Mattes outside expanded MediaBox stay untouched
    //    - Cutout maps through Pass-1 camera transform
    //    - Outside wash matches zoomed gradient (dim_opacity = 0 matches bare zoomed gradient)
    let doc_grad = make_doc(Some(json!({
        "type": "linearGradient",
        "start": { "x": 0.0, "y": 0.5 },
        "end": { "x": 1.0, "y": 0.5 },
        "stops": [
            { "offset": 0.0, "color": "#10b98180" },
            { "offset": 1.0, "color": "#1d4ed880" }
        ]
    })));
    let mut sess_grad = doc_grad
        .raster_session(&RasterOptions {
            size: RasterSize::Canvas {
                width: 600,
                height: 225,
            },
        })
        .unwrap();
    // 400x225pt placed at resting x=[100..500], y=[0..225]; at 1.25x zoom expands to x=[50..550]
    // with 50px left/right mattes.
    let grad_rest = sess_grad.render_frame(&p1(), None).unwrap();
    let cam_mid = CameraSpec {
        rect: CameraRect {
            x: 0.0,
            y: 0.0,
            width: 400.0,
            height: 180.0,
        },
    };
    let cam_2x = CameraSpec {
        rect: CameraRect {
            x: 0.0,
            y: 0.0,
            width: 200.0,
            height: 112.5,
        },
    };
    let grad_zoomed_no_spot = sess_grad
        .render_frame(
            &p1(),
            Some(&FrameState {
                camera: Some(cam_mid),
                ..FrameState::default()
            }),
        )
        .unwrap();
    let grad_zoomed_spot = sess_grad
        .render_frame(
            &p1(),
            Some(&FrameState {
                spotlight: Some(SpotlightSpec {
                    cutouts: vec![SpotlightCutout {
                        region: EmphasisBoxRegion::Target {
                            target: FrameTarget::Node {
                                id: "card-a".to_owned(),
                            },
                        },
                        padding: 0.0,
                        radius: 0.0,
                        weight: 1.0,
                    }],
                    dim_opacity: 0.0,
                    opacity: 1.0,
                }),
                camera: Some(cam_mid),
                ..FrameState::default()
            }),
        )
        .unwrap();
    assert_all_opaque(&grad_zoomed_spot);
    // Outer 50px mattes unchanged from resting gradient.
    assert!(rect_pixels_equal(
        &grad_rest,
        &grad_zoomed_spot,
        0,
        0,
        49,
        225
    ));
    assert!(rect_pixels_equal(
        &grad_rest,
        &grad_zoomed_spot,
        551,
        0,
        600,
        225
    ));
    // Zoomed card-a [20..120, 20..100] at 1.25x maps to canvas x=[75..200], y=[25..125].
    assert_eq!(
        px(&grad_zoomed_spot, 130, 75),
        px(&grad_zoomed_no_spot, 130, 75)
    );
    // Outside card-a inside MediaBox: card-b exclusive area [120..180, 40..100] -> canvas [200..275, 50..125]
    // washes completely to the zoomed gradient color at that exact X (matching bare zoomed gradient at y=5).
    let expected_grad_at_240 = px(&grad_zoomed_no_spot, 240, 5);
    assert_eq!(px(&grad_zoomed_spot, 240, 80), expected_grad_at_240);

    // 5. Cross-page transition with camera + spotlight from_state (`Fade` and `Slide`).
    let from_state = FrameState {
        spotlight: Some(SpotlightSpec {
            cutouts: vec![SpotlightCutout {
                region: EmphasisBoxRegion::Target {
                    target: FrameTarget::Node {
                        id: "card-a".to_owned(),
                    },
                },
                padding: 4.0,
                radius: 4.0,
                weight: 1.0,
            }],
            dim_opacity: 0.25,
            opacity: 1.0,
        }),
        camera: Some(cam_2x),
        ..FrameState::default()
    };
    let p1_from = sess.render_frame(&p1(), Some(&from_state)).unwrap();
    let p2_rest = sess.render_frame(&p2(), None).unwrap();
    for kind in [
        TransitionKind::Fade {},
        TransitionKind::Slide {
            direction: SlideDirection::Left,
        },
    ] {
        let f0 = sess
            .render_transition(
                &p1(),
                &p2(),
                &TransitionSpec {
                    kind: kind.clone(),
                    progress: 0.0,
                    from_state: Some(from_state.clone()),
                    to_state: None,
                },
            )
            .unwrap();
        assert_eq!(f0, p1_from);

        let f_mid = sess
            .render_transition(
                &p1(),
                &p2(),
                &TransitionSpec {
                    kind: kind.clone(),
                    progress: 0.5,
                    from_state: Some(from_state.clone()),
                    to_state: None,
                },
            )
            .unwrap();
        assert_all_opaque(&f_mid);
        assert_ne!(f_mid, p1_from);
        assert_ne!(f_mid, p2_rest);

        let f1 = sess
            .render_transition(
                &p1(),
                &p2(),
                &TransitionSpec {
                    kind,
                    progress: 1.0,
                    from_state: Some(from_state.clone()),
                    to_state: None,
                },
            )
            .unwrap();
        assert_eq!(f1, p2_rest);
    }
}

// ============================================================================
// Track 2: TableCell, DiagramAnchor, and active EmphasisBox (box/underline/wash)
// ============================================================================

#[cfg(feature = "raster")]
#[test]
fn track2_table_cell_overrides_colspan_vertical_rules_and_diagram_anchors() {
    let fonts = default_latin_fonts();
    let images = ImageAssets::new();

    let spec = json!({
        "defaultPageSize": { "width": 360.0, "height": 280.0 },
        "themes": chart_themes(),
        "defaultTheme": "light",
        "pages": [{
            "type": "page",
            "id": "p1",
            "root": {
                "type": "box",
                "padding": { "top": 10.0, "right": 10.0, "bottom": 10.0, "left": 10.0 },
                "child": {
                    "type": "stack",
                    "gap": 16.0,
                    "children": [
                        {
                            "node": {
                                "type": "table",
                                "id": "fin",
                                "tableStyle": "grid",
                                "columns": [
                                    { "width": { "type": "pt", "value": 100.0 } },
                                    { "width": { "type": "pt", "value": 100.0 } },
                                    { "width": { "type": "pt", "value": 100.0 } }
                                ],
                                "headers": [{
                                    "cells": [
                                        { "runs": [{ "type": "text", "text": "Metric" }] },
                                        { "colSpan": 2, "runs": [{ "type": "text", "text": "Merged Hdr" }] }
                                    ]
                                }],
                                "rows": [
                                    {
                                        "kind": "section",
                                        "cells": [
                                            { "colSpan": 3, "runs": [{ "type": "text", "text": "Section Row" }] }
                                        ]
                                    },
                                    {
                                        "kind": "data",
                                        "cells": [
                                            { "fill": { "type": "solid", "color": "#2563eb" }, "runs": [{ "type": "text", "text": "C0" }] },
                                            { "fill": { "type": "solid", "color": "#dc2626" }, "runs": [{ "type": "text", "text": "C1" }] },
                                            { "fill": { "type": "solid", "color": "#f59e0b" }, "runs": [{ "type": "text", "text": "C2" }] }
                                        ]
                                    }
                                ]
                            }
                        },
                        {
                            "node": {
                                "type": "diagram",
                                "id": "flow",
                                "child": {
                                    "type": "row",
                                    "gap": 20.0,
                                    "children": [
                                        {
                                            "node": {
                                                "type": "box",
                                                "id": "dual-card",
                                                "anchor": "card-a",
                                                "width": 90.0,
                                                "height": 40.0,
                                                "fill": { "type": "solid", "color": "#2563eb" }
                                            }
                                        },
                                        {
                                            "node": {
                                                "type": "box",
                                                "anchor": "card-b",
                                                "width": 90.0,
                                                "height": 40.0,
                                                "fill": { "type": "solid", "color": "#dc2626" }
                                            }
                                        }
                                    ]
                                },
                                "connectors": []
                            }
                        }
                    ]
                }
            }
        }]
    });

    let compiled = compile(&spec.to_string(), &fonts, &images).unwrap();
    assert!(!compiled.has_errors(), "{:?}", compiled.diagnostics());
    let targets = compiled.targets();
    let fin_node = targets.pages[0]
        .nodes
        .iter()
        .find(|n| n.id == "fin")
        .unwrap();
    let crate::targets::TargetNodeDetail::Table(tbl) = fin_node.detail.as_ref().unwrap() else {
        panic!("expected TableTargets");
    };
    let data_row = &tbl.body_rows[1];
    let c0_rect = data_row.cells[0].rect;
    let c1_rect = data_row.cells[1].rect;
    let c2_rect = data_row.cells[2].rect;

    let mut session = compiled
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.0 },
        })
        .unwrap();
    let resting = session.render_frame(&p1(), None).unwrap();

    // 1. Hide col 0 and col 2 cells on body row 1 -> col 1 stays full red, col 0 & col 2 vanish,
    //    and colRule between col 0 and col 1 stays visible (max(0.0, 1.0) = 1.0), while hiding
    //    both col 1 and col 2 dims the vertical rule between them to 0.
    let focus_c1 = FrameState {
        overrides: vec![
            TargetOverride {
                opacity: Some(0.0),
                ..ov(FrameTarget::TableCell {
                    id: "fin".to_owned(),
                    section: TableSection::Body,
                    row_index: 1,
                    col_index: 0,
                })
            },
            TargetOverride {
                opacity: Some(0.0),
                ..ov(FrameTarget::TableCell {
                    id: "fin".to_owned(),
                    section: TableSection::Body,
                    row_index: 1,
                    col_index: 2,
                })
            },
        ],
        ..Default::default()
    };
    let frame_c1 = session.render_frame(&p1(), Some(&focus_c1)).unwrap();
    assert_all_opaque(&frame_c1);
    let c0_mid_x = (c0_rect.x().get() + c0_rect.width().get() * 0.5) as u32;
    let c1_mid_x = (c1_rect.x().get() + c1_rect.width().get() * 0.5) as u32;
    let c2_mid_x = (c2_rect.x().get() + c2_rect.width().get() * 0.5) as u32;
    let data_mid_y = (data_row.rect.y().get() + data_row.rect.height().get() * 0.5) as u32;
    assert_eq!(px(&frame_c1, c0_mid_x, data_mid_y), [255, 255, 255, 255]);
    assert_eq!(px(&frame_c1, c1_mid_x, data_mid_y), [0xdc, 0x26, 0x26, 255]);
    assert_eq!(px(&frame_c1, c2_mid_x, data_mid_y), [255, 255, 255, 255]);

    // Dimming col 1 and col 2 cells on row 1 dims the interior vertical rule between col 1 & col 2.
    let hide_c1_c2 = FrameState {
        overrides: vec![
            TargetOverride {
                opacity: Some(0.0),
                ..ov(FrameTarget::TableCell {
                    id: "fin".to_owned(),
                    section: TableSection::Body,
                    row_index: 1,
                    col_index: 1,
                })
            },
            TargetOverride {
                opacity: Some(0.0),
                ..ov(FrameTarget::TableCell {
                    id: "fin".to_owned(),
                    section: TableSection::Body,
                    row_index: 1,
                    col_index: 2,
                })
            },
        ],
        ..Default::default()
    };
    let frame_hide_12 = session.render_frame(&p1(), Some(&hide_c1_c2)).unwrap();
    let is_green_rule = |p: [u8; 4]| p[1] > 140 && p[0] < 80 && p[2] < 100;
    let rule_12_x0 = (c1_rect.x().get() + c1_rect.width().get()) as u32;
    let rule_12_x1 = (c2_rect.x().get()).ceil() as u32 + 1;
    let row_y0 = data_row.rect.y().get() as u32 + 2;
    let row_y1 = (data_row.rect.y().get() + data_row.rect.height().get()) as u32 - 2;
    assert!(
        count_color_in_rect(
            &resting,
            rule_12_x0,
            row_y0,
            rule_12_x1,
            row_y1,
            is_green_rule
        ) > 0
    );
    assert_eq!(
        count_color_in_rect(
            &frame_hide_12,
            rule_12_x0,
            row_y0,
            rule_12_x1,
            row_y1,
            is_green_rule
        ),
        0,
        "vertical rule between two hidden cells must vanish"
    );

    // 2. Spanning header cell (`colSpan: 2` covering col 1 & col 2): targeting colIndex=2 resolves
    //    to the owning merged cell; targeting both colIndex=1 and colIndex=2 rejects with InvalidFrameState.
    let hide_merged_hdr = FrameState {
        overrides: vec![TargetOverride {
            opacity: Some(0.0),
            ..ov(FrameTarget::TableCell {
                id: "fin".to_owned(),
                section: TableSection::Header,
                row_index: 0,
                col_index: 2,
            })
        }],
        ..Default::default()
    };
    let hdr_frame = session.render_frame(&p1(), Some(&hide_merged_hdr)).unwrap();
    assert!(!rect_pixels_equal(
        &resting,
        &hdr_frame,
        112,
        12,
        305,
        (tbl.header_rows[0].rect.y().get() + tbl.header_rows[0].rect.height().get()) as u32
    ));
    let dup_merged = FrameState {
        overrides: vec![
            TargetOverride {
                opacity: Some(0.5),
                ..ov(FrameTarget::TableCell {
                    id: "fin".to_owned(),
                    section: TableSection::Header,
                    row_index: 0,
                    col_index: 1,
                })
            },
            TargetOverride {
                opacity: Some(0.3),
                ..ov(FrameTarget::TableCell {
                    id: "fin".to_owned(),
                    section: TableSection::Header,
                    row_index: 0,
                    col_index: 2,
                })
            },
        ],
        ..Default::default()
    };
    assert_eq!(
        session
            .render_frame(&p1(), Some(&dup_merged))
            .unwrap_err()
            .code(),
        ErrorCode::InvalidFrameState
    );

    // 3. DiagramAnchor dimming & dual-tagged (`id` + `anchor`) duplicate rejection.
    let dim_card_b = FrameState {
        overrides: vec![TargetOverride {
            opacity: Some(0.0),
            ..ov(FrameTarget::DiagramAnchor {
                id: "flow".to_owned(),
                anchor: "card-b".to_owned(),
            })
        }],
        ..Default::default()
    };
    let diag_node = targets.pages[0]
        .nodes
        .iter()
        .find(|n| n.id == "flow")
        .unwrap();
    let crate::targets::TargetNodeDetail::Diagram(diag) = diag_node.detail.as_ref().unwrap() else {
        panic!("expected DiagramTargets");
    };
    let b_rect = diag.anchors[1].rect;
    let f_diag = session.render_frame(&p1(), Some(&dim_card_b)).unwrap();
    let bx = (b_rect.x().get() + 20.0) as u32;
    let by = (b_rect.y().get() + 20.0) as u32;
    assert_eq!(px(&resting, bx, by), [0xdc, 0x26, 0x26, 255]);
    assert_eq!(px(&f_diag, bx, by), [255, 255, 255, 255]);

    let dup_dual = FrameState {
        overrides: vec![
            TargetOverride {
                opacity: Some(0.5),
                ..ov(FrameTarget::Node {
                    id: "dual-card".to_owned(),
                })
            },
            TargetOverride {
                opacity: Some(0.3),
                ..ov(FrameTarget::DiagramAnchor {
                    id: "flow".to_owned(),
                    anchor: "card-a".to_owned(),
                })
            },
        ],
        ..Default::default()
    };
    assert_eq!(
        session
            .render_frame(&p1(), Some(&dup_dual))
            .unwrap_err()
            .code(),
        ErrorCode::InvalidFrameState
    );
}

#[cfg(feature = "raster")]
#[test]
fn track2_active_emphasis_box_underline_and_wash_on_light_and_dark_pages() {
    let fonts = default_latin_fonts();
    let images = ImageAssets::new();

    let make_doc = |page_fill: &str, ink_color: &str| {
        let mut themes = chart_themes();
        themes["light"]["colors"]["ink"] = json!(ink_color);
        let spec = json!({
            "defaultPageSize": { "width": 300.0, "height": 160.0 },
            "themes": themes,
            "defaultTheme": "light",
            "pages": [{
                "type": "page",
                "id": "p1",
                "fill": { "type": "solid", "color": page_fill },
                "root": {
                    "type": "box",
                    "padding": { "top": 40.0, "right": 40.0, "bottom": 40.0, "left": 40.0 },
                    "child": {
                        "type": "box",
                        "id": "target-box",
                        "width": 160.0,
                        "height": 60.0,
                        "child": {
                            "type": "box",
                            "width": 40.0,
                            "height": 60.0,
                            "fill": { "type": "solid", "color": ink_color }
                        }
                    }
                }
            }]
        });
        compile(&spec.to_string(), &fonts, &images).unwrap()
    };

    // 1. Light paper (`#FBF9F5`) with dark ink (`#111827`):
    //    - `wash` with `Auto` selects `BlendMode::Multiply`, sweeps left-to-right across progress,
    //      preserves dark ink contrast, keeps `alpha == 255`, and preserves Multiply on release fade (`opacity: 0.5`).
    let light_doc = make_doc("#FBF9F5", "#111827");
    let mut light_sess = light_doc
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.0 },
        })
        .unwrap();
    let light_rest = light_sess.render_frame(&p1(), None).unwrap();

    let make_wash = |blend: EmphasisFillBlend, progress: f32, opacity: f32| FrameState {
        emphasis_boxes: vec![EmphasisBox {
            region: EmphasisBoxRegion::Target {
                target: FrameTarget::Node {
                    id: "target-box".to_owned(),
                },
            },
            style: EmphasisStyle::Wash,
            stroke_color: None,
            stroke_width: 2.0,
            fill_color: Some("#F5C54259".to_owned()),
            fill_blend: blend,
            padding: 0.0,
            radius: 4.0,
            progress,
            opacity,
        }],
        ..Default::default()
    };

    let wash_0 = light_sess
        .render_frame(&p1(), Some(&make_wash(EmphasisFillBlend::Auto, 0.0, 1.0)))
        .unwrap();
    let wash_50 = light_sess
        .render_frame(&p1(), Some(&make_wash(EmphasisFillBlend::Auto, 0.5, 1.0)))
        .unwrap();
    let wash_100 = light_sess
        .render_frame(&p1(), Some(&make_wash(EmphasisFillBlend::Auto, 1.0, 1.0)))
        .unwrap();
    let wash_mul_100 = light_sess
        .render_frame(
            &p1(),
            Some(&make_wash(EmphasisFillBlend::Multiply, 1.0, 1.0)),
        )
        .unwrap();
    let wash_so_100 = light_sess
        .render_frame(
            &p1(),
            Some(&make_wash(EmphasisFillBlend::SourceOver, 1.0, 1.0)),
        )
        .unwrap();
    let wash_rel_50 = light_sess
        .render_frame(&p1(), Some(&make_wash(EmphasisFillBlend::Auto, 1.0, 0.5)))
        .unwrap();
    let wash_mul_rel_50 = light_sess
        .render_frame(
            &p1(),
            Some(&make_wash(EmphasisFillBlend::Multiply, 1.0, 0.5)),
        )
        .unwrap();
    let wash_so_rel_50 = light_sess
        .render_frame(
            &p1(),
            Some(&make_wash(EmphasisFillBlend::SourceOver, 1.0, 0.5)),
        )
        .unwrap();
    let wash_rel_0 = light_sess
        .render_frame(&p1(), Some(&make_wash(EmphasisFillBlend::Auto, 1.0, 0.0)))
        .unwrap();

    assert_all_opaque(&wash_50);
    assert_all_opaque(&wash_100);
    assert_all_opaque(&wash_rel_50);
    assert_eq!(wash_0, light_rest);
    assert_eq!(wash_rel_0, light_rest);
    assert_eq!(
        wash_100, wash_mul_100,
        "Auto on light paper #FBF9F5 must equal Multiply bit-for-bit"
    );
    assert_eq!(
        wash_rel_50, wash_mul_rel_50,
        "release fade opacity=0.5 must preserve Multiply bit-for-bit"
    );
    // Dark ink pixel at (55, 70) stays much darker under Multiply than SourceOver!
    let ink_mul = px(&wash_100, 55, 70);
    let ink_so = px(&wash_so_100, 55, 70);
    assert!(
        ink_mul[0] < ink_so[0] && ink_mul[1] < ink_so[1],
        "Multiply must preserve dark ink contrast vs SourceOver: mul={ink_mul:?} vs so={ink_so:?}"
    );
    assert!(
        px(&wash_rel_50, 55, 70)[0] < px(&wash_so_rel_50, 55, 70)[0],
        "release fade must NOT revert Multiply to SourceOver"
    );
    // Left-to-right sweep at progress=0.5: left half tinted (x=100), right half untouched paper (x=160).
    assert_ne!(px(&wash_50, 100, 70), px(&light_rest, 100, 70));
    assert_eq!(px(&wash_50, 160, 70), px(&light_rest, 160, 70));
    assert_ne!(px(&wash_100, 160, 70), px(&light_rest, 160, 70));

    // 2. Dark page (`#0F172A`) with light ink (`#F8FAFC`):
    //    - `wash` with `Auto` selects `BlendMode::Screen`, preserving bright light ink!
    let dark_doc = make_doc("#0F172A", "#F8FAFC");
    let mut dark_sess = dark_doc
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.0 },
        })
        .unwrap();
    let dark_auto = dark_sess
        .render_frame(&p1(), Some(&make_wash(EmphasisFillBlend::Auto, 1.0, 1.0)))
        .unwrap();
    let dark_screen = dark_sess
        .render_frame(&p1(), Some(&make_wash(EmphasisFillBlend::Screen, 1.0, 1.0)))
        .unwrap();
    let dark_mul = dark_sess
        .render_frame(
            &p1(),
            Some(&make_wash(EmphasisFillBlend::Multiply, 1.0, 1.0)),
        )
        .unwrap();
    assert_all_opaque(&dark_auto);
    assert_eq!(
        dark_auto, dark_screen,
        "Auto on dark page #0F172A must equal Screen bit-for-bit"
    );
    // Bright light ink at (55, 70) stays brighter under Screen than Multiply!
    assert!(px(&dark_auto, 55, 70)[2] > px(&dark_mul, 55, 70)[2]);

    // 3. `Underline` draws left-to-right along the bottom edge (`y = 40 + 60 = 100`, `x = 40..200`).
    let make_underline = |progress: f32| FrameState {
        emphasis_boxes: vec![EmphasisBox {
            region: EmphasisBoxRegion::Target {
                target: FrameTarget::Node {
                    id: "target-box".to_owned(),
                },
            },
            style: EmphasisStyle::Underline,
            stroke_color: Some("#DC2626".to_owned()),
            stroke_width: 3.0,
            fill_color: None,
            fill_blend: EmphasisFillBlend::Auto,
            padding: 0.0,
            radius: 0.0,
            progress,
            opacity: 1.0,
        }],
        ..Default::default()
    };
    let is_red = |p: [u8; 4]| p[0] > 190 && p[1] < 80 && p[2] < 80;
    let ul_25 = light_sess
        .render_frame(&p1(), Some(&make_underline(0.25)))
        .unwrap();
    let ul_100 = light_sess
        .render_frame(&p1(), Some(&make_underline(1.0)))
        .unwrap();
    assert!(count_color_in_rect(&ul_25, 40, 97, 82, 103, is_red) > 20);
    assert_eq!(
        count_color_in_rect(&ul_25, 100, 97, 200, 103, is_red),
        0,
        "underline at progress=0.25 must not draw right half"
    );
    assert!(count_color_in_rect(&ul_100, 100, 97, 200, 103, is_red) > 80);
    // Top edge (`y = 38..43`) must remain untouched for `Underline`.
    assert_eq!(count_color_in_rect(&ul_100, 40, 38, 200, 43, is_red), 0);

    // 4. `Box` with `radius > 0` and optional `fillColor` draws progressively without failing on curves.
    let make_box = |progress: f32| FrameState {
        emphasis_boxes: vec![EmphasisBox {
            region: EmphasisBoxRegion::Target {
                target: FrameTarget::Node {
                    id: "target-box".to_owned(),
                },
            },
            style: EmphasisStyle::Box,
            stroke_color: Some("#DC2626".to_owned()),
            stroke_width: 3.0,
            fill_color: Some("#F5C54259".to_owned()),
            fill_blend: EmphasisFillBlend::Auto,
            padding: 4.0,
            radius: 8.0,
            progress,
            opacity: 1.0,
        }],
        ..Default::default()
    };
    let box_25 = light_sess
        .render_frame(&p1(), Some(&make_box(0.25)))
        .unwrap();
    let box_50 = light_sess
        .render_frame(&p1(), Some(&make_box(0.50)))
        .unwrap();
    let box_100 = light_sess
        .render_frame(&p1(), Some(&make_box(1.00)))
        .unwrap();
    let r25 = count_color_in_rect(&box_25, 30, 30, 210, 110, is_red);
    let r50 = count_color_in_rect(&box_50, 30, 30, 210, 110, is_red);
    let r100 = count_color_in_rect(&box_100, 30, 30, 210, 110, is_red);
    assert!(r25 > 30 && r50 > r25 && r100 > r50);
    // Fill also tints interior pixel (120, 70) at p=1.0.
    assert_ne!(px(&box_100, 120, 70), px(&light_rest, 120, 70));

    // 5. Invalid style/color combinations rejected upfront with InvalidFrameState.
    for bad_eb in [
        // underline + fillColor forbidden
        EmphasisBox {
            region: EmphasisBoxRegion::Rect {
                x: 10.0,
                y: 10.0,
                width: 40.0,
                height: 20.0,
            },
            style: EmphasisStyle::Underline,
            stroke_color: Some("#DC2626".to_owned()),
            stroke_width: 2.0,
            fill_color: Some("#F5C54259".to_owned()),
            fill_blend: EmphasisFillBlend::Auto,
            padding: 0.0,
            radius: 0.0,
            progress: 1.0,
            opacity: 1.0,
        },
        // wash + strokeColor forbidden
        EmphasisBox {
            region: EmphasisBoxRegion::Rect {
                x: 10.0,
                y: 10.0,
                width: 40.0,
                height: 20.0,
            },
            style: EmphasisStyle::Wash,
            stroke_color: Some("#DC2626".to_owned()),
            stroke_width: 2.0,
            fill_color: Some("#F5C54259".to_owned()),
            fill_blend: EmphasisFillBlend::Auto,
            padding: 0.0,
            radius: 0.0,
            progress: 1.0,
            opacity: 1.0,
        },
        // box without strokeColor forbidden
        EmphasisBox {
            region: EmphasisBoxRegion::Rect {
                x: 10.0,
                y: 10.0,
                width: 40.0,
                height: 20.0,
            },
            style: EmphasisStyle::Box,
            stroke_color: None,
            stroke_width: 2.0,
            fill_color: Some("#F5C54259".to_owned()),
            fill_blend: EmphasisFillBlend::Auto,
            padding: 0.0,
            radius: 0.0,
            progress: 1.0,
            opacity: 1.0,
        },
        // wash without fillColor forbidden
        EmphasisBox {
            region: EmphasisBoxRegion::Rect {
                x: 10.0,
                y: 10.0,
                width: 40.0,
                height: 20.0,
            },
            style: EmphasisStyle::Wash,
            stroke_color: None,
            stroke_width: 2.0,
            fill_color: None,
            fill_blend: EmphasisFillBlend::Auto,
            padding: 0.0,
            radius: 0.0,
            progress: 1.0,
            opacity: 1.0,
        },
        // progress out of [0, 1] forbidden
        EmphasisBox {
            region: EmphasisBoxRegion::Rect {
                x: 10.0,
                y: 10.0,
                width: 40.0,
                height: 20.0,
            },
            style: EmphasisStyle::Box,
            stroke_color: Some("#DC2626".to_owned()),
            stroke_width: 2.0,
            fill_color: None,
            fill_blend: EmphasisFillBlend::Auto,
            padding: 0.0,
            radius: 0.0,
            progress: 1.1,
            opacity: 1.0,
        },
    ] {
        let err = light_sess
            .render_frame(
                &p1(),
                Some(&FrameState {
                    emphasis_boxes: vec![bad_eb],
                    ..Default::default()
                }),
            )
            .unwrap_err();
        assert_eq!(err.code(), ErrorCode::InvalidFrameState);
    }
}

// ============================================================================
// Scenario 7: Seam-free multi-rect inline span EmphasisBox & SpotlightCutout
// ============================================================================

#[cfg(feature = "raster")]
#[test]
fn scenario_7_inline_span_multi_rect_emphasis_and_spotlight_seam_free() {
    let fonts = default_latin_fonts();
    let images = ImageAssets::new();

    // Tight leading (14pt on 11pt body) with width=130pt forces a clean 2-line wrapped span
    // whose typographic line rects are separated by < 4pt, so `padding = 4.0` creates a genuine
    // overlapping vertical strip between line 0 and line 1.
    let make_spec = |page_bg: &str, text_color: &str| {
        json!({
            "defaultPageSize": { "width": 220.0, "height": 140.0 },
            "defaultTheme": "t",
            "themes": {
                "t": {
                    "colors": { "ink": text_color, "bg": page_bg },
                    "fonts": { "sans": ["Instrument Sans"] },
                    "textStyles": {
                        "body": { "fontRole": "sans", "size": 11.0, "weight": 400, "leading": 14.0, "color": "ink" }
                    },
                    "tableStyles": {}
                }
            },
            "pages": [{
                "type": "page",
                "id": "p1",
                "fill": { "type": "solid", "color": page_bg },
                "root": {
                    "type": "box",
                    "padding": { "top": 20.0, "right": 20.0, "bottom": 20.0, "left": 20.0 },
                    "child": {
                        "type": "box",
                        "width": 130.0,
                        "child": {
                            "type": "text",
                            "id": "prose",
                            "textStyle": "body",
                            "runs": [
                                {
                                    "type": "span",
                                    "id": "wrap-span",
                                    "runs": [{ "type": "text", "text": "Revenue expanded strongly across both lines" }]
                                },
                                {
                                    "type": "span",
                                    "id": "empty-span",
                                    "runs": [{ "type": "text", "text": "   " }]
                                }
                            ]
                        }
                    }
                }
            }]
        })
    };

    // Use matching page fill and ink color (`#f4f0e8`) for pure overlap-uniformity pixel inspection
    // (zero glyph anti-aliasing noise in the overlap band), plus a dark-ink variant for Multiply/Screen.
    let uniform_doc = compile(
        &make_spec("#f4f0e8", "#f4f0e8").to_string(),
        &fonts,
        &images,
    )
    .unwrap();
    let targets = uniform_doc.targets();
    let wrap_span = targets.pages[0]
        .spans
        .iter()
        .find(|s| s.id == "wrap-span")
        .unwrap();
    assert_eq!(
        wrap_span.rects.len(),
        2,
        "expected exactly 2 wrapped lines for wrap-span, got {:?}",
        wrap_span.rects
    );
    let r0 = wrap_span.rects[0];
    let r1 = wrap_span.rects[1];
    let gap = r1.y().get() - (r0.y().get() + r0.height().get());
    let overlap_pad = (gap * 0.5 + 3.0).max(4.0);
    assert!(
        overlap_pad * 2.0 > gap + 2.0,
        "padding ({overlap_pad}) must exceed half the inter-line gap ({gap})"
    );

    // Sample X inside both lines' interior, and Y in: line-0-only band, overlap strip, line-1-only band.
    let shared_x0 = r0.x().get().max(r1.x().get()) + 10.0;
    let shared_x1 = (r0.x().get() + r0.width().get()).min(r1.x().get() + r1.width().get()) - 10.0;
    assert!(shared_x1 > shared_x0 + 20.0);
    let sample_x = ((shared_x0 + shared_x1) * 0.5).round() as u32;
    let y_line0 = (r0.y().get() + 2.0).round() as u32;
    let y_overlap = ((r0.y().get() + r0.height().get() + r1.y().get()) * 0.5).round() as u32;
    let y_line1 = (r1.y().get() + r1.height().get() - 2.0).round() as u32;
    assert!(y_line0 < y_overlap && y_overlap < y_line1);

    let mut sess = uniform_doc
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.0 },
        })
        .unwrap();
    let resting = sess.render_frame(&p1(), None).unwrap();

    // 1. Wash (`Multiply`, `Screen`, `SourceOver`) renders identical uniform pixels across the
    //    line-0 interior, overlap strip, and line-1 interior (zero double-blended stripe) and alpha == 255.
    for blend in [
        EmphasisFillBlend::Multiply,
        EmphasisFillBlend::Screen,
        EmphasisFillBlend::SourceOver,
    ] {
        let wash_frame = sess
            .render_frame(
                &p1(),
                Some(&FrameState {
                    emphasis_boxes: vec![EmphasisBox {
                        region: EmphasisBoxRegion::Target {
                            target: FrameTarget::Span {
                                id: "wrap-span".to_owned(),
                            },
                        },
                        style: EmphasisStyle::Wash,
                        stroke_color: None,
                        stroke_width: 2.0,
                        fill_color: Some("#F5C54280".to_owned()),
                        fill_blend: blend,
                        padding: overlap_pad,
                        radius: 2.0,
                        progress: 1.0,
                        opacity: 1.0,
                    }],
                    ..Default::default()
                }),
            )
            .unwrap();
        let p_l0 = px(&wash_frame, sample_x, y_line0);
        let p_ov = px(&wash_frame, sample_x, y_overlap);
        let p_l1 = px(&wash_frame, sample_x, y_line1);
        let p_rest = px(&resting, sample_x, y_line0);
        assert_ne!(p_l0, p_rest, "{blend:?} wash must visibly tint line 0");
        assert_eq!(
            p_ov, p_l0,
            "{blend:?} overlap strip must match line-0 interior pixel identically (zero double-blend stripe)"
        );
        assert_eq!(
            p_l1, p_l0,
            "{blend:?} line-1 interior must match line-0 interior identically"
        );
        assert!(
            wash_frame
                .pixels()
                .as_chunks::<4>()
                .0
                .iter()
                .all(|c| c[3] == 255),
            "{blend:?} wash must keep alpha == 255 everywhere"
        );
    }

    // 2. Partial Wash progress sweeps line 0 left-to-right before reaching line 1, and at p=0.75
    //    covers line 0 + left half of line 1 with zero double-blend stripe on the overlap band.
    let wash_25 = sess
        .render_frame(
            &p1(),
            Some(&FrameState {
                emphasis_boxes: vec![EmphasisBox {
                    region: EmphasisBoxRegion::Target {
                        target: FrameTarget::Span {
                            id: "wrap-span".to_owned(),
                        },
                    },
                    style: EmphasisStyle::Wash,
                    stroke_color: None,
                    stroke_width: 2.0,
                    fill_color: Some("#F5C54280".to_owned()),
                    fill_blend: EmphasisFillBlend::Multiply,
                    padding: overlap_pad,
                    radius: 2.0,
                    progress: 0.25,
                    opacity: 1.0,
                }],
                ..Default::default()
            }),
        )
        .unwrap();
    let wash_75 = sess
        .render_frame(
            &p1(),
            Some(&FrameState {
                emphasis_boxes: vec![EmphasisBox {
                    region: EmphasisBoxRegion::Target {
                        target: FrameTarget::Span {
                            id: "wrap-span".to_owned(),
                        },
                    },
                    style: EmphasisStyle::Wash,
                    stroke_color: None,
                    stroke_width: 2.0,
                    fill_color: Some("#F5C54280".to_owned()),
                    fill_blend: EmphasisFillBlend::Multiply,
                    padding: overlap_pad,
                    radius: 2.0,
                    progress: 0.75,
                    opacity: 1.0,
                }],
                ..Default::default()
            }),
        )
        .unwrap();
    let left_x = (r0.x().get() + 4.0).round() as u32;
    let right_x = (r1.x().get() + r1.width().get() - 4.0).round() as u32;
    assert_ne!(
        px(&wash_25, left_x, y_line0),
        px(&resting, left_x, y_line0),
        "p=0.25 must highlight left side of line 0"
    );
    assert_eq!(
        px(&wash_25, left_x, y_line1),
        px(&resting, left_x, y_line1),
        "p=0.25 must not reach line 1 yet"
    );
    assert_ne!(
        px(&wash_75, left_x, y_line1),
        px(&resting, left_x, y_line1),
        "p=0.75 must sweep into left side of line 1"
    );
    assert_eq!(
        px(&wash_75, right_x, y_line1),
        px(&resting, right_x, y_line1),
        "p=0.75 must not reach right end of line 1 yet"
    );
    assert_eq!(
        px(&wash_75, left_x, y_overlap),
        px(&wash_75, left_x, y_line0),
        "partial multi-line overlap at p=0.75 must remain seam-free"
    );

    // 3. Underline & Box strokes reveal sequentially across lines (line 0 before line 1).
    let is_red = |p: [u8; 4]| p[0] > 180 && p[1] < 80 && p[2] < 80;
    let l1_ul_y = (r1.y().get() + r1.height().get() + 1.0).round() as u32;
    for style in [EmphasisStyle::Underline, EmphasisStyle::Box] {
        let p25 = sess
            .render_frame(
                &p1(),
                Some(&FrameState {
                    emphasis_boxes: vec![EmphasisBox {
                        region: EmphasisBoxRegion::Target {
                            target: FrameTarget::Span {
                                id: "wrap-span".to_owned(),
                            },
                        },
                        style,
                        stroke_color: Some("#DC2626".to_owned()),
                        stroke_width: 2.0,
                        fill_color: None,
                        fill_blend: EmphasisFillBlend::Auto,
                        padding: 1.0,
                        radius: 2.0,
                        progress: 0.25,
                        opacity: 1.0,
                    }],
                    ..Default::default()
                }),
            )
            .unwrap();
        let p100 = sess
            .render_frame(
                &p1(),
                Some(&FrameState {
                    emphasis_boxes: vec![EmphasisBox {
                        region: EmphasisBoxRegion::Target {
                            target: FrameTarget::Span {
                                id: "wrap-span".to_owned(),
                            },
                        },
                        style,
                        stroke_color: Some("#DC2626".to_owned()),
                        stroke_width: 2.0,
                        fill_color: None,
                        fill_blend: EmphasisFillBlend::Auto,
                        padding: 1.0,
                        radius: 2.0,
                        progress: 1.0,
                        opacity: 1.0,
                    }],
                    ..Default::default()
                }),
            )
            .unwrap();
        let line1_band_p25 = count_color_in_rect(
            &p25,
            10,
            l1_ul_y.saturating_sub(2),
            200,
            l1_ul_y + 4,
            is_red,
        );
        let line1_band_p100 = count_color_in_rect(
            &p100,
            10,
            l1_ul_y.saturating_sub(2),
            200,
            l1_ul_y + 4,
            is_red,
        );
        assert_eq!(
            line1_band_p25, 0,
            "{style:?} at p=0.25 must not draw line 1 bottom stroke yet"
        );
        assert!(
            line1_band_p100 > 20,
            "{style:?} at p=1.0 must draw line 1 bottom stroke"
        );
    }

    // 4. SpotlightCutout at partial weight=0.5 applies uniform 0.5 weight across the overlap strip
    //    (never doubled to 1.0!), while weight=1.0 clears both lines cleanly.
    // Paint a dark background box behind the text so the light page wash visibly lightens dimmed pixels.
    let spot_spec = json!({
        "defaultPageSize": { "width": 220.0, "height": 140.0 },
        "defaultTheme": "t",
        "themes": {
            "t": {
                "colors": { "ink": "#0f172a", "bg": "#ffffff" },
                "fonts": { "sans": ["Instrument Sans"] },
                "textStyles": {
                    "body": { "fontRole": "sans", "size": 11.0, "weight": 400, "leading": 14.0, "color": "ink" }
                },
                "tableStyles": {}
            }
        },
        "pages": [{
            "type": "page",
            "id": "p1",
            "fill": { "type": "solid", "color": "#ffffff" },
            "root": {
                "type": "box",
                "width": 220.0,
                "height": 140.0,
                "fill": { "type": "solid", "color": "#0f172a" },
                "padding": { "top": 20.0, "right": 20.0, "bottom": 20.0, "left": 20.0 },
                "child": {
                    "type": "box",
                    "width": 130.0,
                    "child": {
                        "type": "text",
                        "textStyle": "body",
                        "runs": [
                            {
                                "type": "span",
                                "id": "wrap-span",
                                "runs": [{ "type": "text", "text": "Revenue expanded strongly across both lines" }]
                            },
                            {
                                "type": "span",
                                "id": "empty-span",
                                "runs": [{ "type": "text", "text": "   " }]
                            }
                        ]
                    }
                }
            }
        }]
    });
    let spot_doc = compile(&spot_spec.to_string(), &fonts, &images).unwrap();
    let mut spot_sess = spot_doc
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.0 },
        })
        .unwrap();
    let spot_resting = spot_sess.render_frame(&p1(), None).unwrap();
    let spot_half = spot_sess
        .render_frame(
            &p1(),
            Some(&FrameState {
                spotlight: Some(SpotlightSpec {
                    cutouts: vec![SpotlightCutout {
                        region: EmphasisBoxRegion::Target {
                            target: FrameTarget::Span {
                                id: "wrap-span".to_owned(),
                            },
                        },
                        padding: overlap_pad,
                        radius: 2.0,
                        weight: 0.5,
                    }],
                    dim_opacity: 0.2,
                    opacity: 1.0,
                }),
                ..Default::default()
            }),
        )
        .unwrap();
    let spot_full = spot_sess
        .render_frame(
            &p1(),
            Some(&FrameState {
                spotlight: Some(SpotlightSpec {
                    cutouts: vec![SpotlightCutout {
                        region: EmphasisBoxRegion::Target {
                            target: FrameTarget::Span {
                                id: "wrap-span".to_owned(),
                            },
                        },
                        padding: overlap_pad,
                        radius: 2.0,
                        weight: 1.0,
                    }],
                    dim_opacity: 0.2,
                    opacity: 1.0,
                }),
                ..Default::default()
            }),
        )
        .unwrap();
    let sh_l0 = px(&spot_half, sample_x, y_line0);
    let sh_ov = px(&spot_half, sample_x, y_overlap);
    let sh_l1 = px(&spot_half, sample_x, y_line1);
    let sh_out = px(&spot_half, 195, 120);
    let sf_ov = px(&spot_full, sample_x, y_overlap);
    assert_eq!(
        sh_ov, sh_l0,
        "SpotlightCutout at weight=0.5 must apply uniform 0.5 weight across overlap strip (never doubled to 1.0)"
    );
    assert_eq!(sh_l1, sh_l0);
    assert_ne!(
        sh_ov, sf_ov,
        "weight=0.5 overlap strip must stay visibly dimmer than weight=1.0"
    );
    assert_ne!(
        sh_ov, sh_out,
        "weight=0.5 cutout must stay visibly brighter than dimmed page outside"
    );
    assert_eq!(
        sf_ov,
        px(&spot_resting, sample_x, y_overlap),
        "weight=1.0 cutout must restore exact resting pixel"
    );

    // 5. Empty-rect named span no-ops safely in both EmphasisBox and SpotlightCutout.
    let empty_eb = sess
        .render_frame(
            &p1(),
            Some(&FrameState {
                emphasis_boxes: vec![EmphasisBox {
                    region: EmphasisBoxRegion::Target {
                        target: FrameTarget::Span {
                            id: "empty-span".to_owned(),
                        },
                    },
                    style: EmphasisStyle::Wash,
                    stroke_color: None,
                    stroke_width: 2.0,
                    fill_color: Some("#F5C54280".to_owned()),
                    fill_blend: EmphasisFillBlend::Multiply,
                    padding: 2.0,
                    radius: 2.0,
                    progress: 1.0,
                    opacity: 1.0,
                }],
                ..Default::default()
            }),
        )
        .unwrap();
    assert_eq!(
        empty_eb, resting,
        "empty-rect span EmphasisBox must no-op cleanly"
    );

    let empty_spot = spot_sess
        .render_frame(
            &p1(),
            Some(&FrameState {
                spotlight: Some(SpotlightSpec {
                    cutouts: vec![SpotlightCutout {
                        region: EmphasisBoxRegion::Target {
                            target: FrameTarget::Span {
                                id: "empty-span".to_owned(),
                            },
                        },
                        padding: 2.0,
                        radius: 2.0,
                        weight: 1.0,
                    }],
                    dim_opacity: 0.2,
                    opacity: 1.0,
                }),
                ..Default::default()
            }),
        )
        .unwrap();
    assert_eq!(
        px(&empty_spot, sample_x, y_line0),
        px(&empty_spot, 195, 120),
        "empty-rect span SpotlightCutout must no-op cleanly (uniform dimmed wash everywhere)"
    );
}

#[cfg(feature = "raster")]
#[test]
fn diagram_dimmed_connector_label_knockout_prevents_stroke_bleedthrough() {
    let fonts = default_latin_fonts();
    let images = ImageAssets::new();

    // Horizontal red edge (`weight: 6`) from `a` (x=10..50) to `b` (x=270..310) at y=60:
    // - label 0 (at=0.5, x=160): opaque rounded `#e2e8f0` pill (w=44, h=24) -> MUST knock out when dimmed
    // - label 1 (at=0.22, x=98.4): unpainted `box` wrapping an opaque `#e2e8f0` pill -> MUST knock out when dimmed
    // - label 2 (at=0.78, x=221.6): hollow stroked box (no fill) -> MUST NOT knock out
    // - label 3 (at=0.5, offset_y=-30): bare `text` label -> sanity check (no fill)
    let spec = json!({
        "defaultPageSize": { "width": 320.0, "height": 140.0 },
        "themes": chart_themes(),
        "defaultTheme": "light",
        "pages": [{
            "type": "page",
            "id": "p1",
            "root": {
                "type": "diagram",
                "id": "diag",
                "child": {
                    "type": "box",
                    "width": 320.0,
                    "height": 140.0,
                    "child": {
                        "type": "layer",
                        "children": [
                            {
                                "inset": { "top": 40.0, "left": 10.0, "right": 0.0, "bottom": 0.0 },
                                "node": { "type": "box", "anchor": "a", "width": 40.0, "height": 40.0, "fill": { "type": "solid", "color": "#cbd5e1" } }
                            },
                            {
                                "inset": { "top": 40.0, "left": 270.0, "right": 0.0, "bottom": 0.0 },
                                "node": { "type": "box", "anchor": "b", "width": 40.0, "height": 40.0, "fill": { "type": "solid", "color": "#cbd5e1" } }
                            }
                        ]
                    }
                },
                "connectors": [{
                    "type": "edge",
                    "from": { "anchor": "a", "side": "right" },
                    "to": { "anchor": "b", "side": "left" },
                    "stroke": { "weight": 6.0, "color": "#dc2626", "style": "solid" },
                    "endArrow": "triangle",
                    "labels": [
                        {
                            "at": 0.5,
                            "node": {
                                "type": "box",
                                "id": "pill-opaque",
                                "width": 44.0,
                                "height": 24.0,
                                "radius": 6.0,
                                "fill": { "type": "solid", "color": "#e2e8f0" }
                            }
                        },
                        {
                            "at": 0.22,
                            "node": {
                                "type": "box",
                                "id": "pill-wrapped",
                                "child": {
                                    "type": "box",
                                    "width": 28.0,
                                    "height": 20.0,
                                    "fill": { "type": "solid", "color": "#e2e8f0" }
                                }
                            }
                        },
                        {
                            "at": 0.78,
                            "node": {
                                "type": "box",
                                "id": "pill-hollow",
                                "width": 28.0,
                                "height": 20.0,
                                "stroke": {
                                    "top": { "weight": 1.0, "color": "#1e3a8a", "style": "solid" },
                                    "right": { "weight": 1.0, "color": "#1e3a8a", "style": "solid" },
                                    "bottom": { "weight": 1.0, "color": "#1e3a8a", "style": "solid" },
                                    "left": { "weight": 1.0, "color": "#1e3a8a", "style": "solid" }
                                }
                            }
                        },
                        {
                            "at": 0.5,
                            "offset": { "x": 0.0, "y": -30.0 },
                            "node": {
                                "type": "text",
                                "id": "lbl-bare-text",
                                "textStyle": "body",
                                "runs": [{ "type": "text", "text": "edge" }]
                            }
                        }
                    ]
                }]
            }
        }]
    });

    let compiled = compile(&spec.to_string(), &fonts, &images).unwrap();
    let mut session = compiled
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.0 },
        })
        .unwrap();

    let resting = session.render_frame(&p1(), None).unwrap();
    let px = |frame: &RasterFrame, x: u32, y: u32| -> [u8; 4] {
        let i = ((y * frame.width.get() + x) * 4) as usize;
        [
            frame.pixels[i],
            frame.pixels[i + 1],
            frame.pixels[i + 2],
            frame.pixels[i + 3],
        ]
    };

    // 1. Resting parity when overrides are identity.
    let identity = session
        .render_frame(
            &p1(),
            Some(&FrameState {
                overrides: vec![
                    TargetOverride {
                        opacity: Some(1.0),
                        ..ov(FrameTarget::DiagramConnector {
                            id: "diag".to_owned(),
                            index: 0,
                        })
                    },
                    TargetOverride {
                        opacity: Some(1.0),
                        ..ov(FrameTarget::Node {
                            id: "pill-opaque".to_owned(),
                        })
                    },
                ],
                ..Default::default()
            }),
        )
        .unwrap();
    assert_eq!(identity, resting);

    // 2. Dim edge + all labels together to 0.28: opaque pills MUST have zero red bleed-through,
    //    while hollow box keeps the dimmed red stroke intact.
    let dimmed = session
        .render_frame(
            &p1(),
            Some(&FrameState {
                overrides: vec![
                    TargetOverride {
                        opacity: Some(0.28),
                        ..ov(FrameTarget::DiagramConnector {
                            id: "diag".to_owned(),
                            index: 0,
                        })
                    },
                    TargetOverride {
                        opacity: Some(0.28),
                        ..ov(FrameTarget::Node {
                            id: "pill-opaque".to_owned(),
                        })
                    },
                    TargetOverride {
                        opacity: Some(0.28),
                        ..ov(FrameTarget::Node {
                            id: "pill-wrapped".to_owned(),
                        })
                    },
                    TargetOverride {
                        opacity: Some(0.28),
                        ..ov(FrameTarget::Node {
                            id: "pill-hollow".to_owned(),
                        })
                    },
                ],
                ..Default::default()
            }),
        )
        .unwrap();
    assert_all_opaque(&dimmed);

    // Inside `pill-opaque` (center x=160, y=60 is on stroke centerline; y=53 is off stroke centerline):
    let pill_center = px(&dimmed, 160, 60);
    let pill_off_stroke = px(&dimmed, 160, 53);
    assert_eq!(
        pill_center, pill_off_stroke,
        "dimmed opaque pill centerline must match off-stroke pill pixel (zero red bleed-through: center={pill_center:?}, off={pill_off_stroke:?})"
    );
    assert!(
        pill_center[0] <= pill_center[2],
        "dimmed `#e2e8f0` pill must stay cool slate, not red-tinted ({pill_center:?})"
    );

    // Inside `pill-wrapped` (at=0.22 => x=50 + 0.22*220 = 98.4, y=60):
    let wrapped_center = px(&dimmed, 98, 60);
    let wrapped_off_stroke = px(&dimmed, 98, 53);
    assert_eq!(
        wrapped_center, wrapped_off_stroke,
        "wrapped opaque pill centerline must also have zero red bleed-through (center={wrapped_center:?}, off={wrapped_off_stroke:?})"
    );

    // Inside `pill-hollow` (at=0.78 => x=50 + 0.78*220 = 221.6, y=60): NO fill => MUST NOT knock out!
    let hollow_center = px(&dimmed, 222, 60);
    assert!(
        u16::from(hollow_center[0]) > u16::from(hollow_center[2]) + 35,
        "hollow stroked label must NOT knock out connector stroke (got {hollow_center:?})"
    );

    // Exposed dimmed edge between pills (x=125, y=60) still renders dimmed red.
    let exposed_edge = px(&dimmed, 125, 60);
    assert!(
        u16::from(exposed_edge[0]) > u16::from(exposed_edge[2]) + 35,
        "exposed edge between pills must remain visible (got {exposed_edge:?})"
    );

    // 3. Hidden label (`opacity: 0.0`) over visible edge (`opacity: 1.0`) leaves stroke uninterrupted.
    let hidden_label = session
        .render_frame(
            &p1(),
            Some(&FrameState {
                overrides: vec![TargetOverride {
                    opacity: Some(0.0),
                    ..ov(FrameTarget::Node {
                        id: "pill-opaque".to_owned(),
                    })
                }],
                ..Default::default()
            }),
        )
        .unwrap();
    let hidden_center = px(&hidden_label, 160, 60);
    assert!(
        hidden_center[0] > 200 && hidden_center[1] < 60 && hidden_center[2] < 60,
        "hidden opaque pill (opacity=0) must leave full red stroke uninterrupted (got {hidden_center:?})"
    );

    // 4. Independent label fade-in (`edge = 1.0`, `label = 0.25` vs `0.75`) ramps smoothly with no 1-frame snap.
    let fade_25 = session
        .render_frame(
            &p1(),
            Some(&FrameState {
                overrides: vec![TargetOverride {
                    opacity: Some(0.25),
                    ..ov(FrameTarget::Node {
                        id: "pill-opaque".to_owned(),
                    })
                }],
                ..Default::default()
            }),
        )
        .unwrap();
    let fade_75 = session
        .render_frame(
            &p1(),
            Some(&FrameState {
                overrides: vec![TargetOverride {
                    opacity: Some(0.75),
                    ..ov(FrameTarget::Node {
                        id: "pill-opaque".to_owned(),
                    })
                }],
                ..Default::default()
            }),
        )
        .unwrap();
    let f25 = px(&fade_25, 160, 60);
    let f75 = px(&fade_75, 160, 60);
    // At 0.25 over 1.0 edge, red stroke is still visibly present (no instant pop to 0),
    // and strictly stronger than at 0.75.
    assert!(
        u16::from(f25[0]) > u16::from(f25[2]) + 40,
        "independent fade-in at 0.25 must smoothly retain stroke without snapping to blank (got {f25:?})"
    );
    assert!(
        f25[2] < f75[2] && f75[2] < px(&resting, 160, 60)[2],
        "independent fade-in must progress monotonically toward resting pill (f25={f25:?}, f75={f75:?}, rest={:?})",
        px(&resting, 160, 60)
    );

    // 5. Transformed dimmed pill (`translate_y: 30`) moves knockout with the pill, restoring dimmed stroke at y=60.
    let shifted = session
        .render_frame(
            &p1(),
            Some(&FrameState {
                overrides: vec![
                    TargetOverride {
                        opacity: Some(0.28),
                        ..ov(FrameTarget::DiagramConnector {
                            id: "diag".to_owned(),
                            index: 0,
                        })
                    },
                    TargetOverride {
                        opacity: Some(0.28),
                        transform: Some(Transform2D {
                            translate_y: 30.0,
                            ..Default::default()
                        }),
                        ..ov(FrameTarget::Node {
                            id: "pill-opaque".to_owned(),
                        })
                    },
                ],
                ..Default::default()
            }),
        )
        .unwrap();
    assert_eq!(
        px(&shifted, 160, 60),
        exposed_edge,
        "translating dimmed pill off the edge must restore the dimmed edge stroke at y=60"
    );
}

#[cfg(feature = "raster")]
#[test]
fn diagram_bus_crossbar_subspans_dim_by_fed_branch_max_opacity_horizontal_and_vertical() {
    let fonts = default_latin_fonts();
    let images = ImageAssets::new();

    // Horizontal bus (conn 0, solid `#2563eb`, weight 6):
    //   src `hub` bottom center at (160, 40); offset bend 40 => y_bar = 80.
    //   Branch 0 -> `b0` top center (60, 120)
    //   Branch 1 -> `b1` top center (190, 120), with opaque `#e2e8f0` pill at `at: 0.0` (w=80 => x=150..230, covering trunk x=160!)
    //   Branch 2 -> `b2` top center (300, 120), NO pill (tests zero T-junction/L-corner double-paint!)
    // Vertical bus (conn 1, dashed `#dc2626`, weight 4):
    //   src `vhub` right center at (370, 100); offset bend 30 => x_bar = 400.
    //   Branch 0 -> `v0` left center (440, 40)
    //   Branch 1 -> `v1` left center (440, 130)
    //   Branch 2 -> `v2` left center (440, 190)
    let spec = json!({
        "defaultPageSize": { "width": 500.0, "height": 230.0 },
        "themes": chart_themes(),
        "defaultTheme": "light",
        "pages": [{
            "type": "page",
            "id": "p1",
            "root": {
                "type": "diagram",
                "id": "diag",
                "child": {
                    "type": "box",
                    "width": 500.0,
                    "height": 230.0,
                    "child": {
                        "type": "layer",
                        "children": [
                            { "inset": { "top": 10.0, "left": 130.0, "right": 0.0, "bottom": 0.0 }, "node": { "type": "box", "anchor": "hub", "width": 60.0, "height": 30.0, "fill": { "type": "solid", "color": "#cbd5e1" } } },
                            { "inset": { "top": 120.0, "left": 40.0, "right": 0.0, "bottom": 0.0 }, "node": { "type": "box", "anchor": "b0", "width": 40.0, "height": 30.0, "fill": { "type": "solid", "color": "#cbd5e1" } } },
                            { "inset": { "top": 120.0, "left": 170.0, "right": 0.0, "bottom": 0.0 }, "node": { "type": "box", "anchor": "b1", "width": 40.0, "height": 30.0, "fill": { "type": "solid", "color": "#cbd5e1" } } },
                            { "inset": { "top": 120.0, "left": 280.0, "right": 0.0, "bottom": 0.0 }, "node": { "type": "box", "anchor": "b2", "width": 40.0, "height": 30.0, "fill": { "type": "solid", "color": "#cbd5e1" } } },
                            { "inset": { "top": 85.0, "left": 340.0, "right": 0.0, "bottom": 0.0 }, "node": { "type": "box", "anchor": "vhub", "width": 30.0, "height": 30.0, "fill": { "type": "solid", "color": "#cbd5e1" } } },
                            { "inset": { "top": 25.0, "left": 440.0, "right": 0.0, "bottom": 0.0 }, "node": { "type": "box", "anchor": "v0", "width": 30.0, "height": 30.0, "fill": { "type": "solid", "color": "#cbd5e1" } } },
                            { "inset": { "top": 115.0, "left": 440.0, "right": 0.0, "bottom": 0.0 }, "node": { "type": "box", "anchor": "v1", "width": 30.0, "height": 30.0, "fill": { "type": "solid", "color": "#cbd5e1" } } },
                            { "inset": { "top": 175.0, "left": 440.0, "right": 0.0, "bottom": 0.0 }, "node": { "type": "box", "anchor": "v2", "width": 30.0, "height": 30.0, "fill": { "type": "solid", "color": "#cbd5e1" } } }
                        ]
                    }
                },
                "connectors": [
                    {
                        "type": "bus",
                        "from": { "anchor": "hub", "side": "bottom" },
                        "bend": { "type": "offset", "value": 40.0 },
                        "stroke": { "weight": 6.0, "color": "#2563eb", "style": "solid" },
                        "endArrow": "triangle",
                        "branches": [
                            { "to": { "anchor": "b0", "side": "top" } },
                            {
                                "to": { "anchor": "b1", "side": "top" },
                                "labels": [{
                                    "at": 0.0,
                                    "node": {
                                        "type": "box",
                                        "id": "b1-pill",
                                        "width": 80.0,
                                        "height": 20.0,
                                        "fill": { "type": "solid", "color": "#e2e8f0" }
                                    }
                                }]
                            },
                            { "to": { "anchor": "b2", "side": "top" } }
                        ]
                    },
                    {
                        "type": "bus",
                        "from": { "anchor": "vhub", "side": "right" },
                        "bend": { "type": "offset", "value": 30.0 },
                        "stroke": { "weight": 4.0, "color": "#dc2626", "style": "dashed" },
                        "endArrow": "triangle",
                        "branches": [
                            { "to": { "anchor": "v0", "side": "left" } },
                            { "to": { "anchor": "v1", "side": "left" } },
                            { "to": { "anchor": "v2", "side": "left" } }
                        ]
                    }
                ]
            }
        }]
    });

    let compiled = compile(&spec.to_string(), &fonts, &images).unwrap();
    let mut session = compiled
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.0 },
        })
        .unwrap();

    let resting = session.render_frame(&p1(), None).unwrap();
    let px = |frame: &RasterFrame, x: u32, y: u32| -> [u8; 4] {
        let i = ((y * frame.width.get() + x) * 4) as usize;
        [
            frame.pixels[i],
            frame.pixels[i + 1],
            frame.pixels[i + 2],
            frame.pixels[i + 3],
        ]
    };
    let is_full_blue = |p: [u8; 4]| p[0] < 60 && p[1] < 130 && p[2] > 210;
    let is_dim25_blue = |p: [u8; 4]| {
        p[0] > 180 && p[0] < 220 && p[2] > 235 && u16::from(p[2]) > u16::from(p[0]) + 25
    };

    // 1. Horizontal bus: highlight Branch 0 (1.0), dim Branch 1 & 2 (0.25) + Branch 1 pill (0.25).
    let hl_b0 = session
        .render_frame(
            &p1(),
            Some(&FrameState {
                overrides: vec![
                    TargetOverride {
                        opacity: Some(0.25),
                        ..ov(FrameTarget::DiagramBusBranch {
                            id: "diag".to_owned(),
                            connector_index: 0,
                            branch_index: 1,
                        })
                    },
                    TargetOverride {
                        opacity: Some(0.25),
                        ..ov(FrameTarget::DiagramBusBranch {
                            id: "diag".to_owned(),
                            connector_index: 0,
                            branch_index: 2,
                        })
                    },
                    TargetOverride {
                        opacity: Some(0.25),
                        ..ov(FrameTarget::Node {
                            id: "b1-pill".to_owned(),
                        })
                    },
                ],
                ..Default::default()
            }),
        )
        .unwrap();
    assert_all_opaque(&hl_b0);
    // Trunk (160, 55) & left crossbar (100, 80) & drop 0 (60, 100) stay full blue.
    assert!(
        is_full_blue(px(&hl_b0, 160, 55)),
        "trunk must stay full 1.0 blue"
    );
    assert!(
        is_full_blue(px(&hl_b0, 100, 80)),
        "left crossbar feeding b0 must stay full 1.0 blue"
    );
    assert!(
        is_full_blue(px(&hl_b0, 60, 100)),
        "drop 0 must stay full 1.0 blue"
    );
    // Right crossbar (260, 80) and drop 2 (300, 100) must BOTH be dimmed 0.25 blue!
    let right_bar = px(&hl_b0, 260, 80);
    let drop2 = px(&hl_b0, 300, 100);
    assert!(
        is_dim25_blue(right_bar),
        "right crossbar feeding only dimmed b1/b2 must dim to 0.25 (got {right_bar:?})"
    );
    assert_eq!(
        right_bar, drop2,
        "dimmed right crossbar must match dimmed drop 2 exactly"
    );
    // Corner at (299, 81) where right crossbar meets drop 2 must NOT double-paint darker than 0.25!
    let corner2 = px(&hl_b0, 299, 81);
    assert_eq!(
        corner2, drop2,
        "dimmed crossbar + dimmed drop corner must not double-paint (corner={corner2:?}, drop={drop2:?})"
    );
    // Dimmed `b1-pill` covers trunk junction (160, 80) AND left crossbar (155, 80) with ZERO 1.0-blue bleed-through!
    let pill_over_junction = px(&hl_b0, 160, 80);
    let pill_over_left_bar = px(&hl_b0, 155, 80);
    let pill_clean = px(&hl_b0, 210, 74);
    assert_eq!(
        pill_over_junction, pill_clean,
        "dimmed sibling pill over 1.0 bus junction must have zero bleed-through (j={pill_over_junction:?}, clean={pill_clean:?})"
    );
    assert_eq!(
        pill_over_left_bar, pill_clean,
        "dimmed sibling pill over 1.0 left crossbar must have zero bleed-through (l={pill_over_left_bar:?}, clean={pill_clean:?})"
    );

    // 2. Highlight Branch 1 (1.0), dim Branch 0 & 2 (0.25): inner right span [160..190] stays 1.0 while wings dim!
    let hl_b1 = session
        .render_frame(
            &p1(),
            Some(&FrameState {
                overrides: vec![
                    TargetOverride {
                        opacity: Some(0.25),
                        ..ov(FrameTarget::DiagramBusBranch {
                            id: "diag".to_owned(),
                            connector_index: 0,
                            branch_index: 0,
                        })
                    },
                    TargetOverride {
                        opacity: Some(0.25),
                        ..ov(FrameTarget::DiagramBusBranch {
                            id: "diag".to_owned(),
                            connector_index: 0,
                            branch_index: 2,
                        })
                    },
                ],
                ..Default::default()
            }),
        )
        .unwrap();
    assert!(
        is_dim25_blue(px(&hl_b1, 100, 80)),
        "left wing must dim when only b1 is highlighted"
    );
    assert!(
        is_dim25_blue(px(&hl_b1, 260, 80)),
        "outer right wing [190..300] must dim when only b1 is highlighted"
    );
    assert!(
        is_full_blue(px(&hl_b1, 160, 55)),
        "trunk must stay full 1.0 blue"
    );
    assert!(
        is_full_blue(px(&hl_b1, 190, 100)),
        "b1 drop must stay full 1.0 blue"
    );

    // 3. Highlight Branch 2 (1.0), dim Branch 0 & 1 (0.25): ENTIRE right arm [160..300] stays 1.0!
    let hl_b2 = session
        .render_frame(
            &p1(),
            Some(&FrameState {
                overrides: vec![
                    TargetOverride {
                        opacity: Some(0.25),
                        ..ov(FrameTarget::DiagramBusBranch {
                            id: "diag".to_owned(),
                            connector_index: 0,
                            branch_index: 0,
                        })
                    },
                    TargetOverride {
                        opacity: Some(0.25),
                        ..ov(FrameTarget::DiagramBusBranch {
                            id: "diag".to_owned(),
                            connector_index: 0,
                            branch_index: 1,
                        })
                    },
                    TargetOverride {
                        opacity: Some(0.25),
                        ..ov(FrameTarget::Node {
                            id: "b1-pill".to_owned(),
                        })
                    },
                ],
                ..Default::default()
            }),
        )
        .unwrap();
    assert!(
        is_dim25_blue(px(&hl_b2, 100, 80)),
        "left wing must dim when only b2 is highlighted"
    );
    assert!(
        is_full_blue(px(&hl_b2, 260, 80)),
        "right arm feeding b2 must stay full 1.0 blue"
    );
    assert!(
        is_dim25_blue(px(&hl_b2, 190, 100)),
        "b1 drop must dim to 0.25"
    );

    // 4. All branches dimmed to 0.25 => trunk ALSO dims to 0.25 (tree max-propagation) with zero double-paint!
    let all_dim = session
        .render_frame(
            &p1(),
            Some(&FrameState {
                overrides: vec![
                    TargetOverride {
                        opacity: Some(0.25),
                        ..ov(FrameTarget::DiagramBusBranch {
                            id: "diag".to_owned(),
                            connector_index: 0,
                            branch_index: 0,
                        })
                    },
                    TargetOverride {
                        opacity: Some(0.25),
                        ..ov(FrameTarget::DiagramBusBranch {
                            id: "diag".to_owned(),
                            connector_index: 0,
                            branch_index: 1,
                        })
                    },
                    TargetOverride {
                        opacity: Some(0.25),
                        ..ov(FrameTarget::DiagramBusBranch {
                            id: "diag".to_owned(),
                            connector_index: 0,
                            branch_index: 2,
                        })
                    },
                ],
                ..Default::default()
            }),
        )
        .unwrap();
    assert_eq!(
        px(&all_dim, 160, 55),
        px(&all_dim, 260, 80),
        "trunk must dim to max(branch opacities) = 0.25 when all branches are dimmed"
    );

    // 5. All branches hidden (0.0) => zero blue pixels anywhere on bus 0 (including trunk & crossbar).
    let all_hidden = session
        .render_frame(
            &p1(),
            Some(&FrameState {
                overrides: vec![
                    TargetOverride {
                        opacity: Some(0.0),
                        ..ov(FrameTarget::DiagramBusBranch {
                            id: "diag".to_owned(),
                            connector_index: 0,
                            branch_index: 0,
                        })
                    },
                    TargetOverride {
                        opacity: Some(0.0),
                        ..ov(FrameTarget::DiagramBusBranch {
                            id: "diag".to_owned(),
                            connector_index: 0,
                            branch_index: 1,
                        })
                    },
                    TargetOverride {
                        opacity: Some(0.0),
                        ..ov(FrameTarget::DiagramBusBranch {
                            id: "diag".to_owned(),
                            connector_index: 0,
                            branch_index: 2,
                        })
                    },
                ],
                ..Default::default()
            }),
        )
        .unwrap();
    let any_blue = |p: [u8; 4]| u16::from(p[2]) > u16::from(p[0]) + 15;
    assert_eq!(
        count_color_in_rect(&all_hidden, 40, 40, 320, 120, any_blue),
        0,
        "all-zero bus branches must hide trunk, crossbar, and drops completely"
    );

    // 6. Vertical dashed bus (conn 1): highlight v0 (y=40, 1.0), dim v1 (y=130, 0.25) & v2 (y=190, 0.25).
    //    Upper vertical crossbar [40..100] must match resting bit-for-bit (0 px dash drift);
    //    lower vertical crossbar [100..190] must dim to 0.25 with exact resting dash ON/OFF mask!
    let v_hl = session
        .render_frame(
            &p1(),
            Some(&FrameState {
                overrides: vec![
                    TargetOverride {
                        opacity: Some(0.25),
                        ..ov(FrameTarget::DiagramBusBranch {
                            id: "diag".to_owned(),
                            connector_index: 1,
                            branch_index: 1,
                        })
                    },
                    TargetOverride {
                        opacity: Some(0.25),
                        ..ov(FrameTarget::DiagramBusBranch {
                            id: "diag".to_owned(),
                            connector_index: 1,
                            branch_index: 2,
                        })
                    },
                ],
                ..Default::default()
            }),
        )
        .unwrap();
    assert!(
        rect_pixels_equal(&v_hl, &resting, 396, 42, 404, 96),
        "highlighted upper arm of vertical dashed bus must match resting bit-for-bit (0 px dash drift)"
    );
    let mut lower_on_count = 0_usize;
    let mut lower_off_count = 0_usize;
    for y in 105..185 {
        let rest_p = px(&resting, 400, y);
        let dim_p = px(&v_hl, 400, y);
        if rest_p[0] > 180 && rest_p[2] < 100 {
            // Resting dash ON => dimmed red (0.25), never full red!
            assert!(
                dim_p[0] > 200 && dim_p[2] > 175 && u16::from(dim_p[0]) > u16::from(dim_p[2]) + 25,
                "lower vertical crossbar dash ON at y={y} must dim to 0.25 red (got {dim_p:?})"
            );
            lower_on_count += 1;
        } else if rest_p == [255, 255, 255, 255] {
            // Resting dash OFF => stays pure white (0 px dash drift)!
            assert_eq!(
                dim_p,
                [255, 255, 255, 255],
                "lower vertical crossbar dash OFF at y={y} must stay white (0 px dash drift)"
            );
            lower_off_count += 1;
        }
    }
    assert!(
        lower_on_count >= 15 && lower_off_count >= 15,
        "vertical dashed crossbar must sample both ON ({lower_on_count}) and OFF ({lower_off_count}) dash intervals"
    );

    // 7. Mid-crossfade (`DiagramConnector.opacity = 0.6` + Branch 1 & 2 rel `0.4` + pill `0.24`):
    //    effective right crossbar = 0.24, effective left crossbar = 0.6, pill has zero bleed-through.
    let crossfade = session
        .render_frame(
            &p1(),
            Some(&FrameState {
                overrides: vec![
                    TargetOverride {
                        opacity: Some(0.6),
                        ..ov(FrameTarget::DiagramConnector {
                            id: "diag".to_owned(),
                            index: 0,
                        })
                    },
                    TargetOverride {
                        opacity: Some(0.4),
                        ..ov(FrameTarget::DiagramBusBranch {
                            id: "diag".to_owned(),
                            connector_index: 0,
                            branch_index: 1,
                        })
                    },
                    TargetOverride {
                        opacity: Some(0.4),
                        ..ov(FrameTarget::DiagramBusBranch {
                            id: "diag".to_owned(),
                            connector_index: 0,
                            branch_index: 2,
                        })
                    },
                    TargetOverride {
                        opacity: Some(0.24),
                        ..ov(FrameTarget::Node {
                            id: "b1-pill".to_owned(),
                        })
                    },
                ],
                ..Default::default()
            }),
        )
        .unwrap();
    assert_eq!(
        px(&crossfade, 160, 80),
        px(&crossfade, 210, 74),
        "mid-crossfade dimmed pill over bus junction must have zero bleed-through"
    );
    assert!(
        px(&crossfade, 100, 80)[0] < px(&crossfade, 260, 80)[0],
        "mid-crossfade left crossbar (eff 0.6) must be visibly stronger than right crossbar (eff 0.24)"
    );

    // 8. Simultaneous `connector_reveal` (`progress = 0.65`) + branch dimming (`v0 = 1.0, v1 = 0.25, v2 = 0.0`):
    //    hidden far branch v2 (`op = 0.0`) emits zero ink past v1 (`y > 134`).
    let v_rev = session
        .render_frame(
            &p1(),
            Some(&FrameState {
                overrides: vec![
                    TargetOverride {
                        stroke_reveal: Some(stroke_rev(0.65)),
                        ..ov(FrameTarget::DiagramConnector {
                            id: "diag".to_owned(),
                            index: 1,
                        })
                    },
                    TargetOverride {
                        opacity: Some(0.25),
                        ..ov(FrameTarget::DiagramBusBranch {
                            id: "diag".to_owned(),
                            connector_index: 1,
                            branch_index: 1,
                        })
                    },
                    TargetOverride {
                        opacity: Some(0.0),
                        ..ov(FrameTarget::DiagramBusBranch {
                            id: "diag".to_owned(),
                            connector_index: 1,
                            branch_index: 2,
                        })
                    },
                ],
                ..Default::default()
            }),
        )
        .unwrap();
    let any_red = |p: [u8; 4]| u16::from(p[0]) > u16::from(p[2]) + 15;
    assert_eq!(
        count_color_in_rect(&v_rev, 396, 134, 440, 200, any_red),
        0,
        "hidden branch v2 (opacity=0) must emit zero ink beyond v1 during simultaneous stroke_reveal"
    );
    assert!(
        count_color_in_rect(&v_rev, 396, 40, 405, 100, any_red) > 0,
        "visible upper arm v0 must still reveal during simultaneous stroke_reveal + branch dimming"
    );
}

#[cfg(feature = "raster")]
#[test]
fn matte_aware_off_center_camera_renders_asymmetric_matte_clip_gradient_spotlight_and_emphasis() {
    let fonts = default_latin_fonts();
    let spec = json!({
        "defaultPageSize": { "width": 612.0, "height": 792.0 },
        "themes": base_themes(),
        "defaultTheme": "light",
        "pages": [{
            "type": "page",
            "id": "p1",
            "fill": {
                "type": "linearGradient",
                "start": { "x": 0.0, "y": 0.5 },
                "end": { "x": 1.0, "y": 0.5 },
                "stops": [
                    { "offset": 0.0, "color": "#fef3c7" },
                    { "offset": 1.0, "color": "#dbeafe" }
                ]
            },
            "root": {
                "type": "layer",
                "children": [
                    {
                        "inset": { "top": 0.0, "right": 0.0, "bottom": 0.0, "left": 0.0 },
                        "node": {
                            "type": "box",
                            "id": "left-panel",
                            "width": 250.0,
                            "height": 300.0,
                            "fill": { "type": "solid", "color": "#dc2626" }
                        }
                    },
                    {
                        "inset": { "top": 0.0, "right": 0.0, "bottom": 0.0, "left": 350.0 },
                        "node": {
                            "type": "box",
                            "id": "right-panel",
                            "width": 262.0,
                            "height": 300.0,
                            "fill": { "type": "solid", "color": "#2563eb" }
                        }
                    }
                ]
            }
        }]
    });
    let compiled = compile(&spec.to_string(), &fonts, &ImageAssets::new()).unwrap();
    let mut session = compiled
        .raster_session(&RasterOptions {
            size: RasterSize::Canvas {
                width: 1920,
                height: 1080,
            },
        })
        .unwrap();

    // 1. Exact resting matte viewport rect `(-398, 0, 1408x792)` is byte-identical to `None`.
    let resting = session.render_frame(&p1(), None).unwrap();
    let resting_matte_rect = session
        .render_frame(
            &p1(),
            Some(&FrameState {
                camera: Some(CameraSpec {
                    rect: CameraRect {
                        x: -398.0,
                        y: 0.0,
                        width: 1408.0,
                        height: 792.0,
                    },
                }),
                ..FrameState::default()
            }),
        )
        .unwrap();
    assert_eq!(resting, resting_matte_rect);

    // 2. One-sided left matte when `vw < page_w` (`x = -32.5, y = 13.9, 484.3 x 272.41876`):
    //    `eff_scale ≈ 3.9645`, `pageLeft ≈ +128.8px`, `pageRight ≈ +2555px > 1920px`.
    let one_sided_left = session
        .render_frame(
            &p1(),
            Some(&FrameState {
                emphasis_boxes: vec![EmphasisBox {
                    region: EmphasisBoxRegion::Rect {
                        x: -20.0,
                        y: 40.0,
                        width: 652.0,
                        height: 100.0,
                    },
                    style: EmphasisStyle::Wash,
                    stroke_color: None,
                    stroke_width: 2.0,
                    fill_color: Some("#f59e0b80".to_owned()),
                    fill_blend: EmphasisFillBlend::SourceOver,
                    padding: 0.0,
                    radius: 0.0,
                    progress: 1.0,
                    opacity: 1.0,
                }],
                spotlight: Some(SpotlightSpec {
                    cutouts: vec![SpotlightCutout {
                        region: EmphasisBoxRegion::Target {
                            target: FrameTarget::Node {
                                id: "left-panel".to_owned(),
                            },
                        },
                        padding: 0.0,
                        radius: 0.0,
                        weight: 1.0,
                    }],
                    dim_opacity: 0.3,
                    opacity: 1.0,
                }),
                camera: Some(CameraSpec {
                    rect: CameraRect {
                        x: -32.5,
                        y: 13.9,
                        width: 484.3,
                        height: 272.41876,
                    },
                }),
                ..FrameState::default()
            }),
        )
        .unwrap();
    assert_all_opaque(&one_sided_left);
    // Left matte [0..124] stays pixel-identical to resting gradient (zero ink/wash/emphasis spill).
    assert!(rect_pixels_equal(
        &resting,
        &one_sided_left,
        0,
        0,
        124,
        1080
    ));
    // Left red panel begins at pageLeft ≈ 128.8px (outside emphasis band y=[103..500], check y=600).
    assert_eq!(px(&one_sided_left, 200, 600), [0xdc, 0x26, 0x26, 255]);
    // Right edge of canvas (x=1910, y=600) is inside the zoomed blue right panel (dimmed by spotlight, NOT resting matte!).
    assert_ne!(px(&one_sided_left, 1910, 600), px(&resting, 1910, 600));

    // 3. Asymmetric two-sided matte (`vw > page_w`, `x = -200, y = 0, 900 x 506.25`):
    //    `eff_scale = 1920/900 = 2.1333`, `pageLeft = 426.7px`, `pageRight = 1732.3px`
    //    (left matte 427px vs right matte 188px — strictly asymmetric).
    let asym_two_sided = session
        .render_frame(
            &p1(),
            Some(&FrameState {
                camera: Some(CameraSpec {
                    rect: CameraRect {
                        x: -200.0,
                        y: 0.0,
                        width: 900.0,
                        height: 506.25,
                    },
                }),
                ..FrameState::default()
            }),
        )
        .unwrap();
    assert_all_opaque(&asym_two_sided);
    assert!(rect_pixels_equal(
        &resting,
        &asym_two_sided,
        0,
        0,
        422,
        1080
    ));
    assert!(rect_pixels_equal(
        &resting,
        &asym_two_sided,
        1736,
        0,
        1920,
        1080
    ));
    // Left red panel occupies [427..960] -> check x=600, y=300.
    assert_eq!(px(&asym_two_sided, 600, 300), [0xdc, 0x26, 0x26, 255]);
    // Right blue panel occupies [1173..1732] -> check x=1650, y=300 (strictly right of resting pageRight=1377!).
    assert_eq!(px(&asym_two_sided, 1650, 300), [0x25, 0x63, 0xeb, 255]);
}

#[cfg(all(feature = "raster", feature = "svg"))]
fn compile_svg_scene(
    page_w: f32,
    page_h: f32,
    img_x: f32,
    img_y: f32,
    img_w: f32,
    img_h: f32,
    svg: &str,
) -> crate::CompiledDocument {
    let fonts = default_latin_fonts();
    let mut images = ImageAssets::new();
    images.insert("hero-svg", svg.as_bytes().to_vec());
    let spec = json!({
        "defaultPageSize": { "width": page_w, "height": page_h },
        "themes": base_themes(),
        "defaultTheme": "light",
        "pages": [{
            "type": "page",
            "id": "p1",
            "root": {
                "type": "layer",
                "children": [{
                    "inset": { "top": img_y, "right": 0.0, "bottom": 0.0, "left": img_x },
                    "node": {
                        "type": "box",
                        "width": img_w,
                        "height": img_h,
                        "child": {
                            "type": "image",
                            "id": "hero",
                            "key": "hero-svg",
                            "fit": "contain"
                        }
                    }
                }]
            }
        }]
    });
    compile(&spec.to_string(), &fonts, &images).unwrap()
}

#[cfg(all(feature = "raster", feature = "svg"))]
#[test]
fn scenario_2_whole_svg_draw_trace_then_fill_vs_fade_and_resting_parity() {
    let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 200 100" width="200" height="100">
        <path d="M 10 20 L 190 20" stroke="#dc2626" stroke-width="4" fill="none"/>
        <rect x="20" y="40" width="60" height="40" fill="#2563eb"/>
        <line x1="100" y1="60" x2="180" y2="60"/>
        <path d="M 100 80 L 180 80" stroke="#16a34a" stroke-opacity="0" stroke-width="6" fill="none"/>
        <rect x="100" y="70" width="40" height="20" fill="#16a34a" fill-opacity="0"/>
        <text x="110" y="45" font-family="Instrument Sans" font-size="22" fill="#7c3aed">HI</text>
    </svg>"##;

    let compiled = compile_svg_scene(240.0, 140.0, 20.0, 20.0, 200.0, 100.0, svg);
    let mut session = compiled
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.0 },
        })
        .unwrap();

    let resting = session.render_frame(&p1(), None).unwrap();

    let render_mode = |sess: &mut crate::raster::RasterSession,
                       progress: f32,
                       fill_mode: SvgDrawFillMode,
                       order: SvgDrawOrder| {
        sess.render_frame(
            &p1(),
            Some(&FrameState {
                overrides: vec![TargetOverride {
                    stroke_reveal: Some(StrokeReveal {
                        progress,
                        fill_mode: Some(fill_mode),
                        order: Some(order),
                    }),
                    ..ov(FrameTarget::Node {
                        id: "hero".to_owned(),
                    })
                }],
                ..FrameState::default()
            }),
        )
        .unwrap()
    };

    let is_red = |p: [u8; 4]| u16::from(p[0]) > u16::from(p[2]) + 40;
    let is_blue = |p: [u8; 4]| u16::from(p[2]) > u16::from(p[0]) + 40;
    let is_non_white = |p: [u8; 4]| p[0] < 250 || p[1] < 250 || p[2] < 250;

    // 1. progress = 0.0 paints zero SVG pixels under both modes.
    for mode in [SvgDrawFillMode::TraceThenFill, SvgDrawFillMode::Fade] {
        let zero = render_mode(&mut session, 0.0, mode, SvgDrawOrder::Sequential);
        assert_eq!(
            count_color_in_rect(&zero, 0, 0, 240, 140, is_non_white),
            0,
            "progress=0.0 must paint zero SVG pixels under {mode:?}"
        );
    }

    // 2. progress = 0.35 under TraceThenFill vs Fade (Parallel so both red line and blue rect are mid-stroke).
    let ttf_35 = render_mode(
        &mut session,
        0.35,
        SvgDrawFillMode::TraceThenFill,
        SvgDrawOrder::Parallel,
    );
    let fade_35 = render_mode(
        &mut session,
        0.35,
        SvgDrawFillMode::Fade,
        SvgDrawOrder::Parallel,
    );

    // Both modes partially draw the red stroke (present on left, absent on far right).
    assert!(count_color_in_rect(&ttf_35, 30, 36, 110, 44, is_red) > 0);
    assert_eq!(count_color_in_rect(&ttf_35, 160, 36, 210, 44, is_red), 0);
    assert!(count_color_in_rect(&fade_35, 30, 36, 110, 44, is_red) > 0);
    assert_eq!(count_color_in_rect(&fade_35, 160, 36, 210, 44, is_red), 0);

    // TraceThenFill draws blue synthetic outline on rect border while interior center stays white;
    // Fade draws zero blue pixels at progress = 0.35 (fill_alpha = 0, no synthetic trace).
    let ttf_rect_blue = count_color_in_rect(&ttf_35, 38, 58, 102, 102, is_blue);
    let fade_rect_blue = count_color_in_rect(&fade_35, 38, 58, 102, 102, is_blue);
    assert!(
        ttf_rect_blue > 0,
        "TraceThenFill at 0.35 must paint synthetic trace contour on fill-only rect"
    );
    assert_eq!(
        px(&ttf_35, 70, 80),
        [255, 255, 255, 255],
        "fill-only rect interior must remain unfilled at progress=0.35 (fill_alpha=0)"
    );
    assert_eq!(
        fade_rect_blue, 0,
        "Fade at 0.35 must omit synthetic trace contours on fill-only rect"
    );

    // Unstroked zero-area <line> (page y=80, x=120..200) and zero-opacity green paths must emit zero ink!
    assert_eq!(
        count_color_in_rect(&ttf_35, 118, 76, 202, 105, is_non_white),
        0,
        "unstroked <line> and zero-opacity stroke/fill paths must never flash ink"
    );

    // 3. progress = 0.75 shows partially faded fill in rect interior (neither white nor resting solid blue).
    let rest_center = px(&resting, 70, 80);
    assert_eq!(rest_center, [0x25, 0x63, 0xeb, 255]);
    for mode in [SvgDrawFillMode::TraceThenFill, SvgDrawFillMode::Fade] {
        let mid_75 = render_mode(&mut session, 0.75, mode, SvgDrawOrder::Sequential);
        let c = px(&mid_75, 70, 80);
        assert!(
            c[0] > rest_center[0] && c[0] < 255,
            "progress=0.75 under {mode:?} must show partially faded fill, got {c:?}"
        );
    }

    // 4. progress = 1.0 matches resting render bit-for-bit.
    for mode in [SvgDrawFillMode::TraceThenFill, SvgDrawFillMode::Fade] {
        let full = render_mode(&mut session, 1.0, mode, SvgDrawOrder::Sequential);
        assert_eq!(
            full, resting,
            "progress=1.0 under {mode:?} must match resting output bit-for-bit"
        );
    }
}

#[cfg(all(feature = "raster", feature = "svg"))]
#[test]
fn scenario_3_svg_sequential_vs_parallel_and_zero_drift_dashes() {
    let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 200 160" width="200" height="160">
        <g id="strokes">
            <line x1="10" y1="20" x2="190" y2="20" stroke="#dc2626" stroke-width="3" stroke-dasharray="4 3"/>
            <path d="M 10 60 C 70 35, 130 85, 190 60" stroke="#2563eb" stroke-width="3" fill="none" stroke-dasharray="4 2 1 2" stroke-dashoffset="1.5"/>
            <circle cx="55" cy="120" r="24" stroke="#16a34a" stroke-width="3" fill="none" stroke-dasharray="6 4" stroke-dashoffset="-3.5"/>
            <path d="M 110 120 L 190 120" stroke="#9333ea" stroke-width="4" fill="none" stroke-dasharray="0 6" stroke-linecap="round"/>
        </g>
    </svg>"##;

    let compiled = compile_svg_scene(240.0, 200.0, 20.0, 20.0, 200.0, 160.0, svg);
    let mut session = compiled
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 2.0 },
        })
        .unwrap();

    let resting = session.render_frame(&p1(), None).unwrap();

    let render_order =
        |sess: &mut crate::raster::RasterSession, progress: f32, order: SvgDrawOrder| {
            sess.render_frame(
                &p1(),
                Some(&FrameState {
                    overrides: vec![TargetOverride {
                        stroke_reveal: Some(StrokeReveal {
                            progress,
                            fill_mode: None,
                            order: Some(order),
                        }),
                        ..ov(FrameTarget::SvgElement {
                            id: "hero".to_owned(),
                            element_id: "strokes".to_owned(),
                        })
                    }],
                    ..FrameState::default()
                }),
            )
            .unwrap()
        };

    let is_ink = |p: [u8; 4]| p[0] < 245 || p[1] < 245 || p[2] < 245;

    // Band coordinates in 2x pixel space (origin offset (40, 40)):
    // Red line: y = 80 -> band [68..92], x = [56..424]
    // Blue cubic: y = 160 +/- 35 -> band [115..205], x = [56..424]
    // Green circle: cx=150, cy=280, r=48 -> band [220..340], x = [90..210]
    // Purple dots: y=280, x=260..420 -> band [268..292], x = [250..430]
    let seq_25 = render_order(&mut session, 0.25, SvgDrawOrder::Sequential);
    let par_25 = render_order(&mut session, 0.25, SvgDrawOrder::Parallel);
    let par_999 = render_order(&mut session, 0.999, SvgDrawOrder::Parallel);

    // Sequential at 0.25: red line is partially drawn; blue cubic, green circle, purple dots are unstarted.
    let rest_red = count_color_in_rect(&resting, 56, 68, 424, 92, is_ink);
    let seq_red = count_color_in_rect(&seq_25, 56, 68, 424, 92, is_ink);
    assert!(seq_red > 0 && seq_red < rest_red);
    assert_eq!(count_color_in_rect(&seq_25, 56, 115, 424, 205, is_ink), 0);
    assert_eq!(count_color_in_rect(&seq_25, 90, 220, 210, 340, is_ink), 0);
    assert_eq!(count_color_in_rect(&seq_25, 250, 268, 430, 292, is_ink), 0);

    // Parallel at 0.25: all four paths are partially drawn simultaneously.
    for (name, (x0, y0, x1, y1)) in [
        ("red line", (56, 68, 424, 92)),
        ("blue cubic", (56, 115, 424, 205)),
        ("green circle", (90, 220, 210, 340)),
        ("purple dots", (250, 268, 430, 292)),
    ] {
        let r_cnt = count_color_in_rect(&resting, x0, y0, x1, y1, is_ink);
        let p_cnt = count_color_in_rect(&par_25, x0, y0, x1, y1, is_ink);
        assert!(
            p_cnt > 0 && p_cnt < r_cnt,
            "Parallel at 0.25 must partially draw {name}: got {p_cnt} vs resting {r_cnt}"
        );
    }

    // Zero phase drift at 0.999 across all four strokes: zero pixels outside resting resvg ink.
    let mut off_phase = 0usize;
    for (rp, pp) in resting
        .pixels()
        .as_chunks::<4>()
        .0
        .iter()
        .zip(par_999.pixels().as_chunks::<4>().0.iter())
    {
        let r_white = rp[0] >= 250 && rp[1] >= 250 && rp[2] >= 250;
        let p_ink = pp[0] < 235 || pp[1] < 235 || pp[2] < 235;
        if r_white && p_ink {
            off_phase += 1;
        }
    }
    assert_eq!(
        off_phase, 0,
        "0.999 dashed/dotted reveal must exhibit 0 px phase drift against resting resvg::render"
    );
}

#[cfg(all(feature = "raster", feature = "svg"))]
#[test]
fn scenario_4_svg_element_opacity_transform_wrapper_hoisting_and_isolated_bathy() {
    let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 200 200" width="200" height="200">
        <defs>
            <clipPath id="cp">
                <rect x="20" y="120" width="20" height="20"/>
            </clipPath>
        </defs>
        <rect x="0" y="0" width="200" height="200" fill="#0c1e35"/>
        <g id="bathy">
            <circle cx="60" cy="60" r="24" fill="none" stroke="#38bdf8" stroke-width="16"/>
            <circle cx="60" cy="60" r="24" fill="none" stroke="#0c1e35" stroke-width="10"/>
        </g>
        <g id="outer-fade" opacity="0.8">
            <circle cx="140" cy="20" r="4" fill="#94a3b8"/>
            <g id="beacon-a">
                <circle cx="140" cy="40" r="8" fill="#f59e0b"/>
            </g>
        </g>
        <path id="clipped-p" d="M 10 110 H 60 V 160 H 10 Z" fill="#ef4444" opacity="0.7" clip-path="url(#cp)"/>
        <text id="lbl" x="110" y="140" font-family="Instrument Sans" font-size="24" fill="#ffffff">HI</text>
    </svg>"##;

    let compiled = compile_svg_scene(240.0, 240.0, 20.0, 20.0, 200.0, 200.0, svg);
    let mut session = compiled
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.0 },
        })
        .unwrap();

    let animated = session
        .render_frame(
            &p1(),
            Some(&FrameState {
                overrides: vec![
                    TargetOverride {
                        opacity: Some(0.5),
                        ..ov(FrameTarget::SvgElement {
                            id: "hero".to_owned(),
                            element_id: "bathy".to_owned(),
                        })
                    },
                    TargetOverride {
                        opacity: Some(0.8),
                        transform: Some(Transform2D {
                            translate_y: 12.0,
                            ..Default::default()
                        }),
                        ..ov(FrameTarget::SvgElement {
                            id: "hero".to_owned(),
                            element_id: "beacon-a".to_owned(),
                        })
                    },
                    TargetOverride {
                        transform: Some(Transform2D {
                            translate_y: 10.0,
                            ..Default::default()
                        }),
                        ..ov(FrameTarget::SvgElement {
                            id: "hero".to_owned(),
                            element_id: "clipped-p".to_owned(),
                        })
                    },
                    TargetOverride {
                        opacity: Some(0.5),
                        transform: Some(Transform2D {
                            translate_y: 6.0,
                            ..Default::default()
                        }),
                        ..ov(FrameTarget::SvgElement {
                            id: "hero".to_owned(),
                            element_id: "lbl".to_owned(),
                        })
                    },
                ],
                ..FrameState::default()
            }),
        )
        .unwrap();

    let ocean = [0x0c_u8, 0x1e, 0x35, 255];

    // 1. Ocean backdrop renders at full resting color.
    assert_eq!(px(&animated, 25, 25), ocean);

    // 2. Bathy fades atomically: the erased centerline at (cx=60, cy-r=36) -> page (80, 56)
    //    must stay exact ocean `#0c1e35` (zero cyan bleed from outer stroke!).
    assert_eq!(
        px(&animated, 80, 56),
        ocean,
        "isolated bathy must erase inner halo atomically without cyan bleed at opacity=0.5"
    );
    // Outer cyan edge at (cx=60, cy-r-6=30) -> page (80, 50) must be dimmed cyan (blended 50% with ocean).
    let outer_edge = px(&animated, 80, 50);
    assert!(
        outer_edge[2] > ocean[2] + 30 && outer_edge[2] < 0xf8,
        "bathy outer rim must be 50% faded cyan, got {outer_edge:?}"
    );

    // 3. `beacon-a` translated +12pt from cy=40 to cy=52 -> page (160, 72), extending down to y=80
    //    (past `outer-fade`'s resting bottom edge y=68!). Must NOT be clipped!
    let beacon_new = px(&animated, 160, 75);
    assert!(
        beacon_new[0] > 100 && beacon_new[2] < 60,
        "beacon-a translated past outer-fade resting bbox must not clip, got {beacon_new:?}"
    );
    assert_eq!(
        px(&animated, 160, 60),
        ocean,
        "beacon-a resting center should now show ocean backdrop"
    );

    // 4. `clipped-p` (wrapped by usvg due to clip-path + opacity=0.7) translates WITH its clip-path
    //    by +10pt: clip moves from SVG y=[120..140] to [130..150] -> page y=[150..170], x=[40..60].
    let shifted_clip_in = px(&animated, 50, 165); // SVG y=145 (outside resting clip, inside shifted clip!)
    assert!(
        shifted_clip_in[0] > 140,
        "clipped-p must translate together with its clip-path, got {shifted_clip_in:?}"
    );
    assert_eq!(
        px(&animated, 50, 145), // SVG y=125 (inside resting clip, outside shifted clip!)
        ocean,
        "clipped-p old clip-path region must be clear after +10pt translation"
    );

    // 5. `<text id="lbl">` applies opacity=0.5 and translateY=+6 EXACTLY ONCE (not doubled via text.flattened()).
    let ref_svg = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 200 200" width="200" height="200">
        <rect x="0" y="0" width="200" height="200" fill="#0c1e35"/>
        <text x="110" y="146" font-family="Instrument Sans" font-size="24" fill="#ffffff" opacity="0.5">HI</text>
    </svg>"##;
    let ref_compiled = compile_svg_scene(240.0, 240.0, 20.0, 20.0, 200.0, 200.0, ref_svg);
    let mut ref_session = ref_compiled
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.0 },
        })
        .unwrap();
    let ref_frame = ref_session.render_frame(&p1(), None).unwrap();
    assert!(
        rect_pixels_equal(&animated, &ref_frame, 125, 135, 195, 185),
        "text id='lbl' must match single opacity=0.5 + translateY=6 reference bit-for-bit"
    );

    // 6. All elements stay clipped to the image viewport [20..220] x [20..220]: outer margin stays pure white.
    assert_eq!(px(&animated, 5, 100), [255, 255, 255, 255]);
    assert_eq!(px(&animated, 230, 100), [255, 255, 255, 255]);
}

#[cfg(all(feature = "raster", feature = "svg"))]
#[test]
fn scenario_5_svg_element_spotlight_and_emphasis_box_align_to_clipped_page_rect() {
    let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 200 120" width="200" height="120">
        <rect x="0" y="0" width="200" height="120" fill="#0f172a"/>
        <g id="beacon-a">
            <rect x="100" y="40" width="40" height="30" fill="#f59e0b"/>
        </g>
    </svg>"##;

    let compiled = compile_svg_scene(240.0, 180.0, 20.0, 30.0, 200.0, 120.0, svg);
    let mut session = compiled
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.0 },
        })
        .unwrap();
    let resting = session.render_frame(&p1(), None).unwrap();

    // beacon-a sits at page rect (120, 70, 40, 30).
    let spotlight_and_box = session
        .render_frame(
            &p1(),
            Some(&FrameState {
                spotlight: Some(SpotlightSpec {
                    cutouts: vec![SpotlightCutout {
                        region: EmphasisBoxRegion::Target {
                            target: FrameTarget::SvgElement {
                                id: "hero".to_owned(),
                                element_id: "beacon-a".to_owned(),
                            },
                        },
                        padding: 2.0,
                        radius: 0.0,
                        weight: 1.0,
                    }],
                    dim_opacity: 0.3,
                    opacity: 1.0,
                }),
                emphasis_boxes: vec![EmphasisBox {
                    region: EmphasisBoxRegion::Target {
                        target: FrameTarget::SvgElement {
                            id: "hero".to_owned(),
                            element_id: "beacon-a".to_owned(),
                        },
                    },
                    style: EmphasisStyle::Box,
                    stroke_color: Some("#22c55e".to_owned()),
                    stroke_width: 2.0,
                    fill_color: None,
                    fill_blend: EmphasisFillBlend::Auto,
                    padding: 4.0,
                    radius: 0.0,
                    progress: 1.0,
                    opacity: 1.0,
                }],
                ..FrameState::default()
            }),
        )
        .unwrap();

    // Inside beacon-a cutout (140, 85): untouched resting amber `#f59e0b`.
    assert_eq!(px(&spotlight_and_box, 140, 85), px(&resting, 140, 85));
    // Outside cutout inside SVG (40, 50): dimmed toward white page wash (brighter than dark navy `#0f172a`).
    assert!(
        px(&spotlight_and_box, 40, 50)[0] > px(&resting, 40, 50)[0] + 100,
        "region outside SvgElement spotlight cutout must be dimmed"
    );
    // EmphasisBox top edge sits at y = 70 - 4 = 66, x = 140 -> bright green stroke `#22c55e`.
    let stroke_px = px(&spotlight_and_box, 140, 66);
    assert!(
        stroke_px[1] > stroke_px[0] + 80 && stroke_px[1] > stroke_px[2] + 50,
        "EmphasisBox stroke must align to beacon-a page rect edge (y=66), got {stroke_px:?}"
    );
}

#[cfg(all(feature = "raster", feature = "svg"))]
#[test]
fn scenario_8_and_10_svg_clip_mask_gradients_glow_text_nested_image_and_determinism() {
    // 1x1 solid red PNG (`#ff0000`) encoded as base64.
    let png_b64 = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR4nGP4z8DwHwAFAAH/iZk9HQAAAABJRU5ErkJggg==";
    let svg = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 200 200" width="200" height="200">
            <defs>
                <linearGradient id="lg" x1="0" y1="0" x2="1" y2="0">
                    <stop offset="0" stop-color="#2563eb"/>
                    <stop offset="1" stop-color="#22c55e"/>
                </linearGradient>
                <radialGradient id="glow-grad" cx="50%" cy="50%" r="50%">
                    <stop offset="0" stop-color="#38bdf8" stop-opacity="0.9"/>
                    <stop offset="1" stop-color="#38bdf8" stop-opacity="0"/>
                </radialGradient>
                <clipPath id="c-left">
                    <rect x="10" y="10" width="50" height="40"/>
                </clipPath>
                <mask id="m-half">
                    <rect x="10" y="10" width="30" height="40" fill="#ffffff"/>
                </mask>
            </defs>
            <rect x="0" y="0" width="200" height="200" fill="#0f172a"/>
            <g id="masked" clip-path="url(#c-left)" mask="url(#m-half)">
                <rect x="10" y="10" width="80" height="40" fill="url(#lg)"/>
            </g>
            <g id="glow-layer">
                <circle id="glow" cx="140" cy="50" r="30" fill="url(#glow-grad)"/>
            </g>
            <g id="pic-layer">
                <image id="thumb" x="20" y="110" width="40" height="40" href="data:image/png;base64,{png_b64}"/>
            </g>
            <text id="title" x="100" y="140" font-family="Instrument Sans" font-size="22" fill="#ffffff">OK</text>
        </svg>"##
    );

    let compiled = compile_svg_scene(240.0, 240.0, 20.0, 20.0, 200.0, 200.0, &svg);
    let mut session = compiled
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.0 },
        })
        .unwrap();

    let resting = session.render_frame(&p1(), None).unwrap();
    let navy = [0x0f_u8, 0x17, 0x2a, 255];

    // 1. Radial 0%-edge glow under TraceThenFill skips synthetic perimeter ring & fades smoothly.
    let glow_mid = session
        .render_frame(
            &p1(),
            Some(&FrameState {
                overrides: vec![TargetOverride {
                    stroke_reveal: Some(StrokeReveal {
                        progress: 0.35,
                        fill_mode: Some(SvgDrawFillMode::TraceThenFill),
                        order: None,
                    }),
                    ..ov(FrameTarget::SvgElement {
                        id: "hero".to_owned(),
                        element_id: "glow".to_owned(),
                    })
                }],
                ..FrameState::default()
            }),
        )
        .unwrap();
    // Perimeter at (cx+r = 170, cy = 50) -> page (190, 70) must remain exact navy (zero synthetic ring!).
    assert_eq!(
        px(&glow_mid, 190, 70),
        navy,
        "radial 0%-edge glow must never paint a synthetic perimeter ring under TraceThenFill"
    );
    // Center at (140, 50) -> page (160, 70) fades smoothly (between navy and resting center).
    let rest_glow_center = px(&resting, 160, 70);
    let mid_glow_center = px(&glow_mid, 160, 70);
    assert!(
        mid_glow_center[2] > navy[2] + 20 && mid_glow_center[2] < rest_glow_center[2] - 20,
        "radial 0%-edge glow center must fade smoothly: mid={mid_glow_center:?} rest={rest_glow_center:?}"
    );

    // 2. Nested <image> fades cleanly via sub-pixmap opacity & masked/clipped linearGradient respects mask.
    let anim_state = FrameState {
        overrides: vec![
            TargetOverride {
                opacity: Some(0.5),
                ..ov(FrameTarget::SvgElement {
                    id: "hero".to_owned(),
                    element_id: "pic-layer".to_owned(),
                })
            },
            TargetOverride {
                opacity: Some(0.6),
                ..ov(FrameTarget::SvgElement {
                    id: "hero".to_owned(),
                    element_id: "masked".to_owned(),
                })
            },
            TargetOverride {
                stroke_reveal: Some(StrokeReveal {
                    progress: 0.75,
                    fill_mode: Some(SvgDrawFillMode::TraceThenFill),
                    order: None,
                }),
                ..ov(FrameTarget::SvgElement {
                    id: "hero".to_owned(),
                    element_id: "title".to_owned(),
                })
            },
        ],
        ..FrameState::default()
    };
    let anim_a = session.render_frame(&p1(), Some(&anim_state)).unwrap();
    let anim_b = session.render_frame(&p1(), Some(&anim_state)).unwrap();
    let png_a = session.render_png(&p1(), Some(&anim_state)).unwrap();
    let png_b = session.render_png(&p1(), Some(&anim_state)).unwrap();

    // Determinism (Scenario 10): repeated renders emit identical RGBA8 and PNG bytes.
    assert_eq!(anim_a, anim_b);
    assert_eq!(png_a, png_b);

    // Nested red PNG at SVG (40, 130) -> page (60, 150) faded at 0.5 over navy.
    let rest_pic = px(&resting, 60, 150);
    let mid_pic = px(&anim_a, 60, 150);
    assert_eq!(rest_pic, [255, 0, 0, 255]);
    assert!(
        mid_pic[0] > 100 && mid_pic[0] < 180,
        "nested <image> at opacity=0.5 must blend halfway over navy, got {mid_pic:?}"
    );

    // Masked linearGradient: x=25 -> page (45, 50) visible & faded; x=45 -> page (65, 50) masked out to navy.
    let masked_in = px(&anim_a, 45, 50);
    assert!(masked_in[2] > navy[2] + 30);
    assert_eq!(
        px(&anim_a, 65, 50),
        navy,
        "region outside SVG <mask> rect must stay exact navy"
    );

    // 3. Resting progress=1.0 matches resvg::render bit-for-bit.
    let full = session
        .render_frame(
            &p1(),
            Some(&FrameState {
                overrides: vec![TargetOverride {
                    stroke_reveal: Some(StrokeReveal {
                        progress: 1.0,
                        fill_mode: Some(SvgDrawFillMode::TraceThenFill),
                        order: Some(SvgDrawOrder::Sequential),
                    }),
                    ..ov(FrameTarget::Node {
                        id: "hero".to_owned(),
                    })
                }],
                ..FrameState::default()
            }),
        )
        .unwrap();
    assert_eq!(full, resting);
}

#[cfg(all(feature = "raster", feature = "svg"))]
#[test]
fn regression_blocker_1_whole_svg_stroke_reveal_culls_hidden_child_overrides() {
    let full_svg = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 200 140" width="200" height="140">
        <path id="first" d="M 10 20 L 190 20" stroke="#dc2626" stroke-width="4" fill="none"/>
        <path id="second" d="M 10 60 L 190 60" stroke="#2563eb" stroke-width="4" fill="none"/>
        <rect id="culled-fill" x="10" y="80" width="80" height="40" fill="#16a34a"/>
    </svg>"##;
    let ref_svg = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 200 140" width="200" height="140">
        <path id="second" d="M 10 60 L 190 60" stroke="#2563eb" stroke-width="4" fill="none"/>
    </svg>"##;

    let full_compiled = compile_svg_scene(240.0, 180.0, 20.0, 20.0, 200.0, 140.0, full_svg);
    let ref_compiled = compile_svg_scene(240.0, 180.0, 20.0, 20.0, 200.0, 140.0, ref_svg);
    let opts = RasterOptions {
        size: RasterSize::Scale { scale: 1.0 },
    };
    let mut full_sess = full_compiled.raster_session(&opts).unwrap();
    let mut ref_sess = ref_compiled.raster_session(&opts).unwrap();

    for fill_mode in [SvgDrawFillMode::TraceThenFill, SvgDrawFillMode::Fade] {
        let reveal = StrokeReveal {
            progress: 0.35,
            fill_mode: Some(fill_mode),
            order: Some(SvgDrawOrder::Sequential),
        };
        let full_frame = full_sess
            .render_frame(
                &p1(),
                Some(&FrameState {
                    overrides: vec![
                        TargetOverride {
                            stroke_reveal: Some(reveal),
                            ..ov(FrameTarget::Node {
                                id: "hero".to_owned(),
                            })
                        },
                        TargetOverride {
                            opacity: Some(0.0),
                            ..ov(FrameTarget::SvgElement {
                                id: "hero".to_owned(),
                                element_id: "first".to_owned(),
                            })
                        },
                        TargetOverride {
                            transform: Some(Transform2D {
                                scale_x: 0.0,
                                ..Default::default()
                            }),
                            ..ov(FrameTarget::SvgElement {
                                id: "hero".to_owned(),
                                element_id: "culled-fill".to_owned(),
                            })
                        },
                    ],
                    ..FrameState::default()
                }),
            )
            .unwrap();
        let ref_frame = ref_sess
            .render_frame(
                &p1(),
                Some(&FrameState {
                    overrides: vec![TargetOverride {
                        stroke_reveal: Some(reveal),
                        ..ov(FrameTarget::Node {
                            id: "hero".to_owned(),
                        })
                    }],
                    ..FrameState::default()
                }),
            )
            .unwrap();
        assert_eq!(
            full_frame, ref_frame,
            "whole-SVG strokeReveal ({fill_mode:?}) with culled child overrides must match SVG omitting those children bit-for-bit"
        );
    }
}

#[cfg(all(feature = "raster", feature = "svg"))]
#[test]
fn regression_blocker_2_clipped_svg_image_element_translates_with_clip_path() {
    let png_b64 = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR4nGP4z8DwHwAFAAH/iZk9HQAAAABJRU5ErkJggg==";
    let svg = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 200 200" width="200" height="200">
            <defs>
                <clipPath id="pic-clip">
                    <rect x="40" y="40" width="30" height="30"/>
                </clipPath>
            </defs>
            <rect x="0" y="0" width="200" height="200" fill="#0c1e35"/>
            <image id="pic" x="30" y="30" width="50" height="50" clip-path="url(#pic-clip)" opacity="0.8" href="data:image/png;base64,{png_b64}"/>
        </svg>"##
    );
    let ref_svg = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 200 200" width="200" height="200">
            <defs>
                <clipPath id="pic-clip">
                    <rect x="40" y="80" width="30" height="30"/>
                </clipPath>
            </defs>
            <rect x="0" y="0" width="200" height="200" fill="#0c1e35"/>
            <image id="pic" x="30" y="70" width="50" height="50" clip-path="url(#pic-clip)" opacity="0.4" href="data:image/png;base64,{png_b64}"/>
        </svg>"##
    );

    let compiled = compile_svg_scene(240.0, 240.0, 20.0, 20.0, 200.0, 200.0, &svg);
    let ref_compiled = compile_svg_scene(240.0, 240.0, 20.0, 20.0, 200.0, 200.0, &ref_svg);
    let opts = RasterOptions {
        size: RasterSize::Scale { scale: 1.0 },
    };
    let mut sess = compiled.raster_session(&opts).unwrap();
    let mut ref_sess = ref_compiled.raster_session(&opts).unwrap();

    let shifted = sess
        .render_frame(
            &p1(),
            Some(&FrameState {
                overrides: vec![TargetOverride {
                    opacity: Some(0.5),
                    transform: Some(Transform2D {
                        translate_y: 40.0,
                        ..Default::default()
                    }),
                    ..ov(FrameTarget::SvgElement {
                        id: "hero".to_owned(),
                        element_id: "pic".to_owned(),
                    })
                }],
                ..FrameState::default()
            }),
        )
        .unwrap();
    let ref_frame = ref_sess.render_frame(&p1(), None).unwrap();

    // Shifted clipped <image> center at SVG (55, 95) -> page (75, 115) must show blended red (not clipped out!).
    let ocean = [0x0c_u8, 0x1e, 0x35, 255];
    let center_px = px(&shifted, 75, 115);
    assert!(
        center_px[0] > 90 && center_px != ocean,
        "clipped <image id='pic'> translated +40pt must move with its clip-path, got {center_px:?}"
    );
    // Old clip location SVG (55, 55) -> page (75, 75) must be ocean.
    assert_eq!(px(&shifted, 75, 75), ocean);
    // Exact pixel parity with static shifted + opacity=0.4 reference (no double transform or double opacity).
    assert_eq!(shifted, ref_frame);
}

#[cfg(all(feature = "raster", feature = "svg"))]
#[test]
fn regression_blocker_3_isolated_ancestor_does_not_clip_high_scale_descendant_trace() {
    let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100" width="100" height="100">
        <g id="outer" opacity="0.8">
            <rect id="box-fill" x="30" y="30" width="40" height="40" fill="#2563eb"/>
        </g>
    </svg>"##;
    let ref_svg = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100" width="100" height="100">
        <g id="outer">
            <rect id="box-fill" x="30" y="30" width="40" height="40" fill="#2563eb" fill-opacity="0.8"/>
        </g>
    </svg>"##;

    let compiled = compile_svg_scene(120.0, 120.0, 10.0, 10.0, 100.0, 100.0, svg);
    let ref_compiled = compile_svg_scene(120.0, 120.0, 10.0, 10.0, 100.0, 100.0, ref_svg);
    let opts = RasterOptions {
        size: RasterSize::Scale { scale: 8.0 },
    };
    let mut sess = compiled.raster_session(&opts).unwrap();
    let mut ref_sess = ref_compiled.raster_session(&opts).unwrap();

    let state = FrameState {
        overrides: vec![TargetOverride {
            stroke_reveal: Some(StrokeReveal {
                progress: 0.5,
                fill_mode: Some(SvgDrawFillMode::TraceThenFill),
                order: None,
            }),
            ..ov(FrameTarget::SvgElement {
                id: "hero".to_owned(),
                element_id: "box-fill".to_owned(),
            })
        }],
        ..FrameState::default()
    };
    let isolated = sess.render_frame(&p1(), Some(&state)).unwrap();
    let unisolated = ref_sess.render_frame(&p1(), Some(&state)).unwrap();

    // At scale=8, rect top edge sits at page y = 10 + 30 = 40 pt -> pixel y = 320.
    // Synthetic trace half-width = 0.5 * 0.85 * 8 = 3.4 px, so outer rim extends up to y = 317
    // (outside a naive 2 px AA pad at y = 318!).
    let ref_outer_rim = px(&unisolated, 400, 317);
    assert!(
        ref_outer_rim[2] > ref_outer_rim[0] + 20,
        "sanity check: unisolated reference must paint blue outer trace rim at y=317, got {ref_outer_rim:?}"
    );
    assert_eq!(
        px(&isolated, 400, 317),
        ref_outer_rim,
        "isolated ancestor <g opacity='0.8'> must pad sub-pixmap for descendant TraceThenFill synthetic trace at scale=8"
    );
}

#[cfg(all(feature = "raster", feature = "svg"))]
#[test]
fn regression_cycle2_anisotropic_svg_transform_trace_then_fill_not_clipped() {
    let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100" width="100" height="100">
        <g id="outer" opacity="0.8" transform="translate(0, 20) scale(1, 8)">
            <rect id="box-fill" x="30" y="2" width="40" height="5" fill="#2563eb"/>
        </g>
    </svg>"##;
    let ref_svg = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100" width="100" height="100">
        <g id="outer" transform="translate(0, 20) scale(1, 8)">
            <rect id="box-fill" x="30" y="2" width="40" height="5" fill="#2563eb" fill-opacity="0.8"/>
        </g>
    </svg>"##;

    let compiled = compile_svg_scene(120.0, 120.0, 10.0, 10.0, 100.0, 100.0, svg);
    let ref_compiled = compile_svg_scene(120.0, 120.0, 10.0, 10.0, 100.0, 100.0, ref_svg);
    let opts = RasterOptions {
        size: RasterSize::Scale { scale: 12.0 },
    };
    let mut sess = compiled.raster_session(&opts).unwrap();
    let mut ref_sess = ref_compiled.raster_session(&opts).unwrap();

    let state = FrameState {
        overrides: vec![TargetOverride {
            stroke_reveal: Some(StrokeReveal {
                progress: 0.5,
                fill_mode: Some(SvgDrawFillMode::TraceThenFill),
                order: None,
            }),
            ..ov(FrameTarget::SvgElement {
                id: "hero".to_owned(),
                element_id: "box-fill".to_owned(),
            })
        }],
        ..FrameState::default()
    };
    let isolated = sess.render_frame(&p1(), Some(&state)).unwrap();
    let unisolated = ref_sess.render_frame(&p1(), Some(&state)).unwrap();

    // Rect top edge in page space: y = 10 + 20 + 8 * 2 = 46 pt -> pixel y = 552 at scale=12.
    // Under scale(1, 8), affine_approx_scale = 4.5 so local width = 0.85/4.5 and vertical
    // pixel half-width = 0.5 * (0.85/4.5) * 8 * 12 = 9.07 px (extends past y = 543).
    let ref_outer_rim = px(&unisolated, 720, 543);
    assert!(
        ref_outer_rim[2] > ref_outer_rim[0] + 20,
        "sanity check: unisolated reference must paint blue outer trace rim at y=543, got {ref_outer_rim:?}"
    );
    assert_eq!(
        px(&isolated, 720, 543),
        ref_outer_rim,
        "anisotropic SVG transform inside isolated <g opacity='0.8'> must not clip outer TraceThenFill rim"
    );
}

#[cfg(all(feature = "raster", feature = "svg"))]
#[test]
fn regression_cycle2_scaled_descendant_trace_then_fill_inside_isolated_ancestor_not_clipped() {
    let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 160 160" width="160" height="160">
        <g id="outer" opacity="0.8">
            <rect id="box-fill" x="70" y="70" width="20" height="20" fill="#2563eb"/>
        </g>
    </svg>"##;
    let ref_svg = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 160 160" width="160" height="160">
        <g id="outer">
            <rect id="box-fill" x="70" y="70" width="20" height="20" fill="#2563eb" fill-opacity="0.8"/>
        </g>
    </svg>"##;

    let compiled = compile_svg_scene(200.0, 200.0, 20.0, 20.0, 160.0, 160.0, svg);
    let ref_compiled = compile_svg_scene(200.0, 200.0, 20.0, 20.0, 160.0, 160.0, ref_svg);
    let opts = RasterOptions {
        size: RasterSize::Scale { scale: 4.0 },
    };
    let mut sess = compiled.raster_session(&opts).unwrap();
    let mut ref_sess = ref_compiled.raster_session(&opts).unwrap();

    let state = FrameState {
        overrides: vec![TargetOverride {
            transform: Some(Transform2D {
                scale_x: 4.0,
                scale_y: 4.0,
                anchor: TransformAnchor::Center {},
                ..Default::default()
            }),
            stroke_reveal: Some(StrokeReveal {
                progress: 0.5,
                fill_mode: Some(SvgDrawFillMode::TraceThenFill),
                order: None,
            }),
            ..ov(FrameTarget::SvgElement {
                id: "hero".to_owned(),
                element_id: "box-fill".to_owned(),
            })
        }],
        ..FrameState::default()
    };
    let isolated = sess.render_frame(&p1(), Some(&state)).unwrap();
    let unisolated = ref_sess.render_frame(&p1(), Some(&state)).unwrap();

    // Unscaled box-fill page bbox [90, 110]x[90, 110]; 4x scale around center (100, 100) ->
    // [60, 140]x[60, 140]. At scale=4, top edge sits at pixel y = 240 and effective trace
    // half-width is 0.5 * 0.85 * 16 = 6.8 px -> extends past y = 234.
    let ref_outer_rim = px(&unisolated, 400, 234);
    assert!(
        ref_outer_rim[2] > ref_outer_rim[0] + 20,
        "sanity check: unisolated reference must paint blue outer trace rim at y=234, got {ref_outer_rim:?}"
    );
    assert_eq!(
        px(&isolated, 400, 234),
        ref_outer_rim,
        "isolated ancestor must include descendant Transform2D scale when padding TraceThenFill sub-pixmap"
    );
}

#[cfg(all(feature = "raster", feature = "svg"))]
#[test]
fn regression_cycle2_anisotropic_transform2d_multipass_isolated_path_trace_not_clipped() {
    let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 160 160" width="160" height="160">
        <rect id="box-fill" x="60" y="75" width="40" height="10" fill="#2563eb"/>
    </svg>"##;

    let compiled = compile_svg_scene(200.0, 200.0, 20.0, 20.0, 160.0, 160.0, svg);
    let opts = RasterOptions {
        size: RasterSize::Scale { scale: 4.0 },
    };
    let mut sess = compiled.raster_session(&opts).unwrap();

    let base_override = TargetOverride {
        transform: Some(Transform2D {
            scale_x: 1.0,
            scale_y: 10.0,
            anchor: TransformAnchor::Center {},
            ..Default::default()
        }),
        // progress = 0.65 activates both fill and synthetic trace (pass_count == 2), forcing
        // paint_path_node's isolated multi-pass sub-pixmap when opacity < 1.0.
        stroke_reveal: Some(StrokeReveal {
            progress: 0.65,
            fill_mode: Some(SvgDrawFillMode::TraceThenFill),
            order: None,
        }),
        ..ov(FrameTarget::SvgElement {
            id: "hero".to_owned(),
            element_id: "box-fill".to_owned(),
        })
    };

    let isolated = sess
        .render_frame(
            &p1(),
            Some(&FrameState {
                overrides: vec![TargetOverride {
                    opacity: Some(0.5),
                    ..base_override.clone()
                }],
                ..FrameState::default()
            }),
        )
        .unwrap();
    let opaque_ref = sess
        .render_frame(
            &p1(),
            Some(&FrameState {
                overrides: vec![base_override],
                ..FrameState::default()
            }),
        )
        .unwrap();

    // Unscaled box-fill page bbox [80, 120]x[95, 105], center (100, 100); scale(1, 10) ->
    // page y in [50, 150] (well inside SVG slot [20, 180]). At scale=4, top edge is pixel
    // y = 200 and vertical trace half-width is 0.5 * 0.85 * 40 = 17 px (extends up to y = 183,
    // well outside old 12 px affine_approx_scale pad at y = 188).
    let ref_outer_rim = px(&opaque_ref, 400, 185);
    assert!(
        u16::from(ref_outer_rim[2]) > u16::from(ref_outer_rim[0]) + 40,
        "sanity check: unisolated opaque render must paint blue outer trace rim at y=185, got {ref_outer_rim:?}"
    );
    let iso_outer_rim = px(&isolated, 400, 185);
    assert!(
        u16::from(iso_outer_rim[2]) > u16::from(iso_outer_rim[0]) + 20,
        "isolated multi-pass path with anisotropic Transform2D(1, 10) must not clip outer trace rim at y=185, got {iso_outer_rim:?}"
    );
    // At y = 185 (pure trace rim outside fill rect), 50% opacity composited over white must match
    // the 50% white blend of the unisolated opaque rim pixel within 2 LSB.
    for ch in 0..3 {
        let expected = ((u16::from(ref_outer_rim[ch]) + 255) / 2) as i16;
        let actual = i16::from(iso_outer_rim[ch]);
        assert!(
            (actual - expected).abs() <= 2,
            "channel {ch} mismatch at outer trace rim y=185: isolated={iso_outer_rim:?}, opaque_ref={ref_outer_rim:?}"
        );
    }
}

#[cfg(all(feature = "raster", feature = "svg"))]
#[test]
fn regression_diagonal_zero_area_lines_skip_fill_phase_while_bowtie_and_curves_fill() {
    let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 200 200" width="200" height="200">
        <g id="unstroked-diag">
            <line x1="10" y1="10" x2="90" y2="90"/>
            <path d="M 10 90 L 90 10"/>
            <path d="M 10 50 L 50 70 L 90 90"/>
        </g>
        <g id="stroked-diag" stroke-linecap="round">
            <line x1="110" y1="10" x2="190" y2="90" stroke="#dc2626" stroke-width="4"/>
            <line x1="190" y1="10" x2="110" y2="90" stroke="#dc2626" stroke-width="4"/>
        </g>
        <g id="real-fills">
            <polygon id="bowtie" points="10,110 70,170 70,110 10,170" fill="#2563eb"/>
            <path id="curve-lens" d="M 110 110 C 180 110, 180 170, 110 170" fill="#16a34a"/>
        </g>
    </svg>"##;

    let compiled = compile_svg_scene(240.0, 240.0, 20.0, 20.0, 200.0, 200.0, svg);
    let mut sess = compiled
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.0 },
        })
        .unwrap();

    let is_non_white = |p: [u8; 4]| p[0] < 250 || p[1] < 250 || p[2] < 250;
    let is_red = |p: [u8; 4]| u16::from(p[0]) > u16::from(p[2]) + 40;
    let is_blue = |p: [u8; 4]| u16::from(p[2]) > u16::from(p[0]) + 40;
    let is_green = |p: [u8; 4]| u16::from(p[1]) > u16::from(p[0]) + 40;

    let resting = sess.render_frame(&p1(), None).unwrap();

    // 1. Unstroked diagonal `<line>` / collinear `<path>` paint zero ink at rest AND at progress=0.5
    //    under TraceThenFill (must never flash black synthetic trace contours).
    assert_eq!(
        count_color_in_rect(&resting, 25, 25, 115, 115, is_non_white),
        0,
        "sanity check: unstroked diagonal lines must paint zero pixels at rest"
    );
    let diag_trace = sess
        .render_frame(
            &p1(),
            Some(&FrameState {
                overrides: vec![TargetOverride {
                    stroke_reveal: Some(StrokeReveal {
                        progress: 0.5,
                        fill_mode: Some(SvgDrawFillMode::TraceThenFill),
                        order: None,
                    }),
                    ..ov(FrameTarget::SvgElement {
                        id: "hero".to_owned(),
                        element_id: "unstroked-diag".to_owned(),
                    })
                }],
                ..FrameState::default()
            }),
        )
        .unwrap();
    assert_eq!(
        count_color_in_rect(&diag_trace, 25, 25, 115, 115, is_non_white),
        0,
        "unstroked diagonal lines must not flash synthetic trace ink under TraceThenFill"
    );

    // 2. Pure-stroke diagonal `<line>` group omitting `fill="none"` uses pure-stroke [0.0, 1.0] timing
    //    (must NOT finish early at progress=0.75).
    let render_diag = |sess: &mut crate::raster::RasterSession, progress: f32| {
        sess.render_frame(
            &p1(),
            Some(&FrameState {
                overrides: vec![TargetOverride {
                    stroke_reveal: Some(StrokeReveal {
                        progress,
                        fill_mode: Some(SvgDrawFillMode::Fade),
                        order: Some(SvgDrawOrder::Sequential),
                    }),
                    ..ov(FrameTarget::SvgElement {
                        id: "hero".to_owned(),
                        element_id: "stroked-diag".to_owned(),
                    })
                }],
                ..FrameState::default()
            }),
        )
        .unwrap()
    };
    let d75 = render_diag(&mut sess, 0.75);
    let d95 = render_diag(&mut sess, 0.95);
    let red_75 = count_color_in_rect(&d75, 125, 25, 215, 115, is_red);
    let red_95 = count_color_in_rect(&d95, 125, 25, 215, 115, is_red);
    let red_rest = count_color_in_rect(&resting, 125, 25, 215, 115, is_red);
    assert!(
        red_75 > 0 && red_75 < red_95 && red_95 < red_rest,
        "pure-stroke diagonal <line> group omitting fill='none' must keep drawing across (0.75, 1.0): 0.75={red_75}, 0.95={red_95}, rest={red_rest}"
    );

    // 3. Self-intersecting bowtie (zero signed shoelace area) and single-cubic lens still count as
    //    drawable fills and receive synthetic TraceThenFill outlines at progress=0.35.
    let fills_35 = sess
        .render_frame(
            &p1(),
            Some(&FrameState {
                overrides: vec![TargetOverride {
                    stroke_reveal: Some(StrokeReveal {
                        progress: 0.35,
                        fill_mode: Some(SvgDrawFillMode::TraceThenFill),
                        order: Some(SvgDrawOrder::Parallel),
                    }),
                    ..ov(FrameTarget::SvgElement {
                        id: "hero".to_owned(),
                        element_id: "real-fills".to_owned(),
                    })
                }],
                ..FrameState::default()
            }),
        )
        .unwrap();
    assert!(
        count_color_in_rect(&fills_35, 25, 125, 95, 195, is_blue) > 0,
        "self-intersecting bowtie polygon must still trace under TraceThenFill"
    );
    assert!(
        count_color_in_rect(&fills_35, 125, 125, 215, 195, is_green) > 0,
        "single-cubic open lens path must still trace under TraceThenFill"
    );
}

#[cfg(feature = "raster")]
#[test]
fn diagram_bus_branch_stroke_reveal_progressively_sweeps_trunk_and_crossbar_arms() {
    let fonts = default_latin_fonts();
    let images = ImageAssets::new();

    // Horizontal bus (conn 0, solid `#2563eb`, weight 4, startArrow + endArrow):
    //   `hub` bottom center (160, 40), offset bend 60 => y_bar = 100 (trunk ~48pt).
    //   Branch 0 -> `b0` top center (60, 150)  [delta = -100]
    //   Branch 1 -> `b1` top center (210, 150) [delta = +50]
    //   Branch 2 -> `b2` top center (290, 150) [delta = +130]
    // Vertical bus (conn 1, dashed `#dc2626`, weight 4, endArrow):
    //   `vhub` right center (340, 110), offset bend 40 => x_bar = 380 (trunk 40pt).
    //   Branch 0 -> `v0` left center (440, 30)  [delta = -80]
    //   Branch 1 -> `v1` left center (440, 190) [delta = +80]
    let spec = json!({
        "defaultPageSize": { "width": 500.0, "height": 230.0 },
        "themes": chart_themes(),
        "defaultTheme": "light",
        "pages": [{
            "type": "page",
            "id": "p1",
            "root": {
                "type": "diagram",
                "id": "diag",
                "child": {
                    "type": "box",
                    "width": 500.0,
                    "height": 230.0,
                    "child": {
                        "type": "layer",
                        "children": [
                            { "inset": { "top": 10.0, "left": 130.0, "right": 0.0, "bottom": 0.0 }, "node": { "type": "box", "anchor": "hub", "width": 60.0, "height": 30.0, "fill": { "type": "solid", "color": "#cbd5e1" } } },
                            { "inset": { "top": 150.0, "left": 40.0, "right": 0.0, "bottom": 0.0 }, "node": { "type": "box", "anchor": "b0", "width": 40.0, "height": 30.0, "fill": { "type": "solid", "color": "#cbd5e1" } } },
                            { "inset": { "top": 150.0, "left": 190.0, "right": 0.0, "bottom": 0.0 }, "node": { "type": "box", "anchor": "b1", "width": 40.0, "height": 30.0, "fill": { "type": "solid", "color": "#cbd5e1" } } },
                            { "inset": { "top": 150.0, "left": 270.0, "right": 0.0, "bottom": 0.0 }, "node": { "type": "box", "anchor": "b2", "width": 40.0, "height": 30.0, "fill": { "type": "solid", "color": "#cbd5e1" } } },
                            { "inset": { "top": 95.0, "left": 310.0, "right": 0.0, "bottom": 0.0 }, "node": { "type": "box", "anchor": "vhub", "width": 30.0, "height": 30.0, "fill": { "type": "solid", "color": "#cbd5e1" } } },
                            { "inset": { "top": 15.0, "left": 440.0, "right": 0.0, "bottom": 0.0 }, "node": { "type": "box", "anchor": "v0", "width": 30.0, "height": 30.0, "fill": { "type": "solid", "color": "#cbd5e1" } } },
                            { "inset": { "top": 175.0, "left": 440.0, "right": 0.0, "bottom": 0.0 }, "node": { "type": "box", "anchor": "v1", "width": 30.0, "height": 30.0, "fill": { "type": "solid", "color": "#cbd5e1" } } }
                        ]
                    }
                },
                "connectors": [
                    {
                        "type": "bus",
                        "from": { "anchor": "hub", "side": "bottom" },
                        "bend": { "type": "offset", "value": 60.0 },
                        "stroke": { "weight": 4.0, "color": "#2563eb", "style": "solid" },
                        "startArrow": "triangle",
                        "endArrow": "triangle",
                        "branches": [
                            { "to": { "anchor": "b0", "side": "top" } },
                            { "to": { "anchor": "b1", "side": "top" } },
                            { "to": { "anchor": "b2", "side": "top" } }
                        ]
                    },
                    {
                        "type": "bus",
                        "from": { "anchor": "vhub", "side": "right" },
                        "bend": { "type": "offset", "value": 40.0 },
                        "stroke": { "weight": 4.0, "color": "#dc2626", "style": "dashed" },
                        "endArrow": "triangle",
                        "branches": [
                            { "to": { "anchor": "v0", "side": "left" } },
                            { "to": { "anchor": "v1", "side": "left" } }
                        ]
                    }
                ]
            }
        }]
    });

    let compiled = compile(&spec.to_string(), &fonts, &images).unwrap();
    let mut session = compiled
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.0 },
        })
        .unwrap();
    let resting = session.render_frame(&p1(), None).unwrap();

    let is_blue = |p: [u8; 4]| u16::from(p[2]) > u16::from(p[0]) + 40;
    let is_full_blue = |p: [u8; 4]| p[0] < 70 && p[1] < 130 && p[2] > 210;
    let is_dim25_blue = |p: [u8; 4]| {
        p[0] > 180 && p[0] < 225 && p[2] > 235 && u16::from(p[2]) > u16::from(p[0]) + 25
    };
    let is_red = |p: [u8; 4]| u16::from(p[0]) > u16::from(p[2]) + 40;

    let branch_ov =
        |conn: usize, br: usize, opacity: Option<f32>, sr: Option<f32>| TargetOverride {
            opacity,
            stroke_reveal: sr.map(stroke_rev),
            ..ov(FrameTarget::DiagramBusBranch {
                id: "diag".to_owned(),
                connector_index: conn,
                branch_index: br,
            })
        };

    // 1. progress = 0.0 on branch 0 with branches 1 & 2 hidden => ZERO blue ink (no floating start arrow or trunk pop).
    let f_zero = session
        .render_frame(
            &p1(),
            Some(&FrameState {
                overrides: vec![
                    branch_ov(0, 0, None, Some(0.0)),
                    branch_ov(0, 1, Some(0.0), None),
                    branch_ov(0, 2, Some(0.0), None),
                ],
                ..Default::default()
            }),
        )
        .unwrap();
    assert_eq!(
        count_color_in_rect(&f_zero, 45, 40, 305, 150, is_blue),
        0,
        "branch 0 stroke_reveal=0.0 with sibling branches hidden must emit zero blue ink"
    );

    // 2. Early branch 0 (`progress = 0.14`): trunk sweeps partially from hub; lower trunk, crossbar, and drop stay uninked.
    let f_trunk = session
        .render_frame(
            &p1(),
            Some(&FrameState {
                overrides: vec![
                    branch_ov(0, 0, None, Some(0.14)),
                    branch_ov(0, 1, Some(0.0), None),
                    branch_ov(0, 2, Some(0.0), None),
                ],
                ..Default::default()
            }),
        )
        .unwrap();
    assert!(
        count_color_in_rect(&f_trunk, 154, 42, 166, 72, is_blue) > 0,
        "early branch 0 draw must sweep upper trunk"
    );
    assert_eq!(
        count_color_in_rect(&f_trunk, 154, 86, 166, 98, is_blue),
        0,
        "early branch 0 draw must NOT pop full trunk down to junction"
    );
    assert_eq!(
        count_color_in_rect(&f_trunk, 55, 96, 152, 104, is_blue),
        0,
        "early branch 0 draw must NOT pop left crossbar before trunk completes"
    );
    assert_eq!(
        count_color_in_rect(&f_trunk, 54, 105, 66, 148, is_blue),
        0,
        "early branch 0 draw must NOT draw drop before crossbar completes"
    );

    // 3. Mid branch 0 (`progress = 0.55`): trunk complete, left crossbar sweeps partway from junction toward b0, drop uninked.
    let f_left_arm = session
        .render_frame(
            &p1(),
            Some(&FrameState {
                overrides: vec![
                    branch_ov(0, 0, None, Some(0.55)),
                    branch_ov(0, 1, Some(0.0), None),
                    branch_ov(0, 2, Some(0.0), None),
                ],
                ..Default::default()
            }),
        )
        .unwrap();
    assert!(
        count_color_in_rect(&f_left_arm, 154, 82, 166, 98, is_blue) > 0,
        "mid branch 0 draw must have completed trunk down to junction"
    );
    assert!(
        count_color_in_rect(&f_left_arm, 118, 96, 154, 104, is_blue) > 0,
        "mid branch 0 draw must sweep inner left crossbar from junction"
    );
    assert_eq!(
        count_color_in_rect(&f_left_arm, 60, 96, 92, 104, is_blue),
        0,
        "mid branch 0 draw must NOT pop outer left crossbar out to b0"
    );
    assert_eq!(
        count_color_in_rect(&f_left_arm, 54, 105, 66, 148, is_blue),
        0,
        "mid branch 0 draw must keep drop 0 hidden until crossbar reaches b0"
    );

    // 4. Branch 0 settled (resting), branch 1 hidden, branch 2 mid-sweep (`progress = 0.50`):
    //    trunk + full left arm + drop 0 stay solid; right arm sweeps partway from junction toward b2.
    let f_right_arm = session
        .render_frame(
            &p1(),
            Some(&FrameState {
                overrides: vec![
                    branch_ov(0, 1, Some(0.0), None),
                    branch_ov(0, 2, None, Some(0.50)),
                ],
                ..Default::default()
            }),
        )
        .unwrap();
    assert!(
        count_color_in_rect(&f_right_arm, 60, 96, 154, 104, is_full_blue) > 100
            && count_color_in_rect(&f_right_arm, 54, 106, 66, 146, is_full_blue) > 60,
        "settled branch 0 must keep full left arm and drop 0 solid while branch 2 draws"
    );
    assert!(
        count_color_in_rect(&f_right_arm, 166, 96, 205, 104, is_full_blue) > 0,
        "mid branch 2 draw must sweep inner right crossbar outward from junction"
    );
    assert_eq!(
        count_color_in_rect(&f_right_arm, 245, 96, 290, 104, is_blue),
        0,
        "mid branch 2 draw must NOT pop outer right crossbar out to b2"
    );
    assert_eq!(
        count_color_in_rect(&f_right_arm, 284, 106, 296, 148, is_blue),
        0,
        "mid branch 2 draw must keep drop 2 hidden until crossbar reaches b2"
    );

    // 5. Same-side dimmed inner branch 1 (`opacity = 0.25`, resting) + outer branch 2 still on trunk (`progress = 0.14`):
    //    inner right arm `[160, 210]` stays smoothly at dimmed 0.25 (must NOT pop to 1.0 before branch 2 reaches crossbar).
    let f_dim_inner = session
        .render_frame(
            &p1(),
            Some(&FrameState {
                overrides: vec![
                    branch_ov(0, 0, Some(0.0), None),
                    branch_ov(0, 1, Some(0.25), None),
                    branch_ov(0, 2, None, Some(0.14)),
                ],
                ..Default::default()
            }),
        )
        .unwrap();
    assert!(
        count_color_in_rect(&f_dim_inner, 170, 98, 204, 102, is_dim25_blue) > 30,
        "inner dimmed branch 1 crossbar must stay visible at 0.25 while outer branch 2 is still on trunk"
    );
    assert_eq!(
        count_color_in_rect(&f_dim_inner, 170, 98, 204, 102, is_full_blue),
        0,
        "outer branch 2 must NOT pop inner dimmed branch 1 crossbar to full 1.0 before reaching the crossbar"
    );

    // 6. Vertical dashed bus (conn 1): v0 resting, v1 mid-sweep (`progress = 0.50`):
    //    lower dashed arm sweeps smoothly from y=110 toward y=190 with 0 px dash drift vs resting.
    let f_vert = session
        .render_frame(
            &p1(),
            Some(&FrameState {
                overrides: vec![branch_ov(1, 1, None, Some(0.50))],
                ..Default::default()
            }),
        )
        .unwrap();
    assert!(
        count_color_in_rect(&f_vert, 376, 114, 384, 145, is_red) > 0,
        "vertical dashed bus branch 1 mid-sweep must paint inner lower arm"
    );
    assert_eq!(
        count_color_in_rect(&f_vert, 376, 168, 384, 188, is_red),
        0,
        "vertical dashed bus branch 1 mid-sweep must NOT pop outer lower arm"
    );
    let px = |frame: &RasterFrame, x: u32, y: u32| -> [u8; 4] {
        let i = ((y * frame.width.get() + x) * 4) as usize;
        [
            frame.pixels[i],
            frame.pixels[i + 1],
            frame.pixels[i + 2],
            frame.pixels[i + 3],
        ]
    };
    for y in 114..145 {
        let p_rev = px(&f_vert, 380, y);
        if is_red(p_rev) {
            assert_eq!(
                p_rev,
                px(&resting, 380, y),
                "vertical dashed bus crossbar must have 0 px dash drift at y={y}"
            );
        }
    }
}

#[cfg(feature = "raster")]
#[test]
fn regression_table_mixed_column_and_cell_vertical_rule_opacity() {
    let fonts = default_latin_fonts();
    let images = ImageAssets::new();
    let spec = json!({
        "defaultPageSize": { "width": 300.0, "height": 120.0 },
        "defaultTheme": "light",
        "themes": chart_themes(),
        "pages": [{
            "type": "page",
            "id": "p1",
            "root": {
                "type": "box",
                "padding": { "top": 20.0, "right": 20.0, "bottom": 20.0, "left": 20.0 },
                "child": {
                    "type": "table",
                    "id": "tbl",
                    "tableStyle": "grid",
                    "columns": [
                        { "width": { "type": "pt", "value": 80.0 } },
                        { "width": { "type": "pt", "value": 80.0 } }
                    ],
                    "rows": [
                        {
                            "kind": "data",
                            "cells": [
                                { "fill": { "type": "solid", "color": "#2563eb" }, "runs": [{ "type": "text", "text": "L" }] },
                                { "fill": { "type": "solid", "color": "#dc2626" }, "runs": [{ "type": "text", "text": "R" }] }
                            ]
                        }
                    ]
                }
            }
        }]
    });

    let compiled = compile(&spec.to_string(), &fonts, &images).unwrap();
    assert!(!compiled.has_errors(), "{:?}", compiled.diagnostics());
    let targets = compiled.targets();
    let tbl_node = targets.pages[0]
        .nodes
        .iter()
        .find(|n| n.id == "tbl")
        .unwrap();
    let crate::targets::TargetNodeDetail::Table(tbl) = tbl_node.detail.as_ref().unwrap() else {
        panic!("expected TableTargets");
    };
    let row = &tbl.body_rows[0];
    let c0_rect = row.cells[0].rect;
    let c1_rect = row.cells[1].rect;

    let mut session = compiled
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.0 },
        })
        .unwrap();
    let resting = session.render_frame(&p1(), None).unwrap();

    let is_any_green =
        |p: [u8; 4]| p[1] > p[0].saturating_add(15) && p[1] > p[2].saturating_add(15);
    let is_full_green = |p: [u8; 4]| p[1] > 140 && p[0] < 80 && p[2] < 100;
    let rule_x0 = (c0_rect.x().get() + c0_rect.width().get()).floor() as u32 - 2;
    let rule_x1 = c1_rect.x().get().ceil() as u32 + 2;
    let row_y0 = row.rect.y().get() as u32 + 2;
    let row_y1 = (row.rect.y().get() + row.rect.height().get()) as u32 - 2;

    assert!(
        count_color_in_rect(&resting, rule_x0, row_y0, rule_x1, row_y1, is_full_green) > 0,
        "resting vertical rule must be visible"
    );

    // Hide col 0 via TableColumn and hide adjacent cell (0, 1) via TableCell:
    // both flanking cells have effective opacity 0.0, so the divider between them must vanish.
    let mixed_hide = FrameState {
        overrides: vec![
            TargetOverride {
                opacity: Some(0.0),
                ..ov(FrameTarget::TableColumn {
                    id: "tbl".to_owned(),
                    index: 0,
                })
            },
            TargetOverride {
                opacity: Some(0.0),
                ..ov(FrameTarget::TableCell {
                    id: "tbl".to_owned(),
                    section: TableSection::Body,
                    row_index: 0,
                    col_index: 1,
                })
            },
        ],
        ..Default::default()
    };
    let frame_hidden = session.render_frame(&p1(), Some(&mixed_hide)).unwrap();
    assert_eq!(
        count_color_in_rect(
            &frame_hidden,
            rule_x0,
            row_y0,
            rule_x1,
            row_y1,
            is_any_green
        ),
        0,
        "vertical rule between hidden TableColumn 0 and hidden TableCell (0,1) must vanish"
    );

    // Dim col 0 to 0.2 and cell (0, 1) to 0.2: effective opacity of both flanking cells is 0.2,
    // so the vertical rule must dim to 0.2 rather than rendering at full 1.0.
    let mixed_dim = FrameState {
        overrides: vec![
            TargetOverride {
                opacity: Some(0.2),
                ..ov(FrameTarget::TableColumn {
                    id: "tbl".to_owned(),
                    index: 0,
                })
            },
            TargetOverride {
                opacity: Some(0.2),
                ..ov(FrameTarget::TableCell {
                    id: "tbl".to_owned(),
                    section: TableSection::Body,
                    row_index: 0,
                    col_index: 1,
                })
            },
        ],
        ..Default::default()
    };
    let frame_dim = session.render_frame(&p1(), Some(&mixed_dim)).unwrap();
    assert_eq!(
        count_color_in_rect(&frame_dim, rule_x0, row_y0, rule_x1, row_y1, is_full_green),
        0,
        "vertical rule between 0.2-dimmed TableColumn 0 and 0.2-dimmed TableCell (0,1) must NOT stay full opacity"
    );
    assert!(
        count_color_in_rect(&frame_dim, rule_x0, row_y0, rule_x1, row_y1, is_any_green) > 0,
        "vertical rule between 0.2-dimmed flanking cells must remain faintly visible"
    );
}

#[cfg(feature = "raster")]
#[test]
fn regression_list_item_emphasis_and_spotlight_match_targets_rect() {
    let fonts = default_latin_fonts();
    let images = ImageAssets::new();
    let spec = json!({
        "defaultPageSize": { "width": 320.0, "height": 140.0 },
        "defaultTheme": "light",
        "themes": base_themes(),
        "pages": [{
            "type": "page",
            "id": "p1",
            "root": {
                "type": "box",
                "padding": { "top": 24.0, "right": 24.0, "bottom": 24.0, "left": 24.0 },
                "child": {
                    "type": "list",
                    "id": "bullets",
                    "marker": { "type": "disc", "size": 4.0 },
                    "textStyle": "body",
                    "indent": 14.0,
                    "subIndent": 14.0,
                    "itemGap": 10.0,
                    "items": [
                        { "runs": [{ "type": "text", "text": "First bullet item" }] },
                        { "runs": [{ "type": "text", "text": "Second bullet item" }] }
                    ]
                }
            }
        }]
    });

    let compiled = compile(&spec.to_string(), &fonts, &images).unwrap();
    assert!(!compiled.has_errors(), "{:?}", compiled.diagnostics());
    let targets = compiled.targets();
    let list_node = targets.pages[0]
        .nodes
        .iter()
        .find(|n| n.id == "bullets")
        .unwrap();
    let crate::targets::TargetNodeDetail::List(list_detail) = list_node.detail.as_ref().unwrap()
    else {
        panic!("expected ListTargets");
    };
    let item1_rect = list_detail.items[1].rect;

    let mut session = compiled
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 2.0 },
        })
        .unwrap();

    // 1. EmphasisBox targeting ListItem(1) must match targeting the explicit targets().rect pixel-for-pixel.
    let emph_by_target = session
        .render_frame(
            &p1(),
            Some(&FrameState {
                emphasis_boxes: vec![EmphasisBox {
                    region: EmphasisBoxRegion::Target {
                        target: FrameTarget::ListItem {
                            id: "bullets".to_owned(),
                            index: 1,
                        },
                    },
                    style: EmphasisStyle::Box,
                    padding: 0.0,
                    radius: 0.0,
                    stroke_color: Some("#dc2626".to_owned()),
                    stroke_width: 1.5,
                    fill_color: None,
                    fill_blend: EmphasisFillBlend::Auto,
                    progress: 1.0,
                    opacity: 1.0,
                }],
                ..Default::default()
            }),
        )
        .unwrap();
    let emph_by_rect = session
        .render_frame(
            &p1(),
            Some(&FrameState {
                emphasis_boxes: vec![EmphasisBox {
                    region: EmphasisBoxRegion::Rect {
                        x: item1_rect.x().get(),
                        y: item1_rect.y().get(),
                        width: item1_rect.width().get(),
                        height: item1_rect.height().get(),
                    },
                    style: EmphasisStyle::Box,
                    padding: 0.0,
                    radius: 0.0,
                    stroke_color: Some("#dc2626".to_owned()),
                    stroke_width: 1.5,
                    fill_color: None,
                    fill_blend: EmphasisFillBlend::Auto,
                    progress: 1.0,
                    opacity: 1.0,
                }],
                ..Default::default()
            }),
        )
        .unwrap();
    assert!(
        emph_by_target.pixels() == emph_by_rect.pixels(),
        "EmphasisBox on FrameTarget::ListItem must match targets().items[1].rect pixel-for-pixel"
    );

    // 2. SpotlightCutout targeting ListItem(1) must match targeting the explicit targets().rect pixel-for-pixel.
    let spot_by_target = session
        .render_frame(
            &p1(),
            Some(&FrameState {
                spotlight: Some(SpotlightSpec {
                    dim_opacity: 0.25,
                    opacity: 1.0,
                    cutouts: vec![SpotlightCutout {
                        region: EmphasisBoxRegion::Target {
                            target: FrameTarget::ListItem {
                                id: "bullets".to_owned(),
                                index: 1,
                            },
                        },
                        padding: 2.0,
                        radius: 2.0,
                        weight: 1.0,
                    }],
                }),
                ..Default::default()
            }),
        )
        .unwrap();
    let spot_by_rect = session
        .render_frame(
            &p1(),
            Some(&FrameState {
                spotlight: Some(SpotlightSpec {
                    dim_opacity: 0.25,
                    opacity: 1.0,
                    cutouts: vec![SpotlightCutout {
                        region: EmphasisBoxRegion::Rect {
                            x: item1_rect.x().get(),
                            y: item1_rect.y().get(),
                            width: item1_rect.width().get(),
                            height: item1_rect.height().get(),
                        },
                        padding: 2.0,
                        radius: 2.0,
                        weight: 1.0,
                    }],
                }),
                ..Default::default()
            }),
        )
        .unwrap();
    assert!(
        spot_by_target.pixels() == spot_by_rect.pixels(),
        "SpotlightCutout on FrameTarget::ListItem must match targets().items[1].rect pixel-for-pixel"
    );
}

#[cfg(feature = "raster")]
#[test]
fn regression_list_item_transform_inside_translucent_parent_matches_page_rect_anchor() {
    let fonts = default_latin_fonts();
    let images = ImageAssets::new();
    let spec = json!({
        "defaultPageSize": { "width": 400.0, "height": 300.0 },
        "defaultTheme": "light",
        "themes": {
            "light": {
                "colors": { "bg": "#ffffff", "ink": "#dc2626" },
                "fonts": { "sans": ["Instrument Sans"] },
                "textStyles": {
                    "tall": { "fontRole": "sans", "size": 12.0, "weight": 700, "leading": 60.0, "color": "ink" }
                },
                "tableStyles": {}
            }
        },
        "pages": [{
            "type": "page",
            "id": "p1",
            "root": {
                "type": "box",
                "padding": { "top": 180.0, "right": 40.0, "bottom": 20.0, "left": 40.0 },
                "child": {
                    "type": "stack",
                    "children": [{
                        "node": {
                            "type": "box",
                            "id": "card",
                            "child": {
                                "type": "list",
                                "id": "bullets",
                                "marker": { "type": "disc", "size": 6.0 },
                                "textStyle": "tall",
                                "indent": 18.0,
                                "subIndent": 18.0,
                                "itemGap": 10.0,
                                "items": [
                                    { "runs": [{ "type": "text", "text": "HHH" }] }
                                ]
                            }
                        }
                    }]
                }
            }
        }]
    });

    let compiled = compile(&spec.to_string(), &fonts, &images).unwrap();
    assert!(!compiled.has_errors(), "{:?}", compiled.diagnostics());
    let mut session = compiled
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 2.0 },
        })
        .unwrap();

    let item_tr = Transform2D {
        translate_x: 0.0,
        translate_y: 0.0,
        scale_x: 1.0,
        scale_y: 6.0,
        anchor: TransformAnchor::Baseline {},
    };

    let full = session
        .render_frame(
            &p1(),
            Some(&FrameState {
                overrides: vec![TargetOverride {
                    transform: Some(item_tr),
                    ..ov(FrameTarget::ListItem {
                        id: "bullets".to_owned(),
                        index: 0,
                    })
                }],
                ..Default::default()
            }),
        )
        .unwrap();
    let translucent_parent = session
        .render_frame(
            &p1(),
            Some(&FrameState {
                overrides: vec![
                    TargetOverride {
                        opacity: Some(0.99),
                        ..ov(FrameTarget::Node {
                            id: "card".to_owned(),
                        })
                    },
                    TargetOverride {
                        transform: Some(item_tr),
                        ..ov(FrameTarget::ListItem {
                            id: "bullets".to_owned(),
                            index: 0,
                        })
                    },
                ],
                ..Default::default()
            }),
        )
        .unwrap();

    let ink_y_span = |frame: &RasterFrame| -> (u32, u32, usize) {
        let mut min_y = u32::MAX;
        let mut max_y = 0_u32;
        let mut count = 0_usize;
        let pixels = frame.pixels();
        let w = frame.width.get();
        let h = frame.height.get();
        for y in 0..h {
            for x in 0..w {
                let idx = ((y * w + x) * 4) as usize;
                if pixels[idx] < 250 || pixels[idx + 1] < 250 || pixels[idx + 2] < 250 {
                    min_y = min_y.min(y);
                    max_y = max_y.max(y);
                    count += 1;
                }
            }
        }
        (min_y, max_y, count)
    };

    let (full_min_y, full_max_y, full_count) = ink_y_span(&full);
    let (alpha_min_y, alpha_max_y, alpha_count) = ink_y_span(&translucent_parent);
    assert!(full_count > 1_000, "expected visible scaled list item");
    assert_eq!(
        alpha_min_y, full_min_y,
        "translucent parent offscreen layer must not clip top of scaled ListItem"
    );
    assert_eq!(
        alpha_max_y, full_max_y,
        "translucent parent offscreen layer must not clip bottom of scaled ListItem"
    );
    assert_eq!(
        alpha_count, full_count,
        "translucent parent offscreen layer must preserve every inked pixel of scaled ListItem"
    );
}

#[cfg(feature = "raster")]
#[test]
fn regression_table_colspan_flanking_vertical_rule_uses_spanning_cell_effective_opacity() {
    let fonts = default_latin_fonts();
    let images = ImageAssets::new();
    let spec = json!({
        "defaultPageSize": { "width": 360.0, "height": 140.0 },
        "defaultTheme": "light",
        "themes": chart_themes(),
        "pages": [{
            "type": "page",
            "id": "p1",
            "root": {
                "type": "box",
                "padding": { "top": 20.0, "right": 20.0, "bottom": 20.0, "left": 20.0 },
                "child": {
                    "type": "table",
                    "id": "tbl",
                    "tableStyle": "grid",
                    "columns": [
                        { "width": { "type": "pt", "value": 80.0 } },
                        { "width": { "type": "pt", "value": 80.0 } },
                        { "width": { "type": "pt", "value": 80.0 } }
                    ],
                    "rows": [
                        {
                            "kind": "data",
                            "cells": [
                                { "colSpan": 2, "fill": { "type": "solid", "color": "#2563eb" }, "runs": [{ "type": "text", "text": "Span 0..2" }] },
                                { "fill": { "type": "solid", "color": "#dc2626" }, "runs": [{ "type": "text", "text": "Col 2" }] }
                            ]
                        }
                    ]
                }
            }
        }]
    });

    let compiled = compile(&spec.to_string(), &fonts, &images).unwrap();
    assert!(!compiled.has_errors(), "{:?}", compiled.diagnostics());
    let targets = compiled.targets();
    let tbl_node = targets.pages[0]
        .nodes
        .iter()
        .find(|n| n.id == "tbl")
        .unwrap();
    let crate::targets::TargetNodeDetail::Table(tbl) = tbl_node.detail.as_ref().unwrap() else {
        panic!("expected TableTargets");
    };
    let row = &tbl.body_rows[0];
    let span_cell_rect = row.cells[0].rect;
    let right_cell_rect = row.cells[1].rect;

    let mut session = compiled
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.0 },
        })
        .unwrap();

    let is_full_green = |p: [u8; 4]| p[1] > 140 && p[0] < 80 && p[2] < 100;
    let rule_x0 = (span_cell_rect.x().get() + span_cell_rect.width().get()).floor() as u32 - 2;
    let rule_x1 = right_cell_rect.x().get().ceil() as u32 + 2;
    let row_y0 = row.rect.y().get() as u32 + 2;
    let row_y1 = (row.rect.y().get() + row.rect.height().get()) as u32 - 2;

    // Hide columns 1 and 2 while keeping column 0 visible: the colSpan=2 cell stays visible
    // at max(col0=1.0, col1=0.0) = 1.0, so its right-side divider must remain visible.
    let state = FrameState {
        overrides: vec![
            TargetOverride {
                opacity: Some(0.0),
                ..ov(FrameTarget::TableColumn {
                    id: "tbl".to_owned(),
                    index: 1,
                })
            },
            TargetOverride {
                opacity: Some(0.0),
                ..ov(FrameTarget::TableColumn {
                    id: "tbl".to_owned(),
                    index: 2,
                })
            },
        ],
        ..Default::default()
    };
    let frame = session.render_frame(&p1(), Some(&state)).unwrap();
    assert!(
        count_color_in_rect(&frame, rule_x0, row_y0, rule_x1, row_y1, is_full_green) > 0,
        "vertical divider flanking a visible colSpan=2 cell must stay visible when col 1 and col 2 are hidden"
    );
}

#[cfg(feature = "raster")]
#[test]
fn multi_scenario_lines_gap_mode_connect_stroke_reveal_and_along_stroke() {
    let fonts = default_latin_fonts();
    let images = ImageAssets::new();

    let make_doc = |gap_mode: &str| {
        json!({
            "defaultPageSize": { "width": 360.0, "height": 200.0 },
            "themes": chart_themes(),
            "defaultTheme": "light",
            "pages": [{
                "type": "page",
                "id": "p1",
                "root": {
                    "type": "box",
                    "padding": { "top": 12.0, "right": 12.0, "bottom": 12.0, "left": 12.0 },
                    "child": {
                        "type": "chart",
                        "id": "lines",
                        "spec": {
                            "type": "multiScenarioLines",
                            "categories": ["C0", "C1", "C2", "C3", "C4"],
                            "series": [
                                {
                                    "name": "DashedBridged",
                                    "values": [10.0, 20.0, null, 30.0, 40.0],
                                    "color": "#2563eb",
                                    "lineStyle": "dashed",
                                    "marker": "circle"
                                }
                            ],
                            "yLim": { "min": 0.0, "max": 50.0 },
                            "gapMode": gap_mode,
                            "endLabels": "none",
                            "legendLoc": "none"
                        }
                    }
                }
            }]
        })
    };

    let compiled_break = compile(&make_doc("break").to_string(), &fonts, &images).unwrap();
    let compiled_connect = compile(&make_doc("connect").to_string(), &fonts, &images).unwrap();
    assert!(
        !compiled_break.has_errors(),
        "{:?}",
        compiled_break.diagnostics()
    );
    assert!(
        !compiled_connect.has_errors(),
        "{:?}",
        compiled_connect.diagnostics()
    );

    let targets = compiled_connect.targets();
    let chart_node = targets.pages[0]
        .nodes
        .iter()
        .find(|n| n.id == "lines")
        .unwrap();
    let crate::targets::TargetNodeDetail::Chart(chart_targets) =
        chart_node.detail.as_ref().unwrap()
    else {
        panic!("expected ChartTargets");
    };
    let series_rect = chart_targets
        .targets
        .iter()
        .find(|e| e.target == ChartTarget::Series { series_index: 0 })
        .and_then(|e| e.rect)
        .expect("expected series 0 bbox");

    let sx0 = series_rect.x().get().floor().max(0.0) as u32;
    let sy0 = series_rect.y().get().floor().max(0.0) as u32;
    let sx1 = (series_rect.x().get() + series_rect.width().get()).ceil() as u32;
    let sy1 = (series_rect.y().get() + series_rect.height().get()).ceil() as u32;
    let sw = sx1 - sx0;
    let gap_x0 = sx0 + (sw * 38) / 100;
    let gap_x1 = sx0 + (sw * 62) / 100;
    let left_x1 = sx0 + (sw * 42) / 100;
    let right_x0 = sx0 + (sw * 72) / 100;

    let is_blue = |p: [u8; 4]| p[2] > 180 && p[0] < 100;

    let mut break_session = compiled_break
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.0 },
        })
        .unwrap();
    let break_resting = break_session.render_frame(&p1(), None).unwrap();
    assert_eq!(
        count_color_in_rect(&break_resting, gap_x0, sy0, gap_x1, sy1, is_blue),
        0,
        "Break resting frame must have 0 ink across interior null gap"
    );

    let mut session = compiled_connect
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.0 },
        })
        .unwrap();
    let resting = session.render_frame(&p1(), None).unwrap();
    assert!(
        count_color_in_rect(&resting, gap_x0, sy0, gap_x1, sy1, is_blue) > 15,
        "Connect resting frame must bridge dashed ink continuously across interior null gap"
    );

    let mut render_at = |progress: f32| {
        session
            .render_frame(
                &p1(),
                Some(&FrameState {
                    overrides: vec![TargetOverride {
                        stroke_reveal: Some(stroke_rev(progress)),
                        ..ov(FrameTarget::Chart {
                            id: "lines".to_owned(),
                            target: ChartTarget::Series { series_index: 0 },
                            part: None,
                        })
                    }],
                    ..Default::default()
                }),
            )
            .unwrap()
    };

    let p_0 = render_at(0.0);
    let p_50 = render_at(0.50);
    let p_75 = render_at(0.75);
    let p_100 = render_at(1.0);

    assert_eq!(
        count_color_in_rect(&p_0, sx0, sy0, sx1, sy1, is_blue),
        0,
        "p=0.0 must emit 0 ink"
    );
    assert_eq!(
        p_100, resting,
        "p=1.0 must equal resting frame byte-for-byte"
    );

    // At p=0.50, the single 4-vertex path has progressed halfway across the interior null gap,
    // revealing bridged dashes in the gap while leaving the far right (C3..C4) blank.
    assert!(
        count_color_in_rect(&p_50, gap_x0, sy0, gap_x1, sy1, is_blue) > 5,
        "p=0.50 must reveal bridged dashes inside the interior null gap"
    );
    assert_eq!(
        count_color_in_rect(&p_50, right_x0, sy0, sx1, sy1, is_blue),
        0,
        "p=0.50 must leave unreached right tail blank"
    );

    // AlongStroke reveals reached left-half markers (C0, C1) at p=0.50 (proven vs hiding ChartPart::Marker).
    let p_50_no_markers = session
        .render_frame(
            &p1(),
            Some(&FrameState {
                overrides: vec![
                    TargetOverride {
                        stroke_reveal: Some(stroke_rev(0.50)),
                        ..ov(FrameTarget::Chart {
                            id: "lines".to_owned(),
                            target: ChartTarget::Series { series_index: 0 },
                            part: None,
                        })
                    },
                    TargetOverride {
                        opacity: Some(0.0),
                        ..ov(FrameTarget::Chart {
                            id: "lines".to_owned(),
                            target: ChartTarget::Series { series_index: 0 },
                            part: Some(ChartPart::Marker),
                        })
                    },
                ],
                ..Default::default()
            }),
        )
        .unwrap();
    assert!(
        count_color_in_rect(&p_50, sx0, sy0, left_x1, sy1, is_blue)
            > count_color_in_rect(&p_50_no_markers, sx0, sy0, left_x1, sy1, is_blue),
        "AlongStroke must reveal reached left-half markers along the bridged 4-vertex path"
    );

    // At p=0.75, more total ink is revealed with 0 px dash drift on the already-revealed left prefix.
    assert!(
        count_color_in_rect(&p_75, sx0, sy0, sx1, sy1, is_blue)
            > count_color_in_rect(&p_50, sx0, sy0, sx1, sy1, is_blue),
        "p=0.75 must reveal more ink than p=0.50"
    );
    assert!(
        rect_pixels_equal(&p_50, &p_75, sx0, sy0, left_x1, sy1),
        "dashed bridged series must exhibit 0 px dash drift across progressive reveal"
    );
}

#[cfg(feature = "raster")]
#[test]
fn football_field_diverging_pdf_pptx_targets_and_raster_animation_seam() {
    let fonts = default_latin_fonts();
    let images = ImageAssets::new();

    let doc = json!({
        "defaultPageSize": { "width": 480.0, "height": 260.0 },
        "themes": chart_themes(),
        "defaultTheme": "light",
        "pages": [
            {
                "type": "page",
                "id": "p-div",
                "fill": { "type": "solid", "color": "#ffffff" },
                "root": {
                    "type": "box",
                    "padding": { "top": 12.0, "right": 12.0, "bottom": 12.0, "left": 12.0 },
                    "child": {
                        "type": "chart",
                        "id": "ff-div",
                        "spec": {
                            "type": "footballField",
                            "colorMode": "diverging",
                            "ranges": [
                                { "label": "Asymmetric", "low": 10.0, "high": 90.0, "midpoint": 30.0 },
                                { "label": "DownOnly", "low": 15.0, "high": 45.0, "midpoint": 45.0 },
                                { "label": "Point", "low": 60.0, "high": 60.0, "midpoint": 60.0 }
                            ],
                            "lowColor": "#dc2626",
                            "highColor": "#16a34a",
                            "lowLabel": "Downside",
                            "highLabel": "Upside",
                            "midpointLabel": "Base",
                            "xLim": { "min": 0.0, "max": 100.0 }
                        }
                    }
                }
            },
            {
                "type": "page",
                "id": "p-uni",
                "fill": { "type": "solid", "color": "#ffffff" },
                "root": {
                    "type": "box",
                    "padding": { "top": 12.0, "right": 12.0, "bottom": 12.0, "left": 12.0 },
                    "child": {
                        "type": "chart",
                        "id": "ff-uni",
                        "spec": {
                            "type": "footballField",
                            "ranges": [
                                { "label": "Uniform", "low": 10.0, "high": 90.0, "midpoint": 30.0 }
                            ],
                            "barColor": "#2563eb",
                            "xLim": { "min": 0.0, "max": 100.0 }
                        }
                    }
                }
            }
        ]
    });

    let compiled_a = compile(&serde_json::to_string(&doc).unwrap(), &fonts, &images).unwrap();
    let compiled_b = compile(&serde_json::to_string(&doc).unwrap(), &fonts, &images).unwrap();
    assert!(
        compiled_a.diagnostics().is_empty(),
        "{:?}",
        compiled_a.diagnostics()
    );

    // Deterministic PDF, PPTX, and PNG outputs.
    let pdf_a = compiled_a.emit_pdf().unwrap();
    let pdf_b = compiled_b.emit_pdf().unwrap();
    assert_eq!(pdf_a, pdf_b);
    assert!(pdf_a.starts_with(b"%PDF-"));

    #[cfg(feature = "pptx")]
    {
        let pptx_a = compiled_a
            .emit_pptx(&crate::PptxOptions::default())
            .unwrap();
        let pptx_b = compiled_b
            .emit_pptx(&crate::PptxOptions::default())
            .unwrap();
        assert_eq!(pptx_a, pptx_b);
        assert!(pptx_a.starts_with(b"PK\x03\x04"));
    }

    let png_a = compiled_a
        .emit_png(&p1(), &RasterOptions::default())
        .unwrap();
    let png_b = compiled_b
        .emit_png(&p1(), &RasterOptions::default())
        .unwrap();
    assert_eq!(png_a, png_b);
    assert!(png_a.starts_with(b"\x89PNG\r\n\x1a\n"));

    // `targets()` reports combined range bbox spanning both diverging halves.
    let targets = compiled_a.targets();
    let div_chart = targets.pages[0]
        .nodes
        .iter()
        .find(|n| n.id == "ff-div")
        .expect("expected ff-div node");
    let Some(crate::targets::TargetNodeDetail::Chart(ref chart_targets)) = div_chart.detail else {
        panic!("expected Chart detail");
    };
    let range0_entry = chart_targets
        .targets
        .iter()
        .find(|t| t.target == ChartTarget::Range { range_index: 0 })
        .expect("expected Range 0 target entry");
    assert!(range0_entry.has_shape && range0_entry.has_label);
    let range0_rect = range0_entry
        .rect
        .expect("expected positive combined rect for Range 0");

    // Rasterize at scale 2.0 and probe Row 0's upper bar interior (strictly above midpoint diamond).
    let scale = 2.0_f32;
    let mut session = compiled_a
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale },
        })
        .unwrap();
    let resting = session.render_frame(&p1(), None).unwrap();
    assert_all_opaque(&resting);

    let is_red = |p: [u8; 4]| p[0] > 180 && p[1] < 90 && p[2] < 90;
    let is_green = |p: [u8; 4]| p[1] > 130 && p[0] < 90 && p[2] < 110;
    let is_white = |p: [u8; 4]| p[0] > 245 && p[1] > 245 && p[2] > 245;

    let rx0 = (range0_rect.x().get() * scale).floor().max(0.0) as u32;
    let rx1 = ((range0_rect.x().get() + range0_rect.width().get()) * scale)
        .ceil()
        .min(resting.width() as f32) as u32;
    let ry0 = (range0_rect.y().get() * scale).floor().max(0.0) as u32;
    let ry1 = ((range0_rect.y().get() + range0_rect.height().get()) * scale)
        .ceil()
        .min(resting.height() as f32) as u32;

    // Locate exact bar top/bottom Y rows in resting frame using red pixels, then sample `y_probe = bar_top + 2`
    // (guaranteed inside bar height and above midpoint diamond half-height <= 45% of bar height).
    let mut bar_top = None;
    let mut bar_bot = 0_u32;
    for y in ry0..ry1 {
        let red_on_row = (rx0..rx1).filter(|&x| is_red(px(&resting, x, y))).count();
        if red_on_row > 20 {
            bar_top.get_or_insert(y);
            bar_bot = y;
        }
    }
    let bar_top = bar_top.expect("expected red bar pixels for Row 0");
    assert!(
        bar_bot >= bar_top + 10,
        "expected tall enough bar ({bar_top}..={bar_bot}) to probe cleanly above diamond"
    );
    let y_probe = bar_top + 2;

    let scan_red_green = |frame: &RasterFrame| -> (u32, u32, u32, u32) {
        let mut r_min = u32::MAX;
        let mut r_max = 0_u32;
        let mut g_min = u32::MAX;
        let mut g_max = 0_u32;
        for x in rx0..rx1 {
            let p = px(frame, x, y_probe);
            if is_red(p) {
                r_min = r_min.min(x);
                r_max = r_max.max(x);
            }
            if is_green(p) {
                g_min = g_min.min(x);
                g_max = g_max.max(x);
            }
        }
        assert!(
            r_min <= r_max && g_min <= g_max,
            "expected both red and green halves on y_probe"
        );
        // Zero white background pixels between left red edge and right green edge!
        for x in r_min..=g_max {
            assert!(
                !is_white(px(frame, x, y_probe)),
                "unexpected white gap at x={x}, y={y_probe} (red={r_min}..={r_max}, green={g_min}..={g_max})"
            );
        }
        (r_min, r_max, g_min, g_max)
    };

    let (rest_r_min, rest_r_max, rest_g_min, rest_g_max) = scan_red_green(&resting);
    // Verify `targets()` rect width encompasses both painted halves.
    assert!(
        rest_r_min >= rx0 && rest_g_max <= rx1,
        "targets() rect [{rx0}, {rx1}] must span both painted halves [{rest_r_min}, {rest_g_max}]"
    );
    let rest_seam = 0.5 * f64::from(rest_r_max + rest_g_min);

    // 1. TransformAnchor::Center at scaleX=0.5: halves stay contiguous with zero gap,
    //    and asymmetric seam shifts rightward toward combined bbox center!
    let center_frame = session
        .render_frame(
            &p1(),
            Some(&FrameState {
                overrides: vec![TargetOverride {
                    transform: Some(Transform2D {
                        scale_x: 0.5,
                        anchor: TransformAnchor::Center {},
                        ..Default::default()
                    }),
                    ..ov(FrameTarget::Chart {
                        id: "ff-div".to_owned(),
                        target: ChartTarget::Range { range_index: 0 },
                        part: Some(ChartPart::Shape),
                    })
                }],
                ..Default::default()
            }),
        )
        .unwrap();
    let (_, c_r_max, c_g_min, _) = scan_red_green(&center_frame);
    let center_seam = 0.5 * f64::from(c_r_max + c_g_min);

    // 2. TransformAnchor::Baseline at scaleX=0.5 (used by revealChart): halves stay contiguous
    //    with zero gap AND seam stays pinned directly at resting midpoint x_mid!
    let baseline_frame = session
        .render_frame(
            &p1(),
            Some(&FrameState {
                overrides: vec![TargetOverride {
                    transform: Some(Transform2D {
                        scale_x: 0.5,
                        anchor: TransformAnchor::Baseline {},
                        ..Default::default()
                    }),
                    ..ov(FrameTarget::Chart {
                        id: "ff-div".to_owned(),
                        target: ChartTarget::Range { range_index: 0 },
                        part: Some(ChartPart::Shape),
                    })
                }],
                ..Default::default()
            }),
        )
        .unwrap();
    let (b_r_min, b_r_max, b_g_min, b_g_max) = scan_red_green(&baseline_frame);
    let baseline_seam = 0.5 * f64::from(b_r_max + b_g_min);
    assert!(
        (baseline_seam - rest_seam).abs() <= 1.0,
        "Baseline scaling must keep seam pinned at resting x_mid ({rest_seam}), got {baseline_seam}"
    );
    assert!(
        center_seam - baseline_seam > 15.0,
        "Asymmetric [10, 30, 90] row must pivot distinctly under Center ({center_seam}) vs Baseline ({baseline_seam})"
    );
    assert!(
        b_r_min > rest_r_min + 5 && b_g_max < rest_g_max - 5,
        "Baseline scaleX=0.5 must contract both halves inward toward seam"
    );

    // 3. Dimmed opacity=0.35 on Shape: single isolated opacity layer produces uniform dimmed color
    //    with zero double-paint darkening at the seam.
    let dimmed_frame = session
        .render_frame(
            &p1(),
            Some(&FrameState {
                overrides: vec![TargetOverride {
                    opacity: Some(0.35),
                    ..ov(FrameTarget::Chart {
                        id: "ff-div".to_owned(),
                        target: ChartTarget::Range { range_index: 0 },
                        part: Some(ChartPart::Shape),
                    })
                }],
                ..Default::default()
            }),
        )
        .unwrap();
    assert_all_opaque(&dimmed_frame);
    let dim_low = px(&dimmed_frame, rest_r_min + 4, y_probe);
    let dim_high = px(&dimmed_frame, rest_g_max - 4, y_probe);
    // Sanity-check dimmed interior colors against 0.35 over #FFFFFF.
    assert!((i32::from(dim_low[0]) - 243).abs() <= 2 && (i32::from(dim_low[1]) - 179).abs() <= 2);
    assert!((i32::from(dim_high[0]) - 173).abs() <= 2 && (i32::from(dim_high[1]) - 223).abs() <= 2);
    // Across the asymmetric seam, single-layer compositing exhibits zero double-paint darkening
    // (no pixel darker than `min(sum(dim_low), sum(dim_high))`) and zero white gap.
    let rgb_sum = |p: [u8; 4]| i32::from(p[0]) + i32::from(p[1]) + i32::from(p[2]);
    let min_dim_sum = rgb_sum(dim_low).min(rgb_sum(dim_high));
    let seam_center = rest_seam.round() as u32;
    for x in (seam_center.saturating_sub(3))..=(seam_center + 3) {
        let p = px(&dimmed_frame, x, y_probe);
        let s = rgb_sum(p);
        assert!(
            s >= min_dim_sum - 6,
            "seam pixel x={x} RGB={p:?} (sum={s}) is darker than single-layer dimmed bars ({min_dim_sum}); double-paint overlap!"
        );
        assert!(
            !is_white(p),
            "unexpected white gap at dimmed seam pixel x={x} RGB={p:?}"
        );
    }

    // 3b. Pixel-aligned seam: place midpoint at an exact integer pixel boundary (derived from the
    //     fixed `xLim: [0, 100]` plot_box) and verify 100% uniform alpha right across the seam
    //     (every pixel left of seam == dim_low, every pixel at/right of seam == dim_high).
    let Some(crate::compiler::layout::LaidOutNodeKind::Chart(laid_chart)) = compiled_a
        .layout()
        .node(compiled_a.doc().pages[0].node_by_element_id["ff-div"])
        .map(|n| &n.kind)
    else {
        panic!("expected laid-out chart node for ff-div");
    };
    let chart_origin_x = f64::from(div_chart.rect.x().get());
    let plot_x0 = chart_origin_x + f64::from(laid_chart.plot_box.x().get());
    let plot_w = f64::from(laid_chart.plot_box.width().get());
    let target_seam_px = ((plot_x0 + 0.30 * plot_w) * f64::from(scale)).round();
    let aligned_mid = ((target_seam_px / f64::from(scale) - plot_x0) / plot_w) * 100.0;
    let mut aligned_doc = doc.clone();
    aligned_doc["pages"][0]["root"]["child"]["spec"]["ranges"][0]["midpoint"] = json!(aligned_mid);
    let aligned_compiled = compile(
        &serde_json::to_string(&aligned_doc).unwrap(),
        &fonts,
        &images,
    )
    .unwrap();
    let mut aligned_session = aligned_compiled
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale },
        })
        .unwrap();
    let aligned_dimmed = aligned_session
        .render_frame(
            &p1(),
            Some(&FrameState {
                overrides: vec![TargetOverride {
                    opacity: Some(0.35),
                    ..ov(FrameTarget::Chart {
                        id: "ff-div".to_owned(),
                        target: ChartTarget::Range { range_index: 0 },
                        part: Some(ChartPart::Shape),
                    })
                }],
                ..Default::default()
            }),
        )
        .unwrap();
    let seam_px = target_seam_px as u32;
    for dx in 1..=3 {
        assert_eq!(
            px(&aligned_dimmed, seam_px - dx, y_probe),
            dim_low,
            "pixel-aligned left side x={} must match exact dim_low",
            seam_px - dx
        );
    }
    for dx in 0..=2 {
        assert_eq!(
            px(&aligned_dimmed, seam_px + dx, y_probe),
            dim_high,
            "pixel-aligned right side x={} must match exact dim_high",
            seam_px + dx
        );
    }

    // 4. Uniform footballField stays byte-for-byte identical between Center and Baseline anchors.
    let uni_center = session
        .render_frame(
            &p2(),
            Some(&FrameState {
                overrides: vec![TargetOverride {
                    transform: Some(Transform2D {
                        scale_x: 0.5,
                        anchor: TransformAnchor::Center {},
                        ..Default::default()
                    }),
                    ..ov(FrameTarget::Chart {
                        id: "ff-uni".to_owned(),
                        target: ChartTarget::Range { range_index: 0 },
                        part: Some(ChartPart::Shape),
                    })
                }],
                ..Default::default()
            }),
        )
        .unwrap();
    let uni_baseline = session
        .render_frame(
            &p2(),
            Some(&FrameState {
                overrides: vec![TargetOverride {
                    transform: Some(Transform2D {
                        scale_x: 0.5,
                        anchor: TransformAnchor::Baseline {},
                        ..Default::default()
                    }),
                    ..ov(FrameTarget::Chart {
                        id: "ff-uni".to_owned(),
                        target: ChartTarget::Range { range_index: 0 },
                        part: Some(ChartPart::Shape),
                    })
                }],
                ..Default::default()
            }),
        )
        .unwrap();
    assert_eq!(
        uni_center, uni_baseline,
        "uniform footballField must remain pixel-identical under Baseline vs Center"
    );
}

#[cfg(feature = "raster")]
#[test]
fn xy_lines_frame_target_validation_and_progressive_stroke_reveal_with_along_stroke_markers() {
    let fonts = default_latin_fonts();
    let images = ImageAssets::new();
    let spec = json!({
        "defaultPageSize": { "width": 360.0, "height": 220.0 },
        "themes": chart_themes(),
        "defaultTheme": "light",
        "pages": [{
            "type": "page",
            "id": "p-xy-lines-anim",
            "root": {
                "type": "box",
                "padding": { "top": 10.0, "right": 10.0, "bottom": 10.0, "left": 10.0 },
                "child": {
                    "type": "chart",
                    "id": "xl-chart",
                    "spec": {
                        "type": "xyLines",
                        "series": [
                            {
                                "name": "CurveA",
                                "points": [
                                    { "x": 0.0, "y": 10.0 },
                                    { "x": 5.0, "y": 40.0 },
                                    { "x": 14.0, "y": 65.0 },
                                    { "x": 19.0, "y": 85.0 }
                                ],
                                "color": "#2563eb",
                                "marker": "circle"
                            },
                            {
                                "name": "CurveB",
                                "points": [
                                    { "x": 0.0, "y": 20.0 },
                                    { "x": 10.0, "y": 50.0 },
                                    { "x": 19.0, "y": 84.5 }
                                ],
                                "color": "#10b981",
                                "lineStyle": "dashed",
                                "marker": "square"
                            }
                        ],
                        "xLim": { "min": 0.0, "max": 20.0 },
                        "yLim": { "min": 0.0, "max": 100.0 },
                        "endLabels": "name",
                        "marks": [
                            { "type": "referenceLine", "axis": "x", "value": 12.0, "label": "Mid" }
                        ]
                    }
                }
            }
        }]
    });

    let compiled = compile(&spec.to_string(), &fonts, &images).unwrap();
    assert!(
        !compiled.has_errors(),
        "expected zero diagnostics, got {:?}",
        compiled.diagnostics()
    );

    let mut session = compiled
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.0 },
        })
        .unwrap();

    // Frame validation rejects incompatible ChartTargets (XyPoint, Bar) and out-of-bounds Series/Mark.
    for bad_target in [
        ChartTarget::XyPoint {
            series_index: 0,
            point_index: 0,
        },
        ChartTarget::Bar { category_index: 0 },
        ChartTarget::Series { series_index: 2 },
        ChartTarget::Mark { mark_index: 1 },
    ] {
        let err = session
            .render_frame(
                &p1(),
                Some(&FrameState {
                    overrides: vec![TargetOverride {
                        opacity: Some(0.5),
                        ..ov(FrameTarget::Chart {
                            id: "xl-chart".to_owned(),
                            target: bad_target,
                            part: None,
                        })
                    }],
                    ..Default::default()
                }),
            )
            .unwrap_err();
        assert_eq!(err.code(), ErrorCode::InvalidFrameState);
    }

    // Valid Series and Mark targets animate cleanly: resting == progress 1.0, progress 0.0 hides
    // plot-box stroke/markers, progress 0.4 reveals left half + reached markers while right half stays blank.
    let resting = session.render_frame(&p1(), None).unwrap();
    let is_blue = |p: [u8; 4]| p[2] > 180 && p[0] < 90 && p[1] < 140;
    let render_s0 =
        |session: &mut crate::raster::RasterSession, progress: f32, hide_markers: bool| {
            let mut overrides = vec![TargetOverride {
                stroke_reveal: Some(stroke_rev(progress)),
                ..ov(FrameTarget::Chart {
                    id: "xl-chart".to_owned(),
                    target: ChartTarget::Series { series_index: 0 },
                    part: None,
                })
            }];
            if hide_markers {
                overrides.push(TargetOverride {
                    opacity: Some(0.0),
                    ..ov(FrameTarget::Chart {
                        id: "xl-chart".to_owned(),
                        target: ChartTarget::Series { series_index: 0 },
                        part: Some(ChartPart::Marker),
                    })
                });
            }
            session
                .render_frame(
                    &p1(),
                    Some(&FrameState {
                        overrides,
                        ..Default::default()
                    }),
                )
                .unwrap()
        };

    let f0 = render_s0(&mut session, 0.0, false);
    let f40 = render_s0(&mut session, 0.4, false);
    let f40_no_markers = render_s0(&mut session, 0.4, true);
    let f100 = render_s0(&mut session, 1.0, false);
    assert_eq!(f100, resting);

    // Plot-box interior roughly x in 35..280, y in 15..185 (excluding right-edge "CurveA" label).
    assert_eq!(
        count_color_in_rect(&f0, 35, 15, 280, 185, is_blue),
        0,
        "xyLines series 0 at p=0.0 must draw zero plot-box blue pixels"
    );
    assert!(
        count_color_in_rect(&f40, 35, 15, 160, 185, is_blue)
            > count_color_in_rect(&f40_no_markers, 35, 15, 160, 185, is_blue),
        "xyLines AlongStroke must reveal reached markers at p=0.4"
    );
    assert_eq!(
        count_color_in_rect(&f40, 220, 15, 280, 185, is_blue),
        0,
        "xyLines right segment beyond p=0.4 must remain unrevealed"
    );
    assert!(
        count_color_in_rect(&f100, 220, 15, 280, 185, is_blue) > 20,
        "xyLines right segment at p=1.0 must be fully revealed"
    );
}

// ============================================================================
// Slide-to-Slide Morph Core Compositor (Spec 1 Scenarios 1-10)
// ============================================================================

#[cfg(feature = "raster")]
fn morph_spec(
    progress: f32,
    from_state: Option<FrameState>,
    to_state: Option<FrameState>,
) -> TransitionSpec {
    TransitionSpec {
        kind: TransitionKind::Morph {
            exclude: Vec::new(),
            pairs: Vec::new(),
        },
        progress,
        from_state,
        to_state,
    }
}

#[cfg(feature = "raster")]
#[test]
fn morph_scenario_1_wire_contract_and_validation_symmetry() {
    let fonts = default_latin_fonts();
    let images = ImageAssets::new();

    // Wire round-trip and deny_unknown_fields.
    let spec_val = morph_spec(0.5, None, None);
    let json_str = serde_json::to_string(&spec_val).unwrap();
    assert!(json_str.contains(r#""kind":{"type":"morph"}"#));
    assert_eq!(
        serde_json::from_str::<TransitionSpec>(&json_str).unwrap(),
        spec_val
    );
    assert!(
        serde_json::from_str::<TransitionSpec>(
            r#"{"kind":{"type":"morph","extra":1},"progress":0.5}"#,
        )
        .is_err()
    );

    let doc_json = json!({
        "defaultPageSize": { "width": 200.0, "height": 120.0 },
        "themes": base_themes(),
        "defaultTheme": "light",
        "pages": [
            {
                "type": "page",
                "id": "p1",
                "root": {
                    "type": "box",
                    "id": "card",
                    "width": 60.0,
                    "height": 40.0,
                    "fill": { "type": "solid", "color": "#dc2626" }
                }
            },
            {
                "type": "page",
                "id": "p2",
                "size": { "width": 240.0, "height": 120.0 },
                "root": {
                    "type": "box",
                    "id": "card",
                    "width": 60.0,
                    "height": 40.0,
                    "fill": { "type": "solid", "color": "#2563eb" }
                }
            }
        ]
    });
    let compiled = compile(&doc_json.to_string(), &fonts, &images).unwrap();
    let mut scale_sess = compiled
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.0 },
        })
        .unwrap();

    // Invalid progress -> INVALID_FRAME_STATE.
    for bad_progress in [-0.1_f32, 1.1, f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        let err = scale_sess
            .render_transition(&p1(), &p1(), &morph_spec(bad_progress, None, None))
            .unwrap_err();
        assert_eq!(err.code(), ErrorCode::InvalidFrameState);
    }

    // Invalid fromState / toState -> INVALID_FRAME_STATE even at p = 0.0 and p = 1.0.
    let bad_state = FrameState {
        overrides: vec![TargetOverride {
            opacity: Some(0.5),
            ..ov(FrameTarget::Node {
                id: "nonexistent".to_owned(),
            })
        }],
        ..Default::default()
    };
    for p in [0.0_f32, 0.5, 1.0] {
        assert_eq!(
            scale_sess
                .render_transition(&p1(), &p1(), &morph_spec(p, Some(bad_state.clone()), None))
                .unwrap_err()
                .code(),
            ErrorCode::InvalidFrameState
        );
        assert_eq!(
            scale_sess
                .render_transition(&p1(), &p1(), &morph_spec(p, None, Some(bad_state.clone())))
                .unwrap_err()
                .code(),
            ErrorCode::InvalidFrameState
        );
    }

    // Invalid page selector -> INVALID_PAGE_SELECTOR.
    assert_eq!(
        scale_sess
            .render_transition(
                &PageSelector::Id("missing".to_owned()),
                &p1(),
                &morph_spec(0.5, None, None),
            )
            .unwrap_err()
            .code(),
        ErrorCode::InvalidPageSelector
    );

    // Differing resolved pixel dimensions under Scale -> RASTER_EMIT_FAILED even at p = 0.0 and p = 1.0.
    for p in [0.0_f32, 0.5, 1.0] {
        assert_eq!(
            scale_sess
                .render_transition(&p1(), &p2(), &morph_spec(p, None, None))
                .unwrap_err()
                .code(),
            ErrorCode::RasterEmitFailed
        );
        assert_eq!(
            scale_sess
                .render_transition_png(&p1(), &p2(), &morph_spec(p, None, None))
                .unwrap_err()
                .code(),
            ErrorCode::RasterEmitFailed
        );
    }
}

#[cfg(feature = "raster")]
#[test]
fn morph_scenario_2_endpoint_exactness_and_opaque_alpha() {
    let fonts = default_latin_fonts();
    let images = ImageAssets::new();
    let doc_json = json!({
        "defaultPageSize": { "width": 320.0, "height": 180.0 },
        "themes": base_themes(),
        "defaultTheme": "light",
        "pages": [
            {
                "type": "page",
                "id": "p1",
                "fill": { "type": "solid", "color": "#f8fafc" },
                "root": {
                    "type": "layer",
                    "children": [{
                        "inset": { "top": 20.0, "right": 0.0, "bottom": 0.0, "left": 20.0 },
                        "node": {
                            "type": "box",
                            "id": "hero",
                            "width": 100.0,
                            "height": 60.0,
                            "radius": 6.0,
                            "fill": { "type": "solid", "color": "#dc2626" }
                        }
                    }]
                }
            },
            {
                "type": "page",
                "id": "p2",
                "fill": { "type": "solid", "color": "#0f172a" },
                "root": {
                    "type": "layer",
                    "children": [{
                        "inset": { "top": 80.0, "right": 0.0, "bottom": 0.0, "left": 180.0 },
                        "node": {
                            "type": "box",
                            "id": "hero",
                            "width": 120.0,
                            "height": 70.0,
                            "radius": 6.0,
                            "fill": { "type": "solid", "color": "#2563eb" }
                        }
                    }]
                }
            }
        ]
    });

    let compiled = compile(&doc_json.to_string(), &fonts, &images).unwrap();
    let mut session = compiled
        .raster_session(&RasterOptions {
            size: RasterSize::Canvas {
                width: 320,
                height: 180,
            },
        })
        .unwrap();

    let from_state = FrameState {
        overrides: vec![TargetOverride {
            opacity: Some(0.85),
            transform: Some(Transform2D {
                translate_x: 6.0,
                ..Default::default()
            }),
            ..ov(FrameTarget::Node {
                id: "hero".to_owned(),
            })
        }],
        emphasis_boxes: vec![EmphasisBox {
            region: EmphasisBoxRegion::Target {
                target: FrameTarget::Node {
                    id: "hero".to_owned(),
                },
            },
            style: EmphasisStyle::Box,
            stroke_color: Some("#f59e0b".to_owned()),
            stroke_width: 2.0,
            fill_color: None,
            fill_blend: EmphasisFillBlend::Auto,
            padding: 4.0,
            radius: 4.0,
            progress: 1.0,
            opacity: 1.0,
        }],
        spotlight: Some(SpotlightSpec {
            cutouts: vec![SpotlightCutout {
                region: EmphasisBoxRegion::Target {
                    target: FrameTarget::Node {
                        id: "hero".to_owned(),
                    },
                },
                padding: 4.0,
                radius: 4.0,
                weight: 1.0,
            }],
            dim_opacity: 0.3,
            opacity: 1.0,
        }),
        camera: Some(CameraSpec {
            rect: CameraRect {
                x: 0.0,
                y: 0.0,
                width: 160.0,
                height: 90.0,
            },
        }),
    };
    let to_state = FrameState {
        overrides: vec![TargetOverride {
            opacity: Some(0.9),
            ..ov(FrameTarget::Node {
                id: "hero".to_owned(),
            })
        }],
        emphasis_boxes: vec![EmphasisBox {
            region: EmphasisBoxRegion::Target {
                target: FrameTarget::Node {
                    id: "hero".to_owned(),
                },
            },
            style: EmphasisStyle::Wash,
            stroke_color: None,
            stroke_width: 0.0,
            fill_color: Some("#38bdf880".to_owned()),
            fill_blend: EmphasisFillBlend::Auto,
            padding: 4.0,
            radius: 4.0,
            progress: 1.0,
            opacity: 1.0,
        }],
        spotlight: None,
        camera: Some(CameraSpec {
            rect: CameraRect {
                x: 120.0,
                y: 50.0,
                width: 200.0,
                height: 112.5,
            },
        }),
    };

    let expected_0 = session.render_frame(&p1(), Some(&from_state)).unwrap();
    let expected_0_png = session.render_png(&p1(), Some(&from_state)).unwrap();
    let expected_1 = session.render_frame(&p2(), Some(&to_state)).unwrap();
    let expected_1_png = session.render_png(&p2(), Some(&to_state)).unwrap();

    let t0 = morph_spec(0.0, Some(from_state.clone()), Some(to_state.clone()));
    let t50 = morph_spec(0.5, Some(from_state.clone()), Some(to_state.clone()));
    let t100 = morph_spec(1.0, Some(from_state), Some(to_state));

    let f0 = session.render_transition(&p1(), &p2(), &t0).unwrap();
    let f0_png = session.render_transition_png(&p1(), &p2(), &t0).unwrap();
    let f50 = session.render_transition(&p1(), &p2(), &t50).unwrap();
    let f100 = session.render_transition(&p1(), &p2(), &t100).unwrap();
    let f100_png = session.render_transition_png(&p1(), &p2(), &t100).unwrap();

    assert_all_opaque(&f0);
    assert_all_opaque(&f50);
    assert_all_opaque(&f100);
    assert_eq!(f0, expected_0);
    assert_eq!(f0_png, expected_0_png);
    assert_eq!(f100, expected_1);
    assert_eq!(f100_png, expected_1_png);
}

#[cfg(feature = "raster")]
#[test]
fn morph_scenario_3_unconditional_zero_match_fade_fast_path() {
    let fonts = default_latin_fonts();
    let images = ImageAssets::new();
    let doc_json = json!({
        "defaultPageSize": { "width": 320.0, "height": 180.0 },
        "themes": base_themes(),
        "defaultTheme": "light",
        "pages": [
            {
                "type": "page",
                "id": "a",
                "fill": { "type": "solid", "color": "#f8fafc" },
                "root": {
                    "type": "box",
                    "width": 120.0,
                    "height": 80.0,
                    "fill": { "type": "solid", "color": "#dc2626" }
                }
            },
            {
                "type": "page",
                "id": "b",
                "fill": { "type": "solid", "color": "#0f172a" },
                "root": {
                    "type": "box",
                    "width": 140.0,
                    "height": 90.0,
                    "fill": { "type": "solid", "color": "#2563eb" }
                }
            },
            {
                "type": "page",
                "id": "portrait",
                "size": { "width": 180.0, "height": 320.0 },
                "fill": { "type": "solid", "color": "#fef3c7" },
                "root": {
                    "type": "box",
                    "width": 100.0,
                    "height": 160.0,
                    "fill": { "type": "solid", "color": "#16a34a" }
                }
            },
            {
                "type": "page",
                "id": "empty-wrap-a",
                "fill": { "type": "solid", "color": "#f1f5f9" },
                "root": {
                    "type": "layer",
                    "children": [
                        {
                            "inset": { "top": 20.0, "right": 0.0, "bottom": 0.0, "left": 20.0 },
                            "node": {
                                "type": "stack",
                                "id": "empty-wrapper",
                                "children": [{
                                    "node": {
                                        "type": "box",
                                        "width": 80.0,
                                        "height": 40.0
                                    }
                                }]
                            }
                        },
                        {
                            "inset": { "top": 30.0, "right": 0.0, "bottom": 0.0, "left": 30.0 },
                            "node": {
                                "type": "box",
                                "width": 100.0,
                                "height": 60.0,
                                "fill": { "type": "solid", "color": "#dc2626" }
                            }
                        }
                    ]
                }
            },
            {
                "type": "page",
                "id": "empty-wrap-b",
                "fill": { "type": "solid", "color": "#e2e8f0" },
                "root": {
                    "type": "layer",
                    "children": [
                        {
                            "inset": { "top": 40.0, "right": 0.0, "bottom": 0.0, "left": 140.0 },
                            "node": {
                                "type": "stack",
                                "id": "empty-wrapper",
                                "children": [{
                                    "node": {
                                        "type": "box",
                                        "width": 80.0,
                                        "height": 40.0
                                    }
                                }]
                            }
                        },
                        {
                            "inset": { "top": 30.0, "right": 0.0, "bottom": 0.0, "left": 30.0 },
                            "node": {
                                "type": "box",
                                "width": 100.0,
                                "height": 60.0,
                                "fill": { "type": "solid", "color": "#dc2626" }
                            }
                        }
                    ]
                }
            }
        ]
    });
    let compiled = compile(&doc_json.to_string(), &fonts, &images).unwrap();
    let mut session = compiled
        .raster_session(&RasterOptions {
            size: RasterSize::Canvas {
                width: 320,
                height: 180,
            },
        })
        .unwrap();

    let pa = PageSelector::Id("a".to_owned());
    let pb = PageSelector::Id("b".to_owned());
    let p_portrait = PageSelector::Id("portrait".to_owned());
    let p_ew_a = PageSelector::Id("empty-wrap-a".to_owned());
    let p_ew_b = PageSelector::Id("empty-wrap-b".to_owned());

    let assert_matches_fade = |sess: &mut crate::raster::RasterSession,
                               from: &PageSelector,
                               to: &PageSelector,
                               fs_a: Option<FrameState>,
                               fs_b: Option<FrameState>,
                               label: &str| {
        let m = sess
            .render_transition(from, to, &morph_spec(0.5, fs_a.clone(), fs_b.clone()))
            .unwrap();
        let f = sess
            .render_transition(
                from,
                to,
                &TransitionSpec {
                    kind: TransitionKind::Fade {},
                    progress: 0.5,
                    from_state: fs_a,
                    to_state: fs_b,
                },
            )
            .unwrap();
        assert_all_opaque(&m);
        assert_eq!(
            m, f,
            "{label}: zero-match Morph must match Fade byte-for-byte"
        );
    };

    // (a) Resting cameras.
    assert_matches_fade(&mut session, &pa, &pb, None, None, "resting cameras");

    // (b) Active camera on from_state.
    let cam_from = FrameState {
        camera: Some(CameraSpec {
            rect: CameraRect {
                x: 0.0,
                y: 0.0,
                width: 160.0,
                height: 90.0,
            },
        }),
        ..Default::default()
    };
    assert_matches_fade(
        &mut session,
        &pa,
        &pb,
        Some(cam_from),
        None,
        "active camera",
    );

    // (c) Differing page sizes under Canvas.
    assert_matches_fade(
        &mut session,
        &p_portrait,
        &pb,
        None,
        None,
        "differing-size Canvas",
    );

    // (d) Elided positive-size matched Stack wrapper with zero unmatched painted descendants
    //     followed by an unmatched painted sibling (verify strictly positive laid-out dimensions
    //     so `empty-wrapper` reaches `MorphActorMode::ElidedWrapper` instead of zero-size hiding).
    let targets = compiled.targets();
    for page_id in ["empty-wrap-a", "empty-wrap-b"] {
        let page = targets
            .pages
            .iter()
            .find(|p| p.page_id.as_deref() == Some(page_id))
            .expect("empty-wrap page target");
        let wrap = page
            .nodes
            .iter()
            .find(|n| n.id == "empty-wrapper")
            .expect("empty-wrapper node target");
        assert!(
            wrap.rect.width().get() > 0.0 && wrap.rect.height().get() > 0.0,
            "{page_id}: empty-wrapper must have strictly positive laid-out size, got {:?}",
            wrap.rect
        );
    }
    assert_matches_fade(
        &mut session,
        &p_ew_a,
        &p_ew_b,
        None,
        None,
        "elided positive-size Stack wrapper",
    );
}

#[cfg(feature = "raster")]
#[test]
fn morph_scenario_4_identical_page_zero_static_chrome_blink() {
    let fonts = default_latin_fonts();
    let images = ImageAssets::new();
    let doc_json = json!({
        "defaultPageSize": { "width": 320.0, "height": 180.0 },
        "themes": base_themes(),
        "defaultTheme": "light",
        "pages": [{
            "type": "page",
            "id": "same",
            "fill": { "type": "solid", "color": "#ffffff" },
            "root": {
                "type": "layer",
                "children": [
                    {
                        "inset": { "top": 10.0, "right": 0.0, "bottom": 0.0, "left": 10.0 },
                        "node": {
                            "type": "box",
                            "width": 80.0,
                            "height": 40.0,
                            "fill": { "type": "solid", "color": "#1d4ed8" }
                        }
                    },
                    {
                        "inset": { "top": 80.0, "right": 0.0, "bottom": 0.0, "left": 20.0 },
                        "node": {
                            "type": "box",
                            "id": "mover",
                            "width": 60.0,
                            "height": 40.0,
                            "fill": { "type": "solid", "color": "#dc2626" }
                        }
                    },
                    {
                        "inset": { "top": 10.0, "right": 0.0, "bottom": 0.0, "left": 200.0 },
                        "node": {
                            "type": "box",
                            "id": "fader",
                            "width": 80.0,
                            "height": 40.0,
                            "fill": { "type": "solid", "color": "#16a34a" }
                        }
                    }
                ]
            }
        }]
    });
    let compiled = compile(&doc_json.to_string(), &fonts, &images).unwrap();
    let mut session = compiled
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.0 },
        })
        .unwrap();

    let resting = session.render_frame(&p1(), None).unwrap();
    assert_eq!(px(&resting, 40, 30), [29, 78, 216, 255]);

    // (a) Matched-node override change only -> zero static-chrome blink, mover at midpoint.
    let to_move = FrameState {
        overrides: vec![TargetOverride {
            transform: Some(Transform2D {
                translate_x: 100.0,
                ..Default::default()
            }),
            ..ov(FrameTarget::Node {
                id: "mover".to_owned(),
            })
        }],
        ..Default::default()
    };
    let mid_a = session
        .render_transition(&p1(), &p1(), &morph_spec(0.5, None, Some(to_move.clone())))
        .unwrap();
    assert_all_opaque(&mid_a);
    assert_eq!(
        px(&mid_a, 40, 30),
        [29, 78, 216, 255],
        "static chrome must stay exact resting blue with zero midpoint blink"
    );
    // Mover moved from x=20..80 to x=120..180 -> midpoint x=70..130 (center x=100, y=100).
    assert_eq!(px(&mid_a, 100, 100), [220, 38, 38, 255]);

    // (b) Second named node hidden on to_state (`opacity: 0.0`) -> still zero chrome blink,
    //     while `fader` fades cleanly to ~50% over white without snapping.
    let mut to_move_and_hide = to_move;
    to_move_and_hide.overrides.push(TargetOverride {
        opacity: Some(0.0),
        ..ov(FrameTarget::Node {
            id: "fader".to_owned(),
        })
    });
    let mid_b = session
        .render_transition(&p1(), &p1(), &morph_spec(0.5, None, Some(to_move_and_hide)))
        .unwrap();
    assert_all_opaque(&mid_b);
    assert_eq!(
        px(&mid_b, 40, 30),
        [29, 78, 216, 255],
        "static chrome must remain exact resting blue when unmatched override triggers two-buffer blend"
    );
    // `fader` (#16a34a = [22, 163, 74]) blended 50% over #ffffff -> ~[138, 209, 164, 255].
    let fader_px = px(&mid_b, 240, 30);
    assert!(
        fader_px[0] > 120 && fader_px[0] < 160 && fader_px[1] > 195 && fader_px[1] < 225,
        "hidden-on-to_state node must fade smoothly at p=0.5, got {fader_px:?}"
    );
    // `mover` still sits cleanly at midpoint.
    assert_eq!(px(&mid_b, 100, 100), [220, 38, 38, 255]);

    // (c) Identical `SpotlightSpec` and `EmphasisBox` overlays on `from_state` and `to_state`
    //     when `from_idx == to_idx` must stay at steady full intensity at p=0.5 (no midpoint dip).
    let shared_spot = SpotlightSpec {
        cutouts: vec![SpotlightCutout {
            region: EmphasisBoxRegion::Target {
                target: FrameTarget::Node {
                    id: "fader".to_owned(),
                },
            },
            padding: 2.0,
            radius: 0.0,
            weight: 1.0,
        }],
        dim_opacity: 0.25,
        opacity: 1.0,
    };
    let shared_emph = EmphasisBox {
        region: EmphasisBoxRegion::Rect {
            x: 100.0,
            y: 130.0,
            width: 80.0,
            height: 40.0,
        },
        style: EmphasisStyle::Wash,
        stroke_color: None,
        stroke_width: 0.0,
        fill_color: Some("#ef444480".to_owned()),
        fill_blend: EmphasisFillBlend::SourceOver,
        padding: 0.0,
        radius: 0.0,
        progress: 1.0,
        opacity: 1.0,
    };
    let from_same_overlays = FrameState {
        spotlight: Some(shared_spot.clone()),
        emphasis_boxes: vec![shared_emph.clone()],
        ..Default::default()
    };
    let to_same_overlays = FrameState {
        overrides: vec![TargetOverride {
            transform: Some(Transform2D {
                translate_x: 100.0,
                ..Default::default()
            }),
            ..ov(FrameTarget::Node {
                id: "mover".to_owned(),
            })
        }],
        spotlight: Some(shared_spot),
        emphasis_boxes: vec![shared_emph],
        ..Default::default()
    };
    let ref_overlay = session
        .render_frame(&p1(), Some(&from_same_overlays))
        .unwrap();
    let mid_c = session
        .render_transition(
            &p1(),
            &p1(),
            &morph_spec(0.5, Some(from_same_overlays), Some(to_same_overlays)),
        )
        .unwrap();
    assert_all_opaque(&mid_c);
    // Static chrome outside spotlight cutout must hold exact steady spotlight intensity (dimmed
    // identically to resting overlay frame, strictly lighter than undimmed [29, 78, 216, 255]).
    assert_ne!(px(&ref_overlay, 40, 30), [29, 78, 216, 255]);
    assert_eq!(
        px(&mid_c, 40, 30),
        px(&ref_overlay, 40, 30),
        "identical same-page SpotlightSpec must stay at exact steady intensity at p=0.5"
    );
    // `fader` inside spotlight cutout stays exact undimmed green.
    assert_eq!(px(&mid_c, 240, 30), [22, 163, 74, 255]);
    // Identical `EmphasisBox` wash stays at exact steady intensity at p=0.5 (strictly distinct from white).
    assert_ne!(px(&ref_overlay, 140, 150), [255, 255, 255, 255]);
    assert_eq!(
        px(&mid_c, 140, 150),
        px(&ref_overlay, 140, 150),
        "identical same-page EmphasisBox must stay at exact steady intensity at p=0.5"
    );
    // `mover` still advances to midpoint (dimmed by the steady spotlight wash).
    assert_ne!(px(&mid_c, 100, 100), [255, 255, 255, 255]);
}

#[cfg(feature = "raster")]
#[test]
fn morph_scenario_5_exact_fixed_point_crossfade_zero_midpoint_alpha_dip() {
    let fonts = default_latin_fonts();
    let images = ImageAssets::new();
    let doc_json = json!({
        "defaultPageSize": { "width": 160.0, "height": 160.0 },
        "themes": base_themes(),
        "defaultTheme": "light",
        "pages": [
            {
                "type": "page",
                "id": "red-page",
                "fill": { "type": "solid", "color": "#00ff00" },
                "root": {
                    "type": "layer",
                    "children": [{
                        "inset": { "top": 20.0, "right": 0.0, "bottom": 0.0, "left": 20.0 },
                        "node": {
                            "type": "box",
                            "id": "card",
                            "width": 100.0,
                            "height": 100.0,
                            "fill": { "type": "solid", "color": "#ff0000" }
                        }
                    }]
                }
            },
            {
                "type": "page",
                "id": "blue-page",
                "fill": { "type": "solid", "color": "#00ff00" },
                "root": {
                    "type": "layer",
                    "children": [{
                        "inset": { "top": 20.0, "right": 0.0, "bottom": 0.0, "left": 20.0 },
                        "node": {
                            "type": "box",
                            "id": "card",
                            "width": 100.0,
                            "height": 100.0,
                            "fill": { "type": "solid", "color": "#0000ff" }
                        }
                    }]
                }
            }
        ]
    });
    let compiled = compile(&doc_json.to_string(), &fonts, &images).unwrap();
    let mut session = compiled
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.0 },
        })
        .unwrap();

    let mid = session
        .render_transition(&p1(), &p2(), &morph_spec(0.5, None, None))
        .unwrap();
    assert_all_opaque(&mid);
    // Exterior stays pure #00ff00.
    assert_eq!(px(&mid, 5, 5), [0, 255, 0, 255]);
    // Overlapping actor interior equals exact [128, 0, 128, 255] with G == 0 (zero background bleed!).
    for y in [30_u32, 70, 110] {
        for x in [30_u32, 70, 110] {
            assert_eq!(
                px(&mid, x, y),
                [128, 0, 128, 255],
                "pixel ({x}, {y}) must have exact fixed-point blend with zero midpoint alpha dip"
            );
        }
    }
}

#[cfg(feature = "raster")]
#[test]
fn morph_scenario_6_z_order_foreground_split_box_and_reparented_child() {
    let fonts = default_latin_fonts();
    let images = ImageAssets::new();

    // (a) Foreground Layer badge above matched actor + behind-sibling non-duplication.
    let fg_doc_json = json!({
        "defaultPageSize": { "width": 300.0, "height": 160.0 },
        "themes": base_themes(),
        "defaultTheme": "light",
        "pages": [
            {
                "type": "page",
                "id": "a",
                "fill": { "type": "solid", "color": "#ffffff" },
                "root": {
                    "type": "layer",
                    "children": [
                        {
                            "inset": { "top": 10.0, "right": 0.0, "bottom": 0.0, "left": 10.0 },
                            "node": {
                                "type": "box",
                                "width": 60.0,
                                "height": 40.0,
                                "fill": { "type": "solid", "color": "#0000ff80" }
                            }
                        },
                        {
                            "inset": { "top": 70.0, "right": 0.0, "bottom": 0.0, "left": 20.0 },
                            "node": {
                                "type": "box",
                                "id": "hero",
                                "width": 60.0,
                                "height": 60.0,
                                "fill": { "type": "solid", "color": "#dc2626" }
                            }
                        },
                        {
                            "inset": { "top": 80.0, "right": 0.0, "bottom": 0.0, "left": 120.0 },
                            "node": {
                                "type": "box",
                                "width": 60.0,
                                "height": 40.0,
                                "fill": { "type": "solid", "color": "#facc15" }
                            }
                        }
                    ]
                }
            },
            {
                "type": "page",
                "id": "b",
                "fill": { "type": "solid", "color": "#ffffff" },
                "root": {
                    "type": "layer",
                    "children": [
                        {
                            "inset": { "top": 70.0, "right": 0.0, "bottom": 0.0, "left": 220.0 },
                            "node": {
                                "type": "box",
                                "id": "hero",
                                "width": 60.0,
                                "height": 60.0,
                                "fill": { "type": "solid", "color": "#dc2626" }
                            }
                        },
                        {
                            "inset": { "top": 80.0, "right": 0.0, "bottom": 0.0, "left": 120.0 },
                            "node": {
                                "type": "box",
                                "width": 60.0,
                                "height": 40.0,
                                "fill": { "type": "solid", "color": "#facc15" }
                            }
                        }
                    ]
                }
            }
        ]
    });
    let fg_compiled = compile(&fg_doc_json.to_string(), &fonts, &images).unwrap();
    let mut fg_sess = fg_compiled
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.0 },
        })
        .unwrap();
    // Use p = 0.25 (alpha_a = 1 - 0.25/0.65 = 0.6154, alpha_b = 0.0) and p = 0.5 (hero directly under badge at x=120..180).
    let fg_mid = fg_sess
        .render_transition(&p1(), &p2(), &morph_spec(0.5, None, None))
        .unwrap();
    assert_all_opaque(&fg_mid);
    // At p=0.5, hero occupies x=120..180, y=70..130; badge occupies x=120..180, y=80..120.
    // Above the badge (y=74), hero red is visible.
    assert_eq!(px(&fg_mid, 150, 74), [220, 38, 38, 255]);
    // Inside the badge (y=100), foreground yellow badge paints OVER hero red (strong green channel from #facc15 = [250, 204, 21]).
    let badge_px = px(&fg_mid, 150, 100);
    assert!(
        badge_px[1] > 100 && badge_px[0] > 220,
        "foreground badge must paint above matched actor at (150, 100), got {badge_px:?}"
    );
    // Behind-only semi-transparent blue box at (30, 30) on Page A only: at p=0.25, alpha_a = 0.6154,
    // effective blue alpha over white = 0.5 * 0.6154 = 0.3077 -> R = G ≈ 255 * (1 - 0.3077) = 177.
    // If painted TWICE (both Behind and Foreground), effective alpha would be ~0.52 -> R = G ≈ 122!
    let fg_early = fg_sess
        .render_transition(&p1(), &p2(), &morph_spec(0.25, None, None))
        .unwrap();
    let behind_px = px(&fg_early, 30, 30);
    assert!(
        behind_px[0] >= 165 && behind_px[0] <= 190 && behind_px[2] == 255,
        "behind-only sibling under foreground Layer must paint exactly once (not duplicated), got {behind_px:?}"
    );

    // (b) Split stroked Box: fill behind matched child, inset stroke IN FRONT of matched child.
    let split_doc_json = json!({
        "defaultPageSize": { "width": 240.0, "height": 160.0 },
        "themes": base_themes(),
        "defaultTheme": "light",
        "pages": [
            {
                "type": "page",
                "id": "a",
                "fill": { "type": "solid", "color": "#ffffff" },
                "root": {
                    "type": "layer",
                    "children": [{
                        "inset": { "top": 20.0, "right": 0.0, "bottom": 0.0, "left": 20.0 },
                        "node": {
                            "type": "box",
                            "id": "frame",
                            "width": 120.0,
                            "height": 100.0,
                            "fill": { "type": "solid", "color": "#e2e8f0" },
                            "stroke": {
                                "top": { "weight": 12.0, "color": "#dc2626" },
                                "right": { "weight": 12.0, "color": "#dc2626" },
                                "bottom": { "weight": 12.0, "color": "#dc2626" },
                                "left": { "weight": 12.0, "color": "#dc2626" }
                            },
                            "padding": { "top": 12.0, "right": 12.0, "bottom": 12.0, "left": 12.0 },
                            "child": {
                                "type": "box",
                                "id": "inner",
                                "width": 60.0,
                                "height": 40.0,
                                "fill": { "type": "solid", "color": "#2563eb" }
                            }
                        }
                    }]
                }
            },
            {
                "type": "page",
                "id": "b",
                "fill": { "type": "solid", "color": "#ffffff" },
                "root": {
                    "type": "layer",
                    "children": [{
                        "inset": { "top": 40.0, "right": 0.0, "bottom": 0.0, "left": 80.0 },
                        "node": {
                            "type": "box",
                            "id": "frame",
                            "width": 120.0,
                            "height": 100.0,
                            "fill": { "type": "solid", "color": "#e2e8f0" },
                            "stroke": {
                                "top": { "weight": 12.0, "color": "#dc2626" },
                                "right": { "weight": 12.0, "color": "#dc2626" },
                                "bottom": { "weight": 12.0, "color": "#dc2626" },
                                "left": { "weight": 12.0, "color": "#dc2626" }
                            },
                            "padding": { "top": 12.0, "right": 12.0, "bottom": 12.0, "left": 12.0 },
                            "child": {
                                "type": "box",
                                "id": "inner",
                                "width": 60.0,
                                "height": 40.0,
                                "fill": { "type": "solid", "color": "#2563eb" }
                            }
                        }
                    }]
                }
            }
        ]
    });
    let split_compiled = compile(&split_doc_json.to_string(), &fonts, &images).unwrap();
    let mut split_sess = split_compiled
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.0 },
        })
        .unwrap();
    // Shift `"inner"` up by -18pt on both endpoints so it overlaps `"frame"`'s 12pt top stroke!
    let overlap_state = FrameState {
        overrides: vec![TargetOverride {
            transform: Some(Transform2D {
                translate_y: -18.0,
                ..Default::default()
            }),
            ..ov(FrameTarget::Node {
                id: "inner".to_owned(),
            })
        }],
        ..Default::default()
    };
    let split_mid = split_sess
        .render_transition(
            &p1(),
            &p2(),
            &morph_spec(0.5, Some(overlap_state.clone()), Some(overlap_state)),
        )
        .unwrap();
    assert_all_opaque(&split_mid);
    // At p=0.5, `"frame"` is at x=50..170, y=30..130; its 12pt top stroke is y=30..42.
    // With 12pt stroke + 12pt padding, `"inner"` rests at y=54..94 -> shifted -18pt => y=36..76
    // (overlapping top stroke y=36..42 AND interior y=42..76).
    // On the stroke overlap (100, 38): stroke red `#dc2626` MUST paint in front of blue `"inner"`!
    assert_eq!(
        px(&split_mid, 100, 38),
        [220, 38, 38, 255],
        "split Box stroke must paint IN FRONT of matched child overlapping stroke edge"
    );
    // Inside interior (100, 56): blue `"inner"` MUST paint in front of `"frame"` fill!
    assert_eq!(
        px(&split_mid, 100, 56),
        [37, 99, 235, 255],
        "matched child must paint IN FRONT of split Box fill"
    );

    // (c) Reparented matched child inside 0.5-opacity matched Box on Page A, outside at 1.0 on Page B.
    let reparent_doc_json = json!({
        "defaultPageSize": { "width": 300.0, "height": 160.0 },
        "themes": base_themes(),
        "defaultTheme": "light",
        "pages": [
            {
                "type": "page",
                "id": "a",
                "fill": { "type": "solid", "color": "#ffffff" },
                "root": {
                    "type": "layer",
                    "children": [{
                        "inset": { "top": 20.0, "right": 0.0, "bottom": 0.0, "left": 20.0 },
                        "node": {
                            "type": "box",
                            "id": "parent",
                            "width": 100.0,
                            "height": 100.0,
                            "opacity": 0.5,
                            "fill": { "type": "solid", "color": "#0000ff" },
                            "padding": { "top": 20.0, "right": 20.0, "bottom": 20.0, "left": 20.0 },
                            "child": {
                                "type": "box",
                                "id": "child",
                                "width": 60.0,
                                "height": 60.0,
                                "fill": { "type": "solid", "color": "#ff0000" }
                            }
                        }
                    }]
                }
            },
            {
                "type": "page",
                "id": "b",
                "fill": { "type": "solid", "color": "#ffffff" },
                "root": {
                    "type": "layer",
                    "children": [
                        {
                            "inset": { "top": 20.0, "right": 0.0, "bottom": 0.0, "left": 20.0 },
                            "node": {
                                "type": "box",
                                "id": "parent",
                                "width": 100.0,
                                "height": 100.0,
                                "opacity": 0.5,
                                "fill": { "type": "solid", "color": "#0000ff" }
                            }
                        },
                        {
                            "inset": { "top": 40.0, "right": 0.0, "bottom": 0.0, "left": 220.0 },
                            "node": {
                                "type": "box",
                                "id": "child",
                                "width": 60.0,
                                "height": 60.0,
                                "fill": { "type": "solid", "color": "#ff0000" }
                            }
                        }
                    ]
                }
            }
        ]
    });
    let reparent_compiled = compile(&reparent_doc_json.to_string(), &fonts, &images).unwrap();
    let mut reparent_sess = reparent_compiled
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.0 },
        })
        .unwrap();
    let rep_mid = reparent_sess
        .render_transition(&p1(), &p2(), &morph_spec(0.5, None, None))
        .unwrap();
    assert_all_opaque(&rep_mid);
    // Inside `"parent"` at (70, 70): NO ghost copy of red `"child"`! Pure 0.5-opacity blue over white -> [128, 128, 255, 255].
    let parent_center = px(&rep_mid, 70, 70);
    assert!(
        parent_center[0] == parent_center[1]
            && parent_center[2] == 255
            && parent_center[0] >= 126
            && parent_center[0] <= 129,
        "reparented child must leave zero ghost copy inside parent, got {parent_center:?}"
    );
    // `"child"` moved from x=40..100 to x=220..280 -> midpoint x=130..190, y=40..100 (outside parent!).
    // Effective opacity = lerp(0.5, 1.0, 0.5) = 0.75 -> #ff0000 at 0.75 over #ffffff = [255, 63..=65, 63..=65, 255].
    // (Double-applied parent opacity 0.25 would produce lerp(0.25, 1.0, 0.5) = 0.625 -> G, B ≈ 96.)
    let child_mid = px(&rep_mid, 160, 70);
    assert!(
        child_mid[0] == 255
            && (62..=66).contains(&child_mid[1])
            && (62..=66).contains(&child_mid[2]),
        "reparented child must have exact 0.75 linear effective opacity (no double parent opacity), got {child_mid:?}"
    );
}

#[cfg(feature = "raster")]
#[test]
fn morph_scenario_7_visibility_gating_and_topology_cache_isolation() {
    let fonts = default_latin_fonts();
    let images = ImageAssets::new();
    let doc_json = json!({
        "defaultPageSize": { "width": 360.0, "height": 220.0 },
        "themes": base_themes(),
        "defaultTheme": "light",
        "pages": [
            {
                "type": "page",
                "id": "a",
                "fill": { "type": "solid", "color": "#ffffff" },
                "root": {
                    "type": "layer",
                    "children": [
                        {
                            "inset": { "top": 10.0, "right": 0.0, "bottom": 0.0, "left": 10.0 },
                            "node": {
                                "type": "box",
                                "id": "anchor-mover",
                                "width": 40.0,
                                "height": 40.0,
                                "fill": { "type": "solid", "color": "#111827" }
                            }
                        },
                        {
                            "inset": { "top": 10.0, "right": 0.0, "bottom": 0.0, "left": 80.0 },
                            "node": {
                                "type": "box",
                                "id": "hide-op",
                                "width": 40.0,
                                "height": 40.0,
                                "fill": { "type": "solid", "color": "#dc2626" }
                            }
                        },
                        {
                            "inset": { "top": 60.0, "right": 0.0, "bottom": 0.0, "left": 150.0 },
                            "node": {
                                "type": "box",
                                "id": "hide-anc-wrap",
                                "width": 40.0,
                                "height": 30.0,
                                "child": {
                                    "type": "box",
                                    "id": "hide-anc-child",
                                    "width": 40.0,
                                    "height": 30.0,
                                    "fill": { "type": "solid", "color": "#0891b2" }
                                }
                            }
                        },
                        {
                            "inset": { "top": 10.0, "right": 0.0, "bottom": 0.0, "left": 150.0 },
                            "node": {
                                "type": "box",
                                "id": "hide-scale",
                                "width": 40.0,
                                "height": 40.0,
                                "fill": { "type": "solid", "color": "#2563eb" }
                            }
                        },
                        {
                            "inset": { "top": 80.0, "right": 0.0, "bottom": 0.0, "left": 20.0 },
                            "node": {
                                "type": "box",
                                "width": 100.0,
                                "height": 10.0,
                                "child": {
                                    "type": "rule",
                                    "id": "hide-rule",
                                    "direction": "horizontal",
                                    "weight": 6.0,
                                    "color": "#16a34a"
                                }
                            }
                        },
                        {
                            "inset": { "top": 120.0, "right": 0.0, "bottom": 0.0, "left": 20.0 },
                            "node": {
                                "type": "box",
                                "id": "zero-w",
                                "width": 50.0,
                                "height": 30.0,
                                "fill": { "type": "solid", "color": "#9333ea" }
                            }
                        },
                        {
                            "inset": { "top": 160.0, "right": 0.0, "bottom": 0.0, "left": 20.0 },
                            "node": {
                                "type": "box",
                                "id": "enter-zero-h",
                                "width": 36.0,
                                "height": 0.0,
                                "fill": { "type": "solid", "color": "#ea580c" }
                            }
                        }
                    ]
                }
            },
            {
                "type": "page",
                "id": "b",
                "fill": { "type": "solid", "color": "#ffffff" },
                "root": {
                    "type": "layer",
                    "children": [
                        {
                            "inset": { "top": 10.0, "right": 0.0, "bottom": 0.0, "left": 300.0 },
                            "node": {
                                "type": "box",
                                "id": "anchor-mover",
                                "width": 40.0,
                                "height": 40.0,
                                "fill": { "type": "solid", "color": "#111827" }
                            }
                        },
                        {
                            "inset": { "top": 160.0, "right": 0.0, "bottom": 0.0, "left": 280.0 },
                            "node": {
                                "type": "box",
                                "id": "hide-op",
                                "width": 40.0,
                                "height": 40.0,
                                "fill": { "type": "solid", "color": "#dc2626" }
                            }
                        },
                        {
                            "inset": { "top": 100.0, "right": 0.0, "bottom": 0.0, "left": 300.0 },
                            "node": {
                                "type": "box",
                                "id": "hide-anc-wrap-b",
                                "width": 40.0,
                                "height": 30.0,
                                "child": {
                                    "type": "box",
                                    "id": "hide-anc-child",
                                    "width": 40.0,
                                    "height": 30.0,
                                    "fill": { "type": "solid", "color": "#0891b2" }
                                }
                            }
                        },
                        {
                            "inset": { "top": 160.0, "right": 0.0, "bottom": 0.0, "left": 110.0 },
                            "node": {
                                "type": "box",
                                "id": "hide-scale",
                                "width": 40.0,
                                "height": 40.0,
                                "fill": { "type": "solid", "color": "#2563eb" }
                            }
                        },
                        {
                            "inset": { "top": 80.0, "right": 0.0, "bottom": 0.0, "left": 220.0 },
                            "node": {
                                "type": "box",
                                "width": 100.0,
                                "height": 10.0,
                                "child": {
                                    "type": "rule",
                                    "id": "hide-rule",
                                    "direction": "horizontal",
                                    "weight": 6.0,
                                    "color": "#16a34a"
                                }
                            }
                        },
                        {
                            "inset": { "top": 120.0, "right": 0.0, "bottom": 0.0, "left": 220.0 },
                            "node": {
                                "type": "box",
                                "id": "zero-w",
                                "width": 0.0,
                                "height": 30.0,
                                "fill": { "type": "solid", "color": "#9333ea" }
                            }
                        },
                        {
                            "inset": { "top": 160.0, "right": 0.0, "bottom": 0.0, "left": 140.0 },
                            "node": {
                                "type": "box",
                                "id": "enter-zero-h",
                                "width": 36.0,
                                "height": 20.0,
                                "fill": { "type": "solid", "color": "#ea580c" }
                            }
                        }
                    ]
                }
            }
        ]
    });
    let compiled = compile(&doc_json.to_string(), &fonts, &images).unwrap();
    assert!(!compiled.has_errors(), "{:?}", compiled.diagnostics());
    let mut session = compiled
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.0 },
        })
        .unwrap();

    // Hide `hide-op` (opacity=0), `hide-scale` (scale_x=0), and `hide-rule` (stroke_reveal=0) on Page B.
    let to_hidden = FrameState {
        overrides: vec![
            TargetOverride {
                opacity: Some(0.0),
                ..ov(FrameTarget::Node {
                    id: "hide-op".to_owned(),
                })
            },
            TargetOverride {
                opacity: Some(0.0),
                ..ov(FrameTarget::Node {
                    id: "hide-anc-wrap-b".to_owned(),
                })
            },
            TargetOverride {
                transform: Some(Transform2D {
                    scale_x: 0.0,
                    ..Default::default()
                }),
                ..ov(FrameTarget::Node {
                    id: "hide-scale".to_owned(),
                })
            },
            TargetOverride {
                stroke_reveal: Some(stroke_rev(0.0)),
                ..ov(FrameTarget::Node {
                    id: "hide-rule".to_owned(),
                })
            },
        ],
        ..Default::default()
    };

    // At p = 0.2: exiting hidden-on-B nodes are still visible in place on Page A; entering `enter-zero-h` is NOT yet visible on Page B.
    let f20 = session
        .render_transition(
            &p1(),
            &p2(),
            &morph_spec(0.2, None, Some(to_hidden.clone())),
        )
        .unwrap();
    assert_ne!(
        px(&f20, 100, 30),
        [255, 255, 255, 255],
        "hide-op exits in place on A at p=0.2"
    );
    assert_ne!(
        px(&f20, 170, 75),
        [255, 255, 255, 255],
        "ancestor-opacity-hidden child exits in place on A at p=0.2"
    );
    assert_ne!(
        px(&f20, 170, 30),
        [255, 255, 255, 255],
        "hide-scale exits in place on A at p=0.2"
    );
    assert_ne!(
        px(&f20, 70, 85),
        [255, 255, 255, 255],
        "hide-rule exits in place on A at p=0.2"
    );
    assert_ne!(
        px(&f20, 45, 135),
        [255, 255, 255, 255],
        "zero-w exits in place on A at p=0.2"
    );
    assert_eq!(
        px(&f20, 158, 170),
        [255, 255, 255, 255],
        "enter-zero-h enters only after p=0.35"
    );

    // At p = 0.35: entering `enter-zero-h` still has alpha_b == 0.0!
    let f35 = session
        .render_transition(
            &p1(),
            &p2(),
            &morph_spec(0.35, None, Some(to_hidden.clone())),
        )
        .unwrap();
    assert_eq!(
        px(&f35, 158, 170),
        [255, 255, 255, 255],
        "enter-zero-h absent at p=0.35"
    );

    // At p = 0.65: all exiting hidden-on-B nodes have completely vanished (`alpha_a == 0.0`), while
    // `enter-zero-h` is now fading in at its Page B position!
    let f65 = session
        .render_transition(&p1(), &p2(), &morph_spec(0.65, None, Some(to_hidden)))
        .unwrap();
    assert_eq!(
        px(&f65, 100, 30),
        [255, 255, 255, 255],
        "hide-op vanished by p=0.65"
    );
    assert_eq!(
        px(&f65, 170, 75),
        [255, 255, 255, 255],
        "ancestor-opacity-hidden child vanished by p=0.65"
    );
    assert_eq!(
        px(&f65, 170, 30),
        [255, 255, 255, 255],
        "hide-scale vanished by p=0.65"
    );
    assert_eq!(
        px(&f65, 70, 85),
        [255, 255, 255, 255],
        "hide-rule vanished by p=0.65"
    );
    assert_eq!(
        px(&f65, 45, 135),
        [255, 255, 255, 255],
        "zero-w vanished by p=0.65"
    );
    assert_ne!(
        px(&f65, 158, 170),
        [255, 255, 255, 255],
        "enter-zero-h appears in place on B by p=0.65"
    );

    // Topology cache stays at 1 entry across repeated renders with different FrameStates.
    assert_eq!(session.morph_topology_cache_len(), 1);

    // Subsequent render with NO hiding overrides morphs both `hide-op` (midpoint x=180..220, y=85..125)
    // and `hide-scale` (midpoint x=130..170, y=85..125) cleanly with zero stale state!
    let f50_visible = session
        .render_transition(&p1(), &p2(), &morph_spec(0.5, None, None))
        .unwrap();
    assert_eq!(session.morph_topology_cache_len(), 1);
    assert_eq!(
        px(&f50_visible, 200, 105),
        [220, 38, 38, 255],
        "previously opacity-hidden pair must morph cleanly once visible with zero stale state"
    );
    assert_eq!(
        px(&f50_visible, 150, 105),
        [37, 99, 235, 255],
        "previously scale-hidden pair must morph cleanly once visible with zero stale state"
    );
}

#[cfg(feature = "raster")]
#[test]
fn morph_scenario_8_non_unit_endpoint_transform_and_partial_reveal_convergence() {
    let fonts = default_latin_fonts();
    let images = ImageAssets::new();
    let doc_json = json!({
        "defaultPageSize": { "width": 360.0, "height": 260.0 },
        "themes": base_themes(),
        "defaultTheme": "light",
        "pages": [
            {
                "type": "page",
                "id": "a",
                "fill": { "type": "solid", "color": "#ffffff" },
                "root": {
                    "type": "layer",
                    "children": [
                        {
                            "inset": { "top": 20.0, "right": 0.0, "bottom": 0.0, "left": 20.0 },
                            "node": {
                                "type": "box",
                                "id": "scaled",
                                "width": 100.0,
                                "height": 100.0,
                                "fill": { "type": "solid", "color": "#2563eb" }
                            }
                        },
                        {
                            "inset": { "top": 230.0, "right": 0.0, "bottom": 0.0, "left": 20.0 },
                            "node": {
                                "type": "box",
                                "width": 200.0,
                                "height": 10.0,
                                "child": {
                                    "type": "rule",
                                    "id": "bar",
                                    "direction": "horizontal",
                                    "weight": 6.0,
                                    "color": "#dc2626"
                                }
                            }
                        }
                    ]
                }
            },
            {
                "type": "page",
                "id": "b",
                "fill": { "type": "solid", "color": "#ffffff" },
                "root": {
                    "type": "layer",
                    "children": [
                        {
                            "inset": { "top": 120.0, "right": 0.0, "bottom": 0.0, "left": 220.0 },
                            "node": {
                                "type": "box",
                                "id": "scaled",
                                "width": 100.0,
                                "height": 100.0,
                                "fill": { "type": "solid", "color": "#2563eb" }
                            }
                        },
                        {
                            "inset": { "top": 230.0, "right": 0.0, "bottom": 0.0, "left": 20.0 },
                            "node": {
                                "type": "box",
                                "width": 200.0,
                                "height": 10.0,
                                "child": {
                                    "type": "rule",
                                    "id": "bar",
                                    "direction": "horizontal",
                                    "weight": 6.0,
                                    "color": "#dc2626"
                                }
                            }
                        }
                    ]
                }
            }
        ]
    });
    let compiled = compile(&doc_json.to_string(), &fonts, &images).unwrap();
    let mut session = compiled
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.0 },
        })
        .unwrap();

    // Resting box A: [20, 20, 120, 120] (center 70, 70).
    // With scale 0.5 + translate (20, 10) around Center -> effective_rect_a = [65, 55, 115, 105] (50x50).
    // Effective_rect_b = [220, 120, 320, 220] (100x100).
    // Exact p=0.5 midpoint: [142.5, 87.5, 217.5, 162.5] (75x75).
    let from_state = FrameState {
        overrides: vec![
            TargetOverride {
                transform: Some(Transform2D {
                    translate_x: 20.0,
                    translate_y: 10.0,
                    scale_x: 0.5,
                    scale_y: 0.5,
                    anchor: TransformAnchor::Center {},
                }),
                ..ov(FrameTarget::Node {
                    id: "scaled".to_owned(),
                })
            },
            TargetOverride {
                stroke_reveal: Some(stroke_rev(0.5)),
                ..ov(FrameTarget::Node {
                    id: "bar".to_owned(),
                })
            },
        ],
        ..Default::default()
    };

    let f0 = session
        .render_transition(
            &p1(),
            &p2(),
            &morph_spec(0.0, Some(from_state.clone()), None),
        )
        .unwrap();
    let f01 = session
        .render_transition(
            &p1(),
            &p2(),
            &morph_spec(0.01, Some(from_state.clone()), None),
        )
        .unwrap();
    let f50 = session
        .render_transition(
            &p1(),
            &p2(),
            &morph_spec(0.5, Some(from_state.clone()), None),
        )
        .unwrap();
    let f99 = session
        .render_transition(
            &p1(),
            &p2(),
            &morph_spec(0.99, Some(from_state.clone()), None),
        )
        .unwrap();
    let f100 = session
        .render_transition(&p1(), &p2(), &morph_spec(1.0, Some(from_state), None))
        .unwrap();

    // At p=0.01, resting top-left (30, 30) stays white (actor starts from transformed [65,55,115,105], not resting [20,20,120,120]!).
    assert_eq!(px(&f0, 30, 30), [255, 255, 255, 255]);
    assert_eq!(px(&f01, 30, 30), [255, 255, 255, 255]);
    assert_eq!(px(&f01, 90, 80), [37, 99, 235, 255]);

    // At p=0.5, exact midpoint rect is [142.5, 87.5, 217.5, 162.5].
    assert_eq!(px(&f50, 180, 125), [37, 99, 235, 255]);
    assert_eq!(px(&f50, 145, 90), [37, 99, 235, 255]);
    assert_eq!(px(&f50, 215, 160), [37, 99, 235, 255]);
    assert_eq!(px(&f50, 138, 125), [255, 255, 255, 255]);
    assert_eq!(px(&f50, 222, 125), [255, 255, 255, 255]);

    // At p=0.99, actor converges smoothly to effective_rect_b [220, 120, 320, 220].
    assert_eq!(px(&f99, 270, 170), [37, 99, 235, 255]);
    assert_eq!(px(&f100, 270, 170), [37, 99, 235, 255]);

    // Rule right half (x=180, y=235) converges smoothly from white at p=0.0 -> faint at 0.01 -> mid at 0.5 -> near-full at 0.99 -> full red at 1.0.
    let g0 = px(&f0, 180, 235)[1];
    let g01 = px(&f01, 180, 235)[1];
    let g50 = px(&f50, 180, 235)[1];
    let g99 = px(&f99, 180, 235)[1];
    let g100 = px(&f100, 180, 235)[1];
    assert_eq!(g0, 255);
    assert!(g0 > g01 && g01 > g50 && g50 > g99 && g99 > g100);
    assert_eq!(g100, 38);
}

#[cfg(feature = "raster")]
#[test]
fn morph_scenario_9_camera_mediabox_spotlight_and_light_dark_emphasis_auto() {
    let fonts = default_latin_fonts();
    let images = ImageAssets::new();

    // (a) Portrait 360x640 page inside 640x360 16:9 Canvas with zoomed from_state.camera + SpotlightSpec,
    //     plus:
    //     - `edge-clip` shifted across the portrait left MediaBox edge (`x = [-30, 30]`) to verify
    //       exact `mediabox_clip_rect(p)` clipping at every `p`, and
    //     - `dim-target` inside the portrait page outside the spotlight cutout to verify `SpotlightSpec`
    //       dimming toward `#e2e8f0` at `p = 0.2` (while `card` stays undimmed) and full restoration by `p = 0.8`.
    let portrait_json = json!({
        "defaultPageSize": { "width": 360.0, "height": 640.0 },
        "themes": base_themes(),
        "defaultTheme": "light",
        "pages": [
            {
                "type": "page",
                "id": "p1",
                "fill": { "type": "solid", "color": "#e2e8f0" },
                "root": {
                    "type": "layer",
                    "children": [
                        {
                            "inset": { "top": 85.0, "right": 0.0, "bottom": 0.0, "left": 0.0 },
                            "node": {
                                "type": "box",
                                "id": "edge-clip",
                                "width": 60.0,
                                "height": 30.0,
                                "fill": { "type": "solid", "color": "#16a34a" }
                            }
                        },
                        {
                            "inset": { "top": 85.0, "right": 0.0, "bottom": 0.0, "left": 220.0 },
                            "node": {
                                "type": "box",
                                "id": "dim-target",
                                "width": 80.0,
                                "height": 30.0,
                                "fill": { "type": "solid", "color": "#111827" }
                            }
                        },
                        {
                            "inset": { "top": 120.0, "right": 0.0, "bottom": 0.0, "left": 40.0 },
                            "node": {
                                "type": "box",
                                "id": "card",
                                "width": 280.0,
                                "height": 180.0,
                                "fill": { "type": "solid", "color": "#1d4ed8" }
                            }
                        }
                    ]
                }
            },
            {
                "type": "page",
                "id": "p2",
                "fill": { "type": "solid", "color": "#e2e8f0" },
                "root": {
                    "type": "layer",
                    "children": [
                        {
                            "inset": { "top": 85.0, "right": 0.0, "bottom": 0.0, "left": 0.0 },
                            "node": {
                                "type": "box",
                                "id": "edge-clip",
                                "width": 60.0,
                                "height": 30.0,
                                "fill": { "type": "solid", "color": "#16a34a" }
                            }
                        },
                        {
                            "inset": { "top": 85.0, "right": 0.0, "bottom": 0.0, "left": 220.0 },
                            "node": {
                                "type": "box",
                                "id": "dim-target",
                                "width": 80.0,
                                "height": 30.0,
                                "fill": { "type": "solid", "color": "#111827" }
                            }
                        },
                        {
                            "inset": { "top": 320.0, "right": 0.0, "bottom": 0.0, "left": 40.0 },
                            "node": {
                                "type": "box",
                                "id": "card",
                                "width": 280.0,
                                "height": 180.0,
                                "fill": { "type": "solid", "color": "#dc2626" }
                            }
                        }
                    ]
                }
            }
        ]
    });
    let portrait_compiled = compile(&portrait_json.to_string(), &fonts, &images).unwrap();
    assert!(
        !portrait_compiled.has_errors(),
        "{:?}",
        portrait_compiled.diagnostics()
    );
    let mut portrait_sess = portrait_compiled
        .raster_session(&RasterOptions {
            size: RasterSize::Canvas {
                width: 640,
                height: 360,
            },
        })
        .unwrap();

    // Shift `edge-clip` across `x = 0` (`x = [-30, +30], y = [85, 115]`) on both endpoints.
    let shift_edge_clip = TargetOverride {
        transform: Some(Transform2D {
            translate_x: -30.0,
            ..Default::default()
        }),
        ..ov(FrameTarget::Node {
            id: "edge-clip".to_owned(),
        })
    };

    // Framing `180x320` centered at `(180, 240)` gives exact `zoom_a = 2.0`, `view_y_a = 80.0` ->
    // resting `zoom_b = 1.0`, `view_y_b = 0.0`.
    let from_cam_spot = FrameState {
        overrides: vec![shift_edge_clip.clone()],
        camera: Some(CameraSpec {
            rect: CameraRect {
                x: 90.0,
                y: 80.0,
                width: 180.0,
                height: 320.0,
            },
        }),
        spotlight: Some(SpotlightSpec {
            cutouts: vec![SpotlightCutout {
                region: EmphasisBoxRegion::Target {
                    target: FrameTarget::Node {
                        id: "card".to_owned(),
                    },
                },
                padding: 4.0,
                radius: 4.0,
                weight: 1.0,
            }],
            dim_opacity: 0.2,
            opacity: 1.0,
        }),
        ..Default::default()
    };
    let to_shifted_edge = FrameState {
        overrides: vec![shift_edge_clip],
        ..Default::default()
    };

    // Closed-form optical-dolly projection for `(zoom_a = 2.0, view_y_a = 80.0) -> (zoom_b = 1.0, view_y_b = 0.0)`
    // centered on `x = 180pt` inside `640x360` Canvas (`rest_scale = 0.5625`).
    let dolly_project = |p: f64, page_x: f64, page_y: f64| -> (f64, f64) {
        let zoom = 2.0_f64.powf(1.0 - p);
        let eff_scale = 0.5625_f64 * zoom;
        let alpha = 2.0_f64.powf(p) - 1.0;
        let view_y = 80.0_f64 * (1.0 - alpha);
        let px_x = 320.0_f64 + (page_x - 180.0_f64) * eff_scale;
        let px_y = (page_y - view_y) * eff_scale;
        (px_x, px_y)
    };

    let f20_p = portrait_sess
        .render_transition(
            &p1(),
            &p2(),
            &morph_spec(
                0.2,
                Some(from_cam_spot.clone()),
                Some(to_shifted_edge.clone()),
            ),
        )
        .unwrap();
    let f50_p = portrait_sess
        .render_transition(
            &p1(),
            &p2(),
            &morph_spec(
                0.5,
                Some(from_cam_spot.clone()),
                Some(to_shifted_edge.clone()),
            ),
        )
        .unwrap();
    let f80_p = portrait_sess
        .render_transition(
            &p1(),
            &p2(),
            &morph_spec(0.8, Some(from_cam_spot), Some(to_shifted_edge)),
        )
        .unwrap();

    let matte_bg = [226, 232, 240, 255]; // `#e2e8f0`
    for (p, frame) in [(0.2_f64, &f20_p), (0.5, &f50_p), (0.8, &f80_p)] {
        assert_all_opaque(frame);
        // Outer resting matte columns remain exact `#e2e8f0` with zero spill.
        assert_eq!(px(frame, 5, 180), matte_bg, "left matte spill at p={p}");
        assert_eq!(px(frame, 635, 180), matte_bg, "right matte spill at p={p}");

        // 2. MediaBox clipping on `edge-clip` (`x = [-30, +30], y = [85, 115]`):
        //    Just outside `x = 0` (`page_x = -12pt`, still well inside shifted box) MUST clip to
        //    exact `#e2e8f0`; just inside (`page_x = +12pt`) MUST show green `edge-clip`!
        let (out_x, edge_y) = dolly_project(p, -12.0, 100.0);
        let (in_x, _) = dolly_project(p, 12.0, 100.0);
        assert_eq!(
            px(frame, out_x.round() as u32, edge_y.round() as u32),
            matte_bg,
            "shifted box outside portrait MediaBox x=0 must be clipped to #e2e8f0 at p={p}"
        );
        let inside_edge = px(frame, in_x.round() as u32, edge_y.round() as u32);
        assert!(
            inside_edge[1] > inside_edge[0] + 40 && inside_edge != matte_bg,
            "shifted box inside portrait MediaBox x=0 must remain visible green at p={p}, got {inside_edge:?}"
        );
    }

    // 1. Zoomed mid-dolly geometry of `card` at `p = 0.5`:
    //    `zoom(0.5) = sqrt(2)` -> card midpoint `[40..320, 220..400]` projects to:
    //    `x = [208.63..431.37]`, `y = [137.73..280.92]`.
    //    Compare against resting (`x = [241.25..398.75], y = [123.75..225.00]`) and linear zoom
    //    1.5 (`x = [201.88..438.13], y = [151.88..303.75]`).
    //    Note: at `p = 0.5`, outgoing spotlight (`alpha_a = 0.2308`) still dims pixels outside
    //    p1's cutout (`y_page in [116..304]` -> `px_y <= 204.5`).
    let card_mid_color = [125, 58, 127, 255]; // exact 50/50 fixed-point blend of #1d4ed8 & #dc2626
    // Just inside optical-dolly left/right/top edges (inside p1 spotlight cutout at px_y=175 / 144):
    assert_eq!(
        px(&f50_p, 214, 175),
        card_mid_color,
        "p=0.5 left edge must expand past resting x=241.25 to optical dolly x=208.63"
    );
    assert_eq!(
        px(&f50_p, 426, 175),
        card_mid_color,
        "p=0.5 right edge must expand past resting x=398.75 to optical dolly x=431.37"
    );
    assert_eq!(
        px(&f50_p, 320, 144),
        card_mid_color,
        "p=0.5 top edge must sit above linear-zoom y=151.88 at optical dolly y=137.73"
    );
    // Just inside optical-dolly bottom edge (`y=275 < 280.92`, outside resting `y=225.00`;
    // dimmed by outgoing spotlight `0.8 * 0.2308` toward `#e2e8f0` -> ~[144, 91, 149]):
    let bottom_inside = px(&f50_p, 320, 275);
    assert!(
        (140..=148).contains(&bottom_inside[0])
            && (87..=95).contains(&bottom_inside[1])
            && (145..=153).contains(&bottom_inside[2]),
        "p=0.5 bottom edge must extend past resting y=225.00 to optical dolly y=280.92, got {bottom_inside:?}"
    );
    // Just outside optical-dolly left/right/bottom edges (would be INSIDE under linear zoom 1.5!):
    assert_eq!(
        px(&f50_p, 204, 175),
        matte_bg,
        "p=0.5 x=204 must sit outside optical-dolly card (ruling out linear zoom x=201.88)"
    );
    assert_eq!(
        px(&f50_p, 436, 175),
        matte_bg,
        "p=0.5 x=436 must sit outside optical-dolly card (ruling out linear zoom x=438.13)"
    );
    assert_eq!(
        px(&f50_p, 320, 286),
        matte_bg,
        "p=0.5 y=286 must sit outside optical-dolly card (ruling out linear zoom y=303.75)"
    );

    // 3. Spotlight dimming at p = 0.2 vs undimmed restoration at p = 0.8:
    //    `dim-target` (`#111827` = [17, 24, 39], centered at page (260, 100)) sits outside cutout ->
    //    visibly dimmed toward `#e2e8f0` at p=0.2 (~[133, 139, 150]), while `card` inside p1's
    //    spotlight cutout (page (180, 230)) stays exact undimmed blend `[67, 70, 180, 255]`.
    let (dim20_x, dim20_y) = dolly_project(0.2, 260.0, 100.0);
    let dim20_px = px(&f20_p, dim20_x.round() as u32, dim20_y.round() as u32);
    assert!(
        dim20_px[0] > 100 && dim20_px[0] < 170 && dim20_px[2] > 115 && dim20_px[2] < 185,
        "un-cutout dim-target must be visibly dimmed toward #e2e8f0 at p=0.2, got {dim20_px:?}"
    );
    let (card20_x, card20_y) = dolly_project(0.2, 180.0, 230.0);
    assert_eq!(
        px(&f20_p, card20_x.round() as u32, card20_y.round() as u32),
        [67, 70, 180, 255],
        "card inside spotlight cutout must stay completely undimmed at p=0.2"
    );
    // By p = 0.8 (`alpha_a == 0`), outgoing spotlight has vanished -> `dim-target` is exact `#111827`.
    let (dim80_x, dim80_y) = dolly_project(0.8, 260.0, 100.0);
    assert_eq!(
        px(&f80_p, dim80_x.round() as u32, dim80_y.round() as u32),
        [17, 24, 39, 255],
        "dim-target must be completely undimmed #111827 by p=0.8"
    );

    // (b) Light `#f8fafc` Page A -> dark `#0f172a` Page B with `EmphasisBox { Wash, Auto }` on both endpoints.
    let theme_json = json!({
        "defaultPageSize": { "width": 320.0, "height": 180.0 },
        "themes": base_themes(),
        "defaultTheme": "light",
        "pages": [
            {
                "type": "page",
                "id": "light",
                "fill": { "type": "solid", "color": "#f8fafc" },
                "root": {
                    "type": "layer",
                    "children": [{
                        "inset": { "top": 10.0, "right": 0.0, "bottom": 0.0, "left": 10.0 },
                        "node": {
                            "type": "box",
                            "id": "dot",
                            "width": 20.0,
                            "height": 20.0,
                            "fill": { "type": "solid", "color": "#16a34a" }
                        }
                    }]
                }
            },
            {
                "type": "page",
                "id": "dark",
                "fill": { "type": "solid", "color": "#0f172a" },
                "root": {
                    "type": "layer",
                    "children": [{
                        "inset": { "top": 10.0, "right": 0.0, "bottom": 0.0, "left": 280.0 },
                        "node": {
                            "type": "box",
                            "id": "dot",
                            "width": 20.0,
                            "height": 20.0,
                            "fill": { "type": "solid", "color": "#16a34a" }
                        }
                    }]
                }
            }
        ]
    });
    let theme_compiled = compile(&theme_json.to_string(), &fonts, &images).unwrap();
    let mut theme_sess = theme_compiled
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.0 },
        })
        .unwrap();

    let wash_box = EmphasisBox {
        region: EmphasisBoxRegion::Rect {
            x: 100.0,
            y: 60.0,
            width: 120.0,
            height: 60.0,
        },
        style: EmphasisStyle::Wash,
        stroke_color: None,
        stroke_width: 0.0,
        fill_color: Some("#808080cc".to_owned()),
        fill_blend: EmphasisFillBlend::Auto,
        padding: 0.0,
        radius: 0.0,
        progress: 1.0,
        opacity: 1.0,
    };
    let emph_state = FrameState {
        emphasis_boxes: vec![wash_box],
        ..Default::default()
    };

    // At p=0.2 (`alpha_a > 0, alpha_b == 0`): outgoing Auto resolves against `#f8fafc` -> Multiply (darkens!).
    let f20 = theme_sess
        .render_transition(
            &p1(),
            &p2(),
            &morph_spec(0.2, Some(emph_state.clone()), Some(emph_state.clone())),
        )
        .unwrap();
    let bg20 = px(&f20, 10, 160);
    let wash20 = px(&f20, 160, 90);
    assert!(
        wash20[0] < bg20[0] && wash20[1] < bg20[1] && wash20[2] < bg20[2],
        "outgoing Auto wash on light Page A must Multiply (darken): wash={wash20:?}, bg={bg20:?}"
    );

    // At p=0.8 (`alpha_a == 0, alpha_b > 0`): incoming Auto resolves against `#0f172a` -> Screen (brightens!).
    let f80 = theme_sess
        .render_transition(
            &p1(),
            &p2(),
            &morph_spec(0.8, Some(emph_state.clone()), Some(emph_state.clone())),
        )
        .unwrap();
    let bg80 = px(&f80, 10, 160);
    let wash80 = px(&f80, 160, 90);
    assert!(
        wash80[0] > bg80[0] && wash80[1] > bg80[1] && wash80[2] > bg80[2],
        "incoming Auto wash on dark Page B must Screen (brighten): wash={wash80:?}, bg={bg80:?}"
    );

    let f50 = theme_sess
        .render_transition(
            &p1(),
            &p2(),
            &morph_spec(0.5, Some(emph_state.clone()), Some(emph_state)),
        )
        .unwrap();
    assert_all_opaque(&f50);
}

#[cfg(feature = "raster")]
#[test]
fn morph_scenario_10_differing_size_canvas_and_gradient_page_fill_crossfade() {
    let fonts = default_latin_fonts();
    let images = ImageAssets::new();

    // (a) 360x640 portrait Page A -> 640x360 landscape Page B under Canvas 640x360.
    let diff_json = json!({
        "defaultPageSize": { "width": 640.0, "height": 360.0 },
        "themes": base_themes(),
        "defaultTheme": "light",
        "pages": [
            {
                "type": "page",
                "id": "portrait",
                "size": { "width": 360.0, "height": 640.0 },
                "fill": { "type": "solid", "color": "#f8fafc" },
                "root": {
                    "type": "layer",
                    "children": [{
                        "inset": { "top": 200.0, "right": 0.0, "bottom": 0.0, "left": 20.0 },
                        "node": {
                            "type": "box",
                            "id": "card",
                            "width": 320.0,
                            "height": 200.0,
                            "fill": { "type": "solid", "color": "#dc2626" }
                        }
                    }]
                }
            },
            {
                "type": "page",
                "id": "landscape",
                "size": { "width": 640.0, "height": 360.0 },
                "fill": { "type": "solid", "color": "#f8fafc" },
                "root": {
                    "type": "layer",
                    "children": [{
                        "inset": { "top": 80.0, "right": 0.0, "bottom": 0.0, "left": 20.0 },
                        "node": {
                            "type": "box",
                            "id": "card",
                            "width": 600.0,
                            "height": 200.0,
                            "fill": { "type": "solid", "color": "#2563eb" }
                        }
                    }]
                }
            }
        ]
    });
    let diff_compiled = compile(&diff_json.to_string(), &fonts, &images).unwrap();
    let mut diff_sess = diff_compiled
        .raster_session(&RasterOptions {
            size: RasterSize::Canvas {
                width: 640,
                height: 360,
            },
        })
        .unwrap();

    let exp0 = diff_sess.render_frame(&p1(), None).unwrap();
    let exp1 = diff_sess.render_frame(&p2(), None).unwrap();
    let f0 = diff_sess
        .render_transition(&p1(), &p2(), &morph_spec(0.0, None, None))
        .unwrap();
    let f50 = diff_sess
        .render_transition(&p1(), &p2(), &morph_spec(0.5, None, None))
        .unwrap();
    let f100 = diff_sess
        .render_transition(&p1(), &p2(), &morph_spec(1.0, None, None))
        .unwrap();

    assert_eq!(f0, exp0);
    assert_eq!(f100, exp1);
    assert_all_opaque(&f50);
    // At p=0.5, center (320, 180) is strictly inside interpolated card (red/blue blend).
    let center_px = px(&f50, 320, 180);
    assert!(
        center_px[0] > 100 && center_px[2] > 100 && center_px[1] < 100,
        "differing-size Canvas actor midpoint must cross-fade cleanly at center, got {center_px:?}"
    );
    // Also verify differing-size interpolated MediaBox clip (`[109.375, 0, 421.25, 360]` at p=0.5)
    // actively clips a card shifted left of x=109.375 while painting inside x >= 112.
    let shift_left_from = FrameState {
        overrides: vec![TargetOverride {
            transform: Some(Transform2D {
                translate_x: -240.0,
                ..Default::default()
            }),
            ..ov(FrameTarget::Node {
                id: "card".to_owned(),
            })
        }],
        ..Default::default()
    };
    let clipped_mid = diff_sess
        .render_transition(&p1(), &p2(), &morph_spec(0.5, Some(shift_left_from), None))
        .unwrap();
    assert_all_opaque(&clipped_mid);
    assert_eq!(
        px(&clipped_mid, 100, 180),
        [248, 250, 252, 255],
        "differing-size MediaBox clip must clip actor pixels left of x=109.375"
    );
    let inside_clip_px = px(&clipped_mid, 120, 180);
    assert!(
        inside_clip_px != [248, 250, 252, 255],
        "actor pixels inside interpolated MediaBox clip must remain visible, got {inside_clip_px:?}"
    );

    // (b) Same-size solid-to-linearGradient Page.fill cross-fade.
    let grad_json = json!({
        "defaultPageSize": { "width": 200.0, "height": 100.0 },
        "themes": base_themes(),
        "defaultTheme": "light",
        "pages": [
            {
                "type": "page",
                "id": "solid",
                "fill": { "type": "solid", "color": "#ffffff" },
                "root": {
                    "type": "layer",
                    "children": [{
                        "inset": { "top": 10.0, "right": 0.0, "bottom": 0.0, "left": 80.0 },
                        "node": {
                            "type": "box",
                            "id": "badge",
                            "width": 40.0,
                            "height": 20.0,
                            "fill": { "type": "solid", "color": "#111827" }
                        }
                    }]
                }
            },
            {
                "type": "page",
                "id": "gradient",
                "fill": {
                    "type": "linearGradient",
                    "start": { "x": 0.0, "y": 0.0 },
                    "end": { "x": 1.0, "y": 0.0 },
                    "stops": [
                        { "offset": 0.0, "color": "#ff0000" },
                        { "offset": 1.0, "color": "#0000ff" }
                    ]
                },
                "root": {
                    "type": "layer",
                    "children": [{
                        "inset": { "top": 60.0, "right": 0.0, "bottom": 0.0, "left": 80.0 },
                        "node": {
                            "type": "box",
                            "id": "badge",
                            "width": 40.0,
                            "height": 20.0,
                            "fill": { "type": "solid", "color": "#111827" }
                        }
                    }]
                }
            }
        ]
    });
    let grad_compiled = compile(&grad_json.to_string(), &fonts, &images).unwrap();
    let mut grad_sess = grad_compiled
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.0 },
        })
        .unwrap();

    let g0 = grad_sess
        .render_transition(&p1(), &p2(), &morph_spec(0.0, None, None))
        .unwrap();
    let g50 = grad_sess
        .render_transition(&p1(), &p2(), &morph_spec(0.5, None, None))
        .unwrap();
    let g100 = grad_sess
        .render_transition(&p1(), &p2(), &morph_spec(1.0, None, None))
        .unwrap();
    assert_eq!(g0, grad_sess.render_frame(&p1(), None).unwrap());
    assert_eq!(g100, grad_sess.render_frame(&p2(), None).unwrap());
    assert_all_opaque(&g50);
    // Left edge (0, 50): 50% #ffffff + 50% #ff0000 -> [~255, ~128, ~128, 255].
    let left_bg = px(&g50, 0, 50);
    assert!(
        left_bg[0] >= 253 && (124..=132).contains(&left_bg[1]) && (124..=132).contains(&left_bg[2]),
        "left gradient cross-fade mismatch: {left_bg:?}"
    );
    // Right edge (199, 50): 50% #ffffff + 50% #0000ff -> [~128, ~128, ~255, 255].
    let right_bg = px(&g50, 199, 50);
    assert!(
        right_bg[2] >= 253
            && (124..=132).contains(&right_bg[0])
            && (124..=132).contains(&right_bg[1]),
        "right gradient cross-fade mismatch: {right_bg:?}"
    );
}

#[cfg(feature = "raster")]
#[test]
fn morph_diagram_foreground_connectors_and_matched_label_knockout() {
    let fonts = default_latin_fonts();
    let images = ImageAssets::new();

    // (1) Unmatched `Diagram` whose `child` contains matched `Box` (`hero`), with an unmatched
    //     red `Edge` connector crossing `hero` along `y = 70` and an unmatched green label pill
    //     over `hero` at `(160, 70)` (plus an unmatched `Bus` connector with trunk & branch labels):
    //     both connectors and unmatched labels must paint ONCE in `Foreground` above `hero`
    //     with zero double-painting in `Behind` + `Foreground`.
    let fg_diag_json = json!({
        "defaultPageSize": { "width": 320.0, "height": 220.0 },
        "themes": base_themes(),
        "defaultTheme": "light",
        "pages": [
            {
                "type": "page",
                "id": "diag-a",
                "fill": { "type": "solid", "color": "#ffffff" },
                "root": {
                    "type": "diagram",
                    "id": "diag-a",
                    "child": {
                        "type": "layer",
                        "children": [
                            {
                                "inset": { "top": 45.0, "right": 0.0, "bottom": 0.0, "left": 10.0 },
                                "node": { "type": "box", "anchor": "a", "width": 40.0, "height": 50.0, "fill": { "type": "solid", "color": "#cbd5e1" } }
                            },
                            {
                                "inset": { "top": 45.0, "right": 0.0, "bottom": 0.0, "left": 270.0 },
                                "node": { "type": "box", "anchor": "b", "width": 40.0, "height": 50.0, "fill": { "type": "solid", "color": "#cbd5e1" } }
                            },
                            {
                                "inset": { "top": 135.0, "right": 0.0, "bottom": 0.0, "left": 10.0 },
                                "node": { "type": "box", "anchor": "hub", "width": 40.0, "height": 30.0, "fill": { "type": "solid", "color": "#cbd5e1" } }
                            },
                            {
                                "inset": { "top": 130.0, "right": 0.0, "bottom": 0.0, "left": 250.0 },
                                "node": { "type": "box", "anchor": "t0", "width": 40.0, "height": 24.0, "fill": { "type": "solid", "color": "#cbd5e1" } }
                            },
                            {
                                "inset": { "top": 175.0, "right": 0.0, "bottom": 0.0, "left": 250.0 },
                                "node": { "type": "box", "anchor": "t1", "width": 40.0, "height": 24.0, "fill": { "type": "solid", "color": "#cbd5e1" } }
                            },
                            {
                                "inset": { "top": 30.0, "right": 0.0, "bottom": 0.0, "left": 90.0 },
                                "node": {
                                    "type": "box",
                                    "id": "hero",
                                    "width": 140.0,
                                    "height": 80.0,
                                    "fill": { "type": "solid", "color": "#2563eb" }
                                }
                            }
                        ]
                    },
                    "connectors": [
                        {
                            "type": "edge",
                            "from": { "anchor": "a", "side": "right" },
                            "to": { "anchor": "b", "side": "left" },
                            "stroke": { "weight": 8.0, "color": "#dc2626", "style": "solid" },
                            "labels": [{
                                "at": 0.5,
                                "node": {
                                    "type": "box",
                                    "width": 44.0,
                                    "height": 26.0,
                                    "fill": { "type": "solid", "color": "#16a34a" }
                                }
                            }]
                        },
                        {
                            "type": "bus",
                            "from": { "anchor": "hub", "side": "right" },
                            "bend": { "type": "offset", "value": 60.0 },
                            "stroke": { "weight": 6.0, "color": "#dc2626", "style": "solid" },
                            "labels": [{
                                "at": 0.5,
                                "node": {
                                    "type": "box",
                                    "width": 24.0,
                                    "height": 14.0,
                                    "fill": { "type": "solid", "color": "#16a34a" }
                                }
                            }],
                            "branches": [
                                {
                                    "to": { "anchor": "t0", "side": "left" },
                                    "labels": [{
                                        "at": 0.5,
                                        "node": {
                                            "type": "box",
                                            "width": 24.0,
                                            "height": 14.0,
                                            "fill": { "type": "solid", "color": "#16a34a" }
                                        }
                                    }]
                                },
                                { "to": { "anchor": "t1", "side": "left" } }
                            ]
                        }
                    ]
                }
            },
            {
                "type": "page",
                "id": "plain-b",
                "fill": { "type": "solid", "color": "#ffffff" },
                "root": {
                    "type": "layer",
                    "children": [{
                        "inset": { "top": 30.0, "right": 0.0, "bottom": 0.0, "left": 90.0 },
                        "node": {
                            "type": "box",
                            "id": "hero",
                            "width": 140.0,
                            "height": 80.0,
                            "fill": { "type": "solid", "color": "#2563eb" }
                        }
                    }]
                }
            }
        ]
    });
    let fg_compiled = compile(&fg_diag_json.to_string(), &fonts, &images).unwrap();
    assert!(!fg_compiled.has_errors(), "{:?}", fg_compiled.diagnostics());
    let mut fg_sess = fg_compiled
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.0 },
        })
        .unwrap();

    // At p = 0.2: `alpha_a = 1 - 0.2/0.65 = 0.6923`, `alpha_b = 0.0`.
    let fg20 = fg_sess
        .render_transition(&p1(), &p2(), &morph_spec(0.2, None, None))
        .unwrap();
    assert_all_opaque(&fg20);

    // Connector outside `hero` over white (70, 70): single-pass `alpha_a = 0.6923` of #dc2626
    // (`[220, 38, 38]`) over white -> G ~= 105 (double-painting would drop G to ~59!).
    let conn_white = px(&fg20, 70, 70);
    assert!(
        (100..=110).contains(&conn_white[1]) && (100..=110).contains(&conn_white[2]),
        "unmatched diagram connector over white must paint once (no Behind+Foreground double-paint), got {conn_white:?}"
    );

    // Connector crossing matched blue `hero` (115, 70): paints in Foreground ABOVE `hero`
    // (`0.6923 * [220, 38, 38] + 0.3077 * [37, 99, 235] ~= [164, 57, 99]`).
    let conn_over_hero = px(&fg20, 115, 70);
    assert!(
        (158..=170).contains(&conn_over_hero[0]) && (93..=105).contains(&conn_over_hero[2]),
        "unmatched diagram connector must paint in Foreground above matched Box, got {conn_over_hero:?}"
    );

    // Unmatched green label pill over `hero` (160, 70): paints ONCE in Foreground above `hero`
    // (`0.6923 * [22, 163, 74] + 0.3077 * [37, 99, 235] ~= [27, 143, 124]`).
    let lbl_over_hero = px(&fg20, 160, 70);
    assert!(
        (138..=148).contains(&lbl_over_hero[1]) && (119..=129).contains(&lbl_over_hero[2]),
        "unmatched diagram label must paint once in Foreground above matched Box, got {lbl_over_hero:?}"
    );

    // Unmatched anchor `a` (`#cbd5e1` = [203, 213, 225]) in Diagram.child (25, 70): paints ONCE
    // in Behind (`0.6923 * 203 + 0.3077 * 255 ~= 219`; double-paint would drop R to ~208).
    let anchor_px = px(&fg20, 25, 70);
    assert!(
        (216..=222).contains(&anchor_px[0]),
        "unmatched anchor inside Diagram.child must paint once in Behind, got {anchor_px:?}"
    );

    // (2) Unmatched `Diagram` whose `child` contains matched `hero` AND whose connector carries a
    //     matched opaque label pill (`matched-pill`, dimmed to `opacity: 0.5` on `from_state` so
    //     `collect_label_knockouts` would punch a knockout hole if it were not excluded!) flying
    //     away to `(160, 193)` on Page B, plus an unmatched amber label pill at `at: 0.85`:
    //     - `any_label_matched` MUST keep the connector in `Behind` (never striking through `hero`
    //       or the flying `matched-pill`).
    //     - `collect_label_knockouts` MUST omit excluded `matched-pill` (leaving ZERO ghostly
    //       knockout hole in the red connector at `(160, 70)` once `matched-pill` flies away).
    let ko_diag_json = json!({
        "defaultPageSize": { "width": 320.0, "height": 220.0 },
        "themes": base_themes(),
        "defaultTheme": "light",
        "pages": [
            {
                "type": "page",
                "id": "ko-a",
                "fill": { "type": "solid", "color": "#ffffff" },
                "root": {
                    "type": "diagram",
                    "id": "diag-ko",
                    "child": {
                        "type": "layer",
                        "children": [
                            {
                                "inset": { "top": 45.0, "right": 0.0, "bottom": 0.0, "left": 10.0 },
                                "node": { "type": "box", "anchor": "a", "width": 40.0, "height": 50.0, "fill": { "type": "solid", "color": "#cbd5e1" } }
                            },
                            {
                                "inset": { "top": 45.0, "right": 0.0, "bottom": 0.0, "left": 270.0 },
                                "node": { "type": "box", "anchor": "b", "width": 40.0, "height": 50.0, "fill": { "type": "solid", "color": "#cbd5e1" } }
                            },
                            {
                                "inset": { "top": 40.0, "right": 0.0, "bottom": 0.0, "left": 80.0 },
                                "node": {
                                    "type": "box",
                                    "id": "hero",
                                    "width": 40.0,
                                    "height": 60.0,
                                    "fill": { "type": "solid", "color": "#2563eb" }
                                }
                            }
                        ]
                    },
                    "connectors": [{
                        "type": "edge",
                        "from": { "anchor": "a", "side": "right" },
                        "to": { "anchor": "b", "side": "left" },
                        "stroke": { "weight": 8.0, "color": "#dc2626", "style": "solid" },
                        "labels": [
                            {
                                "at": 0.5,
                                "node": {
                                    "type": "box",
                                    "id": "matched-pill",
                                    "width": 44.0,
                                    "height": 26.0,
                                    "fill": { "type": "solid", "color": "#16a34a" }
                                }
                            },
                            {
                                "at": 0.85,
                                "node": {
                                    "type": "box",
                                    "width": 24.0,
                                    "height": 20.0,
                                    "fill": { "type": "solid", "color": "#f59e0b" }
                                }
                            }
                        ]
                    }]
                }
            },
            {
                "type": "page",
                "id": "ko-b",
                "fill": { "type": "solid", "color": "#ffffff" },
                "root": {
                    "type": "layer",
                    "children": [
                        {
                            "inset": { "top": 40.0, "right": 0.0, "bottom": 0.0, "left": 80.0 },
                            "node": {
                                "type": "box",
                                "id": "hero",
                                "width": 40.0,
                                "height": 60.0,
                                "fill": { "type": "solid", "color": "#2563eb" }
                            }
                        },
                        {
                            "inset": { "top": 180.0, "right": 0.0, "bottom": 0.0, "left": 138.0 },
                            "node": {
                                "type": "box",
                                "id": "matched-pill",
                                "width": 44.0,
                                "height": 26.0,
                                "fill": { "type": "solid", "color": "#16a34a" }
                            }
                        }
                    ]
                }
            }
        ]
    });
    let ko_compiled = compile(&ko_diag_json.to_string(), &fonts, &images).unwrap();
    assert!(!ko_compiled.has_errors(), "{:?}", ko_compiled.diagnostics());
    let mut ko_sess = ko_compiled
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.0 },
        })
        .unwrap();

    let from_dim_pill = FrameState {
        overrides: vec![TargetOverride {
            opacity: Some(0.5),
            ..ov(FrameTarget::Node {
                id: "matched-pill".to_owned(),
            })
        }],
        ..Default::default()
    };

    // At p = 0.05: `matched-pill` still overlaps the connector centerline at `(160, 70)`.
    let ko05 = ko_sess
        .render_transition(
            &p1(),
            &p2(),
            &morph_spec(0.05, Some(from_dim_pill.clone()), None),
        )
        .unwrap();
    assert_all_opaque(&ko05);
    // `any_label_matched` keeps the red connector in Behind: `hero` at (100, 70) is pure blue!
    assert_eq!(
        px(&ko05, 100, 70),
        [37, 99, 235, 255],
        "any_label_matched must keep connector in Behind underneath matched hero"
    );
    // Flying `matched-pill` paints ABOVE the Behind connector at (160, 70) (`G > 95 && R < 140`;
    // a Foreground connector striking through `matched-pill` would yield R > 190 && G < 65!).
    let pill_over_conn = px(&ko05, 160, 70);
    assert!(
        pill_over_conn[1] > 95 && pill_over_conn[0] < 140,
        "Behind connector must not strike through flying matched label pill at p=0.05, got {pill_over_conn:?}"
    );

    // At p = 0.3: `matched-pill` has flown down to y ~= [94..120], completely clear of `(160, 70)`.
    let ko30 = ko_sess
        .render_transition(&p1(), &p2(), &morph_spec(0.3, Some(from_dim_pill), None))
        .unwrap();
    assert_all_opaque(&ko30);
    assert_eq!(
        px(&ko30, 100, 70),
        [37, 99, 235, 255],
        "hero must remain unobstructed pure blue above Behind connector at p=0.3"
    );
    // Former resting site `(160, 70)` of dimmed `matched-pill` MUST match unobstructed connector
    // pixel `(200, 70)` bit-for-bit (proving `collect_label_knockouts` omitted excluded `matched-pill`
    // and left zero ghostly knockout hole!).
    let former_pill_site = px(&ko30, 160, 70);
    let clear_conn_site = px(&ko30, 200, 70);
    assert!(
        clear_conn_site[0] > 220 && clear_conn_site[1] < 155,
        "expected visible fading red connector at (200, 70), got {clear_conn_site:?}"
    );
    assert_eq!(
        former_pill_site, clear_conn_site,
        "excluded dimmed matched label must leave zero ghostly knockout hole in connector (site={former_pill_site:?}, clear={clear_conn_site:?})"
    );
    // Unmatched amber label pill (`#f59e0b` = [245, 158, 11]) at `at: 0.85` (`x = 237, y = 70`)
    // paints cleanly in Foreground at `alpha_a = 0.5385` over the Behind red connector `[236, 138, 138]`
    // -> `[241, 149, 70, 255]` (distinctly amber: `G > B + 70`, whereas bare connector has `G == B`).
    let amber_px = px(&ko30, 237, 70);
    assert!(
        (238..=244).contains(&amber_px[0])
            && (146..=152).contains(&amber_px[1])
            && (67..=73).contains(&amber_px[2]),
        "sibling unmatched diagram label must still render cleanly in Foreground, got {amber_px:?}"
    );
}

#[cfg(feature = "raster")]
fn make_four_stripe_png(width: u32, height: u32) -> Vec<u8> {
    // Crisp 4-quadrant/stripe 2:1 test image:
    //   left quarter  [0..w/4):   #ff0000 (red)
    //   mid-left      [w/4..w/2): #00ff00 (green)
    //   mid-right     [w/2..3w/4):#0000ff (blue)
    //   right quarter [3w/4..w):  #facc15 (yellow)
    // Bottom half darkens each stripe by 50% so vertical aspect cropping is also measurable.
    let mut rgb = Vec::with_capacity((width * height * 3) as usize);
    for y in 0..height {
        let bottom = y >= height / 2;
        for x in 0..width {
            let base: [u8; 3] = if x < width / 4 {
                [255, 0, 0]
            } else if x < width / 2 {
                [0, 255, 0]
            } else if x < (width * 3) / 4 {
                [0, 0, 255]
            } else {
                [250, 204, 21]
            };
            if bottom {
                rgb.extend_from_slice(&[base[0] / 2, base[1] / 2, base[2] / 2]);
            } else {
                rgb.extend_from_slice(&base);
            }
        }
    }
    let mut out = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut out, width, height);
        enc.set_color(png::ColorType::Rgb);
        enc.set_depth(png::BitDepth::Eight);
        let mut w = enc.write_header().unwrap();
        w.write_image_data(&rgb).unwrap();
    }
    out
}

#[cfg(feature = "raster")]
fn ink_vertical_centroid(frame: &RasterFrame, x0: u32, y0: u32, x1: u32, y1: u32) -> f64 {
    let mut sum_y = 0.0_f64;
    let mut sum_w = 0.0_f64;
    for y in y0.min(frame.height())..y1.min(frame.height()) {
        for x in x0.min(frame.width())..x1.min(frame.width()) {
            let p = px(frame, x, y);
            let darkness =
                (255.0 - (f64::from(p[0]) + f64::from(p[1]) + f64::from(p[2])) / 3.0).max(0.0);
            if darkness > 4.0 {
                sum_y += f64::from(y) * darkness;
                sum_w += darkness;
            }
        }
    }
    assert!(
        sum_w > 0.0,
        "expected visible ink inside ({x0}..{x1}, {y0}..{y1})"
    );
    sum_y / sum_w
}

#[cfg(feature = "raster")]
#[test]
fn morph_vector_scenario_1_strict_gating_and_fallback_convergence() {
    let fonts = default_latin_fonts();
    let img_a = make_four_stripe_png(80, 40);
    let img_b = make_asymmetric_jpeg(JpegColorMode::Rgb, TiffByteOrder::Big, 1);
    let mut images = ImageAssets::new();
    images.insert("img_a", img_a);
    images.insert("img_b", img_b);
    #[cfg(feature = "svg")]
    images.insert(
        "badge_svg",
        br##"<svg xmlns="http://www.w3.org/2000/svg" width="40" height="40" viewBox="0 0 40 40">
          <rect id="panel" x="0" y="0" width="40" height="40" fill="#2563eb"/>
        </svg>"##
            .as_slice(),
    );

    let page_a_children = vec![
        json!({
            "inset": { "top": 20.0, "right": 0.0, "bottom": 0.0, "left": 20.0 },
            "node": {
                "type": "box",
                "id": "scaled-box",
                "width": 60.0,
                "height": 40.0,
                "fill": { "type": "solid", "color": "#dc2626" }
            }
        }),
        json!({
            "inset": { "top": 20.0, "right": 0.0, "bottom": 0.0, "left": 110.0 },
            "node": {
                "type": "box",
                "width": 60.0,
                "height": 40.0,
                "child": { "type": "image", "id": "diff-asset", "key": "img_a", "fit": "fill" }
            }
        }),
        json!({
            "inset": { "top": 20.0, "right": 0.0, "bottom": 0.0, "left": 190.0 },
            "node": {
                "type": "box",
                "width": 60.0,
                "height": 40.0,
                "child": { "type": "image", "id": "fit-mismatch", "key": "img_a", "fit": "fill" }
            }
        }),
        json!({
            "inset": { "top": 100.0, "right": 0.0, "bottom": 0.0, "left": 20.0 },
            "node": {
                "type": "box",
                "width": 160.0,
                "height": 10.0,
                "child": {
                    "type": "rule",
                    "id": "partial-rule",
                    "direction": "horizontal",
                    "weight": 6.0,
                    "color": "#16a34a"
                }
            }
        }),
        #[cfg(feature = "svg")]
        json!({
            "inset": { "top": 90.0, "right": 0.0, "bottom": 0.0, "left": 200.0 },
            "node": {
                "type": "box",
                "width": 40.0,
                "height": 40.0,
                "child": { "type": "image", "id": "svg-ov", "key": "badge_svg", "fit": "contain" }
            }
        }),
    ];
    let page_b_children = vec![
        json!({
            "inset": { "top": 20.0, "right": 0.0, "bottom": 0.0, "left": 20.0 },
            "node": {
                "type": "box",
                "id": "scaled-box",
                "width": 60.0,
                "height": 40.0,
                "fill": { "type": "solid", "color": "#2563eb" }
            }
        }),
        json!({
            "inset": { "top": 20.0, "right": 0.0, "bottom": 0.0, "left": 110.0 },
            "node": {
                "type": "box",
                "width": 60.0,
                "height": 40.0,
                "child": { "type": "image", "id": "diff-asset", "key": "img_b", "fit": "fill" }
            }
        }),
        json!({
            "inset": { "top": 20.0, "right": 0.0, "bottom": 0.0, "left": 190.0 },
            "node": {
                "type": "box",
                "width": 60.0,
                "height": 40.0,
                "child": { "type": "image", "id": "fit-mismatch", "key": "img_a", "fit": "cover" }
            }
        }),
        json!({
            "inset": { "top": 100.0, "right": 0.0, "bottom": 0.0, "left": 20.0 },
            "node": {
                "type": "box",
                "width": 160.0,
                "height": 10.0,
                "child": {
                    "type": "rule",
                    "id": "partial-rule",
                    "direction": "horizontal",
                    "weight": 6.0,
                    "color": "#16a34a"
                }
            }
        }),
        #[cfg(feature = "svg")]
        json!({
            "inset": { "top": 90.0, "right": 0.0, "bottom": 0.0, "left": 200.0 },
            "node": {
                "type": "box",
                "width": 40.0,
                "height": 40.0,
                "child": { "type": "image", "id": "svg-ov", "key": "badge_svg", "fit": "contain" }
            }
        }),
    ];

    let spec = json!({
        "defaultPageSize": { "width": 280.0, "height": 160.0 },
        "themes": base_themes(),
        "defaultTheme": "light",
        "pages": [
            { "type": "page", "id": "a", "fill": { "type": "solid", "color": "#ffffff" }, "root": { "type": "layer", "children": page_a_children } },
            { "type": "page", "id": "b", "fill": { "type": "solid", "color": "#ffffff" }, "root": { "type": "layer", "children": page_b_children } }
        ]
    });
    let compiled = compile(&spec.to_string(), &fonts, &images).unwrap();
    assert!(!compiled.has_errors(), "{:?}", compiled.diagnostics());
    let mut sess = compiled
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.0 },
        })
        .unwrap();

    let from_ovs = vec![
        TargetOverride {
            transform: Some(Transform2D {
                scale_x: 0.5,
                scale_y: 0.5,
                ..Default::default()
            }),
            ..ov(FrameTarget::Node {
                id: "scaled-box".to_owned(),
            })
        },
        TargetOverride {
            stroke_reveal: Some(stroke_rev(0.5)),
            ..ov(FrameTarget::Node {
                id: "partial-rule".to_owned(),
            })
        },
        #[cfg(feature = "svg")]
        TargetOverride {
            opacity: Some(0.25),
            ..ov(FrameTarget::SvgElement {
                id: "svg-ov".to_owned(),
                element_id: "panel".to_owned(),
            })
        },
    ];
    let from_state = FrameState {
        overrides: from_ovs,
        ..Default::default()
    };

    let f0 = sess
        .render_transition(
            &p1(),
            &p2(),
            &morph_spec(0.0, Some(from_state.clone()), None),
        )
        .unwrap();
    let f01 = sess
        .render_transition(
            &p1(),
            &p2(),
            &morph_spec(0.01, Some(from_state.clone()), None),
        )
        .unwrap();
    let f50 = sess
        .render_transition(
            &p1(),
            &p2(),
            &morph_spec(0.5, Some(from_state.clone()), None),
        )
        .unwrap();
    let f99 = sess
        .render_transition(
            &p1(),
            &p2(),
            &morph_spec(0.99, Some(from_state.clone()), None),
        )
        .unwrap();
    let f100 = sess
        .render_transition(
            &p1(),
            &p2(),
            &morph_spec(1.0, Some(from_state.clone()), None),
        )
        .unwrap();

    assert_eq!(f0, sess.render_frame(&p1(), Some(&from_state)).unwrap());
    assert_eq!(f100, sess.render_frame(&p2(), None).unwrap());
    for frame in [&f01, &f50, &f99] {
        assert_all_opaque(frame);
    }

    // Scaled box starts at 30x20 centered at (50, 40) -> [35..65, 30..50]; at p=0.01, (22, 22) is still white.
    assert_eq!(px(&f01, 22, 22), [255, 255, 255, 255]);
    assert!(px(&f99, 22, 22)[2] > 200);
    // Partial rule right half (150, 105): white at p=0, green at p=1, monotonically greening.
    assert_eq!(px(&f0, 150, 105), [255, 255, 255, 255]);
    assert!(px(&f01, 150, 105)[0] > px(&f50, 150, 105)[0]);
    assert!(px(&f50, 150, 105)[0] > px(&f99, 150, 105)[0]);
    // SVG with active svg_overrides (0.25 opacity -> 1.0) fades smoothly from pale blue to full blue.
    #[cfg(feature = "svg")]
    {
        let r01 = px(&f01, 220, 110)[0];
        let r50 = px(&f50, 220, 110)[0];
        let r99 = px(&f99, 220, 110)[0];
        assert!(
            r01 > r50 && r50 > r99,
            "SVG with active svg_overrides must cross-fade smoothly via ViewTransition: r=({r01}, {r50}, {r99})"
        );
    }
}

#[cfg(feature = "raster")]
#[test]
fn morph_vector_scenario_2_box_geometry_fills_strokes_interior_and_split_z_order() {
    let fonts = default_latin_fonts();
    let images = ImageAssets::new();

    // (a) Pill-to-rectangle corner circularity, uniform border thickness, semi-transparent fill+stroke
    //     atomic opacity, and zero full-canvas transition scratch allocation.
    let geom_spec = json!({
        "defaultPageSize": { "width": 320.0, "height": 200.0 },
        "themes": base_themes(),
        "defaultTheme": "light",
        "pages": [
            {
                "type": "page",
                "id": "a",
                "fill": { "type": "solid", "color": "#ffffff" },
                "root": {
                    "type": "layer",
                    "children": [
                        {
                            "inset": { "top": 10.0, "right": 0.0, "bottom": 0.0, "left": 20.0 },
                            "node": {
                                "type": "box",
                                "id": "pill",
                                "width": 60.0,
                                "height": 60.0,
                                "radius": 30.0,
                                "fill": { "type": "solid", "color": "#dbeafe" },
                                "stroke": {
                                    "top": { "weight": 2.0, "color": "#ff0000" },
                                    "right": { "weight": 2.0, "color": "#ff0000" },
                                    "bottom": { "weight": 2.0, "color": "#ff0000" },
                                    "left": { "weight": 2.0, "color": "#ff0000" }
                                }
                            }
                        },
                        {
                            "inset": { "top": 90.0, "right": 0.0, "bottom": 0.0, "left": 20.0 },
                            "node": {
                                "type": "box",
                                "id": "semi-both",
                                "width": 100.0,
                                "height": 80.0,
                                "opacity": 0.5,
                                "fill": { "type": "solid", "color": "#ff0000" },
                                "stroke": {
                                    "top": { "weight": 12.0, "color": "#0000ff" },
                                    "right": { "weight": 12.0, "color": "#0000ff" },
                                    "bottom": { "weight": 12.0, "color": "#0000ff" },
                                    "left": { "weight": 12.0, "color": "#0000ff" }
                                }
                            }
                        },
                        {
                            "inset": { "top": 90.0, "right": 0.0, "bottom": 0.0, "left": 150.0 },
                            "node": {
                                "type": "box",
                                "id": "none-to-solid",
                                "width": 80.0,
                                "height": 80.0
                            }
                        }
                    ]
                }
            },
            {
                "type": "page",
                "id": "b",
                "fill": { "type": "solid", "color": "#ffffff" },
                "root": {
                    "type": "layer",
                    "children": [
                        {
                            "inset": { "top": 10.0, "right": 0.0, "bottom": 0.0, "left": 20.0 },
                            "node": {
                                "type": "box",
                                "id": "pill",
                                "width": 260.0,
                                "height": 60.0,
                                "radius": 0.0,
                                "fill": { "type": "solid", "color": "#dbeafe" },
                                "stroke": {
                                    "top": { "weight": 10.0, "color": "#0000ff" },
                                    "right": { "weight": 10.0, "color": "#0000ff" },
                                    "bottom": { "weight": 10.0, "color": "#0000ff" },
                                    "left": { "weight": 10.0, "color": "#0000ff" }
                                }
                            }
                        },
                        {
                            "inset": { "top": 90.0, "right": 0.0, "bottom": 0.0, "left": 20.0 },
                            "node": {
                                "type": "box",
                                "id": "semi-both",
                                "width": 100.0,
                                "height": 80.0,
                                "opacity": 0.5,
                                "fill": { "type": "solid", "color": "#ff0000" },
                                "stroke": {
                                    "top": { "weight": 12.0, "color": "#0000ff" },
                                    "right": { "weight": 12.0, "color": "#0000ff" },
                                    "bottom": { "weight": 12.0, "color": "#0000ff" },
                                    "left": { "weight": 12.0, "color": "#0000ff" }
                                }
                            }
                        },
                        {
                            "inset": { "top": 90.0, "right": 0.0, "bottom": 0.0, "left": 150.0 },
                            "node": {
                                "type": "box",
                                "id": "none-to-solid",
                                "width": 80.0,
                                "height": 80.0,
                                "fill": { "type": "solid", "color": "#ff0000" }
                            }
                        }
                    ]
                }
            }
        ]
    });

    let geom_compiled = compile(&geom_spec.to_string(), &fonts, &images).unwrap();
    let mut geom_sess = geom_compiled
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.0 },
        })
        .unwrap();
    let g50 = geom_sess
        .render_transition(&p1(), &p2(), &morph_spec(0.5, None, None))
        .unwrap();
    assert_all_opaque(&g50);
    // Zero full-canvas transition scratch buffers allocated for matched-only solid boxes!
    assert_eq!(
        geom_sess.transition_scratch_allocated(),
        (false, false),
        "matched-only VectorBox transition must allocate zero full-canvas transition scratch buffers"
    );

    // Pill midpoint: rect = [20..180, 10..70] (160x60), exact circular r_p = 15pt, stroke weight = 6pt,
    // stroke color = [128, 0, 128, 255].
    // Corner outside circular r=15 at (22, 12): pure white!
    assert_eq!(px(&g50, 22, 12), [255, 255, 255, 255]);
    // Point at (20 + 25, 10 + 3) = (45, 13): strictly inside top stroke of circular r=15 box!
    // (A stretched ViewTransition ellipse with rx=80, ry=30 would cut off (45, 13)!)
    assert_eq!(
        px(&g50, 45, 13),
        [128, 0, 128, 255],
        "circular r=15 top edge at (45, 13) must be crisp stroke purple (not stretched elliptical arc)"
    );
    // Both top border (100, 13) AND right border (177, 40) have exact 6pt thickness (not stretched to 16pt):
    // 3pt inside right edge (177, 40) is stroke purple, 8pt inside right edge (172, 40) is interior fill #dbeafe!
    assert_eq!(px(&g50, 100, 13), [128, 0, 128, 255]);
    assert_eq!(px(&g50, 177, 40), [128, 0, 128, 255]);
    assert_eq!(
        px(&g50, 172, 40),
        [219, 234, 254, 255],
        "vertical border thickness must be exact 6pt (not non-uniformly stretched)"
    );

    // Semi-transparent box (`opacity: 0.5`) with BOTH `#ff0000` fill and `12pt` `#0000ff` stroke:
    // Top border pixel (70, 96) MUST be pure 50% blue over white [128, 128, 255, 255] with R == G (zero red fill bleed!).
    let border_semi = px(&g50, 70, 96);
    assert_eq!(border_semi[2], 255);
    assert!(
        (i16::from(border_semi[0]) - i16::from(border_semi[1])).abs() <= 1
            && (126..=130).contains(&border_semi[0]),
        "semi-transparent filled+stroked VectorBox must isolate in one opacity layer with zero fill bleed, got {border_semi:?}"
    );
    // Center interior pixel (70, 130) is pure 50% red over white [255, 128, 128, 255].
    let fill_semi = px(&g50, 70, 130);
    assert_eq!(fill_semi[0], 255);
    assert!((126..=130).contains(&fill_semi[1]) && (126..=130).contains(&fill_semi[2]));

    // `None` <-> `Solid(#ff0000)` over white at p=0.5 -> [255, 127..=128, 127..=128, 255] (zero dark fringe!).
    let fade_in_px = px(&g50, 190, 130);
    assert_eq!(
        fade_in_px[0], 255,
        "None <-> Solid fade must preserve pure red channel with zero dark fringe, got {fade_in_px:?}"
    );
    assert!((126..=130).contains(&fade_in_px[1]) && (126..=130).contains(&fade_in_px[2]));

    // (b) Gradient fills (`None <-> LinearGradient`, `LinearGradient <-> Solid`) + stroke modes
    //     (`Uniform <-> PerSide` promotion, missing sides, `Solid <-> Dashed` cross-fade,
    //     rounded `Uniform <-> PerSide` cross-fade, semi-transparent `PerSide` corner uniformity)
    //     over vivid `#00ff00` background to catch any midpoint alpha dip!
    let surf_spec = json!({
        "defaultPageSize": { "width": 360.0, "height": 220.0 },
        "themes": base_themes(),
        "defaultTheme": "light",
        "pages": [
            {
                "type": "page",
                "id": "a",
                "fill": { "type": "solid", "color": "#00ff00" },
                "root": {
                    "type": "layer",
                    "children": [
                        {
                            "inset": { "top": 10.0, "right": 0.0, "bottom": 0.0, "left": 10.0 },
                            "node": {
                                "type": "box",
                                "id": "grad-solid",
                                "width": 80.0,
                                "height": 60.0,
                                "fill": {
                                    "type": "linearGradient",
                                    "start": { "x": 0.0, "y": 0.0 },
                                    "end": { "x": 1.0, "y": 0.0 },
                                    "stops": [
                                        { "offset": 0.0, "color": "#ff0000" },
                                        { "offset": 1.0, "color": "#0000ff" }
                                    ]
                                }
                            }
                        },
                        {
                            "inset": { "top": 10.0, "right": 0.0, "bottom": 0.0, "left": 100.0 },
                            "node": {
                                "type": "box",
                                "id": "none-grad",
                                "width": 80.0,
                                "height": 60.0
                            }
                        },
                        {
                            "inset": { "top": 10.0, "right": 0.0, "bottom": 0.0, "left": 190.0 },
                            "node": {
                                "type": "box",
                                "id": "uni-to-perside",
                                "width": 70.0,
                                "height": 60.0,
                                "stroke": {
                                    "top": { "weight": 4.0, "color": "#ff0000" },
                                    "right": { "weight": 4.0, "color": "#ff0000" },
                                    "bottom": { "weight": 4.0, "color": "#ff0000" },
                                    "left": { "weight": 4.0, "color": "#ff0000" }
                                }
                            }
                        },
                        {
                            "inset": { "top": 10.0, "right": 0.0, "bottom": 0.0, "left": 270.0 },
                            "node": {
                                "type": "box",
                                "id": "solid-to-dashed",
                                "width": 80.0,
                                "height": 60.0,
                                "stroke": {
                                    "top": { "weight": 8.0, "color": "#ff0000", "style": "solid" },
                                    "right": { "weight": 8.0, "color": "#ff0000", "style": "solid" },
                                    "bottom": { "weight": 8.0, "color": "#ff0000", "style": "solid" },
                                    "left": { "weight": 8.0, "color": "#ff0000", "style": "solid" }
                                }
                            }
                        },
                        {
                            "inset": { "top": 90.0, "right": 0.0, "bottom": 0.0, "left": 10.0 },
                            "node": {
                                "type": "box",
                                "id": "rounded-uni-ps",
                                "width": 80.0,
                                "height": 60.0,
                                "radius": 14.0,
                                "stroke": {
                                    "top": { "weight": 6.0, "color": "#ff0000" },
                                    "right": { "weight": 6.0, "color": "#ff0000" },
                                    "bottom": { "weight": 6.0, "color": "#ff0000" },
                                    "left": { "weight": 6.0, "color": "#ff0000" }
                                }
                            }
                        },
                        {
                            "inset": { "top": 90.0, "right": 0.0, "bottom": 0.0, "left": 110.0 },
                            "node": {
                                "type": "box",
                                "id": "semi-perside",
                                "width": 80.0,
                                "height": 60.0,
                                "opacity": 0.5,
                                "stroke": {
                                    "top": { "weight": 10.0, "color": "#0000ff" },
                                    "left": { "weight": 10.0, "color": "#0000ff" }
                                }
                            }
                        }
                    ]
                }
            },
            {
                "type": "page",
                "id": "b",
                "fill": { "type": "solid", "color": "#00ff00" },
                "root": {
                    "type": "layer",
                    "children": [
                        {
                            "inset": { "top": 10.0, "right": 0.0, "bottom": 0.0, "left": 10.0 },
                            "node": {
                                "type": "box",
                                "id": "grad-solid",
                                "width": 80.0,
                                "height": 60.0,
                                "fill": { "type": "solid", "color": "#0000ff" }
                            }
                        },
                        {
                            "inset": { "top": 10.0, "right": 0.0, "bottom": 0.0, "left": 100.0 },
                            "node": {
                                "type": "box",
                                "id": "none-grad",
                                "width": 80.0,
                                "height": 60.0,
                                "fill": {
                                    "type": "linearGradient",
                                    "start": { "x": 0.0, "y": 0.0 },
                                    "end": { "x": 1.0, "y": 0.0 },
                                    "stops": [
                                        { "offset": 0.0, "color": "#ff0000" },
                                        { "offset": 1.0, "color": "#0000ff" }
                                    ]
                                }
                            }
                        },
                        {
                            "inset": { "top": 10.0, "right": 0.0, "bottom": 0.0, "left": 190.0 },
                            "node": {
                                "type": "box",
                                "id": "uni-to-perside",
                                "width": 70.0,
                                "height": 60.0,
                                "stroke": {
                                    "top": { "weight": 12.0, "color": "#0000ff" },
                                    "left": { "weight": 4.0, "color": "#0000ff" }
                                }
                            }
                        },
                        {
                            "inset": { "top": 10.0, "right": 0.0, "bottom": 0.0, "left": 270.0 },
                            "node": {
                                "type": "box",
                                "id": "solid-to-dashed",
                                "width": 80.0,
                                "height": 60.0,
                                "stroke": {
                                    "top": { "weight": 8.0, "color": "#0000ff", "style": "dashed" },
                                    "right": { "weight": 8.0, "color": "#0000ff", "style": "dashed" },
                                    "bottom": { "weight": 8.0, "color": "#0000ff", "style": "dashed" },
                                    "left": { "weight": 8.0, "color": "#0000ff", "style": "dashed" }
                                }
                            }
                        },
                        {
                            "inset": { "top": 90.0, "right": 0.0, "bottom": 0.0, "left": 10.0 },
                            "node": {
                                "type": "box",
                                "id": "rounded-uni-ps",
                                "width": 80.0,
                                "height": 60.0,
                                "stroke": {
                                    "top": { "weight": 6.0, "color": "#0000ff" }
                                }
                            }
                        },
                        {
                            "inset": { "top": 90.0, "right": 0.0, "bottom": 0.0, "left": 110.0 },
                            "node": {
                                "type": "box",
                                "id": "semi-perside",
                                "width": 80.0,
                                "height": 60.0,
                                "opacity": 0.5,
                                "stroke": {
                                    "top": { "weight": 10.0, "color": "#0000ff" },
                                    "left": { "weight": 10.0, "color": "#0000ff" }
                                }
                            }
                        }
                    ]
                }
            }
        ]
    });
    let surf_compiled = compile(&surf_spec.to_string(), &fonts, &images).unwrap();
    let mut surf_sess = surf_compiled
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.0 },
        })
        .unwrap();
    let s50 = surf_sess
        .render_transition(&p1(), &p2(), &morph_spec(0.5, None, None))
        .unwrap();
    assert_all_opaque(&s50);

    // `grad-solid` left edge (12, 40) blends red gradient stop <-> solid blue over `#00ff00` bg:
    // ZERO green background bleed (`G == 0`)!
    let gs_left = px(&s50, 12, 40);
    assert_eq!(
        gs_left[1], 0,
        "LinearGradient <-> Solid cross-fade must have zero midpoint alpha dip (G == 0), got {gs_left:?}"
    );
    assert!(gs_left[0] > 110 && gs_left[2] > 120);

    // `none-grad` fades in over `#00ff00`: left side has R > 110, right side has B > 110.
    let ng_left = px(&s50, 102, 40);
    let ng_right = px(&s50, 178, 40);
    assert!(
        ng_left[0] > 110 && ng_left[2] < 20,
        "none-grad left: {ng_left:?}"
    );
    assert!(
        ng_right[2] > 110 && ng_right[0] < 20,
        "none-grad right: {ng_right:?}"
    );

    // `uni-to-perside` promoted to DirectPerSide: top border (225, 16) is 8pt thick purple [128, 0, 128] (G == 0!).
    assert_eq!(px(&s50, 225, 16), [128, 0, 128, 255]);
    // Bottom border thinned from 4pt to 2pt transparent-fading red over `#00ff00` at (225, 69): pure red+green, B == 0!
    let uni_bot = px(&s50, 225, 69);
    assert_eq!(uni_bot[2], 0);
    assert!(uni_bot[0] > 110);

    // `solid-to-dashed` cross-fade over `#00ff00`: on an ON-dash top pixel (280, 14), both strokes
    // cover pixel -> ZERO green bleed (G == 0)!
    let sd_on = px(&s50, 280, 14);
    assert_eq!(
        sd_on[1], 0,
        "Solid <-> Dashed stroke cross-fade must have zero midpoint alpha dip on ON dash, got {sd_on:?}"
    );
    assert_eq!(sd_on, [128, 0, 128, 255]);

    // `rounded-uni-ps` cross-fade over `#00ff00`: top straight center (50, 93) overlaps both strokes -> G == 0!
    assert_eq!(px(&s50, 50, 93), [128, 0, 128, 255]);

    // `semi-perside` (`opacity: 0.5`, top+left 10pt `#0000ff` over `#00ff00`):
    // Top-left overlap corner (115, 95) MUST match non-overlapping top edge (150, 95) bit-for-bit!
    assert_eq!(
        px(&s50, 115, 95),
        px(&s50, 150, 95),
        "semi-transparent PerSide corners must never double-darken relative to straight edges"
    );

    // (c) Unmatched interior children:
    //     - one-sided `clip: true -> false` (`card-clip`),
    //     - moving & resizing `clip: true -> true` stroked box with unmatched interior `text`
    //       (`moving-text-clip`, falsifying `clip_ts` vs `child_ts` double-transform and cache reuse),
    //     - single-sided moving unmatched interior boxes (`single-int-out` `(Some(ea), None)` and
    //       `single-int-in` `(None, Some(eb))`),
    //     - split stroked box enclosing a matched child at `opacity: 0.5` (`split-semi`).
    let mut int_themes = base_themes();
    int_themes["light"]["textStyles"]["bigIntA"] = json!({
        "fontRole": "sans",
        "size": 40.0,
        "weight": 700,
        "leading": 42.0,
        "color": "#111827"
    });
    int_themes["light"]["textStyles"]["bigIntB"] = json!({
        "fontRole": "sans",
        "size": 64.0,
        "weight": 700,
        "leading": 66.0,
        "color": "#111827"
    });
    let int_spec = json!({
        "defaultPageSize": { "width": 340.0, "height": 330.0 },
        "themes": int_themes,
        "defaultTheme": "light",
        "pages": [
            {
                "type": "page",
                "id": "a",
                "fill": { "type": "solid", "color": "#ffffff" },
                "root": {
                    "type": "layer",
                    "children": [
                        {
                            "inset": { "top": 20.0, "right": 0.0, "bottom": 0.0, "left": 20.0 },
                            "node": {
                                "type": "box",
                                "id": "card-clip",
                                "width": 80.0,
                                "height": 80.0,
                                "radius": 28.0,
                                "clip": true,
                                "fill": { "type": "solid", "color": "#f1f5f9" },
                                "stroke": {
                                    "top": { "weight": 4.0, "color": "#dc2626" },
                                    "right": { "weight": 4.0, "color": "#dc2626" },
                                    "bottom": { "weight": 4.0, "color": "#dc2626" },
                                    "left": { "weight": 4.0, "color": "#dc2626" }
                                },
                                "child": {
                                    "type": "box",
                                    "width": 72.0,
                                    "height": 72.0,
                                    "fill": { "type": "solid", "color": "#111827" }
                                }
                            }
                        },
                        {
                            "inset": { "top": 20.0, "right": 0.0, "bottom": 0.0, "left": 140.0 },
                            "node": {
                                "type": "box",
                                "id": "split-semi",
                                "width": 120.0,
                                "height": 100.0,
                                "opacity": 0.5,
                                "fill": { "type": "solid", "color": "#e2e8f0" },
                                "stroke": {
                                    "top": { "weight": 12.0, "color": "#dc2626" },
                                    "right": { "weight": 12.0, "color": "#dc2626" },
                                    "bottom": { "weight": 12.0, "color": "#dc2626" },
                                    "left": { "weight": 12.0, "color": "#dc2626" }
                                },
                                "padding": { "top": 12.0, "right": 12.0, "bottom": 12.0, "left": 12.0 },
                                "child": {
                                    "type": "box",
                                    "id": "split-child",
                                    "width": 60.0,
                                    "height": 40.0,
                                    "fill": { "type": "solid", "color": "#2563eb" }
                                }
                            }
                        },
                        // Moving & resizing `clip: true -> true` stroked box with unmatched interior `text`.
                        // Page A: [20..140, 140..200] (120x60, r=28, stroke=4).
                        {
                            "inset": { "top": 140.0, "right": 0.0, "bottom": 0.0, "left": 20.0 },
                            "node": {
                                "type": "box",
                                "id": "moving-text-clip",
                                "width": 120.0,
                                "height": 60.0,
                                "radius": 28.0,
                                "clip": true,
                                "fill": { "type": "solid", "color": "#f1f5f9" },
                                "stroke": {
                                    "top": { "weight": 4.0, "color": "#dc2626" },
                                    "right": { "weight": 4.0, "color": "#dc2626" },
                                    "bottom": { "weight": 4.0, "color": "#dc2626" },
                                    "left": { "weight": 4.0, "color": "#dc2626" }
                                },
                                "child": {
                                    "type": "text",
                                    "id": "moving-text-a",
                                    "textStyle": "bigIntA",
                                    "runs": [{ "type": "text", "text": "MMM" }]
                                }
                            }
                        },
                        // Single-sided unmatched interior: Page A has dark interior, Page B has none -> (Some(ea), None).
                        {
                            "inset": { "top": 270.0, "right": 0.0, "bottom": 0.0, "left": 20.0 },
                            "node": {
                                "type": "box",
                                "id": "single-int-out",
                                "width": 60.0,
                                "height": 40.0,
                                "fill": { "type": "solid", "color": "#ffffff" },
                                "stroke": {
                                    "top": { "weight": 2.0, "color": "#111827" },
                                    "right": { "weight": 2.0, "color": "#111827" },
                                    "bottom": { "weight": 2.0, "color": "#111827" },
                                    "left": { "weight": 2.0, "color": "#111827" }
                                },
                                "child": {
                                    "type": "box",
                                    "width": 56.0,
                                    "height": 36.0,
                                    "fill": { "type": "solid", "color": "#111827" }
                                }
                            }
                        },
                        // Single-sided unmatched interior: Page A has none, Page B has dark interior -> (None, Some(eb)).
                        {
                            "inset": { "top": 270.0, "right": 0.0, "bottom": 0.0, "left": 180.0 },
                            "node": {
                                "type": "box",
                                "id": "single-int-in",
                                "width": 60.0,
                                "height": 40.0,
                                "fill": { "type": "solid", "color": "#ffffff" },
                                "stroke": {
                                    "top": { "weight": 2.0, "color": "#111827" },
                                    "right": { "weight": 2.0, "color": "#111827" },
                                    "bottom": { "weight": 2.0, "color": "#111827" },
                                    "left": { "weight": 2.0, "color": "#111827" }
                                }
                            }
                        }
                    ]
                }
            },
            {
                "type": "page",
                "id": "b",
                "fill": { "type": "solid", "color": "#ffffff" },
                "root": {
                    "type": "layer",
                    "children": [
                        {
                            "inset": { "top": 20.0, "right": 0.0, "bottom": 0.0, "left": 20.0 },
                            "node": {
                                "type": "box",
                                "id": "card-clip",
                                "width": 80.0,
                                "height": 80.0,
                                "radius": 28.0,
                                "clip": false,
                                "fill": { "type": "solid", "color": "#f1f5f9" },
                                "stroke": {
                                    "top": { "weight": 4.0, "color": "#dc2626" },
                                    "right": { "weight": 4.0, "color": "#dc2626" },
                                    "bottom": { "weight": 4.0, "color": "#dc2626" },
                                    "left": { "weight": 4.0, "color": "#dc2626" }
                                },
                                "child": {
                                    "type": "box",
                                    "width": 72.0,
                                    "height": 72.0,
                                    "fill": { "type": "solid", "color": "#111827" }
                                }
                            }
                        },
                        {
                            "inset": { "top": 20.0, "right": 0.0, "bottom": 0.0, "left": 140.0 },
                            "node": {
                                "type": "box",
                                "id": "split-semi",
                                "width": 120.0,
                                "height": 100.0,
                                "opacity": 0.5,
                                "fill": { "type": "solid", "color": "#e2e8f0" },
                                "stroke": {
                                    "top": { "weight": 12.0, "color": "#dc2626" },
                                    "right": { "weight": 12.0, "color": "#dc2626" },
                                    "bottom": { "weight": 12.0, "color": "#dc2626" },
                                    "left": { "weight": 12.0, "color": "#dc2626" }
                                },
                                "padding": { "top": 12.0, "right": 12.0, "bottom": 12.0, "left": 12.0 },
                                "child": {
                                    "type": "box",
                                    "id": "split-child",
                                    "width": 60.0,
                                    "height": 40.0,
                                    "fill": { "type": "solid", "color": "#2563eb" }
                                }
                            }
                        },
                        // Page B: [120..320, 160..260] (200x100, r=44, stroke=12).
                        // Midpoint rect_p = [70..230, 150..230] (160x80, r_p=36, stroke_p=8).
                        {
                            "inset": { "top": 160.0, "right": 0.0, "bottom": 0.0, "left": 120.0 },
                            "node": {
                                "type": "box",
                                "id": "moving-text-clip",
                                "width": 200.0,
                                "height": 100.0,
                                "radius": 44.0,
                                "clip": true,
                                "fill": { "type": "solid", "color": "#f1f5f9" },
                                "stroke": {
                                    "top": { "weight": 12.0, "color": "#dc2626" },
                                    "right": { "weight": 12.0, "color": "#dc2626" },
                                    "bottom": { "weight": 12.0, "color": "#dc2626" },
                                    "left": { "weight": 12.0, "color": "#dc2626" }
                                },
                                "child": {
                                    "type": "text",
                                    "id": "moving-text-b",
                                    "textStyle": "bigIntB",
                                    "runs": [{ "type": "text", "text": "MMM" }]
                                }
                            }
                        },
                        {
                            "inset": { "top": 270.0, "right": 0.0, "bottom": 0.0, "left": 60.0 },
                            "node": {
                                "type": "box",
                                "id": "single-int-out",
                                "width": 60.0,
                                "height": 40.0,
                                "fill": { "type": "solid", "color": "#ffffff" },
                                "stroke": {
                                    "top": { "weight": 2.0, "color": "#111827" },
                                    "right": { "weight": 2.0, "color": "#111827" },
                                    "bottom": { "weight": 2.0, "color": "#111827" },
                                    "left": { "weight": 2.0, "color": "#111827" }
                                }
                            }
                        },
                        {
                            "inset": { "top": 270.0, "right": 0.0, "bottom": 0.0, "left": 220.0 },
                            "node": {
                                "type": "box",
                                "id": "single-int-in",
                                "width": 60.0,
                                "height": 40.0,
                                "fill": { "type": "solid", "color": "#ffffff" },
                                "stroke": {
                                    "top": { "weight": 2.0, "color": "#111827" },
                                    "right": { "weight": 2.0, "color": "#111827" },
                                    "bottom": { "weight": 2.0, "color": "#111827" },
                                    "left": { "weight": 2.0, "color": "#111827" }
                                },
                                "child": {
                                    "type": "box",
                                    "width": 56.0,
                                    "height": 36.0,
                                    "fill": { "type": "solid", "color": "#111827" }
                                }
                            }
                        }
                    ]
                }
            }
        ]
    });
    let int_compiled = compile(&int_spec.to_string(), &fonts, &images).unwrap();
    assert!(
        !int_compiled.has_errors(),
        "{:?}",
        int_compiled.diagnostics()
    );
    let mut int_sess = int_compiled
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.0 },
        })
        .unwrap();
    let int_from_ov = FrameState {
        overrides: vec![
            TargetOverride {
                transform: Some(Transform2D {
                    translate_y: -18.0,
                    ..Default::default()
                }),
                ..ov(FrameTarget::Node {
                    id: "split-child".to_owned(),
                })
            },
            // Shift unmatched text up-left so stems extend across the top-left rounded corner and
            // directly under the top red stroke on Page A.
            TargetOverride {
                transform: Some(Transform2D {
                    translate_x: -6.0,
                    translate_y: -14.0,
                    ..Default::default()
                }),
                ..ov(FrameTarget::Node {
                    id: "moving-text-a".to_owned(),
                })
            },
        ],
        ..Default::default()
    };
    let int_to_ov = FrameState {
        overrides: vec![
            TargetOverride {
                transform: Some(Transform2D {
                    translate_y: -18.0,
                    ..Default::default()
                }),
                ..ov(FrameTarget::Node {
                    id: "split-child".to_owned(),
                })
            },
            // Shift unmatched text up-left so stems extend across the top-left rounded corner and
            // directly under the top red stroke on Page B.
            TargetOverride {
                transform: Some(Transform2D {
                    translate_x: -14.0,
                    translate_y: -22.0,
                    ..Default::default()
                }),
                ..ov(FrameTarget::Node {
                    id: "moving-text-b".to_owned(),
                })
            },
        ],
        ..Default::default()
    };

    // Warm resting endpoints so cache_stats().0 measures only resting endpoint glyph instances.
    let _i0 = int_sess
        .render_transition(
            &p1(),
            &p2(),
            &morph_spec(0.0, Some(int_from_ov.clone()), Some(int_to_ov.clone())),
        )
        .unwrap();
    let _i100 = int_sess
        .render_transition(
            &p1(),
            &p2(),
            &morph_spec(1.0, Some(int_from_ov.clone()), Some(int_to_ov.clone())),
        )
        .unwrap();
    let int_resting_instances = int_sess.cache_stats().0;

    let i01 = int_sess
        .render_transition(
            &p1(),
            &p2(),
            &morph_spec(0.01, Some(int_from_ov.clone()), Some(int_to_ov.clone())),
        )
        .unwrap();
    let _i25 = int_sess
        .render_transition(
            &p1(),
            &p2(),
            &morph_spec(0.25, Some(int_from_ov.clone()), Some(int_to_ov.clone())),
        )
        .unwrap();
    let i50 = int_sess
        .render_transition(
            &p1(),
            &p2(),
            &morph_spec(0.5, Some(int_from_ov.clone()), Some(int_to_ov.clone())),
        )
        .unwrap();
    let _i75 = int_sess
        .render_transition(
            &p1(),
            &p2(),
            &morph_spec(0.75, Some(int_from_ov.clone()), Some(int_to_ov.clone())),
        )
        .unwrap();
    let i99 = int_sess
        .render_transition(
            &p1(),
            &p2(),
            &morph_spec(0.99, Some(int_from_ov), Some(int_to_ov)),
        )
        .unwrap();

    for frame in [&i01, &i50, &i99] {
        assert_all_opaque(frame);
    }

    // Zero GlyphOutlineCache instance churn across resizing unmatched-interior text frames.
    assert_eq!(
        int_sess.cache_stats().0,
        int_resting_instances,
        "resizing VectorBox unmatched interior text must keep GlyphOutlineCache bounded to resting endpoints"
    );

    // `card-clip` one-sided `clip: true -> false`: dark 72x72 inner child occupies [24..96, 24..96].
    // Corner (25, 25) is strictly inside the child (dx=23, dy=23 from center (48,48) => dist=32.5 > r=28):
    // goes from pure white at p=0.01 -> mid-gray at p=0.5 -> dark `#111827` at p=0.99,
    // while stroke on top edge (60, 22) stays red ABOVE dark interior!
    assert!(px(&i01, 25, 25)[0] > 245);
    assert!((120..=150).contains(&px(&i50, 25, 25)[0]));
    assert!(px(&i99, 25, 25)[0] < 30);
    assert_eq!(px(&i50, 60, 22), [220, 38, 38, 255]);

    // `moving-text-clip` at p=0.5: rect_p = [70..230, 150..230] (160x80), r_p = 36, stroke_p = 8.
    // 1. Translated & scaled dark text ink appears inside BOTH left and right halves of rect_p.
    let left_ink = count_color_in_rect(&i50, 82, 162, 126, 218, |p| {
        p[0] < 100 && p[1] < 100 && p[2] < 100
    });
    let right_ink = count_color_in_rect(&i50, 160, 162, 214, 218, |p| {
        p[0] < 100 && p[1] < 100 && p[2] < 100
    });
    assert!(
        left_ink > 80 && right_ink > 80,
        "moving-text-clip must render translated/scaled interior text across rect_p: left={left_ink}, right={right_ink}"
    );
    // 2. Rounded corners strictly outside r_p=36 (including top-left corner where unclipped 'M'
    //    stems pass through `(74, 154)` / `(76, 158)`) MUST remain pure white `#ffffff` background!
    //    Passing `child_ts` instead of `clip_ts` shifts Endpoint B's clip up-left and leaks ink here.
    let box_region_non_bg =
        count_color_in_rect(&i50, 68, 148, 232, 232, |p| p != [255, 255, 255, 255]);
    // Explicitly scan every pixel in [68..232, 148..232] whose distance outside the rounded rect
    // [70..230, 150..230], r=36 exceeds 2px (strictly outside AA fringe) and assert pure white.
    assert!(box_region_non_bg > 0, "sanity check: box exists in region");
    for y in 148_u32..232 {
        for x in 68_u32..232 {
            let fx = x as f64 + 0.5;
            let fy = y as f64 + 0.5;
            // Signed distance outside rounded rect [70..230, 150..230] with radius 36:
            // inner core rect is [106..194, 186..194].
            let dx = (106.0 - fx).max(0.0).max(fx - 194.0);
            let dy = (186.0 - fy).max(0.0).max(fy - 194.0);
            let dist_outside = dx.hypot(dy) - 36.0;
            if dist_outside > 2.0 {
                assert_eq!(
                    px(&i50, x, y),
                    [255, 255, 255, 255],
                    "moving-text-clip corner pixel ({x}, {y}) outside r_p=36 must stay clipped to pure white"
                );
            }
        }
    }
    // 3. Top red stroke band (y=153, x in 110..190) paints pure red ABOVE dark text ink
    //    that directly touches the underside of the stroke (y in 159..168).
    let under_top_stroke_ink = count_color_in_rect(&i50, 108, 159, 192, 170, |p| {
        p[0] < 100 && p[1] < 100 && p[2] < 100
    });
    assert!(
        under_top_stroke_ink > 40,
        "text stems must reach right beneath top stroke for stroke-above-interior falsifiability (got {under_top_stroke_ink})"
    );
    for x in 110_u32..190 {
        assert_eq!(
            px(&i50, x, 153),
            [220, 38, 38, 255],
            "moving-text-clip top stroke at ({x}, 153) must paint pure red ABOVE interior text"
        );
    }

    // Single-sided unmatched interior boxes:
    // `single-int-out` ((Some(ea), None)): moves [20..80] -> [60..120], dark child fades out smoothly.
    assert!(
        px(&i01, 50, 290)[0] < 30,
        "single-int-out at p=0.01 must stay dark without popping: {:?}",
        px(&i01, 50, 290)
    );
    assert!(
        (120..=150).contains(&px(&i50, 70, 290)[0]),
        "single-int-out at p=0.5 must glide to [40..100] and fade to mid-gray: {:?}",
        px(&i50, 70, 290)
    );
    assert!(
        px(&i99, 90, 290)[0] > 240,
        "single-int-out at p=0.99 must fade cleanly to white: {:?}",
        px(&i99, 90, 290)
    );
    // `single-int-in` ((None, Some(eb))): moves [180..240] -> [220..280], dark child fades in smoothly.
    assert!(
        px(&i01, 210, 290)[0] > 240,
        "single-int-in at p=0.01 must stay near-white without popping: {:?}",
        px(&i01, 210, 290)
    );
    assert!(
        (120..=150).contains(&px(&i50, 230, 290)[0]),
        "single-int-in at p=0.5 must glide to [200..260] and fade to mid-gray: {:?}",
        px(&i50, 230, 290)
    );
    assert!(
        px(&i99, 250, 290)[0] < 30,
        "single-int-in at p=0.99 must reach dark ink cleanly: {:?}",
        px(&i99, 250, 290)
    );

    // `split-semi` at opacity 0.5: on top stroke overlap (190, 28), red stroke paints ABOVE blue child!
    let split_overlap = px(&i50, 190, 28);
    assert!(
        split_overlap[0] > split_overlap[2] + 30,
        "split VectorBox stroke at opacity 0.5 must paint ABOVE matched child, got {split_overlap:?}"
    );
}

#[cfg(feature = "raster")]
#[test]
fn morph_vector_scenario_3_image_aspect_cover_contain_exif_and_svg() {
    let fonts = default_latin_fonts();
    let stripe_png = make_four_stripe_png(80, 40);
    let exif6_jpeg = make_asymmetric_jpeg(JpegColorMode::Rgb, TiffByteOrder::Little, 6);
    let mut images = ImageAssets::new();
    images.insert("stripes", stripe_png);
    images.insert("exif6", exif6_jpeg);
    #[cfg(feature = "svg")]
    images.insert(
        "sharp_svg",
        br##"<svg xmlns="http://www.w3.org/2000/svg" width="80" height="40" viewBox="0 0 80 40">
          <rect x="0" y="0" width="20" height="40" fill="#ff0000"/>
          <rect x="20" y="0" width="20" height="40" fill="#00ff00"/>
          <rect x="40" y="0" width="20" height="40" fill="#0000ff"/>
          <rect x="60" y="0" width="20" height="40" fill="#facc15"/>
        </svg>"##
            .as_slice(),
    );

    let page_a_children = vec![
        // (a) Cover -> Cover with differing slot aspects: 40x40 (draw 80x40) -> 80x20 (draw 80x40).
        json!({
            "inset": { "top": 20.0, "right": 0.0, "bottom": 0.0, "left": 20.0 },
            "node": {
                "type": "box",
                "width": 40.0,
                "height": 40.0,
                "align": "stretch",
                "valign": "stretch",
                "child": { "type": "image", "id": "cover-cover", "key": "stripes", "fit": "cover" }
            }
        }),
        // (b) Cover -> Contain crop expansion: 40x40 Cover (draw 80x40) -> 120x60 Contain (draw 120x60).
        json!({
            "inset": { "top": 90.0, "right": 0.0, "bottom": 0.0, "left": 20.0 },
            "node": {
                "type": "box",
                "width": 40.0,
                "height": 40.0,
                "align": "stretch",
                "valign": "stretch",
                "child": { "type": "image", "id": "cover-contain", "key": "stripes", "fit": "cover" }
            }
        }),
        // (c) EXIF-6 (Rotate90Cw) JPEG morphing size + translation + opacity.
        json!({
            "inset": { "top": 20.0, "right": 0.0, "bottom": 0.0, "left": 160.0 },
            "node": {
                "type": "box",
                "width": 32.0,
                "height": 48.0,
                "align": "stretch",
                "valign": "stretch",
                "child": { "type": "image", "id": "exif-img", "key": "exif6", "fit": "contain" }
            }
        }),
        // (d) Fill -> Fill.
        json!({
            "inset": { "top": 90.0, "right": 0.0, "bottom": 0.0, "left": 160.0 },
            "node": {
                "type": "box",
                "width": 40.0,
                "height": 40.0,
                "align": "stretch",
                "valign": "stretch",
                "child": { "type": "image", "id": "fill-fill", "key": "stripes", "fit": "fill" }
            }
        }),
        #[cfg(feature = "svg")]
        json!({
            "inset": { "top": 170.0, "right": 0.0, "bottom": 0.0, "left": 20.0 },
            "node": {
                "type": "box",
                "width": 20.0,
                "height": 10.0,
                "align": "stretch",
                "valign": "stretch",
                "child": { "type": "image", "id": "svg-upscale", "key": "sharp_svg", "fit": "contain" }
            }
        }),
        #[cfg(feature = "svg")]
        json!({
            "inset": { "top": 170.0, "right": 0.0, "bottom": 0.0, "left": 260.0 },
            "node": {
                "type": "box",
                "width": 40.0,
                "height": 40.0,
                "align": "stretch",
                "valign": "stretch",
                "child": { "type": "image", "id": "svg-cover-contain", "key": "sharp_svg", "fit": "cover" }
            }
        }),
    ];
    let page_b_children = vec![
        json!({
            "inset": { "top": 30.0, "right": 0.0, "bottom": 0.0, "left": 0.0 },
            "node": {
                "type": "box",
                "width": 80.0,
                "height": 20.0,
                "align": "stretch",
                "valign": "stretch",
                "child": { "type": "image", "id": "cover-cover", "key": "stripes", "fit": "cover" }
            }
        }),
        json!({
            "inset": { "top": 80.0, "right": 0.0, "bottom": 0.0, "left": 0.0 },
            "node": {
                "type": "box",
                "width": 120.0,
                "height": 60.0,
                "align": "stretch",
                "valign": "stretch",
                "child": { "type": "image", "id": "cover-contain", "key": "stripes", "fit": "contain" }
            }
        }),
        json!({
            "inset": { "top": 10.0, "right": 0.0, "bottom": 0.0, "left": 200.0 },
            "node": {
                "type": "box",
                "width": 48.0,
                "height": 72.0,
                "align": "stretch",
                "valign": "stretch",
                "child": { "type": "image", "id": "exif-img", "key": "exif6", "fit": "contain" }
            }
        }),
        json!({
            "inset": { "top": 90.0, "right": 0.0, "bottom": 0.0, "left": 160.0 },
            "node": {
                "type": "box",
                "width": 80.0,
                "height": 20.0,
                "align": "stretch",
                "valign": "stretch",
                "child": { "type": "image", "id": "fill-fill", "key": "stripes", "fit": "fill" }
            }
        }),
        #[cfg(feature = "svg")]
        json!({
            "inset": { "top": 170.0, "right": 0.0, "bottom": 0.0, "left": 20.0 },
            "node": {
                "type": "box",
                "width": 220.0,
                "height": 110.0,
                "align": "stretch",
                "valign": "stretch",
                "child": { "type": "image", "id": "svg-upscale", "key": "sharp_svg", "fit": "contain" }
            }
        }),
        #[cfg(feature = "svg")]
        json!({
            "inset": { "top": 170.0, "right": 0.0, "bottom": 0.0, "left": 250.0 },
            "node": {
                "type": "box",
                "width": 80.0,
                "height": 40.0,
                "align": "stretch",
                "valign": "stretch",
                "child": { "type": "image", "id": "svg-cover-contain", "key": "sharp_svg", "fit": "contain" }
            }
        }),
    ];

    let spec = json!({
        "defaultPageSize": { "width": 360.0, "height": 300.0 },
        "themes": base_themes(),
        "defaultTheme": "light",
        "pages": [
            { "type": "page", "id": "a", "fill": { "type": "solid", "color": "#ffffff" }, "root": { "type": "layer", "children": page_a_children } },
            { "type": "page", "id": "b", "fill": { "type": "solid", "color": "#ffffff" }, "root": { "type": "layer", "children": page_b_children } }
        ]
    });
    let compiled = compile(&spec.to_string(), &fonts, &images).unwrap();
    assert!(!compiled.has_errors(), "{:?}", compiled.diagnostics());
    let mut sess = compiled
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.0 },
        })
        .unwrap();

    let from_state = FrameState {
        overrides: vec![TargetOverride {
            opacity: Some(0.5),
            transform: Some(Transform2D {
                translate_x: 10.0,
                ..Default::default()
            }),
            ..ov(FrameTarget::Node {
                id: "exif-img".to_owned(),
            })
        }],
        ..Default::default()
    };

    let f0 = sess
        .render_transition(
            &p1(),
            &p2(),
            &morph_spec(0.0, Some(from_state.clone()), None),
        )
        .unwrap();
    let f01 = sess
        .render_transition(
            &p1(),
            &p2(),
            &morph_spec(0.01, Some(from_state.clone()), None),
        )
        .unwrap();
    let f50 = sess
        .render_transition(
            &p1(),
            &p2(),
            &morph_spec(0.5, Some(from_state.clone()), None),
        )
        .unwrap();
    let f99 = sess
        .render_transition(
            &p1(),
            &p2(),
            &morph_spec(0.99, Some(from_state.clone()), None),
        )
        .unwrap();
    let f100 = sess
        .render_transition(
            &p1(),
            &p2(),
            &morph_spec(1.0, Some(from_state.clone()), None),
        )
        .unwrap();

    assert_eq!(f0, sess.render_frame(&p1(), Some(&from_state)).unwrap());
    assert_eq!(f100, sess.render_frame(&p2(), None).unwrap());
    for frame in [&f01, &f50, &f99] {
        assert_all_opaque(frame);
    }

    // (a) `cover-cover` at p=0.5: vis_p = [10..70, 25..55] (60x30), draw_p = [0..80, 20..60] (exact 2:1!).
    // Outside vis_p at (5, 40) -> pure white!
    assert_eq!(px(&f50, 5, 40), [255, 255, 255, 255]);
    // Inside vis_p: x=15 falls in red stripe [0..20) of draw_p, x=30 in green [20..40), x=50 in blue [40..60), x=65 in yellow [60..80)!
    assert!(px(&f50, 15, 32)[0] > 220 && px(&f50, 15, 32)[1] < 30);
    assert!(px(&f50, 30, 32)[1] > 220 && px(&f50, 30, 32)[0] < 30);
    assert!(px(&f50, 50, 32)[2] > 220 && px(&f50, 50, 32)[0] < 30);
    assert!(px(&f50, 65, 32)[0] > 220 && px(&f50, 65, 32)[1] > 180 && px(&f50, 65, 32)[2] < 40);

    // (b) `cover-contain` at p=0.5: vis_p = [10..90, 85..135] (80x50), draw_p = [0..100, 85..135] (exact 2:1!).
    // Every pixel strictly inside vis_p [12..88, 87..133] must be non-white (zero empty gaps!).
    let white_gaps = count_color_in_rect(&f50, 12, 87, 88, 133, |p| {
        p[0] > 245 && p[1] > 245 && p[2] > 245
    });
    assert_eq!(
        white_gaps, 0,
        "Cover <-> Contain must never expose empty white gaps inside interpolated vis_p"
    );
    // Red stripe occupies [0..25) of draw_p -> (15, 95) inside vis_p is pure red!
    assert!(px(&f50, 15, 95)[0] > 220 && px(&f50, 15, 95)[1] < 30);
    // Green/blue boundary sits at draw_p center x=50 -> (45, 95) is green, (55, 95) is blue!
    assert!(px(&f50, 45, 95)[1] > 220 && px(&f50, 55, 95)[2] > 220);

    // (c) EXIF-6 JPEG at p=0.5: shifted x_a = 170 -> x_b = 200 (mid x=185, y=15, w=40, h=60),
    // opacity = 0.75. Corner hues match resting EXIF-6 orientation (f100 TL vs TR vs BL vs BR)!
    let ref_tl = px(&f100, 206, 16);
    let ref_br = px(&f100, 242, 76);
    let mid_tl = px(&f50, 191, 21);
    let mid_br = px(&f50, 219, 69);
    // Dominant channel ordering preserved identically at both TL and BR corners!
    let max_ch = |c: [u8; 4]| {
        if c[0] >= c[1] && c[0] >= c[2] {
            0
        } else if c[1] >= c[2] {
            1
        } else {
            2
        }
    };
    assert_eq!(max_ch(mid_tl), max_ch(ref_tl));
    assert_eq!(max_ch(mid_br), max_ch(ref_br));

    // (d) `fill-fill` at p=0.5: interpolated rect [160..220, 90..120] (60x30).
    assert!(px(&f50, 168, 98)[0] > 220);
    assert_eq!(px(&f50, 168, 125), [255, 255, 255, 255]);

    // (e) Whole-SVG vector sharpness at p=0.5 (`svg-upscale`: 20x10 -> 220x110 => exact 120x60 at p=0.5!).
    // Stripes split cleanly at x = 20 + 30 = 50, x = 20 + 60 = 80, x = 20 + 90 = 110.
    // Re-rasterizing `usvg::Tree` at 120x60 produces a razor-sharp 1px transition at x=49 (pure red) -> x=50 (pure green)!
    // (Upscaling a 20x10 resting pixmap would smear a 6px-wide blurry red/green ramp across x=47..53!)
    #[cfg(feature = "svg")]
    {
        assert_eq!(
            px(&f50, 49, 200),
            [255, 0, 0, 255],
            "whole-SVG VectorImage upscale must stay razor-sharp right up to stripe boundary x=49"
        );
        assert_eq!(
            px(&f50, 50, 200),
            [0, 255, 0, 255],
            "whole-SVG VectorImage upscale must stay razor-sharp immediately after boundary x=50"
        );
        assert_eq!(px(&f50, 79, 200), [0, 255, 0, 255]);
        assert_eq!(px(&f50, 80, 200), [0, 0, 255, 255]);

        // `svg-cover-contain` at p=0.5: vis_p = [255..315, 170..210] (60x40), draw_p = [245..325, 170..210] (80x40).
        // Zero white gaps inside vis_p, crisp stripe at center x=285!
        let svg_gaps = count_color_in_rect(&f50, 257, 172, 313, 208, |p| {
            p[0] > 245 && p[1] > 245 && p[2] > 245
        });
        assert_eq!(svg_gaps, 0);
        assert_eq!(px(&f50, 284, 190), [0, 255, 0, 255]);
        assert_eq!(px(&f50, 285, 190), [0, 0, 255, 255]);
        assert_eq!(px(&f50, 250, 190), [255, 255, 255, 255]);
    }
}

#[cfg(feature = "raster")]
#[test]
fn morph_vector_scenario_4_text_direct_motion_color_link_spans_and_cache() {
    let fonts = default_latin_fonts();
    let images = ImageAssets::new();
    let mut themes = base_themes();
    themes["light"]["textStyles"]["linkBody"] = json!({
        "fontRole": "sans",
        "size": 16.0,
        "weight": 400,
        "leading": 20.0,
        "color": "#ff0000",
        "linkColor": "#ff0000",
        "linkUnderline": true
    });
    themes["light"]["textStyles"]["linkBodyB"] = json!({
        "fontRole": "sans",
        "size": 16.0,
        "weight": 400,
        "leading": 28.0,
        "color": "#0000ff",
        "linkColor": "#0000ff",
        "linkUnderline": true
    });

    // Multi-word link with 6 trailing spaces clipped by `line.link_spans`, moving vertically by 2pt
    // (subpixel progression) and changing alignment `start -> end` and color `#ff0000 -> #0000ff`.
    let spec = json!({
        "defaultPageSize": { "width": 320.0, "height": 180.0 },
        "themes": themes,
        "defaultTheme": "light",
        "pages": [
            {
                "type": "page",
                "id": "a",
                "fill": { "type": "solid", "color": "#ffffff" },
                "root": {
                    "type": "layer",
                    "children": [
                        {
                            "inset": { "top": 20.0, "right": 0.0, "bottom": 0.0, "left": 20.0 },
                            "node": {
                                "type": "box",
                                "width": 260.0,
                                "height": 40.0,
                                "child": {
                                    "type": "text",
                                    "id": "subpixel-txt",
                                    "textStyle": "linkBody",
                                    "align": "start",
                                    "runs": [{ "type": "text", "text": "MMMMMM" }]
                                }
                            }
                        },
                        {
                            "inset": { "top": 80.0, "right": 0.0, "bottom": 0.0, "left": 20.0 },
                            "node": {
                                "type": "box",
                                "width": 64.0,
                                "height": 72.0,
                                "align": "stretch",
                                "child": {
                                    "type": "text",
                                    "id": "link-txt",
                                    "textStyle": "linkBody",
                                    "align": "start",
                                    "runs": [{
                                        "type": "link",
                                        "href": "https://example.com",
                                        "runs": [{ "type": "text", "text": "Go      Next" }]
                                    }]
                                }
                            }
                        }
                    ]
                }
            },
            {
                "type": "page",
                "id": "b",
                "fill": { "type": "solid", "color": "#ffffff" },
                "root": {
                    "type": "layer",
                    "children": [
                        {
                            "inset": { "top": 22.0, "right": 0.0, "bottom": 0.0, "left": 20.0 },
                            "node": {
                                "type": "box",
                                "width": 260.0,
                                "height": 40.0,
                                "child": {
                                    "type": "text",
                                    "id": "subpixel-txt",
                                    "textStyle": "linkBodyB",
                                    "align": "start",
                                    "runs": [{ "type": "text", "text": "MMMMMM" }]
                                }
                            }
                        },
                        {
                            "inset": { "top": 80.0, "right": 0.0, "bottom": 0.0, "left": 20.0 },
                            "node": {
                                "type": "box",
                                "width": 64.0,
                                "height": 72.0,
                                "align": "stretch",
                                "child": {
                                    "type": "text",
                                    "id": "link-txt",
                                    "textStyle": "linkBodyB",
                                    "align": "end",
                                    "runs": [{
                                        "type": "link",
                                        "href": "https://example.com",
                                        "runs": [{ "type": "text", "text": "Go      Next" }]
                                    }]
                                }
                            }
                        }
                    ]
                }
            }
        ]
    });

    let compiled = compile(&spec.to_string(), &fonts, &images).unwrap();
    assert!(!compiled.has_errors(), "{:?}", compiled.diagnostics());
    let mut sess = compiled
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.0 },
        })
        .unwrap();

    // Warm endpoint glyph cache at p=0.0 and p=1.0.
    let _ = sess
        .render_transition(&p1(), &p2(), &morph_spec(0.0, None, None))
        .unwrap();
    let _ = sess
        .render_transition(&p1(), &p2(), &morph_spec(1.0, None, None))
        .unwrap();
    let instances_after_endpoints = sess.cache_stats().0;
    assert!(instances_after_endpoints >= 1);

    let mut centroids = Vec::new();
    for p in [0.01_f32, 0.25, 0.5, 0.75, 0.99] {
        let frame = sess
            .render_transition(&p1(), &p2(), &morph_spec(p, None, None))
            .unwrap();
        assert_all_opaque(&frame);
        centroids.push(ink_vertical_centroid(&frame, 15, 10, 150, 55));

        if (p - 0.5).abs() < 1e-6 {
            // Color at p=0.5 is linear purple (#ff0000 <-> #0000ff): find darkest ink pixel of `subpixel-txt`.
            let mut found_purple = false;
            for y in 20..50 {
                for x in 20..120 {
                    let c = px(&frame, x, y);
                    if c[1] < 40 && (i16::from(c[0]) - i16::from(c[2])).abs() <= 4 && c[0] > 90 {
                        found_purple = true;
                        break;
                    }
                }
            }
            assert!(
                found_purple,
                "VectorTextDirect color interpolation at p=0.5 must produce balanced purple ink"
            );

            // `link-txt` ("Go      Next" wrapped into 2 lines inside 64pt tight box, align start->end):
            // Line 1 ("Go      ") has 6 trailing spaces clipped by `line.link_spans` so ONLY "Go" (~21pt wide)
            // is underlined, NOT the trailing spaces (~42pt)! At p=0.5 it sits horizontally centered in [20..84]
            // (~[41..63]), with zero underline pixels extending past x=66 (which unclipped spaces would reach to ~85)!
            let mut ul_min_x = u32::MAX;
            let mut ul_max_x = 0_u32;
            for y in 97..104 {
                for x in 15..95 {
                    let c = px(&frame, x, y);
                    if c[1] < 230 {
                        ul_min_x = ul_min_x.min(x);
                        ul_max_x = ul_max_x.max(x);
                    }
                }
            }
            assert!(
                ul_max_x > ul_min_x,
                "expected visible link underline on wrapped line 1 at p=0.5"
            );
            assert!(
                ul_min_x >= 36 && ul_max_x - ul_min_x <= 26,
                "link_spans clipping must align and clip underline strictly to visible \"Go\" without trailing spaces (span={ul_min_x}..{ul_max_x})"
            );
        }
    }

    // Strictly monotonic vertical centroid across 2pt subpixel travel (rules out 1px stair-stepping!).
    for w in centroids.windows(2) {
        assert!(
            w[1] > w[0] + 0.05,
            "VectorTextDirect vertical motion must advance monotonically without stair-stepping: {centroids:?}"
        );
    }

    // Zero GlyphOutlineCache instance churn across intermediate frames!
    assert_eq!(
        sess.cache_stats().0,
        instances_after_endpoints,
        "VectorTextDirect must not create new GlyphOutlineCache instances across 0 < p < 1"
    );

    // Also verify active CameraSpec zoom adds ZERO new GlyphOutlineCache instances!
    let cam_from = FrameState {
        camera: Some(CameraSpec {
            rect: CameraRect {
                x: 0.0,
                y: 0.0,
                width: 160.0,
                height: 90.0,
            },
        }),
        ..Default::default()
    };
    for p in [0.2_f32, 0.5, 0.8] {
        let frame = sess
            .render_transition(&p1(), &p2(), &morph_spec(p, Some(cam_from.clone()), None))
            .unwrap();
        assert_all_opaque(&frame);
    }
    assert_eq!(
        sess.cache_stats().0,
        instances_after_endpoints,
        "VectorTextDirect under optical-dolly CameraSpec zoom must still add zero GlyphOutlineCache instances"
    );
}

#[cfg(feature = "raster")]
#[test]
fn morph_vector_scenario_5_text_crossfade_opsz_wrap_rtl_empty_and_cache() {
    use crate::fonts::FontSet;
    use crate::test_support::font_fixtures::{
        build_format4_cmap, build_sfnt, build_utf16_name_table, read_sfnt_tables,
        strip_variation_tables,
    };

    let mut fonts: FontSet = default_latin_fonts();
    // Register synthetic Arabic RTL font so we test `is_rtl: true` physical alignment end-to-end.
    let (version, mut tables) = read_sfnt_tables(f10_fonts::DEFAULT_LATIN_FONTS[2].bytes);
    strip_variation_tables(&mut tables);
    tables.retain(|(tag, _)| tag != b"name" && tag != b"cmap");
    tables.push((
        *b"name",
        build_utf16_name_table("Test RTL", "Regular", "TestRTL-Regular"),
    ));
    tables.push((
        *b"cmap",
        build_format4_cmap(&[(0x0020, 3), (0x0627, 4), (0x0628, 5), (0x062A, 6)]),
    ));
    fonts.register(build_sfnt(version, tables)).unwrap();

    let images = ImageAssets::new();
    let mut themes = base_themes();
    themes["light"]["fonts"]["serif"] = json!(["Newsreader"]);
    themes["light"]["fonts"]["rtl"] = json!(["Test RTL"]);
    themes["light"]["textStyles"]["nrSmall"] = json!({
        "fontRole": "serif",
        "size": 14.0,
        "weight": 400,
        "leading": 18.0,
        "color": "#111827"
    });
    themes["light"]["textStyles"]["nrLarge"] = json!({
        "fontRole": "serif",
        "size": 36.0,
        "weight": 700,
        "leading": 42.0,
        "color": "#111827"
    });
    themes["light"]["textStyles"]["wrapStyle"] = json!({
        "fontRole": "sans",
        "size": 14.0,
        "weight": 700,
        "leading": 18.0,
        "color": "#111827"
    });
    themes["light"]["textStyles"]["rtlSmall"] = json!({
        "fontRole": "rtl",
        "size": 14.0,
        "weight": 400,
        "leading": 18.0,
        "color": "#111827"
    });
    themes["light"]["textStyles"]["rtlLarge"] = json!({
        "fontRole": "rtl",
        "size": 24.0,
        "weight": 400,
        "leading": 28.0,
        "color": "#111827"
    });

    let spec = json!({
        "defaultPageSize": { "width": 360.0, "height": 260.0 },
        "themes": themes,
        "defaultTheme": "light",
        "pages": [
            {
                "type": "page",
                "id": "a",
                "fill": { "type": "solid", "color": "#00ff00" },
                "root": {
                    "type": "layer",
                    "children": [
                        // (a) Newsreader opsz 14pt -> 36pt bold.
                        {
                            "inset": { "top": 12.0, "right": 0.0, "bottom": 0.0, "left": 20.0 },
                            "node": {
                                "type": "box",
                                "width": 200.0,
                                "height": 48.0,
                                "child": {
                                    "type": "text",
                                    "id": "opsz-heading",
                                    "textStyle": "nrSmall",
                                    "align": "start",
                                    "runs": [{ "type": "text", "text": "MM" }]
                                }
                            }
                        },
                        // (c) 1-line -> 2-line wrap at identical 14pt font size (scale stays 1.0!).
                        {
                            "inset": { "top": 70.0, "right": 0.0, "bottom": 0.0, "left": 20.0 },
                            "node": {
                                "type": "box",
                                "width": 180.0,
                                "height": 44.0,
                                "child": {
                                    "type": "text",
                                    "id": "wrap-txt",
                                    "textStyle": "wrapStyle",
                                    "align": "start",
                                    "runs": [{ "type": "text", "text": "Alpha Beta" }]
                                }
                            }
                        },
                        // (d) RTL Start-aligned (physical Right) text growing 14pt -> 24pt.
                        {
                            "inset": { "top": 130.0, "right": 0.0, "bottom": 0.0, "left": 180.0 },
                            "node": {
                                "type": "box",
                                "width": 140.0,
                                "height": 40.0,
                                "align": "stretch",
                                "child": {
                                    "type": "text",
                                    "id": "rtl-txt",
                                    "textStyle": "rtlSmall",
                                    "align": "start",
                                    "runs": [{ "type": "text", "text": "\u{0627}\u{0628}\u{062A}" }]
                                }
                            }
                        },
                        // (e1) Stretched empty `""` -> `"Hello"` in positive-sized stretched box (`lines = []`, `ink = None`!).
                        {
                            "inset": { "top": 180.0, "right": 0.0, "bottom": 0.0, "left": 20.0 },
                            "node": {
                                "type": "box",
                                "width": 120.0,
                                "height": 28.0,
                                "align": "stretch",
                                "valign": "stretch",
                                "child": {
                                    "type": "text",
                                    "id": "empty-stretched",
                                    "textStyle": "wrapStyle",
                                    "align": "center",
                                    "runs": [{ "type": "text", "text": "" }]
                                }
                            }
                        },
                        // (e1b) Stretched whitespace-only `"   "` -> `"World"` in stretched stack.
                        {
                            "inset": { "top": 180.0, "right": 0.0, "bottom": 0.0, "left": 180.0 },
                            "node": {
                                "type": "box",
                                "width": 120.0,
                                "height": 28.0,
                                "align": "stretch",
                                "child": {
                                    "type": "stack",
                                    "align": "stretch",
                                    "children": [{
                                        "node": {
                                            "type": "text",
                                            "id": "ws-stretched",
                                            "textStyle": "wrapStyle",
                                            "align": "center",
                                            "runs": [{ "type": "text", "text": "   " }]
                                        }
                                    }]
                                }
                            }
                        },
                        // (e2) Loose empty `""` -> `"Hi"` (culls cleanly via hidden_by_geometry).
                        {
                            "inset": { "top": 220.0, "right": 0.0, "bottom": 0.0, "left": 20.0 },
                            "node": {
                                "type": "text",
                                "id": "empty-loose",
                                "textStyle": "wrapStyle",
                                "runs": [{ "type": "text", "text": "" }]
                            }
                        }
                    ]
                }
            },
            {
                "type": "page",
                "id": "b",
                "fill": { "type": "solid", "color": "#00ff00" },
                "root": {
                    "type": "layer",
                    "children": [
                        {
                            "inset": { "top": 12.0, "right": 0.0, "bottom": 0.0, "left": 20.0 },
                            "node": {
                                "type": "box",
                                "width": 200.0,
                                "height": 48.0,
                                "child": {
                                    "type": "text",
                                    "id": "opsz-heading",
                                    "textStyle": "nrLarge",
                                    "align": "start",
                                    "runs": [{ "type": "text", "text": "MM" }]
                                }
                            }
                        },
                        {
                            "inset": { "top": 70.0, "right": 0.0, "bottom": 0.0, "left": 20.0 },
                            "node": {
                                "type": "box",
                                "width": 56.0,
                                "height": 44.0,
                                "child": {
                                    "type": "text",
                                    "id": "wrap-txt",
                                    "textStyle": "wrapStyle",
                                    "align": "start",
                                    "runs": [{ "type": "text", "text": "Alpha Beta" }]
                                }
                            }
                        },
                        {
                            "inset": { "top": 130.0, "right": 0.0, "bottom": 0.0, "left": 180.0 },
                            "node": {
                                "type": "box",
                                "width": 140.0,
                                "height": 40.0,
                                "align": "stretch",
                                "child": {
                                    "type": "text",
                                    "id": "rtl-txt",
                                    "textStyle": "rtlLarge",
                                    "align": "start",
                                    "runs": [{ "type": "text", "text": "\u{0627}\u{0628}\u{062A}\u{0627}\u{0628}" }]
                                }
                            }
                        },
                        {
                            "inset": { "top": 180.0, "right": 0.0, "bottom": 0.0, "left": 20.0 },
                            "node": {
                                "type": "box",
                                "width": 120.0,
                                "height": 28.0,
                                "align": "stretch",
                                "valign": "stretch",
                                "child": {
                                    "type": "text",
                                    "id": "empty-stretched",
                                    "textStyle": "wrapStyle",
                                    "align": "center",
                                    "runs": [{ "type": "text", "text": "Hello" }]
                                }
                            }
                        },
                        {
                            "inset": { "top": 180.0, "right": 0.0, "bottom": 0.0, "left": 180.0 },
                            "node": {
                                "type": "box",
                                "width": 120.0,
                                "height": 28.0,
                                "align": "stretch",
                                "child": {
                                    "type": "stack",
                                    "align": "stretch",
                                    "children": [{
                                        "node": {
                                            "type": "text",
                                            "id": "ws-stretched",
                                            "textStyle": "wrapStyle",
                                            "align": "center",
                                            "runs": [{ "type": "text", "text": "World" }]
                                        }
                                    }]
                                }
                            }
                        },
                        {
                            "inset": { "top": 220.0, "right": 0.0, "bottom": 0.0, "left": 20.0 },
                            "node": {
                                "type": "text",
                                "id": "empty-loose",
                                "textStyle": "wrapStyle",
                                "runs": [{ "type": "text", "text": "Hi" }]
                            }
                        }
                    ]
                }
            }
        ]
    });

    let compiled = compile(&spec.to_string(), &fonts, &images).unwrap();
    assert!(!compiled.has_errors(), "{:?}", compiled.diagnostics());
    let mut sess = compiled
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.0 },
        })
        .unwrap();

    // Warm resting endpoints first so cache_stats().0 reflects resting endpoint instances only.
    let f0 = sess
        .render_transition(&p1(), &p2(), &morph_spec(0.0, None, None))
        .unwrap();
    let f100 = sess
        .render_transition(&p1(), &p2(), &morph_spec(1.0, None, None))
        .unwrap();
    let resting_instances = sess.cache_stats().0;

    let f01 = sess
        .render_transition(&p1(), &p2(), &morph_spec(0.01, None, None))
        .unwrap();
    let f50 = sess
        .render_transition(&p1(), &p2(), &morph_spec(0.5, None, None))
        .unwrap();
    let f99 = sess
        .render_transition(&p1(), &p2(), &morph_spec(0.99, None, None))
        .unwrap();

    for frame in [&f01, &f50, &f99] {
        assert_all_opaque(frame);
    }

    // Zero GlyphOutlineCache instance churn across intermediate frames (Newsreader opsz 14pt -> 36pt!).
    assert_eq!(
        sess.cache_stats().0,
        resting_instances,
        "VectorTextCrossFade must reuse resting endpoint GlyphOutlineCache instances without opsz churn"
    );

    // Smooth convergence at p=0.01 and p=0.99 on Newsreader opsz heading region [15..120, 8..60]:
    let mean_abs_diff = |a: &RasterFrame, b: &RasterFrame, x0: u32, y0: u32, x1: u32, y1: u32| {
        let mut diff = 0_u64;
        let mut n = 0_u64;
        for y in y0..y1 {
            for x in x0..x1 {
                let pa = px(a, x, y);
                let pb = px(b, x, y);
                diff += (i32::from(pa[1]) - i32::from(pb[1])).unsigned_abs() as u64;
                n += 1;
            }
        }
        (diff as f64) / (n as f64)
    };
    let d01 = mean_abs_diff(&f0, &f01, 15, 8, 120, 60);
    let d50_a = mean_abs_diff(&f0, &f50, 15, 8, 120, 60);
    let d99 = mean_abs_diff(&f100, &f99, 15, 8, 120, 60);
    let d50_b = mean_abs_diff(&f100, &f50, 15, 8, 120, 60);
    assert!(
        d01 < 4.0 && d99 < 6.0 && d50_a > d01 * 4.0 && d50_b > d99 * 4.0,
        "Newsreader opsz 14pt->36pt must converge smoothly at p=0.01/0.99 without snap: d01={d01}, d50_a={d50_a}, d99={d99}, d50_b={d50_b}"
    );

    // Overlapping dark ink on `wrap-txt` ("Alpha" at identical 14pt size on both pages) over `#00ff00`:
    // Zero midpoint alpha dip -> solid dark ink pixels (`G <= 30`) exist at p=0.5!
    // AND first-line height stays unscaled (`1.0`), so no ink escapes below y=114!
    let dark_overlap = count_color_in_rect(&f50, 18, 70, 80, 92, |p| p[1] <= 30);
    assert!(
        dark_overlap > 10,
        "overlapping identical-size VectorTextCrossFade strokes must exhibit zero midpoint alpha dip (dark px={dark_overlap})"
    );
    let below_wrap = count_color_in_rect(&f50, 18, 114, 180, 126, |p| p[1] < 245);
    assert_eq!(
        below_wrap, 0,
        "1-line -> 2-line wrap at same font_size must use first_line_h (scale=1.0) without spurious zoom-up"
    );

    // RTL Start-aligned (physical Right): right ink edge stays pinned near x=320 across p=0, 0.5, 1!
    let right_ink_x = |f: &RasterFrame| {
        let mut mx = 0_u32;
        for y in 128..172 {
            for x in 175..325 {
                if px(f, x, y)[1] < 200 {
                    mx = mx.max(x);
                }
            }
        }
        mx
    };
    let rtl_r0 = right_ink_x(&f0);
    let rtl_r50 = right_ink_x(&f50);
    let rtl_r100 = right_ink_x(&f100);
    assert!(rtl_r0 > 300 && rtl_r100 > 300);
    assert!(
        rtl_r50.abs_diff(rtl_r0) <= 2,
        "RTL start-aligned text must pin its physical right ink edge: r0={rtl_r0}, r50={rtl_r50}, r100={rtl_r100}"
    );

    // Stretched `""` -> `"Hello"` AND stretched `"   "` -> `"World"` both fade in monotonically without crashing!
    let ink_score = |f: &RasterFrame, x0: u32, x1: u32| -> u64 {
        let mut s = 0_u64;
        for y in 178..210 {
            for x in x0..x1 {
                s += u64::from(255_u8.saturating_sub(px(f, x, y)[1]));
            }
        }
        s
    };
    let s01 = ink_score(&f01, 20, 140);
    let s50 = ink_score(&f50, 20, 140);
    let s99 = ink_score(&f99, 20, 140);
    assert!(
        s01 < s50 && s50 < s99 && s50 > 500,
        "stretched empty \"\" text must fade in smoothly: s01={s01}, s50={s50}, s99={s99}"
    );
    let ws01 = ink_score(&f01, 180, 300);
    let ws50 = ink_score(&f50, 180, 300);
    let ws99 = ink_score(&f99, 180, 300);
    assert!(
        ws01 < ws50 && ws50 < ws99 && ws50 > 500,
        "stretched whitespace \"   \" text must fade in smoothly: ws01={ws01}, ws50={ws50}, ws99={ws99}"
    );

    // Loose empty `""` -> `"Hi"` (`empty-loose` at [20..80, 220..244]):
    // Culled on from_page via `hidden_by_geometry`, so it enters via unmatched `alpha_b = 0.0`
    // for `p <= 0.35` (zero ink at p=0.01!) and renders dark `"Hi"` ink at p=0.99.
    let loose_01 = count_color_in_rect(&f01, 18, 218, 80, 246, |p| p != [0, 255, 0, 255]);
    assert_eq!(
        loose_01, 0,
        "empty-loose must be culled on from_page and have zero ink at p=0.01 (got {loose_01} non-bg px)"
    );
    let loose_99_dark = count_color_in_rect(&f99, 18, 218, 80, 246, |p| p[1] <= 40);
    assert!(
        loose_99_dark > 20,
        "empty-loose must render dark \"Hi\" ink at p=0.99 (got {loose_99_dark} dark px)"
    );
}

#[cfg(feature = "raster")]
#[test]
fn morph_vector_scenario_6_rule_direct_diagonal_rotation_and_crossfade() {
    let fonts = default_latin_fonts();
    let images = ImageAssets::new();

    let spec = json!({
        "defaultPageSize": { "width": 360.0, "height": 240.0 },
        "themes": base_themes(),
        "defaultTheme": "light",
        "pages": [
            {
                "type": "page",
                "id": "a",
                "fill": { "type": "solid", "color": "#00ff00" },
                "root": {
                    "type": "layer",
                    "children": [
                        // (a) Horizontal arrowed rule resizing + weight 2 -> 10 + color #ff0000 -> #0000ff.
                        {
                            "inset": { "top": 15.0, "right": 0.0, "bottom": 0.0, "left": 20.0 },
                            "node": {
                                "type": "box",
                                "width": 120.0,
                                "height": 30.0,
                                "align": "stretch",
                                "valign": "center",
                                "child": {
                                    "type": "rule",
                                    "id": "h-arrow",
                                    "direction": "horizontal",
                                    "weight": 2.0,
                                    "color": "#ff0000",
                                    "startArrow": "triangle",
                                    "endArrow": "triangle"
                                }
                            }
                        },
                        // (b) Horizontal -> Vertical direction rotation with triangle endArrow.
                        //     Segment A: (40, 70) -> (180, 70); Segment B: (40, 70) -> (40, 210).
                        //     Midpoint at p=0.5: crisp 45-deg diagonal (40, 70) -> (110, 140)!
                        {
                            "inset": { "top": 60.0, "right": 0.0, "bottom": 0.0, "left": 40.0 },
                            "node": {
                                "type": "box",
                                "width": 140.0,
                                "height": 20.0,
                                "align": "stretch",
                                "valign": "center",
                                "child": {
                                    "type": "rule",
                                    "id": "rot-rule",
                                    "direction": "horizontal",
                                    "weight": 6.0,
                                    "color": "#111827",
                                    "endArrow": "triangle"
                                }
                            }
                        },
                        // (c) Mismatched style (Solid <-> Dashed) & arrow (None <-> Triangle) over `#00ff00`.
                        {
                            "inset": { "top": 68.0, "right": 0.0, "bottom": 0.0, "left": 210.0 },
                            "node": {
                                "type": "box",
                                "width": 120.0,
                                "height": 20.0,
                                "align": "stretch",
                                "valign": "center",
                                "child": {
                                    "type": "rule",
                                    "id": "xfade-rule",
                                    "direction": "horizontal",
                                    "weight": 6.0,
                                    "color": "#ff0000",
                                    "style": "solid",
                                    "endArrow": "none"
                                }
                            }
                        },
                        // (d) Partial stroke_reveal fallback rule.
                        {
                            "inset": { "top": 150.0, "right": 0.0, "bottom": 0.0, "left": 210.0 },
                            "node": {
                                "type": "box",
                                "width": 120.0,
                                "height": 12.0,
                                "align": "stretch",
                                "valign": "center",
                                "child": {
                                    "type": "rule",
                                    "id": "reveal-rule",
                                    "direction": "horizontal",
                                    "weight": 6.0,
                                    "color": "#2563eb"
                                }
                            }
                        }
                    ]
                }
            },
            {
                "type": "page",
                "id": "b",
                "fill": { "type": "solid", "color": "#00ff00" },
                "root": {
                    "type": "layer",
                    "children": [
                        {
                            "inset": { "top": 15.0, "right": 0.0, "bottom": 0.0, "left": 20.0 },
                            "node": {
                                "type": "box",
                                "width": 240.0,
                                "height": 30.0,
                                "align": "stretch",
                                "valign": "center",
                                "child": {
                                    "type": "rule",
                                    "id": "h-arrow",
                                    "direction": "horizontal",
                                    "weight": 10.0,
                                    "color": "#0000ff",
                                    "startArrow": "triangle",
                                    "endArrow": "triangle"
                                }
                            }
                        },
                        {
                            "inset": { "top": 70.0, "right": 0.0, "bottom": 0.0, "left": 30.0 },
                            "node": {
                                "type": "box",
                                "width": 20.0,
                                "height": 140.0,
                                "align": "center",
                                "valign": "stretch",
                                "child": {
                                    "type": "rule",
                                    "id": "rot-rule",
                                    "direction": "vertical",
                                    "weight": 6.0,
                                    "color": "#111827",
                                    "endArrow": "triangle"
                                }
                            }
                        },
                        {
                            "inset": { "top": 68.0, "right": 0.0, "bottom": 0.0, "left": 210.0 },
                            "node": {
                                "type": "box",
                                "width": 120.0,
                                "height": 20.0,
                                "align": "stretch",
                                "valign": "center",
                                "child": {
                                    "type": "rule",
                                    "id": "xfade-rule",
                                    "direction": "horizontal",
                                    "weight": 6.0,
                                    "color": "#0000ff",
                                    "style": "dashed",
                                    "endArrow": "triangle"
                                }
                            }
                        },
                        {
                            "inset": { "top": 150.0, "right": 0.0, "bottom": 0.0, "left": 210.0 },
                            "node": {
                                "type": "box",
                                "width": 120.0,
                                "height": 12.0,
                                "align": "stretch",
                                "valign": "center",
                                "child": {
                                    "type": "rule",
                                    "id": "reveal-rule",
                                    "direction": "horizontal",
                                    "weight": 6.0,
                                    "color": "#2563eb"
                                }
                            }
                        }
                    ]
                }
            }
        ]
    });

    let compiled = compile(&spec.to_string(), &fonts, &images).unwrap();
    assert!(!compiled.has_errors(), "{:?}", compiled.diagnostics());
    let mut sess = compiled
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.0 },
        })
        .unwrap();

    let from_sr = FrameState {
        overrides: vec![TargetOverride {
            stroke_reveal: Some(stroke_rev(0.5)),
            ..ov(FrameTarget::Node {
                id: "reveal-rule".to_owned(),
            })
        }],
        ..Default::default()
    };

    let f01 = sess
        .render_transition(&p1(), &p2(), &morph_spec(0.01, Some(from_sr.clone()), None))
        .unwrap();
    let f50 = sess
        .render_transition(&p1(), &p2(), &morph_spec(0.5, Some(from_sr.clone()), None))
        .unwrap();
    let f99 = sess
        .render_transition(&p1(), &p2(), &morph_spec(0.99, Some(from_sr), None))
        .unwrap();
    for f in [&f01, &f50, &f99] {
        assert_all_opaque(f);
    }

    // (a) `h-arrow` at p=0.5: x=20..200, y=30, weight=6pt, color=[128, 0, 128, 255].
    // Mid-shaft (110, 30) is solid purple; y=27..33 is 6pt thick; y=25 & y=35 are pure green `#00ff00`!
    assert_eq!(px(&f50, 110, 30), [128, 0, 128, 255]);
    assert_eq!(px(&f50, 110, 25), [0, 255, 0, 255]);
    assert_eq!(px(&f50, 110, 35), [0, 255, 0, 255]);
    // End triangle arrowhead tip at (200, 30): base at x ~= 182 is wider than shaft (`y=24` & `y=36` are purple!).
    assert_eq!(
        px(&f50, 184, 24),
        [128, 0, 128, 255],
        "triangle arrowhead base must protrude symmetrically above shaft"
    );
    assert_eq!(px(&f50, 184, 36), [128, 0, 128, 255]);

    // (b) `rot-rule` at p=0.5: crisp 45-deg diagonal (40, 70) -> (110, 140)!
    // On diagonal midpoint (75, 105): exact `#111827`!
    assert_eq!(px(&f50, 75, 105), [17, 24, 39, 255]);
    // Off diagonal on resting horizontal/vertical paths (110, 70) & (40, 140): pure green `#00ff00`!
    assert_eq!(
        px(&f50, 110, 70),
        [0, 255, 0, 255],
        "Horizontal -> Vertical VectorRule must rotate as a diagonal (not ghost-blend H and V)"
    );
    assert_eq!(px(&f50, 40, 140), [0, 255, 0, 255]);
    // 45-deg arrowhead near tip (110, 140): base corner at ~13pt back along (-1,-1)/sqrt2 + 7pt perp -> unclipped dark pixels!
    let arrow_ink = count_color_in_rect(&f50, 92, 122, 112, 142, |p| p[1] < 50);
    assert!(
        arrow_ink > 60,
        "45-degree rotated arrowhead must render crisply without clipping, got {arrow_ink} dark px"
    );

    // (c) `xfade-rule` (Solid red <-> Dashed blue + None <-> Triangle) at p=0.5 over `#00ff00`:
    // First dash covers x=210..234 -> (220, 78) overlaps both solid and dash -> ZERO green bleed!
    assert_eq!(
        px(&f50, 220, 78),
        [128, 0, 128, 255],
        "mismatched VectorRule cross-fade must exhibit zero midpoint alpha dip on overlapping shaft"
    );
    // Arrowhead wing above shaft at (315, 72): 50% blue over green -> [0, 127..=128, 127..=128, 255].
    let wing = px(&f50, 315, 72);
    assert!(
        wing[2] > 110 && wing[0] < 10,
        "mismatched arrow cross-fade must fade undistorted arrowhead at tip, got {wing:?}"
    );

    // (d) `reveal-rule` with partial stroke_reveal=0.5 converges smoothly on right half (300, 156).
    assert!(px(&f01, 300, 156)[2] < 15);
    assert!(px(&f50, 300, 156)[2] > 100 && px(&f50, 300, 156)[2] < 150);
    assert!(px(&f99, 300, 156)[2] > 220);
}

#[cfg(feature = "raster")]
#[test]
fn morph_vector_scenario_7_clip_container_continuity() {
    let fonts = default_latin_fonts();
    let images = ImageAssets::new();
    let mut themes = base_themes();
    themes["light"]["tableStyles"]["solidTbl"] = json!({
        "cellPadding": { "top": 4.0, "right": 4.0, "bottom": 4.0, "left": 4.0 },
        "headerPadding": { "top": 4.0, "right": 4.0, "bottom": 4.0, "left": 4.0 },
        "valign": "center",
        "textStyle": "body",
        "headerTextStyle": "body",
        "sectionTextStyle": "body",
        "subtotalTextStyle": "body",
        "totalTextStyle": "body",
        "baseFill": { "type": "solid", "color": "#2563eb" },
        "headerFill": { "type": "solid", "color": "#2563eb" },
        "stripeFill": { "type": "solid", "color": "#2563eb" },
        "sectionFill": { "type": "solid", "color": "#2563eb" },
        "subtotalFill": { "type": "solid", "color": "#2563eb" },
        "totalFill": { "type": "solid", "color": "#2563eb" },
        "topRule": { "type": "solid", "weight": 0.5, "color": "#2563eb" },
        "headerBottom": { "type": "solid", "weight": 0.5, "color": "#2563eb" },
        "rowRule": { "type": "solid", "weight": 0.5, "color": "#2563eb" },
        "totalTop": { "type": "solid", "weight": 0.5, "color": "#2563eb" },
        "bottomRule": { "type": "solid", "weight": 0.5, "color": "#2563eb" },
        "colRule": { "type": "solid", "weight": 0.5, "color": "#2563eb" }
    });

    let tbl_card = json!({
        "inset": { "top": 130.0, "right": 0.0, "bottom": 0.0, "left": 140.0 },
        "node": {
            "type": "box",
            "id": "tbl-card",
            "width": 120.0,
            "height": 100.0,
            "radius": 20.0,
            "clip": true,
            "child": {
                "type": "table",
                "id": "clipped-tbl",
                "tableStyle": "solidTbl",
                "columns": [{ "width": { "type": "fr", "weight": 1.0 } }],
                "rows": [
                    { "cells": [{ "runs": [{ "type": "text", "text": "R1" }] }] },
                    { "cells": [{ "runs": [{ "type": "text", "text": "R2" }] }] },
                    { "cells": [{ "runs": [{ "type": "text", "text": "R3" }] }] }
                ]
            }
        }
    });

    let page_a = json!({
        "type": "page",
        "id": "a",
        "fill": { "type": "solid", "color": "#ffffff" },
        "root": {
            "type": "layer",
            "children": [
                // (a) Moving & resizing matched rounded stroked card:
                //     Page A: [10..90, 10..90] (80x80, r=20, clip=true, stroke=4), child 72x72.
                {
                    "inset": { "top": 10.0, "right": 0.0, "bottom": 0.0, "left": 10.0 },
                    "node": {
                        "type": "box",
                        "id": "card",
                        "width": 80.0,
                        "height": 80.0,
                        "radius": 20.0,
                        "clip": true,
                        "stroke": {
                            "top": { "weight": 4.0, "color": "#111827" },
                            "right": { "weight": 4.0, "color": "#111827" },
                            "bottom": { "weight": 4.0, "color": "#111827" },
                            "left": { "weight": 4.0, "color": "#111827" }
                        },
                        "child": {
                            "type": "box",
                            "id": "card-fill",
                            "width": 72.0,
                            "height": 72.0,
                            "fill": { "type": "solid", "color": "#dc2626" }
                        }
                    }
                },
                // (b) Contained unmatched `Box(clip: true)` promoting cleanly to page space.
                {
                    "inset": { "top": 10.0, "right": 0.0, "bottom": 0.0, "left": 250.0 },
                    "node": {
                        "type": "box",
                        "width": 80.0,
                        "height": 80.0,
                        "radius": 10.0,
                        "clip": true,
                        "padding": { "top": 18.0, "right": 18.0, "bottom": 18.0, "left": 18.0 },
                        "child": {
                            "type": "box",
                            "id": "contained-box",
                            "width": 40.0,
                            "height": 40.0,
                            "fill": { "type": "solid", "color": "#7c3aed" }
                        }
                    }
                },
                // (c1) One-sided rect-overlap crop: 60x60 clip box at [130..190], child shifted +30pt on from_state
                //      so [190..220] is cropped on Page A and unclipped [160..220] on Page B.
                {
                    "inset": { "top": 10.0, "right": 0.0, "bottom": 0.0, "left": 130.0 },
                    "node": {
                        "type": "box",
                        "width": 60.0,
                        "height": 60.0,
                        "clip": true,
                        "child": {
                            "type": "box",
                            "id": "rect-crop-child",
                            "width": 60.0,
                            "height": 60.0,
                            "fill": { "type": "solid", "color": "#16a34a" }
                        }
                    }
                },
                // (c2) Matched-box `clip: true (r=28) -> false` corner-only crop toggle.
                {
                    "inset": { "top": 130.0, "right": 0.0, "bottom": 0.0, "left": 10.0 },
                    "node": {
                        "type": "box",
                        "id": "toggle-card",
                        "width": 100.0,
                        "height": 100.0,
                        "radius": 28.0,
                        "clip": true,
                        "child": {
                            "type": "box",
                            "id": "toggle-child",
                            "width": 100.0,
                            "height": 100.0,
                            "fill": { "type": "solid", "color": "#f59e0b" }
                        }
                    }
                },
                // (d) Matched Table (ViewTransition) inside matched Box(clip: true, r=20).
                tbl_card.clone(),
                // (e) Nested moving & resizing matched `clip: true` boxes:
                //     Page A: outer [350..440, 110..200] (90x90, r=26), inner [350..420, 110..180] (70x70, r=6).
                {
                    "inset": { "top": 110.0, "right": 0.0, "bottom": 0.0, "left": 350.0 },
                    "node": {
                        "type": "box",
                        "id": "nested-outer",
                        "width": 90.0,
                        "height": 90.0,
                        "radius": 26.0,
                        "clip": true,
                        "child": {
                            "type": "box",
                            "id": "nested-inner",
                            "width": 70.0,
                            "height": 70.0,
                            "radius": 6.0,
                            "clip": true,
                            "child": {
                                "type": "box",
                                "id": "nested-leaf",
                                "width": 70.0,
                                "height": 70.0,
                                "fill": { "type": "solid", "color": "#0284c7" }
                            }
                        }
                    }
                }
            ]
        }
    });
    let page_b = json!({
        "type": "page",
        "id": "b",
        "fill": { "type": "solid", "color": "#ffffff" },
        "root": {
            "type": "layer",
            "children": [
                // (a) Page B: [26..122, 22..118] (96x96, r=36, clip=true, stroke=4), child 88x88.
                //     Midpoint: [18..106, 16..104] (88x88, r_p=28).
                {
                    "inset": { "top": 22.0, "right": 0.0, "bottom": 0.0, "left": 26.0 },
                    "node": {
                        "type": "box",
                        "id": "card",
                        "width": 96.0,
                        "height": 96.0,
                        "radius": 36.0,
                        "clip": true,
                        "stroke": {
                            "top": { "weight": 4.0, "color": "#111827" },
                            "right": { "weight": 4.0, "color": "#111827" },
                            "bottom": { "weight": 4.0, "color": "#111827" },
                            "left": { "weight": 4.0, "color": "#111827" }
                        },
                        "child": {
                            "type": "box",
                            "id": "card-fill",
                            "width": 88.0,
                            "height": 88.0,
                            "fill": { "type": "solid", "color": "#dc2626" }
                        }
                    }
                },
                {
                    "inset": { "top": 40.0, "right": 0.0, "bottom": 0.0, "left": 290.0 },
                    "node": {
                        "type": "box",
                        "id": "contained-box",
                        "width": 40.0,
                        "height": 40.0,
                        "fill": { "type": "solid", "color": "#7c3aed" }
                    }
                },
                {
                    "inset": { "top": 10.0, "right": 0.0, "bottom": 0.0, "left": 160.0 },
                    "node": {
                        "type": "box",
                        "id": "rect-crop-child",
                        "width": 60.0,
                        "height": 60.0,
                        "fill": { "type": "solid", "color": "#16a34a" }
                    }
                },
                {
                    "inset": { "top": 130.0, "right": 0.0, "bottom": 0.0, "left": 10.0 },
                    "node": {
                        "type": "box",
                        "id": "toggle-card",
                        "width": 100.0,
                        "height": 100.0,
                        "radius": 0.0,
                        "clip": false,
                        "child": {
                            "type": "box",
                            "id": "toggle-child",
                            "width": 100.0,
                            "height": 100.0,
                            "fill": { "type": "solid", "color": "#f59e0b" }
                        }
                    }
                },
                tbl_card,
                // (e) Page B: outer [360..470, 130..240] (110x110, r=46), inner [360..450, 130..220] (90x90, r=22).
                //     Midpoint: outer [355..455, 120..220] (100x100, r=36), inner [355..435, 120..200] (80x80, r=14).
                {
                    "inset": { "top": 130.0, "right": 0.0, "bottom": 0.0, "left": 360.0 },
                    "node": {
                        "type": "box",
                        "id": "nested-outer",
                        "width": 110.0,
                        "height": 110.0,
                        "radius": 46.0,
                        "clip": true,
                        "child": {
                            "type": "box",
                            "id": "nested-inner",
                            "width": 90.0,
                            "height": 90.0,
                            "radius": 22.0,
                            "clip": true,
                            "child": {
                                "type": "box",
                                "id": "nested-leaf",
                                "width": 90.0,
                                "height": 90.0,
                                "fill": { "type": "solid", "color": "#0284c7" }
                            }
                        }
                    }
                }
            ]
        }
    });
    let spec = json!({
        "defaultPageSize": { "width": 480.0, "height": 260.0 },
        "themes": themes,
        "defaultTheme": "light",
        "pages": [page_a, page_b]
    });

    let compiled = compile(&spec.to_string(), &fonts, &images).unwrap();
    assert!(!compiled.has_errors(), "{:?}", compiled.diagnostics());
    let mut sess = compiled
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.0 },
        })
        .unwrap();

    // Shift `rect-crop-child` +30pt on Page A so it sits at [160..220] inside the [130..190] clip box,
    // and shift `card-fill` -4pt up/left on both pages so it overlaps the card's 4pt dark top stroke!
    let from_state = FrameState {
        overrides: vec![
            TargetOverride {
                transform: Some(Transform2D {
                    translate_x: 30.0,
                    ..Default::default()
                }),
                ..ov(FrameTarget::Node {
                    id: "rect-crop-child".to_owned(),
                })
            },
            TargetOverride {
                transform: Some(Transform2D {
                    translate_x: -4.0,
                    translate_y: -4.0,
                    ..Default::default()
                }),
                ..ov(FrameTarget::Node {
                    id: "card-fill".to_owned(),
                })
            },
        ],
        ..Default::default()
    };
    let to_state = FrameState {
        overrides: vec![TargetOverride {
            transform: Some(Transform2D {
                translate_x: -4.0,
                translate_y: -4.0,
                ..Default::default()
            }),
            ..ov(FrameTarget::Node {
                id: "card-fill".to_owned(),
            })
        }],
        ..Default::default()
    };

    let f01 = sess
        .render_transition(
            &p1(),
            &p2(),
            &morph_spec(0.01, Some(from_state.clone()), Some(to_state.clone())),
        )
        .unwrap();
    let f50 = sess
        .render_transition(
            &p1(),
            &p2(),
            &morph_spec(0.5, Some(from_state.clone()), Some(to_state.clone())),
        )
        .unwrap();
    let f99 = sess
        .render_transition(
            &p1(),
            &p2(),
            &morph_spec(0.99, Some(from_state), Some(to_state)),
        )
        .unwrap();

    for f in [&f01, &f50, &f99] {
        assert_all_opaque(f);
    }

    // (a) Moving & resizing matched rounded stroked card:
    //     Page A [10..90, 10..90] (r=20) -> Page B [26..122, 22..118] (r=36).
    //     Midpoint [18..106, 16..104] (r_p=28, top-left center (46, 44)):
    //     - Corner (22, 20) is inside card-fill [18..98, 16..96] AND inside Page A's resting r=20,
    //       but strictly outside interpolated r_p=28 (dist=33.94 > 28) -> clipped pure white!
    //     - Just inside r_p (32, 30) and interior (62, 60) are red `#dc2626`.
    //     - Top stroke (62, 18) paints unclipped dark `#111827` ABOVE shifted child!
    assert_eq!(px(&f01, 12, 12), [255, 255, 255, 255]);
    assert_eq!(px(&f01, 100, 100), [255, 255, 255, 255]);
    assert_eq!(px(&f50, 22, 20), [255, 255, 255, 255]);
    assert_eq!(px(&f50, 32, 30), [220, 38, 38, 255]);
    assert_eq!(px(&f50, 62, 60), [220, 38, 38, 255]);
    assert_eq!(px(&f50, 62, 18), [17, 24, 39, 255]);
    assert_eq!(px(&f99, 30, 26), [255, 255, 255, 255]);
    assert_eq!(px(&f99, 105, 100), [220, 38, 38, 255]);

    // (b) Contained one-sided clip promotes cleanly: midpoint [279..319, 34..74] is solid purple at all corners!
    assert_eq!(px(&f50, 281, 36), [124, 58, 237, 255]);
    assert_eq!(px(&f50, 317, 72), [124, 58, 237, 255]);

    // (c1) One-sided rect-overlap crop ([130..190] -> [160..220] on child at [160..220]):
    // At p=0.01: x=195 is still clipped to white (zero pop!);
    // At p=0.5: clip expanded to [145..205] -> x=198 is green, x=212 is clipped white;
    // At p=0.99: x=216 is green (zero edge trim)!
    assert_eq!(px(&f01, 195, 40), [255, 255, 255, 255]);
    assert_eq!(px(&f50, 198, 40), [22, 163, 74, 255]);
    assert_eq!(px(&f50, 212, 40), [255, 255, 255, 255]);
    assert_eq!(px(&f99, 216, 40), [22, 163, 74, 255]);

    // (c2) Matched-box `clip: true (r=28) -> false` corner-only toggle on [10..110, 130..230]:
    // At p=0.01 (r ~= 27.7): corner (12, 132) is clipped white!
    assert_eq!(px(&f01, 12, 132), [255, 255, 255, 255]);
    // At p=0.5 (r = 14): corner (12, 132) is STILL clipped white (dist=16.97 > 14),
    // while (18, 138) is inside (dist=8.49 < 14) -> amber `#f59e0b`!
    assert_eq!(px(&f50, 12, 132), [255, 255, 255, 255]);
    assert_eq!(px(&f50, 18, 138), [245, 158, 11, 255]);
    // At p=0.99 (r ~= 0.28): corner (12, 132) is unclipped amber `#f59e0b`!
    assert_eq!(px(&f99, 12, 132), [245, 158, 11, 255]);

    // (d) Matched Table (ViewTransition) inside matched Box(clip: true, r=20) at [140..260, 130..230]:
    // Top-left corner (142, 132) outside r=20 stays pure white, interior (200, 150) is table blue!
    assert_eq!(px(&f50, 142, 132), [255, 255, 255, 255]);
    assert_eq!(px(&f50, 200, 150), [37, 99, 235, 255]);

    // (e) Nested moving & resizing matched `clip: true` boxes at p=0.5:
    //     outer [355..455, 120..220] (r=36), inner [355..435, 120..200] (r=14), leaf [355..435, 120..200].
    //     - Top-left (363, 128) is strictly INSIDE inner (dist=8.49 < 14) but OUTSIDE outer (dist=39.6 > 36)
    //       -> pure white (proves outer matched clip applies!).
    //     - Bottom-right (433, 198) is strictly INSIDE outer (dist=19.8 < 36) but OUTSIDE inner (dist=16.97 > 14)
    //       -> pure white (proves inner matched clip ALSO applies!).
    //     - Interior (395, 160) and inner-corner (426, 191) are inside BOTH clips -> blue `#0284c7`!
    assert_eq!(px(&f01, 355, 115), [255, 255, 255, 255]);
    assert_eq!(px(&f01, 419, 179), [255, 255, 255, 255]);
    assert_eq!(px(&f50, 363, 128), [255, 255, 255, 255]);
    assert_eq!(px(&f50, 433, 198), [255, 255, 255, 255]);
    assert_eq!(px(&f50, 395, 160), [2, 132, 199, 255]);
    assert_eq!(px(&f50, 426, 191), [2, 132, 199, 255]);
    assert_eq!(px(&f99, 370, 140), [255, 255, 255, 255]);
    assert_eq!(px(&f99, 446, 216), [255, 255, 255, 255]);
    assert_eq!(px(&f99, 405, 175), [2, 132, 199, 255]);
}

#[cfg(feature = "raster")]
#[test]
fn diagram_short_stub_z_elbow_trims_cleanly_across_pdf_static_reveal_and_morph_with_zero_pixel_jump()
 {
    let fonts = default_latin_fonts();
    let images = ImageAssets::new();

    // Two identical pages with a Z-elbow connector whose final horizontal leg (3pt) is shorter
    // than its triangle arrowhead length (6pt at weight 1.0):
    //   `src` right center: (50, 30)
    //   `dst` left center:  (100, 90)
    //   `bend: { type: "offset", value: 47.0 }` -> elbow x = 50 + 47 = 97 -> final horizontal stub
    //   is (97, 90) -> (100, 90) = 3pt (< 6pt arrowhead trim)!
    let make_page = |id: &str| {
        json!({
            "type": "page",
            "id": id,
            "fill": { "type": "solid", "color": "#ffffff" },
            "root": {
                "type": "diagram",
                "id": "diag",
                "child": {
                    "type": "box",
                    "width": 160.0,
                    "height": 120.0,
                    "child": {
                        "type": "layer",
                        "children": [
                            {
                                "inset": { "top": 15.0, "left": 10.0, "right": 0.0, "bottom": 0.0 },
                                "node": {
                                    "type": "box",
                                    "anchor": "src",
                                    "width": 40.0,
                                    "height": 30.0,
                                    "fill": { "type": "solid", "color": "#cbd5e1" }
                                }
                            },
                            {
                                "inset": { "top": 75.0, "left": 100.0, "right": 0.0, "bottom": 0.0 },
                                "node": {
                                    "type": "box",
                                    "anchor": "dst",
                                    "width": 40.0,
                                    "height": 30.0,
                                    "fill": { "type": "solid", "color": "#cbd5e1" }
                                }
                            }
                        ]
                    }
                },
                "connectors": [{
                    "type": "edge",
                    "from": { "anchor": "src", "side": "right" },
                    "to": { "anchor": "dst", "side": "left" },
                    "route": {
                        "type": "elbow",
                        "bend": { "type": "offset", "value": 47.0 }
                    },
                    "stroke": { "weight": 1.0, "color": "#dc2626" },
                    "endArrow": "triangle"
                }]
            }
        })
    };

    let spec = json!({
        "defaultPageSize": { "width": 160.0, "height": 120.0 },
        "themes": base_themes(),
        "defaultTheme": "light",
        "pages": [make_page("p1"), make_page("p2")]
    });

    let compiled = compile(&spec.to_string(), &fonts, &images).unwrap();
    assert!(!compiled.has_errors());
    // PDF emission succeeds cleanly on the same trimmed geometry.
    let pdf_bytes = compiled.emit_pdf().unwrap();
    assert!(pdf_bytes.starts_with(b"%PDF-1.7"));

    let mut sess = compiled
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 2.0 },
        })
        .unwrap();
    let resting = sess.render_frame(&p1(), None).unwrap();
    let reveal_full = sess
        .render_frame(
            &p1(),
            Some(&FrameState {
                overrides: vec![TargetOverride {
                    stroke_reveal: Some(stroke_rev(1.0)),
                    ..ov(FrameTarget::DiagramConnector {
                        id: "diag".to_owned(),
                        index: 0,
                    })
                }],
                ..FrameState::default()
            }),
        )
        .unwrap();
    let morph_001 = sess
        .render_transition(
            &p1(),
            &p2(),
            &TransitionSpec {
                kind: TransitionKind::Morph {
                    exclude: Vec::new(),
                    pairs: Vec::new(),
                },
                progress: 0.001,
                from_state: None,
                to_state: None,
            },
        )
        .unwrap();

    // 1. Resting t=0 vs stroke_reveal=1.0 vs morph t=0.001 must have ZERO differing pixels.
    let diff_reveal = resting
        .pixels()
        .as_chunks::<4>()
        .0
        .iter()
        .zip(reveal_full.pixels().as_chunks::<4>().0.iter())
        .filter(|(a, b)| a != b)
        .count();
    assert_eq!(diff_reveal, 0, "resting vs reveal=1.0 differed");

    let diff_morph = resting
        .pixels()
        .as_chunks::<4>()
        .0
        .iter()
        .zip(morph_001.pixels().as_chunks::<4>().0.iter())
        .filter(|(a, b)| a != b)
        .count();
    assert_eq!(
        diff_morph, 0,
        "identical-page resting t=0 vs morph t=0.001 had {diff_morph} differing pixels"
    );

    // 2. Verify vertical shaft stops cleanly at y = 87pt (2*87 = 174px) rather than continuing
    //    down into the 3pt elbow corner at y = 90pt (180px): at scale=2.0, x=97pt (194px),
    //    the arrowhead base is at x=94pt (188px) with half-width 2.8pt (5.6px -> y in [87.2..92.8pt]
    //    at x=94pt, tapering linearly to y=90pt at x=100pt, so at x=97pt the arrowhead spans only
    //    y in [88.6..91.4pt] -> py in [177.2..182.8px]). At y=87.8pt (py=175px) on x=97pt (px=194px),
    //    old single-vertex trimming drew red shaft right through (194, 176), whereas multi-segment
    //    trimming ends at y=87pt (174px) leaving (194, 176) pure white!
    assert_eq!(
        px(&resting, 194, 176),
        [255, 255, 255, 255],
        "shaft must terminate at y=87pt (174px) and not protrude through (194, 176) into the arrowhead"
    );
    // Shaft above y=87pt (e.g. y=60pt -> py=120px) is solid red, and arrowhead body at (97, 90) -> (194, 180) is red.
    assert!(px(&resting, 194, 120)[0] > 180 && px(&resting, 194, 120)[2] < 80);
    assert!(px(&resting, 194, 180)[0] > 180 && px(&resting, 194, 180)[2] < 80);
}

#[cfg(all(feature = "raster", feature = "svg"))]
#[test]
fn svg_nested_clip_path_unions_cleanly_across_static_animated_embedded_doubly_nested_and_chained() {
    use crate::test_support::image_fixtures::encode_base64;

    let fonts = default_latin_fonts();

    // 1. Single-nested `<clipPath>`: rect [0..60] U (<use href="#r2" clip-path="#inner"> = [20..80]) = [0..80].
    let single_nested_svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="100" viewBox="0 0 100 100">
        <defs>
            <rect id="r2" x="20" y="0" width="60" height="100"/>
            <clipPath id="inner"><rect x="20" y="0" width="60" height="100"/></clipPath>
            <clipPath id="outer">
                <rect x="0" y="0" width="60" height="100"/>
                <use href="#r2" clip-path="url(#inner)"/>
            </clipPath>
        </defs>
        <rect id="target" x="0" y="0" width="100" height="100" fill="#ff0000" clip-path="url(#outer)"/>
    </svg>"##;

    // 2. Embedded `<image href="data:image/svg+xml,...">` wrapping the single-nested SVG.
    let single_b64 = encode_base64(single_nested_svg.as_bytes());
    let embedded_nested_svg = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="100" viewBox="0 0 100 100">
            <g id="wrap"><image width="100" height="100" href="data:image/svg+xml;base64,{single_b64}"/></g>
        </svg>"##
    );

    // 3. `usvg`-valid doubly-nested clip fixture:
    //    `r3` ([20..80] clipped by `c3` [30..80] => [30..80]) referenced by `<use href="#r3" clip-path="#c2">`
    //    (`c2` [25..75] => [30..75]), inside `c1` alongside `<rect x="0..40"/>` => union [0..75].
    //    - x=15: c1 rect only
    //    - x=35: DestinationOut overlap of [0..40] and [30..75] (catches Xor hole)
    //    - x=45, x=70: SourceOver doubly-nested inner region [40..75] (catches hardcoded DestinationOut erasing inner buffer)
    //    - x=78: clipped out by c2 ([25..75])
    //    - x=90: outside everything
    let doubly_nested_svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="100" viewBox="0 0 100 100">
        <defs>
            <clipPath id="c3"><rect x="30" y="0" width="50" height="100"/></clipPath>
            <clipPath id="c2"><rect x="25" y="0" width="50" height="100"/></clipPath>
            <rect id="r3" x="20" y="0" width="60" height="100" clip-path="url(#c3)"/>
            <clipPath id="c1">
                <rect x="0" y="0" width="40" height="100"/>
                <use href="#r3" clip-path="url(#c2)"/>
            </clipPath>
        </defs>
        <rect id="target" x="0" y="0" width="100" height="100" fill="#ff0000" clip-path="url(#c1)"/>
    </svg>"##;

    // 4. Chained `<clipPath id="child" clip-path="url(#parent)">`: [0..50] ∩ [20..80] = [20..50].
    let chained_clip_svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="100" viewBox="0 0 100 100">
        <defs>
            <clipPath id="parent"><rect x="20" y="0" width="60" height="100"/></clipPath>
            <clipPath id="child" clip-path="url(#parent)"><rect x="0" y="0" width="50" height="100"/></clipPath>
        </defs>
        <rect id="target" x="0" y="0" width="100" height="100" fill="#ff0000" clip-path="url(#child)"/>
    </svg>"##;

    let mut images = ImageAssets::new();
    images.insert("single", single_nested_svg.as_bytes().to_vec());
    images.insert("embedded", embedded_nested_svg.as_bytes().to_vec());
    images.insert("doubly", doubly_nested_svg.as_bytes().to_vec());
    images.insert("chained", chained_clip_svg.as_bytes().to_vec());

    let render_svg = |key: &str, anim_elem: Option<&str>| -> RasterFrame {
        let spec = json!({
            "defaultPageSize": { "width": 100.0, "height": 100.0 },
            "themes": base_themes(),
            "defaultTheme": "light",
            "pages": [{
                "type": "page",
                "id": "p1",
                "fill": { "type": "solid", "color": "#ffffff" },
                "root": {
                    "type": "image",
                    "id": "hero",
                    "key": key,
                    "fit": "fill"
                }
            }]
        });
        let compiled = compile(&spec.to_string(), &fonts, &images).unwrap();
        assert!(!compiled.has_errors(), "SVG `{key}` had compile errors");
        let mut sess = compiled
            .raster_session(&RasterOptions {
                size: RasterSize::Scale { scale: 1.0 },
            })
            .unwrap();
        let state = anim_elem.map(|elem_id| FrameState {
            overrides: vec![TargetOverride {
                opacity: Some(0.99),
                ..ov(FrameTarget::SvgElement {
                    id: "hero".to_owned(),
                    element_id: elem_id.to_owned(),
                })
            }],
            ..FrameState::default()
        });
        sess.render_frame(&p1(), state.as_ref()).unwrap()
    };

    let assert_solid_red = |frame: &RasterFrame, x: u32, label: &str, animated: bool| {
        let c = px(frame, x, 50);
        if animated {
            assert!(
                c[0] >= 250 && c[1] <= 5 && c[2] <= 5 && c[3] == 255,
                "{label} (animated) at x={x}: expected animated red, got {c:?}"
            );
        } else {
            assert_eq!(
                c,
                [255, 0, 0, 255],
                "{label} (static) at x={x}: expected solid red, got {c:?}"
            );
        }
    };
    let assert_white = |frame: &RasterFrame, x: u32, label: &str| {
        assert_eq!(
            px(frame, x, 50),
            [255, 255, 255, 255],
            "{label} at x={x}: expected clipped white"
        );
    };

    // Single-nested (static & animated) and embedded sub-SVG (static & animated).
    for (key, elem_id) in [("single", "target"), ("embedded", "wrap")] {
        for (animated, anim_arg) in [(false, None), (true, Some(elem_id))] {
            let f = render_svg(key, anim_arg);
            assert_solid_red(&f, 10, key, animated);
            assert_solid_red(&f, 40, key, animated);
            assert_solid_red(&f, 70, key, animated);
            assert_white(&f, 90, key);
        }
    }

    // Doubly-nested clip (static & animated): both DestinationOut overlap (x=35) and SourceOver
    // inner region (x=45, x=70) must render solid red, while x=78 and x=90 stay clipped white.
    for (animated, anim_arg) in [(false, None), (true, Some("target"))] {
        let f = render_svg("doubly", anim_arg);
        assert_solid_red(&f, 15, "doubly", animated);
        assert_solid_red(&f, 35, "doubly-overlap", animated);
        assert_solid_red(&f, 45, "doubly-inner-45", animated);
        assert_solid_red(&f, 70, "doubly-inner-70", animated);
        assert_white(&f, 78, "doubly-clipped-by-c2");
        assert_white(&f, 90, "doubly-outside");
    }

    // Chained clipPath intersection (static & animated): only [20..50] is red.
    for (animated, anim_arg) in [(false, None), (true, Some("target"))] {
        let f = render_svg("chained", anim_arg);
        assert_white(&f, 10, "chained-left");
        assert_solid_red(&f, 35, "chained-inside", animated);
        assert_white(&f, 65, "chained-right");
    }
}
