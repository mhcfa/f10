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
  NodeTargetInfo,
  PageTargets,
  Rect,
  Size,
  SpanTargetInfo,
  SvgElementTargetInfo,
  TableTargets,
} from "../audit.js";
import { F10Error, formatUnknownValue } from "../errors.js";
import { normalizeStoryboardSpec } from "./builders.js";
import { normalizeZero } from "./easing.js";
import type { ChartPart, FrameTarget, TableSection } from "./runtime.js";
import {
  CAMERA_BOUNDS_EPS_PT,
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
const DRAW_STROKE_MARKS: ReadonlySet<ChartMarkKind> = new Set([
  "referenceLine",
  "categoryLine",
  "growthArrow",
  "lineOverlay",
]);
const ZOOMABLE_SELECTOR_TYPES: ReadonlySet<TargetSelector["type"]> = new Set([
  "node",
  "span",
  "diagramAnchor",
  "tableHeaderRow",
  "tableBodyRow",
  "tableColumn",
  "tableCell",
  "listItem",
  "diagramConnectorLabel",
  "svgElement",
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
    case "span":
      return `span:${JSON.stringify(target.id)}`;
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
    case "tableCell":
      return `tableCell:${JSON.stringify(target.id)}:${target.section ?? "body"}:${target.rowIndex}:${target.colIndex}`;
    case "listItem":
      return `listItem:${JSON.stringify(target.id)}:${target.index}`;
    case "diagramAnchor":
      return `diagramAnchor:${JSON.stringify(target.id)}:${JSON.stringify(target.anchor)}`;
    case "diagramConnector":
      return `diagramConnector:${JSON.stringify(target.id)}:${target.index}`;
    case "diagramBusBranch":
      return `diagramBusBranch:${JSON.stringify(target.id)}:${target.connectorIndex}:${target.branchIndex}`;
    case "diagramConnectorLabel":
      return `diagramConnectorLabel:${JSON.stringify(target.id)}:${target.connectorIndex}:${target.branchIndex ?? "_"}:${target.labelIndex}`;
    case "svgElement":
      return `svgElement:${JSON.stringify(target.id)}:${JSON.stringify(target.elementId)}`;
    default:
      return assertExhaustive(target, "FrameTarget");
  }
}

function formatIndexOrName(v: IndexOrName): string {
  return typeof v === "number" ? String(v) : JSON.stringify(v);
}

function describeMarkSelector(m: ChartMarkSelector): string {
  if (typeof m === "number") {
    return `mark[${m}]`;
  }
  if ("label" in m) {
    return m.kind !== undefined
      ? `mark(${m.kind}, ${JSON.stringify(m.label)})`
      : `mark(${JSON.stringify(m.label)})`;
  }
  return m.index !== undefined ? `mark(${m.kind}[${m.index}])` : `mark(${m.kind})`;
}

function describeSankeyNodeSelector(n: SankeyNodeSelector): string {
  if ("nodeId" in n) {
    return `node(${JSON.stringify(n.nodeId)})`;
  }
  return `node(label=${JSON.stringify(n.label)})`;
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
  if (typeof c === "number") {
    return `conn[${c}]`;
  }
  if ("toAnchor" in c) {
    return `edge(${c.fromAnchor}->${c.toAnchor})`;
  }
  return `bus(${c.fromAnchor})`;
}

function describeDiagramLabelSelector(l: DiagramLabelSelector): string {
  if (typeof l === "number") {
    return `label[${l}]`;
  }
  return `label(#${l.elementId})`;
}

export function describeTargetSelector(selector: TargetSelector): string {
  switch (selector.type) {
    case "node":
      return selector.id;
    case "span":
      return `span(${JSON.stringify(selector.id)})`;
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
    case "tableCell": {
      const sec = selector.section ?? "body";
      return `${selector.id}.cell(${sec},${formatIndexOrName(selector.row)},${formatIndexOrName(selector.column)})`;
    }
    case "listItem":
      return `${selector.id}.item(${formatIndexOrName(selector.item)})`;
    case "diagramAnchor":
      return `${selector.id}.anchor(${JSON.stringify(selector.anchor)})`;
    case "diagramConnector":
      return `${selector.id}.${describeDiagramConnectorSelector(selector.connector)}`;
    case "diagramBusBranch":
      return `${selector.id}.${describeDiagramConnectorSelector(selector.connector)}.branch(${formatIndexOrName(selector.branch)})`;
    case "diagramConnectorLabel": {
      const branchPart =
        selector.branch !== undefined ? `.branch(${formatIndexOrName(selector.branch)})` : "";
      return `${selector.id}.${describeDiagramConnectorSelector(selector.connector)}${branchPart}.${describeDiagramLabelSelector(selector.label)}`;
    }
    case "svgElement":
      return `${selector.id}.svgElement(${JSON.stringify(selector.elementId)})`;
    default:
      return assertExhaustive(selector, "TargetSelector");
  }
}

export function describeAction(action: ActionSpec): string {
  if (
    action.effect === "highlight" ||
    action.effect === "emphasisBox" ||
    action.effect === "zoom"
  ) {
    if (action.target !== undefined) {
      return `${action.effect}(${describeTargetSelector(action.target)})`;
    }
    if ("targets" in action && action.targets !== undefined) {
      return `${action.effect}([${action.targets.map(describeTargetSelector).join(", ")}])`;
    }
    if (action.rect !== undefined) {
      return `${action.effect}(rect:${action.rect.x},${action.rect.y},${action.rect.width}x${action.rect.height})`;
    }
    return action.effect;
  }
  return `${action.effect}(${describeTargetSelector(action.target)})`;
}

// ---------------------------------------------------------------------------
// Resolved intermediate representations consumed by timeline.ts & audit.ts
// ---------------------------------------------------------------------------

export interface ResolvedTargetResult {
  readonly ok: true;
  readonly frameTarget: FrameTarget;
  /** Owning top-level named node (e.g., the chart/table/list/diagram, the node itself, or nearest named ancestor for spans). */
  readonly ownerNode?: NodeTargetInfo;
  /** Resolved `SpanTargetInfo` when targeting an inline `span`. */
  readonly spanInfo?: SpanTargetInfo;
  /** For `diagramConnectorLabel` or `diagramAnchor` with `elementId`, the resolved `NodeTargetInfo`. */
  readonly aliasNode?: NodeTargetInfo;
  /** Original selector type preserved even after `diagramConnectorLabel` / `diagramAnchor` -> `node` normalization. */
  readonly selectorType: TargetSelector["type"];
  /** Resolved chart mark kind when targeting a chart `mark`. */
  readonly chartMarkKind?: ChartMarkKind;
  /** Resolved diagram connector info when targeting a diagram connector / bus branch. */
  readonly diagramConnector?: DiagramConnectorTargetInfo;
  /** Resolved bus branch index when targeting `diagramBusBranch`. */
  readonly diagramBranchIndex?: number;
  /** Resolved diagram anchor name when targeting `diagramAnchor`. */
  readonly diagramAnchorName?: string;
  /** Page-space bounding rect for targets that expose layout geometry (`node`, `span`, `diagramAnchor`, `table*`, `listItem`, `diagramConnectorLabel`). */
  readonly rect?: Rect;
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
  readonly resolvedTargets?: readonly ResolvedTargetResult[];
  /** Populated for the 4 entrance actions: canonical targets entered by this action. */
  readonly entranceItems: readonly EntranceOwnershipEntry[];
  /**
   * Populated for `draw` on diagram targets: attached label targets
   * paired with their parent stagger slot, filtered later to exclude labels with explicit entrances.
   */
  readonly autoConnectorLabels: readonly {
    readonly frameTarget: FrameTarget;
    readonly targetKey: string;
    readonly labelElementId?: string;
    readonly staggerSlot: number;
  }[];
  /**
   * Populated for whole-chart `revealChart`: every authored mark in `chart.marks`,
   * filtered during timing & evaluation to yield to any overlapping explicit entrance.
   */
  readonly autoChartMarks: readonly {
    readonly frameTarget: FrameTarget;
    readonly targetKey: string;
  }[];
  /** True for whole-chart `revealChart` with `order: "series"` on stacked bar presets (owns StackCategory totals/separators). */
  readonly ownsStackedCategories: boolean;
}

export interface ResolvedScenePlan {
  readonly sceneIndex: number;
  readonly scene: SceneSpec;
  readonly pageTargets?: PageTargets;
  readonly nodeById: ReadonlyMap<string, NodeTargetInfo>;
  readonly spanById: ReadonlyMap<string, SpanTargetInfo>;
  readonly actions: readonly ResolvedActionEntry[];
  /** Set of canonical `frameTargetKey`s having an explicit entrance anywhere in the scene. */
  readonly explicitEntranceKeys: ReadonlySet<string>;
  /** All canonical `FrameTarget`s having an explicit entrance anywhere in the scene. */
  readonly explicitEntranceTargets: readonly FrameTarget[];
}

export function actionResolvedTargets(entry: ResolvedActionEntry): readonly ResolvedTargetResult[] {
  if (entry.resolvedTargets !== undefined) {
    return entry.resolvedTargets;
  }
  return entry.resolvedTarget !== undefined ? [entry.resolvedTarget] : [];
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

type UniqueMatchResult<T> = { readonly ok: true; readonly match: T } | TargetResolutionFailure;

function resolveUniqueMatch<T>(
  matches: readonly T[],
  unknownMessage: string,
  ambiguousMessage: (matches: readonly T[]) => string,
): UniqueMatchResult<T> {
  const first = matches[0];
  if (matches.length === 0 || first === undefined) {
    return { ok: false, code: "UNKNOWN_TARGET", message: unknownMessage };
  }
  if (matches.length > 1) {
    return { ok: false, code: "AMBIGUOUS_TARGET", message: ambiguousMessage(matches) };
  }
  return { ok: true, match: first };
}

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
  const unique = resolveUniqueMatch(
    matches,
    `unknown ${noun} ${JSON.stringify(query)} on "${ownerId}"`,
    (m) =>
      `ambiguous ${noun} ${JSON.stringify(query)} on "${ownerId}" matches indices [${m.join(", ")}]`,
  );
  return unique.ok ? { ok: true, index: unique.match } : unique;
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
      const unique = resolveUniqueMatch(
        points.filter((p) => p.label === sel.point),
        `unknown xyPoint ${JSON.stringify(sel.point)} in series ${ser.index} of chart "${id}"`,
        (m) =>
          `ambiguous xyPoint ${JSON.stringify(sel.point)} in series ${ser.index} of chart "${id}" matches point indices [${m.map((p) => p.pointIndex).join(", ")}]`,
      );
      if (!unique.ok) {
        return unique;
      }
      return makeOk({
        kind: "xyPoint",
        seriesIndex: ser.index,
        pointIndex: unique.match.pointIndex,
      });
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
          const unique = resolveUniqueMatch(
            groupTiles.filter((t) => t.label === sel.item),
            `unknown tile ${JSON.stringify(sel.item)} in group ${grp.index} of groupedTreemap "${id}"`,
            (m) =>
              `ambiguous tile ${JSON.stringify(sel.item)} in group ${grp.index} of groupedTreemap "${id}" matches indices [${m.map((t) => t.itemIndex).join(", ")}]`,
          );
          if (!unique.ok) {
            return unique;
          }
          return makeOk({
            kind: "tile",
            groupIndex: grp.index,
            itemIndex: unique.match.itemIndex,
          });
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
        const unique = resolveUniqueMatch(
          matched,
          `unknown tile ${JSON.stringify(sel.item)} on groupedTreemap "${id}"`,
          (m) =>
            `ambiguous tile ${JSON.stringify(sel.item)} on groupedTreemap "${id}" matches [${m.map((x) => `group=${x.groupIndex},item=${x.itemIndex}`).join("; ")}]`,
        );
        if (!unique.ok) {
          return unique;
        }
        return makeOk({
          kind: "tile",
          groupIndex: unique.match.groupIndex,
          itemIndex: unique.match.itemIndex,
        });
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
      const unique = resolveUniqueMatch(
        stages.filter((s) => s.label === sel.stage),
        `unknown sankeyStage ${JSON.stringify(sel.stage)} on "${id}"`,
        (m) =>
          `ambiguous sankeyStage ${JSON.stringify(sel.stage)} on "${id}" matches stages [${m.map((s) => s.stageIndex).join(", ")}]`,
      );
      if (!unique.ok) {
        return unique;
      }
      return makeOk({ kind: "sankeyStage", stageIndex: unique.match.stageIndex });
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
      if ("nodeId" in nodeSel) {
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
      const unique = resolveUniqueMatch(
        nodes.filter((n) => n.label === nodeSel.label),
        `unknown sankeyNode label ${JSON.stringify(nodeSel.label)} on "${id}"`,
        (m) =>
          `ambiguous sankeyNode label ${JSON.stringify(nodeSel.label)} on "${id}" matches nodeIds [${m.map((n) => JSON.stringify(n.nodeId)).join(", ")}]`,
      );
      if (!unique.ok) {
        return unique;
      }
      return makeOk({ kind: "sankeyNode", nodeId: unique.match.nodeId });
    }
    case "sankeyLink": {
      if (chart.preset !== "sankey") {
        return {
          ok: false,
          code: "UNKNOWN_TARGET",
          message: `sankeyLink target is not valid for chart "${id}" (preset "${chart.preset}")`,
        };
      }
      const unique = resolveUniqueMatch(
        chart.targets.filter(
          (entry) =>
            entry.target.kind === "sankeyLink" &&
            entry.target.sourceId === sel.sourceId &&
            entry.target.targetId === sel.targetId,
        ),
        `unknown sankeyLink ${JSON.stringify(sel.sourceId)} -> ${JSON.stringify(sel.targetId)} on "${id}"`,
        () =>
          `ambiguous sankeyLink ${JSON.stringify(sel.sourceId)} -> ${JSON.stringify(sel.targetId)} on "${id}"`,
      );
      if (!unique.ok) {
        return unique;
      }
      return makeOk({ kind: "sankeyLink", sourceId: sel.sourceId, targetId: sel.targetId });
    }
    case "mark": {
      const mSel = sel.mark;
      if (typeof mSel === "number") {
        const found = chart.marks.find((m) => m.markIndex === mSel);
        if (found === undefined) {
          return {
            ok: false,
            code: "UNKNOWN_TARGET",
            message: `markIndex ${mSel} out of bounds on chart "${id}" (${chart.marks.length} marks)`,
          };
        }
        return makeOk({ kind: "mark", markIndex: found.markIndex }, found.kind);
      }
      if ("label" in mSel) {
        const unique = resolveUniqueMatch(
          chart.marks.filter(
            (m) => m.label === mSel.label && (mSel.kind === undefined || m.kind === mSel.kind),
          ),
          `unknown mark label ${JSON.stringify(mSel.label)} on chart "${id}"`,
          (m) =>
            `ambiguous mark label ${JSON.stringify(mSel.label)} on chart "${id}" matches [${m.map((x) => `${x.kind}#${x.markIndex}`).join(", ")}]`,
        );
        if (!unique.ok) {
          return unique;
        }
        return makeOk({ kind: "mark", markIndex: unique.match.markIndex }, unique.match.kind);
      }
      const byKind = chart.marks.filter((m) => m.kind === mSel.kind);
      if (mSel.index !== undefined) {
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
      const unique = resolveUniqueMatch(
        byKind,
        `no mark of kind "${mSel.kind}" found on chart "${id}"`,
        (m) =>
          `ambiguous mark kind "${mSel.kind}" on chart "${id}" matches markIndices [${m.map((x) => x.markIndex).join(", ")}]`,
      );
      if (!unique.ok) {
        return unique;
      }
      return makeOk({ kind: "mark", markIndex: unique.match.markIndex }, unique.match.kind);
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
  if (typeof selector === "number") {
    const found = diagram.connectors.find((c) => c.index === selector);
    if (found === undefined) {
      return {
        ok: false,
        code: "UNKNOWN_TARGET",
        message: `diagram connector index ${selector} out of bounds on "${ownerId}" (${diagram.connectors.length} connectors)`,
      };
    }
    return { ok: true, connector: found };
  }
  if ("toAnchor" in selector) {
    const unique = resolveUniqueMatch(
      diagram.connectors.filter(
        (c) =>
          c.kind === "edge" &&
          c.fromAnchor === selector.fromAnchor &&
          c.toAnchor === selector.toAnchor,
      ),
      `unknown edge connector (${selector.fromAnchor} -> ${selector.toAnchor}) on diagram "${ownerId}"`,
      (m) =>
        `ambiguous edge connector (${selector.fromAnchor} -> ${selector.toAnchor}) on diagram "${ownerId}" matches indices [${m.map((c) => c.index).join(", ")}]`,
    );
    return unique.ok ? { ok: true, connector: unique.match } : unique;
  }
  const unique = resolveUniqueMatch(
    diagram.connectors.filter((c) => c.kind === "bus" && c.fromAnchor === selector.fromAnchor),
    `unknown bus connector (${selector.fromAnchor}) on diagram "${ownerId}"`,
    (m) =>
      `ambiguous bus connector (${selector.fromAnchor}) on diagram "${ownerId}" matches indices [${m.map((c) => c.index).join(", ")}]`,
  );
  return unique.ok ? { ok: true, connector: unique.match } : unique;
}

export function computeRectsUnion(rects: readonly Rect[]): Rect | undefined {
  let minX = Number.POSITIVE_INFINITY;
  let minY = Number.POSITIVE_INFINITY;
  let maxX = Number.NEGATIVE_INFINITY;
  let maxY = Number.NEGATIVE_INFINITY;
  for (const r of rects) {
    if (
      !Number.isFinite(r.x) ||
      !Number.isFinite(r.y) ||
      !Number.isFinite(r.width) ||
      !Number.isFinite(r.height) ||
      r.width <= 0 ||
      r.height <= 0
    ) {
      continue;
    }
    if (r.x < minX) {
      minX = r.x;
    }
    if (r.y < minY) {
      minY = r.y;
    }
    if (r.x + r.width > maxX) {
      maxX = r.x + r.width;
    }
    if (r.y + r.height > maxY) {
      maxY = r.y + r.height;
    }
  }
  if (
    !Number.isFinite(minX) ||
    !Number.isFinite(minY) ||
    !Number.isFinite(maxX) ||
    !Number.isFinite(maxY) ||
    maxX <= minX ||
    maxY <= minY
  ) {
    return undefined;
  }
  return {
    x: normalizeZero(minX),
    y: normalizeZero(minY),
    width: normalizeZero(maxX - minX),
    height: normalizeZero(maxY - minY),
  };
}

export function resolveTargetSelector(
  selector: TargetSelector,
  nodeById: ReadonlyMap<string, NodeTargetInfo>,
  spanById: ReadonlyMap<string, SpanTargetInfo> = new Map(),
): TargetResolution {
  if (selector.type === "span") {
    const spanInfo = spanById.get(selector.id);
    if (spanInfo === undefined) {
      return {
        ok: false,
        code: "UNKNOWN_TARGET",
        message: `unknown target span id ${JSON.stringify(selector.id)}`,
      };
    }
    const ownerNode =
      spanInfo.ownerNodeId !== undefined ? nodeById.get(spanInfo.ownerNodeId) : undefined;
    const rect = computeRectsUnion(spanInfo.rects);
    return {
      ok: true,
      frameTarget: { type: "span", id: spanInfo.id },
      ...(ownerNode !== undefined ? { ownerNode } : {}),
      spanInfo,
      selectorType: "span",
      ...(rect !== undefined ? { rect } : {}),
    };
  }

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
        rect: ownerNode.rect,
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
      const rowObj = ownerNode.detail.headerRows[row.index];
      return {
        ok: true,
        frameTarget: { type: "tableHeaderRow", id: ownerNode.id, index: row.index },
        ownerNode,
        selectorType: "tableHeaderRow",
        ...(rowObj !== undefined ? { rect: rowObj.rect } : {}),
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
      const rowObj = ownerNode.detail.bodyRows[row.index];
      return {
        ok: true,
        frameTarget: { type: "tableBodyRow", id: ownerNode.id, index: row.index },
        ownerNode,
        selectorType: "tableBodyRow",
        ...(rowObj !== undefined ? { rect: rowObj.rect } : {}),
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
      const colObj = ownerNode.detail.columns[col.index];
      return {
        ok: true,
        frameTarget: { type: "tableColumn", id: ownerNode.id, index: col.index },
        ownerNode,
        selectorType: "tableColumn",
        ...(colObj !== undefined ? { rect: colObj.rect } : {}),
      };
    }
    case "tableCell": {
      if (ownerNode.kind !== "table" || ownerNode.detail?.type !== "table") {
        return {
          ok: false,
          code: "UNKNOWN_TARGET",
          message: `tableCell target "${ownerNode.id}" references a "${ownerNode.kind}" node, expected "table"`,
        };
      }
      const section: TableSection = selector.section ?? "body";
      const rows = section === "header" ? ownerNode.detail.headerRows : ownerNode.detail.bodyRows;
      const row = resolveIndexOrName(
        rows.map((r) => r.firstCellText),
        selector.row,
        section === "header" ? "tableHeaderRow" : "tableBodyRow",
        ownerNode.id,
      );
      if (!row.ok) {
        return row;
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
      const rowObj = rows[row.index];
      const cell = rowObj?.cells.find(
        (c) => c.colStart <= col.index && col.index < c.colStart + c.colSpan,
      );
      if (cell === undefined) {
        return {
          ok: false,
          code: "UNKNOWN_TARGET",
          message: `tableCell (${section}, row ${row.index}, col ${col.index}) has no owning physical cell on "${ownerNode.id}"`,
        };
      }
      return {
        ok: true,
        frameTarget: {
          type: "tableCell",
          id: ownerNode.id,
          section,
          rowIndex: row.index,
          colIndex: cell.colStart,
        },
        ownerNode,
        selectorType: "tableCell",
        rect: cell.rect,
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
      const itemObj = ownerNode.detail.items[item.index];
      return {
        ok: true,
        frameTarget: { type: "listItem", id: ownerNode.id, index: item.index },
        ownerNode,
        selectorType: "listItem",
        ...(itemObj !== undefined ? { rect: itemObj.rect } : {}),
      };
    }
    case "diagramAnchor": {
      if (ownerNode.kind !== "diagram" || ownerNode.detail?.type !== "diagram") {
        return {
          ok: false,
          code: "UNKNOWN_TARGET",
          message: `diagramAnchor target "${ownerNode.id}" references a "${ownerNode.kind}" node, expected "diagram"`,
        };
      }
      const anchorInfo = ownerNode.detail.anchors.find((a) => a.name === selector.anchor);
      if (anchorInfo === undefined) {
        return {
          ok: false,
          code: "UNKNOWN_TARGET",
          message: `unknown diagramAnchor ${JSON.stringify(selector.anchor)} on diagram "${ownerNode.id}"`,
        };
      }
      if (anchorInfo.elementId !== undefined) {
        const aliasNode = nodeById.get(anchorInfo.elementId);
        return {
          ok: true,
          frameTarget: { type: "node", id: anchorInfo.elementId },
          ownerNode,
          ...(aliasNode !== undefined ? { aliasNode } : {}),
          selectorType: "diagramAnchor",
          diagramAnchorName: anchorInfo.name,
          rect: anchorInfo.rect,
        };
      }
      return {
        ok: true,
        frameTarget: { type: "diagramAnchor", id: ownerNode.id, anchor: anchorInfo.name },
        ownerNode,
        selectorType: "diagramAnchor",
        diagramAnchorName: anchorInfo.name,
        rect: anchorInfo.rect,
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
      if (typeof labelSel === "number") {
        labelInfo = labels.find((l) => l.index === labelSel);
        if (labelInfo === undefined) {
          return {
            ok: false,
            code: "UNKNOWN_TARGET",
            message: `diagram connector label index ${labelSel} out of bounds on "${ownerNode.id}"`,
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
          rect: labelInfo.rect,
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
        rect: labelInfo.rect,
      };
    }
    case "svgElement": {
      if (ownerNode.kind !== "image" || ownerNode.detail?.type !== "image") {
        return {
          ok: false,
          code: "UNKNOWN_TARGET",
          message: `svgElement target "${ownerNode.id}" references a "${ownerNode.kind}" node, expected an SVG "image"`,
        };
      }
      if (ownerNode.detail.format !== "svg") {
        return {
          ok: false,
          code: "UNKNOWN_TARGET",
          message: `svgElement target "${ownerNode.id}" references a "${ownerNode.detail.format}" raster image, expected an SVG image`,
        };
      }
      if (ownerNode.detail.duplicateSvgIds?.includes(selector.elementId) === true) {
        return {
          ok: false,
          code: "AMBIGUOUS_TARGET",
          message: `ambiguous SVG element id ${JSON.stringify(selector.elementId)} in SVG image "${ownerNode.id}" (duplicate id)`,
        };
      }
      const elem = ownerNode.detail.svgElements?.find((el) => el.id === selector.elementId);
      if (elem === undefined) {
        return {
          ok: false,
          code: "UNKNOWN_TARGET",
          message: `unknown SVG element id ${JSON.stringify(selector.elementId)} in SVG image "${ownerNode.id}"`,
        };
      }
      return {
        ok: true,
        frameTarget: { type: "svgElement", id: ownerNode.id, elementId: elem.id },
        ownerNode,
        selectorType: "svgElement",
        rect: elem.rect,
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

interface ActionCompatibilityResult {
  readonly ok: true;
  readonly entranceItems: readonly EntranceOwnershipEntry[];
  readonly autoConnectorLabels: readonly {
    readonly frameTarget: FrameTarget;
    readonly targetKey: string;
    readonly labelElementId?: string;
    readonly staggerSlot: number;
  }[];
  readonly autoChartMarks: readonly {
    readonly frameTarget: FrameTarget;
    readonly targetKey: string;
  }[];
  readonly ownsStackedCategories: boolean;
}

interface ActionCompatibilityError {
  readonly ok: false;
  readonly message: string;
}

function isPositiveFiniteRect(r: Rect | undefined): boolean {
  return (
    r !== undefined &&
    Number.isFinite(r.x) &&
    Number.isFinite(r.y) &&
    Number.isFinite(r.width) &&
    Number.isFinite(r.height) &&
    r.width > 0 &&
    r.height > 0
  );
}

function checkAndExpandAction(
  action: ActionSpec,
  resolved: ResolvedTargetResult | undefined,
  resolvedTargets: readonly ResolvedTargetResult[] | undefined,
  pageSize: Size,
): ActionCompatibilityResult | ActionCompatibilityError {
  const emptyAuto: readonly {
    readonly frameTarget: FrameTarget;
    readonly targetKey: string;
    readonly labelElementId?: string;
    readonly staggerSlot: number;
  }[] = [];
  const emptyAutoMarks: readonly {
    readonly frameTarget: FrameTarget;
    readonly targetKey: string;
  }[] = [];

  if (action.effect === "highlight") {
    const hasTarget = action.target !== undefined;
    const hasTargets = action.targets !== undefined;
    const hasRect = action.rect !== undefined;
    if ((hasTarget ? 1 : 0) + (hasTargets ? 1 : 0) + (hasRect ? 1 : 0) !== 1) {
      return {
        ok: false,
        message: "highlight requires exactly one of `target`, `targets`, or `rect`",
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
          message: `highlight rect (${r.x}, ${r.y}, ${r.width}x${r.height}) must be finite with positive f32 width and height`,
        };
      }
      return {
        ok: true,
        entranceItems: [],
        autoConnectorLabels: emptyAuto,
        autoChartMarks: emptyAutoMarks,
        ownsStackedCategories: false,
      };
    }
    if (hasTargets && action.targets.length === 0) {
      return {
        ok: false,
        message: "highlight `targets` must not be empty",
      };
    }
    const resolvedList = resolvedTargets ?? (resolved !== undefined ? [resolved] : []);
    if (resolvedList.length === 0) {
      return {
        ok: false,
        message: "missing target for highlight",
      };
    }
    const allPageSpotlight = resolvedList.every(
      (item) =>
        item.selectorType === "node" ||
        item.selectorType === "span" ||
        item.selectorType === "svgElement",
    );
    if (!allPageSpotlight && (action.padding !== undefined || action.radius !== undefined)) {
      const nonPageSpot = resolvedList.find(
        (item) =>
          item.selectorType !== "node" &&
          item.selectorType !== "span" &&
          item.selectorType !== "svgElement",
      );
      return {
        ok: false,
        message: `highlight padding/radius is valid only on target.node(id), target.span(id), target.svgElement(id, elementId), node/span/svgElement targets, or rect (got "${nonPageSpot?.selectorType ?? "unknown"}")`,
      };
    }
    for (const item of resolvedList) {
      if (item.selectorType === "node") {
        const r = item.ownerNode?.rect;
        if (!isPositiveFiniteRect(r)) {
          return {
            ok: false,
            message: `highlight target node "${item.ownerNode?.id ?? item.frameTarget.id}" has zero area (${r?.width ?? 0}x${r?.height ?? 0}pt)`,
          };
        }
        continue;
      }
      if (item.selectorType === "span") {
        if (
          item.spanInfo === undefined ||
          item.spanInfo.rects.length === 0 ||
          !isPositiveFiniteRect(item.rect)
        ) {
          return {
            ok: false,
            message: `highlight target span "${item.frameTarget.id}" has no visible rects`,
          };
        }
        continue;
      }
      if (item.selectorType === "svgElement") {
        if (!isPositiveFiniteRect(item.rect)) {
          const elemId = item.frameTarget.type === "svgElement" ? item.frameTarget.elementId : "";
          return {
            ok: false,
            message: `highlight target svgElement "${item.frameTarget.id}#${elemId}" has zero area (${item.rect?.width ?? 0}x${item.rect?.height ?? 0}pt)`,
          };
        }
        continue;
      }
      if (
        item.selectorType === "chart" ||
        item.selectorType === "tableHeaderRow" ||
        item.selectorType === "tableBodyRow" ||
        item.selectorType === "tableColumn" ||
        item.selectorType === "tableCell" ||
        item.selectorType === "listItem" ||
        item.selectorType === "diagramAnchor" ||
        item.selectorType === "diagramConnector" ||
        item.selectorType === "diagramBusBranch"
      ) {
        continue;
      }
      return {
        ok: false,
        message: `highlight requires target.node(id), target.span(id), target.svgElement(id, elementId), explicit rect, chart sub-target, table row/column/cell, listItem, diagramAnchor, diagramConnector, or diagramBusBranch (got "${item.selectorType}")`,
      };
    }
    return {
      ok: true,
      entranceItems: [],
      autoConnectorLabels: emptyAuto,
      autoChartMarks: emptyAutoMarks,
      ownsStackedCategories: false,
    };
  }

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
    if (resolved !== undefined && resolved.selectorType === "span") {
      if (
        resolved.spanInfo === undefined ||
        resolved.spanInfo.rects.length === 0 ||
        !isPositiveFiniteRect(resolved.rect)
      ) {
        return {
          ok: false,
          message: `emphasisBox target span "${resolved.frameTarget.id}" has no visible rects`,
        };
      }
    }
    if (resolved !== undefined && resolved.selectorType === "svgElement") {
      if (!isPositiveFiniteRect(resolved.rect)) {
        const elemId =
          resolved.frameTarget.type === "svgElement" ? resolved.frameTarget.elementId : "";
        return {
          ok: false,
          message: `emphasisBox target svgElement "${resolved.frameTarget.id}#${elemId}" has zero area (${resolved.rect?.width ?? 0}x${resolved.rect?.height ?? 0}pt)`,
        };
      }
    }
    return {
      ok: true,
      entranceItems: [],
      autoConnectorLabels: emptyAuto,
      autoChartMarks: emptyAutoMarks,
      ownsStackedCategories: false,
    };
  }

  if (action.effect === "zoom") {
    const hasTarget = action.target !== undefined;
    const hasTargets = action.targets !== undefined;
    const hasRect = action.rect !== undefined;
    if ((hasTarget ? 1 : 0) + (hasTargets ? 1 : 0) + (hasRect ? 1 : 0) !== 1) {
      return {
        ok: false,
        message: "zoom requires exactly one of `target`, `targets`, or `rect`",
      };
    }
    if (hasTargets && action.targets.length === 0) {
      return {
        ok: false,
        message: "zoom `targets` must not be empty",
      };
    }
    if (hasTarget || hasTargets) {
      const resolvedList = resolvedTargets ?? (resolved !== undefined ? [resolved] : []);
      if (resolvedList.length === 0) {
        return {
          ok: false,
          message: "missing target for zoom",
        };
      }
      for (const item of resolvedList) {
        if (!ZOOMABLE_SELECTOR_TYPES.has(item.selectorType)) {
          return {
            ok: false,
            message: `zoom does not support "${item.selectorType}" target on "${item.ownerNode?.id ?? item.frameTarget.id}" (supported: node, span, svgElement, diagramAnchor, tableHeaderRow, tableBodyRow, tableColumn, tableCell, listItem, diagramConnectorLabel, or explicit rect)`,
          };
        }
        const r = item.rect;
        if (!isPositiveFiniteRect(r)) {
          return {
            ok: false,
            message: `zoom target "${item.ownerNode?.id ?? item.frameTarget.id}" (${item.selectorType}) has zero area (${r?.width ?? 0}x${r?.height ?? 0}pt)`,
          };
        }
      }
    } else if (action.rect !== undefined) {
      const r = action.rect;
      const pageW = pageSize.width;
      const pageH = pageSize.height;
      if (
        !Number.isFinite(r.x) ||
        !Number.isFinite(r.y) ||
        !Number.isFinite(r.width) ||
        !Number.isFinite(r.height) ||
        Math.fround(r.width) <= 0 ||
        Math.fround(r.height) <= 0 ||
        r.x < 0 ||
        r.y < 0 ||
        r.x >= pageW ||
        r.y >= pageH ||
        r.x + r.width > pageW + CAMERA_BOUNDS_EPS_PT ||
        r.y + r.height > pageH + CAMERA_BOUNDS_EPS_PT
      ) {
        return {
          ok: false,
          message: `zoom rect (${r.x}, ${r.y}, ${r.width}x${r.height}) is out of page bounds (${pageW}x${pageH}pt)`,
        };
      }
    }
    return {
      ok: true,
      entranceItems: [],
      autoConnectorLabels: emptyAuto,
      autoChartMarks: emptyAutoMarks,
      ownsStackedCategories: false,
    };
  }

  if (resolved === undefined) {
    return {
      ok: false,
      message: `missing target for ${action.effect}`,
    };
  }

  if (resolved.selectorType === "span" || resolved.ownerNode === undefined) {
    return {
      ok: false,
      message: `${action.effect} does not support inline span target "${describeTargetSelector(action.target)}"`,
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
    autoChartMarks: emptyAutoMarks,
    ownsStackedCategories: false,
  });

  switch (action.effect) {
    case "reveal":
      return singleEntrance();

    case "revealChart": {
      if (owner.kind !== "chart" || owner.detail?.type !== "chart") {
        return {
          ok: false,
          message: `revealChart requires a chart node or chart data sub-target (got "${owner.kind}")`,
        };
      }
      const chart = owner.detail;
      if (ft.type === "chartRole") {
        return {
          ok: false,
          message: `revealChart does not support chartRole target "${describeTargetSelector(action.target)}"; use reveal instead`,
        };
      }
      if (
        action.order !== undefined &&
        (ft.type !== "node" || !GROUPED_OR_STACKED_BAR_PRESETS.has(chart.preset))
      ) {
        return {
          ok: false,
          message: `revealChart "order" option is valid only on whole-chart grouped or stacked bar presets (got "${describeTargetSelector(action.target)}" on preset "${chart.preset}")`,
        };
      }

      const expandGroupedTreemapGroup = (
        groupIndex: number,
        startSlot: number,
        out: EntranceOwnershipEntry[],
      ): number => {
        let slot = startSlot;
        const groupFt: FrameTarget = {
          type: "chart",
          id: owner.id,
          target: { kind: "treemapGroup", groupIndex },
        };
        out.push({
          frameTarget: groupFt,
          targetKey: frameTargetKey(groupFt),
          ownerNodeId: owner.id,
          staggerSlot: slot,
        });
        slot += 1;

        const childTiles = chart.targets
          .filter(
            (
              e,
            ): e is typeof e & {
              readonly target: Extract<ChartTarget, { readonly kind: "tile" }>;
            } => e.target.kind === "tile" && e.target.groupIndex === groupIndex,
          )
          .toSorted(
            (a, b) =>
              (a.layoutOrder ?? a.target.itemIndex) - (b.layoutOrder ?? b.target.itemIndex) ||
              a.target.itemIndex - b.target.itemIndex,
          );
        for (const tile of childTiles) {
          const tileFt: FrameTarget = { type: "chart", id: owner.id, target: tile.target };
          out.push({
            frameTarget: tileFt,
            targetKey: frameTargetKey(tileFt),
            ownerNodeId: owner.id,
            staggerSlot: slot,
          });
          slot += 1;
        }
        return slot;
      };

      if (ft.type === "node") {
        const autoChartMarks = chart.marks.map((m) => {
          const mft: FrameTarget = {
            type: "chart",
            id: owner.id,
            target: { kind: "mark", markIndex: m.markIndex },
          };
          return { frameTarget: mft, targetKey: frameTargetKey(mft) };
        });
        const items: EntranceOwnershipEntry[] = [];
        let ownsStackedCategories = false;

        switch (chart.preset) {
          case "timelineBars":
          case "horizontalBars": {
            if (chart.categories.length === 0) {
              return { ok: false, message: `revealChart "${owner.id}" has no categories` };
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
            break;
          }
          case "groupedBars":
          case "groupedHorizontalBars": {
            if (chart.categories.length === 0 || chart.series.length === 0) {
              return {
                ok: false,
                message: `revealChart grouped chart "${owner.id}" has no categories or series`,
              };
            }
            const order = action.order ?? "category";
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
            break;
          }
          case "stackedTimelineBars":
          case "stackedHorizontalBars": {
            if (chart.categories.length === 0 || chart.series.length === 0) {
              return {
                ok: false,
                message: `revealChart stacked chart "${owner.id}" has no categories or series`,
              };
            }
            const order = action.order ?? "category";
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
              ownsStackedCategories = true;
            } else {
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
            }
            break;
          }
          case "varianceBridge": {
            if (chart.categories.length === 0) {
              return { ok: false, message: `revealChart "${owner.id}" has no bridge steps` };
            }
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
            break;
          }
          case "multiScenarioLines":
          case "stackedArea":
          case "scatter":
          case "bubble": {
            if (chart.series.length === 0) {
              return { ok: false, message: `revealChart "${owner.id}" has no series` };
            }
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
            break;
          }
          case "footballField": {
            if (chart.categories.length === 0) {
              return { ok: false, message: `revealChart "${owner.id}" has no ranges` };
            }
            for (let r = 0; r < chart.categories.length; r += 1) {
              const target: FrameTarget = {
                type: "chart",
                id: owner.id,
                target: { kind: "range", rangeIndex: r },
              };
              items.push({
                frameTarget: target,
                targetKey: frameTargetKey(target),
                ownerNodeId: owner.id,
                staggerSlot: r,
              });
            }
            break;
          }
          case "pie":
          case "donut": {
            if (chart.categories.length === 0) {
              return { ok: false, message: `revealChart "${owner.id}" has no slices` };
            }
            for (let k = 0; k < chart.categories.length; k += 1) {
              const target: FrameTarget = {
                type: "chart",
                id: owner.id,
                target: { kind: "slice", sliceIndex: k },
              };
              items.push({
                frameTarget: target,
                targetKey: frameTargetKey(target),
                ownerNodeId: owner.id,
                staggerSlot: k,
              });
            }
            if (
              chart.preset === "donut" &&
              chart.targets.some((e) => e.target.kind === "donutCenter")
            ) {
              const centerTarget: FrameTarget = {
                type: "chart",
                id: owner.id,
                target: { kind: "donutCenter" },
              };
              items.push({
                frameTarget: centerTarget,
                targetKey: frameTargetKey(centerTarget),
                ownerNodeId: owner.id,
                staggerSlot: chart.categories.length,
              });
            }
            break;
          }
          case "treemap": {
            const tiles = chart.targets
              .filter(
                (
                  e,
                ): e is typeof e & {
                  readonly target: Extract<ChartTarget, { readonly kind: "tile" }>;
                } => e.target.kind === "tile" && e.target.groupIndex === undefined,
              )
              .toSorted(
                (a, b) =>
                  (a.layoutOrder ?? a.target.itemIndex) - (b.layoutOrder ?? b.target.itemIndex) ||
                  a.target.itemIndex - b.target.itemIndex,
              );
            if (tiles.length === 0) {
              return { ok: false, message: `revealChart "${owner.id}" has no tiles` };
            }
            for (let rank = 0; rank < tiles.length; rank += 1) {
              const tile = tiles[rank];
              if (tile === undefined) {
                continue;
              }
              const target: FrameTarget = { type: "chart", id: owner.id, target: tile.target };
              items.push({
                frameTarget: target,
                targetKey: frameTargetKey(target),
                ownerNodeId: owner.id,
                staggerSlot: rank,
              });
            }
            break;
          }
          case "groupedTreemap": {
            const groups = chart.targets
              .filter(
                (
                  e,
                ): e is typeof e & {
                  readonly target: Extract<ChartTarget, { readonly kind: "treemapGroup" }>;
                } => e.target.kind === "treemapGroup",
              )
              .toSorted(
                (a, b) =>
                  (a.layoutOrder ?? a.target.groupIndex) - (b.layoutOrder ?? b.target.groupIndex) ||
                  a.target.groupIndex - b.target.groupIndex,
              );
            if (groups.length === 0) {
              return { ok: false, message: `revealChart "${owner.id}" has no groups` };
            }
            let slot = 0;
            for (const grp of groups) {
              slot = expandGroupedTreemapGroup(grp.target.groupIndex, slot, items);
            }
            break;
          }
          case "sankey": {
            const stages = chart.sankeyStages ?? [];
            if (stages.length === 0) {
              return { ok: false, message: `revealChart "${owner.id}" has no sankey stages` };
            }
            const nodeToStage = new Map<string, number>();
            for (const st of stages) {
              const stageFt: FrameTarget = {
                type: "chart",
                id: owner.id,
                target: { kind: "sankeyStage", stageIndex: st.stageIndex },
              };
              items.push({
                frameTarget: stageFt,
                targetKey: frameTargetKey(stageFt),
                ownerNodeId: owner.id,
                staggerSlot: st.stageIndex,
              });
              for (const nodeId of st.nodeIds) {
                nodeToStage.set(nodeId, st.stageIndex);
              }
            }
            for (const entry of chart.targets) {
              if (entry.target.kind !== "sankeyLink") {
                continue;
              }
              const linkFt: FrameTarget = { type: "chart", id: owner.id, target: entry.target };
              items.push({
                frameTarget: linkFt,
                targetKey: frameTargetKey(linkFt),
                ownerNodeId: owner.id,
                staggerSlot: nodeToStage.get(entry.target.sourceId) ?? 0,
              });
            }
            break;
          }
          default:
            return assertExhaustive(chart.preset, "ChartPreset");
        }

        return {
          ok: true,
          entranceItems: items,
          autoConnectorLabels: emptyAuto,
          autoChartMarks,
          ownsStackedCategories,
        };
      }

      if (ft.type === "chart") {
        if (ft.part !== undefined) {
          return {
            ok: false,
            message: `revealChart requires a chart data target without explicit part (got "${ft.part}")`,
          };
        }
        switch (ft.target.kind) {
          case "mark":
            return {
              ok: false,
              message: `revealChart does not support mark target "${describeTargetSelector(action.target)}"; use draw or reveal instead`,
            };
          case "treemapGroup": {
            const items: EntranceOwnershipEntry[] = [];
            expandGroupedTreemapGroup(ft.target.groupIndex, 0, items);
            return {
              ok: true,
              entranceItems: items,
              autoConnectorLabels: emptyAuto,
              autoChartMarks: emptyAutoMarks,
              ownsStackedCategories: false,
            };
          }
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
          case "sankeyStage":
          case "sankeyNode":
          case "sankeyLink":
            return singleEntrance();
          default:
            return assertExhaustive(ft.target, "ChartTarget");
        }
      }

      return {
        ok: false,
        message: `revealChart does not support target "${describeTargetSelector(action.target)}"`,
      };
    }

    case "draw": {
      const autoLabels: {
        readonly frameTarget: FrameTarget;
        readonly targetKey: string;
        readonly labelElementId?: string;
        readonly staggerSlot: number;
      }[] = [];

      const pushDiagramLabels = (
        connIdx: number,
        branchIdx: number | undefined,
        labels: readonly DiagramConnectorLabelTargetInfo[],
        slot: number,
      ): void => {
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

      const hasSvgDrawOptions = action.fillMode !== undefined || action.order !== undefined;
      const isSvgNodeTarget =
        resolved.selectorType === "node" &&
        owner.kind === "image" &&
        owner.detail?.type === "image" &&
        owner.detail.format === "svg";

      if (ft.type === "svgElement" || isSvgNodeTarget) {
        return singleEntrance();
      }

      if (hasSvgDrawOptions) {
        return {
          ok: false,
          message: `draw "fillMode"/"order" options are valid only on SVG image nodes or target.svgElement(...) (got "${describeTargetSelector(action.target)}")`,
        };
      }

      if (resolved.selectorType === "node") {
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
              message: `draw chart "${owner.id}" has no series`,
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
            autoChartMarks: emptyAutoMarks,
            ownsStackedCategories: false,
          };
        }
        if (owner.kind === "diagram" && owner.detail?.type === "diagram") {
          const diagram = owner.detail;
          if (diagram.connectors.length === 0) {
            return {
              ok: false,
              message: `draw requires diagram "${owner.id}" to have at least 1 connector`,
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
            pushDiagramLabels(conn.index, undefined, conn.labels, i);
            if (conn.kind === "bus") {
              for (const br of conn.branches) {
                pushDiagramLabels(conn.index, br.index, br.labels, i);
              }
            }
          }
          return {
            ok: true,
            entranceItems: items,
            autoConnectorLabels: autoLabels,
            autoChartMarks: emptyAutoMarks,
            ownsStackedCategories: false,
          };
        }
        return {
          ok: false,
          message: `draw on a node requires "rule", SVG "image", "multiScenarioLines" chart, or "diagram" (got "${owner.kind}")`,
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
            DRAW_STROKE_MARKS.has(resolved.chartMarkKind) &&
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

      if (ft.type === "diagramConnector" && resolved.diagramConnector !== undefined) {
        const conn = resolved.diagramConnector;
        pushDiagramLabels(conn.index, undefined, conn.labels, 0);
        if (conn.kind === "bus") {
          for (const br of conn.branches) {
            pushDiagramLabels(conn.index, br.index, br.labels, 0);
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
          autoChartMarks: emptyAutoMarks,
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
          pushDiagramLabels(resolved.diagramConnector.index, branch.index, branch.labels, 0);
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
          autoChartMarks: emptyAutoMarks,
          ownsStackedCategories: false,
        };
      }

      return {
        ok: false,
        message: `draw does not support target "${describeTargetSelector(action.target)}"`,
      };
    }

    case "revealRows": {
      if (resolved.selectorType === "node") {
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
            autoChartMarks: emptyAutoMarks,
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
          return {
            ok: true,
            entranceItems: items,
            autoConnectorLabels: emptyAuto,
            autoChartMarks: emptyAutoMarks,
            ownsStackedCategories: false,
          };
        }
        return {
          ok: false,
          message: `revealRows on a node requires "table" or "list" (got "${owner.kind}")`,
        };
      }
      if (ft.type === "tableHeaderRow" || ft.type === "tableBodyRow" || ft.type === "listItem") {
        return singleEntrance();
      }
      return {
        ok: false,
        message: `revealRows does not support target "${describeTargetSelector(action.target)}"`,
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

// ---------------------------------------------------------------------------
// Whole-storyboard resolution & validation
// ---------------------------------------------------------------------------

interface AttentionConflictWindow {
  readonly usesDelaySec: boolean;
  readonly start: number;
  readonly end: number;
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
): { readonly keys: readonly string[]; readonly window: AttentionConflictWindow } | undefined {
  switch (action.effect) {
    case "highlight": {
      const list = resolvedTargets ?? (resolved !== undefined ? [resolved] : []);
      const keys =
        list.length > 0
          ? list.map((r) => `highlight:target:${frameTargetKey(r.frameTarget)}`)
          : action.rect !== undefined
            ? [
                `highlight:rect:${action.rect.x},${action.rect.y},${action.rect.width},${action.rect.height}`,
              ]
            : [];
      if (keys.length === 0) {
        return undefined;
      }
      return {
        keys,
        window: {
          usesDelaySec: action.delaySec !== undefined,
          start: action.at ?? 0,
          end: action.untilAt ?? Number.POSITIVE_INFINITY,
        },
      };
    }
    case "emphasisBox": {
      const key =
        resolved !== undefined
          ? `emphasisBox:target:${frameTargetKey(resolved.frameTarget)}`
          : action.rect !== undefined
            ? `emphasisBox:rect:${action.rect.x},${action.rect.y},${action.rect.width},${action.rect.height}`
            : undefined;
      if (key === undefined) {
        return undefined;
      }
      return {
        keys: [key],
        window: {
          usesDelaySec: action.delaySec !== undefined,
          start: action.at ?? 0,
          end: action.untilAt ?? Number.POSITIVE_INFINITY,
        },
      };
    }
    case "zoom":
      return {
        keys: ["zoom"],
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

      const beatAttentionWindows = new Map<string, AttentionConflictWindow[]>();
      const actions = beat.actions ?? [];

      for (let actionIndex = 0; actionIndex < actions.length; actionIndex += 1) {
        const action = actions[actionIndex];
        if (action === undefined) {
          continue;
        }

        const targetDesc =
          action.effect === "highlight" ||
          action.effect === "emphasisBox" ||
          action.effect === "zoom"
            ? action.target !== undefined
              ? describeTargetSelector(action.target)
              : "targets" in action && action.targets !== undefined
                ? `[${action.targets.map(describeTargetSelector).join(", ")}]`
                : action.rect !== undefined
                  ? `rect(${action.rect.x},${action.rect.y},${action.rect.width}x${action.rect.height})`
                  : action.effect
            : describeTargetSelector(action.target);

        if (pageTargets === undefined) {
          continue;
        }

        let resolvedTarget: ResolvedTargetResult | undefined;
        let resolvedTargets: ResolvedTargetResult[] | undefined;
        if (
          action.effect === "highlight" ||
          action.effect === "emphasisBox" ||
          action.effect === "zoom"
        ) {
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
        } else {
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
        }

        // Record referenced node IDs (owner node + alias label/anchor node if present)
        if (refNodes !== undefined) {
          const refsToAdd =
            resolvedTargets ?? (resolvedTarget !== undefined ? [resolvedTarget] : []);
          for (const rt of refsToAdd) {
            if (rt.ownerNode !== undefined) {
              refNodes.add(rt.ownerNode.id);
            }
            if (rt.aliasNode !== undefined) {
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
              explicitEntranceTargets.push(item.frameTarget);
            }
          }
        }

        // Same-beat window-overlap-aware attention conflict detection
        const conflictSpec = attentionConflictSpec(action, resolvedTarget, resolvedTargets);
        if (conflictSpec !== undefined) {
          let hasConflict = false;
          const seenInAction = new Set<string>();
          for (const key of conflictSpec.keys) {
            if (seenInAction.has(key)) {
              hasConflict = true;
              break;
            }
            seenInAction.add(key);
            const existingWindows = beatAttentionWindows.get(key);
            if (
              existingWindows !== undefined &&
              existingWindows.some((w) => attentionWindowsOverlap(w, conflictSpec.window))
            ) {
              hasConflict = true;
              break;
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
          for (const key of conflictSpec.keys) {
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
            entranceItems: compat.entranceItems,
            autoConnectorLabels: compat.autoConnectorLabels,
            autoChartMarks: compat.autoChartMarks,
            ownsStackedCategories: compat.ownsStackedCategories,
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
