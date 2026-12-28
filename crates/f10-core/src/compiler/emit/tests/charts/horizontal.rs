use super::*;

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
    let bound = bind_document(validated, &fonts, &images).unwrap();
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

#[test]
fn lollipop_scenario_5_horizontal_light_dark_pdf_debug_pptx_ellipse_png_determinism_and_bar_parity()
{
    #[cfg(feature = "raster")]
    use std::num::NonZeroU32;

    #[cfg(feature = "raster")]
    use crate::PageSelector;
    #[cfg(feature = "raster")]
    use crate::raster::RasterOptions;

    let fonts = default_latin_fonts();
    let images = ImageAssets::new();

    let spec = json!({
        "metadata": { "title": "Horizontal Lollipop E2E" },
        "defaultPageSize": { "width": 520.0, "height": 300.0 },
        "themes": s20_chart_themes(false),
        "defaultTheme": "light",
        "pages": [
            {
                "type": "page",
                "id": "light-hb-lolli",
                "root": {
                    "type": "box",
                    "padding": { "top": 12.0, "right": 12.0, "bottom": 12.0, "left": 12.0 },
                    "child": {
                        "type": "chart",
                        "label": "hb-lolli-light",
                        "spec": {
                            "type": "horizontalBars",
                            "style": "lollipop",
                            "colorMode": "bySign",
                            "categories": ["North", "Zero", "South"],
                            "values": [100.0, 0.0, -35.0],
                            "positiveLabel": "Gain",
                            "negativeLabel": "Loss",
                            "axisLabel": "Delta ($M)",
                            "valueFmt": "${:,.0f}M",
                            "marks": [
                                { "type": "referenceLine", "value": 50.0, "label": "Target", "lineStyle": "dashed" }
                            ]
                        }
                    }
                }
            },
            {
                "type": "page",
                "id": "dark-hb-lolli",
                "theme": "dark",
                "root": {
                    "type": "box",
                    "fill": { "type": "solid", "color": "bg" },
                    "padding": { "top": 12.0, "right": 12.0, "bottom": 12.0, "left": 12.0 },
                    "child": {
                        "type": "chart",
                        "label": "hb-lolli-dark",
                        "spec": {
                            "type": "horizontalBars",
                            "style": "lollipop",
                            "categories": ["Alpha", "Flat", "Beta"],
                            "values": [75.0, 0.0, 45.0],
                            "highlightIndex": 0,
                            "xAxisPosition": "top",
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
        "unexpected diagnostics on horizontal lollipop E2E: {:?}",
        compiled_a.diagnostics()
    );

    let pdf_a = compiled_a.emit_pdf().unwrap();
    let pdf_b = compiled_b.emit_pdf().unwrap();
    assert_eq!(
        pdf_a, pdf_b,
        "horizontal lollipop PDF must be byte-identical"
    );
    assert!(pdf_a.starts_with(b"%PDF-1.7"));

    let parsed = ParsedPdf::parse(&pdf_a);
    let pages = parsed.page_ids();
    assert_eq!(pages.len(), 2);
    let p0_text = parsed.extract_page_text(pages[0]);
    for expected in [
        "North", "Zero", "South", "$100M", "$0M", "-$35M", "Gain", "Loss", "Target",
    ] {
        assert!(
            p0_text.contains(expected),
            "missing `{expected}` on page 1: {p0_text:?}"
        );
    }
    let p1_text = parsed.extract_page_text(pages[1]);
    for expected in ["Alpha", "Flat", "Beta", "75", "0", "45"] {
        assert!(
            p1_text.contains(expected),
            "missing `{expected}` on page 2: {p1_text:?}"
        );
    }

    let dbg_a = compiled_a
        .emit_debug_pdf(&DebugPdfOptions::default())
        .unwrap();
    let dbg_b = compiled_b
        .emit_debug_pdf(&DebugPdfOptions::default())
        .unwrap();
    assert_eq!(
        dbg_a, dbg_b,
        "horizontal lollipop debug PDF must be byte-identical"
    );

    #[cfg(feature = "pptx")]
    {
        use crate::PptxOptions;
        use crate::pptx_inspector::ParsedPptx;

        let pptx_a = compiled_a.emit_pptx(&PptxOptions::default()).unwrap();
        let pptx_b = compiled_b.emit_pptx(&PptxOptions::default()).unwrap();
        assert_eq!(
            pptx_a, pptx_b,
            "horizontal lollipop PPTX must be byte-identical"
        );
        let parsed_pptx = ParsedPptx::parse_and_validate(&pptx_a)
            .expect("horizontal lollipop PPTX must pass full ZIP/OPC/XSD validation");

        let count_ellipses = |slide_no: usize| -> usize {
            parsed_pptx
                .slide_groups(slide_no)
                .unwrap()
                .into_iter()
                .flat_map(|g| g.descendants_named("p:sp"))
                .filter(|sp| {
                    sp.child("p:spPr")
                        .and_then(|sp_pr| sp_pr.child("a:prstGeom"))
                        .and_then(|pg| pg.attr("prst"))
                        == Some("ellipse")
                })
                .count()
        };
        // Slide 1: 3 data dots (including val == 0) + 2 legend circle swatches = 5 ellipses.
        // Slide 2: 3 data dots (including val == 0 on Flat) and no legend = 3 ellipses.
        assert_eq!(count_ellipses(1), 5);
        assert_eq!(count_ellipses(2), 3);
    }

    #[cfg(feature = "raster")]
    {
        let p1_sel = PageSelector::Number(NonZeroU32::new(1).unwrap());
        let p2_sel = PageSelector::Number(NonZeroU32::new(2).unwrap());
        let png1_a = compiled_a
            .emit_png(&p1_sel, &RasterOptions::default())
            .unwrap();
        let png1_b = compiled_b
            .emit_png(&p1_sel, &RasterOptions::default())
            .unwrap();
        assert_eq!(png1_a, png1_b);
        assert!(png1_a.starts_with(b"\x89PNG\r\n\x1a\n"));

        let png2_a = compiled_a
            .emit_png(&p2_sel, &RasterOptions::default())
            .unwrap();
        let png2_b = compiled_b
            .emit_png(&p2_sel, &RasterOptions::default())
            .unwrap();
        assert_eq!(png2_a, png2_b);
        assert!(png2_a.starts_with(b"\x89PNG\r\n\x1a\n"));
    }

    // Default `style` omitted vs explicit `"bar"` bit-for-bit identical.
    let bar_omitted = json!({
        "defaultPageSize": { "width": 460.0, "height": 260.0 },
        "themes": s20_chart_themes(false),
        "defaultTheme": "light",
        "pages": [{
            "type": "page",
            "id": "hb-bar-parity",
            "root": {
                "type": "box",
                "padding": { "top": 12.0, "right": 12.0, "bottom": 12.0, "left": 12.0 },
                "child": {
                    "type": "chart",
                    "spec": {
                        "type": "horizontalBars",
                        "categories": ["A", "B", "C"],
                        "values": [40.0, 0.0, 85.0]
                    }
                }
            }
        }]
    });
    let mut bar_explicit = bar_omitted.clone();
    bar_explicit["pages"][0]["root"]["child"]["spec"]["style"] = json!("bar");

    let c_omitted = compile(&bar_omitted.to_string(), &fonts, &images).unwrap();
    let c_explicit = compile(&bar_explicit.to_string(), &fonts, &images).unwrap();
    assert_eq!(
        c_omitted.emit_pdf().unwrap(),
        c_explicit.emit_pdf().unwrap()
    );
    #[cfg(feature = "pptx")]
    {
        use crate::PptxOptions;
        assert_eq!(
            c_omitted.emit_pptx(&PptxOptions::default()).unwrap(),
            c_explicit.emit_pptx(&PptxOptions::default()).unwrap()
        );
    }
    #[cfg(feature = "raster")]
    {
        let p1_sel = PageSelector::Number(NonZeroU32::new(1).unwrap());
        assert_eq!(
            c_omitted
                .emit_png(&p1_sel, &RasterOptions::default())
                .unwrap(),
            c_explicit
                .emit_png(&p1_sel, &RasterOptions::default())
                .unwrap()
        );
    }
}
