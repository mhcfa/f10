//! Pure-Rust `timelineBars` vertical bar chart preset.

use std::num::NonZeroUsize;

use crate::charts::bars::{
    PremeasureLabelEntry, TOTAL_LABEL_WEIGHT, VALUE_LABEL_WEIGHT, ValueLabelHeadroom,
    VerticalBarLabel, VerticalBarRect, VerticalLabelPads, VerticalPlotBounds,
    VerticalPremeasureArgs, apply_vertical_bar_frame_pads, compute_bar_label_headroom,
    emit_vertical_bar_label, premeasure_vertical_bar_labels, prepare_single_series_values,
    resolve_bar_label, value_label_placement,
};
use crate::charts::cartesian::{
    CartesianChrome, CartesianFrameSpec, ChartLegendLoc, ChartOrientation, LegendEntry,
    LegendSwatch, ValueDomainMode, ZeroBaselinePolicy, render_cartesian_frame_with_premeasured,
    tick_mark_len_for_viewport, validate_forecast_start,
};
use crate::charts::marks::{
    AxisLimitKind, BarHostRect, BarLabelHost, BarLabelPlacement, BarObstacleSpan, ChartMark,
    PresetLegendDefault, PrimaryBarLabelHost, PrimaryOverlayContext, SeriesObstacles,
    collect_mark_domain_values, extract_secondary_axis_spec, finalize_overlay_marks_and_collisions,
    resolve_chart_legend, validate_marks,
};
use crate::charts::scales::{
    validate_categories, validate_chart_text, validate_optional_chart_text,
};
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

/// Bound per-bar highlight group for `timelineBars`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BarHighlightInput {
    pub indices: Vec<usize>,
    pub color: Rgba,
    pub label: Option<String>,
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
    pub highlights: Vec<BarHighlightInput>,
    pub axis_label: Option<String>,
    pub value_fmt: Option<ValueFormatSpec>,
    pub y_lim: Option<(f64, f64)>,
    pub show_values: bool,
    pub category_tick_step: Option<NonZeroUsize>,
    pub legend_loc: Option<ChartLegendLoc>,
    pub legend_ncol: Option<NonZeroUsize>,
    pub chrome: CartesianChrome,
    pub marks: Vec<ChartMark>,
}

fn resolve_highlights(
    highlights: &[BarHighlightInput],
    category_count: usize,
) -> Result<Vec<Option<Rgba>>, ChartError> {
    let mut by_category = vec![None; category_count];
    for (g_idx, group) in highlights.iter().enumerate() {
        if group.indices.is_empty() {
            return Err(ChartError::InvalidInput {
                field: "highlights",
                message: format!("highlights[{g_idx}].indices must not be empty"),
            });
        }
        for (i_idx, &cat_idx) in group.indices.iter().enumerate() {
            let Some(slot) = by_category.get_mut(cat_idx) else {
                return Err(ChartError::InvalidInput {
                    field: "highlights",
                    message: format!(
                        "highlights[{g_idx}].indices[{i_idx}] ({cat_idx}) out of range for {category_count} categories"
                    ),
                });
            };
            if slot.is_some() {
                return Err(ChartError::InvalidInput {
                    field: "highlights",
                    message: format!(
                        "highlights[{g_idx}].indices[{i_idx}] duplicates category index {cat_idx}"
                    ),
                });
            }
            *slot = Some(group.color);
        }
        if let Some(label) = group.label.as_deref() {
            validate_chart_text("highlights", &format!("highlights[{g_idx}].label"), label)?;
        }
    }
    Ok(by_category)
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
    let highlight_by_category = resolve_highlights(&spec.highlights, spec.categories.len())?;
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
    let bottom_tick_mark_len = tick_mark_len_for_viewport(resolved_vp, spec.chrome.tick_marks);
    let mut label_pads = if spec.show_values {
        premeasure_vertical_bar_labels(
            &VerticalPremeasureArgs {
                y_lim: spec.y_lim,
                auto_domain_values: &normalized_values,
                mark_domain_values: &mark_domain_values,
                bottom_tick_mark_len,
                capacity: normalized_values.len(),
                resolved_vp,
                theme,
                fonts,
            },
            |baseline_val| {
                let value_fmt = spec.value_fmt.as_ref();
                let highlight_ref = highlight_by_category.as_slice();
                normalized_values
                    .iter()
                    .enumerate()
                    .map(move |(idx, &val)| {
                        let weight = if highlight_ref.get(idx).copied().flatten().is_some() {
                            TOTAL_LABEL_WEIGHT
                        } else {
                            VALUE_LABEL_WEIGHT
                        };
                        Ok(PremeasureLabelEntry {
                            text: format_number(val, value_fmt)?,
                            anchor_val: val,
                            placement: value_label_placement(val, baseline_val),
                            weight,
                        })
                    })
            },
        )?
    } else {
        VerticalLabelPads::default()
    };

    let actual_color = spec.actual_color.unwrap_or(theme.actual_color);
    let forecast_color = spec.forecast_color.unwrap_or(theme.forecast_color);
    let preset_legend_entries =
        build_legend_entries(spec, &highlight_by_category, actual_color, forecast_color);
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
        chrome: spec.chrome,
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
            let highlight_label_style = TextMeasureStyle {
                weight: TOTAL_LABEL_WEIGHT,
                ..value_label_style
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
                let highlight_color = highlight_by_category.get(idx).copied().flatten();
                let bar_color = highlight_color.unwrap_or(if is_forecast {
                    forecast_color
                } else {
                    actual_color
                });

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
                    let (label_weight, label_style) = if highlight_color.is_some() {
                        (TOTAL_LABEL_WEIGHT, &highlight_label_style)
                    } else {
                        (VALUE_LABEL_WEIGHT, &value_label_style)
                    };
                    let (text, metrics) = resolve_bar_label(
                        premeasured_labels.get(idx),
                        || Ok(format_number(val, spec.value_fmt.as_ref())?),
                        ctx,
                        label_style,
                    )?;
                    let label_color = if let Some(hl_color) = highlight_color {
                        resolve_legible_label_color(
                            hl_color,
                            ctx.theme.marker_halo_color,
                            ctx.theme.label_color,
                        )
                    } else if is_forecast {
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
                            weight: label_weight,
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
    highlight_by_category: &[Option<Rgba>],
    actual_color: Rgba,
    forecast_color: Rgba,
) -> Vec<LegendEntry> {
    let mut entries = Vec::new();
    let cat_count = highlight_by_category.len();
    let actual_end = spec.forecast_start.unwrap_or(cat_count).min(cat_count);
    let has_unhighlighted_actual = highlight_by_category
        .get(..actual_end)
        .is_some_and(|slice| slice.iter().any(Option::is_none));
    let has_unhighlighted_forecast = spec.forecast_start.is_some_and(|fs| {
        highlight_by_category
            .get(fs..)
            .is_some_and(|slice| slice.iter().any(Option::is_none))
    });

    if spec.forecast_start.is_some() {
        if has_unhighlighted_actual || spec.actual_label.is_some() {
            entries.push(LegendEntry {
                label: spec
                    .actual_label
                    .clone()
                    .unwrap_or_else(|| DEFAULT_ACTUAL_LABEL.to_owned()),
                color: actual_color,
                swatch: LegendSwatch::Box,
            });
        }
        if has_unhighlighted_forecast || spec.forecast_label.is_some() {
            entries.push(LegendEntry {
                label: spec
                    .forecast_label
                    .clone()
                    .unwrap_or_else(|| DEFAULT_FORECAST_LABEL.to_owned()),
                color: forecast_color,
                swatch: LegendSwatch::Box,
            });
        }
    } else if let Some(actual_label) = &spec.actual_label {
        entries.push(LegendEntry {
            label: actual_label.clone(),
            color: actual_color,
            swatch: LegendSwatch::Box,
        });
    }

    for group in &spec.highlights {
        if let Some(label) = &group.label {
            entries.push(LegendEntry {
                label: label.clone(),
                color: group.color,
                swatch: LegendSwatch::Box,
            });
        }
    }

    entries
}
