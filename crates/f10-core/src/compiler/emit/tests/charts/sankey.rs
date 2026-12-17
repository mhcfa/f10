//! Pass 4 PDF, Debug X-ray PDF, and PPTX emission determinism tests for `sankey` (Scenario 8).

use super::*;
use crate::{DebugPdfOptions, MarkdownOptions, MarkdownView};

#[test]
fn sankey_scenario_8_light_dark_pdf_debug_pptx_and_determinism() {
    let fonts = default_latin_fonts();
    let images = ImageAssets::new();

    let spec = json!({
        "metadata": { "title": "Sankey Flow Charts" },
        "defaultPageSize": { "width": 564.0, "height": 264.0 },
        "themes": s20_chart_themes(false),
        "defaultTheme": "light",
        "pages": [
            {
                "type": "page",
                "id": "pnl-light",
                "root": {
                    "type": "box",
                    "padding": { "top": 12.0, "right": 12.0, "bottom": 12.0, "left": 12.0 },
                    "child": {
                        "type": "chart",
                        "label": "pnl-flow",
                        "spec": {
                            "type": "sankey",
                            "stages": [
                                {
                                    "label": "Segments",
                                    "nodes": [
                                        { "id": "cloud", "label": "Cloud" },
                                        { "id": "ent", "label": "Enterprise" },
                                        { "id": "smb", "label": "SMB" },
                                        { "id": "svcs", "label": "Services" }
                                    ]
                                },
                                { "label": "Revenue", "nodes": [{ "id": "rev", "label": "Total Rev" }] },
                                {
                                    "label": "Gross",
                                    "nodes": [
                                        { "id": "gp", "label": "Gross Profit" },
                                        { "id": "cogs", "label": "COGS" }
                                    ]
                                },
                                {
                                    "label": "Operating",
                                    "nodes": [
                                        { "id": "opinc", "label": "Operating Inc." },
                                        { "id": "rd", "label": "R&D" },
                                        { "id": "sga", "label": "SG&A" }
                                    ]
                                },
                                {
                                    "label": "Bottom Line",
                                    "nodes": [
                                        { "id": "net", "label": "Net Income" },
                                        { "id": "tax", "label": "Tax" }
                                    ]
                                }
                            ],
                            "links": [
                                { "source": "cloud", "target": "rev", "value": 420.0 },
                                { "source": "ent", "target": "rev", "value": 310.0 },
                                { "source": "smb", "target": "rev", "value": 170.0 },
                                { "source": "svcs", "target": "rev", "value": 100.0 },
                                { "source": "rev", "target": "gp", "value": 720.0 },
                                { "source": "rev", "target": "cogs", "value": 280.0 },
                                { "source": "gp", "target": "opinc", "value": 300.0 },
                                { "source": "gp", "target": "rd", "value": 240.0 },
                                { "source": "gp", "target": "sga", "value": 180.0 },
                                { "source": "opinc", "target": "net", "value": 240.0 },
                                { "source": "opinc", "target": "tax", "value": 60.0 }
                            ],
                            "valueFmt": "${:.0f}M",
                            "nodeLabels": "nameValueAndPercent"
                        }
                    }
                }
            },
            {
                "type": "page",
                "id": "funnel-dark",
                "theme": "dark",
                "root": {
                    "type": "box",
                    "fill": { "type": "solid", "color": "bg" },
                    "padding": { "top": 12.0, "right": 12.0, "bottom": 12.0, "left": 12.0 },
                    "child": {
                        "type": "chart",
                        "label": "lossy-funnel",
                        "spec": {
                            "type": "sankey",
                            "stages": [
                                { "label": "Visit", "nodes": [{ "id": "v", "label": "Visitors", "value": 1000.0, "color": "accent" }] },
                                { "label": "Signup", "nodes": [{ "id": "s", "label": "Signups" }] },
                                { "label": "Active", "nodes": [{ "id": "a", "label": "Activated" }] },
                                { "label": "Paid", "nodes": [{ "id": "p", "label": "Paid" }] }
                            ],
                            "links": [
                                { "source": "v", "target": "s", "value": 400.0 },
                                { "source": "v", "target": "p", "value": 20.0, "color": "#f59e0b" },
                                { "source": "s", "target": "a", "value": 180.0 },
                                { "source": "a", "target": "p", "value": 60.0 }
                            ],
                            "nodeLabels": "nameValueAndPercent",
                            "linkColorMode": "target",
                            "fillOpacity": 0.42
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
        "expected zero diagnostics across light & dark sankey pages, got {:?}",
        compiled_a.diagnostics()
    );

    let md = compiled_a
        .to_markdown(MarkdownView::Layout, &MarkdownOptions::default())
        .unwrap();
    assert!(md.contains("| sankey | plotBox:"));
    assert!(md.contains("| stages: 5 | nodes: 12 | links: 11"));
    assert!(md.contains("| stages: 4 | nodes: 4 | links: 4"));
    assert!(!md.contains("| x:"));
    assert!(!md.contains("| y:"));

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
            .expect("sankey PPTX must pass full ZIP/OPC/XSD validation");

        // Slide 1 (P&L): 1 <p:grpSp> with 11 ribbons (22 <a:cubicBezTo>), 12 node rects, editable text boxes.
        let s1_groups = parsed.slide_groups(1).unwrap();
        assert_eq!(s1_groups.len(), 1);
        let s1_cubics = s1_groups[0].descendants_named("a:cubicBezTo");
        assert_eq!(
            s1_cubics.len(),
            22,
            "11 Sankey ribbons must emit 22 native <a:cubicBezTo> segments"
        );
        let s1_text = s1_groups[0].text_content();
        assert!(
            s1_text.contains("Gross Profit")
                && s1_text.contains("$720M (72%)")
                && s1_text.contains("Net Income")
                && s1_text.contains("Segments")
        );
        let s1_txboxes = s1_groups[0]
            .descendants_named("p:cNvSpPr")
            .into_iter()
            .filter(|el| el.attr("txBox") == Some("1"))
            .count();
        // 5 stage headers + 12 * 2 stacked node label lines = 29 editable text boxes.
        assert_eq!(
            s1_txboxes, 29,
            "expected 29 editable text boxes on P&L slide"
        );

        // Slide 2 (Dark funnel + skip-column): 4 ribbons (8 <a:cubicBezTo>) and funnel labels.
        let s2_groups = parsed.slide_groups(2).unwrap();
        assert_eq!(s2_groups.len(), 1);
        assert_eq!(s2_groups[0].descendants_named("a:cubicBezTo").len(), 8);
        let s2_text = s2_groups[0].text_content();
        assert!(
            s2_text.contains("Visitors")
                && s2_text.contains("1,000 (100%)")
                && s2_text.contains("400 (40%)")
                && s2_text.contains("180 (18%)")
                && s2_text.contains("80 (8%)")
        );
    }
}
