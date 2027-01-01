//! Structured bulleted and numbered `list` leaf layout solver.

use crate::compiler::bind::{BoundIndexedNode, BoundList, BoundListItem, BoundListMarker};
use crate::compiler::layout::solver::{
    Axis, MeasuredNode, MeasuredNodeKind, PageSolver, displayed_overflow_excess,
    format_overflow_message, size_non_neg, stack_families, to_shaping_runs, to_shaping_style,
};
use crate::compiler::layout::{
    AxisConstraint, BoxConstraints, LaidOutList, LaidOutListItem, LaidOutListMarker,
};
use crate::diagnostic::DiagnosticCode;
use crate::geometry::{Point, Pt, Rect, Size};
use crate::spec::TextAlign;
use crate::text::{
    FontMeasurer, MissingGlyph, ParagraphSpec, ShapingRun, TextMeasureStyle, TextWidthConstraint,
    half_leading,
};

struct ListLayoutState {
    base_cap_height: Pt,
    root_baseline: Pt,
    cursor_y_f64: f64,
    max_right_f64: f64,
    max_gutter_excess_f64: f64,
    missing_glyphs: Vec<MissingGlyph>,
    items: Vec<LaidOutListItem>,
}

impl PageSolver<'_> {
    pub(super) fn measure_list(
        &mut self,
        node: &BoundIndexedNode,
        list: &BoundList,
        constraints: BoxConstraints,
    ) -> MeasuredNode {
        if list.items.is_empty() {
            let alloc_w = match constraints.width {
                AxisConstraint::Tight(w) => w,
                AxisConstraint::Loose(_) | AxisConstraint::Unbounded => Pt::ZERO,
            };
            let alloc_h = match constraints.height {
                AxisConstraint::Tight(h) => h,
                AxisConstraint::Loose(_) | AxisConstraint::Unbounded => Pt::ZERO,
            };
            return MeasuredNode {
                id: node.id,
                size: size_non_neg(alloc_w, alloc_h),
                content_size: Size::ZERO,
                kind: MeasuredNodeKind::List(LaidOutList { items: Vec::new() }),
            };
        }

        let base_measure_style = TextMeasureStyle {
            families: stack_families(self.font_stacks, list.base_style.font_stack),
            size: list.base_style.size,
            weight: list.base_style.weight,
            italic: list.base_style.italic,
            letter_spacing: list.base_style.letter_spacing,
            tnum: list.base_style.tnum,
        };
        let base_metrics = self.shaper.measure_text("", &base_measure_style);
        let ascent = base_metrics.ascent.get();
        let descent = base_metrics.descent.get();
        let leading = list.leading.get();
        let root_baseline = Pt::new(
            "root_baseline",
            ascent + half_leading(leading, ascent, descent),
        )
        .unwrap_or(Pt::ZERO);

        let mut state = ListLayoutState {
            base_cap_height: base_metrics.cap_height,
            root_baseline,
            cursor_y_f64: 0.0,
            max_right_f64: 0.0,
            max_gutter_excess_f64: 0.0,
            missing_glyphs: Vec::new(),
            items: Vec::new(),
        };

        self.layout_list_items(list, &list.items, 0, constraints.width, &mut state);

        self.emit_missing_glyphs(node, &state.missing_glyphs);

        if state.max_gutter_excess_f64 > 0.0 {
            let message = format!(
                "{} (marker exceeds indent)",
                format_overflow_message(Axis::Horizontal, state.max_gutter_excess_f64),
            );
            self.emit_diagnostic(node, DiagnosticCode::Overflow, message);
        }

        let content_w = Pt::non_negative_from_f64_saturated(state.max_right_f64);
        let content_h = Pt::non_negative_from_f64_saturated(state.cursor_y_f64);

        if let Some(max_w) = constraints.width.max_bound() {
            let max_w_f64 = f64::from(max_w.get());
            if state.max_right_f64 > max_w_f64 {
                self.emit_overflow(
                    node,
                    Axis::Horizontal,
                    displayed_overflow_excess(content_w, max_w, state.max_right_f64 - max_w_f64),
                );
            }
        }
        if let Some(max_h) = constraints.height.max_bound() {
            let max_h_f64 = f64::from(max_h.get());
            if state.cursor_y_f64 > max_h_f64 {
                self.emit_overflow(
                    node,
                    Axis::Vertical,
                    displayed_overflow_excess(content_h, max_h, state.cursor_y_f64 - max_h_f64),
                );
            }
        }

        let alloc_w = match constraints.width {
            AxisConstraint::Tight(w) => w,
            AxisConstraint::Loose(max_w) => content_w.min(max_w),
            AxisConstraint::Unbounded => content_w,
        };
        let alloc_h = match constraints.height {
            AxisConstraint::Tight(h) => h,
            AxisConstraint::Loose(max_h) => content_h.min(max_h),
            AxisConstraint::Unbounded => content_h,
        };

        MeasuredNode {
            id: node.id,
            size: size_non_neg(alloc_w, alloc_h),
            content_size: size_non_neg(content_w, content_h),
            kind: MeasuredNodeKind::List(LaidOutList { items: state.items }),
        }
    }

    fn layout_list_items(
        &self,
        list: &BoundList,
        items: &[BoundListItem],
        depth: u32,
        width_constraint: AxisConstraint,
        state: &mut ListLayoutState,
    ) {
        let indent_f64 = f64::from(list.indent.get());
        let sub_indent_f64 = f64::from(list.sub_indent.get());
        let item_gap_f64 = f64::from(list.item_gap.get());
        let base_cap_half_f64 = f64::from(state.base_cap_height.get()) * 0.5;
        let base_shaping_style = to_shaping_style(&list.base_style, self.font_stacks);

        for (sibling_idx, item) in items.iter().enumerate() {
            if !state.items.is_empty() {
                state.cursor_y_f64 += item_gap_f64;
            }

            let row_y_f64 = state.cursor_y_f64;
            let marker_x_f64 = f64::from(depth) * sub_indent_f64;
            let text_x_f64 = marker_x_f64 + indent_f64;

            let body_width_constraint = match width_constraint {
                AxisConstraint::Unbounded => TextWidthConstraint::Unbounded,
                AxisConstraint::Loose(max_w) => TextWidthConstraint::Loose(
                    Pt::non_negative_from_f64_saturated(f64::from(max_w.get()) - text_x_f64),
                ),
                AxisConstraint::Tight(tight_w) => TextWidthConstraint::Tight(
                    Pt::non_negative_from_f64_saturated(f64::from(tight_w.get()) - text_x_f64),
                ),
            };

            let shaping_runs = to_shaping_runs(&item.runs, self.font_stacks);

            let body_spec = ParagraphSpec {
                base_style: base_shaping_style,
                leading: list.leading,
                align: TextAlign::Start,
                runs: &shaping_runs,
            };
            let paragraph = self
                .shaper
                .shape_paragraph(&body_spec, body_width_constraint);

            let (first_baseline, item_height_f64) = match paragraph.first_baseline() {
                Some(baseline) => (baseline, f64::from(paragraph.height.get())),
                None => (state.root_baseline, f64::from(list.leading.get())),
            };

            let baseline_y_f64 = row_y_f64 + f64::from(first_baseline.get());
            let optical_center_y_f64 = baseline_y_f64 - base_cap_half_f64;

            let (marker, marker_width_f64) = match &list.marker {
                BoundListMarker::Disc { size, .. } => {
                    let diameter_f64 = f64::from(size.get());
                    let center = Point {
                        x: Pt::from_f64_saturated(marker_x_f64 + diameter_f64 * 0.5),
                        y: Pt::from_f64_saturated(optical_center_y_f64),
                    };
                    (
                        LaidOutListMarker::Disc {
                            center,
                            diameter: *size,
                        },
                        diameter_f64,
                    )
                }
                BoundListMarker::Square { size, .. } => {
                    let side_f64 = f64::from(size.get());
                    let rect = Rect::from_origin_size(
                        Point {
                            x: Pt::non_negative_from_f64_saturated(marker_x_f64),
                            y: Pt::from_f64_saturated(optical_center_y_f64 - side_f64 * 0.5),
                        },
                        size_non_neg(*size, *size),
                    );
                    (LaidOutListMarker::Square { rect }, side_f64)
                }
                BoundListMarker::Dash {
                    width, thickness, ..
                } => {
                    let width_f64 = f64::from(width.get());
                    let thickness_f64 = f64::from(thickness.get());
                    let rect = Rect::from_origin_size(
                        Point {
                            x: Pt::non_negative_from_f64_saturated(marker_x_f64),
                            y: Pt::from_f64_saturated(optical_center_y_f64 - thickness_f64 * 0.5),
                        },
                        size_non_neg(*width, *thickness),
                    );
                    (LaidOutListMarker::Dash { rect }, width_f64)
                }
                BoundListMarker::Number {
                    start,
                    suffix,
                    style,
                    leading,
                } => {
                    let ordinal = u64::from(start.get()) + (sibling_idx as u64);
                    let marker_text = format!("{ordinal}{suffix}");
                    let marker_shaping_style = to_shaping_style(style, self.font_stacks);
                    let marker_runs = [ShapingRun {
                        text: marker_text.as_str(),
                        style: marker_shaping_style,
                        run_index: 0,
                        link_index: None,
                    }];
                    let marker_spec = ParagraphSpec {
                        base_style: marker_shaping_style,
                        leading: *leading,
                        align: TextAlign::Start,
                        runs: &marker_runs,
                    };
                    let marker_paragraph = self
                        .shaper
                        .shape_paragraph(&marker_spec, TextWidthConstraint::Unbounded);

                    // Collect marker missing glyphs BEFORE body glyphs in DFS pre-order.
                    state
                        .missing_glyphs
                        .extend(marker_paragraph.missing_glyphs.iter().copied());

                    let marker_baseline_f64 = marker_paragraph
                        .first_baseline()
                        .map_or(0.0, |b| f64::from(b.get()));
                    let origin = Point {
                        x: Pt::non_negative_from_f64_saturated(marker_x_f64),
                        y: Pt::from_f64_saturated(baseline_y_f64 - marker_baseline_f64),
                    };
                    let width_f64 = f64::from(marker_paragraph.width.get());
                    (
                        LaidOutListMarker::Number {
                            origin,
                            paragraph: marker_paragraph,
                        },
                        width_f64,
                    )
                }
            };

            state
                .missing_glyphs
                .extend(paragraph.missing_glyphs.iter().copied());

            if marker_width_f64 > indent_f64 {
                state.max_gutter_excess_f64 = state
                    .max_gutter_excess_f64
                    .max(marker_width_f64 - indent_f64);
            }

            let item_right_f64 = (marker_x_f64 + marker_width_f64)
                .max(text_x_f64 + f64::from(paragraph.width.get()));
            state.max_right_f64 = state.max_right_f64.max(item_right_f64);
            state.cursor_y_f64 = row_y_f64 + item_height_f64;

            state.items.push(LaidOutListItem {
                depth,
                marker,
                text_origin: Point {
                    x: Pt::non_negative_from_f64_saturated(text_x_f64),
                    y: Pt::non_negative_from_f64_saturated(row_y_f64),
                },
                paragraph,
            });

            if !item.children.is_empty() {
                self.layout_list_items(
                    list,
                    &item.children,
                    depth.saturating_add(1),
                    width_constraint,
                    state,
                );
            }
        }
    }
}
