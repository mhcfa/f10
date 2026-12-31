//! Pass 1 validation for `sankey` staged flow diagram charts.

use super::common::{
    check_formatted_value, validate_finite_f64, validate_multiline_non_blank_text,
    validate_non_blank_text, validate_optional_multiline_non_blank_text,
    validate_optional_value_fmt,
};
use super::{ValidatedSankey, ValidatedSankeyLink, ValidatedSankeyNode, ValidatedSankeyStage};
use crate::charts::sankey::{
    SankeyTopoLink, SankeyTopoNode, SankeyTopologyError, validate_sankey_topology,
};
use crate::compiler::ingest::validate::{
    ActiveTheme, validate_optional_color_spec, validate_unit_interval,
};
use crate::error::F10Error;
use crate::spec::SankeySpec;

pub(super) fn validate_sankey(
    spec: &SankeySpec,
    spec_path: &str,
    active_theme: ActiveTheme<'_>,
) -> Result<ValidatedSankey, F10Error> {
    let stages_path = format!("{spec_path}.stages");
    if spec.stages.len() < 2 {
        return Err(F10Error::InvalidChart {
            ast_path: stages_path,
            reason: format!(
                "sankey `stages` must contain at least 2 stages (got {})",
                spec.stages.len()
            ),
        });
    }

    let mut validated_stages = Vec::with_capacity(spec.stages.len());
    let mut topo_stages: Vec<Vec<SankeyTopoNode<'_>>> = Vec::with_capacity(spec.stages.len());

    for (s_idx, stage) in spec.stages.iter().enumerate() {
        let stage_path = format!("{stages_path}[{s_idx}]");
        let stage_label = validate_optional_multiline_non_blank_text(
            stage.label.as_deref(),
            "stage label",
            &format!("{stage_path}.label"),
        )?;

        let nodes_path = format!("{stage_path}.nodes");
        if stage.nodes.is_empty() {
            return Err(F10Error::InvalidChart {
                ast_path: nodes_path,
                reason: format!("sankey `stages[{s_idx}].nodes` must not be empty"),
            });
        }

        let mut validated_nodes = Vec::with_capacity(stage.nodes.len());
        let mut topo_row = Vec::with_capacity(stage.nodes.len());
        for (n_idx, node) in stage.nodes.iter().enumerate() {
            let node_path = format!("{nodes_path}[{n_idx}]");
            validate_non_blank_text(&node.id, "node id", &format!("{node_path}.id"))?;
            validate_multiline_non_blank_text(
                &node.label,
                "node label",
                &format!("{node_path}.label"),
            )?;
            let color = validate_optional_color_spec(
                node.color.as_deref(),
                active_theme,
                &node_path,
                "color",
            )?;
            let value = match node.value {
                Some(raw) => {
                    let val_path = format!("{node_path}.value");
                    let v = validate_finite_f64(raw, &val_path)?;
                    if v <= 0.0 {
                        return Err(F10Error::InvalidChart {
                            ast_path: val_path,
                            reason: format!(
                                "sankey node `value` ({v}) must be strictly greater than 0"
                            ),
                        });
                    }
                    Some(v)
                }
                None => None,
            };

            topo_row.push(SankeyTopoNode {
                id: &node.id,
                explicit_value: value,
            });
            validated_nodes.push(ValidatedSankeyNode {
                id: node.id.clone(),
                label: node.label.clone(),
                color,
                value,
            });
        }

        topo_stages.push(topo_row);
        validated_stages.push(ValidatedSankeyStage {
            label: stage_label,
            nodes: validated_nodes,
        });
    }

    let links_path = format!("{spec_path}.links");
    if spec.links.is_empty() {
        return Err(F10Error::InvalidChart {
            ast_path: links_path,
            reason: "sankey `links` must not be empty".to_owned(),
        });
    }

    let mut validated_links = Vec::with_capacity(spec.links.len());
    let mut topo_links = Vec::with_capacity(spec.links.len());
    for (l_idx, link) in spec.links.iter().enumerate() {
        let link_path = format!("{links_path}[{l_idx}]");
        validate_non_blank_text(&link.source, "link source", &format!("{link_path}.source"))?;
        validate_non_blank_text(&link.target, "link target", &format!("{link_path}.target"))?;
        let val_path = format!("{link_path}.value");
        let value = validate_finite_f64(link.value, &val_path)?;
        if value <= 0.0 {
            return Err(F10Error::InvalidChart {
                ast_path: val_path,
                reason: format!("sankey link `value` ({value}) must be strictly greater than 0"),
            });
        }
        let color =
            validate_optional_color_spec(link.color.as_deref(), active_theme, &link_path, "color")?;

        topo_links.push(SankeyTopoLink {
            source: &link.source,
            target: &link.target,
            value,
        });
        validated_links.push(ValidatedSankeyLink {
            source: link.source.clone(),
            target: link.target.clone(),
            value,
            color,
        });
    }

    let topo = validate_sankey_topology(&topo_stages, &topo_links)
        .map_err(|err| topo_err_to_f10_err(err, &stages_path, &links_path))?;

    let fill_opacity = match spec.fill_opacity {
        Some(raw) => Some(validate_unit_interval(
            raw,
            &format!("{spec_path}.fillOpacity"),
        )?),
        None => None,
    };

    let value_fmt =
        validate_optional_value_fmt(spec.value_fmt.as_deref(), "valueFmt", spec_path, |parsed| {
            for node in &topo.nodes {
                check_formatted_value(parsed.format(node.value), "valueFmt", || {
                    format!("{stages_path}[{}].nodes[{}]", node.stage_idx, node.row_idx)
                })?;
            }
            Ok(())
        })?;

    let percent_fmt = validate_optional_value_fmt(
        spec.percent_fmt.as_deref(),
        "percentFmt",
        spec_path,
        |parsed| {
            for node in &topo.nodes {
                check_formatted_value(parsed.format(node.share), "percentFmt", || {
                    format!("{stages_path}[{}].nodes[{}]", node.stage_idx, node.row_idx)
                })?;
            }
            Ok(())
        },
    )?;

    Ok(ValidatedSankey {
        stages: validated_stages,
        links: validated_links,
        value_fmt,
        percent_fmt,
        node_labels: spec.node_labels,
        link_color_mode: spec.link_color_mode,
        fill_opacity,
    })
}

fn topo_err_to_f10_err(err: SankeyTopologyError, stages_path: &str, links_path: &str) -> F10Error {
    match err {
        SankeyTopologyError::TooFewStages { count } => F10Error::InvalidChart {
            ast_path: stages_path.to_owned(),
            reason: format!("sankey `stages` must contain at least 2 stages (got {count})"),
        },
        SankeyTopologyError::EmptyStage { stage_idx } => F10Error::InvalidChart {
            ast_path: format!("{stages_path}[{stage_idx}].nodes"),
            reason: format!("sankey `stages[{stage_idx}].nodes` must not be empty"),
        },
        SankeyTopologyError::EmptyLinks => F10Error::InvalidChart {
            ast_path: links_path.to_owned(),
            reason: "sankey `links` must not be empty".to_owned(),
        },
        SankeyTopologyError::DuplicateNodeId {
            stage_idx,
            node_idx,
            id,
        } => F10Error::InvalidChart {
            ast_path: format!("{stages_path}[{stage_idx}].nodes[{node_idx}].id"),
            reason: format!("sankey duplicate node `id` `{id}`"),
        },
        SankeyTopologyError::NonFiniteNodeValue {
            stage_idx,
            node_idx,
            value,
        } => F10Error::InvalidValue {
            ast_path: format!("{stages_path}[{stage_idx}].nodes[{node_idx}].value"),
            reason: format!("value ({value}) must be finite"),
        },
        SankeyTopologyError::NonPositiveNodeValue {
            stage_idx,
            node_idx,
            value,
        } => F10Error::InvalidChart {
            ast_path: format!("{stages_path}[{stage_idx}].nodes[{node_idx}].value"),
            reason: format!("sankey node `value` ({value}) must be strictly greater than 0"),
        },
        SankeyTopologyError::NonFiniteLinkValue { link_idx, value } => F10Error::InvalidValue {
            ast_path: format!("{links_path}[{link_idx}].value"),
            reason: format!("value ({value}) must be finite"),
        },
        SankeyTopologyError::NonPositiveLinkValue { link_idx, value } => F10Error::InvalidChart {
            ast_path: format!("{links_path}[{link_idx}].value"),
            reason: format!("sankey link `value` ({value}) must be strictly greater than 0"),
        },
        SankeyTopologyError::UnknownLinkSource { link_idx, source } => F10Error::InvalidChart {
            ast_path: format!("{links_path}[{link_idx}].source"),
            reason: format!("sankey link `source` `{source}` does not match any declared node id"),
        },
        SankeyTopologyError::UnknownLinkTarget { link_idx, target } => F10Error::InvalidChart {
            ast_path: format!("{links_path}[{link_idx}].target"),
            reason: format!("sankey link `target` `{target}` does not match any declared node id"),
        },
        SankeyTopologyError::NonForwardLink {
            link_idx,
            source,
            source_stage,
            target,
            target_stage,
            kind,
        } => F10Error::InvalidChart {
            ast_path: format!("{links_path}[{link_idx}]"),
            reason: format!(
                "sankey link is a forbidden {} (`{source}` at stage {source_stage} -> `{target}` at stage {target_stage}); source stage must be strictly less than target stage",
                kind.as_str(),
            ),
        },
        SankeyTopologyError::DuplicateLink {
            link_idx,
            source,
            target,
        } => F10Error::InvalidChart {
            ast_path: format!("{links_path}[{link_idx}]"),
            reason: format!("sankey duplicate link from `{source}` to `{target}`"),
        },
        SankeyTopologyError::LinkSumOverflow {
            link_idx,
            endpoint,
            node_id,
        } => F10Error::InvalidChart {
            ast_path: format!("{links_path}[{link_idx}].value"),
            reason: format!("sankey link overflows finite f64 {endpoint} sum for node `{node_id}`"),
        },
        SankeyTopologyError::IsolatedNode {
            stage_idx,
            node_idx,
            id,
        } => F10Error::InvalidChart {
            ast_path: format!("{stages_path}[{stage_idx}].nodes[{node_idx}]"),
            reason: format!("sankey node `{id}` is isolated (must have at least one link)"),
        },
        SankeyTopologyError::NodeValueBelowFlow {
            stage_idx,
            node_idx,
            id,
            explicit_value,
            flow_value,
        } => F10Error::InvalidChart {
            ast_path: format!("{stages_path}[{stage_idx}].nodes[{node_idx}].value"),
            reason: format!(
                "sankey node `{id}` explicit `value` ({explicit_value}) must be >= max(sum_in, sum_out) ({flow_value})"
            ),
        },
        SankeyTopologyError::StageSumOverflow {
            stage_idx,
            node_idx,
        } => F10Error::InvalidChart {
            ast_path: format!("{stages_path}[{stage_idx}].nodes[{node_idx}]"),
            reason: format!(
                "sankey stage {stage_idx} cumulative sum overflows finite f64 range at node {node_idx}"
            ),
        },
        SankeyTopologyError::TotalInflowOverflow {
            stage_idx,
            node_idx,
        } => F10Error::InvalidChart {
            ast_path: format!("{stages_path}[{stage_idx}].nodes[{node_idx}]"),
            reason: "sankey total inflow sum overflows finite f64 range".to_owned(),
        },
        SankeyTopologyError::NodeShareUnderflow {
            stage_idx,
            node_idx,
            id,
        } => F10Error::InvalidChart {
            ast_path: format!("{stages_path}[{stage_idx}].nodes[{node_idx}]"),
            reason: format!("sankey node `{id}` share underflows to 0 relative to total inflow"),
        },
        SankeyTopologyError::LinkRatioUnderflow { link_idx } => F10Error::InvalidChart {
            ast_path: format!("{links_path}[{link_idx}].value"),
            reason: "sankey link value ratio underflows to 0 relative to maximum stage sum"
                .to_owned(),
        },
    }
}
