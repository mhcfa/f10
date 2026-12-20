//! Integration tests for Increment 3 animated `FrameState` overrides, progressive stroke reveal,
//! RTL/BiDi-safe typewriter, table vertical-rule Y-band clipping, cross-page `render_transition`,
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
    ArrowheadReveal, ClipOverride, EmphasisBox, EmphasisBoxRegion, FrameState, FrameTarget,
    ImageTransform, MarkerReveal, SlideDirection, StrokeReveal, StrokeRevealMode, TargetOverride,
    TextCursor, TextReveal, TextRevealCutoff, TextRevealUnit, Transform2D, TransformAnchor,
    TransitionKind, TransitionSpec, WipeDirection,
};
#[cfg(feature = "raster")]
use crate::compiler::emit::{RasterOptions, RasterSize};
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
use crate::{ChartPart, ChartRole, ChartTarget, RasterFrame, StrokeStyle};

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
        clip: None,
        stroke_reveal: None,
        text_reveal: None,
        image_transform: None,
        text_fill: None,
    }
}

#[cfg(feature = "raster")]
const fn stroke_rev(progress: f32) -> StrokeReveal {
    StrokeReveal {
        progress,
        mode: StrokeRevealMode::Sequential,
        arrowhead: ArrowheadReveal::LateFade,
        markers: MarkerReveal::AtEnd,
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
fn count_non_white_in_rect(frame: &RasterFrame, x0: u32, y0: u32, x1: u32, y1: u32) -> usize {
    let mut count = 0_usize;
    for y in y0.min(frame.height())..y1.min(frame.height()) {
        for x in x0.min(frame.width())..x1.min(frame.width()) {
            let p = px(frame, x, y);
            if p[0] < 250 || p[1] < 250 || p[2] < 250 {
                count += 1;
            }
        }
    }
    count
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
                clip: Some(ClipOverride::Wipe {
                    direction: WipeDirection::LeftToRight,
                    progress: 1.0,
                }),
                ..ov(FrameTarget::Node {
                    id: "hero-box".to_owned(),
                })
            },
            TargetOverride {
                opacity: Some(1.0),
                transform: Some(Transform2D::default()),
                text_reveal: Some(TextReveal {
                    cutoff: TextRevealCutoff::Progress {
                        unit: TextRevealUnit::Char,
                        progress: 1.0,
                    },
                    cursor: None,
                }),
                ..ov(FrameTarget::Node {
                    id: "hero-text".to_owned(),
                })
            },
            TargetOverride {
                opacity: Some(1.0),
                transform: Some(Transform2D::default()),
                text_reveal: Some(TextReveal {
                    cutoff: TextRevealCutoff::Progress {
                        unit: TextRevealUnit::Word,
                        progress: 1.0,
                    },
                    cursor: None,
                }),
                ..ov(FrameTarget::ListItem {
                    id: "bullets".to_owned(),
                    index: 0,
                })
            },
            TargetOverride {
                opacity: Some(1.0),
                image_transform: Some(ImageTransform::default()),
                ..ov(FrameTarget::Node {
                    id: "raster-img".to_owned(),
                })
            },
            TargetOverride {
                opacity: Some(1.0),
                image_transform: Some(ImageTransform::default()),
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
                ..ov(FrameTarget::ChartRole {
                    id: "bar-chart".to_owned(),
                    role: ChartRole::Data,
                })
            },
            TargetOverride {
                opacity: Some(1.0),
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
                    scale_x: 1.04,
                    scale_y: 1.04,
                    rotate_deg: 3.0,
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
        "rot-card must rotate and scale around Center"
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
// Scenario 4: Directional wipes, `kenBurns`, and `EmphasisBox` overlays
// ============================================================================

#[cfg(feature = "raster")]
#[test]
fn inc3_scenario_4_directional_wipes_ken_burns_and_emphasis_box_overlays() {
    let fonts = default_latin_fonts();
    let mut images = ImageAssets::new();
    images.insert(
        "exif6",
        make_asymmetric_jpeg(JpegColorMode::Rgb, TiffByteOrder::Little, 6),
    );
    #[cfg(feature = "svg")]
    {
        let svg = br##"<svg xmlns="http://www.w3.org/2000/svg" width="80" height="40" viewBox="0 0 80 40">
            <rect x="0" y="0" width="40" height="40" fill="#dc2626"/>
            <rect x="40" y="0" width="40" height="40" fill="#2563eb"/>
            <circle cx="40" cy="20" r="10" fill="#facc15"/>
        </svg>"##;
        images.insert("svg_art", svg.as_slice());
    }

    let svg_node = if cfg!(feature = "svg") {
        json!({ "type": "image", "id": "kb-svg", "key": "svg_art", "fit": "contain" })
    } else {
        json!({ "type": "image", "id": "kb-svg", "key": "exif6", "fit": "contain" })
    };

    let area_box = json!({
        "type": "box",
        "width": 110.0,
        "height": 80.0,
        "child": {
            "type": "chart",
            "id": "area",
            "spec": {
                "type": "stackedArea",
                "categories": ["T1", "T2", "T3"],
                "series": [
                    { "name": "S1", "values": [20.0, 35.0, 45.0] },
                    { "name": "S2", "values": [15.0, 20.0, 25.0] }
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
                                    {
                                        "node": {
                                            "type": "box",
                                            "id": "wipe-box",
                                            "width": 100.0,
                                            "height": 80.0,
                                            "fill": { "type": "solid", "color": "#2563eb" }
                                        }
                                    },
                                    {
                                        "node": {
                                            "type": "box",
                                            "width": 80.0,
                                            "height": 80.0,
                                            "child": { "type": "image", "id": "kb-jpg", "key": "exif6", "fit": "cover" }
                                        }
                                    },
                                    {
                                        "node": {
                                            "type": "box",
                                            "width": 80.0,
                                            "height": 80.0,
                                            "child": svg_node
                                        }
                                    },
                                    { "node": area_box }
                                ]
                            }
                        },
                        { "node": nolabel_box }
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

    for direction in [
        WipeDirection::LeftToRight,
        WipeDirection::RightToLeft,
        WipeDirection::TopToBottom,
        WipeDirection::BottomToTop,
    ] {
        let f0 = session
            .render_frame(
                &p1(),
                Some(&FrameState {
                    overrides: vec![TargetOverride {
                        clip: Some(ClipOverride::Wipe {
                            direction,
                            progress: 0.0,
                        }),
                        ..ov(FrameTarget::Node {
                            id: "wipe-box".to_owned(),
                        })
                    }],
                    ..Default::default()
                }),
            )
            .unwrap();
        assert_eq!(count_non_white_in_rect(&f0, 10, 10, 110, 90), 0);

        let f50 = session
            .render_frame(
                &p1(),
                Some(&FrameState {
                    overrides: vec![TargetOverride {
                        clip: Some(ClipOverride::Wipe {
                            direction,
                            progress: 0.5,
                        }),
                        ..ov(FrameTarget::Node {
                            id: "wipe-box".to_owned(),
                        })
                    }],
                    ..Default::default()
                }),
            )
            .unwrap();
        match direction {
            WipeDirection::LeftToRight => {
                assert_eq!(px(&f50, 30, 50), [0x25, 0x63, 0xeb, 255]);
                assert_eq!(px(&f50, 85, 50), [255, 255, 255, 255]);
            }
            WipeDirection::RightToLeft => {
                assert_eq!(px(&f50, 30, 50), [255, 255, 255, 255]);
                assert_eq!(px(&f50, 85, 50), [0x25, 0x63, 0xeb, 255]);
            }
            WipeDirection::TopToBottom => {
                assert_eq!(px(&f50, 60, 25), [0x25, 0x63, 0xeb, 255]);
                assert_eq!(px(&f50, 60, 75), [255, 255, 255, 255]);
            }
            WipeDirection::BottomToTop => {
                assert_eq!(px(&f50, 60, 25), [255, 255, 255, 255]);
                assert_eq!(px(&f50, 60, 75), [0x25, 0x63, 0xeb, 255]);
            }
        }

        let f100 = session
            .render_frame(
                &p1(),
                Some(&FrameState {
                    overrides: vec![TargetOverride {
                        clip: Some(ClipOverride::Wipe {
                            direction,
                            progress: 1.0,
                        }),
                        ..ov(FrameTarget::Node {
                            id: "wipe-box".to_owned(),
                        })
                    }],
                    ..Default::default()
                }),
            )
            .unwrap();
        assert_eq!(f100, resting);
    }

    // `kenBurns` zooms/pans strictly inside `slot_rect` with zero bleed outside.
    let kb_state = FrameState {
        overrides: vec![
            TargetOverride {
                image_transform: Some(ImageTransform {
                    scale: 1.25,
                    pan_x: 8.0,
                    pan_y: -6.0,
                }),
                ..ov(FrameTarget::Node {
                    id: "kb-jpg".to_owned(),
                })
            },
            TargetOverride {
                image_transform: Some(ImageTransform {
                    scale: 1.35,
                    pan_x: 10.0,
                    pan_y: -5.0,
                }),
                ..ov(FrameTarget::Node {
                    id: "kb-svg".to_owned(),
                })
            },
        ],
        ..Default::default()
    };
    let kb_frame = session.render_frame(&p1(), Some(&kb_state)).unwrap();
    assert_all_opaque(&kb_frame);
    assert!(!rect_pixels_equal(&resting, &kb_frame, 126, 10, 206, 90));
    assert!(!rect_pixels_equal(&resting, &kb_frame, 222, 10, 302, 90));
    assert!(rect_pixels_equal(&resting, &kb_frame, 120, 0, 310, 10));
    assert!(rect_pixels_equal(&resting, &kb_frame, 120, 90, 310, 100));
    assert!(rect_pixels_equal(&resting, &kb_frame, 112, 10, 126, 90));
    assert!(rect_pixels_equal(&resting, &kb_frame, 206, 10, 222, 90));
    assert!(rect_pixels_equal(&resting, &kb_frame, 302, 10, 316, 90));

    // `EmphasisBox` (`Target` node + zero-primitive chart label skipped cleanly + explicit `Rect`).
    let emphasis_state = FrameState {
        overrides: Vec::new(),
        emphasis_boxes: vec![
            EmphasisBox {
                region: EmphasisBoxRegion::Target {
                    target: FrameTarget::Node {
                        id: "wipe-box".to_owned(),
                    },
                },
                stroke_color: "#dc2626".to_owned(),
                stroke_width: 2.0,
                stroke_style: StrokeStyle::Solid,
                fill_color: None,
                padding: 4.0,
                radius: 0.0,
                opacity: 1.0,
                scale: 1.0,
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
                stroke_style: StrokeStyle::Solid,
                fill_color: None,
                padding: 4.0,
                radius: 0.0,
                opacity: 1.0,
                scale: 1.0,
            },
            EmphasisBox {
                region: EmphasisBoxRegion::Rect {
                    x: 260.0,
                    y: 140.0,
                    width: 80.0,
                    height: 50.0,
                },
                stroke_color: "#f59e0b".to_owned(),
                stroke_width: 2.0,
                stroke_style: StrokeStyle::Solid,
                fill_color: Some("#f59e0b33".to_owned()),
                padding: 0.0,
                radius: 4.0,
                opacity: 1.0,
                scale: 1.0,
            },
        ],
    };
    let emph_frame = session.render_frame(&p1(), Some(&emphasis_state)).unwrap();
    assert_all_opaque(&emph_frame);
    assert_eq!(px(&emph_frame, 60, 6), [0xdc, 0x26, 0x26, 255]);
    assert_eq!(px(&emph_frame, 6, 50), [0xdc, 0x26, 0x26, 255]);
    assert_eq!(px(&emph_frame, 300, 140), [0xf5, 0x9e, 0x0b, 255]);
    let fill_px = px(&emph_frame, 300, 165);
    assert!(
        fill_px[0] > 245 && fill_px[1] < 245 && fill_px[2] < 225,
        "expected tinted amber emphasis fill at (300, 165), got {fill_px:?}"
    );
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

    // 1. Dashed rule (`0 px` dash drift + `LateFade` / `TrackTip` / `Hidden` + cache hit).
    let is_blue = |p: [u8; 4]| p[2] > 180 && p[0] < 100;
    let mut render_rule = |progress: f32, arrowhead: ArrowheadReveal| {
        session
            .render_frame(
                &p1(),
                Some(&FrameState {
                    overrides: vec![TargetOverride {
                        stroke_reveal: Some(StrokeReveal {
                            progress,
                            mode: StrokeRevealMode::Sequential,
                            arrowhead,
                            markers: MarkerReveal::AtEnd,
                        }),
                        ..ov(FrameTarget::Node {
                            id: "dashed-rule".to_owned(),
                        })
                    }],
                    ..Default::default()
                }),
            )
            .unwrap()
    };

    let rule_0 = render_rule(0.0, ArrowheadReveal::LateFade);
    let rule_50 = render_rule(0.50, ArrowheadReveal::LateFade);
    let rule_75 = render_rule(0.75, ArrowheadReveal::LateFade);
    let rule_80 = render_rule(0.80, ArrowheadReveal::LateFade);
    let rule_92 = render_rule(0.92, ArrowheadReveal::LateFade);
    let rule_100 = render_rule(1.00, ArrowheadReveal::LateFade);
    let rule_hidden = render_rule(1.00, ArrowheadReveal::Hidden);
    let rule_track = render_rule(0.50, ArrowheadReveal::TrackTip);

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
    assert!(
        count_color_in_rect(&rule_hidden, 538, 2, 554, 22, is_blue) < head_rest,
        "ArrowheadReveal::Hidden must omit end arrowhead even at p=1.0"
    );
    let mid_late = count_color_in_rect(&rule_50, 260, 2, 300, 22, is_blue);
    let mid_track = count_color_in_rect(&rule_track, 260, 2, 300, 22, is_blue);
    assert!(
        mid_track > mid_late + 6,
        "TrackTip must paint arrowhead at advancing tip (mid_track={mid_track}, mid_late={mid_late})"
    );

    let (dash_len, dash_hits) = session.dashed_cache_stats();
    assert!(
        dash_len >= 1 && dash_hits >= 1,
        "expected dashed_paths cache hit, got len={dash_len} hits={dash_hits}"
    );

    // 2. `multiScenarioLines`: `MarkerReveal::{AtEnd, AlongStroke, Explicit}` + `Sequential` vs `PerSubpath`.
    let mut render_series = |progress: f32, mode: StrokeRevealMode, markers: MarkerReveal| {
        session
            .render_frame(
                &p1(),
                Some(&FrameState {
                    overrides: vec![TargetOverride {
                        stroke_reveal: Some(StrokeReveal {
                            progress,
                            mode,
                            arrowhead: ArrowheadReveal::LateFade,
                            markers,
                        }),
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
    let s0_at_end = render_series(0.35, StrokeRevealMode::Sequential, MarkerReveal::AtEnd);
    let s0_along = render_series(
        0.35,
        StrokeRevealMode::Sequential,
        MarkerReveal::AlongStroke,
    );
    let s0_explicit = render_series(0.35, StrokeRevealMode::Sequential, MarkerReveal::Explicit);
    let s0_persub = render_series(0.35, StrokeRevealMode::PerSubpath, MarkerReveal::AtEnd);
    let s0_full = render_series(1.0, StrokeRevealMode::Sequential, MarkerReveal::AtEnd);
    assert_eq!(s0_full, resting);
    // Post-gap subpath (`C4..C5`, strictly inside plot box `x = 155..218`, excluding right-edge `"Solid"` end-label):
    assert_eq!(
        count_color_in_rect(&s0_at_end, 155, 25, 218, 165, is_blue),
        0,
        "Sequential at p=0.35 with MarkerReveal::AtEnd must leave post-gap subpath blank"
    );
    assert!(
        count_color_in_rect(&s0_persub, 155, 25, 218, 165, is_blue) > 10,
        "PerSubpath must reveal post-gap subpath concurrently"
    );
    assert!(
        count_color_in_rect(&s0_explicit, 155, 25, 218, 165, is_blue) > 5,
        "MarkerReveal::Explicit must draw all markers regardless of progress"
    );
    assert_eq!(
        count_color_in_rect(&s0_along, 155, 25, 218, 165, is_blue),
        0,
        "MarkerReveal::AlongStroke must not reveal unreached markers"
    );
    assert!(
        count_color_in_rect(&s0_along, 35, 25, 130, 165, is_blue)
            > count_color_in_rect(&s0_at_end, 35, 25, 130, 165, is_blue),
        "MarkerReveal::AlongStroke must reveal reached left-half markers before p=1.0"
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

    // 3. `growthArrow` (`mark_index: 0`, including `ArrowheadReveal::TrackTip`) & dashed `referenceLine` (`mark_index: 1`).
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
    let growth_100 = render_growth(1.0);
    assert_eq!(growth_100, resting);
    assert!(!rect_pixels_equal(&growth_0, &growth_50, 285, 25, 550, 175));
    assert!(!rect_pixels_equal(&growth_50, &resting, 285, 25, 550, 175));

    let is_green = |p: [u8; 4]| p[1] > 140 && p[0] < 80 && p[2] < 100;
    let mut render_growth_arrow = |progress: f32, arrowhead: ArrowheadReveal| {
        session
            .render_frame(
                &p1(),
                Some(&FrameState {
                    overrides: vec![TargetOverride {
                        stroke_reveal: Some(StrokeReveal {
                            progress,
                            mode: StrokeRevealMode::Sequential,
                            arrowhead,
                            markers: MarkerReveal::AtEnd,
                        }),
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
    let ga_late_50 = render_growth_arrow(0.50, ArrowheadReveal::LateFade);
    let ga_track_50 = render_growth_arrow(0.50, ArrowheadReveal::TrackTip);
    let ga_track_100 = render_growth_arrow(1.00, ArrowheadReveal::TrackTip);
    let ga_hidden_100 = render_growth_arrow(1.00, ArrowheadReveal::Hidden);
    assert_eq!(ga_track_100, resting);
    let ga_rest_green = count_color_in_rect(&resting, 285, 25, 550, 175, is_green);
    let ga_late_green = count_color_in_rect(&ga_late_50, 285, 25, 550, 175, is_green);
    let ga_track_green = count_color_in_rect(&ga_track_50, 285, 25, 550, 175, is_green);
    let ga_hidden_green = count_color_in_rect(&ga_hidden_100, 285, 25, 550, 175, is_green);
    assert!(
        ga_track_green > ga_late_green + 6,
        "growthArrow TrackTip at p=0.50 must paint tracking arrowhead (track={ga_track_green}, late={ga_late_green})"
    );
    assert!(
        ga_hidden_green < ga_rest_green,
        "growthArrow Hidden at p=1.0 must omit arrowhead (hidden={ga_hidden_green}, rest={ga_rest_green})"
    );

    // 4. 3-branch dashed `Bus` fan-out (zero floating drops + zero double-painted translucent junction).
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
    //    `0 px` dash drift + `TrackTip` + `Hidden`.
    let mut render_edge1 = |progress: f32, arrowhead: ArrowheadReveal| {
        session
            .render_frame(
                &p1(),
                Some(&FrameState {
                    overrides: vec![TargetOverride {
                        stroke_reveal: Some(StrokeReveal {
                            progress,
                            mode: StrokeRevealMode::Sequential,
                            arrowhead,
                            markers: MarkerReveal::AtEnd,
                        }),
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
    let edge_0 = render_edge1(0.0, ArrowheadReveal::LateFade);
    let edge_50 = render_edge1(0.50, ArrowheadReveal::LateFade);
    let edge_75 = render_edge1(0.75, ArrowheadReveal::LateFade);
    let edge_track_50 = render_edge1(0.50, ArrowheadReveal::TrackTip);
    let edge_100 = render_edge1(1.00, ArrowheadReveal::LateFade);
    let edge_hidden = render_edge1(1.00, ArrowheadReveal::Hidden);
    assert_eq!(
        count_color_in_rect(&edge_0, 235, 195, 320, 275, is_green),
        0,
        "dashed edge connector 1 at p=0.0 must emit zero green pixels"
    );
    assert_eq!(edge_100, resting);
    let edge_rest_px = count_color_in_rect(&resting, 235, 195, 320, 275, is_green);
    let edge_50_px = count_color_in_rect(&edge_50, 235, 195, 320, 275, is_green);
    let edge_75_px = count_color_in_rect(&edge_75, 235, 195, 320, 275, is_green);
    let edge_track_px = count_color_in_rect(&edge_track_50, 235, 195, 320, 275, is_green);
    let edge_hidden_px = count_color_in_rect(&edge_hidden, 235, 195, 320, 275, is_green);
    assert!(edge_50_px > 10 && edge_75_px > edge_50_px);
    assert!(
        edge_track_px > edge_50_px + 6,
        "dashed edge connector 1 TrackTip at p=0.50 must paint tracking arrowhead (track={edge_track_px}, late={edge_50_px})"
    );
    assert!(
        edge_hidden_px < edge_rest_px,
        "dashed edge connector 1 Hidden at p=1.0 must omit arrowhead (hidden={edge_hidden_px}, rest={edge_rest_px})"
    );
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
// Scenario 6: RTL- and BiDi-safe logical `ShapedGlyph.text_range` `typewriter`
// ============================================================================

#[cfg(feature = "raster")]
#[test]
fn inc3_scenario_6_rtl_bidi_cjk_typewriter_underline_clip_and_cursor() {
    let mut fonts = default_latin_fonts();
    fonts.register(build_synthetic_cjk_font()).unwrap();
    fonts.register(build_synthetic_arabic_font()).unwrap();
    let images = ImageAssets::new();

    let mut themes = chart_themes();
    themes["light"]["fonts"]["multi"] = json!(["Instrument Sans", "Test CJK", "Test Arabic"]);
    themes["light"]["textStyles"]["multi"] = json!({
        "fontRole": "multi",
        "size": 16.0,
        "weight": 400,
        "leading": 24.0,
        "color": "ink",
        "linkColor": "#dc2626",
        "linkUnderline": true
    });

    let spec = json!({
        "defaultPageSize": { "width": 360.0, "height": 260.0 },
        "themes": themes,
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
                                "type": "text",
                                "id": "ltr-link",
                                "textStyle": "multi",
                                "runs": [
                                    { "type": "text", "text": "Go " },
                                    {
                                        "type": "link",
                                        "href": "https://example.com",
                                        "runs": [{ "type": "text", "text": "ABCDEFGH" }]
                                    },
                                    { "type": "text", "text": " end" }
                                ]
                            }
                        },
                        {
                            "node": {
                                "type": "text",
                                "id": "cjk-txt",
                                "textStyle": "multi",
                                "runs": [{ "type": "text", "text": "\u{4E2D}\u{6587}\u{4E2D}\u{6587}" }]
                            }
                        },
                        {
                            "node": {
                                "type": "text",
                                "id": "rtl-txt",
                                "textStyle": "multi",
                                "runs": [{ "type": "text", "text": "\u{0627}\u{0628}\u{062A}\u{0627}\u{0628}\u{062A}" }]
                            }
                        },
                        {
                            "node": {
                                "type": "text",
                                "id": "bidi-txt",
                                "textStyle": "multi",
                                "runs": [{ "type": "text", "text": "Hi \u{0627}\u{0628}\u{062A} ok" }]
                            }
                        },
                        {
                            "node": {
                                "type": "list",
                                "id": "tw-list",
                                "textStyle": "multi",
                                "marker": { "type": "disc", "size": 5.0 },
                                "indent": 14.0,
                    "subIndent": 14.0,
                                "markerColor": "#2563eb",
                                "items": [
                                    { "runs": [{ "type": "text", "text": "Alpha Beta Gamma" }] }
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

    let x_bounds_in_y = |frame: &RasterFrame, y0: u32, y1: u32| -> Option<(u32, u32)> {
        let mut min_x = u32::MAX;
        let mut max_x = 0_u32;
        for y in y0..y1 {
            for x in 0..frame.width() {
                let p = px(frame, x, y);
                if p[0] < 245 || p[1] < 245 || p[2] < 245 {
                    min_x = min_x.min(x);
                    max_x = max_x.max(x);
                }
            }
        }
        (min_x <= max_x).then_some((min_x, max_x))
    };

    // 1. LTR link underline clipping + right-edge green cursor.
    let is_red = |p: [u8; 4]| p[0] > 180 && p[1] < 100 && p[2] < 100;
    let is_green = |p: [u8; 4]| p[1] > 140 && p[0] < 80 && p[2] < 100;
    let ltr_half = session
        .render_frame(
            &p1(),
            Some(&FrameState {
                overrides: vec![TargetOverride {
                    text_reveal: Some(TextReveal {
                        cutoff: TextRevealCutoff::ByteOffset { bytes: 7 },
                        cursor: Some(TextCursor {
                            width: 2.0,
                            color: Some("#16a34a".to_owned()),
                            opacity: 1.0,
                        }),
                    }),
                    ..ov(FrameTarget::Node {
                        id: "ltr-link".to_owned(),
                    })
                }],
                ..Default::default()
            }),
        )
        .unwrap();
    assert!(count_color_in_rect(&resting, 90, 10, 200, 36, is_red) > 10);
    assert_eq!(
        count_color_in_rect(&ltr_half, 90, 10, 200, 36, is_red),
        0,
        "unrevealed link glyphs & underline past x=90 must emit zero red pixels"
    );
    assert!(
        count_color_in_rect(&ltr_half, 40, 10, 120, 36, is_green) >= 16,
        "expected visible green LTR typewriter cursor"
    );

    // 2. CJK per-scalar `Word` stepping + mid-cluster `ByteOffset`.
    let cjk_mid_byte = session
        .render_frame(
            &p1(),
            Some(&FrameState {
                overrides: vec![TargetOverride {
                    text_reveal: Some(TextReveal {
                        cutoff: TextRevealCutoff::ByteOffset { bytes: 4 },
                        cursor: None,
                    }),
                    ..ov(FrameTarget::Node {
                        id: "cjk-txt".to_owned(),
                    })
                }],
                ..Default::default()
            }),
        )
        .unwrap();
    let cjk_exact_cluster = session
        .render_frame(
            &p1(),
            Some(&FrameState {
                overrides: vec![TargetOverride {
                    text_reveal: Some(TextReveal {
                        cutoff: TextRevealCutoff::ByteOffset { bytes: 6 },
                        cursor: None,
                    }),
                    ..ov(FrameTarget::Node {
                        id: "cjk-txt".to_owned(),
                    })
                }],
                ..Default::default()
            }),
        )
        .unwrap();
    assert_eq!(
        cjk_mid_byte, cjk_exact_cluster,
        "mid-cluster ByteOffset(4) inside 3-byte CJK scalar (3..6) must snap forward cleanly to ByteOffset(6)"
    );
    let cjk_word_50 = session
        .render_frame(
            &p1(),
            Some(&FrameState {
                overrides: vec![TargetOverride {
                    text_reveal: Some(TextReveal {
                        cutoff: TextRevealCutoff::Progress {
                            unit: TextRevealUnit::Word,
                            progress: 0.5,
                        },
                        cursor: None,
                    }),
                    ..ov(FrameTarget::Node {
                        id: "cjk-txt".to_owned(),
                    })
                }],
                ..Default::default()
            }),
        )
        .unwrap();
    let cjk_ink_full = count_non_white_in_rect(&resting, 10, 42, 200, 72);
    let cjk_ink_50 = count_non_white_in_rect(&cjk_word_50, 10, 42, 200, 72);
    assert!(cjk_ink_50 > 0 && cjk_ink_50 < cjk_ink_full);

    // 3. RTL Arabic pinning (`0 px` horizontal shift) + left-edge cursor.
    let (rtl_min_x, rtl_max_x) =
        x_bounds_in_y(&resting, 74, 108).expect("RTL text should render resting glyphs");
    let rtl_mid_x = (rtl_min_x + rtl_max_x) / 2;

    let rtl_half_nocursor = session
        .render_frame(
            &p1(),
            Some(&FrameState {
                overrides: vec![TargetOverride {
                    text_reveal: Some(TextReveal {
                        cutoff: TextRevealCutoff::Progress {
                            unit: TextRevealUnit::Char,
                            progress: 0.5,
                        },
                        cursor: None,
                    }),
                    ..ov(FrameTarget::Node {
                        id: "rtl-txt".to_owned(),
                    })
                }],
                ..Default::default()
            }),
        )
        .unwrap();
    let (half_min_x, half_max_x) =
        x_bounds_in_y(&rtl_half_nocursor, 74, 108).expect("half-revealed RTL should have ink");
    assert_eq!(
        half_max_x, rtl_max_x,
        "revealed RTL glyphs must stay pinned at exact resting right edge (0 px shift)"
    );
    assert!(half_min_x > rtl_min_x + 8);
    assert!(
        rect_pixels_equal(
            &resting,
            &rtl_half_nocursor,
            rtl_mid_x + 4,
            74,
            rtl_max_x + 2,
            108
        ),
        "revealed RTL right-side glyphs must match resting pixels bit-for-bit"
    );

    let rtl_half_cursor = session
        .render_frame(
            &p1(),
            Some(&FrameState {
                overrides: vec![TargetOverride {
                    text_reveal: Some(TextReveal {
                        cutoff: TextRevealCutoff::Progress {
                            unit: TextRevealUnit::Char,
                            progress: 0.5,
                        },
                        cursor: Some(TextCursor {
                            width: 2.0,
                            color: Some("#16a34a".to_owned()),
                            opacity: 1.0,
                        }),
                    }),
                    ..ov(FrameTarget::Node {
                        id: "rtl-txt".to_owned(),
                    })
                }],
                ..Default::default()
            }),
        )
        .unwrap();
    assert!(
        count_color_in_rect(
            &rtl_half_cursor,
            half_min_x.saturating_sub(8),
            74,
            half_min_x + 2,
            108,
            is_green
        ) >= 16,
        "RTL typewriter cursor must appear on LEFT edge of active RTL cluster"
    );
    assert_eq!(
        count_color_in_rect(
            &rtl_half_cursor,
            rtl_max_x.saturating_sub(2),
            74,
            rtl_max_x + 8,
            108,
            is_green
        ),
        0,
        "RTL typewriter cursor must NOT appear on right edge"
    );

    // 4. `Line` unit at `progress = 0.0` (cursor at line 0 logical start) + `ListItem` `TextReveal`.
    let bidi_zero_cursor = session
        .render_frame(
            &p1(),
            Some(&FrameState {
                overrides: vec![
                    TargetOverride {
                        text_reveal: Some(TextReveal {
                            cutoff: TextRevealCutoff::Progress {
                                unit: TextRevealUnit::Line,
                                progress: 0.0,
                            },
                            cursor: Some(TextCursor {
                                width: 2.0,
                                color: Some("#16a34a".to_owned()),
                                opacity: 1.0,
                            }),
                        }),
                        ..ov(FrameTarget::Node {
                            id: "bidi-txt".to_owned(),
                        })
                    },
                    TargetOverride {
                        text_reveal: Some(TextReveal {
                            cutoff: TextRevealCutoff::Progress {
                                unit: TextRevealUnit::Word,
                                progress: 0.34,
                            },
                            cursor: None,
                        }),
                        ..ov(FrameTarget::ListItem {
                            id: "tw-list".to_owned(),
                            index: 0,
                        })
                    },
                ],
                ..Default::default()
            }),
        )
        .unwrap();
    assert!(
        count_color_in_rect(&bidi_zero_cursor, 8, 108, 20, 142, is_green) >= 16,
        "cutoff == 0 must paint cursor at line 0 logical start"
    );
    let is_blue = |p: [u8; 4]| p[2] > 180 && p[0] < 100;
    assert!(count_color_in_rect(&bidi_zero_cursor, 10, 140, 35, 185, is_blue) > 4);
    assert!(
        count_non_white_in_rect(&bidi_zero_cursor, 80, 140, 260, 185)
            < count_non_white_in_rect(&resting, 80, 140, 260, 185)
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

        // 2. `focusRow`: body row 2 (`total`) at `1.0`, siblings at `0.25` -> crisp `totalTop` border at `1.0`!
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
                        stroke_style: StrokeStyle::Solid,
                        fill_color: None,
                        padding: 4.0,
                        radius: 4.0,
                        opacity: 1.0,
                        scale: 1.0,
                    }],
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
fn inc3_regression_leading_newline_cutoff_zero_renders_typewriter_cursor() {
    let fonts = default_latin_fonts();
    let images = ImageAssets::new();

    let spec = json!({
        "defaultPageSize": { "width": 240.0, "height": 120.0 },
        "themes": chart_themes(),
        "defaultTheme": "light",
        "pages": [{
            "type": "page",
            "id": "p1",
            "root": {
                "type": "box",
                "padding": { "top": 10.0, "right": 10.0, "bottom": 10.0, "left": 10.0 },
                "child": {
                    "type": "text",
                    "id": "nl-txt",
                    "textStyle": "body",
                    "runs": [{ "type": "text", "text": "\nHello world" }]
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

    let is_green = |p: [u8; 4]| p[1] > 140 && p[0] < 80 && p[2] < 100;
    let is_dark_text = |p: [u8; 4]| p[0] < 80 && p[1] < 80 && p[2] < 80;

    for cutoff in [
        TextRevealCutoff::ByteOffset { bytes: 0 },
        TextRevealCutoff::Progress {
            unit: TextRevealUnit::Char,
            progress: 0.0,
        },
    ] {
        let frame = session
            .render_frame(
                &p1(),
                Some(&FrameState {
                    overrides: vec![TargetOverride {
                        text_reveal: Some(TextReveal {
                            cutoff,
                            cursor: Some(TextCursor {
                                width: 2.0,
                                color: Some("#16a34a".to_owned()),
                                opacity: 1.0,
                            }),
                        }),
                        ..ov(FrameTarget::Node {
                            id: "nl-txt".to_owned(),
                        })
                    }],
                    ..Default::default()
                }),
            )
            .unwrap();
        assert_all_opaque(&frame);

        let cursor_px = count_color_in_rect(&frame, 8, 8, 24, 34, is_green);
        assert!(
            cursor_px >= 12,
            "cutoff == 0 ({cutoff:?}) on \"\\nHello world\" must render visible cursor on line 0 (got {cursor_px} px)"
        );
        assert_eq!(
            count_color_in_rect(&frame, 0, 0, 240, 120, is_dark_text),
            0,
            "cutoff == 0 must not reveal any text glyphs"
        );
    }
}

#[cfg(feature = "raster")]
#[test]
fn inc3_regression_chart_arrowhead_track_tip_under_opacity() {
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

    let mut render_mark = |arrowhead: ArrowheadReveal| {
        session
            .render_frame(
                &p1(),
                Some(&FrameState {
                    overrides: vec![TargetOverride {
                        opacity: Some(0.5),
                        stroke_reveal: Some(StrokeReveal {
                            progress: 0.5,
                            mode: StrokeRevealMode::Sequential,
                            arrowhead,
                            markers: MarkerReveal::AtEnd,
                        }),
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

    let late_fade = render_mark(ArrowheadReveal::LateFade);
    let track_tip = render_mark(ArrowheadReveal::TrackTip);
    assert_all_opaque(&late_fade);
    assert_all_opaque(&track_tip);

    // At p=0.5, LateFade hides the arrowhead (opacity 0), while TrackTip paints the re-oriented
    // green arrowhead at the active tip under opacity 0.5 (`#16a34a` over white ≈ `(139, 209, 165)`).
    let mut diff_px = 0_usize;
    let mut tinted_green_diff_px = 0_usize;
    for y in 0..180 {
        for x in 0..320 {
            let a = px(&late_fade, x, y);
            let b = px(&track_tip, x, y);
            if a != b {
                diff_px += 1;
                if u16::from(b[1]) > u16::from(b[0]) + 20 && u16::from(b[1]) > u16::from(b[2]) + 10
                {
                    tinted_green_diff_px += 1;
                }
            }
        }
    }
    assert!(
        diff_px >= 12 && tinted_green_diff_px >= 8,
        "TrackTip arrowhead under opacity 0.5 must render visibly at the active tip (diff_px={diff_px}, tinted_green_diff_px={tinted_green_diff_px})"
    );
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
