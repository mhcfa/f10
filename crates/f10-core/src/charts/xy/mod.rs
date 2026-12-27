//! Shared dual-linear XY chart engine supporting `scatter`, `bubble`, and `xyLines` presets.

pub mod bubble;
pub mod lines;
pub mod scatter;

use std::cmp::Ordering;

use crate::charts::cartesian::{ValueDomainMode, XyPlotContext};
use crate::charts::marks::{
    Aabb, AxisLimitKind, LabelSlotScore, SeriesObstacles, XyAxisLimitKinds, emit_label_backdrop,
    point_marker_label_candidates, score_label_slot,
};
use crate::charts::scales::{normalize_f64_zero, validate_multiline_chart_text};
use crate::charts::scene::{
    ChartClipState, ChartError, ChartPrimitive, ChartTextAnchor, ChartTextBaseline,
    ChartTextRenderStyle, LabeledRect, MeasuredMultilineText, chart_text_block_aabb,
    layout_multiline_text, measure_multiline_text,
};
use crate::charts::tag::{ChartPart, ChartTag, ChartTarget};
use crate::charts::theme::ChartTheme;
use crate::geometry::{Point, Rect};
use crate::spec::Rgba;
use crate::text::{FontMeasurer, MissingGlyph, TextMeasureStyle};

/// Auto-domain data headroom fraction for `scatter` axes when explicit limits are omitted.
pub(crate) const SCATTER_AUTO_PAD_FRACTION: f64 = 0.05;

/// Auto-domain data headroom fraction for `bubble` axes when explicit limits are omitted.
pub(crate) const BUBBLE_AUTO_PAD_FRACTION: f64 = 0.12;

pub(super) const POINT_LABEL_WEIGHT: u16 = 500;
pub(super) const XY_COLLISION_PREFIX: &str = "chart labels overlap";

#[derive(Debug, Clone)]
pub(super) struct PreparedPointLabel {
    pub(super) target: ChartTarget,
    pub(super) measured: MeasuredMultilineText,
}

#[derive(Clone, Copy)]
pub(super) struct PointLabelEnv<'a> {
    pub(super) plot_aabb: Aabb,
    pub(super) viewport_aabb: Aabb,
    pub(super) series_obstacles: &'a SeriesObstacles,
}

/// Computes Pass-1-deterministic auto-domain headroom values for an XY axis before
/// `solve_value_domain`.
///
/// Returns `Ok(Vec::new())` on degenerate zero-span inputs so `compute_nice_linear_domain`
/// applies its standard expansion. Under `ZeroAnchored`, preserves `0.0` strictly when all
/// data values share one sign.
pub(crate) fn compute_xy_auto_headroom(
    values: &[f64],
    mode: ValueDomainMode,
    pad_fraction: f64,
    field: &'static str,
) -> Result<Vec<f64>, ChartError> {
    let mut min_v = f64::INFINITY;
    let mut max_v = f64::NEG_INFINITY;
    let mut saw_any = false;
    for &raw in values {
        if !raw.is_finite() {
            return Err(ChartError::InvalidInput {
                field,
                message: format!("auto-domain value must be finite (got {raw})"),
            });
        }
        let v = normalize_f64_zero(raw);
        saw_any = true;
        if v < min_v {
            min_v = v;
        }
        if v > max_v {
            max_v = v;
        }
    }
    if !saw_any {
        return Err(ChartError::InvalidInput {
            field,
            message: "at least one finite domain value is required".to_owned(),
        });
    }

    let (lo, hi) = match mode {
        ValueDomainMode::AutoFit => (min_v, max_v),
        ValueDomainMode::ZeroAnchored => (min_v.min(0.0), max_v.max(0.0)),
    };
    let span = hi - lo;
    if !span.is_finite() {
        return Err(ChartError::InvalidInput {
            field,
            message: "auto-domain span overflows finite f64 range".to_owned(),
        });
    }
    if span == 0.0 {
        return Ok(Vec::new());
    }
    let pad = span * pad_fraction;
    if !pad.is_finite() {
        return Err(ChartError::InvalidInput {
            field,
            message: "auto-domain headroom overflows finite f64 range".to_owned(),
        });
    }

    let (pad_lo, pad_hi) = match mode {
        ValueDomainMode::AutoFit => (true, true),
        ValueDomainMode::ZeroAnchored => {
            if min_v >= 0.0 {
                (false, true)
            } else if max_v <= 0.0 {
                (true, false)
            } else {
                (true, true)
            }
        }
    };

    let mut extra = Vec::with_capacity(usize::from(pad_lo) + usize::from(pad_hi));
    if pad_lo {
        let padded = lo - pad;
        if !padded.is_finite() {
            return Err(ChartError::InvalidInput {
                field,
                message: "lower auto-domain headroom overflows finite f64 range".to_owned(),
            });
        }
        extra.push(normalize_f64_zero(padded));
    }
    if pad_hi {
        let padded = hi + pad;
        if !padded.is_finite() {
            return Err(ChartError::InvalidInput {
                field,
                message: "upper auto-domain headroom overflows finite f64 range".to_owned(),
            });
        }
        extra.push(normalize_f64_zero(padded));
    }
    Ok(extra)
}

pub(super) fn build_xy_extra_domain_values(
    values: &[f64],
    explicit_lim: Option<(f64, f64)>,
    mode: ValueDomainMode,
    pad_fraction: f64,
    mark_values: Vec<f64>,
    field: &'static str,
) -> Result<Vec<f64>, ChartError> {
    if explicit_lim.is_some() {
        return Ok(Vec::new());
    }
    let mut extra = compute_xy_auto_headroom(values, mode, pad_fraction, field)?;
    extra.extend(mark_values);
    Ok(extra)
}

pub(super) fn resolve_series_color(
    explicit: Option<Rgba>,
    series_idx: usize,
    theme: &ChartTheme,
) -> Rgba {
    explicit.unwrap_or_else(|| {
        theme
            .series
            .get(series_idx % theme.series.len())
            .copied()
            .unwrap_or(theme.label_color)
    })
}

pub(super) fn validate_xy_coord(
    series_idx: usize,
    point_idx: usize,
    coord: &str,
    raw: f64,
) -> Result<f64, ChartError> {
    if !raw.is_finite() {
        return Err(ChartError::InvalidInput {
            field: "series",
            message: format!(
                "series[{series_idx}].points[{point_idx}].{coord} must be finite (got {raw})"
            ),
        });
    }
    Ok(normalize_f64_zero(raw))
}

pub(super) fn premeasure_point_label(
    label: Option<&str>,
    series_idx: usize,
    point_idx: usize,
    style: &TextMeasureStyle<'_>,
    fonts: &dyn FontMeasurer,
    missing_glyphs: &mut Vec<MissingGlyph>,
) -> Result<Option<PreparedPointLabel>, ChartError> {
    let Some(text) = label else {
        return Ok(None);
    };
    validate_multiline_chart_text(
        "series",
        &format!("series[{series_idx}].points[{point_idx}].label"),
        text,
    )?;
    let measured = measure_multiline_text(text, style, fonts, missing_glyphs)?;
    Ok(Some(PreparedPointLabel {
        target: ChartTarget::XyPoint {
            series_index: series_idx,
            point_index: point_idx,
        },
        measured,
    }))
}

pub(super) fn clamp_marker_aabb(
    cx: f64,
    cy: f64,
    obstacle_r: f64,
    plot_aabb: Aabb,
) -> Option<Aabb> {
    let vis_l = (cx - obstacle_r).clamp(plot_aabb.left, plot_aabb.right);
    let vis_r = (cx + obstacle_r).clamp(plot_aabb.left, plot_aabb.right);
    let vis_t = (cy - obstacle_r).clamp(plot_aabb.top, plot_aabb.bottom);
    let vis_b = (cy + obstacle_r).clamp(plot_aabb.top, plot_aabb.bottom);
    (vis_r > vis_l && vis_b > vis_t).then_some(Aabb::from_ltrb(vis_l, vis_t, vis_r, vis_b))
}

pub(super) fn check_point_in_bounds(
    x: f64,
    y: f64,
    ctx: &mut XyPlotContext<'_>,
    limits: XyAxisLimitKinds,
) -> bool {
    let (x_min, x_max) = ctx.x_scale.domain();
    let (y_min, y_max) = ctx.y_scale.domain();
    let x_out = x < x_min || x > x_max;
    let y_out = y < y_min || y > y_max;
    if x_out && limits.x == AxisLimitKind::Explicit {
        ctx.clip_state = ChartClipState::Clipped;
    }
    if y_out && limits.y == AxisLimitKind::Explicit {
        ctx.clip_state = ChartClipState::Clipped;
    }
    !x_out && !y_out
}

pub(super) fn place_perimeter_point_label(
    ctx: &mut XyPlotContext<'_>,
    label: &PreparedPointLabel,
    anchor: (f64, f64),
    offset: f64,
    env: PointLabelEnv<'_>,
    hard_obstacles: &mut Vec<Aabb>,
    primary_label_boxes: &mut Vec<LabeledRect>,
) -> Result<(), ChartError> {
    let is_compact = ctx.resolved_viewport.is_compact;
    let value_size = ctx.resolved_viewport.typography.value_size;
    let candidates = point_marker_label_candidates(anchor.0, anchor.1, offset)?;

    let mut best: Option<(
        Point,
        ChartTextAnchor,
        ChartTextBaseline,
        Rect,
        Aabb,
        bool,
        LabelSlotScore,
    )> = None;
    for (slot_idx, (pos, text_anchor, baseline)) in candidates.into_iter().enumerate() {
        let rect = chart_text_block_aabb(pos, text_anchor, baseline, label.measured.block)?;
        let cand = Aabb::from_rect(rect);
        let (effective, needs_backdrop, score) = score_label_slot(
            cand,
            env.viewport_aabb,
            env.plot_aabb,
            hard_obstacles,
            env.series_obstacles,
            is_compact,
            slot_idx,
        );
        let is_better = match best {
            None => true,
            Some((_, _, _, _, _, _, best_score)) => score.cmp_lex(&best_score) == Ordering::Less,
        };
        if is_better {
            best = Some((
                pos,
                text_anchor,
                baseline,
                rect,
                effective,
                needs_backdrop,
                score,
            ));
        }
    }

    if let Some((pos, text_anchor, baseline, text_rect, effective, needs_backdrop, _)) = best {
        let recorded_rect = if needs_backdrop {
            let pill_rect = effective.to_rect("point_label.backdrop")?;
            emit_label_backdrop(
                &mut ctx.unclipped_primitives,
                pill_rect,
                ctx.theme.callout_fill,
                label.target.clone(),
            )?;
            pill_rect
        } else {
            text_rect
        };
        primary_label_boxes.push(LabeledRect {
            rect: recorded_rect,
            text: label.measured.text.clone(),
        });
        hard_obstacles.push(Aabb::from_rect(recorded_rect));
        let (leaves, _) = layout_multiline_text(
            &label.measured,
            pos,
            text_anchor,
            baseline,
            ChartTextRenderStyle {
                size: value_size,
                weight: POINT_LABEL_WEIGHT,
                italic: false,
                tnum: false,
                color: ctx.theme.label_color,
            },
        )?;
        ChartPrimitive::push_tagged(
            &mut ctx.unclipped_primitives,
            ChartTag::target(label.target.clone(), ChartPart::Label, None),
            leaves,
        );
    }
    Ok(())
}
