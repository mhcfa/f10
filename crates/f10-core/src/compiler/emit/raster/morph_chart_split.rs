//! Pass 4 1-to-N chart split & N-to-1 chart merge compositor (Spec 8, rectangular chart bodies):
//! zero-heuristic Pass 2 matching (Axis 1 primary category/group decomposition + disjoint chart-level
//! Axis 2 series-over-time fallback with authored-spec ambiguity guards), Recursive Guillotine
//! Partition (RGP) with preset/axis-aware preferred cut axis and deterministic KD-tree centroid
//! fallback, seam-free `BlendMode::Plus` tight-bbox fill compositing with uniform-opacity hoisting,
//! per-corner rounded rectangle path construction, cyclic-run outer-edge stroke attribution,
//! canonical `Split(p) == Merge(1 - p)` evaluation, Axis 1 companions (`StackCategory`/`TreemapGroup`
//! labels, `lineOverlay` backdrops, `TreemapGroup` cards), and edge-tracked unmatched child/parent
//! labels and backdrops.

use indexmap::{IndexMap, IndexSet};
use tiny_skia::{
    BlendMode, FillRule, FilterQuality, Path, PathBuilder, Pixmap, PixmapPaint, Rect as SkiaRect,
    Transform,
};

use crate::charts::{ChartPrimitive, ChartRenderSpec, ChartStroke, ChartTarget, FootballFieldMode};
use crate::compiler::emit::common::{KAPPA, clamp_radius};
use crate::compiler::emit::raster::chart::{ChartOrigin, paint_chart_text};
use crate::compiler::emit::raster::morph::{
    TRANSPARENT_RGBA, allocate_tight_actor_rect, is_bbox_contained_in_rounded_rect, lerp_f64,
    lerp_premul_rgba_weighted, lerp_rect_edges_f64, union_bbox,
};
use crate::compiler::emit::raster::morph_chart::{
    ANNOTATION_ENTER_START, ANNOTATION_EXIT_END, ChartGroup, ExtractedChartScene,
    ExtractedGeomPrim, NormalizedChartPart, PathSurfaceStyle, PrimPairArgs, ResolvedGroupClip,
    SemanticChartKey, geom_prim_page_bbox, group_page_bbox, label_block_bounds,
    morph_rect_pair_with_horiz_override, paint_geom_with_origin, paint_morphed_path_surface,
    shift_bbox, with_optional_clip_rect,
};
use crate::compiler::emit::raster::paint::{
    RenderTarget, rounded_rect_path, solid_paint, transform_bbox_corners,
};
use crate::compiler::emit::raster::text::GlyphOutlineCache;
use crate::compiler::inspect::chart::{BboxAccum, PreShapedChartText};
use crate::error::F10Error;
use crate::fonts::FontSet;
use crate::spec::{FootballFieldStyle, Rgba, TreemapTiling};

/// Tolerance in points absorbing `f32` ULP rounding on touching stacked bars during sweep-line
/// guillotine band detection (clamped to half band thickness for sub-millipoint slivers).
pub(super) const GUILLOTINE_EPS_PT: f64 = 1e-3;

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

pub(super) enum SplitGeometryPlan {
    Rect {
        parent_rect: RectF64,
        slices: Vec<RectSplitSlice>,
        all_guillotine: bool,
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
        let Some(parent_geom) = single_rect_prim(parent_grp) else {
            continue;
        };

        // All-or-nothing Spec 8 rectangular geometry gate across parent + every visible child.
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
        if !all_rects || child_targets.is_empty() {
            continue;
        }

        let (slices, all_guillotine) = partition_rect(parent_geom.rect, &child_targets, preferred);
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
        let SplitGeometryPlan::Rect {
            parent_rect,
            slices,
            ..
        } = &group.geometry;

        let mut children_union: Option<RectF64> = None;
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
                        paired_label_group_idx: single_labels_many.get(&child_grp.target).copied(),
                    },
                );
            }
        }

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
                            parent_rect: *parent_rect,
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
                    parent_rect: *parent_rect,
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
    let mut r = [
        if radii[0].is_finite() {
            radii[0].max(0.0)
        } else {
            0.0
        },
        if radii[1].is_finite() {
            radii[1].max(0.0)
        } else {
            0.0
        },
        if radii[2].is_finite() {
            radii[2].max(0.0)
        } else {
            0.0
        },
        if radii[3].is_finite() {
            radii[3].max(0.0)
        } else {
            0.0
        },
    ];
    let mut f = 1.0_f64;
    let top = r[0] + r[1];
    if top > 0.0 {
        f = f.min(w / top);
    }
    let bot = r[3] + r[2];
    if bot > 0.0 {
        f = f.min(w / bot);
    }
    let left = r[0] + r[3];
    if left > 0.0 {
        f = f.min(h / left);
    }
    let right = r[1] + r[2];
    if right > 0.0 {
        f = f.min(h / right);
    }
    let scale = f.clamp(0.0, 1.0);
    for val in &mut r {
        *val *= scale;
    }
    [r[0] as f32, r[1] as f32, r[2] as f32, r[3] as f32]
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

struct SliceStrokeArgs<'a> {
    base_scale: f32,
    rect_p: RectF64,
    radii_p: [f64; 4],
    outer: OuterEdges,
    closed_path: &'a Path,
    stroke_p: Option<ChartStroke>,
    stroke_c: Option<ChartStroke>,
    op_a: f64,
    op_b: f64,
    p_geom: f64,
    p_color: f64,
}

fn paint_slice_strokes(
    target: &mut RenderTarget<'_>,
    args: SliceStrokeArgs<'_>,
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
            if let Some(outer_path) =
                build_masked_rect_border_path(args.rect_p, args.radii_p, args.outer, true)
            {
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
            if let Some(outer_path) =
                build_masked_rect_border_path(args.rect_p, args.radii_p, args.outer, true)
            {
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
            if let Some(inner_path) =
                build_masked_rect_border_path(args.rect_p, args.radii_p, args.outer, false)
            {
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
    let Some(parent_geom) = single_rect_prim(parent_grp) else {
        return Ok(());
    };

    let SplitGeometryPlan::Rect {
        parent_rect: _,
        slices,
        all_guillotine,
    } = &group.geometry;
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
            let (Some(&ga), Some(&gb)) = (parent_grp.geoms.first(), child_grp.geoms.first()) else {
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

        let mut resolved_slices: Vec<ResolvedRenderSlice> = Vec::with_capacity(slices.len());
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
                let Some(px_bounds) = transform_bbox_corners(ct.page_transform(), page_bbox) else {
                    return Ok(());
                };
                let Some((lx0, ly0, lw, lh)) = allocate_tight_actor_rect(ct, px_bounds)? else {
                    return Ok(());
                };
                let off_ts = Transform::from_translate(-(lx0 as f32), -(ly0 as f32))
                    .pre_concat(ct.page_transform());
                let mut off_pm = Pixmap::new(lw, lh).ok_or_else(|| F10Error::RasterEmitFailed {
                    reason: format!("failed to allocate chart split/merge layer ({lw}x{lh})"),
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
                                off_t.fill_path_in_page(&s.fill_path, &paint, FillRule::Winding);
                            }
                        }
                    }
                    if any_stroke {
                        for s in &resolved_slices {
                            if let Err(err) = paint_slice_strokes(
                                &mut off_t,
                                SliceStrokeArgs {
                                    base_scale: ctx.base_scale,
                                    rect_p: s.rect_p,
                                    radii_p: s.radii_p,
                                    outer: s.outer,
                                    closed_path: &s.fill_path,
                                    stroke_p,
                                    stroke_c: s.stroke_c,
                                    op_a: 1.0,
                                    op_b: 1.0,
                                    p_geom: p_split,
                                    p_color: t_sub,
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
                    && let Some(px_bounds) = transform_bbox_corners(ct.page_transform(), page_bbox)
                    && let Some((lx0, ly0, lw, lh)) = allocate_tight_actor_rect(ct, px_bounds)?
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
                                off_t.fill_path_in_page(&s.fill_path, &paint, FillRule::Winding);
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
                    paint_slice_strokes(
                        ct,
                        SliceStrokeArgs {
                            base_scale: ctx.base_scale,
                            rect_p: s.rect_p,
                            radii_p: s.radii_p,
                            outer: s.outer,
                            closed_path: &s.fill_path,
                            stroke_p,
                            stroke_c: s.stroke_c,
                            op_a: op_parent,
                            op_b: s.op_c,
                            p_geom: p_split,
                            p_color: t_split,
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
                    paint_slice_strokes(
                        lt,
                        SliceStrokeArgs {
                            base_scale: ctx.base_scale,
                            rect_p: s.rect_p,
                            radii_p: s.radii_p,
                            outer: s.outer,
                            closed_path: &s.fill_path,
                            stroke_p,
                            stroke_c: s.stroke_c,
                            op_a: 1.0,
                            op_b: 1.0,
                            p_geom: p_split,
                            p_color: t_sub_slice,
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
                    paint_slice_strokes(
                        ct,
                        SliceStrokeArgs {
                            base_scale: ctx.base_scale,
                            rect_p: s.rect_p,
                            radii_p: s.radii_p,
                            outer: s.outer,
                            closed_path: &s.fill_path,
                            stroke_p,
                            stroke_c: s.stroke_c,
                            op_a: op_parent,
                            op_b: s.op_c,
                            p_geom: p_split,
                            p_color: t_split,
                        },
                    )?;
                }
            }
        }
        Ok(())
    })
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
    let (Some(parent_geom), Some(card_geom)) =
        (single_rect_prim(parent_grp), single_rect_prim(card_grp))
    else {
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
        lerp_f64(parent_geom.radius, card_geom.radius, p_split) as f32,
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
}
