//! Pass 2 table binding & styling lattice resolution.

use std::num::NonZeroU32;

use indexmap::IndexMap;

use crate::compiler::bind::hydrate::{
    ActiveLink, InlineBindContext, InlineRunSink, bind_fill, bind_inlines, lookup_text_style,
    resolve_color, run_style_from_text_style,
};
pub(crate) use crate::compiler::bind::hydrate::{PageNumberContext, PathNode, SpanCollector};
use crate::compiler::bind::{
    BoundFill, BoundRunStyle, BoundSpan, BoundSpanOwner, BoundTextRun, BoundTextStyle, BoundTheme,
};
use crate::compiler::ingest::table::{
    ValidatedCellFill, ValidatedTable, ValidatedTableBorder, ValidatedTableCell,
    ValidatedTableColumnWidth, ValidatedTableStyle,
};
use crate::compiler::ingest::{ValidatedEdges, ValidatedFill, ValidatedLinkTarget};
use crate::error::F10Error;
use crate::geometry::Pt;
use crate::spec::{ColorId, Rgba, TableRowKind, TableStyleId, TextAlign, ThemeId};

/// Bound concrete table border definition with resolved `Rgba` color.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum BoundTableBorder {
    Solid { weight: Pt, color: Rgba },
    Dashed { weight: Pt, color: Rgba },
    Dotted { weight: Pt, color: Rgba },
    Double { weight: Pt, gap: Pt, color: Rgba },
}

impl BoundTableBorder {
    /// Returns the total physical border band thickness in `f64` points (`weight`, or `2 * weight + gap` for `Double`).
    pub(crate) fn thickness_f64(self) -> f64 {
        match self {
            Self::Solid { weight, .. }
            | Self::Dashed { weight, .. }
            | Self::Dotted { weight, .. } => f64::from(weight.get()),
            Self::Double { weight, gap, .. } => {
                2.0 * f64::from(weight.get()) + f64::from(gap.get())
            }
        }
    }
}

/// Complete resolved border slot set for a bound table.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub(crate) struct BoundTableBorders {
    pub top_rule: Option<BoundTableBorder>,
    pub bottom_rule: Option<BoundTableBorder>,
    pub header_row_rule: Option<BoundTableBorder>,
    pub header_bottom: Option<BoundTableBorder>,
    pub row_rule: Option<BoundTableBorder>,
    pub section_top: Option<BoundTableBorder>,
    pub section_bottom: Option<BoundTableBorder>,
    pub subtotal_top: Option<BoundTableBorder>,
    pub subtotal_bottom: Option<BoundTableBorder>,
    pub total_top: Option<BoundTableBorder>,
    pub total_bottom: Option<BoundTableBorder>,
    pub col_rule: Option<BoundTableBorder>,
}

/// Bound concrete table style entry (theme-free and token-free).
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct BoundTableStyle {
    pub cell_padding: ValidatedEdges,
    pub header_padding: ValidatedEdges,
    pub valign: TextAlign,
    pub header_valign: Option<TextAlign>,
    pub section_valign: Option<TextAlign>,
    pub subtotal_valign: Option<TextAlign>,
    pub total_valign: Option<TextAlign>,
    pub text_style: BoundTextStyle,
    pub header_text_style: Option<BoundTextStyle>,
    pub section_text_style: Option<BoundTextStyle>,
    pub subtotal_text_style: Option<BoundTextStyle>,
    pub total_text_style: Option<BoundTextStyle>,
    pub base_fill: Option<BoundFill>,
    pub header_fill: Option<BoundFill>,
    pub stripe_fill: Option<BoundFill>,
    pub section_fill: Option<BoundFill>,
    pub subtotal_fill: Option<BoundFill>,
    pub total_fill: Option<BoundFill>,
    pub borders: BoundTableBorders,
}

/// Unified row kind across header rows (`0..header_count`) and body rows (`header_count..rows.len()`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum BoundTableRowKind {
    Header,
    Data,
    Section,
    Subtotal,
    Total,
}

/// Fully resolved table cell ready for Pass 3 measurement, shaping, and Pass 4 painting.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct BoundTableCell {
    pub col_start: usize,
    pub col_span: NonZeroU32,
    pub align: TextAlign,
    pub valign: TextAlign,
    pub indent: Pt,
    pub padding: ValidatedEdges,
    pub fill: Option<BoundFill>,
    pub base_style: BoundRunStyle,
    pub leading: Pt,
    pub runs: Vec<BoundTextRun>,
    pub links: Vec<ValidatedLinkTarget>,
}

/// Unified bound table row (header or body).
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct BoundTableRow {
    pub kind: BoundTableRowKind,
    pub cells: Vec<BoundTableCell>,
}

/// Theme-free, token-free Pass 2 bound `table` leaf.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct BoundTable {
    pub table_style: TableStyleId,
    pub columns: Vec<ValidatedTableColumnWidth>,
    pub borders: BoundTableBorders,
    pub rows: Vec<BoundTableRow>,
}

/// Binds a `ValidatedTableStyle` into a concrete, theme-free `BoundTableStyle`.
pub(crate) fn bind_table_style(
    style: &ValidatedTableStyle,
    theme_id: &ThemeId,
    theme: &BoundTheme,
    style_id: &TableStyleId,
) -> Result<BoundTableStyle, F10Error> {
    let style_path = PathNode::TableStyle(theme_id, style_id);

    let text_style = lookup_text_style(
        theme,
        theme_id,
        &style.text_style,
        style_path.field("textStyle"),
    )?
    .clone();
    let header_text_style = bind_optional_text_style(
        style.header_text_style.as_ref(),
        theme,
        theme_id,
        style_path.field("headerTextStyle"),
    )?;
    let section_text_style = bind_optional_text_style(
        style.section_text_style.as_ref(),
        theme,
        theme_id,
        style_path.field("sectionTextStyle"),
    )?;
    let subtotal_text_style = bind_optional_text_style(
        style.subtotal_text_style.as_ref(),
        theme,
        theme_id,
        style_path.field("subtotalTextStyle"),
    )?;
    let total_text_style = bind_optional_text_style(
        style.total_text_style.as_ref(),
        theme,
        theme_id,
        style_path.field("totalTextStyle"),
    )?;

    let colors = &theme.colors;
    let base_fill = bind_optional_fill(
        style.base_fill.as_ref(),
        theme_id,
        colors,
        style_path.field("baseFill"),
    )?;
    let header_fill = bind_optional_fill(
        style.header_fill.as_ref(),
        theme_id,
        colors,
        style_path.field("headerFill"),
    )?;
    let stripe_fill = bind_optional_fill(
        style.stripe_fill.as_ref(),
        theme_id,
        colors,
        style_path.field("stripeFill"),
    )?;
    let section_fill = bind_optional_fill(
        style.section_fill.as_ref(),
        theme_id,
        colors,
        style_path.field("sectionFill"),
    )?;
    let subtotal_fill = bind_optional_fill(
        style.subtotal_fill.as_ref(),
        theme_id,
        colors,
        style_path.field("subtotalFill"),
    )?;
    let total_fill = bind_optional_fill(
        style.total_fill.as_ref(),
        theme_id,
        colors,
        style_path.field("totalFill"),
    )?;

    let borders = BoundTableBorders {
        top_rule: bind_optional_border(
            style.top_rule.as_ref(),
            theme_id,
            colors,
            style_path.field("topRule"),
        )?,
        bottom_rule: bind_optional_border(
            style.bottom_rule.as_ref(),
            theme_id,
            colors,
            style_path.field("bottomRule"),
        )?,
        header_row_rule: bind_optional_border(
            style.header_row_rule.as_ref(),
            theme_id,
            colors,
            style_path.field("headerRowRule"),
        )?,
        header_bottom: bind_optional_border(
            style.header_bottom.as_ref(),
            theme_id,
            colors,
            style_path.field("headerBottom"),
        )?,
        row_rule: bind_optional_border(
            style.row_rule.as_ref(),
            theme_id,
            colors,
            style_path.field("rowRule"),
        )?,
        section_top: bind_optional_border(
            style.section_top.as_ref(),
            theme_id,
            colors,
            style_path.field("sectionTop"),
        )?,
        section_bottom: bind_optional_border(
            style.section_bottom.as_ref(),
            theme_id,
            colors,
            style_path.field("sectionBottom"),
        )?,
        subtotal_top: bind_optional_border(
            style.subtotal_top.as_ref(),
            theme_id,
            colors,
            style_path.field("subtotalTop"),
        )?,
        subtotal_bottom: bind_optional_border(
            style.subtotal_bottom.as_ref(),
            theme_id,
            colors,
            style_path.field("subtotalBottom"),
        )?,
        total_top: bind_optional_border(
            style.total_top.as_ref(),
            theme_id,
            colors,
            style_path.field("totalTop"),
        )?,
        total_bottom: bind_optional_border(
            style.total_bottom.as_ref(),
            theme_id,
            colors,
            style_path.field("totalBottom"),
        )?,
        col_rule: bind_optional_border(
            style.col_rule.as_ref(),
            theme_id,
            colors,
            style_path.field("colRule"),
        )?,
    };

    Ok(BoundTableStyle {
        cell_padding: style.cell_padding,
        header_padding: style.header_padding.unwrap_or(style.cell_padding),
        valign: style.valign,
        header_valign: style.header_valign,
        section_valign: style.section_valign,
        subtotal_valign: style.subtotal_valign,
        total_valign: style.total_valign,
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
        borders,
    })
}

/// Binds a `ValidatedTable` by resolving all styling lattices, stripe parity, and inline runs.
pub(crate) fn bind_table(
    table: ValidatedTable,
    theme_id: &ThemeId,
    theme: &BoundTheme,
    table_path: PathNode<'_>,
    page_ctx: &PageNumberContext<'_>,
    span_collector: &mut SpanCollector<'_>,
) -> Result<BoundTable, F10Error> {
    let ValidatedTable {
        table_style,
        columns,
        headers,
        rows: validated_rows,
    } = table;

    let style =
        theme
            .table_styles
            .get(&table_style)
            .ok_or_else(|| F10Error::UnknownTableStyle {
                ast_path: table_path.field("tableStyle").to_path_string(),
                theme: theme_id.as_str().to_owned(),
                style: table_style.as_str().to_owned(),
            })?;

    // Eagerly bind column fills, colors, and text styles once in deterministic column order.
    let columns_path = table_path.field("columns");
    let mut column_widths = Vec::with_capacity(columns.len());
    let mut column_aligns = Vec::with_capacity(columns.len());
    let mut column_fills = Vec::with_capacity(columns.len());
    let mut column_colors = Vec::with_capacity(columns.len());
    let mut column_text_styles: Vec<Option<&BoundTextStyle>> = Vec::with_capacity(columns.len());
    for (col_idx, col) in columns.into_iter().enumerate() {
        let col_path = columns_path.index(col_idx);
        let fill = bind_optional_fill(
            col.fill.as_ref(),
            theme_id,
            &theme.colors,
            col_path.field("fill"),
        )?;
        let color = match &col.color {
            Some(spec) => Some(resolve_color(
                spec,
                theme_id,
                &theme.colors,
                col_path.field("color"),
            )?),
            None => None,
        };
        let text_style = match &col.text_style {
            Some(style_id) => Some(lookup_text_style(
                theme,
                theme_id,
                style_id,
                col_path.field("textStyle"),
            )?),
            None => None,
        };
        column_widths.push(col.width);
        column_aligns.push(col.align);
        column_fills.push(fill);
        column_colors.push(color);
        column_text_styles.push(text_style);
    }

    let mut rows = Vec::with_capacity(headers.len() + validated_rows.len());

    // Bind header rows (`0..headers.len()`). `column.fill`, `column.color`, and
    // `column.textStyle` never apply to headers.
    let headers_path = table_path.field("headers");
    let header_valign = style.header_valign.unwrap_or(style.valign);
    let header_text_style = style
        .header_text_style
        .as_ref()
        .unwrap_or(&style.text_style);
    for (h_idx, header) in headers.into_iter().enumerate() {
        let row_path = headers_path.index(h_idx);
        let row_fill = bind_optional_fill(
            header.fill.as_ref(),
            theme_id,
            &theme.colors,
            row_path.field("fill"),
        )?;
        let inherited_header_fill = row_fill
            .as_ref()
            .or(style.header_fill.as_ref())
            .or(style.base_fill.as_ref());

        let raw_row_index = rows.len();
        let cells_path = row_path.field("cells");
        let mut bound_cells = Vec::with_capacity(header.cells.len());
        for (c_idx, cell) in header.cells.into_iter().enumerate() {
            let cell_path = cells_path.index(c_idx);
            let fill = match &cell.fill {
                Some(ValidatedCellFill::Clear) => None,
                Some(ValidatedCellFill::Fill(f)) => Some(bind_fill(
                    f,
                    theme_id,
                    &theme.colors,
                    cell_path.field("fill"),
                )?),
                None => inherited_header_fill.cloned(),
            };
            bound_cells.push(bind_table_cell(
                cell,
                CellBindInput {
                    column_aligns: &column_aligns,
                    column_color: None,
                    column_text_style: None,
                    row_default_valign: header_valign,
                    row_default_text_style: header_text_style,
                    padding: style.header_padding,
                    fill,
                    theme_id,
                    theme,
                    page_ctx,
                    cell_path,
                    raw_row_index,
                    cell_index: c_idx,
                },
                span_collector,
            )?);
        }

        rows.push(BoundTableRow {
            kind: BoundTableRowKind::Header,
            cells: bound_cells,
        });
    }

    // Bind body rows (`headers.len()..`) with deterministic `data`-row stripe parity.
    let body_rows_path = table_path.field("rows");
    let mut data_row_counter: usize = 0;
    for (r_idx, row) in validated_rows.into_iter().enumerate() {
        let row_path = body_rows_path.index(r_idx);
        let row_fill = bind_optional_fill(
            row.fill.as_ref(),
            theme_id,
            &theme.colors,
            row_path.field("fill"),
        )?;

        let (bound_kind, row_default_fill, row_default_valign, row_default_text_style) =
            match row.kind {
                TableRowKind::Data => {
                    let is_striped = !data_row_counter.is_multiple_of(2);
                    data_row_counter += 1;
                    let fill = if is_striped {
                        style.stripe_fill.as_ref().or(style.base_fill.as_ref())
                    } else {
                        style.base_fill.as_ref()
                    };
                    (
                        BoundTableRowKind::Data,
                        fill,
                        style.valign,
                        &style.text_style,
                    )
                }
                TableRowKind::Section => {
                    data_row_counter = 0;
                    (
                        BoundTableRowKind::Section,
                        style.section_fill.as_ref().or(style.base_fill.as_ref()),
                        style.section_valign.unwrap_or(style.valign),
                        style
                            .section_text_style
                            .as_ref()
                            .unwrap_or(&style.text_style),
                    )
                }
                TableRowKind::Subtotal => (
                    BoundTableRowKind::Subtotal,
                    style.subtotal_fill.as_ref().or(style.base_fill.as_ref()),
                    style.subtotal_valign.unwrap_or(style.valign),
                    style
                        .subtotal_text_style
                        .as_ref()
                        .unwrap_or(&style.text_style),
                ),
                TableRowKind::Total => (
                    BoundTableRowKind::Total,
                    style.total_fill.as_ref().or(style.base_fill.as_ref()),
                    style.total_valign.unwrap_or(style.valign),
                    style.total_text_style.as_ref().unwrap_or(&style.text_style),
                ),
            };

        let raw_row_index = rows.len();
        let cells_path = row_path.field("cells");
        let mut bound_cells = Vec::with_capacity(row.cells.len());
        for (c_idx, cell) in row.cells.into_iter().enumerate() {
            let cell_path = cells_path.index(c_idx);
            let fill = match &cell.fill {
                Some(ValidatedCellFill::Clear) => None,
                Some(ValidatedCellFill::Fill(f)) => Some(bind_fill(
                    f,
                    theme_id,
                    &theme.colors,
                    cell_path.field("fill"),
                )?),
                None => {
                    if cell.col_span.get() == 1 {
                        let col_fill = column_fills.get(cell.col_start).and_then(Option::as_ref);
                        match (row_fill.as_ref(), col_fill) {
                            (Some(_), Some(_)) => {
                                return Err(F10Error::TableFillConflict {
                                    ast_path: cell_path.to_path_string(),
                                    row: r_idx,
                                    col: cell.col_start,
                                });
                            }
                            (Some(rf), None) => Some(rf.clone()),
                            (None, Some(cf)) => Some(cf.clone()),
                            (None, None) => row_default_fill.cloned(),
                        }
                    } else {
                        // `colSpan > 1` skips `column.fill` while still inheriting `row.fill`.
                        row_fill.as_ref().or(row_default_fill).cloned()
                    }
                }
            };

            let (column_color, column_text_style) = if cell.col_span.get() == 1 {
                (
                    column_colors.get(cell.col_start).copied().flatten(),
                    column_text_styles.get(cell.col_start).copied().flatten(),
                )
            } else {
                (None, None)
            };

            bound_cells.push(bind_table_cell(
                cell,
                CellBindInput {
                    column_aligns: &column_aligns,
                    column_color,
                    column_text_style,
                    row_default_valign,
                    row_default_text_style,
                    padding: style.cell_padding,
                    fill,
                    theme_id,
                    theme,
                    page_ctx,
                    cell_path,
                    raw_row_index,
                    cell_index: c_idx,
                },
                span_collector,
            )?);
        }

        rows.push(BoundTableRow {
            kind: bound_kind,
            cells: bound_cells,
        });
    }

    Ok(BoundTable {
        table_style,
        columns: column_widths,
        borders: style.borders,
        rows,
    })
}

struct CellBindInput<'a> {
    column_aligns: &'a [TextAlign],
    column_color: Option<Rgba>,
    column_text_style: Option<&'a BoundTextStyle>,
    row_default_valign: TextAlign,
    row_default_text_style: &'a BoundTextStyle,
    padding: ValidatedEdges,
    fill: Option<BoundFill>,
    theme_id: &'a ThemeId,
    theme: &'a BoundTheme,
    page_ctx: &'a PageNumberContext<'a>,
    cell_path: PathNode<'a>,
    raw_row_index: usize,
    cell_index: usize,
}

fn bind_table_cell(
    cell: ValidatedTableCell,
    input: CellBindInput<'_>,
    span_collector: &mut SpanCollector<'_>,
) -> Result<BoundTableCell, F10Error> {
    let align = cell.align.unwrap_or_else(|| {
        if cell.col_span.get() == 1 {
            input
                .column_aligns
                .get(cell.col_start)
                .copied()
                .unwrap_or(TextAlign::Start)
        } else {
            TextAlign::Start
        }
    });
    let valign = cell.valign.unwrap_or(input.row_default_valign);

    let effective_text_style = match &cell.text_style {
        Some(style_id) => lookup_text_style(
            input.theme,
            input.theme_id,
            style_id,
            input.cell_path.field("textStyle"),
        )?,
        None => input
            .column_text_style
            .unwrap_or(input.row_default_text_style),
    };

    let base_color = match &cell.color {
        Some(spec) => resolve_color(
            spec,
            input.theme_id,
            &input.theme.colors,
            input.cell_path.field("color"),
        )?,
        None => {
            if cell.text_style.is_some() {
                effective_text_style.color
            } else {
                input.column_color.unwrap_or(effective_text_style.color)
            }
        }
    };

    let base_style = run_style_from_text_style(effective_text_style, base_color);

    let ctx = InlineBindContext {
        theme_id: input.theme_id,
        theme: input.theme,
        text_style: effective_text_style,
        page_ctx: input.page_ctx,
    };
    let mut active_link = ActiveLink::None;
    let mut sink = InlineRunSink::default();
    bind_inlines(
        cell.runs,
        input.cell_path.field("runs"),
        &ctx,
        base_style,
        &mut active_link,
        &mut sink,
    )?;

    for cap in sink.spans {
        span_collector.out.push(BoundSpan {
            id: cap.id,
            ast_path: cap.ast_path,
            owner: BoundSpanOwner::TableCell {
                node_id: span_collector.node_id,
                raw_row_index: input.raw_row_index,
                cell_index: input.cell_index,
            },
            byte_start: cap.byte_start,
            byte_end: cap.byte_end,
        });
    }

    Ok(BoundTableCell {
        col_start: cell.col_start,
        col_span: cell.col_span,
        align,
        valign,
        indent: cell.indent,
        padding: input.padding,
        fill: input.fill,
        base_style,
        leading: effective_text_style.leading,
        runs: sink.runs,
        links: sink.links,
    })
}

fn bind_optional_text_style(
    style_id: Option<&crate::spec::TextStyleId>,
    theme: &BoundTheme,
    theme_id: &ThemeId,
    ast_path: PathNode<'_>,
) -> Result<Option<BoundTextStyle>, F10Error> {
    match style_id {
        Some(id) => Ok(Some(
            lookup_text_style(theme, theme_id, id, ast_path)?.clone(),
        )),
        None => Ok(None),
    }
}

fn bind_optional_fill(
    fill: Option<&ValidatedFill>,
    theme_id: &ThemeId,
    colors: &IndexMap<ColorId, Rgba>,
    ast_path: PathNode<'_>,
) -> Result<Option<BoundFill>, F10Error> {
    match fill {
        Some(spec) => Ok(Some(bind_fill(spec, theme_id, colors, ast_path)?)),
        None => Ok(None),
    }
}

fn bind_optional_border(
    border: Option<&ValidatedTableBorder>,
    theme_id: &ThemeId,
    colors: &IndexMap<ColorId, Rgba>,
    ast_path: PathNode<'_>,
) -> Result<Option<BoundTableBorder>, F10Error> {
    match border {
        Some(spec) => Ok(Some(bind_table_border(spec, theme_id, colors, ast_path)?)),
        None => Ok(None),
    }
}

fn bind_table_border(
    border: &ValidatedTableBorder,
    theme_id: &ThemeId,
    colors: &IndexMap<ColorId, Rgba>,
    border_path: PathNode<'_>,
) -> Result<BoundTableBorder, F10Error> {
    let color_path = border_path.field("color");
    match border {
        ValidatedTableBorder::Solid { weight, color } => Ok(BoundTableBorder::Solid {
            weight: *weight,
            color: resolve_color(color, theme_id, colors, color_path)?,
        }),
        ValidatedTableBorder::Dashed { weight, color } => Ok(BoundTableBorder::Dashed {
            weight: *weight,
            color: resolve_color(color, theme_id, colors, color_path)?,
        }),
        ValidatedTableBorder::Dotted { weight, color } => Ok(BoundTableBorder::Dotted {
            weight: *weight,
            color: resolve_color(color, theme_id, colors, color_path)?,
        }),
        ValidatedTableBorder::Double { weight, gap, color } => Ok(BoundTableBorder::Double {
            weight: *weight,
            gap: *gap,
            color: resolve_color(color, theme_id, colors, color_path)?,
        }),
    }
}

#[cfg(test)]
mod tests {
    use std::num::NonZeroU32;

    use indexmap::{IndexMap, IndexSet};
    use serde_json::json;

    use crate::compiler::bind::hydrate::{PageNumberContext, PathNode, SpanCollector};
    use crate::compiler::bind::table::{BoundTableBorder, BoundTableRowKind, bind_table_style};
    use crate::compiler::bind::{BoundFill, BoundPage, BoundTextStyle, BoundTheme, FontStackId};
    use crate::compiler::ingest::table::validate_table_style;
    use crate::compiler::ingest::{
        PageSpanRegistry, ValidatedEdges, ValidatedLinkTarget, ValidatedTextStyle, ValidatedTheme,
    };
    use crate::error::{ErrorCode, F10Error};
    use crate::geometry::{Pt, Size};
    use crate::id::NodeId;
    use crate::spec::{
        ColorId, ColorSpec, FontRoleId, PageId, Rgba, TableSpec, TableStyleId, TableStyleSpec,
        TextAlign, TextStyleId, ThemeId,
    };

    fn validate_table(
        spec: &TableSpec,
        ast_path: &str,
        theme_id: &ThemeId,
        theme: &ValidatedTheme,
        page_index_by_id: &IndexMap<PageId, usize>,
    ) -> Result<
        (
            Option<String>,
            crate::compiler::ingest::table::ValidatedTable,
        ),
        F10Error,
    > {
        let mut seen = IndexSet::new();
        let mut reg = PageSpanRegistry {
            page: NonZeroU32::MIN,
            seen: &mut seen,
        };
        crate::compiler::ingest::table::validate_table(
            spec,
            ast_path,
            theme_id,
            theme,
            page_index_by_id,
            &mut reg,
        )
    }

    fn bind_table(
        table: crate::compiler::ingest::table::ValidatedTable,
        theme_id: &ThemeId,
        theme: &BoundTheme,
        table_path: PathNode<'_>,
        page_ctx: &PageNumberContext<'_>,
    ) -> Result<crate::compiler::bind::table::BoundTable, F10Error> {
        let mut spans = Vec::new();
        let mut collector = SpanCollector {
            node_id: NodeId::new(0),
            out: &mut spans,
        };
        super::bind_table(table, theme_id, theme, table_path, page_ctx, &mut collector)
    }

    fn rgba(r: u8, g: u8, b: u8) -> Rgba {
        Rgba { r, g, b, a: 0xff }
    }

    struct ThemeFixture {
        theme_id: ThemeId,
        validated_theme: ValidatedTheme,
        bound_theme: BoundTheme,
        pages: Vec<BoundPage>,
        page_index_by_id: IndexMap<PageId, usize>,
    }

    fn build_fixture() -> ThemeFixture {
        let theme_id = ThemeId::new_unchecked("light".to_owned());
        let mut colors = IndexMap::new();
        colors.insert(ColorId::new_unchecked("ink".to_owned()), rgba(17, 24, 39));
        colors.insert(
            ColorId::new_unchecked("white".to_owned()),
            rgba(255, 255, 255),
        );
        colors.insert(
            ColorId::new_unchecked("base".to_owned()),
            rgba(250, 250, 250),
        );
        colors.insert(
            ColorId::new_unchecked("header".to_owned()),
            rgba(30, 58, 138),
        );
        colors.insert(
            ColorId::new_unchecked("stripe".to_owned()),
            rgba(243, 244, 246),
        );
        colors.insert(
            ColorId::new_unchecked("section".to_owned()),
            rgba(219, 234, 254),
        );
        colors.insert(
            ColorId::new_unchecked("subtotal".to_owned()),
            rgba(229, 231, 235),
        );
        colors.insert(
            ColorId::new_unchecked("total".to_owned()),
            rgba(209, 213, 219),
        );
        colors.insert(
            ColorId::new_unchecked("col".to_owned()),
            rgba(254, 249, 195),
        );
        colors.insert(
            ColorId::new_unchecked("row".to_owned()),
            rgba(254, 226, 226),
        );
        colors.insert(
            ColorId::new_unchecked("cell".to_owned()),
            rgba(220, 252, 231),
        );
        colors.insert(
            ColorId::new_unchecked("accent".to_owned()),
            rgba(37, 99, 235),
        );

        let mut v_fonts = IndexMap::new();
        v_fonts.insert(
            FontRoleId::new_unchecked("sans".to_owned()),
            vec!["Instrument Sans".to_owned()],
        );
        v_fonts.insert(
            FontRoleId::new_unchecked("mono".to_owned()),
            vec!["JetBrains Mono".to_owned()],
        );

        let mut b_fonts = IndexMap::new();
        b_fonts.insert(
            FontRoleId::new_unchecked("sans".to_owned()),
            FontStackId::new(0),
        );
        b_fonts.insert(
            FontRoleId::new_unchecked("mono".to_owned()),
            FontStackId::new(1),
        );

        let mut v_styles = IndexMap::new();
        let mut b_styles = IndexMap::new();
        let defs = [
            (
                "body",
                "sans",
                FontStackId::new(0),
                10.0,
                400,
                14.0,
                "ink",
                false,
            ),
            (
                "header",
                "sans",
                FontStackId::new(0),
                9.0,
                700,
                12.0,
                "white",
                false,
            ),
            (
                "section",
                "sans",
                FontStackId::new(0),
                10.0,
                600,
                14.0,
                "header",
                false,
            ),
            (
                "subtotal",
                "sans",
                FontStackId::new(0),
                10.0,
                600,
                14.0,
                "ink",
                true,
            ),
            (
                "total",
                "sans",
                FontStackId::new(0),
                10.5,
                700,
                15.0,
                "ink",
                true,
            ),
            (
                "num",
                "mono",
                FontStackId::new(1),
                9.5,
                500,
                13.0,
                "accent",
                true,
            ),
        ];
        for (name, role, stack, size, weight, leading, color_key, tnum) in defs {
            let color_rgba = colors[color_key];
            v_styles.insert(
                TextStyleId::new_unchecked(name.to_owned()),
                ValidatedTextStyle {
                    font_role: FontRoleId::new_unchecked(role.to_owned()),
                    size: Pt::positive("s", size).unwrap(),
                    weight,
                    italic: false,
                    leading: Pt::positive("l", leading).unwrap(),
                    letter_spacing: Pt::ZERO,
                    color: ColorSpec::Token(ColorId::new_unchecked(color_key.to_owned())),
                    strong_weight: Some(700),
                    strong_color: None,
                    link_color: Some(ColorSpec::Token(ColorId::new_unchecked(
                        "accent".to_owned(),
                    ))),
                    link_underline: true,
                    tnum,
                },
            );
            b_styles.insert(
                TextStyleId::new_unchecked(name.to_owned()),
                BoundTextStyle {
                    font_stack: stack,
                    size: Pt::positive("s", size).unwrap(),
                    weight,
                    italic: false,
                    leading: Pt::positive("l", leading).unwrap(),
                    letter_spacing: Pt::ZERO,
                    color: color_rgba,
                    strong_weight: Some(700),
                    strong_color: None,
                    link_color: Some(colors["accent"]),
                    link_underline: true,
                    tnum,
                },
            );
        }

        let pages = vec![
            BoundPage {
                id: Some(PageId::new_unchecked("summary".to_owned())),
                size: Size::new(
                    Pt::positive("w", 612.0).unwrap(),
                    Pt::positive("h", 792.0).unwrap(),
                )
                .unwrap(),
                fill: None,
                page_number: "1".to_owned(),
                bookmark: None,
                active_theme: theme_id.clone(),
                root: None,
                node_by_element_id: IndexMap::new(),
                spans: Vec::new(),
                span_by_id: IndexMap::new(),
            },
            BoundPage {
                id: Some(PageId::new_unchecked("appendix".to_owned())),
                size: Size::new(
                    Pt::positive("w", 612.0).unwrap(),
                    Pt::positive("h", 792.0).unwrap(),
                )
                .unwrap(),
                fill: None,
                page_number: "A-1".to_owned(),
                bookmark: None,
                active_theme: theme_id.clone(),
                root: None,
                node_by_element_id: IndexMap::new(),
                spans: Vec::new(),
                span_by_id: IndexMap::new(),
            },
        ];
        let mut page_index_by_id = IndexMap::new();
        page_index_by_id.insert(PageId::new_unchecked("summary".to_owned()), 0);
        page_index_by_id.insert(PageId::new_unchecked("appendix".to_owned()), 1);

        ThemeFixture {
            theme_id,
            validated_theme: ValidatedTheme {
                colors: colors.clone(),
                fonts: v_fonts,
                text_styles: v_styles,
                table_styles: IndexMap::new(),
                chart: None,
            },
            bound_theme: BoundTheme {
                colors,
                fonts: b_fonts,
                text_styles: b_styles,
                table_styles: IndexMap::new(),
                chart: None,
            },
            pages,
            page_index_by_id,
        }
    }

    #[test]
    fn bind_table_resolves_fill_align_colspan_typography_valign_padding_striping_and_inlines() {
        let mut fx = build_fixture();
        let style_id = TableStyleId::new_unchecked("financial".to_owned());

        let style_spec: TableStyleSpec = serde_json::from_value(json!({
            "cellPadding": { "top": 4.0, "right": 6.0, "bottom": 4.0, "left": 6.0 },
            "headerPadding": { "top": 8.0, "right": 6.0, "bottom": 8.0, "left": 6.0 },
            "valign": "start",
            "headerValign": "end",
            "sectionValign": "center",
            "subtotalValign": "center",
            "totalValign": "end",
            "textStyle": "body",
            "headerTextStyle": "header",
            "sectionTextStyle": "section",
            "subtotalTextStyle": "subtotal",
            "totalTextStyle": "total",
            "baseFill": { "type": "solid", "color": "base" },
            "headerFill": { "type": "solid", "color": "header" },
            "stripeFill": { "type": "solid", "color": "stripe" },
            "sectionFill": { "type": "solid", "color": "section" },
            "subtotalFill": { "type": "solid", "color": "subtotal" },
            "totalFill": { "type": "solid", "color": "total" },
            "topRule": { "type": "solid", "weight": 1.0, "color": "header" },
            "bottomRule": { "type": "double", "weight": 0.5, "gap": 1.5, "color": "ink" }
        }))
        .unwrap();

        let v_style = validate_table_style(
            &style_spec,
            &fx.theme_id,
            &fx.validated_theme,
            "themes[\"light\"].tableStyles[\"financial\"]",
        )
        .unwrap();
        let b_style = bind_table_style(&v_style, &fx.theme_id, &fx.bound_theme, &style_id).unwrap();

        assert_eq!(
            b_style.borders.bottom_rule,
            Some(BoundTableBorder::Double {
                weight: Pt::positive("w", 0.5).unwrap(),
                gap: Pt::non_negative("g", 1.5).unwrap(),
                color: fx.bound_theme.colors["ink"],
            })
        );
        assert_eq!(b_style.borders.bottom_rule.unwrap().thickness_f64(), 2.5);

        fx.validated_theme
            .table_styles
            .insert(style_id.clone(), v_style);
        fx.bound_theme.table_styles.insert(style_id, b_style);

        let table_spec: TableSpec = serde_json::from_value(json!({
            "tableStyle": "financial",
            "columns": [
                { "width": { "type": "auto" }, "align": "start" },
                { "width": { "type": "pt", "value": 80.0 }, "align": "end", "fill": { "type": "solid", "color": "col" } },
                { "width": { "type": "fr", "weight": 1.0 }, "align": "center" }
            ],
            "headers": [
                {
                    "cells": [
                        { "runs": [{ "type": "text", "text": "Item" }] },
                        { "colSpan": 2, "runs": [{ "type": "text", "text": "Spanned Header" }] }
                    ]
                },
                {
                    "fill": { "type": "solid", "color": "row" },
                    "cells": [
                        { "fill": { "type": "none" }, "runs": [{ "type": "text", "text": "Cleared" }] },
                        { "runs": [{ "type": "text", "text": "Col1" }] },
                        { "fill": { "type": "solid", "color": "cell" }, "align": "start", "valign": "start", "runs": [{ "type": "text", "text": "Col2" }] }
                    ]
                }
            ],
            "rows": [
                // body 0: data counter 0 (unstriped -> baseFill on col 0/2, column.fill on col 1)
                {
                    "cells": [
                        {
                            "runs": [
                                { "type": "text", "text": "P" },
                                { "type": "pageNumber" },
                                { "type": "text", "text": "/" },
                                { "type": "totalPages" },
                                { "type": "text", "text": " see " },
                                {
                                    "type": "link",
                                    "href": "#appendix",
                                    "runs": [{ "type": "pageRef", "targetId": "appendix" }]
                                }
                            ]
                        },
                        { "textStyle": "num", "runs": [{ "type": "text", "text": "100" }] },
                        { "color": "accent", "valign": "end", "runs": [{ "type": "strong", "runs": [{ "type": "text", "text": "Hi" }] }] }
                    ]
                },
                // body 1: data counter 1 (striped -> stripeFill on col 0/2; col 1 has cell.fill None clearing column.fill!)
                {
                    "cells": [
                        { "runs": [{ "type": "text", "text": "Odd" }] },
                        { "fill": { "type": "none" }, "runs": [{ "type": "text", "text": "200" }] },
                        { "fill": { "type": "solid", "color": "cell" }, "runs": [{ "type": "text", "text": "300" }] }
                    ]
                },
                // body 2: subtotal (neither stripes nor advances/resets counter -> counter stays 2!)
                {
                    "kind": "subtotal",
                    "cells": [
                        { "runs": [{ "type": "text", "text": "Sub" }] },
                        { "colSpan": 2, "runs": [{ "type": "text", "text": "SubSpan" }] }
                    ]
                },
                // body 3: data counter 2 (even -> unstriped -> baseFill!)
                {
                    "cells": [
                        { "runs": [{ "type": "text", "text": "EvenAfterSub" }] },
                        { "runs": [{ "type": "text", "text": "400" }] },
                        { "runs": [{ "type": "text", "text": "500" }] }
                    ]
                },
                // body 4: total (neither stripes nor advances/resets counter -> counter stays 3!)
                {
                    "kind": "total",
                    "cells": [
                        { "runs": [{ "type": "text", "text": "Tot" }] },
                        { "runs": [{ "type": "text", "text": "600" }] },
                        { "runs": [{ "type": "text", "text": "700" }] }
                    ]
                },
                // body 5: data counter 3 (odd -> striped!)
                {
                    "cells": [
                        { "runs": [{ "type": "text", "text": "OddAfterTot" }] },
                        { "runs": [{ "type": "text", "text": "800" }] },
                        { "runs": [{ "type": "text", "text": "900" }] }
                    ]
                },
                // body 6: section (resets counter to 0, not striped)
                {
                    "kind": "section",
                    "fill": { "type": "solid", "color": "row" },
                    "cells": [
                        { "colSpan": 3, "runs": [{ "type": "text", "text": "Section B" }] }
                    ]
                },
                // body 7: data counter 0 (unstriped after section reset!)
                {
                    "cells": [
                        { "runs": [{ "type": "text", "text": "Reset0" }] },
                        { "runs": [{ "type": "text", "text": "1" }] },
                        { "runs": [{ "type": "text", "text": "2" }] }
                    ]
                },
                // body 8: data counter 1 (striped after reset!)
                {
                    "cells": [
                        { "runs": [{ "type": "text", "text": "Reset1" }] },
                        { "runs": [{ "type": "text", "text": "3" }] },
                        { "runs": [{ "type": "text", "text": "4" }] }
                    ]
                },
                // body 9: data counter 2 (even -> baseFill) with explicit row.fill on colSpan == 1 cells without column.fill;
                // col 1 (which has column.fill) explicitly overrides via cell.fill to avoid TABLE_FILL_CONFLICT.
                {
                    "fill": { "type": "solid", "color": "row" },
                    "cells": [
                        { "runs": [{ "type": "text", "text": "RowFillData" }] },
                        { "fill": { "type": "none" }, "runs": [{ "type": "text", "text": "5" }] },
                        { "runs": [{ "type": "text", "text": "6" }] }
                    ]
                },
                // body 10: data counter 3 (odd -> stripeFill) with explicit row.fill winning over stripeFill on colSpan == 1.
                {
                    "fill": { "type": "solid", "color": "row" },
                    "cells": [
                        { "runs": [{ "type": "text", "text": "RowFillOddData" }] },
                        { "fill": { "type": "solid", "color": "cell" }, "runs": [{ "type": "text", "text": "7" }] },
                        { "runs": [{ "type": "text", "text": "8" }] }
                    ]
                },
                // body 11: subtotal with explicit row.fill winning over subtotalFill on colSpan == 1.
                {
                    "kind": "subtotal",
                    "fill": { "type": "solid", "color": "row" },
                    "cells": [
                        { "runs": [{ "type": "text", "text": "RowFillSub" }] },
                        { "fill": { "type": "none" }, "runs": [{ "type": "text", "text": "9" }] },
                        { "runs": [{ "type": "text", "text": "10" }] }
                    ]
                }
            ]
        }))
        .unwrap();

        let (_, v_table) = validate_table(
            &table_spec,
            "pages[0].root",
            &fx.theme_id,
            &fx.validated_theme,
            &fx.page_index_by_id,
        )
        .unwrap();

        let page_ctx = PageNumberContext {
            page_number: "1",
            total_pages: "2",
            pages: &fx.pages,
        };
        let bound = bind_table(
            v_table,
            &fx.theme_id,
            &fx.bound_theme,
            PathNode::Root("pages[0].root"),
            &page_ctx,
        )
        .unwrap();

        let c = &fx.bound_theme.colors;
        let solid = |name: &str| Some(BoundFill::Solid(c[name]));

        // 2 header rows + 12 body rows = 14 unified rows.
        assert_eq!(bound.rows.len(), 14);

        // Header row 0: uses headerFill, headerPadding, headerValign (End), headerTextStyle, colSpan > 1 skips column.align.
        let h0 = &bound.rows[0];
        assert_eq!(h0.kind, BoundTableRowKind::Header);
        assert_eq!(h0.cells[0].fill, solid("header"));
        assert_eq!(h0.cells[0].padding.top, Pt::non_negative("t", 8.0).unwrap());
        assert_eq!(h0.cells[0].valign, TextAlign::End);
        assert_eq!(h0.cells[0].base_style.weight, 700);
        assert_eq!(h0.cells[0].base_style.color, c["white"]);
        assert!(!h0.cells[0].base_style.tnum);
        assert_eq!(h0.cells[1].fill, solid("header"));
        assert_eq!(h0.cells[1].align, TextAlign::Start); // colSpan=2 skips col 1's End align!

        // Header row 1: row.fill overrides headerFill; column.fill is excluded on headers; cell None clears; cell Solid overrides.
        let h1 = &bound.rows[1];
        assert_eq!(h1.cells[0].fill, None);
        assert_eq!(h1.cells[1].fill, solid("row")); // column.fill excluded on headers!
        assert_eq!(h1.cells[1].align, TextAlign::End); // colSpan=1 inherits column.align!
        assert_eq!(h1.cells[2].fill, solid("cell"));
        assert_eq!(h1.cells[2].align, TextAlign::Start); // cell.align overrides column.align!
        assert_eq!(h1.cells[2].valign, TextAlign::Start); // cell.valign overrides headerValign!

        // Body 0 (rows[2]): data counter 0 -> baseFill, column.fill on col 1, cell.textStyle "num" inherits tnum=true verbatim,
        // body "body" inherits tnum=false verbatim, static inline tokens & link resolved.
        let b0 = &bound.rows[2];
        assert_eq!(b0.kind, BoundTableRowKind::Data);
        assert_eq!(b0.cells[0].padding.top, Pt::non_negative("t", 4.0).unwrap());
        assert_eq!(b0.cells[0].fill, solid("base"));
        assert!(!b0.cells[0].base_style.tnum);
        assert_eq!(b0.cells[0].runs.len(), 2);
        assert_eq!(b0.cells[0].runs[0].text, "P1/2 see ");
        assert_eq!(b0.cells[0].runs[0].link_index, None);
        assert_eq!(b0.cells[0].runs[1].text, "A-1");
        assert_eq!(b0.cells[0].runs[1].link_index, Some(0));
        assert!(b0.cells[0].runs[1].style.underline);
        assert_eq!(
            b0.cells[0].links,
            vec![ValidatedLinkTarget::InternalPage {
                target_id: PageId::new_unchecked("appendix".to_owned()),
                target_page_index: 1,
            }]
        );
        // Col 1: column.fill wins over baseFill, textStyle "num" sets mono + tnum=true + accent color.
        assert_eq!(b0.cells[1].fill, solid("col"));
        assert_eq!(b0.cells[1].align, TextAlign::End);
        assert_eq!(b0.cells[1].base_style.font_stack, FontStackId::new(1));
        assert!(b0.cells[1].base_style.tnum);
        assert_eq!(b0.cells[1].base_style.color, c["accent"]);
        // Col 2: cell.color overrides textStyle color, cell.valign overrides style.valign, strong sets weight 700.
        assert_eq!(b0.cells[2].fill, solid("base"));
        assert_eq!(b0.cells[2].align, TextAlign::Center);
        assert_eq!(b0.cells[2].valign, TextAlign::End);
        assert_eq!(b0.cells[2].base_style.color, c["accent"]);
        assert_eq!(b0.cells[2].runs[0].style.weight, 700);

        // Body 1 (rows[3]): data counter 1 -> stripeFill on col 0, None clears col 1, cell.fill on col 2.
        let b1 = &bound.rows[3];
        assert_eq!(b1.cells[0].fill, solid("stripe"));
        assert_eq!(b1.cells[1].fill, None);
        assert_eq!(b1.cells[2].fill, solid("cell"));

        // Body 2 (rows[4]): subtotal -> subtotalFill, subtotalValign, subtotalTextStyle (tnum=true); colSpan=2 skips col 1's fill & align!
        let b2 = &bound.rows[4];
        assert_eq!(b2.kind, BoundTableRowKind::Subtotal);
        assert_eq!(b2.cells[0].fill, solid("subtotal"));
        assert_eq!(b2.cells[0].valign, TextAlign::Center);
        assert!(b2.cells[0].base_style.tnum);
        assert_eq!(b2.cells[1].fill, solid("subtotal")); // colSpan=2 skips col 1's column.fill!
        assert_eq!(b2.cells[1].align, TextAlign::Start); // colSpan=2 skips col 1's column.align!

        // Body 3 (rows[5]): data counter 2 -> even -> baseFill (subtotal did NOT advance/reset counter!).
        let b3 = &bound.rows[5];
        assert_eq!(b3.cells[0].fill, solid("base"));
        assert_eq!(b3.cells[1].fill, solid("col"));
        assert_eq!(b3.cells[2].fill, solid("base"));

        // Body 4 (rows[6]): total -> totalFill on col 0/2, column.fill beats row.kind totalFill on col 1!
        let b4 = &bound.rows[6];
        assert_eq!(b4.kind, BoundTableRowKind::Total);
        assert_eq!(b4.cells[0].fill, solid("total"));
        assert_eq!(b4.cells[0].valign, TextAlign::End);
        assert_eq!(b4.cells[0].base_style.weight, 700);
        assert!(b4.cells[0].base_style.tnum);
        assert_eq!(b4.cells[1].fill, solid("col")); // column.fill > row.kind totalFill!
        assert_eq!(b4.cells[2].fill, solid("total"));

        // Body 5 (rows[7]): data counter 3 -> odd -> stripeFill (total did NOT advance/reset counter!).
        let b5 = &bound.rows[7];
        assert_eq!(b5.cells[0].fill, solid("stripe"));
        assert_eq!(b5.cells[2].fill, solid("stripe"));

        // Body 6 (rows[8]): section -> resets counter to 0; explicit row.fill applies even with colSpan=3 (skipping col 1 fill).
        let b6 = &bound.rows[8];
        assert_eq!(b6.kind, BoundTableRowKind::Section);
        assert_eq!(b6.cells[0].fill, solid("row"));
        assert_eq!(b6.cells[0].valign, TextAlign::Center);
        assert_eq!(b6.cells[0].base_style.color, c["header"]);

        // Body 7 (rows[9]): data counter 0 after section reset -> baseFill!
        let b7 = &bound.rows[9];
        assert_eq!(b7.cells[0].fill, solid("base"));
        assert_eq!(b7.cells[2].fill, solid("base"));

        // Body 8 (rows[10]): data counter 1 after section reset -> stripeFill!
        let b8 = &bound.rows[10];
        assert_eq!(b8.cells[0].fill, solid("stripe"));
        assert_eq!(b8.cells[2].fill, solid("stripe"));

        // Body 9 (rows[11]): colSpan == 1 explicit row.fill beats baseFill on cols without column.fill; cell None clears col 1.
        let b9 = &bound.rows[11];
        assert_eq!(b9.kind, BoundTableRowKind::Data);
        assert_eq!(b9.cells[0].fill, solid("row"));
        assert_eq!(b9.cells[1].fill, None);
        assert_eq!(b9.cells[2].fill, solid("row"));

        // Body 10 (rows[12]): colSpan == 1 explicit row.fill beats stripeFill on odd data row; cell Solid beats row.fill.
        let b10 = &bound.rows[12];
        assert_eq!(b10.kind, BoundTableRowKind::Data);
        assert_eq!(b10.cells[0].fill, solid("row"));
        assert_eq!(b10.cells[1].fill, solid("cell"));
        assert_eq!(b10.cells[2].fill, solid("row"));

        // Body 11 (rows[13]): colSpan == 1 explicit row.fill beats subtotalFill on subtotal row.
        let b11 = &bound.rows[13];
        assert_eq!(b11.kind, BoundTableRowKind::Subtotal);
        assert_eq!(b11.cells[0].fill, solid("row"));
        assert_eq!(b11.cells[1].fill, None);
        assert_eq!(b11.cells[2].fill, solid("row"));
    }

    #[test]
    fn bind_table_defaults_header_padding_to_cell_padding_and_falls_back_to_base_fill() {
        let mut fx = build_fixture();
        let style_id = TableStyleId::new_unchecked("minimal".to_owned());
        let style_spec: TableStyleSpec = serde_json::from_value(json!({
            "cellPadding": { "top": 3.0, "right": 5.0, "bottom": 3.0, "left": 5.0 },
            "textStyle": "body",
            "baseFill": { "type": "solid", "color": "base" }
        }))
        .unwrap();
        let v_style = validate_table_style(
            &style_spec,
            &fx.theme_id,
            &fx.validated_theme,
            "themes[\"light\"].tableStyles[\"minimal\"]",
        )
        .unwrap();
        let b_style = bind_table_style(&v_style, &fx.theme_id, &fx.bound_theme, &style_id).unwrap();
        assert_eq!(
            b_style.header_padding,
            ValidatedEdges {
                top: Pt::non_negative("t", 3.0).unwrap(),
                right: Pt::non_negative("r", 5.0).unwrap(),
                bottom: Pt::non_negative("b", 3.0).unwrap(),
                left: Pt::non_negative("l", 5.0).unwrap(),
            }
        );

        fx.validated_theme
            .table_styles
            .insert(style_id.clone(), v_style);
        fx.bound_theme.table_styles.insert(style_id, b_style);

        let table_spec: TableSpec = serde_json::from_value(json!({
            "tableStyle": "minimal",
            "columns": [{ "width": { "type": "auto" } }],
            "headers": [{ "cells": [{ "runs": [{ "type": "text", "text": "H" }] }] }],
            "rows": [
                { "cells": [{ "runs": [{ "type": "text", "text": "D0" }] }] },
                { "cells": [{ "runs": [{ "type": "text", "text": "D1" }] }] },
                { "kind": "section", "cells": [{ "runs": [{ "type": "text", "text": "S" }] }] }
            ]
        }))
        .unwrap();
        let (_, v_table) = validate_table(
            &table_spec,
            "pages[0].root",
            &fx.theme_id,
            &fx.validated_theme,
            &fx.page_index_by_id,
        )
        .unwrap();
        let page_ctx = PageNumberContext {
            page_number: "1",
            total_pages: "2",
            pages: &fx.pages,
        };
        let bound = bind_table(
            v_table.clone(),
            &fx.theme_id,
            &fx.bound_theme,
            PathNode::Root("pages[0].root"),
            &page_ctx,
        )
        .unwrap();

        let expected_base = Some(BoundFill::Solid(fx.bound_theme.colors["base"]));
        // Header falls back to baseFill and cellPadding when headerFill/headerPadding omitted.
        assert_eq!(bound.rows[0].cells[0].fill, expected_base);
        assert_eq!(
            bound.rows[0].cells[0].padding.top,
            Pt::non_negative("t", 3.0).unwrap()
        );
        // Odd data row without stripeFill falls back to baseFill.
        assert_eq!(bound.rows[2].cells[0].fill, expected_base);
        // Section row without sectionFill falls back to baseFill.
        assert_eq!(bound.rows[3].cells[0].fill, expected_base);

        // Missing tableStyle in Pass 2 returns UnknownTableStyle.
        let mut empty_theme = fx.bound_theme.clone();
        empty_theme.table_styles.clear();
        let err = bind_table(
            v_table.clone(),
            &fx.theme_id,
            &empty_theme,
            PathNode::Root("pages[0].root"),
            &page_ctx,
        )
        .unwrap_err();
        assert_eq!(err.code(), ErrorCode::UnknownTableStyle);
        assert_eq!(err.ast_path(), Some("pages[0].root.tableStyle"));

        // Defensive Pass 2 TABLE_FILL_CONFLICT check if constructed bypassing Pass 1.
        let mut tampered = v_table;
        tampered.columns[0].fill = Some(crate::compiler::ingest::ValidatedFill::Solid(
            ColorSpec::Token(ColorId::new_unchecked("col".to_owned())),
        ));
        tampered.rows[0].fill = Some(crate::compiler::ingest::ValidatedFill::Solid(
            ColorSpec::Token(ColorId::new_unchecked("row".to_owned())),
        ));
        let err = bind_table(
            tampered,
            &fx.theme_id,
            &fx.bound_theme,
            PathNode::Root("pages[0].root"),
            &page_ctx,
        )
        .unwrap_err();
        assert!(matches!(
            err,
            F10Error::TableFillConflict {
                ref ast_path,
                row: 0,
                col: 0,
            } if ast_path == "pages[0].root.rows[0].cells[0]"
        ));
    }

    #[test]
    fn bind_table_resolves_gradients_lazy_links_and_escaped_style_error_paths() {
        let mut fx = build_fixture();
        let style_id = TableStyleId::new_unchecked("grad\\1".to_owned());
        let style_spec: TableStyleSpec = serde_json::from_value(json!({
            "cellPadding": { "top": 2.0, "right": 4.0, "bottom": 2.0, "left": 4.0 },
            "textStyle": "body",
            "totalFill": {
                "type": "linearGradient",
                "start": { "x": 0.0, "y": 0.0 },
                "end": { "x": 1.0, "y": 0.0 },
                "stops": [
                    { "offset": 0.0, "color": "base" },
                    { "offset": 1.0, "color": "total" }
                ]
            }
        }))
        .unwrap();
        let v_style = validate_table_style(
            &style_spec,
            &fx.theme_id,
            &fx.validated_theme,
            "themes[\"light\"].tableStyles[\"grad\\\\1\"]",
        )
        .unwrap();
        let b_style = bind_table_style(&v_style, &fx.theme_id, &fx.bound_theme, &style_id).unwrap();

        fx.validated_theme
            .table_styles
            .insert(style_id.clone(), v_style.clone());
        fx.bound_theme.table_styles.insert(style_id, b_style);

        let table_spec: TableSpec = serde_json::from_value(json!({
            "tableStyle": "grad\\1",
            "columns": [{ "width": { "type": "auto" } }],
            "rows": [
                {
                    "kind": "total",
                    "cells": [{
                        "runs": [
                            { "type": "link", "href": "https://empty.example", "runs": [] },
                            { "type": "link", "href": "https://a.example", "runs": [{ "type": "text", "text": "A" }] },
                            { "type": "link", "href": "https://b.example", "runs": [{ "type": "text", "text": "B" }] }
                        ]
                    }]
                },
                {
                    "cells": [{
                        "fill": {
                            "type": "linearGradient",
                            "start": { "x": 0.0, "y": 0.0 },
                            "end": { "x": 0.0, "y": 1.0 },
                            "stops": [
                                { "offset": 0.0, "color": "cell" },
                                { "offset": 1.0, "color": "#000000" }
                            ]
                        },
                        "runs": []
                    }]
                }
            ]
        }))
        .unwrap();
        let (_, v_table) = validate_table(
            &table_spec,
            "pages[0].root",
            &fx.theme_id,
            &fx.validated_theme,
            &fx.page_index_by_id,
        )
        .unwrap();
        let page_ctx = PageNumberContext {
            page_number: "1",
            total_pages: "2",
            pages: &fx.pages,
        };
        let bound = bind_table(
            v_table,
            &fx.theme_id,
            &fx.bound_theme,
            PathNode::Root("pages[0].root"),
            &page_ctx,
        )
        .unwrap();

        // Total row inherits bound LinearGradient; empty link omitted; two adjacent links stay distinct.
        let r0_cell = &bound.rows[0].cells[0];
        assert!(matches!(
            r0_cell.fill,
            Some(BoundFill::LinearGradient { .. })
        ));
        assert_eq!(r0_cell.links.len(), 2);
        assert_eq!(r0_cell.runs.len(), 2);
        assert_eq!(r0_cell.runs[0].link_index, Some(0));
        assert_eq!(r0_cell.runs[1].link_index, Some(1));

        // Cell LinearGradient resolves stops concretely; empty runs produce empty runs/links.
        let r1_cell = &bound.rows[1].cells[0];
        let Some(BoundFill::LinearGradient { stops, .. }) = &r1_cell.fill else {
            panic!("expected BoundFill::LinearGradient");
        };
        assert_eq!(stops[0].color, fx.bound_theme.colors["cell"]);
        assert_eq!(stops[1].color, rgba(0, 0, 0));
        assert!(r1_cell.runs.is_empty());
        assert!(r1_cell.links.is_empty());

        // Escaped theme/tableStyle error path on defensive Pass 2 lookup failure.
        let escaped_theme_id = ThemeId::new_unchecked("dark\"1".to_owned());
        let escaped_style_id = TableStyleId::new_unchecked("fin\\a".to_owned());
        let mut bad_style = v_style;
        bad_style.text_style = TextStyleId::new_unchecked("ghost".to_owned());
        let err = bind_table_style(
            &bad_style,
            &escaped_theme_id,
            &fx.bound_theme,
            &escaped_style_id,
        )
        .unwrap_err();
        assert_eq!(err.code(), ErrorCode::UnknownTextStyle);
        assert_eq!(
            err.ast_path(),
            Some("themes[\"dark\\\"1\"].tableStyles[\"fin\\\\a\"].textStyle")
        );
    }

    #[test]
    fn bind_table_column_text_style_and_color_lattices_apply_only_to_single_col_body_cells() {
        let mut fx = build_fixture();

        // Add a column-specific textStyle with distinct strongWeight, strongColor, linkColor,
        // linkUnderline, leading, and tnum, plus a distinct cell override textStyle.
        let col_color_rgba = rgba(12, 100, 80);
        let strong_color_rgba = rgba(180, 20, 40);
        let cell_style_rgba = rgba(120, 40, 160);
        let explicit_cell_rgba = rgba(200, 90, 10);
        fx.validated_theme
            .colors
            .insert(ColorId::new_unchecked("colInk".to_owned()), col_color_rgba);
        fx.bound_theme
            .colors
            .insert(ColorId::new_unchecked("colInk".to_owned()), col_color_rgba);
        fx.validated_theme.colors.insert(
            ColorId::new_unchecked("strongRed".to_owned()),
            strong_color_rgba,
        );
        fx.bound_theme.colors.insert(
            ColorId::new_unchecked("strongRed".to_owned()),
            strong_color_rgba,
        );
        fx.validated_theme.colors.insert(
            ColorId::new_unchecked("cellStyleInk".to_owned()),
            cell_style_rgba,
        );
        fx.bound_theme.colors.insert(
            ColorId::new_unchecked("cellStyleInk".to_owned()),
            cell_style_rgba,
        );
        fx.validated_theme.colors.insert(
            ColorId::new_unchecked("explicitCell".to_owned()),
            explicit_cell_rgba,
        );
        fx.bound_theme.colors.insert(
            ColorId::new_unchecked("explicitCell".to_owned()),
            explicit_cell_rgba,
        );

        let col_style_id = TextStyleId::new_unchecked("colStyle".to_owned());
        fx.validated_theme.text_styles.insert(
            col_style_id.clone(),
            ValidatedTextStyle {
                font_role: FontRoleId::new_unchecked("mono".to_owned()),
                size: Pt::positive("s", 8.5).unwrap(),
                weight: 500,
                italic: false,
                leading: Pt::positive("l", 11.5).unwrap(),
                letter_spacing: Pt::ZERO,
                color: ColorSpec::Token(ColorId::new_unchecked("accent".to_owned())),
                strong_weight: Some(800),
                strong_color: Some(ColorSpec::Token(ColorId::new_unchecked(
                    "strongRed".to_owned(),
                ))),
                link_color: Some(ColorSpec::Token(ColorId::new_unchecked(
                    "colInk".to_owned(),
                ))),
                link_underline: false,
                tnum: true,
            },
        );
        fx.bound_theme.text_styles.insert(
            col_style_id,
            BoundTextStyle {
                font_stack: FontStackId::new(1),
                size: Pt::positive("s", 8.5).unwrap(),
                weight: 500,
                italic: false,
                leading: Pt::positive("l", 11.5).unwrap(),
                letter_spacing: Pt::ZERO,
                color: fx.bound_theme.colors["accent"],
                strong_weight: Some(800),
                strong_color: Some(strong_color_rgba),
                link_color: Some(col_color_rgba),
                link_underline: false,
                tnum: true,
            },
        );

        let cell_style_id = TextStyleId::new_unchecked("cellStyle".to_owned());
        fx.validated_theme.text_styles.insert(
            cell_style_id.clone(),
            ValidatedTextStyle {
                font_role: FontRoleId::new_unchecked("sans".to_owned()),
                size: Pt::positive("s", 11.0).unwrap(),
                weight: 600,
                italic: true,
                leading: Pt::positive("l", 16.0).unwrap(),
                letter_spacing: Pt::ZERO,
                color: ColorSpec::Token(ColorId::new_unchecked("cellStyleInk".to_owned())),
                strong_weight: Some(900),
                strong_color: None,
                link_color: None,
                link_underline: false,
                tnum: false,
            },
        );
        fx.bound_theme.text_styles.insert(
            cell_style_id,
            BoundTextStyle {
                font_stack: FontStackId::new(0),
                size: Pt::positive("s", 11.0).unwrap(),
                weight: 600,
                italic: true,
                leading: Pt::positive("l", 16.0).unwrap(),
                letter_spacing: Pt::ZERO,
                color: cell_style_rgba,
                strong_weight: Some(900),
                strong_color: None,
                link_color: None,
                link_underline: false,
                tnum: false,
            },
        );

        let style_id = TableStyleId::new_unchecked("fin".to_owned());
        let style_spec: TableStyleSpec = serde_json::from_value(json!({
            "cellPadding": { "top": 2.0, "right": 4.0, "bottom": 2.0, "left": 4.0 },
            "textStyle": "body",
            "headerTextStyle": "header",
            "sectionTextStyle": "section",
            "subtotalTextStyle": "subtotal",
            "totalTextStyle": "total"
        }))
        .unwrap();
        let v_style = validate_table_style(
            &style_spec,
            &fx.theme_id,
            &fx.validated_theme,
            "themes[\"light\"].tableStyles[\"fin\"]",
        )
        .unwrap();
        let b_style = bind_table_style(&v_style, &fx.theme_id, &fx.bound_theme, &style_id).unwrap();
        fx.validated_theme
            .table_styles
            .insert(style_id.clone(), v_style);
        fx.bound_theme.table_styles.insert(style_id, b_style);

        // Columns:
        // 0: textStyle only ("colStyle", whose color is "accent")
        // 1: color only ("colInk")
        // 2: both textStyle ("colStyle") and color ("colInk")
        // 3: plain (neither)
        let table_spec: TableSpec = serde_json::from_value(json!({
            "tableStyle": "fin",
            "columns": [
                { "width": { "type": "auto" }, "textStyle": "colStyle" },
                { "width": { "type": "auto" }, "color": "colInk" },
                { "width": { "type": "auto" }, "color": "colInk", "textStyle": "colStyle" },
                { "width": { "type": "auto" } }
            ],
            "headers": [
                {
                    "cells": [
                        { "runs": [{ "type": "text", "text": "H0" }] },
                        { "runs": [{ "type": "text", "text": "H1" }] },
                        { "runs": [{ "type": "text", "text": "H2" }] },
                        { "runs": [{ "type": "text", "text": "H3" }] }
                    ]
                }
            ],
            "rows": [
                // row 0: data row inheriting column defaults (including strong & link axes)
                {
                    "kind": "data",
                    "cells": [
                        {
                            "runs": [
                                { "type": "text", "text": "D0 " },
                                { "type": "strong", "runs": [{ "type": "text", "text": "B" }] },
                                { "type": "link", "href": "https://a.example", "runs": [{ "type": "text", "text": "L" }] }
                            ]
                        },
                        { "runs": [{ "type": "text", "text": "D1" }] },
                        { "runs": [{ "type": "text", "text": "D2" }] },
                        { "runs": [{ "type": "text", "text": "D3" }] }
                    ]
                },
                // row 1: data row testing inner-entity-wins cell overrides
                {
                    "kind": "data",
                    "cells": [
                        // cell.textStyle beats column.textStyle
                        { "textStyle": "cellStyle", "runs": [{ "type": "text", "text": "O0" }] },
                        // cell.textStyle without cell.color beats column.color!
                        { "textStyle": "cellStyle", "runs": [{ "type": "text", "text": "O1" }] },
                        // cell.textStyle + cell.color: cell.color wins over all
                        { "textStyle": "cellStyle", "color": "explicitCell", "runs": [{ "type": "text", "text": "O2" }] },
                        // col 3 plain with explicit cell.color
                        { "color": "explicitCell", "runs": [{ "type": "text", "text": "O3" }] }
                    ]
                },
                // row 2: section row with colSpan > 1 skipping column textStyle/color, plus colSpan == 1
                {
                    "kind": "section",
                    "cells": [
                        { "colSpan": 2, "runs": [{ "type": "text", "text": "S01" }] },
                        { "runs": [{ "type": "text", "text": "S2" }] },
                        { "runs": [{ "type": "text", "text": "S3" }] }
                    ]
                },
                // row 3: subtotal row (`column.textStyle` beats `subtotalTextStyle`; `column.color` keeps `subtotal` weight)
                {
                    "kind": "subtotal",
                    "cells": [
                        { "runs": [{ "type": "text", "text": "Sub0" }] },
                        { "runs": [{ "type": "text", "text": "Sub1" }] },
                        { "colSpan": 2, "runs": [{ "type": "text", "text": "Sub23" }] }
                    ]
                },
                // row 4: total row (`column.textStyle` beats `totalTextStyle`; `column.color` keeps `total` weight)
                {
                    "kind": "total",
                    "cells": [
                        { "runs": [{ "type": "text", "text": "Tot0" }] },
                        { "runs": [{ "type": "text", "text": "Tot1" }] },
                        { "color": "explicitCell", "runs": [{ "type": "text", "text": "Tot2" }] },
                        { "runs": [{ "type": "text", "text": "Tot3" }] }
                    ]
                }
            ]
        }))
        .unwrap();

        let (_, v_table) = validate_table(
            &table_spec,
            "pages[0].root",
            &fx.theme_id,
            &fx.validated_theme,
            &fx.page_index_by_id,
        )
        .unwrap();
        let page_ctx = PageNumberContext {
            page_number: "1",
            total_pages: "2",
            pages: &fx.pages,
        };
        let bound = bind_table(
            v_table.clone(),
            &fx.theme_id,
            &fx.bound_theme,
            PathNode::Root("pages[0].root"),
            &page_ctx,
        )
        .unwrap();

        let ink = fx.bound_theme.colors["ink"];
        let white = fx.bound_theme.colors["white"];
        let header_color = fx.bound_theme.colors["header"];
        let accent = fx.bound_theme.colors["accent"];

        // Headers ignore both `column.textStyle` and `column.color`.
        for h_cell in &bound.rows[0].cells {
            assert_eq!(h_cell.base_style.font_stack, FontStackId::new(0));
            assert_eq!(h_cell.base_style.weight, 700);
            assert_eq!(h_cell.base_style.color, white);
            assert_eq!(h_cell.leading, Pt::positive("l", 12.0).unwrap());
        }

        // Data row 0 (bound.rows[1]):
        let d0 = &bound.rows[1].cells[0];
        assert_eq!(d0.base_style.font_stack, FontStackId::new(1));
        assert_eq!(d0.base_style.size, Pt::positive("s", 8.5).unwrap());
        assert_eq!(d0.base_style.weight, 500);
        assert_eq!(d0.base_style.color, accent);
        assert!(d0.base_style.tnum);
        assert_eq!(d0.leading, Pt::positive("l", 11.5).unwrap());
        // Inherited `strongWeight`, `strongColor`, `linkColor`, `linkUnderline` from `colStyle`:
        assert_eq!(d0.runs[1].style.weight, 800);
        assert_eq!(d0.runs[1].style.color, strong_color_rgba);
        assert_eq!(d0.runs[2].style.color, col_color_rgba);
        assert!(!d0.runs[2].style.underline);

        let d1 = &bound.rows[1].cells[1];
        assert_eq!(d1.base_style.font_stack, FontStackId::new(0));
        assert_eq!(d1.base_style.weight, 400);
        assert_eq!(d1.base_style.color, col_color_rgba);
        assert!(!d1.base_style.tnum);

        // Col 2 has both `column.color` and `column.textStyle`: `column.color` beats `column.textStyle.color`.
        let d2 = &bound.rows[1].cells[2];
        assert_eq!(d2.base_style.font_stack, FontStackId::new(1));
        assert_eq!(d2.base_style.weight, 500);
        assert_eq!(d2.base_style.color, col_color_rgba);
        assert!(d2.base_style.tnum);
        assert_eq!(d2.leading, Pt::positive("l", 11.5).unwrap());

        let d3 = &bound.rows[1].cells[3];
        assert_eq!(d3.base_style.color, ink);
        assert_eq!(d3.base_style.weight, 400);

        // Data row 1 (bound.rows[2]): inner-entity-wins cell overrides.
        let o0 = &bound.rows[2].cells[0];
        assert_eq!(o0.base_style.font_stack, FontStackId::new(0));
        assert_eq!(o0.base_style.color, cell_style_rgba);
        assert_eq!(o0.leading, Pt::positive("l", 16.0).unwrap());

        // Crucial inner-entity-wins assertion: explicit `cell.textStyle` (no `cell.color`) beats `column.color`.
        let o1 = &bound.rows[2].cells[1];
        assert_eq!(o1.base_style.color, cell_style_rgba);
        assert_eq!(o1.base_style.weight, 600);
        assert!(o1.base_style.italic);

        // Explicit `cell.color` beats `cell.textStyle.color`, `column.color`, and `column.textStyle.color`.
        let o2 = &bound.rows[2].cells[2];
        assert_eq!(o2.base_style.color, explicit_cell_rgba);
        assert_eq!(o2.base_style.weight, 600);

        let o3 = &bound.rows[2].cells[3];
        assert_eq!(o3.base_style.color, explicit_cell_rgba);

        // Section row (bound.rows[3]): colSpan=2 skips col 0 `textStyle` & col 1 `color`; col 2 single applies.
        let s01 = &bound.rows[3].cells[0];
        assert_eq!(s01.base_style.font_stack, FontStackId::new(0));
        assert_eq!(s01.base_style.weight, 600);
        assert_eq!(s01.base_style.color, header_color);
        let s2 = &bound.rows[3].cells[1];
        assert_eq!(s2.base_style.font_stack, FontStackId::new(1));
        assert_eq!(s2.base_style.color, col_color_rgba);

        // Subtotal row (bound.rows[4]):
        let sub0 = &bound.rows[4].cells[0];
        assert_eq!(sub0.base_style.weight, 500); // `column.textStyle` overrides `subtotalTextStyle`
        assert_eq!(sub0.base_style.color, accent);
        let sub1 = &bound.rows[4].cells[1];
        assert_eq!(sub1.base_style.weight, 600); // keeps `subtotalTextStyle` weight
        assert_eq!(sub1.base_style.color, col_color_rgba); // `column.color` overrides `subtotalTextStyle.color`
        let sub23 = &bound.rows[4].cells[2];
        assert_eq!(sub23.base_style.weight, 600); // `colSpan=2` skips `column.textStyle` & `column.color`
        assert_eq!(sub23.base_style.color, ink);

        // Total row (bound.rows[5]):
        let tot0 = &bound.rows[5].cells[0];
        assert_eq!(tot0.base_style.weight, 500);
        assert_eq!(tot0.base_style.color, accent);
        let tot1 = &bound.rows[5].cells[1];
        assert_eq!(tot1.base_style.weight, 700);
        assert_eq!(tot1.base_style.color, col_color_rgba);
        let tot2 = &bound.rows[5].cells[2];
        assert_eq!(tot2.base_style.weight, 500); // inherits `colStyle` typography
        assert_eq!(tot2.base_style.color, explicit_cell_rgba); // `cell.color` beats `column.color`
        let tot3 = &bound.rows[5].cells[3];
        assert_eq!(tot3.base_style.weight, 700);
        assert_eq!(tot3.base_style.color, ink);

        // Defensive Pass 2 eager binding failures even on header-only tables.
        let mut bad_col_color = v_table.clone();
        bad_col_color.rows.clear();
        bad_col_color.columns[1].color = Some(ColorSpec::Token(ColorId::new_unchecked(
            "ghostColor".to_owned(),
        )));
        let err = bind_table(
            bad_col_color,
            &fx.theme_id,
            &fx.bound_theme,
            PathNode::Root("pages[0].root"),
            &page_ctx,
        )
        .unwrap_err();
        assert_eq!(err.code(), ErrorCode::UnknownColorToken);
        assert_eq!(err.ast_path(), Some("pages[0].root.columns[1].color"));

        let mut bad_col_style = v_table;
        bad_col_style.rows.clear();
        bad_col_style.columns[0].text_style = Some(TextStyleId::new_unchecked("ghost".to_owned()));
        let err = bind_table(
            bad_col_style,
            &fx.theme_id,
            &fx.bound_theme,
            PathNode::Root("pages[0].root"),
            &page_ctx,
        )
        .unwrap_err();
        assert_eq!(err.code(), ErrorCode::UnknownTextStyle);
        assert_eq!(err.ast_path(), Some("pages[0].root.columns[0].textStyle"));
    }
}
