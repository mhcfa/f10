//! Pure-Rust `timelineBars` vertical bar chart preset.

use std::num::NonZeroUsize;

use crate::charts::cartesian::{
    CartesianFrameSpec, ChartLegendLoc, ChartOrientation, LegendEntry, LegendSwatch,
    ValueDomainMode, render_cartesian_frame_with,
};
use crate::charts::marks::{
    Aabb, ChartMark, SeriesObstacles, collect_mark_domain_values, detect_chart_label_collisions,
    render_overlay_marks, validate_marks,
};
use crate::charts::scales::{normalize_f64_zero, validate_categories};
use crate::charts::scene::{
    ChartClipState, ChartError, ChartOutput, ChartPrimitive, ChartText, ChartTextAnchor,
    ChartTextBaseline, ChartViewport, TextBoxMetrics, chart_text_aabb, pt_from_f64,
    pt_non_neg_from_f64,
};
use crate::charts::theme::{ChartTheme, ResolvedChartViewport};
use crate::format::{ValueFormatSpec, format_number};
use crate::geometry::{Point, Pt, Rect};
use crate::spec::Rgba;
use crate::text::{FontMeasurer, TextMeasureStyle};

/// Categorical band padding fraction (`bar_width = step * (1 - 0.34)`).
pub const TIMELINE_BARS_BAND_PADDING: f64 = 0.34;

/// Fractional auto-domain headroom added above/below bars when `show_values == true` and `y_lim == None`.
pub const VALUE_LABEL_HEADROOM_FRACTION: f64 = 0.12;

pub(crate) const VALUE_LABEL_WEIGHT: u16 = 500;
pub(crate) const VALUE_LABEL_GAP_REGULAR_PT: f64 = 3.5;
pub(crate) const VALUE_LABEL_GAP_COMPACT_PT: f64 = 2.5;
const DEFAULT_ACTUAL_LABEL: &str = "Actual";
const DEFAULT_FORECAST_LABEL: &str = "Forecast";

/// Whether auto-domain headroom should be reserved for bar value labels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ValueLabelHeadroom {
    Disabled,
    Enabled,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ValueLabelPlacement {
    Above,
    Below,
}

pub(crate) fn value_label_placement(val: f64, baseline_val: f64) -> ValueLabelPlacement {
    if val < baseline_val || (val == baseline_val && val < 0.0) {
        ValueLabelPlacement::Below
    } else {
        ValueLabelPlacement::Above
    }
}

/// Bound, theme-token-free input for the `timelineBars` chart preset.
#[derive(Debug, Clone, PartialEq)]
pub struct TimelineBarsInput {
    pub categories: Vec<String>,
    pub values: Vec<f64>,
    pub forecast_start: Option<usize>,
    pub actual_color: Option<Rgba>,
    pub forecast_color: Option<Rgba>,
    pub actual_label: Option<String>,
    pub forecast_label: Option<String>,
    pub axis_label: Option<String>,
    pub value_fmt: Option<ValueFormatSpec>,
    pub y_lim: Option<(f64, f64)>,
    pub show_values: bool,
    pub legend_loc: Option<ChartLegendLoc>,
    pub legend_ncol: Option<NonZeroUsize>,
    pub marks: Vec<ChartMark>,
}

/// Renders a vertical zero-anchored `timelineBars` chart at the resolved `viewport`.
pub fn render_timeline_bars(
    spec: &TimelineBarsInput,
    viewport: ChartViewport,
    theme: &ChartTheme,
    fonts: &dyn FontMeasurer,
) -> Result<ChartOutput, ChartError> {
    validate_categories(&spec.categories)?;
    if spec.values.len() != spec.categories.len() {
        return Err(ChartError::InvalidInput {
            field: "values",
            message: format!(
                "values length ({}) must match categories length ({})",
                spec.values.len(),
                spec.categories.len()
            ),
        });
    }
    let mut normalized_values = Vec::with_capacity(spec.values.len());
    for (idx, &val) in spec.values.iter().enumerate() {
        if !val.is_finite() {
            return Err(ChartError::InvalidInput {
                field: "values",
                message: format!("values[{idx}] must be finite (got {val})"),
            });
        }
        normalized_values.push(normalize_f64_zero(val));
    }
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
    validate_optional_text_label("actual_label", spec.actual_label.as_deref())?;
    validate_optional_text_label("forecast_label", spec.forecast_label.as_deref())?;
    validate_marks(&spec.marks, spec.categories.len())?;

    let extra_domain_values = if spec.y_lim.is_some() {
        Vec::new()
    } else {
        let headroom = if spec.show_values {
            ValueLabelHeadroom::Enabled
        } else {
            ValueLabelHeadroom::Disabled
        };
        let mut extra = compute_timeline_bars_headroom(&normalized_values, headroom, "values")?;
        extra.extend(collect_mark_domain_values(&spec.marks)?);
        extra
    };

    let resolved_vp = theme.resolve_viewport(viewport)?;
    let top_pad =
        compute_explicit_ylim_top_pad(&normalized_values, spec, resolved_vp, theme, fonts)?;

    let actual_color = spec.actual_color.unwrap_or(theme.actual_color);
    let forecast_color = spec.forecast_color.unwrap_or(theme.forecast_color);
    let legend_entries = build_legend_entries(spec, actual_color, forecast_color);

    let frame_spec = CartesianFrameSpec {
        orientation: ChartOrientation::Vertical,
        categories: spec.categories.clone(),
        domain_values: normalized_values.clone(),
        extra_domain_values,
        domain_mode: ValueDomainMode::ZeroAnchored,
        explicit_lim: spec.y_lim,
        band_padding: TIMELINE_BARS_BAND_PADDING,
        axis_label: spec.axis_label.clone(),
        value_fmt: spec.value_fmt.clone(),
        forecast_start: spec.forecast_start,
        legend_entries,
        legend_loc: spec.legend_loc,
        legend_ncol: spec.legend_ncol,
        top_pad,
        right_pad: Pt::ZERO,
    };

    render_cartesian_frame_with(&frame_spec, viewport, theme, fonts, |ctx| {
        let (d_min, d_max) = ctx.value_scale.domain();
        let has_explicit_ylim = spec.y_lim.is_some();
        if has_explicit_ylim && (0.0 < d_min || 0.0 > d_max) {
            ctx.clip_state = ChartClipState::Clipped;
        }
        let baseline_val = 0.0_f64.clamp(d_min, d_max);
        let y_base_pt = ctx.value_scale.map(baseline_val)?;
        let y_base_f64 = f64::from(y_base_pt.get());

        let plot_top_f64 = f64::from(ctx.plot_box.y().get());
        let plot_h_f64 = f64::from(ctx.plot_box.height().get());
        let plot_bottom_f64 = plot_top_f64 + plot_h_f64;

        let bar_w = ctx.category_scale.band_width();
        let typo = ctx.resolved_viewport.typography;
        let label_gap = if ctx.resolved_viewport.is_compact {
            VALUE_LABEL_GAP_COMPACT_PT
        } else {
            VALUE_LABEL_GAP_REGULAR_PT
        };

        let family_refs: Vec<&str> = ctx.theme.font_families.iter().map(String::as_str).collect();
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

        for (idx, &val) in normalized_values.iter().enumerate() {
            let bar_x = ctx
                .category_scale
                .start(idx)
                .ok_or_else(|| ChartError::InvalidInput {
                    field: "categories",
                    message: format!("category index {idx} out of band scale bounds"),
                })?;
            let bar_cx =
                ctx.category_scale
                    .center(idx)
                    .ok_or_else(|| ChartError::InvalidInput {
                        field: "categories",
                        message: format!("category index {idx} out of band scale bounds"),
                    })?;

            let bar_color = if spec.forecast_start.is_some_and(|fs| idx >= fs) {
                forecast_color
            } else {
                actual_color
            };

            let clip_pad = plot_h_f64.min(1.0);
            let y_val_f64 = if val > d_max {
                if has_explicit_ylim {
                    ctx.clip_state = ChartClipState::Clipped;
                }
                plot_top_f64 - clip_pad
            } else if val < d_min {
                if has_explicit_ylim {
                    ctx.clip_state = ChartClipState::Clipped;
                }
                plot_bottom_f64 + clip_pad
            } else {
                f64::from(ctx.value_scale.map(val)?.get())
                    .clamp(plot_top_f64 - clip_pad, plot_bottom_f64 + clip_pad)
            };

            let bar_top_f64 = y_base_f64.min(y_val_f64);
            let bar_bot_f64 = y_base_f64.max(y_val_f64);
            let bar_h_f64 = (bar_bot_f64 - bar_top_f64).max(0.0);

            let bar_rect = Rect::new(
                bar_x,
                pt_from_f64("bar.y", bar_top_f64)?,
                bar_w,
                pt_non_neg_from_f64("bar.height", bar_h_f64)?,
            )?;
            ctx.clipped_primitives.push(ChartPrimitive::Rect {
                rect: bar_rect,
                radius: Pt::ZERO,
                fill: Some(bar_color),
                stroke: None,
            });

            let vis_top = bar_top_f64.clamp(plot_top_f64, plot_bottom_f64);
            let vis_bot = bar_bot_f64.clamp(plot_top_f64, plot_bottom_f64);
            let bar_x_f64 = f64::from(bar_x.get());
            let bar_w_f64 = f64::from(bar_w.get());
            if vis_bot > vis_top && bar_w_f64 > 0.0 {
                series_obstacles.rects.push(Aabb::from_ltrb(
                    bar_x_f64,
                    vis_top,
                    bar_x_f64 + bar_w_f64,
                    vis_bot,
                ));
            }

            if spec.show_values {
                let label_text = format_number(val, spec.value_fmt.as_ref())?;
                let measured = ctx.fonts.measure_text(&label_text, &value_label_style);
                ctx.missing_glyphs
                    .extend(measured.missing_glyphs.iter().copied());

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
                let position = Point {
                    x: bar_cx,
                    y: pt_from_f64("value_label.y", pos_y_f64)?,
                };
                label_boxes.push(chart_text_aabb(
                    position,
                    ChartTextAnchor::Middle,
                    baseline,
                    TextBoxMetrics::from_measured(&measured),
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
    })
}

fn compute_explicit_ylim_top_pad(
    values: &[f64],
    spec: &TimelineBarsInput,
    resolved_vp: ResolvedChartViewport,
    theme: &ChartTheme,
    fonts: &dyn FontMeasurer,
) -> Result<Pt, ChartError> {
    if !spec.show_values {
        return Ok(Pt::ZERO);
    }
    let Some((y_min, y_max)) = spec.y_lim else {
        return Ok(Pt::ZERO);
    };
    if !y_min.is_finite() || !y_max.is_finite() || y_min >= y_max {
        return Ok(Pt::ZERO);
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
    for &val in values {
        if value_label_placement(val, baseline_val) != ValueLabelPlacement::Above {
            continue;
        }
        has_above_label = true;
        let label_text = format_number(val, spec.value_fmt.as_ref())?;
        let measured = fonts.measure_text(&label_text, &value_label_style);
        let asc = f64::from(measured.ascent.get()).max(f64::from(measured.cap_height.get()));
        max_above_ascent = max_above_ascent.max(asc);
    }

    if !has_above_label {
        return Ok(Pt::ZERO);
    }
    pt_non_neg_from_f64("top_pad", label_gap + max_above_ascent)
}

/// Computes auto-domain positive/negative headroom values when `y_lim` is omitted.
pub(crate) fn compute_timeline_bars_headroom(
    values: &[f64],
    headroom: ValueLabelHeadroom,
    field: &'static str,
) -> Result<Vec<f64>, ChartError> {
    let mut min_v = f64::INFINITY;
    let mut max_v = f64::NEG_INFINITY;
    for &v in values {
        if v < min_v {
            min_v = v;
        }
        if v > max_v {
            max_v = v;
        }
    }
    let lo = min_v.min(0.0);
    let hi = max_v.max(0.0);
    let span = hi - lo;
    if !span.is_finite() {
        return Err(ChartError::InvalidInput {
            field,
            message: "zero-to-value span overflows finite f64 range".to_owned(),
        });
    }

    let mut extra = Vec::new();
    match headroom {
        ValueLabelHeadroom::Disabled => {}
        ValueLabelHeadroom::Enabled if span > 0.0 => {
            let pad = span * VALUE_LABEL_HEADROOM_FRACTION;
            if hi > 0.0 {
                let padded_hi = hi + pad;
                if !padded_hi.is_finite() {
                    return Err(ChartError::InvalidInput {
                        field,
                        message: "auto-domain positive headroom overflows finite f64 range"
                            .to_owned(),
                    });
                }
                extra.push(padded_hi);
            }
            if lo < 0.0 {
                let padded_lo = lo - pad;
                if !padded_lo.is_finite() {
                    return Err(ChartError::InvalidInput {
                        field,
                        message: "auto-domain negative headroom overflows finite f64 range"
                            .to_owned(),
                    });
                }
                extra.push(padded_lo);
            }
        }
        ValueLabelHeadroom::Enabled => {}
    }
    Ok(extra)
}

fn validate_optional_text_label(
    field: &'static str,
    label: Option<&str>,
) -> Result<(), ChartError> {
    let Some(text) = label else {
        return Ok(());
    };
    if let Some(ctrl) = text.chars().find(|ch| ch.is_control()) {
        return Err(ChartError::InvalidInput {
            field,
            message: format!(
                "contains forbidden control character U+{:04X}",
                u32::from(ctrl)
            ),
        });
    }
    if text.trim().is_empty() {
        return Err(ChartError::InvalidInput {
            field,
            message: format!("{field} must not be blank"),
        });
    }
    Ok(())
}

fn build_legend_entries(
    spec: &TimelineBarsInput,
    actual_color: Rgba,
    forecast_color: Rgba,
) -> Vec<LegendEntry> {
    let mut entries = Vec::new();
    if let Some(forecast_start) = spec.forecast_start {
        if forecast_start > 0 || spec.actual_label.is_some() {
            entries.push(LegendEntry {
                label: spec
                    .actual_label
                    .clone()
                    .unwrap_or_else(|| DEFAULT_ACTUAL_LABEL.to_owned()),
                color: actual_color,
                swatch: LegendSwatch::Box,
            });
        }
        entries.push(LegendEntry {
            label: spec
                .forecast_label
                .clone()
                .unwrap_or_else(|| DEFAULT_FORECAST_LABEL.to_owned()),
            color: forecast_color,
            swatch: LegendSwatch::Box,
        });
    } else if let Some(actual_label) = &spec.actual_label {
        entries.push(LegendEntry {
            label: actual_label.clone(),
            color: actual_color,
            swatch: LegendSwatch::Box,
        });
    }
    entries
}
