//! Bounded-only Z-stack `layer` layout solver.

use crate::compiler::bind::BoundIndexedNode;
use crate::compiler::ingest::ValidatedLayer;
use crate::compiler::layout::solver::{
    Axis, MeasuredNode, MeasuredNodeKind, PageSolver, PositionedChild, UnboundedAxis,
    UnboundedNodeKind, align_offset, pt_add_coord, pt_non_neg_f64, size_non_neg,
    stretch_axis_constraint,
};
use crate::compiler::layout::{AxisConstraint, BoxConstraints};
use crate::diagnostic::DiagnosticCode;
use crate::geometry::Pt;
use crate::spec::Align;

struct LayerAxisInput<'a> {
    child_idx: usize,
    axis: Axis,
    bounded_outer: Option<Pt>,
    inset_sum_f64: f64,
    align: Align,
    child_node: Option<&'a BoundIndexedNode>,
}

impl PageSolver<'_> {
    pub(super) fn measure_layer(
        &mut self,
        node: &BoundIndexedNode,
        layer: &ValidatedLayer,
        constraints: BoxConstraints,
    ) -> MeasuredNode {
        let bounded_w = constraints.width.max_bound();
        let bounded_h = constraints.height.max_bound();

        match (bounded_w, bounded_h) {
            (Some(_), Some(_)) => {}
            (None, Some(_)) => {
                self.emit_unbounded(
                    node,
                    UnboundedAxis::Horizontal,
                    UnboundedNodeKind::Layer,
                    "layer requires both axes bounded",
                );
            }
            (Some(_), None) => {
                self.emit_unbounded(
                    node,
                    UnboundedAxis::Vertical,
                    UnboundedNodeKind::Layer,
                    "layer requires both axes bounded",
                );
            }
            (None, None) => {
                self.emit_unbounded(
                    node,
                    UnboundedAxis::Both,
                    UnboundedNodeKind::Layer,
                    "layer requires both axes bounded",
                );
            }
        }

        let outer_w = bounded_w.unwrap_or(Pt::ZERO);
        let outer_h = bounded_h.unwrap_or(Pt::ZERO);

        let mut content_w_f64 = 0.0_f64;
        let mut content_h_f64 = 0.0_f64;
        let mut positioned = Vec::with_capacity(layer.children.len());

        for (idx, item) in layer.children.iter().enumerate() {
            let child_node = self.doc.node(item.node);
            let inset_w_f64 = f64::from(item.inset.left.get()) + f64::from(item.inset.right.get());
            let inset_h_f64 = f64::from(item.inset.top.get()) + f64::from(item.inset.bottom.get());

            let (slot_w, child_w_c) = self.resolve_layer_axis(
                node,
                LayerAxisInput {
                    child_idx: idx,
                    axis: Axis::Horizontal,
                    bounded_outer: bounded_w,
                    inset_sum_f64: inset_w_f64,
                    align: item.align,
                    child_node,
                },
            );
            let (slot_h, child_h_c) = self.resolve_layer_axis(
                node,
                LayerAxisInput {
                    child_idx: idx,
                    axis: Axis::Vertical,
                    bounded_outer: bounded_h,
                    inset_sum_f64: inset_h_f64,
                    align: item.valign,
                    child_node,
                },
            );

            let measured = self.measure_node(
                item.node,
                BoxConstraints {
                    width: child_w_c,
                    height: child_h_c,
                },
            );

            let dx = pt_add_coord(
                item.inset.left,
                align_offset(item.align, slot_w, measured.size.width()),
            );
            let dy = pt_add_coord(
                item.inset.top,
                align_offset(item.valign, slot_h, measured.size.height()),
            );

            content_w_f64 =
                content_w_f64.max(inset_w_f64 + f64::from(measured.content_size.width().get()));
            content_h_f64 =
                content_h_f64.max(inset_h_f64 + f64::from(measured.content_size.height().get()));

            positioned.push(PositionedChild {
                dx,
                dy,
                node: measured,
            });
        }

        MeasuredNode {
            id: node.id,
            size: size_non_neg(outer_w, outer_h),
            content_size: size_non_neg(
                pt_non_neg_f64(content_w_f64),
                pt_non_neg_f64(content_h_f64),
            ),
            kind: MeasuredNodeKind::Layer {
                children: positioned,
            },
        }
    }

    fn resolve_layer_axis(
        &mut self,
        layer_node: &BoundIndexedNode,
        input: LayerAxisInput<'_>,
    ) -> (Pt, AxisConstraint) {
        let Some(outer) = input.bounded_outer else {
            return (Pt::ZERO, AxisConstraint::Unbounded);
        };
        let outer_f64 = f64::from(outer.get());
        let slot = if input.inset_sum_f64 > outer_f64 {
            let excess = pt_non_neg_f64(input.inset_sum_f64 - outer_f64);
            if excess.is_positive() {
                let message = format!(
                    "{} overflow by +{:.1}pt (children[{}].inset)",
                    input.axis.as_str(),
                    excess.get(),
                    input.child_idx
                );
                self.emit_diagnostic(layer_node, DiagnosticCode::Overflow, message);
            }
            Pt::ZERO
        } else {
            pt_non_neg_f64(outer_f64 - input.inset_sum_f64)
        };
        let child_constraint = input.child_node.map_or(AxisConstraint::Loose(slot), |cn| {
            stretch_axis_constraint(&cn.kind, input.axis, slot, input.align)
        });
        (slot, child_constraint)
    }
}
