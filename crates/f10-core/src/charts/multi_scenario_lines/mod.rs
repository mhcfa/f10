//! Pure-Rust `multiScenarioLines` Cartesian line-series preset with sparse gaps,
//! exact `f64` vertical slab clipping, typed markers + halo, `FontMeasurer`-measured
//! endpoint padding, exact box-constrained 1D PAV relaxation, and shared overlay marks.

mod labels;
pub(crate) mod series;

use std::num::NonZeroUsize;

use crate::charts::cartesian::{
    CartesianChrome, CartesianFrameSpec, CartesianPlotContext, ChartLegendLoc, ChartOrientation,
    LegendEntry, LegendLineStroke, LegendSwatch, ValueDomainMode, ZeroBaselinePolicy,
    render_cartesian_frame_with_premeasured, validate_forecast_start,
};
use crate::charts::marks::{
    AxisLimitKind, ChartMark, GrowthArrowPadOptions, GrowthArrowPrimaryLabels, PlotCanvas,
    PresetLegendDefault, PrimaryOverlayContext, apply_growth_arrow_frame_pads,
    collect_mark_domain_values, extract_secondary_axis_spec, finalize_overlay_marks_and_collisions,
    has_secondary_line_overlay, resolve_chart_legend, validate_marks,
};
use crate::charts::scales::{validate_categories, validate_series_name};
use crate::charts::scene::{
    ChartError, ChartMarkerShape, ChartNumericText, ChartOutput, ChartViewport,
    ResolvedChartLabelText, TextBoxMetrics, cap_center_offsets, pt_non_neg_from_f64,
};
use crate::charts::theme::{ChartTheme, ResolvedChartViewport};
use crate::format::{NumericSignMode, ValueFormatSpec};
use crate::geometry::{Pt, normalize_f64_zero};
use crate::spec::{
    EndLabelMode, LineGapMode, LineInterpolation, MarkerPlacement, Rgba, SeriesEmphasis,
    SeriesMarker, StrokeStyle,
};
use crate::text::{FontMeasurer, MissingGlyph, TextMeasureStyle};

use self::labels::partition_end_labels;
pub(crate) use self::labels::{
    EarlyEndLabelGroup, EarlyEndLabelItem, EarlyEndLabelParams, PAV_QUANT_MARGIN_PT, PavLabelInput,
    RightEdgeEndLabelItem, RightEdgeLabelParams, RightEdgeTieBreak, emit_early_ending_labels,
    emit_right_edge_end_labels, solve_pav_1d,
};
#[cfg(test)]
pub(crate) use self::series::clip_segment_to_value_slab;
use self::series::{
    emit_polylines_and_markers, emphasis_color, emphasis_label_weight,
    validate_series_marker_placement,
};

pub(crate) const END_LABEL_WEIGHT: u16 = 500;
const END_LABEL_GAP_REGULAR_PT: f64 = 8.0;
const END_LABEL_GAP_COMPACT_PT: f64 = 6.0;
const END_LABEL_MIN_GAP_REGULAR_PT: f64 = 2.0;
const END_LABEL_MIN_GAP_COMPACT_PT: f64 = 1.5;

pub(crate) const fn end_label_gap_pt(is_compact: bool) -> f64 {
    if is_compact {
        END_LABEL_GAP_COMPACT_PT
    } else {
        END_LABEL_GAP_REGULAR_PT
    }
}

pub(crate) const fn end_label_min_gap_pt(is_compact: bool) -> f64 {
    if is_compact {
        END_LABEL_MIN_GAP_COMPACT_PT
    } else {
        END_LABEL_MIN_GAP_REGULAR_PT
    }
}

/// Bound, theme-token-free sparse line series inside `MultiScenarioLinesInput`.
#[derive(Debug, Clone, PartialEq)]
pub struct LineSeriesInput {
    pub name: String,
    pub values: Vec<Option<f64>>,
    pub color: Option<Rgba>,
    pub line_style: Option<StrokeStyle>,
    pub marker: SeriesMarker,
    pub emphasis: SeriesEmphasis,
    pub marker_placement: Option<MarkerPlacement>,
}

/// Bound, theme-token-free input for the `multiScenarioLines` chart preset.
#[derive(Debug, Clone, PartialEq)]
pub struct MultiScenarioLinesInput {
    pub categories: Vec<String>,
    pub series: Vec<LineSeriesInput>,
    pub forecast_start: Option<usize>,
    pub axis_label: Option<String>,
    pub value_fmt: Option<ValueFormatSpec>,
    pub y_lim: Option<(f64, f64)>,
    pub domain_mode: Option<ValueDomainMode>,
    pub gap_mode: LineGapMode,
    pub interpolation: LineInterpolation,
    pub end_labels: EndLabelMode,
    pub category_tick_step: Option<NonZeroUsize>,
    pub legend_loc: Option<ChartLegendLoc>,
    pub legend_ncol: Option<NonZeroUsize>,
    pub chrome: CartesianChrome,
    pub marks: Vec<ChartMark>,
}

pub(super) struct PreparedSeries {
    pub(super) series_idx: usize,
    pub(super) name: String,
    pub(super) values: Vec<Option<f64>>,
    pub(super) color: Rgba,
    pub(super) line_style: StrokeStyle,
    pub(super) marker: Option<ChartMarkerShape>,
    pub(super) emphasis: SeriesEmphasis,
    pub(super) marker_placement: MarkerPlacement,
    pub(super) first_idx: usize,
    pub(super) last_idx: usize,
    pub(super) last_val: f64,
    pub(super) end_label: Option<PreparedEndLabel>,
}

pub(super) struct PreparedEndLabel {
    pub(super) label: ResolvedChartLabelText,
    pub(super) metrics: TextBoxMetrics,
    pub(super) top_offset: f64,
    pub(super) bottom_offset: f64,
}

struct PreparedLineChart {
    series: Vec<PreparedSeries>,
    domain_values: Vec<f64>,
    premeasured_missing_glyphs: Vec<MissingGlyph>,
    end_label_gap: f64,
    right_pad: Pt,
    top_pad: Pt,
    max_right_top_offset: f64,
    max_right_bot_offset: f64,
}

/// Renders a `multiScenarioLines` chart at the exact resolved `viewport`.
pub fn render_multi_scenario_lines(
    spec: &MultiScenarioLinesInput,
    viewport: ChartViewport,
    theme: &ChartTheme,
    fonts: &dyn FontMeasurer,
) -> Result<ChartOutput, ChartError> {
    validate_categories(&spec.categories)?;
    if spec.series.is_empty() {
        return Err(ChartError::InvalidInput {
            field: "series",
            message: "series must contain at least one series".to_owned(),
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

    let resolved_vp = theme.resolve_viewport(viewport)?;
    let is_compact = resolved_vp.is_compact;
    let end_label_tnum = match spec.end_labels {
        EndLabelMode::NameAndValue => true,
        EndLabelMode::Name | EndLabelMode::None => false,
    };
    let last_cat_idx = spec.categories.len() - 1;
    let mut prepared = prepare_line_series(spec, resolved_vp, theme, fonts)?;

    let extra_domain_values = if spec.y_lim.is_some() {
        Vec::new()
    } else {
        collect_mark_domain_values(&spec.marks)?
    };

    let legend_default = match spec.end_labels {
        EndLabelMode::NameAndValue | EndLabelMode::Name => PresetLegendDefault::SuppressByDefault,
        EndLabelMode::None => PresetLegendDefault::ShowWhenNonEmpty,
    };
    let preset_legend_entries: Vec<LegendEntry> = prepared
        .series
        .iter()
        .map(|s| LegendEntry {
            label: s.name.clone(),
            color: s.color,
            swatch: LegendSwatch::Line {
                style: s.line_style,
                marker: s.marker,
                stroke: LegendLineStroke::Emphasis(s.emphasis),
            },
        })
        .collect();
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
        domain_values: prepared.domain_values,
        extra_domain_values,
        domain_mode: spec.domain_mode.unwrap_or(ValueDomainMode::AutoFit),
        explicit_lim: spec.y_lim,
        band_padding: 0.0,
        axis_label: spec.axis_label.clone(),
        value_fmt: spec.value_fmt.clone(),
        secondary_axis,
        forecast_start: spec.forecast_start,
        forecast_tick_color: None,
        category_tick_step: spec.category_tick_step,
        legend_entries,
        legend_loc,
        legend_ncol: spec.legend_ncol,
        chrome: spec.chrome,
        top_pad: prepared.top_pad,
        bottom_pad: Pt::ZERO,
        right_pad: prepared.right_pad,
        left_pad: Pt::ZERO,
    };
    let has_early_end_labels = spec.end_labels != EndLabelMode::None
        && prepared.series.iter().any(|s| s.last_idx < last_cat_idx);
    let primary_labels = if has_early_end_labels {
        GrowthArrowPrimaryLabels::Unreserved
    } else {
        GrowthArrowPrimaryLabels::ReservedOrAbsent
    };
    apply_growth_arrow_frame_pads(
        &mut frame_spec,
        &spec.marks,
        GrowthArrowPadOptions {
            primary_labels,
            clustered_series_count: None,
        },
        resolved_vp,
        theme,
        fonts,
        &mut prepared.premeasured_missing_glyphs,
    )?;

    let min_gap = end_label_min_gap_pt(is_compact);
    let mut end_label_stats = None;

    let mut output = render_cartesian_frame_with_premeasured(
        &frame_spec,
        viewport,
        theme,
        fonts,
        &prepared.premeasured_missing_glyphs,
        ZeroBaselinePolicy::InDomainOnly,
        |ctx| {
            // 1-2. Sparse polylines with exact f64 vertical slab clipping + typed markers.
            let limit_kind = AxisLimitKind::from_explicit(spec.y_lim);
            let series_obstacles = emit_polylines_and_markers(
                ctx,
                &prepared.series,
                spec.gap_mode,
                spec.interpolation,
                limit_kind,
            )?;

            // 3. Endpoint labels (right-edge 1D PAV + connectors, and early-ending labels).
            let mut partitioned = partition_end_labels(ctx, &prepared.series, last_cat_idx)?;
            let last_cat_x_f64 = f64::from(category_center(ctx, last_cat_idx)?.get());
            let mut primary_labels = Vec::new();
            {
                let mut canvas = PlotCanvas::from_cartesian(ctx);
                end_label_stats = emit_right_edge_end_labels(
                    &mut canvas,
                    &mut partitioned.right_edge,
                    RightEdgeLabelParams {
                        anchor_x_f64: last_cat_x_f64,
                        end_label_gap: prepared.end_label_gap,
                        min_gap,
                        max_right_top_offset: prepared.max_right_top_offset,
                        max_right_bot_offset: prepared.max_right_bot_offset,
                        end_label_tnum,
                        tie_break: RightEdgeTieBreak::SeriesIndexAscending,
                    },
                    &mut primary_labels,
                )?;
                emit_early_ending_labels(
                    &mut canvas,
                    partitioned.early_groups,
                    &series_obstacles,
                    EarlyEndLabelParams {
                        min_gap,
                        end_label_tnum,
                    },
                    &mut primary_labels,
                )?;
            }

            // 4. Shared overlay marks (`band`, `lineOverlay`, `referenceLine`, `pointMarker`,
            //    `growthArrow`, `callout`) & unified collision diagnostics.
            finalize_overlay_marks_and_collisions(
                ctx,
                &spec.marks,
                limit_kind,
                "chart labels overlap",
                &mut primary_labels,
                &series_obstacles,
                PrimaryOverlayContext {
                    series_marker_rects: &series_obstacles.rects,
                    ..PrimaryOverlayContext::default()
                },
            )
        },
    )?;
    output.scene.end_labels = end_label_stats;
    Ok(output)
}

fn prepare_line_series(
    spec: &MultiScenarioLinesInput,
    resolved_vp: ResolvedChartViewport,
    theme: &ChartTheme,
    fonts: &dyn FontMeasurer,
) -> Result<PreparedLineChart, ChartError> {
    let end_label_tnum = match spec.end_labels {
        EndLabelMode::NameAndValue => true,
        EndLabelMode::Name | EndLabelMode::None => false,
    };
    let family_refs: Vec<&str> = theme.font_families.iter().map(String::as_str).collect();

    let last_cat_idx = spec.categories.len() - 1;
    let mut prepared_series = Vec::with_capacity(spec.series.len());
    let mut domain_values = Vec::new();
    let mut premeasured_missing_glyphs: Vec<MissingGlyph> = Vec::new();
    let mut max_right_label_w = 0.0_f64;
    let mut max_right_top_offset = 0.0_f64;
    let mut max_right_bot_offset = 0.0_f64;
    let mut has_right_edge_labels = false;

    for (s_idx, s) in spec.series.iter().enumerate() {
        validate_series_name(&s.name, s_idx)?;
        validate_series_marker_placement(
            "series",
            &format!("series[{s_idx}]"),
            s.marker,
            s.marker_placement,
        )?;
        if s.values.len() != spec.categories.len() {
            return Err(ChartError::InvalidInput {
                field: "series",
                message: format!(
                    "series[{s_idx}].values length ({}) must match categories length ({})",
                    s.values.len(),
                    spec.categories.len()
                ),
            });
        }

        let mut normalized = Vec::with_capacity(s.values.len());
        let mut first_idx: Option<usize> = None;
        let mut terminal: Option<(usize, f64)> = None;
        for (v_idx, opt_val) in s.values.iter().enumerate() {
            match opt_val {
                Some(raw) => {
                    if !raw.is_finite() {
                        return Err(ChartError::InvalidInput {
                            field: "series",
                            message: format!(
                                "series[{s_idx}].values[{v_idx}] must be finite (got {raw})"
                            ),
                        });
                    }
                    let val = normalize_f64_zero(*raw);
                    normalized.push(Some(val));
                    domain_values.push(val);
                    if first_idx.is_none() {
                        first_idx = Some(v_idx);
                    }
                    terminal = Some((v_idx, val));
                }
                None => normalized.push(None),
            }
        }

        let (Some(first_idx), Some((last_idx, last_val))) = (first_idx, terminal) else {
            return Err(ChartError::InvalidInput {
                field: "series",
                message: format!("series[{s_idx}].values must contain at least one non-null value"),
            });
        };

        let palette_color = theme
            .series
            .get(s_idx % theme.series.len())
            .copied()
            .unwrap_or(theme.label_color);
        let color = emphasis_color(s.color.unwrap_or(palette_color), s.emphasis);
        let line_style = s.line_style.unwrap_or(StrokeStyle::Solid);
        let marker = s.marker.resolve(s_idx);
        let marker_placement = s.marker_placement.unwrap_or(MarkerPlacement::All);

        let end_label_resolved = match spec.end_labels {
            EndLabelMode::None => None,
            EndLabelMode::Name => Some(ResolvedChartLabelText::plain(s.name.clone())),
            EndLabelMode::NameAndValue => Some(ResolvedChartLabelText::from_numeric(
                ChartNumericText::single(
                    format!("{} ", s.name),
                    last_val,
                    spec.value_fmt.clone(),
                    NumericSignMode::Standard,
                    String::new(),
                )?,
            )?),
        };
        let end_label_style = TextMeasureStyle {
            families: &family_refs,
            size: resolved_vp.typography.value_size,
            weight: emphasis_label_weight(s.emphasis),
            italic: false,
            letter_spacing: Pt::ZERO,
            tnum: end_label_tnum,
        };
        let end_label = end_label_resolved.map(|label| {
            let measured = fonts.measure_text(&label.text, &end_label_style);
            premeasured_missing_glyphs.extend(measured.missing_glyphs.iter().copied());
            let metrics = TextBoxMetrics::from_measured(&measured);
            let (top_offset, bottom_offset) = cap_center_offsets(metrics);
            if last_idx == last_cat_idx {
                has_right_edge_labels = true;
                max_right_label_w = max_right_label_w.max(f64::from(metrics.width.get()));
                max_right_top_offset = max_right_top_offset.max(top_offset);
                max_right_bot_offset = max_right_bot_offset.max(bottom_offset);
            }
            PreparedEndLabel {
                label,
                metrics,
                top_offset,
                bottom_offset,
            }
        });

        prepared_series.push(PreparedSeries {
            series_idx: s_idx,
            name: s.name.clone(),
            values: normalized,
            color,
            line_style,
            marker,
            emphasis: s.emphasis,
            marker_placement,
            first_idx,
            last_idx,
            last_val,
            end_label,
        });
    }

    let end_label_gap = end_label_gap_pt(resolved_vp.is_compact);
    let right_pad = if has_right_edge_labels {
        pt_non_neg_from_f64("right_pad", end_label_gap + max_right_label_w)?
    } else {
        Pt::ZERO
    };
    let top_pad = if has_right_edge_labels {
        pt_non_neg_from_f64("top_pad", max_right_top_offset)?
    } else {
        Pt::ZERO
    };

    Ok(PreparedLineChart {
        series: prepared_series,
        domain_values,
        premeasured_missing_glyphs,
        end_label_gap,
        right_pad,
        top_pad,
        max_right_top_offset,
        max_right_bot_offset,
    })
}

pub(crate) fn category_center(
    ctx: &CartesianPlotContext<'_>,
    idx: usize,
) -> Result<Pt, ChartError> {
    ctx.category_scale
        .center(idx)
        .ok_or_else(|| ChartError::InvalidInput {
            field: "categories",
            message: format!("category index {idx} out of band scale bounds"),
        })
}
