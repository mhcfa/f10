//! Shared internal helpers for bar-family chart presets (`timelineBars`,
//! `stackedTimelineBars`, `groupedBars`, `varianceBridge`, and future vertical/horizontal bar presets).

use crate::charts::cartesian::{CartesianPlotContext, LegendEntry, LegendSwatch};
use crate::charts::marks::{Aabb, SeriesObstacles};
use crate::charts::scales::{LinearScale, normalize_f64_zero, validate_series_name};
use crate::charts::scene::{
    ChartError, ChartPrimitive, ChartText, ChartTextAnchor, ChartTextBaseline, TextBoxMetrics,
    chart_text_aabb, pt_from_f64, pt_non_neg_from_f64,
};
use crate::charts::theme::{ChartTheme, ResolvedChartViewport};
use crate::geometry::{Point, Pt, Rect};
use crate::spec::Rgba;
use crate::text::{FontMeasurer, MissingGlyph, TextMeasureStyle};

/// Fractional auto-domain headroom added above/below bars when labels are enabled and `y_lim == None`.
pub const VALUE_LABEL_HEADROOM_FRACTION: f64 = 0.12;

pub(crate) const VALUE_LABEL_WEIGHT: u16 = 500;
pub(crate) const TOTAL_LABEL_WEIGHT: u16 = 600;
const BAR_LABEL_GAP_REGULAR_PT: f64 = 3.5;
const BAR_LABEL_GAP_COMPACT_PT: f64 = 2.5;

const fn bar_label_gap_pt(resolved_vp: ResolvedChartViewport) -> f64 {
    if resolved_vp.is_compact {
        BAR_LABEL_GAP_COMPACT_PT
    } else {
        BAR_LABEL_GAP_REGULAR_PT
    }
}

/// Whether auto-domain headroom should be reserved for bar value/total labels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ValueLabelHeadroom {
    Disabled,
    Enabled,
}

/// Side of a vertical bar endpoint where a direct value or total label anchors.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum VerticalLabelPlacement {
    Above,
    Below,
}

/// Chooses `Below` when `val` lies below the clamped baseline (or equals a negative baseline), else `Above`.
pub(crate) fn value_label_placement(val: f64, baseline_val: f64) -> VerticalLabelPlacement {
    if val < baseline_val || (val == baseline_val && val < 0.0) {
        VerticalLabelPlacement::Below
    } else {
        VerticalLabelPlacement::Above
    }
}

/// Bound, theme-token-free dense bar series shared by multi-series bar presets.
#[derive(Debug, Clone, PartialEq)]
pub struct BarSeriesInput {
    pub name: String,
    pub values: Vec<f64>,
    pub color: Option<Rgba>,
}

/// Validated, `-0.0`-normalized bar series with resolved theme palette color.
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

/// Builds declaration-order `LegendSwatch::Box` entries for prepared bar series.
pub(crate) fn box_legend_entries(series: &[PreparedBarSeries]) -> Vec<LegendEntry> {
    series
        .iter()
        .map(|s| LegendEntry {
            label: s.name.clone(),
            color: s.color,
            swatch: LegendSwatch::Box,
        })
        .collect()
}

/// Computes auto-domain positive/negative headroom values when `y_lim` is omitted.
pub(crate) fn compute_bar_label_headroom(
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

/// Validates an optional text label against control characters (checked first) and blank text.
pub(crate) fn validate_optional_text_label(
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

/// Pre-measurement input describing one direct bar label's text, side, and font weight.
pub(crate) struct PremeasureLabelEntry {
    pub(crate) text: String,
    pub(crate) placement: VerticalLabelPlacement,
    pub(crate) weight: u16,
}

/// Pre-measured direct bar label retained to avoid duplicate shaping and preserve
/// `MISSING_GLYPH` parity under `CHART_TOO_SMALL`.
pub(crate) struct PremeasuredLabel {
    pub(crate) text: String,
    pub(crate) metrics: TextBoxMetrics,
}

/// Result of pre-measuring explicit-`yLim` direct bar labels for `top_pad` reservation.
pub(crate) struct ExplicitYLimTopPad {
    pub(crate) top_pad: Pt,
    pub(crate) labels: Vec<PremeasuredLabel>,
    pub(crate) missing_glyphs: Vec<MissingGlyph>,
}

impl Default for ExplicitYLimTopPad {
    fn default() -> Self {
        Self {
            top_pad: Pt::ZERO,
            labels: Vec::new(),
            missing_glyphs: Vec::new(),
        }
    }
}

/// Pre-measures all direct bar labels under a valid explicit `y_lim`, computing `top_pad` from
/// `Above`-placed labels and preserving every `MissingGlyph` in caller iteration order.
pub(crate) fn premeasure_explicit_ylim_labels<F, I>(
    y_lim: Option<(f64, f64)>,
    capacity: usize,
    resolved_vp: ResolvedChartViewport,
    theme: &ChartTheme,
    fonts: &dyn FontMeasurer,
    build_entries: F,
) -> Result<ExplicitYLimTopPad, ChartError>
where
    F: FnOnce(f64, f64) -> I,
    I: IntoIterator<Item = Result<PremeasureLabelEntry, ChartError>>,
{
    let Some((y_min, y_max)) = y_lim else {
        return Ok(ExplicitYLimTopPad::default());
    };
    if !y_min.is_finite() || !y_max.is_finite() || y_min >= y_max {
        return Ok(ExplicitYLimTopPad::default());
    }

    let label_gap = bar_label_gap_pt(resolved_vp);
    let family_refs: Vec<&str> = theme.font_families.iter().map(String::as_str).collect();

    let iter = build_entries(y_min, y_max).into_iter();
    let mut cached = Vec::with_capacity(capacity);
    let mut missing_glyphs = Vec::new();
    let mut max_above_ascent = 0.0_f64;
    let mut has_above_label = false;

    for raw_entry in iter {
        let entry = raw_entry?;
        let style = TextMeasureStyle {
            families: &family_refs,
            size: resolved_vp.typography.value_size,
            weight: entry.weight,
            italic: false,
            letter_spacing: Pt::ZERO,
            tnum: true,
        };
        let measured = fonts.measure_text(&entry.text, &style);
        missing_glyphs.extend(measured.missing_glyphs.iter().copied());
        if entry.placement == VerticalLabelPlacement::Above {
            has_above_label = true;
            let asc = f64::from(measured.ascent.get()).max(f64::from(measured.cap_height.get()));
            max_above_ascent = max_above_ascent.max(asc);
        }
        cached.push(PremeasuredLabel {
            text: entry.text,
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

/// Returns cached pre-measured label text/metrics when present, otherwise formats, measures,
/// and records `missing_glyphs` on `ctx`.
pub(crate) fn resolve_bar_label(
    cached: Option<&PremeasuredLabel>,
    format_text: impl FnOnce() -> Result<String, ChartError>,
    ctx: &mut CartesianPlotContext<'_>,
    style: &TextMeasureStyle<'_>,
) -> Result<(String, TextBoxMetrics), ChartError> {
    match cached {
        Some(entry) => Ok((entry.text.clone(), entry.metrics)),
        None => {
            let text = format_text()?;
            let measured = ctx.fonts.measure_text(&text, style);
            ctx.missing_glyphs
                .extend(measured.missing_glyphs.iter().copied());
            Ok((text, TextBoxMetrics::from_measured(&measured)))
        }
    }
}

/// Geometry and styling for a single crisp-cornered vertical bar span `[lo, hi]`.
#[derive(Debug, Clone, Copy)]
pub(crate) struct VerticalBarRect {
    pub(crate) x: Pt,
    pub(crate) width: Pt,
    pub(crate) lo: f64,
    pub(crate) hi: f64,
    pub(crate) color: Rgba,
}

/// Resolved vertical plot-box domain and `f64` pixel bounds used for bar clamping and omission.
#[derive(Debug, Clone, Copy)]
pub(crate) struct VerticalPlotBounds {
    pub(crate) d_min: f64,
    pub(crate) d_max: f64,
    pub(crate) plot_top: f64,
    pub(crate) plot_bottom: f64,
    pub(crate) clip_pad: f64,
}

impl VerticalPlotBounds {
    pub(crate) fn from_context(ctx: &CartesianPlotContext<'_>) -> Self {
        let (d_min, d_max) = ctx.value_scale.domain();
        let plot_top = f64::from(ctx.plot_box.y().get());
        let plot_h = f64::from(ctx.plot_box.height().get());
        Self {
            d_min,
            d_max,
            plot_top,
            plot_bottom: plot_top + plot_h,
            clip_pad: plot_h.min(1.0),
        }
    }

    fn map_clamped_y(&self, scale: &LinearScale, value: f64) -> Result<f64, ChartError> {
        if value > self.d_max {
            Ok(self.plot_top - self.clip_pad)
        } else if value < self.d_min {
            Ok(self.plot_bottom + self.clip_pad)
        } else {
            Ok(f64::from(scale.map(value)?.get()).clamp(
                self.plot_top - self.clip_pad,
                self.plot_bottom + self.clip_pad,
            ))
        }
    }

    /// Emits a vertical `radius = 0pt` unstroked `Rect` and records its visible `Aabb` obstacle,
    /// omitting zero-span, wholly out-of-range, or quantized zero-size bars.
    ///
    /// Returns `true` iff a bar primitive was emitted.
    pub(crate) fn emit_bar_rect(
        &self,
        ctx: &mut CartesianPlotContext<'_>,
        bar: VerticalBarRect,
        obstacles: &mut SeriesObstacles,
    ) -> Result<bool, ChartError> {
        if bar.hi <= bar.lo || bar.width <= Pt::ZERO || bar.hi <= self.d_min || bar.lo >= self.d_max
        {
            return Ok(false);
        }

        let y_lo = self.map_clamped_y(ctx.value_scale, bar.lo)?;
        let y_hi = self.map_clamped_y(ctx.value_scale, bar.hi)?;
        let top = y_lo.min(y_hi);
        let bot = y_lo.max(y_hi);
        let y = pt_from_f64("bar.y", top)?;
        let height = pt_non_neg_from_f64("bar.height", (bot - top).max(0.0))?;
        let vis_top = top.clamp(self.plot_top, self.plot_bottom);
        let vis_bot = bot.clamp(self.plot_top, self.plot_bottom);
        if height <= Pt::ZERO || vis_bot <= vis_top {
            return Ok(false);
        }

        ctx.clipped_primitives.push(ChartPrimitive::Rect {
            rect: Rect::new(bar.x, y, bar.width, height)?,
            radius: Pt::ZERO,
            fill: Some(bar.color),
            stroke: None,
        });
        let x_f64 = f64::from(bar.x.get());
        let w_f64 = f64::from(bar.width.get());
        obstacles
            .rects
            .push(Aabb::from_ltrb(x_f64, vis_top, x_f64 + w_f64, vis_bot));
        Ok(true)
    }
}

/// Parameters for emitting a centered tabular vertical bar label and registering its AABB.
pub(crate) struct VerticalBarLabel {
    pub(crate) x: Pt,
    pub(crate) anchor_val: f64,
    pub(crate) placement: VerticalLabelPlacement,
    pub(crate) weight: u16,
    pub(crate) y_field: &'static str,
    pub(crate) text: String,
    pub(crate) metrics: TextBoxMetrics,
}

/// Emits an unclipped `'tnum' 1` direct bar label anchored above or below `label.anchor_val`
/// (clamped to the active value domain) and appends its measured AABB to `label_boxes`.
pub(crate) fn emit_vertical_bar_label(
    ctx: &mut CartesianPlotContext<'_>,
    label: VerticalBarLabel,
    label_boxes: &mut Vec<Rect>,
) -> Result<(), ChartError> {
    let (d_min, d_max) = ctx.value_scale.domain();
    let anchor_y = f64::from(
        ctx.value_scale
            .map(label.anchor_val.clamp(d_min, d_max))?
            .get(),
    );
    let label_gap = bar_label_gap_pt(ctx.resolved_viewport);
    let (pos_y_f64, baseline) = match label.placement {
        VerticalLabelPlacement::Below => (anchor_y + label_gap, ChartTextBaseline::Hanging),
        VerticalLabelPlacement::Above => (anchor_y - label_gap, ChartTextBaseline::Alphabetic),
    };
    let position = Point {
        x: label.x,
        y: pt_from_f64(label.y_field, pos_y_f64)?,
    };
    label_boxes.push(chart_text_aabb(
        position,
        ChartTextAnchor::Middle,
        baseline,
        label.metrics,
    )?);
    ctx.unclipped_primitives
        .push(ChartPrimitive::Text(ChartText {
            content: label.text,
            position,
            anchor: ChartTextAnchor::Middle,
            baseline,
            size: ctx.resolved_viewport.typography.value_size,
            weight: label.weight,
            italic: false,
            tnum: true,
            color: ctx.theme.label_color,
        }));
    Ok(())
}
