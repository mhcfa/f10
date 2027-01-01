//! Pure-Rust polar (`pie` and `donut`) chart renderer.

mod geometry;
mod labels;

use std::f64::consts::{FRAC_PI_2, TAU};
use std::num::NonZeroUsize;

use crate::charts::legend::{
    ExternalEdgeLegend, ExternalEdgeLegendSpec, FrameSpacing, LEGEND_WEIGHT, LegendEntry,
    LegendSwatch, ViewportDensity, clamp_plot_box, format_chart_too_small_message,
    format_too_small_axis,
};
use crate::charts::scales::{
    CompensatedSum, flatten_multiline_for_legend, validate_multiline_chart_text,
    validate_optional_chart_text, validate_optional_multiline_chart_text,
};
use crate::charts::scene::{
    ChartClipState, ChartDiagnostic, ChartError, ChartExternalLegendLoc, ChartOutput,
    ChartPolarStats, ChartPrimitive, ChartScene, ChartSliceLabelStats, ChartStroke,
    ChartTooSmallInput, ChartViewport, point_from_f64, pt_non_neg_from_f64,
};
use crate::charts::tag::{ChartChromeKind, ChartGeometryAnchor, ChartPart, ChartTag, ChartTarget};
use crate::charts::theme::ChartTheme;
use crate::diagnostic::{DiagnosticCode, Severity};
use crate::format::ValueFormatSpec;
use crate::geometry::{Pt, format_pt_f64};
use crate::spec::{PieLegendLoc, Rgba, SliceLabelMode, SliceLabelPlacement, StrokeStyle};
use crate::text::{FontMeasurer, TextMeasureStyle, format_missing_glyphs_message};

use self::geometry::{
    ARC_ANGLE_EPS, SliceCardinality, WedgeSpec, build_donut_wedge_primitive,
    build_pie_wedge_primitive,
};
#[cfg(feature = "raster")]
pub(crate) use self::geometry::{
    circle_point, cw_angle_from_vec, for_each_quadrant_split_arc_cubic,
};
use self::labels::{
    PolarDensity, PolarLabelEmitEnv, PreparedCenterText, PreparedSlice, SLICE_LABEL_WEIGHT,
    detect_polar_label_collisions, emit_polar_labels, format_and_measure_slice_labels,
    measure_donut_center_text, solve_circle_and_placement,
};

/// Default donut inner hole radius ratio relative to outer radius.
pub const DEFAULT_DONUT_INNER_RADIUS_RATIO: f32 = 0.58;
/// Minimum permitted donut inner hole radius ratio.
pub const MIN_DONUT_INNER_RADIUS_RATIO: f32 = 0.25;
/// Maximum permitted donut inner hole radius ratio.
pub const MAX_DONUT_INNER_RADIUS_RATIO: f32 = 0.85;

/// Bound positive slice input for `PieInput` and `DonutInput`.
#[derive(Debug, Clone, PartialEq)]
pub struct PieSliceInput {
    pub label: String,
    pub value: f64,
    pub color: Option<Rgba>,
}

/// Bound input specification for `render_pie`.
#[derive(Debug, Clone, PartialEq)]
pub struct PieInput {
    pub slices: Vec<PieSliceInput>,
    pub value_fmt: Option<ValueFormatSpec>,
    pub percent_fmt: Option<ValueFormatSpec>,
    pub slice_labels: SliceLabelMode,
    pub label_placement: SliceLabelPlacement,
    pub legend_loc: Option<PieLegendLoc>,
    pub legend_ncol: Option<NonZeroUsize>,
}

/// Bound input specification for `render_donut`.
#[derive(Debug, Clone, PartialEq)]
pub struct DonutInput {
    pub slices: Vec<PieSliceInput>,
    pub inner_radius_ratio: Option<f32>,
    pub center_value: Option<String>,
    pub center_label: Option<String>,
    pub value_fmt: Option<ValueFormatSpec>,
    pub percent_fmt: Option<ValueFormatSpec>,
    pub slice_labels: SliceLabelMode,
    pub label_placement: SliceLabelPlacement,
    pub legend_loc: Option<PieLegendLoc>,
    pub legend_ncol: Option<NonZeroUsize>,
}

/// Failure category returned by `accumulate_polar_slices`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PolarSliceAccumErrorKind {
    SumOverflow,
    ShareUnderflow,
    SweepUnderflow,
}

/// Structured accumulation error with exact offending slice index shared by Pass 1 and polar rendering.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct PolarSliceAccumError {
    pub(crate) slice_idx: usize,
    pub(crate) kind: PolarSliceAccumErrorKind,
}

/// Canonical validated slice shares and clockwise angular spans shared by Pass 1 and polar rendering.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct PolarSliceAccum {
    pub(crate) shares: Vec<f64>,
    pub(crate) angles_cw: Vec<(f64, f64)>,
}

/// Sums strictly positive finite slice values with Neumaier compensation, validates every
/// normalized share `value / total > 0`, and computes canonical clockwise angular spans
/// `(start_cw, end_cw)` ensuring every slice's unshifted and `FRAC_PI_2`-shifted angular sweep
/// strictly exceeds `ARC_ANGLE_EPS`.
pub(crate) fn accumulate_polar_slices(
    values: &[f64],
) -> Result<PolarSliceAccum, PolarSliceAccumError> {
    if values.is_empty() {
        return Ok(PolarSliceAccum {
            shares: Vec::new(),
            angles_cw: Vec::new(),
        });
    }

    let mut total_acc = CompensatedSum::default();
    for (idx, &val) in values.iter().enumerate() {
        if total_acc.add(val).is_none() {
            return Err(PolarSliceAccumError {
                slice_idx: idx,
                kind: PolarSliceAccumErrorKind::SumOverflow,
            });
        }
    }
    let total = total_acc.total();

    let mut shares = Vec::with_capacity(values.len());
    for (idx, &val) in values.iter().enumerate() {
        let share = val / total;
        if !share.is_finite() || share <= 0.0 {
            return Err(PolarSliceAccumError {
                slice_idx: idx,
                kind: PolarSliceAccumErrorKind::ShareUnderflow,
            });
        }
        shares.push(share);
    }

    let slice_count = values.len();
    let mut angles_cw = Vec::with_capacity(slice_count);
    let mut prefix_acc = CompensatedSum::default();
    let mut prev_end = 0.0_f64;
    for (idx, &val) in values.iter().enumerate() {
        let Some(cum_val) = prefix_acc.add(val) else {
            return Err(PolarSliceAccumError {
                slice_idx: idx,
                kind: PolarSliceAccumErrorKind::SumOverflow,
            });
        };
        let start_cw = prev_end;
        let end_cw = if idx + 1 == slice_count {
            TAU
        } else {
            (TAU * (cum_val / total)).clamp(start_cw, TAU)
        };
        let start_theta = start_cw - FRAC_PI_2;
        let end_theta = end_cw - FRAC_PI_2;
        if end_cw - start_cw <= ARC_ANGLE_EPS || end_theta - start_theta <= ARC_ANGLE_EPS {
            return Err(PolarSliceAccumError {
                slice_idx: idx,
                kind: PolarSliceAccumErrorKind::SweepUnderflow,
            });
        }
        angles_cw.push((start_cw, end_cw));
        prev_end = end_cw;
    }

    Ok(PolarSliceAccum { shares, angles_cw })
}

/// Renders a solid `pie` polar chart into a backend-neutral `ChartOutput`.
pub fn render_pie(
    spec: &PieInput,
    viewport: ChartViewport,
    theme: &ChartTheme,
    fonts: &dyn FontMeasurer,
) -> Result<ChartOutput, ChartError> {
    render_polar(
        PolarKind::Pie,
        PolarCommonInput {
            slices: &spec.slices,
            value_fmt: spec.value_fmt.as_ref(),
            percent_fmt: spec.percent_fmt.as_ref(),
            slice_labels: spec.slice_labels,
            label_placement: spec.label_placement,
            legend_loc: spec.legend_loc,
            legend_ncol: spec.legend_ncol,
        },
        viewport,
        theme,
        fonts,
    )
}

/// Renders a hollow `donut` polar chart with optional center readout into a backend-neutral `ChartOutput`.
pub fn render_donut(
    spec: &DonutInput,
    viewport: ChartViewport,
    theme: &ChartTheme,
    fonts: &dyn FontMeasurer,
) -> Result<ChartOutput, ChartError> {
    let ratio = match spec.inner_radius_ratio {
        Some(r) => {
            if !r.is_finite()
                || !(MIN_DONUT_INNER_RADIUS_RATIO..=MAX_DONUT_INNER_RADIUS_RATIO).contains(&r)
            {
                return Err(ChartError::InvalidInput {
                    field: "inner_radius_ratio",
                    message: format!(
                        "must be finite and within {MIN_DONUT_INNER_RADIUS_RATIO}..={MAX_DONUT_INNER_RADIUS_RATIO} (got {r})"
                    ),
                });
            }
            f64::from(r)
        }
        None => f64::from(DEFAULT_DONUT_INNER_RADIUS_RATIO),
    };
    validate_optional_chart_text("center_value", spec.center_value.as_deref())?;
    validate_optional_multiline_chart_text("center_label", spec.center_label.as_deref())?;

    render_polar(
        PolarKind::Donut {
            inner_radius_ratio: ratio,
            center_value: spec.center_value.as_deref(),
            center_label: spec.center_label.as_deref(),
        },
        PolarCommonInput {
            slices: &spec.slices,
            value_fmt: spec.value_fmt.as_ref(),
            percent_fmt: spec.percent_fmt.as_ref(),
            slice_labels: spec.slice_labels,
            label_placement: spec.label_placement,
            legend_loc: spec.legend_loc,
            legend_ncol: spec.legend_ncol,
        },
        viewport,
        theme,
        fonts,
    )
}

enum PolarKind<'a> {
    Pie,
    Donut {
        inner_radius_ratio: f64,
        center_value: Option<&'a str>,
        center_label: Option<&'a str>,
    },
}

pub(super) struct PolarCommonInput<'a> {
    pub(super) slices: &'a [PieSliceInput],
    pub(super) value_fmt: Option<&'a ValueFormatSpec>,
    pub(super) percent_fmt: Option<&'a ValueFormatSpec>,
    pub(super) slice_labels: SliceLabelMode,
    label_placement: SliceLabelPlacement,
    legend_loc: Option<PieLegendLoc>,
    legend_ncol: Option<NonZeroUsize>,
}

fn render_polar(
    kind: PolarKind<'_>,
    common: PolarCommonInput<'_>,
    viewport: ChartViewport,
    theme: &ChartTheme,
    fonts: &dyn FontMeasurer,
) -> Result<ChartOutput, ChartError> {
    let resolved_viewport = theme.resolve_viewport(viewport)?;

    if common.slices.is_empty() {
        return Err(ChartError::InvalidInput {
            field: "slices",
            message: "slices must not be empty".to_owned(),
        });
    }

    let mut raw_values = Vec::with_capacity(common.slices.len());
    for (idx, slice) in common.slices.iter().enumerate() {
        validate_multiline_chart_text("slices", &format!("slices[{idx}].label"), &slice.label)?;
        if !slice.value.is_finite() || slice.value <= 0.0 {
            return Err(ChartError::InvalidInput {
                field: "slices",
                message: format!(
                    "slices[{idx}].value must be finite and strictly positive (got {})",
                    slice.value
                ),
            });
        }
        raw_values.push(slice.value);
    }

    let accum = accumulate_polar_slices(&raw_values).map_err(|err| match err.kind {
        PolarSliceAccumErrorKind::SumOverflow => ChartError::InvalidInput {
            field: "slices",
            message: format!(
                "cumulative slice sum at slices[{}] overflows finite f64 range",
                err.slice_idx
            ),
        },
        PolarSliceAccumErrorKind::ShareUnderflow => ChartError::InvalidInput {
            field: "slices",
            message: format!("slices[{}] share underflows to 0", err.slice_idx),
        },
        PolarSliceAccumErrorKind::SweepUnderflow => ChartError::InvalidInput {
            field: "slices",
            message: format!(
                "slices[{}] angular sweep underflows minimum representable arc",
                err.slice_idx
            ),
        },
    })?;

    let effective_legend_loc = common.legend_loc.unwrap_or(match common.slice_labels {
        SliceLabelMode::NameAndPercent | SliceLabelMode::NameAndValue => PieLegendLoc::None,
        SliceLabelMode::Percent | SliceLabelMode::Value | SliceLabelMode::None => {
            PieLegendLoc::Right
        }
    });

    let family_refs: Vec<&str> = theme.font_families.iter().map(String::as_str).collect();
    let typo = resolved_viewport.typography;
    let density_kind = ViewportDensity::from_resolved(resolved_viewport);
    let spacing = FrameSpacing::for_density(density_kind);
    let polar_density = PolarDensity::for_density(density_kind);

    let legend_style = TextMeasureStyle {
        families: &family_refs,
        size: typo.legend_size,
        weight: LEGEND_WEIGHT,
        italic: false,
        letter_spacing: Pt::ZERO,
        tnum: false,
    };
    let slice_label_style = TextMeasureStyle {
        families: &family_refs,
        size: typo.value_size,
        weight: SLICE_LABEL_WEIGHT,
        italic: false,
        letter_spacing: Pt::ZERO,
        tnum: true,
    };

    let vw = f64::from(viewport.width().get());
    let vh = f64::from(viewport.height().get());

    let slice_colors: Vec<Rgba> = common
        .slices
        .iter()
        .enumerate()
        .map(|(idx, s)| {
            s.color.unwrap_or_else(|| {
                theme
                    .series
                    .get(idx % theme.series.len())
                    .copied()
                    .unwrap_or(theme.label_color)
            })
        })
        .collect();

    // Pre-measure legend, slice labels, and donut center text before any `CHART_TOO_SMALL`
    // return so `MISSING_GLYPH` parity holds across readable and too-small viewports.
    let mut missing_glyphs = Vec::new();
    let visible_legend_loc = match effective_legend_loc {
        PieLegendLoc::None => None,
        PieLegendLoc::Top => Some(ChartExternalLegendLoc::Top),
        PieLegendLoc::Bottom => Some(ChartExternalLegendLoc::Bottom),
        PieLegendLoc::Right => Some(ChartExternalLegendLoc::Right),
    };
    let measured_legend = visible_legend_loc.map(|loc| {
        let entries: Vec<LegendEntry> = common
            .slices
            .iter()
            .zip(&slice_colors)
            .map(|(s, &color)| LegendEntry {
                label: flatten_multiline_for_legend(&s.label),
                color,
                swatch: LegendSwatch::Box,
            })
            .collect();
        ExternalEdgeLegend::measure(
            ExternalEdgeLegendSpec {
                loc,
                entries,
                explicit_ncol: common.legend_ncol,
            },
            viewport,
            spacing,
            &legend_style,
            fonts,
            &mut missing_glyphs,
        )
    });

    let measured_slice_labels = format_and_measure_slice_labels(
        &common,
        &accum.shares,
        &slice_label_style,
        fonts,
        &mut missing_glyphs,
    )?;

    let center_text = match kind {
        PolarKind::Pie => PreparedCenterText::default(),
        PolarKind::Donut {
            center_value,
            center_label,
            ..
        } => measure_donut_center_text(
            center_value,
            center_label,
            &family_refs,
            resolved_viewport,
            fonts,
            &mut missing_glyphs,
        )?,
    };

    let margins = ExternalEdgeLegend::frame_margins(measured_legend.as_ref(), spacing);

    let (plot_box, raw_plot_width, raw_plot_height, plot_too_small) =
        clamp_plot_box(vw, vh, margins, theme)?;

    let right_legend_too_tall_msg = measured_legend
        .as_ref()
        .and_then(|legend| legend.right_too_tall_message(viewport, spacing));

    if plot_too_small || right_legend_too_tall_msg.is_some() {
        let message = if plot_too_small {
            format_chart_too_small_message(plot_box, raw_plot_width, raw_plot_height, theme)
        } else {
            right_legend_too_tall_msg.unwrap_or_default()
        };
        return Ok(ChartOutput::too_small(ChartTooSmallInput {
            viewport,
            plot_box,
            compact_mode: resolved_viewport.compact_mode(),
            font_families: &theme.font_families,
            domains: None,
            message,
            missing_glyphs: &missing_glyphs,
        }));
    }

    // Build clockwise slices starting from 12 o'clock (-PI / 2) in exact input order.
    let slice_count = common.slices.len();
    let mut prepared_slices = Vec::with_capacity(slice_count);
    for (idx, (((slice, &color), label), (start_cw, end_cw))) in common
        .slices
        .iter()
        .zip(&slice_colors)
        .zip(measured_slice_labels)
        .zip(accum.angles_cw)
        .enumerate()
    {
        let mid_cw = 0.5 * (start_cw + end_cw);
        prepared_slices.push(PreparedSlice {
            idx,
            value: slice.value,
            color,
            start_cw,
            end_cw,
            mid_cw,
            start_theta: start_cw - FRAC_PI_2,
            end_theta: end_cw - FRAC_PI_2,
            mid_theta: mid_cw - FRAC_PI_2,
            label,
        });
    }

    let inner_radius_ratio = match kind {
        PolarKind::Pie => None,
        PolarKind::Donut {
            inner_radius_ratio, ..
        } => Some(inner_radius_ratio),
    };
    let min_diameter_pt = theme.min_plot_size.width.min(theme.min_plot_size.height);
    let min_diameter = f64::from(min_diameter_pt.get());

    let solved_circle = solve_circle_and_placement(
        plot_box,
        &prepared_slices,
        inner_radius_ratio,
        common.slice_labels,
        common.label_placement,
        min_diameter,
        polar_density,
    )?;

    if solved_circle.diameter < min_diameter {
        let clamped_diam = pt_non_neg_from_f64("polar.diameter", solved_circle.diameter.max(0.0))?;
        let actual_str =
            format_too_small_axis(clamped_diam, solved_circle.diameter, min_diameter_pt);
        let message = format!(
            "polar chart diameter {actual_str}pt below minimum {}pt",
            format_pt_f64(min_diameter),
        );
        return Ok(ChartOutput::too_small(ChartTooSmallInput {
            viewport,
            plot_box,
            compact_mode: resolved_viewport.compact_mode(),
            font_families: &theme.font_families,
            domains: None,
            message,
            missing_glyphs: &missing_glyphs,
        }));
    }

    let cardinality = SliceCardinality::from_count(slice_count);
    let sep_stroke = ChartStroke {
        color: theme.marker_halo_color,
        width: pt_non_neg_from_f64("polar.separator_width", polar_density.sep_stroke_w)?,
        style: StrokeStyle::Solid,
    };

    let circle_center = point_from_f64(
        "polar.center",
        solved_circle.circle.cx,
        solved_circle.circle.cy,
    )?;
    let mut primitives = Vec::with_capacity(slice_count * 4);
    for slice in &prepared_slices {
        let wedge = WedgeSpec {
            cx: solved_circle.circle.cx,
            cy: solved_circle.circle.cy,
            r_outer: solved_circle.circle.r_outer,
            start_theta: slice.start_theta,
            end_theta: slice.end_theta,
            fill: slice.color,
            sep_stroke,
            cardinality,
        };
        let prim = match solved_circle.circle.r_inner {
            None => build_pie_wedge_primitive(wedge)?,
            Some(r_inner) => build_donut_wedge_primitive(wedge, r_inner)?,
        };
        primitives.push(ChartPrimitive::tagged_one(
            ChartTag::target(
                ChartTarget::Slice {
                    slice_index: slice.idx,
                },
                ChartPart::Shape,
                Some(ChartGeometryAnchor::Center(circle_center)),
            ),
            prim,
        ));
    }

    let emitted_labels = emit_polar_labels(&PolarLabelEmitEnv {
        plot_box,
        circle: solved_circle.circle,
        slices: &prepared_slices,
        outside_mask: &solved_circle.outside_mask,
        center_text: &center_text,
        placement: common.label_placement,
        resolved: resolved_viewport,
        density: polar_density,
        theme,
    })?;

    let mut diagnostics = Vec::new();
    let mut external_legend_boxes = Vec::new();
    let mut legend_primitives = Vec::new();
    if let Some(legend) = &measured_legend {
        legend.emit(
            &mut legend_primitives,
            Some(&mut external_legend_boxes),
            viewport,
            typo.legend_size,
            spacing,
            theme,
        )?;
    }

    if let Some(collision) =
        detect_polar_label_collisions(viewport, &emitted_labels, &external_legend_boxes)
    {
        diagnostics.push(collision);
    }
    if let Some(missing_msg) = format_missing_glyphs_message(&missing_glyphs) {
        diagnostics.push(ChartDiagnostic {
            code: DiagnosticCode::MissingGlyph,
            severity: Severity::Error,
            message: missing_msg,
        });
    }

    let slice_labels = match common.slice_labels {
        SliceLabelMode::None => None,
        SliceLabelMode::Percent
        | SliceLabelMode::Value
        | SliceLabelMode::NameAndPercent
        | SliceLabelMode::NameAndValue => {
            let outside = solved_circle.outside_mask.iter().filter(|&&b| b).count();
            let inside = solved_circle.outside_mask.len().saturating_sub(outside);
            Some(ChartSliceLabelStats::new(inside, outside)?)
        }
    };
    let polar = Some(ChartPolarStats::new(
        pt_non_neg_from_f64("polar.radius", solved_circle.circle.r_outer)?,
        slice_labels,
    )?);
    let legend_stats = measured_legend.as_ref().map(ExternalEdgeLegend::stats);

    primitives.extend(emitted_labels.leader_primitives);
    primitives.extend(emitted_labels.text_primitives);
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
            polar,
            sankey: None,
            treemap: None,
        },
        diagnostics,
    })
}
