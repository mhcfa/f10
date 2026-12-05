//! Pure-Rust `groupedBars` clustered vertical bar chart preset.

use std::num::NonZeroUsize;

use crate::charts::cartesian::{
    CartesianFrameSpec, ChartLegendLoc, ChartOrientation, LegendEntry, LegendSwatch,
    ValueDomainMode, render_cartesian_frame_with_premeasured,
};
use crate::charts::marks::{
    Aabb, ChartMark, SeriesObstacles, collect_mark_domain_values, detect_chart_label_collisions,
    render_overlay_marks, validate_marks,
};
use crate::charts::scales::validate_categories;
use crate::charts::scene::{
    ChartClipState, ChartError, ChartOutput, ChartPrimitive, ChartText, ChartTextAnchor,
    ChartTextBaseline, ChartViewport, TextBoxMetrics, chart_text_aabb, pt_from_f64,
    pt_non_neg_from_f64,
};
use crate::charts::stacked_timeline_bars::{
    BarSeriesInput, PreparedBarSeries, map_clamped_value_y, prepare_bar_series,
};
use crate::charts::theme::{ChartTheme, ResolvedChartViewport};
use crate::charts::timeline_bars::{
    VALUE_LABEL_GAP_COMPACT_PT, VALUE_LABEL_GAP_REGULAR_PT, VALUE_LABEL_WEIGHT, ValueLabelHeadroom,
    ValueLabelPlacement, compute_timeline_bars_headroom, value_label_placement,
};
use crate::format::{ValueFormatSpec, format_number};
use crate::geometry::{Point, Pt, Rect};
use crate::text::{FontMeasurer, MissingGlyph, TextMeasureStyle};

/// Categorical band padding fraction (`band_width = step * (1 - 0.26)`).
pub const GROUPED_BARS_BAND_PADDING: f64 = 0.26;

/// Sub-slot fill ratio per clustered bar (`bar_width = (band_width / series.len()) * 0.88`).
pub const GROUPED_BARS_INNER_FILL_RATIO: f64 = 0.88;

/// Bound, theme-token-free input for the `groupedBars` chart preset.
#[derive(Debug, Clone, PartialEq)]
pub struct GroupedBarsInput {
    pub categories: Vec<String>,
    pub series: Vec<BarSeriesInput>,
    pub axis_label: Option<String>,
    pub value_fmt: Option<ValueFormatSpec>,
    pub y_lim: Option<(f64, f64)>,
    pub show_values: bool,
    pub legend_loc: Option<ChartLegendLoc>,
    pub legend_ncol: Option<NonZeroUsize>,
    pub marks: Vec<ChartMark>,
}

struct PremeasuredValueLabel {
    text: String,
    metrics: TextBoxMetrics,
}

struct ExplicitYLimTopPad {
    top_pad: Pt,
    labels: Vec<PremeasuredValueLabel>,
    missing_glyphs: Vec<MissingGlyph>,
}

/// Renders a vertical zero-anchored clustered `groupedBars` chart at the resolved `viewport`.
pub fn render_grouped_bars(
    spec: &GroupedBarsInput,
    viewport: ChartViewport,
    theme: &ChartTheme,
    fonts: &dyn FontMeasurer,
) -> Result<ChartOutput, ChartError> {
    validate_categories(&spec.categories)?;
    validate_marks(&spec.marks, spec.categories.len())?;

    let resolved_vp = theme.resolve_viewport(viewport)?;
    let prepared_series = prepare_bar_series(&spec.series, spec.categories.len(), theme)?;

    let total_values = spec
        .categories
        .len()
        .checked_mul(prepared_series.len())
        .ok_or_else(|| ChartError::InvalidInput {
            field: "series",
            message: "total series value count overflows platform bounds".to_owned(),
        })?;
    let mut domain_values = Vec::with_capacity(total_values);
    for s in &prepared_series {
        domain_values.extend_from_slice(&s.values);
    }

    let extra_domain_values = if spec.y_lim.is_some() {
        Vec::new()
    } else {
        let headroom = if spec.show_values {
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
    } = compute_explicit_ylim_top_pad(
        &prepared_series,
        spec.categories.len(),
        total_values,
        spec,
        resolved_vp,
        theme,
        fonts,
    )?;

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
        band_padding: GROUPED_BARS_BAND_PADDING,
        axis_label: spec.axis_label.clone(),
        value_fmt: spec.value_fmt.clone(),
        forecast_start: None,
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
            let baseline_val = 0.0_f64.clamp(d_min, d_max);

            let plot_top_f64 = f64::from(ctx.plot_box.y().get());
            let plot_h_f64 = f64::from(ctx.plot_box.height().get());
            let plot_bottom_f64 = plot_top_f64 + plot_h_f64;
            let clip_pad = plot_h_f64.min(1.0);

            let series_count = prepared_series.len();
            let band_w_f64 = f64::from(ctx.category_scale.band_width().get());
            let slot_w = band_w_f64 / (series_count as f64);
            let bar_w = pt_non_neg_from_f64("bar.width", slot_w * GROUPED_BARS_INNER_FILL_RATIO)?;
            let bar_w_f64 = f64::from(bar_w.get());
            let inner_inset = 0.5 * slot_w * (1.0 - GROUPED_BARS_INNER_FILL_RATIO);

            let typo = ctx.resolved_viewport.typography;
            let label_gap = if ctx.resolved_viewport.is_compact {
                VALUE_LABEL_GAP_COMPACT_PT
            } else {
                VALUE_LABEL_GAP_REGULAR_PT
            };

            let family_refs: Vec<&str> =
                ctx.theme.font_families.iter().map(String::as_str).collect();
            let value_label_style = TextMeasureStyle {
                families: &family_refs,
                size: typo.value_size,
                weight: VALUE_LABEL_WEIGHT,
                italic: false,
                letter_spacing: Pt::ZERO,
                tnum: true,
            };

            let mut label_boxes: Vec<Rect> = Vec::new();
            let mut series_obstacles = SeriesObstacles::default();

            for c_idx in 0..spec.categories.len() {
                let band_start =
                    ctx.category_scale
                        .start(c_idx)
                        .ok_or_else(|| ChartError::InvalidInput {
                            field: "categories",
                            message: format!("category index {c_idx} out of band scale bounds"),
                        })?;
                let band_start_f64 = f64::from(band_start.get());

                for (s_idx, s) in prepared_series.iter().enumerate() {
                    let Some(&val) = s.values.get(c_idx) else {
                        continue;
                    };

                    if has_explicit_ylim && (val < d_min || val > d_max) {
                        ctx.clip_state = ChartClipState::Clipped;
                    }

                    let slot_start_f64 = band_start_f64 + (s_idx as f64) * slot_w;
                    let bar_lo = val.min(0.0);
                    let bar_hi = val.max(0.0);

                    if val != 0.0 && bar_w > Pt::ZERO && bar_hi > d_min && bar_lo < d_max {
                        let y_lo = map_clamped_value_y(
                            ctx.value_scale,
                            bar_lo,
                            d_min,
                            d_max,
                            plot_top_f64,
                            plot_bottom_f64,
                            clip_pad,
                        )?;
                        let y_hi = map_clamped_value_y(
                            ctx.value_scale,
                            bar_hi,
                            d_min,
                            d_max,
                            plot_top_f64,
                            plot_bottom_f64,
                            clip_pad,
                        )?;
                        let bar_top = y_lo.min(y_hi);
                        let bar_bot = y_lo.max(y_hi);
                        let bar_y = pt_from_f64("bar.y", bar_top)?;
                        let bar_h =
                            pt_non_neg_from_f64("bar.height", (bar_bot - bar_top).max(0.0))?;
                        let vis_top = bar_top.clamp(plot_top_f64, plot_bottom_f64);
                        let vis_bot = bar_bot.clamp(plot_top_f64, plot_bottom_f64);

                        if bar_h > Pt::ZERO && vis_bot > vis_top {
                            let bar_x = pt_from_f64("bar.x", slot_start_f64 + inner_inset)?;
                            let bar_rect = Rect::new(bar_x, bar_y, bar_w, bar_h)?;
                            ctx.clipped_primitives.push(ChartPrimitive::Rect {
                                rect: bar_rect,
                                radius: Pt::ZERO,
                                fill: Some(s.color),
                                stroke: None,
                            });

                            let bar_x_pt_f64 = f64::from(bar_x.get());
                            series_obstacles.rects.push(Aabb::from_ltrb(
                                bar_x_pt_f64,
                                vis_top,
                                bar_x_pt_f64 + bar_w_f64,
                                vis_bot,
                            ));
                        }
                    }

                    if spec.show_values {
                        let cache_idx = c_idx
                            .checked_mul(series_count)
                            .and_then(|base| base.checked_add(s_idx));
                        let (label_text, metrics) = match cache_idx
                            .and_then(|i| premeasured_labels.get(i))
                        {
                            Some(cached) => (cached.text.clone(), cached.metrics),
                            None => {
                                let text = format_number(val, spec.value_fmt.as_ref())?;
                                let measured = ctx.fonts.measure_text(&text, &value_label_style);
                                ctx.missing_glyphs
                                    .extend(measured.missing_glyphs.iter().copied());
                                (text, TextBoxMetrics::from_measured(&measured))
                            }
                        };

                        let clamped_val = val.clamp(d_min, d_max);
                        let clamped_end_y = f64::from(ctx.value_scale.map(clamped_val)?.get());
                        let (pos_y_f64, baseline) = match value_label_placement(val, baseline_val) {
                            ValueLabelPlacement::Below => {
                                (clamped_end_y + label_gap, ChartTextBaseline::Hanging)
                            }
                            ValueLabelPlacement::Above => {
                                (clamped_end_y - label_gap, ChartTextBaseline::Alphabetic)
                            }
                        };
                        let bar_cx = pt_from_f64("value_label.x", slot_start_f64 + 0.5 * slot_w)?;
                        let position = Point {
                            x: bar_cx,
                            y: pt_from_f64("value_label.y", pos_y_f64)?,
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
                                weight: VALUE_LABEL_WEIGHT,
                                italic: false,
                                tnum: true,
                                color: ctx.theme.label_color,
                            }));
                    }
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
            let collision_prefix = if spec.show_values {
                "chart value labels overlap"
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

fn compute_explicit_ylim_top_pad(
    prepared_series: &[PreparedBarSeries],
    category_count: usize,
    total_values: usize,
    spec: &GroupedBarsInput,
    resolved_vp: ResolvedChartViewport,
    theme: &ChartTheme,
    fonts: &dyn FontMeasurer,
) -> Result<ExplicitYLimTopPad, ChartError> {
    if !spec.show_values {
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

    let baseline_val = 0.0_f64.clamp(y_min, y_max);
    let label_gap = if resolved_vp.is_compact {
        VALUE_LABEL_GAP_COMPACT_PT
    } else {
        VALUE_LABEL_GAP_REGULAR_PT
    };
    let family_refs: Vec<&str> = theme.font_families.iter().map(String::as_str).collect();
    let value_label_style = TextMeasureStyle {
        families: &family_refs,
        size: resolved_vp.typography.value_size,
        weight: VALUE_LABEL_WEIGHT,
        italic: false,
        letter_spacing: Pt::ZERO,
        tnum: true,
    };

    let mut max_above_ascent = 0.0_f64;
    let mut has_above_label = false;
    let mut cached: Vec<PremeasuredValueLabel> = Vec::with_capacity(total_values);
    let mut missing_glyphs: Vec<MissingGlyph> = Vec::new();

    for c_idx in 0..category_count {
        for s in prepared_series {
            let Some(&val) = s.values.get(c_idx) else {
                continue;
            };
            let text = format_number(val, spec.value_fmt.as_ref())?;
            let measured = fonts.measure_text(&text, &value_label_style);
            missing_glyphs.extend(measured.missing_glyphs.iter().copied());
            if value_label_placement(val, baseline_val) == ValueLabelPlacement::Above {
                has_above_label = true;
                let asc =
                    f64::from(measured.ascent.get()).max(f64::from(measured.cap_height.get()));
                max_above_ascent = max_above_ascent.max(asc);
            }
            cached.push(PremeasuredValueLabel {
                text,
                metrics: TextBoxMetrics::from_measured(&measured),
            });
        }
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
