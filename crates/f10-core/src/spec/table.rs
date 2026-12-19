//! Canonical `table` leaf and `Theme.tableStyles` JSON DTOs.

use serde::{Deserialize, Serialize};

use crate::spec::color::{FillSpec, GradientPointSpec, GradientStopSpec};
use crate::spec::node::{EdgesSpec, InlineSpec, TextAlign};

/// Canonical table border rule definition (`solid | dashed | dotted | double`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase", deny_unknown_fields)]
pub enum TableBorderSpec {
    Solid {
        weight: f32,
        color: String,
    },
    Dashed {
        weight: f32,
        color: String,
    },
    Dotted {
        weight: f32,
        color: String,
    },
    Double {
        weight: f32,
        gap: f32,
        color: String,
    },
}

/// Named table style definition inside `Theme.tableStyles`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TableStyleSpec {
    pub cell_padding: EdgesSpec,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub header_padding: Option<EdgesSpec>,
    #[serde(default)]
    pub valign: TextAlign,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub header_valign: Option<TextAlign>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub section_valign: Option<TextAlign>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub subtotal_valign: Option<TextAlign>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub total_valign: Option<TextAlign>,
    pub text_style: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub header_text_style: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub section_text_style: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub subtotal_text_style: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub total_text_style: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub base_fill: Option<FillSpec>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub header_fill: Option<FillSpec>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stripe_fill: Option<FillSpec>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub section_fill: Option<FillSpec>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub subtotal_fill: Option<FillSpec>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub total_fill: Option<FillSpec>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub top_rule: Option<TableBorderSpec>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bottom_rule: Option<TableBorderSpec>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub header_row_rule: Option<TableBorderSpec>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub header_bottom: Option<TableBorderSpec>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub row_rule: Option<TableBorderSpec>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub section_top: Option<TableBorderSpec>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub section_bottom: Option<TableBorderSpec>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub subtotal_top: Option<TableBorderSpec>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub subtotal_bottom: Option<TableBorderSpec>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub total_top: Option<TableBorderSpec>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub total_bottom: Option<TableBorderSpec>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub col_rule: Option<TableBorderSpec>,
}

/// Column width sizing mode inside `table` (`auto | pt | fr`).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase", deny_unknown_fields)]
pub enum TableColumnWidthSpec {
    Auto {},
    Pt { value: f32 },
    Fr { weight: f32 },
}

/// Column definition inside `TableSpec.columns`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TableColumnSpec {
    pub width: TableColumnWidthSpec,
    #[serde(default)]
    pub align: TextAlign,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fill: Option<FillSpec>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text_style: Option<String>,
}

/// Explicit per-cell fill override (`none` clears inherited fills).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase", deny_unknown_fields)]
pub enum CellFillSpec {
    None {},
    Solid {
        color: String,
    },
    LinearGradient {
        start: GradientPointSpec,
        end: GradientPointSpec,
        stops: Vec<GradientStopSpec>,
    },
}

/// Semantic row kind for body rows inside `TableSpec.rows`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TableRowKind {
    #[default]
    Data,
    Section,
    Subtotal,
    Total,
}

const fn default_table_col_span() -> u32 {
    1
}

/// Cell entry inside a `table` header or body row.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TableCellSpec {
    #[serde(default = "default_table_col_span")]
    pub col_span: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub align: Option<TextAlign>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub valign: Option<TextAlign>,
    #[serde(default)]
    pub indent: f32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fill: Option<CellFillSpec>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text_style: Option<String>,
    pub runs: Vec<InlineSpec>,
}

/// Header row entry inside `TableSpec.headers`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TableHeaderRowSpec {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fill: Option<FillSpec>,
    pub cells: Vec<TableCellSpec>,
}

/// Body row entry inside `TableSpec.rows`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TableRowSpec {
    #[serde(default)]
    pub kind: TableRowKind,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fill: Option<FillSpec>,
    pub cells: Vec<TableCellSpec>,
}

/// Canonical `table` presentation leaf specification.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TableSpec {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    pub table_style: String,
    pub columns: Vec<TableColumnSpec>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub headers: Vec<TableHeaderRowSpec>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rows: Vec<TableRowSpec>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
}

#[cfg(test)]
mod tests {
    use std::borrow::Borrow;

    use serde_json::json;

    use crate::spec::{
        CellFillSpec, EdgesSpec, FillSpec, GradientPointSpec, GradientStopSpec, TableBorderSpec,
        TableCellSpec, TableColumnSpec, TableColumnWidthSpec, TableHeaderRowSpec, TableRowKind,
        TableRowSpec, TableSpec, TableStyleId, TableStyleSpec, TextAlign,
    };

    #[test]
    fn table_style_id_exposes_display_borrow_as_ref_and_transparent_serde() {
        let id = TableStyleId::new_unchecked("financial".to_owned());
        assert_eq!(id.as_str(), "financial");
        assert_eq!(id.to_string(), "financial");
        assert_eq!(<TableStyleId as AsRef<str>>::as_ref(&id), "financial");
        assert_eq!(<TableStyleId as Borrow<str>>::borrow(&id), "financial");
        assert_eq!(serde_json::to_string(&id).unwrap(), "\"financial\"");
    }

    #[test]
    fn canonical_table_style_and_table_spec_round_trip_with_all_variants_and_defaults() {
        let full_style_json = json!({
            "cellPadding": { "top": 4.0, "right": 6.0, "bottom": 4.0, "left": 6.0 },
            "headerPadding": { "top": 6.0, "right": 6.0, "bottom": 6.0, "left": 6.0 },
            "valign": "center",
            "headerValign": "end",
            "sectionValign": "start",
            "subtotalValign": "center",
            "totalValign": "end",
            "textStyle": "tableBody",
            "headerTextStyle": "tableHeader",
            "sectionTextStyle": "tableSection",
            "subtotalTextStyle": "tableSubtotal",
            "totalTextStyle": "tableTotal",
            "baseFill": { "type": "solid", "color": "bg" },
            "headerFill": { "type": "solid", "color": "navy" },
            "stripeFill": { "type": "solid", "color": "tint" },
            "sectionFill": { "type": "solid", "color": "sectionBg" },
            "subtotalFill": { "type": "solid", "color": "subBg" },
            "totalFill": {
                "type": "linearGradient",
                "start": { "x": 0.0, "y": 0.0 },
                "end": { "x": 1.0, "y": 0.0 },
                "stops": [
                    { "offset": 0.0, "color": "tint" },
                    { "offset": 1.0, "color": "#e5e7eb" }
                ]
            },
            "topRule": { "type": "solid", "weight": 1.5, "color": "navy" },
            "bottomRule": { "type": "double", "weight": 0.75, "gap": 1.5, "color": "navy" },
            "headerRowRule": { "type": "dashed", "weight": 0.5, "color": "border" },
            "headerBottom": { "type": "solid", "weight": 1.0, "color": "navy" },
            "rowRule": { "type": "dotted", "weight": 0.5, "color": "border" },
            "sectionTop": { "type": "solid", "weight": 0.75, "color": "navy" },
            "sectionBottom": { "type": "dashed", "weight": 0.5, "color": "border" },
            "subtotalTop": { "type": "solid", "weight": 0.5, "color": "ink" },
            "subtotalBottom": { "type": "solid", "weight": 0.5, "color": "ink" },
            "totalTop": { "type": "solid", "weight": 1.0, "color": "ink" },
            "totalBottom": { "type": "double", "weight": 0.5, "gap": 1.0, "color": "ink" },
            "colRule": { "type": "solid", "weight": 0.5, "color": "border" }
        });

        let parsed_style: TableStyleSpec = serde_json::from_value(full_style_json).unwrap();
        assert_eq!(parsed_style.valign, TextAlign::Center);
        assert_eq!(parsed_style.header_valign, Some(TextAlign::End));
        assert_eq!(
            parsed_style.bottom_rule,
            Some(TableBorderSpec::Double {
                weight: 0.75,
                gap: 1.5,
                color: "navy".to_owned(),
            })
        );
        assert_eq!(
            parsed_style.header_row_rule,
            Some(TableBorderSpec::Dashed {
                weight: 0.5,
                color: "border".to_owned(),
            })
        );
        assert_eq!(
            parsed_style.row_rule,
            Some(TableBorderSpec::Dotted {
                weight: 0.5,
                color: "border".to_owned(),
            })
        );
        let serialized_style = serde_json::to_string(&parsed_style).unwrap();
        assert_eq!(
            serde_json::from_str::<TableStyleSpec>(&serialized_style).unwrap(),
            parsed_style
        );

        // Minimal TableStyleSpec verifies defaults & skip_serializing_if.
        let minimal_style: TableStyleSpec = serde_json::from_value(json!({
            "cellPadding": { "top": 2.0, "right": 4.0, "bottom": 2.0, "left": 4.0 },
            "textStyle": "body"
        }))
        .unwrap();
        assert_eq!(minimal_style.valign, TextAlign::Start);
        assert_eq!(minimal_style.header_padding, None);
        assert_eq!(minimal_style.top_rule, None);
        let minimal_style_str = serde_json::to_string(&minimal_style).unwrap();
        assert!(!minimal_style_str.contains("headerPadding"));
        assert!(!minimal_style_str.contains("topRule"));
        assert_eq!(
            serde_json::from_str::<TableStyleSpec>(&minimal_style_str).unwrap(),
            minimal_style
        );

        let full_table_json = json!({
            "tableStyle": "financial",
            "label": "income-statement",
            "columns": [
                { "width": { "type": "auto" } },
                { "width": { "type": "pt", "value": 80.0 }, "align": "end" },
                {
                    "width": { "type": "fr", "weight": 1.5 },
                    "align": "center",
                    "fill": { "type": "solid", "color": "tint" },
                    "color": "navy",
                    "textStyle": "mono"
                }
            ],
            "headers": [
                {
                    "fill": { "type": "solid", "color": "navy" },
                    "cells": [
                        { "runs": [{ "type": "text", "text": "Line Item" }] },
                        {
                            "colSpan": 2,
                            "align": "center",
                            "valign": "end",
                            "runs": [{ "type": "text", "text": "FY24–FY25" }]
                        }
                    ]
                }
            ],
            "rows": [
                {
                    "kind": "section",
                    "cells": [
                        {
                            "colSpan": 3,
                            "runs": [{ "type": "text", "text": "Revenue" }]
                        }
                    ]
                },
                {
                    "cells": [
                        {
                            "indent": 8.0,
                            "fill": { "type": "none" },
                            "runs": [{ "type": "text", "text": "Product" }]
                        },
                        {
                            "fill": { "type": "solid", "color": "#fef3c7" },
                            "color": "ink",
                            "textStyle": "mono",
                            "runs": [{ "type": "text", "text": "1,200" }]
                        },
                        {
                            "fill": {
                                "type": "linearGradient",
                                "start": { "x": 0.0, "y": 0.0 },
                                "end": { "x": 0.0, "y": 1.0 },
                                "stops": [
                                    { "offset": 0.0, "color": "bg" },
                                    { "offset": 1.0, "color": "tint" }
                                ]
                            },
                            "runs": [{ "type": "text", "text": "1,450" }]
                        }
                    ]
                },
                {
                    "kind": "subtotal",
                    "fill": { "type": "solid", "color": "subBg" },
                    "cells": [
                        { "runs": [{ "type": "text", "text": "Subtotal" }] },
                        { "runs": [{ "type": "text", "text": "1,200" }] },
                        { "fill": { "type": "none" }, "runs": [{ "type": "text", "text": "1,450" }] }
                    ]
                },
                {
                    "kind": "total",
                    "cells": [
                        { "runs": [{ "type": "text", "text": "Total" }] },
                        { "runs": [{ "type": "text", "text": "1,200" }] },
                        { "runs": [{ "type": "text", "text": "1,450" }] }
                    ]
                }
            ]
        });

        let parsed_table: TableSpec = serde_json::from_value(full_table_json).unwrap();
        assert_eq!(parsed_table.table_style, "financial");
        assert_eq!(parsed_table.label.as_deref(), Some("income-statement"));
        assert_eq!(parsed_table.columns[0].width, TableColumnWidthSpec::Auto {});
        assert_eq!(parsed_table.columns[0].align, TextAlign::Start);
        assert_eq!(parsed_table.columns[0].fill, None);
        assert_eq!(parsed_table.columns[0].color, None);
        assert_eq!(parsed_table.columns[0].text_style, None);
        assert_eq!(
            parsed_table.columns[1].width,
            TableColumnWidthSpec::Pt { value: 80.0 }
        );
        assert_eq!(
            parsed_table.columns[2].width,
            TableColumnWidthSpec::Fr { weight: 1.5 }
        );
        assert_eq!(
            parsed_table.columns[2].fill,
            Some(FillSpec::Solid {
                color: "tint".to_owned(),
            })
        );
        assert_eq!(parsed_table.columns[2].color.as_deref(), Some("navy"));
        assert_eq!(parsed_table.columns[2].text_style.as_deref(), Some("mono"));
        assert_eq!(parsed_table.headers[0].cells[0].col_span, 1);
        assert_eq!(parsed_table.headers[0].cells[0].indent, 0.0);
        assert_eq!(parsed_table.headers[0].cells[1].col_span, 2);
        assert_eq!(parsed_table.rows[0].kind, TableRowKind::Section);
        assert_eq!(parsed_table.rows[1].kind, TableRowKind::Data);
        assert_eq!(parsed_table.rows[1].cells[0].indent, 8.0);
        assert_eq!(
            parsed_table.rows[1].cells[0].fill,
            Some(CellFillSpec::None {})
        );
        assert_eq!(
            parsed_table.rows[1].cells[1].fill,
            Some(CellFillSpec::Solid {
                color: "#fef3c7".to_owned(),
            })
        );
        assert_eq!(
            parsed_table.rows[1].cells[2].fill,
            Some(CellFillSpec::LinearGradient {
                start: GradientPointSpec { x: 0.0, y: 0.0 },
                end: GradientPointSpec { x: 0.0, y: 1.0 },
                stops: vec![
                    GradientStopSpec {
                        offset: 0.0,
                        color: "bg".to_owned(),
                    },
                    GradientStopSpec {
                        offset: 1.0,
                        color: "tint".to_owned(),
                    },
                ],
            })
        );
        assert_eq!(parsed_table.rows[2].kind, TableRowKind::Subtotal);
        assert_eq!(parsed_table.rows[3].kind, TableRowKind::Total);

        let serialized_table = serde_json::to_string(&parsed_table).unwrap();
        assert_eq!(
            serde_json::from_str::<TableSpec>(&serialized_table).unwrap(),
            parsed_table
        );

        // Omitted `headers` / `rows` default empty and are omitted on serialize.
        let header_only: TableSpec = serde_json::from_value(json!({
            "tableStyle": "basic",
            "columns": [{ "width": { "type": "auto" } }],
            "headers": [{ "cells": [{ "runs": [] }] }]
        }))
        .unwrap();
        assert!(header_only.rows.is_empty());
        let header_only_str = serde_json::to_string(&header_only).unwrap();
        assert!(!header_only_str.contains("\"rows\""));
        assert!(!header_only_str.contains("\"label\""));
        assert!(!header_only_str.contains("\"color\""));
        assert!(!header_only_str.contains("\"textStyle\""));
        assert_eq!(
            serde_json::from_str::<TableSpec>(&header_only_str).unwrap(),
            header_only
        );

        let body_only: TableSpec = serde_json::from_value(json!({
            "tableStyle": "basic",
            "columns": [{ "width": { "type": "auto" } }],
            "rows": [{ "cells": [{ "runs": [] }] }]
        }))
        .unwrap();
        assert!(body_only.headers.is_empty());
        let body_only_str = serde_json::to_string(&body_only).unwrap();
        assert!(!body_only_str.contains("\"headers\""));
        assert_eq!(
            serde_json::from_str::<TableSpec>(&body_only_str).unwrap(),
            body_only
        );
    }

    #[test]
    fn table_dtos_reject_unknown_fields_shorthands_border_mismatches_and_missing_required() {
        // TableBorderSpec: unknown fields, `gap` on non-double, missing `gap` on double, shorthand.
        for bad_border in [
            json!({ "type": "solid", "weight": 1.0, "color": "ink", "extra": 1 }),
            json!({ "type": "solid", "weight": 1.0, "gap": 1.0, "color": "ink" }),
            json!({ "type": "dashed", "weight": 1.0, "gap": 1.0, "color": "ink" }),
            json!({ "type": "dotted", "weight": 1.0, "gap": 1.0, "color": "ink" }),
            json!({ "type": "double", "weight": 1.0, "color": "ink" }),
            json!({ "type": "double", "weight": 1.0, "gap": 1.0, "color": "ink", "extra": 1 }),
            json!("1pt solid #000"),
        ] {
            assert!(
                serde_json::from_value::<TableBorderSpec>(bad_border.clone()).is_err(),
                "expected TableBorderSpec rejection for {bad_border}"
            );
        }

        // TableColumnWidthSpec: unknown fields and shorthand strings.
        for bad_width in [
            json!({ "type": "auto", "extra": 1 }),
            json!({ "type": "pt", "value": 40.0, "extra": 1 }),
            json!({ "type": "fr", "weight": 1.0, "extra": 1 }),
            json!("auto"),
            json!("1fr"),
            json!(80.0),
        ] {
            assert!(
                serde_json::from_value::<TableColumnWidthSpec>(bad_width.clone()).is_err(),
                "expected TableColumnWidthSpec rejection for {bad_width}"
            );
        }

        // CellFillSpec: unknown fields and shorthand strings.
        for bad_fill in [
            json!({ "type": "none", "extra": 1 }),
            json!({ "type": "solid", "color": "ink", "extra": 1 }),
            json!({
                "type": "linearGradient",
                "start": { "x": 0.0, "y": 0.0 },
                "end": { "x": 1.0, "y": 0.0 },
                "stops": [],
                "extra": 1
            }),
            json!("none"),
            json!("#ffffff"),
        ] {
            assert!(
                serde_json::from_value::<CellFillSpec>(bad_fill.clone()).is_err(),
                "expected CellFillSpec rejection for {bad_fill}"
            );
        }

        // TableStyleSpec: missing required (`cellPadding`, `textStyle`) and unknown fields.
        for bad_style in [
            json!({ "textStyle": "body" }),
            json!({ "cellPadding": { "top": 2.0, "right": 2.0, "bottom": 2.0, "left": 2.0 } }),
            json!({
                "cellPadding": { "top": 2.0, "right": 2.0, "bottom": 2.0, "left": 2.0 },
                "textStyle": "body",
                "extra": true
            }),
            json!({
                "cellPadding": 4.0,
                "textStyle": "body"
            }),
            json!({
                "cellPadding": { "top": 2.0, "right": 2.0, "bottom": 2.0, "left": 2.0 },
                "textStyle": "body",
                "valign": "stretch"
            }),
        ] {
            assert!(
                serde_json::from_value::<TableStyleSpec>(bad_style.clone()).is_err(),
                "expected TableStyleSpec rejection for {bad_style}"
            );
        }

        // TableColumnSpec, TableCellSpec, TableHeaderRowSpec, TableRowSpec, TableSpec rejections.
        assert!(
            serde_json::from_value::<TableColumnSpec>(json!({
                "width": { "type": "auto" },
                "extra": 1
            }))
            .is_err()
        );
        assert!(
            serde_json::from_value::<TableColumnSpec>(json!({
                "width": { "type": "auto" },
                "align": "stretch"
            }))
            .is_err()
        );

        for bad_cell in [
            json!({}),
            json!({ "runs": [], "extra": 1 }),
            json!({ "runs": [], "rowSpan": 2 }),
            json!({ "runs": [], "align": "stretch" }),
            json!({ "runs": [], "valign": "stretch" }),
        ] {
            assert!(
                serde_json::from_value::<TableCellSpec>(bad_cell.clone()).is_err(),
                "expected TableCellSpec rejection for {bad_cell}"
            );
        }

        assert!(
            serde_json::from_value::<TableHeaderRowSpec>(json!({ "cells": [], "extra": 1 }))
                .is_err()
        );
        assert!(
            serde_json::from_value::<TableHeaderRowSpec>(json!({ "cells": [], "kind": "data" }))
                .is_err()
        );
        assert!(
            serde_json::from_value::<TableRowSpec>(json!({ "cells": [], "extra": 1 })).is_err()
        );
        assert!(
            serde_json::from_value::<TableRowSpec>(json!({ "cells": [], "kind": "header" }))
                .is_err()
        );

        for bad_table in [
            json!({ "columns": [{ "width": { "type": "auto" } }] }),
            json!({ "tableStyle": "basic" }),
            json!({
                "tableStyle": "basic",
                "columns": [{ "width": { "type": "auto" } }],
                "extra": 1
            }),
        ] {
            assert!(
                serde_json::from_value::<TableSpec>(bad_table.clone()).is_err(),
                "expected TableSpec rejection for {bad_table}"
            );
        }

        // Ensure `EdgesSpec` field names remain canonical.
        assert_eq!(
            EdgesSpec {
                top: 1.0,
                right: 2.0,
                bottom: 3.0,
                left: 4.0,
            },
            serde_json::from_value::<EdgesSpec>(
                json!({ "top": 1.0, "right": 2.0, "bottom": 3.0, "left": 4.0 })
            )
            .unwrap()
        );
    }
}
