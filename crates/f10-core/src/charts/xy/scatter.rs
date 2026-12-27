//! Pure-Rust `scatter` dual-linear XY chart preset renderer.

use std::num::NonZeroUsize;

use crate::charts::cartesian::{
    ChartLegendLoc, LegendEntry, LegendSwatch, ValueDomainMode, XyCartesianFrameSpec, XyChrome,
    render_xy_cartesian_frame_with_premeasured,
};
use crate::charts::marks::{
    Aabb, AxisLimitKind, POINT_MARKER_HALO_STROKE_PT, POINT_MARKER_RADIUS_COMPACT_PT,
    POINT_MARKER_RADIUS_REGULAR_PT, PresetLegendDefault, Segment2D, SeriesObstacles,
    XyAxisLimitKinds, XyChartMark, collect_xy_hard_obstacles, collect_xy_mark_domain_values,
    finalize_xy_overlay_marks_and_collisions, mark_label_gap_pt, resolve_xy_chart_legend,
    validate_xy_marks,
};
use crate::charts::scales::validate_series_name;
use crate::charts::scene::{
    ChartError, ChartMarkerShape, ChartOutput, ChartPrimitive, ChartStroke, ChartViewport,
    marker_optical_half_extent, marker_primitive, pt_non_neg_from_f64,
};
use crate::charts::tag::{ChartGeometryAnchor, ChartPart, ChartTag, ChartTarget};
use crate::charts::theme::ChartTheme;
use crate::format::ValueFormatSpec;
use crate::geometry::{Point, Pt};
use crate::spec::{NumericScaleKind, Rgba, StrokeStyle, resolve_marker_cycle};
use crate::text::{FontMeasurer, MissingGlyph, TextMeasureStyle};

use super::{
    POINT_LABEL_WEIGHT, PointLabelEnv, PointLabelPlacement, PreparedPointLabel,
    SCATTER_AUTO_PAD_FRACTION, XY_COLLISION_PREFIX, build_xy_extra_domain_values,
    check_point_in_bounds, clamp_marker_aabb, place_perimeter_point_label, premeasure_point_label,
    resolve_series_color, validate_xy_coord,
};

/// Bound `(x, y)` datum inside `ScatterSeriesInput`.
#[derive(Debug, Clone, PartialEq)]
pub struct ScatterPointInput {
    pub x: f64,
    pub y: f64,
    pub label: Option<String>,
}

/// Bound named point series inside `ScatterInput`.
#[derive(Debug, Clone, PartialEq)]
pub struct ScatterSeriesInput {
    pub name: String,
    pub points: Vec<ScatterPointInput>,
    pub color: Option<Rgba>,
    pub shape: Option<ChartMarkerShape>,
}

/// Bound, theme-token-free input for the `scatter` chart preset.
#[derive(Debug, Clone, PartialEq)]
pub struct ScatterInput {
    pub series: Vec<ScatterSeriesInput>,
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
    pub legend_loc: Option<ChartLegendLoc>,
    pub legend_ncol: Option<NonZeroUsize>,
    pub chrome: XyChrome,
    pub marks: Vec<XyChartMark>,
}

struct PreparedScatterPoint {
    x: f64,
    y: f64,
    label: Option<PreparedPointLabel>,
}

struct PreparedScatterSeries {
    name: String,
    color: Rgba,
    shape: ChartMarkerShape,
    points: Vec<PreparedScatterPoint>,
}

/// Renders a `scatter` chart at the exact resolved `viewport`.
pub fn render_scatter(
    spec: &ScatterInput,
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
    validate_xy_marks(&spec.marks, spec.x_scale, spec.y_scale)?;
    let resolved_vp = theme.resolve_viewport(viewport)?;

    let family_refs: Vec<&str> = theme.font_families.iter().map(String::as_str).collect();
    let label_style = TextMeasureStyle {
        families: &family_refs,
        size: resolved_vp.typography.value_size,
        weight: POINT_LABEL_WEIGHT,
        italic: false,
        letter_spacing: Pt::ZERO,
        tnum: false,
    };

    let mut prepared_series = Vec::with_capacity(spec.series.len());
    let mut x_values = Vec::new();
    let mut y_values = Vec::new();
    let mut premeasured_missing_glyphs: Vec<MissingGlyph> = Vec::new();
    let mut labeled_count = 0_usize;

    for (s_idx, series) in spec.series.iter().enumerate() {
        validate_series_name(&series.name, s_idx)?;
        if series.points.is_empty() {
            return Err(ChartError::InvalidInput {
                field: "series",
                message: format!("series[{s_idx}].points must not be empty"),
            });
        }
        let color = resolve_series_color(series.color, s_idx, theme);
        let shape = series.shape.unwrap_or_else(|| resolve_marker_cycle(s_idx));
        let mut points = Vec::with_capacity(series.points.len());
        for (p_idx, pt) in series.points.iter().enumerate() {
            let x = validate_xy_coord(s_idx, p_idx, "x", pt.x, spec.x_scale)?;
            let y = validate_xy_coord(s_idx, p_idx, "y", pt.y, spec.y_scale)?;
            let label = premeasure_point_label(
                pt.label.as_deref(),
                s_idx,
                p_idx,
                &label_style,
                fonts,
                &mut premeasured_missing_glyphs,
            )?;
            if label.is_some() {
                labeled_count += 1;
            }
            x_values.push(x);
            y_values.push(y);
            points.push(PreparedScatterPoint { x, y, label });
        }
        prepared_series.push(PreparedScatterSeries {
            name: series.name.clone(),
            color,
            shape,
            points,
        });
    }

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
        SCATTER_AUTO_PAD_FRACTION,
        mark_x,
        "series",
    )?;
    let y_extra_domain_values = build_xy_extra_domain_values(
        &y_values,
        spec.y_lim,
        spec.y_scale,
        y_domain_mode,
        SCATTER_AUTO_PAD_FRACTION,
        mark_y,
        "series",
    )?;

    let preset_entries: Vec<LegendEntry> = prepared_series
        .iter()
        .map(|s| LegendEntry {
            label: s.name.clone(),
            color: s.color,
            swatch: LegendSwatch::Marker {
                shape: s.shape,
                stroke: Some(theme.marker_halo_color),
            },
        })
        .collect();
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
        size_legend: None,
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
            let is_compact = ctx.resolved_viewport.is_compact;
            let radius_f64 = if is_compact {
                POINT_MARKER_RADIUS_COMPACT_PT
            } else {
                POINT_MARKER_RADIUS_REGULAR_PT
            };
            let radius_pt = pt_non_neg_from_f64("scatter.radius", radius_f64)?;
            let halo_stroke = ChartStroke {
                color: ctx.theme.marker_halo_color,
                width: pt_non_neg_from_f64("scatter.halo_width", POINT_MARKER_HALO_STROKE_PT)?,
                style: StrokeStyle::Solid,
            };
            let label_gap = mark_label_gap_pt(is_compact);
            let plot_aabb = Aabb::from_rect(ctx.plot_box);
            let viewport_aabb = Aabb::from_viewport(ctx.resolved_viewport.viewport);

            let mut series_obstacles = SeriesObstacles::default();
            let mut pending_labels: Vec<(f64, f64, f64, &PreparedPointLabel)> =
                Vec::with_capacity(labeled_count);

            for (series_index, series) in prepared_series.iter().enumerate() {
                let obstacle_r = marker_optical_half_extent(series.shape, radius_f64)
                    + 0.5 * POINT_MARKER_HALO_STROKE_PT;
                for (point_index, pt) in series.points.iter().enumerate() {
                    if !check_point_in_bounds(pt.x, pt.y, ctx, limits) {
                        continue;
                    }
                    let cx_pt = ctx.x_scale.map(pt.x)?;
                    let cy_pt = ctx.y_scale.map(pt.y)?;
                    let center = Point { x: cx_pt, y: cy_pt };
                    ctx.clipped_primitives.push(ChartPrimitive::tagged_one(
                        ChartTag::target(
                            ChartTarget::XyPoint {
                                series_index,
                                point_index,
                            },
                            ChartPart::Marker,
                            Some(ChartGeometryAnchor::Center(center)),
                        ),
                        marker_primitive(
                            series.shape,
                            center,
                            radius_pt,
                            series.color,
                            Some(halo_stroke),
                        )?,
                    ));
                    let cx = f64::from(cx_pt.get());
                    let cy = f64::from(cy_pt.get());
                    if let Some(aabb) = clamp_marker_aabb(cx, cy, obstacle_r, plot_aabb) {
                        series_obstacles.rects.push(aabb);
                    }
                    if let Some(label) = pt.label.as_ref() {
                        pending_labels.push((cx, cy, obstacle_r, label));
                    }
                }
            }

            let mut hard_obstacles = collect_xy_hard_obstacles(ctx, &[], pending_labels.len());
            let mut primary_label_boxes = Vec::with_capacity(pending_labels.len());
            let mut placed_leaders: Vec<Segment2D> = Vec::new();
            {
                let label_env = PointLabelEnv {
                    plot_aabb,
                    viewport_aabb,
                    series_obstacles: &series_obstacles,
                };
                for (cx, cy, anchor_r, label) in pending_labels {
                    place_perimeter_point_label(
                        ctx,
                        label,
                        PointLabelPlacement {
                            anchor: (cx, cy),
                            anchor_r,
                            label_gap,
                            env: label_env,
                        },
                        &mut hard_obstacles,
                        &mut placed_leaders,
                        &mut primary_label_boxes,
                    )?;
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
