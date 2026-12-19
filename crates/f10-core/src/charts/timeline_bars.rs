//! Pure-Rust `timelineBars` vertical bar chart preset.

use std::num::NonZeroUsize;

use crate::charts::bars::{
    PremeasureLabelEntry, VALUE_LABEL_WEIGHT, ValueLabelHeadroom, VerticalBarLabel,
    VerticalBarRect, VerticalLabelPads, VerticalPlotBounds, VerticalPremeasureArgs,
    apply_vertical_bar_frame_pads, compute_bar_label_headroom, emit_vertical_bar_label,
    premeasure_vertical_bar_labels, prepare_single_series_values, resolve_bar_label,
    value_label_placement,
};
use crate::charts::cartesian::{
    CartesianFrameSpec, ChartLegendLoc, ChartOrientation, LegendEntry, LegendSwatch,
    ValueDomainMode, ZeroBaselinePolicy, render_cartesian_frame_with_premeasured,
    validate_forecast_start,
};
use crate::charts::marks::{
    AxisLimitKind, BarHostRect, BarLabelHost, BarLabelPlacement, BarObstacleSpan, ChartMark,
    PresetLegendDefault, PrimaryBarLabelHost, PrimaryOverlayContext, SeriesObstacles,
    collect_mark_domain_values, extract_secondary_axis_spec, finalize_overlay_marks_and_collisions,
    resolve_chart_legend, validate_marks,
};
use crate::charts::scales::{validate_categories, validate_optional_chart_text};
use crate::charts::scene::{ChartClipState, ChartError, ChartOutput, ChartViewport};
use crate::charts::tag::{ChartGeometryAnchor, ChartTarget};
use crate::charts::theme::{ChartTheme, resolve_legible_label_color};
use crate::format::{ValueFormatSpec, format_number};
use crate::geometry::Pt;
use crate::spec::Rgba;
use crate::text::{FontMeasurer, TextMeasureStyle};

/// Categorical band padding fraction (`bar_width = step * (1 - 0.34)`).
pub const TIMELINE_BARS_BAND_PADDING: f64 = 0.34;

const DEFAULT_ACTUAL_LABEL: &str = "Actual";
const DEFAULT_FORECAST_LABEL: &str = "Forecast";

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
    pub category_tick_step: Option<NonZeroUsize>,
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
    let normalized_values = prepare_single_series_values(&spec.values, spec.categories.len())?;
    validate_forecast_start(spec.forecast_start, spec.categories.len())?;
    validate_optional_chart_text("actual_label", spec.actual_label.as_deref())?;
    validate_optional_chart_text("forecast_label", spec.forecast_label.as_deref())?;
    validate_marks(
        &spec.marks,
        spec.categories.len(),
        ChartOrientation::Vertical,
        None,
    )?;

    let (extra_domain_values, mark_domain_values) = if spec.y_lim.is_some() {
        (Vec::new(), Vec::new())
    } else {
        let headroom = if spec.show_values {
            ValueLabelHeadroom::Enabled
        } else {
            ValueLabelHeadroom::Disabled
        };
        let mut extra = compute_bar_label_headroom(&normalized_values, headroom, "values")?;
        let mark_vals = collect_mark_domain_values(&spec.marks)?;
        extra.extend_from_slice(&mark_vals);
        (extra, mark_vals)
    };

    let resolved_vp = theme.resolve_viewport(viewport)?;
    let mut label_pads = if spec.show_values {
        premeasure_vertical_bar_labels(
            &VerticalPremeasureArgs {
                y_lim: spec.y_lim,
                auto_domain_values: &normalized_values,
                mark_domain_values: &mark_domain_values,
                capacity: normalized_values.len(),
                resolved_vp,
                theme,
                fonts,
            },
            |baseline_val| {
                let value_fmt = spec.value_fmt.as_ref();
                normalized_values.iter().map(move |&val| {
                    Ok(PremeasureLabelEntry {
                        text: format_number(val, value_fmt)?,
                        anchor_val: val,
                        placement: value_label_placement(val, baseline_val),
                        weight: VALUE_LABEL_WEIGHT,
                    })
                })
            },
        )?
    } else {
        VerticalLabelPads::default()
    };

    let actual_color = spec.actual_color.unwrap_or(theme.actual_color);
    let forecast_color = spec.forecast_color.unwrap_or(theme.forecast_color);
    let preset_legend_entries = build_legend_entries(spec, actual_color, forecast_color);
    let (legend_entries, legend_loc) = resolve_chart_legend(
        preset_legend_entries,
        &spec.marks,
        spec.legend_loc,
        PresetLegendDefault::ShowWhenNonEmpty,
        theme,
    );

    let secondary_axis = extract_secondary_axis_spec(&spec.marks, theme)?;
    let mut frame_spec = CartesianFrameSpec {
        orientation: ChartOrientation::Vertical,
        categories: spec.categories.clone(),
        domain_values: normalized_values.clone(),
        extra_domain_values,
        domain_mode: ValueDomainMode::ZeroAnchored,
        explicit_lim: spec.y_lim,
        band_padding: TIMELINE_BARS_BAND_PADDING,
        axis_label: spec.axis_label.clone(),
        value_fmt: spec.value_fmt.clone(),
        secondary_axis,
        forecast_start: spec.forecast_start,
        forecast_tick_color: spec.forecast_color,
        category_tick_step: spec.category_tick_step,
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
        ZeroBaselinePolicy::ClampedToDomain,
        |ctx| {
            let bounds = VerticalPlotBounds::from_context(ctx);
            let has_explicit_ylim = spec.y_lim.is_some();
            if has_explicit_ylim && (0.0 < bounds.d_min || 0.0 > bounds.d_max) {
                ctx.clip_state = ChartClipState::Clipped;
            }
            let baseline_val = 0.0_f64.clamp(bounds.d_min, bounds.d_max);
            let y_zero_anchor = ChartGeometryAnchor::BaselineY(ctx.value_scale.map(baseline_val)?);
            let bar_w = ctx.category_scale.band_width();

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

            let mut label_boxes = Vec::new();
            let mut label_hosts: Vec<PrimaryBarLabelHost> = Vec::new();
            let mut series_obstacles = SeriesObstacles::default();

            let forecast_label_color = resolve_legible_label_color(
                forecast_color,
                ctx.theme.marker_halo_color,
                ctx.theme.label_color,
            );

            for (idx, &val) in normalized_values.iter().enumerate() {
                let bar_x =
                    ctx.category_scale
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

                if has_explicit_ylim && (val < bounds.d_min || val > bounds.d_max) {
                    ctx.clip_state = ChartClipState::Clipped;
                }

                let is_forecast = spec.forecast_start.is_some_and(|fs| idx >= fs);
                let bar_color = if is_forecast {
                    forecast_color
                } else {
                    actual_color
                };

                let obs_start = series_obstacles.rects.len();
                let target = ChartTarget::Bar {
                    category_index: idx,
                };
                let drawn_bar = if val != 0.0 {
                    bounds.emit_bar_rect(
                        ctx,
                        VerticalBarRect {
                            x: bar_x,
                            width: bar_w,
                            lo: val.min(0.0),
                            hi: val.max(0.0),
                            color: bar_color,
                            target: target.clone(),
                            anchor: y_zero_anchor,
                        },
                        &mut series_obstacles,
                    )?
                } else {
                    None
                };
                let own_rects = BarObstacleSpan::new(obs_start, series_obstacles.rects.len());

                if spec.show_values {
                    let (text, metrics) = resolve_bar_label(
                        premeasured_labels.get(idx),
                        || Ok(format_number(val, spec.value_fmt.as_ref())?),
                        ctx,
                        &value_label_style,
                    )?;
                    let label_color = if is_forecast {
                        forecast_label_color
                    } else {
                        ctx.theme.label_color
                    };
                    let placement = value_label_placement(val, baseline_val);
                    label_hosts.push(PrimaryBarLabelHost::Relocatable(BarLabelHost {
                        bar_rect: BarHostRect::from_option(drawn_bar),
                        own_rects,
                        bar_color,
                        placement: BarLabelPlacement::Vertical {
                            placement,
                            x: bar_cx,
                        },
                        metrics,
                        color: label_color,
                    }));
                    emit_vertical_bar_label(
                        ctx,
                        VerticalBarLabel {
                            x: bar_cx,
                            anchor_val: val,
                            placement,
                            weight: VALUE_LABEL_WEIGHT,
                            color: label_color,
                            y_field: "value_label.y",
                            text,
                            metrics,
                            target,
                        },
                        &mut label_boxes,
                    )?;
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
                &mut label_boxes,
                &series_obstacles,
                PrimaryOverlayContext {
                    bar_label_hosts: spec.show_values.then_some(label_hosts.as_slice()),
                    ..PrimaryOverlayContext::default()
                },
            )
        },
    )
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
