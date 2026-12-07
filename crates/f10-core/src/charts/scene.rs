//! Backend-neutral chart scene primitives, viewport, markers, and error/diagnostic types.

use crate::diagnostic::{DiagnosticCode, Severity};
use crate::format::FormatError;
use crate::geometry::{GeometryError, GeometryErrorKind, Point, Pt, Rect, Size};
pub use crate::spec::ChartMarkerShape;
use crate::spec::{Rgba, StrokeStyle};
use crate::text::MeasuredText;

/// Half-arm thickness ratio relative to unscaled radius for `ChartMarkerShape::Plus`.
const PLUS_HALF_ARM_RATIO: f64 = 0.42;
const SQUARE_OPTICAL_SCALE: f64 = 0.90;
const POINTED_OPTICAL_SCALE: f64 = 1.15;

/// Maximum optical scale multiplier across all `ChartMarkerShape` variants.
pub(crate) const MAX_MARKER_OPTICAL_SCALE: f64 = POINTED_OPTICAL_SCALE;

/// Returns the optically area-balanced half-extent for `shape` at nominal `radius`.
pub(crate) fn marker_optical_half_extent(shape: ChartMarkerShape, radius: f64) -> f64 {
    match shape {
        ChartMarkerShape::Circle => radius,
        ChartMarkerShape::Square => radius * SQUARE_OPTICAL_SCALE,
        ChartMarkerShape::Diamond
        | ChartMarkerShape::TriangleUp
        | ChartMarkerShape::TriangleDown
        | ChartMarkerShape::Plus => radius * POINTED_OPTICAL_SCALE,
    }
}

/// Structured fail-fast error returned on invalid programmatic chart inputs or themes.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum ChartError {
    #[error("invalid chart geometry: {0}")]
    Geometry(#[from] GeometryError),
    #[error("chart format error: {0}")]
    Format(#[from] FormatError),
    #[error("invalid chart theme: {message}")]
    InvalidTheme { message: String },
    #[error("invalid chart parameter `{field}`: {message}")]
    InvalidInput {
        field: &'static str,
        message: String,
    },
}

/// Non-negative physical chart viewport in PostScript points (`1pt = 1/72in`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ChartViewport {
    size: Size,
}

impl ChartViewport {
    /// Constructs a `ChartViewport`, rejecting negative `width` or `height`.
    pub fn new(width: Pt, height: Pt) -> Result<Self, GeometryError> {
        Ok(Self {
            size: Size::new(width, height)?,
        })
    }

    pub const fn from_size(size: Size) -> Self {
        Self { size }
    }

    pub const fn width(self) -> Pt {
        self.size.width()
    }

    pub const fn height(self) -> Pt {
        self.size.height()
    }

    pub const fn size(self) -> Size {
        self.size
    }
}

/// Stroke style shared across chart vector primitives.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChartStroke {
    pub color: Rgba,
    pub width: Pt,
    pub style: StrokeStyle,
}

/// Typed vector path segment command in top-left `pt` coordinates.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PathCommand {
    MoveTo(Point),
    LineTo(Point),
    QuadTo {
        ctrl: Point,
        to: Point,
    },
    CubicTo {
        ctrl1: Point,
        ctrl2: Point,
        to: Point,
    },
    Close,
}

/// Horizontal text anchor for `ChartText`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ChartTextAnchor {
    Start,
    Middle,
    End,
}

/// Vertical baseline anchor for `ChartText` resolved via `resolve_baseline_y`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ChartTextBaseline {
    Alphabetic,
    CapCenter,
    Hanging,
}

/// Positioned single-style chart text primitive shaped against `ChartScene.font_families`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChartText {
    pub content: String,
    pub position: Point,
    pub anchor: ChartTextAnchor,
    pub baseline: ChartTextBaseline,
    pub size: Pt,
    pub weight: u16,
    pub italic: bool,
    pub tnum: bool,
    pub color: Rgba,
}

/// Backend-neutral vector and text primitive inside `ChartScene`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChartPrimitive {
    Rect {
        rect: Rect,
        radius: Pt,
        fill: Option<Rgba>,
        stroke: Option<ChartStroke>,
    },
    Line {
        start: Point,
        end: Point,
        stroke: ChartStroke,
    },
    Path {
        commands: Vec<PathCommand>,
        fill: Option<Rgba>,
        stroke: Option<ChartStroke>,
    },
    Polygon {
        points: Vec<Point>,
        fill: Option<Rgba>,
        stroke: Option<ChartStroke>,
    },
    Circle {
        center: Point,
        radius: Pt,
        fill: Option<Rgba>,
        stroke: Option<ChartStroke>,
    },
    ClipRect {
        rect: Rect,
        children: Vec<ChartPrimitive>,
    },
    Text(ChartText),
}

/// Viewport compactness classification derived strictly (`<`) from `ChartCompactThresholds`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum ChartCompactMode {
    #[default]
    Regular,
    Narrow,
    Short,
    NarrowAndShort,
}

/// Explicit `yLim` / `xLim` value-axis clipping state for rendered chart geometry.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum ChartClipState {
    #[default]
    Unclipped,
    Clipped,
}

/// Pure backend-neutral vector chart output in viewport-local top-left `pt` coordinates.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChartScene {
    pub viewport: ChartViewport,
    pub plot_box: Rect,
    pub font_families: Vec<String>,
    pub primitives: Vec<ChartPrimitive>,
    pub compact_mode: ChartCompactMode,
    pub clip_state: ChartClipState,
}

/// Chart-local diagnostic lifted 1:1 into `Diagnostic` by Pass 3 layout.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChartDiagnostic {
    pub code: DiagnosticCode,
    pub severity: Severity,
    pub message: String,
}

/// Complete chart render output pairing vector scene and collected diagnostics.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChartOutput {
    pub scene: ChartScene,
    pub diagnostics: Vec<ChartDiagnostic>,
}

/// Resolves a `ChartText` vertical anchor `y` to its alphabetic baseline `y` in top-left `pt`.
pub fn resolve_baseline_y(y: Pt, cap_height: Pt, baseline: ChartTextBaseline) -> Pt {
    let offset = match baseline {
        ChartTextBaseline::Alphabetic => 0.0_f64,
        ChartTextBaseline::CapCenter => 0.5_f64 * f64::from(cap_height.get()),
        ChartTextBaseline::Hanging => f64::from(cap_height.get()),
    };
    let resolved = f64::from(y.get()) + offset;
    pt_from_f64_saturated(resolved)
}

/// Lightweight text box metrics used for chart label AABB geometry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct TextBoxMetrics {
    pub width: Pt,
    pub ascent: Pt,
    pub descent: Pt,
    pub cap_height: Pt,
}

impl TextBoxMetrics {
    pub(crate) const fn from_measured(measured: &MeasuredText) -> Self {
        Self {
            width: measured.width,
            ascent: measured.ascent,
            descent: measured.descent,
            cap_height: measured.cap_height,
        }
    }
}

/// Computes the axis-aligned bounding `Rect` for a positioned `ChartText` anchor and measured metrics.
pub(crate) fn chart_text_aabb(
    position: Point,
    anchor: ChartTextAnchor,
    baseline: ChartTextBaseline,
    metrics: TextBoxMetrics,
) -> Result<Rect, ChartError> {
    let x = f64::from(position.x.get());
    let w = f64::from(metrics.width.get());
    let left = match anchor {
        ChartTextAnchor::Start => x,
        ChartTextAnchor::Middle => x - 0.5 * w,
        ChartTextAnchor::End => x - w,
    };
    let baseline_y = f64::from(resolve_baseline_y(position.y, metrics.cap_height, baseline).get());
    let asc = f64::from(metrics.ascent.get()).max(f64::from(metrics.cap_height.get()));
    let desc = f64::from(metrics.descent.get());
    let top = baseline_y - asc;
    let height = (asc + desc).max(0.0);
    Ok(Rect::new(
        pt_from_f64("text_aabb.x", left)?,
        pt_from_f64("text_aabb.y", top)?,
        pt_non_neg_from_f64("text_aabb.width", w)?,
        pt_non_neg_from_f64("text_aabb.height", height)?,
    )?)
}

/// Lowers a `ChartMarkerShape` at `center` with positive `radius` into a typed `ChartPrimitive`.
pub fn marker_primitive(
    shape: ChartMarkerShape,
    center: Point,
    radius: Pt,
    fill: Rgba,
    stroke: Option<ChartStroke>,
) -> Result<ChartPrimitive, ChartError> {
    marker_primitive_opt_fill(shape, center, radius, Some(fill), stroke)
}

/// Lowers a `ChartMarkerShape` with optional `fill` (supporting hollow stroked legend swatches).
pub(crate) fn marker_primitive_opt_fill(
    shape: ChartMarkerShape,
    center: Point,
    radius: Pt,
    fill: Option<Rgba>,
    stroke: Option<ChartStroke>,
) -> Result<ChartPrimitive, ChartError> {
    if !radius.is_positive() {
        return Err(ChartError::Geometry(GeometryError {
            field: "radius",
            value: radius.get(),
            kind: GeometryErrorKind::NonPositive,
        }));
    }
    if let Some(stroke_spec) = stroke
        && !stroke_spec.width.is_positive()
    {
        return Err(ChartError::Geometry(GeometryError {
            field: "stroke.width",
            value: stroke_spec.width.get(),
            kind: GeometryErrorKind::NonPositive,
        }));
    }

    let cx = f64::from(center.x.get());
    let cy = f64::from(center.y.get());
    let r = f64::from(radius.get());
    let ext = marker_optical_half_extent(shape, r);

    match shape {
        ChartMarkerShape::Circle => Ok(ChartPrimitive::Circle {
            center,
            radius,
            fill,
            stroke,
        }),
        ChartMarkerShape::Square => {
            let side = pt_non_neg_from_f64("marker.side", 2.0 * ext)?;
            let rect = Rect::new(
                pt_from_f64("marker.x", cx - ext)?,
                pt_from_f64("marker.y", cy - ext)?,
                side,
                side,
            )?;
            Ok(ChartPrimitive::Rect {
                rect,
                radius: Pt::ZERO,
                fill,
                stroke,
            })
        }
        ChartMarkerShape::Diamond => {
            let points = vec![
                point_from_f64("marker", cx, cy - ext)?,
                point_from_f64("marker", cx + ext, cy)?,
                point_from_f64("marker", cx, cy + ext)?,
                point_from_f64("marker", cx - ext, cy)?,
            ];
            Ok(ChartPrimitive::Polygon {
                points,
                fill,
                stroke,
            })
        }
        ChartMarkerShape::TriangleUp => {
            let dx = ext * 3.0_f64.sqrt() * 0.5;
            let dy_base = ext * 0.5;
            let points = vec![
                point_from_f64("marker", cx, cy - ext)?,
                point_from_f64("marker", cx + dx, cy + dy_base)?,
                point_from_f64("marker", cx - dx, cy + dy_base)?,
            ];
            Ok(ChartPrimitive::Polygon {
                points,
                fill,
                stroke,
            })
        }
        ChartMarkerShape::TriangleDown => {
            let dx = ext * 3.0_f64.sqrt() * 0.5;
            let dy_base = ext * 0.5;
            let points = vec![
                point_from_f64("marker", cx, cy + ext)?,
                point_from_f64("marker", cx - dx, cy - dy_base)?,
                point_from_f64("marker", cx + dx, cy - dy_base)?,
            ];
            Ok(ChartPrimitive::Polygon {
                points,
                fill,
                stroke,
            })
        }
        ChartMarkerShape::Plus => {
            let t = r * PLUS_HALF_ARM_RATIO;
            let points = vec![
                point_from_f64("marker", cx - t, cy - ext)?,
                point_from_f64("marker", cx + t, cy - ext)?,
                point_from_f64("marker", cx + t, cy - t)?,
                point_from_f64("marker", cx + ext, cy - t)?,
                point_from_f64("marker", cx + ext, cy + t)?,
                point_from_f64("marker", cx + t, cy + t)?,
                point_from_f64("marker", cx + t, cy + ext)?,
                point_from_f64("marker", cx - t, cy + ext)?,
                point_from_f64("marker", cx - t, cy + t)?,
                point_from_f64("marker", cx - ext, cy + t)?,
                point_from_f64("marker", cx - ext, cy - t)?,
                point_from_f64("marker", cx - t, cy - t)?,
            ];
            Ok(ChartPrimitive::Polygon {
                points,
                fill,
                stroke,
            })
        }
    }
}

pub(crate) fn pt_from_f64(field: &'static str, value: f64) -> Result<Pt, ChartError> {
    if !value.is_finite() || value.abs() > f64::from(f32::MAX) {
        return Err(ChartError::Geometry(GeometryError {
            field,
            value: value as f32,
            kind: GeometryErrorKind::NonFinite,
        }));
    }
    Ok(Pt::new(field, value as f32)?)
}

pub(crate) fn pt_non_neg_from_f64(field: &'static str, value: f64) -> Result<Pt, ChartError> {
    if !value.is_finite() || value.abs() > f64::from(f32::MAX) {
        return Err(ChartError::Geometry(GeometryError {
            field,
            value: value as f32,
            kind: GeometryErrorKind::NonFinite,
        }));
    }
    Ok(Pt::non_negative(field, value as f32)?)
}

pub(crate) fn point_from_f64(field: &'static str, x: f64, y: f64) -> Result<Point, ChartError> {
    Ok(Point {
        x: pt_from_f64(field, x)?,
        y: pt_from_f64(field, y)?,
    })
}

fn pt_from_f64_saturated(value: f64) -> Pt {
    if !value.is_finite() {
        return Pt::ZERO;
    }
    let clamped = value.clamp(-f64::from(f32::MAX), f64::from(f32::MAX)) as f32;
    Pt::new("y", clamped).unwrap_or(Pt::ZERO)
}

#[cfg(test)]
mod tests {
    use crate::charts::scene::{
        ChartError, ChartMarkerShape, ChartPrimitive, ChartStroke, ChartTextBaseline,
        ChartViewport, marker_primitive, resolve_baseline_y,
    };
    use crate::geometry::{GeometryError, GeometryErrorKind, Point, Pt, Size};
    use crate::spec::{Rgba, StrokeStyle};

    fn pt(v: f32) -> Pt {
        Pt::new("test", v).unwrap()
    }

    const INK: Rgba = Rgba {
        r: 17,
        g: 24,
        b: 39,
        a: 255,
    };
    const HALO: Rgba = Rgba {
        r: 255,
        g: 255,
        b: 255,
        a: 255,
    };

    #[test]
    fn viewport_enforces_non_negative_dimensions_and_allows_zero() {
        let zero = ChartViewport::new(Pt::ZERO, Pt::ZERO).unwrap();
        assert_eq!(zero.width(), Pt::ZERO);
        assert_eq!(zero.height(), Pt::ZERO);
        assert_eq!(zero.size(), Size::ZERO);

        let vp = ChartViewport::from_size(Size::new(pt(320.0), pt(180.0)).unwrap());
        assert_eq!(vp.width(), pt(320.0));
        assert_eq!(vp.height(), pt(180.0));

        assert_eq!(
            ChartViewport::new(pt(-1.0), pt(100.0)).unwrap_err(),
            GeometryError {
                field: "width",
                value: -1.0,
                kind: GeometryErrorKind::Negative,
            }
        );
        assert_eq!(
            ChartViewport::new(pt(100.0), pt(-0.5)).unwrap_err(),
            GeometryError {
                field: "height",
                value: -0.5,
                kind: GeometryErrorKind::Negative,
            }
        );
    }

    #[test]
    fn scenario_3_resolve_baseline_y_matches_exact_cap_height_offsets() {
        let y = pt(100.0);
        let cap = pt(7.0);

        assert_eq!(
            resolve_baseline_y(y, cap, ChartTextBaseline::Alphabetic),
            pt(100.0)
        );
        assert_eq!(
            resolve_baseline_y(y, cap, ChartTextBaseline::CapCenter),
            pt(103.5)
        );
        assert_eq!(
            resolve_baseline_y(y, cap, ChartTextBaseline::Hanging),
            pt(107.0)
        );
    }

    #[test]
    fn scenario_3_marker_primitive_lowers_all_six_distinct_shapes_and_rejects_bad_radius() {
        let center = Point {
            x: pt(50.0),
            y: pt(60.0),
        };
        let radius = pt(4.0);
        let stroke = Some(ChartStroke {
            color: HALO,
            width: pt(1.0),
            style: StrokeStyle::Solid,
        });

        let circle =
            marker_primitive(ChartMarkerShape::Circle, center, radius, INK, stroke).unwrap();
        assert!(matches!(
            circle,
            ChartPrimitive::Circle {
                center: c,
                radius: r,
                fill: Some(INK),
                stroke: s,
            } if c == center && r == radius && s == stroke
        ));

        let square =
            marker_primitive(ChartMarkerShape::Square, center, radius, INK, stroke).unwrap();
        let sq_ext = 4.0_f64 * 0.90;
        assert!(matches!(
            square,
            ChartPrimitive::Rect {
                rect,
                radius: r,
                fill: Some(INK),
                stroke: s,
            } if rect.x() == pt((50.0 - sq_ext) as f32)
                && rect.y() == pt((60.0 - sq_ext) as f32)
                && rect.width() == pt((2.0 * sq_ext) as f32)
                && rect.height() == pt((2.0 * sq_ext) as f32)
                && r == Pt::ZERO
                && s == stroke
        ));

        let diamond =
            marker_primitive(ChartMarkerShape::Diamond, center, radius, INK, stroke).unwrap();
        let tri_up =
            marker_primitive(ChartMarkerShape::TriangleUp, center, radius, INK, stroke).unwrap();
        let tri_down =
            marker_primitive(ChartMarkerShape::TriangleDown, center, radius, INK, stroke).unwrap();
        let plus = marker_primitive(ChartMarkerShape::Plus, center, radius, INK, stroke).unwrap();

        let pointed_ext = 4.0_f64 * 1.15;
        match &diamond {
            ChartPrimitive::Polygon { points, .. } => {
                assert_eq!(points.len(), 4);
                assert_eq!(
                    points[0],
                    Point {
                        x: pt(50.0),
                        y: pt((60.0 - pointed_ext) as f32)
                    }
                );
                assert_eq!(
                    points[1],
                    Point {
                        x: pt((50.0 + pointed_ext) as f32),
                        y: pt(60.0)
                    }
                );
                assert_eq!(
                    points[2],
                    Point {
                        x: pt(50.0),
                        y: pt((60.0 + pointed_ext) as f32)
                    }
                );
                assert_eq!(
                    points[3],
                    Point {
                        x: pt((50.0 - pointed_ext) as f32),
                        y: pt(60.0)
                    }
                );
            }
            other => panic!("expected Polygon for Diamond, got {other:?}"),
        }
        match &tri_up {
            ChartPrimitive::Polygon { points, .. } => {
                assert_eq!(points.len(), 3);
                assert_eq!(
                    points[0],
                    Point {
                        x: pt(50.0),
                        y: pt((60.0 - pointed_ext) as f32)
                    }
                );
            }
            other => panic!("expected Polygon for TriangleUp, got {other:?}"),
        }
        match &tri_down {
            ChartPrimitive::Polygon { points, .. } => {
                assert_eq!(points.len(), 3);
                assert_eq!(
                    points[0],
                    Point {
                        x: pt(50.0),
                        y: pt((60.0 + pointed_ext) as f32)
                    }
                );
            }
            other => panic!("expected Polygon for TriangleDown, got {other:?}"),
        }
        match &plus {
            ChartPrimitive::Polygon { points, .. } => {
                assert_eq!(points.len(), 12);
                let half_arm = 4.0_f64 * 0.42;
                assert_eq!(
                    points[0],
                    Point {
                        x: pt((50.0 - half_arm) as f32),
                        y: pt((60.0 - pointed_ext) as f32),
                    }
                );
                assert_eq!(
                    points[3],
                    Point {
                        x: pt((50.0 + pointed_ext) as f32),
                        y: pt((60.0 - half_arm) as f32),
                    }
                );
            }
            other => panic!("expected Polygon for Plus, got {other:?}"),
        }

        // All 6 shapes must produce pairwise distinct primitives.
        let all = [circle, square, diamond, tri_up, tri_down, plus];
        for i in 0..all.len() {
            for j in (i + 1)..all.len() {
                assert_ne!(all[i], all[j], "markers {i} and {j} must be distinct");
            }
        }

        // Non-positive radius or stroke width rejected cleanly.
        assert!(matches!(
            marker_primitive(ChartMarkerShape::Circle, center, Pt::ZERO, INK, None),
            Err(ChartError::Geometry(GeometryError {
                field: "radius",
                kind: GeometryErrorKind::NonPositive,
                ..
            }))
        ));
        assert!(matches!(
            marker_primitive(ChartMarkerShape::Square, center, pt(-2.0), INK, None),
            Err(ChartError::Geometry(GeometryError {
                field: "radius",
                kind: GeometryErrorKind::NonPositive,
                ..
            }))
        ));
        assert!(matches!(
            marker_primitive(
                ChartMarkerShape::Circle,
                center,
                radius,
                INK,
                Some(ChartStroke {
                    color: HALO,
                    width: Pt::ZERO,
                    style: StrokeStyle::Solid,
                })
            ),
            Err(ChartError::Geometry(GeometryError {
                field: "stroke.width",
                kind: GeometryErrorKind::NonPositive,
                ..
            }))
        ));
    }
}
