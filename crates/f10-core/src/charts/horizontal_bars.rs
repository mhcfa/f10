//! Pure-Rust `horizontalBars` single-series horizontal bar chart preset.

use std::num::NonZeroUsize;

use crate::charts::bars::{
    DOT_STROKE_WIDTH_PT, HorizontalBarAnchor, HorizontalBarLabel, HorizontalBarRect,
    HorizontalLabelPads, HorizontalPlotBounds, InsideBarFallbackProbe, InsideBarLabelPlacement,
    InsideBarProbeSide, InsideBarValueLabel, PremeasureHorizontalLabelEntry, PremeasureInsideEntry,
    TOTAL_LABEL_WEIGHT, VALUE_LABEL_WEIGHT, ValueLabelHeadroom, ValueLabelMode,
    compute_bar_label_headroom, emit_horizontal_bar_label, format_bare_numeric_label,
    horizontal_label_placement, max_stem_dot_outer_radius_pt, premeasure_horizontal_bar_labels,
    premeasure_inside_bar_labels, prepare_single_series_values, resolve_bar_label,
    resolve_override_or_format, resolve_stem_dot_radius, stem_width_pt,
    try_emit_inside_bar_value_label, validate_bar_style_value_label_mode,
    validate_optional_label_overrides,
};
use crate::charts::cartesian::{
    CartesianChrome, CartesianFrameSpec, ChartLegendLoc, ChartOrientation, LegendEntry,
    LegendSwatch, ValueDomainMode, ZeroBaselinePolicy, render_cartesian_frame_with_premeasured,
    validate_optional_category_index,
};
use crate::charts::marks::{
    Aabb, AxisLimitKind, BarHostRect, BarLabelHost, BarLabelPlacement, BarObstacleSpan, ChartMark,
    GrowthArrowPadOptions, GrowthArrowPrimaryLabels, PresetLegendDefault, PrimaryBarLabelHost,
    PrimaryOverlayContext, Segment2D, SeriesObstacles, apply_growth_arrow_frame_pads,
    collect_fixed_mark_marker_obstacles, collect_mark_domain_values,
    finalize_overlay_marks_and_collisions, resolve_chart_legend, validate_marks,
};
use crate::charts::scales::{validate_categories, validate_optional_chart_text};
use crate::charts::scene::{
    ChartClipState, ChartError, ChartMarkerShape, ChartOutput, ChartPrimitive, ChartStroke,
    ChartValueLabelStats, ChartViewport, pt_non_neg_from_f64,
};
use crate::charts::tag::{ChartGeometryAnchor, ChartPart, ChartTag, ChartTarget};
use crate::charts::theme::ChartTheme;
use crate::format::{NumericSignMode, ValueFormatSpec};
use crate::geometry::{Point, Pt};
use crate::spec::{BarColorMode, BarStyle, Rgba, StrokeStyle};
use crate::text::{FontMeasurer, TextMeasureStyle};

/// Categorical band padding fraction (`bar_height = step * (1 - 0.34)`).
pub const HORIZONTAL_BARS_BAND_PADDING: f64 = 0.34;

/// Bound, theme-token-free input for the `horizontalBars` chart preset.
#[derive(Debug, Clone, PartialEq)]
pub struct HorizontalBarsInput {
    pub categories: Vec<String>,
    pub values: Vec<f64>,
    pub style: BarStyle,
    pub color_mode: BarColorMode,
    pub highlight_index: Option<usize>,
    pub bar_color: Option<Rgba>,
    pub positive_color: Option<Rgba>,
    pub negative_color: Option<Rgba>,
    pub highlight_color: Option<Rgba>,
    pub bar_label: Option<String>,
    pub positive_label: Option<String>,
    pub negative_label: Option<String>,
    pub highlight_label: Option<String>,
    pub axis_label: Option<String>,
    pub value_fmt: Option<ValueFormatSpec>,
    pub x_lim: Option<(f64, f64)>,
    pub value_label_mode: ValueLabelMode,
    pub value_labels: Option<Vec<Option<String>>>,
    pub legend_loc: Option<ChartLegendLoc>,
    pub legend_ncol: Option<NonZeroUsize>,
    pub chrome: CartesianChrome,
    pub marks: Vec<ChartMark>,
}

#[derive(Debug, Clone, Copy)]
enum ResolvedBarColors {
    Uniform {
        bar_color: Rgba,
        highlight_color: Rgba,
    },
    BySign {
        positive_color: Rgba,
        negative_color: Rgba,
        zero_color: Rgba,
        highlight_color: Rgba,
    },
}

impl ResolvedBarColors {
    fn for_bar(self, val: f64, is_highlighted: bool) -> Rgba {
        match self {
            Self::Uniform {
                bar_color,
                highlight_color,
            } => {
                if is_highlighted {
                    highlight_color
                } else {
                    bar_color
                }
            }
            Self::BySign {
                positive_color,
                negative_color,
                zero_color,
                highlight_color,
            } => {
                if is_highlighted {
                    highlight_color
                } else if val < 0.0 {
                    negative_color
                } else if val == 0.0 {
                    zero_color
                } else {
                    positive_color
                }
            }
        }
    }
}

fn validate_color_mode_fields(spec: &HorizontalBarsInput) -> Result<(), ChartError> {
    match spec.color_mode {
        BarColorMode::Uniform => {
            if spec.positive_color.is_some() {
                return Err(ChartError::InvalidInput {
                    field: "positive_color",
                    message: "positive_color requires color_mode = BySign".to_owned(),
                });
            }
            if spec.negative_color.is_some() {
                return Err(ChartError::InvalidInput {
                    field: "negative_color",
                    message: "negative_color requires color_mode = BySign".to_owned(),
                });
            }
            if spec.positive_label.is_some() {
                return Err(ChartError::InvalidInput {
                    field: "positive_label",
                    message: "positive_label requires color_mode = BySign".to_owned(),
                });
            }
            if spec.negative_label.is_some() {
                return Err(ChartError::InvalidInput {
                    field: "negative_label",
                    message: "negative_label requires color_mode = BySign".to_owned(),
                });
            }
        }
        BarColorMode::BySign => {
            if spec.bar_color.is_some() {
                return Err(ChartError::InvalidInput {
                    field: "bar_color",
                    message: "bar_color cannot be used with color_mode = BySign".to_owned(),
                });
            }
            if spec.bar_label.is_some() {
                return Err(ChartError::InvalidInput {
                    field: "bar_label",
                    message: "bar_label cannot be used with color_mode = BySign".to_owned(),
                });
            }
        }
    }
    Ok(())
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
    validate_color_mode_fields(spec)?;
    validate_optional_chart_text("bar_label", spec.bar_label.as_deref())?;
    validate_optional_chart_text("positive_label", spec.positive_label.as_deref())?;
    validate_optional_chart_text("negative_label", spec.negative_label.as_deref())?;
    validate_optional_chart_text("highlight_label", spec.highlight_label.as_deref())?;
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
        ChartOrientation::Horizontal,
        None,
    )?;

    let headroom = match spec.style {
        BarStyle::Bar => ValueLabelHeadroom::Disabled,
        BarStyle::Lollipop => ValueLabelHeadroom::Enabled,
    };
    let extra_domain_values = if spec.x_lim.is_some() {
        Vec::new()
    } else {
        let mut extra = compute_bar_label_headroom(&normalized_values, headroom, "values")?;
        extra.extend(collect_mark_domain_values(&spec.marks)?);
        extra
    };

    let resolved_vp = theme.resolve_viewport(viewport)?;

    let resolved_colors = match spec.color_mode {
        BarColorMode::Uniform => {
            let bar_color = match spec.highlight_index {
                Some(_) => spec.bar_color.unwrap_or(theme.muted_bar_color),
                None => spec.bar_color.unwrap_or(theme.actual_color),
            };
            let highlight_color = spec.highlight_color.unwrap_or(theme.actual_color);
            ResolvedBarColors::Uniform {
                bar_color,
                highlight_color,
            }
        }
        BarColorMode::BySign => {
            let positive_color = spec.positive_color.unwrap_or(theme.positive_color);
            let negative_color = spec.negative_color.unwrap_or(theme.negative_color);
            let highlight_color = spec.highlight_color.unwrap_or_else(|| {
                let hl_val = spec
                    .highlight_index
                    .and_then(|idx| normalized_values.get(idx).copied())
                    .unwrap_or(0.0);
                if hl_val < 0.0 {
                    negative_color
                } else {
                    positive_color
                }
            });
            ResolvedBarColors::BySign {
                positive_color,
                negative_color,
                zero_color: theme.muted_bar_color,
                highlight_color,
            }
        }
    };
    let preset_legend_entries =
        build_legend_entries(spec, &normalized_values, resolved_colors, theme);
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
                    clustered_series_count: None,
                },
                resolved_vp,
                theme,
                fonts,
                &mut missing_glyphs,
            )?;
            (Vec::new(), missing_glyphs)
        }
        ValueLabelMode::Outside => {
            let anchor_pad_pt = match spec.style {
                BarStyle::Bar => 0.0,
                BarStyle::Lollipop => max_stem_dot_outer_radius_pt(resolved_vp.is_compact),
            };
            let HorizontalLabelPads {
                left_pad,
                right_pad,
                labels,
                demands,
                mut missing_glyphs,
            } = premeasure_horizontal_bar_labels(
                spec.x_lim,
                anchor_pad_pt,
                normalized_values.len(),
                resolved_vp,
                theme,
                fonts,
                |baseline_val| {
                    let value_fmt = spec.value_fmt.as_ref();
                    let overrides = spec.value_labels.as_deref();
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
                                label: resolve_override_or_format(overrides, idx, || {
                                    format_bare_numeric_label(
                                        val,
                                        value_fmt,
                                        NumericSignMode::Standard,
                                    )
                                })?,
                                anchor_val: val,
                                placement: horizontal_label_placement(val, baseline_val),
                                weight,
                            })
                        })
                },
            )?;
            match spec.style {
                BarStyle::Bar => {
                    frame_spec.left_pad = left_pad;
                    frame_spec.right_pad = right_pad;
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
                        &mut missing_glyphs,
                    )?;
                }
                BarStyle::Lollipop => {
                    apply_growth_arrow_frame_pads(
                        &mut frame_spec,
                        &spec.marks,
                        GrowthArrowPadOptions {
                            primary_labels: GrowthArrowPrimaryLabels::HorizontalBarDemands(
                                &demands,
                            ),
                            clustered_series_count: None,
                        },
                        resolved_vp,
                        theme,
                        fonts,
                        &mut missing_glyphs,
                    )?;
                }
            }
            (labels, missing_glyphs)
        }
        ValueLabelMode::InsideCenter | ValueLabelMode::InsideEnd => {
            let mut inside_pre = premeasure_inside_bar_labels(
                spec.x_lim,
                normalized_values.len(),
                resolved_vp,
                theme,
                fonts,
                |baseline_val| {
                    let value_fmt = spec.value_fmt.as_ref();
                    let overrides = spec.value_labels.as_deref();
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
                                side: InsideBarProbeSide::Horizontal(horizontal_label_placement(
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
                            bottom_tick_mark_len: 0.0,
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
            let bounds = HorizontalPlotBounds::from_context(ctx);
            let has_explicit_xlim = spec.x_lim.is_some();
            if has_explicit_xlim && (0.0 < bounds.d_min || 0.0 > bounds.d_max) {
                ctx.clip_state = ChartClipState::Clipped;
            }
            let baseline_val = 0.0_f64.clamp(bounds.d_min, bounds.d_max);
            let x_zero = ctx.value_scale.map(baseline_val)?;
            let x_zero_anchor = HorizontalBarAnchor::BaselineX(x_zero);
            let x_zero_geom_anchor = ChartGeometryAnchor::BaselineX(x_zero);
            let bar_h = ctx.category_scale.band_width();
            let lollipop_geom = match spec.style {
                BarStyle::Bar => None,
                BarStyle::Lollipop => {
                    let stem_w_pt = stem_width_pt(ctx.resolved_viewport);
                    let dot_r_pt = resolve_stem_dot_radius(
                        ctx.resolved_viewport,
                        bar_h,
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
                let color = resolved_colors.for_bar(val, is_highlighted);

                let obs_start = series_obstacles.rects.len();
                let target = ChartTarget::Bar {
                    category_index: idx,
                };
                let (drawn_bar, label_extra_offset_pt) = match lollipop_geom {
                    None => {
                        let drawn = if val != 0.0 {
                            bounds.emit_bar_rect(
                                ctx,
                                HorizontalBarRect {
                                    y: bar_y,
                                    height: bar_h,
                                    lo: val.min(0.0),
                                    hi: val.max(0.0),
                                    color,
                                    target: target.clone(),
                                    anchor: x_zero_anchor,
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
                                let x0 = ctx.value_scale.map(baseline_val)?;
                                let x1 =
                                    ctx.value_scale.map(val.clamp(bounds.d_min, bounds.d_max))?;
                                if x0 != x1 {
                                    ctx.clipped_primitives.push(ChartPrimitive::tagged_one(
                                        ChartTag::target(
                                            target.clone(),
                                            ChartPart::Shape,
                                            Some(x_zero_geom_anchor),
                                        ),
                                        ChartPrimitive::Line {
                                            start: Point { x: x0, y: bar_cy },
                                            end: Point { x: x1, y: bar_cy },
                                            stroke: ChartStroke {
                                                color,
                                                width: stem_w_pt,
                                                style: StrokeStyle::Solid,
                                            },
                                        },
                                    ));
                                    let cy_f64 = f64::from(bar_cy.get());
                                    series_obstacles.segments.push(Segment2D {
                                        x1: f64::from(x0.get()),
                                        y1: cy_f64,
                                        x2: f64::from(x1.get()),
                                        y2: cy_f64,
                                    });
                                }
                            }
                        }
                        let dot_emitted =
                            if dot_r_pt.is_positive() && val >= bounds.d_min && val <= bounds.d_max
                            {
                                let cx_pt = ctx.value_scale.map(val)?;
                                let center = Point {
                                    x: cx_pt,
                                    y: bar_cy,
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
                                            fill: Some(color),
                                            stroke: Some(halo_stroke),
                                        },
                                    ));
                                let cx = f64::from(cx_pt.get());
                                let cy = f64::from(bar_cy.get());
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
                    let (label_weight, label_style) = if is_highlighted {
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
                    let placement = horizontal_label_placement(val, baseline_val);
                    let placed_inside = match (spec.value_label_mode, drawn_bar) {
                        (ValueLabelMode::InsideCenter, Some(bar_aabb)) => {
                            try_emit_inside_bar_value_label(
                                ctx,
                                InsideBarValueLabel {
                                    vis_aabb: bar_aabb,
                                    own_rects,
                                    bar_color: color,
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
                                    bar_color: color,
                                    weight: label_weight,
                                    placement: InsideBarLabelPlacement::HorizontalEnd(placement),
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
                        label_hosts.push(PrimaryBarLabelHost::Relocatable(BarLabelHost {
                            bar_rect: BarHostRect::from_option(drawn_bar),
                            own_rects,
                            bar_color: color,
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
                                weight: label_weight,
                                extra_offset_pt: label_extra_offset_pt,
                                x_field: "value_label.x",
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
                AxisLimitKind::from_explicit(spec.x_lim),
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
    spec: &HorizontalBarsInput,
    values: &[f64],
    colors: ResolvedBarColors,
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
    match colors {
        ResolvedBarColors::Uniform {
            bar_color,
            highlight_color,
        } => {
            if spec.highlight_index.is_some()
                && let Some(highlight_label) = &spec.highlight_label
            {
                entries.push(LegendEntry {
                    label: highlight_label.clone(),
                    color: highlight_color,
                    swatch,
                });
            }
            if let Some(bar_label) = &spec.bar_label {
                entries.push(LegendEntry {
                    label: bar_label.clone(),
                    color: bar_color,
                    swatch,
                });
            }
        }
        ResolvedBarColors::BySign {
            positive_color,
            negative_color,
            zero_color: _,
            highlight_color,
        } => {
            if spec.highlight_index.is_some()
                && let Some(highlight_label) = &spec.highlight_label
            {
                entries.push(LegendEntry {
                    label: highlight_label.clone(),
                    color: highlight_color,
                    swatch,
                });
            }
            let has_positive = values.iter().any(|&v| v > 0.0);
            let has_negative = values.iter().any(|&v| v < 0.0);
            if has_positive && let Some(positive_label) = &spec.positive_label {
                entries.push(LegendEntry {
                    label: positive_label.clone(),
                    color: positive_color,
                    swatch,
                });
            }
            if has_negative && let Some(negative_label) = &spec.negative_label {
                entries.push(LegendEntry {
                    label: negative_label.clone(),
                    color: negative_color,
                    swatch,
                });
            }
        }
    }
    entries
}
