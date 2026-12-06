//! Pure-Rust Cartesian overlay marks (`referenceLine`, `callout`) and shared collision/geometry engine.

mod collision;
mod geom;
mod render;
mod scoring;

use crate::charts::cartesian::CartesianPlotContext;
use crate::charts::scales::{normalize_f64_zero, validate_chart_text};
use crate::charts::scene::{ChartClipState, ChartError};
use crate::geometry::Rect;
use crate::spec::{Rgba, StrokeStyle};

use self::collision::detect_chart_label_collisions;
pub(crate) use self::geom::{Aabb, Segment2D, SeriesObstacles};
#[cfg(test)]
pub(crate) use self::geom::{
    segment_interior_overlap_length, segment_intersects_aabb, segments_intersect,
};
pub(crate) use self::render::ref_line_stroke_width_pt;
use self::render::render_overlay_marks;
pub(crate) use self::scoring::{
    LabelSlotScore, compute_hard_overlap_area, compute_series_overlap_score, emit_label_backdrop,
    expand_label_backdrop, score_label_slot,
};

/// Bound value-axis reference-line overlay mark (horizontal on vertical charts, vertical on
/// horizontal charts).
#[derive(Debug, Clone, PartialEq)]
pub struct ReferenceLineMark {
    pub value: f64,
    pub label: Option<String>,
    pub color: Option<Rgba>,
    pub line_style: Option<StrokeStyle>,
}

/// Bound targeted point callout overlay mark anchored at `(category_index, value)` on vertical
/// charts and transposed to `(value, category_index)` on horizontal charts.
#[derive(Debug, Clone, PartialEq)]
pub struct CalloutMark {
    pub category_index: usize,
    pub value: f64,
    pub text: String,
    pub color: Option<Rgba>,
}

/// Bound Cartesian chart overlay mark.
#[derive(Debug, Clone, PartialEq)]
pub enum ChartMark {
    ReferenceLine(ReferenceLineMark),
    Callout(CalloutMark),
}

/// Overlay mark rendering summary consumed by unified collision diagnostics.
#[derive(Debug, Clone, Default)]
pub(super) struct OverlayMarksOutcome {
    pub ref_label_boxes: Vec<Rect>,
    pub callout_overlap_count: usize,
    pub callout_out_of_bounds_count: usize,
    pub clip_state: ChartClipState,
}

/// Collects normalized finite value-axis domain values from all overlay marks.
pub fn collect_mark_domain_values(marks: &[ChartMark]) -> Result<Vec<f64>, ChartError> {
    let mut out = Vec::with_capacity(marks.len());
    for (idx, mark) in marks.iter().enumerate() {
        let val = match mark {
            ChartMark::ReferenceLine(rl) => rl.value,
            ChartMark::Callout(co) => co.value,
        };
        if !val.is_finite() {
            return Err(ChartError::InvalidInput {
                field: "marks",
                message: format!("marks[{idx}].value must be finite (got {val})"),
            });
        }
        out.push(normalize_f64_zero(val));
    }
    Ok(out)
}

/// Validates programmatic `ChartMark` entries against `category_count` and text hygiene rules.
pub(crate) fn validate_marks(marks: &[ChartMark], category_count: usize) -> Result<(), ChartError> {
    for (idx, mark) in marks.iter().enumerate() {
        match mark {
            ChartMark::ReferenceLine(rl) => {
                if !rl.value.is_finite() {
                    return Err(ChartError::InvalidInput {
                        field: "marks",
                        message: format!("marks[{idx}].value must be finite (got {})", rl.value),
                    });
                }
                if let Some(label) = &rl.label {
                    validate_chart_text("marks", &format!("marks[{idx}].label"), label)?;
                }
            }
            ChartMark::Callout(co) => {
                if co.category_index >= category_count {
                    return Err(ChartError::InvalidInput {
                        field: "marks",
                        message: format!(
                            "marks[{idx}].category_index ({}) out of range for {category_count} categories",
                            co.category_index
                        ),
                    });
                }
                if !co.value.is_finite() {
                    return Err(ChartError::InvalidInput {
                        field: "marks",
                        message: format!("marks[{idx}].value must be finite (got {})", co.value),
                    });
                }
                validate_chart_text("marks", &format!("marks[{idx}].text"), &co.text)?;
            }
        }
    }
    Ok(())
}

/// Whether the active value axis uses auto-solved or explicit caller bounds (`yLim` / `xLim`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum AxisLimitKind {
    Auto,
    Explicit,
}

impl AxisLimitKind {
    pub(crate) const fn from_explicit(explicit_lim: Option<(f64, f64)>) -> Self {
        match explicit_lim {
            Some(_) => Self::Explicit,
            None => Self::Auto,
        }
    }
}

/// Renders overlay marks, propagates explicit-limit `ChartClipState::Clipped`, and appends any
/// resulting `CHART_LABEL_COLLISION` diagnostic onto `ctx`.
pub(crate) fn finalize_overlay_marks_and_collisions(
    ctx: &mut CartesianPlotContext<'_>,
    marks: &[ChartMark],
    limit_kind: AxisLimitKind,
    collision_prefix: &str,
    primary_label_boxes: &[Rect],
    series_obstacles: &SeriesObstacles,
) -> Result<(), ChartError> {
    let marks_outcome = render_overlay_marks(ctx, marks, primary_label_boxes, series_obstacles)?;
    match limit_kind {
        AxisLimitKind::Explicit => match marks_outcome.clip_state {
            ChartClipState::Clipped => ctx.clip_state = ChartClipState::Clipped,
            ChartClipState::Unclipped => {}
        },
        AxisLimitKind::Auto => {}
    }
    if let Some(collision_diag) =
        detect_chart_label_collisions(ctx, collision_prefix, primary_label_boxes, &marks_outcome)
    {
        ctx.diagnostics.push(collision_diag);
    }
    Ok(())
}
