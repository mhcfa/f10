//! Pass 1 validation and lowering for `TableStyleSpec` and `TableSpec`.

use std::num::NonZeroU32;

use indexmap::IndexMap;

use crate::compiler::ingest::validate::{
    ActiveTheme, PageSpanRegistry, validate_color_spec, validate_edges, validate_fill,
    validate_inlines, validate_linear_gradient, validate_non_empty_identifier,
    validate_non_negative_pt, validate_optional_label, validate_positive_f32, validate_positive_pt,
    validate_text_style_ref,
};
use crate::compiler::ingest::{ValidatedEdges, ValidatedFill, ValidatedInline, ValidatedTheme};
use crate::error::F10Error;
use crate::geometry::Pt;
use crate::spec::{
    CellFillSpec, ColorSpec, PageId, TableBorderSpec, TableCellSpec, TableColumnWidthSpec,
    TableRowKind, TableSpec, TableStyleId, TableStyleSpec, TextAlign, TextStyleId, ThemeId,
};

/// Validated Pass 1 table border definition (`Solid | Dashed | Dotted | Double`).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) enum ValidatedTableBorder {
    Solid {
        weight: Pt,
        color: ColorSpec,
    },
    Dashed {
        weight: Pt,
        color: ColorSpec,
    },
    Dotted {
        weight: Pt,
        color: ColorSpec,
    },
    Double {
        weight: Pt,
        gap: Pt,
        color: ColorSpec,
    },
}

/// Validated Pass 1 named table style (`Theme.tableStyles` entry).
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ValidatedTableStyle {
    pub cell_padding: ValidatedEdges,
    pub header_padding: Option<ValidatedEdges>,
    pub valign: TextAlign,
    pub header_valign: Option<TextAlign>,
    pub section_valign: Option<TextAlign>,
    pub subtotal_valign: Option<TextAlign>,
    pub total_valign: Option<TextAlign>,
    pub text_style: TextStyleId,
    pub header_text_style: Option<TextStyleId>,
    pub section_text_style: Option<TextStyleId>,
    pub subtotal_text_style: Option<TextStyleId>,
    pub total_text_style: Option<TextStyleId>,
    pub base_fill: Option<ValidatedFill>,
    pub header_fill: Option<ValidatedFill>,
    pub stripe_fill: Option<ValidatedFill>,
    pub section_fill: Option<ValidatedFill>,
    pub subtotal_fill: Option<ValidatedFill>,
    pub total_fill: Option<ValidatedFill>,
    pub top_rule: Option<ValidatedTableBorder>,
    pub bottom_rule: Option<ValidatedTableBorder>,
    pub header_row_rule: Option<ValidatedTableBorder>,
    pub header_bottom: Option<ValidatedTableBorder>,
    pub row_rule: Option<ValidatedTableBorder>,
    pub section_top: Option<ValidatedTableBorder>,
    pub section_bottom: Option<ValidatedTableBorder>,
    pub subtotal_top: Option<ValidatedTableBorder>,
    pub subtotal_bottom: Option<ValidatedTableBorder>,
    pub total_top: Option<ValidatedTableBorder>,
    pub total_bottom: Option<ValidatedTableBorder>,
    pub col_rule: Option<ValidatedTableBorder>,
}

/// Validated column width sizing mode (`Auto | Pt | Fr`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum ValidatedTableColumnWidth {
    Auto,
    Pt(Pt),
    Fr(f32),
}

impl ValidatedTableColumnWidth {
    pub(crate) const fn is_auto(self) -> bool {
        match self {
            Self::Auto => true,
            Self::Pt(_) | Self::Fr(_) => false,
        }
    }

    pub(crate) const fn is_flexible(self) -> bool {
        match self {
            Self::Fr(_) => true,
            Self::Auto | Self::Pt(_) => false,
        }
    }
}

/// Validated table column definition.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ValidatedTableColumn {
    pub width: ValidatedTableColumnWidth,
    pub align: TextAlign,
    pub fill: Option<ValidatedFill>,
    pub color: Option<ColorSpec>,
    pub text_style: Option<TextStyleId>,
}

/// Validated explicit cell fill override (`Clear` corresponds to `CellFillSpec::None {}`).
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum ValidatedCellFill {
    Clear,
    Fill(ValidatedFill),
}

/// Validated cell inside a table header or body row.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ValidatedTableCell {
    pub col_start: usize,
    pub col_span: NonZeroU32,
    pub align: Option<TextAlign>,
    pub valign: Option<TextAlign>,
    pub indent: Pt,
    pub fill: Option<ValidatedCellFill>,
    pub color: Option<ColorSpec>,
    pub text_style: Option<TextStyleId>,
    pub runs: Vec<ValidatedInline>,
}

/// Validated header row entry.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ValidatedTableHeaderRow {
    pub fill: Option<ValidatedFill>,
    pub cells: Vec<ValidatedTableCell>,
}

/// Validated body row entry.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ValidatedTableRow {
    pub kind: TableRowKind,
    pub fill: Option<ValidatedFill>,
    pub cells: Vec<ValidatedTableCell>,
}

/// Validated Pass 1 `table` leaf.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ValidatedTable {
    pub table_style: TableStyleId,
    pub columns: Vec<ValidatedTableColumn>,
    pub headers: Vec<ValidatedTableHeaderRow>,
    pub rows: Vec<ValidatedTableRow>,
}

/// Validates a canonical `TableStyleSpec` against an active `ValidatedTheme`.
pub(crate) fn validate_table_style(
    spec: &TableStyleSpec,
    theme_id: &ThemeId,
    theme: &ValidatedTheme,
    ast_path: &str,
) -> Result<ValidatedTableStyle, F10Error> {
    let active_theme = ActiveTheme {
        id: theme_id,
        theme,
    };

    let cell_padding = validate_edges(&spec.cell_padding, &format!("{ast_path}.cellPadding"))?;
    let header_padding = match &spec.header_padding {
        Some(edges) => Some(validate_edges(edges, &format!("{ast_path}.headerPadding"))?),
        None => None,
    };

    let text_style = validate_text_style_ref(
        &spec.text_style,
        active_theme,
        &format!("{ast_path}.textStyle"),
    )?;
    let header_text_style = validate_optional_text_style_ref(
        spec.header_text_style.as_deref(),
        active_theme,
        &format!("{ast_path}.headerTextStyle"),
    )?;
    let section_text_style = validate_optional_text_style_ref(
        spec.section_text_style.as_deref(),
        active_theme,
        &format!("{ast_path}.sectionTextStyle"),
    )?;
    let subtotal_text_style = validate_optional_text_style_ref(
        spec.subtotal_text_style.as_deref(),
        active_theme,
        &format!("{ast_path}.subtotalTextStyle"),
    )?;
    let total_text_style = validate_optional_text_style_ref(
        spec.total_text_style.as_deref(),
        active_theme,
        &format!("{ast_path}.totalTextStyle"),
    )?;

    let base_fill = validate_optional_fill(
        spec.base_fill.as_ref(),
        active_theme,
        &format!("{ast_path}.baseFill"),
    )?;
    let header_fill = validate_optional_fill(
        spec.header_fill.as_ref(),
        active_theme,
        &format!("{ast_path}.headerFill"),
    )?;
    let stripe_fill = validate_optional_fill(
        spec.stripe_fill.as_ref(),
        active_theme,
        &format!("{ast_path}.stripeFill"),
    )?;
    let section_fill = validate_optional_fill(
        spec.section_fill.as_ref(),
        active_theme,
        &format!("{ast_path}.sectionFill"),
    )?;
    let subtotal_fill = validate_optional_fill(
        spec.subtotal_fill.as_ref(),
        active_theme,
        &format!("{ast_path}.subtotalFill"),
    )?;
    let total_fill = validate_optional_fill(
        spec.total_fill.as_ref(),
        active_theme,
        &format!("{ast_path}.totalFill"),
    )?;

    let top_rule = validate_optional_border(
        spec.top_rule.as_ref(),
        active_theme,
        &format!("{ast_path}.topRule"),
    )?;
    let bottom_rule = validate_optional_border(
        spec.bottom_rule.as_ref(),
        active_theme,
        &format!("{ast_path}.bottomRule"),
    )?;
    let header_row_rule = validate_optional_border(
        spec.header_row_rule.as_ref(),
        active_theme,
        &format!("{ast_path}.headerRowRule"),
    )?;
    let header_bottom = validate_optional_border(
        spec.header_bottom.as_ref(),
        active_theme,
        &format!("{ast_path}.headerBottom"),
    )?;
    let row_rule = validate_optional_border(
        spec.row_rule.as_ref(),
        active_theme,
        &format!("{ast_path}.rowRule"),
    )?;
    let section_top = validate_optional_border(
        spec.section_top.as_ref(),
        active_theme,
        &format!("{ast_path}.sectionTop"),
    )?;
    let section_bottom = validate_optional_border(
        spec.section_bottom.as_ref(),
        active_theme,
        &format!("{ast_path}.sectionBottom"),
    )?;
    let subtotal_top = validate_optional_border(
        spec.subtotal_top.as_ref(),
        active_theme,
        &format!("{ast_path}.subtotalTop"),
    )?;
    let subtotal_bottom = validate_optional_border(
        spec.subtotal_bottom.as_ref(),
        active_theme,
        &format!("{ast_path}.subtotalBottom"),
    )?;
    let total_top = validate_optional_border(
        spec.total_top.as_ref(),
        active_theme,
        &format!("{ast_path}.totalTop"),
    )?;
    let total_bottom = validate_optional_border(
        spec.total_bottom.as_ref(),
        active_theme,
        &format!("{ast_path}.totalBottom"),
    )?;
    let col_rule = validate_optional_border(
        spec.col_rule.as_ref(),
        active_theme,
        &format!("{ast_path}.colRule"),
    )?;

    Ok(ValidatedTableStyle {
        cell_padding,
        header_padding,
        valign: spec.valign,
        header_valign: spec.header_valign,
        section_valign: spec.section_valign,
        subtotal_valign: spec.subtotal_valign,
        total_valign: spec.total_valign,
        text_style,
        header_text_style,
        section_text_style,
        subtotal_text_style,
        total_text_style,
        base_fill,
        header_fill,
        stripe_fill,
        section_fill,
        subtotal_fill,
        total_fill,
        top_rule,
        bottom_rule,
        header_row_rule,
        header_bottom,
        row_rule,
        section_top,
        section_bottom,
        subtotal_top,
        subtotal_bottom,
        total_top,
        total_bottom,
        col_rule,
    })
}

/// Validates a canonical `TableSpec` against the active theme and page ID registry.
pub(crate) fn validate_table(
    spec: &TableSpec,
    ast_path: &str,
    theme_id: &ThemeId,
    theme: &ValidatedTheme,
    page_index_by_id: &IndexMap<PageId, usize>,
    span_registry: &mut PageSpanRegistry<'_>,
) -> Result<(Option<String>, ValidatedTable), F10Error> {
    let active_theme = ActiveTheme {
        id: theme_id,
        theme,
    };

    let label = validate_optional_label(spec.label.as_deref(), ast_path)?;

    let style_path = format!("{ast_path}.tableStyle");
    validate_non_empty_identifier(&spec.table_style, &style_path)?;
    if !theme.table_styles.contains_key(spec.table_style.as_str()) {
        return Err(F10Error::UnknownTableStyle {
            ast_path: style_path,
            theme: theme_id.as_str().to_owned(),
            style: spec.table_style.clone(),
        });
    }
    let table_style = TableStyleId::new_unchecked(spec.table_style.clone());

    let columns_path = format!("{ast_path}.columns");
    if spec.columns.is_empty() {
        return Err(F10Error::InvalidTable {
            ast_path: columns_path,
            reason: "table `columns` must contain at least one column".to_owned(),
        });
    }

    let mut columns = Vec::with_capacity(spec.columns.len());
    for (idx, col) in spec.columns.iter().enumerate() {
        let col_path = format!("{columns_path}[{idx}]");
        let width = match col.width {
            TableColumnWidthSpec::Auto {} => ValidatedTableColumnWidth::Auto,
            TableColumnWidthSpec::Pt { value } => ValidatedTableColumnWidth::Pt(
                validate_non_negative_pt(value, &format!("{col_path}.width.value"))?,
            ),
            TableColumnWidthSpec::Fr { weight } => ValidatedTableColumnWidth::Fr(
                validate_positive_f32(weight, &format!("{col_path}.width.weight"))?,
            ),
        };
        let fill =
            validate_optional_fill(col.fill.as_ref(), active_theme, &format!("{col_path}.fill"))?;
        let color = validate_optional_color_spec(
            col.color.as_deref(),
            active_theme,
            &format!("{col_path}.color"),
        )?;
        let text_style = validate_optional_text_style_ref(
            col.text_style.as_deref(),
            active_theme,
            &format!("{col_path}.textStyle"),
        )?;
        columns.push(ValidatedTableColumn {
            width,
            align: col.align,
            fill,
            color,
            text_style,
        });
    }

    if spec.headers.is_empty() && spec.rows.is_empty() {
        return Err(F10Error::InvalidTable {
            ast_path: ast_path.to_owned(),
            reason: "table must contain at least one header or body row".to_owned(),
        });
    }

    let col_count = columns.len();

    let mut headers = Vec::with_capacity(spec.headers.len());
    for (h_idx, header) in spec.headers.iter().enumerate() {
        let row_path = format!("{ast_path}.headers[{h_idx}]");
        let fill = validate_optional_fill(
            header.fill.as_ref(),
            active_theme,
            &format!("{row_path}.fill"),
        )?;
        let cells = validate_row_cells(
            &header.cells,
            col_count,
            &format!("{row_path}.cells"),
            active_theme,
            page_index_by_id,
            span_registry,
        )?;
        headers.push(ValidatedTableHeaderRow { fill, cells });
    }

    let mut rows = Vec::with_capacity(spec.rows.len());
    for (r_idx, row) in spec.rows.iter().enumerate() {
        let row_path = format!("{ast_path}.rows[{r_idx}]");
        let fill =
            validate_optional_fill(row.fill.as_ref(), active_theme, &format!("{row_path}.fill"))?;
        let cells_path = format!("{row_path}.cells");
        let cells = validate_row_cells(
            &row.cells,
            col_count,
            &cells_path,
            active_theme,
            page_index_by_id,
            span_registry,
        )?;

        if fill.is_some() {
            for (cell_idx, cell) in cells.iter().enumerate() {
                if cell.col_span.get() == 1
                    && cell.fill.is_none()
                    && columns
                        .get(cell.col_start)
                        .is_some_and(|col| col.fill.is_some())
                {
                    return Err(F10Error::TableFillConflict {
                        ast_path: format!("{cells_path}[{cell_idx}]"),
                        row: r_idx,
                        col: cell.col_start,
                    });
                }
            }
        }

        rows.push(ValidatedTableRow {
            kind: row.kind,
            fill,
            cells,
        });
    }

    Ok((
        label,
        ValidatedTable {
            table_style,
            columns,
            headers,
            rows,
        },
    ))
}

fn validate_row_cells(
    cells: &[TableCellSpec],
    col_count: usize,
    cells_path: &str,
    active_theme: ActiveTheme<'_>,
    page_index_by_id: &IndexMap<PageId, usize>,
    span_registry: &mut PageSpanRegistry<'_>,
) -> Result<Vec<ValidatedTableCell>, F10Error> {
    let mut validated = Vec::with_capacity(cells.len());
    let mut span_sum: u64 = 0;

    for (idx, cell) in cells.iter().enumerate() {
        let cell_path = format!("{cells_path}[{idx}]");
        let col_span = NonZeroU32::new(cell.col_span).ok_or_else(|| F10Error::InvalidValue {
            ast_path: format!("{cell_path}.colSpan"),
            reason: "table cell `colSpan` must be >= 1".to_owned(),
        })?;
        let col_start = usize::try_from(span_sum).unwrap_or(usize::MAX);
        span_sum = span_sum.saturating_add(u64::from(col_span.get()));

        let indent = validate_non_negative_pt(cell.indent, &format!("{cell_path}.indent"))?;
        let fill = match &cell.fill {
            None => None,
            Some(CellFillSpec::None {}) => Some(ValidatedCellFill::Clear),
            Some(CellFillSpec::Solid { color }) => {
                let validated_color = validate_color_spec(
                    color,
                    active_theme.id,
                    &active_theme.theme.colors,
                    &format!("{cell_path}.fill.color"),
                )?;
                Some(ValidatedCellFill::Fill(ValidatedFill::Solid(
                    validated_color,
                )))
            }
            Some(CellFillSpec::LinearGradient { start, end, stops }) => {
                let validated_fill = validate_linear_gradient(
                    *start,
                    *end,
                    stops,
                    active_theme,
                    &format!("{cell_path}.fill"),
                )?;
                Some(ValidatedCellFill::Fill(validated_fill))
            }
        };
        let color = validate_optional_color_spec(
            cell.color.as_deref(),
            active_theme,
            &format!("{cell_path}.color"),
        )?;
        let text_style = validate_optional_text_style_ref(
            cell.text_style.as_deref(),
            active_theme,
            &format!("{cell_path}.textStyle"),
        )?;
        let runs = validate_inlines(
            &cell.runs,
            &format!("{cell_path}.runs"),
            active_theme,
            page_index_by_id,
            span_registry,
        )?;

        validated.push(ValidatedTableCell {
            col_start,
            col_span,
            align: cell.align,
            valign: cell.valign,
            indent,
            fill,
            color,
            text_style,
            runs,
        });
    }

    let expected = col_count as u64;
    if span_sum != expected {
        return Err(F10Error::InvalidTable {
            ast_path: cells_path.to_owned(),
            reason: format!(
                "row `colSpan` sum ({span_sum}) does not equal table column count ({col_count})"
            ),
        });
    }

    Ok(validated)
}

fn validate_optional_color_spec(
    raw: Option<&str>,
    active_theme: ActiveTheme<'_>,
    ast_path: &str,
) -> Result<Option<ColorSpec>, F10Error> {
    match raw {
        Some(color) => Ok(Some(validate_color_spec(
            color,
            active_theme.id,
            &active_theme.theme.colors,
            ast_path,
        )?)),
        None => Ok(None),
    }
}

fn validate_optional_text_style_ref(
    raw: Option<&str>,
    active_theme: ActiveTheme<'_>,
    ast_path: &str,
) -> Result<Option<TextStyleId>, F10Error> {
    match raw {
        Some(style) => Ok(Some(validate_text_style_ref(
            style,
            active_theme,
            ast_path,
        )?)),
        None => Ok(None),
    }
}

fn validate_optional_fill(
    fill: Option<&crate::spec::FillSpec>,
    active_theme: ActiveTheme<'_>,
    ast_path: &str,
) -> Result<Option<ValidatedFill>, F10Error> {
    match fill {
        Some(spec) => Ok(Some(validate_fill(spec, active_theme, ast_path)?)),
        None => Ok(None),
    }
}

fn validate_optional_border(
    border: Option<&TableBorderSpec>,
    active_theme: ActiveTheme<'_>,
    ast_path: &str,
) -> Result<Option<ValidatedTableBorder>, F10Error> {
    match border {
        Some(spec) => Ok(Some(validate_table_border(spec, active_theme, ast_path)?)),
        None => Ok(None),
    }
}

fn validate_table_border(
    spec: &TableBorderSpec,
    active_theme: ActiveTheme<'_>,
    border_path: &str,
) -> Result<ValidatedTableBorder, F10Error> {
    match spec {
        TableBorderSpec::Solid { weight, color } => Ok(ValidatedTableBorder::Solid {
            weight: validate_positive_pt(*weight, &format!("{border_path}.weight"))?,
            color: validate_color_spec(
                color,
                active_theme.id,
                &active_theme.theme.colors,
                &format!("{border_path}.color"),
            )?,
        }),
        TableBorderSpec::Dashed { weight, color } => Ok(ValidatedTableBorder::Dashed {
            weight: validate_positive_pt(*weight, &format!("{border_path}.weight"))?,
            color: validate_color_spec(
                color,
                active_theme.id,
                &active_theme.theme.colors,
                &format!("{border_path}.color"),
            )?,
        }),
        TableBorderSpec::Dotted { weight, color } => Ok(ValidatedTableBorder::Dotted {
            weight: validate_positive_pt(*weight, &format!("{border_path}.weight"))?,
            color: validate_color_spec(
                color,
                active_theme.id,
                &active_theme.theme.colors,
                &format!("{border_path}.color"),
            )?,
        }),
        TableBorderSpec::Double { weight, gap, color } => Ok(ValidatedTableBorder::Double {
            weight: validate_positive_pt(*weight, &format!("{border_path}.weight"))?,
            gap: validate_non_negative_pt(*gap, &format!("{border_path}.gap"))?,
            color: validate_color_spec(
                color,
                active_theme.id,
                &active_theme.theme.colors,
                &format!("{border_path}.color"),
            )?,
        }),
    }
}

#[cfg(test)]
mod tests {
    use indexmap::IndexMap;
    use serde_json::json;

    use crate::compiler::ingest::table::{
        ValidatedCellFill, ValidatedTableBorder, ValidatedTableColumnWidth, validate_table_style,
    };
    use crate::compiler::ingest::{ValidatedFill, ValidatedTextStyle, ValidatedTheme};
    use crate::error::{ErrorCode, F10Error, NestedInlineKind};
    use crate::geometry::Pt;
    use crate::spec::{
        ColorId, ColorSpec, FontRoleId, PageId, Rgba, TableSpec, TableStyleId, TableStyleSpec,
        TextStyleId, ThemeId,
    };

    fn sample_theme() -> (ThemeId, ValidatedTheme) {
        let theme_id = ThemeId::new_unchecked("light".to_owned());
        let mut colors = IndexMap::new();
        colors.insert(
            ColorId::new_unchecked("ink".to_owned()),
            Rgba {
                r: 0x11,
                g: 0x18,
                b: 0x27,
                a: 0xff,
            },
        );
        colors.insert(
            ColorId::new_unchecked("bg".to_owned()),
            Rgba {
                r: 0xff,
                g: 0xff,
                b: 0xff,
                a: 0xff,
            },
        );
        colors.insert(
            ColorId::new_unchecked("tint".to_owned()),
            Rgba {
                r: 0xf3,
                g: 0xf4,
                b: 0xf6,
                a: 0xff,
            },
        );
        colors.insert(
            ColorId::new_unchecked("navy".to_owned()),
            Rgba {
                r: 0x1e,
                g: 0x3a,
                b: 0x8a,
                a: 0xff,
            },
        );

        let mut fonts = IndexMap::new();
        fonts.insert(
            FontRoleId::new_unchecked("sans".to_owned()),
            vec!["Instrument Sans".to_owned()],
        );

        let mut text_styles = IndexMap::new();
        for name in ["body", "header", "section", "subtotal", "total"] {
            text_styles.insert(
                TextStyleId::new_unchecked(name.to_owned()),
                ValidatedTextStyle {
                    font_role: FontRoleId::new_unchecked("sans".to_owned()),
                    size: Pt::positive("size", 10.0).unwrap(),
                    weight: 400,
                    italic: false,
                    leading: Pt::positive("leading", 14.0).unwrap(),
                    letter_spacing: Pt::ZERO,
                    color: ColorSpec::Token(ColorId::new_unchecked("ink".to_owned())),
                    strong_weight: None,
                    strong_color: None,
                    link_color: None,
                    link_underline: false,
                    tnum: false,
                },
            );
        }

        let mut theme = ValidatedTheme {
            colors,
            fonts,
            text_styles,
            table_styles: IndexMap::new(),
            chart: None,
        };
        let style_spec: TableStyleSpec = serde_json::from_value(json!({
            "cellPadding": { "top": 4.0, "right": 6.0, "bottom": 4.0, "left": 6.0 },
            "textStyle": "body",
            "sectionFill": { "type": "solid", "color": "tint" },
            "bottomRule": { "type": "double", "weight": 0.5, "gap": -0.0, "color": "navy" }
        }))
        .unwrap();
        let validated = validate_table_style(
            &style_spec,
            &theme_id,
            &theme,
            "themes[\"light\"].tableStyles[\"financial\"]",
        )
        .unwrap();
        theme.table_styles.insert(
            TableStyleId::new_unchecked("financial".to_owned()),
            validated,
        );

        (theme_id, theme)
    }

    fn sample_pages() -> IndexMap<PageId, usize> {
        let mut map = IndexMap::new();
        map.insert(PageId::new_unchecked("summary".to_owned()), 0);
        map.insert(PageId::new_unchecked("appendix".to_owned()), 1);
        map
    }

    fn validate_table(
        spec: &TableSpec,
        ast_path: &str,
        theme_id: &ThemeId,
        theme: &ValidatedTheme,
        page_index_by_id: &IndexMap<PageId, usize>,
    ) -> Result<(Option<String>, super::ValidatedTable), crate::error::F10Error> {
        let mut seen = indexmap::IndexSet::new();
        let mut reg = super::PageSpanRegistry {
            page: std::num::NonZeroU32::MIN,
            seen: &mut seen,
        };
        super::validate_table(spec, ast_path, theme_id, theme, page_index_by_id, &mut reg)
    }

    #[test]
    fn validate_table_style_checks_padding_borders_text_styles_and_fills() {
        let (theme_id, theme) = sample_theme();
        let style_path = "themes[\"light\"].tableStyles[\"fin\"]";

        // Valid style with `-0.0` gap normalizes cleanly to `+0.0`.
        let valid_spec: TableStyleSpec = serde_json::from_value(json!({
            "cellPadding": { "top": -0.0, "right": 4.0, "bottom": 4.0, "left": 4.0 },
            "headerPadding": { "top": 6.0, "right": 4.0, "bottom": 6.0, "left": 4.0 },
            "textStyle": "body",
            "headerTextStyle": "header",
            "sectionTextStyle": "section",
            "subtotalTextStyle": "subtotal",
            "totalTextStyle": "total",
            "topRule": { "type": "solid", "weight": 1.0, "color": "navy" },
            "headerRowRule": { "type": "dashed", "weight": 0.5, "color": "#111827" },
            "rowRule": { "type": "dotted", "weight": 0.5, "color": "ink" },
            "bottomRule": { "type": "double", "weight": 0.5, "gap": 0.0, "color": "navy" }
        }))
        .unwrap();
        let validated = validate_table_style(&valid_spec, &theme_id, &theme, style_path).unwrap();
        assert_eq!(validated.cell_padding.top, Pt::ZERO);
        assert_eq!(
            validated.bottom_rule,
            Some(ValidatedTableBorder::Double {
                weight: Pt::positive("w", 0.5).unwrap(),
                gap: Pt::ZERO,
                color: ColorSpec::Token(ColorId::new_unchecked("navy".to_owned())),
            })
        );

        // Negative cellPadding edge -> INVALID_VALUE at exact path.
        let mut bad_pad = valid_spec.clone();
        bad_pad.cell_padding.left = -1.0;
        let err = validate_table_style(&bad_pad, &theme_id, &theme, style_path).unwrap_err();
        assert_eq!(err.code(), ErrorCode::InvalidValue);
        assert_eq!(
            err.ast_path(),
            Some("themes[\"light\"].tableStyles[\"fin\"].cellPadding.left")
        );

        // Negative headerPadding edge -> INVALID_VALUE at exact path.
        let mut bad_hpad = valid_spec.clone();
        bad_hpad.header_padding.as_mut().unwrap().top = -0.5;
        let err = validate_table_style(&bad_hpad, &theme_id, &theme, style_path).unwrap_err();
        assert_eq!(err.code(), ErrorCode::InvalidValue);
        assert_eq!(
            err.ast_path(),
            Some("themes[\"light\"].tableStyles[\"fin\"].headerPadding.top")
        );

        // Non-positive border weight -> INVALID_VALUE.
        for (field, bad_border) in [
            (
                "topRule",
                json!({ "type": "solid", "weight": 0.0, "color": "ink" }),
            ),
            (
                "headerRowRule",
                json!({ "type": "dashed", "weight": -1.0, "color": "ink" }),
            ),
            (
                "rowRule",
                json!({ "type": "dotted", "weight": 0.0, "color": "ink" }),
            ),
            (
                "bottomRule",
                json!({ "type": "double", "weight": 0.0, "gap": 1.0, "color": "ink" }),
            ),
        ] {
            let mut val = serde_json::to_value(&valid_spec).unwrap();
            val[field] = bad_border;
            let spec: TableStyleSpec = serde_json::from_value(val).unwrap();
            let err = validate_table_style(&spec, &theme_id, &theme, style_path).unwrap_err();
            assert_eq!(err.code(), ErrorCode::InvalidValue);
            assert_eq!(
                err.ast_path(),
                Some(format!("{style_path}.{field}.weight").as_str())
            );
        }

        // Negative double gap -> INVALID_VALUE.
        let mut bad_gap_val = serde_json::to_value(&valid_spec).unwrap();
        bad_gap_val["bottomRule"] =
            json!({ "type": "double", "weight": 0.5, "gap": -0.25, "color": "ink" });
        let bad_gap_spec: TableStyleSpec = serde_json::from_value(bad_gap_val).unwrap();
        let err = validate_table_style(&bad_gap_spec, &theme_id, &theme, style_path).unwrap_err();
        assert_eq!(err.code(), ErrorCode::InvalidValue);
        assert_eq!(
            err.ast_path(),
            Some("themes[\"light\"].tableStyles[\"fin\"].bottomRule.gap")
        );

        // Unknown text style in base and row-kind slots -> UNKNOWN_TEXT_STYLE.
        for field in [
            "textStyle",
            "headerTextStyle",
            "sectionTextStyle",
            "subtotalTextStyle",
            "totalTextStyle",
        ] {
            let mut val = serde_json::to_value(&valid_spec).unwrap();
            val[field] = json!("missing");
            let spec: TableStyleSpec = serde_json::from_value(val).unwrap();
            let err = validate_table_style(&spec, &theme_id, &theme, style_path).unwrap_err();
            assert_eq!(err.code(), ErrorCode::UnknownTextStyle);
            assert_eq!(
                err.ast_path(),
                Some(format!("{style_path}.{field}").as_str())
            );
        }

        // Unknown color token in fill and border -> UNKNOWN_COLOR_TOKEN.
        let mut bad_fill = serde_json::to_value(&valid_spec).unwrap();
        bad_fill["stripeFill"] = json!({ "type": "solid", "color": "nope" });
        let bad_fill_spec: TableStyleSpec = serde_json::from_value(bad_fill).unwrap();
        let err = validate_table_style(&bad_fill_spec, &theme_id, &theme, style_path).unwrap_err();
        assert_eq!(err.code(), ErrorCode::UnknownColorToken);
        assert_eq!(
            err.ast_path(),
            Some("themes[\"light\"].tableStyles[\"fin\"].stripeFill.color")
        );
    }

    #[test]
    fn validate_table_enforces_structural_numeric_reference_and_inline_invariants() {
        let (theme_id, theme) = sample_theme();
        let pages = sample_pages();
        let path = "pages[0].root";

        // Unknown tableStyle -> UNKNOWN_TABLE_STYLE.
        let unknown_style: TableSpec = serde_json::from_value(json!({
            "tableStyle": "missing",
            "columns": [{ "width": { "type": "auto" } }],
            "rows": [{ "cells": [{ "runs": [] }] }]
        }))
        .unwrap();
        let err = validate_table(&unknown_style, path, &theme_id, &theme, &pages).unwrap_err();
        assert_eq!(err.code(), ErrorCode::UnknownTableStyle);
        assert_eq!(err.ast_path(), Some("pages[0].root.tableStyle"));

        // Empty columns -> INVALID_TABLE at ...columns.
        let empty_cols: TableSpec = serde_json::from_value(json!({
            "tableStyle": "financial",
            "columns": [],
            "rows": []
        }))
        .unwrap();
        let err = validate_table(&empty_cols, path, &theme_id, &theme, &pages).unwrap_err();
        assert_eq!(err.code(), ErrorCode::InvalidTable);
        assert_eq!(err.ast_path(), Some("pages[0].root.columns"));

        // Empty headers + rows -> INVALID_TABLE at table ast_path.
        let empty_rows: TableSpec = serde_json::from_value(json!({
            "tableStyle": "financial",
            "columns": [{ "width": { "type": "auto" } }]
        }))
        .unwrap();
        let err = validate_table(&empty_rows, path, &theme_id, &theme, &pages).unwrap_err();
        assert_eq!(err.code(), ErrorCode::InvalidTable);
        assert_eq!(err.ast_path(), Some("pages[0].root"));

        // Header-only table passes.
        let header_only: TableSpec = serde_json::from_value(json!({
            "tableStyle": "financial",
            "columns": [{ "width": { "type": "pt", "value": 0.0 } }, { "width": { "type": "fr", "weight": 2.0 } }],
            "headers": [{ "cells": [{ "colSpan": 2, "runs": [{ "type": "text", "text": "Title" }] }] }]
        }))
        .unwrap();
        let (_, validated_header_only) =
            validate_table(&header_only, path, &theme_id, &theme, &pages).unwrap();
        assert_eq!(
            validated_header_only.columns[0].width,
            ValidatedTableColumnWidth::Pt(Pt::ZERO)
        );
        assert_eq!(
            validated_header_only.columns[1].width,
            ValidatedTableColumnWidth::Fr(2.0)
        );

        // colSpan sum mismatch on header and body rows -> INVALID_TABLE at ...cells.
        let bad_header_span: TableSpec = serde_json::from_value(json!({
            "tableStyle": "financial",
            "columns": [{ "width": { "type": "auto" } }, { "width": { "type": "auto" } }],
            "headers": [{ "cells": [{ "runs": [] }] }]
        }))
        .unwrap();
        let err = validate_table(&bad_header_span, path, &theme_id, &theme, &pages).unwrap_err();
        assert_eq!(err.code(), ErrorCode::InvalidTable);
        assert_eq!(err.ast_path(), Some("pages[0].root.headers[0].cells"));

        let bad_body_span: TableSpec = serde_json::from_value(json!({
            "tableStyle": "financial",
            "columns": [{ "width": { "type": "auto" } }, { "width": { "type": "auto" } }],
            "rows": [{ "cells": [{ "colSpan": 3, "runs": [] }] }]
        }))
        .unwrap();
        let err = validate_table(&bad_body_span, path, &theme_id, &theme, &pages).unwrap_err();
        assert_eq!(err.code(), ErrorCode::InvalidTable);
        assert_eq!(err.ast_path(), Some("pages[0].root.rows[0].cells"));

        // colSpan == 0 -> INVALID_VALUE at ...colSpan.
        let zero_span: TableSpec = serde_json::from_value(json!({
            "tableStyle": "financial",
            "columns": [{ "width": { "type": "auto" } }],
            "rows": [{ "cells": [{ "colSpan": 0, "runs": [] }] }]
        }))
        .unwrap();
        let err = validate_table(&zero_span, path, &theme_id, &theme, &pages).unwrap_err();
        assert_eq!(err.code(), ErrorCode::InvalidValue);
        assert_eq!(
            err.ast_path(),
            Some("pages[0].root.rows[0].cells[0].colSpan")
        );

        // Negative Pt width, non-positive Fr weight, negative cell indent -> INVALID_VALUE.
        let neg_pt: TableSpec = serde_json::from_value(json!({
            "tableStyle": "financial",
            "columns": [{ "width": { "type": "pt", "value": -5.0 } }],
            "rows": [{ "cells": [{ "runs": [] }] }]
        }))
        .unwrap();
        let err = validate_table(&neg_pt, path, &theme_id, &theme, &pages).unwrap_err();
        assert_eq!(err.code(), ErrorCode::InvalidValue);
        assert_eq!(err.ast_path(), Some("pages[0].root.columns[0].width.value"));

        let zero_fr: TableSpec = serde_json::from_value(json!({
            "tableStyle": "financial",
            "columns": [{ "width": { "type": "fr", "weight": 0.0 } }],
            "rows": [{ "cells": [{ "runs": [] }] }]
        }))
        .unwrap();
        let err = validate_table(&zero_fr, path, &theme_id, &theme, &pages).unwrap_err();
        assert_eq!(err.code(), ErrorCode::InvalidValue);
        assert_eq!(
            err.ast_path(),
            Some("pages[0].root.columns[0].width.weight")
        );

        let neg_indent: TableSpec = serde_json::from_value(json!({
            "tableStyle": "financial",
            "columns": [{ "width": { "type": "auto" } }],
            "rows": [{ "cells": [{ "indent": -2.0, "runs": [] }] }]
        }))
        .unwrap();
        let err = validate_table(&neg_indent, path, &theme_id, &theme, &pages).unwrap_err();
        assert_eq!(err.code(), ErrorCode::InvalidValue);
        assert_eq!(
            err.ast_path(),
            Some("pages[0].root.rows[0].cells[0].indent")
        );

        // Unknown cell textStyle -> UNKNOWN_TEXT_STYLE.
        let bad_cell_ts: TableSpec = serde_json::from_value(json!({
            "tableStyle": "financial",
            "columns": [{ "width": { "type": "auto" } }],
            "rows": [{ "cells": [{ "textStyle": "nope", "runs": [] }] }]
        }))
        .unwrap();
        let err = validate_table(&bad_cell_ts, path, &theme_id, &theme, &pages).unwrap_err();
        assert_eq!(err.code(), ErrorCode::UnknownTextStyle);
        assert_eq!(
            err.ast_path(),
            Some("pages[0].root.rows[0].cells[0].textStyle")
        );

        // Shared inline validation: nested link, nested sup, bad URL, unknown pageRef.
        let nested_link: TableSpec = serde_json::from_value(json!({
            "tableStyle": "financial",
            "columns": [{ "width": { "type": "auto" } }],
            "rows": [{
                "cells": [{
                    "runs": [{
                        "type": "link",
                        "href": "https://example.com",
                        "runs": [{
                            "type": "link",
                            "href": "#summary",
                            "runs": [{ "type": "text", "text": "x" }]
                        }]
                    }]
                }]
            }]
        }))
        .unwrap();
        let err = validate_table(&nested_link, path, &theme_id, &theme, &pages).unwrap_err();
        assert!(matches!(
            err,
            F10Error::NestedInline {
                kind: NestedInlineKind::Link,
                ..
            }
        ));
        assert_eq!(
            err.ast_path(),
            Some("pages[0].root.rows[0].cells[0].runs[0].runs[0]")
        );

        let nested_sup: TableSpec = serde_json::from_value(json!({
            "tableStyle": "financial",
            "columns": [{ "width": { "type": "auto" } }],
            "headers": [{
                "cells": [{
                    "runs": [{
                        "type": "sup",
                        "runs": [{ "type": "sup", "runs": [{ "type": "text", "text": "1" }] }]
                    }]
                }]
            }]
        }))
        .unwrap();
        let err = validate_table(&nested_sup, path, &theme_id, &theme, &pages).unwrap_err();
        assert!(matches!(
            err,
            F10Error::NestedInline {
                kind: NestedInlineKind::Sup,
                ..
            }
        ));
        assert_eq!(
            err.ast_path(),
            Some("pages[0].root.headers[0].cells[0].runs[0].runs[0]")
        );

        let bad_url: TableSpec = serde_json::from_value(json!({
            "tableStyle": "financial",
            "columns": [{ "width": { "type": "auto" } }],
            "rows": [{
                "cells": [{
                    "runs": [{ "type": "link", "href": "javascript:alert(1)", "runs": [] }]
                }]
            }]
        }))
        .unwrap();
        let err = validate_table(&bad_url, path, &theme_id, &theme, &pages).unwrap_err();
        assert_eq!(err.code(), ErrorCode::InvalidLinkUrl);
        assert_eq!(
            err.ast_path(),
            Some("pages[0].root.rows[0].cells[0].runs[0].href")
        );

        let bad_pageref: TableSpec = serde_json::from_value(json!({
            "tableStyle": "financial",
            "columns": [{ "width": { "type": "auto" } }],
            "rows": [{
                "cells": [{
                    "runs": [{ "type": "pageRef", "targetId": "missing-page" }]
                }]
            }]
        }))
        .unwrap();
        let err = validate_table(&bad_pageref, path, &theme_id, &theme, &pages).unwrap_err();
        assert_eq!(err.code(), ErrorCode::UnknownPageRef);
        assert_eq!(
            err.ast_path(),
            Some("pages[0].root.rows[0].cells[0].runs[0].targetId")
        );
    }

    #[test]
    fn validate_table_enforces_table_fill_conflict_rules() {
        let (theme_id, theme) = sample_theme();
        let pages = sample_pages();
        let path = "pages[0].root";

        // Conflict when explicit row.fill + explicit column.fill + colSpan == 1 + cell.fill == None.
        // Cell 0 spans 2 columns (cols 0..2), so cell 1 is at col 2 (`cell_idx = 1, col = 2`).
        let conflict: TableSpec = serde_json::from_value(json!({
            "tableStyle": "financial",
            "columns": [
                { "width": { "type": "auto" } },
                { "width": { "type": "auto" } },
                { "width": { "type": "auto" }, "fill": { "type": "solid", "color": "tint" } }
            ],
            "rows": [
                {
                    "cells": [
                        { "runs": [] },
                        { "runs": [] },
                        { "runs": [] }
                    ]
                },
                {
                    "fill": { "type": "solid", "color": "bg" },
                    "cells": [
                        { "colSpan": 2, "runs": [] },
                        { "runs": [] }
                    ]
                }
            ]
        }))
        .unwrap();
        let err = validate_table(&conflict, path, &theme_id, &theme, &pages).unwrap_err();
        assert!(matches!(
            err,
            F10Error::TableFillConflict {
                ref ast_path,
                row: 1,
                col: 2,
            } if ast_path == "pages[0].root.rows[1].cells[1]"
        ));

        // Non-conflicting resolutions:
        // - header row with header.fill + column.fill (never conflicts)
        // - body row with cell.fill: CellFillSpec::None {} (clears conflict)
        // - body row with cell.fill: CellFillSpec::Solid (overrides conflict)
        // - body row with colSpan > 1 spanning column.fill (skips column.fill)
        // - body row with kind: "section" (style sectionFill, no explicit row.fill) + column.fill
        let non_conflicting: TableSpec = serde_json::from_value(json!({
            "tableStyle": "financial",
            "columns": [
                { "width": { "type": "auto" } },
                { "width": { "type": "auto" }, "fill": { "type": "solid", "color": "tint" } }
            ],
            "headers": [
                {
                    "fill": { "type": "solid", "color": "navy" },
                    "cells": [
                        { "runs": [{ "type": "text", "text": "A" }] },
                        { "runs": [{ "type": "text", "text": "B" }] }
                    ]
                }
            ],
            "rows": [
                {
                    "fill": { "type": "solid", "color": "bg" },
                    "cells": [
                        { "runs": [] },
                        { "fill": { "type": "none" }, "runs": [] }
                    ]
                },
                {
                    "fill": { "type": "solid", "color": "bg" },
                    "cells": [
                        { "runs": [] },
                        { "fill": { "type": "solid", "color": "#fef3c7" }, "runs": [] }
                    ]
                },
                {
                    "fill": { "type": "solid", "color": "bg" },
                    "cells": [
                        { "colSpan": 2, "runs": [] }
                    ]
                },
                {
                    "kind": "section",
                    "cells": [
                        { "runs": [] },
                        { "runs": [] }
                    ]
                }
            ]
        }))
        .unwrap();
        let (_, validated) =
            validate_table(&non_conflicting, path, &theme_id, &theme, &pages).unwrap();
        assert_eq!(
            validated.rows[0].cells[1].fill,
            Some(ValidatedCellFill::Clear)
        );
        assert!(matches!(
            validated.rows[1].cells[1].fill,
            Some(ValidatedCellFill::Fill(ValidatedFill::Solid(
                ColorSpec::Literal(_)
            )))
        ));
    }

    #[test]
    fn validate_table_checks_cell_gradients_labels_non_finite_numbers_and_colspan_overflow() {
        let (theme_id, theme) = sample_theme();
        let pages = sample_pages();
        let path = "pages[0].root";

        // Valid label and valid CellFillSpec::LinearGradient pass.
        let valid: TableSpec = serde_json::from_value(json!({
            "tableStyle": "financial",
            "label": "summary-table",
            "columns": [{ "width": { "type": "auto" } }],
            "rows": [{
                "cells": [{
                    "fill": {
                        "type": "linearGradient",
                        "start": { "x": 0.0, "y": 0.0 },
                        "end": { "x": 1.0, "y": 0.0 },
                        "stops": [
                            { "offset": 0.0, "color": "bg" },
                            { "offset": 1.0, "color": "tint" }
                        ]
                    },
                    "runs": [{ "type": "text", "text": "ok" }]
                }]
            }]
        }))
        .unwrap();
        let (label, validated) = validate_table(&valid, path, &theme_id, &theme, &pages).unwrap();
        assert_eq!(label.as_deref(), Some("summary-table"));
        assert!(matches!(
            validated.rows[0].cells[0].fill,
            Some(ValidatedCellFill::Fill(
                ValidatedFill::LinearGradient { .. }
            ))
        ));

        // Invalid CellFillSpec::LinearGradient: start == end, < 2 stops, non-monotonic offsets, unknown color.
        for (bad_fill, expected_code, expected_path) in [
            (
                json!({
                    "type": "linearGradient",
                    "start": { "x": 0.5, "y": 0.5 },
                    "end": { "x": 0.5, "y": 0.5 },
                    "stops": [
                        { "offset": 0.0, "color": "bg" },
                        { "offset": 1.0, "color": "tint" }
                    ]
                }),
                ErrorCode::InvalidValue,
                "pages[0].root.rows[0].cells[0].fill",
            ),
            (
                json!({
                    "type": "linearGradient",
                    "start": { "x": 0.0, "y": 0.0 },
                    "end": { "x": 1.0, "y": 0.0 },
                    "stops": [{ "offset": 0.0, "color": "bg" }]
                }),
                ErrorCode::InvalidValue,
                "pages[0].root.rows[0].cells[0].fill.stops",
            ),
            (
                json!({
                    "type": "linearGradient",
                    "start": { "x": 0.0, "y": 0.0 },
                    "end": { "x": 1.0, "y": 0.0 },
                    "stops": [
                        { "offset": 0.8, "color": "bg" },
                        { "offset": 0.2, "color": "tint" }
                    ]
                }),
                ErrorCode::InvalidValue,
                "pages[0].root.rows[0].cells[0].fill.stops[1].offset",
            ),
            (
                json!({
                    "type": "linearGradient",
                    "start": { "x": 0.0, "y": 0.0 },
                    "end": { "x": 1.0, "y": 0.0 },
                    "stops": [
                        { "offset": 0.0, "color": "bg" },
                        { "offset": 1.0, "color": "ghost" }
                    ]
                }),
                ErrorCode::UnknownColorToken,
                "pages[0].root.rows[0].cells[0].fill.stops[1].color",
            ),
        ] {
            let spec: TableSpec = serde_json::from_value(json!({
                "tableStyle": "financial",
                "columns": [{ "width": { "type": "auto" } }],
                "rows": [{ "cells": [{ "fill": bad_fill, "runs": [] }] }]
            }))
            .unwrap();
            let err = validate_table(&spec, path, &theme_id, &theme, &pages).unwrap_err();
            assert_eq!(err.code(), expected_code);
            assert_eq!(err.ast_path(), Some(expected_path));
        }

        // Control char & whitespace-only checks on label and tableStyle.
        let mut ctrl_label = valid.clone();
        ctrl_label.label = Some("bad\tlabel".to_owned());
        let err = validate_table(&ctrl_label, path, &theme_id, &theme, &pages).unwrap_err();
        assert_eq!(err.code(), ErrorCode::ControlCharacter);
        assert_eq!(err.ast_path(), Some("pages[0].root.label"));

        let mut blank_style = valid.clone();
        blank_style.table_style = "   ".to_owned();
        let err = validate_table(&blank_style, path, &theme_id, &theme, &pages).unwrap_err();
        assert_eq!(err.code(), ErrorCode::InvalidIdentifier);
        assert_eq!(err.ast_path(), Some("pages[0].root.tableStyle"));

        // Non-finite numbers rejected directly on Rust structs.
        let mut nan_indent = valid.clone();
        nan_indent.rows[0].cells[0].indent = f32::NAN;
        let err = validate_table(&nan_indent, path, &theme_id, &theme, &pages).unwrap_err();
        assert_eq!(err.code(), ErrorCode::InvalidValue);
        assert_eq!(
            err.ast_path(),
            Some("pages[0].root.rows[0].cells[0].indent")
        );

        let mut inf_fr = valid.clone();
        inf_fr.columns[0].width = crate::spec::TableColumnWidthSpec::Fr {
            weight: f32::INFINITY,
        };
        let err = validate_table(&inf_fr, path, &theme_id, &theme, &pages).unwrap_err();
        assert_eq!(err.code(), ErrorCode::InvalidValue);
        assert_eq!(
            err.ast_path(),
            Some("pages[0].root.columns[0].width.weight")
        );

        // Huge colSpan sum saturates safely without arithmetic overflow -> INVALID_TABLE.
        let huge_span: TableSpec = serde_json::from_value(json!({
            "tableStyle": "financial",
            "columns": [{ "width": { "type": "auto" } }],
            "rows": [{
                "cells": [
                    { "colSpan": u32::MAX, "runs": [] },
                    { "colSpan": u32::MAX, "runs": [] }
                ]
            }]
        }))
        .unwrap();
        let err = validate_table(&huge_span, path, &theme_id, &theme, &pages).unwrap_err();
        assert_eq!(err.code(), ErrorCode::InvalidTable);
        assert_eq!(err.ast_path(), Some("pages[0].root.rows[0].cells"));
    }

    #[test]
    fn validate_table_eagerly_validates_column_color_and_text_style_even_when_unused() {
        let (theme_id, theme) = sample_theme();
        let pages = sample_pages();
        let path = "pages[0].root";

        // Valid token color, hex literal color, and textStyle; zero conflict with `row.fill`.
        let valid_spec: TableSpec = serde_json::from_value(json!({
            "tableStyle": "financial",
            "columns": [
                { "width": { "type": "auto" }, "color": "navy", "textStyle": "subtotal" },
                { "width": { "type": "fr", "weight": 1.0 }, "color": "#112233" }
            ],
            "rows": [
                {
                    "fill": { "type": "solid", "color": "tint" },
                    "cells": [{ "runs": [] }, { "runs": [] }]
                }
            ]
        }))
        .unwrap();
        let (_, validated) = validate_table(&valid_spec, path, &theme_id, &theme, &pages).unwrap();
        assert_eq!(
            validated.columns[0].color,
            Some(ColorSpec::Token(ColorId::new_unchecked("navy".to_owned())))
        );
        assert_eq!(
            validated.columns[0].text_style,
            Some(TextStyleId::new_unchecked("subtotal".to_owned()))
        );
        assert_eq!(
            validated.columns[1].color,
            Some(ColorSpec::Literal(Rgba {
                r: 0x11,
                g: 0x22,
                b: 0x33,
                a: 0xff,
            }))
        );
        assert_eq!(validated.columns[1].text_style, None);

        // Header-only table rejects invalid `columns[i].color` eagerly.
        for (bad_color, expected_code) in [
            ("bad\ncolor", ErrorCode::ControlCharacter),
            ("#xyz", ErrorCode::InvalidColor),
            ("   ", ErrorCode::InvalidIdentifier),
            ("ghost", ErrorCode::UnknownColorToken),
        ] {
            let spec: TableSpec = serde_json::from_value(json!({
                "tableStyle": "financial",
                "columns": [
                    { "width": { "type": "auto" } },
                    { "width": { "type": "auto" }, "color": bad_color }
                ],
                "headers": [{ "cells": [{ "runs": [] }, { "runs": [] }] }]
            }))
            .unwrap();
            let err = validate_table(&spec, path, &theme_id, &theme, &pages).unwrap_err();
            assert_eq!(err.code(), expected_code, "color={bad_color:?}");
            assert_eq!(err.ast_path(), Some("pages[0].root.columns[1].color"));
        }

        // Header-only table rejects invalid `columns[i].textStyle` eagerly.
        for (bad_style, expected_code) in [
            ("bad\tstyle", ErrorCode::ControlCharacter),
            ("   ", ErrorCode::InvalidIdentifier),
            ("ghost", ErrorCode::UnknownTextStyle),
        ] {
            let spec: TableSpec = serde_json::from_value(json!({
                "tableStyle": "financial",
                "columns": [
                    { "width": { "type": "auto" } },
                    { "width": { "type": "auto" }, "textStyle": bad_style }
                ],
                "headers": [{ "cells": [{ "runs": [] }, { "runs": [] }] }]
            }))
            .unwrap();
            let err = validate_table(&spec, path, &theme_id, &theme, &pages).unwrap_err();
            assert_eq!(err.code(), expected_code, "textStyle={bad_style:?}");
            assert_eq!(err.ast_path(), Some("pages[0].root.columns[1].textStyle"));
        }

        // Body table where every cell overrides both `color` and `textStyle` still fails eagerly.
        let overridden_bad_color: TableSpec = serde_json::from_value(json!({
            "tableStyle": "financial",
            "columns": [{ "width": { "type": "auto" }, "color": "ghost", "textStyle": "body" }],
            "rows": [{ "cells": [{ "color": "ink", "textStyle": "body", "runs": [] }] }]
        }))
        .unwrap();
        let err =
            validate_table(&overridden_bad_color, path, &theme_id, &theme, &pages).unwrap_err();
        assert_eq!(err.code(), ErrorCode::UnknownColorToken);
        assert_eq!(err.ast_path(), Some("pages[0].root.columns[0].color"));

        let overridden_bad_style: TableSpec = serde_json::from_value(json!({
            "tableStyle": "financial",
            "columns": [{ "width": { "type": "auto" }, "color": "navy", "textStyle": "ghost" }],
            "rows": [{ "cells": [{ "color": "ink", "textStyle": "body", "runs": [] }] }]
        }))
        .unwrap();
        let err =
            validate_table(&overridden_bad_style, path, &theme_id, &theme, &pages).unwrap_err();
        assert_eq!(err.code(), ErrorCode::UnknownTextStyle);
        assert_eq!(err.ast_path(), Some("pages[0].root.columns[0].textStyle"));

        // Column order validation: `color` is validated right after `fill` and before `textStyle`.
        let order_spec: TableSpec = serde_json::from_value(json!({
            "tableStyle": "financial",
            "columns": [{
                "width": { "type": "auto" },
                "color": "ghostColor",
                "textStyle": "ghostStyle"
            }],
            "headers": [{ "cells": [{ "runs": [] }] }]
        }))
        .unwrap();
        let err = validate_table(&order_spec, path, &theme_id, &theme, &pages).unwrap_err();
        assert_eq!(err.code(), ErrorCode::UnknownColorToken);
        assert_eq!(err.ast_path(), Some("pages[0].root.columns[0].color"));
    }
}
