//! Pass 3 table horizontal border collapse and closed-form `Pt -> Auto -> Fr` layout solver.

use std::num::NonZeroU32;

use crate::compiler::bind::table::{
    BoundTable, BoundTableBorder, BoundTableBorders, BoundTableRow, BoundTableRowKind,
};
use crate::compiler::ingest::table::ValidatedTableColumnWidth;
use crate::compiler::layout::solver::{
    Axis, UnboundedAxis, UnboundedNodeKind, displayed_overflow_excess, format_overflow_message,
    format_unbounded_message, pt_sub_non_neg, size_non_neg, to_shaping_runs, to_shaping_style,
};
use crate::compiler::layout::{AxisConstraint, BoxConstraints};
use crate::diagnostic::{Diagnostic, DiagnosticCode, Severity, sort_diagnostics};
use crate::geometry::{Point, Pt, Rect, Size};
use crate::id::NodeId;
use crate::spec::TextAlign;
use crate::text::{
    MissingGlyph, ParagraphSpec, ShapedParagraph, TextShaper, TextWidthConstraint,
    format_missing_glyphs_message,
};

/// Relative `f64` round-off floor preventing false `+0.0pt` overflow diagnostics from
/// IEEE-754 `f64` division noise while remaining orders of magnitude below `f32`/`Pt` precision.
const F64_ROUNDING_REL_EPS: f64 = 1e-12;

/// Node provenance metadata supplied by the parent solver (or standalone tests) for Pass 3 diagnostics.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct TableNodeMeta<'a> {
    pub page: Option<NonZeroU32>,
    pub page_id: Option<&'a str>,
    pub node_id: NodeId,
    pub ast_path: &'a str,
    pub label: Option<&'a str>,
    pub ancestor_label: Option<&'a str>,
}

/// Laid-out cell geometry and shaped paragraph in table-local top-left `pt` coordinates.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct LaidOutTableCell {
    pub row_index: usize,
    pub col_start: usize,
    pub col_span: NonZeroU32,
    pub rect: Rect,
    pub text_origin: Point,
    pub paragraph: ShapedParagraph,
}

/// Laid-out table row geometry in table-local top-left `pt` coordinates.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct LaidOutTableRow {
    pub kind: BoundTableRowKind,
    pub y: Pt,
    pub height: Pt,
    pub cells: Vec<LaidOutTableCell>,
}

/// Collapsed horizontal border segment positioned at the top edge `y` of its border band.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct LaidOutHorizontalRule {
    pub boundary_index: usize,
    pub y: Pt,
    pub width: Pt,
    pub border: BoundTableBorder,
}

/// Contiguous interior vertical border segment positioned at the left edge `x` of its border band.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct LaidOutVerticalRule {
    pub col_after: usize,
    pub x: Pt,
    pub y_start: Pt,
    pub y_end: Pt,
    pub border: BoundTableBorder,
}

/// Complete resolved Pass 3 table geometry ready for audit and Pass 4 PDF emission.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct LaidOutTable {
    pub col_starts: Vec<Pt>,
    pub col_ends: Vec<Pt>,
    pub tracks_total_width: Pt,
    pub rows: Vec<LaidOutTableRow>,
    pub horizontal_rules: Vec<LaidOutHorizontalRule>,
    pub vertical_rules: Vec<LaidOutVerticalRule>,
}

/// Result of solving a single `BoundTable` under `BoxConstraints`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct TableSolveOutput {
    pub size: Size,
    pub content_size: Size,
    pub table: LaidOutTable,
    pub diagnostics: Vec<Diagnostic>,
}

/// Collapses all `R + 1` horizontal row boundaries (`0..=rows.len()`) into at most one border each.
///
/// Strict tier precedence: `outerRule (topRule/bottomRule) > total > subtotal > section > headerBottom > rowRule`.
/// Within the same tier at interior boundaries, `above`'s bottom rule wins over `below`'s top rule.
pub(crate) fn resolve_horizontal_borders(
    borders: &BoundTableBorders,
    rows: &[BoundTableRow],
) -> Vec<Option<BoundTableBorder>> {
    let (Some(first), Some(last)) = (rows.first(), rows.last()) else {
        return Vec::new();
    };

    let mut out = Vec::with_capacity(rows.len() + 1);

    // Boundary 0 (top outer): `[top_rule, rows[0].kind_top]`.
    out.push(
        borders
            .top_rule
            .or_else(|| row_kind_top_rule(borders, first.kind)),
    );

    // Interior boundaries `1..rows.len()`.
    for pair in rows.windows(2) {
        if let [above, below] = pair {
            out.push(resolve_interior_boundary(borders, above.kind, below.kind));
        }
    }

    // Boundary R (bottom outer): `[bottom_rule, rows[R - 1].kind_bottom]`.
    out.push(
        borders
            .bottom_rule
            .or_else(|| row_kind_bottom_rule(borders, last.kind)),
    );

    out
}

fn row_kind_top_rule(
    borders: &BoundTableBorders,
    kind: BoundTableRowKind,
) -> Option<BoundTableBorder> {
    match kind {
        BoundTableRowKind::Header | BoundTableRowKind::Data => None,
        BoundTableRowKind::Section => borders.section_top,
        BoundTableRowKind::Subtotal => borders.subtotal_top,
        BoundTableRowKind::Total => borders.total_top,
    }
}

fn row_kind_bottom_rule(
    borders: &BoundTableBorders,
    kind: BoundTableRowKind,
) -> Option<BoundTableBorder> {
    match kind {
        BoundTableRowKind::Header => borders.header_bottom,
        BoundTableRowKind::Data => None,
        BoundTableRowKind::Section => borders.section_bottom,
        BoundTableRowKind::Subtotal => borders.subtotal_bottom,
        BoundTableRowKind::Total => borders.total_bottom,
    }
}

fn resolve_interior_boundary(
    borders: &BoundTableBorders,
    above: BoundTableRowKind,
    below: BoundTableRowKind,
) -> Option<BoundTableBorder> {
    match (above, below) {
        (BoundTableRowKind::Header, BoundTableRowKind::Header) => borders.header_row_rule,
        (
            BoundTableRowKind::Header,
            BoundTableRowKind::Data
            | BoundTableRowKind::Section
            | BoundTableRowKind::Subtotal
            | BoundTableRowKind::Total,
        ) => row_kind_top_rule(borders, below).or(borders.header_bottom),
        (
            BoundTableRowKind::Data
            | BoundTableRowKind::Section
            | BoundTableRowKind::Subtotal
            | BoundTableRowKind::Total,
            BoundTableRowKind::Header,
        ) => row_kind_bottom_rule(borders, above).or(borders.header_row_rule),
        (
            BoundTableRowKind::Data
            | BoundTableRowKind::Section
            | BoundTableRowKind::Subtotal
            | BoundTableRowKind::Total,
            BoundTableRowKind::Data
            | BoundTableRowKind::Section
            | BoundTableRowKind::Subtotal
            | BoundTableRowKind::Total,
        ) => {
            let total_cand = (above == BoundTableRowKind::Total)
                .then_some(borders.total_bottom)
                .flatten()
                .or_else(|| {
                    (below == BoundTableRowKind::Total)
                        .then_some(borders.total_top)
                        .flatten()
                });
            let subtotal_cand = (above == BoundTableRowKind::Subtotal)
                .then_some(borders.subtotal_bottom)
                .flatten()
                .or_else(|| {
                    (below == BoundTableRowKind::Subtotal)
                        .then_some(borders.subtotal_top)
                        .flatten()
                });
            let section_cand = (above == BoundTableRowKind::Section)
                .then_some(borders.section_bottom)
                .flatten()
                .or_else(|| {
                    (below == BoundTableRowKind::Section)
                        .then_some(borders.section_top)
                        .flatten()
                });
            total_cand
                .or(subtotal_cand)
                .or(section_cand)
                .or(borders.row_rule)
        }
    }
}

struct CellIntrinsic {
    col_start: usize,
    col_span: usize,
    chrome_f64: f64,
    min_w_f64: f64,
}

struct MultiSpanCell {
    col_span: usize,
    row_idx: usize,
    col_start: usize,
    min_w_f64: f64,
    max_w_f64: f64,
}

struct TableIntrinsics {
    cells: Vec<Vec<CellIntrinsic>>,
    col_min: Vec<f64>,
    col_max: Vec<f64>,
    multi_span_cells: Vec<MultiSpanCell>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FrWidthMode {
    NoFr,
    BoundedFr,
    UnboundedRecovery,
}

struct ResolvedColumnTracks {
    col_w_f64: Vec<f64>,
    col_starts_f64: Vec<f64>,
    col_starts: Vec<Pt>,
    col_ends: Vec<Pt>,
    tracks_total_w_f64: f64,
    tracks_total_width: Pt,
    fr_mode: FrWidthMode,
    table_excess_f64: f64,
}

struct ShapedTableRows {
    rows: Vec<Vec<(ShapedParagraph, Pt, Pt)>>,
    row_heights_f64: Vec<f64>,
    worst_cell_excess_f64: f64,
    content_w_f64: f64,
    missing_glyphs: Vec<MissingGlyph>,
}

struct VerticalTableLayout {
    rows: Vec<LaidOutTableRow>,
    row_starts: Vec<Pt>,
    row_ends: Vec<Pt>,
    horizontal_rules: Vec<LaidOutHorizontalRule>,
    total_h_f64: f64,
}

/// Solves a `BoundTable` in one closed-form `Pt -> Auto -> Fr` pass plus row-height/border layout.
pub(crate) fn solve_table(
    table: &BoundTable,
    shaper: &TextShaper<'_>,
    font_stacks: &[Vec<&str>],
    constraints: BoxConstraints,
    meta: &TableNodeMeta<'_>,
) -> TableSolveOutput {
    if table.columns.is_empty() || table.rows.is_empty() {
        let outer_w = match constraints.width {
            AxisConstraint::Tight(w) => w,
            AxisConstraint::Loose(_) | AxisConstraint::Unbounded => Pt::ZERO,
        };
        let outer_h = match constraints.height {
            AxisConstraint::Tight(h) => h,
            AxisConstraint::Loose(_) | AxisConstraint::Unbounded => Pt::ZERO,
        };
        return TableSolveOutput {
            size: size_non_neg(outer_w, outer_h),
            content_size: Size::ZERO,
            table: LaidOutTable {
                col_starts: Vec::new(),
                col_ends: Vec::new(),
                tracks_total_width: Pt::ZERO,
                rows: Vec::new(),
                horizontal_rules: Vec::new(),
                vertical_rules: Vec::new(),
            },
            diagnostics: Vec::new(),
        };
    }

    let mut diagnostics = Vec::new();
    let col_rule_w_f64 = table
        .borders
        .col_rule
        .map_or(0.0, BoundTableBorder::thickness_f64);

    let mut intrinsics = measure_cell_intrinsics(table, shaper, font_stacks);
    distribute_colspan_deficits(
        &table.columns,
        col_rule_w_f64,
        &mut intrinsics.multi_span_cells,
        &mut intrinsics.col_min,
        &mut intrinsics.col_max,
    );
    let tracks = resolve_column_tracks(
        &table.columns,
        &intrinsics.col_min,
        &intrinsics.col_max,
        col_rule_w_f64,
        constraints.width,
        meta,
        &mut diagnostics,
    );
    let shaped = shape_table_rows(
        table,
        &intrinsics.cells,
        &tracks,
        col_rule_w_f64,
        shaper,
        font_stacks,
    );
    let vertical = layout_table_rows_and_horizontal_rules(
        table,
        shaped.rows,
        &shaped.row_heights_f64,
        tracks.tracks_total_width,
    );
    let vertical_rules = build_vertical_rules(
        table,
        &tracks.col_ends,
        &vertical.row_starts,
        &vertical.row_ends,
    );

    if let Some(message) = format_missing_glyphs_message(&shaped.missing_glyphs) {
        diagnostics.push(make_diagnostic(meta, DiagnosticCode::MissingGlyph, message));
    }

    let content_w = Pt::non_negative_from_f64_saturated(shaped.content_w_f64);
    let content_h = Pt::non_negative_from_f64_saturated(vertical.total_h_f64);
    let outer_w = match constraints.width {
        AxisConstraint::Tight(avail) => avail,
        AxisConstraint::Loose(avail) => match tracks.fr_mode {
            FrWidthMode::BoundedFr => avail,
            FrWidthMode::NoFr | FrWidthMode::UnboundedRecovery => {
                tracks.tracks_total_width.min(avail)
            }
        },
        AxisConstraint::Unbounded => tracks.tracks_total_width,
    };
    let outer_h = match constraints.height {
        AxisConstraint::Tight(avail_h) => avail_h,
        AxisConstraint::Loose(avail_h) => content_h.min(avail_h),
        AxisConstraint::Unbounded => content_h,
    };

    let horiz_excess_f64 = tracks.table_excess_f64.max(shaped.worst_cell_excess_f64);
    if horiz_excess_f64 > 0.0 {
        let display_excess = if shaped.worst_cell_excess_f64 > tracks.table_excess_f64 {
            shaped.worst_cell_excess_f64
        } else if let Some(max_w) = constraints.width.max_bound() {
            let min_table_w_pt = Pt::non_negative_from_f64_saturated(
                f64::from(max_w.get()) + tracks.table_excess_f64,
            );
            if content_w == min_table_w_pt {
                displayed_overflow_excess(content_w, max_w, tracks.table_excess_f64)
            } else {
                tracks.table_excess_f64
            }
        } else {
            horiz_excess_f64
        };
        diagnostics.push(make_diagnostic(
            meta,
            DiagnosticCode::Overflow,
            format_overflow_message(Axis::Horizontal, display_excess),
        ));
    }

    if let Some(max_h) = constraints.height.max_bound() {
        let max_h_f64 = f64::from(max_h.get());
        if vertical.total_h_f64 > max_h_f64 {
            let display_excess =
                displayed_overflow_excess(content_h, max_h, vertical.total_h_f64 - max_h_f64);
            diagnostics.push(make_diagnostic(
                meta,
                DiagnosticCode::Overflow,
                format_overflow_message(Axis::Vertical, display_excess),
            ));
        }
    }

    sort_diagnostics(&mut diagnostics);

    TableSolveOutput {
        size: size_non_neg(outer_w, outer_h),
        content_size: size_non_neg(content_w, content_h),
        table: LaidOutTable {
            col_starts: tracks.col_starts,
            col_ends: tracks.col_ends,
            tracks_total_width: tracks.tracks_total_width,
            rows: vertical.rows,
            horizontal_rules: vertical.horizontal_rules,
            vertical_rules,
        },
        diagnostics,
    }
}

/// Phase 1: measure intrinsic `cell_min_w` and `cell_max_w` for every cell.
fn measure_cell_intrinsics(
    table: &BoundTable,
    shaper: &TextShaper<'_>,
    font_stacks: &[Vec<&str>],
) -> TableIntrinsics {
    let n_cols = table.columns.len();
    let n_rows = table.rows.len();
    let mut cells: Vec<Vec<CellIntrinsic>> = Vec::with_capacity(n_rows);
    let mut col_min = vec![0.0_f64; n_cols];
    let mut col_max = vec![0.0_f64; n_cols];
    let mut multi_span_cells: Vec<MultiSpanCell> = Vec::new();

    for (row_idx, row) in table.rows.iter().enumerate() {
        let mut row_intrinsics = Vec::with_capacity(row.cells.len());
        for cell in &row.cells {
            let span_usize = usize::try_from(cell.col_span.get()).unwrap_or(1).max(1);
            let chrome_f64 = f64::from(cell.padding.left.get())
                + f64::from(cell.indent.get())
                + f64::from(cell.padding.right.get());

            let (text_min_f64, text_max_f64) = if cell.runs.is_empty() {
                (0.0, 0.0)
            } else {
                let shaping_runs = to_shaping_runs(&cell.runs, font_stacks);
                let spec = ParagraphSpec {
                    base_style: to_shaping_style(&cell.base_style, font_stacks),
                    leading: cell.leading,
                    align: cell.align,
                    runs: &shaping_runs,
                };
                let widths = shaper.measure_content_widths(&spec);
                (f64::from(widths.min.get()), f64::from(widths.max.get()))
            };

            let min_w_f64 = chrome_f64 + text_min_f64;
            let max_w_f64 = chrome_f64 + text_max_f64;

            if span_usize == 1 {
                if let Some(cmin) = col_min.get_mut(cell.col_start) {
                    *cmin = (*cmin).max(min_w_f64);
                }
                if let Some(cmax) = col_max.get_mut(cell.col_start) {
                    *cmax = (*cmax).max(max_w_f64);
                }
            } else {
                multi_span_cells.push(MultiSpanCell {
                    col_span: span_usize,
                    row_idx,
                    col_start: cell.col_start,
                    min_w_f64,
                    max_w_f64,
                });
            }

            row_intrinsics.push(CellIntrinsic {
                col_start: cell.col_start,
                col_span: span_usize,
                chrome_f64,
                min_w_f64,
            });
        }
        cells.push(row_intrinsics);
    }

    TableIntrinsics {
        cells,
        col_min,
        col_max,
        multi_span_cells,
    }
}

/// Phase 2: distribute `colSpan > 1` deficits in deterministic `(col_span, row_idx, col_start)` order.
fn distribute_colspan_deficits(
    columns: &[ValidatedTableColumnWidth],
    col_rule_w_f64: f64,
    multi_span_cells: &mut [MultiSpanCell],
    col_min: &mut [f64],
    col_max: &mut [f64],
) {
    let n_cols = columns.len();
    multi_span_cells.sort_by_key(|cell| (cell.col_span, cell.row_idx, cell.col_start));

    for cell in multi_span_cells.iter() {
        let col_start = cell.col_start;
        let col_end = col_start.saturating_add(cell.col_span).min(n_cols);
        let Some(span_cols) = columns.get(col_start..col_end) else {
            continue;
        };
        if span_cols.is_empty() {
            continue;
        }
        let auto_cols: Vec<usize> = span_cols
            .iter()
            .enumerate()
            .filter_map(|(offset, col)| col.is_auto().then_some(col_start + offset))
            .collect();
        if auto_cols.is_empty() {
            continue;
        }

        let span_rules_f64 = (span_cols.len().saturating_sub(1) as f64) * col_rule_w_f64;
        let current_min_sum: f64 = span_rules_f64
            + span_cols
                .iter()
                .zip(col_min.get(col_start..col_end).into_iter().flatten())
                .map(|(col, &cmin)| match col {
                    ValidatedTableColumnWidth::Pt(v) => f64::from(v.get()),
                    ValidatedTableColumnWidth::Auto | ValidatedTableColumnWidth::Fr(_) => cmin,
                })
                .sum::<f64>();
        let min_deficit = (cell.min_w_f64 - current_min_sum).max(0.0);
        if min_deficit > 0.0 {
            distribute_deficit(col_min, &auto_cols, min_deficit);
            for &j in &auto_cols {
                if let (Some(&cmin), Some(cmax)) = (col_min.get(j), col_max.get_mut(j)) {
                    *cmax = (*cmax).max(cmin);
                }
            }
        }

        let current_max_sum: f64 = span_rules_f64
            + span_cols
                .iter()
                .zip(col_max.get(col_start..col_end).into_iter().flatten())
                .map(|(col, &cmax)| match col {
                    ValidatedTableColumnWidth::Pt(v) => f64::from(v.get()),
                    ValidatedTableColumnWidth::Auto | ValidatedTableColumnWidth::Fr(_) => cmax,
                })
                .sum::<f64>();
        let max_deficit = (cell.max_w_f64 - current_max_sum).max(0.0);
        if max_deficit > 0.0 {
            distribute_deficit(col_max, &auto_cols, max_deficit);
        }
    }
}

/// Phase 3: closed-form `Pt -> Auto -> Fr` column track resolution with `fr_min_pool` and cumulative `f64` edge quantization.
fn resolve_column_tracks(
    columns: &[ValidatedTableColumnWidth],
    col_min: &[f64],
    col_max: &[f64],
    col_rule_w_f64: f64,
    width_c: AxisConstraint,
    meta: &TableNodeMeta<'_>,
    diagnostics: &mut Vec<Diagnostic>,
) -> ResolvedColumnTracks {
    let n_cols = columns.len();
    let total_col_rules_f64 = (n_cols.saturating_sub(1) as f64) * col_rule_w_f64;

    let has_fr = columns
        .iter()
        .copied()
        .any(ValidatedTableColumnWidth::is_flexible);
    let sum_fr_weights: f64 = columns
        .iter()
        .map(|c| match c {
            ValidatedTableColumnWidth::Fr(w) => f64::from(*w),
            ValidatedTableColumnWidth::Auto | ValidatedTableColumnWidth::Pt(_) => 0.0,
        })
        .sum();
    let sum_fr_min: f64 = columns
        .iter()
        .zip(col_min)
        .map(|(c, &cmin)| match c {
            ValidatedTableColumnWidth::Fr(_) => cmin,
            ValidatedTableColumnWidth::Auto | ValidatedTableColumnWidth::Pt(_) => 0.0,
        })
        .sum();
    let max_fr_ratio = columns
        .iter()
        .zip(col_min)
        .filter_map(|(col, &cmin)| match col {
            ValidatedTableColumnWidth::Fr(w) => Some(cmin / f64::from(*w)),
            ValidatedTableColumnWidth::Auto | ValidatedTableColumnWidth::Pt(_) => None,
        })
        .fold(0.0_f64, f64::max);
    let fr_min_pool = if has_fr {
        sum_fr_weights * max_fr_ratio
    } else {
        0.0
    };

    let sum_pt: f64 = columns
        .iter()
        .map(|c| match c {
            ValidatedTableColumnWidth::Pt(v) => f64::from(v.get()),
            ValidatedTableColumnWidth::Auto | ValidatedTableColumnWidth::Fr(_) => 0.0,
        })
        .sum();
    let sum_auto_min: f64 = columns
        .iter()
        .zip(col_min)
        .map(|(c, &cmin)| match c {
            ValidatedTableColumnWidth::Auto => cmin,
            ValidatedTableColumnWidth::Pt(_) | ValidatedTableColumnWidth::Fr(_) => 0.0,
        })
        .sum();
    let sum_auto_max: f64 = columns
        .iter()
        .zip(col_max)
        .map(|(c, &cmax)| match c {
            ValidatedTableColumnWidth::Auto => cmax,
            ValidatedTableColumnWidth::Pt(_) | ValidatedTableColumnWidth::Fr(_) => 0.0,
        })
        .sum();
    let sum_auto_growth = (sum_auto_max - sum_auto_min).max(0.0);

    let mut table_excess_f64 = 0.0_f64;
    let (fr_mode, col_w_f64): (FrWidthMode, Vec<f64>) = match width_c {
        AxisConstraint::Unbounded => {
            let mode = if has_fr {
                diagnostics.push(make_diagnostic(
                    meta,
                    DiagnosticCode::UnboundedSize,
                    format_unbounded_message(
                        UnboundedAxis::Horizontal,
                        UnboundedNodeKind::Table,
                        "fr columns require a bounded horizontal axis",
                    ),
                ));
                FrWidthMode::UnboundedRecovery
            } else {
                FrWidthMode::NoFr
            };
            let widths = columns
                .iter()
                .zip(col_max)
                .map(|(col, &cmax)| match col {
                    ValidatedTableColumnWidth::Pt(v) => f64::from(v.get()),
                    ValidatedTableColumnWidth::Auto => cmax,
                    ValidatedTableColumnWidth::Fr(_) => 0.0,
                })
                .collect();
            (mode, widths)
        }
        AxisConstraint::Tight(avail) | AxisConstraint::Loose(avail) => {
            let avail_f64 = f64::from(avail.get());
            let col_budget = avail_f64 - total_col_rules_f64;
            let min_table_w = sum_pt + sum_auto_min + sum_fr_min + total_col_rules_f64;
            let raw_table_excess = min_table_w - avail_f64;
            if raw_table_excess > F64_ROUNDING_REL_EPS * avail_f64.max(1.0) {
                table_excess_f64 = raw_table_excess;
            }

            let auto_slack = (col_budget - sum_pt - sum_auto_min - fr_min_pool).max(0.0);
            let mut resolved_auto = Vec::with_capacity(n_cols);
            let mut sum_resolved_auto = 0.0_f64;
            for ((col, &cmin), &cmax) in columns.iter().zip(col_min).zip(col_max) {
                let w = match col {
                    ValidatedTableColumnWidth::Auto => {
                        let resolved = if auto_slack == 0.0 || sum_auto_growth == 0.0 {
                            cmin
                        } else if auto_slack >= sum_auto_growth {
                            cmax
                        } else {
                            let ratio = auto_slack / sum_auto_growth;
                            cmin + ratio * (cmax - cmin)
                        };
                        sum_resolved_auto += resolved;
                        resolved
                    }
                    ValidatedTableColumnWidth::Pt(_) | ValidatedTableColumnWidth::Fr(_) => 0.0,
                };
                resolved_auto.push(w);
            }

            let fr_pool = (col_budget - sum_pt - sum_resolved_auto).max(0.0);
            let widths = columns
                .iter()
                .zip(&resolved_auto)
                .map(|(col, &auto_w)| match col {
                    ValidatedTableColumnWidth::Pt(v) => f64::from(v.get()),
                    ValidatedTableColumnWidth::Auto => auto_w,
                    ValidatedTableColumnWidth::Fr(w) => {
                        if sum_fr_weights > 0.0 {
                            fr_pool * (f64::from(*w) / sum_fr_weights)
                        } else {
                            0.0
                        }
                    }
                })
                .collect();
            let mode = if has_fr {
                FrWidthMode::BoundedFr
            } else {
                FrWidthMode::NoFr
            };
            (mode, widths)
        }
    };

    // Quantize column edges via cumulative `f64` cursor (zero `f32` seam drift).
    let mut col_starts = Vec::with_capacity(n_cols);
    let mut col_ends = Vec::with_capacity(n_cols);
    let mut col_starts_f64 = Vec::with_capacity(n_cols);
    let mut cursor_x_f64 = 0.0_f64;
    for (j, &w_f64) in col_w_f64.iter().enumerate() {
        let start_f64 = cursor_x_f64;
        let end_f64 = start_f64 + w_f64;
        col_starts_f64.push(start_f64);
        col_starts.push(Pt::non_negative_from_f64_saturated(start_f64));
        col_ends.push(Pt::non_negative_from_f64_saturated(end_f64));
        cursor_x_f64 = end_f64;
        if j + 1 < n_cols {
            cursor_x_f64 += col_rule_w_f64;
        }
    }
    let tracks_total_w_f64 = cursor_x_f64;
    let tracks_total_width = Pt::non_negative_from_f64_saturated(tracks_total_w_f64);

    ResolvedColumnTracks {
        col_w_f64,
        col_starts_f64,
        col_starts,
        col_ends,
        tracks_total_w_f64,
        tracks_total_width,
        fr_mode,
        table_excess_f64,
    }
}

/// Phase 4: shape every cell at its resolved column span width & collect horizontal overflow / missing glyphs.
fn shape_table_rows(
    table: &BoundTable,
    cell_intrinsics: &[Vec<CellIntrinsic>],
    tracks: &ResolvedColumnTracks,
    col_rule_w_f64: f64,
    shaper: &TextShaper<'_>,
    font_stacks: &[Vec<&str>],
) -> ShapedTableRows {
    let n_cols = table.columns.len();
    let n_rows = table.rows.len();
    let mut rows: Vec<Vec<(ShapedParagraph, Pt, Pt)>> = Vec::with_capacity(n_rows);
    let mut row_heights_f64: Vec<f64> = Vec::with_capacity(n_rows);
    let mut worst_cell_excess_f64 = 0.0_f64;
    let mut content_w_f64 = tracks.tracks_total_w_f64;
    let mut missing_glyphs: Vec<MissingGlyph> = Vec::new();

    for (row, row_intrinsics) in table.rows.iter().zip(cell_intrinsics) {
        let mut shaped_cells = Vec::with_capacity(row.cells.len());
        let mut row_h_f64 = 0.0_f64;

        for (cell, intrinsic) in row.cells.iter().zip(row_intrinsics) {
            let col_start = intrinsic.col_start;
            let col_end = col_start.saturating_add(intrinsic.col_span).min(n_cols);
            let cell_x = tracks
                .col_starts
                .get(col_start)
                .copied()
                .unwrap_or(Pt::ZERO);
            let cell_end_x = col_end
                .checked_sub(1)
                .and_then(|idx| tracks.col_ends.get(idx).copied())
                .unwrap_or(cell_x);
            let cell_w = pt_sub_non_neg(cell_end_x, cell_x);

            let span_w_f64 = tracks
                .col_w_f64
                .get(col_start..col_end)
                .filter(|slice| !slice.is_empty())
                .map_or(0.0, |slice| {
                    slice.iter().sum::<f64>()
                        + (slice.len().saturating_sub(1) as f64) * col_rule_w_f64
                });

            let avail_text_w =
                Pt::non_negative_from_f64_saturated(span_w_f64 - intrinsic.chrome_f64);
            let paragraph = if cell.runs.is_empty() {
                ShapedParagraph::empty()
            } else {
                let shaping_runs = to_shaping_runs(&cell.runs, font_stacks);
                let spec = ParagraphSpec {
                    base_style: to_shaping_style(&cell.base_style, font_stacks),
                    leading: cell.leading,
                    align: cell.align,
                    runs: &shaping_runs,
                };
                shaper.shape_paragraph(&spec, TextWidthConstraint::Tight(avail_text_w))
            };

            missing_glyphs.extend(paragraph.missing_glyphs.iter().copied());

            let spans_fr = table.columns.get(col_start..col_end).is_some_and(|slice| {
                slice
                    .iter()
                    .copied()
                    .any(ValidatedTableColumnWidth::is_flexible)
            });
            let suppress_fr_overflow = tracks.fr_mode == FrWidthMode::UnboundedRecovery && spans_fr;
            if !suppress_fr_overflow {
                let raw_cell_excess = intrinsic.min_w_f64 - span_w_f64;
                if raw_cell_excess > F64_ROUNDING_REL_EPS * intrinsic.min_w_f64.max(1.0) {
                    worst_cell_excess_f64 = worst_cell_excess_f64.max(raw_cell_excess);
                }
                let cell_start_f64 = tracks.col_starts_f64.get(col_start).copied().unwrap_or(0.0);
                let cell_content_w_f64 = (intrinsic.chrome_f64 + f64::from(paragraph.width.get()))
                    .max(intrinsic.min_w_f64);
                content_w_f64 = content_w_f64.max(cell_start_f64 + cell_content_w_f64);
            }

            let cell_req_h_f64 = f64::from(cell.padding.top.get())
                + f64::from(paragraph.height.get())
                + f64::from(cell.padding.bottom.get());
            row_h_f64 = row_h_f64.max(cell_req_h_f64);

            shaped_cells.push((paragraph, cell_x, cell_w));
        }

        rows.push(shaped_cells);
        row_heights_f64.push(row_h_f64);
    }

    ShapedTableRows {
        rows,
        row_heights_f64,
        worst_cell_excess_f64,
        content_w_f64,
        missing_glyphs,
    }
}

/// Phase 5: collapse horizontal borders (`0..=R`) and compute cumulative `f64` vertical layout.
fn layout_table_rows_and_horizontal_rules(
    table: &BoundTable,
    shaped_rows: Vec<Vec<(ShapedParagraph, Pt, Pt)>>,
    row_heights_f64: &[f64],
    tracks_total_width: Pt,
) -> VerticalTableLayout {
    let n_rows = table.rows.len();
    let collapsed_borders = resolve_horizontal_borders(&table.borders, &table.rows);
    let mut horizontal_rules = Vec::new();
    let mut rows = Vec::with_capacity(n_rows);
    let mut row_starts = Vec::with_capacity(n_rows);
    let mut row_ends = Vec::with_capacity(n_rows);

    let mut cursor_y_f64 = 0.0_f64;
    if let Some(Some(border)) = collapsed_borders.first().copied() {
        horizontal_rules.push(LaidOutHorizontalRule {
            boundary_index: 0,
            y: Pt::non_negative_from_f64_saturated(cursor_y_f64),
            width: tracks_total_width,
            border,
        });
        cursor_y_f64 += border.thickness_f64();
    }

    for (row_idx, ((row, shaped_cells), &row_height_f64)) in table
        .rows
        .iter()
        .zip(shaped_rows)
        .zip(row_heights_f64)
        .enumerate()
    {
        let row_top_f64 = cursor_y_f64;
        let row_bot_f64 = row_top_f64 + row_height_f64;
        let row_y = Pt::non_negative_from_f64_saturated(row_top_f64);
        let row_y_end = Pt::non_negative_from_f64_saturated(row_bot_f64);
        let row_h = pt_sub_non_neg(row_y_end, row_y);

        row_starts.push(row_y);
        row_ends.push(row_y_end);

        let mut laid_out_cells = Vec::with_capacity(row.cells.len());
        for (cell, (paragraph, cell_x, cell_w)) in row.cells.iter().zip(shaped_cells) {
            let rect = Rect::from_origin_size(
                Point {
                    x: cell_x,
                    y: row_y,
                },
                size_non_neg(cell_w, row_h),
            );
            let text_x = Pt::non_negative_from_f64_saturated(
                f64::from(cell_x.get())
                    + f64::from(cell.padding.left.get())
                    + f64::from(cell.indent.get()),
            );

            let pad_top_f64 = f64::from(cell.padding.top.get());
            let pad_bot_f64 = f64::from(cell.padding.bottom.get());
            let inner_h_f64 = (f64::from(row_h.get()) - pad_top_f64 - pad_bot_f64).max(0.0);
            let text_h_f64 = f64::from(paragraph.height.get());
            let free_y_f64 = (inner_h_f64 - text_h_f64).max(0.0);
            let valign_offset_f64 = match cell.valign {
                TextAlign::Start => 0.0,
                TextAlign::Center => free_y_f64 * 0.5,
                TextAlign::End => free_y_f64,
            };
            let text_y = Pt::non_negative_from_f64_saturated(
                f64::from(row_y.get()) + pad_top_f64 + valign_offset_f64,
            );

            laid_out_cells.push(LaidOutTableCell {
                row_index: row_idx,
                col_start: cell.col_start,
                col_span: cell.col_span,
                rect,
                text_origin: Point {
                    x: text_x,
                    y: text_y,
                },
                paragraph,
            });
        }

        rows.push(LaidOutTableRow {
            kind: row.kind,
            y: row_y,
            height: row_h,
            cells: laid_out_cells,
        });

        cursor_y_f64 = row_bot_f64;
        if let Some(Some(border)) = collapsed_borders.get(row_idx + 1).copied() {
            horizontal_rules.push(LaidOutHorizontalRule {
                boundary_index: row_idx + 1,
                y: Pt::non_negative_from_f64_saturated(cursor_y_f64),
                width: tracks_total_width,
                border,
            });
            cursor_y_f64 += border.thickness_f64();
        }
    }

    VerticalTableLayout {
        rows,
        row_starts,
        row_ends,
        horizontal_rules,
        total_h_f64: cursor_y_f64,
    }
}

/// Phase 6: emit segmented interior vertical rules suppressed across `colSpan > 1` rows.
fn build_vertical_rules(
    table: &BoundTable,
    col_ends: &[Pt],
    row_starts: &[Pt],
    row_ends: &[Pt],
) -> Vec<LaidOutVerticalRule> {
    let mut vertical_rules = Vec::new();
    let Some(border) = table.borders.col_rule else {
        return vertical_rules;
    };

    let n_cols = table.columns.len();
    for (col_after, &x) in col_ends.iter().enumerate().take(n_cols.saturating_sub(1)) {
        let mut active_start: Option<Pt> = None;
        let mut active_end = Pt::ZERO;

        for ((row, &row_start), &row_end) in table.rows.iter().zip(row_starts).zip(row_ends) {
            let is_crossed = row.cells.iter().any(|cell| {
                let span_usize = usize::try_from(cell.col_span.get()).unwrap_or(1).max(1);
                let cell_end = cell.col_start.saturating_add(span_usize);
                cell.col_start <= col_after && col_after + 1 < cell_end
            });
            if !is_crossed {
                if active_start.is_none() {
                    active_start = Some(row_start);
                }
                active_end = row_end;
            } else if let Some(y_start) = active_start.take()
                && active_end > y_start
            {
                vertical_rules.push(LaidOutVerticalRule {
                    col_after,
                    x,
                    y_start,
                    y_end: active_end,
                    border,
                });
            }
        }

        if let Some(y_start) = active_start.take()
            && active_end > y_start
        {
            vertical_rules.push(LaidOutVerticalRule {
                col_after,
                x,
                y_start,
                y_end: active_end,
                border,
            });
        }
    }

    vertical_rules
}

fn distribute_deficit(values: &mut [f64], auto_cols: &[usize], deficit: f64) {
    let sum: f64 = auto_cols
        .iter()
        .filter_map(|&j| values.get(j).copied())
        .sum();
    if sum > 0.0 {
        for &j in auto_cols {
            if let Some(val) = values.get_mut(j) {
                *val += deficit * (*val / sum);
            }
        }
    } else {
        let share = deficit / (auto_cols.len() as f64);
        for &j in auto_cols {
            if let Some(val) = values.get_mut(j) {
                *val += share;
            }
        }
    }
}

fn make_diagnostic(meta: &TableNodeMeta<'_>, code: DiagnosticCode, message: String) -> Diagnostic {
    Diagnostic {
        code,
        severity: Severity::Error,
        page: meta.page,
        page_id: meta.page_id.map(str::to_owned),
        node_id: Some(meta.node_id),
        ast_path: Some(meta.ast_path.to_owned()),
        label: meta.label.map(str::to_owned),
        ancestor_label: if meta.label.is_some() {
            None
        } else {
            meta.ancestor_label.map(str::to_owned)
        },
        message,
    }
}

#[cfg(test)]
mod tests {
    use std::num::NonZeroU32;

    use f10_fonts::DEFAULT_LATIN_FONTS;
    use indexmap::IndexMap;
    use serde_json::json;

    use crate::compiler::bind::table::{
        BoundTable, BoundTableBorder, BoundTableBorders, BoundTableCell, BoundTableRow,
        BoundTableRowKind, PageNumberContext, PathNode, bind_table, bind_table_style,
    };
    use crate::compiler::bind::{
        BoundPage, BoundRunStyle, BoundTextRun, BoundTextStyle, BoundTheme, FontStackId,
    };
    use crate::compiler::ingest::table::{
        ValidatedTableColumnWidth, validate_table, validate_table_style,
    };
    use crate::compiler::ingest::{ValidatedEdges, ValidatedTextStyle, ValidatedTheme};
    use crate::compiler::layout::table::{TableNodeMeta, resolve_horizontal_borders, solve_table};
    use crate::compiler::layout::{AxisConstraint, BoxConstraints};
    use crate::diagnostic::{DiagnosticCode, Severity};
    use crate::fonts::FontSet;
    use crate::geometry::{Pt, Size};
    use crate::id::NodeId;
    use crate::spec::{
        ColorId, ColorSpec, FontRoleId, PageId, Rgba, TableSpec, TableStyleId, TableStyleSpec,
        TextAlign, TextStyleId, ThemeId,
    };
    use crate::text::{ParagraphSpec, ShapingRun, ShapingRunStyle, TextShaper};

    fn latin_fonts() -> FontSet {
        let mut fonts = FontSet::new();
        for bundled in DEFAULT_LATIN_FONTS {
            fonts.register(bundled.bytes).unwrap();
        }
        fonts
    }

    fn pt(v: f32) -> Pt {
        Pt::new("test", v).unwrap()
    }

    fn edges(t: f32, r: f32, b: f32, l: f32) -> ValidatedEdges {
        ValidatedEdges {
            top: Pt::non_negative("t", t).unwrap(),
            right: Pt::non_negative("r", r).unwrap(),
            bottom: Pt::non_negative("b", b).unwrap(),
            left: Pt::non_negative("l", l).unwrap(),
        }
    }

    fn solid_border(weight: f32, tag: u8) -> BoundTableBorder {
        BoundTableBorder::Solid {
            weight: Pt::positive("w", weight).unwrap(),
            color: Rgba {
                r: tag,
                g: tag,
                b: tag,
                a: 0xff,
            },
        }
    }

    fn double_border(weight: f32, gap: f32, tag: u8) -> BoundTableBorder {
        BoundTableBorder::Double {
            weight: Pt::positive("w", weight).unwrap(),
            gap: Pt::non_negative("g", gap).unwrap(),
            color: Rgba {
                r: tag,
                g: tag,
                b: tag,
                a: 0xff,
            },
        }
    }

    fn base_run_style() -> BoundRunStyle {
        BoundRunStyle {
            font_stack: FontStackId::new(0),
            size: Pt::positive("size", 10.0).unwrap(),
            weight: 400,
            italic: false,
            letter_spacing: Pt::ZERO,
            color: Rgba {
                r: 0x11,
                g: 0x18,
                b: 0x27,
                a: 0xff,
            },
            tnum: false,
            underline: false,
            superscript: false,
        }
    }

    fn make_cell(
        col_start: usize,
        col_span: u32,
        text: &str,
        padding: ValidatedEdges,
    ) -> BoundTableCell {
        let style = base_run_style();
        let runs = if text.is_empty() {
            Vec::new()
        } else {
            vec![BoundTextRun {
                text: text.to_owned(),
                style,
                link_index: None,
            }]
        };
        BoundTableCell {
            col_start,
            col_span: NonZeroU32::new(col_span).unwrap(),
            align: TextAlign::Start,
            valign: TextAlign::Start,
            indent: Pt::ZERO,
            padding,
            fill: None,
            base_style: style,
            leading: Pt::positive("leading", 14.0).unwrap(),
            runs,
            links: Vec::new(),
        }
    }

    fn make_row(kind: BoundTableRowKind, cells: Vec<BoundTableCell>) -> BoundTableRow {
        BoundTableRow { kind, cells }
    }

    fn make_table(
        columns: Vec<ValidatedTableColumnWidth>,
        borders: BoundTableBorders,
        rows: Vec<BoundTableRow>,
    ) -> BoundTable {
        BoundTable {
            table_style: TableStyleId::new_unchecked("test".to_owned()),
            columns,
            borders,
            rows,
        }
    }

    fn default_meta() -> TableNodeMeta<'static> {
        TableNodeMeta {
            page: NonZeroU32::new(1),
            page_id: Some("p1"),
            node_id: NodeId::new(7),
            ast_path: "pages[0].root",
            label: Some("fin-table"),
            ancestor_label: None,
        }
    }

    fn measure_word_widths(shaper: &TextShaper<'_>, text: &str) -> (f64, f64) {
        let families = ["Instrument Sans"];
        let style = ShapingRunStyle {
            families: &families,
            size: Pt::positive("s", 10.0).unwrap(),
            weight: 400,
            italic: false,
            letter_spacing: Pt::ZERO,
            tnum: false,
            superscript: false,
        };
        let runs = [ShapingRun {
            text,
            style,
            run_index: 0,
            link_index: None,
        }];
        let spec = ParagraphSpec {
            base_style: style,
            leading: Pt::positive("l", 14.0).unwrap(),
            align: TextAlign::Start,
            runs: &runs,
        };
        let w = shaper.measure_content_widths(&spec);
        (f64::from(w.min.get()), f64::from(w.max.get()))
    }

    fn approx_eq(a: f32, b: f32, tol: f32) {
        assert!(
            (a - b).abs() <= tol,
            "expected {a} ≈ {b} (diff = {}, tol = {tol})",
            (a - b).abs()
        );
    }

    // -------------------------------------------------------------------------
    // Scenario 4: Adjacent-row horizontal border collapse
    // -------------------------------------------------------------------------

    #[test]
    fn horizontal_border_collapse_enforces_exact_precedence_and_cumulative_y() {
        let top_rule = solid_border(2.0, 1);
        let bottom_rule = double_border(0.5, 1.5, 2); // thickness = 2.5
        let header_row_rule = solid_border(0.25, 3);
        let header_bottom = solid_border(1.25, 4);
        let row_rule = solid_border(0.5, 5);
        let section_top = solid_border(0.75, 6);
        let section_bottom = solid_border(0.8, 7);
        let subtotal_top = solid_border(1.0, 8);
        let subtotal_bottom = solid_border(1.1, 9);
        let total_top = solid_border(1.5, 10);
        let total_bottom = double_border(0.75, 1.0, 11); // thickness = 2.5

        let all_borders = BoundTableBorders {
            top_rule: Some(top_rule),
            bottom_rule: Some(bottom_rule),
            header_row_rule: Some(header_row_rule),
            header_bottom: Some(header_bottom),
            row_rule: Some(row_rule),
            section_top: Some(section_top),
            section_bottom: Some(section_bottom),
            subtotal_top: Some(subtotal_top),
            subtotal_bottom: Some(subtotal_bottom),
            total_top: Some(total_top),
            total_bottom: Some(total_bottom),
            col_rule: None,
        };

        let pad = edges(2.0, 4.0, 2.0, 4.0);
        let row_of = |k| make_row(k, vec![make_cell(0, 1, "", pad)]);

        // Row sequence testing every interior transition & same-tier tiebreak:
        // 0: Header
        // 1: Header      -> (0|1): Header|Header => header_row_rule
        // 2: Section     -> (1|2): Header|Section => section_top beats header_bottom!
        // 3: Section     -> (2|3): Section|Section => section_bottom beats section_top!
        // 4: Data        -> (3|4): Section|Data => section_bottom beats row_rule
        // 5: Data        -> (4|5): Data|Data => row_rule
        // 6: Subtotal    -> (5|6): Data|Subtotal => subtotal_top beats row_rule
        // 7: Subtotal    -> (6|7): Subtotal|Subtotal => subtotal_bottom beats subtotal_top!
        // 8: Total       -> (7|8): Subtotal|Total => total_top beats subtotal_bottom!
        // 9: Total       -> (8|9): Total|Total => total_bottom beats total_top!
        let rows = vec![
            row_of(BoundTableRowKind::Header),
            row_of(BoundTableRowKind::Header),
            row_of(BoundTableRowKind::Section),
            row_of(BoundTableRowKind::Section),
            row_of(BoundTableRowKind::Data),
            row_of(BoundTableRowKind::Data),
            row_of(BoundTableRowKind::Subtotal),
            row_of(BoundTableRowKind::Subtotal),
            row_of(BoundTableRowKind::Total),
            row_of(BoundTableRowKind::Total),
        ];

        let collapsed = resolve_horizontal_borders(&all_borders, &rows);
        assert_eq!(
            collapsed,
            vec![
                Some(top_rule),        // b=0: top_rule
                Some(header_row_rule), // b=1: H|H
                Some(section_top),     // b=2: H|Section (section > headerBottom)
                Some(section_bottom),  // b=3: Section|Section (above bottom > below top)
                Some(section_bottom),  // b=4: Section|Data
                Some(row_rule),        // b=5: Data|Data
                Some(subtotal_top),    // b=6: Data|Subtotal
                Some(subtotal_bottom), // b=7: Subtotal|Subtotal (above bottom > below top)
                Some(total_top),       // b=8: Subtotal|Total (total > subtotal)
                Some(total_bottom),    // b=9: Total|Total (above bottom > below top)
                Some(bottom_rule),     // b=10: bottom_rule > total_bottom
            ]
        );

        // Verify outer fallback when topRule/bottomRule are None: row-kind top/bottom win at boundaries 0 and R.
        let no_outer = BoundTableBorders {
            top_rule: None,
            bottom_rule: None,
            ..all_borders
        };
        let outer_fallback_rows = vec![
            row_of(BoundTableRowKind::Total),
            row_of(BoundTableRowKind::Subtotal),
        ];
        assert_eq!(
            resolve_horizontal_borders(&no_outer, &outer_fallback_rows),
            vec![
                Some(total_top),       // b=0: Total.top
                Some(total_bottom),    // b=1: Total|Subtotal -> total_bottom > subtotal_top
                Some(subtotal_bottom), // b=2: Subtotal.bottom
            ]
        );

        // Verify Header|Data when headerBottom is None does NOT bleed rowRule!
        let no_header_bottom = BoundTableBorders {
            top_rule: None,
            bottom_rule: None,
            header_row_rule: None,
            header_bottom: None,
            row_rule: Some(row_rule),
            ..BoundTableBorders::default()
        };
        let header_data_rows = vec![
            row_of(BoundTableRowKind::Header),
            row_of(BoundTableRowKind::Header),
            row_of(BoundTableRowKind::Data),
            row_of(BoundTableRowKind::Data),
        ];
        assert_eq!(
            resolve_horizontal_borders(&no_header_bottom, &header_data_rows),
            vec![
                None,           // b=0
                None,           // b=1: H|H without headerRowRule -> None
                None, // b=2: H|Data without headerBottom -> None (rowRule does NOT bleed!)
                Some(row_rule), // b=3: Data|Data -> rowRule
                None, // b=4
            ]
        );

        // Verify header-only table uses header_bottom at boundary R when bottom_rule is None,
        // and bottom_rule wins when present.
        let header_only_rows = vec![row_of(BoundTableRowKind::Header)];
        let hb_only = BoundTableBorders {
            header_bottom: Some(header_bottom),
            ..BoundTableBorders::default()
        };
        assert_eq!(
            resolve_horizontal_borders(&hb_only, &header_only_rows),
            vec![None, Some(header_bottom)]
        );
        let hb_and_bottom = BoundTableBorders {
            bottom_rule: Some(bottom_rule),
            header_bottom: Some(header_bottom),
            ..BoundTableBorders::default()
        };
        assert_eq!(
            resolve_horizontal_borders(&hb_and_bottom, &header_only_rows),
            vec![None, Some(bottom_rule)]
        );

        // Verify remaining transition pairs: Header|Subtotal, Header|Total, Header|Data (headerBottom > rowRule),
        // Section|Subtotal, Section|Total, and Subtotal|Data.
        let extra_pairs = vec![
            (
                BoundTableRowKind::Header,
                BoundTableRowKind::Subtotal,
                subtotal_top,
            ),
            (
                BoundTableRowKind::Header,
                BoundTableRowKind::Total,
                total_top,
            ),
            (
                BoundTableRowKind::Header,
                BoundTableRowKind::Data,
                header_bottom,
            ),
            (
                BoundTableRowKind::Section,
                BoundTableRowKind::Subtotal,
                subtotal_top,
            ),
            (
                BoundTableRowKind::Section,
                BoundTableRowKind::Total,
                total_top,
            ),
            (
                BoundTableRowKind::Subtotal,
                BoundTableRowKind::Data,
                subtotal_bottom,
            ),
        ];
        for (above, below, expected) in extra_pairs {
            let pair_rows = vec![row_of(above), row_of(below)];
            let res = resolve_horizontal_borders(&all_borders, &pair_rows);
            assert_eq!(res[1], Some(expected), "pair ({above:?}, {below:?})");
        }

        // Verify cumulative `y` coordinates and Double thickness (`2 * weight + gap`) in `solve_table`.
        let fonts = latin_fonts();
        let shaper = TextShaper::new(&fonts);
        let stacks = vec![vec!["Instrument Sans"]];
        let table = make_table(
            vec![ValidatedTableColumnWidth::Pt(pt(80.0))],
            BoundTableBorders {
                top_rule: Some(solid_border(2.0, 1)),
                header_bottom: Some(solid_border(1.0, 2)),
                total_top: Some(solid_border(1.5, 3)),
                bottom_rule: Some(double_border(0.75, 1.5, 4)), // 2*0.75 + 1.5 = 3.0pt
                ..BoundTableBorders::default()
            },
            vec![
                row_of(BoundTableRowKind::Header), // empty row -> height = 2 + 2 = 4.0
                row_of(BoundTableRowKind::Data),   // height = 4.0
                row_of(BoundTableRowKind::Total),  // height = 4.0
            ],
        );
        let out = solve_table(
            &table,
            &shaper,
            &stacks,
            BoxConstraints {
                width: AxisConstraint::Loose(pt(200.0)),
                height: AxisConstraint::Unbounded,
            },
            &default_meta(),
        );
        assert!(out.diagnostics.is_empty());
        // Borders: b0=2.0 @ y=0, row0 @ y=2..6, b1=1.0 @ y=6, row1 @ y=7..11, b2=1.5 @ y=11, row2 @ y=12.5..16.5, b3=3.0 @ y=16.5..19.5.
        assert_eq!(out.table.horizontal_rules.len(), 4);
        assert_eq!(out.table.horizontal_rules[0].boundary_index, 0);
        assert_eq!(out.table.horizontal_rules[0].y, pt(0.0));
        assert_eq!(out.table.rows[0].y, pt(2.0));
        assert_eq!(out.table.rows[0].height, pt(4.0));
        assert_eq!(out.table.horizontal_rules[1].boundary_index, 1);
        assert_eq!(out.table.horizontal_rules[1].y, pt(6.0));
        assert_eq!(out.table.rows[1].y, pt(7.0));
        assert_eq!(out.table.horizontal_rules[2].boundary_index, 2);
        assert_eq!(out.table.horizontal_rules[2].y, pt(11.0));
        assert_eq!(out.table.rows[2].y, pt(12.5));
        assert_eq!(out.table.horizontal_rules[3].boundary_index, 3);
        assert_eq!(out.table.horizontal_rules[3].y, pt(16.5));
        assert_eq!(out.content_size.height(), pt(19.5));
        assert_eq!(out.size.height(), pt(19.5));
    }

    // -------------------------------------------------------------------------
    // Scenario 5: Closed-form `Pt -> Auto -> Fr` solver, `fr_min_pool`, `colSpan`, `colRule`, `valign`
    // -------------------------------------------------------------------------

    #[test]
    fn solver_pt_auto_shrink_to_fit_and_proportional_expansion() {
        let fonts = latin_fonts();
        let shaper = TextShaper::new(&fonts);
        let stacks = vec![vec!["Instrument Sans"]];
        let pad = edges(4.0, 5.0, 4.0, 5.0); // chrome = 10pt

        let text_a = "Alpha Beta Gamma";
        let text_b = "Delta Epsilon";
        let (min_a, max_a) = measure_word_widths(&shaper, text_a);
        let (min_b, max_b) = measure_word_widths(&shaper, text_b);
        let col0_min = 10.0 + min_a;
        let col0_max = 10.0 + max_a;
        let col1_min = 10.0 + min_b;
        let col1_max = 10.0 + max_b;

        let table = make_table(
            vec![
                ValidatedTableColumnWidth::Auto,
                ValidatedTableColumnWidth::Auto,
                ValidatedTableColumnWidth::Pt(pt(50.0)),
            ],
            BoundTableBorders::default(),
            vec![make_row(
                BoundTableRowKind::Data,
                vec![
                    make_cell(0, 1, text_a, pad),
                    make_cell(1, 1, text_b, pad),
                    make_cell(2, 1, "OK", pad),
                ],
            )],
        );

        let full_w = col0_max + col1_max + 50.0;

        // (a) Loose width > full_w: shrink-to-fit tracks_total_width; zero seam drift.
        let loose = solve_table(
            &table,
            &shaper,
            &stacks,
            BoxConstraints {
                width: AxisConstraint::Loose(pt(500.0)),
                height: AxisConstraint::Unbounded,
            },
            &default_meta(),
        );
        assert!(loose.diagnostics.is_empty());
        approx_eq(loose.table.tracks_total_width.get(), full_w as f32, 1e-3);
        assert_eq!(loose.size.width(), loose.table.tracks_total_width);
        assert_eq!(loose.table.col_starts[1], loose.table.col_ends[0]);
        assert_eq!(loose.table.col_starts[2], loose.table.col_ends[1]);

        // (a2) Tight width > full_w: tracks shrink-to-fit, outer size fills Tight avail.
        let tight = solve_table(
            &table,
            &shaper,
            &stacks,
            BoxConstraints {
                width: AxisConstraint::Tight(pt(500.0)),
                height: AxisConstraint::Unbounded,
            },
            &default_meta(),
        );
        assert!(tight.diagnostics.is_empty());
        assert_eq!(
            tight.table.tracks_total_width,
            loose.table.tracks_total_width
        );
        assert_eq!(tight.size.width(), pt(500.0));

        // (a3) Unbounded width without Fr: resolves to full max_w with zero diagnostics.
        let unbounded = solve_table(
            &table,
            &shaper,
            &stacks,
            BoxConstraints {
                width: AxisConstraint::Unbounded,
                height: AxisConstraint::Unbounded,
            },
            &default_meta(),
        );
        assert!(unbounded.diagnostics.is_empty());
        assert_eq!(
            unbounded.table.tracks_total_width,
            loose.table.tracks_total_width
        );
        assert_eq!(unbounded.size.width(), loose.table.tracks_total_width);

        // (b) Proportional Auto expansion halfway between sum(min_w) and sum(max_w).
        let growth_0 = col0_max - col0_min;
        let growth_1 = col1_max - col1_min;
        assert!(growth_0 > 5.0 && growth_1 > 5.0);
        let avail = 50.0 + col0_min + col1_min + 0.5 * (growth_0 + growth_1);
        let mid = solve_table(
            &table,
            &shaper,
            &stacks,
            BoxConstraints {
                width: AxisConstraint::Loose(pt(avail as f32)),
                height: AxisConstraint::Unbounded,
            },
            &default_meta(),
        );
        assert!(mid.diagnostics.is_empty());
        let expected_w0 = col0_min + 0.5 * growth_0;
        let expected_w1 = col1_min + 0.5 * growth_1;
        approx_eq(mid.table.col_ends[0].get(), expected_w0 as f32, 1e-3);
        approx_eq(
            mid.table.col_ends[1].get() - mid.table.col_starts[1].get(),
            expected_w1 as f32,
            1e-3,
        );
        approx_eq(
            mid.table.col_ends[2].get() - mid.table.col_starts[2].get(),
            50.0,
            1e-3,
        );
    }

    #[test]
    fn solver_auto_column_after_pt_prefix_does_not_spuriously_wrap_on_f32_quantization() {
        let fonts = latin_fonts();
        let shaper = TextShaper::new(&fonts);
        let stacks = vec![vec!["Instrument Sans"]];
        let pad = edges(4.0, 6.0, 4.0, 6.0); // chrome = 12pt; single-line row height = 4 + 14 + 4 = 22pt
        let labels = [
            "Total Revenue",
            "Gross Margin",
            "Operating Income",
            "Free Cash Flow",
        ];

        for prefix_w in [200.0_f32, 400.0_f32] {
            for label in labels {
                let table = make_table(
                    vec![
                        ValidatedTableColumnWidth::Pt(pt(prefix_w)),
                        ValidatedTableColumnWidth::Auto,
                    ],
                    BoundTableBorders::default(),
                    vec![make_row(
                        BoundTableRowKind::Data,
                        vec![make_cell(0, 1, "Prefix", pad), make_cell(1, 1, label, pad)],
                    )],
                );

                for width_c in [AxisConstraint::Loose(pt(792.0)), AxisConstraint::Unbounded] {
                    let out = solve_table(
                        &table,
                        &shaper,
                        &stacks,
                        BoxConstraints {
                            width: width_c,
                            height: AxisConstraint::Unbounded,
                        },
                        &default_meta(),
                    );
                    assert!(
                        out.diagnostics.is_empty(),
                        "prefix={prefix_w}, label={label}, width={width_c:?}, diags={:?}",
                        out.diagnostics
                    );
                    assert_eq!(
                        out.table.rows[0].cells[1].paragraph.lines.len(),
                        1,
                        "spurious wrap for prefix={prefix_w}, label={label}, width={width_c:?}"
                    );
                    assert_eq!(
                        out.table.rows[0].height,
                        pt(22.0),
                        "expected single-line row height for prefix={prefix_w}, label={label}, width={width_c:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn solver_fr_min_pool_prevents_starvation_while_keeping_fr_proportional() {
        let fonts = latin_fonts();
        let shaper = TextShaper::new(&fonts);
        let stacks = vec![vec!["Instrument Sans"]];
        let pad = edges(2.0, 4.0, 2.0, 4.0); // chrome = 8pt

        let auto_text = "Long Auto Column Header Title";
        let fr1_text = "UnbreakableToken";
        let fr2_text = "Ok";
        let (auto_min_t, auto_max_t) = measure_word_widths(&shaper, auto_text);
        let (fr1_min_t, _) = measure_word_widths(&shaper, fr1_text);
        let (fr2_min_t, _) = measure_word_widths(&shaper, fr2_text);

        let auto_min = 8.0 + auto_min_t;
        let auto_max = 8.0 + auto_max_t;
        let fr1_min = 8.0 + fr1_min_t;
        let fr2_min = 8.0 + fr2_min_t;
        assert!(fr1_min / 1.0 > fr2_min / 2.0);
        // fr_min_pool = (1 + 2) * (fr1_min / 1) = 3 * fr1_min.
        let fr_min_pool = 3.0 * fr1_min;
        // Pick avail so Auto can grow partially (10pt slack) ONLY after reserving full fr_min_pool.
        let slack = 10.0;
        assert!(auto_max - auto_min > slack);
        let avail = auto_min + slack + fr_min_pool;

        let table = make_table(
            vec![
                ValidatedTableColumnWidth::Auto,
                ValidatedTableColumnWidth::Fr(1.0),
                ValidatedTableColumnWidth::Fr(2.0),
            ],
            BoundTableBorders::default(),
            vec![make_row(
                BoundTableRowKind::Data,
                vec![
                    make_cell(0, 1, auto_text, pad),
                    make_cell(1, 1, fr1_text, pad),
                    make_cell(2, 1, fr2_text, pad),
                ],
            )],
        );

        let out = solve_table(
            &table,
            &shaper,
            &stacks,
            BoxConstraints {
                width: AxisConstraint::Loose(pt(avail as f32)),
                height: AxisConstraint::Unbounded,
            },
            &default_meta(),
        );
        assert!(
            out.diagnostics.is_empty(),
            "unexpected diagnostics: {:?}",
            out.diagnostics
        );
        let w0 = out.table.col_ends[0].get() - out.table.col_starts[0].get();
        let w1 = out.table.col_ends[1].get() - out.table.col_starts[1].get();
        let w2 = out.table.col_ends[2].get() - out.table.col_starts[2].get();

        // Auto stops at auto_min + slack instead of stealing from fr_min_pool!
        approx_eq(w0, (auto_min + slack) as f32, 1e-3);
        // Fr(1) gets exactly fr1_min (not starved!), Fr(2) gets exactly 2 * fr1_min (strictly 1:2 proportional!).
        approx_eq(w1, fr1_min as f32, 1e-3);
        approx_eq(w2, (2.0 * fr1_min) as f32, 1e-3);
        approx_eq(w2 / w1, 2.0, 1e-4);
    }

    #[test]
    fn solver_colspan_deficit_distributes_across_auto_only_and_segments_vertical_rules() {
        let fonts = latin_fonts();
        let shaper = TextShaper::new(&fonts);
        let stacks = vec![vec!["Instrument Sans"]];
        let pad = edges(4.0, 4.0, 4.0, 4.0); // chrome = 8pt
        let col_rule = solid_border(2.0, 9);

        let a_text = "AB";
        let b_text = "ABCDEF";
        let span_text = "SuperWideSpanningTitleLabel";
        let (_, max_a) = measure_word_widths(&shaper, a_text);
        let (_, max_b) = measure_word_widths(&shaper, b_text);
        let (min_span, max_span) = measure_word_widths(&shaper, span_text);

        let c0_base = 8.0 + max_a;
        let c1_base = 8.0 + max_b;
        let pt_col = 30.0;
        let span_req = 8.0 + max_span;
        // Spans cols 0..3 (`[Auto, Auto, Pt(30)]`) including 2 interior colRules (`2 * 2 = 4pt`).
        let current_spanned = c0_base + c1_base + pt_col + 4.0;
        assert!(
            span_req > current_spanned,
            "span_req ({span_req}) must exceed current_spanned ({current_spanned})"
        );
        let deficit = span_req - current_spanned;
        let expected_c0 = c0_base + deficit * (c0_base / (c0_base + c1_base));
        let expected_c1 = c1_base + deficit * (c1_base / (c0_base + c1_base));
        assert!(min_span > 0.0);

        let table = make_table(
            vec![
                ValidatedTableColumnWidth::Auto,
                ValidatedTableColumnWidth::Auto,
                ValidatedTableColumnWidth::Pt(pt(pt_col as f32)),
            ],
            BoundTableBorders {
                top_rule: Some(solid_border(1.0, 1)),
                header_bottom: Some(solid_border(1.0, 2)),
                row_rule: Some(solid_border(1.0, 3)),
                bottom_rule: Some(solid_border(1.0, 4)),
                col_rule: Some(col_rule),
                ..BoundTableBorders::default()
            },
            vec![
                // Row 0 (header): colSpan=3 crosses BOTH col_after=0 and col_after=1.
                make_row(
                    BoundTableRowKind::Header,
                    vec![make_cell(0, 3, span_text, pad)],
                ),
                // Row 1 (data): 3 individual cells -> splits both col_after=0 and col_after=1.
                make_row(
                    BoundTableRowKind::Data,
                    vec![
                        make_cell(0, 1, a_text, pad),
                        make_cell(1, 1, b_text, pad),
                        make_cell(2, 1, "1", pad),
                    ],
                ),
                // Row 2 (data): col 0 individual + colSpan=2 across cols 1..3 -> splits col_after=0, crosses col_after=1!
                make_row(
                    BoundTableRowKind::Data,
                    vec![make_cell(0, 1, a_text, pad), make_cell(1, 2, "Span12", pad)],
                ),
                // Row 3 (data): 3 individual cells -> splits both col_after=0 and col_after=1.
                make_row(
                    BoundTableRowKind::Data,
                    vec![
                        make_cell(0, 1, a_text, pad),
                        make_cell(1, 1, b_text, pad),
                        make_cell(2, 1, "2", pad),
                    ],
                ),
            ],
        );

        let out = solve_table(
            &table,
            &shaper,
            &stacks,
            BoxConstraints {
                width: AxisConstraint::Loose(pt(500.0)),
                height: AxisConstraint::Unbounded,
            },
            &default_meta(),
        );
        assert!(
            out.diagnostics.is_empty(),
            "unexpected diagnostics: {:?}",
            out.diagnostics
        );

        // Pt column stays strictly 30.0pt; deficit distributed proportionally across Auto cols 0 & 1!
        let w0 = out.table.col_ends[0].get() - out.table.col_starts[0].get();
        let w1 = out.table.col_ends[1].get() - out.table.col_starts[1].get();
        let w2 = out.table.col_ends[2].get() - out.table.col_starts[2].get();
        approx_eq(w0, expected_c0 as f32, 1e-2);
        approx_eq(w1, expected_c1 as f32, 1e-2);
        approx_eq(w2, pt_col as f32, 1e-4);

        // Interior colRule spacing between col_ends[j] and col_starts[j+1] is exactly 2.0pt.
        approx_eq(
            out.table.col_starts[1].get() - out.table.col_ends[0].get(),
            2.0,
            1e-4,
        );
        approx_eq(
            out.table.col_starts[2].get() - out.table.col_ends[1].get(),
            2.0,
            1e-4,
        );
        // Header colSpan=3 cell spans full width `col_ends[2] - col_starts[0]`.
        assert_eq!(
            out.table.rows[0].cells[0].rect.width(),
            out.table.tracks_total_width
        );

        // Vertical rule segmentation:
        // - col_after=0: suppressed in row 0, continuous across rows 1..=3 (merged across rowRules!).
        // - col_after=1: suppressed in row 0, segment in row 1, suppressed in row 2, segment in row 3!
        let r1_top = out.table.rows[1].y;
        let r1_bot = pt(out.table.rows[1].y.get() + out.table.rows[1].height.get());
        let r3_top = out.table.rows[3].y;
        let r3_bot = pt(out.table.rows[3].y.get() + out.table.rows[3].height.get());

        assert_eq!(out.table.vertical_rules.len(), 3);
        // Segment 0: col_after=0 across rows 1..=3.
        assert_eq!(out.table.vertical_rules[0].col_after, 0);
        assert_eq!(out.table.vertical_rules[0].x, out.table.col_ends[0]);
        assert_eq!(out.table.vertical_rules[0].y_start, r1_top);
        assert_eq!(out.table.vertical_rules[0].y_end, r3_bot);
        // Segment 1: col_after=1 across row 1 only.
        assert_eq!(out.table.vertical_rules[1].col_after, 1);
        assert_eq!(out.table.vertical_rules[1].x, out.table.col_ends[1]);
        assert_eq!(out.table.vertical_rules[1].y_start, r1_top);
        assert_eq!(out.table.vertical_rules[1].y_end, r1_bot);
        // Segment 2: col_after=1 across row 3 only.
        assert_eq!(out.table.vertical_rules[2].col_after, 1);
        assert_eq!(out.table.vertical_rules[2].x, out.table.col_ends[1]);
        assert_eq!(out.table.vertical_rules[2].y_start, r3_top);
        assert_eq!(out.table.vertical_rules[2].y_end, r3_bot);
    }

    #[test]
    fn solver_valign_start_center_end_indent_and_empty_row_height() {
        let fonts = latin_fonts();
        let shaper = TextShaper::new(&fonts);
        let stacks = vec![vec!["Instrument Sans"]];
        let pad = edges(4.0, 6.0, 4.0, 6.0);

        // Col 0 wraps onto 3 lines (42pt text -> 50pt row), cols 1/2/3 have 1 line (14pt text) with Start/Center/End valign.
        let mut c0 = make_cell(0, 1, "Line1\nLine2\nLine3", pad);
        c0.valign = TextAlign::Start;
        let mut c1 = make_cell(1, 1, "Top", pad);
        c1.valign = TextAlign::Start;
        c1.indent = pt(10.0);
        let mut c2 = make_cell(2, 1, "Mid", pad);
        c2.valign = TextAlign::Center;
        let mut c3 = make_cell(3, 1, "Bot", pad);
        c3.valign = TextAlign::End;

        let table = make_table(
            vec![
                ValidatedTableColumnWidth::Pt(pt(60.0)),
                ValidatedTableColumnWidth::Pt(pt(60.0)),
                ValidatedTableColumnWidth::Pt(pt(60.0)),
                ValidatedTableColumnWidth::Pt(pt(60.0)),
            ],
            BoundTableBorders::default(),
            vec![
                make_row(BoundTableRowKind::Data, vec![c0, c1, c2, c3]),
                // All-empty row: height = padding.top + padding.bottom = 8pt.
                make_row(
                    BoundTableRowKind::Data,
                    vec![
                        make_cell(0, 1, "", pad),
                        make_cell(1, 1, "", pad),
                        make_cell(2, 1, "", pad),
                        make_cell(3, 1, "", pad),
                    ],
                ),
            ],
        );

        let out = solve_table(
            &table,
            &shaper,
            &stacks,
            BoxConstraints {
                width: AxisConstraint::Loose(pt(300.0)),
                height: AxisConstraint::Unbounded,
            },
            &default_meta(),
        );
        assert!(out.diagnostics.is_empty());

        let r0 = &out.table.rows[0];
        assert_eq!(r0.height, pt(50.0)); // 4 + 3*14 + 4
        // inner_h = 42, single-line text_h = 14, free_y = 28 -> Start=+0 (y=4), Center=+14 (y=18), End=+28 (y=32).
        assert_eq!(r0.cells[1].text_origin.x, pt(60.0 + 6.0 + 10.0));
        assert_eq!(r0.cells[1].text_origin.y, pt(4.0));
        assert_eq!(r0.cells[2].text_origin.y, pt(18.0));
        assert_eq!(r0.cells[3].text_origin.y, pt(32.0));

        let r1 = &out.table.rows[1];
        assert_eq!(r1.y, pt(50.0));
        assert_eq!(r1.height, pt(8.0));
        assert_eq!(out.content_size.height(), pt(58.0));
    }

    // -------------------------------------------------------------------------
    // Scenario 6: Pass 3 diagnostics (`UNBOUNDED_SIZE`, horizontal/vertical `OVERFLOW`, `MISSING_GLYPH`)
    // -------------------------------------------------------------------------

    #[test]
    fn solver_diagnostics_cover_unbounded_fr_all_overflow_causes_and_missing_glyphs() {
        let fonts = latin_fonts();
        let shaper = TextShaper::new(&fonts);
        let stacks = vec![vec!["Instrument Sans"]];
        let pad = edges(2.0, 4.0, 2.0, 4.0); // chrome = 8pt

        // (a) Fr column under AxisConstraint::Unbounded -> UNBOUNDED_SIZE, Fr -> 0pt,
        // no spurious OVERFLOW on Fr cells, while Pt-only cell overflow IS still reported!
        let word = "SuperLongUnbreakable";
        let (word_min, _) = measure_word_widths(&shaper, word);
        let unbounded_fr = make_table(
            vec![
                ValidatedTableColumnWidth::Auto,
                ValidatedTableColumnWidth::Fr(1.0),
            ],
            BoundTableBorders::default(),
            vec![make_row(
                BoundTableRowKind::Data,
                vec![make_cell(0, 1, "Auto", pad), make_cell(1, 1, word, pad)],
            )],
        );
        let out_a = solve_table(
            &unbounded_fr,
            &shaper,
            &stacks,
            BoxConstraints {
                width: AxisConstraint::Unbounded,
                height: AxisConstraint::Unbounded,
            },
            &default_meta(),
        );
        assert_eq!(out_a.diagnostics.len(), 1);
        assert_eq!(out_a.diagnostics[0].code, DiagnosticCode::UnboundedSize);
        assert_eq!(out_a.diagnostics[0].severity, Severity::Error);
        assert_eq!(
            out_a.diagnostics[0].message,
            "unbounded horizontal axis on table: fr columns require a bounded horizontal axis"
        );
        assert_eq!(
            out_a.table.col_ends[1].get() - out_a.table.col_starts[1].get(),
            0.0
        );

        // (a2) Unbounded Fr alongside an overflowing Pt-only cell still checks Pt-only cells!
        let unbounded_fr_plus_pt = make_table(
            vec![
                ValidatedTableColumnWidth::Pt(pt(20.0)),
                ValidatedTableColumnWidth::Fr(1.0),
            ],
            BoundTableBorders::default(),
            vec![make_row(
                BoundTableRowKind::Data,
                vec![make_cell(0, 1, word, pad), make_cell(1, 1, word, pad)],
            )],
        );
        let out_a2 = solve_table(
            &unbounded_fr_plus_pt,
            &shaper,
            &stacks,
            BoxConstraints {
                width: AxisConstraint::Unbounded,
                height: AxisConstraint::Unbounded,
            },
            &default_meta(),
        );
        assert_eq!(out_a2.diagnostics.len(), 2);
        let expected_pt_excess = (8.0 + word_min) - 20.0;
        assert_eq!(out_a2.diagnostics[0].code, DiagnosticCode::Overflow);
        assert_eq!(
            out_a2.diagnostics[0].message,
            format!(
                "horizontal overflow by +{}pt",
                crate::geometry::format_pt_f64(expected_pt_excess)
            )
        );
        assert_eq!(out_a2.diagnostics[1].code, DiagnosticCode::UnboundedSize);

        // (b) sum(min_w) > avail on Pt/Auto table.
        let sum_min_overflow = make_table(
            vec![
                ValidatedTableColumnWidth::Pt(pt(60.0)),
                ValidatedTableColumnWidth::Auto,
            ],
            BoundTableBorders::default(),
            vec![make_row(
                BoundTableRowKind::Data,
                vec![make_cell(0, 1, "A", pad), make_cell(1, 1, word, pad)],
            )],
        );
        let avail_b = 80.0_f64;
        let out_b = solve_table(
            &sum_min_overflow,
            &shaper,
            &stacks,
            BoxConstraints {
                width: AxisConstraint::Loose(pt(avail_b as f32)),
                height: AxisConstraint::Unbounded,
            },
            &default_meta(),
        );
        assert_eq!(out_b.diagnostics.len(), 1);
        let expected_b = 60.0 + (8.0 + word_min) - avail_b;
        assert_eq!(out_b.diagnostics[0].code, DiagnosticCode::Overflow);
        assert_eq!(
            out_b.diagnostics[0].message,
            format!(
                "horizontal overflow by +{}pt",
                crate::geometry::format_pt_f64(expected_b)
            )
        );

        // (b2) sum(min_w) > avail across multiple overflowing Fr columns reports full sum(min_w) - avail.
        let multi_fr_overflow = make_table(
            vec![
                ValidatedTableColumnWidth::Fr(1.0),
                ValidatedTableColumnWidth::Fr(1.0),
            ],
            BoundTableBorders::default(),
            vec![make_row(
                BoundTableRowKind::Data,
                vec![make_cell(0, 1, word, pad), make_cell(1, 1, word, pad)],
            )],
        );
        let avail_b2 = 100.0_f64;
        let expected_b2 = 2.0 * (8.0 + word_min) - avail_b2;
        assert!(expected_b2 > 8.0 + word_min - 50.0);
        let out_b2 = solve_table(
            &multi_fr_overflow,
            &shaper,
            &stacks,
            BoxConstraints {
                width: AxisConstraint::Loose(pt(avail_b2 as f32)),
                height: AxisConstraint::Unbounded,
            },
            &default_meta(),
        );
        assert_eq!(out_b2.diagnostics.len(), 1);
        assert_eq!(out_b2.diagnostics[0].code, DiagnosticCode::Overflow);
        assert_eq!(
            out_b2.diagnostics[0].message,
            format!(
                "horizontal overflow by +{}pt",
                crate::geometry::format_pt_f64(expected_b2)
            )
        );

        // (b3) sum(min_w) > avail on Pt + Auto + Fr where Pt + Auto already exceed avail includes Fr col_min.
        let (fr_ok_min, _) = measure_word_widths(&shaper, "Ok");
        let pt_auto_fr_overflow = make_table(
            vec![
                ValidatedTableColumnWidth::Pt(pt(60.0)),
                ValidatedTableColumnWidth::Auto,
                ValidatedTableColumnWidth::Fr(1.0),
            ],
            BoundTableBorders::default(),
            vec![make_row(
                BoundTableRowKind::Data,
                vec![
                    make_cell(0, 1, "A", pad),
                    make_cell(1, 1, word, pad),
                    make_cell(2, 1, "Ok", pad),
                ],
            )],
        );
        let avail_b3 = 80.0_f64;
        let expected_b3 = 60.0 + (8.0 + word_min) + (8.0 + fr_ok_min) - avail_b3;
        let out_b3 = solve_table(
            &pt_auto_fr_overflow,
            &shaper,
            &stacks,
            BoxConstraints {
                width: AxisConstraint::Loose(pt(avail_b3 as f32)),
                height: AxisConstraint::Unbounded,
            },
            &default_meta(),
        );
        assert_eq!(out_b3.diagnostics.len(), 1);
        assert_eq!(out_b3.diagnostics[0].code, DiagnosticCode::Overflow);
        assert_eq!(
            out_b3.diagnostics[0].message,
            format!(
                "horizontal overflow by +{}pt",
                crate::geometry::format_pt_f64(
                    f64::from(out_b3.content_size.width().get())
                        - f64::from(out_b3.size.width().get())
                )
            )
        );
        approx_eq(
            out_b3.content_size.width().get() - out_b3.size.width().get(),
            expected_b3 as f32,
            1e-3,
        );

        // (c) fixed Pt column narrower than unbreakable word min_w (even when table fits avail).
        let narrow_pt = make_table(
            vec![ValidatedTableColumnWidth::Pt(pt(30.0))],
            BoundTableBorders::default(),
            vec![make_row(
                BoundTableRowKind::Data,
                vec![make_cell(0, 1, word, pad)],
            )],
        );
        let out_c = solve_table(
            &narrow_pt,
            &shaper,
            &stacks,
            BoxConstraints {
                width: AxisConstraint::Loose(pt(300.0)),
                height: AxisConstraint::Unbounded,
            },
            &default_meta(),
        );
        assert_eq!(out_c.diagnostics.len(), 1);
        let expected_c = (8.0 + word_min) - 30.0;
        assert_eq!(
            out_c.diagnostics[0].message,
            format!(
                "horizontal overflow by +{}pt",
                crate::geometry::format_pt_f64(expected_c)
            )
        );

        // (d) colSpan > 1 over only Pt/Fr columns narrower than span min_w.
        let narrow_span = make_table(
            vec![
                ValidatedTableColumnWidth::Pt(pt(25.0)),
                ValidatedTableColumnWidth::Fr(1.0),
            ],
            BoundTableBorders::default(),
            vec![make_row(
                BoundTableRowKind::Data,
                vec![make_cell(0, 2, word, pad)],
            )],
        );
        let avail_d = 50.0_f64;
        assert!(8.0 + word_min > avail_d);
        let out_d = solve_table(
            &narrow_span,
            &shaper,
            &stacks,
            BoxConstraints {
                width: AxisConstraint::Loose(pt(avail_d as f32)),
                height: AxisConstraint::Unbounded,
            },
            &default_meta(),
        );
        assert_eq!(out_d.diagnostics.len(), 1);
        let expected_d = (8.0 + word_min) - avail_d;
        assert_eq!(
            out_d.diagnostics[0].message,
            format!(
                "horizontal overflow by +{}pt",
                crate::geometry::format_pt_f64(expected_d)
            )
        );

        // (e) squeezed Fr column narrower than its col_min.
        let squeezed_fr = make_table(
            vec![
                ValidatedTableColumnWidth::Fr(1.0),
                ValidatedTableColumnWidth::Fr(1.0),
            ],
            BoundTableBorders::default(),
            vec![make_row(
                BoundTableRowKind::Data,
                vec![make_cell(0, 1, word, pad), make_cell(1, 1, "Ok", pad)],
            )],
        );
        let fr_col_target = (8.0 + word_min) - 15.0;
        let avail_e = 2.0 * fr_col_target;
        let out_e = solve_table(
            &squeezed_fr,
            &shaper,
            &stacks,
            BoxConstraints {
                width: AxisConstraint::Loose(pt(avail_e as f32)),
                height: AxisConstraint::Unbounded,
            },
            &default_meta(),
        );
        assert_eq!(out_e.diagnostics.len(), 1);
        assert_eq!(out_e.diagnostics[0].message, "horizontal overflow by +15pt");

        // (f) vertical OVERFLOW when total height (rows + collapsed borders) exceeds bounded vertical height.
        let tall_table = make_table(
            vec![ValidatedTableColumnWidth::Pt(pt(80.0))],
            BoundTableBorders {
                top_rule: Some(solid_border(2.0, 1)),
                row_rule: Some(solid_border(1.0, 2)),
                bottom_rule: Some(double_border(0.5, 1.0, 3)), // 2.0pt
                ..BoundTableBorders::default()
            },
            vec![
                make_row(BoundTableRowKind::Data, vec![make_cell(0, 1, "Row 1", pad)]), // 2+14+2 = 18
                make_row(BoundTableRowKind::Data, vec![make_cell(0, 1, "Row 2", pad)]), // 18
            ],
        );
        // Total height = 2 + 18 + 1 + 18 + 2 = 41pt; bound to 30pt -> +11.0pt vertical overflow!
        let out_f = solve_table(
            &tall_table,
            &shaper,
            &stacks,
            BoxConstraints {
                width: AxisConstraint::Loose(pt(200.0)),
                height: AxisConstraint::Loose(pt(30.0)),
            },
            &default_meta(),
        );
        assert_eq!(out_f.diagnostics.len(), 1);
        assert_eq!(out_f.diagnostics[0].code, DiagnosticCode::Overflow);
        assert_eq!(out_f.diagnostics[0].message, "vertical overflow by +11pt");
        assert_eq!(out_f.content_size.height(), pt(41.0));
        assert_eq!(out_f.size.height(), pt(30.0));

        // Tight vertical height clamps outer size to Tight bound while still emitting exact overflow.
        let out_f_tight = solve_table(
            &tall_table,
            &shaper,
            &stacks,
            BoxConstraints {
                width: AxisConstraint::Loose(pt(200.0)),
                height: AxisConstraint::Tight(pt(30.0)),
            },
            &default_meta(),
        );
        assert_eq!(out_f_tight.size.height(), pt(30.0));
        assert_eq!(
            out_f_tight.diagnostics[0].message,
            "vertical overflow by +11pt"
        );

        // (g) unmapped codepoints across multiple cells -> ONE deduplicated MISSING_GLYPH in row-major order.
        let missing_table = make_table(
            vec![
                ValidatedTableColumnWidth::Auto,
                ValidatedTableColumnWidth::Auto,
            ],
            BoundTableBorders::default(),
            vec![
                make_row(
                    BoundTableRowKind::Header,
                    vec![
                        make_cell(0, 1, "中", pad), // U+4E2D
                        make_cell(1, 1, "文", pad), // U+6587
                    ],
                ),
                make_row(
                    BoundTableRowKind::Data,
                    vec![
                        make_cell(0, 1, "中测", pad), // U+4E2D dup, U+6D4B new
                        make_cell(1, 1, "试文", pad), // U+8BD5 new, U+6587 dup
                    ],
                ),
            ],
        );
        let out_g = solve_table(
            &missing_table,
            &shaper,
            &stacks,
            BoxConstraints {
                width: AxisConstraint::Loose(pt(300.0)),
                height: AxisConstraint::Unbounded,
            },
            &default_meta(),
        );
        assert_eq!(out_g.diagnostics.len(), 1);
        assert_eq!(out_g.diagnostics[0].code, DiagnosticCode::MissingGlyph);
        assert_eq!(
            out_g.diagnostics[0].message,
            "missing glyphs: U+4E2D, U+6587, U+6D4B, U+8BD5"
        );
        assert_eq!(out_g.diagnostics[0].page, NonZeroU32::new(1));
        assert_eq!(out_g.diagnostics[0].page_id.as_deref(), Some("p1"));
        assert_eq!(out_g.diagnostics[0].node_id, Some(NodeId::new(7)));
        assert_eq!(
            out_g.diagnostics[0].ast_path.as_deref(),
            Some("pages[0].root")
        );
        assert_eq!(out_g.diagnostics[0].label.as_deref(), Some("fin-table"));

        // (g2) > 8 unique missing codepoints across multiple cells truncate deterministically in row-major order.
        let many_missing = make_table(
            vec![
                ValidatedTableColumnWidth::Auto,
                ValidatedTableColumnWidth::Auto,
            ],
            BoundTableBorders::default(),
            vec![
                make_row(
                    BoundTableRowKind::Header,
                    vec![
                        make_cell(0, 1, "\u{4E00}\u{4E01}\u{4E02}", pad),
                        make_cell(1, 1, "\u{4E03}\u{4E04}\u{4E05}", pad),
                    ],
                ),
                make_row(
                    BoundTableRowKind::Data,
                    vec![
                        make_cell(0, 1, "\u{4E06}\u{4E07}\u{4E00}", pad),
                        make_cell(1, 1, "\u{4E08}\u{4E09}\u{4E05}", pad),
                    ],
                ),
            ],
        );
        let out_g2 = solve_table(
            &many_missing,
            &shaper,
            &stacks,
            BoxConstraints {
                width: AxisConstraint::Loose(pt(300.0)),
                height: AxisConstraint::Unbounded,
            },
            &default_meta(),
        );
        assert_eq!(out_g2.diagnostics.len(), 1);
        assert_eq!(out_g2.diagnostics[0].code, DiagnosticCode::MissingGlyph);
        assert_eq!(
            out_g2.diagnostics[0].message,
            "missing 10 unique glyphs: U+4E00, U+4E01, U+4E02, U+4E03, U+4E04, U+4E05, U+4E06, U+4E07 (+2 more)"
        );

        // (h) Fixed Pt column narrower than horizontal padding + indent on an empty cell emits exact OVERFLOW.
        let mut indented_empty = make_cell(0, 1, "", pad); // padding L+R = 8pt
        indented_empty.indent = pt(10.0); // chrome = 18pt
        let narrow_chrome = make_table(
            vec![ValidatedTableColumnWidth::Pt(pt(12.0))],
            BoundTableBorders::default(),
            vec![make_row(BoundTableRowKind::Data, vec![indented_empty])],
        );
        let out_h = solve_table(
            &narrow_chrome,
            &shaper,
            &stacks,
            BoxConstraints {
                width: AxisConstraint::Loose(pt(200.0)),
                height: AxisConstraint::Unbounded,
            },
            &default_meta(),
        );
        assert_eq!(out_h.diagnostics.len(), 1);
        assert_eq!(out_h.diagnostics[0].code, DiagnosticCode::Overflow);
        assert_eq!(out_h.diagnostics[0].message, "horizontal overflow by +6pt");

        // (i) Unbounded Fr suppresses OVERFLOW on colSpan > 1 spanning Fr while checking Pt-only colSpan > 1.
        let unbounded_spans = make_table(
            vec![
                ValidatedTableColumnWidth::Pt(pt(10.0)),
                ValidatedTableColumnWidth::Pt(pt(10.0)),
                ValidatedTableColumnWidth::Fr(1.0),
            ],
            BoundTableBorders::default(),
            vec![
                make_row(
                    BoundTableRowKind::Data,
                    vec![make_cell(0, 1, "A", pad), make_cell(1, 2, word, pad)],
                ),
                make_row(
                    BoundTableRowKind::Data,
                    vec![make_cell(0, 2, word, pad), make_cell(2, 1, word, pad)],
                ),
            ],
        );
        let out_i = solve_table(
            &unbounded_spans,
            &shaper,
            &stacks,
            BoxConstraints {
                width: AxisConstraint::Unbounded,
                height: AxisConstraint::Unbounded,
            },
            &default_meta(),
        );
        assert_eq!(out_i.diagnostics.len(), 2);
        // Only the Pt+Pt colSpan=2 (combined 20pt) triggers horizontal overflow; Fr-containing cells are suppressed.
        assert_eq!(out_i.diagnostics[0].code, DiagnosticCode::Overflow);
        assert_eq!(
            out_i.diagnostics[0].message,
            format!(
                "horizontal overflow by +{}pt",
                crate::geometry::format_pt_f64(8.0 + word_min - 20.0)
            )
        );
        assert_eq!(out_i.diagnostics[1].code, DiagnosticCode::UnboundedSize);
    }

    #[test]
    fn solver_zero_initial_colspan_double_colrule_irrational_fr_and_full_three_pass_pipeline() {
        let fonts = latin_fonts();
        let shaper = TextShaper::new(&fonts);
        let stacks = vec![vec!["Instrument Sans"], vec!["JetBrains Mono"]];
        let zero_pad = edges(0.0, 0.0, 0.0, 0.0);

        // 1. Zero-initial Auto columns split colSpan deficit equally, accounting for Double colRule (`2*0.5 + 2.0 = 3.0pt`).
        let span_text = "EqualSplitAcrossZeroAutos";
        let (_, max_span) = measure_word_widths(&shaper, span_text);
        let double_col_rule = double_border(0.5, 2.0, 5); // thickness = 3.0pt
        let zero_auto_table = make_table(
            vec![
                ValidatedTableColumnWidth::Auto,
                ValidatedTableColumnWidth::Auto,
            ],
            BoundTableBorders {
                col_rule: Some(double_col_rule),
                ..BoundTableBorders::default()
            },
            vec![make_row(
                BoundTableRowKind::Header,
                vec![make_cell(0, 2, span_text, zero_pad)],
            )],
        );
        let out_zero = solve_table(
            &zero_auto_table,
            &shaper,
            &stacks,
            BoxConstraints {
                width: AxisConstraint::Unbounded,
                height: AxisConstraint::Unbounded,
            },
            &default_meta(),
        );
        assert!(out_zero.diagnostics.is_empty());
        let expected_each = (max_span - 3.0) * 0.5;
        approx_eq(out_zero.table.col_ends[0].get(), expected_each as f32, 1e-3);
        approx_eq(
            out_zero.table.col_starts[1].get() - out_zero.table.col_ends[0].get(),
            3.0,
            1e-4,
        );
        approx_eq(
            out_zero.table.col_ends[1].get() - out_zero.table.col_starts[1].get(),
            expected_each as f32,
            1e-3,
        );
        approx_eq(
            out_zero.table.tracks_total_width.get(),
            max_span as f32,
            1e-3,
        );
        // Header spans both columns -> zero vertical rule segments emitted.
        assert!(out_zero.table.vertical_rules.is_empty());

        // 2. Irrational Fr weights (`Fr(3)` + `Fr(4)` with `Auto` slack) produce ZERO spurious `+0.0pt` overflow.
        let pad = edges(2.0, 4.0, 2.0, 4.0);
        let (fr3_min_t, _) = measure_word_widths(&shaper, "TokenRatioCheck");
        let (auto_min_t, auto_max_t) =
            measure_word_widths(&shaper, "Auto Label With Multiple Words");
        let fr3_min = 8.0 + fr3_min_t;
        let auto_min = 8.0 + auto_min_t;
        let auto_max = 8.0 + auto_max_t;
        let fr_min_pool = 7.0 * (fr3_min / 3.0);
        let avail_irr = auto_min + (auto_max - auto_min) * 0.4 + fr_min_pool;
        let irr_table = make_table(
            vec![
                ValidatedTableColumnWidth::Auto,
                ValidatedTableColumnWidth::Fr(3.0),
                ValidatedTableColumnWidth::Fr(4.0),
            ],
            BoundTableBorders::default(),
            vec![make_row(
                BoundTableRowKind::Data,
                vec![
                    make_cell(0, 1, "Auto Label With Multiple Words", pad),
                    make_cell(1, 1, "TokenRatioCheck", pad),
                    make_cell(2, 1, "X", pad),
                ],
            )],
        );
        let out_irr = solve_table(
            &irr_table,
            &shaper,
            &stacks,
            BoxConstraints {
                width: AxisConstraint::Loose(pt(avail_irr as f32)),
                height: AxisConstraint::Unbounded,
            },
            &default_meta(),
        );
        assert!(
            out_irr.diagnostics.is_empty(),
            "expected zero false f64 round-off overflow, got: {:?}",
            out_irr.diagnostics
        );

        // 3. Full 3-pass pipeline test: JSON -> validate -> bind -> solve with real f10-fonts & `tnum`.
        let theme_id = ThemeId::new_unchecked("corp".to_owned());
        let style_id = TableStyleId::new_unchecked("earnings".to_owned());
        let ink = Rgba {
            r: 0x11,
            g: 0x18,
            b: 0x27,
            a: 0xff,
        };
        let mut colors = IndexMap::new();
        colors.insert(ColorId::new_unchecked("ink".to_owned()), ink);
        colors.insert(
            ColorId::new_unchecked("tint".to_owned()),
            Rgba {
                r: 0xf3,
                g: 0xf4,
                b: 0xf6,
                a: 0xff,
            },
        );
        let mut v_fonts = IndexMap::new();
        v_fonts.insert(
            FontRoleId::new_unchecked("sans".to_owned()),
            vec!["Instrument Sans".to_owned()],
        );
        let mut b_fonts = IndexMap::new();
        b_fonts.insert(
            FontRoleId::new_unchecked("sans".to_owned()),
            FontStackId::new(0),
        );
        let mut v_ts = IndexMap::new();
        let mut b_ts = IndexMap::new();
        v_ts.insert(
            TextStyleId::new_unchecked("body".to_owned()),
            ValidatedTextStyle {
                font_role: FontRoleId::new_unchecked("sans".to_owned()),
                size: Pt::positive("s", 10.0).unwrap(),
                weight: 400,
                italic: false,
                leading: Pt::positive("l", 14.0).unwrap(),
                letter_spacing: Pt::ZERO,
                color: ColorSpec::Token(ColorId::new_unchecked("ink".to_owned())),
                strong_weight: None,
                strong_color: None,
                link_color: None,
                link_underline: false,
                tnum: true,
            },
        );
        b_ts.insert(
            TextStyleId::new_unchecked("body".to_owned()),
            BoundTextStyle {
                font_stack: FontStackId::new(0),
                size: Pt::positive("s", 10.0).unwrap(),
                weight: 400,
                italic: false,
                leading: Pt::positive("l", 14.0).unwrap(),
                letter_spacing: Pt::ZERO,
                color: ink,
                strong_weight: None,
                strong_color: None,
                link_color: None,
                link_underline: false,
                tnum: true,
            },
        );
        let mut v_theme = ValidatedTheme {
            colors: colors.clone(),
            fonts: v_fonts,
            text_styles: v_ts,
            table_styles: IndexMap::new(),
            chart: None,
        };
        let mut b_theme = BoundTheme {
            colors,
            fonts: b_fonts,
            text_styles: b_ts,
            table_styles: IndexMap::new(),
            chart: None,
        };
        let ts_spec: TableStyleSpec = serde_json::from_value(json!({
            "cellPadding": { "top": 4.0, "right": 6.0, "bottom": 4.0, "left": 6.0 },
            "textStyle": "body",
            "stripeFill": { "type": "solid", "color": "tint" },
            "topRule": { "type": "solid", "weight": 1.0, "color": "ink" },
            "headerBottom": { "type": "solid", "weight": 0.75, "color": "ink" },
            "bottomRule": { "type": "double", "weight": 0.5, "gap": 1.0, "color": "ink" }
        }))
        .unwrap();
        let v_tstyle = validate_table_style(
            &ts_spec,
            &theme_id,
            &v_theme,
            "themes[\"corp\"].tableStyles[\"earnings\"]",
        )
        .unwrap();
        let b_tstyle = bind_table_style(&v_tstyle, &theme_id, &b_theme, &style_id).unwrap();
        v_theme.table_styles.insert(style_id.clone(), v_tstyle);
        b_theme.table_styles.insert(style_id, b_tstyle);

        let tbl_spec: TableSpec = serde_json::from_value(json!({
            "tableStyle": "earnings",
            "columns": [
                { "width": { "type": "auto" } },
                { "width": { "type": "fr", "weight": 1.0 }, "align": "end" }
            ],
            "headers": [{
                "cells": [
                    { "runs": [{ "type": "text", "text": "Metric" }] },
                    { "runs": [{ "type": "text", "text": "FY25" }] }
                ]
            }],
            "rows": [
                {
                    "cells": [
                        { "runs": [{ "type": "text", "text": "Revenue" }] },
                        { "runs": [{ "type": "text", "text": "1,111.0" }] }
                    ]
                },
                {
                    "cells": [
                        { "runs": [{ "type": "text", "text": "EBITDA" }] },
                        { "runs": [{ "type": "text", "text": "8,888.0" }] }
                    ]
                }
            ]
        }))
        .unwrap();
        let pages_map: IndexMap<PageId, usize> = IndexMap::new();
        let mut seen_spans = indexmap::IndexSet::new();
        let mut span_registry = crate::compiler::ingest::PageSpanRegistry {
            page: std::num::NonZeroU32::MIN,
            seen: &mut seen_spans,
        };
        let (_, v_tbl) = validate_table(
            &tbl_spec,
            "pages[0].root",
            &theme_id,
            &v_theme,
            &pages_map,
            &mut span_registry,
        )
        .unwrap();
        let bound_pages = vec![BoundPage {
            id: None,
            size: Size::new(pt(612.0), pt(792.0)).unwrap(),
            fill: None,
            page_number: "1".to_owned(),
            bookmark: None,
            active_theme: theme_id.clone(),
            root: None,
            node_by_element_id: IndexMap::new(),
            spans: Vec::new(),
            span_by_id: IndexMap::new(),
        }];
        let pctx = PageNumberContext {
            page_number: "1",
            total_pages: "1",
            pages: &bound_pages,
        };
        let mut out_spans = Vec::new();
        let mut span_collector = crate::compiler::bind::table::SpanCollector {
            node_id: crate::id::NodeId::new(0),
            out: &mut out_spans,
        };
        let b_tbl = bind_table(
            v_tbl,
            &theme_id,
            &b_theme,
            PathNode::Root("pages[0].root"),
            &pctx,
            &mut span_collector,
        )
        .unwrap();
        let solved = solve_table(
            &b_tbl,
            &shaper,
            &stacks,
            BoxConstraints {
                width: AxisConstraint::Tight(pt(240.0)),
                height: AxisConstraint::Loose(pt(200.0)),
            },
            &default_meta(),
        );
        assert!(solved.diagnostics.is_empty());
        assert_eq!(solved.size.width(), pt(240.0));
        assert_eq!(solved.table.tracks_total_width, pt(240.0));
        assert_eq!(solved.table.horizontal_rules.len(), 3);
        // Tabular numerals (`tnum: true`) give identical advance width for "1,111.0" and "8,888.0"!
        assert_eq!(
            solved.table.rows[1].cells[1].paragraph.width,
            solved.table.rows[2].cells[1].paragraph.width
        );
        // Total height = 1.0 (top) + 22 (h0) + 0.75 (hb) + 22 (r0) + 22 (r1) + 2.0 (double bottom) = 69.75pt!
        assert_eq!(solved.content_size.height(), pt(69.75));
        assert_eq!(solved.size.height(), pt(69.75));
    }
}
