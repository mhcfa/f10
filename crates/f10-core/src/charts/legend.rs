//! Shared chart legend layout/emission, viewport density spacing, and `plotBox` clamping helpers.

use std::num::NonZeroUsize;

use crate::charts::multi_scenario_lines::series::emphasis_legend_marker_radius_pt;
use crate::charts::scales::{normalize_f64_zero, validate_chart_text};
use crate::charts::scene::{
    ChartError, ChartExternalLegendLoc, ChartLegendStats, ChartMarkerShape, ChartPrimitive,
    ChartStroke, ChartText, ChartTextAnchor, ChartTextBaseline, ChartViewport, TextBoxMetrics,
    chart_text_aabb, marker_optical_half_extent, marker_primitive, marker_primitive_opt_fill,
    point_from_f64, pt_from_f64, pt_non_neg_from_f64,
};
use crate::charts::theme::{ChartTheme, ResolvedChartViewport};
use crate::geometry::{Pt, Rect, format_pt, format_pt_f64};
use crate::spec::{Rgba, SeriesEmphasis, StrokeStyle};
use crate::text::{FontMeasurer, MeasuredText, MissingGlyph, TextMeasureStyle};

pub(crate) const LEGEND_WEIGHT: u16 = 400;

pub(crate) const SWATCH_BOX_SIZE_PT: f64 = 8.0;
const SWATCH_BOX_RADIUS_PT: f64 = 1.0;
const SWATCH_BAND_WIDTH_PT: f64 = 12.0;
const SWATCH_BAND_HEIGHT_PT: f64 = 6.0;
const SWATCH_BAND_BORDER_WIDTH_PT: f64 = 0.7;
const SWATCH_LINE_WIDTH_PT: f64 = 16.0;
pub(crate) const MAX_LEGEND_SWATCH_STROKE: Pt = Pt::from_positive_const(3.0);
const SWATCH_LINE_HALO_STROKE_PT: f64 = 0.75;
const SWATCH_MARKER_RADIUS_PT: f64 = 3.0;
const SWATCH_MARKER_STROKE_PT: f64 = 0.75;
pub(crate) const SWATCH_LABEL_GAP_PT: f64 = 5.0;

/// Stroke width and marker sizing policy for `LegendSwatch::Line`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LegendLineStroke {
    /// Series line swatch deriving width from `theme.line_widths.regular.for_emphasis(emphasis)`
    /// (capped at `MAX_LEGEND_SWATCH_STROKE`) and emphasis-scaled marker radius.
    Emphasis(SeriesEmphasis),
    /// Fixed-width mark or stem swatch matching a non-series plotted stroke width (capped at
    /// `MAX_LEGEND_SWATCH_STROKE`) and invariant to `theme.line_widths`.
    Fixed(Pt),
}

/// Swatch symbol rendered alongside a `LegendEntry`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LegendSwatch {
    Box,
    Band {
        stroke: Option<Rgba>,
    },
    Line {
        style: StrokeStyle,
        marker: Option<ChartMarkerShape>,
        stroke: LegendLineStroke,
    },
    Marker {
        shape: ChartMarkerShape,
        stroke: Option<Rgba>,
    },
}

/// Single legend item rendered in external or corner-card legends.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LegendEntry {
    pub label: String,
    pub color: Rgba,
    pub swatch: LegendSwatch,
}

/// Viewport density classification controlling outer padding and legend spacing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ViewportDensity {
    Regular,
    Compact,
}

impl ViewportDensity {
    pub(crate) const fn from_resolved(resolved: ResolvedChartViewport) -> Self {
        if resolved.is_compact {
            Self::Compact
        } else {
            Self::Regular
        }
    }
}

/// Density-scaled outer padding, tick/axis-label gaps, tick mark lengths, and legend grid metrics.
#[derive(Debug, Clone, Copy)]
pub(crate) struct FrameSpacing {
    pub(crate) pad_outer: f64,
    pub(crate) tick_gap: f64,
    pub(crate) tick_mark_len: f64,
    pub(crate) minor_tick_mark_len: f64,
    pub(crate) axis_label_gap: f64,
    pub(crate) legend_gap: f64,
    pub(crate) legend_col_gap: f64,
    pub(crate) legend_row_gap: f64,
    pub(crate) legend_card_pad_x: f64,
    pub(crate) legend_card_pad_y: f64,
    pub(crate) legend_card_inset: f64,
}

impl FrameSpacing {
    pub(crate) const fn for_density(density: ViewportDensity) -> Self {
        match density {
            ViewportDensity::Compact => Self {
                pad_outer: 4.0,
                tick_gap: 4.0,
                tick_mark_len: 2.5,
                minor_tick_mark_len: 1.5,
                axis_label_gap: 4.0,
                legend_gap: 6.0,
                legend_col_gap: 9.0,
                legend_row_gap: 3.0,
                legend_card_pad_x: 6.0,
                legend_card_pad_y: 4.0,
                legend_card_inset: 4.0,
            },
            ViewportDensity::Regular => Self {
                pad_outer: 6.0,
                tick_gap: 6.0,
                tick_mark_len: 3.5,
                minor_tick_mark_len: 2.0,
                axis_label_gap: 6.0,
                legend_gap: 8.0,
                legend_col_gap: 12.0,
                legend_row_gap: 4.0,
                legend_card_pad_x: 7.0,
                legend_card_pad_y: 5.0,
                legend_card_inset: 6.0,
            },
        }
    }
}

/// Returns the outer viewport margin (`pad_outer`) used by chart frame solvers.
pub(crate) const fn frame_outer_pad_pt(resolved: ResolvedChartViewport) -> f64 {
    FrameSpacing::for_density(ViewportDensity::from_resolved(resolved)).pad_outer
}

/// Resolved outer margins reserved around `plotBox` inside the chart viewport.
#[derive(Debug, Clone, Copy)]
pub(crate) struct FrameMargins {
    pub(crate) left: f64,
    pub(crate) right: f64,
    pub(crate) top: f64,
    pub(crate) bottom: f64,
}

/// Solves a clamped `plotBox` against `theme.min_plot_size`, returning `(plot_box, raw_w, raw_h, too_small)`.
pub(crate) fn clamp_plot_box(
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

/// Formats the canonical `CHART_TOO_SMALL` diagnostic message for a plot box below `theme.min_plot_size`.
pub(crate) fn format_chart_too_small_message(
    plot_box: Rect,
    raw_plot_width: f64,
    raw_plot_height: f64,
    theme: &ChartTheme,
) -> String {
    let actual_w =
        format_too_small_axis(plot_box.width(), raw_plot_width, theme.min_plot_size.width);
    let actual_h = format_too_small_axis(
        plot_box.height(),
        raw_plot_height,
        theme.min_plot_size.height,
    );
    format!(
        "plot area {actual_w}x{actual_h}pt below minimum {}x{}pt",
        format_pt(theme.min_plot_size.width),
        format_pt(theme.min_plot_size.height),
    )
}

/// Formats an axis dimension for `CHART_TOO_SMALL` so values strictly below `min_pt` never round up to `min_pt`.
pub(crate) fn format_too_small_axis(clamped: Pt, raw: f64, min_pt: Pt) -> String {
    let min_f64 = f64::from(min_pt.get());
    if raw >= min_f64 {
        return format_pt(clamped);
    }
    let actual = raw.max(0.0);
    let floored_tenths = (actual * 10.0).floor();
    let min_tenths = (min_f64 * 10.0).round();
    if !floored_tenths.is_finite() || !min_tenths.is_finite() {
        return format_pt_f64(actual.floor());
    }
    let adjusted_tenths = if floored_tenths >= min_tenths {
        (min_tenths - 1.0).max(0.0)
    } else {
        floored_tenths
    };
    format_pt_f64(adjusted_tenths / 10.0)
}

/// Computes the vertical line height for a single measured chart label.
pub(crate) fn measured_line_height(measured: &MeasuredText, font_size: Pt) -> f64 {
    let ascent_descent = f64::from(measured.ascent.get()) + f64::from(measured.descent.get());
    let cap = f64::from(measured.cap_height.get());
    ascent_descent.max(cap).max(f64::from(font_size.get()))
}

/// Placed external legend item bounding `Rect` paired with its owned label text for collision diagnostics.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ExternalLegendBox {
    pub(crate) rect: Rect,
    pub(crate) label: String,
}

/// Solved multi-column legend grid geometry.
#[derive(Debug, Clone)]
pub(crate) struct LegendGridLayout {
    pub(crate) cols: usize,
    pub(crate) rows: NonZeroUsize,
    pub(crate) col_widths: Vec<f64>,
    pub(crate) row_height: f64,
    pub(crate) total_width: f64,
    pub(crate) total_height: f64,
}

/// Column selection strategy for `measure_legend_grid_with_mode`.
#[derive(Debug, Clone, Copy)]
pub(crate) enum LegendGridMode {
    /// Fit as many columns as possible within `avail_width` (unless `explicit_ncol` is given).
    AutoWrap { avail_width: f64 },
    /// Use `explicit_ncol` when provided, otherwise `default_cols` clamped to entry count.
    FixedColumns { default_cols: usize },
}

/// Validates that every legend entry label is free of control characters and non-blank.
pub(crate) fn validate_legend_entries(entries: &[LegendEntry]) -> Result<(), ChartError> {
    for (idx, entry) in entries.iter().enumerate() {
        validate_chart_text(
            "legend_entries",
            &format!("legend_entries[{idx}].label"),
            &entry.label,
        )?;
    }
    Ok(())
}

/// Returns the visual swatch width in `pt` for `swatch`.
pub(crate) fn swatch_width(swatch: LegendSwatch) -> f64 {
    match swatch {
        LegendSwatch::Box | LegendSwatch::Marker { .. } => SWATCH_BOX_SIZE_PT,
        LegendSwatch::Band { .. } => SWATCH_BAND_WIDTH_PT,
        LegendSwatch::Line { .. } => SWATCH_LINE_WIDTH_PT,
    }
}

/// Measures all legend entries using `fonts` and lays out the legend grid per `mode`.
pub(crate) fn measure_legend_grid_with_mode(
    entries: &[LegendEntry],
    mode: LegendGridMode,
    explicit_ncol: Option<NonZeroUsize>,
    spacing: FrameSpacing,
    legend_style: &TextMeasureStyle<'_>,
    fonts: &dyn FontMeasurer,
    missing_glyphs: &mut Vec<MissingGlyph>,
) -> (LegendGridLayout, Vec<TextBoxMetrics>) {
    let mut entry_widths = Vec::with_capacity(entries.len());
    let mut label_metrics = Vec::with_capacity(entries.len());
    let mut row_h = SWATCH_BOX_SIZE_PT.max(f64::from(legend_style.size.get()) * 1.2);
    for entry in entries {
        let measured = fonts.measure_text(&entry.label, legend_style);
        label_metrics.push(TextBoxMetrics::from_measured(&measured));
        let w = swatch_width(entry.swatch) + SWATCH_LABEL_GAP_PT + f64::from(measured.width.get());
        let h = measured_line_height(&measured, legend_style.size);
        entry_widths.push(w);
        row_h = row_h.max(h);
        missing_glyphs.extend(measured.missing_glyphs);
    }

    let grid = match mode {
        LegendGridMode::AutoWrap { avail_width } => {
            layout_external_legend_grid(&entry_widths, explicit_ncol, avail_width, row_h, spacing)
        }
        LegendGridMode::FixedColumns { default_cols } => {
            let cols = explicit_ncol
                .map_or(default_cols, NonZeroUsize::get)
                .min(entry_widths.len().max(1));
            build_legend_grid(&entry_widths, cols, row_h, spacing)
        }
    };
    (grid, label_metrics)
}

/// Lays out an external horizontal legend grid wrapping to stay within `avail_width` when `explicit_ncol` is omitted.
pub(crate) fn layout_external_legend_grid(
    entry_widths: &[f64],
    explicit_ncol: Option<NonZeroUsize>,
    avail_width: f64,
    row_height: f64,
    spacing: FrameSpacing,
) -> LegendGridLayout {
    let count = entry_widths.len();
    if let Some(ncol) = explicit_ncol {
        return build_legend_grid(entry_widths, ncol.get().min(count), row_height, spacing);
    }

    let single_row = build_legend_grid(entry_widths, count, row_height, spacing);
    if single_row.total_width <= avail_width || count <= 1 {
        return single_row;
    }

    for cols in (1..count).rev() {
        let candidate = build_legend_grid(entry_widths, cols, row_height, spacing);
        if candidate.total_width <= avail_width {
            return candidate;
        }
    }

    build_legend_grid(entry_widths, 1, row_height, spacing)
}

/// Builds a `LegendGridLayout` with exact column widths and total dimensions for `cols` columns.
pub(crate) fn build_legend_grid(
    entry_widths: &[f64],
    cols: usize,
    row_height: f64,
    spacing: FrameSpacing,
) -> LegendGridLayout {
    let cols = cols.max(1).min(entry_widths.len().max(1));
    let row_count = entry_widths.len().div_ceil(cols);
    let rows = NonZeroUsize::new(row_count).unwrap_or(NonZeroUsize::MIN);
    let mut col_widths = vec![0.0_f64; cols];
    for (idx, &w) in entry_widths.iter().enumerate() {
        let col = idx % cols;
        if let Some(slot) = col_widths.get_mut(col) {
            *slot = slot.max(w);
        }
    }
    let cols_sum: f64 = col_widths.iter().sum();
    let total_width = cols_sum + ((cols.saturating_sub(1)) as f64) * spacing.legend_col_gap;
    let total_height = (row_count as f64) * row_height
        + ((row_count.saturating_sub(1)) as f64) * spacing.legend_row_gap;

    LegendGridLayout {
        cols,
        rows,
        col_widths,
        row_height,
        total_width,
        total_height,
    }
}

/// Inputs for measuring a visible external edge legend.
pub(crate) struct ExternalEdgeLegendSpec {
    pub(crate) loc: ChartExternalLegendLoc,
    pub(crate) entries: Vec<LegendEntry>,
    pub(crate) explicit_ncol: Option<NonZeroUsize>,
}

/// Measured external edge legend with solved grid geometry and shared margin/origin/emit helpers.
pub(crate) struct ExternalEdgeLegend {
    pub(crate) loc: ChartExternalLegendLoc,
    pub(crate) entries: Vec<LegendEntry>,
    pub(crate) grid: LegendGridLayout,
    pub(crate) label_metrics: Vec<TextBoxMetrics>,
}

impl ExternalEdgeLegend {
    /// Returns validated `ChartLegendStats::External` for this laid-out external edge legend.
    pub(crate) const fn stats(&self) -> ChartLegendStats {
        ChartLegendStats::External {
            loc: self.loc,
            rows: self.grid.rows,
        }
    }

    /// Measures `spec.entries` with `AutoWrap` on `Top`/`Bottom` and `FixedColumns { default_cols: 1 }`
    /// on `Right`, appending any `MissingGlyph`s before `CHART_TOO_SMALL` checks.
    pub(crate) fn measure(
        spec: ExternalEdgeLegendSpec,
        viewport: ChartViewport,
        spacing: FrameSpacing,
        legend_style: &TextMeasureStyle<'_>,
        fonts: &dyn FontMeasurer,
        missing_glyphs: &mut Vec<MissingGlyph>,
    ) -> Self {
        let vw = f64::from(viewport.width().get());
        let mode = match spec.loc {
            ChartExternalLegendLoc::Top | ChartExternalLegendLoc::Bottom => {
                LegendGridMode::AutoWrap {
                    avail_width: (vw - 2.0 * spacing.pad_outer).max(0.0),
                }
            }
            ChartExternalLegendLoc::Right => LegendGridMode::FixedColumns { default_cols: 1 },
        };
        let (grid, label_metrics) = measure_legend_grid_with_mode(
            &spec.entries,
            mode,
            spec.explicit_ncol,
            spacing,
            legend_style,
            fonts,
            missing_glyphs,
        );
        Self {
            loc: spec.loc,
            entries: spec.entries,
            grid,
            label_metrics,
        }
    }

    /// Computes outer `FrameMargins` reserving space for an optional external edge legend.
    pub(crate) fn frame_margins(legend: Option<&Self>, spacing: FrameSpacing) -> FrameMargins {
        match legend {
            Some(legend) => match legend.loc {
                ChartExternalLegendLoc::Top => FrameMargins {
                    left: spacing.pad_outer,
                    right: spacing.pad_outer,
                    top: spacing.pad_outer + legend.grid.total_height + spacing.legend_gap,
                    bottom: spacing.pad_outer,
                },
                ChartExternalLegendLoc::Bottom => FrameMargins {
                    left: spacing.pad_outer,
                    right: spacing.pad_outer,
                    top: spacing.pad_outer,
                    bottom: spacing.pad_outer + spacing.legend_gap + legend.grid.total_height,
                },
                ChartExternalLegendLoc::Right => FrameMargins {
                    left: spacing.pad_outer,
                    right: spacing.pad_outer + legend.grid.total_width + spacing.legend_gap,
                    top: spacing.pad_outer,
                    bottom: spacing.pad_outer,
                },
            },
            None => FrameMargins {
                left: spacing.pad_outer,
                right: spacing.pad_outer,
                top: spacing.pad_outer,
                bottom: spacing.pad_outer,
            },
        }
    }

    /// Returns a `CHART_TOO_SMALL` diagnostic message when a `Right` legend exceeds available height.
    pub(crate) fn right_too_tall_message(
        &self,
        viewport: ChartViewport,
        spacing: FrameSpacing,
    ) -> Option<String> {
        match self.loc {
            ChartExternalLegendLoc::Right => {
                let vh = f64::from(viewport.height().get());
                let avail_h = (vh - 2.0 * spacing.pad_outer).max(0.0);
                if self.grid.total_height > avail_h {
                    Some(format!(
                        "right legend height {}pt exceeds available viewport height {}pt",
                        format_pt_f64(self.grid.total_height),
                        format_pt_f64(avail_h),
                    ))
                } else {
                    None
                }
            }
            ChartExternalLegendLoc::Top | ChartExternalLegendLoc::Bottom => None,
        }
    }

    /// Computes the top-left `(origin_x, origin_y)` for emitting this legend inside `viewport`.
    pub(crate) fn origin(&self, viewport: ChartViewport, spacing: FrameSpacing) -> (f64, f64) {
        let vw = f64::from(viewport.width().get());
        let vh = f64::from(viewport.height().get());
        match self.loc {
            ChartExternalLegendLoc::Top => (
                (0.5 * (vw - self.grid.total_width)).max(spacing.pad_outer),
                spacing.pad_outer,
            ),
            ChartExternalLegendLoc::Bottom => (
                (0.5 * (vw - self.grid.total_width)).max(spacing.pad_outer),
                (vh - spacing.pad_outer - self.grid.total_height).max(0.0),
            ),
            ChartExternalLegendLoc::Right => (
                (vw - spacing.pad_outer - self.grid.total_width).max(0.0),
                (0.5 * (vh - self.grid.total_height)).max(spacing.pad_outer),
            ),
        }
    }

    /// Emits this external edge legend into `primitives` and optionally collects per-entry boxes.
    pub(crate) fn emit(
        &self,
        primitives: &mut Vec<ChartPrimitive>,
        collect_boxes: Option<&mut Vec<ExternalLegendBox>>,
        viewport: ChartViewport,
        legend_size: Pt,
        spacing: FrameSpacing,
        theme: &ChartTheme,
    ) -> Result<(), ChartError> {
        let (origin_x, origin_y) = self.origin(viewport, spacing);
        emit_legend_grid_at(
            primitives,
            collect_boxes,
            &LegendGridEmitEnv {
                entries: &self.entries,
                grid: &self.grid,
                label_metrics: &self.label_metrics,
                origin_x,
                origin_y,
                legend_size,
                spacing,
                theme,
            },
        )
    }
}

/// Environment for emitting a laid-out `LegendGridLayout` at an explicit top-left `(origin_x, origin_y)`.
pub(crate) struct LegendGridEmitEnv<'a> {
    pub(crate) entries: &'a [LegendEntry],
    pub(crate) grid: &'a LegendGridLayout,
    pub(crate) label_metrics: &'a [TextBoxMetrics],
    pub(crate) origin_x: f64,
    pub(crate) origin_y: f64,
    pub(crate) legend_size: Pt,
    pub(crate) spacing: FrameSpacing,
    pub(crate) theme: &'a ChartTheme,
}

/// Emits legend swatches and labels at `(env.origin_x, env.origin_y)`, optionally recording
/// per-entry bounding boxes with owned labels into `collect_boxes`.
pub(crate) fn emit_legend_grid_at(
    primitives: &mut Vec<ChartPrimitive>,
    mut collect_boxes: Option<&mut Vec<ExternalLegendBox>>,
    env: &LegendGridEmitEnv<'_>,
) -> Result<(), ChartError> {
    let mut col_offsets = Vec::with_capacity(env.grid.cols);
    let mut cursor_x = 0.0_f64;
    for (col_idx, &col_w) in env.grid.col_widths.iter().enumerate() {
        col_offsets.push(cursor_x);
        cursor_x += col_w;
        if col_idx + 1 < env.grid.cols {
            cursor_x += env.spacing.legend_col_gap;
        }
    }

    for (idx, entry) in env.entries.iter().enumerate() {
        let row = idx / env.grid.cols;
        let col = idx % env.grid.cols;
        let col_offset = col_offsets.get(col).copied().unwrap_or(0.0);
        let entry_x = env.origin_x + col_offset;
        let row_top =
            env.origin_y + (row as f64) * (env.grid.row_height + env.spacing.legend_row_gap);
        let center_y = row_top + 0.5 * env.grid.row_height;

        let [sw_l, sw_t, sw_r, sw_b] =
            emit_legend_swatch(primitives, entry, entry_x, center_y, env.theme)?;

        let label_x = entry_x + swatch_width(entry.swatch) + SWATCH_LABEL_GAP_PT;
        let label_pos = point_from_f64("legend.label", label_x, center_y)?;
        if let Some(boxes) = collect_boxes.as_deref_mut() {
            let (mut l, mut t, mut r, mut b) = (sw_l, sw_t, sw_r, sw_b);
            if let Some(&metric) = env.label_metrics.get(idx) {
                let text_box = chart_text_aabb(
                    label_pos,
                    ChartTextAnchor::Start,
                    ChartTextBaseline::CapCenter,
                    metric,
                )?;
                let tl = f64::from(text_box.x().get());
                let tt = f64::from(text_box.y().get());
                let tr = tl + f64::from(text_box.width().get());
                let tb = tt + f64::from(text_box.height().get());
                l = l.min(tl);
                t = t.min(tt);
                r = r.max(tr);
                b = b.max(tb);
            }
            let rect = Rect::new(
                pt_from_f64("external_legend.x", l)?,
                pt_from_f64("external_legend.y", t)?,
                pt_non_neg_from_f64("external_legend.width", (r - l).max(0.0))?,
                pt_non_neg_from_f64("external_legend.height", (b - t).max(0.0))?,
            )?;
            boxes.push(ExternalLegendBox {
                rect,
                label: entry.label.clone(),
            });
        }

        primitives.push(ChartPrimitive::Text(ChartText {
            content: entry.label.clone(),
            position: label_pos,
            anchor: ChartTextAnchor::Start,
            baseline: ChartTextBaseline::CapCenter,
            size: env.legend_size,
            weight: LEGEND_WEIGHT,
            italic: false,
            tnum: false,
            color: env.theme.label_color,
            #[cfg(any(feature = "raster", test))]
            numeric: None,
        }));
    }

    Ok(())
}

fn emit_legend_swatch(
    primitives: &mut Vec<ChartPrimitive>,
    entry: &LegendEntry,
    x: f64,
    center_y: f64,
    theme: &ChartTheme,
) -> Result<[f64; 4], ChartError> {
    match entry.swatch {
        LegendSwatch::Box => {
            let half = 0.5 * SWATCH_BOX_SIZE_PT;
            let rect = Rect::new(
                pt_from_f64("swatch.x", x)?,
                pt_from_f64("swatch.y", center_y - half)?,
                pt_non_neg_from_f64("swatch.width", SWATCH_BOX_SIZE_PT)?,
                pt_non_neg_from_f64("swatch.height", SWATCH_BOX_SIZE_PT)?,
            )?;
            primitives.push(ChartPrimitive::Rect {
                rect,
                radius: pt_non_neg_from_f64("swatch.radius", SWATCH_BOX_RADIUS_PT)?,
                fill: Some(entry.color),
                stroke: None,
            });
            Ok([x, center_y - half, x + SWATCH_BOX_SIZE_PT, center_y + half])
        }
        LegendSwatch::Band { stroke } => {
            let half = 0.5 * SWATCH_BAND_HEIGHT_PT;
            let rect = Rect::new(
                pt_from_f64("swatch.x", x)?,
                pt_from_f64("swatch.y", center_y - half)?,
                pt_non_neg_from_f64("swatch.width", SWATCH_BAND_WIDTH_PT)?,
                pt_non_neg_from_f64("swatch.height", SWATCH_BAND_HEIGHT_PT)?,
            )?;
            let chart_stroke = match stroke {
                Some(color) => Some(ChartStroke {
                    color,
                    width: pt_non_neg_from_f64(
                        "swatch.band_border_width",
                        SWATCH_BAND_BORDER_WIDTH_PT,
                    )?,
                    style: StrokeStyle::Solid,
                }),
                None => None,
            };
            let fill = (entry.color.a > 0).then_some(entry.color);
            primitives.push(ChartPrimitive::Rect {
                rect,
                radius: pt_non_neg_from_f64("swatch.radius", SWATCH_BOX_RADIUS_PT)?,
                fill,
                stroke: chart_stroke,
            });
            let half_stroke = if stroke.is_some() {
                0.5 * SWATCH_BAND_BORDER_WIDTH_PT
            } else {
                0.0
            };
            let half_h = half + half_stroke;
            Ok([
                x - half_stroke,
                center_y - half_h,
                x + SWATCH_BAND_WIDTH_PT + half_stroke,
                center_y + half_h,
            ])
        }
        LegendSwatch::Line {
            style,
            marker,
            stroke,
        } => {
            let (raw_stroke_w, marker_r) = match stroke {
                LegendLineStroke::Emphasis(emphasis) => (
                    theme.line_widths.regular.for_emphasis(emphasis),
                    emphasis_legend_marker_radius_pt(emphasis),
                ),
                LegendLineStroke::Fixed(width) => (
                    width,
                    emphasis_legend_marker_radius_pt(SeriesEmphasis::Secondary),
                ),
            };
            let stroke_w_pt = raw_stroke_w.min(MAX_LEGEND_SWATCH_STROKE);
            let stroke_w = f64::from(stroke_w_pt.get());
            primitives.push(ChartPrimitive::Line {
                start: point_from_f64("swatch.start", x, center_y)?,
                end: point_from_f64("swatch.end", x + SWATCH_LINE_WIDTH_PT, center_y)?,
                stroke: ChartStroke {
                    color: entry.color,
                    width: stroke_w_pt,
                    style,
                },
            });
            let half_h = if let Some(shape) = marker {
                let halo = ChartStroke {
                    color: theme.marker_halo_color,
                    width: pt_non_neg_from_f64("swatch.halo_width", SWATCH_LINE_HALO_STROKE_PT)?,
                    style: StrokeStyle::Solid,
                };
                primitives.push(marker_primitive(
                    shape,
                    point_from_f64("swatch.marker", x + 0.5 * SWATCH_LINE_WIDTH_PT, center_y)?,
                    pt_non_neg_from_f64("swatch.marker_radius", marker_r)?,
                    entry.color,
                    Some(halo),
                )?);
                (marker_optical_half_extent(shape, marker_r) + 0.5 * SWATCH_LINE_HALO_STROKE_PT)
                    .max(0.5 * stroke_w)
            } else {
                0.5 * stroke_w
            };
            Ok([
                x,
                center_y - half_h,
                x + SWATCH_LINE_WIDTH_PT,
                center_y + half_h,
            ])
        }
        LegendSwatch::Marker { shape, stroke } => {
            let chart_stroke = match stroke {
                Some(color) => Some(ChartStroke {
                    color,
                    width: pt_non_neg_from_f64(
                        "swatch.marker_stroke_width",
                        SWATCH_MARKER_STROKE_PT,
                    )?,
                    style: StrokeStyle::Solid,
                }),
                None => None,
            };
            let fill = (entry.color.a > 0).then_some(entry.color);
            primitives.push(marker_primitive_opt_fill(
                shape,
                point_from_f64("swatch.marker", x + 0.5 * SWATCH_BOX_SIZE_PT, center_y)?,
                pt_non_neg_from_f64("swatch.marker_radius", SWATCH_MARKER_RADIUS_PT)?,
                fill,
                chart_stroke,
            )?);
            let half_h = marker_optical_half_extent(shape, SWATCH_MARKER_RADIUS_PT)
                + if stroke.is_some() {
                    0.5 * SWATCH_MARKER_STROKE_PT
                } else {
                    0.0
                };
            Ok([
                x,
                center_y - half_h,
                x + SWATCH_BOX_SIZE_PT,
                center_y + half_h,
            ])
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::charts::tests::{rgb, sample_theme};
    use crate::spec::Rgba;

    #[test]
    fn polish_band_swatch_bounds_include_horizontal_half_stroke() {
        let theme = sample_theme();
        let base = rgb(16, 120, 180);
        let fill = Rgba {
            r: 16,
            g: 120,
            b: 180,
            a: 77,
        };
        let mut prims = Vec::new();
        let stroked = emit_legend_swatch(
            &mut prims,
            &LegendEntry {
                label: "Stroked".to_owned(),
                color: fill,
                swatch: LegendSwatch::Band { stroke: Some(base) },
            },
            10.0,
            20.0,
            &theme,
        )
        .unwrap();
        let unstroked = emit_legend_swatch(
            &mut prims,
            &LegendEntry {
                label: "Unstroked".to_owned(),
                color: fill,
                swatch: LegendSwatch::Band { stroke: None },
            },
            10.0,
            20.0,
            &theme,
        )
        .unwrap();
        let half_s = 0.5 * SWATCH_BAND_BORDER_WIDTH_PT;
        let half_h = 0.5 * SWATCH_BAND_HEIGHT_PT;
        assert!((stroked[0] - (10.0 - half_s)).abs() < 1e-6);
        assert!((stroked[1] - (20.0 - half_h - half_s)).abs() < 1e-6);
        assert!((stroked[2] - (10.0 + SWATCH_BAND_WIDTH_PT + half_s)).abs() < 1e-6);
        assert!((stroked[3] - (20.0 + half_h + half_s)).abs() < 1e-6);
        assert!((unstroked[0] - 10.0).abs() < 1e-6);
        assert!((unstroked[1] - (20.0 - half_h)).abs() < 1e-6);
        assert!((unstroked[2] - (10.0 + SWATCH_BAND_WIDTH_PT)).abs() < 1e-6);
        assert!((unstroked[3] - (20.0 + half_h)).abs() < 1e-6);
    }

    #[test]
    fn line_swatch_derives_width_from_theme_regular_line_widths_and_caps_at_3pt() {
        let mut theme = sample_theme();
        theme.line_widths.regular.primary = Pt::from_positive_const(4.5);
        theme.line_widths.regular.secondary = Pt::from_positive_const(2.2);
        theme.line_widths.regular.muted = Pt::from_positive_const(0.75);
        // Compact widths must NOT affect legend swatches (legend uses `regular` capped at 3.0pt).
        theme.line_widths.compact.primary = Pt::from_positive_const(1.0);

        for (emphasis, expected_w) in [
            (SeriesEmphasis::Primary, 3.0_f32),
            (SeriesEmphasis::Secondary, 2.2_f32),
            (SeriesEmphasis::Muted, 0.75_f32),
        ] {
            let mut prims = Vec::new();
            let bounds = emit_legend_swatch(
                &mut prims,
                &LegendEntry {
                    label: "Line".to_owned(),
                    color: rgb(30, 58, 138),
                    swatch: LegendSwatch::Line {
                        style: StrokeStyle::Solid,
                        marker: None,
                        stroke: LegendLineStroke::Emphasis(emphasis),
                    },
                },
                10.0,
                20.0,
                &theme,
            )
            .unwrap();
            assert_eq!(prims.len(), 1);
            match &prims[0] {
                ChartPrimitive::Line { stroke, .. } => {
                    assert_eq!(stroke.width.get(), expected_w);
                }
                other => panic!("expected Line swatch primitive, got {other:?}"),
            }
            let expected_half = 0.5 * f64::from(expected_w);
            assert!((bounds[1] - (20.0 - expected_half)).abs() < 1e-6);
            assert!((bounds[3] - (20.0 + expected_half)).abs() < 1e-6);
        }

        // Fixed-width line swatches ignore custom `theme.line_widths` and cap at 3.0pt.
        for (fixed_w, expected_w) in [(1.0_f32, 1.0_f32), (1.5, 1.5), (5.0, 3.0)] {
            let mut prims = Vec::new();
            emit_legend_swatch(
                &mut prims,
                &LegendEntry {
                    label: "Fixed".to_owned(),
                    color: rgb(30, 58, 138),
                    swatch: LegendSwatch::Line {
                        style: StrokeStyle::Dashed,
                        marker: None,
                        stroke: LegendLineStroke::Fixed(Pt::from_positive_const(fixed_w)),
                    },
                },
                10.0,
                20.0,
                &theme,
            )
            .unwrap();
            match &prims[0] {
                ChartPrimitive::Line { stroke, .. } => {
                    assert_eq!(stroke.width.get(), expected_w);
                }
                other => panic!("expected Line swatch primitive, got {other:?}"),
            }
        }
    }
}
