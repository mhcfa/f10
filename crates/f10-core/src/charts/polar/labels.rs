//! Polar slice label formatting, exact inside-wedge containment, bounded circle sizing,
//! 1D PAV outside callouts with circle-avoiding elbows, donut center readout, and collision checks.

use std::f64::consts::PI;

use crate::charts::legend::{ExternalLegendBox, ViewportDensity};
use crate::charts::marks::{Aabb, Segment2D, segment_intersects_aabb};
use crate::charts::multi_scenario_lines::{PavLabelInput, cap_center_offsets, solve_pav_1d};
use crate::charts::scene::{
    ChartDiagnostic, ChartError, ChartNumericText, ChartPrimitive, ChartStroke, ChartText,
    ChartTextAnchor, ChartTextBaseline, ChartTextRenderStyle, ChartViewport, CollisionDetailList,
    MeasuredMultilineText, PathCommand, ResolvedChartLabelText, TextBlockMetrics, TextBoxMetrics,
    chart_text_aabb, chart_text_block_aabb, layout_multiline_text, measure_multiline_text,
    measure_resolved_label, point_from_f64, pt_from_f64, pt_non_neg_from_f64, quote_collision_text,
};
use crate::charts::tag::{ChartGeometryAnchor, ChartPart, ChartTag, ChartTarget};
use crate::charts::theme::{ChartTheme, ResolvedChartViewport, choose_contrasting_color};
use crate::diagnostic::{DiagnosticCode, Severity};
use crate::format::{NumericSignMode, ValueFormatSpec};
use crate::geometry::{Point, Pt, Rect};
use crate::spec::{Rgba, SliceLabelMode, SliceLabelPlacement, StrokeStyle};
use crate::text::{FontMeasurer, MissingGlyph, TextMeasureStyle};

use super::PolarCommonInput;
use super::geometry::{
    SliceCardinality, aabb_corners_within_circle, aabb_outside_circle, circle_point,
    cw_angle_from_vec, segment_clears_circle,
};

pub(super) const SLICE_LABEL_WEIGHT: u16 = 500;
pub(super) const CENTER_VALUE_WEIGHT: u16 = 600;
pub(super) const CENTER_LABEL_WEIGHT: u16 = 400;
const CENTER_VALUE_SIZE_SCALE: f64 = 1.35;
const LEADER_STROKE_WIDTH_PT: f64 = 0.6;
const PAV_QUANT_MARGIN_PT: f64 = 0.01;
const POINT_DEDUP_EPS_PT: f64 = 1e-4;
const ELBOW_ALIGN_EPS_PT: f64 = 1e-3;

const MULTI_PIE_INSIDE_RADIAL_FRACTIONS: [f64; 3] = [0.60, 0.68, 0.52];

/// Density-scaled spacing constants for polar wedges, inside containment, center text, and callouts.
#[derive(Debug, Clone, Copy)]
pub(super) struct PolarDensity {
    pub(super) sep_stroke_w: f64,
    pub(super) pad_inside: f64,
    pub(super) inside_expand_pad: f64,
    pub(super) center_pad: f64,
    pub(super) center_line_gap: f64,
    pub(super) leader_radial: f64,
    pub(super) leader_shelf: f64,
    pub(super) leader_text_gap: f64,
    pub(super) pav_min_gap: f64,
}

impl PolarDensity {
    pub(super) const fn for_density(density: ViewportDensity) -> Self {
        match density {
            ViewportDensity::Compact => Self {
                sep_stroke_w: 0.75,
                pad_inside: 2.0,
                inside_expand_pad: 1.0,
                center_pad: 3.0,
                center_line_gap: 1.5,
                leader_radial: 6.0,
                leader_shelf: 6.0,
                leader_text_gap: 2.5,
                pav_min_gap: 2.0,
            },
            ViewportDensity::Regular => Self {
                sep_stroke_w: 1.0,
                pad_inside: 2.5,
                inside_expand_pad: 1.5,
                center_pad: 4.0,
                center_line_gap: 2.0,
                leader_radial: 8.0,
                leader_shelf: 8.0,
                leader_text_gap: 3.5,
                pav_min_gap: 3.0,
            },
        }
    }

    pub(super) const fn side_arm_pt(self) -> f64 {
        self.leader_radial + self.leader_shelf + self.leader_text_gap
    }
}

/// Polar hemisphere partitioning clockwise angles from 12 o'clock: right `[0, PI)`, left `[PI, 2*PI)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Hemisphere {
    Right,
    Left,
}

/// Resolved slice angles, exact positive input value, color, and optional pre-measured label text.
#[derive(Debug, Clone)]
pub(super) struct PreparedSlice {
    pub(super) idx: usize,
    pub(super) value: f64,
    pub(super) color: Rgba,
    pub(super) start_cw: f64,
    pub(super) end_cw: f64,
    pub(super) mid_cw: f64,
    pub(super) start_theta: f64,
    pub(super) end_theta: f64,
    pub(super) mid_theta: f64,
    pub(super) label: Option<PreparedSliceLabel>,
}

impl PreparedSlice {
    pub(super) fn hemisphere(&self) -> Hemisphere {
        if self.mid_cw < PI {
            Hemisphere::Right
        } else {
            Hemisphere::Left
        }
    }
}

/// Pre-measured single- or multi-line slice label text and exact `CapCenter` vertical extents.
#[derive(Debug, Clone)]
pub(super) struct PreparedSliceLabel {
    pub(super) measured: MeasuredMultilineText,
    pub(super) top_offset: f64,
    pub(super) bottom_offset: f64,
}

/// Pre-measured optional donut center value (single-line) and subtitle (single- or multi-line).
#[derive(Debug, Clone, Default)]
pub(super) struct PreparedCenterText {
    pub(super) value: Option<(String, Pt, TextBoxMetrics)>,
    pub(super) label: Option<(Pt, MeasuredMultilineText)>,
}

fn block_cap_center_offsets(block: TextBlockMetrics) -> (f64, f64) {
    if block.line_count >= 2 {
        let half = 0.5 * f64::from(block.height.get());
        (half, half)
    } else {
        cap_center_offsets(block.single_line_box())
    }
}

/// Solved polar circle center and outer/inner radii inside `plot_box`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct PolarCircle {
    pub(super) cx: f64,
    pub(super) cy: f64,
    pub(super) r_outer: f64,
    pub(super) r_inner: Option<f64>,
}

/// Formats and pre-measures slice labels before any `CHART_TOO_SMALL` early exit so `MISSING_GLYPH`
/// parity holds across readable and too-small viewports.
pub(super) fn format_and_measure_slice_labels(
    common: &PolarCommonInput<'_>,
    shares: &[f64],
    label_style: &TextMeasureStyle<'_>,
    fonts: &dyn FontMeasurer,
    missing_glyphs: &mut Vec<MissingGlyph>,
) -> Result<Vec<Option<PreparedSliceLabel>>, ChartError> {
    let mode = common.slice_labels;
    if mode.is_none() {
        return Ok(vec![None; common.slices.len()]);
    }

    let default_pct_fmt = match mode {
        SliceLabelMode::Percent | SliceLabelMode::NameAndPercent
            if common.percent_fmt.is_none() =>
        {
            Some(ValueFormatSpec::parse("{:.0%}")?)
        }
        SliceLabelMode::Percent
        | SliceLabelMode::Value
        | SliceLabelMode::NameAndPercent
        | SliceLabelMode::NameAndValue
        | SliceLabelMode::None => None,
    };
    let effective_pct_fmt = common.percent_fmt.or(default_pct_fmt.as_ref());

    let mut out = Vec::with_capacity(common.slices.len());
    for (slice, &share) in common.slices.iter().zip(shares) {
        let measured = match mode {
            SliceLabelMode::Percent => {
                let resolved = ResolvedChartLabelText::from_numeric(ChartNumericText::bare(
                    share,
                    effective_pct_fmt.cloned(),
                    NumericSignMode::Standard,
                )?)?;
                measure_resolved_label(resolved, label_style, fonts, missing_glyphs)?
            }
            SliceLabelMode::Value => {
                let resolved = ResolvedChartLabelText::from_numeric(ChartNumericText::bare(
                    slice.value,
                    common.value_fmt.cloned(),
                    NumericSignMode::Standard,
                )?)?;
                measure_resolved_label(resolved, label_style, fonts, missing_glyphs)?
            }
            SliceLabelMode::NameAndPercent => {
                if slice.label.contains('\n') {
                    let metric = ResolvedChartLabelText::from_numeric(ChartNumericText::bare(
                        share,
                        effective_pct_fmt.cloned(),
                        NumericSignMode::Standard,
                    )?)?;
                    let full = format!("{}\n{}", slice.label, metric.text);
                    let mut m = measure_multiline_text(&full, label_style, fonts, missing_glyphs)?;
                    m.set_last_line_numeric_from(metric);
                    m
                } else {
                    let resolved = ResolvedChartLabelText::from_numeric(ChartNumericText::single(
                        format!("{} ", slice.label),
                        share,
                        effective_pct_fmt.cloned(),
                        NumericSignMode::Standard,
                        String::new(),
                    )?)?;
                    measure_resolved_label(resolved, label_style, fonts, missing_glyphs)?
                }
            }
            SliceLabelMode::NameAndValue => {
                if slice.label.contains('\n') {
                    let metric = ResolvedChartLabelText::from_numeric(ChartNumericText::bare(
                        slice.value,
                        common.value_fmt.cloned(),
                        NumericSignMode::Standard,
                    )?)?;
                    let full = format!("{}\n{}", slice.label, metric.text);
                    let mut m = measure_multiline_text(&full, label_style, fonts, missing_glyphs)?;
                    m.set_last_line_numeric_from(metric);
                    m
                } else {
                    let resolved = ResolvedChartLabelText::from_numeric(ChartNumericText::single(
                        format!("{} ", slice.label),
                        slice.value,
                        common.value_fmt.cloned(),
                        NumericSignMode::Standard,
                        String::new(),
                    )?)?;
                    measure_resolved_label(resolved, label_style, fonts, missing_glyphs)?
                }
            }
            SliceLabelMode::None => continue,
        };
        let (top_offset, bottom_offset) = block_cap_center_offsets(measured.block);
        out.push(Some(PreparedSliceLabel {
            measured,
            top_offset,
            bottom_offset,
        }));
    }
    Ok(out)
}

/// Pre-measures optional donut `centerValue` and `centerLabel` strings before `CHART_TOO_SMALL`.
pub(super) fn measure_donut_center_text(
    center_value: Option<&str>,
    center_label: Option<&str>,
    family_refs: &[&str],
    resolved: ResolvedChartViewport,
    fonts: &dyn FontMeasurer,
    missing_glyphs: &mut Vec<MissingGlyph>,
) -> Result<PreparedCenterText, ChartError> {
    let typo = resolved.typography;
    let value = if let Some(text) = center_value {
        let size = pt_non_neg_from_f64(
            "donut.center_value_size",
            f64::from(typo.axis_label_size.get()) * CENTER_VALUE_SIZE_SCALE,
        )?;
        let style = TextMeasureStyle {
            families: family_refs,
            size,
            weight: CENTER_VALUE_WEIGHT,
            italic: false,
            letter_spacing: Pt::ZERO,
            tnum: true,
        };
        let measured = fonts.measure_text(text, &style);
        let metrics = TextBoxMetrics::from_measured(&measured);
        missing_glyphs.extend(measured.missing_glyphs);
        Some((text.to_owned(), size, metrics))
    } else {
        None
    };

    let label = if let Some(text) = center_label {
        let size = typo.tick_size;
        let style = TextMeasureStyle {
            families: family_refs,
            size,
            weight: CENTER_LABEL_WEIGHT,
            italic: false,
            letter_spacing: Pt::ZERO,
            tnum: false,
        };
        let measured = measure_multiline_text(text, &style, fonts, missing_glyphs)?;
        Some((size, measured))
    } else {
        None
    };

    Ok(PreparedCenterText { value, label })
}

/// Result of solving circle geometry and classifying inside vs. outside slice placements.
pub(super) struct SolvedCircleAndPlacement {
    pub(super) circle: PolarCircle,
    pub(super) diameter: f64,
    pub(super) outside_mask: Vec<bool>,
}

/// Solves circle center/radius inside `plot_box` with single closed-form sizing (`Inside` / `Outside`
/// / `None`) or bounded `<= 2`-step shrink (`Auto`, zero fixpoint loops).
pub(super) fn solve_circle_and_placement(
    plot_box: Rect,
    slices: &[PreparedSlice],
    inner_radius_ratio: Option<f64>,
    slice_labels: SliceLabelMode,
    placement: SliceLabelPlacement,
    min_diameter: f64,
    density: PolarDensity,
) -> Result<SolvedCircleAndPlacement, ChartError> {
    let count = slices.len();
    let cardinality = SliceCardinality::from_count(count);

    if slice_labels.is_none() {
        let mask = vec![false; count];
        let (circle, diameter) = compute_circle_for_mask(
            plot_box,
            slices,
            &mask,
            inner_radius_ratio,
            cardinality,
            density,
        );
        return Ok(SolvedCircleAndPlacement {
            circle,
            diameter,
            outside_mask: mask,
        });
    }

    match placement {
        SliceLabelPlacement::Inside => {
            let mask = vec![false; count];
            let (circle, diameter) = compute_circle_for_mask(
                plot_box,
                slices,
                &mask,
                inner_radius_ratio,
                cardinality,
                density,
            );
            Ok(SolvedCircleAndPlacement {
                circle,
                diameter,
                outside_mask: mask,
            })
        }
        SliceLabelPlacement::Outside => {
            let mask = vec![true; count];
            let (circle, diameter) = compute_circle_for_mask(
                plot_box,
                slices,
                &mask,
                inner_radius_ratio,
                cardinality,
                density,
            );
            Ok(SolvedCircleAndPlacement {
                circle,
                diameter,
                outside_mask: mask,
            })
        }
        SliceLabelPlacement::Auto => {
            // Step 0: Full circle with no outside reservations.
            let mask_0 = vec![false; count];
            let (circle_0, diameter_0) = compute_circle_for_mask(
                plot_box,
                slices,
                &mask_0,
                inner_radius_ratio,
                cardinality,
                density,
            );
            if diameter_0 < min_diameter {
                return Ok(SolvedCircleAndPlacement {
                    circle: circle_0,
                    diameter: diameter_0,
                    outside_mask: mask_0,
                });
            }
            let mut needed_0 = classify_outside_mask(slices, circle_0, cardinality, density)?;
            promote_monotonic_outside(slices, &mut needed_0);
            if !needed_0.iter().any(|&b| b) {
                return Ok(SolvedCircleAndPlacement {
                    circle: circle_0,
                    diameter: diameter_0,
                    outside_mask: needed_0,
                });
            }

            // Step 1: Reserve space for slices that failed Step 0 (plus monotonically promoted peers).
            let (circle_1, diameter_1) = compute_circle_for_mask(
                plot_box,
                slices,
                &needed_0,
                inner_radius_ratio,
                cardinality,
                density,
            );
            if diameter_1 < min_diameter {
                return Ok(SolvedCircleAndPlacement {
                    circle: circle_1,
                    diameter: diameter_1,
                    outside_mask: needed_0,
                });
            }
            let mut needed_1 = classify_outside_mask(slices, circle_1, cardinality, density)?;
            for (slot, &prev) in needed_1.iter_mut().zip(&needed_0) {
                *slot |= prev;
            }
            promote_monotonic_outside(slices, &mut needed_1);
            if needed_1 == needed_0 {
                return Ok(SolvedCircleAndPlacement {
                    circle: circle_1,
                    diameter: diameter_1,
                    outside_mask: needed_1,
                });
            }

            // Step 2 (bounded final shrink): Reserve space for Step 1's expanded outside set.
            let (circle_2, diameter_2) = compute_circle_for_mask(
                plot_box,
                slices,
                &needed_1,
                inner_radius_ratio,
                cardinality,
                density,
            );
            if diameter_2 < min_diameter {
                return Ok(SolvedCircleAndPlacement {
                    circle: circle_2,
                    diameter: diameter_2,
                    outside_mask: needed_1,
                });
            }
            let mut final_mask = classify_outside_mask(slices, circle_2, cardinality, density)?;
            for (slot, &prev) in final_mask.iter_mut().zip(&needed_1) {
                *slot |= prev;
            }
            promote_monotonic_outside(slices, &mut final_mask);
            if final_mask == needed_1 {
                return Ok(SolvedCircleAndPlacement {
                    circle: circle_2,
                    diameter: diameter_2,
                    outside_mask: final_mask,
                });
            }
            // If newly spilled slices do not enlarge reservations beyond `circle_2`, `circle_2`
            // already reserves full space for `final_mask`. Otherwise fall back to reserving all
            // slices outside (bounded, zero fixpoint loops) so labels stay in-bounds and
            // `CHART_TOO_SMALL` triggers accurately when diameter falls below `min_diameter`.
            let (circle_final, _) = compute_circle_for_mask(
                plot_box,
                slices,
                &final_mask,
                inner_radius_ratio,
                cardinality,
                density,
            );
            if circle_final == circle_2 {
                return Ok(SolvedCircleAndPlacement {
                    circle: circle_2,
                    diameter: diameter_2,
                    outside_mask: final_mask,
                });
            }
            let all_outside = vec![true; count];
            let (circle_all, diameter_all) = compute_circle_for_mask(
                plot_box,
                slices,
                &all_outside,
                inner_radius_ratio,
                cardinality,
                density,
            );
            Ok(SolvedCircleAndPlacement {
                circle: circle_all,
                diameter: diameter_all,
                outside_mask: all_outside,
            })
        }
    }
}

fn compute_circle_for_mask(
    plot_box: Rect,
    slices: &[PreparedSlice],
    outside_mask: &[bool],
    inner_radius_ratio: Option<f64>,
    cardinality: SliceCardinality,
    density: PolarDensity,
) -> (PolarCircle, f64) {
    let px = f64::from(plot_box.x().get());
    let py = f64::from(plot_box.y().get());
    let pw = f64::from(plot_box.width().get());
    let ph = f64::from(plot_box.height().get());

    let sep_half = match cardinality {
        SliceCardinality::Single => 0.0,
        SliceCardinality::Multi => 0.5 * density.sep_stroke_w,
    };

    let mut right_max_w = 0.0_f64;
    let mut left_max_w = 0.0_f64;
    let mut max_half_h = 0.0_f64;
    let mut any_outside = false;

    for (slice, &is_outside) in slices.iter().zip(outside_mask) {
        if !is_outside {
            continue;
        }
        let Some(lbl) = slice.label.as_ref() else {
            continue;
        };
        any_outside = true;
        let w = f64::from(lbl.measured.block.width.get());
        match slice.hemisphere() {
            Hemisphere::Right => right_max_w = right_max_w.max(w),
            Hemisphere::Left => left_max_w = left_max_w.max(w),
        }
        max_half_h = max_half_h.max(lbl.top_offset.max(lbl.bottom_offset));
    }

    let side_arm = density.side_arm_pt();
    let reserve_left = if left_max_w > 0.0 {
        side_arm + left_max_w
    } else {
        sep_half
    };
    let reserve_right = if right_max_w > 0.0 {
        side_arm + right_max_w
    } else {
        sep_half
    };
    let v_pad = if any_outside {
        (density.leader_radial + max_half_h).max(sep_half)
    } else {
        sep_half
    };

    let avail_w = (pw - reserve_left - reserve_right).max(0.0);
    let avail_h = (ph - 2.0 * v_pad).max(0.0);
    let diameter = avail_w.min(avail_h);
    let r_outer = 0.5 * diameter;
    let cx = px + reserve_left + 0.5 * avail_w;
    let cy = py + 0.5 * ph;
    let r_inner = inner_radius_ratio.map(|ratio| r_outer * ratio);

    (
        PolarCircle {
            cx,
            cy,
            r_outer,
            r_inner,
        },
        diameter,
    )
}

/// Promotes every slice with `value <= max_outside_value` to outside so smaller or equal-share
/// slices never stay inside when a larger or equal slice spills outside under `auto`.
fn promote_monotonic_outside(slices: &[PreparedSlice], outside_mask: &mut [bool]) {
    let mut max_outside_value: Option<f64> = None;
    for (slice, &is_outside) in slices.iter().zip(outside_mask.iter()) {
        if is_outside {
            max_outside_value = Some(match max_outside_value {
                Some(current) => current.max(slice.value),
                None => slice.value,
            });
        }
    }
    if let Some(threshold) = max_outside_value {
        for (slice, slot) in slices.iter().zip(outside_mask.iter_mut()) {
            if slice.value <= threshold {
                *slot = true;
            }
        }
    }
}

fn classify_outside_mask(
    slices: &[PreparedSlice],
    circle: PolarCircle,
    cardinality: SliceCardinality,
    density: PolarDensity,
) -> Result<Vec<bool>, ChartError> {
    let mut mask = Vec::with_capacity(slices.len());
    for slice in slices {
        let Some(lbl) = slice.label.as_ref() else {
            mask.push(false);
            continue;
        };
        let fits = try_place_inside_label(slice, lbl, circle, cardinality, density)?.is_some();
        mask.push(!fits);
    }
    Ok(mask)
}

/// Attempts exact inside-wedge label placement for `slice`, returning `Some((pos, raw_rect))`
/// when all 4 corners of the expanded AABB stay inside `r_out_safe`, closest point stays outside
/// `r_in_safe`, and the box stays strictly inside `(start_cw, end_cw)` without intersecting radial
/// divider segments.
fn try_place_inside_label(
    slice: &PreparedSlice,
    label: &PreparedSliceLabel,
    circle: PolarCircle,
    cardinality: SliceCardinality,
    density: PolarDensity,
) -> Result<Option<(Point, Rect)>, ChartError> {
    let sep_w = match cardinality {
        SliceCardinality::Single => 0.0,
        SliceCardinality::Multi => density.sep_stroke_w,
    };
    let r_out_safe = circle.r_outer - 0.5 * sep_w - 0.5;
    let r_in_safe = match (circle.r_inner, cardinality) {
        (Some(r_in), SliceCardinality::Single | SliceCardinality::Multi) => {
            r_in + 0.5 * sep_w + 0.5
        }
        (None, SliceCardinality::Single) => 0.0,
        (None, SliceCardinality::Multi) => density.pad_inside + 0.5 * sep_w,
    };

    if r_out_safe <= r_in_safe {
        return Ok(None);
    }

    let candidates: Vec<f64> = match (circle.r_inner, cardinality) {
        (Some(r_in), SliceCardinality::Single | SliceCardinality::Multi) => {
            vec![0.5 * (r_in + circle.r_outer)]
        }
        (None, SliceCardinality::Single) => vec![0.0],
        (None, SliceCardinality::Multi) => MULTI_PIE_INSIDE_RADIAL_FRACTIONS
            .into_iter()
            .map(|frac| frac * circle.r_outer)
            .collect(),
    };

    let (start_div, end_div) = match cardinality {
        SliceCardinality::Single => (None, None),
        SliceCardinality::Multi => {
            let (sx, sy) = circle_point(circle.cx, circle.cy, circle.r_outer, slice.start_theta);
            let (ex, ey) = circle_point(circle.cx, circle.cy, circle.r_outer, slice.end_theta);
            (
                Some(Segment2D {
                    x1: circle.cx,
                    y1: circle.cy,
                    x2: sx,
                    y2: sy,
                }),
                Some(Segment2D {
                    x1: circle.cx,
                    y1: circle.cy,
                    x2: ex,
                    y2: ey,
                }),
            )
        }
    };

    for r_cand in candidates {
        let (lx, ly) = if r_cand == 0.0 {
            (circle.cx, circle.cy)
        } else {
            circle_point(circle.cx, circle.cy, r_cand, slice.mid_theta)
        };
        let pos = point_from_f64("slice_label.inside", lx, ly)?;
        let raw_rect = chart_text_block_aabb(
            pos,
            ChartTextAnchor::Middle,
            ChartTextBaseline::CapCenter,
            label.measured.block,
        )?;
        let expanded =
            Aabb::from_rect(raw_rect).expand(density.inside_expand_pad, density.inside_expand_pad);

        if !aabb_corners_within_circle(expanded, circle.cx, circle.cy, r_out_safe) {
            continue;
        }
        if !aabb_outside_circle(expanded, circle.cx, circle.cy, r_in_safe) {
            continue;
        }
        if let (Some(sd), Some(ed)) = (start_div, end_div) {
            let mx = 0.5 * (expanded.left + expanded.right);
            let my = 0.5 * (expanded.top + expanded.bottom);
            let center_cw = cw_angle_from_vec(mx - circle.cx, my - circle.cy);
            if !(center_cw > slice.start_cw && center_cw < slice.end_cw) {
                continue;
            }
            if segment_intersects_aabb(sd, expanded) || segment_intersects_aabb(ed, expanded) {
                continue;
            }
        }
        return Ok(Some((pos, raw_rect)));
    }

    Ok(None)
}

/// Default fallback position used when `SliceLabelPlacement::Inside` overflows a wedge so the label
/// is still emitted and flagged by `CHART_LABEL_COLLISION`.
fn default_inside_position(
    slice: &PreparedSlice,
    circle: PolarCircle,
    cardinality: SliceCardinality,
) -> Result<Point, ChartError> {
    let r_cand = match (circle.r_inner, cardinality) {
        (Some(r_in), SliceCardinality::Single | SliceCardinality::Multi) => {
            0.5 * (r_in + circle.r_outer)
        }
        (None, SliceCardinality::Single) => 0.0,
        (None, SliceCardinality::Multi) => MULTI_PIE_INSIDE_RADIAL_FRACTIONS[0] * circle.r_outer,
    };
    let (lx, ly) = if r_cand == 0.0 {
        (circle.cx, circle.cy)
    } else {
        circle_point(circle.cx, circle.cy, r_cand, slice.mid_theta)
    };
    point_from_f64("slice_label.inside_fallback", lx, ly)
}

/// Emitted polar slice label box paired with its slice index and rendered text.
pub(super) struct PolarSliceLabelBox {
    pub(super) slice_idx: usize,
    pub(super) text: String,
    pub(super) aabb: Aabb,
}

/// Emitted donut center text line box paired with its rendered text.
pub(super) struct PolarCenterLabelBox {
    pub(super) text: String,
    pub(super) aabb: Aabb,
}

/// Emitted outside callout leader polyline paired with its host slice index and rendered text.
pub(super) struct PolarOutsideLeader {
    pub(super) slice_idx: usize,
    pub(super) text: String,
    pub(super) segments: Vec<Segment2D>,
}

/// Emitted label boxes, leader geometry, and overflow details collected for collision checking.
pub(super) struct EmittedPolarLabels {
    pub(super) leader_primitives: Vec<ChartPrimitive>,
    pub(super) text_primitives: Vec<ChartPrimitive>,
    pub(super) slice_label_boxes: Vec<PolarSliceLabelBox>,
    pub(super) center_label_boxes: Vec<PolarCenterLabelBox>,
    pub(super) outside_leaders: Vec<PolarOutsideLeader>,
    pub(super) inside_overflows: CollisionDetailList,
    pub(super) center_overflows: CollisionDetailList,
}

/// Environment for emitting polar slice labels, outside callouts, and donut center text.
pub(super) struct PolarLabelEmitEnv<'a> {
    pub(super) plot_box: Rect,
    pub(super) circle: PolarCircle,
    pub(super) slices: &'a [PreparedSlice],
    pub(super) outside_mask: &'a [bool],
    pub(super) center_text: &'a PreparedCenterText,
    pub(super) placement: SliceLabelPlacement,
    pub(super) resolved: ResolvedChartViewport,
    pub(super) density: PolarDensity,
    pub(super) theme: &'a ChartTheme,
}

/// Emits inside slice labels, PAV-separated outside elbow callouts, and donut center readout.
pub(super) fn emit_polar_labels(
    env: &PolarLabelEmitEnv<'_>,
) -> Result<EmittedPolarLabels, ChartError> {
    let cardinality = SliceCardinality::from_count(env.slices.len());
    let value_size = env.resolved.typography.value_size;

    let mut leader_primitives = Vec::new();
    let mut text_primitives = Vec::new();
    let mut slice_label_boxes = Vec::new();
    let mut center_label_boxes = Vec::new();
    let mut outside_leaders = Vec::new();
    let mut inside_overflows = CollisionDetailList::default();
    let mut center_overflows = CollisionDetailList::default();

    let mut right_outside: Vec<(&PreparedSlice, &PreparedSliceLabel)> = Vec::new();
    let mut left_outside: Vec<(&PreparedSlice, &PreparedSliceLabel)> = Vec::new();

    for (slice, &is_outside) in env.slices.iter().zip(env.outside_mask) {
        let Some(lbl) = slice.label.as_ref() else {
            continue;
        };
        if is_outside {
            match slice.hemisphere() {
                Hemisphere::Right => right_outside.push((slice, lbl)),
                Hemisphere::Left => left_outside.push((slice, lbl)),
            }
            continue;
        }

        let (pos, raw_rect) =
            match try_place_inside_label(slice, lbl, env.circle, cardinality, env.density)? {
                Some(placed) => placed,
                None => {
                    match env.placement {
                        SliceLabelPlacement::Inside => {
                            inside_overflows.record(|| quote_collision_text(&lbl.measured.text));
                        }
                        SliceLabelPlacement::Auto | SliceLabelPlacement::Outside => {}
                    }
                    let fallback_pos = default_inside_position(slice, env.circle, cardinality)?;
                    let rect = chart_text_block_aabb(
                        fallback_pos,
                        ChartTextAnchor::Middle,
                        ChartTextBaseline::CapCenter,
                        lbl.measured.block,
                    )?;
                    (fallback_pos, rect)
                }
            };

        let text_color = choose_contrasting_color(
            slice.color,
            env.theme.marker_halo_color,
            env.theme.label_color,
            env.theme.marker_halo_color,
        );
        slice_label_boxes.push(PolarSliceLabelBox {
            slice_idx: slice.idx,
            text: lbl.measured.text.clone(),
            aabb: Aabb::from_rect(raw_rect),
        });
        let (leaves, _) = layout_multiline_text(
            &lbl.measured,
            pos,
            ChartTextAnchor::Middle,
            ChartTextBaseline::CapCenter,
            ChartTextRenderStyle {
                size: value_size,
                weight: SLICE_LABEL_WEIGHT,
                italic: false,
                tnum: true,
                color: text_color,
            },
        )?;
        ChartPrimitive::push_tagged(
            &mut text_primitives,
            ChartTag::target(
                ChartTarget::Slice {
                    slice_index: slice.idx,
                },
                ChartPart::Label,
                None,
            ),
            leaves,
        );
    }

    emit_hemisphere_callouts(
        &mut right_outside,
        Hemisphere::Right,
        env,
        &mut leader_primitives,
        &mut text_primitives,
        &mut slice_label_boxes,
        &mut outside_leaders,
    )?;
    emit_hemisphere_callouts(
        &mut left_outside,
        Hemisphere::Left,
        env,
        &mut leader_primitives,
        &mut text_primitives,
        &mut slice_label_boxes,
        &mut outside_leaders,
    )?;

    if let Some(r_inner) = env.circle.r_inner {
        emit_donut_center_readout(
            env,
            r_inner,
            &mut text_primitives,
            &mut center_label_boxes,
            &mut center_overflows,
        )?;
    }

    Ok(EmittedPolarLabels {
        leader_primitives,
        text_primitives,
        slice_label_boxes,
        center_label_boxes,
        outside_leaders,
        inside_overflows,
        center_overflows,
    })
}

fn emit_hemisphere_callouts(
    items: &mut [(&PreparedSlice, &PreparedSliceLabel)],
    hemisphere: Hemisphere,
    env: &PolarLabelEmitEnv<'_>,
    leader_primitives: &mut Vec<ChartPrimitive>,
    text_primitives: &mut Vec<ChartPrimitive>,
    slice_label_boxes: &mut Vec<PolarSliceLabelBox>,
    outside_leaders: &mut Vec<PolarOutsideLeader>,
) -> Result<(), ChartError> {
    if items.is_empty() {
        return Ok(());
    }

    let r_clear = env.circle.r_outer + env.density.leader_radial;
    items.sort_by(|(a, _), (b, _)| {
        let ay = circle_point(env.circle.cx, env.circle.cy, r_clear, a.mid_theta).1;
        let by = circle_point(env.circle.cx, env.circle.cy, r_clear, b.mid_theta).1;
        ay.total_cmp(&by)
            .then_with(|| match hemisphere {
                Hemisphere::Right => a.mid_cw.total_cmp(&b.mid_cw),
                Hemisphere::Left => b.mid_cw.total_cmp(&a.mid_cw),
            })
            .then_with(|| a.idx.cmp(&b.idx))
    });

    let pav_inputs: Vec<PavLabelInput> = items
        .iter()
        .map(|(slice, lbl)| {
            let target_y = circle_point(env.circle.cx, env.circle.cy, r_clear, slice.mid_theta).1;
            PavLabelInput {
                target_y,
                top_offset: lbl.top_offset,
                bottom_offset: lbl.bottom_offset,
            }
        })
        .collect();

    let py = f64::from(env.plot_box.y().get());
    let ph = f64::from(env.plot_box.height().get());
    let allowed_top = (py + PAV_QUANT_MARGIN_PT).min(py + ph);
    let allowed_bottom = (py + ph - PAV_QUANT_MARGIN_PT).max(allowed_top);
    let relaxed_ys = solve_pav_1d(
        &pav_inputs,
        env.density.pav_min_gap,
        allowed_top,
        allowed_bottom,
    );

    let (shelf_end_x, label_x, anchor) = match hemisphere {
        Hemisphere::Right => {
            let sx = env.circle.cx + r_clear + env.density.leader_shelf;
            (sx, sx + env.density.leader_text_gap, ChartTextAnchor::Start)
        }
        Hemisphere::Left => {
            let sx = env.circle.cx - r_clear - env.density.leader_shelf;
            (sx, sx - env.density.leader_text_gap, ChartTextAnchor::End)
        }
    };
    let label_x_pt = pt_from_f64("callout.label_x", label_x)?;
    let leader_stroke = ChartStroke {
        color: env.theme.axis_color,
        width: pt_non_neg_from_f64("callout.leader_width", LEADER_STROKE_WIDTH_PT)?,
        style: StrokeStyle::Solid,
    };
    let value_size = env.resolved.typography.value_size;

    for ((slice, lbl), relaxed_y) in items.iter().zip(relaxed_ys) {
        let points = route_outside_leader(
            env.circle,
            slice.mid_theta,
            hemisphere,
            shelf_end_x,
            relaxed_y,
            env.density.leader_radial,
        );
        let mut commands = Vec::with_capacity(points.len());
        let mut segs = Vec::with_capacity(points.len().saturating_sub(1));
        for (p_idx, &(px, py)) in points.iter().enumerate() {
            let pt = point_from_f64("callout.leader", px, py)?;
            if p_idx == 0 {
                commands.push(PathCommand::MoveTo(pt));
            } else {
                commands.push(PathCommand::LineTo(pt));
                if let Some(&(prev_x, prev_y)) = points.get(p_idx - 1) {
                    segs.push(Segment2D {
                        x1: prev_x,
                        y1: prev_y,
                        x2: px,
                        y2: py,
                    });
                }
            }
        }
        let slice_target = ChartTarget::Slice {
            slice_index: slice.idx,
        };
        if commands.len() >= 2 {
            leader_primitives.push(ChartPrimitive::tagged_one(
                ChartTag::target(slice_target.clone(), ChartPart::Leader, None),
                ChartPrimitive::Path {
                    commands,
                    fill: None,
                    stroke: Some(leader_stroke),
                },
            ));
            outside_leaders.push(PolarOutsideLeader {
                slice_idx: slice.idx,
                text: lbl.measured.text.clone(),
                segments: segs,
            });
        }

        let pos = Point {
            x: label_x_pt,
            y: pt_from_f64("callout.label_y", relaxed_y)?,
        };
        let (leaves, raw_rect) = layout_multiline_text(
            &lbl.measured,
            pos,
            anchor,
            ChartTextBaseline::CapCenter,
            ChartTextRenderStyle {
                size: value_size,
                weight: SLICE_LABEL_WEIGHT,
                italic: false,
                tnum: true,
                color: env.theme.label_color,
            },
        )?;
        slice_label_boxes.push(PolarSliceLabelBox {
            slice_idx: slice.idx,
            text: lbl.measured.text.clone(),
            aabb: Aabb::from_rect(raw_rect),
        });
        ChartPrimitive::push_tagged(
            text_primitives,
            ChartTag::target(slice_target, ChartPart::Label, None),
            leaves,
        );
    }

    Ok(())
}

fn route_outside_leader(
    circle: PolarCircle,
    mid_theta: f64,
    hemisphere: Hemisphere,
    shelf_end_x: f64,
    relaxed_y: f64,
    leader_radial: f64,
) -> Vec<(f64, f64)> {
    let r_clear = circle.r_outer + leader_radial;
    let p0 = circle_point(circle.cx, circle.cy, circle.r_outer, mid_theta);
    let p1 = circle_point(circle.cx, circle.cy, r_clear, mid_theta);
    let p2 = (shelf_end_x, relaxed_y);

    let dy = relaxed_y - circle.cy;
    let half_chord = (r_clear * r_clear - dy * dy).max(0.0).sqrt();
    let x_clear_y = match hemisphere {
        Hemisphere::Right => circle.cx + half_chord,
        Hemisphere::Left => circle.cx - half_chord,
    };
    let knee_x = match hemisphere {
        Hemisphere::Right => p1.0.max(x_clear_y).min(shelf_end_x),
        Hemisphere::Left => p1.0.min(x_clear_y).max(shelf_end_x),
    };
    let knee = (knee_x, relaxed_y);

    let raw_points = if (relaxed_y - p1.1).abs() <= ELBOW_ALIGN_EPS_PT
        && (knee.0 - p1.0).abs() <= ELBOW_ALIGN_EPS_PT
    {
        vec![p0, p1, p2]
    } else if segment_clears_circle(
        Segment2D {
            x1: p1.0,
            y1: p1.1,
            x2: knee.0,
            y2: knee.1,
        },
        circle.cx,
        circle.cy,
        circle.r_outer,
    ) {
        vec![p0, p1, knee, p2]
    } else {
        let corner_x = match hemisphere {
            Hemisphere::Right => (circle.cx + r_clear).min(shelf_end_x),
            Hemisphere::Left => (circle.cx - r_clear).max(shelf_end_x),
        };
        vec![p0, p1, (corner_x, p1.1), (corner_x, relaxed_y), p2]
    };

    let mut deduped = Vec::with_capacity(raw_points.len());
    for pt in raw_points {
        let keep = deduped.last().is_none_or(|&(px, py): &(f64, f64)| {
            (pt.0 - px).abs() > POINT_DEDUP_EPS_PT || (pt.1 - py).abs() > POINT_DEDUP_EPS_PT
        });
        if keep {
            deduped.push(pt);
        }
    }
    deduped
}

fn emit_donut_center_readout(
    env: &PolarLabelEmitEnv<'_>,
    r_inner: f64,
    text_primitives: &mut Vec<ChartPrimitive>,
    center_label_boxes: &mut Vec<PolarCenterLabelBox>,
    center_overflows: &mut CollisionDetailList,
) -> Result<(), ChartError> {
    let cx = env.circle.cx;
    let cy = env.circle.cy;
    let density = env.density;
    let theme = env.theme;
    let center = env.center_text;
    let safe_r = (r_inner - density.center_pad).max(0.0);

    let circle_center = point_from_f64("donut.center", cx, cy)?;
    let emit_value_line = |text: &str,
                           y: f64,
                           size: Pt,
                           metrics: TextBoxMetrics,
                           text_primitives: &mut Vec<ChartPrimitive>,
                           center_label_boxes: &mut Vec<PolarCenterLabelBox>,
                           center_overflows: &mut CollisionDetailList|
     -> Result<(), ChartError> {
        let pos = point_from_f64("donut.center_text", cx, y)?;
        let rect = chart_text_aabb(
            pos,
            ChartTextAnchor::Middle,
            ChartTextBaseline::CapCenter,
            metrics,
        )?;
        let aabb = Aabb::from_rect(rect);
        if !aabb_corners_within_circle(aabb, cx, cy, safe_r) {
            center_overflows.record(|| quote_collision_text(text));
        }
        center_label_boxes.push(PolarCenterLabelBox {
            text: text.to_owned(),
            aabb,
        });
        text_primitives.push(ChartPrimitive::tagged_one(
            ChartTag::target(
                ChartTarget::DonutCenter {},
                ChartPart::Label,
                Some(ChartGeometryAnchor::Center(circle_center)),
            ),
            ChartPrimitive::Text(ChartText {
                content: text.to_owned(),
                position: pos,
                anchor: ChartTextAnchor::Middle,
                baseline: ChartTextBaseline::CapCenter,
                size,
                weight: CENTER_VALUE_WEIGHT,
                italic: false,
                tnum: true,
                color: theme.label_color,
                #[cfg(any(feature = "raster", test))]
                numeric: None,
            }),
        ));
        Ok(())
    };

    let emit_label_block = |measured: &MeasuredMultilineText,
                            y: f64,
                            size: Pt,
                            text_primitives: &mut Vec<ChartPrimitive>,
                            center_label_boxes: &mut Vec<PolarCenterLabelBox>,
                            center_overflows: &mut CollisionDetailList|
     -> Result<(), ChartError> {
        let pos = point_from_f64("donut.center_text", cx, y)?;
        let (leaves, rect) = layout_multiline_text(
            measured,
            pos,
            ChartTextAnchor::Middle,
            ChartTextBaseline::CapCenter,
            ChartTextRenderStyle {
                size,
                weight: CENTER_LABEL_WEIGHT,
                italic: false,
                tnum: false,
                color: theme.muted_label_color,
            },
        )?;
        let aabb = Aabb::from_rect(rect);
        if !aabb_corners_within_circle(aabb, cx, cy, safe_r) {
            center_overflows.record(|| quote_collision_text(&measured.text));
        }
        center_label_boxes.push(PolarCenterLabelBox {
            text: measured.text.clone(),
            aabb,
        });
        ChartPrimitive::push_tagged(
            text_primitives,
            ChartTag::target(
                ChartTarget::DonutCenter {},
                ChartPart::Label,
                Some(ChartGeometryAnchor::Center(circle_center)),
            ),
            leaves,
        );
        Ok(())
    };

    match (&center.value, &center.label) {
        (Some((val_text, val_size, val_m)), Some((lbl_size, lbl_measured))) => {
            let (val_top, val_bot) = cap_center_offsets(*val_m);
            let (lbl_top, lbl_bot) = block_cap_center_offsets(lbl_measured.block);
            let total_h = val_top + val_bot + density.center_line_gap + lbl_top + lbl_bot;
            let top_y = cy - 0.5 * total_h;
            let val_y = top_y + val_top;
            let lbl_y = top_y + val_top + val_bot + density.center_line_gap + lbl_top;
            emit_value_line(
                val_text,
                val_y,
                *val_size,
                *val_m,
                text_primitives,
                center_label_boxes,
                center_overflows,
            )?;
            emit_label_block(
                lbl_measured,
                lbl_y,
                *lbl_size,
                text_primitives,
                center_label_boxes,
                center_overflows,
            )?;
        }
        (Some((val_text, val_size, val_m)), None) => {
            emit_value_line(
                val_text,
                cy,
                *val_size,
                *val_m,
                text_primitives,
                center_label_boxes,
                center_overflows,
            )?;
        }
        (None, Some((lbl_size, lbl_measured))) => {
            emit_label_block(
                lbl_measured,
                cy,
                *lbl_size,
                text_primitives,
                center_label_boxes,
                center_overflows,
            )?;
        }
        (None, None) => {}
    }

    Ok(())
}

/// Detects all polar label, leader, legend, inside-overflow, center-overflow, and viewport-exit
/// collisions, emitting a single deterministic `CHART_LABEL_COLLISION` diagnostic with capped
/// culprit details when any occur.
pub(super) fn detect_polar_label_collisions(
    viewport: ChartViewport,
    emitted: &EmittedPolarLabels,
    external_legend_boxes: &[ExternalLegendBox],
) -> Option<ChartDiagnostic> {
    let viewport_aabb = Aabb::from_viewport(viewport);
    let legend_entries: Vec<(Aabb, &str)> = external_legend_boxes
        .iter()
        .map(|entry| (Aabb::from_rect(entry.rect), entry.label.as_str()))
        .collect();

    let all_labels: Vec<(Aabb, &str)> = emitted
        .slice_label_boxes
        .iter()
        .map(|b| (b.aabb, b.text.as_str()))
        .chain(
            emitted
                .center_label_boxes
                .iter()
                .map(|b| (b.aabb, b.text.as_str())),
        )
        .collect();

    let mut label_pairs = CollisionDetailList::default();
    for (idx, &(left_box, left_text)) in all_labels.iter().enumerate() {
        if let Some(rest) = all_labels.get(idx + 1..) {
            for &(right_box, right_text) in rest {
                if left_box.overlaps(right_box) {
                    label_pairs.record(|| {
                        format!(
                            "{} vs {}",
                            quote_collision_text(left_text),
                            quote_collision_text(right_text)
                        )
                    });
                }
            }
        }
    }

    let mut legend_overlaps = CollisionDetailList::default();
    for &(lb, text) in &all_labels {
        if legend_entries.iter().any(|&(leg, _)| lb.overlaps(leg)) {
            legend_overlaps.record(|| quote_collision_text(text));
        }
    }

    let mut labels_out_of_bounds = CollisionDetailList::default();
    for &(lb, text) in &all_labels {
        if lb.exceeds(viewport_aabb) {
            labels_out_of_bounds.record(|| quote_collision_text(text));
        }
    }

    let mut legend_out_of_bounds = CollisionDetailList::default();
    for &(leg, label) in &legend_entries {
        if leg.exceeds(viewport_aabb) {
            legend_out_of_bounds.record(|| quote_collision_text(label));
        }
    }

    let mut leader_intersections = CollisionDetailList::default();
    for leader in &emitted.outside_leaders {
        let hits_non_host =
            leader.segments.iter().any(|&seg| {
                emitted.slice_label_boxes.iter().any(|b| {
                    b.slice_idx != leader.slice_idx && segment_intersects_aabb(seg, b.aabb)
                }) || emitted
                    .center_label_boxes
                    .iter()
                    .any(|b| segment_intersects_aabb(seg, b.aabb))
                    || legend_entries
                        .iter()
                        .any(|&(aabb, _)| segment_intersects_aabb(seg, aabb))
            });
        if hits_non_host {
            leader_intersections.record(|| quote_collision_text(&leader.text));
        }
    }

    let mut reasons = Vec::new();
    if label_pairs.count() > 0 {
        let n = label_pairs.count();
        let unit = if n == 1 { "pair" } else { "pairs" };
        reasons.push(format!(
            "{n} overlapping label {unit}{}",
            label_pairs.suffix()
        ));
    }
    if legend_overlaps.count() > 0 {
        let n = legend_overlaps.count();
        let unit = if n == 1 { "label" } else { "labels" };
        reasons.push(format!(
            "{n} {unit} overlapping legend{}",
            legend_overlaps.suffix()
        ));
    }
    if labels_out_of_bounds.count() > 0 {
        let n = labels_out_of_bounds.count();
        let unit = if n == 1 { "label" } else { "labels" };
        reasons.push(format!(
            "{n} {unit} outside chart bounds{}",
            labels_out_of_bounds.suffix()
        ));
    }
    if legend_out_of_bounds.count() > 0 {
        let n = legend_out_of_bounds.count();
        let unit = if n == 1 {
            "legend entry"
        } else {
            "legend entries"
        };
        reasons.push(format!(
            "{n} {unit} outside chart bounds{}",
            legend_out_of_bounds.suffix()
        ));
    }
    if leader_intersections.count() > 0 {
        let n = leader_intersections.count();
        let unit = if n == 1 { "leader" } else { "leaders" };
        reasons.push(format!(
            "{n} outside {unit} intersecting labels{}",
            leader_intersections.suffix()
        ));
    }
    if emitted.inside_overflows.count() > 0 {
        let n = emitted.inside_overflows.count();
        let unit = if n == 1 { "label" } else { "labels" };
        reasons.push(format!(
            "{n} inside slice {unit} overflowing wedge{}",
            emitted.inside_overflows.suffix()
        ));
    }
    if emitted.center_overflows.count() > 0 {
        let n = emitted.center_overflows.count();
        let unit = if n == 1 { "line" } else { "lines" };
        reasons.push(format!(
            "{n} donut center {unit} overflowing inner radius{}",
            emitted.center_overflows.suffix()
        ));
    }

    if reasons.is_empty() {
        return None;
    }

    Some(ChartDiagnostic {
        code: DiagnosticCode::ChartLabelCollision,
        severity: Severity::Error,
        message: format!("polar chart labels collide ({})", reasons.join(", ")),
    })
}

#[cfg(test)]
mod tests {
    use std::f64::consts::{FRAC_PI_2, TAU};

    use super::{
        PolarDensity, PreparedSlice, SLICE_LABEL_WEIGHT, classify_outside_mask,
        compute_circle_for_mask, format_and_measure_slice_labels, promote_monotonic_outside,
        solve_circle_and_placement,
    };
    use crate::charts::legend::ViewportDensity;
    use crate::charts::polar::geometry::SliceCardinality;
    use crate::charts::polar::{PieSliceInput, PolarCommonInput, accumulate_polar_slices};
    use crate::charts::tests::{bundled_latin_fonts, pt, sample_theme};
    use crate::geometry::{Pt, Rect};
    use crate::spec::{SliceLabelMode, SliceLabelPlacement};
    use crate::text::{TextMeasureStyle, TextShaper};

    fn prepare_test_slices(specs: &[(&str, f64)]) -> Vec<PreparedSlice> {
        let fonts = bundled_latin_fonts();
        let shaper = TextShaper::new(&fonts);
        let theme = sample_theme();
        let family_refs: Vec<&str> = theme.font_families.iter().map(String::as_str).collect();
        let style = TextMeasureStyle {
            families: &family_refs,
            size: theme.typography.regular.value_size,
            weight: SLICE_LABEL_WEIGHT,
            italic: false,
            letter_spacing: Pt::ZERO,
            tnum: true,
        };
        let slices_in: Vec<PieSliceInput> = specs
            .iter()
            .map(|&(label, value)| PieSliceInput {
                label: label.to_owned(),
                value,
                color: None,
            })
            .collect();
        let raw_values: Vec<f64> = slices_in.iter().map(|s| s.value).collect();
        let (total, shares) = accumulate_polar_slices(&raw_values).unwrap();
        let common = PolarCommonInput {
            slices: &slices_in,
            value_fmt: None,
            percent_fmt: None,
            slice_labels: SliceLabelMode::NameAndPercent,
            label_placement: SliceLabelPlacement::Auto,
            legend_loc: None,
            legend_ncol: None,
        };
        let mut missing = Vec::new();
        let measured =
            format_and_measure_slice_labels(&common, &shares, &style, &shaper, &mut missing)
                .unwrap();

        let mut prepared = Vec::with_capacity(slices_in.len());
        let mut cum = 0.0_f64;
        for (idx, (s, lbl)) in slices_in.iter().zip(measured).enumerate() {
            let start_cw = if idx == 0 {
                0.0
            } else {
                (TAU * (cum / total)).clamp(0.0, TAU)
            };
            cum += s.value;
            let end_cw = if idx + 1 == slices_in.len() {
                TAU
            } else {
                (TAU * (cum / total)).clamp(start_cw, TAU)
            };
            let mid_cw = 0.5 * (start_cw + end_cw);
            prepared.push(PreparedSlice {
                idx,
                value: s.value,
                color: theme.series[idx % theme.series.len()],
                start_cw,
                end_cw,
                mid_cw,
                start_theta: start_cw - FRAC_PI_2,
                end_theta: end_cw - FRAC_PI_2,
                mid_theta: mid_cw - FRAC_PI_2,
                label: lbl,
            });
        }
        prepared
    }

    #[test]
    fn step1_shrink_monotonic_promotion_reserves_promoted_hemisphere_in_step2() {
        let prepared = prepare_test_slices(&[
            ("RightStepZeroWideTriggerLabel", 2.0),
            ("MidRight", 18.0),
            ("Core", 62.0),
            ("LP", 18.0),
        ]);

        let plot_box = Rect::new(pt(10.0), pt(10.0), pt(290.0), pt(220.0)).unwrap();
        let density = PolarDensity::for_density(ViewportDensity::Regular);
        let card = SliceCardinality::Multi;

        // Step 0: only slice 0 (`2.0`) fails; both `18.0` slices fit geometrically.
        let (circle_0, _) = compute_circle_for_mask(
            plot_box,
            &prepared,
            &[false, false, false, false],
            None,
            card,
            density,
        );
        let mut step0_mask = classify_outside_mask(&prepared, circle_0, card, density).unwrap();
        promote_monotonic_outside(&prepared, &mut step0_mask);
        assert_eq!(step0_mask, vec![true, false, false, false]);

        // Step 1: reserving right space for slice 0 shrinks circle_1 so slice 1 (`MidRight`, 18.0)
        // fails while slice 3 (`LP`, 18.0, left hemisphere) STILL fits geometrically.
        let (circle_1, _) =
            compute_circle_for_mask(plot_box, &prepared, &step0_mask, None, card, density);
        let raw_step1 = classify_outside_mask(&prepared, circle_1, card, density).unwrap();
        assert_eq!(
            raw_step1,
            vec![true, true, false, false],
            "Step 1 shrink must spill slice 1 while slice 3 still fits geometrically"
        );

        // Monotonic promotion upgrades slice 3 (`18.0 <= 18.0`) onto the left hemisphere.
        let mut promoted_step1 = raw_step1;
        promote_monotonic_outside(&prepared, &mut promoted_step1);
        assert_eq!(promoted_step1, vec![true, true, false, true]);

        // Full solver reserves the promoted left-hemisphere margin in Step 2 (reducing r_outer).
        let solved = solve_circle_and_placement(
            plot_box,
            &prepared,
            None,
            SliceLabelMode::NameAndPercent,
            SliceLabelPlacement::Auto,
            50.0,
            density,
        )
        .unwrap();
        assert_eq!(solved.outside_mask, vec![true, true, false, true]);
        assert!(
            solved.circle.r_outer < circle_1.r_outer,
            "Step 2 must shrink circle to reserve monotonically promoted left-hemisphere slice"
        );
        let (expected_circle, _) = compute_circle_for_mask(
            plot_box,
            &prepared,
            &solved.outside_mask,
            None,
            card,
            density,
        );
        assert_eq!(solved.circle, expected_circle);

        // Tighter plot_box where Step 1 still clears `min_diameter` (50pt) AND slice 3 (`LP`)
        // still fits geometrically inside `tight_c1`, so ONLY Step 1 monotonic promotion adds
        // left-hemisphere reservation and drops diameter below `min_diameter`.
        let tight_box = Rect::new(pt(10.0), pt(10.0), pt(258.0), pt(220.0)).unwrap();
        let (tight_c0, _) = compute_circle_for_mask(
            tight_box,
            &prepared,
            &[false, false, false, false],
            None,
            card,
            density,
        );
        let mut tight_step0 = classify_outside_mask(&prepared, tight_c0, card, density).unwrap();
        promote_monotonic_outside(&prepared, &mut tight_step0);
        assert_eq!(tight_step0, vec![true, false, false, false]);

        let (tight_c1, tight_d1) =
            compute_circle_for_mask(tight_box, &prepared, &tight_step0, None, card, density);
        assert!(
            tight_d1 >= 50.0,
            "Step 1 diameter ({tight_d1}) must clear min_diameter before Step 2 left reservation"
        );
        let tight_raw_step1 = classify_outside_mask(&prepared, tight_c1, card, density).unwrap();
        assert_eq!(
            tight_raw_step1,
            vec![true, true, false, false],
            "slice 3 (`LP`) must still fit geometrically at tight_box Step 1 so only monotonic promotion spills it"
        );
        let tight_solved = solve_circle_and_placement(
            tight_box,
            &prepared,
            None,
            SliceLabelMode::NameAndPercent,
            SliceLabelPlacement::Auto,
            50.0,
            density,
        )
        .unwrap();
        assert!(
            tight_solved.diameter < 50.0,
            "Step 2 reservation for monotonically promoted left slice must drop diameter below min_diameter (got {})",
            tight_solved.diameter
        );
    }

    #[test]
    fn step2_shrink_monotonic_promotion_covers_same_circle_and_all_outside_fallback() {
        let density = PolarDensity::for_density(ViewportDensity::Regular);
        let card = SliceCardinality::Multi;

        // (a) Same-circle Step 2 promotion (`circle_final == circle_2`):
        // Slice 0 (`2%`, right, wide) fails Step 0; Step 1 shrinks the circle so Slice 4 (`14%`,
        // left) fails while both `18%` slices still fit; Step 2 reserves left + right so Slice 1
        // (`18%`, right, `"MidRight"`) fails while equal-share Slice 2 (`18%`, right, `"S"`)
        // still fits geometrically. Because both `18%` labels are narrower than Slice 0 on the
        // right hemisphere, `circle_final == circle_2` and Step 2 monotonic promotion returns a
        // monotonic `1in/4out` mask instead of a non-monotonic `2in/3out` mask.
        let same_circle_slices = prepare_test_slices(&[
            ("RightStepZeroWideTriggerLabel", 2.0),
            ("MidRight", 18.0),
            ("S", 18.0),
            ("Core", 48.0),
            ("LeftStepOne", 14.0),
        ]);
        let box_a = Rect::new(pt(10.0), pt(10.0), pt(360.0), pt(260.0)).unwrap();
        let (c0_a, _) =
            compute_circle_for_mask(box_a, &same_circle_slices, &[false; 5], None, card, density);
        let mut s0_a = classify_outside_mask(&same_circle_slices, c0_a, card, density).unwrap();
        promote_monotonic_outside(&same_circle_slices, &mut s0_a);
        assert_eq!(s0_a, vec![true, false, false, false, false]);

        let (c1_a, _) =
            compute_circle_for_mask(box_a, &same_circle_slices, &s0_a, None, card, density);
        let mut s1_a = classify_outside_mask(&same_circle_slices, c1_a, card, density).unwrap();
        for (slot, &prev) in s1_a.iter_mut().zip(&s0_a) {
            *slot |= prev;
        }
        promote_monotonic_outside(&same_circle_slices, &mut s1_a);
        assert_eq!(s1_a, vec![true, false, false, false, true]);

        let (c2_a, _) =
            compute_circle_for_mask(box_a, &same_circle_slices, &s1_a, None, card, density);
        let mut raw_s2_a = classify_outside_mask(&same_circle_slices, c2_a, card, density).unwrap();
        for (slot, &prev) in raw_s2_a.iter_mut().zip(&s1_a) {
            *slot |= prev;
        }
        assert_eq!(
            raw_s2_a,
            vec![true, true, false, false, true],
            "Step 2 raw classification must spill slice 1 while equal-share slice 2 still fits"
        );
        let (c_raw_a, _) =
            compute_circle_for_mask(box_a, &same_circle_slices, &raw_s2_a, None, card, density);
        assert_eq!(c_raw_a, c2_a);

        let solved_a = solve_circle_and_placement(
            box_a,
            &same_circle_slices,
            None,
            SliceLabelMode::NameAndPercent,
            SliceLabelPlacement::Auto,
            50.0,
            density,
        )
        .unwrap();
        assert_eq!(
            solved_a.outside_mask,
            vec![true, true, true, false, true],
            "Step 2 monotonic promotion must promote equal-share slice 2 onto the same circle"
        );
        assert_eq!(solved_a.circle, c2_a);

        // (b) Cross-hemisphere Step 2 promotion (`circle_final != circle_2` -> `all_outside`):
        // Slice 0 (`2%`, right, short `"R0"`) fails Step 0; Step 1 shrinks slightly so wider
        // Slice 2 (`16%`, right near 5:30 o'clock, `"RightStepOneWide"`) fails; Step 2
        // reserves Slice 2's wider right label so Slice 1 (`18%`, right, `"MidRight"`, narrower
        // than Slice 2) fails while equal-share Slice 4 (`18%`, unreserved left hemisphere, `"LP"`)
        // still fits. Without Step 2 monotonic promotion, `raw_s2_b` has `circle_final == c2_b`
        // and would return a non-monotonic mask; WITH Step 2 monotonic promotion, promoting `"LP"`
        // enlarges left reservation (`circle_final != c2_b`) and triggers the bounded `all_outside`
        // fallback.
        let fallback_slices = prepare_test_slices(&[
            ("R0", 2.0),
            ("MidRight", 18.0),
            ("RightStepOneWide", 16.0),
            ("Core", 46.0),
            ("LP", 18.0),
        ]);
        let box_b = Rect::new(pt(10.0), pt(10.0), pt(270.0), pt(260.0)).unwrap();
        let (c0_b, _) =
            compute_circle_for_mask(box_b, &fallback_slices, &[false; 5], None, card, density);
        let mut s0_b = classify_outside_mask(&fallback_slices, c0_b, card, density).unwrap();
        promote_monotonic_outside(&fallback_slices, &mut s0_b);
        assert_eq!(s0_b, vec![true, false, false, false, false]);

        let (c1_b, _) =
            compute_circle_for_mask(box_b, &fallback_slices, &s0_b, None, card, density);
        let mut s1_b = classify_outside_mask(&fallback_slices, c1_b, card, density).unwrap();
        for (slot, &prev) in s1_b.iter_mut().zip(&s0_b) {
            *slot |= prev;
        }
        promote_monotonic_outside(&fallback_slices, &mut s1_b);
        assert_eq!(s1_b, vec![true, false, true, false, false]);

        let (c2_b, _) =
            compute_circle_for_mask(box_b, &fallback_slices, &s1_b, None, card, density);
        let mut raw_s2_b = classify_outside_mask(&fallback_slices, c2_b, card, density).unwrap();
        for (slot, &prev) in raw_s2_b.iter_mut().zip(&s1_b) {
            *slot |= prev;
        }
        assert_eq!(
            raw_s2_b,
            vec![true, true, true, false, false],
            "Step 2 raw classification must spill right slice 1 while left peer slice 4 still fits"
        );
        let (c_raw_b, _) =
            compute_circle_for_mask(box_b, &fallback_slices, &raw_s2_b, None, card, density);
        assert_eq!(
            c_raw_b, c2_b,
            "without Step 2 monotonic promotion, raw_s2_b would falsely reuse c2_b non-monotonically"
        );

        let solved_b = solve_circle_and_placement(
            box_b,
            &fallback_slices,
            None,
            SliceLabelMode::NameAndPercent,
            SliceLabelPlacement::Auto,
            50.0,
            density,
        )
        .unwrap();
        assert_eq!(
            solved_b.outside_mask,
            vec![true, true, true, true, true],
            "cross-hemisphere Step 2 monotonic promotion must fall back cleanly to all_outside"
        );
        let (expected_all_b, _) =
            compute_circle_for_mask(box_b, &fallback_slices, &[true; 5], None, card, density);
        assert_eq!(solved_b.circle, expected_all_b);
        assert!(solved_b.circle.r_outer < c2_b.r_outer);
    }

    #[test]
    fn detect_polar_label_collisions_formats_all_seven_clauses_and_caps_at_three() {
        use super::{
            EmittedPolarLabels, PolarCenterLabelBox, PolarOutsideLeader, PolarSliceLabelBox,
            detect_polar_label_collisions,
        };
        use crate::charts::legend::ExternalLegendBox;
        use crate::charts::marks::{Aabb, Segment2D};
        use crate::charts::scene::{ChartViewport, CollisionDetailList, quote_collision_text};
        use crate::diagnostic::{DiagnosticCode, Severity};

        let vp = ChartViewport::new(pt(300.0), pt(200.0)).unwrap();

        // 1. Exercise all 7 clauses simultaneously and verify host slice leader is NOT self-flagged.
        let mut inside_overflows = CollisionDetailList::default();
        inside_overflows.record(|| quote_collision_text("Tiny 1%"));
        let mut center_overflows = CollisionDetailList::default();
        center_overflows.record(|| quote_collision_text("$1,234M"));
        center_overflows.record(|| quote_collision_text("Total ARR"));

        let emitted = EmittedPolarLabels {
            leader_primitives: Vec::new(),
            text_primitives: Vec::new(),
            slice_label_boxes: vec![
                // Pair: "Core 55%" vs "Cloud 30%"
                PolarSliceLabelBox {
                    slice_idx: 0,
                    text: "Core 55%".to_owned(),
                    aabb: Aabb::from_ltrb(20.0, 20.0, 70.0, 32.0),
                },
                PolarSliceLabelBox {
                    slice_idx: 1,
                    text: "Cloud 30%".to_owned(),
                    aabb: Aabb::from_ltrb(60.0, 24.0, 110.0, 36.0),
                },
                // Overlaps external legend entry at [140..190, 150..162]
                PolarSliceLabelBox {
                    slice_idx: 2,
                    text: "NearLegend 15%".to_owned(),
                    aabb: Aabb::from_ltrb(145.0, 152.0, 185.0, 164.0),
                },
                // Outside viewport right edge
                PolarSliceLabelBox {
                    slice_idx: 3,
                    text: "Clipped 5%".to_owned(),
                    aabb: Aabb::from_ltrb(285.0, 80.0, 320.0, 92.0),
                },
            ],
            center_label_boxes: vec![PolarCenterLabelBox {
                text: "$1,234M".to_owned(),
                aabb: Aabb::from_ltrb(130.0, 92.0, 170.0, 104.0),
            }],
            outside_leaders: vec![
                // Intersects ONLY its own host slice_idx 0 box -> must NOT be flagged.
                PolarOutsideLeader {
                    slice_idx: 0,
                    text: "Core 55%".to_owned(),
                    segments: vec![Segment2D {
                        x1: 25.0,
                        y1: 25.0,
                        x2: 45.0,
                        y2: 25.0,
                    }],
                },
                // Intersects center label box -> must be flagged with `leader.text`.
                PolarOutsideLeader {
                    slice_idx: 4,
                    text: "Spoke 8%".to_owned(),
                    segments: vec![Segment2D {
                        x1: 120.0,
                        y1: 98.0,
                        x2: 180.0,
                        y2: 98.0,
                    }],
                },
            ],
            inside_overflows,
            center_overflows,
        };
        let ext_legends = vec![
            ExternalLegendBox {
                rect: Rect::new(pt(140.0), pt(150.0), pt(50.0), pt(12.0)).unwrap(),
                label: "InBounds".to_owned(),
            },
            ExternalLegendBox {
                rect: Rect::new(pt(275.0), pt(170.0), pt(45.0), pt(12.0)).unwrap(),
                label: "Wide Legend Entry".to_owned(),
            },
        ];

        let diag = detect_polar_label_collisions(vp, &emitted, &ext_legends)
            .expect("expected CHART_LABEL_COLLISION across all 7 polar clauses");
        assert_eq!(diag.code, DiagnosticCode::ChartLabelCollision);
        assert_eq!(diag.severity, Severity::Error);
        assert_eq!(
            diag.message,
            concat!(
                "polar chart labels collide (",
                "1 overlapping label pair [\"Core 55%\" vs \"Cloud 30%\"], ",
                "1 label overlapping legend [\"NearLegend 15%\"], ",
                "1 label outside chart bounds [\"Clipped 5%\"], ",
                "1 legend entry outside chart bounds [\"Wide Legend Entry\"], ",
                "1 outside leader intersecting labels [\"Spoke 8%\"], ",
                "1 inside slice label overflowing wedge [\"Tiny 1%\"], ",
                "2 donut center lines overflowing inner radius [\"$1,234M\", \"Total ARR\"]",
                ")",
            )
        );

        // 2. Cap > 3 items with `, +<rest> more` on legend OOB and label pairs.
        let empty_emitted = EmittedPolarLabels {
            leader_primitives: Vec::new(),
            text_primitives: Vec::new(),
            slice_label_boxes: (0..4)
                .map(|i| PolarSliceLabelBox {
                    slice_idx: i,
                    text: format!("S{i}"),
                    aabb: Aabb::from_ltrb(20.0, 20.0, 50.0, 30.0),
                })
                .collect(),
            center_label_boxes: Vec::new(),
            outside_leaders: Vec::new(),
            inside_overflows: CollisionDetailList::default(),
            center_overflows: CollisionDetailList::default(),
        };
        let four_oob_legends: Vec<ExternalLegendBox> = (0..4)
            .map(|i| ExternalLegendBox {
                rect: Rect::new(pt(290.0), pt(10.0 + (i as f32) * 16.0), pt(30.0), pt(10.0))
                    .unwrap(),
                label: format!("E{i}"),
            })
            .collect();
        let capped = detect_polar_label_collisions(vp, &empty_emitted, &four_oob_legends)
            .expect("expected capped polar collision");
        assert_eq!(
            capped.message,
            concat!(
                "polar chart labels collide (",
                "6 overlapping label pairs [\"S0\" vs \"S1\", \"S0\" vs \"S2\", \"S0\" vs \"S3\", +3 more], ",
                "4 legend entries outside chart bounds [\"E0\", \"E1\", \"E2\", +1 more]",
                ")",
            )
        );
    }
}
