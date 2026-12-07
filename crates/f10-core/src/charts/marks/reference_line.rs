//! `referenceLine` overlay mark rendering (4-slot inline label placement and label-gap breaking).

use crate::charts::cartesian::{CartesianPlotContext, ChartOrientation};
use crate::charts::marks::common::{
    CanvasMarkEnv, InlineLabelColor, InlineLabelRequest, MARK_LABEL_EDGE_INSET_PT, MarkRenderEnv,
    PlotCanvas, inline_label, mark_label_gap_pt, place_scored_inline_label,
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
use crate::spec::{Rgba, StrokeStyle};

const REF_LINE_WIDTH_REGULAR_PT: f64 = 1.0;
const REF_LINE_WIDTH_COMPACT_PT: f64 = 0.75;

pub(crate) const fn ref_line_stroke_width_pt(resolved_vp: ResolvedChartViewport) -> f64 {
    if resolved_vp.is_compact {
        REF_LINE_WIDTH_COMPACT_PT
    } else {
        REF_LINE_WIDTH_REGULAR_PT
    }
}

pub(super) struct ResolvedReferenceLine<'a> {
    pub(super) span_orientation: AxisSpanOrientation,
    pub(super) axis_pos_pt: Pt,
    pub(super) color: Rgba,
    pub(super) line_style: StrokeStyle,
    pub(super) inline_label: Option<&'a str>,
}

pub(super) struct PendingReferenceLine {
    pub(super) span_orientation: AxisSpanOrientation,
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
    const HORIZONTAL_LINE: [Self; 4] = [
        Self::RightAbove,
        Self::LeftAbove,
        Self::RightBelow,
        Self::LeftBelow,
    ];

    const VERTICAL_LINE: [Self; 4] = [
        Self::TopRight,
        Self::TopLeft,
        Self::BottomRight,
        Self::BottomLeft,
    ];

    const fn for_span(span_orientation: AxisSpanOrientation) -> &'static [Self; 4] {
        match span_orientation {
            AxisSpanOrientation::Horizontal => &Self::HORIZONTAL_LINE,
            AxisSpanOrientation::Vertical => &Self::VERTICAL_LINE,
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

fn make_ref_line_point(span_orientation: AxisSpanOrientation, fixed_pt: Pt, along_pt: Pt) -> Point {
    match span_orientation {
        AxisSpanOrientation::Horizontal => Point {
            x: along_pt,
            y: fixed_pt,
        },
        AxisSpanOrientation::Vertical => Point {
            x: fixed_pt,
            y: along_pt,
        },
    }
}

/// Emits reference-line segments across the plot axis spanned by `span_orientation`, breaking
/// around intersecting label boxes.
pub(super) fn emit_reference_line_segments<'a>(
    clipped_primitives: &mut Vec<ChartPrimitive>,
    span_orientation: AxisSpanOrientation,
    plot_aabb: Aabb,
    axis_pos_pt: Pt,
    stroke: ChartStroke,
    label_boxes: impl Iterator<Item = &'a Rect>,
) -> Result<(), ChartError> {
    let (span_start, span_end) = match span_orientation {
        AxisSpanOrientation::Horizontal => (plot_aabb.left, plot_aabb.right),
        AxisSpanOrientation::Vertical => (plot_aabb.top, plot_aabb.bottom),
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
            start: make_ref_line_point(span_orientation, axis_pos_pt, seg_start),
            end: make_ref_line_point(span_orientation, axis_pos_pt, seg_end),
            stroke,
        });
    }
    Ok(())
}

/// Splices deferred gap-broken `referenceLine` segments into `clipped_primitives` at `insert_idx`.
pub(super) fn splice_reference_line_segments(
    clipped_primitives: &mut Vec<ChartPrimitive>,
    insert_idx: usize,
    pending_ref_lines: Vec<PendingReferenceLine>,
    plot_aabb: Aabb,
    primary_label_boxes: &[Rect],
    mark_label_boxes: &[Rect],
) -> Result<(), ChartError> {
    if pending_ref_lines.is_empty() {
        return Ok(());
    }
    let mut ref_line_prims = Vec::with_capacity(pending_ref_lines.len());
    for pending in pending_ref_lines {
        let other_mark_labels = mark_label_boxes
            .iter()
            .enumerate()
            .filter_map(|(idx, rect)| (pending.own_label_idx != Some(idx)).then_some(rect));
        emit_reference_line_segments(
            &mut ref_line_prims,
            pending.span_orientation,
            plot_aabb,
            pending.axis_pos_pt,
            pending.stroke,
            primary_label_boxes.iter().chain(other_mark_labels),
        )?;
    }
    clipped_primitives.splice(insert_idx..insert_idx, ref_line_prims);
    Ok(())
}

/// Shared 4-slot inline label scoring + deferred segment recording for resolved reference lines.
pub(super) fn render_resolved_reference_lines(
    canvas: &mut PlotCanvas<'_>,
    resolved: &[ResolvedReferenceLine<'_>],
    env: CanvasMarkEnv<'_>,
    active_obstacles: &mut Option<SeriesObstacles>,
    hard_obstacles: &mut Vec<Aabb>,
    outcome: &mut OverlayMarksOutcome,
) -> Result<Vec<PendingReferenceLine>, ChartError> {
    let ref_stroke_w = ref_line_stroke_width_pt(canvas.resolved_viewport);
    let ref_gap = mark_label_gap_pt(canvas.resolved_viewport.is_compact);
    let mut pending = Vec::with_capacity(resolved.len());

    for rl in resolved {
        let axis_pos_f64 = f64::from(rl.axis_pos_pt.get());
        let stroke = ChartStroke {
            color: rl.color,
            width: pt_non_neg_from_f64("ref_line.width", ref_stroke_w)?,
            style: rl.line_style,
        };
        let slots = RefLabelSlot::for_span(rl.span_orientation);
        let before_len = outcome.mark_label_boxes.len();
        if let Some(label_text) = rl.inline_label {
            place_scored_inline_label(
                canvas,
                env,
                InlineLabelRequest {
                    text: label_text,
                    color: InlineLabelColor::Fixed(rl.color),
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
            span_orientation: rl.span_orientation,
            axis_pos_pt: rl.axis_pos_pt,
            stroke,
            own_label_idx,
        });

        // Record full plot-span segment after scoring this line's own inline label so a line
        // never penalizes its own label while subsequent mark labels and callouts avoid it.
        let full_seg = match rl.span_orientation {
            AxisSpanOrientation::Horizontal => Segment2D {
                x1: env.plot_aabb.left,
                y1: axis_pos_f64,
                x2: env.plot_aabb.right,
                y2: axis_pos_f64,
            },
            AxisSpanOrientation::Vertical => Segment2D {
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

/// Pass 3: categorical `referenceLine` marks delegating to `render_resolved_reference_lines`.
pub(super) fn render_reference_lines(
    ctx: &mut CartesianPlotContext<'_>,
    ref_lines: &[&ReferenceLineMark],
    env: &MarkRenderEnv<'_>,
    active_obstacles: &mut Option<SeriesObstacles>,
    hard_obstacles: &mut Vec<Aabb>,
    outcome: &mut OverlayMarksOutcome,
) -> Result<Vec<PendingReferenceLine>, ChartError> {
    let (d_min, d_max) = ctx.value_scale.domain();
    let span_orientation = match ctx.orientation {
        ChartOrientation::Vertical => AxisSpanOrientation::Horizontal,
        ChartOrientation::Horizontal => AxisSpanOrientation::Vertical,
    };
    let mut resolved = Vec::with_capacity(ref_lines.len());
    for &rl in ref_lines {
        let val = normalize_f64_zero(rl.value);
        if val < d_min || val > d_max {
            outcome.clip_state = ChartClipState::Clipped;
            continue;
        }
        resolved.push(ResolvedReferenceLine {
            span_orientation,
            axis_pos_pt: ctx.value_scale.map(val)?,
            color: resolve_reference_line_color(rl.color, ctx.theme),
            line_style: rl.line_style.unwrap_or(StrokeStyle::Dashed),
            inline_label: inline_label(rl.label.as_deref(), rl.label_placement),
        });
    }
    render_resolved_reference_lines(
        &mut PlotCanvas::from_cartesian(ctx),
        &resolved,
        env.as_canvas_env(),
        active_obstacles,
        hard_obstacles,
        outcome,
    )
}
