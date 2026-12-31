//! Pure-Rust `stackedHorizontalBars` diverging positive/negative stacked horizontal bar chart preset.

use std::num::NonZeroUsize;

use crate::charts::bars::{
    BarSeriesInput, HorizontalBarAnchor, HorizontalBarLabel, HorizontalBarRect,
    HorizontalLabelPads, HorizontalLabelPlacement, HorizontalPlotBounds, InsideSegmentLabel,
    PremeasureHorizontalLabelEntry, PremeasuredSegmentLabels, STACKED_SEPARATOR_WIDTH_PT,
    StackSign, TOTAL_LABEL_WEIGHT, VALUE_LABEL_WEIGHT, ValueLabelHeadroom, accumulate_stacked_bars,
    box_legend_entries, compute_bar_label_headroom, emit_horizontal_bar_label,
    format_bare_numeric_label, premeasure_horizontal_bar_labels, premeasure_segment_labels,
    prepare_bar_series, resolve_bar_label, resolve_override_or_format, stacked_collision_prefix,
    try_emit_inside_segment_label, validate_optional_label_overrides,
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
use crate::charts::scales::{CompensatedSum, validate_categories};
use crate::charts::scene::{
    ChartClipState, ChartError, ChartOutput, ChartPrimitive, ChartSegmentLabelStats, ChartStroke,
    ChartViewport, pt_from_f64, pt_non_neg_from_f64,
};
use crate::charts::tag::{ChartGeometryAnchor, ChartPart, ChartTag, ChartTarget};
use crate::charts::theme::ChartTheme;
use crate::format::{NumericSignMode, ValueFormatSpec};
use crate::geometry::{Point, Pt};
use crate::spec::{Rgba, SegmentLabelMode, StrokeStyle};
use crate::text::{FontMeasurer, TextMeasureStyle};

/// Categorical band padding fraction (`bar_height = step * (1 - 0.34)`).
pub const STACKED_HORIZONTAL_BARS_BAND_PADDING: f64 = 0.34;

/// Bound, theme-token-free input for the `stackedHorizontalBars` chart preset.
#[derive(Debug, Clone, PartialEq)]
pub struct StackedHorizontalBarsInput {
    pub categories: Vec<String>,
    pub series: Vec<BarSeriesInput>,
    pub axis_label: Option<String>,
    pub value_fmt: Option<ValueFormatSpec>,
    pub x_lim: Option<(f64, f64)>,
    pub show_totals: bool,
    pub total_labels: Option<Vec<Option<String>>>,
    pub segment_labels: SegmentLabelMode,
    pub legend_loc: Option<ChartLegendLoc>,
    pub legend_ncol: Option<NonZeroUsize>,
    pub chrome: CartesianChrome,
    pub marks: Vec<ChartMark>,
}

#[derive(Debug, Clone, Copy)]
struct DrawnSegment {
    rect: Aabb,
    color: Rgba,
    did_label: bool,
}

fn total_label_placement(pos_sum: f64, neg_sum: f64) -> HorizontalLabelPlacement {
    if pos_sum == 0.0 && neg_sum < 0.0 {
        HorizontalLabelPlacement::Left
    } else {
        HorizontalLabelPlacement::Right
    }
}

/// Renders a horizontal zero-anchored `stackedHorizontalBars` chart at the resolved `viewport`.
pub fn render_stacked_horizontal_bars(
    spec: &StackedHorizontalBarsInput,
    viewport: ChartViewport,
    theme: &ChartTheme,
    fonts: &dyn FontMeasurer,
) -> Result<ChartOutput, ChartError> {
    validate_categories(&spec.categories)?;
    validate_marks(
        &spec.marks,
        spec.categories.len(),
        ChartOrientation::Horizontal,
        None,
    )?;

    let resolved_vp = theme.resolve_viewport(viewport)?;
    let prepared_series = prepare_bar_series(
        &spec.series,
        spec.categories.len(),
        theme,
        match spec.segment_labels {
            SegmentLabelMode::Fit => true,
            SegmentLabelMode::None => false,
        },
        "series value_labels require segment_labels = Fit",
    )?;
    validate_optional_label_overrides(
        "total_labels",
        "total_labels",
        spec.total_labels.as_deref(),
        spec.categories.len(),
        spec.show_totals,
        "total_labels cannot be set when show_totals is false",
    )?;

    let stacked = accumulate_stacked_bars(
        spec.categories.len(),
        prepared_series.iter().map(|s| s.values.as_slice()),
    )
    .map_err(|err| ChartError::InvalidInput {
        field: "series",
        message: format!(
            "series[{}].values[{}] causes cumulative {} sum overflow at category {}",
            err.series_idx,
            err.category_idx,
            err.sign.as_str(),
            err.category_idx
        ),
    })?;
    let domain_values = stacked.domain_values();

    let extra_domain_values = if spec.x_lim.is_some() {
        Vec::new()
    } else {
        let mut extra =
            compute_bar_label_headroom(&domain_values, ValueLabelHeadroom::Disabled, "series")?;
        extra.extend(collect_mark_domain_values(&spec.marks)?);
        extra
    };

    let HorizontalLabelPads {
        left_pad,
        right_pad,
        labels: premeasured_labels,
        demands: _,
        missing_glyphs: mut premeasured_missing_glyphs,
    } = if spec.show_totals {
        premeasure_horizontal_bar_labels(
            spec.x_lim,
            0.0,
            stacked.net_totals.len(),
            resolved_vp,
            theme,
            fonts,
            |_| {
                let value_fmt = spec.value_fmt.as_ref();
                let total_overrides = spec.total_labels.as_deref();
                stacked
                    .pos_sums
                    .iter()
                    .zip(&stacked.neg_sums)
                    .zip(&stacked.net_totals)
                    .enumerate()
                    .map(move |(c_idx, ((&pos_sum, &neg_sum), &net_total))| {
                        let placement = total_label_placement(pos_sum, neg_sum);
                        let anchor_val = match placement {
                            HorizontalLabelPlacement::Left => neg_sum,
                            HorizontalLabelPlacement::Right => pos_sum,
                        };
                        Ok(PremeasureHorizontalLabelEntry {
                            label: resolve_override_or_format(total_overrides, c_idx, || {
                                format_bare_numeric_label(
                                    net_total,
                                    value_fmt,
                                    NumericSignMode::Standard,
                                )
                            })?,
                            anchor_val,
                            placement,
                            weight: TOTAL_LABEL_WEIGHT,
                        })
                    })
            },
        )?
    } else {
        HorizontalLabelPads::default()
    };

    let premeasured_segments = match spec.segment_labels {
        SegmentLabelMode::None => PremeasuredSegmentLabels::default(),
        SegmentLabelMode::Fit => premeasure_segment_labels(
            spec.categories.len(),
            &prepared_series,
            spec.value_fmt.as_ref(),
            spec.x_lim,
            resolved_vp,
            theme,
            fonts,
        )?,
    };
    premeasured_missing_glyphs.extend(premeasured_segments.missing_glyphs.iter().copied());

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
        band_padding: STACKED_HORIZONTAL_BARS_BAND_PADDING,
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

    let mut segment_label_stats: Option<ChartSegmentLabelStats> = None;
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
            let x_zero = ctx
                .value_scale
                .map(0.0_f64.clamp(bounds.d_min, bounds.d_max))?;
            let x_zero_bar_anchor = HorizontalBarAnchor::BaselineX(x_zero);
            let x_zero_geom_anchor = ChartGeometryAnchor::BaselineX(x_zero);

            let bar_h = ctx.category_scale.band_width();
            let bar_h_f64 = f64::from(bar_h.get());
            let separator_stroke = ChartStroke {
                color: ctx.theme.marker_halo_color,
                width: pt_non_neg_from_f64("separator.width", STACKED_SEPARATOR_WIDTH_PT)?,
                style: StrokeStyle::Solid,
            };

            let family_refs: Vec<&str> =
                ctx.theme.font_families.iter().map(String::as_str).collect();
            let total_label_style = TextMeasureStyle {
                families: &family_refs,
                size: ctx.resolved_viewport.typography.value_size,
                weight: TOTAL_LABEL_WEIGHT,
                italic: false,
                letter_spacing: Pt::ZERO,
                tnum: true,
            };
            let segment_label_style = TextMeasureStyle {
                weight: VALUE_LABEL_WEIGHT,
                ..total_label_style
            };

            let segment_occluders = match spec.segment_labels {
                SegmentLabelMode::None => Vec::new(),
                SegmentLabelMode::Fit => {
                    let mut obs = collect_fixed_mark_marker_obstacles(ctx, &spec.marks)?;
                    if let Some(legend_card) = ctx.legend_card_box {
                        obs.push(Aabb::from_rect(legend_card));
                    }
                    obs
                }
            };

            let mut label_boxes = Vec::new();
            let mut label_hosts: Vec<PrimaryBarLabelHost> = Vec::new();
            let mut series_obstacles = SeriesObstacles::default();
            let mut seg_stats = ChartSegmentLabelStats::ZERO;

            for (c_idx, ((&pos_sum, &neg_sum), &net_total)) in stacked
                .pos_sums
                .iter()
                .zip(&stacked.neg_sums)
                .zip(&stacked.net_totals)
                .enumerate()
            {
                let bar_y =
                    ctx.category_scale
                        .start(c_idx)
                        .ok_or_else(|| ChartError::InvalidInput {
                            field: "categories",
                            message: format!("category index {c_idx} out of band scale bounds"),
                        })?;
                let bar_cy =
                    ctx.category_scale
                        .center(c_idx)
                        .ok_or_else(|| ChartError::InvalidInput {
                            field: "categories",
                            message: format!("category index {c_idx} out of band scale bounds"),
                        })?;
                let bar_bottom = pt_from_f64("separator.y1", f64::from(bar_y.get()) + bar_h_f64)?;

                let row_obs_start = series_obstacles.rects.len();
                let mut pos_cursor = CompensatedSum::default();
                let mut neg_cursor = CompensatedSum::default();
                let mut prev_pos_drawn_hi: Option<f64> = None;
                let mut prev_neg_drawn_lo: Option<f64> = None;
                let mut outermost_pos_drawn: Option<DrawnSegment> = None;
                let mut outermost_neg_drawn: Option<DrawnSegment> = None;
                let mut separator_values: Vec<f64> = Vec::new();

                for (s_idx, s) in prepared_series.iter().enumerate() {
                    let Some(&val) = s.values.get(c_idx) else {
                        continue;
                    };
                    if val == 0.0 {
                        continue;
                    }

                    let (seg_lo, seg_hi, sign) = if val > 0.0 {
                        let lo = pos_cursor.total();
                        let hi = pos_cursor.add(val).ok_or_else(|| ChartError::InvalidInput {
                            field: "series",
                            message: format!(
                                "series[{s_idx}].values[{c_idx}] causes cumulative positive sum overflow at category {c_idx}"
                            ),
                        })?;
                        (lo, hi.max(lo), StackSign::Positive)
                    } else {
                        let hi = neg_cursor.total();
                        let lo = neg_cursor.add(val).ok_or_else(|| ChartError::InvalidInput {
                            field: "series",
                            message: format!(
                                "series[{s_idx}].values[{c_idx}] causes cumulative negative sum overflow at category {c_idx}"
                            ),
                        })?;
                        (lo.min(hi), hi, StackSign::Negative)
                    };

                    if has_explicit_xlim && (seg_lo < bounds.d_min || seg_hi > bounds.d_max) {
                        ctx.clip_state = ChartClipState::Clipped;
                    }
                    let seg_obs_idx = series_obstacles.rects.len();
                    let seg_target = ChartTarget::StackedSegment {
                        category_index: c_idx,
                        series_index: s_idx,
                    };
                    let Some(drawn_rect) = bounds.emit_bar_rect(
                        ctx,
                        HorizontalBarRect {
                            y: bar_y,
                            height: bar_h,
                            lo: seg_lo,
                            hi: seg_hi,
                            color: s.color,
                            target: seg_target.clone(),
                            anchor: x_zero_bar_anchor,
                        },
                        &mut series_obstacles,
                    )?
                    else {
                        continue;
                    };

                    let did_label = match spec.segment_labels {
                        SegmentLabelMode::None => false,
                        SegmentLabelMode::Fit => {
                            let measured = resolve_bar_label(
                                premeasured_segments.get(c_idx, s_idx),
                                || {
                                    resolve_override_or_format(
                                        s.value_labels.as_deref(),
                                        c_idx,
                                        || {
                                            format_bare_numeric_label(
                                                val,
                                                spec.value_fmt.as_ref(),
                                                NumericSignMode::Standard,
                                            )
                                        },
                                    )
                                },
                                ctx,
                                &segment_label_style,
                            )?;
                            let emitted = try_emit_inside_segment_label(
                                ctx,
                                InsideSegmentLabel {
                                    vis_aabb: drawn_rect,
                                    seg_obs_idx,
                                    seg_color: s.color,
                                    measured,
                                    occluders: &segment_occluders,
                                    target: seg_target,
                                },
                                &mut label_boxes,
                                &mut label_hosts,
                            )?;
                            seg_stats.record(emitted);
                            emitted
                        }
                    };

                    let drawn = DrawnSegment {
                        rect: drawn_rect,
                        color: s.color,
                        did_label,
                    };
                    match sign {
                        StackSign::Positive => {
                            if let Some(prev_hi) = prev_pos_drawn_hi
                                && prev_hi > bounds.d_min
                                && prev_hi < bounds.d_max
                            {
                                separator_values.push(prev_hi);
                            }
                            prev_pos_drawn_hi = Some(seg_hi);
                            outermost_pos_drawn = Some(drawn);
                        }
                        StackSign::Negative => {
                            if let Some(prev_lo) = prev_neg_drawn_lo
                                && prev_lo > bounds.d_min
                                && prev_lo < bounds.d_max
                            {
                                separator_values.push(prev_lo);
                            }
                            prev_neg_drawn_lo = Some(seg_lo);
                            outermost_neg_drawn = Some(drawn);
                        }
                    }
                }

                let own_rects = BarObstacleSpan::new(row_obs_start, series_obstacles.rects.len());

                if prev_pos_drawn_hi.is_some()
                    && prev_neg_drawn_lo.is_some()
                    && 0.0 > bounds.d_min
                    && 0.0 < bounds.d_max
                {
                    separator_values.push(0.0);
                }
                separator_values.sort_by(f64::total_cmp);
                separator_values.dedup();
                let mut sep_primitives = Vec::with_capacity(separator_values.len());
                for sep_val in separator_values {
                    let sep_x = ctx.value_scale.map(sep_val)?;
                    sep_primitives.push(ChartPrimitive::Line {
                        start: Point { x: sep_x, y: bar_y },
                        end: Point {
                            x: sep_x,
                            y: bar_bottom,
                        },
                        stroke: separator_stroke,
                    });
                }
                ChartPrimitive::push_tagged(
                    &mut ctx.clipped_primitives,
                    ChartTag::target(
                        ChartTarget::StackCategory {
                            category_index: c_idx,
                        },
                        ChartPart::Stroke,
                        Some(x_zero_geom_anchor),
                    ),
                    sep_primitives,
                );

                if spec.show_totals {
                    let measured = resolve_bar_label(
                        premeasured_labels.get(c_idx),
                        || {
                            resolve_override_or_format(spec.total_labels.as_deref(), c_idx, || {
                                format_bare_numeric_label(
                                    net_total,
                                    spec.value_fmt.as_ref(),
                                    NumericSignMode::Standard,
                                )
                            })
                        },
                        ctx,
                        &total_label_style,
                    )?;
                    let placement = total_label_placement(pos_sum, neg_sum);
                    let (anchor_val, outer_seg) = match placement {
                        HorizontalLabelPlacement::Left => (neg_sum, outermost_neg_drawn),
                        HorizontalLabelPlacement::Right => (pos_sum, outermost_pos_drawn),
                    };
                    let (bar_rect, bar_color) = match outer_seg {
                        Some(seg) if seg.did_label => (BarHostRect::Occupied(seg.rect), seg.color),
                        Some(seg) => (BarHostRect::Available(seg.rect), seg.color),
                        None => (BarHostRect::Absent, ctx.theme.actual_color),
                    };
                    label_hosts.push(PrimaryBarLabelHost::Relocatable(BarLabelHost {
                        bar_rect,
                        own_rects,
                        bar_color,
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
                            anchor_val,
                            placement,
                            weight: TOTAL_LABEL_WEIGHT,
                            extra_offset_pt: 0.0,
                            x_field: "total_label.x",
                            measured,
                            target: ChartTarget::StackCategory {
                                category_index: c_idx,
                            },
                        },
                        &mut label_boxes,
                    )?;
                }
            }

            segment_label_stats = match spec.segment_labels {
                SegmentLabelMode::None => None,
                SegmentLabelMode::Fit => Some(seg_stats),
            };
            let collision_prefix = stacked_collision_prefix(spec.show_totals, spec.segment_labels);
            finalize_overlay_marks_and_collisions(
                ctx,
                &spec.marks,
                AxisLimitKind::from_explicit(spec.x_lim),
                collision_prefix,
                &mut label_boxes,
                &series_obstacles,
                PrimaryOverlayContext {
                    bar_label_hosts: (!label_hosts.is_empty()).then_some(label_hosts.as_slice()),
                    ..PrimaryOverlayContext::default()
                },
            )
        },
    )?;
    output.scene.segment_labels = segment_label_stats;
    Ok(output)
}
