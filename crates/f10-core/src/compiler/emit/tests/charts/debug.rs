use super::*;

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
        Err(F10Error::EmitBlocked {
            target: crate::error::EmitTarget::Pdf,
            error_count,
        }) if error_count.get() == 3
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
