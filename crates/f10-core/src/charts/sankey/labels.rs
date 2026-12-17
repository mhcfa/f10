//! Sankey stage header & two-line/single-line node label measurement, per-column 1D PAV,
//! displaced connectors, ribbon-overlap backdrops, and `CHART_LABEL_COLLISION` checks.

use crate::charts::marks::{Aabb, emit_label_backdrop, expand_label_backdrop, scale_rgba_alpha};
use crate::charts::multi_scenario_lines::{PavLabelInput, cap_center_offsets, solve_pav_1d};
use crate::charts::scales::normalize_f64_zero;
use crate::charts::scene::{
    ChartDiagnostic, ChartError, ChartPrimitive, ChartStroke, ChartText, ChartTextAnchor,
    ChartTextBaseline, ChartViewport, TextBoxMetrics, chart_text_aabb, point_from_f64,
    pt_non_neg_from_f64,
};
use crate::charts::theme::{ChartTheme, ChartTypographyScale, ResolvedChartViewport};
use crate::diagnostic::{DiagnosticCode, Severity};
use crate::format::{ValueFormatSpec, format_number};
use crate::geometry::{Pt, Rect};
use crate::spec::{SankeyNodeLabelMode, StrokeStyle};
use crate::text::{FontMeasurer, MissingGlyph, TextMeasureStyle};

use super::geometry::{PlacedRibbon, SankeyDensity, SankeyGeometry};
use super::topology::SolvedTopology;
use super::{SankeyInput, SankeyStageInput};

const STAGE_HEADER_WEIGHT: u16 = 600;
const NODE_NAME_WEIGHT: u16 = 500;
const NODE_METRIC_WEIGHT: u16 = 400;
const CONNECTOR_STROKE_WIDTH_PT: f64 = 0.6;
const BACKDROP_ALPHA_SCALE: f32 = 0.85;
const PAV_QUANT_MARGIN_PT: f64 = 0.01;

/// Pre-measured optional stage header string and exact `CapCenter` extents.
#[derive(Debug, Clone)]
pub(super) struct PreparedStageHeader {
    pub(super) text: String,
    pub(super) metrics: TextBoxMetrics,
}

/// Aggregated stage header measurements across all columns.
#[derive(Debug, Clone)]
pub(super) struct PreparedStageHeaders {
    pub(super) headers: Vec<Option<PreparedStageHeader>>,
    pub(super) has_any: bool,
    pub(super) max_top_offset: f64,
    pub(super) band_height: f64,
}

impl PreparedStageHeaders {
    pub(super) fn width_at(&self, stage_idx: usize) -> f64 {
        self.headers
            .get(stage_idx)
            .and_then(|opt| opt.as_ref())
            .map_or(0.0, |h| f64::from(h.metrics.width.get()))
    }
}

/// Single measured line inside a Sankey node label.
#[derive(Debug, Clone)]
pub(super) struct PreparedLabelLine {
    pub(super) text: String,
    pub(super) metrics: TextBoxMetrics,
    pub(super) top_offset: f64,
    pub(super) bottom_offset: f64,
}

/// Pre-measured single-line or stacked two-line node label with exact union vertical extents.
#[derive(Debug, Clone)]
pub(super) struct PreparedNodeLabel {
    pub(super) line1: PreparedLabelLine,
    pub(super) line2: Option<PreparedLabelLine>,
    pub(super) width: f64,
    pub(super) top_offset: f64,
    pub(super) bottom_offset: f64,
}

/// Pre-measures all optional stage headers before any `CHART_TOO_SMALL` exit for `MISSING_GLYPH` parity.
pub(super) fn measure_stage_headers(
    stages: &[SankeyStageInput],
    family_refs: &[&str],
    typo: ChartTypographyScale,
    fonts: &dyn FontMeasurer,
    missing_glyphs: &mut Vec<MissingGlyph>,
) -> PreparedStageHeaders {
    let header_style = TextMeasureStyle {
        families: family_refs,
        size: typo.axis_label_size,
        weight: STAGE_HEADER_WEIGHT,
        italic: false,
        letter_spacing: Pt::ZERO,
        tnum: false,
    };

    let mut headers = Vec::with_capacity(stages.len());
    let mut has_any = false;
    let mut max_top_offset = 0.0_f64;
    let mut max_bot_offset = 0.0_f64;

    for stage in stages {
        match stage.label.as_deref() {
            Some(text) => {
                has_any = true;
                let measured = fonts.measure_text(text, &header_style);
                let metrics = TextBoxMetrics::from_measured(&measured);
                let (top_off, bot_off) = cap_center_offsets(metrics);
                max_top_offset = max_top_offset.max(top_off);
                max_bot_offset = max_bot_offset.max(bot_off);
                missing_glyphs.extend(measured.missing_glyphs);
                headers.push(Some(PreparedStageHeader {
                    text: text.to_owned(),
                    metrics,
                }));
            }
            None => headers.push(None),
        }
    }

    PreparedStageHeaders {
        headers,
        has_any,
        max_top_offset,
        band_height: if has_any {
            max_top_offset + max_bot_offset
        } else {
            0.0
        },
    }
}

/// Formats and pre-measures all enabled node labels before any `CHART_TOO_SMALL` exit for
/// `MISSING_GLYPH` parity.
pub(super) fn format_and_measure_node_labels(
    spec: &SankeyInput,
    topo: &SolvedTopology,
    family_refs: &[&str],
    typo: ChartTypographyScale,
    density: SankeyDensity,
    fonts: &dyn FontMeasurer,
    missing_glyphs: &mut Vec<MissingGlyph>,
) -> Result<Vec<Option<PreparedNodeLabel>>, ChartError> {
    let mode = spec.node_labels;
    if mode.is_none() {
        return Ok(vec![None; topo.nodes.len()]);
    }

    let default_pct_fmt = match mode {
        SankeyNodeLabelMode::NameAndPercent | SankeyNodeLabelMode::NameValueAndPercent
            if spec.percent_fmt.is_none() =>
        {
            Some(ValueFormatSpec::parse("{:.0%}")?)
        }
        SankeyNodeLabelMode::NameAndValue
        | SankeyNodeLabelMode::NameAndPercent
        | SankeyNodeLabelMode::NameValueAndPercent
        | SankeyNodeLabelMode::Name
        | SankeyNodeLabelMode::None => None,
    };
    let effective_pct_fmt = spec.percent_fmt.as_ref().or(default_pct_fmt.as_ref());

    let name_style = TextMeasureStyle {
        families: family_refs,
        size: typo.tick_size,
        weight: NODE_NAME_WEIGHT,
        italic: false,
        letter_spacing: Pt::ZERO,
        tnum: false,
    };
    let metric_style = TextMeasureStyle {
        families: family_refs,
        size: typo.value_size,
        weight: NODE_METRIC_WEIGHT,
        italic: false,
        letter_spacing: Pt::ZERO,
        tnum: true,
    };

    let mut labels = Vec::with_capacity(topo.nodes.len());
    let mut global_idx = 0_usize;

    for stage in &spec.stages {
        for node_in in &stage.nodes {
            let Some(topo_node) = topo.nodes.get(global_idx) else {
                global_idx += 1;
                labels.push(None);
                continue;
            };
            global_idx += 1;

            let m1_raw = fonts.measure_text(&node_in.label, &name_style);
            let m1 = TextBoxMetrics::from_measured(&m1_raw);
            let (t1, b1) = cap_center_offsets(m1);
            missing_glyphs.extend(m1_raw.missing_glyphs);
            let line1 = PreparedLabelLine {
                text: node_in.label.clone(),
                metrics: m1,
                top_offset: t1,
                bottom_offset: b1,
            };

            let metric_text = match mode {
                SankeyNodeLabelMode::Name => None,
                SankeyNodeLabelMode::NameAndValue => {
                    Some(format_number(topo_node.value, spec.value_fmt.as_ref())?)
                }
                SankeyNodeLabelMode::NameAndPercent => {
                    let pct = match effective_pct_fmt {
                        Some(fmt) => fmt.format(topo_node.share)?,
                        None => format_number(topo_node.share, None)?,
                    };
                    Some(pct)
                }
                SankeyNodeLabelMode::NameValueAndPercent => {
                    let val = format_number(topo_node.value, spec.value_fmt.as_ref())?;
                    let pct = match effective_pct_fmt {
                        Some(fmt) => fmt.format(topo_node.share)?,
                        None => format_number(topo_node.share, None)?,
                    };
                    Some(format!("{val} ({pct})"))
                }
                SankeyNodeLabelMode::None => continue,
            };

            let prepared = match metric_text {
                Some(m_text) => {
                    let m2_raw = fonts.measure_text(&m_text, &metric_style);
                    let m2 = TextBoxMetrics::from_measured(&m2_raw);
                    let (t2, b2) = cap_center_offsets(m2);
                    missing_glyphs.extend(m2_raw.missing_glyphs);
                    let width = f64::from(m1.width.get()).max(f64::from(m2.width.get()));
                    let total_h = (t1 + b1) + density.label_line_gap + (t2 + b2);
                    let half_h = 0.5 * total_h;
                    PreparedNodeLabel {
                        line1,
                        line2: Some(PreparedLabelLine {
                            text: m_text,
                            metrics: m2,
                            top_offset: t2,
                            bottom_offset: b2,
                        }),
                        width,
                        top_offset: half_h,
                        bottom_offset: half_h,
                    }
                }
                None => PreparedNodeLabel {
                    line1,
                    line2: None,
                    width: f64::from(m1.width.get()),
                    top_offset: t1,
                    bottom_offset: b1,
                },
            };

            labels.push(Some(prepared));
        }
    }

    Ok(labels)
}

/// Emitted header, connector, backdrop, and label primitives plus effective AABBs for collision checks.
pub(super) struct EmittedSankeyLabels {
    pub(super) header_primitives: Vec<ChartPrimitive>,
    pub(super) connector_primitives: Vec<ChartPrimitive>,
    pub(super) backdrop_primitives: Vec<ChartPrimitive>,
    pub(super) text_primitives: Vec<ChartPrimitive>,
    pub(super) header_boxes: Vec<Aabb>,
    pub(super) node_label_boxes: Vec<Aabb>,
}

/// Inputs for emitting Sankey headers, PAV-separated node labels, connectors, and backdrops.
pub(super) struct SankeyLabelEmitEnv<'a> {
    pub(super) topo: &'a SolvedTopology,
    pub(super) geom: &'a SankeyGeometry,
    pub(super) headers: &'a PreparedStageHeaders,
    pub(super) node_labels: &'a [Option<PreparedNodeLabel>],
    pub(super) node_label_mode: SankeyNodeLabelMode,
    pub(super) plot_box: Rect,
    pub(super) resolved: ResolvedChartViewport,
    pub(super) density: SankeyDensity,
    pub(super) theme: &'a ChartTheme,
}

/// Emits stage headers, per-column 1D PAV node labels, displaced connectors, and analytic
/// ribbon-overlap backdrops for interior stages.
pub(super) fn emit_sankey_headers_and_labels(
    env: &SankeyLabelEmitEnv<'_>,
) -> Result<EmittedSankeyLabels, ChartError> {
    let stage_count = env.topo.stage_nodes.len();
    let typo = env.resolved.typography;
    let is_compact = env.resolved.is_compact;
    let labels_enabled = !env.node_label_mode.is_none();

    let mut header_primitives = Vec::new();
    let mut header_boxes = Vec::new();

    if env.headers.has_any {
        let header_y = normalize_f64_zero(env.density.pad_outer + env.headers.max_top_offset);
        for (c, opt_hdr) in env.headers.headers.iter().enumerate() {
            let Some(hdr) = opt_hdr.as_ref() else {
                continue;
            };
            let col_l = env.geom.col_left.get(c).copied().unwrap_or(0.0);
            let col_r = env.geom.col_right.get(c).copied().unwrap_or(col_l);
            let (hx, anchor) = if c == 0 {
                if labels_enabled {
                    (col_r, ChartTextAnchor::End)
                } else {
                    (col_l, ChartTextAnchor::Start)
                }
            } else if c + 1 == stage_count {
                if labels_enabled {
                    (col_l, ChartTextAnchor::Start)
                } else {
                    (col_r, ChartTextAnchor::End)
                }
            } else {
                (col_l, ChartTextAnchor::Start)
            };

            let pos = point_from_f64("sankey.stage_header", hx, header_y)?;
            let rect = chart_text_aabb(pos, anchor, ChartTextBaseline::CapCenter, hdr.metrics)?;
            header_boxes.push(Aabb::from_rect(rect));
            header_primitives.push(ChartPrimitive::Text(ChartText {
                content: hdr.text.clone(),
                position: pos,
                anchor,
                baseline: ChartTextBaseline::CapCenter,
                size: typo.axis_label_size,
                weight: STAGE_HEADER_WEIGHT,
                italic: false,
                tnum: false,
                color: env.theme.muted_label_color,
            }));
        }
    }

    let mut connector_primitives = Vec::new();
    let mut backdrop_primitives = Vec::new();
    let mut text_primitives = Vec::new();
    let mut node_label_boxes = Vec::new();

    if !labels_enabled {
        return Ok(EmittedSankeyLabels {
            header_primitives,
            connector_primitives,
            backdrop_primitives,
            text_primitives,
            header_boxes,
            node_label_boxes,
        });
    }

    let plot_y = f64::from(env.plot_box.y().get());
    let plot_h = f64::from(env.plot_box.height().get());
    let plot_bottom = plot_y + plot_h;
    let allowed_top = (plot_y + PAV_QUANT_MARGIN_PT).min(plot_bottom);
    let allowed_bottom = (plot_bottom - PAV_QUANT_MARGIN_PT).max(allowed_top);

    let connector_stroke = ChartStroke {
        color: env.theme.axis_color,
        width: pt_non_neg_from_f64("sankey.connector.width", CONNECTOR_STROKE_WIDTH_PT)?,
        style: StrokeStyle::Solid,
    };
    let backdrop_fill = scale_rgba_alpha(env.theme.marker_halo_color, BACKDROP_ALPHA_SCALE);

    for (c, stage_node_ids) in env.topo.stage_nodes.iter().enumerate() {
        let mut pav_inputs = Vec::with_capacity(stage_node_ids.len());
        let mut col_entries = Vec::with_capacity(stage_node_ids.len());
        for &node_idx in stage_node_ids {
            let (Some(placed), Some(Some(lbl))) =
                (env.geom.nodes.get(node_idx), env.node_labels.get(node_idx))
            else {
                continue;
            };
            pav_inputs.push(PavLabelInput {
                target_y: placed.center_y,
                top_offset: lbl.top_offset,
                bottom_offset: lbl.bottom_offset,
            });
            col_entries.push((*placed, lbl));
        }
        if col_entries.is_empty() {
            continue;
        }

        let label_centers = solve_pav_1d(
            &pav_inputs,
            env.density.pav_min_gap,
            allowed_top,
            allowed_bottom,
        );

        let is_first = c == 0;
        let is_interior = c > 0 && c + 1 < stage_count;
        let col_l = env.geom.col_left.get(c).copied().unwrap_or(0.0);
        let col_r = env.geom.col_right.get(c).copied().unwrap_or(col_l);
        let (label_x, anchor) = if is_first {
            (col_l - env.density.label_gap, ChartTextAnchor::End)
        } else {
            (col_r + env.density.label_gap, ChartTextAnchor::Start)
        };

        for ((placed, lbl), label_cy) in col_entries.into_iter().zip(label_centers) {
            let raw_aabb =
                emit_node_label_lines(lbl, label_x, label_cy, anchor, env, &mut text_primitives)?;

            // Displaced connector when PAV shifts the label center outside `[node.y, node.y + node.h]`.
            if label_cy < placed.y || label_cy > placed.y + placed.h {
                let (node_edge_x, label_edge_x) = if is_first {
                    (placed.x, label_x + env.density.connector_inset)
                } else {
                    (placed.right, label_x - env.density.connector_inset)
                };
                connector_primitives.push(ChartPrimitive::Line {
                    start: point_from_f64("sankey.connector.start", node_edge_x, placed.center_y)?,
                    end: point_from_f64("sankey.connector.end", label_edge_x, label_cy)?,
                    stroke: connector_stroke,
                });
            }

            let effective_aabb = if is_interior
                && overlaps_any_visible_ribbon(&env.geom.visible_ribbons, raw_aabb)
            {
                let pill_rect =
                    expand_label_backdrop(raw_aabb, is_compact).to_rect("sankey.label_backdrop")?;
                emit_label_backdrop(&mut backdrop_primitives, pill_rect, backdrop_fill)?;
                Aabb::from_rect(pill_rect)
            } else {
                raw_aabb
            };

            node_label_boxes.push(effective_aabb);
        }
    }

    Ok(EmittedSankeyLabels {
        header_primitives,
        connector_primitives,
        backdrop_primitives,
        text_primitives,
        header_boxes,
        node_label_boxes,
    })
}

fn overlaps_any_visible_ribbon(ribbons: &[PlacedRibbon], aabb: Aabb) -> bool {
    ribbons.iter().any(|ribbon| ribbon.overlaps_aabb(aabb))
}

fn emit_node_label_lines(
    lbl: &PreparedNodeLabel,
    label_x: f64,
    label_cy: f64,
    anchor: ChartTextAnchor,
    env: &SankeyLabelEmitEnv<'_>,
    text_primitives: &mut Vec<ChartPrimitive>,
) -> Result<Aabb, ChartError> {
    let typo = env.resolved.typography;
    match lbl.line2.as_ref() {
        Some(line2) => {
            let union_top = label_cy - lbl.top_offset;
            let y1 = normalize_f64_zero(union_top + lbl.line1.top_offset);
            let y2 = normalize_f64_zero(
                union_top
                    + (lbl.line1.top_offset + lbl.line1.bottom_offset)
                    + env.density.label_line_gap
                    + line2.top_offset,
            );
            let pos1 = point_from_f64("sankey.label.line1", label_x, y1)?;
            let pos2 = point_from_f64("sankey.label.line2", label_x, y2)?;
            let rect1 = chart_text_aabb(
                pos1,
                anchor,
                ChartTextBaseline::CapCenter,
                lbl.line1.metrics,
            )?;
            let rect2 = chart_text_aabb(pos2, anchor, ChartTextBaseline::CapCenter, line2.metrics)?;

            text_primitives.push(ChartPrimitive::Text(ChartText {
                content: lbl.line1.text.clone(),
                position: pos1,
                anchor,
                baseline: ChartTextBaseline::CapCenter,
                size: typo.tick_size,
                weight: NODE_NAME_WEIGHT,
                italic: false,
                tnum: false,
                color: env.theme.label_color,
            }));
            text_primitives.push(ChartPrimitive::Text(ChartText {
                content: line2.text.clone(),
                position: pos2,
                anchor,
                baseline: ChartTextBaseline::CapCenter,
                size: typo.value_size,
                weight: NODE_METRIC_WEIGHT,
                italic: false,
                tnum: true,
                color: env.theme.muted_label_color,
            }));

            let a1 = Aabb::from_rect(rect1);
            let a2 = Aabb::from_rect(rect2);
            Ok(Aabb::from_ltrb(
                a1.left.min(a2.left),
                a1.top.min(a2.top),
                a1.right.max(a2.right),
                a1.bottom.max(a2.bottom),
            ))
        }
        None => {
            let pos1 = point_from_f64("sankey.label.line1", label_x, label_cy)?;
            let rect1 = chart_text_aabb(
                pos1,
                anchor,
                ChartTextBaseline::CapCenter,
                lbl.line1.metrics,
            )?;
            text_primitives.push(ChartPrimitive::Text(ChartText {
                content: lbl.line1.text.clone(),
                position: pos1,
                anchor,
                baseline: ChartTextBaseline::CapCenter,
                size: typo.tick_size,
                weight: NODE_NAME_WEIGHT,
                italic: false,
                tnum: false,
                color: env.theme.label_color,
            }));
            Ok(Aabb::from_rect(rect1))
        }
    }
}

/// Detects all Sankey label, header, node-bar, and viewport-exit collisions, emitting one
/// deterministic `CHART_LABEL_COLLISION` (`Severity::Error`) diagnostic when any occur.
pub(super) fn detect_sankey_label_collisions(
    viewport: ChartViewport,
    node_bar_boxes: &[Aabb],
    node_label_boxes: &[Aabb],
    header_boxes: &[Aabb],
) -> Option<ChartDiagnostic> {
    let viewport_aabb = Aabb::from_viewport(viewport);

    let mut label_pairs = 0_usize;
    for (idx, &a) in node_label_boxes.iter().enumerate() {
        if let Some(rest) = node_label_boxes.get(idx + 1..) {
            for &b in rest {
                if a.overlaps(b) {
                    label_pairs += 1;
                }
            }
        }
    }

    let label_bar_overlaps = node_label_boxes
        .iter()
        .filter(|&&lb| node_bar_boxes.iter().any(|&bar| lb.overlaps(bar)))
        .count();

    let label_header_overlaps = node_label_boxes
        .iter()
        .filter(|&&lb| header_boxes.iter().any(|&hdr| lb.overlaps(hdr)))
        .count();

    let mut header_pairs = 0_usize;
    for (idx, &a) in header_boxes.iter().enumerate() {
        if let Some(rest) = header_boxes.get(idx + 1..) {
            for &b in rest {
                if a.overlaps(b) {
                    header_pairs += 1;
                }
            }
        }
    }

    let header_bar_overlaps = header_boxes
        .iter()
        .filter(|&&hdr| node_bar_boxes.iter().any(|&bar| hdr.overlaps(bar)))
        .count();

    let labels_out_of_bounds = node_label_boxes
        .iter()
        .filter(|&&lb| lb.exceeds(viewport_aabb))
        .count();

    let headers_out_of_bounds = header_boxes
        .iter()
        .filter(|&&hdr| hdr.exceeds(viewport_aabb))
        .count();

    let mut reasons = Vec::new();
    if label_pairs > 0 {
        let unit = if label_pairs == 1 { "pair" } else { "pairs" };
        reasons.push(format!("{label_pairs} overlapping node label {unit}"));
    }
    if label_bar_overlaps > 0 {
        let unit = if label_bar_overlaps == 1 {
            "node label"
        } else {
            "node labels"
        };
        reasons.push(format!("{label_bar_overlaps} {unit} overlapping node bars"));
    }
    if label_header_overlaps > 0 {
        let unit = if label_header_overlaps == 1 {
            "node label"
        } else {
            "node labels"
        };
        reasons.push(format!(
            "{label_header_overlaps} {unit} overlapping stage headers"
        ));
    }
    if header_pairs > 0 {
        let unit = if header_pairs == 1 { "pair" } else { "pairs" };
        reasons.push(format!("{header_pairs} overlapping stage header {unit}"));
    }
    if header_bar_overlaps > 0 {
        let unit = if header_bar_overlaps == 1 {
            "stage header"
        } else {
            "stage headers"
        };
        reasons.push(format!(
            "{header_bar_overlaps} {unit} overlapping node bars"
        ));
    }
    if labels_out_of_bounds > 0 {
        let unit = if labels_out_of_bounds == 1 {
            "node label"
        } else {
            "node labels"
        };
        reasons.push(format!(
            "{labels_out_of_bounds} {unit} outside chart bounds"
        ));
    }
    if headers_out_of_bounds > 0 {
        let unit = if headers_out_of_bounds == 1 {
            "stage header"
        } else {
            "stage headers"
        };
        reasons.push(format!(
            "{headers_out_of_bounds} {unit} outside chart bounds"
        ));
    }

    if reasons.is_empty() {
        return None;
    }

    Some(ChartDiagnostic {
        code: DiagnosticCode::ChartLabelCollision,
        severity: Severity::Error,
        message: format!("sankey chart labels collide ({})", reasons.join(", ")),
    })
}
