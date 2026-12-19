//! Cartesian external and corner-card legend placement delegating to `charts::legend`.

use crate::charts::legend::{
    ExternalLegendBox, FrameSpacing, LegendEntry, LegendGridEmitEnv, LegendGridLayout,
    emit_legend_grid_at,
};
use crate::charts::scene::{
    ChartCornerLegendLoc, ChartError, ChartExternalLegendLoc, ChartLegendStats, ChartPrimitive,
    ChartStroke, ChartViewport, TextBoxMetrics, pt_from_f64, pt_non_neg_from_f64,
};
use crate::charts::theme::ChartTheme;
use crate::geometry::{Pt, Rect};
use crate::spec::StrokeStyle;

use super::ChartLegendLoc;

const LEGEND_CARD_BORDER_WIDTH_PT: f64 = 0.5;
const LEGEND_CARD_RADIUS_PT: f64 = 2.0;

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
    external_boxes: &mut Vec<ExternalLegendBox>,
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

    let collect_target = if collect_external {
        Some(external_boxes)
    } else {
        None
    };

    emit_legend_grid_at(
        primitives,
        collect_target,
        &LegendGridEmitEnv {
            entries: env.entries,
            grid: env.grid,
            label_metrics: env.label_metrics,
            origin_x,
            origin_y,
            legend_size: env.legend_size,
            spacing: env.spacing,
            theme: env.theme,
        },
    )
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

pub(super) fn build_cartesian_legend_stats(
    legend_loc: ChartLegendLoc,
    legend_grid: Option<&LegendGridLayout>,
    overlaps_series: bool,
) -> Option<ChartLegendStats> {
    let grid = legend_grid?;
    match legend_loc {
        ChartLegendLoc::Top => Some(ChartLegendStats::External {
            loc: ChartExternalLegendLoc::Top,
            rows: grid.rows,
        }),
        ChartLegendLoc::Bottom => Some(ChartLegendStats::External {
            loc: ChartExternalLegendLoc::Bottom,
            rows: grid.rows,
        }),
        ChartLegendLoc::UpperLeft => Some(ChartLegendStats::Corner {
            loc: ChartCornerLegendLoc::UpperLeft,
            overlaps_series,
        }),
        ChartLegendLoc::UpperRight => Some(ChartLegendStats::Corner {
            loc: ChartCornerLegendLoc::UpperRight,
            overlaps_series,
        }),
        ChartLegendLoc::LowerLeft => Some(ChartLegendStats::Corner {
            loc: ChartCornerLegendLoc::LowerLeft,
            overlaps_series,
        }),
        ChartLegendLoc::LowerRight => Some(ChartLegendStats::Corner {
            loc: ChartCornerLegendLoc::LowerRight,
            overlaps_series,
        }),
        ChartLegendLoc::None => None,
    }
}
