//! Pass 1 validation for `ChartThemeSpec`.

use indexmap::IndexMap;

use super::ValidatedChartTheme;
use crate::charts::{
    ChartCompactThresholds, ChartLineWidthScale, ChartLineWidths, ChartMinPlotSize,
    ChartTypography, ChartTypographyScale,
};
use crate::compiler::ingest::validate::{
    validate_color_spec, validate_non_empty_identifier, validate_positive_pt,
};
use crate::error::F10Error;
use crate::spec::{
    ChartLineWidthScaleSpec, ChartLineWidthsSpec, ChartThemeSpec, ChartTypographyScaleSpec,
    ColorId, FontRoleId, Rgba, ThemeId,
};

/// Validates a canonical `ChartThemeSpec` eagerly against its owning theme's `colors` and `fonts`.
pub(in crate::compiler::ingest) fn validate_chart_theme(
    spec: &ChartThemeSpec,
    theme_id: &ThemeId,
    colors: &IndexMap<ColorId, Rgba>,
    fonts: &IndexMap<FontRoleId, Vec<String>>,
    chart_path: &str,
) -> Result<ValidatedChartTheme, F10Error> {
    let font_role_path = format!("{chart_path}.fontRole");
    validate_non_empty_identifier(&spec.font_role, &font_role_path)?;
    if !fonts.contains_key(spec.font_role.as_str()) {
        return Err(F10Error::UnknownFontRole {
            ast_path: font_role_path,
            theme: theme_id.as_str().to_owned(),
            role: spec.font_role.clone(),
        });
    }
    let font_role = FontRoleId::new_unchecked(spec.font_role.clone());

    let series_path = format!("{chart_path}.series");
    if spec.series.is_empty() {
        return Err(F10Error::InvalidValue {
            ast_path: series_path,
            reason: "chart `series` palette must contain at least one color".to_owned(),
        });
    }
    let mut series = Vec::with_capacity(spec.series.len());
    for (idx, raw_color) in spec.series.iter().enumerate() {
        series.push(validate_color_spec(
            raw_color,
            theme_id,
            colors,
            &format!("{series_path}[{idx}]"),
        )?);
    }

    let actual_color = validate_color_spec(
        &spec.actual_color,
        theme_id,
        colors,
        &format!("{chart_path}.actualColor"),
    )?;
    let forecast_color = validate_color_spec(
        &spec.forecast_color,
        theme_id,
        colors,
        &format!("{chart_path}.forecastColor"),
    )?;
    let positive_color = validate_color_spec(
        &spec.positive_color,
        theme_id,
        colors,
        &format!("{chart_path}.positiveColor"),
    )?;
    let negative_color = validate_color_spec(
        &spec.negative_color,
        theme_id,
        colors,
        &format!("{chart_path}.negativeColor"),
    )?;
    let muted_bar_color = validate_color_spec(
        &spec.muted_bar_color,
        theme_id,
        colors,
        &format!("{chart_path}.mutedBarColor"),
    )?;
    let axis_color = validate_color_spec(
        &spec.axis_color,
        theme_id,
        colors,
        &format!("{chart_path}.axisColor"),
    )?;
    let grid_color = validate_color_spec(
        &spec.grid_color,
        theme_id,
        colors,
        &format!("{chart_path}.gridColor"),
    )?;
    let label_color = validate_color_spec(
        &spec.label_color,
        theme_id,
        colors,
        &format!("{chart_path}.labelColor"),
    )?;
    let muted_label_color = validate_color_spec(
        &spec.muted_label_color,
        theme_id,
        colors,
        &format!("{chart_path}.mutedLabelColor"),
    )?;
    let forecast_zone_fill = validate_color_spec(
        &spec.forecast_zone_fill,
        theme_id,
        colors,
        &format!("{chart_path}.forecastZoneFill"),
    )?;
    let legend_card_fill = validate_color_spec(
        &spec.legend_card_fill,
        theme_id,
        colors,
        &format!("{chart_path}.legendCardFill"),
    )?;
    let legend_card_border = validate_color_spec(
        &spec.legend_card_border,
        theme_id,
        colors,
        &format!("{chart_path}.legendCardBorder"),
    )?;
    let callout_fill = validate_color_spec(
        &spec.callout_fill,
        theme_id,
        colors,
        &format!("{chart_path}.calloutFill"),
    )?;
    let reference_line_color = validate_color_spec(
        &spec.reference_line_color,
        theme_id,
        colors,
        &format!("{chart_path}.referenceLineColor"),
    )?;
    let marker_halo_color = validate_color_spec(
        &spec.marker_halo_color,
        theme_id,
        colors,
        &format!("{chart_path}.markerHaloColor"),
    )?;

    let compact_thresholds = ChartCompactThresholds {
        narrow_width: validate_positive_pt(
            spec.compact_thresholds.narrow_width,
            &format!("{chart_path}.compactThresholds.narrowWidth"),
        )?,
        short_height: validate_positive_pt(
            spec.compact_thresholds.short_height,
            &format!("{chart_path}.compactThresholds.shortHeight"),
        )?,
    };

    let min_plot_size = ChartMinPlotSize {
        width: validate_positive_pt(
            spec.min_plot_size.width,
            &format!("{chart_path}.minPlotSize.width"),
        )?,
        height: validate_positive_pt(
            spec.min_plot_size.height,
            &format!("{chart_path}.minPlotSize.height"),
        )?,
    };

    let typography = ChartTypography {
        regular: validate_typography_scale(
            spec.typography.regular,
            &format!("{chart_path}.typography.regular"),
        )?,
        compact: validate_typography_scale(
            spec.typography.compact,
            &format!("{chart_path}.typography.compact"),
        )?,
    };

    let line_widths = match spec.line_widths {
        Some(widths) => validate_line_widths(widths, &format!("{chart_path}.lineWidths"))?,
        None => ChartLineWidths::default(),
    };

    Ok(ValidatedChartTheme {
        font_role,
        series,
        actual_color,
        forecast_color,
        positive_color,
        negative_color,
        muted_bar_color,
        axis_color,
        grid_color,
        label_color,
        muted_label_color,
        forecast_zone_fill,
        legend_card_fill,
        legend_card_border,
        callout_fill,
        reference_line_color,
        marker_halo_color,
        compact_thresholds,
        min_plot_size,
        typography,
        line_widths,
    })
}

fn validate_typography_scale(
    scale: ChartTypographyScaleSpec,
    scale_path: &str,
) -> Result<ChartTypographyScale, F10Error> {
    Ok(ChartTypographyScale {
        tick_size: validate_positive_pt(scale.tick_size, &format!("{scale_path}.tickSize"))?,
        axis_label_size: validate_positive_pt(
            scale.axis_label_size,
            &format!("{scale_path}.axisLabelSize"),
        )?,
        value_size: validate_positive_pt(scale.value_size, &format!("{scale_path}.valueSize"))?,
        legend_size: validate_positive_pt(scale.legend_size, &format!("{scale_path}.legendSize"))?,
    })
}

fn validate_line_widths(
    widths: ChartLineWidthsSpec,
    widths_path: &str,
) -> Result<ChartLineWidths, F10Error> {
    Ok(ChartLineWidths {
        regular: validate_line_width_scale(widths.regular, &format!("{widths_path}.regular"))?,
        compact: validate_line_width_scale(widths.compact, &format!("{widths_path}.compact"))?,
    })
}

fn validate_line_width_scale(
    scale: ChartLineWidthScaleSpec,
    scale_path: &str,
) -> Result<ChartLineWidthScale, F10Error> {
    Ok(ChartLineWidthScale {
        primary: validate_positive_pt(scale.primary, &format!("{scale_path}.primary"))?,
        secondary: validate_positive_pt(scale.secondary, &format!("{scale_path}.secondary"))?,
        muted: validate_positive_pt(scale.muted, &format!("{scale_path}.muted"))?,
    })
}
