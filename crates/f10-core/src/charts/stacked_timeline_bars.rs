//! Pure-Rust `stackedTimelineBars` diverging positive/negative stacked bar chart preset.

use std::num::NonZeroUsize;

use crate::charts::bars::{
    BarSeriesInput, PremeasureLabelEntry, TOTAL_LABEL_WEIGHT, ValueLabelHeadroom, VerticalBarLabel,
    VerticalBarRect, VerticalLabelPads, VerticalLabelPlacement, VerticalPlotBounds,
    VerticalPremeasureArgs, apply_vertical_bar_frame_pads, box_legend_entries,
    compute_bar_label_headroom, emit_vertical_bar_label, premeasure_vertical_bar_labels,
    prepare_bar_series, resolve_bar_label,
};
use crate::charts::cartesian::{
    CartesianFrameSpec, ChartLegendLoc, ChartOrientation, ValueDomainMode,
    render_cartesian_frame_with_premeasured, validate_forecast_start,
};
use crate::charts::marks::{
    Aabb, AxisLimitKind, BarLabelHost, BarLabelPlacement, BarObstacleSpan, ChartMark,
    PresetLegendDefault, PrimaryBarLabelHost, PrimaryOverlayContext, SeriesObstacles,
    collect_mark_domain_values, extract_secondary_axis_spec, finalize_overlay_marks_and_collisions,
    resolve_chart_legend, validate_marks,
};
use crate::charts::scales::{normalize_f64_zero, validate_categories};
use crate::charts::scene::{
    ChartClipState, ChartError, ChartOutput, ChartPrimitive, ChartStroke, ChartViewport,
    pt_from_f64, pt_non_neg_from_f64,
};
use crate::charts::theme::ChartTheme;
use crate::format::{ValueFormatSpec, format_number};
use crate::geometry::{Point, Pt, Rect};
use crate::spec::{Rgba, StrokeStyle};
use crate::text::{FontMeasurer, TextMeasureStyle};

/// Categorical band padding fraction (`bar_width = step * (1 - 0.34)`).
pub const STACKED_TIMELINE_BARS_BAND_PADDING: f64 = 0.34;

const SEPARATOR_WIDTH_PT: f64 = 0.5;

/// Bound, theme-token-free input for the `stackedTimelineBars` chart preset.
#[derive(Debug, Clone, PartialEq)]
pub struct StackedTimelineBarsInput {
    pub categories: Vec<String>,
    pub series: Vec<BarSeriesInput>,
    pub forecast_start: Option<usize>,
    pub axis_label: Option<String>,
    pub value_fmt: Option<ValueFormatSpec>,
    pub y_lim: Option<(f64, f64)>,
    pub show_totals: bool,
    pub legend_loc: Option<ChartLegendLoc>,
    pub legend_ncol: Option<NonZeroUsize>,
    pub marks: Vec<ChartMark>,
}

/// Sign direction of a cumulative column stack overflow.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum StackSign {
    Positive,
    Negative,
}

impl StackSign {
    pub(crate) const fn as_str(self) -> &'static str {
        match self {
            Self::Positive => "positive",
            Self::Negative => "negative",
        }
    }
}

/// Exact `(series_idx, category_idx)` attribution for `f64` cumulative stack overflow.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct StackOverflowError {
    pub series_idx: usize,
    pub category_idx: usize,
    pub sign: StackSign,
}

/// Per-column diverging positive, negative, and net cumulative sums shared by Pass 1 and Pass 3.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct StackedColumns {
    pub pos_sums: Vec<f64>,
    pub neg_sums: Vec<f64>,
    pub net_totals: Vec<f64>,
}

impl StackedColumns {
    /// Returns `[pos_sums..., neg_sums...]` for zero-anchored domain and headroom solving.
    pub(crate) fn domain_values(&self) -> Vec<f64> {
        let mut out = Vec::with_capacity(self.pos_sums.len() + self.neg_sums.len());
        out.extend_from_slice(&self.pos_sums);
        out.extend_from_slice(&self.neg_sums);
        out
    }
}

/// Accumulates finite column stacks in declaration order, checking running `pos_sums` and
/// `neg_sums` for IEEE-754 `f64` overflow.
///
/// Callers must guarantee every series slice has length `category_count` and finite entries.
/// Because `pos_sums[i] >= 0.0` and `neg_sums[i] <= 0.0` are both finite, `pos_sums[i] +
/// neg_sums[i]` is guaranteed finite in IEEE-754 arithmetic; `-0.0` is normalized to `+0.0`.
pub(crate) fn accumulate_stacked_columns<'a, I>(
    category_count: usize,
    series_values: I,
) -> Result<StackedColumns, StackOverflowError>
where
    I: IntoIterator<Item = &'a [f64]>,
{
    let mut pos_sums = vec![0.0_f64; category_count];
    let mut neg_sums = vec![0.0_f64; category_count];

    for (series_idx, values) in series_values.into_iter().enumerate() {
        for (category_idx, &raw_val) in values.iter().enumerate() {
            if raw_val > 0.0 {
                if let Some(slot) = pos_sums.get_mut(category_idx) {
                    let next = *slot + raw_val;
                    if !next.is_finite() {
                        return Err(StackOverflowError {
                            series_idx,
                            category_idx,
                            sign: StackSign::Positive,
                        });
                    }
                    *slot = next;
                }
            } else if raw_val < 0.0
                && let Some(slot) = neg_sums.get_mut(category_idx)
            {
                let next = *slot + raw_val;
                if !next.is_finite() {
                    return Err(StackOverflowError {
                        series_idx,
                        category_idx,
                        sign: StackSign::Negative,
                    });
                }
                *slot = next;
            }
        }
    }

    let mut net_totals = Vec::with_capacity(category_count);
    for (pos, neg) in pos_sums.iter().copied().zip(neg_sums.iter().copied()) {
        net_totals.push(normalize_f64_zero(pos + neg));
    }

    Ok(StackedColumns {
        pos_sums,
        neg_sums,
        net_totals,
    })
}

fn total_label_placement(pos_sum: f64, neg_sum: f64) -> VerticalLabelPlacement {
    if pos_sum == 0.0 && neg_sum < 0.0 {
        VerticalLabelPlacement::Below
    } else {
        VerticalLabelPlacement::Above
    }
}

/// Renders a vertical zero-anchored `stackedTimelineBars` chart at the resolved `viewport`.
pub fn render_stacked_timeline_bars(
    spec: &StackedTimelineBarsInput,
    viewport: ChartViewport,
    theme: &ChartTheme,
    fonts: &dyn FontMeasurer,
) -> Result<ChartOutput, ChartError> {
    validate_categories(&spec.categories)?;
    validate_forecast_start(spec.forecast_start, spec.categories.len())?;
    validate_marks(
        &spec.marks,
        spec.categories.len(),
        ChartOrientation::Vertical,
        None,
    )?;

    let resolved_vp = theme.resolve_viewport(viewport)?;
    let prepared_series = prepare_bar_series(&spec.series, spec.categories.len(), theme)?;

    let stacked = accumulate_stacked_columns(
        spec.categories.len(),
        prepared_series.iter().map(|s| s.values.as_slice()),
    )
    .map_err(|err| ChartError::InvalidInput {
        field: "series",
        message: format!(
            "series[{}].values[{}] causes cumulative {} sum overflow at category {}",
            err.series_idx,
            err.category_idx,
            err.sign.as_str(),
            err.category_idx
        ),
    })?;
    let domain_values = stacked.domain_values();

    let (extra_domain_values, mark_domain_values) = if spec.y_lim.is_some() {
        (Vec::new(), Vec::new())
    } else {
        let headroom = if spec.show_totals {
            ValueLabelHeadroom::Enabled
        } else {
            ValueLabelHeadroom::Disabled
        };
        let mut extra = compute_bar_label_headroom(&domain_values, headroom, "series")?;
        let mark_vals = collect_mark_domain_values(&spec.marks)?;
        extra.extend_from_slice(&mark_vals);
        (extra, mark_vals)
    };

    let mut label_pads = if spec.show_totals {
        premeasure_vertical_bar_labels(
            &VerticalPremeasureArgs {
                y_lim: spec.y_lim,
                auto_domain_values: &domain_values,
                mark_domain_values: &mark_domain_values,
                capacity: stacked.net_totals.len(),
                resolved_vp,
                theme,
                fonts,
            },
            |_| {
                let value_fmt = spec.value_fmt.as_ref();
                stacked
                    .pos_sums
                    .iter()
                    .zip(&stacked.neg_sums)
                    .zip(&stacked.net_totals)
                    .map(move |((&pos_sum, &neg_sum), &net_total)| {
                        let placement = total_label_placement(pos_sum, neg_sum);
                        let anchor_val = match placement {
                            VerticalLabelPlacement::Below => neg_sum,
                            VerticalLabelPlacement::Above => pos_sum,
                        };
                        Ok(PremeasureLabelEntry {
                            text: format_number(net_total, value_fmt)?,
                            anchor_val,
                            placement,
                            weight: TOTAL_LABEL_WEIGHT,
                        })
                    })
            },
        )?
    } else {
        VerticalLabelPads::default()
    };

    let (legend_entries, legend_loc) = resolve_chart_legend(
        box_legend_entries(&prepared_series),
        &spec.marks,
        spec.legend_loc,
        PresetLegendDefault::ShowWhenNonEmpty,
        theme,
    );

    let secondary_axis = extract_secondary_axis_spec(&spec.marks, theme)?;
    let mut frame_spec = CartesianFrameSpec {
        orientation: ChartOrientation::Vertical,
        categories: spec.categories.clone(),
        domain_values,
        extra_domain_values,
        domain_mode: ValueDomainMode::ZeroAnchored,
        explicit_lim: spec.y_lim,
        band_padding: STACKED_TIMELINE_BARS_BAND_PADDING,
        axis_label: spec.axis_label.clone(),
        value_fmt: spec.value_fmt.clone(),
        secondary_axis,
        forecast_start: spec.forecast_start,
        forecast_tick_color: None,
        legend_entries,
        legend_loc,
        legend_ncol: spec.legend_ncol,
        top_pad: label_pads.top_pad,
        bottom_pad: label_pads.bottom_pad,
        right_pad: Pt::ZERO,
        left_pad: Pt::ZERO,
    };
    apply_vertical_bar_frame_pads(
        &mut frame_spec,
        &mut label_pads,
        &spec.marks,
        None,
        resolved_vp,
        theme,
        fonts,
    )?;
    let premeasured_labels = label_pads.labels;
    let premeasured_missing_glyphs = label_pads.missing_glyphs;

    render_cartesian_frame_with_premeasured(
        &frame_spec,
        viewport,
        theme,
        fonts,
        &premeasured_missing_glyphs,
        |ctx| {
            let bounds = VerticalPlotBounds::from_context(ctx);
            let has_explicit_ylim = spec.y_lim.is_some();
            if has_explicit_ylim && (0.0 < bounds.d_min || 0.0 > bounds.d_max) {
                ctx.clip_state = ChartClipState::Clipped;
            }

            let bar_w = ctx.category_scale.band_width();
            let bar_w_f64 = f64::from(bar_w.get());
            let separator_stroke = ChartStroke {
                color: ctx.theme.marker_halo_color,
                width: pt_non_neg_from_f64("separator.width", SEPARATOR_WIDTH_PT)?,
                style: StrokeStyle::Solid,
            };

            let family_refs: Vec<&str> =
                ctx.theme.font_families.iter().map(String::as_str).collect();
            let total_label_style = TextMeasureStyle {
                families: &family_refs,
                size: ctx.resolved_viewport.typography.value_size,
                weight: TOTAL_LABEL_WEIGHT,
                italic: false,
                letter_spacing: Pt::ZERO,
                tnum: true,
            };

            let mut label_boxes: Vec<Rect> = Vec::new();
            let mut label_hosts: Vec<PrimaryBarLabelHost> = Vec::new();
            let mut series_obstacles = SeriesObstacles::default();

            for (c_idx, ((&pos_sum, &neg_sum), &net_total)) in stacked
                .pos_sums
                .iter()
                .zip(&stacked.neg_sums)
                .zip(&stacked.net_totals)
                .enumerate()
            {
                let bar_x =
                    ctx.category_scale
                        .start(c_idx)
                        .ok_or_else(|| ChartError::InvalidInput {
                            field: "categories",
                            message: format!("category index {c_idx} out of band scale bounds"),
                        })?;
                let bar_cx =
                    ctx.category_scale
                        .center(c_idx)
                        .ok_or_else(|| ChartError::InvalidInput {
                            field: "categories",
                            message: format!("category index {c_idx} out of band scale bounds"),
                        })?;
                let bar_right = pt_from_f64("separator.x1", f64::from(bar_x.get()) + bar_w_f64)?;

                let col_obs_start = series_obstacles.rects.len();
                let mut pos_cursor = 0.0_f64;
                let mut neg_cursor = 0.0_f64;
                let mut prev_pos_drawn_hi: Option<f64> = None;
                let mut prev_neg_drawn_lo: Option<f64> = None;
                let mut outermost_pos_drawn: Option<(Aabb, Rgba)> = None;
                let mut outermost_neg_drawn: Option<(Aabb, Rgba)> = None;
                let mut separator_values: Vec<f64> = Vec::new();

                for s in &prepared_series {
                    let Some(&val) = s.values.get(c_idx) else {
                        continue;
                    };
                    if val == 0.0 {
                        continue;
                    }

                    let (seg_lo, seg_hi, sign) = if val > 0.0 {
                        let lo = pos_cursor;
                        let hi = pos_cursor + val;
                        pos_cursor = hi;
                        (lo, hi, StackSign::Positive)
                    } else {
                        let hi = neg_cursor;
                        let lo = neg_cursor + val;
                        neg_cursor = lo;
                        (lo, hi, StackSign::Negative)
                    };

                    if has_explicit_ylim && (seg_lo < bounds.d_min || seg_hi > bounds.d_max) {
                        ctx.clip_state = ChartClipState::Clipped;
                    }
                    let Some(drawn_rect) = bounds.emit_bar_rect(
                        ctx,
                        VerticalBarRect {
                            x: bar_x,
                            width: bar_w,
                            lo: seg_lo,
                            hi: seg_hi,
                            color: s.color,
                        },
                        &mut series_obstacles,
                    )?
                    else {
                        continue;
                    };

                    match sign {
                        StackSign::Positive => {
                            if let Some(prev_hi) = prev_pos_drawn_hi
                                && prev_hi > bounds.d_min
                                && prev_hi < bounds.d_max
                            {
                                separator_values.push(prev_hi);
                            }
                            prev_pos_drawn_hi = Some(seg_hi);
                            outermost_pos_drawn = Some((drawn_rect, s.color));
                        }
                        StackSign::Negative => {
                            if let Some(prev_lo) = prev_neg_drawn_lo
                                && prev_lo > bounds.d_min
                                && prev_lo < bounds.d_max
                            {
                                separator_values.push(prev_lo);
                            }
                            prev_neg_drawn_lo = Some(seg_lo);
                            outermost_neg_drawn = Some((drawn_rect, s.color));
                        }
                    }
                }

                let own_rects = BarObstacleSpan::new(col_obs_start, series_obstacles.rects.len());

                if prev_pos_drawn_hi.is_some()
                    && prev_neg_drawn_lo.is_some()
                    && 0.0 > bounds.d_min
                    && 0.0 < bounds.d_max
                {
                    separator_values.push(0.0);
                }
                separator_values.sort_by(f64::total_cmp);
                separator_values.dedup();
                for sep_val in separator_values {
                    let sep_y = ctx.value_scale.map(sep_val)?;
                    ctx.clipped_primitives.push(ChartPrimitive::Line {
                        start: Point { x: bar_x, y: sep_y },
                        end: Point {
                            x: bar_right,
                            y: sep_y,
                        },
                        stroke: separator_stroke,
                    });
                }

                if spec.show_totals {
                    let (text, metrics) = resolve_bar_label(
                        premeasured_labels.get(c_idx),
                        || Ok(format_number(net_total, spec.value_fmt.as_ref())?),
                        ctx,
                        &total_label_style,
                    )?;
                    let placement = total_label_placement(pos_sum, neg_sum);
                    let (anchor_val, outer_seg) = match placement {
                        VerticalLabelPlacement::Below => (neg_sum, outermost_neg_drawn),
                        VerticalLabelPlacement::Above => (pos_sum, outermost_pos_drawn),
                    };
                    let (bar_rect, bar_color) = match outer_seg {
                        Some((rect, color)) => (Some(rect), color),
                        None => (None, ctx.theme.actual_color),
                    };
                    label_hosts.push(PrimaryBarLabelHost::Relocatable(BarLabelHost {
                        bar_rect,
                        own_rects,
                        bar_color,
                        placement: BarLabelPlacement::Vertical {
                            placement,
                            x: bar_cx,
                        },
                        metrics,
                        color: ctx.theme.label_color,
                    }));
                    emit_vertical_bar_label(
                        ctx,
                        VerticalBarLabel {
                            x: bar_cx,
                            anchor_val,
                            placement,
                            weight: TOTAL_LABEL_WEIGHT,
                            color: ctx.theme.label_color,
                            y_field: "total_label.y",
                            text,
                            metrics,
                        },
                        &mut label_boxes,
                    )?;
                }
            }

            let collision_prefix = if spec.show_totals {
                "chart total labels overlap"
            } else {
                "chart labels overlap"
            };
            finalize_overlay_marks_and_collisions(
                ctx,
                &spec.marks,
                AxisLimitKind::from_explicit(spec.y_lim),
                collision_prefix,
                &mut label_boxes,
                &series_obstacles,
                PrimaryOverlayContext {
                    bar_label_hosts: spec.show_totals.then_some(label_hosts.as_slice()),
                    ..PrimaryOverlayContext::default()
                },
            )
        },
    )
}
