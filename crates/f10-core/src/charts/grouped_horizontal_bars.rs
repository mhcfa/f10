//! Pure-Rust `groupedHorizontalBars` clustered horizontal bar chart preset.

use std::num::NonZeroUsize;

use crate::charts::bars::{
    BarSeriesInput, HorizontalBarAnchor, HorizontalBarLabel, HorizontalBarRect,
    HorizontalLabelPads, HorizontalPlotBounds, InsideBarFallbackProbe, InsideBarLabelPlacement,
    InsideBarProbeSide, InsideBarValueLabel, PremeasureHorizontalLabelEntry, PremeasureInsideEntry,
    VALUE_LABEL_WEIGHT, ValueLabelHeadroom, ValueLabelMode, box_legend_entries,
    compute_bar_label_headroom, compute_cluster_slot_layout, emit_horizontal_bar_label,
    format_bare_numeric_label, horizontal_label_placement, premeasure_horizontal_bar_labels,
    premeasure_inside_bar_labels, prepare_bar_series, resolve_bar_label,
    resolve_override_or_format, try_emit_inside_bar_value_label,
};
use crate::charts::cartesian::{
    CartesianChrome, CartesianFrameSpec, ChartLegendLoc, ChartOrientation, ValueDomainMode,
    ZeroBaselinePolicy, render_cartesian_frame_with_premeasured,
};
use crate::charts::marks::{
    Aabb, AxisLimitKind, BarHostRect, BarLabelHost, BarLabelPlacement, BarObstacleSpan, ChartMark,
    GrowthArrowPadOptions, GrowthArrowPrimaryLabels, PresetLegendDefault, PrimaryBarLabelHost,
    PrimaryOverlayContext, SeriesObstacles, apply_growth_arrow_frame_pads,
    collect_fixed_mark_marker_obstacles, collect_mark_domain_values,
    finalize_overlay_marks_and_collisions, resolve_chart_legend, validate_marks,
};
use crate::charts::scales::validate_categories;
use crate::charts::scene::{
    ChartClipState, ChartError, ChartOutput, ChartValueLabelStats, ChartViewport,
};
use crate::charts::tag::ChartTarget;
use crate::charts::theme::ChartTheme;
use crate::format::{NumericSignMode, ValueFormatSpec};
use crate::geometry::Pt;
use crate::text::{FontMeasurer, TextMeasureStyle};

/// Categorical band padding fraction (`band_height = step * (1 - 0.26)`).
pub const GROUPED_HORIZONTAL_BARS_BAND_PADDING: f64 = 0.26;

/// Sub-slot fill ratio per clustered bar (`bar_height = (band_height / series.len()) * 0.88`).
pub const GROUPED_HORIZONTAL_BARS_INNER_FILL_RATIO: f64 = 0.88;

/// Bound, theme-token-free input for the `groupedHorizontalBars` chart preset.
#[derive(Debug, Clone, PartialEq)]
pub struct GroupedHorizontalBarsInput {
    pub categories: Vec<String>,
    pub series: Vec<BarSeriesInput>,
    pub axis_label: Option<String>,
    pub value_fmt: Option<ValueFormatSpec>,
    pub x_lim: Option<(f64, f64)>,
    pub value_label_mode: ValueLabelMode,
    pub legend_loc: Option<ChartLegendLoc>,
    pub legend_ncol: Option<NonZeroUsize>,
    pub chrome: CartesianChrome,
    pub marks: Vec<ChartMark>,
}

/// Renders a horizontal zero-anchored clustered `groupedHorizontalBars` chart at the resolved `viewport`.
pub fn render_grouped_horizontal_bars(
    spec: &GroupedHorizontalBarsInput,
    viewport: ChartViewport,
    theme: &ChartTheme,
    fonts: &dyn FontMeasurer,
) -> Result<ChartOutput, ChartError> {
    validate_categories(&spec.categories)?;
    validate_marks(
        &spec.marks,
        spec.categories.len(),
        ChartOrientation::Horizontal,
        Some(spec.series.len()),
    )?;

    let resolved_vp = theme.resolve_viewport(viewport)?;
    let prepared_series = prepare_bar_series(
        &spec.series,
        spec.categories.len(),
        theme,
        spec.value_label_mode.is_enabled(),
        "series value_labels cannot be set when show_values is false",
    )?;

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

    let extra_domain_values = if spec.x_lim.is_some() {
        Vec::new()
    } else {
        let mut extra =
            compute_bar_label_headroom(&domain_values, ValueLabelHeadroom::Disabled, "series")?;
        extra.extend(collect_mark_domain_values(&spec.marks)?);
        extra
    };

    let (legend_entries, legend_loc) = resolve_chart_legend(
        box_legend_entries(&prepared_series),
        &spec.marks,
        spec.legend_loc,
        PresetLegendDefault::ShowWhenNonEmpty,
        theme,
    );

    let mut frame_spec = CartesianFrameSpec {
        orientation: ChartOrientation::Horizontal,
        categories: spec.categories.clone(),
        domain_values,
        extra_domain_values,
        domain_mode: ValueDomainMode::ZeroAnchored,
        explicit_lim: spec.x_lim,
        band_padding: GROUPED_HORIZONTAL_BARS_BAND_PADDING,
        axis_label: spec.axis_label.clone(),
        value_fmt: spec.value_fmt.clone(),
        secondary_axis: None,
        forecast_start: None,
        forecast_tick_color: None,
        category_tick_step: None,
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
            let mut missing_glyphs = Vec::new();
            apply_growth_arrow_frame_pads(
                &mut frame_spec,
                &spec.marks,
                GrowthArrowPadOptions {
                    primary_labels: GrowthArrowPrimaryLabels::ReservedOrAbsent,
                    clustered_series_count: Some(prepared_series.len()),
                },
                resolved_vp,
                theme,
                fonts,
                &mut missing_glyphs,
            )?;
            (Vec::new(), missing_glyphs)
        }
        ValueLabelMode::Outside => {
            let HorizontalLabelPads {
                left_pad,
                right_pad,
                labels,
                demands: _,
                mut missing_glyphs,
            } = premeasure_horizontal_bar_labels(
                spec.x_lim,
                0.0,
                total_values,
                resolved_vp,
                theme,
                fonts,
                |baseline_val| {
                    let value_fmt = spec.value_fmt.as_ref();
                    let series_ref = prepared_series.as_slice();
                    (0..category_count).flat_map(move |c_idx| {
                        series_ref.iter().filter_map(move |s| {
                            let &val = s.values.get(c_idx)?;
                            Some((|| {
                                Ok(PremeasureHorizontalLabelEntry {
                                    label: resolve_override_or_format(
                                        s.value_labels.as_deref(),
                                        c_idx,
                                        || {
                                            format_bare_numeric_label(
                                                val,
                                                value_fmt,
                                                NumericSignMode::Standard,
                                            )
                                        },
                                    )?,
                                    anchor_val: val,
                                    placement: horizontal_label_placement(val, baseline_val),
                                    weight: VALUE_LABEL_WEIGHT,
                                })
                            })())
                        })
                    })
                },
            )?;
            frame_spec.left_pad = left_pad;
            frame_spec.right_pad = right_pad;
            apply_growth_arrow_frame_pads(
                &mut frame_spec,
                &spec.marks,
                GrowthArrowPadOptions {
                    primary_labels: GrowthArrowPrimaryLabels::ReservedOrAbsent,
                    clustered_series_count: Some(prepared_series.len()),
                },
                resolved_vp,
                theme,
                fonts,
                &mut missing_glyphs,
            )?;
            (labels, missing_glyphs)
        }
        ValueLabelMode::InsideCenter | ValueLabelMode::InsideEnd => {
            let mut inside_pre = premeasure_inside_bar_labels(
                spec.x_lim,
                total_values,
                resolved_vp,
                theme,
                fonts,
                |baseline_val| {
                    let value_fmt = spec.value_fmt.as_ref();
                    let series_ref = prepared_series.as_slice();
                    (0..category_count).flat_map(move |c_idx| {
                        series_ref.iter().enumerate().filter_map(move |(s_idx, s)| {
                            let &val = s.values.get(c_idx)?;
                            Some((|| {
                                Ok(PremeasureInsideEntry {
                                    category_index: c_idx,
                                    series_index: Some(s_idx),
                                    span: (val != 0.0).then_some((val.min(0.0), val.max(0.0))),
                                    label: resolve_override_or_format(
                                        s.value_labels.as_deref(),
                                        c_idx,
                                        || {
                                            format_bare_numeric_label(
                                                val,
                                                value_fmt,
                                                NumericSignMode::Standard,
                                            )
                                        },
                                    )?,
                                    anchor_val: val,
                                    side: InsideBarProbeSide::Horizontal(
                                        horizontal_label_placement(val, baseline_val),
                                    ),
                                    weight: VALUE_LABEL_WEIGHT,
                                })
                            })())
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
                            clustered_inner_fill_ratio: Some((
                                prepared_series.len(),
                                GROUPED_HORIZONTAL_BARS_INNER_FILL_RATIO,
                            )),
                            bottom_tick_mark_len: 0.0,
                        },
                    ),
                    clustered_series_count: Some(prepared_series.len()),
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
            let bounds = HorizontalPlotBounds::from_context(ctx);
            let has_explicit_xlim = spec.x_lim.is_some();
            if has_explicit_xlim && (0.0 < bounds.d_min || 0.0 > bounds.d_max) {
                ctx.clip_state = ChartClipState::Clipped;
            }
            let baseline_val = 0.0_f64.clamp(bounds.d_min, bounds.d_max);
            let x_zero_anchor = HorizontalBarAnchor::BaselineX(ctx.value_scale.map(baseline_val)?);

            let series_count = prepared_series.len();
            let slot_layout = compute_cluster_slot_layout(
                ctx.category_scale.band_width(),
                series_count,
                GROUPED_HORIZONTAL_BARS_INNER_FILL_RATIO,
                "bar.height",
            )?;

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

                    if has_explicit_xlim && (val < bounds.d_min || val > bounds.d_max) {
                        ctx.clip_state = ChartClipState::Clipped;
                    }

                    let obs_start = series_obstacles.rects.len();
                    let target = ChartTarget::GroupedBar {
                        category_index: c_idx,
                        series_index: s_idx,
                    };
                    let drawn_bar = if val != 0.0 {
                        let bar_y = slot_layout.bar_start(band_start_f64, s_idx, "bar.y")?;
                        bounds.emit_bar_rect(
                            ctx,
                            HorizontalBarRect {
                                y: bar_y,
                                height: slot_layout.bar_size,
                                lo: val.min(0.0),
                                hi: val.max(0.0),
                                color: s.color,
                                target: target.clone(),
                                anchor: x_zero_anchor,
                            },
                            &mut series_obstacles,
                        )?
                    } else {
                        None
                    };
                    let own_rects = BarObstacleSpan::new(obs_start, series_obstacles.rects.len());

                    if spec.value_label_mode.is_enabled() {
                        let cache_idx = c_idx
                            .checked_mul(series_count)
                            .and_then(|base| base.checked_add(s_idx));
                        let measured = resolve_bar_label(
                            cache_idx.and_then(|i| premeasured_labels.get(i)),
                            || {
                                resolve_override_or_format(s.value_labels.as_deref(), c_idx, || {
                                    format_bare_numeric_label(
                                        val,
                                        spec.value_fmt.as_ref(),
                                        NumericSignMode::Standard,
                                    )
                                })
                            },
                            ctx,
                            &value_label_style,
                        )?;
                        let placement = horizontal_label_placement(val, baseline_val);
                        let placed_inside = match (spec.value_label_mode, drawn_bar) {
                            (ValueLabelMode::InsideCenter, Some(bar_aabb)) => {
                                try_emit_inside_bar_value_label(
                                    ctx,
                                    InsideBarValueLabel {
                                        vis_aabb: bar_aabb,
                                        own_rects,
                                        bar_color: s.color,
                                        weight: VALUE_LABEL_WEIGHT,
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
                                        bar_color: s.color,
                                        weight: VALUE_LABEL_WEIGHT,
                                        placement: InsideBarLabelPlacement::HorizontalEnd(
                                            placement,
                                        ),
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
                            let bar_cy =
                                slot_layout.bar_center(band_start_f64, s_idx, "value_label.y")?;
                            label_hosts.push(PrimaryBarLabelHost::Relocatable(BarLabelHost {
                                bar_rect: BarHostRect::from_option(drawn_bar),
                                own_rects,
                                bar_color: s.color,
                                placement: BarLabelPlacement::Horizontal {
                                    placement,
                                    y: bar_cy,
                                    inner_obstacle_x: None,
                                },
                                metrics: measured.block,
                                color: ctx.theme.label_color,
                            }));
                            emit_horizontal_bar_label(
                                ctx,
                                HorizontalBarLabel {
                                    y: bar_cy,
                                    anchor_val: val,
                                    placement,
                                    weight: VALUE_LABEL_WEIGHT,
                                    extra_offset_pt: 0.0,
                                    x_field: "value_label.x",
                                    measured,
                                    target,
                                },
                                &mut label_boxes,
                            )?;
                        }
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
                AxisLimitKind::from_explicit(spec.x_lim),
                collision_prefix,
                &mut label_boxes,
                &series_obstacles,
                PrimaryOverlayContext {
                    bar_label_hosts: spec
                        .value_label_mode
                        .is_enabled()
                        .then_some(label_hosts.as_slice()),
                    cluster_layout: Some(slot_layout),
                    ..PrimaryOverlayContext::default()
                },
            )
        },
    )?;
    output.scene.value_labels = value_label_stats;
    Ok(output)
}
