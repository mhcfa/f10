//! Pure-Rust `sankey` staged flow diagram chart renderer.

mod geometry;
mod labels;
pub(crate) mod topology;

use crate::charts::legend::{
    FrameMargins, ViewportDensity, clamp_plot_box, format_chart_too_small_message,
    format_too_small_axis,
};
use crate::charts::scales::{validate_chart_text, validate_multiline_chart_text};
use crate::charts::scene::{
    ChartClipState, ChartDiagnostic, ChartError, ChartOutput, ChartPrimitive, ChartSankeyStats,
    ChartScene, ChartViewport, pt_non_neg_from_f64,
};
use crate::charts::tag::{ChartChromeKind, ChartPart, ChartTag, ChartTarget};
use crate::charts::theme::{ChartTheme, ResolvedChartViewport};
use crate::diagnostic::{DiagnosticCode, Severity};
use crate::format::ValueFormatSpec;
use crate::geometry::{Pt, Rect, format_pt_f64};
use crate::spec::{Rgba, SankeyLinkColorMode, SankeyNodeLabelMode};
use crate::text::{FontMeasurer, MissingGlyph, format_missing_glyphs_message};

use self::geometry::{
    SankeyDensity, SankeyGeometryEnv, build_node_rect_primitive, solve_sankey_geometry,
};
use self::labels::{
    SankeyLabelEmitEnv, SankeyNodeBarBox, detect_sankey_label_collisions,
    emit_sankey_headers_and_labels, format_and_measure_node_labels, measure_stage_headers,
};
pub(crate) use self::topology::{
    SankeyTopoLink, SankeyTopoNode, SankeyTopologyError, validate_sankey_topology,
};

/// Default ribbon fill opacity multiplier when `fillOpacity` is omitted.
pub const DEFAULT_SANKEY_FILL_OPACITY: f32 = 0.38;

/// Bound node input inside `SankeyStageInput`.
#[derive(Debug, Clone, PartialEq)]
pub struct SankeyNodeInput {
    pub id: String,
    pub label: String,
    pub color: Option<Rgba>,
    pub value: Option<f64>,
}

/// Bound stage column input inside `SankeyInput`.
#[derive(Debug, Clone, PartialEq)]
pub struct SankeyStageInput {
    pub label: Option<String>,
    pub nodes: Vec<SankeyNodeInput>,
}

/// Bound directed flow link input inside `SankeyInput`.
#[derive(Debug, Clone, PartialEq)]
pub struct SankeyLinkInput {
    pub source: String,
    pub target: String,
    pub value: f64,
    pub color: Option<Rgba>,
}

/// Bound, theme-token-free input specification for `render_sankey`.
#[derive(Debug, Clone, PartialEq)]
pub struct SankeyInput {
    pub stages: Vec<SankeyStageInput>,
    pub links: Vec<SankeyLinkInput>,
    pub value_fmt: Option<ValueFormatSpec>,
    pub percent_fmt: Option<ValueFormatSpec>,
    pub node_labels: SankeyNodeLabelMode,
    pub link_color_mode: SankeyLinkColorMode,
    pub fill_opacity: Option<f32>,
}

/// Renders a staged forward-only `sankey` flow chart into a backend-neutral `ChartOutput`.
pub fn render_sankey(
    spec: &SankeyInput,
    viewport: ChartViewport,
    theme: &ChartTheme,
    fonts: &dyn FontMeasurer,
) -> Result<ChartOutput, ChartError> {
    let resolved_viewport = theme.resolve_viewport(viewport)?;

    let fill_opacity = match spec.fill_opacity {
        Some(raw) => {
            if !raw.is_finite() || !(0.0..=1.0).contains(&raw) {
                return Err(ChartError::InvalidInput {
                    field: "fill_opacity",
                    message: format!("fill_opacity must be finite and in 0.0..=1.0 (got {raw})"),
                });
            }
            if raw == 0.0 { 0.0 } else { raw }
        }
        None => DEFAULT_SANKEY_FILL_OPACITY,
    };

    if spec.stages.len() < 2 {
        return Err(ChartError::InvalidInput {
            field: "stages",
            message: format!(
                "sankey requires at least 2 stages (got {})",
                spec.stages.len()
            ),
        });
    }

    let mut topo_stages: Vec<Vec<SankeyTopoNode<'_>>> = Vec::with_capacity(spec.stages.len());
    for (s_idx, stage) in spec.stages.iter().enumerate() {
        if let Some(label) = stage.label.as_deref() {
            validate_multiline_chart_text("stages", &format!("stages[{s_idx}].label"), label)?;
        }
        if stage.nodes.is_empty() {
            return Err(ChartError::InvalidInput {
                field: "stages",
                message: format!("stages[{s_idx}].nodes must not be empty"),
            });
        }
        let mut row = Vec::with_capacity(stage.nodes.len());
        for (n_idx, node) in stage.nodes.iter().enumerate() {
            validate_chart_text(
                "stages",
                &format!("stages[{s_idx}].nodes[{n_idx}].id"),
                &node.id,
            )?;
            validate_multiline_chart_text(
                "stages",
                &format!("stages[{s_idx}].nodes[{n_idx}].label"),
                &node.label,
            )?;
            row.push(SankeyTopoNode {
                id: &node.id,
                explicit_value: node.value,
            });
        }
        topo_stages.push(row);
    }

    if spec.links.is_empty() {
        return Err(ChartError::InvalidInput {
            field: "links",
            message: "sankey links must not be empty".to_owned(),
        });
    }

    let mut topo_links: Vec<SankeyTopoLink<'_>> = Vec::with_capacity(spec.links.len());
    for (l_idx, link) in spec.links.iter().enumerate() {
        validate_chart_text("links", &format!("links[{l_idx}].source"), &link.source)?;
        validate_chart_text("links", &format!("links[{l_idx}].target"), &link.target)?;
        topo_links.push(SankeyTopoLink {
            source: &link.source,
            target: &link.target,
            value: link.value,
        });
    }

    let topo =
        validate_sankey_topology(&topo_stages, &topo_links).map_err(topo_err_to_chart_err)?;

    let stage_count = topo.stage_nodes.len();
    let node_count = topo.nodes.len();
    let link_count = topo.links.len();

    let mut node_colors = Vec::with_capacity(node_count);
    let mut node_ids: Vec<&str> = Vec::with_capacity(node_count);
    let mut decl_idx = 0_usize;
    for stage in &spec.stages {
        for node in &stage.nodes {
            let color = node.color.unwrap_or_else(|| {
                theme
                    .series
                    .get(decl_idx % theme.series.len())
                    .copied()
                    .unwrap_or(theme.label_color)
            });
            node_colors.push(color);
            node_ids.push(node.id.as_str());
            decl_idx += 1;
        }
    }

    let family_refs: Vec<&str> = theme.font_families.iter().map(String::as_str).collect();
    let typo = resolved_viewport.typography;
    let density_kind = ViewportDensity::from_resolved(resolved_viewport);
    let density = SankeyDensity::for_density(density_kind);

    // Pre-measure all optional stage headers and enabled node labels BEFORE any `CHART_TOO_SMALL`
    // return so `MISSING_GLYPH` parity holds identically on readable and too-small viewports.
    let mut missing_glyphs = Vec::new();
    let headers =
        measure_stage_headers(&spec.stages, &family_refs, typo, fonts, &mut missing_glyphs)?;
    let node_labels = format_and_measure_node_labels(
        spec,
        &topo,
        &family_refs,
        typo,
        density,
        fonts,
        &mut missing_glyphs,
    )?;

    let labels_enabled = !spec.node_labels.is_none();
    let col0_label_w = if labels_enabled {
        topo.stage_nodes
            .first()
            .into_iter()
            .flatten()
            .filter_map(|&idx| node_labels.get(idx).and_then(|o| o.as_ref()))
            .map(|l| l.width)
            .fold(0.0_f64, f64::max)
    } else {
        0.0
    };
    let last_label_w = if labels_enabled {
        topo.stage_nodes
            .last()
            .into_iter()
            .flatten()
            .filter_map(|&idx| node_labels.get(idx).and_then(|o| o.as_ref()))
            .map(|l| l.width)
            .fold(0.0_f64, f64::max)
    } else {
        0.0
    };
    let hdr0_w = headers.width_at(0);
    let hdr_last_w = headers.width_at(stage_count - 1);

    let margin_left = if labels_enabled {
        density.pad_outer
            + (col0_label_w + density.label_gap).max((hdr0_w - density.node_width).max(0.0))
    } else {
        density.pad_outer
    };
    let margin_right = if labels_enabled {
        density.pad_outer
            + (last_label_w + density.label_gap).max((hdr_last_w - density.node_width).max(0.0))
    } else {
        density.pad_outer
    };
    let margin_top = if headers.has_any {
        density.pad_outer + headers.band_height + density.header_gap
    } else {
        density.pad_outer
    };
    let margin_bottom = density.pad_outer;

    let vw = f64::from(viewport.width().get());
    let vh = f64::from(viewport.height().get());
    let margins = FrameMargins {
        left: margin_left,
        right: margin_right,
        top: margin_top,
        bottom: margin_bottom,
    };
    let (plot_box, raw_plot_w, raw_plot_h, plot_too_small) =
        clamp_plot_box(vw, vh, margins, theme)?;

    let plot_y = f64::from(plot_box.y().get());
    let plot_w = f64::from(plot_box.width().get());
    let plot_h = f64::from(plot_box.height().get());
    let plot_bottom = plot_y + plot_h;

    let min_req_w = (stage_count as f64) * density.node_width
        + ((stage_count - 1) as f64) * density.min_col_gap;
    let width_too_narrow = raw_plot_w.min(plot_w) < min_req_w;

    let max_nodes = topo.stage_nodes.iter().map(Vec::len).max().unwrap_or(0);
    let max_gaps = max_nodes.saturating_sub(1);
    let min_req_gaps_h = (max_gaps as f64) * density.min_node_gap;
    let height_too_short = min_req_gaps_h >= raw_plot_h.min(plot_h);

    let effective_node_gap = if max_gaps > 0 {
        density
            .target_node_gap
            .min((0.35 * plot_h) / (max_gaps as f64))
            .max(density.min_node_gap)
    } else {
        density.target_node_gap
    };

    let mut ky_norm_raw = f64::INFINITY;
    let mut any_avail_non_positive = false;
    for (stage_node_ids, &stage_sum) in topo.stage_nodes.iter().zip(&topo.stage_sums) {
        let k_c = stage_node_ids.len();
        let ulp_slack_c = 16.0 * (k_c as f64) * f64::EPSILON * plot_bottom.abs().max(1.0);
        let avail_h_c =
            plot_h - ((k_c.saturating_sub(1)) as f64) * effective_node_gap - ulp_slack_c;
        if !avail_h_c.is_finite() || avail_h_c <= 0.0 {
            any_avail_non_positive = true;
            break;
        }
        let rel_stage_sum = stage_sum / topo.max_stage_sum;
        if !rel_stage_sum.is_finite() || rel_stage_sum <= 0.0 {
            any_avail_non_positive = true;
            break;
        }
        ky_norm_raw = ky_norm_raw.min(avail_h_c / rel_stage_sum);
    }
    let ky_norm = if any_avail_non_positive || !ky_norm_raw.is_finite() {
        0.0
    } else {
        ky_norm_raw * (1.0 - 1e-12)
    };

    if plot_too_small
        || width_too_narrow
        || height_too_short
        || any_avail_non_positive
        || ky_norm <= 0.0
    {
        let message = if plot_too_small {
            format_chart_too_small_message(plot_box, raw_plot_w, raw_plot_h, theme)
        } else if width_too_narrow {
            let actual_w = raw_plot_w.min(plot_w);
            let clamped_w = pt_non_neg_from_f64("sankey.plot_width", actual_w.max(0.0))?;
            let min_req_w_pt = pt_non_neg_from_f64("sankey.min_req_w", min_req_w)?;
            let actual_w_str = format_too_small_axis(clamped_w, actual_w, min_req_w_pt);
            format!(
                "sankey plot width {actual_w_str}pt below minimum {}pt for {stage_count} stages",
                format_pt_f64(min_req_w),
            )
        } else {
            let actual_h = raw_plot_h.min(plot_h);
            let clamped_h = pt_non_neg_from_f64("sankey.plot_height", actual_h.max(0.0))?;
            let actual_h_str = if actual_h <= min_req_gaps_h {
                let min_req_h_pt = pt_non_neg_from_f64("sankey.min_req_gaps_h", min_req_gaps_h)?;
                format_too_small_axis(clamped_h, actual_h, min_req_h_pt)
            } else {
                format_pt_f64(actual_h.max(0.0))
            };
            format!(
                "sankey plot height {actual_h_str}pt insufficient for {max_nodes} nodes with minimum gap {}pt",
                format_pt_f64(density.min_node_gap),
            )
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

    let geom = solve_sankey_geometry(&SankeyGeometryEnv {
        topo: &topo,
        node_colors: &node_colors,
        links_in: &spec.links,
        link_color_mode: spec.link_color_mode,
        fill_opacity,
        plot_box,
        effective_node_gap,
        ky_norm,
        density,
        theme,
    });

    let emitted_labels = emit_sankey_headers_and_labels(&SankeyLabelEmitEnv {
        topo: &topo,
        geom: &geom,
        node_ids: &node_ids,
        headers: &headers,
        node_labels: &node_labels,
        node_label_mode: spec.node_labels,
        plot_box,
        resolved: resolved_viewport,
        density,
        theme,
    })?;

    // Paint z-order:
    // 1. Ribbons (descending value) -> 2. Node Rects -> 3. Stage headers ->
    // 4. Displaced label connectors -> 5. Interior label backdrops -> 6. Node label Texts.
    let mut primitives = Vec::with_capacity(
        geom.visible_ribbons.len()
            + geom.nodes.len()
            + usize::from(!emitted_labels.header_primitives.is_empty())
            + emitted_labels.connector_primitives.len()
            + emitted_labels.backdrop_primitives.len()
            + emitted_labels.text_primitives.len(),
    );

    for ribbon in &geom.visible_ribbons {
        let Some(link) = spec.links.get(ribbon.link_idx) else {
            continue;
        };
        primitives.push(ChartPrimitive::tagged_one(
            ChartTag::target(
                ChartTarget::SankeyLink {
                    source_id: link.source.clone(),
                    target_id: link.target.clone(),
                },
                ChartPart::Shape,
                None,
            ),
            ribbon.build_primitive()?,
        ));
    }

    let mut node_bar_boxes = Vec::with_capacity(geom.nodes.len());
    let mut min_node_height: Option<Pt> = None;
    for (idx, &node) in geom.nodes.iter().enumerate() {
        let node_id = node_ids.get(idx).copied().unwrap_or_default();
        let (rect_prim, bar_aabb, bar_height) = build_node_rect_primitive(node, node_id)?;
        primitives.push(rect_prim);
        let stage_idx = topo.nodes.get(idx).map_or(0, |n| n.stage_idx);
        node_bar_boxes.push(SankeyNodeBarBox {
            stage_idx,
            aabb: bar_aabb,
        });
        min_node_height = Some(match min_node_height {
            Some(cur) => cur.min(bar_height),
            None => bar_height,
        });
    }
    let min_node_height = min_node_height.unwrap_or(Pt::ZERO);

    let mut skip_occlusions = 0_usize;
    for ribbon in &geom.visible_ribbons {
        let Some(link) = topo.links.get(ribbon.link_idx) else {
            continue;
        };
        let (Some(src), Some(dst)) = (
            topo.nodes.get(link.source_node),
            topo.nodes.get(link.target_node),
        ) else {
            continue;
        };
        if dst.stage_idx <= src.stage_idx + 1 {
            continue;
        }
        for bar in &node_bar_boxes {
            if bar.stage_idx > src.stage_idx
                && bar.stage_idx < dst.stage_idx
                && ribbon.overlaps_aabb(bar.aabb)
            {
                skip_occlusions += 1;
            }
        }
    }

    ChartPrimitive::push_tagged(
        &mut primitives,
        ChartTag::Chrome(ChartChromeKind::StageHeader),
        emitted_labels.header_primitives,
    );
    primitives.extend(emitted_labels.connector_primitives);
    primitives.extend(emitted_labels.backdrop_primitives);
    primitives.extend(emitted_labels.text_primitives);

    let mut diagnostics = Vec::new();
    if let Some(collision) = detect_sankey_label_collisions(
        viewport,
        &node_bar_boxes,
        &emitted_labels.node_label_boxes,
        &emitted_labels.header_boxes,
    ) {
        diagnostics.push(collision);
    }
    if let Some(missing_msg) = format_missing_glyphs_message(&missing_glyphs) {
        diagnostics.push(ChartDiagnostic {
            code: DiagnosticCode::MissingGlyph,
            severity: Severity::Error,
            message: missing_msg,
        });
    }

    let col_gap = pt_non_neg_from_f64("sankey.col_gap", geom.col_gap)?;
    let sankey_stats = Some(ChartSankeyStats::new(
        stage_count,
        node_count,
        link_count,
        col_gap,
        min_node_height,
        emitted_labels.displaced_labels,
        skip_occlusions,
    )?);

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
            legend: None,
            value_labels: None,
            segment_labels: None,
            end_labels: None,
            stacked_area: None,
            polar: None,
            sankey: sankey_stats,
            treemap: None,
        },
        diagnostics,
    })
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

fn topo_err_to_chart_err(err: SankeyTopologyError) -> ChartError {
    match err {
        SankeyTopologyError::TooFewStages { count } => ChartError::InvalidInput {
            field: "stages",
            message: format!("sankey requires at least 2 stages (got {count})"),
        },
        SankeyTopologyError::EmptyStage { stage_idx } => ChartError::InvalidInput {
            field: "stages",
            message: format!("stages[{stage_idx}].nodes must not be empty"),
        },
        SankeyTopologyError::EmptyLinks => ChartError::InvalidInput {
            field: "links",
            message: "sankey links must not be empty".to_owned(),
        },
        SankeyTopologyError::DuplicateNodeId {
            stage_idx,
            node_idx,
            id,
        } => ChartError::InvalidInput {
            field: "stages",
            message: format!("duplicate node id `{id}` at stages[{stage_idx}].nodes[{node_idx}]"),
        },
        SankeyTopologyError::NonFiniteNodeValue {
            stage_idx,
            node_idx,
            value,
        } => ChartError::InvalidInput {
            field: "stages",
            message: format!(
                "stages[{stage_idx}].nodes[{node_idx}].value must be finite (got {value})"
            ),
        },
        SankeyTopologyError::NonPositiveNodeValue {
            stage_idx,
            node_idx,
            value,
        } => ChartError::InvalidInput {
            field: "stages",
            message: format!(
                "stages[{stage_idx}].nodes[{node_idx}].value must be strictly positive (got {value})"
            ),
        },
        SankeyTopologyError::NonFiniteLinkValue { link_idx, value } => ChartError::InvalidInput {
            field: "links",
            message: format!("links[{link_idx}].value must be finite (got {value})"),
        },
        SankeyTopologyError::NonPositiveLinkValue { link_idx, value } => ChartError::InvalidInput {
            field: "links",
            message: format!("links[{link_idx}].value must be strictly positive (got {value})"),
        },
        SankeyTopologyError::UnknownLinkSource { link_idx, source } => ChartError::InvalidInput {
            field: "links",
            message: format!(
                "links[{link_idx}].source `{source}` does not match any declared node"
            ),
        },
        SankeyTopologyError::UnknownLinkTarget { link_idx, target } => ChartError::InvalidInput {
            field: "links",
            message: format!(
                "links[{link_idx}].target `{target}` does not match any declared node"
            ),
        },
        SankeyTopologyError::NonForwardLink {
            link_idx,
            source,
            source_stage,
            target,
            target_stage,
            kind,
        } => ChartError::InvalidInput {
            field: "links",
            message: format!(
                "links[{link_idx}] is a forbidden {} (`{source}` at stage {source_stage} -> `{target}` at stage {target_stage}); source stage must be strictly less than target stage",
                kind.as_str(),
            ),
        },
        SankeyTopologyError::DuplicateLink {
            link_idx,
            source,
            target,
        } => ChartError::InvalidInput {
            field: "links",
            message: format!("links[{link_idx}] duplicates link from `{source}` to `{target}`"),
        },
        SankeyTopologyError::LinkSumOverflow {
            link_idx,
            endpoint,
            node_id,
        } => ChartError::InvalidInput {
            field: "links",
            message: format!(
                "links[{link_idx}].value overflows finite f64 {endpoint} sum for node `{node_id}`"
            ),
        },
        SankeyTopologyError::IsolatedNode {
            stage_idx,
            node_idx,
            id,
        } => ChartError::InvalidInput {
            field: "stages",
            message: format!(
                "node `{id}` at stages[{stage_idx}].nodes[{node_idx}] is isolated (no incoming or outgoing links)"
            ),
        },
        SankeyTopologyError::NodeValueBelowFlow {
            stage_idx,
            node_idx,
            id,
            explicit_value,
            flow_value,
        } => ChartError::InvalidInput {
            field: "stages",
            message: format!(
                "stages[{stage_idx}].nodes[{node_idx}].value ({explicit_value}) for node `{id}` must be >= max(sum_in, sum_out) ({flow_value})"
            ),
        },
        SankeyTopologyError::StageSumOverflow {
            stage_idx,
            node_idx,
        } => ChartError::InvalidInput {
            field: "stages",
            message: format!(
                "stage {stage_idx} cumulative node sum overflows finite f64 range at node {node_idx}"
            ),
        },
        SankeyTopologyError::TotalInflowOverflow {
            stage_idx,
            node_idx,
        } => ChartError::InvalidInput {
            field: "stages",
            message: format!(
                "total inflow sum overflows finite f64 range at stages[{stage_idx}].nodes[{node_idx}]"
            ),
        },
        SankeyTopologyError::NodeShareUnderflow {
            stage_idx,
            node_idx,
            id,
        } => ChartError::InvalidInput {
            field: "stages",
            message: format!(
                "node `{id}` at stages[{stage_idx}].nodes[{node_idx}] share underflows to 0 relative to total inflow"
            ),
        },
        SankeyTopologyError::LinkRatioUnderflow { link_idx } => ChartError::InvalidInput {
            field: "links",
            message: format!(
                "links[{link_idx}].value ratio underflows to 0 relative to maximum stage sum"
            ),
        },
    }
}
