//! Sparse polyline segmentation, `f64` vertical slab clipping, and haloed marker emission.

use crate::charts::cartesian::CartesianPlotContext;
use crate::charts::marks::{Aabb, AxisLimitKind, Segment2D, SeriesObstacles};
use crate::charts::scales::{LinearScale, normalize_f64_zero};
use crate::charts::scene::{
    ChartClipState, ChartError, ChartMarkerShape, ChartPrimitive, ChartStroke, PathCommand,
    marker_optical_half_extent, marker_primitive, pt_from_f64, pt_non_neg_from_f64,
};
use crate::charts::tag::{ChartGeometryAnchor, ChartPart, ChartTag, ChartTarget};
use crate::geometry::{Point, Pt};
use crate::spec::{LineGapMode, Rgba, StrokeStyle};

use super::{PreparedSeries, category_center};

const LINE_STROKE_REGULAR_PT: f64 = 1.75;
const LINE_STROKE_COMPACT_PT: f64 = 1.4;
const LINE_MARKER_RADIUS_REGULAR_PT: f64 = 3.0;
const LINE_MARKER_RADIUS_COMPACT_PT: f64 = 2.5;
pub(crate) const MARKER_HALO_STROKE_PT: f64 = 0.75;

pub(crate) const fn line_stroke_width_pt(is_compact: bool) -> f64 {
    if is_compact {
        LINE_STROKE_COMPACT_PT
    } else {
        LINE_STROKE_REGULAR_PT
    }
}

pub(crate) const fn line_marker_radius_pt(is_compact: bool) -> f64 {
    if is_compact {
        LINE_MARKER_RADIUS_COMPACT_PT
    } else {
        LINE_MARKER_RADIUS_REGULAR_PT
    }
}

/// Borrowed view over a sparse vertical line series shared by `multiScenarioLines` and
/// `lineOverlay`.
#[derive(Debug, Clone, Copy)]
pub(crate) struct SparseLineSeriesView<'a> {
    pub values: &'a [Option<f64>],
    pub color: Rgba,
    pub line_style: StrokeStyle,
    pub marker: Option<ChartMarkerShape>,
    pub target: &'a ChartTarget,
}

/// Emits one sparse vertical polyline clipped in overflow-safe `f64` against `value_scale`'s
/// domain, recording drawn segments into `obstacles` and returning `ChartClipState::Clipped` iff
/// `limit_kind == AxisLimitKind::Explicit` and any non-null point lies outside `[d_min, d_max]`.
pub(crate) fn emit_sparse_polyline(
    ctx: &mut CartesianPlotContext<'_>,
    series: SparseLineSeriesView<'_>,
    gap_mode: LineGapMode,
    value_scale: &LinearScale,
    limit_kind: AxisLimitKind,
    line_width_pt: Pt,
    obstacles: &mut SeriesObstacles,
) -> Result<ChartClipState, ChartError> {
    let (d_min, d_max) = value_scale.domain();
    let stroke = ChartStroke {
        color: series.color,
        width: line_width_pt,
        style: series.line_style,
    };
    let mut stroke_primitives: Vec<ChartPrimitive> = Vec::new();
    let mut chain: Vec<Point> = Vec::new();
    let mut prev_point: Option<(f64, f64)> = None;
    let mut clip_state = ChartClipState::Unclipped;

    for (idx, opt_val) in series.values.iter().enumerate() {
        match opt_val {
            Some(raw_val) => {
                let val = normalize_f64_zero(*raw_val);
                if limit_kind == AxisLimitKind::Explicit && (val < d_min || val > d_max) {
                    clip_state = ChartClipState::Clipped;
                }
                let x_f64 = f64::from(category_center(ctx, idx)?.get());
                if let Some((prev_x, prev_val)) = prev_point {
                    if let Some(((cx0, cv0), (cx1, cv1))) =
                        clip_segment_to_value_slab(prev_x, prev_val, x_f64, val, d_min, d_max)
                    {
                        let p0 = Point {
                            x: pt_from_f64("line.x", cx0)?,
                            y: value_scale.map(cv0)?,
                        };
                        let p1 = Point {
                            x: pt_from_f64("line.x", cx1)?,
                            y: value_scale.map(cv1)?,
                        };
                        if p1 != p0 {
                            obstacles.segments.push(Segment2D {
                                x1: f64::from(p0.x.get()),
                                y1: f64::from(p0.y.get()),
                                x2: f64::from(p1.x.get()),
                                y2: f64::from(p1.y.get()),
                            });
                        }
                        if chain.last().copied() == Some(p0) {
                            if p1 != p0 {
                                chain.push(p1);
                            }
                        } else {
                            flush_polyline_chain(&mut stroke_primitives, &mut chain, stroke);
                            chain.push(p0);
                            if p1 != p0 {
                                chain.push(p1);
                            }
                        }
                    } else {
                        flush_polyline_chain(&mut stroke_primitives, &mut chain, stroke);
                    }
                }
                prev_point = Some((x_f64, val));
            }
            None => match gap_mode {
                LineGapMode::Break => {
                    flush_polyline_chain(&mut stroke_primitives, &mut chain, stroke);
                    prev_point = None;
                }
                LineGapMode::Connect => {}
            },
        }
    }
    flush_polyline_chain(&mut stroke_primitives, &mut chain, stroke);
    ChartPrimitive::push_tagged(
        &mut ctx.clipped_primitives,
        ChartTag::target(series.target.clone(), ChartPart::Stroke, None),
        stroke_primitives,
    );
    Ok(clip_state)
}

/// Computes the `plot_aabb`-clamped optical obstacle `Aabb` for a sparse line/overlay marker.
pub(crate) fn clamped_sparse_marker_aabb(
    shape: ChartMarkerShape,
    cx: Pt,
    cy: Pt,
    marker_radius_f64: f64,
    plot_aabb: Aabb,
) -> Option<Aabb> {
    let obs_r = marker_obstacle_extent(shape, marker_radius_f64);
    let cx_f64 = f64::from(cx.get());
    let cy_f64 = f64::from(cy.get());
    let vis_l = (cx_f64 - obs_r).clamp(plot_aabb.left, plot_aabb.right);
    let vis_r = (cx_f64 + obs_r).clamp(plot_aabb.left, plot_aabb.right);
    let vis_t = (cy_f64 - obs_r).clamp(plot_aabb.top, plot_aabb.bottom);
    let vis_b = (cy_f64 + obs_r).clamp(plot_aabb.top, plot_aabb.bottom);
    (vis_r > vis_l && vis_b > vis_t).then(|| Aabb::from_ltrb(vis_l, vis_t, vis_r, vis_b))
}

/// Emits optically balanced haloed markers for all in-domain non-null points of `series`,
/// registering `plot_box`-clamped optical marker `Aabb`s into `obstacles`.
pub(crate) fn emit_sparse_markers(
    ctx: &mut CartesianPlotContext<'_>,
    series: SparseLineSeriesView<'_>,
    value_scale: &LinearScale,
    marker_radius_f64: f64,
    marker_radius_pt: Pt,
    marker_halo_stroke: ChartStroke,
    obstacles: &mut SeriesObstacles,
) -> Result<(), ChartError> {
    let Some(shape) = series.marker else {
        return Ok(());
    };
    let (d_min, d_max) = value_scale.domain();
    let plot_aabb = Aabb::from_rect(ctx.plot_box);

    for (idx, opt_val) in series.values.iter().enumerate() {
        let Some(raw_val) = opt_val else {
            continue;
        };
        let val = normalize_f64_zero(*raw_val);
        if val < d_min || val > d_max {
            continue;
        }
        let cx = category_center(ctx, idx)?;
        let cy = value_scale.map(val)?;
        let center = Point { x: cx, y: cy };
        ctx.clipped_primitives.push(ChartPrimitive::tagged_one(
            ChartTag::target(
                series.target.clone(),
                ChartPart::Marker,
                Some(ChartGeometryAnchor::Center(center)),
            ),
            marker_primitive(
                shape,
                center,
                marker_radius_pt,
                series.color,
                Some(marker_halo_stroke),
            )?,
        ));
        if let Some(aabb) = clamped_sparse_marker_aabb(shape, cx, cy, marker_radius_f64, plot_aabb)
        {
            obstacles.rects.push(aabb);
        }
    }
    Ok(())
}

pub(super) fn emit_polylines_and_markers(
    ctx: &mut CartesianPlotContext<'_>,
    prepared_series: &[PreparedSeries],
    gap_mode: LineGapMode,
    limit_kind: AxisLimitKind,
    marker_radius_f64: f64,
) -> Result<SeriesObstacles, ChartError> {
    let value_scale = ctx.value_scale;
    let line_width_pt = pt_non_neg_from_f64(
        "line.width",
        line_stroke_width_pt(ctx.resolved_viewport.is_compact),
    )?;
    let marker_radius_pt = pt_non_neg_from_f64("marker.radius", marker_radius_f64)?;
    let marker_halo_stroke = ChartStroke {
        color: ctx.theme.marker_halo_color,
        width: pt_non_neg_from_f64("marker.halo_width", MARKER_HALO_STROKE_PT)?,
        style: StrokeStyle::Solid,
    };

    let mut series_obstacles = SeriesObstacles::default();

    // 1. Emit sparse polylines with exact f64 vertical slab clipping.
    for s in prepared_series {
        let target = ChartTarget::Series {
            series_index: s.series_idx,
        };
        let view = SparseLineSeriesView {
            values: &s.values,
            color: s.color,
            line_style: s.line_style,
            marker: s.marker,
            target: &target,
        };
        match emit_sparse_polyline(
            ctx,
            view,
            gap_mode,
            value_scale,
            limit_kind,
            line_width_pt,
            &mut series_obstacles,
        )? {
            ChartClipState::Clipped => ctx.clip_state = ChartClipState::Clipped,
            ChartClipState::Unclipped => {}
        }
    }

    // 2. Emit typed point markers with theme.marker_halo_color stroke on top of polylines.
    for s in prepared_series {
        let target = ChartTarget::Series {
            series_index: s.series_idx,
        };
        let view = SparseLineSeriesView {
            values: &s.values,
            color: s.color,
            line_style: s.line_style,
            marker: s.marker,
            target: &target,
        };
        emit_sparse_markers(
            ctx,
            view,
            value_scale,
            marker_radius_f64,
            marker_radius_pt,
            marker_halo_stroke,
            &mut series_obstacles,
        )?;
    }

    Ok(series_obstacles)
}

/// Clips a polyline segment `(x0, v0) -> (x1, v1)` against `[d_min, d_max]` in overflow-safe `f64`
/// data coordinates, preserving exact entry/exit slopes even for `±f64::MAX` values.
pub(crate) fn clip_segment_to_value_slab(
    x0: f64,
    v0: f64,
    x1: f64,
    v1: f64,
    d_min: f64,
    d_max: f64,
) -> Option<((f64, f64), (f64, f64))> {
    if (v0 > d_max && v1 > d_max) || (v0 < d_min && v1 < d_min) {
        return None;
    }

    let half_dv = 0.5 * v1 - 0.5 * v0;
    if half_dv == 0.0 {
        let clamped = normalize_f64_zero(v0.clamp(d_min, d_max));
        return Some(((x0, clamped), (x1, clamped)));
    }

    let t_lo = (0.5 * d_min - 0.5 * v0) / half_dv;
    let t_hi = (0.5 * d_max - 0.5 * v0) / half_dv;
    let (slab_enter, slab_exit, enter_val, exit_val) = if half_dv > 0.0 {
        (t_lo, t_hi, d_min, d_max)
    } else {
        (t_hi, t_lo, d_max, d_min)
    };

    let t0 = 0.0_f64.max(slab_enter);
    let t1 = 1.0_f64.min(slab_exit);
    if t0 > t1 {
        return None;
    }

    let cx0 = x0 + t0 * (x1 - x0);
    let cv0 = if t0 == 0.0 { v0 } else { enter_val };

    let cx1 = x0 + t1 * (x1 - x0);
    let cv1 = if t1 == 1.0 { v1 } else { exit_val };

    Some((
        (
            normalize_f64_zero(cx0),
            normalize_f64_zero(cv0.clamp(d_min, d_max)),
        ),
        (
            normalize_f64_zero(cx1),
            normalize_f64_zero(cv1.clamp(d_min, d_max)),
        ),
    ))
}

pub(crate) fn marker_obstacle_extent(shape: ChartMarkerShape, radius_f64: f64) -> f64 {
    marker_optical_half_extent(shape, radius_f64) + 0.5 * MARKER_HALO_STROKE_PT
}

pub(crate) fn flush_polyline_chain(
    primitives: &mut Vec<ChartPrimitive>,
    chain: &mut Vec<Point>,
    stroke: ChartStroke,
) {
    if chain.len() >= 2 {
        let mut commands = Vec::with_capacity(chain.len());
        for (idx, &pt) in chain.iter().enumerate() {
            if idx == 0 {
                commands.push(PathCommand::MoveTo(pt));
            } else {
                commands.push(PathCommand::LineTo(pt));
            }
        }
        primitives.push(ChartPrimitive::Path {
            commands,
            fill: None,
            stroke: Some(stroke),
        });
    }
    chain.clear();
}
