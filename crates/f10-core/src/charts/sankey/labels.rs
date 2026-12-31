//! Sankey stage header & two-line/single-line node label measurement, per-column 1D PAV,
//! displaced connectors, ribbon-overlap backdrops, and `CHART_LABEL_COLLISION` checks.

use crate::charts::marks::{Aabb, emit_label_backdrop, expand_label_backdrop, scale_rgba_alpha};
use crate::charts::multi_scenario_lines::{PavLabelInput, cap_center_offsets, solve_pav_1d};
use crate::charts::scales::normalize_f64_zero;
use crate::charts::scene::{
    ChartDiagnostic, ChartError, ChartNumericText, ChartPrimitive, ChartSankeyDisplacedStats,
    ChartStroke, ChartText, ChartTextAnchor, ChartTextBaseline, ChartTextRenderStyle,
    ChartViewport, CollisionDetailList, MeasuredMultilineText, NumericSlot, ResolvedChartLabelText,
    TextBlockMetrics, TextBoxMetrics, chart_text_aabb, layout_multiline_text,
    measure_multiline_text, point_from_f64, pt_from_f64, pt_non_neg_from_f64, quote_collision_text,
};
use crate::charts::tag::{ChartPart, ChartTag, ChartTarget};
use crate::charts::theme::{ChartTheme, ChartTypographyScale, ResolvedChartViewport};
use crate::diagnostic::{DiagnosticCode, Severity};
use crate::format::{NumericSignMode, ValueFormatSpec};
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

/// Pre-measured optional single- or multi-line stage header and exact `CapCenter` extents.
#[derive(Debug, Clone)]
pub(super) struct PreparedStageHeader {
    pub(super) measured: MeasuredMultilineText,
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
            .map_or(0.0, |h| f64::from(h.measured.block.width.get()))
    }
}

fn block_cap_center_offsets(block: TextBlockMetrics) -> (f64, f64) {
    if block.line_count >= 2 {
        let half = 0.5 * f64::from(block.height.get());
        (half, half)
    } else {
        cap_center_offsets(block.single_line_box())
    }
}

/// Single measured metric line inside a Sankey node label.
#[derive(Debug, Clone)]
pub(super) struct PreparedLabelLine {
    pub(super) label: ResolvedChartLabelText,
    pub(super) metrics: TextBoxMetrics,
    pub(super) top_offset: f64,
}

/// Pre-measured single- or multi-line node name paired with optional metric line and exact union
/// vertical extents.
#[derive(Debug, Clone)]
pub(super) struct PreparedNodeLabel {
    pub(super) name: MeasuredMultilineText,
    pub(super) name_top_offset: f64,
    pub(super) name_bottom_offset: f64,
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
) -> Result<PreparedStageHeaders, ChartError> {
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
                let measured = measure_multiline_text(text, &header_style, fonts, missing_glyphs)?;
                let (top_off, bot_off) = block_cap_center_offsets(measured.block);
                max_top_offset = max_top_offset.max(top_off);
                max_bot_offset = max_bot_offset.max(bot_off);
                headers.push(Some(PreparedStageHeader { measured }));
            }
            None => headers.push(None),
        }
    }

    Ok(PreparedStageHeaders {
        headers,
        has_any,
        max_top_offset,
        band_height: if has_any {
            max_top_offset + max_bot_offset
        } else {
            0.0
        },
    })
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

            let name = measure_multiline_text(&node_in.label, &name_style, fonts, missing_glyphs)?;
            let (t1, b1) = block_cap_center_offsets(name.block);
            let name_w = f64::from(name.block.width.get());

            let metric_resolved = match mode {
                SankeyNodeLabelMode::Name => None,
                SankeyNodeLabelMode::NameAndValue => Some(ResolvedChartLabelText::from_numeric(
                    ChartNumericText::bare(
                        topo_node.value,
                        spec.value_fmt.clone(),
                        NumericSignMode::Standard,
                    )?,
                )?),
                SankeyNodeLabelMode::NameAndPercent => Some(ResolvedChartLabelText::from_numeric(
                    ChartNumericText::bare(
                        topo_node.share,
                        effective_pct_fmt.cloned(),
                        NumericSignMode::Standard,
                    )?,
                )?),
                SankeyNodeLabelMode::NameValueAndPercent => {
                    let val_slot = NumericSlot::new(
                        topo_node.value,
                        spec.value_fmt.clone(),
                        NumericSignMode::Standard,
                    )?;
                    let pct_slot = NumericSlot::new(
                        topo_node.share,
                        effective_pct_fmt.cloned(),
                        NumericSignMode::Standard,
                    )?;
                    Some(ResolvedChartLabelText::from_numeric(
                        ChartNumericText::pair(
                            String::new(),
                            val_slot,
                            " (".to_owned(),
                            pct_slot,
                            ")".to_owned(),
                        ),
                    )?)
                }
                SankeyNodeLabelMode::None => continue,
            };

            let prepared = match metric_resolved {
                Some(m_label) => {
                    let m2_raw = fonts.measure_text(&m_label.text, &metric_style);
                    let m2 = TextBoxMetrics::from_measured(&m2_raw);
                    let (t2, b2) = cap_center_offsets(m2);
                    missing_glyphs.extend(m2_raw.missing_glyphs);
                    let width = name_w.max(f64::from(m2.width.get()));
                    let total_h = (t1 + b1) + density.label_line_gap + (t2 + b2);
                    let half_h = 0.5 * total_h;
                    PreparedNodeLabel {
                        name,
                        name_top_offset: t1,
                        name_bottom_offset: b1,
                        line2: Some(PreparedLabelLine {
                            label: m_label,
                            metrics: m2,
                            top_offset: t2,
                        }),
                        width,
                        top_offset: half_h,
                        bottom_offset: half_h,
                    }
                }
                None => PreparedNodeLabel {
                    name,
                    name_top_offset: t1,
                    name_bottom_offset: b1,
                    line2: None,
                    width: name_w,
                    top_offset: t1,
                    bottom_offset: b1,
                },
            };

            labels.push(Some(prepared));
        }
    }

    Ok(labels)
}

/// Named Sankey node-label or stage-header AABB paired with its 0-based stage index.
pub(super) struct SankeyLabeledBox {
    pub(super) text: String,
    pub(super) stage_idx: usize,
    pub(super) aabb: Aabb,
}

/// Quantized Sankey node bar AABB paired with its 0-based stage index.
#[derive(Debug, Clone, Copy)]
pub(super) struct SankeyNodeBarBox {
    pub(super) stage_idx: usize,
    pub(super) aabb: Aabb,
}

/// Emitted header, connector, backdrop, and label primitives plus effective AABBs and displacement
/// telemetry for collision checks and layout audit.
pub(super) struct EmittedSankeyLabels {
    pub(super) header_primitives: Vec<ChartPrimitive>,
    pub(super) connector_primitives: Vec<ChartPrimitive>,
    pub(super) backdrop_primitives: Vec<ChartPrimitive>,
    pub(super) text_primitives: Vec<ChartPrimitive>,
    pub(super) header_boxes: Vec<SankeyLabeledBox>,
    pub(super) node_label_boxes: Vec<SankeyLabeledBox>,
    pub(super) displaced_labels: Option<ChartSankeyDisplacedStats>,
}

/// Inputs for emitting Sankey headers, PAV-separated node labels, connectors, and backdrops.
pub(super) struct SankeyLabelEmitEnv<'a> {
    pub(super) topo: &'a SolvedTopology,
    pub(super) geom: &'a SankeyGeometry,
    pub(super) node_ids: &'a [&'a str],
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
            let (leaves, rect) = layout_multiline_text(
                &hdr.measured,
                pos,
                anchor,
                ChartTextBaseline::CapCenter,
                ChartTextRenderStyle {
                    size: typo.axis_label_size,
                    weight: STAGE_HEADER_WEIGHT,
                    italic: false,
                    tnum: false,
                    color: env.theme.muted_label_color,
                },
            )?;
            header_boxes.push(SankeyLabeledBox {
                text: hdr.measured.text.clone(),
                stage_idx: c,
                aabb: Aabb::from_rect(rect),
            });
            header_primitives.extend(leaves);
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
            displaced_labels: None,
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

    let mut displaced_count = 0_usize;
    let mut max_shift_f64 = 0.0_f64;
    let mut min_interior_gap_f64: Option<f64> = None;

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
            col_entries.push((node_idx, *placed, lbl));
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
        let next_col_left_q = if is_interior {
            match env.geom.col_left.get(c + 1) {
                Some(&raw_next_left) => Some(f64::from(
                    pt_from_f64("sankey.node.x", raw_next_left)?.get(),
                )),
                None => None,
            }
        } else {
            None
        };
        let col_l = env.geom.col_left.get(c).copied().unwrap_or(0.0);
        let col_r = env.geom.col_right.get(c).copied().unwrap_or(col_l);
        let (label_x, anchor) = if is_first {
            (col_l - env.density.label_gap, ChartTextAnchor::End)
        } else {
            (col_r + env.density.label_gap, ChartTextAnchor::Start)
        };

        for ((node_idx, placed, lbl), label_cy) in col_entries.into_iter().zip(label_centers) {
            let node_id = env.node_ids.get(node_idx).copied().unwrap_or_default();
            let target = ChartTarget::SankeyNode {
                node_id: node_id.to_owned(),
            };
            let raw_aabb = emit_node_label_lines(
                lbl,
                target.clone(),
                label_x,
                label_cy,
                anchor,
                env,
                &mut text_primitives,
            )?;

            // Displaced connector when PAV shifts the label center outside `[node.y, node.y + node.h]`.
            if label_cy < placed.y || label_cy > placed.y + placed.h {
                displaced_count += 1;
                max_shift_f64 = max_shift_f64.max((label_cy - placed.center_y).abs());
                let (node_edge_x, label_edge_x) = if is_first {
                    (placed.x, label_x + env.density.connector_inset)
                } else {
                    (placed.right, label_x - env.density.connector_inset)
                };
                connector_primitives.push(ChartPrimitive::tagged_one(
                    ChartTag::target(target.clone(), ChartPart::Leader, None),
                    ChartPrimitive::Line {
                        start: point_from_f64(
                            "sankey.connector.start",
                            node_edge_x,
                            placed.center_y,
                        )?,
                        end: point_from_f64("sankey.connector.end", label_edge_x, label_cy)?,
                        stroke: connector_stroke,
                    },
                ));
            }

            let effective_aabb = if is_interior
                && overlaps_any_visible_ribbon(&env.geom.visible_ribbons, raw_aabb)
            {
                let pill_rect =
                    expand_label_backdrop(raw_aabb, is_compact).to_rect("sankey.label_backdrop")?;
                emit_label_backdrop(&mut backdrop_primitives, pill_rect, backdrop_fill, target)?;
                Aabb::from_rect(pill_rect)
            } else {
                raw_aabb
            };

            if let Some(next_left) = next_col_left_q {
                let gap = next_left - effective_aabb.right;
                min_interior_gap_f64 = Some(match min_interior_gap_f64 {
                    Some(cur) => cur.min(gap),
                    None => gap,
                });
            }

            node_label_boxes.push(SankeyLabeledBox {
                text: lbl.name.text.clone(),
                stage_idx: c,
                aabb: effective_aabb,
            });
        }
    }

    let max_shift_pt = if displaced_count == 0 {
        Pt::ZERO
    } else {
        let raw = pt_non_neg_from_f64("sankey.max_shift", max_shift_f64)?;
        if raw.is_positive() {
            raw
        } else {
            Pt::positive("sankey.max_shift", f32::MIN_POSITIVE)?
        }
    };
    let min_interior_gap = match min_interior_gap_f64 {
        Some(gap) => Some(pt_from_f64("sankey.min_interior_gap", gap)?),
        None => None,
    };
    let displaced_labels = Some(ChartSankeyDisplacedStats::new(
        displaced_count,
        max_shift_pt,
        min_interior_gap,
    )?);

    Ok(EmittedSankeyLabels {
        header_primitives,
        connector_primitives,
        backdrop_primitives,
        text_primitives,
        header_boxes,
        node_label_boxes,
        displaced_labels,
    })
}

fn overlaps_any_visible_ribbon(ribbons: &[PlacedRibbon], aabb: Aabb) -> bool {
    ribbons.iter().any(|ribbon| ribbon.overlaps_aabb(aabb))
}

fn emit_node_label_lines(
    lbl: &PreparedNodeLabel,
    target: ChartTarget,
    label_x: f64,
    label_cy: f64,
    anchor: ChartTextAnchor,
    env: &SankeyLabelEmitEnv<'_>,
    text_primitives: &mut Vec<ChartPrimitive>,
) -> Result<Aabb, ChartError> {
    let typo = env.resolved.typography;
    let label_tag = ChartTag::target(target, ChartPart::Label, None);
    let name_render_style = ChartTextRenderStyle {
        size: typo.tick_size,
        weight: NODE_NAME_WEIGHT,
        italic: false,
        tnum: false,
        color: env.theme.label_color,
    };
    match lbl.line2.as_ref() {
        Some(line2) => {
            let union_top = label_cy - lbl.top_offset;
            let y1 = normalize_f64_zero(union_top + lbl.name_top_offset);
            let y2 = normalize_f64_zero(
                union_top
                    + (lbl.name_top_offset + lbl.name_bottom_offset)
                    + env.density.label_line_gap
                    + line2.top_offset,
            );
            let pos1 = point_from_f64("sankey.label.line1", label_x, y1)?;
            let pos2 = point_from_f64("sankey.label.line2", label_x, y2)?;
            let (mut leaves, rect1) = layout_multiline_text(
                &lbl.name,
                pos1,
                anchor,
                ChartTextBaseline::CapCenter,
                name_render_style,
            )?;
            let rect2 = chart_text_aabb(pos2, anchor, ChartTextBaseline::CapCenter, line2.metrics)?;
            leaves.push(ChartPrimitive::Text(ChartText {
                content: line2.label.text.clone(),
                position: pos2,
                anchor,
                baseline: ChartTextBaseline::CapCenter,
                size: typo.value_size,
                weight: NODE_METRIC_WEIGHT,
                italic: false,
                tnum: true,
                color: env.theme.muted_label_color,
                #[cfg(any(feature = "raster", test))]
                numeric: line2.label.numeric.clone().map(Box::new),
            }));
            ChartPrimitive::push_tagged(text_primitives, label_tag, leaves);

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
            let (leaves, rect1) = layout_multiline_text(
                &lbl.name,
                pos1,
                anchor,
                ChartTextBaseline::CapCenter,
                name_render_style,
            )?;
            ChartPrimitive::push_tagged(text_primitives, label_tag, leaves);
            Ok(Aabb::from_rect(rect1))
        }
    }
}

/// Detects all Sankey label, header, node-bar, and viewport-exit collisions, emitting one
/// deterministic `CHART_LABEL_COLLISION` (`Severity::Error`) diagnostic with capped culprit
/// details when any occur.
pub(super) fn detect_sankey_label_collisions(
    viewport: ChartViewport,
    node_bar_boxes: &[SankeyNodeBarBox],
    node_label_boxes: &[SankeyLabeledBox],
    header_boxes: &[SankeyLabeledBox],
) -> Option<ChartDiagnostic> {
    let viewport_aabb = Aabb::from_viewport(viewport);

    let mut label_pairs = CollisionDetailList::default();
    for (idx, a) in node_label_boxes.iter().enumerate() {
        if let Some(rest) = node_label_boxes.get(idx + 1..) {
            for b in rest {
                if a.aabb.overlaps(b.aabb) {
                    label_pairs.record(|| {
                        let qa = quote_collision_text(&a.text);
                        let qb = quote_collision_text(&b.text);
                        if a.stage_idx == b.stage_idx {
                            format!("{qa} vs {qb} (stage {})", a.stage_idx)
                        } else {
                            format!(
                                "{qa} (stage {}) vs {qb} (stage {})",
                                a.stage_idx, b.stage_idx
                            )
                        }
                    });
                }
            }
        }
    }

    let mut label_bar_overlaps = CollisionDetailList::default();
    for lb in node_label_boxes {
        if let Some(bar) = node_bar_boxes.iter().find(|bar| lb.aabb.overlaps(bar.aabb)) {
            label_bar_overlaps.record(|| {
                format!(
                    "{} (stage {}) -> stage {}",
                    quote_collision_text(&lb.text),
                    lb.stage_idx,
                    bar.stage_idx
                )
            });
        }
    }

    let mut label_header_overlaps = CollisionDetailList::default();
    for lb in node_label_boxes {
        if header_boxes.iter().any(|hdr| lb.aabb.overlaps(hdr.aabb)) {
            label_header_overlaps.record(|| {
                format!(
                    "{} (stage {})",
                    quote_collision_text(&lb.text),
                    lb.stage_idx
                )
            });
        }
    }

    let mut header_pairs = CollisionDetailList::default();
    for (idx, a) in header_boxes.iter().enumerate() {
        if let Some(rest) = header_boxes.get(idx + 1..) {
            for b in rest {
                if a.aabb.overlaps(b.aabb) {
                    header_pairs.record(|| {
                        format!(
                            "{} (stage {}) vs {} (stage {})",
                            quote_collision_text(&a.text),
                            a.stage_idx,
                            quote_collision_text(&b.text),
                            b.stage_idx,
                        )
                    });
                }
            }
        }
    }

    let mut header_bar_overlaps = CollisionDetailList::default();
    for hdr in header_boxes {
        if node_bar_boxes.iter().any(|bar| hdr.aabb.overlaps(bar.aabb)) {
            header_bar_overlaps.record(|| {
                format!(
                    "{} (stage {})",
                    quote_collision_text(&hdr.text),
                    hdr.stage_idx
                )
            });
        }
    }

    let mut labels_out_of_bounds = CollisionDetailList::default();
    for lb in node_label_boxes {
        if lb.aabb.exceeds(viewport_aabb) {
            labels_out_of_bounds.record(|| {
                format!(
                    "{} (stage {})",
                    quote_collision_text(&lb.text),
                    lb.stage_idx
                )
            });
        }
    }

    let mut headers_out_of_bounds = CollisionDetailList::default();
    for hdr in header_boxes {
        if hdr.aabb.exceeds(viewport_aabb) {
            headers_out_of_bounds.record(|| {
                format!(
                    "{} (stage {})",
                    quote_collision_text(&hdr.text),
                    hdr.stage_idx
                )
            });
        }
    }

    let mut reasons = Vec::new();
    if label_pairs.count() > 0 {
        let n = label_pairs.count();
        let unit = if n == 1 { "pair" } else { "pairs" };
        reasons.push(format!(
            "{n} overlapping node label {unit}{}",
            label_pairs.suffix()
        ));
    }
    if label_bar_overlaps.count() > 0 {
        let n = label_bar_overlaps.count();
        let unit = if n == 1 { "node label" } else { "node labels" };
        reasons.push(format!(
            "{n} {unit} overlapping node bars{}",
            label_bar_overlaps.suffix()
        ));
    }
    if label_header_overlaps.count() > 0 {
        let n = label_header_overlaps.count();
        let unit = if n == 1 { "node label" } else { "node labels" };
        reasons.push(format!(
            "{n} {unit} overlapping stage headers{}",
            label_header_overlaps.suffix()
        ));
    }
    if header_pairs.count() > 0 {
        let n = header_pairs.count();
        let unit = if n == 1 { "pair" } else { "pairs" };
        reasons.push(format!(
            "{n} overlapping stage header {unit}{}",
            header_pairs.suffix()
        ));
    }
    if header_bar_overlaps.count() > 0 {
        let n = header_bar_overlaps.count();
        let unit = if n == 1 {
            "stage header"
        } else {
            "stage headers"
        };
        reasons.push(format!(
            "{n} {unit} overlapping node bars{}",
            header_bar_overlaps.suffix()
        ));
    }
    if labels_out_of_bounds.count() > 0 {
        let n = labels_out_of_bounds.count();
        let unit = if n == 1 { "node label" } else { "node labels" };
        reasons.push(format!(
            "{n} {unit} outside chart bounds{}",
            labels_out_of_bounds.suffix()
        ));
    }
    if headers_out_of_bounds.count() > 0 {
        let n = headers_out_of_bounds.count();
        let unit = if n == 1 {
            "stage header"
        } else {
            "stage headers"
        };
        reasons.push(format!(
            "{n} {unit} outside chart bounds{}",
            headers_out_of_bounds.suffix()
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

#[cfg(test)]
mod tests {
    use super::{SankeyLabeledBox, SankeyNodeBarBox, detect_sankey_label_collisions};
    use crate::charts::marks::Aabb;
    use crate::charts::scene::ChartViewport;
    use crate::charts::tests::pt;
    use crate::diagnostic::{DiagnosticCode, Severity};

    #[test]
    fn detect_sankey_label_collisions_formats_all_seven_clauses_and_caps_at_three() {
        let vp = ChartViewport::new(pt(300.0), pt(200.0)).unwrap();

        // 1. All 7 clauses simultaneously, including same-stage vs cross-stage label pairs and
        // stage-major first-hit bar stage selection when a label overlaps bars from stages 1 & 2.
        let bars = [
            SankeyNodeBarBox {
                stage_idx: 1,
                aabb: Aabb::from_ltrb(80.0, 90.0, 90.0, 120.0),
            },
            SankeyNodeBarBox {
                stage_idx: 2,
                aabb: Aabb::from_ltrb(85.0, 90.0, 95.0, 120.0),
            },
            SankeyNodeBarBox {
                stage_idx: 2,
                aabb: Aabb::from_ltrb(200.0, 20.0, 212.0, 50.0),
            },
        ];
        let labels = [
            // Same-stage pair: Alpha (stage 1) vs Beta (stage 1)
            SankeyLabeledBox {
                text: "Alpha".to_owned(),
                stage_idx: 1,
                aabb: Aabb::from_ltrb(10.0, 50.0, 40.0, 62.0),
            },
            SankeyLabeledBox {
                text: "Beta".to_owned(),
                stage_idx: 1,
                aabb: Aabb::from_ltrb(30.0, 54.0, 60.0, 66.0),
            },
            // Cross-stage pair: Beta (stage 1) vs Gamma (stage 2)
            SankeyLabeledBox {
                text: "Gamma".to_owned(),
                stage_idx: 2,
                aabb: Aabb::from_ltrb(50.0, 58.0, 75.0, 70.0),
            },
            // Overlaps BOTH stage 1 bar and stage 2 bar -> must report stage 1 (first hit).
            SankeyLabeledBox {
                text: "HitTwoBars".to_owned(),
                stage_idx: 0,
                aabb: Aabb::from_ltrb(78.0, 96.0, 98.0, 108.0),
            },
            // Overlaps header "Hdr Zero"
            SankeyLabeledBox {
                text: "LblHitHdr".to_owned(),
                stage_idx: 2,
                aabb: Aabb::from_ltrb(120.0, 12.0, 150.0, 22.0),
            },
            // Outside right viewport edge
            SankeyLabeledBox {
                text: "ClippedLbl".to_owned(),
                stage_idx: 0,
                aabb: Aabb::from_ltrb(285.0, 150.0, 315.0, 162.0),
            },
        ];
        let headers = [
            SankeyLabeledBox {
                text: "Hdr Zero".to_owned(),
                stage_idx: 0,
                aabb: Aabb::from_ltrb(115.0, 8.0, 155.0, 18.0),
            },
            SankeyLabeledBox {
                text: "Hdr One".to_owned(),
                stage_idx: 1,
                aabb: Aabb::from_ltrb(150.0, 8.0, 185.0, 18.0),
            },
            // Overlaps stage-2 bar at [200..212, 20..50]
            SankeyLabeledBox {
                text: "HdrHitBar".to_owned(),
                stage_idx: 2,
                aabb: Aabb::from_ltrb(195.0, 15.0, 225.0, 25.0),
            },
            // Outside right viewport edge
            SankeyLabeledBox {
                text: "ClippedHdr".to_owned(),
                stage_idx: 3,
                aabb: Aabb::from_ltrb(280.0, 8.0, 320.0, 18.0),
            },
        ];

        let diag = detect_sankey_label_collisions(vp, &bars, &labels, &headers)
            .expect("expected CHART_LABEL_COLLISION across all 7 Sankey clauses");
        assert_eq!(diag.code, DiagnosticCode::ChartLabelCollision);
        assert_eq!(diag.severity, Severity::Error);
        assert_eq!(
            diag.message,
            concat!(
                "sankey chart labels collide (",
                "2 overlapping node label pairs [\"Alpha\" vs \"Beta\" (stage 1), \"Beta\" (stage 1) vs \"Gamma\" (stage 2)], ",
                "1 node label overlapping node bars [\"HitTwoBars\" (stage 0) -> stage 1], ",
                "1 node label overlapping stage headers [\"LblHitHdr\" (stage 2)], ",
                "1 overlapping stage header pair [\"Hdr Zero\" (stage 0) vs \"Hdr One\" (stage 1)], ",
                "1 stage header overlapping node bars [\"HdrHitBar\" (stage 2)], ",
                "1 node label outside chart bounds [\"ClippedLbl\" (stage 0)], ",
                "1 stage header outside chart bounds [\"ClippedHdr\" (stage 3)]",
                ")",
            )
        );

        // 2. Cap > 3 items with `, +<rest> more` on both pair and single-label clauses.
        let five_oob: Vec<SankeyLabeledBox> = (0..5)
            .map(|i| SankeyLabeledBox {
                text: format!("L{i}"),
                stage_idx: i % 2,
                aabb: Aabb::from_ltrb(
                    290.0,
                    10.0 + f64::from(i as u16) * 20.0,
                    320.0,
                    20.0 + f64::from(i as u16) * 20.0,
                ),
            })
            .collect();
        let diag_oob = detect_sankey_label_collisions(vp, &[], &five_oob, &[])
            .expect("expected capped OOB collision");
        assert_eq!(
            diag_oob.message,
            "sankey chart labels collide (5 node labels outside chart bounds [\"L0\" (stage 0), \"L1\" (stage 1), \"L2\" (stage 0), +2 more])"
        );

        // 4 mutually overlapping labels -> C(4, 2) = 6 pairs, capped at 3 + 3 more.
        let four_stacked: Vec<SankeyLabeledBox> = (0..4)
            .map(|i| SankeyLabeledBox {
                text: format!("N{i}"),
                stage_idx: 1,
                aabb: Aabb::from_ltrb(20.0, 20.0, 60.0, 32.0),
            })
            .collect();
        let diag_pairs = detect_sankey_label_collisions(vp, &[], &four_stacked, &[])
            .expect("expected capped pair collision");
        assert_eq!(
            diag_pairs.message,
            "sankey chart labels collide (6 overlapping node label pairs [\"N0\" vs \"N1\" (stage 1), \"N0\" vs \"N2\" (stage 1), \"N0\" vs \"N3\" (stage 1), +3 more])"
        );
    }
}
