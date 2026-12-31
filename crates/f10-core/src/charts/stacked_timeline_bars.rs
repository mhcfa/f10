//! Pure-Rust `stackedTimelineBars` diverging positive/negative stacked bar chart preset.

use std::num::NonZeroUsize;

use crate::charts::bars::{
    BarSeriesInput, InsideSegmentLabel, PremeasureLabelEntry, PremeasuredSegmentLabels,
    PreparedBarSeries, STACKED_SEPARATOR_WIDTH_PT, StackSign, TOTAL_LABEL_WEIGHT,
    VALUE_LABEL_WEIGHT, ValueLabelHeadroom, VerticalBarLabel, VerticalBarRect, VerticalLabelPads,
    VerticalLabelPlacement, VerticalPlotBounds, VerticalPremeasureArgs, accumulate_stacked_bars,
    apply_vertical_bar_frame_pads, box_legend_entries, compute_bar_label_headroom,
    emit_vertical_bar_label, format_bare_numeric_label, has_multiline_override,
    is_valid_explicit_lim, premeasure_segment_labels, premeasure_vertical_bar_labels,
    prepare_bar_series, resolve_bar_label, resolve_override_or_format, stacked_collision_prefix,
    try_emit_inside_segment_label, validate_optional_label_overrides,
};
use crate::charts::cartesian::{
    CartesianChrome, CartesianFrameSpec, ChartLegendLoc, ChartOrientation, ValueDomainMode,
    ZeroBaselinePolicy, render_cartesian_frame_with_premeasured, tick_mark_len_for_viewport,
    validate_forecast_start,
};
use crate::charts::marks::{
    Aabb, AxisLimitKind, BarHostRect, BarLabelHost, BarLabelPlacement, BarObstacleSpan, ChartMark,
    PlotCanvas, PresetLegendDefault, PrimaryBarLabelHost, PrimaryOverlayContext, SeriesObstacles,
    collect_fixed_mark_marker_obstacles, collect_mark_domain_values, extract_secondary_axis_spec,
    finalize_overlay_marks_and_collisions, has_secondary_line_overlay, resolve_chart_legend,
    validate_marks,
};
use crate::charts::multi_scenario_lines::{
    END_LABEL_WEIGHT, RightEdgeEndLabelItem, RightEdgeLabelParams, RightEdgeTieBreak,
    emit_right_edge_end_labels, end_label_gap_pt, end_label_min_gap_pt,
};
use crate::charts::scales::{CompensatedSum, validate_categories};
use crate::charts::scene::{
    ChartClipState, ChartEndLabelStats, ChartError, ChartNumericText, ChartOutput, ChartPrimitive,
    ChartSegmentLabelStats, ChartStroke, ChartViewport, ResolvedChartLabelText, TextBoxMetrics,
    cap_center_offsets, pt_from_f64, pt_non_neg_from_f64,
};
use crate::charts::tag::{ChartGeometryAnchor, ChartPart, ChartTag, ChartTarget};
use crate::charts::theme::{ChartTheme, ResolvedChartViewport};
use crate::format::{NumericSignMode, ValueFormatSpec};
use crate::geometry::{Point, Pt};
use crate::spec::{EndLabelMode, Rgba, SegmentLabelMode, SeriesEmphasis, StrokeStyle};
use crate::text::{FontMeasurer, MissingGlyph, TextMeasureStyle};

/// Categorical band padding fraction (`bar_width = step * (1 - 0.34)`).
pub const STACKED_TIMELINE_BARS_BAND_PADDING: f64 = 0.34;

/// Bound, theme-token-free input for the `stackedTimelineBars` chart preset.
#[derive(Debug, Clone, PartialEq)]
pub struct StackedTimelineBarsInput {
    pub categories: Vec<String>,
    pub series: Vec<BarSeriesInput>,
    pub forecast_start: Option<usize>,
    pub axis_label: Option<String>,
    pub value_fmt: Option<ValueFormatSpec>,
    pub y_lim: Option<(f64, f64)>,
    pub show_totals: bool,
    pub total_labels: Option<Vec<Option<String>>>,
    pub segment_labels: SegmentLabelMode,
    pub end_labels: EndLabelMode,
    pub category_tick_step: Option<NonZeroUsize>,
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

#[derive(Debug, Clone, Copy)]
struct VisibleLastCategorySegment {
    series_idx: usize,
    val: f64,
    drawn_rect: Aabb,
}

fn total_label_placement(pos_sum: f64, neg_sum: f64) -> VerticalLabelPlacement {
    if pos_sum == 0.0 && neg_sum < 0.0 {
        VerticalLabelPlacement::Below
    } else {
        VerticalLabelPlacement::Above
    }
}

struct PreparedStackedEndLabel {
    label: ResolvedChartLabelText,
    metrics: TextBoxMetrics,
    top_offset: f64,
    bottom_offset: f64,
}

struct PremeasuredStackedEndLabels {
    labels: Vec<Option<PreparedStackedEndLabel>>,
    missing_glyphs: Vec<MissingGlyph>,
    end_label_gap: f64,
    right_pad: Pt,
    top_pad: Pt,
    max_right_top_offset: f64,
    max_right_bot_offset: f64,
}

fn premeasure_stacked_end_labels(
    spec: &StackedTimelineBarsInput,
    series: &[PreparedBarSeries],
    last_cat_idx: usize,
    resolved_vp: ResolvedChartViewport,
    theme: &ChartTheme,
    fonts: &dyn FontMeasurer,
) -> Result<PremeasuredStackedEndLabels, ChartError> {
    let end_labels = spec.end_labels;
    let value_fmt = spec.value_fmt.as_ref();
    let y_lim = spec.y_lim;
    let end_label_gap = end_label_gap_pt(resolved_vp.is_compact);
    if end_labels == EndLabelMode::None || y_lim.is_some_and(|lim| !is_valid_explicit_lim(lim)) {
        return Ok(PremeasuredStackedEndLabels {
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
    let mut any_end_label = false;
    let mut pos_cursor = CompensatedSum::default();
    let mut neg_cursor = CompensatedSum::default();

    for (s_idx, s) in series.iter().enumerate() {
        let last_val = s.values.get(last_cat_idx).copied().unwrap_or(0.0);
        if last_val == 0.0 {
            labels.push(None);
            continue;
        }
        let (seg_lo, seg_hi) = if last_val > 0.0 {
            let lo = pos_cursor.total();
            let hi = pos_cursor.add(last_val).ok_or_else(|| ChartError::InvalidInput {
                field: "series",
                message: format!(
                    "series[{s_idx}].values[{last_cat_idx}] causes cumulative positive sum overflow at category {last_cat_idx}"
                ),
            })?;
            (lo, hi.max(lo))
        } else {
            let hi = neg_cursor.total();
            let lo = neg_cursor.add(last_val).ok_or_else(|| ChartError::InvalidInput {
                field: "series",
                message: format!(
                    "series[{s_idx}].values[{last_cat_idx}] causes cumulative negative sum overflow at category {last_cat_idx}"
                ),
            })?;
            (lo.min(hi), hi)
        };
        if seg_hi <= seg_lo {
            labels.push(None);
            continue;
        }
        if let Some((d_min, d_max)) = y_lim
            && (seg_hi <= d_min || seg_lo >= d_max)
        {
            labels.push(None);
            continue;
        }
        let label = match end_labels {
            EndLabelMode::None => {
                labels.push(None);
                continue;
            }
            EndLabelMode::Name => ResolvedChartLabelText::plain(s.name.clone()),
            EndLabelMode::NameAndValue => {
                ResolvedChartLabelText::from_numeric(ChartNumericText::single(
                    format!("{} ", s.name),
                    last_val,
                    value_fmt.cloned(),
                    NumericSignMode::Standard,
                    String::new(),
                )?)?
            }
        };
        let measured = fonts.measure_text(&label.text, &end_label_style);
        missing_glyphs.extend(measured.missing_glyphs.iter().copied());
        let metrics = TextBoxMetrics::from_measured(&measured);
        let (top_offset, bottom_offset) = cap_center_offsets(metrics);
        any_end_label = true;
        max_right_label_w = max_right_label_w.max(f64::from(metrics.width.get()));
        max_right_top_offset = max_right_top_offset.max(top_offset);
        max_right_bot_offset = max_right_bot_offset.max(bottom_offset);
        labels.push(Some(PreparedStackedEndLabel {
            label,
            metrics,
            top_offset,
            bottom_offset,
        }));
    }

    let right_pad = if any_end_label {
        pt_non_neg_from_f64("right_pad", end_label_gap + max_right_label_w)?
    } else {
        Pt::ZERO
    };
    let top_pad = if any_end_label {
        pt_non_neg_from_f64("top_pad", max_right_top_offset)?
    } else {
        Pt::ZERO
    };

    Ok(PremeasuredStackedEndLabels {
        labels,
        missing_glyphs,
        end_label_gap,
        right_pad,
        top_pad,
        max_right_top_offset,
        max_right_bot_offset,
    })
}

/// Renders a vertical zero-anchored `stackedTimelineBars` chart at the resolved `viewport`.
pub fn render_stacked_timeline_bars(
    spec: &StackedTimelineBarsInput,
    viewport: ChartViewport,
    theme: &ChartTheme,
    fonts: &dyn FontMeasurer,
) -> Result<ChartOutput, ChartError> {
    validate_categories(&spec.categories)?;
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

    let (extra_domain_values, mark_domain_values) = if spec.y_lim.is_some() {
        (Vec::new(), Vec::new())
    } else {
        let headroom = if spec.show_totals {
            ValueLabelHeadroom::Enabled
        } else {
            ValueLabelHeadroom::Disabled
        };
        let mut extra = compute_bar_label_headroom(&domain_values, headroom, "series")?;
        let mark_vals = collect_mark_domain_values(&spec.marks)?;
        extra.extend_from_slice(&mark_vals);
        (extra, mark_vals)
    };

    let bottom_tick_mark_len = tick_mark_len_for_viewport(resolved_vp, spec.chrome.tick_marks);
    let mut label_pads = if spec.show_totals {
        premeasure_vertical_bar_labels(
            &VerticalPremeasureArgs {
                y_lim: spec.y_lim,
                auto_domain_values: &domain_values,
                mark_domain_values: &mark_domain_values,
                bottom_tick_mark_len,
                anchor_pad_pt: 0.0,
                has_multiline_overrides: has_multiline_override(spec.total_labels.as_deref()),
                capacity: stacked.net_totals.len(),
                resolved_vp,
                theme,
                fonts,
            },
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
                            VerticalLabelPlacement::Below => neg_sum,
                            VerticalLabelPlacement::Above => pos_sum,
                        };
                        Ok(PremeasureLabelEntry {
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
        VerticalLabelPads::default()
    };

    let premeasured_segments = match spec.segment_labels {
        SegmentLabelMode::None => PremeasuredSegmentLabels::default(),
        SegmentLabelMode::Fit => premeasure_segment_labels(
            spec.categories.len(),
            &prepared_series,
            spec.value_fmt.as_ref(),
            spec.y_lim,
            resolved_vp,
            theme,
            fonts,
        )?,
    };
    label_pads
        .missing_glyphs
        .extend(premeasured_segments.missing_glyphs.iter().copied());

    let last_cat_idx = spec.categories.len() - 1;
    let premeasured_end_labels = premeasure_stacked_end_labels(
        spec,
        &prepared_series,
        last_cat_idx,
        resolved_vp,
        theme,
        fonts,
    )?;
    label_pads
        .missing_glyphs
        .extend(premeasured_end_labels.missing_glyphs.iter().copied());

    let all_end_labeled = !premeasured_end_labels.labels.is_empty()
        && premeasured_end_labels.labels.iter().all(Option::is_some);
    let legend_default = if all_end_labeled {
        PresetLegendDefault::SuppressByDefault
    } else {
        PresetLegendDefault::ShowWhenNonEmpty
    };
    let (legend_entries, legend_loc) = resolve_chart_legend(
        box_legend_entries(&prepared_series),
        &spec.marks,
        spec.legend_loc,
        legend_default,
        theme,
    );

    let secondary_axis = extract_secondary_axis_spec(&spec.marks, theme)?;
    let mut frame_spec = CartesianFrameSpec {
        orientation: ChartOrientation::Vertical,
        categories: spec.categories.clone(),
        domain_values,
        extra_domain_values,
        domain_mode: ValueDomainMode::ZeroAnchored,
        explicit_lim: spec.y_lim,
        band_padding: STACKED_TIMELINE_BARS_BAND_PADDING,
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
        top_pad: label_pads.top_pad,
        bottom_pad: label_pads.bottom_pad,
        right_pad: premeasured_end_labels.right_pad,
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
    frame_spec.top_pad = frame_spec.top_pad.max(premeasured_end_labels.top_pad);
    let premeasured_labels = label_pads.labels;
    let premeasured_missing_glyphs = label_pads.missing_glyphs;

    let end_label_tnum = match spec.end_labels {
        EndLabelMode::NameAndValue => true,
        EndLabelMode::Name | EndLabelMode::None => false,
    };
    let min_end_label_gap = end_label_min_gap_pt(resolved_vp.is_compact);
    let mut segment_label_stats: Option<ChartSegmentLabelStats> = None;
    let mut end_label_stats: Option<ChartEndLabelStats> = None;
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
            let y_zero_anchor = ChartGeometryAnchor::BaselineY(
                ctx.value_scale
                    .map(0.0_f64.clamp(bounds.d_min, bounds.d_max))?,
            );

            let bar_w = ctx.category_scale.band_width();
            let bar_w_f64 = f64::from(bar_w.get());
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
            let mut last_bar_right: Option<f64> = None;
            let mut last_cat_segments: Vec<VisibleLastCategorySegment> = Vec::new();

            for (c_idx, ((&pos_sum, &neg_sum), &net_total)) in stacked
                .pos_sums
                .iter()
                .zip(&stacked.neg_sums)
                .zip(&stacked.net_totals)
                .enumerate()
            {
                let bar_x =
                    ctx.category_scale
                        .start(c_idx)
                        .ok_or_else(|| ChartError::InvalidInput {
                            field: "categories",
                            message: format!("category index {c_idx} out of band scale bounds"),
                        })?;
                let bar_cx =
                    ctx.category_scale
                        .center(c_idx)
                        .ok_or_else(|| ChartError::InvalidInput {
                            field: "categories",
                            message: format!("category index {c_idx} out of band scale bounds"),
                        })?;
                let bar_right = pt_from_f64("separator.x1", f64::from(bar_x.get()) + bar_w_f64)?;
                if c_idx == last_cat_idx {
                    last_bar_right = Some(f64::from(bar_x.get()) + bar_w_f64);
                }

                let col_obs_start = series_obstacles.rects.len();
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

                    if has_explicit_ylim && (seg_lo < bounds.d_min || seg_hi > bounds.d_max) {
                        ctx.clip_state = ChartClipState::Clipped;
                    }
                    let seg_obs_idx = series_obstacles.rects.len();
                    let seg_target = ChartTarget::StackedSegment {
                        category_index: c_idx,
                        series_index: s_idx,
                    };
                    let Some(drawn_rect) = bounds.emit_bar_rect(
                        ctx,
                        VerticalBarRect {
                            x: bar_x,
                            width: bar_w,
                            lo: seg_lo,
                            hi: seg_hi,
                            color: s.color,
                            target: seg_target.clone(),
                            anchor: y_zero_anchor,
                        },
                        &mut series_obstacles,
                    )?
                    else {
                        continue;
                    };

                    if c_idx == last_cat_idx {
                        last_cat_segments.push(VisibleLastCategorySegment {
                            series_idx: s_idx,
                            val,
                            drawn_rect,
                        });
                    }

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

                let own_rects = BarObstacleSpan::new(col_obs_start, series_obstacles.rects.len());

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
                    let sep_y = ctx.value_scale.map(sep_val)?;
                    sep_primitives.push(ChartPrimitive::Line {
                        start: Point { x: bar_x, y: sep_y },
                        end: Point {
                            x: bar_right,
                            y: sep_y,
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
                        Some(y_zero_anchor),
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
                        VerticalLabelPlacement::Below => (neg_sum, outermost_neg_drawn),
                        VerticalLabelPlacement::Above => (pos_sum, outermost_pos_drawn),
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
                        placement: BarLabelPlacement::Vertical {
                            placement,
                            x: bar_cx,
                        },
                        metrics: measured.block,
                        color: ctx.theme.label_color,
                    }));
                    emit_vertical_bar_label(
                        ctx,
                        VerticalBarLabel {
                            x: bar_cx,
                            anchor_val,
                            placement,
                            weight: TOTAL_LABEL_WEIGHT,
                            color: ctx.theme.label_color,
                            extra_offset_pt: 0.0,
                            y_field: "total_label.y",
                            measured,
                            target: ChartTarget::StackCategory {
                                category_index: c_idx,
                            },
                        },
                        &mut label_boxes,
                    )?;
                }
            }

            if spec.end_labels != EndLabelMode::None
                && let Some(anchor_x_f64) = last_bar_right
                && !last_cat_segments.is_empty()
            {
                let mut right_edge_items = Vec::with_capacity(last_cat_segments.len());
                for &seg in &last_cat_segments {
                    let Some(label) = premeasured_end_labels
                        .labels
                        .get(seg.series_idx)
                        .and_then(Option::as_ref)
                    else {
                        continue;
                    };
                    let target_y = 0.5 * (seg.drawn_rect.top + seg.drawn_rect.bottom);
                    let tie_key = if seg.val > 0.0 {
                        -(seg.series_idx as isize) - 1
                    } else {
                        (seg.series_idx as isize) + 1
                    };
                    let color = prepared_series
                        .get(seg.series_idx)
                        .map_or(ctx.theme.label_color, |s| s.color);
                    right_edge_items.push(RightEdgeEndLabelItem {
                        series_idx: seg.series_idx,
                        target: ChartTarget::StackedSegment {
                            category_index: last_cat_idx,
                            series_index: seg.series_idx,
                        },
                        tie_key,
                        text: &label.label.text,
                        #[cfg(any(feature = "raster", test))]
                        numeric: label.label.numeric.as_ref(),
                        color,
                        emphasis: SeriesEmphasis::Secondary,
                        metrics: label.metrics,
                        top_offset: label.top_offset,
                        bottom_offset: label.bottom_offset,
                        target_y,
                        marker_clearance_pt: 0.0,
                    });
                }
                let before_len = label_boxes.len();
                let mut canvas = PlotCanvas::from_cartesian(ctx);
                end_label_stats = emit_right_edge_end_labels(
                    &mut canvas,
                    &mut right_edge_items,
                    RightEdgeLabelParams {
                        anchor_x_f64,
                        end_label_gap: premeasured_end_labels.end_label_gap,
                        min_gap: min_end_label_gap,
                        max_right_top_offset: premeasured_end_labels.max_right_top_offset,
                        max_right_bot_offset: premeasured_end_labels.max_right_bot_offset,
                        end_label_tnum,
                        tie_break: RightEdgeTieBreak::Custom,
                    },
                    &mut label_boxes,
                )?;
                for _ in before_len..label_boxes.len() {
                    label_hosts.push(PrimaryBarLabelHost::FixedInside {
                        own_rects: BarObstacleSpan::default(),
                    });
                }
            }

            segment_label_stats = match spec.segment_labels {
                SegmentLabelMode::None => None,
                SegmentLabelMode::Fit => Some(seg_stats),
            };
            let collision_prefix = if spec.end_labels != EndLabelMode::None {
                "chart labels overlap"
            } else {
                stacked_collision_prefix(spec.show_totals, spec.segment_labels)
            };
            finalize_overlay_marks_and_collisions(
                ctx,
                &spec.marks,
                AxisLimitKind::from_explicit(spec.y_lim),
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
    output.scene.end_labels = end_label_stats;
    Ok(output)
}
