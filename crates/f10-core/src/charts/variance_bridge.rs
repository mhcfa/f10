//! Pure-Rust `varianceBridge` vertical waterfall / variance-bridge chart preset.

use std::num::NonZeroUsize;

use crate::charts::bars::{
    InsideBarFallbackProbe, InsideBarLabelPlacement, InsideBarProbeSide, PremeasureInsideEntry,
    PremeasureLabelEntry, TOTAL_LABEL_WEIGHT, VALUE_LABEL_WEIGHT, ValueLabelMode, VerticalBarLabel,
    VerticalBarRect, VerticalLabelPads, VerticalLabelPlacement, VerticalPlotBounds,
    VerticalPremeasureArgs, apply_vertical_bar_frame_pads, compute_bar_label_headroom,
    compute_inside_bar_label, compute_vertical_bar_label_geometry, emit_vertical_bar_label,
    format_bare_numeric_label, premeasure_inside_bar_labels, premeasure_vertical_bar_labels,
    resolve_bar_label, value_label_placement,
};
use crate::charts::cartesian::{
    AXIS_LINE_WIDTH_PT, CartesianChrome, CartesianFrameSpec, ChartLegendLoc, ChartOrientation,
    LegendEntry, LegendSwatch, ValueDomainMode, ZeroBaselinePolicy,
    render_cartesian_frame_with_premeasured, tick_mark_len_for_viewport,
};
use crate::charts::marks::{
    Aabb, AxisLimitKind, BarHostRect, BarLabelHost, BarLabelPlacement, BarObstacleSpan, ChartMark,
    GrowthArrowPadOptions, GrowthArrowPrimaryLabels, PresetLegendDefault, PrimaryBarLabelHost,
    PrimaryLabelEntry, PrimaryOverlayContext, Segment2D, SeriesObstacles,
    apply_growth_arrow_frame_pads, collect_fixed_mark_marker_obstacles, collect_mark_domain_values,
    extract_secondary_axis_spec, finalize_overlay_marks_and_collisions, resolve_chart_legend,
    validate_marks,
};
use crate::charts::scales::{validate_multiline_chart_text, validate_optional_chart_text};
use crate::charts::scene::{
    ChartClipState, ChartError, ChartOutput, ChartPrimitive, ChartStroke, ChartTextAnchor,
    ChartTextBaseline, ChartTextRenderStyle, ChartValueLabelStats, ChartViewport,
    MeasuredMultilineText, ResolvedChartLabelText, layout_multiline_text, pt_from_f64,
    pt_non_neg_from_f64,
};
use crate::charts::tag::{ChartGeometryAnchor, ChartPart, ChartTag, ChartTarget};
use crate::charts::theme::{ChartTheme, choose_contrasting_color, resolve_legible_label_color};
use crate::format::{NumericSignMode, ValueFormatSpec};
use crate::geometry::{Point, Pt, normalize_f64_zero};
use crate::spec::{BridgeStepKind, ChartVisibility, Rgba, StrokeStyle};
use crate::text::{FontMeasurer, TextMeasureStyle};

/// Categorical band padding fraction (`bar_width = step * (1 - 0.34)`).
pub const VARIANCE_BRIDGE_BAND_PADDING: f64 = 0.34;

const CONNECTOR_WIDTH_PT: f64 = 0.75;
const BRIDGE_TOTAL_CONTINUITY_REL_TOL: f64 = 1e-9;
const ZERO_SPINE_CLEARANCE_PT: f64 = 1.0;
const DEFAULT_TOTAL_LABEL: &str = "Total";
const DEFAULT_POSITIVE_LABEL: &str = "Positive";
const DEFAULT_NEGATIVE_LABEL: &str = "Negative";

/// Single labeled step input inside `VarianceBridgeInput`.
#[derive(Debug, Clone, PartialEq)]
pub struct VarianceBridgeStepInput {
    pub label: String,
    pub kind: BridgeStepKind,
    pub value: f64,
    pub color: Option<Rgba>,
    pub value_label: Option<String>,
}

/// Bound, theme-token-free input for the `varianceBridge` chart preset.
#[derive(Debug, Clone, PartialEq)]
pub struct VarianceBridgeInput {
    pub steps: Vec<VarianceBridgeStepInput>,
    pub total_color: Option<Rgba>,
    pub positive_color: Option<Rgba>,
    pub negative_color: Option<Rgba>,
    pub total_label: Option<String>,
    pub positive_label: Option<String>,
    pub negative_label: Option<String>,
    pub axis_label: Option<String>,
    pub value_fmt: Option<ValueFormatSpec>,
    pub y_lim: Option<(f64, f64)>,
    pub value_label_mode: ValueLabelMode,
    pub category_tick_step: Option<NonZeroUsize>,
    pub legend_loc: Option<ChartLegendLoc>,
    pub legend_ncol: Option<NonZeroUsize>,
    pub chrome: CartesianChrome,
    pub marks: Vec<ChartMark>,
}

/// Exact `step_idx` attribution when a `Delta` step overflows finite IEEE-754 `f64` accumulation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct BridgeOverflowError {
    pub step_idx: usize,
}

/// Accumulated floating or total step interval `[start, end]` with ordered bounds `[lo, hi]`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct AccumulatedBridgeStep {
    pub kind: BridgeStepKind,
    pub value: f64,
    pub start: f64,
    pub end: f64,
    pub lo: f64,
    pub hi: f64,
}

/// Per-step variance bridge accumulation shared by Pass 1 ingest and Pass 3 rendering.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct AccumulatedBridge {
    pub steps: Vec<AccumulatedBridgeStep>,
}

impl AccumulatedBridge {
    /// Returns every step's `start` and `end` (`2 * steps.len()` finite `-0.0`-normalized `f64`s).
    pub(crate) fn domain_values(&self) -> Vec<f64> {
        let mut out = Vec::with_capacity(self.steps.len().saturating_mul(2));
        for step in &self.steps {
            out.push(step.start);
            out.push(step.end);
        }
        out
    }
}

/// Accumulates running variance-bridge intervals from an initial cursor of `0.0`, checking
/// `cursor + delta` for IEEE-754 `f64` finiteness on every `Delta` step.
///
/// Callers must guarantee every input `value` is finite; `-0.0` is normalized to `+0.0`.
pub(crate) fn accumulate_bridge_steps<I>(steps: I) -> Result<AccumulatedBridge, BridgeOverflowError>
where
    I: IntoIterator<Item = (BridgeStepKind, f64)>,
{
    let iter = steps.into_iter();
    let (lower, _) = iter.size_hint();
    let mut accumulated = Vec::with_capacity(lower);
    let mut cursor = 0.0_f64;

    for (step_idx, (kind, raw_val)) in iter.enumerate() {
        let value = normalize_f64_zero(raw_val);
        let (start, end) = match kind {
            BridgeStepKind::Total => {
                cursor = value;
                (0.0, value)
            }
            BridgeStepKind::Delta => {
                let start = cursor;
                let next = cursor + value;
                if !next.is_finite() {
                    return Err(BridgeOverflowError { step_idx });
                }
                let end = normalize_f64_zero(next);
                cursor = end;
                (start, end)
            }
        };
        accumulated.push(AccumulatedBridgeStep {
            kind,
            value,
            start,
            end,
            lo: start.min(end),
            hi: start.max(end),
        });
    }

    Ok(AccumulatedBridge { steps: accumulated })
}

fn bridge_total_matches_cursor(prev_end: f64, total_value: f64, domain_span: f64) -> bool {
    let diff = (prev_end - total_value).abs();
    let scale = prev_end.abs().max(total_value.abs()).max(domain_span);
    diff <= scale * BRIDGE_TOTAL_CONTINUITY_REL_TOL
}

const fn step_label_weight(kind: BridgeStepKind) -> u16 {
    match kind {
        BridgeStepKind::Total => TOTAL_LABEL_WEIGHT,
        BridgeStepKind::Delta => VALUE_LABEL_WEIGHT,
    }
}

fn format_step_label(
    kind: BridgeStepKind,
    value: f64,
    value_fmt: Option<&ValueFormatSpec>,
) -> Result<ResolvedChartLabelText, ChartError> {
    let sign_mode = match kind {
        BridgeStepKind::Total => NumericSignMode::Standard,
        BridgeStepKind::Delta => NumericSignMode::SignedDelta,
    };
    format_bare_numeric_label(value, value_fmt, sign_mode)
}

fn resolve_step_label_text(
    override_label: Option<&str>,
    kind: BridgeStepKind,
    value: f64,
    value_fmt: Option<&ValueFormatSpec>,
) -> Result<ResolvedChartLabelText, ChartError> {
    match override_label {
        Some(text) => Ok(ResolvedChartLabelText::plain(text.to_owned())),
        None => format_step_label(kind, value, value_fmt),
    }
}

fn step_label_anchor_and_placement(
    step: &AccumulatedBridgeStep,
    baseline_val: f64,
) -> (f64, VerticalLabelPlacement) {
    match step.kind {
        BridgeStepKind::Total => (step.value, value_label_placement(step.value, baseline_val)),
        BridgeStepKind::Delta => {
            if step.value > 0.0 {
                (step.end, VerticalLabelPlacement::Above)
            } else if step.value < 0.0 {
                (step.end, VerticalLabelPlacement::Below)
            } else {
                (step.start, value_label_placement(step.start, baseline_val))
            }
        }
    }
}

fn build_legend_entries(
    spec: &VarianceBridgeInput,
    steps: &[AccumulatedBridgeStep],
    total_color: Rgba,
    positive_color: Rgba,
    negative_color: Rgba,
) -> Vec<LegendEntry> {
    let mut has_total = false;
    let mut has_positive = false;
    let mut has_negative = false;
    for (step, input_step) in steps.iter().zip(&spec.steps) {
        if input_step.color.is_some() {
            continue;
        }
        match step.kind {
            BridgeStepKind::Total => has_total = true,
            BridgeStepKind::Delta => {
                if step.value > 0.0 {
                    has_positive = true;
                } else if step.value < 0.0 {
                    has_negative = true;
                }
            }
        }
    }

    let mut entries = Vec::with_capacity(3);
    if has_total {
        entries.push(LegendEntry {
            label: spec
                .total_label
                .clone()
                .unwrap_or_else(|| DEFAULT_TOTAL_LABEL.to_owned()),
            color: total_color,
            swatch: LegendSwatch::Box,
        });
    }
    if has_positive {
        entries.push(LegendEntry {
            label: spec
                .positive_label
                .clone()
                .unwrap_or_else(|| DEFAULT_POSITIVE_LABEL.to_owned()),
            color: positive_color,
            swatch: LegendSwatch::Box,
        });
    }
    if has_negative {
        entries.push(LegendEntry {
            label: spec
                .negative_label
                .clone()
                .unwrap_or_else(|| DEFAULT_NEGATIVE_LABEL.to_owned()),
            color: negative_color,
            swatch: LegendSwatch::Box,
        });
    }
    entries
}

/// Renders a vertical zero-anchored `varianceBridge` waterfall chart at the resolved `viewport`.
pub fn render_variance_bridge(
    spec: &VarianceBridgeInput,
    viewport: ChartViewport,
    theme: &ChartTheme,
    fonts: &dyn FontMeasurer,
) -> Result<ChartOutput, ChartError> {
    if spec.steps.is_empty() {
        return Err(ChartError::InvalidInput {
            field: "steps",
            message: "steps must not be empty".to_owned(),
        });
    }
    let mut categories = Vec::with_capacity(spec.steps.len());
    for (idx, step) in spec.steps.iter().enumerate() {
        validate_multiline_chart_text("steps", &format!("steps[{idx}].label"), &step.label)?;
        if !step.value.is_finite() {
            return Err(ChartError::InvalidInput {
                field: "steps",
                message: format!("steps[{idx}].value must be finite (got {})", step.value),
            });
        }
        if let Some(vl) = step.value_label.as_deref() {
            if !spec.value_label_mode.is_enabled() {
                return Err(ChartError::InvalidInput {
                    field: "steps",
                    message: format!(
                        "steps[{idx}].value_label cannot be set when show_values is false"
                    ),
                });
            }
            validate_multiline_chart_text("steps", &format!("steps[{idx}].value_label"), vl)?;
        }
        categories.push(step.label.clone());
    }
    validate_optional_chart_text("total_label", spec.total_label.as_deref())?;
    validate_optional_chart_text("positive_label", spec.positive_label.as_deref())?;
    validate_optional_chart_text("negative_label", spec.negative_label.as_deref())?;
    validate_marks(
        &spec.marks,
        spec.steps.len(),
        ChartOrientation::Vertical,
        None,
    )?;

    let resolved_vp = theme.resolve_viewport(viewport)?;
    let accumulated = accumulate_bridge_steps(spec.steps.iter().map(|s| (s.kind, s.value)))
        .map_err(|err| ChartError::InvalidInput {
            field: "steps",
            message: format!(
                "steps[{}].value causes cumulative sum overflow",
                err.step_idx
            ),
        })?;
    let domain_values = accumulated.domain_values();

    let (extra_domain_values, mark_domain_values) = if spec.y_lim.is_some() {
        (Vec::new(), Vec::new())
    } else {
        let mut extra =
            compute_bar_label_headroom(&domain_values, spec.value_label_mode.headroom(), "steps")?;
        let mark_vals = collect_mark_domain_values(&spec.marks)?;
        extra.extend_from_slice(&mark_vals);
        (extra, mark_vals)
    };

    let bottom_tick_mark_len = tick_mark_len_for_viewport(resolved_vp, spec.chrome.tick_marks);

    let total_color = spec.total_color.unwrap_or(theme.actual_color);
    let positive_color = spec.positive_color.unwrap_or(theme.positive_color);
    let negative_color = spec.negative_color.unwrap_or(theme.negative_color);
    let preset_legend_entries = build_legend_entries(
        spec,
        &accumulated.steps,
        total_color,
        positive_color,
        negative_color,
    );
    let (legend_entries, legend_loc) = resolve_chart_legend(
        preset_legend_entries,
        &spec.marks,
        spec.legend_loc,
        PresetLegendDefault::SuppressByDefault,
        theme,
    );

    let secondary_axis = extract_secondary_axis_spec(&spec.marks, theme)?;
    let mut frame_spec = CartesianFrameSpec {
        orientation: ChartOrientation::Vertical,
        categories,
        domain_values,
        extra_domain_values,
        domain_mode: ValueDomainMode::ZeroAnchored,
        explicit_lim: spec.y_lim,
        band_padding: VARIANCE_BRIDGE_BAND_PADDING,
        axis_label: spec.axis_label.clone(),
        value_fmt: spec.value_fmt.clone(),
        secondary_axis,
        forecast_start: None,
        forecast_tick_color: None,
        category_tick_step: spec.category_tick_step,
        legend_entries,
        legend_loc,
        legend_ncol: spec.legend_ncol,
        chrome: spec.chrome,
        top_pad: Pt::ZERO,
        bottom_pad: Pt::ZERO,
        right_pad: Pt::ZERO,
        left_pad: Pt::ZERO,
    };

    let (premeasured_labels, premeasured_missing_glyphs) = match spec.value_label_mode {
        ValueLabelMode::None => {
            let mut label_pads = VerticalLabelPads::default();
            apply_vertical_bar_frame_pads(
                &mut frame_spec,
                &mut label_pads,
                &spec.marks,
                None,
                resolved_vp,
                theme,
                fonts,
            )?;
            (label_pads.labels, label_pads.missing_glyphs)
        }
        ValueLabelMode::Outside => {
            let has_multiline_overrides = spec
                .steps
                .iter()
                .any(|s| s.value_label.as_deref().is_some_and(|v| v.contains('\n')));
            let mut label_pads = premeasure_vertical_bar_labels(
                &VerticalPremeasureArgs {
                    y_lim: spec.y_lim,
                    auto_domain_values: &frame_spec.domain_values,
                    mark_domain_values: &mark_domain_values,
                    bottom_tick_mark_len,
                    anchor_pad_pt: 0.0,
                    has_multiline_overrides,
                    capacity: accumulated.steps.len(),
                    resolved_vp,
                    theme,
                    fonts,
                },
                |baseline_val| {
                    let value_fmt = spec.value_fmt.as_ref();
                    let input_steps = spec.steps.as_slice();
                    accumulated
                        .steps
                        .iter()
                        .enumerate()
                        .map(move |(idx, step)| {
                            let (anchor_val, placement) =
                                step_label_anchor_and_placement(step, baseline_val);
                            let override_lbl =
                                input_steps.get(idx).and_then(|s| s.value_label.as_deref());
                            Ok(PremeasureLabelEntry {
                                label: resolve_step_label_text(
                                    override_lbl,
                                    step.kind,
                                    step.value,
                                    value_fmt,
                                )?,
                                anchor_val,
                                placement,
                                weight: step_label_weight(step.kind),
                            })
                        })
                },
            )?;
            frame_spec.top_pad = label_pads.top_pad;
            frame_spec.bottom_pad = label_pads.bottom_pad;
            apply_vertical_bar_frame_pads(
                &mut frame_spec,
                &mut label_pads,
                &spec.marks,
                None,
                resolved_vp,
                theme,
                fonts,
            )?;
            (label_pads.labels, label_pads.missing_glyphs)
        }
        ValueLabelMode::InsideCenter | ValueLabelMode::InsideEnd => {
            let mut inside_pre = premeasure_inside_bar_labels(
                spec.y_lim,
                accumulated.steps.len(),
                resolved_vp,
                theme,
                fonts,
                |baseline_val| {
                    let value_fmt = spec.value_fmt.as_ref();
                    let input_steps = spec.steps.as_slice();
                    accumulated
                        .steps
                        .iter()
                        .enumerate()
                        .map(move |(idx, step)| {
                            let (anchor_val, placement) =
                                step_label_anchor_and_placement(step, baseline_val);
                            let override_lbl =
                                input_steps.get(idx).and_then(|s| s.value_label.as_deref());
                            Ok(PremeasureInsideEntry {
                                category_index: idx,
                                series_index: None,
                                span: (step.value != 0.0).then_some((step.lo, step.hi)),
                                label: resolve_step_label_text(
                                    override_lbl,
                                    step.kind,
                                    step.value,
                                    value_fmt,
                                )?,
                                anchor_val,
                                side: InsideBarProbeSide::Vertical(placement),
                                weight: step_label_weight(step.kind),
                            })
                        })
                },
            )?;
            apply_growth_arrow_frame_pads(
                &mut frame_spec,
                &spec.marks,
                GrowthArrowPadOptions {
                    primary_labels: GrowthArrowPrimaryLabels::InsideBarFallback(
                        InsideBarFallbackProbe {
                            mode: spec.value_label_mode,
                            entries: &inside_pre.probe_entries,
                            clustered_inner_fill_ratio: None,
                            bottom_tick_mark_len,
                        },
                    ),
                    clustered_series_count: None,
                },
                resolved_vp,
                theme,
                fonts,
                &mut inside_pre.missing_glyphs,
            )?;
            (inside_pre.labels, inside_pre.missing_glyphs)
        }
    };

    let mut value_label_stats: Option<ChartValueLabelStats> = None;
    let mut output = render_cartesian_frame_with_premeasured(
        &frame_spec,
        viewport,
        theme,
        fonts,
        &premeasured_missing_glyphs,
        ZeroBaselinePolicy::ClampedToDomain,
        |ctx| {
            let bounds = VerticalPlotBounds::from_context(ctx);
            let has_explicit_ylim = spec.y_lim.is_some();
            if has_explicit_ylim && (0.0 < bounds.d_min || 0.0 > bounds.d_max) {
                ctx.clip_state = ChartClipState::Clipped;
            }
            let baseline_val = 0.0_f64.clamp(bounds.d_min, bounds.d_max);
            let bar_w = ctx.category_scale.band_width();
            let bar_w_f64 = f64::from(bar_w.get());

            let mut label_boxes = Vec::new();
            let mut label_hosts: Vec<PrimaryBarLabelHost> = Vec::new();
            let mut series_obstacles = SeriesObstacles::default();
            let mut bar_lefts: Vec<Pt> = Vec::with_capacity(accumulated.steps.len());
            let mut drawn_bars: Vec<(Option<(Aabb, Rgba)>, BarObstacleSpan)> =
                Vec::with_capacity(accumulated.steps.len());

            // 1. Emit bar rects inside `ctx.clipped_primitives` and track clip state.
            for (idx, step) in accumulated.steps.iter().enumerate() {
                let bar_x =
                    ctx.category_scale
                        .start(idx)
                        .ok_or_else(|| ChartError::InvalidInput {
                            field: "steps",
                            message: format!("step index {idx} out of band scale bounds"),
                        })?;
                bar_lefts.push(bar_x);

                if has_explicit_ylim && (step.lo < bounds.d_min || step.hi > bounds.d_max) {
                    ctx.clip_state = ChartClipState::Clipped;
                }

                let obs_start = series_obstacles.rects.len();
                let step_override_color = spec.steps.get(idx).and_then(|s| s.color);
                let drawn = if step.value != 0.0 {
                    let color = step_override_color.unwrap_or(match step.kind {
                        BridgeStepKind::Total => total_color,
                        BridgeStepKind::Delta if step.value > 0.0 => positive_color,
                        BridgeStepKind::Delta => negative_color,
                    });
                    let y_step_start = ctx
                        .value_scale
                        .map(step.start.clamp(bounds.d_min, bounds.d_max))?;
                    bounds
                        .emit_bar_rect(
                            ctx,
                            VerticalBarRect {
                                x: bar_x,
                                width: bar_w,
                                lo: step.lo,
                                hi: step.hi,
                                color,
                                target: ChartTarget::BridgeStep { step_index: idx },
                                anchor: ChartGeometryAnchor::BaselineY(y_step_start),
                            },
                            &mut series_obstacles,
                        )?
                        .map(|rect| (rect, color))
                } else {
                    None
                };
                let own_rects = BarObstacleSpan::new(obs_start, series_obstacles.rects.len());
                drawn_bars.push((drawn, own_rects));
            }

            // 2. Emit dotted horizontal step connectors after bar rects inside `ctx.clipped_primitives`.
            let connector_stroke = ChartStroke {
                color: ctx.theme.muted_label_color,
                width: pt_non_neg_from_f64("connector.width", CONNECTOR_WIDTH_PT)?,
                style: StrokeStyle::Dotted,
            };
            for idx in 0..accumulated.steps.len().saturating_sub(1) {
                let (Some(step), Some(next_step), Some(&bar_x), Some(&next_bar_x)) = (
                    accumulated.steps.get(idx),
                    accumulated.steps.get(idx + 1),
                    bar_lefts.get(idx),
                    bar_lefts.get(idx + 1),
                ) else {
                    continue;
                };
                let connects = match next_step.kind {
                    BridgeStepKind::Delta => true,
                    BridgeStepKind::Total => bridge_total_matches_cursor(
                        step.end,
                        next_step.value,
                        bounds.d_max - bounds.d_min,
                    ),
                };
                if !connects {
                    continue;
                }
                if step.end < bounds.d_min || step.end > bounds.d_max {
                    continue;
                }
                let start_x = pt_from_f64("connector.x0", f64::from(bar_x.get()) + bar_w_f64)?;
                let end_x = next_bar_x;
                if start_x >= end_x {
                    continue;
                }
                let conn_y = ctx.value_scale.map(step.end)?;
                ctx.clipped_primitives.push(ChartPrimitive::tagged_one(
                    ChartTag::target(
                        ChartTarget::BridgeStep {
                            step_index: idx + 1,
                        },
                        ChartPart::Connector,
                        None,
                    ),
                    ChartPrimitive::Line {
                        start: Point {
                            x: start_x,
                            y: conn_y,
                        },
                        end: Point {
                            x: end_x,
                            y: conn_y,
                        },
                        stroke: connector_stroke,
                    },
                ));
                let y_f64 = f64::from(conn_y.get());
                series_obstacles.segments.push(Segment2D {
                    x1: f64::from(start_x.get()),
                    y1: y_f64,
                    x2: f64::from(end_x.get()),
                    y2: y_f64,
                });
            }

            // 3. Emit direct unclipped step labels in exact step order `0..n`.
            let mut inside_count = 0_usize;
            let mut outside_count = 0_usize;
            if spec.value_label_mode.is_enabled() {
                let family_refs: Vec<&str> =
                    ctx.theme.font_families.iter().map(String::as_str).collect();
                let total_label_style = TextMeasureStyle {
                    families: &family_refs,
                    size: ctx.resolved_viewport.typography.value_size,
                    weight: TOTAL_LABEL_WEIGHT,
                    italic: false,
                    letter_spacing: Pt::ZERO,
                    tnum: true,
                };
                let delta_label_style = TextMeasureStyle {
                    families: &family_refs,
                    size: ctx.resolved_viewport.typography.value_size,
                    weight: VALUE_LABEL_WEIGHT,
                    italic: false,
                    letter_spacing: Pt::ZERO,
                    tnum: true,
                };

                let positive_label_color = resolve_legible_label_color(
                    positive_color,
                    ctx.theme.marker_halo_color,
                    ctx.theme.label_color,
                );
                let negative_label_color = resolve_legible_label_color(
                    negative_color,
                    ctx.theme.marker_halo_color,
                    ctx.theme.label_color,
                );

                let mut inside_occluders = if spec.value_label_mode.is_inside() {
                    collect_fixed_mark_marker_obstacles(ctx, &spec.marks)?
                } else {
                    Vec::new()
                };
                if spec.value_label_mode.is_inside()
                    && let Some(legend_card) = ctx.legend_card_box
                {
                    inside_occluders.push(Aabb::from_rect(legend_card));
                }

                enum StepLabelMode {
                    Inside {
                        position: Point,
                        anchor: ChartTextAnchor,
                        baseline: ChartTextBaseline,
                        color: Rgba,
                    },
                    Outside {
                        anchor_val: f64,
                        placement: VerticalLabelPlacement,
                        color: Rgba,
                    },
                }

                struct PreparedStepLabel {
                    x: Pt,
                    mode: StepLabelMode,
                    weight: u16,
                    measured: MeasuredMultilineText,
                    aabb: Aabb,
                    bar_rect: Option<Aabb>,
                    own_rects: BarObstacleSpan,
                    bar_color: Rgba,
                }

                let mut prepared_labels = Vec::with_capacity(accumulated.steps.len());
                for (idx, step) in accumulated.steps.iter().enumerate() {
                    let bar_cx =
                        ctx.category_scale
                            .center(idx)
                            .ok_or_else(|| ChartError::InvalidInput {
                                field: "steps",
                                message: format!("step index {idx} out of band scale bounds"),
                            })?;
                    let style = match step.kind {
                        BridgeStepKind::Total => &total_label_style,
                        BridgeStepKind::Delta => &delta_label_style,
                    };
                    let override_lbl = spec.steps.get(idx).and_then(|s| s.value_label.as_deref());
                    let measured = resolve_bar_label(
                        premeasured_labels.get(idx),
                        || {
                            resolve_step_label_text(
                                override_lbl,
                                step.kind,
                                step.value,
                                spec.value_fmt.as_ref(),
                            )
                        },
                        ctx,
                        style,
                    )?;
                    let (anchor_val, placement) =
                        step_label_anchor_and_placement(step, baseline_val);
                    let step_override_color = spec.steps.get(idx).and_then(|s| s.color);
                    let (bar_rect, bar_color, own_rects) = match drawn_bars.get(idx).copied() {
                        Some((Some((rect, color)), span)) => (Some(rect), color, span),
                        Some((None, span)) => {
                            (None, step_override_color.unwrap_or(total_color), span)
                        }
                        None => (
                            None,
                            step_override_color.unwrap_or(total_color),
                            BarObstacleSpan::default(),
                        ),
                    };

                    // Evaluate inside-fit before the zero-spine flip pass so inside-placed steps
                    // skip flipping while keeping their AABBs in `prepared_labels` for sibling checks.
                    let inside_fit = match (spec.value_label_mode, bar_rect) {
                        (ValueLabelMode::InsideCenter, Some(bar_aabb)) => compute_inside_bar_label(
                            bar_aabb,
                            measured.block,
                            InsideBarLabelPlacement::Center,
                            ChartOrientation::Vertical,
                            ctx.resolved_viewport,
                            None,
                        )?,
                        (ValueLabelMode::InsideEnd, Some(bar_aabb)) => compute_inside_bar_label(
                            bar_aabb,
                            measured.block,
                            InsideBarLabelPlacement::VerticalEnd(placement),
                            ChartOrientation::Vertical,
                            ctx.resolved_viewport,
                            None,
                        )?,
                        (
                            ValueLabelMode::None
                            | ValueLabelMode::Outside
                            | ValueLabelMode::InsideCenter
                            | ValueLabelMode::InsideEnd,
                            _,
                        ) => None,
                    }
                    .filter(|(_, _, _, rect)| {
                        let cand = Aabb::from_rect(*rect);
                        !inside_occluders.iter().any(|&occ| cand.overlaps(occ))
                    });

                    let (mode, aabb) = if let Some((position, anchor, baseline, rect)) = inside_fit
                    {
                        let inside_color = choose_contrasting_color(
                            bar_color,
                            ctx.theme.marker_halo_color,
                            ctx.theme.label_color,
                            ctx.theme.marker_halo_color,
                        );
                        (
                            StepLabelMode::Inside {
                                position,
                                anchor,
                                baseline,
                                color: inside_color,
                            },
                            Aabb::from_rect(rect),
                        )
                    } else {
                        let (_, _, default_rect) = compute_vertical_bar_label_geometry(
                            ctx,
                            bar_cx,
                            anchor_val,
                            placement,
                            measured.block,
                            0.0,
                            "value_label.y",
                        )?;
                        let label_color = match step.kind {
                            BridgeStepKind::Total => ctx.theme.label_color,
                            BridgeStepKind::Delta => {
                                if let Some(custom_color) = step_override_color {
                                    resolve_legible_label_color(
                                        custom_color,
                                        ctx.theme.marker_halo_color,
                                        ctx.theme.label_color,
                                    )
                                } else if step.value > 0.0 {
                                    positive_label_color
                                } else if step.value < 0.0 {
                                    negative_label_color
                                } else {
                                    ctx.theme.label_color
                                }
                            }
                        };
                        (
                            StepLabelMode::Outside {
                                anchor_val,
                                placement,
                                color: label_color,
                            },
                            Aabb::from_rect(default_rect),
                        )
                    };

                    prepared_labels.push(PreparedStepLabel {
                        x: bar_cx,
                        mode,
                        weight: step_label_weight(step.kind),
                        measured,
                        aabb,
                        bar_rect,
                        own_rects,
                        bar_color,
                    });
                }

                let has_visible_zero_line = 0.0 >= bounds.d_min
                    && 0.0 <= bounds.d_max
                    && (spec.chrome.zero_baseline == ChartVisibility::Visible
                        || (spec.chrome.axis_spine == ChartVisibility::Visible
                            && bounds.d_min == 0.0));
                if has_visible_zero_line {
                    let y_zero = f64::from(ctx.value_scale.map(0.0)?.get());
                    let spine_half = 0.5 * AXIS_LINE_WIDTH_PT + ZERO_SPINE_CLEARANCE_PT;
                    let plot_aabb = Aabb::from_rect(ctx.plot_box);
                    let viewport_aabb = Aabb::from_viewport(ctx.resolved_viewport.viewport);
                    let legend_card_aabb = ctx.legend_card_box.map(Aabb::from_rect);

                    for (idx, step) in accumulated.steps.iter().enumerate() {
                        match step.kind {
                            BridgeStepKind::Total => continue,
                            BridgeStepKind::Delta => {}
                        }
                        let Some(entry) = prepared_labels.get(idx) else {
                            continue;
                        };
                        match entry.mode {
                            StepLabelMode::Inside { .. } => continue,
                            StepLabelMode::Outside { .. } => {}
                        }
                        let flipped_placement = if step.value < 0.0
                            && step.end >= 0.0
                            && entry.aabb.bottom >= y_zero - spine_half
                        {
                            Some(VerticalLabelPlacement::Above)
                        } else if step.value > 0.0
                            && step.end <= 0.0
                            && entry.aabb.top <= y_zero + spine_half
                        {
                            Some(VerticalLabelPlacement::Below)
                        } else {
                            None
                        };
                        let Some(flipped) = flipped_placement else {
                            continue;
                        };
                        let (_, _, cand_rect) = compute_vertical_bar_label_geometry(
                            ctx,
                            entry.x,
                            step.start,
                            flipped,
                            entry.measured.block,
                            0.0,
                            "value_label.y",
                        )?;
                        let cand = Aabb::from_rect(cand_rect);
                        let clear_of_frame = !cand.exceeds(plot_aabb)
                            && !cand.exceeds(viewport_aabb)
                            && legend_card_aabb.is_none_or(|b| !cand.overlaps(b))
                            && !ctx
                                .external_legend_boxes
                                .iter()
                                .any(|entry| cand.overlaps(Aabb::from_rect(entry.rect)))
                            && !ctx
                                .frame_label_boxes
                                .iter()
                                .any(|&r| cand.overlaps(Aabb::from_rect(r)));
                        let clear_of_siblings = !prepared_labels
                            .iter()
                            .enumerate()
                            .any(|(j, other)| j != idx && cand.overlaps(other.aabb));
                        let clear_of_other_bars = !entry
                            .own_rects
                            .overlaps_non_host_bar(cand, &series_obstacles.rects);
                        if clear_of_frame
                            && clear_of_siblings
                            && clear_of_other_bars
                            && let Some(slot) = prepared_labels.get_mut(idx)
                        {
                            if let StepLabelMode::Outside {
                                anchor_val,
                                placement,
                                ..
                            } = &mut slot.mode
                            {
                                *anchor_val = step.start;
                                *placement = flipped;
                            }
                            slot.aabb = cand;
                        }
                    }
                }

                for (idx, entry) in prepared_labels.into_iter().enumerate() {
                    let target = ChartTarget::BridgeStep { step_index: idx };
                    match entry.mode {
                        StepLabelMode::Inside {
                            position,
                            anchor,
                            baseline,
                            color,
                        } => {
                            inside_count += 1;
                            let (leaves, rect) = layout_multiline_text(
                                &entry.measured,
                                position,
                                anchor,
                                baseline,
                                ChartTextRenderStyle {
                                    size: ctx.resolved_viewport.typography.value_size,
                                    weight: entry.weight,
                                    italic: false,
                                    tnum: true,
                                    color,
                                },
                            )?;
                            label_hosts.push(PrimaryBarLabelHost::FixedInside {
                                own_rects: entry.own_rects,
                            });
                            let text_prim_idx = ctx.unclipped_primitives.len();
                            label_boxes.push(PrimaryLabelEntry::new(
                                rect,
                                text_prim_idx,
                                entry.measured.text,
                                target.clone(),
                            ));
                            ChartPrimitive::push_tagged(
                                &mut ctx.unclipped_primitives,
                                ChartTag::target(target, ChartPart::Label, None),
                                leaves,
                            );
                        }
                        StepLabelMode::Outside {
                            anchor_val,
                            placement,
                            color,
                        } => {
                            outside_count += 1;
                            label_hosts.push(PrimaryBarLabelHost::Relocatable(BarLabelHost {
                                bar_rect: BarHostRect::from_option(entry.bar_rect),
                                own_rects: entry.own_rects,
                                bar_color: entry.bar_color,
                                placement: BarLabelPlacement::Vertical {
                                    placement,
                                    x: entry.x,
                                },
                                metrics: entry.measured.block,
                                color,
                            }));
                            emit_vertical_bar_label(
                                ctx,
                                VerticalBarLabel {
                                    x: entry.x,
                                    anchor_val,
                                    placement,
                                    weight: entry.weight,
                                    color,
                                    extra_offset_pt: 0.0,
                                    y_field: "value_label.y",
                                    measured: entry.measured,
                                    target,
                                },
                                &mut label_boxes,
                            )?;
                        }
                    }
                }
            }

            if spec.value_label_mode.is_inside() && inside_count + outside_count > 0 {
                value_label_stats = Some(ChartValueLabelStats::new(inside_count, outside_count)?);
            }

            let collision_prefix = if spec.value_label_mode.is_enabled() {
                "chart value labels overlap"
            } else {
                "chart labels overlap"
            };
            finalize_overlay_marks_and_collisions(
                ctx,
                &spec.marks,
                AxisLimitKind::from_explicit(spec.y_lim),
                collision_prefix,
                &mut label_boxes,
                &series_obstacles,
                PrimaryOverlayContext {
                    bar_label_hosts: spec
                        .value_label_mode
                        .is_enabled()
                        .then_some(label_hosts.as_slice()),
                    ..PrimaryOverlayContext::default()
                },
            )
        },
    )?;
    output.scene.value_labels = value_label_stats;
    Ok(output)
}
