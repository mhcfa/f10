//! Closed-form single-pass 2D `grid` layout solver (`pt` -> `fr` columns, `auto` -> `pt`/`fr` rows).

use std::collections::BTreeMap;

use indexmap::IndexMap;
use indexmap::map::Entry;

use crate::compiler::bind::{BoundIndexedNode, BoundNode};
use crate::compiler::ingest::{
    ValidatedColumnTrack, ValidatedGrid, ValidatedGridItems, ValidatedRowTrack,
};
use crate::compiler::layout::solver::{
    Axis, CrossRuleDeferral, MeasuredNode, MeasuredNodeKind, PageSolver, PositionedChild,
    UnboundedAxis, UnboundedNodeKind, align_offset, displayed_overflow_excess, pt_add_coord,
    pt_sub_non_neg, rule_main_axis, size_non_neg, stretch_axis_constraint,
    stretch_deferred_cross_rule, stretch_direct_child_box,
};
use crate::compiler::layout::{
    AxisConstraint, BoxConstraints, LaidOutGrid, LaidOutGridItemPlacement, LaidOutGridRows,
};
use crate::diagnostic::DiagnosticCode;
use crate::geometry::Pt;
use crate::id::NodeId;
use crate::spec::Align;

#[derive(Debug, Clone, Copy)]
enum Placement {
    Placed {
        col: usize,
        col_u32: u32,
        row: u32,
        col_span: u32,
        row_span: u32,
    },
    OutOfBounds,
}

struct TrackEdges {
    starts: Vec<Pt>,
    ends: Vec<Pt>,
    total: Pt,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AxisFrPresence {
    HasFr,
    NoFr,
}

struct AutoRowMeasured {
    child_idx: usize,
    node_id: NodeId,
    col_u32: u32,
    row: u32,
    col_span: u32,
    cell_x: Pt,
    cell_w: Pt,
    measured: MeasuredNode,
    cross_rule: CrossRuleDeferral,
}

struct AutoRowItemInput {
    child_idx: usize,
    node_id: NodeId,
    col: usize,
    col_u32: u32,
    row: u32,
    col_span: u32,
}

struct GridRowSolveInput<'a> {
    node: &'a BoundIndexedNode,
    grid: &'a ValidatedGrid,
    height_c: AxisConstraint,
    col_edges: &'a TrackEdges,
    placements: &'a [(NodeId, Placement)],
}

struct MeasuredGridItem {
    measured: MeasuredNode,
    dx: Pt,
    dy: Pt,
    placement: LaidOutGridItemPlacement,
}

impl PageSolver<'_> {
    pub(super) fn measure_grid(
        &mut self,
        node: &BoundIndexedNode,
        grid: &ValidatedGrid,
        constraints: BoxConstraints,
    ) -> MeasuredNode {
        // Phase 1: placement & occupancy diagnostics run before track measurement.
        let placements = self.resolve_grid_placements(grid);

        // Phase 2: solve columns (`pt` -> `fr`) in one algebraic step.
        let (col_edges, outer_w) = self.solve_grid_columns(node, grid, constraints.width);
        let tracks_total_w = col_edges.total;
        let col_widths: Vec<Pt> = (0..col_edges.starts.len())
            .map(|idx| span_rect_1d(&col_edges, idx, 1).1)
            .collect();

        // Phase 3: solve rows (`auto` -> `pt`/`fr`) and measure placed children.
        let mut slots: Vec<Option<MeasuredGridItem>> =
            (0..placements.len()).map(|_| None).collect();
        let row_input = GridRowSolveInput {
            node,
            grid,
            height_c: constraints.height,
            col_edges: &col_edges,
            placements: &placements,
        };
        let (tracks_total_h, outer_h, resolved_rows) = match &grid.rows {
            Some(row_tracks) => self.solve_explicit_grid_rows(&row_input, row_tracks, &mut slots),
            None => self.solve_implicit_grid_rows(&row_input, &mut slots),
        };

        // Phase 4: error-recovery measurement & (0, 0) placement for OOB children.
        let fallback_constraints = BoxConstraints {
            width: constraints
                .width
                .max_bound()
                .map_or(AxisConstraint::Unbounded, AxisConstraint::Loose),
            height: constraints
                .height
                .max_bound()
                .map_or(AxisConstraint::Unbounded, AxisConstraint::Loose),
        };
        for (child_idx, &(node_id, placement)) in placements.iter().enumerate() {
            match placement {
                Placement::OutOfBounds => {
                    let measured = self.measure_node(node_id, fallback_constraints);
                    if let Some(slot) = slots.get_mut(child_idx) {
                        *slot = Some(MeasuredGridItem {
                            measured,
                            dx: Pt::ZERO,
                            dy: Pt::ZERO,
                            placement: LaidOutGridItemPlacement::OutOfBounds,
                        });
                    }
                }
                Placement::Placed { .. } => {}
            }
        }

        // Phase 5: assemble positioned children, resolved grid metadata, and compute content_size.
        let mut content_w = tracks_total_w;
        let mut content_h = tracks_total_h;
        let mut positioned = Vec::with_capacity(slots.len());
        let mut item_placements = Vec::with_capacity(slots.len());
        for item in slots.into_iter().flatten() {
            match item.placement {
                LaidOutGridItemPlacement::Placed { .. } => {
                    content_w =
                        content_w.max(pt_add_coord(item.dx, item.measured.content_size.width()));
                    content_h =
                        content_h.max(pt_add_coord(item.dy, item.measured.content_size.height()));
                }
                LaidOutGridItemPlacement::OutOfBounds => {}
            }
            item_placements.push(item.placement);
            positioned.push(PositionedChild {
                dx: item.dx,
                dy: item.dy,
                node: item.measured,
            });
        }

        MeasuredNode {
            id: node.id,
            size: size_non_neg(outer_w, outer_h),
            content_size: size_non_neg(content_w, content_h),
            kind: MeasuredNodeKind::Grid {
                grid: LaidOutGrid {
                    col_widths,
                    rows: resolved_rows,
                    item_placements,
                },
                children: positioned,
            },
        }
    }

    fn resolve_grid_placements(&mut self, grid: &ValidatedGrid) -> Vec<(NodeId, Placement)> {
        let col_count = grid.columns.len();
        let col_count_u64 = col_count as u64;
        let row_count_u64 = grid.rows.as_ref().map(|rows| rows.len() as u64);

        match &grid.items {
            ValidatedGridItems::Pinned(items) => {
                let mut occupied: IndexMap<(u32, u32), usize> = IndexMap::new();
                let mut out = Vec::with_capacity(items.len());
                for (idx, item) in items.iter().enumerate() {
                    let col_end = u64::from(item.col) + u64::from(item.col_span.get());
                    let col_oob = col_end > col_count_u64;
                    let row_end = u64::from(item.row) + u64::from(item.row_span.get());
                    let row_oob_count = row_count_u64.filter(|&rc| row_end > rc);

                    let oob_message = match (col_oob, row_oob_count) {
                        (true, Some(rc)) => Some(format!(
                            "grid item at row {} col {} (span {}x{}) exceeds {} rows and {} columns",
                            item.row, item.col, item.row_span, item.col_span, rc, col_count
                        )),
                        (true, None) => Some(format!(
                            "grid item at col {} (colSpan {}) exceeds {} columns",
                            item.col, item.col_span, col_count
                        )),
                        (false, Some(rc)) => Some(format!(
                            "grid item at row {} (rowSpan {}) exceeds {} rows",
                            item.row, item.row_span, rc
                        )),
                        (false, None) => None,
                    };
                    if let Some(message) = oob_message {
                        if let Some(child_node) = self.doc.node(item.node) {
                            self.emit_diagnostic(
                                child_node,
                                DiagnosticCode::GridOutOfBounds,
                                message,
                            );
                        }
                        out.push((item.node, Placement::OutOfBounds));
                        continue;
                    }

                    let mut first_collision: Option<(u32, u32, usize)> = None;
                    for dr in 0..item.row_span.get() {
                        let Some(r) = item.row.checked_add(dr) else {
                            break;
                        };
                        for dc in 0..item.col_span.get() {
                            let Some(c) = item.col.checked_add(dc) else {
                                break;
                            };
                            match occupied.entry((r, c)) {
                                Entry::Occupied(entry) => {
                                    if first_collision.is_none() {
                                        first_collision = Some((r, c, *entry.get()));
                                    }
                                }
                                Entry::Vacant(entry) => {
                                    entry.insert(idx);
                                }
                            }
                        }
                    }

                    if let Some((r, c, owner)) = first_collision
                        && let Some(child_node) = self.doc.node(item.node)
                    {
                        self.emit_diagnostic(
                            child_node,
                            DiagnosticCode::GridCollision,
                            format!(
                                "grid item collides at cell (col={c}, row={r}) with children[{owner}]"
                            ),
                        );
                    }

                    if let Ok(col_usize) = usize::try_from(item.col) {
                        out.push((
                            item.node,
                            Placement::Placed {
                                col: col_usize,
                                col_u32: item.col,
                                row: item.row,
                                col_span: item.col_span.get(),
                                row_span: item.row_span.get(),
                            },
                        ));
                    } else {
                        out.push((item.node, Placement::OutOfBounds));
                    }
                }
                out
            }
            ValidatedGridItems::Auto(items) => {
                let mut cur_row: u64 = 0;
                let mut cur_col: u64 = 0;
                let mut out = Vec::with_capacity(items.len());
                for item in items {
                    let span_u64 = u64::from(item.col_span.get());
                    if span_u64 > col_count_u64 {
                        if let Some(child_node) = self.doc.node(item.node) {
                            self.emit_diagnostic(
                                child_node,
                                DiagnosticCode::GridOutOfBounds,
                                format!(
                                    "grid item colSpan ({}) exceeds {} columns",
                                    item.col_span, col_count
                                ),
                            );
                        }
                        out.push((item.node, Placement::OutOfBounds));
                        continue;
                    }

                    if cur_col + span_u64 > col_count_u64 {
                        cur_row += 1;
                        cur_col = 0;
                    }

                    if let Some(rc) = row_count_u64
                        && cur_row >= rc
                    {
                        if let Some(child_node) = self.doc.node(item.node) {
                            self.emit_diagnostic(
                                child_node,
                                DiagnosticCode::GridOutOfBounds,
                                format!(
                                    "grid item wrapped to row {cur_row} exceeding {rc} explicit rows"
                                ),
                            );
                        }
                        cur_col += span_u64;
                        out.push((item.node, Placement::OutOfBounds));
                        continue;
                    }

                    if let (Ok(col_usize), Ok(col_u32), Ok(row_u32)) = (
                        usize::try_from(cur_col),
                        u32::try_from(cur_col),
                        u32::try_from(cur_row),
                    ) {
                        out.push((
                            item.node,
                            Placement::Placed {
                                col: col_usize,
                                col_u32,
                                row: row_u32,
                                col_span: item.col_span.get(),
                                row_span: 1,
                            },
                        ));
                    } else {
                        out.push((item.node, Placement::OutOfBounds));
                    }
                    cur_col += span_u64;
                }
                out
            }
        }
    }

    fn solve_grid_columns(
        &mut self,
        node: &BoundIndexedNode,
        grid: &ValidatedGrid,
        width_c: AxisConstraint,
    ) -> (TrackEdges, Pt) {
        let col_fr_presence = if grid
            .columns
            .iter()
            .copied()
            .any(ValidatedColumnTrack::is_flexible)
        {
            AxisFrPresence::HasFr
        } else {
            AxisFrPresence::NoFr
        };
        let col_gap_count = grid.columns.len().saturating_sub(1);
        let total_col_gap_f64 = f64::from(grid.col_gap.get()) * (col_gap_count as f64);
        let pt_col_sum_f64: f64 = grid
            .columns
            .iter()
            .map(|track| match track {
                ValidatedColumnTrack::Pt(pt) => f64::from(pt.get()),
                ValidatedColumnTrack::Fr(_) => 0.0,
            })
            .sum();
        let known_col_sum_f64 = pt_col_sum_f64 + total_col_gap_f64;
        let total_col_weight_f64: f64 = grid
            .columns
            .iter()
            .map(|track| match track {
                ValidatedColumnTrack::Pt(_) => 0.0,
                ValidatedColumnTrack::Fr(weight) => f64::from(*weight),
            })
            .sum();

        let mut col_overflow: Option<(Pt, f64)> = None;
        let col_remaining_f64 = match width_c {
            AxisConstraint::Unbounded => {
                match col_fr_presence {
                    AxisFrPresence::HasFr => {
                        self.emit_unbounded(
                            node,
                            UnboundedAxis::Horizontal,
                            UnboundedNodeKind::Grid,
                            "fr columns require a bounded horizontal axis",
                        );
                    }
                    AxisFrPresence::NoFr => {}
                }
                0.0_f64
            }
            AxisConstraint::Tight(max_w) | AxisConstraint::Loose(max_w) => {
                let max_w_f64 = f64::from(max_w.get());
                if known_col_sum_f64 > max_w_f64 {
                    col_overflow = Some((max_w, known_col_sum_f64 - max_w_f64));
                    0.0_f64
                } else {
                    max_w_f64 - known_col_sum_f64
                }
            }
        };

        let col_sizes_f64: Vec<f64> = grid
            .columns
            .iter()
            .map(|track| match track {
                ValidatedColumnTrack::Pt(pt) => f64::from(pt.get()),
                ValidatedColumnTrack::Fr(weight) => {
                    if total_col_weight_f64 > 0.0 {
                        col_remaining_f64 * (f64::from(*weight) / total_col_weight_f64)
                    } else {
                        0.0
                    }
                }
            })
            .collect();

        let col_edges = build_track_edges(&col_sizes_f64, grid.col_gap);
        if let Some((max_w, raw_excess)) = col_overflow {
            self.emit_overflow(
                node,
                Axis::Horizontal,
                displayed_overflow_excess(col_edges.total, max_w, raw_excess),
            );
        }
        let outer_w = resolve_outer_axis_size(width_c, col_fr_presence, col_edges.total);
        (col_edges, outer_w)
    }

    fn solve_explicit_grid_rows(
        &mut self,
        input: &GridRowSolveInput<'_>,
        row_tracks: &[ValidatedRowTrack],
        slots: &mut [Option<MeasuredGridItem>],
    ) -> (Pt, Pt, LaidOutGridRows) {
        let GridRowSolveInput {
            node,
            grid,
            height_c,
            col_edges,
            placements,
        } = *input;
        let row_fr_presence = if row_tracks
            .iter()
            .copied()
            .any(ValidatedRowTrack::is_flexible)
        {
            AxisFrPresence::HasFr
        } else {
            AxisFrPresence::NoFr
        };
        match (row_fr_presence, height_c) {
            (AxisFrPresence::HasFr, AxisConstraint::Unbounded) => {
                self.emit_unbounded(
                    node,
                    UnboundedAxis::Vertical,
                    UnboundedNodeKind::Grid,
                    "fr rows require a bounded vertical axis",
                );
            }
            (
                AxisFrPresence::NoFr,
                AxisConstraint::Tight(_) | AxisConstraint::Loose(_) | AxisConstraint::Unbounded,
            )
            | (AxisFrPresence::HasFr, AxisConstraint::Tight(_) | AxisConstraint::Loose(_)) => {}
        }

        // Measure items in `Auto` rows first (all have `row_span == 1`).
        let mut auto_row_heights: Vec<Pt> = vec![Pt::ZERO; row_tracks.len()];
        let mut auto_items: Vec<AutoRowMeasured> = Vec::new();
        for (child_idx, &(node_id, placement)) in placements.iter().enumerate() {
            let (col, col_u32, row, col_span) = match placement {
                Placement::Placed {
                    col,
                    col_u32,
                    row,
                    col_span,
                    row_span: _,
                } => (col, col_u32, row, col_span),
                Placement::OutOfBounds => continue,
            };
            let Ok(row_idx) = usize::try_from(row) else {
                continue;
            };
            if row_tracks
                .get(row_idx)
                .copied()
                .is_some_and(ValidatedRowTrack::is_auto)
            {
                let measured_item = self.measure_auto_row_item(
                    grid,
                    col_edges,
                    AutoRowItemInput {
                        child_idx,
                        node_id,
                        col,
                        col_u32,
                        row,
                        col_span,
                    },
                );
                match measured_item.cross_rule {
                    CrossRuleDeferral::Immediate => {
                        if let Some(row_h) = auto_row_heights.get_mut(row_idx) {
                            *row_h = (*row_h).max(measured_item.measured.size.height());
                        }
                    }
                    CrossRuleDeferral::DeferredToContainerCross => {}
                }
                auto_items.push(measured_item);
            }
        }

        let row_gap_count = row_tracks.len().saturating_sub(1);
        let total_row_gap_f64 = f64::from(grid.row_gap.get()) * (row_gap_count as f64);
        let known_tracks_f64: f64 = row_tracks
            .iter()
            .enumerate()
            .map(|(r, track)| match track {
                ValidatedRowTrack::Pt(pt) => f64::from(pt.get()),
                ValidatedRowTrack::Auto => {
                    f64::from(auto_row_heights.get(r).copied().unwrap_or(Pt::ZERO).get())
                }
                ValidatedRowTrack::Fr(_) => 0.0,
            })
            .sum();
        let known_row_sum_f64 = known_tracks_f64 + total_row_gap_f64;
        let total_row_weight_f64: f64 = row_tracks
            .iter()
            .map(|track| match track {
                ValidatedRowTrack::Pt(_) | ValidatedRowTrack::Auto => 0.0,
                ValidatedRowTrack::Fr(weight) => f64::from(*weight),
            })
            .sum();

        let mut row_overflow: Option<(Pt, f64)> = None;
        let row_remaining_f64 = match height_c {
            AxisConstraint::Unbounded => 0.0_f64,
            AxisConstraint::Tight(max_h) | AxisConstraint::Loose(max_h) => {
                let max_h_f64 = f64::from(max_h.get());
                if known_row_sum_f64 > max_h_f64 {
                    row_overflow = Some((max_h, known_row_sum_f64 - max_h_f64));
                    0.0_f64
                } else {
                    max_h_f64 - known_row_sum_f64
                }
            }
        };

        let row_sizes_f64: Vec<f64> = row_tracks
            .iter()
            .enumerate()
            .map(|(r, track)| match track {
                ValidatedRowTrack::Pt(pt) => f64::from(pt.get()),
                ValidatedRowTrack::Auto => {
                    f64::from(auto_row_heights.get(r).copied().unwrap_or(Pt::ZERO).get())
                }
                ValidatedRowTrack::Fr(weight) => {
                    if total_row_weight_f64 > 0.0 {
                        row_remaining_f64 * (f64::from(*weight) / total_row_weight_f64)
                    } else {
                        0.0
                    }
                }
            })
            .collect();
        let row_edges = build_track_edges(&row_sizes_f64, grid.row_gap);
        if let Some((max_h, raw_excess)) = row_overflow {
            self.emit_overflow(
                node,
                Axis::Vertical,
                displayed_overflow_excess(row_edges.total, max_h, raw_excess),
            );
        }

        // Finalize `Auto` row items with O(1) post-measure stretch and placement.
        for item in auto_items {
            let child_idx = item.child_idx;
            let Ok(row_idx) = usize::try_from(item.row) else {
                continue;
            };
            let (cell_y, cell_h) = span_rect_1d(&row_edges, row_idx, 1);
            let finalized = self.finalize_auto_row_item(grid, item, cell_y, cell_h);
            if let Some(slot) = slots.get_mut(child_idx) {
                *slot = Some(finalized);
            }
        }

        // Measure all remaining placed items (`Pt` / `Fr` rows, including `rowSpan > 1`).
        for (child_idx, &(node_id, placement)) in placements.iter().enumerate() {
            if slots.get(child_idx).is_some_and(Option::is_some) {
                continue;
            }
            let (col, col_u32, row, col_span, row_span) = match placement {
                Placement::Placed {
                    col,
                    col_u32,
                    row,
                    col_span,
                    row_span,
                } => (col, col_u32, row, col_span, row_span),
                Placement::OutOfBounds => continue,
            };
            let Ok(row_idx) = usize::try_from(row) else {
                continue;
            };
            let (cell_x, cell_w) = span_rect_1d(col_edges, col, col_span);
            let (cell_y, cell_h) = span_rect_1d(&row_edges, row_idx, row_span);
            let child_node = self.doc.node(node_id);
            let child_w_c = child_node.map_or(AxisConstraint::Loose(cell_w), |cn| {
                stretch_axis_constraint(&cn.kind, Axis::Horizontal, cell_w, grid.align)
            });
            let child_h_c = child_node.map_or(AxisConstraint::Loose(cell_h), |cn| {
                stretch_axis_constraint(&cn.kind, Axis::Vertical, cell_h, grid.valign)
            });
            let measured = self.measure_node(
                node_id,
                BoxConstraints {
                    width: child_w_c,
                    height: child_h_c,
                },
            );
            let dx = pt_add_coord(
                cell_x,
                align_offset(grid.align, cell_w, measured.size.width()),
            );
            let dy = pt_add_coord(
                cell_y,
                align_offset(grid.valign, cell_h, measured.size.height()),
            );
            if let Some(slot) = slots.get_mut(child_idx) {
                *slot = Some(MeasuredGridItem {
                    measured,
                    dx,
                    dy,
                    placement: LaidOutGridItemPlacement::Placed {
                        col: col_u32,
                        row,
                        col_span,
                        row_span,
                        cell_size: size_non_neg(cell_w, cell_h),
                    },
                });
            }
        }

        let resolved_row_heights: Vec<Pt> = (0..row_edges.starts.len())
            .map(|idx| span_rect_1d(&row_edges, idx, 1).1)
            .collect();
        let tracks_total_h = row_edges.total;
        let outer_h = resolve_outer_axis_size(height_c, row_fr_presence, tracks_total_h);
        (
            tracks_total_h,
            outer_h,
            LaidOutGridRows::Explicit(resolved_row_heights),
        )
    }

    fn solve_implicit_grid_rows(
        &mut self,
        input: &GridRowSolveInput<'_>,
        slots: &mut [Option<MeasuredGridItem>],
    ) -> (Pt, Pt, LaidOutGridRows) {
        let GridRowSolveInput {
            node,
            grid,
            height_c,
            col_edges,
            placements,
        } = *input;
        let mut row_heights: BTreeMap<u32, Pt> = BTreeMap::new();
        let mut auto_items: Vec<AutoRowMeasured> = Vec::new();
        for (child_idx, &(node_id, placement)) in placements.iter().enumerate() {
            let (col, col_u32, row, col_span) = match placement {
                Placement::Placed {
                    col,
                    col_u32,
                    row,
                    col_span,
                    row_span: _,
                } => (col, col_u32, row, col_span),
                Placement::OutOfBounds => continue,
            };
            let measured_item = self.measure_auto_row_item(
                grid,
                col_edges,
                AutoRowItemInput {
                    child_idx,
                    node_id,
                    col,
                    col_u32,
                    row,
                    col_span,
                },
            );
            let entry = row_heights.entry(row).or_insert(Pt::ZERO);
            match measured_item.cross_rule {
                CrossRuleDeferral::Immediate => {
                    *entry = (*entry).max(measured_item.measured.size.height());
                }
                CrossRuleDeferral::DeferredToContainerCross => {}
            }
            auto_items.push(measured_item);
        }

        let row_gap_f64 = f64::from(grid.row_gap.get());
        let mut cum_heights_f64 = 0.0_f64;
        let mut row_bounds: BTreeMap<u32, (Pt, Pt)> = BTreeMap::new();
        let mut total_h_f64 = 0.0_f64;
        for (&row_idx, &row_h) in &row_heights {
            let start_f64 = cum_heights_f64 + f64::from(row_idx) * row_gap_f64;
            let end_f64 = start_f64 + f64::from(row_h.get());
            let y_start = Pt::non_negative_from_f64_saturated(start_f64);
            let y_end = Pt::non_negative_from_f64_saturated(end_f64);
            let slot_h = if grid.row_gap == Pt::ZERO {
                pt_sub_non_neg(y_end, y_start)
            } else {
                row_h
            };
            row_bounds.insert(row_idx, (y_start, slot_h));
            cum_heights_f64 += f64::from(row_h.get());
            total_h_f64 = end_f64;
        }

        let tracks_total_h = Pt::non_negative_from_f64_saturated(total_h_f64);
        if let Some(max_h) = height_c.max_bound() {
            let max_h_f64 = f64::from(max_h.get());
            if total_h_f64 > max_h_f64 {
                self.emit_overflow(
                    node,
                    Axis::Vertical,
                    displayed_overflow_excess(tracks_total_h, max_h, total_h_f64 - max_h_f64),
                );
            }
        }

        for item in auto_items {
            let child_idx = item.child_idx;
            let (cell_y, cell_h) = row_bounds
                .get(&item.row)
                .copied()
                .unwrap_or((Pt::ZERO, Pt::ZERO));
            let finalized = self.finalize_auto_row_item(grid, item, cell_y, cell_h);
            if let Some(slot) = slots.get_mut(child_idx) {
                *slot = Some(finalized);
            }
        }

        let resolved_rows: BTreeMap<u32, Pt> = row_bounds
            .iter()
            .map(|(&row_idx, &(_, slot_h))| (row_idx, slot_h))
            .collect();
        let outer_h = resolve_outer_axis_size(height_c, AxisFrPresence::NoFr, tracks_total_h);
        (
            tracks_total_h,
            outer_h,
            LaidOutGridRows::Implicit(resolved_rows),
        )
    }

    fn measure_auto_row_item(
        &mut self,
        grid: &ValidatedGrid,
        col_edges: &TrackEdges,
        item: AutoRowItemInput,
    ) -> AutoRowMeasured {
        let AutoRowItemInput {
            child_idx,
            node_id,
            col,
            col_u32,
            row,
            col_span,
        } = item;
        let (cell_x, cell_w) = span_rect_1d(col_edges, col, col_span);
        let child_node = self.doc.node(node_id);
        let child_w_c = child_node.map_or(AxisConstraint::Loose(cell_w), |cn| {
            stretch_axis_constraint(&cn.kind, Axis::Horizontal, cell_w, grid.align)
        });

        let (measured, cross_rule) = if grid.valign == Align::Stretch
            && let Some(cn) = child_node
            && let BoundNode::Rule(rule) = &cn.kind
            && rule_main_axis(rule.direction) == Axis::Vertical
        {
            (
                self.measure_deferred_cross_rule(cn, rule, Axis::Horizontal, child_w_c),
                CrossRuleDeferral::DeferredToContainerCross,
            )
        } else {
            (
                self.measure_node(
                    node_id,
                    BoxConstraints {
                        width: child_w_c,
                        height: AxisConstraint::Unbounded,
                    },
                ),
                CrossRuleDeferral::Immediate,
            )
        };

        AutoRowMeasured {
            child_idx,
            node_id,
            col_u32,
            row,
            col_span,
            cell_x,
            cell_w,
            measured,
            cross_rule,
        }
    }

    fn finalize_auto_row_item(
        &self,
        grid: &ValidatedGrid,
        mut item: AutoRowMeasured,
        cell_y: Pt,
        cell_h: Pt,
    ) -> MeasuredGridItem {
        if grid.valign == Align::Stretch {
            match item.cross_rule {
                CrossRuleDeferral::DeferredToContainerCross => {
                    stretch_deferred_cross_rule(&mut item.measured, Axis::Vertical, cell_h);
                }
                CrossRuleDeferral::Immediate => {
                    if let Some(cn) = self.doc.node(item.node_id)
                        && let BoundNode::Box(bound_box) = &cn.kind
                    {
                        stretch_direct_child_box(
                            &mut item.measured,
                            bound_box,
                            Axis::Vertical,
                            cell_h,
                        );
                    }
                }
            }
        }
        let dx = pt_add_coord(
            item.cell_x,
            align_offset(grid.align, item.cell_w, item.measured.size.width()),
        );
        let dy = pt_add_coord(
            cell_y,
            align_offset(grid.valign, cell_h, item.measured.size.height()),
        );
        MeasuredGridItem {
            measured: item.measured,
            dx,
            dy,
            placement: LaidOutGridItemPlacement::Placed {
                col: item.col_u32,
                row: item.row,
                col_span: item.col_span,
                row_span: 1,
                cell_size: size_non_neg(item.cell_w, cell_h),
            },
        }
    }
}

fn build_track_edges(sizes_f64: &[f64], gap: Pt) -> TrackEdges {
    let mut starts = Vec::with_capacity(sizes_f64.len());
    let mut ends = Vec::with_capacity(sizes_f64.len());
    let gap_f64 = f64::from(gap.get());
    let mut cursor_f64 = 0.0_f64;
    for (idx, &size_f64) in sizes_f64.iter().enumerate() {
        let start_f64 = cursor_f64;
        let end_f64 = start_f64 + size_f64;
        starts.push(Pt::non_negative_from_f64_saturated(start_f64));
        ends.push(Pt::non_negative_from_f64_saturated(end_f64));
        cursor_f64 = end_f64;
        if idx + 1 < sizes_f64.len() {
            cursor_f64 += gap_f64;
        }
    }
    TrackEdges {
        starts,
        ends,
        total: Pt::non_negative_from_f64_saturated(cursor_f64),
    }
}

fn span_rect_1d(edges: &TrackEdges, start_idx: usize, span: u32) -> (Pt, Pt) {
    let span_usize = usize::try_from(span).unwrap_or(1).max(1);
    let end_idx = start_idx.saturating_add(span_usize - 1);
    let origin = edges.starts.get(start_idx).copied().unwrap_or(Pt::ZERO);
    let end = edges.ends.get(end_idx).copied().unwrap_or(origin);
    (origin, pt_sub_non_neg(end, origin))
}

fn resolve_outer_axis_size(
    constraint: AxisConstraint,
    fr_presence: AxisFrPresence,
    tracks_total: Pt,
) -> Pt {
    match constraint {
        AxisConstraint::Tight(bound) => bound,
        AxisConstraint::Loose(bound) => match fr_presence {
            AxisFrPresence::HasFr => bound,
            AxisFrPresence::NoFr => tracks_total.min(bound),
        },
        AxisConstraint::Unbounded => tracks_total,
    }
}
