//! Shared overlay mark placement helpers (anchor resolution, obstacle collection, and inline label scoring).

use std::cmp::Ordering;

use crate::charts::cartesian::{CartesianPlotContext, ChartOrientation, XyPlotContext};
use crate::charts::legend::ExternalLegendBox;
use crate::charts::marks::bar_label::PrimaryLabelEntry;
use crate::charts::marks::geom::{Aabb, SeriesObstacles};
use crate::charts::marks::scoring::{LabelSlotScore, emit_label_backdrop, score_label_slot};
use crate::charts::marks::{
    AxisLimitKind, MarkLabelPlacement, OverlayMarksOutcome, PrimaryOverlayContext,
};
use crate::charts::scales::normalize_f64_zero;
#[cfg(any(feature = "raster", test))]
use crate::charts::scene::ChartNumericText;
use crate::charts::scene::{
    ChartClipState, ChartDiagnostic, ChartError, ChartPrimitive, ChartText, ChartTextAnchor,
    ChartTextBaseline, LabeledRect, TextBoxMetrics, chart_text_aabb, point_from_f64,
};
use crate::charts::tag::{ChartPart, ChartTag, ChartTarget};
use crate::charts::theme::{ChartTheme, ResolvedChartViewport, resolve_legible_label_color};
use crate::geometry::{Point, Pt, Rect};
use crate::spec::Rgba;
use crate::text::{FontMeasurer, MissingGlyph, TextMeasureStyle};

pub(super) const MARK_LABEL_EDGE_INSET_PT: f64 = 4.0;
const MARK_LABEL_GAP_REGULAR_PT: f64 = 3.0;
const MARK_LABEL_GAP_COMPACT_PT: f64 = 2.5;
pub(super) const MARK_LABEL_WEIGHT: u16 = 500;

/// Contiguous block boundaries inside `hard_obstacles` (`[0..legend_end)` = legend,
/// `[legend_end..axis_end)` = axis/frame labels, `[axis_end..)` = primary/mark/callout labels).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct HardObstacleRanges {
    pub(super) legend_end: usize,
    pub(super) axis_end: usize,
}

/// Frame-agnostic mutable plot view shared by categorical and dual-linear XY marks, end labels,
/// and collisions.
pub(crate) struct PlotCanvas<'a> {
    pub(crate) plot_box: Rect,
    pub(crate) resolved_viewport: ResolvedChartViewport,
    pub(super) primary_axis_label_box: Option<Rect>,
    pub(super) secondary_axis_label_box: Option<Rect>,
    pub(crate) legend_card_box: Option<Rect>,
    pub(crate) external_legend_boxes: &'a [ExternalLegendBox],
    pub(crate) frame_label_boxes: &'a [Rect],
    pub(super) category_tick_boxes: &'a [LabeledRect],
    pub(crate) theme: &'a ChartTheme,
    pub(super) fonts: &'a dyn FontMeasurer,
    pub(super) clipped_primitives: &'a mut Vec<ChartPrimitive>,
    pub(crate) unclipped_primitives: &'a mut Vec<ChartPrimitive>,
    pub(super) clip_state: &'a mut ChartClipState,
    pub(super) diagnostics: &'a mut Vec<ChartDiagnostic>,
    pub(super) missing_glyphs: &'a mut Vec<MissingGlyph>,
}

impl<'a> PlotCanvas<'a> {
    pub(crate) fn from_cartesian(ctx: &'a mut CartesianPlotContext<'_>) -> Self {
        Self {
            plot_box: ctx.plot_box,
            resolved_viewport: ctx.resolved_viewport,
            primary_axis_label_box: ctx.primary_axis_label_box,
            secondary_axis_label_box: ctx.secondary_axis_label_box,
            legend_card_box: ctx.legend_card_box,
            external_legend_boxes: ctx.external_legend_boxes,
            frame_label_boxes: ctx.frame_label_boxes,
            category_tick_boxes: ctx.category_tick_boxes,
            theme: ctx.theme,
            fonts: ctx.fonts,
            clipped_primitives: &mut ctx.clipped_primitives,
            unclipped_primitives: &mut ctx.unclipped_primitives,
            clip_state: &mut ctx.clip_state,
            diagnostics: &mut ctx.diagnostics,
            missing_glyphs: &mut ctx.missing_glyphs,
        }
    }

    pub(crate) fn from_xy(ctx: &'a mut XyPlotContext<'_>) -> Self {
        Self {
            plot_box: ctx.plot_box,
            resolved_viewport: ctx.resolved_viewport,
            primary_axis_label_box: None,
            secondary_axis_label_box: None,
            legend_card_box: ctx.legend_card_box,
            external_legend_boxes: ctx.external_legend_boxes,
            frame_label_boxes: ctx.frame_label_boxes,
            category_tick_boxes: &[],
            theme: ctx.theme,
            fonts: ctx.fonts,
            clipped_primitives: &mut ctx.clipped_primitives,
            unclipped_primitives: &mut ctx.unclipped_primitives,
            clip_state: &mut ctx.clip_state,
            diagnostics: &mut ctx.diagnostics,
            missing_glyphs: &mut ctx.missing_glyphs,
        }
    }

    pub(crate) fn collect_hard_obstacles(
        &self,
        primary_label_rects: impl ExactSizeIterator<Item = Rect>,
        extra_capacity: usize,
    ) -> (Vec<Aabb>, HardObstacleRanges) {
        collect_hard_obstacles_from_parts(
            self.legend_card_box,
            self.external_legend_boxes,
            self.frame_label_boxes,
            primary_label_rects,
            extra_capacity,
        )
    }
}

pub(crate) const fn mark_label_gap_pt(is_compact: bool) -> f64 {
    if is_compact {
        MARK_LABEL_GAP_COMPACT_PT
    } else {
        MARK_LABEL_GAP_REGULAR_PT
    }
}

pub(super) fn inline_label(
    label: Option<&str>,
    placement: Option<MarkLabelPlacement>,
) -> Option<&str> {
    let text = label?;
    match placement.unwrap_or(MarkLabelPlacement::Inline) {
        MarkLabelPlacement::Inline => Some(text),
        MarkLabelPlacement::Legend => None,
    }
}

fn collect_hard_obstacles_from_parts(
    legend_card_box: Option<Rect>,
    external_legend_boxes: &[ExternalLegendBox],
    frame_label_boxes: &[Rect],
    primary_label_boxes: impl ExactSizeIterator<Item = Rect>,
    extra_capacity: usize,
) -> (Vec<Aabb>, HardObstacleRanges) {
    let mut hard_obstacles = Vec::with_capacity(
        usize::from(legend_card_box.is_some())
            + external_legend_boxes.len()
            + frame_label_boxes.len()
            + primary_label_boxes.len()
            + extra_capacity,
    );
    if let Some(card) = legend_card_box {
        hard_obstacles.push(Aabb::from_rect(card));
    }
    hard_obstacles.extend(
        external_legend_boxes
            .iter()
            .map(|entry| Aabb::from_rect(entry.rect)),
    );
    let legend_end = hard_obstacles.len();
    hard_obstacles.extend(frame_label_boxes.iter().copied().map(Aabb::from_rect));
    let axis_end = hard_obstacles.len();
    hard_obstacles.extend(primary_label_boxes.map(Aabb::from_rect));
    (
        hard_obstacles,
        HardObstacleRanges {
            legend_end,
            axis_end,
        },
    )
}

/// Collects static hard obstacles and contiguous category boundaries for categorical overlay marks.
pub(super) fn collect_hard_obstacles_with_ranges(
    ctx: &CartesianPlotContext<'_>,
    primary_labels: &[PrimaryLabelEntry],
    extra_capacity: usize,
) -> (Vec<Aabb>, HardObstacleRanges) {
    collect_hard_obstacles_from_parts(
        ctx.legend_card_box,
        ctx.external_legend_boxes,
        ctx.frame_label_boxes,
        primary_labels.iter().map(|entry| entry.rect),
        extra_capacity,
    )
}

/// Collects static hard obstacles (`legend_card_box`, `external_legend_boxes`,
/// `frame_label_boxes`, and `primary_labels`) in canonical placement order.
pub(crate) fn collect_hard_obstacles(
    ctx: &CartesianPlotContext<'_>,
    primary_labels: &[PrimaryLabelEntry],
    extra_capacity: usize,
) -> Vec<Aabb> {
    collect_hard_obstacles_with_ranges(ctx, primary_labels, extra_capacity).0
}

/// Collects static hard obstacles for dual-linear XY plot contexts.
pub(crate) fn collect_xy_hard_obstacles(
    ctx: &XyPlotContext<'_>,
    primary_label_boxes: &[LabeledRect],
    extra_capacity: usize,
) -> Vec<Aabb> {
    collect_hard_obstacles_from_parts(
        ctx.legend_card_box,
        ctx.external_legend_boxes,
        ctx.frame_label_boxes,
        primary_label_boxes.iter().map(|entry| entry.rect),
        extra_capacity,
    )
    .0
}

/// Read-only resolution of an overlay mark's `(x, y)` anchor in plot coordinates from explicit
/// scales without mutating clip state; returns `Ok(None)` when `raw_value` falls outside the
/// active value-axis domain.
pub(super) fn resolve_in_domain_mark_anchor_from_scales(
    orientation: ChartOrientation,
    category_scale: &crate::charts::scales::BandScale,
    value_scale: &crate::charts::scales::LinearScale,
    mark_kind: &str,
    category_index: usize,
    raw_value: f64,
) -> Result<Option<(Pt, Pt)>, ChartError> {
    let (d_min, d_max) = value_scale.domain();
    let val = normalize_f64_zero(raw_value);
    if val < d_min || val > d_max {
        return Ok(None);
    }
    let cat_pos_pt =
        category_scale
            .center(category_index)
            .ok_or_else(|| ChartError::InvalidInput {
                field: "marks",
                message: format!(
                    "{mark_kind} category_index {category_index} out of band scale bounds"
                ),
            })?;
    let val_pos_pt = value_scale.map(val)?;
    let anchor = match orientation {
        ChartOrientation::Vertical => (cat_pos_pt, val_pos_pt),
        ChartOrientation::Horizontal => (val_pos_pt, cat_pos_pt),
    };
    Ok(Some(anchor))
}

/// Read-only resolution of an overlay mark's `(x, y)` anchor in plot coordinates without mutating
/// clip state; returns `Ok(None)` when `raw_value` falls outside the active value-axis domain.
pub(super) fn resolve_in_domain_mark_anchor(
    ctx: &CartesianPlotContext<'_>,
    mark_kind: &str,
    category_index: usize,
    raw_value: f64,
) -> Result<Option<(Pt, Pt)>, ChartError> {
    resolve_in_domain_mark_anchor_from_scales(
        ctx.orientation,
        ctx.category_scale,
        ctx.value_scale,
        mark_kind,
        category_index,
        raw_value,
    )
}

/// Resolves an overlay mark's `(x, y)` anchor in plot coordinates, updating `outcome.clip_state`
/// and returning `Ok(None)` when `raw_value` falls outside the active value-axis domain.
pub(super) fn resolve_mark_anchor(
    ctx: &CartesianPlotContext<'_>,
    mark_kind: &str,
    category_index: usize,
    raw_value: f64,
    outcome: &mut OverlayMarksOutcome,
) -> Result<Option<(Pt, Pt)>, ChartError> {
    let anchor = resolve_in_domain_mark_anchor(ctx, mark_kind, category_index, raw_value)?;
    if anchor.is_none() {
        outcome.clip_state = ChartClipState::Clipped;
    }
    Ok(anchor)
}

/// Frame-agnostic bounds, font families, and base series obstacles passed into shared mark helpers.
#[derive(Clone, Copy)]
pub(super) struct CanvasMarkEnv<'a> {
    pub(super) plot_aabb: Aabb,
    pub(super) viewport_aabb: Aabb,
    pub(super) family_refs: &'a [&'a str],
    pub(super) series_obstacles: &'a SeriesObstacles,
}

pub(super) struct MarkRenderEnv<'a> {
    pub(super) plot_aabb: Aabb,
    pub(super) viewport_aabb: Aabb,
    pub(super) family_refs: &'a [&'a str],
    pub(super) primary_limit_kind: AxisLimitKind,
    pub(super) series_obstacles: &'a SeriesObstacles,
    pub(super) overlay_ctx: PrimaryOverlayContext<'a>,
}

impl<'a> MarkRenderEnv<'a> {
    pub(super) const fn as_canvas_env(&self) -> CanvasMarkEnv<'a> {
        CanvasMarkEnv {
            plot_aabb: self.plot_aabb,
            viewport_aabb: self.viewport_aabb,
            family_refs: self.family_refs,
            series_obstacles: self.series_obstacles,
        }
    }
}

/// Text color policy for scored inline mark labels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum InlineLabelColor {
    /// Emit `color` directly without surface contrast gating.
    Fixed(Rgba),
    /// Contrast-gate `base_color` against `callout_fill` when backed by a pill, else
    /// `marker_halo_color`, falling back to `fallback`.
    SurfaceContrastGated { base_color: Rgba, fallback: Rgba },
}

pub(super) struct InlineLabelRequest<'a> {
    pub(super) mark_index: usize,
    pub(super) text: &'a str,
    #[cfg(any(feature = "raster", test))]
    pub(super) numeric: Option<ChartNumericText>,
    pub(super) color: InlineLabelColor,
    pub(super) weight: u16,
    pub(super) tnum: bool,
    pub(super) backdrop_field: &'static str,
    pub(super) series_obstacles: &'a SeriesObstacles,
}

pub(super) fn place_scored_inline_label<I, F>(
    canvas: &mut PlotCanvas<'_>,
    env: CanvasMarkEnv<'_>,
    req: InlineLabelRequest<'_>,
    hard_obstacles: &mut Vec<Aabb>,
    outcome: &mut OverlayMarksOutcome,
    build_candidates: F,
) -> Result<(), ChartError>
where
    I: IntoIterator<Item = (Point, ChartTextAnchor, ChartTextBaseline)>,
    F: FnOnce(TextBoxMetrics) -> Result<I, ChartError>,
{
    let is_compact = canvas.resolved_viewport.is_compact;
    let typo = canvas.resolved_viewport.typography;
    let label_style = TextMeasureStyle {
        families: env.family_refs,
        size: typo.value_size,
        weight: req.weight,
        italic: false,
        letter_spacing: Pt::ZERO,
        tnum: req.tnum,
    };
    let measured = canvas.fonts.measure_text(req.text, &label_style);
    canvas
        .missing_glyphs
        .extend(measured.missing_glyphs.iter().copied());
    let metrics = TextBoxMetrics::from_measured(&measured);

    let mut best_slot: Option<(
        Point,
        ChartTextAnchor,
        ChartTextBaseline,
        Rect,
        Aabb,
        bool,
        LabelSlotScore,
    )> = None;
    for (slot_idx, (pos, anchor, baseline)) in build_candidates(metrics)?.into_iter().enumerate() {
        let rect = chart_text_aabb(pos, anchor, baseline, metrics)?;
        let cand = Aabb::from_rect(rect);
        let (effective, needs_backdrop, score) = score_label_slot(
            cand,
            env.viewport_aabb,
            env.plot_aabb,
            hard_obstacles,
            req.series_obstacles,
            is_compact,
            slot_idx,
        );
        let is_better = match best_slot {
            None => true,
            Some((_, _, _, _, _, _, best_score)) => score.cmp_lex(&best_score) == Ordering::Less,
        };
        if is_better {
            best_slot = Some((
                pos,
                anchor,
                baseline,
                rect,
                effective,
                needs_backdrop,
                score,
            ));
        }
    }

    if let Some((
        chosen_pos,
        chosen_anchor,
        chosen_baseline,
        chosen_rect,
        effective,
        needs_backdrop,
        _,
    )) = best_slot
    {
        let target = ChartTarget::Mark {
            mark_index: req.mark_index,
        };
        let recorded_rect = if needs_backdrop {
            let pill_rect = effective.to_rect(req.backdrop_field)?;
            emit_label_backdrop(
                canvas.unclipped_primitives,
                pill_rect,
                canvas.theme.callout_fill,
                target.clone(),
            )?;
            pill_rect
        } else {
            chosen_rect
        };
        let resolved_color = match req.color {
            InlineLabelColor::Fixed(color) => color,
            InlineLabelColor::SurfaceContrastGated {
                base_color,
                fallback,
            } => {
                let bg = if needs_backdrop {
                    canvas.theme.callout_fill
                } else {
                    canvas.theme.marker_halo_color
                };
                resolve_legible_label_color(base_color, bg, fallback)
            }
        };
        outcome.mark_label_boxes.push(LabeledRect {
            rect: recorded_rect,
            text: req.text.to_owned(),
        });
        hard_obstacles.push(Aabb::from_rect(recorded_rect));
        canvas.unclipped_primitives.push(ChartPrimitive::tagged_one(
            ChartTag::target(target, ChartPart::Label, None),
            ChartPrimitive::Text(ChartText {
                content: req.text.to_owned(),
                position: chosen_pos,
                anchor: chosen_anchor,
                baseline: chosen_baseline,
                size: typo.value_size,
                weight: req.weight,
                italic: false,
                tnum: req.tnum,
                color: resolved_color,
                #[cfg(any(feature = "raster", test))]
                numeric: req.numeric.map(Box::new),
            }),
        ));
    }
    Ok(())
}

/// Resolves a fixed-size `(x_f64, y_f64, anchor, baseline)` candidate array into `Point`s.
pub(super) fn resolve_raw_label_candidates<const N: usize>(
    field: &'static str,
    raw: [(f64, f64, ChartTextAnchor, ChartTextBaseline); N],
) -> Result<[(Point, ChartTextAnchor, ChartTextBaseline); N], ChartError> {
    let mut first_err: Option<ChartError> = None;
    let resolved = raw.map(|(x, y, anchor, baseline)| {
        let point = match point_from_f64(field, x, y) {
            Ok(pt) => pt,
            Err(err) => {
                if first_err.is_none() {
                    first_err = Some(err);
                }
                Point {
                    x: Pt::ZERO,
                    y: Pt::ZERO,
                }
            }
        };
        (point, anchor, baseline)
    });
    match first_err {
        Some(err) => Err(err),
        None => Ok(resolved),
    }
}
