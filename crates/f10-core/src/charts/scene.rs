//! Backend-neutral chart scene primitives, viewport, markers, and error/diagnostic types.

use std::hash::{Hash, Hasher};

use crate::diagnostic::{DiagnosticCode, Severity};
use crate::format::FormatError;
use crate::geometry::{GeometryError, GeometryErrorKind, Point, Pt, Rect, Size};
pub(crate) use crate::spec::ChartMarkerShape;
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
    #[cfg(test)]
    pub(crate) fn new(width: Pt, height: Pt) -> Result<Self, GeometryError> {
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

    #[cfg(test)]
    pub(crate) const fn size(self) -> Size {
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

impl ChartPrimitive {
    /// Returns a mutable reference to the inner `ChartText` when this primitive is `Text`.
    pub(crate) fn as_text_mut(&mut self) -> Option<&mut ChartText> {
        match self {
            Self::Text(text) => Some(text),
            Self::Rect { .. }
            | Self::Line { .. }
            | Self::Path { .. }
            | Self::Polygon { .. }
            | Self::Circle { .. }
            | Self::ClipRect { .. } => None,
        }
    }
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

/// Finite, `-0.0`-normalized solved axis range `[min, max]` (`min < max`, finite `max - min`).
#[derive(Debug, Clone, Copy)]
pub struct ChartAxisBounds {
    min: f64,
    max: f64,
}

impl ChartAxisBounds {
    /// Constructs validated finite, `-0.0`-normalized axis bounds (`min < max`, finite span).
    pub fn new(min: f64, max: f64) -> Result<Self, ChartError> {
        if !min.is_finite() {
            return Err(ChartError::InvalidInput {
                field: "domain.min",
                message: format!("must be finite (got {min})"),
            });
        }
        if !max.is_finite() {
            return Err(ChartError::InvalidInput {
                field: "domain.max",
                message: format!("must be finite (got {max})"),
            });
        }
        let min = if min == 0.0 { 0.0 } else { min };
        let max = if max == 0.0 { 0.0 } else { max };
        if min >= max {
            return Err(ChartError::InvalidInput {
                field: "domain",
                message: format!("domain min ({min}) must be strictly less than max ({max})"),
            });
        }
        if !(max - min).is_finite() {
            return Err(ChartError::InvalidInput {
                field: "domain",
                message: "domain span overflows finite f64 range".to_owned(),
            });
        }
        Ok(Self { min, max })
    }

    pub const fn min(self) -> f64 {
        self.min
    }

    pub const fn max(self) -> f64 {
        self.max
    }
}

impl PartialEq for ChartAxisBounds {
    fn eq(&self, other: &Self) -> bool {
        self.min.to_bits() == other.min.to_bits() && self.max.to_bits() == other.max.to_bits()
    }
}

impl Eq for ChartAxisBounds {}

impl Hash for ChartAxisBounds {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.min.to_bits().hash(state);
        self.max.to_bits().hash(state);
    }
}

/// Solved numeric axis domain bounds for a rendered Cartesian or XY chart scene.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ChartResolvedDomains {
    Vertical {
        y: ChartAxisBounds,
        y2: Option<ChartAxisBounds>,
    },
    Horizontal {
        x: ChartAxisBounds,
    },
    Xy {
        x: ChartAxisBounds,
        y: ChartAxisBounds,
    },
}

/// Inside-segment label placement counts (`fitted <= drawn`) for `segmentLabels: "fit"`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ChartSegmentLabelStats {
    fitted: usize,
    drawn: usize,
}

impl ChartSegmentLabelStats {
    pub const ZERO: Self = Self {
        fitted: 0,
        drawn: 0,
    };

    /// Constructs validated inside-segment label counts, rejecting `fitted > drawn`.
    #[cfg(test)]
    pub(crate) fn new(fitted: usize, drawn: usize) -> Result<Self, ChartError> {
        if fitted > drawn {
            return Err(ChartError::InvalidInput {
                field: "segment_labels",
                message: format!("fitted count ({fitted}) must not exceed drawn count ({drawn})"),
            });
        }
        Ok(Self { fitted, drawn })
    }

    pub const fn fitted(self) -> usize {
        self.fitted
    }

    pub const fn drawn(self) -> usize {
        self.drawn
    }

    pub(crate) fn record(&mut self, fitted: bool) {
        self.drawn += 1;
        if fitted {
            self.fitted += 1;
        }
    }
}

/// Inside/outside slice label placement counts (`inside + outside >= 1`) for rendered polar charts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ChartSliceLabelStats {
    inside: usize,
    outside: usize,
}

impl ChartSliceLabelStats {
    /// Constructs validated slice label placement counts, rejecting `inside + outside == 0` or `usize` overflow.
    pub fn new(inside: usize, outside: usize) -> Result<Self, ChartError> {
        let Some(total) = inside.checked_add(outside) else {
            return Err(ChartError::InvalidInput {
                field: "slice_labels",
                message: format!("inside ({inside}) + outside ({outside}) overflows usize"),
            });
        };
        if total == 0 {
            return Err(ChartError::InvalidInput {
                field: "slice_labels",
                message: "inside + outside must be at least 1".to_owned(),
            });
        }
        Ok(Self { inside, outside })
    }

    pub const fn inside(self) -> usize {
        self.inside
    }

    pub const fn outside(self) -> usize {
        self.outside
    }

    #[cfg(test)]
    pub(crate) const fn total(self) -> usize {
        self.inside + self.outside
    }
}

/// Solved outer radius and optional slice-label placement counts for rendered polar charts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ChartPolarStats {
    radius: Pt,
    slice_labels: Option<ChartSliceLabelStats>,
}

impl ChartPolarStats {
    /// Constructs validated polar telemetry, rejecting non-positive `radius`.
    pub fn new(radius: Pt, slice_labels: Option<ChartSliceLabelStats>) -> Result<Self, ChartError> {
        if !radius.is_positive() {
            return Err(ChartError::Geometry(GeometryError {
                field: "radius",
                value: radius.get(),
                kind: GeometryErrorKind::NonPositive,
            }));
        }
        Ok(Self {
            radius,
            slice_labels,
        })
    }

    pub const fn radius(self) -> Pt {
        self.radius
    }

    pub const fn slice_labels(self) -> Option<ChartSliceLabelStats> {
        self.slice_labels
    }
}

/// Solved stage, node, and link counts for rendered Sankey charts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ChartSankeyStats {
    stages: usize,
    nodes: usize,
    links: usize,
}

impl ChartSankeyStats {
    /// Constructs validated Sankey telemetry, rejecting `stages < 2`, `nodes < stages`, or `links == 0`.
    pub fn new(stages: usize, nodes: usize, links: usize) -> Result<Self, ChartError> {
        if stages < 2 {
            return Err(ChartError::InvalidInput {
                field: "sankey.stages",
                message: format!("stages ({stages}) must be at least 2"),
            });
        }
        if nodes < stages {
            return Err(ChartError::InvalidInput {
                field: "sankey.nodes",
                message: format!("nodes ({nodes}) must be at least stages ({stages})"),
            });
        }
        if links == 0 {
            return Err(ChartError::InvalidInput {
                field: "sankey.links",
                message: "links must be at least 1".to_owned(),
            });
        }
        Ok(Self {
            stages,
            nodes,
            links,
        })
    }

    pub const fn stages(self) -> usize {
        self.stages
    }

    pub const fn nodes(self) -> usize {
        self.nodes
    }

    pub const fn links(self) -> usize {
        self.links
    }
}

/// Solved group, tile, and fitted-label counts for rendered `treemap` and `groupedTreemap` charts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ChartTreemapStats {
    groups: Option<usize>,
    tiles: usize,
    tile_labels_fitted: Option<usize>,
    group_labels_fitted: Option<usize>,
}

impl ChartTreemapStats {
    /// Constructs validated treemap telemetry, enforcing non-empty tile count and consistent
    /// group/label bounds so mismatched denominators are unrepresentable.
    pub fn new(
        groups: Option<usize>,
        tiles: usize,
        tile_labels_fitted: Option<usize>,
        group_labels_fitted: Option<usize>,
    ) -> Result<Self, ChartError> {
        if tiles == 0 {
            return Err(ChartError::InvalidInput {
                field: "treemap.tiles",
                message: "tiles must be at least 1".to_owned(),
            });
        }
        if let Some(g) = groups
            && (g == 0 || g > tiles)
        {
            return Err(ChartError::InvalidInput {
                field: "treemap.groups",
                message: format!("groups ({g}) must be within 1..={tiles}"),
            });
        }
        if let Some(fitted) = tile_labels_fitted
            && fitted > tiles
        {
            return Err(ChartError::InvalidInput {
                field: "treemap.tile_labels_fitted",
                message: format!("tile_labels_fitted ({fitted}) must not exceed tiles ({tiles})"),
            });
        }
        if let Some(fitted) = group_labels_fitted {
            let Some(g) = groups else {
                return Err(ChartError::InvalidInput {
                    field: "treemap.group_labels_fitted",
                    message: "group_labels_fitted requires groups to be Some".to_owned(),
                });
            };
            if fitted > g {
                return Err(ChartError::InvalidInput {
                    field: "treemap.group_labels_fitted",
                    message: format!("group_labels_fitted ({fitted}) must not exceed groups ({g})"),
                });
            }
        }
        Ok(Self {
            groups,
            tiles,
            tile_labels_fitted,
            group_labels_fitted,
        })
    }

    pub const fn groups(self) -> Option<usize> {
        self.groups
    }

    pub const fn tiles(self) -> usize {
        self.tiles
    }

    pub const fn tile_labels_fitted(self) -> Option<usize> {
        self.tile_labels_fitted
    }

    pub const fn group_labels_fitted(self) -> Option<usize> {
        self.group_labels_fitted
    }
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
    pub domains: Option<ChartResolvedDomains>,
    pub segment_labels: Option<ChartSegmentLabelStats>,
    pub polar: Option<ChartPolarStats>,
    pub sankey: Option<ChartSankeyStats>,
    pub treemap: Option<ChartTreemapStats>,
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
    use std::collections::hash_map::DefaultHasher;
    use std::hash::{Hash, Hasher};

    use crate::charts::scene::{
        ChartAxisBounds, ChartError, ChartMarkerShape, ChartPolarStats, ChartPrimitive,
        ChartResolvedDomains, ChartSankeyStats, ChartScene, ChartSegmentLabelStats,
        ChartSliceLabelStats, ChartStroke, ChartTextBaseline, ChartTreemapStats, ChartViewport,
        marker_primitive, resolve_baseline_y,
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

    fn hash_of<T: Hash>(value: &T) -> u64 {
        let mut hasher = DefaultHasher::new();
        value.hash(&mut hasher);
        hasher.finish()
    }

    #[test]
    fn chart_axis_bounds_validates_normalizes_zero_and_preserves_eq_hash() {
        let neg_zero_lo = ChartAxisBounds::new(-0.0, 10.0).unwrap();
        let pos_zero_lo = ChartAxisBounds::new(0.0, 10.0).unwrap();
        assert_eq!(neg_zero_lo.min().to_bits(), 0.0_f64.to_bits());
        assert_eq!(neg_zero_lo.max(), 10.0);
        assert_eq!(neg_zero_lo, pos_zero_lo);
        assert_eq!(hash_of(&neg_zero_lo), hash_of(&pos_zero_lo));

        let neg_zero_hi = ChartAxisBounds::new(-10.0, -0.0).unwrap();
        let pos_zero_hi = ChartAxisBounds::new(-10.0, 0.0).unwrap();
        assert_eq!(neg_zero_hi.max().to_bits(), 0.0_f64.to_bits());
        assert_eq!(neg_zero_hi, pos_zero_hi);
        assert_eq!(hash_of(&neg_zero_hi), hash_of(&pos_zero_hi));

        // Valid extreme finite span is accepted.
        let extreme = ChartAxisBounds::new(-5e307, 5e307).unwrap();
        assert_eq!(extreme.min(), -5e307);
        assert_eq!(extreme.max(), 5e307);

        // Non-finite, non-increasing, and span-overflowing bounds are rejected.
        for (lo, hi) in [
            (f64::NAN, 10.0),
            (0.0, f64::NAN),
            (f64::NEG_INFINITY, 10.0),
            (0.0, f64::INFINITY),
            (10.0, 10.0),
            (0.0, -0.0),
            (20.0, 10.0),
            (-1e308, 1e308),
        ] {
            assert!(
                matches!(
                    ChartAxisBounds::new(lo, hi),
                    Err(ChartError::InvalidInput { .. })
                ),
                "expected InvalidInput for ({lo}, {hi})"
            );
        }

        // Compile-time check that ChartResolvedDomains and ChartScene implement Eq.
        fn assert_eq_trait<T: Eq>() {}
        assert_eq_trait::<ChartAxisBounds>();
        assert_eq_trait::<ChartResolvedDomains>();
        assert_eq_trait::<ChartSegmentLabelStats>();
        assert_eq_trait::<ChartSliceLabelStats>();
        assert_eq_trait::<ChartPolarStats>();
        assert_eq_trait::<ChartSankeyStats>();
        assert_eq_trait::<ChartTreemapStats>();
        assert_eq_trait::<ChartScene>();
    }

    #[test]
    fn chart_segment_label_stats_enforces_fitted_le_drawn_and_records_counts() {
        assert_eq!(ChartSegmentLabelStats::ZERO.fitted(), 0);
        assert_eq!(ChartSegmentLabelStats::ZERO.drawn(), 0);
        assert_eq!(
            ChartSegmentLabelStats::new(0, 0).unwrap(),
            ChartSegmentLabelStats::ZERO
        );

        let valid = ChartSegmentLabelStats::new(3, 5).unwrap();
        assert_eq!(valid.fitted(), 3);
        assert_eq!(valid.drawn(), 5);

        assert!(matches!(
            ChartSegmentLabelStats::new(1, 0),
            Err(ChartError::InvalidInput {
                field: "segment_labels",
                ..
            })
        ));
        assert!(matches!(
            ChartSegmentLabelStats::new(6, 5),
            Err(ChartError::InvalidInput {
                field: "segment_labels",
                ..
            })
        ));

        let mut stats = ChartSegmentLabelStats::ZERO;
        stats.record(true);
        stats.record(false);
        stats.record(true);
        assert_eq!(stats, ChartSegmentLabelStats::new(2, 3).unwrap());
    }

    #[test]
    fn chart_polar_stats_and_slice_label_stats_validate_invariants_and_hash_eq() {
        // ChartSliceLabelStats rejects zero total and usize overflow.
        assert!(matches!(
            ChartSliceLabelStats::new(0, 0),
            Err(ChartError::InvalidInput {
                field: "slice_labels",
                ..
            })
        ));
        assert!(matches!(
            ChartSliceLabelStats::new(usize::MAX, 1),
            Err(ChartError::InvalidInput {
                field: "slice_labels",
                ..
            })
        ));
        assert!(matches!(
            ChartSliceLabelStats::new(1, usize::MAX),
            Err(ChartError::InvalidInput {
                field: "slice_labels",
                ..
            })
        ));

        let all_in = ChartSliceLabelStats::new(4, 0).unwrap();
        assert_eq!(all_in.inside(), 4);
        assert_eq!(all_in.outside(), 0);
        assert_eq!(all_in.total(), 4);

        let mixed = ChartSliceLabelStats::new(2, 3).unwrap();
        assert_eq!(mixed.inside(), 2);
        assert_eq!(mixed.outside(), 3);
        assert_eq!(mixed.total(), 5);

        let all_out = ChartSliceLabelStats::new(0, 4).unwrap();
        assert_eq!(all_out.inside(), 0);
        assert_eq!(all_out.outside(), 4);
        assert_eq!(all_out.total(), 4);

        let max_valid = ChartSliceLabelStats::new(usize::MAX, 0).unwrap();
        assert_eq!(max_valid.total(), usize::MAX);

        // ChartPolarStats rejects non-positive radius (0pt and negative).
        for bad_radius in [Pt::ZERO, pt(-0.0), pt(-1.5)] {
            assert_eq!(
                ChartPolarStats::new(bad_radius, None),
                Err(ChartError::Geometry(GeometryError {
                    field: "radius",
                    value: bad_radius.get(),
                    kind: GeometryErrorKind::NonPositive,
                }))
            );
            assert_eq!(
                ChartPolarStats::new(bad_radius, Some(all_in)),
                Err(ChartError::Geometry(GeometryError {
                    field: "radius",
                    value: bad_radius.get(),
                    kind: GeometryErrorKind::NonPositive,
                }))
            );
        }

        let no_labels = ChartPolarStats::new(pt(48.5), None).unwrap();
        assert_eq!(no_labels.radius(), pt(48.5));
        assert_eq!(no_labels.slice_labels(), None);

        let with_labels = ChartPolarStats::new(pt(48.5), Some(mixed)).unwrap();
        let with_labels_copy = ChartPolarStats::new(pt(48.5), Some(mixed)).unwrap();
        assert_eq!(with_labels.radius(), pt(48.5));
        assert_eq!(with_labels.slice_labels(), Some(mixed));
        assert_eq!(with_labels, with_labels_copy);
        assert_eq!(hash_of(&with_labels), hash_of(&with_labels_copy));
        assert_ne!(no_labels, with_labels);
    }

    #[test]
    fn chart_sankey_stats_validates_invariants_and_hash_eq() {
        for (stages, nodes, links, expected_field) in [
            (0, 0, 1, "sankey.stages"),
            (1, 2, 1, "sankey.stages"),
            (2, 1, 1, "sankey.nodes"),
            (3, 2, 2, "sankey.nodes"),
            (2, 2, 0, "sankey.links"),
        ] {
            assert!(
                matches!(
                    ChartSankeyStats::new(stages, nodes, links),
                    Err(ChartError::InvalidInput { field, .. }) if field == expected_field
                ),
                "expected InvalidInput({expected_field}) for ({stages}, {nodes}, {links})"
            );
        }

        let stats = ChartSankeyStats::new(5, 12, 11).unwrap();
        let copy = ChartSankeyStats::new(5, 12, 11).unwrap();
        let other = ChartSankeyStats::new(2, 2, 1).unwrap();
        assert_eq!(stats.stages(), 5);
        assert_eq!(stats.nodes(), 12);
        assert_eq!(stats.links(), 11);
        assert_eq!(stats, copy);
        assert_eq!(hash_of(&stats), hash_of(&copy));
        assert_ne!(stats, other);
    }

    #[test]
    fn chart_treemap_stats_validates_invariants_and_hash_eq() {
        for (groups, tiles, tile_fitted, group_fitted, expected_field) in [
            (None, 0, None, None, "treemap.tiles"),
            (Some(1), 0, Some(0), Some(0), "treemap.tiles"),
            (Some(0), 4, None, None, "treemap.groups"),
            (Some(5), 4, None, None, "treemap.groups"),
            (None, 4, Some(5), None, "treemap.tile_labels_fitted"),
            (Some(2), 4, Some(5), Some(1), "treemap.tile_labels_fitted"),
            (None, 4, Some(2), Some(0), "treemap.group_labels_fitted"),
            (Some(2), 4, Some(2), Some(3), "treemap.group_labels_fitted"),
        ] {
            assert!(
                matches!(
                    ChartTreemapStats::new(groups, tiles, tile_fitted, group_fitted),
                    Err(ChartError::InvalidInput { field, .. }) if field == expected_field
                ),
                "expected InvalidInput({expected_field}) for ({groups:?}, {tiles}, {tile_fitted:?}, {group_fitted:?})"
            );
        }

        let flat = ChartTreemapStats::new(None, 8, Some(6), None).unwrap();
        let flat_copy = ChartTreemapStats::new(None, 8, Some(6), None).unwrap();
        assert_eq!(flat.groups(), None);
        assert_eq!(flat.tiles(), 8);
        assert_eq!(flat.tile_labels_fitted(), Some(6));
        assert_eq!(flat.group_labels_fitted(), None);
        assert_eq!(flat, flat_copy);
        assert_eq!(hash_of(&flat), hash_of(&flat_copy));

        let flat_no_labels = ChartTreemapStats::new(None, 1, None, None).unwrap();
        assert_eq!(flat_no_labels.tile_labels_fitted(), None);
        assert_ne!(flat, flat_no_labels);

        let grouped = ChartTreemapStats::new(Some(3), 10, Some(8), Some(3)).unwrap();
        assert_eq!(grouped.groups(), Some(3));
        assert_eq!(grouped.tiles(), 10);
        assert_eq!(grouped.tile_labels_fitted(), Some(8));
        assert_eq!(grouped.group_labels_fitted(), Some(3));

        // Boundary: 0 fitted labels when enabled, and groups == tiles (1 tile per group).
        let boundary = ChartTreemapStats::new(Some(3), 3, Some(0), Some(0)).unwrap();
        assert_eq!(boundary.tile_labels_fitted(), Some(0));
        assert_eq!(boundary.group_labels_fitted(), Some(0));
    }
}
