//! `referenceLine` overlay mark rendering (4-slot inline label placement and label-gap breaking).

use crate::charts::cartesian::{CartesianPlotContext, ChartOrientation};
use crate::charts::marks::common::{
    InlineLabelColor, InlineLabelRequest, MARK_LABEL_EDGE_INSET_PT, MarkRenderEnv, inline_label,
    mark_label_gap_pt, place_scored_inline_label,
};
use crate::charts::marks::geom::{
    Aabb, AxisSpanOrientation, Segment2D, SeriesObstacles, break_axis_aligned_intervals,
};
use crate::charts::marks::{OverlayMarksOutcome, ReferenceLineMark, resolve_reference_line_color};
use crate::charts::scales::normalize_f64_zero;
use crate::charts::scene::{
    ChartClipState, ChartError, ChartPrimitive, ChartStroke, ChartTextAnchor, ChartTextBaseline,
    pt_from_f64, pt_non_neg_from_f64,
};
use crate::charts::theme::ResolvedChartViewport;
use crate::geometry::{Point, Pt, Rect};
use crate::spec::StrokeStyle;

const REF_LINE_WIDTH_REGULAR_PT: f64 = 1.0;
const REF_LINE_WIDTH_COMPACT_PT: f64 = 0.75;

pub(crate) const fn ref_line_stroke_width_pt(resolved_vp: ResolvedChartViewport) -> f64 {
    if resolved_vp.is_compact {
        REF_LINE_WIDTH_COMPACT_PT
    } else {
        REF_LINE_WIDTH_REGULAR_PT
    }
}

pub(super) struct PendingReferenceLine {
    pub(super) axis_pos_pt: Pt,
    pub(super) stroke: ChartStroke,
    pub(super) own_label_idx: Option<usize>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RefLabelSlot {
    RightAbove,
    LeftAbove,
    RightBelow,
    LeftBelow,
    TopRight,
    TopLeft,
    BottomRight,
    BottomLeft,
}

impl RefLabelSlot {
    const VERTICAL: [Self; 4] = [
        Self::RightAbove,
        Self::LeftAbove,
        Self::RightBelow,
        Self::LeftBelow,
    ];

    const HORIZONTAL: [Self; 4] = [
        Self::TopRight,
        Self::TopLeft,
        Self::BottomRight,
        Self::BottomLeft,
    ];

    const fn for_orientation(orientation: ChartOrientation) -> &'static [Self; 4] {
        match orientation {
            ChartOrientation::Vertical => &Self::VERTICAL,
            ChartOrientation::Horizontal => &Self::HORIZONTAL,
        }
    }

    fn geometry(
        self,
        plot_aabb: Aabb,
        axis_pos_f64: f64,
        ref_gap: f64,
    ) -> Result<(Point, ChartTextAnchor, ChartTextBaseline), ChartError> {
        let (x, y, anchor, baseline) = match self {
            Self::RightAbove => (
                plot_aabb.right - MARK_LABEL_EDGE_INSET_PT,
                axis_pos_f64 - ref_gap,
                ChartTextAnchor::End,
                ChartTextBaseline::Alphabetic,
            ),
            Self::LeftAbove => (
                plot_aabb.left + MARK_LABEL_EDGE_INSET_PT,
                axis_pos_f64 - ref_gap,
                ChartTextAnchor::Start,
                ChartTextBaseline::Alphabetic,
            ),
            Self::RightBelow => (
                plot_aabb.right - MARK_LABEL_EDGE_INSET_PT,
                axis_pos_f64 + ref_gap,
                ChartTextAnchor::End,
                ChartTextBaseline::Hanging,
            ),
            Self::LeftBelow => (
                plot_aabb.left + MARK_LABEL_EDGE_INSET_PT,
                axis_pos_f64 + ref_gap,
                ChartTextAnchor::Start,
                ChartTextBaseline::Hanging,
            ),
            Self::TopRight => (
                axis_pos_f64 + ref_gap,
                plot_aabb.top + MARK_LABEL_EDGE_INSET_PT,
                ChartTextAnchor::Start,
                ChartTextBaseline::Hanging,
            ),
            Self::TopLeft => (
                axis_pos_f64 - ref_gap,
                plot_aabb.top + MARK_LABEL_EDGE_INSET_PT,
                ChartTextAnchor::End,
                ChartTextBaseline::Hanging,
            ),
            Self::BottomRight => (
                axis_pos_f64 + ref_gap,
                plot_aabb.bottom - MARK_LABEL_EDGE_INSET_PT,
                ChartTextAnchor::Start,
                ChartTextBaseline::Alphabetic,
            ),
            Self::BottomLeft => (
                axis_pos_f64 - ref_gap,
                plot_aabb.bottom - MARK_LABEL_EDGE_INSET_PT,
                ChartTextAnchor::End,
                ChartTextBaseline::Alphabetic,
            ),
        };
        Ok((
            Point {
                x: pt_from_f64("ref_label.x", x)?,
                y: pt_from_f64("ref_label.y", y)?,
            },
            anchor,
            baseline,
        ))
    }
}

fn make_ref_line_point(orientation: ChartOrientation, fixed_pt: Pt, along_pt: Pt) -> Point {
    match orientation {
        ChartOrientation::Vertical => Point {
            x: along_pt,
            y: fixed_pt,
        },
        ChartOrientation::Horizontal => Point {
            x: fixed_pt,
            y: along_pt,
        },
    }
}

/// Emits reference-line segments across the plot axis perpendicular to values (horizontal on
/// `Vertical` charts, vertical on `Horizontal` charts), breaking around intersecting label boxes.
pub(super) fn emit_reference_line_segments<'a>(
    clipped_primitives: &mut Vec<ChartPrimitive>,
    orientation: ChartOrientation,
    plot_aabb: Aabb,
    axis_pos_pt: Pt,
    stroke: ChartStroke,
    label_boxes: impl Iterator<Item = &'a Rect>,
) -> Result<(), ChartError> {
    let (span_orientation, span_start, span_end) = match orientation {
        ChartOrientation::Vertical => (
            AxisSpanOrientation::Horizontal,
            plot_aabb.left,
            plot_aabb.right,
        ),
        ChartOrientation::Horizontal => (
            AxisSpanOrientation::Vertical,
            plot_aabb.top,
            plot_aabb.bottom,
        ),
    };
    let segments = break_axis_aligned_intervals(
        span_orientation,
        span_start,
        span_end,
        f64::from(axis_pos_pt.get()),
        f64::from(stroke.width.get()),
        label_boxes.copied().map(Aabb::from_rect),
    )?;
    for (seg_start, seg_end) in segments {
        clipped_primitives.push(ChartPrimitive::Line {
            start: make_ref_line_point(orientation, axis_pos_pt, seg_start),
            end: make_ref_line_point(orientation, axis_pos_pt, seg_end),
            stroke,
        });
    }
    Ok(())
}

/// Pass 3: `referenceLine` marks (4-slot auto-scored unclipped labels + obstacle registration;
/// clipped segment emission is deferred until all inline mark label boxes are finalized).
pub(super) fn render_reference_lines(
    ctx: &mut CartesianPlotContext<'_>,
    ref_lines: &[&ReferenceLineMark],
    env: &MarkRenderEnv<'_>,
    active_obstacles: &mut Option<SeriesObstacles>,
    hard_obstacles: &mut Vec<Aabb>,
    outcome: &mut OverlayMarksOutcome,
) -> Result<Vec<PendingReferenceLine>, ChartError> {
    let (d_min, d_max) = ctx.value_scale.domain();
    let ref_stroke_w = ref_line_stroke_width_pt(ctx.resolved_viewport);
    let ref_gap = mark_label_gap_pt(ctx.resolved_viewport.is_compact);
    let slots = RefLabelSlot::for_orientation(ctx.orientation);
    let mut pending = Vec::with_capacity(ref_lines.len());

    for &rl in ref_lines {
        let val = normalize_f64_zero(rl.value);
        if val < d_min || val > d_max {
            outcome.clip_state = ChartClipState::Clipped;
            continue;
        }
        let axis_pos_pt = ctx.value_scale.map(val)?;
        let axis_pos_f64 = f64::from(axis_pos_pt.get());
        let color = resolve_reference_line_color(rl.color, ctx.theme);
        let style = rl.line_style.unwrap_or(StrokeStyle::Dashed);

        let stroke = ChartStroke {
            color,
            width: pt_non_neg_from_f64("ref_line.width", ref_stroke_w)?,
            style,
        };
        let before_len = outcome.mark_label_boxes.len();
        if let Some(label_text) = inline_label(rl.label.as_deref(), rl.label_placement) {
            place_scored_inline_label(
                ctx,
                env,
                InlineLabelRequest {
                    text: label_text,
                    color: InlineLabelColor::Fixed(color),
                    tnum: false,
                    backdrop_field: "ref_label.backdrop",
                    series_obstacles: active_obstacles.as_ref().unwrap_or(env.series_obstacles),
                },
                hard_obstacles,
                outcome,
                |_| {
                    Ok([
                        slots[0].geometry(env.plot_aabb, axis_pos_f64, ref_gap)?,
                        slots[1].geometry(env.plot_aabb, axis_pos_f64, ref_gap)?,
                        slots[2].geometry(env.plot_aabb, axis_pos_f64, ref_gap)?,
                        slots[3].geometry(env.plot_aabb, axis_pos_f64, ref_gap)?,
                    ])
                },
            )?;
        }
        let own_label_idx = (outcome.mark_label_boxes.len() > before_len).then_some(before_len);
        pending.push(PendingReferenceLine {
            axis_pos_pt,
            stroke,
            own_label_idx,
        });

        // Record full plot-span segment after scoring this line's own inline label so a line
        // never penalizes its own label while subsequent mark labels and callouts avoid it.
        let full_seg = match ctx.orientation {
            ChartOrientation::Vertical => Segment2D {
                x1: env.plot_aabb.left,
                y1: axis_pos_f64,
                x2: env.plot_aabb.right,
                y2: axis_pos_f64,
            },
            ChartOrientation::Horizontal => Segment2D {
                x1: axis_pos_f64,
                y1: env.plot_aabb.top,
                x2: axis_pos_f64,
                y2: env.plot_aabb.bottom,
            },
        };
        active_obstacles
            .get_or_insert_with(|| env.series_obstacles.clone())
            .segments
            .push(full_seg);
    }
    Ok(pending)
}
