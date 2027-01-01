//! Pure-Rust `timelineBars` vertical bar chart preset.

use std::num::NonZeroUsize;

use crate::charts::bars::{
    DOT_STROKE_WIDTH_PT, InsideBarFallbackProbe, InsideBarLabelPlacement, InsideBarProbeSide,
    InsideBarValueLabel, PremeasureInsideEntry, PremeasureLabelEntry, TOTAL_LABEL_WEIGHT,
    VALUE_LABEL_WEIGHT, ValueLabelHeadroom, ValueLabelMode, VerticalBarLabel, VerticalBarRect,
    VerticalLabelPads, VerticalPlotBounds, VerticalPremeasureArgs, apply_vertical_bar_frame_pads,
    compute_bar_label_headroom, emit_vertical_bar_label, format_bare_numeric_label,
    has_multiline_override, max_stem_dot_outer_radius_pt, premeasure_inside_bar_labels,
    premeasure_vertical_bar_labels, prepare_single_series_values, resolve_bar_label,
    resolve_override_or_format, resolve_stem_dot_radius, stem_width_pt,
    try_emit_inside_bar_value_label, validate_bar_style_value_label_mode,
    validate_optional_label_overrides, value_label_placement,
};
use crate::charts::cartesian::{
    CartesianChrome, CartesianFrameSpec, ChartLegendLoc, ChartOrientation, LegendEntry,
    LegendSwatch, ValueDomainMode, ZeroBaselinePolicy, render_cartesian_frame_with_premeasured,
    tick_mark_len_for_viewport, validate_forecast_start,
};
use crate::charts::marks::{
    Aabb, AxisLimitKind, BarHostRect, BarLabelHost, BarLabelPlacement, BarObstacleSpan, ChartMark,
    GrowthArrowPadOptions, GrowthArrowPrimaryLabels, PresetLegendDefault, PrimaryBarLabelHost,
    PrimaryOverlayContext, Segment2D, SeriesObstacles, apply_growth_arrow_frame_pads,
    collect_fixed_mark_marker_obstacles, collect_mark_domain_values, extract_secondary_axis_spec,
    finalize_overlay_marks_and_collisions, resolve_chart_legend, validate_marks,
};
use crate::charts::scales::{
    validate_categories, validate_chart_text, validate_optional_chart_text,
};
use crate::charts::scene::{
    ChartClipState, ChartError, ChartMarkerShape, ChartOutput, ChartPrimitive, ChartStroke,
    ChartValueLabelStats, ChartViewport, pt_non_neg_from_f64,
};
use crate::charts::tag::{ChartGeometryAnchor, ChartPart, ChartTag, ChartTarget};
use crate::charts::theme::{ChartTheme, resolve_legible_label_color};
use crate::format::{NumericSignMode, ValueFormatSpec};
use crate::geometry::{Point, Pt};
use crate::spec::{BarStyle, Rgba, StrokeStyle};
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
    pub style: BarStyle,
    pub forecast_start: Option<usize>,
    pub actual_color: Option<Rgba>,
    pub forecast_color: Option<Rgba>,
    pub actual_label: Option<String>,
    pub forecast_label: Option<String>,
    pub highlights: Vec<BarHighlightInput>,
    pub axis_label: Option<String>,
    pub value_fmt: Option<ValueFormatSpec>,
    pub y_lim: Option<(f64, f64)>,
    pub value_label_mode: ValueLabelMode,
    pub value_labels: Option<Vec<Option<String>>>,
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
    validate_bar_style_value_label_mode(spec.style, spec.value_label_mode)?;
    validate_optional_label_overrides(
        "value_labels",
        "value_labels",
        spec.value_labels.as_deref(),
        spec.categories.len(),
        spec.value_label_mode.is_enabled(),
        "value_labels cannot be set when show_values is false",
    )?;
    validate_marks(
        &spec.marks,
        spec.categories.len(),
        ChartOrientation::Vertical,
        None,
    )?;

    let headroom = match spec.style {
        BarStyle::Bar => spec.value_label_mode.headroom(),
        BarStyle::Lollipop => ValueLabelHeadroom::Enabled,
    };
    let (extra_domain_values, mark_domain_values) = if spec.y_lim.is_some() {
        (Vec::new(), Vec::new())
    } else {
        let mut extra = compute_bar_label_headroom(&normalized_values, headroom, "values")?;
        let mark_vals = collect_mark_domain_values(&spec.marks)?;
        extra.extend_from_slice(&mark_vals);
        (extra, mark_vals)
    };

    let resolved_vp = theme.resolve_viewport(viewport)?;
    let bottom_tick_mark_len = tick_mark_len_for_viewport(resolved_vp, spec.chrome.tick_marks);

    let actual_color = spec.actual_color.unwrap_or(theme.actual_color);
    let forecast_color = spec.forecast_color.unwrap_or(theme.forecast_color);
    let preset_legend_entries = build_legend_entries(
        spec,
        &highlight_by_category,
        actual_color,
        forecast_color,
        theme,
    );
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
        top_pad: Pt::ZERO,
        bottom_pad: Pt::ZERO,
        right_pad: Pt::ZERO,
        left_pad: Pt::ZERO,
    };

    let (premeasured_labels, premeasured_missing_glyphs) = match spec.value_label_mode {
        ValueLabelMode::None => {
            let mut label_pads = VerticalLabelPads::default();
            apply_vertical_bar_frame_pads(
                &mut frame_spec,
                &mut label_pads,
                &spec.marks,
                None,
                resolved_vp,
                theme,
                fonts,
            )?;
            (label_pads.labels, label_pads.missing_glyphs)
        }
        ValueLabelMode::Outside => {
            let anchor_pad_pt = match spec.style {
                BarStyle::Bar => 0.0,
                BarStyle::Lollipop => max_stem_dot_outer_radius_pt(resolved_vp.is_compact),
            };
            let mut label_pads = premeasure_vertical_bar_labels(
                &VerticalPremeasureArgs {
                    y_lim: spec.y_lim,
                    auto_domain_values: &normalized_values,
                    mark_domain_values: &mark_domain_values,
                    bottom_tick_mark_len,
                    anchor_pad_pt,
                    has_multiline_overrides: has_multiline_override(spec.value_labels.as_deref()),
                    capacity: normalized_values.len(),
                    resolved_vp,
                    theme,
                    fonts,
                },
                |baseline_val| {
                    let value_fmt = spec.value_fmt.as_ref();
                    let overrides = spec.value_labels.as_deref();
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
                                label: resolve_override_or_format(overrides, idx, || {
                                    format_bare_numeric_label(
                                        val,
                                        value_fmt,
                                        NumericSignMode::Standard,
                                    )
                                })?,
                                anchor_val: val,
                                placement: value_label_placement(val, baseline_val),
                                weight,
                            })
                        })
                },
            )?;
            frame_spec.top_pad = label_pads.top_pad;
            frame_spec.bottom_pad = label_pads.bottom_pad;
            apply_vertical_bar_frame_pads(
                &mut frame_spec,
                &mut label_pads,
                &spec.marks,
                None,
                resolved_vp,
                theme,
                fonts,
            )?;
            (label_pads.labels, label_pads.missing_glyphs)
        }
        ValueLabelMode::InsideCenter | ValueLabelMode::InsideEnd => {
            let mut inside_pre = premeasure_inside_bar_labels(
                spec.y_lim,
                normalized_values.len(),
                resolved_vp,
                theme,
                fonts,
                |baseline_val| {
                    let value_fmt = spec.value_fmt.as_ref();
                    let overrides = spec.value_labels.as_deref();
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
                            Ok(PremeasureInsideEntry {
                                category_index: idx,
                                series_index: None,
                                span: (val != 0.0).then_some((val.min(0.0), val.max(0.0))),
                                label: resolve_override_or_format(overrides, idx, || {
                                    format_bare_numeric_label(
                                        val,
                                        value_fmt,
                                        NumericSignMode::Standard,
                                    )
                                })?,
                                anchor_val: val,
                                side: InsideBarProbeSide::Vertical(value_label_placement(
                                    val,
                                    baseline_val,
                                )),
                                weight,
                            })
                        })
                },
            )?;
            apply_growth_arrow_frame_pads(
                &mut frame_spec,
                &spec.marks,
                GrowthArrowPadOptions {
                    primary_labels: GrowthArrowPrimaryLabels::InsideBarFallback(
                        InsideBarFallbackProbe {
                            mode: spec.value_label_mode,
                            entries: &inside_pre.probe_entries,
                            clustered_inner_fill_ratio: None,
                            bottom_tick_mark_len,
                        },
                    ),
                    clustered_series_count: None,
                },
                resolved_vp,
                theme,
                fonts,
                &mut inside_pre.missing_glyphs,
            )?;
            (inside_pre.labels, inside_pre.missing_glyphs)
        }
    };

    let mut value_label_stats: Option<ChartValueLabelStats> = None;
    let mut output = render_cartesian_frame_with_premeasured(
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
            let lollipop_geom = match spec.style {
                BarStyle::Bar => None,
                BarStyle::Lollipop => {
                    let stem_w_pt = stem_width_pt(ctx.resolved_viewport);
                    let dot_r_pt = resolve_stem_dot_radius(
                        ctx.resolved_viewport,
                        bar_w,
                        "lollipop.dot_radius",
                    )?;
                    let halo_stroke = ChartStroke {
                        color: ctx.theme.marker_halo_color,
                        width: pt_non_neg_from_f64(
                            "lollipop.dot_stroke_width",
                            DOT_STROKE_WIDTH_PT,
                        )?,
                        style: StrokeStyle::Solid,
                    };
                    let dot_outer_r = if dot_r_pt.is_positive() {
                        f64::from(dot_r_pt.get()) + 0.5 * DOT_STROKE_WIDTH_PT
                    } else {
                        0.0
                    };
                    Some((stem_w_pt, dot_r_pt, halo_stroke, dot_outer_r))
                }
            };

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

            let mut inside_occluders = if spec.value_label_mode.is_inside() {
                collect_fixed_mark_marker_obstacles(ctx, &spec.marks)?
            } else {
                Vec::new()
            };
            if spec.value_label_mode.is_inside()
                && let Some(legend_card) = ctx.legend_card_box
            {
                inside_occluders.push(Aabb::from_rect(legend_card));
            }

            let mut label_boxes = Vec::new();
            let mut label_hosts: Vec<PrimaryBarLabelHost> = Vec::new();
            let mut series_obstacles = SeriesObstacles::default();
            let mut inside_count = 0_usize;
            let mut outside_count = 0_usize;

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
                let (drawn_bar, label_extra_offset_pt) = match lollipop_geom {
                    None => {
                        let drawn = if val != 0.0 {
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
                        (drawn, 0.0)
                    }
                    Some((stem_w_pt, dot_r_pt, halo_stroke, dot_outer_r)) => {
                        if val != 0.0 {
                            let vis_lo = val.min(0.0).clamp(bounds.d_min, bounds.d_max);
                            let vis_hi = val.max(0.0).clamp(bounds.d_min, bounds.d_max);
                            if vis_hi > vis_lo {
                                let y0 = ctx.value_scale.map(baseline_val)?;
                                let y1 =
                                    ctx.value_scale.map(val.clamp(bounds.d_min, bounds.d_max))?;
                                if y0 != y1 {
                                    ctx.clipped_primitives.push(ChartPrimitive::tagged_one(
                                        ChartTag::target(
                                            target.clone(),
                                            ChartPart::Shape,
                                            Some(y_zero_anchor),
                                        ),
                                        ChartPrimitive::Line {
                                            start: Point { x: bar_cx, y: y0 },
                                            end: Point { x: bar_cx, y: y1 },
                                            stroke: ChartStroke {
                                                color: bar_color,
                                                width: stem_w_pt,
                                                style: StrokeStyle::Solid,
                                            },
                                        },
                                    ));
                                    let cx_f64 = f64::from(bar_cx.get());
                                    series_obstacles.segments.push(Segment2D {
                                        x1: cx_f64,
                                        y1: f64::from(y0.get()),
                                        x2: cx_f64,
                                        y2: f64::from(y1.get()),
                                    });
                                }
                            }
                        }
                        let dot_emitted =
                            if dot_r_pt.is_positive() && val >= bounds.d_min && val <= bounds.d_max
                            {
                                let cy_pt = ctx.value_scale.map(val)?;
                                let center = Point {
                                    x: bar_cx,
                                    y: cy_pt,
                                };
                                ctx.series_unclipped_primitives
                                    .push(ChartPrimitive::tagged_one(
                                        ChartTag::target(
                                            target.clone(),
                                            ChartPart::Marker,
                                            Some(ChartGeometryAnchor::Center(center)),
                                        ),
                                        ChartPrimitive::Circle {
                                            center,
                                            radius: dot_r_pt,
                                            fill: Some(bar_color),
                                            stroke: Some(halo_stroke),
                                        },
                                    ));
                                let cx = f64::from(bar_cx.get());
                                let cy = f64::from(cy_pt.get());
                                series_obstacles.rects.push(Aabb::from_ltrb(
                                    cx - dot_outer_r,
                                    cy - dot_outer_r,
                                    cx + dot_outer_r,
                                    cy + dot_outer_r,
                                ));
                                true
                            } else {
                                false
                            };
                        (None, if dot_emitted { dot_outer_r } else { 0.0 })
                    }
                };
                let own_rects = BarObstacleSpan::new(obs_start, series_obstacles.rects.len());

                if spec.value_label_mode.is_enabled() {
                    let (label_weight, label_style) = if highlight_color.is_some() {
                        (TOTAL_LABEL_WEIGHT, &highlight_label_style)
                    } else {
                        (VALUE_LABEL_WEIGHT, &value_label_style)
                    };
                    let measured = resolve_bar_label(
                        premeasured_labels.get(idx),
                        || {
                            resolve_override_or_format(spec.value_labels.as_deref(), idx, || {
                                format_bare_numeric_label(
                                    val,
                                    spec.value_fmt.as_ref(),
                                    NumericSignMode::Standard,
                                )
                            })
                        },
                        ctx,
                        label_style,
                    )?;
                    let placement = value_label_placement(val, baseline_val);
                    let placed_inside = match (spec.value_label_mode, drawn_bar) {
                        (ValueLabelMode::InsideCenter, Some(bar_aabb)) => {
                            try_emit_inside_bar_value_label(
                                ctx,
                                InsideBarValueLabel {
                                    vis_aabb: bar_aabb,
                                    own_rects,
                                    bar_color,
                                    weight: label_weight,
                                    placement: InsideBarLabelPlacement::Center,
                                    measured: &measured,
                                    occluders: &inside_occluders,
                                    target: target.clone(),
                                },
                                &mut label_boxes,
                                &mut label_hosts,
                            )?
                        }
                        (ValueLabelMode::InsideEnd, Some(bar_aabb)) => {
                            try_emit_inside_bar_value_label(
                                ctx,
                                InsideBarValueLabel {
                                    vis_aabb: bar_aabb,
                                    own_rects,
                                    bar_color,
                                    weight: label_weight,
                                    placement: InsideBarLabelPlacement::VerticalEnd(placement),
                                    measured: &measured,
                                    occluders: &inside_occluders,
                                    target: target.clone(),
                                },
                                &mut label_boxes,
                                &mut label_hosts,
                            )?
                        }
                        (
                            ValueLabelMode::None
                            | ValueLabelMode::Outside
                            | ValueLabelMode::InsideCenter
                            | ValueLabelMode::InsideEnd,
                            _,
                        ) => false,
                    };
                    if placed_inside {
                        inside_count += 1;
                    } else {
                        outside_count += 1;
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
                        label_hosts.push(PrimaryBarLabelHost::Relocatable(BarLabelHost {
                            bar_rect: BarHostRect::from_option(drawn_bar),
                            own_rects,
                            bar_color,
                            placement: BarLabelPlacement::Vertical {
                                placement,
                                x: bar_cx,
                            },
                            metrics: measured.block,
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
                                extra_offset_pt: label_extra_offset_pt,
                                y_field: "value_label.y",
                                measured,
                                target,
                            },
                            &mut label_boxes,
                        )?;
                    }
                }
            }

            if spec.value_label_mode.is_inside() && inside_count + outside_count > 0 {
                value_label_stats = Some(ChartValueLabelStats::new(inside_count, outside_count)?);
            }

            let collision_prefix = if spec.value_label_mode.is_enabled() {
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
                    bar_label_hosts: spec
                        .value_label_mode
                        .is_enabled()
                        .then_some(label_hosts.as_slice()),
                    ..PrimaryOverlayContext::default()
                },
            )
        },
    )?;
    output.scene.value_labels = value_label_stats;
    Ok(output)
}

fn build_legend_entries(
    spec: &TimelineBarsInput,
    highlight_by_category: &[Option<Rgba>],
    actual_color: Rgba,
    forecast_color: Rgba,
    theme: &ChartTheme,
) -> Vec<LegendEntry> {
    let swatch = match spec.style {
        BarStyle::Bar => LegendSwatch::Box,
        BarStyle::Lollipop => LegendSwatch::Marker {
            shape: ChartMarkerShape::Circle,
            stroke: Some(theme.marker_halo_color),
        },
    };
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
                swatch,
            });
        }
        if has_unhighlighted_forecast || spec.forecast_label.is_some() {
            entries.push(LegendEntry {
                label: spec
                    .forecast_label
                    .clone()
                    .unwrap_or_else(|| DEFAULT_FORECAST_LABEL.to_owned()),
                color: forecast_color,
                swatch,
            });
        }
    } else if let Some(actual_label) = &spec.actual_label {
        entries.push(LegendEntry {
            label: actual_label.clone(),
            color: actual_color,
            swatch,
        });
    }

    for group in &spec.highlights {
        if let Some(label) = &group.label {
            entries.push(LegendEntry {
                label: label.clone(),
                color: group.color,
                swatch,
            });
        }
    }

    entries
}
