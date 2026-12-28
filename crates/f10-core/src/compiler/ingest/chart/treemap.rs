//! Pass 1 validation for `treemap` and `groupedTreemap` chart presets.

use super::common::{
    check_formatted_value, validate_finite_f64, validate_legend_ncol,
    validate_multiline_non_blank_text, validate_non_blank_text, validate_optional_color_spec,
    validate_optional_value_fmt,
};
use super::{
    ValidatedGroupedTreemap, ValidatedTreemap, ValidatedTreemapGroup, ValidatedTreemapItem,
};
use crate::charts::treemap::{
    GroupedTreemapAccumError, TreemapItemAccumErrorKind, accumulate_grouped_treemap,
    accumulate_treemap_items,
};
use crate::compiler::ingest::validate::ActiveTheme;
use crate::error::F10Error;
use crate::spec::{
    GroupedTreemapSpec, TreemapItemSpec, TreemapPercentBase, TreemapSpec, TreemapTiling,
};

fn validate_treemap_items(
    raw_items: &[TreemapItemSpec],
    preset_name: &'static str,
    items_path: &str,
    active_theme: ActiveTheme<'_>,
) -> Result<(Vec<ValidatedTreemapItem>, Vec<f64>), F10Error> {
    let mut items = Vec::with_capacity(raw_items.len());
    let mut values = Vec::with_capacity(raw_items.len());
    for (idx, item) in raw_items.iter().enumerate() {
        let item_path = format!("{items_path}[{idx}]");
        validate_multiline_non_blank_text(
            &item.label,
            "item label",
            &format!("{item_path}.label"),
        )?;
        let val_path = format!("{item_path}.value");
        let value = validate_finite_f64(item.value, &val_path)?;
        if value <= 0.0 {
            return Err(F10Error::InvalidChart {
                ast_path: val_path,
                reason: format!(
                    "{preset_name} item `value` ({value}) must be strictly greater than 0"
                ),
            });
        }
        let color =
            validate_optional_color_spec(item.color.as_deref(), active_theme, &item_path, "color")?;
        values.push(value);
        items.push(ValidatedTreemapItem {
            label: item.label.clone(),
            value,
            color,
        });
    }
    Ok((items, values))
}

pub(super) fn validate_treemap(
    spec: &TreemapSpec,
    spec_path: &str,
    active_theme: ActiveTheme<'_>,
) -> Result<ValidatedTreemap, F10Error> {
    let items_path = format!("{spec_path}.items");
    if spec.items.is_empty() {
        return Err(F10Error::InvalidChart {
            ast_path: items_path,
            reason: "treemap `items` must not be empty".to_owned(),
        });
    }

    let (items, values) =
        validate_treemap_items(&spec.items, "treemap", &items_path, active_theme)?;

    let accumulated = accumulate_treemap_items(&values).map_err(|err| {
        let val_path = format!("{items_path}[{}].value", err.item_idx);
        let reason = match err.kind {
            TreemapItemAccumErrorKind::SumOverflow => format!(
                "treemap cumulative item sum at item {} overflows finite f64 range",
                err.item_idx
            ),
            TreemapItemAccumErrorKind::ShareUnderflow => format!(
                "treemap item {} share underflows to 0 relative to total",
                err.item_idx
            ),
        };
        F10Error::InvalidChart {
            ast_path: val_path,
            reason,
        }
    })?;

    let value_fmt =
        validate_optional_value_fmt(spec.value_fmt.as_deref(), "valueFmt", spec_path, |parsed| {
            for (idx, item) in items.iter().enumerate() {
                check_formatted_value(parsed.format(item.value), "valueFmt", || {
                    format!("{items_path}[{idx}].value")
                })?;
            }
            Ok(())
        })?;

    let percent_fmt = validate_optional_value_fmt(
        spec.percent_fmt.as_deref(),
        "percentFmt",
        spec_path,
        |parsed| {
            for (idx, &share) in accumulated.shares.iter().enumerate() {
                check_formatted_value(parsed.format(share), "percentFmt", || {
                    format!("{items_path}[{idx}].value")
                })?;
            }
            Ok(())
        },
    )?;

    let legend_ncol = validate_legend_ncol(spec.legend_ncol, spec_path)?;

    Ok(ValidatedTreemap {
        items,
        sort: spec.sort,
        value_fmt,
        percent_fmt,
        tile_labels: spec.tile_labels,
        legend_loc: spec.legend_loc,
        legend_ncol,
    })
}

pub(super) fn validate_grouped_treemap(
    spec: &GroupedTreemapSpec,
    spec_path: &str,
    active_theme: ActiveTheme<'_>,
) -> Result<ValidatedGroupedTreemap, F10Error> {
    if spec.show_group_totals && spec.tiling != TreemapTiling::Columns {
        return Err(F10Error::InvalidChart {
            ast_path: format!("{spec_path}.showGroupTotals"),
            reason: "groupedTreemap `showGroupTotals: true` requires `tiling: \"columns\"`"
                .to_owned(),
        });
    }

    let groups_path = format!("{spec_path}.groups");
    if spec.groups.is_empty() {
        return Err(F10Error::InvalidChart {
            ast_path: groups_path,
            reason: "groupedTreemap `groups` must not be empty".to_owned(),
        });
    }

    let mut groups = Vec::with_capacity(spec.groups.len());
    let mut group_values: Vec<Vec<f64>> = Vec::with_capacity(spec.groups.len());
    for (g_idx, group) in spec.groups.iter().enumerate() {
        let group_path = format!("{groups_path}[{g_idx}]");
        validate_non_blank_text(&group.label, "group label", &format!("{group_path}.label"))?;

        let items_path = format!("{group_path}.items");
        if group.items.is_empty() {
            return Err(F10Error::InvalidChart {
                ast_path: items_path,
                reason: format!("groupedTreemap `groups[{g_idx}].items` must not be empty"),
            });
        }

        let (items, values) =
            validate_treemap_items(&group.items, "groupedTreemap", &items_path, active_theme)?;
        let color = validate_optional_color_spec(
            group.color.as_deref(),
            active_theme,
            &group_path,
            "color",
        )?;

        group_values.push(values);
        groups.push(ValidatedTreemapGroup {
            label: group.label.clone(),
            items,
            color,
        });
    }

    let group_value_slices: Vec<&[f64]> = group_values.iter().map(Vec::as_slice).collect();
    let accumulated = accumulate_grouped_treemap(&group_value_slices).map_err(|err| match err {
        GroupedTreemapAccumError::GroupSumOverflow {
            group_idx,
            item_idx,
        } => F10Error::InvalidChart {
            ast_path: format!("{groups_path}[{group_idx}].items[{item_idx}].value"),
            reason: format!(
                "groupedTreemap cumulative sum for group {group_idx} at item {item_idx} overflows finite f64 range"
            ),
        },
        GroupedTreemapAccumError::WithinGroupShareUnderflow {
            group_idx,
            item_idx,
        } => F10Error::InvalidChart {
            ast_path: format!("{groups_path}[{group_idx}].items[{item_idx}].value"),
            reason: format!(
                "groupedTreemap item {item_idx} in group {group_idx} within-group share underflows to 0"
            ),
        },
        GroupedTreemapAccumError::GrandTotalOverflow { group_idx } => F10Error::InvalidChart {
            ast_path: format!("{groups_path}[{group_idx}]"),
            reason: format!(
                "groupedTreemap cumulative grand total at group {group_idx} overflows finite f64 range"
            ),
        },
        GroupedTreemapAccumError::GroupShareUnderflow { group_idx } => F10Error::InvalidChart {
            ast_path: format!("{groups_path}[{group_idx}]"),
            reason: format!(
                "groupedTreemap group {group_idx} share underflows to 0 relative to grand total"
            ),
        },
        GroupedTreemapAccumError::GrandTotalItemShareUnderflow {
            group_idx,
            item_idx,
        } => F10Error::InvalidChart {
            ast_path: format!("{groups_path}[{group_idx}].items[{item_idx}].value"),
            reason: format!(
                "groupedTreemap item {item_idx} in group {group_idx} share underflows to 0 relative to grand total"
            ),
        },
    })?;

    let value_fmt =
        validate_optional_value_fmt(spec.value_fmt.as_deref(), "valueFmt", spec_path, |parsed| {
            for (g_idx, (group, &group_sum)) in
                groups.iter().zip(&accumulated.group_sums).enumerate()
            {
                for (i_idx, item) in group.items.iter().enumerate() {
                    check_formatted_value(parsed.format(item.value), "valueFmt", || {
                        format!("{groups_path}[{g_idx}].items[{i_idx}].value")
                    })?;
                }
                check_formatted_value(parsed.format(group_sum), "valueFmt", || {
                    format!("{groups_path}[{g_idx}]")
                })?;
            }
            Ok(())
        })?;

    let item_share_matrix = match spec.tile_percent_base {
        TreemapPercentBase::Total => &accumulated.grand_total_item_shares,
        TreemapPercentBase::Group => &accumulated.within_group_shares,
    };
    let percent_fmt = validate_optional_value_fmt(
        spec.percent_fmt.as_deref(),
        "percentFmt",
        spec_path,
        |parsed| {
            for (g_idx, (&group_share, item_shares)) in accumulated
                .group_shares
                .iter()
                .zip(item_share_matrix)
                .enumerate()
            {
                check_formatted_value(parsed.format(group_share), "percentFmt", || {
                    format!("{groups_path}[{g_idx}]")
                })?;
                for (i_idx, &item_share) in item_shares.iter().enumerate() {
                    check_formatted_value(parsed.format(item_share), "percentFmt", || {
                        format!("{groups_path}[{g_idx}].items[{i_idx}].value")
                    })?;
                }
            }
            Ok(())
        },
    )?;

    let legend_ncol = validate_legend_ncol(spec.legend_ncol, spec_path)?;

    Ok(ValidatedGroupedTreemap {
        groups,
        tiling: spec.tiling,
        sort: spec.sort,
        value_fmt,
        percent_fmt,
        tile_labels: spec.tile_labels,
        tile_percent_base: spec.tile_percent_base,
        group_labels: spec.group_labels,
        show_group_totals: spec.show_group_totals,
        legend_loc: spec.legend_loc,
        legend_ncol,
    })
}
