//! Cartesian `plotBox` margin solver, frame input validation, and tick/label measurement.

use crate::charts::scales::{
    format_ticks, normalize_f64_zero, validate_categories, validate_chart_text,
    validate_optional_chart_text,
};
use crate::charts::scene::{ChartError, ChartViewport, TextBoxMetrics, pt_non_neg_from_f64};
use crate::charts::theme::ChartTheme;
use crate::geometry::{GeometryError, GeometryErrorKind, Pt, Rect};
use crate::text::{FontMeasurer, MeasuredText, MissingGlyph, TextMeasureStyle};

use super::legend::{
    LegendGridLayout, LegendPlacement, SWATCH_BOX_SIZE_PT, SWATCH_LABEL_GAP_PT, build_legend_grid,
    compute_corner_legend_card, layout_external_legend_grid, swatch_width,
};
use super::{
    AXIS_LABEL_WEIGHT, COMPACT_MAX_TICKS, CartesianFrameSpec, ChartLegendLoc, ChartOrientation,
    FORECAST_TICK_WEIGHT, FrameSpacing, LEGEND_WEIGHT, REGULAR_MAX_TICKS, SolvedPlotBox,
    TICK_WEIGHT, ViewportDensity, solve_value_domain, validate_forecast_start,
};

#[derive(Debug, Clone)]
pub(super) struct MeasuredFrameMetrics {
    pub(super) value_tick_h: f64,
    pub(super) max_cat_above_cap: f64,
    pub(super) top_legend_h: f64,
    pub(super) value_tick_metrics: Vec<TextBoxMetrics>,
    pub(super) secondary_value_tick_metrics: Vec<TextBoxMetrics>,
    pub(super) category_metrics: Vec<TextBoxMetrics>,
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
        ChartOrientation::Vertical => {
            if resolved_viewport.is_short {
                COMPACT_MAX_TICKS
            } else {
                REGULAR_MAX_TICKS
            }
        }
        ChartOrientation::Horizontal => {
            if resolved_viewport.is_narrow {
                COMPACT_MAX_TICKS
            } else {
                REGULAR_MAX_TICKS
            }
        }
    };

    let domain = solve_value_domain(
        &spec.domain_values,
        &spec.extra_domain_values,
        spec.domain_mode,
        spec.explicit_lim,
        max_ticks,
    )?;
    let formatted_ticks = format_ticks(&domain, spec.value_fmt.as_ref())?;

    let (secondary_domain, secondary_formatted_ticks) =
        if let Some(secondary) = &spec.secondary_axis {
            let sec_domain = solve_value_domain(
                &secondary.domain_values,
                &[],
                secondary.domain_mode,
                secondary.explicit_lim,
                max_ticks,
            )?;
            let sec_ticks = format_ticks(&sec_domain, secondary.value_fmt.as_ref())?;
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

    // 1. Measure formatted value ticks (`tnum: true`).
    let measured_value_ticks = measure_value_ticks(
        &formatted_ticks,
        &value_tick_style,
        fonts,
        &mut missing_glyphs,
    );
    let max_value_tick_w = measured_value_ticks.max_w;
    let first_value_tick_w = measured_value_ticks.first_w;
    let last_value_tick_w = measured_value_ticks.last_w;
    let value_tick_h = measured_value_ticks.max_h;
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

    // 2. Measure category labels (measuring forecast ticks at `FORECAST_TICK_WEIGHT`).
    let forecast_category_tick_style = TextMeasureStyle {
        weight: FORECAST_TICK_WEIGHT,
        ..category_tick_style
    };
    let mut max_cat_w = 0.0_f64;
    let mut cat_h = f64::from(typo.tick_size.get());
    let mut max_cat_above_cap = 0.0_f64;
    let mut category_metrics = Vec::with_capacity(spec.categories.len());
    for (idx, cat) in spec.categories.iter().enumerate() {
        let style = if spec.forecast_start.is_some_and(|fs| idx >= fs) {
            &forecast_category_tick_style
        } else {
            &category_tick_style
        };
        let measured = fonts.measure_text(cat, style);
        category_metrics.push(TextBoxMetrics::from_measured(&measured));
        let w = f64::from(measured.width.get());
        let h = measured_line_height(&measured, typo.tick_size);
        let above_cap =
            (f64::from(measured.ascent.get()) - f64::from(measured.cap_height.get())).max(0.0);
        max_cat_w = max_cat_w.max(w);
        cat_h = cat_h.max(h);
        max_cat_above_cap = max_cat_above_cap.max(above_cap);
        missing_glyphs.extend(measured.missing_glyphs);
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
                bottom_pad_f64 + max_cat_above_cap
            } else {
                0.0
            };
            let bottom = (cat_bottom_offset + spacing.tick_gap + cat_h).max(0.5 * effective_tick_h)
                + bottom_legend_h
                + spacing.pad_outer;
            let left = spacing.pad_outer + max_value_tick_w + spacing.tick_gap + left_pad_f64;
            let right = if spec.secondary_axis.is_some() {
                spacing.pad_outer + right_pad_f64 + spacing.tick_gap + max_secondary_tick_w
            } else {
                spacing.pad_outer + right_pad_f64
            };
            (left, right, top, bottom)
        }
        ChartOrientation::Horizontal => {
            let axis_label_band = if active_axis_label.is_some() {
                spacing.axis_label_gap + axis_label_h
            } else {
                0.0
            };
            let top = spacing.pad_outer + top_legend_h + top_pad_f64;
            let bottom = bottom_pad_f64
                + spacing.tick_gap
                + value_tick_h
                + axis_label_band
                + bottom_legend_h
                + spacing.pad_outer;
            let left = spacing.pad_outer
                + (max_cat_w + spacing.tick_gap + left_pad_f64).max(0.5 * first_value_tick_w);
            let right = spacing.pad_outer + (0.5 * last_value_tick_w).max(right_pad_f64);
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
    pub(super) metrics: Vec<TextBoxMetrics>,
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
    let mut metrics = Vec::with_capacity(formatted_ticks.len());
    for label in formatted_ticks {
        let measured = fonts.measure_text(label, style);
        metrics.push(TextBoxMetrics::from_measured(&measured));
        let w = f64::from(measured.width.get());
        let h = measured_line_height(&measured, style.size);
        max_w = max_w.max(w);
        if first_w.is_none() {
            first_w = Some(w);
        }
        last_w = w;
        max_h = max_h.max(h);
        missing_glyphs.extend(measured.missing_glyphs);
    }
    MeasuredTicks {
        max_w,
        first_w: first_w.unwrap_or(0.0),
        last_w,
        max_h,
        metrics,
    }
}

pub(super) struct FrameMargins {
    pub(super) left: f64,
    pub(super) right: f64,
    pub(super) top: f64,
    pub(super) bottom: f64,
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

pub(super) fn validate_legend_entries(entries: &[super::LegendEntry]) -> Result<(), ChartError> {
    for (idx, entry) in entries.iter().enumerate() {
        validate_chart_text(
            "legend_entries",
            &format!("legend_entries[{idx}].label"),
            &entry.label,
        )?;
    }
    Ok(())
}

pub(super) fn measure_legend_grid(
    entries: &[super::LegendEntry],
    legend_loc: ChartLegendLoc,
    legend_ncol: Option<std::num::NonZeroUsize>,
    vw: f64,
    spacing: FrameSpacing,
    legend_style: &TextMeasureStyle<'_>,
    measure_ctx: (&dyn FontMeasurer, &mut Vec<MissingGlyph>),
) -> (Option<LegendGridLayout>, Vec<TextBoxMetrics>) {
    let (fonts, missing_glyphs) = measure_ctx;
    let legend_placement = match legend_loc {
        ChartLegendLoc::None => None,
        ChartLegendLoc::Top | ChartLegendLoc::Bottom => Some(LegendPlacement::External),
        ChartLegendLoc::UpperLeft
        | ChartLegendLoc::UpperRight
        | ChartLegendLoc::LowerLeft
        | ChartLegendLoc::LowerRight => Some(LegendPlacement::Corner),
    };
    let mut legend_label_metrics = Vec::new();
    let legend_grid = legend_placement.map(|placement| {
        let mut entry_widths = Vec::with_capacity(entries.len());
        legend_label_metrics.reserve(entries.len());
        let mut row_h = SWATCH_BOX_SIZE_PT.max(f64::from(legend_style.size.get()) * 1.2);
        for entry in entries {
            let measured = fonts.measure_text(&entry.label, legend_style);
            legend_label_metrics.push(TextBoxMetrics::from_measured(&measured));
            let w =
                swatch_width(entry.swatch) + SWATCH_LABEL_GAP_PT + f64::from(measured.width.get());
            let h = measured_line_height(&measured, legend_style.size);
            entry_widths.push(w);
            row_h = row_h.max(h);
            missing_glyphs.extend(measured.missing_glyphs);
        }

        let avail_external_w = (vw - 2.0 * spacing.pad_outer).max(0.0);
        match placement {
            LegendPlacement::External => layout_external_legend_grid(
                &entry_widths,
                legend_ncol,
                avail_external_w,
                row_h,
                spacing,
            ),
            LegendPlacement::Corner => {
                let cols = legend_ncol.map_or(1, |n| n.get().min(entry_widths.len()));
                build_legend_grid(&entry_widths, cols, row_h, spacing)
            }
        }
    });
    (legend_grid, legend_label_metrics)
}

pub(super) fn clamp_plot_box(
    vw: f64,
    vh: f64,
    margins: FrameMargins,
    theme: &ChartTheme,
) -> Result<(Rect, f64, f64, bool), ChartError> {
    let raw_plot_width = normalize_f64_zero(vw - margins.left - margins.right);
    let raw_plot_height = normalize_f64_zero(vh - margins.top - margins.bottom);
    let min_w = f64::from(theme.min_plot_size.width.get());
    let min_h = f64::from(theme.min_plot_size.height.get());
    let too_small = raw_plot_width < min_w || raw_plot_height < min_h;

    let clamped_w = raw_plot_width.clamp(0.0, vw);
    let clamped_h = raw_plot_height.clamp(0.0, vh);
    let clamped_x = margins.left.clamp(0.0, (vw - clamped_w).max(0.0));
    let clamped_y = margins.top.clamp(0.0, (vh - clamped_h).max(0.0));
    let plot_box = Rect::new(
        pt_non_neg_from_f64("plot_box.x", clamped_x)?,
        pt_non_neg_from_f64("plot_box.y", clamped_y)?,
        pt_non_neg_from_f64("plot_box.width", clamped_w)?,
        pt_non_neg_from_f64("plot_box.height", clamped_h)?,
    )?;
    Ok((plot_box, raw_plot_width, raw_plot_height, too_small))
}

pub(super) fn measured_line_height(measured: &MeasuredText, font_size: Pt) -> f64 {
    let ascent_descent = f64::from(measured.ascent.get()) + f64::from(measured.descent.get());
    let cap = f64::from(measured.cap_height.get());
    ascent_descent.max(cap).max(f64::from(font_size.get()))
}
