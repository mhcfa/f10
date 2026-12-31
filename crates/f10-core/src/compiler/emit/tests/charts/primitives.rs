use super::*;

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
    let bound = bind_document(validated, &fonts, &images).unwrap();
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
                    PathCommand::CubicTo {
                        ctrl1: p(195.0, 40.0),
                        ctrl2: p(195.0, 50.0),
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
                        numeric: None,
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
                numeric: None,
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
                numeric: None,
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
                numeric: None,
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
                numeric: None,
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

    // 4(d): Parse every filled/stroked path in the stream to verify Rect, Path (CubicTo),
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

    // Path (MoveTo, LineTo, CubicTo, Close; fill RGB 16,185,129):
    let path_fill = paths
        .iter()
        .find(|p| p.paint_op == "f" && matches_rgb(p.rgb, 16, 185, 129))
        .expect("expected ChartPrimitive::Path fill");
    assert!(
        path_fill.ops.iter().filter(|o| *o == "c").count() >= 2,
        "Path with two CubicTo segments must emit >= 2 curve segments, got {:?}",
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
                numeric: None,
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
                numeric: None,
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
                numeric: None,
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
                numeric: None,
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
                numeric: None,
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
                numeric: None,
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
                numeric: None,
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
                numeric: None,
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
                numeric: None,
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
                numeric: None,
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
            numeric: None,
        }),
    ];
    for (idx, prim) in overflow_cases.into_iter().enumerate() {
        let mut overflow_layout = out.layout.clone();
        overflow_layout.nodes_mut()[0].kind = LaidOutNodeKind::Chart(Box::new(ChartScene {
            viewport: vp,
            plot_box: Rect::new(pt(10.0), pt(10.0), pt_nn(100.0), pt_nn(100.0)).unwrap(),
            font_families: vec!["Instrument Sans".to_owned()],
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

fn strip_chart_tags(
    primitives: &[crate::charts::ChartPrimitive],
) -> Vec<crate::charts::ChartPrimitive> {
    use crate::charts::ChartPrimitive;
    let mut out = Vec::with_capacity(primitives.len());
    for prim in primitives {
        match prim {
            ChartPrimitive::Tagged { tag: _, children } => {
                out.extend(strip_chart_tags(children));
            }
            ChartPrimitive::ClipRect { rect, children } => {
                out.push(ChartPrimitive::ClipRect {
                    rect: *rect,
                    children: strip_chart_tags(children),
                });
            }
            ChartPrimitive::Rect { .. }
            | ChartPrimitive::Line { .. }
            | ChartPrimitive::Path { .. }
            | ChartPrimitive::Polygon { .. }
            | ChartPrimitive::Circle { .. }
            | ChartPrimitive::Text(_) => out.push(prim.clone()),
        }
    }
    out
}

#[test]
fn tagged_chart_primitives_are_byte_for_byte_invariant_for_pdf_debug_pdf_and_pptx() {
    use crate::charts::tag::{ChartChromeKind, ChartGeometryAnchor};
    use crate::charts::{ChartPart, ChartPrimitive, ChartTag, ChartTarget};
    use crate::compiler::emit::emit_debug_pdf;

    let fonts = default_latin_fonts();
    let images = ImageAssets::new();

    // Representative document spanning charts (with marks), table, list, diagram, and themes.
    let mut themes = s20_chart_themes(false);
    themes["light"]["tableStyles"]["basic"] = json!({
        "cellPadding": { "top": 3.0, "right": 5.0, "bottom": 3.0, "left": 5.0 },
        "textStyle": "body"
    });
    let chart_box = json!({
        "type": "box",
        "width": 600.0,
        "height": 180.0,
        "child": {
            "type": "chart",
            "spec": {
                "type": "timelineBars",
                "categories": ["FY22", "FY23", "FY24E"],
                "values": [100.0, 125.0, 145.0],
                "forecastStart": 2,
                "showValues": true,
                "marks": [
                    {
                        "type": "referenceLine",
                        "value": 115.0,
                        "label": "Target"
                    },
                    {
                        "type": "callout",
                        "categoryIndex": 2,
                        "value": 145.0,
                        "text": "+45%"
                    }
                ]
            }
        }
    });
    let table_node = json!({
        "type": "table",
        "tableStyle": "basic",
        "columns": [
            { "width": { "type": "pt", "value": 120.0 } },
            { "width": { "type": "pt", "value": 80.0 }, "align": "end" }
        ],
        "headers": [{
            "cells": [
                { "runs": [{ "type": "text", "text": "Metric" }] },
                { "runs": [{ "type": "text", "text": "FY24E" }] }
            ]
        }],
        "rows": [{
            "cells": [
                { "runs": [{ "type": "text", "text": "Revenue" }] },
                { "runs": [{ "type": "text", "text": "$145M" }] }
            ]
        }]
    });
    let list_node = json!({
        "type": "list",
        "textStyle": "body",
        "marker": { "type": "disc", "size": 3.0 },
        "indent": 10.0,
        "subIndent": 12.0,
        "items": [
            { "runs": [{ "type": "text", "text": "Point A" }] },
            { "runs": [{ "type": "text", "text": "Point B" }] }
        ]
    });
    let diagram_box = json!({
        "type": "box",
        "width": 160.0,
        "height": 60.0,
        "theme": "dark",
        "fill": { "type": "solid", "color": "ink" },
        "child": {
            "type": "diagram",
            "child": {
                "type": "row",
                "gap": 24.0,
                "children": [
                    { "node": { "type": "box", "anchor": "a", "width": 40.0, "height": 24.0, "fill": { "type": "solid", "color": "accent" } } },
                    { "node": { "type": "box", "anchor": "b", "width": 40.0, "height": 24.0, "fill": { "type": "solid", "color": "accent" } } }
                ]
            },
            "connectors": [{
                "type": "edge",
                "from": { "anchor": "a", "side": "right" },
                "to": { "anchor": "b", "side": "left" },
                "stroke": { "weight": 1.0, "color": "accent" },
                "endArrow": "triangle"
            }]
        }
    });
    let spec = json!({
        "defaultPageSize": { "width": 640.0, "height": 420.0 },
        "themes": themes,
        "defaultTheme": "light",
        "pages": [{
            "type": "page",
            "id": "p1",
            "root": {
                "type": "stack",
                "gap": 8.0,
                "children": [
                    { "node": chart_box },
                    {
                        "node": {
                            "type": "row",
                            "gap": 12.0,
                            "children": [
                                { "node": table_node },
                                { "node": list_node },
                                { "node": diagram_box }
                            ]
                        }
                    }
                ]
            }
        }]
    });

    let raw = serde_json::to_string(&spec).unwrap();
    let validated = ingest_json(&raw).unwrap();
    let bound = bind_document(validated, &fonts, &images).unwrap();
    let layout_out = layout_document(&bound, &fonts).unwrap();
    assert!(
        layout_out.diagnostics.is_empty(),
        "unexpected diagnostics: {:?}",
        layout_out.diagnostics
    );

    // Build two layouts: one with all tags stripped, one with every primitive wrapped in Tagged.
    let mut stripped_layout = layout_out.layout.clone();
    let mut wrapped_layout = layout_out.layout.clone();
    for node in stripped_layout.nodes_mut() {
        if let LaidOutNodeKind::Chart(scene) = &mut node.kind {
            scene.primitives = strip_chart_tags(&scene.primitives);
        }
    }
    for node in wrapped_layout.nodes_mut() {
        if let LaidOutNodeKind::Chart(scene) = &mut node.kind {
            let plain = strip_chart_tags(&scene.primitives);
            scene.primitives = plain
                .into_iter()
                .enumerate()
                .map(|(i, prim)| match prim {
                    ChartPrimitive::ClipRect { rect, children } => ChartPrimitive::ClipRect {
                        rect,
                        children: children
                            .into_iter()
                            .enumerate()
                            .map(|(j, child)| {
                                ChartPrimitive::tagged_one(
                                    ChartTag::target(
                                        ChartTarget::Bar { category_index: j },
                                        ChartPart::Shape,
                                        Some(ChartGeometryAnchor::BaselineY(
                                            Pt::new("test", 100.0).unwrap(),
                                        )),
                                    ),
                                    child,
                                )
                            })
                            .collect(),
                    },
                    other => ChartPrimitive::tagged_one(
                        if i % 2 == 0 {
                            ChartTag::Chrome(ChartChromeKind::Axis)
                        } else {
                            ChartTag::target(
                                ChartTarget::Mark { mark_index: 0 },
                                ChartPart::Label,
                                None,
                            )
                        },
                        other,
                    ),
                })
                .collect();
        }
    }

    let pdf_actual_1 = emit_pdf(&bound, &layout_out.layout, &fonts).unwrap();
    let pdf_actual_2 = emit_pdf(&bound, &layout_out.layout, &fonts).unwrap();
    let pdf_stripped = emit_pdf(&bound, &stripped_layout, &fonts).unwrap();
    let pdf_wrapped = emit_pdf(&bound, &wrapped_layout, &fonts).unwrap();
    assert_eq!(
        pdf_actual_1, pdf_actual_2,
        "PDF emission must be deterministic"
    );
    assert_eq!(
        pdf_actual_1, pdf_stripped,
        "Tagged PDF must match stripped PDF byte-for-byte"
    );
    assert_eq!(
        pdf_wrapped, pdf_stripped,
        "Wrapped Tagged PDF must match stripped PDF byte-for-byte"
    );

    let dbg_actual = emit_debug_pdf(
        &bound,
        &layout_out.layout,
        &layout_out.diagnostics,
        &fonts,
        &DebugPdfOptions::default(),
    )
    .unwrap();
    let dbg_stripped = emit_debug_pdf(
        &bound,
        &stripped_layout,
        &layout_out.diagnostics,
        &fonts,
        &DebugPdfOptions::default(),
    )
    .unwrap();
    let dbg_wrapped = emit_debug_pdf(
        &bound,
        &wrapped_layout,
        &layout_out.diagnostics,
        &fonts,
        &DebugPdfOptions::default(),
    )
    .unwrap();
    assert_eq!(dbg_actual, dbg_stripped);
    assert_eq!(dbg_wrapped, dbg_stripped);

    #[cfg(feature = "pptx")]
    {
        use crate::PptxOptions;
        use crate::compiler::emit::pptx::{emit_pptx, validate_pptx_options};

        let font_map = validate_pptx_options(&PptxOptions::default()).unwrap();
        let pptx_actual_1 = emit_pptx(&bound, &layout_out.layout, &fonts, &font_map).unwrap();
        let pptx_actual_2 = emit_pptx(&bound, &layout_out.layout, &fonts, &font_map).unwrap();
        let pptx_stripped = emit_pptx(&bound, &stripped_layout, &fonts, &font_map).unwrap();
        let pptx_wrapped = emit_pptx(&bound, &wrapped_layout, &fonts, &font_map).unwrap();
        assert_eq!(
            pptx_actual_1, pptx_actual_2,
            "PPTX emission must be deterministic"
        );
        assert_eq!(
            pptx_actual_1, pptx_stripped,
            "Tagged PPTX must match stripped PPTX byte-for-byte"
        );
        assert_eq!(
            pptx_wrapped, pptx_stripped,
            "Wrapped Tagged PPTX must match stripped PPTX byte-for-byte"
        );
    }
}
