//! Pure-Rust `horizontalBars` single-series horizontal bar chart preset.

use std::num::NonZeroUsize;

use crate::charts::bars::{
    HorizontalBarLabel, HorizontalBarRect, HorizontalLabelPads, HorizontalPlotBounds,
    PremeasureHorizontalLabelEntry, TOTAL_LABEL_WEIGHT, VALUE_LABEL_WEIGHT, ValueLabelHeadroom,
    compute_bar_label_headroom, emit_horizontal_bar_label, horizontal_label_placement,
    premeasure_horizontal_bar_labels, prepare_single_series_values, resolve_bar_label,
};
use crate::charts::cartesian::{
    CartesianFrameSpec, ChartLegendLoc, ChartOrientation, LegendEntry, LegendSwatch,
    ValueDomainMode, render_cartesian_frame_with_premeasured, validate_optional_category_index,
};
use crate::charts::marks::{
    AxisLimitKind, BarLabelHost, BarLabelPlacement, BarObstacleSpan, ChartMark,
    GrowthArrowPadOptions, GrowthArrowPrimaryLabels, PresetLegendDefault, PrimaryBarLabelHost,
    PrimaryOverlayContext, SeriesObstacles, apply_growth_arrow_frame_pads,
    collect_mark_domain_values, finalize_overlay_marks_and_collisions, resolve_chart_legend,
    validate_marks,
};
use crate::charts::scales::{validate_categories, validate_optional_chart_text};
use crate::charts::scene::{ChartClipState, ChartError, ChartOutput, ChartViewport};
use crate::charts::theme::ChartTheme;
use crate::format::{ValueFormatSpec, format_number};
use crate::geometry::{Pt, Rect};
use crate::spec::Rgba;
use crate::text::{FontMeasurer, TextMeasureStyle};

/// Categorical band padding fraction (`bar_height = step * (1 - 0.34)`).
pub const HORIZONTAL_BARS_BAND_PADDING: f64 = 0.34;

/// Bound, theme-token-free input for the `horizontalBars` chart preset.
#[derive(Debug, Clone, PartialEq)]
pub struct HorizontalBarsInput {
    pub categories: Vec<String>,
    pub values: Vec<f64>,
    pub highlight_index: Option<usize>,
    pub bar_color: Option<Rgba>,
    pub highlight_color: Option<Rgba>,
    pub bar_label: Option<String>,
    pub highlight_label: Option<String>,
    pub axis_label: Option<String>,
    pub value_fmt: Option<ValueFormatSpec>,
    pub x_lim: Option<(f64, f64)>,
    pub show_values: bool,
    pub legend_loc: Option<ChartLegendLoc>,
    pub legend_ncol: Option<NonZeroUsize>,
    pub marks: Vec<ChartMark>,
}

/// Renders a horizontal zero-anchored `horizontalBars` chart at the resolved `viewport`.
pub fn render_horizontal_bars(
    spec: &HorizontalBarsInput,
    viewport: ChartViewport,
    theme: &ChartTheme,
    fonts: &dyn FontMeasurer,
) -> Result<ChartOutput, ChartError> {
    validate_categories(&spec.categories)?;
    let normalized_values = prepare_single_series_values(&spec.values, spec.categories.len())?;
    validate_optional_category_index(
        "highlight_index",
        spec.highlight_index,
        spec.categories.len(),
    )?;
    validate_optional_chart_text("bar_label", spec.bar_label.as_deref())?;
    validate_optional_chart_text("highlight_label", spec.highlight_label.as_deref())?;
    validate_marks(
        &spec.marks,
        spec.categories.len(),
        ChartOrientation::Horizontal,
        None,
    )?;

    let extra_domain_values = if spec.x_lim.is_some() {
        Vec::new()
    } else {
        let mut extra =
            compute_bar_label_headroom(&normalized_values, ValueLabelHeadroom::Disabled, "values")?;
        extra.extend(collect_mark_domain_values(&spec.marks)?);
        extra
    };

    let resolved_vp = theme.resolve_viewport(viewport)?;
    let HorizontalLabelPads {
        left_pad,
        right_pad,
        labels: premeasured_labels,
        missing_glyphs: mut premeasured_missing_glyphs,
    } = if spec.show_values {
        premeasure_horizontal_bar_labels(
            spec.x_lim,
            normalized_values.len(),
            resolved_vp,
            theme,
            fonts,
            |baseline_val| {
                let value_fmt = spec.value_fmt.as_ref();
                let highlight_index = spec.highlight_index;
                normalized_values
                    .iter()
                    .enumerate()
                    .map(move |(idx, &val)| {
                        let weight = if highlight_index == Some(idx) {
                            TOTAL_LABEL_WEIGHT
                        } else {
                            VALUE_LABEL_WEIGHT
                        };
                        Ok(PremeasureHorizontalLabelEntry {
                            text: format_number(val, value_fmt)?,
                            placement: horizontal_label_placement(val, baseline_val),
                            weight,
                        })
                    })
            },
        )?
    } else {
        HorizontalLabelPads::default()
    };

    let bar_color = match spec.highlight_index {
        Some(_) => spec.bar_color.unwrap_or(theme.muted_bar_color),
        None => spec.bar_color.unwrap_or(theme.actual_color),
    };
    let highlight_color = spec.highlight_color.unwrap_or(theme.actual_color);
    let preset_legend_entries = build_legend_entries(spec, bar_color, highlight_color);
    let (legend_entries, legend_loc) = resolve_chart_legend(
        preset_legend_entries,
        &spec.marks,
        spec.legend_loc,
        PresetLegendDefault::ShowWhenNonEmpty,
        theme,
    );

    let mut frame_spec = CartesianFrameSpec {
        orientation: ChartOrientation::Horizontal,
        categories: spec.categories.clone(),
        domain_values: normalized_values.clone(),
        extra_domain_values,
        domain_mode: ValueDomainMode::ZeroAnchored,
        explicit_lim: spec.x_lim,
        band_padding: HORIZONTAL_BARS_BAND_PADDING,
        axis_label: spec.axis_label.clone(),
        value_fmt: spec.value_fmt.clone(),
        secondary_axis: None,
        forecast_start: None,
        forecast_tick_color: None,
        legend_entries,
        legend_loc,
        legend_ncol: spec.legend_ncol,
        top_pad: Pt::ZERO,
        bottom_pad: Pt::ZERO,
        right_pad,
        left_pad,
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
        &mut premeasured_missing_glyphs,
    )?;

    render_cartesian_frame_with_premeasured(
        &frame_spec,
        viewport,
        theme,
        fonts,
        &premeasured_missing_glyphs,
        |ctx| {
            let bounds = HorizontalPlotBounds::from_context(ctx);
            let has_explicit_xlim = spec.x_lim.is_some();
            if has_explicit_xlim && (0.0 < bounds.d_min || 0.0 > bounds.d_max) {
                ctx.clip_state = ChartClipState::Clipped;
            }
            let baseline_val = 0.0_f64.clamp(bounds.d_min, bounds.d_max);
            let bar_h = ctx.category_scale.band_width();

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

            let mut label_boxes: Vec<Rect> = Vec::new();
            let mut label_hosts: Vec<PrimaryBarLabelHost> = Vec::new();
            let mut series_obstacles = SeriesObstacles::default();

            for (idx, &val) in normalized_values.iter().enumerate() {
                let bar_y =
                    ctx.category_scale
                        .start(idx)
                        .ok_or_else(|| ChartError::InvalidInput {
                            field: "categories",
                            message: format!("category index {idx} out of band scale bounds"),
                        })?;
                let bar_cy =
                    ctx.category_scale
                        .center(idx)
                        .ok_or_else(|| ChartError::InvalidInput {
                            field: "categories",
                            message: format!("category index {idx} out of band scale bounds"),
                        })?;

                if has_explicit_xlim && (val < bounds.d_min || val > bounds.d_max) {
                    ctx.clip_state = ChartClipState::Clipped;
                }

                let is_highlighted = spec.highlight_index == Some(idx);
                let color = if is_highlighted {
                    highlight_color
                } else {
                    bar_color
                };

                let obs_start = series_obstacles.rects.len();
                let drawn_bar = if val != 0.0 {
                    bounds.emit_bar_rect(
                        ctx,
                        HorizontalBarRect {
                            y: bar_y,
                            height: bar_h,
                            lo: val.min(0.0),
                            hi: val.max(0.0),
                            color,
                        },
                        &mut series_obstacles,
                    )?
                } else {
                    None
                };
                let own_rects = BarObstacleSpan::new(obs_start, series_obstacles.rects.len());

                if spec.show_values {
                    let (label_weight, label_style) = if is_highlighted {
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
                    let placement = horizontal_label_placement(val, baseline_val);
                    label_hosts.push(PrimaryBarLabelHost::Relocatable(BarLabelHost {
                        bar_rect: drawn_bar,
                        own_rects,
                        bar_color: color,
                        placement: BarLabelPlacement::Horizontal {
                            placement,
                            y: bar_cy,
                            inner_obstacle_x: None,
                        },
                        metrics,
                        color: ctx.theme.label_color,
                    }));
                    emit_horizontal_bar_label(
                        ctx,
                        HorizontalBarLabel {
                            y: bar_cy,
                            anchor_val: val,
                            placement,
                            weight: label_weight,
                            x_field: "value_label.x",
                            text,
                            metrics,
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
                AxisLimitKind::from_explicit(spec.x_lim),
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
    spec: &HorizontalBarsInput,
    bar_color: Rgba,
    highlight_color: Rgba,
) -> Vec<LegendEntry> {
    let mut entries = Vec::new();
    if spec.highlight_index.is_some()
        && let Some(highlight_label) = &spec.highlight_label
    {
        entries.push(LegendEntry {
            label: highlight_label.clone(),
            color: highlight_color,
            swatch: LegendSwatch::Box,
        });
    }
    if let Some(bar_label) = &spec.bar_label {
        entries.push(LegendEntry {
            label: bar_label.clone(),
            color: bar_color,
            swatch: LegendSwatch::Box,
        });
    }
    entries
}
