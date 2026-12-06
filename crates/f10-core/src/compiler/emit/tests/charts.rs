//! Pass 4 chart PDF and debug X-ray emission tests.

use super::*;

fn s20_chart_themes(include_cjk: bool) -> Value {
    let mut themes = base_themes();
    let role = if include_cjk {
        themes["light"]["fonts"]["cjk"] = json!(["Instrument Sans", "Test CJK"]);
        "cjk"
    } else {
        "sans"
    };
    themes["light"]["chart"] = json!({
        "fontRole": role,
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
    let dark_fonts = if include_cjk {
        json!({
            "sans": ["Instrument Sans"],
            "cjk": ["Instrument Sans", "Test CJK"]
        })
    } else {
        json!({ "sans": ["Instrument Sans"] })
    };
    themes["dark"] = json!({
        "colors": {
            "bg": "#0f172a",
            "surface": "#1e293b",
            "ink": "#f8fafc",
            "muted": "#94a3b8",
            "accent": "#38bdf8",
            "border": "#334155"
        },
        "fonts": dark_fonts,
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
            "fontRole": role,
            "series": ["accent", "#34d399"],
            "actualColor": "accent",
            "forecastColor": "#818cf8",
            "positiveColor": "#4ade80",
            "negativeColor": "#f87171",
            "mutedBarColor": "#737373",
            "axisColor": "border",
            "gridColor": "#1e293b",
            "labelColor": "ink",
            "mutedLabelColor": "muted",
            "forecastZoneFill": "#1e293b99",
            "legendCardFill": "#0f172ae6",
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
        }
    });
    themes
}

#[test]
fn s20_scenario_6_multi_page_light_dark_cjk_tnum_clipped_bars_and_determinism() {
    let mut fonts = default_latin_fonts();
    fonts.register(build_synthetic_cjk_font()).unwrap();
    let images = ImageAssets::new();

    let spec = json!({
        "metadata": { "title": "S20 Light & Dark Charts" },
        "defaultPageSize": { "width": 460.0, "height": 280.0 },
        "themes": s20_chart_themes(true),
        "defaultTheme": "light",
        "pages": [
            {
                "type": "page",
                "id": "light-chart",
                "root": {
                    "type": "box",
                    "padding": { "top": 12.0, "right": 12.0, "bottom": 12.0, "left": 12.0 },
                    "child": {
                        "type": "chart",
                        "label": "light-rev",
                        "spec": {
                            "type": "timelineBars",
                            "categories": ["FY22", "FY23", "FY24E", "FY25E"],
                            "values": [120.0, -35.0, 180.0, 215.0],
                            "forecastStart": 2,
                            "axisLabel": "Revenue ($M)",
                            "valueFmt": "${:.0f}M"
                        }
                    }
                }
            },
            {
                "type": "page",
                "id": "dark-cjk-chart",
                "theme": "dark",
                "root": {
                    "type": "box",
                    "fill": { "type": "solid", "color": "bg" },
                    "padding": { "top": 12.0, "right": 12.0, "bottom": 12.0, "left": 12.0 },
                    "child": {
                        "type": "chart",
                        "label": "dark-cjk",
                        "spec": {
                            "type": "timelineBars",
                            "categories": ["中文", "测试"],
                            "values": [60.0, 150.0],
                            "forecastStart": 1,
                            "actualLabel": "中文",
                            "forecastLabel": "测试",
                            "axisLabel": "中文",
                            "valueFmt": "{:.0f}",
                            "yLim": { "min": 0.0, "max": 100.0 },
                            "legendLoc": "upperLeft"
                        }
                    }
                }
            }
        ]
    });

    let raw = serde_json::to_string(&spec).unwrap();
    let compiled_a = compile(&raw, &fonts, &images).unwrap();
    let compiled_b = compile(&raw, &fonts, &images).unwrap();
    assert!(
        compiled_a.diagnostics().is_empty(),
        "expected zero diagnostics on valid multi-page light/dark/CJK charts, got {:?}",
        compiled_a.diagnostics()
    );

    let pdf_a = compiled_a.emit_pdf().unwrap();
    let pdf_b = compiled_b.emit_pdf().unwrap();
    assert_eq!(
        pdf_a, pdf_b,
        "chart PDF emission must be bit-for-bit deterministic"
    );
    assert!(
        pdf_a.starts_with(b"%PDF-1.7"),
        "expected valid PDF 1.7 header"
    );

    let parsed = ParsedPdf::parse(&pdf_a);
    let pages = parsed.page_ids();
    assert_eq!(pages.len(), 2);

    // Page 1 (light): ASCII categories, value labels, ticks, axis label, and auto Actual/Forecast legend.
    let p1_text = parsed.extract_page_text(pages[0]);
    for expected in [
        "FY22",
        "FY25E",
        "$120M",
        "-$35M",
        "$215M",
        "Actual",
        "Forecast",
        "Revenue ($M)",
    ] {
        assert!(
            p1_text.contains(expected),
            "expected `{expected}` in page 1 extracted text: {p1_text:?}"
        );
    }

    // Page 2 (dark + CJK + clipped bars under yLim): CJK strings and clipped bar value label recover cleanly.
    let p2_text = parsed.extract_page_text(pages[1]);
    for expected in ["中文", "测试", "60", "150", "100"] {
        assert!(
            p2_text.contains(expected),
            "expected `{expected}` in page 2 extracted text: {p2_text:?}"
        );
    }
    // Clipped plot_box bars must emit PDF clipping path (`W`) on both pages.
    let p2_tokens = tokenize_content_stream(parsed.page_content_stream(pages[1]).as_bytes());
    assert!(
        p2_tokens
            .iter()
            .any(|tok| matches!(tok, StreamToken::Op(op) if op == "W")),
        "expected ClipRect (`W`) operator in page 2 chart content stream"
    );
}

#[test]
fn s20_scenario_6_all_seven_chart_primitives_and_pdf_emit_failed_guards() {
    use crate::charts::{
        ChartPrimitive, ChartScene, ChartStroke, ChartText, ChartTextAnchor, ChartTextBaseline,
        ChartViewport, PathCommand,
    };
    use crate::spec::{Rgba, StrokeStyle};

    let fonts = default_latin_fonts();
    let images = ImageAssets::new();
    let themes = s20_chart_themes(false);

    let base_spec = json!({
        "defaultPageSize": { "width": 300.0, "height": 200.0 },
        "themes": themes,
        "defaultTheme": "light",
        "pages": [{
            "type": "page",
            "root": {
                "type": "chart",
                "spec": {
                    "type": "timelineBars",
                    "categories": ["Q1"],
                    "values": [10.0],
                    "legendLoc": "none"
                }
            }
        }]
    });
    let validated = ingest_json(&serde_json::to_string(&base_spec).unwrap()).unwrap();
    let bound = bind_document(&validated, &fonts, &images).unwrap();
    let out = layout_document(&bound, &fonts).unwrap();

    let pt = |v: f32| Pt::new("test", v).unwrap();
    let pt_pos = |v: f32| Pt::positive("test", v).unwrap();
    let pt_nn = |v: f32| Pt::non_negative("test", v).unwrap();
    let p = |x: f32, y: f32| Point { x: pt(x), y: pt(y) };
    let rgb = |r: u8, g: u8, b: u8| Rgba { r, g, b, a: 255 };
    let stroke = |style: StrokeStyle, w: f32, c: Rgba| ChartStroke {
        width: pt_pos(w),
        color: c,
        style,
    };
    let vp = ChartViewport::new(pt_pos(300.0), pt_pos(200.0)).unwrap();

    // Synthetic scene exercising all 7 ChartPrimitive variants, dashed/dotted strokes, all 5 PathCommands,
    // and all 3 ChartTextAnchor x 3 ChartTextBaseline variants + tnum + italic + zero-alpha skip.
    let all_primitives_scene = ChartScene {
        viewport: vp,
        plot_box: Rect::new(pt(20.0), pt(20.0), pt_nn(260.0), pt_nn(160.0)).unwrap(),
        font_families: vec!["Instrument Sans".to_owned()],
        compact_mode: ChartCompactMode::Regular,
        clip_state: ChartClipState::Unclipped,
        primitives: vec![
            ChartPrimitive::Rect {
                rect: Rect::new(pt(24.0), pt(24.0), pt_nn(40.0), pt_nn(24.0)).unwrap(),
                fill: Some(rgb(37, 99, 235)),
                stroke: Some(stroke(StrokeStyle::Dashed, 1.0, rgb(15, 23, 42))),
                radius: pt_nn(4.0),
            },
            ChartPrimitive::Line {
                start: p(24.0, 60.0),
                end: p(120.0, 60.0),
                stroke: stroke(StrokeStyle::Solid, 1.0, rgb(100, 116, 139)),
            },
            ChartPrimitive::Line {
                start: p(24.0, 68.0),
                end: p(120.0, 68.0),
                stroke: stroke(StrokeStyle::Dashed, 0.75, rgb(100, 116, 139)),
            },
            ChartPrimitive::Line {
                start: p(24.0, 76.0),
                end: p(120.0, 76.0),
                stroke: stroke(StrokeStyle::Dotted, 0.75, rgb(100, 116, 139)),
            },
            ChartPrimitive::Path {
                commands: vec![
                    PathCommand::MoveTo(p(140.0, 30.0)),
                    PathCommand::LineTo(p(180.0, 30.0)),
                    PathCommand::QuadTo {
                        ctrl: p(200.0, 45.0),
                        to: p(180.0, 60.0),
                    },
                    PathCommand::CubicTo {
                        ctrl1: p(170.0, 75.0),
                        ctrl2: p(150.0, 75.0),
                        to: p(140.0, 60.0),
                    },
                    PathCommand::Close,
                ],
                fill: Some(Rgba {
                    r: 16,
                    g: 185,
                    b: 129,
                    a: 128,
                }),
                stroke: Some(stroke(StrokeStyle::Solid, 0.75, rgb(15, 23, 42))),
            },
            ChartPrimitive::Polygon {
                points: vec![p(210.0, 30.0), p(250.0, 30.0), p(230.0, 65.0)],
                fill: Some(rgb(245, 158, 11)),
                stroke: Some(stroke(StrokeStyle::Solid, 0.5, rgb(15, 23, 42))),
            },
            // Degenerate polygon (< 3 vertices) must be ignored cleanly.
            ChartPrimitive::Polygon {
                points: vec![p(10.0, 10.0), p(20.0, 20.0)],
                fill: Some(rgb(245, 158, 11)),
                stroke: None,
            },
            ChartPrimitive::Circle {
                center: p(230.0, 95.0),
                radius: pt_pos(8.0),
                fill: Some(rgb(239, 68, 68)),
                stroke: Some(stroke(StrokeStyle::Dotted, 0.75, rgb(15, 23, 42))),
            },
            ChartPrimitive::ClipRect {
                rect: Rect::new(pt(20.0), pt(110.0), pt_nn(120.0), pt_nn(60.0)).unwrap(),
                children: vec![
                    ChartPrimitive::Rect {
                        rect: Rect::new(pt(10.0), pt(105.0), pt_nn(140.0), pt_nn(70.0)).unwrap(),
                        fill: Some(Rgba {
                            r: 226,
                            g: 232,
                            b: 240,
                            a: 180,
                        }),
                        stroke: None,
                        radius: Pt::ZERO,
                    },
                    ChartPrimitive::Text(ChartText {
                        content: "ClippedTxt".to_owned(),
                        position: p(30.0, 140.0),
                        size: pt_pos(9.0),
                        weight: 500,
                        italic: false,
                        color: rgb(15, 23, 42),
                        anchor: ChartTextAnchor::Start,
                        baseline: ChartTextBaseline::Alphabetic,
                        tnum: true,
                    }),
                ],
            },
            ChartPrimitive::Text(ChartText {
                content: "StartAlpha".to_owned(),
                position: p(150.0, 125.0),
                size: pt_pos(9.0),
                weight: 400,
                italic: false,
                color: rgb(15, 23, 42),
                anchor: ChartTextAnchor::Start,
                baseline: ChartTextBaseline::Alphabetic,
                tnum: false,
            }),
            ChartPrimitive::Text(ChartText {
                content: "MidCap 123".to_owned(),
                position: p(210.0, 145.0),
                size: pt_pos(9.0),
                weight: 600,
                italic: true,
                color: rgb(15, 23, 42),
                anchor: ChartTextAnchor::Middle,
                baseline: ChartTextBaseline::CapCenter,
                tnum: true,
            }),
            ChartPrimitive::Text(ChartText {
                content: "EndHang".to_owned(),
                position: p(275.0, 160.0),
                size: pt_pos(9.0),
                weight: 400,
                italic: false,
                color: rgb(15, 23, 42),
                anchor: ChartTextAnchor::End,
                baseline: ChartTextBaseline::Hanging,
                tnum: false,
            }),
            // Transparent text renders cleanly (parity with Node::Text transparent color).
            ChartPrimitive::Text(ChartText {
                content: "ClearTxt".to_owned(),
                position: p(50.0, 50.0),
                size: pt_pos(9.0),
                weight: 400,
                italic: false,
                color: Rgba {
                    r: 0,
                    g: 0,
                    b: 0,
                    a: 0,
                },
                anchor: ChartTextAnchor::Start,
                baseline: ChartTextBaseline::Alphabetic,
                tnum: false,
            }),
        ],
    };

    let mut custom_layout = out.layout.clone();
    custom_layout.nodes_mut()[0].kind = LaidOutNodeKind::Chart(Box::new(all_primitives_scene));
    let pdf_1 = emit_pdf(&bound, &custom_layout, &fonts).unwrap();
    let pdf_2 = emit_pdf(&bound, &custom_layout, &fonts).unwrap();
    assert_eq!(pdf_1, pdf_2);
    assert!(pdf_1.starts_with(b"%PDF-1.7"));

    let parsed = ParsedPdf::parse(&pdf_1);
    let page0 = parsed.page_ids()[0];
    let text = parsed.extract_page_text(page0);
    for expected in [
        "ClippedTxt",
        "StartAlpha",
        "MidCap 123",
        "EndHang",
        "ClearTxt",
    ] {
        assert!(text.contains(expected), "expected `{expected}` in {text:?}");
    }

    // 4(c): Verify exact `[4w, 2w]` (Dashed) and `[w, 2w]` (Dotted) PDF `d` dash arrays on lines & shapes.
    let segs = extract_page_stroked_segments(&parsed, page0);
    let solid_line = segs
        .iter()
        .find(|s| (s.y1 - 60.0).abs() < 0.05 && (s.y2 - 60.0).abs() < 0.05)
        .expect("expected Solid Line segment at y=60");
    assert_approx(solid_line.x1, 24.0, 0.05, "solid line x1");
    assert_approx(solid_line.x2, 120.0, 0.05, "solid line x2");
    assert_approx(solid_line.line_width, 1.0, 0.01, "solid line width");
    assert_eq!(solid_line.dash, None, "Solid line must have no dash array");

    let dashed_line = segs
        .iter()
        .find(|s| (s.y1 - 68.0).abs() < 0.05 && (s.y2 - 68.0).abs() < 0.05)
        .expect("expected Dashed Line segment at y=68");
    assert_approx(dashed_line.line_width, 0.75, 0.01, "dashed line width");
    let (dashed_arr, dashed_phase) = dashed_line
        .dash
        .as_ref()
        .expect("Dashed line must set PDF `d` dash array");
    assert_eq!(dashed_arr.len(), 2);
    assert_approx(dashed_arr[0], 4.0 * 0.75, 0.01, "Dashed on = 4w");
    assert_approx(dashed_arr[1], 2.0 * 0.75, 0.01, "Dashed off = 2w");
    assert_approx(*dashed_phase, 0.0, 0.01, "Dashed phase");

    let dotted_line = segs
        .iter()
        .find(|s| (s.y1 - 76.0).abs() < 0.05 && (s.y2 - 76.0).abs() < 0.05)
        .expect("expected Dotted Line segment at y=76");
    assert_approx(dotted_line.line_width, 0.75, 0.01, "dotted line width");
    let (dotted_arr, dotted_phase) = dotted_line
        .dash
        .as_ref()
        .expect("Dotted line must set PDF `d` dash array");
    assert_eq!(dotted_arr.len(), 2);
    assert_approx(dotted_arr[0], 0.75, 0.01, "Dotted on = w");
    assert_approx(dotted_arr[1], 2.0 * 0.75, 0.01, "Dotted off = 2w");
    assert_approx(*dotted_phase, 0.0, 0.01, "Dotted phase");

    // 4(d): Parse every filled/stroked path in the stream to verify Rect, Path (QuadTo/CubicTo),
    // Polygon (3 vertices), Circle, and ClipRect individually by color, path ops, and geometry.
    #[derive(Debug)]
    struct EmittedPath {
        paint_op: String,
        rgb: [f32; 3],
        dash: Option<DashPattern>,
        ops: Vec<String>,
        pts: Vec<(f32, f32)>,
    }
    let parse_paths = |stream: &str| -> Vec<EmittedPath> {
        let mut out = Vec::new();
        let mut fill_rgb = [0.0_f32; 3];
        let mut stroke_rgb = [0.0_f32; 3];
        let mut cur_dash: Option<DashPattern> = None;
        let mut state_stack: Vec<([f32; 3], [f32; 3], Option<DashPattern>)> = Vec::new();
        let mut cur_ops: Vec<String> = Vec::new();
        let mut cur_pts: Vec<(f32, f32)> = Vec::new();
        let mut operands: Vec<StreamToken> = Vec::new();
        for tok in tokenize_content_stream(stream.as_bytes()) {
            match tok {
                StreamToken::Op(op) => {
                    match op.as_str() {
                        "q" => state_stack.push((fill_rgb, stroke_rgb, cur_dash.clone())),
                        "Q" => {
                            if let Some((f, s, d)) = state_stack.pop() {
                                fill_rgb = f;
                                stroke_rgb = s;
                                cur_dash = d;
                            }
                            cur_ops.clear();
                            cur_pts.clear();
                        }
                        "rg" if operands.len() >= 3 => {
                            let b = operands.len() - 3;
                            if let (
                                StreamToken::Number(r),
                                StreamToken::Number(g),
                                StreamToken::Number(bl),
                            ) = (&operands[b], &operands[b + 1], &operands[b + 2])
                            {
                                fill_rgb = [*r, *g, *bl];
                            }
                        }
                        "RG" if operands.len() >= 3 => {
                            let b = operands.len() - 3;
                            if let (
                                StreamToken::Number(r),
                                StreamToken::Number(g),
                                StreamToken::Number(bl),
                            ) = (&operands[b], &operands[b + 1], &operands[b + 2])
                            {
                                stroke_rgb = [*r, *g, *bl];
                            }
                        }
                        "d" if operands.len() >= 3 => {
                            if let Some(StreamToken::Number(phase)) = operands.last() {
                                let arr: Vec<f32> = operands[..operands.len() - 1]
                                    .iter()
                                    .filter_map(|t| match t {
                                        StreamToken::Number(n) => Some(*n),
                                        _ => None,
                                    })
                                    .collect();
                                cur_dash = Some((arr, *phase));
                            }
                        }
                        "m" | "l" if operands.len() >= 2 => {
                            let b = operands.len() - 2;
                            if let (StreamToken::Number(x), StreamToken::Number(y)) =
                                (&operands[b], &operands[b + 1])
                            {
                                cur_ops.push(op);
                                cur_pts.push((*x, *y));
                            }
                        }
                        "c" if operands.len() >= 6 => {
                            let b = operands.len() - 6;
                            if let (StreamToken::Number(x), StreamToken::Number(y)) =
                                (&operands[b + 4], &operands[b + 5])
                            {
                                cur_ops.push(op);
                                cur_pts.push((*x, *y));
                            }
                        }
                        "h" => cur_ops.push(op),
                        "f" | "f*" | "S" | "s" | "B" | "B*" => {
                            let rgb = if op == "S" || op == "s" {
                                stroke_rgb
                            } else {
                                fill_rgb
                            };
                            out.push(EmittedPath {
                                paint_op: op,
                                rgb,
                                dash: cur_dash.clone(),
                                ops: std::mem::take(&mut cur_ops),
                                pts: std::mem::take(&mut cur_pts),
                            });
                        }
                        "n" => {
                            cur_ops.clear();
                            cur_pts.clear();
                        }
                        _ => {}
                    }
                    operands.clear();
                }
                other => operands.push(other),
            }
        }
        out
    };
    let matches_rgb = |c: [f32; 3], r: u8, g: u8, b: u8| -> bool {
        (c[0] - f32::from(r) / 255.0).abs() < 0.005
            && (c[1] - f32::from(g) / 255.0).abs() < 0.005
            && (c[2] - f32::from(b) / 255.0).abs() < 0.005
    };
    let path_bbox = |pts: &[(f32, f32)]| -> (f32, f32, f32, f32) {
        let min_x = pts.iter().map(|p| p.0).fold(f32::INFINITY, f32::min);
        let min_y = pts.iter().map(|p| p.1).fold(f32::INFINITY, f32::min);
        let max_x = pts.iter().map(|p| p.0).fold(f32::NEG_INFINITY, f32::max);
        let max_y = pts.iter().map(|p| p.1).fold(f32::NEG_INFINITY, f32::max);
        (min_x, min_y, max_x - min_x, max_y - min_y)
    };

    let page0_stream = parsed.page_content_stream(page0);
    let paths = parse_paths(&page0_stream);

    // Rect (24, 24, 40x24, r=4, fill RGB 37,99,235 + dashed stroke w=1.0 -> [4.0, 2.0]):
    let rect_fill = paths
        .iter()
        .find(|p| p.paint_op == "f" && matches_rgb(p.rgb, 37, 99, 235))
        .expect("expected Rect fill path");
    assert_eq!(
        rect_fill.ops.iter().filter(|o| *o == "c").count(),
        4,
        "rounded Rect must emit 4 cubic corner curves"
    );
    let (rx, ry, rw, rh) = path_bbox(&rect_fill.pts);
    assert_approx(rx, 24.0, 0.05, "Rect x");
    assert_approx(ry, 24.0, 0.05, "Rect y");
    assert_approx(rw, 40.0, 0.05, "Rect w");
    assert_approx(rh, 24.0, 0.05, "Rect h");
    let rect_stroke = paths
        .iter()
        .find(|p| {
            p.paint_op == "S"
                && p.ops.iter().filter(|o| *o == "c").count() == 4
                && p.dash.as_ref().is_some_and(|(a, _)| {
                    a.len() == 2 && (a[0] - 4.0).abs() < 0.05 && (a[1] - 2.0).abs() < 0.05
                })
        })
        .expect("expected rounded Rect dashed [4, 2] stroke");
    assert_eq!(rect_stroke.pts, rect_fill.pts);

    // Path (MoveTo, LineTo, QuadTo, CubicTo, Close; fill RGB 16,185,129):
    let path_fill = paths
        .iter()
        .find(|p| p.paint_op == "f" && matches_rgb(p.rgb, 16, 185, 129))
        .expect("expected ChartPrimitive::Path fill");
    assert!(
        path_fill.ops.iter().filter(|o| *o == "c").count() >= 2,
        "Path with QuadTo + CubicTo must emit >= 2 curve segments, got {:?}",
        path_fill.ops
    );
    assert!(
        path_fill.ops.iter().any(|o| o == "h"),
        "Path must close with `h`"
    );
    assert_approx(path_fill.pts[0].0, 140.0, 0.05, "Path MoveTo x");
    assert_approx(path_fill.pts[0].1, 30.0, 0.05, "Path MoveTo y");
    assert_approx(path_fill.pts[1].0, 180.0, 0.05, "Path LineTo x");
    assert_approx(path_fill.pts[1].1, 30.0, 0.05, "Path LineTo y");

    // Polygon (3 vertices; fill RGB 245,158,11): exactly 1 fill + 1 stroke, and the 2-vertex polygon emits NONE.
    let poly_fills: Vec<&EmittedPath> = paths
        .iter()
        .filter(|p| p.paint_op == "f" && matches_rgb(p.rgb, 245, 158, 11))
        .collect();
    assert_eq!(
        poly_fills.len(),
        1,
        "only the 3-vertex polygon must be painted (2-vertex polygon must emit zero draws)"
    );
    assert_eq!(
        poly_fills[0].pts,
        vec![(210.0, 30.0), (250.0, 30.0), (230.0, 65.0)]
    );
    assert!(poly_fills[0].ops.iter().any(|o| o == "h"));

    // Circle (center 230, 95, r=8; fill RGB 239,68,68): 4 cubic arcs spanning [222..238] x [87..103].
    let circle_fill = paths
        .iter()
        .find(|p| p.paint_op == "f" && matches_rgb(p.rgb, 239, 68, 68))
        .expect("expected Circle fill path");
    assert_eq!(circle_fill.ops.iter().filter(|o| *o == "c").count(), 4);
    let (cx0, cy0, cw, ch) = path_bbox(&circle_fill.pts);
    assert_approx(cx0, 222.0, 0.05, "Circle left");
    assert_approx(cy0, 87.0, 0.05, "Circle top");
    assert_approx(cw, 16.0, 0.05, "Circle diameter w");
    assert_approx(ch, 16.0, 0.05, "Circle diameter h");

    let tokens = tokenize_content_stream(page0_stream.as_bytes());
    assert!(
        tokens
            .iter()
            .any(|t| matches!(t, StreamToken::Op(op) if op == "W")),
        "expected ClipRect (`W`) operator"
    );

    // Blocker 3: Standalone < 3-vertex polygons (0, 1, 2 vertices, filled + stroked) emit ZERO PDF draw ops.
    let mut degen_layout = out.layout.clone();
    degen_layout.nodes_mut()[0].kind = LaidOutNodeKind::Chart(Box::new(ChartScene {
        viewport: vp,
        plot_box: Rect::new(pt(10.0), pt(10.0), pt_nn(100.0), pt_nn(100.0)).unwrap(),
        font_families: vec!["Instrument Sans".to_owned()],
        compact_mode: ChartCompactMode::Regular,
        clip_state: ChartClipState::Unclipped,
        primitives: vec![
            ChartPrimitive::Polygon {
                points: vec![],
                fill: Some(rgb(245, 158, 11)),
                stroke: Some(stroke(StrokeStyle::Solid, 1.0, rgb(15, 23, 42))),
            },
            ChartPrimitive::Polygon {
                points: vec![p(10.0, 10.0)],
                fill: Some(rgb(245, 158, 11)),
                stroke: Some(stroke(StrokeStyle::Solid, 1.0, rgb(15, 23, 42))),
            },
            ChartPrimitive::Polygon {
                points: vec![p(10.0, 10.0), p(40.0, 40.0)],
                fill: Some(rgb(245, 158, 11)),
                stroke: Some(stroke(StrokeStyle::Solid, 1.0, rgb(15, 23, 42))),
            },
        ],
    }));
    let degen_pdf = emit_pdf(&bound, &degen_layout, &fonts).unwrap();
    let degen_parsed = ParsedPdf::parse(&degen_pdf);
    let degen_paths = parse_paths(&degen_parsed.page_content_stream(degen_parsed.page_ids()[0]));
    assert!(
        degen_paths.is_empty(),
        "polygons with < 3 vertices must emit zero PDF draw commands, got {degen_paths:?}"
    );

    // 4(a) & 4(b): Verify exact PDF `Tm` X/Y coordinates for:
    // - `'tnum' 1` equal glyph advances for "111" vs "888" vs strictly unequal advances under `tnum: false`;
    // - `Start`/`Middle`/`End` horizontal anchoring and `Alphabetic`/`CapCenter`/`Hanging` baselines matching `resolve_baseline_y`.
    let shaper = crate::text::TextShaper::new(&fonts);
    let families = ["Instrument Sans"];
    let prop_style = crate::text::TextMeasureStyle {
        families: &families,
        size: pt_pos(10.0),
        weight: 400,
        italic: false,
        letter_spacing: Pt::ZERO,
        tnum: false,
    };
    let measured_hg_w = crate::text::FontMeasurer::measure_text(&shaper, "Hg123", &prop_style)
        .width
        .get();
    let cap_h = crate::text::FontMeasurer::cap_height_pt(&shaper, &prop_style);
    assert!(cap_h.get() > 4.0, "expected positive cap_height");

    let text_geometry_scene = ChartScene {
        viewport: vp,
        plot_box: Rect::new(pt(10.0), pt(10.0), pt_nn(280.0), pt_nn(180.0)).unwrap(),
        font_families: vec!["Instrument Sans".to_owned()],
        compact_mode: ChartCompactMode::Regular,
        clip_state: ChartClipState::Unclipped,
        primitives: vec![
            // [0, 1]: tnum: true ("111" vs "888", End-anchored at x=200) -> identical `tm_x` (equal advance).
            ChartPrimitive::Text(ChartText {
                content: "111".to_owned(),
                position: p(200.0, 25.0),
                size: pt_pos(10.0),
                weight: 400,
                italic: false,
                color: rgb(15, 23, 42),
                anchor: ChartTextAnchor::End,
                baseline: ChartTextBaseline::Alphabetic,
                tnum: true,
            }),
            ChartPrimitive::Text(ChartText {
                content: "888".to_owned(),
                position: p(200.0, 40.0),
                size: pt_pos(10.0),
                weight: 400,
                italic: false,
                color: rgb(15, 23, 42),
                anchor: ChartTextAnchor::End,
                baseline: ChartTextBaseline::Alphabetic,
                tnum: true,
            }),
            // [2, 3]: tnum: false ("111" vs "888", End-anchored at x=200) -> unequal `tm_x` ("111" narrower).
            ChartPrimitive::Text(ChartText {
                content: "111".to_owned(),
                position: p(200.0, 55.0),
                size: pt_pos(10.0),
                weight: 400,
                italic: false,
                color: rgb(15, 23, 42),
                anchor: ChartTextAnchor::End,
                baseline: ChartTextBaseline::Alphabetic,
                tnum: false,
            }),
            ChartPrimitive::Text(ChartText {
                content: "888".to_owned(),
                position: p(200.0, 70.0),
                size: pt_pos(10.0),
                weight: 400,
                italic: false,
                color: rgb(15, 23, 42),
                anchor: ChartTextAnchor::End,
                baseline: ChartTextBaseline::Alphabetic,
                tnum: false,
            }),
            // [4, 5, 6]: Start / Middle / End at identical (150.0, 95.0), Alphabetic.
            ChartPrimitive::Text(ChartText {
                content: "Hg123".to_owned(),
                position: p(150.0, 95.0),
                size: pt_pos(10.0),
                weight: 400,
                italic: false,
                color: rgb(15, 23, 42),
                anchor: ChartTextAnchor::Start,
                baseline: ChartTextBaseline::Alphabetic,
                tnum: false,
            }),
            ChartPrimitive::Text(ChartText {
                content: "Hg123".to_owned(),
                position: p(150.0, 95.0),
                size: pt_pos(10.0),
                weight: 400,
                italic: false,
                color: rgb(15, 23, 42),
                anchor: ChartTextAnchor::Middle,
                baseline: ChartTextBaseline::Alphabetic,
                tnum: false,
            }),
            ChartPrimitive::Text(ChartText {
                content: "Hg123".to_owned(),
                position: p(150.0, 95.0),
                size: pt_pos(10.0),
                weight: 400,
                italic: false,
                color: rgb(15, 23, 42),
                anchor: ChartTextAnchor::End,
                baseline: ChartTextBaseline::Alphabetic,
                tnum: false,
            }),
            // [7, 8, 9]: Alphabetic / CapCenter / Hanging at identical (40.0, 140.0), Start.
            ChartPrimitive::Text(ChartText {
                content: "Hg123".to_owned(),
                position: p(40.0, 140.0),
                size: pt_pos(10.0),
                weight: 400,
                italic: false,
                color: rgb(15, 23, 42),
                anchor: ChartTextAnchor::Start,
                baseline: ChartTextBaseline::Alphabetic,
                tnum: false,
            }),
            ChartPrimitive::Text(ChartText {
                content: "Hg123".to_owned(),
                position: p(40.0, 140.0),
                size: pt_pos(10.0),
                weight: 400,
                italic: false,
                color: rgb(15, 23, 42),
                anchor: ChartTextAnchor::Start,
                baseline: ChartTextBaseline::CapCenter,
                tnum: false,
            }),
            ChartPrimitive::Text(ChartText {
                content: "Hg123".to_owned(),
                position: p(40.0, 140.0),
                size: pt_pos(10.0),
                weight: 400,
                italic: false,
                color: rgb(15, 23, 42),
                anchor: ChartTextAnchor::Start,
                baseline: ChartTextBaseline::Hanging,
                tnum: false,
            }),
        ],
    };
    let mut text_geo_layout = out.layout.clone();
    text_geo_layout.nodes_mut()[0].kind = LaidOutNodeKind::Chart(Box::new(text_geometry_scene));
    let text_geo_pdf = emit_pdf(&bound, &text_geo_layout, &fonts).unwrap();
    let text_geo_parsed = ParsedPdf::parse(&text_geo_pdf);
    let tms = extract_page_text_matrices(&text_geo_parsed, text_geo_parsed.page_ids()[0]);
    assert_eq!(tms.len(), 10, "expected 10 text matrices, got {tms:?}");

    // (a) `'tnum' 1` advance equality vs proportional inequality in emitted PDF:
    assert_approx(
        tms[0].1,
        tms[1].1,
        0.005,
        "tnum=true '111' vs '888' End Tm x",
    );
    assert!(
        tms[2].1 - tms[3].1 > 0.5,
        "tnum=false '111' ({}) must be strictly narrower than '888' ({})",
        tms[2].1,
        tms[3].1
    );
    assert!(
        tms[2].1 - tms[0].1 > 0.5,
        "tnum=true '111' ({}) must have strictly wider tabular advance than tnum=false '111' ({})",
        tms[0].1,
        tms[2].1
    );

    // (b) Anchor X offsets (`End < Middle < Start`) and baseline Y offsets (`resolve_baseline_y`):
    assert_approx(tms[4].1, 150.0, 0.01, "Start anchor Tm x");
    assert_approx(
        tms[5].1,
        150.0 - 0.5 * measured_hg_w,
        0.01,
        "Middle anchor Tm x",
    );
    assert_approx(tms[6].1, 150.0 - measured_hg_w, 0.01, "End anchor Tm x");
    assert!(tms[6].1 < tms[5].1 && tms[5].1 < tms[4].1);

    let y_alpha =
        crate::charts::resolve_baseline_y(pt(140.0), cap_h, ChartTextBaseline::Alphabetic).get();
    let y_cap =
        crate::charts::resolve_baseline_y(pt(140.0), cap_h, ChartTextBaseline::CapCenter).get();
    let y_hang =
        crate::charts::resolve_baseline_y(pt(140.0), cap_h, ChartTextBaseline::Hanging).get();
    assert_approx(tms[7].2, y_alpha, 0.01, "Alphabetic baseline Tm y");
    assert_approx(tms[8].2, y_cap, 0.01, "CapCenter baseline Tm y");
    assert_approx(tms[9].2, y_hang, 0.01, "Hanging baseline Tm y");
    assert!(tms[7].2 < tms[8].2 && tms[8].2 < tms[9].2);

    // Defensive `PdfEmitFailed` guards:
    // 1. Layout kind mismatch (`BoundNode::Chart` vs `LaidOutNodeKind::Rule`).
    let mut bad_kind = out.layout.clone();
    bad_kind.nodes_mut()[0].kind = LaidOutNodeKind::Rule;
    let err = emit_pdf(&bound, &bad_kind, &fonts).unwrap_err();
    assert_eq!(err.code(), ErrorCode::PdfEmitFailed);

    // 2. Coordinate-overflow (`f32::MAX`) on each primitive variant — including a valid `ClipRect`
    // containing an overflowing child (4(e)) — fails cleanly with `PdfEmitFailed` and balanced clip pop.
    let overflow_cases: Vec<ChartPrimitive> = vec![
        ChartPrimitive::Rect {
            rect: Rect::new(pt(f32::MAX), pt(10.0), pt_nn(10.0), pt_nn(10.0)).unwrap(),
            fill: Some(rgb(0, 0, 0)),
            stroke: None,
            radius: Pt::ZERO,
        },
        ChartPrimitive::Line {
            start: p(f32::MAX, 10.0),
            end: p(f32::MAX, 20.0),
            stroke: stroke(StrokeStyle::Solid, 1.0, rgb(0, 0, 0)),
        },
        ChartPrimitive::Line {
            start: p(10.0, 10.0),
            end: p(20.0, 10.0),
            stroke: stroke(StrokeStyle::Dashed, f32::MAX, rgb(0, 0, 0)),
        },
        ChartPrimitive::Path {
            commands: vec![
                PathCommand::MoveTo(p(f32::MAX, 10.0)),
                PathCommand::LineTo(p(f32::MAX, 20.0)),
            ],
            fill: None,
            stroke: Some(stroke(StrokeStyle::Solid, 1.0, rgb(0, 0, 0))),
        },
        ChartPrimitive::Polygon {
            points: vec![p(-f32::MAX, 0.0), p(f32::MAX, 0.0), p(10.0, 10.0)],
            fill: Some(rgb(0, 0, 0)),
            stroke: None,
        },
        ChartPrimitive::Circle {
            center: p(f32::MAX, 10.0),
            radius: pt_pos(5.0),
            fill: Some(rgb(0, 0, 0)),
            stroke: None,
        },
        ChartPrimitive::ClipRect {
            rect: Rect::new(pt(f32::MAX), pt(10.0), pt_nn(20.0), pt_nn(20.0)).unwrap(),
            children: vec![ChartPrimitive::Line {
                start: p(0.0, 0.0),
                end: p(5.0, 5.0),
                stroke: stroke(StrokeStyle::Solid, 1.0, rgb(0, 0, 0)),
            }],
        },
        // 4(e): Valid ClipRect pushing clip state whose child overflows — must pop cleanly & return PdfEmitFailed.
        ChartPrimitive::ClipRect {
            rect: Rect::new(pt(20.0), pt(20.0), pt_nn(100.0), pt_nn(100.0)).unwrap(),
            children: vec![ChartPrimitive::Line {
                start: p(f32::MAX, 10.0),
                end: p(f32::MAX, 20.0),
                stroke: stroke(StrokeStyle::Solid, 1.0, rgb(0, 0, 0)),
            }],
        },
        ChartPrimitive::Text(ChartText {
            content: "Overflow".to_owned(),
            position: p(f32::MAX, 20.0),
            size: pt_pos(9.0),
            weight: 400,
            italic: false,
            color: rgb(0, 0, 0),
            anchor: ChartTextAnchor::Start,
            baseline: ChartTextBaseline::Alphabetic,
            tnum: false,
        }),
    ];
    for (idx, prim) in overflow_cases.into_iter().enumerate() {
        let mut overflow_layout = out.layout.clone();
        overflow_layout.nodes_mut()[0].kind = LaidOutNodeKind::Chart(Box::new(ChartScene {
            viewport: vp,
            plot_box: Rect::new(pt(10.0), pt(10.0), pt_nn(100.0), pt_nn(100.0)).unwrap(),
            font_families: vec!["Instrument Sans".to_owned()],
            compact_mode: ChartCompactMode::Regular,
            clip_state: ChartClipState::Unclipped,
            primitives: vec![prim],
        }));
        let err = emit_pdf(&bound, &overflow_layout, &fonts)
            .expect_err(&format!("overflow case {idx} must return PdfEmitFailed"));
        assert_eq!(
            err.code(),
            ErrorCode::PdfEmitFailed,
            "overflow case {idx} must return PdfEmitFailed"
        );
    }
}

#[test]
fn s20_regression_extreme_out_of_range_values_under_explicit_ylim_emit_cleanly() {
    let fonts = default_latin_fonts();
    let images = ImageAssets::new();
    let spec = json!({
        "defaultPageSize": { "width": 400.0, "height": 300.0 },
        "themes": s20_chart_themes(false),
        "defaultTheme": "light",
        "pages": [{
            "type": "page",
            "id": "extreme-ylim",
            "root": {
                "type": "chart",
                "label": "clipped-extreme",
                "spec": {
                    "type": "timelineBars",
                    "categories": ["High", "Low"],
                    "values": [1e36, -1e36],
                    "yLim": { "min": 0.0, "max": 1.0 },
                    "showValues": false,
                    "legendLoc": "none"
                }
            }
        }]
    });

    let raw = serde_json::to_string(&spec).unwrap();
    let compiled = compile(&raw, &fonts, &images).unwrap();
    assert!(
        compiled.diagnostics().is_empty(),
        "expected 0 diagnostics, got {:?}",
        compiled.diagnostics()
    );

    let pdf_a = compiled.emit_pdf().unwrap();
    let pdf_b = compiled.emit_pdf().unwrap();
    assert_eq!(pdf_a, pdf_b);
    let parsed_pdf = ParsedPdf::parse(&pdf_a);
    let p0_tokens = tokenize_content_stream(
        parsed_pdf
            .page_content_stream(parsed_pdf.page_ids()[0])
            .as_bytes(),
    );
    assert!(
        p0_tokens
            .iter()
            .any(|t| matches!(t, StreamToken::Op(op) if op == "W")),
        "expected ClipRect (`W`) clipping extreme out-of-range bars"
    );

    let dbg_a = compiled
        .emit_debug_pdf(&DebugPdfOptions::default())
        .unwrap();
    let dbg_b = compiled
        .emit_debug_pdf(&DebugPdfOptions::default())
        .unwrap();
    assert_eq!(dbg_a, dbg_b);
    let parsed_dbg = ParsedPdf::parse(&dbg_a);
    assert_eq!(parsed_dbg.page_ids().len(), 1);
}

#[test]
fn s20_scenario_7_debug_pdf_chart_plot_box_overlays_and_diagnostic_highlights() {
    let fonts = default_latin_fonts();
    let images = ImageAssets::new();
    let themes = s20_chart_themes(false);

    // 1. Valid chart doc placed inside padded box at (20, 30) so plotBox translation is strictly non-zero.
    let valid_spec = json!({
        "metadata": { "title": "Valid Debug Chart" },
        "defaultPageSize": { "width": 440.0, "height": 280.0 },
        "themes": themes.clone(),
        "defaultTheme": "light",
        "pages": [{
            "type": "page",
            "id": "valid",
            "root": {
                "type": "box",
                "padding": { "top": 30.0, "right": 20.0, "bottom": 10.0, "left": 20.0 },
                "child": {
                    "type": "chart",
                    "label": "valid-rev",
                    "spec": {
                        "type": "timelineBars",
                        "categories": ["FY22", "FY23", "FY24E"],
                        "values": [100.0, 140.0, 180.0],
                        "forecastStart": 2
                    }
                }
            }
        }]
    });
    let validated_valid = ingest_json(&serde_json::to_string(&valid_spec).unwrap()).unwrap();
    let bound_valid = bind_document(&validated_valid, &fonts, &images).unwrap();
    let laid_out_valid = layout_document(&bound_valid, &fonts).unwrap();
    let chart_node = laid_out_valid.layout.node(NodeId::new(1)).unwrap();
    let LaidOutNodeKind::Chart(ref chart_scene) = chart_node.kind else {
        panic!("expected LaidOutNodeKind::Chart at node 1");
    };
    let expected_px = chart_node.rect.x().get() + chart_scene.plot_box.x().get();
    let expected_py = chart_node.rect.y().get() + chart_scene.plot_box.y().get();
    let expected_pw = chart_scene.plot_box.width().get();
    let expected_ph = chart_scene.plot_box.height().get();
    assert!(
        expected_px > 20.0 && expected_py > 30.0,
        "expected non-zero translated plotBox origin inside padded box"
    );

    let compiled_valid = compile(
        &serde_json::to_string(&valid_spec).unwrap(),
        &fonts,
        &images,
    )
    .unwrap();
    assert!(compiled_valid.diagnostics().is_empty());
    let dbg_valid_a = compiled_valid
        .emit_debug_pdf(&DebugPdfOptions::default())
        .unwrap();
    let dbg_valid_b = compiled_valid
        .emit_debug_pdf(&DebugPdfOptions::default())
        .unwrap();
    assert_eq!(dbg_valid_a, dbg_valid_b);

    let parsed_valid = ParsedPdf::parse(&dbg_valid_a);
    let valid_page = parsed_valid.page_ids()[0];
    let valid_tokens =
        tokenize_content_stream(parsed_valid.page_content_stream(valid_page).as_bytes());
    // Verify teal `COLOR_CHART_PLOT_BOX` (#0D9488) dashed stroke AND translated plotBox rect coordinates
    // in page-local top-left space (emitted as `m`/`l` path segments stroked with `S`).
    let tr = 13.0_f32 / 255.0;
    let tg = 148.0_f32 / 255.0;
    let tb = 136.0_f32 / 255.0;
    let mut teal_stroke_active = false;
    let mut path_pts: Vec<(f32, f32)> = Vec::new();
    let mut found_translated_plot_box = false;
    let mut operands: Vec<StreamToken> = Vec::new();
    for tok in valid_tokens {
        match tok {
            StreamToken::Op(op) => {
                match op.as_str() {
                    "RG" if operands.len() >= 3 => {
                        let base = operands.len() - 3;
                        if let (
                            StreamToken::Number(r),
                            StreamToken::Number(g),
                            StreamToken::Number(b),
                        ) = (&operands[base], &operands[base + 1], &operands[base + 2])
                        {
                            teal_stroke_active = (*r - tr).abs() < 0.005
                                && (*g - tg).abs() < 0.005
                                && (*b - tb).abs() < 0.005;
                        }
                    }
                    "m" | "l" if operands.len() >= 2 => {
                        let base = operands.len() - 2;
                        if let (StreamToken::Number(x), StreamToken::Number(y)) =
                            (&operands[base], &operands[base + 1])
                        {
                            path_pts.push((*x, *y));
                        }
                    }
                    "S" | "s" => {
                        if teal_stroke_active && path_pts.len() >= 4 {
                            let min_x = path_pts.iter().map(|p| p.0).fold(f32::INFINITY, f32::min);
                            let min_y = path_pts.iter().map(|p| p.1).fold(f32::INFINITY, f32::min);
                            let max_x = path_pts
                                .iter()
                                .map(|p| p.0)
                                .fold(f32::NEG_INFINITY, f32::max);
                            let max_y = path_pts
                                .iter()
                                .map(|p| p.1)
                                .fold(f32::NEG_INFINITY, f32::max);
                            if (min_x - expected_px).abs() < 0.1
                                && (min_y - expected_py).abs() < 0.1
                                && ((max_x - min_x) - expected_pw).abs() < 0.1
                                && ((max_y - min_y) - expected_ph).abs() < 0.1
                            {
                                found_translated_plot_box = true;
                            }
                        }
                        path_pts.clear();
                    }
                    "f" | "f*" | "n" | "B" | "B*" | "q" => {
                        path_pts.clear();
                    }
                    "Q" => {
                        teal_stroke_active = false;
                        path_pts.clear();
                    }
                    _ => {}
                }
                operands.clear();
            }
            other => operands.push(other),
        }
    }
    assert!(
        found_translated_plot_box,
        "expected teal (#0D9488) translated plotBox rect ({expected_px}, {expected_py}, {expected_pw}x{expected_ph}) in debug PDF"
    );

    // 2. Failing chart doc (`CHART_TOO_SMALL`, `CHART_LABEL_COLLISION`, `UNBOUNDED_SIZE`):
    // emit_pdf is blocked, while emit_debug_pdf succeeds deterministically with diagnostic highlights/pills.
    let failing_spec = json!({
        "metadata": { "title": "Failing Debug Charts" },
        "defaultPageSize": { "width": 400.0, "height": 260.0 },
        "themes": themes,
        "defaultTheme": "light",
        "pages": [
            {
                "type": "page",
                "id": "too-small",
                "root": {
                    "type": "box",
                    "width": 95.0,
                    "height": 65.0,
                    "child": {
                        "type": "chart",
                        "label": "tiny-chart",
                        "spec": {
                            "type": "timelineBars",
                            "categories": ["FY22", "FY23"],
                            "values": [100.0, 140.0]
                        }
                    }
                }
            },
            {
                "type": "page",
                "id": "collision",
                "root": {
                    "type": "box",
                    "width": 180.0,
                    "height": 160.0,
                    "child": {
                        "type": "chart",
                        "label": "crowded-chart",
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
                "id": "unbounded",
                "root": {
                    "type": "stack",
                    "children": [{
                        "node": {
                            "type": "chart",
                            "label": "unbounded-chart",
                            "spec": {
                                "type": "timelineBars",
                                "categories": ["Q1", "Q2"],
                                "values": [10.0, 20.0]
                            }
                        }
                    }]
                }
            }
        ]
    });
    let compiled_fail = compile(
        &serde_json::to_string(&failing_spec).unwrap(),
        &fonts,
        &images,
    )
    .unwrap();
    assert!(matches!(
        compiled_fail.emit_pdf(),
        Err(F10Error::EmitBlocked { error_count }) if error_count.get() == 3
    ));
    let dbg_fail_a = compiled_fail
        .emit_debug_pdf(&DebugPdfOptions::default())
        .unwrap();
    let dbg_fail_b = compiled_fail
        .emit_debug_pdf(&DebugPdfOptions::default())
        .unwrap();
    assert_eq!(dbg_fail_a, dbg_fail_b);

    let parsed_fail = ParsedPdf::parse(&dbg_fail_a);
    let fail_pages = parsed_fail.page_ids();
    assert_eq!(fail_pages.len(), 3);
    assert!(
        parsed_fail
            .extract_page_text(fail_pages[0])
            .contains("CHART_TOO_SMALL")
    );
    assert!(
        parsed_fail
            .extract_page_text(fail_pages[1])
            .contains("CHART_LABEL_COLLISION")
    );
    assert!(
        parsed_fail
            .extract_page_text(fail_pages[2])
            .contains("UNBOUNDED_SIZE")
    );
}

#[test]
fn s21_scenario_7_end_to_end_multi_scenario_lines_marks_light_dark_cjk_markdown_debug_and_pdf() {
    use crate::{MarkdownOptions, MarkdownView};

    let mut fonts = default_latin_fonts();
    fonts.register(build_synthetic_cjk_font()).unwrap();
    let images = ImageAssets::new();

    // 1. Clean 3-page document:
    //    - Page 1 (light): `multiScenarioLines` with branching Historical/Bull/Base/Bear, clustered
    //      PAV endpoint labels, forecast zone, `referenceLine`, and `callout`.
    //    - Page 2 (dark): `timelineBars` with `referenceLine` and `callout` marks.
    //    - Page 3 (dark + CJK): `multiScenarioLines` with CJK series, categories, and marks.
    let clean_spec = json!({
        "metadata": { "title": "S21 Multi-Scenario & Marks" },
        "defaultPageSize": { "width": 500.0, "height": 300.0 },
        "themes": s20_chart_themes(true),
        "defaultTheme": "light",
        "pages": [
            {
                "type": "page",
                "id": "light-scenarios",
                "root": {
                    "type": "box",
                    "padding": { "top": 12.0, "right": 12.0, "bottom": 12.0, "left": 12.0 },
                    "child": {
                        "type": "chart",
                        "label": "scenario-lines",
                        "spec": {
                            "type": "multiScenarioLines",
                            "categories": ["FY22", "FY23", "FY24", "FY25E", "FY26E"],
                            "series": [
                                {
                                    "name": "Historical",
                                    "values": [80.0, 92.0, 100.0, null, null],
                                    "color": "ink"
                                },
                                {
                                    "name": "Bull",
                                    "values": [null, null, 100.0, 128.0, 152.0],
                                    "color": "#10b981",
                                    "lineStyle": "dashed",
                                    "marker": "triangleUp"
                                },
                                {
                                    "name": "Base",
                                    "values": [null, null, 100.0, 118.0, 150.5],
                                    "color": "accent"
                                },
                                {
                                    "name": "Bear",
                                    "values": [null, null, 100.0, 94.0, 88.0],
                                    "color": "#ef4444",
                                    "lineStyle": "dotted",
                                    "marker": "diamond"
                                }
                            ],
                            "forecastStart": 3,
                            "axisLabel": "Revenue ($M)",
                            "valueFmt": "${:.1f}M",
                            "marks": [
                                {
                                    "type": "referenceLine",
                                    "value": 165.0,
                                    "label": "Target $165M",
                                    "color": "#64748b",
                                    "lineStyle": "dashed"
                                },
                                {
                                    "type": "callout",
                                    "categoryIndex": 3,
                                    "value": 128.0,
                                    "text": "Launch",
                                    "color": "#10b981"
                                }
                            ]
                        }
                    }
                }
            },
            {
                "type": "page",
                "id": "dark-bars-marks",
                "theme": "dark",
                "root": {
                    "type": "box",
                    "fill": { "type": "solid", "color": "bg" },
                    "padding": { "top": 12.0, "right": 12.0, "bottom": 12.0, "left": 12.0 },
                    "child": {
                        "type": "chart",
                        "label": "marked-bars",
                        "spec": {
                            "type": "timelineBars",
                            "categories": ["Q1", "Q2", "Q3", "Q4E"],
                            "values": [40.0, 55.0, 62.0, 78.0],
                            "forecastStart": 3,
                            "axisLabel": "EBITDA ($M)",
                            "valueFmt": "${:.0f}M",
                            "legendLoc": "upperLeft",
                            "marks": [
                                {
                                    "type": "referenceLine",
                                    "value": 100.0,
                                    "label": "Plan $100M"
                                },
                                {
                                    "type": "callout",
                                    "categoryIndex": 1,
                                    "value": 55.0,
                                    "text": "Inflection"
                                }
                            ]
                        }
                    }
                }
            },
            {
                "type": "page",
                "id": "dark-cjk-lines",
                "theme": "dark",
                "root": {
                    "type": "box",
                    "fill": { "type": "solid", "color": "bg" },
                    "padding": { "top": 12.0, "right": 12.0, "bottom": 12.0, "left": 12.0 },
                    "child": {
                        "type": "chart",
                        "label": "cjk-lines",
                        "spec": {
                            "type": "multiScenarioLines",
                            "categories": ["中文", "测试"],
                            "series": [
                                {
                                    "name": "中文",
                                    "values": [40.0, 80.0]
                                }
                            ],
                            "valueFmt": "{:.0f}",
                            "marks": [
                                {
                                    "type": "referenceLine",
                                    "value": 100.0,
                                    "label": "测试"
                                },
                                {
                                    "type": "callout",
                                    "categoryIndex": 0,
                                    "value": 40.0,
                                    "text": "中文"
                                }
                            ]
                        }
                    }
                }
            }
        ]
    });

    let raw_clean = serde_json::to_string(&clean_spec).unwrap();
    let compiled_a = compile(&raw_clean, &fonts, &images).unwrap();
    let compiled_b = compile(&raw_clean, &fonts, &images).unwrap();
    assert!(
        compiled_a.diagnostics().is_empty(),
        "expected 0 diagnostics on valid S21 multi-page doc, got {:?}",
        compiled_a.diagnostics()
    );

    // Markdown audit reports `multiScenarioLines | plotBox: ...` and `timelineBars | plotBox: ...`.
    let md = compiled_a
        .to_markdown(MarkdownView::Layout, &MarkdownOptions::default())
        .unwrap();
    assert!(
        md.contains("multiScenarioLines | plotBox:"),
        "expected `multiScenarioLines | plotBox:` in layout markdown:\n{md}"
    );
    assert!(
        md.contains("timelineBars | plotBox:"),
        "expected `timelineBars | plotBox:` in layout markdown:\n{md}"
    );

    // Deterministic bit-for-bit identical valid PDF output with extracted label text.
    let pdf_a = compiled_a.emit_pdf().unwrap();
    let pdf_b = compiled_b.emit_pdf().unwrap();
    assert_eq!(pdf_a, pdf_b, "S21 PDF output must be bit-for-bit identical");
    assert!(pdf_a.starts_with(b"%PDF-1.7"));

    let parsed = ParsedPdf::parse(&pdf_a);
    let pages = parsed.page_ids();
    assert_eq!(pages.len(), 3);

    let p0_text = parsed.extract_page_text(pages[0]);
    for expected in [
        "FY22",
        "FY26E",
        "Historical",
        "Bull $152.0M",
        "Base $150.5M",
        "Bear $88.0M",
        "Target $165M",
        "Launch",
        "Revenue ($M)",
    ] {
        assert!(
            p0_text.contains(expected),
            "expected `{expected}` in page 1 text: {p0_text:?}"
        );
    }

    let p1_text = parsed.extract_page_text(pages[1]);
    for expected in [
        "Q1",
        "Q4E",
        "$78M",
        "Plan $100M",
        "Inflection",
        "EBITDA ($M)",
    ] {
        assert!(
            p1_text.contains(expected),
            "expected `{expected}` in page 2 text: {p1_text:?}"
        );
    }

    let p2_text = parsed.extract_page_text(pages[2]);
    for expected in ["中文", "测试", "80", "100"] {
        assert!(
            p2_text.contains(expected),
            "expected `{expected}` in page 3 CJK text: {p2_text:?}"
        );
    }

    // Debug PDF emits deterministically on clean doc.
    let dbg_clean_a = compiled_a
        .emit_debug_pdf(&DebugPdfOptions::default())
        .unwrap();
    let dbg_clean_b = compiled_b
        .emit_debug_pdf(&DebugPdfOptions::default())
        .unwrap();
    assert_eq!(dbg_clean_a, dbg_clean_b);

    // 2. Failing doc: Page 1 has `CHART_LABEL_COLLISION` (overcrowded endpoint labels on short chart),
    //    Page 2 has `MISSING_GLYPH` inside mark/series labels under Latin-only fonts.
    //    `emit_pdf()` blocks with `EmitBlocked`, while `emit_debug_pdf()` renders cleanly.
    let latin_only = default_latin_fonts();
    let failing_spec = json!({
        "metadata": { "title": "S21 Failing Diagnostics" },
        "defaultPageSize": { "width": 380.0, "height": 220.0 },
        "themes": s20_chart_themes(false),
        "defaultTheme": "light",
        "pages": [
            {
                "type": "page",
                "id": "line-collision",
                "root": {
                    "type": "box",
                    "width": 340.0,
                    "height": 92.0,
                    "child": {
                        "type": "chart",
                        "label": "crowded-lines",
                        "spec": {
                            "type": "multiScenarioLines",
                            "categories": ["Q1", "Q2"],
                            "series": [
                                { "name": "S1", "values": [50.0, 50.1] },
                                { "name": "S2", "values": [50.0, 50.2] },
                                { "name": "S3", "values": [50.0, 50.3] },
                                { "name": "S4", "values": [50.0, 50.4] },
                                { "name": "S5", "values": [50.0, 50.5] },
                                { "name": "S6", "values": [50.0, 50.6] },
                                { "name": "S7", "values": [50.0, 50.7] },
                                { "name": "S8", "values": [50.0, 50.8] },
                                { "name": "S9", "values": [50.0, 50.9] }
                            ]
                        }
                    }
                }
            },
            {
                "type": "page",
                "id": "mark-missing-glyph",
                "root": {
                    "type": "chart",
                    "label": "missing-glyph-chart",
                    "spec": {
                        "type": "multiScenarioLines",
                        "categories": ["Q1", "Q2"],
                        "series": [
                            { "name": "乐观", "values": [10.0, 20.0] }
                        ],
                        "marks": [
                            { "type": "referenceLine", "value": 25.0, "label": "目标" },
                            { "type": "callout", "categoryIndex": 0, "value": 10.0, "text": "峰值" }
                        ]
                    }
                }
            }
        ]
    });

    let compiled_fail = compile(
        &serde_json::to_string(&failing_spec).unwrap(),
        &latin_only,
        &images,
    )
    .unwrap();
    let diags = compiled_fail.diagnostics();
    assert!(
        diags
            .iter()
            .any(|d| d.code == DiagnosticCode::ChartLabelCollision
                && d.page == std::num::NonZeroU32::new(1)),
        "expected CHART_LABEL_COLLISION on page 1, got {diags:?}"
    );
    assert!(
        diags
            .iter()
            .any(|d| d.code == DiagnosticCode::MissingGlyph
                && d.page == std::num::NonZeroU32::new(2)),
        "expected lifted MISSING_GLYPH on page 2 from series/mark labels, got {diags:?}"
    );
    assert!(matches!(
        compiled_fail.emit_pdf(),
        Err(F10Error::EmitBlocked { error_count }) if error_count.get() >= 2
    ));

    let dbg_fail_a = compiled_fail
        .emit_debug_pdf(&DebugPdfOptions::default())
        .unwrap();
    let dbg_fail_b = compiled_fail
        .emit_debug_pdf(&DebugPdfOptions::default())
        .unwrap();
    assert_eq!(dbg_fail_a, dbg_fail_b);
    let parsed_dbg = ParsedPdf::parse(&dbg_fail_a);
    let dbg_pages = parsed_dbg.page_ids();
    assert_eq!(dbg_pages.len(), 2);
    assert!(
        parsed_dbg
            .extract_page_text(dbg_pages[0])
            .contains("CHART_LABEL_COLLISION")
    );
    assert!(
        parsed_dbg
            .extract_page_text_allowing_notdef(dbg_pages[1])
            .contains("MISSING_GLYPH")
    );
}

#[test]
fn stacked_timeline_bars_scenario_8_light_dark_cjk_markdown_deterministic_pdf_and_debug() {
    use crate::{MarkdownOptions, MarkdownView};

    let mut fonts = default_latin_fonts();
    fonts.register(build_synthetic_cjk_font()).unwrap();
    let images = ImageAssets::new();

    let spec = json!({
        "metadata": { "title": "Stacked Timeline Bars E2E" },
        "defaultPageSize": { "width": 500.0, "height": 300.0 },
        "themes": s20_chart_themes(true),
        "defaultTheme": "light",
        "pages": [
            {
                "type": "page",
                "id": "light-stacked",
                "root": {
                    "type": "box",
                    "padding": { "top": 12.0, "right": 12.0, "bottom": 12.0, "left": 12.0 },
                    "child": {
                        "type": "chart",
                        "label": "light-mix",
                        "spec": {
                            "type": "stackedTimelineBars",
                            "categories": ["FY22", "FY23", "FY24E", "FY25E"],
                            "series": [
                                { "name": "Core", "values": [40.0, 50.0, 60.0, 75.0], "color": "accent" },
                                { "name": "Cloud", "values": [20.0, 30.0, 45.0, 60.0] },
                                { "name": "Rebates", "values": [-5.0, -8.0, 0.0, -10.0] }
                            ],
                            "forecastStart": 2,
                            "axisLabel": "Revenue ($M)",
                            "valueFmt": "${:.0f}M",
                            "marks": [
                                { "type": "referenceLine", "value": 120.0, "label": "Target", "lineStyle": "dashed" },
                                { "type": "callout", "categoryIndex": 3, "value": 135.0, "text": "Peak" }
                            ]
                        }
                    }
                }
            },
            {
                "type": "page",
                "id": "dark-stacked",
                "theme": "dark",
                "root": {
                    "type": "box",
                    "fill": { "type": "solid", "color": "bg" },
                    "padding": { "top": 12.0, "right": 12.0, "bottom": 12.0, "left": 12.0 },
                    "child": {
                        "type": "chart",
                        "label": "dark-cjk-mix",
                        "spec": {
                            "type": "stackedTimelineBars",
                            "categories": ["中文", "测试"],
                            "series": [
                                { "name": "中文", "values": [35.0, 55.0] },
                                { "name": "测试", "values": [15.0, -10.0] }
                            ],
                            "valueFmt": "{:.0f}"
                        }
                    }
                }
            }
        ]
    });

    let raw = serde_json::to_string(&spec).unwrap();
    let compiled_a = compile(&raw, &fonts, &images).unwrap();
    let compiled_b = compile(&raw, &fonts, &images).unwrap();
    assert!(
        compiled_a.diagnostics().is_empty(),
        "unexpected diagnostics: {:?}",
        compiled_a.diagnostics()
    );

    let md = compiled_a
        .to_markdown(MarkdownView::Layout, &MarkdownOptions::default())
        .unwrap();
    assert_eq!(md.matches("| stackedTimelineBars | plotBox:").count(), 2);

    let pdf_a = compiled_a.emit_pdf().unwrap();
    let pdf_b = compiled_b.emit_pdf().unwrap();
    assert_eq!(pdf_a, pdf_b, "repeated emit_pdf() must be byte-identical");
    assert!(pdf_a.starts_with(b"%PDF-1.7"));

    let parsed = ParsedPdf::parse(&pdf_a);
    let pages = parsed.page_ids();
    assert_eq!(pages.len(), 2);
    let p0_text = parsed.extract_page_text(pages[0]);
    for expected in [
        "Core", "Cloud", "Rebates", "$55M", "$72M", "$105M", "$125M", "Target", "Peak",
    ] {
        assert!(
            p0_text.contains(expected),
            "missing `{expected}` in page 1: {p0_text:?}"
        );
    }
    let p1_text = parsed.extract_page_text(pages[1]);
    for expected in ["中文", "测试", "50", "45"] {
        assert!(
            p1_text.contains(expected),
            "missing `{expected}` in page 2: {p1_text:?}"
        );
    }

    let dbg_a = compiled_a
        .emit_debug_pdf(&DebugPdfOptions::default())
        .unwrap();
    let dbg_b = compiled_b
        .emit_debug_pdf(&DebugPdfOptions::default())
        .unwrap();
    assert_eq!(dbg_a, dbg_b);
    assert!(dbg_a.starts_with(b"%PDF-1.7"));
}

#[test]
fn grouped_bars_scenario_9_light_dark_cjk_markdown_deterministic_pdf_and_debug() {
    use crate::{MarkdownOptions, MarkdownView};

    let mut fonts = default_latin_fonts();
    fonts.register(build_synthetic_cjk_font()).unwrap();
    let images = ImageAssets::new();

    let spec = json!({
        "metadata": { "title": "Grouped Bars E2E" },
        "defaultPageSize": { "width": 520.0, "height": 300.0 },
        "themes": s20_chart_themes(true),
        "defaultTheme": "light",
        "pages": [
            {
                "type": "page",
                "id": "light-grouped",
                "root": {
                    "type": "box",
                    "padding": { "top": 12.0, "right": 12.0, "bottom": 12.0, "left": 12.0 },
                    "child": {
                        "type": "chart",
                        "label": "light-cluster",
                        "spec": {
                            "type": "groupedBars",
                            "categories": ["North", "South", "EMEA"],
                            "series": [
                                { "name": "FY23", "values": [40.0, 50.0, 62.0], "color": "accent" },
                                { "name": "FY24", "values": [48.0, -12.0, 78.0] }
                            ],
                            "axisLabel": "Revenue ($M)",
                            "valueFmt": "${:.0f}M",
                            "marks": [
                                { "type": "referenceLine", "value": 70.0, "label": "Target", "lineStyle": "dashed" },
                                { "type": "callout", "categoryIndex": 2, "value": 78.0, "text": "Leader" }
                            ]
                        }
                    }
                }
            },
            {
                "type": "page",
                "id": "dark-grouped",
                "theme": "dark",
                "root": {
                    "type": "box",
                    "fill": { "type": "solid", "color": "bg" },
                    "padding": { "top": 12.0, "right": 12.0, "bottom": 12.0, "left": 12.0 },
                    "child": {
                        "type": "chart",
                        "label": "dark-cjk",
                        "spec": {
                            "type": "groupedBars",
                            "categories": ["中文", "测试"],
                            "series": [
                                { "name": "中文", "values": [35.0, 55.0] },
                                { "name": "测试", "values": [15.0, -10.0] }
                            ],
                            "valueFmt": "{:.0f}"
                        }
                    }
                }
            }
        ]
    });

    let raw = serde_json::to_string(&spec).unwrap();
    let compiled_a = compile(&raw, &fonts, &images).unwrap();
    let compiled_b = compile(&raw, &fonts, &images).unwrap();
    assert!(
        compiled_a.diagnostics().is_empty(),
        "unexpected diagnostics: {:?}",
        compiled_a.diagnostics()
    );

    let md = compiled_a
        .to_markdown(MarkdownView::Layout, &MarkdownOptions::default())
        .unwrap();
    assert_eq!(md.matches("| groupedBars | plotBox:").count(), 2);

    let pdf_a = compiled_a.emit_pdf().unwrap();
    let pdf_b = compiled_b.emit_pdf().unwrap();
    assert_eq!(pdf_a, pdf_b, "repeated emit_pdf() must be byte-identical");
    assert!(pdf_a.starts_with(b"%PDF-1.7"));

    let parsed = ParsedPdf::parse(&pdf_a);
    let pages = parsed.page_ids();
    assert_eq!(pages.len(), 2);
    let p0_text = parsed.extract_page_text(pages[0]);
    for expected in [
        "FY23", "FY24", "$40M", "$48M", "$50M", "-$12M", "$62M", "$78M", "Target", "Leader",
    ] {
        assert!(
            p0_text.contains(expected),
            "missing `{expected}` in page 1: {p0_text:?}"
        );
    }
    let p1_text = parsed.extract_page_text(pages[1]);
    for expected in ["中文", "测试", "35", "15", "55", "-10"] {
        assert!(
            p1_text.contains(expected),
            "missing `{expected}` in page 2: {p1_text:?}"
        );
    }

    let dbg_a = compiled_a
        .emit_debug_pdf(&DebugPdfOptions::default())
        .unwrap();
    let dbg_b = compiled_b
        .emit_debug_pdf(&DebugPdfOptions::default())
        .unwrap();
    assert_eq!(dbg_a, dbg_b);
    assert!(dbg_a.starts_with(b"%PDF-1.7"));
}

#[test]
fn c02_scenario_8_variance_bridge_scoped_theme_markdown_deterministic_pdf_and_dotted_connectors() {
    use crate::{MarkdownOptions, MarkdownView};

    let fonts = default_latin_fonts();
    let images = ImageAssets::new();

    let spec = json!({
        "metadata": { "title": "Variance Bridge E2E" },
        "defaultPageSize": { "width": 520.0, "height": 300.0 },
        "themes": s20_chart_themes(false),
        "defaultTheme": "light",
        "pages": [
            {
                "type": "page",
                "id": "light-bridge",
                "root": {
                    "type": "box",
                    "padding": { "top": 12.0, "right": 12.0, "bottom": 12.0, "left": 12.0 },
                    "child": {
                        "type": "chart",
                        "label": "vb-light",
                        "spec": {
                            "type": "varianceBridge",
                            "steps": [
                                { "label": "FY25", "kind": "total", "value": 100.0 },
                                { "label": "Vol", "kind": "delta", "value": 30.0 },
                                { "label": "Mix", "kind": "delta", "value": -12.0 },
                                { "label": "FY26", "kind": "total", "value": 118.0 }
                            ],
                            "axisLabel": "EBITDA ($M)",
                            "valueFmt": "${:,.0f}M",
                            "legendLoc": "top",
                            "totalLabel": "Totals",
                            "positiveLabel": "Gains",
                            "negativeLabel": "Drags",
                            "marks": [
                                { "type": "referenceLine", "value": 110.0, "label": "Plan", "lineStyle": "dashed" }
                            ]
                        }
                    }
                }
            },
            {
                "type": "page",
                "id": "scoped-dark-bridge",
                "root": {
                    "type": "box",
                    "theme": "dark",
                    "fill": { "type": "solid", "color": "bg" },
                    "padding": { "top": 12.0, "right": 12.0, "bottom": 12.0, "left": 12.0 },
                    "child": {
                        "type": "chart",
                        "label": "vb-dark-scoped",
                        "spec": {
                            "type": "varianceBridge",
                            "steps": [
                                { "label": "Base", "kind": "total", "value": 80.0 },
                                { "label": "FX", "kind": "delta", "value": -15.0 },
                                { "label": "Price", "kind": "delta", "value": 25.0 },
                                { "label": "End", "kind": "total", "value": 90.0 }
                            ],
                            "totalColor": "accent",
                            "valueFmt": "${:,.0f}M"
                        }
                    }
                }
            }
        ]
    });

    let raw = serde_json::to_string(&spec).unwrap();
    let compiled_a = compile(&raw, &fonts, &images).unwrap();
    let compiled_b = compile(&raw, &fonts, &images).unwrap();
    assert!(
        compiled_a.diagnostics().is_empty(),
        "unexpected diagnostics: {:?}",
        compiled_a.diagnostics()
    );

    let md = compiled_a
        .to_markdown(MarkdownView::Layout, &MarkdownOptions::default())
        .unwrap();
    assert_eq!(md.matches("| varianceBridge | plotBox: ").count(), 2);

    let pdf_a = compiled_a.emit_pdf().unwrap();
    let pdf_b = compiled_b.emit_pdf().unwrap();
    assert_eq!(pdf_a, pdf_b, "repeated emit_pdf() must be byte-identical");
    assert!(pdf_a.starts_with(b"%PDF-1.7"));

    let parsed = ParsedPdf::parse(&pdf_a);
    let pages = parsed.page_ids();
    assert_eq!(pages.len(), 2);

    let p0_text = parsed.extract_page_text(pages[0]);
    for expected in [
        "FY25", "Vol", "Mix", "FY26", "$100M", "+$30M", "-$12M", "$118M", "Totals", "Gains",
        "Drags", "Plan",
    ] {
        assert!(
            p0_text.contains(expected),
            "missing `{expected}` in page 1: {p0_text:?}"
        );
    }

    // Exactly 3 horizontal dotted 0.5pt connector strokes (`[w 2w] = [0.5, 1.0]`, phase `0.0`) appear on each emitted page.
    let count_dotted_connectors = |page_id| -> usize {
        extract_page_stroked_segments(&parsed, page_id)
            .into_iter()
            .filter(|s| {
                (s.y1 - s.y2).abs() < 0.001
                    && (s.x2 - s.x1).abs() > 1.0
                    && (s.line_width - 0.75).abs() < 0.001
                    && s.dash.as_ref().is_some_and(|(arr, phase)| {
                        arr.len() == 2
                            && (arr[0] - 0.75).abs() < 0.001
                            && (arr[1] - 1.5).abs() < 0.001
                            && phase.abs() < 0.001
                    })
            })
            .count()
    };
    assert_eq!(
        count_dotted_connectors(pages[0]),
        3,
        "expected 3 horizontal dotted 0.75pt connector strokes on page 1"
    );
    assert_eq!(
        count_dotted_connectors(pages[1]),
        3,
        "expected 3 horizontal dotted 0.75pt connector strokes on page 2"
    );
    let p1_text = parsed.extract_page_text(pages[1]);
    for expected in [
        "Base", "FX", "Price", "End", "$80M", "-$15M", "+$25M", "$90M",
    ] {
        assert!(
            p1_text.contains(expected),
            "missing `{expected}` in page 2: {p1_text:?}"
        );
    }
}

#[test]
fn c03_scenario_9_horizontal_bars_pdf_debug_cjk_and_determinism() {
    use crate::{MarkdownOptions, MarkdownView};

    let mut fonts = default_latin_fonts();
    fonts.register(build_synthetic_cjk_font()).unwrap();
    let images = ImageAssets::new();

    let spec = json!({
        "metadata": { "title": "C03 Horizontal Bars" },
        "defaultPageSize": { "width": 520.0, "height": 300.0 },
        "themes": s20_chart_themes(true),
        "defaultTheme": "light",
        "pages": [
            {
                "type": "page",
                "id": "light-hb",
                "root": {
                    "type": "box",
                    "padding": { "top": 12.0, "right": 12.0, "bottom": 12.0, "left": 12.0 },
                    "child": {
                        "type": "chart",
                        "label": "hb-light",
                        "spec": {
                            "type": "horizontalBars",
                            "categories": ["Alpha", "Beta", "Gamma"],
                            "values": [-20.0, 85.0, 45.0],
                            "highlightIndex": 1,
                            "barLabel": "Peers",
                            "highlightLabel": "Focus",
                            "axisLabel": "Growth ($M)",
                            "valueFmt": "${:,.0f}M",
                            "marks": [
                                { "type": "referenceLine", "value": 50.0, "label": "Target", "lineStyle": "dashed" },
                                { "type": "callout", "categoryIndex": 2, "value": 45.0, "text": "Note" }
                            ]
                        }
                    }
                }
            },
            {
                "type": "page",
                "id": "dark-cjk-ghb",
                "theme": "dark",
                "root": {
                    "type": "box",
                    "fill": { "type": "solid", "color": "bg" },
                    "padding": { "top": 12.0, "right": 12.0, "bottom": 12.0, "left": 12.0 },
                    "child": {
                        "type": "chart",
                        "label": "ghb-dark-cjk",
                        "spec": {
                            "type": "groupedHorizontalBars",
                            "categories": ["中文", "测试"],
                            "series": [
                                { "name": "FY25", "values": [30.0, 55.0] },
                                { "name": "FY26", "values": [48.0, 92.0] }
                            ],
                            "valueFmt": "{:.0f}",
                            "xLim": { "min": 0.0, "max": 80.0 }
                        }
                    }
                }
            }
        ]
    });

    let raw = serde_json::to_string(&spec).unwrap();
    let compiled_a = compile(&raw, &fonts, &images).unwrap();
    let compiled_b = compile(&raw, &fonts, &images).unwrap();
    assert!(
        compiled_a.diagnostics().is_empty(),
        "unexpected diagnostics: {:?}",
        compiled_a.diagnostics()
    );

    let md = compiled_a
        .to_markdown(MarkdownView::Layout, &MarkdownOptions::default())
        .unwrap();
    assert!(md.contains("| horizontalBars | plotBox: "));
    assert!(md.contains("| groupedHorizontalBars | plotBox: ") && md.contains("| clipped"));

    let pdf_a = compiled_a.emit_pdf().unwrap();
    let pdf_b = compiled_b.emit_pdf().unwrap();
    assert_eq!(pdf_a, pdf_b, "emit_pdf() must be bit-for-bit identical");
    assert!(pdf_a.starts_with(b"%PDF-1.7"));

    let debug_a = compiled_a
        .emit_debug_pdf(&DebugPdfOptions::default())
        .unwrap();
    let debug_b = compiled_b
        .emit_debug_pdf(&DebugPdfOptions::default())
        .unwrap();
    assert_eq!(
        debug_a, debug_b,
        "emit_debug_pdf() must be bit-for-bit identical"
    );
    assert!(debug_a.starts_with(b"%PDF-1.7"));

    let parsed = ParsedPdf::parse(&pdf_a);
    let pages = parsed.page_ids();
    assert_eq!(pages.len(), 2);
    let p0_text = parsed.extract_page_text(pages[0]);
    for expected in [
        "Alpha", "Beta", "Gamma", "-$20M", "$85M", "$45M", "Focus", "Peers", "Target", "Note",
    ] {
        assert!(
            p0_text.contains(expected),
            "missing `{expected}` on page 1: {p0_text:?}"
        );
    }
    let p1_text = parsed.extract_page_text(pages[1]);
    for expected in ["中文", "测试", "FY25", "FY26", "92"] {
        assert!(
            p1_text.contains(expected),
            "missing `{expected}` on page 2: {p1_text:?}"
        );
    }

    // Debug PDF includes teal (#0D9488) dashed plotBox overlay rect on BOTH pasteboard pages
    // (page 2 has no dashed chart mark, preventing false positives from referenceLine strokes).
    let parsed_dbg = ParsedPdf::parse(&debug_a);
    let dbg_pages = parsed_dbg.page_ids();
    assert_eq!(dbg_pages.len(), 2);
    let (tr, tg, tb) = (13.0_f32 / 255.0, 148.0_f32 / 255.0, 136.0_f32 / 255.0);
    for (idx, &page_id) in dbg_pages.iter().enumerate() {
        let tokens = tokenize_content_stream(parsed_dbg.page_content_stream(page_id).as_bytes());
        let mut teal_active = false;
        let mut dashed_active = false;
        let mut pt_count = 0_usize;
        let mut found_teal_dashed_rect = false;
        let mut operands: Vec<StreamToken> = Vec::new();
        for tok in tokens {
            match tok {
                StreamToken::Op(op) => {
                    match op.as_str() {
                        "RG" if operands.len() >= 3 => {
                            let b = operands.len() - 3;
                            if let (
                                StreamToken::Number(r),
                                StreamToken::Number(g),
                                StreamToken::Number(bl),
                            ) = (&operands[b], &operands[b + 1], &operands[b + 2])
                            {
                                teal_active = (*r - tr).abs() < 0.005
                                    && (*g - tg).abs() < 0.005
                                    && (*bl - tb).abs() < 0.005;
                            }
                        }
                        "d" if operands.len() >= 2 => {
                            let has_open_close = operands
                                .iter()
                                .any(|t| matches!(t, StreamToken::ArrayStart));
                            let num_count = operands
                                .iter()
                                .filter(|t| matches!(t, StreamToken::Number(_)))
                                .count();
                            dashed_active = has_open_close && num_count >= 2;
                        }
                        "m" | "l" => pt_count += 1,
                        "S" | "s" => {
                            if teal_active && dashed_active && pt_count >= 4 {
                                found_teal_dashed_rect = true;
                            }
                            pt_count = 0;
                        }
                        "f" | "f*" | "n" | "B" | "B*" | "q" => pt_count = 0,
                        "Q" => {
                            teal_active = false;
                            dashed_active = false;
                            pt_count = 0;
                        }
                        _ => {}
                    }
                    operands.clear();
                }
                other => operands.push(other),
            }
        }
        assert!(
            found_teal_dashed_rect,
            "expected teal (#0D9488) dashed plotBox overlay rect on debug PDF page {}",
            idx + 1
        );
    }
}

#[test]
fn c04_scenario_8_football_field_pdf_debug_cjk_and_determinism() {
    use crate::{MarkdownOptions, MarkdownView};

    let mut fonts = default_latin_fonts();
    fonts.register(build_synthetic_cjk_font()).unwrap();
    let images = ImageAssets::new();

    let spec = json!({
        "metadata": { "title": "C04 Football Field" },
        "defaultPageSize": { "width": 520.0, "height": 300.0 },
        "themes": s20_chart_themes(true),
        "defaultTheme": "light",
        "pages": [
            {
                "type": "page",
                "id": "light-ff",
                "root": {
                    "type": "box",
                    "padding": { "top": 20.0, "right": 16.0, "bottom": 12.0, "left": 24.0 },
                    "child": {
                        "type": "chart",
                        "label": "ff-light",
                        "spec": {
                            "type": "footballField",
                            "ranges": [
                                { "label": "DCF", "low": 110.0, "high": 165.0, "midpoint": 138.0, "color": "#00356b" },
                                { "label": "Comps", "low": 100.0, "high": 145.0, "midpoint": 122.0, "color": "#9dc3e6" },
                                { "label": "Spot", "low": 128.0, "high": 128.0 }
                            ],
                            "rangeLabel": "Valuation Range",
                            "midpointLabel": "Midpoint",
                            "axisLabel": "Share Price ($)",
                            "valueFmt": "${:.0f}",
                            "marks": [
                                { "type": "referenceLine", "value": 108.0, "label": "Current" }
                            ]
                        }
                    }
                }
            },
            {
                "type": "page",
                "id": "dark-cjk-ff",
                "theme": "dark",
                "root": {
                    "type": "box",
                    "fill": { "type": "solid", "color": "bg" },
                    "padding": { "top": 12.0, "right": 12.0, "bottom": 12.0, "left": 12.0 },
                    "child": {
                        "type": "chart",
                        "label": "ff-dark-cjk",
                        "spec": {
                            "type": "footballField",
                            "ranges": [
                                { "label": "中文", "low": 80.0, "high": 160.0, "midpoint": 120.0, "color": "#6ba8e5" },
                                { "label": "测试", "low": 95.0, "high": 190.0, "color": "#404040" }
                            ],
                            "rangeLabel": "中文",
                            "midpointLabel": "测试",
                            "valueFmt": "{:.0f}",
                            "xLim": { "min": 90.0, "max": 170.0 }
                        }
                    }
                }
            }
        ]
    });

    let raw = serde_json::to_string(&spec).unwrap();
    let compiled_a = compile(&raw, &fonts, &images).unwrap();
    let compiled_b = compile(&raw, &fonts, &images).unwrap();
    assert!(
        compiled_a.diagnostics().is_empty(),
        "unexpected diagnostics: {:?}",
        compiled_a.diagnostics()
    );

    let md = compiled_a
        .to_markdown(MarkdownView::Layout, &MarkdownOptions::default())
        .unwrap();
    assert!(md.contains("| footballField | plotBox: "));
    assert!(md.contains("| clipped"));

    let pdf_a = compiled_a.emit_pdf().unwrap();
    let pdf_b = compiled_b.emit_pdf().unwrap();
    assert_eq!(pdf_a, pdf_b, "emit_pdf() must be byte-identical");
    assert!(pdf_a.starts_with(b"%PDF-1.7"));

    let parsed = ParsedPdf::parse(&pdf_a);
    let pages = parsed.page_ids();
    assert_eq!(pages.len(), 2);
    let p0_text = parsed.extract_page_text(pages[0]);
    for expected in [
        "DCF",
        "Comps",
        "Spot",
        "$110",
        "$165",
        "$128",
        "Valuation Range",
        "Midpoint",
        "Current",
    ] {
        assert!(
            p0_text.contains(expected),
            "missing `{expected}` on page 1: {p0_text:?}"
        );
    }
    let p1_text = parsed.extract_page_text(pages[1]);
    for expected in ["中文", "测试", "80", "190"] {
        assert!(
            p1_text.contains(expected),
            "missing `{expected}` on page 2: {p1_text:?}"
        );
    }

    // Verify debug PDF determinism and exact translated teal (#0D9488) dashed plotBox overlay on page 1.
    let validated = ingest_json(&raw).unwrap();
    let bound = bind_document(&validated, &fonts, &images).unwrap();
    let laid_out = layout_document(&bound, &fonts).unwrap();
    let chart_node = laid_out.layout.node(NodeId::new(1)).unwrap();
    let LaidOutNodeKind::Chart(ref chart_scene) = chart_node.kind else {
        panic!("expected LaidOutNodeKind::Chart at node 1");
    };
    let expected_px = chart_node.rect.x().get() + chart_scene.plot_box.x().get();
    let expected_py = chart_node.rect.y().get() + chart_scene.plot_box.y().get();
    let expected_pw = chart_scene.plot_box.width().get();
    let expected_ph = chart_scene.plot_box.height().get();
    assert!(expected_px > 24.0 && expected_py > 20.0);

    let dbg_a = compiled_a
        .emit_debug_pdf(&DebugPdfOptions::default())
        .unwrap();
    let dbg_b = compiled_b
        .emit_debug_pdf(&DebugPdfOptions::default())
        .unwrap();
    assert_eq!(dbg_a, dbg_b, "emit_debug_pdf() must be byte-identical");

    let parsed_dbg = ParsedPdf::parse(&dbg_a);
    let dbg_pages = parsed_dbg.page_ids();
    assert_eq!(dbg_pages.len(), 2);
    let (tr, tg, tb) = (13.0_f32 / 255.0, 148.0_f32 / 255.0, 136.0_f32 / 255.0);
    let tokens = tokenize_content_stream(parsed_dbg.page_content_stream(dbg_pages[0]).as_bytes());
    let mut teal_active = false;
    let mut path_pts: Vec<(f32, f32)> = Vec::new();
    let mut found_translated_plot_box = false;
    let mut operands: Vec<StreamToken> = Vec::new();
    for tok in tokens {
        match tok {
            StreamToken::Op(op) => {
                match op.as_str() {
                    "RG" if operands.len() >= 3 => {
                        let b = operands.len() - 3;
                        if let (
                            StreamToken::Number(r),
                            StreamToken::Number(g),
                            StreamToken::Number(bl),
                        ) = (&operands[b], &operands[b + 1], &operands[b + 2])
                        {
                            teal_active = (*r - tr).abs() < 0.005
                                && (*g - tg).abs() < 0.005
                                && (*bl - tb).abs() < 0.005;
                        }
                    }
                    "m" | "l" if operands.len() >= 2 => {
                        let b = operands.len() - 2;
                        if let (StreamToken::Number(x), StreamToken::Number(y)) =
                            (&operands[b], &operands[b + 1])
                        {
                            path_pts.push((*x, *y));
                        }
                    }
                    "S" | "s" => {
                        if teal_active && path_pts.len() >= 4 {
                            let min_x = path_pts.iter().map(|p| p.0).fold(f32::INFINITY, f32::min);
                            let min_y = path_pts.iter().map(|p| p.1).fold(f32::INFINITY, f32::min);
                            let max_x = path_pts
                                .iter()
                                .map(|p| p.0)
                                .fold(f32::NEG_INFINITY, f32::max);
                            let max_y = path_pts
                                .iter()
                                .map(|p| p.1)
                                .fold(f32::NEG_INFINITY, f32::max);
                            if (min_x - expected_px).abs() < 0.1
                                && (min_y - expected_py).abs() < 0.1
                                && ((max_x - min_x) - expected_pw).abs() < 0.1
                                && ((max_y - min_y) - expected_ph).abs() < 0.1
                            {
                                found_translated_plot_box = true;
                            }
                        }
                        path_pts.clear();
                    }
                    "f" | "f*" | "n" | "B" | "B*" | "q" => path_pts.clear(),
                    "Q" => {
                        teal_active = false;
                        path_pts.clear();
                    }
                    _ => {}
                }
                operands.clear();
            }
            other => operands.push(other),
        }
    }
    assert!(
        found_translated_plot_box,
        "expected teal (#0D9488) translated plotBox rect ({expected_px}, {expected_py}, {expected_pw}x{expected_ph})"
    );
}
