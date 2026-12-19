//! Shared inside-bar crown label relocation for vertical and horizontal bar chart presets
//! consumed by `lineOverlay` marker protection, horizontal `referenceLine` avoidance, and
//! `callout` routing.

use crate::charts::bars::{
    HorizontalLabelPlacement, INSIDE_BAR_INSET_COMPACT_PT, INSIDE_BAR_INSET_REGULAR_PT,
    VerticalLabelPlacement, bar_label_gap_pt,
};
use crate::charts::marks::common::mark_label_gap_pt;
use crate::charts::marks::geom::{Aabb, Segment2D, segment_interior_overlap_length};
use crate::charts::marks::scoring::{emit_label_backdrop, expand_label_backdrop};
use crate::charts::scene::{
    ChartError, ChartPrimitive, ChartTextAnchor, ChartTextBaseline, TextBoxMetrics,
    chart_text_aabb, pt_from_f64,
};
use crate::charts::tag::ChartTarget;
use crate::charts::theme::{
    ChartTheme, ResolvedChartViewport, choose_contrasting_color, resolve_legible_label_color,
};
use crate::geometry::{Point, Pt, Rect};
use crate::spec::Rgba;

/// Orientation-specific anchor coordinate and side for a primary bar value/total label.
#[derive(Debug, Clone, Copy)]
pub(crate) enum BarLabelPlacement {
    Vertical {
        placement: VerticalLabelPlacement,
        x: Pt,
    },
    Horizontal {
        placement: HorizontalLabelPlacement,
        y: Pt,
        inner_obstacle_x: Option<(f64, f64)>,
    },
}

impl BarLabelPlacement {
    pub(super) const fn is_horizontal(self) -> bool {
        match self {
            Self::Horizontal { .. } => true,
            Self::Vertical { .. } => false,
        }
    }
}

/// Index span `[start, end)` into `SeriesObstacles::rects` identifying a primary bar label's own
/// host bar rect(s), excluded from non-host bar overlap checks.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct BarObstacleSpan {
    pub(crate) start: usize,
    pub(crate) end: usize,
}

impl BarObstacleSpan {
    pub(crate) const fn new(start: usize, end: usize) -> Self {
        Self { start, end }
    }

    pub(crate) const fn contains(self, idx: usize) -> bool {
        idx >= self.start && idx < self.end
    }

    pub(crate) fn overlaps_non_host_bar(self, cand: Aabb, bar_rects: &[Aabb]) -> bool {
        bar_rects
            .iter()
            .enumerate()
            .any(|(idx, &bar_rect)| !self.contains(idx) && cand.overlaps(bar_rect))
    }
}

/// Availability of a primary bar label's host bar/outermost-segment geometry for endpoint-side
/// `callout` matching vs. inside-bar crown relocation.
///
/// `Occupied(Aabb)` retains geometry for `callout::host_is_on_endpoint_side` (preventing mid-bar
/// callouts from falsely detaching) while blocking `try_relocate_bar_label_crown` so outside total
/// labels never crowd inside an outermost segment that already carries an inside-segment label.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) enum BarHostRect {
    #[default]
    Absent,
    Available(Aabb),
    Occupied(Aabb),
}

impl BarHostRect {
    pub(crate) const fn from_option(rect: Option<Aabb>) -> Self {
        match rect {
            Some(aabb) => Self::Available(aabb),
            None => Self::Absent,
        }
    }

    pub(crate) const fn aabb(self) -> Option<Aabb> {
        match self {
            Self::Absent => None,
            Self::Available(aabb) | Self::Occupied(aabb) => Some(aabb),
        }
    }

    pub(crate) const fn crown_aabb(self) -> Option<Aabb> {
        match self {
            Self::Available(aabb) => Some(aabb),
            Self::Absent | Self::Occupied(_) => None,
        }
    }
}

/// Per-label host geometry for relocating primary bar value/total labels off `lineOverlay`
/// markers, horizontal `referenceLine`s, or `callout` anchors and leaders.
#[derive(Debug, Clone, Copy)]
pub(crate) struct BarLabelHost {
    pub(crate) bar_rect: BarHostRect,
    pub(crate) own_rects: BarObstacleSpan,
    pub(crate) bar_color: Rgba,
    pub(crate) placement: BarLabelPlacement,
    pub(crate) metrics: TextBoxMetrics,
    pub(crate) color: Rgba,
}

/// Per-primary-label bar metadata: either relocatable (`Relocatable`) or already placed inside its
/// own bar (`FixedInside`, e.g. `footballField` inside-bar endpoint labels).
#[derive(Debug, Clone, Copy)]
pub(crate) enum PrimaryBarLabelHost {
    Relocatable(BarLabelHost),
    FixedInside { own_rects: BarObstacleSpan },
}

impl PrimaryBarLabelHost {
    pub(crate) const fn own_rects(self) -> BarObstacleSpan {
        match self {
            Self::Relocatable(host) => host.own_rects,
            Self::FixedInside { own_rects } => own_rects,
        }
    }

    pub(crate) const fn relocatable(self) -> Option<BarLabelHost> {
        match self {
            Self::Relocatable(host) => Some(host),
            Self::FixedInside { .. } => None,
        }
    }
}

/// Outward side of a bar endpoint where a primary bar label originally sits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum BarLabelOutwardSide {
    Above,
    Below,
    Right,
    Left,
}

impl BarLabelHost {
    pub(super) const fn outward_side(self) -> BarLabelOutwardSide {
        match self.placement {
            BarLabelPlacement::Vertical {
                placement: VerticalLabelPlacement::Above,
                ..
            } => BarLabelOutwardSide::Above,
            BarLabelPlacement::Vertical {
                placement: VerticalLabelPlacement::Below,
                ..
            } => BarLabelOutwardSide::Below,
            BarLabelPlacement::Horizontal {
                placement: HorizontalLabelPlacement::Right,
                ..
            } => BarLabelOutwardSide::Right,
            BarLabelPlacement::Horizontal {
                placement: HorizontalLabelPlacement::Left,
                ..
            } => BarLabelOutwardSide::Left,
        }
    }
}

/// Validated relocation result applied to a primary bar text primitive and its obstacle/backdrop state.
#[derive(Debug, Clone, Copy)]
pub(super) struct RelocatedLabel {
    pub(super) position: Point,
    pub(super) anchor: ChartTextAnchor,
    pub(super) baseline: ChartTextBaseline,
    pub(super) color: Rgba,
    pub(super) cand_rect: Rect,
    pub(super) effective: Aabb,
    pub(super) backdrop_rect: Option<Rect>,
}

/// Placement state of a primary chart label across overlay relocation passes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum PrimaryLabelPlacementState {
    Original,
    RelocatedCrown,
    RelocatedOutward,
}

/// Whether a primary chart label was emitted with an opaque backdrop pill before overlay marks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LabelBackdrop {
    None,
    PreEmitted,
}

/// Recorded primary chart label pairing its bounding `Rect` with explicit `unclipped_primitives`
/// `text_prim_idx`, pre-emitted backdrop state, owned rendered label text, and owning `ChartTarget`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PrimaryLabelEntry {
    pub(crate) rect: Rect,
    pub(crate) text_prim_idx: Option<usize>,
    pub(crate) backdrop: LabelBackdrop,
    pub(crate) text: String,
    pub(crate) target: ChartTarget,
}

impl PrimaryLabelEntry {
    pub(crate) fn new(rect: Rect, text_prim_idx: usize, text: String, target: ChartTarget) -> Self {
        Self {
            rect,
            text_prim_idx: Some(text_prim_idx),
            backdrop: LabelBackdrop::None,
            text,
            target,
        }
    }

    pub(crate) fn with_backdrop(
        rect: Rect,
        text_prim_idx: usize,
        backdrop: LabelBackdrop,
        text: String,
        target: ChartTarget,
    ) -> Self {
        Self {
            rect,
            text_prim_idx: Some(text_prim_idx),
            backdrop,
            text,
            target,
        }
    }

    #[cfg(test)]
    pub(crate) fn obstacle_only(rect: Rect) -> Self {
        Self {
            rect,
            text_prim_idx: None,
            backdrop: LabelBackdrop::None,
            text: String::new(),
            target: ChartTarget::Bar { category_index: 0 },
        }
    }
}

/// Consolidated per-label metadata and mutable overlay state for one primary chart label.
#[derive(Debug, Clone, Copy)]
pub(super) struct PrimaryLabelSlot {
    pub(super) host: Option<BarLabelHost>,
    pub(super) own_rects: BarObstacleSpan,
    pub(super) backdrop_rect: Option<Rect>,
    pub(super) state: PrimaryLabelPlacementState,
}

/// Unified primary-label state table shared across `lineOverlay` protection, horizontal
/// `referenceLine` avoidance, `callout` bar-label routing, and deferred backdrop emission
/// (replacing parallel index-synced slices).
pub(super) struct PrimaryLabelTable<'a> {
    pub(super) entries: &'a mut [PrimaryLabelEntry],
    pub(super) slots: Vec<PrimaryLabelSlot>,
    pub(super) obs_start: usize,
    pub(super) has_bar_hosts: bool,
}

impl<'a> PrimaryLabelTable<'a> {
    pub(super) fn new(
        entries: &'a mut [PrimaryLabelEntry],
        hosts: Option<&[PrimaryBarLabelHost]>,
        obs_start: usize,
    ) -> Self {
        let slots = (0..entries.len())
            .map(|i| {
                let raw_host = hosts.and_then(|slice| slice.get(i).copied());
                PrimaryLabelSlot {
                    host: raw_host.and_then(PrimaryBarLabelHost::relocatable),
                    own_rects: raw_host.map_or_default(PrimaryBarLabelHost::own_rects),
                    backdrop_rect: None,
                    state: PrimaryLabelPlacementState::Original,
                }
            })
            .collect();
        Self {
            entries,
            slots,
            obs_start,
            has_bar_hosts: hosts.is_some(),
        }
    }

    pub(super) const fn len(&self) -> usize {
        self.entries.len()
    }

    pub(super) const fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub(super) fn rect(&self, label_idx: usize) -> Option<Rect> {
        self.entries.get(label_idx).map(|entry| entry.rect)
    }

    pub(super) fn text(&self, label_idx: usize) -> Option<&str> {
        self.entries.get(label_idx).map(|entry| entry.text.as_str())
    }

    pub(super) fn text_prim_idx(&self, label_idx: usize) -> Option<usize> {
        self.entries
            .get(label_idx)
            .and_then(|entry| entry.text_prim_idx)
    }

    pub(super) fn backdrop(&self, label_idx: usize) -> LabelBackdrop {
        self.entries
            .get(label_idx)
            .map_or(LabelBackdrop::None, |entry| entry.backdrop)
    }

    pub(super) const fn obs_idx(&self, label_idx: usize) -> usize {
        self.obs_start + label_idx
    }

    pub(super) fn set_segment_backdrop(
        &mut self,
        label_idx: usize,
        pill_rect: Rect,
        hard_obstacles: &mut [Aabb],
    ) {
        if let Some(slot) = self.slots.get_mut(label_idx) {
            slot.backdrop_rect = Some(pill_rect);
        }
        if let Some(obs_slot) = hard_obstacles.get_mut(self.obs_idx(label_idx)) {
            *obs_slot = Aabb::from_rect(pill_rect);
        }
    }

    pub(super) fn apply_relocation(
        &mut self,
        label_idx: usize,
        relocated: RelocatedLabel,
        state: PrimaryLabelPlacementState,
        unclipped_primitives: &mut [ChartPrimitive],
        hard_obstacles: &mut [Aabb],
    ) {
        let obs_idx = self.obs_idx(label_idx);
        let text_prim_idx = self.text_prim_idx(label_idx);
        if let Some(slot) = self.slots.get_mut(label_idx) {
            if let Some(t_idx) = text_prim_idx
                && let Some(text) = unclipped_primitives
                    .get_mut(t_idx)
                    .and_then(ChartPrimitive::as_text_mut)
            {
                text.position = relocated.position;
                text.anchor = relocated.anchor;
                text.baseline = relocated.baseline;
                text.color = relocated.color;
            }
            slot.backdrop_rect = relocated.backdrop_rect;
            slot.state = state;
        }
        if let Some(entry_slot) = self.entries.get_mut(label_idx) {
            entry_slot.rect = relocated.cand_rect;
        }
        if let Some(obs_slot) = hard_obstacles.get_mut(obs_idx) {
            *obs_slot = relocated.effective;
        }
    }

    pub(super) fn emit_backdrops(
        &self,
        out: &mut Vec<ChartPrimitive>,
        callout_fill: Rgba,
    ) -> Result<(), ChartError> {
        for (slot, entry) in self.slots.iter().zip(self.entries.iter()) {
            if let Some(pill_rect) = slot.backdrop_rect {
                emit_label_backdrop(out, pill_rect, callout_fill, entry.target.clone())?;
            }
        }
        Ok(())
    }
}

/// Unvalidated candidate text placement fed into `validate_relocation_candidate`.
#[derive(Debug, Clone, Copy)]
pub(super) struct RelocationCandidate {
    pub(super) position: Point,
    pub(super) anchor: ChartTextAnchor,
    pub(super) baseline: ChartTextBaseline,
    pub(super) base_color: Rgba,
    pub(super) host_color: Rgba,
    pub(super) cand_rect: Rect,
}

/// Read-only viewport, theme, and obstacle environment for bar-label relocation checks.
#[derive(Clone, Copy)]
pub(super) struct RelocationEnv<'a> {
    pub(super) resolved_vp: ResolvedChartViewport,
    pub(super) theme: &'a ChartTheme,
    pub(super) viewport_aabb: Aabb,
    pub(super) marker_obstacles: &'a [Aabb],
    pub(super) line_overlay_segments: &'a [Segment2D],
    pub(super) hard_obstacles: &'a [Aabb],
    pub(super) series_bar_rects: &'a [Aabb],
}

/// Validates a candidate bar-label placement against `lineOverlay` polylines (expanding a
/// `calloutFill` backdrop pill with contrast re-gating when intersected), viewport bounds,
/// point/marker obstacles, non-host series bar rects, and other `hard_obstacles` (excluding
/// `self_obs_idx`).
pub(super) fn validate_relocation_candidate(
    cand_in: RelocationCandidate,
    self_obs_idx: usize,
    own_rects: BarObstacleSpan,
    env: RelocationEnv<'_>,
) -> Result<Option<RelocatedLabel>, ChartError> {
    let is_compact = env.resolved_vp.is_compact;
    let cand = Aabb::from_rect(cand_in.cand_rect);
    let hits_segment = env
        .line_overlay_segments
        .iter()
        .any(|&seg| segment_interior_overlap_length(seg, cand) > 0.0);
    let (effective, backdrop_rect, color) = if hits_segment {
        let pill_rect =
            expand_label_backdrop(cand, is_compact).to_rect("primary_label.backdrop")?;
        let resolved_color = resolve_legible_label_color(
            cand_in.host_color,
            env.theme.callout_fill,
            env.theme.label_color,
        );
        (Aabb::from_rect(pill_rect), Some(pill_rect), resolved_color)
    } else {
        (cand, None, cand_in.base_color)
    };

    if effective.exceeds(env.viewport_aabb) {
        return Ok(None);
    }
    if env.marker_obstacles.iter().any(|&m| effective.overlaps(m)) {
        return Ok(None);
    }
    if own_rects.overlaps_non_host_bar(effective, env.series_bar_rects) {
        return Ok(None);
    }
    if env
        .hard_obstacles
        .iter()
        .enumerate()
        .any(|(idx, &obs)| idx != self_obs_idx && effective.overlaps(obs))
    {
        return Ok(None);
    }

    Ok(Some(RelocatedLabel {
        position: cand_in.position,
        anchor: cand_in.anchor,
        baseline: cand_in.baseline,
        color,
        cand_rect: cand_in.cand_rect,
        effective,
        backdrop_rect,
    }))
}

/// Attempts to relocate a primary bar label inside its host bar crown (vertical top/bottom or
/// horizontal left/right end) using the unified `bar_label_gap_pt` along-bar inset (`3.5pt`
/// regular / `2.5pt` compact, clearing `callout_dot_outer_radius_pt`), WCAG contrasting text
/// color, and `2`-ULP `f32` quantization compensation along the bar axis.
pub(super) fn try_relocate_bar_label_crown(
    host: BarLabelHost,
    self_obs_idx: usize,
    env: RelocationEnv<'_>,
) -> Result<Option<RelocatedLabel>, ChartError> {
    let Some(bar) = host.bar_rect.crown_aabb() else {
        return Ok(None);
    };
    let is_compact = env.resolved_vp.is_compact;
    let inset_along = bar_label_gap_pt(env.resolved_vp);

    let (pos, anchor, baseline, cand_rect, fits_inside) = match host.placement {
        BarLabelPlacement::Vertical { placement, x } => {
            let cap_h = f64::from(host.metrics.cap_height.get());
            let asc = f64::from(host.metrics.ascent.get()).max(cap_h);
            let desc = f64::from(host.metrics.descent.get());
            let inset_x = if is_compact {
                INSIDE_BAR_INSET_COMPACT_PT
            } else {
                INSIDE_BAR_INSET_REGULAR_PT
            };
            let inset_y = inset_along;
            let (y_f64, baseline) = match placement {
                VerticalLabelPlacement::Above => (
                    bar.top + inset_y + (asc - cap_h),
                    ChartTextBaseline::Hanging,
                ),
                VerticalLabelPlacement::Below => {
                    (bar.bottom - inset_y - desc, ChartTextBaseline::Alphabetic)
                }
            };
            let mut y_pt = pt_from_f64("value_label.y", y_f64)?;
            let mut pos = Point { x, y: y_pt };
            let mut cand_rect =
                chart_text_aabb(pos, ChartTextAnchor::Middle, baseline, host.metrics)?;
            let mut cand = Aabb::from_rect(cand_rect);
            // Compensate at most 2 ULPs of f32 quantization on the anchored inset edge so tall bars
            // never fail strict `>= bar.top + inset_y` / `<= bar.bottom - inset_y` due to rounding.
            for _ in 0..2 {
                let needs_nudge = match placement {
                    VerticalLabelPlacement::Above => cand.top < bar.top + inset_y,
                    VerticalLabelPlacement::Below => cand.bottom > bar.bottom - inset_y,
                };
                if !needs_nudge {
                    break;
                }
                let nudged = match placement {
                    VerticalLabelPlacement::Above => y_pt.get().next_up(),
                    VerticalLabelPlacement::Below => y_pt.get().next_down(),
                };
                if !nudged.is_finite() {
                    break;
                }
                y_pt = Pt::new("value_label.y", nudged)?;
                pos = Point { x, y: y_pt };
                cand_rect = chart_text_aabb(pos, ChartTextAnchor::Middle, baseline, host.metrics)?;
                cand = Aabb::from_rect(cand_rect);
            }
            let fits = cand.left >= bar.left + inset_x
                && cand.right <= bar.right - inset_x
                && cand.top >= bar.top + inset_y
                && cand.bottom <= bar.bottom - inset_y;
            (pos, ChartTextAnchor::Middle, baseline, cand_rect, fits)
        }
        BarLabelPlacement::Horizontal {
            placement,
            y,
            inner_obstacle_x,
        } => {
            let (x_f64, anchor) = match placement {
                HorizontalLabelPlacement::Right => (bar.right - inset_along, ChartTextAnchor::End),
                HorizontalLabelPlacement::Left => (bar.left + inset_along, ChartTextAnchor::Start),
            };
            let baseline = ChartTextBaseline::CapCenter;
            let mut x_pt = pt_from_f64("value_label.x", x_f64)?;
            let mut pos = Point { x: x_pt, y };
            let mut cand_rect = chart_text_aabb(pos, anchor, baseline, host.metrics)?;
            let mut cand = Aabb::from_rect(cand_rect);
            // Compensate at most 2 ULPs of f32 quantization on the anchored inset edge along X.
            for _ in 0..2 {
                let needs_nudge = match placement {
                    HorizontalLabelPlacement::Right => cand.right > bar.right - inset_along,
                    HorizontalLabelPlacement::Left => cand.left < bar.left + inset_along,
                };
                if !needs_nudge {
                    break;
                }
                let nudged = match placement {
                    HorizontalLabelPlacement::Right => x_pt.get().next_down(),
                    HorizontalLabelPlacement::Left => x_pt.get().next_up(),
                };
                if !nudged.is_finite() {
                    break;
                }
                x_pt = Pt::new("value_label.x", nudged)?;
                pos = Point { x: x_pt, y };
                cand_rect = chart_text_aabb(pos, anchor, baseline, host.metrics)?;
                cand = Aabb::from_rect(cand_rect);
            }
            let clears_inner = inner_obstacle_x.is_none_or(|(ol, or)| {
                cand.right + inset_along <= ol || cand.left >= or + inset_along
            });
            let fits = cand.left >= bar.left + inset_along
                && cand.right <= bar.right - inset_along
                && cand.top >= bar.top
                && cand.bottom <= bar.bottom
                && clears_inner;
            (pos, anchor, baseline, cand_rect, fits)
        }
    };

    if !fits_inside {
        return Ok(None);
    }

    let inside_color = choose_contrasting_color(
        host.bar_color,
        env.theme.marker_halo_color,
        env.theme.label_color,
        env.theme.marker_halo_color,
    );
    validate_relocation_candidate(
        RelocationCandidate {
            position: pos,
            anchor,
            baseline,
            base_color: inside_color,
            host_color: host.color,
            cand_rect,
        },
        self_obs_idx,
        host.own_rects,
        env,
    )
}

/// Relocates a primary bar value/total label off colliding marker obstacles: first tries inside
/// its host bar crown (with WCAG-contrasting text), else shifts iteratively outward along the bar
/// axis past all colliding markers in `env.marker_obstacles`.
pub(super) fn try_relocate_bar_label_off_markers(
    host: BarLabelHost,
    raw_rect: Rect,
    self_obs_idx: usize,
    env: RelocationEnv<'_>,
) -> Result<Option<(RelocatedLabel, PrimaryLabelPlacementState)>, ChartError> {
    // Candidate A: inside bar crown (when the host bar/outermost segment drew).
    if let Some(relocated) = try_relocate_bar_label_crown(host, self_obs_idx, env)? {
        return Ok(Some((
            relocated,
            PrimaryLabelPlacementState::RelocatedCrown,
        )));
    }

    // Candidate B: iterative outward shift past all colliding marker(s) along the bar axis.
    let shift_gap = mark_label_gap_pt(env.resolved_vp.is_compact);
    let mut cur_rect = raw_rect;
    let mut cur_aabb = Aabb::from_rect(cur_rect);
    let mut cur_placement: Option<(Point, ChartTextAnchor, ChartTextBaseline)> = None;

    match host.placement {
        BarLabelPlacement::Vertical { placement, x } => {
            let cap_h = f64::from(host.metrics.cap_height.get());
            let asc = f64::from(host.metrics.ascent.get()).max(cap_h);
            let desc = f64::from(host.metrics.descent.get());
            for _ in 0..env.marker_obstacles.len() {
                let mut min_top = f64::INFINITY;
                let mut max_bottom = f64::NEG_INFINITY;
                let mut hit_any = false;
                for &m in env.marker_obstacles {
                    if cur_aabb.overlaps(m) {
                        hit_any = true;
                        min_top = min_top.min(m.top);
                        max_bottom = max_bottom.max(m.bottom);
                    }
                }
                if !hit_any {
                    break;
                }
                let (y_f64, baseline) = match placement {
                    VerticalLabelPlacement::Above => {
                        (min_top - shift_gap - desc, ChartTextBaseline::Alphabetic)
                    }
                    VerticalLabelPlacement::Below => (
                        max_bottom + shift_gap + (asc - cap_h),
                        ChartTextBaseline::Hanging,
                    ),
                };
                let pos = Point {
                    x,
                    y: pt_from_f64("value_label.y", y_f64)?,
                };
                cur_rect = chart_text_aabb(pos, ChartTextAnchor::Middle, baseline, host.metrics)?;
                cur_aabb = Aabb::from_rect(cur_rect);
                cur_placement = Some((pos, ChartTextAnchor::Middle, baseline));
            }
        }
        BarLabelPlacement::Horizontal { placement, y, .. } => {
            for _ in 0..env.marker_obstacles.len() {
                let mut max_right = f64::NEG_INFINITY;
                let mut min_left = f64::INFINITY;
                let mut hit_any = false;
                for &m in env.marker_obstacles {
                    if cur_aabb.overlaps(m) {
                        hit_any = true;
                        max_right = max_right.max(m.right);
                        min_left = min_left.min(m.left);
                    }
                }
                if !hit_any {
                    break;
                }
                let (x_f64, anchor) = match placement {
                    HorizontalLabelPlacement::Right => {
                        (max_right + shift_gap, ChartTextAnchor::Start)
                    }
                    HorizontalLabelPlacement::Left => (min_left - shift_gap, ChartTextAnchor::End),
                };
                let pos = Point {
                    x: pt_from_f64("value_label.x", x_f64)?,
                    y,
                };
                cur_rect =
                    chart_text_aabb(pos, anchor, ChartTextBaseline::CapCenter, host.metrics)?;
                cur_aabb = Aabb::from_rect(cur_rect);
                cur_placement = Some((pos, anchor, ChartTextBaseline::CapCenter));
            }
        }
    }

    if let Some((position, anchor, baseline)) = cur_placement {
        return Ok(validate_relocation_candidate(
            RelocationCandidate {
                position,
                anchor,
                baseline,
                base_color: host.color,
                host_color: host.color,
                cand_rect: cur_rect,
            },
            self_obs_idx,
            host.own_rects,
            env,
        )?
        .map(|relocated| (relocated, PrimaryLabelPlacementState::RelocatedOutward)));
    }

    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::{
        BarHostRect, BarLabelHost, BarLabelPlacement, BarObstacleSpan, RelocationEnv,
        try_relocate_bar_label_crown,
    };
    use crate::charts::bars::{HorizontalLabelPlacement, VerticalLabelPlacement, bar_label_gap_pt};
    use crate::charts::marks::callout::callout_dot_outer_radius_pt;
    use crate::charts::marks::geom::{Aabb, Segment2D};
    use crate::charts::scene::{ChartTextAnchor, ChartTextBaseline, ChartViewport, TextBoxMetrics};
    use crate::charts::tests::{pt, rgb, sample_theme};

    fn sample_metrics() -> TextBoxMetrics {
        TextBoxMetrics {
            width: pt(24.0),
            ascent: pt(7.0),
            descent: pt(2.0),
            cap_height: pt(6.0),
        }
    }

    #[test]
    fn vertical_crown_clearance_and_contrast_regular_and_compact() {
        let theme = sample_theme();
        let bar = Aabb::from_ltrb(100.0, 40.0, 140.0, 130.0);
        let host = BarLabelHost {
            bar_rect: BarHostRect::Available(bar),
            own_rects: BarObstacleSpan::default(),
            bar_color: rgb(30, 58, 138), // dark navy -> light contrasting inside text
            placement: BarLabelPlacement::Vertical {
                placement: VerticalLabelPlacement::Above,
                x: pt(120.0),
            },
            metrics: sample_metrics(),
            color: theme.label_color,
        };

        for (w, h, expect_compact) in [(420.0, 220.0, false), (260.0, 150.0, true)] {
            let vp = ChartViewport::new(pt(w), pt(h)).unwrap();
            let resolved_vp = theme.resolve_viewport(vp).unwrap();
            assert_eq!(resolved_vp.is_compact, expect_compact);
            let viewport_aabb = Aabb::from_viewport(vp);
            let env = RelocationEnv {
                resolved_vp,
                theme: &theme,
                viewport_aabb,
                marker_obstacles: &[],
                line_overlay_segments: &[],
                hard_obstacles: &[],
                series_bar_rects: &[],
            };

            let reloc = try_relocate_bar_label_crown(host, 0, env)
                .unwrap()
                .expect("expected vertical crown relocation");
            let dot_gap = bar_label_gap_pt(resolved_vp);
            assert_eq!(reloc.anchor, ChartTextAnchor::Middle);
            assert_eq!(reloc.baseline, ChartTextBaseline::Hanging);
            assert_eq!(reloc.color, theme.marker_halo_color);
            assert!(reloc.effective.top >= bar.top + dot_gap);
            // Must strictly clear callout dot centered on bar top `(120.0, 40.0)`.
            assert!(!reloc.effective.intersects_circle(
                120.0,
                bar.top,
                callout_dot_outer_radius_pt(expect_compact)
            ));

            // Negative bar (`Below`) anchors near `bar.bottom` with Alphabetic baseline.
            let neg_host = BarLabelHost {
                placement: BarLabelPlacement::Vertical {
                    placement: VerticalLabelPlacement::Below,
                    x: pt(120.0),
                },
                ..host
            };
            let neg_reloc = try_relocate_bar_label_crown(neg_host, 0, env)
                .unwrap()
                .expect("expected negative vertical crown relocation");
            assert_eq!(neg_reloc.baseline, ChartTextBaseline::Alphabetic);
            assert!(neg_reloc.effective.bottom <= bar.bottom - dot_gap);
            assert!(!neg_reloc.effective.intersects_circle(
                120.0,
                bar.bottom,
                callout_dot_outer_radius_pt(expect_compact)
            ));
        }
    }

    #[test]
    fn horizontal_crown_flips_anchor_clears_callout_dot_and_respects_inner_obstacle() {
        let theme = sample_theme();
        let vp = ChartViewport::new(pt(420.0), pt(220.0)).unwrap();
        let resolved_vp = theme.resolve_viewport(vp).unwrap();
        let viewport_aabb = Aabb::from_viewport(vp);
        let gap = bar_label_gap_pt(resolved_vp);
        let bar = Aabb::from_ltrb(80.0, 60.0, 200.0, 74.0); // height = 14pt, text height = 9pt (Y inset = 0pt)
        let metrics = sample_metrics(); // width = 24pt

        let env = RelocationEnv {
            resolved_vp,
            theme: &theme,
            viewport_aabb,
            marker_obstacles: &[],
            line_overlay_segments: &[],
            hard_obstacles: &[],
            series_bar_rects: &[],
        };

        // Right-side horizontal label moves inside with `ChartTextAnchor::End` and clears dot at `bar.right`.
        let right_host = BarLabelHost {
            bar_rect: BarHostRect::Available(bar),
            own_rects: BarObstacleSpan::default(),
            bar_color: rgb(30, 58, 138),
            placement: BarLabelPlacement::Horizontal {
                placement: HorizontalLabelPlacement::Right,
                y: pt(67.0),
                inner_obstacle_x: None,
            },
            metrics,
            color: theme.label_color,
        };
        let right_reloc = try_relocate_bar_label_crown(right_host, 0, env)
            .unwrap()
            .expect("expected horizontal Right crown relocation");
        assert_eq!(right_reloc.anchor, ChartTextAnchor::End);
        assert_eq!(right_reloc.baseline, ChartTextBaseline::CapCenter);
        assert!(right_reloc.effective.right <= bar.right - gap);
        assert!(right_reloc.effective.top >= bar.top && right_reloc.effective.bottom <= bar.bottom);
        assert!(!right_reloc.effective.intersects_circle(
            bar.right,
            67.0,
            callout_dot_outer_radius_pt(false)
        ));

        // Left-side horizontal label moves inside with `ChartTextAnchor::Start` and clears dot at `bar.left`.
        let left_host = BarLabelHost {
            placement: BarLabelPlacement::Horizontal {
                placement: HorizontalLabelPlacement::Left,
                y: pt(67.0),
                inner_obstacle_x: None,
            },
            ..right_host
        };
        let left_reloc = try_relocate_bar_label_crown(left_host, 0, env)
            .unwrap()
            .expect("expected horizontal Left crown relocation");
        assert_eq!(left_reloc.anchor, ChartTextAnchor::Start);
        assert!(left_reloc.effective.left >= bar.left + gap);
        assert!(!left_reloc.effective.intersects_circle(
            bar.left,
            67.0,
            callout_dot_outer_radius_pt(false)
        ));

        // `footballField` midpoint diamond or opposite inside label blocks crown when closer than `gap`.
        // `right_reloc` spans `[bar.right - gap - 24, bar.right - gap] = [172.5, 196.5]`.
        let blocked_host = BarLabelHost {
            placement: BarLabelPlacement::Horizontal {
                placement: HorizontalLabelPlacement::Right,
                y: pt(67.0),
                inner_obstacle_x: Some((160.0, 170.0)), // 172.5 - 170.0 = 2.5 < 3.5 -> blocked!
            },
            ..right_host
        };
        assert!(
            try_relocate_bar_label_crown(blocked_host, 0, env)
                .unwrap()
                .is_none(),
            "expected inner_obstacle_x within bar_label_gap_pt to reject horizontal crown relocation"
        );

        let clear_host = BarLabelHost {
            placement: BarLabelPlacement::Horizontal {
                placement: HorizontalLabelPlacement::Right,
                y: pt(67.0),
                inner_obstacle_x: Some((150.0, 168.0)), // 172.5 - 168.0 = 4.5 >= 3.5 -> clear!
            },
            ..right_host
        };
        assert!(
            try_relocate_bar_label_crown(clear_host, 0, env)
                .unwrap()
                .is_some(),
            "expected inner_obstacle_x >= bar_label_gap_pt away to allow horizontal crown relocation"
        );
    }

    #[test]
    fn crown_relocation_rejects_marker_obstacles_and_adds_backdrop_on_line_overlay_segment() {
        let theme = sample_theme();
        let vp = ChartViewport::new(pt(420.0), pt(220.0)).unwrap();
        let resolved_vp = theme.resolve_viewport(vp).unwrap();
        let viewport_aabb = Aabb::from_viewport(vp);
        let bar = Aabb::from_ltrb(100.0, 50.0, 140.0, 180.0);
        let host = BarLabelHost {
            bar_rect: BarHostRect::Available(bar),
            own_rects: BarObstacleSpan::default(),
            bar_color: rgb(30, 58, 138),
            placement: BarLabelPlacement::Vertical {
                placement: VerticalLabelPlacement::Above,
                x: pt(120.0),
            },
            metrics: sample_metrics(),
            color: theme.label_color,
        };

        // `BarHostRect::Occupied` preserves `aabb()` while blocking `crown_aabb()` and crown relocation.
        assert_eq!(BarHostRect::Absent.aabb(), None);
        assert_eq!(BarHostRect::Absent.crown_aabb(), None);
        assert_eq!(BarHostRect::Available(bar).aabb(), Some(bar));
        assert_eq!(BarHostRect::Available(bar).crown_aabb(), Some(bar));
        assert_eq!(BarHostRect::Occupied(bar).aabb(), Some(bar));
        assert_eq!(BarHostRect::Occupied(bar).crown_aabb(), None);
        let occupied_host = BarLabelHost {
            bar_rect: BarHostRect::Occupied(bar),
            ..host
        };
        let env_open = RelocationEnv {
            resolved_vp,
            theme: &theme,
            viewport_aabb,
            marker_obstacles: &[],
            line_overlay_segments: &[],
            hard_obstacles: &[],
            series_bar_rects: &[],
        };
        assert!(
            try_relocate_bar_label_crown(occupied_host, 0, env_open)
                .unwrap()
                .is_none(),
            "Occupied outermost segment must never accept crown relocation of total label"
        );

        // Marker obstacle inside the crown blocks relocation.
        let env_marker = RelocationEnv {
            resolved_vp,
            theme: &theme,
            viewport_aabb,
            marker_obstacles: &[Aabb::from_ltrb(116.0, 54.0, 124.0, 62.0)],
            line_overlay_segments: &[],
            hard_obstacles: &[],
            series_bar_rects: &[],
        };
        assert!(
            try_relocate_bar_label_crown(host, 0, env_marker)
                .unwrap()
                .is_none()
        );

        // Polyline segment crossing the crown produces an expanded backdrop pill whose top edge
        // expands toward `bar.top` (into the callout dot radius, letting Stage 1 detect the hit).
        let env_seg = RelocationEnv {
            resolved_vp,
            theme: &theme,
            viewport_aabb,
            marker_obstacles: &[],
            line_overlay_segments: &[Segment2D {
                x1: 80.0,
                y1: 58.0,
                x2: 160.0,
                y2: 58.0,
            }],
            hard_obstacles: &[],
            series_bar_rects: &[],
        };
        let backed = try_relocate_bar_label_crown(host, 0, env_seg)
            .unwrap()
            .expect("expected polyline-crossing crown to emit backdrop pill");
        assert!(backed.backdrop_rect.is_some());
        // Expanded pill (`3.5 - 0.75 = 2.75 < 2.875`) enters the callout dot outer radius.
        assert!(backed.effective.intersects_circle(
            120.0,
            bar.top,
            callout_dot_outer_radius_pt(false)
        ));

        // Own host bar rect (inside `own_rects`) is ignored, while an adjacent non-host bar rect
        // overlapping either the candidate or its expanded segment backdrop pill blocks relocation.
        let own_host = BarLabelHost {
            own_rects: BarObstacleSpan::new(0, 1),
            ..host
        };
        let env_own_only = RelocationEnv {
            series_bar_rects: &[bar],
            ..env_seg
        };
        assert!(
            try_relocate_bar_label_crown(own_host, 0, env_own_only)
                .unwrap()
                .is_some(),
            "own host bar rect in own_rects must not block crown relocation"
        );
        // Narrow bar (width 28pt, text width 24pt, inset_x 1.5pt -> text spans [102, 126];
        // backdrop expands horizontally by 2.5pt to [99.5, 128.5], touching adjacent bar at 128.2).
        let narrow_bar = Aabb::from_ltrb(100.0, 50.0, 128.0, 180.0);
        let adjacent_bar = Aabb::from_ltrb(128.2, 40.0, 156.0, 180.0);
        let narrow_host = BarLabelHost {
            bar_rect: BarHostRect::Available(narrow_bar),
            own_rects: BarObstacleSpan::new(0, 1),
            placement: BarLabelPlacement::Vertical {
                placement: VerticalLabelPlacement::Above,
                x: pt(114.0),
            },
            ..host
        };
        let env_adj_no_seg = RelocationEnv {
            resolved_vp,
            theme: &theme,
            viewport_aabb,
            marker_obstacles: &[],
            line_overlay_segments: &[],
            hard_obstacles: &[],
            series_bar_rects: &[narrow_bar, adjacent_bar],
        };
        assert!(
            try_relocate_bar_label_crown(narrow_host, 0, env_adj_no_seg)
                .unwrap()
                .is_some(),
            "without backdrop expansion, crown stays inside narrow_bar and clears adjacent_bar"
        );
        let env_adj_with_seg = RelocationEnv {
            line_overlay_segments: &[Segment2D {
                x1: 80.0,
                y1: 58.0,
                x2: 160.0,
                y2: 58.0,
            }],
            ..env_adj_no_seg
        };
        assert!(
            try_relocate_bar_label_crown(narrow_host, 0, env_adj_with_seg)
                .unwrap()
                .is_none(),
            "expanded segment backdrop pill overlapping adjacent non-host bar must reject relocation"
        );
    }
}
