//! Pass 4 PDF, Debug X-ray PDF, and PPTX emission tests for `pie` and `donut` (Scenario 9).

use super::*;
use crate::{DebugPdfOptions, MarkdownOptions, MarkdownView};

#[test]
fn c10_scenario_9_polar_audit_pdf_debug_pptx_and_determinism() {
    let fonts = default_latin_fonts();
    let images = ImageAssets::new();

    let spec = json!({
        "metadata": { "title": "C10 Polar Charts" },
        "defaultPageSize": { "width": 520.0, "height": 300.0 },
        "themes": s20_chart_themes(false),
        "defaultTheme": "light",
        "pages": [
            {
                "type": "page",
                "id": "multi-pie-light",
                "root": {
                    "type": "box",
                    "padding": { "top": 12.0, "right": 12.0, "bottom": 12.0, "left": 12.0 },
                    "child": {
                        "type": "chart",
                        "label": "multi-pie",
                        "spec": {
                            "type": "pie",
                            "slices": [
                                { "label": "Equities", "value": 52.0 },
                                { "label": "Fixed Income", "value": 34.0 },
                                { "label": "Real Assets", "value": 6.0 },
                                { "label": "Private Credit", "value": 4.5 },
                                { "label": "Cash", "value": 3.5 }
                            ],
                            "sliceLabels": "percent",
                            "labelPlacement": "auto",
                            "legendLoc": "right"
                        }
                    }
                }
            },
            {
                "type": "page",
                "id": "multi-donut-dark",
                "theme": "dark",
                "root": {
                    "type": "box",
                    "fill": { "type": "solid", "color": "bg" },
                    "padding": { "top": 12.0, "right": 12.0, "bottom": 12.0, "left": 12.0 },
                    "child": {
                        "type": "chart",
                        "label": "multi-donut",
                        "spec": {
                            "type": "donut",
                            "slices": [
                                { "label": "Americas", "value": 55.0 },
                                { "label": "EMEA", "value": 30.0 },
                                { "label": "APAC", "value": 15.0 }
                            ],
                            "innerRadiusRatio": 0.58,
                            "centerValue": "$4.2B",
                            "centerLabel": "Total AUM",
                            "sliceLabels": "nameAndPercent",
                            "labelPlacement": "outside",
                            "legendLoc": "none"
                        }
                    }
                }
            },
            {
                "type": "page",
                "id": "single-pie",
                "root": {
                    "type": "box",
                    "padding": { "top": 12.0, "right": 12.0, "bottom": 12.0, "left": 12.0 },
                    "child": {
                        "type": "chart",
                        "label": "solo-pie",
                        "spec": {
                            "type": "pie",
                            "slices": [{ "label": "Core", "value": 100.0 }],
                            "legendLoc": "none"
                        }
                    }
                }
            },
            {
                "type": "page",
                "id": "single-donut",
                "root": {
                    "type": "box",
                    "padding": { "top": 12.0, "right": 12.0, "bottom": 12.0, "left": 12.0 },
                    "child": {
                        "type": "chart",
                        "label": "solo-donut",
                        "spec": {
                            "type": "donut",
                            "slices": [{ "label": "Core", "value": 100.0 }],
                            "centerValue": "100%",
                            "centerLabel": "Allocated",
                            "legendLoc": "none"
                        }
                    }
                }
            }
        ]
    });

    let raw = serde_json::to_string(&spec).unwrap();
    let compiled_a = crate::compile(&raw, &fonts, &images).unwrap();
    let compiled_b = crate::compile(&raw, &fonts, &images).unwrap();
    assert!(
        compiled_a.diagnostics().is_empty(),
        "expected zero diagnostics across all 4 polar pages, got {:?}",
        compiled_a.diagnostics()
    );

    // Markdown layout audit prints `| pie | plotBox:` and `| donut | plotBox:` with zero axis domains.
    let md = compiled_a
        .to_markdown(MarkdownView::Layout, &MarkdownOptions::default())
        .unwrap();
    assert_eq!(md.matches("| pie | plotBox:").count(), 2);
    assert_eq!(md.matches("| donut | plotBox:").count(), 2);
    assert!(!md.contains("| x:"));
    assert!(!md.contains("| y:"));

    // Strict PDF & Debug X-ray PDF emit cleanly and deterministically.
    let pdf_a = compiled_a.emit_pdf().unwrap();
    let pdf_b = compiled_b.emit_pdf().unwrap();
    assert!(pdf_a.starts_with(b"%PDF-1.7"));
    assert_eq!(pdf_a, pdf_b, "PDF emission must be bit-for-bit identical");

    let debug_a = compiled_a
        .emit_debug_pdf(&DebugPdfOptions::default())
        .unwrap();
    let debug_b = compiled_b
        .emit_debug_pdf(&DebugPdfOptions::default())
        .unwrap();
    assert!(debug_a.starts_with(b"%PDF-1.7"));
    assert_eq!(
        debug_a, debug_b,
        "Debug X-ray PDF emission must be bit-for-bit identical"
    );

    // PPTX emission: validate ZIP/OPC/XSD, <a:cubicBezTo>, preset `ellipse`, 2-subpath <a:path>,
    // editable text boxes, and bit-for-bit determinism.
    #[cfg(feature = "pptx")]
    {
        use crate::PptxOptions;
        use crate::pptx_inspector::ParsedPptx;

        let pptx_a = compiled_a.emit_pptx(&PptxOptions::default()).unwrap();
        let pptx_b = compiled_b.emit_pptx(&PptxOptions::default()).unwrap();
        assert_eq!(
            pptx_a, pptx_b,
            "PPTX emission must be bit-for-bit identical"
        );

        let parsed = ParsedPptx::parse_and_validate(&pptx_a)
            .expect("polar PPTX must pass full ZIP/OPC/XSD validation");

        // Slide 1: multi-slice pie with native <a:cubicBezTo>, outside callouts, and editable text boxes.
        let s1_groups = parsed.slide_groups(1).unwrap();
        assert_eq!(s1_groups.len(), 1);
        let s1_cubics = s1_groups[0].descendants_named("a:cubicBezTo");
        assert!(
            s1_cubics.len() >= 4,
            "multi-slice pie must emit native <a:cubicBezTo> arcs"
        );
        let s1_text = s1_groups[0].text_content();
        assert!(s1_text.contains("Equities") && s1_text.contains("52%"));
        let s1_txboxes = s1_groups[0]
            .descendants_named("p:cNvSpPr")
            .into_iter()
            .filter(|el| el.attr("txBox") == Some("1"))
            .count();
        assert!(
            s1_txboxes >= 10,
            "expected editable slice + legend text boxes"
        );

        // Slide 2: multi-slice donut with native <a:cubicBezTo>, outside callouts, and center readout.
        let s2_groups = parsed.slide_groups(2).unwrap();
        assert_eq!(s2_groups.len(), 1);
        assert!(s2_groups[0].descendants_named("a:cubicBezTo").len() >= 8);
        let s2_text = s2_groups[0].text_content();
        assert!(
            s2_text.contains("$4.2B")
                && s2_text.contains("Total AUM")
                && s2_text.contains("Americas 55%")
        );

        // Slide 3: 100% single-slice pie emits preset `ellipse` (zero <a:custGeom>).
        let s3_groups = parsed.slide_groups(3).unwrap();
        assert_eq!(s3_groups.len(), 1);
        let s3_ellipses = s3_groups[0]
            .descendants_named("a:prstGeom")
            .into_iter()
            .filter(|el| el.attr("prst") == Some("ellipse"))
            .count();
        assert_eq!(s3_ellipses, 1, "100% pie must emit preset ellipse");
        assert!(
            s3_groups[0].descendants_named("a:custGeom").is_empty(),
            "100% pie must not emit custom wedge path"
        );

        // Slide 4: 100% single-slice donut emits 1 <a:path> with 2 closed subpaths (outer CW + inner CCW)
        // and 8 <a:cubicBezTo> segments plus editable center readout.
        let s4_groups = parsed.slide_groups(4).unwrap();
        assert_eq!(s4_groups.len(), 1);
        let s4_paths = s4_groups[0].descendants_named("a:path");
        assert_eq!(s4_paths.len(), 1, "100% donut must emit single <a:path>");
        let donut_path = s4_paths[0];
        assert_eq!(donut_path.children_named("a:moveTo").len(), 2);
        assert_eq!(donut_path.children_named("a:close").len(), 2);
        assert_eq!(donut_path.children_named("a:cubicBezTo").len(), 8);
        assert!(donut_path.children_named("a:lnTo").is_empty());
        let s4_text = s4_groups[0].text_content();
        assert!(s4_text.contains("100%") && s4_text.contains("Allocated"));
    }
}
