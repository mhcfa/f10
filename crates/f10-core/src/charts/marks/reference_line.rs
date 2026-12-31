//! `referenceLine` and `categoryLine` overlay mark rendering (4-slot inline label placement and
//! deferred label-gap breaking).

use crate::charts::cartesian::{CartesianPlotContext, ChartOrientation};
use crate::charts::marks::bar_label::{
    PrimaryLabelPlacementState, PrimaryLabelTable, RelocationEnv, try_relocate_bar_label_crown,
};
use crate::charts::marks::common::{
    CanvasMarkEnv, InlineLabelColor, InlineLabelRequest, MARK_LABEL_EDGE_INSET_PT,
    MARK_LABEL_WEIGHT, MarkRenderEnv, PlotCanvas, inline_label, mark_label_gap_pt,
    place_scored_inline_label,
};
use crate::charts::marks::geom::{
    Aabb, AxisSpanOrientation, Segment2D, SeriesObstacles, break_axis_aligned_intervals,
};
use crate::charts::marks::{
    CategoryLineMark, CategoryLinePosition, OverlayMarksOutcome, ReferenceLineMark,
    resolve_reference_line_color,
};
use crate::charts::scales::normalize_f64_zero;
use crate::charts::scene::{
    ChartClipState, ChartError, ChartPrimitive, ChartStroke, ChartTextAnchor, ChartTextBaseline,
    LabeledRect, pt_from_f64, pt_non_neg_from_f64,
};
use crate::charts::tag::{ChartPart, ChartTag, ChartTarget};
use crate::charts::theme::ResolvedChartViewport;
use crate::geometry::{Point, Pt, Rect};
use crate::spec::{Rgba, StrokeStyle};

pub(crate) const REF_LINE_WIDTH_REGULAR: Pt = Pt::from_positive_const(1.0);
const REF_LINE_WIDTH_COMPACT: Pt = Pt::from_positive_const(0.75);

/// Horizontal clearance padding around a vertical `referenceLine` stroke when testing whether
/// an outside horizontal bar label should relocate inside its host bar (`0.5 * stroke_w + 1.5pt`).
pub(crate) const REF_LINE_AVOID_PAD_PT: f64 = 1.5;

pub(crate) const fn ref_line_stroke_width_pt(resolved_vp: ResolvedChartViewport) -> f64 {
    if resolved_vp.is_compact {
        REF_LINE_WIDTH_COMPACT.get() as f64
    } else {
        REF_LINE_WIDTH_REGULAR.get() as f64
    }
}

/// Counts vertical `referenceLine` X coordinates whose avoidance band (`ref_x +/- half_band`)
/// overlaps `aabb` horizontally.
pub(crate) fn count_vertical_ref_line_crossings(
    aabb: Aabb,
    ref_xs: &[f64],
    half_band: f64,
) -> usize {
    ref_xs
        .iter()
        .filter(|&&ref_x| aabb.right > ref_x - half_band && aabb.left < ref_x + half_band)
        .count()
}

pub(super) struct ResolvedReferenceLine<'a> {
    pub(super) mark_index: usize,
    pub(super) span_orientation: AxisSpanOrientation,
    pub(super) axis_pos_pt: Pt,
    pub(super) color: Rgba,
    pub(super) line_style: StrokeStyle,
    pub(super) inline_label: Option<&'a str>,
}

pub(super) struct PendingReferenceLine {
    pub(super) mark_index: usize,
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
    mark_index: usize,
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
    let mut lines = Vec::with_capacity(segments.len());
    for (seg_start, seg_end) in segments {
        lines.push(ChartPrimitive::Line {
            start: make_ref_line_point(span_orientation, axis_pos_pt, seg_start),
            end: make_ref_line_point(span_orientation, axis_pos_pt, seg_end),
            stroke,
        });
    }
    ChartPrimitive::push_tagged(
        clipped_primitives,
        ChartTag::target(ChartTarget::Mark { mark_index }, ChartPart::Stroke, None),
        lines,
    );
    Ok(())
}

/// Splices deferred gap-broken `referenceLine` and `categoryLine` segments into `clipped_primitives` at `insert_idx`.
pub(super) fn splice_reference_line_segments<'a>(
    clipped_primitives: &mut Vec<ChartPrimitive>,
    insert_idx: usize,
    pending_ref_lines: Vec<PendingReferenceLine>,
    plot_aabb: Aabb,
    primary_label_boxes: impl Iterator<Item = &'a Rect> + Clone,
    mark_label_boxes: &'a [LabeledRect],
) -> Result<(), ChartError> {
    if pending_ref_lines.is_empty() {
        return Ok(());
    }
    let mut ref_line_prims = Vec::with_capacity(pending_ref_lines.len());
    for pending in pending_ref_lines {
        let other_mark_labels = mark_label_boxes
            .iter()
            .enumerate()
            .filter_map(|(idx, entry)| (pending.own_label_idx != Some(idx)).then_some(&entry.rect));
        emit_reference_line_segments(
            &mut ref_line_prims,
            pending.mark_index,
            pending.span_orientation,
            plot_aabb,
            pending.axis_pos_pt,
            pending.stroke,
            primary_label_boxes.clone().chain(other_mark_labels),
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
        let [s0, s1, s2, s3] = RefLabelSlot::for_span(rl.span_orientation);
        let before_len = outcome.mark_label_boxes.len();
        if let Some(label_text) = rl.inline_label {
            place_scored_inline_label(
                canvas,
                env,
                InlineLabelRequest {
                    mark_index: rl.mark_index,
                    text: label_text,
                    #[cfg(any(feature = "raster", test))]
                    numeric: None,
                    color: InlineLabelColor::Fixed(rl.color),
                    weight: MARK_LABEL_WEIGHT,
                    tnum: false,
                    backdrop_field: "ref_label.backdrop",
                    series_obstacles: active_obstacles.as_ref().unwrap_or(env.series_obstacles),
                },
                hard_obstacles,
                outcome,
                |_| {
                    Ok([
                        s0.geometry(env.plot_aabb, axis_pos_f64, ref_gap)?,
                        s1.geometry(env.plot_aabb, axis_pos_f64, ref_gap)?,
                        s2.geometry(env.plot_aabb, axis_pos_f64, ref_gap)?,
                        s3.geometry(env.plot_aabb, axis_pos_f64, ref_gap)?,
                    ])
                },
            )?;
        }
        let own_label_idx = (outcome.mark_label_boxes.len() > before_len).then_some(before_len);
        pending.push(PendingReferenceLine {
            mark_index: rl.mark_index,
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

/// Relocates outside horizontal bar value labels inside their host bar end (with WCAG-contrasting
/// text) whenever they cross an in-range vertical `referenceLine` avoidance band (`0.5 * stroke_w +
/// 1.5pt`) and inside placement strictly reduces reference-line crossings.
fn relocate_horizontal_bar_labels_off_reference_lines(
    ctx: &mut CartesianPlotContext<'_>,
    resolved: &[ResolvedReferenceLine<'_>],
    env: &MarkRenderEnv<'_>,
    marker_obstacles: &[Aabb],
    primary_labels: &mut PrimaryLabelTable<'_>,
    hard_obstacles: &mut [Aabb],
) -> Result<(), ChartError> {
    if resolved.is_empty() || !primary_labels.has_bar_hosts || !ctx.orientation.is_horizontal() {
        return Ok(());
    }

    let ref_xs: Vec<f64> = resolved
        .iter()
        .filter_map(|rl| match rl.span_orientation {
            AxisSpanOrientation::Vertical => Some(f64::from(rl.axis_pos_pt.get())),
            AxisSpanOrientation::Horizontal => None,
        })
        .collect();
    if ref_xs.is_empty() {
        return Ok(());
    }
    let ref_half_band =
        0.5 * ref_line_stroke_width_pt(ctx.resolved_viewport) + REF_LINE_AVOID_PAD_PT;

    for i in 0..primary_labels.len() {
        let Some((host, state)) = primary_labels.slots.get(i).and_then(|slot| {
            slot.host
                .zip(primary_labels.text_prim_idx(i))
                .map(|(h, _)| (h, slot.state))
        }) else {
            continue;
        };
        if state != PrimaryLabelPlacementState::Original || !host.placement.is_horizontal() {
            continue;
        }
        let Some(raw_rect) = primary_labels.rect(i) else {
            continue;
        };
        let raw_aabb = Aabb::from_rect(raw_rect);
        if raw_aabb.bottom <= env.plot_aabb.top || raw_aabb.top >= env.plot_aabb.bottom {
            continue;
        }
        let out_crossings = count_vertical_ref_line_crossings(raw_aabb, &ref_xs, ref_half_band);
        if out_crossings == 0 {
            continue;
        }

        let reloc_env = RelocationEnv {
            resolved_vp: ctx.resolved_viewport,
            theme: ctx.theme,
            viewport_aabb: env.viewport_aabb,
            marker_obstacles,
            line_overlay_segments: &[],
            hard_obstacles,
            series_bar_rects: &env.series_obstacles.rects,
        };
        let Some(relocated) =
            try_relocate_bar_label_crown(host, primary_labels.obs_idx(i), reloc_env)?
        else {
            continue;
        };
        let in_crossings =
            count_vertical_ref_line_crossings(relocated.effective, &ref_xs, ref_half_band);
        if in_crossings < out_crossings {
            primary_labels.apply_relocation(
                i,
                relocated,
                PrimaryLabelPlacementState::RelocatedCrown,
                &mut ctx.unclipped_primitives,
                hard_obstacles,
            );
        }
    }
    Ok(())
}

/// Borrowed Step 4 line mark preserving `marks` declaration order across value-axis
/// `referenceLine` and category-axis `categoryLine` overlays.
pub(super) enum AxisLineMark<'a> {
    Reference(&'a ReferenceLineMark),
    Category(&'a CategoryLineMark),
}

/// Bar-label and marker-obstacle state threaded from `render_overlay_marks` into
/// `render_reference_lines` for horizontal bar-label relocation off vertical reference lines.
pub(super) struct ReferenceLineRelocationCtx<'a, 'b> {
    pub(super) primary_labels: &'a mut PrimaryLabelTable<'b>,
    pub(super) marker_obstacles: &'a [Aabb],
}

/// Step 4: categorical `referenceLine` and `categoryLine` marks resolved in `marks` declaration
/// order and delegated to `render_resolved_reference_lines`.
pub(super) fn render_reference_lines(
    ctx: &mut CartesianPlotContext<'_>,
    line_marks: &[(usize, AxisLineMark<'_>)],
    env: &MarkRenderEnv<'_>,
    reloc_ctx: ReferenceLineRelocationCtx<'_, '_>,
    active_obstacles: &mut Option<SeriesObstacles>,
    hard_obstacles: &mut Vec<Aabb>,
    outcome: &mut OverlayMarksOutcome,
) -> Result<Vec<PendingReferenceLine>, ChartError> {
    let (d_min, d_max) = ctx.value_scale.domain();
    let (val_span_orientation, cat_span_orientation) = match ctx.orientation {
        ChartOrientation::Vertical => (
            AxisSpanOrientation::Horizontal,
            AxisSpanOrientation::Vertical,
        ),
        ChartOrientation::Horizontal => (
            AxisSpanOrientation::Vertical,
            AxisSpanOrientation::Horizontal,
        ),
    };
    let mut resolved = Vec::with_capacity(line_marks.len());
    for &(mark_index, ref mark) in line_marks {
        match *mark {
            AxisLineMark::Reference(rl) => {
                let val = normalize_f64_zero(rl.value);
                if val < d_min || val > d_max {
                    outcome.clip_state = ChartClipState::Clipped;
                    continue;
                }
                resolved.push(ResolvedReferenceLine {
                    mark_index,
                    span_orientation: val_span_orientation,
                    axis_pos_pt: ctx.value_scale.map(val)?,
                    color: resolve_reference_line_color(rl.color, ctx.theme),
                    line_style: rl.line_style.unwrap_or(StrokeStyle::Dashed),
                    inline_label: inline_label(rl.label.as_deref(), rl.label_placement),
                });
            }
            AxisLineMark::Category(cl) => {
                let axis_pos_pt = match cl.position {
                    CategoryLinePosition::Start => ctx.category_scale.slot_start(cl.category_index),
                    CategoryLinePosition::Center => ctx.category_scale.center(cl.category_index),
                    CategoryLinePosition::End => ctx.category_scale.slot_end(cl.category_index),
                }
                .ok_or_else(|| ChartError::InvalidInput {
                    field: "marks",
                    message: format!(
                        "categoryLine category_index {} out of band scale bounds",
                        cl.category_index
                    ),
                })?;
                resolved.push(ResolvedReferenceLine {
                    mark_index,
                    span_orientation: cat_span_orientation,
                    axis_pos_pt,
                    color: resolve_reference_line_color(cl.color, ctx.theme),
                    line_style: cl.line_style.unwrap_or(StrokeStyle::Dashed),
                    inline_label: inline_label(cl.label.as_deref(), cl.label_placement),
                });
            }
        }
    }
    relocate_horizontal_bar_labels_off_reference_lines(
        ctx,
        &resolved,
        env,
        reloc_ctx.marker_obstacles,
        reloc_ctx.primary_labels,
        hard_obstacles,
    )?;
    render_resolved_reference_lines(
        &mut PlotCanvas::from_cartesian(ctx),
        &resolved,
        env.as_canvas_env(),
        active_obstacles,
        hard_obstacles,
        outcome,
    )
}
