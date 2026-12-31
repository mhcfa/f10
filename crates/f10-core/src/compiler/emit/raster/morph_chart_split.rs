//! Pass 4 1-to-N chart split & N-to-1 chart merge compositor (Specs 8 & 9, rectangular and
//! closed-contour chart bodies): zero-heuristic Pass 2 matching (Axis 1 primary category/group
//! decomposition + disjoint chart-level Axis 2 series-over-time fallback with authored-spec
//! ambiguity guards), Recursive Guillotine Partition (RGP) + KD-tree fallback for `Rect <-> N Rect`
//! (`BlendMode::Plus` fast path), pure IEEE-754 zero-trig polar/circle/hollow-donut/star-polygon/
//! rect-to-contour slicing into `CONTOUR_SAMPLE_COUNT = 64` closed contours with perimeter-only
//! outer-edge stroke masking and pure-integer Disjoint-Coverage Compositing (Modes A/B/C),
//! canonical `Split(p) == Merge(1 - p)` evaluation, Axis 1 companions (`StackCategory`/
//! `TreemapGroup` labels, `lineOverlay` backdrops, `TreemapGroup` cards), and edge-tracked
//! unmatched child/parent labels and backdrops.

use std::f64::consts::{PI, TAU};

use indexmap::{IndexMap, IndexSet};
use tiny_skia::{
    BlendMode, FillRule, FilterQuality, Mask, Path, PathBuilder, Pixmap, PixmapPaint,
    PremultipliedColorU8, Rect as SkiaRect, Transform,
};

use crate::charts::polar::cw_angle_from_vec;
use crate::charts::{
    ChartPrimitive, ChartRenderSpec, ChartStroke, ChartTarget, FootballFieldMode, PathCommand,
};
use crate::compiler::emit::MAX_RASTER_CANVAS_BYTES;
use crate::compiler::emit::common::{KAPPA, clamp_radius};
use crate::compiler::emit::raster::chart::{ChartOrigin, build_chart_path, paint_chart_text};
use crate::compiler::emit::raster::contour::{
    CONTOUR_SAMPLE_COUNT, align_closed_winding, best_cyclic_shift,
    build_masked_contour_border_path, clamp_per_corner_radii_f64, hamilton_apportion,
    has_non_degenerate_area, polygon_area_centroid, sample_closed_chart_contour,
    sample_per_corner_rounded_rect_contour, signed_area,
};
use crate::compiler::emit::raster::morph::{
    TRANSPARENT_RGBA, allocate_tight_actor_rect, is_bbox_contained_in_rounded_rect, lerp_f64,
    lerp_premul_rgba_weighted, lerp_rect_edges_f64, union_bbox,
};
use crate::compiler::emit::raster::morph_chart::{
    ANNOTATION_ENTER_START, ANNOTATION_EXIT_END, ChartGroup, ExtractedChartScene,
    ExtractedGeomPrim, NormalizedChartPart, PathSurfaceStyle, PrimPairArgs, ResolvedGroupClip,
    SemanticChartKey, geom_prim_page_bbox, group_page_bbox, label_block_bounds,
    morph_primitive_pair, morph_rect_pair_with_horiz_override, paint_geom_with_origin,
    paint_morphed_path_surface, shift_bbox, with_optional_clip_rect,
};
use crate::compiler::emit::raster::paint::{
    RenderTarget, circle_path, rounded_rect_path, solid_paint, transform_bbox_corners,
};
use crate::compiler::emit::raster::stroke::{
    ParsedSubpath, parse_path, resample_subpath_uniform, sample_subpath_range_uniform,
    subpath_point_at_frac,
};
use crate::compiler::emit::raster::text::GlyphOutlineCache;
use crate::compiler::inspect::chart::{BboxAccum, PreShapedChartText};
use crate::error::F10Error;
use crate::fonts::FontSet;
use crate::geometry::{Point, Pt};
use crate::spec::{FootballFieldStyle, Rgba, TreemapTiling};

/// Tolerance in points absorbing `f32` ULP rounding on touching stacked bars during sweep-line
/// guillotine band detection (clamped to half band thickness for sub-millipoint slivers).
pub(super) const GUILLOTINE_EPS_PT: f64 = 1e-3;

/// Floor on per-slice area weight share preventing extreme target area ratios from collapsing
/// a polar/circle/polygon sub-wedge to zero area.
const MIN_CONTOUR_SLICE_SHARE: f64 = 1e-4;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ChartLevelRole {
    OneLevel,
    TwoLevel,
    NonSplit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum SplitDirection {
    Split,
    Merge,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum SplitAxisMode {
    Axis1ParentGroup,
    Axis2SeriesExpansion,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum CutAxis {
    X,
    Y,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct OuterEdges {
    pub left: bool,
    pub right: bool,
    pub top: bool,
    pub bottom: bool,
}

impl OuterEdges {
    pub const ALL: Self = Self {
        left: true,
        right: true,
        top: true,
        bottom: true,
    };
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct RectF64 {
    pub x0: f64,
    pub y0: f64,
    pub x1: f64,
    pub y1: f64,
}

impl RectF64 {
    #[inline]
    pub fn width(self) -> f64 {
        (self.x1 - self.x0).max(0.0)
    }

    #[inline]
    pub fn height(self) -> f64 {
        (self.y1 - self.y0).max(0.0)
    }

    #[inline]
    pub fn area(self) -> f64 {
        self.width() * self.height()
    }

    #[inline]
    pub fn center_x(self) -> f64 {
        0.5 * (self.x0 + self.x1)
    }

    #[inline]
    pub fn center_y(self) -> f64 {
        0.5 * (self.y0 + self.y1)
    }

    #[inline]
    pub fn lerp(a: Self, b: Self, p: f64) -> Self {
        Self {
            x0: lerp_f64(a.x0, b.x0, p),
            y0: lerp_f64(a.y0, b.y0, p),
            x1: lerp_f64(a.x1, b.x1, p),
            y1: lerp_f64(a.y1, b.y1, p),
        }
    }

    #[inline]
    pub fn union(self, other: Self) -> Self {
        Self {
            x0: self.x0.min(other.x0),
            y0: self.y0.min(other.y0),
            x1: self.x1.max(other.x1),
            y1: self.y1.max(other.y1),
        }
    }

    #[inline]
    pub fn to_xywh_f32(self) -> [f32; 4] {
        [
            self.x0 as f32,
            self.y0 as f32,
            (self.x1 - self.x0).max(0.0) as f32,
            (self.y1 - self.y0).max(0.0) as f32,
        ]
    }

    #[inline]
    pub fn to_bbox_f32(self) -> [f32; 4] {
        [
            self.x0 as f32,
            self.y0 as f32,
            self.x1 as f32,
            self.y1 as f32,
        ]
    }
}

#[derive(Debug, Clone, Copy)]
pub(super) struct RectGeom {
    pub rect: RectF64,
    pub radius: f64,
    pub fill: Option<Rgba>,
    pub stroke: Option<ChartStroke>,
}

#[derive(Debug, Clone, Copy)]
pub(super) struct RectSplitSlice {
    pub child_group_idx: usize,
    pub start_rect: RectF64,
    pub target_rect: RectF64,
    pub outer: OuterEdges,
}

#[derive(Debug, Clone)]
pub(super) struct ContourSplitSlice {
    pub child_group_idx: usize,
    pub start_points: Vec<(f64, f64)>,
    pub edge_is_outer: [bool; CONTOUR_SAMPLE_COUNT],
    pub target_points: Vec<(f64, f64)>,
    pub cyclic_shift: usize,
    pub start_bbox: RectF64,
    pub target_bbox: RectF64,
    pub fill_c: Option<Rgba>,
    pub stroke_c: Option<ChartStroke>,
    pub op_c: f64,
}

pub(super) enum SplitGeometryPlan {
    Rect {
        parent_rect: RectF64,
        slices: Vec<RectSplitSlice>,
        all_guillotine: bool,
    },
    Contour {
        parent_bbox: RectF64,
        parent_fill: Option<Rgba>,
        parent_stroke: Option<ChartStroke>,
        slices: Vec<ContourSplitSlice>,
        targets_pairwise_disjoint: bool,
    },
    SingleContourFallback {
        parent_bbox: RectF64,
        child_group_idx: usize,
        target_bbox: RectF64,
    },
}

pub(super) struct SplitMergeGroup {
    pub direction: SplitDirection,
    pub axis_mode: SplitAxisMode,
    pub parent_group_idx: usize,
    pub geometry: SplitGeometryPlan,
}

#[derive(Debug, Clone, Copy)]
pub(super) struct SplitTreemapCard {
    pub direction: SplitDirection,
    pub parent_group_idx: usize,
    pub card_group_idx: usize,
    pub parent_rect: RectF64,
    pub parent_radius: f64,
    pub card_rect: RectF64,
}

#[derive(Debug, Clone, Copy)]
pub(super) struct TrackedChildRect {
    pub direction: SplitDirection,
    pub start_rect: RectF64,
    pub target_rect: RectF64,
    pub has_leader: bool,
    pub paired_label_group_idx: Option<usize>,
}

#[derive(Debug, Clone, Copy)]
pub(super) struct TrackedParentLabel {
    pub direction: SplitDirection,
    pub parent_rect: RectF64,
    pub children_union_rect: RectF64,
    pub has_leader: bool,
    pub paired_label_group_idx: Option<usize>,
}

pub(super) struct SplitMergePlan {
    pub groups: Vec<SplitMergeGroup>,
    pub treemap_cards: Vec<SplitTreemapCard>,
    pub matched_companion_labels: Vec<(usize, usize)>,
    pub matched_companion_backdrops: Vec<(usize, usize)>,
    pub claimed_a: IndexSet<usize>,
    pub claimed_b: IndexSet<usize>,
    pub tracked_child_a: IndexMap<ChartTarget, TrackedChildRect>,
    pub tracked_child_b: IndexMap<ChartTarget, TrackedChildRect>,
    pub tracked_parent_a: IndexMap<ChartTarget, TrackedParentLabel>,
    pub tracked_parent_b: IndexMap<ChartTarget, TrackedParentLabel>,
}

impl SplitMergePlan {
    pub(super) fn empty() -> Self {
        Self {
            groups: Vec::new(),
            treemap_cards: Vec::new(),
            matched_companion_labels: Vec::new(),
            matched_companion_backdrops: Vec::new(),
            claimed_a: IndexSet::new(),
            claimed_b: IndexSet::new(),
            tracked_child_a: IndexMap::new(),
            tracked_child_b: IndexMap::new(),
            tracked_parent_a: IndexMap::new(),
            tracked_parent_b: IndexMap::new(),
        }
    }

    pub(super) fn direction(&self) -> Option<SplitDirection> {
        self.groups.first().map(|g| g.direction)
    }
}

// ============================================================================
// Preset classification, authored-spec ambiguity guards, and key extraction
// ============================================================================

/// Exhaustively classifies every chart preset into disjoint 1-level, 2-level, or non-split roles.
pub(super) fn chart_level_role(spec: &ChartRenderSpec) -> ChartLevelRole {
    match spec {
        ChartRenderSpec::TimelineBars(_)
        | ChartRenderSpec::HorizontalBars(_)
        | ChartRenderSpec::VarianceBridge(_)
        | ChartRenderSpec::Treemap(_)
        | ChartRenderSpec::Pie(_)
        | ChartRenderSpec::Donut(_) => ChartLevelRole::OneLevel,
        ChartRenderSpec::FootballField(s) => match (s.style, &s.mode) {
            (FootballFieldStyle::Bar, FootballFieldMode::Uniform { .. }) => {
                ChartLevelRole::OneLevel
            }
            (FootballFieldStyle::Bar, FootballFieldMode::Diverging { .. })
            | (FootballFieldStyle::Dumbbell, FootballFieldMode::Uniform { .. })
            | (FootballFieldStyle::Dumbbell, FootballFieldMode::Diverging { .. }) => {
                ChartLevelRole::NonSplit
            }
        },
        ChartRenderSpec::Scatter(s) => match s.series.len() {
            0 => ChartLevelRole::NonSplit,
            1 => ChartLevelRole::OneLevel,
            2.. => ChartLevelRole::TwoLevel,
        },
        ChartRenderSpec::Bubble(s) => match s.series.len() {
            0 => ChartLevelRole::NonSplit,
            1 => ChartLevelRole::OneLevel,
            2.. => ChartLevelRole::TwoLevel,
        },
        ChartRenderSpec::StackedTimelineBars(_)
        | ChartRenderSpec::StackedHorizontalBars(_)
        | ChartRenderSpec::GroupedBars(_)
        | ChartRenderSpec::GroupedHorizontalBars(_)
        | ChartRenderSpec::GroupedTreemap(_) => ChartLevelRole::TwoLevel,
        ChartRenderSpec::MultiScenarioLines(_)
        | ChartRenderSpec::StackedArea(_)
        | ChartRenderSpec::XyLines(_)
        | ChartRenderSpec::Sankey(_) => ChartLevelRole::NonSplit,
    }
}

/// Collects authored parent-group keys appearing `> 1` times on 2-level specs so Axis 1
/// never guesses across duplicate categories, treemap groups, or multi-series XY series names.
pub(super) fn collect_ambiguous_parent_keys(spec: &ChartRenderSpec) -> IndexSet<String> {
    let mut counts: IndexMap<&str, usize> = IndexMap::new();
    match spec {
        ChartRenderSpec::StackedTimelineBars(s) => {
            for cat in &s.categories {
                *counts.entry(cat.as_str()).or_insert(0) += 1;
            }
        }
        ChartRenderSpec::StackedHorizontalBars(s) => {
            for cat in &s.categories {
                *counts.entry(cat.as_str()).or_insert(0) += 1;
            }
        }
        ChartRenderSpec::GroupedBars(s) => {
            for cat in &s.categories {
                *counts.entry(cat.as_str()).or_insert(0) += 1;
            }
        }
        ChartRenderSpec::GroupedHorizontalBars(s) => {
            for cat in &s.categories {
                *counts.entry(cat.as_str()).or_insert(0) += 1;
            }
        }
        ChartRenderSpec::GroupedTreemap(s) => {
            for group in &s.groups {
                *counts.entry(group.label.as_str()).or_insert(0) += 1;
            }
        }
        ChartRenderSpec::Scatter(s) => {
            if s.series.len() > 1 {
                for ser in &s.series {
                    *counts.entry(ser.name.as_str()).or_insert(0) += 1;
                }
            }
        }
        ChartRenderSpec::Bubble(s) => {
            if s.series.len() > 1 {
                for ser in &s.series {
                    *counts.entry(ser.name.as_str()).or_insert(0) += 1;
                }
            }
        }
        ChartRenderSpec::TimelineBars(_)
        | ChartRenderSpec::HorizontalBars(_)
        | ChartRenderSpec::VarianceBridge(_)
        | ChartRenderSpec::MultiScenarioLines(_)
        | ChartRenderSpec::StackedArea(_)
        | ChartRenderSpec::FootballField(_)
        | ChartRenderSpec::XyLines(_)
        | ChartRenderSpec::Pie(_)
        | ChartRenderSpec::Donut(_)
        | ChartRenderSpec::Sankey(_)
        | ChartRenderSpec::Treemap(_) => {}
    }

    counts
        .into_iter()
        .filter(|&(_, count)| count > 1)
        .map(|(k, _)| k.to_owned())
        .collect()
}

/// Collects authored Axis 2 series/item keys appearing `> 1` times (`s.series` names on
/// `Stacked*`/`Grouped*`, intra-group duplicate `item.label` on `GroupedTreemap`, or intra-series
/// duplicate `pt.label` on multi-series `Scatter`/`Bubble`).
pub(super) fn collect_ambiguous_axis2_keys(spec: &ChartRenderSpec) -> IndexSet<String> {
    let mut ambiguous: IndexSet<String> = IndexSet::new();
    match spec {
        ChartRenderSpec::StackedTimelineBars(s) => {
            let mut counts: IndexMap<&str, usize> = IndexMap::new();
            for ser in &s.series {
                *counts.entry(ser.name.as_str()).or_insert(0) += 1;
            }
            for (k, count) in counts {
                if count > 1 {
                    ambiguous.insert(k.to_owned());
                }
            }
        }
        ChartRenderSpec::StackedHorizontalBars(s) => {
            let mut counts: IndexMap<&str, usize> = IndexMap::new();
            for ser in &s.series {
                *counts.entry(ser.name.as_str()).or_insert(0) += 1;
            }
            for (k, count) in counts {
                if count > 1 {
                    ambiguous.insert(k.to_owned());
                }
            }
        }
        ChartRenderSpec::GroupedBars(s) => {
            let mut counts: IndexMap<&str, usize> = IndexMap::new();
            for ser in &s.series {
                *counts.entry(ser.name.as_str()).or_insert(0) += 1;
            }
            for (k, count) in counts {
                if count > 1 {
                    ambiguous.insert(k.to_owned());
                }
            }
        }
        ChartRenderSpec::GroupedHorizontalBars(s) => {
            let mut counts: IndexMap<&str, usize> = IndexMap::new();
            for ser in &s.series {
                *counts.entry(ser.name.as_str()).or_insert(0) += 1;
            }
            for (k, count) in counts {
                if count > 1 {
                    ambiguous.insert(k.to_owned());
                }
            }
        }
        ChartRenderSpec::GroupedTreemap(s) => {
            for group in &s.groups {
                let mut counts: IndexMap<&str, usize> = IndexMap::new();
                for item in &group.items {
                    *counts.entry(item.label.as_str()).or_insert(0) += 1;
                }
                for (k, count) in counts {
                    if count > 1 {
                        ambiguous.insert(k.to_owned());
                    }
                }
            }
        }
        ChartRenderSpec::Scatter(s) => {
            if s.series.len() > 1 {
                for ser in &s.series {
                    let mut counts: IndexMap<&str, usize> = IndexMap::new();
                    for pt in &ser.points {
                        if let Some(lbl) = pt.label.as_deref() {
                            *counts.entry(lbl).or_insert(0) += 1;
                        }
                    }
                    for (k, count) in counts {
                        if count > 1 {
                            ambiguous.insert(k.to_owned());
                        }
                    }
                }
            }
        }
        ChartRenderSpec::Bubble(s) => {
            if s.series.len() > 1 {
                for ser in &s.series {
                    let mut counts: IndexMap<&str, usize> = IndexMap::new();
                    for pt in &ser.points {
                        if let Some(lbl) = pt.label.as_deref() {
                            *counts.entry(lbl).or_insert(0) += 1;
                        }
                    }
                    for (k, count) in counts {
                        if count > 1 {
                            ambiguous.insert(k.to_owned());
                        }
                    }
                }
            }
        }
        ChartRenderSpec::TimelineBars(_)
        | ChartRenderSpec::HorizontalBars(_)
        | ChartRenderSpec::VarianceBridge(_)
        | ChartRenderSpec::MultiScenarioLines(_)
        | ChartRenderSpec::StackedArea(_)
        | ChartRenderSpec::FootballField(_)
        | ChartRenderSpec::XyLines(_)
        | ChartRenderSpec::Pie(_)
        | ChartRenderSpec::Donut(_)
        | ChartRenderSpec::Sankey(_)
        | ChartRenderSpec::Treemap(_) => {}
    }
    ambiguous
}

/// Derives the Axis 1 primary parent-group key directly from `(spec, target)`, bypassing
/// `group.match_key` so unlabeled multi-series XY points and duplicate-labeled treemap child tiles
/// inside uniquely named parent groups still decompose cleanly.
pub(super) fn parent_group_key<'a>(
    spec: &'a ChartRenderSpec,
    target: &ChartTarget,
    ambiguous_parents: &IndexSet<String>,
) -> Option<&'a str> {
    let raw = match target {
        ChartTarget::StackedSegment { category_index, .. } => match spec {
            ChartRenderSpec::StackedTimelineBars(s) => {
                s.categories.get(*category_index).map(String::as_str)
            }
            ChartRenderSpec::StackedHorizontalBars(s) => {
                s.categories.get(*category_index).map(String::as_str)
            }
            ChartRenderSpec::TimelineBars(_)
            | ChartRenderSpec::GroupedBars(_)
            | ChartRenderSpec::MultiScenarioLines(_)
            | ChartRenderSpec::StackedArea(_)
            | ChartRenderSpec::VarianceBridge(_)
            | ChartRenderSpec::HorizontalBars(_)
            | ChartRenderSpec::GroupedHorizontalBars(_)
            | ChartRenderSpec::FootballField(_)
            | ChartRenderSpec::Scatter(_)
            | ChartRenderSpec::Bubble(_)
            | ChartRenderSpec::XyLines(_)
            | ChartRenderSpec::Pie(_)
            | ChartRenderSpec::Donut(_)
            | ChartRenderSpec::Sankey(_)
            | ChartRenderSpec::Treemap(_)
            | ChartRenderSpec::GroupedTreemap(_) => None,
        },
        ChartTarget::GroupedBar { category_index, .. } => match spec {
            ChartRenderSpec::GroupedBars(s) => {
                s.categories.get(*category_index).map(String::as_str)
            }
            ChartRenderSpec::GroupedHorizontalBars(s) => {
                s.categories.get(*category_index).map(String::as_str)
            }
            ChartRenderSpec::TimelineBars(_)
            | ChartRenderSpec::StackedTimelineBars(_)
            | ChartRenderSpec::MultiScenarioLines(_)
            | ChartRenderSpec::StackedArea(_)
            | ChartRenderSpec::VarianceBridge(_)
            | ChartRenderSpec::HorizontalBars(_)
            | ChartRenderSpec::StackedHorizontalBars(_)
            | ChartRenderSpec::FootballField(_)
            | ChartRenderSpec::Scatter(_)
            | ChartRenderSpec::Bubble(_)
            | ChartRenderSpec::XyLines(_)
            | ChartRenderSpec::Pie(_)
            | ChartRenderSpec::Donut(_)
            | ChartRenderSpec::Sankey(_)
            | ChartRenderSpec::Treemap(_)
            | ChartRenderSpec::GroupedTreemap(_) => None,
        },
        ChartTarget::Tile {
            group_index: Some(g),
            ..
        } => match spec {
            ChartRenderSpec::GroupedTreemap(s) => s.groups.get(*g).map(|grp| grp.label.as_str()),
            ChartRenderSpec::TimelineBars(_)
            | ChartRenderSpec::StackedTimelineBars(_)
            | ChartRenderSpec::GroupedBars(_)
            | ChartRenderSpec::MultiScenarioLines(_)
            | ChartRenderSpec::StackedArea(_)
            | ChartRenderSpec::VarianceBridge(_)
            | ChartRenderSpec::HorizontalBars(_)
            | ChartRenderSpec::GroupedHorizontalBars(_)
            | ChartRenderSpec::StackedHorizontalBars(_)
            | ChartRenderSpec::FootballField(_)
            | ChartRenderSpec::Scatter(_)
            | ChartRenderSpec::Bubble(_)
            | ChartRenderSpec::XyLines(_)
            | ChartRenderSpec::Pie(_)
            | ChartRenderSpec::Donut(_)
            | ChartRenderSpec::Sankey(_)
            | ChartRenderSpec::Treemap(_) => None,
        },
        ChartTarget::XyPoint { series_index, .. } => match spec {
            ChartRenderSpec::Scatter(s) if s.series.len() > 1 => {
                s.series.get(*series_index).map(|ser| ser.name.as_str())
            }
            ChartRenderSpec::Bubble(s) if s.series.len() > 1 => {
                s.series.get(*series_index).map(|ser| ser.name.as_str())
            }
            ChartRenderSpec::Scatter(_)
            | ChartRenderSpec::Bubble(_)
            | ChartRenderSpec::TimelineBars(_)
            | ChartRenderSpec::StackedTimelineBars(_)
            | ChartRenderSpec::GroupedBars(_)
            | ChartRenderSpec::MultiScenarioLines(_)
            | ChartRenderSpec::StackedArea(_)
            | ChartRenderSpec::VarianceBridge(_)
            | ChartRenderSpec::HorizontalBars(_)
            | ChartRenderSpec::GroupedHorizontalBars(_)
            | ChartRenderSpec::StackedHorizontalBars(_)
            | ChartRenderSpec::FootballField(_)
            | ChartRenderSpec::XyLines(_)
            | ChartRenderSpec::Pie(_)
            | ChartRenderSpec::Donut(_)
            | ChartRenderSpec::Sankey(_)
            | ChartRenderSpec::Treemap(_)
            | ChartRenderSpec::GroupedTreemap(_) => None,
        },
        ChartTarget::Tile {
            group_index: None, ..
        }
        | ChartTarget::TreemapGroup { .. }
        | ChartTarget::Bar { .. }
        | ChartTarget::StackCategory { .. }
        | ChartTarget::BridgeStep { .. }
        | ChartTarget::Series { .. }
        | ChartTarget::Range { .. }
        | ChartTarget::Slice { .. }
        | ChartTarget::DonutCenter {}
        | ChartTarget::SankeyStage { .. }
        | ChartTarget::SankeyNode { .. }
        | ChartTarget::SankeyLink { .. }
        | ChartTarget::Mark { .. } => None,
    }?;

    if ambiguous_parents.contains(raw) {
        None
    } else {
        Some(raw)
    }
}

/// Derives the Axis 2 series-over-time key directly from `(spec, target)` so duplicate outer
/// categories never silently drop segments belonging to an unambiguous series.
pub(super) fn axis2_series_key<'a>(
    spec: &'a ChartRenderSpec,
    target: &ChartTarget,
    ambiguous_axis2: &IndexSet<String>,
) -> Option<&'a str> {
    let raw = match target {
        ChartTarget::StackedSegment { series_index, .. } => match spec {
            ChartRenderSpec::StackedTimelineBars(s) => {
                s.series.get(*series_index).map(|ser| ser.name.as_str())
            }
            ChartRenderSpec::StackedHorizontalBars(s) => {
                s.series.get(*series_index).map(|ser| ser.name.as_str())
            }
            ChartRenderSpec::TimelineBars(_)
            | ChartRenderSpec::GroupedBars(_)
            | ChartRenderSpec::MultiScenarioLines(_)
            | ChartRenderSpec::StackedArea(_)
            | ChartRenderSpec::VarianceBridge(_)
            | ChartRenderSpec::HorizontalBars(_)
            | ChartRenderSpec::GroupedHorizontalBars(_)
            | ChartRenderSpec::FootballField(_)
            | ChartRenderSpec::Scatter(_)
            | ChartRenderSpec::Bubble(_)
            | ChartRenderSpec::XyLines(_)
            | ChartRenderSpec::Pie(_)
            | ChartRenderSpec::Donut(_)
            | ChartRenderSpec::Sankey(_)
            | ChartRenderSpec::Treemap(_)
            | ChartRenderSpec::GroupedTreemap(_) => None,
        },
        ChartTarget::GroupedBar { series_index, .. } => match spec {
            ChartRenderSpec::GroupedBars(s) => {
                s.series.get(*series_index).map(|ser| ser.name.as_str())
            }
            ChartRenderSpec::GroupedHorizontalBars(s) => {
                s.series.get(*series_index).map(|ser| ser.name.as_str())
            }
            ChartRenderSpec::TimelineBars(_)
            | ChartRenderSpec::StackedTimelineBars(_)
            | ChartRenderSpec::MultiScenarioLines(_)
            | ChartRenderSpec::StackedArea(_)
            | ChartRenderSpec::VarianceBridge(_)
            | ChartRenderSpec::HorizontalBars(_)
            | ChartRenderSpec::StackedHorizontalBars(_)
            | ChartRenderSpec::FootballField(_)
            | ChartRenderSpec::Scatter(_)
            | ChartRenderSpec::Bubble(_)
            | ChartRenderSpec::XyLines(_)
            | ChartRenderSpec::Pie(_)
            | ChartRenderSpec::Donut(_)
            | ChartRenderSpec::Sankey(_)
            | ChartRenderSpec::Treemap(_)
            | ChartRenderSpec::GroupedTreemap(_) => None,
        },
        ChartTarget::Tile {
            group_index: Some(g),
            item_index,
        } => match spec {
            ChartRenderSpec::GroupedTreemap(s) => s
                .groups
                .get(*g)
                .and_then(|grp| grp.items.get(*item_index))
                .map(|it| it.label.as_str()),
            ChartRenderSpec::TimelineBars(_)
            | ChartRenderSpec::StackedTimelineBars(_)
            | ChartRenderSpec::GroupedBars(_)
            | ChartRenderSpec::MultiScenarioLines(_)
            | ChartRenderSpec::StackedArea(_)
            | ChartRenderSpec::VarianceBridge(_)
            | ChartRenderSpec::HorizontalBars(_)
            | ChartRenderSpec::GroupedHorizontalBars(_)
            | ChartRenderSpec::StackedHorizontalBars(_)
            | ChartRenderSpec::FootballField(_)
            | ChartRenderSpec::Scatter(_)
            | ChartRenderSpec::Bubble(_)
            | ChartRenderSpec::XyLines(_)
            | ChartRenderSpec::Pie(_)
            | ChartRenderSpec::Donut(_)
            | ChartRenderSpec::Sankey(_)
            | ChartRenderSpec::Treemap(_) => None,
        },
        ChartTarget::XyPoint {
            series_index,
            point_index,
        } => match spec {
            ChartRenderSpec::Scatter(s) if s.series.len() > 1 => s
                .series
                .get(*series_index)
                .and_then(|ser| ser.points.get(*point_index))
                .and_then(|pt| pt.label.as_deref()),
            ChartRenderSpec::Bubble(s) if s.series.len() > 1 => s
                .series
                .get(*series_index)
                .and_then(|ser| ser.points.get(*point_index))
                .and_then(|pt| pt.label.as_deref()),
            ChartRenderSpec::Scatter(_)
            | ChartRenderSpec::Bubble(_)
            | ChartRenderSpec::TimelineBars(_)
            | ChartRenderSpec::StackedTimelineBars(_)
            | ChartRenderSpec::GroupedBars(_)
            | ChartRenderSpec::MultiScenarioLines(_)
            | ChartRenderSpec::StackedArea(_)
            | ChartRenderSpec::VarianceBridge(_)
            | ChartRenderSpec::HorizontalBars(_)
            | ChartRenderSpec::GroupedHorizontalBars(_)
            | ChartRenderSpec::StackedHorizontalBars(_)
            | ChartRenderSpec::FootballField(_)
            | ChartRenderSpec::XyLines(_)
            | ChartRenderSpec::Pie(_)
            | ChartRenderSpec::Donut(_)
            | ChartRenderSpec::Sankey(_)
            | ChartRenderSpec::Treemap(_)
            | ChartRenderSpec::GroupedTreemap(_) => None,
        },
        ChartTarget::Tile {
            group_index: None, ..
        }
        | ChartTarget::TreemapGroup { .. }
        | ChartTarget::Bar { .. }
        | ChartTarget::StackCategory { .. }
        | ChartTarget::BridgeStep { .. }
        | ChartTarget::Series { .. }
        | ChartTarget::Range { .. }
        | ChartTarget::Slice { .. }
        | ChartTarget::DonutCenter {}
        | ChartTarget::SankeyStage { .. }
        | ChartTarget::SankeyNode { .. }
        | ChartTarget::SankeyLink { .. }
        | ChartTarget::Mark { .. } => None,
    }?;

    if ambiguous_axis2.contains(raw) {
        None
    } else {
        Some(raw)
    }
}

/// Resolves preset- and axis-aware preferred guillotine cut axis for the N-side chart.
pub(super) fn preferred_cut_axis(
    spec_many: &ChartRenderSpec,
    mode: SplitAxisMode,
) -> Option<CutAxis> {
    match mode {
        SplitAxisMode::Axis1ParentGroup => match spec_many {
            ChartRenderSpec::GroupedBars(_) | ChartRenderSpec::StackedHorizontalBars(_) => {
                Some(CutAxis::X)
            }
            ChartRenderSpec::GroupedHorizontalBars(_) | ChartRenderSpec::StackedTimelineBars(_) => {
                Some(CutAxis::Y)
            }
            ChartRenderSpec::GroupedTreemap(s) => match s.tiling {
                TreemapTiling::Columns => Some(CutAxis::Y),
                TreemapTiling::Squarified => None,
            },
            ChartRenderSpec::TimelineBars(_)
            | ChartRenderSpec::HorizontalBars(_)
            | ChartRenderSpec::VarianceBridge(_)
            | ChartRenderSpec::MultiScenarioLines(_)
            | ChartRenderSpec::StackedArea(_)
            | ChartRenderSpec::FootballField(_)
            | ChartRenderSpec::Scatter(_)
            | ChartRenderSpec::Bubble(_)
            | ChartRenderSpec::XyLines(_)
            | ChartRenderSpec::Pie(_)
            | ChartRenderSpec::Donut(_)
            | ChartRenderSpec::Sankey(_)
            | ChartRenderSpec::Treemap(_) => None,
        },
        SplitAxisMode::Axis2SeriesExpansion => match spec_many {
            ChartRenderSpec::StackedTimelineBars(_) | ChartRenderSpec::GroupedBars(_) => {
                Some(CutAxis::X)
            }
            ChartRenderSpec::StackedHorizontalBars(_)
            | ChartRenderSpec::GroupedHorizontalBars(_) => Some(CutAxis::Y),
            ChartRenderSpec::GroupedTreemap(s) => match s.tiling {
                TreemapTiling::Columns => Some(CutAxis::X),
                TreemapTiling::Squarified => None,
            },
            ChartRenderSpec::TimelineBars(_)
            | ChartRenderSpec::HorizontalBars(_)
            | ChartRenderSpec::VarianceBridge(_)
            | ChartRenderSpec::MultiScenarioLines(_)
            | ChartRenderSpec::StackedArea(_)
            | ChartRenderSpec::FootballField(_)
            | ChartRenderSpec::Scatter(_)
            | ChartRenderSpec::Bubble(_)
            | ChartRenderSpec::XyLines(_)
            | ChartRenderSpec::Pie(_)
            | ChartRenderSpec::Donut(_)
            | ChartRenderSpec::Sankey(_)
            | ChartRenderSpec::Treemap(_) => None,
        },
    }
}

/// Extracts single-rect geometry if `group` carries strictly one positive-area finite
/// `ChartPrimitive::Rect` and no `label_blocks`.
pub(super) fn single_rect_prim(group: &ChartGroup<'_>) -> Option<RectGeom> {
    if group.geoms.len() != 1 || !group.label_blocks.is_empty() {
        return None;
    }
    let g = group.geoms.first()?;
    let (rect, radius, fill, stroke) = match g.prim {
        ChartPrimitive::Rect {
            rect,
            radius,
            fill,
            stroke,
        } => (rect, radius, fill, stroke),
        ChartPrimitive::Line { .. }
        | ChartPrimitive::Path { .. }
        | ChartPrimitive::Polygon { .. }
        | ChartPrimitive::Circle { .. }
        | ChartPrimitive::ClipRect { .. }
        | ChartPrimitive::Text(_)
        | ChartPrimitive::Tagged { .. } => return None,
    };

    let x0 = g.origin.ox + f64::from(rect.x().get());
    let y0 = g.origin.oy + f64::from(rect.y().get());
    let w_f32 = rect.width().get();
    let h_f32 = rect.height().get();
    let w_f64 = f64::from(w_f32);
    let h_f64 = f64::from(h_f32);
    let x1 = x0 + w_f64;
    let y1 = y0 + h_f64;
    if !x0.is_finite()
        || !y0.is_finite()
        || !x1.is_finite()
        || !y1.is_finite()
        || w_f64 <= 0.0
        || h_f64 <= 0.0
        || x1 <= x0
        || y1 <= y0
    {
        return None;
    }
    let clamped_r = f64::from(clamp_radius(radius.get(), w_f32, h_f32));
    Some(RectGeom {
        rect: RectF64 { x0, y0, x1, y1 },
        radius: clamped_r,
        fill: *fill,
        stroke: *stroke,
    })
}

fn single_item_primary_key<'a>(group: &'a ChartGroup<'a>) -> Option<&'a str> {
    if group.norm_part != NormalizedChartPart::PrimaryBody {
        return None;
    }
    let (sem_key, _) = group.match_key.as_ref()?;
    match sem_key {
        SemanticChartKey::SingleItem(k) => Some(k.as_str()),
        SemanticChartKey::ExactTarget(_)
        | SemanticChartKey::SeriesItem(_, _)
        | SemanticChartKey::StackCategory(_)
        | SemanticChartKey::Series(_)
        | SemanticChartKey::DonutCenter
        | SemanticChartKey::TreemapGroup(_)
        | SemanticChartKey::SankeyNode(_)
        | SemanticChartKey::SankeyLink(_, _)
        | SemanticChartKey::Mark { .. } => None,
    }
}

// ============================================================================
// Recursive Guillotine Partition (RGP) + deterministic KD-tree centroid fallback
// ============================================================================

#[inline]
fn rect_axis_span(rect: RectF64, axis: CutAxis) -> (f64, f64, f64) {
    match axis {
        CutAxis::X => (rect.x0, rect.x1, rect.y0),
        CutAxis::Y => (rect.y0, rect.y1, rect.x0),
    }
}

type GuillotineBands = Vec<(Vec<usize>, f64)>;

/// Sweep-line guillotine band detector along `axis`, returning `Some(bands)` iff `K >= 2`
/// non-overlapping bands exist (each carrying its subset indices and rendered band thickness).
pub(super) fn find_guillotine_bands(
    targets: &[(usize, RectF64)],
    subset: &[usize],
    axis: CutAxis,
) -> Option<GuillotineBands> {
    if subset.len() < 2 {
        return None;
    }
    let mut ordered: Vec<(usize, usize, RectF64)> = subset
        .iter()
        .copied()
        .filter_map(|idx| targets.get(idx).map(|&(orig, rect)| (idx, orig, rect)))
        .collect();
    if ordered.len() < 2 {
        return None;
    }
    ordered.sort_by(|&(_, a_orig, ra), &(_, b_orig, rb)| {
        let (a_lo, a_hi, a_other) = rect_axis_span(ra, axis);
        let (b_lo, b_hi, b_other) = rect_axis_span(rb, axis);
        a_lo.total_cmp(&b_lo)
            .then_with(|| a_hi.total_cmp(&b_hi))
            .then_with(|| a_other.total_cmp(&b_other))
            .then_with(|| a_orig.cmp(&b_orig))
    });

    let [(first, _, first_rect), rest @ ..] = ordered.as_slice() else {
        return None;
    };
    let mut bands: Vec<(Vec<usize>, f64)> = Vec::new();
    let (mut cur_min, mut cur_max, _) = rect_axis_span(*first_rect, axis);
    let mut cur_band = vec![*first];

    for &(idx, _, rect) in rest {
        let (lo, hi, _) = rect_axis_span(rect, axis);
        let cut_eps = GUILLOTINE_EPS_PT.min(0.5 * (cur_max - cur_min).max(0.0));
        if lo >= cur_max - cut_eps {
            bands.push((cur_band, (cur_max - cur_min).max(0.0)));
            cur_band = vec![idx];
            cur_min = lo;
            cur_max = hi;
        } else {
            cur_band.push(idx);
            cur_max = cur_max.max(hi);
        }
    }
    bands.push((cur_band, (cur_max - cur_min).max(0.0)));

    (bands.len() >= 2).then_some(bands)
}

fn slice_rect_along_axis(
    cur_rect: RectF64,
    outer: OuterEdges,
    axis: CutAxis,
    weights: &[f64],
) -> Vec<(RectF64, OuterEdges)> {
    let k = weights.len();
    let total_weight: f64 = weights.iter().copied().sum();
    let (span_lo, span_hi) = match axis {
        CutAxis::X => (cur_rect.x0, cur_rect.x1),
        CutAxis::Y => (cur_rect.y0, cur_rect.y1),
    };
    let span = (span_hi - span_lo).max(0.0);
    let mut out = Vec::with_capacity(k);
    let mut cursor = span_lo;
    let mut cum_weight = 0.0_f64;

    for (band_idx, &w) in weights.iter().enumerate() {
        let next_pos = if band_idx + 1 == k {
            span_hi
        } else if total_weight > 0.0 {
            cum_weight += w.max(0.0);
            let frac = (cum_weight / total_weight).clamp(0.0, 1.0);
            (span_lo + span * frac).clamp(cursor, span_hi)
        } else {
            let frac = ((band_idx + 1) as f64 / (k as f64)).clamp(0.0, 1.0);
            (span_lo + span * frac).clamp(cursor, span_hi)
        };

        let (sub_rect, sub_outer) = match axis {
            CutAxis::X => (
                RectF64 {
                    x0: cursor,
                    y0: cur_rect.y0,
                    x1: next_pos,
                    y1: cur_rect.y1,
                },
                OuterEdges {
                    left: outer.left && band_idx == 0,
                    right: outer.right && band_idx + 1 == k,
                    top: outer.top,
                    bottom: outer.bottom,
                },
            ),
            CutAxis::Y => (
                RectF64 {
                    x0: cur_rect.x0,
                    y0: cursor,
                    x1: cur_rect.x1,
                    y1: next_pos,
                },
                OuterEdges {
                    left: outer.left,
                    right: outer.right,
                    top: outer.top && band_idx == 0,
                    bottom: outer.bottom && band_idx + 1 == k,
                },
            ),
        };
        cursor = next_pos;
        out.push((sub_rect, sub_outer));
    }

    out
}

fn partition_rect_recursive(
    cur_rect: RectF64,
    outer: OuterEdges,
    targets: &[(usize, RectF64)],
    subset: &[usize],
    preferred: Option<CutAxis>,
    all_guillotine: &mut bool,
    out: &mut Vec<RectSplitSlice>,
) {
    match subset {
        [] => return,
        [only_idx] => {
            if let Some(&(child_group_idx, target_rect)) = targets.get(*only_idx) {
                out.push(RectSplitSlice {
                    child_group_idx,
                    start_rect: cur_rect,
                    target_rect,
                    outer,
                });
            }
            return;
        }
        [_, _, ..] => {}
    }

    let chosen_cut: Option<(CutAxis, GuillotineBands)> = match preferred {
        Some(pref_axis) => {
            let ortho = match pref_axis {
                CutAxis::X => CutAxis::Y,
                CutAxis::Y => CutAxis::X,
            };
            if let Some(bands) = find_guillotine_bands(targets, subset, pref_axis) {
                Some((pref_axis, bands))
            } else {
                find_guillotine_bands(targets, subset, ortho).map(|bands| (ortho, bands))
            }
        }
        None => {
            let x_bands = find_guillotine_bands(targets, subset, CutAxis::X);
            let y_bands = find_guillotine_bands(targets, subset, CutAxis::Y);
            match (x_bands, y_bands) {
                (Some(xb), Some(yb)) => {
                    let mut min_x = f64::INFINITY;
                    let mut max_x = f64::NEG_INFINITY;
                    let mut min_y = f64::INFINITY;
                    let mut max_y = f64::NEG_INFINITY;
                    for &idx in subset {
                        let Some(&(_, r)) = targets.get(idx) else {
                            continue;
                        };
                        min_x = min_x.min(r.x0);
                        max_x = max_x.max(r.x1);
                        min_y = min_y.min(r.y0);
                        max_y = max_y.max(r.y1);
                    }
                    if (max_x - min_x) >= (max_y - min_y) {
                        Some((CutAxis::X, xb))
                    } else {
                        Some((CutAxis::Y, yb))
                    }
                }
                (Some(xb), None) => Some((CutAxis::X, xb)),
                (None, Some(yb)) => Some((CutAxis::Y, yb)),
                (None, None) => None,
            }
        }
    };

    if let Some((axis, bands)) = chosen_cut {
        let weights: Vec<f64> = bands.iter().map(|(_, w)| *w).collect();
        let sub_rects = slice_rect_along_axis(cur_rect, outer, axis, &weights);
        for ((band_subset, _), (sub_rect, sub_outer)) in bands.into_iter().zip(sub_rects) {
            partition_rect_recursive(
                sub_rect,
                sub_outer,
                targets,
                &band_subset,
                preferred,
                all_guillotine,
                out,
            );
        }
        return;
    }

    // Deterministic KD-tree centroid fallback for overlapping non-guillotine targets.
    let mut ordered: Vec<(usize, usize, RectF64)> = subset
        .iter()
        .copied()
        .filter_map(|idx| targets.get(idx).map(|&(orig, rect)| (idx, orig, rect)))
        .collect();
    match ordered.as_slice() {
        [] => return,
        [(_, child_group_idx, target_rect)] => {
            out.push(RectSplitSlice {
                child_group_idx: *child_group_idx,
                start_rect: cur_rect,
                target_rect: *target_rect,
                outer,
            });
            return;
        }
        [_, _, ..] => {}
    }

    *all_guillotine = false;
    let mut min_cx = f64::INFINITY;
    let mut max_cx = f64::NEG_INFINITY;
    let mut min_cy = f64::INFINITY;
    let mut max_cy = f64::NEG_INFINITY;
    for &(_, _, r) in &ordered {
        let cx = r.center_x();
        let cy = r.center_y();
        min_cx = min_cx.min(cx);
        max_cx = max_cx.max(cx);
        min_cy = min_cy.min(cy);
        max_cy = max_cy.max(cy);
    }
    let spread_x = (max_cx - min_cx).max(0.0);
    let spread_y = (max_cy - min_cy).max(0.0);
    let axis = if (spread_x - spread_y).abs() <= 1e-9 {
        if cur_rect.width() >= cur_rect.height() {
            CutAxis::X
        } else {
            CutAxis::Y
        }
    } else if spread_x > spread_y {
        CutAxis::X
    } else {
        CutAxis::Y
    };

    ordered.sort_by(|&(_, a_orig, ra), &(_, b_orig, rb)| {
        let (a_main, a_other) = match axis {
            CutAxis::X => (ra.center_x(), ra.center_y()),
            CutAxis::Y => (ra.center_y(), ra.center_x()),
        };
        let (b_main, b_other) = match axis {
            CutAxis::X => (rb.center_x(), rb.center_y()),
            CutAxis::Y => (rb.center_y(), rb.center_x()),
        };
        a_main
            .total_cmp(&b_main)
            .then_with(|| a_other.total_cmp(&b_other))
            .then_with(|| a_orig.cmp(&b_orig))
    });

    let mid = ordered.len() / 2;
    let Some((left_items, right_items)) = ordered.split_at_checked(mid) else {
        return;
    };
    let left_subset: Vec<usize> = left_items.iter().map(|&(idx, _, _)| idx).collect();
    let right_subset: Vec<usize> = right_items.iter().map(|&(idx, _, _)| idx).collect();
    let w_left: f64 = left_items.iter().map(|&(_, _, r)| r.area()).sum();
    let w_right: f64 = right_items.iter().map(|&(_, _, r)| r.area()).sum();
    let weights = if w_left + w_right > 0.0 {
        [w_left, w_right]
    } else {
        [left_subset.len() as f64, right_subset.len() as f64]
    };
    let sub_rects = slice_rect_along_axis(cur_rect, outer, axis, &weights);
    if let [(r_left, o_left), (r_right, o_right)] = sub_rects.as_slice() {
        partition_rect_recursive(
            *r_left,
            *o_left,
            targets,
            &left_subset,
            preferred,
            all_guillotine,
            out,
        );
        partition_rect_recursive(
            *r_right,
            *o_right,
            targets,
            &right_subset,
            preferred,
            all_guillotine,
            out,
        );
    }
}

/// Partitions `parent_rect` gaplessly into `targets.len()` slices and sorts output slices by
/// resting `child_group_idx` paint order so overlapping KD-tree targets preserve resting z-order
/// and Split/Merge execute in identical slice order.
pub(super) fn partition_rect(
    parent_rect: RectF64,
    targets: &[(usize, RectF64)],
    preferred: Option<CutAxis>,
) -> (Vec<RectSplitSlice>, bool) {
    let mut slices = Vec::with_capacity(targets.len());
    let mut all_guillotine = true;
    let subset: Vec<usize> = (0..targets.len()).collect();
    partition_rect_recursive(
        parent_rect,
        OuterEdges::ALL,
        targets,
        &subset,
        preferred,
        &mut all_guillotine,
        &mut slices,
    );
    slices.sort_by_key(|s| s.child_group_idx);
    (slices, all_guillotine)
}

// ============================================================================
// Pure IEEE-754 zero-trig polar, circle, hollow-donut, star-polygon, and rect
// parent parsing & 64-vertex contour slicing (Spec 9)
// ============================================================================

#[inline]
fn lerp2(a: (f64, f64), b: (f64, f64), t: f64) -> (f64, f64) {
    (lerp_f64(a.0, b.0, t), lerp_f64(a.1, b.1, t))
}

fn points_bbox(pts: &[(f64, f64)]) -> Option<RectF64> {
    let mut min_x = f64::INFINITY;
    let mut min_y = f64::INFINITY;
    let mut max_x = f64::NEG_INFINITY;
    let mut max_y = f64::NEG_INFINITY;
    for &(x, y) in pts {
        if !x.is_finite() || !y.is_finite() {
            return None;
        }
        min_x = min_x.min(x);
        min_y = min_y.min(y);
        max_x = max_x.max(x);
        max_y = max_y.max(y);
    }
    if !min_x.is_finite()
        || !min_y.is_finite()
        || !max_x.is_finite()
        || !max_y.is_finite()
        || max_x <= min_x
        || max_y <= min_y
    {
        return None;
    }
    Some(RectF64 {
        x0: min_x,
        y0: min_y,
        x1: max_x,
        y1: max_y,
    })
}

fn bool_vec_to_contour_mask(flags: &[bool]) -> Option<[bool; CONTOUR_SAMPLE_COUNT]> {
    if flags.len() != CONTOUR_SAMPLE_COUNT {
        return None;
    }
    let mut arr = [false; CONTOUR_SAMPLE_COUNT];
    for (dst, &src) in arr.iter_mut().zip(flags.iter()) {
        *dst = src;
    }
    Some(arr)
}

enum ParsedSplitParent {
    Rect(RectGeom),
    PieWedge {
        center: (f64, f64),
        outer_arc: ParsedSubpath,
        v_start: (f64, f64),
        v_mid: (f64, f64),
        parent_bbox: RectF64,
        fill: Option<Rgba>,
        stroke: Option<ChartStroke>,
    },
    DonutWedge {
        center: (f64, f64),
        outer_arc: ParsedSubpath,
        inner_arc: ParsedSubpath,
        v_start: (f64, f64),
        v_mid: (f64, f64),
        parent_bbox: RectF64,
        fill: Option<Rgba>,
        stroke: Option<ChartStroke>,
    },
    Circle {
        center: (f64, f64),
        outer_loop: ParsedSubpath,
        parent_bbox: RectF64,
        fill: Option<Rgba>,
        stroke: Option<ChartStroke>,
    },
    HollowDonutRing {
        outer_loop: ParsedSubpath,
        inner_loop: ParsedSubpath,
        parent_bbox: RectF64,
        fill: Option<Rgba>,
        stroke: Option<ChartStroke>,
    },
    StarPolygon {
        center: (f64, f64),
        perimeter_pts: Vec<(f64, f64)>,
        parent_bbox: RectF64,
        fill: Option<Rgba>,
        stroke: Option<ChartStroke>,
    },
}

impl ParsedSplitParent {
    fn parent_bbox(&self) -> RectF64 {
        match self {
            Self::Rect(rg) => rg.rect,
            Self::PieWedge { parent_bbox, .. }
            | Self::DonutWedge { parent_bbox, .. }
            | Self::Circle { parent_bbox, .. }
            | Self::HollowDonutRing { parent_bbox, .. }
            | Self::StarPolygon { parent_bbox, .. } => *parent_bbox,
        }
    }

    fn surface(&self) -> (Option<Rgba>, Option<ChartStroke>) {
        match self {
            Self::Rect(rg) => (rg.fill, rg.stroke),
            Self::PieWedge { fill, stroke, .. }
            | Self::DonutWedge { fill, stroke, .. }
            | Self::Circle { fill, stroke, .. }
            | Self::HollowDonutRing { fill, stroke, .. }
            | Self::StarPolygon { fill, stroke, .. } => (*fill, *stroke),
        }
    }
}

fn translate_page_f32_point(origin: ChartOrigin, pt: Point) -> Option<(f64, f64)> {
    let x32 = (origin.ox + f64::from(pt.x.get())) as f32;
    let y32 = (origin.oy + f64::from(pt.y.get())) as f32;
    if !x32.is_finite() || !y32.is_finite() {
        return None;
    }
    Some((f64::from(x32), f64::from(y32)))
}

fn parse_open_cubic_arc(
    origin: ChartOrigin,
    start_pt: Point,
    cubics: &[PathCommand],
) -> Option<ParsedSubpath> {
    if cubics.is_empty()
        || !cubics
            .iter()
            .all(|cmd| matches!(cmd, PathCommand::CubicTo { .. }))
    {
        return None;
    }
    let mut cmds = Vec::with_capacity(cubics.len() + 1);
    cmds.push(PathCommand::MoveTo(start_pt));
    cmds.extend_from_slice(cubics);
    let skia_path = build_chart_path(origin, &cmds).ok().flatten()?;
    let parsed = parse_path(&skia_path);
    let [sp] = parsed.subpaths.as_slice() else {
        return None;
    };
    if sp.closed || !sp.total_len.is_finite() || sp.total_len <= 0.0 || sp.segments.is_empty() {
        return None;
    }
    Some(sp.clone())
}

fn parse_pie_wedge_parent(
    origin: ChartOrigin,
    commands: &[PathCommand],
    fill: Option<Rgba>,
    stroke: Option<ChartStroke>,
) -> Option<ParsedSplitParent> {
    // Exact grammar: MoveTo(center), LineTo(o_start), 1.. CubicTo, Close (nothing trailing).
    let [
        PathCommand::MoveTo(center_pt),
        PathCommand::LineTo(o_start_pt),
        cubics @ ..,
        PathCommand::Close,
    ] = commands
    else {
        return None;
    };
    let center = translate_page_f32_point(origin, *center_pt)?;
    let outer_arc = parse_open_cubic_arc(origin, *o_start_pt, cubics)?;
    let o_start = outer_arc.start;
    let o_end = outer_arc.segments.last()?.end_point();
    let o_mid = subpath_point_at_frac(&outer_arc, 0.5)?;

    let dx_s = o_start.0 - center.0;
    let dy_s = o_start.1 - center.1;
    let r_start = dx_s.hypot(dy_s);
    if !r_start.is_finite() || r_start <= 1e-4 {
        return None;
    }
    let r_end = (o_end.0 - center.0).hypot(o_end.1 - center.1);
    let dx_m = o_mid.0 - center.0;
    let dy_m = o_mid.1 - center.1;
    let r_mid = dx_m.hypot(dy_m);
    if !r_end.is_finite() || !r_mid.is_finite() || r_mid <= 1e-4 {
        return None;
    }
    let r_ref = r_start.max(1.0);
    if (r_end - r_start).abs() > 1e-2 * r_ref || (r_mid - r_start).abs() > 2e-2 * r_ref {
        return None;
    }
    // Strict CW orientation in screen coords (+x right, +y down): holds for every sweep in (0, 360).
    let cross = dx_s * dy_m - dy_s * dx_m;
    if !cross.is_finite() || cross <= 0.0 {
        return None;
    }

    let v_start = (dx_s / r_start, dy_s / r_start);
    let v_mid = (dx_m / r_mid, dy_m / r_mid);
    let mut bbox_pts = sample_subpath_range_uniform(&outer_arc, 0.0, 1.0, CONTOUR_SAMPLE_COUNT);
    if bbox_pts.is_empty() {
        return None;
    }
    bbox_pts.push(center);
    let parent_bbox = points_bbox(&bbox_pts)?;

    Some(ParsedSplitParent::PieWedge {
        center,
        outer_arc,
        v_start,
        v_mid,
        parent_bbox,
        fill,
        stroke,
    })
}

fn parse_donut_wedge_parent(
    origin: ChartOrigin,
    commands: &[PathCommand],
    fill: Option<Rgba>,
    stroke: Option<ChartStroke>,
) -> Option<ParsedSplitParent> {
    // Exact grammar: MoveTo(o_start), 1.. CubicTo, LineTo(i_end), 1.. CubicTo, Close.
    let [
        PathCommand::MoveTo(o_start_pt),
        middle @ ..,
        PathCommand::Close,
    ] = commands
    else {
        return None;
    };
    let line_pos = middle
        .iter()
        .position(|cmd| matches!(cmd, PathCommand::LineTo(_)))?;
    let outer_cubics = middle.get(..line_pos)?;
    let PathCommand::LineTo(i_end_pt) = middle.get(line_pos)? else {
        return None;
    };
    let inner_cubics = middle.get(line_pos + 1..)?;

    let outer_arc = parse_open_cubic_arc(origin, *o_start_pt, outer_cubics)?;
    let inner_arc = parse_open_cubic_arc(origin, *i_end_pt, inner_cubics)?;

    let o_start = outer_arc.start;
    let o_end = outer_arc.segments.last()?.end_point();
    let i_end = inner_arc.start;
    let i_start = inner_arc.segments.last()?.end_point();

    let k = inner_arc.total_len / outer_arc.total_len;
    if !k.is_finite() || k <= 1e-4 || k >= 1.0 - 1e-4 {
        return None;
    }
    let inv_1mk = 1.0 / (1.0 - k);
    let c_start = (
        (i_start.0 - k * o_start.0) * inv_1mk,
        (i_start.1 - k * o_start.1) * inv_1mk,
    );
    let c_end = (
        (i_end.0 - k * o_end.0) * inv_1mk,
        (i_end.1 - k * o_end.1) * inv_1mk,
    );
    let center = (0.5 * (c_start.0 + c_end.0), 0.5 * (c_start.1 + c_end.1));
    if !center.0.is_finite() || !center.1.is_finite() {
        return None;
    }

    let o_mid = subpath_point_at_frac(&outer_arc, 0.5)?;
    let i_mid = subpath_point_at_frac(&inner_arc, 0.5)?;

    let dx_os = o_start.0 - center.0;
    let dy_os = o_start.1 - center.1;
    let r_outer = dx_os.hypot(dy_os);
    let r_inner = (i_start.0 - center.0).hypot(i_start.1 - center.1);
    if !r_outer.is_finite() || !r_inner.is_finite() || r_inner <= 1e-4 || r_outer <= r_inner {
        return None;
    }

    let r_oe = (o_end.0 - center.0).hypot(o_end.1 - center.1);
    let dx_om = o_mid.0 - center.0;
    let dy_om = o_mid.1 - center.1;
    let r_om = dx_om.hypot(dy_om);
    let dx_ie = i_end.0 - center.0;
    let dy_ie = i_end.1 - center.1;
    let r_ie = dx_ie.hypot(dy_ie);
    let dx_im = i_mid.0 - center.0;
    let dy_im = i_mid.1 - center.1;
    let r_im = dx_im.hypot(dy_im);
    if !r_oe.is_finite()
        || !r_om.is_finite()
        || !r_ie.is_finite()
        || !r_im.is_finite()
        || r_om <= 1e-4
    {
        return None;
    }
    let tol = 1e-2 * r_outer.max(1.0);
    if (r_oe - r_outer).abs() > tol
        || (r_om - r_outer).abs() > tol
        || (r_ie - r_inner).abs() > tol
        || (r_im - r_inner).abs() > tol
    {
        return None;
    }

    // Outer arc CW (`> 0.0`), inner arc CCW (`< 0.0`).
    let cross_outer = dx_os * dy_om - dy_os * dx_om;
    let cross_inner = dx_ie * dy_im - dy_ie * dx_im;
    if !cross_outer.is_finite()
        || !cross_inner.is_finite()
        || cross_outer <= 0.0
        || cross_inner >= 0.0
    {
        return None;
    }

    let v_start = (dx_os / r_outer, dy_os / r_outer);
    let v_mid = (dx_om / r_om, dy_om / r_om);

    let mut bbox_pts = sample_subpath_range_uniform(&outer_arc, 0.0, 1.0, CONTOUR_SAMPLE_COUNT);
    let inner_pts = sample_subpath_range_uniform(&inner_arc, 0.0, 1.0, CONTOUR_SAMPLE_COUNT);
    if bbox_pts.is_empty() || inner_pts.is_empty() {
        return None;
    }
    bbox_pts.extend(inner_pts);
    let parent_bbox = points_bbox(&bbox_pts)?;

    Some(ParsedSplitParent::DonutWedge {
        center,
        outer_arc,
        inner_arc,
        v_start,
        v_mid,
        parent_bbox,
        fill,
        stroke,
    })
}

fn parse_hollow_donut_ring_parent(
    origin: ChartOrigin,
    commands: &[PathCommand],
    fill: Option<Rgba>,
    stroke: Option<ChartStroke>,
) -> Option<ParsedSplitParent> {
    // Exact 2-subpath grammar: [MoveTo, 1.. CubicTo, Close, MoveTo, 1.. CubicTo, Close].
    let first_close = commands
        .iter()
        .position(|cmd| matches!(cmd, PathCommand::Close))?;
    let sub1 = commands.get(..=first_close)?;
    let sub2 = commands.get(first_close + 1..)?;
    let [PathCommand::MoveTo(_), c1 @ .., PathCommand::Close] = sub1 else {
        return None;
    };
    let [PathCommand::MoveTo(_), c2 @ .., PathCommand::Close] = sub2 else {
        return None;
    };
    if c1.is_empty()
        || c2.is_empty()
        || !c1.iter().all(|c| matches!(c, PathCommand::CubicTo { .. }))
        || !c2.iter().all(|c| matches!(c, PathCommand::CubicTo { .. }))
    {
        return None;
    }

    let skia_path = build_chart_path(origin, commands).ok().flatten()?;
    let parsed = parse_path(&skia_path);
    let [outer_loop, inner_loop] = parsed.subpaths.as_slice() else {
        return None;
    };
    if !outer_loop.closed
        || !inner_loop.closed
        || !outer_loop.total_len.is_finite()
        || !inner_loop.total_len.is_finite()
        || outer_loop.total_len <= inner_loop.total_len
        || inner_loop.total_len <= 0.0
    {
        return None;
    }

    let outer_16 = resample_subpath_uniform(outer_loop, 16);
    let inner_16 = resample_subpath_uniform(inner_loop, 16);
    if signed_area(&outer_16) <= 0.0 || signed_area(&inner_16) >= 0.0 {
        return None;
    }

    let o_0 = subpath_point_at_frac(outer_loop, 0.0)?;
    let o_half = subpath_point_at_frac(outer_loop, 0.5)?;
    let center = (0.5 * (o_0.0 + o_half.0), 0.5 * (o_0.1 + o_half.1));
    if !center.0.is_finite() || !center.1.is_finite() {
        return None;
    }
    let i_0 = subpath_point_at_frac(inner_loop, 0.0)?;
    let r_outer = (o_0.0 - center.0).hypot(o_0.1 - center.1);
    let r_inner = (i_0.0 - center.0).hypot(i_0.1 - center.1);
    if !r_outer.is_finite() || !r_inner.is_finite() || r_inner <= 1e-4 || r_outer <= r_inner {
        return None;
    }

    let tol = 1e-2 * r_outer.max(1.0);
    // Both loops must align at 12 o'clock above center.
    if o_0.1 >= center.1
        || i_0.1 >= center.1
        || (o_0.0 - center.0).abs() > tol
        || (i_0.0 - center.0).abs() > tol
    {
        return None;
    }
    for u in [0.0_f64, 0.25, 0.5, 0.75] {
        let po = subpath_point_at_frac(outer_loop, u)?;
        let pi = subpath_point_at_frac(inner_loop, u)?;
        let ro = (po.0 - center.0).hypot(po.1 - center.1);
        let ri = (pi.0 - center.0).hypot(pi.1 - center.1);
        if (ro - r_outer).abs() > tol || (ri - r_inner).abs() > tol {
            return None;
        }
    }

    let parent_bbox = RectF64 {
        x0: center.0 - r_outer,
        y0: center.1 - r_outer,
        x1: center.0 + r_outer,
        y1: center.1 + r_outer,
    };
    if !parent_bbox.x0.is_finite()
        || !parent_bbox.y0.is_finite()
        || !parent_bbox.x1.is_finite()
        || !parent_bbox.y1.is_finite()
    {
        return None;
    }

    Some(ParsedSplitParent::HollowDonutRing {
        outer_loop: outer_loop.clone(),
        inner_loop: inner_loop.clone(),
        parent_bbox,
        fill,
        stroke,
    })
}

/// Recovered polar geometry for a matched 1:1 pie wedge, donut wedge, or 1-slice hollow donut ring.
#[derive(Debug, Clone, Copy)]
pub(super) struct ParsedPolarWedge {
    pub(super) cx: f64,
    pub(super) cy: f64,
    pub(super) r_inner: f64,
    pub(super) r_outer: f64,
    pub(super) start_cw: f64,
    pub(super) sweep_cw: f64,
}

/// Recovers `(start_cw, sweep_cw)` in clockwise radians from start/mid/end ray angles and validates
/// half-sweep bounds and outer arc-length consistency so `f32`-quantized tiny negative angle jitter
/// on ultra-thin wedges never wraps through `rem_euclid(TAU)` into a full 360° ring.
fn recover_wedge_angles(
    theta_s: f64,
    theta_m: f64,
    theta_e: f64,
    r_outer: f64,
    outer_arc_len: f64,
) -> Option<(f64, f64)> {
    if !r_outer.is_finite() || r_outer <= 0.0 || !outer_arc_len.is_finite() || outer_arc_len <= 0.0
    {
        return None;
    }
    let half1 = (theta_m - theta_s).rem_euclid(TAU);
    let half2 = (theta_e - theta_m).rem_euclid(TAU);
    if !half1.is_finite()
        || !half2.is_finite()
        || half1 <= 0.0
        || half2 <= 0.0
        || half1 >= PI + 1e-2
        || half2 >= PI + 1e-2
    {
        return None;
    }
    let sweep_cw = half1 + half2;
    if !sweep_cw.is_finite()
        || sweep_cw <= 0.0
        || sweep_cw > TAU + 1e-3
        || (r_outer * sweep_cw - outer_arc_len).abs() > 0.05 * outer_arc_len.max(1e-2)
    {
        return None;
    }
    let sweep_cw = sweep_cw.min(TAU);
    let start_cw = if theta_s > PI && theta_s + 0.5 * sweep_cw > TAU {
        theta_s - TAU
    } else {
        theta_s
    };
    Some((start_cw, sweep_cw))
}

/// Parses a polar `ChartPrimitive::Path` (`PieWedge`, `DonutWedge`, or `HollowDonutRing`) into
/// exact `(cx, cy, r_inner, r_outer, start_cw, sweep_cw)` polar coordinates for 1:1 morphing.
pub(super) fn parse_polar_wedge(
    origin: ChartOrigin,
    commands: &[PathCommand],
) -> Option<ParsedPolarWedge> {
    let parsed = parse_pie_wedge_parent(origin, commands, None, None)
        .or_else(|| parse_donut_wedge_parent(origin, commands, None, None))
        .or_else(|| parse_hollow_donut_ring_parent(origin, commands, None, None))?;

    match parsed {
        ParsedSplitParent::PieWedge {
            center, outer_arc, ..
        } => {
            let o_start = outer_arc.start;
            let o_end = outer_arc.segments.last()?.end_point();
            let o_mid = subpath_point_at_frac(&outer_arc, 0.5)?;
            let r_outer = (o_start.0 - center.0).hypot(o_start.1 - center.1);
            if !r_outer.is_finite() || r_outer <= 0.0 {
                return None;
            }
            let theta_s = cw_angle_from_vec(o_start.0 - center.0, o_start.1 - center.1);
            let theta_m = cw_angle_from_vec(o_mid.0 - center.0, o_mid.1 - center.1);
            let theta_e = cw_angle_from_vec(o_end.0 - center.0, o_end.1 - center.1);
            let (start_cw, sweep_cw) =
                recover_wedge_angles(theta_s, theta_m, theta_e, r_outer, outer_arc.total_len)?;
            Some(ParsedPolarWedge {
                cx: center.0,
                cy: center.1,
                r_inner: 0.0,
                r_outer,
                start_cw,
                sweep_cw,
            })
        }
        ParsedSplitParent::DonutWedge {
            center,
            outer_arc,
            inner_arc,
            ..
        } => {
            let o_start = outer_arc.start;
            let o_end = outer_arc.segments.last()?.end_point();
            let o_mid = subpath_point_at_frac(&outer_arc, 0.5)?;
            let i_end = inner_arc.start;
            let i_start = inner_arc.segments.last()?.end_point();
            let i_mid = subpath_point_at_frac(&inner_arc, 0.5)?;
            let r_outer = 0.5
                * ((o_start.0 - center.0).hypot(o_start.1 - center.1)
                    + (o_end.0 - center.0).hypot(o_end.1 - center.1));
            let r_inner = 0.5
                * ((i_start.0 - center.0).hypot(i_start.1 - center.1)
                    + (i_end.0 - center.0).hypot(i_end.1 - center.1));
            if !r_outer.is_finite() || !r_inner.is_finite() || r_inner <= 0.0 || r_outer <= r_inner
            {
                return None;
            }
            // Use exact radial differences `(o - i)` so recovered angles have zero sensitivity
            // to `k = inner_arc.total_len / outer_arc.total_len` center approximation.
            let theta_s = cw_angle_from_vec(o_start.0 - i_start.0, o_start.1 - i_start.1);
            let theta_m = cw_angle_from_vec(o_mid.0 - i_mid.0, o_mid.1 - i_mid.1);
            let theta_e = cw_angle_from_vec(o_end.0 - i_end.0, o_end.1 - i_end.1);
            let (start_cw, sweep_cw) =
                recover_wedge_angles(theta_s, theta_m, theta_e, r_outer, outer_arc.total_len)?;
            Some(ParsedPolarWedge {
                cx: center.0,
                cy: center.1,
                r_inner,
                r_outer,
                start_cw,
                sweep_cw,
            })
        }
        ParsedSplitParent::HollowDonutRing {
            inner_loop,
            parent_bbox,
            ..
        } => {
            let center = (parent_bbox.center_x(), parent_bbox.center_y());
            let r_outer = 0.5 * parent_bbox.width();
            let i_0 = subpath_point_at_frac(&inner_loop, 0.0)?;
            let r_inner = (i_0.0 - center.0).hypot(i_0.1 - center.1);
            if !center.0.is_finite()
                || !center.1.is_finite()
                || !r_outer.is_finite()
                || !r_inner.is_finite()
                || r_inner <= 0.0
                || r_outer <= r_inner
            {
                return None;
            }
            Some(ParsedPolarWedge {
                cx: center.0,
                cy: center.1,
                r_inner,
                r_outer,
                start_cw: 0.0,
                sweep_cw: TAU,
            })
        }
        ParsedSplitParent::Rect(_)
        | ParsedSplitParent::Circle { .. }
        | ParsedSplitParent::StarPolygon { .. } => None,
    }
}

fn parse_circle_parent(
    origin: ChartOrigin,
    center: Point,
    radius: Pt,
    fill: Option<Rgba>,
    stroke: Option<ChartStroke>,
) -> Option<ParsedSplitParent> {
    let cx = origin.ox + f64::from(center.x.get());
    let cy = origin.oy + f64::from(center.y.get());
    let r = f64::from(radius.get());
    let (cx32, cy32, r32) = (cx as f32, cy as f32, r as f32);
    if !cx.is_finite()
        || !cy.is_finite()
        || !r.is_finite()
        || r <= 0.0
        || !cx32.is_finite()
        || !cy32.is_finite()
        || !r32.is_finite()
        || r32 <= 0.0
    {
        return None;
    }
    let path = circle_path(cx32, cy32, r32)?;
    let parsed = parse_path(&path);
    let [outer_loop] = parsed.subpaths.as_slice() else {
        return None;
    };
    if !outer_loop.closed || !outer_loop.total_len.is_finite() || outer_loop.total_len <= 0.0 {
        return None;
    }
    let c_exact = (f64::from(cx32), f64::from(cy32));
    let r_exact = f64::from(r32);
    let parent_bbox = RectF64 {
        x0: c_exact.0 - r_exact,
        y0: c_exact.1 - r_exact,
        x1: c_exact.0 + r_exact,
        y1: c_exact.1 + r_exact,
    };
    Some(ParsedSplitParent::Circle {
        center: c_exact,
        outer_loop: outer_loop.clone(),
        parent_bbox,
        fill,
        stroke,
    })
}

fn parse_star_polygon_parent(
    origin: ChartOrigin,
    points: &[Point],
    fill: Option<Rgba>,
    stroke: Option<ChartStroke>,
) -> Option<ParsedSplitParent> {
    if points.len() < 3 {
        return None;
    }
    let mut cleaned: Vec<(f64, f64)> = Vec::with_capacity(points.len());
    for pt in points {
        let p = (
            origin.ox + f64::from(pt.x.get()),
            origin.oy + f64::from(pt.y.get()),
        );
        if !p.0.is_finite() || !p.1.is_finite() {
            return None;
        }
        if let Some(&prev) = cleaned.last()
            && (p.0 - prev.0).hypot(p.1 - prev.1) <= 1e-12
        {
            continue;
        }
        cleaned.push(p);
    }
    while cleaned.len() >= 2 {
        let (Some(&first), Some(&last)) = (cleaned.first(), cleaned.last()) else {
            break;
        };
        if (last.0 - first.0).hypot(last.1 - first.1) <= 1e-12 {
            cleaned.pop();
        } else {
            break;
        }
    }
    if cleaned.len() < 3 || !has_non_degenerate_area(&cleaned) {
        return None;
    }
    if signed_area(&cleaned) < 0.0 {
        cleaned.reverse();
    }

    let center = polygon_area_centroid(&cleaned)?;
    let k = cleaned.len();

    // Verify strict CW star-shapedness and locate the unique 12-o'clock crossing edge.
    let mut crossing: Option<(usize, (f64, f64))> = None;
    for idx in 0..k {
        let a = *cleaned.get(idx)?;
        let b = *cleaned.get((idx + 1) % k)?;
        let cross = (a.0 - center.0) * (b.1 - center.1) - (a.1 - center.1) * (b.0 - center.0);
        if !cross.is_finite() || cross <= 0.0 {
            return None;
        }
        if a.0 <= center.0 && b.0 > center.0 {
            if crossing.is_some() {
                return None;
            }
            let denom = b.0 - a.0;
            if !denom.is_finite() || denom <= 0.0 {
                return None;
            }
            let t = ((center.0 - a.0) / denom).clamp(0.0, 1.0);
            let y_hit = a.1 + t * (b.1 - a.1);
            if !y_hit.is_finite() || y_hit >= center.1 {
                return None;
            }
            crossing = Some((idx, (center.0, y_hit)));
        }
    }

    let (edge_idx, hit_pt) = crossing?;
    let a = *cleaned.get(edge_idx)?;
    let mut perimeter_pts = Vec::with_capacity(k + 1);
    perimeter_pts.push(hit_pt);
    for step in 1..k {
        let v = *cleaned.get((edge_idx + step) % k)?;
        perimeter_pts.push(v);
    }
    if (a.0 - hit_pt.0).hypot(a.1 - hit_pt.1) > 1e-12 {
        perimeter_pts.push(a);
    }
    if perimeter_pts.len() < 3 || !has_non_degenerate_area(&perimeter_pts) {
        return None;
    }

    let parent_bbox = points_bbox(&perimeter_pts)?;
    Some(ParsedSplitParent::StarPolygon {
        center,
        perimeter_pts,
        parent_bbox,
        fill,
        stroke,
    })
}

fn parse_split_parent(group: &ChartGroup<'_>) -> Option<ParsedSplitParent> {
    if group.geoms.len() != 1 || !group.label_blocks.is_empty() {
        return None;
    }
    let g = group.geoms.first()?;
    match g.prim {
        ChartPrimitive::Rect { .. } => single_rect_prim(group).map(ParsedSplitParent::Rect),
        ChartPrimitive::Circle {
            center,
            radius,
            fill,
            stroke,
        } => parse_circle_parent(g.origin, *center, *radius, *fill, *stroke),
        ChartPrimitive::Polygon {
            points,
            fill,
            stroke,
        } => parse_star_polygon_parent(g.origin, points, *fill, *stroke),
        ChartPrimitive::Path {
            commands,
            fill,
            stroke,
        } => parse_pie_wedge_parent(g.origin, commands, *fill, *stroke)
            .or_else(|| parse_donut_wedge_parent(g.origin, commands, *fill, *stroke))
            .or_else(|| parse_hollow_donut_ring_parent(g.origin, commands, *fill, *stroke)),
        ChartPrimitive::Line { .. }
        | ChartPrimitive::ClipRect { .. }
        | ChartPrimitive::Text(_)
        | ChartPrimitive::Tagged { .. } => None,
    }
}

/// Pure IEEE-754 monotonic scalar clockwise diamond angle in `[0.0, 4.0)` measured clockwise from
/// unit reference direction `u0` in screen coordinates (`+x` right, `+y` down), zero trig/sqrt.
#[inline]
pub(super) fn diamond_angle_cw(dx: f64, dy: f64, u0: (f64, f64)) -> f64 {
    let u1 = (-u0.1, u0.0);
    let a = dx * u0.0 + dy * u0.1;
    let b = dx * u1.0 + dy * u1.1;
    let m = a.abs() + b.abs();
    if !m.is_finite() || m <= 1e-12 {
        return 0.0;
    }
    if a >= 0.0 && b >= 0.0 {
        b / m
    } else if a < 0.0 && b >= 0.0 {
        1.0 + (-a) / m
    } else if a < 0.0 && b < 0.0 {
        2.0 + (-b) / m
    } else {
        3.0 + a / m
    }
}

struct SampledSplitChild {
    child_group_idx: usize,
    target_points: Vec<(f64, f64)>,
    target_bbox: RectF64,
    area: f64,
    fill_c: Option<Rgba>,
    stroke_c: Option<ChartStroke>,
    op_c: f64,
}

fn sample_split_child(child_idx: usize, group: &ChartGroup<'_>) -> Option<SampledSplitChild> {
    if group.geoms.len() != 1 || !group.label_blocks.is_empty() {
        return None;
    }
    let g = group.geoms.first()?;
    let sampled = sample_closed_chart_contour(g.prim, g.origin, CONTOUR_SAMPLE_COUNT)
        .ok()
        .flatten()?;
    let target_bbox = if let Some(rg) = single_rect_prim(group) {
        rg.rect
    } else {
        match g.prim {
            ChartPrimitive::Circle { center, radius, .. } => {
                let cx = g.origin.ox + f64::from(center.x.get());
                let cy = g.origin.oy + f64::from(center.y.get());
                let r = f64::from(radius.get());
                if !cx.is_finite() || !cy.is_finite() || !r.is_finite() || r <= 0.0 {
                    return None;
                }
                RectF64 {
                    x0: cx - r,
                    y0: cy - r,
                    x1: cx + r,
                    y1: cy + r,
                }
            }
            ChartPrimitive::Rect { .. }
            | ChartPrimitive::Polygon { .. }
            | ChartPrimitive::Path { .. }
            | ChartPrimitive::Line { .. }
            | ChartPrimitive::ClipRect { .. }
            | ChartPrimitive::Text(_)
            | ChartPrimitive::Tagged { .. } => points_bbox(&sampled.points)?,
        }
    };
    let area = signed_area(&sampled.points).abs();
    if !area.is_finite() || area <= 0.0 {
        return None;
    }
    let fill_c = sampled.fill.filter(|c| c.a > 0);
    let stroke_c = sampled
        .stroke
        .filter(|s| s.color.a > 0 && s.width.is_positive());
    Some(SampledSplitChild {
        child_group_idx: child_idx,
        target_points: sampled.points,
        target_bbox,
        area,
        fill_c,
        stroke_c,
        op_c: group.opacity,
    })
}

fn children_are_pairwise_disjoint(children: &[SampledSplitChild]) -> bool {
    for (i, ci) in children.iter().enumerate() {
        let pad_i = ci.stroke_c.map_or(0.0, |s| 0.5 * f64::from(s.width.get()));
        let ai_x0 = ci.target_bbox.x0 - pad_i;
        let ai_y0 = ci.target_bbox.y0 - pad_i;
        let ai_x1 = ci.target_bbox.x1 + pad_i;
        let ai_y1 = ci.target_bbox.y1 + pad_i;
        if let Some(rest) = children.get(i + 1..) {
            for cj in rest {
                let pad_j = cj.stroke_c.map_or(0.0, |s| 0.5 * f64::from(s.width.get()));
                let aj_x0 = cj.target_bbox.x0 - pad_j;
                let aj_y0 = cj.target_bbox.y0 - pad_j;
                let aj_x1 = cj.target_bbox.x1 + pad_j;
                let aj_y1 = cj.target_bbox.y1 + pad_j;
                let overlap_x = ai_x1.min(aj_x1) - ai_x0.max(aj_x0);
                let overlap_y = ai_y1.min(aj_y1) - ai_y0.max(aj_y0);
                if overlap_x > GUILLOTINE_EPS_PT && overlap_y > GUILLOTINE_EPS_PT {
                    return false;
                }
            }
        }
    }
    true
}

#[derive(Clone, Copy)]
enum ContourOrderGeometry {
    PolarWedge {
        center: (f64, f64),
        v_start: (f64, f64),
        v_mid: (f64, f64),
    },
    Full360,
}

fn order_contour_children(
    children: &[SampledSplitChild],
    geom: ContourOrderGeometry,
) -> Vec<usize> {
    let n = children.len();
    let mut order: Vec<usize> = (0..n).collect();
    if n < 2 {
        return order;
    }

    let mut min_tx = f64::INFINITY;
    let mut max_tx = f64::NEG_INFINITY;
    let mut min_ty = f64::INFINITY;
    let mut max_ty = f64::NEG_INFINITY;
    let mut union_rect: Option<RectF64> = None;
    for child in children {
        let tx = child.target_bbox.center_x();
        let ty = child.target_bbox.center_y();
        min_tx = min_tx.min(tx);
        max_tx = max_tx.max(tx);
        min_ty = min_ty.min(ty);
        max_ty = max_ty.max(ty);
        union_rect = Some(match union_rect {
            Some(acc) => acc.union(child.target_bbox),
            None => child.target_bbox,
        });
    }
    let span_x = (max_tx - min_tx).max(0.0);
    let span_y = (max_ty - min_ty).max(0.0);
    let is_collinear = span_x <= 1e-3 * span_y.max(1.0) || span_y <= 1e-3 * span_x.max(1.0);
    let (ref_x, ref_y) = union_rect.map_or((0.0, 0.0), |u| (u.center_x(), u.center_y()));

    match geom {
        ContourOrderGeometry::PolarWedge {
            center,
            v_start,
            v_mid,
        } => {
            let t_mid = (-v_mid.1, v_mid.0);
            let dot_start_mid = v_start.0 * v_mid.0 + v_start.1 * v_mid.1;
            if dot_start_mid >= -1e-6 {
                // Minor or semicircular polar wedge (<= 180 degrees): sort along CW tangent t_mid.
                order.sort_by(|&ia, &ib| {
                    let (Some(ca), Some(cb)) = (children.get(ia), children.get(ib)) else {
                        return ia.cmp(&ib);
                    };
                    let da = (
                        ca.target_bbox.center_x() - center.0,
                        ca.target_bbox.center_y() - center.1,
                    );
                    let db = (
                        cb.target_bbox.center_x() - center.0,
                        cb.target_bbox.center_y() - center.1,
                    );
                    let pa = da.0 * t_mid.0 + da.1 * t_mid.1;
                    let pb = db.0 * t_mid.0 + db.1 * t_mid.1;
                    let ra = da.0 * v_mid.0 + da.1 * v_mid.1;
                    let rb = db.0 * v_mid.0 + db.1 * v_mid.1;
                    pa.total_cmp(&pb)
                        .then_with(|| ra.total_cmp(&rb))
                        .then_with(|| ca.child_group_idx.cmp(&cb.child_group_idx))
                });
            } else if is_collinear {
                // Reflex wedge (> 180 degrees) with collinear 1D targets: project onto t_mid
                // (falling back to v_mid if orthogonal to line_axis).
                let line_axis = if span_y >= span_x {
                    (0.0, 1.0)
                } else {
                    (1.0, 0.0)
                };
                let proj_axis = if (line_axis.0 * t_mid.0 + line_axis.1 * t_mid.1).abs() > 1e-6 {
                    t_mid
                } else {
                    v_mid
                };
                order.sort_by(|&ia, &ib| {
                    let (Some(ca), Some(cb)) = (children.get(ia), children.get(ib)) else {
                        return ia.cmp(&ib);
                    };
                    let (txa, tya) = (ca.target_bbox.center_x(), ca.target_bbox.center_y());
                    let (txb, tyb) = (cb.target_bbox.center_x(), cb.target_bbox.center_y());
                    let pa = (txa - center.0) * proj_axis.0 + (tya - center.1) * proj_axis.1;
                    let pb = (txb - center.0) * proj_axis.0 + (tyb - center.1) * proj_axis.1;
                    pa.total_cmp(&pb)
                        .then_with(|| tya.total_cmp(&tyb))
                        .then_with(|| txa.total_cmp(&txb))
                        .then_with(|| ca.child_group_idx.cmp(&cb.child_group_idx))
                });
            } else {
                // Reflex wedge with genuine 2D targets: clockwise diamond angle from v_start.
                order.sort_by(|&ia, &ib| {
                    let (Some(ca), Some(cb)) = (children.get(ia), children.get(ib)) else {
                        return ia.cmp(&ib);
                    };
                    let (txa, tya) = (ca.target_bbox.center_x(), ca.target_bbox.center_y());
                    let (txb, tyb) = (cb.target_bbox.center_x(), cb.target_bbox.center_y());
                    let ang_a = diamond_angle_cw(txa - ref_x, tya - ref_y, v_start);
                    let ang_b = diamond_angle_cw(txb - ref_x, tyb - ref_y, v_start);
                    ang_a
                        .total_cmp(&ang_b)
                        .then_with(|| tya.total_cmp(&tyb))
                        .then_with(|| txa.total_cmp(&txb))
                        .then_with(|| ca.child_group_idx.cmp(&cb.child_group_idx))
                });
            }
        }
        ContourOrderGeometry::Full360 => {
            if is_collinear {
                let vertical = span_y >= span_x;
                order.sort_by(|&ia, &ib| {
                    let (Some(ca), Some(cb)) = (children.get(ia), children.get(ib)) else {
                        return ia.cmp(&ib);
                    };
                    let (txa, tya) = (ca.target_bbox.center_x(), ca.target_bbox.center_y());
                    let (txb, tyb) = (cb.target_bbox.center_x(), cb.target_bbox.center_y());
                    if vertical {
                        tya.total_cmp(&tyb)
                            .then_with(|| txa.total_cmp(&txb))
                            .then_with(|| ca.child_group_idx.cmp(&cb.child_group_idx))
                    } else {
                        txa.total_cmp(&txb)
                            .then_with(|| tya.total_cmp(&tyb))
                            .then_with(|| ca.child_group_idx.cmp(&cb.child_group_idx))
                    }
                });
            } else {
                // Genuine 2D targets on 360-degree shapes: clockwise from 12 o'clock (0, -1).
                order.sort_by(|&ia, &ib| {
                    let (Some(ca), Some(cb)) = (children.get(ia), children.get(ib)) else {
                        return ia.cmp(&ib);
                    };
                    let (txa, tya) = (ca.target_bbox.center_x(), ca.target_bbox.center_y());
                    let (txb, tyb) = (cb.target_bbox.center_x(), cb.target_bbox.center_y());
                    let ang_a = diamond_angle_cw(txa - ref_x, tya - ref_y, (0.0, -1.0));
                    let ang_b = diamond_angle_cw(txb - ref_x, tyb - ref_y, (0.0, -1.0));
                    ang_a
                        .total_cmp(&ang_b)
                        .then_with(|| tya.total_cmp(&tyb))
                        .then_with(|| txa.total_cmp(&txb))
                        .then_with(|| ca.child_group_idx.cmp(&cb.child_group_idx))
                });
            }
        }
    }

    order
}

fn compute_area_intervals(ordered_areas: &[f64]) -> Vec<f64> {
    let n = ordered_areas.len();
    let mut cuts = Vec::with_capacity(n + 1);
    cuts.push(0.0);
    if n == 0 {
        return cuts;
    }

    let raw_sum: f64 = ordered_areas.iter().copied().sum();
    let shares: Vec<f64> = if raw_sum.is_finite()
        && raw_sum > 0.0
        && ordered_areas.iter().all(|a| a.is_finite() && *a >= 0.0)
    {
        let floor_share = MIN_CONTOUR_SLICE_SHARE.min(0.5 / (n as f64));
        let floored: Vec<f64> = ordered_areas
            .iter()
            .map(|&a| (a / raw_sum).max(floor_share))
            .collect();
        let floored_sum: f64 = floored.iter().copied().sum();
        if floored_sum.is_finite() && floored_sum > 0.0 {
            floored.into_iter().map(|s| s / floored_sum).collect()
        } else {
            vec![1.0 / (n as f64); n]
        }
    } else {
        vec![1.0 / (n as f64); n]
    };

    let mut acc = 0.0_f64;
    for (i, &s) in shares.iter().enumerate() {
        if i + 1 == n {
            cuts.push(1.0);
        } else {
            acc = (acc + s).clamp(0.0, 1.0);
            cuts.push(acc);
        }
    }
    cuts
}

fn finalize_contour_slice(
    child: &SampledSplitChild,
    start_points: Vec<(f64, f64)>,
    edge_flags: &[bool],
) -> Option<ContourSplitSlice> {
    if start_points.len() != CONTOUR_SAMPLE_COUNT || !has_non_degenerate_area(&start_points) {
        return None;
    }
    let edge_is_outer = bool_vec_to_contour_mask(edge_flags)?;
    let start_bbox = points_bbox(&start_points)?;
    let mut target_points = child.target_points.clone();
    align_closed_winding(&start_points, &mut target_points);
    let cyclic_shift = best_cyclic_shift(&start_points, &target_points);
    Some(ContourSplitSlice {
        child_group_idx: child.child_group_idx,
        start_points,
        edge_is_outer,
        target_points,
        cyclic_shift,
        start_bbox,
        target_bbox: child.target_bbox,
        fill_c: child.fill_c,
        stroke_c: child.stroke_c,
        op_c: child.op_c,
    })
}

fn slice_radial_wedge_parent(
    center: (f64, f64),
    outer_arc: &ParsedSubpath,
    outer_radials_on_ends: bool,
    children: &[SampledSplitChild],
    order: &[usize],
) -> Option<Vec<ContourSplitSlice>> {
    let n = order.len();
    let ordered_areas: Vec<f64> = order
        .iter()
        .filter_map(|&idx| children.get(idx).map(|c| c.area))
        .collect();
    if ordered_areas.len() != n {
        return None;
    }
    let cuts = compute_area_intervals(&ordered_areas);
    let mut outer_cuts = Vec::with_capacity(n + 1);
    for &u in &cuts {
        outer_cuts.push(subpath_point_at_frac(outer_arc, u)?);
    }

    let mut slices = Vec::with_capacity(n);
    for (i, &child_pos) in order.iter().enumerate() {
        let child = children.get(child_pos)?;
        let u0 = *cuts.get(i)?;
        let u1 = *cuts.get(i + 1)?;
        let cut_start = *outer_cuts.get(i)?;
        let cut_end = *outer_cuts.get(i + 1)?;
        if u1 <= u0 {
            return None;
        }
        let len_start = (cut_start.0 - center.0).hypot(cut_start.1 - center.1);
        let len_arc = (u1 - u0) * outer_arc.total_len;
        let len_end = (cut_end.0 - center.0).hypot(cut_end.1 - center.1);
        let counts = hamilton_apportion(&[len_start, len_arc, len_end], CONTOUR_SAMPLE_COUNT)?;
        let [n0, n1, n2] = counts.as_slice() else {
            return None;
        };

        let mut pts = Vec::with_capacity(CONTOUR_SAMPLE_COUNT);
        let mut flags = Vec::with_capacity(CONTOUR_SAMPLE_COUNT);

        // Edge 0: center -> cut_start
        let start_outer = outer_radials_on_ends && i == 0;
        let n0_f = *n0 as f64;
        for k in 0..*n0 {
            pts.push(lerp2(center, cut_start, (k as f64) / n0_f));
            flags.push(start_outer);
        }

        // Edge 1: outer_arc[u0..u1]
        let arc_pts = sample_subpath_range_uniform(outer_arc, u0, u1, *n1);
        if arc_pts.len() != n1 + 1 {
            return None;
        }
        for &pt in arc_pts.get(..*n1)? {
            pts.push(pt);
            flags.push(true);
        }

        // Edge 2: cut_end -> center
        let end_outer = outer_radials_on_ends && i + 1 == n;
        let n2_f = *n2 as f64;
        for k in 0..*n2 {
            pts.push(lerp2(cut_end, center, (k as f64) / n2_f));
            flags.push(end_outer);
        }

        slices.push(finalize_contour_slice(child, pts, &flags)?);
    }

    slices.sort_by_key(|s| s.child_group_idx);
    Some(slices)
}

fn slice_annular_wedge_parent(
    outer_arc: &ParsedSubpath,
    inner_arc: &ParsedSubpath,
    outer_radials_on_ends: bool,
    children: &[SampledSplitChild],
    order: &[usize],
) -> Option<Vec<ContourSplitSlice>> {
    let n = order.len();
    let ordered_areas: Vec<f64> = order
        .iter()
        .filter_map(|&idx| children.get(idx).map(|c| c.area))
        .collect();
    if ordered_areas.len() != n {
        return None;
    }
    let cuts = compute_area_intervals(&ordered_areas);
    let mut outer_cuts = Vec::with_capacity(n + 1);
    let mut inner_cuts = Vec::with_capacity(n + 1);
    for &u in &cuts {
        outer_cuts.push(subpath_point_at_frac(outer_arc, u)?);
        inner_cuts.push(subpath_point_at_frac(inner_arc, (1.0 - u).clamp(0.0, 1.0))?);
    }

    let mut slices = Vec::with_capacity(n);
    for (i, &child_pos) in order.iter().enumerate() {
        let child = children.get(child_pos)?;
        let u0 = *cuts.get(i)?;
        let u1 = *cuts.get(i + 1)?;
        let v0 = (1.0 - u1).clamp(0.0, 1.0);
        let v1 = (1.0 - u0).clamp(0.0, 1.0);
        if u1 <= u0 || v1 <= v0 {
            return None;
        }
        let o_start = *outer_cuts.get(i)?;
        let o_end = *outer_cuts.get(i + 1)?;
        let i_start = *inner_cuts.get(i)?;
        let i_end = *inner_cuts.get(i + 1)?;

        let len_outer_arc = (u1 - u0) * outer_arc.total_len;
        let len_end_radial = (i_end.0 - o_end.0).hypot(i_end.1 - o_end.1);
        let len_inner_arc = (v1 - v0) * inner_arc.total_len;
        let len_start_radial = (o_start.0 - i_start.0).hypot(o_start.1 - i_start.1);

        let counts = hamilton_apportion(
            &[
                len_outer_arc,
                len_end_radial,
                len_inner_arc,
                len_start_radial,
            ],
            CONTOUR_SAMPLE_COUNT,
        )?;
        let [n0, n1, n2, n3] = counts.as_slice() else {
            return None;
        };

        let mut pts = Vec::with_capacity(CONTOUR_SAMPLE_COUNT);
        let mut flags = Vec::with_capacity(CONTOUR_SAMPLE_COUNT);

        // Edge 0: outer_arc[u0..u1] (CW)
        let o_pts = sample_subpath_range_uniform(outer_arc, u0, u1, *n0);
        if o_pts.len() != n0 + 1 {
            return None;
        }
        for &pt in o_pts.get(..*n0)? {
            pts.push(pt);
            flags.push(true);
        }

        // Edge 1: o_end -> i_end (end radial cut)
        let end_outer = outer_radials_on_ends && i + 1 == n;
        let n1_f = *n1 as f64;
        for k in 0..*n1 {
            pts.push(lerp2(o_end, i_end, (k as f64) / n1_f));
            flags.push(end_outer);
        }

        // Edge 2: inner_arc[1-u1..1-u0] (CCW from i_end -> i_start)
        let i_pts = sample_subpath_range_uniform(inner_arc, v0, v1, *n2);
        if i_pts.len() != n2 + 1 {
            return None;
        }
        for &pt in i_pts.get(..*n2)? {
            pts.push(pt);
            flags.push(true);
        }

        // Edge 3: i_start -> o_start (start radial cut)
        let start_outer = outer_radials_on_ends && i == 0;
        let n3_f = *n3 as f64;
        for k in 0..*n3 {
            pts.push(lerp2(i_start, o_start, (k as f64) / n3_f));
            flags.push(start_outer);
        }

        slices.push(finalize_contour_slice(child, pts, &flags)?);
    }

    slices.sort_by_key(|s| s.child_group_idx);
    Some(slices)
}

fn eval_closed_polygon_at_s(
    perimeter_pts: &[(f64, f64)],
    cum_s: &[f64],
    total_p: f64,
    s: f64,
) -> Option<(f64, f64)> {
    let k = perimeter_pts.len();
    if k < 3 || cum_s.len() != k + 1 || !s.is_finite() {
        return None;
    }
    let first = *perimeter_pts.first()?;
    if s <= 0.0 || s >= total_p {
        return Some(first);
    }
    for e in 0..k {
        let s0 = *cum_s.get(e)?;
        let s1 = *cum_s.get(e + 1)?;
        if s <= s1 || e + 1 == k {
            let a = *perimeter_pts.get(e)?;
            let b = *perimeter_pts.get((e + 1) % k)?;
            let len = s1 - s0;
            let t = if len > 0.0 {
                ((s - s0) / len).clamp(0.0, 1.0)
            } else {
                0.0
            };
            return Some(lerp2(a, b, t));
        }
    }
    Some(first)
}

fn slice_star_polygon_parent(
    center: (f64, f64),
    perimeter_pts: &[(f64, f64)],
    children: &[SampledSplitChild],
    order: &[usize],
) -> Option<Vec<ContourSplitSlice>> {
    let n = order.len();
    let k = perimeter_pts.len();
    if k < 3 {
        return None;
    }
    let mut cum_s = Vec::with_capacity(k + 1);
    cum_s.push(0.0);
    let mut total_p = 0.0_f64;
    for e in 0..k {
        let a = *perimeter_pts.get(e)?;
        let b = *perimeter_pts.get((e + 1) % k)?;
        let len = (b.0 - a.0).hypot(b.1 - a.1);
        if !len.is_finite() || len <= 0.0 {
            return None;
        }
        total_p += len;
        cum_s.push(total_p);
    }
    if !total_p.is_finite() || total_p <= 0.0 {
        return None;
    }

    let ordered_areas: Vec<f64> = order
        .iter()
        .filter_map(|&idx| children.get(idx).map(|c| c.area))
        .collect();
    if ordered_areas.len() != n {
        return None;
    }
    let cuts = compute_area_intervals(&ordered_areas);
    let mut cut_s = Vec::with_capacity(n + 1);
    let mut outer_cuts = Vec::with_capacity(n + 1);
    let first_pt = *perimeter_pts.first()?;
    for (idx, &u) in cuts.iter().enumerate() {
        let s = if idx == 0 {
            0.0
        } else if idx == n {
            total_p
        } else {
            (u * total_p).clamp(0.0, total_p)
        };
        cut_s.push(s);
        let pt = if idx == 0 || idx == n {
            first_pt
        } else {
            eval_closed_polygon_at_s(perimeter_pts, &cum_s, total_p, s)?
        };
        outer_cuts.push(pt);
    }

    let drop_eps = 1e-9 * total_p;
    let mut slices = Vec::with_capacity(n);
    for (i, &child_pos) in order.iter().enumerate() {
        let child = children.get(child_pos)?;
        let s0 = *cut_s.get(i)?;
        let s1 = *cut_s.get(i + 1)?;
        if s1 <= s0 {
            return None;
        }
        let p_start = *outer_cuts.get(i)?;
        let p_end = *outer_cuts.get(i + 1)?;

        // Collect outer sub-polyline vertices pinning intermediate polygon corners while
        // dropping tiny sub-edges <= 1e-9 * perimeter without breaking seam endpoints.
        let mut sub_verts: Vec<(f64, f64)> = Vec::new();
        sub_verts.push(p_start);
        for v in 1..k {
            let sv = *cum_s.get(v)?;
            if sv > s0 && sv < s1 {
                let pt = *perimeter_pts.get(v)?;
                let prev = *sub_verts.last()?;
                let d_prev = (pt.0 - prev.0).hypot(pt.1 - prev.1);
                let d_end = (p_end.0 - pt.0).hypot(p_end.1 - pt.1);
                if d_prev > drop_eps && d_end > drop_eps {
                    sub_verts.push(pt);
                }
            }
        }
        sub_verts.push(p_end);

        struct PolySubEdge {
            a: (f64, f64),
            b: (f64, f64),
            len: f64,
        }
        let mut sub_edges: Vec<PolySubEdge> = Vec::with_capacity(sub_verts.len().saturating_sub(1));
        let mut sub_total_len = 0.0_f64;
        for pair in sub_verts.windows(2) {
            let [a, b] = *pair else {
                continue;
            };
            let len = (b.0 - a.0).hypot(b.1 - a.1);
            if !len.is_finite() || len <= 0.0 {
                return None;
            }
            sub_edges.push(PolySubEdge { a, b, len });
            sub_total_len += len;
        }
        if sub_edges.is_empty() || !sub_total_len.is_finite() || sub_total_len <= 0.0 {
            return None;
        }

        let len_start = (p_start.0 - center.0).hypot(p_start.1 - center.1);
        let len_end = (p_end.0 - center.0).hypot(p_end.1 - center.1);
        let mut pts = Vec::with_capacity(CONTOUR_SAMPLE_COUNT);
        let mut flags = Vec::with_capacity(CONTOUR_SAMPLE_COUNT);

        if sub_edges.len() + 2 <= CONTOUR_SAMPLE_COUNT {
            // Exact corner-pinned fan sector (gives 0.0 area error on non-convex Plus).
            let mut lengths = Vec::with_capacity(sub_edges.len() + 2);
            lengths.push(len_start);
            for edge in &sub_edges {
                lengths.push(edge.len);
            }
            lengths.push(len_end);
            let counts = hamilton_apportion(&lengths, CONTOUR_SAMPLE_COUNT)?;
            let n0 = *counts.first()?;
            let n_last = *counts.last()?;
            let mid_counts = counts.get(1..counts.len().saturating_sub(1))?;

            let n0_f = n0 as f64;
            for step in 0..n0 {
                pts.push(lerp2(center, p_start, (step as f64) / n0_f));
                flags.push(false);
            }
            for (edge, &ne) in sub_edges.iter().zip(mid_counts.iter()) {
                let ne_f = ne as f64;
                for step in 0..ne {
                    pts.push(lerp2(edge.a, edge.b, (step as f64) / ne_f));
                    flags.push(true);
                }
            }
            let n_last_f = n_last as f64;
            for step in 0..n_last {
                pts.push(lerp2(p_end, center, (step as f64) / n_last_f));
                flags.push(false);
            }
        } else {
            // Fallback m = 3 when a polygon has > 62 vertices inside one slice.
            let counts =
                hamilton_apportion(&[len_start, sub_total_len, len_end], CONTOUR_SAMPLE_COUNT)?;
            let [n0, n1, n2] = counts.as_slice() else {
                return None;
            };
            let n0_f = *n0 as f64;
            for step in 0..*n0 {
                pts.push(lerp2(center, p_start, (step as f64) / n0_f));
                flags.push(false);
            }
            let n1_f = *n1 as f64;
            let mut edge_idx = 0_usize;
            let mut edge_acc = 0.0_f64;
            for step in 0..*n1 {
                if step == 0 {
                    pts.push(p_start);
                    flags.push(true);
                    continue;
                }
                let target_d = ((step as f64) / n1_f) * sub_total_len;
                while edge_idx + 1 < sub_edges.len() {
                    let Some(edge) = sub_edges.get(edge_idx) else {
                        break;
                    };
                    if target_d <= edge_acc + edge.len {
                        break;
                    }
                    edge_acc += edge.len;
                    edge_idx += 1;
                }
                let edge = sub_edges.get(edge_idx)?;
                let t = ((target_d - edge_acc) / edge.len).clamp(0.0, 1.0);
                pts.push(lerp2(edge.a, edge.b, t));
                flags.push(true);
            }
            let n2_f = *n2 as f64;
            for step in 0..*n2 {
                pts.push(lerp2(p_end, center, (step as f64) / n2_f));
                flags.push(false);
            }
        }

        slices.push(finalize_contour_slice(child, pts, &flags)?);
    }

    slices.sort_by_key(|s| s.child_group_idx);
    Some(slices)
}

fn slice_rect_parent_to_contours(
    parent_geom: RectGeom,
    children: &[SampledSplitChild],
    preferred: Option<CutAxis>,
) -> Option<Vec<ContourSplitSlice>> {
    let child_targets: Vec<(usize, RectF64)> = children
        .iter()
        .map(|c| (c.child_group_idx, c.target_bbox))
        .collect();
    let (rect_slices, _) = partition_rect(parent_geom.rect, &child_targets, preferred);
    if rect_slices.len() != children.len() {
        return None;
    }

    let mut child_by_idx: IndexMap<usize, &SampledSplitChild> = IndexMap::new();
    for c in children {
        child_by_idx.insert(c.child_group_idx, c);
    }

    let r_p = parent_geom.radius;
    let mut slices = Vec::with_capacity(rect_slices.len());
    for rs in &rect_slices {
        let child = *child_by_idx.get(&rs.child_group_idx)?;
        let radii = [
            if rs.outer.top && rs.outer.left {
                r_p
            } else {
                0.0
            },
            if rs.outer.top && rs.outer.right {
                r_p
            } else {
                0.0
            },
            if rs.outer.bottom && rs.outer.right {
                r_p
            } else {
                0.0
            },
            if rs.outer.bottom && rs.outer.left {
                r_p
            } else {
                0.0
            },
        ];
        let outer_mask = [
            rs.outer.top,
            rs.outer.top && rs.outer.right,
            rs.outer.right,
            rs.outer.right && rs.outer.bottom,
            rs.outer.bottom,
            rs.outer.bottom && rs.outer.left,
            rs.outer.left,
            rs.outer.left && rs.outer.top,
        ];
        let (start_points, edge_flags) = sample_per_corner_rounded_rect_contour(
            [
                rs.start_rect.x0,
                rs.start_rect.y0,
                rs.start_rect.x1,
                rs.start_rect.y1,
            ],
            radii,
            outer_mask,
            CONTOUR_SAMPLE_COUNT,
        )?;
        let mut slice = finalize_contour_slice(child, start_points, &edge_flags)?;
        slice.start_bbox = rs.start_rect;
        slices.push(slice);
    }
    slices.sort_by_key(|s| s.child_group_idx);
    Some(slices)
}

fn slice_parent_into_contours(
    parent: &ParsedSplitParent,
    children: &[SampledSplitChild],
    preferred: Option<CutAxis>,
) -> Option<Vec<ContourSplitSlice>> {
    match parent {
        ParsedSplitParent::Rect(rg) => slice_rect_parent_to_contours(*rg, children, preferred),
        ParsedSplitParent::PieWedge {
            center,
            outer_arc,
            v_start,
            v_mid,
            ..
        } => {
            let order = order_contour_children(
                children,
                ContourOrderGeometry::PolarWedge {
                    center: *center,
                    v_start: *v_start,
                    v_mid: *v_mid,
                },
            );
            slice_radial_wedge_parent(*center, outer_arc, true, children, &order)
        }
        ParsedSplitParent::DonutWedge {
            center,
            outer_arc,
            inner_arc,
            v_start,
            v_mid,
            ..
        } => {
            let order = order_contour_children(
                children,
                ContourOrderGeometry::PolarWedge {
                    center: *center,
                    v_start: *v_start,
                    v_mid: *v_mid,
                },
            );
            slice_annular_wedge_parent(outer_arc, inner_arc, true, children, &order)
        }
        ParsedSplitParent::Circle {
            center, outer_loop, ..
        } => {
            let order = order_contour_children(children, ContourOrderGeometry::Full360);
            slice_radial_wedge_parent(*center, outer_loop, false, children, &order)
        }
        ParsedSplitParent::HollowDonutRing {
            outer_loop,
            inner_loop,
            ..
        } => {
            let order = order_contour_children(children, ContourOrderGeometry::Full360);
            slice_annular_wedge_parent(outer_loop, inner_loop, false, children, &order)
        }
        ParsedSplitParent::StarPolygon {
            center,
            perimeter_pts,
            ..
        } => {
            let order = order_contour_children(children, ContourOrderGeometry::Full360);
            slice_star_polygon_parent(*center, perimeter_pts, children, &order)
        }
    }
}

// ============================================================================
// Pass 2 split/merge planner (Axis 1 primary + disjoint Axis 2 fallback)
// ============================================================================

struct AxisMatchInputs<'a> {
    direction: SplitDirection,
    axis_mode: SplitAxisMode,
    spec_many: &'a ChartRenderSpec,
    ext_one: &'a ExtractedChartScene<'a>,
    ext_many: &'a ExtractedChartScene<'a>,
    matched_one: &'a IndexSet<usize>,
    matched_many: &'a IndexSet<usize>,
    ambiguous_keys: &'a IndexSet<String>,
}

fn collect_axis_groups(
    inputs: &AxisMatchInputs<'_>,
    claimed_one: &mut IndexSet<usize>,
    claimed_many: &mut IndexSet<usize>,
) -> Vec<SplitMergeGroup> {
    let mut children_by_key: IndexMap<&str, Vec<usize>> = IndexMap::new();
    for (child_idx, child_grp) in inputs.ext_many.groups.iter().enumerate() {
        if inputs.matched_many.contains(&child_idx)
            || claimed_many.contains(&child_idx)
            || child_grp.norm_part != NormalizedChartPart::PrimaryBody
            || child_grp.opacity <= 0.0
        {
            continue;
        }
        let key_opt = match inputs.axis_mode {
            SplitAxisMode::Axis1ParentGroup => {
                parent_group_key(inputs.spec_many, &child_grp.target, inputs.ambiguous_keys)
            }
            SplitAxisMode::Axis2SeriesExpansion => {
                axis2_series_key(inputs.spec_many, &child_grp.target, inputs.ambiguous_keys)
            }
        };
        if let Some(k) = key_opt {
            children_by_key.entry(k).or_default().push(child_idx);
        }
    }

    if children_by_key.is_empty() {
        return Vec::new();
    }

    let preferred = preferred_cut_axis(inputs.spec_many, inputs.axis_mode);
    let mut groups = Vec::new();

    for (parent_idx, parent_grp) in inputs.ext_one.groups.iter().enumerate() {
        if inputs.matched_one.contains(&parent_idx)
            || claimed_one.contains(&parent_idx)
            || parent_grp.opacity <= 0.0
        {
            continue;
        }
        let Some(k) = single_item_primary_key(parent_grp) else {
            continue;
        };
        let Some(child_indices) = children_by_key.get(k) else {
            continue;
        };
        if child_indices.is_empty() {
            continue;
        }

        // Spec 8 fast path: when parent and every visible child are Rects, keep SplitGeometryPlan::Rect untouched.
        if let Some(parent_geom) = single_rect_prim(parent_grp) {
            let mut child_targets: Vec<(usize, RectF64)> = Vec::with_capacity(child_indices.len());
            let mut all_rects = true;
            for &child_idx in child_indices {
                if let Some(child_grp) = inputs.ext_many.groups.get(child_idx)
                    && let Some(child_geom) = single_rect_prim(child_grp)
                {
                    child_targets.push((child_idx, child_geom.rect));
                } else {
                    all_rects = false;
                    break;
                }
            }
            if all_rects && !child_targets.is_empty() {
                let (slices, all_guillotine) =
                    partition_rect(parent_geom.rect, &child_targets, preferred);
                claimed_one.insert(parent_idx);
                for &child_idx in child_indices {
                    claimed_many.insert(child_idx);
                }
                groups.push(SplitMergeGroup {
                    direction: inputs.direction,
                    axis_mode: inputs.axis_mode,
                    parent_group_idx: parent_idx,
                    geometry: SplitGeometryPlan::Rect {
                        parent_rect: parent_geom.rect,
                        slices,
                        all_guillotine,
                    },
                });
                continue;
            }
        }

        // Spec 9 all-or-nothing closed-shape gate across parsed parent + every visible child.
        let Some(parsed_parent) = parse_split_parent(parent_grp) else {
            continue;
        };
        let mut sampled_children: Vec<SampledSplitChild> = Vec::with_capacity(child_indices.len());
        let mut all_closed = true;
        for &child_idx in child_indices {
            if let Some(child_grp) = inputs.ext_many.groups.get(child_idx)
                && let Some(sampled) = sample_split_child(child_idx, child_grp)
            {
                sampled_children.push(sampled);
            } else {
                all_closed = false;
                break;
            }
        }
        if !all_closed || sampled_children.is_empty() {
            continue;
        }

        let parent_bbox = parsed_parent.parent_bbox();
        let geometry = if let [only_child] = sampled_children.as_slice() {
            SplitGeometryPlan::SingleContourFallback {
                parent_bbox,
                child_group_idx: only_child.child_group_idx,
                target_bbox: only_child.target_bbox,
            }
        } else {
            let Some(slices) =
                slice_parent_into_contours(&parsed_parent, &sampled_children, preferred)
            else {
                continue;
            };
            let targets_pairwise_disjoint = children_are_pairwise_disjoint(&sampled_children);
            let (raw_fill, raw_stroke) = parsed_parent.surface();
            SplitGeometryPlan::Contour {
                parent_bbox,
                parent_fill: raw_fill.filter(|c| c.a > 0),
                parent_stroke: raw_stroke.filter(|s| s.color.a > 0 && s.width.is_positive()),
                slices,
                targets_pairwise_disjoint,
            }
        };

        claimed_one.insert(parent_idx);
        for &child_idx in child_indices {
            claimed_many.insert(child_idx);
        }
        groups.push(SplitMergeGroup {
            direction: inputs.direction,
            axis_mode: inputs.axis_mode,
            parent_group_idx: parent_idx,
            geometry,
        });
    }

    groups
}

fn index_leaders_and_single_labels<'a>(
    scene: &'a ExtractedChartScene<'a>,
) -> (IndexSet<&'a ChartTarget>, IndexMap<&'a ChartTarget, usize>) {
    let mut leaders: IndexSet<&'a ChartTarget> = IndexSet::new();
    let mut single_labels: IndexMap<&'a ChartTarget, usize> = IndexMap::new();
    for (idx, grp) in scene.groups.iter().enumerate() {
        match grp.norm_part {
            NormalizedChartPart::Leader => {
                leaders.insert(&grp.target);
            }
            NormalizedChartPart::Label => {
                if grp.label_blocks.len() == 1 {
                    single_labels.entry(&grp.target).or_insert(idx);
                }
            }
            NormalizedChartPart::PrimaryBody
            | NormalizedChartPart::LollipopStem
            | NormalizedChartPart::Stroke
            | NormalizedChartPart::Connector
            | NormalizedChartPart::Marker
            | NormalizedChartPart::Arrowhead
            | NormalizedChartPart::Backdrop => {}
        }
    }
    (leaders, single_labels)
}

/// Runs Pass 2 rectangular split/merge planning after Pass 1 1:1 matching.
pub(super) fn plan_chart_split_merge(
    spec_a: &ChartRenderSpec,
    spec_b: &ChartRenderSpec,
    ext_a: &ExtractedChartScene<'_>,
    ext_b: &ExtractedChartScene<'_>,
    matched_a: &IndexSet<usize>,
    matched_b: &IndexSet<usize>,
) -> SplitMergePlan {
    let direction = match (chart_level_role(spec_a), chart_level_role(spec_b)) {
        (ChartLevelRole::OneLevel, ChartLevelRole::TwoLevel) => SplitDirection::Split,
        (ChartLevelRole::TwoLevel, ChartLevelRole::OneLevel) => SplitDirection::Merge,
        (ChartLevelRole::OneLevel, ChartLevelRole::OneLevel)
        | (ChartLevelRole::TwoLevel, ChartLevelRole::TwoLevel)
        | (ChartLevelRole::NonSplit, ChartLevelRole::OneLevel)
        | (ChartLevelRole::NonSplit, ChartLevelRole::TwoLevel)
        | (ChartLevelRole::NonSplit, ChartLevelRole::NonSplit)
        | (ChartLevelRole::OneLevel, ChartLevelRole::NonSplit)
        | (ChartLevelRole::TwoLevel, ChartLevelRole::NonSplit) => return SplitMergePlan::empty(),
    };

    let (spec_many, ext_one, ext_many, matched_one, matched_many) = match direction {
        SplitDirection::Split => (spec_b, ext_a, ext_b, matched_a, matched_b),
        SplitDirection::Merge => (spec_a, ext_b, ext_a, matched_b, matched_a),
    };

    let mut claimed_one: IndexSet<usize> = IndexSet::new();
    let mut claimed_many: IndexSet<usize> = IndexSet::new();

    // Pass 2a-1: Primary Axis 1 (parent category / treemap group / multi-series XY series).
    let ambiguous_parents = collect_ambiguous_parent_keys(spec_many);
    let mut groups = collect_axis_groups(
        &AxisMatchInputs {
            direction,
            axis_mode: SplitAxisMode::Axis1ParentGroup,
            spec_many,
            ext_one,
            ext_many,
            matched_one,
            matched_many,
            ambiguous_keys: &ambiguous_parents,
        },
        &mut claimed_one,
        &mut claimed_many,
    );

    // Pass 2a-2: Disjoint chart-level Axis 2 fallback strictly when Axis 1 yielded zero groups.
    if groups.is_empty() {
        let ambiguous_axis2 = collect_ambiguous_axis2_keys(spec_many);
        groups = collect_axis_groups(
            &AxisMatchInputs {
                direction,
                axis_mode: SplitAxisMode::Axis2SeriesExpansion,
                spec_many,
                ext_one,
                ext_many,
                matched_one,
                matched_many,
                ambiguous_keys: &ambiguous_axis2,
            },
            &mut claimed_one,
            &mut claimed_many,
        );
    }

    if groups.is_empty() {
        return SplitMergePlan::empty();
    }

    let (leaders_one, single_labels_one) = index_leaders_and_single_labels(ext_one);
    let (leaders_many, single_labels_many) = index_leaders_and_single_labels(ext_many);

    let mut treemap_cards: Vec<SplitTreemapCard> = Vec::new();
    let mut matched_companion_labels: Vec<(usize, usize)> = Vec::new();
    let mut matched_companion_backdrops: Vec<(usize, usize)> = Vec::new();
    let mut tracked_child_many: IndexMap<ChartTarget, TrackedChildRect> = IndexMap::new();
    let mut tracked_parent_one: IndexMap<ChartTarget, TrackedParentLabel> = IndexMap::new();

    let to_ab_pair = |idx_one: usize, idx_many: usize| -> (usize, usize) {
        match direction {
            SplitDirection::Split => (idx_one, idx_many),
            SplitDirection::Merge => (idx_many, idx_one),
        }
    };

    // Pass 2b: Axis 1 companions (`StackCategory`/`TreemapGroup` labels & backdrops,
    // `TreemapGroup` card gliding) + tracked unmatched child & parent labels/backdrops.
    for group in &groups {
        let Some(parent_grp) = ext_one.groups.get(group.parent_group_idx) else {
            continue;
        };
        let parent_radius = single_rect_prim(parent_grp).map_or(0.0, |g| g.radius);
        let mut children_union: Option<RectF64> = None;
        let parent_rect = match &group.geometry {
            SplitGeometryPlan::Rect {
                parent_rect,
                slices,
                ..
            } => {
                for slice in slices {
                    children_union = Some(match children_union {
                        Some(acc) => acc.union(slice.target_rect),
                        None => slice.target_rect,
                    });
                    if let Some(child_grp) = ext_many.groups.get(slice.child_group_idx) {
                        tracked_child_many.insert(
                            child_grp.target.clone(),
                            TrackedChildRect {
                                direction,
                                start_rect: slice.start_rect,
                                target_rect: slice.target_rect,
                                has_leader: leaders_many.contains(&child_grp.target),
                                paired_label_group_idx: single_labels_many
                                    .get(&child_grp.target)
                                    .copied(),
                            },
                        );
                    }
                }
                *parent_rect
            }
            SplitGeometryPlan::Contour {
                parent_bbox,
                slices,
                ..
            } => {
                for slice in slices {
                    children_union = Some(match children_union {
                        Some(acc) => acc.union(slice.target_bbox),
                        None => slice.target_bbox,
                    });
                    if let Some(child_grp) = ext_many.groups.get(slice.child_group_idx) {
                        tracked_child_many.insert(
                            child_grp.target.clone(),
                            TrackedChildRect {
                                direction,
                                start_rect: slice.start_bbox,
                                target_rect: slice.target_bbox,
                                has_leader: leaders_many.contains(&child_grp.target),
                                paired_label_group_idx: single_labels_many
                                    .get(&child_grp.target)
                                    .copied(),
                            },
                        );
                    }
                }
                *parent_bbox
            }
            SplitGeometryPlan::SingleContourFallback {
                parent_bbox,
                child_group_idx,
                target_bbox,
            } => {
                children_union = Some(*target_bbox);
                if let Some(child_grp) = ext_many.groups.get(*child_group_idx) {
                    tracked_child_many.insert(
                        child_grp.target.clone(),
                        TrackedChildRect {
                            direction,
                            start_rect: *parent_bbox,
                            target_rect: *target_bbox,
                            has_leader: leaders_many.contains(&child_grp.target),
                            paired_label_group_idx: single_labels_many
                                .get(&child_grp.target)
                                .copied(),
                        },
                    );
                }
                *parent_bbox
            }
        };

        let mut parent_label_companion_paired = false;
        match group.axis_mode {
            SplitAxisMode::Axis1ParentGroup => {
                if let Some(k) = single_item_primary_key(parent_grp) {
                    // 1. Companion `(SingleItem(k), Label) <-> (StackCategory(k) | TreemapGroup(k), Label)`.
                    let lbl_one_key = (
                        SemanticChartKey::SingleItem(k.to_owned()),
                        NormalizedChartPart::Label,
                    );
                    let stack_lbl_key = (
                        SemanticChartKey::StackCategory(k.to_owned()),
                        NormalizedChartPart::Label,
                    );
                    let tm_lbl_key = (
                        SemanticChartKey::TreemapGroup(k.to_owned()),
                        NormalizedChartPart::Label,
                    );
                    if let Some(&lbl_one_idx) = ext_one.matchable_index.get(&lbl_one_key)
                        && !matched_one.contains(&lbl_one_idx)
                        && !claimed_one.contains(&lbl_one_idx)
                        && let Some(&lbl_many_idx) = ext_many
                            .matchable_index
                            .get(&stack_lbl_key)
                            .or_else(|| ext_many.matchable_index.get(&tm_lbl_key))
                        && !matched_many.contains(&lbl_many_idx)
                        && !claimed_many.contains(&lbl_many_idx)
                    {
                        claimed_one.insert(lbl_one_idx);
                        claimed_many.insert(lbl_many_idx);
                        matched_companion_labels.push(to_ab_pair(lbl_one_idx, lbl_many_idx));
                        parent_label_companion_paired = true;

                        // 2. Companion Backdrop when BOTH sides carry an unmatched unclaimed
                        //    `Backdrop` (e.g. `lineOverlay` total/value pill).
                        let bd_one_key = (
                            SemanticChartKey::SingleItem(k.to_owned()),
                            NormalizedChartPart::Backdrop,
                        );
                        let stack_bd_key = (
                            SemanticChartKey::StackCategory(k.to_owned()),
                            NormalizedChartPart::Backdrop,
                        );
                        let tm_bd_key = (
                            SemanticChartKey::TreemapGroup(k.to_owned()),
                            NormalizedChartPart::Backdrop,
                        );
                        if let Some(&bd_one_idx) = ext_one.matchable_index.get(&bd_one_key)
                            && !matched_one.contains(&bd_one_idx)
                            && !claimed_one.contains(&bd_one_idx)
                            && let Some(&bd_many_idx) = ext_many
                                .matchable_index
                                .get(&stack_bd_key)
                                .or_else(|| ext_many.matchable_index.get(&tm_bd_key))
                            && !matched_many.contains(&bd_many_idx)
                            && !claimed_many.contains(&bd_many_idx)
                        {
                            claimed_one.insert(bd_one_idx);
                            claimed_many.insert(bd_many_idx);
                            matched_companion_backdrops.push(to_ab_pair(bd_one_idx, bd_many_idx));
                        }
                    }

                    // 3. Companion `TreemapGroup(k)` card (`Squarified` mode).
                    let card_key = (
                        SemanticChartKey::TreemapGroup(k.to_owned()),
                        NormalizedChartPart::PrimaryBody,
                    );
                    if let Some(&card_idx) = ext_many.matchable_index.get(&card_key)
                        && !matched_many.contains(&card_idx)
                        && !claimed_many.contains(&card_idx)
                        && let Some(card_grp) = ext_many.groups.get(card_idx)
                        && let Some(card_geom) = single_rect_prim(card_grp)
                    {
                        claimed_many.insert(card_idx);
                        treemap_cards.push(SplitTreemapCard {
                            direction,
                            parent_group_idx: group.parent_group_idx,
                            card_group_idx: card_idx,
                            parent_rect,
                            parent_radius,
                            card_rect: card_geom.rect,
                        });
                    }
                }
            }
            SplitAxisMode::Axis2SeriesExpansion => {}
        }

        if !parent_label_companion_paired && let Some(children_union_rect) = children_union {
            tracked_parent_one.insert(
                parent_grp.target.clone(),
                TrackedParentLabel {
                    direction,
                    parent_rect,
                    children_union_rect,
                    has_leader: leaders_one.contains(&parent_grp.target),
                    paired_label_group_idx: single_labels_one.get(&parent_grp.target).copied(),
                },
            );
        }
    }

    let (
        claimed_a,
        claimed_b,
        tracked_child_a,
        tracked_child_b,
        tracked_parent_a,
        tracked_parent_b,
    ) = match direction {
        SplitDirection::Split => (
            claimed_one,
            claimed_many,
            IndexMap::new(),
            tracked_child_many,
            tracked_parent_one,
            IndexMap::new(),
        ),
        SplitDirection::Merge => (
            claimed_many,
            claimed_one,
            tracked_child_many,
            IndexMap::new(),
            IndexMap::new(),
            tracked_parent_one,
        ),
    };

    SplitMergePlan {
        groups,
        treemap_cards,
        matched_companion_labels,
        matched_companion_backdrops,
        claimed_a,
        claimed_b,
        tracked_child_a,
        tracked_child_b,
        tracked_parent_a,
        tracked_parent_b,
    }
}

// ============================================================================
// Per-corner rounded rect paths & cyclic-run masked border path builders
// ============================================================================

fn clamp_per_corner_radii(w: f64, h: f64, radii: [f64; 4]) -> [f32; 4] {
    clamp_per_corner_radii_f64(w, h, radii).map(|v| v as f32)
}

/// Builds a closed per-corner rounded rectangle path `[tl, tr, br, bl]` with CSS/Skia proportional
/// adjacent-corner clamping, using exact `x0`/`y0`/`x1`/`y1` `f32` coordinates so touching slices
/// share bit-identical seam edges.
pub(super) fn per_corner_rounded_rect_path(rect: RectF64, radii: [f64; 4]) -> Option<Path> {
    let x0 = rect.x0 as f32;
    let y0 = rect.y0 as f32;
    let x1 = rect.x1 as f32;
    let y1 = rect.y1 as f32;
    let w = x1 - x0;
    let h = y1 - y0;
    if !x0.is_finite()
        || !y0.is_finite()
        || !x1.is_finite()
        || !y1.is_finite()
        || !w.is_finite()
        || !h.is_finite()
        || w <= 0.0
        || h <= 0.0
    {
        return None;
    }

    let [rtl, rtr, rbr, rbl] = clamp_per_corner_radii(f64::from(w), f64::from(h), radii);
    let mut pb = PathBuilder::new();
    if rtl == 0.0 && rtr == 0.0 && rbr == 0.0 && rbl == 0.0 {
        let sk_rect = SkiaRect::from_ltrb(x0, y0, x1, y1)?;
        pb.push_rect(sk_rect);
        return pb.finish();
    }

    pb.move_to(x0 + rtl, y0);
    if x1 - rtr > x0 + rtl {
        pb.line_to(x1 - rtr, y0);
    }
    if rtr > 0.0 {
        let k = rtr * KAPPA;
        pb.cubic_to(x1 - rtr + k, y0, x1, y0 + rtr - k, x1, y0 + rtr);
    }
    if y1 - rbr > y0 + rtr {
        pb.line_to(x1, y1 - rbr);
    }
    if rbr > 0.0 {
        let k = rbr * KAPPA;
        pb.cubic_to(x1, y1 - rbr + k, x1 - rbr + k, y1, x1 - rbr, y1);
    }
    if x1 - rbr > x0 + rbl {
        pb.line_to(x0 + rbl, y1);
    }
    if rbl > 0.0 {
        let k = rbl * KAPPA;
        pb.cubic_to(x0 + rbl - k, y1, x0, y1 - rbl + k, x0, y1 - rbl);
    }
    if y1 - rbl > y0 + rtl {
        pb.line_to(x0, y0 + rtl);
    }
    if rtl > 0.0 {
        let k = rtl * KAPPA;
        pb.cubic_to(x0, y0 + rtl - k, x0 + rtl - k, y0, x0 + rtl, y0);
    }
    pb.close();
    pb.finish()
}

/// Builds either the `outer_path` (`select_outer == true`) or its exact perimeter complement
/// `inner_path` (`select_outer == false`), merging consecutive active edges/corners in cyclic order
/// `[Top, TR, Right, BR, Bottom, BL, Left, TL]` into continuous open subpaths for crisp miter joins.
pub(super) fn build_masked_rect_border_path(
    rect: RectF64,
    radii: [f64; 4],
    outer: OuterEdges,
    select_outer: bool,
) -> Option<Path> {
    let outer_mask = [
        outer.top,
        outer.top && outer.right,
        outer.right,
        outer.right && outer.bottom,
        outer.bottom,
        outer.bottom && outer.left,
        outer.left,
        outer.left && outer.top,
    ];
    let active = if select_outer {
        outer_mask
    } else {
        outer_mask.map(|flag| !flag)
    };

    if active.iter().all(|&flag| flag) {
        return per_corner_rounded_rect_path(rect, radii);
    }
    if active.iter().all(|&flag| !flag) {
        return None;
    }

    let x0 = rect.x0 as f32;
    let y0 = rect.y0 as f32;
    let x1 = rect.x1 as f32;
    let y1 = rect.y1 as f32;
    let w = x1 - x0;
    let h = y1 - y0;
    if !x0.is_finite()
        || !y0.is_finite()
        || !x1.is_finite()
        || !y1.is_finite()
        || !w.is_finite()
        || !h.is_finite()
        || w <= 0.0
        || h <= 0.0
    {
        return None;
    }
    let [rtl, rtr, rbr, rbl] = clamp_per_corner_radii(f64::from(w), f64::from(h), radii);

    let gap_idx = active.iter().position(|&flag| !flag)?;
    let mut pb = PathBuilder::new();
    let mut run_started = false;
    let mut any_emitted = false;

    for step in 1..=8 {
        let piece_idx = (gap_idx + step) % 8;
        if active.get(piece_idx) != Some(&true) {
            run_started = false;
            continue;
        }
        match piece_idx {
            0 => {
                // Top edge
                if x1 - rtr > x0 + rtl {
                    if !run_started {
                        pb.move_to(x0 + rtl, y0);
                        run_started = true;
                    }
                    pb.line_to(x1 - rtr, y0);
                    any_emitted = true;
                }
            }
            1 => {
                // TR corner
                if rtr > 0.0 {
                    if !run_started {
                        pb.move_to(x1 - rtr, y0);
                        run_started = true;
                    }
                    let k = rtr * KAPPA;
                    pb.cubic_to(x1 - rtr + k, y0, x1, y0 + rtr - k, x1, y0 + rtr);
                    any_emitted = true;
                }
            }
            2 => {
                // Right edge
                if y1 - rbr > y0 + rtr {
                    if !run_started {
                        pb.move_to(x1, y0 + rtr);
                        run_started = true;
                    }
                    pb.line_to(x1, y1 - rbr);
                    any_emitted = true;
                }
            }
            3 => {
                // BR corner
                if rbr > 0.0 {
                    if !run_started {
                        pb.move_to(x1, y1 - rbr);
                        run_started = true;
                    }
                    let k = rbr * KAPPA;
                    pb.cubic_to(x1, y1 - rbr + k, x1 - rbr + k, y1, x1 - rbr, y1);
                    any_emitted = true;
                }
            }
            4 => {
                // Bottom edge
                if x1 - rbr > x0 + rbl {
                    if !run_started {
                        pb.move_to(x1 - rbr, y1);
                        run_started = true;
                    }
                    pb.line_to(x0 + rbl, y1);
                    any_emitted = true;
                }
            }
            5 => {
                // BL corner
                if rbl > 0.0 {
                    if !run_started {
                        pb.move_to(x0 + rbl, y1);
                        run_started = true;
                    }
                    let k = rbl * KAPPA;
                    pb.cubic_to(x0 + rbl - k, y1, x0, y1 - rbl + k, x0, y1 - rbl);
                    any_emitted = true;
                }
            }
            6 => {
                // Left edge
                if y1 - rbl > y0 + rtl {
                    if !run_started {
                        pb.move_to(x0, y1 - rbl);
                        run_started = true;
                    }
                    pb.line_to(x0, y0 + rtl);
                    any_emitted = true;
                }
            }
            _ => {
                // TL corner (7)
                if rtl > 0.0 {
                    if !run_started {
                        pb.move_to(x0, y0 + rtl);
                        run_started = true;
                    }
                    let k = rtl * KAPPA;
                    pb.cubic_to(x0, y0 + rtl - k, x0 + rtl - k, y0, x0 + rtl, y0);
                    any_emitted = true;
                }
            }
        }
    }

    if any_emitted { pb.finish() } else { None }
}

// ============================================================================
// Clip continuity, split/merge group & card painting, tracked labels/backdrops
// ============================================================================

fn union_xywh(a: [f32; 4], b: [f32; 4]) -> [f32; 4] {
    let x0 = a[0].min(b[0]);
    let y0 = a[1].min(b[1]);
    let x1 = (a[0] + a[2]).max(b[0] + b[2]);
    let y1 = (a[1] + a[3]).max(b[1] + b[3]);
    [x0, y0, (x1 - x0).max(0.0), (y1 - y0).max(0.0)]
}

fn children_clip_and_bbox(
    child_indices: &[usize],
    ext_many: &ExtractedChartScene<'_>,
    pre_many: &[Option<PreShapedChartText>],
) -> (Option<[f32; 4]>, Option<[f32; 4]>) {
    if child_indices.is_empty() {
        return (None, None);
    }
    let mut clip_union: Option<[f32; 4]> = None;
    let mut all_clipped = true;
    let mut bbox_union: Option<[f32; 4]> = None;

    for &idx in child_indices {
        let Some(grp) = ext_many.groups.get(idx) else {
            all_clipped = false;
            continue;
        };
        match grp.clip_rect {
            Some(cr) => {
                clip_union = Some(match clip_union {
                    Some(acc) => union_xywh(acc, cr),
                    None => cr,
                });
            }
            None => {
                all_clipped = false;
            }
        }
        if let Some(bb) = group_page_bbox(grp, pre_many, false) {
            bbox_union = Some(match bbox_union {
                Some(acc) => union_bbox(acc, bb),
                None => bb,
            });
        }
    }

    (if all_clipped { clip_union } else { None }, bbox_union)
}

/// Resolves `ClipRect` continuity for a split/merge group or companion treemap card in canonical
/// `(one, many, p_split)` order.
pub(super) fn resolve_split_merge_clip(
    parent_grp: &ChartGroup<'_>,
    child_indices: &[usize],
    ext_many: &ExtractedChartScene<'_>,
    pre_one: &[Option<PreShapedChartText>],
    pre_many: &[Option<PreShapedChartText>],
    viewport_bbox_one: [f32; 4],
    p_split: f64,
) -> ResolvedGroupClip {
    let clip_one = parent_grp.clip_rect;
    let (clip_many, children_bbox) = children_clip_and_bbox(child_indices, ext_many, pre_many);
    let viewport_bbox_many = ext_many.viewport_bbox;

    match (clip_one, clip_many) {
        (Some(r_one), Some(r_many)) => {
            let rect_p = lerp_rect_edges_f64(r_one, r_many, p_split);
            if rect_p[0].is_finite()
                && rect_p[1].is_finite()
                && rect_p[2].is_finite()
                && rect_p[3].is_finite()
                && rect_p[2] > 0.0
                && rect_p[3] > 0.0
            {
                ResolvedGroupClip::Rect(rect_p)
            } else {
                ResolvedGroupClip::ClippedOut
            }
        }
        (Some(r_one), None) => {
            let Some(bbox_one) = group_page_bbox(parent_grp, pre_one, false) else {
                return ResolvedGroupClip::Unclipped;
            };
            if is_bbox_contained_in_rounded_rect(bbox_one, r_one, 0.0) {
                return ResolvedGroupClip::Unclipped;
            }
            let target_many_bbox = match children_bbox {
                Some(bb) => union_bbox(bb, viewport_bbox_many),
                None => viewport_bbox_many,
            };
            let target_many_xywh = [
                target_many_bbox[0],
                target_many_bbox[1],
                (target_many_bbox[2] - target_many_bbox[0]).max(0.0),
                (target_many_bbox[3] - target_many_bbox[1]).max(0.0),
            ];
            let rect_p = lerp_rect_edges_f64(r_one, target_many_xywh, p_split);
            if rect_p[2] > 0.0 && rect_p[3] > 0.0 {
                ResolvedGroupClip::Rect(rect_p)
            } else {
                ResolvedGroupClip::ClippedOut
            }
        }
        (None, Some(r_many)) => {
            let Some(bbox_many) = children_bbox else {
                return ResolvedGroupClip::Unclipped;
            };
            if is_bbox_contained_in_rounded_rect(bbox_many, r_many, 0.0) {
                return ResolvedGroupClip::Unclipped;
            }
            let target_one_bbox = match group_page_bbox(parent_grp, pre_one, false) {
                Some(ba) => union_bbox(ba, viewport_bbox_one),
                None => viewport_bbox_one,
            };
            let target_one_xywh = [
                target_one_bbox[0],
                target_one_bbox[1],
                (target_one_bbox[2] - target_one_bbox[0]).max(0.0),
                (target_one_bbox[3] - target_one_bbox[1]).max(0.0),
            ];
            let rect_p = lerp_rect_edges_f64(target_one_xywh, r_many, p_split);
            if rect_p[2] > 0.0 && rect_p[3] > 0.0 {
                ResolvedGroupClip::Rect(rect_p)
            } else {
                ResolvedGroupClip::ClippedOut
            }
        }
        (None, None) => ResolvedGroupClip::Unclipped,
    }
}

/// Borrowed rendering context passed from `morph_chart::render_chart_actor` for split/merge items.
pub(super) struct SplitRenderCtx<'a> {
    pub base_scale: f32,
    pub ext_a: &'a ExtractedChartScene<'a>,
    pub ext_b: &'a ExtractedChartScene<'a>,
    pub pre_a: &'a [Option<PreShapedChartText>],
    pub pre_b: &'a [Option<PreShapedChartText>],
    pub p_geom: f64,
    pub p_color: f64,
}

struct CanonicalSplitSides<'a> {
    ext_one: &'a ExtractedChartScene<'a>,
    ext_many: &'a ExtractedChartScene<'a>,
    pre_one: &'a [Option<PreShapedChartText>],
    pre_many: &'a [Option<PreShapedChartText>],
    p_split: f64,
    t_split: f64,
}

impl<'a> SplitRenderCtx<'a> {
    fn canonical_sides(&self, direction: SplitDirection) -> CanonicalSplitSides<'a> {
        match direction {
            SplitDirection::Split => CanonicalSplitSides {
                ext_one: self.ext_a,
                ext_many: self.ext_b,
                pre_one: self.pre_a,
                pre_many: self.pre_b,
                p_split: self.p_geom,
                t_split: self.p_color,
            },
            SplitDirection::Merge => CanonicalSplitSides {
                ext_one: self.ext_b,
                ext_many: self.ext_a,
                pre_one: self.pre_b,
                pre_many: self.pre_a,
                p_split: 1.0 - self.p_geom,
                t_split: 1.0 - self.p_color,
            },
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum BorderMask {
    Outer,
    Inner,
}

impl BorderMask {
    const fn is_outer(self) -> bool {
        match self {
            Self::Outer => true,
            Self::Inner => false,
        }
    }
}

struct MaskedSliceStrokeArgs<'a> {
    base_scale: f32,
    closed_path: &'a Path,
    stroke_p: Option<ChartStroke>,
    stroke_c: Option<ChartStroke>,
    op_a: f64,
    op_b: f64,
    p_geom: f64,
    p_color: f64,
}

fn paint_masked_slice_strokes(
    target: &mut RenderTarget<'_>,
    args: MaskedSliceStrokeArgs<'_>,
    mut build_border: impl FnMut(BorderMask) -> Option<Path>,
) -> Result<(), F10Error> {
    match (args.stroke_p, args.stroke_c) {
        (None, None) => Ok(()),
        (None, Some(sc)) => paint_morphed_path_surface(
            target,
            args.base_scale,
            args.closed_path,
            PathSurfaceStyle {
                fill_a: None,
                stroke_a: None,
                op_a: args.op_a,
                fill_b: None,
                stroke_b: Some(sc),
                op_b: args.op_b,
                p_geom: args.p_geom,
                p_color: args.p_color,
            },
        ),
        (Some(sp), None) => {
            if let Some(outer_path) = build_border(BorderMask::Outer) {
                paint_morphed_path_surface(
                    target,
                    args.base_scale,
                    &outer_path,
                    PathSurfaceStyle {
                        fill_a: None,
                        stroke_a: Some(sp),
                        op_a: args.op_a,
                        fill_b: None,
                        stroke_b: None,
                        op_b: args.op_b,
                        p_geom: args.p_geom,
                        p_color: args.p_color,
                    },
                )?;
            }
            Ok(())
        }
        (Some(sp), Some(sc)) => {
            if let Some(outer_path) = build_border(BorderMask::Outer) {
                paint_morphed_path_surface(
                    target,
                    args.base_scale,
                    &outer_path,
                    PathSurfaceStyle {
                        fill_a: None,
                        stroke_a: Some(sp),
                        op_a: args.op_a,
                        fill_b: None,
                        stroke_b: Some(sc),
                        op_b: args.op_b,
                        p_geom: args.p_geom,
                        p_color: args.p_color,
                    },
                )?;
            }
            if let Some(inner_path) = build_border(BorderMask::Inner) {
                paint_morphed_path_surface(
                    target,
                    args.base_scale,
                    &inner_path,
                    PathSurfaceStyle {
                        fill_a: None,
                        stroke_a: None,
                        op_a: args.op_a,
                        fill_b: None,
                        stroke_b: Some(sc),
                        op_b: args.op_b,
                        p_geom: args.p_geom,
                        p_color: args.p_color,
                    },
                )?;
            }
            Ok(())
        }
    }
}

struct ResolvedContourSlice {
    morphed_pts: Vec<(f64, f64)>,
    edge_is_outer: [bool; CONTOUR_SAMPLE_COUNT],
    fill_path: Path,
    fill_c: Option<Rgba>,
    stroke_c: Option<ChartStroke>,
    op_c: f64,
}

fn compute_slice_px_subrect(
    fill_path: &Path,
    pad_pt: f32,
    off_ts: Transform,
    lw: u32,
    lh: u32,
) -> Option<(usize, usize, usize, usize)> {
    let b = fill_path.bounds();
    let padded = [
        b.left() - pad_pt,
        b.top() - pad_pt,
        b.right() + pad_pt,
        b.bottom() + pad_pt,
    ];
    let [min_x, min_y, max_x, max_y] = transform_bbox_corners(off_ts, padded)?;
    if !min_x.is_finite() || !min_y.is_finite() || !max_x.is_finite() || !max_y.is_finite() {
        return None;
    }
    let lw_f = lw as f32;
    let lh_f = lh as f32;
    let sx0 = (min_x.floor() - 2.0).clamp(0.0, lw_f) as usize;
    let sy0 = (min_y.floor() - 2.0).clamp(0.0, lh_f) as usize;
    let sx1 = (max_x.ceil() + 2.0).clamp(0.0, lw_f) as usize;
    let sy1 = (max_y.ceil() + 2.0).clamp(0.0, lh_f) as usize;
    (sx1 > sx0 && sy1 > sy0).then_some((sx0, sy0, sx1, sy1))
}

fn clear_mask_subrect(mask: &mut Mask, rect: (usize, usize, usize, usize)) {
    let (x0, y0, x1, y1) = rect;
    let stride = mask.width() as usize;
    let data = mask.data_mut();
    for y in y0..y1 {
        let start = y * stride + x0;
        let end = y * stride + x1;
        if let Some(row) = data.get_mut(start..end) {
            row.fill(0);
        }
    }
}

fn accumulate_mask_fill_slice(
    mask: &Mask,
    rect: (usize, usize, usize, usize),
    color: Rgba,
    cov: &mut [u8],
    acc: &mut [[u16; 4]],
) {
    if color.a == 0 {
        return;
    }
    let (sx0, sy0, sx1, sy1) = rect;
    let stride = mask.width() as usize;
    let mask_data = mask.data();
    let a_u32 = u32::from(color.a);
    let s_pm: [u32; 4] = [
        u32::from(color.r) * a_u32,
        u32::from(color.g) * a_u32,
        u32::from(color.b) * a_u32,
        a_u32 * 255,
    ];

    for y in sy0..sy1 {
        let row_off = y * stride;
        for x in sx0..sx1 {
            let idx = row_off + x;
            let (Some(&g_s), Some(cov_slot), Some(acc_slot)) =
                (mask_data.get(idx), cov.get_mut(idx), acc.get_mut(idx))
            else {
                continue;
            };
            if g_s == 0 {
                continue;
            }
            let g_d = *cov_slot;
            let g_ov = (u32::from(g_d) + u32::from(g_s)).saturating_sub(255);
            if g_ov > 0 && g_d > 0 {
                let denom = u32::from(g_d) * 255;
                let keep = denom.saturating_sub(g_ov * a_u32);
                let denom_u64 = u64::from(denom);
                let half = u64::from(denom / 2);
                let keep_u64 = u64::from(keep);
                for ch in acc_slot.iter_mut() {
                    *ch = ((u64::from(*ch) * keep_u64 + half) / denom_u64) as u16;
                }
            }
            let g_s_u32 = u32::from(g_s);
            for (ch, &sp) in acc_slot.iter_mut().zip(s_pm.iter()) {
                let add = (g_s_u32 * sp + 127) / 255;
                *ch = (u32::from(*ch) + add).min(65_025) as u16;
            }
            *cov_slot = g_d.saturating_add(g_s);
        }
    }
}

fn finalize_acc_to_pixmap(acc: &[[u16; 4]], off_pm: &mut Pixmap) {
    for (dst, a) in off_pm.pixels_mut().iter_mut().zip(acc.iter()) {
        if a[3] == 0 {
            continue;
        }
        let out_a = ((u32::from(a[3]) + 127) / 255).min(255) as u8;
        if out_a == 0 {
            continue;
        }
        let out_a_u32 = u32::from(out_a);
        let out_r = ((u32::from(a[0]) + 127) / 255).min(out_a_u32) as u8;
        let out_g = ((u32::from(a[1]) + 127) / 255).min(out_a_u32) as u8;
        let out_b = ((u32::from(a[2]) + 127) / 255).min(out_a_u32) as u8;
        if let Some(pm) = PremultipliedColorU8::from_rgba(out_r, out_g, out_b, out_a) {
            *dst = pm;
        }
    }
}

struct ModeCArgs<'a> {
    base_scale: f32,
    off_ts: Transform,
    lw: u32,
    lh: u32,
    op_parent: f64,
    fill_p: Option<Rgba>,
    stroke_p: Option<ChartStroke>,
    p_split: f64,
    t_split: f64,
    resolved_slices: &'a [ResolvedContourSlice],
}

fn accumulate_contour_mode_c(
    args: &ModeCArgs<'_>,
    mask: &mut Mask,
    mask_pool: &mut crate::compiler::emit::raster::paint::MaskPool,
    cov: &mut [u8],
    acc: &mut [[u16; 4]],
) -> Result<(), F10Error> {
    let stride = args.lw as usize;
    let mut dirty_rect: Option<(usize, usize, usize, usize)> = None;

    for s in args.resolved_slices {
        let op_slice = lerp_f64(args.op_parent, s.op_c, args.t_split);
        if !op_slice.is_finite() || op_slice <= 0.0 {
            continue;
        }
        let op_255 = (op_slice.clamp(0.0, 1.0) * 255.0).round() as u32;
        if op_255 == 0 {
            continue;
        }
        let t_sub_slice = if args.op_parent.to_bits() == s.op_c.to_bits() {
            args.t_split
        } else {
            ((args.t_split * s.op_c) / op_slice).clamp(0.0, 1.0)
        };
        let fill_color = if args.fill_p.is_some() || s.fill_c.is_some() {
            lerp_premul_rgba_weighted(
                args.fill_p.unwrap_or(TRANSPARENT_RGBA),
                1.0,
                s.fill_c.unwrap_or(TRANSPARENT_RGBA),
                1.0,
                t_sub_slice,
            )
        } else {
            TRANSPARENT_RGBA
        };
        let has_slice_fill = fill_color.a > 0;
        let has_slice_stroke = args.stroke_p.is_some() || s.stroke_c.is_some();
        if !has_slice_fill && !has_slice_stroke {
            continue;
        }

        let slice_max_w = args
            .stroke_p
            .map_or(0.0_f32, |st| st.width.get())
            .max(s.stroke_c.map_or(0.0_f32, |st| st.width.get()));
        let slice_pad = if has_slice_stroke {
            slice_max_w * 5.0 + 1.0
        } else {
            0.0
        };
        let Some((sx0, sy0, sx1, sy1)) =
            compute_slice_px_subrect(&s.fill_path, slice_pad, args.off_ts, args.lw, args.lh)
        else {
            continue;
        };
        let sw = (sx1 - sx0) as u32;
        let sh = (sy1 - sy0) as u32;
        let mut slice_pm = Pixmap::new(sw, sh).ok_or_else(|| F10Error::RasterEmitFailed {
            reason: format!("failed to allocate contour split slice pixmap ({sw}x{sh})"),
        })?;
        let slice_ts =
            Transform::from_translate(-(sx0 as f32), -(sy0 as f32)).pre_concat(args.off_ts);
        {
            let mut slice_t = RenderTarget::with_transform(
                &mut slice_pm,
                mask_pool,
                args.base_scale,
                slice_ts,
                false,
            );
            if has_slice_fill {
                let paint = solid_paint(fill_color);
                slice_t.fill_path_in_page(&s.fill_path, &paint, FillRule::Winding);
            }
            let stroke_res = if has_slice_stroke {
                paint_masked_slice_strokes(
                    &mut slice_t,
                    MaskedSliceStrokeArgs {
                        base_scale: args.base_scale,
                        closed_path: &s.fill_path,
                        stroke_p: args.stroke_p,
                        stroke_c: s.stroke_c,
                        op_a: 1.0,
                        op_b: 1.0,
                        p_geom: args.p_split,
                        p_color: t_sub_slice,
                    },
                    |mask| {
                        build_masked_contour_border_path(
                            &s.morphed_pts,
                            &s.edge_is_outer,
                            mask.is_outer(),
                        )
                    },
                )
            } else {
                Ok(())
            };
            slice_t.finish();
            stroke_res?;
        }

        if has_slice_fill {
            if let Some(prev) = dirty_rect {
                clear_mask_subrect(mask, prev);
            }
            mask.fill_path(&s.fill_path, FillRule::Winding, true, args.off_ts);
            dirty_rect = Some((sx0, sy0, sx1, sy1));
        }

        let mask_data = mask.data();
        let slice_pixels = slice_pm.pixels();
        let sw_usize = sw as usize;
        for ly in 0..(sh as usize) {
            let dst_row = (sy0 + ly) * stride;
            let src_row = ly * sw_usize;
            for lx in 0..sw_usize {
                let Some(pm) = slice_pixels.get(src_row + lx) else {
                    continue;
                };
                let pm_a = pm.alpha();
                if pm_a == 0 {
                    continue;
                }
                let idx = dst_row + sx0 + lx;
                let (Some(cov_slot), Some(acc_slot)) = (cov.get_mut(idx), acc.get_mut(idx)) else {
                    continue;
                };
                let g_fill = if has_slice_fill {
                    mask_data.get(idx).copied().unwrap_or(0)
                } else {
                    0
                };
                let g_s = g_fill.max(pm_a);
                let src_pm: [u32; 4] = [
                    u32::from(pm.red()) * op_255,
                    u32::from(pm.green()) * op_255,
                    u32::from(pm.blue()) * op_255,
                    u32::from(pm_a) * op_255,
                ];
                let g_d = *cov_slot;
                let g_ov = (u32::from(g_d) + u32::from(g_s)).saturating_sub(255);
                if g_ov > 0 && g_d > 0 {
                    let denom = u64::from(g_d) * u64::from(g_s) * 255;
                    let numer_mul = denom.saturating_sub(u64::from(g_ov) * u64::from(src_pm[3]));
                    let half = denom / 2;
                    for ch in acc_slot.iter_mut() {
                        *ch = ((u64::from(*ch) * numer_mul + half) / denom) as u16;
                    }
                }
                for (ch, &sp) in acc_slot.iter_mut().zip(src_pm.iter()) {
                    *ch = (u32::from(*ch) + sp).min(65_025) as u16;
                }
                *cov_slot = g_d.saturating_add(g_s);
            }
        }
    }

    Ok(())
}

struct ContourGroupRenderArgs<'a> {
    base_scale: f32,
    op_parent: f64,
    parent_fill: Option<Rgba>,
    parent_stroke: Option<ChartStroke>,
    slices: &'a [ContourSplitSlice],
    targets_pairwise_disjoint: bool,
    p_split: f64,
    t_split: f64,
}

fn render_contour_split_group(
    ct: &mut RenderTarget<'_>,
    args: &ContourGroupRenderArgs<'_>,
) -> Result<(), F10Error> {
    let fill_p = args.parent_fill.filter(|c| c.a > 0);
    let stroke_p = args
        .parent_stroke
        .filter(|s| s.color.a > 0 && s.width.is_positive());

    let mut resolved_slices: Vec<ResolvedContourSlice> = Vec::with_capacity(args.slices.len());
    let mut any_fill = fill_p.is_some();
    let mut any_stroke = stroke_p.is_some();
    let mut max_stroke_w = stroke_p.map_or(0.0_f32, |s| s.width.get());

    for slice in args.slices {
        if slice.start_points.len() != CONTOUR_SAMPLE_COUNT
            || slice.target_points.len() != CONTOUR_SAMPLE_COUNT
            || slice.cyclic_shift >= CONTOUR_SAMPLE_COUNT
        {
            continue;
        }
        let Some((tail_b, head_b)) = slice.target_points.split_at_checked(slice.cyclic_shift)
        else {
            continue;
        };
        let mut morphed_pts = Vec::with_capacity(CONTOUR_SAMPLE_COUNT);
        let mut all_finite = true;
        for (&(ax, ay), &(bx, by)) in slice
            .start_points
            .iter()
            .zip(head_b.iter().chain(tail_b.iter()))
        {
            let x = lerp_f64(ax, bx, args.p_split);
            let y = lerp_f64(ay, by, args.p_split);
            if !(x as f32).is_finite() || !(y as f32).is_finite() {
                all_finite = false;
                break;
            }
            morphed_pts.push((x, y));
        }
        if !all_finite || morphed_pts.len() != CONTOUR_SAMPLE_COUNT {
            continue;
        }
        let mut pb = PathBuilder::new();
        let Some(&(x0, y0)) = morphed_pts.first() else {
            continue;
        };
        pb.move_to(x0 as f32, y0 as f32);
        if let Some(rest) = morphed_pts.get(1..) {
            for &(x, y) in rest {
                pb.line_to(x as f32, y as f32);
            }
        }
        pb.close();
        let Some(fill_path) = pb.finish() else {
            continue;
        };
        let fill_c = slice.fill_c.filter(|c| c.a > 0);
        let stroke_c = slice
            .stroke_c
            .filter(|s| s.color.a > 0 && s.width.is_positive());
        if fill_c.is_some() {
            any_fill = true;
        }
        if let Some(sc) = stroke_c {
            any_stroke = true;
            max_stroke_w = max_stroke_w.max(sc.width.get());
        }
        resolved_slices.push(ResolvedContourSlice {
            morphed_pts,
            edge_is_outer: slice.edge_is_outer,
            fill_path,
            fill_c,
            stroke_c,
            op_c: slice.op_c,
        });
    }

    let Some(first_slice) = resolved_slices.first() else {
        return Ok(());
    };
    if !any_fill && !any_stroke {
        return Ok(());
    }

    let first_op = first_slice.op_c;
    let uniform_child_op = resolved_slices
        .iter()
        .all(|s| s.op_c.to_bits() == first_op.to_bits());
    let mode_a = uniform_child_op && args.targets_pairwise_disjoint;
    let mode_c = !mode_a && any_stroke;

    let op_group = if mode_a {
        let g = lerp_f64(args.op_parent, first_op, args.t_split);
        if !g.is_finite() || g <= 0.0 {
            return Ok(());
        }
        g
    } else {
        1.0
    };

    let pad = if any_stroke {
        max_stroke_w * 5.0 + 1.0
    } else {
        0.0
    };
    let mut bbox_acc = BboxAccum::new();
    for s in &resolved_slices {
        let b = s.fill_path.bounds();
        bbox_acc.include_bbox([
            b.left() - pad,
            b.top() - pad,
            b.right() + pad,
            b.bottom() + pad,
        ]);
    }
    let Some(page_bbox) = bbox_acc.finish() else {
        return Ok(());
    };
    let Some(px_bounds) = transform_bbox_corners(ct.page_transform(), page_bbox) else {
        return Ok(());
    };
    let Some((lx0, ly0, lw, lh)) = allocate_tight_actor_rect(ct, px_bounds)? else {
        return Ok(());
    };

    let bytes_per_px: u64 = if mode_c { 18 } else { 14 };
    let working_bytes = u64::from(lw)
        .checked_mul(u64::from(lh))
        .and_then(|px| px.checked_mul(bytes_per_px));
    let px_count = (lw as usize).checked_mul(lh as usize);
    if working_bytes.is_none_or(|b| b > MAX_RASTER_CANVAS_BYTES as u64) || px_count.is_none() {
        return Err(F10Error::RasterEmitFailed {
            reason: format!(
                "chart contour split/merge working buffers ({lw}x{lh}, {bytes_per_px} B/px) exceed raster byte limit ({MAX_RASTER_CANVAS_BYTES} bytes)"
            ),
        });
    }
    let Some(px_count) = px_count else {
        return Ok(());
    };

    let off_ts =
        Transform::from_translate(-(lx0 as f32), -(ly0 as f32)).pre_concat(ct.page_transform());
    let mut off_pm = Pixmap::new(lw, lh).ok_or_else(|| F10Error::RasterEmitFailed {
        reason: format!("failed to allocate chart contour split/merge layer ({lw}x{lh})"),
    })?;

    if mode_a {
        // Mode A: hoisted uniform opacity + pairwise-disjoint targets.
        let t_sub = if args.op_parent.to_bits() == first_op.to_bits() {
            args.t_split
        } else {
            ((args.t_split * first_op) / op_group).clamp(0.0, 1.0)
        };
        if any_fill {
            let mut cov: Vec<u8> = vec![0; px_count];
            let mut acc: Vec<[u16; 4]> = vec![[0; 4]; px_count];
            let mut mask = ct.mask_pool.acquire(lw, lh)?;
            let mut dirty_rect: Option<(usize, usize, usize, usize)> = None;
            for s in &resolved_slices {
                if fill_p.is_none() && s.fill_c.is_none() {
                    continue;
                }
                let color_p = lerp_premul_rgba_weighted(
                    fill_p.unwrap_or(TRANSPARENT_RGBA),
                    1.0,
                    s.fill_c.unwrap_or(TRANSPARENT_RGBA),
                    1.0,
                    t_sub,
                );
                if color_p.a == 0 {
                    continue;
                }
                let Some(rect) = compute_slice_px_subrect(&s.fill_path, 0.0, off_ts, lw, lh) else {
                    continue;
                };
                if let Some(prev) = dirty_rect {
                    clear_mask_subrect(&mut mask, prev);
                }
                mask.fill_path(&s.fill_path, FillRule::Winding, true, off_ts);
                dirty_rect = Some(rect);
                accumulate_mask_fill_slice(&mask, rect, color_p, &mut cov, &mut acc);
            }
            ct.mask_pool.release(mask);
            finalize_acc_to_pixmap(&acc, &mut off_pm);
        }

        if any_stroke {
            let mut off_t = RenderTarget::with_transform(
                &mut off_pm,
                ct.mask_pool,
                args.base_scale,
                off_ts,
                false,
            );
            let mut stroke_res = Ok(());
            for s in &resolved_slices {
                if let Err(err) = paint_masked_slice_strokes(
                    &mut off_t,
                    MaskedSliceStrokeArgs {
                        base_scale: args.base_scale,
                        closed_path: &s.fill_path,
                        stroke_p,
                        stroke_c: s.stroke_c,
                        op_a: 1.0,
                        op_b: 1.0,
                        p_geom: args.p_split,
                        p_color: t_sub,
                    },
                    |mask| {
                        build_masked_contour_border_path(
                            &s.morphed_pts,
                            &s.edge_is_outer,
                            mask.is_outer(),
                        )
                    },
                ) {
                    stroke_res = Err(err);
                    break;
                }
            }
            off_t.finish();
            stroke_res?;
        }

        let blit_paint = PixmapPaint {
            opacity: op_group.clamp(0.0, 1.0) as f32,
            blend_mode: BlendMode::SourceOver,
            quality: FilterQuality::Nearest,
        };
        ct.pixmap.draw_pixmap(
            lx0,
            ly0,
            off_pm.as_ref(),
            &blit_paint,
            Transform::identity(),
            ct.clips.active(),
        );
        return Ok(());
    }

    if !mode_c {
        // Mode B: fill-only path with overlapping targets or heterogeneous child opacities.
        let mut cov: Vec<u8> = vec![0; px_count];
        let mut acc: Vec<[u16; 4]> = vec![[0; 4]; px_count];
        let mut mask = ct.mask_pool.acquire(lw, lh)?;
        let mut dirty_rect: Option<(usize, usize, usize, usize)> = None;
        for s in &resolved_slices {
            if fill_p.is_none() && s.fill_c.is_none() {
                continue;
            }
            let color_p = lerp_premul_rgba_weighted(
                fill_p.unwrap_or(TRANSPARENT_RGBA),
                args.op_parent,
                s.fill_c.unwrap_or(TRANSPARENT_RGBA),
                s.op_c,
                args.t_split,
            );
            if color_p.a == 0 {
                continue;
            }
            let Some(rect) = compute_slice_px_subrect(&s.fill_path, 0.0, off_ts, lw, lh) else {
                continue;
            };
            if let Some(prev) = dirty_rect {
                clear_mask_subrect(&mut mask, prev);
            }
            mask.fill_path(&s.fill_path, FillRule::Winding, true, off_ts);
            dirty_rect = Some(rect);
            accumulate_mask_fill_slice(&mask, rect, color_p, &mut cov, &mut acc);
        }
        ct.mask_pool.release(mask);
        finalize_acc_to_pixmap(&acc, &mut off_pm);
    } else {
        // Mode C: per-slice atomic fill+stroke compositing for overlapping or heterogeneous stroked contours.
        let mut cov: Vec<u8> = vec![0; px_count];
        let mut acc: Vec<[u16; 4]> = vec![[0; 4]; px_count];
        let mut mask = ct.mask_pool.acquire(lw, lh)?;
        let mode_c_res = accumulate_contour_mode_c(
            &ModeCArgs {
                base_scale: args.base_scale,
                off_ts,
                lw,
                lh,
                op_parent: args.op_parent,
                fill_p,
                stroke_p,
                p_split: args.p_split,
                t_split: args.t_split,
                resolved_slices: &resolved_slices,
            },
            &mut mask,
            ct.mask_pool,
            &mut cov,
            &mut acc,
        );
        ct.mask_pool.release(mask);
        mode_c_res?;
        finalize_acc_to_pixmap(&acc, &mut off_pm);
    }

    let blit_paint = PixmapPaint {
        opacity: 1.0,
        blend_mode: BlendMode::SourceOver,
        quality: FilterQuality::Nearest,
    };
    ct.pixmap.draw_pixmap(
        lx0,
        ly0,
        off_pm.as_ref(),
        &blit_paint,
        Transform::identity(),
        ct.clips.active(),
    );
    Ok(())
}

struct ResolvedRenderSlice {
    rect_p: RectF64,
    radii_p: [f64; 4],
    outer: OuterEdges,
    fill_path: Path,
    fill_c: Option<Rgba>,
    stroke_c: Option<ChartStroke>,
    op_c: f64,
}

/// Renders one `SplitMergeGroup` in canonical `(one, many, p_split, t_split)` order.
pub(super) fn render_split_merge_group(
    target: &mut RenderTarget<'_>,
    ctx: &SplitRenderCtx<'_>,
    group: &SplitMergeGroup,
) -> Result<(), F10Error> {
    let CanonicalSplitSides {
        ext_one,
        ext_many,
        pre_one,
        pre_many,
        p_split,
        t_split,
    } = ctx.canonical_sides(group.direction);
    let Some(parent_grp) = ext_one.groups.get(group.parent_group_idx) else {
        return Ok(());
    };

    match &group.geometry {
        SplitGeometryPlan::SingleContourFallback {
            child_group_idx, ..
        } => {
            let clip = resolve_split_merge_clip(
                parent_grp,
                &[*child_group_idx],
                ext_many,
                pre_one,
                pre_many,
                ext_one.viewport_bbox,
                p_split,
            );
            let clip_opt = match clip {
                ResolvedGroupClip::Unclipped => None,
                ResolvedGroupClip::ClippedOut => return Ok(()),
                ResolvedGroupClip::Rect(r) => Some(r),
            };
            with_optional_clip_rect(target, clip_opt, |ct| {
                let Some(child_grp) = ext_many.groups.get(*child_group_idx) else {
                    return Ok(());
                };
                let (Some(&ga), Some(&gb)) = (parent_grp.geoms.first(), child_grp.geoms.first())
                else {
                    return Ok(());
                };
                morph_primitive_pair(
                    ct,
                    PrimPairArgs {
                        base_scale: ctx.base_scale,
                        ga,
                        op_a: parent_grp.opacity,
                        gb,
                        op_b: child_grp.opacity,
                        p_geom: p_split,
                        p_color: t_split,
                    },
                )
            })
        }
        SplitGeometryPlan::Contour {
            parent_fill,
            parent_stroke,
            slices,
            targets_pairwise_disjoint,
            ..
        } => {
            if slices.is_empty() {
                return Ok(());
            }
            let child_indices: Vec<usize> = slices.iter().map(|s| s.child_group_idx).collect();
            let clip = resolve_split_merge_clip(
                parent_grp,
                &child_indices,
                ext_many,
                pre_one,
                pre_many,
                ext_one.viewport_bbox,
                p_split,
            );
            let clip_opt = match clip {
                ResolvedGroupClip::Unclipped => None,
                ResolvedGroupClip::ClippedOut => return Ok(()),
                ResolvedGroupClip::Rect(r) => Some(r),
            };
            with_optional_clip_rect(target, clip_opt, |ct| {
                render_contour_split_group(
                    ct,
                    &ContourGroupRenderArgs {
                        base_scale: ctx.base_scale,
                        op_parent: parent_grp.opacity,
                        parent_fill: *parent_fill,
                        parent_stroke: *parent_stroke,
                        slices,
                        targets_pairwise_disjoint: *targets_pairwise_disjoint,
                        p_split,
                        t_split,
                    },
                )
            })
        }
        SplitGeometryPlan::Rect {
            parent_rect: _,
            slices,
            all_guillotine,
        } => {
            let Some(parent_geom) = single_rect_prim(parent_grp) else {
                return Ok(());
            };
            if slices.is_empty() {
                return Ok(());
            }

            let child_indices: Vec<usize> = slices.iter().map(|s| s.child_group_idx).collect();
            let clip = resolve_split_merge_clip(
                parent_grp,
                &child_indices,
                ext_many,
                pre_one,
                pre_many,
                ext_one.viewport_bbox,
                p_split,
            );
            let clip_opt = match clip {
                ResolvedGroupClip::Unclipped => None,
                ResolvedGroupClip::ClippedOut => return Ok(()),
                ResolvedGroupClip::Rect(r) => Some(r),
            };

            let op_parent = parent_grp.opacity;
            let fill_p = parent_geom.fill.filter(|c| c.a > 0);
            let stroke_p = parent_geom
                .stroke
                .filter(|s| s.color.a > 0 && s.width.is_positive());

            with_optional_clip_rect(target, clip_opt, |ct| {
                // Fast path for N == 1: canonical direct `morph_rect_pair_with_horiz_override`.
                if let [slice] = slices.as_slice() {
                    let Some(child_grp) = ext_many.groups.get(slice.child_group_idx) else {
                        return Ok(());
                    };
                    let (Some(&ga), Some(&gb)) =
                        (parent_grp.geoms.first(), child_grp.geoms.first())
                    else {
                        return Ok(());
                    };
                    return morph_rect_pair_with_horiz_override(
                        ct,
                        &PrimPairArgs {
                            base_scale: ctx.base_scale,
                            ga,
                            op_a: op_parent,
                            gb,
                            op_b: child_grp.opacity,
                            p_geom: p_split,
                            p_color: t_split,
                        },
                        None,
                    );
                }

                let mut resolved_slices: Vec<ResolvedRenderSlice> =
                    Vec::with_capacity(slices.len());
                let mut any_fill = fill_p.is_some();
                let mut any_stroke = stroke_p.is_some();
                let mut max_stroke_w = stroke_p.map_or(0.0_f32, |s| s.width.get());

                for slice in slices {
                    let Some(child_grp) = ext_many.groups.get(slice.child_group_idx) else {
                        continue;
                    };
                    let Some(child_geom) = single_rect_prim(child_grp) else {
                        continue;
                    };
                    let rect_p = RectF64::lerp(slice.start_rect, slice.target_rect, p_split);
                    let r_p = parent_geom.radius;
                    let r_c = child_geom.radius;
                    let start_tl = if slice.outer.top && slice.outer.left {
                        r_p
                    } else {
                        0.0
                    };
                    let start_tr = if slice.outer.top && slice.outer.right {
                        r_p
                    } else {
                        0.0
                    };
                    let start_br = if slice.outer.bottom && slice.outer.right {
                        r_p
                    } else {
                        0.0
                    };
                    let start_bl = if slice.outer.bottom && slice.outer.left {
                        r_p
                    } else {
                        0.0
                    };
                    let radii_p = [
                        lerp_f64(start_tl, r_c, p_split),
                        lerp_f64(start_tr, r_c, p_split),
                        lerp_f64(start_br, r_c, p_split),
                        lerp_f64(start_bl, r_c, p_split),
                    ];
                    let Some(fill_path) = per_corner_rounded_rect_path(rect_p, radii_p) else {
                        continue;
                    };
                    let fill_c = child_geom.fill.filter(|c| c.a > 0);
                    let stroke_c = child_geom
                        .stroke
                        .filter(|s| s.color.a > 0 && s.width.is_positive());
                    if fill_c.is_some() {
                        any_fill = true;
                    }
                    if let Some(sc) = stroke_c {
                        any_stroke = true;
                        max_stroke_w = max_stroke_w.max(sc.width.get());
                    }
                    resolved_slices.push(ResolvedRenderSlice {
                        rect_p,
                        radii_p,
                        outer: slice.outer,
                        fill_path,
                        fill_c,
                        stroke_c,
                        op_c: child_grp.opacity,
                    });
                }

                let Some(first_slice) = resolved_slices.first() else {
                    return Ok(());
                };
                if !any_fill && !any_stroke {
                    return Ok(());
                }

                if *all_guillotine {
                    let first_op = first_slice.op_c;
                    let uniform_child_op = resolved_slices
                        .iter()
                        .all(|s| s.op_c.to_bits() == first_op.to_bits());

                    if uniform_child_op {
                        let op_group = lerp_f64(op_parent, first_op, t_split);
                        if !op_group.is_finite() || op_group <= 0.0 {
                            return Ok(());
                        }
                        let t_sub = if op_parent.to_bits() == first_op.to_bits() {
                            t_split
                        } else {
                            ((t_split * first_op) / op_group).clamp(0.0, 1.0)
                        };

                        let pad = if any_stroke {
                            max_stroke_w * 5.0 + 1.0
                        } else {
                            0.0
                        };
                        let mut acc = BboxAccum::new();
                        for s in &resolved_slices {
                            let b = s.rect_p.to_bbox_f32();
                            acc.include_bbox([b[0] - pad, b[1] - pad, b[2] + pad, b[3] + pad]);
                        }
                        let Some(page_bbox) = acc.finish() else {
                            return Ok(());
                        };
                        let Some(px_bounds) =
                            transform_bbox_corners(ct.page_transform(), page_bbox)
                        else {
                            return Ok(());
                        };
                        let Some((lx0, ly0, lw, lh)) = allocate_tight_actor_rect(ct, px_bounds)?
                        else {
                            return Ok(());
                        };
                        let off_ts = Transform::from_translate(-(lx0 as f32), -(ly0 as f32))
                            .pre_concat(ct.page_transform());
                        let mut off_pm =
                            Pixmap::new(lw, lh).ok_or_else(|| F10Error::RasterEmitFailed {
                                reason: format!(
                                    "failed to allocate chart split/merge layer ({lw}x{lh})"
                                ),
                            })?;

                        {
                            let mut off_t = RenderTarget::with_transform(
                                &mut off_pm,
                                ct.mask_pool,
                                ctx.base_scale,
                                off_ts,
                                false,
                            );
                            let mut res = Ok(());
                            if any_fill {
                                for s in &resolved_slices {
                                    if fill_p.is_none() && s.fill_c.is_none() {
                                        continue;
                                    }
                                    let color_p = lerp_premul_rgba_weighted(
                                        fill_p.unwrap_or(TRANSPARENT_RGBA),
                                        1.0,
                                        s.fill_c.unwrap_or(TRANSPARENT_RGBA),
                                        1.0,
                                        t_sub,
                                    );
                                    if color_p.a > 0 {
                                        let mut paint = solid_paint(color_p);
                                        paint.blend_mode = BlendMode::Plus;
                                        off_t.fill_path_in_page(
                                            &s.fill_path,
                                            &paint,
                                            FillRule::Winding,
                                        );
                                    }
                                }
                            }
                            if any_stroke {
                                for s in &resolved_slices {
                                    if let Err(err) = paint_masked_slice_strokes(
                                        &mut off_t,
                                        MaskedSliceStrokeArgs {
                                            base_scale: ctx.base_scale,
                                            closed_path: &s.fill_path,
                                            stroke_p,
                                            stroke_c: s.stroke_c,
                                            op_a: 1.0,
                                            op_b: 1.0,
                                            p_geom: p_split,
                                            p_color: t_sub,
                                        },
                                        |mask| {
                                            build_masked_rect_border_path(
                                                s.rect_p,
                                                s.radii_p,
                                                s.outer,
                                                mask.is_outer(),
                                            )
                                        },
                                    ) {
                                        res = Err(err);
                                        break;
                                    }
                                }
                            }
                            off_t.finish();
                            res?;
                        }

                        let blit_paint = PixmapPaint {
                            opacity: op_group.clamp(0.0, 1.0) as f32,
                            blend_mode: BlendMode::SourceOver,
                            quality: FilterQuality::Nearest,
                        };
                        ct.pixmap.draw_pixmap(
                            lx0,
                            ly0,
                            off_pm.as_ref(),
                            &blit_paint,
                            Transform::identity(),
                            ct.clips.active(),
                        );
                        return Ok(());
                    }

                    // Heterogeneous child opacities (e.g. one segment highlighted at 1.0 while peers dim):
                    // paint disjoint fills with `BlendMode::Plus` at individual `(op_parent, child_op)`,
                    // blit at `opacity: 1.0`, then paint strokes onto `ct`.
                    if any_fill {
                        let mut acc = BboxAccum::new();
                        for s in &resolved_slices {
                            acc.include_bbox(s.rect_p.to_bbox_f32());
                        }
                        if let Some(page_bbox) = acc.finish()
                            && let Some(px_bounds) =
                                transform_bbox_corners(ct.page_transform(), page_bbox)
                            && let Some((lx0, ly0, lw, lh)) =
                                allocate_tight_actor_rect(ct, px_bounds)?
                        {
                            let off_ts = Transform::from_translate(-(lx0 as f32), -(ly0 as f32))
                                .pre_concat(ct.page_transform());
                            let mut off_pm =
                        Pixmap::new(lw, lh).ok_or_else(|| F10Error::RasterEmitFailed {
                            reason: format!(
                                "failed to allocate chart split/merge fill layer ({lw}x{lh})"
                            ),
                        })?;
                            {
                                let mut off_t = RenderTarget::with_transform(
                                    &mut off_pm,
                                    ct.mask_pool,
                                    ctx.base_scale,
                                    off_ts,
                                    false,
                                );
                                for s in &resolved_slices {
                                    if fill_p.is_none() && s.fill_c.is_none() {
                                        continue;
                                    }
                                    let color_p = lerp_premul_rgba_weighted(
                                        fill_p.unwrap_or(TRANSPARENT_RGBA),
                                        op_parent,
                                        s.fill_c.unwrap_or(TRANSPARENT_RGBA),
                                        s.op_c,
                                        t_split,
                                    );
                                    if color_p.a > 0 {
                                        let mut paint = solid_paint(color_p);
                                        paint.blend_mode = BlendMode::Plus;
                                        off_t.fill_path_in_page(
                                            &s.fill_path,
                                            &paint,
                                            FillRule::Winding,
                                        );
                                    }
                                }
                                off_t.finish();
                            }
                            let blit_paint = PixmapPaint {
                                opacity: 1.0,
                                blend_mode: BlendMode::SourceOver,
                                quality: FilterQuality::Nearest,
                            };
                            ct.pixmap.draw_pixmap(
                                lx0,
                                ly0,
                                off_pm.as_ref(),
                                &blit_paint,
                                Transform::identity(),
                                ct.clips.active(),
                            );
                        }
                    }

                    if any_stroke {
                        for s in &resolved_slices {
                            paint_masked_slice_strokes(
                                ct,
                                MaskedSliceStrokeArgs {
                                    base_scale: ctx.base_scale,
                                    closed_path: &s.fill_path,
                                    stroke_p,
                                    stroke_c: s.stroke_c,
                                    op_a: op_parent,
                                    op_b: s.op_c,
                                    p_geom: p_split,
                                    p_color: t_split,
                                },
                                |mask| {
                                    build_masked_rect_border_path(
                                        s.rect_p,
                                        s.radii_p,
                                        s.outer,
                                        mask.is_outer(),
                                    )
                                },
                            )?;
                        }
                    }
                    return Ok(());
                }

                // Non-guillotine KD-tree fallback: direct `SourceOver` in resting `child_group_idx` order.
                for s in &resolved_slices {
                    let op_slice = lerp_f64(op_parent, s.op_c, t_split);
                    if !op_slice.is_finite() || op_slice <= 0.0 {
                        continue;
                    }
                    let has_fill = fill_p.is_some() || s.fill_c.is_some();
                    let has_stroke = stroke_p.is_some() || s.stroke_c.is_some();
                    if !has_fill && !has_stroke {
                        continue;
                    }

                    if has_fill && has_stroke && op_slice < 1.0 {
                        let t_sub_slice = if op_parent.to_bits() == s.op_c.to_bits() {
                            t_split
                        } else {
                            ((t_split * s.op_c) / op_slice).clamp(0.0, 1.0)
                        };
                        let max_w = stroke_p
                            .map_or(0.0_f32, |st| st.width.get())
                            .max(s.stroke_c.map_or(0.0_f32, |st| st.width.get()));
                        let pad = max_w * 5.0 + 1.0;
                        let bounds = s.fill_path.bounds();
                        let layer_bbox = [
                            bounds.left() - pad,
                            bounds.top() - pad,
                            bounds.right() + pad,
                            bounds.bottom() + pad,
                        ];
                        ct.with_opacity_layer(op_slice.clamp(0.0, 1.0) as f32, layer_bbox, |lt| {
                            let color_p = lerp_premul_rgba_weighted(
                                fill_p.unwrap_or(TRANSPARENT_RGBA),
                                1.0,
                                s.fill_c.unwrap_or(TRANSPARENT_RGBA),
                                1.0,
                                t_sub_slice,
                            );
                            if color_p.a > 0 {
                                let paint = solid_paint(color_p);
                                lt.fill_path_in_page(&s.fill_path, &paint, FillRule::Winding);
                            }
                            paint_masked_slice_strokes(
                                lt,
                                MaskedSliceStrokeArgs {
                                    base_scale: ctx.base_scale,
                                    closed_path: &s.fill_path,
                                    stroke_p,
                                    stroke_c: s.stroke_c,
                                    op_a: 1.0,
                                    op_b: 1.0,
                                    p_geom: p_split,
                                    p_color: t_sub_slice,
                                },
                                |mask| {
                                    build_masked_rect_border_path(
                                        s.rect_p,
                                        s.radii_p,
                                        s.outer,
                                        mask.is_outer(),
                                    )
                                },
                            )
                        })?;
                    } else {
                        if has_fill {
                            let color_p = lerp_premul_rgba_weighted(
                                fill_p.unwrap_or(TRANSPARENT_RGBA),
                                op_parent,
                                s.fill_c.unwrap_or(TRANSPARENT_RGBA),
                                s.op_c,
                                t_split,
                            );
                            if color_p.a > 0 {
                                let paint = solid_paint(color_p);
                                ct.fill_path_in_page(&s.fill_path, &paint, FillRule::Winding);
                            }
                        }
                        if has_stroke {
                            paint_masked_slice_strokes(
                                ct,
                                MaskedSliceStrokeArgs {
                                    base_scale: ctx.base_scale,
                                    closed_path: &s.fill_path,
                                    stroke_p,
                                    stroke_c: s.stroke_c,
                                    op_a: op_parent,
                                    op_b: s.op_c,
                                    p_geom: p_split,
                                    p_color: t_split,
                                },
                                |mask| {
                                    build_masked_rect_border_path(
                                        s.rect_p,
                                        s.radii_p,
                                        s.outer,
                                        mask.is_outer(),
                                    )
                                },
                            )?;
                        }
                    }
                }
                Ok(())
            })
        }
    }
}

/// Renders a `SplitTreemapCard` companion behind `DataPrimaryBody` with atomic fill+stroke fade
/// (`op_a = 0.0 -> op_card`) and `resolve_split_merge_clip` continuity.
pub(super) fn render_split_treemap_card(
    target: &mut RenderTarget<'_>,
    ctx: &SplitRenderCtx<'_>,
    card: &SplitTreemapCard,
) -> Result<(), F10Error> {
    let CanonicalSplitSides {
        ext_one,
        ext_many,
        pre_one,
        pre_many,
        p_split,
        t_split,
    } = ctx.canonical_sides(card.direction);
    let (Some(parent_grp), Some(card_grp)) = (
        ext_one.groups.get(card.parent_group_idx),
        ext_many.groups.get(card.card_group_idx),
    ) else {
        return Ok(());
    };
    let Some(card_geom) = single_rect_prim(card_grp) else {
        return Ok(());
    };

    let clip = resolve_split_merge_clip(
        parent_grp,
        &[card.card_group_idx],
        ext_many,
        pre_one,
        pre_many,
        ext_one.viewport_bbox,
        p_split,
    );
    let clip_opt = match clip {
        ResolvedGroupClip::Unclipped => None,
        ResolvedGroupClip::ClippedOut => return Ok(()),
        ResolvedGroupClip::Rect(r) => Some(r),
    };

    let rect_p = lerp_rect_edges_f64(
        card.parent_rect.to_xywh_f32(),
        card.card_rect.to_xywh_f32(),
        p_split,
    );
    if !rect_p[0].is_finite()
        || !rect_p[1].is_finite()
        || !rect_p[2].is_finite()
        || !rect_p[3].is_finite()
        || rect_p[2] <= 0.0
        || rect_p[3] <= 0.0
    {
        return Ok(());
    }
    let r_p = clamp_radius(
        lerp_f64(card.parent_radius, card_geom.radius, p_split) as f32,
        rect_p[2],
        rect_p[3],
    );
    let Some(path) = rounded_rect_path(rect_p[0], rect_p[1], rect_p[2], rect_p[3], r_p) else {
        return Ok(());
    };

    with_optional_clip_rect(target, clip_opt, |ct| {
        paint_morphed_path_surface(
            ct,
            ctx.base_scale,
            &path,
            PathSurfaceStyle {
                fill_a: card_geom.fill,
                stroke_a: card_geom.stroke,
                op_a: 0.0,
                fill_b: card_geom.fill,
                stroke_b: card_geom.stroke,
                op_b: card_grp.opacity,
                p_geom: p_split,
                p_color: t_split,
            },
        )
    })
}

/// Borrowed context for painting edge-tracked unmatched child or parent `Label`/`Backdrop` groups.
pub(super) struct TrackedLabelCtx<'a> {
    pub fonts: &'a FontSet,
    pub glyph_cache: &'a mut GlyphOutlineCache,
    pub scene: &'a ExtractedChartScene<'a>,
    pub pre_shaped: &'a [Option<PreShapedChartText>],
    pub p_geom: f64,
    pub p_color: f64,
}

#[inline]
fn clamped_edge_offset(base_rect: RectF64, cur_rect: RectF64, c_x: f64, c_y: f64) -> (f64, f64) {
    let bw = base_rect.x1 - base_rect.x0;
    let bh = base_rect.y1 - base_rect.y0;
    let u_x = if bw > 0.0 {
        ((c_x - base_rect.x0) / bw).clamp(0.0, 1.0)
    } else {
        0.5
    };
    let u_y = if bh > 0.0 {
        ((c_y - base_rect.y0) / bh).clamp(0.0, 1.0)
    } else {
        0.5
    };
    let dx = lerp_f64(cur_rect.x0, cur_rect.x1, u_x) - lerp_f64(base_rect.x0, base_rect.x1, u_x);
    let dy = lerp_f64(cur_rect.y0, cur_rect.y1, u_y) - lerp_f64(base_rect.y0, base_rect.y1, u_y);
    if dx.is_finite() && dy.is_finite() {
        (dx, dy)
    } else {
        (0.0, 0.0)
    }
}

fn geoms_page_bbox(geoms: &[ExtractedGeomPrim<'_>]) -> Option<[f32; 4]> {
    let mut acc = BboxAccum::new();
    for g in geoms {
        if let Some(b) = geom_prim_page_bbox(g) {
            acc.include_bbox(b);
        }
    }
    acc.finish()
}

struct EdgeTrackParams {
    base_rect: RectF64,
    cur_rect: RectF64,
    u_alpha: f64,
    has_leader: bool,
    paired_label_group_idx: Option<usize>,
}

fn paint_tracked_edge_group(
    target: &mut RenderTarget<'_>,
    ctx: &mut TrackedLabelCtx<'_>,
    group: &ChartGroup<'_>,
    params: EdgeTrackParams,
) -> Result<(), F10Error> {
    if !params.u_alpha.is_finite() || params.u_alpha <= 0.0 {
        return Ok(());
    }

    with_optional_clip_rect(target, group.clip_rect, |ct| {
        if !group.geoms.is_empty() {
            let eff_op = group.opacity * params.u_alpha;
            if eff_op.is_finite()
                && eff_op > 0.0
                && let Some(raw_bbox) = geoms_page_bbox(&group.geoms)
            {
                let (dx, dy) = if params.has_leader {
                    (0.0, 0.0)
                } else {
                    let paired_center = params
                        .paired_label_group_idx
                        .and_then(|idx| ctx.scene.groups.get(idx))
                        .and_then(|lbl_grp| lbl_grp.label_blocks.first())
                        .and_then(|lb| label_block_bounds(lb, ctx.pre_shaped))
                        .map(|(tight, _)| {
                            (
                                0.5 * (f64::from(tight[0]) + f64::from(tight[2])),
                                0.5 * (f64::from(tight[1]) + f64::from(tight[3])),
                            )
                        });
                    let (cx, cy) = paired_center.unwrap_or_else(|| {
                        (
                            0.5 * (f64::from(raw_bbox[0]) + f64::from(raw_bbox[2])),
                            0.5 * (f64::from(raw_bbox[1]) + f64::from(raw_bbox[3])),
                        )
                    });
                    clamped_edge_offset(params.base_rect, params.cur_rect, cx, cy)
                };

                let shifted_bbox = shift_bbox(raw_bbox, dx, dy);
                let draw_geoms = |lt: &mut RenderTarget<'_>| -> Result<(), F10Error> {
                    for g in &group.geoms {
                        let shifted_origin = ChartOrigin {
                            node_id: g.origin.node_id,
                            ox: g.origin.ox + dx,
                            oy: g.origin.oy + dy,
                        };
                        paint_geom_with_origin(lt, g.prim, shifted_origin)?;
                    }
                    Ok(())
                };
                if eff_op < 1.0 {
                    ct.with_opacity_layer(eff_op.clamp(0.0, 1.0) as f32, shifted_bbox, draw_geoms)?;
                } else {
                    draw_geoms(ct)?;
                }
            }
        }

        for lb in &group.label_blocks {
            let eff_op = lb.opacity * params.u_alpha;
            if !eff_op.is_finite() || eff_op <= 0.0 {
                continue;
            }
            let Some((tight_bbox, paint_bbox)) = label_block_bounds(lb, ctx.pre_shaped) else {
                continue;
            };
            let (dx, dy) = if params.has_leader {
                (0.0, 0.0)
            } else {
                let cx = 0.5 * (f64::from(tight_bbox[0]) + f64::from(tight_bbox[2]));
                let cy = 0.5 * (f64::from(tight_bbox[1]) + f64::from(tight_bbox[3]));
                clamped_edge_offset(params.base_rect, params.cur_rect, cx, cy)
            };
            let shifted_paint_bbox = shift_bbox(paint_bbox, dx, dy);
            let draw_leaves =
                |lt: &mut RenderTarget<'_>, gc: &mut GlyphOutlineCache| -> Result<(), F10Error> {
                    for leaf in &lb.leaves {
                        let shifted_origin = ChartOrigin {
                            node_id: leaf.origin.node_id,
                            ox: leaf.origin.ox + dx,
                            oy: leaf.origin.oy + dy,
                        };
                        let pre = ctx.pre_shaped.get(leaf.text_slot).and_then(Option::as_ref);
                        paint_chart_text(lt, ctx.fonts, gc, shifted_origin, leaf.text, pre)?;
                    }
                    Ok(())
                };
            if eff_op < 1.0 {
                ct.with_opacity_layer(eff_op.clamp(0.0, 1.0) as f32, shifted_paint_bbox, |lt| {
                    draw_leaves(lt, ctx.glyph_cache)
                })?;
            } else {
                draw_leaves(ct, ctx.glyph_cache)?;
            }
        }

        Ok(())
    })
}

/// Paints an unmatched child `Label` or `Backdrop` tracked to its splitting/merging slice,
/// returning `Ok(true)` if handled (including when `u_alpha == 0.0`).
pub(super) fn paint_tracked_child_group(
    target: &mut RenderTarget<'_>,
    ctx: &mut TrackedLabelCtx<'_>,
    group: &ChartGroup<'_>,
    tracked_map: &IndexMap<ChartTarget, TrackedChildRect>,
) -> Result<bool, F10Error> {
    match group.norm_part {
        NormalizedChartPart::Label | NormalizedChartPart::Backdrop => {}
        NormalizedChartPart::PrimaryBody
        | NormalizedChartPart::LollipopStem
        | NormalizedChartPart::Stroke
        | NormalizedChartPart::Connector
        | NormalizedChartPart::Marker
        | NormalizedChartPart::Arrowhead
        | NormalizedChartPart::Leader => return Ok(false),
    }
    let Some(tracked) = tracked_map.get(&group.target) else {
        return Ok(false);
    };
    let (p_split, t_split) = match tracked.direction {
        SplitDirection::Split => (ctx.p_geom, ctx.p_color),
        SplitDirection::Merge => (1.0 - ctx.p_geom, 1.0 - ctx.p_color),
    };
    let u_alpha =
        ((t_split - ANNOTATION_ENTER_START) / (1.0 - ANNOTATION_ENTER_START)).clamp(0.0, 1.0);
    let cur_rect = RectF64::lerp(tracked.start_rect, tracked.target_rect, p_split);

    paint_tracked_edge_group(
        target,
        ctx,
        group,
        EdgeTrackParams {
            base_rect: tracked.target_rect,
            cur_rect,
            u_alpha,
            has_leader: tracked.has_leader,
            paired_label_group_idx: tracked.paired_label_group_idx,
        },
    )?;
    Ok(true)
}

/// Paints an unmatched parent `Label` or `Backdrop` tracked from `parent_rect` toward
/// `children_union_rect`, returning `Ok(true)` if handled (including when `u_alpha == 0.0`).
pub(super) fn paint_tracked_parent_group(
    target: &mut RenderTarget<'_>,
    ctx: &mut TrackedLabelCtx<'_>,
    group: &ChartGroup<'_>,
    tracked_map: &IndexMap<ChartTarget, TrackedParentLabel>,
) -> Result<bool, F10Error> {
    match group.norm_part {
        NormalizedChartPart::Label | NormalizedChartPart::Backdrop => {}
        NormalizedChartPart::PrimaryBody
        | NormalizedChartPart::LollipopStem
        | NormalizedChartPart::Stroke
        | NormalizedChartPart::Connector
        | NormalizedChartPart::Marker
        | NormalizedChartPart::Arrowhead
        | NormalizedChartPart::Leader => return Ok(false),
    }
    let Some(tracked) = tracked_map.get(&group.target) else {
        return Ok(false);
    };
    let (p_split, t_split) = match tracked.direction {
        SplitDirection::Split => (ctx.p_geom, ctx.p_color),
        SplitDirection::Merge => (1.0 - ctx.p_geom, 1.0 - ctx.p_color),
    };
    let u_alpha = (1.0 - t_split / ANNOTATION_EXIT_END).clamp(0.0, 1.0);
    let cur_rect = RectF64::lerp(tracked.parent_rect, tracked.children_union_rect, p_split);

    paint_tracked_edge_group(
        target,
        ctx,
        group,
        EdgeTrackParams {
            base_rect: tracked.parent_rect,
            cur_rect,
            u_alpha,
            has_leader: tracked.has_leader,
            paired_label_group_idx: tracked.paired_label_group_idx,
        },
    )?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::charts::{
        BarSeriesInput, CartesianChrome, DivergingFootballFieldRangeInput, FootballFieldInput,
        FootballFieldRangeInput, GroupedBarsInput, GroupedTreemapInput, HorizontalBarsInput,
        PieInput, PieSliceInput, SankeyInput, SankeyLinkInput, SankeyNodeInput, SankeyStageInput,
        ScatterInput, ScatterPointInput, ScatterSeriesInput, StackedAreaInput,
        StackedHorizontalBarsInput, StackedTimelineBarsInput, TimelineBarsInput, TreemapGroupInput,
        TreemapInput, TreemapItemInput, ValueLabelMode, VarianceBridgeInput,
        VarianceBridgeStepInput, XyChrome,
    };
    use crate::spec::{
        BarStyle, BridgeStepKind, EndLabelMode, NumericScaleKind, SegmentLabelMode,
        TreemapLabelMode, TreemapPercentBase, TreemapSort,
    };

    fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> RectF64 {
        RectF64 { x0, y0, x1, y1 }
    }

    fn assert_sat_disjoint_all_p(slices: &[RectSplitSlice]) {
        for step in 0..=100 {
            let p = (step as f64) / 100.0;
            for (i, si) in slices.iter().enumerate() {
                let ri = RectF64::lerp(si.start_rect, si.target_rect, p);
                for (j, sj) in slices.iter().enumerate().skip(i + 1) {
                    let rj = RectF64::lerp(sj.start_rect, sj.target_rect, p);
                    let overlap_x = ri.x1.min(rj.x1) - ri.x0.max(rj.x0);
                    let overlap_y = ri.y1.min(rj.y1) - ri.y0.max(rj.y0);
                    assert!(
                        overlap_x <= GUILLOTINE_EPS_PT + 1e-9
                            || overlap_y <= GUILLOTINE_EPS_PT + 1e-9,
                        "SAT disjointness violated at p={p} between slices {i} ({ri:?}) and {j} ({rj:?}): ox={overlap_x}, oy={overlap_y}"
                    );
                }
            }
        }
    }

    fn assert_gapless_tiling(parent: RectF64, slices: &[RectSplitSlice]) {
        let mut area_sum = 0.0_f64;
        for s in slices {
            let r = s.start_rect;
            assert!(r.x0 >= parent.x0 - 1e-9 && r.x1 <= parent.x1 + 1e-9);
            assert!(r.y0 >= parent.y0 - 1e-9 && r.y1 <= parent.y1 + 1e-9);
            assert!(r.width() >= 0.0 && r.height() >= 0.0);
            area_sum += r.area();
        }
        assert!(
            (area_sum - parent.area()).abs() <= 1e-6,
            "start_rect area sum {area_sum} != parent area {}",
            parent.area()
        );
        for (i, si) in slices.iter().enumerate() {
            let a = si.start_rect;
            for (j, sj) in slices.iter().enumerate().skip(i + 1) {
                let b = sj.start_rect;
                let ox = (a.x1.min(b.x1) - a.x0.max(b.x0)).max(0.0);
                let oy = (a.y1.min(b.y1) - a.y0.max(b.y0)).max(0.0);
                assert!(
                    ox * oy <= 1e-9,
                    "start_rect overlap between {i} ({a:?}) and {j} ({b:?})"
                );
            }
        }
    }

    #[test]
    fn rgp_stacked_vertical_satisfies_sat_and_proportional_heights() {
        let parent = rect(100.0, 50.0, 140.0, 250.0);
        // Touching vertical segments with slight f32-like ULP overlap (0.0005pt)
        let targets = vec![
            (2, rect(100.0, 190.0, 140.0, 250.0)),    // h = 60
            (1, rect(100.0, 130.0, 140.0, 190.0005)), // h = 60
            (0, rect(100.0, 10.0, 140.0, 130.0004)),  // h = 120
        ];
        let (slices, all_guillotine) = partition_rect(parent, &targets, Some(CutAxis::Y));
        assert!(all_guillotine);
        assert_eq!(slices.len(), 3);
        // Sorted by resting child_group_idx: 0, 1, 2
        assert_eq!(
            slices.iter().map(|s| s.child_group_idx).collect::<Vec<_>>(),
            vec![0, 1, 2]
        );
        assert_gapless_tiling(parent, &slices);
        assert_sat_disjoint_all_p(&slices);
        // Child 0 (top, h=120 -> 50% of 240) gets top 100pt of parent [50..150]
        assert!((slices[0].start_rect.y0 - 50.0).abs() < 1e-3);
        assert!((slices[0].start_rect.y1 - 150.0).abs() < 1e-3);
        assert!(slices[0].outer.top && !slices[0].outer.bottom);
        assert!(!slices[1].outer.top && !slices[1].outer.bottom);
        assert!(!slices[2].outer.top && slices[2].outer.bottom);
    }

    #[test]
    fn rgp_diverging_grouped_bars_prefers_x_cut_into_equal_strips() {
        let parent = rect(100.0, 60.0, 140.0, 200.0);
        // Diverging 2-series cluster: +60 above baseline y=150, -40 below baseline y=150.
        // Both X and Y have valid cuts, so preferred CutAxis::X MUST win over Y.
        let targets = vec![
            (0, rect(96.0, 90.0, 118.0, 150.0)),   // width 22
            (1, rect(122.0, 150.0, 144.0, 190.0)), // width 22
        ];
        let (slices, all_guillotine) = partition_rect(parent, &targets, Some(CutAxis::X));
        assert!(all_guillotine);
        assert_gapless_tiling(parent, &slices);
        assert_sat_disjoint_all_p(&slices);
        // Must slice along X into equal 20pt vertical strips [100..120] and [120..140].
        assert!((slices[0].start_rect.x0 - 100.0).abs() < 1e-9);
        assert!((slices[0].start_rect.x1 - 120.0).abs() < 1e-9);
        assert!((slices[0].start_rect.y0 - 60.0).abs() < 1e-9);
        assert!((slices[0].start_rect.y1 - 200.0).abs() < 1e-9);
        assert!((slices[1].start_rect.x0 - 120.0).abs() < 1e-9);
        assert!((slices[1].start_rect.x1 - 140.0).abs() < 1e-9);
    }

    #[test]
    fn rgp_squarified_treemap_and_axis2_satisfy_sat_all_p() {
        let parent = rect(20.0, 20.0, 220.0, 180.0);
        // 2x2-like squarified layout with 1.5pt interior tile_gap
        let targets = vec![
            (3, rect(20.0, 20.0, 119.25, 178.0)),
            (1, rect(120.75, 20.0, 220.0, 98.25)),
            (2, rect(120.75, 99.75, 169.625, 178.0)),
            (0, rect(171.125, 99.75, 220.0, 178.0)),
        ];
        let (slices, all_guillotine) = partition_rect(parent, &targets, None);
        assert!(all_guillotine);
        assert_gapless_tiling(parent, &slices);
        assert_sat_disjoint_all_p(&slices);
        assert_eq!(
            slices.iter().map(|s| s.child_group_idx).collect::<Vec<_>>(),
            vec![0, 1, 2, 3]
        );

        // Axis 2: 4 bars across Q1..Q4 on X
        let axis2_targets = vec![
            (10, rect(40.0, 100.0, 70.0, 200.0)),
            (11, rect(110.0, 80.0, 140.0, 200.0)),
            (12, rect(180.0, 120.0, 210.0, 200.0)),
            (13, rect(250.0, 60.0, 280.0, 200.0)),
        ];
        let (a2_slices, a2_guil) = partition_rect(parent, &axis2_targets, Some(CutAxis::X));
        assert!(a2_guil);
        assert_gapless_tiling(parent, &a2_slices);
        assert_sat_disjoint_all_p(&a2_slices);
    }

    #[test]
    fn sub_millipoint_overlapping_slivers_never_falsely_split() {
        // Two identical 0.0004pt slivers starting at the exact same x0=10.0
        let targets = vec![
            (0, rect(10.0, 20.0, 10.0004, 80.0)),
            (1, rect(10.0, 20.0, 10.0004, 80.0)),
        ];
        assert!(find_guillotine_bands(&targets, &[0, 1], CutAxis::X).is_none());
        assert!(find_guillotine_bands(&targets, &[0, 1], CutAxis::Y).is_none());

        let parent = rect(0.0, 0.0, 40.0, 80.0);
        let (slices, all_guillotine) = partition_rect(parent, &targets, None);
        assert!(
            !all_guillotine,
            "identical slivers must use KD-tree fallback"
        );
        assert_gapless_tiling(parent, &slices);
    }

    #[test]
    fn degenerate_single_child_and_kdtree_fallback_preserve_order_and_tiling() {
        let parent = rect(10.0, 20.0, 90.0, 120.0);
        let single = vec![(7, rect(30.0, 40.0, 110.0, 140.0))];
        let (slices_1, guil_1) = partition_rect(parent, &single, Some(CutAxis::Y));
        assert!(guil_1);
        assert_eq!(slices_1.len(), 1);
        assert_eq!(slices_1[0].child_group_idx, 7);
        assert_eq!(slices_1[0].start_rect, parent);
        assert_eq!(slices_1[0].outer, OuterEdges::ALL);

        // Pinwheel / overlapping scatter squares with no valid X or Y guillotine cut
        let overlapping = vec![
            (9, rect(50.0, 50.0, 70.0, 70.0)),
            (2, rect(55.0, 52.0, 75.0, 72.0)),
            (5, rect(52.0, 58.0, 72.0, 78.0)),
        ];
        let (kd_slices, kd_guil) = partition_rect(parent, &overlapping, None);
        assert!(!kd_guil);
        assert_gapless_tiling(parent, &kd_slices);
        assert_eq!(
            kd_slices
                .iter()
                .map(|s| s.child_group_idx)
                .collect::<Vec<_>>(),
            vec![2, 5, 9]
        );
    }

    #[test]
    fn chart_level_role_and_ambiguity_guards_are_exhaustive() {
        let ff_uniform_bar = ChartRenderSpec::FootballField(FootballFieldInput {
            style: FootballFieldStyle::Bar,
            mode: FootballFieldMode::Uniform {
                ranges: vec![FootballFieldRangeInput {
                    label: "DCF".to_owned(),
                    low: 10.0,
                    high: 20.0,
                    midpoint: None,
                    color: None,
                }],
                bar_color: None,
                range_label: None,
            },
            midpoint_color: None,
            midpoint_label: None,
            axis_label: None,
            value_fmt: None,
            x_lim: None,
            domain_mode: None,
            show_values: false,
            legend_loc: None,
            legend_ncol: None,
            chrome: CartesianChrome::default(),
            marks: Vec::new(),
        });
        assert_eq!(chart_level_role(&ff_uniform_bar), ChartLevelRole::OneLevel);

        let ff_diverging = ChartRenderSpec::FootballField(FootballFieldInput {
            style: FootballFieldStyle::Bar,
            mode: FootballFieldMode::Diverging {
                ranges: vec![DivergingFootballFieldRangeInput {
                    label: "DCF".to_owned(),
                    low: 10.0,
                    high: 20.0,
                    midpoint: 15.0,
                    low_color: None,
                    high_color: None,
                }],
                low_color: None,
                high_color: None,
                low_label: None,
                high_label: None,
            },
            midpoint_color: None,
            midpoint_label: None,
            axis_label: None,
            value_fmt: None,
            x_lim: None,
            domain_mode: None,
            show_values: false,
            legend_loc: None,
            legend_ncol: None,
            chrome: CartesianChrome::default(),
            marks: Vec::new(),
        });
        assert_eq!(chart_level_role(&ff_diverging), ChartLevelRole::NonSplit);

        let ff_dumbbell = ChartRenderSpec::FootballField(FootballFieldInput {
            style: FootballFieldStyle::Dumbbell,
            mode: FootballFieldMode::Uniform {
                ranges: Vec::new(),
                bar_color: None,
                range_label: None,
            },
            midpoint_color: None,
            midpoint_label: None,
            axis_label: None,
            value_fmt: None,
            x_lim: None,
            domain_mode: None,
            show_values: false,
            legend_loc: None,
            legend_ncol: None,
            chrome: CartesianChrome::default(),
            marks: Vec::new(),
        });
        assert_eq!(chart_level_role(&ff_dumbbell), ChartLevelRole::NonSplit);

        let sankey = ChartRenderSpec::Sankey(SankeyInput {
            stages: vec![
                SankeyStageInput {
                    label: None,
                    nodes: vec![SankeyNodeInput {
                        id: "a".to_owned(),
                        label: "A".to_owned(),
                        color: None,
                        value: None,
                    }],
                },
                SankeyStageInput {
                    label: None,
                    nodes: vec![SankeyNodeInput {
                        id: "b".to_owned(),
                        label: "B".to_owned(),
                        color: None,
                        value: None,
                    }],
                },
            ],
            links: vec![SankeyLinkInput {
                source: "a".to_owned(),
                target: "b".to_owned(),
                value: 10.0,
                color: None,
            }],
            value_fmt: None,
            percent_fmt: None,
            node_labels: crate::spec::SankeyNodeLabelMode::Name,
            link_color_mode: crate::spec::SankeyLinkColorMode::Source,
            fill_opacity: None,
        });
        assert_eq!(chart_level_role(&sankey), ChartLevelRole::NonSplit);

        let stacked_area = ChartRenderSpec::StackedArea(StackedAreaInput {
            categories: vec!["Q1".to_owned(), "Q2".to_owned()],
            series: Vec::new(),
            forecast_start: None,
            axis_label: None,
            value_fmt: None,
            y_lim: None,
            stack_mode: crate::spec::StackMode::Absolute,
            fill_opacity: None,
            end_labels: EndLabelMode::None,
            category_tick_step: None,
            legend_loc: None,
            legend_ncol: None,
            chrome: CartesianChrome::default(),
            marks: Vec::new(),
        });
        assert_eq!(chart_level_role(&stacked_area), ChartLevelRole::NonSplit);

        let pie = ChartRenderSpec::Pie(PieInput {
            slices: vec![PieSliceInput {
                label: "A".to_owned(),
                value: 10.0,
                color: None,
            }],
            value_fmt: None,
            percent_fmt: None,
            slice_labels: crate::spec::SliceLabelMode::None,
            label_placement: crate::spec::SliceLabelPlacement::Auto,
            legend_loc: None,
            legend_ncol: None,
        });
        assert_eq!(chart_level_role(&pie), ChartLevelRole::OneLevel);

        let bridge = ChartRenderSpec::VarianceBridge(VarianceBridgeInput {
            steps: vec![VarianceBridgeStepInput {
                label: "Start".to_owned(),
                kind: BridgeStepKind::Total,
                value: 10.0,
                color: None,
                value_label: None,
            }],
            total_color: None,
            positive_color: None,
            negative_color: None,
            total_label: None,
            positive_label: None,
            negative_label: None,
            axis_label: None,
            value_fmt: None,
            y_lim: None,
            value_label_mode: ValueLabelMode::None,
            category_tick_step: None,
            legend_loc: None,
            legend_ncol: None,
            chrome: CartesianChrome::default(),
            marks: Vec::new(),
        });
        assert_eq!(chart_level_role(&bridge), ChartLevelRole::OneLevel);

        let timeline = ChartRenderSpec::TimelineBars(TimelineBarsInput {
            style: BarStyle::Bar,
            categories: vec!["Q1".to_owned()],
            values: vec![10.0],
            forecast_start: None,
            actual_color: None,
            forecast_color: None,
            actual_label: None,
            forecast_label: None,
            highlights: Vec::new(),
            axis_label: None,
            value_fmt: None,
            y_lim: None,
            value_label_mode: ValueLabelMode::None,
            value_labels: None,
            category_tick_step: None,
            legend_loc: None,
            legend_ncol: None,
            chrome: CartesianChrome::default(),
            marks: Vec::new(),
        });
        assert_eq!(chart_level_role(&timeline), ChartLevelRole::OneLevel);

        let hbars = ChartRenderSpec::HorizontalBars(HorizontalBarsInput {
            style: BarStyle::Bar,
            categories: vec!["A".to_owned()],
            values: vec![10.0],
            color_mode: crate::spec::BarColorMode::Uniform,
            highlight_index: None,
            bar_color: None,
            positive_color: None,
            negative_color: None,
            highlight_color: None,
            bar_label: None,
            positive_label: None,
            negative_label: None,
            highlight_label: None,
            axis_label: None,
            value_fmt: None,
            x_lim: None,
            value_label_mode: ValueLabelMode::None,
            value_labels: None,
            legend_loc: None,
            legend_ncol: None,
            chrome: CartesianChrome::default(),
            marks: Vec::new(),
        });
        assert_eq!(chart_level_role(&hbars), ChartLevelRole::OneLevel);

        let tm = ChartRenderSpec::Treemap(TreemapInput {
            items: vec![TreemapItemInput {
                label: "US".to_owned(),
                value: 10.0,
                color: None,
            }],
            sort: TreemapSort::Descending,
            value_fmt: None,
            percent_fmt: None,
            tile_labels: TreemapLabelMode::None,
            legend_loc: None,
            legend_ncol: None,
        });
        assert_eq!(chart_level_role(&tm), ChartLevelRole::OneLevel);

        // Duplicate group names rejected on Axis 1; intra-group duplicate item rejected on Axis 2;
        // cross-group same item name remains valid on Axis 2.
        let gtm = ChartRenderSpec::GroupedTreemap(GroupedTreemapInput {
            groups: vec![
                TreemapGroupInput {
                    label: "US".to_owned(),
                    items: vec![
                        TreemapItemInput {
                            label: "Cloud".to_owned(),
                            value: 10.0,
                            color: None,
                        },
                        TreemapItemInput {
                            label: "Dup".to_owned(),
                            value: 5.0,
                            color: None,
                        },
                        TreemapItemInput {
                            label: "Dup".to_owned(),
                            value: 5.0,
                            color: None,
                        },
                    ],
                    color: None,
                },
                TreemapGroupInput {
                    label: "US".to_owned(),
                    items: vec![TreemapItemInput {
                        label: "Cloud".to_owned(),
                        value: 15.0,
                        color: None,
                    }],
                    color: None,
                },
            ],
            tiling: TreemapTiling::Squarified,
            sort: TreemapSort::Descending,
            value_fmt: None,
            percent_fmt: None,
            tile_labels: TreemapLabelMode::None,
            tile_percent_base: TreemapPercentBase::Total,
            group_labels: TreemapLabelMode::None,
            show_group_totals: false,
            legend_loc: None,
            legend_ncol: None,
        });
        let amb_p = collect_ambiguous_parent_keys(&gtm);
        let amb_a2 = collect_ambiguous_axis2_keys(&gtm);
        assert!(amb_p.contains("US"));
        assert!(amb_a2.contains("Dup"));
        assert!(!amb_a2.contains("Cloud"));

        // Duplicate categories on StackedTimelineBars block Axis 1 for that category,
        // while unambiguous series remain valid on Axis 2.
        let stacked_dup_cat = ChartRenderSpec::StackedTimelineBars(StackedTimelineBarsInput {
            categories: vec!["Q1".to_owned(), "Q1".to_owned(), "Q2".to_owned()],
            series: vec![
                BarSeriesInput {
                    name: "Enterprise".to_owned(),
                    values: vec![10.0, 20.0, 30.0],
                    color: None,
                    value_labels: None,
                },
                BarSeriesInput {
                    name: "SMB".to_owned(),
                    values: vec![5.0, 5.0, 5.0],
                    color: None,
                    value_labels: None,
                },
                BarSeriesInput {
                    name: "SMB".to_owned(),
                    values: vec![2.0, 2.0, 2.0],
                    color: None,
                    value_labels: None,
                },
            ],
            forecast_start: None,
            axis_label: None,
            value_fmt: None,
            y_lim: None,
            show_totals: false,
            total_labels: None,
            segment_labels: SegmentLabelMode::None,
            end_labels: EndLabelMode::None,
            category_tick_step: None,
            legend_loc: None,
            legend_ncol: None,
            chrome: CartesianChrome::default(),
            marks: Vec::new(),
        });
        let amb_sp = collect_ambiguous_parent_keys(&stacked_dup_cat);
        let amb_sa2 = collect_ambiguous_axis2_keys(&stacked_dup_cat);
        assert!(amb_sp.contains("Q1"));
        assert!(!amb_sp.contains("Q2"));
        assert!(amb_sa2.contains("SMB"));
        assert!(!amb_sa2.contains("Enterprise"));
        assert_eq!(
            axis2_series_key(
                &stacked_dup_cat,
                &ChartTarget::StackedSegment {
                    category_index: 0,
                    series_index: 0,
                },
                &amb_sa2,
            ),
            Some("Enterprise")
        );
        assert_eq!(
            axis2_series_key(
                &stacked_dup_cat,
                &ChartTarget::StackedSegment {
                    category_index: 0,
                    series_index: 1,
                },
                &amb_sa2,
            ),
            None
        );

        // Multi-series scatter: unlabeled points still resolve Axis 1 parent_group_key,
        // while duplicate series names are rejected.
        let scatter_multi = ChartRenderSpec::Scatter(ScatterInput {
            series: vec![
                ScatterSeriesInput {
                    name: "Alpha".to_owned(),
                    points: vec![
                        ScatterPointInput {
                            x: 1.0,
                            y: 2.0,
                            label: None,
                        },
                        ScatterPointInput {
                            x: 2.0,
                            y: 3.0,
                            label: Some("P1".to_owned()),
                        },
                    ],
                    color: None,
                    shape: None,
                },
                ScatterSeriesInput {
                    name: "Dup".to_owned(),
                    points: vec![ScatterPointInput {
                        x: 3.0,
                        y: 4.0,
                        label: None,
                    }],
                    color: None,
                    shape: None,
                },
                ScatterSeriesInput {
                    name: "Dup".to_owned(),
                    points: vec![ScatterPointInput {
                        x: 4.0,
                        y: 5.0,
                        label: None,
                    }],
                    color: None,
                    shape: None,
                },
            ],
            x_axis_label: None,
            y_axis_label: None,
            x_value_fmt: None,
            y_value_fmt: None,
            x_lim: None,
            y_lim: None,
            x_domain_mode: None,
            y_domain_mode: None,
            x_scale: NumericScaleKind::Linear,
            y_scale: NumericScaleKind::Linear,
            legend_loc: None,
            legend_ncol: None,
            chrome: XyChrome::default(),
            marks: Vec::new(),
        });
        assert_eq!(chart_level_role(&scatter_multi), ChartLevelRole::TwoLevel);
        let amb_sc = collect_ambiguous_parent_keys(&scatter_multi);
        assert!(amb_sc.contains("Dup"));
        assert!(!amb_sc.contains("Alpha"));
        assert_eq!(
            parent_group_key(
                &scatter_multi,
                &ChartTarget::XyPoint {
                    series_index: 0,
                    point_index: 0,
                },
                &amb_sc,
            ),
            Some("Alpha")
        );
        assert_eq!(
            parent_group_key(
                &scatter_multi,
                &ChartTarget::XyPoint {
                    series_index: 1,
                    point_index: 0,
                },
                &amb_sc,
            ),
            None
        );

        // Preferred cut axes across Axis 1 and Axis 2
        let gbars = ChartRenderSpec::GroupedBars(GroupedBarsInput {
            categories: Vec::new(),
            series: Vec::new(),
            axis_label: None,
            value_fmt: None,
            y_lim: None,
            value_label_mode: ValueLabelMode::None,
            category_tick_step: None,
            legend_loc: None,
            legend_ncol: None,
            chrome: CartesianChrome::default(),
            marks: Vec::new(),
        });
        let shbars = ChartRenderSpec::StackedHorizontalBars(StackedHorizontalBarsInput {
            categories: Vec::new(),
            series: Vec::new(),
            axis_label: None,
            value_fmt: None,
            x_lim: None,
            show_totals: false,
            total_labels: None,
            segment_labels: SegmentLabelMode::None,
            legend_loc: None,
            legend_ncol: None,
            chrome: CartesianChrome::default(),
            marks: Vec::new(),
        });
        assert_eq!(
            preferred_cut_axis(&gbars, SplitAxisMode::Axis1ParentGroup),
            Some(CutAxis::X)
        );
        assert_eq!(
            preferred_cut_axis(&gbars, SplitAxisMode::Axis2SeriesExpansion),
            Some(CutAxis::X)
        );
        assert_eq!(
            preferred_cut_axis(&stacked_dup_cat, SplitAxisMode::Axis1ParentGroup),
            Some(CutAxis::Y)
        );
        assert_eq!(
            preferred_cut_axis(&stacked_dup_cat, SplitAxisMode::Axis2SeriesExpansion),
            Some(CutAxis::X)
        );
        assert_eq!(
            preferred_cut_axis(&shbars, SplitAxisMode::Axis1ParentGroup),
            Some(CutAxis::X)
        );
        assert_eq!(
            preferred_cut_axis(&shbars, SplitAxisMode::Axis2SeriesExpansion),
            Some(CutAxis::Y)
        );
    }

    #[test]
    fn masked_border_path_merges_cyclic_runs_and_partitions_perimeter() {
        let r = rect(10.0, 20.0, 50.0, 80.0);
        let top_outer = OuterEdges {
            left: true,
            right: true,
            top: true,
            bottom: false,
        };
        let outer_sharp = build_masked_rect_border_path(r, [0.0; 4], top_outer, true).unwrap();
        let inner_sharp = build_masked_rect_border_path(r, [0.0; 4], top_outer, false).unwrap();
        // Top+Left+Right wraps Left -> Top -> Right into ONE single open subpath (1 Move verb).
        let outer_moves = outer_sharp
            .segments()
            .filter(|s| matches!(s, tiny_skia::PathSegment::MoveTo(_)))
            .count();
        assert_eq!(
            outer_moves, 1,
            "outer path must merge Left-Top-Right into 1 subpath"
        );
        let inner_moves = inner_sharp
            .segments()
            .filter(|s| matches!(s, tiny_skia::PathSegment::MoveTo(_)))
            .count();
        assert_eq!(inner_moves, 1, "inner path must be 1 bottom-edge subpath");

        // All outer -> closed loop; complement -> None.
        let full_outer = build_masked_rect_border_path(r, [4.0; 4], OuterEdges::ALL, true).unwrap();
        assert!(
            full_outer
                .segments()
                .any(|s| matches!(s, tiny_skia::PathSegment::Close))
        );
        assert!(build_masked_rect_border_path(r, [4.0; 4], OuterEdges::ALL, false).is_none());

        // Middle vertical slice (left & right outer only): 2 outer subpaths, 2 inner subpaths.
        let mid_outer = OuterEdges {
            left: true,
            right: true,
            top: false,
            bottom: false,
        };
        let mid_o = build_masked_rect_border_path(r, [2.0; 4], mid_outer, true).unwrap();
        let mid_i = build_masked_rect_border_path(r, [2.0; 4], mid_outer, false).unwrap();
        assert_eq!(
            mid_o
                .segments()
                .filter(|s| matches!(s, tiny_skia::PathSegment::MoveTo(_)))
                .count(),
            2
        );
        assert_eq!(
            mid_i
                .segments()
                .filter(|s| matches!(s, tiny_skia::PathSegment::MoveTo(_)))
                .count(),
            2
        );
    }

    fn test_origin() -> ChartOrigin {
        ChartOrigin {
            node_id: crate::id::NodeId::new(0),
            ox: 20.0,
            oy: 30.0,
        }
    }

    fn make_pt(v: f32) -> Pt {
        Pt::new("test", v).unwrap()
    }

    fn make_point(x: f64, y: f64) -> Point {
        Point {
            x: make_pt(x as f32),
            y: make_pt(y as f32),
        }
    }

    fn push_test_arc(cmds: &mut Vec<PathCommand>, cx: f64, cy: f64, r: f64, a0: f64, a1: f64) {
        let frac_pi_2 = std::f64::consts::FRAC_PI_2;
        let mut stops = vec![a0];
        if a1 > a0 {
            let mut k = (a0 / frac_pi_2).floor() as i64 + 1;
            while (k as f64) * frac_pi_2 <= a0 + 1e-12 {
                k += 1;
            }
            while (k as f64) * frac_pi_2 < a1 - 1e-12 {
                stops.push((k as f64) * frac_pi_2);
                k += 1;
            }
        } else {
            let mut k = (a0 / frac_pi_2).ceil() as i64 - 1;
            while (k as f64) * frac_pi_2 >= a0 - 1e-12 {
                k -= 1;
            }
            while (k as f64) * frac_pi_2 > a1 + 1e-12 {
                stops.push((k as f64) * frac_pi_2);
                k -= 1;
            }
        }
        stops.push(a1);
        for w in stops.windows(2) {
            let (t0, t1) = (w[0], w[1]);
            let delta = t1 - t0;
            let alpha = (4.0 / 3.0) * (0.25 * delta).tan();
            let (c0, s0) = (t0.cos(), t0.sin());
            let (c1, s1) = (t1.cos(), t1.sin());
            let (p0x, p0y) = (cx + r * c0, cy + r * s0);
            let (p3x, p3y) = (cx + r * c1, cy + r * s1);
            cmds.push(PathCommand::CubicTo {
                ctrl1: make_point(p0x - r * alpha * s0, p0y + r * alpha * c0),
                ctrl2: make_point(p3x + r * alpha * s1, p3y - r * alpha * c1),
                to: make_point(p3x, p3y),
            });
        }
    }

    fn make_pie_wedge_cmds(cx: f64, cy: f64, r: f64, a0: f64, a1: f64) -> Vec<PathCommand> {
        let mut cmds = vec![
            PathCommand::MoveTo(make_point(cx, cy)),
            PathCommand::LineTo(make_point(cx + r * a0.cos(), cy + r * a0.sin())),
        ];
        push_test_arc(&mut cmds, cx, cy, r, a0, a1);
        cmds.push(PathCommand::Close);
        cmds
    }

    fn make_donut_wedge_cmds(
        cx: f64,
        cy: f64,
        r_outer: f64,
        r_inner: f64,
        a0: f64,
        a1: f64,
    ) -> Vec<PathCommand> {
        let mut cmds = vec![PathCommand::MoveTo(make_point(
            cx + r_outer * a0.cos(),
            cy + r_outer * a0.sin(),
        ))];
        push_test_arc(&mut cmds, cx, cy, r_outer, a0, a1);
        cmds.push(PathCommand::LineTo(make_point(
            cx + r_inner * a1.cos(),
            cy + r_inner * a1.sin(),
        )));
        push_test_arc(&mut cmds, cx, cy, r_inner, a1, a0);
        cmds.push(PathCommand::Close);
        cmds
    }

    fn make_hollow_donut_cmds(cx: f64, cy: f64, r_outer: f64, r_inner: f64) -> Vec<PathCommand> {
        let start = -std::f64::consts::FRAC_PI_2;
        let mut cmds = vec![PathCommand::MoveTo(make_point(cx, cy - r_outer))];
        push_test_arc(
            &mut cmds,
            cx,
            cy,
            r_outer,
            start,
            3.0 * std::f64::consts::FRAC_PI_2,
        );
        cmds.push(PathCommand::Close);
        cmds.push(PathCommand::MoveTo(make_point(cx, cy - r_inner)));
        push_test_arc(
            &mut cmds,
            cx,
            cy,
            r_inner,
            start,
            -5.0 * std::f64::consts::FRAC_PI_2,
        );
        cmds.push(PathCommand::Close);
        cmds
    }

    fn make_dummy_child(idx: usize, r: RectF64) -> SampledSplitChild {
        let corners = [(r.x0, r.y0), (r.x1, r.y0), (r.x1, r.y1), (r.x0, r.y1)];
        let pts = crate::compiler::emit::raster::contour::resample_closed_polygon(
            &corners,
            CONTOUR_SAMPLE_COUNT,
        )
        .unwrap();
        SampledSplitChild {
            child_group_idx: idx,
            target_points: pts,
            target_bbox: r,
            area: r.area(),
            fill_c: Some(Rgba {
                r: 37,
                g: 99,
                b: 235,
                a: 255,
            }),
            stroke_c: None,
            op_c: 1.0,
        }
    }

    #[test]
    fn polar_wedge_parsers_handle_tiny_semicircle_reflex_and_hollow_ring() {
        let origin = test_origin();
        let fill = Some(Rgba {
            r: 37,
            g: 99,
            b: 235,
            a: 255,
        });
        let stroke = Some(ChartStroke {
            color: Rgba {
                r: 255,
                g: 255,
                b: 255,
                a: 255,
            },
            width: Pt::positive("w", 1.5).unwrap(),
            style: crate::spec::StrokeStyle::Solid,
        });
        let start = -std::f64::consts::FRAC_PI_2;
        let children = vec![
            make_dummy_child(0, rect(10.0, 10.0, 50.0, 40.0)),
            make_dummy_child(1, rect(10.0, 50.0, 50.0, 110.0)),
            make_dummy_child(2, rect(10.0, 120.0, 50.0, 150.0)),
        ];

        // 1. Multi-slice PieWedge across < 1 deg (0.5°), 90°, 180°, 270°, and 359°.
        for deg in [0.5_f64, 90.0, 180.0, 270.0, 359.0] {
            let sweep = deg.to_radians();
            let cmds = make_pie_wedge_cmds(80.0, 70.0, 55.0, start, start + sweep);
            let parsed = parse_pie_wedge_parent(origin, &cmds, fill, stroke)
                .unwrap_or_else(|| panic!("PieWedge {deg}° must parse"));
            let ParsedSplitParent::PieWedge {
                center,
                v_start,
                v_mid,
                ..
            } = &parsed
            else {
                panic!("expected PieWedge");
            };
            assert!((center.0 - 100.0).abs() < 1e-3 && (center.1 - 100.0).abs() < 1e-3);
            let dot = v_start.0 * v_mid.0 + v_start.1 * v_mid.1;
            if deg <= 180.0 {
                assert!(dot >= -1e-6, "PieWedge {deg}° dot={dot} must be minor/semi");
            } else {
                assert!(dot < -1e-6, "PieWedge {deg}° dot={dot} must be reflex");
            }
            let slices = slice_parent_into_contours(&parsed, &children, None)
                .unwrap_or_else(|| panic!("PieWedge {deg}° must slice"));
            assert_eq!(slices.len(), 3);
            let total_area: f64 = slices.iter().map(|s| signed_area(&s.start_points)).sum();
            let expected_area = 0.5 * 55.0 * 55.0 * sweep;
            assert!(
                (total_area - expected_area).abs() < expected_area * 0.02 + 0.5,
                "PieWedge {deg}° sliced area sum {total_area} vs expected {expected_area}"
            );
            // Middle slice has zero outer radials (only outer arc is outer), end slices have 1 outer radial each.
            for s in &slices {
                assert_eq!(s.start_points.len(), CONTOUR_SAMPLE_COUNT);
                assert!(has_non_degenerate_area(&s.start_points));
                assert!(s.edge_is_outer.iter().any(|&f| f));
                assert!(s.edge_is_outer.iter().any(|&f| !f));
            }
        }

        // 2. Multi-slice DonutWedge across < 1 deg (0.5°), exact 180° (no collinear singularity!), 270°, 359°.
        for deg in [0.5_f64, 180.0, 270.0, 359.0] {
            let sweep = deg.to_radians();
            let cmds = make_donut_wedge_cmds(80.0, 70.0, 55.0, 32.0, start, start + sweep);
            let parsed = parse_donut_wedge_parent(origin, &cmds, fill, stroke)
                .unwrap_or_else(|| panic!("DonutWedge {deg}° must parse"));
            let ParsedSplitParent::DonutWedge { center, .. } = &parsed else {
                panic!("expected DonutWedge");
            };
            assert!(
                (center.0 - 100.0).abs() < 0.05 && (center.1 - 100.0).abs() < 0.05,
                "DonutWedge {deg}° recovered center {center:?} != (100, 100)"
            );
            let slices = slice_parent_into_contours(&parsed, &children, None)
                .unwrap_or_else(|| panic!("DonutWedge {deg}° must slice"));
            assert_eq!(slices.len(), 3);
            let total_area: f64 = slices.iter().map(|s| signed_area(&s.start_points)).sum();
            let expected_area = 0.5 * (55.0 * 55.0 - 32.0 * 32.0) * sweep;
            assert!(
                (total_area - expected_area).abs() < expected_area * 0.03 + 0.5,
                "DonutWedge {deg}° sliced area sum {total_area} vs expected {expected_area}"
            );
        }

        // 3. 1-slice HollowDonutRing: outer CW + inner CCW, center hole preserved across N >= 2 annular wedges.
        let ring_cmds = make_hollow_donut_cmds(80.0, 70.0, 55.0, 32.0);
        let parsed_ring = parse_hollow_donut_ring_parent(origin, &ring_cmds, fill, None)
            .expect("HollowDonutRing must parse");
        let ring_slices = slice_parent_into_contours(&parsed_ring, &children, None)
            .expect("HollowDonutRing must slice into 3 annular wedges");
        assert_eq!(ring_slices.len(), 3);
        let ring_area: f64 = ring_slices
            .iter()
            .map(|s| signed_area(&s.start_points))
            .sum();
        let expected_ring_area = std::f64::consts::PI * (55.0 * 55.0 - 32.0 * 32.0);
        assert!(
            (ring_area - expected_ring_area).abs() < expected_ring_area * 0.02,
            "HollowDonutRing sliced area sum {ring_area} vs expected {expected_ring_area}"
        );
        // Every vertex of every annular wedge must stay at radius >= r_inner - 0.1 from (100, 100) (hole never collapsed!).
        for s in &ring_slices {
            for &(x, y) in &s.start_points {
                let d = (x - 100.0).hypot(y - 100.0);
                assert!(
                    (31.8..=55.2).contains(&d),
                    "HollowDonutRing vertex ({x},{y}) radius {d} violated annulus [32, 55]"
                );
            }
        }
    }

    #[test]
    fn star_polygon_plus_preserves_exact_area_and_rejects_non_star() {
        let origin = test_origin();
        let fill_rgba = Rgba {
            r: 220,
            g: 38,
            b: 38,
            a: 255,
        };
        let fill = Some(fill_rgba);
        let children = vec![
            make_dummy_child(0, rect(150.0, 20.0, 170.0, 40.0)),
            make_dummy_child(1, rect(150.0, 140.0, 170.0, 160.0)),
            make_dummy_child(2, rect(30.0, 140.0, 50.0, 160.0)),
            make_dummy_child(3, rect(30.0, 20.0, 50.0, 40.0)),
        ];

        // Non-convex Plus marker from charts::scene::marker_primitive.
        let plus_prim = crate::charts::scene::marker_primitive(
            crate::charts::ChartMarkerShape::Plus,
            make_point(80.0, 70.0),
            make_pt(12.0),
            fill_rgba,
            None,
        )
        .unwrap();
        let ChartPrimitive::Polygon { points, .. } = &plus_prim else {
            panic!("expected Polygon for Plus");
        };
        let parsed_plus = parse_star_polygon_parent(origin, points, fill, None)
            .expect("Plus must parse as StarPolygon");
        let ParsedSplitParent::StarPolygon { perimeter_pts, .. } = &parsed_plus else {
            panic!("expected StarPolygon");
        };
        let exact_plus_area = signed_area(perimeter_pts);
        let slices = slice_parent_into_contours(&parsed_plus, &children, None)
            .expect("Plus must slice into 4 fan sectors");
        assert_eq!(slices.len(), 4);
        let sliced_area_sum: f64 = slices.iter().map(|s| signed_area(&s.start_points)).sum();
        assert!(
            (sliced_area_sum - exact_plus_area).abs() < 1e-6,
            "corner-pinned Plus fan sectors must have exact 0.0 area error: {sliced_area_sum} vs {exact_plus_area}"
        );
        // All 4 Diamond/TriangleUp/TriangleDown shapes also parse cleanly.
        for shape in [
            crate::charts::ChartMarkerShape::Diamond,
            crate::charts::ChartMarkerShape::TriangleUp,
            crate::charts::ChartMarkerShape::TriangleDown,
        ] {
            let prim = crate::charts::scene::marker_primitive(
                shape,
                make_point(80.0, 70.0),
                make_pt(10.0),
                fill_rgba,
                None,
            )
            .unwrap();
            let ChartPrimitive::Polygon { points, .. } = &prim else {
                panic!("expected Polygon");
            };
            assert!(
                parse_star_polygon_parent(origin, points, fill, None).is_some(),
                "{shape:?} must parse as StarPolygon"
            );
        }

        // Non-star-shaped U-shape polygon whose centroid lies in the concave notch must be rejected!
        let u_shape = vec![
            make_point(0.0, 0.0),
            make_point(10.0, 0.0),
            make_point(10.0, 40.0),
            make_point(40.0, 40.0),
            make_point(40.0, 0.0),
            make_point(50.0, 0.0),
            make_point(50.0, 50.0),
            make_point(0.0, 50.0),
        ];
        assert!(
            parse_star_polygon_parent(origin, &u_shape, fill, None).is_none(),
            "non-star-shaped U-polygon must be rejected"
        );
    }

    #[test]
    fn diamond_angle_cw_and_collinear_vs_2d_ordering_are_monotonic() {
        // 1. diamond_angle_cw increases strictly monotonically around the clock from 12 o'clock.
        let u12 = (0.0, -1.0);
        let dirs = [
            (0.0, -1.0),   // 12:00 -> 0.0
            (1.0, -1.0),   // 1:30  -> 0.5
            (1.0, 0.0),    // 3:00  -> 1.0
            (1.0, 1.0),    // 4:30  -> 1.5
            (0.0, 1.0),    // 6:00  -> 2.0
            (-1.0, 1.0),   // 7:30  -> 2.5
            (-1.0, 0.0),   // 9:00  -> 3.0
            (-1.0, -1.0),  // 10:30 -> 3.5
            (-0.01, -1.0), // 11:59 -> ~3.99
        ];
        let angles: Vec<f64> = dirs
            .iter()
            .map(|&(dx, dy)| diamond_angle_cw(dx, dy, u12))
            .collect();
        for w in angles.windows(2) {
            assert!(
                w[0] < w[1],
                "diamond_angle_cw must be strictly increasing: {angles:?}"
            );
        }
        assert_eq!(diamond_angle_cw(0.0, 0.0, u12), 0.0);

        // 2. Full 360° with vertical 1D collinear stacked targets -> monotonic ascending Y (never scrambled!).
        let vertical_targets = vec![
            make_dummy_child(0, rect(100.0, 150.0, 140.0, 200.0)), // bottom
            make_dummy_child(1, rect(100.0, 50.0, 140.0, 100.0)),  // top
            make_dummy_child(2, rect(100.0, 100.0, 140.0, 150.0)), // middle
        ];
        let ord_1d_v = order_contour_children(&vertical_targets, ContourOrderGeometry::Full360);
        assert_eq!(ord_1d_v, vec![1, 2, 0]);

        // 3. Reflex wedge with t_mid orthogonal to vertical 1D line_axis (v_mid = (0, 1), t_mid = (-1, 0))
        //    must fall back to v_mid -> monotonic ascending Y!
        let ord_reflex_ortho = order_contour_children(
            &vertical_targets,
            ContourOrderGeometry::PolarWedge {
                center: (50.0, 100.0),
                v_start: (
                    std::f64::consts::FRAC_1_SQRT_2,
                    -std::f64::consts::FRAC_1_SQRT_2,
                ),
                v_mid: (0.0, 1.0), // dot(v_start, v_mid) = -0.707 < -1e-6 (reflex), t_mid = (-1, 0) ortho to (0, 1)
            },
        );
        assert_eq!(ord_reflex_ortho, vec![1, 2, 0]);

        // 4. Genuine 2D targets on Full 360° -> clockwise starting from 12 o'clock (NE, SE, SW, NW).
        let quad_2d = vec![
            make_dummy_child(0, rect(0.0, 0.0, 40.0, 40.0)), // NW (10:30 -> 3.5)
            make_dummy_child(1, rect(0.0, 60.0, 40.0, 100.0)), // SW (7:30  -> 2.5)
            make_dummy_child(2, rect(60.0, 0.0, 100.0, 40.0)), // NE (1:30  -> 0.5)
            make_dummy_child(3, rect(60.0, 60.0, 100.0, 100.0)), // SE (4:30  -> 1.5)
        ];
        let ord_2d = order_contour_children(&quad_2d, ContourOrderGeometry::Full360);
        assert_eq!(ord_2d, vec![2, 3, 1, 0]);

        // 5. Minor (<180°) and semicircular (180°) polar wedge chord ordering (`dot_start_mid >= -1e-6`):
        //    a) 90° minor wedge from 12:00 to 3:00 -> v_mid = (+0.707, -0.707), t_mid = (+0.707, +0.707).
        //       Projecting onto t_mid sorts ascending by (dx + dy), tie-broken by radial dot(d, v_mid).
        let minor_targets = vec![
            make_dummy_child(0, rect(90.0, 10.0, 110.0, 30.0)), // (100,20): d=(50,-80) -> p_t=-30, r=+130
            make_dummy_child(1, rect(110.0, 110.0, 130.0, 130.0)), // (120,120): d=(70,20) -> p_t=+90
            make_dummy_child(2, rect(50.0, 50.0, 70.0, 70.0)), // (60,60): d=(10,-40) -> p_t=-30, r=+50
            make_dummy_child(3, rect(80.0, 60.0, 100.0, 80.0)), // (90,70): d=(40,-30) -> p_t=+10
        ];
        let ord_minor = order_contour_children(
            &minor_targets,
            ContourOrderGeometry::PolarWedge {
                center: (50.0, 100.0),
                v_start: (0.0, -1.0),
                v_mid: (
                    std::f64::consts::FRAC_1_SQRT_2,
                    -std::f64::consts::FRAC_1_SQRT_2,
                ),
            },
        );
        assert_eq!(ord_minor, vec![2, 0, 3, 1]);

        //    b) Exact 180° semicircle (12:00 -> 6:00, v_mid = (1, 0), dot_start_mid == 0.0 >= -1e-6):
        //       t_mid = (0, 1) sorts strictly ascending by Y, tie-broken ascending by X (`v_mid`).
        let semi_targets = vec![
            make_dummy_child(0, rect(120.0, 60.0, 140.0, 80.0)), // y=70, x=130
            make_dummy_child(1, rect(80.0, 120.0, 100.0, 140.0)), // y=130, x=90
            make_dummy_child(2, rect(80.0, 60.0, 100.0, 80.0)), // y=70, x=90 (same Y as 0, smaller X)
            make_dummy_child(3, rect(100.0, 10.0, 120.0, 30.0)), // y=20, x=110
        ];
        let ord_semi = order_contour_children(
            &semi_targets,
            ContourOrderGeometry::PolarWedge {
                center: (50.0, 100.0),
                v_start: (0.0, -1.0),
                v_mid: (1.0, 0.0),
            },
        );
        assert_eq!(ord_semi, vec![3, 2, 0, 1]);

        // 6. Reflex polar wedge (`dot_start_mid < -1e-6`) with genuine 2D targets (`!is_collinear`):
        //    270° wedge starting at 3:00 (`v_start = (1, 0)`, `v_mid = (-0.707, +0.707)`) sweeps
        //    clockwise from 3:00 -> SE (3), SW (1), NW (0), NE (2), distinct from 12:00 Full360!
        let ord_reflex_2d = order_contour_children(
            &quad_2d,
            ContourOrderGeometry::PolarWedge {
                center: (50.0, 50.0),
                v_start: (1.0, 0.0),
                v_mid: (
                    -std::f64::consts::FRAC_1_SQRT_2,
                    std::f64::consts::FRAC_1_SQRT_2,
                ),
            },
        );
        assert_eq!(ord_reflex_2d, vec![3, 1, 0, 2]);

        // 7. Extreme area ratio (1e-10 vs 1.0) keeps MIN_CONTOUR_SLICE_SHARE floor > 0.
        let cuts = compute_area_intervals(&[1e-10, 1.0]);
        assert_eq!(cuts.len(), 3);
        assert_eq!(cuts[0], 0.0);
        assert_eq!(cuts[2], 1.0);
        assert!(cuts[1] >= 0.99e-4 && cuts[1] < 1.0);
    }

    #[test]
    fn parse_polar_wedge_recovers_full_sweep_range_12_oclock_jitter_and_hollow_ring() {
        let origin = test_origin(); // (20.0, 30.0) -> local (80, 70) maps to page (100, 100)
        let frac_pi_2 = std::f64::consts::FRAC_PI_2;

        // 1. PieWedge & DonutWedge across 0.01° .. 359.99° (including reflex > 180°).
        for deg in [
            0.01_f64, 1.0, 45.0, 90.0, 179.9, 180.0, 270.0, 359.0, 359.99,
        ] {
            let sweep = deg.to_radians();
            let a0 = -frac_pi_2 + 0.35;
            let a1 = a0 + sweep;

            let pie_cmds = make_pie_wedge_cmds(80.0, 70.0, 55.0, a0, a1);
            let pie = parse_polar_wedge(origin, &pie_cmds)
                .unwrap_or_else(|| panic!("PieWedge {deg}° must parse"));
            assert!((pie.cx - 100.0).abs() < 0.05, "Pie {deg}° cx={}", pie.cx);
            assert!((pie.cy - 100.0).abs() < 0.05, "Pie {deg}° cy={}", pie.cy);
            assert_eq!(pie.r_inner, 0.0);
            assert!((pie.r_outer - 55.0).abs() < 0.05);
            assert!(
                (pie.start_cw - 0.35).abs() < 1e-3,
                "Pie {deg}° start_cw={} vs 0.35",
                pie.start_cw
            );
            assert!(
                (pie.sweep_cw - sweep).abs() < 2e-3,
                "Pie {deg}° sweep_cw={} vs {sweep}",
                pie.sweep_cw
            );

            let donut_cmds = make_donut_wedge_cmds(80.0, 70.0, 55.0, 32.0, a0, a1);
            let donut = parse_polar_wedge(origin, &donut_cmds)
                .unwrap_or_else(|| panic!("DonutWedge {deg}° must parse"));
            assert!(
                (donut.cx - 100.0).abs() < 0.08 && (donut.cy - 100.0).abs() < 0.08,
                "Donut {deg}° center=({}, {})",
                donut.cx,
                donut.cy
            );
            assert!((donut.r_outer - 55.0).abs() < 0.1);
            assert!((donut.r_inner - 32.0).abs() < 0.1);
            assert!(
                (donut.start_cw - 0.35).abs() < 1e-3,
                "Donut {deg}° start_cw={} vs 0.35",
                donut.start_cw
            );
            assert!(
                (donut.sweep_cw - sweep).abs() < 2e-3,
                "Donut {deg}° sweep_cw={} vs {sweep}",
                donut.sweep_cw
            );
        }

        // 2. Perturbed 12-o'clock start (tiny negative jitter just left of 12 o'clock) must wrap
        //    near 0.0 rather than ~TAU so stationary 12-o'clock slices never spin 360°.
        for (jitter, sweep_deg) in [(-1e-4_f64, 90.0_f64), (-2e-5, 1.0), (-5e-5, 355.0)] {
            let sweep = sweep_deg.to_radians();
            let a0 = -frac_pi_2 + jitter;
            let a1 = a0 + sweep;
            let pie = parse_polar_wedge(origin, &make_pie_wedge_cmds(80.0, 70.0, 55.0, a0, a1))
                .expect("perturbed 12-o'clock PieWedge must parse");
            assert!(
                pie.start_cw.abs() < 1e-2,
                "12-o'clock jittered PieWedge ({sweep_deg}°) wrapped to start_cw={}",
                pie.start_cw
            );
            let donut = parse_polar_wedge(
                origin,
                &make_donut_wedge_cmds(80.0, 70.0, 55.0, 32.0, a0, a1),
            )
            .expect("perturbed 12-o'clock DonutWedge must parse");
            assert!(
                donut.start_cw.abs() < 1e-2,
                "12-o'clock jittered DonutWedge ({sweep_deg}°) wrapped to start_cw={}",
                donut.start_cw
            );
        }

        // 3. Genuine last slice ending at 12 o'clock (`[270°, 360°]` and `[359°, 360°]`) stays
        //    positive near its true clockwise start rather than wrapping negative.
        for (start_deg, sweep_deg) in [(270.0_f64, 90.0_f64), (359.0, 1.0)] {
            let start_rad = start_deg.to_radians();
            let sweep_rad = sweep_deg.to_radians();
            let a0 = -frac_pi_2 + start_rad;
            let a1 = a0 + sweep_rad;
            let pie = parse_polar_wedge(origin, &make_pie_wedge_cmds(80.0, 70.0, 55.0, a0, a1))
                .expect("last slice ending at 12 o'clock must parse");
            assert!(
                (pie.start_cw - start_rad).abs() < 1e-3,
                "last slice [{start_deg}°, 360°] start_cw={} != {start_rad}",
                pie.start_cw
            );
            assert!((pie.sweep_cw - sweep_rad).abs() < 1e-3);
        }

        // 4. HollowDonutRing recovers exact full TAU sweep and center/radii.
        let ring = parse_polar_wedge(origin, &make_hollow_donut_cmds(80.0, 70.0, 55.0, 32.0))
            .expect("HollowDonutRing must parse");
        assert!((ring.cx - 100.0).abs() < 0.05 && (ring.cy - 100.0).abs() < 0.05);
        assert!((ring.r_outer - 55.0).abs() < 0.05 && (ring.r_inner - 32.0).abs() < 0.05);
        assert_eq!(ring.start_cw, 0.0);
        assert_eq!(ring.sweep_cw, TAU);

        // 5. Non-polar rectangular path returns None.
        let rect_cmds = vec![
            PathCommand::MoveTo(make_point(0.0, 0.0)),
            PathCommand::LineTo(make_point(40.0, 0.0)),
            PathCommand::LineTo(make_point(40.0, 20.0)),
            PathCommand::LineTo(make_point(0.0, 20.0)),
            PathCommand::Close,
        ];
        assert!(parse_polar_wedge(origin, &rect_cmds).is_none());
    }

    #[test]
    fn parse_polar_wedge_rejects_f32_wrapped_tiny_sliver_sweeps() {
        // 1. Direct `recover_wedge_angles` guards: tiny negative angle jitter in either half,
        //    zero half-sweep, or arc-length mismatch must return None instead of wrapping to ~TAU.
        let s = 0.695 * TAU;
        let tiny_arc_len = 100.0 * (2e-8 * TAU);
        assert!(
            recover_wedge_angles(s, s - 1e-7, s + 1e-7, 100.0, tiny_arc_len).is_none(),
            "negative first-half jitter must not wrap to ~TAU"
        );
        assert!(
            recover_wedge_angles(s, s + 1e-7, s, 100.0, tiny_arc_len).is_none(),
            "negative second-half jitter must not wrap to ~TAU"
        );
        assert!(
            recover_wedge_angles(s, s, s + 1e-7, 100.0, tiny_arc_len).is_none(),
            "zero first-half sweep must be rejected"
        );
        assert!(
            recover_wedge_angles(s, s + 1e-7, s + 1e-7, 100.0, tiny_arc_len).is_none(),
            "zero second-half sweep must be rejected"
        );
        assert!(
            recover_wedge_angles(s, s + 0.5, s + 1.0, 100.0, tiny_arc_len).is_none(),
            "inconsistent arc length vs r_outer * sweep_cw must be rejected"
        );
        // Legitimate tiny (0.01°) and near-full (359.99°) sweeps still recover accurately.
        for deg in [0.01_f64, 359.99_f64] {
            let sweep = deg.to_radians();
            let (start_cw, sweep_cw) =
                recover_wedge_angles(0.35, 0.35 + 0.5 * sweep, 0.35 + sweep, 100.0, 100.0 * sweep)
                    .unwrap_or_else(|| panic!("valid {deg}° wedge must recover"));
            assert!((start_cw - 0.35).abs() < 1e-12);
            assert!((sweep_cw - sweep).abs() < 1e-12);
        }

        // 2. End-to-end `parse_polar_wedge` on f32-quantized tiny slivers across radii/angles:
        //    never recovers a wrapped ~TAU sweep for either DonutWedge or PieWedge.
        let frac_pi_2 = std::f64::consts::FRAC_PI_2;
        let zero_origin = ChartOrigin {
            node_id: crate::id::NodeId::new(0),
            ox: 0.0,
            oy: 0.0,
        };
        for &(cx, cy, r_outer) in &[
            (120.0_f64, 120.0_f64, 108.0_f64),
            (120.0, 120.0, 100.0),
            (120.0, 120.0, 67.5),
            (120.0, 120.0, 111.5),
        ] {
            let r_inner = r_outer * 0.55;
            for start_frac in [0.695_f64, 0.123, 0.371, 0.889] {
                for sweep_frac in [2e-8_f64, 5e-8, 1e-7] {
                    let a0 = -frac_pi_2 + start_frac * TAU;
                    let sweep = sweep_frac * TAU;
                    let a1 = a0 + sweep;

                    let donut_cmds = make_donut_wedge_cmds(cx, cy, r_outer, r_inner, a0, a1);
                    if let Some(w) = parse_polar_wedge(zero_origin, &donut_cmds) {
                        assert!(
                            w.sweep_cw < 1e-3,
                            "tiny donut sliver (r={r_outer}, start_frac={start_frac}, sweep_frac={sweep_frac}) wrapped to huge sweep_cw={}",
                            w.sweep_cw
                        );
                    }

                    let pie_cmds = make_pie_wedge_cmds(cx, cy, r_outer, a0, a1);
                    if let Some(w) = parse_polar_wedge(zero_origin, &pie_cmds) {
                        assert!(
                            w.sweep_cw < 1e-3,
                            "tiny pie sliver (r={r_outer}, start_frac={start_frac}, sweep_frac={sweep_frac}) wrapped to huge sweep_cw={}",
                            w.sweep_cw
                        );
                    }
                }
            }
        }
    }
}
