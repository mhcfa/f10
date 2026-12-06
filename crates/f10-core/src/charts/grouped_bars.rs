//! Pure-Rust `groupedBars` clustered vertical bar chart preset.

use std::num::NonZeroUsize;

use crate::charts::bars::{
    BarSeriesInput, ExplicitYLimTopPad, PremeasureLabelEntry, VALUE_LABEL_WEIGHT,
    ValueLabelHeadroom, VerticalBarLabel, VerticalBarRect, VerticalPlotBounds, box_legend_entries,
    compute_bar_label_headroom, emit_vertical_bar_label, premeasure_explicit_ylim_labels,
    prepare_bar_series, resolve_bar_label, value_label_placement,
};
use crate::charts::cartesian::{
    CartesianFrameSpec, ChartLegendLoc, ChartOrientation, ValueDomainMode,
    render_cartesian_frame_with_premeasured,
};
use crate::charts::marks::{
    AxisLimitKind, ChartMark, SeriesObstacles, collect_mark_domain_values,
    finalize_overlay_marks_and_collisions, validate_marks,
};
use crate::charts::scales::validate_categories;
use crate::charts::scene::{
    ChartClipState, ChartError, ChartOutput, ChartViewport, pt_from_f64, pt_non_neg_from_f64,
};
use crate::charts::theme::ChartTheme;
use crate::format::{ValueFormatSpec, format_number};
use crate::geometry::{Pt, Rect};
use crate::text::{FontMeasurer, TextMeasureStyle};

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

    let category_count = spec.categories.len();
    let total_values = category_count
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
        let mut extra = compute_bar_label_headroom(&domain_values, headroom, "series")?;
        extra.extend(collect_mark_domain_values(&spec.marks)?);
        extra
    };

    let ExplicitYLimTopPad {
        top_pad,
        labels: premeasured_labels,
        missing_glyphs: premeasured_missing_glyphs,
    } = if spec.show_values {
        premeasure_explicit_ylim_labels(
            spec.y_lim,
            total_values,
            resolved_vp,
            theme,
            fonts,
            |y_min, y_max| {
                let baseline_val = 0.0_f64.clamp(y_min, y_max);
                let value_fmt = spec.value_fmt.as_ref();
                let series_ref = prepared_series.as_slice();
                (0..category_count).flat_map(move |c_idx| {
                    series_ref.iter().filter_map(move |s| {
                        let &val = s.values.get(c_idx)?;
                        Some((|| {
                            Ok(PremeasureLabelEntry {
                                text: format_number(val, value_fmt)?,
                                placement: value_label_placement(val, baseline_val),
                                weight: VALUE_LABEL_WEIGHT,
                            })
                        })())
                    })
                })
            },
        )?
    } else {
        ExplicitYLimTopPad::default()
    };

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
        legend_entries: box_legend_entries(&prepared_series),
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
            let bounds = VerticalPlotBounds::from_context(ctx);
            let has_explicit_ylim = spec.y_lim.is_some();
            if has_explicit_ylim && (0.0 < bounds.d_min || 0.0 > bounds.d_max) {
                ctx.clip_state = ChartClipState::Clipped;
            }
            let baseline_val = 0.0_f64.clamp(bounds.d_min, bounds.d_max);

            let series_count = prepared_series.len();
            let band_w_f64 = f64::from(ctx.category_scale.band_width().get());
            let slot_w = band_w_f64 / (series_count as f64);
            let bar_w = pt_non_neg_from_f64("bar.width", slot_w * GROUPED_BARS_INNER_FILL_RATIO)?;
            let inner_inset = 0.5 * slot_w * (1.0 - GROUPED_BARS_INNER_FILL_RATIO);

            let family_refs: Vec<&str> =
                ctx.theme.font_families.iter().map(String::as_str).collect();
            let value_label_style = TextMeasureStyle {
                families: &family_refs,
                size: ctx.resolved_viewport.typography.value_size,
                weight: VALUE_LABEL_WEIGHT,
                italic: false,
                letter_spacing: Pt::ZERO,
                tnum: true,
            };

            let mut label_boxes: Vec<Rect> = Vec::new();
            let mut series_obstacles = SeriesObstacles::default();

            for c_idx in 0..category_count {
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

                    if has_explicit_ylim && (val < bounds.d_min || val > bounds.d_max) {
                        ctx.clip_state = ChartClipState::Clipped;
                    }

                    let slot_start_f64 = band_start_f64 + (s_idx as f64) * slot_w;
                    if val != 0.0 {
                        let bar_x = pt_from_f64("bar.x", slot_start_f64 + inner_inset)?;
                        bounds.emit_bar_rect(
                            ctx,
                            VerticalBarRect {
                                x: bar_x,
                                width: bar_w,
                                lo: val.min(0.0),
                                hi: val.max(0.0),
                                color: s.color,
                            },
                            &mut series_obstacles,
                        )?;
                    }

                    if spec.show_values {
                        let cache_idx = c_idx
                            .checked_mul(series_count)
                            .and_then(|base| base.checked_add(s_idx));
                        let (text, metrics) = resolve_bar_label(
                            cache_idx.and_then(|i| premeasured_labels.get(i)),
                            || Ok(format_number(val, spec.value_fmt.as_ref())?),
                            ctx,
                            &value_label_style,
                        )?;
                        let bar_cx = pt_from_f64("value_label.x", slot_start_f64 + 0.5 * slot_w)?;
                        emit_vertical_bar_label(
                            ctx,
                            VerticalBarLabel {
                                x: bar_cx,
                                anchor_val: val,
                                placement: value_label_placement(val, baseline_val),
                                weight: VALUE_LABEL_WEIGHT,
                                y_field: "value_label.y",
                                text,
                                metrics,
                            },
                            &mut label_boxes,
                        )?;
                    }
                }
            }

            let collision_prefix = if spec.show_values {
                "chart value labels overlap"
            } else {
                "chart labels overlap"
            };
            finalize_overlay_marks_and_collisions(
                ctx,
                &spec.marks,
                AxisLimitKind::from_explicit(spec.y_lim),
                collision_prefix,
                &label_boxes,
                &series_obstacles,
            )
        },
    )
}
