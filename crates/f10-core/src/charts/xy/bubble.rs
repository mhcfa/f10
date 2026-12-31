//! Pure-Rust `bubble` dual-linear XY weighted-area chart preset renderer.

use std::num::NonZeroUsize;

use crate::charts::cartesian::{
    BubbleSizeLegendSample, BubbleSizeLegendSpec, ChartLegendLoc, LegendEntry, LegendSwatch,
    ValueDomainMode, XyCartesianFrameSpec, XyChrome, render_xy_cartesian_frame_with_premeasured,
};
use crate::charts::marks::{
    Aabb, AxisLimitKind, DEFAULT_POINT_MARKER_SHAPE, MIN_VISIBLE_BAND_SWATCH_OPACITY,
    PresetLegendDefault, Segment2D, SeriesObstacles, XyAxisLimitKinds, XyChartMark,
    callout_dot_outer_radius_pt, callout_has_anchor_visual, collect_xy_hard_obstacles,
    collect_xy_mark_domain_values, finalize_xy_overlay_marks_and_collisions, mark_label_gap_pt,
    point_marker_obstacle_aabb, point_marker_radius_f64, resolve_xy_chart_legend, scale_rgba_alpha,
    validate_xy_marks,
};
use crate::charts::scales::{
    LinearAutoFormat, compute_explicit_linear_ticks, validate_optional_chart_text,
    validate_series_name,
};
use crate::charts::scene::{
    ChartError, ChartMarkerShape, ChartOutput, ChartPrimitive, ChartStroke, ChartTextAnchor,
    ChartTextBaseline, ChartTextRenderStyle, ChartViewport, LabeledRect, chart_text_block_aabb,
    layout_multiline_text, pt_non_neg_from_f64,
};
use crate::charts::tag::{ChartGeometryAnchor, ChartPart, ChartTag, ChartTarget};
use crate::charts::theme::{ChartTheme, choose_contrasting_color};
use crate::format::ValueFormatSpec;
use crate::geometry::{Point, Pt, normalize_f64_zero};
use crate::spec::{
    BubbleSizeLegendLoc, BubbleSizeLegendStyle, NumericScaleKind, Rgba, StrokeStyle,
};
use crate::text::{FontMeasurer, MissingGlyph, TextMeasureStyle};

use super::{
    BUBBLE_AUTO_PAD_FRACTION, POINT_LABEL_WEIGHT, PointLabelEnv, PointLabelPlacement,
    PreparedPointLabel, XY_COLLISION_PREFIX, build_xy_extra_domain_values, check_point_in_bounds,
    clamp_marker_aabb, place_perimeter_point_label, premeasure_point_label, resolve_series_color,
    validate_xy_coord,
};

/// Default fill alpha multiplier for `bubble` circles when `fill_opacity` is omitted.
pub const DEFAULT_BUBBLE_FILL_OPACITY: f32 = 0.72;

pub(crate) const BUBBLE_MIN_RADIUS_REGULAR_PT: f64 = 3.0;
pub(crate) const BUBBLE_MAX_RADIUS_REGULAR_PT: f64 = 14.0;
pub(crate) const BUBBLE_STROKE_REGULAR_PT: f64 = 1.0;

pub(crate) const BUBBLE_MIN_RADIUS_COMPACT_PT: f64 = 2.25;
pub(crate) const BUBBLE_MAX_RADIUS_COMPACT_PT: f64 = 10.0;
pub(crate) const BUBBLE_STROKE_COMPACT_PT: f64 = 0.75;

const BUBBLE_INSIDE_LABEL_PAD_PT: f64 = 1.5;
const BUBBLE_SIZE_LEGEND_MAX_TICKS: usize = 5;

/// Bound `(x, y, size)` datum inside `BubbleSeriesInput`.
#[derive(Debug, Clone, PartialEq)]
pub struct BubblePointInput {
    pub x: f64,
    pub y: f64,
    pub size: f64,
    pub label: Option<String>,
}

/// Bound named weighted bubble series inside `BubbleInput`.
#[derive(Debug, Clone, PartialEq)]
pub struct BubbleSeriesInput {
    pub name: String,
    pub points: Vec<BubblePointInput>,
    pub color: Option<Rgba>,
}

/// Bound, theme-token-free input for the `bubble` chart preset.
#[derive(Debug, Clone, PartialEq)]
pub struct BubbleInput {
    pub series: Vec<BubbleSeriesInput>,
    pub x_axis_label: Option<String>,
    pub y_axis_label: Option<String>,
    pub x_value_fmt: Option<ValueFormatSpec>,
    pub y_value_fmt: Option<ValueFormatSpec>,
    pub x_lim: Option<(f64, f64)>,
    pub y_lim: Option<(f64, f64)>,
    pub x_domain_mode: Option<ValueDomainMode>,
    pub y_domain_mode: Option<ValueDomainMode>,
    pub x_scale: NumericScaleKind,
    pub y_scale: NumericScaleKind,
    pub size_label: Option<String>,
    pub size_fmt: Option<ValueFormatSpec>,
    pub size_max: Option<f64>,
    pub size_legend_loc: Option<BubbleSizeLegendLoc>,
    pub size_legend_style: Option<BubbleSizeLegendStyle>,
    pub fill_opacity: Option<f32>,
    pub legend_loc: Option<ChartLegendLoc>,
    pub legend_ncol: Option<NonZeroUsize>,
    pub chrome: XyChrome,
    pub marks: Vec<XyChartMark>,
}

/// Pure deterministic sample values and auto format for the inline bubble size legend.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct BubbleSizeLegendSamples {
    pub(crate) values: Vec<f64>,
    pub(crate) auto_format: LinearAutoFormat,
}

/// Computes zero-anchored proportional-area bubble radius clamped to density visibility floor.
pub(crate) fn bubble_radius(size: f64, size_scale_max: f64, is_compact: bool) -> f64 {
    let (min_r, max_r) = if is_compact {
        (BUBBLE_MIN_RADIUS_COMPACT_PT, BUBBLE_MAX_RADIUS_COMPACT_PT)
    } else {
        (BUBBLE_MIN_RADIUS_REGULAR_PT, BUBBLE_MAX_RADIUS_REGULAR_PT)
    };
    let ratio = (size / size_scale_max).clamp(0.0, 1.0);
    (max_r * ratio.sqrt()).max(min_r)
}

const fn bubble_stroke_width(is_compact: bool) -> f64 {
    if is_compact {
        BUBBLE_STROKE_COMPACT_PT
    } else {
        BUBBLE_STROKE_REGULAR_PT
    }
}

/// Computes deterministic 1–3 positive sample values for the 1:1 inline bubble size legend.
pub(crate) fn compute_bubble_size_legend_samples(
    min_data_size: f64,
    size_scale_max: f64,
) -> Result<BubbleSizeLegendSamples, ChartError> {
    if !min_data_size.is_finite() || min_data_size <= 0.0 {
        return Err(ChartError::InvalidInput {
            field: "size",
            message: format!("min bubble size must be finite and > 0 (got {min_data_size})"),
        });
    }
    if !size_scale_max.is_finite() || size_scale_max <= 0.0 || size_scale_max < min_data_size {
        return Err(ChartError::InvalidInput {
            field: "size_max",
            message: format!(
                "size_scale_max ({size_scale_max}) must be finite, > 0, and >= min_data_size ({min_data_size})"
            ),
        });
    }

    let domain = compute_explicit_linear_ticks(0.0, size_scale_max, BUBBLE_SIZE_LEGEND_MAX_TICKS)?;
    if min_data_size == size_scale_max {
        return Ok(BubbleSizeLegendSamples {
            values: vec![size_scale_max],
            auto_format: domain.auto_format,
        });
    }

    let positive: Vec<f64> = domain.ticks.into_iter().filter(|&t| t > 0.0).collect();
    let values = if positive.len() <= 3 {
        positive
    } else {
        let mid_idx = positive.len() / 2 - 1;
        let last_idx = positive.len() - 1;
        if let (Some(&first), Some(&mid), Some(&last)) = (
            positive.first(),
            positive.get(mid_idx),
            positive.get(last_idx),
        ) {
            vec![first, mid, last]
        } else {
            positive
        }
    };

    Ok(BubbleSizeLegendSamples {
        values,
        auto_format: domain.auto_format,
    })
}

/// Formats bubble size legend sample values via explicit `size_fmt` or `LinearAutoFormat`.
pub(crate) fn format_bubble_size_samples(
    samples: &BubbleSizeLegendSamples,
    size_fmt: Option<&ValueFormatSpec>,
) -> Result<Vec<String>, ChartError> {
    let mut out = Vec::with_capacity(samples.values.len());
    match size_fmt {
        Some(fmt) => {
            for &val in &samples.values {
                out.push(fmt.format(val)?);
            }
        }
        None => {
            for &val in &samples.values {
                out.push(samples.auto_format.format_value(val)?);
            }
        }
    }
    Ok(out)
}

struct PreparedBubblePoint {
    series_idx: usize,
    point_idx: usize,
    x: f64,
    y: f64,
    size: f64,
    series_color: Rgba,
    fill_color: Rgba,
    label: Option<PreparedPointLabel>,
}

struct VisibleBubble<'a> {
    series_idx: usize,
    point_idx: usize,
    cx: f64,
    cy: f64,
    cx_pt: Pt,
    cy_pt: Pt,
    radius: f64,
    obstacle_r: f64,
    fill_color: Rgba,
    label: Option<&'a PreparedPointLabel>,
}

/// Renders a `bubble` chart at the exact resolved `viewport`.
pub fn render_bubble(
    spec: &BubbleInput,
    viewport: ChartViewport,
    theme: &ChartTheme,
    fonts: &dyn FontMeasurer,
) -> Result<ChartOutput, ChartError> {
    if spec.series.is_empty() {
        return Err(ChartError::InvalidInput {
            field: "series",
            message: "series must contain at least one series".to_owned(),
        });
    }
    validate_optional_chart_text("size_label", spec.size_label.as_deref())?;
    if spec.size_legend_style.is_some() && spec.size_legend_loc == Some(BubbleSizeLegendLoc::None) {
        return Err(ChartError::InvalidInput {
            field: "size_legend_style",
            message: "size_legend_style cannot be set when size_legend_loc is None".to_owned(),
        });
    }
    validate_xy_marks(&spec.marks, spec.x_scale, spec.y_scale)?;

    let fill_opacity = match spec.fill_opacity {
        Some(raw) => {
            if !raw.is_finite() || !(0.0..=1.0).contains(&raw) {
                return Err(ChartError::InvalidInput {
                    field: "fill_opacity",
                    message: format!("fill_opacity must be finite and in 0.0..=1.0 (got {raw})"),
                });
            }
            if raw == 0.0 { 0.0 } else { raw }
        }
        None => DEFAULT_BUBBLE_FILL_OPACITY,
    };

    let resolved_vp = theme.resolve_viewport(viewport)?;
    let is_compact = resolved_vp.is_compact;
    let stroke_w = bubble_stroke_width(is_compact);
    let stroke_w_pt = pt_non_neg_from_f64("bubble.stroke_width", stroke_w)?;

    let family_refs: Vec<&str> = theme.font_families.iter().map(String::as_str).collect();
    let label_style = TextMeasureStyle {
        families: &family_refs,
        size: resolved_vp.typography.value_size,
        weight: POINT_LABEL_WEIGHT,
        italic: false,
        letter_spacing: Pt::ZERO,
        tnum: false,
    };

    let mut all_points = Vec::new();
    let mut preset_entries = Vec::with_capacity(spec.series.len());
    let mut x_values = Vec::new();
    let mut y_values = Vec::new();
    let mut premeasured_missing_glyphs: Vec<MissingGlyph> = Vec::new();
    let mut min_data_size = f64::INFINITY;
    let mut max_data_size = f64::NEG_INFINITY;

    let swatch_opacity = if fill_opacity > 0.0 {
        fill_opacity.max(MIN_VISIBLE_BAND_SWATCH_OPACITY)
    } else {
        0.0
    };

    for (s_idx, series) in spec.series.iter().enumerate() {
        validate_series_name(&series.name, s_idx)?;
        if series.points.is_empty() {
            return Err(ChartError::InvalidInput {
                field: "series",
                message: format!("series[{s_idx}].points must not be empty"),
            });
        }
        let series_color = resolve_series_color(series.color, s_idx, theme);
        let fill_color = scale_rgba_alpha(series_color, fill_opacity);
        preset_entries.push(LegendEntry {
            label: series.name.clone(),
            color: scale_rgba_alpha(series_color, swatch_opacity),
            swatch: LegendSwatch::Marker {
                shape: ChartMarkerShape::Circle,
                stroke: Some(series_color),
            },
        });
        for (p_idx, pt) in series.points.iter().enumerate() {
            let x = validate_xy_coord(s_idx, p_idx, "x", pt.x, spec.x_scale)?;
            let y = validate_xy_coord(s_idx, p_idx, "y", pt.y, spec.y_scale)?;
            if !pt.size.is_finite() || pt.size <= 0.0 {
                return Err(ChartError::InvalidInput {
                    field: "series",
                    message: format!(
                        "series[{s_idx}].points[{p_idx}].size must be finite and > 0 (got {})",
                        pt.size
                    ),
                });
            }
            if pt.size < min_data_size {
                min_data_size = pt.size;
            }
            if pt.size > max_data_size {
                max_data_size = pt.size;
            }
            let label = premeasure_point_label(
                pt.label.as_deref(),
                s_idx,
                p_idx,
                &label_style,
                fonts,
                &mut premeasured_missing_glyphs,
            )?;
            x_values.push(x);
            y_values.push(y);
            all_points.push(PreparedBubblePoint {
                series_idx: s_idx,
                point_idx: p_idx,
                x,
                y,
                size: pt.size,
                series_color,
                fill_color,
                label,
            });
        }
    }

    let size_scale_max = match spec.size_max {
        Some(raw) => {
            if !raw.is_finite() || raw <= 0.0 {
                return Err(ChartError::InvalidInput {
                    field: "size_max",
                    message: format!("size_max must be finite and > 0 (got {raw})"),
                });
            }
            if raw < max_data_size {
                return Err(ChartError::InvalidInput {
                    field: "size_max",
                    message: format!(
                        "size_max ({raw}) must be >= maximum point size ({max_data_size})"
                    ),
                });
            }
            raw
        }
        None => max_data_size,
    };

    // Always validate sample computation & formatting eagerly (even when `sizeLegendLoc == None`)
    // while skipping font measurement & rendering when `sizeLegendLoc == None`.
    let raw_samples = compute_bubble_size_legend_samples(min_data_size, size_scale_max)?;
    let formatted_samples = format_bubble_size_samples(&raw_samples, spec.size_fmt.as_ref())?;
    let size_legend_loc = spec.size_legend_loc.unwrap_or(BubbleSizeLegendLoc::Bottom);
    let size_legend = match size_legend_loc {
        BubbleSizeLegendLoc::Bottom | BubbleSizeLegendLoc::Top => {
            let mut legend_samples = Vec::with_capacity(raw_samples.values.len());
            for (val, label) in raw_samples.values.into_iter().zip(formatted_samples) {
                let r = bubble_radius(val, size_scale_max, is_compact);
                legend_samples.push(BubbleSizeLegendSample {
                    label,
                    radius: pt_non_neg_from_f64("size_legend.radius", r)?,
                });
            }
            Some(BubbleSizeLegendSpec {
                loc: size_legend_loc,
                style: spec
                    .size_legend_style
                    .unwrap_or(BubbleSizeLegendStyle::Inline),
                title: spec.size_label.clone(),
                stroke_width: stroke_w_pt,
                samples: legend_samples,
            })
        }
        BubbleSizeLegendLoc::None => None,
    };

    // Painter's order: largest `size` first, tie-broken by `(series_idx, point_idx)` ascending.
    all_points.sort_by(|a, b| {
        b.size
            .total_cmp(&a.size)
            .then_with(|| a.series_idx.cmp(&b.series_idx))
            .then_with(|| a.point_idx.cmp(&b.point_idx))
    });

    let (mark_x, mark_y) = if spec.x_lim.is_none() || spec.y_lim.is_none() {
        collect_xy_mark_domain_values(&spec.marks)?
    } else {
        (Vec::new(), Vec::new())
    };
    let x_domain_mode = spec.x_domain_mode.unwrap_or(ValueDomainMode::AutoFit);
    let y_domain_mode = spec.y_domain_mode.unwrap_or(ValueDomainMode::AutoFit);
    let x_extra_domain_values = build_xy_extra_domain_values(
        &x_values,
        spec.x_lim,
        spec.x_scale,
        x_domain_mode,
        BUBBLE_AUTO_PAD_FRACTION,
        mark_x,
        "series",
    )?;
    let y_extra_domain_values = build_xy_extra_domain_values(
        &y_values,
        spec.y_lim,
        spec.y_scale,
        y_domain_mode,
        BUBBLE_AUTO_PAD_FRACTION,
        mark_y,
        "series",
    )?;

    let (legend_entries, legend_loc) = resolve_xy_chart_legend(
        preset_entries,
        &spec.marks,
        spec.legend_loc,
        PresetLegendDefault::ShowWhenNonEmpty,
        theme,
    );

    let frame_spec = XyCartesianFrameSpec {
        x_domain_values: x_values,
        x_extra_domain_values,
        x_scale: spec.x_scale,
        x_domain_mode,
        x_explicit_lim: spec.x_lim,
        x_axis_label: spec.x_axis_label.clone(),
        x_value_fmt: spec.x_value_fmt.clone(),
        y_domain_values: y_values,
        y_extra_domain_values,
        y_scale: spec.y_scale,
        y_domain_mode,
        y_explicit_lim: spec.y_lim,
        y_axis_label: spec.y_axis_label.clone(),
        y_value_fmt: spec.y_value_fmt.clone(),
        legend_entries,
        legend_loc,
        legend_ncol: spec.legend_ncol,
        size_legend,
        chrome: spec.chrome,
        top_pad: Pt::ZERO,
        bottom_pad: Pt::ZERO,
        right_pad: Pt::ZERO,
        left_pad: Pt::ZERO,
    };

    let limits = XyAxisLimitKinds {
        x: AxisLimitKind::from_explicit(spec.x_lim),
        y: AxisLimitKind::from_explicit(spec.y_lim),
    };

    render_xy_cartesian_frame_with_premeasured(
        &frame_spec,
        viewport,
        theme,
        fonts,
        &premeasured_missing_glyphs,
        |ctx| {
            let label_gap = mark_label_gap_pt(is_compact);
            let value_size = ctx.resolved_viewport.typography.value_size;
            let plot_aabb = Aabb::from_rect(ctx.plot_box);
            let viewport_aabb = Aabb::from_viewport(ctx.resolved_viewport.viewport);

            let mut series_obstacles = SeriesObstacles::default();
            let mut visible_bubbles: Vec<VisibleBubble<'_>> = Vec::with_capacity(all_points.len());

            for pt in &all_points {
                if !check_point_in_bounds(pt.x, pt.y, ctx, limits) {
                    continue;
                }
                let cx_pt = ctx.x_scale.map(pt.x)?;
                let cy_pt = ctx.y_scale.map(pt.y)?;
                let radius = bubble_radius(pt.size, size_scale_max, is_compact);
                let radius_pt = pt_non_neg_from_f64("bubble.radius", radius)?;
                let fill = (pt.fill_color.a > 0).then_some(pt.fill_color);
                let stroke = (pt.series_color.a > 0).then_some(ChartStroke {
                    color: pt.series_color,
                    width: stroke_w_pt,
                    style: StrokeStyle::Solid,
                });
                let center = Point { x: cx_pt, y: cy_pt };
                ctx.clipped_primitives.push(ChartPrimitive::tagged_one(
                    ChartTag::target(
                        ChartTarget::XyPoint {
                            series_index: pt.series_idx,
                            point_index: pt.point_idx,
                        },
                        ChartPart::Shape,
                        Some(ChartGeometryAnchor::Center(center)),
                    ),
                    ChartPrimitive::Circle {
                        center,
                        radius: radius_pt,
                        fill,
                        stroke,
                    },
                ));

                let cx = f64::from(cx_pt.get());
                let cy = f64::from(cy_pt.get());
                let half_stroke = if stroke.is_some() {
                    0.5 * stroke_w
                } else {
                    0.0
                };
                let obstacle_r = radius + half_stroke;
                if let Some(aabb) = clamp_marker_aabb(cx, cy, obstacle_r, plot_aabb) {
                    series_obstacles.rects.push(aabb);
                }
                visible_bubbles.push(VisibleBubble {
                    series_idx: pt.series_idx,
                    point_idx: pt.point_idx,
                    cx,
                    cy,
                    cx_pt,
                    cy_pt,
                    radius,
                    obstacle_r,
                    fill_color: pt.fill_color,
                    label: pt.label.as_ref(),
                });
            }

            let labeled_visible = visible_bubbles.iter().filter(|b| b.label.is_some()).count();
            let mut hard_obstacles = collect_xy_hard_obstacles(ctx, &[], labeled_visible);
            let mut primary_label_boxes = Vec::with_capacity(labeled_visible);
            let mut placed_leaders: Vec<Segment2D> = Vec::new();
            {
                // Collect mapped in-domain `xyCallout` anchors and `xyPointMarker` obstacle AABBs
                // without mutating `ctx.clip_state` (clipping ownership stays solely in
                // `render_xy_overlay_marks`).
                let (x_min, x_max) = ctx.x_scale.domain();
                let (y_min, y_max) = ctx.y_scale.domain();
                let pm_radius = point_marker_radius_f64(is_compact);
                let mut callout_anchors: Vec<(f64, f64)> = Vec::new();
                let mut point_marker_aabbs: Vec<Aabb> = Vec::new();
                for mark in &spec.marks {
                    match mark {
                        XyChartMark::Callout(co) => {
                            if !callout_has_anchor_visual(co.style, co.pointer) {
                                continue;
                            }
                            let x = normalize_f64_zero(co.x);
                            let y = normalize_f64_zero(co.y);
                            if x >= x_min && x <= x_max && y >= y_min && y <= y_max {
                                let ax = f64::from(ctx.x_scale.map(x)?.get());
                                let ay = f64::from(ctx.y_scale.map(y)?.get());
                                callout_anchors.push((ax, ay));
                            }
                        }
                        XyChartMark::PointMarker(pm) => {
                            let x = normalize_f64_zero(pm.x);
                            let y = normalize_f64_zero(pm.y);
                            if x >= x_min && x <= x_max && y >= y_min && y <= y_max {
                                let ax_pt = ctx.x_scale.map(x)?;
                                let ay_pt = ctx.y_scale.map(y)?;
                                let shape = pm.shape.unwrap_or(DEFAULT_POINT_MARKER_SHAPE);
                                if let Some(aabb) = point_marker_obstacle_aabb(
                                    shape, ax_pt, ay_pt, pm_radius, plot_aabb,
                                ) {
                                    point_marker_aabbs.push(aabb);
                                }
                            }
                        }
                        XyChartMark::ReferenceLine(_) | XyChartMark::Band(_) => {}
                    }
                }
                let perimeter_obstacles = (!point_marker_aabbs.is_empty()).then(|| {
                    let mut obs = series_obstacles.clone();
                    obs.rects.extend(point_marker_aabbs.iter().copied());
                    obs
                });
                let label_env = PointLabelEnv {
                    plot_aabb,
                    viewport_aabb,
                    series_obstacles: perimeter_obstacles.as_ref().unwrap_or(&series_obstacles),
                };
                let callout_dot_r = callout_dot_outer_radius_pt(is_compact);

                for (idx, bubble) in visible_bubbles.iter().enumerate() {
                    let Some(label) = bubble.label else {
                        continue;
                    };
                    let center_pos = Point {
                        x: bubble.cx_pt,
                        y: bubble.cy_pt,
                    };
                    let centered_rect = chart_text_block_aabb(
                        center_pos,
                        ChartTextAnchor::Middle,
                        ChartTextBaseline::CapCenter,
                        label.measured.block,
                    )?;
                    let centered_aabb = Aabb::from_rect(centered_rect);
                    let text_w = f64::from(label.measured.block.width.get());
                    let text_h = f64::from(centered_rect.height().get());
                    let half_w = 0.5 * text_w + BUBBLE_INSIDE_LABEL_PAD_PT;
                    let half_h = 0.5 * text_h + BUBBLE_INSIDE_LABEL_PAD_PT;
                    let inner_r = bubble.radius - 0.5 * stroke_w;
                    let fits_inside_circle =
                        inner_r > 0.0 && (half_w * half_w + half_h * half_h) <= inner_r * inner_r;
                    let within_plot = !centered_aabb.exceeds(plot_aabb);
                    let clear_of_hard = !hard_obstacles
                        .iter()
                        .any(|&obs| centered_aabb.overlaps(obs));
                    let covered_by_later =
                        visible_bubbles.get(idx + 1..).is_some_and(|later_slice| {
                            later_slice.iter().any(|later| {
                                centered_aabb.intersects_circle(
                                    later.cx,
                                    later.cy,
                                    later.obstacle_r,
                                )
                            })
                        });
                    let hit_by_callout_dot = callout_anchors
                        .iter()
                        .any(|&(ax, ay)| centered_aabb.intersects_circle(ax, ay, callout_dot_r));
                    let hit_by_point_marker = point_marker_aabbs
                        .iter()
                        .any(|&pm_aabb| centered_aabb.overlaps(pm_aabb));

                    let target = ChartTarget::XyPoint {
                        series_index: bubble.series_idx,
                        point_index: bubble.point_idx,
                    };
                    if fits_inside_circle
                        && within_plot
                        && clear_of_hard
                        && !covered_by_later
                        && !hit_by_callout_dot
                        && !hit_by_point_marker
                    {
                        let text_color = choose_contrasting_color(
                            bubble.fill_color,
                            ctx.theme.marker_halo_color,
                            ctx.theme.label_color,
                            ctx.theme.marker_halo_color,
                        );
                        primary_label_boxes.push(LabeledRect {
                            rect: centered_rect,
                            text: label.measured.text.clone(),
                        });
                        hard_obstacles.push(centered_aabb);
                        let (leaves, _) = layout_multiline_text(
                            &label.measured,
                            center_pos,
                            ChartTextAnchor::Middle,
                            ChartTextBaseline::CapCenter,
                            ChartTextRenderStyle {
                                size: value_size,
                                weight: POINT_LABEL_WEIGHT,
                                italic: false,
                                tnum: false,
                                color: text_color,
                            },
                        )?;
                        ChartPrimitive::push_tagged(
                            &mut ctx.unclipped_primitives,
                            ChartTag::target(target, ChartPart::Label, None),
                            leaves,
                        );
                    } else {
                        place_perimeter_point_label(
                            ctx,
                            label,
                            PointLabelPlacement {
                                anchor: (bubble.cx, bubble.cy),
                                anchor_r: bubble.obstacle_r,
                                label_gap,
                                env: label_env,
                            },
                            &mut hard_obstacles,
                            &mut placed_leaders,
                            &mut primary_label_boxes,
                        )?;
                    }
                }
            }
            series_obstacles.segments.extend(placed_leaders);

            finalize_xy_overlay_marks_and_collisions(
                ctx,
                &spec.marks,
                limits,
                XY_COLLISION_PREFIX,
                &primary_label_boxes,
                &series_obstacles,
            )
        },
    )
}
