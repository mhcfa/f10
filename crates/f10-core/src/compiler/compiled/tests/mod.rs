//! Comprehensive unit tests for `CompiledDocument::summary()` and `CompiledDocument::to_markdown()` (S13).

mod targets;

use std::num::NonZeroU32;

use f10_fonts::DEFAULT_LATIN_FONTS;
use serde_json::{Value, json};

use crate::compiler::bind::bind_document;
use crate::compiler::compiled::markdown::{format_rle_pts, format_text_preview};
use crate::compiler::compiled::{CompiledDocument, DocumentSummary, MarkdownOptions, MarkdownView};
use crate::compiler::ingest::ingest_json;
use crate::compiler::inspect::{PageSelector, WrapperDisplay, normalize_inline};
use crate::compiler::layout::layout_document;
use crate::diagnostic::{Diagnostic, DiagnosticCode, Severity, sort_diagnostics};
use crate::error::{ErrorCode, F10Error};
use crate::fonts::FontSet;
use crate::geometry::{Pt, Size, format_pt_f64};
use crate::id::NodeId;
use crate::images::ImageAssets;
use crate::test_support::image_fixtures::{make_jpeg, make_png_rgb, make_webp_rgb};

fn default_latin_fonts() -> FontSet {
    let mut fonts = FontSet::new();
    for bundled in DEFAULT_LATIN_FONTS {
        fonts.register(bundled.bytes).unwrap();
    }
    fonts
}

fn standard_themes() -> Value {
    json!({
        "light": {
            "colors": {
                "bg": "#ffffff",
                "surface": "#f3f4f6",
                "ink": "#111827",
                "muted": "#6b7280",
                "accent": "#2563eb",
                "border": "#d1d5db"
            },
            "fonts": {
                "sans": ["Instrument Sans"],
                "mono": ["JetBrains Mono"]
            },
            "textStyles": {
                "body": {
                    "fontRole": "sans",
                    "size": 10.0,
                    "weight": 400,
                    "leading": 14.0,
                    "color": "ink"
                },
                "heading": {
                    "fontRole": "sans",
                    "size": 16.0,
                    "weight": 700,
                    "leading": 20.0,
                    "color": "ink"
                },
                "headerCell": {
                    "fontRole": "sans",
                    "size": 9.0,
                    "weight": 700,
                    "leading": 12.0,
                    "color": "ink"
                }
            },
            "tableStyles": {
                "financial": {
                    "cellPadding": { "top": 4.0, "right": 6.0, "bottom": 4.0, "left": 6.0 },
                    "textStyle": "body",
                    "headerTextStyle": "headerCell",
                    "headerFill": { "type": "solid", "color": "surface" },
                    "headerBottom": { "type": "solid", "weight": 1.0, "color": "ink" },
                    "rowRule": { "type": "solid", "weight": 0.5, "color": "border" }
                }
            }
        },
        "dark": {
            "colors": {
                "bg": "#0f172a",
                "surface": "#1e293b",
                "ink": "#f8fafc",
                "muted": "#94a3b8",
                "accent": "#60a5fa",
                "border": "#334155"
            },
            "fonts": {
                "sans": ["Instrument Sans"],
                "mono": ["JetBrains Mono"]
            },
            "textStyles": {
                "body": {
                    "fontRole": "sans",
                    "size": 10.0,
                    "weight": 400,
                    "leading": 14.0,
                    "color": "ink"
                },
                "heading": {
                    "fontRole": "sans",
                    "size": 16.0,
                    "weight": 700,
                    "leading": 20.0,
                    "color": "ink"
                }
            },
            "tableStyles": {}
        }
    })
}

fn compile_value(spec: &Value, fonts: &FontSet, images: &ImageAssets) -> CompiledDocument {
    let raw = serde_json::to_string(spec).unwrap();
    crate::compile(&raw, fonts, images).unwrap()
}

fn nz(n: u32) -> NonZeroU32 {
    NonZeroU32::new(n).unwrap()
}

fn pt(v: f32) -> Pt {
    Pt::new("test", v).unwrap()
}

// ---------------------------------------------------------------------------
// Scenario 1: DocumentSummary accuracy, canonical diagnostic tallies & JSON
// ---------------------------------------------------------------------------

#[test]
fn scenario_1_summary_accuracy_and_camel_case_json_serialization() {
    let fonts = default_latin_fonts();
    let images = ImageAssets::new();

    let spec = json!({
        "metadata": { "title": "Q4 Executive Pack" },
        "defaultPageSize": { "width": 595.0, "height": 842.0 },
        "themes": standard_themes(),
        "defaultTheme": "light",
        "pages": [
            {
                "type": "page",
                "id": "cover",
                "size": { "width": 960.0, "height": 540.0 },
                "pageNumber": "A-1",
                "bookmark": "Executive Cover",
                "theme": "dark",
                "fill": { "type": "solid", "color": "bg" },
                "root": {
                    "type": "box",
                    "width": 1000.0,
                    "height": 40.0,
                    "child": {
                        "type": "text",
                        "textStyle": "heading",
                        "runs": [{ "type": "text", "text": "Title" }]
                    }
                }
            },
            {
                "type": "page",
                "id": "empty-spread"
            },
            {
                "type": "page",
                "root": {
                    "type": "stack",
                    "children": [
                        {
                            "node": {
                                "type": "stack",
                                "children": [
                                    {
                                        "size": { "type": "flex", "weight": 1.0 },
                                        "node": { "type": "box" }
                                    }
                                ]
                            }
                        },
                        {
                            "node": {
                                "type": "text",
                                "textStyle": "body",
                                "runs": [{ "type": "text", "text": "CJK missing: 中文" }]
                            }
                        }
                    ]
                }
            }
        ]
    });

    let compiled = compile_value(&spec, &fonts, &images);
    let summary: DocumentSummary = compiled.summary();

    assert_eq!(summary.title.as_deref(), Some("Q4 Executive Pack"));
    assert_eq!(summary.page_count, 3);
    assert_eq!(summary.node_count, 6);
    assert_eq!(summary.error_count, 3);
    assert_eq!(summary.warning_count, 0);
    assert!(!summary.can_emit_pdf);

    // Canonical DiagnosticCode order, omitting zero-count codes.
    let codes_in_order: Vec<(DiagnosticCode, usize)> = summary
        .diagnostics_by_code
        .iter()
        .map(|(&k, &v)| (k, v))
        .collect();
    assert_eq!(
        codes_in_order,
        vec![
            (DiagnosticCode::Overflow, 1),
            (DiagnosticCode::UnboundedSize, 1),
            (DiagnosticCode::MissingGlyph, 1),
        ]
    );

    assert_eq!(summary.pages.len(), 3);
    assert_eq!(summary.pages[0].page, nz(1));
    assert_eq!(summary.pages[0].page_id.as_deref(), Some("cover"));
    assert_eq!(summary.pages[0].page_number, "A-1");
    assert_eq!(
        summary.pages[0].bookmark.as_deref(),
        Some("Executive Cover")
    );
    assert_eq!(summary.pages[0].theme, "dark");
    assert_eq!(
        summary.pages[0].size,
        Size::new(pt(960.0), pt(540.0)).unwrap()
    );
    assert_eq!(summary.pages[0].node_count, 2);
    assert_eq!(summary.pages[0].error_count, 1);
    assert_eq!(summary.pages[0].warning_count, 0);

    assert_eq!(summary.pages[1].page, nz(2));
    assert_eq!(summary.pages[1].page_id.as_deref(), Some("empty-spread"));
    assert_eq!(summary.pages[1].page_number, "2");
    assert_eq!(summary.pages[1].bookmark, None);
    assert_eq!(summary.pages[1].theme, "light");
    assert_eq!(
        summary.pages[1].size,
        Size::new(pt(595.0), pt(842.0)).unwrap()
    );
    assert_eq!(summary.pages[1].node_count, 0);
    assert_eq!(summary.pages[1].error_count, 0);
    assert_eq!(summary.pages[1].warning_count, 0);

    assert_eq!(summary.pages[2].page, nz(3));
    assert_eq!(summary.pages[2].page_id, None);
    assert_eq!(summary.pages[2].page_number, "3");
    assert_eq!(summary.pages[2].node_count, 4);
    assert_eq!(summary.pages[2].error_count, 2);
    assert_eq!(summary.pages[2].warning_count, 0);

    let json_val = serde_json::to_value(&summary).unwrap();
    assert_eq!(
        json_val,
        json!({
            "title": "Q4 Executive Pack",
            "pageCount": 3,
            "nodeCount": 6,
            "errorCount": 3,
            "warningCount": 0,
            "canEmitPdf": false,
            "diagnosticsByCode": {
                "OVERFLOW": 1,
                "UNBOUNDED_SIZE": 1,
                "MISSING_GLYPH": 1
            },
            "pages": [
                {
                    "page": 1,
                    "pageId": "cover",
                    "pageNumber": "A-1",
                    "bookmark": "Executive Cover",
                    "theme": "dark",
                    "size": { "width": 960.0, "height": 540.0 },
                    "nodeCount": 2,
                    "errorCount": 1,
                    "warningCount": 0
                },
                {
                    "page": 2,
                    "pageId": "empty-spread",
                    "pageNumber": "2",
                    "theme": "light",
                    "size": { "width": 595.0, "height": 842.0 },
                    "nodeCount": 0,
                    "errorCount": 0,
                    "warningCount": 0
                },
                {
                    "page": 3,
                    "pageNumber": "3",
                    "theme": "light",
                    "size": { "width": 595.0, "height": 842.0 },
                    "nodeCount": 4,
                    "errorCount": 2,
                    "warningCount": 0
                }
            ]
        })
    );

    // Clean document sets canEmitPdf = true and omits optional `title`.
    let clean_spec = json!({
        "defaultPageSize": { "width": 400.0, "height": 300.0 },
        "themes": standard_themes(),
        "defaultTheme": "light",
        "pages": [{ "type": "page" }]
    });
    let clean = compile_value(&clean_spec, &fonts, &images);
    let clean_summary = clean.summary();
    assert!(clean_summary.can_emit_pdf);
    assert_eq!(clean_summary.error_count, 0);
    assert!(clean_summary.diagnostics_by_code.is_empty());
    let clean_json = serde_json::to_value(&clean_summary).unwrap();
    assert!(clean_json.get("title").is_none());
    assert_eq!(clean_json["canEmitPdf"], json!(true));
    assert_eq!(clean_json["diagnosticsByCode"], json!({}));
}

#[test]
fn compiled_new_sorts_unsorted_diagnostics_and_handles_warnings_and_doc_level_diagnostics() {
    let fonts = default_latin_fonts();
    let images = ImageAssets::new();
    let spec = json!({
        "defaultPageSize": { "width": 300.0, "height": 200.0 },
        "themes": standard_themes(),
        "defaultTheme": "light",
        "pages": [
            {
                "type": "page",
                "id": "p1",
                "root": {
                    "type": "text",
                    "textStyle": "body",
                    "runs": [{ "type": "text", "text": "Clean" }]
                }
            },
            {
                "type": "page",
                "id": "p2"
            }
        ]
    });
    let validated = ingest_json(&serde_json::to_string(&spec).unwrap()).unwrap();
    let bound = bind_document(validated, &fonts, &images).unwrap();
    let layout_out = layout_document(&bound, &fonts).unwrap();

    let unsorted = vec![
        Diagnostic {
            code: DiagnosticCode::ChartLabelCollision,
            severity: Severity::Warning,
            page: Some(nz(1)),
            page_id: Some("p1".to_owned()),
            node_id: Some(NodeId::new(0)),
            ast_path: Some("pages[0].root".to_owned()),
            label: Some("lbl\nwith\tbreak".to_owned()),
            ancestor_label: None,
            message: "label overlap\r\ndetected".to_owned(),
        },
        Diagnostic {
            code: DiagnosticCode::ChartTooSmall,
            severity: Severity::Warning,
            page: None,
            page_id: None,
            node_id: None,
            ast_path: None,
            label: None,
            ancestor_label: None,
            message: "document-level advisory".to_owned(),
        },
    ];
    let mut expected = unsorted.clone();
    sort_diagnostics(&mut expected);

    let compiled = CompiledDocument::new(bound, layout_out.layout, unsorted, fonts);
    assert_eq!(compiled.diagnostics(), expected.as_slice());
    assert!(!compiled.has_errors());

    let summary = compiled.summary();
    assert!(summary.can_emit_pdf);
    assert_eq!(summary.error_count, 0);
    assert_eq!(summary.warning_count, 2);
    assert_eq!(summary.pages[0].warning_count, 1);
    assert_eq!(summary.pages[1].warning_count, 0);
    let keys: Vec<DiagnosticCode> = summary.diagnostics_by_code.keys().copied().collect();
    assert_eq!(
        keys,
        vec![
            DiagnosticCode::ChartTooSmall,
            DiagnosticCode::ChartLabelCollision,
        ]
    );

    // Unfiltered includes document-level (`page: None`) diagnostic and shows `| Warnings: 1` on Page 1.
    let md_all = compiled
        .to_markdown(MarkdownView::Layout, &MarkdownOptions::default())
        .unwrap();
    assert!(md_all.starts_with(
        "# Document\nPages: 2 | Nodes: 1 | Errors: 0 | Warnings: 2 | Emit PDF: ok\n\n## Diagnostics\n\n\
         - [warning] `CHART_TOO_SMALL`: document-level advisory\n\
         - [warning] Page 1 (`p1`) `CHART_LABEL_COLLISION` `pages[0].root` (`lbl with break`): label overlap detected\n"
    ));
    assert!(
        md_all.contains("Canvas: 300x200pt | Theme: light | Nodes: 1 | Errors: 0 | Warnings: 1\n")
    );
    assert!(md_all.contains("| !CHART_LABEL_COLLISION | \"Clean\""));

    // Filtered to Page 1 excludes document-level `page: None` diagnostic.
    let md_p1 = compiled
        .to_markdown(
            MarkdownView::Layout,
            &MarkdownOptions {
                pages: Some(vec![PageSelector::Number(nz(1))]),
                wrappers: WrapperDisplay::Collapsed,
            },
        )
        .unwrap();
    assert!(!md_p1.contains("CHART_TOO_SMALL"));
    assert!(md_p1.contains("CHART_LABEL_COLLISION"));

    // Filtered to Page 2 has no page-2 diagnostics -> omits `## Diagnostics` entirely.
    let md_p2 = compiled
        .to_markdown(
            MarkdownView::Layout,
            &MarkdownOptions {
                pages: Some(vec![PageSelector::Id("p2".to_owned())]),
                wrappers: WrapperDisplay::Collapsed,
            },
        )
        .unwrap();
    assert!(!md_p2.contains("## Diagnostics"));
    assert!(md_p2.contains("## Page 2 (`p2`)\n"));
    assert!(md_p2.contains("_(empty)_\n"));
}

// ---------------------------------------------------------------------------
// Scenario 2: Collapsed vs Expanded on 12x6 consulting hairline slide
// ---------------------------------------------------------------------------

#[test]
fn scenario_2_consulting_12x6_hairline_slide_collapsed_and_expanded() {
    let fonts = default_latin_fonts();
    let images = ImageAssets::new();

    // Long enough to wrap cleanly to 2 lines inside 423.5pt and exceed 48 chars for truncation.
    let two_line_body = "Left exhibit panel: North America enterprise software revenue expanded 18.4% YoY on strong net retention.";

    let spec = json!({
        "metadata": { "title": "Q4 Operating Review" },
        "defaultPageSize": { "width": 960.0, "height": 540.0 },
        "themes": standard_themes(),
        "defaultTheme": "light",
        "pages": [{
            "type": "page",
            "id": "consulting-slide",
            "root": {
                "type": "box",
                "padding": { "top": 36.0, "right": 36.0, "bottom": 36.0, "left": 36.0 },
                "align": "stretch",
                "valign": "stretch",
                "child": {
                    "type": "grid",
                    "columns": vec![json!({ "type": "fr", "weight": 1.0 }); 12],
                    "rows": vec![json!({ "type": "fr", "weight": 1.0 }); 6],
                    "align": "stretch",
                    "valign": "stretch",
                    "children": [
                        {
                            "col": 0,
                            "row": 0,
                            "colSpan": 12,
                            "rowSpan": 1,
                            "node": {
                                "type": "box",
                                "padding": { "top": 8.0, "right": 8.0, "bottom": 8.0, "left": 8.0 },
                                "stroke": {
                                    "bottom": { "weight": 0.5, "color": "ink" }
                                },
                                "child": {
                                    "type": "text",
                                    "textStyle": "heading",
                                    "runs": [{ "type": "text", "text": "Q4 Operating Performance Across Regions" }]
                                }
                            }
                        },
                        {
                            "col": 0,
                            "row": 1,
                            "colSpan": 6,
                            "rowSpan": 5,
                            "node": {
                                "type": "box",
                                "padding": { "top": 10.0, "right": 12.0, "bottom": 10.0, "left": 8.0 },
                                "stroke": {
                                    "right": { "weight": 0.5, "color": "ink" }
                                },
                                "child": {
                                    "type": "text",
                                    "textStyle": "body",
                                    "runs": [{ "type": "text", "text": two_line_body }]
                                }
                            }
                        },
                        {
                            "col": 6,
                            "row": 1,
                            "colSpan": 6,
                            "rowSpan": 5,
                            "node": {
                                "type": "box",
                                "padding": { "top": 10.0, "right": 8.0, "bottom": 10.0, "left": 12.0 },
                                "child": {
                                    "type": "text",
                                    "textStyle": "body",
                                    "runs": [{ "type": "text", "text": "Right exhibit panel: EMEA margin expanded." }]
                                }
                            }
                        }
                    ]
                }
            }
        }]
    });

    let compiled = compile_value(&spec, &fonts, &images);
    assert!(
        compiled.diagnostics().is_empty(),
        "unexpected diagnostics: {:?}",
        compiled.diagnostics()
    );

    let collapsed = compiled
        .to_markdown(MarkdownView::Layout, &MarkdownOptions::default())
        .unwrap();

    // Unpainted root wrapper collapses so grid sits directly at root depth 0; stroked cell boxes
    // stay visible with `inner:` and slack (without double-reporting on children), while the
    // unpainted right cell wrapper still collapses cleanly.
    assert!(collapsed.contains("# Q4 Operating Review\n"));
    assert!(collapsed.contains("Pages: 1 | Nodes: 8 | Errors: 0 | Warnings: 0 | Emit PDF: ok\n"));
    assert!(collapsed.contains("## Page 1 (`consulting-slide`)\n"));
    assert!(collapsed.contains("Canvas: 960x540pt | Theme: light | Nodes: 8 | Errors: 0\n"));
    assert!(collapsed.contains(
        "- `grid` [36,36 888x468pt] | cols: 12x74pt | rows: 6x78pt | align: stretch | valign: stretch\n"
    ));
    assert!(!collapsed.contains("- `box` [0,0 960x540pt]"));

    let lines: Vec<&str> = collapsed.lines().collect();
    let header_box_line = lines
        .iter()
        .copied()
        .find(|line| line.contains("[0,0 12x1]"))
        .expect("expected header slot line");
    assert_eq!(
        header_box_line,
        "  - [0,0 12x1] `box` [36,36 888x78pt] | inner: 872x61.5pt | slack: +41.5pt v"
    );
    let header_text_line = lines
        .iter()
        .copied()
        .find(|line| line.contains("\"Q4 Operating Performance Across Regions\""))
        .expect("expected header text line");
    assert!(header_text_line.starts_with("    - `text` [44,44 "));
    assert!(
        header_text_line
            .contains("x20pt] | heading | 1L | \"Q4 Operating Performance Across Regions\"")
    );
    assert!(!header_text_line.contains("slack:"));

    let left_box_line = lines
        .iter()
        .copied()
        .find(|line| line.contains("[0,1 6x5]"))
        .expect("expected left panel slot line");
    assert_eq!(
        left_box_line,
        "  - [0,1 6x5] `box` [36,114 444x390pt] | inner: 423.5x370pt | slack: +342pt v"
    );
    let left_text_line = lines
        .iter()
        .copied()
        .find(|line| line.contains("\"Left exhibit panel: North America enterprise sof...\""))
        .expect("expected left panel text line");
    assert!(left_text_line.starts_with("    - `text` [44,124 "));
    assert!(
        left_text_line.contains(
            "x28pt] | body | 2L | \"Left exhibit panel: North America enterprise sof...\""
        )
    );
    assert!(!left_text_line.contains("slack:"));

    let right_line = lines
        .iter()
        .copied()
        .find(|line| line.contains("[6,1 6x5]"))
        .expect("expected right panel slot line");
    assert!(right_line.starts_with("  - [6,1 6x5] `text` [492,124 "));
    assert!(right_line.contains(
        "x14pt] | body | 1L | slack: +356pt v | \"Right exhibit panel: EMEA margin expanded.\""
    ));

    // Expanded mode renders every wrapper box with `inner:` and moves slack onto the box without double-reporting on the child.
    let expanded = compiled
        .to_markdown(
            MarkdownView::Layout,
            &MarkdownOptions {
                pages: None,
                wrappers: WrapperDisplay::Expanded,
            },
        )
        .unwrap();

    assert!(expanded.contains("- `box` [0,0 960x540pt] | inner: 888x468pt\n"));
    assert!(expanded.contains("  - `grid` [36,36 888x468pt] | cols: 12x74pt | rows: 6x78pt | align: stretch | valign: stretch\n"));
    assert!(expanded.contains(
        "    - [0,0 12x1] `box` [36,36 888x78pt] | inner: 872x61.5pt | slack: +41.5pt v\n"
    ));
    assert!(expanded.contains(
        "    - [0,1 6x5] `box` [36,114 444x390pt] | inner: 423.5x370pt | slack: +342pt v\n"
    ));
    assert!(expanded.contains(
        "    - [6,1 6x5] `box` [480,114 444x390pt] | inner: 424x370pt | slack: +356pt v\n"
    ));

    // None of the text lines inside the expanded wrapper boxes double-report slack.
    for text_line in expanded.lines().filter(|l| l.contains("`text`")) {
        assert!(
            !text_line.contains("slack:"),
            "text inside expanded wrapper box must not double-report slack: {text_line}"
        );
    }

    // Verify carried slack stays identical across Collapsed, Expanded, and labeled boxes even when
    // grid alignment is `start` (non-stretched shrink-wrapped cell boxes).
    let mut start_aligned = spec.clone();
    start_aligned["pages"][0]["root"]["child"]["align"] = json!("start");
    start_aligned["pages"][0]["root"]["child"]["valign"] = json!("start");
    let compiled_start = compile_value(&start_aligned, &fonts, &images);
    let md_start = compiled_start
        .to_markdown(MarkdownView::Layout, &MarkdownOptions::default())
        .unwrap();
    let start_collapsed_left = md_start
        .lines()
        .find(|l| l.contains("[0,1 6x5] `box`"))
        .expect("expected painted [0,1 6x5] box to stay visible under start alignment");
    assert!(
        start_collapsed_left.contains("| slack: +342pt v"),
        "expected +342pt v on painted start-aligned box, got: {start_collapsed_left}"
    );
    let start_collapsed_left_text = md_start
        .lines()
        .find(|l| l.contains("Left exhibit panel:"))
        .expect("expected left panel text under painted box");
    assert!(!start_collapsed_left_text.contains("slack:"));
    assert!(md_start.contains("[6,1 6x5] `text`"));
    assert!(md_start.contains("| slack: +356pt v |"));

    let md_start_expanded = compiled_start
        .to_markdown(
            MarkdownView::Layout,
            &MarkdownOptions {
                pages: None,
                wrappers: WrapperDisplay::Expanded,
            },
        )
        .unwrap();
    let start_left_box = md_start_expanded
        .lines()
        .find(|l| l.contains("[0,1 6x5] `box`"))
        .expect("expected expanded [0,1 6x5] box under start alignment");
    let start_right_box = md_start_expanded
        .lines()
        .find(|l| l.contains("[6,1 6x5] `box`"))
        .expect("expected expanded [6,1 6x5] box under start alignment");
    assert!(
        start_left_box.contains("| slack: +342pt v"),
        "expected +342pt v on expanded start-aligned cell box, got: {start_left_box}"
    );
    assert!(
        start_right_box.contains("| slack: +356pt v"),
        "expected +356pt v on expanded start-aligned cell box, got: {start_right_box}"
    );
    for text_line in md_start_expanded.lines().filter(|l| l.contains("`text`")) {
        assert!(
            !text_line.contains("slack:"),
            "text inside expanded start-aligned cell box must not double-report slack: {text_line}"
        );
    }

    let mut start_labeled = start_aligned.clone();
    start_labeled["pages"][0]["root"]["child"]["children"][1]["node"]["label"] =
        json!("left-panel");
    let md_start_labeled = compile_value(&start_labeled, &fonts, &images)
        .to_markdown(MarkdownView::Layout, &MarkdownOptions::default())
        .unwrap();
    let labeled_left_box = md_start_labeled
        .lines()
        .find(|l| l.contains("[0,1 6x5] `box` (`left-panel`)"))
        .expect("expected labeled start-aligned left-panel box");
    assert!(
        labeled_left_box.contains("| slack: +342pt v"),
        "adding a label must not drop cell slack: {labeled_left_box}"
    );
    let labeled_left_text = md_start_labeled
        .lines()
        .find(|l| l.contains("Left exhibit panel:"))
        .expect("expected left panel text");
    assert!(
        !labeled_left_text.contains("slack:"),
        "text inside labeled start-aligned box must not double-report slack: {labeled_left_text}"
    );
}

// ---------------------------------------------------------------------------
// Scenario 3: Collapse boundary rules
// ---------------------------------------------------------------------------

#[test]
fn scenario_3_collapse_boundary_rules_for_labeled_childless_diagnostic_and_theme_boxes() {
    let fonts = default_latin_fonts();
    let images = ImageAssets::new();

    let spec = json!({
        "metadata": { "title": "Collapse Boundaries" },
        "defaultPageSize": { "width": 400.0, "height": 400.0 },
        "themes": standard_themes(),
        "defaultTheme": "light",
        "pages": [{
            "type": "page",
            "root": {
                "type": "stack",
                "gap": 8.0,
                "children": [
                    // (a) Labeled single-child box -> NEVER collapses.
                    {
                        "node": {
                            "type": "box",
                            "label": "kpi-card",
                            "height": 60.0,
                            "padding": { "top": 6.0, "right": 6.0, "bottom": 6.0, "left": 6.0 },
                            "child": {
                                "type": "text",
                                "textStyle": "body",
                                "runs": [{ "type": "text", "text": "Labeled card" }]
                            }
                        }
                    },
                    // (b) Unlabeled childless box (scrim/spring) -> NEVER collapses.
                    {
                        "size": { "type": "flex", "weight": 1.0 },
                        "node": {
                            "type": "box",
                            "fill": { "type": "solid", "color": "surface" }
                        }
                    },
                    // (c) Unlabeled single-child box carrying its own OVERFLOW diagnostic -> NEVER collapses.
                    {
                        "node": {
                            "type": "box",
                            "width": 500.0,
                            "height": 30.0,
                            "child": {
                                "type": "text",
                                "textStyle": "body",
                                "runs": [{ "type": "text", "text": "Inside wide box" }]
                            }
                        }
                    },
                    // (d) Nested unlabeled wrapper boxes where inner switches theme -> collapses transitively,
                    // surfacing `theme=dark` on the promoted text child.
                    {
                        "node": {
                            "type": "box",
                            "padding": { "top": 4.0, "right": 4.0, "bottom": 4.0, "left": 4.0 },
                            "child": {
                                "type": "box",
                                "theme": "dark",
                                "padding": { "top": 4.0, "right": 4.0, "bottom": 4.0, "left": 4.0 },
                                "child": {
                                    "type": "text",
                                    "textStyle": "body",
                                    "runs": [{ "type": "text", "text": "Dark themed promoted text" }]
                                }
                            }
                        }
                    }
                ]
            }
        }]
    });

    let compiled = compile_value(&spec, &fonts, &images);
    let md = compiled
        .to_markdown(MarkdownView::Layout, &MarkdownOptions::default())
        .unwrap();

    // (a) Labeled box stays rendered with inner dimensions and vertical slack (48 - 14 = 34pt).
    assert!(md.contains("  - `box` (`kpi-card`) [0,0 "));
    assert!(md.contains("x60pt] | inner: "));
    assert!(md.contains("| slack: +34pt v\n"));
    assert!(md.contains("    - `text` [6,6 "));

    // (b) Unlabeled childless box stays rendered with flex slot tag and `fill=solid`, and no slack.
    let spring_line = md
        .lines()
        .find(|line| line.contains("[flex(1)] `box`"))
        .expect("expected childless flex box line");
    assert!(spring_line.contains("| fill=solid"));
    assert!(!spring_line.contains("slack:"));

    // (c) Unlabeled diagnostic-bearing box stays rendered with `!OVERFLOW` badge.
    let overflow_box_line = md
        .lines()
        .find(|line| line.contains("`box`") && line.contains("500x30pt"))
        .expect("expected diagnostic-bearing unlabeled box to remain visible");
    assert!(overflow_box_line.contains("| !OVERFLOW"));
    assert!(md.contains("    - `text` ["));

    // (d) Nested unlabeled wrapper boxes collapse transitively; promoted child sits at stack child depth 1 with `theme=dark`.
    let dark_text_line = md
        .lines()
        .find(|line| line.contains("\"Dark themed promoted text\""))
        .expect("expected promoted dark text line");
    assert!(
        dark_text_line.starts_with("  - `text` ["),
        "expected promoted text at stack child depth 1, got: {dark_text_line}"
    );
    assert!(
        dark_text_line.contains("| theme=dark |"),
        "expected theme=dark on promoted child, got: {dark_text_line}"
    );
}

// ---------------------------------------------------------------------------
// Scenario 4: All primitive leaves, containers, sparse implicit grid & previews
// ---------------------------------------------------------------------------

#[test]
fn scenario_4_all_primitives_sparse_grid_and_text_preview_hygiene() {
    let fonts = default_latin_fonts();
    let mut images = ImageAssets::new();
    images.insert("hero-jpg", make_jpeg(400, 200));
    images.insert("logo-png", make_png_rgb(200, 100));
    images.insert("banner-webp", make_webp_rgb(160, 80));

    let long_multiline_quoted =
        "Line 1\nLine 2\nWith \"quotes\" and \\slash\\ plus extra trailing characters beyond 48";

    let row_item = json!({
        "node": {
            "type": "box",
            "height": 60.0,
            "child": {
                "type": "row",
                "gap": 8.0,
                "justify": "space-between",
                "valign": "center",
                "children": [
                    {
                        "node": {
                            "type": "text",
                            "textStyle": "body",
                            "runs": [{ "type": "text", "text": "Left" }]
                        }
                    },
                    {
                        "size": { "type": "flex", "weight": 1.5 },
                        "node": {
                            "type": "text",
                            "textStyle": "body",
                            "runs": [{ "type": "text", "text": long_multiline_quoted }]
                        }
                    }
                ]
            }
        }
    });

    let layer_item = json!({
        "node": {
            "type": "box",
            "height": 60.0,
            "align": "stretch",
            "valign": "stretch",
            "child": {
                "type": "layer",
                "children": [
                    {
                        "align": "stretch",
                        "valign": "stretch",
                        "node": {
                            "type": "box",
                            "fill": {
                                "type": "linearGradient",
                                "start": { "x": 0.0, "y": 0.0 },
                                "end": { "x": 0.0, "y": 1.0 },
                                "stops": [
                                    { "offset": 0.0, "color": "bg" },
                                    { "offset": 1.0, "color": "surface" }
                                ]
                            }
                        }
                    },
                    {
                        "align": "end",
                        "valign": "start",
                        "inset": { "top": 4.0, "right": 6.0, "bottom": 0.0, "left": 0.0 },
                        "node": {
                            "type": "text",
                            "label": "corner-badge",
                            "textStyle": "body",
                            "runs": [{ "type": "text", "text": "NEW" }]
                        }
                    }
                ]
            }
        }
    });

    let list_item = json!({
        "node": {
            "type": "list",
            "textStyle": "body",
            "marker": { "type": "number", "start": 1, "suffix": "." },
            "indent": 18.0,
            "subIndent": 14.0,
            "itemGap": 2.0,
            "items": [
                {
                    "runs": [{ "type": "text", "text": "First item" }],
                    "children": [
                        { "runs": [] }
                    ]
                },
                {
                    "runs": [{ "type": "text", "text": "Second item" }]
                }
            ]
        }
    });

    let table_item = json!({
        "node": {
            "type": "table",
            "tableStyle": "financial",
            "columns": [
                { "width": { "type": "pt", "value": 80.0 }, "align": "start" },
                { "width": { "type": "pt", "value": 100.0 }, "align": "end" },
                { "width": { "type": "pt", "value": 100.0 }, "align": "end" }
            ],
            "headers": [
                {
                    "cells": [
                        { "runs": [{ "type": "text", "text": "Metric" }] },
                        { "runs": [{ "type": "text", "text": "FY24" }] },
                        { "runs": [{ "type": "text", "text": "FY25" }] }
                    ]
                }
            ],
            "rows": [
                {
                    "kind": "data",
                    "cells": [
                        { "runs": [{ "type": "text", "text": "Revenue from core enterprise subscriptions and services" }] },
                        { "runs": [{ "type": "text", "text": "$120M" }] },
                        { "runs": [{ "type": "text", "text": "$148M" }] }
                    ]
                },
                {
                    "kind": "total",
                    "cells": [
                        { "runs": [{ "type": "text", "text": "Total" }] },
                        { "runs": [{ "type": "text", "text": "$120M" }] },
                        { "runs": [{ "type": "text", "text": "$148M" }] }
                    ]
                }
            ]
        }
    });

    let images_row = json!({
        "node": {
            "type": "row",
            "gap": 8.0,
            "children": [
                {
                    "node": {
                        "type": "box",
                        "width": 60.0,
                        "height": 60.0,
                        "align": "stretch",
                        "valign": "stretch",
                        "child": {
                            "type": "image",
                            "key": "hero-jpg",
                            "fit": "cover"
                        }
                    }
                },
                {
                    "node": {
                        "type": "box",
                        "width": 60.0,
                        "height": 60.0,
                        "align": "stretch",
                        "valign": "stretch",
                        "child": {
                            "type": "image",
                            "key": "logo-png",
                            "fit": "contain"
                        }
                    }
                },
                {
                    "node": {
                        "type": "box",
                        "width": 60.0,
                        "height": 40.0,
                        "align": "stretch",
                        "valign": "stretch",
                        "child": {
                            "type": "image",
                            "key": "banner-webp",
                            "fit": "fill"
                        }
                    }
                }
            ]
        }
    });

    let spec = json!({
        "metadata": { "title": "   " },
        "defaultPageSize": { "width": 600.0, "height": 500.0 },
        "themes": standard_themes(),
        "defaultTheme": "light",
        "pages": [
            {
                "type": "page",
                "id": "primitives",
                "pageNumber": "ii",
                "bookmark": "All Primitives",
                "fill": {
                    "type": "linearGradient",
                    "start": { "x": 0.0, "y": 0.0 },
                    "end": { "x": 1.0, "y": 1.0 },
                    "stops": [
                        { "offset": 0.0, "color": "bg" },
                        { "offset": 1.0, "color": "surface" }
                    ]
                },
                "root": {
                    "type": "stack",
                    "gap": 10.0,
                    "justify": "start",
                    "align": "stretch",
                    "children": [
                        row_item,
                        layer_item,
                        list_item,
                        table_item,
                        images_row,
                        {
                            "node": {
                                "type": "rule",
                                "direction": "horizontal",
                                "weight": 0.5,
                                "color": "border",
                                "style": "dashed"
                            }
                        },
                        {
                            "node": {
                                "type": "box",
                                "width": 20.0,
                                "height": 24.0,
                                "align": "start",
                                "valign": "stretch",
                                "child": {
                                    "type": "rule",
                                    "direction": "vertical",
                                    "weight": 1.0,
                                    "color": "accent",
                                    "style": "dotted"
                                }
                            }
                        }
                    ]
                }
            },
            {
                "type": "page",
                "id": "sparse-grid-page",
                "root": {
                    "type": "grid",
                    "columns": [
                        { "type": "pt", "value": 100.0 },
                        { "type": "pt", "value": 100.0 }
                    ],
                    "colGap": 12.0,
                    "children": [
                        {
                            "col": 0,
                            "row": 1000,
                            "node": {
                                "type": "text",
                                "textStyle": "body",
                                "runs": [{ "type": "text", "text": "Sparse row" }]
                            }
                        }
                    ]
                }
            },
            {
                "type": "page",
                "id": "blank-page"
            }
        ]
    });

    let compiled = compile_value(&spec, &fonts, &images);
    assert!(
        compiled.diagnostics().is_empty(),
        "unexpected diagnostics: {:?}",
        compiled.diagnostics()
    );

    let md = compiled
        .to_markdown(MarkdownView::Layout, &MarkdownOptions::default())
        .unwrap();

    // Whitespace-only title falls back to `# Document`.
    assert!(md.starts_with("# Document\n"));
    // Page 1 heading includes id, custom number, bookmark, and gradient fill meta.
    assert!(md.contains("## Page 1 (`primitives`, number=\"ii\") — \"All Primitives\"\n"));
    assert!(md.contains("| Fill: gradient\n"));

    // Stack & row attributes + flex slot tag + horizontal & vertical slack on row.
    assert!(md.contains("- `stack` [0,0 600x500pt] | gap: 10pt | align: stretch | slack: +"));
    let row_line = md
        .lines()
        .find(|l| l.contains("`row`") && l.contains("justify: space-between"))
        .expect("expected space-between row line");
    assert!(row_line.contains("gap: 8pt | justify: space-between | valign: center"));
    assert!(
        row_line.contains("slack: +") && row_line.contains("pt v, +") && row_line.contains("pt h"),
        "expected both vertical and horizontal slack on row, got: {row_line}"
    );

    // Multi-line/quoted/escaped text preview stays strictly single-line and truncates at 48 Unicode scalar chars.
    let preview_line = md
        .lines()
        .find(|l| l.contains("[flex(1.5)] `text`"))
        .expect("expected flex(1.5) text line");
    assert!(
        preview_line
            .ends_with("| \"Line 1 Line 2 With \\\"quotes\\\" and \\\\slash\\\\ plus ext...\""),
        "unexpected preview formatting: {preview_line}"
    );

    // Layer count, gradient childless box, and corner badge without bogus slack.
    assert!(md.contains("`layer` ["));
    assert!(md.contains("| layers: 2\n"));
    assert!(md.contains("`box` [") && md.contains("| fill=gradient\n"));
    let badge_line = md
        .lines()
        .find(|l| l.contains("(`corner-badge`)"))
        .expect("expected corner-badge line");
    assert!(
        !badge_line.contains("slack:"),
        "layer child must not report bogus slack: {badge_line}"
    );

    // List: 3 flattened items (2 top-level + 1 empty nested), 3L total (empty item counts 1L).
    assert!(md.contains("`list` [") && md.contains("| number | 3 items, 3L\n"));

    // Table: financial, 3c x 3r (1h+2b), RLE cols `80pt, 2x100pt`, wrapped cell count.
    let table_line = md
        .lines()
        .find(|l| l.contains("`table`"))
        .expect("expected table line");
    assert!(
        table_line
            .contains("| financial | 3c x 3r (1h+2b) | cols: 80pt, 2x100pt | wrap: 1 cells (max ")
    );
    assert!(table_line.contains("L)"));

    // Images: JPEG cover cropped, PNG contain letterboxed, WebP fill.
    assert!(md.contains("| key=\"hero-jpg\" | JPEG 400x200 | fit=cover (cropped)"));
    assert!(md.contains("| key=\"logo-png\" | PNG 200x100 | fit=contain (draw 60x30pt)"));
    assert!(md.contains("| key=\"banner-webp\" | WebP 160x80 | fit=fill"));

    // Rules: horizontal dashed + vertical dotted.
    assert!(md.contains("| horizontal 0.5pt dashed\n"));
    assert!(md.contains("| vertical 1pt dotted\n"));

    // Sparse pinned implicit grid (`row: 1000`) emits `rows: r1000:14pt` and `[0,1000]` slot tag.
    assert!(md.contains("## Page 2 (`sparse-grid-page`)\n"));
    assert!(md.contains("| cols: 2x100pt | rows: r1000:14pt | colGap: 12pt\n"));
    assert!(md.contains("  - [0,1000] `text` [0,0 "));

    // Empty page renders `_(empty)_`.
    assert!(md.contains("## Page 3 (`blank-page`)\n"));
    assert!(md.ends_with("_(empty)_\n"));
}

#[cfg(feature = "svg")]
#[test]
fn svg_image_reports_svg_format_and_natural_viewbox_dimensions() {
    let fonts = default_latin_fonts();
    let mut images = ImageAssets::new();
    images.insert(
        "icon-svg",
        b"<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"24.5\" height=\"16\"><rect width=\"24.5\" height=\"16\" fill=\"#2563eb\"/></svg>"
            .as_slice(),
    );

    let spec = json!({
        "defaultPageSize": { "width": 200.0, "height": 100.0 },
        "themes": standard_themes(),
        "defaultTheme": "light",
        "pages": [{
            "type": "page",
            "root": {
                "type": "box",
                "width": 100.0,
                "height": 100.0,
                "align": "stretch",
                "valign": "stretch",
                "child": {
                    "type": "image",
                    "key": "icon-svg",
                    "fit": "contain"
                }
            }
        }]
    });

    let compiled = compile_value(&spec, &fonts, &images);
    let md = compiled
        .to_markdown(MarkdownView::Layout, &MarkdownOptions::default())
        .unwrap();
    assert!(md.contains("| key=\"icon-svg\" | SVG 24.5x16 | fit=contain (draw 100x65.3pt)"));
}

#[test]
fn empty_implicit_grid_and_all_list_marker_kinds_format_cleanly() {
    let fonts = default_latin_fonts();
    let images = ImageAssets::new();

    let spec = json!({
        "defaultPageSize": { "width": 300.0, "height": 300.0 },
        "themes": standard_themes(),
        "defaultTheme": "light",
        "pages": [{
            "type": "page",
            "pageNumber": "iv",
            "root": {
                "type": "stack",
                "children": [
                    {
                        "node": {
                            "type": "grid",
                            "columns": [{ "type": "pt", "value": 50.0 }],
                            "children": []
                        }
                    },
                    {
                        "node": {
                            "type": "list",
                            "textStyle": "body",
                            "marker": { "type": "disc", "size": 4.0 },
                            "indent": 12.0,
                            "subIndent": 12.0,
                            "items": [{ "runs": [{ "type": "text", "text": "a" }] }]
                        }
                    },
                    {
                        "node": {
                            "type": "list",
                            "textStyle": "body",
                            "marker": { "type": "square", "size": 4.0 },
                            "indent": 12.0,
                            "subIndent": 12.0,
                            "items": [{ "runs": [{ "type": "text", "text": "b" }] }]
                        }
                    },
                    {
                        "node": {
                            "type": "list",
                            "textStyle": "body",
                            "marker": { "type": "dash", "width": 6.0, "thickness": 1.0 },
                            "indent": 12.0,
                            "subIndent": 12.0,
                            "items": [{ "runs": [{ "type": "text", "text": "c" }] }]
                        }
                    },
                    {
                        "node": {
                            "type": "rule",
                            "direction": "horizontal",
                            "weight": 1.0,
                            "color": "ink"
                        }
                    }
                ]
            }
        }]
    });

    let compiled = compile_value(&spec, &fonts, &images);
    let md = compiled
        .to_markdown(MarkdownView::Layout, &MarkdownOptions::default())
        .unwrap();
    assert!(md.contains("## Page 1 (number=\"iv\")\n"));
    assert!(md.contains("| cols: 50pt | rows: 0\n"));
    assert!(md.contains("| disc | 1 items, 1L\n"));
    assert!(md.contains("| square | 1 items, 1L\n"));
    assert!(md.contains("| dash | 1 items, 1L\n"));
    assert!(md.contains("| horizontal 1pt\n"));
}

// ---------------------------------------------------------------------------
// Scenario 5: Page filtering, dedup, canonical order, empty allowlist & errors
// ---------------------------------------------------------------------------

#[test]
fn scenario_5_page_filtering_dedup_empty_allowlist_and_selector_validation() {
    let fonts = default_latin_fonts();
    let images = ImageAssets::new();

    let spec = json!({
        "metadata": { "title": "Three Page Deck" },
        "defaultPageSize": { "width": 200.0, "height": 200.0 },
        "themes": standard_themes(),
        "defaultTheme": "light",
        "pages": [
            {
                "type": "page",
                "id": "cover",
                "root": {
                    "type": "box",
                    "width": 250.0,
                    "height": 20.0
                }
            },
            {
                "type": "page",
                "id": "body",
                "root": {
                    "type": "text",
                    "textStyle": "body",
                    "runs": [{ "type": "text", "text": "Clean page 2" }]
                }
            },
            {
                "type": "page",
                "id": "appendix",
                "pageNumber": "A-1",
                "root": {
                    "type": "text",
                    "textStyle": "body",
                    "runs": [{ "type": "text", "text": "Appendix missing: 中" }]
                }
            }
        ]
    });

    let compiled = compile_value(&spec, &fonts, &images);
    assert_eq!(compiled.diagnostics().len(), 2);

    // 1. Reversed + duplicated selectors emit Page 1 then Page 3 once each in ascending physical order,
    // with whole-doc header counts and scoped `## Diagnostics`.
    let filtered = compiled
        .to_markdown(
            MarkdownView::Layout,
            &MarkdownOptions {
                pages: Some(vec![
                    PageSelector::Id("appendix".to_owned()),
                    PageSelector::Number(nz(1)),
                    PageSelector::Id("cover".to_owned()),
                ]),
                wrappers: WrapperDisplay::Collapsed,
            },
        )
        .unwrap();

    assert!(filtered.starts_with(
        "# Three Page Deck\nPages: 3 | Nodes: 3 | Errors: 2 | Warnings: 0 | Emit PDF: blocked\n"
    ));
    let p1_pos = filtered
        .find("## Page 1 (`cover`)")
        .expect("Page 1 must be present");
    let p3_pos = filtered
        .find("## Page 3 (`appendix`, number=\"A-1\")")
        .expect("Page 3 must be present");
    assert!(
        p1_pos < p3_pos,
        "pages must emit in ascending physical order"
    );
    assert_eq!(filtered.matches("## Page 1 (`cover`)").count(), 1);
    assert_eq!(
        filtered
            .matches("## Page 3 (`appendix`, number=\"A-1\")")
            .count(),
        1
    );
    assert!(!filtered.contains("## Page 2"));
    assert!(filtered.contains("## Diagnostics\n\n- [error] Page 1 (`cover`) `OVERFLOW`"));
    assert!(filtered.contains("- [error] Page 3 (`appendix`) `MISSING_GLYPH`"));

    // Filtering strictly to clean Page 2 keeps whole-doc header (`Errors: 2 | Emit PDF: blocked`)
    // while omitting `## Diagnostics` because page 2 has zero diagnostics.
    let body_only = compiled
        .to_markdown(
            MarkdownView::Layout,
            &MarkdownOptions {
                pages: Some(vec![PageSelector::Number(nz(2))]),
                wrappers: WrapperDisplay::Collapsed,
            },
        )
        .unwrap();
    assert!(
        body_only.contains("Pages: 3 | Nodes: 3 | Errors: 2 | Warnings: 0 | Emit PDF: blocked")
    );
    assert!(!body_only.contains("## Diagnostics"));
    assert!(body_only.contains("## Page 2 (`body`)"));

    // 2. Explicit empty allowlist `pages: Some([])` emits ONLY the 2-line document header.
    let empty_allowlist = compiled
        .to_markdown(
            MarkdownView::Layout,
            &MarkdownOptions {
                pages: Some(vec![]),
                wrappers: WrapperDisplay::Collapsed,
            },
        )
        .unwrap();
    assert_eq!(
        empty_allowlist,
        "# Three Page Deck\nPages: 3 | Nodes: 3 | Errors: 2 | Warnings: 0 | Emit PDF: blocked\n"
    );

    // 3. Invalid selectors fail fast with InvalidPageSelector and ast_path() == None.
    for bad in [
        PageSelector::Number(nz(4)),
        PageSelector::Id("missing".to_owned()),
        PageSelector::Id(String::new()),
    ] {
        let err = compiled
            .to_markdown(
                MarkdownView::Layout,
                &MarkdownOptions {
                    pages: Some(vec![bad]),
                    wrappers: WrapperDisplay::Collapsed,
                },
            )
            .unwrap_err();
        assert_eq!(err.code(), ErrorCode::InvalidPageSelector);
        assert_eq!(err.ast_path(), None);
        assert!(matches!(err, F10Error::InvalidPageSelector { .. }));
    }

    // 4. Serde deserialization rejects page 0, unknown fields, and unknown view/wrapper variants.
    assert!(serde_json::from_str::<MarkdownOptions>(r#"{"pages":[0]}"#).is_err());
    assert!(serde_json::from_str::<MarkdownOptions>(r#"{"pages":[-1]}"#).is_err());
    assert!(serde_json::from_str::<MarkdownOptions>(r#"{"extra":true}"#).is_err());
    assert!(serde_json::from_str::<MarkdownOptions>(r#"{"wrappers":"invalid"}"#).is_err());
    assert!(serde_json::from_str::<MarkdownView>(r#""unknown""#).is_err());

    let parsed: MarkdownOptions =
        serde_json::from_str(r#"{"pages":[1,"appendix"],"wrappers":"expanded"}"#).unwrap();
    assert_eq!(
        parsed,
        MarkdownOptions {
            pages: Some(vec![
                PageSelector::Number(nz(1)),
                PageSelector::Id("appendix".to_owned()),
            ]),
            wrappers: WrapperDisplay::Expanded,
        }
    );
    assert_eq!(
        serde_json::from_str::<MarkdownOptions>("{}").unwrap(),
        MarkdownOptions::default()
    );
    assert_eq!(
        serde_json::from_str::<MarkdownView>(r#""layout""#).unwrap(),
        MarkdownView::Layout
    );
}

// ---------------------------------------------------------------------------
// Scenario 6: Deterministic output, 1:1 diagnostics order & deduplicated badges
// ---------------------------------------------------------------------------

#[test]
fn scenario_6_determinism_canonical_diagnostics_order_and_deduplicated_badges() {
    let fonts_a = default_latin_fonts();
    let fonts_b = default_latin_fonts();
    let images = ImageAssets::new();

    // Text node triggering horizontal OVERFLOW (unbreakable long word) + vertical OVERFLOW + MISSING_GLYPH,
    // plus an OOB grid item to verify `[oob]` slot tag and `!GRID_OUT_OF_BOUNDS`.
    let spec = json!({
        "metadata": { "title": "Multi-Error Audit" },
        "defaultPageSize": { "width": 300.0, "height": 200.0 },
        "themes": standard_themes(),
        "defaultTheme": "light",
        "pages": [{
            "type": "page",
            "id": "broken",
            "root": {
                "type": "stack",
                "gap": 8.0,
                "children": [
                    {
                        "node": {
                            "type": "box",
                            "label": "tight-slot",
                            "width": 30.0,
                            "height": 10.0,
                            "child": {
                                "type": "text",
                                "label": "multi-diag-text",
                                "textStyle": "body",
                                "runs": [{
                                    "type": "text",
                                    "text": "Supercalifragilisticexpialidocious 中文\nSecondLine"
                                }]
                            }
                        }
                    },
                    {
                        "node": {
                            "type": "grid",
                            "columns": [{ "type": "pt", "value": 80.0 }],
                            "rows": [{ "type": "pt", "value": 30.0 }],
                            "children": [
                                {
                                    "col": 2,
                                    "row": 0,
                                    "node": {
                                        "type": "text",
                                        "label": "oob-text",
                                        "textStyle": "body",
                                        "runs": [{ "type": "text", "text": "OOB" }]
                                    }
                                }
                            ]
                        }
                    }
                ]
            }
        }]
    });

    let compiled_a = compile_value(&spec, &fonts_a, &images);
    let compiled_b = compile_value(&spec, &fonts_b, &images);

    // Must produce >= 2 OVERFLOW diagnostics + 1 MISSING_GLYPH on `multi-diag-text` + 1 GRID_OUT_OF_BOUNDS.
    let multi_diags: Vec<&Diagnostic> = compiled_a
        .diagnostics()
        .iter()
        .filter(|d| d.label.as_deref() == Some("multi-diag-text"))
        .collect();
    let overflow_count = multi_diags
        .iter()
        .filter(|d| d.code == DiagnosticCode::Overflow)
        .count();
    assert_eq!(
        overflow_count, 2,
        "expected both horizontal and vertical OVERFLOW diagnostics, got {multi_diags:?}"
    );
    assert!(
        multi_diags
            .iter()
            .any(|d| d.code == DiagnosticCode::MissingGlyph)
    );

    // Bit-for-bit determinism across independent compiles.
    assert_eq!(compiled_a.summary(), compiled_b.summary());
    let md_a = compiled_a
        .to_markdown(MarkdownView::Layout, &MarkdownOptions::default())
        .unwrap();
    let md_b = compiled_b
        .to_markdown(MarkdownView::Layout, &MarkdownOptions::default())
        .unwrap();
    assert_eq!(md_a, md_b);

    // `## Diagnostics` matches `compiled.diagnostics()` 1:1 in canonical order.
    let diag_section = md_a
        .split("## Diagnostics\n\n")
        .nth(1)
        .expect("expected ## Diagnostics section")
        .split("\n\n## Page")
        .next()
        .expect("expected page section after diagnostics");
    let diag_lines: Vec<&str> = diag_section.lines().collect();
    assert_eq!(diag_lines.len(), compiled_a.diagnostics().len());
    for (line, diag) in diag_lines.iter().zip(compiled_a.diagnostics()) {
        assert!(
            line.contains(&diag.message),
            "expected diagnostic line `{line}` to contain message `{}`",
            diag.message
        );
    }

    // Inline node badges deduplicate repeated OVERFLOW codes and include both h & v overflow excess.
    let text_line = md_a
        .lines()
        .find(|line| line.contains("`text` (`multi-diag-text`)"))
        .expect("expected multi-diag-text node line");
    assert!(
        text_line.contains("| overflow: +")
            && text_line.contains("pt h, +")
            && text_line.contains("pt v |"),
        "expected both horizontal and vertical overflow deltas, got: {text_line}"
    );
    assert!(
        text_line.contains("| !OVERFLOW, !MISSING_GLYPH |"),
        "expected deduplicated `!OVERFLOW, !MISSING_GLYPH` badges in canonical order, got: {text_line}"
    );
    assert_eq!(text_line.matches("!OVERFLOW").count(), 1);

    // OOB grid item renders `[oob]` slot tag and `!GRID_OUT_OF_BOUNDS`.
    let oob_line = md_a
        .lines()
        .find(|line| line.contains("`text` (`oob-text`)"))
        .expect("expected oob-text line");
    assert!(oob_line.contains("- [oob] `text` (`oob-text`)"));
    assert!(oob_line.contains("| !GRID_OUT_OF_BOUNDS |"));
}

#[test]
fn formatting_helpers_handle_rounding_neg_zero_rle_inline_normalization_and_unicode_truncation() {
    // Geometry number formatting: 1dp rounding, -0.0 normalization, trailing .0 stripping.
    assert_eq!(format_pt_f64(960.0), "960");
    assert_eq!(format_pt_f64(113.75), "113.8");
    assert_eq!(format_pt_f64(0.5), "0.5");
    assert_eq!(format_pt_f64(-0.0), "0");
    assert_eq!(format_pt_f64(-0.04), "0");
    assert_eq!(format_pt_f64(0.05), "0.1");
    assert_eq!(format_pt_f64(0.96), "1");
    assert_eq!(format_pt_f64(-12.34), "-12.3");

    // RLE compresses equal formatted pt values even when raw f32 differs by ULP (100/3).
    assert_eq!(format_rle_pts(&[pt(74.0); 12]), "12x74pt");
    assert_eq!(
        format_rle_pts(&[pt(240.0), pt(120.0), pt(120.0), pt(120.0), pt(120.0)]),
        "240pt, 4x120pt"
    );
    assert_eq!(
        format_rle_pts(&[pt(33.333_332), pt(33.333_332), pt(33.333_336)]),
        "3x33.3pt"
    );

    // Inline normalization converts \r\n, \r, \n, \t to single spaces.
    assert_eq!(normalize_inline("a\r\nb\rc\nd\te"), "a b c d e");

    // Text preview escapes \ and ", truncates strictly past 48 Unicode scalar chars.
    let exactly_48 = "a".repeat(48);
    assert_eq!(format_text_preview(&exactly_48), exactly_48);
    let len_49 = "a".repeat(49);
    assert_eq!(
        format_text_preview(&len_49),
        format!("{}...", "a".repeat(48))
    );

    let cjk_49 = "中".repeat(49);
    assert_eq!(
        format_text_preview(&cjk_49),
        format!("{}...", "中".repeat(48))
    );

    // Trailing quote/backslash right at char 48 escapes cleanly without splitting escape sequence.
    let with_quote_at_48 = format!("{}\"extra", "x".repeat(47));
    assert_eq!(
        format_text_preview(&with_quote_at_48),
        format!("{}\\\"...", "x".repeat(47))
    );
}

#[test]
fn slack_additive_partition_prevents_box_double_reporting_and_handles_row_and_stack_flex() {
    let fonts = default_latin_fonts();
    let images = ImageAssets::new();

    // Case 1: Labeled box { height: 100, valign: "stretch" } -> text (14pt):
    // slack: +86pt v ONLY on text (not on box).
    let case1_spec = json!({
        "defaultPageSize": { "width": 300.0, "height": 200.0 },
        "themes": standard_themes(),
        "defaultTheme": "light",
        "pages": [{
            "type": "page",
            "root": {
                "type": "box",
                "label": "stretched-card",
                "height": 100.0,
                "valign": "stretch",
                "child": {
                    "type": "text",
                    "label": "card-text",
                    "textStyle": "body",
                    "runs": [{ "type": "text", "text": "Hello" }]
                }
            }
        }]
    });
    let md1 = compile_value(&case1_spec, &fonts, &images)
        .to_markdown(MarkdownView::Layout, &MarkdownOptions::default())
        .unwrap();
    let box1 = md1
        .lines()
        .find(|l| l.contains("(`stretched-card`)"))
        .expect("expected stretched-card box");
    let text1 = md1
        .lines()
        .find(|l| l.contains("(`card-text`)"))
        .expect("expected card-text");
    assert!(
        !box1.contains("slack:"),
        "box must not double-report: {box1}"
    );
    assert!(
        text1.contains("| slack: +86pt v |"),
        "expected +86pt v on stretched text, got: {text1}"
    );

    // Case 2: Labeled box { height: 200 } (default valign: start) -> stack { justify: space-between }
    // with two 14pt text children -> stack fills 200pt, slack: +172pt v ONLY on stack (not on box).
    let case2_spec = json!({
        "defaultPageSize": { "width": 300.0, "height": 300.0 },
        "themes": standard_themes(),
        "defaultTheme": "light",
        "pages": [{
            "type": "page",
            "root": {
                "type": "box",
                "label": "outer-frame",
                "height": 200.0,
                "child": {
                    "type": "stack",
                    "label": "spaced-stack",
                    "justify": "space-between",
                    "children": [
                        {
                            "node": {
                                "type": "text",
                                "textStyle": "body",
                                "runs": [{ "type": "text", "text": "Top" }]
                            }
                        },
                        {
                            "node": {
                                "type": "text",
                                "textStyle": "body",
                                "runs": [{ "type": "text", "text": "Bottom" }]
                            }
                        }
                    ]
                }
            }
        }]
    });
    let md2 = compile_value(&case2_spec, &fonts, &images)
        .to_markdown(MarkdownView::Layout, &MarkdownOptions::default())
        .unwrap();
    let box2 = md2
        .lines()
        .find(|l| l.contains("(`outer-frame`)"))
        .expect("expected outer-frame");
    let stack2 = md2
        .lines()
        .find(|l| l.contains("(`spaced-stack`)"))
        .expect("expected spaced-stack");
    assert!(
        !box2.contains("slack:"),
        "box must not double-report: {box2}"
    );
    assert!(
        stack2.contains("| slack: +172pt v"),
        "expected +172pt v on stack, got: {stack2}"
    );

    // Case 3: WrapperDisplay::Expanded on nested valign: "stretch" wrapper boxes
    // (960x540, padding: 36 -> padding: 10 -> text 14pt) -> +434pt v ONCE (on text only).
    let case3_spec = json!({
        "defaultPageSize": { "width": 960.0, "height": 540.0 },
        "themes": standard_themes(),
        "defaultTheme": "light",
        "pages": [{
            "type": "page",
            "root": {
                "type": "box",
                "padding": { "top": 36.0, "right": 36.0, "bottom": 36.0, "left": 36.0 },
                "align": "stretch",
                "valign": "stretch",
                "child": {
                    "type": "box",
                    "padding": { "top": 10.0, "right": 10.0, "bottom": 10.0, "left": 10.0 },
                    "align": "stretch",
                    "valign": "stretch",
                    "child": {
                        "type": "text",
                        "textStyle": "body",
                        "runs": [{ "type": "text", "text": "Nested stretch" }]
                    }
                }
            }
        }]
    });
    let md3 = compile_value(&case3_spec, &fonts, &images)
        .to_markdown(
            MarkdownView::Layout,
            &MarkdownOptions {
                pages: None,
                wrappers: WrapperDisplay::Expanded,
            },
        )
        .unwrap();
    assert_eq!(
        md3.matches("slack: +434pt v").count(),
        1,
        "expected +434pt v emitted exactly once, got:\n{md3}"
    );
    for box_line in md3.lines().filter(|l| l.contains("`box`")) {
        assert!(
            !box_line.contains("slack:"),
            "stretched wrapper box must not emit slack: {box_line}"
        );
    }
    let text3 = md3
        .lines()
        .find(|l| l.contains("`text`"))
        .expect("expected text line");
    assert!(text3.contains("| slack: +434pt v |"));

    // Case 4: Default WrapperDisplay::Collapsed on labeled box { height: 200, valign: "stretch" }
    // -> unlabeled box { padding: 10 } -> text (14pt) -> +166pt v ONCE on promoted text.
    let case4_spec = json!({
        "defaultPageSize": { "width": 300.0, "height": 300.0 },
        "themes": standard_themes(),
        "defaultTheme": "light",
        "pages": [{
            "type": "page",
            "root": {
                "type": "box",
                "label": "labeled-outer",
                "height": 200.0,
                "valign": "stretch",
                "child": {
                    "type": "box",
                    "padding": { "top": 10.0, "right": 10.0, "bottom": 10.0, "left": 10.0 },
                    "child": {
                        "type": "text",
                        "label": "promoted-text",
                        "textStyle": "body",
                        "runs": [{ "type": "text", "text": "Promoted" }]
                    }
                }
            }
        }]
    });
    let md4 = compile_value(&case4_spec, &fonts, &images)
        .to_markdown(MarkdownView::Layout, &MarkdownOptions::default())
        .unwrap();
    let box4 = md4
        .lines()
        .find(|l| l.contains("(`labeled-outer`)"))
        .expect("expected labeled-outer");
    let text4 = md4
        .lines()
        .find(|l| l.contains("(`promoted-text`)"))
        .expect("expected promoted-text");
    assert!(
        !box4.contains("slack:"),
        "outer stretched box must not report slack: {box4}"
    );
    assert!(
        text4.contains("| slack: +166pt v |"),
        "expected +166pt v on promoted text, got: {text4}"
    );
    assert_eq!(md4.matches("slack:").count(), 1);

    // Case 5: Labeled box { height: 200, valign: "stretch" } -> row (20pt) emits +180pt v ONCE on row;
    // labeled box { height: 200, valign: "start" } -> row (20pt) emits +180pt v ONCE on box.
    let case5_spec = json!({
        "defaultPageSize": { "width": 300.0, "height": 500.0 },
        "themes": standard_themes(),
        "defaultTheme": "light",
        "pages": [{
            "type": "page",
            "root": {
                "type": "stack",
                "children": [
                    {
                        "node": {
                            "type": "box",
                            "label": "row-box-stretch",
                            "height": 200.0,
                            "valign": "stretch",
                            "child": {
                                "type": "row",
                                "label": "stretched-row",
                                "children": [
                                    { "node": { "type": "box", "width": 40.0, "height": 20.0 } }
                                ]
                            }
                        }
                    },
                    {
                        "node": {
                            "type": "box",
                            "label": "row-box-start",
                            "height": 200.0,
                            "valign": "start",
                            "child": {
                                "type": "row",
                                "label": "auto-row",
                                "children": [
                                    { "node": { "type": "box", "width": 40.0, "height": 20.0 } }
                                ]
                            }
                        }
                    }
                ]
            }
        }]
    });
    let md5 = compile_value(&case5_spec, &fonts, &images)
        .to_markdown(MarkdownView::Layout, &MarkdownOptions::default())
        .unwrap();
    let rbox_stretch = md5
        .lines()
        .find(|l| l.contains("(`row-box-stretch`)"))
        .expect("expected row-box-stretch");
    let row_stretch = md5
        .lines()
        .find(|l| l.contains("(`stretched-row`)"))
        .expect("expected stretched-row");
    assert!(
        !rbox_stretch.contains("slack:"),
        "stretched parent box must not report row slack: {rbox_stretch}"
    );
    assert!(
        row_stretch.contains("slack: +180pt v"),
        "expected +180pt v on stretched row, got: {row_stretch}"
    );

    let rbox_start = md5
        .lines()
        .find(|l| l.contains("(`row-box-start`)"))
        .expect("expected row-box-start");
    let row_auto = md5
        .lines()
        .find(|l| l.contains("(`auto-row`)"))
        .expect("expected auto-row");
    assert!(
        rbox_start.contains("| slack: +180pt v"),
        "expected +180pt v on start-aligned parent box, got: {rbox_start}"
    );
    assert!(
        !row_auto.contains("pt v"),
        "auto-height row under start-aligned box must not emit vertical slack: {row_auto}"
    );

    // Case 6: Nested rendered boxes with partial heights -> exact additive partition (+100pt v, +86pt v, none).
    let case6_spec = json!({
        "defaultPageSize": { "width": 300.0, "height": 300.0 },
        "themes": standard_themes(),
        "defaultTheme": "light",
        "pages": [{
            "type": "page",
            "root": {
                "type": "box",
                "label": "outer-200",
                "height": 200.0,
                "valign": "start",
                "child": {
                    "type": "box",
                    "label": "inner-100",
                    "height": 100.0,
                    "valign": "start",
                    "child": {
                        "type": "text",
                        "label": "leaf-14",
                        "textStyle": "body",
                        "runs": [{ "type": "text", "text": "Additive" }]
                    }
                }
            }
        }]
    });
    let md6 = compile_value(&case6_spec, &fonts, &images)
        .to_markdown(MarkdownView::Layout, &MarkdownOptions::default())
        .unwrap();
    let outer6 = md6
        .lines()
        .find(|l| l.contains("(`outer-200`)"))
        .expect("expected outer-200");
    let inner6 = md6
        .lines()
        .find(|l| l.contains("(`inner-100`)"))
        .expect("expected inner-100");
    let leaf6 = md6
        .lines()
        .find(|l| l.contains("(`leaf-14`)"))
        .expect("expected leaf-14");
    assert!(outer6.contains("| slack: +100pt v"), "outer6: {outer6}");
    assert!(inner6.contains("| slack: +86pt v"), "inner6: {inner6}");
    assert!(!leaf6.contains("slack:"), "leaf6: {leaf6}");

    // Stack aggregate vertical slack + childless spring + non-spacer [flex] per-slot slack.
    let stack_flex_spec = json!({
        "defaultPageSize": { "width": 300.0, "height": 200.0 },
        "themes": standard_themes(),
        "defaultTheme": "light",
        "pages": [{
            "type": "page",
            "root": {
                "type": "stack",
                "label": "agg-stack",
                "children": [
                    {
                        "node": {
                            "type": "text",
                            "label": "auto-hdr",
                            "textStyle": "body",
                            "runs": [{ "type": "text", "text": "Header" }]
                        }
                    },
                    {
                        "size": { "type": "flex", "weight": 1.0 },
                        "node": { "type": "box", "label": "spring" }
                    },
                    {
                        "size": { "type": "flex", "weight": 1.0 },
                        "node": {
                            "type": "text",
                            "label": "flex-body",
                            "textStyle": "body",
                            "runs": [{ "type": "text", "text": "Body" }]
                        }
                    }
                ]
            }
        }]
    });
    let md_stack = compile_value(&stack_flex_spec, &fonts, &images)
        .to_markdown(MarkdownView::Layout, &MarkdownOptions::default())
        .unwrap();
    let agg_line = md_stack
        .lines()
        .find(|l| l.contains("(`agg-stack`)"))
        .expect("expected agg-stack");
    let spring_line = md_stack
        .lines()
        .find(|l| l.contains("(`spring`)"))
        .expect("expected spring");
    let flex_body_line = md_stack
        .lines()
        .find(|l| l.contains("(`flex-body`)"))
        .expect("expected flex-body");
    assert!(
        agg_line.contains("| slack: +172pt v"),
        "expected aggregate +172pt v on stack, got: {agg_line}"
    );
    assert!(
        !spring_line.contains("slack:"),
        "childless spring must not emit slack: {spring_line}"
    );
    assert!(
        flex_body_line.contains("[flex(1)] `text` (`flex-body`)")
            && flex_body_line.contains("| slack: +79pt v |"),
        "expected per-slot +79pt v on [flex(1)] text, got: {flex_body_line}"
    );

    // Case 7: Nested shrink-wrapped boxes inside a 390pt `start`-aligned grid cell conserve exact
    // vertical slack (+346pt v = 390 - 20 - 10 - 14) across Collapsed, Expanded, and labeled inner
    // box, while an explicitly sized box (`height: 100`) caps slack strictly to its own `inner_rect`.
    let case7_spec = json!({
        "defaultPageSize": { "width": 500.0, "height": 390.0 },
        "themes": standard_themes(),
        "defaultTheme": "light",
        "pages": [{
            "type": "page",
            "root": {
                "type": "grid",
                "columns": [
                    { "type": "pt", "value": 250.0 },
                    { "type": "pt", "value": 250.0 }
                ],
                "rows": [{ "type": "pt", "value": 390.0 }],
                "align": "start",
                "valign": "start",
                "children": [
                    {
                        "col": 0,
                        "row": 0,
                        "node": {
                            "type": "box",
                            "padding": { "top": 10.0, "right": 10.0, "bottom": 10.0, "left": 10.0 },
                            "child": {
                                "type": "box",
                                "label": "nested-card",
                                "padding": { "top": 5.0, "right": 5.0, "bottom": 5.0, "left": 5.0 },
                                "child": {
                                    "type": "text",
                                    "label": "nested-leaf",
                                    "textStyle": "body",
                                    "runs": [{ "type": "text", "text": "Nested" }]
                                }
                            }
                        }
                    },
                    {
                        "col": 1,
                        "row": 0,
                        "node": {
                            "type": "box",
                            "label": "fixed-card",
                            "height": 100.0,
                            "padding": { "top": 10.0, "right": 10.0, "bottom": 10.0, "left": 10.0 },
                            "child": {
                                "type": "text",
                                "label": "fixed-leaf",
                                "textStyle": "body",
                                "runs": [{ "type": "text", "text": "Fixed" }]
                            }
                        }
                    }
                ]
            }
        }]
    });
    let compiled7 = compile_value(&case7_spec, &fonts, &images);
    let md7_collapsed = compiled7
        .to_markdown(MarkdownView::Layout, &MarkdownOptions::default())
        .unwrap();
    let nested_card_c = md7_collapsed
        .lines()
        .find(|l| l.contains("(`nested-card`)"))
        .expect("expected nested-card");
    let nested_leaf_c = md7_collapsed
        .lines()
        .find(|l| l.contains("(`nested-leaf`)"))
        .expect("expected nested-leaf");
    let fixed_card_c = md7_collapsed
        .lines()
        .find(|l| l.contains("(`fixed-card`)"))
        .expect("expected fixed-card");
    assert!(
        nested_card_c.contains("[0,0] `box` (`nested-card`)")
            && nested_card_c.contains("| slack: +346pt v"),
        "collapsed outer box must carry slot slack onto labeled inner box: {nested_card_c}"
    );
    assert!(
        !nested_leaf_c.contains("slack:"),
        "nested leaf must not double-report slack: {nested_leaf_c}"
    );
    assert!(
        fixed_card_c.contains("| slack: +66pt v"),
        "explicitly sized box must cap slack to its own inner_rect (80 - 14 = 66pt): {fixed_card_c}"
    );

    let md7_expanded = compiled7
        .to_markdown(
            MarkdownView::Layout,
            &MarkdownOptions {
                pages: None,
                wrappers: WrapperDisplay::Expanded,
            },
        )
        .unwrap();
    let outer_box_e = md7_expanded
        .lines()
        .find(|l| l.contains("[0,0] `box`"))
        .expect("expected expanded [0,0] outer box");
    let nested_card_e = md7_expanded
        .lines()
        .find(|l| l.contains("(`nested-card`)"))
        .expect("expected expanded nested-card");
    assert!(
        outer_box_e.contains("| slack: +346pt v"),
        "expanded outer shrink-wrapped box must report exact +346pt v: {outer_box_e}"
    );
    assert!(
        !nested_card_e.contains("slack:"),
        "expanded inner shrink-wrapped box must not double-report slack: {nested_card_e}"
    );
    assert_eq!(md7_expanded.matches("slack: +346pt v").count(), 1);
}

#[test]
fn collapsed_box_with_max_width_caps_carried_horizontal_avail() {
    let fonts = default_latin_fonts();
    let images = ImageAssets::new();

    // Case 1: 600x400 page -> unlabeled box { maxWidth: 200, padding: 10, align: "stretch" }
    // -> row (180x20pt) -> vertical slack +360pt v and ZERO horizontal slack (no bogus +400pt h).
    let case1 = json!({
        "defaultPageSize": { "width": 600.0, "height": 400.0 },
        "themes": standard_themes(),
        "defaultTheme": "light",
        "pages": [{
            "type": "page",
            "root": {
                "type": "box",
                "maxWidth": 200.0,
                "padding": { "top": 10.0, "right": 10.0, "bottom": 10.0, "left": 10.0 },
                "align": "stretch",
                "child": {
                    "type": "row",
                    "label": "capped-page-row",
                    "children": [
                        { "node": { "type": "box", "width": 180.0, "height": 20.0 } }
                    ]
                }
            }
        }]
    });
    let md1 = compile_value(&case1, &fonts, &images)
        .to_markdown(MarkdownView::Layout, &MarkdownOptions::default())
        .unwrap();
    let row1 = md1
        .lines()
        .find(|l| l.contains("(`capped-page-row`)"))
        .expect("expected capped-page-row");
    assert!(
        row1.contains("| slack: +360pt v") && !row1.contains("pt h"),
        "expected +360pt v and zero horizontal slack, got: {row1}"
    );

    // Case 2: 444x390 grid cell (align: start) -> unlabeled box { maxWidth: 200, padding: 10 }
    // -> row (100x20pt) -> +350pt v and +80pt h (NOT +324pt h).
    let case2 = json!({
        "defaultPageSize": { "width": 444.0, "height": 390.0 },
        "themes": standard_themes(),
        "defaultTheme": "light",
        "pages": [{
            "type": "page",
            "root": {
                "type": "grid",
                "columns": [{ "type": "pt", "value": 444.0 }],
                "rows": [{ "type": "pt", "value": 390.0 }],
                "align": "start",
                "valign": "start",
                "children": [{
                    "col": 0,
                    "row": 0,
                    "node": {
                        "type": "box",
                        "maxWidth": 200.0,
                        "padding": { "top": 10.0, "right": 10.0, "bottom": 10.0, "left": 10.0 },
                        "child": {
                            "type": "row",
                            "label": "capped-cell-row",
                            "children": [
                                { "node": { "type": "box", "width": 100.0, "height": 20.0 } }
                            ]
                        }
                    }
                }]
            }
        }]
    });
    let md2 = compile_value(&case2, &fonts, &images)
        .to_markdown(MarkdownView::Layout, &MarkdownOptions::default())
        .unwrap();
    let row2 = md2
        .lines()
        .find(|l| l.contains("(`capped-cell-row`)"))
        .expect("expected capped-cell-row");
    assert!(
        row2.contains("| slack: +350pt v, +80pt h"),
        "expected +350pt v, +80pt h (capped by maxWidth: 200), got: {row2}"
    );

    // Case 3: 100x400 grid cell (align: start) -> unlabeled box { maxWidth: 200, padding: 10 }
    // -> row (50x20pt) -> caps to cell width (100 - 20 - 50 = +30pt h, +360pt v).
    let case3 = json!({
        "defaultPageSize": { "width": 100.0, "height": 400.0 },
        "themes": standard_themes(),
        "defaultTheme": "light",
        "pages": [{
            "type": "page",
            "root": {
                "type": "grid",
                "columns": [{ "type": "pt", "value": 100.0 }],
                "rows": [{ "type": "pt", "value": 400.0 }],
                "align": "start",
                "valign": "start",
                "children": [{
                    "col": 0,
                    "row": 0,
                    "node": {
                        "type": "box",
                        "maxWidth": 200.0,
                        "padding": { "top": 10.0, "right": 10.0, "bottom": 10.0, "left": 10.0 },
                        "child": {
                            "type": "row",
                            "label": "narrow-cell-row",
                            "children": [
                                { "node": { "type": "box", "width": 50.0, "height": 20.0 } }
                            ]
                        }
                    }
                }]
            }
        }]
    });
    let md3 = compile_value(&case3, &fonts, &images)
        .to_markdown(MarkdownView::Layout, &MarkdownOptions::default())
        .unwrap();
    let row3 = md3
        .lines()
        .find(|l| l.contains("(`narrow-cell-row`)"))
        .expect("expected narrow-cell-row");
    assert!(
        row3.contains("| slack: +360pt v, +30pt h"),
        "expected +360pt v, +30pt h (bounded by cell width 100), got: {row3}"
    );
}

#[test]
fn painted_childless_box_content_size_slack_stretch_nesting_and_overflow() {
    let fonts = default_latin_fonts();
    let images = ImageAssets::new();
    let partial_bar = json!({
        "type": "box",
        "width": 338.0,
        "height": 5.5,
        "align": "stretch",
        "valign": "stretch",
        "child": {
            "type": "row",
            "label": "partial-bar",
            "valign": "stretch",
            "children": [
                {
                    "size": { "type": "flex", "weight": 58.0 },
                    "node": { "type": "box", "fill": { "type": "solid", "color": "accent" } }
                },
                {
                    "size": { "type": "flex", "weight": 42.0 },
                    "node": { "type": "box" }
                }
            ]
        }
    });
    let full_bar = json!({
        "type": "box",
        "width": 338.0,
        "height": 5.5,
        "align": "stretch",
        "valign": "stretch",
        "child": {
            "type": "row",
            "label": "full-bar-fill-stroke",
            "valign": "stretch",
            "children": [
                {
                    "size": { "type": "flex", "weight": 58.0 },
                    "node": { "type": "box", "fill": { "type": "solid", "color": "accent" } }
                },
                {
                    "size": { "type": "flex", "weight": 42.0 },
                    "node": {
                        "type": "box",
                        "stroke": {
                            "top": { "weight": 0.5, "color": "border", "style": "solid" },
                            "right": { "weight": 0.5, "color": "border", "style": "solid" },
                            "bottom": { "weight": 0.5, "color": "border", "style": "solid" },
                            "left": { "weight": 0.5, "color": "border", "style": "solid" }
                        }
                    }
                }
            ]
        }
    });
    let auto_stretch_row = json!({
        "type": "row",
        "label": "auto-stretch-row",
        "valign": "stretch",
        "children": [
            {
                "node": {
                    "type": "box",
                    "label": "stretched-fill-box",
                    "width": 10.0,
                    "fill": { "type": "solid", "color": "accent" }
                }
            },
            {
                "node": {
                    "type": "box",
                    "label": "stretched-stroke-box",
                    "width": 10.0,
                    "stroke": {
                        "left": { "weight": 1.0, "color": "border", "style": "solid" }
                    }
                }
            },
            { "node": { "type": "box", "width": 20.0, "height": 24.0 } }
        ]
    });
    let auto_stretch_stack = json!({
        "type": "stack",
        "label": "auto-stretch-stack",
        "align": "stretch",
        "children": [
            {
                "node": {
                    "type": "box",
                    "label": "h-stretched-fill-box",
                    "height": 4.0,
                    "fill": { "type": "solid", "color": "accent" }
                }
            },
            { "node": { "type": "box", "width": 120.0, "height": 4.0 } }
        ]
    });
    let nested_bar = json!({
        "type": "box",
        "width": 200.0,
        "height": 40.0,
        "align": "stretch",
        "valign": "stretch",
        "child": {
            "type": "stack",
            "label": "nested-bar-stack",
            "align": "stretch",
            "children": [
                {
                    "size": { "type": "flex", "weight": 1.0 },
                    "node": {
                        "type": "row",
                        "valign": "stretch",
                        "children": [
                            {
                                "size": { "type": "flex", "weight": 1.0 },
                                "node": {
                                    "type": "box",
                                    "fill": { "type": "solid", "color": "accent" }
                                }
                            }
                        ]
                    }
                },
                {
                    "size": { "type": "flex", "weight": 1.0 },
                    "node": { "type": "box" }
                }
            ]
        }
    });
    let spring_box = json!({
        "type": "box",
        "width": 100.0,
        "height": 30.0,
        "align": "stretch",
        "valign": "stretch",
        "child": {
            "type": "stack",
            "label": "spring-stack",
            "children": [
                {
                    "size": { "type": "flex", "weight": 1.0 },
                    "node": { "type": "box", "label": "empty-spring" }
                }
            ]
        }
    });
    let childed_box = json!({
        "type": "box",
        "label": "childed-box",
        "width": 100.0,
        "height": 30.0,
        "fill": { "type": "solid", "color": "surface" },
        "child": { "type": "box", "width": 40.0, "height": 10.0 }
    });
    let spec = json!({
        "defaultPageSize": { "width": 400.0, "height": 200.0 },
        "themes": standard_themes(),
        "defaultTheme": "light",
        "pages": [
            {
                "type": "page",
                "id": "p-bars",
                "root": {
                    "type": "stack",
                    "gap": 4.0,
                    "children": [
                        { "node": partial_bar },
                        { "node": full_bar },
                        { "node": auto_stretch_row },
                        { "node": auto_stretch_stack },
                        { "node": nested_bar },
                        { "node": spring_box },
                        { "node": childed_box }
                    ]
                }
            },
            {
                "type": "page",
                "id": "p-ov-empty",
                "root": {
                    "type": "row",
                    "label": "ov-row",
                    "children": [
                        {
                            "node": {
                                "type": "box",
                                "label": "ov-painted-box",
                                "width": 20.0,
                                "height": 10.0,
                                "padding": { "top": 0.0, "right": 15.0, "bottom": 0.0, "left": 15.0 },
                                "fill": { "type": "solid", "color": "accent" }
                            }
                        },
                        {
                            "node": {
                                "type": "box",
                                "label": "ov-stroked-box",
                                "width": 20.0,
                                "height": 10.0,
                                "padding": { "top": 0.0, "right": 10.0, "bottom": 0.0, "left": 10.0 },
                                "stroke": {
                                    "left": { "weight": 3.0, "color": "border", "style": "solid" },
                                    "right": { "weight": 3.0, "color": "border", "style": "solid" }
                                }
                            }
                        }
                    ]
                }
            }
        ]
    });

    let compiled = compile_value(&spec, &fonts, &images);
    let md = compiled
        .to_markdown(MarkdownView::Layout, &MarkdownOptions::default())
        .unwrap();

    let line_for = |label: &str| -> &str {
        md.lines()
            .find(|line| line.contains(&format!("(`{label}`) [")))
            .unwrap_or_else(|| panic!("missing line for `{label}` in:\n{md}"))
    };
    let laid_out_by_label = |label: &str| {
        let node = compiled
            .doc()
            .nodes()
            .iter()
            .find(|n| n.label.as_deref() == Some(label))
            .unwrap();
        compiled.layout().node(node.id).unwrap()
    };

    // Scenario 3: partial-fill bar reports +142pt h with no vertical slack.
    let partial_lo = laid_out_by_label("partial-bar");
    assert!((partial_lo.content_size.width().get() - 196.04).abs() < 0.05);
    assert_eq!(partial_lo.content_size.height(), pt(5.5));
    let partial_line = line_for("partial-bar");
    assert!(
        partial_line.contains("| slack: +142pt h") && !partial_line.contains("pt v"),
        "unexpected partial-bar line: {partial_line}"
    );

    // Fully painted bar (fill + stroke) emits no slack.
    let full_line = line_for("full-bar-fill-stroke");
    assert!(
        !full_line.contains("| slack:"),
        "unexpected slack on fully painted bar: {full_line}"
    );

    // Auto-cross stretched childless filled/stroked boxes update content_size.
    assert_eq!(
        laid_out_by_label("stretched-fill-box")
            .content_size
            .height(),
        pt(24.0)
    );
    assert_eq!(
        laid_out_by_label("stretched-stroke-box")
            .content_size
            .height(),
        pt(24.0)
    );
    assert_eq!(
        laid_out_by_label("h-stretched-fill-box")
            .content_size
            .width(),
        pt(120.0)
    );

    // Nested stack -> row -> flex(1, box({ fill })) propagates occupied height transitively.
    let nested_line = line_for("nested-bar-stack");
    assert!(
        nested_line.contains("| slack: +20pt v"),
        "expected +20pt v slack on nested-bar-stack, got: {nested_line}"
    );

    // Unpainted spring stays 0x0 and childed box keeps vertical slack unchanged.
    assert_eq!(laid_out_by_label("empty-spring").content_size, Size::ZERO);
    assert!(line_for("spring-stack").contains("| slack: +30pt v"));
    assert!(line_for("childed-box").contains("| slack: +20pt v"));

    // Scenario 4: overflowing empty painted/stroked box keeps content_size == insets and exact overflow.
    assert_eq!(
        laid_out_by_label("ov-painted-box").content_size.width(),
        pt(30.0)
    );
    assert_eq!(
        laid_out_by_label("ov-stroked-box").content_size.width(),
        pt(26.0)
    );
    assert!(line_for("ov-painted-box").contains("| overflow: +10pt h"));
    assert!(!line_for("ov-painted-box").contains("| slack:"));
    assert!(line_for("ov-stroked-box").contains("| overflow: +6pt h"));
    assert!(!line_for("ov-stroked-box").contains("| slack:"));
    let ov_msgs: Vec<(&str, &str)> = compiled
        .diagnostics()
        .iter()
        .map(|d| (d.label.as_deref().unwrap_or(""), d.message.as_str()))
        .collect();
    assert_eq!(
        ov_msgs,
        vec![
            ("ov-painted-box", "horizontal overflow by +10pt"),
            ("ov-stroked-box", "horizontal overflow by +6pt"),
        ]
    );
}

#[test]
fn scenarios_6_and_7_diagnostic_ancestor_label_resolution_and_markdown_precedence() {
    let fonts = default_latin_fonts();
    let images = ImageAssets::new();
    let mut themes = standard_themes();
    themes["light"]["chart"] = json!({
        "fontRole": "sans",
        "series": ["accent", "#10b981"],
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

    let spec = json!({
        "metadata": { "title": "Ancestor Labels" },
        "defaultPageSize": { "width": 400.0, "height": 300.0 },
        "themes": themes,
        "defaultTheme": "light",
        "pages": [
            {
                "type": "page",
                "id": "p-nested",
                "root": {
                    "type": "stack",
                    "children": [
                        // 1. box(outer) -> box() -> stack() -> overflowing unlabeled child + labeled child
                        {
                            "node": {
                                "type": "box",
                                "label": "outer",
                                "width": 120.0,
                                "height": 10.0,
                                "child": {
                                    "type": "box",
                                    "child": {
                                        "type": "stack",
                                        "children": [
                                            { "node": { "type": "box", "height": 18.0 } },
                                            { "node": { "type": "box", "label": "self-lbl", "width": 140.0, "height": 2.0 } }
                                        ]
                                    }
                                }
                            }
                        },
                        // 2. outer -> inner -> unlabeled overflowing child (nearest ancestor wins)
                        {
                            "node": {
                                "type": "box",
                                "label": "outer-2",
                                "width": 120.0,
                                "height": 10.0,
                                "child": {
                                    "type": "box",
                                    "label": "inner",
                                    "child": { "type": "box", "width": 150.0, "height": 4.0 }
                                }
                            }
                        },
                        // 3. No labeled ancestor at all
                        {
                            "node": {
                                "type": "box",
                                "width": 40.0,
                                "height": 10.0,
                                "padding": { "top": 0.0, "right": 30.0, "bottom": 0.0, "left": 30.0 }
                            }
                        },
                        // 4. Stroke-isolated themed module shape: outer labeled box -> inner themed box -> overflowing stack
                        {
                            "node": {
                                "type": "box",
                                "label": "mod",
                                "width": 120.0,
                                "height": 12.0,
                                "stroke": {
                                    "right": { "weight": 0.5, "color": "border", "style": "solid" }
                                },
                                "child": {
                                    "type": "box",
                                    "theme": "dark",
                                    "fill": { "type": "solid", "color": "bg" },
                                    "child": {
                                        "type": "stack",
                                        "children": [
                                            { "node": { "type": "box", "height": 25.0 } }
                                        ]
                                    }
                                }
                            }
                        },
                        // 5. Failing unlabeled table + failing unlabeled chart (CHART_TOO_SMALL) inside labeled ancestors
                        {
                            "node": {
                                "type": "box",
                                "label": "table-host",
                                "width": 40.0,
                                "height": 40.0,
                                "child": {
                                    "type": "table",
                                    "tableStyle": "financial",
                                    "columns": [
                                        { "width": { "type": "pt", "value": 80.0 } }
                                    ],
                                    "rows": [
                                        { "kind": "data", "cells": [{ "runs": [{ "type": "text", "text": "Wide" }] }] }
                                    ]
                                }
                            }
                        },
                        {
                            "node": {
                                "type": "box",
                                "label": "chart-host",
                                "width": 40.0,
                                "height": 30.0,
                                "child": {
                                    "type": "chart",
                                    "spec": {
                                        "type": "timelineBars",
                                        "categories": ["Q1", "Q2"],
                                        "values": [10.0, 20.0]
                                    }
                                }
                            }
                        },
                        // 6. Labeled failing table & labeled failing chart inside labeled ancestors omit ancestor_label
                        {
                            "node": {
                                "type": "box",
                                "label": "table-host-2",
                                "width": 40.0,
                                "height": 40.0,
                                "child": {
                                    "type": "table",
                                    "label": "own-table",
                                    "tableStyle": "financial",
                                    "columns": [
                                        { "width": { "type": "pt", "value": 80.0 } }
                                    ],
                                    "rows": [
                                        { "kind": "data", "cells": [{ "runs": [{ "type": "text", "text": "Wide" }] }] }
                                    ]
                                }
                            }
                        },
                        {
                            "node": {
                                "type": "box",
                                "label": "chart-host-2",
                                "width": 40.0,
                                "height": 30.0,
                                "child": {
                                    "type": "chart",
                                    "label": "own-chart",
                                    "spec": {
                                        "type": "timelineBars",
                                        "categories": ["Q1", "Q2"],
                                        "values": [10.0, 20.0]
                                    }
                                }
                            }
                        }
                    ]
                }
            }
        ]
    });

    let compiled = compile_value(&spec, &fonts, &images);
    let diags = compiled.diagnostics();

    // Every compiler-emitted diagnostic maintains mutual exclusivity between label and ancestor_label.
    for d in diags {
        assert!(
            !(d.label.is_some() && d.ancestor_label.is_some()),
            "both label and ancestor_label set on {d:?}"
        );
    }

    let find_by_path = |path: &str| {
        diags
            .iter()
            .find(|d| d.ast_path.as_deref() == Some(path))
            .unwrap_or_else(|| panic!("missing diagnostic at {path}; got {diags:#?}"))
    };

    let stack_in_outer = find_by_path("pages[0].root.children[0].node.child.child");
    assert_eq!(stack_in_outer.label, None);
    assert_eq!(stack_in_outer.ancestor_label.as_deref(), Some("outer"));

    let self_labeled = find_by_path("pages[0].root.children[0].node.child.child.children[1].node");
    assert_eq!(self_labeled.label.as_deref(), Some("self-lbl"));
    assert_eq!(self_labeled.ancestor_label, None);
    assert!(
        serde_json::to_value(self_labeled)
            .unwrap()
            .get("ancestorLabel")
            .is_none()
    );

    let in_inner = find_by_path("pages[0].root.children[1].node.child.child");
    assert_eq!(in_inner.label, None);
    assert_eq!(in_inner.ancestor_label.as_deref(), Some("inner"));

    let unparented_label = find_by_path("pages[0].root.children[2].node");
    assert_eq!(unparented_label.label, None);
    assert_eq!(unparented_label.ancestor_label, None);

    let mod_stack = find_by_path("pages[0].root.children[3].node.child.child");
    assert_eq!(mod_stack.label, None);
    assert_eq!(mod_stack.ancestor_label.as_deref(), Some("mod"));

    let table_diag = find_by_path("pages[0].root.children[4].node.child");
    assert_eq!(table_diag.label, None);
    assert_eq!(table_diag.ancestor_label.as_deref(), Some("table-host"));

    let chart_diag = find_by_path("pages[0].root.children[5].node.child");
    assert_eq!(chart_diag.code, DiagnosticCode::ChartTooSmall);
    assert_eq!(chart_diag.label, None);
    assert_eq!(chart_diag.ancestor_label.as_deref(), Some("chart-host"));

    let own_table_diag = find_by_path("pages[0].root.children[6].node.child");
    assert_eq!(own_table_diag.label.as_deref(), Some("own-table"));
    assert_eq!(own_table_diag.ancestor_label, None);

    let own_chart_diag = find_by_path("pages[0].root.children[7].node.child");
    assert_eq!(own_chart_diag.label.as_deref(), Some("own-chart"));
    assert_eq!(own_chart_diag.ancestor_label, None);

    let md = compiled
        .to_markdown(MarkdownView::Layout, &MarkdownOptions::default())
        .unwrap();
    assert!(md.contains("`pages[0].root.children[3].node.child.child` (in `mod`):"));
    assert!(md.contains("`pages[0].root.children[4].node.child` (in `table-host`):"));
    assert!(md.contains("`pages[0].root.children[5].node.child` (in `chart-host`):"));
    assert!(md.contains("`pages[0].root.children[2].node`: horizontal overflow by +20pt"));

    // Dual label + ancestor_label precedence in write_diagnostic_line (manual Diagnostic) + inline normalization.
    let minimal = json!({
        "defaultPageSize": { "width": 200.0, "height": 100.0 },
        "themes": standard_themes(),
        "defaultTheme": "light",
        "pages": [{ "type": "page", "id": "p1" }]
    });
    let validated = ingest_json(&serde_json::to_string(&minimal).unwrap()).unwrap();
    let bound = bind_document(validated, &fonts, &images).unwrap();
    let layout_out = layout_document(&bound, &fonts).unwrap();
    let manual = CompiledDocument::new(
        bound,
        layout_out.layout,
        vec![
            Diagnostic {
                code: DiagnosticCode::Overflow,
                severity: Severity::Error,
                page: Some(nz(1)),
                page_id: Some("p1".to_owned()),
                node_id: None,
                ast_path: Some("pages[0].root".to_owned()),
                label: Some("self".to_owned()),
                ancestor_label: Some("parent".to_owned()),
                message: "both set".to_owned(),
            },
            Diagnostic {
                code: DiagnosticCode::Overflow,
                severity: Severity::Warning,
                page: Some(nz(1)),
                page_id: Some("p1".to_owned()),
                node_id: None,
                ast_path: Some("pages[0].root.child".to_owned()),
                label: None,
                ancestor_label: Some("anc\nwith\ttab".to_owned()),
                message: "only ancestor".to_owned(),
            },
        ],
        fonts,
    );
    let manual_md = manual
        .to_markdown(MarkdownView::Layout, &MarkdownOptions::default())
        .unwrap();
    assert!(
        manual_md
            .contains("- [error] Page 1 (`p1`) `OVERFLOW` `pages[0].root` (`self`): both set\n")
    );
    assert!(!manual_md.contains("(in `parent`)"));
    assert!(manual_md.contains(
        "- [warning] Page 1 (`p1`) `OVERFLOW` `pages[0].root.child` (in `anc with tab`): only ancestor\n"
    ));
}

#[test]
fn blank_metadata_title_normalizes_to_none_in_summary_and_defaults_markdown_header() {
    let fonts = default_latin_fonts();
    let images = ImageAssets::new();

    for raw_title in ["", "   ", "\u{00A0}"] {
        let spec = json!({
            "metadata": { "title": raw_title },
            "defaultPageSize": { "width": 300.0, "height": 200.0 },
            "themes": standard_themes(),
            "defaultTheme": "light",
            "pages": [{ "type": "page" }]
        });
        let compiled = compile_value(&spec, &fonts, &images);
        let summary = compiled.summary();
        assert_eq!(
            summary.title, None,
            "blank title {raw_title:?} must normalize to None"
        );
        let summary_json = serde_json::to_value(&summary).unwrap();
        assert!(
            summary_json.get("title").is_none(),
            "blank title {raw_title:?} must be omitted from serialized DocumentSummary JSON"
        );

        let md = compiled
            .to_markdown(MarkdownView::Layout, &MarkdownOptions::default())
            .unwrap();
        assert!(
            md.starts_with("# Document\n"),
            "blank title {raw_title:?} must fall back to `# Document`, got: {md:?}"
        );
    }

    // Non-blank padded title stays verbatim in summary and Markdown header.
    let padded_spec = json!({
        "metadata": { "title": "  Q4 Brief  " },
        "defaultPageSize": { "width": 300.0, "height": 200.0 },
        "themes": standard_themes(),
        "defaultTheme": "light",
        "pages": [{ "type": "page" }]
    });
    let compiled = compile_value(&padded_spec, &fonts, &images);
    let summary = compiled.summary();
    assert_eq!(summary.title.as_deref(), Some("  Q4 Brief  "));
    let md = compiled
        .to_markdown(MarkdownView::Layout, &MarkdownOptions::default())
        .unwrap();
    assert!(md.starts_with("#   Q4 Brief  \n"));
}

#[test]
fn painted_single_child_boxes_stay_visible_under_collapsed_wrappers() {
    let fonts = default_latin_fonts();
    let images = ImageAssets::new();

    let filled_cell = json!({
        "col": 0,
        "row": 0,
        "node": {
            "type": "box",
            "fill": { "type": "solid", "color": "surface" },
            "padding": { "top": 8.0, "right": 8.0, "bottom": 8.0, "left": 8.0 },
            "child": {
                "type": "stack",
                "gap": 4.0,
                "children": [
                    {
                        "node": {
                            "type": "text",
                            "textStyle": "body",
                            "runs": [{ "type": "text", "text": "KPI" }]
                        }
                    },
                    {
                        "node": {
                            "type": "text",
                            "textStyle": "heading",
                            "runs": [{ "type": "text", "text": "$4.2M" }]
                        }
                    }
                ]
            }
        }
    });
    let uniform_stroke_cell = json!({
        "col": 1,
        "row": 0,
        "node": {
            "type": "box",
            "stroke": {
                "top": { "weight": 1.0, "color": "ink" },
                "right": { "weight": 1.0, "color": "ink" },
                "bottom": { "weight": 1.0, "color": "ink" },
                "left": { "weight": 1.0, "color": "ink" }
            },
            "padding": { "top": 6.0, "right": 6.0, "bottom": 6.0, "left": 6.0 },
            "child": {
                "type": "text",
                "textStyle": "body",
                "runs": [{ "type": "text", "text": "Uniform" }]
            }
        }
    });
    let per_side_stroke_cell = json!({
        "col": 2,
        "row": 0,
        "node": {
            "type": "box",
            "stroke": {
                "bottom": { "weight": 1.0, "color": "ink" }
            },
            "padding": { "top": 6.0, "right": 6.0, "bottom": 6.0, "left": 6.0 },
            "child": {
                "type": "text",
                "textStyle": "body",
                "runs": [{ "type": "text", "text": "PerSide" }]
            }
        }
    });
    let unpainted_cell = json!({
        "col": 3,
        "row": 0,
        "node": {
            "type": "box",
            "padding": { "top": 8.0, "right": 8.0, "bottom": 8.0, "left": 8.0 },
            "child": {
                "type": "text",
                "textStyle": "body",
                "runs": [{ "type": "text", "text": "Plain" }]
            }
        }
    });
    let spec = json!({
        "metadata": { "title": "Painted Wrappers" },
        "defaultPageSize": { "width": 600.0, "height": 200.0 },
        "themes": standard_themes(),
        "defaultTheme": "light",
        "pages": [{
            "type": "page",
            "id": "cards",
            "root": {
                "type": "box",
                "padding": { "top": 20.0, "right": 20.0, "bottom": 20.0, "left": 20.0 },
                "align": "stretch",
                "valign": "stretch",
                "child": {
                    "type": "grid",
                    "columns": vec![json!({ "type": "fr", "weight": 1.0 }); 4],
                    "rows": [json!({ "type": "fr", "weight": 1.0 })],
                    "align": "start",
                    "valign": "start",
                    "children": [filled_cell, uniform_stroke_cell, per_side_stroke_cell, unpainted_cell]
                }
            }
        }]
    });

    let compiled = compile_value(&spec, &fonts, &images);
    assert!(compiled.diagnostics().is_empty());

    let collapsed = compiled
        .to_markdown(MarkdownView::Layout, &MarkdownOptions::default())
        .unwrap();

    // Unpainted root padding box collapses; grid sits directly at root depth 0.
    assert!(collapsed.contains("- `grid` [20,20 560x160pt] | cols: 4x140pt | rows: 160pt\n"));
    assert!(!collapsed.contains("- `box` [0,0 600x200pt]"));

    let lines: Vec<&str> = collapsed.lines().collect();

    // Col 0: filled shrink-wrapped KPI box stays visible with outer/inner dims and vertical slack; child stack does not double-report slack.
    let col0_box = lines
        .iter()
        .copied()
        .find(|l| l.contains("[0,0] `box`"))
        .expect("filled single-child box must stay visible in Collapsed");
    assert!(col0_box.starts_with("  - [0,0] `box` [20,20 "));
    assert!(col0_box.contains("x54pt] | inner: "));
    assert!(col0_box.contains("x38pt | slack: +106pt v"));
    let col0_stack = lines
        .iter()
        .copied()
        .find(|l| l.contains("`stack` [28,28 "))
        .expect("expected child stack under filled box");
    assert!(col0_stack.starts_with("    - `stack` [28,28 "));
    assert!(!col0_stack.contains("slack:"));

    // Col 1: uniform-stroked single-child box stays visible; child text does not double-report slack.
    let col1_box = lines
        .iter()
        .copied()
        .find(|l| l.contains("[1,0] `box`"))
        .expect("uniform-stroked single-child box must stay visible in Collapsed");
    assert!(col1_box.starts_with("  - [1,0] `box` [160,20 "));
    assert!(col1_box.contains("x28pt] | inner: "));
    assert!(col1_box.contains("x14pt | slack: +132pt v"));
    let col1_text = lines
        .iter()
        .copied()
        .find(|l| l.contains("\"Uniform\""))
        .expect("expected Uniform text under uniform-stroked box");
    assert!(col1_text.starts_with("    - `text` [167,27 "));
    assert!(!col1_text.contains("slack:"));

    // Col 2: per-side-stroked single-child box stays visible; child text does not double-report slack.
    let col2_box = lines
        .iter()
        .copied()
        .find(|l| l.contains("[2,0] `box`"))
        .expect("per-side-stroked single-child box must stay visible in Collapsed");
    assert!(col2_box.starts_with("  - [2,0] `box` [300,20 "));
    assert!(col2_box.contains("x27pt] | inner: "));
    assert!(col2_box.contains("x14pt | slack: +133pt v"));
    let col2_text = lines
        .iter()
        .copied()
        .find(|l| l.contains("\"PerSide\""))
        .expect("expected PerSide text under per-side-stroked box");
    assert!(col2_text.starts_with("    - `text` [306,26 "));
    assert!(!col2_text.contains("slack:"));

    // Col 3: unpainted padding-only wrapper still collapses directly to `[3,0] `text`` with carried slack.
    assert!(
        !collapsed.contains("[3,0] `box`"),
        "unpainted wrapper must collapse in Collapsed mode:\n{collapsed}"
    );
    let col3_text = lines
        .iter()
        .copied()
        .find(|l| l.contains("[3,0] `text`"))
        .expect("unpainted wrapper child must be promoted to [3,0] text");
    assert!(col3_text.starts_with("  - [3,0] `text` [448,28 "));
    assert!(col3_text.contains("| slack: +130pt v | \"Plain\""));
}

#[test]
fn to_markdown_layout_renders_rule_arrow_cues_before_diagnostic_suffixes() {
    let fonts = default_latin_fonts();
    let images = ImageAssets::new();

    let spec = json!({
        "metadata": { "title": "Rule Arrows Audit" },
        "defaultPageSize": { "width": 200.0, "height": 120.0 },
        "themes": standard_themes(),
        "defaultTheme": "light",
        "pages": [{
            "type": "page",
            "root": {
                "type": "stack",
                "align": "stretch",
                "children": [
                    {
                        "node": {
                            "type": "rule",
                            "label": "plain",
                            "direction": "horizontal",
                            "weight": 1.5,
                            "color": "ink",
                            "style": "dashed"
                        }
                    },
                    {
                        "node": {
                            "type": "rule",
                            "label": "start-only",
                            "direction": "horizontal",
                            "weight": 1.5,
                            "color": "ink",
                            "startArrow": "triangle"
                        }
                    },
                    {
                        "node": {
                            "type": "rule",
                            "label": "end-only",
                            "direction": "horizontal",
                            "weight": 1.5,
                            "color": "ink",
                            "style": "dashed",
                            "endArrow": "triangle"
                        }
                    },
                    {
                        "node": {
                            "type": "box",
                            "width": 20.0,
                            "height": 40.0,
                            "child": {
                                "type": "rule",
                                "label": "both-arrows",
                                "direction": "vertical",
                                "weight": 2.0,
                                "color": "ink",
                                "style": "dotted",
                                "startArrow": "triangle",
                                "endArrow": "triangle"
                            }
                        }
                    },
                    {
                        "node": {
                            "type": "box",
                            "width": 80.0,
                            "height": 4.0,
                            "child": {
                                "type": "rule",
                                "label": "overflow-arrow",
                                "direction": "horizontal",
                                "weight": 1.5,
                                "color": "ink",
                                "endArrow": "triangle"
                            }
                        }
                    }
                ]
            }
        }]
    });

    let compiled = compile_value(&spec, &fonts, &images);
    let md = compiled
        .to_markdown(MarkdownView::Layout, &MarkdownOptions::default())
        .unwrap();

    let line_for = |label: &str| -> &str {
        md.lines()
            .find(|l| l.contains(&format!("`rule` (`{label}`)")))
            .unwrap_or_else(|| panic!("missing rule line for `{label}` in:\n{md}"))
    };

    assert_eq!(
        line_for("plain"),
        "  - `rule` (`plain`) [0,0 200x1.5pt] | horizontal 1.5pt dashed"
    );
    assert_eq!(
        line_for("start-only"),
        "  - `rule` (`start-only`) [0,1.5 200x5.6pt] | horizontal 1.5pt | arrows: start=triangle"
    );
    assert_eq!(
        line_for("end-only"),
        "  - `rule` (`end-only`) [0,7.1 200x5.6pt] | horizontal 1.5pt dashed | arrows: end=triangle"
    );
    assert_eq!(
        line_for("both-arrows"),
        "  - `rule` (`both-arrows`) [0,12.7 5.6x40pt] | vertical 2pt dotted | arrows: start=triangle, end=triangle"
    );
    assert_eq!(
        line_for("overflow-arrow"),
        "  - `rule` (`overflow-arrow`) [0,52.7 80x5.6pt] | horizontal 1.5pt | arrows: end=triangle | !OVERFLOW"
    );
}

#[test]
fn scenario_3_and_7_diagram_markdown_layout_anchor_collapse_guard_and_slack_forwarding() {
    let fonts = default_latin_fonts();
    let images = ImageAssets::new();

    // Includes:
    // - Standalone unpainted anchored box outside any diagram (must NOT collapse under WrapperDisplay::Collapsed!).
    // - Diagram wrapping a row with slack (enclosing_avail forwarded unchanged through diagram to child!).
    // - Anchored boxes inside diagram, plus connector label subtree emitted under `[conn i label j]`.
    let diagram_node = json!({
        "type": "diagram",
        "label": "arch-flow",
        "child": {
            "type": "row",
            "label": "inner-row",
            "gap": 40.0,
            "children": [
                {
                    "node": {
                        "type": "box",
                        "anchor": "svc-a",
                        "width": 60.0,
                        "height": 30.0,
                        "fill": { "type": "solid", "color": "surface" },
                        "child": {
                            "type": "text",
                            "textStyle": "body",
                            "runs": [{ "type": "text", "text": "A" }]
                        }
                    }
                },
                {
                    "node": {
                        "type": "box",
                        "anchor": "svc-b",
                        "width": 60.0,
                        "height": 30.0,
                        "fill": { "type": "solid", "color": "surface" },
                        "child": {
                            "type": "text",
                            "textStyle": "body",
                            "runs": [{ "type": "text", "text": "B" }]
                        }
                    }
                }
            ]
        },
        "connectors": [
            {
                "type": "edge",
                "from": { "anchor": "svc-a", "side": "right" },
                "to": { "anchor": "svc-b", "side": "left" },
                "stroke": { "weight": 1.5, "color": "ink" },
                "endArrow": "triangle",
                "labels": [{
                    "node": {
                        "type": "box",
                        "label": "pill-lbl",
                        "fill": { "type": "solid", "color": "surface" },
                        "child": {
                            "type": "text",
                            "textStyle": "body",
                            "runs": [{ "type": "text", "text": "RPC" }]
                        }
                    }
                }]
            }
        ]
    });

    let spec = json!({
        "defaultPageSize": { "width": 300.0, "height": 200.0 },
        "themes": standard_themes(),
        "defaultTheme": "light",
        "pages": [{
            "type": "page",
            "root": {
                "type": "stack",
                "gap": 10.0,
                "children": [
                    {
                        "node": {
                            "type": "box",
                            "anchor": "standalone-card",
                            "child": {
                                "type": "text",
                                "textStyle": "body",
                                "runs": [{ "type": "text", "text": "Standalone" }]
                            }
                        }
                    },
                    {
                        "node": {
                            "type": "box",
                            "width": 300.0,
                            "height": 100.0,
                            "child": diagram_node
                        }
                    }
                ]
            }
        }]
    });

    let compiled = compile_value(&spec, &fonts, &images);
    assert!(
        compiled.diagnostics().is_empty(),
        "diagnostics: {:?}",
        compiled.diagnostics()
    );

    let md = compiled
        .to_markdown(MarkdownView::Layout, &MarkdownOptions::default())
        .unwrap();

    // Standalone unpainted anchored box is NOT collapsed under default WrapperDisplay::Collapsed.
    assert!(
        md.contains("`box` [") && md.contains("| anchor=standalone-card"),
        "expected standalone anchored box preserved in markdown:\n{md}"
    );
    // Diagram line reports `connectors: 1`.
    assert!(
        md.contains("`diagram` (`arch-flow`) [") && md.contains("| connectors: 1"),
        "expected diagram line with connectors count in:\n{md}"
    );
    // Anchored boxes inside diagram show `| anchor=...`.
    assert!(
        md.contains("| anchor=svc-a"),
        "missing anchor=svc-a in:\n{md}"
    );
    assert!(
        md.contains("| anchor=svc-b"),
        "missing anchor=svc-b in:\n{md}"
    );
    // Inner row still reports horizontal slack because `diagram` forwards `enclosing_avail` unchanged.
    let inner_row_line = md
        .lines()
        .find(|l| l.contains("`row` (`inner-row`)"))
        .unwrap_or_else(|| panic!("missing inner-row in:\n{md}"));
    assert!(
        inner_row_line.contains("slack: +70pt v, +140pt h"),
        "expected forwarded horizontal/vertical slack on inner-row, got: {inner_row_line}"
    );
    // Connector label subtree appears with `[conn 0 label 0]` slot tag and no bogus slack.
    let conn_lbl_line = md
        .lines()
        .find(|l| l.contains("[conn 0 label 0] `box` (`pill-lbl`)"))
        .unwrap_or_else(|| panic!("missing [conn 0 label 0] line in:\n{md}"));
    assert!(
        !conn_lbl_line.contains("slack:"),
        "connector label must not report bogus enclosing slack: {conn_lbl_line}"
    );
}

#[test]
fn bus_scenario_8_markdown_and_debug_pdf_cover_edge_and_bus_trunk_branch_labels() {
    use crate::DebugPdfOptions;

    let fonts = default_latin_fonts();
    let images = ImageAssets::new();

    let spec = json!({
        "defaultPageSize": { "width": 320.0, "height": 220.0 },
        "themes": standard_themes(),
        "defaultTheme": "light",
        "pages": [{
            "type": "page",
            "root": {
                "type": "diagram",
                "label": "mixed-diag",
                "child": {
                    "type": "box",
                    "width": 320.0,
                    "height": 220.0,
                    "child": {
                        "type": "layer",
                        "children": [
                            { "inset": { "top": 20.0, "right": 0.0, "bottom": 0.0, "left": 130.0 }, "node": { "type": "box", "anchor": "hub", "width": 60.0, "height": 30.0, "fill": { "type": "solid", "color": "surface" } } },
                            { "inset": { "top": 140.0, "right": 0.0, "bottom": 0.0, "left": 30.0 }, "node": { "type": "box", "anchor": "a", "width": 60.0, "height": 30.0, "fill": { "type": "solid", "color": "surface" } } },
                            { "inset": { "top": 140.0, "right": 0.0, "bottom": 0.0, "left": 230.0 }, "node": { "type": "box", "anchor": "b", "width": 60.0, "height": 30.0, "fill": { "type": "solid", "color": "surface" } } }
                        ]
                    }
                },
                "connectors": [
                    {
                        "type": "edge",
                        "from": { "anchor": "a", "side": "right" },
                        "to": { "anchor": "b", "side": "left" },
                        "stroke": { "weight": 1.0, "color": "ink" },
                        "labels": [{
                            "node": {
                                "type": "text",
                                "label": "edge-lbl",
                                "textStyle": "body",
                                "runs": [{ "type": "text", "text": "peer" }]
                            }
                        }]
                    },
                    {
                        "type": "bus",
                        "from": { "anchor": "hub", "side": "bottom" },
                        "branches": [
                            {
                                "to": { "anchor": "a", "side": "top" },
                                "labels": [{
                                    "node": {
                                        "type": "text",
                                        "label": "br0-lbl",
                                        "textStyle": "body",
                                        "runs": [{ "type": "text", "text": "left" }]
                                    }
                                }]
                            },
                            {
                                "to": { "anchor": "b", "side": "top" },
                                "labels": [{
                                    "node": {
                                        "type": "text",
                                        "label": "br1-lbl",
                                        "textStyle": "body",
                                        "runs": [{ "type": "text", "text": "right" }]
                                    }
                                }]
                            }
                        ],
                        "stroke": { "weight": 1.5, "color": "ink" },
                        "endArrow": "triangle",
                        "labels": [{
                            "node": {
                                "type": "text",
                                "label": "trunk-lbl",
                                "textStyle": "body",
                                "runs": [{ "type": "text", "text": "bus" }]
                            }
                        }]
                    }
                ]
            }
        }]
    });

    let compiled = compile_value(&spec, &fonts, &images);
    assert!(
        compiled.diagnostics().is_empty(),
        "diagnostics: {:?}",
        compiled.diagnostics()
    );

    let md = compiled
        .to_markdown(MarkdownView::Layout, &MarkdownOptions::default())
        .unwrap();
    assert!(
        md.contains("`diagram` (`mixed-diag`) [") && md.contains("| connectors: 2"),
        "expected connectors: 2 in:\n{md}"
    );
    let idx_edge = md
        .find("[conn 0 label 0] `text` (`edge-lbl`)")
        .unwrap_or_else(|| panic!("missing [conn 0 label 0] in:\n{md}"));
    let idx_trunk = md
        .find("[conn 1 label 0] `text` (`trunk-lbl`)")
        .unwrap_or_else(|| panic!("missing [conn 1 label 0] in:\n{md}"));
    let idx_br0 = md
        .find("[conn 1 branch 0 label 0] `text` (`br0-lbl`)")
        .unwrap_or_else(|| panic!("missing [conn 1 branch 0 label 0] in:\n{md}"));
    let idx_br1 = md
        .find("[conn 1 branch 1 label 0] `text` (`br1-lbl`)")
        .unwrap_or_else(|| panic!("missing [conn 1 branch 1 label 0] in:\n{md}"));
    assert!(
        idx_edge < idx_trunk && idx_trunk < idx_br0 && idx_br0 < idx_br1,
        "expected deterministic connector label order in markdown:\n{md}"
    );

    let debug_pdf = compiled
        .emit_debug_pdf(&DebugPdfOptions::default())
        .unwrap();
    assert!(
        debug_pdf.starts_with(b"%PDF-"),
        "expected valid PDF bytes from emit_debug_pdf"
    );
    let debug_pdf_2 = compiled
        .emit_debug_pdf(&DebugPdfOptions::default())
        .unwrap();
    assert_eq!(debug_pdf, debug_pdf_2, "debug PDF must be deterministic");
}

#[test]
fn diagram_collision_scenario_1_advisory_contract_and_emit_non_blocking() {
    let fonts = default_latin_fonts();
    let images = ImageAssets::new();

    // Warnings-only colliding diagram (segment pierces `blocker`).
    let warn_only_spec = json!({
        "metadata": { "title": "Advisory Collision" },
        "defaultPageSize": { "width": 320.0, "height": 140.0 },
        "themes": standard_themes(),
        "defaultTheme": "light",
        "pages": [{
            "type": "page",
            "id": "p-warn",
            "root": {
                "type": "diagram",
                "label": "warn-diag",
                "child": {
                    "type": "box",
                    "width": 320.0,
                    "height": 140.0,
                    "child": {
                        "type": "layer",
                        "children": [
                            { "inset": { "top": 40.0, "right": 0.0, "bottom": 0.0, "left": 20.0 }, "node": { "type": "box", "anchor": "a", "width": 50.0, "height": 30.0, "fill": { "type": "solid", "color": "surface" } } },
                            { "inset": { "top": 40.0, "right": 0.0, "bottom": 0.0, "left": 130.0 }, "node": { "type": "box", "anchor": "blocker", "width": 50.0, "height": 30.0, "fill": { "type": "solid", "color": "surface" } } },
                            { "inset": { "top": 40.0, "right": 0.0, "bottom": 0.0, "left": 240.0 }, "node": { "type": "box", "anchor": "b", "width": 50.0, "height": 30.0, "fill": { "type": "solid", "color": "surface" } } }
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

    let compiled = compile_value(&warn_only_spec, &fonts, &images);
    assert_eq!(compiled.diagnostics().len(), 1);
    let diag = &compiled.diagnostics()[0];
    assert_eq!(diag.code, DiagnosticCode::ConnectorCollision);
    assert_eq!(diag.code.as_str(), "CONNECTOR_COLLISION");
    assert_eq!(diag.severity, Severity::Warning);
    assert!(!diag.is_error());
    assert!(!compiled.has_errors());

    let summary = compiled.summary();
    assert_eq!(summary.error_count, 0);
    assert_eq!(summary.warning_count, 1);
    assert!(summary.can_emit_pdf);
    assert_eq!(
        summary
            .diagnostics_by_code
            .get(&DiagnosticCode::ConnectorCollision),
        Some(&1)
    );
    assert_eq!(summary.pages[0].error_count, 0);
    assert_eq!(summary.pages[0].warning_count, 1);

    let pdf = compiled
        .emit_pdf()
        .expect("warning-only emit_pdf must succeed");
    assert!(pdf.starts_with(b"%PDF-1.7"));
    #[cfg(feature = "pptx")]
    {
        let pptx = compiled
            .emit_pptx(&crate::PptxOptions::default())
            .expect("warning-only emit_pptx must succeed");
        assert!(pptx.starts_with(b"PK"));
    }

    // Pairing with a hard OVERFLOW error preserves canonical diagnosticsByCode order
    // (OVERFLOW before CONNECTOR_COLLISION) and blocks strict PDF/PPTX emission.
    let mut paired_spec = warn_only_spec;
    paired_spec["pages"][0]["root"]["connectors"][0]["labels"] = json!([{
        "at": 0.5,
        "offset": { "x": 0.0, "y": -200.0 },
        "node": { "type": "box", "label": "oob-lbl", "width": 30.0, "height": 12.0 }
    }]);
    let paired = compile_value(&paired_spec, &fonts, &images);
    assert!(paired.has_errors());
    let paired_summary = paired.summary();
    assert_eq!(paired_summary.error_count, 1);
    assert_eq!(paired_summary.warning_count, 1);
    assert!(!paired_summary.can_emit_pdf);
    let keys: Vec<DiagnosticCode> = paired_summary.diagnostics_by_code.keys().copied().collect();
    assert_eq!(
        keys,
        vec![DiagnosticCode::Overflow, DiagnosticCode::ConnectorCollision]
    );
    assert_eq!(
        paired.emit_pdf().unwrap_err().code(),
        ErrorCode::EmitBlocked
    );
    #[cfg(feature = "pptx")]
    assert_eq!(
        paired
            .emit_pptx(&crate::PptxOptions::default())
            .unwrap_err()
            .code(),
        ErrorCode::EmitBlocked
    );
}

#[test]
fn diagram_collision_scenario_8_markdown_telemetry_and_determinism() {
    let fonts = default_latin_fonts();
    let images = ImageAssets::new();

    let layer_item = |x: f64, y: f64, node: Value| -> Value {
        json!({
            "inset": { "top": y, "right": 0.0, "bottom": 0.0, "left": x },
            "node": node
        })
    };
    let card = |anchor: &str, w: f64, h: f64| -> Value {
        json!({
            "type": "box",
            "anchor": anchor,
            "width": w,
            "height": h,
            "fill": { "type": "solid", "color": "surface" }
        })
    };

    // Page 1: rich edge + bus telemetry (straight, projected, elbow, elbow(ratio), elbow(offset),
    // corridor, collapsed, 1-branch collinear bus without crossbar, multi-branch bus with crossbar,
    // > 6-branch bus preview cap, collapsed trunk/drop, arrows, colliding edge, indented labels).
    // Page 2: LabelObstacle-only diagram verifying `| collisions: 1` without `!CONNECTOR_COLLISION`
    // on diagram, while the unpainted/unlabeled label root stays uncollapsed with `!CONNECTOR_COLLISION`.
    let page1 = json!({
        "type": "page",
        "id": "telemetry",
        "root": {
            "type": "diagram",
            "label": "full-telemetry",
            "child": {
                "type": "box",
                "width": 600.0,
                "height": 420.0,
                "child": {
                    "type": "layer",
                    "children": [
                        // Edge anchors
                        layer_item(10.0, 20.0, card("e1", 40.0, 60.0)),
                        layer_item(120.0, 20.0, card("e2", 40.0, 20.0)),
                        layer_item(220.0, 20.0, card("e3", 40.0, 20.0)),
                        layer_item(320.0, 60.0, card("e4", 40.0, 20.0)),
                        layer_item(420.0, 20.0, card("e5", 40.0, 20.0)),
                        layer_item(460.0, 20.0, card("e6", 40.0, 20.0)),
                        // Obstacle for colliding straight edge e7 -> e8
                        layer_item(10.0, 120.0, card("e7", 40.0, 20.0)),
                        layer_item(90.0, 120.0, card("mid-hit", 40.0, 20.0)),
                        layer_item(170.0, 120.0, card("e8", 40.0, 20.0)),
                        // 1-branch collinear bus (no crossbar)
                        layer_item(260.0, 110.0, card("b1-hub", 40.0, 20.0)),
                        layer_item(260.0, 170.0, card("b1-dst", 40.0, 20.0)),
                        // Horizontal bus (bar x=...)
                        layer_item(360.0, 120.0, card("bh-hub", 30.0, 20.0)),
                        layer_item(460.0, 100.0, card("bh-a", 30.0, 20.0)),
                        layer_item(460.0, 140.0, card("bh-b", 30.0, 20.0)),
                        // Colliding bus cb-hub -> [cb-dst] piercing cb-mid
                        layer_item(10.0, 170.0, card("cb-hub", 30.0, 20.0)),
                        layer_item(80.0, 170.0, card("cb-mid", 30.0, 20.0)),
                        layer_item(150.0, 170.0, card("cb-dst", 30.0, 20.0)),
                        // 8-branch bus (preview cap at 6 + `+2 more`) + Ratio(0.0) collapsed trunk
                        layer_item(260.0, 230.0, card("fan-hub", 60.0, 20.0)),
                        layer_item(10.0, 320.0, card("f0", 30.0, 20.0)),
                        layer_item(80.0, 320.0, card("f1", 30.0, 20.0)),
                        layer_item(150.0, 320.0, card("f2", 30.0, 20.0)),
                        layer_item(220.0, 320.0, card("f3", 30.0, 20.0)),
                        layer_item(290.0, 320.0, card("f4", 30.0, 20.0)),
                        layer_item(360.0, 320.0, card("f5", 30.0, 20.0)),
                        layer_item(430.0, 320.0, card("f6", 30.0, 20.0)),
                        layer_item(500.0, 320.0, card("f7", 30.0, 20.0))
                    ]
                }
            },
            "connectors": [
                // conn 0: overlap-projected straight edge (e1 height=60, e2 height=20 -> y=30, projected!)
                {
                    "type": "edge",
                    "from": { "anchor": "e1", "side": "right" },
                    "to": { "anchor": "e2", "side": "left" },
                    "route": { "type": "straight" },
                    "stroke": { "weight": 1.0, "color": "ink" },
                    "endArrow": "triangle",
                    "labels": [{
                        "at": 0.5,
                        "node": { "type": "text", "label": "edge0-lbl", "textStyle": "body", "runs": [{ "type": "text", "text": "P" }] }
                    }]
                },
                // conn 1: elbow perpendicular (2 segs via corner) with explicit @0.25
                {
                    "type": "edge",
                    "from": { "anchor": "e3", "side": "right", "at": 0.25 },
                    "to": { "anchor": "e4", "side": "top" },
                    "route": { "type": "elbow" },
                    "stroke": { "weight": 1.0, "color": "ink" }
                },
                // conn 2: elbow(ratio=0.5) (3 segs via 2 corners)
                {
                    "type": "edge",
                    "from": { "anchor": "e3", "side": "right", "at": 0.75 },
                    "to": { "anchor": "e4", "side": "left" },
                    "route": { "type": "elbow", "bend": { "type": "ratio", "value": 0.5 } },
                    "stroke": { "weight": 1.0, "color": "ink" }
                },
                // conn 3: elbow(offset=15pt)
                {
                    "type": "edge",
                    "from": { "anchor": "e1", "side": "right", "at": 0.75 },
                    "to": { "anchor": "e4", "side": "left", "at": 0.75 },
                    "route": { "type": "elbow", "bend": { "type": "offset", "value": 15.0 } },
                    "stroke": { "weight": 1.0, "color": "ink" }
                },
                // conn 4: corridor(12pt) with start+end arrows
                {
                    "type": "edge",
                    "from": { "anchor": "e2", "side": "top" },
                    "to": { "anchor": "e3", "side": "top" },
                    "route": { "type": "corridor", "clearance": 12.0 },
                    "stroke": { "weight": 1.0, "color": "ink" },
                    "startArrow": "triangle",
                    "endArrow": "triangle"
                },
                // conn 5: collapsed zero-length edge (e5.right == e6.left at x=460)
                {
                    "type": "edge",
                    "from": { "anchor": "e5", "side": "right" },
                    "to": { "anchor": "e6", "side": "left" },
                    "stroke": { "weight": 1.0, "color": "ink" }
                },
                // conn 6: colliding straight edge (pierces mid-hit)
                {
                    "type": "edge",
                    "from": { "anchor": "e7", "side": "right" },
                    "to": { "anchor": "e8", "side": "left" },
                    "stroke": { "weight": 1.0, "color": "ink" }
                },
                // conn 7: 1-branch collinear bus (no crossbar -> 2/3 segs)
                {
                    "type": "bus",
                    "from": { "anchor": "b1-hub", "side": "bottom" },
                    "branches": [{ "to": { "anchor": "b1-dst", "side": "top" } }],
                    "bend": { "type": "ratio", "value": 0.5 },
                    "stroke": { "weight": 1.0, "color": "ink" }
                },
                // conn 8: horizontal multi-branch bus (bar x=... [lo..hi], 4/4 segs, trunk + branch labels)
                {
                    "type": "bus",
                    "from": { "anchor": "bh-hub", "side": "right" },
                    "branches": [
                        {
                            "to": { "anchor": "bh-a", "side": "left" },
                            "labels": [{
                                "at": 0.5,
                                "node": { "type": "text", "label": "bh-a-lbl", "textStyle": "body", "runs": [{ "type": "text", "text": "A" }] }
                            }]
                        },
                        { "to": { "anchor": "bh-b", "side": "left" } }
                    ],
                    "bend": { "type": "offset", "value": 20.0 },
                    "stroke": { "weight": 1.0, "color": "ink" },
                    "endArrow": "triangle",
                    "labels": [{
                        "at": 0.5,
                        "node": { "type": "text", "label": "bh-tr-lbl", "textStyle": "body", "runs": [{ "type": "text", "text": "T" }] }
                    }]
                },
                // conn 9: 8-branch bus (capped at 6 + `+2 more`) with Ratio(0.0) collapsed trunk (9/10 segs)
                {
                    "type": "bus",
                    "from": { "anchor": "fan-hub", "side": "bottom" },
                    "branches": [
                        { "to": { "anchor": "f0", "side": "top" } },
                        { "to": { "anchor": "f1", "side": "top" } },
                        { "to": { "anchor": "f2", "side": "top" } },
                        { "to": { "anchor": "f3", "side": "top" } },
                        { "to": { "anchor": "f4", "side": "top" } },
                        { "to": { "anchor": "f5", "side": "top" } },
                        { "to": { "anchor": "f6", "side": "top" } },
                        { "to": { "anchor": "f7", "side": "top" } }
                    ],
                    "bend": { "type": "ratio", "value": 0.0 },
                    "stroke": { "weight": 1.0, "color": "ink" }
                },
                // conn 10: colliding bus piercing cb-mid
                {
                    "type": "bus",
                    "from": { "anchor": "cb-hub", "side": "right" },
                    "branches": [{ "to": { "anchor": "cb-dst", "side": "left" } }],
                    "bend": { "type": "ratio", "value": 0.5 },
                    "stroke": { "weight": 1.0, "color": "ink" }
                }
            ]
        }
    });
    let page2 = json!({
        "type": "page",
        "id": "lbl-obs-only",
        "root": {
            "type": "diagram",
            "label": "lbl-only-diag",
            "child": {
                "type": "box",
                "width": 300.0,
                "height": 140.0,
                "child": {
                    "type": "layer",
                    "children": [
                        layer_item(10.0, 20.0, card("lo-a", 40.0, 20.0)),
                        layer_item(210.0, 20.0, card("lo-b", 40.0, 20.0)),
                        layer_item(100.0, 70.0, card("lo-card", 60.0, 30.0))
                    ]
                }
            },
            "connectors": [{
                "type": "edge",
                "from": { "anchor": "lo-a", "side": "right" },
                "to": { "anchor": "lo-b", "side": "left" },
                "stroke": { "weight": 1.0, "color": "ink" },
                "labels": [{
                    "at": 0.5,
                    "offset": { "x": 0.0, "y": 55.0 },
                    "node": {
                        "type": "box",
                        "child": {
                            "type": "text",
                            "textStyle": "body",
                            "runs": [{ "type": "text", "text": "HitCard" }]
                        }
                    }
                }]
            }]
        }
    });
    let page3 = json!({
        "type": "page",
        "id": "clean-diag",
        "root": {
            "type": "diagram",
            "label": "clean-telemetry",
            "child": {
                "type": "box",
                "width": 300.0,
                "height": 100.0,
                "child": {
                    "type": "layer",
                    "children": [
                        layer_item(10.0, 20.0, card("ca", 40.0, 20.0)),
                        layer_item(140.0, 20.0, card("cb", 40.0, 20.0))
                    ]
                }
            },
            "connectors": [{
                "type": "edge",
                "from": { "anchor": "ca", "side": "right" },
                "to": { "anchor": "cb", "side": "left" },
                "stroke": { "weight": 1.0, "color": "ink" }
            }]
        }
    });
    let spec = json!({
        "metadata": { "title": "Diagram Telemetry" },
        "defaultPageSize": { "width": 600.0, "height": 420.0 },
        "themes": standard_themes(),
        "defaultTheme": "light",
        "pages": [page1, page2, page3]
    });

    let compiled = compile_value(&spec, &fonts, &images);
    let md_a = compiled
        .to_markdown(MarkdownView::Layout, &MarkdownOptions::default())
        .unwrap();
    let md_b = compiled
        .to_markdown(MarkdownView::Layout, &MarkdownOptions::default())
        .unwrap();
    assert_eq!(md_a, md_b, "to_markdown(\"layout\") must be deterministic");

    // Page 1 diagram header: connectors (11), anchors (26), collisions (2), and !CONNECTOR_COLLISION.
    let diag1_line = md_a
        .lines()
        .find(|l| l.contains("`diagram` (`full-telemetry`)"))
        .unwrap_or_else(|| panic!("missing full-telemetry diagram line in:\n{md_a}"));
    assert!(
        diag1_line
            .contains("| connectors: 11 | anchors: 26 | collisions: 2 | !CONNECTOR_COLLISION"),
        "unexpected diagram 1 telemetry line: {diag1_line}"
    );

    // Edge lines & indented label under [conn 0].
    assert!(
        md_a.contains(
            "  - [conn 0] `edge` e1.right -> e2.left | straight (projected) | (50,30) -> (120,30) | 1 seg | arrows: end=triangle\n    - [conn 0 label 0] `text` (`edge0-lbl`)"
        ),
        "missing expected conn 0 projected edge + indented label in:\n{md_a}"
    );
    assert!(
        md_a.contains("  - [conn 1] `edge` e3.right@0.25 -> e4.top | elbow | (260,25) -> (340,60) | 2 segs via (340,25)\n"),
        "missing conn 1 elbow line in:\n{md_a}"
    );
    assert!(
        md_a.contains("  - [conn 2] `edge` e3.right@0.75 -> e4.left | elbow(ratio=0.5) | (260,35) -> (320,70) | 3 segs via (290,35), (290,70)\n"),
        "missing conn 2 elbow(ratio) line in:\n{md_a}"
    );
    assert!(
        md_a.contains("  - [conn 3] `edge` e1.right@0.75 -> e4.left@0.75 | elbow(offset=15pt) | (50,65) -> (320,75) | 3 segs via (65,65), (65,75)\n"),
        "missing conn 3 elbow(offset) line in:\n{md_a}"
    );
    assert!(
        md_a.contains("  - [conn 4] `edge` e2.top -> e3.top | corridor(12pt) | (140,20) -> (240,20) | 3 segs via (140,8), (240,8) | arrows: start=triangle, end=triangle\n"),
        "missing conn 4 corridor line in:\n{md_a}"
    );
    assert!(
        md_a.contains("  - [conn 5] `edge` e5.right -> e6.left | straight | (460,30) -> (460,30) | collapsed\n"),
        "missing conn 5 collapsed edge line in:\n{md_a}"
    );
    assert!(
        md_a.contains("  - [conn 6] `edge` e7.right -> e8.left | straight | (50,130) -> (170,130) | 1 seg | !CONNECTOR_COLLISION\n"),
        "missing conn 6 colliding edge line in:\n{md_a}"
    );

    // Bus lines: collinear (no crossbar span), horizontal bar x= + indented trunk/branch labels, >6 preview cap + collapsed trunk.
    assert!(
        md_a.contains("  - [conn 7] `bus` b1-hub.bottom -> [b1-dst.top] | ratio=0.5 | (280,130) bar y=150pt | 2/3 segs\n"),
        "missing conn 7 collinear 1-branch bus line in:\n{md_a}"
    );
    assert!(
        md_a.contains(
            "  - [conn 8] `bus` bh-hub.right -> [bh-a.left, bh-b.left] | offset=20pt | (390,130) bar x=410pt [110..150] | 4/4 segs | arrows: end=triangle\n    - [conn 8 label 0] `text` (`bh-tr-lbl`)"
        ),
        "missing conn 8 horizontal bus + indented trunk label in:\n{md_a}"
    );
    assert!(
        md_a.contains("    - [conn 8 branch 0 label 0] `text` (`bh-a-lbl`)"),
        "missing conn 8 indented branch label in:\n{md_a}"
    );
    assert!(
        md_a.contains("  - [conn 9] `bus` fan-hub.bottom -> [f0.top, f1.top, f2.top, f3.top, f4.top, f5.top, +2 more] | ratio=0 | (290,250) bar y=250pt [25..515] | 9/10 segs\n"),
        "missing conn 9 8-branch capped bus line in:\n{md_a}"
    );
    assert!(
        md_a.contains("  - [conn 10] `bus` cb-hub.right -> [cb-dst.left] | ratio=0.5 | (40,180) bar x=95pt | 2/3 segs | !CONNECTOR_COLLISION\n"),
        "missing conn 10 colliding bus line with !CONNECTOR_COLLISION in:\n{md_a}"
    );

    // Page 2: LabelObstacle-only diagram shows `| collisions: 1` WITHOUT `!CONNECTOR_COLLISION` on diagram,
    // while unpainted/unlabeled label root box stays uncollapsed with `!CONNECTOR_COLLISION`.
    let diag2_line = md_a
        .lines()
        .find(|l| l.contains("`diagram` (`lbl-only-diag`)"))
        .unwrap_or_else(|| panic!("missing lbl-only-diag line in:\n{md_a}"));
    assert!(
        diag2_line.contains("| connectors: 1 | anchors: 3 | collisions: 1"),
        "expected collisions: 1 on LabelObstacle-only diagram: {diag2_line}"
    );
    assert!(
        !diag2_line.contains("!CONNECTOR_COLLISION"),
        "LabelObstacle attaches to label root, not diagram node: {diag2_line}"
    );
    let lbl_root_line = md_a
        .lines()
        .find(|l| l.contains("    - [conn 0 label 0] `box` ["))
        .unwrap_or_else(|| {
            panic!("expected uncollapsed unpainted/unlabeled label root in:\n{md_a}")
        });
    assert!(
        lbl_root_line.contains("| !CONNECTOR_COLLISION"),
        "expected !CONNECTOR_COLLISION on offending label root: {lbl_root_line}"
    );

    // Page 3: Clean diagram omits `| collisions:` and `!CONNECTOR_COLLISION`.
    let diag3_line = md_a
        .lines()
        .find(|l| l.contains("`diagram` (`clean-telemetry`)"))
        .unwrap_or_else(|| panic!("missing clean-telemetry line in:\n{md_a}"));
    assert!(
        diag3_line.contains("| connectors: 1 | anchors: 2"),
        "expected connectors: 1 | anchors: 2 on clean diagram: {diag3_line}"
    );
    assert!(
        !diag3_line.contains("| collisions:"),
        "clean diagram must omit `| collisions:` when 0: {diag3_line}"
    );
    assert!(
        !diag3_line.contains("!CONNECTOR_COLLISION"),
        "clean diagram must omit `!CONNECTOR_COLLISION`: {diag3_line}"
    );
}

#[test]
fn diagram_markdown_inline_connector_overflow_and_label_label_cues() {
    let fonts = default_latin_fonts();
    let images = ImageAssets::new();
    let card = |anchor: &str, w: f64, h: f64| {
        json!({
            "type": "box",
            "anchor": anchor,
            "width": w,
            "height": h,
            "fill": { "type": "solid", "color": "surface" }
        })
    };
    let layer_item = |x: f64, y: f64, node: serde_json::Value| {
        json!({
            "inset": { "top": y, "right": 0.0, "bottom": 0.0, "left": x },
            "node": node
        })
    };

    let spec = json!({
        "metadata": { "title": "Diagram Inline Cues" },
        "defaultPageSize": { "width": 320.0, "height": 220.0 },
        "themes": standard_themes(),
        "defaultTheme": "light",
        "pages": [{
            "type": "page",
            "id": "inline-cues",
            "root": {
                "type": "diagram",
                "label": "cues-diag",
                "child": {
                    "type": "box",
                    "width": 320.0,
                    "height": 220.0,
                    "child": {
                        "type": "layer",
                        "children": [
                            // conn 0: corridor overflowing top of diagram (y < 0)
                            layer_item(20.0, 10.0, card("c-a", 40.0, 20.0)),
                            layer_item(140.0, 10.0, card("c-b", 40.0, 20.0)),
                            // conn 1: bus overflowing right of diagram AND piercing `bus-mid`
                            layer_item(140.0, 80.0, card("b-hub", 40.0, 20.0)),
                            layer_item(220.0, 80.0, card("bus-mid", 30.0, 20.0)),
                            layer_item(270.0, 80.0, card("b-dst", 40.0, 20.0)),
                            // conn 2: edge with two overlapping unpainted/unlabeled labels (LabelLabel)
                            layer_item(20.0, 150.0, card("l-a", 40.0, 20.0)),
                            layer_item(220.0, 150.0, card("l-b", 40.0, 20.0))
                        ]
                    }
                },
                "connectors": [
                    {
                        "type": "edge",
                        "from": { "anchor": "c-a", "side": "top" },
                        "to": { "anchor": "c-b", "side": "top" },
                        "route": { "type": "corridor", "clearance": 24.0 },
                        "stroke": { "weight": 1.0, "color": "ink" }
                    },
                    {
                        "type": "bus",
                        "from": { "anchor": "b-hub", "side": "right" },
                        "branches": [{ "to": { "anchor": "b-dst", "side": "left" } }],
                        "bend": { "type": "offset", "value": 170.0 },
                        "stroke": { "weight": 1.0, "color": "ink" }
                    },
                    {
                        "type": "edge",
                        "from": { "anchor": "l-a", "side": "right" },
                        "to": { "anchor": "l-b", "side": "left" },
                        "stroke": { "weight": 1.0, "color": "ink" },
                        "labels": [
                            {
                                "at": 0.48,
                                "node": {
                                    "type": "box",
                                    "child": {
                                        "type": "text",
                                        "textStyle": "body",
                                        "runs": [{ "type": "text", "text": "Alpha" }]
                                    }
                                }
                            },
                            {
                                "at": 0.52,
                                "node": {
                                    "type": "box",
                                    "child": {
                                        "type": "text",
                                        "textStyle": "body",
                                        "runs": [{ "type": "text", "text": "Beta" }]
                                    }
                                }
                            }
                        ]
                    }
                ]
            }
        }]
    });

    let compiled = compile_value(&spec, &fonts, &images);
    let md = compiled
        .to_markdown(MarkdownView::Layout, &MarkdownOptions::default())
        .unwrap();

    // [conn 0]: overflow-only edge prints `| !OVERFLOW`.
    let conn0 = md
        .lines()
        .find(|l| l.contains("- [conn 0] `edge` c-a.top -> c-b.top"))
        .unwrap_or_else(|| panic!("missing conn 0 line in:\n{md}"));
    assert!(
        conn0.ends_with("| !OVERFLOW"),
        "expected inline !OVERFLOW on overflowing edge: {conn0}"
    );

    // [conn 1]: bus both overflowing and colliding prints `| !OVERFLOW, !CONNECTOR_COLLISION`.
    let conn1 = md
        .lines()
        .find(|l| l.contains("- [conn 1] `bus` b-hub.right -> [b-dst.left]"))
        .unwrap_or_else(|| panic!("missing conn 1 line in:\n{md}"));
    assert!(
        conn1.ends_with("| !OVERFLOW, !CONNECTOR_COLLISION"),
        "expected canonical `!OVERFLOW, !CONNECTOR_COLLISION` on conn 1: {conn1}"
    );

    // [conn 2]: both colliding unpainted/unlabeled LabelLabel roots stay uncollapsed with `| !CONNECTOR_COLLISION`.
    let lbl0 = md
        .lines()
        .find(|l| l.contains("- [conn 2 label 0] `box` ["))
        .unwrap_or_else(|| panic!("missing uncollapsed conn 2 label 0 line in:\n{md}"));
    assert!(
        lbl0.ends_with("| !CONNECTOR_COLLISION"),
        "expected inline !CONNECTOR_COLLISION on conn 2 label 0: {lbl0}"
    );
    let lbl1 = md
        .lines()
        .find(|l| l.contains("- [conn 2 label 1] `box` ["))
        .unwrap_or_else(|| panic!("missing uncollapsed conn 2 label 1 line in:\n{md}"));
    assert!(
        lbl1.ends_with("| !CONNECTOR_COLLISION"),
        "expected inline !CONNECTOR_COLLISION on conn 2 label 1: {lbl1}"
    );
}

#[test]
fn element_id_prevents_wrapper_collapse_and_renders_id_segment_in_markdown_and_debug_pdf() {
    use crate::DebugPdfOptions;

    let fonts = default_latin_fonts();
    let images = ImageAssets::new();

    // Unpainted, unlabeled, unanchored, diagnostic-free single-child `box` WITHOUT `id` collapses.
    let without_id_spec = json!({
        "defaultPageSize": { "width": 300.0, "height": 120.0 },
        "themes": standard_themes(),
        "defaultTheme": "light",
        "pages": [{
            "type": "page",
            "root": {
                "type": "box",
                "child": {
                    "type": "text",
                    "textStyle": "body",
                    "runs": [{ "type": "text", "text": "Plain content" }]
                }
            }
        }]
    });
    let compiled_without_id = compile_value(&without_id_spec, &fonts, &images);
    let md_without_id = compiled_without_id
        .to_markdown(MarkdownView::Layout, &MarkdownOptions::default())
        .unwrap();
    assert!(
        !md_without_id.contains("`box`"),
        "wrapper without id should collapse:\n{md_without_id}"
    );
    assert!(!md_without_id.contains("| id="));
    let debug_without_id = compiled_without_id
        .emit_debug_pdf(&DebugPdfOptions::default())
        .unwrap();

    // Same box WITH `id: "callout-wrap"` and theme switch must NOT collapse and renders `| id=` before `| theme=`.
    let with_id_spec = json!({
        "defaultPageSize": { "width": 300.0, "height": 120.0 },
        "themes": standard_themes(),
        "defaultTheme": "light",
        "pages": [{
            "type": "page",
            "root": {
                "type": "box",
                "id": "callout-wrap",
                "theme": "dark",
                "child": {
                    "type": "text",
                    "id": "callout-text",
                    "textStyle": "body",
                    "runs": [{ "type": "text", "text": "Plain content" }]
                }
            }
        }]
    });
    let compiled_with_id = compile_value(&with_id_spec, &fonts, &images);
    let md_with_id = compiled_with_id
        .to_markdown(MarkdownView::Layout, &MarkdownOptions::default())
        .unwrap();
    let box_line = md_with_id
        .lines()
        .find(|l| l.starts_with("- `box` ["))
        .unwrap_or_else(|| panic!("expected uncollapsed box with id in:\n{md_with_id}"));
    let id_pos = box_line
        .find("| id=callout-wrap")
        .unwrap_or_else(|| panic!("missing `| id=callout-wrap` in: {box_line}"));
    let theme_pos = box_line
        .find("| theme=dark")
        .unwrap_or_else(|| panic!("missing `| theme=dark` in: {box_line}"));
    assert!(
        id_pos < theme_pos,
        "expected `| id=` before `| theme=` in: {box_line}"
    );
    assert!(
        md_with_id.contains("`text` [") && md_with_id.contains("| id=callout-text"),
        "expected child text id in:\n{md_with_id}"
    );

    // Same wrapper without theme switch (child text carries `label` so leaf border is identical
    // between Collapsed and Expanded): verify `emit_debug_pdf(collapsed)` uncollapses the `id` box.
    let make_debug_spec = |with_id: bool| {
        let mut root = json!({
            "type": "box",
            "child": {
                "type": "text",
                "label": "inner-text",
                "textStyle": "body",
                "runs": [{ "type": "text", "text": "Plain content" }]
            }
        });
        if with_id {
            root["id"] = json!("callout-wrap");
        }
        json!({
            "defaultPageSize": { "width": 300.0, "height": 120.0 },
            "themes": standard_themes(),
            "defaultTheme": "light",
            "pages": [{
                "type": "page",
                "root": root
            }]
        })
    };
    let compiled_plain = compile_value(&make_debug_spec(false), &fonts, &images);
    let compiled_with_id_only = compile_value(&make_debug_spec(true), &fonts, &images);
    let debug_plain_collapsed = compiled_plain
        .emit_debug_pdf(&DebugPdfOptions::default())
        .unwrap();
    let debug_with_id_collapsed = compiled_with_id_only
        .emit_debug_pdf(&DebugPdfOptions::default())
        .unwrap();
    let debug_plain_expanded = compiled_plain
        .emit_debug_pdf(&DebugPdfOptions {
            pages: None,
            wrappers: WrapperDisplay::Expanded,
        })
        .unwrap();
    // Uncollapsing the id-bearing box in debug PDF matches Expanded rendering of the same tree
    // (proving uncollapse without extra pills/leaf borders) and differs from collapsed without id.
    assert_eq!(debug_with_id_collapsed, debug_plain_expanded);
    assert_ne!(debug_with_id_collapsed, debug_plain_collapsed);
    assert!(!debug_without_id.is_empty());
}

mod charts;
