//! Layer 3 PPTX native table (`<p:graphicFrame><a:tbl>`) emitter.

use crate::compiler::bind::table::{BoundTable, BoundTableBorder, BoundTableCell};
use crate::compiler::emit::common::validate_table_shape;
use crate::compiler::emit::pptx::style::{write_fill, write_no_fill_ln, write_table_border_ln};
use crate::compiler::emit::pptx::text::{RichTextContext, RichTextSpec, write_text_paragraphs};
use crate::compiler::emit::pptx::units::Emu;
use crate::compiler::emit::pptx::xml::XmlWriter;
use crate::compiler::layout::table::{
    LaidOutTable, LaidOutTableCell, LaidOutTableRow, LaidOutVerticalRule,
};
use crate::error::{EmitTarget, F10Error};
use crate::geometry::{Pt, Rect, Size};
use crate::id::NodeId;
use crate::spec::TextAlign;
use crate::text::ShapedParagraph;

const TABLE_GRAPHIC_DATA_URI: &str = "http://schemas.openxmlformats.org/drawingml/2006/table";

#[derive(Clone, Copy)]
struct CellRowContext<'a> {
    laid_out_row: &'a LaidOutTableRow,
    num_cols: usize,
    vertical_rules: &'a [LaidOutVerticalRule],
    ln_t: Option<BoundTableBorder>,
    ln_b: Option<BoundTableBorder>,
}

/// Emits one native OOXML `<p:graphicFrame><a:tbl>` from bound and laid-out table IR.
pub(super) fn emit_table(
    w: &mut XmlWriter,
    node_id: NodeId,
    bound_table: &BoundTable,
    laid_out_table: &LaidOutTable,
    node_rect: Rect,
    content_size: Size,
    ctx: &mut RichTextContext<'_, '_>,
) -> Result<(), F10Error> {
    validate_table_shape(node_id, bound_table, laid_out_table, EmitTarget::Pptx)?;

    if bound_table.rows.is_empty() || bound_table.columns.is_empty() {
        if !laid_out_table.rows.is_empty()
            || !laid_out_table.col_starts.is_empty()
            || !laid_out_table.col_ends.is_empty()
            || !laid_out_table.horizontal_rules.is_empty()
            || !laid_out_table.vertical_rules.is_empty()
        {
            return Err(F10Error::PptxEmitFailed {
                reason: format!(
                    "empty table geometry mismatch for node {node_id}: expected empty rows, tracks, and rules"
                ),
            });
        }
        return Ok(());
    }

    let num_cols = bound_table.columns.len();
    let num_rows = bound_table.rows.len();

    if laid_out_table.col_starts.len() != num_cols || laid_out_table.col_ends.len() != num_cols {
        return Err(F10Error::PptxEmitFailed {
            reason: format!(
                "table column track count mismatch for node {node_id}: bound has {num_cols} columns, layout has {} col_starts and {} col_ends",
                laid_out_table.col_starts.len(),
                laid_out_table.col_ends.len(),
            ),
        });
    }

    let horiz_borders = index_horizontal_borders(node_id, num_rows, laid_out_table)?;
    validate_vertical_rules(node_id, num_cols, &laid_out_table.vertical_rules)?;
    validate_row_column_coverage(node_id, num_cols, bound_table, laid_out_table)?;

    let frame_x = Emu::from_pt("table x", node_rect.x())?;
    let frame_y = Emu::from_pt("table y", node_rect.y())?;
    let total_w = Emu::from_non_negative_pt("table width", laid_out_table.tracks_total_width)?;
    let total_h = Emu::from_non_negative_pt("table height", content_size.height())?;

    let col_widths = compute_column_pitches_emu(
        &laid_out_table.col_starts,
        &laid_out_table.col_ends,
        total_w,
    )?;
    let row_heights = compute_row_pitches_emu(&laid_out_table.rows, total_h)?;

    let shape_id = ctx.slide_ctx.next_shape_id()?;
    let id_str = shape_id.to_string();
    let name = format!("Table {shape_id}");
    let x_str = frame_x.to_string();
    let y_str = frame_y.to_string();
    let cx_str = total_w.to_string();
    let cy_str = total_h.to_string();

    w.elem("p:graphicFrame", &[], |w| {
        w.elem("p:nvGraphicFramePr", &[], |w| {
            w.empty(
                "p:cNvPr",
                &[("id", id_str.as_str()), ("name", name.as_str())],
            )?;
            w.elem("p:cNvGraphicFramePr", &[], |w| {
                w.empty("a:graphicFrameLocks", &[("noGrp", "1")])
            })?;
            w.empty("p:nvPr", &[])
        })?;
        w.elem("p:xfrm", &[], |w| {
            w.empty("a:off", &[("x", x_str.as_str()), ("y", y_str.as_str())])?;
            w.empty("a:ext", &[("cx", cx_str.as_str()), ("cy", cy_str.as_str())])
        })?;
        w.elem("a:graphic", &[], |w| {
            w.elem("a:graphicData", &[("uri", TABLE_GRAPHIC_DATA_URI)], |w| {
                w.elem("a:tbl", &[], |w| {
                    w.empty("a:tblPr", &[])?;
                    w.elem("a:tblGrid", &[], |w| {
                        for &col_w in &col_widths {
                            let w_str = col_w.to_string();
                            w.empty("a:gridCol", &[("w", w_str.as_str())])?;
                        }
                        Ok(())
                    })?;
                    for (row_idx, ((bound_row, laid_out_row), &row_h)) in bound_table
                        .rows
                        .iter()
                        .zip(&laid_out_table.rows)
                        .zip(&row_heights)
                        .enumerate()
                    {
                        let h_str = row_h.to_string();
                        let row_ctx = CellRowContext {
                            laid_out_row,
                            num_cols,
                            vertical_rules: &laid_out_table.vertical_rules,
                            ln_t: horiz_borders.get(row_idx).copied().flatten(),
                            ln_b: horiz_borders.get(row_idx + 1).copied().flatten(),
                        };
                        w.elem("a:tr", &[("h", h_str.as_str())], |w| {
                            for (bound_cell, laid_out_cell) in
                                bound_row.cells.iter().zip(&laid_out_row.cells)
                            {
                                emit_cell_and_merges(w, bound_cell, laid_out_cell, row_ctx, ctx)?;
                            }
                            Ok(())
                        })?;
                    }
                    Ok(())
                })
            })
        })
    })
}

fn index_horizontal_borders(
    node_id: NodeId,
    num_rows: usize,
    laid_out_table: &LaidOutTable,
) -> Result<Vec<Option<BoundTableBorder>>, F10Error> {
    let mut borders = vec![None; num_rows + 1];
    for rule in &laid_out_table.horizontal_rules {
        let Some(slot) = borders.get_mut(rule.boundary_index) else {
            return Err(F10Error::PptxEmitFailed {
                reason: format!(
                    "table horizontal rule boundary_index {} out of range 0..={num_rows} for node {node_id}",
                    rule.boundary_index
                ),
            });
        };
        if slot.is_some() {
            return Err(F10Error::PptxEmitFailed {
                reason: format!(
                    "duplicate table horizontal rule boundary_index {} for node {node_id}",
                    rule.boundary_index
                ),
            });
        }
        *slot = Some(rule.border);
    }
    Ok(borders)
}

fn validate_vertical_rules(
    node_id: NodeId,
    num_cols: usize,
    vertical_rules: &[LaidOutVerticalRule],
) -> Result<(), F10Error> {
    for rule in vertical_rules {
        if !rule
            .col_after
            .checked_add(1)
            .is_some_and(|next| next < num_cols)
        {
            return Err(F10Error::PptxEmitFailed {
                reason: format!(
                    "table vertical rule col_after {} out of range for {num_cols} columns on node {node_id}",
                    rule.col_after
                ),
            });
        }
    }
    Ok(())
}

fn validate_row_column_coverage(
    node_id: NodeId,
    num_cols: usize,
    bound_table: &BoundTable,
    laid_out_table: &LaidOutTable,
) -> Result<(), F10Error> {
    for (row_idx, (bound_row, laid_out_row)) in bound_table
        .rows
        .iter()
        .zip(&laid_out_table.rows)
        .enumerate()
    {
        let mut expected_col: usize = 0;
        for (cell_idx, (bound_cell, laid_out_cell)) in
            bound_row.cells.iter().zip(&laid_out_row.cells).enumerate()
        {
            if bound_cell.col_start != laid_out_cell.col_start
                || bound_cell.col_span != laid_out_cell.col_span
            {
                return Err(F10Error::PptxEmitFailed {
                    reason: format!(
                        "table cell span parity mismatch for node {node_id} row {row_idx} cell {cell_idx}: bound ({}, {}) vs layout ({}, {})",
                        bound_cell.col_start,
                        bound_cell.col_span,
                        laid_out_cell.col_start,
                        laid_out_cell.col_span,
                    ),
                });
            }
            let span = usize::try_from(bound_cell.col_span.get()).map_err(|_| {
                F10Error::PptxEmitFailed {
                    reason: format!(
                        "table cell col_span {} overflows usize for node {node_id} row {row_idx} cell {cell_idx}",
                        bound_cell.col_span
                    ),
                }
            })?;
            if bound_cell.col_start != expected_col {
                return Err(F10Error::PptxEmitFailed {
                    reason: format!(
                        "non-contiguous table column coverage for node {node_id} row {row_idx} cell {cell_idx}: expected col_start {expected_col}, got {}",
                        bound_cell.col_start
                    ),
                });
            }
            let col_end = expected_col
                .checked_add(span)
                .filter(|&end| end <= num_cols)
                .ok_or_else(|| F10Error::PptxEmitFailed {
                    reason: format!(
                        "table cell span exceeds column count for node {node_id} row {row_idx} cell {cell_idx}: col_start={expected_col}, col_span={span}, columns={num_cols}"
                    ),
                })?;
            expected_col = col_end;
        }
        if expected_col != num_cols {
            return Err(F10Error::PptxEmitFailed {
                reason: format!(
                    "incomplete table column coverage for node {node_id} row {row_idx}: covered {expected_col} of {num_cols} columns"
                ),
            });
        }
    }
    Ok(())
}

/// Reconciles `f10` inter-column `colRule` bands to monotonic cumulative-EMU `<a:gridCol w>` pitches
/// whose sum equals `total_w` to the exact EMU.
fn compute_column_pitches_emu(
    col_starts: &[Pt],
    col_ends: &[Pt],
    total_w: Emu,
) -> Result<Vec<i64>, F10Error> {
    let total_w_emu = total_w.get();
    let mut pitches = Vec::with_capacity(col_starts.len());
    let mut prev = 0_i64;
    for (&prev_end, &next_start) in col_ends.iter().zip(col_starts.iter().skip(1)) {
        let mid_pt = 0.5 * (f64::from(prev_end.get()) + f64::from(next_start.get()));
        let quantized = Emu::from_non_negative_pt_f64("table column edge", mid_pt)?.get();
        let edge = quantized.clamp(prev, total_w_emu);
        pitches.push(edge - prev);
        prev = edge;
    }
    pitches.push(total_w_emu - prev);
    Ok(pitches)
}

/// Reconciles `f10` inter-row border bands to monotonic cumulative-EMU `<a:tr h>` pitches
/// whose sum equals `total_h` to the exact EMU.
fn compute_row_pitches_emu(rows: &[LaidOutTableRow], total_h: Emu) -> Result<Vec<i64>, F10Error> {
    let total_h_emu = total_h.get();
    let mut pitches = Vec::with_capacity(rows.len());
    let mut prev = 0_i64;
    for pair in rows.windows(2) {
        if let [prev_row, curr_row] = pair {
            let prev_bottom = f64::from(prev_row.y.get()) + f64::from(prev_row.height.get());
            let curr_top = f64::from(curr_row.y.get());
            let mid_pt = 0.5 * (prev_bottom + curr_top);
            let quantized = Emu::from_non_negative_pt_f64("table row edge", mid_pt)?.get();
            let edge = quantized.clamp(prev, total_h_emu);
            pitches.push(edge - prev);
            prev = edge;
        }
    }
    pitches.push(total_h_emu - prev);
    Ok(pitches)
}

/// Resolves the interior vertical border at column boundary `boundary | boundary + 1` for `row`.
///
/// Uses row midpoint matching for positive-height rows so `f32` `row.y + row.height > vrule.y_end`
/// 1-ULP drift never drops valid vertical rules; zero-height rows match strictly inside `(y_start, y_end)`.
fn resolve_vertical_border(
    vertical_rules: &[LaidOutVerticalRule],
    boundary: usize,
    row: &LaidOutTableRow,
) -> Option<BoundTableBorder> {
    let probe_y = if row.height.is_positive() {
        f64::from(row.y.get()) + 0.5 * f64::from(row.height.get())
    } else {
        f64::from(row.y.get())
    };
    vertical_rules.iter().find_map(|vrule| {
        if vrule.col_after != boundary {
            return None;
        }
        let y_start = f64::from(vrule.y_start.get());
        let y_end = f64::from(vrule.y_end.get());
        (y_start < probe_y && probe_y < y_end).then_some(vrule.border)
    })
}

fn emit_cell_and_merges(
    w: &mut XmlWriter,
    bound_cell: &BoundTableCell,
    laid_out_cell: &LaidOutTableCell,
    row_ctx: CellRowContext<'_>,
    ctx: &mut RichTextContext<'_, '_>,
) -> Result<(), F10Error> {
    let span_u32 = bound_cell.col_span.get();
    let span = usize::try_from(span_u32).map_err(|_| F10Error::PptxEmitFailed {
        reason: format!("table cell col_span {span_u32} overflows usize"),
    })?;
    let col_end = bound_cell.col_start + span;
    let ln_r = if col_end < row_ctx.num_cols {
        resolve_vertical_border(row_ctx.vertical_rules, col_end - 1, row_ctx.laid_out_row)
    } else {
        None
    };

    let anchor_mar_l = Emu::from_coord32_non_negative_pt_f64(
        "marL",
        f64::from(bound_cell.padding.left.get()) + f64::from(bound_cell.indent.get()),
    )?
    .to_string();
    let mar_r =
        Emu::from_coord32_non_negative_pt_f64("marR", f64::from(bound_cell.padding.right.get()))?
            .to_string();
    let mar_t =
        Emu::from_coord32_non_negative_pt_f64("marT", f64::from(bound_cell.padding.top.get()))?
            .to_string();
    let mar_b =
        Emu::from_coord32_non_negative_pt_f64("marB", f64::from(bound_cell.padding.bottom.get()))?
            .to_string();
    let anchor_attr = cell_anchor_attr(bound_cell.valign);

    let span_str = span_u32.to_string();
    let anchor_attrs: &[(&str, &str)] = if span_u32 > 1 {
        &[("gridSpan", span_str.as_str())]
    } else {
        &[]
    };

    w.elem("a:tc", anchor_attrs, |w| {
        w.elem("a:txBody", &[], |w| {
            w.empty("a:bodyPr", &[])?;
            w.empty("a:lstStyle", &[])?;
            let spec = RichTextSpec {
                runs: &bound_cell.runs,
                links: &bound_cell.links,
                base_style: bound_cell.base_style,
                leading: bound_cell.leading,
                align: bound_cell.align,
                paragraph: &laid_out_cell.paragraph,
            };
            write_text_paragraphs(w, ctx, &spec)
        })?;
        w.elem(
            "a:tcPr",
            &[
                ("marL", anchor_mar_l.as_str()),
                ("marR", mar_r.as_str()),
                ("marT", mar_t.as_str()),
                ("marB", mar_b.as_str()),
                ("anchor", anchor_attr),
            ],
            |w| {
                write_no_fill_ln(w, "a:lnL")?;
                write_optional_border_ln(w, "a:lnR", ln_r, ctx.inherited_opacity)?;
                write_optional_border_ln(w, "a:lnT", row_ctx.ln_t, ctx.inherited_opacity)?;
                write_optional_border_ln(w, "a:lnB", row_ctx.ln_b, ctx.inherited_opacity)?;
                match &bound_cell.fill {
                    Some(fill) => write_fill(
                        w,
                        fill,
                        laid_out_cell.rect.width().get(),
                        laid_out_cell.rect.height().get(),
                        ctx.inherited_opacity,
                    ),
                    None => w.empty("a:noFill", &[]),
                }
            },
        )
    })?;

    if span > 1 {
        let merge_mar_l = Emu::from_coord32_non_negative_pt_f64(
            "marL",
            f64::from(bound_cell.padding.left.get()),
        )?
        .to_string();
        let empty_para = ShapedParagraph::empty();
        let merge_spec = RichTextSpec {
            runs: &[],
            links: &[],
            base_style: bound_cell.base_style,
            leading: bound_cell.leading,
            align: bound_cell.align,
            paragraph: &empty_para,
        };
        for _ in 1..span {
            w.elem("a:tc", &[("hMerge", "1")], |w| {
                w.elem("a:txBody", &[], |w| {
                    w.empty("a:bodyPr", &[])?;
                    w.empty("a:lstStyle", &[])?;
                    write_text_paragraphs(w, ctx, &merge_spec)
                })?;
                w.elem(
                    "a:tcPr",
                    &[
                        ("marL", merge_mar_l.as_str()),
                        ("marR", mar_r.as_str()),
                        ("marT", mar_t.as_str()),
                        ("marB", mar_b.as_str()),
                        ("anchor", anchor_attr),
                    ],
                    |w| {
                        write_no_fill_ln(w, "a:lnL")?;
                        write_no_fill_ln(w, "a:lnR")?;
                        write_optional_border_ln(w, "a:lnT", row_ctx.ln_t, ctx.inherited_opacity)?;
                        write_optional_border_ln(w, "a:lnB", row_ctx.ln_b, ctx.inherited_opacity)?;
                        w.empty("a:noFill", &[])
                    },
                )
            })?;
        }
    }

    Ok(())
}

fn write_optional_border_ln(
    w: &mut XmlWriter,
    tag: &'static str,
    border: Option<BoundTableBorder>,
    inherited_opacity: f64,
) -> Result<(), F10Error> {
    match border {
        Some(b) => write_table_border_ln(w, tag, b, inherited_opacity),
        None => write_no_fill_ln(w, tag),
    }
}

const fn cell_anchor_attr(valign: TextAlign) -> &'static str {
    match valign {
        TextAlign::Start => "t",
        TextAlign::Center => "ctr",
        TextAlign::End => "b",
    }
}

#[cfg(test)]
mod tests {
    use std::num::NonZeroU32;

    use f10_fonts::DEFAULT_LATIN_FONTS;
    use serde_json::json;

    use crate::compiler::bind::table::{
        BoundTable, BoundTableBorder, BoundTableBorders, BoundTableCell, BoundTableRow,
        BoundTableRowKind,
    };
    use crate::compiler::bind::{BoundDocument, BoundRunStyle, FontStackId, bind_document};
    use crate::compiler::emit::PptxOptions;
    use crate::compiler::emit::pptx::context::{SlideContext, ValidatedFontMap};
    use crate::compiler::emit::pptx::table::{
        compute_column_pitches_emu, compute_row_pitches_emu, emit_table, resolve_vertical_border,
    };
    use crate::compiler::emit::pptx::text::RichTextContext;
    use crate::compiler::emit::pptx::units::Emu;
    use crate::compiler::emit::pptx::xml::XmlWriter;
    use crate::compiler::ingest::table::ValidatedTableColumnWidth;
    use crate::compiler::ingest::{ValidatedEdges, ingest_json};
    use crate::compiler::layout::table::{
        LaidOutHorizontalRule, LaidOutTable, LaidOutTableCell, LaidOutTableRow, LaidOutVerticalRule,
    };
    use crate::error::ErrorCode;
    use crate::fonts::FontSet;
    use crate::geometry::{Point, Pt, Rect, Size};
    use crate::id::NodeId;
    use crate::images::ImageAssets;
    use crate::spec::{Rgba, TableStyleId, TextAlign};
    use crate::text::ShapedParagraph;

    const INK: Rgba = Rgba {
        r: 17,
        g: 24,
        b: 39,
        a: 255,
    };
    const RULE_COLOR: Rgba = Rgba {
        r: 203,
        g: 213,
        b: 225,
        a: 255,
    };
    const ACCENT: Rgba = Rgba {
        r: 37,
        g: 99,
        b: 235,
        a: 255,
    };

    fn pt(v: f32) -> Pt {
        Pt::new("test", v).unwrap()
    }

    fn nz(v: u32) -> NonZeroU32 {
        NonZeroU32::new(v).unwrap()
    }

    fn sample_doc_and_fonts() -> (BoundDocument, FontSet, ValidatedFontMap) {
        let mut fonts = FontSet::new();
        for bundled in DEFAULT_LATIN_FONTS {
            fonts.register(bundled.bytes).unwrap();
        }
        let spec = json!({
            "defaultPageSize": { "width": 960.0, "height": 540.0 },
            "themes": {
                "light": {
                    "colors": { "ink": "#111827" },
                    "fonts": { "sans": ["Instrument Sans"] },
                    "textStyles": {
                        "body": { "fontRole": "sans", "size": 10.0, "weight": 400, "leading": 14.0, "color": "ink" }
                    },
                    "tableStyles": {}
                }
            },
            "defaultTheme": "light",
            "pages": [{ "type": "page" }]
        });
        let validated = ingest_json(&serde_json::to_string(&spec).unwrap()).unwrap();
        let bound = bind_document(&validated, &fonts, &ImageAssets::new()).unwrap();
        let font_map = ValidatedFontMap::parse(&PptxOptions::default()).unwrap();
        (bound, fonts, font_map)
    }

    fn base_run_style() -> BoundRunStyle {
        BoundRunStyle {
            font_stack: FontStackId::new(0),
            size: pt(10.0),
            weight: 400,
            italic: false,
            letter_spacing: Pt::ZERO,
            tnum: true,
            underline: false,
            superscript: false,
            color: INK,
        }
    }

    fn dummy_bound_cell(col_start: usize, col_span: u32) -> BoundTableCell {
        BoundTableCell {
            col_start,
            col_span: nz(col_span),
            align: TextAlign::Start,
            valign: TextAlign::Start,
            indent: Pt::ZERO,
            padding: ValidatedEdges {
                top: pt(2.0),
                right: pt(4.0),
                bottom: pt(2.0),
                left: pt(4.0),
            },
            fill: None,
            base_style: base_run_style(),
            leading: pt(12.0),
            runs: Vec::new(),
            links: Vec::new(),
        }
    }

    fn dummy_laid_out_cell(
        row_index: usize,
        col_start: usize,
        col_span: u32,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
    ) -> LaidOutTableCell {
        LaidOutTableCell {
            row_index,
            col_start,
            col_span: nz(col_span),
            rect: Rect::new(pt(x), pt(y), pt(w), pt(h)).unwrap(),
            text_origin: Point { x: pt(x), y: pt(y) },
            paragraph: ShapedParagraph::empty(),
        }
    }

    fn emit_to_xml(
        bound: &BoundTable,
        laid_out: &LaidOutTable,
        node_rect: Rect,
        content_size: Size,
    ) -> Result<(String, u32), crate::error::F10Error> {
        let (doc, fonts, font_map) = sample_doc_and_fonts();
        let mut slide_ctx = SlideContext::new();
        let mut ctx = RichTextContext {
            doc: &doc,
            fonts: &fonts,
            font_map: &font_map,
            slide_ctx: &mut slide_ctx,
            inherited_opacity: 1.0,
        };
        let mut w = XmlWriter::new();
        w.open("root", &[])?;
        emit_table(
            &mut w,
            NodeId::new(1),
            bound,
            laid_out,
            node_rect,
            content_size,
            &mut ctx,
        )?;
        w.close("root")?;
        let next_id = ctx.slide_ctx.next_shape_id()?;
        let xml = String::from_utf8(w.finish()?).unwrap();
        Ok((xml, next_id))
    }

    #[test]
    fn empty_table_skips_graphic_frame_and_preserves_shape_id() {
        let empty_laid_out = LaidOutTable {
            col_starts: Vec::new(),
            col_ends: Vec::new(),
            tracks_total_width: Pt::ZERO,
            rows: Vec::new(),
            horizontal_rules: Vec::new(),
            vertical_rules: Vec::new(),
        };
        let rect = Rect::new(Pt::ZERO, Pt::ZERO, pt(200.0), pt(100.0)).unwrap();

        // Zero rows & zero columns.
        let zero_both = BoundTable {
            table_style: TableStyleId::new_unchecked("basic".to_owned()),
            columns: Vec::new(),
            borders: BoundTableBorders::default(),
            rows: Vec::new(),
        };
        let (xml1, next_id1) = emit_to_xml(&zero_both, &empty_laid_out, rect, Size::ZERO).unwrap();
        assert!(!xml1.contains("p:graphicFrame"));
        assert_eq!(next_id1, 2);

        // Non-empty columns, zero rows (matches `solve_table` empty output).
        let zero_rows = BoundTable {
            table_style: TableStyleId::new_unchecked("basic".to_owned()),
            columns: vec![
                ValidatedTableColumnWidth::Pt(pt(80.0)),
                ValidatedTableColumnWidth::Pt(pt(80.0)),
            ],
            borders: BoundTableBorders::default(),
            rows: Vec::new(),
        };
        let (xml2, next_id2) = emit_to_xml(&zero_rows, &empty_laid_out, rect, Size::ZERO).unwrap();
        assert!(!xml2.contains("p:graphicFrame"));
        assert_eq!(next_id2, 2);

        // Empty table with stray non-empty tracks fails fast.
        let mut stray_tracks = empty_laid_out;
        stray_tracks.col_starts.push(Pt::ZERO);
        let err = emit_to_xml(&zero_both, &stray_tracks, rect, Size::ZERO).unwrap_err();
        assert_eq!(err.code(), ErrorCode::PptxEmitFailed);
    }

    #[test]
    fn monotonic_grid_pitches_reconcile_border_bands_to_exact_sum() {
        // 3 columns separated by 1pt and 1.5pt colRule bands:
        // col 0: [0, 100], col 1: [101, 201], col 2: [202.5, 302.5], total = 302.5pt.
        let col_starts = [pt(0.0), pt(101.0), pt(202.5)];
        let col_ends = [pt(100.0), pt(201.0), pt(302.5)];
        let total_w = Emu::from_non_negative_pt("w", pt(302.5)).unwrap();
        let col_pitches = compute_column_pitches_emu(&col_starts, &col_ends, total_w).unwrap();
        // Midpoints: 100.5pt = 1_276_350, 201.75pt = 2_562_225, total = 3_841_750.
        assert_eq!(col_pitches, vec![1_276_350, 1_285_875, 1_279_525]);
        assert_eq!(col_pitches.iter().sum::<i64>(), total_w.get());

        // 2 rows with 1pt topRule, 2pt headerBottom, 3pt bottomRule (total = 46pt).
        let rows = vec![
            LaidOutTableRow {
                kind: BoundTableRowKind::Header,
                y: pt(1.0),
                height: pt(20.0),
                cells: Vec::new(),
            },
            LaidOutTableRow {
                kind: BoundTableRowKind::Data,
                y: pt(23.0),
                height: pt(20.0),
                cells: Vec::new(),
            },
        ];
        let total_h = Emu::from_non_negative_pt("h", pt(46.0)).unwrap();
        let row_pitches = compute_row_pitches_emu(&rows, total_h).unwrap();
        // Midpoint = 0.5 * (21 + 23) = 22pt = 279_400; remaining = 24pt = 304_800.
        assert_eq!(row_pitches, vec![279_400, 304_800]);
        assert_eq!(row_pitches.iter().sum::<i64>(), total_h.get());

        // Monotonic clamp guard: out-of-order / past-total interior edges still yield non-negative exact sum.
        let clamped_w = Emu::from_non_negative_pt("w", pt(100.0)).unwrap();
        let clamped = compute_column_pitches_emu(
            &[pt(0.0), pt(80.0), pt(60.0)],
            &[pt(90.0), pt(120.0), pt(100.0)],
            clamped_w,
        )
        .unwrap();
        assert!(clamped.iter().all(|&p| p >= 0));
        assert_eq!(clamped.iter().sum::<i64>(), clamped_w.get());
    }

    #[test]
    fn midpoint_vertical_rule_matching_survives_f32_ulp_drift_and_handles_zero_height_rows() {
        let v_border = BoundTableBorder::Solid {
            weight: pt(0.5),
            color: RULE_COLOR,
        };
        // Construct exact 1-ULP `f32` drift where `row.y + row.height > vrule.y_end`.
        // `0.7_f32 + (16.0_f64 - 0.7_f32 as f64) as f32 = 16.000000178813934 > 16.0`.
        let row_y = pt(0.7);
        let vrule_y_end = pt(16.0);
        let row_h = Pt::non_negative(
            "row_h",
            (f64::from(vrule_y_end.get()) - f64::from(row_y.get())) as f32,
        )
        .unwrap();
        assert!(
            f64::from(row_y.get()) + f64::from(row_h.get()) > f64::from(vrule_y_end.get()),
            "test fixture must exhibit f32 1-ULP overshoot"
        );

        let vrule = LaidOutVerticalRule {
            col_after: 0,
            x: pt(100.0),
            y_start: row_y,
            y_end: vrule_y_end,
            border: v_border,
        };
        let row = LaidOutTableRow {
            kind: BoundTableRowKind::Data,
            y: row_y,
            height: row_h,
            cells: Vec::new(),
        };
        assert_eq!(resolve_vertical_border(&[vrule], 0, &row), Some(v_border));
        assert_eq!(resolve_vertical_border(&[vrule], 1, &row), None);

        // Zero-height row strictly inside (y_start, y_end) matches; endpoints do not.
        let interior_zero = LaidOutTableRow {
            kind: BoundTableRowKind::Data,
            y: pt(10.0),
            height: Pt::ZERO,
            cells: Vec::new(),
        };
        assert_eq!(
            resolve_vertical_border(&[vrule], 0, &interior_zero),
            Some(v_border)
        );
        for boundary_y in [row_y, vrule_y_end] {
            let edge_zero = LaidOutTableRow {
                kind: BoundTableRowKind::Data,
                y: boundary_y,
                height: Pt::ZERO,
                cells: Vec::new(),
            };
            assert_eq!(resolve_vertical_border(&[vrule], 0, &edge_zero), None);
        }

        // Positive-height row completely outside vrule does not match.
        let below_row = LaidOutTableRow {
            kind: BoundTableRowKind::Data,
            y: pt(20.5),
            height: pt(14.0),
            cells: Vec::new(),
        };
        assert_eq!(resolve_vertical_border(&[vrule], 0, &below_row), None);
    }

    #[test]
    fn border_matrix_emits_adjacent_horizontal_and_single_owner_vertical_across_spans() {
        let top_border = BoundTableBorder::Solid {
            weight: pt(1.5),
            color: INK,
        };
        let mid_border = BoundTableBorder::Dashed {
            weight: pt(0.5),
            color: ACCENT,
        };
        let bot_border = BoundTableBorder::Double {
            weight: pt(0.5),
            gap: pt(1.0),
            color: INK,
        };
        let col_border = BoundTableBorder::Solid {
            weight: pt(0.75),
            color: RULE_COLOR,
        };

        // 2 rows x 4 cols:
        // Row 0: [gridSpan=2 (0..2), gridSpan=2 (2..4)]
        // Row 1: [0, 1, 2, 3]
        let bound = BoundTable {
            table_style: TableStyleId::new_unchecked("fin".to_owned()),
            columns: vec![ValidatedTableColumnWidth::Pt(pt(50.0)); 4],
            borders: BoundTableBorders {
                top_rule: Some(top_border),
                header_bottom: Some(mid_border),
                bottom_rule: Some(bot_border),
                col_rule: Some(col_border),
                ..BoundTableBorders::default()
            },
            rows: vec![
                BoundTableRow {
                    kind: BoundTableRowKind::Header,
                    cells: vec![dummy_bound_cell(0, 2), dummy_bound_cell(2, 2)],
                },
                BoundTableRow {
                    kind: BoundTableRowKind::Data,
                    cells: vec![
                        dummy_bound_cell(0, 1),
                        dummy_bound_cell(1, 1),
                        dummy_bound_cell(2, 1),
                        dummy_bound_cell(3, 1),
                    ],
                },
            ],
        };

        let laid_out = LaidOutTable {
            col_starts: vec![pt(0.0), pt(50.75), pt(101.5), pt(152.25)],
            col_ends: vec![pt(50.0), pt(100.75), pt(151.5), pt(202.25)],
            tracks_total_width: pt(202.25),
            rows: vec![
                LaidOutTableRow {
                    kind: BoundTableRowKind::Header,
                    y: pt(1.5),
                    height: pt(16.0),
                    cells: vec![
                        dummy_laid_out_cell(0, 0, 2, 0.0, 1.5, 100.75, 16.0),
                        dummy_laid_out_cell(0, 2, 2, 101.5, 1.5, 100.75, 16.0),
                    ],
                },
                LaidOutTableRow {
                    kind: BoundTableRowKind::Data,
                    y: pt(18.0),
                    height: pt(16.0),
                    cells: vec![
                        dummy_laid_out_cell(1, 0, 1, 0.0, 18.0, 50.0, 16.0),
                        dummy_laid_out_cell(1, 1, 1, 50.75, 18.0, 50.0, 16.0),
                        dummy_laid_out_cell(1, 2, 1, 101.5, 18.0, 50.0, 16.0),
                        dummy_laid_out_cell(1, 3, 1, 152.25, 18.0, 50.0, 16.0),
                    ],
                },
            ],
            horizontal_rules: vec![
                LaidOutHorizontalRule {
                    boundary_index: 0,
                    y: Pt::ZERO,
                    width: pt(202.25),
                    border: top_border,
                },
                LaidOutHorizontalRule {
                    boundary_index: 1,
                    y: pt(17.5),
                    width: pt(202.25),
                    border: mid_border,
                },
                LaidOutHorizontalRule {
                    boundary_index: 2,
                    y: pt(34.0),
                    width: pt(202.25),
                    border: bot_border,
                },
            ],
            vertical_rules: vec![
                LaidOutVerticalRule {
                    col_after: 0,
                    x: pt(50.0),
                    y_start: pt(18.0),
                    y_end: pt(34.0),
                    border: col_border,
                },
                LaidOutVerticalRule {
                    col_after: 1,
                    x: pt(100.75),
                    y_start: pt(1.5),
                    y_end: pt(34.0),
                    border: col_border,
                },
                LaidOutVerticalRule {
                    col_after: 2,
                    x: pt(151.5),
                    y_start: pt(18.0),
                    y_end: pt(34.0),
                    border: col_border,
                },
            ],
        };

        let rect = Rect::new(pt(10.0), pt(20.0), pt(300.0), pt(200.0)).unwrap();
        let content_size = Size::new(pt(202.25), pt(36.0)).unwrap();
        let (xml, next_id) = emit_to_xml(&bound, &laid_out, rect, content_size).unwrap();
        assert_eq!(next_id, 3);

        // Extract `<a:tcPr ...>...</a:tcPr>` slices in cell order (4 cells in row 0, 4 cells in row 1).
        let tc_prs: Vec<&str> = xml
            .split("<a:tcPr")
            .skip(1)
            .map(|part| part.split("</a:tcPr>").next().unwrap())
            .collect();
        assert_eq!(tc_prs.len(), 8);

        let no_l = "<a:lnL><a:noFill/></a:lnL>";
        let no_r = "<a:lnR><a:noFill/></a:lnR>";
        let has_r = r#"<a:lnR w="9525" cap="flat">"#;
        let has_top = r#"<a:lnT w="19050" cap="flat">"#;
        let has_mid_t = r#"<a:lnT w="6350" cap="flat">"#;
        let has_mid_b = r#"<a:lnB w="6350" cap="flat">"#;
        let has_bot_b = r#"<a:lnB w="25400" cap="flat" cmpd="dbl">"#;

        // Row 0: col 0 anchor owns boundary 1 via lnR; col 1 hMerge has noFill lnL/lnR;
        // col 2 anchor ends at outer edge so noFill lnR; col 3 hMerge has noFill lnL/lnR.
        // All 4 cells in row 0 emit topRule (lnT) and headerBottom (lnB).
        for tc_pr in &tc_prs[0..4] {
            assert!(tc_pr.contains(no_l));
            assert!(tc_pr.contains(has_top));
            assert!(tc_pr.contains(has_mid_b));
        }
        assert!(tc_prs[0].contains(has_r));
        assert!(tc_prs[1].contains(no_r));
        assert!(tc_prs[2].contains(no_r));
        assert!(tc_prs[3].contains(no_r));

        // Row 1: all 4 cells emit headerBottom on lnT (matching row 0's lnB so borders under
        // row 0's hMerge="1" cells never vanish in PowerPoint) and bottomRule (Double) on lnB;
        // cols 0,1,2 own colRule via lnR; col 3 outer right is noFill.
        for tc_pr in &tc_prs[4..8] {
            assert!(tc_pr.contains(no_l));
            assert!(tc_pr.contains(has_mid_t));
            assert!(tc_pr.contains(has_bot_b));
        }
        assert!(tc_prs[4].contains(has_r));
        assert!(tc_prs[5].contains(has_r));
        assert!(tc_prs[6].contains(has_r));
        assert!(tc_prs[7].contains(no_r));
    }

    #[test]
    fn malformed_table_ir_fails_fast_on_every_structural_parity_guard() {
        let rect = Rect::new(Pt::ZERO, Pt::ZERO, pt(100.0), pt(40.0)).unwrap();
        let content_size = Size::new(pt(100.0), pt(20.0)).unwrap();

        let valid_bound = || BoundTable {
            table_style: TableStyleId::new_unchecked("basic".to_owned()),
            columns: vec![
                ValidatedTableColumnWidth::Pt(pt(50.0)),
                ValidatedTableColumnWidth::Pt(pt(50.0)),
            ],
            borders: BoundTableBorders::default(),
            rows: vec![BoundTableRow {
                kind: BoundTableRowKind::Data,
                cells: vec![dummy_bound_cell(0, 1), dummy_bound_cell(1, 1)],
            }],
        };

        let valid_laid_out = || LaidOutTable {
            col_starts: vec![pt(0.0), pt(50.0)],
            col_ends: vec![pt(50.0), pt(100.0)],
            tracks_total_width: pt(100.0),
            rows: vec![LaidOutTableRow {
                kind: BoundTableRowKind::Data,
                y: Pt::ZERO,
                height: pt(20.0),
                cells: vec![
                    dummy_laid_out_cell(0, 0, 1, 0.0, 0.0, 50.0, 20.0),
                    dummy_laid_out_cell(0, 1, 1, 50.0, 0.0, 50.0, 20.0),
                ],
            }],
            horizontal_rules: Vec::new(),
            vertical_rules: Vec::new(),
        };

        // Baseline valid fixture succeeds.
        assert!(emit_to_xml(&valid_bound(), &valid_laid_out(), rect, content_size).is_ok());

        // 1. Empty bound.rows vs non-empty laid_out.rows (and reverse).
        let mut empty_bound_rows = valid_bound();
        empty_bound_rows.rows.clear();
        assert_eq!(
            emit_to_xml(&empty_bound_rows, &valid_laid_out(), rect, content_size)
                .unwrap_err()
                .code(),
            ErrorCode::PptxEmitFailed
        );
        let mut empty_laid_out_rows = valid_laid_out();
        empty_laid_out_rows.rows.clear();
        assert_eq!(
            emit_to_xml(&valid_bound(), &empty_laid_out_rows, rect, content_size)
                .unwrap_err()
                .code(),
            ErrorCode::PptxEmitFailed
        );

        // 2. Empty columns with non-empty rows.
        let mut zero_cols = valid_bound();
        zero_cols.columns.clear();
        assert_eq!(
            emit_to_xml(&zero_cols, &valid_laid_out(), rect, content_size)
                .unwrap_err()
                .code(),
            ErrorCode::PptxEmitFailed
        );

        // 3. Per-row cell count mismatch.
        let mut cell_count_mismatch = valid_laid_out();
        cell_count_mismatch.rows[0].cells.pop();
        assert_eq!(
            emit_to_xml(&valid_bound(), &cell_count_mismatch, rect, content_size)
                .unwrap_err()
                .code(),
            ErrorCode::PptxEmitFailed
        );

        // 4. Mismatched col_starts / col_ends count.
        let mut bad_starts = valid_laid_out();
        bad_starts.col_starts.pop();
        assert_eq!(
            emit_to_xml(&valid_bound(), &bad_starts, rect, content_size)
                .unwrap_err()
                .code(),
            ErrorCode::PptxEmitFailed
        );
        let mut bad_ends = valid_laid_out();
        bad_ends.col_ends.push(pt(150.0));
        assert_eq!(
            emit_to_xml(&valid_bound(), &bad_ends, rect, content_size)
                .unwrap_err()
                .code(),
            ErrorCode::PptxEmitFailed
        );

        // 5. Out-of-range horizontal boundary_index (> R).
        let h_border = BoundTableBorder::Solid {
            weight: pt(1.0),
            color: INK,
        };
        let mut oob_hrule = valid_laid_out();
        oob_hrule.horizontal_rules.push(LaidOutHorizontalRule {
            boundary_index: 2, // R = 1, valid range is 0..=1
            y: pt(20.0),
            width: pt(100.0),
            border: h_border,
        });
        assert_eq!(
            emit_to_xml(&valid_bound(), &oob_hrule, rect, content_size)
                .unwrap_err()
                .code(),
            ErrorCode::PptxEmitFailed
        );

        // 6. Duplicate horizontal boundary_index.
        let mut dup_hrule = valid_laid_out();
        dup_hrule.horizontal_rules.push(LaidOutHorizontalRule {
            boundary_index: 0,
            y: Pt::ZERO,
            width: pt(100.0),
            border: h_border,
        });
        dup_hrule.horizontal_rules.push(LaidOutHorizontalRule {
            boundary_index: 0,
            y: Pt::ZERO,
            width: pt(100.0),
            border: h_border,
        });
        assert_eq!(
            emit_to_xml(&valid_bound(), &dup_hrule, rect, content_size)
                .unwrap_err()
                .code(),
            ErrorCode::PptxEmitFailed
        );

        // 7. Out-of-range vertical col_after (col_after + 1 >= C).
        for bad_col_after in [1_usize, 2, usize::MAX] {
            let mut oob_vrule = valid_laid_out();
            oob_vrule.vertical_rules.push(LaidOutVerticalRule {
                col_after: bad_col_after,
                x: pt(100.0),
                y_start: Pt::ZERO,
                y_end: pt(20.0),
                border: h_border,
            });
            assert_eq!(
                emit_to_xml(&valid_bound(), &oob_vrule, rect, content_size)
                    .unwrap_err()
                    .code(),
                ErrorCode::PptxEmitFailed
            );
        }

        // 8. Bound vs laid-out cell col_start / col_span parity mismatch.
        let mut mismatch_start = valid_laid_out();
        mismatch_start.rows[0].cells[1].col_start = 0;
        assert_eq!(
            emit_to_xml(&valid_bound(), &mismatch_start, rect, content_size)
                .unwrap_err()
                .code(),
            ErrorCode::PptxEmitFailed
        );
        let mut mismatch_span = valid_laid_out();
        mismatch_span.rows[0].cells[0].col_span = nz(2);
        assert_eq!(
            emit_to_xml(&valid_bound(), &mismatch_span, rect, content_size)
                .unwrap_err()
                .code(),
            ErrorCode::PptxEmitFailed
        );

        // 9. Coverage gap: cell 0 starts at col 1 instead of 0.
        let mut gap_bound = valid_bound();
        let mut gap_laid_out = valid_laid_out();
        gap_bound.rows[0].cells = vec![dummy_bound_cell(1, 1)];
        gap_laid_out.rows[0].cells = vec![dummy_laid_out_cell(0, 1, 1, 50.0, 0.0, 50.0, 20.0)];
        assert_eq!(
            emit_to_xml(&gap_bound, &gap_laid_out, rect, content_size)
                .unwrap_err()
                .code(),
            ErrorCode::PptxEmitFailed
        );

        // 10. Coverage overlap: cell 0 spans 0..2, cell 1 starts at 1.
        let mut overlap_bound = valid_bound();
        let mut overlap_laid_out = valid_laid_out();
        overlap_bound.rows[0].cells[0].col_span = nz(2);
        overlap_laid_out.rows[0].cells[0].col_span = nz(2);
        assert_eq!(
            emit_to_xml(&overlap_bound, &overlap_laid_out, rect, content_size)
                .unwrap_err()
                .code(),
            ErrorCode::PptxEmitFailed
        );

        // 11. Incomplete row coverage: only covers 1 of 2 columns.
        let mut short_bound = valid_bound();
        let mut short_laid_out = valid_laid_out();
        short_bound.rows[0].cells.pop();
        short_laid_out.rows[0].cells.pop();
        assert_eq!(
            emit_to_xml(&short_bound, &short_laid_out, rect, content_size)
                .unwrap_err()
                .code(),
            ErrorCode::PptxEmitFailed
        );

        // 12. Span overflow past num_cols: col 0 span 3 on 2-col table.
        let mut over_bound = valid_bound();
        let mut over_laid_out = valid_laid_out();
        over_bound.rows[0].cells = vec![dummy_bound_cell(0, 3)];
        over_laid_out.rows[0].cells = vec![dummy_laid_out_cell(0, 0, 3, 0.0, 0.0, 100.0, 20.0)];
        assert_eq!(
            emit_to_xml(&over_bound, &over_laid_out, rect, content_size)
                .unwrap_err()
                .code(),
            ErrorCode::PptxEmitFailed
        );
    }
}
