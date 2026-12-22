import type { ChartTarget, ChartTargets } from "../../audit.js";
import { F10Error } from "../../errors.js";
import { clamp01, lerp, normalizeZero } from "../easing.js";
import { STACKED_BAR_PRESETS, chartTargetKey } from "../resolver/index.js";
import type { ChartPart, ChartRole } from "../runtime.js";
import {
  compensatePoolDim,
  computeMembershipShare,
  computePoolDim,
  evaluateAttentionWeight,
} from "./attention.js";
import type {
  ActiveSpotlightSample,
  FrameOverrideComposer,
  PageSpotlightCoverage,
} from "./attention.js";
import { CHART_OPACITY_EPS } from "./types.js";
import type { TimedSpotlightAction } from "./types.js";

// ---------------------------------------------------------------------------
// Unified 5-tier chart opacity resolver (mirrors Rust `chart.rs:415-504` 1:1)
// ---------------------------------------------------------------------------

function chartTargetRole(target: ChartTarget): "data" | "mark" {
  switch (target.kind) {
    case "bar":
    case "groupedBar":
    case "stackedSegment":
    case "stackCategory":
    case "bridgeStep":
    case "series":
    case "range":
    case "xyPoint":
    case "slice":
    case "donutCenter":
    case "tile":
    case "treemapGroup":
    case "sankeyStage":
    case "sankeyNode":
    case "sankeyLink":
      return "data";
    case "mark":
      return "mark";
    default: {
      const exhaustive: never = target;
      throw new F10Error("INVALID_VALUE", `unexpected ChartTarget: ${String(exhaustive)}`);
    }
  }
}

type ChartTargetTierKind = "containerA" | "containerB" | "leaf";

function chartTargetTierKind(target: ChartTarget): ChartTargetTierKind {
  switch (target.kind) {
    case "series":
    case "treemapGroup":
    case "sankeyStage":
      return "containerA";
    case "stackCategory":
      return "containerB";
    case "bar":
    case "groupedBar":
    case "stackedSegment":
    case "bridgeStep":
    case "range":
    case "xyPoint":
    case "slice":
    case "donutCenter":
    case "tile":
    case "sankeyNode":
    case "sankeyLink":
    case "mark":
      return "leaf";
    default: {
      const exhaustive: never = target;
      throw new F10Error("INVALID_VALUE", `unexpected ChartTarget: ${String(exhaustive)}`);
    }
  }
}

/**
 * Exact mirror of Rust `container_targets_for` (`chart.rs:415-462`):
 * `Series` < `StackCategory` < `TreemapGroup` < `SankeyStage`.
 */
function chartAncestorsOf(
  target: ChartTarget,
  chart: ChartTargets | undefined,
): readonly ChartTarget[] {
  switch (target.kind) {
    case "groupedBar":
    case "xyPoint":
      return [{ kind: "series", seriesIndex: target.seriesIndex }];
    case "stackedSegment":
      return [
        { kind: "series", seriesIndex: target.seriesIndex },
        { kind: "stackCategory", categoryIndex: target.categoryIndex },
      ];
    case "tile":
      return target.groupIndex !== undefined
        ? [{ kind: "treemapGroup", groupIndex: target.groupIndex }]
        : [];
    case "sankeyNode": {
      const stage = chart?.sankeyStages?.find((s) => s.nodeIds.includes(target.nodeId));
      return stage !== undefined ? [{ kind: "sankeyStage", stageIndex: stage.stageIndex }] : [];
    }
    case "bar":
    case "stackCategory":
    case "bridgeStep":
    case "series":
    case "range":
    case "slice":
    case "donutCenter":
    case "treemapGroup":
    case "sankeyStage":
    case "sankeyLink":
    case "mark":
      return [];
    default: {
      const exhaustive: never = target;
      throw new F10Error("INVALID_VALUE", `unexpected ChartTarget: ${String(exhaustive)}`);
    }
  }
}

export interface ChartEntranceState {
  readonly roleFactor: Map<ChartRole, number>;
  readonly targets: Map<string, ChartTarget>;
  readonly wholeFactor: Map<string, number>;
  readonly partFactors: Map<string, Map<ChartPart, number>>;
}

export interface ChartSpotlightState {
  readonly activeActions: readonly ActiveSpotlightSample[];
  readonly activeMarkActions: readonly ActiveSpotlightSample[];
  readonly Wdata: number;
  readonly dataDimLevel: number;
  readonly Wmark: number;
  readonly markDimLevel: number;
}

interface EmittedChartOpacities {
  readonly roles: Map<ChartRole, number>;
  readonly whole: Map<string, number>;
  readonly part: Map<string, number>;
}

/**
 * Pure entrance opacity factor for any chart `(target, part)`.
 * Orthogonal whole containers (`Series` x `StackCategory`) multiply so un-entered `0` always
 * dominates `StackedSegment(c, s)`, while container-part entries follow exact Tier 3 precedence
 * (`Series` -> `StackCategory`) so `revealChart(order: "series")` never squares `lateFade`.
 */
function chartEntranceFactor(
  entrance: ChartEntranceState | undefined,
  chart: ChartTargets | undefined,
  target: ChartTarget,
  part: ChartPart | undefined,
): number {
  if (entrance === undefined) {
    return 1;
  }
  let whole = entrance.roleFactor.get(chartTargetRole(target)) ?? 1;
  const ancestors = chartAncestorsOf(target, chart);
  for (const anc of ancestors) {
    const aw = entrance.wholeFactor.get(chartTargetKey(anc));
    if (aw !== undefined) {
      whole *= aw;
    }
  }
  const tk = chartTargetKey(target);
  const sw = entrance.wholeFactor.get(tk);
  if (sw !== undefined) {
    whole *= sw;
  }
  if (part === undefined) {
    return clamp01(whole);
  }
  let containerPart: number | undefined;
  for (const anc of ancestors) {
    const ap = entrance.partFactors.get(chartTargetKey(anc))?.get(part);
    if (ap !== undefined) {
      containerPart = ap;
    }
  }
  const selfPart = entrance.partFactors.get(tk)?.get(part);
  return clamp01(whole * (containerPart ?? 1) * (selfPart ?? 1));
}

export function evaluateChartSpotlightState(
  actions: readonly TimedSpotlightAction[],
  t: number,
  pageCoverage?: PageSpotlightCoverage,
): ChartSpotlightState | undefined {
  const activeActions: ActiveSpotlightSample[] = [];
  const activeMarkActions: ActiveSpotlightSample[] = [];
  for (const act of actions) {
    const w = evaluateAttentionWeight(
      t,
      act.tStart,
      act.effectiveRampInSec,
      act.relStart,
      act.relEnd,
    );
    if (w <= 0) {
      continue;
    }
    activeActions.push({ act, w });
    if (act.isMarkHighlight) {
      activeMarkActions.push({ act, w });
    }
  }
  if (activeActions.length === 0) {
    return undefined;
  }
  const dataPool = computePoolDim(activeActions);
  const markPool = computePoolDim(activeMarkActions);
  return {
    activeActions,
    activeMarkActions,
    Wdata: dataPool.W,
    dataDimLevel: compensatePoolDim(dataPool, pageCoverage),
    Wmark: markPool.W,
    markDimLevel: compensatePoolDim(markPool, pageCoverage),
  };
}

/**
 * Pure attention opacity for any chart `(target, part)`.
 * A spotlight `(spotTarget, spotPart)` covers `(target, part)` iff `spotTarget` equals `target`
 * or is a container ancestor of `target`, AND `spotPart === undefined || spotPart === part`.
 */
function chartAttentionOpacity(
  spotlight: ChartSpotlightState | undefined,
  chart: ChartTargets | undefined,
  target: ChartTarget,
  part: ChartPart | undefined,
): number {
  if (spotlight === undefined) {
    return 1;
  }
  const isMark = target.kind === "mark";
  const poolSamples = isMark ? spotlight.activeMarkActions : spotlight.activeActions;
  const poolW = isMark ? spotlight.Wmark : spotlight.Wdata;
  const baseDim = isMark
    ? spotlight.Wmark > 0
      ? spotlight.markDimLevel
      : 1
    : spotlight.dataDimLevel;
  if (poolW <= 0 || baseDim >= 1) {
    return 1;
  }
  const targetKey = chartTargetKey(target);
  const ancestors = chartAncestorsOf(target, chart);
  const ancestorKeys = ancestors.length > 0 ? new Set(ancestors.map(chartTargetKey)) : undefined;
  const share = computeMembershipShare(poolSamples, poolW, (act) => {
    if (act.target.type !== "chart") {
      return false;
    }
    const ak = chartTargetKey(act.target.target);
    const targetMatches = ak === targetKey || (ancestorKeys?.has(ak) ?? false);
    const partMatches = act.target.part === undefined || act.target.part === part;
    return targetMatches && partMatches;
  });
  return lerp(baseDim, 1, share);
}

/**
 * 1:1 mirror of Rust's `resolve_chart_tag_override` (`chart.rs:464-504`) computing the opacity
 * inherited by `(target, part)` strictly BEFORE emitting at `(target, part)` itself.
 */
function inheritedChartOpacity(
  emitted: EmittedChartOpacities,
  chart: ChartTargets | undefined,
  target: ChartTarget,
  part: ChartPart | undefined,
): number {
  let op = emitted.roles.get(chartTargetRole(target)) ?? 1;
  const containers = chartAncestorsOf(target, chart);
  // Tier 2: container whole (`Series`/`TreemapGroup`/`SankeyStage` -> `StackCategory`)
  for (const c of containers) {
    const v = emitted.whole.get(chartTargetKey(c));
    if (v !== undefined) {
      op = v;
    }
  }
  if (part === undefined) {
    return op;
  }
  // Tier 3: container part (`Tier 3a` -> `Tier 3b`)
  for (const c of containers) {
    const v = emitted.part.get(`${chartTargetKey(c)}:${part}`);
    if (v !== undefined) {
      op = v;
    }
  }
  // Tier 4: exact target whole (for containers in Tier 3, their own Tier 2 whole override)
  const wholeV = emitted.whole.get(chartTargetKey(target));
  if (wholeV !== undefined) {
    op = wholeV;
  }
  return op;
}

/**
 * Top-down minimal 5-tier chart opacity emitter (`Tier 1 -> 2a -> 2b -> 3a -> 3b -> 4 -> 5`):
 * emits at `(t, p)` iff `|intended(t, p) - inherited(emitted, t, p)| > 1e-6`.
 */
export function emitChartOpacitiesForNode(
  chartId: string,
  chart: ChartTargets | undefined,
  entrance: ChartEntranceState | undefined,
  spotlight: ChartSpotlightState | undefined,
  composer: FrameOverrideComposer,
): void {
  if (entrance === undefined && spotlight === undefined) {
    return;
  }

  const emitted: EmittedChartOpacities = {
    roles: new Map(),
    whole: new Map(),
    part: new Map(),
  };

  const intended = (target: ChartTarget, part: ChartPart | undefined): number =>
    normalizeZero(
      clamp01(
        chartEntranceFactor(entrance, chart, target, part) *
          chartAttentionOpacity(spotlight, chart, target, part),
      ),
    );

  // Tier 1: ChartRole (`chrome`, `data`, `mark`)
  const roleIntended: readonly (readonly [ChartRole, number])[] = [
    ["chrome", clamp01(entrance?.roleFactor.get("chrome") ?? 1)],
    ["data", clamp01((entrance?.roleFactor.get("data") ?? 1) * (spotlight?.dataDimLevel ?? 1))],
    [
      "mark",
      clamp01(
        (entrance?.roleFactor.get("mark") ?? 1) *
          (spotlight !== undefined && spotlight.Wmark > 0 ? spotlight.markDimLevel : 1),
      ),
    ],
  ];
  for (const [role, rawOp] of roleIntended) {
    const op = normalizeZero(rawOp);
    if (Math.abs(op - 1) > CHART_OPACITY_EPS) {
      emitted.roles.set(role, op);
      composer.setOpacity({ type: "chartRole", id: chartId, role }, op);
    }
  }

  // Collect only affected containers, leaves, and parts
  const tier2aTargets = new Map<string, ChartTarget>();
  const tier2bTargets = new Map<string, ChartTarget>();
  const leafTargets = new Map<string, ChartTarget>();
  const directPartsByTarget = new Map<string, Set<ChartPart>>();

  const addDirectTarget = (target: ChartTarget, part: ChartPart | undefined): void => {
    const tk = chartTargetKey(target);
    const tierKind = chartTargetTierKind(target);
    if (tierKind === "containerA") {
      tier2aTargets.set(tk, target);
    } else if (tierKind === "containerB") {
      tier2bTargets.set(tk, target);
    } else {
      leafTargets.set(tk, target);
    }
    if (part !== undefined) {
      let parts = directPartsByTarget.get(tk);
      if (parts === undefined) {
        parts = new Set<ChartPart>();
        directPartsByTarget.set(tk, parts);
      }
      parts.add(part);
    }
  };

  if (entrance !== undefined) {
    for (const [tk, target] of entrance.targets.entries()) {
      addDirectTarget(target, undefined);
      const pm = entrance.partFactors.get(tk);
      if (pm !== undefined) {
        for (const p of pm.keys()) {
          addDirectTarget(target, p);
        }
      }
    }
  }
  if (spotlight !== undefined) {
    for (const { act } of spotlight.activeActions) {
      if (act.target.type === "chart") {
        addDirectTarget(act.target.target, act.target.part);
      }
    }
  }

  // Stacked bars are the sole preset with two orthogonal container tiers (`Series` x `StackCategory`)
  if (
    chart !== undefined &&
    STACKED_BAR_PRESETS.has(chart.preset) &&
    tier2aTargets.size > 0 &&
    tier2bTargets.size > 0
  ) {
    for (const serTarget of tier2aTargets.values()) {
      if (serTarget.kind !== "series") {
        continue;
      }
      for (const catTarget of tier2bTargets.values()) {
        if (catTarget.kind !== "stackCategory") {
          continue;
        }
        const seg: ChartTarget = {
          kind: "stackedSegment",
          categoryIndex: catTarget.categoryIndex,
          seriesIndex: serTarget.seriesIndex,
        };
        leafTargets.set(chartTargetKey(seg), seg);
      }
    }
  }

  const maybeEmit = (target: ChartTarget, part: ChartPart | undefined): void => {
    const exp = intended(target, part);
    const inh = inheritedChartOpacity(emitted, chart, target, part);
    if (Math.abs(exp - inh) > CHART_OPACITY_EPS) {
      const tk = chartTargetKey(target);
      if (part === undefined) {
        emitted.whole.set(tk, exp);
        composer.setOpacity({ type: "chart", id: chartId, target }, exp);
      } else {
        emitted.part.set(`${tk}:${part}`, exp);
        composer.setOpacity({ type: "chart", id: chartId, target, part }, exp);
      }
    }
  };

  // Tier 2a: Primary containers (`Series` / `TreemapGroup` / `SankeyStage`), whole
  for (const target of tier2aTargets.values()) {
    maybeEmit(target, undefined);
  }
  // Tier 2b: `StackCategory`, whole
  for (const target of tier2bTargets.values()) {
    maybeEmit(target, undefined);
  }
  // Tier 3a: Primary containers, part-scoped
  for (const [tk, target] of tier2aTargets.entries()) {
    const parts = directPartsByTarget.get(tk);
    if (parts !== undefined) {
      for (const part of parts) {
        maybeEmit(target, part);
      }
    }
  }
  // Tier 3b: `StackCategory`, part-scoped
  for (const [tk, target] of tier2bTargets.entries()) {
    const parts = directPartsByTarget.get(tk);
    if (parts !== undefined) {
      for (const part of parts) {
        maybeEmit(target, part);
      }
    }
  }
  // Tier 4: Leaf targets, whole
  for (const target of leafTargets.values()) {
    maybeEmit(target, undefined);
  }
  // Tier 5: Leaf targets, part-scoped (every part touched on the leaf or any container ancestor)
  for (const [tk, target] of leafTargets.entries()) {
    const candidateParts = new Set<ChartPart>();
    const ownParts = directPartsByTarget.get(tk);
    if (ownParts !== undefined) {
      for (const p of ownParts) {
        candidateParts.add(p);
      }
    }
    for (const anc of chartAncestorsOf(target, chart)) {
      const ancParts = directPartsByTarget.get(chartTargetKey(anc));
      if (ancParts !== undefined) {
        for (const p of ancParts) {
          candidateParts.add(p);
        }
      }
    }
    for (const part of candidateParts) {
      maybeEmit(target, part);
    }
  }
}
