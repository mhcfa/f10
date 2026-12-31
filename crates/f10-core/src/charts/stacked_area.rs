//! Pure-Rust `stackedArea` vertical stacked area chart preset with overflow-safe `f64` band
//! slab clipping, active-interval splitting, two-pass fill/stroke z-order, right-edge 1D PAV
//! endpoint labels, filled-area trapezoid obstacles, and shared overlay marks.

use std::borrow::Cow;
use std::num::NonZeroUsize;

use crate::charts::cartesian::{
    CartesianChrome, CartesianFrameSpec, CartesianPlotContext, ChartLegendLoc, ChartOrientation,
    LegendEntry, LegendSwatch, ValueDomainMode, ZeroBaselinePolicy,
    render_cartesian_frame_with_premeasured, validate_forecast_start,
};
use crate::charts::marks::{
    AreaTrapezoid, AxisLimitKind, ChartMark, GrowthArrowPadOptions, GrowthArrowPrimaryLabels,
    MIN_VISIBLE_BAND_SWATCH_OPACITY, PlotCanvas, PresetLegendDefault, PrimaryOverlayContext,
    Segment2D, SeriesObstacles, apply_growth_arrow_frame_pads, collect_mark_domain_values,
    extract_secondary_axis_spec, finalize_overlay_marks_and_collisions, has_secondary_line_overlay,
    resolve_chart_legend, scale_rgba_alpha, validate_marks,
};
use crate::charts::multi_scenario_lines::series::{
    clip_segment_to_value_slab, flush_polyline_chain,
};
use crate::charts::multi_scenario_lines::{
    END_LABEL_WEIGHT, RightEdgeEndLabelItem, RightEdgeLabelParams, RightEdgeTieBreak,
    cap_center_offsets, category_center, emit_right_edge_end_labels, end_label_gap_pt,
    end_label_min_gap_pt,
};
use crate::charts::scales::{
    CompensatedSum, normalize_f64_zero, validate_categories, validate_series_name,
};
use crate::charts::scene::{
    ChartClipState, ChartError, ChartNumericText, ChartOutput, ChartPrimitive,
    ChartStackedAreaStats, ChartStroke, ChartViewport, ResolvedChartLabelText, TextBoxMetrics,
    pt_from_f64, pt_non_neg_from_f64,
};
use crate::charts::tag::{ChartGeometryAnchor, ChartPart, ChartTag, ChartTarget};
use crate::charts::theme::{ChartTheme, ResolvedChartViewport};
use crate::format::{FormatError, NumericSignMode, ValueFormatSpec};
use crate::geometry::{Point, Pt};
use crate::spec::{EndLabelMode, Rgba, SeriesEmphasis, StackMode, StrokeStyle};
use crate::text::{FontMeasurer, MissingGlyph, TextMeasureStyle};

/// Default fill alpha multiplier for `stackedArea` bands when `fill_opacity` is omitted.
pub const DEFAULT_STACKED_AREA_FILL_OPACITY: f32 = 0.78;

/// Default `valueFmt` applied to `stackedArea` when `stack_mode == StackMode::Percent` and
/// `value_fmt` is omitted.
pub(crate) const DEFAULT_STACKED_AREA_PERCENT_FMT: &str = "{:.0%}";

/// Resolves the effective `ValueFormatSpec` for `stackedArea`: explicit `value_fmt` always wins;
/// omitted `value_fmt` defaults to `"{:.0%}"` under `StackMode::Percent` and `None` under
/// `StackMode::Absolute`.
pub(crate) fn resolve_stacked_area_value_fmt<'a>(
    stack_mode: StackMode,
    value_fmt: Option<&'a ValueFormatSpec>,
) -> Result<Option<Cow<'a, ValueFormatSpec>>, FormatError> {
    if let Some(explicit) = value_fmt {
        return Ok(Some(Cow::Borrowed(explicit)));
    }
    match stack_mode {
        StackMode::Absolute => Ok(None),
        StackMode::Percent => Ok(Some(Cow::Owned(ValueFormatSpec::parse(
            DEFAULT_STACKED_AREA_PERCENT_FMT,
        )?))),
    }
}

const STACKED_AREA_STROKE_REGULAR_PT: f64 = 1.25;
const STACKED_AREA_STROKE_COMPACT_PT: f64 = 1.0;

const fn stacked_area_stroke_width_pt(is_compact: bool) -> f64 {
    if is_compact {
        STACKED_AREA_STROKE_COMPACT_PT
    } else {
        STACKED_AREA_STROKE_REGULAR_PT
    }
}

/// Bound, theme-token-free dense area series inside `StackedAreaInput`.
#[derive(Debug, Clone, PartialEq)]
pub struct AreaSeriesInput {
    pub name: String,
    pub values: Vec<f64>,
    pub color: Option<Rgba>,
}

struct PreparedAreaSeries {
    name: String,
    values: Vec<f64>,
    color: Rgba,
}

fn prepare_area_series(
    series: &[AreaSeriesInput],
    category_count: usize,
    theme: &ChartTheme,
) -> Result<Vec<PreparedAreaSeries>, ChartError> {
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
    let mut prepared = Vec::with_capacity(series.len());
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
        prepared.push(PreparedAreaSeries {
            name: s.name.clone(),
            values: normalized,
            color: s.color.unwrap_or(palette_color),
        });
    }
    Ok(prepared)
}

/// Bound, theme-token-free input for the `stackedArea` chart preset.
#[derive(Debug, Clone, PartialEq)]
pub struct StackedAreaInput {
    pub categories: Vec<String>,
    pub series: Vec<AreaSeriesInput>,
    pub forecast_start: Option<usize>,
    pub axis_label: Option<String>,
    pub value_fmt: Option<ValueFormatSpec>,
    pub y_lim: Option<(f64, f64)>,
    pub fill_opacity: Option<f32>,
    pub stack_mode: StackMode,
    pub end_labels: EndLabelMode,
    pub category_tick_step: Option<NonZeroUsize>,
    pub legend_loc: Option<ChartLegendLoc>,
    pub legend_ncol: Option<NonZeroUsize>,
    pub chrome: CartesianChrome,
    pub marks: Vec<ChartMark>,
}

/// Accumulation failure returned when stacking non-negative `stackedArea` series.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum StackedAreaAccumError {
    NegativeValue {
        series_idx: usize,
        category_idx: usize,
        value: f64,
    },
    Overflow {
        series_idx: usize,
        category_idx: usize,
    },
    ZeroColumnTotal {
        category_idx: usize,
    },
    ShareUnderflow {
        series_idx: usize,
        category_idx: usize,
    },
}

/// Monotonic cumulative upper envelopes per series (`upper[s][c] = sum_{k=0..=s} values[k][c]`,
/// normalized to `[0.0, 1.0]` under `StackMode::Percent`).
pub(crate) struct StackedAreaLayers {
    upper: Vec<Vec<f64>>,
    normalized_values: Option<Vec<Vec<f64>>>,
}

impl StackedAreaLayers {
    /// Returns the total stacked column heights (`upper[S - 1]`).
    pub(crate) fn totals(&self) -> &[f64] {
        self.upper.last().map_or(&[], Vec::as_slice)
    }

    /// Returns effective per-series values for `series_idx` (normalized shares under
    /// `StackMode::Percent`, raw `fallback` slice under `StackMode::Absolute`).
    pub(crate) fn series_values<'a>(&'a self, series_idx: usize, fallback: &'a [f64]) -> &'a [f64] {
        self.normalized_values
            .as_ref()
            .and_then(|rows| rows.get(series_idx))
            .map_or(fallback, Vec::as_slice)
    }

    fn lower_boundary(&self, series_idx: usize, category_idx: usize) -> f64 {
        if series_idx == 0 {
            0.0
        } else {
            self.upper
                .get(series_idx - 1)
                .and_then(|row| row.get(category_idx))
                .copied()
                .unwrap_or(0.0)
        }
    }

    fn upper_boundary(&self, series_idx: usize, category_idx: usize) -> f64 {
        self.upper
            .get(series_idx)
            .and_then(|row| row.get(category_idx))
            .copied()
            .unwrap_or(0.0)
    }
}

/// Validates non-negativity across all series and accumulates monotonic stacked envelopes,
/// rejecting negative values, finite-`f64` cumulative column sum overflows, and (under
/// `StackMode::Percent`) all-zero columns or positive shares underflowing to `0.0`.
pub(crate) fn accumulate_stacked_area(
    category_count: usize,
    series_values: &[&[f64]],
    stack_mode: StackMode,
) -> Result<StackedAreaLayers, StackedAreaAccumError> {
    for (series_idx, values) in series_values.iter().enumerate() {
        for (category_idx, &raw_val) in values.iter().enumerate() {
            if raw_val < 0.0 {
                return Err(StackedAreaAccumError::NegativeValue {
                    series_idx,
                    category_idx,
                    value: raw_val,
                });
            }
        }
    }

    let mut col_sums = vec![CompensatedSum::default(); category_count];
    let mut upper: Vec<Vec<f64>> = Vec::with_capacity(series_values.len());
    for (series_idx, values) in series_values.iter().enumerate() {
        let mut row = Vec::with_capacity(category_count);
        for category_idx in 0..category_count {
            let val = values.get(category_idx).copied().unwrap_or(0.0);
            let prev = if series_idx == 0 {
                0.0
            } else {
                upper
                    .get(series_idx - 1)
                    .and_then(|prev_row| prev_row.get(category_idx))
                    .copied()
                    .unwrap_or(0.0)
            };
            let next = col_sums
                .get_mut(category_idx)
                .and_then(|acc| acc.add(val))
                .ok_or(StackedAreaAccumError::Overflow {
                    series_idx,
                    category_idx,
                })?;
            row.push(normalize_f64_zero(next.max(prev)));
        }
        upper.push(row);
    }

    match stack_mode {
        StackMode::Absolute => Ok(StackedAreaLayers {
            upper,
            normalized_values: None,
        }),
        StackMode::Percent => {
            let raw_totals: Vec<f64> = upper
                .last()
                .cloned()
                .unwrap_or_else(|| vec![0.0; category_count]);
            for (category_idx, &total) in raw_totals.iter().enumerate() {
                if total == 0.0 {
                    return Err(StackedAreaAccumError::ZeroColumnTotal { category_idx });
                }
            }

            let mut normalized_values: Vec<Vec<f64>> = Vec::with_capacity(series_values.len());
            for (series_idx, values) in series_values.iter().enumerate() {
                let mut share_row = Vec::with_capacity(category_count);
                for (category_idx, &raw_total) in raw_totals.iter().enumerate() {
                    let raw_val = values.get(category_idx).copied().unwrap_or(0.0);
                    let share = if raw_val == 0.0 {
                        0.0
                    } else {
                        let ratio = raw_val / raw_total;
                        if !ratio.is_finite() || ratio == 0.0 {
                            return Err(StackedAreaAccumError::ShareUnderflow {
                                series_idx,
                                category_idx,
                            });
                        }
                        normalize_f64_zero(ratio)
                    };
                    share_row.push(share);
                }
                normalized_values.push(share_row);
            }

            for row in &mut upper {
                for (entry, &raw_total) in row.iter_mut().zip(&raw_totals) {
                    *entry = normalize_f64_zero(*entry / raw_total);
                }
            }

            Ok(StackedAreaLayers {
                upper,
                normalized_values: Some(normalized_values),
            })
        }
    }
}

struct PreparedEndLabel {
    label: ResolvedChartLabelText,
    metrics: TextBoxMetrics,
    top_offset: f64,
    bottom_offset: f64,
}

struct PreparedAreaEndLabels {
    labels: Vec<Option<PreparedEndLabel>>,
    missing_glyphs: Vec<MissingGlyph>,
    end_label_gap: f64,
    right_pad: Pt,
    top_pad: Pt,
    max_right_top_offset: f64,
    max_right_bot_offset: f64,
}

fn premeasure_area_end_labels(
    series: &[PreparedAreaSeries],
    layers: &StackedAreaLayers,
    end_labels: EndLabelMode,
    value_fmt: Option<&ValueFormatSpec>,
    resolved_vp: ResolvedChartViewport,
    theme: &ChartTheme,
    fonts: &dyn FontMeasurer,
) -> Result<PreparedAreaEndLabels, ChartError> {
    let end_label_gap = end_label_gap_pt(resolved_vp.is_compact);
    let Some(last_cat_idx) = layers.totals().len().checked_sub(1) else {
        return Ok(PreparedAreaEndLabels {
            labels: Vec::new(),
            missing_glyphs: Vec::new(),
            end_label_gap,
            right_pad: Pt::ZERO,
            top_pad: Pt::ZERO,
            max_right_top_offset: 0.0,
            max_right_bot_offset: 0.0,
        });
    };
    if end_labels == EndLabelMode::None {
        return Ok(PreparedAreaEndLabels {
            labels: Vec::new(),
            missing_glyphs: Vec::new(),
            end_label_gap,
            right_pad: Pt::ZERO,
            top_pad: Pt::ZERO,
            max_right_top_offset: 0.0,
            max_right_bot_offset: 0.0,
        });
    }

    let end_label_tnum = match end_labels {
        EndLabelMode::NameAndValue => true,
        EndLabelMode::Name | EndLabelMode::None => false,
    };
    let family_refs: Vec<&str> = theme.font_families.iter().map(String::as_str).collect();
    let end_label_style = TextMeasureStyle {
        families: &family_refs,
        size: resolved_vp.typography.value_size,
        weight: END_LABEL_WEIGHT,
        italic: false,
        letter_spacing: Pt::ZERO,
        tnum: end_label_tnum,
    };

    let mut labels = Vec::with_capacity(series.len());
    let mut missing_glyphs = Vec::new();
    let mut max_right_label_w = 0.0_f64;
    let mut max_right_top_offset = 0.0_f64;
    let mut max_right_bot_offset = 0.0_f64;

    for (s_idx, s) in series.iter().enumerate() {
        let last_val = layers
            .series_values(s_idx, &s.values)
            .get(last_cat_idx)
            .copied()
            .unwrap_or(0.0);
        let resolved = match end_labels {
            EndLabelMode::None => None,
            EndLabelMode::Name => Some(ResolvedChartLabelText::plain(s.name.clone())),
            EndLabelMode::NameAndValue => Some(ResolvedChartLabelText::from_numeric(
                ChartNumericText::single(
                    format!("{} ", s.name),
                    last_val,
                    value_fmt.cloned(),
                    NumericSignMode::Standard,
                    String::new(),
                )?,
            )?),
        };
        let prepared = resolved.map(|label| {
            let measured = fonts.measure_text(&label.text, &end_label_style);
            missing_glyphs.extend(measured.missing_glyphs.iter().copied());
            let metrics = TextBoxMetrics::from_measured(&measured);
            let (top_offset, bottom_offset) = cap_center_offsets(metrics);
            max_right_label_w = max_right_label_w.max(f64::from(metrics.width.get()));
            max_right_top_offset = max_right_top_offset.max(top_offset);
            max_right_bot_offset = max_right_bot_offset.max(bottom_offset);
            PreparedEndLabel {
                label,
                metrics,
                top_offset,
                bottom_offset,
            }
        });
        labels.push(prepared);
    }

    let right_pad = pt_non_neg_from_f64("right_pad", end_label_gap + max_right_label_w)?;
    let top_pad = pt_non_neg_from_f64("top_pad", max_right_top_offset)?;

    Ok(PreparedAreaEndLabels {
        labels,
        missing_glyphs,
        end_label_gap,
        right_pad,
        top_pad,
        max_right_top_offset,
        max_right_bot_offset,
    })
}

/// Renders a vertical zero-anchored `stackedArea` chart at the exact resolved `viewport`.
pub fn render_stacked_area(
    spec: &StackedAreaInput,
    viewport: ChartViewport,
    theme: &ChartTheme,
    fonts: &dyn FontMeasurer,
) -> Result<ChartOutput, ChartError> {
    validate_categories(&spec.categories)?;
    if spec.categories.len() < 2 {
        return Err(ChartError::InvalidInput {
            field: "categories",
            message: format!(
                "stackedArea requires at least 2 categories (got {})",
                spec.categories.len()
            ),
        });
    }
    validate_forecast_start(spec.forecast_start, spec.categories.len())?;
    validate_marks(
        &spec.marks,
        spec.categories.len(),
        ChartOrientation::Vertical,
        None,
    )?;
    if spec.end_labels != EndLabelMode::None && has_secondary_line_overlay(&spec.marks) {
        return Err(ChartError::InvalidInput {
            field: "end_labels",
            message: "secondary lineOverlay requires end_labels to be None".to_owned(),
        });
    }

    let fill_opacity = match spec.fill_opacity {
        Some(raw) => {
            if !raw.is_finite() || !(0.0..=1.0).contains(&raw) {
                return Err(ChartError::InvalidInput {
                    field: "fill_opacity",
                    message: format!("fill_opacity must be finite and in 0.0..=1.0 (got {raw})"),
                });
            }
            if raw == 0.0 { 0.0 } else { raw }
        }
        None => DEFAULT_STACKED_AREA_FILL_OPACITY,
    };

    let resolved_vp = theme.resolve_viewport(viewport)?;
    let is_compact = resolved_vp.is_compact;
    let prepared_series = prepare_area_series(&spec.series, spec.categories.len(), theme)?;
    let series_slices: Vec<&[f64]> = prepared_series
        .iter()
        .map(|s| s.values.as_slice())
        .collect();
    let layers = accumulate_stacked_area(spec.categories.len(), &series_slices, spec.stack_mode)
        .map_err(|err| match err {
            StackedAreaAccumError::NegativeValue {
                series_idx,
                category_idx,
                value,
            } => ChartError::InvalidInput {
                field: "series",
                message: format!(
                    "series[{series_idx}].values[{category_idx}] must be >= 0 (got {value})"
                ),
            },
            StackedAreaAccumError::Overflow {
                series_idx,
                category_idx,
            } => ChartError::InvalidInput {
                field: "series",
                message: format!(
                    "series[{series_idx}].values[{category_idx}] causes cumulative sum overflow at category {category_idx}"
                ),
            },
            StackedAreaAccumError::ZeroColumnTotal { category_idx } => ChartError::InvalidInput {
                field: "series",
                message: format!(
                    "stack_mode `percent` requires cumulative column total at category {category_idx} to be > 0"
                ),
            },
            StackedAreaAccumError::ShareUnderflow {
                series_idx,
                category_idx,
            } => ChartError::InvalidInput {
                field: "series",
                message: format!(
                    "series[{series_idx}].values[{category_idx}] share underflows to 0 relative to category {category_idx} total"
                ),
            },
        })?;
    let effective_value_fmt =
        resolve_stacked_area_value_fmt(spec.stack_mode, spec.value_fmt.as_ref())?;

    let last_cat_idx = spec.categories.len() - 1;
    let mut prepared_end_labels = premeasure_area_end_labels(
        &prepared_series,
        &layers,
        spec.end_labels,
        effective_value_fmt.as_deref(),
        resolved_vp,
        theme,
        fonts,
    )?;

    let extra_domain_values = if spec.y_lim.is_some() {
        Vec::new()
    } else {
        collect_mark_domain_values(&spec.marks)?
    };

    let swatch_opacity = if fill_opacity > 0.0 {
        fill_opacity.max(MIN_VISIBLE_BAND_SWATCH_OPACITY)
    } else {
        0.0
    };
    let preset_legend_entries: Vec<LegendEntry> = prepared_series
        .iter()
        .map(|s| LegendEntry {
            label: s.name.clone(),
            color: scale_rgba_alpha(s.color, swatch_opacity),
            swatch: LegendSwatch::Band {
                stroke: Some(s.color),
            },
        })
        .collect();
    let legend_default = match spec.end_labels {
        EndLabelMode::NameAndValue | EndLabelMode::Name => PresetLegendDefault::SuppressByDefault,
        EndLabelMode::None => PresetLegendDefault::ShowWhenNonEmpty,
    };
    let (legend_entries, legend_loc) = resolve_chart_legend(
        preset_legend_entries,
        &spec.marks,
        spec.legend_loc,
        legend_default,
        theme,
    );

    let secondary_axis = extract_secondary_axis_spec(&spec.marks, theme)?;
    let mut frame_spec = CartesianFrameSpec {
        orientation: ChartOrientation::Vertical,
        categories: spec.categories.clone(),
        domain_values: layers.totals().to_vec(),
        extra_domain_values,
        domain_mode: ValueDomainMode::ZeroAnchored,
        explicit_lim: spec.y_lim,
        band_padding: 0.0,
        axis_label: spec.axis_label.clone(),
        value_fmt: effective_value_fmt.as_deref().cloned(),
        secondary_axis,
        forecast_start: spec.forecast_start,
        forecast_tick_color: None,
        category_tick_step: spec.category_tick_step,
        legend_entries,
        legend_loc,
        legend_ncol: spec.legend_ncol,
        chrome: spec.chrome,
        top_pad: prepared_end_labels.top_pad,
        bottom_pad: Pt::ZERO,
        right_pad: prepared_end_labels.right_pad,
        left_pad: Pt::ZERO,
    };
    apply_growth_arrow_frame_pads(
        &mut frame_spec,
        &spec.marks,
        GrowthArrowPadOptions {
            primary_labels: GrowthArrowPrimaryLabels::ReservedOrAbsent,
            clustered_series_count: None,
        },
        resolved_vp,
        theme,
        fonts,
        &mut prepared_end_labels.missing_glyphs,
    )?;

    let end_label_tnum = match spec.end_labels {
        EndLabelMode::NameAndValue => true,
        EndLabelMode::Name | EndLabelMode::None => false,
    };
    let min_gap = end_label_min_gap_pt(is_compact);
    let mut end_label_stats = None;
    let mut stacked_area_stats = None;

    let mut output = render_cartesian_frame_with_premeasured(
        &frame_spec,
        viewport,
        theme,
        fonts,
        &prepared_end_labels.missing_glyphs,
        ZeroBaselinePolicy::ClampedToDomain,
        |ctx| {
            let (d_min, d_max) = ctx.value_scale.domain();
            let limit_kind = AxisLimitKind::from_explicit(spec.y_lim);
            if limit_kind == AxisLimitKind::Explicit
                && (0.0 < d_min
                    || 0.0 > d_max
                    || layers.totals().iter().any(|&total| total > d_max))
            {
                ctx.clip_state = ChartClipState::Clipped;
            }

            let mut min_peak_height: Option<Pt> = None;
            for s_idx in 0..prepared_series.len() {
                let mut series_peak_f64 = 0.0_f64;
                for c_idx in 0..spec.categories.len() {
                    let vis_lo = layers.lower_boundary(s_idx, c_idx).clamp(d_min, d_max);
                    let vis_hi = layers.upper_boundary(s_idx, c_idx).clamp(d_min, d_max);
                    let y_lo = f64::from(ctx.value_scale.map(vis_lo)?.get());
                    let y_hi = f64::from(ctx.value_scale.map(vis_hi)?.get());
                    series_peak_f64 = series_peak_f64.max((y_lo - y_hi).abs());
                }
                let series_peak =
                    pt_non_neg_from_f64("stacked_area.min_series_peak_height", series_peak_f64)?;
                if series_peak.is_positive() {
                    min_peak_height = Some(match min_peak_height {
                        None => series_peak,
                        Some(cur) => cur.min(series_peak),
                    });
                }
            }
            stacked_area_stats = match min_peak_height {
                Some(min_peak) => Some(ChartStackedAreaStats::new(min_peak)?),
                None => None,
            };

            let mut xs = Vec::with_capacity(spec.categories.len());
            for c_idx in 0..spec.categories.len() {
                xs.push(f64::from(category_center(ctx, c_idx)?.get()));
            }

            let mut series_obstacles = SeriesObstacles::default();

            // 1. Pass 1: emit all band fill polygons (`s = 0..S`, `stroke: None`) first so
            //    adjacent fills never dim half of the lower band's top-edge stroke.
            //    When every series has a visible fill (`fill_color.a > 0`), record the compact
            //    `O(N)` `[0, total]` envelope once at least one fill polygon emits; when any
            //    series has `fill_color.a == 0`, record exact per-band trapezoids for visible
            //    bands only so transparent bands never produce phantom obstacles.
            let all_fills_visible = prepared_series
                .iter()
                .all(|s| scale_rgba_alpha(s.color, fill_opacity).a > 0);
            let mut any_fill_emitted = false;
            for (s_idx, s) in prepared_series.iter().enumerate() {
                let fill_color = scale_rgba_alpha(s.color, fill_opacity);
                if fill_color.a == 0 {
                    continue;
                }
                let area_out = (!all_fills_visible).then_some(&mut series_obstacles.areas);
                let emitted = emit_series_band_fills(
                    ctx,
                    s_idx,
                    layers.series_values(s_idx, &s.values),
                    &layers,
                    &xs,
                    fill_color,
                    area_out,
                )?;
                any_fill_emitted |= emitted;
            }

            if all_fills_visible && any_fill_emitted {
                record_visible_stack_trapezoids(
                    ctx,
                    layers.totals(),
                    &xs,
                    &mut series_obstacles.areas,
                )?;
            }

            // 2. Pass 2: emit all crisp opaque top-edge `Path` strokes (`s = 0..S`, `fill: None`).
            let stroke_width_pt = pt_non_neg_from_f64(
                "area.stroke_width",
                stacked_area_stroke_width_pt(is_compact),
            )?;
            for (s_idx, s) in prepared_series.iter().enumerate() {
                if s.color.a == 0 {
                    continue;
                }
                let stroke = ChartStroke {
                    color: s.color,
                    width: stroke_width_pt,
                    style: StrokeStyle::Solid,
                };
                emit_series_top_stroke(
                    ctx,
                    s_idx,
                    layers.series_values(s_idx, &s.values),
                    &layers,
                    &xs,
                    stroke,
                    &mut series_obstacles.segments,
                )?;
            }

            // 3. Right-edge PAV endpoint labels targeting each band's clamped visible final span
            //    midpoint, tie-broken by descending `series_idx` so upper bands stay above lower
            //    bands on zero-height or clamped ties.
            let mut primary_labels = Vec::new();
            if spec.end_labels != EndLabelMode::None {
                let mut right_edge_items = Vec::with_capacity(prepared_series.len());
                for (s_idx, (s, opt_label)) in prepared_series
                    .iter()
                    .zip(&prepared_end_labels.labels)
                    .enumerate()
                {
                    let Some(label) = opt_label.as_ref() else {
                        continue;
                    };
                    let vis_lo = layers
                        .lower_boundary(s_idx, last_cat_idx)
                        .clamp(d_min, d_max);
                    let vis_hi = layers
                        .upper_boundary(s_idx, last_cat_idx)
                        .clamp(d_min, d_max);
                    let mid_val = normalize_f64_zero(vis_lo + 0.5 * (vis_hi - vis_lo));
                    let target_y = f64::from(ctx.value_scale.map(mid_val)?.get());
                    right_edge_items.push(RightEdgeEndLabelItem {
                        series_idx: s_idx,
                        target: ChartTarget::Series {
                            series_index: s_idx,
                        },
                        tie_key: -(s_idx as isize),
                        text: &label.label.text,
                        #[cfg(any(feature = "raster", test))]
                        numeric: label.label.numeric.as_ref(),
                        color: s.color,
                        emphasis: SeriesEmphasis::Secondary,
                        metrics: label.metrics,
                        top_offset: label.top_offset,
                        bottom_offset: label.bottom_offset,
                        target_y,
                        marker_clearance_pt: 0.0,
                    });
                }
                let last_cat_x_f64 = f64::from(category_center(ctx, last_cat_idx)?.get());
                let mut canvas = PlotCanvas::from_cartesian(ctx);
                end_label_stats = emit_right_edge_end_labels(
                    &mut canvas,
                    &mut right_edge_items,
                    RightEdgeLabelParams {
                        anchor_x_f64: last_cat_x_f64,
                        end_label_gap: prepared_end_labels.end_label_gap,
                        min_gap,
                        max_right_top_offset: prepared_end_labels.max_right_top_offset,
                        max_right_bot_offset: prepared_end_labels.max_right_bot_offset,
                        end_label_tnum,
                        tie_break: RightEdgeTieBreak::SeriesIndexDescending,
                    },
                    &mut primary_labels,
                )?;
            }

            // 4. Shared overlay marks & unified collision diagnostics.
            finalize_overlay_marks_and_collisions(
                ctx,
                &spec.marks,
                limit_kind,
                "chart labels overlap",
                &mut primary_labels,
                &series_obstacles,
                PrimaryOverlayContext::default(),
            )
        },
    )?;
    output.scene.end_labels = end_label_stats;
    output.scene.stacked_area = stacked_area_stats;
    Ok(output)
}

fn emit_series_band_fills(
    ctx: &mut CartesianPlotContext<'_>,
    series_idx: usize,
    values: &[f64],
    layers: &StackedAreaLayers,
    xs: &[f64],
    fill_color: Rgba,
    mut area_obstacles: Option<&mut Vec<AreaTrapezoid>>,
) -> Result<bool, ChartError> {
    let (d_min, d_max) = ctx.value_scale.domain();
    let y_zero = ctx.value_scale.map(0.0_f64.clamp(d_min, d_max))?;
    let mut band_primitives: Vec<ChartPrimitive> = Vec::new();
    let mut top_chain: Vec<Point> = Vec::new();
    let mut bot_chain: Vec<Point> = Vec::new();
    let mut emitted_any = false;

    for c_idx in 0..xs.len().saturating_sub(1) {
        let v0 = values.get(c_idx).copied().unwrap_or(0.0);
        let v1 = values.get(c_idx + 1).copied().unwrap_or(0.0);
        if v0 == 0.0 && v1 == 0.0 {
            emitted_any |= flush_band_polygon(
                &mut band_primitives,
                &mut top_chain,
                &mut bot_chain,
                fill_color,
            );
            continue;
        }
        let (Some(&x0), Some(&x1)) = (xs.get(c_idx), xs.get(c_idx + 1)) else {
            continue;
        };
        let lo0 = layers.lower_boundary(series_idx, c_idx);
        let lo1 = layers.lower_boundary(series_idx, c_idx + 1);
        let hi0 = layers.upper_boundary(series_idx, c_idx);
        let hi1 = layers.upper_boundary(series_idx, c_idx + 1);

        let Some(clipped) = clip_band_interval_to_slab(
            BandInterval {
                x0,
                x1,
                lo0,
                lo1,
                hi0,
                hi1,
            },
            (d_min, d_max),
        ) else {
            emitted_any |= flush_band_polygon(
                &mut band_primitives,
                &mut top_chain,
                &mut bot_chain,
                fill_color,
            );
            continue;
        };

        if let Some(areas) = area_obstacles.as_deref_mut() {
            push_clipped_band_trapezoids(ctx, &clipped, areas)?;
        }

        if clipped.t_start > 0.0 {
            emitted_any |= flush_band_polygon(
                &mut band_primitives,
                &mut top_chain,
                &mut bot_chain,
                fill_color,
            );
        }

        for &(px, pv) in clipped.top_pts.as_slice() {
            let pt = Point {
                x: pt_from_f64("area.x", px)?,
                y: ctx.value_scale.map(pv)?,
            };
            push_dedup(&mut top_chain, pt);
        }
        for &(px, pv) in clipped.bot_pts.as_slice() {
            let pt = Point {
                x: pt_from_f64("area.x", px)?,
                y: ctx.value_scale.map(pv)?,
            };
            push_dedup(&mut bot_chain, pt);
        }

        if clipped.t_end < 1.0 {
            emitted_any |= flush_band_polygon(
                &mut band_primitives,
                &mut top_chain,
                &mut bot_chain,
                fill_color,
            );
        }
    }

    emitted_any |= flush_band_polygon(
        &mut band_primitives,
        &mut top_chain,
        &mut bot_chain,
        fill_color,
    );
    ChartPrimitive::push_tagged(
        &mut ctx.clipped_primitives,
        ChartTag::target(
            ChartTarget::Series {
                series_index: series_idx,
            },
            ChartPart::Shape,
            Some(ChartGeometryAnchor::BaselineY(y_zero)),
        ),
        band_primitives,
    );
    Ok(emitted_any)
}

fn emit_series_top_stroke(
    ctx: &mut CartesianPlotContext<'_>,
    series_idx: usize,
    values: &[f64],
    layers: &StackedAreaLayers,
    xs: &[f64],
    stroke: ChartStroke,
    obstacle_segments: &mut Vec<Segment2D>,
) -> Result<(), ChartError> {
    let (d_min, d_max) = ctx.value_scale.domain();
    let y_zero = ctx.value_scale.map(0.0_f64.clamp(d_min, d_max))?;
    let mut stroke_primitives: Vec<ChartPrimitive> = Vec::new();
    let mut chain: Vec<Point> = Vec::new();

    for c_idx in 0..xs.len().saturating_sub(1) {
        let v0 = values.get(c_idx).copied().unwrap_or(0.0);
        let v1 = values.get(c_idx + 1).copied().unwrap_or(0.0);
        if v0 == 0.0 && v1 == 0.0 {
            flush_polyline_chain(&mut stroke_primitives, &mut chain, stroke);
            continue;
        }
        let (Some(&x0), Some(&x1)) = (xs.get(c_idx), xs.get(c_idx + 1)) else {
            continue;
        };
        let hi0 = layers.upper_boundary(series_idx, c_idx);
        let hi1 = layers.upper_boundary(series_idx, c_idx + 1);

        if let Some(((cx0, cv0), (cx1, cv1))) =
            clip_segment_to_value_slab(x0, hi0, x1, hi1, d_min, d_max)
        {
            let p0 = Point {
                x: pt_from_f64("area.stroke_x", cx0)?,
                y: ctx.value_scale.map(cv0)?,
            };
            let p1 = Point {
                x: pt_from_f64("area.stroke_x", cx1)?,
                y: ctx.value_scale.map(cv1)?,
            };
            if p1 != p0 {
                obstacle_segments.push(Segment2D {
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

    flush_polyline_chain(&mut stroke_primitives, &mut chain, stroke);
    ChartPrimitive::push_tagged(
        &mut ctx.clipped_primitives,
        ChartTag::target(
            ChartTarget::Series {
                series_index: series_idx,
            },
            ChartPart::Stroke,
            Some(ChartGeometryAnchor::BaselineY(y_zero)),
        ),
        stroke_primitives,
    );
    Ok(())
}

fn eval_band_edge_span(
    pts: &[(f64, f64)],
    xa: f64,
    xb: f64,
    slab: (f64, f64),
) -> Option<(f64, f64)> {
    let (d_min, d_max) = slab;
    for pair in pts.windows(2) {
        let [(x0, v0), (x1, v1)] = *pair else {
            continue;
        };
        let dx = x1 - x0;
        if dx <= 0.0 || xa < x0 || xb > x1 {
            continue;
        }
        let interp = |x: f64| {
            if x <= x0 {
                v0
            } else if x >= x1 {
                v1
            } else {
                let u = ((x - x0) / dx).clamp(0.0, 1.0);
                normalize_f64_zero(((1.0 - u) * v0 + u * v1).clamp(d_min, d_max))
            }
        };
        return Some((interp(xa), interp(xb)));
    }
    None
}

fn push_clipped_band_trapezoids(
    ctx: &CartesianPlotContext<'_>,
    clipped: &ClippedBandInterval,
    out: &mut Vec<AreaTrapezoid>,
) -> Result<(), ChartError> {
    let slab = ctx.value_scale.domain();
    let top_slice = clipped.top_pts.as_slice();
    let bot_slice = clipped.bot_pts.as_slice();
    let mut knots = [0.0_f64; 6];
    let mut len = 0_usize;
    for &(px, _) in top_slice.iter().chain(bot_slice.iter()) {
        if len < knots.len() {
            knots[len] = px;
            len += 1;
        }
    }
    let active = &mut knots[..len];
    active.sort_by(f64::total_cmp);

    for pair in active.windows(2) {
        let [xa, xb] = *pair else {
            continue;
        };
        if xb <= xa {
            continue;
        }
        let (Some((tv0, tv1)), Some((bv0, bv1))) = (
            eval_band_edge_span(top_slice, xa, xb, slab),
            eval_band_edge_span(bot_slice, xa, xb, slab),
        ) else {
            continue;
        };
        let top_y0 = f64::from(ctx.value_scale.map(tv0)?.get());
        let top_y1 = f64::from(ctx.value_scale.map(tv1)?.get());
        let bot_y0 = f64::from(ctx.value_scale.map(bv0)?.get());
        let bot_y1 = f64::from(ctx.value_scale.map(bv1)?.get());
        if top_y0 < bot_y0 || top_y1 < bot_y1 {
            out.push(AreaTrapezoid {
                x0: xa,
                x1: xb,
                top_y0,
                top_y1,
                bot_y0,
                bot_y1,
            });
        }
    }
    Ok(())
}

fn record_visible_stack_trapezoids(
    ctx: &CartesianPlotContext<'_>,
    totals: &[f64],
    xs: &[f64],
    out: &mut Vec<AreaTrapezoid>,
) -> Result<(), ChartError> {
    let slab = ctx.value_scale.domain();

    for c_idx in 0..xs.len().saturating_sub(1) {
        let t0 = totals.get(c_idx).copied().unwrap_or(0.0);
        let t1 = totals.get(c_idx + 1).copied().unwrap_or(0.0);
        if t0 == 0.0 && t1 == 0.0 {
            continue;
        }
        let (Some(&x0), Some(&x1)) = (xs.get(c_idx), xs.get(c_idx + 1)) else {
            continue;
        };
        let Some(clipped) = clip_band_interval_to_slab(
            BandInterval {
                x0,
                x1,
                lo0: 0.0,
                lo1: 0.0,
                hi0: t0,
                hi1: t1,
            },
            slab,
        ) else {
            continue;
        };
        push_clipped_band_trapezoids(ctx, &clipped, out)?;
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct SmallBandPoints {
    pts: [(f64, f64); 3],
    len: usize,
}

impl SmallBandPoints {
    fn from_two(a: (f64, f64), b: (f64, f64)) -> Self {
        Self {
            pts: [a, b, (0.0, 0.0)],
            len: 2,
        }
    }

    fn from_three(a: (f64, f64), b: (f64, f64), c: (f64, f64)) -> Self {
        Self {
            pts: [a, b, c],
            len: 3,
        }
    }

    fn as_slice(&self) -> &[(f64, f64)] {
        &self.pts[..self.len]
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct ClippedBandInterval {
    t_start: f64,
    t_end: f64,
    top_pts: SmallBandPoints,
    bot_pts: SmallBandPoints,
}

/// Overflow-safe parametric crossing `t` solving `v0 + t * (v1 - v0) == target`.
fn crossing_t(v0: f64, v1: f64, target: f64) -> Option<f64> {
    let half_dv = 0.5 * v1 - 0.5 * v0;
    if half_dv == 0.0 {
        return None;
    }
    let t = (0.5 * target - 0.5 * v0) / half_dv;
    t.is_finite().then_some(t)
}

/// Returns `Some((t0, t1))` in `[0, 1]` where `v(t) >= bound`, or `None` if everywhere `< bound`.
fn interval_where_ge(v0: f64, v1: f64, bound: f64) -> Option<(f64, f64)> {
    match (v0 >= bound, v1 >= bound) {
        (true, true) => Some((0.0, 1.0)),
        (false, false) => None,
        (false, true) => Some((crossing_t(v0, v1, bound)?.clamp(0.0, 1.0), 1.0)),
        (true, false) => Some((0.0, crossing_t(v0, v1, bound)?.clamp(0.0, 1.0))),
    }
}

/// Returns `Some((t0, t1))` in `[0, 1]` where `v(t) <= bound`, or `None` if everywhere `> bound`.
fn interval_where_le(v0: f64, v1: f64, bound: f64) -> Option<(f64, f64)> {
    match (v0 <= bound, v1 <= bound) {
        (true, true) => Some((0.0, 1.0)),
        (false, false) => None,
        (true, false) => Some((0.0, crossing_t(v0, v1, bound)?.clamp(0.0, 1.0))),
        (false, true) => Some((crossing_t(v0, v1, bound)?.clamp(0.0, 1.0), 1.0)),
    }
}

#[derive(Debug, Clone, Copy)]
struct BandInterval {
    x0: f64,
    x1: f64,
    lo0: f64,
    lo1: f64,
    hi0: f64,
    hi1: f64,
}

/// Pre-clips one active stacked band interval (`lo0 <= hi0`, `lo1 <= hi1`) in overflow-safe `f64`
/// against the vertical value slab `[d_min, d_max]`.
///
/// Every returned vertex satisfies `x in [x0, x1]` and `v in [d_min, d_max]`, preserving exact
/// boundary crossings without `LinearScale::map` overflow even on extreme `1e100..1e308` values.
fn clip_band_interval_to_slab(
    interval: BandInterval,
    slab: (f64, f64),
) -> Option<ClippedBandInterval> {
    let BandInterval {
        x0,
        x1,
        lo0,
        lo1,
        hi0,
        hi1,
    } = interval;
    let (d_min, d_max) = slab;
    if (hi0 <= d_min && hi1 <= d_min) || (lo0 >= d_max && lo1 >= d_max) {
        return None;
    }

    let (hi_a, hi_b) = interval_where_ge(hi0, hi1, d_min)?;
    let (lo_a, lo_b) = interval_where_le(lo0, lo1, d_max)?;
    let t_start = hi_a.max(lo_a);
    let t_end = hi_b.min(lo_b);
    if t_start >= t_end {
        return None;
    }

    let x_at = |t: f64| normalize_f64_zero(x0 + t * (x1 - x0));
    let xs_pt = x_at(t_start);
    let xe_pt = x_at(t_end);

    let (lo_at_start, hi_at_start) = if t_start > 0.0 {
        let edge = if hi_a >= lo_a { d_min } else { d_max };
        let norm = normalize_f64_zero(edge);
        (norm, norm)
    } else {
        (
            normalize_f64_zero(lo0.clamp(d_min, d_max)),
            normalize_f64_zero(hi0.clamp(d_min, d_max)),
        )
    };
    let (lo_at_end, hi_at_end) = if t_end < 1.0 {
        let edge = if hi_b <= lo_b { d_min } else { d_max };
        let norm = normalize_f64_zero(edge);
        (norm, norm)
    } else {
        (
            normalize_f64_zero(lo1.clamp(d_min, d_max)),
            normalize_f64_zero(hi1.clamp(d_min, d_max)),
        )
    };

    let d_max_norm = normalize_f64_zero(d_max);
    let top_pts = if hi0 < d_max && hi1 > d_max {
        let t_c = crossing_t(hi0, hi1, d_max).unwrap_or(0.0).clamp(0.0, 1.0);
        if t_c <= t_start {
            if t_start == 0.0 && t_c == 0.0 {
                SmallBandPoints::from_three(
                    (xs_pt, hi_at_start),
                    (xs_pt, d_max_norm),
                    (xe_pt, d_max_norm),
                )
            } else {
                SmallBandPoints::from_two((xs_pt, d_max_norm), (xe_pt, d_max_norm))
            }
        } else if t_c >= t_end {
            SmallBandPoints::from_two((xs_pt, hi_at_start), (xe_pt, hi_at_end))
        } else {
            SmallBandPoints::from_three(
                (xs_pt, hi_at_start),
                (x_at(t_c), d_max_norm),
                (xe_pt, d_max_norm),
            )
        }
    } else if hi0 > d_max && hi1 < d_max {
        let t_c = crossing_t(hi0, hi1, d_max).unwrap_or(1.0).clamp(0.0, 1.0);
        if t_c >= t_end {
            if t_end == 1.0 && t_c == 1.0 {
                SmallBandPoints::from_three(
                    (xs_pt, d_max_norm),
                    (xe_pt, d_max_norm),
                    (xe_pt, hi_at_end),
                )
            } else {
                SmallBandPoints::from_two((xs_pt, d_max_norm), (xe_pt, d_max_norm))
            }
        } else if t_c <= t_start {
            SmallBandPoints::from_two((xs_pt, hi_at_start), (xe_pt, hi_at_end))
        } else {
            SmallBandPoints::from_three(
                (xs_pt, d_max_norm),
                (x_at(t_c), d_max_norm),
                (xe_pt, hi_at_end),
            )
        }
    } else {
        SmallBandPoints::from_two((xs_pt, hi_at_start), (xe_pt, hi_at_end))
    };

    let d_min_norm = normalize_f64_zero(d_min);
    let bot_pts = if lo0 < d_min && lo1 > d_min {
        let t_c = crossing_t(lo0, lo1, d_min).unwrap_or(1.0).clamp(0.0, 1.0);
        if t_c >= t_end {
            if t_end == 1.0 && t_c == 1.0 {
                SmallBandPoints::from_three(
                    (xs_pt, d_min_norm),
                    (xe_pt, d_min_norm),
                    (xe_pt, lo_at_end),
                )
            } else {
                SmallBandPoints::from_two((xs_pt, d_min_norm), (xe_pt, d_min_norm))
            }
        } else if t_c <= t_start {
            SmallBandPoints::from_two((xs_pt, lo_at_start), (xe_pt, lo_at_end))
        } else {
            SmallBandPoints::from_three(
                (xs_pt, d_min_norm),
                (x_at(t_c), d_min_norm),
                (xe_pt, lo_at_end),
            )
        }
    } else if lo0 > d_min && lo1 < d_min {
        let t_c = crossing_t(lo0, lo1, d_min).unwrap_or(0.0).clamp(0.0, 1.0);
        if t_c <= t_start {
            if t_start == 0.0 && t_c == 0.0 {
                SmallBandPoints::from_three(
                    (xs_pt, lo_at_start),
                    (xs_pt, d_min_norm),
                    (xe_pt, d_min_norm),
                )
            } else {
                SmallBandPoints::from_two((xs_pt, d_min_norm), (xe_pt, d_min_norm))
            }
        } else if t_c >= t_end {
            SmallBandPoints::from_two((xs_pt, lo_at_start), (xe_pt, lo_at_end))
        } else {
            SmallBandPoints::from_three(
                (xs_pt, lo_at_start),
                (x_at(t_c), d_min_norm),
                (xe_pt, d_min_norm),
            )
        }
    } else {
        SmallBandPoints::from_two((xs_pt, lo_at_start), (xe_pt, lo_at_end))
    };

    Some(ClippedBandInterval {
        t_start,
        t_end,
        top_pts,
        bot_pts,
    })
}

fn push_dedup(chain: &mut Vec<Point>, pt: Point) {
    if chain.last().copied() != Some(pt) {
        chain.push(pt);
    }
}

fn polygon_has_positive_area(points: &[Point]) -> bool {
    let (Some(&first), Some(&last)) = (points.first(), points.last()) else {
        return false;
    };
    if points.len() < 3 {
        return false;
    }
    let mut twice_area = f64::from(last.x.get()) * f64::from(first.y.get())
        - f64::from(first.x.get()) * f64::from(last.y.get());
    for pair in points.windows(2) {
        if let [a, b] = *pair {
            twice_area += f64::from(a.x.get()) * f64::from(b.y.get())
                - f64::from(b.x.get()) * f64::from(a.y.get());
        }
    }
    twice_area.abs() > 0.0
}

fn flush_band_polygon(
    primitives: &mut Vec<ChartPrimitive>,
    top_chain: &mut Vec<Point>,
    bot_chain: &mut Vec<Point>,
    fill_color: Rgba,
) -> bool {
    let mut emitted = false;
    if top_chain.len() >= 2 || bot_chain.len() >= 2 {
        let mut points = Vec::with_capacity(top_chain.len() + bot_chain.len());
        for &pt in top_chain.iter() {
            push_dedup(&mut points, pt);
        }
        for &pt in bot_chain.iter().rev() {
            push_dedup(&mut points, pt);
        }
        if points.len() >= 2 && points.last() == points.first() {
            points.pop();
        }
        if points.len() >= 3 && polygon_has_positive_area(&points) {
            primitives.push(ChartPrimitive::Polygon {
                points,
                fill: Some(fill_color),
                stroke: None,
            });
            emitted = true;
        }
    }
    top_chain.clear();
    bot_chain.clear();
    emitted
}

#[cfg(test)]
mod tests {
    use super::{BandInterval, clip_band_interval_to_slab};

    #[test]
    fn clip_band_interval_handles_mid_band_reentry_truncation_and_extreme_values() {
        let clip = |x0, x1, lo0, lo1, hi0, hi1, d_min, d_max| {
            clip_band_interval_to_slab(
                BandInterval {
                    x0,
                    x1,
                    lo0,
                    lo1,
                    hi0,
                    hi1,
                },
                (d_min, d_max),
            )
        };

        // 1. Completely outside (above or below, including grazing edge) -> None.
        assert!(clip(0.0, 10.0, 50.0, 60.0, 80.0, 90.0, 0.0, 50.0).is_none());
        assert!(clip(0.0, 10.0, 0.0, 0.0, 10.0, 20.0, 20.0, 50.0).is_none());

        // 2. Mid-band horizontal clipping (`lo=20..20, hi=80..80`, slab `[0, 50]`).
        let mid = clip(10.0, 30.0, 20.0, 20.0, 80.0, 80.0, 0.0, 50.0).unwrap();
        assert_eq!(mid.t_start, 0.0);
        assert_eq!(mid.t_end, 1.0);
        assert_eq!(mid.top_pts.as_slice(), &[(10.0, 50.0), (30.0, 50.0)]);
        assert_eq!(mid.bot_pts.as_slice(), &[(10.0, 20.0), (30.0, 20.0)]);

        // 3. Rising out of slab `[0, 50]`: `lo: 0->60`, `hi: 30->100`.
        // `lo <= 50` => t_end = 5/6; `hi = 50` => t_c = 2/7.
        let rising = clip(0.0, 42.0, 0.0, 60.0, 30.0, 100.0, 0.0, 50.0).unwrap();
        assert_eq!(rising.t_start, 0.0);
        assert!((rising.t_end - 5.0 / 6.0).abs() < 1e-12);
        assert_eq!(rising.top_pts.as_slice().len(), 3);
        assert!((rising.top_pts.as_slice()[0].0 - 0.0).abs() < 1e-12);
        assert!((rising.top_pts.as_slice()[0].1 - 30.0).abs() < 1e-12);
        assert!((rising.top_pts.as_slice()[1].0 - 12.0).abs() < 1e-12);
        assert!((rising.top_pts.as_slice()[1].1 - 50.0).abs() < 1e-12);
        assert!((rising.top_pts.as_slice()[2].0 - 35.0).abs() < 1e-12);
        assert!((rising.top_pts.as_slice()[2].1 - 50.0).abs() < 1e-12);
        assert_eq!(rising.bot_pts.as_slice(), &[(0.0, 0.0), (35.0, 50.0)]);

        // 4. Truncated baseline `[20, 100]` with `lo: 0->40, hi: 10->60`.
        // `hi >= 20` => t_start = 0.2; `lo = 20` => t_c = 0.5.
        let trunc = clip(0.0, 100.0, 0.0, 40.0, 10.0, 60.0, 20.0, 100.0).unwrap();
        assert!((trunc.t_start - 0.2).abs() < 1e-12);
        assert_eq!(trunc.t_end, 1.0);
        assert_eq!(trunc.top_pts.as_slice(), &[(20.0, 20.0), (100.0, 60.0)]);
        assert_eq!(
            trunc.bot_pts.as_slice(),
            &[(20.0, 20.0), (50.0, 20.0), (100.0, 40.0)]
        );

        // 5. Extreme `1e100` falling back into `[0, 100]` preserves exact top horizontal edge
        //    `(x0, 100) -> (x1, 100) -> (x1, 50)` even when `t_c` rounds to `1.0`.
        let extreme_fall = clip(10.0, 50.0, 0.0, 0.0, 1e100, 50.0, 0.0, 100.0).unwrap();
        assert_eq!(
            extreme_fall.top_pts.as_slice(),
            &[(10.0, 100.0), (50.0, 100.0), (50.0, 50.0)]
        );
        assert_eq!(extreme_fall.bot_pts.as_slice(), &[(10.0, 0.0), (50.0, 0.0)]);

        // 6. Extreme `1e100` rising out of `[0, 100]`: every coordinate finite and in bounds.
        let extreme_rise = clip(10.0, 50.0, 0.0, 0.0, 50.0, 1e100, 0.0, 100.0).unwrap();
        for &(x, v) in extreme_rise
            .top_pts
            .as_slice()
            .iter()
            .chain(extreme_rise.bot_pts.as_slice())
        {
            assert!(x.is_finite() && (10.0..=50.0).contains(&x));
            assert!(v.is_finite() && (0.0..=100.0).contains(&v));
        }
    }
}
