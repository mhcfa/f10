//! Sankey column placement, 1-pass outgoing-port-weighted PAV alignment, port sorting,
//! `CubicTo` ribbon paths, and exact analytic ribbon-AABB intersection.

use std::cmp::{Ordering, Reverse};

use crate::charts::legend::{FrameSpacing, ViewportDensity};
use crate::charts::marks::{Aabb, scale_rgba_alpha};
use crate::charts::multi_scenario_lines::{PavLabelInput, solve_pav_1d};
use crate::charts::scales::normalize_f64_zero;
use crate::charts::scene::{
    ChartError, ChartPrimitive, PathCommand, point_from_f64, pt_from_f64, pt_non_neg_from_f64,
    rect_center,
};
use crate::charts::tag::{ChartGeometryAnchor, ChartPart, ChartTag, ChartTarget};
use crate::charts::theme::ChartTheme;
use crate::geometry::{Pt, Rect};
use crate::spec::{Rgba, SankeyLinkColorMode};

use super::SankeyLinkInput;
use super::topology::SolvedTopology;

/// Density-scaled spacing and geometry constants for `sankey` charts.
#[derive(Debug, Clone, Copy)]
pub(super) struct SankeyDensity {
    pub(super) pad_outer: f64,
    pub(super) node_width: f64,
    pub(super) target_node_gap: f64,
    pub(super) min_node_gap: f64,
    pub(super) min_col_gap: f64,
    pub(super) label_gap: f64,
    pub(super) header_gap: f64,
    pub(super) label_line_gap: f64,
    pub(super) pav_min_gap: f64,
    pub(super) connector_inset: f64,
}

impl SankeyDensity {
    pub(super) const fn for_density(density: ViewportDensity) -> Self {
        let pad_outer = FrameSpacing::for_density(density).pad_outer;
        match density {
            ViewportDensity::Compact => Self {
                pad_outer,
                node_width: 8.0,
                target_node_gap: 6.0,
                min_node_gap: 1.5,
                min_col_gap: 6.0,
                label_gap: 4.0,
                header_gap: 5.0,
                label_line_gap: 1.0,
                pav_min_gap: 2.0,
                connector_inset: 1.0,
            },
            ViewportDensity::Regular => Self {
                pad_outer,
                node_width: 11.0,
                target_node_gap: 10.0,
                min_node_gap: 2.0,
                min_col_gap: 8.0,
                label_gap: 6.0,
                header_gap: 7.0,
                label_line_gap: 1.5,
                pav_min_gap: 3.0,
                connector_inset: 1.5,
            },
        }
    }
}

/// Solved screen-space bar geometry and color for one Sankey node.
#[derive(Debug, Clone, Copy)]
pub(super) struct PlacedNode {
    pub(super) x: f64,
    pub(super) right: f64,
    pub(super) y: f64,
    pub(super) h: f64,
    pub(super) center_y: f64,
    pub(super) color: Rgba,
}

/// Solved visible cubic ribbon geometry and paint attributes.
#[derive(Debug, Clone, Copy)]
pub(super) struct PlacedRibbon {
    pub(super) link_idx: usize,
    pub(super) value: f64,
    pub(super) x0: f64,
    pub(super) x1: f64,
    pub(super) y0_top: f64,
    pub(super) y1_top: f64,
    pub(super) thickness: f64,
    pub(super) fill: Rgba,
}

impl PlacedRibbon {
    /// Tests exact analytic strict interior overlap between this horizontal-tangent cubic ribbon
    /// and `aabb` by inverting `s^3 + 0.75 * s = u - 0.5` on `[x_lo, x_hi]`.
    pub(super) fn overlaps_aabb(&self, aabb: Aabb) -> bool {
        if self.fill.a == 0 || self.thickness <= 0.0 || aabb.bottom <= aabb.top {
            return false;
        }
        let dx = self.x1 - self.x0;
        if dx <= 0.0 {
            return false;
        }
        let x_lo = aabb.left.max(self.x0);
        let x_hi = aabb.right.min(self.x1);
        if x_hi <= x_lo {
            return false;
        }
        let u_lo = ((x_lo - self.x0) / dx).clamp(0.0, 1.0);
        let u_hi = ((x_hi - self.x0) / dx).clamp(0.0, 1.0);
        let t_lo = invert_ribbon_x_u(u_lo);
        let t_hi = invert_ribbon_x_u(u_hi);
        let ya = eval_ribbon_y(self.y0_top, self.y1_top, t_lo);
        let yb = eval_ribbon_y(self.y0_top, self.y1_top, t_hi);
        let ribbon_top = ya.min(yb);
        let ribbon_bottom = ya.max(yb) + self.thickness;
        ribbon_top < aabb.bottom && ribbon_bottom > aabb.top
    }

    /// Lowers this ribbon into a single closed `CubicTo` `ChartPrimitive::Path`.
    pub(super) fn build_primitive(&self) -> Result<ChartPrimitive, ChartError> {
        let xm = normalize_f64_zero(0.5 * (self.x0 + self.x1));
        let y0_top = normalize_f64_zero(self.y0_top);
        let y1_top = normalize_f64_zero(self.y1_top);
        let y0_bot = normalize_f64_zero(self.y0_top + self.thickness);
        let y1_bot = normalize_f64_zero(self.y1_top + self.thickness);

        let commands = vec![
            PathCommand::MoveTo(point_from_f64("sankey.ribbon.start", self.x0, y0_top)?),
            PathCommand::CubicTo {
                ctrl1: point_from_f64("sankey.ribbon.top_c1", xm, y0_top)?,
                ctrl2: point_from_f64("sankey.ribbon.top_c2", xm, y1_top)?,
                to: point_from_f64("sankey.ribbon.top_end", self.x1, y1_top)?,
            },
            PathCommand::LineTo(point_from_f64("sankey.ribbon.bot_start", self.x1, y1_bot)?),
            PathCommand::CubicTo {
                ctrl1: point_from_f64("sankey.ribbon.bot_c1", xm, y1_bot)?,
                ctrl2: point_from_f64("sankey.ribbon.bot_c2", xm, y0_bot)?,
                to: point_from_f64("sankey.ribbon.bot_end", self.x0, y0_bot)?,
            },
            PathCommand::Close,
        ];

        Ok(ChartPrimitive::Path {
            commands,
            fill: Some(self.fill),
            stroke: None,
        })
    }
}

/// Complete solved geometry for a rendered Sankey chart.
pub(super) struct SankeyGeometry {
    pub(super) col_gap: f64,
    pub(super) col_left: Vec<f64>,
    pub(super) col_right: Vec<f64>,
    pub(super) nodes: Vec<PlacedNode>,
    /// Visible ribbons (`fill.a > 0`) sorted by descending `value`, tie-broken by ascending `link_idx`.
    pub(super) visible_ribbons: Vec<PlacedRibbon>,
}

/// Inputs required to solve Sankey column geometry, node placement, and ribbon coordinates.
pub(super) struct SankeyGeometryEnv<'a> {
    pub(super) topo: &'a SolvedTopology,
    pub(super) node_colors: &'a [Rgba],
    pub(super) links_in: &'a [SankeyLinkInput],
    pub(super) link_color_mode: SankeyLinkColorMode,
    pub(super) fill_opacity: f32,
    pub(super) plot_box: Rect,
    pub(super) effective_node_gap: f64,
    pub(super) ky_norm: f64,
    pub(super) density: SankeyDensity,
    pub(super) theme: &'a ChartTheme,
}

fn scaled_vertical(value: f64, max_stage_sum: f64, ky_norm: f64) -> f64 {
    normalize_f64_zero((value / max_stage_sum) * ky_norm)
}

/// Vertical plot-band bounds shared across stage placement passes.
#[derive(Debug, Clone, Copy)]
struct VerticalBand {
    plot_y: f64,
    plot_h: f64,
    plot_bottom: f64,
    effective_node_gap: f64,
}

/// Solves column x-positions, 1-pass flow-aligned PAV node vertical positions, port stacking,
/// and paint-sorted visible ribbons.
pub(super) fn solve_sankey_geometry(env: &SankeyGeometryEnv<'_>) -> SankeyGeometry {
    let topo = env.topo;
    let stage_count = topo.stage_nodes.len();
    let plot_x = f64::from(env.plot_box.x().get());
    let plot_y = f64::from(env.plot_box.y().get());
    let plot_w = f64::from(env.plot_box.width().get());
    let plot_h = f64::from(env.plot_box.height().get());
    let band = VerticalBand {
        plot_y,
        plot_h,
        plot_bottom: plot_y + plot_h,
        effective_node_gap: env.effective_node_gap,
    };
    let node_w = env.density.node_width;

    let col_gap = (plot_w - (stage_count as f64) * node_w) / ((stage_count - 1) as f64);
    let mut col_left = Vec::with_capacity(stage_count);
    let mut col_right = Vec::with_capacity(stage_count);
    for c in 0..stage_count {
        let left = if c + 1 == stage_count {
            normalize_f64_zero(plot_x + plot_w - node_w)
        } else {
            normalize_f64_zero(plot_x + (c as f64) * (node_w + col_gap))
        };
        col_left.push(left);
        col_right.push(normalize_f64_zero(left + node_w));
    }

    let node_count = topo.nodes.len();
    let link_count = topo.links.len();
    let node_heights: Vec<f64> = topo
        .nodes
        .iter()
        .map(|n| scaled_vertical(n.value, topo.max_stage_sum, env.ky_norm))
        .collect();

    let mut placed_nodes: Vec<PlacedNode> = (0..node_count)
        .map(|idx| {
            let stage_idx = topo.nodes.get(idx).map_or(0, |n| n.stage_idx);
            let x = col_left.get(stage_idx).copied().unwrap_or(plot_x);
            let right = col_right.get(stage_idx).copied().unwrap_or(x + node_w);
            let h = node_heights.get(idx).copied().unwrap_or(0.0);
            let color = env
                .node_colors
                .get(idx)
                .copied()
                .unwrap_or(env.theme.label_color);
            PlacedNode {
                x,
                right,
                y: plot_y,
                h,
                center_y: normalize_f64_zero(plot_y + 0.5 * h),
                color,
            }
        })
        .collect();

    let mut out_port_top = vec![0.0_f64; link_count];
    let mut out_port_center_y = vec![0.0_f64; link_count];
    let mut in_port_top = vec![0.0_f64; link_count];

    for (stage_idx, stage_node_ids) in topo.stage_nodes.iter().enumerate() {
        if stage_idx == 0 {
            pack_stage_centered(stage_node_ids, &node_heights, band, &mut placed_nodes);
        } else {
            place_stage_flow_aligned(
                stage_node_ids,
                topo,
                &node_heights,
                &out_port_center_y,
                band,
                &mut placed_nodes,
            );
            assign_stage_incoming_ports(
                stage_node_ids,
                topo,
                &placed_nodes,
                &out_port_center_y,
                env.ky_norm,
                &mut in_port_top,
            );
        }

        if stage_idx + 1 < stage_count {
            assign_stage_outgoing_ports(
                stage_node_ids,
                topo,
                &placed_nodes,
                env.ky_norm,
                &mut out_port_top,
                &mut out_port_center_y,
            );
        }
    }

    let mut visible_ribbons = Vec::with_capacity(link_count);
    for link in &topo.links {
        let (Some(src), Some(dst)) = (
            placed_nodes.get(link.source_node),
            placed_nodes.get(link.target_node),
        ) else {
            continue;
        };
        let override_color = env.links_in.get(link.link_idx).and_then(|l| l.color);
        let base_color = override_color.unwrap_or(match env.link_color_mode {
            SankeyLinkColorMode::Source => src.color,
            SankeyLinkColorMode::Target => dst.color,
            SankeyLinkColorMode::Neutral => env.theme.muted_bar_color,
        });
        let fill = scale_rgba_alpha(base_color, env.fill_opacity);
        if fill.a == 0 {
            continue;
        }
        let y0_top = out_port_top.get(link.link_idx).copied().unwrap_or(src.y);
        let y1_top = in_port_top.get(link.link_idx).copied().unwrap_or(dst.y);
        visible_ribbons.push(PlacedRibbon {
            link_idx: link.link_idx,
            value: link.value,
            x0: src.right,
            x1: dst.x,
            y0_top,
            y1_top,
            thickness: scaled_vertical(link.value, topo.max_stage_sum, env.ky_norm),
            fill,
        });
    }

    visible_ribbons.sort_by(|a, b| {
        b.value
            .total_cmp(&a.value)
            .then_with(|| a.link_idx.cmp(&b.link_idx))
    });

    SankeyGeometry {
        col_gap,
        col_left,
        col_right,
        nodes: placed_nodes,
        visible_ribbons,
    }
}

/// Builds a tagged crisp-cornered (`radius: 0pt`, `stroke: None`) node bar `Rect` primitive, its
/// `Aabb`, and its quantized `Pt` height.
pub(super) fn build_node_rect_primitive(
    node: PlacedNode,
    node_id: &str,
) -> Result<(ChartPrimitive, Aabb, Pt), ChartError> {
    let rect = Rect::new(
        pt_from_f64("sankey.node.x", node.x)?,
        pt_from_f64("sankey.node.y", node.y)?,
        pt_non_neg_from_f64("sankey.node.width", (node.right - node.x).max(0.0))?,
        pt_non_neg_from_f64("sankey.node.height", node.h.max(0.0))?,
    )?;
    let aabb = Aabb::from_rect(rect);
    let height = rect.height();
    let center = rect_center("sankey.node.center", rect)?;
    let prim = ChartPrimitive::tagged_one(
        ChartTag::target(
            ChartTarget::SankeyNode {
                node_id: node_id.to_owned(),
            },
            ChartPart::Shape,
            Some(ChartGeometryAnchor::Center(center)),
        ),
        ChartPrimitive::Rect {
            rect,
            radius: Pt::ZERO,
            fill: Some(node.color),
            stroke: None,
        },
    );
    Ok((prim, aabb, height))
}

fn pack_stage_centered(
    stage_node_ids: &[usize],
    node_heights: &[f64],
    band: VerticalBand,
    placed_nodes: &mut [PlacedNode],
) {
    let k = stage_node_ids.len();
    let sum_h: f64 = stage_node_ids
        .iter()
        .map(|&idx| node_heights.get(idx).copied().unwrap_or(0.0))
        .sum();
    let total_h = sum_h + ((k.saturating_sub(1)) as f64) * band.effective_node_gap;
    let mut cursor = normalize_f64_zero(band.plot_y + 0.5 * (band.plot_h - total_h));
    for &idx in stage_node_ids {
        let h = node_heights.get(idx).copied().unwrap_or(0.0);
        if let Some(placed) = placed_nodes.get_mut(idx) {
            placed.y = normalize_f64_zero(cursor);
            placed.center_y = normalize_f64_zero(cursor + 0.5 * h);
        }
        cursor += h + band.effective_node_gap;
    }
}

fn place_stage_flow_aligned(
    stage_node_ids: &[usize],
    topo: &SolvedTopology,
    node_heights: &[f64],
    out_port_center_y: &[f64],
    band: VerticalBand,
    placed_nodes: &mut [PlacedNode],
) {
    let k = stage_node_ids.len();
    let mut raw_targets: Vec<Option<f64>> = Vec::with_capacity(k);
    let mut anchored_rows: Vec<usize> = Vec::with_capacity(k);

    for (row_idx, &node_idx) in stage_node_ids.iter().enumerate() {
        let Some(node) = topo.nodes.get(node_idx) else {
            raw_targets.push(None);
            continue;
        };
        if node.in_degree > 0 && node.sum_in > 0.0 {
            let mut weighted_y = 0.0_f64;
            for &link_idx in &node.incoming_links {
                if let Some(link) = topo.links.get(link_idx) {
                    let port_cy = out_port_center_y
                        .get(link_idx)
                        .copied()
                        .unwrap_or(band.plot_y);
                    weighted_y += (link.value / node.sum_in) * port_cy;
                }
            }
            raw_targets.push(Some(normalize_f64_zero(weighted_y)));
            anchored_rows.push(row_idx);
        } else {
            raw_targets.push(None);
        }
    }

    if anchored_rows.is_empty() {
        pack_stage_centered(stage_node_ids, node_heights, band, placed_nodes);
        return;
    }

    let row_h: Vec<f64> = stage_node_ids
        .iter()
        .map(|&idx| node_heights.get(idx).copied().unwrap_or(0.0))
        .collect();
    let mut targets = vec![0.0_f64; k];
    for (row_idx, opt_y) in raw_targets.iter().enumerate() {
        if let Some(y) = *opt_y
            && let Some(slot) = targets.get_mut(row_idx)
        {
            *slot = y;
        }
    }

    // Leading unanchored run before first anchored sibling: walk backward tightly.
    if let Some(&first_a) = anchored_rows.first() {
        for i in (0..first_a).rev() {
            let next_y = targets.get(i + 1).copied().unwrap_or(band.plot_y);
            let next_h = row_h.get(i + 1).copied().unwrap_or(0.0);
            let curr_h = row_h.get(i).copied().unwrap_or(0.0);
            if let Some(slot) = targets.get_mut(i) {
                *slot = normalize_f64_zero(
                    next_y - (0.5 * next_h + band.effective_node_gap + 0.5 * curr_h),
                );
            }
        }
    }

    // Trailing unanchored run after last anchored sibling: walk forward tightly.
    if let Some(&last_a) = anchored_rows.last() {
        for j in (last_a + 1)..k {
            let prev_y = targets.get(j - 1).copied().unwrap_or(band.plot_y);
            let prev_h = row_h.get(j - 1).copied().unwrap_or(0.0);
            let curr_h = row_h.get(j).copied().unwrap_or(0.0);
            if let Some(slot) = targets.get_mut(j) {
                *slot = normalize_f64_zero(
                    prev_y + (0.5 * prev_h + band.effective_node_gap + 0.5 * curr_h),
                );
            }
        }
    }

    // Interior unanchored runs strictly between consecutive anchored siblings `a` and `b`.
    for pair in anchored_rows.windows(2) {
        let [a, b] = *pair else {
            continue;
        };
        if b <= a + 1 {
            continue;
        }
        let ya = targets.get(a).copied().unwrap_or(band.plot_y);
        let yb = targets.get(b).copied().unwrap_or(band.plot_y);
        let span = (b - a) as f64;
        for row_idx in (a + 1)..b {
            let frac = ((row_idx - a) as f64) / span;
            if let Some(slot) = targets.get_mut(row_idx) {
                *slot = normalize_f64_zero(ya + frac * (yb - ya));
            }
        }
    }

    let pav_inputs: Vec<PavLabelInput> = targets
        .iter()
        .zip(&row_h)
        .map(|(&target_y, &h)| PavLabelInput {
            target_y,
            top_offset: 0.5 * h,
            bottom_offset: 0.5 * h,
        })
        .collect();
    let solved_centers = solve_pav_1d(
        &pav_inputs,
        band.effective_node_gap,
        band.plot_y,
        band.plot_bottom,
    );

    for ((&node_idx, &h), center_y) in stage_node_ids.iter().zip(&row_h).zip(solved_centers) {
        if let Some(placed) = placed_nodes.get_mut(node_idx) {
            placed.center_y = normalize_f64_zero(center_y);
            placed.y = normalize_f64_zero(center_y - 0.5 * h);
        }
    }
}

fn assign_stage_outgoing_ports(
    stage_node_ids: &[usize],
    topo: &SolvedTopology,
    placed_nodes: &[PlacedNode],
    ky_norm: f64,
    out_port_top: &mut [f64],
    out_port_center_y: &mut [f64],
) {
    for &node_idx in stage_node_ids {
        let (Some(node), Some(placed)) = (topo.nodes.get(node_idx), placed_nodes.get(node_idx))
        else {
            continue;
        };
        if node.outgoing_links.is_empty() {
            continue;
        }
        let mut sorted_links = node.outgoing_links.clone();
        sorted_links.sort_by(|&a_idx, &b_idx| {
            let a_target = topo
                .links
                .get(a_idx)
                .and_then(|l| topo.nodes.get(l.target_node));
            let b_target = topo
                .links
                .get(b_idx)
                .and_then(|l| topo.nodes.get(l.target_node));
            match (a_target, b_target) {
                (Some(at), Some(bt)) => at
                    .norm_rank
                    .total_cmp(&bt.norm_rank)
                    .then_with(|| at.stage_idx.cmp(&bt.stage_idx))
                    .then_with(|| at.row_idx.cmp(&bt.row_idx))
                    .then_with(|| a_idx.cmp(&b_idx)),
                (Some(_), None) | (None, Some(_)) | (None, None) => a_idx.cmp(&b_idx),
            }
        });

        let mut cursor = placed.y;
        for link_idx in sorted_links {
            let thickness = topo.links.get(link_idx).map_or(0.0, |l| {
                scaled_vertical(l.value, topo.max_stage_sum, ky_norm)
            });
            if let Some(slot) = out_port_top.get_mut(link_idx) {
                *slot = normalize_f64_zero(cursor);
            }
            if let Some(slot) = out_port_center_y.get_mut(link_idx) {
                *slot = normalize_f64_zero(cursor + 0.5 * thickness);
            }
            cursor += thickness;
        }
    }
}

fn assign_stage_incoming_ports(
    stage_node_ids: &[usize],
    topo: &SolvedTopology,
    placed_nodes: &[PlacedNode],
    out_port_center_y: &[f64],
    ky_norm: f64,
    in_port_top: &mut [f64],
) {
    for &node_idx in stage_node_ids {
        let (Some(node), Some(placed)) = (topo.nodes.get(node_idx), placed_nodes.get(node_idx))
        else {
            continue;
        };
        if node.incoming_links.is_empty() {
            continue;
        }
        let mut sorted_links = node.incoming_links.clone();
        sorted_links.sort_by(|&a_idx, &b_idx| {
            let ay = out_port_center_y.get(a_idx).copied().unwrap_or(0.0);
            let by = out_port_center_y.get(b_idx).copied().unwrap_or(0.0);
            let a_src = topo
                .links
                .get(a_idx)
                .and_then(|l| topo.nodes.get(l.source_node));
            let b_src = topo
                .links
                .get(b_idx)
                .and_then(|l| topo.nodes.get(l.source_node));
            ay.total_cmp(&by)
                .then_with(|| match (a_src, b_src) {
                    (Some(asrc), Some(bsrc)) => Reverse(asrc.stage_idx)
                        .cmp(&Reverse(bsrc.stage_idx))
                        .then_with(|| asrc.row_idx.cmp(&bsrc.row_idx)),
                    (Some(_), None) | (None, Some(_)) | (None, None) => Ordering::Equal,
                })
                .then_with(|| a_idx.cmp(&b_idx))
        });

        let mut cursor = placed.y;
        for link_idx in sorted_links {
            let thickness = topo.links.get(link_idx).map_or(0.0, |l| {
                scaled_vertical(l.value, topo.max_stage_sum, ky_norm)
            });
            if let Some(slot) = in_port_top.get_mut(link_idx) {
                *slot = normalize_f64_zero(cursor);
            }
            cursor += thickness;
        }
    }
}

/// Solves `s^3 + 0.75 * s = u - 0.5` (`t = s + 0.5`) in closed form for `u in [0, 1]`.
pub(super) fn invert_ribbon_x_u(u: f64) -> f64 {
    let u = u.clamp(0.0, 1.0);
    if u == 0.0 {
        return 0.0;
    }
    if u == 1.0 {
        return 1.0;
    }
    let q = u - 0.5;
    let half_q = 0.5 * q;
    let disc = half_q * half_q + 0.015625;
    let r = disc.sqrt();
    let s = if half_q >= 0.0 {
        let a = (half_q + r).cbrt();
        a - 0.25 / a
    } else {
        let b = (-half_q + r).cbrt();
        -(b - 0.25 / b)
    };
    (s + 0.5).clamp(0.0, 1.0)
}

/// Evaluates the monotonic horizontal-tangent cubic `y(t) = y0 + (3t^2 - 2t^3) * (y1 - y0)`.
pub(super) fn eval_ribbon_y(y0: f64, y1: f64, t: f64) -> f64 {
    let smooth = t * t * (3.0 - 2.0 * t);
    normalize_f64_zero(y0 + smooth * (y1 - y0))
}

#[cfg(test)]
mod tests {
    use super::{PlacedRibbon, eval_ribbon_y, invert_ribbon_x_u};
    use crate::charts::marks::Aabb;
    use crate::spec::Rgba;

    const VISIBLE: Rgba = Rgba {
        r: 37,
        g: 99,
        b: 235,
        a: 100,
    };

    #[test]
    fn invert_ribbon_x_u_matches_cubic_forward_map_to_machine_precision() {
        for i in 0..=100 {
            let u = (i as f64) / 100.0;
            let t = invert_ribbon_x_u(u);
            assert!((0.0..=1.0).contains(&t));
            let s = t - 0.5;
            let u_check = s * s * s + 0.75 * s + 0.5;
            assert!(
                (u_check - u).abs() < 1e-13,
                "u={u}, t={t}, u_check={u_check}"
            );
        }
    }

    #[test]
    fn placed_ribbon_overlaps_aabb_is_exact_for_horizontal_sloped_boundary_and_invisible() {
        // Horizontal ribbon: x in [100, 200], y in [40, 60].
        let flat = PlacedRibbon {
            link_idx: 0,
            value: 20.0,
            x0: 100.0,
            x1: 200.0,
            y0_top: 40.0,
            y1_top: 40.0,
            thickness: 20.0,
            fill: VISIBLE,
        };
        assert!(flat.overlaps_aabb(Aabb::from_ltrb(120.0, 45.0, 140.0, 55.0)));
        // Boundary-only touch on all 4 edges -> false (strict interior overlap).
        assert!(!flat.overlaps_aabb(Aabb::from_ltrb(80.0, 40.0, 100.0, 60.0)));
        assert!(!flat.overlaps_aabb(Aabb::from_ltrb(200.0, 40.0, 220.0, 60.0)));
        assert!(!flat.overlaps_aabb(Aabb::from_ltrb(120.0, 20.0, 140.0, 40.0)));
        assert!(!flat.overlaps_aabb(Aabb::from_ltrb(120.0, 60.0, 140.0, 80.0)));

        // Descending ribbon: x in [100, 200], top drops from y=20 to y=120, thickness=10.
        // At x=150 (u=0.5 -> t=0.5), y_top=70, y_bot=80.
        let sloped = PlacedRibbon {
            link_idx: 1,
            value: 10.0,
            x0: 100.0,
            x1: 200.0,
            y0_top: 20.0,
            y1_top: 120.0,
            thickness: 10.0,
            fill: VISIBLE,
        };
        assert!((eval_ribbon_y(20.0, 120.0, 0.5) - 70.0).abs() < 1e-12);
        // Box near left side well below the curve (y in [90, 110], x in [105, 120]) -> misses!
        assert!(!sloped.overlaps_aabb(Aabb::from_ltrb(105.0, 90.0, 120.0, 110.0)));
        // Box crossing midpoint band -> hits!
        assert!(sloped.overlaps_aabb(Aabb::from_ltrb(145.0, 72.0, 155.0, 78.0)));

        // Zero-alpha ribbon never overlaps.
        let invisible = PlacedRibbon {
            fill: Rgba { a: 0, ..VISIBLE },
            ..flat
        };
        assert!(!invisible.overlaps_aabb(Aabb::from_ltrb(120.0, 45.0, 140.0, 55.0)));

        // Zero-height (f32-underflowed) AABB inside the ribbon band never counts as an overlap.
        assert!(!flat.overlaps_aabb(Aabb::from_ltrb(120.0, 50.0, 140.0, 50.0)));
        assert!(!flat.overlaps_aabb(Aabb::from_ltrb(120.0, 52.0, 140.0, 48.0)));
    }
}
