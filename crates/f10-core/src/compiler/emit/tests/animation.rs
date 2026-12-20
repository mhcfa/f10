//! Integration tests for animated `FrameState` overrides, chart-only `WipeReveal`,
//! progressive stroke reveal, table vertical-rule Y-band clipping, cross-page `render_transition`,
//! and dynamic `TextFill` slots + unconditional `check_text_fills`.

use std::num::NonZeroU32;

#[cfg(feature = "raster")]
use serde_json::Value;
use serde_json::json;

use super::{
    base_themes, build_synthetic_arabic_font, build_synthetic_cjk_font, default_latin_fonts,
};
use crate::compile;
#[cfg(not(feature = "raster"))]
use crate::compiler::emit::RasterOptions;
#[cfg(feature = "raster")]
use crate::compiler::emit::frame::{
    CameraRect, CameraSpec, EmphasisBox, EmphasisBoxRegion, FrameState, FrameTarget,
    SlideDirection, StrokeReveal, TargetOverride, Transform2D, TransformAnchor, TransitionKind,
    TransitionSpec, WipeBounds, WipeReveal,
};
#[cfg(feature = "raster")]
use crate::compiler::emit::{RasterFrame, RasterOptions, RasterSize};
use crate::compiler::inspect::PageSelector;
#[cfg(feature = "raster")]
use crate::compiler::text_fill::{TextFill, TextFillFit};
use crate::compiler::text_fill::{
    TextFillCheckEntry, TextFillCheckRequest, TextFillDiagnosticCode,
};
use crate::diagnostic::Severity;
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
        text_fill: None,
    }
}

#[cfg(feature = "raster")]
const fn stroke_rev(progress: f32) -> StrokeReveal {
    StrokeReveal { progress }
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
                stroke_color: "#dc2626".to_owned(),
                stroke_width: 2.0,
                padding: 4.0,
                radius: 0.0,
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
                stroke_color: "#16a34a".to_owned(),
                stroke_width: 2.0,
                padding: 4.0,
                radius: 0.0,
                opacity: 1.0,
            },
            EmphasisBox {
                region: EmphasisBoxRegion::Rect {
                    x: 340.0,
                    y: 160.0,
                    width: 80.0,
                    height: 50.0,
                },
                stroke_color: "#f59e0b".to_owned(),
                stroke_width: 2.0,
                padding: 0.0,
                radius: 4.0,
                opacity: 1.0,
            },
        ],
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
            kind,
            progress: 0.0,
            from_state: Some(from_state.clone()),
            to_state: Some(to_state.clone()),
        };
        let t50 = TransitionSpec {
            kind,
            progress: 0.5,
            from_state: Some(from_state.clone()),
            to_state: Some(to_state.clone()),
        };
        let t100 = TransitionSpec {
            kind,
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
// Scenario 1 (TextFill): Pixel-identical `fit: "fixed"` across alignments,
// multi-line, placeholder clearing, multi-slot frames & clip/opacity/transform
// ============================================================================

#[cfg(feature = "raster")]
#[test]
fn text_fill_scenario_1_fixed_bit_for_bit_parity_placeholder_clearing_and_multi_slot() {
    let fonts = default_latin_fonts();
    let images = ImageAssets::new();

    let alignments = ["start", "center", "end", "stretch"];
    let valignments = ["start", "center", "end"];
    let text_aligns = ["start", "center", "end"];

    let mut pages = Vec::new();
    let mut combos = Vec::new();
    for align in alignments {
        for valign in valignments {
            for t_align in text_aligns {
                let id_base = format!("{align}-{valign}-{t_align}");
                let make_box = |id: &str, content: &str| {
                    json!({
                        "type": "box",
                        "id": id,
                        "width": 220.0,
                        "height": 68.0,
                        "padding": { "top": 8.0, "right": 12.0, "bottom": 8.0, "left": 12.0 },
                        "align": align,
                        "valign": valign,
                        "radius": 6.0,
                        "fill": { "type": "solid", "color": "#111827" },
                        "stroke": {
                            "top": { "weight": 1.0, "color": "#374151" },
                            "right": { "weight": 1.0, "color": "#374151" },
                            "bottom": { "weight": 1.0, "color": "#374151" },
                            "left": { "weight": 1.0, "color": "#374151" }
                        },
                        "child": {
                            "type": "text",
                            "textStyle": "body",
                            "align": t_align,
                            "runs": [{ "type": "text", "text": content }]
                        }
                    })
                };
                pages.push(json!({
                    "type": "page",
                    "id": format!("static-{id_base}"),
                    "root": make_box("slot", "Hello world")
                }));
                pages.push(json!({
                    "type": "page",
                    "id": format!("static-ml-{id_base}"),
                    "root": make_box("slot", "Line 1\nLine 2")
                }));
                pages.push(json!({
                    "type": "page",
                    "id": format!("empty-{id_base}"),
                    "root": make_box("slot", "")
                }));
                pages.push(json!({
                    "type": "page",
                    "id": format!("placeholder-{id_base}"),
                    "root": make_box("slot", "Sample placeholder text")
                }));
                combos.push(id_base);
            }
        }
    }

    let mut themes = base_themes();
    themes["light"]["colors"]["onDark"] = json!("#f9fafb");
    themes["light"]["textStyles"]["body"]["color"] = json!("onDark");

    let spec = json!({
        "defaultPageSize": { "width": 220.0, "height": 68.0 },
        "themes": themes,
        "defaultTheme": "light",
        "pages": pages
    });

    let compiled = compile(&spec.to_string(), &fonts, &images).unwrap();
    assert!(compiled.diagnostics().is_empty());

    let mut sess = compiled
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.0 },
        })
        .unwrap();

    for id_base in &combos {
        let static_sel = PageSelector::Id(format!("static-{id_base}"));
        let static_ml_sel = PageSelector::Id(format!("static-ml-{id_base}"));
        let empty_sel = PageSelector::Id(format!("empty-{id_base}"));
        let placeholder_sel = PageSelector::Id(format!("placeholder-{id_base}"));

        let expected_single = sess.render_frame(&static_sel, None).unwrap();
        let expected_ml = sess.render_frame(&static_ml_sel, None).unwrap();
        let expected_empty = sess.render_frame(&empty_sel, None).unwrap();

        let filled_single = sess
            .render_frame(
                &empty_sel,
                Some(&FrameState {
                    overrides: vec![TargetOverride {
                        text_fill: Some(TextFill {
                            text: "Hello world".to_owned(),
                            fit: TextFillFit::Fixed,
                        }),
                        ..ov(FrameTarget::Node {
                            id: "slot".to_owned(),
                        })
                    }],
                    ..Default::default()
                }),
            )
            .unwrap();
        assert_eq!(
            filled_single, expected_single,
            "fit:fixed single-line mismatch for {id_base}"
        );

        let filled_ml = sess
            .render_frame(
                &empty_sel,
                Some(&FrameState {
                    overrides: vec![TargetOverride {
                        text_fill: Some(TextFill {
                            text: "Line 1\nLine 2".to_owned(),
                            fit: TextFillFit::Fixed,
                        }),
                        ..ov(FrameTarget::Node {
                            id: "slot".to_owned(),
                        })
                    }],
                    ..Default::default()
                }),
            )
            .unwrap();
        assert_eq!(
            filled_ml, expected_ml,
            "fit:fixed multi-line mismatch for {id_base}"
        );

        let cleared = sess
            .render_frame(
                &placeholder_sel,
                Some(&FrameState {
                    overrides: vec![TargetOverride {
                        text_fill: Some(TextFill {
                            text: String::new(),
                            fit: TextFillFit::Fixed,
                        }),
                        ..ov(FrameTarget::Node {
                            id: "slot".to_owned(),
                        })
                    }],
                    ..Default::default()
                }),
            )
            .unwrap();
        assert_eq!(
            cleared, expected_empty,
            "placeholder clearing with empty textFill mismatch for {id_base}"
        );
    }

    // Multi-slot page + box.clip + opacity + transform composition + emit_png / emit_frame parity.
    let multi_spec = json!({
        "defaultPageSize": { "width": 320.0, "height": 140.0 },
        "themes": themes,
        "defaultTheme": "light",
        "pages": [{
            "type": "page",
            "id": "multi",
            "root": {
                "type": "stack",
                "gap": 12.0,
                "children": [
                    {
                        "node": {
                            "type": "box",
                            "id": "slot-a",
                            "width": 300.0,
                            "height": 44.0,
                            "padding": { "top": 6.0, "right": 10.0, "bottom": 6.0, "left": 10.0 },
                            "clip": true,
                            "fill": { "type": "solid", "color": "#111827" },
                            "child": {
                                "type": "text",
                                "textStyle": "body",
                                "runs": [{ "type": "text", "text": "" }]
                            }
                        }
                    },
                    {
                        "node": {
                            "type": "box",
                            "id": "slot-b",
                            "width": 300.0,
                            "height": 44.0,
                            "padding": { "top": 6.0, "right": 10.0, "bottom": 6.0, "left": 10.0 },
                            "fill": { "type": "solid", "color": "#1e3a8a" },
                            "child": {
                                "type": "text",
                                "textStyle": "body",
                                "runs": [{ "type": "text", "text": "" }]
                            }
                        }
                    }
                ]
            }
        }]
    });
    let multi_doc = compile(&multi_spec.to_string(), &fonts, &images).unwrap();
    let opts = RasterOptions {
        size: RasterSize::Scale { scale: 1.0 },
    };
    let mut multi_sess = multi_doc.raster_session(&opts).unwrap();
    let resting = multi_sess.render_frame(&p1(), None).unwrap();
    assert_eq!(multi_doc.emit_frame(&p1(), &opts).unwrap(), resting);
    assert_eq!(
        multi_doc.emit_png(&p1(), &opts).unwrap(),
        multi_sess.render_png(&p1(), None).unwrap()
    );

    let both_state = FrameState {
        overrides: vec![
            TargetOverride {
                opacity: Some(0.6),
                transform: Some(Transform2D {
                    translate_x: 6.0,
                    ..Default::default()
                }),
                text_fill: Some(TextFill {
                    text: "Slot A dynamic text".to_owned(),
                    fit: TextFillFit::Fixed,
                }),
                ..ov(FrameTarget::Node {
                    id: "slot-a".to_owned(),
                })
            },
            TargetOverride {
                text_fill: Some(TextFill {
                    text: "Slot B dynamic text".to_owned(),
                    fit: TextFillFit::Fixed,
                }),
                ..ov(FrameTarget::Node {
                    id: "slot-b".to_owned(),
                })
            },
        ],
        ..Default::default()
    };
    let frame1 = multi_sess.render_frame(&p1(), Some(&both_state)).unwrap();
    let frame2 = multi_sess.render_frame(&p1(), Some(&both_state)).unwrap();
    assert_eq!(
        frame1, frame2,
        "multi-slot repeated frame must be cached & deterministic"
    );
    assert!(!rect_pixels_equal(&resting, &frame1, 0, 0, 320, 44));
    assert!(!rect_pixels_equal(&resting, &frame1, 0, 56, 320, 100));
}

// ============================================================================
// Scenario 2 (TextFill): Content-hugging `fit: "hug"` sizing, anchoring,
// clamping & zero-paint empty state (including EmphasisBox skip)
// ============================================================================

#[cfg(feature = "raster")]
#[test]
fn text_fill_scenario_2_hug_pills_lower_third_full_width_bar_and_empty_zero_paint() {
    let fonts = default_latin_fonts();
    let images = ImageAssets::new();

    let mut themes = base_themes();
    themes["light"]["colors"]["onDark"] = json!("#ffffff");
    themes["light"]["textStyles"]["caption"] = json!({
        "fontRole": "sans",
        "size": 12.0,
        "weight": 500,
        "leading": 16.0,
        "color": "onDark"
    });

    let make_page = |id: &str, align: &str, valign: &str, text_align: &str| {
        json!({
            "type": "page",
            "id": id,
            "fill": { "type": "solid", "color": "#f8fafc" },
            "root": {
                "type": "box",
                "padding": { "top": 20.0, "right": 20.0, "bottom": 20.0, "left": 20.0 },
                "child": {
                    "type": "box",
                    "id": "slot",
                    "width": 320.0,
                    "height": 68.0,
                    "padding": { "top": 8.0, "right": 12.0, "bottom": 8.0, "left": 12.0 },
                    "align": align,
                    "valign": valign,
                    "radius": 6.0,
                    "clip": true,
                    "fill": { "type": "solid", "color": "#111827" },
                    "stroke": {
                        "top": { "weight": 1.0, "color": "#2563eb" },
                        "right": { "weight": 1.0, "color": "#2563eb" },
                        "bottom": { "weight": 1.0, "color": "#2563eb" },
                        "left": { "weight": 1.0, "color": "#2563eb" }
                    },
                    "child": {
                        "type": "text",
                        "textStyle": "caption",
                        "align": text_align,
                        "runs": [{ "type": "text", "text": "" }]
                    }
                }
            }
        })
    };

    let spec = json!({
        "defaultPageSize": { "width": 360.0, "height": 108.0 },
        "themes": themes,
        "defaultTheme": "light",
        "pages": [
            make_page("shorts", "center", "end", "center"),
            make_page("lower-third", "start", "end", "start"),
            make_page("full-bar", "stretch", "end", "center")
        ]
    });

    let compiled = compile(&spec.to_string(), &fonts, &images).unwrap();
    assert!(compiled.diagnostics().is_empty());

    let mut sess = compiled
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.0 },
        })
        .unwrap();

    let find_non_bg_bbox = |frame: &RasterFrame| -> Option<(u32, u32, u32, u32)> {
        let bg = [0xf8, 0xfa, 0xfc, 255];
        let mut min_x = u32::MAX;
        let mut min_y = u32::MAX;
        let mut max_x = 0_u32;
        let mut max_y = 0_u32;
        let mut any = false;
        for y in 0..frame.height() {
            for x in 0..frame.width() {
                let p = px(frame, x, y);
                let diff = p[0]
                    .abs_diff(bg[0])
                    .max(p[1].abs_diff(bg[1]))
                    .max(p[2].abs_diff(bg[2]))
                    .max(p[3].abs_diff(bg[3]));
                if diff > 4 {
                    min_x = min_x.min(x);
                    min_y = min_y.min(y);
                    max_x = max_x.max(x);
                    max_y = max_y.max(y);
                    any = true;
                }
            }
        }
        any.then_some((min_x, min_y, max_x, max_y))
    };

    for page_id in ["shorts", "lower-third", "full-bar"] {
        let sel = PageSelector::Id(page_id.to_owned());

        // Hidden box reference (`opacity: 0`)
        let hidden = sess
            .render_frame(
                &sel,
                Some(&FrameState {
                    overrides: vec![TargetOverride {
                        opacity: Some(0.0),
                        ..ov(FrameTarget::Node {
                            id: "slot".to_owned(),
                        })
                    }],
                    ..Default::default()
                }),
            )
            .unwrap();
        assert_eq!(find_non_bg_bbox(&hidden), None);

        // Empty `text == ""` with `fit: "hug"` paints zero pixels and skips `EmphasisBox`.
        let empty_hug = sess
            .render_frame(
                &sel,
                Some(&FrameState {
                    overrides: vec![TargetOverride {
                        text_fill: Some(TextFill {
                            text: String::new(),
                            fit: TextFillFit::Hug,
                        }),
                        ..ov(FrameTarget::Node {
                            id: "slot".to_owned(),
                        })
                    }],
                    emphasis_boxes: vec![EmphasisBox {
                        region: EmphasisBoxRegion::Target {
                            target: FrameTarget::Node {
                                id: "slot".to_owned(),
                            },
                        },
                        stroke_color: "#dc2626".to_owned(),
                        stroke_width: 2.0,
                        padding: 4.0,
                        radius: 4.0,
                        opacity: 1.0,
                    }],
                    camera: None,
                }),
            )
            .unwrap();
        assert_eq!(
            empty_hug, hidden,
            "{page_id}: empty hug must paint zero pixels and skip EmphasisBox"
        );

        let one_line = sess
            .render_frame(
                &sel,
                Some(&FrameState {
                    overrides: vec![TargetOverride {
                        text_fill: Some(TextFill {
                            text: "Hi".to_owned(),
                            fit: TextFillFit::Hug,
                        }),
                        ..ov(FrameTarget::Node {
                            id: "slot".to_owned(),
                        })
                    }],
                    ..Default::default()
                }),
            )
            .unwrap();
        let two_line = sess
            .render_frame(
                &sel,
                Some(&FrameState {
                    overrides: vec![TargetOverride {
                        text_fill: Some(TextFill {
                            text: "Line one\nLine two".to_owned(),
                            fit: TextFillFit::Hug,
                        }),
                        ..ov(FrameTarget::Node {
                            id: "slot".to_owned(),
                        })
                    }],
                    ..Default::default()
                }),
            )
            .unwrap();
        let overflow_hug = sess
            .render_frame(
                &sel,
                Some(&FrameState {
                    overrides: vec![TargetOverride {
                        text_fill: Some(TextFill {
                            text: "Line 1\nLine 2\nLine 3\nLine 4\nLine 5".to_owned(),
                            fit: TextFillFit::Hug,
                        }),
                        ..ov(FrameTarget::Node {
                            id: "slot".to_owned(),
                        })
                    }],
                    ..Default::default()
                }),
            )
            .unwrap();

        let b1 = find_non_bg_bbox(&one_line).expect("1-line hug must paint");
        let b2 = find_non_bg_bbox(&two_line).expect("2-line hug must paint");
        let bo = find_non_bg_bbox(&overflow_hug).expect("overflow hug must paint");

        // All hugged surfaces stay strictly inside outer_rect [20..340, 20..88].
        for b in [b1, b2, bo] {
            assert!(
                b.0 >= 20 && b.2 < 340,
                "{page_id}: x out of outer_rect: {b:?}"
            );
            assert!(
                b.1 >= 20 && b.3 < 88,
                "{page_id}: y out of outer_rect: {b:?}"
            );
        }
        // Bottom edge is identical across 1-line and 2-line cues (`valign: "end"`).
        assert_eq!(b1.3, b2.3, "{page_id}: bottom edge must stay anchored");
        assert!(
            b2.1 < b1.1,
            "{page_id}: 2-line cue must grow upward from bottom"
        );

        match page_id {
            "shorts" => {
                // Centered pill strictly narrower than full 320pt width.
                assert!(
                    b1.0 > 100 && b1.2 < 260,
                    "shorts pill should be centered: {b1:?}"
                );
            }
            "lower-third" => {
                // Anchored at left edge (`x = 20`) and narrower than full width.
                assert_eq!(b1.0, 20, "lower-third must start at x=20: {b1:?}");
                assert!(
                    b1.2 < 120,
                    "lower-third 1-line pill should hug width: {b1:?}"
                );
            }
            "full-bar" => {
                // Full width (`20..339`) with hugged height.
                assert_eq!(b1.0, 20, "full-bar must span left edge: {b1:?}");
                assert_eq!(b1.2, 339, "full-bar must span right edge: {b1:?}");
                assert!(b1.1 > 30, "full-bar 1-line must hug height: {b1:?}");
            }
            _ => unreachable!(),
        }
    }
}

// ============================================================================
// Scenario 3 & 4: `NodeTargetInfo.textFillSlot`, target/child-conflict/payload
// validation, unconditional `check_text_fills` & `--no-default-features` matrix
// ============================================================================

#[test]
fn text_fill_scenario_3_and_4_targets_validation_and_unconditional_check_text_fills() {
    let latin = default_latin_fonts();
    let mut multi_fonts = default_latin_fonts();
    multi_fonts.register(build_synthetic_cjk_font()).unwrap();
    multi_fonts.register(build_synthetic_arabic_font()).unwrap();
    let images = ImageAssets::new();

    let make_spec = |themes: serde_json::Value| {
        json!({
            "defaultPageSize": { "width": 320.0, "height": 200.0 },
            "themes": themes,
            "defaultTheme": "light",
            "pages": [{
                "type": "page",
                "id": "p1",
                "root": {
                    "type": "stack",
                    "gap": 6.0,
                    "children": [
                        {
                            "node": {
                                "type": "box",
                                "id": "valid-slot",
                                "width": 200.0,
                                "height": 40.0,
                                "padding": { "top": 6.0, "right": 10.0, "bottom": 6.0, "left": 10.0 },
                                "child": {
                                    "type": "text",
                                    "id": "valid-slot-child",
                                    "textStyle": "body",
                                    "runs": [{ "type": "text", "text": "" }]
                                }
                            }
                        },
                        {
                            "node": {
                                "type": "box",
                                "id": "childless-box",
                                "width": 100.0,
                                "height": 20.0
                            }
                        },
                        {
                            "node": {
                                "type": "box",
                                "id": "stack-box",
                                "width": 100.0,
                                "height": 20.0,
                                "child": {
                                    "type": "stack",
                                    "children": []
                                }
                            }
                        },
                        {
                            "node": {
                                "type": "text",
                                "id": "leaf-text",
                                "textStyle": "body",
                                "runs": [{ "type": "text", "text": "leaf" }]
                            }
                        }
                    ]
                }
            }]
        })
    };

    let latin_doc = compile(&make_spec(base_themes()).to_string(), &latin, &images).unwrap();

    // Verify `NodeTargetInfo.text_fill_slot` exclusively on valid `box -> text`.
    let targets = latin_doc.targets();
    let nodes = &targets.pages[0].nodes;
    let find_node = |id: &str| nodes.iter().find(|n| n.id == id).unwrap();
    let valid_info = find_node("valid-slot");
    let slot_meta = valid_info
        .text_fill_slot
        .as_ref()
        .expect("valid-slot must expose textFillSlot");
    assert_eq!(slot_meta.child_id.as_deref(), Some("valid-slot-child"));
    assert_eq!(slot_meta.inner_rect.width().get(), 180.0);
    assert_eq!(slot_meta.inner_rect.height().get(), 28.0);
    assert_eq!(find_node("valid-slot-child").text_fill_slot, None);
    assert_eq!(find_node("childless-box").text_fill_slot, None);
    assert_eq!(find_node("stack-box").text_fill_slot, None);
    assert_eq!(find_node("leaf-text").text_fill_slot, None);

    // Unconditional `check_text_fills` (runs under `--no-default-features` too!).
    let req = TextFillCheckRequest {
        max_lines: NonZeroU32::new(1),
        entries: vec![
            TextFillCheckEntry {
                id: Some("clean".to_owned()),
                page: p1(),
                target: "valid-slot".to_owned(),
                text: "Short cue.".to_owned(),
                max_lines: None,
            },
            TextFillCheckEntry {
                id: Some("missing-glyphs".to_owned()),
                page: p1(),
                target: "valid-slot".to_owned(),
                text: "\u{4E2D}\u{6587} \u{0627}\u{0628}\u{062A}".to_owned(),
                max_lines: None,
            },
            TextFillCheckEntry {
                id: Some("two-lines-fits".to_owned()),
                page: p1(),
                target: "valid-slot".to_owned(),
                text: "Line 1\nLine 2".to_owned(),
                max_lines: None,
            },
            TextFillCheckEntry {
                id: Some("vertical-overflow".to_owned()),
                page: p1(),
                target: "valid-slot".to_owned(),
                text: "Line 1\nLine 2\nLine 3".to_owned(),
                max_lines: NonZeroU32::new(3),
            },
            TextFillCheckEntry {
                id: Some("horizontal-overflow".to_owned()),
                page: p1(),
                target: "valid-slot".to_owned(),
                text: "WWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWW".to_owned(),
                max_lines: None,
            },
        ],
    };
    let report = latin_doc.check_text_fills(&req).unwrap();
    assert!(report.has_errors);
    assert_eq!(report.error_count, 3);
    assert_eq!(report.warning_count, 1);
    assert_eq!(report.entries[0].missing_glyph_count, 0);
    assert!(report.entries[1].missing_glyph_count >= 5);
    assert!(report.diagnostics.iter().any(|d| {
        d.code == TextFillDiagnosticCode::MissingGlyph
            && d.severity == Severity::Error
            && d.entry_index == 1
    }));
    assert!(!report.entries[2].overflows_box);
    assert!(report.diagnostics.iter().any(|d| {
        d.code == TextFillDiagnosticCode::LineLimitExceeded
            && d.severity == Severity::Warning
            && d.entry_index == 2
    }));
    assert!(report.entries[3].overflows_box);
    assert!(report.diagnostics.iter().any(|d| {
        d.code == TextFillDiagnosticCode::Overflow
            && d.severity == Severity::Error
            && d.entry_index == 3
    }));
    assert!(report.entries[4].overflows_box);
    assert!(report.diagnostics.iter().any(|d| {
        d.code == TextFillDiagnosticCode::Overflow
            && d.severity == Severity::Error
            && d.entry_index == 4
    }));

    // `max_lines: None` disables line-limit warnings while still checking glyphs & overflow.
    let no_limit_report = latin_doc
        .check_text_fills(&TextFillCheckRequest {
            max_lines: None,
            entries: vec![
                TextFillCheckEntry {
                    id: Some("two-lines-no-limit".to_owned()),
                    page: p1(),
                    target: "valid-slot".to_owned(),
                    text: "Line 1\nLine 2".to_owned(),
                    max_lines: None,
                },
                TextFillCheckEntry {
                    id: Some("overflow-no-limit".to_owned()),
                    page: p1(),
                    target: "valid-slot".to_owned(),
                    text: "Line 1\nLine 2\nLine 3".to_owned(),
                    max_lines: None,
                },
            ],
        })
        .unwrap();
    assert!(no_limit_report.has_errors);
    assert_eq!(no_limit_report.error_count, 1);
    assert_eq!(no_limit_report.warning_count, 0);
    assert!(!no_limit_report.entries[0].overflows_box);
    assert!(no_limit_report.entries[1].overflows_box);

    // Multi-script fonts clear missing glyphs.
    let mut multi_themes = base_themes();
    multi_themes["light"]["fonts"]["sans"] = json!(["Instrument Sans", "Test CJK", "Test Arabic"]);
    let multi_doc = compile(&make_spec(multi_themes).to_string(), &multi_fonts, &images).unwrap();
    let multi_report = multi_doc
        .check_text_fills(&TextFillCheckRequest {
            max_lines: None,
            entries: vec![TextFillCheckEntry {
                id: Some("multi".to_owned()),
                page: p1(),
                target: "valid-slot".to_owned(),
                text: "\u{4E2D}\u{6587} \u{0627}\u{0628}\u{062A}".to_owned(),
                max_lines: None,
            }],
        })
        .unwrap();
    assert!(!multi_report.has_errors);
    assert_eq!(multi_report.error_count, 0);
    assert_eq!(multi_report.warning_count, 0);
    assert_eq!(multi_report.entries[0].missing_glyph_count, 0);

    // Invalid targets, control characters & bad page on `check_text_fills`.
    for bad_target in ["childless-box", "stack-box", "leaf-text", "unknown-id"] {
        let err = latin_doc
            .check_text_fills(&TextFillCheckRequest {
                max_lines: None,
                entries: vec![TextFillCheckEntry {
                    id: None,
                    page: p1(),
                    target: bad_target.to_owned(),
                    text: "Hello".to_owned(),
                    max_lines: None,
                }],
            })
            .unwrap_err();
        assert_eq!(err.code(), ErrorCode::InvalidFrameState);
    }
    let bad_ctrl = latin_doc
        .check_text_fills(&TextFillCheckRequest {
            max_lines: None,
            entries: vec![TextFillCheckEntry {
                id: None,
                page: p1(),
                target: "valid-slot".to_owned(),
                text: "bad\u{0007}ctrl".to_owned(),
                max_lines: None,
            }],
        })
        .unwrap_err();
    assert_eq!(bad_ctrl.code(), ErrorCode::InvalidFrameState);

    let bad_page = latin_doc
        .check_text_fills(&TextFillCheckRequest {
            max_lines: None,
            entries: vec![TextFillCheckEntry {
                id: None,
                page: PageSelector::Id("missing-page".to_owned()),
                target: "valid-slot".to_owned(),
                text: "ok".to_owned(),
                max_lines: None,
            }],
        })
        .unwrap_err();
    assert_eq!(bad_page.code(), ErrorCode::InvalidPageSelector);

    #[cfg(not(feature = "raster"))]
    {
        for err in [
            latin_doc
                .raster_session(&RasterOptions::default())
                .unwrap_err(),
            latin_doc
                .emit_png(&p1(), &RasterOptions::default())
                .unwrap_err(),
            latin_doc
                .emit_frame(&p1(), &RasterOptions::default())
                .unwrap_err(),
        ] {
            assert_eq!(err.code(), ErrorCode::RasterEmitFailed);
            assert_eq!(err.ast_path(), None);
        }
    }

    #[cfg(feature = "raster")]
    {
        let mut sess = latin_doc
            .raster_session(&RasterOptions {
                size: RasterSize::Scale { scale: 1.0 },
            })
            .unwrap();
        let baseline = sess.render_frame(&p1(), None).unwrap();

        let invalid_frames = vec![
            // Unknown node ID
            FrameState {
                overrides: vec![TargetOverride {
                    text_fill: Some(TextFill {
                        text: "hi".to_owned(),
                        fit: TextFillFit::Fixed,
                    }),
                    ..ov(FrameTarget::Node {
                        id: "nonexistent".to_owned(),
                    })
                }],
                ..Default::default()
            },
            // Childless box
            FrameState {
                overrides: vec![TargetOverride {
                    text_fill: Some(TextFill {
                        text: "hi".to_owned(),
                        fit: TextFillFit::Fixed,
                    }),
                    ..ov(FrameTarget::Node {
                        id: "childless-box".to_owned(),
                    })
                }],
                ..Default::default()
            },
            // Box -> Stack
            FrameState {
                overrides: vec![TargetOverride {
                    text_fill: Some(TextFill {
                        text: "hi".to_owned(),
                        fit: TextFillFit::Fixed,
                    }),
                    ..ov(FrameTarget::Node {
                        id: "stack-box".to_owned(),
                    })
                }],
                ..Default::default()
            },
            // Text leaf
            FrameState {
                overrides: vec![TargetOverride {
                    text_fill: Some(TextFill {
                        text: "hi".to_owned(),
                        fit: TextFillFit::Fixed,
                    }),
                    ..ov(FrameTarget::Node {
                        id: "leaf-text".to_owned(),
                    })
                }],
                ..Default::default()
            },
            // Forbidden control character `\u{0007}`
            FrameState {
                overrides: vec![TargetOverride {
                    text_fill: Some(TextFill {
                        text: "bad\u{0007}ctrl".to_owned(),
                        fit: TextFillFit::Fixed,
                    }),
                    ..ov(FrameTarget::Node {
                        id: "valid-slot".to_owned(),
                    })
                }],
                ..Default::default()
            },
            // Child override conflict: `textFill` on box + direct override on its child text
            FrameState {
                overrides: vec![
                    TargetOverride {
                        text_fill: Some(TextFill {
                            text: "conflict".to_owned(),
                            fit: TextFillFit::Fixed,
                        }),
                        ..ov(FrameTarget::Node {
                            id: "valid-slot".to_owned(),
                        })
                    },
                    TargetOverride {
                        opacity: Some(0.5),
                        ..ov(FrameTarget::Node {
                            id: "valid-slot-child".to_owned(),
                        })
                    },
                ],
                ..Default::default()
            },
        ];

        for bad_frame in &invalid_frames {
            for err in [
                sess.render_frame(&p1(), Some(bad_frame)).unwrap_err(),
                sess.render_png(&p1(), Some(bad_frame)).unwrap_err(),
            ] {
                assert_eq!(err.code(), ErrorCode::InvalidFrameState);
                assert_eq!(err.ast_path(), None);
            }
        }

        // Subsequent clean render matches baseline bit-for-bit (zero pixel corruption).
        assert_eq!(sess.render_frame(&p1(), None).unwrap(), baseline);

        // `emit_png` / `emit_frame` reject invalid options (`INVALID_RASTER_OPTIONS`) and Pass 3 errors (`EMIT_BLOCKED`).
        let bad_opts = RasterOptions {
            size: RasterSize::Scale { scale: 0.0 },
        };
        assert_eq!(
            latin_doc.emit_png(&p1(), &bad_opts).unwrap_err().code(),
            ErrorCode::InvalidRasterOptions
        );
        assert_eq!(
            latin_doc.emit_frame(&p1(), &bad_opts).unwrap_err().code(),
            ErrorCode::InvalidRasterOptions
        );

        let blocked_spec = json!({
            "defaultPageSize": { "width": 100.0, "height": 40.0 },
            "themes": base_themes(),
            "defaultTheme": "light",
            "pages": [{
                "type": "page",
                "id": "p1",
                "root": {
                    "type": "box",
                    "width": 100.0,
                    "height": 80.0
                }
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

    let mut row_children = vec![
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
    ];
    #[cfg(feature = "svg")]
    row_children.push(json!({
        "size": { "type": "auto" },
        "node": {
            "type": "box",
            "id": "svg-box",
            "width": 40.0,
            "height": 40.0,
            "child": { "type": "image", "key": "icon", "fit": "contain" }
        }
    }));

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

    // 1. Resting fast-path byte identity for full-page camera with no pinned nodes.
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
            pinned_nodes: vec![],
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
            stroke_color: "#f59e0b".to_owned(),
            stroke_width: 2.0,
            padding: 4.0,
            radius: 0.0,
            opacity: 1.0,
        }],
        camera: Some(CameraSpec {
            rect: CameraRect {
                x: 0.0,
                y: 0.0,
                width: 200.0,
                height: 112.5,
            },
            pinned_nodes: vec![],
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
                    camera: Some(CameraSpec {
                        rect,
                        pinned_nodes: vec![],
                    }),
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
                    pinned_nodes: vec![],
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
                    pinned_nodes: vec![],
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

    // 5. Matted Canvas MediaBox clip: 200x200pt page on 400x200 canvas (100px left/right mattes).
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
    let matte_zoomed = matte_sess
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
                    pinned_nodes: vec![],
                }),
                ..FrameState::default()
            }),
        )
        .unwrap();
    assert_all_opaque(&matte_zoomed);
    assert_eq!(px(&matte_zoomed, 20, 100), [0x10, 0xb9, 0x81, 255]);
    assert_eq!(px(&matte_zoomed, 380, 100), [0x10, 0xb9, 0x81, 255]);
    assert_eq!(px(&matte_zoomed, 200, 100), [0xdc, 0x26, 0x26, 255]);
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
            pinned_nodes: vec![],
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

    let mut matted = opaque_doc
        .raster_session(&RasterOptions {
            size: RasterSize::Canvas {
                width: 400,
                height: 200,
            },
        })
        .unwrap();
    let matted_rest = matted.render_frame(&p1(), None).unwrap();
    let matted_zoomed = matted.render_frame(&p1(), Some(&right_half_cam)).unwrap();
    assert_all_opaque(&matted_zoomed);
    // Mattes (x < 100 and x >= 300) stay identical to resting fill; MediaBox interior zooms.
    assert!(rect_pixels_equal(
        &matted_rest,
        &matted_zoomed,
        0,
        0,
        99,
        200
    ));
    assert!(rect_pixels_equal(
        &matted_rest,
        &matted_zoomed,
        301,
        0,
        400,
        200
    ));
    assert!((120..=136).contains(&px(&matted_zoomed, 101, 100)[0]));
    assert!(px(&matted_zoomed, 298, 100)[0] >= 250);

    // 2. Translucent LinearGradient (#ff000080 -> #0000ff80) on BOTH rooted and empty-root pages:
    //    must keep steady resting mattes AND avoid double-blending inside MediaBox.
    let translucent_stops = json!([
        { "offset": 0.0, "color": "#ff000080" },
        { "offset": 1.0, "color": "#0000ff80" }
    ]);
    for with_root in [true, false] {
        let doc = make_grad_doc(translucent_stops.clone(), with_root);
        let mut s_unmatted = doc
            .raster_session(&RasterOptions {
                size: RasterSize::Scale { scale: 1.0 },
            })
            .unwrap();
        let ref_zoomed = s_unmatted
            .render_frame(&p1(), Some(&right_half_cam))
            .unwrap();

        let mut s_matted = doc
            .raster_session(&RasterOptions {
                size: RasterSize::Canvas {
                    width: 400,
                    height: 200,
                },
            })
            .unwrap();
        let rest_matted = s_matted.render_frame(&p1(), None).unwrap();
        let zoom_matted = s_matted.render_frame(&p1(), Some(&right_half_cam)).unwrap();
        assert_all_opaque(&zoom_matted);

        // Mattes remain steady resting gradient.
        assert!(rect_pixels_equal(&rest_matted, &zoom_matted, 0, 0, 99, 200));
        assert!(rect_pixels_equal(
            &rest_matted,
            &zoom_matted,
            301,
            0,
            400,
            200
        ));
        // Interior matches single-pass unmatted zoomed gradient pixel-for-pixel (no double blend!).
        for sample_x in [5_u32, 50, 100, 150, 195] {
            assert_eq!(
                px(&zoom_matted, 100 + sample_x, 100),
                px(&ref_zoomed, sample_x, 100),
                "with_root={with_root} sample_x={sample_x}: translucent zoomed gradient must not double-blend"
            );
        }
    }
}

#[cfg(feature = "raster")]
#[test]
fn camera_pass2_pinned_hud_paint_order_text_fill_and_transition() {
    let fonts = default_latin_fonts();
    let mut themes = chart_themes();
    themes["light"]["textStyles"]["caption"] = json!({
        "fontRole": "sans",
        "size": 10.0,
        "weight": 400,
        "leading": 14.0,
        "color": "#ffffff"
    });
    let spec = json!({
        "defaultPageSize": { "width": 400.0, "height": 225.0 },
        "themes": themes,
        "defaultTheme": "light",
        "pages": [
            {
                "type": "page",
                "id": "p1",
                "root": {
                    "type": "layer",
                    "children": [
                        {
                            "inset": { "top": 20.0, "right": 0.0, "bottom": 0.0, "left": 20.0 },
                            "node": {
                                "type": "box",
                                "id": "slide-card",
                                "width": 100.0,
                                "height": 80.0,
                                "fill": { "type": "solid", "color": "#dc2626" }
                            }
                        },
                        {
                            "inset": { "top": 150.0, "right": 0.0, "bottom": 0.0, "left": 30.0 },
                            "node": {
                                "type": "box",
                                "id": "hud-a",
                                "width": 60.0,
                                "height": 40.0,
                                "fill": { "type": "solid", "color": "#2563eb" }
                            }
                        },
                        {
                            "inset": { "top": 160.0, "right": 0.0, "bottom": 0.0, "left": 50.0 },
                            "node": {
                                "type": "box",
                                "id": "hud-b",
                                "width": 60.0,
                                "height": 40.0,
                                "fill": { "type": "solid", "color": "#16a34a" }
                            }
                        },
                        {
                            "align": "center",
                            "valign": "end",
                            "inset": { "top": 0.0, "right": 0.0, "bottom": 10.0, "left": 0.0 },
                            "node": {
                                "type": "box",
                                "id": "caption-slot",
                                "width": 320.0,
                                "height": 34.0,
                                "padding": { "top": 6.0, "right": 12.0, "bottom": 6.0, "left": 12.0 },
                                "align": "center",
                                "valign": "center",
                                "fill": { "type": "solid", "color": "#111827" },
                                "child": {
                                    "type": "text",
                                    "textStyle": "caption",
                                    "align": "center",
                                    "runs": [{ "type": "text", "text": "" }]
                                }
                            }
                        }
                    ]
                }
            },
            {
                "type": "page",
                "id": "p2",
                "fill": { "type": "solid", "color": "#0f172a" },
                "root": {
                    "type": "box",
                    "width": 400.0,
                    "height": 225.0
                }
            }
        ]
    });
    let compiled = compile(&spec.to_string(), &fonts, &ImageAssets::new()).unwrap();
    assert!(!compiled.has_errors(), "{:?}", compiled.diagnostics());
    let mut session = compiled
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.0 },
        })
        .unwrap();

    let caption_override = TargetOverride {
        text_fill: Some(TextFill {
            text: "Pinned HUD caption".to_owned(),
            fit: TextFillFit::Hug,
        }),
        ..ov(FrameTarget::Node {
            id: "caption-slot".to_owned(),
        })
    };

    // Resting render (`camera: None`) with the same caption TextFill serves as the Pass-2
    // `snap_baseline_y = true` pixel oracle for `caption-slot`.
    let resting_caption = session
        .render_frame(
            &p1(),
            Some(&FrameState {
                overrides: vec![caption_override.clone()],
                emphasis_boxes: vec![],
                camera: None,
            }),
        )
        .unwrap();

    // Locate the exact hugged pill bounds inside `[120..280, 181..215]` (disjoint from `hud-b`).
    let mut pill_x0 = u32::MAX;
    let mut pill_y0 = u32::MAX;
    let mut pill_x1 = 0_u32;
    let mut pill_y1 = 0_u32;
    for y in 181..215_u32 {
        for x in 120..280_u32 {
            if px(&resting_caption, x, y) != [255, 255, 255, 255] {
                pill_x0 = pill_x0.min(x);
                pill_y0 = pill_y0.min(y);
                pill_x1 = pill_x1.max(x + 1);
                pill_y1 = pill_y1.max(y + 1);
            }
        }
    }
    assert!(
        pill_x0 < 180 && pill_x1 > 220 && pill_y0 < 192 && pill_y1 > 206,
        "expected centered hugged caption pill, found [{pill_x0}..{pill_x1}, {pill_y0}..{pill_y1}]"
    );

    // 1. Deterministic Pass-2 AST pre-order regardless of `pinnedNodes` input order + Pass-2
    //    resting caption-slot `snap_baseline_y = true` byte-for-byte parity.
    //    Camera zooms 2x on [0..200, 0..112.5]; `slide-card` [20..120, 20..100] expands to [40..240, 40..200],
    //    covering `(55, 165)` where `hud-a` and `hud-b` overlap at resting coords.
    let make_hud_state = |pinned: Vec<String>| FrameState {
        overrides: vec![caption_override.clone()],
        emphasis_boxes: vec![EmphasisBox {
            region: EmphasisBoxRegion::Target {
                target: FrameTarget::Node {
                    id: "slide-card".to_owned(),
                },
            },
            stroke_color: "#f59e0b".to_owned(),
            stroke_width: 4.0,
            padding: 0.0,
            radius: 0.0,
            opacity: 1.0,
        }],
        camera: Some(CameraSpec {
            rect: CameraRect {
                x: 0.0,
                y: 0.0,
                width: 200.0,
                height: 112.5,
            },
            pinned_nodes: pinned,
        }),
    };

    let reversed_order = session
        .render_frame(
            &p1(),
            Some(&make_hud_state(vec![
                "caption-slot".to_owned(),
                "hud-b".to_owned(),
                "hud-a".to_owned(),
            ])),
        )
        .unwrap();
    let canonical_order = session
        .render_frame(
            &p1(),
            Some(&make_hud_state(vec![
                "hud-a".to_owned(),
                "hud-b".to_owned(),
                "caption-slot".to_owned(),
            ])),
        )
        .unwrap();
    assert_all_opaque(&reversed_order);
    assert_eq!(
        reversed_order, canonical_order,
        "pinnedNodes input order must produce byte-identical output in AST pre-order"
    );

    // Zoomed slide-card red at (100, 100); hud-a blue at (35, 155); hud-b green on top of hud-a at (60, 170)
    // and on top of zoomed EmphasisBox bottom edge (y=196..200) at (60, 198).
    assert_eq!(px(&canonical_order, 100, 100), [0xdc, 0x26, 0x26, 255]);
    assert_eq!(px(&canonical_order, 35, 155), [0x25, 0x63, 0xeb, 255]);
    assert_eq!(px(&canonical_order, 60, 170), [0x16, 0xa3, 0x4a, 255]);
    assert_eq!(px(&canonical_order, 60, 198), [0x16, 0xa3, 0x4a, 255]);
    // Zoomed EmphasisBox amber visible at right edge (x=240, y=100), while Pass-2 caption-slot's
    // left padding strip `(pill_x0 + 4, 198)` covers the zoomed EmphasisBox bottom edge.
    assert_eq!(px(&canonical_order, 240, 100), [0xf5, 0x9e, 0x0b, 255]);
    assert_eq!(
        px(&canonical_order, pill_x0 + 4, 198),
        [0x11, 0x18, 0x27, 255]
    );
    // Pinned caption-slot renders both dark `#111827` pill and contrasting `#ffffff` glyph ink,
    // and its entire opaque interior matches the resting (`camera: None`) render byte-for-byte.
    let is_dark_pill = |p: [u8; 4]| p[0] < 40 && p[1] < 45 && p[2] < 60;
    let is_light_ink = |p: [u8; 4]| p[0] > 180 && p[1] > 180 && p[2] > 180;
    assert!(
        count_color_in_rect(
            &canonical_order,
            pill_x0,
            pill_y0,
            pill_x1,
            pill_y1,
            is_dark_pill
        ) > 200,
        "pinned non-empty hug caption-slot must render dark pill at resting bottom position"
    );
    assert!(
        count_color_in_rect(
            &canonical_order,
            pill_x0 + 1,
            pill_y0 + 1,
            pill_x1 - 1,
            pill_y1 - 1,
            is_light_ink
        ) > 40,
        "pinned caption-slot must render contrasting white glyph ink pixels"
    );
    assert!(
        rect_pixels_equal(
            &canonical_order,
            &resting_caption,
            pill_x0 + 1,
            pill_y0 + 1,
            pill_x1 - 1,
            pill_y1 - 1
        ),
        "Pass-2 pinned caption-slot interior must match resting render byte-for-byte (snap_baseline_y = true)"
    );

    // 1b. Falsify Pass-1 `ctx.skip_nodes`: zoom 2x on the bottom-left quadrant [0..200, 112.5..225]
    //     so `hud-a` [30..90, 150..190], `hud-b` [50..110, 160..200], and `caption-slot` all map
    //     on-screen in Pass 1 (`hud-a` -> [60..180, 75..155], `hud-b` -> [100..220, 95..175],
    //     `caption-slot` -> x>=280, y=145..197).
    let bottom_left_cam = CameraRect {
        x: 0.0,
        y: 112.5,
        width: 200.0,
        height: 112.5,
    };
    let is_blue = |p: [u8; 4]| p[2] > 200 && p[0] < 80 && p[1] < 130;
    let is_green = |p: [u8; 4]| p[1] > 140 && p[0] < 60 && p[2] < 100;

    // Control without pinning confirms all three HUD nodes genuinely paint on-screen in Pass 1.
    let unpinned_bottom = session
        .render_frame(
            &p1(),
            Some(&FrameState {
                overrides: vec![caption_override.clone()],
                emphasis_boxes: vec![],
                camera: Some(CameraSpec {
                    rect: bottom_left_cam,
                    pinned_nodes: vec![],
                }),
            }),
        )
        .unwrap();
    assert_eq!(px(&unpinned_bottom, 80, 110), [0x25, 0x63, 0xeb, 255]);
    assert_eq!(px(&unpinned_bottom, 160, 130), [0x16, 0xa3, 0x4a, 255]);
    assert!(
        count_color_in_rect(&unpinned_bottom, 280, 140, 400, 178, is_dark_pill) > 100,
        "unpinned control must show zoomed caption-slot on-screen in Pass 1"
    );

    // With pinning enabled, Pass 1 skips all three so zero zoomed ghosts appear on-screen,
    // while Pass 2 renders each HUD node at its exact resting coordinates.
    let pinned_bottom = session
        .render_frame(
            &p1(),
            Some(&FrameState {
                overrides: vec![caption_override.clone()],
                emphasis_boxes: vec![],
                camera: Some(CameraSpec {
                    rect: bottom_left_cam,
                    pinned_nodes: vec![
                        "hud-a".to_owned(),
                        "hud-b".to_owned(),
                        "caption-slot".to_owned(),
                    ],
                }),
            }),
        )
        .unwrap();
    assert_all_opaque(&pinned_bottom);
    assert_eq!(
        count_color_in_rect(&pinned_bottom, 60, 75, 180, 148, is_blue),
        0,
        "pinned hud-a must leave zero zoomed ghost pixels in Pass 1"
    );
    assert_eq!(
        count_color_in_rect(&pinned_bottom, 100, 95, 220, 148, is_green),
        0,
        "pinned hud-b must leave zero zoomed ghost pixels in Pass 1"
    );
    assert_eq!(
        count_color_in_rect(&pinned_bottom, 280, 140, 400, 178, is_dark_pill),
        0,
        "pinned caption-slot must leave zero zoomed ghost pixels in Pass 1"
    );
    assert_eq!(px(&pinned_bottom, 80, 110), [255, 255, 255, 255]);
    assert_eq!(px(&pinned_bottom, 160, 130), [255, 255, 255, 255]);
    assert_eq!(px(&pinned_bottom, 35, 155), [0x25, 0x63, 0xeb, 255]);
    assert_eq!(px(&pinned_bottom, 60, 170), [0x16, 0xa3, 0x4a, 255]);
    assert!(
        rect_pixels_equal(&pinned_bottom, &resting_caption, 40, 181, 360, 215),
        "full pinned caption-slot region must match resting render byte-for-byte"
    );

    // 2. Pinned slot with `opacity: 0` or empty `fit: Hug` paints zero HUD pixels while slide stays zoomed.
    let zoom_only = session
        .render_frame(
            &p1(),
            Some(&FrameState {
                overrides: vec![
                    TargetOverride {
                        opacity: Some(0.0),
                        ..ov(FrameTarget::Node {
                            id: "hud-a".to_owned(),
                        })
                    },
                    TargetOverride {
                        opacity: Some(0.0),
                        ..ov(FrameTarget::Node {
                            id: "hud-b".to_owned(),
                        })
                    },
                    TargetOverride {
                        opacity: Some(0.0),
                        ..ov(FrameTarget::Node {
                            id: "caption-slot".to_owned(),
                        })
                    },
                ],
                emphasis_boxes: vec![],
                camera: Some(CameraSpec {
                    rect: CameraRect {
                        x: 0.0,
                        y: 0.0,
                        width: 200.0,
                        height: 112.5,
                    },
                    pinned_nodes: vec![],
                }),
            }),
        )
        .unwrap();
    let pinned_hidden_op = session
        .render_frame(
            &p1(),
            Some(&FrameState {
                overrides: vec![
                    TargetOverride {
                        opacity: Some(0.0),
                        ..ov(FrameTarget::Node {
                            id: "hud-a".to_owned(),
                        })
                    },
                    TargetOverride {
                        opacity: Some(0.0),
                        ..ov(FrameTarget::Node {
                            id: "hud-b".to_owned(),
                        })
                    },
                    TargetOverride {
                        opacity: Some(0.0),
                        ..ov(FrameTarget::Node {
                            id: "caption-slot".to_owned(),
                        })
                    },
                ],
                emphasis_boxes: vec![],
                camera: Some(CameraSpec {
                    rect: CameraRect {
                        x: 0.0,
                        y: 0.0,
                        width: 200.0,
                        height: 112.5,
                    },
                    pinned_nodes: vec!["caption-slot".to_owned()],
                }),
            }),
        )
        .unwrap();
    let pinned_empty_hug = session
        .render_frame(
            &p1(),
            Some(&FrameState {
                overrides: vec![
                    TargetOverride {
                        opacity: Some(0.0),
                        ..ov(FrameTarget::Node {
                            id: "hud-a".to_owned(),
                        })
                    },
                    TargetOverride {
                        opacity: Some(0.0),
                        ..ov(FrameTarget::Node {
                            id: "hud-b".to_owned(),
                        })
                    },
                    TargetOverride {
                        text_fill: Some(TextFill {
                            text: String::new(),
                            fit: TextFillFit::Hug,
                        }),
                        ..ov(FrameTarget::Node {
                            id: "caption-slot".to_owned(),
                        })
                    },
                ],
                emphasis_boxes: vec![],
                camera: Some(CameraSpec {
                    rect: CameraRect {
                        x: 0.0,
                        y: 0.0,
                        width: 200.0,
                        height: 112.5,
                    },
                    pinned_nodes: vec!["caption-slot".to_owned()],
                }),
            }),
        )
        .unwrap();
    assert_eq!(pinned_hidden_op, zoom_only);
    assert_eq!(pinned_empty_hug, zoom_only);

    // 3. Cross-page `render_transition` with zoomed + pinned `from_state` (`Fade` and `Slide`).
    let zoomed_from = make_hud_state(vec![
        "hud-a".to_owned(),
        "hud-b".to_owned(),
        "caption-slot".to_owned(),
    ]);
    let p2_rest = session.render_frame(&p2(), None).unwrap();

    for kind in [
        TransitionKind::Fade {},
        TransitionKind::Slide {
            direction: SlideDirection::Left,
        },
    ] {
        let f0 = session
            .render_transition(
                &p1(),
                &p2(),
                &TransitionSpec {
                    kind,
                    progress: 0.0,
                    from_state: Some(zoomed_from.clone()),
                    to_state: None,
                },
            )
            .unwrap();
        assert_eq!(f0, canonical_order);

        let f_mid = session
            .render_transition(
                &p1(),
                &p2(),
                &TransitionSpec {
                    kind,
                    progress: 0.5,
                    from_state: Some(zoomed_from.clone()),
                    to_state: None,
                },
            )
            .unwrap();
        assert_all_opaque(&f_mid);
        assert_ne!(f_mid, canonical_order);
        assert_ne!(f_mid, p2_rest);

        let f1 = session
            .render_transition(
                &p1(),
                &p2(),
                &TransitionSpec {
                    kind,
                    progress: 1.0,
                    from_state: Some(zoomed_from.clone()),
                    to_state: None,
                },
            )
            .unwrap();
        assert_eq!(f1, p2_rest);
    }
}
