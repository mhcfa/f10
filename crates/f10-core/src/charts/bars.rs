//! Shared internal helpers for bar-family chart presets (`timelineBars`, `stackedTimelineBars`,
//! `groupedBars`, `varianceBridge`, `horizontalBars`, `groupedHorizontalBars`, and `footballField`).

use crate::charts::cartesian::{
    CartesianFrameSpec, CartesianPlotContext, LegendEntry, LegendSwatch,
};
use crate::charts::marks::{
    Aabb, ChartMark, GrowthArrowPadOptions, GrowthArrowPrimaryLabels, SeriesObstacles,
    apply_growth_arrow_frame_pads,
};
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

pub(crate) const fn bar_label_gap_pt(resolved_vp: ResolvedChartViewport) -> f64 {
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

/// Side of a horizontal bar endpoint where a direct value label anchors.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum HorizontalLabelPlacement {
    Left,
    Right,
}

/// Chooses `Left` when `val` lies left of the clamped baseline (or equals a negative baseline), else `Right`.
pub(crate) fn horizontal_label_placement(val: f64, baseline_val: f64) -> HorizontalLabelPlacement {
    if val < baseline_val || (val == baseline_val && val < 0.0) {
        HorizontalLabelPlacement::Left
    } else {
        HorizontalLabelPlacement::Right
    }
}

/// Validates a single-series dense value vector against `category_count` and finiteness,
/// normalizing `-0.0` to `+0.0`.
pub(crate) fn prepare_single_series_values(
    values: &[f64],
    category_count: usize,
) -> Result<Vec<f64>, ChartError> {
    if values.len() != category_count {
        return Err(ChartError::InvalidInput {
            field: "values",
            message: format!(
                "values length ({}) must match categories length ({category_count})",
                values.len(),
            ),
        });
    }
    let mut normalized = Vec::with_capacity(values.len());
    for (idx, &val) in values.iter().enumerate() {
        if !val.is_finite() {
            return Err(ChartError::InvalidInput {
                field: "values",
                message: format!("values[{idx}] must be finite (got {val})"),
            });
        }
        normalized.push(normalize_f64_zero(val));
    }
    Ok(normalized)
}

/// Uniform sub-slot layout dividing one categorical band across `series_count` clustered bars.
#[derive(Debug, Clone, Copy)]
pub(crate) struct ClusterSlotLayout {
    pub(crate) slot_size: f64,
    pub(crate) bar_size: Pt,
    pub(crate) inner_inset: f64,
}

/// Computes the quantized center coordinate for clustered sub-slot `series_idx` using the shared
/// `(band_start + series_idx * slot_size) + 0.5 * slot_size` evaluation order for probe & render.
pub(crate) fn cluster_slot_center(
    band_start_f64: f64,
    slot_size: f64,
    series_idx: usize,
    field: &'static str,
) -> Result<Pt, ChartError> {
    pt_from_f64(
        field,
        (band_start_f64 + (series_idx as f64) * slot_size) + 0.5 * slot_size,
    )
}

impl ClusterSlotLayout {
    pub(crate) fn slot_start(self, band_start_f64: f64, series_idx: usize) -> f64 {
        band_start_f64 + (series_idx as f64) * self.slot_size
    }

    pub(crate) fn bar_start(
        self,
        band_start_f64: f64,
        series_idx: usize,
        field: &'static str,
    ) -> Result<Pt, ChartError> {
        pt_from_f64(
            field,
            self.slot_start(band_start_f64, series_idx) + self.inner_inset,
        )
    }

    pub(crate) fn bar_center(
        self,
        band_start_f64: f64,
        series_idx: usize,
        field: &'static str,
    ) -> Result<Pt, ChartError> {
        cluster_slot_center(band_start_f64, self.slot_size, series_idx, field)
    }
}

/// Computes uniform sub-slot spacing and un-clamped quantized `bar_size` for clustered bars.
pub(crate) fn compute_cluster_slot_layout(
    band_size: Pt,
    series_count: usize,
    inner_fill_ratio: f64,
    size_field: &'static str,
) -> Result<ClusterSlotLayout, ChartError> {
    if series_count == 0 {
        return Err(ChartError::InvalidInput {
            field: "series",
            message: "series must contain at least one series".to_owned(),
        });
    }
    let band_f64 = f64::from(band_size.get());
    let slot_size = band_f64 / (series_count as f64);
    let bar_size = pt_non_neg_from_f64(size_field, slot_size * inner_fill_ratio)?;
    let inner_inset = 0.5 * slot_size * (1.0 - inner_fill_ratio);
    Ok(ClusterSlotLayout {
        slot_size,
        bar_size,
        inner_inset,
    })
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

/// Pre-measurement input describing one direct bar label's text, anchor value, side, and weight.
pub(crate) struct PremeasureLabelEntry {
    pub(crate) text: String,
    pub(crate) anchor_val: f64,
    pub(crate) placement: VerticalLabelPlacement,
    pub(crate) weight: u16,
}

/// Pre-measured direct bar label retained to avoid duplicate shaping and preserve
/// `MISSING_GLYPH` parity under `CHART_TOO_SMALL`.
pub(crate) struct PremeasuredLabel {
    pub(crate) text: String,
    pub(crate) metrics: TextBoxMetrics,
}

/// Per-label clearance demand recorded under explicit `y_lim` for unified closed-form pad solving.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct VerticalLabelDemand {
    pub(crate) anchor_val: f64,
    pub(crate) placement: VerticalLabelPlacement,
    pub(crate) extent: f64,
}

/// Primary label visibility and demand accounting carried on `VerticalLabelPads`.
#[derive(Debug, Default)]
enum VerticalLabelDemandState {
    #[default]
    Hidden,
    Unreserved,
    Explicit(Vec<VerticalLabelDemand>),
}

/// Result of pre-measuring vertical direct bar labels for `top_pad` and `bottom_pad` reservation.
pub(crate) struct VerticalLabelPads {
    pub(crate) top_pad: Pt,
    pub(crate) bottom_pad: Pt,
    pub(crate) labels: Vec<PremeasuredLabel>,
    pub(crate) missing_glyphs: Vec<MissingGlyph>,
    demand_state: VerticalLabelDemandState,
}

impl Default for VerticalLabelPads {
    fn default() -> Self {
        Self {
            top_pad: Pt::ZERO,
            bottom_pad: Pt::ZERO,
            labels: Vec::new(),
            missing_glyphs: Vec::new(),
            demand_state: VerticalLabelDemandState::Hidden,
        }
    }
}

impl VerticalLabelPads {
    fn unreserved() -> Self {
        Self {
            demand_state: VerticalLabelDemandState::Unreserved,
            ..Self::default()
        }
    }
}

/// Shared inputs for `premeasure_vertical_bar_labels`.
pub(crate) struct VerticalPremeasureArgs<'a> {
    pub(crate) y_lim: Option<(f64, f64)>,
    pub(crate) auto_domain_values: &'a [f64],
    pub(crate) mark_domain_values: &'a [f64],
    pub(crate) capacity: usize,
    pub(crate) resolved_vp: ResolvedChartViewport,
    pub(crate) theme: &'a ChartTheme,
    pub(crate) fonts: &'a dyn FontMeasurer,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ExplicitDemandMode {
    Record,
    Skip,
}

fn measure_vertical_bar_labels(
    args: &VerticalPremeasureArgs<'_>,
    entries: impl IntoIterator<Item = Result<PremeasureLabelEntry, ChartError>>,
    capacity: usize,
    above_min_anchor: Option<f64>,
    below_max_anchor: Option<f64>,
    explicit_demand_mode: ExplicitDemandMode,
) -> Result<VerticalLabelPads, ChartError> {
    let label_gap = bar_label_gap_pt(args.resolved_vp);
    let family_refs: Vec<&str> = args
        .theme
        .font_families
        .iter()
        .map(String::as_str)
        .collect();
    let mut cached = Vec::with_capacity(capacity);
    let mut missing_glyphs = Vec::new();
    let mut explicit_demands = match explicit_demand_mode {
        ExplicitDemandMode::Record => Vec::with_capacity(capacity),
        ExplicitDemandMode::Skip => Vec::new(),
    };
    let mut max_above_ascent = 0.0_f64;
    let mut max_below_height = 0.0_f64;
    let mut has_above_label = false;
    let mut has_below_label = false;

    for raw_entry in entries {
        let entry = raw_entry?;
        let style = TextMeasureStyle {
            families: &family_refs,
            size: args.resolved_vp.typography.value_size,
            weight: entry.weight,
            italic: false,
            letter_spacing: Pt::ZERO,
            tnum: true,
        };
        let measured = args.fonts.measure_text(&entry.text, &style);
        missing_glyphs.extend(measured.missing_glyphs.iter().copied());
        let asc = f64::from(measured.ascent.get()).max(f64::from(measured.cap_height.get()));
        let below_h = f64::from(measured.cap_height.get()) + f64::from(measured.descent.get());
        match explicit_demand_mode {
            ExplicitDemandMode::Record => {
                let extent = match entry.placement {
                    VerticalLabelPlacement::Above => label_gap + asc,
                    VerticalLabelPlacement::Below => label_gap + below_h,
                };
                explicit_demands.push(VerticalLabelDemand {
                    anchor_val: entry.anchor_val,
                    placement: entry.placement,
                    extent,
                });
            }
            ExplicitDemandMode::Skip => {}
        }
        match entry.placement {
            VerticalLabelPlacement::Above
                if above_min_anchor.is_some_and(|min_anchor| entry.anchor_val >= min_anchor) =>
            {
                has_above_label = true;
                max_above_ascent = max_above_ascent.max(asc);
            }
            VerticalLabelPlacement::Below
                if below_max_anchor.is_some_and(|max_anchor| entry.anchor_val <= max_anchor) =>
            {
                has_below_label = true;
                max_below_height = max_below_height.max(below_h);
            }
            VerticalLabelPlacement::Above | VerticalLabelPlacement::Below => {}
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
    let bottom_pad = if has_below_label {
        pt_non_neg_from_f64("bottom_pad", label_gap + max_below_height)?
    } else {
        Pt::ZERO
    };
    let demand_state = match explicit_demand_mode {
        ExplicitDemandMode::Record => VerticalLabelDemandState::Explicit(explicit_demands),
        ExplicitDemandMode::Skip => VerticalLabelDemandState::Unreserved,
    };
    Ok(VerticalLabelPads {
        top_pad,
        bottom_pad,
        labels: cached,
        missing_glyphs,
        demand_state,
    })
}

/// Pre-measures vertical direct bar labels under valid explicit `y_lim` (reserving both `top_pad`
/// and `bottom_pad`) or under auto-domain when a zero-anchored domain boundary carries a label
/// within `VALUE_LABEL_HEADROOM_FRACTION` (`12%`) of the boundary (`hi == 0` with `Above` label,
/// or `lo == 0` with `Below` label), preserving exact `MissingGlyph` order under `CHART_TOO_SMALL`.
pub(crate) fn premeasure_vertical_bar_labels<F, I>(
    args: &VerticalPremeasureArgs<'_>,
    build_entries: F,
) -> Result<VerticalLabelPads, ChartError>
where
    F: FnOnce(f64) -> I,
    I: IntoIterator<Item = Result<PremeasureLabelEntry, ChartError>>,
{
    if let Some((y_min, y_max)) = args.y_lim {
        if !y_min.is_finite() || !y_max.is_finite() || y_min >= y_max {
            return Ok(VerticalLabelPads::unreserved());
        }
        let baseline_val = 0.0_f64.clamp(y_min, y_max);
        return measure_vertical_bar_labels(
            args,
            build_entries(baseline_val),
            args.capacity,
            Some(f64::NEG_INFINITY),
            Some(f64::INFINITY),
            ExplicitDemandMode::Record,
        );
    }

    let mut lo = 0.0_f64;
    let mut hi = 0.0_f64;
    for &v in args
        .auto_domain_values
        .iter()
        .chain(args.mark_domain_values.iter())
    {
        if v < lo {
            lo = v;
        }
        if v > hi {
            hi = v;
        }
    }
    let span = hi - lo;
    if !span.is_finite() || span <= 0.0 || (hi > 0.0 && lo < 0.0) {
        return Ok(VerticalLabelPads::unreserved());
    }

    let mut entries = Vec::with_capacity(args.capacity);
    for raw_entry in build_entries(0.0) {
        entries.push(raw_entry?);
    }

    let threshold = VALUE_LABEL_HEADROOM_FRACTION * span;
    let above_min_anchor = (hi == 0.0
        && entries.iter().any(|entry| {
            entry.placement == VerticalLabelPlacement::Above && entry.anchor_val >= hi - threshold
        }))
    .then_some(hi - threshold);
    let below_max_anchor = (lo == 0.0
        && entries.iter().any(|entry| {
            entry.placement == VerticalLabelPlacement::Below && entry.anchor_val <= lo + threshold
        }))
    .then_some(lo + threshold);
    if above_min_anchor.is_none() && below_max_anchor.is_none() {
        return Ok(VerticalLabelPads::unreserved());
    }

    let entry_len = entries.len();
    measure_vertical_bar_labels(
        args,
        entries.into_iter().map(Ok),
        entry_len,
        above_min_anchor,
        below_max_anchor,
        ExplicitDemandMode::Skip,
    )
}

/// Solves vertical bar explicit-`y_lim` label pads and in-domain `growthArrow` pads jointly in one
/// closed-form single-probe pass, appending arrow missing glyphs to `label_pads.missing_glyphs`.
pub(crate) fn apply_vertical_bar_frame_pads(
    frame_spec: &mut CartesianFrameSpec,
    label_pads: &mut VerticalLabelPads,
    marks: &[ChartMark],
    clustered_series_count: Option<usize>,
    resolved_vp: ResolvedChartViewport,
    theme: &ChartTheme,
    fonts: &dyn FontMeasurer,
) -> Result<(), ChartError> {
    let primary_labels = match &label_pads.demand_state {
        VerticalLabelDemandState::Hidden => GrowthArrowPrimaryLabels::ReservedOrAbsent,
        VerticalLabelDemandState::Unreserved => GrowthArrowPrimaryLabels::Unreserved,
        VerticalLabelDemandState::Explicit(demands) => {
            GrowthArrowPrimaryLabels::ExplicitVerticalBarDemands(demands)
        }
    };
    apply_growth_arrow_frame_pads(
        frame_spec,
        marks,
        GrowthArrowPadOptions {
            primary_labels,
            clustered_series_count,
        },
        resolved_vp,
        theme,
        fonts,
        &mut label_pads.missing_glyphs,
    )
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
    /// Returns `Some(visible_aabb)` iff a bar primitive was emitted.
    pub(crate) fn emit_bar_rect(
        &self,
        ctx: &mut CartesianPlotContext<'_>,
        bar: VerticalBarRect,
        obstacles: &mut SeriesObstacles,
    ) -> Result<Option<Aabb>, ChartError> {
        if bar.hi <= bar.lo || bar.width <= Pt::ZERO || bar.hi <= self.d_min || bar.lo >= self.d_max
        {
            return Ok(None);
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
            return Ok(None);
        }

        ctx.clipped_primitives.push(ChartPrimitive::Rect {
            rect: Rect::new(bar.x, y, bar.width, height)?,
            radius: Pt::ZERO,
            fill: Some(bar.color),
            stroke: None,
        });
        let x_f64 = f64::from(bar.x.get());
        let w_f64 = f64::from(bar.width.get());
        let vis_aabb = Aabb::from_ltrb(x_f64, vis_top, x_f64 + w_f64, vis_bot);
        obstacles.rects.push(vis_aabb);
        Ok(Some(vis_aabb))
    }
}

/// Parameters for emitting a centered tabular vertical bar label and registering its AABB.
pub(crate) struct VerticalBarLabel {
    pub(crate) x: Pt,
    pub(crate) anchor_val: f64,
    pub(crate) placement: VerticalLabelPlacement,
    pub(crate) weight: u16,
    pub(crate) color: Rgba,
    pub(crate) y_field: &'static str,
    pub(crate) text: String,
    pub(crate) metrics: TextBoxMetrics,
}

/// Computes quantized baseline position, baseline kind, and tight AABB for a centered vertical bar
/// label anchored above or below `anchor_val` (clamped to the active value domain).
pub(crate) fn compute_vertical_bar_label_geometry(
    ctx: &CartesianPlotContext<'_>,
    x: Pt,
    anchor_val: f64,
    placement: VerticalLabelPlacement,
    metrics: TextBoxMetrics,
    y_field: &'static str,
) -> Result<(Point, ChartTextBaseline, Rect), ChartError> {
    let (d_min, d_max) = ctx.value_scale.domain();
    let anchor_y = f64::from(ctx.value_scale.map(anchor_val.clamp(d_min, d_max))?.get());
    let label_gap = bar_label_gap_pt(ctx.resolved_viewport);
    let (pos_y_f64, baseline) = match placement {
        VerticalLabelPlacement::Below => (anchor_y + label_gap, ChartTextBaseline::Hanging),
        VerticalLabelPlacement::Above => (anchor_y - label_gap, ChartTextBaseline::Alphabetic),
    };
    let position = Point {
        x,
        y: pt_from_f64(y_field, pos_y_f64)?,
    };
    let rect = chart_text_aabb(position, ChartTextAnchor::Middle, baseline, metrics)?;
    Ok((position, baseline, rect))
}

/// Emits an unclipped `'tnum' 1` direct bar label anchored above or below `label.anchor_val`
/// (clamped to the active value domain) and appends its measured AABB to `label_boxes`.
pub(crate) fn emit_vertical_bar_label(
    ctx: &mut CartesianPlotContext<'_>,
    label: VerticalBarLabel,
    label_boxes: &mut Vec<Rect>,
) -> Result<(), ChartError> {
    let (position, baseline, rect) = compute_vertical_bar_label_geometry(
        ctx,
        label.x,
        label.anchor_val,
        label.placement,
        label.metrics,
        label.y_field,
    )?;
    label_boxes.push(rect);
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
            color: label.color,
        }));
    Ok(())
}

/// Pre-measurement input describing one horizontal direct bar label's text, side, and weight.
pub(crate) struct PremeasureHorizontalLabelEntry {
    pub(crate) text: String,
    pub(crate) placement: HorizontalLabelPlacement,
    pub(crate) weight: u16,
}

/// Result of pre-measuring horizontal direct bar labels for `left_pad` and `right_pad` reservation.
pub(crate) struct HorizontalLabelPads {
    pub(crate) left_pad: Pt,
    pub(crate) right_pad: Pt,
    pub(crate) labels: Vec<PremeasuredLabel>,
    pub(crate) missing_glyphs: Vec<MissingGlyph>,
}

impl Default for HorizontalLabelPads {
    fn default() -> Self {
        Self {
            left_pad: Pt::ZERO,
            right_pad: Pt::ZERO,
            labels: Vec::new(),
            missing_glyphs: Vec::new(),
        }
    }
}

/// Pre-measures all horizontal direct bar labels (`'tnum' 1`, per-entry `entry.weight`) under both
/// auto-domain (`x_lim == None`, `baseline_val = 0.0`) and valid explicit `x_lim`
/// (`baseline_val = 0.0.clamp(x_min, x_max)`), preserving every `MissingGlyph` in caller order.
///
/// Returns default zero pads when `x_lim` is invalid (`!min.is_finite() || !max.is_finite() || min >= max`)
/// so `solve_value_domain` returns the canonical `explicit_lim` `ChartError`.
pub(crate) fn premeasure_horizontal_bar_labels<F, I>(
    x_lim: Option<(f64, f64)>,
    capacity: usize,
    resolved_vp: ResolvedChartViewport,
    theme: &ChartTheme,
    fonts: &dyn FontMeasurer,
    build_entries: F,
) -> Result<HorizontalLabelPads, ChartError>
where
    F: FnOnce(f64) -> I,
    I: IntoIterator<Item = Result<PremeasureHorizontalLabelEntry, ChartError>>,
{
    let baseline_val = match x_lim {
        Some((raw_min, raw_max)) => {
            if !raw_min.is_finite() || !raw_max.is_finite() || raw_min >= raw_max {
                return Ok(HorizontalLabelPads::default());
            }
            let x_min = normalize_f64_zero(raw_min);
            let x_max = normalize_f64_zero(raw_max);
            normalize_f64_zero(0.0_f64.clamp(x_min, x_max))
        }
        None => 0.0,
    };

    let label_gap = bar_label_gap_pt(resolved_vp);
    let family_refs: Vec<&str> = theme.font_families.iter().map(String::as_str).collect();

    let mut cached = Vec::with_capacity(capacity);
    let mut missing_glyphs = Vec::new();
    let mut max_left_w = 0.0_f64;
    let mut max_right_w = 0.0_f64;
    let mut has_left_label = false;
    let mut has_right_label = false;

    for raw_entry in build_entries(baseline_val) {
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
        let w = f64::from(measured.width.get());
        match entry.placement {
            HorizontalLabelPlacement::Left => {
                has_left_label = true;
                max_left_w = max_left_w.max(w);
            }
            HorizontalLabelPlacement::Right => {
                has_right_label = true;
                max_right_w = max_right_w.max(w);
            }
        }
        cached.push(PremeasuredLabel {
            text: entry.text,
            metrics: TextBoxMetrics::from_measured(&measured),
        });
    }

    let left_pad = if has_left_label {
        pt_non_neg_from_f64("left_pad", label_gap + max_left_w)?
    } else {
        Pt::ZERO
    };
    let right_pad = if has_right_label {
        pt_non_neg_from_f64("right_pad", label_gap + max_right_w)?
    } else {
        Pt::ZERO
    };

    Ok(HorizontalLabelPads {
        left_pad,
        right_pad,
        labels: cached,
        missing_glyphs,
    })
}

/// Geometry and styling for a single crisp-cornered horizontal bar span `[lo, hi]`.
#[derive(Debug, Clone, Copy)]
pub(crate) struct HorizontalBarRect {
    pub(crate) y: Pt,
    pub(crate) height: Pt,
    pub(crate) lo: f64,
    pub(crate) hi: f64,
    pub(crate) color: Rgba,
}

/// Resolved horizontal plot-box domain and `f64` pixel bounds used for bar clamping and omission.
#[derive(Debug, Clone, Copy)]
pub(crate) struct HorizontalPlotBounds {
    pub(crate) d_min: f64,
    pub(crate) d_max: f64,
    pub(crate) plot_left: f64,
    pub(crate) plot_right: f64,
    pub(crate) clip_pad: f64,
}

impl HorizontalPlotBounds {
    pub(crate) fn from_context(ctx: &CartesianPlotContext<'_>) -> Self {
        let (d_min, d_max) = ctx.value_scale.domain();
        let plot_left = f64::from(ctx.plot_box.x().get());
        let plot_w = f64::from(ctx.plot_box.width().get());
        Self {
            d_min,
            d_max,
            plot_left,
            plot_right: plot_left + plot_w,
            clip_pad: plot_w.min(1.0),
        }
    }

    fn map_clamped_x(&self, scale: &LinearScale, value: f64) -> Result<f64, ChartError> {
        if value < self.d_min {
            Ok(self.plot_left - self.clip_pad)
        } else if value > self.d_max {
            Ok(self.plot_right + self.clip_pad)
        } else {
            Ok(f64::from(scale.map(value)?.get()).clamp(
                self.plot_left - self.clip_pad,
                self.plot_right + self.clip_pad,
            ))
        }
    }

    /// Emits a horizontal `radius = 0pt` unstroked `Rect` and records its visible `Aabb` obstacle,
    /// omitting zero-span, wholly out-of-range, or quantized zero-size bars.
    ///
    /// Returns `Some(visible_aabb)` iff a bar primitive was emitted.
    pub(crate) fn emit_bar_rect(
        &self,
        ctx: &mut CartesianPlotContext<'_>,
        bar: HorizontalBarRect,
        obstacles: &mut SeriesObstacles,
    ) -> Result<Option<Aabb>, ChartError> {
        if bar.hi <= bar.lo
            || bar.height <= Pt::ZERO
            || bar.hi <= self.d_min
            || bar.lo >= self.d_max
        {
            return Ok(None);
        }

        let x_lo = self.map_clamped_x(ctx.value_scale, bar.lo)?;
        let x_hi = self.map_clamped_x(ctx.value_scale, bar.hi)?;
        let left = x_lo.min(x_hi);
        let right = x_lo.max(x_hi);
        let x = pt_from_f64("bar.x", left)?;
        let width = pt_non_neg_from_f64("bar.width", (right - left).max(0.0))?;
        let vis_left = left.clamp(self.plot_left, self.plot_right);
        let vis_right = right.clamp(self.plot_left, self.plot_right);
        if width <= Pt::ZERO || vis_right <= vis_left {
            return Ok(None);
        }

        ctx.clipped_primitives.push(ChartPrimitive::Rect {
            rect: Rect::new(x, bar.y, width, bar.height)?,
            radius: Pt::ZERO,
            fill: Some(bar.color),
            stroke: None,
        });
        let y_f64 = f64::from(bar.y.get());
        let h_f64 = f64::from(bar.height.get());
        let vis_aabb = Aabb::from_ltrb(vis_left, y_f64, vis_right, y_f64 + h_f64);
        obstacles.rects.push(vis_aabb);
        Ok(Some(vis_aabb))
    }
}

/// Parameters for emitting a tabular horizontal bar direct label and registering its AABB.
pub(crate) struct HorizontalBarLabel {
    pub(crate) y: Pt,
    pub(crate) anchor_val: f64,
    pub(crate) placement: HorizontalLabelPlacement,
    pub(crate) weight: u16,
    pub(crate) x_field: &'static str,
    pub(crate) text: String,
    pub(crate) metrics: TextBoxMetrics,
}

/// Emits an unclipped `'tnum' 1` direct horizontal bar label anchored left or right of
/// `label.anchor_val` (clamped to the active value domain) and appends its measured AABB to
/// `label_boxes`.
pub(crate) fn emit_horizontal_bar_label(
    ctx: &mut CartesianPlotContext<'_>,
    label: HorizontalBarLabel,
    label_boxes: &mut Vec<Rect>,
) -> Result<(), ChartError> {
    let (d_min, d_max) = ctx.value_scale.domain();
    let anchor_x = f64::from(
        ctx.value_scale
            .map(label.anchor_val.clamp(d_min, d_max))?
            .get(),
    );
    let label_gap = bar_label_gap_pt(ctx.resolved_viewport);
    let (pos_x_f64, anchor) = match label.placement {
        HorizontalLabelPlacement::Left => (anchor_x - label_gap, ChartTextAnchor::End),
        HorizontalLabelPlacement::Right => (anchor_x + label_gap, ChartTextAnchor::Start),
    };
    let position = Point {
        x: pt_from_f64(label.x_field, pos_x_f64)?,
        y: label.y,
    };
    label_boxes.push(chart_text_aabb(
        position,
        anchor,
        ChartTextBaseline::CapCenter,
        label.metrics,
    )?);
    ctx.unclipped_primitives
        .push(ChartPrimitive::Text(ChartText {
            content: label.text,
            position,
            anchor,
            baseline: ChartTextBaseline::CapCenter,
            size: ctx.resolved_viewport.typography.value_size,
            weight: label.weight,
            italic: false,
            tnum: true,
            color: ctx.theme.label_color,
        }));
    Ok(())
}
