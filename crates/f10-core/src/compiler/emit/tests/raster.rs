//! Integration tests for Pass 4 resting-state rasterization (`RasterSession`, PNG output,
//! Scenarios 1–9 including all 12 node types, all 18 chart presets + 11 marks, and feature gates).

#[cfg(feature = "raster")]
use std::num::NonZeroU32;

#[cfg(feature = "raster")]
use serde_json::Value;
use serde_json::json;

use super::*;
#[cfg(feature = "raster")]
use crate::charts::ChartPrimitive;
use crate::compiler::emit::{DEFAULT_RASTER_SCALE, RasterOptions, RasterSize};
#[cfg(feature = "raster")]
use crate::compiler::emit::{MAX_RASTER_EDGE_PX, MAX_RASTER_SCALE};
#[cfg(feature = "raster")]
use crate::compiler::layout::LaidOutNodeKind;
#[cfg(feature = "raster")]
use crate::error::EmitTarget;

#[cfg(feature = "raster")]
use crate::images::{DecodedPixelFormat, decode_png_pixels};
#[cfg(all(feature = "raster", feature = "svg"))]
use crate::test_support::image_fixtures::make_svgz;
#[cfg(feature = "raster")]
use crate::test_support::image_fixtures::{
    JpegColorMode, TiffByteOrder, make_asymmetric_jpeg, make_png_rgb, make_png_rgba, make_webp_rgb,
    make_webp_rgba,
};

#[cfg(feature = "raster")]
fn p1() -> PageSelector {
    PageSelector::Number(NonZeroU32::new(1).unwrap())
}

#[cfg(feature = "raster")]
fn assert_opaque_rgba_and_png_roundtrip(
    session: &mut crate::raster::RasterSession,
    selector: &PageSelector,
) -> (crate::raster::RasterFrame, Vec<u8>) {
    let expected_size = session.page_pixel_size(selector).unwrap();
    let frame = session.render_frame(selector, None).unwrap();
    assert_eq!((frame.width(), frame.height()), expected_size);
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
            .all(|px| px[3] == 255),
        "every rendered pixel must be opaque (alpha == 255)"
    );

    let png_bytes = session.render_png(selector, None).unwrap();
    assert!(
        png_bytes.starts_with(b"\x89PNG\r\n\x1a\n"),
        "render_png must emit valid PNG signature"
    );
    let decoded = decode_png_pixels(&png_bytes).unwrap();
    assert_eq!((decoded.width, decoded.height), expected_size);
    assert_eq!(decoded.format, DecodedPixelFormat::Rgba8);
    assert_eq!(
        decoded.pixels,
        frame.pixels(),
        "decoded PNG RGBA8 must match render_frame().pixels() byte-for-byte"
    );
    (frame, png_bytes)
}

#[cfg(feature = "raster")]
fn px(frame: &crate::raster::RasterFrame, x: u32, y: u32) -> [u8; 4] {
    let off = ((y * frame.width() + x) * 4) as usize;
    let d = frame.pixels();
    [d[off], d[off + 1], d[off + 2], d[off + 3]]
}

#[cfg(feature = "raster")]
fn full_chart_themes() -> Value {
    let mut themes = base_themes();
    themes["light"]["chart"] = json!({
        "fontRole": "sans",
        "series": ["accent", "#10b981", "#f59e0b", "#8b5cf6"],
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
        "compactThresholds": { "narrowWidth": 220.0, "shortHeight": 140.0 },
        "minPlotSize": { "width": 60.0, "height": 40.0 },
        "typography": {
            "regular": { "tickSize": 8.0, "axisLabelSize": 8.5, "valueSize": 8.0, "legendSize": 8.0 },
            "compact": { "tickSize": 7.0, "axisLabelSize": 7.5, "valueSize": 7.0, "legendSize": 7.0 }
        }
    });
    themes
}

#[test]
fn raster_options_serde_roundtrip_defaults_and_rejects_unknown_fields() {
    let parsed_empty: RasterOptions = serde_json::from_str("{}").unwrap();
    assert_eq!(parsed_empty, RasterOptions::default());
    assert_eq!(
        parsed_empty.size,
        RasterSize::Scale {
            scale: DEFAULT_RASTER_SCALE
        }
    );

    let scale_json = r#"{"size":{"type":"scale","scale":1.5}}"#;
    assert_eq!(
        serde_json::from_str::<RasterOptions>(scale_json).unwrap(),
        RasterOptions {
            size: RasterSize::Scale { scale: 1.5 }
        }
    );

    let canvas_json = r#"{"size":{"type":"canvas","width":1920,"height":1080}}"#;
    assert_eq!(
        serde_json::from_str::<RasterOptions>(canvas_json).unwrap(),
        RasterOptions {
            size: RasterSize::Canvas {
                width: 1920,
                height: 1080
            }
        }
    );

    // Unknown fields and invalid variant tags are rejected by serde.
    assert!(serde_json::from_str::<RasterOptions>(r#"{"unknown":true}"#).is_err());
    assert!(
        serde_json::from_str::<RasterOptions>(r#"{"size":{"type":"pixel","scale":1}}"#).is_err()
    );
    assert!(
        serde_json::from_str::<RasterOptions>(r#"{"size":{"type":"scale","scale":1,"extra":2}}"#)
            .is_err()
    );
    assert!(
        serde_json::from_str::<RasterOptions>(r#"{"size":{"type":"canvas","width":100}}"#).is_err()
    );
}

#[cfg(feature = "raster")]
#[test]
fn scenario_1_opaque_frame_and_png_roundtrip_across_page_fills_and_size_modes() {
    let fonts = default_latin_fonts();
    let images = ImageAssets::new();
    let spec = json!({
        "defaultPageSize": { "width": 320.0, "height": 180.0 },
        "themes": base_themes(),
        "defaultTheme": "light",
        "pages": [
            { "type": "page", "id": "omitted" },
            {
                "type": "page",
                "id": "semi-solid",
                "fill": { "type": "solid", "color": "#11182780" }
            },
            {
                "type": "page",
                "id": "gradient",
                "fill": {
                    "type": "linearGradient",
                    "start": { "x": 0.0, "y": 0.0 },
                    "end": { "x": 1.0, "y": 1.0 },
                    "stops": [
                        { "offset": 0.0, "color": "#2563eb" },
                        { "offset": 1.0, "color": "#f8fafc" }
                    ]
                }
            }
        ]
    });

    let compiled = compile(&spec.to_string(), &fonts, &images).unwrap();
    let mut scale_sess = compiled.raster_session(&RasterOptions::default()).unwrap();
    let mut canvas_sess = compiled
        .raster_session(&RasterOptions {
            size: RasterSize::Canvas {
                width: 640,
                height: 360,
            },
        })
        .unwrap();

    for id in ["omitted", "semi-solid", "gradient"] {
        let sel = PageSelector::Id(id.to_owned());
        let (f_scale, png_scale) = assert_opaque_rgba_and_png_roundtrip(&mut scale_sess, &sel);
        let (f_canvas, png_canvas) = assert_opaque_rgba_and_png_roundtrip(&mut canvas_sess, &sel);
        assert_eq!((f_scale.width(), f_scale.height()), (640, 360));
        assert_eq!(f_scale, f_canvas);
        assert_eq!(png_scale, png_canvas);
    }

    // Check semi-transparent #11182780 composited over #FFFFFF -> non-white, non-black, alpha=255.
    let semi = scale_sess
        .render_frame(&PageSelector::Id("semi-solid".to_owned()), None)
        .unwrap();
    let c = px(&semi, 100, 100);
    assert_eq!(c[3], 255);
    assert!(c[0] > 120 && c[0] < 150 && c[1] > 125 && c[1] < 155 && c[2] > 135 && c[2] < 165);
}

#[cfg(feature = "raster")]
#[test]
fn scenario_2_canvas_letterboxing_page_fill_mattes_and_mediabox_clipping() {
    let fonts = default_latin_fonts();
    let images = ImageAssets::new();

    // 600x600pt (1:1) page with dark solid fill and a red child box extending past the page edge via diagram/layer
    // rendered into 1200x600 (2:1) Canvas -> scale=1.0, page centered at x=300..900.
    let spec = json!({
        "defaultPageSize": { "width": 600.0, "height": 600.0 },
        "themes": base_themes(),
        "defaultTheme": "light",
        "pages": [
            {
                "type": "page",
                "id": "solid-matte",
                "fill": { "type": "solid", "color": "#0f172a" },
                "root": {
                    "type": "box",
                    "width": 600.0,
                    "height": 600.0,
                    "fill": { "type": "solid", "color": "#dc2626" }
                }
            },
            {
                "type": "page",
                "id": "grad-matte",
                "fill": {
                    "type": "linearGradient",
                    "start": { "x": 0.0, "y": 0.0 },
                    "end": { "x": 1.0, "y": 0.0 },
                    "stops": [
                        { "offset": 0.0, "color": "#1d4ed8" },
                        { "offset": 1.0, "color": "#16a34a" }
                    ]
                },
                "root": {
                    "type": "box",
                    "width": 600.0,
                    "height": 600.0,
                    "stroke": {
                        "top": { "weight": 8.0, "color": "#ffffff" },
                        "right": { "weight": 8.0, "color": "#ffffff" },
                        "bottom": { "weight": 8.0, "color": "#ffffff" },
                        "left": { "weight": 8.0, "color": "#ffffff" }
                    }
                }
            },
            {
                "type": "page",
                "id": "edge-bleed",
                "fill": { "type": "solid", "color": "#0f172a" },
                "root": {
                    "type": "diagram",
                    "child": {
                        "type": "box",
                        "width": 600.0,
                        "height": 600.0,
                        "child": {
                            "type": "layer",
                            "children": [
                                {
                                    "inset": { "top": 100.0, "left": 0.0, "right": 0.0, "bottom": 0.0 },
                                    "node": { "type": "box", "anchor": "lt", "width": 40.0, "height": 40.0, "fill": { "type": "solid", "color": "#334155" } }
                                },
                                {
                                    "inset": { "top": 460.0, "left": 0.0, "right": 0.0, "bottom": 0.0 },
                                    "node": { "type": "box", "anchor": "lb", "width": 40.0, "height": 40.0, "fill": { "type": "solid", "color": "#334155" } }
                                },
                                {
                                    "inset": { "top": 100.0, "left": 560.0, "right": 0.0, "bottom": 0.0 },
                                    "node": { "type": "box", "anchor": "rt", "width": 40.0, "height": 40.0, "fill": { "type": "solid", "color": "#334155" } }
                                },
                                {
                                    "inset": { "top": 460.0, "left": 560.0, "right": 0.0, "bottom": 0.0 },
                                    "node": { "type": "box", "anchor": "rb", "width": 40.0, "height": 40.0, "fill": { "type": "solid", "color": "#334155" } }
                                }
                            ]
                        }
                    },
                    "connectors": [
                        {
                            "type": "edge",
                            "from": { "anchor": "lt", "side": "bottom", "at": 0.0 },
                            "to": { "anchor": "lb", "side": "top", "at": 0.0 },
                            "stroke": { "weight": 10.0, "color": "#dc2626" },
                            "startArrow": "triangle",
                            "endArrow": "triangle"
                        },
                        {
                            "type": "edge",
                            "from": { "anchor": "rt", "side": "bottom", "at": 1.0 },
                            "to": { "anchor": "rb", "side": "top", "at": 1.0 },
                            "stroke": { "weight": 10.0, "color": "#dc2626" },
                            "startArrow": "triangle",
                            "endArrow": "triangle"
                        }
                    ]
                }
            }
        ]
    });

    let compiled = compile(&spec.to_string(), &fonts, &images).unwrap();
    assert!(
        compiled.diagnostics().is_empty(),
        "unexpected diagnostics on scenario_2 pages: {:?}",
        compiled.diagnostics()
    );
    let mut session = compiled
        .raster_session(&RasterOptions {
            size: RasterSize::Canvas {
                width: 1200,
                height: 600,
            },
        })
        .unwrap();

    // Solid matte page: left (0..300) and right (900..1200) carry #0f172a; middle (300..900) carries #dc2626.
    let (solid_frame, _) = assert_opaque_rgba_and_png_roundtrip(
        &mut session,
        &PageSelector::Id("solid-matte".to_owned()),
    );
    assert_eq!(px(&solid_frame, 10, 300), [0x0f, 0x17, 0x2a, 255]);
    assert_eq!(px(&solid_frame, 298, 300), [0x0f, 0x17, 0x2a, 255]);
    assert_eq!(px(&solid_frame, 302, 300), [0xdc, 0x26, 0x26, 255]);
    assert_eq!(px(&solid_frame, 898, 300), [0xdc, 0x26, 0x26, 255]);
    assert_eq!(px(&solid_frame, 902, 300), [0x0f, 0x17, 0x2a, 255]);
    assert_eq!(px(&solid_frame, 1190, 300), [0x0f, 0x17, 0x2a, 255]);

    // Gradient matte page: SpreadMode::Pad anchors gradient to placed page [300..900],
    // so left matte is solid start color (#1d4ed8) and right matte is solid end color (#16a34a).
    let (grad_frame, _) = assert_opaque_rgba_and_png_roundtrip(
        &mut session,
        &PageSelector::Id("grad-matte".to_owned()),
    );
    assert_eq!(px(&grad_frame, 50, 300), [0x1d, 0x4e, 0xd8, 255]);
    assert_eq!(px(&grad_frame, 1150, 300), [0x16, 0xa3, 0x4a, 255]);
    // White border sits inside [300..900] and never bleeds into x=298 or x=902.
    assert_eq!(px(&grad_frame, 304, 300), [255, 255, 255, 255]);
    assert_eq!(px(&grad_frame, 298, 300), [0x1d, 0x4e, 0xd8, 255]);
    assert_eq!(px(&grad_frame, 902, 300), [0x16, 0xa3, 0x4a, 255]);

    // Edge-bleed page: thick red diagram edges (weight=10, half-width=5pt) + triangle arrowheads
    // (half-width=14pt) sit directly along x=0 and x=600. Without MediaBox clipping they would
    // bleed 14px into both mattes (x=286..300 and x=900..914).
    let (bleed_frame, _) = assert_opaque_rgba_and_png_roundtrip(
        &mut session,
        &PageSelector::Id("edge-bleed".to_owned()),
    );
    // Every pixel in both matte strips [0..300) and [900..1200) must preserve exact Page.fill (#0f172a).
    for y in 0..600 {
        for x in (0..300).chain(900..1200) {
            assert_eq!(
                px(&bleed_frame, x, y),
                [0x0f, 0x17, 0x2a, 255],
                "MediaBox clip leaked edge/arrowhead ink into matte at ({x}, {y})"
            );
        }
    }
    // Interior pixels immediately inside the placed page rect must carry exact red stroke & arrowhead ink.
    assert_eq!(px(&bleed_frame, 302, 300), [0xdc, 0x26, 0x26, 255]);
    assert_eq!(px(&bleed_frame, 897, 300), [0xdc, 0x26, 0x26, 255]);
    assert_eq!(px(&bleed_frame, 308, 166), [0xdc, 0x26, 0x26, 255]);
    assert_eq!(px(&bleed_frame, 308, 434), [0xdc, 0x26, 0x26, 255]);
    assert_eq!(px(&bleed_frame, 891, 166), [0xdc, 0x26, 0x26, 255]);
    assert_eq!(px(&bleed_frame, 891, 434), [0xdc, 0x26, 0x26, 255]);
}

#[cfg(feature = "raster")]
#[test]
fn scenario_3_all_12_node_primitives_render_with_emit_pdf_z_order_parity() {
    let fonts = default_latin_fonts();
    let mut images = ImageAssets::new();
    images.insert("thumb", make_png_rgb(16, 12));

    let mut themes = full_chart_themes();
    themes["light"]["tableStyles"]["grid"] = json!({
        "cellPadding": { "top": 4.0, "right": 6.0, "bottom": 4.0, "left": 6.0 },
        "headerPadding": { "top": 4.0, "right": 6.0, "bottom": 4.0, "left": 6.0 },
        "valign": "center",
        "textStyle": "body",
        "headerTextStyle": "body",
        "sectionTextStyle": "body",
        "subtotalTextStyle": "body",
        "totalTextStyle": "body",
        "headerFill": {
            "type": "linearGradient",
            "start": { "x": 0.0, "y": 0.0 },
            "end": { "x": 1.0, "y": 0.0 },
            "stops": [
                { "offset": 0.0, "color": "#dbeafe" },
                { "offset": 1.0, "color": "#eff6ff" }
            ]
        },
        "topRule": { "type": "solid", "weight": 1.5, "color": "#111827" },
        "headerBottom": { "type": "dashed", "weight": 1.0, "color": "#2563eb" },
        "rowRule": { "type": "dotted", "weight": 1.0, "color": "#64748b" },
        "bottomRule": { "type": "double", "weight": 1.0, "gap": 1.5, "color": "#dc2626" },
        "colRule": { "type": "solid", "weight": 2.0, "color": "#16a34a" }
    });
    themes["light"]["textStyles"]["body"]["linkColor"] = json!("accent");
    themes["light"]["textStyles"]["body"]["linkUnderline"] = json!(true);

    let top_row = json!({
        "type": "row",
        "gap": 10.0,
        "children": [
            {
                "node": {
                    "type": "box",
                    "width": 16.0,
                    "height": 16.0,
                    "radius": 4.0,
                    "stroke": {
                        "top": { "weight": 8.0, "color": "#2563eb" },
                        "right": { "weight": 8.0, "color": "#2563eb" },
                        "bottom": { "weight": 8.0, "color": "#2563eb" },
                        "left": { "weight": 8.0, "color": "#2563eb" }
                    }
                }
            },
            {
                "node": {
                    "type": "box",
                    "width": 80.0,
                    "height": 28.0,
                    "stroke": {
                        "top": { "weight": 2.0, "color": "#dc2626", "style": "solid" },
                        "right": { "weight": 2.0, "color": "#16a34a", "style": "dashed" },
                        "bottom": { "weight": 2.0, "color": "#2563eb", "style": "dotted" },
                        "left": { "weight": 2.0, "color": "#111827", "style": "solid" }
                    },
                    "child": {
                        "type": "text",
                        "textStyle": "body",
                        "runs": [
                            { "type": "strong", "runs": [{ "type": "text", "text": "B" }] },
                            { "type": "emph", "runs": [{ "type": "text", "text": "I" }] },
                            { "type": "sup", "runs": [{ "type": "text", "text": "2" }] },
                            { "type": "text", "text": " " },
                            {
                                "type": "link",
                                "href": "https://example.com",
                                "runs": [{ "type": "text", "text": "L" }]
                            }
                        ]
                    }
                }
            },
            {
                "size": { "type": "flex", "weight": 1.0 },
                "node": {
                    "type": "rule",
                    "direction": "horizontal",
                    "weight": 2.0,
                    "color": "#111827",
                    "startArrow": "triangle",
                    "endArrow": "triangle"
                }
            },
            {
                "node": {
                    "type": "box",
                    "width": 20.0,
                    "height": 28.0,
                    "child": {
                        "type": "rule",
                        "direction": "vertical",
                        "weight": 2.0,
                        "color": "#2563eb",
                        "endArrow": "triangle"
                    }
                }
            },
            {
                "node": {
                    "type": "box",
                    "width": 32.0,
                    "height": 24.0,
                    "child": { "type": "image", "key": "thumb", "fit": "contain" }
                }
            }
        ]
    });

    let lists_grid = json!({
        "type": "grid",
        "columns": [
            { "type": "fr", "weight": 1.0 },
            { "type": "fr", "weight": 1.0 },
            { "type": "fr", "weight": 1.0 },
            { "type": "fr", "weight": 1.0 }
        ],
        "rows": [{ "type": "auto" }],
        "colGap": 8.0,
        "children": [
            {
                "col": 0, "row": 0,
                "node": {
                    "type": "list",
                    "textStyle": "body",
                    "indent": 12.0,
                    "subIndent": 12.0,
                    "marker": { "type": "disc", "size": 4.0 },
                    "items": [{
                        "runs": [{ "type": "text", "text": "Disc" }],
                        "children": [{ "runs": [{ "type": "text", "text": "Nested" }] }]
                    }]
                }
            },
            {
                "col": 1, "row": 0,
                "node": {
                    "type": "list",
                    "textStyle": "body",
                    "indent": 12.0,
                    "subIndent": 12.0,
                    "marker": { "type": "square", "size": 4.0 },
                    "items": [{ "runs": [{ "type": "text", "text": "Square" }] }]
                }
            },
            {
                "col": 2, "row": 0,
                "node": {
                    "type": "list",
                    "textStyle": "body",
                    "indent": 12.0,
                    "subIndent": 12.0,
                    "marker": { "type": "dash", "width": 6.0, "thickness": 1.5 },
                    "items": [{ "runs": [{ "type": "text", "text": "Dash" }] }]
                }
            },
            {
                "col": 3, "row": 0,
                "node": {
                    "type": "list",
                    "textStyle": "body",
                    "indent": 16.0,
                    "subIndent": 16.0,
                    "marker": { "type": "number" },
                    "items": [{ "runs": [{ "type": "text", "text": "Number" }] }]
                }
            }
        ]
    });

    let summary_table = json!({
        "type": "table",
        "tableStyle": "grid",
        "columns": [
            { "width": { "type": "fr", "weight": 1.0 } },
            { "width": { "type": "fr", "weight": 1.0 } }
        ],
        "headers": [{
            "cells": [
                { "runs": [{ "type": "text", "text": "Col A" }] },
                { "runs": [{ "type": "text", "text": "Col B" }] }
            ]
        }],
        "rows": [
            { "cells": [{ "runs": [{ "type": "text", "text": "R1A" }] }, { "runs": [{ "type": "text", "text": "R1B" }] }] },
            { "cells": [{ "runs": [{ "type": "text", "text": "R2A" }] }, { "runs": [{ "type": "text", "text": "R2B" }] }] }
        ]
    });

    let diagram_node = json!({
        "type": "diagram",
        "child": {
            "type": "box",
            "height": 150.0,
            "child": {
                "type": "layer",
                "children": [
                    {
                        "inset": { "top": 10.0, "left": 10.0, "right": 0.0, "bottom": 0.0 },
                        "node": { "type": "box", "anchor": "src", "width": 60.0, "height": 30.0, "fill": { "type": "solid", "color": "#dbeafe" } }
                    },
                    {
                        "inset": { "top": 10.0, "left": 180.0, "right": 0.0, "bottom": 0.0 },
                        "node": { "type": "box", "anchor": "dst1", "width": 60.0, "height": 30.0, "fill": { "type": "solid", "color": "#dcfce7" } }
                    },
                    {
                        "inset": { "top": 90.0, "left": 180.0, "right": 0.0, "bottom": 0.0 },
                        "node": { "type": "box", "anchor": "dst2", "width": 60.0, "height": 30.0, "fill": { "type": "solid", "color": "#fef3c7" } }
                    }
                ]
            }
        },
        "connectors": [
            {
                "type": "edge",
                "from": { "anchor": "src", "side": "right" },
                "to": { "anchor": "dst1", "side": "left" },
                "stroke": { "weight": 1.5, "color": "#111827" },
                "endArrow": "triangle",
                "labels": [{
                    "node": {
                        "type": "box",
                        "padding": { "top": 2.0, "right": 4.0, "bottom": 2.0, "left": 4.0 },
                        "fill": { "type": "solid", "color": "#ffffff" },
                        "child": { "type": "text", "textStyle": "body", "runs": [{ "type": "text", "text": "edge" }] }
                    }
                }]
            },
            {
                "type": "bus",
                "from": { "anchor": "src", "side": "bottom" },
                "stroke": { "weight": 1.5, "color": "#2563eb" },
                "endArrow": "triangle",
                "branches": [
                    {
                        "to": { "anchor": "dst2", "side": "top" },
                        "labels": [{
                            "node": {
                                "type": "text",
                                "textStyle": "body",
                                "runs": [{ "type": "text", "text": "bus" }]
                            }
                        }]
                    }
                ]
            }
        ]
    });

    let bottom_row = json!({
        "type": "row",
        "gap": 12.0,
        "children": [
            { "size": { "type": "flex", "weight": 1.0 }, "node": diagram_node },
            {
                "size": { "type": "flex", "weight": 1.0 },
                "node": {
                    "type": "box",
                    "height": 150.0,
                    "child": {
                        "type": "chart",
                        "spec": {
                            "type": "timelineBars",
                            "categories": ["Q1", "Q2", "Q3"],
                            "values": [10.0, 20.0, 15.0]
                        }
                    }
                }
            }
        ]
    });

    let spec = json!({
        "defaultPageSize": { "width": 720.0, "height": 540.0 },
        "themes": themes,
        "defaultTheme": "light",
        "pages": [{
            "type": "page",
            "id": "all-12",
            "root": {
                "type": "box",
                "padding": { "top": 12.0, "right": 12.0, "bottom": 12.0, "left": 12.0 },
                "child": {
                    "type": "stack",
                    "gap": 10.0,
                    "align": "stretch",
                    "children": [
                        { "node": top_row },
                        { "node": lists_grid },
                        { "node": summary_table },
                        { "node": bottom_row }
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
    let mut session = compiled.raster_session(&RasterOptions::default()).unwrap();
    let (frame, _) = assert_opaque_rgba_and_png_roundtrip(&mut session, &p1());
    // Uniform thick stroke box at (12, 12, 16x16, weight=8) at 2x scale -> solid #2563eb at center (40, 40).
    assert_eq!(px(&frame, 40, 40), [0x25, 0x63, 0xeb, 255]);
}

#[cfg(feature = "raster")]
#[test]
fn scenario_3_table_horizontal_rules_over_col_rule_and_double_border_bands() {
    let fonts = default_latin_fonts();
    let images = ImageAssets::new();

    let mut themes = base_themes();
    themes["light"]["textStyles"]["tiny"] = json!({
        "fontRole": "sans",
        "size": 8.0,
        "weight": 400,
        "leading": 10.0,
        "color": "ink"
    });
    themes["light"]["tableStyles"]["zcheck"] = json!({
        "cellPadding": { "top": 6.0, "right": 6.0, "bottom": 6.0, "left": 6.0 },
        "headerPadding": { "top": 6.0, "right": 6.0, "bottom": 6.0, "left": 6.0 },
        "valign": "center",
        "textStyle": "tiny",
        "headerTextStyle": "tiny",
        "sectionTextStyle": "tiny",
        "subtotalTextStyle": "tiny",
        "totalTextStyle": "tiny",
        "rowRule": { "type": "solid", "weight": 4.0, "color": "#2563eb" },
        "bottomRule": { "type": "double", "weight": 2.0, "gap": 4.0, "color": "#dc2626" },
        "colRule": { "type": "solid", "weight": 4.0, "color": "#16a34a" }
    });

    // Row 0: y=0..22 (6 + 10 + 6), rowRule: y=22..26 (blue), Row 1: y=26..48,
    // bottomRule (double weight=2, gap=4): band1 y=48..50 (red), gap y=50..54 (white), band2 y=54..56 (red).
    // colRule (green): x=50..54 running y=0..48 through rowRule.
    let spec = json!({
        "defaultPageSize": { "width": 140.0, "height": 80.0 },
        "themes": themes,
        "defaultTheme": "light",
        "pages": [{
            "type": "page",
            "root": {
                "type": "table",
                "tableStyle": "zcheck",
                "columns": [
                    { "width": { "type": "pt", "value": 50.0 } },
                    { "width": { "type": "pt", "value": 50.0 } }
                ],
                "rows": [
                    { "cells": [{ "runs": [{ "type": "text", "text": "A" }] }, { "runs": [{ "type": "text", "text": "B" }] }] },
                    { "cells": [{ "runs": [{ "type": "text", "text": "C" }] }, { "runs": [{ "type": "text", "text": "D" }] }] }
                ]
            }
        }]
    });

    let compiled = compile(&spec.to_string(), &fonts, &images).unwrap();
    assert!(compiled.diagnostics().is_empty());
    let mut session = compiled
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.0 },
        })
        .unwrap();
    let (frame, _) = assert_opaque_rgba_and_png_roundtrip(&mut session, &p1());

    // Vertical colRule renders green in both row 0 (y=10) and row 1 (y=36).
    assert_eq!(px(&frame, 52, 10), [0x16, 0xa3, 0x4a, 255]);
    assert_eq!(px(&frame, 52, 36), [0x16, 0xa3, 0x4a, 255]);
    // Horizontal rowRule paints OVER vertical colRule at their intersection (52, 24).
    assert_eq!(px(&frame, 52, 24), [0x25, 0x63, 0xeb, 255]);
    // Double bottomRule renders two distinct red bands separated by a clean white gap.
    assert_eq!(px(&frame, 20, 49), [0xdc, 0x26, 0x26, 255]);
    assert_eq!(px(&frame, 20, 52), [255, 255, 255, 255]);
    assert_eq!(px(&frame, 20, 55), [0xdc, 0x26, 0x26, 255]);
}

#[cfg(feature = "raster")]
#[test]
fn scenario_3_diagram_z_order_edge_and_bus_over_child_and_under_labels() {
    let fonts = default_latin_fonts();
    let images = ImageAssets::new();

    // Child box fills entire 240x210 page yellow (#fef08a).
    // Edge (red, weight=6): src.right (50,35) -> dst1.left (190,35), green label centered at (120,35).
    // Bus (blue, weight=6): src.bottom (30,50) -> y_bar=105 -> dst2.top (210,160),
    //   purple trunk label centered at (30,77.5), orange branch label at at=0.35 -> (210,124.25).
    let spec = json!({
        "defaultPageSize": { "width": 240.0, "height": 210.0 },
        "themes": base_themes(),
        "defaultTheme": "light",
        "pages": [{
            "type": "page",
            "root": {
                "type": "diagram",
                "child": {
                    "type": "box",
                    "width": 240.0,
                    "height": 210.0,
                    "fill": { "type": "solid", "color": "#fef08a" },
                    "child": {
                        "type": "layer",
                        "children": [
                            {
                                "inset": { "top": 20.0, "left": 10.0, "right": 0.0, "bottom": 0.0 },
                                "node": { "type": "box", "anchor": "src", "width": 40.0, "height": 30.0, "fill": { "type": "solid", "color": "#93c5fd" } }
                            },
                            {
                                "inset": { "top": 20.0, "left": 190.0, "right": 0.0, "bottom": 0.0 },
                                "node": { "type": "box", "anchor": "dst1", "width": 40.0, "height": 30.0, "fill": { "type": "solid", "color": "#93c5fd" } }
                            },
                            {
                                "inset": { "top": 160.0, "left": 190.0, "right": 0.0, "bottom": 0.0 },
                                "node": { "type": "box", "anchor": "dst2", "width": 40.0, "height": 30.0, "fill": { "type": "solid", "color": "#93c5fd" } }
                            }
                        ]
                    }
                },
                "connectors": [
                    {
                        "type": "edge",
                        "from": { "anchor": "src", "side": "right" },
                        "to": { "anchor": "dst1", "side": "left" },
                        "stroke": { "weight": 6.0, "color": "#dc2626" },
                        "endArrow": "triangle",
                        "labels": [{
                            "node": {
                                "type": "box",
                                "width": 30.0,
                                "height": 20.0,
                                "fill": { "type": "solid", "color": "#16a34a" }
                            }
                        }]
                    },
                    {
                        "type": "bus",
                        "from": { "anchor": "src", "side": "bottom" },
                        "stroke": { "weight": 6.0, "color": "#2563eb" },
                        "endArrow": "triangle",
                        "labels": [{
                            "node": {
                                "type": "box",
                                "width": 24.0,
                                "height": 14.0,
                                "fill": { "type": "solid", "color": "#9333ea" }
                            }
                        }],
                        "branches": [{
                            "to": { "anchor": "dst2", "side": "top" },
                            "labels": [{
                                "at": 0.35,
                                "node": {
                                    "type": "box",
                                    "width": 24.0,
                                    "height": 14.0,
                                    "fill": { "type": "solid", "color": "#ea580c" }
                                }
                            }]
                        }]
                    }
                ]
            }
        }]
    });

    let compiled = compile(&spec.to_string(), &fonts, &images).unwrap();
    assert!(
        !compiled.has_errors(),
        "unexpected errors: {:?}",
        compiled.diagnostics()
    );
    let mut session = compiled
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.0 },
        })
        .unwrap();
    let (frame, _) = assert_opaque_rgba_and_png_roundtrip(&mut session, &p1());

    // Child backdrop is yellow.
    assert_eq!(px(&frame, 120, 5), [0xfe, 0xf0, 0x8a, 255]);
    // Edge shaft and arrowhead paint OVER child backdrop.
    assert_eq!(px(&frame, 75, 35), [0xdc, 0x26, 0x26, 255]);
    assert_eq!(px(&frame, 176, 39), [0xdc, 0x26, 0x26, 255]);
    // Edge label paints OVER edge connector centerline.
    assert_eq!(px(&frame, 120, 35), [0x16, 0xa3, 0x4a, 255]);
    // Bus trunk, crossbar, drop shaft, and drop arrowhead paint OVER child backdrop.
    assert_eq!(px(&frame, 30, 56), [0x25, 0x63, 0xeb, 255]);
    assert_eq!(px(&frame, 120, 105), [0x25, 0x63, 0xeb, 255]);
    assert_eq!(px(&frame, 210, 110), [0x25, 0x63, 0xeb, 255]);
    assert_eq!(px(&frame, 210, 148), [0x25, 0x63, 0xeb, 255]);
    // Bus trunk label and branch label paint OVER bus connectors.
    assert_eq!(px(&frame, 30, 77), [0x93, 0x33, 0xea, 255]);
    assert_eq!(px(&frame, 210, 124), [0xea, 0x58, 0x0c, 255]);
}

#[cfg(feature = "raster")]
#[test]
fn scenario_3_perside_strokes_rules_list_markers_and_link_underline_falsifiability() {
    let fonts = default_latin_fonts();
    let images = ImageAssets::new();
    let mut themes = base_themes();
    themes["light"]["textStyles"]["linkBody"] = json!({
        "fontRole": "sans",
        "size": 14.0,
        "weight": 400,
        "leading": 20.0,
        "color": "ink",
        "linkColor": "#dc2626",
        "linkUnderline": true
    });

    // Page 1: PerSide strokes (distinct colors + dashed/dotted gaps) and horizontal/vertical rules with triangle arrowheads.
    let strokes_and_rules_page = json!({
        "type": "page",
        "id": "strokes-rules",
        "size": { "width": 320.0, "height": 140.0 },
        "root": {
            "type": "layer",
            "children": [
                {
                    "inset": { "top": 10.0, "left": 10.0, "right": 0.0, "bottom": 0.0 },
                    "node": {
                        "type": "box",
                        "width": 100.0,
                        "height": 80.0,
                        "stroke": {
                            "top": { "weight": 4.0, "color": "#dc2626", "style": "solid" },
                            "right": { "weight": 4.0, "color": "#16a34a", "style": "dashed" },
                            "bottom": { "weight": 4.0, "color": "#2563eb", "style": "dotted" },
                            "left": { "weight": 4.0, "color": "#111827", "style": "solid" }
                        }
                    }
                },
                {
                    "inset": { "top": 14.0, "left": 130.0, "right": 0.0, "bottom": 0.0 },
                    "node": {
                        "type": "box",
                        "width": 100.0,
                        "height": 16.0,
                        "valign": "center",
                        "child": {
                            "type": "rule",
                            "direction": "horizontal",
                            "weight": 4.0,
                            "color": "#dc2626",
                            "startArrow": "triangle",
                            "endArrow": "triangle"
                        }
                    }
                },
                {
                    "inset": { "top": 10.0, "left": 254.0, "right": 0.0, "bottom": 0.0 },
                    "node": {
                        "type": "box",
                        "width": 16.0,
                        "height": 100.0,
                        "align": "center",
                        "child": {
                            "type": "rule",
                            "direction": "vertical",
                            "weight": 4.0,
                            "color": "#2563eb",
                            "startArrow": "triangle",
                            "endArrow": "triangle"
                        }
                    }
                }
            ]
        }
    });

    // Page 2: All 4 list markers with red markerColor inside distinct 100pt columns + underlined link between non-link runs.
    let lists_and_link_page = json!({
        "type": "page",
        "id": "lists-link",
        "size": { "width": 400.0, "height": 120.0 },
        "root": {
            "type": "stack",
            "gap": 16.0,
            "align": "stretch",
            "children": [
                {
                    "node": {
                        "type": "grid",
                        "columns": [
                            { "type": "pt", "value": 100.0 },
                            { "type": "pt", "value": 100.0 },
                            { "type": "pt", "value": 100.0 },
                            { "type": "pt", "value": 100.0 }
                        ],
                        "rows": [{ "type": "auto" }],
                        "children": [
                            {
                                "col": 0, "row": 0,
                                "node": {
                                    "type": "list",
                                    "textStyle": "body",
                                    "markerColor": "#dc2626",
                                    "indent": 22.0,
                                    "subIndent": 12.0,
                                    "marker": { "type": "disc", "size": 6.0 },
                                    "items": [{ "runs": [{ "type": "text", "text": "A" }] }]
                                }
                            },
                            {
                                "col": 1, "row": 0,
                                "node": {
                                    "type": "list",
                                    "textStyle": "body",
                                    "markerColor": "#dc2626",
                                    "indent": 22.0,
                                    "subIndent": 12.0,
                                    "marker": { "type": "square", "size": 6.0 },
                                    "items": [{ "runs": [{ "type": "text", "text": "B" }] }]
                                }
                            },
                            {
                                "col": 2, "row": 0,
                                "node": {
                                    "type": "list",
                                    "textStyle": "body",
                                    "markerColor": "#dc2626",
                                    "indent": 22.0,
                                    "subIndent": 12.0,
                                    "marker": { "type": "dash", "width": 10.0, "thickness": 2.0 },
                                    "items": [{ "runs": [{ "type": "text", "text": "C" }] }]
                                }
                            },
                            {
                                "col": 3, "row": 0,
                                "node": {
                                    "type": "list",
                                    "textStyle": "body",
                                    "markerColor": "#dc2626",
                                    "indent": 22.0,
                                    "subIndent": 12.0,
                                    "marker": { "type": "number" },
                                    "items": [{ "runs": [{ "type": "text", "text": "D" }] }]
                                }
                            }
                        ]
                    }
                },
                {
                    "node": {
                        "type": "box",
                        "padding": { "top": 8.0, "right": 10.0, "bottom": 8.0, "left": 10.0 },
                        "child": {
                            "type": "text",
                            "textStyle": "linkBody",
                            "runs": [
                                { "type": "text", "text": "AAAA " },
                                {
                                    "type": "link",
                                    "href": "https://example.com",
                                    "runs": [{ "type": "text", "text": "MMMM" }]
                                },
                                { "type": "text", "text": " BBBB" }
                            ]
                        }
                    }
                }
            ]
        }
    });

    let spec = json!({
        "defaultPageSize": { "width": 320.0, "height": 140.0 },
        "themes": themes,
        "defaultTheme": "light",
        "pages": [strokes_and_rules_page, lists_and_link_page]
    });

    let compiled = compile(&spec.to_string(), &fonts, &images).unwrap();
    assert!(
        compiled.diagnostics().is_empty(),
        "unexpected diagnostics: {:?}",
        compiled.diagnostics()
    );

    // Verify page 1 at scale=1.0: PerSide strokes + horizontal & vertical arrowed rules.
    let mut sess_1x = compiled
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.0 },
        })
        .unwrap();
    let (sr_frame, _) = assert_opaque_rgba_and_png_roundtrip(
        &mut sess_1x,
        &PageSelector::Id("strokes-rules".to_owned()),
    );
    // PerSide box at (10, 10, 100x80), weight=4:
    // Top solid red (y=12), Left solid ink (x=12), center white.
    assert_eq!(px(&sr_frame, 60, 12), [0xdc, 0x26, 0x26, 255]);
    assert_eq!(px(&sr_frame, 12, 50), [0x11, 0x18, 0x27, 255]);
    assert_eq!(px(&sr_frame, 60, 50), [255, 255, 255, 255]);
    // Right dashed green (x=108, pattern [16 on, 8 off] from y=10): ON at 18 & 42, OFF gap at 30.
    assert_eq!(px(&sr_frame, 108, 18), [0x16, 0xa3, 0x4a, 255]);
    assert_eq!(px(&sr_frame, 108, 30), [255, 255, 255, 255]);
    assert_eq!(px(&sr_frame, 108, 42), [0x16, 0xa3, 0x4a, 255]);
    // Bottom dotted blue (y=88, pattern [4 on, 8 off] from x=10): ON at 36 & 48, OFF gap at 42.
    assert_eq!(px(&sr_frame, 36, 88), [0x25, 0x63, 0xeb, 255]);
    assert_eq!(px(&sr_frame, 42, 88), [255, 255, 255, 255]);
    assert_eq!(px(&sr_frame, 48, 88), [0x25, 0x63, 0xeb, 255]);

    // Horizontal rule at x=130..230, y_mid=22 (weight=4, shaft y=[20..24], triangle length=12, half-width=5.6):
    assert_eq!(px(&sr_frame, 180, 22), [0xdc, 0x26, 0x26, 255]); // shaft
    assert_eq!(px(&sr_frame, 180, 19), [255, 255, 255, 255]); // strictly above shaft
    assert_eq!(px(&sr_frame, 180, 24), [255, 255, 255, 255]); // strictly below shaft
    assert_eq!(px(&sr_frame, 140, 19), [0xdc, 0x26, 0x26, 255]); // start arrowhead upper wing
    assert_eq!(px(&sr_frame, 140, 24), [0xdc, 0x26, 0x26, 255]); // start arrowhead lower wing
    assert_eq!(px(&sr_frame, 219, 19), [0xdc, 0x26, 0x26, 255]); // end arrowhead upper wing
    assert_eq!(px(&sr_frame, 219, 24), [0xdc, 0x26, 0x26, 255]); // end arrowhead lower wing

    // Vertical rule at x_mid=262, y=10..110 (weight=4, shaft x=[260..264], triangle length=12, half-width=5.6):
    assert_eq!(px(&sr_frame, 262, 60), [0x25, 0x63, 0xeb, 255]); // shaft
    assert_eq!(px(&sr_frame, 259, 60), [255, 255, 255, 255]); // strictly left of shaft
    assert_eq!(px(&sr_frame, 264, 60), [255, 255, 255, 255]); // strictly right of shaft
    assert_eq!(px(&sr_frame, 259, 20), [0x25, 0x63, 0xeb, 255]); // start arrowhead left wing
    assert_eq!(px(&sr_frame, 264, 20), [0x25, 0x63, 0xeb, 255]); // start arrowhead right wing
    assert_eq!(px(&sr_frame, 259, 99), [0x25, 0x63, 0xeb, 255]); // end arrowhead left wing
    assert_eq!(px(&sr_frame, 264, 99), [0x25, 0x63, 0xeb, 255]); // end arrowhead right wing

    // Verify page 2 at scale=2.0: all 4 list markers render red ink in their gutters + link underline stays inside link span.
    let mut sess_2x = compiled.raster_session(&RasterOptions::default()).unwrap();
    let (ll_frame, _) = assert_opaque_rgba_and_png_roundtrip(
        &mut sess_2x,
        &PageSelector::Id("lists-link".to_owned()),
    );
    let is_red =
        |p: [u8; 4]| p[0] > 180 && p[0] > p[1].saturating_add(40) && p[0] > p[2].saturating_add(40);
    let is_dark_ink = |p: [u8; 4]| p[0] < 140 && p[1] < 140 && p[2] < 140 && p[2] >= p[0];

    // Top band y=0..44px holds the 4 list columns (each 200px wide, marker gutter 0..44px).
    for (col_idx, marker_name) in ["disc", "square", "dash", "number"].into_iter().enumerate() {
        let col_x = (col_idx as u32) * 200;
        let mut marker_red = 0_usize;
        let mut body_red = 0_usize;
        for y in 0..44 {
            for x in col_x..(col_x + 44) {
                if is_red(px(&ll_frame, x, y)) {
                    marker_red += 1;
                }
            }
            for x in (col_x + 44)..(col_x + 190) {
                if is_red(px(&ll_frame, x, y)) {
                    body_red += 1;
                }
            }
        }
        assert!(
            marker_red >= 15,
            "list marker `{marker_name}` rendered too few red ink pixels in gutter ({marker_red})"
        );
        assert_eq!(
            body_red, 0,
            "list marker `{marker_name}` unexpectedly leaked red ink into item body"
        );
    }

    // Bottom band y=50..180px holds "AAAA " (dark ink) + underlined red link "MMMM" + " BBBB" (dark ink).
    // Locate exact link_span and underline_y from layout so we assert exact clip bounds.
    let (span_l_px, span_r_px, ul_y_px) = sess_2x
        .layout()
        .nodes()
        .iter()
        .find_map(|node| {
            let LaidOutNodeKind::Text(para) = &node.kind else {
                return None;
            };
            let line = para.lines.first()?;
            let span = line.link_spans.first()?;
            let run = line
                .glyph_runs
                .iter()
                .find(|r| r.underline_thickness.is_positive())?;
            let node_x = node.rect.x().get();
            let node_y = node.rect.y().get();
            let base_y_px = ((node_y + run.baseline_y.get()) * 2.0).round();
            let ul_y = base_y_px + run.underline_offset.get() * 2.0;
            let sl = (node_x + span.rect.x().get()) * 2.0;
            let sr = (node_x + span.rect.x().get() + span.rect.width().get()) * 2.0;
            Some((sl, sr, ul_y))
        })
        .expect("expected laid-out text node with link_span");

    // Verify dark ink exists both to the left ("AAAA") and to the right ("BBBB") of the link span.
    let mut left_dark = 0_usize;
    let mut right_dark = 0_usize;
    for y in 50..180 {
        for x in 0..(span_l_px.floor() as u32) {
            if is_dark_ink(px(&ll_frame, x, y)) {
                left_dark += 1;
            }
        }
        for x in (span_r_px.ceil() as u32)..ll_frame.width() {
            if is_dark_ink(px(&ll_frame, x, y)) {
                right_dark += 1;
            }
        }
    }
    assert!(left_dark > 40 && right_dark > 40);

    // Along the underline rows [ul_y_px - 1 .. ul_y_px + 2], red underline ink must appear
    // inside [span_l_px .. span_r_px] and NEVER bleed outside the link span.
    let ul_y0 = (ul_y_px.floor() as u32).saturating_sub(1);
    let ul_y1 = (ul_y_px.ceil() as u32) + 2;
    let span_l = span_l_px.floor() as u32;
    let span_r = span_r_px.ceil() as u32;
    let mut ul_inside = 0_usize;
    for y in ul_y0..ul_y1 {
        for x in span_l..span_r {
            if is_red(px(&ll_frame, x, y)) {
                ul_inside += 1;
            }
        }
        for x in (0..span_l.saturating_sub(1)).chain((span_r + 1)..ll_frame.width()) {
            assert!(
                !is_red(px(&ll_frame, x, y)),
                "link underline bled outside link_span [{span_l}..{span_r}] at ({x}, {y}): {:?}",
                px(&ll_frame, x, y)
            );
        }
    }
    assert!(
        ul_inside >= 40,
        "expected visible red link underline inside link_span [{span_l}..{span_r}], found {ul_inside} pixels"
    );
}

#[cfg(feature = "raster")]
#[test]
fn scenario_4_raster_images_all_formats_fits_and_pixmap_cache_reuse() {
    let fonts = default_latin_fonts();
    let mut images = ImageAssets::new();

    // GrayscaleAlpha PNG
    let ga_png = {
        let mut out = Vec::new();
        {
            let mut enc = png::Encoder::new(&mut out, 4, 4);
            enc.set_color(png::ColorType::GrayscaleAlpha);
            enc.set_depth(png::BitDepth::Eight);
            let mut w = enc.write_header().unwrap();
            w.write_image_data(&[40, 200].repeat(16)).unwrap();
        }
        out
    };
    // 16-bit RGB PNG
    let rgb16_png = {
        let mut out = Vec::new();
        {
            let mut enc = png::Encoder::new(&mut out, 4, 4);
            enc.set_color(png::ColorType::Rgb);
            enc.set_depth(png::BitDepth::Sixteen);
            let mut w = enc.write_header().unwrap();
            w.write_image_data(&[0x20, 0x00, 0x80, 0x00, 0xE0, 0x00].repeat(16))
                .unwrap();
        }
        out
    };
    // Indexed PNG + tRNS
    let idx_png = {
        let mut out = Vec::new();
        {
            let mut enc = png::Encoder::new(&mut out, 4, 4);
            enc.set_color(png::ColorType::Indexed);
            enc.set_depth(png::BitDepth::Eight);
            enc.set_palette(&[220, 40, 40, 40, 180, 60]);
            enc.set_trns(&[255, 160]);
            let mut w = enc.write_header().unwrap();
            w.write_image_data(&[0, 1].repeat(8)).unwrap();
        }
        out
    };

    images.insert("png_rgb", make_png_rgb(16, 10));
    images.insert("png_rgba", make_png_rgba(12, 12));
    images.insert("png_ga", ga_png);
    images.insert("png_16", rgb16_png);
    images.insert("png_idx", idx_png);
    images.insert(
        "jpeg_exif6",
        make_asymmetric_jpeg(JpegColorMode::YCbCr, TiffByteOrder::Big, 6),
    );
    images.insert("webp_rgb", make_webp_rgb(14, 8));
    images.insert("webp_rgba", make_webp_rgba(10, 10));
    #[cfg(feature = "svg")]
    images.insert(
        "svgz_icon",
        make_svgz(r##"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24"><circle cx="12" cy="12" r="10" fill="#2563eb"/></svg>"##),
    );

    let image_entries: &[(&str, &str)] = &[
        ("png_rgb", "contain"),
        ("png_rgba", "fill"),
        ("png_ga", "cover"),
        ("png_16", "contain"),
        ("png_idx", "fill"),
        ("jpeg_exif6", "cover"),
        ("webp_rgb", "fill"),
        ("webp_rgba", "contain"),
        #[cfg(feature = "svg")]
        ("svgz_icon", "cover"),
    ];
    let cells: Vec<Value> = image_entries
        .iter()
        .map(|&(key, fit)| {
            json!({
                "node": {
                    "type": "box",
                    "radius": 6.0,
                    "clip": true,
                    "child": { "type": "image", "key": key, "fit": fit }
                }
            })
        })
        .collect();

    let spec = json!({
        "defaultPageSize": { "width": 360.0, "height": 360.0 },
        "themes": base_themes(),
        "defaultTheme": "light",
        "pages": [{
            "type": "page",
            "root": {
                "type": "grid",
                "columns": [
                    { "type": "fr", "weight": 1.0 },
                    { "type": "fr", "weight": 1.0 },
                    { "type": "fr", "weight": 1.0 }
                ],
                "rows": [
                    { "type": "fr", "weight": 1.0 },
                    { "type": "fr", "weight": 1.0 },
                    { "type": "fr", "weight": 1.0 }
                ],
                "colGap": 8.0,
                "rowGap": 8.0,
                "children": cells
            }
        }]
    });

    let compiled = compile(&spec.to_string(), &fonts, &images).unwrap();
    assert!(compiled.diagnostics().is_empty());
    let mut session = compiled
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.0 },
        })
        .unwrap();
    let (frame1, png1) = assert_opaque_rgba_and_png_roundtrip(&mut session, &p1());
    let stats1 = session.cache_stats();
    assert_eq!(stats1.2, 8, "all 8 raster assets must be cached in session");

    let (frame2, png2) = assert_opaque_rgba_and_png_roundtrip(&mut session, &p1());
    let stats2 = session.cache_stats();
    assert_eq!(frame1, frame2);
    assert_eq!(png1, png2);
    assert_eq!(
        stats1, stats2,
        "repeated render must reuse cached decoded raster Pixmaps"
    );
}

#[cfg(feature = "raster")]
#[test]
fn scenario_4_cover_fit_and_svg_clip_path_without_enclosing_box_clip() {
    let fonts = default_latin_fonts();
    let mut images = ImageAssets::new();

    // 40x10 (4:1 wide) 3-band RGB PNG: x=0..15 red, x=15..25 green, x=25..40 blue.
    // Under fit="cover" in a stretched 60x60 slot at [30..90, 30..90], draw_rect spans [-60..180, 30..90],
    // so only the middle green band maps inside [30..90] while red & blue lie outside the slot.
    let wide_png = {
        let mut raw = Vec::with_capacity(40 * 10 * 3);
        for _y in 0..10 {
            for x in 0..40 {
                let rgb = if x < 15 {
                    [255_u8, 0, 0]
                } else if x < 25 {
                    [0, 255, 0]
                } else {
                    [0, 0, 255]
                };
                raw.extend_from_slice(&rgb);
            }
        }
        let mut out = Vec::new();
        {
            let mut enc = png::Encoder::new(&mut out, 40, 10);
            enc.set_color(png::ColorType::Rgb);
            enc.set_depth(png::BitDepth::Eight);
            let mut w = enc.write_header().unwrap();
            w.write_image_data(&raw).unwrap();
        }
        out
    };
    images.insert("wide_png", wide_png);

    #[cfg(feature = "svg")]
    {
        // 80x40 (2:1) SVG with <clipPath>, over-viewBox red bleed, amber/purple cover-cropped sides, and green center.
        let wide_svg = br##"<svg xmlns="http://www.w3.org/2000/svg" width="80" height="40" viewBox="0 0 80 40">
          <defs>
            <clipPath id="centerClip">
              <rect x="28" y="8" width="24" height="24"/>
            </clipPath>
          </defs>
          <rect x="-40" y="-20" width="160" height="80" fill="#dc2626"/>
          <rect x="0" y="0" width="20" height="40" fill="#f59e0b"/>
          <rect x="60" y="0" width="20" height="40" fill="#9333ea"/>
          <rect x="20" y="0" width="40" height="40" fill="#16a34a"/>
          <rect x="0" y="0" width="80" height="40" fill="#2563eb" clip-path="url(#centerClip)"/>
        </svg>"##;
        images.insert("wide_svg", wide_svg.as_slice());
    }

    let pages = vec![
        json!({
            "type": "page",
            "id": "raster-cover",
            "size": { "width": 120.0, "height": 120.0 },
            "root": {
                "type": "box",
                "padding": { "top": 30.0, "right": 30.0, "bottom": 30.0, "left": 30.0 },
                "child": {
                    "type": "box",
                    "width": 60.0,
                    "height": 60.0,
                    "align": "stretch",
                    "valign": "stretch",
                    "child": { "type": "image", "key": "wide_png", "fit": "cover" }
                }
            }
        }),
        #[cfg(feature = "svg")]
        json!({
            "type": "page",
            "id": "svg-cover-fractional",
            "size": { "width": 100.0, "height": 100.0 },
            "root": {
                "type": "box",
                "padding": { "top": 20.5, "right": 39.5, "bottom": 39.5, "left": 20.5 },
                "child": {
                    "type": "box",
                    "width": 40.0,
                    "height": 40.0,
                    "align": "stretch",
                    "valign": "stretch",
                    "child": { "type": "image", "key": "wide_svg", "fit": "cover" }
                }
            }
        }),
    ];

    let spec = json!({
        "defaultPageSize": { "width": 120.0, "height": 120.0 },
        "themes": base_themes(),
        "defaultTheme": "light",
        "pages": pages
    });

    let compiled = compile(&spec.to_string(), &fonts, &images).unwrap();
    assert!(compiled.diagnostics().is_empty());
    let mut session = compiled
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.0 },
        })
        .unwrap();

    // Raster fit="cover" without enclosing box.clip: zero ink outside [30..90, 30..90], pure green inside.
    let (raster_frame, _) = assert_opaque_rgba_and_png_roundtrip(
        &mut session,
        &PageSelector::Id("raster-cover".to_owned()),
    );
    for y in 0..120 {
        for x in 0..120 {
            if !(30..90).contains(&x) || !(30..90).contains(&y) {
                assert_eq!(
                    px(&raster_frame, x, y),
                    [255, 255, 255, 255],
                    "raster fit=cover leaked outside slot at ({x}, {y})"
                );
            }
        }
    }
    assert_eq!(px(&raster_frame, 60, 60), [0, 255, 0, 255]);
    assert_eq!(px(&raster_frame, 34, 60), [0, 255, 0, 255]);
    assert_eq!(px(&raster_frame, 85, 60), [0, 255, 0, 255]);

    // SVG fit="cover" + <clipPath> + over-viewBox bleed + fractional placement (exact_integer_aligned == false).
    #[cfg(feature = "svg")]
    {
        let (svg_frame, _) = assert_opaque_rgba_and_png_roundtrip(
            &mut session,
            &PageSelector::Id("svg-cover-fractional".to_owned()),
        );
        for y in 0..100 {
            for x in 0..100 {
                if !(20..61).contains(&x) || !(20..61).contains(&y) {
                    assert_eq!(
                        px(&svg_frame, x, y),
                        [255, 255, 255, 255],
                        "SVG fit=cover/viewBox leaked outside fractional slot at ({x}, {y})"
                    );
                }
            }
        }
        assert_eq!(px(&svg_frame, 40, 40), [0x25, 0x63, 0xeb, 255]);
        assert_eq!(px(&svg_frame, 24, 24), [0x16, 0xa3, 0x4a, 255]);
        assert_eq!(px(&svg_frame, 56, 56), [0x16, 0xa3, 0x4a, 255]);
    }
}

#[cfg(feature = "raster")]
#[test]
fn scenario_5_all_18_chart_presets_and_11_marks_render_and_cache_chart_text() {
    let fonts = default_latin_fonts();
    let images = ImageAssets::new();
    let themes = full_chart_themes();

    let presets: Vec<(&str, Value)> = vec![
        (
            "timelineBars",
            json!({
                "type": "timelineBars",
                "categories": ["Q1", "Q2", "Q3", "Q4"],
                "values": [12.0, 18.0, 24.0, 30.0],
                "forecastStart": 2,
                "marks": [
                    { "type": "referenceLine", "value": 20.0, "label": "Target" },
                    { "type": "categoryLine", "categoryIndex": 1, "position": "center", "label": "Launch" },
                    { "type": "band", "span": { "type": "value", "start": 10.0, "end": 16.0 }, "label": "Range", "labelPlacement": "legend" },
                    { "type": "pointMarker", "categoryIndex": 2, "value": 24.0, "label": "Peak" },
                    { "type": "growthArrow", "startIndex": 0, "endIndex": 3, "startValue": 12.0, "endValue": 30.0, "label": "+150%" },
                    { "type": "callout", "categoryIndex": 3, "value": 30.0, "text": "FY25" },
                    {
                        "type": "lineOverlay",
                        "label": "Margin",
                        "values": [20.0, 25.0, 30.0, 35.0],
                        "axis": { "type": "secondary", "axisLabel": "Margin %", "valueFmt": "{:.0f}%" }
                    }
                ]
            }),
        ),
        (
            "stackedTimelineBars",
            json!({
                "type": "stackedTimelineBars",
                "categories": ["2023", "2024", "2025"],
                "series": [
                    { "name": "Core", "values": [40.0, 50.0, 60.0] },
                    { "name": "Add-on", "values": [15.0, 20.0, 25.0] }
                ]
            }),
        ),
        (
            "groupedBars",
            json!({
                "type": "groupedBars",
                "categories": ["NA", "EMEA", "APAC"],
                "series": [
                    { "name": "2024", "values": [30.0, 22.0, 18.0] },
                    { "name": "2025", "values": [38.0, 28.0, 24.0] }
                ]
            }),
        ),
        (
            "varianceBridge",
            json!({
                "type": "varianceBridge",
                "steps": [
                    { "label": "Start", "value": 100.0, "kind": "total" },
                    { "label": "Price", "value": 25.0, "kind": "delta" },
                    { "label": "Cost", "value": -12.0, "kind": "delta" },
                    { "label": "End", "value": 113.0, "kind": "total" }
                ]
            }),
        ),
        (
            "multiScenarioLines",
            json!({
                "type": "multiScenarioLines",
                "categories": ["Y1", "Y2", "Y3", "Y4"],
                "series": [
                    { "name": "Base", "values": [10.0, 16.0, 22.0, 30.0] },
                    { "name": "Upside", "values": [10.0, 20.0, 32.0, 44.0], "lineStyle": "dashed" }
                ]
            }),
        ),
        (
            "stackedArea",
            json!({
                "type": "stackedArea",
                "categories": ["Q1", "Q2", "Q3", "Q4"],
                "series": [
                    { "name": "SaaS", "values": [20.0, 25.0, 30.0, 36.0] },
                    { "name": "Services", "values": [10.0, 12.0, 14.0, 16.0] }
                ]
            }),
        ),
        (
            "horizontalBars",
            json!({
                "type": "horizontalBars",
                "categories": ["Alpha", "Beta", "Gamma"],
                "values": [45.0, 32.0, 19.0]
            }),
        ),
        (
            "groupedHorizontalBars",
            json!({
                "type": "groupedHorizontalBars",
                "categories": ["Cloud", "On-Prem"],
                "series": [
                    { "name": "FY24", "values": [50.0, 30.0] },
                    { "name": "FY25", "values": [68.0, 26.0] }
                ]
            }),
        ),
        (
            "stackedHorizontalBars",
            json!({
                "type": "stackedHorizontalBars",
                "categories": ["US", "EU"],
                "series": [
                    { "name": "Direct", "values": [60.0, 45.0] },
                    { "name": "Partner", "values": [40.0, 55.0] }
                ]
            }),
        ),
        (
            "footballField",
            json!({
                "type": "footballField",
                "ranges": [
                    { "label": "DCF", "low": 80.0, "midpoint": 95.0, "high": 115.0 },
                    { "label": "Comps", "low": 75.0, "midpoint": 90.0, "high": 105.0 }
                ]
            }),
        ),
        (
            "scatter",
            json!({
                "type": "scatter",
                "series": [
                    { "name": "A", "points": [{ "x": 10.0, "y": 20.0, "label": "P1" }, { "x": 40.0, "y": 55.0, "label": "P2" }] }
                ],
                "marks": [
                    { "type": "referenceLine", "axis": "x", "value": 25.0, "label": "Mid X" },
                    { "type": "band", "span": { "type": "y", "start": 25.0, "end": 45.0 }, "label": "Band", "labelPlacement": "legend" },
                    { "type": "pointMarker", "x": 20.0, "y": 35.0, "label": "BM" },
                    { "type": "callout", "x": 40.0, "y": 55.0, "text": "Top" }
                ]
            }),
        ),
        (
            "bubble",
            json!({
                "type": "bubble",
                "series": [
                    { "name": "B", "points": [{ "x": 15.0, "y": 30.0, "size": 50.0, "label": "B1" }, { "x": 60.0, "y": 70.0, "size": 120.0, "label": "B2" }] }
                ]
            }),
        ),
        (
            "pie",
            json!({
                "type": "pie",
                "slices": [
                    { "label": "Equity", "value": 60.0 },
                    { "label": "Credit", "value": 25.0 },
                    { "label": "Cash", "value": 15.0 }
                ]
            }),
        ),
        (
            "donut",
            json!({
                "type": "donut",
                "centerLabel": "$120M",
                "slices": [
                    { "label": "Direct", "value": 70.0 },
                    { "label": "Channel", "value": 30.0 }
                ]
            }),
        ),
        (
            "treemap",
            json!({
                "type": "treemap",
                "items": [
                    { "label": "Compute", "value": 50.0 },
                    { "label": "Storage", "value": 30.0 },
                    { "label": "Network", "value": 20.0 }
                ]
            }),
        ),
        (
            "groupedTreemap",
            json!({
                "type": "groupedTreemap",
                "groups": [
                    { "label": "North", "items": [{ "label": "A", "value": 40.0 }, { "label": "B", "value": 20.0 }] },
                    { "label": "South", "items": [{ "label": "C", "value": 25.0 }, { "label": "D", "value": 15.0 }] }
                ]
            }),
        ),
        (
            "xyLines",
            json!({
                "type": "xyLines",
                "series": [
                    {
                        "name": "Vintage 24",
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
                        ],
                        "lineStyle": "dashed"
                    }
                ],
                "xValueFmt": "{:.0f} mo",
                "yValueFmt": "{:.1%}",
                "marks": [
                    { "type": "referenceLine", "axis": "x", "value": 12.0, "label": "1Y" }
                ]
            }),
        ),
        (
            "sankey",
            json!({
                "type": "sankey",
                "stages": [
                    { "label": "Revenue", "nodes": [{ "id": "rev", "label": "Rev" }] },
                    { "label": "Profit", "nodes": [{ "id": "gp", "label": "GP" }, { "id": "cogs", "label": "COGS" }] }
                ],
                "links": [
                    { "source": "rev", "target": "gp", "value": 70.0 },
                    { "source": "rev", "target": "cogs", "value": 30.0 }
                ]
            }),
        ),
    ];
    assert_eq!(presets.len(), 18);

    let pages: Vec<Value> = presets
        .iter()
        .map(|(name, chart_spec)| {
            json!({
                "type": "page",
                "id": name,
                "root": {
                    "type": "box",
                    "padding": { "top": 12.0, "right": 12.0, "bottom": 12.0, "left": 12.0 },
                    "child": {
                        "type": "chart",
                        "spec": chart_spec
                    }
                }
            })
        })
        .collect();

    let spec = json!({
        "defaultPageSize": { "width": 520.0, "height": 320.0 },
        "themes": themes,
        "defaultTheme": "light",
        "pages": pages
    });

    let compiled = compile(&spec.to_string(), &fonts, &images).unwrap();
    assert!(
        !compiled.has_errors(),
        "expected zero hard errors across all 18 presets, got {:?}",
        compiled.diagnostics()
    );

    let mut session = compiled
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 1.0 },
        })
        .unwrap();

    for (name, _) in &presets {
        let sel = PageSelector::Id((*name).to_owned());
        let (frame, _) = assert_opaque_rgba_and_png_roundtrip(&mut session, &sel);
        let non_white = frame
            .pixels()
            .as_chunks::<4>()
            .0
            .iter()
            .filter(|px| px[0] < 250 || px[1] < 250 || px[2] < 250)
            .count();
        assert!(
            non_white > 200,
            "chart preset `{name}` rendered too few ink pixels ({non_white})"
        );
    }

    let stats_after_first_pass = session.cache_stats();
    assert_eq!(
        stats_after_first_pass.3, 18,
        "all 18 chart nodes must cache pre-shaped ChartText entries"
    );

    // Re-render page 1 and confirm chart-text cache is reused without growing.
    let _ = session.render_frame(&p1(), None).unwrap();
    assert_eq!(session.cache_stats(), stats_after_first_pass);
}

#[cfg(feature = "raster")]
#[test]
fn scenario_5_explicit_ylim_clip_rect_clips_overflowing_bar_above_plot_box() {
    let fonts = default_latin_fonts();
    let images = ImageAssets::new();
    let themes = full_chart_themes();

    let spec = json!({
        "defaultPageSize": { "width": 320.0, "height": 200.0 },
        "themes": themes,
        "defaultTheme": "light",
        "pages": [{
            "type": "page",
            "root": {
                "type": "box",
                "padding": { "top": 24.0, "right": 20.0, "bottom": 20.0, "left": 20.0 },
                "child": {
                    "type": "chart",
                    "spec": {
                        "type": "timelineBars",
                        "categories": ["Spike", "Normal"],
                        "values": [200.0, 25.0],
                        "yLim": { "min": 0.0, "max": 50.0 },
                        "actualColor": "#dc2626",
                        "showValues": false
                    }
                }
            }
        }]
    });

    let compiled = compile(&spec.to_string(), &fonts, &images).unwrap();
    assert!(
        !compiled.has_errors(),
        "unexpected chart errors: {:?}",
        compiled.diagnostics()
    );

    // Render at scale=4.0 so the bar's 1.0pt `clip_pad` protrusion above `plot_box.y()` spans
    // 4 full pixel rows directly above the clip rect.
    let scale = 4.0_f32;
    let mut session = compiled
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale },
        })
        .unwrap();

    // Locate the chart node's laid-out rect + ChartScene and confirm it genuinely emits a
    // ClipRect containing a bar extending strictly above `plot_box.y()`.
    let (chart_rect, plot_box, bar_extends_above_clip) = session
        .layout()
        .nodes()
        .iter()
        .find_map(|node| {
            let LaidOutNodeKind::Chart(scene) = &node.kind else {
                return None;
            };
            let extends_above = scene.primitives.iter().any(|prim| {
                let ChartPrimitive::ClipRect { rect, children } = prim else {
                    return false;
                };
                ChartPrimitive::iter_leaves(children).any(|leaf| {
                    matches!(
                        leaf,
                        ChartPrimitive::Rect { rect: bar_rect, .. }
                            if bar_rect.y().get() < rect.y().get()
                    )
                })
            });
            Some((node.rect, scene.plot_box, extends_above))
        })
        .expect("expected laid-out Chart node");
    assert!(
        bar_extends_above_clip,
        "expected timelineBars with yLim=0..50 and value=200 to emit a bar protruding above ClipRect"
    );

    let (frame, _) = assert_opaque_rgba_and_png_roundtrip(&mut session, &p1());
    let plot_top_px = (chart_rect.y().get() + plot_box.y().get()) * scale;
    let plot_bot_px = (chart_rect.y().get() + plot_box.y().get() + plot_box.height().get()) * scale;
    let clip_top_row = plot_top_px.floor() as u32;
    let interior_start = (plot_top_px.ceil() as u32) + 4;
    let interior_end = (plot_bot_px.floor() as u32).saturating_sub(4);
    assert!(clip_top_row >= 8 && interior_end > interior_start + 20);

    let is_bar_red = |p: [u8; 4]| p[0] > 180 && p[1] < 80 && p[2] < 80;
    // Zero bar-colored red pixels anywhere above the clip rect (including the 4px clip_pad strip directly above plot_top_px).
    for y in 0..clip_top_row {
        for x in 0..frame.width() {
            let p = px(&frame, x, y);
            assert!(
                !is_bar_red(p),
                "clipped timelineBars bar leaked red ink above ClipRect at ({x}, {y}) (clip_top_row={clip_top_row}): {p:?}"
            );
        }
    }

    // Interior of plot box renders abundant crisp red bar ink.
    let mut interior_red = 0_usize;
    for y in interior_start..interior_end {
        for x in 0..frame.width() {
            if is_bar_red(px(&frame, x, y)) {
                interior_red += 1;
            }
        }
    }
    assert!(
        interior_red > 1000,
        "expected abundant red bar pixels inside plot box, got {interior_red}"
    );
}

#[cfg(feature = "raster")]
#[test]
fn scenario_6_determinism_cache_safety_and_arc_lifetime_independence() {
    let fonts = default_latin_fonts();
    let mut images = ImageAssets::new();
    images.insert("pic", make_png_rgb(10, 10));

    let spec = json!({
        "defaultPageSize": { "width": 240.0, "height": 140.0 },
        "themes": base_themes(),
        "defaultTheme": "light",
        "pages": [{
            "type": "page",
            "id": "life",
            "root": {
                "type": "row",
                "gap": 8.0,
                "children": [
                    { "node": { "type": "text", "textStyle": "body", "runs": [{ "type": "text", "text": "Arc lifetime" }] } },
                    { "node": { "type": "box", "width": 40.0, "height": 40.0, "child": { "type": "image", "key": "pic", "fit": "contain" } } }
                ]
            }
        }]
    });
    let raw_spec = spec.to_string();

    let (frame_fresh, png_fresh, mut session) = {
        let compiled = compile(&raw_spec, &fonts, &images).unwrap();
        let mut fresh = compiled.raster_session(&RasterOptions::default()).unwrap();
        let (f, p) = assert_opaque_rgba_and_png_roundtrip(&mut fresh, &p1());
        let kept = compiled.raster_session(&RasterOptions::default()).unwrap();
        // `compiled` drops here!
        (f, p, kept)
    };
    // Drop `fonts` and `images` as well!
    drop(fonts);
    drop(images);

    // Render twice from `session` after CompiledDocument, FontSet, and ImageAssets are all dropped.
    let (frame_after_1, png_after_1) = assert_opaque_rgba_and_png_roundtrip(&mut session, &p1());
    let (frame_after_2, png_after_2) = assert_opaque_rgba_and_png_roundtrip(&mut session, &p1());
    assert_eq!(frame_after_1, frame_fresh);
    assert_eq!(frame_after_2, frame_fresh);
    assert_eq!(png_after_1, png_fresh);
    assert_eq!(png_after_2, png_fresh);
}

#[cfg(feature = "raster")]
#[test]
fn scenario_7_emit_blocked_gate_precedence_and_advisory_warning_allowance() {
    let fonts = default_latin_fonts();
    let images = ImageAssets::new();

    // Hard Pass 3 error (`OVERFLOW` + `MISSING_GLYPH`) blocks raster_session with EmitTarget::Raster,
    // while invalid RasterOptions fail BEFORE EMIT_BLOCKED.
    let err_spec = json!({
        "defaultPageSize": { "width": 120.0, "height": 40.0 },
        "themes": base_themes(),
        "defaultTheme": "light",
        "pages": [{
            "type": "page",
            "root": {
                "type": "box",
                "width": 60.0,
                "height": 10.0,
                "child": {
                    "type": "text",
                    "textStyle": "body",
                    "runs": [{ "type": "text", "text": "Overflow text \u{4E2D}\u{6587} across lines" }]
                }
            }
        }]
    });
    let err_compiled = compile(&err_spec.to_string(), &fonts, &images).unwrap();
    assert!(err_compiled.has_errors());

    let bad_opts_err = err_compiled
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 0.0 },
        })
        .unwrap_err();
    assert_eq!(bad_opts_err.code(), ErrorCode::InvalidRasterOptions);
    assert_eq!(bad_opts_err.ast_path(), None);

    let blocked_err = err_compiled
        .raster_session(&RasterOptions::default())
        .unwrap_err();
    assert_eq!(blocked_err.code(), ErrorCode::EmitBlocked);
    assert_eq!(blocked_err.ast_path(), None);
    assert!(matches!(
        blocked_err,
        F10Error::EmitBlocked {
            target: EmitTarget::Raster,
            ..
        }
    ));

    // Advisory warning (`CONNECTOR_COLLISION`) must NOT block raster_session.
    let warn_spec = json!({
        "defaultPageSize": { "width": 300.0, "height": 120.0 },
        "themes": base_themes(),
        "defaultTheme": "light",
        "pages": [{
            "type": "page",
            "root": {
                "type": "diagram",
                "child": {
                    "type": "box",
                    "width": 300.0,
                    "height": 120.0,
                    "child": {
                        "type": "layer",
                        "children": [
                            { "inset": { "top": 30.0, "left": 20.0, "right": 0.0, "bottom": 0.0 }, "node": { "type": "box", "anchor": "a", "width": 40.0, "height": 20.0, "fill": { "type": "solid", "color": "surface" } } },
                            { "inset": { "top": 30.0, "left": 120.0, "right": 0.0, "bottom": 0.0 }, "node": { "type": "box", "anchor": "mid", "width": 40.0, "height": 20.0, "fill": { "type": "solid", "color": "surface" } } },
                            { "inset": { "top": 30.0, "left": 220.0, "right": 0.0, "bottom": 0.0 }, "node": { "type": "box", "anchor": "b", "width": 40.0, "height": 20.0, "fill": { "type": "solid", "color": "surface" } } }
                        ]
                    }
                },
                "connectors": [{
                    "type": "edge",
                    "from": { "anchor": "a", "side": "right" },
                    "to": { "anchor": "b", "side": "left" },
                    "stroke": { "weight": 1.0, "color": "ink" }
                }]
            }
        }]
    });
    let warn_compiled = compile(&warn_spec.to_string(), &fonts, &images).unwrap();
    assert!(!warn_compiled.has_errors());
    assert!(
        warn_compiled.diagnostics().iter().any(
            |d| d.code == DiagnosticCode::ConnectorCollision && d.severity == Severity::Warning
        )
    );
    let mut warn_sess = warn_compiled
        .raster_session(&RasterOptions::default())
        .unwrap();
    let _ = assert_opaque_rgba_and_png_roundtrip(&mut warn_sess, &p1());
}

#[cfg(feature = "raster")]
#[test]
fn scenario_8_validation_and_error_contracts() {
    let fonts = default_latin_fonts();
    let images = ImageAssets::new();
    let spec = json!({
        "defaultPageSize": { "width": 1000.0, "height": 1000.0 },
        "themes": base_themes(),
        "defaultTheme": "light",
        "pages": [{ "type": "page", "id": "p1" }]
    });
    let compiled = compile(&spec.to_string(), &fonts, &images).unwrap();

    let invalid_options = [
        RasterSize::Scale { scale: 0.0 },
        RasterSize::Scale { scale: -1.0 },
        RasterSize::Scale {
            scale: MAX_RASTER_SCALE + 1.0,
        },
        RasterSize::Scale { scale: f32::NAN },
        RasterSize::Scale {
            scale: f32::INFINITY,
        },
        RasterSize::Scale {
            scale: f32::NEG_INFINITY,
        },
        RasterSize::Canvas {
            width: 0,
            height: 100,
        },
        RasterSize::Canvas {
            width: 100,
            height: 0,
        },
        RasterSize::Canvas {
            width: MAX_RASTER_EDGE_PX + 1,
            height: 100,
        },
        RasterSize::Canvas {
            width: 100,
            height: MAX_RASTER_EDGE_PX + 1,
        },
        // 16384 * 16384 * 4 = 1 GiB > 256 MiB
        RasterSize::Canvas {
            width: MAX_RASTER_EDGE_PX,
            height: MAX_RASTER_EDGE_PX,
        },
    ];
    for size in invalid_options {
        let err = compiled
            .raster_session(&RasterOptions { size })
            .unwrap_err();
        assert_eq!(
            err.code(),
            ErrorCode::InvalidRasterOptions,
            "expected INVALID_RASTER_OPTIONS for {size:?}, got {err:?}"
        );
        assert_eq!(err.ast_path(), None);
    }

    // Valid options, invalid PageSelector -> INVALID_PAGE_SELECTOR.
    let mut sess = compiled.raster_session(&RasterOptions::default()).unwrap();
    for bad_sel in [
        PageSelector::Number(NonZeroU32::new(2).unwrap()),
        PageSelector::Id(String::new()),
        PageSelector::Id("missing".to_owned()),
    ] {
        for err in [
            sess.page_pixel_size(&bad_sel).unwrap_err(),
            sess.render_frame(&bad_sel, None).unwrap_err(),
            sess.render_png(&bad_sel, None).unwrap_err(),
        ] {
            assert_eq!(err.code(), ErrorCode::InvalidPageSelector);
            assert_eq!(err.ast_path(), None);
        }
    }

    // Valid Scale { scale: 20.0 } on 1000x1000pt page -> 20000x20000 > MAX_RASTER_EDGE_PX -> RASTER_EMIT_FAILED.
    let mut huge_sess = compiled
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 20.0 },
        })
        .unwrap();
    for err in [
        huge_sess.page_pixel_size(&p1()).unwrap_err(),
        huge_sess.render_frame(&p1(), None).unwrap_err(),
        huge_sess.render_png(&p1(), None).unwrap_err(),
    ] {
        assert_eq!(err.code(), ErrorCode::RasterEmitFailed);
        assert_eq!(err.ast_path(), None);
    }

    // Valid Scale { scale: 10.0 } on 1000x1000pt page -> 10000x10000 <= 16384px, but 400 MiB > 256 MiB -> RASTER_EMIT_FAILED.
    let huge_mem_sess = compiled
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 10.0 },
        })
        .unwrap();
    let err = huge_mem_sess.page_pixel_size(&p1()).unwrap_err();
    assert_eq!(err.code(), ErrorCode::RasterEmitFailed);
    assert_eq!(err.ast_path(), None);
}

#[cfg(not(feature = "raster"))]
#[test]
fn scenario_9_disabled_raster_feature_returns_raster_emit_failed() {
    let fonts = default_latin_fonts();
    let images = ImageAssets::new();
    let spec = json!({
        "defaultPageSize": { "width": 200.0, "height": 100.0 },
        "themes": base_themes(),
        "defaultTheme": "light",
        "pages": [{ "type": "page" }]
    });
    let compiled = compile(&spec.to_string(), &fonts, &images).unwrap();
    let err = compiled
        .raster_session(&RasterOptions::default())
        .unwrap_err();
    assert_eq!(err.code(), ErrorCode::RasterEmitFailed);
    assert_eq!(err.ast_path(), None);

    // Feature-disabled check must precede RasterOptions domain validation.
    let invalid_err = compiled
        .raster_session(&RasterOptions {
            size: RasterSize::Scale { scale: 0.0 },
        })
        .unwrap_err();
    assert_eq!(invalid_err.code(), ErrorCode::RasterEmitFailed);
    assert_eq!(invalid_err.ast_path(), None);
}
