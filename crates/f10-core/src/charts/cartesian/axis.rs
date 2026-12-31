//! Cartesian forecast-zone shading, gridlines, axis spines, ticks, and axis labels.

use crate::charts::legend::FrameSpacing;
use crate::charts::scales::{BandScale, LinearScale, NiceLinearDomain, NumericScale};
use crate::charts::scene::{
    ChartError, ChartPrimitive, ChartStroke, ChartText, ChartTextAnchor, ChartTextBaseline,
    ChartTextRenderStyle, LabeledRect, MeasuredMultilineText, TextBoxMetrics, chart_text_aabb,
    layout_multiline_text, point_from_f64, pt_from_f64, pt_non_neg_from_f64,
};
use crate::charts::tag::{ChartChromeKind, ChartTag};
use crate::charts::theme::{ChartTheme, resolve_legible_label_color};
use crate::geometry::{Point, Rect};
use crate::spec::{ChartVisibility, StrokeStyle, XAxisPosition};

use super::layout::MeasuredFrameMetrics;
use super::{
    AXIS_LABEL_WEIGHT, AXIS_LINE_WIDTH_PT, CartesianChrome, CartesianFrameSpec, ChartOrientation,
    FORECAST_TICK_WEIGHT, SolvedPlotBox, TICK_WEIGHT, effective_category_tick_step,
    should_render_category_tick,
};

pub(super) const GRIDLINE_WIDTH_PT: f64 = 0.5;

pub(super) fn forecast_zone_rect(
    orientation: ChartOrientation,
    plot_box: Rect,
    category_scale: &BandScale,
    forecast_start: usize,
) -> Result<Option<Rect>, ChartError> {
    let Some(start_pos) = category_scale.slot_start(forecast_start) else {
        return Ok(None);
    };
    let px = f64::from(plot_box.x().get());
    let py = f64::from(plot_box.y().get());
    let pw = f64::from(plot_box.width().get());
    let ph = f64::from(plot_box.height().get());

    match orientation {
        ChartOrientation::Vertical => {
            let x0 = f64::from(start_pos.get());
            let w = (px + pw - x0).max(0.0);
            if w <= 0.0 || ph <= 0.0 {
                return Ok(None);
            }
            Ok(Some(Rect::new(
                start_pos,
                plot_box.y(),
                pt_non_neg_from_f64("forecast_zone.width", w)?,
                plot_box.height(),
            )?))
        }
        ChartOrientation::Horizontal => {
            let y0 = f64::from(start_pos.get());
            let h = (py + ph - y0).max(0.0);
            if pw <= 0.0 || h <= 0.0 {
                return Ok(None);
            }
            Ok(Some(Rect::new(
                plot_box.x(),
                start_pos,
                plot_box.width(),
                pt_non_neg_from_f64("forecast_zone.height", h)?,
            )?))
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub(super) struct GridlineSkips {
    pub(super) min: bool,
    pub(super) max: bool,
    pub(super) zero: bool,
}

pub(super) fn emit_horizontal_value_gridlines(
    primitives: &mut Vec<ChartPrimitive>,
    plot_box: Rect,
    ticks: &[f64],
    y_scale: NumericScale,
    grid_stroke: ChartStroke,
    skips: GridlineSkips,
) -> Result<(), ChartError> {
    let (domain_min, domain_max) = y_scale.domain();
    let right = f64::from(plot_box.x().get()) + f64::from(plot_box.width().get());
    for &tick in ticks {
        let y = y_scale.map(tick)?;
        if (skips.min && tick == domain_min)
            || (skips.max && tick == domain_max)
            || (skips.zero && tick == 0.0)
        {
            continue;
        }
        primitives.push(ChartPrimitive::Line {
            start: Point { x: plot_box.x(), y },
            end: Point {
                x: pt_from_f64("grid.right", right)?,
                y,
            },
            stroke: grid_stroke,
        });
    }
    Ok(())
}

pub(super) fn emit_vertical_value_gridlines(
    primitives: &mut Vec<ChartPrimitive>,
    plot_box: Rect,
    ticks: &[f64],
    x_scale: NumericScale,
    grid_stroke: ChartStroke,
    skips: GridlineSkips,
) -> Result<(), ChartError> {
    let (domain_min, domain_max) = x_scale.domain();
    let bottom = f64::from(plot_box.y().get()) + f64::from(plot_box.height().get());
    for &tick in ticks {
        let x = x_scale.map(tick)?;
        if (skips.min && tick == domain_min)
            || (skips.max && tick == domain_max)
            || (skips.zero && tick == 0.0)
        {
            continue;
        }
        primitives.push(ChartPrimitive::Line {
            start: Point { x, y: plot_box.y() },
            end: Point {
                x,
                y: pt_from_f64("grid.bottom", bottom)?,
            },
            stroke: grid_stroke,
        });
    }
    Ok(())
}

pub(super) fn emit_bottom_spine(
    primitives: &mut Vec<ChartPrimitive>,
    plot_box: Rect,
    axis_stroke: ChartStroke,
) -> Result<(), ChartError> {
    let px = f64::from(plot_box.x().get());
    let py = f64::from(plot_box.y().get());
    let right = px + f64::from(plot_box.width().get());
    let bottom = py + f64::from(plot_box.height().get());
    primitives.push(ChartPrimitive::Line {
        start: point_from_f64("axis.start", px, bottom)?,
        end: point_from_f64("axis.end", right, bottom)?,
        stroke: axis_stroke,
    });
    Ok(())
}

pub(super) fn emit_top_spine(
    primitives: &mut Vec<ChartPrimitive>,
    plot_box: Rect,
    axis_stroke: ChartStroke,
) -> Result<(), ChartError> {
    let px = f64::from(plot_box.x().get());
    let py = f64::from(plot_box.y().get());
    let right = px + f64::from(plot_box.width().get());
    primitives.push(ChartPrimitive::Line {
        start: point_from_f64("axis.start", px, py)?,
        end: point_from_f64("axis.end", right, py)?,
        stroke: axis_stroke,
    });
    Ok(())
}

pub(super) fn emit_left_spine(
    primitives: &mut Vec<ChartPrimitive>,
    plot_box: Rect,
    axis_stroke: ChartStroke,
) -> Result<(), ChartError> {
    let px = f64::from(plot_box.x().get());
    let py = f64::from(plot_box.y().get());
    let bottom = py + f64::from(plot_box.height().get());
    primitives.push(ChartPrimitive::Line {
        start: point_from_f64("axis.start", px, py)?,
        end: point_from_f64("axis.end", px, bottom)?,
        stroke: axis_stroke,
    });
    Ok(())
}

pub(super) fn emit_horizontal_zero_baseline_line(
    primitives: &mut Vec<ChartPrimitive>,
    plot_box: Rect,
    y_scale: &LinearScale,
    axis_stroke: ChartStroke,
) -> Result<(), ChartError> {
    let right = f64::from(plot_box.x().get()) + f64::from(plot_box.width().get());
    let y_zero = y_scale.map(0.0)?;
    primitives.push(ChartPrimitive::Line {
        start: Point {
            x: plot_box.x(),
            y: y_zero,
        },
        end: Point {
            x: pt_from_f64("zero.right", right)?,
            y: y_zero,
        },
        stroke: axis_stroke,
    });
    Ok(())
}

pub(super) fn emit_vertical_zero_baseline_line(
    primitives: &mut Vec<ChartPrimitive>,
    plot_box: Rect,
    x_scale: &LinearScale,
    axis_stroke: ChartStroke,
) -> Result<(), ChartError> {
    let bottom = f64::from(plot_box.y().get()) + f64::from(plot_box.height().get());
    let x_zero = x_scale.map(0.0)?;
    primitives.push(ChartPrimitive::Line {
        start: Point {
            x: x_zero,
            y: plot_box.y(),
        },
        end: Point {
            x: x_zero,
            y: pt_from_f64("zero.bottom", bottom)?,
        },
        stroke: axis_stroke,
    });
    Ok(())
}

pub(super) fn emit_gridlines_and_axes(
    primitives: &mut Vec<ChartPrimitive>,
    orientation: ChartOrientation,
    chrome: CartesianChrome,
    plot_box: Rect,
    domain: &NiceLinearDomain,
    value_scale: &LinearScale,
    theme: &ChartTheme,
) -> Result<(), ChartError> {
    let grid_stroke = ChartStroke {
        color: theme.grid_color,
        width: pt_non_neg_from_f64("grid.width", GRIDLINE_WIDTH_PT)?,
        style: StrokeStyle::Solid,
    };
    let axis_stroke = ChartStroke {
        color: theme.axis_color,
        width: pt_non_neg_from_f64("axis.width", AXIS_LINE_WIDTH_PT)?,
        style: StrokeStyle::Solid,
    };

    let mut grid_primitives = Vec::new();
    let mut spine_primitives = Vec::new();
    let emit_spine = match chrome.axis_spine {
        ChartVisibility::Visible => true,
        ChartVisibility::Hidden => false,
    };
    let emit_zero = match chrome.zero_baseline {
        ChartVisibility::Visible => {
            domain.min <= 0.0 && domain.max >= 0.0 && !(emit_spine && domain.min == 0.0)
        }
        ChartVisibility::Hidden => false,
    };
    match orientation {
        ChartOrientation::Vertical => {
            match chrome.gridlines {
                ChartVisibility::Visible => {
                    emit_horizontal_value_gridlines(
                        &mut grid_primitives,
                        plot_box,
                        &domain.ticks,
                        NumericScale::Linear(*value_scale),
                        grid_stroke,
                        GridlineSkips {
                            min: emit_spine,
                            max: false,
                            zero: emit_zero,
                        },
                    )?;
                }
                ChartVisibility::Hidden => {}
            }
            if emit_spine {
                emit_bottom_spine(&mut spine_primitives, plot_box, axis_stroke)?;
            }
            if emit_zero {
                emit_horizontal_zero_baseline_line(
                    &mut spine_primitives,
                    plot_box,
                    value_scale,
                    axis_stroke,
                )?;
            }
        }
        ChartOrientation::Horizontal => {
            match chrome.gridlines {
                ChartVisibility::Visible => {
                    emit_vertical_value_gridlines(
                        &mut grid_primitives,
                        plot_box,
                        &domain.ticks,
                        NumericScale::Linear(*value_scale),
                        grid_stroke,
                        GridlineSkips {
                            min: emit_spine,
                            max: false,
                            zero: emit_zero,
                        },
                    )?;
                }
                ChartVisibility::Hidden => {}
            }
            if emit_spine {
                emit_left_spine(&mut spine_primitives, plot_box, axis_stroke)?;
            }
            if emit_zero {
                emit_vertical_zero_baseline_line(
                    &mut spine_primitives,
                    plot_box,
                    value_scale,
                    axis_stroke,
                )?;
            }
        }
    }
    ChartPrimitive::push_tagged(
        primitives,
        ChartTag::Chrome(ChartChromeKind::Grid),
        grid_primitives,
    );
    ChartPrimitive::push_tagged(
        primitives,
        ChartTag::Chrome(ChartChromeKind::Axis),
        spine_primitives,
    );

    Ok(())
}

pub(super) struct AxisRenderEnv<'a> {
    pub(super) spec: &'a CartesianFrameSpec,
    pub(super) solved: &'a SolvedPlotBox,
    pub(super) category_scale: &'a BandScale,
    pub(super) value_scale: &'a LinearScale,
    pub(super) secondary_value_scale: Option<&'a LinearScale>,
    pub(super) metrics: &'a MeasuredFrameMetrics,
    pub(super) spacing: FrameSpacing,
    pub(super) theme: &'a ChartTheme,
}

#[derive(Debug, Clone, Copy, Default)]
pub(super) struct EmittedAxisLabelBoxes {
    pub(super) primary: Option<Rect>,
    pub(super) secondary: Option<Rect>,
}

pub(super) fn push_frame_text(
    primitives: &mut Vec<ChartPrimitive>,
    label_boxes: &mut Vec<Rect>,
    text: ChartText,
    metrics: Option<TextBoxMetrics>,
) -> Result<Option<Rect>, ChartError> {
    let emitted_box = if let Some(m) = metrics {
        let rect = chart_text_aabb(text.position, text.anchor, text.baseline, m)?;
        label_boxes.push(rect);
        Some(rect)
    } else {
        None
    };
    primitives.push(ChartPrimitive::Text(text));
    Ok(emitted_box)
}

struct FrameTextPlacement {
    position: Point,
    anchor: ChartTextAnchor,
    baseline: ChartTextBaseline,
}

fn push_frame_multiline_text(
    primitives: &mut Vec<ChartPrimitive>,
    label_boxes: &mut Vec<Rect>,
    measured: Option<&MeasuredMultilineText>,
    fallback_content: &str,
    placement: FrameTextPlacement,
    style: ChartTextRenderStyle,
) -> Result<Option<Rect>, ChartError> {
    if let Some(m) = measured {
        let (leaves, rect) = layout_multiline_text(
            m,
            placement.position,
            placement.anchor,
            placement.baseline,
            style,
        )?;
        label_boxes.push(rect);
        primitives.extend(leaves);
        Ok(Some(rect))
    } else {
        primitives.push(ChartPrimitive::Text(ChartText {
            content: fallback_content.to_owned(),
            position: placement.position,
            anchor: placement.anchor,
            baseline: placement.baseline,
            size: style.size,
            weight: style.weight,
            italic: style.italic,
            tnum: style.tnum,
            color: style.color,
            #[cfg(any(feature = "raster", test))]
            numeric: None,
        }));
        Ok(None)
    }
}

pub(super) fn emit_axis_labels_and_ticks(
    primitives: &mut Vec<ChartPrimitive>,
    label_boxes: &mut Vec<Rect>,
    category_tick_boxes: &mut Vec<LabeledRect>,
    env: &AxisRenderEnv<'_>,
) -> Result<EmittedAxisLabelBoxes, ChartError> {
    let plot_box = env.solved.plot_box;
    let typo = env.solved.resolved_viewport.typography;
    let px = f64::from(plot_box.x().get());
    let py = f64::from(plot_box.y().get());
    let pw = f64::from(plot_box.width().get());
    let bottom = py + f64::from(plot_box.height().get());
    let top_pad_f64 = f64::from(env.spec.top_pad.get());
    let bottom_pad_f64 = f64::from(env.spec.bottom_pad.get());
    let right_pad_f64 = f64::from(env.spec.right_pad.get());
    let left_pad_f64 = f64::from(env.spec.left_pad.get());
    let x_tick_mark_len = match env.spec.chrome.tick_marks {
        ChartVisibility::Visible => env.spacing.tick_mark_len,
        ChartVisibility::Hidden => 0.0,
    };
    let tick_mark_stroke = ChartStroke {
        color: env.theme.axis_color,
        width: pt_non_neg_from_f64("tick_mark.width", AXIS_LINE_WIDTH_PT)?,
        style: StrokeStyle::Solid,
    };
    let active_axis_label = env.spec.axis_label.as_deref();
    let forecast_tick_color = resolve_legible_label_color(
        env.spec
            .forecast_tick_color
            .unwrap_or(env.theme.forecast_color),
        env.theme.marker_halo_color,
        env.theme.label_color,
    );
    let mut emitted_axis_labels = EmittedAxisLabelBoxes::default();

    match env.spec.orientation {
        ChartOrientation::Vertical => {
            match env.spec.chrome.value_axis {
                ChartVisibility::Visible => {
                    let tick_x = pt_from_f64("tick.x", px - left_pad_f64 - env.spacing.tick_gap)?;
                    for (idx, (&tick_val, label)) in env
                        .solved
                        .domain
                        .ticks
                        .iter()
                        .zip(env.solved.formatted_ticks.iter())
                        .enumerate()
                    {
                        let y = env.value_scale.map(tick_val)?;
                        push_frame_text(
                            primitives,
                            label_boxes,
                            ChartText {
                                content: label.clone(),
                                position: Point { x: tick_x, y },
                                anchor: ChartTextAnchor::End,
                                baseline: ChartTextBaseline::CapCenter,
                                size: typo.tick_size,
                                weight: TICK_WEIGHT,
                                italic: false,
                                tnum: true,
                                color: env.theme.muted_label_color,
                                #[cfg(any(feature = "raster", test))]
                                numeric: None,
                            },
                            env.metrics.value_tick_metrics.get(idx).copied(),
                        )?;
                    }
                }
                ChartVisibility::Hidden => {}
            }

            let cat_bottom_offset = if bottom_pad_f64 > 0.0 {
                bottom_pad_f64.max(x_tick_mark_len) + env.metrics.max_cat_above_cap
            } else {
                x_tick_mark_len
            };
            let cat_y = pt_from_f64(
                "category.y",
                bottom + cat_bottom_offset + env.spacing.tick_gap,
            )?;
            let cat_step = effective_category_tick_step(env.spec);
            let tick_y0 = pt_from_f64("tick_mark.y0", bottom)?;
            let tick_y1 = pt_from_f64("tick_mark.y1", bottom + x_tick_mark_len)?;
            for (idx, cat) in env.spec.categories.iter().enumerate() {
                if !should_render_category_tick(idx, cat_step) {
                    continue;
                }
                if let Some(cx) = env.category_scale.center(idx) {
                    match env.spec.chrome.tick_marks {
                        ChartVisibility::Visible => {
                            primitives.push(ChartPrimitive::Line {
                                start: Point { x: cx, y: tick_y0 },
                                end: Point { x: cx, y: tick_y1 },
                                stroke: tick_mark_stroke,
                            });
                        }
                        ChartVisibility::Hidden => {}
                    }
                    let is_forecast = env.spec.forecast_start.is_some_and(|fs| idx >= fs);
                    let (weight, color) = if is_forecast {
                        (FORECAST_TICK_WEIGHT, forecast_tick_color)
                    } else {
                        (TICK_WEIGHT, env.theme.label_color)
                    };
                    let emitted = push_frame_multiline_text(
                        primitives,
                        label_boxes,
                        env.metrics
                            .category_metrics
                            .get(idx)
                            .and_then(Option::as_ref),
                        cat,
                        FrameTextPlacement {
                            position: Point { x: cx, y: cat_y },
                            anchor: ChartTextAnchor::Middle,
                            baseline: ChartTextBaseline::Hanging,
                        },
                        ChartTextRenderStyle {
                            size: typo.tick_size,
                            weight,
                            italic: false,
                            tnum: false,
                            color,
                        },
                    )?;
                    if let Some(rect) = emitted {
                        category_tick_boxes.push(LabeledRect {
                            rect,
                            text: cat.clone(),
                        });
                    }
                }
            }

            if let Some(axis_label) = active_axis_label {
                let label_y = env.spacing.pad_outer + env.metrics.top_legend_h;
                emitted_axis_labels.primary = push_frame_text(
                    primitives,
                    label_boxes,
                    ChartText {
                        content: axis_label.to_owned(),
                        position: Point {
                            x: plot_box.x(),
                            y: pt_from_f64("axis_label.y", label_y)?,
                        },
                        anchor: ChartTextAnchor::Start,
                        baseline: ChartTextBaseline::Hanging,
                        size: typo.axis_label_size,
                        weight: AXIS_LABEL_WEIGHT,
                        italic: false,
                        tnum: false,
                        color: env.theme.muted_label_color,
                        #[cfg(any(feature = "raster", test))]
                        numeric: None,
                    },
                    env.metrics.axis_label_metric,
                )?;
            }

            if let (Some(secondary), Some(sec_domain), Some(sec_ticks), Some(sec_scale)) = (
                env.spec.secondary_axis.as_ref(),
                env.solved.secondary_domain.as_ref(),
                env.solved.secondary_formatted_ticks.as_ref(),
                env.secondary_value_scale,
            ) {
                let sec_color = resolve_legible_label_color(
                    secondary.color,
                    env.theme.marker_halo_color,
                    env.theme.label_color,
                );
                let sec_tick_x = pt_from_f64(
                    "secondary_tick.x",
                    px + pw + right_pad_f64 + env.spacing.tick_gap,
                )?;
                for (idx, (&tick_val, label)) in
                    sec_domain.ticks.iter().zip(sec_ticks.iter()).enumerate()
                {
                    let y = sec_scale.map(tick_val)?;
                    push_frame_text(
                        primitives,
                        label_boxes,
                        ChartText {
                            content: label.clone(),
                            position: Point { x: sec_tick_x, y },
                            anchor: ChartTextAnchor::Start,
                            baseline: ChartTextBaseline::CapCenter,
                            size: typo.tick_size,
                            weight: TICK_WEIGHT,
                            italic: false,
                            tnum: true,
                            color: sec_color,
                            #[cfg(any(feature = "raster", test))]
                            numeric: None,
                        },
                        env.metrics.secondary_value_tick_metrics.get(idx).copied(),
                    )?;
                }

                if let Some(sec_axis_label) = secondary.axis_label.as_deref() {
                    let plot_right = plot_box.right().ok_or_else(|| ChartError::InvalidInput {
                        field: "plot_box",
                        message: "plot_box right edge overflowed f32".to_owned(),
                    })?;
                    let label_y = env.spacing.pad_outer + env.metrics.top_legend_h;
                    emitted_axis_labels.secondary = push_frame_text(
                        primitives,
                        label_boxes,
                        ChartText {
                            content: sec_axis_label.to_owned(),
                            position: Point {
                                x: plot_right,
                                y: pt_from_f64("secondary_axis_label.y", label_y)?,
                            },
                            anchor: ChartTextAnchor::End,
                            baseline: ChartTextBaseline::Hanging,
                            size: typo.axis_label_size,
                            weight: AXIS_LABEL_WEIGHT,
                            italic: false,
                            tnum: false,
                            color: sec_color,
                            #[cfg(any(feature = "raster", test))]
                            numeric: None,
                        },
                        env.metrics.secondary_axis_label_metric,
                    )?;
                }
            }
        }
        ChartOrientation::Horizontal => {
            match env.spec.chrome.value_axis {
                ChartVisibility::Visible => {
                    let (tick_y, baseline, tick_mark_y0, tick_mark_y1) = match env
                        .spec
                        .chrome
                        .x_axis_position
                    {
                        XAxisPosition::Bottom => (
                            pt_from_f64(
                                "tick.y",
                                bottom + bottom_pad_f64 + x_tick_mark_len + env.spacing.tick_gap,
                            )?,
                            ChartTextBaseline::Hanging,
                            pt_from_f64("tick_mark.y0", bottom)?,
                            pt_from_f64("tick_mark.y1", bottom + x_tick_mark_len)?,
                        ),
                        XAxisPosition::Top => (
                            pt_from_f64(
                                "tick.y",
                                py - top_pad_f64
                                    - x_tick_mark_len
                                    - env.spacing.tick_gap
                                    - env.metrics.value_tick_max_descent,
                            )?,
                            ChartTextBaseline::Alphabetic,
                            pt_from_f64("tick_mark.y0", py)?,
                            pt_from_f64("tick_mark.y1", py - x_tick_mark_len)?,
                        ),
                    };
                    for (idx, (&tick_val, label)) in env
                        .solved
                        .domain
                        .ticks
                        .iter()
                        .zip(env.solved.formatted_ticks.iter())
                        .enumerate()
                    {
                        let x = env.value_scale.map(tick_val)?;
                        match env.spec.chrome.tick_marks {
                            ChartVisibility::Visible => {
                                primitives.push(ChartPrimitive::Line {
                                    start: Point { x, y: tick_mark_y0 },
                                    end: Point { x, y: tick_mark_y1 },
                                    stroke: tick_mark_stroke,
                                });
                            }
                            ChartVisibility::Hidden => {}
                        }
                        push_frame_text(
                            primitives,
                            label_boxes,
                            ChartText {
                                content: label.clone(),
                                position: Point { x, y: tick_y },
                                anchor: ChartTextAnchor::Middle,
                                baseline,
                                size: typo.tick_size,
                                weight: TICK_WEIGHT,
                                italic: false,
                                tnum: true,
                                color: env.theme.muted_label_color,
                                #[cfg(any(feature = "raster", test))]
                                numeric: None,
                            },
                            env.metrics.value_tick_metrics.get(idx).copied(),
                        )?;
                    }
                }
                ChartVisibility::Hidden => {}
            }

            let cat_x = pt_from_f64("category.x", px - left_pad_f64 - env.spacing.tick_gap)?;
            for (idx, cat) in env.spec.categories.iter().enumerate() {
                if let Some(cy) = env.category_scale.center(idx) {
                    let is_forecast = env.spec.forecast_start.is_some_and(|fs| idx >= fs);
                    let (weight, color) = if is_forecast {
                        (FORECAST_TICK_WEIGHT, forecast_tick_color)
                    } else {
                        (TICK_WEIGHT, env.theme.label_color)
                    };
                    let emitted = push_frame_multiline_text(
                        primitives,
                        label_boxes,
                        env.metrics
                            .category_metrics
                            .get(idx)
                            .and_then(Option::as_ref),
                        cat,
                        FrameTextPlacement {
                            position: Point { x: cat_x, y: cy },
                            anchor: ChartTextAnchor::End,
                            baseline: ChartTextBaseline::CapCenter,
                        },
                        ChartTextRenderStyle {
                            size: typo.tick_size,
                            weight,
                            italic: false,
                            tnum: false,
                            color,
                        },
                    )?;
                    if let Some(rect) = emitted {
                        category_tick_boxes.push(LabeledRect {
                            rect,
                            text: cat.clone(),
                        });
                    }
                }
            }

            if let Some(axis_label) = active_axis_label {
                let label_x = px + 0.5 * pw;
                let label_y = match env.spec.chrome.x_axis_position {
                    XAxisPosition::Bottom => {
                        let tick_band = match env.spec.chrome.value_axis {
                            ChartVisibility::Visible => {
                                x_tick_mark_len + env.spacing.tick_gap + env.metrics.value_tick_h
                            }
                            ChartVisibility::Hidden => 0.0,
                        };
                        bottom + bottom_pad_f64 + tick_band + env.spacing.axis_label_gap
                    }
                    XAxisPosition::Top => env.spacing.pad_outer + env.metrics.top_legend_h,
                };
                emitted_axis_labels.primary = push_frame_text(
                    primitives,
                    label_boxes,
                    ChartText {
                        content: axis_label.to_owned(),
                        position: point_from_f64("axis_label", label_x, label_y)?,
                        anchor: ChartTextAnchor::Middle,
                        baseline: ChartTextBaseline::Hanging,
                        size: typo.axis_label_size,
                        weight: AXIS_LABEL_WEIGHT,
                        italic: false,
                        tnum: false,
                        color: env.theme.muted_label_color,
                        #[cfg(any(feature = "raster", test))]
                        numeric: None,
                    },
                    env.metrics.axis_label_metric,
                )?;
            }
        }
    }

    Ok(emitted_axis_labels)
}
