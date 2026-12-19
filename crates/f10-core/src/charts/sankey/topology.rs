//! Shared Sankey DAG topology & flow-accumulation validator reused by Pass 1 ingest and Pass 3 rendering.

use indexmap::{IndexMap, IndexSet};

use crate::charts::scales::normalize_f64_zero;

/// Lightweight borrowed node descriptor passed to `validate_sankey_topology`.
#[derive(Debug, Clone, Copy)]
pub(crate) struct SankeyTopoNode<'a> {
    pub(crate) id: &'a str,
    pub(crate) explicit_value: Option<f64>,
}

/// Lightweight borrowed link descriptor passed to `validate_sankey_topology`.
#[derive(Debug, Clone, Copy)]
pub(crate) struct SankeyTopoLink<'a> {
    pub(crate) source: &'a str,
    pub(crate) target: &'a str,
    pub(crate) value: f64,
}

/// Classification of a forbidden link violating `source.stage < target.stage`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum NonForwardLinkKind {
    SelfLoop,
    SameStage,
    Backward,
}

impl NonForwardLinkKind {
    pub(crate) const fn as_str(self) -> &'static str {
        match self {
            Self::SelfLoop => "self-loop",
            Self::SameStage => "same-stage link",
            Self::Backward => "backward link",
        }
    }
}

/// Structured topology / accumulation failure mapped to `F10Error` (Pass 1) or `ChartError` (Pass 3).
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum SankeyTopologyError {
    TooFewStages {
        count: usize,
    },
    EmptyStage {
        stage_idx: usize,
    },
    EmptyLinks,
    DuplicateNodeId {
        stage_idx: usize,
        node_idx: usize,
        id: String,
    },
    NonFiniteNodeValue {
        stage_idx: usize,
        node_idx: usize,
        value: f64,
    },
    NonPositiveNodeValue {
        stage_idx: usize,
        node_idx: usize,
        value: f64,
    },
    NonFiniteLinkValue {
        link_idx: usize,
        value: f64,
    },
    NonPositiveLinkValue {
        link_idx: usize,
        value: f64,
    },
    UnknownLinkSource {
        link_idx: usize,
        source: String,
    },
    UnknownLinkTarget {
        link_idx: usize,
        target: String,
    },
    NonForwardLink {
        link_idx: usize,
        source: String,
        source_stage: usize,
        target: String,
        target_stage: usize,
        kind: NonForwardLinkKind,
    },
    DuplicateLink {
        link_idx: usize,
        source: String,
        target: String,
    },
    LinkSumOverflow {
        link_idx: usize,
        endpoint: &'static str,
        node_id: String,
    },
    IsolatedNode {
        stage_idx: usize,
        node_idx: usize,
        id: String,
    },
    NodeValueBelowFlow {
        stage_idx: usize,
        node_idx: usize,
        id: String,
        explicit_value: f64,
        flow_value: f64,
    },
    StageSumOverflow {
        stage_idx: usize,
        node_idx: usize,
    },
    TotalInflowOverflow {
        stage_idx: usize,
        node_idx: usize,
    },
    NodeShareUnderflow {
        stage_idx: usize,
        node_idx: usize,
        id: String,
    },
    LinkRatioUnderflow {
        link_idx: usize,
    },
}

/// Resolved dense node metadata in stage-major declaration order (`0..N`).
#[derive(Debug, Clone)]
pub(crate) struct TopoNode {
    pub(crate) stage_idx: usize,
    pub(crate) row_idx: usize,
    pub(crate) sum_in: f64,
    pub(crate) in_degree: usize,
    pub(crate) value: f64,
    pub(crate) share: f64,
    pub(crate) norm_rank: f64,
    pub(crate) incoming_links: Vec<usize>,
    pub(crate) outgoing_links: Vec<usize>,
}

/// Resolved dense link metadata in declaration order (`0..L`).
#[derive(Debug, Clone, Copy)]
pub(crate) struct TopoLink {
    pub(crate) link_idx: usize,
    pub(crate) source_node: usize,
    pub(crate) target_node: usize,
    pub(crate) value: f64,
}

/// Validated staged forward-only Sankey DAG with dense stage-major node indices and shares.
#[derive(Debug, Clone)]
pub(crate) struct SolvedTopology {
    /// Per-stage dense node indices in top-to-bottom declaration order.
    pub(crate) stage_nodes: Vec<Vec<usize>>,
    /// Per-stage sum of resolved node values `S_c`.
    pub(crate) stage_sums: Vec<f64>,
    /// Maximum stage sum `max_c(S_c)` used to normalize vertical scaling across extreme magnitudes.
    pub(crate) max_stage_sum: f64,
    /// Stage-major resolved node metadata (`0..N`).
    pub(crate) nodes: Vec<TopoNode>,
    /// Declaration-ordered resolved links (`0..L`).
    pub(crate) links: Vec<TopoLink>,
}

/// Validates stage cardinality, unique node IDs, strict forward DAG link ordering, finite
/// accumulation, non-isolated nodes, explicit `node.value >= max(sum_in, sum_out)`, node shares,
/// and link ratios against `max_stage_sum`.
pub(crate) fn validate_sankey_topology(
    stages: &[Vec<SankeyTopoNode<'_>>],
    links: &[SankeyTopoLink<'_>],
) -> Result<SolvedTopology, SankeyTopologyError> {
    if stages.len() < 2 {
        return Err(SankeyTopologyError::TooFewStages {
            count: stages.len(),
        });
    }

    let mut id_to_node: IndexMap<&str, usize> = IndexMap::new();
    let mut stage_nodes: Vec<Vec<usize>> = Vec::with_capacity(stages.len());
    let mut node_ids: Vec<&str> = Vec::new();
    let mut explicit_values: Vec<Option<f64>> = Vec::new();
    let mut nodes: Vec<TopoNode> = Vec::new();

    for (stage_idx, stage) in stages.iter().enumerate() {
        if stage.is_empty() {
            return Err(SankeyTopologyError::EmptyStage { stage_idx });
        }
        let mut row_indices = Vec::with_capacity(stage.len());
        for (row_idx, node) in stage.iter().enumerate() {
            let explicit_val = match node.explicit_value {
                Some(raw) => {
                    if !raw.is_finite() {
                        return Err(SankeyTopologyError::NonFiniteNodeValue {
                            stage_idx,
                            node_idx: row_idx,
                            value: raw,
                        });
                    }
                    let val = normalize_f64_zero(raw);
                    if val <= 0.0 {
                        return Err(SankeyTopologyError::NonPositiveNodeValue {
                            stage_idx,
                            node_idx: row_idx,
                            value: val,
                        });
                    }
                    Some(val)
                }
                None => None,
            };

            if id_to_node.contains_key(node.id) {
                return Err(SankeyTopologyError::DuplicateNodeId {
                    stage_idx,
                    node_idx: row_idx,
                    id: node.id.to_owned(),
                });
            }

            let global_idx = nodes.len();
            id_to_node.insert(node.id, global_idx);
            row_indices.push(global_idx);
            node_ids.push(node.id);
            explicit_values.push(explicit_val);
            nodes.push(TopoNode {
                stage_idx,
                row_idx,
                sum_in: 0.0,
                in_degree: 0,
                value: 0.0,
                share: 0.0,
                norm_rank: 0.0,
                incoming_links: Vec::new(),
                outgoing_links: Vec::new(),
            });
        }
        stage_nodes.push(row_indices);
    }

    if links.is_empty() {
        return Err(SankeyTopologyError::EmptyLinks);
    }

    let mut sum_out = vec![0.0_f64; nodes.len()];
    let mut seen_pairs: IndexSet<(usize, usize)> = IndexSet::with_capacity(links.len());
    let mut resolved_links = Vec::with_capacity(links.len());

    for (link_idx, link) in links.iter().enumerate() {
        if !link.value.is_finite() {
            return Err(SankeyTopologyError::NonFiniteLinkValue {
                link_idx,
                value: link.value,
            });
        }
        let val = normalize_f64_zero(link.value);
        if val <= 0.0 {
            return Err(SankeyTopologyError::NonPositiveLinkValue {
                link_idx,
                value: val,
            });
        }

        let Some(&source_node) = id_to_node.get(link.source) else {
            return Err(SankeyTopologyError::UnknownLinkSource {
                link_idx,
                source: link.source.to_owned(),
            });
        };
        let Some(&target_node) = id_to_node.get(link.target) else {
            return Err(SankeyTopologyError::UnknownLinkTarget {
                link_idx,
                target: link.target.to_owned(),
            });
        };

        let source_stage = nodes.get(source_node).map_or(0, |n| n.stage_idx);
        let target_stage = nodes.get(target_node).map_or(0, |n| n.stage_idx);
        if source_stage >= target_stage {
            let kind = if source_node == target_node {
                NonForwardLinkKind::SelfLoop
            } else if source_stage == target_stage {
                NonForwardLinkKind::SameStage
            } else {
                NonForwardLinkKind::Backward
            };
            return Err(SankeyTopologyError::NonForwardLink {
                link_idx,
                source: link.source.to_owned(),
                source_stage,
                target: link.target.to_owned(),
                target_stage,
                kind,
            });
        }

        if !seen_pairs.insert((source_node, target_node)) {
            return Err(SankeyTopologyError::DuplicateLink {
                link_idx,
                source: link.source.to_owned(),
                target: link.target.to_owned(),
            });
        }

        if let Some(src_out) = sum_out.get_mut(source_node) {
            let next_out = *src_out + val;
            if !next_out.is_finite() {
                return Err(SankeyTopologyError::LinkSumOverflow {
                    link_idx,
                    endpoint: "source",
                    node_id: link.source.to_owned(),
                });
            }
            *src_out = next_out;
        }
        if let Some(src_node) = nodes.get_mut(source_node) {
            src_node.outgoing_links.push(link_idx);
        }

        if let Some(dst_node) = nodes.get_mut(target_node) {
            let next_in = dst_node.sum_in + val;
            if !next_in.is_finite() {
                return Err(SankeyTopologyError::LinkSumOverflow {
                    link_idx,
                    endpoint: "target",
                    node_id: link.target.to_owned(),
                });
            }
            dst_node.sum_in = next_in;
            dst_node.in_degree += 1;
            dst_node.incoming_links.push(link_idx);
        }

        resolved_links.push(TopoLink {
            link_idx,
            source_node,
            target_node,
            value: val,
        });
    }

    let mut stage_sums = vec![0.0_f64; stages.len()];
    let mut total_inflow = 0.0_f64;

    for (global_idx, node) in nodes.iter_mut().enumerate() {
        let out_deg = node.outgoing_links.len();
        let node_id = node_ids.get(global_idx).copied().unwrap_or("");
        if node.in_degree == 0 && out_deg == 0 {
            return Err(SankeyTopologyError::IsolatedNode {
                stage_idx: node.stage_idx,
                node_idx: node.row_idx,
                id: node_id.to_owned(),
            });
        }

        let node_sum_out = sum_out.get(global_idx).copied().unwrap_or(0.0);
        let flow_value = node.sum_in.max(node_sum_out);
        let resolved_val = match explicit_values.get(global_idx).copied().flatten() {
            Some(explicit_value) => {
                if explicit_value < flow_value {
                    return Err(SankeyTopologyError::NodeValueBelowFlow {
                        stage_idx: node.stage_idx,
                        node_idx: node.row_idx,
                        id: node_id.to_owned(),
                        explicit_value,
                        flow_value,
                    });
                }
                explicit_value
            }
            None => flow_value,
        };
        node.value = normalize_f64_zero(resolved_val);

        if let Some(stage_sum) = stage_sums.get_mut(node.stage_idx) {
            let next_stage = *stage_sum + node.value;
            if !next_stage.is_finite() {
                return Err(SankeyTopologyError::StageSumOverflow {
                    stage_idx: node.stage_idx,
                    node_idx: node.row_idx,
                });
            }
            *stage_sum = next_stage;
        }

        let inflow_contrib = (node.value - node.sum_in).max(0.0);
        let next_inflow = total_inflow + inflow_contrib;
        if !next_inflow.is_finite() {
            return Err(SankeyTopologyError::TotalInflowOverflow {
                stage_idx: node.stage_idx,
                node_idx: node.row_idx,
            });
        }
        total_inflow = next_inflow;
    }

    for (global_idx, node) in nodes.iter_mut().enumerate() {
        let node_id = node_ids.get(global_idx).copied().unwrap_or("");
        let raw_share = node.value / total_inflow;
        if !raw_share.is_finite() || raw_share <= 0.0 {
            return Err(SankeyTopologyError::NodeShareUnderflow {
                stage_idx: node.stage_idx,
                node_idx: node.row_idx,
                id: node_id.to_owned(),
            });
        }
        // Clamp against 1-ULP f64 link-summation overshoot after verifying raw share > 0.
        node.share = normalize_f64_zero(raw_share.min(1.0));
    }

    // Compute per-stage normalized vertical ranks for outgoing port sorting.
    for (stage_idx, node_indices) in stage_nodes.iter().enumerate() {
        let stage_sum = stage_sums.get(stage_idx).copied().unwrap_or(1.0);
        let mut cum_before = 0.0_f64;
        for &global_idx in node_indices {
            if let Some(node) = nodes.get_mut(global_idx) {
                let mid = cum_before + 0.5 * node.value;
                node.norm_rank = normalize_f64_zero(mid / stage_sum);
                cum_before += node.value;
            }
        }
    }

    let max_stage_sum = stage_sums.iter().copied().fold(0.0_f64, f64::max);
    for link in &resolved_links {
        let ratio = link.value / max_stage_sum;
        if !ratio.is_finite() || ratio <= 0.0 {
            return Err(SankeyTopologyError::LinkRatioUnderflow {
                link_idx: link.link_idx,
            });
        }
    }

    Ok(SolvedTopology {
        stage_nodes,
        stage_sums,
        max_stage_sum,
        nodes,
        links: resolved_links,
    })
}
