//! `referenceLine` overlay mark rendering (4-slot inline label placement and label-gap breaking).

use crate::charts::cartesian::{CartesianPlotContext, ChartOrientation};
use crate::charts::marks::common::{
    InlineLabelColor, InlineLabelRequest, MARK_LABEL_EDGE_INSET_PT, MarkRenderEnv, inline_label,
    mark_label_gap_pt, place_scored_inline_label,
};
use crate::charts::marks::geom::{Aabb, Segment2D, SeriesObstacles};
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
const REF_LINE_BREAK_PAD_ALONG_PT: f64 = 1.5;
const REF_LINE_BREAK_PAD_PERP_PT: f64 = 0.5;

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

/// Breaks `[span_start, span_end]` around any label box whose perpendicular extent intersects the
/// stroke band (`0.5 * stroke_w + 0.5pt`), padded by `1.5pt` along the line axis.
fn break_reference_line_intervals<'a>(
    orientation: ChartOrientation,
    span_start: f64,
    span_end: f64,
    axis_pos_f64: f64,
    ref_stroke_w: f64,
    label_boxes: impl Iterator<Item = &'a Rect>,
) -> Result<Vec<(Pt, Pt)>, ChartError> {
    let band_half = 0.5 * ref_stroke_w + REF_LINE_BREAK_PAD_PERP_PT;
    let band_lo = axis_pos_f64 - band_half;
    let band_hi = axis_pos_f64 + band_half;

    let mut gaps: Vec<(f64, f64)> = Vec::new();
    for &rect in label_boxes {
        let lb = Aabb::from_rect(rect);
        let (perp_lo, perp_hi, along_lo, along_hi) = match orientation {
            ChartOrientation::Vertical => (lb.top, lb.bottom, lb.left, lb.right),
            ChartOrientation::Horizontal => (lb.left, lb.right, lb.top, lb.bottom),
        };
        if perp_hi > band_lo && perp_lo < band_hi {
            let start = (along_lo - REF_LINE_BREAK_PAD_ALONG_PT).clamp(span_start, span_end);
            let end = (along_hi + REF_LINE_BREAK_PAD_ALONG_PT).clamp(span_start, span_end);
            if end > start {
                gaps.push((start, end));
            }
        }
    }

    if gaps.is_empty() {
        let (start_field, end_field) = match orientation {
            ChartOrientation::Vertical => ("ref_line.left", "ref_line.right"),
            ChartOrientation::Horizontal => ("ref_line.top", "ref_line.bottom"),
        };
        return Ok(vec![(
            pt_from_f64(start_field, span_start)?,
            pt_from_f64(end_field, span_end)?,
        )]);
    }

    gaps.sort_by(|a, b| a.0.total_cmp(&b.0).then_with(|| a.1.total_cmp(&b.1)));
    let mut segments = Vec::with_capacity(gaps.len() + 1);
    let mut cursor = span_start;
    for (gap_start, gap_end) in gaps {
        if gap_start > cursor {
            let seg_start = pt_from_f64("ref_line.seg_start", cursor)?;
            let seg_end = pt_from_f64("ref_line.seg_end", gap_start)?;
            if seg_end.get() > seg_start.get() {
                segments.push((seg_start, seg_end));
            }
        }
        cursor = cursor.max(gap_end);
    }
    if span_end > cursor {
        let seg_start = pt_from_f64("ref_line.seg_start", cursor)?;
        let seg_end = pt_from_f64("ref_line.seg_end", span_end)?;
        if seg_end.get() > seg_start.get() {
            segments.push((seg_start, seg_end));
        }
    }
    Ok(segments)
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
    let (span_start, span_end) = match orientation {
        ChartOrientation::Vertical => (plot_aabb.left, plot_aabb.right),
        ChartOrientation::Horizontal => (plot_aabb.top, plot_aabb.bottom),
    };
    let segments = break_reference_line_intervals(
        orientation,
        span_start,
        span_end,
        f64::from(axis_pos_pt.get()),
        f64::from(stroke.width.get()),
        label_boxes,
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
