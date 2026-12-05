//! Pure-Rust `stackedTimelineBars` diverging positive/negative stacked bar chart preset.

use std::num::NonZeroUsize;

use crate::charts::cartesian::{
    CartesianFrameSpec, ChartLegendLoc, ChartOrientation, LegendEntry, LegendSwatch,
    ValueDomainMode, render_cartesian_frame_with_premeasured,
};
use crate::charts::marks::{
    Aabb, ChartMark, SeriesObstacles, collect_mark_domain_values, detect_chart_label_collisions,
    render_overlay_marks, validate_marks,
};
use crate::charts::multi_scenario_lines::validate_series_name;
use crate::charts::scales::{LinearScale, normalize_f64_zero, validate_categories};
use crate::charts::scene::{
    ChartClipState, ChartError, ChartOutput, ChartPrimitive, ChartStroke, ChartText,
    ChartTextAnchor, ChartTextBaseline, ChartViewport, TextBoxMetrics, chart_text_aabb,
    pt_from_f64, pt_non_neg_from_f64,
};
use crate::charts::theme::{ChartTheme, ResolvedChartViewport};
use crate::charts::timeline_bars::{ValueLabelHeadroom, compute_timeline_bars_headroom};
use crate::format::{ValueFormatSpec, format_number};
use crate::geometry::{Point, Pt, Rect};
use crate::spec::{Rgba, StrokeStyle};
use crate::text::{FontMeasurer, MissingGlyph, TextMeasureStyle};

/// Categorical band padding fraction (`bar_width = step * (1 - 0.34)`).
pub const STACKED_TIMELINE_BARS_BAND_PADDING: f64 = 0.34;

const TOTAL_LABEL_WEIGHT: u16 = 600;
const TOTAL_LABEL_GAP_REGULAR_PT: f64 = 3.5;
const TOTAL_LABEL_GAP_COMPACT_PT: f64 = 2.5;
const SEPARATOR_WIDTH_PT: f64 = 0.5;

/// Bound, theme-token-free dense bar series inside `StackedTimelineBarsInput` and `GroupedBarsInput`.
#[derive(Debug, Clone, PartialEq)]
pub struct BarSeriesInput {
    pub name: String,
    pub values: Vec<f64>,
    pub color: Option<Rgba>,
}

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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TotalLabelPlacement {
    Above,
    Below,
}

fn total_label_placement(pos_sum: f64, neg_sum: f64) -> TotalLabelPlacement {
    if pos_sum == 0.0 && neg_sum < 0.0 {
        TotalLabelPlacement::Below
    } else {
        TotalLabelPlacement::Above
    }
}

pub(crate) struct PreparedBarSeries {
    pub(crate) name: String,
    pub(crate) values: Vec<f64>,
    pub(crate) color: Rgba,
}

/// Validates dense bar series names/lengths/finiteness, normalizes `-0.0` to `+0.0`,
/// and resolves omitted colors against `theme.series` with modulo cycling.
pub(crate) fn prepare_bar_series(
    series: &[BarSeriesInput],
    category_count: usize,
    theme: &ChartTheme,
) -> Result<Vec<PreparedBarSeries>, ChartError> {
    if series.is_empty() {
        return Err(ChartError::InvalidInput {
            field: "series",
            message: "series must contain at least one series".to_owned(),
        });
    }
    if theme.series.is_empty() {
        return Err(ChartError::InvalidTheme {
            message: "series palette must contain at least one color".to_owned(),
        });
    }
    let mut prepared_series = Vec::with_capacity(series.len());
    for (s_idx, s) in series.iter().enumerate() {
        validate_series_name(&s.name, s_idx)?;
        if s.values.len() != category_count {
            return Err(ChartError::InvalidInput {
                field: "series",
                message: format!(
                    "series[{s_idx}].values length ({}) must match categories length ({category_count})",
                    s.values.len(),
                ),
            });
        }
        let mut normalized = Vec::with_capacity(s.values.len());
        for (v_idx, &val) in s.values.iter().enumerate() {
            if !val.is_finite() {
                return Err(ChartError::InvalidInput {
                    field: "series",
                    message: format!("series[{s_idx}].values[{v_idx}] must be finite (got {val})"),
                });
            }
            normalized.push(normalize_f64_zero(val));
        }
        let palette_color = theme
            .series
            .get(s_idx % theme.series.len())
            .copied()
            .unwrap_or(theme.label_color);
        let color = s.color.unwrap_or(palette_color);
        prepared_series.push(PreparedBarSeries {
            name: s.name.clone(),
            values: normalized,
            color,
        });
    }
    Ok(prepared_series)
}

struct PremeasuredTotalLabel {
    text: String,
    metrics: TextBoxMetrics,
}

struct ExplicitYLimTopPad {
    top_pad: Pt,
    labels: Vec<PremeasuredTotalLabel>,
    missing_glyphs: Vec<MissingGlyph>,
}

/// Renders a vertical zero-anchored `stackedTimelineBars` chart at the resolved `viewport`.
pub fn render_stacked_timeline_bars(
    spec: &StackedTimelineBarsInput,
    viewport: ChartViewport,
    theme: &ChartTheme,
    fonts: &dyn FontMeasurer,
) -> Result<ChartOutput, ChartError> {
    validate_categories(&spec.categories)?;
    if let Some(forecast_start) = spec.forecast_start
        && forecast_start >= spec.categories.len()
    {
        return Err(ChartError::InvalidInput {
            field: "forecast_start",
            message: format!(
                "index {forecast_start} out of range for {} categories",
                spec.categories.len()
            ),
        });
    }
    validate_marks(&spec.marks, spec.categories.len())?;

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

    let extra_domain_values = if spec.y_lim.is_some() {
        Vec::new()
    } else {
        let headroom = if spec.show_totals {
            ValueLabelHeadroom::Enabled
        } else {
            ValueLabelHeadroom::Disabled
        };
        let mut extra = compute_timeline_bars_headroom(&domain_values, headroom, "series")?;
        extra.extend(collect_mark_domain_values(&spec.marks)?);
        extra
    };

    let ExplicitYLimTopPad {
        top_pad,
        labels: premeasured_labels,
        missing_glyphs: premeasured_missing_glyphs,
    } = compute_explicit_ylim_top_pad(&stacked, spec, resolved_vp, theme, fonts)?;

    let legend_entries: Vec<LegendEntry> = prepared_series
        .iter()
        .map(|s| LegendEntry {
            label: s.name.clone(),
            color: s.color,
            swatch: LegendSwatch::Box,
        })
        .collect();

    let frame_spec = CartesianFrameSpec {
        orientation: ChartOrientation::Vertical,
        categories: spec.categories.clone(),
        domain_values,
        extra_domain_values,
        domain_mode: ValueDomainMode::ZeroAnchored,
        explicit_lim: spec.y_lim,
        band_padding: STACKED_TIMELINE_BARS_BAND_PADDING,
        axis_label: spec.axis_label.clone(),
        value_fmt: spec.value_fmt.clone(),
        forecast_start: spec.forecast_start,
        legend_entries,
        legend_loc: spec.legend_loc,
        legend_ncol: spec.legend_ncol,
        top_pad,
        right_pad: Pt::ZERO,
    };

    render_cartesian_frame_with_premeasured(
        &frame_spec,
        viewport,
        theme,
        fonts,
        &premeasured_missing_glyphs,
        |ctx| {
            let (d_min, d_max) = ctx.value_scale.domain();
            let has_explicit_ylim = spec.y_lim.is_some();
            if has_explicit_ylim && (0.0 < d_min || 0.0 > d_max) {
                ctx.clip_state = ChartClipState::Clipped;
            }

            let plot_top_f64 = f64::from(ctx.plot_box.y().get());
            let plot_h_f64 = f64::from(ctx.plot_box.height().get());
            let plot_bottom_f64 = plot_top_f64 + plot_h_f64;
            let clip_pad = plot_h_f64.min(1.0);

            let bar_w = ctx.category_scale.band_width();
            let bar_w_f64 = f64::from(bar_w.get());
            let separator_stroke = ChartStroke {
                color: ctx.theme.marker_halo_color,
                width: pt_non_neg_from_f64("separator.width", SEPARATOR_WIDTH_PT)?,
                style: StrokeStyle::Solid,
            };

            let typo = ctx.resolved_viewport.typography;
            let label_gap = if ctx.resolved_viewport.is_compact {
                TOTAL_LABEL_GAP_COMPACT_PT
            } else {
                TOTAL_LABEL_GAP_REGULAR_PT
            };

            let family_refs: Vec<&str> =
                ctx.theme.font_families.iter().map(String::as_str).collect();
            let total_label_style = TextMeasureStyle {
                families: &family_refs,
                size: typo.value_size,
                weight: TOTAL_LABEL_WEIGHT,
                italic: false,
                letter_spacing: Pt::ZERO,
                tnum: true,
            };

            let mut label_boxes: Vec<Rect> = Vec::new();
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
                let bar_x_f64 = f64::from(bar_x.get());
                let bar_right = pt_from_f64("separator.x1", bar_x_f64 + bar_w_f64)?;

                let mut pos_cursor = 0.0_f64;
                let mut neg_cursor = 0.0_f64;
                let mut prev_pos_drawn_hi: Option<f64> = None;
                let mut prev_neg_drawn_lo: Option<f64> = None;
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

                    if has_explicit_ylim && (seg_lo < d_min || seg_hi > d_max) {
                        ctx.clip_state = ChartClipState::Clipped;
                    }
                    if seg_hi <= seg_lo || seg_hi <= d_min || seg_lo >= d_max {
                        continue;
                    }

                    let y_lo = map_clamped_value_y(
                        ctx.value_scale,
                        seg_lo,
                        d_min,
                        d_max,
                        plot_top_f64,
                        plot_bottom_f64,
                        clip_pad,
                    )?;
                    let y_hi = map_clamped_value_y(
                        ctx.value_scale,
                        seg_hi,
                        d_min,
                        d_max,
                        plot_top_f64,
                        plot_bottom_f64,
                        clip_pad,
                    )?;
                    let seg_top = y_lo.min(y_hi);
                    let seg_bot = y_lo.max(y_hi);
                    let seg_y = pt_from_f64("bar.y", seg_top)?;
                    let seg_h = pt_non_neg_from_f64("bar.height", (seg_bot - seg_top).max(0.0))?;
                    let vis_top = seg_top.clamp(plot_top_f64, plot_bottom_f64);
                    let vis_bot = seg_bot.clamp(plot_top_f64, plot_bottom_f64);
                    if seg_h <= Pt::ZERO || vis_bot <= vis_top {
                        continue;
                    }

                    match sign {
                        StackSign::Positive => {
                            if let Some(prev_hi) = prev_pos_drawn_hi
                                && prev_hi > d_min
                                && prev_hi < d_max
                            {
                                separator_values.push(prev_hi);
                            }
                            prev_pos_drawn_hi = Some(seg_hi);
                        }
                        StackSign::Negative => {
                            if let Some(prev_lo) = prev_neg_drawn_lo
                                && prev_lo > d_min
                                && prev_lo < d_max
                            {
                                separator_values.push(prev_lo);
                            }
                            prev_neg_drawn_lo = Some(seg_lo);
                        }
                    }

                    let seg_rect = Rect::new(bar_x, seg_y, bar_w, seg_h)?;
                    ctx.clipped_primitives.push(ChartPrimitive::Rect {
                        rect: seg_rect,
                        radius: Pt::ZERO,
                        fill: Some(s.color),
                        stroke: None,
                    });

                    if bar_w_f64 > 0.0 {
                        series_obstacles.rects.push(Aabb::from_ltrb(
                            bar_x_f64,
                            vis_top,
                            bar_x_f64 + bar_w_f64,
                            vis_bot,
                        ));
                    }
                }

                if prev_pos_drawn_hi.is_some()
                    && prev_neg_drawn_lo.is_some()
                    && 0.0 > d_min
                    && 0.0 < d_max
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
                    let (label_text, metrics) = match premeasured_labels.get(c_idx) {
                        Some(cached) => (cached.text.clone(), cached.metrics),
                        None => {
                            let text = format_number(net_total, spec.value_fmt.as_ref())?;
                            let measured = ctx.fonts.measure_text(&text, &total_label_style);
                            ctx.missing_glyphs
                                .extend(measured.missing_glyphs.iter().copied());
                            (text, TextBoxMetrics::from_measured(&measured))
                        }
                    };

                    let placement = total_label_placement(pos_sum, neg_sum);
                    let anchor_val = match placement {
                        TotalLabelPlacement::Below => neg_sum.clamp(d_min, d_max),
                        TotalLabelPlacement::Above => pos_sum.clamp(d_min, d_max),
                    };
                    let anchor_y = f64::from(ctx.value_scale.map(anchor_val)?.get());
                    let (pos_y_f64, baseline) = match placement {
                        TotalLabelPlacement::Below => {
                            (anchor_y + label_gap, ChartTextBaseline::Hanging)
                        }
                        TotalLabelPlacement::Above => {
                            (anchor_y - label_gap, ChartTextBaseline::Alphabetic)
                        }
                    };
                    let position = Point {
                        x: bar_cx,
                        y: pt_from_f64("total_label.y", pos_y_f64)?,
                    };
                    label_boxes.push(chart_text_aabb(
                        position,
                        ChartTextAnchor::Middle,
                        baseline,
                        metrics,
                    )?);
                    ctx.unclipped_primitives
                        .push(ChartPrimitive::Text(ChartText {
                            content: label_text,
                            position,
                            anchor: ChartTextAnchor::Middle,
                            baseline,
                            size: typo.value_size,
                            weight: TOTAL_LABEL_WEIGHT,
                            italic: false,
                            tnum: true,
                            color: ctx.theme.label_color,
                        }));
                }
            }

            let marks_outcome =
                render_overlay_marks(ctx, &spec.marks, &label_boxes, &series_obstacles)?;
            if has_explicit_ylim {
                match marks_outcome.clip_state {
                    ChartClipState::Clipped => ctx.clip_state = ChartClipState::Clipped,
                    ChartClipState::Unclipped => {}
                }
            }
            let collision_prefix = if spec.show_totals {
                "chart total labels overlap"
            } else {
                "chart labels overlap"
            };
            if let Some(collision_diag) =
                detect_chart_label_collisions(ctx, collision_prefix, &label_boxes, &marks_outcome)
            {
                ctx.diagnostics.push(collision_diag);
            }

            Ok(())
        },
    )
}

pub(crate) fn map_clamped_value_y(
    scale: &LinearScale,
    value: f64,
    d_min: f64,
    d_max: f64,
    plot_top: f64,
    plot_bottom: f64,
    clip_pad: f64,
) -> Result<f64, ChartError> {
    if value > d_max {
        Ok(plot_top - clip_pad)
    } else if value < d_min {
        Ok(plot_bottom + clip_pad)
    } else {
        Ok(f64::from(scale.map(value)?.get()).clamp(plot_top - clip_pad, plot_bottom + clip_pad))
    }
}

fn compute_explicit_ylim_top_pad(
    stacked: &StackedColumns,
    spec: &StackedTimelineBarsInput,
    resolved_vp: ResolvedChartViewport,
    theme: &ChartTheme,
    fonts: &dyn FontMeasurer,
) -> Result<ExplicitYLimTopPad, ChartError> {
    if !spec.show_totals {
        return Ok(ExplicitYLimTopPad {
            top_pad: Pt::ZERO,
            labels: Vec::new(),
            missing_glyphs: Vec::new(),
        });
    }
    let Some((y_min, y_max)) = spec.y_lim else {
        return Ok(ExplicitYLimTopPad {
            top_pad: Pt::ZERO,
            labels: Vec::new(),
            missing_glyphs: Vec::new(),
        });
    };
    if !y_min.is_finite() || !y_max.is_finite() || y_min >= y_max {
        return Ok(ExplicitYLimTopPad {
            top_pad: Pt::ZERO,
            labels: Vec::new(),
            missing_glyphs: Vec::new(),
        });
    }

    let label_gap = if resolved_vp.is_compact {
        TOTAL_LABEL_GAP_COMPACT_PT
    } else {
        TOTAL_LABEL_GAP_REGULAR_PT
    };
    let family_refs: Vec<&str> = theme.font_families.iter().map(String::as_str).collect();
    let total_label_style = TextMeasureStyle {
        families: &family_refs,
        size: resolved_vp.typography.value_size,
        weight: TOTAL_LABEL_WEIGHT,
        italic: false,
        letter_spacing: Pt::ZERO,
        tnum: true,
    };

    let mut max_above_ascent = 0.0_f64;
    let mut has_above_label = false;
    let mut cached: Vec<PremeasuredTotalLabel> = Vec::with_capacity(stacked.net_totals.len());
    let mut missing_glyphs: Vec<MissingGlyph> = Vec::new();

    for ((&pos_sum, &neg_sum), &net_total) in stacked
        .pos_sums
        .iter()
        .zip(&stacked.neg_sums)
        .zip(&stacked.net_totals)
    {
        let text = format_number(net_total, spec.value_fmt.as_ref())?;
        let measured = fonts.measure_text(&text, &total_label_style);
        missing_glyphs.extend(measured.missing_glyphs.iter().copied());
        if total_label_placement(pos_sum, neg_sum) == TotalLabelPlacement::Above {
            has_above_label = true;
            let asc = f64::from(measured.ascent.get()).max(f64::from(measured.cap_height.get()));
            max_above_ascent = max_above_ascent.max(asc);
        }
        cached.push(PremeasuredTotalLabel {
            text,
            metrics: TextBoxMetrics::from_measured(&measured),
        });
    }

    let top_pad = if has_above_label {
        pt_non_neg_from_f64("top_pad", label_gap + max_above_ascent)?
    } else {
        Pt::ZERO
    };
    Ok(ExplicitYLimTopPad {
        top_pad,
        labels: cached,
        missing_glyphs,
    })
}
