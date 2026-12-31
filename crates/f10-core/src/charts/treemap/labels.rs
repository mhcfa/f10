//! Treemap density spacing, pre-measurement (`MISSING_GLYPH` parity), WCAG contrast,
//! progressive top-left `"fit"` tile labels, and `groupedTreemap` header strips.

use crate::charts::legend::ViewportDensity;
use crate::charts::marks::Aabb;
use crate::charts::multi_scenario_lines::cap_center_offsets;
use crate::charts::scene::{
    ChartError, ChartNumericText, ChartPrimitive, ChartText, ChartTextAnchor, ChartTextBaseline,
    NumericSlot, ResolvedChartLabelText, TextBoxMetrics, chart_text_aabb, point_from_f64,
    pt_non_neg_from_f64,
};
use crate::charts::tag::{ChartPart, ChartTag, ChartTarget};
use crate::charts::theme::{ChartTheme, ChartTypographyScale, choose_contrasting_color};
use crate::format::{NumericSignMode, ValueFormatSpec};
use crate::geometry::{Point, Pt, Rect};
use crate::spec::{Rgba, TreemapLabelMode};
use crate::text::{FontMeasurer, MeasuredText, MissingGlyph, TextMeasureStyle, WrappedLine};

pub(super) const TILE_NAME_WEIGHT: u16 = 500;
pub(super) const TILE_METRIC_WEIGHT: u16 = 400;
pub(super) const GROUP_HEADER_WEIGHT: u16 = 600;
pub(super) const LABEL_QUANT_MARGIN_PT: f64 = 0.01;
pub(super) const MAX_WRAPPED_NAME_LINES: usize = 3;

/// Density-scaled spacing constants for treemap tiles and 2-level group cards.
#[derive(Debug, Clone, Copy)]
pub(super) struct TreemapDensity {
    pub(super) tile_gap: f64,
    pub(super) tile_pad_x: f64,
    pub(super) tile_pad_y: f64,
    pub(super) tile_wrap_gap: f64,
    pub(super) tile_line_gap: f64,
    pub(super) group_gap: f64,
    pub(super) group_pad: f64,
    pub(super) group_border_w: f64,
    pub(super) header_pad_x: f64,
    pub(super) header_pad_y: f64,
    pub(super) min_group_body_h: f64,
}

impl TreemapDensity {
    pub(super) const fn for_density(density: ViewportDensity) -> Self {
        match density {
            ViewportDensity::Regular => Self {
                tile_gap: 1.5,
                tile_pad_x: 4.0,
                tile_pad_y: 3.0,
                tile_wrap_gap: 0.5,
                tile_line_gap: 1.5,
                group_gap: 4.0,
                group_pad: 2.0,
                group_border_w: 0.5,
                header_pad_x: 4.0,
                header_pad_y: 2.5,
                min_group_body_h: 8.0,
            },
            ViewportDensity::Compact => Self {
                tile_gap: 1.0,
                tile_pad_x: 3.0,
                tile_pad_y: 2.0,
                tile_wrap_gap: 0.25,
                tile_line_gap: 1.0,
                group_gap: 3.0,
                group_pad: 1.5,
                group_border_w: 0.5,
                header_pad_x: 3.0,
                header_pad_y: 2.0,
                min_group_body_h: 6.0,
            },
        }
    }
}

/// Pre-measured single text candidate with exact `CapCenter` vertical extents.
#[derive(Debug, Clone)]
pub(super) struct MeasuredCandidate {
    pub(super) text: String,
    pub(super) metrics: TextBoxMetrics,
    pub(super) top_offset: f64,
    pub(super) bottom_offset: f64,
    pub(super) tnum: bool,
    #[cfg(any(feature = "raster", test))]
    pub(super) numeric: Option<ChartNumericText>,
}

impl MeasuredCandidate {
    pub(super) fn line_height(&self) -> f64 {
        self.top_offset + self.bottom_offset
    }
}

/// Pre-measured progressive tile label candidates for one treemap item.
#[derive(Debug, Clone)]
pub(super) struct PreparedTileLabel {
    pub(super) name_lines: Vec<MeasuredCandidate>,
    pub(super) metric: Option<MeasuredCandidate>,
    pub(super) metric_split: Option<(ResolvedChartLabelText, ResolvedChartLabelText)>,
    pub(super) inline: Option<MeasuredCandidate>,
}

/// Pre-measured group header candidates for one `groupedTreemap` group.
#[derive(Debug, Clone)]
pub(super) struct PreparedGroupHeader {
    pub(super) target: ChartTarget,
    pub(super) full: Option<MeasuredCandidate>,
    pub(super) name: MeasuredCandidate,
    pub(super) metric: Option<MeasuredCandidate>,
    pub(super) metric_split: Option<(ResolvedChartLabelText, ResolvedChartLabelText)>,
}

/// Fitted outside-top column group header (`1..=3` stacked lines) ready for bottom-aligned emission.
#[derive(Debug, Clone)]
pub(super) struct FittedColumnHeader {
    pub(super) target: ChartTarget,
    lines: Vec<FittedColumnHeaderLine>,
    block_h: f64,
}

#[derive(Debug, Clone)]
struct FittedColumnHeaderLine {
    cand: MeasuredCandidate,
    rel_center_y: f64,
}

impl FittedColumnHeader {
    pub(super) const fn reserved_height(&self) -> f64 {
        self.block_h + 2.0 * LABEL_QUANT_MARGIN_PT
    }
}

/// Aggregated pre-measured group headers and uniform header strip height across groups.
#[derive(Debug, Clone)]
pub(super) struct PreparedGroupHeaders {
    pub(super) headers: Vec<Option<PreparedGroupHeader>>,
    pub(super) header_h: f64,
}

struct FormattedMetric {
    combined: ChartNumericText,
    split: Option<(ResolvedChartLabelText, ResolvedChartLabelText)>,
}

/// Formats the optional metric provenance (and 2-line composite parts for `NameValueAndPercent`)
/// for `(value, grand_total_share)` under `mode`.
fn format_metric(
    value: f64,
    grand_total_share: f64,
    mode: TreemapLabelMode,
    value_fmt: Option<&ValueFormatSpec>,
    effective_pct_fmt: Option<&ValueFormatSpec>,
) -> Result<Option<FormattedMetric>, ChartError> {
    match mode {
        TreemapLabelMode::None | TreemapLabelMode::Name => Ok(None),
        TreemapLabelMode::NameAndPercent => Ok(Some(FormattedMetric {
            combined: ChartNumericText::bare(
                grand_total_share,
                effective_pct_fmt.cloned(),
                NumericSignMode::Standard,
            )?,
            split: None,
        })),
        TreemapLabelMode::NameAndValue => Ok(Some(FormattedMetric {
            combined: ChartNumericText::bare(value, value_fmt.cloned(), NumericSignMode::Standard)?,
            split: None,
        })),
        TreemapLabelMode::NameValueAndPercent => {
            let val_slot = NumericSlot::new(value, value_fmt.cloned(), NumericSignMode::Standard)?;
            let pct_slot = NumericSlot::new(
                grand_total_share,
                effective_pct_fmt.cloned(),
                NumericSignMode::Standard,
            )?;
            let combined = ChartNumericText::pair(
                String::new(),
                val_slot.clone(),
                " (".to_owned(),
                pct_slot.clone(),
                ")".to_owned(),
            );
            let val_resolved = ResolvedChartLabelText::from_numeric(ChartNumericText::Single {
                prefix: String::new(),
                slot: val_slot,
                suffix: String::new(),
            })?;
            let pct_resolved = ResolvedChartLabelText::from_numeric(ChartNumericText::Single {
                prefix: "(".to_owned(),
                slot: pct_slot,
                suffix: ")".to_owned(),
            })?;
            Ok(Some(FormattedMetric {
                combined,
                split: Some((val_resolved, pct_resolved)),
            }))
        }
    }
}

fn resolve_default_pct_fmt(
    mode: TreemapLabelMode,
    explicit_pct_fmt: Option<&ValueFormatSpec>,
) -> Result<Option<ValueFormatSpec>, ChartError> {
    match mode {
        TreemapLabelMode::NameAndPercent | TreemapLabelMode::NameValueAndPercent
            if explicit_pct_fmt.is_none() =>
        {
            Ok(Some(ValueFormatSpec::parse("{:.0%}")?))
        }
        TreemapLabelMode::NameAndPercent
        | TreemapLabelMode::NameAndValue
        | TreemapLabelMode::NameValueAndPercent
        | TreemapLabelMode::Name
        | TreemapLabelMode::None => Ok(None),
    }
}

fn candidate_from_measured_resolved(
    resolved: ResolvedChartLabelText,
    measured: &MeasuredText,
    tnum: bool,
) -> MeasuredCandidate {
    let metrics = TextBoxMetrics::from_measured(measured);
    let (top_offset, bottom_offset) = cap_center_offsets(metrics);
    MeasuredCandidate {
        text: resolved.text,
        metrics,
        top_offset,
        bottom_offset,
        tnum,
        #[cfg(any(feature = "raster", test))]
        numeric: resolved.numeric,
    }
}

fn candidate_from_wrapped_line(line: WrappedLine, tnum: bool) -> MeasuredCandidate {
    let metrics = TextBoxMetrics::from_wrapped_line(&line);
    let (top_offset, bottom_offset) = cap_center_offsets(metrics);
    MeasuredCandidate {
        text: line.text,
        metrics,
        top_offset,
        bottom_offset,
        tnum,
        #[cfg(any(feature = "raster", test))]
        numeric: None,
    }
}

fn measure_candidate(
    resolved: ResolvedChartLabelText,
    style: &TextMeasureStyle<'_>,
    fonts: &dyn FontMeasurer,
    missing_glyphs: &mut Vec<MissingGlyph>,
) -> MeasuredCandidate {
    let measured = fonts.measure_text(&resolved.text, style);
    let cand = candidate_from_measured_resolved(resolved, &measured, style.tnum);
    missing_glyphs.extend(measured.missing_glyphs);
    cand
}

fn tile_name_style<'a>(
    family_refs: &'a [&'a str],
    typo: ChartTypographyScale,
) -> TextMeasureStyle<'a> {
    TextMeasureStyle {
        families: family_refs,
        size: typo.tick_size,
        weight: TILE_NAME_WEIGHT,
        italic: false,
        letter_spacing: Pt::ZERO,
        tnum: false,
    }
}

fn tile_metric_style<'a>(
    family_refs: &'a [&'a str],
    typo: ChartTypographyScale,
) -> TextMeasureStyle<'a> {
    TextMeasureStyle {
        families: family_refs,
        size: typo.value_size,
        weight: TILE_METRIC_WEIGHT,
        italic: false,
        letter_spacing: Pt::ZERO,
        tnum: true,
    }
}

/// Format & measure inputs for treemap labels and group headers.
pub(super) struct LabelMeasureEnv<'a> {
    pub(super) family_refs: &'a [&'a str],
    pub(super) typo: ChartTypographyScale,
    pub(super) value_fmt: Option<&'a ValueFormatSpec>,
    pub(super) percent_fmt: Option<&'a ValueFormatSpec>,
    pub(super) fonts: &'a dyn FontMeasurer,
}

/// Pre-measures all enabled tile label candidates before any `CHART_TOO_SMALL` exit for
/// `MISSING_GLYPH` parity across readable and too-small viewports.
pub(super) fn premeasure_tile_labels(
    items: &[(&str, f64, f64)],
    mode: TreemapLabelMode,
    env: &LabelMeasureEnv<'_>,
    missing_glyphs: &mut Vec<MissingGlyph>,
) -> Result<Vec<Option<PreparedTileLabel>>, ChartError> {
    if mode.is_none() {
        return Ok(vec![None; items.len()]);
    }

    let default_pct = resolve_default_pct_fmt(mode, env.percent_fmt)?;
    let effective_pct = env.percent_fmt.or(default_pct.as_ref());

    let name_style = tile_name_style(env.family_refs, env.typo);
    let metric_style = tile_metric_style(env.family_refs, env.typo);
    let inline_style = TextMeasureStyle {
        families: env.family_refs,
        size: env.typo.tick_size,
        weight: TILE_NAME_WEIGHT,
        italic: false,
        letter_spacing: Pt::ZERO,
        tnum: true,
    };

    let mut out = Vec::with_capacity(items.len());
    for &(label, value, grand_share) in items {
        let name_lines: Vec<MeasuredCandidate> = label
            .split('\n')
            .map(|line| {
                measure_candidate(
                    ResolvedChartLabelText::plain(line.to_owned()),
                    &name_style,
                    env.fonts,
                    missing_glyphs,
                )
            })
            .collect();
        let has_explicit_newline = label.contains('\n');
        let formatted_metric =
            format_metric(value, grand_share, mode, env.value_fmt, effective_pct)?;
        let (metric, metric_split, inline) = match formatted_metric {
            Some(m) => {
                let inline_cand = if has_explicit_newline {
                    None
                } else {
                    let inline_resolved = ResolvedChartLabelText::from_numeric(
                        m.combined.with_prefix(&format!("{label} ")),
                    )?;
                    Some(measure_candidate(
                        inline_resolved,
                        &inline_style,
                        env.fonts,
                        missing_glyphs,
                    ))
                };
                let metric_resolved = ResolvedChartLabelText::from_numeric(m.combined)?;
                let metric_cand =
                    measure_candidate(metric_resolved, &metric_style, env.fonts, missing_glyphs);
                (Some(metric_cand), m.split, inline_cand)
            }
            None => (None, None, None),
        };
        out.push(Some(PreparedTileLabel {
            name_lines,
            metric,
            metric_split,
            inline,
        }));
    }

    Ok(out)
}

/// Pre-measures all enabled `groupedTreemap` group header candidates before any `CHART_TOO_SMALL`
/// exit, computing the uniform `header_h` across groups.
pub(super) fn premeasure_group_headers(
    groups: &[(&str, f64, f64)],
    mode: TreemapLabelMode,
    density: TreemapDensity,
    env: &LabelMeasureEnv<'_>,
    missing_glyphs: &mut Vec<MissingGlyph>,
) -> Result<PreparedGroupHeaders, ChartError> {
    if mode.is_none() {
        return Ok(PreparedGroupHeaders {
            headers: vec![None; groups.len()],
            header_h: 0.0,
        });
    }

    let default_pct = resolve_default_pct_fmt(mode, env.percent_fmt)?;
    let effective_pct = env.percent_fmt.or(default_pct.as_ref());

    let full_style = TextMeasureStyle {
        families: env.family_refs,
        size: env.typo.tick_size,
        weight: GROUP_HEADER_WEIGHT,
        italic: false,
        letter_spacing: Pt::ZERO,
        tnum: true,
    };
    let name_style = TextMeasureStyle {
        families: env.family_refs,
        size: env.typo.tick_size,
        weight: GROUP_HEADER_WEIGHT,
        italic: false,
        letter_spacing: Pt::ZERO,
        tnum: false,
    };

    let mut headers = Vec::with_capacity(groups.len());
    let mut max_line_h = 0.0_f64;

    for (group_index, &(label, group_sum, group_share)) in groups.iter().enumerate() {
        let formatted_metric =
            format_metric(group_sum, group_share, mode, env.value_fmt, effective_pct)?;
        let (full, metric, metric_split) = match formatted_metric {
            Some(m) => {
                let full_resolved = ResolvedChartLabelText::from_numeric(
                    m.combined.with_prefix(&format!("{label} ")),
                )?;
                let full_cand =
                    measure_candidate(full_resolved, &full_style, env.fonts, missing_glyphs);
                max_line_h = max_line_h.max(full_cand.line_height());
                let metric_resolved = ResolvedChartLabelText::from_numeric(m.combined)?;
                let metric_cand =
                    measure_candidate(metric_resolved, &full_style, env.fonts, missing_glyphs);
                (Some(full_cand), Some(metric_cand), m.split)
            }
            None => (None, None, None),
        };
        let name = measure_candidate(
            ResolvedChartLabelText::plain(label.to_owned()),
            &name_style,
            env.fonts,
            missing_glyphs,
        );
        max_line_h = max_line_h.max(name.line_height());
        headers.push(Some(PreparedGroupHeader {
            target: ChartTarget::TreemapGroup { group_index },
            full,
            name,
            metric,
            metric_split,
        }));
    }

    let header_h = max_line_h + 2.0 * (density.header_pad_y + LABEL_QUANT_MARGIN_PT);
    Ok(PreparedGroupHeaders { headers, header_h })
}

/// Pre-measures all bottom group total labels for `groupedTreemap` `tiling: "columns"` when
/// `showGroupTotals: true` before any `CHART_TOO_SMALL` exit for `MISSING_GLYPH` parity.
pub(super) fn premeasure_column_group_totals(
    group_sums: &[f64],
    env: &LabelMeasureEnv<'_>,
    missing_glyphs: &mut Vec<MissingGlyph>,
) -> Result<Vec<MeasuredCandidate>, ChartError> {
    let total_style = TextMeasureStyle {
        families: env.family_refs,
        size: env.typo.value_size,
        weight: GROUP_HEADER_WEIGHT,
        italic: false,
        letter_spacing: Pt::ZERO,
        tnum: true,
    };
    let mut out = Vec::with_capacity(group_sums.len());
    for &sum in group_sums {
        let resolved = ResolvedChartLabelText::from_numeric(ChartNumericText::bare(
            sum,
            env.value_fmt.cloned(),
            NumericSignMode::Standard,
        )?)?;
        out.push(measure_candidate(
            resolved,
            &total_style,
            env.fonts,
            missing_glyphs,
        ));
    }
    Ok(out)
}

/// Progressive placement tier achieved for one treemap tile label or group header.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum TreemapLabelOutcome {
    Full,
    NameOnly,
    Omitted,
}

enum TileBlock<'a> {
    Single(&'a MeasuredCandidate),
    Borrowed(&'a [MeasuredCandidate]),
    Multi(Vec<MeasuredCandidate>),
}

impl<'a> TileBlock<'a> {
    fn as_slice(&self) -> &[MeasuredCandidate] {
        match self {
            Self::Single(cand) => std::slice::from_ref(*cand),
            Self::Borrowed(lines) => lines,
            Self::Multi(lines) => lines.as_slice(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TileLineKind {
    Name,
    Metric,
}

struct PlacedTileLine<'a> {
    text: &'a str,
    position: Point,
    kind: TileLineKind,
    #[cfg(any(feature = "raster", test))]
    numeric: Option<&'a ChartNumericText>,
}

fn candidate_fits_right(
    x: f64,
    inner_top: f64,
    inner_right: f64,
    cand: &MeasuredCandidate,
) -> Result<bool, ChartError> {
    let y = inner_top + LABEL_QUANT_MARGIN_PT + cand.top_offset;
    let pos = point_from_f64("treemap.tile_label.width_probe", x, y)?;
    let rect = chart_text_aabb(
        pos,
        ChartTextAnchor::Start,
        ChartTextBaseline::CapCenter,
        cand.metrics,
    )?;
    Ok(Aabb::from_rect(rect).right <= inner_right)
}

fn try_place_tile_lines<'a>(
    name_lines: &'a [MeasuredCandidate],
    metric_lines: &'a [MeasuredCandidate],
    x: f64,
    inner_box: Aabb,
    density: TreemapDensity,
) -> Result<Option<Vec<PlacedTileLine<'a>>>, ChartError> {
    let mut placed = Vec::with_capacity(name_lines.len() + metric_lines.len());
    let mut prev_bottom: Option<f64> = None;

    for cand in name_lines {
        let y = match prev_bottom {
            None => inner_box.top + LABEL_QUANT_MARGIN_PT + cand.top_offset,
            Some(bottom) => {
                bottom + density.tile_wrap_gap + LABEL_QUANT_MARGIN_PT + cand.top_offset
            }
        };
        let pos = point_from_f64("treemap.tile_label.name_line", x, y)?;
        let rect = chart_text_aabb(
            pos,
            ChartTextAnchor::Start,
            ChartTextBaseline::CapCenter,
            cand.metrics,
        )?;
        let aabb = Aabb::from_rect(rect);
        if aabb.exceeds(inner_box) {
            return Ok(None);
        }
        prev_bottom = Some(aabb.bottom);
        placed.push(PlacedTileLine {
            text: cand.text.as_str(),
            position: pos,
            kind: TileLineKind::Name,
            #[cfg(any(feature = "raster", test))]
            numeric: cand.numeric.as_ref(),
        });
    }

    for (idx, cand) in metric_lines.iter().enumerate() {
        let gap = if idx == 0 {
            density.tile_line_gap
        } else {
            density.tile_wrap_gap
        };
        let y = match prev_bottom {
            None => inner_box.top + LABEL_QUANT_MARGIN_PT + cand.top_offset,
            Some(bottom) => bottom + gap + LABEL_QUANT_MARGIN_PT + cand.top_offset,
        };
        let pos = point_from_f64("treemap.tile_label.metric_line", x, y)?;
        let rect = chart_text_aabb(
            pos,
            ChartTextAnchor::Start,
            ChartTextBaseline::CapCenter,
            cand.metrics,
        )?;
        let aabb = Aabb::from_rect(rect);
        if aabb.exceeds(inner_box) {
            return Ok(None);
        }
        prev_bottom = Some(aabb.bottom);
        placed.push(PlacedTileLine {
            text: cand.text.as_str(),
            position: pos,
            kind: TileLineKind::Metric,
            #[cfg(any(feature = "raster", test))]
            numeric: cand.numeric.as_ref(),
        });
    }

    Ok(Some(placed))
}

fn emit_placed_tile_lines(
    placed: &[PlacedTileLine<'_>],
    target: ChartTarget,
    typo: ChartTypographyScale,
    ink: Rgba,
    text_primitives: &mut Vec<ChartPrimitive>,
) {
    let mut lines = Vec::with_capacity(placed.len());
    for line in placed {
        let (size, weight, tnum) = match line.kind {
            TileLineKind::Name => (typo.tick_size, TILE_NAME_WEIGHT, false),
            TileLineKind::Metric => (typo.value_size, TILE_METRIC_WEIGHT, true),
        };
        lines.push(ChartPrimitive::Text(ChartText {
            content: line.text.to_owned(),
            position: line.position,
            anchor: ChartTextAnchor::Start,
            baseline: ChartTextBaseline::CapCenter,
            size,
            weight,
            italic: false,
            tnum,
            color: ink,
            #[cfg(any(feature = "raster", test))]
            numeric: line.numeric.cloned().map(Box::new),
        }));
    }
    ChartPrimitive::push_tagged(
        text_primitives,
        ChartTag::target(target, ChartPart::Label, None),
        lines,
    );
}

/// Shared chart-level styling and measurement environment for `try_emit_tile_label`.
pub(super) struct TileLabelEnv<'a> {
    pub(super) typo: ChartTypographyScale,
    pub(super) density: TreemapDensity,
    pub(super) theme: &'a ChartTheme,
    pub(super) family_refs: &'a [&'a str],
    pub(super) fonts: &'a dyn FontMeasurer,
}

/// Attempts progressive top-left inset placement for one tile's label inside `tile_rect`:
/// 1. Stacked `Full`: `name_block` (1-line or 2..=3 wrapped lines) + `metric_block` (1-line or
///    2-line `val` / `(pct)` split for `NameValueAndPercent`) -> `Full`
/// 2. Single-line inline (`"{label} {metric}"`) for short-wide tiles -> `Full`
/// 3. Name-only: `name_block` (1-line or 2..=3 wrapped lines) -> `Full` for `Name`, else `NameOnly`
/// 4. Silent omit -> `Omitted`
pub(super) fn try_emit_tile_label(
    tile_rect: Rect,
    tile_color: Rgba,
    prepared: &PreparedTileLabel,
    target: ChartTarget,
    env: &TileLabelEnv<'_>,
    text_primitives: &mut Vec<ChartPrimitive>,
) -> Result<TreemapLabelOutcome, ChartError> {
    let typo = env.typo;
    let density = env.density;
    let theme = env.theme;
    let family_refs = env.family_refs;
    let fonts = env.fonts;
    let tile_left = f64::from(tile_rect.x().get());
    let tile_top = f64::from(tile_rect.y().get());
    let tile_right = tile_left + f64::from(tile_rect.width().get());
    let tile_bottom = tile_top + f64::from(tile_rect.height().get());

    let inner_left = tile_left + density.tile_pad_x;
    let inner_top = tile_top + density.tile_pad_y;
    let inner_right = tile_right - density.tile_pad_x;
    let inner_bottom = tile_bottom - density.tile_pad_y;
    if inner_right <= inner_left || inner_bottom <= inner_top {
        return Ok(TreemapLabelOutcome::Omitted);
    }
    let inner_box = Aabb::from_ltrb(inner_left, inner_top, inner_right, inner_bottom);
    let ink = choose_contrasting_color(
        tile_color,
        theme.marker_halo_color,
        theme.label_color,
        theme.marker_halo_color,
    );
    let x = inner_left + LABEL_QUANT_MARGIN_PT;

    // Resolve horizontal name block once lazily (zero wrap_text calls when every explicit line fits).
    let mut all_explicit_fit = true;
    for line in &prepared.name_lines {
        if !candidate_fits_right(x, inner_top, inner_right, line)? {
            all_explicit_fit = false;
            break;
        }
    }
    let name_block: Option<TileBlock<'_>> = if all_explicit_fit {
        Some(TileBlock::Borrowed(&prepared.name_lines))
    } else {
        let max_lines = prepared.name_lines.len().max(MAX_WRAPPED_NAME_LINES);
        let wrap_max_w = pt_non_neg_from_f64(
            "treemap.tile_label.wrap_max_w",
            (inner_right - x - LABEL_QUANT_MARGIN_PT).max(0.0),
        )?;
        let name_style = tile_name_style(family_refs, typo);
        let mut expanded = Vec::with_capacity(max_lines);
        let mut valid = true;
        for line in &prepared.name_lines {
            if candidate_fits_right(x, inner_top, inner_right, line)? {
                expanded.push(line.clone());
            } else {
                let wrapped = fonts.wrap_text(&line.text, &name_style, wrap_max_w);
                if wrapped.lines.len() < 2 || wrapped.lines.iter().any(|l| l.text.is_empty()) {
                    valid = false;
                    break;
                }
                for wl in wrapped.lines {
                    expanded.push(candidate_from_wrapped_line(wl, false));
                }
            }
            if expanded.len() > max_lines {
                valid = false;
                break;
            }
        }
        if valid && !expanded.is_empty() && expanded.len() <= max_lines {
            Some(TileBlock::Multi(expanded))
        } else {
            None
        }
    };

    // 1. Stacked Full (multi-part modes only): name_block + metric_block.
    if let (Some(metric), Some(name_lines)) = (prepared.metric.as_ref(), name_block.as_ref()) {
        let metric_block: Option<TileBlock<'_>> =
            if candidate_fits_right(x, inner_top, inner_right, metric)? {
                Some(TileBlock::Single(metric))
            } else if let Some((val_resolved, pct_resolved)) = prepared.metric_split.as_ref() {
                let metric_style = tile_metric_style(family_refs, typo);
                let val_m = fonts.measure_text(&val_resolved.text, &metric_style);
                let pct_m = fonts.measure_text(&pct_resolved.text, &metric_style);
                Some(TileBlock::Multi(vec![
                    candidate_from_measured_resolved(val_resolved.clone(), &val_m, true),
                    candidate_from_measured_resolved(pct_resolved.clone(), &pct_m, true),
                ]))
            } else {
                None
            };

        if let Some(metric_lines) = metric_block.as_ref()
            && let Some(placed) = try_place_tile_lines(
                name_lines.as_slice(),
                metric_lines.as_slice(),
                x,
                inner_box,
                density,
            )?
        {
            emit_placed_tile_lines(&placed, target, typo, ink, text_primitives);
            return Ok(TreemapLabelOutcome::Full);
        }
    }

    // 2. Single-line inline `"{label} {metric}"` (multi-part modes only).
    if let Some(inline) = prepared.inline.as_ref() {
        let y = inner_top + LABEL_QUANT_MARGIN_PT + inline.top_offset;
        let pos = point_from_f64("treemap.tile_label.inline", x, y)?;
        let rect = chart_text_aabb(
            pos,
            ChartTextAnchor::Start,
            ChartTextBaseline::CapCenter,
            inline.metrics,
        )?;
        let aabb = Aabb::from_rect(rect);
        if !aabb.exceeds(inner_box) {
            text_primitives.push(ChartPrimitive::tagged_one(
                ChartTag::target(target, ChartPart::Label, None),
                ChartPrimitive::Text(ChartText {
                    content: inline.text.clone(),
                    position: pos,
                    anchor: ChartTextAnchor::Start,
                    baseline: ChartTextBaseline::CapCenter,
                    size: typo.tick_size,
                    weight: TILE_NAME_WEIGHT,
                    italic: false,
                    tnum: true,
                    color: ink,
                    #[cfg(any(feature = "raster", test))]
                    numeric: inline.numeric.clone().map(Box::new),
                }),
            ));
            return Ok(TreemapLabelOutcome::Full);
        }
    }

    // 3. Name-only fallback (or primary candidate for `Name` mode), 1-line or wrapped.
    if let Some(name_lines) = name_block.as_ref()
        && let Some(placed) =
            try_place_tile_lines(name_lines.as_slice(), &[], x, inner_box, density)?
    {
        emit_placed_tile_lines(&placed, target, typo, ink, text_primitives);
        return Ok(if prepared.metric.is_none() {
            TreemapLabelOutcome::Full
        } else {
            TreemapLabelOutcome::NameOnly
        });
    }

    // 4. Silent omit.
    Ok(TreemapLabelOutcome::Omitted)
}

/// Attempts to reserve and emit a group header strip inside quantized `group_rect`.
///
/// Reserves the header strip iff `gh - header_h - group_pad >= min_group_body_h`,
/// `gw > 2 * group_pad`, and a candidate (`"{label} {metric}"` falling back to `"{label}"`) fits
/// strictly within `[gx + header_pad_x, gy + header_pad_y, gx + gw - header_pad_x, gy + header_h - header_pad_y]`.
pub(super) fn try_emit_group_header(
    group_rect: Rect,
    prepared: &PreparedGroupHeader,
    header_h: f64,
    typo: ChartTypographyScale,
    density: TreemapDensity,
    theme: &ChartTheme,
    header_primitives: &mut Vec<ChartPrimitive>,
) -> Result<TreemapLabelOutcome, ChartError> {
    let gx = f64::from(group_rect.x().get());
    let gy = f64::from(group_rect.y().get());
    let gw = f64::from(group_rect.width().get());
    let gh = f64::from(group_rect.height().get());

    if gh - header_h - density.group_pad < density.min_group_body_h || gw <= 2.0 * density.group_pad
    {
        return Ok(TreemapLabelOutcome::Omitted);
    }

    let hdr_left = gx + density.header_pad_x;
    let hdr_top = gy + density.header_pad_y;
    let hdr_right = gx + gw - density.header_pad_x;
    let hdr_bottom = gy + header_h - density.header_pad_y;
    if hdr_right <= hdr_left || hdr_bottom <= hdr_top {
        return Ok(TreemapLabelOutcome::Omitted);
    }
    let hdr_box = Aabb::from_ltrb(hdr_left, hdr_top, hdr_right, hdr_bottom);
    let strip_inner_h = hdr_bottom - hdr_top;
    let x = hdr_left + LABEL_QUANT_MARGIN_PT;

    let candidates: [(Option<&MeasuredCandidate>, TreemapLabelOutcome); 2] = [
        (prepared.full.as_ref(), TreemapLabelOutcome::Full),
        (
            Some(&prepared.name),
            if prepared.full.is_none() {
                TreemapLabelOutcome::Full
            } else {
                TreemapLabelOutcome::NameOnly
            },
        ),
    ];
    for (opt_cand, outcome) in candidates {
        let Some(cand) = opt_cand else {
            continue;
        };
        let line_h = cand.line_height();
        let y = hdr_top + 0.5 * (strip_inner_h - line_h) + cand.top_offset;
        let pos = point_from_f64("treemap.group_header", x, y)?;
        let rect = chart_text_aabb(
            pos,
            ChartTextAnchor::Start,
            ChartTextBaseline::CapCenter,
            cand.metrics,
        )?;
        let aabb = Aabb::from_rect(rect);
        if !aabb.exceeds(hdr_box) {
            let ink = choose_contrasting_color(
                theme.forecast_zone_fill,
                theme.marker_halo_color,
                theme.label_color,
                theme.marker_halo_color,
            );
            header_primitives.push(ChartPrimitive::tagged_one(
                ChartTag::target(prepared.target.clone(), ChartPart::Label, None),
                ChartPrimitive::Text(ChartText {
                    content: cand.text.clone(),
                    position: pos,
                    anchor: ChartTextAnchor::Start,
                    baseline: ChartTextBaseline::CapCenter,
                    size: typo.tick_size,
                    weight: GROUP_HEADER_WEIGHT,
                    italic: false,
                    tnum: cand.tnum,
                    color: ink,
                    #[cfg(any(feature = "raster", test))]
                    numeric: cand.numeric.clone().map(Box::new),
                }),
            ));
            return Ok(outcome);
        }
    }

    Ok(TreemapLabelOutcome::Omitted)
}

pub(super) fn column_candidate_fits_width(
    col_x: f64,
    col_w: f64,
    cand: &MeasuredCandidate,
) -> Result<bool, ChartError> {
    let x = col_x + LABEL_QUANT_MARGIN_PT;
    let max_right = col_x + col_w - LABEL_QUANT_MARGIN_PT;
    if max_right <= x {
        return Ok(false);
    }
    let pos = point_from_f64("treemap.col_label.width_probe", x, 0.0)?;
    let rect = chart_text_aabb(
        pos,
        ChartTextAnchor::Start,
        ChartTextBaseline::CapCenter,
        cand.metrics,
    )?;
    let aabb = Aabb::from_rect(rect);
    Ok(aabb.left >= col_x && aabb.right <= col_x + col_w)
}

fn build_fitted_column_header(
    target: ChartTarget,
    raw_lines: Vec<(MeasuredCandidate, f64)>,
) -> FittedColumnHeader {
    let mut lines = Vec::with_capacity(raw_lines.len());
    let mut cursor_y = 0.0_f64;
    for (idx, (cand, gap_before)) in raw_lines.into_iter().enumerate() {
        if idx > 0 {
            cursor_y += gap_before + LABEL_QUANT_MARGIN_PT;
        }
        let rel_center_y = cursor_y + cand.top_offset;
        cursor_y = rel_center_y + cand.bottom_offset;
        lines.push(FittedColumnHeaderLine { cand, rel_center_y });
    }
    FittedColumnHeader {
        target,
        lines,
        block_h: cursor_y,
    }
}

/// Fits a `groupedTreemap` `tiling: "columns"` outside top group header inside `[col_x, col_x + col_w]`
/// using progressive tiers:
/// 1a. 1-line `"{label} {metric}"` -> `Full`
/// 1b. Wrapped `label` (`1..=2` lines) + 1-line `metric`, or 1-line `label` + 2-line `val`/`(pct)`
///     split (total `<= 3` lines) -> `Full`
/// 2. 1-line or `1..=3`-line wrapped `label` only -> `NameOnly` (or `Full` for `Name` mode)
/// 3. Silently omitted -> `Omitted`
pub(super) fn fit_column_group_header(
    col_x: f64,
    col_w: f64,
    prepared: &PreparedGroupHeader,
    env: &TileLabelEnv<'_>,
) -> Result<(Option<FittedColumnHeader>, TreemapLabelOutcome), ChartError> {
    if col_w <= 2.0 * LABEL_QUANT_MARGIN_PT {
        return Ok((None, TreemapLabelOutcome::Omitted));
    }

    let name_style = TextMeasureStyle {
        families: env.family_refs,
        size: env.typo.tick_size,
        weight: GROUP_HEADER_WEIGHT,
        italic: false,
        letter_spacing: Pt::ZERO,
        tnum: false,
    };
    let metric_style = TextMeasureStyle {
        tnum: true,
        ..name_style
    };
    let wrap_max_w = pt_non_neg_from_f64(
        "treemap.col_header.wrap_max_w",
        (col_w - 2.0 * LABEL_QUANT_MARGIN_PT).max(0.0),
    )?;

    let name_fits_single = column_candidate_fits_width(col_x, col_w, &prepared.name)?;
    let resolve_wrapped_name =
        |max_lines: usize| -> Result<Option<Vec<MeasuredCandidate>>, ChartError> {
            if name_fits_single {
                return Ok(Some(vec![prepared.name.clone()]));
            }
            if max_lines < 2 {
                return Ok(None);
            }
            let wrapped = env
                .fonts
                .wrap_text(&prepared.name.text, &name_style, wrap_max_w);
            if wrapped.lines.len() < 2
                || wrapped.lines.len() > max_lines
                || wrapped.lines.iter().any(|l| l.text.is_empty())
            {
                return Ok(None);
            }
            let mut out = Vec::with_capacity(wrapped.lines.len());
            for wl in wrapped.lines {
                let cand = candidate_from_wrapped_line(wl, false);
                if !column_candidate_fits_width(col_x, col_w, &cand)? {
                    return Ok(None);
                }
                out.push(cand);
            }
            Ok(Some(out))
        };

    if let Some(full) = prepared.full.as_ref() {
        // Tier 1a: 1-line `"{label} {metric}"`.
        if column_candidate_fits_width(col_x, col_w, full)? {
            return Ok((
                Some(build_fitted_column_header(
                    prepared.target.clone(),
                    vec![(full.clone(), 0.0)],
                )),
                TreemapLabelOutcome::Full,
            ));
        }

        // Tier 1b: wrapped label (1..=2 lines) + 1-line metric.
        if let Some(metric) = prepared.metric.as_ref()
            && column_candidate_fits_width(col_x, col_w, metric)?
            && let Some(name_lines) = resolve_wrapped_name(2)?
        {
            let mut raw = Vec::with_capacity(name_lines.len() + 1);
            for (idx, nl) in name_lines.into_iter().enumerate() {
                raw.push((
                    nl,
                    if idx == 0 {
                        0.0
                    } else {
                        env.density.tile_wrap_gap
                    },
                ));
            }
            raw.push((metric.clone(), env.density.tile_line_gap));
            return Ok((
                Some(build_fitted_column_header(prepared.target.clone(), raw)),
                TreemapLabelOutcome::Full,
            ));
        }

        // Tier 1b fallback: 1-line label + 2-line `val` / `(pct)` split (total 3 lines).
        if name_fits_single
            && let Some((val_resolved, pct_resolved)) = prepared.metric_split.as_ref()
        {
            let val_m = env.fonts.measure_text(&val_resolved.text, &metric_style);
            let pct_m = env.fonts.measure_text(&pct_resolved.text, &metric_style);
            let val_cand = candidate_from_measured_resolved(val_resolved.clone(), &val_m, true);
            let pct_cand = candidate_from_measured_resolved(pct_resolved.clone(), &pct_m, true);
            if column_candidate_fits_width(col_x, col_w, &val_cand)?
                && column_candidate_fits_width(col_x, col_w, &pct_cand)?
            {
                return Ok((
                    Some(build_fitted_column_header(
                        prepared.target.clone(),
                        vec![
                            (prepared.name.clone(), 0.0),
                            (val_cand, env.density.tile_line_gap),
                            (pct_cand, env.density.tile_wrap_gap),
                        ],
                    )),
                    TreemapLabelOutcome::Full,
                ));
            }
        }
    }

    // Tier 2: 1-line or 1..=3-line wrapped label only.
    if let Some(name_lines) = resolve_wrapped_name(MAX_WRAPPED_NAME_LINES)? {
        let mut raw = Vec::with_capacity(name_lines.len());
        for (idx, nl) in name_lines.into_iter().enumerate() {
            raw.push((
                nl,
                if idx == 0 {
                    0.0
                } else {
                    env.density.tile_wrap_gap
                },
            ));
        }
        let outcome = if prepared.full.is_none() {
            TreemapLabelOutcome::Full
        } else {
            TreemapLabelOutcome::NameOnly
        };
        return Ok((
            Some(build_fitted_column_header(prepared.target.clone(), raw)),
            outcome,
        ));
    }

    // Tier 3: silent omit.
    Ok((None, TreemapLabelOutcome::Omitted))
}

/// Emits a fitted outside-top column group header bottom-aligned above `plot_top - header_gap`.
pub(super) fn emit_column_group_header(
    col_x: f64,
    plot_top: f64,
    header_gap: f64,
    fitted: &FittedColumnHeader,
    typo: ChartTypographyScale,
    theme: &ChartTheme,
    header_primitives: &mut Vec<ChartPrimitive>,
) -> Result<(), ChartError> {
    let x = col_x + LABEL_QUANT_MARGIN_PT;
    let block_bottom = plot_top - header_gap - LABEL_QUANT_MARGIN_PT;
    let block_top = block_bottom - fitted.block_h;
    let mut leaves = Vec::with_capacity(fitted.lines.len());
    for line in &fitted.lines {
        let pos = point_from_f64("treemap.col_header", x, block_top + line.rel_center_y)?;
        leaves.push(ChartPrimitive::Text(ChartText {
            content: line.cand.text.clone(),
            position: pos,
            anchor: ChartTextAnchor::Start,
            baseline: ChartTextBaseline::CapCenter,
            size: typo.tick_size,
            weight: GROUP_HEADER_WEIGHT,
            italic: false,
            tnum: line.cand.tnum,
            color: theme.label_color,
            #[cfg(any(feature = "raster", test))]
            numeric: line.cand.numeric.clone().map(Box::new),
        }));
    }
    ChartPrimitive::push_tagged(
        header_primitives,
        ChartTag::target(fitted.target.clone(), ChartPart::Label, None),
        leaves,
    );
    Ok(())
}

/// Emits a fitted bottom group total top-aligned at `total_y` (`plot_bottom + header_gap`).
pub(super) fn emit_column_group_total(
    col_x: f64,
    total_y: f64,
    group_index: usize,
    cand: &MeasuredCandidate,
    typo: ChartTypographyScale,
    theme: &ChartTheme,
    header_primitives: &mut Vec<ChartPrimitive>,
) -> Result<(), ChartError> {
    let x = col_x + LABEL_QUANT_MARGIN_PT;
    let y = total_y + LABEL_QUANT_MARGIN_PT + cand.top_offset;
    let pos = point_from_f64("treemap.col_total", x, y)?;
    header_primitives.push(ChartPrimitive::tagged_one(
        ChartTag::target(
            ChartTarget::TreemapGroup { group_index },
            ChartPart::Label,
            None,
        ),
        ChartPrimitive::Text(ChartText {
            content: cand.text.clone(),
            position: pos,
            anchor: ChartTextAnchor::Start,
            baseline: ChartTextBaseline::CapCenter,
            size: typo.value_size,
            weight: GROUP_HEADER_WEIGHT,
            italic: false,
            tnum: true,
            color: theme.label_color,
            #[cfg(any(feature = "raster", test))]
            numeric: cand.numeric.clone().map(Box::new),
        }),
    ));
    Ok(())
}
