//! Cartesian external/corner legend grid layout and typed swatch emission.

use std::num::NonZeroUsize;

use crate::charts::scene::{
    ChartError, ChartPrimitive, ChartStroke, ChartText, ChartTextAnchor, ChartTextBaseline,
    ChartViewport, TextBoxMetrics, chart_text_aabb, marker_optical_half_extent, marker_primitive,
    marker_primitive_opt_fill, point_from_f64, pt_from_f64, pt_non_neg_from_f64,
};
use crate::charts::theme::ChartTheme;
use crate::geometry::{Pt, Rect};
use crate::spec::StrokeStyle;

use super::{ChartLegendLoc, FrameSpacing, LEGEND_WEIGHT, LegendEntry, LegendSwatch};

const LEGEND_CARD_BORDER_WIDTH_PT: f64 = 0.5;
const LEGEND_CARD_RADIUS_PT: f64 = 2.0;

pub(super) const SWATCH_BOX_SIZE_PT: f64 = 8.0;
const SWATCH_BOX_RADIUS_PT: f64 = 1.0;
const SWATCH_BAND_WIDTH_PT: f64 = 12.0;
const SWATCH_BAND_HEIGHT_PT: f64 = 6.0;
const SWATCH_BAND_BORDER_WIDTH_PT: f64 = 0.7;
const SWATCH_LINE_WIDTH_PT: f64 = 16.0;
const SWATCH_LINE_STROKE_PT: f64 = 1.5;
const SWATCH_LINE_MARKER_RADIUS_PT: f64 = 2.5;
const SWATCH_LINE_HALO_STROKE_PT: f64 = 0.75;
const SWATCH_MARKER_RADIUS_PT: f64 = 3.0;
const SWATCH_MARKER_STROKE_PT: f64 = 0.75;
pub(super) const SWATCH_LABEL_GAP_PT: f64 = 5.0;

#[derive(Debug, Clone, Copy)]
pub(super) enum LegendPlacement {
    External,
    Corner,
}

#[derive(Debug, Clone)]
pub(super) struct LegendGridLayout {
    cols: usize,
    col_widths: Vec<f64>,
    row_height: f64,
    total_width: f64,
    pub(super) total_height: f64,
}

pub(super) fn swatch_width(swatch: LegendSwatch) -> f64 {
    match swatch {
        LegendSwatch::Box | LegendSwatch::Marker { .. } => SWATCH_BOX_SIZE_PT,
        LegendSwatch::Band { .. } => SWATCH_BAND_WIDTH_PT,
        LegendSwatch::Line { .. } => SWATCH_LINE_WIDTH_PT,
    }
}

pub(super) fn layout_external_legend_grid(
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

pub(super) fn build_legend_grid(
    entry_widths: &[f64],
    cols: usize,
    row_height: f64,
    spacing: FrameSpacing,
) -> LegendGridLayout {
    let cols = cols.max(1).min(entry_widths.len().max(1));
    let rows = entry_widths.len().div_ceil(cols);
    let mut col_widths = vec![0.0_f64; cols];
    for (idx, &w) in entry_widths.iter().enumerate() {
        let col = idx % cols;
        if let Some(slot) = col_widths.get_mut(col) {
            *slot = slot.max(w);
        }
    }
    let cols_sum: f64 = col_widths.iter().sum();
    let total_width = cols_sum + ((cols.saturating_sub(1)) as f64) * spacing.legend_col_gap;
    let total_height =
        (rows as f64) * row_height + ((rows.saturating_sub(1)) as f64) * spacing.legend_row_gap;

    LegendGridLayout {
        cols,
        col_widths,
        row_height,
        total_width,
        total_height,
    }
}

pub(super) fn compute_corner_legend_card(
    legend_loc: ChartLegendLoc,
    grid: &LegendGridLayout,
    plot_box: Rect,
    spacing: FrameSpacing,
) -> Result<Option<Rect>, ChartError> {
    let px = f64::from(plot_box.x().get());
    let py = f64::from(plot_box.y().get());
    let pw = f64::from(plot_box.width().get());
    let ph = f64::from(plot_box.height().get());
    let card_w = 2.0 * spacing.legend_card_pad_x + grid.total_width;
    let card_h = 2.0 * spacing.legend_card_pad_y + grid.total_height;
    let inset = spacing.legend_card_inset;

    let (raw_x, raw_y) = match legend_loc {
        ChartLegendLoc::UpperLeft => (px + inset, py + inset),
        ChartLegendLoc::UpperRight => (px + pw - inset - card_w, py + inset),
        ChartLegendLoc::LowerLeft => (px + inset, py + ph - inset - card_h),
        ChartLegendLoc::LowerRight => (px + pw - inset - card_w, py + ph - inset - card_h),
        ChartLegendLoc::Top | ChartLegendLoc::Bottom | ChartLegendLoc::None => return Ok(None),
    };

    let cx = raw_x.max(px);
    let cy = raw_y.max(py);
    let rect = Rect::new(
        pt_from_f64("legend_card.x", cx)?,
        pt_from_f64("legend_card.y", cy)?,
        pt_non_neg_from_f64("legend_card.width", card_w)?,
        pt_non_neg_from_f64("legend_card.height", card_h)?,
    )?;
    Ok(Some(rect))
}

pub(super) struct LegendRenderEnv<'a> {
    pub(super) entries: &'a [LegendEntry],
    pub(super) loc: ChartLegendLoc,
    pub(super) grid: &'a LegendGridLayout,
    pub(super) label_metrics: &'a [TextBoxMetrics],
    pub(super) plot_box: Rect,
    pub(super) viewport: ChartViewport,
    pub(super) card_box: Option<Rect>,
    pub(super) bottom_offset_y: f64,
    pub(super) legend_size: Pt,
    pub(super) spacing: FrameSpacing,
    pub(super) theme: &'a ChartTheme,
}

pub(super) fn emit_legend(
    primitives: &mut Vec<ChartPrimitive>,
    external_boxes: &mut Vec<Rect>,
    env: &LegendRenderEnv<'_>,
) -> Result<(), ChartError> {
    if env.entries.is_empty() || env.loc == ChartLegendLoc::None {
        return Ok(());
    }

    let (origin_x, origin_y, collect_external) = match env.loc {
        ChartLegendLoc::Top => {
            let x = external_legend_origin_x(env.grid, env.plot_box, env.spacing);
            (x, env.spacing.pad_outer, true)
        }
        ChartLegendLoc::Bottom => {
            let x = external_legend_origin_x(env.grid, env.plot_box, env.spacing);
            let vh = f64::from(env.viewport.height().get());
            let y =
                (vh - env.spacing.pad_outer - env.bottom_offset_y - env.grid.total_height).max(0.0);
            (x, y, true)
        }
        ChartLegendLoc::UpperLeft
        | ChartLegendLoc::UpperRight
        | ChartLegendLoc::LowerLeft
        | ChartLegendLoc::LowerRight => {
            let Some(card) = env.card_box else {
                return Ok(());
            };
            primitives.push(ChartPrimitive::Rect {
                rect: card,
                radius: pt_non_neg_from_f64("legend_card.radius", LEGEND_CARD_RADIUS_PT)?,
                fill: Some(env.theme.legend_card_fill),
                stroke: Some(ChartStroke {
                    color: env.theme.legend_card_border,
                    width: pt_non_neg_from_f64(
                        "legend_card.border_width",
                        LEGEND_CARD_BORDER_WIDTH_PT,
                    )?,
                    style: StrokeStyle::Solid,
                }),
            });
            (
                f64::from(card.x().get()) + env.spacing.legend_card_pad_x,
                f64::from(card.y().get()) + env.spacing.legend_card_pad_y,
                false,
            )
        }
        ChartLegendLoc::None => return Ok(()),
    };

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
        let entry_x = origin_x + col_offset;
        let row_top = origin_y + (row as f64) * (env.grid.row_height + env.spacing.legend_row_gap);
        let center_y = row_top + 0.5 * env.grid.row_height;

        let [sw_l, sw_t, sw_r, sw_b] =
            emit_legend_swatch(primitives, entry, entry_x, center_y, env.theme)?;

        let label_x = entry_x + swatch_width(entry.swatch) + SWATCH_LABEL_GAP_PT;
        let label_pos = point_from_f64("legend.label", label_x, center_y)?;
        if collect_external {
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
            external_boxes.push(Rect::new(
                pt_from_f64("external_legend.x", l)?,
                pt_from_f64("external_legend.y", t)?,
                pt_non_neg_from_f64("external_legend.width", (r - l).max(0.0))?,
                pt_non_neg_from_f64("external_legend.height", (b - t).max(0.0))?,
            )?);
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
        }));
    }

    Ok(())
}

pub(super) fn external_legend_origin_x_for_width(
    total_width: f64,
    plot_box: Rect,
    spacing: FrameSpacing,
) -> f64 {
    let px = f64::from(plot_box.x().get());
    let pw = f64::from(plot_box.width().get());
    if total_width <= pw {
        px
    } else {
        spacing.pad_outer
    }
}

fn external_legend_origin_x(grid: &LegendGridLayout, plot_box: Rect, spacing: FrameSpacing) -> f64 {
    external_legend_origin_x_for_width(grid.total_width, plot_box, spacing)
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
        LegendSwatch::Line { style, marker } => {
            primitives.push(ChartPrimitive::Line {
                start: point_from_f64("swatch.start", x, center_y)?,
                end: point_from_f64("swatch.end", x + SWATCH_LINE_WIDTH_PT, center_y)?,
                stroke: ChartStroke {
                    color: entry.color,
                    width: pt_non_neg_from_f64("swatch.stroke_width", SWATCH_LINE_STROKE_PT)?,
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
                    pt_non_neg_from_f64("swatch.marker_radius", SWATCH_LINE_MARKER_RADIUS_PT)?,
                    entry.color,
                    Some(halo),
                )?);
                (marker_optical_half_extent(shape, SWATCH_LINE_MARKER_RADIUS_PT)
                    + 0.5 * SWATCH_LINE_HALO_STROKE_PT)
                    .max(0.5 * SWATCH_LINE_STROKE_PT)
            } else {
                0.5 * SWATCH_LINE_STROKE_PT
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
}
