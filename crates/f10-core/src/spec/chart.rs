//! Canonical chart theme and chart node JSON DTOs.

use serde::{Deserialize, Serialize};

/// Placement of the chart legend relative to the plot area.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ChartLegendLoc {
    Top,
    Bottom,
    UpperLeft,
    UpperRight,
    LowerLeft,
    LowerRight,
    None,
}

/// Complete, self-contained chart styling block inside `ThemeSpec.chart`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ChartThemeSpec {
    pub font_role: String,
    pub series: Vec<String>,
    pub actual_color: String,
    pub forecast_color: String,
    pub axis_color: String,
    pub grid_color: String,
    pub label_color: String,
    pub muted_label_color: String,
    pub forecast_zone_fill: String,
    pub legend_card_fill: String,
    pub legend_card_border: String,
    pub callout_fill: String,
    pub reference_line_color: String,
    pub marker_halo_color: String,
    pub compact_thresholds: ChartCompactThresholdsSpec,
    pub min_plot_size: ChartMinPlotSizeSpec,
    pub typography: ChartTypographySpec,
}

/// Viewport width/height thresholds (`<` selects compact chart typography).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ChartCompactThresholdsSpec {
    pub narrow_width: f32,
    pub short_height: f32,
}

/// Minimum readable inner `plotBox` dimensions (`<` emits `CHART_TOO_SMALL`).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ChartMinPlotSizeSpec {
    pub width: f32,
    pub height: f32,
}

/// Font sizes for one chart density mode (zero outer `titleSize`).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ChartTypographyScaleSpec {
    pub tick_size: f32,
    pub axis_label_size: f32,
    pub value_size: f32,
    pub legend_size: f32,
}

/// Regular and compact chart typography size scales.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ChartTypographySpec {
    pub regular: ChartTypographyScaleSpec,
    pub compact: ChartTypographyScaleSpec,
}

/// Explicit numeric axis domain limits `[min, max]`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AxisLimitsSpec {
    pub min: f64,
    pub max: f64,
}

const fn default_show_values() -> bool {
    true
}

/// Canonical `timelineBars` chart preset specification.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TimelineBarsSpec {
    pub categories: Vec<String>,
    pub values: Vec<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub forecast_start: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub actual_color: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub forecast_color: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub actual_label: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub forecast_label: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub axis_label: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value_fmt: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub y_lim: Option<AxisLimitsSpec>,
    #[serde(default = "default_show_values")]
    pub show_values: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub legend_loc: Option<ChartLegendLoc>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub legend_ncol: Option<u32>,
}

/// Tagged chart preset union embedded inside `ChartNodeSpec`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum ChartSpec {
    TimelineBars(TimelineBarsSpec),
}

/// Canonical `chart` layout leaf node.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ChartNodeSpec {
    pub spec: ChartSpec,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
}
