//! Shared internal helpers for bar-family chart presets (`timelineBars`, `stackedTimelineBars`,
//! `groupedBars`, `varianceBridge`, `horizontalBars`, `groupedHorizontalBars`,
//! `stackedHorizontalBars`, and `footballField`).

use crate::charts::cartesian::{
    CartesianFrameSpec, CartesianPlotContext, ChartOrientation, LegendEntry, LegendSwatch,
};
use crate::charts::legend::{FrameSpacing, ViewportDensity};
use crate::charts::marks::{
    Aabb, BarObstacleSpan, ChartMark, GrowthArrowPadOptions, GrowthArrowPrimaryLabels,
    PrimaryBarLabelHost, PrimaryLabelEntry, SeriesObstacles, apply_growth_arrow_frame_pads,
};
use crate::charts::scales::{
    CompensatedSum, LinearScale, normalize_f64_zero, validate_multiline_chart_text,
    validate_series_name,
};
use crate::charts::scene::{
    ChartAxisBounds, ChartError, ChartNumericText, ChartPrimitive, ChartTextAnchor,
    ChartTextBaseline, ChartTextRenderStyle, MeasuredMultilineText, ResolvedChartLabelText,
    TextBlockMetrics, chart_text_block_aabb, layout_multiline_text, measure_resolved_label,
    pt_from_f64, pt_non_neg_from_f64, rect_center,
};
use crate::charts::tag::{ChartGeometryAnchor, ChartPart, ChartTag, ChartTarget};
use crate::charts::theme::{ChartTheme, ResolvedChartViewport, choose_contrasting_color};
use crate::format::{NumericSignMode, ValueFormatSpec};
use crate::geometry::{GeometryError, GeometryErrorKind, Point, Pt, Rect};
use crate::spec::{BarStyle, Rgba, SegmentLabelMode};
use crate::text::{FontMeasurer, MissingGlyph, TextMeasureStyle};

/// Fractional auto-domain headroom added above/below bars when labels are enabled and `y_lim == None`.
pub const VALUE_LABEL_HEADROOM_FRACTION: f64 = 0.12;

pub(crate) const VALUE_LABEL_WEIGHT: u16 = 500;
pub(crate) const TOTAL_LABEL_WEIGHT: u16 = 600;
pub(crate) const STACKED_SEPARATOR_WIDTH_PT: f64 = 0.5;
pub(crate) const INSIDE_BAR_INSET_REGULAR_PT: f64 = 1.5;
pub(crate) const INSIDE_BAR_INSET_COMPACT_PT: f64 = 1.0;
const BAR_LABEL_GAP_REGULAR_PT: f64 = 3.5;
const BAR_LABEL_GAP_COMPACT_PT: f64 = 2.5;

/// Shared stem and haloed endpoint dot geometry across `footballField` (`dumbbell`),
/// `timelineBars` (`lollipop`), and `horizontalBars` (`lollipop`).
pub(crate) const STEM_WIDTH_REGULAR: Pt = Pt::from_positive_const(1.5);
pub(crate) const STEM_WIDTH_COMPACT: Pt = Pt::from_positive_const(1.25);
pub(crate) const DOT_RADIUS_REGULAR_PT: f64 = 4.0;
pub(crate) const DOT_RADIUS_COMPACT_PT: f64 = 3.25;
pub(crate) const DOT_STROKE_WIDTH_PT: f64 = 0.75;
pub(crate) const DOT_MAX_BAND_RATIO: f64 = 0.45;

pub(crate) const fn stem_width_pt(resolved_vp: ResolvedChartViewport) -> Pt {
    if resolved_vp.is_compact {
        STEM_WIDTH_COMPACT
    } else {
        STEM_WIDTH_REGULAR
    }
}

/// Outer radius (`base_radius + 0.5 * stroke_width`: `4.375pt` regular / `3.625pt` compact)
/// of an uncapped stem-and-dot marker.
pub(crate) const fn max_stem_dot_outer_radius_pt(is_compact: bool) -> f64 {
    let base_r = if is_compact {
        DOT_RADIUS_COMPACT_PT
    } else {
        DOT_RADIUS_REGULAR_PT
    };
    base_r + 0.5 * DOT_STROKE_WIDTH_PT
}

/// Resolves the quantized stem-and-dot circle radius capped at
/// `DOT_MAX_BAND_RATIO * band_extent - 0.5 * DOT_STROKE_WIDTH_PT` so adjacent dots never touch.
pub(crate) fn resolve_stem_dot_radius(
    resolved_vp: ResolvedChartViewport,
    band_extent: Pt,
    field: &'static str,
) -> Result<Pt, ChartError> {
    let base_r = if resolved_vp.is_compact {
        DOT_RADIUS_COMPACT_PT
    } else {
        DOT_RADIUS_REGULAR_PT
    };
    let cap_extent = DOT_MAX_BAND_RATIO * f64::from(band_extent.get());
    let max_r = (cap_extent - 0.5 * DOT_STROKE_WIDTH_PT).max(0.0);
    let mut r_f32 = base_r.min(max_r) as f32;
    if r_f32 > 0.0 && f64::from(r_f32) + 0.5 * DOT_STROKE_WIDTH_PT > cap_extent {
        r_f32 = r_f32.next_down().max(0.0);
    }
    pt_non_neg_from_f64(field, f64::from(r_f32))
}

const _: () = {
    let reg_spacing = FrameSpacing::for_density(ViewportDensity::Regular);
    let cmp_spacing = FrameSpacing::for_density(ViewportDensity::Compact);
    let reg_outer = max_stem_dot_outer_radius_pt(false);
    let cmp_outer = max_stem_dot_outer_radius_pt(true);
    assert!(reg_outer <= reg_spacing.pad_outer);
    assert!(reg_outer <= reg_spacing.tick_gap);
    assert!(cmp_outer <= cmp_spacing.pad_outer);
    assert!(cmp_outer <= cmp_spacing.tick_gap);
};

/// Pass 3 defensive validation rejecting `BarStyle::Lollipop` paired with inside-bar value labels.
pub(crate) fn validate_bar_style_value_label_mode(
    style: BarStyle,
    mode: ValueLabelMode,
) -> Result<(), ChartError> {
    match (style, mode) {
        (BarStyle::Lollipop, ValueLabelMode::InsideCenter | ValueLabelMode::InsideEnd) => {
            Err(ChartError::InvalidInput {
                field: "value_label_mode",
                message: "style = Lollipop cannot be combined with InsideCenter or InsideEnd value labels"
                    .to_owned(),
            })
        }
        (
            BarStyle::Bar,
            ValueLabelMode::None
            | ValueLabelMode::Outside
            | ValueLabelMode::InsideCenter
            | ValueLabelMode::InsideEnd,
        )
        | (BarStyle::Lollipop, ValueLabelMode::None | ValueLabelMode::Outside) => Ok(()),
    }
}

pub(crate) const fn bar_label_gap_pt(resolved_vp: ResolvedChartViewport) -> f64 {
    if resolved_vp.is_compact {
        BAR_LABEL_GAP_COMPACT_PT
    } else {
        BAR_LABEL_GAP_REGULAR_PT
    }
}

pub(crate) const fn inside_bar_inset_pt(resolved_vp: ResolvedChartViewport) -> f64 {
    if resolved_vp.is_compact {
        INSIDE_BAR_INSET_COMPACT_PT
    } else {
        INSIDE_BAR_INSET_REGULAR_PT
    }
}

/// Returns `true` iff any non-null override label in `labels` contains a line feed `'\n'`.
pub(crate) fn has_multiline_override(labels: Option<&[Option<String>]>) -> bool {
    labels.is_some_and(|entries| {
        entries
            .iter()
            .any(|opt| opt.as_deref().is_some_and(|s| s.contains('\n')))
    })
}

/// Formats a bare numeric chart label directly via `ChartNumericText::format()`.
pub(crate) fn format_bare_numeric_label(
    value: f64,
    value_fmt: Option<&ValueFormatSpec>,
    sign_mode: NumericSignMode,
) -> Result<ResolvedChartLabelText, ChartError> {
    Ok(ResolvedChartLabelText::from_numeric(
        ChartNumericText::bare(value, value_fmt.cloned(), sign_mode)?,
    )?)
}

/// Resolves a per-datum label override when present, falling back to `format_fallback`.
pub(crate) fn resolve_override_or_format(
    overrides: Option<&[Option<String>]>,
    idx: usize,
    format_fallback: impl FnOnce() -> Result<ResolvedChartLabelText, ChartError>,
) -> Result<ResolvedChartLabelText, ChartError> {
    match overrides
        .and_then(|entries| entries.get(idx))
        .and_then(Option::as_deref)
    {
        Some(text) => Ok(ResolvedChartLabelText::plain(text.to_owned())),
        None => format_fallback(),
    }
}

/// Placement mode for `compute_inside_bar_label` shared across inside-bar value labels,
/// inside-segment labels, and inside-bar crown relocation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum InsideBarLabelPlacement {
    Center,
    VerticalEnd(VerticalLabelPlacement),
    HorizontalEnd(HorizontalLabelPlacement),
}

/// Pure inside-bar label geometry and fit test for single- and multi-line `TextBlockMetrics`.
///
/// Returns `Ok(Some((position, anchor, baseline, rect)))` iff the quantized block fits strictly
/// inside `bar` with orientation-specific insets (and clears optional `inner_obstacle_x`), or
/// `Ok(None)` when the bar is too small or obstructed.
pub(crate) fn compute_inside_bar_label(
    bar: Aabb,
    metrics: TextBlockMetrics,
    placement: InsideBarLabelPlacement,
    orientation: ChartOrientation,
    resolved_vp: ResolvedChartViewport,
    inner_obstacle_x: Option<(f64, f64)>,
) -> Result<Option<(Point, ChartTextAnchor, ChartTextBaseline, Rect)>, ChartError> {
    let inset_along = bar_label_gap_pt(resolved_vp);
    let inset_perp = inside_bar_inset_pt(resolved_vp);

    match placement {
        InsideBarLabelPlacement::Center => {
            let cx = 0.5 * (bar.left + bar.right);
            let cy = 0.5 * (bar.top + bar.bottom);
            let pos = Point {
                x: pt_from_f64("inside_label.x", cx)?,
                y: pt_from_f64("inside_label.y", cy)?,
            };
            let rect = chart_text_block_aabb(
                pos,
                ChartTextAnchor::Middle,
                ChartTextBaseline::CapCenter,
                metrics,
            )?;
            let cand = Aabb::from_rect(rect);
            let (inset_x, inset_y) = match orientation {
                ChartOrientation::Horizontal => (inset_along, 0.0),
                ChartOrientation::Vertical => (inset_perp, inset_perp),
            };
            let clears_inner = inner_obstacle_x
                .is_none_or(|(ol, or)| cand.right + inset_x <= ol || cand.left >= or + inset_x);
            let fits = cand.left >= bar.left + inset_x
                && cand.right <= bar.right - inset_x
                && cand.top >= bar.top + inset_y
                && cand.bottom <= bar.bottom - inset_y
                && clears_inner;
            Ok(fits.then_some((
                pos,
                ChartTextAnchor::Middle,
                ChartTextBaseline::CapCenter,
                rect,
            )))
        }
        InsideBarLabelPlacement::VerticalEnd(v_place) => {
            let x = pt_from_f64("value_label.x", 0.5 * (bar.left + bar.right))?;
            let above_cap = metrics.first_above_cap_pt();
            let desc = f64::from(metrics.last_descent.get());
            let inset_x = inset_perp;
            let inset_y = inset_along;
            let (y_f64, baseline) = match v_place {
                VerticalLabelPlacement::Above => {
                    (bar.top + inset_y + above_cap, ChartTextBaseline::Hanging)
                }
                VerticalLabelPlacement::Below => {
                    (bar.bottom - inset_y - desc, ChartTextBaseline::Alphabetic)
                }
            };
            let mut y_pt = pt_from_f64("value_label.y", y_f64)?;
            let mut pos = Point { x, y: y_pt };
            let mut cand_rect =
                chart_text_block_aabb(pos, ChartTextAnchor::Middle, baseline, metrics)?;
            let mut cand = Aabb::from_rect(cand_rect);
            for _ in 0..2 {
                let needs_nudge = match v_place {
                    VerticalLabelPlacement::Above => cand.top < bar.top + inset_y,
                    VerticalLabelPlacement::Below => cand.bottom > bar.bottom - inset_y,
                };
                if !needs_nudge {
                    break;
                }
                let nudged = match v_place {
                    VerticalLabelPlacement::Above => y_pt.get().next_up(),
                    VerticalLabelPlacement::Below => y_pt.get().next_down(),
                };
                if !nudged.is_finite() {
                    break;
                }
                y_pt = Pt::new("value_label.y", nudged)?;
                pos = Point { x, y: y_pt };
                cand_rect = chart_text_block_aabb(pos, ChartTextAnchor::Middle, baseline, metrics)?;
                cand = Aabb::from_rect(cand_rect);
            }
            let fits = cand.left >= bar.left + inset_x
                && cand.right <= bar.right - inset_x
                && cand.top >= bar.top + inset_y
                && cand.bottom <= bar.bottom - inset_y;
            Ok(fits.then_some((pos, ChartTextAnchor::Middle, baseline, cand_rect)))
        }
        InsideBarLabelPlacement::HorizontalEnd(h_place) => {
            let y = pt_from_f64("value_label.y", 0.5 * (bar.top + bar.bottom))?;
            let (x_f64, anchor) = match h_place {
                HorizontalLabelPlacement::Right => (bar.right - inset_along, ChartTextAnchor::End),
                HorizontalLabelPlacement::Left => (bar.left + inset_along, ChartTextAnchor::Start),
            };
            let baseline = ChartTextBaseline::CapCenter;
            let mut x_pt = pt_from_f64("value_label.x", x_f64)?;
            let mut pos = Point { x: x_pt, y };
            let mut cand_rect = chart_text_block_aabb(pos, anchor, baseline, metrics)?;
            let mut cand = Aabb::from_rect(cand_rect);
            for _ in 0..2 {
                let needs_nudge = match h_place {
                    HorizontalLabelPlacement::Right => cand.right > bar.right - inset_along,
                    HorizontalLabelPlacement::Left => cand.left < bar.left + inset_along,
                };
                if !needs_nudge {
                    break;
                }
                let nudged = match h_place {
                    HorizontalLabelPlacement::Right => x_pt.get().next_down(),
                    HorizontalLabelPlacement::Left => x_pt.get().next_up(),
                };
                if !nudged.is_finite() {
                    break;
                }
                x_pt = Pt::new("value_label.x", nudged)?;
                pos = Point { x: x_pt, y };
                cand_rect = chart_text_block_aabb(pos, anchor, baseline, metrics)?;
                cand = Aabb::from_rect(cand_rect);
            }
            let clears_inner = inner_obstacle_x.is_none_or(|(ol, or)| {
                cand.right + inset_along <= ol || cand.left >= or + inset_along
            });
            let fits = cand.left >= bar.left + inset_along
                && cand.right <= bar.right - inset_along
                && cand.top >= bar.top
                && cand.bottom <= bar.bottom
                && clears_inner;
            Ok(fits.then_some((pos, anchor, baseline, cand_rect)))
        }
    }
}

/// Side of a bar used by inside-bar fallback probing and `InsideEnd` placement.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum InsideBarProbeSide {
    Vertical(VerticalLabelPlacement),
    Horizontal(HorizontalLabelPlacement),
}

/// Per-bar entry fed into single-probe Pass A + Pass B inside-bar fallback pad reservation.
#[derive(Debug, Clone, Copy)]
pub(crate) struct InsideBarProbeEntry {
    pub(crate) category_index: usize,
    pub(crate) series_index: Option<usize>,
    pub(crate) span: Option<(f64, f64)>,
    pub(crate) anchor_val: f64,
    pub(crate) side: InsideBarProbeSide,
    pub(crate) metrics: TextBlockMetrics,
}

/// Probe descriptor passed through `GrowthArrowPrimaryLabels::InsideBarFallback`.
#[derive(Debug, Clone, Copy)]
pub(crate) struct InsideBarFallbackProbe<'a> {
    pub(crate) mode: ValueLabelMode,
    pub(crate) entries: &'a [InsideBarProbeEntry],
    pub(crate) clustered_inner_fill_ratio: Option<(usize, f64)>,
    pub(crate) bottom_tick_mark_len: f64,
}

/// Input entry for eager inside-bar pre-measurement.
pub(crate) struct PremeasureInsideEntry {
    pub(crate) category_index: usize,
    pub(crate) series_index: Option<usize>,
    pub(crate) span: Option<(f64, f64)>,
    pub(crate) label: ResolvedChartLabelText,
    pub(crate) anchor_val: f64,
    pub(crate) side: InsideBarProbeSide,
    pub(crate) weight: u16,
}

/// Result of eager inside-bar pre-measurement (labels, probe inputs, and missing glyphs).
#[derive(Default)]
pub(crate) struct PremeasuredInsideLabels {
    pub(crate) labels: Vec<PremeasuredLabel>,
    pub(crate) probe_entries: Vec<InsideBarProbeEntry>,
    pub(crate) missing_glyphs: Vec<MissingGlyph>,
}

/// Eagerly pre-measures all direct bar labels under `ValueLabelMode::InsideCenter | InsideEnd`
/// before frame solving so `MISSING_GLYPH` parity holds under `CHART_TOO_SMALL` and single-probe
/// Pass A + Pass B fallback pad reservation has exact `TextBlockMetrics` for every bar.
pub(crate) fn premeasure_inside_bar_labels<F, I>(
    explicit_lim: Option<(f64, f64)>,
    capacity: usize,
    resolved_vp: ResolvedChartViewport,
    theme: &ChartTheme,
    fonts: &dyn FontMeasurer,
    build_entries: F,
) -> Result<PremeasuredInsideLabels, ChartError>
where
    F: FnOnce(f64) -> I,
    I: IntoIterator<Item = Result<PremeasureInsideEntry, ChartError>>,
{
    let baseline_val = match explicit_lim {
        Some((raw_min, raw_max)) => {
            if !is_valid_explicit_lim((raw_min, raw_max)) {
                return Ok(PremeasuredInsideLabels::default());
            }
            let d_min = normalize_f64_zero(raw_min);
            let d_max = normalize_f64_zero(raw_max);
            normalize_f64_zero(0.0_f64.clamp(d_min, d_max))
        }
        None => 0.0,
    };

    let family_refs: Vec<&str> = theme.font_families.iter().map(String::as_str).collect();
    let mut labels = Vec::with_capacity(capacity);
    let mut probe_entries = Vec::with_capacity(capacity);
    let mut missing_glyphs = Vec::new();

    for raw_entry in build_entries(baseline_val) {
        let entry = raw_entry?;
        let style = TextMeasureStyle {
            families: &family_refs,
            size: resolved_vp.typography.value_size,
            weight: entry.weight,
            italic: false,
            letter_spacing: Pt::ZERO,
            tnum: true,
        };
        let measured = measure_resolved_label(entry.label, &style, fonts, &mut missing_glyphs)?;
        probe_entries.push(InsideBarProbeEntry {
            category_index: entry.category_index,
            series_index: entry.series_index,
            span: entry.span,
            anchor_val: entry.anchor_val,
            side: entry.side,
            metrics: measured.block,
        });
        labels.push(measured);
    }

    Ok(PremeasuredInsideLabels {
        labels,
        probe_entries,
        missing_glyphs,
    })
}

/// Returns `true` iff `(min, max)` defines a valid finite, strictly increasing, non-overflowing
/// explicit axis limit span.
pub(crate) fn is_valid_explicit_lim((min, max): (f64, f64)) -> bool {
    ChartAxisBounds::new(min, max).is_ok()
}

/// Whether auto-domain headroom should be reserved for bar value/total labels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ValueLabelHeadroom {
    Disabled,
    Enabled,
}

/// Internal lowered value-label placement mode for non-stacked bar presets.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ValueLabelMode {
    None,
    Outside,
    InsideCenter,
    InsideEnd,
}

impl ValueLabelMode {
    pub(crate) const fn is_enabled(self) -> bool {
        match self {
            Self::None => false,
            Self::Outside | Self::InsideCenter | Self::InsideEnd => true,
        }
    }

    pub(crate) const fn is_inside(self) -> bool {
        match self {
            Self::InsideCenter | Self::InsideEnd => true,
            Self::None | Self::Outside => false,
        }
    }

    pub(crate) const fn headroom(self) -> ValueLabelHeadroom {
        match self {
            Self::Outside => ValueLabelHeadroom::Enabled,
            Self::None | Self::InsideCenter | Self::InsideEnd => ValueLabelHeadroom::Disabled,
        }
    }
}

/// Validates an optional per-datum override label array (`value_labels` / `total_labels`) in Pass 3.
pub(crate) fn validate_optional_label_overrides(
    field: &'static str,
    subject_prefix: &str,
    labels: Option<&[Option<String>]>,
    expected_len: usize,
    enabled: bool,
    disabled_reason: &str,
) -> Result<(), ChartError> {
    let Some(entries) = labels else {
        return Ok(());
    };
    if !enabled {
        return Err(ChartError::InvalidInput {
            field,
            message: disabled_reason.to_owned(),
        });
    }
    if entries.len() != expected_len {
        return Err(ChartError::InvalidInput {
            field,
            message: format!(
                "{subject_prefix} length ({}) must match categories length ({expected_len})",
                entries.len(),
            ),
        });
    }
    for (idx, opt) in entries.iter().enumerate() {
        if let Some(text) = opt.as_deref() {
            validate_multiline_chart_text(field, &format!("{subject_prefix}[{idx}]"), text)?;
        }
    }
    Ok(())
}

/// Side of a vertical bar endpoint where a direct value or total label anchors.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum VerticalLabelPlacement {
    Above,
    Below,
}

/// Chooses `Below` when `val` lies below the clamped baseline (or equals a negative baseline), else `Above`.
pub(crate) fn value_label_placement(val: f64, baseline_val: f64) -> VerticalLabelPlacement {
    if val < baseline_val || (val == baseline_val && val < 0.0) {
        VerticalLabelPlacement::Below
    } else {
        VerticalLabelPlacement::Above
    }
}

/// Side of a horizontal bar endpoint where a direct value label anchors.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum HorizontalLabelPlacement {
    Left,
    Right,
}

/// Chooses `Left` when `val` lies left of the clamped baseline (or equals a negative baseline), else `Right`.
pub(crate) fn horizontal_label_placement(val: f64, baseline_val: f64) -> HorizontalLabelPlacement {
    if val < baseline_val || (val == baseline_val && val < 0.0) {
        HorizontalLabelPlacement::Left
    } else {
        HorizontalLabelPlacement::Right
    }
}

/// Validates a single-series dense value vector against `category_count` and finiteness,
/// normalizing `-0.0` to `+0.0`.
pub(crate) fn prepare_single_series_values(
    values: &[f64],
    category_count: usize,
) -> Result<Vec<f64>, ChartError> {
    if values.len() != category_count {
        return Err(ChartError::InvalidInput {
            field: "values",
            message: format!(
                "values length ({}) must match categories length ({category_count})",
                values.len(),
            ),
        });
    }
    let mut normalized = Vec::with_capacity(values.len());
    for (idx, &val) in values.iter().enumerate() {
        if !val.is_finite() {
            return Err(ChartError::InvalidInput {
                field: "values",
                message: format!("values[{idx}] must be finite (got {val})"),
            });
        }
        normalized.push(normalize_f64_zero(val));
    }
    Ok(normalized)
}

/// Uniform sub-slot layout dividing one categorical band across `series_count` clustered bars.
#[derive(Debug, Clone, Copy)]
pub(crate) struct ClusterSlotLayout {
    pub(crate) slot_size: f64,
    pub(crate) bar_size: Pt,
    pub(crate) inner_inset: f64,
}

/// Computes the quantized center coordinate for clustered sub-slot `series_idx` using the shared
/// `(band_start + series_idx * slot_size) + 0.5 * slot_size` evaluation order for probe & render.
pub(crate) fn cluster_slot_center(
    band_start_f64: f64,
    slot_size: f64,
    series_idx: usize,
    field: &'static str,
) -> Result<Pt, ChartError> {
    pt_from_f64(
        field,
        (band_start_f64 + (series_idx as f64) * slot_size) + 0.5 * slot_size,
    )
}

impl ClusterSlotLayout {
    pub(crate) fn slot_start(self, band_start_f64: f64, series_idx: usize) -> f64 {
        band_start_f64 + (series_idx as f64) * self.slot_size
    }

    pub(crate) fn bar_start(
        self,
        band_start_f64: f64,
        series_idx: usize,
        field: &'static str,
    ) -> Result<Pt, ChartError> {
        pt_from_f64(
            field,
            self.slot_start(band_start_f64, series_idx) + self.inner_inset,
        )
    }

    pub(crate) fn bar_center(
        self,
        band_start_f64: f64,
        series_idx: usize,
        field: &'static str,
    ) -> Result<Pt, ChartError> {
        cluster_slot_center(band_start_f64, self.slot_size, series_idx, field)
    }
}

/// Computes uniform sub-slot spacing and un-clamped quantized `bar_size` for clustered bars.
pub(crate) fn compute_cluster_slot_layout(
    band_size: Pt,
    series_count: usize,
    inner_fill_ratio: f64,
    size_field: &'static str,
) -> Result<ClusterSlotLayout, ChartError> {
    if series_count == 0 {
        return Err(ChartError::InvalidInput {
            field: "series",
            message: "series must contain at least one series".to_owned(),
        });
    }
    let band_f64 = f64::from(band_size.get());
    let slot_size = band_f64 / (series_count as f64);
    let bar_size = pt_non_neg_from_f64(size_field, slot_size * inner_fill_ratio)?;
    let inner_inset = 0.5 * slot_size * (1.0 - inner_fill_ratio);
    Ok(ClusterSlotLayout {
        slot_size,
        bar_size,
        inner_inset,
    })
}

/// Bound, theme-token-free dense bar series shared by multi-series bar presets.
#[derive(Debug, Clone, PartialEq)]
pub struct BarSeriesInput {
    pub name: String,
    pub values: Vec<f64>,
    pub color: Option<Rgba>,
    pub value_labels: Option<Vec<Option<String>>>,
}

/// Validated, `-0.0`-normalized bar series with resolved theme palette color.
pub(crate) struct PreparedBarSeries {
    pub(crate) name: String,
    pub(crate) values: Vec<f64>,
    pub(crate) color: Rgba,
    pub(crate) value_labels: Option<Vec<Option<String>>>,
}

/// Validates dense bar series names/lengths/finiteness/optional `value_labels`, normalizes `-0.0`
/// to `+0.0`, and resolves omitted colors against `theme.series` with modulo cycling.
pub(crate) fn prepare_bar_series(
    series: &[BarSeriesInput],
    category_count: usize,
    theme: &ChartTheme,
    allow_value_labels: bool,
    disabled_value_labels_reason: &str,
) -> Result<Vec<PreparedBarSeries>, ChartError> {
    if series.is_empty() {
        return Err(ChartError::InvalidInput {
            field: "series",
            message: "series must contain at least one series".to_owned(),
        });
    }
    if theme.series.is_empty() {
        return Err(ChartError::InvalidTheme {
            message: "series palette must contain at least one color".to_owned(),
        });
    }
    let mut prepared_series = Vec::with_capacity(series.len());
    for (s_idx, s) in series.iter().enumerate() {
        validate_series_name(&s.name, s_idx)?;
        if s.values.len() != category_count {
            return Err(ChartError::InvalidInput {
                field: "series",
                message: format!(
                    "series[{s_idx}].values length ({}) must match categories length ({category_count})",
                    s.values.len(),
                ),
            });
        }
        let mut normalized = Vec::with_capacity(s.values.len());
        for (v_idx, &val) in s.values.iter().enumerate() {
            if !val.is_finite() {
                return Err(ChartError::InvalidInput {
                    field: "series",
                    message: format!("series[{s_idx}].values[{v_idx}] must be finite (got {val})"),
                });
            }
            normalized.push(normalize_f64_zero(val));
        }
        validate_optional_label_overrides(
            "series",
            &format!("series[{s_idx}].value_labels"),
            s.value_labels.as_deref(),
            category_count,
            allow_value_labels,
            disabled_value_labels_reason,
        )?;
        let palette_color = theme
            .series
            .get(s_idx % theme.series.len())
            .copied()
            .unwrap_or(theme.label_color);
        let color = s.color.unwrap_or(palette_color);
        prepared_series.push(PreparedBarSeries {
            name: s.name.clone(),
            values: normalized,
            color,
            value_labels: s.value_labels.clone(),
        });
    }
    Ok(prepared_series)
}

/// Builds declaration-order `LegendSwatch::Box` entries for prepared bar series.
pub(crate) fn box_legend_entries(series: &[PreparedBarSeries]) -> Vec<LegendEntry> {
    series
        .iter()
        .map(|s| LegendEntry {
            label: s.name.clone(),
            color: s.color,
            swatch: LegendSwatch::Box,
        })
        .collect()
}

/// Computes auto-domain positive/negative headroom values when `y_lim` is omitted.
pub(crate) fn compute_bar_label_headroom(
    values: &[f64],
    headroom: ValueLabelHeadroom,
    field: &'static str,
) -> Result<Vec<f64>, ChartError> {
    let mut min_v = f64::INFINITY;
    let mut max_v = f64::NEG_INFINITY;
    for &v in values {
        if v < min_v {
            min_v = v;
        }
        if v > max_v {
            max_v = v;
        }
    }
    let lo = min_v.min(0.0);
    let hi = max_v.max(0.0);
    let span = hi - lo;
    if !span.is_finite() {
        return Err(ChartError::InvalidInput {
            field,
            message: "zero-to-value span overflows finite f64 range".to_owned(),
        });
    }

    let mut extra = Vec::new();
    match headroom {
        ValueLabelHeadroom::Disabled => {}
        ValueLabelHeadroom::Enabled if span > 0.0 => {
            let pad = span * VALUE_LABEL_HEADROOM_FRACTION;
            if hi > 0.0 {
                let padded_hi = hi + pad;
                if !padded_hi.is_finite() {
                    return Err(ChartError::InvalidInput {
                        field,
                        message: "auto-domain positive headroom overflows finite f64 range"
                            .to_owned(),
                    });
                }
                extra.push(padded_hi);
            }
            if lo < 0.0 {
                let padded_lo = lo - pad;
                if !padded_lo.is_finite() {
                    return Err(ChartError::InvalidInput {
                        field,
                        message: "auto-domain negative headroom overflows finite f64 range"
                            .to_owned(),
                    });
                }
                extra.push(padded_lo);
            }
        }
        ValueLabelHeadroom::Enabled => {}
    }
    Ok(extra)
}

/// Pre-measurement input describing one direct bar label's text, anchor value, side, and weight.
pub(crate) struct PremeasureLabelEntry {
    pub(crate) label: ResolvedChartLabelText,
    pub(crate) anchor_val: f64,
    pub(crate) placement: VerticalLabelPlacement,
    pub(crate) weight: u16,
}

/// Pre-measured direct bar label retained to avoid duplicate shaping and preserve
/// `MISSING_GLYPH` parity under `CHART_TOO_SMALL`.
pub(crate) type PremeasuredLabel = MeasuredMultilineText;

/// Per-label clearance demand recorded under explicit `y_lim` or auto-domain bottom tick-mark
/// guarding for unified closed-form pad solving.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct VerticalLabelDemand {
    pub(crate) anchor_val: f64,
    pub(crate) placement: VerticalLabelPlacement,
    pub(crate) extent: f64,
    pub(crate) below_tick_shifted_extent: f64,
}

/// Primary label visibility and demand accounting carried on `VerticalLabelPads`.
#[derive(Debug, Default)]
enum VerticalLabelDemandState {
    #[default]
    Hidden,
    Unreserved,
    Explicit(Vec<VerticalLabelDemand>),
    AutoMultilineGuard(Vec<VerticalLabelDemand>),
    AutoBelowTickGuard(Vec<VerticalLabelDemand>),
}

/// Result of pre-measuring vertical direct bar labels for `top_pad` and `bottom_pad` reservation.
pub(crate) struct VerticalLabelPads {
    pub(crate) top_pad: Pt,
    pub(crate) bottom_pad: Pt,
    pub(crate) labels: Vec<PremeasuredLabel>,
    pub(crate) missing_glyphs: Vec<MissingGlyph>,
    demand_state: VerticalLabelDemandState,
}

impl Default for VerticalLabelPads {
    fn default() -> Self {
        Self {
            top_pad: Pt::ZERO,
            bottom_pad: Pt::ZERO,
            labels: Vec::new(),
            missing_glyphs: Vec::new(),
            demand_state: VerticalLabelDemandState::Hidden,
        }
    }
}

impl VerticalLabelPads {
    fn unreserved() -> Self {
        Self {
            demand_state: VerticalLabelDemandState::Unreserved,
            ..Self::default()
        }
    }
}

/// Shared inputs for `premeasure_vertical_bar_labels`.
pub(crate) struct VerticalPremeasureArgs<'a> {
    pub(crate) y_lim: Option<(f64, f64)>,
    pub(crate) auto_domain_values: &'a [f64],
    pub(crate) mark_domain_values: &'a [f64],
    pub(crate) bottom_tick_mark_len: f64,
    pub(crate) anchor_pad_pt: f64,
    pub(crate) has_multiline_overrides: bool,
    pub(crate) capacity: usize,
    pub(crate) resolved_vp: ResolvedChartViewport,
    pub(crate) theme: &'a ChartTheme,
    pub(crate) fonts: &'a dyn FontMeasurer,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DemandCollectionMode {
    ExplicitAll,
    AutoMultilineAll,
    AutoBelowTickOnly,
    Skip,
}

fn measure_vertical_bar_labels(
    args: &VerticalPremeasureArgs<'_>,
    entries: impl IntoIterator<Item = Result<PremeasureLabelEntry, ChartError>>,
    capacity: usize,
    above_min_anchor: Option<f64>,
    below_max_anchor: Option<f64>,
    demand_mode: DemandCollectionMode,
) -> Result<VerticalLabelPads, ChartError> {
    let label_gap = bar_label_gap_pt(args.resolved_vp);
    let family_refs: Vec<&str> = args
        .theme
        .font_families
        .iter()
        .map(String::as_str)
        .collect();
    let mut cached = Vec::with_capacity(capacity);
    let mut missing_glyphs = Vec::new();
    let mut demands = match demand_mode {
        DemandCollectionMode::ExplicitAll
        | DemandCollectionMode::AutoMultilineAll
        | DemandCollectionMode::AutoBelowTickOnly => Vec::with_capacity(capacity),
        DemandCollectionMode::Skip => Vec::new(),
    };
    let mut max_above_extent = 0.0_f64;
    let mut max_below_reserved = 0.0_f64;
    let mut has_above_label = false;
    let mut has_below_label = false;

    for raw_entry in entries {
        let entry = raw_entry?;
        let style = TextMeasureStyle {
            families: &family_refs,
            size: args.resolved_vp.typography.value_size,
            weight: entry.weight,
            italic: false,
            letter_spacing: Pt::ZERO,
            tnum: true,
        };
        let measured =
            measure_resolved_label(entry.label, &style, args.fonts, &mut missing_glyphs)?;
        let block = measured.block;
        let total_h = block.total_height_f64();
        let above_h = block.above_baseline_height_pt();
        let below_h = block.hanging_below_height_pt();
        let dot_pad = match args.y_lim {
            Some((y_min, y_max)) if entry.anchor_val < y_min || entry.anchor_val > y_max => 0.0,
            Some(_) | None => args.anchor_pad_pt,
        };
        let above_extent = if dot_pad > 0.0 {
            dot_pad + label_gap + above_h
        } else {
            label_gap + above_h
        };
        let below_extent = if dot_pad > 0.0 {
            dot_pad + label_gap + below_h
        } else {
            label_gap + below_h
        };
        let below_tick_shifted_extent = match entry.placement {
            VerticalLabelPlacement::Below if args.bottom_tick_mark_len > 0.0 => {
                (args.bottom_tick_mark_len + label_gap + total_h).max(below_extent)
            }
            VerticalLabelPlacement::Above | VerticalLabelPlacement::Below => 0.0,
        };
        match demand_mode {
            DemandCollectionMode::ExplicitAll | DemandCollectionMode::AutoMultilineAll => {
                let extent = match entry.placement {
                    VerticalLabelPlacement::Above => above_extent,
                    VerticalLabelPlacement::Below => below_extent,
                };
                demands.push(VerticalLabelDemand {
                    anchor_val: entry.anchor_val,
                    placement: entry.placement,
                    extent,
                    below_tick_shifted_extent,
                });
            }
            DemandCollectionMode::AutoBelowTickOnly => {
                if entry.placement == VerticalLabelPlacement::Below {
                    demands.push(VerticalLabelDemand {
                        anchor_val: entry.anchor_val,
                        placement: VerticalLabelPlacement::Below,
                        extent: below_extent,
                        below_tick_shifted_extent,
                    });
                }
            }
            DemandCollectionMode::Skip => {}
        }
        match entry.placement {
            VerticalLabelPlacement::Above
                if above_min_anchor.is_some_and(|min_anchor| entry.anchor_val >= min_anchor) =>
            {
                has_above_label = true;
                max_above_extent = max_above_extent.max(above_extent);
            }
            VerticalLabelPlacement::Below
                if below_max_anchor.is_some_and(|max_anchor| entry.anchor_val <= max_anchor) =>
            {
                has_below_label = true;
                let reserved = if args.bottom_tick_mark_len > 0.0 {
                    below_tick_shifted_extent
                } else {
                    below_extent
                };
                max_below_reserved = max_below_reserved.max(reserved);
            }
            VerticalLabelPlacement::Above | VerticalLabelPlacement::Below => {}
        }
        cached.push(measured);
    }

    let top_pad = if has_above_label {
        pt_non_neg_from_f64("top_pad", max_above_extent)?
    } else {
        Pt::ZERO
    };
    let bottom_pad = if has_below_label {
        pt_non_neg_from_f64("bottom_pad", max_below_reserved)?
    } else {
        Pt::ZERO
    };
    let demand_state = match demand_mode {
        DemandCollectionMode::ExplicitAll => VerticalLabelDemandState::Explicit(demands),
        DemandCollectionMode::AutoMultilineAll => {
            VerticalLabelDemandState::AutoMultilineGuard(demands)
        }
        DemandCollectionMode::AutoBelowTickOnly => {
            VerticalLabelDemandState::AutoBelowTickGuard(demands)
        }
        DemandCollectionMode::Skip => VerticalLabelDemandState::Unreserved,
    };
    Ok(VerticalLabelPads {
        top_pad,
        bottom_pad,
        labels: cached,
        missing_glyphs,
        demand_state,
    })
}

/// Pre-measures vertical direct bar labels under valid explicit `y_lim` (reserving both `top_pad`
/// and `bottom_pad`), under auto-domain with multi-line label overrides or non-zero `anchor_pad_pt`
/// (e.g. `BarStyle::Lollipop`, collecting per-entry demands for coupled deficit solving), under
/// auto-domain when a zero-anchored domain boundary carries a label within
/// `VALUE_LABEL_HEADROOM_FRACTION` (`12%`) of the boundary (`hi == 0` with `Above` label, or
/// `lo == 0` with `Below` label), or under any auto-domain without immediate `bottom_pad`
/// reservation when visible bottom tick marks are active and a `Below` label is present (guarding
/// against `plot_bottom` crossings across both `lo < 0.0` and `lo == 0.0`), preserving exact
/// `MissingGlyph` order under `CHART_TOO_SMALL`.
pub(crate) fn premeasure_vertical_bar_labels<F, I>(
    args: &VerticalPremeasureArgs<'_>,
    build_entries: F,
) -> Result<VerticalLabelPads, ChartError>
where
    F: FnOnce(f64) -> I,
    I: IntoIterator<Item = Result<PremeasureLabelEntry, ChartError>>,
{
    if let Some((y_min, y_max)) = args.y_lim {
        if !is_valid_explicit_lim((y_min, y_max)) {
            return Ok(VerticalLabelPads::unreserved());
        }
        let baseline_val = 0.0_f64.clamp(y_min, y_max);
        return measure_vertical_bar_labels(
            args,
            build_entries(baseline_val),
            args.capacity,
            Some(f64::NEG_INFINITY),
            Some(f64::INFINITY),
            DemandCollectionMode::ExplicitAll,
        );
    }

    if args.has_multiline_overrides || args.anchor_pad_pt > 0.0 {
        let mut entries = Vec::with_capacity(args.capacity);
        for raw_entry in build_entries(0.0) {
            entries.push(raw_entry?);
        }
        let entry_len = entries.len();
        return measure_vertical_bar_labels(
            args,
            entries.into_iter().map(Ok),
            entry_len,
            None,
            None,
            DemandCollectionMode::AutoMultilineAll,
        );
    }

    let mut lo = 0.0_f64;
    let mut hi = 0.0_f64;
    for &v in args
        .auto_domain_values
        .iter()
        .chain(args.mark_domain_values.iter())
    {
        if v < lo {
            lo = v;
        }
        if v > hi {
            hi = v;
        }
    }
    let span = hi - lo;
    if !span.is_finite()
        || span <= 0.0
        || (hi > 0.0 && lo < 0.0 && args.bottom_tick_mark_len <= 0.0)
    {
        return Ok(VerticalLabelPads::unreserved());
    }

    let mut entries = Vec::with_capacity(args.capacity);
    for raw_entry in build_entries(0.0) {
        entries.push(raw_entry?);
    }

    let threshold = VALUE_LABEL_HEADROOM_FRACTION * span;
    let above_min_anchor = (hi == 0.0
        && entries.iter().any(|entry| {
            entry.placement == VerticalLabelPlacement::Above && entry.anchor_val >= hi - threshold
        }))
    .then_some(hi - threshold);
    let below_max_anchor = (lo == 0.0
        && entries.iter().any(|entry| {
            entry.placement == VerticalLabelPlacement::Below && entry.anchor_val <= lo + threshold
        }))
    .then_some(lo + threshold);
    let need_auto_below_tick_guard = below_max_anchor.is_none()
        && args.bottom_tick_mark_len > 0.0
        && entries
            .iter()
            .any(|entry| entry.placement == VerticalLabelPlacement::Below);
    if above_min_anchor.is_none() && below_max_anchor.is_none() && !need_auto_below_tick_guard {
        return Ok(VerticalLabelPads::unreserved());
    }

    let demand_mode = if need_auto_below_tick_guard {
        DemandCollectionMode::AutoBelowTickOnly
    } else {
        DemandCollectionMode::Skip
    };
    let entry_len = entries.len();
    measure_vertical_bar_labels(
        args,
        entries.into_iter().map(Ok),
        entry_len,
        above_min_anchor,
        below_max_anchor,
        demand_mode,
    )
}

/// Solves vertical bar explicit-`y_lim` label pads and in-domain `growthArrow` pads jointly in one
/// closed-form single-probe pass, appending arrow missing glyphs to `label_pads.missing_glyphs`.
pub(crate) fn apply_vertical_bar_frame_pads(
    frame_spec: &mut CartesianFrameSpec,
    label_pads: &mut VerticalLabelPads,
    marks: &[ChartMark],
    clustered_series_count: Option<usize>,
    resolved_vp: ResolvedChartViewport,
    theme: &ChartTheme,
    fonts: &dyn FontMeasurer,
) -> Result<(), ChartError> {
    let primary_labels = match &label_pads.demand_state {
        VerticalLabelDemandState::Hidden => GrowthArrowPrimaryLabels::ReservedOrAbsent,
        VerticalLabelDemandState::Unreserved => GrowthArrowPrimaryLabels::Unreserved,
        VerticalLabelDemandState::Explicit(demands) => {
            GrowthArrowPrimaryLabels::ExplicitVerticalBarDemands(demands)
        }
        VerticalLabelDemandState::AutoMultilineGuard(demands) => {
            GrowthArrowPrimaryLabels::AutoMultilineVerticalBarDemands(demands)
        }
        VerticalLabelDemandState::AutoBelowTickGuard(demands) => {
            GrowthArrowPrimaryLabels::AutoBelowTickGuard(demands)
        }
    };
    apply_growth_arrow_frame_pads(
        frame_spec,
        marks,
        GrowthArrowPadOptions {
            primary_labels,
            clustered_series_count,
        },
        resolved_vp,
        theme,
        fonts,
        &mut label_pads.missing_glyphs,
    )
}

/// Returns cached pre-measured label when present, otherwise formats, measures,
/// and records `missing_glyphs` on `ctx`.
pub(crate) fn resolve_bar_label(
    cached: Option<&PremeasuredLabel>,
    format_label: impl FnOnce() -> Result<ResolvedChartLabelText, ChartError>,
    ctx: &mut CartesianPlotContext<'_>,
    style: &TextMeasureStyle<'_>,
) -> Result<MeasuredMultilineText, ChartError> {
    match cached {
        Some(entry) => Ok(entry.clone()),
        None => {
            let resolved = format_label()?;
            measure_resolved_label(resolved, style, ctx.fonts, &mut ctx.missing_glyphs)
        }
    }
}

/// Geometry and styling for a single crisp-cornered vertical bar span `[lo, hi]`.
#[derive(Debug, Clone)]
pub(crate) struct VerticalBarRect {
    pub(crate) x: Pt,
    pub(crate) width: Pt,
    pub(crate) lo: f64,
    pub(crate) hi: f64,
    pub(crate) color: Rgba,
    pub(crate) target: ChartTarget,
    pub(crate) anchor: ChartGeometryAnchor,
}

/// Resolved vertical plot-box domain and `f64` pixel bounds used for bar clamping and omission.
#[derive(Debug, Clone, Copy)]
pub(crate) struct VerticalPlotBounds {
    pub(crate) d_min: f64,
    pub(crate) d_max: f64,
    pub(crate) plot_top: f64,
    pub(crate) plot_bottom: f64,
    pub(crate) clip_pad: f64,
}

impl VerticalPlotBounds {
    pub(crate) fn from_context(ctx: &CartesianPlotContext<'_>) -> Self {
        let (d_min, d_max) = ctx.value_scale.domain();
        let plot_top = f64::from(ctx.plot_box.y().get());
        let plot_h = f64::from(ctx.plot_box.height().get());
        Self {
            d_min,
            d_max,
            plot_top,
            plot_bottom: plot_top + plot_h,
            clip_pad: plot_h.min(1.0),
        }
    }

    fn map_clamped_y(&self, scale: &LinearScale, value: f64) -> Result<f64, ChartError> {
        if value > self.d_max {
            Ok(self.plot_top - self.clip_pad)
        } else if value < self.d_min {
            Ok(self.plot_bottom + self.clip_pad)
        } else {
            Ok(f64::from(scale.map(value)?.get()).clamp(
                self.plot_top - self.clip_pad,
                self.plot_bottom + self.clip_pad,
            ))
        }
    }

    /// Emits a vertical `radius = 0pt` unstroked `Rect` and records its visible `Aabb` obstacle,
    /// omitting zero-span, wholly out-of-range, or quantized zero-size bars.
    ///
    /// Returns `Some(visible_aabb)` iff a bar primitive was emitted.
    pub(crate) fn emit_bar_rect(
        &self,
        ctx: &mut CartesianPlotContext<'_>,
        bar: VerticalBarRect,
        obstacles: &mut SeriesObstacles,
    ) -> Result<Option<Aabb>, ChartError> {
        if bar.hi <= bar.lo || bar.width <= Pt::ZERO || bar.hi <= self.d_min || bar.lo >= self.d_max
        {
            return Ok(None);
        }

        let y_lo = self.map_clamped_y(ctx.value_scale, bar.lo)?;
        let y_hi = self.map_clamped_y(ctx.value_scale, bar.hi)?;
        let top = y_lo.min(y_hi);
        let bot = y_lo.max(y_hi);
        let y = pt_from_f64("bar.y", top)?;
        let height = pt_non_neg_from_f64("bar.height", (bot - top).max(0.0))?;
        let vis_top = top.clamp(self.plot_top, self.plot_bottom);
        let vis_bot = bot.clamp(self.plot_top, self.plot_bottom);
        if height <= Pt::ZERO || vis_bot <= vis_top {
            return Ok(None);
        }

        ctx.clipped_primitives.push(ChartPrimitive::tagged_one(
            ChartTag::target(bar.target, ChartPart::Shape, Some(bar.anchor)),
            ChartPrimitive::Rect {
                rect: Rect::new(bar.x, y, bar.width, height)?,
                radius: Pt::ZERO,
                fill: Some(bar.color),
                stroke: None,
            },
        ));
        let x_f64 = f64::from(bar.x.get());
        let w_f64 = f64::from(bar.width.get());
        let vis_aabb = Aabb::from_ltrb(x_f64, vis_top, x_f64 + w_f64, vis_bot);
        obstacles.rects.push(vis_aabb);
        Ok(Some(vis_aabb))
    }
}

/// Parameters for emitting a centered tabular vertical bar label and registering its AABB.
pub(crate) struct VerticalBarLabel {
    pub(crate) x: Pt,
    pub(crate) anchor_val: f64,
    pub(crate) placement: VerticalLabelPlacement,
    pub(crate) weight: u16,
    pub(crate) color: Rgba,
    pub(crate) extra_offset_pt: f64,
    pub(crate) y_field: &'static str,
    pub(crate) measured: MeasuredMultilineText,
    pub(crate) target: ChartTarget,
}

/// Computes quantized baseline position, baseline kind, and tight AABB for a centered vertical bar
/// label anchored above or below `anchor_val` (clamped to the active value domain).
pub(crate) fn compute_vertical_bar_label_geometry(
    ctx: &CartesianPlotContext<'_>,
    x: Pt,
    anchor_val: f64,
    placement: VerticalLabelPlacement,
    metrics: TextBlockMetrics,
    extra_offset_pt: f64,
    y_field: &'static str,
) -> Result<(Point, ChartTextBaseline, Rect), ChartError> {
    let (d_min, d_max) = ctx.value_scale.domain();
    let anchor_y = f64::from(ctx.value_scale.map(anchor_val.clamp(d_min, d_max))?.get());
    let label_gap = bar_label_gap_pt(ctx.resolved_viewport);
    let total_offset = if extra_offset_pt > 0.0 {
        extra_offset_pt + label_gap
    } else {
        label_gap
    };
    let (pos_y_f64, baseline) = match placement {
        VerticalLabelPlacement::Below => {
            let raw_y = anchor_y + total_offset;
            let pos_y = if ctx.bottom_tick_mark_len > 0.0 {
                let plot_bottom =
                    f64::from(ctx.plot_box.y().get()) + f64::from(ctx.plot_box.height().get());
                let above_cap = metrics.first_above_cap_pt();
                let below_h = metrics.hanging_below_height_pt();
                if anchor_val <= d_min || raw_y + below_h > plot_bottom {
                    raw_y.max(plot_bottom + ctx.bottom_tick_mark_len + label_gap + above_cap)
                } else {
                    raw_y
                }
            } else {
                raw_y
            };
            (pos_y, ChartTextBaseline::Hanging)
        }
        VerticalLabelPlacement::Above => (anchor_y - total_offset, ChartTextBaseline::Alphabetic),
    };
    let position = Point {
        x,
        y: pt_from_f64(y_field, pos_y_f64)?,
    };
    let rect = chart_text_block_aabb(position, ChartTextAnchor::Middle, baseline, metrics)?;
    Ok((position, baseline, rect))
}

/// Emits an unclipped `'tnum' 1` direct bar label anchored above or below `label.anchor_val`
/// (clamped to the active value domain) and appends its measured AABB to `labels`.
pub(crate) fn emit_vertical_bar_label(
    ctx: &mut CartesianPlotContext<'_>,
    label: VerticalBarLabel,
    labels: &mut Vec<PrimaryLabelEntry>,
) -> Result<(), ChartError> {
    let (position, baseline, _) = compute_vertical_bar_label_geometry(
        ctx,
        label.x,
        label.anchor_val,
        label.placement,
        label.measured.block,
        label.extra_offset_pt,
        label.y_field,
    )?;
    let (leaves, rect) = layout_multiline_text(
        &label.measured,
        position,
        ChartTextAnchor::Middle,
        baseline,
        ChartTextRenderStyle {
            size: ctx.resolved_viewport.typography.value_size,
            weight: label.weight,
            italic: false,
            tnum: true,
            color: label.color,
        },
    )?;
    let text_prim_idx = ctx.unclipped_primitives.len();
    labels.push(PrimaryLabelEntry::new(
        rect,
        text_prim_idx,
        label.measured.text,
        label.target.clone(),
    ));
    ChartPrimitive::push_tagged(
        &mut ctx.unclipped_primitives,
        ChartTag::target(label.target, ChartPart::Label, None),
        leaves,
    );
    Ok(())
}

/// Pre-measurement input describing one horizontal direct bar label's text, anchor value, side,
/// and weight.
pub(crate) struct PremeasureHorizontalLabelEntry {
    pub(crate) label: ResolvedChartLabelText,
    pub(crate) anchor_val: f64,
    pub(crate) placement: HorizontalLabelPlacement,
    pub(crate) weight: u16,
}

/// Per-label clearance demand recorded for horizontal bar outside value labels (e.g.
/// `horizontalBars` with `BarStyle::Lollipop`) for coupled single-probe deficit pad solving.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct HorizontalLabelDemand {
    pub(crate) anchor_val: f64,
    pub(crate) placement: HorizontalLabelPlacement,
    pub(crate) extent: f64,
}

/// Result of pre-measuring horizontal direct bar labels for `left_pad` and `right_pad` reservation.
pub(crate) struct HorizontalLabelPads {
    pub(crate) left_pad: Pt,
    pub(crate) right_pad: Pt,
    pub(crate) labels: Vec<PremeasuredLabel>,
    pub(crate) demands: Vec<HorizontalLabelDemand>,
    pub(crate) missing_glyphs: Vec<MissingGlyph>,
}

impl Default for HorizontalLabelPads {
    fn default() -> Self {
        Self {
            left_pad: Pt::ZERO,
            right_pad: Pt::ZERO,
            labels: Vec::new(),
            demands: Vec::new(),
            missing_glyphs: Vec::new(),
        }
    }
}

/// Pre-measures all horizontal direct bar labels (`'tnum' 1`, per-entry `entry.weight`) under both
/// auto-domain (`x_lim == None`, `baseline_val = 0.0`) and valid explicit `x_lim`
/// (`baseline_val = 0.0.clamp(x_min, x_max)`), preserving every `MissingGlyph` in caller order.
///
/// When `anchor_pad_pt > 0.0` (e.g. `BarStyle::Lollipop`), collects per-entry
/// `HorizontalLabelDemand` records (gating `anchor_pad_pt` to `0.0` when valid explicit `x_lim`
/// clips `entry.anchor_val` outside `[x_min, x_max]`) for coupled deficit pad solving.
///
/// Returns default zero pads when `x_lim` fails `is_valid_explicit_lim`
/// so `solve_value_domain` returns the canonical `explicit_lim` `ChartError`.
pub(crate) fn premeasure_horizontal_bar_labels<F, I>(
    x_lim: Option<(f64, f64)>,
    anchor_pad_pt: f64,
    capacity: usize,
    resolved_vp: ResolvedChartViewport,
    theme: &ChartTheme,
    fonts: &dyn FontMeasurer,
    build_entries: F,
) -> Result<HorizontalLabelPads, ChartError>
where
    F: FnOnce(f64) -> I,
    I: IntoIterator<Item = Result<PremeasureHorizontalLabelEntry, ChartError>>,
{
    let (valid_x_lim, baseline_val) = match x_lim {
        Some((raw_min, raw_max)) => {
            if !is_valid_explicit_lim((raw_min, raw_max)) {
                return Ok(HorizontalLabelPads::default());
            }
            let x_min = normalize_f64_zero(raw_min);
            let x_max = normalize_f64_zero(raw_max);
            (
                Some((x_min, x_max)),
                normalize_f64_zero(0.0_f64.clamp(x_min, x_max)),
            )
        }
        None => (None, 0.0),
    };

    let label_gap = bar_label_gap_pt(resolved_vp);
    let family_refs: Vec<&str> = theme.font_families.iter().map(String::as_str).collect();

    let mut cached = Vec::with_capacity(capacity);
    let mut demands = if anchor_pad_pt > 0.0 {
        Vec::with_capacity(capacity)
    } else {
        Vec::new()
    };
    let mut missing_glyphs = Vec::new();
    let mut max_left_extent = 0.0_f64;
    let mut max_right_extent = 0.0_f64;
    let mut has_left_label = false;
    let mut has_right_label = false;

    for raw_entry in build_entries(baseline_val) {
        let entry = raw_entry?;
        let style = TextMeasureStyle {
            families: &family_refs,
            size: resolved_vp.typography.value_size,
            weight: entry.weight,
            italic: false,
            letter_spacing: Pt::ZERO,
            tnum: true,
        };
        let measured = measure_resolved_label(entry.label, &style, fonts, &mut missing_glyphs)?;
        let w = f64::from(measured.block.width.get());
        let dot_pad = match valid_x_lim {
            Some((x_min, x_max)) if entry.anchor_val < x_min || entry.anchor_val > x_max => 0.0,
            Some(_) | None => anchor_pad_pt,
        };
        let extent = if dot_pad > 0.0 {
            dot_pad + label_gap + w
        } else {
            label_gap + w
        };
        if anchor_pad_pt > 0.0 {
            demands.push(HorizontalLabelDemand {
                anchor_val: entry.anchor_val,
                placement: entry.placement,
                extent,
            });
        }
        match entry.placement {
            HorizontalLabelPlacement::Left => {
                has_left_label = true;
                max_left_extent = max_left_extent.max(extent);
            }
            HorizontalLabelPlacement::Right => {
                has_right_label = true;
                max_right_extent = max_right_extent.max(extent);
            }
        }
        cached.push(measured);
    }

    let left_pad = if has_left_label {
        pt_non_neg_from_f64("left_pad", max_left_extent)?
    } else {
        Pt::ZERO
    };
    let right_pad = if has_right_label {
        pt_non_neg_from_f64("right_pad", max_right_extent)?
    } else {
        Pt::ZERO
    };

    Ok(HorizontalLabelPads {
        left_pad,
        right_pad,
        labels: cached,
        demands,
        missing_glyphs,
    })
}

/// Anchor policy for a horizontal bar or range rectangle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum HorizontalBarAnchor {
    BaselineX(Pt),
    RectCenter,
}

/// Geometry and styling for a single crisp-cornered horizontal bar span `[lo, hi]`.
#[derive(Debug, Clone)]
pub(crate) struct HorizontalBarRect {
    pub(crate) y: Pt,
    pub(crate) height: Pt,
    pub(crate) lo: f64,
    pub(crate) hi: f64,
    pub(crate) color: Rgba,
    pub(crate) target: ChartTarget,
    pub(crate) anchor: HorizontalBarAnchor,
}

/// Resolved horizontal plot-box domain and `f64` pixel bounds used for bar clamping and omission.
#[derive(Debug, Clone, Copy)]
pub(crate) struct HorizontalPlotBounds {
    pub(crate) d_min: f64,
    pub(crate) d_max: f64,
    pub(crate) plot_left: f64,
    pub(crate) plot_right: f64,
    pub(crate) clip_pad: f64,
}

impl HorizontalPlotBounds {
    pub(crate) fn from_context(ctx: &CartesianPlotContext<'_>) -> Self {
        let (d_min, d_max) = ctx.value_scale.domain();
        let plot_left = f64::from(ctx.plot_box.x().get());
        let plot_w = f64::from(ctx.plot_box.width().get());
        Self {
            d_min,
            d_max,
            plot_left,
            plot_right: plot_left + plot_w,
            clip_pad: plot_w.min(1.0),
        }
    }

    pub(crate) fn map_clamped_x(&self, scale: &LinearScale, value: f64) -> Result<f64, ChartError> {
        if value < self.d_min {
            Ok(self.plot_left - self.clip_pad)
        } else if value > self.d_max {
            Ok(self.plot_right + self.clip_pad)
        } else {
            Ok(f64::from(scale.map(value)?.get()).clamp(
                self.plot_left - self.clip_pad,
                self.plot_right + self.clip_pad,
            ))
        }
    }

    /// Builds a quantized horizontal `Rect`, its quantized right edge `x + width`, and its
    /// plot-clamped visible `Aabb`, omitting zero-size or non-visible spans.
    pub(crate) fn build_quantized_bar_rect(
        &self,
        x: Pt,
        y: Pt,
        width: Pt,
        height: Pt,
    ) -> Result<Option<(Rect, Pt, Aabb)>, ChartError> {
        if width <= Pt::ZERO || height <= Pt::ZERO {
            return Ok(None);
        }
        let rect = Rect::new(x, y, width, height)?;
        let right = rect.right().ok_or(ChartError::Geometry(GeometryError {
            field: "bar.right",
            value: f32::INFINITY,
            kind: GeometryErrorKind::NonFinite,
        }))?;
        let vis_left = f64::from(x.get()).clamp(self.plot_left, self.plot_right);
        let vis_right = f64::from(right.get()).clamp(self.plot_left, self.plot_right);
        if vis_right <= vis_left {
            return Ok(None);
        }
        let y_f64 = f64::from(y.get());
        let h_f64 = f64::from(height.get());
        let vis_aabb = Aabb::from_ltrb(vis_left, y_f64, vis_right, y_f64 + h_f64);
        Ok(Some((rect, right, vis_aabb)))
    }

    /// Emits a horizontal `radius = 0pt` unstroked `Rect` and records its visible `Aabb` obstacle,
    /// omitting zero-span, wholly out-of-range, or quantized zero-size bars.
    ///
    /// Returns `Some(visible_aabb)` iff a bar primitive was emitted.
    pub(crate) fn emit_bar_rect(
        &self,
        ctx: &mut CartesianPlotContext<'_>,
        bar: HorizontalBarRect,
        obstacles: &mut SeriesObstacles,
    ) -> Result<Option<Aabb>, ChartError> {
        if bar.hi <= bar.lo
            || bar.height <= Pt::ZERO
            || bar.hi <= self.d_min
            || bar.lo >= self.d_max
        {
            return Ok(None);
        }

        let x_lo = self.map_clamped_x(ctx.value_scale, bar.lo)?;
        let x_hi = self.map_clamped_x(ctx.value_scale, bar.hi)?;
        let left = x_lo.min(x_hi);
        let right = x_lo.max(x_hi);
        let x = pt_from_f64("bar.x", left)?;
        let width = pt_non_neg_from_f64("bar.width", (right - left).max(0.0))?;
        let vis_left = left.clamp(self.plot_left, self.plot_right);
        let vis_right = right.clamp(self.plot_left, self.plot_right);
        if width <= Pt::ZERO || vis_right <= vis_left {
            return Ok(None);
        }

        let rect = Rect::new(x, bar.y, width, bar.height)?;
        let anchor = match bar.anchor {
            HorizontalBarAnchor::BaselineX(x_zero) => ChartGeometryAnchor::BaselineX(x_zero),
            HorizontalBarAnchor::RectCenter => {
                ChartGeometryAnchor::Center(rect_center("bar.center", rect)?)
            }
        };
        ctx.clipped_primitives.push(ChartPrimitive::tagged_one(
            ChartTag::target(bar.target, ChartPart::Shape, Some(anchor)),
            ChartPrimitive::Rect {
                rect,
                radius: Pt::ZERO,
                fill: Some(bar.color),
                stroke: None,
            },
        ));
        let y_f64 = f64::from(bar.y.get());
        let h_f64 = f64::from(bar.height.get());
        let vis_aabb = Aabb::from_ltrb(vis_left, y_f64, vis_right, y_f64 + h_f64);
        obstacles.rects.push(vis_aabb);
        Ok(Some(vis_aabb))
    }
}

/// Parameters for emitting a tabular horizontal bar direct label and registering its AABB.
pub(crate) struct HorizontalBarLabel {
    pub(crate) y: Pt,
    pub(crate) anchor_val: f64,
    pub(crate) placement: HorizontalLabelPlacement,
    pub(crate) weight: u16,
    pub(crate) extra_offset_pt: f64,
    pub(crate) x_field: &'static str,
    pub(crate) measured: MeasuredMultilineText,
    pub(crate) target: ChartTarget,
}

/// Emits an unclipped `'tnum' 1` direct horizontal bar label anchored left or right of
/// `label.anchor_val` (clamped to the active value domain) and appends its measured AABB to
/// `labels`.
pub(crate) fn emit_horizontal_bar_label(
    ctx: &mut CartesianPlotContext<'_>,
    label: HorizontalBarLabel,
    labels: &mut Vec<PrimaryLabelEntry>,
) -> Result<(), ChartError> {
    let (d_min, d_max) = ctx.value_scale.domain();
    let anchor_x = f64::from(
        ctx.value_scale
            .map(label.anchor_val.clamp(d_min, d_max))?
            .get(),
    );
    let label_gap = bar_label_gap_pt(ctx.resolved_viewport);
    let total_offset = if label.extra_offset_pt > 0.0 {
        label.extra_offset_pt + label_gap
    } else {
        label_gap
    };
    let (pos_x_f64, anchor) = match label.placement {
        HorizontalLabelPlacement::Left => (anchor_x - total_offset, ChartTextAnchor::End),
        HorizontalLabelPlacement::Right => (anchor_x + total_offset, ChartTextAnchor::Start),
    };
    let position = Point {
        x: pt_from_f64(label.x_field, pos_x_f64)?,
        y: label.y,
    };
    let (leaves, rect) = layout_multiline_text(
        &label.measured,
        position,
        anchor,
        ChartTextBaseline::CapCenter,
        ChartTextRenderStyle {
            size: ctx.resolved_viewport.typography.value_size,
            weight: label.weight,
            italic: false,
            tnum: true,
            color: ctx.theme.label_color,
        },
    )?;
    let text_prim_idx = ctx.unclipped_primitives.len();
    labels.push(PrimaryLabelEntry::new(
        rect,
        text_prim_idx,
        label.measured.text,
        label.target.clone(),
    ));
    ChartPrimitive::push_tagged(
        &mut ctx.unclipped_primitives,
        ChartTag::target(label.target, ChartPart::Label, None),
        leaves,
    );
    Ok(())
}

/// Sign direction of a cumulative stacked-bar sum overflow.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum StackSign {
    Positive,
    Negative,
}

impl StackSign {
    pub(crate) const fn as_str(self) -> &'static str {
        match self {
            Self::Positive => "positive",
            Self::Negative => "negative",
        }
    }
}

/// Exact `(series_idx, category_idx)` attribution for `f64` cumulative stack overflow.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct StackOverflowError {
    pub series_idx: usize,
    pub category_idx: usize,
    pub sign: StackSign,
}

/// Per-category diverging positive, negative, and net cumulative sums shared by Pass 1 and Pass 3
/// across vertical `stackedTimelineBars` and horizontal `stackedHorizontalBars`.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct StackedSums {
    pub pos_sums: Vec<f64>,
    pub neg_sums: Vec<f64>,
    pub net_totals: Vec<f64>,
}

impl StackedSums {
    /// Returns `[pos_sums..., neg_sums...]` for zero-anchored domain and headroom solving.
    pub(crate) fn domain_values(&self) -> Vec<f64> {
        let mut out = Vec::with_capacity(self.pos_sums.len() + self.neg_sums.len());
        out.extend_from_slice(&self.pos_sums);
        out.extend_from_slice(&self.neg_sums);
        out
    }
}

/// Accumulates finite category stacks in declaration order, checking running `pos_sums` and
/// `neg_sums` for IEEE-754 `f64` overflow.
///
/// Callers must guarantee every series slice has length `category_count` and finite entries.
/// Because `pos_sums[i] >= 0.0` and `neg_sums[i] <= 0.0` are both finite, `pos_sums[i] +
/// neg_sums[i]` is guaranteed finite in IEEE-754 arithmetic; `-0.0` is normalized to `+0.0`.
pub(crate) fn accumulate_stacked_bars<'a, I>(
    category_count: usize,
    series_values: I,
) -> Result<StackedSums, StackOverflowError>
where
    I: IntoIterator<Item = &'a [f64]>,
{
    let mut pos_acc = vec![CompensatedSum::default(); category_count];
    let mut neg_acc = vec![CompensatedSum::default(); category_count];

    for (series_idx, values) in series_values.into_iter().enumerate() {
        for (category_idx, &raw_val) in values.iter().enumerate() {
            if raw_val > 0.0 {
                if let Some(slot) = pos_acc.get_mut(category_idx)
                    && slot.add(raw_val).is_none()
                {
                    return Err(StackOverflowError {
                        series_idx,
                        category_idx,
                        sign: StackSign::Positive,
                    });
                }
            } else if raw_val < 0.0
                && let Some(slot) = neg_acc.get_mut(category_idx)
                && slot.add(raw_val).is_none()
            {
                return Err(StackOverflowError {
                    series_idx,
                    category_idx,
                    sign: StackSign::Negative,
                });
            }
        }
    }

    let pos_sums: Vec<f64> = pos_acc.into_iter().map(CompensatedSum::total).collect();
    let neg_sums: Vec<f64> = neg_acc.into_iter().map(CompensatedSum::total).collect();
    let mut net_totals = Vec::with_capacity(category_count);
    for (pos, neg) in pos_sums.iter().copied().zip(neg_sums.iter().copied()) {
        net_totals.push(normalize_f64_zero(pos + neg));
    }

    Ok(StackedSums {
        pos_sums,
        neg_sums,
        net_totals,
    })
}

/// Cached `(category_idx, series_idx)`-indexed inside-segment label measurements retained to avoid
/// duplicate shaping and preserve deterministic `MISSING_GLYPH` parity under `CHART_TOO_SMALL`.
#[derive(Default)]
pub(crate) struct PremeasuredSegmentLabels {
    series_count: usize,
    entries: Vec<Option<PremeasuredLabel>>,
    pub(crate) missing_glyphs: Vec<MissingGlyph>,
}

impl PremeasuredSegmentLabels {
    pub(crate) fn get(&self, category_idx: usize, series_idx: usize) -> Option<&PremeasuredLabel> {
        if series_idx >= self.series_count {
            return None;
        }
        let idx = category_idx
            .checked_mul(self.series_count)?
            .checked_add(series_idx)?;
        self.entries.get(idx).and_then(Option::as_ref)
    }
}

/// Pre-measures all nonzero inside-segment labels in deterministic `(category_idx, series_idx)`
/// order before frame solving, forwarding all missing glyphs into `PremeasuredSegmentLabels` even
/// when segments omit labels or the viewport triggers `CHART_TOO_SMALL`.
///
/// Returns an empty default table when `explicit_lim` fails `is_valid_explicit_lim` so
/// `solve_value_domain` surfaces the canonical `explicit_lim` `ChartError` first.
pub(crate) fn premeasure_segment_labels(
    category_count: usize,
    series: &[PreparedBarSeries],
    value_fmt: Option<&ValueFormatSpec>,
    explicit_lim: Option<(f64, f64)>,
    resolved_vp: ResolvedChartViewport,
    theme: &ChartTheme,
    fonts: &dyn FontMeasurer,
) -> Result<PremeasuredSegmentLabels, ChartError> {
    if let Some(lim) = explicit_lim
        && !is_valid_explicit_lim(lim)
    {
        return Ok(PremeasuredSegmentLabels::default());
    }
    let series_count = series.len();
    let total_slots =
        category_count
            .checked_mul(series_count)
            .ok_or_else(|| ChartError::InvalidInput {
                field: "series",
                message: "stacked bar segment count overflows platform bounds".to_owned(),
            })?;
    let family_refs: Vec<&str> = theme.font_families.iter().map(String::as_str).collect();
    let style = TextMeasureStyle {
        families: &family_refs,
        size: resolved_vp.typography.value_size,
        weight: VALUE_LABEL_WEIGHT,
        italic: false,
        letter_spacing: Pt::ZERO,
        tnum: true,
    };
    let mut entries = Vec::with_capacity(total_slots);
    let mut missing_glyphs = Vec::new();
    for c_idx in 0..category_count {
        for s in series {
            let val = s.values.get(c_idx).copied().unwrap_or(0.0);
            if val == 0.0 {
                entries.push(None);
                continue;
            }
            let label = resolve_override_or_format(s.value_labels.as_deref(), c_idx, || {
                format_bare_numeric_label(val, value_fmt, NumericSignMode::Standard)
            })?;
            let measured = measure_resolved_label(label, &style, fonts, &mut missing_glyphs)?;
            entries.push(Some(measured));
        }
    }
    Ok(PremeasuredSegmentLabels {
        series_count,
        entries,
        missing_glyphs,
    })
}

/// Parameters for attempting an inside-bar direct value label on a drawn non-stacked bar.
pub(crate) struct InsideBarValueLabel<'a> {
    pub(crate) vis_aabb: Aabb,
    pub(crate) own_rects: BarObstacleSpan,
    pub(crate) bar_color: Rgba,
    pub(crate) weight: u16,
    pub(crate) placement: InsideBarLabelPlacement,
    pub(crate) measured: &'a MeasuredMultilineText,
    pub(crate) occluders: &'a [Aabb],
    pub(crate) target: ChartTarget,
}

/// Emits a `'tnum' 1` direct bar value label inside `label.vis_aabb` with WCAG contrasting text
/// color iff `compute_inside_bar_label` succeeds and clears all `label.occluders`.
///
/// Registers emitted labels in 1:1 lockstep across `labels`, `label_hosts` (`FixedInside`), and
/// `ctx.unclipped_primitives`. Returns `Ok(true)` iff emitted inside; returns `Ok(false)` when
/// caller should fall back outside.
pub(crate) fn try_emit_inside_bar_value_label(
    ctx: &mut CartesianPlotContext<'_>,
    label: InsideBarValueLabel<'_>,
    labels: &mut Vec<PrimaryLabelEntry>,
    label_hosts: &mut Vec<PrimaryBarLabelHost>,
) -> Result<bool, ChartError> {
    let Some((position, anchor, baseline, rect)) = compute_inside_bar_label(
        label.vis_aabb,
        label.measured.block,
        label.placement,
        ctx.orientation,
        ctx.resolved_viewport,
        None,
    )?
    else {
        return Ok(false);
    };
    let cand = Aabb::from_rect(rect);
    if label.occluders.iter().any(|&occ| cand.overlaps(occ)) {
        return Ok(false);
    }

    let color = choose_contrasting_color(
        label.bar_color,
        ctx.theme.marker_halo_color,
        ctx.theme.label_color,
        ctx.theme.marker_halo_color,
    );
    let (leaves, rect) = layout_multiline_text(
        label.measured,
        position,
        anchor,
        baseline,
        ChartTextRenderStyle {
            size: ctx.resolved_viewport.typography.value_size,
            weight: label.weight,
            italic: false,
            tnum: true,
            color,
        },
    )?;
    label_hosts.push(PrimaryBarLabelHost::FixedInside {
        own_rects: label.own_rects,
    });
    let text_prim_idx = ctx.unclipped_primitives.len();
    labels.push(PrimaryLabelEntry::new(
        rect,
        text_prim_idx,
        label.measured.text.clone(),
        label.target.clone(),
    ));
    ChartPrimitive::push_tagged(
        &mut ctx.unclipped_primitives,
        ChartTag::target(label.target, ChartPart::Label, None),
        leaves,
    );
    Ok(true)
}

/// Parameters for attempting a centered inside-segment label on a drawn stacked bar segment.
pub(crate) struct InsideSegmentLabel<'a> {
    pub(crate) vis_aabb: Aabb,
    pub(crate) seg_obs_idx: usize,
    pub(crate) seg_color: Rgba,
    pub(crate) measured: MeasuredMultilineText,
    pub(crate) occluders: &'a [Aabb],
    pub(crate) target: ChartTarget,
}

/// Emits a Medium (`500`) `'tnum' 1` inside-segment label centered in `label.vis_aabb` with WCAG
/// contrasting text color iff its `f32`-quantized AABB fits strictly inside the orientation's
/// inside-bar insets and does not overlap any `label.occluders`.
///
/// Registers emitted labels in 1:1 lockstep across `labels`, `label_hosts` (`FixedInside`
/// excluding only `seg_obs_idx..seg_obs_idx + 1`), and `ctx.unclipped_primitives`. Returns
/// `Ok(true)` iff emitted, or `Ok(false)` when omitted silently.
pub(crate) fn try_emit_inside_segment_label(
    ctx: &mut CartesianPlotContext<'_>,
    label: InsideSegmentLabel<'_>,
    labels: &mut Vec<PrimaryLabelEntry>,
    label_hosts: &mut Vec<PrimaryBarLabelHost>,
) -> Result<bool, ChartError> {
    try_emit_inside_bar_value_label(
        ctx,
        InsideBarValueLabel {
            vis_aabb: label.vis_aabb,
            own_rects: BarObstacleSpan::new(label.seg_obs_idx, label.seg_obs_idx + 1),
            bar_color: label.seg_color,
            weight: VALUE_LABEL_WEIGHT,
            placement: InsideBarLabelPlacement::Center,
            measured: &label.measured,
            occluders: label.occluders,
            target: label.target,
        },
        labels,
        label_hosts,
    )
}

/// Returns the canonical `CHART_LABEL_COLLISION` message prefix for stacked bar presets.
pub(crate) const fn stacked_collision_prefix(
    show_totals: bool,
    segment_labels: SegmentLabelMode,
) -> &'static str {
    match (show_totals, segment_labels) {
        (true, SegmentLabelMode::None) => "chart total labels overlap",
        (false, SegmentLabelMode::Fit) => "chart value labels overlap",
        (true, SegmentLabelMode::Fit) | (false, SegmentLabelMode::None) => "chart labels overlap",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::charts::cartesian::{CartesianFrameSpec, render_cartesian_frame_with};
    use crate::charts::scene::ChartViewport;
    use crate::charts::tests::{RecordingMeasurer, bundled_latin_fonts, pt, rgb, sample_theme};
    use crate::spec::ValueDomainMode;
    use crate::text::TextShaper;

    #[test]
    fn is_valid_explicit_lim_and_stacked_collision_prefix_cover_all_cases() {
        assert!(is_valid_explicit_lim((0.0, 100.0)));
        assert!(is_valid_explicit_lim((-50.0, 50.0)));
        assert!(!is_valid_explicit_lim((10.0, 10.0)));
        assert!(!is_valid_explicit_lim((20.0, 10.0)));
        assert!(!is_valid_explicit_lim((f64::NAN, 10.0)));
        assert!(!is_valid_explicit_lim((0.0, f64::INFINITY)));
        assert!(!is_valid_explicit_lim((-1.0e308, 1.0e308)));

        assert_eq!(
            stacked_collision_prefix(true, SegmentLabelMode::None),
            "chart total labels overlap"
        );
        assert_eq!(
            stacked_collision_prefix(false, SegmentLabelMode::Fit),
            "chart value labels overlap"
        );
        assert_eq!(
            stacked_collision_prefix(true, SegmentLabelMode::Fit),
            "chart labels overlap"
        );
        assert_eq!(
            stacked_collision_prefix(false, SegmentLabelMode::None),
            "chart labels overlap"
        );
    }

    #[test]
    fn accumulate_stacked_bars_computes_diverging_sums_and_overflow_attribution() {
        let s0 = [10.0, -5.0, -0.0];
        let s1 = [-10.0, -15.0, 0.0];
        let s2 = [25.0, 8.0, 0.0];
        let sums = accumulate_stacked_bars(3, [&s0[..], &s1[..], &s2[..]]).unwrap();
        assert_eq!(sums.pos_sums, vec![35.0, 8.0, 0.0]);
        assert_eq!(sums.neg_sums, vec![-10.0, -20.0, 0.0]);
        assert_eq!(sums.net_totals, vec![25.0, -12.0, 0.0]);
        assert!(sums.net_totals[2].is_sign_positive());
        assert_eq!(
            sums.domain_values(),
            vec![35.0, 8.0, 0.0, -10.0, -20.0, 0.0]
        );

        let pos_a = [1.0, 1.0e308];
        let pos_b = [1.0, 1.0e308];
        assert_eq!(
            accumulate_stacked_bars(2, [&pos_a[..], &pos_b[..]]),
            Err(StackOverflowError {
                series_idx: 1,
                category_idx: 1,
                sign: StackSign::Positive,
            })
        );

        let neg_a = [-1.0e308, 0.0];
        let neg_b = [-1.0e308, 0.0];
        assert_eq!(
            accumulate_stacked_bars(2, [&neg_a[..], &neg_b[..]]),
            Err(StackOverflowError {
                series_idx: 1,
                category_idx: 0,
                sign: StackSign::Negative,
            })
        );
    }

    #[test]
    fn premeasure_segment_labels_preserves_order_skips_zeros_and_defers_invalid_limits() {
        let fonts = bundled_latin_fonts();
        let shaper = TextShaper::new(&fonts);
        let theme = sample_theme();
        let vp = ChartViewport::new(pt(400.0), pt(220.0)).unwrap();
        let resolved_vp = theme.resolve_viewport(vp).unwrap();
        let prepared = vec![
            PreparedBarSeries {
                name: "A".to_owned(),
                values: vec![10.0, 0.0],
                color: rgb(30, 58, 138),
                value_labels: None,
            },
            PreparedBarSeries {
                name: "B".to_owned(),
                values: vec![20.0, -5.0],
                color: rgb(250, 204, 21),
                value_labels: None,
            },
        ];

        // Invalid explicit_lim returns empty without measuring or formatting.
        let measurer_bad = RecordingMeasurer::new(&shaper);
        let bad = premeasure_segment_labels(
            2,
            &prepared,
            None,
            Some((100.0, 50.0)),
            resolved_vp,
            &theme,
            &measurer_bad,
        )
        .unwrap();
        assert!(bad.get(0, 0).is_none());
        assert!(measurer_bad.queries.borrow().is_empty());

        // Valid limits measure in deterministic `(category_idx, series_idx)` order, skipping 0.0.
        let measurer = RecordingMeasurer::new(&shaper);
        let table = premeasure_segment_labels(
            2,
            &prepared,
            None,
            Some((-10.0, 50.0)),
            resolved_vp,
            &theme,
            &measurer,
        )
        .unwrap();
        let recorded: Vec<(String, bool)> = measurer.queries.borrow().clone();
        assert_eq!(
            recorded,
            vec![
                ("10".to_owned(), true),
                ("20".to_owned(), true),
                ("-5".to_owned(), true),
            ]
        );
        assert_eq!(table.get(0, 0).unwrap().text, "10");
        assert_eq!(table.get(0, 1).unwrap().text, "20");
        assert!(table.get(1, 0).is_none());
        assert_eq!(table.get(1, 1).unwrap().text, "-5");
        assert!(table.get(0, 2).is_none());
    }

    #[test]
    fn try_emit_inside_segment_label_checks_orientation_insets_contrast_and_occluders() {
        let fonts = bundled_latin_fonts();
        let shaper = TextShaper::new(&fonts);
        let theme = sample_theme();
        let vp = ChartViewport::new(pt(400.0), pt(220.0)).unwrap();
        let metrics = crate::charts::scene::TextBoxMetrics {
            width: pt(20.0),
            ascent: pt(7.0),
            descent: pt(2.0),
            cap_height: pt(6.0),
        };
        let label_42 = MeasuredMultilineText::from_single_line("42%".to_owned(), metrics);
        let label_60 = MeasuredMultilineText::from_single_line("60%".to_owned(), metrics);

        for orientation in [ChartOrientation::Horizontal, ChartOrientation::Vertical] {
            let frame_spec = CartesianFrameSpec {
                orientation,
                categories: vec!["A".to_owned(), "B".to_owned()],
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
                top_pad: Pt::ZERO,
                bottom_pad: Pt::ZERO,
                right_pad: Pt::ZERO,
                left_pad: Pt::ZERO,
                chrome: crate::charts::CartesianChrome::default(),
            };
            render_cartesian_frame_with(&frame_spec, vp, &theme, &shaper, |ctx| {
                let mut label_boxes = Vec::new();
                let mut label_hosts = Vec::new();
                // Box width = 24pt (margin_x = 2.0pt: fits vertical 1.5pt inset, fails horizontal 3.5pt inset).
                let vis = Aabb::from_ltrb(100.0, 60.0, 124.0, 74.0);
                let emitted = try_emit_inside_segment_label(
                    ctx,
                    InsideSegmentLabel {
                        vis_aabb: vis,
                        seg_obs_idx: 3,
                        seg_color: rgb(30, 58, 138),
                        measured: label_42.clone(),
                        occluders: &[],
                        target: ChartTarget::StackedSegment {
                            category_index: 0,
                            series_index: 0,
                        },
                    },
                    &mut label_boxes,
                    &mut label_hosts,
                )?;
                match orientation {
                    ChartOrientation::Horizontal => {
                        assert!(!emitted, "2pt X margin must fail horizontal 3.5pt inset");
                        assert!(label_boxes.is_empty());
                        assert!(label_hosts.is_empty());
                    }
                    ChartOrientation::Vertical => {
                        assert!(
                            emitted,
                            "2pt X margin and 2.5pt Y margin must fit vertical 1.5pt inset"
                        );
                        assert_eq!(label_boxes.len(), 1);
                        assert_eq!(label_hosts.len(), 1);
                        assert!(matches!(
                            label_hosts[0],
                            PrimaryBarLabelHost::FixedInside {
                                own_rects: BarObstacleSpan { start: 3, end: 4 }
                            }
                        ));
                        let Some(txt) = ctx
                            .unclipped_primitives
                            .last()
                            .and_then(ChartPrimitive::as_text)
                        else {
                            panic!("expected emitted Text primitive");
                        };
                        assert_eq!(txt.color, theme.marker_halo_color);
                        assert_eq!(txt.weight, VALUE_LABEL_WEIGHT);
                        assert!(txt.tnum);
                    }
                }

                // Wide light segment fits both orientations, chooses dark ink, and omits when occluded.
                let wide = Aabb::from_ltrb(100.0, 80.0, 160.0, 100.0);
                let occ = [Aabb::from_ltrb(128.0, 88.0, 132.0, 92.0)];
                let blocked = try_emit_inside_segment_label(
                    ctx,
                    InsideSegmentLabel {
                        vis_aabb: wide,
                        seg_obs_idx: 4,
                        seg_color: rgb(250, 204, 21),
                        measured: label_60.clone(),
                        occluders: &occ,
                        target: ChartTarget::StackedSegment {
                            category_index: 0,
                            series_index: 1,
                        },
                    },
                    &mut label_boxes,
                    &mut label_hosts,
                )?;
                assert!(!blocked, "occluded inside label must omit silently");

                let unblocked = try_emit_inside_segment_label(
                    ctx,
                    InsideSegmentLabel {
                        vis_aabb: wide,
                        seg_obs_idx: 4,
                        seg_color: rgb(250, 204, 21),
                        measured: label_60.clone(),
                        occluders: &[],
                        target: ChartTarget::StackedSegment {
                            category_index: 0,
                            series_index: 1,
                        },
                    },
                    &mut label_boxes,
                    &mut label_hosts,
                )?;
                assert!(unblocked);
                let Some(light_txt) = ctx
                    .unclipped_primitives
                    .last()
                    .and_then(ChartPrimitive::as_text)
                else {
                    panic!("expected emitted Text primitive");
                };
                assert_eq!(light_txt.color, theme.label_color);
                Ok(())
            })
            .unwrap();
        }
    }

    #[test]
    fn single_line_vertical_bar_metrics_match_pre_increment_2_f64_bit_for_bit() {
        use crate::text::{FontMeasurer, MeasuredText, WrappedText};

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

        // 1. Bundled JetBrains Mono at valueSize = 9.5pt: ascent + descent rounds up by 1 ULP in f32
        //    inside `TextBlockMetrics::from_box`, so reading `block.height` causes 1-ULP Pt drift.
        let fonts = bundled_latin_fonts();
        let shaper = TextShaper::new(&fonts);
        let mut jb_theme = sample_theme();
        jb_theme.font_families = vec!["JetBrains Mono".to_owned()];
        jb_theme.typography.regular.value_size = pt(9.5);
        let vp = ChartViewport::new(pt(400.0), pt(220.0)).unwrap();
        let resolved_vp = jb_theme.resolve_viewport(vp).unwrap();
        let label_gap = bar_label_gap_pt(resolved_vp);
        let family_refs: Vec<&str> = jb_theme.font_families.iter().map(String::as_str).collect();
        let style = TextMeasureStyle {
            families: &family_refs,
            size: resolved_vp.typography.value_size,
            weight: VALUE_LABEL_WEIGHT,
            italic: false,
            letter_spacing: Pt::ZERO,
            tnum: true,
        };
        let raw_above = shaper.measure_text("100", &style);
        let raw_below = shaper.measure_text("-20", &style);
        let expect_above_asc =
            f64::from(raw_above.ascent.get()).max(f64::from(raw_above.cap_height.get()));
        let expect_below_cap = f64::from(raw_below.cap_height.get());
        let expect_below_asc = f64::from(raw_below.ascent.get()).max(expect_below_cap);
        let expect_below_desc = f64::from(raw_below.descent.get());
        let expect_below_h = expect_below_cap + expect_below_desc;
        let expect_below_total = expect_below_asc + expect_below_desc;

        let tick_len = 3.0_f64;
        let pads = premeasure_vertical_bar_labels(
            &VerticalPremeasureArgs {
                y_lim: Some((-20.0, 100.0)),
                auto_domain_values: &[],
                mark_domain_values: &[],
                capacity: 2,
                resolved_vp,
                theme: &jb_theme,
                fonts: &shaper,
                bottom_tick_mark_len: tick_len,
                anchor_pad_pt: 0.0,
                has_multiline_overrides: false,
            },
            |_| {
                [
                    Ok(PremeasureLabelEntry {
                        label: ResolvedChartLabelText::plain("100".to_owned()),
                        anchor_val: 100.0,
                        placement: VerticalLabelPlacement::Above,
                        weight: VALUE_LABEL_WEIGHT,
                    }),
                    Ok(PremeasureLabelEntry {
                        label: ResolvedChartLabelText::plain("-20".to_owned()),
                        anchor_val: -20.0,
                        placement: VerticalLabelPlacement::Below,
                        weight: VALUE_LABEL_WEIGHT,
                    }),
                ]
            },
        )
        .unwrap();

        let expected_top_pad =
            pt_non_neg_from_f64("top_pad", label_gap + expect_above_asc).unwrap();
        let expected_bottom_pad =
            pt_non_neg_from_f64("bottom_pad", tick_len + label_gap + expect_below_total).unwrap();
        assert_eq!(
            pads.top_pad.get().to_bits(),
            expected_top_pad.get().to_bits(),
            "JetBrains Mono 9.5pt top_pad drifted from pre-Increment-2 f64 arithmetic"
        );
        assert_eq!(
            pads.bottom_pad.get().to_bits(),
            expected_bottom_pad.get().to_bits(),
            "JetBrains Mono 9.5pt bottom_pad drifted from pre-Increment-2 f64 arithmetic"
        );
        let VerticalLabelDemandState::Explicit(demands) = &pads.demand_state else {
            panic!("expected Explicit demands");
        };
        assert_eq!(
            demands[0].extent.to_bits(),
            (label_gap + expect_above_asc).to_bits(),
            "JetBrains Mono 9.5pt Above demand extent drifted from pre-Increment-2 f64"
        );
        assert_eq!(
            demands[1].extent.to_bits(),
            (label_gap + expect_below_h).to_bits(),
            "JetBrains Mono 9.5pt Below demand extent drifted from pre-Increment-2 f64"
        );
        assert_eq!(
            demands[1].below_tick_shifted_extent.to_bits(),
            (tick_len + label_gap + expect_below_total).to_bits(),
            "JetBrains Mono 9.5pt Below tick-shifted extent drifted from pre-Increment-2 f64"
        );

        // 2. Exact JetBrains Mono 9.5pt metrics + cap_height > ascent via synthetic FontMeasurer
        //    covering both `premeasure_vertical_bar_labels` and `compute_vertical_bar_label_geometry`.
        for (ascent_f32, descent_f32, cap_f32) in
            [(9.69_f32, 2.85_f32, 6.935_f32), (6.0_f32, 2.0_f32, 7.5_f32)]
        {
            let measurer = FixedMetricsMeasurer {
                width: pt(20.0),
                ascent: pt(ascent_f32),
                descent: pt(descent_f32),
                cap_height: pt(cap_f32),
            };
            let cap_h = f64::from(cap_f32);
            let asc = f64::from(ascent_f32).max(cap_h);
            let desc = f64::from(descent_f32);
            let pre_below_h = cap_h + desc;
            let pre_total_h = asc + desc;

            let syn_pads = premeasure_vertical_bar_labels(
                &VerticalPremeasureArgs {
                    y_lim: Some((-10.0, 100.0)),
                    auto_domain_values: &[],
                    mark_domain_values: &[],
                    capacity: 2,
                    resolved_vp,
                    theme: &jb_theme,
                    fonts: &measurer,
                    bottom_tick_mark_len: 0.0,
                    anchor_pad_pt: 0.0,
                    has_multiline_overrides: false,
                },
                |_| {
                    [
                        Ok(PremeasureLabelEntry {
                            label: ResolvedChartLabelText::plain("100".to_owned()),
                            anchor_val: 100.0,
                            placement: VerticalLabelPlacement::Above,
                            weight: VALUE_LABEL_WEIGHT,
                        }),
                        Ok(PremeasureLabelEntry {
                            label: ResolvedChartLabelText::plain("-10".to_owned()),
                            anchor_val: -10.0,
                            placement: VerticalLabelPlacement::Below,
                            weight: VALUE_LABEL_WEIGHT,
                        }),
                    ]
                },
            )
            .unwrap();
            let VerticalLabelDemandState::Explicit(syn_demands) = &syn_pads.demand_state else {
                panic!("expected Explicit demands");
            };
            assert_eq!(syn_demands[0].extent.to_bits(), (label_gap + asc).to_bits());
            assert_eq!(
                syn_demands[1].extent.to_bits(),
                (label_gap + pre_below_h).to_bits()
            );
            assert_eq!(
                syn_pads.bottom_pad.get().to_bits(),
                pt_non_neg_from_f64("bottom_pad", label_gap + pre_below_h)
                    .unwrap()
                    .get()
                    .to_bits()
            );

            // Verify `compute_vertical_bar_label_geometry` threshold (`raw_y + cap_h + desc > plot_bottom`)
            // matches pre-Increment-2 f64 arithmetic with zero f32 round-trip drift.
            let frame_spec = CartesianFrameSpec {
                orientation: ChartOrientation::Vertical,
                categories: vec!["A".to_owned(), "B".to_owned()],
                domain_values: vec![-100.0, 0.0],
                extra_domain_values: Vec::new(),
                domain_mode: ValueDomainMode::ZeroAnchored,
                explicit_lim: Some((-100.0, 0.0)),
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
                top_pad: Pt::ZERO,
                bottom_pad: Pt::ZERO,
                right_pad: Pt::ZERO,
                left_pad: Pt::ZERO,
                chrome: crate::charts::CartesianChrome {
                    tick_marks: crate::spec::ChartVisibility::Visible,
                    ..crate::charts::CartesianChrome::default()
                },
            };
            let single_block = TextBlockMetrics::from_box(crate::charts::scene::TextBoxMetrics {
                width: pt(20.0),
                ascent: pt(ascent_f32),
                descent: pt(descent_f32),
                cap_height: pt(cap_f32),
            });
            assert_eq!(
                single_block.total_height_f64().to_bits(),
                pre_total_h.to_bits()
            );
            render_cartesian_frame_with(&frame_spec, vp, &jb_theme, &measurer, |ctx| {
                // Choose an anchor value whose `raw_y + pre_below_h` sits strictly below `plot_bottom`
                // while `raw_y + (f64::from(block.height.get()) - above_cap)` would cross `plot_bottom`
                // if `block.height` rounded up by 1 ULP!
                let plot_bottom =
                    f64::from(ctx.plot_box.y().get()) + f64::from(ctx.plot_box.height().get());
                let plot_top = f64::from(ctx.plot_box.y().get());
                let target_anchor_y = (plot_bottom - label_gap - pre_below_h).next_down();
                let frac = (target_anchor_y - plot_top) / (plot_bottom - plot_top);
                let anchor_val = -100.0 * frac;
                let mapped_y = f64::from(ctx.value_scale.map(anchor_val)?.get());
                let raw_y = mapped_y + label_gap;
                let pre_shifted = raw_y + pre_below_h > plot_bottom;
                let expected_y = if pre_shifted {
                    raw_y.max(
                        plot_bottom
                            + ctx.bottom_tick_mark_len
                            + label_gap
                            + (asc - cap_h).max(0.0),
                    )
                } else {
                    raw_y
                };
                let (pos, _, _) = compute_vertical_bar_label_geometry(
                    ctx,
                    ctx.category_scale.center(0).unwrap(),
                    anchor_val,
                    VerticalLabelPlacement::Below,
                    single_block,
                    0.0,
                    "value_label.y",
                )?;
                assert_eq!(
                    pos.y.get().to_bits(),
                    pt_from_f64("value_label.y", expected_y)?.get().to_bits(),
                    "compute_vertical_bar_label_geometry Below threshold drifted from pre-Increment-2 f64"
                );
                Ok(())
            })
            .unwrap();
        }
    }
}
