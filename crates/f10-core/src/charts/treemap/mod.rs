//! Pure-Rust `treemap` (1-level) and `groupedTreemap` (2-level) chart renderer.

mod labels;
mod squarify;

use std::num::NonZeroUsize;

use crate::charts::legend::{
    ExternalEdgeLegend, ExternalEdgeLegendSpec, ExternalLegendBox, FrameSpacing, LEGEND_WEIGHT,
    LegendEntry, LegendSwatch, ViewportDensity, clamp_plot_box, format_chart_too_small_message,
};
use crate::charts::marks::Aabb;
use crate::charts::scales::{
    flatten_multiline_for_legend, validate_chart_text, validate_multiline_chart_text,
};
use crate::charts::scene::{
    ChartClipState, ChartDiagnostic, ChartError, ChartExternalLegendLoc, ChartOutput,
    ChartPrimitive, ChartScene, ChartStroke, ChartTreemapLabelBreakdown, ChartTreemapOmittedLabel,
    ChartTreemapStats, ChartTreemapStatsInput, ChartViewport, CollisionDetailList,
    MAX_TREEMAP_OMITTED_PREVIEW, pt_non_neg_from_f64, quote_collision_text, rect_center,
};
use crate::charts::tag::{ChartChromeKind, ChartGeometryAnchor, ChartPart, ChartTag, ChartTarget};
use crate::charts::theme::{ChartTheme, ResolvedChartViewport};
use crate::diagnostic::{DiagnosticCode, Severity};
use crate::format::ValueFormatSpec;
use crate::geometry::{Pt, Rect};
use crate::spec::{
    Rgba, StrokeStyle, TreemapLabelMode, TreemapLegendLoc, TreemapPercentBase, TreemapSort,
    TreemapTiling,
};
use crate::text::{FontMeasurer, MissingGlyph, TextMeasureStyle, format_missing_glyphs_message};

use self::labels::{
    FittedColumnHeader, LABEL_QUANT_MARGIN_PT, LabelMeasureEnv, MeasuredCandidate, TileLabelEnv,
    TreemapDensity, TreemapLabelOutcome, column_candidate_fits_width, emit_column_group_header,
    emit_column_group_total, fit_column_group_header, premeasure_column_group_totals,
    premeasure_group_headers, premeasure_tile_labels, try_emit_group_header, try_emit_tile_label,
};
use self::squarify::{
    OuterEdges, RectF64, SquarifyItem, SquarifyTile, inset_interior_gutters, quantize_rect_inward,
    quantize_span_inward, squarify,
};

const MIN_GROUP_BORDER_DIM_PT: f64 = 2.0;

/// Bound positive item input inside `TreemapInput` and `TreemapGroupInput`.
#[derive(Debug, Clone, PartialEq)]
pub struct TreemapItemInput {
    pub label: String,
    pub value: f64,
    pub color: Option<Rgba>,
}

/// Bound 2-level group input inside `GroupedTreemapInput`.
#[derive(Debug, Clone, PartialEq)]
pub struct TreemapGroupInput {
    pub label: String,
    pub items: Vec<TreemapItemInput>,
    pub color: Option<Rgba>,
}

/// Bound, theme-token-free input specification for `render_treemap`.
#[derive(Debug, Clone, PartialEq)]
pub struct TreemapInput {
    pub items: Vec<TreemapItemInput>,
    pub sort: TreemapSort,
    pub value_fmt: Option<ValueFormatSpec>,
    pub percent_fmt: Option<ValueFormatSpec>,
    pub tile_labels: TreemapLabelMode,
    pub legend_loc: Option<TreemapLegendLoc>,
    pub legend_ncol: Option<NonZeroUsize>,
}

/// Bound, theme-token-free input specification for `render_grouped_treemap`.
#[derive(Debug, Clone, PartialEq)]
pub struct GroupedTreemapInput {
    pub groups: Vec<TreemapGroupInput>,
    pub tiling: TreemapTiling,
    pub sort: TreemapSort,
    pub value_fmt: Option<ValueFormatSpec>,
    pub percent_fmt: Option<ValueFormatSpec>,
    pub tile_labels: TreemapLabelMode,
    pub tile_percent_base: TreemapPercentBase,
    pub group_labels: TreemapLabelMode,
    pub show_group_totals: bool,
    pub legend_loc: Option<TreemapLegendLoc>,
    pub legend_ncol: Option<NonZeroUsize>,
}

/// Failure category returned by `accumulate_treemap_items`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TreemapItemAccumErrorKind {
    SumOverflow,
    ShareUnderflow,
}

/// Structured accumulation error for flat `treemap` items shared by Pass 1 and direct rendering.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct TreemapItemAccumError {
    pub(crate) item_idx: usize,
    pub(crate) kind: TreemapItemAccumErrorKind,
}

/// Validated declaration-order grand total and normalized shares for `treemap`.
pub(crate) struct AccumulatedTreemapItems {
    pub(crate) shares: Vec<f64>,
}

/// Sums strictly positive finite item values in declaration order and validates every normalized
/// share `value / grand_total > 0`.
pub(crate) fn accumulate_treemap_items(
    values: &[f64],
) -> Result<AccumulatedTreemapItems, TreemapItemAccumError> {
    let mut grand_total = 0.0_f64;
    for (idx, &val) in values.iter().enumerate() {
        grand_total += val;
        if !grand_total.is_finite() {
            return Err(TreemapItemAccumError {
                item_idx: idx,
                kind: TreemapItemAccumErrorKind::SumOverflow,
            });
        }
    }

    let mut shares = Vec::with_capacity(values.len());
    for (idx, &val) in values.iter().enumerate() {
        let share = val / grand_total;
        if !share.is_finite() || share <= 0.0 {
            return Err(TreemapItemAccumError {
                item_idx: idx,
                kind: TreemapItemAccumErrorKind::ShareUnderflow,
            });
        }
        shares.push(share);
    }

    Ok(AccumulatedTreemapItems { shares })
}

/// Structured accumulation error for 2-level `groupedTreemap` shared by Pass 1 and direct rendering.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum GroupedTreemapAccumError {
    GroupSumOverflow { group_idx: usize, item_idx: usize },
    WithinGroupShareUnderflow { group_idx: usize, item_idx: usize },
    GrandTotalOverflow { group_idx: usize },
    GroupShareUnderflow { group_idx: usize },
    GrandTotalItemShareUnderflow { group_idx: usize, item_idx: usize },
}

/// Validated declaration-order group sums, within-group shares, and grand-total shares for
/// `groupedTreemap`.
pub(crate) struct AccumulatedGroupedTreemap {
    pub(crate) group_sums: Vec<f64>,
    pub(crate) group_shares: Vec<f64>,
    pub(crate) within_group_shares: Vec<Vec<f64>>,
    pub(crate) grand_total_item_shares: Vec<Vec<f64>>,
}

/// Sums strictly positive finite grouped item values in declaration order, validating finite
/// per-group sums, finite grand total, and positive non-underflowing within-group, group, and
/// grand-total item shares.
pub(crate) fn accumulate_grouped_treemap(
    group_values: &[&[f64]],
) -> Result<AccumulatedGroupedTreemap, GroupedTreemapAccumError> {
    let mut group_sums = Vec::with_capacity(group_values.len());
    let mut within_group_shares = Vec::with_capacity(group_values.len());

    for (g_idx, values) in group_values.iter().enumerate() {
        let mut group_sum = 0.0_f64;
        for (i_idx, &val) in values.iter().enumerate() {
            group_sum += val;
            if !group_sum.is_finite() {
                return Err(GroupedTreemapAccumError::GroupSumOverflow {
                    group_idx: g_idx,
                    item_idx: i_idx,
                });
            }
        }
        let mut local_shares = Vec::with_capacity(values.len());
        for (i_idx, &val) in values.iter().enumerate() {
            let share = val / group_sum;
            if !share.is_finite() || share <= 0.0 {
                return Err(GroupedTreemapAccumError::WithinGroupShareUnderflow {
                    group_idx: g_idx,
                    item_idx: i_idx,
                });
            }
            local_shares.push(share);
        }
        group_sums.push(group_sum);
        within_group_shares.push(local_shares);
    }

    let mut grand_total = 0.0_f64;
    for (g_idx, &group_sum) in group_sums.iter().enumerate() {
        grand_total += group_sum;
        if !grand_total.is_finite() {
            return Err(GroupedTreemapAccumError::GrandTotalOverflow { group_idx: g_idx });
        }
    }

    let mut group_shares = Vec::with_capacity(group_sums.len());
    for (g_idx, &group_sum) in group_sums.iter().enumerate() {
        let share = group_sum / grand_total;
        if !share.is_finite() || share <= 0.0 {
            return Err(GroupedTreemapAccumError::GroupShareUnderflow { group_idx: g_idx });
        }
        group_shares.push(share);
    }

    let mut grand_total_item_shares = Vec::with_capacity(group_values.len());
    for (g_idx, values) in group_values.iter().enumerate() {
        let mut item_shares = Vec::with_capacity(values.len());
        for (i_idx, &val) in values.iter().enumerate() {
            let share = val / grand_total;
            if !share.is_finite() || share <= 0.0 {
                return Err(GroupedTreemapAccumError::GrandTotalItemShareUnderflow {
                    group_idx: g_idx,
                    item_idx: i_idx,
                });
            }
            item_shares.push(share);
        }
        grand_total_item_shares.push(item_shares);
    }

    Ok(AccumulatedGroupedTreemap {
        group_sums,
        group_shares,
        within_group_shares,
        grand_total_item_shares,
    })
}

/// Renders a 1-level proportional-area `treemap` chart into a backend-neutral `ChartOutput`.
pub fn render_treemap(
    spec: &TreemapInput,
    viewport: ChartViewport,
    theme: &ChartTheme,
    fonts: &dyn FontMeasurer,
) -> Result<ChartOutput, ChartError> {
    let resolved_viewport = theme.resolve_viewport(viewport)?;

    if spec.items.is_empty() {
        return Err(ChartError::InvalidInput {
            field: "items",
            message: "items must not be empty".to_owned(),
        });
    }

    let mut raw_values = Vec::with_capacity(spec.items.len());
    for (idx, item) in spec.items.iter().enumerate() {
        validate_multiline_chart_text("items", &format!("items[{idx}].label"), &item.label)?;
        if !item.value.is_finite() || item.value <= 0.0 {
            return Err(ChartError::InvalidInput {
                field: "items",
                message: format!(
                    "items[{idx}].value must be finite and strictly positive (got {})",
                    item.value
                ),
            });
        }
        raw_values.push(item.value);
    }

    let accumulated = accumulate_treemap_items(&raw_values).map_err(|err| match err.kind {
        TreemapItemAccumErrorKind::SumOverflow => ChartError::InvalidInput {
            field: "items",
            message: format!(
                "cumulative item sum at items[{}] overflows finite f64 range",
                err.item_idx
            ),
        },
        TreemapItemAccumErrorKind::ShareUnderflow => ChartError::InvalidInput {
            field: "items",
            message: format!("items[{}] share underflows to 0", err.item_idx),
        },
    })?;

    let item_colors: Vec<Rgba> = spec
        .items
        .iter()
        .enumerate()
        .map(|(decl_idx, item)| item.color.unwrap_or_else(|| palette_color(theme, decl_idx)))
        .collect();

    let family_refs: Vec<&str> = theme.font_families.iter().map(String::as_str).collect();
    let typo = resolved_viewport.typography;
    let density_kind = ViewportDensity::from_resolved(resolved_viewport);
    let spacing = FrameSpacing::for_density(density_kind);
    let density = TreemapDensity::for_density(density_kind);

    let mut missing_glyphs = Vec::new();
    let legend_style = TextMeasureStyle {
        families: &family_refs,
        size: typo.legend_size,
        weight: LEGEND_WEIGHT,
        italic: false,
        letter_spacing: Pt::ZERO,
        tnum: false,
    };
    let measured_legend = measure_treemap_legend(
        TreemapLegendConfig {
            loc: spec.legend_loc,
            ncol: spec.legend_ncol,
            viewport,
            spacing,
        },
        spec.items
            .iter()
            .zip(&item_colors)
            .map(|(item, &color)| (flatten_multiline_for_legend(&item.label), color)),
        &legend_style,
        fonts,
        &mut missing_glyphs,
    );

    let label_inputs: Vec<(&str, f64, f64)> = spec
        .items
        .iter()
        .zip(&accumulated.shares)
        .map(|(item, &share)| (item.label.as_str(), item.value, share))
        .collect();
    let measured_tile_labels = premeasure_tile_labels(
        &label_inputs,
        spec.tile_labels,
        &LabelMeasureEnv {
            family_refs: &family_refs,
            typo,
            value_fmt: spec.value_fmt.as_ref(),
            percent_fmt: spec.percent_fmt.as_ref(),
            fonts,
        },
        &mut missing_glyphs,
    )?;

    let (plot_box, maybe_too_small) = solve_treemap_plot_box(
        viewport,
        measured_legend.as_ref(),
        spacing,
        resolved_viewport,
        theme,
        &missing_glyphs,
    )?;
    if let Some(early) = maybe_too_small {
        return Ok(early);
    }

    let order = sort_indices(&raw_values, spec.sort);
    let sq_items: Vec<SquarifyItem> = order
        .iter()
        .map(|&decl_idx| SquarifyItem {
            index: decl_idx,
            share: accumulated.shares[decl_idx],
        })
        .collect();

    let laid_out_tiles = squarify(RectF64::from_rect(plot_box), &sq_items);
    let mut tile_rect_primitives = Vec::with_capacity(laid_out_tiles.len());
    let mut tile_text_primitives = Vec::new();
    let mut tiles_drawn = 0_usize;
    let mut min_tile_dim: Option<Pt> = None;
    let mut tile_outcomes = vec![TreemapLabelOutcome::Omitted; spec.items.len()];

    let tile_label_env = TileLabelEnv {
        typo,
        density,
        theme,
        family_refs: &family_refs,
        fonts,
    };
    for sq_tile in laid_out_tiles {
        let inset = inset_interior_gutters(sq_tile, density.tile_gap);
        let Some(tile_rect) = quantize_rect_inward(inset)? else {
            continue;
        };
        tiles_drawn += 1;
        let dim = tile_rect.width().min(tile_rect.height());
        min_tile_dim = Some(match min_tile_dim {
            Some(cur) => cur.min(dim),
            None => dim,
        });
        let decl_idx = sq_tile.index;
        let tile_color = item_colors[decl_idx];
        let tile_target = ChartTarget::Tile {
            group_index: None,
            item_index: decl_idx,
        };
        tile_rect_primitives.push(ChartPrimitive::tagged_one(
            ChartTag::target(
                tile_target.clone(),
                ChartPart::Shape,
                Some(ChartGeometryAnchor::Center(rect_center(
                    "treemap.tile.center",
                    tile_rect,
                )?)),
            ),
            ChartPrimitive::Rect {
                rect: tile_rect,
                radius: Pt::ZERO,
                fill: Some(tile_color),
                stroke: None,
            },
        ));
        if let Some(prepared) = measured_tile_labels[decl_idx].as_ref() {
            let outcome = try_emit_tile_label(
                tile_rect,
                tile_color,
                prepared,
                tile_target,
                &tile_label_env,
                &mut tile_text_primitives,
            )?;
            if let Some(slot) = tile_outcomes.get_mut(decl_idx) {
                *slot = outcome;
            }
        }
    }

    let mut legend_primitives = Vec::new();
    let mut external_legend_boxes = Vec::new();
    if let Some(legend) = measured_legend.as_ref() {
        legend.emit(
            &mut legend_primitives,
            Some(&mut external_legend_boxes),
            viewport,
            typo.legend_size,
            spacing,
            theme,
        )?;
    }

    let diagnostics =
        collect_treemap_diagnostics(viewport, &external_legend_boxes, &missing_glyphs);

    let tile_labels = if spec.tile_labels.is_none() {
        None
    } else {
        Some(build_label_breakdown(
            tile_outcomes
                .into_iter()
                .zip(spec.items.iter().zip(&accumulated.shares))
                .map(|(outcome, (item, &share))| (outcome, item.label.as_str(), share)),
        )?)
    };
    let treemap_stats = Some(ChartTreemapStats::new(ChartTreemapStatsInput {
        tiling: TreemapTiling::Squarified,
        groups: None,
        groups_drawn: None,
        tiles: spec.items.len(),
        tiles_drawn,
        group_labels: None,
        tile_labels,
        group_totals: None,
        min_tile_dim,
    })?);
    let legend_stats = measured_legend.as_ref().map(ExternalEdgeLegend::stats);

    // Paint order: tile Rects -> tile Texts -> external legend.
    let mut primitives = Vec::with_capacity(
        tile_rect_primitives.len() + tile_text_primitives.len() + legend_primitives.len(),
    );
    primitives.extend(tile_rect_primitives);
    primitives.extend(tile_text_primitives);
    ChartPrimitive::push_tagged(
        &mut primitives,
        ChartTag::Chrome(ChartChromeKind::Legend),
        legend_primitives,
    );

    Ok(ChartOutput {
        scene: ChartScene {
            viewport,
            plot_box,
            font_families: theme.font_families.clone(),
            primitives,
            zero_baseline: None,
            compact_mode: resolved_viewport.compact_mode(),
            clip_state: ChartClipState::Unclipped,
            domains: None,
            category_ticks: None,
            legend: legend_stats,
            value_labels: None,
            segment_labels: None,
            end_labels: None,
            stacked_area: None,
            polar: None,
            sankey: None,
            treemap: treemap_stats,
        },
        diagnostics,
    })
}

/// Renders a 2-level hierarchical `groupedTreemap` chart into a backend-neutral `ChartOutput`.
pub fn render_grouped_treemap(
    spec: &GroupedTreemapInput,
    viewport: ChartViewport,
    theme: &ChartTheme,
    fonts: &dyn FontMeasurer,
) -> Result<ChartOutput, ChartError> {
    let resolved_viewport = theme.resolve_viewport(viewport)?;

    if spec.show_group_totals && spec.tiling != TreemapTiling::Columns {
        return Err(ChartError::InvalidInput {
            field: "show_group_totals",
            message: "show_group_totals = true requires tiling = Columns".to_owned(),
        });
    }

    if spec.groups.is_empty() {
        return Err(ChartError::InvalidInput {
            field: "groups",
            message: "groups must not be empty".to_owned(),
        });
    }

    let mut owned_group_values: Vec<Vec<f64>> = Vec::with_capacity(spec.groups.len());
    let mut total_tiles = 0_usize;
    for (g_idx, group) in spec.groups.iter().enumerate() {
        validate_chart_text("groups", &format!("groups[{g_idx}].label"), &group.label)?;
        if group.items.is_empty() {
            return Err(ChartError::InvalidInput {
                field: "groups",
                message: format!("groups[{g_idx}].items must not be empty"),
            });
        }
        let mut item_vals = Vec::with_capacity(group.items.len());
        for (i_idx, item) in group.items.iter().enumerate() {
            validate_multiline_chart_text(
                "groups",
                &format!("groups[{g_idx}].items[{i_idx}].label"),
                &item.label,
            )?;
            if !item.value.is_finite() || item.value <= 0.0 {
                return Err(ChartError::InvalidInput {
                    field: "groups",
                    message: format!(
                        "groups[{g_idx}].items[{i_idx}].value must be finite and strictly positive (got {})",
                        item.value
                    ),
                });
            }
            item_vals.push(item.value);
            total_tiles += 1;
        }
        owned_group_values.push(item_vals);
    }

    let group_value_slices: Vec<&[f64]> = owned_group_values.iter().map(Vec::as_slice).collect();
    let accumulated = accumulate_grouped_treemap(&group_value_slices).map_err(|err| match err {
        GroupedTreemapAccumError::GroupSumOverflow {
            group_idx,
            item_idx,
        } => ChartError::InvalidInput {
            field: "groups",
            message: format!(
                "cumulative group sum at groups[{group_idx}].items[{item_idx}] overflows finite f64 range"
            ),
        },
        GroupedTreemapAccumError::WithinGroupShareUnderflow {
            group_idx,
            item_idx,
        } => ChartError::InvalidInput {
            field: "groups",
            message: format!(
                "groups[{group_idx}].items[{item_idx}] within-group share underflows to 0"
            ),
        },
        GroupedTreemapAccumError::GrandTotalOverflow { group_idx } => ChartError::InvalidInput {
            field: "groups",
            message: format!(
                "cumulative grand total sum at groups[{group_idx}] overflows finite f64 range"
            ),
        },
        GroupedTreemapAccumError::GroupShareUnderflow { group_idx } => ChartError::InvalidInput {
            field: "groups",
            message: format!("groups[{group_idx}] share underflows to 0"),
        },
        GroupedTreemapAccumError::GrandTotalItemShareUnderflow {
            group_idx,
            item_idx,
        } => ChartError::InvalidInput {
            field: "groups",
            message: format!(
                "groups[{group_idx}].items[{item_idx}] grand-total share underflows to 0"
            ),
        },
    })?;

    let group_colors: Vec<Rgba> = spec
        .groups
        .iter()
        .enumerate()
        .map(|(g_idx, group)| group.color.unwrap_or_else(|| palette_color(theme, g_idx)))
        .collect();

    let family_refs: Vec<&str> = theme.font_families.iter().map(String::as_str).collect();
    let typo = resolved_viewport.typography;
    let density_kind = ViewportDensity::from_resolved(resolved_viewport);
    let spacing = FrameSpacing::for_density(density_kind);
    let density = TreemapDensity::for_density(density_kind);

    let mut missing_glyphs = Vec::new();
    let legend_style = TextMeasureStyle {
        families: &family_refs,
        size: typo.legend_size,
        weight: LEGEND_WEIGHT,
        italic: false,
        letter_spacing: Pt::ZERO,
        tnum: false,
    };
    let measured_legend = measure_treemap_legend(
        TreemapLegendConfig {
            loc: spec.legend_loc,
            ncol: spec.legend_ncol,
            viewport,
            spacing,
        },
        spec.groups
            .iter()
            .zip(&group_colors)
            .map(|(group, &color)| (group.label.clone(), color)),
        &legend_style,
        fonts,
        &mut missing_glyphs,
    );

    let label_env = LabelMeasureEnv {
        family_refs: &family_refs,
        typo,
        value_fmt: spec.value_fmt.as_ref(),
        percent_fmt: spec.percent_fmt.as_ref(),
        fonts,
    };

    let group_header_inputs: Vec<(&str, f64, f64)> = spec
        .groups
        .iter()
        .enumerate()
        .map(|(g_idx, group)| {
            (
                group.label.as_str(),
                accumulated.group_sums[g_idx],
                accumulated.group_shares[g_idx],
            )
        })
        .collect();
    let measured_headers = premeasure_group_headers(
        &group_header_inputs,
        spec.group_labels,
        density,
        &label_env,
        &mut missing_glyphs,
    )?;

    let measured_group_totals: Option<Vec<MeasuredCandidate>> = if spec.show_group_totals {
        Some(premeasure_column_group_totals(
            &accumulated.group_sums,
            &label_env,
            &mut missing_glyphs,
        )?)
    } else {
        None
    };

    let mut measured_tile_labels_by_group = Vec::with_capacity(spec.groups.len());
    for (g_idx, group) in spec.groups.iter().enumerate() {
        let item_shares = match spec.tile_percent_base {
            TreemapPercentBase::Total => &accumulated.grand_total_item_shares[g_idx],
            TreemapPercentBase::Group => &accumulated.within_group_shares[g_idx],
        };
        let item_inputs: Vec<(&str, f64, f64)> = group
            .items
            .iter()
            .zip(item_shares)
            .map(|(item, &share)| (item.label.as_str(), item.value, share))
            .collect();
        measured_tile_labels_by_group.push(premeasure_tile_labels(
            &item_inputs,
            spec.tile_labels,
            &label_env,
            &mut missing_glyphs,
        )?);
    }

    let group_order = sort_indices(&accumulated.group_sums, spec.sort);
    let tile_label_env = TileLabelEnv {
        typo,
        density,
        theme,
        family_refs: &family_refs,
        fonts,
    };

    let mut rect_primitives = Vec::with_capacity(spec.groups.len() + total_tiles);
    let mut header_text_primitives = Vec::new();
    let mut tile_text_primitives = Vec::new();
    let mut groups_drawn = 0_usize;
    let mut tiles_drawn = 0_usize;
    let mut min_tile_dim: Option<Pt> = None;
    let mut group_outcomes = vec![TreemapLabelOutcome::Omitted; spec.groups.len()];
    let mut tile_outcomes: Vec<Vec<TreemapLabelOutcome>> = spec
        .groups
        .iter()
        .map(|g| vec![TreemapLabelOutcome::Omitted; g.items.len()])
        .collect();
    let mut group_totals_stats: Option<(usize, usize)> = None;

    let plot_box = match spec.tiling {
        TreemapTiling::Squarified => {
            let (plot_box, maybe_too_small) = solve_treemap_plot_box(
                viewport,
                measured_legend.as_ref(),
                spacing,
                resolved_viewport,
                theme,
                &missing_glyphs,
            )?;
            if let Some(early) = maybe_too_small {
                return Ok(early);
            }

            let sq_groups: Vec<SquarifyItem> = group_order
                .iter()
                .map(|&g_idx| SquarifyItem {
                    index: g_idx,
                    share: accumulated.group_shares[g_idx],
                })
                .collect();

            let laid_out_groups = squarify(RectF64::from_rect(plot_box), &sq_groups);
            let border_stroke = ChartStroke {
                color: theme.grid_color,
                width: pt_non_neg_from_f64("treemap.group_border_w", density.group_border_w)?,
                style: StrokeStyle::Solid,
            };

            for sq_group in laid_out_groups {
                let group_inset = inset_interior_gutters(sq_group, density.group_gap);
                let Some(group_rect) = quantize_rect_inward(group_inset)? else {
                    continue;
                };
                groups_drawn += 1;

                let g_idx = sq_group.index;
                let group_target = ChartTarget::TreemapGroup { group_index: g_idx };
                let gx = f64::from(group_rect.x().get());
                let gy = f64::from(group_rect.y().get());
                let gw = f64::from(group_rect.width().get());
                let gh = f64::from(group_rect.height().get());

                // Group card Rect: inset by 0.5 * group_border_w when w >= 2pt && h >= 2pt so stroke stays
                // strictly inside group bounds; otherwise omit only the border stroke and emit fill-only.
                if gw >= MIN_GROUP_BORDER_DIM_PT && gh >= MIN_GROUP_BORDER_DIM_PT {
                    let half_border = 0.5 * density.group_border_w;
                    let card_inset = RectF64 {
                        left: gx + half_border,
                        top: gy + half_border,
                        right: gx + gw - half_border,
                        bottom: gy + gh - half_border,
                    };
                    if let Some(card_rect) = quantize_rect_inward(card_inset)? {
                        rect_primitives.push(ChartPrimitive::tagged_one(
                            ChartTag::target(
                                group_target.clone(),
                                ChartPart::Shape,
                                Some(ChartGeometryAnchor::Center(rect_center(
                                    "treemap.group.center",
                                    card_rect,
                                )?)),
                            ),
                            ChartPrimitive::Rect {
                                rect: card_rect,
                                radius: Pt::ZERO,
                                fill: Some(theme.forecast_zone_fill),
                                stroke: Some(border_stroke),
                            },
                        ));
                    }
                } else {
                    rect_primitives.push(ChartPrimitive::tagged_one(
                        ChartTag::target(
                            group_target.clone(),
                            ChartPart::Shape,
                            Some(ChartGeometryAnchor::Center(rect_center(
                                "treemap.group.center",
                                group_rect,
                            )?)),
                        ),
                        ChartPrimitive::Rect {
                            rect: group_rect,
                            radius: Pt::ZERO,
                            fill: Some(theme.forecast_zone_fill),
                            stroke: None,
                        },
                    ));
                }

                let header_outcome = match measured_headers.headers[g_idx].as_ref() {
                    Some(prepared_hdr) => try_emit_group_header(
                        group_rect,
                        prepared_hdr,
                        measured_headers.header_h,
                        typo,
                        density,
                        theme,
                        &mut header_text_primitives,
                    )?,
                    None => TreemapLabelOutcome::Omitted,
                };
                if let Some(slot) = group_outcomes.get_mut(g_idx) {
                    *slot = header_outcome;
                }
                let header_reserved = match header_outcome {
                    TreemapLabelOutcome::Full | TreemapLabelOutcome::NameOnly => true,
                    TreemapLabelOutcome::Omitted => false,
                };

                let body_bounds = if header_reserved {
                    RectF64 {
                        left: gx + density.group_pad,
                        top: gy + measured_headers.header_h,
                        right: gx + gw - density.group_pad,
                        bottom: gy + gh - density.group_pad,
                    }
                } else {
                    let pad_x = density.group_pad.min(0.25 * gw);
                    let pad_y = density.group_pad.min(0.25 * gh);
                    RectF64 {
                        left: gx + pad_x,
                        top: gy + pad_y,
                        right: gx + gw - pad_x,
                        bottom: gy + gh - pad_y,
                    }
                };

                let group = &spec.groups[g_idx];
                let group_color = group_colors[g_idx];
                let item_order = sort_indices(&owned_group_values[g_idx], spec.sort);
                let sq_items: Vec<SquarifyItem> = item_order
                    .iter()
                    .map(|&i_idx| SquarifyItem {
                        index: i_idx,
                        share: accumulated.within_group_shares[g_idx][i_idx],
                    })
                    .collect();

                let laid_out_items = squarify(body_bounds, &sq_items);
                for sq_item in laid_out_items {
                    let item_inset = inset_interior_gutters(sq_item, density.tile_gap);
                    let Some(tile_rect) = quantize_rect_inward(item_inset)? else {
                        continue;
                    };
                    tiles_drawn += 1;
                    let dim = tile_rect.width().min(tile_rect.height());
                    min_tile_dim = Some(match min_tile_dim {
                        Some(cur) => cur.min(dim),
                        None => dim,
                    });
                    let i_idx = sq_item.index;
                    let tile_color = group.items[i_idx].color.unwrap_or(group_color);
                    let tile_target = ChartTarget::Tile {
                        group_index: Some(g_idx),
                        item_index: i_idx,
                    };
                    rect_primitives.push(ChartPrimitive::tagged_one(
                        ChartTag::target(
                            tile_target.clone(),
                            ChartPart::Shape,
                            Some(ChartGeometryAnchor::Center(rect_center(
                                "treemap.tile.center",
                                tile_rect,
                            )?)),
                        ),
                        ChartPrimitive::Rect {
                            rect: tile_rect,
                            radius: Pt::ZERO,
                            fill: Some(tile_color),
                            stroke: None,
                        },
                    ));
                    if let Some(prepared) = measured_tile_labels_by_group[g_idx][i_idx].as_ref() {
                        let outcome = try_emit_tile_label(
                            tile_rect,
                            tile_color,
                            prepared,
                            tile_target,
                            &tile_label_env,
                            &mut tile_text_primitives,
                        )?;
                        if let Some(slot) = tile_outcomes
                            .get_mut(g_idx)
                            .and_then(|row| row.get_mut(i_idx))
                        {
                            *slot = outcome;
                        }
                    }
                }
            }

            plot_box
        }
        TreemapTiling::Columns => {
            let vw = f64::from(viewport.width().get());
            let vh = f64::from(viewport.height().get());
            let mut margins = ExternalEdgeLegend::frame_margins(measured_legend.as_ref(), spacing);
            let horiz_left = margins.left;
            let horiz_right = (vw - margins.right).max(horiz_left);
            let horiz_w = horiz_right - horiz_left;
            let header_gap = density.group_gap;

            struct PlannedColumn {
                g_idx: usize,
                col_x: Pt,
                col_w: Pt,
                header: Option<FittedColumnHeader>,
                total_fits: bool,
            }

            let n_groups = group_order.len();
            let mut planned_columns = Vec::with_capacity(n_groups);
            let mut cum_share = 0.0_f64;
            let mut cursor_x = horiz_left;
            let mut max_header_h = 0.0_f64;
            let mut any_header_fitted = false;
            let mut max_total_h = 0.0_f64;
            let mut total_fitted_count = 0_usize;

            for (col_idx, &g_idx) in group_order.iter().enumerate() {
                cum_share += accumulated.group_shares[g_idx];
                let x1 = if col_idx + 1 == n_groups {
                    horiz_right
                } else {
                    (horiz_left + horiz_w * cum_share.clamp(0.0, 1.0)).clamp(cursor_x, horiz_right)
                };
                let col_tile = SquarifyTile {
                    index: g_idx,
                    raw_rect: RectF64 {
                        left: cursor_x,
                        top: 0.0,
                        right: x1,
                        bottom: 1.0,
                    },
                    outer_edges: OuterEdges {
                        left: col_idx == 0,
                        right: col_idx + 1 == n_groups,
                        top: true,
                        bottom: true,
                    },
                };
                cursor_x = x1;
                let inset = inset_interior_gutters(col_tile, density.group_gap);
                let Some((col_x_f32, col_w_f32)) =
                    quantize_span_inward("treemap.col_x", inset.left, inset.right)?
                else {
                    continue;
                };
                let col_x = Pt::new("treemap.col_x", col_x_f32)?;
                let col_w = Pt::non_negative("treemap.col_w", col_w_f32)?;
                let col_x_f64 = f64::from(col_x_f32);
                let col_w_f64 = f64::from(col_w_f32);

                let (fitted_header, outcome) = match measured_headers.headers[g_idx].as_ref() {
                    Some(prepared_hdr) => fit_column_group_header(
                        col_x_f64,
                        col_w_f64,
                        prepared_hdr,
                        &tile_label_env,
                    )?,
                    None => (None, TreemapLabelOutcome::Omitted),
                };
                if let Some(slot) = group_outcomes.get_mut(g_idx) {
                    *slot = outcome;
                }
                if let Some(ref fitted) = fitted_header {
                    any_header_fitted = true;
                    max_header_h = max_header_h.max(fitted.reserved_height());
                }

                let total_fits = if let Some(totals) = measured_group_totals.as_ref()
                    && let Some(total_cand) = totals.get(g_idx)
                    && column_candidate_fits_width(col_x_f64, col_w_f64, total_cand)?
                {
                    max_total_h =
                        max_total_h.max(total_cand.line_height() + 2.0 * LABEL_QUANT_MARGIN_PT);
                    total_fitted_count += 1;
                    true
                } else {
                    false
                };

                planned_columns.push(PlannedColumn {
                    g_idx,
                    col_x,
                    col_w,
                    header: fitted_header,
                    total_fits,
                });
            }

            if any_header_fitted {
                margins.top += max_header_h + header_gap;
            }
            if total_fitted_count > 0 {
                margins.bottom += max_total_h + header_gap;
            }

            let (plot_box, raw_plot_w, raw_plot_h, plot_too_small) =
                clamp_plot_box(vw, vh, margins, theme)?;
            let right_legend_too_tall_msg = measured_legend
                .as_ref()
                .and_then(|legend| legend.right_too_tall_message(viewport, spacing));
            if plot_too_small || right_legend_too_tall_msg.is_some() {
                let message = if plot_too_small {
                    format_chart_too_small_message(plot_box, raw_plot_w, raw_plot_h, theme)
                } else {
                    right_legend_too_tall_msg.unwrap_or_default()
                };
                return Ok(too_small_output(
                    viewport,
                    plot_box,
                    resolved_viewport,
                    theme,
                    message,
                    &missing_glyphs,
                ));
            }

            let plot_top = f64::from(plot_box.y().get());
            let plot_h = f64::from(plot_box.height().get());
            let plot_bottom = plot_top + plot_h;

            for col in planned_columns {
                groups_drawn += 1;
                let g_idx = col.g_idx;
                let col_x_f64 = f64::from(col.col_x.get());
                let col_w_f64 = f64::from(col.col_w.get());

                if let Some(ref fitted_header) = col.header {
                    emit_column_group_header(
                        col_x_f64,
                        plot_top,
                        header_gap,
                        fitted_header,
                        typo,
                        theme,
                        &mut header_text_primitives,
                    )?;
                }
                if col.total_fits
                    && let Some(total_cand) =
                        measured_group_totals.as_ref().and_then(|v| v.get(g_idx))
                {
                    emit_column_group_total(
                        col_x_f64,
                        plot_bottom + header_gap,
                        g_idx,
                        total_cand,
                        typo,
                        theme,
                        &mut header_text_primitives,
                    )?;
                }

                let group = &spec.groups[g_idx];
                let group_color = group_colors[g_idx];
                let item_order = sort_indices(&owned_group_values[g_idx], spec.sort);
                let item_count = item_order.len();
                let mut cum_y_share = 0.0_f64;
                let mut cursor_y = plot_top;

                for (k, &i_idx) in item_order.iter().enumerate() {
                    cum_y_share += accumulated.within_group_shares[g_idx][i_idx];
                    let y1 = if k + 1 == item_count {
                        plot_bottom
                    } else {
                        (plot_top + plot_h * cum_y_share.clamp(0.0, 1.0))
                            .clamp(cursor_y, plot_bottom)
                    };
                    let item_tile = SquarifyTile {
                        index: i_idx,
                        raw_rect: RectF64 {
                            left: col_x_f64,
                            top: cursor_y,
                            right: col_x_f64 + col_w_f64,
                            bottom: y1,
                        },
                        outer_edges: OuterEdges {
                            left: true,
                            right: true,
                            top: k == 0,
                            bottom: k + 1 == item_count,
                        },
                    };
                    cursor_y = y1;
                    let item_inset = inset_interior_gutters(item_tile, density.tile_gap);
                    let Some((tile_y_f32, tile_h_f32)) =
                        quantize_span_inward("treemap.y", item_inset.top, item_inset.bottom)?
                    else {
                        continue;
                    };
                    let tile_rect = Rect::new(
                        col.col_x,
                        Pt::new("treemap.y", tile_y_f32)?,
                        col.col_w,
                        Pt::non_negative("treemap.height", tile_h_f32)?,
                    )?;
                    tiles_drawn += 1;
                    let dim = tile_rect.width().min(tile_rect.height());
                    min_tile_dim = Some(match min_tile_dim {
                        Some(cur) => cur.min(dim),
                        None => dim,
                    });
                    let tile_color = group.items[i_idx].color.unwrap_or(group_color);
                    let tile_target = ChartTarget::Tile {
                        group_index: Some(g_idx),
                        item_index: i_idx,
                    };
                    rect_primitives.push(ChartPrimitive::tagged_one(
                        ChartTag::target(
                            tile_target.clone(),
                            ChartPart::Shape,
                            Some(ChartGeometryAnchor::Center(rect_center(
                                "treemap.tile.center",
                                tile_rect,
                            )?)),
                        ),
                        ChartPrimitive::Rect {
                            rect: tile_rect,
                            radius: Pt::ZERO,
                            fill: Some(tile_color),
                            stroke: None,
                        },
                    ));
                    if let Some(prepared) = measured_tile_labels_by_group[g_idx][i_idx].as_ref() {
                        let outcome = try_emit_tile_label(
                            tile_rect,
                            tile_color,
                            prepared,
                            tile_target,
                            &tile_label_env,
                            &mut tile_text_primitives,
                        )?;
                        if let Some(slot) = tile_outcomes
                            .get_mut(g_idx)
                            .and_then(|row| row.get_mut(i_idx))
                        {
                            *slot = outcome;
                        }
                    }
                }
            }

            if spec.show_group_totals {
                group_totals_stats = Some((total_fitted_count, spec.groups.len()));
            }
            plot_box
        }
    };

    let mut legend_primitives = Vec::new();
    let mut external_legend_boxes = Vec::new();
    if let Some(legend) = measured_legend.as_ref() {
        legend.emit(
            &mut legend_primitives,
            Some(&mut external_legend_boxes),
            viewport,
            typo.legend_size,
            spacing,
            theme,
        )?;
    }

    let diagnostics =
        collect_treemap_diagnostics(viewport, &external_legend_boxes, &missing_glyphs);

    let group_labels = if spec.group_labels.is_none() {
        None
    } else {
        Some(build_label_breakdown(
            group_outcomes
                .into_iter()
                .zip(spec.groups.iter().zip(&accumulated.group_shares))
                .map(|(outcome, (group, &share))| (outcome, group.label.as_str(), share)),
        )?)
    };
    let tile_labels = if spec.tile_labels.is_none() {
        None
    } else {
        Some(build_label_breakdown(
            tile_outcomes
                .into_iter()
                .zip(spec.groups.iter().zip(&accumulated.grand_total_item_shares))
                .flat_map(|(outcomes, (group, shares))| {
                    outcomes
                        .into_iter()
                        .zip(group.items.iter().zip(shares))
                        .map(|(outcome, (item, &share))| (outcome, item.label.as_str(), share))
                }),
        )?)
    };
    let treemap_stats = Some(ChartTreemapStats::new(ChartTreemapStatsInput {
        tiling: spec.tiling,
        groups: Some(spec.groups.len()),
        groups_drawn: Some(groups_drawn),
        tiles: total_tiles,
        tiles_drawn,
        group_labels,
        tile_labels,
        group_totals: group_totals_stats,
        min_tile_dim,
    })?);
    let legend_stats = measured_legend.as_ref().map(ExternalEdgeLegend::stats);

    // Paint order: group & child tile Rects -> group header Texts -> tile Texts -> external legend.
    let mut primitives = Vec::with_capacity(
        rect_primitives.len()
            + header_text_primitives.len()
            + tile_text_primitives.len()
            + legend_primitives.len(),
    );
    primitives.extend(rect_primitives);
    primitives.extend(header_text_primitives);
    primitives.extend(tile_text_primitives);
    ChartPrimitive::push_tagged(
        &mut primitives,
        ChartTag::Chrome(ChartChromeKind::Legend),
        legend_primitives,
    );

    Ok(ChartOutput {
        scene: ChartScene {
            viewport,
            plot_box,
            font_families: theme.font_families.clone(),
            primitives,
            zero_baseline: None,
            compact_mode: resolved_viewport.compact_mode(),
            clip_state: ChartClipState::Unclipped,
            domains: None,
            category_ticks: None,
            legend: legend_stats,
            value_labels: None,
            segment_labels: None,
            end_labels: None,
            stacked_area: None,
            polar: None,
            sankey: None,
            treemap: treemap_stats,
        },
        diagnostics,
    })
}

fn build_label_breakdown<'a>(
    outcomes: impl Iterator<Item = (TreemapLabelOutcome, &'a str, f64)>,
) -> Result<ChartTreemapLabelBreakdown, ChartError> {
    let mut full = 0_usize;
    let mut name_only = 0_usize;
    let mut omitted: Vec<(usize, &'a str, f64)> = Vec::new();
    for (decl_order, (outcome, label, share)) in outcomes.enumerate() {
        match outcome {
            TreemapLabelOutcome::Full => full += 1,
            TreemapLabelOutcome::NameOnly => name_only += 1,
            TreemapLabelOutcome::Omitted => omitted.push((decl_order, label, share)),
        }
    }
    let omitted_total = omitted.len();
    omitted.sort_by(|a, b| b.2.total_cmp(&a.2).then_with(|| a.0.cmp(&b.0)));
    let mut top_omitted = Vec::with_capacity(omitted_total.min(MAX_TREEMAP_OMITTED_PREVIEW));
    for &(_, label, share) in omitted.iter().take(MAX_TREEMAP_OMITTED_PREVIEW) {
        top_omitted.push(ChartTreemapOmittedLabel::new(label.to_owned(), share)?);
    }
    ChartTreemapLabelBreakdown::new(full, name_only, omitted_total, top_omitted)
}

fn palette_color(theme: &ChartTheme, decl_idx: usize) -> Rgba {
    theme
        .series
        .get(decl_idx % theme.series.len())
        .copied()
        .unwrap_or(theme.label_color)
}

fn sort_indices(values: &[f64], sort: TreemapSort) -> Vec<usize> {
    let mut order: Vec<usize> = (0..values.len()).collect();
    match sort {
        TreemapSort::Descending => {
            order.sort_by(|&a, &b| values[b].total_cmp(&values[a]).then_with(|| a.cmp(&b)));
        }
        TreemapSort::None => {}
    }
    order
}

/// Computes deterministic squarified visual rank per authored declaration index
/// (`ranks[decl_idx] = visual_rank`), inverting `sort_indices` with identical equal-value
/// ascending `decl_idx` tie-breaking.
pub(crate) fn treemap_layout_ranks(values: &[f64], sort: TreemapSort) -> Vec<usize> {
    let order = sort_indices(values, sort);
    let mut ranks = vec![0_usize; values.len()];
    for (visual_rank, &decl_idx) in order.iter().enumerate() {
        if let Some(slot) = ranks.get_mut(decl_idx) {
            *slot = visual_rank;
        }
    }
    ranks
}

struct TreemapLegendConfig {
    loc: Option<TreemapLegendLoc>,
    ncol: Option<NonZeroUsize>,
    viewport: ChartViewport,
    spacing: FrameSpacing,
}

fn measure_treemap_legend(
    cfg: TreemapLegendConfig,
    items: impl IntoIterator<Item = (String, Rgba)>,
    legend_style: &TextMeasureStyle<'_>,
    fonts: &dyn FontMeasurer,
    missing_glyphs: &mut Vec<MissingGlyph>,
) -> Option<ExternalEdgeLegend> {
    let visible_loc = match cfg.loc.unwrap_or(TreemapLegendLoc::None) {
        TreemapLegendLoc::None => return None,
        TreemapLegendLoc::Top => ChartExternalLegendLoc::Top,
        TreemapLegendLoc::Bottom => ChartExternalLegendLoc::Bottom,
        TreemapLegendLoc::Right => ChartExternalLegendLoc::Right,
    };
    let entries: Vec<LegendEntry> = items
        .into_iter()
        .map(|(label, color)| LegendEntry {
            label,
            color,
            swatch: LegendSwatch::Box,
        })
        .collect();
    Some(ExternalEdgeLegend::measure(
        ExternalEdgeLegendSpec {
            loc: visible_loc,
            entries,
            explicit_ncol: cfg.ncol,
        },
        cfg.viewport,
        cfg.spacing,
        legend_style,
        fonts,
        missing_glyphs,
    ))
}

fn solve_treemap_plot_box(
    viewport: ChartViewport,
    measured_legend: Option<&ExternalEdgeLegend>,
    spacing: FrameSpacing,
    resolved_viewport: ResolvedChartViewport,
    theme: &ChartTheme,
    missing_glyphs: &[MissingGlyph],
) -> Result<(Rect, Option<ChartOutput>), ChartError> {
    let vw = f64::from(viewport.width().get());
    let vh = f64::from(viewport.height().get());
    let margins = ExternalEdgeLegend::frame_margins(measured_legend, spacing);
    let (plot_box, raw_plot_w, raw_plot_h, plot_too_small) =
        clamp_plot_box(vw, vh, margins, theme)?;

    let right_legend_too_tall_msg =
        measured_legend.and_then(|legend| legend.right_too_tall_message(viewport, spacing));

    if plot_too_small || right_legend_too_tall_msg.is_some() {
        let message = if plot_too_small {
            format_chart_too_small_message(plot_box, raw_plot_w, raw_plot_h, theme)
        } else {
            right_legend_too_tall_msg.unwrap_or_default()
        };
        let early = too_small_output(
            viewport,
            plot_box,
            resolved_viewport,
            theme,
            message,
            missing_glyphs,
        );
        return Ok((plot_box, Some(early)));
    }

    Ok((plot_box, None))
}

fn collect_treemap_diagnostics(
    viewport: ChartViewport,
    external_legend_boxes: &[ExternalLegendBox],
    missing_glyphs: &[MissingGlyph],
) -> Vec<ChartDiagnostic> {
    let mut diagnostics = Vec::new();
    let viewport_aabb = Aabb::from_viewport(viewport);
    let mut legend_oob = CollisionDetailList::default();
    for entry in external_legend_boxes {
        if Aabb::from_rect(entry.rect).exceeds(viewport_aabb) {
            legend_oob.record(|| quote_collision_text(&entry.label));
        }
    }
    if legend_oob.count() > 0 {
        let n = legend_oob.count();
        let unit = if n == 1 {
            "legend entry"
        } else {
            "legend entries"
        };
        diagnostics.push(ChartDiagnostic {
            code: DiagnosticCode::ChartLabelCollision,
            severity: Severity::Error,
            message: format!(
                "treemap chart labels collide ({n} {unit} outside chart bounds{})",
                legend_oob.suffix()
            ),
        });
    }
    if let Some(missing_msg) = format_missing_glyphs_message(missing_glyphs) {
        diagnostics.push(ChartDiagnostic {
            code: DiagnosticCode::MissingGlyph,
            severity: Severity::Error,
            message: missing_msg,
        });
    }
    diagnostics
}

fn too_small_output(
    viewport: ChartViewport,
    plot_box: Rect,
    resolved_viewport: ResolvedChartViewport,
    theme: &ChartTheme,
    message: String,
    missing_glyphs: &[MissingGlyph],
) -> ChartOutput {
    let mut diagnostics = vec![ChartDiagnostic {
        code: DiagnosticCode::ChartTooSmall,
        severity: Severity::Error,
        message,
    }];
    if let Some(missing_msg) = format_missing_glyphs_message(missing_glyphs) {
        diagnostics.push(ChartDiagnostic {
            code: DiagnosticCode::MissingGlyph,
            severity: Severity::Error,
            message: missing_msg,
        });
    }
    ChartOutput {
        scene: ChartScene {
            viewport,
            plot_box,
            font_families: theme.font_families.clone(),
            primitives: Vec::new(),
            zero_baseline: None,
            compact_mode: resolved_viewport.compact_mode(),
            clip_state: ChartClipState::Unclipped,
            domains: None,
            category_ticks: None,
            legend: None,
            value_labels: None,
            segment_labels: None,
            end_labels: None,
            stacked_area: None,
            polar: None,
            sankey: None,
            treemap: None,
        },
        diagnostics,
    }
}
