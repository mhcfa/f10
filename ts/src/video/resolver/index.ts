/**
 * Strict target-selector resolver, action-target compatibility validator,
 * duplicate-entrance & conflict detector, and unreferenced-target analyzer.
 *
 * Shared single source of truth used by both `solveVideoTimeline` and `auditVideoTimeline`.
 */

import type {
  ChartTarget,
  ChartTargets,
  DiagramAnchorTargetInfo,
  DiagramConnectorLabelTargetInfo,
  DiagramTargets,
  DocumentTargets,
  NodeTargetInfo,
  PageTargets,
  SpanTargetInfo,
  SvgElementTargetInfo,
} from "../../audit.js";
import { normalizeStoryboardSpec } from "../builders.js";
import type { FrameTarget } from "../runtime.js";
import type { ActionSpec, StoryboardSpec, VideoAuditDiagnostic, VideoConfig } from "../spec.js";
import { beatKey } from "../text.js";
import { checkAndExpandAction } from "./actions.js";
import { resolveTargetSelector } from "./selectors.js";
import {
  LINE_DRAW_PRESETS,
  STACKED_BAR_PRESETS,
  VIDEO_CONFIG_KEYS,
  actionResolvedTargets,
  assertExhaustive,
  assertValidVideoConfig,
  chartTargetKey,
  computeRectsUnion,
  describeAction,
  describeTargetSelector,
  frameTargetKey,
  validateVideoConfig,
} from "./types.js";
import type {
  AutoChartMarkEntry,
  AutoConnectorLabelEntry,
  EntranceOwnershipEntry,
  ResolvedActionEntry,
  ResolvedSankeyPathTargetResult,
  ResolvedScenePlan,
  ResolvedSingleTargetResult,
  ResolvedStoryboardResult,
  ResolvedTargetResult,
  StackedCategoryOwnerEntry,
  TargetResolution,
  TargetResolutionFailure,
} from "./types.js";

export {
  LINE_DRAW_PRESETS,
  STACKED_BAR_PRESETS,
  VIDEO_CONFIG_KEYS,
  actionResolvedTargets,
  assertExhaustive,
  assertValidVideoConfig,
  chartTargetKey,
  computeRectsUnion,
  describeAction,
  frameTargetKey,
  resolveTargetSelector,
  validateVideoConfig,
};
export type {
  AutoChartMarkEntry,
  AutoConnectorLabelEntry,
  EntranceOwnershipEntry,
  ResolvedActionEntry,
  ResolvedSankeyPathTargetResult,
  ResolvedScenePlan,
  ResolvedSingleTargetResult,
  ResolvedStoryboardResult,
  ResolvedTargetResult,
  StackedCategoryOwnerEntry,
  TargetResolution,
  TargetResolutionFailure,
};

// ---------------------------------------------------------------------------
// Duplicate-entrance overlap lattice
// ---------------------------------------------------------------------------

function isTableRowTarget(t: FrameTarget): boolean {
  return t.type === "tableHeaderRow" || t.type === "tableBodyRow";
}

function sankeyNodeBelongsToStage(
  chart: ChartTargets | undefined,
  stageIndex: number,
  nodeId: string,
): boolean {
  const stage = chart?.sankeyStages?.find((s) => s.stageIndex === stageIndex);
  return stage !== undefined && stage.nodeIds.includes(nodeId);
}

function chartTargetsOverlapStructurally(
  a: ChartTarget,
  b: ChartTarget,
  chart: ChartTargets | undefined,
): boolean {
  if (chartTargetKey(a) === chartTargetKey(b)) {
    return true;
  }
  const pairCheck = (x: ChartTarget, y: ChartTarget): boolean => {
    if (x.kind === "series") {
      if (
        (y.kind === "groupedBar" || y.kind === "stackedSegment" || y.kind === "xyPoint") &&
        y.seriesIndex === x.seriesIndex
      ) {
        return true;
      }
      if (y.kind === "stackCategory") {
        return true;
      }
    }
    if (x.kind === "stackCategory" && y.kind === "stackedSegment") {
      return y.categoryIndex === x.categoryIndex;
    }
    if (x.kind === "treemapGroup" && y.kind === "tile") {
      return y.groupIndex === x.groupIndex;
    }
    if (x.kind === "sankeyStage" && y.kind === "sankeyNode") {
      return sankeyNodeBelongsToStage(chart, x.stageIndex, y.nodeId);
    }
    return false;
  };
  return pairCheck(a, b) || pairCheck(b, a);
}

export function frameTargetsOverlapForEntrance(
  a: FrameTarget,
  b: FrameTarget,
  nodeById: ReadonlyMap<string, NodeTargetInfo>,
): boolean {
  if (frameTargetKey(a) === frameTargetKey(b)) {
    return true;
  }

  // ChartRole vs Chart
  if (a.type === "chartRole" && b.type === "chart" && a.id === b.id) {
    return (
      (a.role === "mark" && b.target.kind === "mark") ||
      (a.role === "data" && b.target.kind !== "mark")
    );
  }
  if (b.type === "chartRole" && a.type === "chart" && a.id === b.id) {
    return (
      (b.role === "mark" && a.target.kind === "mark") ||
      (b.role === "data" && a.target.kind !== "mark")
    );
  }

  // Chart vs Chart
  if (a.type === "chart" && b.type === "chart" && a.id === b.id) {
    const owner = nodeById.get(a.id);
    const chart = owner?.detail?.type === "chart" ? owner.detail : undefined;
    if (!chartTargetsOverlapStructurally(a.target, b.target, chart)) {
      return false;
    }
    return a.part === undefined || b.part === undefined || a.part === b.part;
  }

  // DiagramConnector (bus) vs DiagramBusBranch
  if (
    a.type === "diagramConnector" &&
    b.type === "diagramBusBranch" &&
    a.id === b.id &&
    a.index === b.connectorIndex
  ) {
    return true;
  }
  if (
    b.type === "diagramConnector" &&
    a.type === "diagramBusBranch" &&
    a.id === b.id &&
    b.index === a.connectorIndex
  ) {
    return true;
  }

  // Table row vs Table column on same table
  if (
    ((isTableRowTarget(a) && b.type === "tableColumn") ||
      (isTableRowTarget(b) && a.type === "tableColumn")) &&
    a.id === b.id
  ) {
    return true;
  }

  // Table cell vs Table row / Table column on same table
  const cellOverlaps = (
    cell: Extract<FrameTarget, { readonly type: "tableCell" }>,
    other: FrameTarget,
  ): boolean => {
    if (other.id !== cell.id) {
      return false;
    }
    const sec = cell.section ?? "body";
    if (other.type === "tableHeaderRow") {
      return sec === "header" && other.index === cell.rowIndex;
    }
    if (other.type === "tableBodyRow") {
      return sec === "body" && other.index === cell.rowIndex;
    }
    if (other.type === "tableColumn") {
      const owner = nodeById.get(cell.id);
      if (owner?.detail?.type === "table") {
        const rows = sec === "header" ? owner.detail.headerRows : owner.detail.bodyRows;
        const info = rows[cell.rowIndex]?.cells.find((c) => c.colStart === cell.colIndex);
        if (info !== undefined) {
          return info.colStart <= other.index && other.index < info.colStart + info.colSpan;
        }
      }
      return cell.colIndex === other.index;
    }
    return false;
  };
  if (a.type === "tableCell" && cellOverlaps(a, b)) {
    return true;
  }
  if (b.type === "tableCell" && cellOverlaps(b, a)) {
    return true;
  }

  // SVG node vs SvgElement on the same SVG image node
  if (
    ((a.type === "node" && b.type === "svgElement") ||
      (b.type === "node" && a.type === "svgElement")) &&
    a.id === b.id
  ) {
    return true;
  }

  // Ancestor vs descendant SvgElement on the same SVG image node
  if (a.type === "svgElement" && b.type === "svgElement" && a.id === b.id) {
    const owner = nodeById.get(a.id);
    if (
      owner?.detail?.type === "image" &&
      owner.detail.format === "svg" &&
      owner.detail.svgElements !== undefined
    ) {
      return (
        isSvgElementAncestor(owner.detail.svgElements, a.elementId, b.elementId) ||
        isSvgElementAncestor(owner.detail.svgElements, b.elementId, a.elementId)
      );
    }
  }

  return false;
}

function isSvgElementAncestor(
  svgElements: readonly SvgElementTargetInfo[],
  candidateAncestorId: string,
  descendantId: string,
): boolean {
  const parentById = new Map<string, string | undefined>();
  for (const el of svgElements) {
    parentById.set(el.id, el.parentId);
  }
  let cur = parentById.get(descendantId);
  const visited = new Set<string>();
  while (cur !== undefined && !visited.has(cur)) {
    if (cur === candidateAncestorId) {
      return true;
    }
    visited.add(cur);
    cur = parentById.get(cur);
  }
  return false;
}

function isWholeSankeyNodeCoverage(
  existing: FrameTarget,
  chartId: string,
  nodeId: string,
  nodeById: ReadonlyMap<string, NodeTargetInfo>,
): boolean {
  if (existing.type !== "chart" || existing.id !== chartId || existing.part !== undefined) {
    return false;
  }
  if (existing.target.kind === "sankeyNode") {
    return existing.target.nodeId === nodeId;
  }
  if (existing.target.kind === "sankeyStage") {
    const owner = nodeById.get(chartId);
    const chart = owner?.detail?.type === "chart" ? owner.detail : undefined;
    return sankeyNodeBelongsToStage(chart, existing.target.stageIndex, nodeId);
  }
  return false;
}

// ---------------------------------------------------------------------------
// Diagram connector matching (1:1 mirror of Rust `morph_diagram.rs`)
// ---------------------------------------------------------------------------

interface MatchedEdgePair {
  readonly fromConnIdx: number;
  readonly toConnIdx: number;
}

interface MatchedBusBranchPair {
  readonly fromBranchIdx: number;
  readonly toBranchIdx: number;
}

interface MatchedBusPair {
  readonly fromConnIdx: number;
  readonly toConnIdx: number;
  readonly matchedBranches: readonly MatchedBusBranchPair[];
}

interface DiagramConnectorMatching {
  readonly matchedEdges: readonly MatchedEdgePair[];
  readonly matchedBuses: readonly MatchedBusPair[];
}

type UniqueSlot =
  | { readonly kind: "unique"; readonly index: number }
  | { readonly kind: "duplicate" };

function recordUniqueSlot(map: Map<string, UniqueSlot>, key: string, idx: number): void {
  if (map.has(key)) {
    map.set(key, { kind: "duplicate" });
  } else {
    map.set(key, { kind: "unique", index: idx });
  }
}

function edgeConnectorKey(fromAnchor: string, toAnchor: string): string {
  return JSON.stringify([fromAnchor, toAnchor]);
}

function matchDiagramConnectors(
  fromDiag: DiagramTargets,
  toDiag: DiagramTargets,
  sameNode: boolean,
): DiagramConnectorMatching {
  const matchedEdges: MatchedEdgePair[] = [];
  const matchedBuses: MatchedBusPair[] = [];

  if (sameNode) {
    const count = Math.min(fromDiag.connectors.length, toDiag.connectors.length);
    for (let idx = 0; idx < count; idx += 1) {
      const connA = fromDiag.connectors[idx];
      const connB = toDiag.connectors[idx];
      if (connA === undefined || connB === undefined) {
        continue;
      }
      if (connA.kind === "edge" && connB.kind === "edge") {
        matchedEdges.push({ fromConnIdx: idx, toConnIdx: idx });
      } else if (connA.kind === "bus" && connB.kind === "bus") {
        const branchCount = Math.min(connA.branches.length, connB.branches.length);
        const matchedBranches: MatchedBusBranchPair[] = [];
        for (let bIdx = 0; bIdx < branchCount; bIdx += 1) {
          matchedBranches.push({ fromBranchIdx: bIdx, toBranchIdx: bIdx });
        }
        matchedBuses.push({ fromConnIdx: idx, toConnIdx: idx, matchedBranches });
      }
    }
    return { matchedEdges, matchedBuses };
  }

  const edgesA = new Map<string, UniqueSlot>();
  const busesA = new Map<string, UniqueSlot>();
  for (let idx = 0; idx < fromDiag.connectors.length; idx += 1) {
    const conn = fromDiag.connectors[idx];
    if (conn === undefined) {
      continue;
    }
    switch (conn.kind) {
      case "edge":
        recordUniqueSlot(edgesA, edgeConnectorKey(conn.fromAnchor, conn.toAnchor), idx);
        break;
      case "bus":
        recordUniqueSlot(busesA, conn.fromAnchor, idx);
        break;
      default:
        assertExhaustive(conn, "DiagramConnectorTargetInfo");
    }
  }

  const edgesB = new Map<string, UniqueSlot>();
  const busesB = new Map<string, UniqueSlot>();
  for (let idx = 0; idx < toDiag.connectors.length; idx += 1) {
    const conn = toDiag.connectors[idx];
    if (conn === undefined) {
      continue;
    }
    switch (conn.kind) {
      case "edge":
        recordUniqueSlot(edgesB, edgeConnectorKey(conn.fromAnchor, conn.toAnchor), idx);
        break;
      case "bus":
        recordUniqueSlot(busesB, conn.fromAnchor, idx);
        break;
      default:
        assertExhaustive(conn, "DiagramConnectorTargetInfo");
    }
  }

  for (let toIdx = 0; toIdx < toDiag.connectors.length; toIdx += 1) {
    const connB = toDiag.connectors[toIdx];
    if (connB === undefined) {
      continue;
    }
    switch (connB.kind) {
      case "edge": {
        const key = edgeConnectorKey(connB.fromAnchor, connB.toAnchor);
        const slotB = edgesB.get(key);
        const slotA = edgesA.get(key);
        if (
          slotB !== undefined &&
          slotB.kind === "unique" &&
          slotB.index === toIdx &&
          slotA !== undefined &&
          slotA.kind === "unique"
        ) {
          matchedEdges.push({ fromConnIdx: slotA.index, toConnIdx: toIdx });
        }
        break;
      }
      case "bus": {
        const key = connB.fromAnchor;
        const slotB = busesB.get(key);
        const slotA = busesA.get(key);
        if (
          slotB !== undefined &&
          slotB.kind === "unique" &&
          slotB.index === toIdx &&
          slotA !== undefined &&
          slotA.kind === "unique"
        ) {
          const connA = fromDiag.connectors[slotA.index];
          if (connA !== undefined && connA.kind === "bus") {
            const branchesA = new Map<string, UniqueSlot>();
            for (let bIdx = 0; bIdx < connA.branches.length; bIdx += 1) {
              const br = connA.branches[bIdx];
              if (br !== undefined) {
                recordUniqueSlot(branchesA, br.toAnchor, bIdx);
              }
            }
            const branchesB = new Map<string, UniqueSlot>();
            for (let bIdx = 0; bIdx < connB.branches.length; bIdx += 1) {
              const br = connB.branches[bIdx];
              if (br !== undefined) {
                recordUniqueSlot(branchesB, br.toAnchor, bIdx);
              }
            }

            const matchedBranches: MatchedBusBranchPair[] = [];
            for (let toB = 0; toB < connB.branches.length; toB += 1) {
              const brB = connB.branches[toB];
              if (brB === undefined) {
                continue;
              }
              const brSlotB = branchesB.get(brB.toAnchor);
              const brSlotA = branchesA.get(brB.toAnchor);
              if (
                brSlotB !== undefined &&
                brSlotB.kind === "unique" &&
                brSlotB.index === toB &&
                brSlotA !== undefined &&
                brSlotA.kind === "unique"
              ) {
                matchedBranches.push({ fromBranchIdx: brSlotA.index, toBranchIdx: toB });
              }
            }

            matchedBuses.push({
              fromConnIdx: slotA.index,
              toConnIdx: toIdx,
              matchedBranches,
            });
          }
        }
        break;
      }
      default:
        assertExhaustive(connB, "DiagramConnectorTargetInfo");
    }
  }

  return { matchedEdges, matchedBuses };
}

// ---------------------------------------------------------------------------
// Whole-storyboard resolution & validation
// ---------------------------------------------------------------------------

interface AttentionConflictWindow {
  readonly usesDelaySec: boolean;
  readonly start: number;
  readonly end: number;
}

interface AttentionConflictSpec {
  readonly intraActionKeys: readonly string[];
  readonly interActionKeys: readonly string[];
  readonly window: AttentionConflictWindow;
}

function attentionWindowsOverlap(a: AttentionConflictWindow, b: AttentionConflictWindow): boolean {
  if (a.usesDelaySec || b.usesDelaySec) {
    return true;
  }
  return a.start < b.end && b.start < a.end;
}

function attentionConflictSpec(
  action: ActionSpec,
  resolved: ResolvedTargetResult | undefined,
  resolvedTargets: readonly ResolvedTargetResult[] | undefined,
): AttentionConflictSpec | undefined {
  switch (action.effect) {
    case "highlight": {
      const list = resolvedTargets ?? (resolved !== undefined ? [resolved] : []);
      if (list.length > 0) {
        const intraActionKeys: string[] = [];
        const interActionSet = new Set<string>();
        for (const r of list) {
          if (r.selectorType === "sankeyPath") {
            intraActionKeys.push(
              `highlight:sankeyPath:${JSON.stringify(r.ownerNode.id)}:${r.nodeIds.map((nid) => JSON.stringify(nid)).join("->")}`,
            );
            for (const pt of r.pathTargets) {
              interActionSet.add(`highlight:target:${frameTargetKey(pt)}`);
            }
          } else {
            const key = `highlight:target:${frameTargetKey(r.frameTarget)}`;
            intraActionKeys.push(key);
            interActionSet.add(key);
          }
        }
        return {
          intraActionKeys,
          interActionKeys: [...interActionSet],
          window: {
            usesDelaySec: action.delaySec !== undefined,
            start: action.at ?? 0,
            end: action.untilAt ?? Number.POSITIVE_INFINITY,
          },
        };
      }
      if (action.rect !== undefined) {
        const key = `highlight:rect:${action.rect.x},${action.rect.y},${action.rect.width},${action.rect.height}`;
        return {
          intraActionKeys: [key],
          interActionKeys: [key],
          window: {
            usesDelaySec: action.delaySec !== undefined,
            start: action.at ?? 0,
            end: action.untilAt ?? Number.POSITIVE_INFINITY,
          },
        };
      }
      return undefined;
    }
    case "emphasisBox": {
      const key =
        resolved !== undefined && resolved.selectorType !== "sankeyPath"
          ? `emphasisBox:target:${frameTargetKey(resolved.frameTarget)}`
          : action.rect !== undefined
            ? `emphasisBox:rect:${action.rect.x},${action.rect.y},${action.rect.width},${action.rect.height}`
            : undefined;
      if (key === undefined) {
        return undefined;
      }
      return {
        intraActionKeys: [key],
        interActionKeys: [key],
        window: {
          usesDelaySec: action.delaySec !== undefined,
          start: action.at ?? 0,
          end: action.untilAt ?? Number.POSITIVE_INFINITY,
        },
      };
    }
    case "zoom":
      return {
        intraActionKeys: ["zoom"],
        interActionKeys: ["zoom"],
        window: {
          usesDelaySec: action.delaySec !== undefined,
          start: action.at ?? 0,
          end: action.untilAt ?? Number.POSITIVE_INFINITY,
        },
      };
    case "reveal":
    case "revealRows":
    case "revealChart":
    case "draw":
      return undefined;
    default:
      return assertExhaustive(action, "ActionSpec");
  }
}

/**
 * Resolves an already-normalized `StoryboardSpec` against `DocumentTargets` and `VideoConfig`.
 *
 * @internal
 */
export function resolveNormalizedStoryboard(
  storyboard: StoryboardSpec,
  targets: DocumentTargets,
  video: VideoConfig,
): ResolvedStoryboardResult {
  const diagnostics: VideoAuditDiagnostic[] = [];
  const videoDiags = validateVideoConfig(video);
  diagnostics.push(...videoDiags);

  // Index DocumentTargets pages by pageId
  const pageById = new Map<string, PageTargets>();
  for (const page of targets.pages) {
    if (page.pageId !== undefined) {
      pageById.set(page.pageId, page);
    }
  }

  if (storyboard.scenes.length === 0) {
    diagnostics.push({
      code: "EMPTY_STORYBOARD",
      severity: "error",
      message: "storyboard must contain at least one scene",
    });
  }

  // Track duplicate beat.id and computed beatKey collisions across entire storyboard
  const seenBeatKeys = new Map<
    string,
    { readonly sceneIndex: number; readonly beatIndex: number; readonly explicit: boolean }
  >();

  // Track referenced node IDs per referenced pageId
  const referencedNodesByPage = new Map<string, Set<string>>();
  const referencedPagesInOrder: PageTargets[] = [];
  const seenReferencedPageIds = new Set<string>();
  const resolvedScenes: ResolvedScenePlan[] = [];

  for (let sceneIndex = 0; sceneIndex < storyboard.scenes.length; sceneIndex += 1) {
    const scene = storyboard.scenes[sceneIndex];
    if (scene === undefined) {
      continue;
    }

    const pageTargets = pageById.get(scene.pageId);
    const nodeById = new Map<string, NodeTargetInfo>();
    const spanById = new Map<string, SpanTargetInfo>();
    if (pageTargets === undefined) {
      diagnostics.push({
        code: "UNKNOWN_PAGE_ID",
        severity: "error",
        sceneIndex,
        pageId: scene.pageId,
        message: `scene[${sceneIndex}] references unknown pageId ${JSON.stringify(scene.pageId)}`,
      });
    } else {
      for (const node of pageTargets.nodes) {
        nodeById.set(node.id, node);
      }
      for (const sp of pageTargets.spans) {
        spanById.set(sp.id, sp);
      }
      if (!seenReferencedPageIds.has(scene.pageId)) {
        seenReferencedPageIds.add(scene.pageId);
        referencedPagesInOrder.push(pageTargets);
        referencedNodesByPage.set(scene.pageId, new Set());
      }
    }

    if (scene.beats.length === 0) {
      diagnostics.push({
        code: "EMPTY_SCENE",
        severity: "error",
        sceneIndex,
        pageId: scene.pageId,
        message: `scene[${sceneIndex}] (pageId "${scene.pageId}") must contain at least one beat`,
      });
    }

    const sceneActions: ResolvedActionEntry[] = [];
    const sceneEntrances: {
      readonly frameTarget: FrameTarget;
      readonly ownerNodeId: string;
      readonly beatIndex: number;
      readonly effect: ActionSpec["effect"];
    }[] = [];
    const explicitEntranceKeys = new Set<string>();
    const explicitEntranceTargets: FrameTarget[] = [];
    const refNodes = referencedNodesByPage.get(scene.pageId);

    for (let beatIndex = 0; beatIndex < scene.beats.length; beatIndex += 1) {
      const beat = scene.beats[beatIndex];
      if (beat === undefined) {
        continue;
      }

      const computedBeatKey = beatKey(sceneIndex, beatIndex, beat.id);
      const prevBeat = seenBeatKeys.get(computedBeatKey);
      if (prevBeat !== undefined) {
        const label = beat.id !== undefined && prevBeat.explicit ? "beat id" : "beat key";
        diagnostics.push({
          code: "INVALID_BEAT_TIMING",
          severity: "error",
          sceneIndex,
          beatIndex,
          pageId: scene.pageId,
          message: `duplicate ${label} ${JSON.stringify(computedBeatKey)} (first seen at scene ${prevBeat.sceneIndex} beat ${prevBeat.beatIndex})`,
        });
      } else {
        seenBeatKeys.set(computedBeatKey, {
          sceneIndex,
          beatIndex,
          explicit: beat.id !== undefined,
        });
      }

      const beatAttentionWindows = new Map<string, AttentionConflictWindow[]>();
      const actions = beat.actions ?? [];

      for (let actionIndex = 0; actionIndex < actions.length; actionIndex += 1) {
        const action = actions[actionIndex];
        if (action === undefined) {
          continue;
        }

        const targetDesc =
          action.target !== undefined
            ? describeTargetSelector(action.target)
            : "targets" in action && action.targets !== undefined
              ? `[${action.targets.map(describeTargetSelector).join(", ")}]`
              : "rect" in action && action.rect !== undefined
                ? `rect(${action.rect.x},${action.rect.y},${action.rect.width}x${action.rect.height})`
                : action.effect;

        if (pageTargets === undefined) {
          continue;
        }

        let resolvedTarget: ResolvedTargetResult | undefined;
        let resolvedTargets: ResolvedTargetResult[] | undefined;
        if (action.target !== undefined) {
          const res = resolveTargetSelector(action.target, nodeById, spanById);
          if (!res.ok) {
            diagnostics.push({
              code: res.code,
              severity: "error",
              sceneIndex,
              beatIndex,
              pageId: scene.pageId,
              target: targetDesc,
              message: res.message,
            });
            continue;
          }
          resolvedTarget = res;
        } else if ("targets" in action && action.targets !== undefined) {
          const list: ResolvedTargetResult[] = [];
          let failed = false;
          for (const sel of action.targets) {
            const res = resolveTargetSelector(sel, nodeById, spanById);
            if (!res.ok) {
              diagnostics.push({
                code: res.code,
                severity: "error",
                sceneIndex,
                beatIndex,
                pageId: scene.pageId,
                target: describeTargetSelector(sel),
                message: res.message,
              });
              failed = true;
            } else {
              list.push(res);
            }
          }
          if (failed) {
            continue;
          }
          resolvedTargets = list;
        }

        // Record referenced node IDs (owner node + alias label/anchor node if present)
        if (refNodes !== undefined) {
          const refsToAdd =
            resolvedTargets ?? (resolvedTarget !== undefined ? [resolvedTarget] : []);
          for (const rt of refsToAdd) {
            if (rt.ownerNode !== undefined) {
              refNodes.add(rt.ownerNode.id);
            }
            if (rt.selectorType !== "sankeyPath" && rt.aliasNode !== undefined) {
              refNodes.add(rt.aliasNode.id);
            }
          }
        }

        // Compatibility & entrance expansion
        const compat = checkAndExpandAction(
          action,
          resolvedTarget,
          resolvedTargets,
          pageTargets.size,
        );
        if (!compat.ok) {
          diagnostics.push({
            code: "INCOMPATIBLE_ACTION_TARGET",
            severity: "error",
            sceneIndex,
            beatIndex,
            pageId: scene.pageId,
            target: targetDesc,
            message: compat.message,
          });
          continue;
        }

        // Count named connector labels auto-entered by draw as referenced
        if (refNodes !== undefined) {
          for (const autoLbl of compat.autoConnectorLabels) {
            if (autoLbl.labelElementId !== undefined) {
              refNodes.add(autoLbl.labelElementId);
            }
          }
        }

        // Duplicate entrance detection & DAG-frontier shared-node anchor skipping for sankeyPath
        let hasDuplicateEntrance = false;
        let finalEntranceItems: readonly EntranceOwnershipEntry[] = compat.entranceItems;
        if (compat.entranceItems.length > 0) {
          const resolvedList =
            resolvedTargets ?? (resolvedTarget !== undefined ? [resolvedTarget] : []);
          const keptItems: EntranceOwnershipEntry[] = [];
          const keptCountByTargetIndex = new Map<number, number>();
          const hopCounters = new Map<number, number>();

          for (const item of compat.entranceItems) {
            const origin = resolvedList[item.targetIndex];
            const isFromSankeyPath = origin?.selectorType === "sankeyPath";
            const isSankeyPathNode =
              isFromSankeyPath &&
              item.frameTarget.type === "chart" &&
              item.frameTarget.target.kind === "sankeyNode" &&
              item.frameTarget.part === undefined;

            let skipAsEarlierAnchor = false;
            let overlappingExisting: (typeof sceneEntrances)[number] | undefined;
            for (const existing of sceneEntrances) {
              if (
                !frameTargetsOverlapForEntrance(item.frameTarget, existing.frameTarget, nodeById)
              ) {
                continue;
              }
              if (
                isSankeyPathNode &&
                existing.beatIndex < beatIndex &&
                item.frameTarget.type === "chart" &&
                item.frameTarget.target.kind === "sankeyNode" &&
                isWholeSankeyNodeCoverage(
                  existing.frameTarget,
                  item.frameTarget.id,
                  item.frameTarget.target.nodeId,
                  nodeById,
                )
              ) {
                skipAsEarlierAnchor = true;
                continue;
              }
              overlappingExisting = existing;
              break;
            }

            if (overlappingExisting !== undefined) {
              diagnostics.push({
                code: "DUPLICATE_ENTRANCE",
                severity: "error",
                sceneIndex,
                beatIndex,
                pageId: scene.pageId,
                target: targetDesc,
                message: `duplicate entrance "${action.effect}" on "${targetDesc}" overlaps earlier "${overlappingExisting.effect}" from beat ${overlappingExisting.beatIndex}`,
              });
              hasDuplicateEntrance = true;
              break;
            }

            if (skipAsEarlierAnchor) {
              continue;
            }

            const intraOverlap = keptItems.find(
              (prev) =>
                prev.targetIndex !== item.targetIndex &&
                frameTargetsOverlapForEntrance(item.frameTarget, prev.frameTarget, nodeById),
            );
            if (intraOverlap !== undefined) {
              diagnostics.push({
                code: "DUPLICATE_ENTRANCE",
                severity: "error",
                sceneIndex,
                beatIndex,
                pageId: scene.pageId,
                target: targetDesc,
                message: `duplicate entrance "${action.effect}" on "${targetDesc}" has overlapping targets within the same action`,
              });
              hasDuplicateEntrance = true;
              break;
            }

            if (action.effect === "revealChart" && isFromSankeyPath) {
              const hopIndex = hopCounters.get(item.targetIndex) ?? 0;
              hopCounters.set(item.targetIndex, hopIndex + 1);
              keptItems.push({ ...item, sankeyPathHopIndex: hopIndex });
            } else {
              keptItems.push(item);
            }
            keptCountByTargetIndex.set(
              item.targetIndex,
              (keptCountByTargetIndex.get(item.targetIndex) ?? 0) + 1,
            );
          }

          if (!hasDuplicateEntrance) {
            for (let ti = 0; ti < resolvedList.length; ti += 1) {
              if (
                resolvedList[ti]?.selectorType === "sankeyPath" &&
                (keptCountByTargetIndex.get(ti) ?? 0) === 0
              ) {
                diagnostics.push({
                  code: "DUPLICATE_ENTRANCE",
                  severity: "error",
                  sceneIndex,
                  beatIndex,
                  pageId: scene.pageId,
                  target: targetDesc,
                  message: `duplicate entrance "${action.effect}" on "${targetDesc}" has no unentered sankeyPath elements`,
                });
                hasDuplicateEntrance = true;
                break;
              }
            }
          }

          if (!hasDuplicateEntrance) {
            finalEntranceItems = keptItems;
            for (const item of finalEntranceItems) {
              sceneEntrances.push({
                frameTarget: item.frameTarget,
                ownerNodeId: item.ownerNodeId,
                beatIndex,
                effect: action.effect,
              });
              explicitEntranceKeys.add(item.targetKey);
              explicitEntranceTargets.push(item.frameTarget);
            }
          }
        }

        // Same-beat window-overlap-aware attention conflict detection
        const conflictSpec = attentionConflictSpec(action, resolvedTarget, resolvedTargets);
        if (conflictSpec !== undefined) {
          let hasConflict = false;
          const seenInAction = new Set<string>();
          for (const key of conflictSpec.intraActionKeys) {
            if (seenInAction.has(key)) {
              hasConflict = true;
              break;
            }
            seenInAction.add(key);
          }
          if (!hasConflict) {
            for (const key of conflictSpec.interActionKeys) {
              const existingWindows = beatAttentionWindows.get(key);
              if (
                existingWindows !== undefined &&
                existingWindows.some((w) => attentionWindowsOverlap(w, conflictSpec.window))
              ) {
                hasConflict = true;
                break;
              }
            }
          }
          if (hasConflict) {
            diagnostics.push({
              code: "CONFLICTING_ACTION",
              severity: "error",
              sceneIndex,
              beatIndex,
              pageId: scene.pageId,
              target: targetDesc,
              message: `conflicting ${action.effect} action on "${targetDesc}" within scene ${sceneIndex} beat ${beatIndex}`,
            });
            continue;
          }
          for (const key of conflictSpec.interActionKeys) {
            const existingWindows = beatAttentionWindows.get(key) ?? [];
            existingWindows.push(conflictSpec.window);
            beatAttentionWindows.set(key, existingWindows);
          }
        }

        if (!hasDuplicateEntrance) {
          sceneActions.push({
            sceneIndex,
            beatIndex,
            actionIndex,
            action,
            targetDescription: targetDesc,
            ...(resolvedTarget !== undefined ? { resolvedTarget } : {}),
            ...(resolvedTargets !== undefined ? { resolvedTargets } : {}),
            entranceItems: finalEntranceItems,
            autoConnectorLabels: compat.autoConnectorLabels,
            autoChartMarks: compat.autoChartMarks,
            stackedCategoryOwners: compat.stackedCategoryOwners,
          });
        }
      }
    }

    resolvedScenes.push({
      sceneIndex,
      scene,
      ...(pageTargets !== undefined ? { pageTargets } : {}),
      nodeById,
      spanById,
      actions: sceneActions,
      explicitEntranceKeys,
      explicitEntranceTargets,
    });
  }

  // Post-scene-loop morph pair audit & UNREFERENCED_TARGET accounting.
  // Runs statically after per-scene plans resolve so advisory morph warnings fire even when
  // beat durations are omitted, timing fails, or EMPTY_SCENE occurs, and before collecting
  // unreferencedTargets.
  interface MorphEntranceCause {
    readonly beatIndex: number;
    readonly effect: ActionSpec["effect"];
    readonly label: string;
  }

  interface MorphAncestorCause extends MorphEntranceCause {
    readonly exactNodeId?: string;
    readonly astPathPrefix: string;
  }

  for (let s = 0; s < resolvedScenes.length - 1; s += 1) {
    const fromPlan = resolvedScenes[s];
    const toPlan = resolvedScenes[s + 1];
    if (
      fromPlan === undefined ||
      toPlan === undefined ||
      fromPlan.pageTargets === undefined ||
      toPlan.pageTargets === undefined
    ) {
      continue;
    }
    const outgoingTransition = fromPlan.scene.transition;
    if (outgoingTransition === undefined) {
      continue;
    }
    switch (outgoingTransition.type) {
      case "cut":
      case "fade":
      case "slide":
        continue;
      case "morph":
        break;
      default:
        assertExhaustive(outgoingTransition, "SceneTransitionSpec");
    }

    const fromRefs = referencedNodesByPage.get(fromPlan.scene.pageId);
    const toRefs = referencedNodesByPage.get(toPlan.scene.pageId);

    // 1. Validate `exclude` IDs (must exist on `from_page` OR `to_page`) and record references.
    const excludedIds = new Set<string>();
    for (const excludedId of outgoingTransition.exclude ?? []) {
      const inFrom = fromPlan.nodeById.has(excludedId);
      const inTo = toPlan.nodeById.has(excludedId);
      if (!inFrom && !inTo) {
        diagnostics.push({
          code: "UNKNOWN_TARGET",
          severity: "error",
          sceneIndex: s,
          pageId: fromPlan.scene.pageId,
          target: excludedId,
          message: `morph transition exclude target ${JSON.stringify(excludedId)} does not exist on page "${fromPlan.scene.pageId}" or page "${toPlan.scene.pageId}"`,
        });
        continue;
      }
      excludedIds.add(excludedId);
      if (inFrom) {
        fromRefs?.add(excludedId);
      }
      if (inTo) {
        toRefs?.add(excludedId);
      }
    }

    // 2. Validate `pairs` endpoints independently (`from` on `from_page`, `to` on `to_page`),
    // claiming valid halves so half-invalid pairs never falsely auto-match a shared ID.
    let hasInvalidPair = false;
    const claimedFromIds = new Set<string>();
    const claimedToIds = new Set<string>();
    const explicitFromByToId = new Map<string, NodeTargetInfo>();

    for (const pair of outgoingTransition.pairs ?? []) {
      const fromNode = fromPlan.nodeById.get(pair.from);
      const toNode = toPlan.nodeById.get(pair.to);
      if (fromNode !== undefined) {
        fromRefs?.add(fromNode.id);
        claimedFromIds.add(fromNode.id);
      } else {
        hasInvalidPair = true;
        diagnostics.push({
          code: "UNKNOWN_TARGET",
          severity: "error",
          sceneIndex: s,
          pageId: fromPlan.scene.pageId,
          target: pair.from,
          message: `morph transition pair "from" target ${JSON.stringify(pair.from)} does not exist on outgoing page "${fromPlan.scene.pageId}"`,
        });
      }
      if (toNode !== undefined) {
        toRefs?.add(toNode.id);
        claimedToIds.add(toNode.id);
      } else {
        hasInvalidPair = true;
        diagnostics.push({
          code: "UNKNOWN_TARGET",
          severity: "error",
          sceneIndex: s,
          pageId: fromPlan.scene.pageId,
          target: pair.to,
          message: `morph transition pair "to" target ${JSON.stringify(pair.to)} does not exist on incoming page "${toPlan.scene.pageId}"`,
        });
      }
      if (fromNode !== undefined && toNode !== undefined) {
        explicitFromByToId.set(toNode.id, fromNode);
      }
    }

    // 3. Build effective static matched pairs in deterministic `to_page` AST pre-order
    //    mirroring Rust `MorphTopology::build` (Step 1 explicit pairs > Step 2 ID > Step 3 diagram-scoped).
    const fromMatchedIds = new Set<string>(claimedFromIds);
    const toMatchedIds = new Set<string>(claimedToIds);
    const matchedPairs: { readonly fromNode?: NodeTargetInfo; readonly toNode: NodeTargetInfo }[] =
      [];
    for (const toNode of toPlan.pageTargets.nodes) {
      const explicitFrom = explicitFromByToId.get(toNode.id);
      if (explicitFrom !== undefined) {
        matchedPairs.push({ fromNode: explicitFrom, toNode });
        continue;
      }
      if (
        excludedIds.has(toNode.id) ||
        claimedToIds.has(toNode.id) ||
        claimedFromIds.has(toNode.id)
      ) {
        continue;
      }
      const autoFrom = fromPlan.nodeById.get(toNode.id);
      if (autoFrom !== undefined) {
        fromMatchedIds.add(autoFrom.id);
        toMatchedIds.add(toNode.id);
        matchedPairs.push({ fromNode: autoFrom, toNode });
        fromRefs?.add(autoFrom.id);
        toRefs?.add(toNode.id);
      }
    }

    // Step 3: diagram-scoped lexical `box.anchor` and connector-label pairing on same-size pages.
    if (
      fromPlan.pageTargets.size.width === toPlan.pageTargets.size.width &&
      fromPlan.pageTargets.size.height === toPlan.pageTargets.size.height
    ) {
      const phase1Len = matchedPairs.length;
      const diagramScopedPairs: {
        readonly fromNode?: NodeTargetInfo;
        readonly toNode: NodeTargetInfo;
      }[] = [];

      const tryInsertStep3Pair = (
        fromElementId: string | undefined,
        toElementId: string | undefined,
      ): void => {
        if (fromElementId === undefined && toElementId === undefined) {
          return;
        }
        if (
          fromElementId !== undefined &&
          (excludedIds.has(fromElementId) || fromMatchedIds.has(fromElementId))
        ) {
          return;
        }
        if (
          toElementId !== undefined &&
          (excludedIds.has(toElementId) || toMatchedIds.has(toElementId))
        ) {
          return;
        }
        const fromNode =
          fromElementId !== undefined ? fromPlan.nodeById.get(fromElementId) : undefined;
        const toNode = toElementId !== undefined ? toPlan.nodeById.get(toElementId) : undefined;
        if (fromElementId !== undefined && fromNode === undefined) {
          return;
        }
        if (toElementId !== undefined && toNode === undefined) {
          return;
        }
        if (fromNode !== undefined) {
          fromMatchedIds.add(fromNode.id);
          fromRefs?.add(fromNode.id);
        }
        if (toNode !== undefined) {
          toMatchedIds.add(toNode.id);
          toRefs?.add(toNode.id);
          diagramScopedPairs.push({
            ...(fromNode !== undefined ? { fromNode } : {}),
            toNode,
          });
        }
      };

      const zipLabels = (
        fromLabels: readonly DiagramConnectorLabelTargetInfo[],
        toLabels: readonly DiagramConnectorLabelTargetInfo[],
      ): void => {
        const count = Math.min(fromLabels.length, toLabels.length);
        for (let i = 0; i < count; i += 1) {
          const la = fromLabels[i];
          const lb = toLabels[i];
          if (la !== undefined && lb !== undefined) {
            tryInsertStep3Pair(la.elementId, lb.elementId);
          }
        }
      };

      for (let idx = 0; idx < phase1Len; idx += 1) {
        const pair = matchedPairs[idx];
        if (
          pair === undefined ||
          pair.fromNode === undefined ||
          pair.fromNode.detail?.type !== "diagram" ||
          pair.toNode.detail?.type !== "diagram"
        ) {
          continue;
        }
        const fromDiag = pair.fromNode.detail;
        const toDiag = pair.toNode.detail;

        const fromAnchorByName = new Map<string, DiagramAnchorTargetInfo>();
        for (const anchor of fromDiag.anchors) {
          fromAnchorByName.set(anchor.name, anchor);
        }
        for (const toAnchor of toDiag.anchors) {
          const fromAnchor = fromAnchorByName.get(toAnchor.name);
          if (fromAnchor !== undefined) {
            tryInsertStep3Pair(fromAnchor.elementId, toAnchor.elementId);
          }
        }

        const sameNode =
          fromPlan.pageTargets === toPlan.pageTargets && pair.fromNode.id === pair.toNode.id;
        const matching = matchDiagramConnectors(fromDiag, toDiag, sameNode);

        for (const ep of matching.matchedEdges) {
          const ea = fromDiag.connectors[ep.fromConnIdx];
          const eb = toDiag.connectors[ep.toConnIdx];
          if (ea !== undefined && eb !== undefined && ea.kind === "edge" && eb.kind === "edge") {
            zipLabels(ea.labels, eb.labels);
          }
        }
        for (const bp of matching.matchedBuses) {
          const ba = fromDiag.connectors[bp.fromConnIdx];
          const bb = toDiag.connectors[bp.toConnIdx];
          if (ba !== undefined && bb !== undefined && ba.kind === "bus" && bb.kind === "bus") {
            zipLabels(ba.labels, bb.labels);
            for (const br of bp.matchedBranches) {
              const bra = ba.branches[br.fromBranchIdx];
              const brb = bb.branches[br.toBranchIdx];
              if (bra !== undefined && brb !== undefined) {
                zipLabels(bra.labels, brb.labels);
              }
            }
          }
        }
      }

      if (diagramScopedPairs.length > 0) {
        const toNodeOrder = new Map<string, number>();
        for (let i = 0; i < toPlan.pageTargets.nodes.length; i += 1) {
          const node = toPlan.pageTargets.nodes[i];
          if (node !== undefined) {
            toNodeOrder.set(node.id, i);
          }
        }
        matchedPairs.push(...diagramScopedPairs);
        matchedPairs.sort(
          (a, b) => (toNodeOrder.get(a.toNode.id) ?? 0) - (toNodeOrder.get(b.toNode.id) ?? 0),
        );
      }
    }

    // 4. Warn when zero matches exist unless explicit `pairs` already failed UNKNOWN_TARGET.
    if (matchedPairs.length === 0) {
      if (!hasInvalidPair) {
        diagnostics.push({
          code: "MORPH_NO_MATCHED_TARGETS",
          severity: "warning",
          sceneIndex: s,
          pageId: fromPlan.scene.pageId,
          message: `morph transition from scene ${s} (pageId "${fromPlan.scene.pageId}") to scene ${s + 1} (pageId "${toPlan.scene.pageId}") has no matching NodeSpec.id targets and will fall back to fade`,
        });
      }
      continue;
    }

    // Collect destination-scene entrance ownership in ascending (beatIndex, actionIndex) order.
    const wholeNodeEntranceById = new Map<string, MorphEntranceCause>();
    const ancestorCauses: MorphAncestorCause[] = [];
    const seenAncestorKeys = new Set<string>();
    const compositeSubTargetEntranceByNodeId = new Map<string, MorphEntranceCause>();

    const recordCompositeSubTarget = (
      nodeId: string,
      beatIndex: number,
      effect: ActionSpec["effect"],
    ): void => {
      if (!compositeSubTargetEntranceByNodeId.has(nodeId)) {
        compositeSubTargetEntranceByNodeId.set(nodeId, {
          beatIndex,
          effect,
          label: effect,
        });
      }
    };

    const recordEntranceTarget = (
      ft: FrameTarget,
      beatIndex: number,
      effect: ActionSpec["effect"],
      isAutoLabel: boolean,
    ): void => {
      switch (ft.type) {
        case "node": {
          if (!wholeNodeEntranceById.has(ft.id)) {
            wholeNodeEntranceById.set(ft.id, {
              beatIndex,
              effect,
              label: isAutoLabel ? `${effect} (auto connector label)` : effect,
            });
            const ancestorNode = toPlan.nodeById.get(ft.id);
            if (ancestorNode !== undefined) {
              const key = `node:${JSON.stringify(ft.id)}`;
              if (!seenAncestorKeys.has(key)) {
                seenAncestorKeys.add(key);
                ancestorCauses.push({
                  beatIndex,
                  effect,
                  astPathPrefix: `${ancestorNode.astPath}.`,
                  label: isAutoLabel
                    ? `ancestor "${ft.id}" (${effect}, auto connector label)`
                    : `ancestor "${ft.id}" (${effect})`,
                });
              }
            }
          }
          break;
        }
        case "diagramConnectorLabel": {
          const diagNode = toPlan.nodeById.get(ft.id);
          if (diagNode !== undefined) {
            const labelRootAstPath =
              ft.branchIndex !== undefined
                ? `${diagNode.astPath}.connectors[${ft.connectorIndex}].branches[${ft.branchIndex}].labels[${ft.labelIndex}].node`
                : `${diagNode.astPath}.connectors[${ft.connectorIndex}].labels[${ft.labelIndex}].node`;
            const key = `diagLabel:${labelRootAstPath}`;
            if (!seenAncestorKeys.has(key)) {
              seenAncestorKeys.add(key);
              const labelLoc =
                ft.branchIndex !== undefined
                  ? `diagram "${ft.id}" connector ${ft.connectorIndex} branch ${ft.branchIndex} label ${ft.labelIndex}`
                  : `diagram "${ft.id}" connector ${ft.connectorIndex} label ${ft.labelIndex}`;
              ancestorCauses.push({
                beatIndex,
                effect,
                astPathPrefix: `${labelRootAstPath}.`,
                label: isAutoLabel
                  ? `ancestor subtree ${labelLoc} (${effect}, auto connector label)`
                  : `ancestor subtree ${labelLoc} (${effect})`,
              });
            }
          }
          recordCompositeSubTarget(ft.id, beatIndex, effect);
          break;
        }
        case "diagramAnchor": {
          const diagNode = toPlan.nodeById.get(ft.id);
          if (diagNode?.detail?.type === "diagram") {
            const parentByAnchor = new Map<string, string | undefined>();
            for (const anchor of diagNode.detail.anchors) {
              parentByAnchor.set(anchor.name, anchor.parentAnchor);
            }
            for (const anchor of diagNode.detail.anchors) {
              if (anchor.name === ft.anchor || anchor.elementId === undefined) {
                continue;
              }
              let cur = anchor.parentAnchor;
              const visited = new Set<string>([anchor.name]);
              let isDescendant = false;
              while (cur !== undefined && !visited.has(cur)) {
                if (cur === ft.anchor) {
                  isDescendant = true;
                  break;
                }
                visited.add(cur);
                cur = parentByAnchor.get(cur);
              }
              if (!isDescendant) {
                continue;
              }
              const descNode = toPlan.nodeById.get(anchor.elementId);
              if (descNode === undefined) {
                continue;
              }
              const key = `diagAnchorDesc:${JSON.stringify(ft.id)}:${JSON.stringify(ft.anchor)}:${JSON.stringify(descNode.id)}`;
              if (!seenAncestorKeys.has(key)) {
                seenAncestorKeys.add(key);
                ancestorCauses.push({
                  beatIndex,
                  effect,
                  exactNodeId: descNode.id,
                  astPathPrefix: `${descNode.astPath}.`,
                  label: `ancestor diagram anchor "${ft.anchor}" on "${ft.id}" (${effect})`,
                });
              }
            }
          }
          recordCompositeSubTarget(ft.id, beatIndex, effect);
          break;
        }
        case "chartRole":
        case "chart":
        case "tableHeaderRow":
        case "tableBodyRow":
        case "tableColumn":
        case "tableCell":
        case "listItem":
        case "diagramConnector":
        case "diagramBusBranch":
        case "svgElement": {
          recordCompositeSubTarget(ft.id, beatIndex, effect);
          break;
        }
        case "span":
          break;
        default:
          assertExhaustive(ft, "FrameTarget");
      }
    };

    for (const entry of toPlan.actions) {
      for (const item of entry.entranceItems) {
        recordEntranceTarget(item.frameTarget, entry.beatIndex, entry.action.effect, false);
      }
      for (const autoLbl of entry.autoConnectorLabels) {
        if (!toPlan.explicitEntranceKeys.has(autoLbl.targetKey)) {
          recordEntranceTarget(autoLbl.frameTarget, entry.beatIndex, entry.action.effect, true);
        }
      }
    }

    for (const { fromNode, toNode } of matchedPairs) {
      const pairLabel =
        fromNode === undefined || fromNode.id === toNode.id
          ? `"${toNode.id}"`
          : `"${fromNode.id}" -> "${toNode.id}"`;
      const directCause = wholeNodeEntranceById.get(toNode.id);
      if (directCause !== undefined) {
        diagnostics.push({
          code: "MORPH_TARGET_HIDDEN_ON_ENTRY",
          severity: "warning",
          sceneIndex: s + 1,
          beatIndex: directCause.beatIndex,
          pageId: toPlan.scene.pageId,
          target: toNode.id,
          message: `morph target ${pairLabel} from scene ${s} (pageId "${fromPlan.scene.pageId}") to scene ${s + 1} (pageId "${toPlan.scene.pageId}") is hidden on entry by direct ${directCause.label} in beat ${directCause.beatIndex}`,
        });
        continue;
      }

      const ancestorCause = ancestorCauses.find(
        (c) => c.exactNodeId === toNode.id || toNode.astPath.startsWith(c.astPathPrefix),
      );
      if (ancestorCause !== undefined) {
        diagnostics.push({
          code: "MORPH_TARGET_HIDDEN_ON_ENTRY",
          severity: "warning",
          sceneIndex: s + 1,
          beatIndex: ancestorCause.beatIndex,
          pageId: toPlan.scene.pageId,
          target: toNode.id,
          message: `morph target ${pairLabel} from scene ${s} (pageId "${fromPlan.scene.pageId}") to scene ${s + 1} (pageId "${toPlan.scene.pageId}") is hidden on entry by ${ancestorCause.label} in beat ${ancestorCause.beatIndex}`,
        });
        continue;
      }

      const compositeCause = compositeSubTargetEntranceByNodeId.get(toNode.id);
      if (compositeCause !== undefined) {
        diagnostics.push({
          code: "MORPH_TARGET_HIDDEN_ON_ENTRY",
          severity: "warning",
          sceneIndex: s + 1,
          beatIndex: compositeCause.beatIndex,
          pageId: toPlan.scene.pageId,
          target: toNode.id,
          message: `morph target ${pairLabel} from scene ${s} (pageId "${fromPlan.scene.pageId}") to scene ${s + 1} (pageId "${toPlan.scene.pageId}") has composite sub-targets hidden on entry by ${compositeCause.label} in beat ${compositeCause.beatIndex}`,
        });
      }
    }
  }

  // Collect unreferenced targets strictly for pages referenced by >= 1 scene.
  // UNREFERENCED_TARGET diagnostics are opt-in in `audit.ts` via `thresholds.warnUnreferencedTargets`.
  const unreferencedTargets: { readonly pageId: string; readonly nodeId: string }[] = [];
  for (const pageTargets of referencedPagesInOrder) {
    const pid = pageTargets.pageId;
    if (pid === undefined) {
      continue;
    }
    const refSet = referencedNodesByPage.get(pid);
    for (const node of pageTargets.nodes) {
      if (refSet === undefined || !refSet.has(node.id)) {
        unreferencedTargets.push({ pageId: pid, nodeId: node.id });
      }
    }
  }

  return {
    storyboard,
    scenes: resolvedScenes,
    unreferencedTargets,
    diagnostics,
    videoValid: videoDiags.length === 0,
  };
}

export function resolveStoryboard(
  rawStoryboard: StoryboardSpec,
  targets: DocumentTargets,
  video: VideoConfig,
): ResolvedStoryboardResult {
  // Validate raw unbuilt StoryboardSpec upfront while preserving collected audit errors
  // (EMPTY_STORYBOARD, EMPTY_SCENE, duplicate beat.id -> INVALID_BEAT_TIMING, etc.).
  const storyboard = normalizeStoryboardSpec(rawStoryboard, { allowDuplicateBeatIds: true });
  return resolveNormalizedStoryboard(storyboard, targets, video);
}
