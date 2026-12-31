//! Shared Pass 4 chart geometry inspection: pre-shaping, Sankey stage lookup,
//! primitive bounding-box accumulation, single-pass per-target bbox extraction for
//! `CompiledDocument::targets()`, and filtered emphasis/spotlight bbox resolution.

use indexmap::IndexMap;

#[cfg(any(feature = "raster", test))]
use crate::charts::{ChartPart, ChartRole};
use crate::charts::{
    ChartPrimitive, ChartRenderSpec, ChartScene, ChartTag, ChartTarget, ChartText, ChartTextAnchor,
    PathCommand, resolve_baseline_y,
};
use crate::fonts::FontSet;
use crate::geometry::{Pt, Rect};
use crate::spec::TextAlign;
use crate::text::{
    FontMeasurer as _, ParagraphSpec, ShapedParagraph, ShapingRun, ShapingRunStyle,
    TextMeasureStyle, TextShaper, TextWidthConstraint,
};

/// Cached shaped paragraph and baseline alignment metrics for a single `ChartPrimitive::Text`.
#[derive(Debug)]
pub(crate) struct PreShapedChartText {
    pub(crate) shaped: ShapedParagraph,
    pub(crate) local_baseline_y: f64,
    pub(crate) start_x_offset: f64,
    #[cfg(feature = "raster")]
    pub(crate) first_baseline: f64,
}

/// Selector for `resolve_chart_emphasis_bbox`.
#[cfg(any(feature = "raster", test))]
pub(crate) enum ChartEmphasisFilter<'a> {
    Role(ChartRole),
    Target {
        target: &'a ChartTarget,
        part: Option<ChartPart>,
    },
}

/// Finite axis-aligned `[min_x, min_y, max_x, max_y]` bounding-box accumulator.
#[derive(Debug, Clone, Copy)]
pub(crate) struct BboxAccum {
    min_x: f32,
    min_y: f32,
    max_x: f32,
    max_y: f32,
    any: bool,
}

impl BboxAccum {
    pub(crate) const fn new() -> Self {
        Self {
            min_x: f32::INFINITY,
            min_y: f32::INFINITY,
            max_x: f32::NEG_INFINITY,
            max_y: f32::NEG_INFINITY,
            any: false,
        }
    }

    pub(crate) fn include_rect(&mut self, x: f32, y: f32, w: f32, h: f32) {
        if !x.is_finite() || !y.is_finite() || !w.is_finite() || !h.is_finite() {
            return;
        }
        let x2 = x + w.max(0.0);
        let y2 = y + h.max(0.0);
        if !x2.is_finite() || !y2.is_finite() {
            return;
        }
        self.min_x = self.min_x.min(x);
        self.min_y = self.min_y.min(y);
        self.max_x = self.max_x.max(x2);
        self.max_y = self.max_y.max(y2);
        self.any = true;
    }

    pub(crate) fn include_bbox(&mut self, bbox: [f32; 4]) {
        let [x0, y0, x1, y1] = bbox;
        if !x0.is_finite() || !y0.is_finite() || !x1.is_finite() || !y1.is_finite() {
            return;
        }
        let lo_x = x0.min(x1);
        let lo_y = y0.min(y1);
        let hi_x = x0.max(x1);
        let hi_y = y0.max(y1);
        self.min_x = self.min_x.min(lo_x);
        self.min_y = self.min_y.min(lo_y);
        self.max_x = self.max_x.max(hi_x);
        self.max_y = self.max_y.max(hi_y);
        self.any = true;
    }

    pub(crate) const fn finish(self) -> Option<[f32; 4]> {
        if self.any {
            Some([self.min_x, self.min_y, self.max_x, self.max_y])
        } else {
            None
        }
    }
}

/// Builds the `node_id -> stage_index` lookup map for Sankey charts (empty for all other presets).
pub(crate) fn sankey_node_stage_map(spec: &ChartRenderSpec) -> IndexMap<String, usize> {
    let mut map = IndexMap::new();
    if let ChartRenderSpec::Sankey(sankey) = spec {
        for (stage_index, stage) in sankey.stages.iter().enumerate() {
            for node in &stage.nodes {
                map.insert(node.id.clone(), stage_index);
            }
        }
    }
    map
}

/// Counts total `ChartPrimitive::Text` leaves in exact pre-order traversal.
pub(crate) fn count_chart_texts(primitives: &[ChartPrimitive]) -> usize {
    let mut count = 0_usize;
    for primitive in primitives {
        match primitive {
            ChartPrimitive::Rect { .. }
            | ChartPrimitive::Line { .. }
            | ChartPrimitive::Path { .. }
            | ChartPrimitive::Polygon { .. }
            | ChartPrimitive::Circle { .. } => {}
            ChartPrimitive::ClipRect { children, .. } | ChartPrimitive::Tagged { children, .. } => {
                count += count_chart_texts(children);
            }
            ChartPrimitive::Text(_) => {
                count += 1;
            }
        }
    }
    count
}

/// Pre-shapes every `ChartPrimitive::Text` in `scene` in deterministic traversal order.
pub(crate) fn preshape_chart_scene(
    scene: &ChartScene,
    fonts: &FontSet,
) -> Vec<Option<PreShapedChartText>> {
    let total_texts = count_chart_texts(&scene.primitives);
    if total_texts == 0 {
        return Vec::new();
    }
    let families: Vec<&str> = scene.font_families.iter().map(String::as_str).collect();
    let shaper = TextShaper::new(fonts);
    let mut out = Vec::with_capacity(total_texts);
    collect_preshaped_texts(&shaper, &families, &scene.primitives, &mut out);
    out
}

fn collect_preshaped_texts(
    shaper: &TextShaper<'_>,
    families: &[&str],
    primitives: &[ChartPrimitive],
    out: &mut Vec<Option<PreShapedChartText>>,
) {
    for primitive in primitives {
        match primitive {
            ChartPrimitive::Rect { .. }
            | ChartPrimitive::Line { .. }
            | ChartPrimitive::Path { .. }
            | ChartPrimitive::Polygon { .. }
            | ChartPrimitive::Circle { .. } => {}
            ChartPrimitive::ClipRect { children, .. } | ChartPrimitive::Tagged { children, .. } => {
                collect_preshaped_texts(shaper, families, children, out);
            }
            ChartPrimitive::Text(chart_text) => {
                out.push(preshape_single_chart_text(shaper, families, chart_text));
            }
        }
    }
}

fn preshape_single_chart_text(
    shaper: &TextShaper<'_>,
    families: &[&str],
    chart_text: &ChartText,
) -> Option<PreShapedChartText> {
    if chart_text.content.is_empty() || !chart_text.size.is_positive() {
        return None;
    }

    let measure_style = TextMeasureStyle {
        families,
        size: chart_text.size,
        weight: chart_text.weight,
        italic: chart_text.italic,
        letter_spacing: Pt::ZERO,
        tnum: chart_text.tnum,
    };
    let cap_h = shaper.cap_height_pt(&measure_style);
    let local_baseline_y =
        f64::from(resolve_baseline_y(chart_text.position.y, cap_h, chart_text.baseline).get());

    let run_style = ShapingRunStyle {
        families,
        size: chart_text.size,
        weight: chart_text.weight,
        italic: chart_text.italic,
        letter_spacing: Pt::ZERO,
        tnum: chart_text.tnum,
        superscript: false,
    };
    let runs = [ShapingRun {
        text: chart_text.content.as_str(),
        style: run_style,
        run_index: 0,
        link_index: None,
    }];
    let spec = ParagraphSpec {
        base_style: run_style,
        leading: chart_text.size,
        align: TextAlign::Start,
        runs: &runs,
    };
    let shaped = shaper.shape_paragraph(&spec, TextWidthConstraint::Unbounded);
    let text_w_f64 = f64::from(shaped.width.get());
    let pos_x = f64::from(chart_text.position.x.get());
    let start_x_offset = match chart_text.anchor {
        ChartTextAnchor::Start => pos_x,
        ChartTextAnchor::Middle => pos_x - 0.5 * text_w_f64,
        ChartTextAnchor::End => pos_x - text_w_f64,
    };
    #[cfg(feature = "raster")]
    let first_baseline = shaped
        .first_baseline()
        .map_or(0.0_f64, |b| f64::from(b.get()));

    Some(PreShapedChartText {
        shaped,
        local_baseline_y,
        start_x_offset,
        #[cfg(feature = "raster")]
        first_baseline,
    })
}

/// Returns ordered container ancestor `ChartTarget`s for `target` in exact tie-break order:
/// `Series` < `StackCategory` < `TreemapGroup` < `SankeyStage`.
pub(crate) fn container_targets_for(
    target: &ChartTarget,
    sankey_node_stage: &IndexMap<String, usize>,
) -> Vec<ChartTarget> {
    match target {
        ChartTarget::GroupedBar { series_index, .. }
        | ChartTarget::XyPoint { series_index, .. } => {
            vec![ChartTarget::Series {
                series_index: *series_index,
            }]
        }
        ChartTarget::StackedSegment {
            category_index,
            series_index,
        } => vec![
            ChartTarget::Series {
                series_index: *series_index,
            },
            ChartTarget::StackCategory {
                category_index: *category_index,
            },
        ],
        ChartTarget::Tile {
            group_index: Some(group_index),
            ..
        } => vec![ChartTarget::TreemapGroup {
            group_index: *group_index,
        }],
        ChartTarget::SankeyNode { node_id } => sankey_node_stage
            .get(node_id)
            .map(|&stage_index| vec![ChartTarget::SankeyStage { stage_index }])
            .unwrap_or_default(),
        ChartTarget::Bar { .. }
        | ChartTarget::StackCategory { .. }
        | ChartTarget::BridgeStep { .. }
        | ChartTarget::Series { .. }
        | ChartTarget::Range { .. }
        | ChartTarget::Slice { .. }
        | ChartTarget::DonutCenter {}
        | ChartTarget::Tile {
            group_index: None, ..
        }
        | ChartTarget::TreemapGroup { .. }
        | ChartTarget::SankeyStage { .. }
        | ChartTarget::SankeyLink { .. }
        | ChartTarget::Mark { .. } => Vec::new(),
    }
}

/// Computes the resting page-space `[min_x, min_y, max_x, max_y]` bounding box of `primitives`,
/// advancing `text_cursor` in lockstep with `preshape_chart_scene`.
pub(crate) fn compute_primitives_bbox(
    ox: f32,
    oy: f32,
    primitives: &[ChartPrimitive],
    pre_shaped: &[Option<PreShapedChartText>],
    text_cursor: &mut usize,
) -> Option<[f32; 4]> {
    let mut acc = BboxAccum::new();
    include_primitives_precise(ox, oy, primitives, pre_shaped, text_cursor, &mut acc);
    acc.finish()
}

fn include_primitives_precise(
    ox: f32,
    oy: f32,
    primitives: &[ChartPrimitive],
    pre_shaped: &[Option<PreShapedChartText>],
    text_cursor: &mut usize,
    acc: &mut BboxAccum,
) {
    for primitive in primitives {
        match primitive {
            ChartPrimitive::Rect { rect, stroke, .. } => {
                let pad = stroke.map_or(0.0, |s| s.width.get() * 0.5);
                acc.include_rect(
                    ox + rect.x().get() - pad,
                    oy + rect.y().get() - pad,
                    rect.width().get() + pad * 2.0,
                    rect.height().get() + pad * 2.0,
                );
            }
            ChartPrimitive::Line { start, end, stroke } => {
                let pad = stroke.width.get() * 0.5;
                let x0 = ox + start.x.get().min(end.x.get()) - pad;
                let y0 = oy + start.y.get().min(end.y.get()) - pad;
                let x1 = ox + start.x.get().max(end.x.get()) + pad;
                let y1 = oy + start.y.get().max(end.y.get()) + pad;
                acc.include_rect(x0, y0, x1 - x0, y1 - y0);
            }
            ChartPrimitive::Path {
                commands, stroke, ..
            } => {
                let pad = stroke.map_or(0.0, |s| s.width.get() * 0.5);
                for cmd in commands {
                    match *cmd {
                        PathCommand::MoveTo(pt) | PathCommand::LineTo(pt) => {
                            acc.include_rect(
                                ox + pt.x.get() - pad,
                                oy + pt.y.get() - pad,
                                pad * 2.0,
                                pad * 2.0,
                            );
                        }
                        PathCommand::CubicTo { ctrl1, ctrl2, to } => {
                            for pt in [ctrl1, ctrl2, to] {
                                acc.include_rect(
                                    ox + pt.x.get() - pad,
                                    oy + pt.y.get() - pad,
                                    pad * 2.0,
                                    pad * 2.0,
                                );
                            }
                        }
                        PathCommand::Close => {}
                    }
                }
            }
            ChartPrimitive::Polygon { points, stroke, .. } => {
                let pad = stroke.map_or(0.0, |s| s.width.get() * 0.5);
                for pt in points {
                    acc.include_rect(
                        ox + pt.x.get() - pad,
                        oy + pt.y.get() - pad,
                        pad * 2.0,
                        pad * 2.0,
                    );
                }
            }
            ChartPrimitive::Circle {
                center,
                radius,
                stroke,
                ..
            } => {
                let r = radius.get() + stroke.map_or(0.0, |s| s.width.get() * 0.5);
                acc.include_rect(
                    ox + center.x.get() - r,
                    oy + center.y.get() - r,
                    r * 2.0,
                    r * 2.0,
                );
            }
            ChartPrimitive::ClipRect { children, .. } | ChartPrimitive::Tagged { children, .. } => {
                include_primitives_precise(ox, oy, children, pre_shaped, text_cursor, acc);
            }
            ChartPrimitive::Text(chart_text) => {
                let slot_idx = *text_cursor;
                *text_cursor += 1;
                match pre_shaped.get(slot_idx) {
                    Some(Some(pre)) => {
                        let start_x = ox + (pre.start_x_offset as f32);
                        let baseline_y = oy + (pre.local_baseline_y as f32);
                        let sz = chart_text.size.get().max(1.0);
                        let w = pre.shaped.width.get().max(0.0);
                        acc.include_rect(start_x, baseline_y - sz * 0.9, w, sz * 1.2);
                    }
                    Some(None) => {}
                    None => {
                        include_chart_text_fallback_bounds(
                            ox,
                            oy,
                            chart_text,
                            &mut |x, y, w, h| {
                                acc.include_rect(x, y, w, h);
                            },
                        );
                    }
                }
            }
        }
    }
}

/// Conservative fallback bounds for a `ChartText` when no pre-shaped paragraph is available.
pub(crate) fn include_chart_text_fallback_bounds(
    ox: f32,
    oy: f32,
    chart_text: &ChartText,
    include_rect: &mut impl FnMut(f32, f32, f32, f32),
) {
    if chart_text.content.is_empty() || !chart_text.size.is_positive() {
        return;
    }
    let sz = chart_text.size.get().max(1.0);
    let est_w = (chart_text.content.chars().count() as f32) * sz * 0.8 + sz;
    let px = ox + chart_text.position.x.get();
    let py = oy + chart_text.position.y.get();
    let left = match chart_text.anchor {
        ChartTextAnchor::Start => px - sz * 0.5,
        ChartTextAnchor::Middle => px - est_w * 0.5,
        ChartTextAnchor::End => px - est_w,
    };
    include_rect(left, py - sz * 1.5, est_w + sz, sz * 3.0);
}

/// Converts a `[min_x, min_y, max_x, max_y]` bounding box into a finite, `-0.0`-normalized
/// `Rect` iff all coordinates are finite and both `max_x - min_x` and `max_y - min_y` are
/// strictly positive in `f32`.
pub(crate) fn bbox_to_positive_rect(bbox: [f32; 4]) -> Option<Rect> {
    let [x0, y0, x1, y1] = bbox;
    if !x0.is_finite() || !y0.is_finite() || !x1.is_finite() || !y1.is_finite() {
        return None;
    }
    let w = x1 - x0;
    let h = y1 - y0;
    if !w.is_finite() || !h.is_finite() || w <= 0.0 || h <= 0.0 {
        return None;
    }
    let x = Pt::new("chart_target_x", x0).ok()?;
    let y = Pt::new("chart_target_y", y0).ok()?;
    let width = Pt::positive("chart_target_width", w).ok()?;
    let height = Pt::positive("chart_target_height", h).ok()?;
    Rect::new(x, y, width, height).ok()
}

struct ChartTargetBboxWalk<'a> {
    ox: f32,
    oy: f32,
    pre_shaped: &'a [Option<PreShapedChartText>],
    sankey_node_stage: &'a IndexMap<String, usize>,
}

/// Collects resting page-space `[min_x, min_y, max_x, max_y]` bounding boxes for every
/// emitted `ChartTarget` and its container ancestors (`Series`, `StackCategory`,
/// `TreemapGroup`, `SankeyStage`) in a single `O(P)` pass.
pub(crate) fn collect_chart_target_bboxes(
    ox: f32,
    oy: f32,
    scene: &ChartScene,
    pre_shaped: &[Option<PreShapedChartText>],
    sankey_node_stage: &IndexMap<String, usize>,
) -> IndexMap<ChartTarget, [f32; 4]> {
    let mut accs: IndexMap<ChartTarget, BboxAccum> = IndexMap::new();
    let mut text_cursor = 0_usize;
    let walk = ChartTargetBboxWalk {
        ox,
        oy,
        pre_shaped,
        sankey_node_stage,
    };
    collect_target_bboxes_walk(&walk, &scene.primitives, &mut text_cursor, &mut accs);
    accs.into_iter()
        .filter_map(|(target, acc)| acc.finish().map(|bbox| (target, bbox)))
        .collect()
}

fn collect_target_bboxes_walk(
    walk: &ChartTargetBboxWalk<'_>,
    primitives: &[ChartPrimitive],
    text_cursor: &mut usize,
    accs: &mut IndexMap<ChartTarget, BboxAccum>,
) {
    for prim in primitives {
        match prim {
            ChartPrimitive::ClipRect { children, .. } => {
                collect_target_bboxes_walk(walk, children, text_cursor, accs);
            }
            ChartPrimitive::Tagged { tag, children } => match tag {
                ChartTag::Chrome(_) => {
                    collect_target_bboxes_walk(walk, children, text_cursor, accs);
                }
                ChartTag::Target { target, .. } => {
                    if let Some(bbox) = compute_primitives_bbox(
                        walk.ox,
                        walk.oy,
                        children,
                        walk.pre_shaped,
                        text_cursor,
                    ) {
                        accs.entry(target.clone())
                            .or_insert_with(BboxAccum::new)
                            .include_bbox(bbox);
                        for container in container_targets_for(target, walk.sankey_node_stage) {
                            accs.entry(container)
                                .or_insert_with(BboxAccum::new)
                                .include_bbox(bbox);
                        }
                    }
                }
            },
            ChartPrimitive::Text(_) => {
                *text_cursor += 1;
            }
            ChartPrimitive::Rect { .. }
            | ChartPrimitive::Line { .. }
            | ChartPrimitive::Path { .. }
            | ChartPrimitive::Polygon { .. }
            | ChartPrimitive::Circle { .. } => {}
        }
    }
}

#[cfg(any(feature = "raster", test))]
struct ChartEmphasisWalk<'a> {
    ox: f32,
    oy: f32,
    pre_shaped: &'a [Option<PreShapedChartText>],
    sankey_node_stage: &'a IndexMap<String, usize>,
    filter: &'a ChartEmphasisFilter<'a>,
}

/// Resolves the resting page-space union bbox of all primitives matching `filter` inside `scene`.
///
/// Returns `None` cleanly when the target emitted zero primitives.
#[cfg(any(feature = "raster", test))]
pub(crate) fn resolve_chart_emphasis_bbox(
    ox: f32,
    oy: f32,
    scene: &ChartScene,
    pre_shaped: &[Option<PreShapedChartText>],
    sankey_node_stage: &IndexMap<String, usize>,
    filter: &ChartEmphasisFilter<'_>,
) -> Option<[f32; 4]> {
    let mut acc = BboxAccum::new();
    let mut text_cursor = 0_usize;
    let walk = ChartEmphasisWalk {
        ox,
        oy,
        pre_shaped,
        sankey_node_stage,
        filter,
    };
    collect_matching_chart_bbox(&walk, &scene.primitives, &mut text_cursor, &mut acc);
    acc.finish()
}

#[cfg(any(feature = "raster", test))]
fn tag_matches_emphasis(
    tag: &ChartTag,
    sankey_node_stage: &IndexMap<String, usize>,
    filter: &ChartEmphasisFilter<'_>,
) -> bool {
    match filter {
        ChartEmphasisFilter::Role(role) => tag.role() == *role,
        ChartEmphasisFilter::Target {
            target: want_target,
            part: want_part,
        } => {
            let ChartTag::Target {
                target: tag_target,
                part: tag_part,
                ..
            } = tag
            else {
                return false;
            };
            if let Some(wp) = want_part
                && wp != tag_part
            {
                return false;
            }
            if tag_target == *want_target {
                return true;
            }
            container_targets_for(tag_target, sankey_node_stage)
                .iter()
                .any(|c| c == *want_target)
        }
    }
}

#[cfg(any(feature = "raster", test))]
fn collect_matching_chart_bbox(
    walk: &ChartEmphasisWalk<'_>,
    primitives: &[ChartPrimitive],
    text_cursor: &mut usize,
    acc: &mut BboxAccum,
) {
    for prim in primitives {
        match prim {
            ChartPrimitive::ClipRect { children, .. } => {
                collect_matching_chart_bbox(walk, children, text_cursor, acc);
            }
            ChartPrimitive::Tagged { tag, children } => {
                if tag_matches_emphasis(tag, walk.sankey_node_stage, walk.filter) {
                    include_primitives_precise(
                        walk.ox,
                        walk.oy,
                        children,
                        walk.pre_shaped,
                        text_cursor,
                        acc,
                    );
                } else {
                    collect_matching_chart_bbox(walk, children, text_cursor, acc);
                }
            }
            ChartPrimitive::Text(_) => {
                *text_cursor += 1;
            }
            ChartPrimitive::Rect { .. }
            | ChartPrimitive::Line { .. }
            | ChartPrimitive::Path { .. }
            | ChartPrimitive::Polygon { .. }
            | ChartPrimitive::Circle { .. } => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use f10_fonts::DEFAULT_LATIN_FONTS;
    use indexmap::IndexMap;

    use super::{
        BboxAccum, ChartEmphasisFilter, bbox_to_positive_rect, collect_chart_target_bboxes,
        include_chart_text_fallback_bounds, preshape_chart_scene, resolve_chart_emphasis_bbox,
    };
    use crate::charts::tag::ChartChromeKind;
    use crate::charts::{
        ChartClipState, ChartCompactMode, ChartPart, ChartPrimitive, ChartRole, ChartScene,
        ChartTag, ChartTarget, ChartText, ChartTextAnchor, ChartTextBaseline, ChartViewport,
    };
    use crate::fonts::FontSet;
    use crate::geometry::{Point, Pt, Rect};
    use crate::spec::Rgba;

    fn bundled_fonts() -> FontSet {
        let mut fonts = FontSet::new();
        for bundled in DEFAULT_LATIN_FONTS {
            fonts.register(bundled.bytes).unwrap();
        }
        fonts
    }

    fn pt(v: f32) -> Pt {
        Pt::new("test", v).unwrap()
    }

    fn chart_text(content: &str, x: f32, y: f32, size: f32, anchor: ChartTextAnchor) -> ChartText {
        ChartText {
            content: content.to_owned(),
            position: Point { x: pt(x), y: pt(y) },
            size: pt(size),
            weight: 400,
            italic: false,
            tnum: false,
            color: Rgba {
                r: 15,
                g: 23,
                b: 42,
                a: 255,
            },
            anchor,
            baseline: ChartTextBaseline::Alphabetic,
            numeric: None,
        }
    }

    #[test]
    fn bbox_to_positive_rect_enforces_finite_positive_dimensions_and_normalizes_neg_zero() {
        let valid = bbox_to_positive_rect([-0.0, -0.0, 24.5, 12.25]).unwrap();
        assert_eq!(valid.x().get().to_bits(), 0.0_f32.to_bits());
        assert_eq!(valid.y().get().to_bits(), 0.0_f32.to_bits());
        assert_eq!(valid.width().get(), 24.5);
        assert_eq!(valid.height().get(), 12.25);

        assert!(bbox_to_positive_rect([10.0, 10.0, 10.0, 20.0]).is_none());
        assert!(bbox_to_positive_rect([10.0, 10.0, 20.0, 10.0]).is_none());
        assert!(bbox_to_positive_rect([20.0, 10.0, 10.0, 20.0]).is_none());
        assert!(bbox_to_positive_rect([f32::NAN, 0.0, 10.0, 10.0]).is_none());
        assert!(bbox_to_positive_rect([0.0, 0.0, f32::INFINITY, 10.0]).is_none());
        assert!(bbox_to_positive_rect([-f32::MAX, 0.0, f32::MAX, 10.0]).is_none());

        let mut acc = BboxAccum::new();
        acc.include_bbox([20.0, 30.0, 5.0, 10.0]);
        assert_eq!(acc.finish(), Some([5.0, 10.0, 20.0, 30.0]));
    }

    #[test]
    fn collect_chart_target_bboxes_keeps_chrome_text_cursor_in_lockstep_with_emphasis_bbox() {
        let fonts = bundled_fonts();
        let w = pt(300.0);
        let h = pt(200.0);
        let target0 = ChartTarget::Bar { category_index: 0 };
        let target1 = ChartTarget::Bar { category_index: 1 };

        // Interleave Chrome text leaves (different lengths/widths) before and between Target text
        // leaves and inside ClipRect so any text_cursor drift breaks bar 0/1 width/position parity.
        let scene = ChartScene {
            viewport: ChartViewport::new(w, h).unwrap(),
            plot_box: Rect::new(pt(20.0), pt(10.0), pt(260.0), pt(170.0)).unwrap(),
            font_families: vec!["Instrument Sans".to_owned()],
            primitives: vec![
                ChartPrimitive::Tagged {
                    tag: ChartTag::Chrome(ChartChromeKind::Axis),
                    children: vec![
                        ChartPrimitive::Text(chart_text(
                            "Very Long Chrome Axis Title",
                            10.0,
                            15.0,
                            12.0,
                            ChartTextAnchor::Start,
                        )),
                        ChartPrimitive::Text(chart_text(
                            "$1,000,000",
                            20.0,
                            30.0,
                            10.0,
                            ChartTextAnchor::End,
                        )),
                    ],
                },
                ChartPrimitive::ClipRect {
                    rect: Rect::new(pt(20.0), pt(10.0), pt(260.0), pt(170.0)).unwrap(),
                    children: vec![
                        ChartPrimitive::Tagged {
                            tag: ChartTag::Chrome(ChartChromeKind::Grid),
                            children: vec![ChartPrimitive::Text(chart_text(
                                "Mid Chrome Tick Label",
                                40.0,
                                180.0,
                                9.0,
                                ChartTextAnchor::Middle,
                            ))],
                        },
                        ChartPrimitive::Tagged {
                            tag: ChartTag::target(target0.clone(), ChartPart::Label, None),
                            children: vec![ChartPrimitive::Text(chart_text(
                                "1",
                                80.0,
                                60.0,
                                8.0,
                                ChartTextAnchor::Middle,
                            ))],
                        },
                    ],
                },
                ChartPrimitive::Tagged {
                    tag: ChartTag::Chrome(ChartChromeKind::Legend),
                    children: vec![ChartPrimitive::Text(chart_text(
                        "Interleaved Legend Chrome Entry",
                        200.0,
                        20.0,
                        11.0,
                        ChartTextAnchor::Start,
                    ))],
                },
                ChartPrimitive::Tagged {
                    tag: ChartTag::target(target1.clone(), ChartPart::Label, None),
                    children: vec![ChartPrimitive::Text(chart_text(
                        "$999,999.99",
                        180.0,
                        90.0,
                        14.0,
                        ChartTextAnchor::Middle,
                    ))],
                },
            ],
            zero_baseline: None,
            compact_mode: ChartCompactMode::Regular,
            clip_state: ChartClipState::Unclipped,
            domains: None,
            category_ticks: None,
            legend: None,
            value_labels: None,
            segment_labels: None,
            end_labels: None,
            stacked_area: None,
            polar: None,
            sankey: None,
            treemap: None,
        };

        let pre_shaped = preshape_chart_scene(&scene, &fonts);
        assert_eq!(pre_shaped.len(), 6);
        let empty_sankey = IndexMap::new();
        let ox = 42.5_f32;
        let oy = 18.25_f32;

        let collected = collect_chart_target_bboxes(ox, oy, &scene, &pre_shaped, &empty_sankey);
        assert_eq!(collected.len(), 2);

        for target in [&target0, &target1] {
            let got = collected[target];
            let expected = resolve_chart_emphasis_bbox(
                ox,
                oy,
                &scene,
                &pre_shaped,
                &empty_sankey,
                &ChartEmphasisFilter::Target { target, part: None },
            )
            .unwrap();
            assert_eq!(got.map(f32::to_bits), expected.map(f32::to_bits));
        }

        // Narrow label "1" at 8pt must have strictly smaller width than "$999,999.99" at 14pt,
        // proving text_cursor did not land on the wide Chrome text slots.
        let r0 = bbox_to_positive_rect(collected[&target0]).unwrap();
        let r1 = bbox_to_positive_rect(collected[&target1]).unwrap();
        assert!(r0.width().get() < r1.width().get() * 0.25);

        // Role filter covers both Data targets and matches their union.
        let data_bbox = resolve_chart_emphasis_bbox(
            ox,
            oy,
            &scene,
            &pre_shaped,
            &empty_sankey,
            &ChartEmphasisFilter::Role(ChartRole::Data),
        )
        .unwrap();
        let mut expected_union = BboxAccum::new();
        expected_union.include_bbox(collected[&target0]);
        expected_union.include_bbox(collected[&target1]);
        assert_eq!(
            data_bbox.map(f32::to_bits),
            expected_union.finish().unwrap().map(f32::to_bits)
        );
    }

    #[test]
    fn include_primitives_precise_skips_empty_and_zero_size_chart_text() {
        let fonts = bundled_fonts();
        let w = pt(200.0);
        let h = pt(120.0);
        let empty_target = ChartTarget::Bar { category_index: 0 };
        let zero_size_target = ChartTarget::Bar { category_index: 1 };
        let mixed_target = ChartTarget::Bar { category_index: 2 };

        let scene = ChartScene {
            viewport: ChartViewport::new(w, h).unwrap(),
            plot_box: Rect::new(pt(10.0), pt(10.0), pt(180.0), pt(100.0)).unwrap(),
            font_families: vec!["Instrument Sans".to_owned()],
            primitives: vec![
                ChartPrimitive::Tagged {
                    tag: ChartTag::target(empty_target.clone(), ChartPart::Label, None),
                    children: vec![ChartPrimitive::Text(chart_text(
                        "",
                        50.0,
                        40.0,
                        10.0,
                        ChartTextAnchor::Middle,
                    ))],
                },
                ChartPrimitive::Tagged {
                    tag: ChartTag::target(zero_size_target.clone(), ChartPart::Label, None),
                    children: vec![ChartPrimitive::Text(chart_text(
                        "Invisible",
                        90.0,
                        50.0,
                        0.0,
                        ChartTextAnchor::Middle,
                    ))],
                },
                ChartPrimitive::Tagged {
                    tag: ChartTag::target(mixed_target.clone(), ChartPart::Shape, None),
                    children: vec![
                        ChartPrimitive::Rect {
                            rect: Rect::new(pt(120.0), pt(30.0), pt(20.0), pt(40.0)).unwrap(),
                            fill: None,
                            stroke: None,
                            radius: Pt::ZERO,
                        },
                        ChartPrimitive::Text(chart_text(
                            "",
                            10.0,
                            10.0,
                            12.0,
                            ChartTextAnchor::Start,
                        )),
                    ],
                },
            ],
            zero_baseline: None,
            compact_mode: ChartCompactMode::Regular,
            clip_state: ChartClipState::Unclipped,
            domains: None,
            category_ticks: None,
            legend: None,
            value_labels: None,
            segment_labels: None,
            end_labels: None,
            stacked_area: None,
            polar: None,
            sankey: None,
            treemap: None,
        };

        let pre_shaped = preshape_chart_scene(&scene, &fonts);
        assert_eq!(pre_shaped.len(), 3);
        assert!(pre_shaped.iter().all(Option::is_none));

        let empty_sankey = IndexMap::new();
        let collected = collect_chart_target_bboxes(10.0, 20.0, &scene, &pre_shaped, &empty_sankey);
        assert!(
            !collected.contains_key(&empty_target),
            "empty ChartText with Some(None) pre_shaped slot must not fabricate fallback bounds"
        );
        assert!(
            !collected.contains_key(&zero_size_target),
            "zero-size ChartText with Some(None) pre_shaped slot must not fabricate fallback bounds"
        );
        assert_eq!(
            collected.get(&mixed_target).copied(),
            Some([130.0, 50.0, 150.0, 90.0]),
            "empty ChartText alongside a rect must not expand the target bbox"
        );
        assert_eq!(
            resolve_chart_emphasis_bbox(
                10.0,
                20.0,
                &scene,
                &pre_shaped,
                &empty_sankey,
                &ChartEmphasisFilter::Target {
                    target: &empty_target,
                    part: None,
                },
            ),
            None
        );
        assert_eq!(
            resolve_chart_emphasis_bbox(
                10.0,
                20.0,
                &scene,
                &pre_shaped,
                &empty_sankey,
                &ChartEmphasisFilter::Target {
                    target: &zero_size_target,
                    part: None,
                },
            ),
            None
        );

        // Fallback path (empty pre_shaped slice and direct include_chart_text_fallback_bounds)
        // must equally skip empty and zero-size ChartText rather than fabricating bounds.
        let fallback_collected =
            collect_chart_target_bboxes(10.0, 20.0, &scene, &[], &empty_sankey);
        assert!(!fallback_collected.contains_key(&empty_target));
        assert!(!fallback_collected.contains_key(&zero_size_target));
        assert_eq!(
            fallback_collected.get(&mixed_target).copied(),
            Some([130.0, 50.0, 150.0, 90.0])
        );

        let mut direct_acc = BboxAccum::new();
        include_chart_text_fallback_bounds(
            10.0,
            20.0,
            &chart_text("", 50.0, 40.0, 10.0, ChartTextAnchor::Middle),
            &mut |x, y, w, h| direct_acc.include_rect(x, y, w, h),
        );
        include_chart_text_fallback_bounds(
            10.0,
            20.0,
            &chart_text("Invisible", 90.0, 50.0, 0.0, ChartTextAnchor::Middle),
            &mut |x, y, w, h| direct_acc.include_rect(x, y, w, h),
        );
        assert_eq!(direct_acc.finish(), None);
    }
}
