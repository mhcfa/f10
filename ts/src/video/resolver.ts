/**
 * Strict target-selector resolver, action-target compatibility validator,
 * duplicate-entrance & conflict detector, and unreferenced-target analyzer.
 *
 * Shared single source of truth used by both `solveVideoTimeline` and `auditVideoTimeline`.
 */

import type {
  ChartMarkKind,
  ChartPreset,
  ChartTarget,
  ChartTargets,
  DiagramConnectorLabelTargetInfo,
  DiagramConnectorTargetInfo,
  DiagramTargets,
  DocumentTargets,
  ListTargets,
  NodeTargetInfo,
  PageTargets,
  TableTargets,
} from "../audit.js";
import { F10Error, formatUnknownValue } from "../errors.js";
import { normalizeStoryboardSpec, resolveSceneCaptionConfig } from "./builders.js";
import { normalizeZero } from "./easing.js";
import type { ChartPart, FrameTarget } from "./runtime.js";
import {
  DEFAULT_VIDEO_MAX_CANVAS_BYTES,
  DEFAULT_VIDEO_MAX_EDGE_PX,
  DEFAULT_VIDEO_MAX_FPS,
  DEFAULT_VIDEO_MIN_EDGE_PX,
  DEFAULT_VIDEO_MIN_FPS,
} from "./spec.js";
import type {
  ActionSpec,
  ChartMarkSelector,
  ChartTargetSelector,
  DiagramConnectorSelector,
  DiagramLabelSelector,
  IndexOrName,
  SankeyNodeSelector,
  SceneSpec,
  StoryboardSpec,
  TargetSelector,
  VideoAuditDiagnostic,
  VideoConfig,
} from "./spec.js";

// ---------------------------------------------------------------------------
// Chart preset classification sets
// ---------------------------------------------------------------------------

export const VERTICAL_BAR_PRESETS: ReadonlySet<ChartPreset> = new Set([
  "timelineBars",
  "groupedBars",
  "stackedTimelineBars",
]);

export const HORIZONTAL_BAR_PRESETS: ReadonlySet<ChartPreset> = new Set([
  "horizontalBars",
  "groupedHorizontalBars",
  "stackedHorizontalBars",
]);

export const ALL_GROW_BAR_PRESETS: ReadonlySet<ChartPreset> = new Set([
  ...VERTICAL_BAR_PRESETS,
  ...HORIZONTAL_BAR_PRESETS,
]);

const SINGLE_BAR_PRESETS: ReadonlySet<ChartPreset> = new Set(["timelineBars", "horizontalBars"]);
const GROUPED_BAR_PRESETS: ReadonlySet<ChartPreset> = new Set([
  "groupedBars",
  "groupedHorizontalBars",
]);
export const STACKED_BAR_PRESETS: ReadonlySet<ChartPreset> = new Set([
  "stackedTimelineBars",
  "stackedHorizontalBars",
]);
const SERIES_CAPABLE_PRESETS: ReadonlySet<ChartPreset> = new Set([
  "groupedBars",
  "groupedHorizontalBars",
  "stackedTimelineBars",
  "stackedHorizontalBars",
  "multiScenarioLines",
  "stackedArea",
  "scatter",
  "bubble",
]);
const GROUPED_OR_STACKED_BAR_PRESETS: ReadonlySet<ChartPreset> = new Set([
  "groupedBars",
  "groupedHorizontalBars",
  "stackedTimelineBars",
  "stackedHorizontalBars",
]);
const XY_PRESETS: ReadonlySet<ChartPreset> = new Set(["scatter", "bubble"]);
const POLAR_PRESETS: ReadonlySet<ChartPreset> = new Set(["pie", "donut"]);
const DRAW_LINE_STROKE_MARKS: ReadonlySet<ChartMarkKind> = new Set([
  "referenceLine",
  "categoryLine",
  "growthArrow",
  "lineOverlay",
]);

// ---------------------------------------------------------------------------
// Canonical key serialization & human-readable descriptions
// ---------------------------------------------------------------------------

function assertExhaustive(value: never, context: string): never {
  throw new F10Error("INVALID_VALUE", `unexpected ${context}: ${formatUnknownValue(value)}`);
}

function isTableRowTarget(t: FrameTarget): boolean {
  return t.type === "tableHeaderRow" || t.type === "tableBodyRow";
}

export function chartTargetKey(target: ChartTarget): string {
  switch (target.kind) {
    case "bar":
      return `bar:${target.categoryIndex}`;
    case "groupedBar":
      return `groupedBar:${target.categoryIndex}:${target.seriesIndex}`;
    case "stackedSegment":
      return `stackedSegment:${target.categoryIndex}:${target.seriesIndex}`;
    case "stackCategory":
      return `stackCategory:${target.categoryIndex}`;
    case "bridgeStep":
      return `bridgeStep:${target.stepIndex}`;
    case "series":
      return `series:${target.seriesIndex}`;
    case "range":
      return `range:${target.rangeIndex}`;
    case "xyPoint":
      return `xyPoint:${target.seriesIndex}:${target.pointIndex}`;
    case "slice":
      return `slice:${target.sliceIndex}`;
    case "donutCenter":
      return "donutCenter";
    case "tile":
      return target.groupIndex !== undefined
        ? `tile:${target.groupIndex}:${target.itemIndex}`
        : `tile:_:${target.itemIndex}`;
    case "treemapGroup":
      return `treemapGroup:${target.groupIndex}`;
    case "sankeyStage":
      return `sankeyStage:${target.stageIndex}`;
    case "sankeyNode":
      return `sankeyNode:${JSON.stringify(target.nodeId)}`;
    case "sankeyLink":
      return `sankeyLink:${JSON.stringify(target.sourceId)}->${JSON.stringify(target.targetId)}`;
    case "mark":
      return `mark:${target.markIndex}`;
    default:
      return assertExhaustive(target, "ChartTarget");
  }
}

export function frameTargetKey(target: FrameTarget): string {
  switch (target.type) {
    case "node":
      return `node:${JSON.stringify(target.id)}`;
    case "chartRole":
      return `chartRole:${JSON.stringify(target.id)}:${target.role}`;
    case "chart":
      return `chart:${JSON.stringify(target.id)}:${chartTargetKey(target.target)}:${target.part ?? "*"}`;
    case "tableHeaderRow":
      return `tableHeaderRow:${JSON.stringify(target.id)}:${target.index}`;
    case "tableBodyRow":
      return `tableBodyRow:${JSON.stringify(target.id)}:${target.index}`;
    case "tableColumn":
      return `tableColumn:${JSON.stringify(target.id)}:${target.index}`;
    case "listItem":
      return `listItem:${JSON.stringify(target.id)}:${target.index}`;
    case "diagramConnector":
      return `diagramConnector:${JSON.stringify(target.id)}:${target.index}`;
    case "diagramBusBranch":
      return `diagramBusBranch:${JSON.stringify(target.id)}:${target.connectorIndex}:${target.branchIndex}`;
    case "diagramConnectorLabel":
      return `diagramConnectorLabel:${JSON.stringify(target.id)}:${target.connectorIndex}:${target.branchIndex ?? "_"}:${target.labelIndex}`;
    default:
      return assertExhaustive(target, "FrameTarget");
  }
}

function formatIndexOrName(v: IndexOrName): string {
  return typeof v === "number" ? String(v) : JSON.stringify(v);
}

function describeMarkSelector(m: ChartMarkSelector): string {
  switch (m.by) {
    case "markIndex":
      return `mark[${m.markIndex}]`;
    case "kindIndex":
      return `mark(${m.kind}[${m.index}])`;
    case "kind":
      return `mark(${m.kind})`;
    case "label":
      return m.kind !== undefined
        ? `mark(${m.kind}, ${JSON.stringify(m.label)})`
        : `mark(${JSON.stringify(m.label)})`;
    default:
      return assertExhaustive(m, "ChartMarkSelector");
  }
}

function describeSankeyNodeSelector(n: SankeyNodeSelector): string {
  switch (n.by) {
    case "id":
      return `node(${JSON.stringify(n.nodeId)})`;
    case "label":
      return `node(label=${JSON.stringify(n.label)})`;
    default:
      return assertExhaustive(n, "SankeyNodeSelector");
  }
}

function describeChartTargetSelector(t: ChartTargetSelector): string {
  switch (t.kind) {
    case "bar":
      return `bar(${formatIndexOrName(t.category)})`;
    case "groupedBar":
      return `groupedBar(${formatIndexOrName(t.category)}, ${formatIndexOrName(t.series)})`;
    case "stackedSegment":
      return `stackedSegment(${formatIndexOrName(t.category)}, ${formatIndexOrName(t.series)})`;
    case "stackCategory":
      return `stackCategory(${formatIndexOrName(t.category)})`;
    case "bridgeStep":
      return `bridgeStep(${formatIndexOrName(t.step)})`;
    case "series":
      return `series(${formatIndexOrName(t.series)})`;
    case "range":
      return `range(${formatIndexOrName(t.range)})`;
    case "xyPoint":
      return `xyPoint(${formatIndexOrName(t.series)}, ${formatIndexOrName(t.point)})`;
    case "slice":
      return `slice(${formatIndexOrName(t.slice)})`;
    case "donutCenter":
      return "donutCenter";
    case "tile":
      return t.group !== undefined
        ? `tile(${formatIndexOrName(t.group)}, ${formatIndexOrName(t.item)})`
        : `tile(${formatIndexOrName(t.item)})`;
    case "treemapGroup":
      return `treemapGroup(${formatIndexOrName(t.group)})`;
    case "sankeyStage":
      return `sankeyStage(${formatIndexOrName(t.stage)})`;
    case "sankeyNode":
      return `sankeyNode(${describeSankeyNodeSelector(t.node)})`;
    case "sankeyLink":
      return `sankeyLink(${JSON.stringify(t.sourceId)}->${JSON.stringify(t.targetId)})`;
    case "mark":
      return describeMarkSelector(t.mark);
    default:
      return assertExhaustive(t, "ChartTargetSelector");
  }
}

function describeDiagramConnectorSelector(c: DiagramConnectorSelector): string {
  switch (c.by) {
    case "index":
      return `conn[${c.index}]`;
    case "edge":
      return `edge(${c.fromAnchor}->${c.toAnchor})`;
    case "bus":
      return `bus(${c.fromAnchor})`;
    default:
      return assertExhaustive(c, "DiagramConnectorSelector");
  }
}

function describeDiagramLabelSelector(l: DiagramLabelSelector): string {
  switch (l.by) {
    case "index":
      return `label[${l.index}]`;
    case "elementId":
      return `label(#${l.elementId})`;
    default:
      return assertExhaustive(l, "DiagramLabelSelector");
  }
}

export function describeTargetSelector(selector: TargetSelector): string {
  switch (selector.type) {
    case "node":
      return selector.id;
    case "chartRole":
      return `${selector.id}.role(${selector.role})`;
    case "chart": {
      const partSuffix = selector.part !== undefined ? `.${selector.part}` : "";
      return `${selector.id}.${describeChartTargetSelector(selector.target)}${partSuffix}`;
    }
    case "tableHeaderRow":
      return `${selector.id}.headerRow(${formatIndexOrName(selector.row)})`;
    case "tableBodyRow":
      return `${selector.id}.bodyRow(${formatIndexOrName(selector.row)})`;
    case "tableColumn":
      return `${selector.id}.column(${formatIndexOrName(selector.column)})`;
    case "listItem":
      return `${selector.id}.item(${formatIndexOrName(selector.item)})`;
    case "diagramConnector":
      return `${selector.id}.${describeDiagramConnectorSelector(selector.connector)}`;
    case "diagramBusBranch":
      return `${selector.id}.${describeDiagramConnectorSelector(selector.connector)}.branch(${formatIndexOrName(selector.branch)})`;
    case "diagramConnectorLabel": {
      const branchPart =
        selector.branch !== undefined ? `.branch(${formatIndexOrName(selector.branch)})` : "";
      return `${selector.id}.${describeDiagramConnectorSelector(selector.connector)}${branchPart}.${describeDiagramLabelSelector(selector.label)}`;
    }
    default:
      return assertExhaustive(selector, "TargetSelector");
  }
}

export function describeAction(action: ActionSpec): string {
  if (action.effect === "emphasisBox") {
    if (action.target !== undefined) {
      return `emphasisBox(${describeTargetSelector(action.target)})`;
    }
    if (action.rect !== undefined) {
      return `emphasisBox(rect:${action.rect.x},${action.rect.y},${action.rect.width}x${action.rect.height})`;
    }
    return "emphasisBox";
  }
  return `${action.effect}(${describeTargetSelector(action.target)})`;
}

// ---------------------------------------------------------------------------
// Resolved intermediate representations consumed by timeline.ts & audit.ts
// ---------------------------------------------------------------------------

export interface ResolvedTargetResult {
  readonly ok: true;
  readonly frameTarget: FrameTarget;
  /** Owning top-level named node (e.g., the chart/table/list/diagram or the node itself). */
  readonly ownerNode: NodeTargetInfo;
  /** For `diagramConnectorLabel` with `elementId`, the resolved label `NodeTargetInfo`. */
  readonly aliasNode?: NodeTargetInfo;
  /** Original selector type preserved even after `diagramConnectorLabel` -> `node` normalization. */
  readonly selectorType: TargetSelector["type"];
  /** Resolved chart mark kind when targeting a chart `mark`. */
  readonly chartMarkKind?: ChartMarkKind;
  /** Resolved diagram connector info when targeting a diagram connector / bus branch. */
  readonly diagramConnector?: DiagramConnectorTargetInfo;
  /** Resolved bus branch index when targeting `diagramBusBranch`. */
  readonly diagramBranchIndex?: number;
}

export interface TargetResolutionFailure {
  readonly ok: false;
  readonly code: "UNKNOWN_TARGET" | "AMBIGUOUS_TARGET";
  readonly message: string;
}

export type TargetResolution = ResolvedTargetResult | TargetResolutionFailure;

export interface EntranceOwnershipEntry {
  readonly frameTarget: FrameTarget;
  readonly targetKey: string;
  readonly ownerNodeId: string;
  readonly staggerSlot: number;
}

export interface ResolvedActionEntry {
  readonly sceneIndex: number;
  readonly beatIndex: number;
  readonly actionIndex: number;
  readonly action: ActionSpec;
  readonly targetDescription: string;
  readonly resolvedTarget?: ResolvedTargetResult;
  /** Populated for the 9 entrance actions: canonical targets entered by this action. */
  readonly entranceItems: readonly EntranceOwnershipEntry[];
  /**
   * Populated for `drawConnector` (`includeLabels !== false`): attached label targets
   * paired with their parent stagger slot, filtered later to exclude labels with explicit entrances.
   */
  readonly autoConnectorLabels: readonly {
    readonly frameTarget: FrameTarget;
    readonly targetKey: string;
    readonly labelElementId?: string;
    readonly staggerSlot: number;
  }[];
  /** True for `growBars` with `order: "series"` on stacked bar presets (owns StackCategory totals/separators). */
  readonly ownsStackedCategories: boolean;
}

export interface ResolvedScenePlan {
  readonly sceneIndex: number;
  readonly scene: SceneSpec;
  readonly pageTargets?: PageTargets;
  readonly captionTarget?: string;
  readonly nodeById: ReadonlyMap<string, NodeTargetInfo>;
  readonly actions: readonly ResolvedActionEntry[];
  /** Set of canonical `frameTargetKey`s having an explicit entrance anywhere in the scene. */
  readonly explicitEntranceKeys: ReadonlySet<string>;
}

export interface ResolvedStoryboardResult {
  readonly storyboard: StoryboardSpec;
  readonly scenes: readonly ResolvedScenePlan[];
  readonly unreferencedTargets: readonly { readonly pageId: string; readonly nodeId: string }[];
  readonly diagnostics: readonly VideoAuditDiagnostic[];
  readonly videoValid: boolean;
}

// ---------------------------------------------------------------------------
// VideoConfig validation
// ---------------------------------------------------------------------------

export function validateVideoConfig(video: VideoConfig): readonly VideoAuditDiagnostic[] {
  const diags: VideoAuditDiagnostic[] = [];
  const { widthPx, heightPx, fps } = video;

  if (
    typeof widthPx !== "number" ||
    !Number.isSafeInteger(widthPx) ||
    widthPx < DEFAULT_VIDEO_MIN_EDGE_PX ||
    widthPx > DEFAULT_VIDEO_MAX_EDGE_PX ||
    widthPx % 2 !== 0
  ) {
    diags.push({
      code: "INVALID_VIDEO_CONFIG",
      severity: "error",
      message: `video.widthPx (${String(widthPx)}) must be an even integer in [${DEFAULT_VIDEO_MIN_EDGE_PX}, ${DEFAULT_VIDEO_MAX_EDGE_PX}]`,
    });
  }

  if (
    typeof heightPx !== "number" ||
    !Number.isSafeInteger(heightPx) ||
    heightPx < DEFAULT_VIDEO_MIN_EDGE_PX ||
    heightPx > DEFAULT_VIDEO_MAX_EDGE_PX ||
    heightPx % 2 !== 0
  ) {
    diags.push({
      code: "INVALID_VIDEO_CONFIG",
      severity: "error",
      message: `video.heightPx (${String(heightPx)}) must be an even integer in [${DEFAULT_VIDEO_MIN_EDGE_PX}, ${DEFAULT_VIDEO_MAX_EDGE_PX}]`,
    });
  }

  if (diags.length === 0 && widthPx * heightPx * 4 > DEFAULT_VIDEO_MAX_CANVAS_BYTES) {
    diags.push({
      code: "INVALID_VIDEO_CONFIG",
      severity: "error",
      message: `video canvas (${widthPx}x${heightPx}) exceeds maximum RGBA8 budget (${DEFAULT_VIDEO_MAX_CANVAS_BYTES} bytes)`,
    });
  }

  if (
    typeof fps !== "number" ||
    !Number.isSafeInteger(fps) ||
    fps < DEFAULT_VIDEO_MIN_FPS ||
    fps > DEFAULT_VIDEO_MAX_FPS
  ) {
    diags.push({
      code: "INVALID_VIDEO_CONFIG",
      severity: "error",
      message: `video.fps (${String(fps)}) must be an integer in [${DEFAULT_VIDEO_MIN_FPS}, ${DEFAULT_VIDEO_MAX_FPS}]`,
    });
  }

  return diags;
}

// ---------------------------------------------------------------------------
// Core selector resolution against PageTargets
// ---------------------------------------------------------------------------

type IndexResolution = { readonly ok: true; readonly index: number } | TargetResolutionFailure;

function resolveIndexOrName(
  values: readonly (string | undefined)[],
  query: IndexOrName,
  noun: string,
  ownerId: string,
): IndexResolution {
  if (typeof query === "number") {
    if (!Number.isSafeInteger(query) || query < 0 || query >= values.length) {
      return {
        ok: false,
        code: "UNKNOWN_TARGET",
        message: `${noun} index ${query} out of bounds on "${ownerId}" (${values.length} available)`,
      };
    }
    return { ok: true, index: normalizeZero(query) };
  }
  const matches: number[] = [];
  for (let i = 0; i < values.length; i += 1) {
    if (values[i] === query) {
      matches.push(i);
    }
  }
  if (matches.length === 0) {
    return {
      ok: false,
      code: "UNKNOWN_TARGET",
      message: `unknown ${noun} ${JSON.stringify(query)} on "${ownerId}"`,
    };
  }
  if (matches.length > 1) {
    return {
      ok: false,
      code: "AMBIGUOUS_TARGET",
      message: `ambiguous ${noun} ${JSON.stringify(query)} on "${ownerId}" matches indices [${matches.join(", ")}]`,
    };
  }
  const matchedIndex = matches[0];
  if (matchedIndex === undefined) {
    return {
      ok: false,
      code: "UNKNOWN_TARGET",
      message: `unknown ${noun} ${JSON.stringify(query)} on "${ownerId}"`,
    };
  }
  return { ok: true, index: matchedIndex };
}

function resolveChartSelector(
  ownerNode: NodeTargetInfo,
  chart: ChartTargets,
  sel: ChartTargetSelector,
  part: ChartPart | undefined,
): TargetResolution {
  const id = ownerNode.id;
  const makeOk = (target: ChartTarget, chartMarkKind?: ChartMarkKind): ResolvedTargetResult => ({
    ok: true,
    frameTarget:
      part !== undefined ? { type: "chart", id, target, part } : { type: "chart", id, target },
    ownerNode,
    selectorType: "chart",
    ...(chartMarkKind !== undefined ? { chartMarkKind } : {}),
  });

  switch (sel.kind) {
    case "bar": {
      if (!SINGLE_BAR_PRESETS.has(chart.preset)) {
        return {
          ok: false,
          code: "UNKNOWN_TARGET",
          message: `bar target is not valid for chart "${id}" (preset "${chart.preset}")`,
        };
      }
      const cat = resolveIndexOrName(chart.categories, sel.category, "category", id);
      if (!cat.ok) {
        return cat;
      }
      return makeOk({ kind: "bar", categoryIndex: cat.index });
    }
    case "groupedBar": {
      if (!GROUPED_BAR_PRESETS.has(chart.preset)) {
        return {
          ok: false,
          code: "UNKNOWN_TARGET",
          message: `groupedBar target is not valid for chart "${id}" (preset "${chart.preset}")`,
        };
      }
      const cat = resolveIndexOrName(chart.categories, sel.category, "category", id);
      if (!cat.ok) {
        return cat;
      }
      const ser = resolveIndexOrName(chart.series, sel.series, "series", id);
      if (!ser.ok) {
        return ser;
      }
      return makeOk({ kind: "groupedBar", categoryIndex: cat.index, seriesIndex: ser.index });
    }
    case "stackedSegment": {
      if (!STACKED_BAR_PRESETS.has(chart.preset)) {
        return {
          ok: false,
          code: "UNKNOWN_TARGET",
          message: `stackedSegment target is not valid for chart "${id}" (preset "${chart.preset}")`,
        };
      }
      const cat = resolveIndexOrName(chart.categories, sel.category, "category", id);
      if (!cat.ok) {
        return cat;
      }
      const ser = resolveIndexOrName(chart.series, sel.series, "series", id);
      if (!ser.ok) {
        return ser;
      }
      return makeOk({ kind: "stackedSegment", categoryIndex: cat.index, seriesIndex: ser.index });
    }
    case "stackCategory": {
      if (!STACKED_BAR_PRESETS.has(chart.preset)) {
        return {
          ok: false,
          code: "UNKNOWN_TARGET",
          message: `stackCategory target is not valid for chart "${id}" (preset "${chart.preset}")`,
        };
      }
      const cat = resolveIndexOrName(chart.categories, sel.category, "category", id);
      if (!cat.ok) {
        return cat;
      }
      return makeOk({ kind: "stackCategory", categoryIndex: cat.index });
    }
    case "bridgeStep": {
      if (chart.preset !== "varianceBridge") {
        return {
          ok: false,
          code: "UNKNOWN_TARGET",
          message: `bridgeStep target is not valid for chart "${id}" (preset "${chart.preset}")`,
        };
      }
      const step = resolveIndexOrName(chart.categories, sel.step, "bridgeStep", id);
      if (!step.ok) {
        return step;
      }
      return makeOk({ kind: "bridgeStep", stepIndex: step.index });
    }
    case "series": {
      if (!SERIES_CAPABLE_PRESETS.has(chart.preset)) {
        return {
          ok: false,
          code: "UNKNOWN_TARGET",
          message: `series target is not valid for chart "${id}" (preset "${chart.preset}")`,
        };
      }
      const ser = resolveIndexOrName(chart.series, sel.series, "series", id);
      if (!ser.ok) {
        return ser;
      }
      return makeOk({ kind: "series", seriesIndex: ser.index });
    }
    case "range": {
      if (chart.preset !== "footballField") {
        return {
          ok: false,
          code: "UNKNOWN_TARGET",
          message: `range target is not valid for chart "${id}" (preset "${chart.preset}")`,
        };
      }
      const rng = resolveIndexOrName(chart.categories, sel.range, "range", id);
      if (!rng.ok) {
        return rng;
      }
      return makeOk({ kind: "range", rangeIndex: rng.index });
    }
    case "xyPoint": {
      if (!XY_PRESETS.has(chart.preset)) {
        return {
          ok: false,
          code: "UNKNOWN_TARGET",
          message: `xyPoint target is not valid for chart "${id}" (preset "${chart.preset}")`,
        };
      }
      const ser = resolveIndexOrName(chart.series, sel.series, "series", id);
      if (!ser.ok) {
        return ser;
      }
      const points: { readonly pointIndex: number; readonly label?: string }[] = [];
      for (const entry of chart.targets) {
        if (entry.target.kind === "xyPoint" && entry.target.seriesIndex === ser.index) {
          points.push({
            pointIndex: entry.target.pointIndex,
            ...(entry.label !== undefined ? { label: entry.label } : {}),
          });
        }
      }
      if (typeof sel.point === "number") {
        const found = points.find((p) => p.pointIndex === sel.point);
        if (found === undefined) {
          return {
            ok: false,
            code: "UNKNOWN_TARGET",
            message: `xyPoint index ${sel.point} out of bounds in series ${ser.index} of chart "${id}"`,
          };
        }
        return makeOk({ kind: "xyPoint", seriesIndex: ser.index, pointIndex: found.pointIndex });
      }
      const matched = points.filter((p) => p.label === sel.point);
      if (matched.length === 0) {
        return {
          ok: false,
          code: "UNKNOWN_TARGET",
          message: `unknown xyPoint ${JSON.stringify(sel.point)} in series ${ser.index} of chart "${id}"`,
        };
      }
      if (matched.length > 1) {
        return {
          ok: false,
          code: "AMBIGUOUS_TARGET",
          message: `ambiguous xyPoint ${JSON.stringify(sel.point)} in series ${ser.index} of chart "${id}" matches point indices [${matched.map((p) => p.pointIndex).join(", ")}]`,
        };
      }
      const only = matched[0];
      if (only === undefined) {
        return {
          ok: false,
          code: "UNKNOWN_TARGET",
          message: `unknown xyPoint ${JSON.stringify(sel.point)} in series ${ser.index} of chart "${id}"`,
        };
      }
      return makeOk({ kind: "xyPoint", seriesIndex: ser.index, pointIndex: only.pointIndex });
    }
    case "slice": {
      if (!POLAR_PRESETS.has(chart.preset)) {
        return {
          ok: false,
          code: "UNKNOWN_TARGET",
          message: `slice target is not valid for chart "${id}" (preset "${chart.preset}")`,
        };
      }
      const slice = resolveIndexOrName(chart.categories, sel.slice, "slice", id);
      if (!slice.ok) {
        return slice;
      }
      return makeOk({ kind: "slice", sliceIndex: slice.index });
    }
    case "donutCenter": {
      if (chart.preset !== "donut") {
        return {
          ok: false,
          code: "UNKNOWN_TARGET",
          message: `donutCenter target is not valid for chart "${id}" (preset "${chart.preset}")`,
        };
      }
      const hasCenter = chart.targets.some((e) => e.target.kind === "donutCenter");
      if (!hasCenter) {
        return {
          ok: false,
          code: "UNKNOWN_TARGET",
          message: `donut chart "${id}" has no centerValue or centerLabel`,
        };
      }
      return makeOk({ kind: "donutCenter" });
    }
    case "tile": {
      if (chart.preset === "treemap") {
        if (sel.group !== undefined) {
          return {
            ok: false,
            code: "UNKNOWN_TARGET",
            message: `tile target on ungrouped treemap "${id}" must not specify group`,
          };
        }
        const item = resolveIndexOrName(chart.categories, sel.item, "tile", id);
        if (!item.ok) {
          return item;
        }
        return makeOk({ kind: "tile", itemIndex: item.index });
      }
      if (chart.preset === "groupedTreemap") {
        if (sel.group !== undefined) {
          const grp = resolveIndexOrName(chart.series, sel.group, "treemapGroup", id);
          if (!grp.ok) {
            return grp;
          }
          const groupTiles: { readonly itemIndex: number; readonly label?: string }[] = [];
          for (const entry of chart.targets) {
            if (entry.target.kind === "tile" && entry.target.groupIndex === grp.index) {
              groupTiles.push({
                itemIndex: entry.target.itemIndex,
                ...(entry.label !== undefined ? { label: entry.label } : {}),
              });
            }
          }
          if (typeof sel.item === "number") {
            const found = groupTiles.find((t) => t.itemIndex === sel.item);
            if (found === undefined) {
              return {
                ok: false,
                code: "UNKNOWN_TARGET",
                message: `tile index ${sel.item} out of bounds in group ${grp.index} of groupedTreemap "${id}"`,
              };
            }
            return makeOk({ kind: "tile", groupIndex: grp.index, itemIndex: found.itemIndex });
          }
          const matched = groupTiles.filter((t) => t.label === sel.item);
          if (matched.length === 0) {
            return {
              ok: false,
              code: "UNKNOWN_TARGET",
              message: `unknown tile ${JSON.stringify(sel.item)} in group ${grp.index} of groupedTreemap "${id}"`,
            };
          }
          if (matched.length > 1) {
            return {
              ok: false,
              code: "AMBIGUOUS_TARGET",
              message: `ambiguous tile ${JSON.stringify(sel.item)} in group ${grp.index} of groupedTreemap "${id}" matches indices [${matched.map((t) => t.itemIndex).join(", ")}]`,
            };
          }
          const only = matched[0];
          if (only === undefined) {
            return {
              ok: false,
              code: "UNKNOWN_TARGET",
              message: `unknown tile ${JSON.stringify(sel.item)} in group ${grp.index} of groupedTreemap "${id}"`,
            };
          }
          return makeOk({ kind: "tile", groupIndex: grp.index, itemIndex: only.itemIndex });
        }

        // group omitted on groupedTreemap: numeric item is rejected, unique string item allowed
        if (typeof sel.item === "number") {
          return {
            ok: false,
            code: "UNKNOWN_TARGET",
            message: `numeric tile index ${sel.item} on groupedTreemap "${id}" requires explicit group`,
          };
        }
        const matched: { readonly groupIndex: number; readonly itemIndex: number }[] = [];
        for (const entry of chart.targets) {
          if (
            entry.target.kind === "tile" &&
            entry.target.groupIndex !== undefined &&
            entry.label === sel.item
          ) {
            matched.push({
              groupIndex: entry.target.groupIndex,
              itemIndex: entry.target.itemIndex,
            });
          }
        }
        if (matched.length === 0) {
          return {
            ok: false,
            code: "UNKNOWN_TARGET",
            message: `unknown tile ${JSON.stringify(sel.item)} on groupedTreemap "${id}"`,
          };
        }
        if (matched.length > 1) {
          const candidates = matched
            .map((m) => `group=${m.groupIndex},item=${m.itemIndex}`)
            .join("; ");
          return {
            ok: false,
            code: "AMBIGUOUS_TARGET",
            message: `ambiguous tile ${JSON.stringify(sel.item)} on groupedTreemap "${id}" matches [${candidates}]`,
          };
        }
        const only = matched[0];
        if (only === undefined) {
          return {
            ok: false,
            code: "UNKNOWN_TARGET",
            message: `unknown tile ${JSON.stringify(sel.item)} on groupedTreemap "${id}"`,
          };
        }
        return makeOk({ kind: "tile", groupIndex: only.groupIndex, itemIndex: only.itemIndex });
      }
      return {
        ok: false,
        code: "UNKNOWN_TARGET",
        message: `tile target is not valid for chart "${id}" (preset "${chart.preset}")`,
      };
    }
    case "treemapGroup": {
      if (chart.preset !== "groupedTreemap") {
        return {
          ok: false,
          code: "UNKNOWN_TARGET",
          message: `treemapGroup target is not valid for chart "${id}" (preset "${chart.preset}")`,
        };
      }
      const grp = resolveIndexOrName(chart.series, sel.group, "treemapGroup", id);
      if (!grp.ok) {
        return grp;
      }
      return makeOk({ kind: "treemapGroup", groupIndex: grp.index });
    }
    case "sankeyStage": {
      if (chart.preset !== "sankey") {
        return {
          ok: false,
          code: "UNKNOWN_TARGET",
          message: `sankeyStage target is not valid for chart "${id}" (preset "${chart.preset}")`,
        };
      }
      const stages = chart.sankeyStages ?? [];
      if (typeof sel.stage === "number") {
        const found = stages.find((s) => s.stageIndex === sel.stage);
        if (found === undefined) {
          return {
            ok: false,
            code: "UNKNOWN_TARGET",
            message: `sankeyStage index ${sel.stage} out of bounds on "${id}" (${stages.length} stages)`,
          };
        }
        return makeOk({ kind: "sankeyStage", stageIndex: found.stageIndex });
      }
      const matched = stages.filter((s) => s.label === sel.stage);
      if (matched.length === 0) {
        return {
          ok: false,
          code: "UNKNOWN_TARGET",
          message: `unknown sankeyStage ${JSON.stringify(sel.stage)} on "${id}"`,
        };
      }
      if (matched.length > 1) {
        return {
          ok: false,
          code: "AMBIGUOUS_TARGET",
          message: `ambiguous sankeyStage ${JSON.stringify(sel.stage)} on "${id}" matches stages [${matched.map((s) => s.stageIndex).join(", ")}]`,
        };
      }
      const only = matched[0];
      if (only === undefined) {
        return {
          ok: false,
          code: "UNKNOWN_TARGET",
          message: `unknown sankeyStage ${JSON.stringify(sel.stage)} on "${id}"`,
        };
      }
      return makeOk({ kind: "sankeyStage", stageIndex: only.stageIndex });
    }
    case "sankeyNode": {
      if (chart.preset !== "sankey") {
        return {
          ok: false,
          code: "UNKNOWN_TARGET",
          message: `sankeyNode target is not valid for chart "${id}" (preset "${chart.preset}")`,
        };
      }
      const nodes: { readonly nodeId: string; readonly label?: string }[] = [];
      for (const entry of chart.targets) {
        if (entry.target.kind === "sankeyNode") {
          nodes.push({
            nodeId: entry.target.nodeId,
            ...(entry.label !== undefined ? { label: entry.label } : {}),
          });
        }
      }
      const nodeSel = sel.node;
      if (nodeSel.by === "id") {
        const found = nodes.find((n) => n.nodeId === nodeSel.nodeId);
        if (found === undefined) {
          return {
            ok: false,
            code: "UNKNOWN_TARGET",
            message: `unknown sankeyNode id ${JSON.stringify(nodeSel.nodeId)} on "${id}"`,
          };
        }
        return makeOk({ kind: "sankeyNode", nodeId: found.nodeId });
      }
      const matched = nodes.filter((n) => n.label === nodeSel.label);
      if (matched.length === 0) {
        return {
          ok: false,
          code: "UNKNOWN_TARGET",
          message: `unknown sankeyNode label ${JSON.stringify(nodeSel.label)} on "${id}"`,
        };
      }
      if (matched.length > 1) {
        return {
          ok: false,
          code: "AMBIGUOUS_TARGET",
          message: `ambiguous sankeyNode label ${JSON.stringify(nodeSel.label)} on "${id}" matches nodeIds [${matched.map((n) => JSON.stringify(n.nodeId)).join(", ")}]`,
        };
      }
      const only = matched[0];
      if (only === undefined) {
        return {
          ok: false,
          code: "UNKNOWN_TARGET",
          message: `unknown sankeyNode label ${JSON.stringify(nodeSel.label)} on "${id}"`,
        };
      }
      return makeOk({ kind: "sankeyNode", nodeId: only.nodeId });
    }
    case "sankeyLink": {
      if (chart.preset !== "sankey") {
        return {
          ok: false,
          code: "UNKNOWN_TARGET",
          message: `sankeyLink target is not valid for chart "${id}" (preset "${chart.preset}")`,
        };
      }
      const matched = chart.targets.filter(
        (entry) =>
          entry.target.kind === "sankeyLink" &&
          entry.target.sourceId === sel.sourceId &&
          entry.target.targetId === sel.targetId,
      );
      if (matched.length === 0) {
        return {
          ok: false,
          code: "UNKNOWN_TARGET",
          message: `unknown sankeyLink ${JSON.stringify(sel.sourceId)} -> ${JSON.stringify(sel.targetId)} on "${id}"`,
        };
      }
      if (matched.length > 1) {
        return {
          ok: false,
          code: "AMBIGUOUS_TARGET",
          message: `ambiguous sankeyLink ${JSON.stringify(sel.sourceId)} -> ${JSON.stringify(sel.targetId)} on "${id}"`,
        };
      }
      return makeOk({ kind: "sankeyLink", sourceId: sel.sourceId, targetId: sel.targetId });
    }
    case "mark": {
      const mSel = sel.mark;
      switch (mSel.by) {
        case "markIndex": {
          const found = chart.marks.find((m) => m.markIndex === mSel.markIndex);
          if (found === undefined) {
            return {
              ok: false,
              code: "UNKNOWN_TARGET",
              message: `markIndex ${mSel.markIndex} out of bounds on chart "${id}" (${chart.marks.length} marks)`,
            };
          }
          return makeOk({ kind: "mark", markIndex: found.markIndex }, found.kind);
        }
        case "kindIndex": {
          const byKind = chart.marks.filter((m) => m.kind === mSel.kind);
          const found = byKind[mSel.index];
          if (found === undefined) {
            return {
              ok: false,
              code: "UNKNOWN_TARGET",
              message: `mark (${mSel.kind}[${mSel.index}]) out of bounds on chart "${id}" (${byKind.length} of kind "${mSel.kind}")`,
            };
          }
          return makeOk({ kind: "mark", markIndex: found.markIndex }, found.kind);
        }
        case "kind": {
          const byKind = chart.marks.filter((m) => m.kind === mSel.kind);
          if (byKind.length === 0) {
            return {
              ok: false,
              code: "UNKNOWN_TARGET",
              message: `no mark of kind "${mSel.kind}" found on chart "${id}"`,
            };
          }
          if (byKind.length > 1) {
            return {
              ok: false,
              code: "AMBIGUOUS_TARGET",
              message: `ambiguous mark kind "${mSel.kind}" on chart "${id}" matches markIndices [${byKind.map((m) => m.markIndex).join(", ")}]`,
            };
          }
          const only = byKind[0];
          if (only === undefined) {
            return {
              ok: false,
              code: "UNKNOWN_TARGET",
              message: `no mark of kind "${mSel.kind}" found on chart "${id}"`,
            };
          }
          return makeOk({ kind: "mark", markIndex: only.markIndex }, only.kind);
        }
        case "label": {
          const matched = chart.marks.filter(
            (m) => m.label === mSel.label && (mSel.kind === undefined || m.kind === mSel.kind),
          );
          if (matched.length === 0) {
            return {
              ok: false,
              code: "UNKNOWN_TARGET",
              message: `unknown mark label ${JSON.stringify(mSel.label)} on chart "${id}"`,
            };
          }
          if (matched.length > 1) {
            const candidates = matched.map((m) => `${m.kind}#${m.markIndex}`).join(", ");
            return {
              ok: false,
              code: "AMBIGUOUS_TARGET",
              message: `ambiguous mark label ${JSON.stringify(mSel.label)} on chart "${id}" matches [${candidates}]`,
            };
          }
          const only = matched[0];
          if (only === undefined) {
            return {
              ok: false,
              code: "UNKNOWN_TARGET",
              message: `unknown mark label ${JSON.stringify(mSel.label)} on chart "${id}"`,
            };
          }
          return makeOk({ kind: "mark", markIndex: only.markIndex }, only.kind);
        }
        default:
          return assertExhaustive(mSel, "ChartMarkSelector");
      }
    }
    default:
      return assertExhaustive(sel, "ChartTargetSelector");
  }
}

type ConnectorResolution =
  | { readonly ok: true; readonly connector: DiagramConnectorTargetInfo }
  | TargetResolutionFailure;

function resolveDiagramConnector(
  diagram: DiagramTargets,
  selector: DiagramConnectorSelector,
  ownerId: string,
): ConnectorResolution {
  switch (selector.by) {
    case "index": {
      const found = diagram.connectors.find((c) => c.index === selector.index);
      if (found === undefined) {
        return {
          ok: false,
          code: "UNKNOWN_TARGET",
          message: `diagram connector index ${selector.index} out of bounds on "${ownerId}" (${diagram.connectors.length} connectors)`,
        };
      }
      return { ok: true, connector: found };
    }
    case "edge": {
      const matched = diagram.connectors.filter(
        (c) =>
          c.kind === "edge" &&
          c.fromAnchor === selector.fromAnchor &&
          c.toAnchor === selector.toAnchor,
      );
      if (matched.length === 0) {
        return {
          ok: false,
          code: "UNKNOWN_TARGET",
          message: `unknown edge connector (${selector.fromAnchor} -> ${selector.toAnchor}) on diagram "${ownerId}"`,
        };
      }
      if (matched.length > 1) {
        return {
          ok: false,
          code: "AMBIGUOUS_TARGET",
          message: `ambiguous edge connector (${selector.fromAnchor} -> ${selector.toAnchor}) on diagram "${ownerId}" matches indices [${matched.map((c) => c.index).join(", ")}]`,
        };
      }
      const only = matched[0];
      if (only === undefined) {
        return {
          ok: false,
          code: "UNKNOWN_TARGET",
          message: `unknown edge connector (${selector.fromAnchor} -> ${selector.toAnchor}) on diagram "${ownerId}"`,
        };
      }
      return { ok: true, connector: only };
    }
    case "bus": {
      const matched = diagram.connectors.filter(
        (c) => c.kind === "bus" && c.fromAnchor === selector.fromAnchor,
      );
      if (matched.length === 0) {
        return {
          ok: false,
          code: "UNKNOWN_TARGET",
          message: `unknown bus connector (${selector.fromAnchor}) on diagram "${ownerId}"`,
        };
      }
      if (matched.length > 1) {
        return {
          ok: false,
          code: "AMBIGUOUS_TARGET",
          message: `ambiguous bus connector (${selector.fromAnchor}) on diagram "${ownerId}" matches indices [${matched.map((c) => c.index).join(", ")}]`,
        };
      }
      const only = matched[0];
      if (only === undefined) {
        return {
          ok: false,
          code: "UNKNOWN_TARGET",
          message: `unknown bus connector (${selector.fromAnchor}) on diagram "${ownerId}"`,
        };
      }
      return { ok: true, connector: only };
    }
    default:
      return assertExhaustive(selector, "DiagramConnectorSelector");
  }
}

export function resolveTargetSelector(
  selector: TargetSelector,
  nodeById: ReadonlyMap<string, NodeTargetInfo>,
): TargetResolution {
  const ownerNode = nodeById.get(selector.id);
  if (ownerNode === undefined) {
    return {
      ok: false,
      code: "UNKNOWN_TARGET",
      message: `unknown target node id ${JSON.stringify(selector.id)}`,
    };
  }

  switch (selector.type) {
    case "node":
      return {
        ok: true,
        frameTarget: { type: "node", id: ownerNode.id },
        ownerNode,
        selectorType: "node",
      };
    case "chartRole": {
      if (ownerNode.kind !== "chart" || ownerNode.detail?.type !== "chart") {
        return {
          ok: false,
          code: "UNKNOWN_TARGET",
          message: `chartRole target "${ownerNode.id}" references a "${ownerNode.kind}" node, expected "chart"`,
        };
      }
      return {
        ok: true,
        frameTarget: { type: "chartRole", id: ownerNode.id, role: selector.role },
        ownerNode,
        selectorType: "chartRole",
      };
    }
    case "chart": {
      if (ownerNode.kind !== "chart" || ownerNode.detail?.type !== "chart") {
        return {
          ok: false,
          code: "UNKNOWN_TARGET",
          message: `chart target "${ownerNode.id}" references a "${ownerNode.kind}" node, expected "chart"`,
        };
      }
      return resolveChartSelector(ownerNode, ownerNode.detail, selector.target, selector.part);
    }
    case "tableHeaderRow": {
      if (ownerNode.kind !== "table" || ownerNode.detail?.type !== "table") {
        return {
          ok: false,
          code: "UNKNOWN_TARGET",
          message: `tableHeaderRow target "${ownerNode.id}" references a "${ownerNode.kind}" node, expected "table"`,
        };
      }
      const row = resolveIndexOrName(
        ownerNode.detail.headerRows.map((r) => r.firstCellText),
        selector.row,
        "tableHeaderRow",
        ownerNode.id,
      );
      if (!row.ok) {
        return row;
      }
      return {
        ok: true,
        frameTarget: { type: "tableHeaderRow", id: ownerNode.id, index: row.index },
        ownerNode,
        selectorType: "tableHeaderRow",
      };
    }
    case "tableBodyRow": {
      if (ownerNode.kind !== "table" || ownerNode.detail?.type !== "table") {
        return {
          ok: false,
          code: "UNKNOWN_TARGET",
          message: `tableBodyRow target "${ownerNode.id}" references a "${ownerNode.kind}" node, expected "table"`,
        };
      }
      const row = resolveIndexOrName(
        ownerNode.detail.bodyRows.map((r) => r.firstCellText),
        selector.row,
        "tableBodyRow",
        ownerNode.id,
      );
      if (!row.ok) {
        return row;
      }
      return {
        ok: true,
        frameTarget: { type: "tableBodyRow", id: ownerNode.id, index: row.index },
        ownerNode,
        selectorType: "tableBodyRow",
      };
    }
    case "tableColumn": {
      if (ownerNode.kind !== "table" || ownerNode.detail?.type !== "table") {
        return {
          ok: false,
          code: "UNKNOWN_TARGET",
          message: `tableColumn target "${ownerNode.id}" references a "${ownerNode.kind}" node, expected "table"`,
        };
      }
      const col = resolveIndexOrName(
        ownerNode.detail.columns.map((c) => c.headerText),
        selector.column,
        "tableColumn",
        ownerNode.id,
      );
      if (!col.ok) {
        return col;
      }
      return {
        ok: true,
        frameTarget: { type: "tableColumn", id: ownerNode.id, index: col.index },
        ownerNode,
        selectorType: "tableColumn",
      };
    }
    case "listItem": {
      if (ownerNode.kind !== "list" || ownerNode.detail?.type !== "list") {
        return {
          ok: false,
          code: "UNKNOWN_TARGET",
          message: `listItem target "${ownerNode.id}" references a "${ownerNode.kind}" node, expected "list"`,
        };
      }
      const item = resolveIndexOrName(
        ownerNode.detail.items.map((it) => it.text),
        selector.item,
        "listItem",
        ownerNode.id,
      );
      if (!item.ok) {
        return item;
      }
      return {
        ok: true,
        frameTarget: { type: "listItem", id: ownerNode.id, index: item.index },
        ownerNode,
        selectorType: "listItem",
      };
    }
    case "diagramConnector": {
      if (ownerNode.kind !== "diagram" || ownerNode.detail?.type !== "diagram") {
        return {
          ok: false,
          code: "UNKNOWN_TARGET",
          message: `diagramConnector target "${ownerNode.id}" references a "${ownerNode.kind}" node, expected "diagram"`,
        };
      }
      const conn = resolveDiagramConnector(ownerNode.detail, selector.connector, ownerNode.id);
      if (!conn.ok) {
        return conn;
      }
      return {
        ok: true,
        frameTarget: { type: "diagramConnector", id: ownerNode.id, index: conn.connector.index },
        ownerNode,
        selectorType: "diagramConnector",
        diagramConnector: conn.connector,
      };
    }
    case "diagramBusBranch": {
      if (ownerNode.kind !== "diagram" || ownerNode.detail?.type !== "diagram") {
        return {
          ok: false,
          code: "UNKNOWN_TARGET",
          message: `diagramBusBranch target "${ownerNode.id}" references a "${ownerNode.kind}" node, expected "diagram"`,
        };
      }
      const conn = resolveDiagramConnector(ownerNode.detail, selector.connector, ownerNode.id);
      if (!conn.ok) {
        return conn;
      }
      if (conn.connector.kind !== "bus") {
        return {
          ok: false,
          code: "UNKNOWN_TARGET",
          message: `diagramBusBranch connector ${conn.connector.index} on "${ownerNode.id}" is an "edge", expected "bus"`,
        };
      }
      const branch = resolveIndexOrName(
        conn.connector.branches.map((b) => b.toAnchor),
        selector.branch,
        "bus branch",
        ownerNode.id,
      );
      if (!branch.ok) {
        return branch;
      }
      return {
        ok: true,
        frameTarget: {
          type: "diagramBusBranch",
          id: ownerNode.id,
          connectorIndex: conn.connector.index,
          branchIndex: branch.index,
        },
        ownerNode,
        selectorType: "diagramBusBranch",
        diagramConnector: conn.connector,
        diagramBranchIndex: branch.index,
      };
    }
    case "diagramConnectorLabel": {
      if (ownerNode.kind !== "diagram" || ownerNode.detail?.type !== "diagram") {
        return {
          ok: false,
          code: "UNKNOWN_TARGET",
          message: `diagramConnectorLabel target "${ownerNode.id}" references a "${ownerNode.kind}" node, expected "diagram"`,
        };
      }
      const conn = resolveDiagramConnector(ownerNode.detail, selector.connector, ownerNode.id);
      if (!conn.ok) {
        return conn;
      }
      let labels: readonly DiagramConnectorLabelTargetInfo[];
      let branchIndex: number | undefined;
      if (selector.branch !== undefined) {
        if (conn.connector.kind !== "bus") {
          return {
            ok: false,
            code: "UNKNOWN_TARGET",
            message: `diagramConnectorLabel branch is invalid on edge connector ${conn.connector.index} of diagram "${ownerNode.id}"`,
          };
        }
        const branchRes = resolveIndexOrName(
          conn.connector.branches.map((b) => b.toAnchor),
          selector.branch,
          "bus branch",
          ownerNode.id,
        );
        if (!branchRes.ok) {
          return branchRes;
        }
        const branchObj = conn.connector.branches[branchRes.index];
        if (branchObj === undefined) {
          return {
            ok: false,
            code: "UNKNOWN_TARGET",
            message: `bus branch ${branchRes.index} missing on diagram "${ownerNode.id}"`,
          };
        }
        branchIndex = branchObj.index;
        labels = branchObj.labels;
      } else {
        labels = conn.connector.labels;
      }

      let labelInfo: DiagramConnectorLabelTargetInfo | undefined;
      const labelSel = selector.label;
      if (labelSel.by === "index") {
        labelInfo = labels.find((l) => l.index === labelSel.index);
        if (labelInfo === undefined) {
          return {
            ok: false,
            code: "UNKNOWN_TARGET",
            message: `diagram connector label index ${labelSel.index} out of bounds on "${ownerNode.id}"`,
          };
        }
      } else {
        const matched = labels.filter((l) => l.elementId === labelSel.elementId);
        if (matched.length === 0) {
          return {
            ok: false,
            code: "UNKNOWN_TARGET",
            message: `unknown diagram connector label elementId ${JSON.stringify(labelSel.elementId)} on "${ownerNode.id}"`,
          };
        }
        labelInfo = matched[0];
      }

      if (labelInfo === undefined) {
        return {
          ok: false,
          code: "UNKNOWN_TARGET",
          message: `unknown diagram connector label on "${ownerNode.id}"`,
        };
      }

      // Canonical alias normalization: when elementId is present, normalize to `{ type: "node", id }`.
      if (labelInfo.elementId !== undefined) {
        const aliasNode = nodeById.get(labelInfo.elementId);
        return {
          ok: true,
          frameTarget: { type: "node", id: labelInfo.elementId },
          ownerNode,
          ...(aliasNode !== undefined ? { aliasNode } : {}),
          selectorType: "diagramConnectorLabel",
          diagramConnector: conn.connector,
          ...(branchIndex !== undefined ? { diagramBranchIndex: branchIndex } : {}),
        };
      }

      return {
        ok: true,
        frameTarget:
          branchIndex !== undefined
            ? {
                type: "diagramConnectorLabel",
                id: ownerNode.id,
                connectorIndex: conn.connector.index,
                branchIndex,
                labelIndex: labelInfo.index,
              }
            : {
                type: "diagramConnectorLabel",
                id: ownerNode.id,
                connectorIndex: conn.connector.index,
                labelIndex: labelInfo.index,
              },
        ownerNode,
        selectorType: "diagramConnectorLabel",
        diagramConnector: conn.connector,
        ...(branchIndex !== undefined ? { diagramBranchIndex: branchIndex } : {}),
      };
    }
    default:
      return assertExhaustive(selector, "TargetSelector");
  }
}

// ---------------------------------------------------------------------------
// Action-target compatibility validation & entrance expansion
// ---------------------------------------------------------------------------

function makeLabelFrameTarget(
  diagramId: string,
  connectorIndex: number,
  branchIndex: number | undefined,
  label: DiagramConnectorLabelTargetInfo,
): FrameTarget {
  if (label.elementId !== undefined) {
    return { type: "node", id: label.elementId };
  }
  return branchIndex !== undefined
    ? {
        type: "diagramConnectorLabel",
        id: diagramId,
        connectorIndex,
        branchIndex,
        labelIndex: label.index,
      }
    : {
        type: "diagramConnectorLabel",
        id: diagramId,
        connectorIndex,
        labelIndex: label.index,
      };
}

function collectListSubtreeIndices(list: ListTargets, startIndex: number): readonly number[] {
  const root = list.items[startIndex];
  if (root === undefined) {
    return [];
  }
  const indices: number[] = [root.index];
  for (let i = startIndex + 1; i < list.items.length; i += 1) {
    const item = list.items[i];
    if (item === undefined || item.depth <= root.depth) {
      break;
    }
    indices.push(item.index);
  }
  return indices;
}

interface ActionCompatibilityResult {
  readonly ok: true;
  readonly entranceItems: readonly EntranceOwnershipEntry[];
  readonly autoConnectorLabels: readonly {
    readonly frameTarget: FrameTarget;
    readonly targetKey: string;
    readonly labelElementId?: string;
    readonly staggerSlot: number;
  }[];
  readonly ownsStackedCategories: boolean;
}

interface ActionCompatibilityError {
  readonly ok: false;
  readonly message: string;
}

function checkAndExpandAction(
  action: ActionSpec,
  resolved: ResolvedTargetResult | undefined,
): ActionCompatibilityResult | ActionCompatibilityError {
  const emptyAuto: readonly {
    readonly frameTarget: FrameTarget;
    readonly targetKey: string;
    readonly labelElementId?: string;
    readonly staggerSlot: number;
  }[] = [];

  if (action.effect === "emphasisBox") {
    const hasTarget = action.target !== undefined;
    const hasRect = action.rect !== undefined;
    if (hasTarget === hasRect) {
      return {
        ok: false,
        message: "emphasisBox requires exactly one of `target` or `rect`",
      };
    }
    if (action.rect !== undefined) {
      const r = action.rect;
      if (
        !Number.isFinite(r.x) ||
        !Number.isFinite(r.y) ||
        !Number.isFinite(r.width) ||
        !Number.isFinite(r.height) ||
        Math.fround(r.width) <= 0 ||
        Math.fround(r.height) <= 0
      ) {
        return {
          ok: false,
          message: `emphasisBox rect (${r.x}, ${r.y}, ${r.width}x${r.height}) must be finite with positive f32 width and height`,
        };
      }
    }
    return {
      ok: true,
      entranceItems: [],
      autoConnectorLabels: emptyAuto,
      ownsStackedCategories: false,
    };
  }

  if (resolved === undefined) {
    return {
      ok: false,
      message: `missing target for ${action.effect}`,
    };
  }

  const ft = resolved.frameTarget;
  const owner = resolved.ownerNode;
  const singleEntrance = (): ActionCompatibilityResult => ({
    ok: true,
    entranceItems: [
      {
        frameTarget: ft,
        targetKey: frameTargetKey(ft),
        ownerNodeId: owner.id,
        staggerSlot: 0,
      },
    ],
    autoConnectorLabels: emptyAuto,
    ownsStackedCategories: false,
  });

  switch (action.effect) {
    case "reveal":
    case "popIn":
    case "wipe":
      return singleEntrance();

    case "pulse":
      return {
        ok: true,
        entranceItems: [],
        autoConnectorLabels: emptyAuto,
        ownsStackedCategories: false,
      };

    case "typewriter": {
      if (resolved.selectorType === "node" && owner.kind === "text") {
        return singleEntrance();
      }
      if (resolved.selectorType === "listItem") {
        return singleEntrance();
      }
      if (
        resolved.selectorType === "diagramConnectorLabel" &&
        resolved.aliasNode !== undefined &&
        resolved.aliasNode.kind === "text"
      ) {
        return singleEntrance();
      }
      return {
        ok: false,
        message: `typewriter requires a "text" node, listItem, or diagramConnectorLabel whose elementId resolves to "text"`,
      };
    }

    case "growBars": {
      if (owner.kind !== "chart" || owner.detail?.type !== "chart") {
        return {
          ok: false,
          message: `growBars requires a bar chart node or bar sub-target (got "${owner.kind}")`,
        };
      }
      const chart = owner.detail;
      if (!ALL_GROW_BAR_PRESETS.has(chart.preset)) {
        return {
          ok: false,
          message: `growBars does not support chart preset "${chart.preset}"`,
        };
      }
      if (ft.type === "node") {
        const order = action.order ?? "category";
        const items: EntranceOwnershipEntry[] = [];
        if (SINGLE_BAR_PRESETS.has(chart.preset)) {
          if (chart.categories.length === 0) {
            return { ok: false, message: `growBars chart "${owner.id}" has no categories` };
          }
          for (let c = 0; c < chart.categories.length; c += 1) {
            const target: FrameTarget = {
              type: "chart",
              id: owner.id,
              target: { kind: "bar", categoryIndex: c },
            };
            items.push({
              frameTarget: target,
              targetKey: frameTargetKey(target),
              ownerNodeId: owner.id,
              staggerSlot: c,
            });
          }
          return {
            ok: true,
            entranceItems: items,
            autoConnectorLabels: emptyAuto,
            ownsStackedCategories: false,
          };
        }
        if (GROUPED_BAR_PRESETS.has(chart.preset)) {
          if (chart.categories.length === 0 || chart.series.length === 0) {
            return {
              ok: false,
              message: `growBars grouped chart "${owner.id}" has no categories or series`,
            };
          }
          if (order === "series") {
            for (let s = 0; s < chart.series.length; s += 1) {
              const target: FrameTarget = {
                type: "chart",
                id: owner.id,
                target: { kind: "series", seriesIndex: s },
              };
              items.push({
                frameTarget: target,
                targetKey: frameTargetKey(target),
                ownerNodeId: owner.id,
                staggerSlot: s,
              });
            }
          } else {
            for (let c = 0; c < chart.categories.length; c += 1) {
              for (let s = 0; s < chart.series.length; s += 1) {
                const target: FrameTarget = {
                  type: "chart",
                  id: owner.id,
                  target: { kind: "groupedBar", categoryIndex: c, seriesIndex: s },
                };
                items.push({
                  frameTarget: target,
                  targetKey: frameTargetKey(target),
                  ownerNodeId: owner.id,
                  staggerSlot: c,
                });
              }
            }
          }
          return {
            ok: true,
            entranceItems: items,
            autoConnectorLabels: emptyAuto,
            ownsStackedCategories: false,
          };
        }
        // Stacked bar presets
        if (chart.categories.length === 0 || chart.series.length === 0) {
          return {
            ok: false,
            message: `growBars stacked chart "${owner.id}" has no categories or series`,
          };
        }
        if (order === "series") {
          for (let s = 0; s < chart.series.length; s += 1) {
            const target: FrameTarget = {
              type: "chart",
              id: owner.id,
              target: { kind: "series", seriesIndex: s },
            };
            items.push({
              frameTarget: target,
              targetKey: frameTargetKey(target),
              ownerNodeId: owner.id,
              staggerSlot: s,
            });
          }
          return {
            ok: true,
            entranceItems: items,
            autoConnectorLabels: emptyAuto,
            ownsStackedCategories: true,
          };
        }
        for (let c = 0; c < chart.categories.length; c += 1) {
          const target: FrameTarget = {
            type: "chart",
            id: owner.id,
            target: { kind: "stackCategory", categoryIndex: c },
          };
          items.push({
            frameTarget: target,
            targetKey: frameTargetKey(target),
            ownerNodeId: owner.id,
            staggerSlot: c,
          });
        }
        return {
          ok: true,
          entranceItems: items,
          autoConnectorLabels: emptyAuto,
          ownsStackedCategories: false,
        };
      }
      if (ft.type === "chart") {
        if (ft.part !== undefined) {
          return {
            ok: false,
            message: `growBars requires chart target without explicit part (got "${ft.part}")`,
          };
        }
        const k = ft.target.kind;
        if (
          k === "bar" ||
          k === "groupedBar" ||
          k === "stackedSegment" ||
          k === "stackCategory" ||
          (k === "series" && GROUPED_OR_STACKED_BAR_PRESETS.has(chart.preset))
        ) {
          return singleEntrance();
        }
      }
      return {
        ok: false,
        message: `growBars does not support target "${describeTargetSelector(action.target)}"`,
      };
    }

    case "stepBridge": {
      if (
        owner.kind !== "chart" ||
        owner.detail?.type !== "chart" ||
        owner.detail.preset !== "varianceBridge"
      ) {
        return {
          ok: false,
          message: `stepBridge requires a "varianceBridge" chart node or bridgeStep target`,
        };
      }
      const chart = owner.detail;
      if (ft.type === "node") {
        if (chart.categories.length === 0) {
          return { ok: false, message: `stepBridge chart "${owner.id}" has no bridge steps` };
        }
        const items: EntranceOwnershipEntry[] = [];
        for (let i = 0; i < chart.categories.length; i += 1) {
          const target: FrameTarget = {
            type: "chart",
            id: owner.id,
            target: { kind: "bridgeStep", stepIndex: i },
          };
          items.push({
            frameTarget: target,
            targetKey: frameTargetKey(target),
            ownerNodeId: owner.id,
            staggerSlot: i,
          });
        }
        return {
          ok: true,
          entranceItems: items,
          autoConnectorLabels: emptyAuto,
          ownsStackedCategories: false,
        };
      }
      if (ft.type === "chart" && ft.target.kind === "bridgeStep" && ft.part === undefined) {
        return singleEntrance();
      }
      return {
        ok: false,
        message: `stepBridge requires a varianceBridge chart node or bridgeStep target without explicit part`,
      };
    }

    case "drawLine": {
      if (ft.type === "node") {
        if (owner.kind === "rule") {
          return singleEntrance();
        }
        if (
          owner.kind === "chart" &&
          owner.detail?.type === "chart" &&
          owner.detail.preset === "multiScenarioLines"
        ) {
          if (owner.detail.series.length === 0) {
            return {
              ok: false,
              message: `drawLine chart "${owner.id}" has no series`,
            };
          }
          const items: EntranceOwnershipEntry[] = [];
          for (let s = 0; s < owner.detail.series.length; s += 1) {
            const target: FrameTarget = {
              type: "chart",
              id: owner.id,
              target: { kind: "series", seriesIndex: s },
            };
            items.push({
              frameTarget: target,
              targetKey: frameTargetKey(target),
              ownerNodeId: owner.id,
              staggerSlot: s,
            });
          }
          return {
            ok: true,
            entranceItems: items,
            autoConnectorLabels: emptyAuto,
            ownsStackedCategories: false,
          };
        }
        return {
          ok: false,
          message: `drawLine on a node requires "rule" or "multiScenarioLines" chart (got "${owner.kind}")`,
        };
      }
      if (ft.type === "chart" && owner.detail?.type === "chart") {
        if (
          ft.target.kind === "series" &&
          owner.detail.preset === "multiScenarioLines" &&
          (ft.part === undefined || ft.part === "stroke")
        ) {
          return singleEntrance();
        }
        if (ft.target.kind === "mark" && resolved.chartMarkKind !== undefined) {
          if (
            DRAW_LINE_STROKE_MARKS.has(resolved.chartMarkKind) &&
            (ft.part === undefined || ft.part === "stroke")
          ) {
            return singleEntrance();
          }
          if (
            resolved.chartMarkKind === "callout" &&
            (ft.part === undefined || ft.part === "leader")
          ) {
            return singleEntrance();
          }
        }
      }
      return {
        ok: false,
        message: `drawLine does not support target "${describeTargetSelector(action.target)}"`,
      };
    }

    case "drawConnector": {
      if (owner.kind !== "diagram" || owner.detail?.type !== "diagram") {
        return {
          ok: false,
          message: `drawConnector requires a diagram node, diagramConnector, or diagramBusBranch target (got "${owner.kind}")`,
        };
      }
      const diagram = owner.detail;
      const includeLabels = action.includeLabels ?? true;
      const autoLabels: {
        readonly frameTarget: FrameTarget;
        readonly targetKey: string;
        readonly labelElementId?: string;
        readonly staggerSlot: number;
      }[] = [];

      const pushLabels = (
        connIdx: number,
        branchIdx: number | undefined,
        labels: readonly DiagramConnectorLabelTargetInfo[],
        slot: number,
      ): void => {
        if (!includeLabels) {
          return;
        }
        for (const lbl of labels) {
          const lft = makeLabelFrameTarget(owner.id, connIdx, branchIdx, lbl);
          autoLabels.push({
            frameTarget: lft,
            targetKey: frameTargetKey(lft),
            ...(lbl.elementId !== undefined ? { labelElementId: lbl.elementId } : {}),
            staggerSlot: slot,
          });
        }
      };

      if (ft.type === "node") {
        if (diagram.connectors.length === 0) {
          return {
            ok: false,
            message: `drawConnector requires diagram "${owner.id}" to have at least 1 connector`,
          };
        }
        const items: EntranceOwnershipEntry[] = [];
        for (let i = 0; i < diagram.connectors.length; i += 1) {
          const conn = diagram.connectors[i];
          if (conn === undefined) {
            continue;
          }
          const target: FrameTarget = {
            type: "diagramConnector",
            id: owner.id,
            index: conn.index,
          };
          items.push({
            frameTarget: target,
            targetKey: frameTargetKey(target),
            ownerNodeId: owner.id,
            staggerSlot: i,
          });
          pushLabels(conn.index, undefined, conn.labels, i);
          if (conn.kind === "bus") {
            for (const br of conn.branches) {
              pushLabels(conn.index, br.index, br.labels, i);
            }
          }
        }
        return {
          ok: true,
          entranceItems: items,
          autoConnectorLabels: autoLabels,
          ownsStackedCategories: false,
        };
      }

      if (ft.type === "diagramConnector" && resolved.diagramConnector !== undefined) {
        const conn = resolved.diagramConnector;
        pushLabels(conn.index, undefined, conn.labels, 0);
        if (conn.kind === "bus") {
          for (const br of conn.branches) {
            pushLabels(conn.index, br.index, br.labels, 0);
          }
        }
        return {
          ok: true,
          entranceItems: [
            {
              frameTarget: ft,
              targetKey: frameTargetKey(ft),
              ownerNodeId: owner.id,
              staggerSlot: 0,
            },
          ],
          autoConnectorLabels: autoLabels,
          ownsStackedCategories: false,
        };
      }

      if (
        ft.type === "diagramBusBranch" &&
        resolved.diagramConnector !== undefined &&
        resolved.diagramConnector.kind === "bus"
      ) {
        const branch = resolved.diagramConnector.branches.find((b) => b.index === ft.branchIndex);
        if (branch !== undefined) {
          pushLabels(resolved.diagramConnector.index, branch.index, branch.labels, 0);
        }
        return {
          ok: true,
          entranceItems: [
            {
              frameTarget: ft,
              targetKey: frameTargetKey(ft),
              ownerNodeId: owner.id,
              staggerSlot: 0,
            },
          ],
          autoConnectorLabels: autoLabels,
          ownsStackedCategories: false,
        };
      }

      return {
        ok: false,
        message: `drawConnector does not support target "${describeTargetSelector(action.target)}"`,
      };
    }

    case "revealRows": {
      if (ft.type === "node") {
        if (owner.kind === "table" && owner.detail?.type === "table") {
          const tbl: TableTargets = owner.detail;
          const items: EntranceOwnershipEntry[] = [];
          let slot = 0;
          if (action.includeHeader === true) {
            for (const hr of tbl.headerRows) {
              const target: FrameTarget = {
                type: "tableHeaderRow",
                id: owner.id,
                index: hr.index,
              };
              items.push({
                frameTarget: target,
                targetKey: frameTargetKey(target),
                ownerNodeId: owner.id,
                staggerSlot: slot,
              });
              slot += 1;
            }
          }
          for (const br of tbl.bodyRows) {
            const target: FrameTarget = {
              type: "tableBodyRow",
              id: owner.id,
              index: br.index,
            };
            items.push({
              frameTarget: target,
              targetKey: frameTargetKey(target),
              ownerNodeId: owner.id,
              staggerSlot: slot,
            });
            slot += 1;
          }
          if (items.length === 0) {
            return {
              ok: false,
              message: `revealRows on table "${owner.id}" resolved to 0 target rows`,
            };
          }
          return {
            ok: true,
            entranceItems: items,
            autoConnectorLabels: emptyAuto,
            ownsStackedCategories: false,
          };
        }
        if (owner.kind === "list" && owner.detail?.type === "list") {
          const list = owner.detail;
          if (list.items.length === 0) {
            return {
              ok: false,
              message: `revealRows on list "${owner.id}" resolved to 0 items`,
            };
          }
          const items: EntranceOwnershipEntry[] = [];
          if (action.groupSubtrees === true) {
            const rootDepth = list.items[0]?.depth ?? 0;
            let slot = -1;
            for (const it of list.items) {
              if (it.depth <= rootDepth) {
                slot += 1;
              }
              const target: FrameTarget = {
                type: "listItem",
                id: owner.id,
                index: it.index,
              };
              items.push({
                frameTarget: target,
                targetKey: frameTargetKey(target),
                ownerNodeId: owner.id,
                staggerSlot: Math.max(0, slot),
              });
            }
          } else {
            for (let i = 0; i < list.items.length; i += 1) {
              const it = list.items[i];
              if (it === undefined) {
                continue;
              }
              const target: FrameTarget = {
                type: "listItem",
                id: owner.id,
                index: it.index,
              };
              items.push({
                frameTarget: target,
                targetKey: frameTargetKey(target),
                ownerNodeId: owner.id,
                staggerSlot: i,
              });
            }
          }
          return {
            ok: true,
            entranceItems: items,
            autoConnectorLabels: emptyAuto,
            ownsStackedCategories: false,
          };
        }
        return {
          ok: false,
          message: `revealRows on a node requires "table" or "list" (got "${owner.kind}")`,
        };
      }
      if (ft.type === "tableHeaderRow" || ft.type === "tableBodyRow") {
        return singleEntrance();
      }
      if (ft.type === "listItem") {
        if (action.groupSubtrees === true && owner.detail?.type === "list") {
          const indices = collectListSubtreeIndices(owner.detail, ft.index);
          const items: EntranceOwnershipEntry[] = indices.map((idx) => {
            const target: FrameTarget = { type: "listItem", id: owner.id, index: idx };
            return {
              frameTarget: target,
              targetKey: frameTargetKey(target),
              ownerNodeId: owner.id,
              staggerSlot: 0,
            };
          });
          return {
            ok: true,
            entranceItems: items,
            autoConnectorLabels: emptyAuto,
            ownsStackedCategories: false,
          };
        }
        return singleEntrance();
      }
      return {
        ok: false,
        message: `revealRows does not support target "${describeTargetSelector(action.target)}"`,
      };
    }

    case "highlight": {
      if (
        resolved.selectorType === "chart" ||
        resolved.selectorType === "tableHeaderRow" ||
        resolved.selectorType === "tableBodyRow" ||
        resolved.selectorType === "tableColumn" ||
        resolved.selectorType === "listItem" ||
        resolved.selectorType === "diagramConnector" ||
        resolved.selectorType === "diagramBusBranch"
      ) {
        return {
          ok: true,
          entranceItems: [],
          autoConnectorLabels: emptyAuto,
          ownsStackedCategories: false,
        };
      }
      return {
        ok: false,
        message: `highlight requires a chart sub-target, table row/column, listItem, diagramConnector, or diagramBusBranch (got "${resolved.selectorType}")`,
      };
    }

    case "focusRow": {
      if (
        resolved.selectorType === "tableBodyRow" ||
        resolved.selectorType === "tableHeaderRow" ||
        resolved.selectorType === "listItem"
      ) {
        return {
          ok: true,
          entranceItems: [],
          autoConnectorLabels: emptyAuto,
          ownsStackedCategories: false,
        };
      }
      return {
        ok: false,
        message: `focusRow requires a tableBodyRow, tableHeaderRow, or listItem target (got "${resolved.selectorType}")`,
      };
    }

    case "kenBurns": {
      if (resolved.selectorType === "node" && owner.kind === "image") {
        return {
          ok: true,
          entranceItems: [],
          autoConnectorLabels: emptyAuto,
          ownsStackedCategories: false,
        };
      }
      return {
        ok: false,
        message: `kenBurns requires an "image" node target (got "${resolved.selectorType}" on "${owner.kind}")`,
      };
    }
    default:
      return assertExhaustive(action, "ActionSpec");
  }
}

// ---------------------------------------------------------------------------
// Duplicate-entrance overlap lattice
// ---------------------------------------------------------------------------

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

  return false;
}

// ---------------------------------------------------------------------------
// Whole-storyboard resolution & validation
// ---------------------------------------------------------------------------

function attentionConflictKey(
  action: ActionSpec,
  resolved: ResolvedTargetResult | undefined,
): string | undefined {
  switch (action.effect) {
    case "highlight":
    case "focusRow": {
      if (resolved === undefined) {
        return undefined;
      }
      const key = frameTargetKey(resolved.frameTarget);
      // highlight and focusRow conflict on the same table row or list item within one beat
      if (
        resolved.frameTarget.type === "tableBodyRow" ||
        resolved.frameTarget.type === "tableHeaderRow" ||
        resolved.frameTarget.type === "listItem"
      ) {
        return `rowSpotlight:${key}`;
      }
      return `${action.effect}:${key}`;
    }
    case "pulse": {
      if (resolved === undefined) {
        return undefined;
      }
      return `pulse:${frameTargetKey(resolved.frameTarget)}`;
    }
    case "emphasisBox": {
      if (resolved !== undefined) {
        return `emphasisBox:target:${frameTargetKey(resolved.frameTarget)}`;
      }
      if (action.rect !== undefined) {
        const r = action.rect;
        return `emphasisBox:rect:${r.x},${r.y},${r.width},${r.height}`;
      }
      return undefined;
    }
    case "reveal":
    case "popIn":
    case "wipe":
    case "typewriter":
    case "growBars":
    case "stepBridge":
    case "drawLine":
    case "drawConnector":
    case "revealRows":
    case "kenBurns":
      return undefined;
    default:
      return assertExhaustive(action, "ActionSpec");
  }
}

export function resolveStoryboard(
  rawStoryboard: StoryboardSpec,
  targets: DocumentTargets,
  video: VideoConfig,
): ResolvedStoryboardResult {
  // Validate raw unbuilt StoryboardSpec upfront while preserving collected audit errors
  // (EMPTY_STORYBOARD, EMPTY_SCENE, duplicate beat.id -> INVALID_BEAT_TIMING, etc.).
  const storyboard = normalizeStoryboardSpec(rawStoryboard, { allowDuplicateBeatIds: true });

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

  // Track duplicate beat.id across entire storyboard
  const seenBeatIds = new Map<
    string,
    { readonly sceneIndex: number; readonly beatIndex: number }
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
    const refNodes = referencedNodesByPage.get(scene.pageId);

    // Validate & reserve author-owned `box -> text` caption slot (including on silent scenes).
    const captionCfg = resolveSceneCaptionConfig(storyboard.captions, scene.captions);
    let resolvedCaptionTarget: string | undefined;
    const reservedCaptionNodeIds = new Set<string>();
    if (
      captionCfg.mode === "slot" &&
      captionCfg.target !== undefined &&
      pageTargets !== undefined
    ) {
      const slotTarget = captionCfg.target;
      const slotNode = nodeById.get(slotTarget);
      if (slotNode === undefined) {
        diagnostics.push({
          code: "UNKNOWN_TARGET",
          severity: "error",
          sceneIndex,
          pageId: scene.pageId,
          target: slotTarget,
          message: `caption slot target "${slotTarget}" does not exist on page "${scene.pageId}"`,
        });
      } else if (slotNode.textFillSlot === undefined) {
        diagnostics.push({
          code: "INCOMPATIBLE_ACTION_TARGET",
          severity: "error",
          sceneIndex,
          pageId: scene.pageId,
          target: slotTarget,
          message: `caption slot target "${slotTarget}" on page "${scene.pageId}" must be a "box" whose sole child is a "text" node (got "${slotNode.kind}")`,
        });
      } else {
        resolvedCaptionTarget = slotTarget;
        reservedCaptionNodeIds.add(slotNode.id);
        refNodes?.add(slotNode.id);
        if (slotNode.textFillSlot.childId !== undefined) {
          reservedCaptionNodeIds.add(slotNode.textFillSlot.childId);
          refNodes?.add(slotNode.textFillSlot.childId);
        }
      }
    }

    // Track kenBurns per image node for static conflict checks (same beat or after unbounded)
    const kenBurnsByImage = new Map<
      string,
      { readonly beatIndex: number; readonly unbounded: boolean }[]
    >();

    for (let beatIndex = 0; beatIndex < scene.beats.length; beatIndex += 1) {
      const beat = scene.beats[beatIndex];
      if (beat === undefined) {
        continue;
      }

      if (beat.id !== undefined) {
        const prev = seenBeatIds.get(beat.id);
        if (prev !== undefined) {
          diagnostics.push({
            code: "INVALID_BEAT_TIMING",
            severity: "error",
            sceneIndex,
            beatIndex,
            pageId: scene.pageId,
            message: `duplicate beat id ${JSON.stringify(beat.id)} (first seen at scene ${prev.sceneIndex} beat ${prev.beatIndex})`,
          });
        } else {
          seenBeatIds.set(beat.id, { sceneIndex, beatIndex });
        }
      }

      const beatAttentionKeys = new Set<string>();
      const actions = beat.actions ?? [];

      for (let actionIndex = 0; actionIndex < actions.length; actionIndex += 1) {
        const action = actions[actionIndex];
        if (action === undefined) {
          continue;
        }

        const targetDesc =
          action.effect === "emphasisBox"
            ? action.target !== undefined
              ? describeTargetSelector(action.target)
              : action.rect !== undefined
                ? `rect(${action.rect.x},${action.rect.y},${action.rect.width}x${action.rect.height})`
                : "emphasisBox"
            : describeTargetSelector(action.target);

        if (pageTargets === undefined) {
          continue;
        }

        let resolvedTarget: ResolvedTargetResult | undefined;
        if (action.effect === "emphasisBox") {
          if (action.target !== undefined) {
            const res = resolveTargetSelector(action.target, nodeById);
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
          }
        } else {
          const res = resolveTargetSelector(action.target, nodeById);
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
        }

        // Record referenced node IDs (owner node + alias label node if present)
        if (refNodes !== undefined && resolvedTarget !== undefined) {
          refNodes.add(resolvedTarget.ownerNode.id);
          if (resolvedTarget.aliasNode !== undefined) {
            refNodes.add(resolvedTarget.aliasNode.id);
          }
        }

        // Reject storyboard actions targeting the scene's reserved caption slot or its child text
        if (
          resolvedTarget !== undefined &&
          (reservedCaptionNodeIds.has(resolvedTarget.ownerNode.id) ||
            (resolvedTarget.aliasNode !== undefined &&
              reservedCaptionNodeIds.has(resolvedTarget.aliasNode.id)))
        ) {
          diagnostics.push({
            code: "CONFLICTING_ACTION",
            severity: "error",
            sceneIndex,
            beatIndex,
            pageId: scene.pageId,
            target: targetDesc,
            message: `action "${action.effect}" on "${targetDesc}" conflicts with reserved caption slot "${resolvedCaptionTarget ?? ""}" on scene ${sceneIndex}`,
          });
          continue;
        }

        // Compatibility & entrance expansion
        const compat = checkAndExpandAction(action, resolvedTarget);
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

        // Count named connector labels auto-entered by drawConnector as referenced
        if (refNodes !== undefined) {
          for (const autoLbl of compat.autoConnectorLabels) {
            if (autoLbl.labelElementId !== undefined) {
              refNodes.add(autoLbl.labelElementId);
            }
          }
        }

        // Duplicate entrance detection
        let hasDuplicateEntrance = false;
        if (compat.entranceItems.length > 0) {
          for (const item of compat.entranceItems) {
            for (const existing of sceneEntrances) {
              if (
                frameTargetsOverlapForEntrance(item.frameTarget, existing.frameTarget, nodeById)
              ) {
                diagnostics.push({
                  code: "DUPLICATE_ENTRANCE",
                  severity: "error",
                  sceneIndex,
                  beatIndex,
                  pageId: scene.pageId,
                  target: targetDesc,
                  message: `duplicate entrance "${action.effect}" on "${targetDesc}" overlaps earlier "${existing.effect}" from beat ${existing.beatIndex}`,
                });
                hasDuplicateEntrance = true;
                break;
              }
            }
            if (hasDuplicateEntrance) {
              break;
            }
          }
          if (!hasDuplicateEntrance) {
            for (const item of compat.entranceItems) {
              sceneEntrances.push({
                frameTarget: item.frameTarget,
                ownerNodeId: item.ownerNodeId,
                beatIndex,
                effect: action.effect,
              });
              explicitEntranceKeys.add(item.targetKey);
            }
          }
        }

        // Same-beat attention conflict detection
        const conflictKey = attentionConflictKey(action, resolvedTarget);
        if (conflictKey !== undefined) {
          if (beatAttentionKeys.has(conflictKey)) {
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
          beatAttentionKeys.add(conflictKey);
        }

        // Static kenBurns overlap detection (same beat or after unbounded kenBurns)
        if (action.effect === "kenBurns" && resolvedTarget !== undefined) {
          const imgId = resolvedTarget.ownerNode.id;
          const prevList = kenBurnsByImage.get(imgId) ?? [];
          const staticConflict = prevList.some(
            (prev) => prev.beatIndex === beatIndex || prev.unbounded,
          );
          if (staticConflict) {
            diagnostics.push({
              code: "CONFLICTING_ACTION",
              severity: "error",
              sceneIndex,
              beatIndex,
              pageId: scene.pageId,
              target: targetDesc,
              message: `overlapping kenBurns actions on image "${imgId}" in scene ${sceneIndex}`,
            });
            continue;
          }
          prevList.push({ beatIndex, unbounded: action.durationSec === undefined });
          kenBurnsByImage.set(imgId, prevList);
        }

        if (!hasDuplicateEntrance) {
          sceneActions.push({
            sceneIndex,
            beatIndex,
            actionIndex,
            action,
            targetDescription: targetDesc,
            ...(resolvedTarget !== undefined ? { resolvedTarget } : {}),
            entranceItems: compat.entranceItems,
            autoConnectorLabels: compat.autoConnectorLabels,
            ownsStackedCategories: compat.ownsStackedCategories,
          });
        }
      }
    }

    resolvedScenes.push({
      sceneIndex,
      scene,
      ...(pageTargets !== undefined ? { pageTargets } : {}),
      ...(resolvedCaptionTarget !== undefined ? { captionTarget: resolvedCaptionTarget } : {}),
      nodeById,
      actions: sceneActions,
      explicitEntranceKeys,
    });
  }

  // Collect UNREFERENCED_TARGET warnings strictly for pages referenced by >= 1 scene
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
        diagnostics.push({
          code: "UNREFERENCED_TARGET",
          severity: "warning",
          pageId: pid,
          target: node.id,
          message: `named node "${node.id}" on page "${pid}" is never referenced by any storyboard action`,
        });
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
