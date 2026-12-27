//! Cartesian `plotBox` margin solver, frame input validation, and tick/label measurement.

use crate::charts::legend::{
    FrameMargins, FrameSpacing, LEGEND_WEIGHT, LegendEntry, LegendGridLayout, LegendGridMode,
    ViewportDensity, clamp_plot_box, measure_legend_grid_with_mode, measured_line_height,
    validate_legend_entries,
};
use crate::charts::scales::{
    format_ticks_with_mode, validate_categories, validate_optional_chart_text,
};
use crate::charts::scene::{
    ChartError, ChartViewport, MeasuredMultilineText, TextBoxMetrics, measure_multiline_text,
};
use crate::charts::theme::ChartTheme;
use crate::geometry::{GeometryError, GeometryErrorKind, Pt};
use crate::spec::{ChartVisibility, XAxisPosition};
use crate::text::{FontMeasurer, MissingGlyph, TextMeasureStyle};

use super::legend::compute_corner_legend_card;
use super::{
    AXIS_LABEL_WEIGHT, CartesianFrameSpec, ChartLegendLoc, ChartOrientation, FORECAST_TICK_WEIGHT,
    SolvedPlotBox, TICK_WEIGHT, effective_category_tick_step, max_ticks_for_compact,
    should_render_category_tick, solve_value_domain, validate_forecast_start,
};

#[derive(Debug, Clone)]
pub(super) struct MeasuredFrameMetrics {
    pub(super) value_tick_h: f64,
    pub(super) value_tick_max_descent: f64,
    pub(super) max_cat_above_cap: f64,
    pub(super) top_legend_h: f64,
    pub(super) value_tick_metrics: Vec<TextBoxMetrics>,
    pub(super) secondary_value_tick_metrics: Vec<TextBoxMetrics>,
    pub(super) category_metrics: Vec<Option<MeasuredMultilineText>>,
    pub(super) axis_label_metric: Option<TextBoxMetrics>,
    pub(super) secondary_axis_label_metric: Option<TextBoxMetrics>,
    pub(super) legend_label_metrics: Vec<TextBoxMetrics>,
}

pub(super) struct InternalPlotBox {
    pub(super) solved: SolvedPlotBox,
    pub(super) missing_glyphs: Vec<MissingGlyph>,
    pub(super) metrics: MeasuredFrameMetrics,
    pub(super) legend_grid: Option<LegendGridLayout>,
}

pub(super) fn solve_plot_box_internal(
    spec: &CartesianFrameSpec,
    viewport: ChartViewport,
    theme: &ChartTheme,
    fonts: &dyn FontMeasurer,
) -> Result<InternalPlotBox, ChartError> {
    let resolved_viewport = theme.resolve_viewport(viewport)?;
    validate_frame_spec(spec)?;

    let max_ticks = match spec.orientation {
        ChartOrientation::Vertical => max_ticks_for_compact(resolved_viewport.is_short),
        ChartOrientation::Horizontal => max_ticks_for_compact(resolved_viewport.is_narrow),
    };

    let domain = solve_value_domain(
        &spec.domain_values,
        &spec.extra_domain_values,
        spec.domain_mode,
        spec.explicit_lim,
        max_ticks,
    )?;
    let formatted_ticks =
        format_ticks_with_mode(&domain, spec.value_fmt.as_ref(), spec.chrome.tick_units)?;

    let (secondary_domain, secondary_formatted_ticks) =
        if let Some(secondary) = &spec.secondary_axis {
            let sec_domain = solve_value_domain(
                &secondary.domain_values,
                &[],
                secondary.domain_mode,
                secondary.explicit_lim,
                max_ticks,
            )?;
            let sec_ticks = format_ticks_with_mode(
                &sec_domain,
                secondary.value_fmt.as_ref(),
                spec.chrome.tick_units,
            )?;
            (Some(sec_domain), Some(sec_ticks))
        } else {
            (None, None)
        };

    let legend_loc = if spec.legend_entries.is_empty() {
        ChartLegendLoc::None
    } else {
        spec.legend_loc.unwrap_or(ChartLegendLoc::Top)
    };
    let active_axis_label = spec.axis_label.as_deref();
    let active_secondary_axis_label = spec
        .secondary_axis
        .as_ref()
        .and_then(|sec| sec.axis_label.as_deref());

    let family_refs: Vec<&str> = theme.font_families.iter().map(String::as_str).collect();
    let typo = resolved_viewport.typography;
    let spacing = FrameSpacing::for_density(ViewportDensity::from_resolved(resolved_viewport));

    let value_tick_style = TextMeasureStyle {
        families: &family_refs,
        size: typo.tick_size,
        weight: TICK_WEIGHT,
        italic: false,
        letter_spacing: Pt::ZERO,
        tnum: true,
    };
    let category_tick_style = TextMeasureStyle {
        families: &family_refs,
        size: typo.tick_size,
        weight: TICK_WEIGHT,
        italic: false,
        letter_spacing: Pt::ZERO,
        tnum: false,
    };
    let axis_label_style = TextMeasureStyle {
        families: &family_refs,
        size: typo.axis_label_size,
        weight: AXIS_LABEL_WEIGHT,
        italic: false,
        letter_spacing: Pt::ZERO,
        tnum: false,
    };
    let legend_style = TextMeasureStyle {
        families: &family_refs,
        size: typo.legend_size,
        weight: LEGEND_WEIGHT,
        italic: false,
        letter_spacing: Pt::ZERO,
        tnum: false,
    };

    let mut missing_glyphs = Vec::new();

    // 1. Measure formatted value ticks (`tnum: true`) iff `value_axis == Visible`.
    let measured_value_ticks = match spec.chrome.value_axis {
        ChartVisibility::Visible => measure_value_ticks(
            &formatted_ticks,
            &value_tick_style,
            fonts,
            &mut missing_glyphs,
        ),
        ChartVisibility::Hidden => MeasuredTicks::empty(),
    };
    let max_value_tick_w = measured_value_ticks.max_w;
    let first_value_tick_w = measured_value_ticks.first_w;
    let last_value_tick_w = measured_value_ticks.last_w;
    let value_tick_h = measured_value_ticks.max_h;
    let value_tick_max_descent = measured_value_ticks.max_descent;
    let top_tick_band_h = measured_value_ticks.top_tick_band_h();
    let value_tick_metrics = measured_value_ticks.metrics;

    // 1b. Measure optional secondary right-hand value ticks (`tnum: true`) before `too_small`.
    let mut max_secondary_tick_w = 0.0_f64;
    let mut secondary_value_tick_h = 0.0_f64;
    let mut secondary_value_tick_metrics = Vec::new();
    if let Some(sec_ticks) = &secondary_formatted_ticks {
        secondary_value_tick_metrics.reserve(sec_ticks.len());
        secondary_value_tick_h = f64::from(typo.tick_size.get());
        for label in sec_ticks {
            let measured = fonts.measure_text(label, &value_tick_style);
            secondary_value_tick_metrics.push(TextBoxMetrics::from_measured(&measured));
            let w = f64::from(measured.width.get());
            let h = measured_line_height(&measured, typo.tick_size);
            max_secondary_tick_w = max_secondary_tick_w.max(w);
            secondary_value_tick_h = secondary_value_tick_h.max(h);
            missing_glyphs.extend(measured.missing_glyphs);
        }
    }

    // 2. Measure rendered category labels (measuring forecast ticks at `FORECAST_TICK_WEIGHT`).
    let forecast_category_tick_style = TextMeasureStyle {
        weight: FORECAST_TICK_WEIGHT,
        ..category_tick_style
    };
    let cat_step = effective_category_tick_step(spec);
    let mut max_cat_w = 0.0_f64;
    let mut cat_h = f64::from(typo.tick_size.get());
    let mut max_cat_above_cap = 0.0_f64;
    let mut category_metrics = Vec::with_capacity(spec.categories.len());
    for (idx, cat) in spec.categories.iter().enumerate() {
        if !should_render_category_tick(idx, cat_step) {
            category_metrics.push(None);
            continue;
        }
        let style = if spec.forecast_start.is_some_and(|fs| idx >= fs) {
            &forecast_category_tick_style
        } else {
            &category_tick_style
        };
        let measured = measure_multiline_text(cat, style, fonts, &mut missing_glyphs)?;
        let block = measured.block;
        let w = f64::from(block.width.get());
        let h = block.line_height_pt(typo.tick_size);
        let above_cap = block.first_above_cap_pt();
        category_metrics.push(Some(measured));
        max_cat_w = max_cat_w.max(w);
        cat_h = cat_h.max(h);
        max_cat_above_cap = max_cat_above_cap.max(above_cap);
    }

    // 3. Measure optional primary and secondary axis labels before `too_small`.
    let (axis_label_h, axis_label_metric) = if let Some(label) = active_axis_label {
        let measured = fonts.measure_text(label, &axis_label_style);
        let box_metric = TextBoxMetrics::from_measured(&measured);
        let h = measured_line_height(&measured, typo.axis_label_size);
        missing_glyphs.extend(measured.missing_glyphs);
        (h, Some(box_metric))
    } else {
        (0.0, None)
    };
    let (secondary_axis_label_h, secondary_axis_label_metric) =
        if let Some(label) = active_secondary_axis_label {
            let measured = fonts.measure_text(label, &axis_label_style);
            let box_metric = TextBoxMetrics::from_measured(&measured);
            let h = measured_line_height(&measured, typo.axis_label_size);
            missing_glyphs.extend(measured.missing_glyphs);
            (h, Some(box_metric))
        } else {
            (0.0, None)
        };

    // 4. Measure rendered legend entries.
    let vw = f64::from(viewport.width().get());
    let vh = f64::from(viewport.height().get());
    let (legend_grid, legend_label_metrics) = measure_legend_grid(
        &spec.legend_entries,
        legend_loc,
        spec.legend_ncol,
        vw,
        spacing,
        &legend_style,
        (fonts, &mut missing_glyphs),
    );

    let legend_block_h = legend_grid.as_ref().map_or(0.0, |grid| grid.total_height);
    let top_legend_h = match legend_loc {
        ChartLegendLoc::Top => legend_block_h + spacing.legend_gap,
        ChartLegendLoc::Bottom
        | ChartLegendLoc::UpperLeft
        | ChartLegendLoc::UpperRight
        | ChartLegendLoc::LowerLeft
        | ChartLegendLoc::LowerRight
        | ChartLegendLoc::None => 0.0,
    };
    let bottom_legend_h = match legend_loc {
        ChartLegendLoc::Bottom => spacing.legend_gap + legend_block_h,
        ChartLegendLoc::Top
        | ChartLegendLoc::UpperLeft
        | ChartLegendLoc::UpperRight
        | ChartLegendLoc::LowerLeft
        | ChartLegendLoc::LowerRight
        | ChartLegendLoc::None => 0.0,
    };

    let top_pad_f64 = f64::from(spec.top_pad.get());
    let bottom_pad_f64 = f64::from(spec.bottom_pad.get());
    let right_pad_f64 = f64::from(spec.right_pad.get());
    let left_pad_f64 = f64::from(spec.left_pad.get());
    let x_tick_mark_len = match spec.chrome.tick_marks {
        ChartVisibility::Visible => spacing.tick_mark_len,
        ChartVisibility::Hidden => 0.0,
    };
    let (margin_left, margin_right, margin_top, margin_bottom) = match spec.orientation {
        ChartOrientation::Vertical => {
            let has_any_axis_label =
                active_axis_label.is_some() || active_secondary_axis_label.is_some();
            let combined_axis_label_h = axis_label_h.max(secondary_axis_label_h);
            let axis_label_band = if has_any_axis_label {
                combined_axis_label_h + spacing.axis_label_gap
            } else {
                0.0
            };
            let effective_tick_h = value_tick_h.max(secondary_value_tick_h);
            let top_overhang = (0.5 * effective_tick_h).max(top_pad_f64);
            let top = spacing.pad_outer + top_legend_h + axis_label_band + top_overhang;
            let cat_bottom_offset = if bottom_pad_f64 > 0.0 {
                bottom_pad_f64.max(x_tick_mark_len) + max_cat_above_cap
            } else {
                x_tick_mark_len
            };
            let bottom = (cat_bottom_offset + spacing.tick_gap + cat_h).max(0.5 * effective_tick_h)
                + bottom_legend_h
                + spacing.pad_outer;
            let left = match spec.chrome.value_axis {
                ChartVisibility::Visible => {
                    spacing.pad_outer + max_value_tick_w + spacing.tick_gap + left_pad_f64
                }
                ChartVisibility::Hidden => spacing.pad_outer + left_pad_f64,
            };
            let right = if spec.secondary_axis.is_some() {
                spacing.pad_outer + right_pad_f64 + spacing.tick_gap + max_secondary_tick_w
            } else {
                spacing.pad_outer + right_pad_f64
            };
            (left, right, top, bottom)
        }
        ChartOrientation::Horizontal => {
            let left = spacing.pad_outer
                + (max_cat_w + spacing.tick_gap + left_pad_f64).max(0.5 * first_value_tick_w);
            let right = spacing.pad_outer + (0.5 * last_value_tick_w).max(right_pad_f64);
            let (top, bottom) = match spec.chrome.x_axis_position {
                XAxisPosition::Bottom => {
                    let tick_band = match spec.chrome.value_axis {
                        ChartVisibility::Visible => {
                            x_tick_mark_len + spacing.tick_gap + value_tick_h
                        }
                        ChartVisibility::Hidden => 0.0,
                    };
                    let axis_label_band = if active_axis_label.is_some() {
                        spacing.axis_label_gap + axis_label_h
                    } else {
                        0.0
                    };
                    let top = spacing.pad_outer + top_legend_h + top_pad_f64;
                    let bottom = bottom_pad_f64
                        + tick_band
                        + axis_label_band
                        + bottom_legend_h
                        + spacing.pad_outer;
                    (top, bottom)
                }
                XAxisPosition::Top => {
                    let tick_band = match spec.chrome.value_axis {
                        ChartVisibility::Visible => {
                            top_tick_band_h + spacing.tick_gap + x_tick_mark_len
                        }
                        ChartVisibility::Hidden => 0.0,
                    };
                    let axis_label_band = if active_axis_label.is_some() {
                        axis_label_h + spacing.axis_label_gap
                    } else {
                        0.0
                    };
                    let top = spacing.pad_outer
                        + top_legend_h
                        + axis_label_band
                        + tick_band
                        + top_pad_f64;
                    let bottom = bottom_pad_f64 + bottom_legend_h + spacing.pad_outer;
                    (top, bottom)
                }
            };
            (left, right, top, bottom)
        }
    };

    let (plot_box, raw_plot_width, raw_plot_height, too_small) = clamp_plot_box(
        vw,
        vh,
        FrameMargins {
            left: margin_left,
            right: margin_right,
            top: margin_top,
            bottom: margin_bottom,
        },
        theme,
    )?;

    let legend_card_box = if too_small {
        None
    } else if let Some(grid) = &legend_grid {
        compute_corner_legend_card(legend_loc, grid, plot_box, spacing)?
    } else {
        None
    };

    Ok(InternalPlotBox {
        solved: SolvedPlotBox {
            resolved_viewport,
            plot_box,
            raw_plot_width,
            raw_plot_height,
            too_small,
            domain,
            formatted_ticks,
            secondary_domain,
            secondary_formatted_ticks,
            legend_loc,
            legend_card_box,
        },
        missing_glyphs,
        metrics: MeasuredFrameMetrics {
            value_tick_h,
            value_tick_max_descent,
            max_cat_above_cap,
            top_legend_h,
            value_tick_metrics,
            secondary_value_tick_metrics,
            category_metrics,
            axis_label_metric,
            secondary_axis_label_metric,
            legend_label_metrics,
        },
        legend_grid,
    })
}

fn validate_frame_spec(spec: &CartesianFrameSpec) -> Result<(), ChartError> {
    validate_categories(&spec.categories)?;
    if !spec.band_padding.is_finite() || !(0.0..1.0).contains(&spec.band_padding) {
        return Err(ChartError::InvalidInput {
            field: "band_padding",
            message: format!(
                "must be finite and in [0.0, 1.0), got {}",
                spec.band_padding
            ),
        });
    }
    validate_frame_pads(spec.top_pad, spec.bottom_pad, spec.right_pad, spec.left_pad)?;
    validate_forecast_start(spec.forecast_start, spec.categories.len())?;
    validate_optional_chart_text("axis_label", spec.axis_label.as_deref())?;
    match spec.orientation {
        ChartOrientation::Vertical => match spec.chrome.x_axis_position {
            XAxisPosition::Bottom => {}
            XAxisPosition::Top => {
                return Err(ChartError::InvalidInput {
                    field: "chrome.x_axis_position",
                    message:
                        "x_axis_position Top is only supported for horizontal Cartesian orientation"
                            .to_owned(),
                });
            }
        },
        ChartOrientation::Horizontal => match (spec.chrome.value_axis, spec.chrome.tick_marks) {
            (ChartVisibility::Hidden, ChartVisibility::Visible) => {
                return Err(ChartError::InvalidInput {
                    field: "chrome.tick_marks",
                    message:
                        "tick_marks Visible cannot be used when value_axis is Hidden on horizontal Cartesian orientation"
                            .to_owned(),
                });
            }
            (ChartVisibility::Visible, ChartVisibility::Visible | ChartVisibility::Hidden)
            | (ChartVisibility::Hidden, ChartVisibility::Hidden) => {}
        },
    }
    if spec.category_tick_step.is_some() {
        match spec.orientation {
            ChartOrientation::Vertical => {}
            ChartOrientation::Horizontal => {
                return Err(ChartError::InvalidInput {
                    field: "category_tick_step",
                    message:
                        "category_tick_step is only supported for vertical Cartesian orientation"
                            .to_owned(),
                });
            }
        }
    }
    if let Some(secondary) = &spec.secondary_axis {
        match spec.orientation {
            ChartOrientation::Vertical => {}
            ChartOrientation::Horizontal => {
                return Err(ChartError::InvalidInput {
                    field: "secondary_axis",
                    message: "secondary_axis is only supported for vertical Cartesian orientation"
                        .to_owned(),
                });
            }
        }
        validate_optional_chart_text("secondary_axis.axis_label", secondary.axis_label.as_deref())?;
    }
    validate_legend_entries(&spec.legend_entries)?;
    Ok(())
}

pub(super) struct MeasuredTicks {
    pub(super) max_w: f64,
    pub(super) first_w: f64,
    pub(super) last_w: f64,
    pub(super) max_h: f64,
    pub(super) max_ascent: f64,
    pub(super) max_descent: f64,
    pub(super) max_cap_center_top: f64,
    pub(super) max_cap_center_bottom: f64,
    pub(super) metrics: Vec<TextBoxMetrics>,
}

impl MeasuredTicks {
    pub(super) const fn empty() -> Self {
        Self {
            max_w: 0.0,
            first_w: 0.0,
            last_w: 0.0,
            max_h: 0.0,
            max_ascent: 0.0,
            max_descent: 0.0,
            max_cap_center_top: 0.0,
            max_cap_center_bottom: 0.0,
            metrics: Vec::new(),
        }
    }

    pub(super) fn top_tick_band_h(&self) -> f64 {
        self.max_h.max(self.max_ascent + self.max_descent)
    }
}

pub(super) fn measure_value_ticks(
    formatted_ticks: &[String],
    style: &TextMeasureStyle<'_>,
    fonts: &dyn FontMeasurer,
    missing_glyphs: &mut Vec<MissingGlyph>,
) -> MeasuredTicks {
    let mut max_w = 0.0_f64;
    let mut first_w: Option<f64> = None;
    let mut last_w = 0.0_f64;
    let mut max_h = f64::from(style.size.get());
    let mut max_ascent = 0.0_f64;
    let mut max_descent = 0.0_f64;
    let mut max_cap_center_top = 0.0_f64;
    let mut max_cap_center_bottom = 0.0_f64;
    let mut metrics = Vec::with_capacity(formatted_ticks.len());
    for label in formatted_ticks {
        let measured = fonts.measure_text(label, style);
        metrics.push(TextBoxMetrics::from_measured(&measured));
        let w = f64::from(measured.width.get());
        let h = measured_line_height(&measured, style.size);
        let cap_h = f64::from(measured.cap_height.get());
        let asc = f64::from(measured.ascent.get()).max(cap_h);
        let desc = f64::from(measured.descent.get());
        max_w = max_w.max(w);
        if first_w.is_none() {
            first_w = Some(w);
        }
        last_w = w;
        max_h = max_h.max(h);
        max_ascent = max_ascent.max(asc);
        max_descent = max_descent.max(desc);
        max_cap_center_top = max_cap_center_top.max((asc - 0.5 * cap_h).max(0.0));
        max_cap_center_bottom = max_cap_center_bottom.max((0.5 * cap_h + desc).max(0.0));
        missing_glyphs.extend(measured.missing_glyphs);
    }
    MeasuredTicks {
        max_w,
        first_w: first_w.unwrap_or(0.0),
        last_w,
        max_h,
        max_ascent,
        max_descent,
        max_cap_center_top,
        max_cap_center_bottom,
        metrics,
    }
}

pub(super) fn validate_frame_pads(
    top_pad: Pt,
    bottom_pad: Pt,
    right_pad: Pt,
    left_pad: Pt,
) -> Result<(), ChartError> {
    for (field, value) in [
        ("top_pad", top_pad),
        ("bottom_pad", bottom_pad),
        ("right_pad", right_pad),
        ("left_pad", left_pad),
    ] {
        if !value.is_non_negative() {
            return Err(ChartError::Geometry(GeometryError {
                field,
                value: value.get(),
                kind: GeometryErrorKind::Negative,
            }));
        }
    }
    Ok(())
}

pub(super) fn measure_legend_grid(
    entries: &[LegendEntry],
    legend_loc: ChartLegendLoc,
    legend_ncol: Option<std::num::NonZeroUsize>,
    vw: f64,
    spacing: FrameSpacing,
    legend_style: &TextMeasureStyle<'_>,
    measure_ctx: (&dyn FontMeasurer, &mut Vec<MissingGlyph>),
) -> (Option<LegendGridLayout>, Vec<TextBoxMetrics>) {
    let (fonts, missing_glyphs) = measure_ctx;
    let mode = match legend_loc {
        ChartLegendLoc::None => return (None, Vec::new()),
        ChartLegendLoc::Top | ChartLegendLoc::Bottom => LegendGridMode::AutoWrap {
            avail_width: (vw - 2.0 * spacing.pad_outer).max(0.0),
        },
        ChartLegendLoc::UpperLeft
        | ChartLegendLoc::UpperRight
        | ChartLegendLoc::LowerLeft
        | ChartLegendLoc::LowerRight => LegendGridMode::FixedColumns { default_cols: 1 },
    };
    let (grid, metrics) = measure_legend_grid_with_mode(
        entries,
        mode,
        legend_ncol,
        spacing,
        legend_style,
        fonts,
        missing_glyphs,
    );
    (Some(grid), metrics)
}

#[cfg(test)]
mod tests {
    use super::solve_plot_box_internal;
    use crate::charts::cartesian::{CartesianChrome, CartesianFrameSpec, ChartOrientation};
    use crate::charts::legend::{FrameSpacing, ViewportDensity, measured_line_height};
    use crate::charts::scene::ChartViewport;
    use crate::charts::tests::{pt, sample_theme};
    use crate::geometry::Pt;
    use crate::spec::ValueDomainMode;
    use crate::text::{FontMeasurer, MeasuredText, TextMeasureStyle, WrappedText};

    struct FixedMetricsMeasurer {
        width: Pt,
        ascent: Pt,
        descent: Pt,
        cap_height: Pt,
    }

    impl FontMeasurer for FixedMetricsMeasurer {
        fn cap_height_pt(&self, _style: &TextMeasureStyle<'_>) -> Pt {
            self.cap_height
        }

        fn measure_text(&self, _text: &str, _style: &TextMeasureStyle<'_>) -> MeasuredText {
            MeasuredText {
                width: self.width,
                ascent: self.ascent,
                descent: self.descent,
                cap_height: self.cap_height,
                missing_glyphs: Vec::new(),
            }
        }

        fn wrap_text(
            &self,
            _text: &str,
            _style: &TextMeasureStyle<'_>,
            _max_width: Pt,
        ) -> WrappedText {
            WrappedText {
                lines: Vec::new(),
                missing_glyphs: Vec::new(),
            }
        }
    }

    #[test]
    fn single_line_category_height_matches_measured_line_height_bit_for_bit() {
        let vp = ChartViewport::new(pt(400.0), pt(220.0)).unwrap();
        let cases = [
            // JetBrains Mono 9.5pt: ascent (9.69_f32) + descent (2.85_f32) rounds up by 1 ULP in f32
            // inside TextBlockMetrics::from_box
            (9.5_f32, 9.69_f32, 2.85_f32, 6.935_f32),
            // cap_height > ascent: measured_line_height uses (ascent + descent).max(cap_height),
            // NOT max(ascent, cap_height) + descent!
            (7.0_f32, 6.0_f32, 2.0_f32, 7.5_f32),
        ];

        for (tick_size, ascent, descent, cap_height) in cases {
            let mut theme = sample_theme();
            theme.typography.regular.tick_size = pt(tick_size);
            let resolved_vp = theme.resolve_viewport(vp).unwrap();
            let spacing = FrameSpacing::for_density(ViewportDensity::from_resolved(resolved_vp));
            let measurer = FixedMetricsMeasurer {
                width: pt(24.0),
                ascent: pt(ascent),
                descent: pt(descent),
                cap_height: pt(cap_height),
            };
            let spec = CartesianFrameSpec {
                orientation: ChartOrientation::Vertical,
                categories: vec!["Q1".to_owned(), "Q2".to_owned()],
                domain_values: vec![0.0, 100.0],
                extra_domain_values: Vec::new(),
                domain_mode: ValueDomainMode::ZeroAnchored,
                explicit_lim: Some((0.0, 100.0)),
                band_padding: 0.34,
                axis_label: None,
                value_fmt: None,
                secondary_axis: None,
                forecast_start: None,
                forecast_tick_color: None,
                category_tick_step: None,
                legend_entries: Vec::new(),
                legend_loc: None,
                legend_ncol: None,
                chrome: CartesianChrome::default(),
                top_pad: Pt::ZERO,
                bottom_pad: Pt::ZERO,
                right_pad: Pt::ZERO,
                left_pad: Pt::ZERO,
            };

            let out = solve_plot_box_internal(&spec, vp, &theme, &measurer).unwrap();

            // Exact pre-Increment-2 vertical margin math using `measured_line_height`:
            let sample_measured = MeasuredText {
                width: pt(24.0),
                ascent: pt(ascent),
                descent: pt(descent),
                cap_height: pt(cap_height),
                missing_glyphs: Vec::new(),
            };
            let expected_h = measured_line_height(&sample_measured, pt(tick_size));
            let expected_top = spacing.pad_outer + 0.5 * expected_h;
            let expected_bottom =
                (spacing.tick_gap + expected_h).max(0.5 * expected_h) + spacing.pad_outer;
            let expected_raw_h = f64::from(vp.height().get()) - expected_top - expected_bottom;

            assert_eq!(
                out.solved.raw_plot_height.to_bits(),
                expected_raw_h.to_bits(),
                "raw_plot_height drifted for tick_size={tick_size}, asc={ascent}, desc={descent}, cap={cap_height}: got {}, expected {}",
                out.solved.raw_plot_height,
                expected_raw_h
            );
        }
    }
}
