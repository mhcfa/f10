//! Pure-Rust Cartesian overlay marks (`referenceLine`, `categoryLine`, `band`, `pointMarker`,
//! `callout`, `growthArrow`, `lineOverlay`), mark legend resolution, and shared collision/geometry
//! engine.

mod band;
mod bar_label;
mod callout;
mod collision;
mod common;
mod geom;
mod growth_arrow;
mod line_overlay;
mod point_marker;
mod reference_line;
mod render;
mod scoring;
mod xy;

use crate::charts::bars::ClusterSlotLayout;
use crate::charts::cartesian::{
    CartesianPlotContext, ChartLegendLoc, ChartOrientation, LegendEntry, LegendLineStroke,
    LegendSwatch,
};
use crate::charts::multi_scenario_lines::series::validate_series_marker_placement;
use crate::charts::scales::{validate_chart_text, validate_multiline_chart_text};
use crate::charts::scene::{
    ChartClipState, ChartError, ChartMarkerShape, CollisionDetailList, LabeledRect,
};
use crate::charts::tag::ChartMarkKind;
use crate::charts::theme::ChartTheme;
use crate::format::{ValueFormatSpec, format_number};
use crate::geometry::normalize_f64_zero;
use crate::spec::{
    CalloutLeaderStyle, CalloutPointer, CalloutStyle, GrowthArrowStyle, LineInterpolation,
    MarkerPlacement, Rgba, SeriesEmphasis, SeriesMarker, StrokeStyle, ValueDomainMode,
};
pub(crate) use crate::spec::{CategoryLinePosition, MarkLabelPlacement};

pub(crate) use self::bar_label::{
    BarHostRect, BarLabelHost, BarLabelPlacement, BarObstacleSpan, LabelBackdrop,
    PrimaryBarLabelHost, PrimaryLabelEntry,
};
pub(crate) use self::callout::{callout_dot_outer_radius_pt, callout_has_anchor_visual};
use self::collision::{BarLabelCollisionContext, detect_chart_label_collisions};
pub(crate) use self::common::{
    PlotCanvas, collect_hard_obstacles, collect_xy_hard_obstacles, mark_label_gap_pt,
};
#[cfg(feature = "pptx")]
pub(crate) use self::geom::liang_barsky_clip;
#[cfg(test)]
pub(crate) use self::geom::segment_interior_overlap_length;
pub(crate) use self::geom::{
    Aabb, AreaTrapezoid, Segment2D, SeriesObstacles, segment_intersects_aabb, segments_intersect,
};
pub(crate) use self::growth_arrow::{
    GrowthArrowPadOptions, GrowthArrowPrimaryLabels, apply_growth_arrow_frame_pads,
};
pub use self::line_overlay::extract_secondary_axis_spec;
pub(crate) use self::line_overlay::has_secondary_line_overlay;
use self::line_overlay::resolve_line_overlay_style;
pub(crate) use self::point_marker::{
    POINT_MARKER_HALO_STROKE_PT, POINT_MARKER_RADIUS_COMPACT_PT, POINT_MARKER_RADIUS_REGULAR_PT,
    point_marker_label_candidates, point_marker_obstacle_aabb, point_marker_radius_f64,
};
pub(crate) use self::reference_line::{
    REF_LINE_AVOID_PAD_PT, REF_LINE_WIDTH_REGULAR, count_vertical_ref_line_crossings,
    ref_line_stroke_width_pt,
};
use self::render::render_overlay_marks;
#[cfg(feature = "raster")]
pub(crate) use self::scoring::label_backdrop_pad_x_pt;
pub(crate) use self::scoring::{
    LabelSlotScore, compute_hard_overlap_area, compute_series_overlap_score, emit_label_backdrop,
    expand_label_backdrop, label_backdrop_pad_y_pt, score_label_slot,
};
#[cfg(test)]
pub(crate) use self::xy::collect_xy_mark_legend_entries;
pub(crate) use self::xy::{
    XyAxisLimitKinds, finalize_xy_overlay_marks_and_collisions, resolve_xy_chart_legend,
    validate_xy_marks,
};
pub(crate) use self::xy::{
    XyBandMark, XyBandSpan, XyCalloutMark, XyChartMark, XyPointMarkerMark, XyReferenceLineMark,
    collect_xy_mark_domain_values,
};

/// Default fill alpha multiplier for `band` overlay marks when `opacity` is omitted.
pub const DEFAULT_BAND_OPACITY: f32 = 0.12;

/// Minimum boosted fill opacity for visible (`opacity > 0.0`) band and bubble legend swatches.
pub(crate) const MIN_VISIBLE_BAND_SWATCH_OPACITY: f32 = 0.30;

/// Default marker geometry for `pointMarker` overlay marks when `shape` is omitted.
pub const DEFAULT_POINT_MARKER_SHAPE: ChartMarkerShape = ChartMarkerShape::Diamond;

/// Bound span covered by a `band` overlay mark along either the value or category axis.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum BandSpan {
    Value {
        start: f64,
        end: f64,
    },
    Category {
        start_index: usize,
        end_index: usize,
    },
}

/// Bound value-axis reference-line overlay mark (horizontal on vertical charts, vertical on
/// horizontal charts).
#[derive(Debug, Clone, PartialEq)]
pub struct ReferenceLineMark {
    pub value: f64,
    pub label: Option<String>,
    pub label_placement: Option<MarkLabelPlacement>,
    pub color: Option<Rgba>,
    pub line_style: Option<StrokeStyle>,
}

/// Bound category-axis reference-line overlay mark (vertical on vertical charts, horizontal on
/// horizontal charts).
#[derive(Debug, Clone, PartialEq)]
pub struct CategoryLineMark {
    pub category_index: usize,
    pub position: CategoryLinePosition,
    pub label: Option<String>,
    pub label_placement: Option<MarkLabelPlacement>,
    pub color: Option<Rgba>,
    pub line_style: Option<StrokeStyle>,
}

/// Bound shaded target-range or category-period background band overlay mark.
#[derive(Debug, Clone, PartialEq)]
pub struct BandMark {
    pub span: BandSpan,
    pub label: Option<String>,
    pub label_placement: Option<MarkLabelPlacement>,
    pub color: Option<Rgba>,
    pub opacity: Option<f32>,
    pub edge_style: Option<StrokeStyle>,
}

/// Bound standalone point marker overlay mark anchored at `(category_index, value)` on vertical
/// charts and transposed to `(value, category_index)` on horizontal charts.
#[derive(Debug, Clone, PartialEq)]
pub struct PointMarkerMark {
    pub category_index: usize,
    pub value: f64,
    pub shape: Option<ChartMarkerShape>,
    pub label: Option<String>,
    pub label_placement: Option<MarkLabelPlacement>,
    pub color: Option<Rgba>,
}

/// Bound targeted point callout overlay mark anchored at `(category_index, value)` on vertical
/// charts and transposed to `(value, category_index)` on horizontal charts.
#[derive(Debug, Clone, PartialEq)]
pub struct CalloutMark {
    pub category_index: usize,
    pub value: f64,
    pub text: String,
    pub color: Option<Rgba>,
    pub style: CalloutStyle,
    pub leader_style: CalloutLeaderStyle,
    pub pointer: CalloutPointer,
}

/// Bound stepped growth/delta bracket overlay mark spanning `(start_index, start_value)` to
/// `(end_index, end_value)` with an arrowhead terminating at the end anchor and a pill or plain label.
#[derive(Debug, Clone, PartialEq)]
pub struct GrowthArrowMark {
    pub start_index: usize,
    pub end_index: usize,
    pub start_series_index: Option<usize>,
    pub end_series_index: Option<usize>,
    pub start_value: f64,
    pub end_value: f64,
    pub label: String,
    pub color: Option<Rgba>,
    pub style: GrowthArrowStyle,
}

/// Bound axis binding for a `lineOverlay` mark (`Primary` or `Secondary` right-hand Y-axis).
#[derive(Debug, Clone, PartialEq)]
pub enum LineOverlayAxis {
    Primary,
    Secondary {
        axis_label: Option<String>,
        value_fmt: Option<ValueFormatSpec>,
        y_lim: Option<(f64, f64)>,
        domain_mode: Option<ValueDomainMode>,
    },
}

/// Bound sparse trend/ratio `lineOverlay` mark (vertical Cartesian charts only).
#[derive(Debug, Clone, PartialEq)]
pub struct LineOverlayMark {
    pub values: Vec<Option<f64>>,
    pub axis: LineOverlayAxis,
    pub label: Option<String>,
    pub color: Option<Rgba>,
    pub line_style: Option<StrokeStyle>,
    pub interpolation: LineInterpolation,
    pub marker: SeriesMarker,
    pub emphasis: SeriesEmphasis,
    pub marker_placement: Option<MarkerPlacement>,
    pub show_values: bool,
}

/// Bound Cartesian chart overlay mark.
#[derive(Debug, Clone, PartialEq)]
pub enum ChartMark {
    ReferenceLine(ReferenceLineMark),
    CategoryLine(CategoryLineMark),
    Band(BandMark),
    PointMarker(PointMarkerMark),
    Callout(CalloutMark),
    GrowthArrow(GrowthArrowMark),
    LineOverlay(LineOverlayMark),
}

impl ChartMark {
    pub(crate) const fn kind(&self) -> ChartMarkKind {
        match self {
            Self::ReferenceLine(_) => ChartMarkKind::ReferenceLine,
            Self::CategoryLine(_) => ChartMarkKind::CategoryLine,
            Self::Band(_) => ChartMarkKind::Band,
            Self::PointMarker(_) => ChartMarkKind::PointMarker,
            Self::Callout(_) => ChartMarkKind::Callout,
            Self::GrowthArrow(_) => ChartMarkKind::GrowthArrow,
            Self::LineOverlay(_) => ChartMarkKind::LineOverlay,
        }
    }

    pub(crate) fn label(&self) -> Option<&str> {
        match self {
            Self::ReferenceLine(m) => m.label.as_deref(),
            Self::CategoryLine(m) => m.label.as_deref(),
            Self::Band(m) => m.label.as_deref(),
            Self::PointMarker(m) => m.label.as_deref(),
            Self::Callout(m) => Some(m.text.as_str()),
            Self::GrowthArrow(m) => Some(m.label.as_str()),
            Self::LineOverlay(m) => m.label.as_deref(),
        }
    }

    pub(crate) const fn is_growth_arrow(&self) -> bool {
        match self {
            Self::GrowthArrow(_) => true,
            Self::ReferenceLine(_)
            | Self::CategoryLine(_)
            | Self::Band(_)
            | Self::PointMarker(_)
            | Self::Callout(_)
            | Self::LineOverlay(_) => false,
        }
    }
}

/// Optional preset metadata threaded into overlay mark rendering.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct PrimaryOverlayContext<'a> {
    pub(crate) bar_label_hosts: Option<&'a [PrimaryBarLabelHost]>,
    pub(crate) cluster_layout: Option<ClusterSlotLayout>,
    pub(crate) series_marker_rects: &'a [Aabb],
}

/// Overlay mark rendering summary consumed by unified collision diagnostics.
#[derive(Debug, Clone, Default)]
pub(super) struct OverlayMarksOutcome {
    pub mark_label_boxes: Vec<LabeledRect>,
    pub primary_overlay_marker_overlaps: CollisionDetailList,
    pub primary_point_marker_overlaps: CollisionDetailList,
    pub callout_overlaps: CollisionDetailList,
    pub callout_out_of_bounds: CollisionDetailList,
    pub callout_leader_or_anchor_overlaps: CollisionDetailList,
    pub clip_state: ChartClipState,
    pub secondary_clip_state: ChartClipState,
}

/// Multiplies `color.a` by `opacity` (`0.0..=1.0`), rounding and clamping to `0..=255`.
pub(crate) fn scale_rgba_alpha(color: Rgba, opacity: f32) -> Rgba {
    let scaled = (f64::from(color.a) * f64::from(opacity))
        .round()
        .clamp(0.0, 255.0) as u8;
    Rgba {
        r: color.r,
        g: color.g,
        b: color.b,
        a: scaled,
    }
}

fn default_mark_accent_color(theme: &ChartTheme) -> Rgba {
    theme.series.first().copied().unwrap_or(theme.label_color)
}

fn resolve_reference_line_color(color: Option<Rgba>, theme: &ChartTheme) -> Rgba {
    color.unwrap_or(theme.reference_line_color)
}

fn resolve_band_color(color: Option<Rgba>, theme: &ChartTheme) -> Rgba {
    color.unwrap_or(theme.actual_color)
}

fn resolve_point_marker_color(color: Option<Rgba>, theme: &ChartTheme) -> Rgba {
    color.unwrap_or(theme.reference_line_color)
}

fn resolve_callout_color(color: Option<Rgba>, theme: &ChartTheme) -> Rgba {
    color.unwrap_or_else(|| default_mark_accent_color(theme))
}

fn resolve_growth_arrow_color(
    color: Option<Rgba>,
    start_value: f64,
    end_value: f64,
    theme: &ChartTheme,
) -> Rgba {
    if let Some(explicit) = color {
        return explicit;
    }
    let start = normalize_f64_zero(start_value);
    let end = normalize_f64_zero(end_value);
    if end > start {
        theme.positive_color
    } else if end < start {
        theme.negative_color
    } else {
        theme.reference_line_color
    }
}

fn legend_label(label: Option<&str>, placement: Option<MarkLabelPlacement>) -> Option<&str> {
    let text = label?;
    match placement {
        Some(MarkLabelPlacement::Legend) => Some(text),
        Some(MarkLabelPlacement::Inline) | None => None,
    }
}

pub(super) fn reference_line_legend_entry(
    label: Option<&str>,
    label_placement: Option<MarkLabelPlacement>,
    color: Option<Rgba>,
    line_style: Option<StrokeStyle>,
    theme: &ChartTheme,
) -> Option<LegendEntry> {
    let text = legend_label(label, label_placement)?;
    Some(LegendEntry {
        label: text.to_owned(),
        color: resolve_reference_line_color(color, theme),
        swatch: LegendSwatch::Line {
            style: line_style.unwrap_or(StrokeStyle::Dashed),
            marker: None,
            stroke: LegendLineStroke::Fixed(REF_LINE_WIDTH_REGULAR),
        },
    })
}

pub(super) fn band_legend_entry(
    label: Option<&str>,
    label_placement: Option<MarkLabelPlacement>,
    color: Option<Rgba>,
    opacity: Option<f32>,
    theme: &ChartTheme,
) -> Option<LegendEntry> {
    let text = legend_label(label, label_placement)?;
    let base_color = resolve_band_color(color, theme);
    let opacity = opacity.unwrap_or(DEFAULT_BAND_OPACITY);
    let swatch_opacity = if opacity > 0.0 {
        opacity.max(MIN_VISIBLE_BAND_SWATCH_OPACITY)
    } else {
        0.0
    };
    Some(LegendEntry {
        label: text.to_owned(),
        color: scale_rgba_alpha(base_color, swatch_opacity),
        swatch: LegendSwatch::Band {
            stroke: Some(base_color),
        },
    })
}

pub(super) fn point_marker_legend_entry(
    label: Option<&str>,
    label_placement: Option<MarkLabelPlacement>,
    color: Option<Rgba>,
    shape: Option<ChartMarkerShape>,
    theme: &ChartTheme,
) -> Option<LegendEntry> {
    let text = legend_label(label, label_placement)?;
    Some(LegendEntry {
        label: text.to_owned(),
        color: resolve_point_marker_color(color, theme),
        swatch: LegendSwatch::Marker {
            shape: shape.unwrap_or(DEFAULT_POINT_MARKER_SHAPE),
            stroke: Some(theme.marker_halo_color),
        },
    })
}

/// Collects legend entries contributed by marks (`label_placement == Some(Legend)` on
/// `referenceLine`/`categoryLine`/`band`/`pointMarker`, plus `lineOverlay` marks with
/// `label: Some(_)`) in declaration order, without deduplication and independent of value-axis
/// clipping.
pub fn collect_mark_legend_entries(marks: &[ChartMark], theme: &ChartTheme) -> Vec<LegendEntry> {
    let mut entries = Vec::new();
    let mut line_overlay_idx = 0_usize;
    for mark in marks {
        match mark {
            ChartMark::ReferenceLine(rl) => {
                if let Some(entry) = reference_line_legend_entry(
                    rl.label.as_deref(),
                    rl.label_placement,
                    rl.color,
                    rl.line_style,
                    theme,
                ) {
                    entries.push(entry);
                }
            }
            ChartMark::CategoryLine(cl) => {
                if let Some(entry) = reference_line_legend_entry(
                    cl.label.as_deref(),
                    cl.label_placement,
                    cl.color,
                    cl.line_style,
                    theme,
                ) {
                    entries.push(entry);
                }
            }
            ChartMark::Band(band) => {
                if let Some(entry) = band_legend_entry(
                    band.label.as_deref(),
                    band.label_placement,
                    band.color,
                    band.opacity,
                    theme,
                ) {
                    entries.push(entry);
                }
            }
            ChartMark::PointMarker(pm) => {
                if let Some(entry) = point_marker_legend_entry(
                    pm.label.as_deref(),
                    pm.label_placement,
                    pm.color,
                    pm.shape,
                    theme,
                ) {
                    entries.push(entry);
                }
            }
            ChartMark::LineOverlay(lo) => {
                let overlay_idx = line_overlay_idx;
                line_overlay_idx += 1;
                if let Some(label) = lo.label.as_deref() {
                    let style = resolve_line_overlay_style(lo, overlay_idx, theme);
                    entries.push(LegendEntry {
                        label: label.to_owned(),
                        color: style.color,
                        swatch: LegendSwatch::Line {
                            style: style.line_style,
                            marker: style.marker,
                            stroke: LegendLineStroke::Emphasis(style.emphasis),
                        },
                    });
                }
            }
            ChartMark::Callout(_) | ChartMark::GrowthArrow(_) => {}
        }
    }
    entries
}

/// Preset legend default behavior when caller omits `legend_loc` (`None`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PresetLegendDefault {
    /// Emit `[preset_entries..., mark_entries...]` at `Top` whenever non-empty.
    ShowWhenNonEmpty,
    /// Hide preset legend entries when `legend_loc` is omitted; auto-show marks-only `Top` legend
    /// when `mark_entries` is non-empty.
    SuppressByDefault,
}

pub(super) fn resolve_legend_with_entries(
    mut preset_entries: Vec<LegendEntry>,
    mark_entries: Vec<LegendEntry>,
    requested_loc: Option<ChartLegendLoc>,
    default_policy: PresetLegendDefault,
) -> (Vec<LegendEntry>, Option<ChartLegendLoc>) {
    match requested_loc {
        Some(ChartLegendLoc::None) => {
            preset_entries.extend(mark_entries);
            (preset_entries, Some(ChartLegendLoc::None))
        }
        Some(
            loc @ (ChartLegendLoc::Top
            | ChartLegendLoc::Bottom
            | ChartLegendLoc::UpperLeft
            | ChartLegendLoc::UpperRight
            | ChartLegendLoc::LowerLeft
            | ChartLegendLoc::LowerRight),
        ) => {
            preset_entries.extend(mark_entries);
            (preset_entries, Some(loc))
        }
        None => match default_policy {
            PresetLegendDefault::ShowWhenNonEmpty => {
                preset_entries.extend(mark_entries);
                (preset_entries, None)
            }
            PresetLegendDefault::SuppressByDefault => {
                if mark_entries.is_empty() {
                    (preset_entries, Some(ChartLegendLoc::None))
                } else {
                    (mark_entries, Some(ChartLegendLoc::Top))
                }
            }
        },
    }
}

/// Resolves combined `(legend_entries, legend_loc)` for `CartesianFrameSpec` across all presets.
pub(crate) fn resolve_chart_legend(
    preset_entries: Vec<LegendEntry>,
    marks: &[ChartMark],
    requested_loc: Option<ChartLegendLoc>,
    default_policy: PresetLegendDefault,
    theme: &ChartTheme,
) -> (Vec<LegendEntry>, Option<ChartLegendLoc>) {
    let mark_entries = collect_mark_legend_entries(marks, theme);
    resolve_legend_with_entries(preset_entries, mark_entries, requested_loc, default_policy)
}

/// Collects normalized finite value-axis domain values from all overlay marks.
pub fn collect_mark_domain_values(marks: &[ChartMark]) -> Result<Vec<f64>, ChartError> {
    let mut out = Vec::with_capacity(marks.len());
    for (idx, mark) in marks.iter().enumerate() {
        match mark {
            ChartMark::ReferenceLine(rl) => {
                out.push(validate_mark_finite_f64(idx, "value", rl.value)?);
            }
            ChartMark::CategoryLine(_) => {}
            ChartMark::Band(band) => match band.span {
                BandSpan::Value { start, end } => {
                    out.push(validate_mark_finite_f64(idx, "span.start", start)?);
                    out.push(validate_mark_finite_f64(idx, "span.end", end)?);
                }
                BandSpan::Category { .. } => {}
            },
            ChartMark::PointMarker(pm) => {
                out.push(validate_mark_finite_f64(idx, "value", pm.value)?);
            }
            ChartMark::Callout(co) => {
                out.push(validate_mark_finite_f64(idx, "value", co.value)?);
            }
            ChartMark::GrowthArrow(ga) => {
                out.push(validate_mark_finite_f64(
                    idx,
                    "start_value",
                    ga.start_value,
                )?);
                out.push(validate_mark_finite_f64(idx, "end_value", ga.end_value)?);
            }
            ChartMark::LineOverlay(lo) => match lo.axis {
                LineOverlayAxis::Primary => {
                    for (v_idx, opt_val) in lo.values.iter().enumerate() {
                        if let Some(raw) = opt_val {
                            out.push(validate_mark_finite_f64(
                                idx,
                                &format!("values[{v_idx}]"),
                                *raw,
                            )?);
                        }
                    }
                }
                LineOverlayAxis::Secondary { .. } => {}
            },
        }
    }
    Ok(out)
}

pub(super) fn validate_mark_finite_f64(
    idx: usize,
    field: &str,
    val: f64,
) -> Result<f64, ChartError> {
    if !val.is_finite() {
        return Err(ChartError::InvalidInput {
            field: "marks",
            message: format!("marks[{idx}].{field} must be finite (got {val})"),
        });
    }
    Ok(normalize_f64_zero(val))
}

fn validate_mark_slot(
    idx: usize,
    field: &str,
    slot_idx: usize,
    category_count: usize,
) -> Result<(), ChartError> {
    if slot_idx >= category_count {
        return Err(ChartError::InvalidInput {
            field: "marks",
            message: format!(
                "marks[{idx}].{field} ({slot_idx}) out of range for {category_count} categories"
            ),
        });
    }
    Ok(())
}

pub(super) fn validate_mark_label_and_placement(
    idx: usize,
    label: Option<&str>,
    label_placement: Option<MarkLabelPlacement>,
) -> Result<(), ChartError> {
    if let Some(text) = label {
        validate_chart_text("marks", &format!("marks[{idx}].label"), text)?;
    }
    if label_placement.is_some() && label.is_none() {
        return Err(ChartError::InvalidInput {
            field: "marks",
            message: format!("marks[{idx}].label_placement requires label to be set"),
        });
    }
    Ok(())
}

pub(super) fn validate_numeric_band_span(
    idx: usize,
    start: f64,
    end: f64,
) -> Result<(), ChartError> {
    let start = validate_mark_finite_f64(idx, "span.start", start)?;
    let end = validate_mark_finite_f64(idx, "span.end", end)?;
    if start >= end {
        return Err(ChartError::InvalidInput {
            field: "marks",
            message: format!(
                "marks[{idx}].span.start ({start}) must be strictly less than span.end ({end})"
            ),
        });
    }
    Ok(())
}

pub(super) fn validate_band_opacity(idx: usize, opacity: Option<f32>) -> Result<(), ChartError> {
    if let Some(opacity) = opacity {
        if !opacity.is_finite() {
            return Err(ChartError::InvalidInput {
                field: "marks",
                message: format!("marks[{idx}].opacity must be finite (got {opacity})"),
            });
        }
        if !(0.0..=1.0).contains(&opacity) {
            return Err(ChartError::InvalidInput {
                field: "marks",
                message: format!("marks[{idx}].opacity ({opacity}) must be within 0.0..=1.0"),
            });
        }
    }
    Ok(())
}

fn validate_mark_series_index(
    idx: usize,
    field: &str,
    series_idx: Option<usize>,
    clustered_series_count: Option<usize>,
) -> Result<(), ChartError> {
    let Some(s_idx) = series_idx else {
        return Ok(());
    };
    let Some(series_count) = clustered_series_count else {
        return Err(ChartError::InvalidInput {
            field: "marks",
            message: format!(
                "marks[{idx}].{field} is only supported on groupedBars and groupedHorizontalBars"
            ),
        });
    };
    if s_idx >= series_count {
        return Err(ChartError::InvalidInput {
            field: "marks",
            message: format!(
                "marks[{idx}].{field} ({s_idx}) out of range for {series_count} series"
            ),
        });
    }
    Ok(())
}

/// Validates programmatic `ChartMark` entries against `category_count`, `orientation`,
/// optional `clustered_series_count`, and text hygiene rules.
pub(crate) fn validate_marks(
    marks: &[ChartMark],
    category_count: usize,
    orientation: ChartOrientation,
    clustered_series_count: Option<usize>,
) -> Result<(), ChartError> {
    let mut has_secondary_line_overlay = false;
    for (idx, mark) in marks.iter().enumerate() {
        match mark {
            ChartMark::ReferenceLine(rl) => {
                validate_mark_finite_f64(idx, "value", rl.value)?;
                validate_mark_label_and_placement(idx, rl.label.as_deref(), rl.label_placement)?;
            }
            ChartMark::CategoryLine(cl) => {
                validate_mark_slot(idx, "category_index", cl.category_index, category_count)?;
                validate_mark_label_and_placement(idx, cl.label.as_deref(), cl.label_placement)?;
            }
            ChartMark::Band(band) => {
                match band.span {
                    BandSpan::Value { start, end } => {
                        validate_numeric_band_span(idx, start, end)?;
                    }
                    BandSpan::Category {
                        start_index,
                        end_index,
                    } => {
                        validate_mark_slot(idx, "span.start_index", start_index, category_count)?;
                        validate_mark_slot(idx, "span.end_index", end_index, category_count)?;
                        if start_index > end_index {
                            return Err(ChartError::InvalidInput {
                                field: "marks",
                                message: format!(
                                    "marks[{idx}].span.start_index ({start_index}) must be <= span.end_index ({end_index})"
                                ),
                            });
                        }
                    }
                }
                validate_mark_label_and_placement(
                    idx,
                    band.label.as_deref(),
                    band.label_placement,
                )?;
                validate_band_opacity(idx, band.opacity)?;
            }
            ChartMark::PointMarker(pm) => {
                validate_mark_slot(idx, "category_index", pm.category_index, category_count)?;
                validate_mark_finite_f64(idx, "value", pm.value)?;
                validate_mark_label_and_placement(idx, pm.label.as_deref(), pm.label_placement)?;
            }
            ChartMark::Callout(co) => {
                validate_mark_slot(idx, "category_index", co.category_index, category_count)?;
                validate_mark_finite_f64(idx, "value", co.value)?;
                validate_multiline_chart_text("marks", &format!("marks[{idx}].text"), &co.text)?;
            }
            ChartMark::GrowthArrow(ga) => {
                validate_mark_slot(idx, "start_index", ga.start_index, category_count)?;
                validate_mark_slot(idx, "end_index", ga.end_index, category_count)?;
                validate_mark_series_index(
                    idx,
                    "start_series_index",
                    ga.start_series_index,
                    clustered_series_count,
                )?;
                validate_mark_series_index(
                    idx,
                    "end_series_index",
                    ga.end_series_index,
                    clustered_series_count,
                )?;
                if ga.start_index == ga.end_index {
                    match (ga.start_series_index, ga.end_series_index) {
                        (Some(a), Some(b)) if a != b => {}
                        (None, None) => {
                            return Err(ChartError::InvalidInput {
                                field: "marks",
                                message: format!(
                                    "marks[{idx}].start_index ({}) must differ from end_index ({})",
                                    ga.start_index, ga.end_index
                                ),
                            });
                        }
                        (Some(a), Some(b)) => {
                            return Err(ChartError::InvalidInput {
                                field: "marks",
                                message: format!(
                                    "marks[{idx}].start_series_index ({a}) must differ from end_series_index ({b}) when start_index equals end_index ({})",
                                    ga.start_index
                                ),
                            });
                        }
                        (Some(_), None) | (None, Some(_)) => {
                            return Err(ChartError::InvalidInput {
                                field: "marks",
                                message: format!(
                                    "marks[{idx}] with equal start_index and end_index ({}) requires both start_series_index and end_series_index with distinct values",
                                    ga.start_index
                                ),
                            });
                        }
                    }
                }
                validate_mark_finite_f64(idx, "start_value", ga.start_value)?;
                validate_mark_finite_f64(idx, "end_value", ga.end_value)?;
                validate_chart_text("marks", &format!("marks[{idx}].label"), &ga.label)?;
            }
            ChartMark::LineOverlay(lo) => {
                match orientation {
                    ChartOrientation::Vertical => {}
                    ChartOrientation::Horizontal => {
                        return Err(ChartError::InvalidInput {
                            field: "marks",
                            message: format!(
                                "marks[{idx}] lineOverlay is only supported on vertical charts"
                            ),
                        });
                    }
                }
                if lo.values.len() != category_count {
                    return Err(ChartError::InvalidInput {
                        field: "marks",
                        message: format!(
                            "marks[{idx}].values length ({}) must match categories length ({category_count})",
                            lo.values.len()
                        ),
                    });
                }
                let mut non_null_values = Vec::new();
                for (v_idx, opt_val) in lo.values.iter().enumerate() {
                    if let Some(raw) = opt_val {
                        non_null_values.push(validate_mark_finite_f64(
                            idx,
                            &format!("values[{v_idx}]"),
                            *raw,
                        )?);
                    }
                }
                if non_null_values.is_empty() {
                    return Err(ChartError::InvalidInput {
                        field: "marks",
                        message: format!(
                            "marks[{idx}].values must contain at least one non-null value"
                        ),
                    });
                }
                match &lo.axis {
                    LineOverlayAxis::Primary => {}
                    LineOverlayAxis::Secondary {
                        axis_label,
                        value_fmt,
                        y_lim,
                        domain_mode: _,
                    } => {
                        if has_secondary_line_overlay {
                            return Err(ChartError::InvalidInput {
                                field: "marks",
                                message: format!(
                                    "marks[{idx}].axis at most one secondary lineOverlay is allowed per chart"
                                ),
                            });
                        }
                        has_secondary_line_overlay = true;
                        if let Some(text) = axis_label.as_deref() {
                            validate_chart_text(
                                "marks",
                                &format!("marks[{idx}].axis.axis_label"),
                                text,
                            )?;
                        }
                        if let Some(fmt) = value_fmt.as_ref() {
                            for &val in &non_null_values {
                                format_number(val, Some(fmt))?;
                            }
                        }
                        if let Some((raw_min, raw_max)) = *y_lim {
                            let min = validate_mark_finite_f64(idx, "axis.y_lim.min", raw_min)?;
                            let max = validate_mark_finite_f64(idx, "axis.y_lim.max", raw_max)?;
                            if min >= max {
                                return Err(ChartError::InvalidInput {
                                    field: "marks",
                                    message: format!(
                                        "marks[{idx}].axis.y_lim.min ({min}) must be strictly less than max ({max})"
                                    ),
                                });
                            }
                            if !(max - min).is_finite() {
                                return Err(ChartError::InvalidInput {
                                    field: "marks",
                                    message: format!(
                                        "marks[{idx}].axis.y_lim span overflows finite f64 range"
                                    ),
                                });
                            }
                        }
                    }
                }
                if let Some(text) = lo.label.as_deref() {
                    validate_chart_text("marks", &format!("marks[{idx}].label"), text)?;
                }
                validate_series_marker_placement(
                    "marks",
                    &format!("marks[{idx}]"),
                    lo.marker,
                    lo.marker_placement,
                )?;
            }
        }
    }
    Ok(())
}

/// Whether the active value axis uses auto-solved or explicit caller bounds (`yLim` / `xLim`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum AxisLimitKind {
    Auto,
    Explicit,
}

impl AxisLimitKind {
    pub(crate) const fn from_explicit(explicit_lim: Option<(f64, f64)>) -> Self {
        match explicit_lim {
            Some(_) => Self::Explicit,
            None => Self::Auto,
        }
    }
}

/// Scale-parameterized inputs for `collect_fixed_mark_marker_obstacles_from_scales`.
#[derive(Clone, Copy)]
pub(super) struct FixedMarkObstacleScales<'a> {
    pub(super) orientation: ChartOrientation,
    pub(super) is_compact: bool,
    pub(super) theme: &'a ChartTheme,
    pub(super) plot_aabb: Aabb,
    pub(super) category_scale: &'a crate::charts::scales::BandScale,
    pub(super) primary_scale: &'a crate::charts::scales::LinearScale,
    pub(super) secondary_scale: Option<&'a crate::charts::scales::LinearScale>,
}

/// Shared scale-parameterized fixed mark marker obstacle collector (in-domain `pointMarker`
/// clamped AABBs, `lineOverlay` clamped optical marker AABBs, and in-domain `callout` anchor-dot
/// bounds strictly when `callout_has_anchor_visual(co.style, co.pointer)`), without mutating
/// clip state.
pub(super) fn collect_fixed_mark_marker_obstacles_from_scales(
    scales: FixedMarkObstacleScales<'_>,
    marks: &[ChartMark],
) -> Result<Vec<Aabb>, ChartError> {
    let mut obstacles = Vec::new();
    let pm_radius = point_marker::point_marker_radius_f64(scales.is_compact);
    let callout_dot_r = callout_dot_outer_radius_pt(scales.is_compact);
    let mut line_overlay_idx = 0_usize;

    for mark in marks {
        match mark {
            ChartMark::PointMarker(pm) => {
                if let Some((ax_pt, ay_pt)) = common::resolve_in_domain_mark_anchor_from_scales(
                    scales.orientation,
                    scales.category_scale,
                    scales.primary_scale,
                    "pointMarker",
                    pm.category_index,
                    pm.value,
                )? {
                    let shape = pm.shape.unwrap_or(DEFAULT_POINT_MARKER_SHAPE);
                    if let Some(aabb) = point_marker::point_marker_obstacle_aabb(
                        shape,
                        ax_pt,
                        ay_pt,
                        pm_radius,
                        scales.plot_aabb,
                    ) {
                        obstacles.push(aabb);
                    }
                }
            }
            ChartMark::LineOverlay(lo) => {
                let overlay_idx = line_overlay_idx;
                line_overlay_idx += 1;
                line_overlay::collect_line_overlay_fixed_marker_obstacles_from_scales(
                    scales,
                    lo,
                    overlay_idx,
                    &mut obstacles,
                )?;
            }
            ChartMark::Callout(co) => {
                if !callout_has_anchor_visual(co.style, co.pointer) {
                    continue;
                }
                if let Some((ax_pt, ay_pt)) = common::resolve_in_domain_mark_anchor_from_scales(
                    scales.orientation,
                    scales.category_scale,
                    scales.primary_scale,
                    "callout",
                    co.category_index,
                    co.value,
                )? {
                    let ax = f64::from(ax_pt.get());
                    let ay = f64::from(ay_pt.get());
                    obstacles.push(Aabb::from_ltrb(
                        ax - callout_dot_r,
                        ay - callout_dot_r,
                        ax + callout_dot_r,
                        ay + callout_dot_r,
                    ));
                }
            }
            ChartMark::ReferenceLine(_)
            | ChartMark::CategoryLine(_)
            | ChartMark::Band(_)
            | ChartMark::GrowthArrow(_) => {}
        }
    }

    if line_overlay_idx > 0 {
        let pad_y = label_backdrop_pad_y_pt(scales.is_compact);
        for obs in &mut obstacles {
            *obs = obs.expand(0.0, pad_y);
        }
    }

    Ok(obstacles)
}

/// Collects fixed overlay marker obstacles (clamped in-domain `pointMarker` optical AABBs,
/// `lineOverlay` clamped optical marker AABBs, and unclamped in-domain `callout` anchor-dot bounds
/// `[ax ± dot_r, ay ± dot_r]` when `callout_has_anchor_visual(co.style, co.pointer)`) used to
/// pre-filter inside-bar and inside-segment labels without mutating `ctx.clip_state`.
///
/// Whenever `marks` contains at least one `lineOverlay`, every collected obstacle is expanded
/// vertically by `label_backdrop_pad_y_pt(is_compact)` so polyline-crossed `FixedInside`
/// `calloutFill` backdrop pills neither paint over nearby markers nor expand `hard_obstacles` into
/// adjacent `callout` anchor dots.
///
/// Allocates zero heap memory when `marks` contains no in-domain `pointMarker`, `lineOverlay`
/// marker, or anchored `callout`.
pub(crate) fn collect_fixed_mark_marker_obstacles(
    ctx: &CartesianPlotContext<'_>,
    marks: &[ChartMark],
) -> Result<Vec<Aabb>, ChartError> {
    collect_fixed_mark_marker_obstacles_from_scales(
        FixedMarkObstacleScales {
            orientation: ctx.orientation,
            is_compact: ctx.resolved_viewport.is_compact,
            theme: ctx.theme,
            plot_aabb: Aabb::from_rect(ctx.plot_box),
            category_scale: ctx.category_scale,
            primary_scale: ctx.value_scale,
            secondary_scale: ctx.secondary_value_scale,
        },
        marks,
    )
}

/// Renders overlay marks, propagates explicit-limit `ChartClipState::Clipped`, and appends any
/// resulting `CHART_LABEL_COLLISION` diagnostic onto `ctx`.
pub(crate) fn finalize_overlay_marks_and_collisions(
    ctx: &mut CartesianPlotContext<'_>,
    marks: &[ChartMark],
    limit_kind: AxisLimitKind,
    collision_prefix: &str,
    primary_labels: &mut [PrimaryLabelEntry],
    series_obstacles: &SeriesObstacles,
    overlay_ctx: PrimaryOverlayContext<'_>,
) -> Result<(), ChartError> {
    let marks_outcome = render_overlay_marks(
        ctx,
        marks,
        limit_kind,
        primary_labels,
        series_obstacles,
        overlay_ctx,
    )?;
    match limit_kind {
        AxisLimitKind::Explicit => match marks_outcome.clip_state {
            ChartClipState::Clipped => ctx.clip_state = ChartClipState::Clipped,
            ChartClipState::Unclipped => {}
        },
        AxisLimitKind::Auto => {}
    }
    match marks_outcome.secondary_clip_state {
        ChartClipState::Clipped => ctx.clip_state = ChartClipState::Clipped,
        ChartClipState::Unclipped => {}
    }
    ctx.corner_legend_overlaps_series = ctx.legend_card_box.is_some_and(|card| {
        compute_series_overlap_score(Aabb::from_rect(card), series_obstacles) > 0.0
    });
    let canvas = PlotCanvas::from_cartesian(ctx);
    let bar_collision_ctx = overlay_ctx
        .bar_label_hosts
        .map(|hosts| BarLabelCollisionContext {
            hosts,
            bar_rects: &series_obstacles.rects,
        });
    if let Some(collision_diag) = detect_chart_label_collisions(
        &canvas,
        collision_prefix,
        primary_labels
            .iter()
            .map(|entry| (entry.rect, entry.text.as_str())),
        bar_collision_ctx,
        &marks_outcome,
    ) {
        canvas.diagnostics.push(collision_diag);
    }
    Ok(())
}

#[cfg(test)]
mod fixed_obstacle_and_pill_tests {
    use super::*;
    use crate::charts::cartesian::{
        CartesianFrameSpec, SecondaryValueAxisSpec, render_cartesian_frame_with,
    };
    use crate::charts::multi_scenario_lines::series::{
        line_marker_radius_pt, marker_obstacle_extent,
    };
    use crate::charts::scene::{
        ChartPrimitive, ChartText, ChartTextAnchor, ChartTextBaseline, ChartViewport,
        TextBoxMetrics, chart_text_aabb, marker_optical_half_extent,
    };
    use crate::charts::tests::{bundled_latin_fonts, pt, rgb, sample_theme};
    use crate::geometry::{Point, Pt};
    use crate::text::TextShaper;

    #[test]
    fn collect_fixed_mark_marker_obstacles_zero_alloc_read_only_and_exact_bounds() {
        let fonts = bundled_latin_fonts();
        let shaper = TextShaper::new(&fonts);
        let theme = sample_theme();
        let vp = ChartViewport::new(pt(420.0), pt(240.0)).unwrap();
        let frame_spec = CartesianFrameSpec {
            orientation: ChartOrientation::Vertical,
            categories: vec!["Q1".to_owned(), "Q2".to_owned(), "Q3".to_owned()],
            domain_values: vec![0.0, 100.0],
            extra_domain_values: Vec::new(),
            domain_mode: ValueDomainMode::ZeroAnchored,
            explicit_lim: Some((0.0, 100.0)),
            band_padding: 0.34,
            axis_label: None,
            value_fmt: None,
            secondary_axis: Some(SecondaryValueAxisSpec {
                domain_values: vec![0.0, 1.0],
                domain_mode: ValueDomainMode::AutoFit,
                explicit_lim: Some((0.0, 1.0)),
                axis_label: None,
                value_fmt: None,
                color: theme.reference_line_color,
            }),
            forecast_start: None,
            forecast_tick_color: None,
            category_tick_step: None,
            legend_entries: Vec::new(),
            legend_loc: None,
            legend_ncol: None,
            chrome: crate::charts::cartesian::CartesianChrome::default(),
            top_pad: Pt::ZERO,
            bottom_pad: Pt::ZERO,
            right_pad: Pt::ZERO,
            left_pad: Pt::ZERO,
        };

        render_cartesian_frame_with(&frame_spec, vp, &theme, &shaper, |ctx| {
            // Zero allocation when only non-marker marks exist.
            let non_marker_marks = vec![
                ChartMark::ReferenceLine(ReferenceLineMark {
                    value: 50.0,
                    label: None,
                    label_placement: None,
                    color: None,
                    line_style: None,
                }),
                ChartMark::Band(BandMark {
                    span: BandSpan::Value {
                        start: 20.0,
                        end: 40.0,
                    },
                    label: None,
                    label_placement: None,
                    color: None,
                    opacity: None,
                    edge_style: None,
                }),
            ];
            let empty = collect_fixed_mark_marker_obstacles(ctx, &non_marker_marks)?;
            assert!(empty.is_empty());
            assert_eq!(empty.capacity(), 0);
            assert_eq!(ctx.clip_state, ChartClipState::Unclipped);

            // Out-of-domain marks do not mutate `ctx.clip_state`, and in-domain pointMarker,
            // primary + secondary lineOverlay (using 0-based lineOverlay index), and unclamped
            // callout anchor dot return exact expected bounds.
            let marks = vec![
                ChartMark::PointMarker(PointMarkerMark {
                    category_index: 0,
                    value: 150.0, // out-of-domain -> skipped without mutating clip_state
                    shape: None,
                    label: None,
                    label_placement: None,
                    color: None,
                }),
                ChartMark::PointMarker(PointMarkerMark {
                    category_index: 0,
                    value: 100.0, // clamped to plot_box top edge
                    shape: Some(ChartMarkerShape::Diamond),
                    label: None,
                    label_placement: None,
                    color: None,
                }),
                ChartMark::LineOverlay(LineOverlayMark {
                    values: vec![Some(50.0), None, Some(200.0)], // index 0 -> Circle
                    axis: LineOverlayAxis::Primary,
                    label: None,
                    color: None,
                    line_style: None,
                    interpolation: LineInterpolation::Linear,
                    marker: SeriesMarker::Auto,
                    emphasis: SeriesEmphasis::Secondary,
                    marker_placement: None,
                    show_values: false,
                }),
                ChartMark::LineOverlay(LineOverlayMark {
                    values: vec![None, Some(0.5), None], // index 1 -> TriangleUp on secondary scale
                    axis: LineOverlayAxis::Secondary {
                        axis_label: None,
                        value_fmt: None,
                        y_lim: Some((0.0, 1.0)),
                        domain_mode: None,
                    },
                    label: None,
                    color: None,
                    line_style: None,
                    interpolation: LineInterpolation::Linear,
                    marker: SeriesMarker::Auto,
                    emphasis: SeriesEmphasis::Secondary,
                    marker_placement: None,
                    show_values: false,
                }),
                ChartMark::Callout(CalloutMark {
                    category_index: 2,
                    value: 100.0, // unclamped dot extending above plot_box top
                    text: "Peak".to_owned(),
                    color: None,
                    style: CalloutStyle::Card,
                    leader_style: CalloutLeaderStyle::Straight,
                    pointer: CalloutPointer::None,
                }),
            ];
            let obs = collect_fixed_mark_marker_obstacles(ctx, &marks)?;
            assert_eq!(
                ctx.clip_state,
                ChartClipState::Unclipped,
                "read-only obstacle collector must never mutate ctx.clip_state"
            );
            assert_eq!(obs.len(), 4);

            let plot_aabb = Aabb::from_rect(ctx.plot_box);
            let pm_r = marker_optical_half_extent(
                ChartMarkerShape::Diamond,
                POINT_MARKER_RADIUS_REGULAR_PT,
            ) + 0.5 * POINT_MARKER_HALO_STROKE_PT;
            let dot_r = callout_dot_outer_radius_pt(false);
            let co_x = f64::from(ctx.category_scale.center(2).unwrap().get());
            let co_y = f64::from(ctx.value_scale.map(100.0)?.get());

            // Without any `lineOverlay`, `pointMarker` and `callout` bounds stay unpadded vertically.
            let no_overlay_marks = vec![marks[1].clone(), marks[4].clone()];
            let no_overlay_obs = collect_fixed_mark_marker_obstacles(ctx, &no_overlay_marks)?;
            assert_eq!(no_overlay_obs.len(), 2);
            assert!((no_overlay_obs[0].top - plot_aabb.top).abs() < 1e-4);
            assert!((no_overlay_obs[0].bottom - (plot_aabb.top + pm_r)).abs() < 1e-4);
            assert!((no_overlay_obs[1].left - (co_x - dot_r)).abs() < 1e-4);
            assert!((no_overlay_obs[1].right - (co_x + dot_r)).abs() < 1e-4);
            assert!((no_overlay_obs[1].top - (co_y - dot_r)).abs() < 1e-4);
            assert!((no_overlay_obs[1].bottom - (co_y + dot_r)).abs() < 1e-4);
            assert!(no_overlay_obs[1].top < plot_aabb.top);

            // With `lineOverlay` present, ALL collected obstacles (`pointMarker`, `lineOverlay` 0/1,
            // and `callout` anchor dot) expand vertically by `label_backdrop_pad_y_pt` (`0.75pt`).
            let pad_y = label_backdrop_pad_y_pt(false);
            assert!((obs[0].top - (plot_aabb.top - pad_y)).abs() < 1e-4);
            assert!((obs[0].bottom - (plot_aabb.top + pm_r + pad_y)).abs() < 1e-4);

            let lo0_r =
                marker_obstacle_extent(ChartMarkerShape::Circle, line_marker_radius_pt(false));
            let lo0_y = f64::from(ctx.value_scale.map(50.0)?.get());
            assert!((obs[1].top - (lo0_y - lo0_r - pad_y)).abs() < 1e-4);
            assert!((obs[1].bottom - (lo0_y + lo0_r + pad_y)).abs() < 1e-4);

            let lo1_r =
                marker_obstacle_extent(ChartMarkerShape::TriangleUp, line_marker_radius_pt(false));
            let sec_scale = ctx.secondary_value_scale.expect("secondary scale");
            let lo1_y = f64::from(sec_scale.map(0.5)?.get());
            assert!((obs[2].top - (lo1_y - lo1_r - pad_y)).abs() < 1e-4);
            assert!((obs[2].bottom - (lo1_y + lo1_r + pad_y)).abs() < 1e-4);

            assert!((obs[3].left - (co_x - dot_r)).abs() < 1e-4);
            assert!((obs[3].right - (co_x + dot_r)).abs() < 1e-4);
            assert!((obs[3].top - (co_y - dot_r - pad_y)).abs() < 1e-4);
            assert!((obs[3].bottom - (co_y + dot_r + pad_y)).abs() < 1e-4);
            assert!(obs[3].top < plot_aabb.top);
            Ok(())
        })
        .unwrap();
    }

    #[test]
    fn fixed_inside_backdrop_clamps_horizontally_to_host_segment_without_edge_overhang() {
        let fonts = bundled_latin_fonts();
        let shaper = TextShaper::new(&fonts);
        let theme = sample_theme();
        let vp = ChartViewport::new(pt(420.0), pt(240.0)).unwrap();
        let frame_spec = CartesianFrameSpec {
            orientation: ChartOrientation::Vertical,
            categories: vec!["Q1".to_owned(), "Q2".to_owned(), "Q3".to_owned()],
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
            chrome: crate::charts::cartesian::CartesianChrome::default(),
            top_pad: Pt::ZERO,
            bottom_pad: Pt::ZERO,
            right_pad: Pt::ZERO,
            left_pad: Pt::ZERO,
        };

        render_cartesian_frame_with(&frame_spec, vp, &theme, &shaper, |ctx| {
            let cx = f64::from(ctx.category_scale.center(1).unwrap().get());
            let cy = f64::from(ctx.value_scale.map(50.0)?.get());
            // Narrow segment (`width = 27pt`), text width `24pt` -> `1.5pt` horizontal margin
            // (`< 2.5pt` default backdrop pad_x), so unclamped backdrop would overhang by `1.0pt`.
            let seg = Aabb::from_ltrb(cx - 13.5, cy - 12.0, cx + 13.5, cy + 12.0);
            let metrics = TextBoxMetrics {
                width: pt(24.0),
                ascent: pt(7.0),
                descent: pt(2.0),
                cap_height: pt(6.0),
            };
            let pos = Point {
                x: pt(cx as f32),
                y: pt(cy as f32),
            };
            let label_rect = chart_text_aabb(
                pos,
                ChartTextAnchor::Middle,
                ChartTextBaseline::CapCenter,
                metrics,
            )?;
            let text_idx = ctx.unclipped_primitives.len();
            let seg_target = crate::charts::tag::ChartTarget::StackedSegment {
                category_index: 1,
                series_index: 0,
            };
            ctx.unclipped_primitives.push(ChartPrimitive::tagged_one(
                crate::charts::tag::ChartTag::target(
                    seg_target.clone(),
                    crate::charts::tag::ChartPart::Label,
                    None,
                ),
                ChartPrimitive::Text(ChartText {
                    content: "50%".to_owned(),
                    position: pos,
                    anchor: ChartTextAnchor::Middle,
                    baseline: ChartTextBaseline::CapCenter,
                    size: ctx.resolved_viewport.typography.value_size,
                    weight: 500,
                    italic: false,
                    tnum: true,
                    color: theme.marker_halo_color,
                    numeric: None,
                }),
            ));

            let marks = vec![ChartMark::LineOverlay(LineOverlayMark {
                values: vec![Some(50.0), Some(50.0), Some(50.0)], // horizontal polyline crossing Q2 at y=50
                axis: LineOverlayAxis::Primary,
                label: None,
                color: Some(rgb(220, 38, 38)),
                line_style: None,
                interpolation: LineInterpolation::Linear,
                marker: SeriesMarker::None,
                emphasis: SeriesEmphasis::Secondary,
                marker_placement: None,
                show_values: false,
            })];
            let mut label_boxes = vec![PrimaryLabelEntry::new(
                label_rect,
                text_idx,
                "50%".to_owned(),
                seg_target,
            )];
            let label_hosts = vec![PrimaryBarLabelHost::FixedInside {
                own_rects: BarObstacleSpan::new(0, 1),
            }];
            let series_obstacles = SeriesObstacles {
                rects: vec![seg],
                segments: Vec::new(),
                areas: Vec::new(),
            };
            finalize_overlay_marks_and_collisions(
                ctx,
                &marks,
                AxisLimitKind::Explicit,
                "chart labels overlap",
                &mut label_boxes,
                &series_obstacles,
                PrimaryOverlayContext {
                    bar_label_hosts: Some(&label_hosts),
                    ..PrimaryOverlayContext::default()
                },
            )?;
            assert!(ctx.diagnostics.is_empty());

            // Prepend backdrop rect must sit strictly inside `[seg.left, seg.right]`, and white
            // text over white `callout_fill` must contrast re-gate to `theme.label_color`.
            let backdrop = ChartPrimitive::iter_leaves(&ctx.unclipped_primitives)
                .find_map(|p| match p {
                    ChartPrimitive::Rect {
                        rect,
                        fill: Some(fill),
                        stroke: None,
                        ..
                    } if *fill == theme.callout_fill => Some(*rect),
                    _ => None,
                })
                .expect("expected calloutFill backdrop pill for crossed FixedInside label");
            let b_left = f64::from(backdrop.x().get());
            let b_right = b_left + f64::from(backdrop.width().get());
            assert!(
                b_left >= seg.left - 1e-4 && b_right <= seg.right + 1e-4,
                "FixedInside backdrop [{b_left}, {b_right}] overhung host segment [{}, {}]",
                seg.left,
                seg.right
            );
            let txt = ChartPrimitive::iter_leaves(&ctx.unclipped_primitives)
                .find_map(|p| match p {
                    ChartPrimitive::Text(t) if t.content == "50%" => Some(t),
                    _ => None,
                })
                .expect("expected 50% label");
            assert_eq!(txt.color, theme.label_color);
            Ok(())
        })
        .unwrap();
    }
}
