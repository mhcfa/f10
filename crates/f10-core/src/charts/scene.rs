//! Backend-neutral chart scene primitives, viewport, markers, and error/diagnostic types.

use std::fmt::Write as _;
use std::hash::{Hash, Hasher};
use std::num::NonZeroUsize;

use crate::charts::tag::{ChartGeometryAnchor, ChartTag};
use crate::diagnostic::{DiagnosticCode, Severity};
use crate::format::{
    FormatError, NumericSignMode, ValueFormatSpec, format_number, format_signed_delta,
};
#[cfg(any(feature = "raster", test))]
use crate::format::{displayed_decimal_places, format_number_max_decimals, lerp_numeric_f64};
use crate::geometry::{GeometryError, GeometryErrorKind, Point, Pt, Rect, Size};
pub(crate) use crate::spec::ChartMarkerShape;
use crate::spec::{NumericScaleKind, Rgba, StrokeStyle, TreemapTiling};
use crate::text::{
    FontMeasurer, MeasuredText, MissingGlyph, TextMeasureStyle, WrappedLine,
    format_missing_glyphs_message,
};

/// Line-to-line visual gap ratio (`line_gap = 0.20 * font_size`) between consecutive lines
/// in a multi-line chart text block.
pub(crate) const MULTILINE_LINE_GAP_RATIO: f64 = 0.20;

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

/// Finite, `-0.0`-normalized `f64` with bitwise `Eq` and `Hash` (mirrors `ChartAxisBounds`).
#[derive(Debug, Clone, Copy)]
pub(crate) struct FiniteF64(f64);

impl FiniteF64 {
    pub(crate) fn new(value: f64) -> Result<Self, FormatError> {
        if !value.is_finite() {
            return Err(FormatError::NonFiniteValue);
        }
        Ok(Self(if value == 0.0 { 0.0 } else { value }))
    }

    pub(crate) const fn get(self) -> f64 {
        self.0
    }
}

impl PartialEq for FiniteF64 {
    fn eq(&self, other: &Self) -> bool {
        self.0.to_bits() == other.0.to_bits()
    }
}

impl Eq for FiniteF64 {}

impl Hash for FiniteF64 {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.0.to_bits().hash(state);
    }
}

/// Single formatted numeric slot capturing exact value, optional format spec, and sign policy.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) struct NumericSlot {
    pub(crate) value: FiniteF64,
    pub(crate) format: Option<ValueFormatSpec>,
    pub(crate) sign_mode: NumericSignMode,
}

impl NumericSlot {
    pub(crate) fn new(
        value: f64,
        format: Option<ValueFormatSpec>,
        sign_mode: NumericSignMode,
    ) -> Result<Self, FormatError> {
        Ok(Self {
            value: FiniteF64::new(value)?,
            format,
            sign_mode,
        })
    }

    pub(crate) fn format(&self) -> Result<String, FormatError> {
        match self.sign_mode {
            NumericSignMode::Standard => format_number(self.value.get(), self.format.as_ref()),
            NumericSignMode::SignedDelta => {
                format_signed_delta(self.value.get(), self.format.as_ref())
            }
        }
    }

    #[cfg(any(feature = "raster", test))]
    fn format_lerped(&self, other: &Self, p: f64) -> Result<String, FormatError> {
        let dec_a = displayed_decimal_places(self.value.get(), self.format.as_ref())?;
        let dec_b = displayed_decimal_places(other.value.get(), other.format.as_ref())?;
        let max_dec = dec_a.max(dec_b);
        let value = lerp_numeric_f64(self.value.get(), other.value.get(), p);
        format_number_max_decimals(value, self.format.as_ref(), max_dec, self.sign_mode)
    }
}

/// Pass 3 numeric label provenance carried on computed `ChartText` leaves.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) enum ChartNumericText {
    Single {
        prefix: String,
        slot: NumericSlot,
        suffix: String,
    },
    Pair {
        prefix: String,
        first: NumericSlot,
        separator: String,
        second: NumericSlot,
        suffix: String,
    },
}

impl ChartNumericText {
    pub(crate) fn single(
        prefix: String,
        value: f64,
        format: Option<ValueFormatSpec>,
        sign_mode: NumericSignMode,
        suffix: String,
    ) -> Result<Self, FormatError> {
        Ok(Self::Single {
            prefix,
            slot: NumericSlot::new(value, format, sign_mode)?,
            suffix,
        })
    }

    pub(crate) fn bare(
        value: f64,
        format: Option<ValueFormatSpec>,
        sign_mode: NumericSignMode,
    ) -> Result<Self, FormatError> {
        Self::single(String::new(), value, format, sign_mode, String::new())
    }

    pub(crate) fn pair(
        prefix: String,
        first: NumericSlot,
        separator: String,
        second: NumericSlot,
        suffix: String,
    ) -> Self {
        Self::Pair {
            prefix,
            first,
            separator,
            second,
            suffix,
        }
    }

    pub(crate) fn with_prefix(&self, extra_prefix: &str) -> Self {
        match self {
            Self::Single {
                prefix,
                slot,
                suffix,
            } => Self::Single {
                prefix: format!("{extra_prefix}{prefix}"),
                slot: slot.clone(),
                suffix: suffix.clone(),
            },
            Self::Pair {
                prefix,
                first,
                separator,
                second,
                suffix,
            } => Self::Pair {
                prefix: format!("{extra_prefix}{prefix}"),
                first: first.clone(),
                separator: separator.clone(),
                second: second.clone(),
                suffix: suffix.clone(),
            },
        }
    }

    /// Canonical Pass 3 string formatter (single source of truth for `ChartText.content`).
    pub(crate) fn format(&self) -> Result<String, FormatError> {
        match self {
            Self::Single {
                prefix,
                slot,
                suffix,
            } => {
                let formatted = slot.format()?;
                let mut out = String::with_capacity(prefix.len() + formatted.len() + suffix.len());
                out.push_str(prefix);
                out.push_str(&formatted);
                out.push_str(suffix);
                Ok(out)
            }
            Self::Pair {
                prefix,
                first,
                separator,
                second,
                suffix,
            } => {
                let f1 = first.format()?;
                let f2 = second.format()?;
                let mut out = String::with_capacity(
                    prefix.len() + f1.len() + separator.len() + f2.len() + suffix.len(),
                );
                out.push_str(prefix);
                out.push_str(&f1);
                out.push_str(separator);
                out.push_str(&f2);
                out.push_str(suffix);
                Ok(out)
            }
        }
    }

    #[cfg(any(feature = "raster", test))]
    pub(crate) fn is_compatible(&self, other: &Self) -> bool {
        match (self, other) {
            (
                Self::Single {
                    prefix: pa,
                    slot: sa,
                    suffix: xa,
                },
                Self::Single {
                    prefix: pb,
                    slot: sb,
                    suffix: xb,
                },
            ) => pa == pb && xa == xb && sa.format == sb.format && sa.sign_mode == sb.sign_mode,
            (
                Self::Pair {
                    prefix: pa,
                    first: fa,
                    separator: sepa,
                    second: sa,
                    suffix: xa,
                },
                Self::Pair {
                    prefix: pb,
                    first: fb,
                    separator: sepb,
                    second: sb,
                    suffix: xb,
                },
            ) => {
                pa == pb
                    && sepa == sepb
                    && xa == xb
                    && fa.format == fb.format
                    && fa.sign_mode == fb.sign_mode
                    && sa.format == sb.format
                    && sa.sign_mode == sb.sign_mode
            }
            (Self::Single { .. }, Self::Pair { .. }) | (Self::Pair { .. }, Self::Single { .. }) => {
                false
            }
        }
    }

    #[cfg(any(feature = "raster", test))]
    pub(crate) fn values_equal(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Single { slot: a, .. }, Self::Single { slot: b, .. }) => a.value == b.value,
            (
                Self::Pair {
                    first: fa,
                    second: sa,
                    ..
                },
                Self::Pair {
                    first: fb,
                    second: sb,
                    ..
                },
            ) => fa.value == fb.value && sa.value == sb.value,
            (Self::Single { .. }, Self::Pair { .. }) | (Self::Pair { .. }, Self::Single { .. }) => {
                false
            }
        }
    }

    /// Returns `None` when `!self.is_compatible(other)`, else formats the `p`-interpolated
    /// numeric value(s) capped to each slot's `max(dec_a, dec_b)` precision.
    #[cfg(any(feature = "raster", test))]
    pub(crate) fn format_lerped(
        &self,
        other: &Self,
        p: f64,
    ) -> Option<Result<String, FormatError>> {
        if !self.is_compatible(other) {
            return None;
        }
        if self.values_equal(other) {
            return Some(self.format());
        }
        match (self, other) {
            (
                Self::Single {
                    prefix,
                    slot: a,
                    suffix,
                },
                Self::Single { slot: b, .. },
            ) => Some(a.format_lerped(b, p).map(|formatted| {
                let mut out = String::with_capacity(prefix.len() + formatted.len() + suffix.len());
                out.push_str(prefix);
                out.push_str(&formatted);
                out.push_str(suffix);
                out
            })),
            (
                Self::Pair {
                    prefix,
                    first: fa,
                    separator,
                    second: sa,
                    suffix,
                },
                Self::Pair {
                    first: fb,
                    second: sb,
                    ..
                },
            ) => Some((|| {
                let f1 = fa.format_lerped(fb, p)?;
                let f2 = sa.format_lerped(sb, p)?;
                let mut out = String::with_capacity(
                    prefix.len() + f1.len() + separator.len() + f2.len() + suffix.len(),
                );
                out.push_str(prefix);
                out.push_str(&f1);
                out.push_str(separator);
                out.push_str(&f2);
                out.push_str(suffix);
                Ok(out)
            })()),
            (Self::Single { .. }, Self::Pair { .. }) | (Self::Pair { .. }, Self::Single { .. }) => {
                None
            }
        }
    }
}

/// Shared Pass 3 carrier pairing formatted label text with optional numeric provenance
/// (used by both premeasure entries and cache-miss fallback paths without callsite `#[cfg]`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ResolvedChartLabelText {
    pub(crate) text: String,
    #[cfg(any(feature = "raster", test))]
    pub(crate) numeric: Option<ChartNumericText>,
}

impl ResolvedChartLabelText {
    pub(crate) fn plain(text: String) -> Self {
        Self {
            text,
            #[cfg(any(feature = "raster", test))]
            numeric: None,
        }
    }

    pub(crate) fn from_numeric(numeric: ChartNumericText) -> Result<Self, FormatError> {
        let text = numeric.format()?;
        Ok(Self {
            text,
            #[cfg(any(feature = "raster", test))]
            numeric: Some(numeric),
        })
    }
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
    #[cfg(any(feature = "raster", test))]
    pub(crate) numeric: Option<Box<ChartNumericText>>,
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
    Tagged {
        tag: ChartTag,
        children: Vec<ChartPrimitive>,
    },
}

impl ChartPrimitive {
    /// Wraps a single leaf primitive in `ChartPrimitive::Tagged`.
    pub(crate) fn tagged_one(tag: ChartTag, primitive: Self) -> Self {
        Self::Tagged {
            tag,
            children: vec![primitive],
        }
    }

    /// Appends a `ChartPrimitive::Tagged` group to `out` iff `children` is non-empty.
    pub(crate) fn push_tagged(out: &mut Vec<Self>, tag: ChartTag, children: Vec<Self>) {
        if !children.is_empty() {
            out.push(Self::Tagged { tag, children });
        }
    }

    /// Invokes `f` on every `ChartText` leaf inside `self`, descending through `Tagged` and
    /// `ClipRect` containers in paint order.
    pub(crate) fn for_each_text_mut(&mut self, f: &mut impl FnMut(&mut ChartText)) {
        match self {
            Self::Text(text) => f(text),
            Self::Tagged { children, .. } | Self::ClipRect { children, .. } => {
                for child in children {
                    child.for_each_text_mut(f);
                }
            }
            Self::Rect { .. }
            | Self::Line { .. }
            | Self::Path { .. }
            | Self::Polygon { .. }
            | Self::Circle { .. } => {}
        }
    }

    fn text_leaf_count(&self) -> usize {
        match self {
            Self::Text(_) => 1,
            Self::Tagged { children, .. } | Self::ClipRect { children, .. } => {
                children.iter().map(Self::text_leaf_count).sum()
            }
            Self::Rect { .. }
            | Self::Line { .. }
            | Self::Path { .. }
            | Self::Polygon { .. }
            | Self::Circle { .. } => 0,
        }
    }

    /// Relocates one or more `ChartText` leaves inside `self` (descending through `Tagged` and
    /// `ClipRect`). Single-leaf primitives update `position`, `anchor`, `baseline`, and `color`
    /// identically to direct assignment; multi-leaf stacked blocks shift every leaf's `position.y`
    /// by `new_rect.y() - old_rect.y()`, update `position.x`, `anchor`, and `color`, and preserve
    /// each leaf's `Alphabetic` baseline so anchor flips and vertical moves stay exact across
    /// chained relocations.
    pub(crate) fn relocate_texts_mut(
        &mut self,
        position: Point,
        anchor: ChartTextAnchor,
        baseline: ChartTextBaseline,
        color: Rgba,
        old_rect: Rect,
        new_rect: Rect,
    ) {
        match self.text_leaf_count() {
            0 => {}
            1 => {
                self.for_each_text_mut(&mut |text| {
                    text.position = position;
                    text.anchor = anchor;
                    text.baseline = baseline;
                    text.color = color;
                });
            }
            _ => {
                let dy = f64::from(new_rect.y().get()) - f64::from(old_rect.y().get());
                self.for_each_text_mut(&mut |text| {
                    let next_y = f64::from(text.position.y.get()) + dy;
                    text.position = Point {
                        x: position.x,
                        y: Pt::from_f64_saturated(next_y),
                    };
                    text.anchor = anchor;
                    text.color = color;
                });
            }
        }
    }

    /// Returns an immutable reference to the inner `ChartText` when this primitive is `Text`
    /// or a single-child `Tagged` wrapper around `Text`.
    #[cfg(test)]
    pub(crate) fn as_text(&self) -> Option<&ChartText> {
        match self {
            Self::Text(text) => Some(text),
            Self::Tagged { children, .. } => {
                if let [child] = children.as_slice() {
                    child.as_text()
                } else {
                    None
                }
            }
            Self::Rect { .. }
            | Self::Line { .. }
            | Self::Path { .. }
            | Self::Polygon { .. }
            | Self::Circle { .. }
            | Self::ClipRect { .. } => None,
        }
    }

    /// Iterates every leaf primitive in `primitives` in paint order, descending through `ClipRect` and `Tagged`.
    #[cfg(test)]
    pub(crate) fn iter_leaves(primitives: &[Self]) -> impl Iterator<Item = &Self> {
        ChartLeafIter {
            stack: vec![primitives.iter()],
        }
    }
}

#[cfg(test)]
struct ChartLeafIter<'a> {
    stack: Vec<std::slice::Iter<'a, ChartPrimitive>>,
}

#[cfg(test)]
impl<'a> Iterator for ChartLeafIter<'a> {
    type Item = &'a ChartPrimitive;

    fn next(&mut self) -> Option<Self::Item> {
        while let Some(top) = self.stack.last_mut() {
            if let Some(prim) = top.next() {
                match prim {
                    ChartPrimitive::ClipRect { children, .. }
                    | ChartPrimitive::Tagged { children, .. } => {
                        self.stack.push(children.iter());
                    }
                    ChartPrimitive::Rect { .. }
                    | ChartPrimitive::Line { .. }
                    | ChartPrimitive::Path { .. }
                    | ChartPrimitive::Polygon { .. }
                    | ChartPrimitive::Circle { .. }
                    | ChartPrimitive::Text(_) => return Some(prim),
                }
            } else {
                self.stack.pop();
            }
        }
        None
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
        x_scale: NumericScaleKind,
        y_scale: NumericScaleKind,
    },
}

/// Inside/outside direct bar value-label placement counts (`inside + outside >= 1`) when
/// non-default `valueLabelPlacement` (`insideCenter` / `insideEnd`) is active.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ChartValueLabelStats {
    inside: usize,
    outside: usize,
}

impl ChartValueLabelStats {
    /// Constructs validated value-label placement counts, rejecting `inside + outside == 0` or
    /// `usize` overflow.
    pub fn new(inside: usize, outside: usize) -> Result<Self, ChartError> {
        let Some(total) = inside.checked_add(outside) else {
            return Err(ChartError::InvalidInput {
                field: "value_labels",
                message: format!("inside ({inside}) + outside ({outside}) overflows usize"),
            });
        };
        if total == 0 {
            return Err(ChartError::InvalidInput {
                field: "value_labels",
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

/// Maximum omitted treemap labels listed inline in `to_markdown("layout")`.
pub const MAX_TREEMAP_OMITTED_PREVIEW: usize = 3;
/// Maximum culprit details listed inline per `CHART_LABEL_COLLISION` clause.
pub const MAX_INLINE_COLLISION_DETAILS: usize = 3;
/// Maximum normalized Unicode scalar characters shown per inline culprit or omitted label.
pub const MAX_COLLISION_TEXT_CHARS: usize = 24;

/// External edge placement shared by Cartesian, XY, polar, and treemap legends.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ChartExternalLegendLoc {
    Top,
    Bottom,
    Right,
}

/// In-plot corner card placement for Cartesian and XY legends.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ChartCornerLegendLoc {
    UpperLeft,
    UpperRight,
    LowerLeft,
    LowerRight,
}

/// Solved legend placement telemetry for rendered charts (external edge vs. corner card).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ChartLegendStats {
    External {
        loc: ChartExternalLegendLoc,
        rows: NonZeroUsize,
    },
    Corner {
        loc: ChartCornerLegendLoc,
        overlaps_series: bool,
    },
}

/// Solved right-edge PAV endpoint label displacement counts for `multiScenarioLines` and `stackedArea`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ChartEndLabelStats {
    total: usize,
    displaced: usize,
    max_shift: Pt,
}

impl ChartEndLabelStats {
    /// Constructs validated right-edge `endLabels` telemetry (`total >= 1`, `displaced <= total`,
    /// `max_shift >= 0`, and `max_shift == 0` iff `displaced == 0`).
    pub fn new(total: usize, displaced: usize, max_shift: Pt) -> Result<Self, ChartError> {
        if total == 0 {
            return Err(ChartError::InvalidInput {
                field: "end_labels.total",
                message: "total must be at least 1".to_owned(),
            });
        }
        if displaced > total {
            return Err(ChartError::InvalidInput {
                field: "end_labels.displaced",
                message: format!("displaced ({displaced}) must not exceed total ({total})"),
            });
        }
        if !max_shift.is_non_negative() {
            return Err(ChartError::Geometry(GeometryError {
                field: "end_labels.max_shift",
                value: max_shift.get(),
                kind: GeometryErrorKind::Negative,
            }));
        }
        if displaced == 0 && max_shift.is_positive() {
            return Err(ChartError::InvalidInput {
                field: "end_labels.max_shift",
                message: format!(
                    "max_shift ({}) must be 0 when displaced is 0",
                    max_shift.get()
                ),
            });
        }
        if displaced > 0 && !max_shift.is_positive() {
            return Err(ChartError::InvalidInput {
                field: "end_labels.max_shift",
                message: format!("max_shift must be positive when displaced ({displaced}) > 0"),
            });
        }
        Ok(Self {
            total,
            displaced,
            max_shift,
        })
    }

    pub const fn total(self) -> usize {
        self.total
    }

    pub const fn displaced(self) -> usize {
        self.displaced
    }

    pub const fn max_shift(self) -> Pt {
        self.max_shift
    }
}

/// Minimum visible series peak band height telemetry for rendered `stackedArea` charts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ChartStackedAreaStats {
    min_series_peak_height: Pt,
}

impl ChartStackedAreaStats {
    /// Constructs validated `stackedArea` telemetry, rejecting non-positive peak band height.
    pub fn new(min_series_peak_height: Pt) -> Result<Self, ChartError> {
        if !min_series_peak_height.is_positive() {
            return Err(ChartError::Geometry(GeometryError {
                field: "stacked_area.min_series_peak_height",
                value: min_series_peak_height.get(),
                kind: GeometryErrorKind::NonPositive,
            }));
        }
        Ok(Self {
            min_series_peak_height,
        })
    }

    pub const fn min_series_peak_height(self) -> Pt {
        self.min_series_peak_height
    }
}

/// Solved Sankey node-label displacement and interior-stage clearance telemetry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ChartSankeyDisplacedStats {
    displaced: usize,
    max_shift: Pt,
    min_interior_gap: Option<Pt>,
}

impl ChartSankeyDisplacedStats {
    /// Constructs validated Sankey label displacement telemetry (`max_shift >= 0`, `max_shift == 0`
    /// iff `displaced == 0`). `min_interior_gap` may be negative when interior labels collide.
    pub fn new(
        displaced: usize,
        max_shift: Pt,
        min_interior_gap: Option<Pt>,
    ) -> Result<Self, ChartError> {
        if !max_shift.is_non_negative() {
            return Err(ChartError::Geometry(GeometryError {
                field: "sankey.displaced_labels.max_shift",
                value: max_shift.get(),
                kind: GeometryErrorKind::Negative,
            }));
        }
        if displaced == 0 && max_shift.is_positive() {
            return Err(ChartError::InvalidInput {
                field: "sankey.displaced_labels.max_shift",
                message: format!(
                    "max_shift ({}) must be 0 when displaced is 0",
                    max_shift.get()
                ),
            });
        }
        if displaced > 0 && !max_shift.is_positive() {
            return Err(ChartError::InvalidInput {
                field: "sankey.displaced_labels.max_shift",
                message: format!("max_shift must be positive when displaced ({displaced}) > 0"),
            });
        }
        Ok(Self {
            displaced,
            max_shift,
            min_interior_gap,
        })
    }

    pub const fn displaced(self) -> usize {
        self.displaced
    }

    pub const fn max_shift(self) -> Pt {
        self.max_shift
    }

    pub const fn min_interior_gap(self) -> Option<Pt> {
        self.min_interior_gap
    }
}

/// Solved layout counts, spacing, label displacement, and skip-occlusion telemetry for `sankey`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ChartSankeyStats {
    stages: usize,
    nodes: usize,
    links: usize,
    col_gap: Pt,
    min_node_height: Pt,
    displaced_labels: Option<ChartSankeyDisplacedStats>,
    skip_occlusions: usize,
}

impl ChartSankeyStats {
    /// Constructs validated Sankey layout telemetry enforcing stage/node/link cardinality,
    /// positive `col_gap`, non-negative `min_node_height`, consistent `displaced_labels` bounds,
    /// and zero `skip_occlusions` on 2-stage charts.
    pub fn new(
        stages: usize,
        nodes: usize,
        links: usize,
        col_gap: Pt,
        min_node_height: Pt,
        displaced_labels: Option<ChartSankeyDisplacedStats>,
        skip_occlusions: usize,
    ) -> Result<Self, ChartError> {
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
        if !col_gap.is_positive() {
            return Err(ChartError::Geometry(GeometryError {
                field: "sankey.col_gap",
                value: col_gap.get(),
                kind: GeometryErrorKind::NonPositive,
            }));
        }
        if !min_node_height.is_non_negative() {
            return Err(ChartError::Geometry(GeometryError {
                field: "sankey.min_node_height",
                value: min_node_height.get(),
                kind: GeometryErrorKind::Negative,
            }));
        }
        if let Some(dl) = displaced_labels {
            if dl.displaced() > nodes {
                return Err(ChartError::InvalidInput {
                    field: "sankey.displaced_labels",
                    message: format!(
                        "displaced count ({}) must not exceed nodes ({nodes})",
                        dl.displaced()
                    ),
                });
            }
            if dl.min_interior_gap().is_some() != (stages >= 3) {
                return Err(ChartError::InvalidInput {
                    field: "sankey.displaced_labels",
                    message: format!(
                        "min_interior_gap presence ({}) must match stages >= 3 (stages = {stages})",
                        dl.min_interior_gap().is_some()
                    ),
                });
            }
        }
        if stages == 2 && skip_occlusions > 0 {
            return Err(ChartError::InvalidInput {
                field: "sankey.skip_occlusions",
                message: format!(
                    "skip_occlusions ({skip_occlusions}) must be 0 for 2-stage sankey charts"
                ),
            });
        }
        Ok(Self {
            stages,
            nodes,
            links,
            col_gap,
            min_node_height,
            displaced_labels,
            skip_occlusions,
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

    pub const fn col_gap(self) -> Pt {
        self.col_gap
    }

    pub const fn min_node_height(self) -> Pt {
        self.min_node_height
    }

    pub const fn displaced_labels(self) -> Option<ChartSankeyDisplacedStats> {
        self.displaced_labels
    }

    pub const fn skip_occlusions(self) -> usize {
        self.skip_occlusions
    }
}

/// Omitted treemap tile or group label paired with its validated positive share in `(0.0, 1.0]`.
#[derive(Debug, Clone)]
pub struct ChartTreemapOmittedLabel {
    label: String,
    share: f64,
}

impl ChartTreemapOmittedLabel {
    /// Constructs a validated omitted treemap label (`!label.trim().is_empty()`, `share` finite in `(0.0, 1.0]`).
    pub fn new(label: String, share: f64) -> Result<Self, ChartError> {
        if label.trim().is_empty() {
            return Err(ChartError::InvalidInput {
                field: "treemap.omitted_label.label",
                message: "label must not be blank".to_owned(),
            });
        }
        if !share.is_finite() || share <= 0.0 || share > 1.0 {
            return Err(ChartError::InvalidInput {
                field: "treemap.omitted_label.share",
                message: format!("share must be finite and in (0.0, 1.0] (got {share})"),
            });
        }
        Ok(Self { label, share })
    }

    pub fn label(&self) -> &str {
        &self.label
    }

    pub const fn share(&self) -> f64 {
        self.share
    }
}

impl PartialEq for ChartTreemapOmittedLabel {
    fn eq(&self, other: &Self) -> bool {
        self.label == other.label && self.share.to_bits() == other.share.to_bits()
    }
}

impl Eq for ChartTreemapOmittedLabel {}

impl Hash for ChartTreemapOmittedLabel {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.label.hash(state);
        self.share.to_bits().hash(state);
    }
}

/// Progressive label tier counts (`full` vs `name_only` vs `omitted`) and capped top omitted preview.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ChartTreemapLabelBreakdown {
    full: usize,
    name_only: usize,
    omitted_total: usize,
    top_omitted: Vec<ChartTreemapOmittedLabel>,
}

impl ChartTreemapLabelBreakdown {
    /// Constructs validated treemap label tier counts enforcing exact preview cap
    /// (`top_omitted.len() == omitted_total.min(MAX_TREEMAP_OMITTED_PREVIEW)`) and overflow safety.
    pub fn new(
        full: usize,
        name_only: usize,
        omitted_total: usize,
        top_omitted: Vec<ChartTreemapOmittedLabel>,
    ) -> Result<Self, ChartError> {
        let Some(fitted) = full.checked_add(name_only) else {
            return Err(ChartError::InvalidInput {
                field: "treemap.label_breakdown",
                message: format!("full ({full}) + name_only ({name_only}) overflows usize"),
            });
        };
        if fitted.checked_add(omitted_total).is_none() {
            return Err(ChartError::InvalidInput {
                field: "treemap.label_breakdown",
                message: format!(
                    "fitted ({fitted}) + omitted_total ({omitted_total}) overflows usize"
                ),
            });
        }
        let expected_preview = omitted_total.min(MAX_TREEMAP_OMITTED_PREVIEW);
        if top_omitted.len() != expected_preview {
            return Err(ChartError::InvalidInput {
                field: "treemap.label_breakdown.top_omitted",
                message: format!(
                    "top_omitted length ({}) must equal omitted_total.min({MAX_TREEMAP_OMITTED_PREVIEW}) ({expected_preview})",
                    top_omitted.len()
                ),
            });
        }
        Ok(Self {
            full,
            name_only,
            omitted_total,
            top_omitted,
        })
    }

    pub const fn full(&self) -> usize {
        self.full
    }

    pub const fn name_only(&self) -> usize {
        self.name_only
    }

    pub const fn fitted(&self) -> usize {
        self.full + self.name_only
    }

    pub const fn omitted_total(&self) -> usize {
        self.omitted_total
    }

    pub const fn total(&self) -> usize {
        self.full + self.name_only + self.omitted_total
    }

    pub fn top_omitted(&self) -> &[ChartTreemapOmittedLabel] {
        &self.top_omitted
    }
}

/// Construction inputs for `ChartTreemapStats::new`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChartTreemapStatsInput {
    pub tiling: TreemapTiling,
    pub groups: Option<usize>,
    pub groups_drawn: Option<usize>,
    pub tiles: usize,
    pub tiles_drawn: usize,
    pub group_labels: Option<ChartTreemapLabelBreakdown>,
    pub tile_labels: Option<ChartTreemapLabelBreakdown>,
    pub group_totals: Option<(usize, usize)>,
    pub min_tile_dim: Option<Pt>,
}

/// Solved group/tile drawn counts, progressive label breakdowns, and minimum tile dimension for
/// rendered `treemap` and `groupedTreemap` charts.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ChartTreemapStats {
    tiling: TreemapTiling,
    groups: Option<usize>,
    groups_drawn: Option<usize>,
    tiles: usize,
    tiles_drawn: usize,
    group_labels: Option<ChartTreemapLabelBreakdown>,
    tile_labels: Option<ChartTreemapLabelBreakdown>,
    group_totals: Option<(usize, usize)>,
    min_tile_dim: Option<Pt>,
}

impl ChartTreemapStats {
    /// Constructs validated treemap telemetry enforcing non-empty tile count, drawn bounds,
    /// label tier totals matching group/tile counts, `group_totals` invariants, and `min_tile_dim`
    /// presence iff `tiles_drawn > 0`.
    pub fn new(input: ChartTreemapStatsInput) -> Result<Self, ChartError> {
        let ChartTreemapStatsInput {
            tiling,
            groups,
            groups_drawn,
            tiles,
            tiles_drawn,
            group_labels,
            tile_labels,
            group_totals,
            min_tile_dim,
        } = input;
        if tiles == 0 {
            return Err(ChartError::InvalidInput {
                field: "treemap.tiles",
                message: "tiles must be at least 1".to_owned(),
            });
        }
        if tiles_drawn > tiles {
            return Err(ChartError::InvalidInput {
                field: "treemap.tiles_drawn",
                message: format!("tiles_drawn ({tiles_drawn}) must not exceed tiles ({tiles})"),
            });
        }
        match (groups, groups_drawn) {
            (Some(g), Some(gd)) => {
                if g == 0 || g > tiles {
                    return Err(ChartError::InvalidInput {
                        field: "treemap.groups",
                        message: format!("groups ({g}) must be within 1..={tiles}"),
                    });
                }
                if gd > g {
                    return Err(ChartError::InvalidInput {
                        field: "treemap.groups_drawn",
                        message: format!("groups_drawn ({gd}) must not exceed groups ({g})"),
                    });
                }
                if gd == 0 && tiles_drawn > 0 {
                    return Err(ChartError::InvalidInput {
                        field: "treemap.tiles_drawn",
                        message: format!(
                            "tiles_drawn ({tiles_drawn}) must be 0 when groups_drawn is 0"
                        ),
                    });
                }
            }
            (None, None) => {
                if tiling != TreemapTiling::Squarified {
                    return Err(ChartError::InvalidInput {
                        field: "treemap.tiling",
                        message: "tiling = Columns requires groups and groups_drawn to be Some"
                            .to_owned(),
                    });
                }
            }
            (Some(_), None) | (None, Some(_)) => {
                return Err(ChartError::InvalidInput {
                    field: "treemap.groups_drawn",
                    message: "groups_drawn must be Some iff groups is Some".to_owned(),
                });
            }
        }
        if let Some((fitted, total)) = group_totals {
            let (Some(g), Some(gd)) = (groups, groups_drawn) else {
                return Err(ChartError::InvalidInput {
                    field: "treemap.group_totals",
                    message: "group_totals requires groups and groups_drawn to be Some".to_owned(),
                });
            };
            if tiling != TreemapTiling::Columns {
                return Err(ChartError::InvalidInput {
                    field: "treemap.group_totals",
                    message: "group_totals requires tiling = Columns".to_owned(),
                });
            }
            if total != g {
                return Err(ChartError::InvalidInput {
                    field: "treemap.group_totals",
                    message: format!("group_totals total ({total}) must equal groups ({g})"),
                });
            }
            if fitted > gd {
                return Err(ChartError::InvalidInput {
                    field: "treemap.group_totals",
                    message: format!(
                        "group_totals fitted ({fitted}) must not exceed groups_drawn ({gd})"
                    ),
                });
            }
        }
        if let Some(ref gl) = group_labels {
            let (Some(g), Some(gd)) = (groups, groups_drawn) else {
                return Err(ChartError::InvalidInput {
                    field: "treemap.group_labels",
                    message: "group_labels requires groups and groups_drawn to be Some".to_owned(),
                });
            };
            if gl.total() != g {
                return Err(ChartError::InvalidInput {
                    field: "treemap.group_labels",
                    message: format!(
                        "group_labels total ({}) must equal groups ({g})",
                        gl.total()
                    ),
                });
            }
            if gl.fitted() > gd {
                return Err(ChartError::InvalidInput {
                    field: "treemap.group_labels",
                    message: format!(
                        "group_labels fitted ({}) must not exceed groups_drawn ({gd})",
                        gl.fitted()
                    ),
                });
            }
        }
        if let Some(ref tl) = tile_labels {
            if tl.total() != tiles {
                return Err(ChartError::InvalidInput {
                    field: "treemap.tile_labels",
                    message: format!(
                        "tile_labels total ({}) must equal tiles ({tiles})",
                        tl.total()
                    ),
                });
            }
            if tl.fitted() > tiles_drawn {
                return Err(ChartError::InvalidInput {
                    field: "treemap.tile_labels",
                    message: format!(
                        "tile_labels fitted ({}) must not exceed tiles_drawn ({tiles_drawn})",
                        tl.fitted()
                    ),
                });
            }
        }
        match min_tile_dim {
            Some(dim) => {
                if tiles_drawn == 0 {
                    return Err(ChartError::InvalidInput {
                        field: "treemap.min_tile_dim",
                        message: "min_tile_dim must be None when tiles_drawn is 0".to_owned(),
                    });
                }
                if !dim.is_positive() {
                    return Err(ChartError::Geometry(GeometryError {
                        field: "treemap.min_tile_dim",
                        value: dim.get(),
                        kind: GeometryErrorKind::NonPositive,
                    }));
                }
            }
            None => {
                if tiles_drawn > 0 {
                    return Err(ChartError::InvalidInput {
                        field: "treemap.min_tile_dim",
                        message: format!(
                            "min_tile_dim must be Some when tiles_drawn ({tiles_drawn}) > 0"
                        ),
                    });
                }
            }
        }
        Ok(Self {
            tiling,
            groups,
            groups_drawn,
            tiles,
            tiles_drawn,
            group_labels,
            tile_labels,
            group_totals,
            min_tile_dim,
        })
    }

    pub const fn tiling(&self) -> TreemapTiling {
        self.tiling
    }

    pub const fn groups(&self) -> Option<usize> {
        self.groups
    }

    pub const fn groups_drawn(&self) -> Option<usize> {
        self.groups_drawn
    }

    pub const fn tiles(&self) -> usize {
        self.tiles
    }

    pub const fn tiles_drawn(&self) -> usize {
        self.tiles_drawn
    }

    pub fn group_labels(&self) -> Option<&ChartTreemapLabelBreakdown> {
        self.group_labels.as_ref()
    }

    pub fn tile_labels(&self) -> Option<&ChartTreemapLabelBreakdown> {
        self.tile_labels.as_ref()
    }

    pub const fn group_totals(&self) -> Option<(usize, usize)> {
        self.group_totals
    }

    pub const fn min_tile_dim(&self) -> Option<Pt> {
        self.min_tile_dim
    }
}

/// Validated thinned category-tick telemetry (`1 <= rendered < total`) for rendered vertical Cartesian charts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ChartCategoryTickStats {
    rendered: usize,
    total: usize,
}

impl ChartCategoryTickStats {
    /// Constructs validated thinned category-tick counts, requiring `1 <= rendered < total`.
    pub fn new(rendered: usize, total: usize) -> Result<Self, ChartError> {
        if rendered == 0 {
            return Err(ChartError::InvalidInput {
                field: "category_ticks.rendered",
                message: "rendered must be at least 1".to_owned(),
            });
        }
        if rendered >= total {
            return Err(ChartError::InvalidInput {
                field: "category_ticks.rendered",
                message: format!(
                    "rendered count ({rendered}) must be strictly less than total ({total})"
                ),
            });
        }
        Ok(Self { rendered, total })
    }

    pub const fn rendered(self) -> usize {
        self.rendered
    }

    pub const fn total(self) -> usize {
        self.total
    }
}

/// Pure backend-neutral vector chart output in viewport-local top-left `pt` coordinates.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChartScene {
    pub viewport: ChartViewport,
    pub plot_box: Rect,
    pub font_families: Vec<String>,
    pub primitives: Vec<ChartPrimitive>,
    pub zero_baseline: Option<ChartGeometryAnchor>,
    pub compact_mode: ChartCompactMode,
    pub clip_state: ChartClipState,
    pub domains: Option<ChartResolvedDomains>,
    pub category_ticks: Option<ChartCategoryTickStats>,
    pub legend: Option<ChartLegendStats>,
    pub value_labels: Option<ChartValueLabelStats>,
    pub segment_labels: Option<ChartSegmentLabelStats>,
    pub end_labels: Option<ChartEndLabelStats>,
    pub stacked_area: Option<ChartStackedAreaStats>,
    pub polar: Option<ChartPolarStats>,
    pub sankey: Option<ChartSankeyStats>,
    pub treemap: Option<ChartTreemapStats>,
}

impl ChartScene {
    /// Iterates every leaf primitive in the scene in paint order, descending through `ClipRect` and `Tagged`.
    #[cfg(test)]
    pub(crate) fn iter_leaves(&self) -> impl Iterator<Item = &ChartPrimitive> {
        ChartPrimitive::iter_leaves(&self.primitives)
    }

    /// Iterates every leaf primitive inside all `ClipRect` containers in paint order.
    #[cfg(test)]
    pub(crate) fn iter_clipped_leaves(&self) -> impl Iterator<Item = &ChartPrimitive> {
        self.primitives
            .iter()
            .filter_map(|p| match p {
                ChartPrimitive::ClipRect { children, .. } => Some(children.as_slice()),
                ChartPrimitive::Rect { .. }
                | ChartPrimitive::Line { .. }
                | ChartPrimitive::Path { .. }
                | ChartPrimitive::Polygon { .. }
                | ChartPrimitive::Circle { .. }
                | ChartPrimitive::Text(_)
                | ChartPrimitive::Tagged { .. } => None,
            })
            .flat_map(ChartPrimitive::iter_leaves)
    }
}

/// Normalizes `\r\n`/`\r`/`\n`/`\t` to `' '`, escapes `\` and `"`, and truncates after
/// `max_chars` Unicode scalar values with `"..."` iff strictly longer.
pub(crate) fn truncate_inline_text(raw: &str, max_chars: usize) -> String {
    let mut out = String::with_capacity(raw.len().min(max_chars.saturating_mul(2)));
    let mut chars = raw.chars().peekable();
    let mut count = 0_usize;
    let mut truncated = false;
    while let Some(ch) = chars.next() {
        let normalized = match ch {
            '\r' => {
                if chars.peek() == Some(&'\n') {
                    chars.next();
                }
                ' '
            }
            '\n' | '\t' => ' ',
            other => other,
        };
        if count == max_chars {
            truncated = true;
            break;
        }
        count += 1;
        match normalized {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            other => out.push(other),
        }
    }
    if truncated {
        out.push_str("...");
    }
    out
}

/// Formats `raw` as a double-quoted, inline-normalized, `MAX_COLLISION_TEXT_CHARS`-capped culprit token.
pub(crate) fn quote_collision_text(raw: &str) -> String {
    format!(
        "\"{}\"",
        truncate_inline_text(raw, MAX_COLLISION_TEXT_CHARS)
    )
}

/// Formats capped inline culprit details (` [<item1>, <item2>, <item3>, +<rest> more]`) for a
/// counted `CHART_LABEL_COLLISION` reason clause.
pub(crate) fn format_collision_details(total: usize, items: &[String]) -> String {
    let shown = items.len().min(MAX_INLINE_COLLISION_DETAILS);
    if shown == 0 {
        return String::new();
    }
    let mut out = String::from(" [");
    for (idx, item) in items.iter().take(shown).enumerate() {
        if idx > 0 {
            out.push_str(", ");
        }
        out.push_str(item);
    }
    let rest = total.saturating_sub(shown);
    if rest > 0 {
        let _ = write!(out, ", +{rest} more");
    }
    out.push(']');
    out
}

/// Placed label bounding box paired with its owned rendered text for collision reporting.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct LabeledRect {
    pub(crate) rect: Rect,
    pub(crate) text: String,
}

/// Bounded culprit accumulator pairing total count with at most `MAX_INLINE_COLLISION_DETAILS` entries.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct CollisionDetailList {
    total: usize,
    preview: Vec<String>,
}

impl CollisionDetailList {
    pub(crate) fn record(&mut self, detail: impl FnOnce() -> String) {
        self.total += 1;
        if self.preview.len() < MAX_INLINE_COLLISION_DETAILS {
            self.preview.push(detail());
        }
    }

    pub(crate) const fn count(&self) -> usize {
        self.total
    }

    pub(crate) fn suffix(&self) -> String {
        format_collision_details(self.total, &self.preview)
    }
}

/// Chart-local diagnostic lifted 1:1 into `Diagnostic` by Pass 3 layout.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChartDiagnostic {
    pub code: DiagnosticCode,
    pub severity: Severity,
    pub message: String,
}

/// Input bundle for `ChartOutput::too_small`.
pub(crate) struct ChartTooSmallInput<'a> {
    pub viewport: ChartViewport,
    pub plot_box: Rect,
    pub compact_mode: ChartCompactMode,
    pub font_families: &'a [String],
    pub domains: Option<ChartResolvedDomains>,
    pub message: String,
    pub missing_glyphs: &'a [MissingGlyph],
}

/// Complete chart render output pairing vector scene and collected diagnostics.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChartOutput {
    pub scene: ChartScene,
    pub diagnostics: Vec<ChartDiagnostic>,
}

impl ChartOutput {
    /// Builds an empty `ChartScene` carrying `CHART_TOO_SMALL` and any pre-measured
    /// `MISSING_GLYPH` diagnostics.
    pub(crate) fn too_small(input: ChartTooSmallInput<'_>) -> Self {
        let mut diagnostics = vec![ChartDiagnostic {
            code: DiagnosticCode::ChartTooSmall,
            severity: Severity::Error,
            message: input.message,
        }];
        if let Some(missing_msg) = format_missing_glyphs_message(input.missing_glyphs) {
            diagnostics.push(ChartDiagnostic {
                code: DiagnosticCode::MissingGlyph,
                severity: Severity::Error,
                message: missing_msg,
            });
        }
        Self {
            scene: ChartScene {
                viewport: input.viewport,
                plot_box: input.plot_box,
                font_families: input.font_families.to_vec(),
                primitives: Vec::new(),
                zero_baseline: None,
                compact_mode: input.compact_mode,
                clip_state: ChartClipState::Unclipped,
                domains: input.domains,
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
}

/// Resolves a `ChartText` vertical anchor `y` to its alphabetic baseline `y` in top-left `pt`.
pub fn resolve_baseline_y(y: Pt, cap_height: Pt, baseline: ChartTextBaseline) -> Pt {
    let offset = match baseline {
        ChartTextBaseline::Alphabetic => 0.0_f64,
        ChartTextBaseline::CapCenter => 0.5_f64 * f64::from(cap_height.get()),
        ChartTextBaseline::Hanging => f64::from(cap_height.get()),
    };
    let resolved = f64::from(y.get()) + offset;
    Pt::from_f64_saturated(resolved)
}

/// Computes the exact center `Point` of a quantized `Rect` for `ChartGeometryAnchor::Center`.
pub(crate) fn rect_center(field: &'static str, rect: Rect) -> Result<Point, ChartError> {
    let cx = f64::from(rect.x().get()) + 0.5 * f64::from(rect.width().get());
    let cy = f64::from(rect.y().get()) + 0.5 * f64::from(rect.height().get());
    point_from_f64(field, cx, cy)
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

    pub(crate) const fn from_wrapped_line(line: &WrappedLine) -> Self {
        Self {
            width: line.width,
            ascent: line.ascent,
            descent: line.descent,
            cap_height: line.cap_height,
        }
    }
}

/// Computes `(top_offset, bottom_offset)` relative to a single-line `CapCenter` anchor y.
pub(crate) fn cap_center_offsets(metrics: TextBoxMetrics) -> (f64, f64) {
    let cap_h = f64::from(metrics.cap_height.get());
    let asc = f64::from(metrics.ascent.get()).max(cap_h);
    let desc = f64::from(metrics.descent.get());
    let top_offset = (asc - 0.5 * cap_h).max(0.0);
    let bottom_offset = (0.5 * cap_h + desc).max(0.0);
    (top_offset, bottom_offset)
}

/// Computes `(top_offset, bottom_offset)` relative to a single- or multi-line `CapCenter` block center.
pub(crate) fn block_cap_center_offsets(block: TextBlockMetrics) -> (f64, f64) {
    if block.line_count >= 2 {
        let half = 0.5 * f64::from(block.height.get());
        (half, half)
    } else {
        cap_center_offsets(block.single_line_box())
    }
}

/// Summary bounding metrics for a single- or multi-line chart text block (`Copy` for `BarLabelHost`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct TextBlockMetrics {
    pub width: Pt,
    pub height: Pt,
    pub first_ascent: Pt,
    pub first_cap_height: Pt,
    pub last_descent: Pt,
    pub line_count: usize,
}

impl TextBlockMetrics {
    pub(crate) fn from_box(metrics: TextBoxMetrics) -> Self {
        let asc = f64::from(metrics.ascent.get()).max(f64::from(metrics.cap_height.get()));
        let desc = f64::from(metrics.descent.get());
        let height = Pt::non_negative_from_f64_saturated((asc + desc).max(0.0));
        Self {
            width: metrics.width,
            height,
            first_ascent: metrics.ascent,
            first_cap_height: metrics.cap_height,
            last_descent: metrics.descent,
            line_count: 1,
        }
    }

    pub(crate) const fn single_line_box(self) -> TextBoxMetrics {
        TextBoxMetrics {
            width: self.width,
            ascent: self.first_ascent,
            descent: self.last_descent,
            cap_height: self.first_cap_height,
        }
    }

    pub(crate) fn first_above_cap_pt(self) -> f64 {
        let cap_h = f64::from(self.first_cap_height.get());
        let eff_asc = f64::from(self.first_ascent.get()).max(cap_h);
        (eff_asc - cap_h).max(0.0)
    }

    /// Full visual height (`asc.max(cap) + desc` directly in `f64` on single-line blocks to avoid
    /// `f32` round-trip drift, or `height` on multi-line blocks).
    pub(crate) fn total_height_f64(self) -> f64 {
        if self.line_count <= 1 {
            let cap_h = f64::from(self.first_cap_height.get());
            let asc = f64::from(self.first_ascent.get()).max(cap_h);
            let desc = f64::from(self.last_descent.get());
            asc + desc
        } else {
            f64::from(self.height.get())
        }
    }

    /// Extent above the last line's alphabetic baseline (`asc.max(cap)` in `f64` on single-line
    /// blocks, or `(height - last_descent).max(0.0)` on multi-line blocks).
    pub(crate) fn above_baseline_height_pt(self) -> f64 {
        if self.line_count <= 1 {
            f64::from(self.first_ascent.get()).max(f64::from(self.first_cap_height.get()))
        } else {
            (f64::from(self.height.get()) - f64::from(self.last_descent.get())).max(0.0)
        }
    }

    /// Extent below the first line's cap top (`cap_height + descent` in `f64` on single-line
    /// blocks, or `(height - first_above_cap_pt()).max(0.0)` on multi-line blocks).
    pub(crate) fn hanging_below_height_pt(self) -> f64 {
        if self.line_count <= 1 {
            f64::from(self.first_cap_height.get()) + f64::from(self.last_descent.get())
        } else {
            (f64::from(self.height.get()) - self.first_above_cap_pt()).max(0.0)
        }
    }

    /// Vertical line-band height matching `legend::measured_line_height` bit-for-bit on
    /// single-line blocks (`(ascent + descent).max(cap_height).max(font_size)`) and
    /// `height.max(font_size)` on multi-line blocks.
    pub(crate) fn line_height_pt(self, font_size: Pt) -> f64 {
        if self.line_count <= 1 {
            let ascent_descent =
                f64::from(self.first_ascent.get()) + f64::from(self.last_descent.get());
            let cap = f64::from(self.first_cap_height.get());
            ascent_descent.max(cap).max(f64::from(font_size.get()))
        } else {
            f64::from(self.height.get()).max(f64::from(font_size.get()))
        }
    }
}

/// Measured single line within a `MeasuredMultilineText` block with offsets relative to `block_top`.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct MeasuredTextLine {
    pub text: String,
    pub metrics: TextBoxMetrics,
    pub rel_top: f64,
    pub rel_base: f64,
    #[cfg(any(feature = "raster", test))]
    pub(crate) numeric: Option<ChartNumericText>,
}

/// Complete measured representation of a single- or multi-line chart text label.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct MeasuredMultilineText {
    pub text: String,
    pub lines: Vec<MeasuredTextLine>,
    pub block: TextBlockMetrics,
}

impl MeasuredMultilineText {
    /// Wraps an already-measured single-line `TextBoxMetrics` without re-shaping.
    pub(crate) fn from_single_line(text: String, metrics: TextBoxMetrics) -> Self {
        let eff_asc = f64::from(metrics.ascent.get()).max(f64::from(metrics.cap_height.get()));
        let block = TextBlockMetrics::from_box(metrics);
        Self {
            text: text.clone(),
            lines: vec![MeasuredTextLine {
                text,
                metrics,
                rel_top: 0.0,
                rel_base: eff_asc,
                #[cfg(any(feature = "raster", test))]
                numeric: None,
            }],
            block,
        }
    }

    /// Attaches optional numeric provenance from `resolved` onto the final line of `self`
    /// (covering both single-line numeric labels and multi-line labels whose final leaf is numeric).
    pub(crate) fn set_last_line_numeric_from(&mut self, resolved: ResolvedChartLabelText) {
        #[cfg(any(feature = "raster", test))]
        if let Some(last) = self.lines.last_mut() {
            last.numeric = resolved.numeric;
        }
        #[cfg(not(any(feature = "raster", test)))]
        let _ = resolved;
    }
}

/// Measures a `ResolvedChartLabelText` and attaches its optional numeric provenance onto the
/// measured line(s) without requiring `#[cfg]` boilerplate at call sites.
pub(crate) fn measure_resolved_label(
    resolved: ResolvedChartLabelText,
    style: &TextMeasureStyle<'_>,
    fonts: &dyn FontMeasurer,
    missing_glyphs: &mut Vec<MissingGlyph>,
) -> Result<MeasuredMultilineText, ChartError> {
    let mut measured = measure_multiline_text(&resolved.text, style, fonts, missing_glyphs)?;
    measured.set_last_line_numeric_from(resolved);
    Ok(measured)
}

/// Visual styling properties passed to `layout_multiline_text`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ChartTextRenderStyle {
    pub size: Pt,
    pub weight: u16,
    pub italic: bool,
    pub tnum: bool,
    pub color: Rgba,
}

/// Measures a single- or multi-line (`'\n'`-delimited) chart text label, recording all missing
/// glyphs in exact line order and computing `TextBlockMetrics` with `MULTILINE_LINE_GAP_RATIO`
/// (`0.20 * style.size`) visual line spacing.
pub(crate) fn measure_multiline_text(
    text: &str,
    style: &TextMeasureStyle<'_>,
    fonts: &dyn FontMeasurer,
    missing_glyphs: &mut Vec<MissingGlyph>,
) -> Result<MeasuredMultilineText, ChartError> {
    let raw_lines: Vec<&str> = text.split('\n').collect();
    if raw_lines.len() <= 1 {
        let line_str = raw_lines.first().copied().unwrap_or(text);
        let measured = fonts.measure_text(line_str, style);
        missing_glyphs.extend(measured.missing_glyphs.iter().copied());
        let metrics = TextBoxMetrics::from_measured(&measured);
        return Ok(MeasuredMultilineText::from_single_line(
            text.to_owned(),
            metrics,
        ));
    }

    let line_gap = MULTILINE_LINE_GAP_RATIO * f64::from(style.size.get());
    let mut lines = Vec::with_capacity(raw_lines.len());
    let mut cursor_y = 0.0_f64;
    let mut max_w = 0.0_f64;

    for (idx, &raw_line) in raw_lines.iter().enumerate() {
        let measured = fonts.measure_text(raw_line, style);
        missing_glyphs.extend(measured.missing_glyphs.iter().copied());
        let metrics = TextBoxMetrics::from_measured(&measured);
        let eff_asc = f64::from(metrics.ascent.get()).max(f64::from(metrics.cap_height.get()));
        let desc = f64::from(metrics.descent.get());
        let line_h = (eff_asc + desc).max(0.0);
        let rel_top = cursor_y;
        let rel_base = rel_top + eff_asc;
        cursor_y += line_h;
        if idx + 1 < raw_lines.len() {
            cursor_y += line_gap;
        }
        max_w = max_w.max(f64::from(metrics.width.get()));
        lines.push(MeasuredTextLine {
            text: raw_line.to_owned(),
            metrics,
            rel_top,
            rel_base,
            #[cfg(any(feature = "raster", test))]
            numeric: None,
        });
    }

    let first = lines.first().map(|l| l.metrics).unwrap_or(TextBoxMetrics {
        width: Pt::ZERO,
        ascent: Pt::ZERO,
        descent: Pt::ZERO,
        cap_height: Pt::ZERO,
    });
    let last = lines.last().map(|l| l.metrics).unwrap_or(first);
    let block = TextBlockMetrics {
        width: pt_non_neg_from_f64("text_block.width", max_w)?,
        height: pt_non_neg_from_f64("text_block.height", cursor_y)?,
        first_ascent: first.ascent,
        first_cap_height: first.cap_height,
        last_descent: last.descent,
        line_count: lines.len(),
    };
    Ok(MeasuredMultilineText {
        text: text.to_owned(),
        lines,
        block,
    })
}

/// Computes the exact axis-aligned bounding `Rect` for a single- or multi-line `TextBlockMetrics`.
///
/// Delegates directly to `chart_text_aabb` when `block.line_count <= 1` for bit-for-bit parity.
pub(crate) fn chart_text_block_aabb(
    position: Point,
    anchor: ChartTextAnchor,
    baseline: ChartTextBaseline,
    block: TextBlockMetrics,
) -> Result<Rect, ChartError> {
    if block.line_count <= 1 {
        return chart_text_aabb(position, anchor, baseline, block.single_line_box());
    }
    let x = f64::from(position.x.get());
    let w = f64::from(block.width.get());
    let left = match anchor {
        ChartTextAnchor::Start => x,
        ChartTextAnchor::Middle => x - 0.5 * w,
        ChartTextAnchor::End => x - w,
    };
    let total_h = f64::from(block.height.get());
    let pos_y = f64::from(position.y.get());
    let block_top = match baseline {
        ChartTextBaseline::Hanging => pos_y - block.first_above_cap_pt(),
        ChartTextBaseline::Alphabetic => {
            let desc_last = f64::from(block.last_descent.get());
            pos_y + desc_last - total_h
        }
        ChartTextBaseline::CapCenter => pos_y - 0.5 * total_h,
    };
    Ok(Rect::new(
        pt_from_f64("text_block_aabb.x", left)?,
        pt_from_f64("text_block_aabb.y", block_top)?,
        block.width,
        block.height,
    )?)
}

/// Emits one `ChartPrimitive::Text` leaf (single-line, requested `baseline`) or stacked
/// `ChartPrimitive::Text` leaves (`Alphabetic` baseline when `line_count >= 2`) alongside the
/// exact union bounding `Rect`.
pub(crate) fn layout_multiline_text(
    measured: &MeasuredMultilineText,
    position: Point,
    anchor: ChartTextAnchor,
    baseline: ChartTextBaseline,
    style: ChartTextRenderStyle,
) -> Result<(Vec<ChartPrimitive>, Rect), ChartError> {
    if measured.lines.len() <= 1 {
        let rect = chart_text_aabb(position, anchor, baseline, measured.block.single_line_box())?;
        let leaf = ChartPrimitive::Text(ChartText {
            content: measured.text.clone(),
            position,
            anchor,
            baseline,
            size: style.size,
            weight: style.weight,
            italic: style.italic,
            tnum: style.tnum,
            color: style.color,
            #[cfg(any(feature = "raster", test))]
            numeric: measured
                .lines
                .first()
                .and_then(|line| line.numeric.clone())
                .map(Box::new),
        });
        return Ok((vec![leaf], rect));
    }

    let rect = chart_text_block_aabb(position, anchor, baseline, measured.block)?;
    let block_top = f64::from(rect.y().get());
    let mut leaves = Vec::with_capacity(measured.lines.len());
    for line in &measured.lines {
        let leaf_y = pt_from_f64("multiline_text.y", block_top + line.rel_base)?;
        leaves.push(ChartPrimitive::Text(ChartText {
            content: line.text.clone(),
            position: Point {
                x: position.x,
                y: leaf_y,
            },
            anchor,
            baseline: ChartTextBaseline::Alphabetic,
            size: style.size,
            weight: style.weight,
            italic: style.italic,
            tnum: style.tnum,
            color: style.color,
            #[cfg(any(feature = "raster", test))]
            numeric: line.numeric.clone().map(Box::new),
        }));
    }
    Ok((leaves, rect))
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

#[cfg(test)]
mod tests {
    use std::collections::hash_map::DefaultHasher;
    use std::hash::{Hash, Hasher};
    use std::num::NonZeroUsize;

    use crate::charts::scene::{
        ChartAxisBounds, ChartCornerLegendLoc, ChartEndLabelStats, ChartError,
        ChartExternalLegendLoc, ChartLegendStats, ChartMarkerShape, ChartPolarStats,
        ChartPrimitive, ChartResolvedDomains, ChartSankeyDisplacedStats, ChartSankeyStats,
        ChartScene, ChartSegmentLabelStats, ChartSliceLabelStats, ChartStackedAreaStats,
        ChartStroke, ChartText, ChartTextAnchor, ChartTextBaseline, ChartTextRenderStyle,
        ChartTreemapLabelBreakdown, ChartTreemapOmittedLabel, ChartTreemapStats,
        ChartTreemapStatsInput, ChartViewport, CollisionDetailList, MAX_COLLISION_TEXT_CHARS,
        MeasuredMultilineText, chart_text_aabb, chart_text_block_aabb, format_collision_details,
        layout_multiline_text, marker_primitive, measure_multiline_text, quote_collision_text,
        resolve_baseline_y, truncate_inline_text,
    };
    use crate::geometry::{GeometryError, GeometryErrorKind, Point, Pt, Rect, Size};
    use crate::spec::{Rgba, StrokeStyle, TreemapTiling};
    use crate::text::TextMeasureStyle;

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

        // Compile-time check that all telemetry types and ChartScene implement Eq.
        fn assert_eq_trait<T: Eq>() {}
        assert_eq_trait::<ChartAxisBounds>();
        assert_eq_trait::<ChartResolvedDomains>();
        assert_eq_trait::<ChartExternalLegendLoc>();
        assert_eq_trait::<ChartCornerLegendLoc>();
        assert_eq_trait::<ChartLegendStats>();
        assert_eq_trait::<ChartSegmentLabelStats>();
        assert_eq_trait::<ChartEndLabelStats>();
        assert_eq_trait::<ChartStackedAreaStats>();
        assert_eq_trait::<ChartSliceLabelStats>();
        assert_eq_trait::<ChartPolarStats>();
        assert_eq_trait::<ChartSankeyDisplacedStats>();
        assert_eq_trait::<ChartSankeyStats>();
        assert_eq_trait::<ChartTreemapOmittedLabel>();
        assert_eq_trait::<ChartTreemapLabelBreakdown>();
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
    fn chart_legend_end_label_and_stacked_area_stats_validate_and_hash_eq() {
        let ext = ChartLegendStats::External {
            loc: ChartExternalLegendLoc::Top,
            rows: NonZeroUsize::new(2).unwrap(),
        };
        let ext_copy = ChartLegendStats::External {
            loc: ChartExternalLegendLoc::Top,
            rows: NonZeroUsize::new(2).unwrap(),
        };
        let corner_clean = ChartLegendStats::Corner {
            loc: ChartCornerLegendLoc::UpperLeft,
            overlaps_series: false,
        };
        let corner_overlap = ChartLegendStats::Corner {
            loc: ChartCornerLegendLoc::UpperLeft,
            overlaps_series: true,
        };
        assert_eq!(ext, ext_copy);
        assert_eq!(hash_of(&ext), hash_of(&ext_copy));
        assert_ne!(corner_clean, corner_overlap);
        assert_ne!(ext, corner_clean);

        // ChartEndLabelStats invariants.
        assert!(matches!(
            ChartEndLabelStats::new(0, 0, Pt::ZERO),
            Err(ChartError::InvalidInput {
                field: "end_labels.total",
                ..
            })
        ));
        assert!(matches!(
            ChartEndLabelStats::new(2, 3, pt(4.0)),
            Err(ChartError::InvalidInput {
                field: "end_labels.displaced",
                ..
            })
        ));
        assert_eq!(
            ChartEndLabelStats::new(2, 1, pt(-1.0)),
            Err(ChartError::Geometry(GeometryError {
                field: "end_labels.max_shift",
                value: -1.0,
                kind: GeometryErrorKind::Negative,
            }))
        );
        assert!(matches!(
            ChartEndLabelStats::new(2, 0, pt(0.5)),
            Err(ChartError::InvalidInput {
                field: "end_labels.max_shift",
                ..
            })
        ));
        assert!(matches!(
            ChartEndLabelStats::new(2, 1, Pt::ZERO),
            Err(ChartError::InvalidInput {
                field: "end_labels.max_shift",
                ..
            })
        ));
        let clean_end = ChartEndLabelStats::new(3, 0, Pt::ZERO).unwrap();
        assert_eq!(clean_end.total(), 3);
        assert_eq!(clean_end.displaced(), 0);
        assert_eq!(clean_end.max_shift(), Pt::ZERO);
        let shifted_end = ChartEndLabelStats::new(3, 2, pt(8.5)).unwrap();
        let shifted_copy = ChartEndLabelStats::new(3, 2, pt(8.5)).unwrap();
        assert_eq!(shifted_end, shifted_copy);
        assert_eq!(hash_of(&shifted_end), hash_of(&shifted_copy));
        assert_ne!(clean_end, shifted_end);

        // ChartStackedAreaStats invariants.
        for bad_h in [Pt::ZERO, pt(-0.0), pt(-2.0)] {
            assert_eq!(
                ChartStackedAreaStats::new(bad_h),
                Err(ChartError::Geometry(GeometryError {
                    field: "stacked_area.min_series_peak_height",
                    value: bad_h.get(),
                    kind: GeometryErrorKind::NonPositive,
                }))
            );
        }
        let area = ChartStackedAreaStats::new(pt(2.4)).unwrap();
        let area_copy = ChartStackedAreaStats::new(pt(2.4)).unwrap();
        assert_eq!(area.min_series_peak_height(), pt(2.4));
        assert_eq!(area, area_copy);
        assert_eq!(hash_of(&area), hash_of(&area_copy));
    }

    #[test]
    fn chart_sankey_stats_validates_invariants_and_hash_eq() {
        // ChartSankeyDisplacedStats validation.
        assert_eq!(
            ChartSankeyDisplacedStats::new(1, pt(-0.5), None),
            Err(ChartError::Geometry(GeometryError {
                field: "sankey.displaced_labels.max_shift",
                value: -0.5,
                kind: GeometryErrorKind::Negative,
            }))
        );
        assert!(matches!(
            ChartSankeyDisplacedStats::new(0, pt(1.0), None),
            Err(ChartError::InvalidInput {
                field: "sankey.displaced_labels.max_shift",
                ..
            })
        ));
        assert!(matches!(
            ChartSankeyDisplacedStats::new(1, Pt::ZERO, None),
            Err(ChartError::InvalidInput {
                field: "sankey.displaced_labels.max_shift",
                ..
            })
        ));

        let dl_no_gap = ChartSankeyDisplacedStats::new(0, Pt::ZERO, None).unwrap();
        let dl_with_gap = ChartSankeyDisplacedStats::new(2, pt(6.5), Some(pt(-3.2))).unwrap();
        let dl_too_many = ChartSankeyDisplacedStats::new(5, pt(4.0), Some(pt(2.0))).unwrap();

        for (stages, nodes, links, dl, skip, expected_field) in [
            (0, 0, 1, None, 0, "sankey.stages"),
            (1, 2, 1, None, 0, "sankey.stages"),
            (2, 1, 1, None, 0, "sankey.nodes"),
            (3, 2, 2, None, 0, "sankey.nodes"),
            (2, 2, 0, None, 0, "sankey.links"),
            (3, 4, 3, Some(dl_too_many), 0, "sankey.displaced_labels"),
            (2, 4, 3, Some(dl_with_gap), 0, "sankey.displaced_labels"),
            (3, 4, 3, Some(dl_no_gap), 0, "sankey.displaced_labels"),
            (2, 4, 3, Some(dl_no_gap), 1, "sankey.skip_occlusions"),
        ] {
            assert!(
                matches!(
                    ChartSankeyStats::new(stages, nodes, links, pt(40.0), pt(8.0), dl, skip),
                    Err(ChartError::InvalidInput { field, .. }) if field == expected_field
                ),
                "expected InvalidInput({expected_field}) for ({stages}, {nodes}, {links}, {dl:?}, {skip})"
            );
        }

        // Non-positive col_gap and negative min_node_height return Geometry errors.
        assert_eq!(
            ChartSankeyStats::new(2, 2, 1, Pt::ZERO, pt(8.0), None, 0),
            Err(ChartError::Geometry(GeometryError {
                field: "sankey.col_gap",
                value: 0.0,
                kind: GeometryErrorKind::NonPositive,
            }))
        );
        assert_eq!(
            ChartSankeyStats::new(2, 2, 1, pt(20.0), pt(-0.5), None, 0),
            Err(ChartError::Geometry(GeometryError {
                field: "sankey.min_node_height",
                value: -0.5,
                kind: GeometryErrorKind::Negative,
            }))
        );

        let stats =
            ChartSankeyStats::new(5, 12, 11, pt(64.5), pt(3.2), Some(dl_with_gap), 2).unwrap();
        let copy =
            ChartSankeyStats::new(5, 12, 11, pt(64.5), pt(3.2), Some(dl_with_gap), 2).unwrap();
        let two_stage =
            ChartSankeyStats::new(2, 2, 1, pt(80.0), Pt::ZERO, Some(dl_no_gap), 0).unwrap();
        assert_eq!(stats.stages(), 5);
        assert_eq!(stats.nodes(), 12);
        assert_eq!(stats.links(), 11);
        assert_eq!(stats.col_gap(), pt(64.5));
        assert_eq!(stats.min_node_height(), pt(3.2));
        assert_eq!(stats.displaced_labels(), Some(dl_with_gap));
        assert_eq!(stats.skip_occlusions(), 2);
        assert_eq!(stats, copy);
        assert_eq!(hash_of(&stats), hash_of(&copy));
        assert_ne!(stats, two_stage);
        assert_eq!(two_stage.min_node_height(), Pt::ZERO);
    }

    #[test]
    fn chart_treemap_stats_validates_invariants_and_hash_eq() {
        // ChartTreemapOmittedLabel validation and to_bits Eq/Hash.
        for bad_label in ["", "   \t\n "] {
            assert!(matches!(
                ChartTreemapOmittedLabel::new(bad_label.to_owned(), 0.1),
                Err(ChartError::InvalidInput {
                    field: "treemap.omitted_label.label",
                    ..
                })
            ));
        }
        for bad_share in [0.0, -0.0, -0.1, 1.01, f64::NAN, f64::INFINITY] {
            assert!(matches!(
                ChartTreemapOmittedLabel::new("Tiny".to_owned(), bad_share),
                Err(ChartError::InvalidInput {
                    field: "treemap.omitted_label.share",
                    ..
                })
            ));
        }
        let omit1 = ChartTreemapOmittedLabel::new("Rail".to_owned(), 0.022).unwrap();
        let omit1_copy = ChartTreemapOmittedLabel::new("Rail".to_owned(), 0.022).unwrap();
        let omit2 = ChartTreemapOmittedLabel::new("Metals".to_owned(), 0.008).unwrap();
        let omit3 = ChartTreemapOmittedLabel::new("Other".to_owned(), 0.003).unwrap();
        assert_eq!(omit1, omit1_copy);
        assert_eq!(hash_of(&omit1), hash_of(&omit1_copy));
        assert_ne!(omit1, omit2);

        // ChartTreemapLabelBreakdown validation.
        assert!(matches!(
            ChartTreemapLabelBreakdown::new(usize::MAX, 1, 0, Vec::new()),
            Err(ChartError::InvalidInput {
                field: "treemap.label_breakdown",
                ..
            })
        ));
        assert!(matches!(
            ChartTreemapLabelBreakdown::new(
                1,
                0,
                usize::MAX,
                vec![omit1.clone(), omit2.clone(), omit3.clone()]
            ),
            Err(ChartError::InvalidInput {
                field: "treemap.label_breakdown",
                ..
            })
        ));
        assert!(matches!(
            ChartTreemapLabelBreakdown::new(5, 0, 2, vec![omit1.clone()]),
            Err(ChartError::InvalidInput {
                field: "treemap.label_breakdown.top_omitted",
                ..
            })
        ));
        assert!(matches!(
            ChartTreemapLabelBreakdown::new(5, 0, 5, vec![omit1.clone(), omit2.clone()]),
            Err(ChartError::InvalidInput {
                field: "treemap.label_breakdown.top_omitted",
                ..
            })
        ));
        let bd_capped = ChartTreemapLabelBreakdown::new(
            2,
            1,
            5,
            vec![omit1.clone(), omit2.clone(), omit3.clone()],
        )
        .unwrap();
        assert_eq!(bd_capped.full(), 2);
        assert_eq!(bd_capped.name_only(), 1);
        assert_eq!(bd_capped.fitted(), 3);
        assert_eq!(bd_capped.omitted_total(), 5);
        assert_eq!(bd_capped.total(), 8);
        assert_eq!(bd_capped.top_omitted().len(), 3);

        let bd_clean_2 = ChartTreemapLabelBreakdown::new(2, 0, 0, Vec::new()).unwrap();
        let bd_clean_4 = ChartTreemapLabelBreakdown::new(4, 0, 0, Vec::new()).unwrap();
        let bd_one_omit_2 = ChartTreemapLabelBreakdown::new(1, 0, 1, vec![omit1.clone()]).unwrap();
        let bd_all_omit_4 = ChartTreemapLabelBreakdown::new(
            0,
            0,
            4,
            vec![omit1.clone(), omit2.clone(), omit3.clone()],
        )
        .unwrap();

        let treemap_stats =
            |groups, groups_drawn, tiles, tiles_drawn, group_labels, tile_labels, min_tile_dim| {
                ChartTreemapStats::new(ChartTreemapStatsInput {
                    tiling: TreemapTiling::Squarified,
                    groups,
                    groups_drawn,
                    tiles,
                    tiles_drawn,
                    group_labels,
                    group_totals: None,
                    tile_labels,
                    min_tile_dim,
                })
            };

        // ChartTreemapStats invalid combinations.
        assert!(matches!(
            treemap_stats(None, None, 0, 0, None, None, None),
            Err(ChartError::InvalidInput {
                field: "treemap.tiles",
                ..
            })
        ));
        assert!(matches!(
            treemap_stats(None, None, 4, 5, None, None, Some(pt(4.0))),
            Err(ChartError::InvalidInput {
                field: "treemap.tiles_drawn",
                ..
            })
        ));
        assert!(matches!(
            treemap_stats(Some(2), None, 4, 4, None, None, Some(pt(4.0))),
            Err(ChartError::InvalidInput {
                field: "treemap.groups_drawn",
                ..
            })
        ));
        assert!(matches!(
            treemap_stats(None, Some(2), 4, 4, None, None, Some(pt(4.0))),
            Err(ChartError::InvalidInput {
                field: "treemap.groups_drawn",
                ..
            })
        ));
        assert!(matches!(
            treemap_stats(Some(0), Some(0), 4, 0, None, None, None),
            Err(ChartError::InvalidInput {
                field: "treemap.groups",
                ..
            })
        ));
        assert!(matches!(
            treemap_stats(Some(5), Some(5), 4, 4, None, None, Some(pt(4.0))),
            Err(ChartError::InvalidInput {
                field: "treemap.groups",
                ..
            })
        ));
        assert!(matches!(
            treemap_stats(Some(2), Some(3), 4, 4, None, None, Some(pt(4.0))),
            Err(ChartError::InvalidInput {
                field: "treemap.groups_drawn",
                ..
            })
        ));
        // groups_drawn == Some(0) && tiles_drawn > 0 is rejected.
        assert!(matches!(
            treemap_stats(Some(2), Some(0), 4, 1, None, None, Some(pt(4.0))),
            Err(ChartError::InvalidInput {
                field: "treemap.tiles_drawn",
                ..
            })
        ));
        // group_labels without groups or mismatched total/drawn.
        assert!(matches!(
            treemap_stats(
                None,
                None,
                4,
                4,
                Some(bd_clean_2.clone()),
                None,
                Some(pt(4.0))
            ),
            Err(ChartError::InvalidInput {
                field: "treemap.group_labels",
                ..
            })
        ));
        assert!(matches!(
            treemap_stats(
                Some(3),
                Some(3),
                4,
                4,
                Some(bd_clean_2.clone()),
                None,
                Some(pt(4.0))
            ),
            Err(ChartError::InvalidInput {
                field: "treemap.group_labels",
                ..
            })
        ));
        assert!(matches!(
            treemap_stats(
                Some(2),
                Some(1),
                4,
                4,
                Some(bd_clean_2.clone()),
                None,
                Some(pt(4.0))
            ),
            Err(ChartError::InvalidInput {
                field: "treemap.group_labels",
                ..
            })
        ));
        // tile_labels mismatched total or fitted > tiles_drawn.
        assert!(matches!(
            treemap_stats(
                None,
                None,
                4,
                4,
                None,
                Some(bd_clean_2.clone()),
                Some(pt(4.0))
            ),
            Err(ChartError::InvalidInput {
                field: "treemap.tile_labels",
                ..
            })
        ));
        assert!(matches!(
            treemap_stats(
                None,
                None,
                4,
                3,
                None,
                Some(bd_clean_4.clone()),
                Some(pt(4.0))
            ),
            Err(ChartError::InvalidInput {
                field: "treemap.tile_labels",
                ..
            })
        ));
        // min_tile_dim presence and positivity.
        assert!(matches!(
            treemap_stats(None, None, 4, 4, None, None, None),
            Err(ChartError::InvalidInput {
                field: "treemap.min_tile_dim",
                ..
            })
        ));
        assert!(matches!(
            treemap_stats(None, None, 4, 0, None, None, Some(pt(1.0))),
            Err(ChartError::InvalidInput {
                field: "treemap.min_tile_dim",
                ..
            })
        ));
        assert_eq!(
            treemap_stats(None, None, 4, 4, None, None, Some(Pt::ZERO)),
            Err(ChartError::Geometry(GeometryError {
                field: "treemap.min_tile_dim",
                value: 0.0,
                kind: GeometryErrorKind::NonPositive,
            }))
        );

        // Columns tiling & group_totals invariants.
        assert!(matches!(
            ChartTreemapStats::new(ChartTreemapStatsInput {
                tiling: TreemapTiling::Columns,
                groups: None,
                groups_drawn: None,
                tiles: 4,
                tiles_drawn: 4,
                group_labels: None,
                group_totals: None,
                tile_labels: None,
                min_tile_dim: Some(pt(4.0)),
            }),
            Err(ChartError::InvalidInput {
                field: "treemap.tiling",
                ..
            })
        ));
        assert!(matches!(
            ChartTreemapStats::new(ChartTreemapStatsInput {
                tiling: TreemapTiling::Squarified,
                groups: Some(2),
                groups_drawn: Some(2),
                tiles: 4,
                tiles_drawn: 4,
                group_labels: None,
                group_totals: Some((2, 2)),
                tile_labels: None,
                min_tile_dim: Some(pt(4.0)),
            }),
            Err(ChartError::InvalidInput {
                field: "treemap.group_totals",
                ..
            })
        ));
        assert!(matches!(
            ChartTreemapStats::new(ChartTreemapStatsInput {
                tiling: TreemapTiling::Columns,
                groups: Some(2),
                groups_drawn: Some(2),
                tiles: 4,
                tiles_drawn: 4,
                group_labels: None,
                group_totals: Some((2, 3)),
                tile_labels: None,
                min_tile_dim: Some(pt(4.0)),
            }),
            Err(ChartError::InvalidInput {
                field: "treemap.group_totals",
                ..
            })
        ));
        assert!(matches!(
            ChartTreemapStats::new(ChartTreemapStatsInput {
                tiling: TreemapTiling::Columns,
                groups: Some(2),
                groups_drawn: Some(1),
                tiles: 4,
                tiles_drawn: 2,
                group_labels: None,
                group_totals: Some((2, 2)),
                tile_labels: None,
                min_tile_dim: Some(pt(4.0)),
            }),
            Err(ChartError::InvalidInput {
                field: "treemap.group_totals",
                ..
            })
        ));
        let cols_stats = ChartTreemapStats::new(ChartTreemapStatsInput {
            tiling: TreemapTiling::Columns,
            groups: Some(3),
            groups_drawn: Some(2),
            tiles: 5,
            tiles_drawn: 4,
            group_labels: None,
            group_totals: Some((2, 3)),
            tile_labels: None,
            min_tile_dim: Some(pt(6.0)),
        })
        .unwrap();
        assert_eq!(cols_stats.tiling(), TreemapTiling::Columns);
        assert_eq!(cols_stats.group_totals(), Some((2, 3)));

        // Valid: 1-ULP sliver groups where groups_drawn > tiles_drawn (tiles_drawn == 0, min_tile_dim == None).
        let sliver = treemap_stats(
            Some(2),
            Some(1),
            4,
            0,
            Some(bd_one_omit_2.clone()),
            Some(bd_all_omit_4),
            None,
        )
        .unwrap();
        assert_eq!(sliver.tiling(), TreemapTiling::Squarified);
        assert_eq!(sliver.group_totals(), None);
        assert_eq!(sliver.groups(), Some(2));
        assert_eq!(sliver.groups_drawn(), Some(1));
        assert_eq!(sliver.tiles(), 4);
        assert_eq!(sliver.tiles_drawn(), 0);
        assert_eq!(sliver.min_tile_dim(), None);

        // Valid flat treemap with capped omitted preview.
        let flat = treemap_stats(
            None,
            None,
            8,
            6,
            None,
            Some(bd_capped.clone()),
            Some(pt(12.5)),
        )
        .unwrap();
        let flat_copy =
            treemap_stats(None, None, 8, 6, None, Some(bd_capped), Some(pt(12.5))).unwrap();
        assert_eq!(flat, flat_copy);
        assert_eq!(hash_of(&flat), hash_of(&flat_copy));
        assert_eq!(flat.min_tile_dim(), Some(pt(12.5)));
        assert_ne!(flat, sliver);
    }

    #[test]
    fn collision_text_truncation_and_detail_list_cap_deterministically() {
        // Whitespace normalization (\r\n collapses to one space), escaping, exact 24-char boundary.
        assert_eq!(
            truncate_inline_text("A\r\nB\rC\nD\tE", MAX_COLLISION_TEXT_CHARS),
            "A B C D E"
        );
        assert_eq!(
            truncate_inline_text(r#"Quote "and" \slash"#, MAX_COLLISION_TEXT_CHARS),
            r#"Quote \"and\" \\slash"#
        );
        let exact_24 = "123456789012345678901234";
        assert_eq!(truncate_inline_text(exact_24, 24), exact_24);
        let over_24 = "1234567890123456789012345";
        assert_eq!(
            truncate_inline_text(over_24, 24),
            "123456789012345678901234..."
        );
        // Multibyte Unicode scalars never split UTF-8 boundaries.
        let cjk_25 = "一二三四五六七八九十一二三四五六七八九十一二三四五";
        assert_eq!(
            truncate_inline_text(cjk_25, 24),
            "一二三四五六七八九十一二三四五六七八九十一二三四..."
        );
        assert_eq!(quote_collision_text("Hi \"Q1\""), r#""Hi \"Q1\"""#);

        // Collision detail capping (0, 1, 3, and 5 entries).
        assert_eq!(format_collision_details(0, &[]), "");
        let mut list = CollisionDetailList::default();
        assert_eq!(list.count(), 0);
        assert_eq!(list.suffix(), "");
        list.record(|| quote_collision_text("Alpha"));
        assert_eq!(list.suffix(), r#" ["Alpha"]"#);
        list.record(|| quote_collision_text("Beta"));
        list.record(|| quote_collision_text("Gamma"));
        assert_eq!(list.suffix(), r#" ["Alpha", "Beta", "Gamma"]"#);
        list.record(|| quote_collision_text("Delta"));
        list.record(|| quote_collision_text("Epsilon"));
        assert_eq!(list.count(), 5);
        assert_eq!(list.suffix(), r#" ["Alpha", "Beta", "Gamma", +2 more]"#);
    }

    #[test]
    fn category_tick_stats_validates_strict_thinning_invariants() {
        use super::ChartCategoryTickStats;

        assert!(matches!(
            ChartCategoryTickStats::new(0, 6),
            Err(ChartError::InvalidInput {
                field: "category_ticks.rendered",
                ..
            })
        ));
        assert!(matches!(
            ChartCategoryTickStats::new(6, 6),
            Err(ChartError::InvalidInput {
                field: "category_ticks.rendered",
                ..
            })
        ));
        assert!(matches!(
            ChartCategoryTickStats::new(7, 6),
            Err(ChartError::InvalidInput {
                field: "category_ticks.rendered",
                ..
            })
        ));
        assert!(matches!(
            ChartCategoryTickStats::new(1, 1),
            Err(ChartError::InvalidInput {
                field: "category_ticks.rendered",
                ..
            })
        ));

        let stats_a = ChartCategoryTickStats::new(6, 18).unwrap();
        let stats_b = ChartCategoryTickStats::new(6, 18).unwrap();
        let stats_c = ChartCategoryTickStats::new(1, 18).unwrap();
        assert_eq!(stats_a.rendered(), 6);
        assert_eq!(stats_a.total(), 18);
        assert_eq!(stats_a, stats_b);
        assert_eq!(hash_of(&stats_a), hash_of(&stats_b));
        assert_ne!(stats_a, stats_c);
    }

    #[test]
    fn for_each_text_mut_mutates_every_leaf_across_nested_containers_in_paint_order() {
        use crate::charts::tag::{ChartPart, ChartTag, ChartTarget};

        let make_text = |content: &str, y: f32| {
            ChartPrimitive::Text(ChartText {
                content: content.to_owned(),
                position: Point {
                    x: pt(10.0),
                    y: pt(y),
                },
                anchor: ChartTextAnchor::Start,
                baseline: ChartTextBaseline::Alphabetic,
                size: pt(9.0),
                weight: 400,
                italic: false,
                tnum: true,
                color: HALO,
                numeric: None,
            })
        };

        let non_text_rect = ChartPrimitive::Rect {
            rect: Rect::new(pt(0.0), pt(0.0), pt(20.0), pt(10.0)).unwrap(),
            radius: Pt::ZERO,
            fill: Some(HALO),
            stroke: None,
        };
        let non_text_line = ChartPrimitive::Line {
            start: Point {
                x: pt(0.0),
                y: pt(0.0),
            },
            end: Point {
                x: pt(10.0),
                y: pt(10.0),
            },
            stroke: ChartStroke {
                color: HALO,
                width: pt(1.0),
                style: StrokeStyle::Solid,
            },
        };

        let mut prim = ChartPrimitive::Tagged {
            tag: ChartTag::target(
                ChartTarget::Bar { category_index: 0 },
                ChartPart::Label,
                None,
            ),
            children: vec![
                non_text_rect.clone(),
                make_text("Line 1", 20.0),
                make_text("Line 2", 32.0),
                ChartPrimitive::ClipRect {
                    rect: Rect::new(pt(0.0), pt(0.0), pt(100.0), pt(100.0)).unwrap(),
                    children: vec![non_text_line.clone(), make_text("Line 3", 44.0)],
                },
            ],
        };

        let mut visited = Vec::new();
        prim.for_each_text_mut(&mut |text| {
            visited.push(text.content.clone());
            text.color = INK;
            text.weight = 600;
            text.italic = true;
        });

        assert_eq!(visited, vec!["Line 1", "Line 2", "Line 3"]);
        let leaves: Vec<&ChartPrimitive> =
            ChartPrimitive::iter_leaves(std::slice::from_ref(&prim)).collect();
        assert_eq!(leaves.len(), 5);
        assert_eq!(leaves[0], &non_text_rect);
        assert_eq!(leaves[3], &non_text_line);
        for (idx, expected) in [(1, "Line 1"), (2, "Line 2"), (4, "Line 3")] {
            let ChartPrimitive::Text(t) = leaves[idx] else {
                panic!("expected Text leaf at index {idx}");
            };
            assert_eq!(t.content, expected);
            assert_eq!(t.color, INK);
            assert_eq!(t.weight, 600);
            assert!(t.italic);
        }
    }

    #[test]
    fn relocate_texts_mut_handles_chained_multiline_moves_anchor_flips_and_single_leaf() {
        use crate::charts::tag::{ChartPart, ChartTag, ChartTarget};
        use crate::text::{FontMeasurer, MeasuredText, WrappedText};

        struct PerLineMeasurer;

        impl FontMeasurer for PerLineMeasurer {
            fn cap_height_pt(&self, _style: &TextMeasureStyle<'_>) -> Pt {
                pt(6.0)
            }

            fn measure_text(&self, text: &str, _style: &TextMeasureStyle<'_>) -> MeasuredText {
                let width = match text {
                    "Top" => pt(24.0),
                    "Middle Line" => pt(48.0),
                    "Bot" => pt(18.0),
                    _ => pt(30.0),
                };
                MeasuredText {
                    width,
                    ascent: pt(8.0),
                    descent: pt(2.0),
                    cap_height: pt(6.0),
                    missing_glyphs: Vec::new(),
                }
            }

            fn wrap_text(
                &self,
                _text: &str,
                _style: &TextMeasureStyle<'_>,
                _max_width: Pt,
            ) -> WrappedText {
                WrappedText {
                    lines: Vec::new(),
                    missing_glyphs: Vec::new(),
                }
            }
        }

        let union_of_leaves = |prim: &ChartPrimitive, measured: &MeasuredMultilineText| -> Rect {
            let text_leaves: Vec<&ChartText> =
                ChartPrimitive::iter_leaves(std::slice::from_ref(prim))
                    .filter_map(|leaf| match leaf {
                        ChartPrimitive::Text(t) => Some(t),
                        _ => None,
                    })
                    .collect();
            assert_eq!(text_leaves.len(), measured.lines.len());
            let mut min_l = f64::INFINITY;
            let mut min_t = f64::INFINITY;
            let mut max_r = f64::NEG_INFINITY;
            let mut max_b = f64::NEG_INFINITY;
            for (leaf, line) in text_leaves.iter().zip(&measured.lines) {
                let r = chart_text_aabb(leaf.position, leaf.anchor, leaf.baseline, line.metrics)
                    .unwrap();
                let l = f64::from(r.x().get());
                let t = f64::from(r.y().get());
                min_l = min_l.min(l);
                min_t = min_t.min(t);
                max_r = max_r.max(l + f64::from(r.width().get()));
                max_b = max_b.max(t + f64::from(r.height().get()));
            }
            Rect::new(
                pt(min_l as f32),
                pt(min_t as f32),
                pt((max_r - min_l) as f32),
                pt((max_b - min_t) as f32),
            )
            .unwrap()
        };

        let style = TextMeasureStyle {
            families: &["Test"],
            size: pt(10.0),
            weight: 500,
            italic: false,
            letter_spacing: Pt::ZERO,
            tnum: true,
        };
        let mut missing = Vec::new();
        let measured = measure_multiline_text(
            "Top\nMiddle Line\nBot",
            &style,
            &PerLineMeasurer,
            &mut missing,
        )
        .unwrap();
        assert_eq!(measured.block.line_count, 3);
        // 3 lines of height 10pt + 2 gaps of 2pt = 34pt exact binary float.
        assert_eq!(measured.block.height, pt(34.0));
        assert_eq!(measured.block.width, pt(48.0));

        let pos0 = Point {
            x: pt(100.0),
            y: pt(80.0),
        };
        let render_style = ChartTextRenderStyle {
            size: pt(10.0),
            weight: 500,
            italic: false,
            tnum: true,
            color: INK,
        };
        let (leaves0, rect0) = layout_multiline_text(
            &measured,
            pos0,
            ChartTextAnchor::Start,
            ChartTextBaseline::CapCenter,
            render_style,
        )
        .unwrap();
        let mut prim = ChartPrimitive::Tagged {
            tag: ChartTag::target(
                ChartTarget::Bar { category_index: 0 },
                ChartPart::Label,
                None,
            ),
            children: leaves0,
        };
        assert_eq!(union_of_leaves(&prim, &measured), rect0);

        // Move 1: horizontal flip Start -> End + vertical shift + color change.
        let pos1 = Point {
            x: pt(160.0),
            y: pt(120.0),
        };
        let color1 = HALO;
        let rect1 = chart_text_block_aabb(
            pos1,
            ChartTextAnchor::End,
            ChartTextBaseline::Hanging,
            measured.block,
        )
        .unwrap();
        prim.relocate_texts_mut(
            pos1,
            ChartTextAnchor::End,
            ChartTextBaseline::Hanging,
            color1,
            rect0,
            rect1,
        );
        let (expected_leaves1, _) = layout_multiline_text(
            &measured,
            pos1,
            ChartTextAnchor::End,
            ChartTextBaseline::Hanging,
            ChartTextRenderStyle {
                color: color1,
                ..render_style
            },
        )
        .unwrap();
        let actual_leaves1: Vec<&ChartText> =
            ChartPrimitive::iter_leaves(std::slice::from_ref(&prim))
                .filter_map(|p| match p {
                    ChartPrimitive::Text(t) => Some(t),
                    _ => None,
                })
                .collect();
        assert_eq!(actual_leaves1.len(), 3);
        for (actual, exp_prim) in actual_leaves1.iter().zip(&expected_leaves1) {
            let ChartPrimitive::Text(exp) = exp_prim else {
                panic!("expected Text");
            };
            assert_eq!(actual.position, exp.position);
            assert_eq!(actual.anchor, ChartTextAnchor::End);
            assert_eq!(actual.baseline, ChartTextBaseline::Alphabetic);
            assert_eq!(actual.color, color1);
        }
        assert_eq!(union_of_leaves(&prim, &measured), rect1);

        // Move 2 (chained): flip End -> Middle + upward shift + new color.
        let pos2 = Point {
            x: pt(92.0),
            y: pt(50.0),
        };
        let color2 = Rgba {
            r: 22,
            g: 101,
            b: 52,
            a: 255,
        };
        let rect2 = chart_text_block_aabb(
            pos2,
            ChartTextAnchor::Middle,
            ChartTextBaseline::Alphabetic,
            measured.block,
        )
        .unwrap();
        prim.relocate_texts_mut(
            pos2,
            ChartTextAnchor::Middle,
            ChartTextBaseline::Alphabetic,
            color2,
            rect1,
            rect2,
        );
        let (expected_leaves2, _) = layout_multiline_text(
            &measured,
            pos2,
            ChartTextAnchor::Middle,
            ChartTextBaseline::Alphabetic,
            ChartTextRenderStyle {
                color: color2,
                ..render_style
            },
        )
        .unwrap();
        let actual_leaves2: Vec<&ChartText> =
            ChartPrimitive::iter_leaves(std::slice::from_ref(&prim))
                .filter_map(|p| match p {
                    ChartPrimitive::Text(t) => Some(t),
                    _ => None,
                })
                .collect();
        assert_eq!(actual_leaves2.len(), 3);
        for (actual, exp_prim) in actual_leaves2.iter().zip(&expected_leaves2) {
            let ChartPrimitive::Text(exp) = exp_prim else {
                panic!("expected Text");
            };
            assert_eq!(actual.position, exp.position);
            assert_eq!(actual.anchor, ChartTextAnchor::Middle);
            assert_eq!(actual.baseline, ChartTextBaseline::Alphabetic);
            assert_eq!(actual.color, color2);
        }
        assert_eq!(union_of_leaves(&prim, &measured), rect2);

        // Move 3 (chained): flip Middle -> Start + downward shift.
        let pos3 = Point {
            x: pt(40.0),
            y: pt(150.0),
        };
        let rect3 = chart_text_block_aabb(
            pos3,
            ChartTextAnchor::Start,
            ChartTextBaseline::CapCenter,
            measured.block,
        )
        .unwrap();
        prim.relocate_texts_mut(
            pos3,
            ChartTextAnchor::Start,
            ChartTextBaseline::CapCenter,
            INK,
            rect2,
            rect3,
        );
        for leaf in ChartPrimitive::iter_leaves(std::slice::from_ref(&prim)) {
            let ChartPrimitive::Text(t) = leaf else {
                panic!("expected Text");
            };
            assert_eq!(t.position.x, pos3.x);
            assert_eq!(t.anchor, ChartTextAnchor::Start);
            assert_eq!(t.baseline, ChartTextBaseline::Alphabetic);
            assert_eq!(t.color, INK);
        }
        assert_eq!(union_of_leaves(&prim, &measured), rect3);

        // Single-leaf primitive updates position, anchor, baseline, and color directly.
        let mut single = ChartPrimitive::tagged_one(
            ChartTag::target(
                ChartTarget::Bar { category_index: 1 },
                ChartPart::Label,
                None,
            ),
            ChartPrimitive::Text(ChartText {
                content: "Single".to_owned(),
                position: pos0,
                anchor: ChartTextAnchor::Start,
                baseline: ChartTextBaseline::Alphabetic,
                size: pt(10.0),
                weight: 500,
                italic: false,
                tnum: true,
                color: INK,
                numeric: None,
            }),
        );
        single.relocate_texts_mut(
            pos1,
            ChartTextAnchor::End,
            ChartTextBaseline::Hanging,
            color1,
            rect0,
            rect1,
        );
        let single_text = single.as_text().unwrap();
        assert_eq!(single_text.position, pos1);
        assert_eq!(single_text.anchor, ChartTextAnchor::End);
        assert_eq!(single_text.baseline, ChartTextBaseline::Hanging);
        assert_eq!(single_text.color, color1);
    }
}
