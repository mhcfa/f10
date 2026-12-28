//! Canonical chart theme and chart node JSON DTOs.

use serde::{Deserialize, Serialize};

use crate::spec::node::StrokeStyle;

/// Binary visibility toggle for Cartesian and XY chart chrome elements.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ChartVisibility {
    Visible,
    Hidden,
}

impl ChartVisibility {
    /// Default value for chrome elements visible by default (`valueAxis`, `gridlines`, spines, `zeroBaseline`).
    pub const fn default_visible() -> Self {
        Self::Visible
    }

    /// Default value for opt-in chrome elements (`tickMarks`).
    pub const fn default_hidden() -> Self {
        Self::Hidden
    }

    /// Returns `true` when this visibility is `Visible`.
    pub const fn is_visible(&self) -> bool {
        match self {
            Self::Visible => true,
            Self::Hidden => false,
        }
    }

    /// Returns `true` when this visibility is `Hidden`.
    pub const fn is_hidden(&self) -> bool {
        match self {
            Self::Visible => false,
            Self::Hidden => true,
        }
    }
}

/// Interior gridline orientation mode for dual-linear XY charts.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum XyGridlinesMode {
    #[default]
    Both,
    Horizontal,
    Vertical,
    None,
}

impl XyGridlinesMode {
    /// Returns `true` when this mode is the default `Both`.
    pub const fn is_default(&self) -> bool {
        match self {
            Self::Both => true,
            Self::Horizontal | Self::Vertical | Self::None => false,
        }
    }

    /// Returns `true` when horizontal (Y-tick) gridlines are enabled.
    pub(crate) const fn show_horizontal(self) -> bool {
        match self {
            Self::Both | Self::Horizontal => true,
            Self::Vertical | Self::None => false,
        }
    }

    /// Returns `true` when vertical (X-tick) gridlines are enabled.
    pub(crate) const fn show_vertical(self) -> bool {
        match self {
            Self::Both | Self::Vertical => true,
            Self::Horizontal | Self::None => false,
        }
    }
}

/// Interior zero-baseline orientation mode for dual-linear XY charts.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum XyZeroBaselineMode {
    #[default]
    Both,
    Horizontal,
    Vertical,
    None,
}

impl XyZeroBaselineMode {
    /// Returns `true` when this mode is the default `Both`.
    pub const fn is_default(&self) -> bool {
        match self {
            Self::Both => true,
            Self::Horizontal | Self::Vertical | Self::None => false,
        }
    }

    /// Returns `true` when the horizontal (`y = 0`) zero baseline is enabled.
    pub(crate) const fn show_horizontal(self) -> bool {
        match self {
            Self::Both | Self::Horizontal => true,
            Self::Vertical | Self::None => false,
        }
    }

    /// Returns `true` when the vertical (`x = 0`) zero baseline is enabled.
    pub(crate) const fn show_vertical(self) -> bool {
        match self {
            Self::Both | Self::Vertical => true,
            Self::Horizontal | Self::None => false,
        }
    }
}

/// Short outward tick-mark orientation mode for dual-linear XY charts.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum XyTickMarksMode {
    Both,
    X,
    Y,
    #[default]
    None,
}

impl XyTickMarksMode {
    /// Returns `true` when this mode is the default `None`.
    pub const fn is_default(&self) -> bool {
        match self {
            Self::None => true,
            Self::Both | Self::X | Self::Y => false,
        }
    }

    /// Returns `true` when X-axis tick marks are enabled.
    pub(crate) const fn show_x(self) -> bool {
        match self {
            Self::Both | Self::X => true,
            Self::Y | Self::None => false,
        }
    }

    /// Returns `true` when Y-axis tick marks are enabled.
    pub(crate) const fn show_y(self) -> bool {
        match self {
            Self::Both | Self::Y => true,
            Self::X | Self::None => false,
        }
    }
}

/// Placement edge for horizontal Cartesian and dual-linear XY X-axes.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum XAxisPosition {
    #[default]
    Bottom,
    Top,
}

impl XAxisPosition {
    /// Returns `true` when this position is the default `Bottom`.
    pub const fn is_default(&self) -> bool {
        match self {
            Self::Bottom => true,
            Self::Top => false,
        }
    }
}

/// Unit affix repetition policy on numeric value-axis ticks.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TickUnitMode {
    #[default]
    All,
    TopOnly,
}

impl TickUnitMode {
    /// Returns `true` when this mode is the default `All`.
    pub const fn is_default(&self) -> bool {
        match self {
            Self::All => true,
            Self::TopOnly => false,
        }
    }
}

/// Visual hierarchy tier for line series (`multiScenarioLines`, `xyLines`, and `lineOverlay`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SeriesEmphasis {
    Primary,
    #[default]
    Secondary,
    Muted,
}

impl SeriesEmphasis {
    /// Returns `true` when this emphasis tier is the default `Secondary`.
    pub const fn is_default(&self) -> bool {
        match self {
            Self::Secondary => true,
            Self::Primary | Self::Muted => false,
        }
    }
}

/// Which points along a line series receive point markers when `marker != "none"`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum MarkerPlacement {
    All,
    Last,
    Endpoints,
}

/// Per-bar highlight group for `timelineBars` charts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BarHighlightSpec {
    pub indices: Vec<u32>,
    pub color: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
}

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

/// Series point marker geometry lowered to typed `Circle`/`Rect`/`Polygon` primitives.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ChartMarkerShape {
    Circle,
    TriangleUp,
    Square,
    Diamond,
    TriangleDown,
    Plus,
}

/// Canonical deterministic 6-shape marker cycle shared across line and scatter presets.
pub const MARKER_SHAPE_CYCLE: [ChartMarkerShape; 6] = [
    ChartMarkerShape::Circle,
    ChartMarkerShape::TriangleUp,
    ChartMarkerShape::Square,
    ChartMarkerShape::Diamond,
    ChartMarkerShape::TriangleDown,
    ChartMarkerShape::Plus,
];

/// Resolves the canonical `ChartMarkerShape` for a 0-based `series_index`.
pub const fn resolve_marker_cycle(series_index: usize) -> ChartMarkerShape {
    MARKER_SHAPE_CYCLE[series_index % MARKER_SHAPE_CYCLE.len()]
}

/// Series marker configuration (`auto` cycles shapes by series index, `none` omits markers).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SeriesMarker {
    #[default]
    Auto,
    None,
    Circle,
    TriangleUp,
    Square,
    Diamond,
    TriangleDown,
    Plus,
}

impl SeriesMarker {
    /// Returns `true` when this marker selection is the default `Auto` mode.
    pub const fn is_auto(&self) -> bool {
        match self {
            Self::Auto => true,
            Self::None
            | Self::Circle
            | Self::TriangleUp
            | Self::Square
            | Self::Diamond
            | Self::TriangleDown
            | Self::Plus => false,
        }
    }

    /// Resolves this marker selection for a 0-based `series_index`.
    pub const fn resolve(self, series_index: usize) -> Option<ChartMarkerShape> {
        match self {
            Self::Auto => Some(resolve_marker_cycle(series_index)),
            Self::None => None,
            Self::Circle => Some(ChartMarkerShape::Circle),
            Self::TriangleUp => Some(ChartMarkerShape::TriangleUp),
            Self::Square => Some(ChartMarkerShape::Square),
            Self::Diamond => Some(ChartMarkerShape::Diamond),
            Self::TriangleDown => Some(ChartMarkerShape::TriangleDown),
            Self::Plus => Some(ChartMarkerShape::Plus),
        }
    }
}

/// Auto-domain anchoring strategy when explicit axis limits are omitted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ValueDomainMode {
    ZeroAnchored,
    AutoFit,
}

/// Numeric axis scale transformation mode for dual-numeric XY charts (`scatter`, `bubble`,
/// `xyLines`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum NumericScaleKind {
    #[default]
    Linear,
    Log10,
}

impl NumericScaleKind {
    /// Returns `true` when this scale kind is the default `Linear`.
    pub const fn is_default(&self) -> bool {
        match self {
            Self::Linear => true,
            Self::Log10 => false,
        }
    }
}

/// Direct endpoint label mode for line-series charts.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum EndLabelMode {
    #[default]
    NameAndValue,
    Name,
    None,
}

impl EndLabelMode {
    /// Returns `true` when this mode is the default `NameAndValue`.
    pub const fn is_default(&self) -> bool {
        match self {
            Self::NameAndValue => true,
            Self::Name | Self::None => false,
        }
    }

    /// Returns `true` when this mode is `None`.
    pub const fn is_none(&self) -> bool {
        match self {
            Self::None => true,
            Self::NameAndValue | Self::Name => false,
        }
    }
}

const fn default_end_labels_none() -> EndLabelMode {
    EndLabelMode::None
}

/// Visual geometry style for single-series bar charts (`timelineBars`, `horizontalBars`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum BarStyle {
    #[default]
    Bar,
    Lollipop,
}

impl BarStyle {
    /// Returns `true` when this style is the default `Bar`.
    pub const fn is_default(&self) -> bool {
        match self {
            Self::Bar => true,
            Self::Lollipop => false,
        }
    }
}

/// Visual geometry style for `footballField` valuation range charts.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum FootballFieldStyle {
    #[default]
    Bar,
    Dumbbell,
}

impl FootballFieldStyle {
    /// Returns `true` when this style is the default `Bar`.
    pub const fn is_default(&self) -> bool {
        match self {
            Self::Bar => true,
            Self::Dumbbell => false,
        }
    }
}

/// Partitioning layout mode for `groupedTreemap` charts.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TreemapTiling {
    #[default]
    Squarified,
    Columns,
}

impl TreemapTiling {
    /// Returns `true` when this tiling is the default `Squarified`.
    pub const fn is_default(&self) -> bool {
        match self {
            Self::Squarified => true,
            Self::Columns => false,
        }
    }
}

/// Percentage denominator basis for `groupedTreemap` tile labels.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TreemapPercentBase {
    #[default]
    Total,
    Group,
}

impl TreemapPercentBase {
    /// Returns `true` when this percentage base is the default `Total`.
    pub const fn is_default(&self) -> bool {
        match self {
            Self::Total => true,
            Self::Group => false,
        }
    }
}

/// Visual layout style for the 1:1 `bubble` size legend.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum BubbleSizeLegendStyle {
    #[default]
    Inline,
    Nested,
}

/// Curve interpolation strategy for `multiScenarioLines`, `xyLines`, and `lineOverlay`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum LineInterpolation {
    #[default]
    Linear,
    Smooth,
}

impl LineInterpolation {
    /// Returns `true` when this interpolation mode is the default `Linear`.
    pub const fn is_default(&self) -> bool {
        match self {
            Self::Linear => true,
            Self::Smooth => false,
        }
    }
}

/// Interior `null` gap handling mode for `multiScenarioLines` charts.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum LineGapMode {
    #[default]
    Break,
    Connect,
}

impl LineGapMode {
    /// Returns `true` when this mode is the default `Break`.
    pub const fn is_default(&self) -> bool {
        match self {
            Self::Break => true,
            Self::Connect => false,
        }
    }
}

/// Bar fill coloring mode for single-series `horizontalBars` charts.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum BarColorMode {
    #[default]
    Uniform,
    BySign,
}

impl BarColorMode {
    /// Returns `true` when this mode is the default `Uniform`.
    pub const fn is_default(&self) -> bool {
        match self {
            Self::Uniform => true,
            Self::BySign => false,
        }
    }
}

/// Bar fill coloring mode for `footballField` range-bar charts.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum FootballFieldColorMode {
    #[default]
    Uniform,
    Diverging,
}

impl FootballFieldColorMode {
    /// Returns `true` when this mode is the default `Uniform`.
    pub const fn is_default(&self) -> bool {
        match self {
            Self::Uniform => true,
            Self::Diverging => false,
        }
    }
}

/// Inside-segment value label mode for stacked bar chart presets.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SegmentLabelMode {
    #[default]
    None,
    Fit,
}

impl SegmentLabelMode {
    /// Returns `true` when this mode is the default `None`.
    pub const fn is_default(&self) -> bool {
        match self {
            Self::None => true,
            Self::Fit => false,
        }
    }
}

/// Stacking normalization mode for `stackedArea` charts.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum StackMode {
    #[default]
    Absolute,
    Percent,
}

impl StackMode {
    /// Returns `true` when this mode is the default `Absolute`.
    pub const fn is_absolute(&self) -> bool {
        match self {
            Self::Absolute => true,
            Self::Percent => false,
        }
    }
}

/// Complete, self-contained chart styling block inside `ThemeSpec.chart`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ChartThemeSpec {
    pub font_role: String,
    pub series: Vec<String>,
    pub actual_color: String,
    pub forecast_color: String,
    pub positive_color: String,
    pub negative_color: String,
    pub muted_bar_color: String,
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line_widths: Option<ChartLineWidthsSpec>,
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

/// Line stroke widths in `pt` for one chart density mode across `SeriesEmphasis` tiers.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ChartLineWidthScaleSpec {
    pub primary: f32,
    pub secondary: f32,
    pub muted: f32,
}

/// Regular and compact chart line stroke width scales.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ChartLineWidthsSpec {
    pub regular: ChartLineWidthScaleSpec,
    pub compact: ChartLineWidthScaleSpec,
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

const fn default_show_totals() -> bool {
    true
}

const fn is_false(value: &bool) -> bool {
    !*value
}

/// Where an overlay mark's optional `label` is rendered.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum MarkLabelPlacement {
    Inline,
    Legend,
}

/// Value-axis reference-line overlay mark (horizontal on vertical charts, vertical on horizontal
/// charts).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReferenceLineMarkSpec {
    pub value: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label_placement: Option<MarkLabelPlacement>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub line_style: Option<StrokeStyle>,
}

/// Placement of a `categoryLine` overlay mark within a category slot.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CategoryLinePosition {
    Start,
    #[default]
    Center,
    End,
}

impl CategoryLinePosition {
    /// Returns `true` when this position is the default `Center`.
    pub const fn is_default(&self) -> bool {
        match self {
            Self::Center => true,
            Self::Start | Self::End => false,
        }
    }
}

/// Category-axis reference-line overlay mark (vertical on vertical charts, horizontal on
/// horizontal charts).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CategoryLineMarkSpec {
    pub category_index: u32,
    #[serde(default, skip_serializing_if = "CategoryLinePosition::is_default")]
    pub position: CategoryLinePosition,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label_placement: Option<MarkLabelPlacement>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub line_style: Option<StrokeStyle>,
}

/// Tagged span covered by a `band` overlay mark along either the value or category axis.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase", deny_unknown_fields)]
pub enum BandSpanSpec {
    Value {
        start: f64,
        end: f64,
    },
    Category {
        #[serde(rename = "startIndex")]
        start_index: u32,
        #[serde(rename = "endIndex")]
        end_index: u32,
    },
}

/// Shaded target-range or category-period background band overlay mark.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BandMarkSpec {
    pub span: BandSpanSpec,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label_placement: Option<MarkLabelPlacement>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub opacity: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub edge_style: Option<StrokeStyle>,
}

/// Standalone point marker overlay mark anchored at `(categoryIndex, value)` on vertical charts
/// and transposed to `(value, categoryIndex)` on horizontal charts.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PointMarkerMarkSpec {
    pub category_index: u32,
    pub value: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shape: Option<ChartMarkerShape>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label_placement: Option<MarkLabelPlacement>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
}

/// Direct value-label placement for non-stacked bar presets.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ValueLabelPlacement {
    #[default]
    Outside,
    InsideCenter,
    InsideEnd,
}

/// Visual container style for `callout` overlay marks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CalloutStyle {
    #[default]
    Card,
    Plain,
}

impl CalloutStyle {
    /// Returns `true` when this style is the default `Card`.
    pub const fn is_default(&self) -> bool {
        match self {
            Self::Card => true,
            Self::Plain => false,
        }
    }
}

/// Leader line geometry style for `callout` overlay marks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CalloutLeaderStyle {
    #[default]
    Straight,
    Curved,
}

impl CalloutLeaderStyle {
    /// Returns `true` when this leader style is the default `Straight`.
    pub const fn is_default(&self) -> bool {
        match self {
            Self::Straight => true,
            Self::Curved => false,
        }
    }
}

/// Pointer triangle attachment mode for `callout` overlay marks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CalloutPointer {
    #[default]
    None,
    Anchor,
    Label,
}

impl CalloutPointer {
    /// Returns `true` when this pointer mode is the default `None`.
    pub const fn is_default(&self) -> bool {
        match self {
            Self::None => true,
            Self::Anchor | Self::Label => false,
        }
    }
}

/// Visual label container style for `growthArrow` overlay marks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum GrowthArrowStyle {
    #[default]
    Pill,
    Plain,
}

impl GrowthArrowStyle {
    /// Returns `true` when this style is the default `Pill`.
    pub const fn is_default(&self) -> bool {
        match self {
            Self::Pill => true,
            Self::Plain => false,
        }
    }
}

/// Targeted point callout overlay mark anchored at `(categoryIndex, value)` on vertical charts
/// and transposed to `(value, categoryIndex)` on horizontal charts.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CalloutMarkSpec {
    pub category_index: u32,
    pub value: f64,
    pub text: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    #[serde(default, skip_serializing_if = "CalloutStyle::is_default")]
    pub style: CalloutStyle,
    #[serde(default, skip_serializing_if = "CalloutLeaderStyle::is_default")]
    pub leader_style: CalloutLeaderStyle,
    #[serde(default, skip_serializing_if = "CalloutPointer::is_default")]
    pub pointer: CalloutPointer,
}

/// Stepped growth/delta bracket overlay mark spanning `(startIndex, startValue)` to
/// `(endIndex, endValue)` with an arrowhead terminating at the end anchor and a pill or plain label.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GrowthArrowMarkSpec {
    pub start_index: u32,
    pub end_index: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub start_series_index: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub end_series_index: Option<u32>,
    pub start_value: f64,
    pub end_value: f64,
    pub label: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    #[serde(default, skip_serializing_if = "GrowthArrowStyle::is_default")]
    pub style: GrowthArrowStyle,
}

/// Tagged axis binding for a `lineOverlay` mark (`primary` or `secondary` right-hand Y-axis).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase", deny_unknown_fields)]
pub enum LineOverlayAxisSpec {
    Primary {},
    Secondary {
        #[serde(rename = "axisLabel", skip_serializing_if = "Option::is_none")]
        axis_label: Option<String>,
        #[serde(rename = "valueFmt", skip_serializing_if = "Option::is_none")]
        value_fmt: Option<String>,
        #[serde(rename = "yLim", skip_serializing_if = "Option::is_none")]
        y_lim: Option<AxisLimitsSpec>,
        #[serde(rename = "domainMode", skip_serializing_if = "Option::is_none")]
        domain_mode: Option<ValueDomainMode>,
    },
}

/// Sparse trend/ratio line overlay mark plotted on either the primary or secondary right Y-axis
/// (vertical Cartesian presets only).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LineOverlayMarkSpec {
    pub values: Vec<Option<f64>>,
    pub axis: LineOverlayAxisSpec,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub line_style: Option<StrokeStyle>,
    #[serde(default, skip_serializing_if = "SeriesMarker::is_auto")]
    pub marker: SeriesMarker,
    #[serde(default, skip_serializing_if = "SeriesEmphasis::is_default")]
    pub emphasis: SeriesEmphasis,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub marker_placement: Option<MarkerPlacement>,
    #[serde(default, skip_serializing_if = "LineInterpolation::is_default")]
    pub interpolation: LineInterpolation,
    #[serde(default, skip_serializing_if = "is_false")]
    pub show_values: bool,
}

/// Tagged Cartesian chart overlay mark union.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum ChartMarkSpec {
    ReferenceLine(ReferenceLineMarkSpec),
    CategoryLine(CategoryLineMarkSpec),
    Band(BandMarkSpec),
    PointMarker(PointMarkerMarkSpec),
    Callout(CalloutMarkSpec),
    GrowthArrow(GrowthArrowMarkSpec),
    LineOverlay(LineOverlayMarkSpec),
}

/// Semantic role of a single step inside `VarianceBridgeSpec`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum BridgeStepKind {
    Total,
    Delta,
}

/// Single labeled step inside `VarianceBridgeSpec`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VarianceBridgeStepSpec {
    pub label: String,
    pub kind: BridgeStepKind,
    pub value: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value_label: Option<String>,
}

/// Single named dense area series inside `StackedAreaSpec`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AreaSeriesSpec {
    pub name: String,
    pub values: Vec<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
}

/// Single named dense bar series inside `StackedTimelineBarsSpec`, `StackedHorizontalBarsSpec`,
/// `GroupedBarsSpec`, and `GroupedHorizontalBarsSpec`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BarSeriesSpec {
    pub name: String,
    pub values: Vec<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value_labels: Option<Vec<Option<String>>>,
}

/// Single named sparse line series inside `MultiScenarioLinesSpec`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LineSeriesSpec {
    pub name: String,
    pub values: Vec<Option<f64>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub line_style: Option<StrokeStyle>,
    #[serde(default, skip_serializing_if = "SeriesMarker::is_auto")]
    pub marker: SeriesMarker,
    #[serde(default, skip_serializing_if = "SeriesEmphasis::is_default")]
    pub emphasis: SeriesEmphasis,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub marker_placement: Option<MarkerPlacement>,
}

/// Canonical `timelineBars` chart preset specification.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TimelineBarsSpec {
    pub categories: Vec<String>,
    pub values: Vec<f64>,
    #[serde(default, skip_serializing_if = "BarStyle::is_default")]
    pub style: BarStyle,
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
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub highlights: Vec<BarHighlightSpec>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub axis_label: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value_fmt: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub y_lim: Option<AxisLimitsSpec>,
    #[serde(default = "default_show_values")]
    pub show_values: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value_label_placement: Option<ValueLabelPlacement>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value_labels: Option<Vec<Option<String>>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub category_tick_step: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub legend_loc: Option<ChartLegendLoc>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub legend_ncol: Option<u32>,
    #[serde(
        default = "ChartVisibility::default_visible",
        skip_serializing_if = "ChartVisibility::is_visible"
    )]
    pub value_axis: ChartVisibility,
    #[serde(
        default = "ChartVisibility::default_visible",
        skip_serializing_if = "ChartVisibility::is_visible"
    )]
    pub gridlines: ChartVisibility,
    #[serde(
        default = "ChartVisibility::default_visible",
        skip_serializing_if = "ChartVisibility::is_visible"
    )]
    pub axis_spine: ChartVisibility,
    #[serde(
        default = "ChartVisibility::default_visible",
        skip_serializing_if = "ChartVisibility::is_visible"
    )]
    pub zero_baseline: ChartVisibility,
    #[serde(
        default = "ChartVisibility::default_hidden",
        skip_serializing_if = "ChartVisibility::is_hidden"
    )]
    pub tick_marks: ChartVisibility,
    #[serde(default, skip_serializing_if = "TickUnitMode::is_default")]
    pub tick_units: TickUnitMode,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub marks: Vec<ChartMarkSpec>,
}

/// Canonical `stackedTimelineBars` chart preset specification.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct StackedTimelineBarsSpec {
    pub categories: Vec<String>,
    pub series: Vec<BarSeriesSpec>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub forecast_start: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub axis_label: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value_fmt: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub y_lim: Option<AxisLimitsSpec>,
    #[serde(default = "default_show_totals")]
    pub show_totals: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub total_labels: Option<Vec<Option<String>>>,
    #[serde(default, skip_serializing_if = "SegmentLabelMode::is_default")]
    pub segment_labels: SegmentLabelMode,
    #[serde(
        default = "default_end_labels_none",
        skip_serializing_if = "EndLabelMode::is_none"
    )]
    pub end_labels: EndLabelMode,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub category_tick_step: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub legend_loc: Option<ChartLegendLoc>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub legend_ncol: Option<u32>,
    #[serde(
        default = "ChartVisibility::default_visible",
        skip_serializing_if = "ChartVisibility::is_visible"
    )]
    pub value_axis: ChartVisibility,
    #[serde(
        default = "ChartVisibility::default_visible",
        skip_serializing_if = "ChartVisibility::is_visible"
    )]
    pub gridlines: ChartVisibility,
    #[serde(
        default = "ChartVisibility::default_visible",
        skip_serializing_if = "ChartVisibility::is_visible"
    )]
    pub axis_spine: ChartVisibility,
    #[serde(
        default = "ChartVisibility::default_visible",
        skip_serializing_if = "ChartVisibility::is_visible"
    )]
    pub zero_baseline: ChartVisibility,
    #[serde(
        default = "ChartVisibility::default_hidden",
        skip_serializing_if = "ChartVisibility::is_hidden"
    )]
    pub tick_marks: ChartVisibility,
    #[serde(default, skip_serializing_if = "TickUnitMode::is_default")]
    pub tick_units: TickUnitMode,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub marks: Vec<ChartMarkSpec>,
}

/// Canonical `groupedBars` chart preset specification.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GroupedBarsSpec {
    pub categories: Vec<String>,
    pub series: Vec<BarSeriesSpec>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub axis_label: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value_fmt: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub y_lim: Option<AxisLimitsSpec>,
    #[serde(default = "default_show_values")]
    pub show_values: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value_label_placement: Option<ValueLabelPlacement>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub category_tick_step: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub legend_loc: Option<ChartLegendLoc>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub legend_ncol: Option<u32>,
    #[serde(
        default = "ChartVisibility::default_visible",
        skip_serializing_if = "ChartVisibility::is_visible"
    )]
    pub value_axis: ChartVisibility,
    #[serde(
        default = "ChartVisibility::default_visible",
        skip_serializing_if = "ChartVisibility::is_visible"
    )]
    pub gridlines: ChartVisibility,
    #[serde(
        default = "ChartVisibility::default_visible",
        skip_serializing_if = "ChartVisibility::is_visible"
    )]
    pub axis_spine: ChartVisibility,
    #[serde(
        default = "ChartVisibility::default_visible",
        skip_serializing_if = "ChartVisibility::is_visible"
    )]
    pub zero_baseline: ChartVisibility,
    #[serde(
        default = "ChartVisibility::default_hidden",
        skip_serializing_if = "ChartVisibility::is_hidden"
    )]
    pub tick_marks: ChartVisibility,
    #[serde(default, skip_serializing_if = "TickUnitMode::is_default")]
    pub tick_units: TickUnitMode,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub marks: Vec<ChartMarkSpec>,
}

/// Canonical `multiScenarioLines` chart preset specification.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MultiScenarioLinesSpec {
    pub categories: Vec<String>,
    pub series: Vec<LineSeriesSpec>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub forecast_start: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub axis_label: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value_fmt: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub y_lim: Option<AxisLimitsSpec>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub domain_mode: Option<ValueDomainMode>,
    #[serde(default, skip_serializing_if = "LineGapMode::is_default")]
    pub gap_mode: LineGapMode,
    #[serde(default, skip_serializing_if = "LineInterpolation::is_default")]
    pub interpolation: LineInterpolation,
    #[serde(default, skip_serializing_if = "EndLabelMode::is_default")]
    pub end_labels: EndLabelMode,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub category_tick_step: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub legend_loc: Option<ChartLegendLoc>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub legend_ncol: Option<u32>,
    #[serde(
        default = "ChartVisibility::default_visible",
        skip_serializing_if = "ChartVisibility::is_visible"
    )]
    pub value_axis: ChartVisibility,
    #[serde(
        default = "ChartVisibility::default_visible",
        skip_serializing_if = "ChartVisibility::is_visible"
    )]
    pub gridlines: ChartVisibility,
    #[serde(
        default = "ChartVisibility::default_visible",
        skip_serializing_if = "ChartVisibility::is_visible"
    )]
    pub axis_spine: ChartVisibility,
    #[serde(
        default = "ChartVisibility::default_visible",
        skip_serializing_if = "ChartVisibility::is_visible"
    )]
    pub zero_baseline: ChartVisibility,
    #[serde(
        default = "ChartVisibility::default_hidden",
        skip_serializing_if = "ChartVisibility::is_hidden"
    )]
    pub tick_marks: ChartVisibility,
    #[serde(default, skip_serializing_if = "TickUnitMode::is_default")]
    pub tick_units: TickUnitMode,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub marks: Vec<ChartMarkSpec>,
}

/// Canonical `stackedArea` vertical stacked area chart preset specification.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct StackedAreaSpec {
    pub categories: Vec<String>,
    pub series: Vec<AreaSeriesSpec>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub forecast_start: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub axis_label: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value_fmt: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub y_lim: Option<AxisLimitsSpec>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fill_opacity: Option<f32>,
    #[serde(default, skip_serializing_if = "StackMode::is_absolute")]
    pub stack_mode: StackMode,
    #[serde(default, skip_serializing_if = "EndLabelMode::is_default")]
    pub end_labels: EndLabelMode,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub category_tick_step: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub legend_loc: Option<ChartLegendLoc>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub legend_ncol: Option<u32>,
    #[serde(
        default = "ChartVisibility::default_visible",
        skip_serializing_if = "ChartVisibility::is_visible"
    )]
    pub value_axis: ChartVisibility,
    #[serde(
        default = "ChartVisibility::default_visible",
        skip_serializing_if = "ChartVisibility::is_visible"
    )]
    pub gridlines: ChartVisibility,
    #[serde(
        default = "ChartVisibility::default_visible",
        skip_serializing_if = "ChartVisibility::is_visible"
    )]
    pub axis_spine: ChartVisibility,
    #[serde(
        default = "ChartVisibility::default_visible",
        skip_serializing_if = "ChartVisibility::is_visible"
    )]
    pub zero_baseline: ChartVisibility,
    #[serde(
        default = "ChartVisibility::default_hidden",
        skip_serializing_if = "ChartVisibility::is_hidden"
    )]
    pub tick_marks: ChartVisibility,
    #[serde(default, skip_serializing_if = "TickUnitMode::is_default")]
    pub tick_units: TickUnitMode,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub marks: Vec<ChartMarkSpec>,
}

/// Canonical `varianceBridge` vertical waterfall / variance-bridge chart preset specification.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VarianceBridgeSpec {
    pub steps: Vec<VarianceBridgeStepSpec>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub total_color: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub positive_color: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub negative_color: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub total_label: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub positive_label: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub negative_label: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub axis_label: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value_fmt: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub y_lim: Option<AxisLimitsSpec>,
    #[serde(default = "default_show_values")]
    pub show_values: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value_label_placement: Option<ValueLabelPlacement>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub category_tick_step: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub legend_loc: Option<ChartLegendLoc>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub legend_ncol: Option<u32>,
    #[serde(
        default = "ChartVisibility::default_visible",
        skip_serializing_if = "ChartVisibility::is_visible"
    )]
    pub value_axis: ChartVisibility,
    #[serde(
        default = "ChartVisibility::default_visible",
        skip_serializing_if = "ChartVisibility::is_visible"
    )]
    pub gridlines: ChartVisibility,
    #[serde(
        default = "ChartVisibility::default_visible",
        skip_serializing_if = "ChartVisibility::is_visible"
    )]
    pub axis_spine: ChartVisibility,
    #[serde(
        default = "ChartVisibility::default_visible",
        skip_serializing_if = "ChartVisibility::is_visible"
    )]
    pub zero_baseline: ChartVisibility,
    #[serde(
        default = "ChartVisibility::default_hidden",
        skip_serializing_if = "ChartVisibility::is_hidden"
    )]
    pub tick_marks: ChartVisibility,
    #[serde(default, skip_serializing_if = "TickUnitMode::is_default")]
    pub tick_units: TickUnitMode,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub marks: Vec<ChartMarkSpec>,
}

/// Canonical `horizontalBars` single-series horizontal bar chart preset specification.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct HorizontalBarsSpec {
    pub categories: Vec<String>,
    pub values: Vec<f64>,
    #[serde(default, skip_serializing_if = "BarStyle::is_default")]
    pub style: BarStyle,
    #[serde(default, skip_serializing_if = "BarColorMode::is_default")]
    pub color_mode: BarColorMode,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub highlight_index: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bar_color: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub positive_color: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub negative_color: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub highlight_color: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bar_label: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub positive_label: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub negative_label: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub highlight_label: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub axis_label: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value_fmt: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub x_lim: Option<AxisLimitsSpec>,
    #[serde(default = "default_show_values")]
    pub show_values: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value_label_placement: Option<ValueLabelPlacement>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value_labels: Option<Vec<Option<String>>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub legend_loc: Option<ChartLegendLoc>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub legend_ncol: Option<u32>,
    #[serde(
        default = "ChartVisibility::default_visible",
        skip_serializing_if = "ChartVisibility::is_visible"
    )]
    pub value_axis: ChartVisibility,
    #[serde(
        default = "ChartVisibility::default_visible",
        skip_serializing_if = "ChartVisibility::is_visible"
    )]
    pub gridlines: ChartVisibility,
    #[serde(
        default = "ChartVisibility::default_visible",
        skip_serializing_if = "ChartVisibility::is_visible"
    )]
    pub axis_spine: ChartVisibility,
    #[serde(
        default = "ChartVisibility::default_visible",
        skip_serializing_if = "ChartVisibility::is_visible"
    )]
    pub zero_baseline: ChartVisibility,
    #[serde(
        default = "ChartVisibility::default_hidden",
        skip_serializing_if = "ChartVisibility::is_hidden"
    )]
    pub tick_marks: ChartVisibility,
    #[serde(default, skip_serializing_if = "XAxisPosition::is_default")]
    pub x_axis_position: XAxisPosition,
    #[serde(default, skip_serializing_if = "TickUnitMode::is_default")]
    pub tick_units: TickUnitMode,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub marks: Vec<ChartMarkSpec>,
}

/// Canonical `groupedHorizontalBars` clustered horizontal bar chart preset specification.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GroupedHorizontalBarsSpec {
    pub categories: Vec<String>,
    pub series: Vec<BarSeriesSpec>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub axis_label: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value_fmt: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub x_lim: Option<AxisLimitsSpec>,
    #[serde(default = "default_show_values")]
    pub show_values: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value_label_placement: Option<ValueLabelPlacement>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub legend_loc: Option<ChartLegendLoc>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub legend_ncol: Option<u32>,
    #[serde(
        default = "ChartVisibility::default_visible",
        skip_serializing_if = "ChartVisibility::is_visible"
    )]
    pub value_axis: ChartVisibility,
    #[serde(
        default = "ChartVisibility::default_visible",
        skip_serializing_if = "ChartVisibility::is_visible"
    )]
    pub gridlines: ChartVisibility,
    #[serde(
        default = "ChartVisibility::default_visible",
        skip_serializing_if = "ChartVisibility::is_visible"
    )]
    pub axis_spine: ChartVisibility,
    #[serde(
        default = "ChartVisibility::default_visible",
        skip_serializing_if = "ChartVisibility::is_visible"
    )]
    pub zero_baseline: ChartVisibility,
    #[serde(
        default = "ChartVisibility::default_hidden",
        skip_serializing_if = "ChartVisibility::is_hidden"
    )]
    pub tick_marks: ChartVisibility,
    #[serde(default, skip_serializing_if = "XAxisPosition::is_default")]
    pub x_axis_position: XAxisPosition,
    #[serde(default, skip_serializing_if = "TickUnitMode::is_default")]
    pub tick_units: TickUnitMode,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub marks: Vec<ChartMarkSpec>,
}

/// Canonical `stackedHorizontalBars` diverging stacked horizontal bar chart preset specification.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct StackedHorizontalBarsSpec {
    pub categories: Vec<String>,
    pub series: Vec<BarSeriesSpec>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub axis_label: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value_fmt: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub x_lim: Option<AxisLimitsSpec>,
    #[serde(default = "default_show_totals")]
    pub show_totals: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub total_labels: Option<Vec<Option<String>>>,
    #[serde(default, skip_serializing_if = "SegmentLabelMode::is_default")]
    pub segment_labels: SegmentLabelMode,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub legend_loc: Option<ChartLegendLoc>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub legend_ncol: Option<u32>,
    #[serde(
        default = "ChartVisibility::default_visible",
        skip_serializing_if = "ChartVisibility::is_visible"
    )]
    pub value_axis: ChartVisibility,
    #[serde(
        default = "ChartVisibility::default_visible",
        skip_serializing_if = "ChartVisibility::is_visible"
    )]
    pub gridlines: ChartVisibility,
    #[serde(
        default = "ChartVisibility::default_visible",
        skip_serializing_if = "ChartVisibility::is_visible"
    )]
    pub axis_spine: ChartVisibility,
    #[serde(
        default = "ChartVisibility::default_visible",
        skip_serializing_if = "ChartVisibility::is_visible"
    )]
    pub zero_baseline: ChartVisibility,
    #[serde(
        default = "ChartVisibility::default_hidden",
        skip_serializing_if = "ChartVisibility::is_hidden"
    )]
    pub tick_marks: ChartVisibility,
    #[serde(default, skip_serializing_if = "XAxisPosition::is_default")]
    pub x_axis_position: XAxisPosition,
    #[serde(default, skip_serializing_if = "TickUnitMode::is_default")]
    pub tick_units: TickUnitMode,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub marks: Vec<ChartMarkSpec>,
}

/// Single labeled valuation/sensitivity interval inside `FootballFieldSpec`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FootballFieldRangeSpec {
    pub label: String,
    pub low: f64,
    pub high: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub midpoint: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub low_color: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub high_color: Option<String>,
}

/// Canonical `footballField` horizontal valuation range-bar chart preset specification.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FootballFieldSpec {
    pub ranges: Vec<FootballFieldRangeSpec>,
    #[serde(default, skip_serializing_if = "FootballFieldStyle::is_default")]
    pub style: FootballFieldStyle,
    #[serde(default, skip_serializing_if = "FootballFieldColorMode::is_default")]
    pub color_mode: FootballFieldColorMode,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bar_color: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub low_color: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub high_color: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub midpoint_color: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub range_label: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub low_label: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub high_label: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub midpoint_label: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub axis_label: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value_fmt: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub x_lim: Option<AxisLimitsSpec>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub domain_mode: Option<ValueDomainMode>,
    #[serde(default = "default_show_values")]
    pub show_values: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub legend_loc: Option<ChartLegendLoc>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub legend_ncol: Option<u32>,
    #[serde(
        default = "ChartVisibility::default_visible",
        skip_serializing_if = "ChartVisibility::is_visible"
    )]
    pub value_axis: ChartVisibility,
    #[serde(
        default = "ChartVisibility::default_visible",
        skip_serializing_if = "ChartVisibility::is_visible"
    )]
    pub gridlines: ChartVisibility,
    #[serde(
        default = "ChartVisibility::default_visible",
        skip_serializing_if = "ChartVisibility::is_visible"
    )]
    pub axis_spine: ChartVisibility,
    #[serde(
        default = "ChartVisibility::default_visible",
        skip_serializing_if = "ChartVisibility::is_visible"
    )]
    pub zero_baseline: ChartVisibility,
    #[serde(
        default = "ChartVisibility::default_hidden",
        skip_serializing_if = "ChartVisibility::is_hidden"
    )]
    pub tick_marks: ChartVisibility,
    #[serde(default, skip_serializing_if = "XAxisPosition::is_default")]
    pub x_axis_position: XAxisPosition,
    #[serde(default, skip_serializing_if = "TickUnitMode::is_default")]
    pub tick_units: TickUnitMode,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub marks: Vec<ChartMarkSpec>,
}

/// Target axis for dual-linear XY overlay marks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum XyAxis {
    X,
    Y,
}

/// Tagged span covered by a dual-linear XY `band` overlay mark along either `x` or `y`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase", deny_unknown_fields)]
pub enum XyBandSpanSpec {
    X { start: f64, end: f64 },
    Y { start: f64, end: f64 },
}

/// Numeric-axis reference-line overlay mark for dual-linear XY charts.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct XyReferenceLineMarkSpec {
    pub axis: XyAxis,
    pub value: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label_placement: Option<MarkLabelPlacement>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub line_style: Option<StrokeStyle>,
}

/// Shaded background band overlay mark for dual-linear XY charts.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct XyBandMarkSpec {
    pub span: XyBandSpanSpec,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label_placement: Option<MarkLabelPlacement>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub opacity: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub edge_style: Option<StrokeStyle>,
}

/// Standalone point marker overlay mark anchored at `(x, y)` on dual-linear XY charts.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct XyPointMarkerMarkSpec {
    pub x: f64,
    pub y: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shape: Option<ChartMarkerShape>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label_placement: Option<MarkLabelPlacement>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
}

/// Targeted point callout overlay mark anchored at `(x, y)` on dual-linear XY charts.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct XyCalloutMarkSpec {
    pub x: f64,
    pub y: f64,
    pub text: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    #[serde(default, skip_serializing_if = "CalloutStyle::is_default")]
    pub style: CalloutStyle,
    #[serde(default, skip_serializing_if = "CalloutLeaderStyle::is_default")]
    pub leader_style: CalloutLeaderStyle,
    #[serde(default, skip_serializing_if = "CalloutPointer::is_default")]
    pub pointer: CalloutPointer,
}

/// Tagged dual-linear XY chart overlay mark union.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum XyChartMarkSpec {
    ReferenceLine(XyReferenceLineMarkSpec),
    Band(XyBandMarkSpec),
    PointMarker(XyPointMarkerMarkSpec),
    Callout(XyCalloutMarkSpec),
}

/// Placement of the inline 1:1 bubble size legend.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum BubbleSizeLegendLoc {
    Bottom,
    Top,
    None,
}

/// Single `(x, y)` datum inside `ScatterSeriesSpec`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ScatterPointSpec {
    pub x: f64,
    pub y: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
}

/// Single named point series inside `ScatterSpec`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ScatterSeriesSpec {
    pub name: String,
    pub points: Vec<ScatterPointSpec>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shape: Option<ChartMarkerShape>,
}

/// Canonical `scatter` dual-linear XY chart preset specification.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ScatterSpec {
    pub series: Vec<ScatterSeriesSpec>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub x_axis_label: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub y_axis_label: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub x_value_fmt: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub y_value_fmt: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub x_lim: Option<AxisLimitsSpec>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub y_lim: Option<AxisLimitsSpec>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub x_domain_mode: Option<ValueDomainMode>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub y_domain_mode: Option<ValueDomainMode>,
    #[serde(default, skip_serializing_if = "NumericScaleKind::is_default")]
    pub x_scale: NumericScaleKind,
    #[serde(default, skip_serializing_if = "NumericScaleKind::is_default")]
    pub y_scale: NumericScaleKind,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub legend_loc: Option<ChartLegendLoc>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub legend_ncol: Option<u32>,
    #[serde(
        default = "ChartVisibility::default_visible",
        skip_serializing_if = "ChartVisibility::is_visible"
    )]
    pub x_axis: ChartVisibility,
    #[serde(
        default = "ChartVisibility::default_visible",
        skip_serializing_if = "ChartVisibility::is_visible"
    )]
    pub y_axis: ChartVisibility,
    #[serde(default, skip_serializing_if = "XyGridlinesMode::is_default")]
    pub gridlines: XyGridlinesMode,
    #[serde(
        default = "ChartVisibility::default_visible",
        skip_serializing_if = "ChartVisibility::is_visible"
    )]
    pub x_spine: ChartVisibility,
    #[serde(
        default = "ChartVisibility::default_visible",
        skip_serializing_if = "ChartVisibility::is_visible"
    )]
    pub y_spine: ChartVisibility,
    #[serde(default, skip_serializing_if = "XyZeroBaselineMode::is_default")]
    pub zero_baseline: XyZeroBaselineMode,
    #[serde(default, skip_serializing_if = "XyTickMarksMode::is_default")]
    pub tick_marks: XyTickMarksMode,
    #[serde(default, skip_serializing_if = "XAxisPosition::is_default")]
    pub x_axis_position: XAxisPosition,
    #[serde(default, skip_serializing_if = "TickUnitMode::is_default")]
    pub tick_units: TickUnitMode,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub marks: Vec<XyChartMarkSpec>,
}

/// Single `(x, y, size)` datum inside `BubbleSeriesSpec`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BubblePointSpec {
    pub x: f64,
    pub y: f64,
    pub size: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
}

/// Single named weighted bubble series inside `BubbleSpec`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BubbleSeriesSpec {
    pub name: String,
    pub points: Vec<BubblePointSpec>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
}

/// Canonical `bubble` dual-linear XY weighted-area chart preset specification.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BubbleSpec {
    pub series: Vec<BubbleSeriesSpec>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub x_axis_label: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub y_axis_label: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub x_value_fmt: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub y_value_fmt: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub x_lim: Option<AxisLimitsSpec>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub y_lim: Option<AxisLimitsSpec>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub x_domain_mode: Option<ValueDomainMode>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub y_domain_mode: Option<ValueDomainMode>,
    #[serde(default, skip_serializing_if = "NumericScaleKind::is_default")]
    pub x_scale: NumericScaleKind,
    #[serde(default, skip_serializing_if = "NumericScaleKind::is_default")]
    pub y_scale: NumericScaleKind,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub size_label: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub size_fmt: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub size_max: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub size_legend_loc: Option<BubbleSizeLegendLoc>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub size_legend_style: Option<BubbleSizeLegendStyle>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fill_opacity: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub legend_loc: Option<ChartLegendLoc>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub legend_ncol: Option<u32>,
    #[serde(
        default = "ChartVisibility::default_visible",
        skip_serializing_if = "ChartVisibility::is_visible"
    )]
    pub x_axis: ChartVisibility,
    #[serde(
        default = "ChartVisibility::default_visible",
        skip_serializing_if = "ChartVisibility::is_visible"
    )]
    pub y_axis: ChartVisibility,
    #[serde(default, skip_serializing_if = "XyGridlinesMode::is_default")]
    pub gridlines: XyGridlinesMode,
    #[serde(
        default = "ChartVisibility::default_visible",
        skip_serializing_if = "ChartVisibility::is_visible"
    )]
    pub x_spine: ChartVisibility,
    #[serde(
        default = "ChartVisibility::default_visible",
        skip_serializing_if = "ChartVisibility::is_visible"
    )]
    pub y_spine: ChartVisibility,
    #[serde(default, skip_serializing_if = "XyZeroBaselineMode::is_default")]
    pub zero_baseline: XyZeroBaselineMode,
    #[serde(default, skip_serializing_if = "XyTickMarksMode::is_default")]
    pub tick_marks: XyTickMarksMode,
    #[serde(default, skip_serializing_if = "XAxisPosition::is_default")]
    pub x_axis_position: XAxisPosition,
    #[serde(default, skip_serializing_if = "TickUnitMode::is_default")]
    pub tick_units: TickUnitMode,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub marks: Vec<XyChartMarkSpec>,
}

/// Single `(x, y)` datum inside `XyLineSeriesSpec`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct XyLinePointSpec {
    pub x: f64,
    pub y: f64,
}

/// Single named numeric-X line series inside `XyLinesSpec`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct XyLineSeriesSpec {
    pub name: String,
    pub points: Vec<XyLinePointSpec>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub line_style: Option<StrokeStyle>,
    #[serde(default, skip_serializing_if = "SeriesMarker::is_auto")]
    pub marker: SeriesMarker,
    #[serde(default, skip_serializing_if = "SeriesEmphasis::is_default")]
    pub emphasis: SeriesEmphasis,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub marker_placement: Option<MarkerPlacement>,
}

/// Canonical `xyLines` dual-linear numeric-X multi-series line chart preset specification.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct XyLinesSpec {
    pub series: Vec<XyLineSeriesSpec>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub x_axis_label: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub y_axis_label: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub x_value_fmt: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub y_value_fmt: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub x_lim: Option<AxisLimitsSpec>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub y_lim: Option<AxisLimitsSpec>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub x_domain_mode: Option<ValueDomainMode>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub y_domain_mode: Option<ValueDomainMode>,
    #[serde(default, skip_serializing_if = "NumericScaleKind::is_default")]
    pub x_scale: NumericScaleKind,
    #[serde(default, skip_serializing_if = "NumericScaleKind::is_default")]
    pub y_scale: NumericScaleKind,
    #[serde(default, skip_serializing_if = "LineInterpolation::is_default")]
    pub interpolation: LineInterpolation,
    #[serde(default, skip_serializing_if = "EndLabelMode::is_default")]
    pub end_labels: EndLabelMode,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub legend_loc: Option<ChartLegendLoc>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub legend_ncol: Option<u32>,
    #[serde(
        default = "ChartVisibility::default_visible",
        skip_serializing_if = "ChartVisibility::is_visible"
    )]
    pub x_axis: ChartVisibility,
    #[serde(
        default = "ChartVisibility::default_visible",
        skip_serializing_if = "ChartVisibility::is_visible"
    )]
    pub y_axis: ChartVisibility,
    #[serde(default, skip_serializing_if = "XyGridlinesMode::is_default")]
    pub gridlines: XyGridlinesMode,
    #[serde(
        default = "ChartVisibility::default_visible",
        skip_serializing_if = "ChartVisibility::is_visible"
    )]
    pub x_spine: ChartVisibility,
    #[serde(
        default = "ChartVisibility::default_visible",
        skip_serializing_if = "ChartVisibility::is_visible"
    )]
    pub y_spine: ChartVisibility,
    #[serde(default, skip_serializing_if = "XyZeroBaselineMode::is_default")]
    pub zero_baseline: XyZeroBaselineMode,
    #[serde(default, skip_serializing_if = "XyTickMarksMode::is_default")]
    pub tick_marks: XyTickMarksMode,
    #[serde(default, skip_serializing_if = "XAxisPosition::is_default")]
    pub x_axis_position: XAxisPosition,
    #[serde(default, skip_serializing_if = "TickUnitMode::is_default")]
    pub tick_units: TickUnitMode,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub marks: Vec<XyChartMarkSpec>,
}

/// Placement of the external legend on polar (`pie` / `donut`) charts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PieLegendLoc {
    Right,
    Bottom,
    Top,
    None,
}

/// Label content mode for polar (`pie` / `donut`) slice labels.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SliceLabelMode {
    #[default]
    Percent,
    Value,
    NameAndPercent,
    NameAndValue,
    None,
}

impl SliceLabelMode {
    /// Returns `true` when this mode is the default `Percent`.
    pub const fn is_default(&self) -> bool {
        match self {
            Self::Percent => true,
            Self::Value | Self::NameAndPercent | Self::NameAndValue | Self::None => false,
        }
    }

    /// Returns `true` when slice labels are disabled (`None`).
    pub(crate) const fn is_none(self) -> bool {
        match self {
            Self::None => true,
            Self::Percent | Self::Value | Self::NameAndPercent | Self::NameAndValue => false,
        }
    }
}

/// Placement policy for polar (`pie` / `donut`) slice labels.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SliceLabelPlacement {
    #[default]
    Auto,
    Inside,
    Outside,
}

impl SliceLabelPlacement {
    /// Returns `true` when this placement is the default `Auto`.
    pub const fn is_default(&self) -> bool {
        match self {
            Self::Auto => true,
            Self::Inside | Self::Outside => false,
        }
    }
}

/// Single labeled positive slice inside `PieSpec` and `DonutSpec`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PieSliceSpec {
    pub label: String,
    pub value: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
}

/// Canonical `pie` polar part-to-whole chart preset specification.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PieSpec {
    pub slices: Vec<PieSliceSpec>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value_fmt: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub percent_fmt: Option<String>,
    #[serde(default, skip_serializing_if = "SliceLabelMode::is_default")]
    pub slice_labels: SliceLabelMode,
    #[serde(default, skip_serializing_if = "SliceLabelPlacement::is_default")]
    pub label_placement: SliceLabelPlacement,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub legend_loc: Option<PieLegendLoc>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub legend_ncol: Option<u32>,
}

/// Canonical `donut` polar ring chart preset specification with optional center readout.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DonutSpec {
    pub slices: Vec<PieSliceSpec>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub inner_radius_ratio: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub center_value: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub center_label: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value_fmt: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub percent_fmt: Option<String>,
    #[serde(default, skip_serializing_if = "SliceLabelMode::is_default")]
    pub slice_labels: SliceLabelMode,
    #[serde(default, skip_serializing_if = "SliceLabelPlacement::is_default")]
    pub label_placement: SliceLabelPlacement,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub legend_loc: Option<PieLegendLoc>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub legend_ncol: Option<u32>,
}

/// Ribbon color inheritance mode for `sankey` flow charts.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SankeyLinkColorMode {
    #[default]
    Source,
    Target,
    Neutral,
}

impl SankeyLinkColorMode {
    /// Returns `true` when this mode is the default `Source`.
    pub const fn is_default(&self) -> bool {
        match self {
            Self::Source => true,
            Self::Target | Self::Neutral => false,
        }
    }
}

/// Node label formatting mode for `sankey` flow charts.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SankeyNodeLabelMode {
    #[default]
    NameAndValue,
    NameAndPercent,
    NameValueAndPercent,
    Name,
    None,
}

impl SankeyNodeLabelMode {
    /// Returns `true` when this mode is the default `NameAndValue`.
    pub const fn is_default(&self) -> bool {
        match self {
            Self::NameAndValue => true,
            Self::NameAndPercent | Self::NameValueAndPercent | Self::Name | Self::None => false,
        }
    }

    /// Returns `true` when node labels are disabled (`None`).
    pub(crate) const fn is_none(self) -> bool {
        match self {
            Self::None => true,
            Self::NameAndValue | Self::NameAndPercent | Self::NameValueAndPercent | Self::Name => {
                false
            }
        }
    }
}

/// Single uniquely identified node inside a `SankeyStageSpec`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SankeyNodeSpec {
    pub id: String,
    pub label: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value: Option<f64>,
}

/// Ordered stage column containing vertical top-to-bottom nodes inside `SankeySpec`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SankeyStageSpec {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    pub nodes: Vec<SankeyNodeSpec>,
}

/// Directed forward flow link between two declared nodes in `SankeySpec`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SankeyLinkSpec {
    pub source: String,
    pub target: String,
    pub value: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
}

/// Canonical `sankey` staged flow diagram chart preset specification.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SankeySpec {
    pub stages: Vec<SankeyStageSpec>,
    pub links: Vec<SankeyLinkSpec>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value_fmt: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub percent_fmt: Option<String>,
    #[serde(default, skip_serializing_if = "SankeyNodeLabelMode::is_default")]
    pub node_labels: SankeyNodeLabelMode,
    #[serde(default, skip_serializing_if = "SankeyLinkColorMode::is_default")]
    pub link_color_mode: SankeyLinkColorMode,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fill_opacity: Option<f32>,
}

/// Sorting order applied before squarified treemap layout (`descending` by value or `none` declaration order).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TreemapSort {
    #[default]
    Descending,
    None,
}

impl TreemapSort {
    /// Returns `true` when this sort order is the default `Descending`.
    pub const fn is_default(&self) -> bool {
        match self {
            Self::Descending => true,
            Self::None => false,
        }
    }
}

/// Content mode for treemap tile labels and `groupedTreemap` group header strips.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TreemapLabelMode {
    NameAndPercent,
    NameAndValue,
    NameValueAndPercent,
    Name,
    None,
}

impl TreemapLabelMode {
    /// Default label mode for treemap tiles (`nameAndPercent`).
    pub const fn default_tile_labels() -> Self {
        Self::NameAndPercent
    }

    /// Returns `true` when this mode is the default tile label mode (`NameAndPercent`).
    pub const fn is_default_tile_labels(&self) -> bool {
        match self {
            Self::NameAndPercent => true,
            Self::NameAndValue | Self::NameValueAndPercent | Self::Name | Self::None => false,
        }
    }

    /// Default label mode for `groupedTreemap` group headers (`name`).
    pub const fn default_group_labels() -> Self {
        Self::Name
    }

    /// Returns `true` when this mode is the default group header label mode (`Name`).
    pub const fn is_default_group_labels(&self) -> bool {
        match self {
            Self::Name => true,
            Self::NameAndPercent | Self::NameAndValue | Self::NameValueAndPercent | Self::None => {
                false
            }
        }
    }

    /// Returns `true` when labels are disabled (`None`).
    pub(crate) const fn is_none(self) -> bool {
        match self {
            Self::None => true,
            Self::NameAndPercent | Self::NameAndValue | Self::NameValueAndPercent | Self::Name => {
                false
            }
        }
    }
}

/// Placement of the optional external legend on `treemap` and `groupedTreemap` charts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TreemapLegendLoc {
    Top,
    Bottom,
    Right,
    None,
}

/// Single labeled positive tile inside `TreemapSpec` and `TreemapGroupSpec`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TreemapItemSpec {
    pub label: String,
    pub value: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
}

/// Named 2-level group containing positive items inside `GroupedTreemapSpec`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TreemapGroupSpec {
    pub label: String,
    pub items: Vec<TreemapItemSpec>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
}

/// Canonical `treemap` 1-level proportional-area chart preset specification.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TreemapSpec {
    pub items: Vec<TreemapItemSpec>,
    #[serde(default, skip_serializing_if = "TreemapSort::is_default")]
    pub sort: TreemapSort,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value_fmt: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub percent_fmt: Option<String>,
    #[serde(
        default = "TreemapLabelMode::default_tile_labels",
        skip_serializing_if = "TreemapLabelMode::is_default_tile_labels"
    )]
    pub tile_labels: TreemapLabelMode,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub legend_loc: Option<TreemapLegendLoc>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub legend_ncol: Option<u32>,
}

/// Canonical `groupedTreemap` 2-level hierarchical proportional-area chart preset specification.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GroupedTreemapSpec {
    pub groups: Vec<TreemapGroupSpec>,
    #[serde(default, skip_serializing_if = "TreemapTiling::is_default")]
    pub tiling: TreemapTiling,
    #[serde(default, skip_serializing_if = "TreemapSort::is_default")]
    pub sort: TreemapSort,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value_fmt: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub percent_fmt: Option<String>,
    #[serde(
        default = "TreemapLabelMode::default_tile_labels",
        skip_serializing_if = "TreemapLabelMode::is_default_tile_labels"
    )]
    pub tile_labels: TreemapLabelMode,
    #[serde(default, skip_serializing_if = "TreemapPercentBase::is_default")]
    pub tile_percent_base: TreemapPercentBase,
    #[serde(
        default = "TreemapLabelMode::default_group_labels",
        skip_serializing_if = "TreemapLabelMode::is_default_group_labels"
    )]
    pub group_labels: TreemapLabelMode,
    #[serde(default, skip_serializing_if = "is_false")]
    pub show_group_totals: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub legend_loc: Option<TreemapLegendLoc>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub legend_ncol: Option<u32>,
}

/// Tagged chart preset union embedded inside `ChartNodeSpec`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum ChartSpec {
    TimelineBars(TimelineBarsSpec),
    StackedTimelineBars(StackedTimelineBarsSpec),
    GroupedBars(GroupedBarsSpec),
    MultiScenarioLines(MultiScenarioLinesSpec),
    StackedArea(StackedAreaSpec),
    VarianceBridge(VarianceBridgeSpec),
    HorizontalBars(HorizontalBarsSpec),
    GroupedHorizontalBars(GroupedHorizontalBarsSpec),
    StackedHorizontalBars(StackedHorizontalBarsSpec),
    FootballField(FootballFieldSpec),
    Scatter(ScatterSpec),
    Bubble(BubbleSpec),
    XyLines(XyLinesSpec),
    Pie(PieSpec),
    Donut(DonutSpec),
    Sankey(SankeySpec),
    Treemap(TreemapSpec),
    GroupedTreemap(GroupedTreemapSpec),
}

/// Canonical `chart` layout leaf node.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ChartNodeSpec {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    pub spec: ChartSpec,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
}
