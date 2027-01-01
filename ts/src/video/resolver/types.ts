import type {
  ChartMarkKind,
  ChartPreset,
  ChartTarget,
  DiagramConnectorTargetInfo,
  NodeTargetInfo,
  PageTargets,
  Rect,
  SpanTargetInfo,
} from "../../audit.js";
import { F10Error, formatUnknownValue } from "../../errors.js";
import { assertObjectWithKeys, getOwnProperty } from "../../validate.js";
import { normalizeZero } from "../easing.js";
import type { FrameTarget } from "../runtime.js";
import {
  DEFAULT_VIDEO_MAX_CANVAS_BYTES,
  DEFAULT_VIDEO_MAX_EDGE_PX,
  DEFAULT_VIDEO_MAX_FPS,
  DEFAULT_VIDEO_MIN_EDGE_PX,
  DEFAULT_VIDEO_MIN_FPS,
  VIDEO_CONFIG_KEYS,
} from "../spec.js";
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
} from "../spec.js";

// ---------------------------------------------------------------------------
// Chart preset classification sets
// ---------------------------------------------------------------------------

export const SINGLE_BAR_PRESETS: ReadonlySet<ChartPreset> = new Set([
  "timelineBars",
  "horizontalBars",
]);
export const GROUPED_BAR_PRESETS: ReadonlySet<ChartPreset> = new Set([
  "groupedBars",
  "groupedHorizontalBars",
]);
export const STACKED_BAR_PRESETS: ReadonlySet<ChartPreset> = new Set([
  "stackedTimelineBars",
  "stackedHorizontalBars",
]);
export const SERIES_CAPABLE_PRESETS: ReadonlySet<ChartPreset> = new Set([
  "groupedBars",
  "groupedHorizontalBars",
  "stackedTimelineBars",
  "stackedHorizontalBars",
  "multiScenarioLines",
  "stackedArea",
  "scatter",
  "bubble",
  "xyLines",
]);
export const LINE_DRAW_PRESETS: ReadonlySet<ChartPreset> = new Set([
  "multiScenarioLines",
  "xyLines",
]);
export const GROUPED_OR_STACKED_BAR_PRESETS: ReadonlySet<ChartPreset> = new Set([
  "groupedBars",
  "groupedHorizontalBars",
  "stackedTimelineBars",
  "stackedHorizontalBars",
]);
export const XY_PRESETS: ReadonlySet<ChartPreset> = new Set(["scatter", "bubble"]);
export const POLAR_PRESETS: ReadonlySet<ChartPreset> = new Set(["pie", "donut"]);
export const DRAW_STROKE_MARKS: ReadonlySet<ChartMarkKind> = new Set([
  "referenceLine",
  "categoryLine",
  "growthArrow",
  "lineOverlay",
]);
export const ZOOMABLE_SELECTOR_TYPES: ReadonlySet<TargetSelector["type"]> = new Set([
  "node",
  "span",
  "chart",
  "sankeyPath",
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

export function assertExhaustive(value: never, context: string): never {
  throw new F10Error("INVALID_VALUE", `unexpected ${context}: ${formatUnknownValue(value)}`);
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
    case "sankeyPath": {
      const hops = selector.nodes
        .map((n) => ("nodeId" in n ? JSON.stringify(n.nodeId) : `label=${JSON.stringify(n.label)}`))
        .join("->");
      return `${selector.id}.sankeyPath(${hops})`;
    }
    default:
      return assertExhaustive(selector, "TargetSelector");
  }
}

export function describeAction(action: ActionSpec): string {
  if (action.target !== undefined) {
    return `${action.effect}(${describeTargetSelector(action.target)})`;
  }
  if ("targets" in action && action.targets !== undefined) {
    return `${action.effect}([${action.targets.map(describeTargetSelector).join(", ")}])`;
  }
  if ("rect" in action && action.rect !== undefined) {
    return `${action.effect}(rect:${action.rect.x},${action.rect.y},${action.rect.width}x${action.rect.height})`;
  }
  return action.effect;
}

// ---------------------------------------------------------------------------
// Resolved intermediate representations consumed by timeline & audit
// ---------------------------------------------------------------------------

export interface ResolvedSingleTargetResult {
  readonly ok: true;
  readonly frameTarget: FrameTarget;
  /** Owning top-level named node (e.g., the chart/table/list/diagram, the node itself, or nearest named ancestor for spans). */
  readonly ownerNode?: NodeTargetInfo;
  /** Resolved `SpanTargetInfo` when targeting an inline `span`. */
  readonly spanInfo?: SpanTargetInfo;
  /** For `diagramConnectorLabel` or `diagramAnchor` with `elementId`, the resolved `NodeTargetInfo`. */
  readonly aliasNode?: NodeTargetInfo;
  /** Original selector type preserved even after `diagramConnectorLabel` / `diagramAnchor` -> `node` normalization. */
  readonly selectorType: Exclude<TargetSelector["type"], "sankeyPath">;
  /** Resolved chart mark kind when targeting a chart `mark`. */
  readonly chartMarkKind?: ChartMarkKind;
  /** Resolved diagram connector info when targeting a diagram connector / bus branch. */
  readonly diagramConnector?: DiagramConnectorTargetInfo;
  /** Resolved bus branch index when targeting `diagramBusBranch`. */
  readonly diagramBranchIndex?: number;
  /** Resolved diagram anchor name when targeting `diagramAnchor`. */
  readonly diagramAnchorName?: string;
  /** Page-space bounding rect for targets that expose layout geometry (`node`, `span`, `chart` without explicit `part`, `diagramAnchor`, `table*`, `listItem`, `diagramConnectorLabel`, `svgElement`). */
  readonly rect?: Rect;
}

export interface ResolvedSankeyPathTargetResult {
  readonly ok: true;
  readonly selectorType: "sankeyPath";
  readonly ownerNode: NodeTargetInfo;
  readonly nodeIds: readonly string[];
  readonly pathTargets: readonly Extract<FrameTarget, { readonly type: "chart" }>[];
  readonly rect?: Rect;
}

export type ResolvedTargetResult = ResolvedSingleTargetResult | ResolvedSankeyPathTargetResult;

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
  readonly targetIndex: number;
  readonly chartPreset?: ChartPreset;
  readonly chartMarkKind?: ChartMarkKind;
  readonly sankeyPathHopIndex?: number;
}

export interface AutoConnectorLabelEntry {
  readonly frameTarget: FrameTarget;
  readonly targetKey: string;
  readonly ownerNodeId: string;
  readonly labelElementId?: string;
  readonly staggerSlot: number;
}

export interface AutoChartMarkEntry {
  readonly frameTarget: FrameTarget;
  readonly targetKey: string;
  readonly ownerNodeId: string;
  readonly targetIndex: number;
}

export interface StackedCategoryOwnerEntry {
  readonly ownerNodeId: string;
  readonly targetIndex: number;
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
   * paired with their parent owner & stagger slot, filtered later to exclude labels with explicit entrances.
   */
  readonly autoConnectorLabels: readonly AutoConnectorLabelEntry[];
  /**
   * Populated for whole-chart `revealChart`: every authored mark in `chart.marks`,
   * filtered during timing & evaluation to yield to any overlapping explicit entrance.
   */
  readonly autoChartMarks: readonly AutoChartMarkEntry[];
  /** Whole-chart `revealChart` with `order: "series"` on stacked bar presets (owns StackCategory totals/separators). */
  readonly stackedCategoryOwners: readonly StackedCategoryOwnerEntry[];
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
// Rect union & VideoConfig validation
// ---------------------------------------------------------------------------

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

export { VIDEO_CONFIG_KEYS };

type VideoConfigValidationResult =
  | { readonly ok: true; readonly video: VideoConfig }
  | { readonly ok: false; readonly messages: readonly string[] };

function validateVideoConfigValues(
  rawWidth: unknown,
  rawHeight: unknown,
  rawFps: unknown,
  prefix: string,
): VideoConfigValidationResult {
  const messages: string[] = [];

  const widthValid =
    typeof rawWidth === "number" &&
    Number.isSafeInteger(rawWidth) &&
    rawWidth >= DEFAULT_VIDEO_MIN_EDGE_PX &&
    rawWidth <= DEFAULT_VIDEO_MAX_EDGE_PX &&
    rawWidth % 2 === 0;
  if (!widthValid) {
    messages.push(
      `${prefix}.widthPx (${formatUnknownValue(rawWidth)}) must be an even integer in [${DEFAULT_VIDEO_MIN_EDGE_PX}, ${DEFAULT_VIDEO_MAX_EDGE_PX}]`,
    );
  }

  const heightValid =
    typeof rawHeight === "number" &&
    Number.isSafeInteger(rawHeight) &&
    rawHeight >= DEFAULT_VIDEO_MIN_EDGE_PX &&
    rawHeight <= DEFAULT_VIDEO_MAX_EDGE_PX &&
    rawHeight % 2 === 0;
  if (!heightValid) {
    messages.push(
      `${prefix}.heightPx (${formatUnknownValue(rawHeight)}) must be an even integer in [${DEFAULT_VIDEO_MIN_EDGE_PX}, ${DEFAULT_VIDEO_MAX_EDGE_PX}]`,
    );
  }

  if (
    widthValid &&
    heightValid &&
    typeof rawWidth === "number" &&
    typeof rawHeight === "number" &&
    rawWidth * rawHeight * 4 > DEFAULT_VIDEO_MAX_CANVAS_BYTES
  ) {
    messages.push(
      `${prefix} canvas (${rawWidth}x${rawHeight}) exceeds maximum RGBA8 budget (${DEFAULT_VIDEO_MAX_CANVAS_BYTES} bytes)`,
    );
  }

  const fpsValid =
    typeof rawFps === "number" &&
    Number.isSafeInteger(rawFps) &&
    rawFps >= DEFAULT_VIDEO_MIN_FPS &&
    rawFps <= DEFAULT_VIDEO_MAX_FPS;
  if (!fpsValid) {
    messages.push(
      `${prefix}.fps (${formatUnknownValue(rawFps)}) must be an integer in [${DEFAULT_VIDEO_MIN_FPS}, ${DEFAULT_VIDEO_MAX_FPS}]`,
    );
  }

  if (
    messages.length === 0 &&
    typeof rawWidth === "number" &&
    typeof rawHeight === "number" &&
    typeof rawFps === "number"
  ) {
    return {
      ok: true,
      video: {
        widthPx: rawWidth,
        heightPx: rawHeight,
        fps: rawFps,
      },
    };
  }

  return { ok: false, messages };
}

export function validateVideoConfig(video: VideoConfig): readonly VideoAuditDiagnostic[] {
  const res = validateVideoConfigValues(video.widthPx, video.heightPx, video.fps, "video");
  if (res.ok) {
    return [];
  }
  return res.messages.map((message) => ({
    code: "INVALID_VIDEO_CONFIG" as const,
    severity: "error" as const,
    message,
  }));
}

/** @internal */
export function assertValidVideoConfig(video: unknown, context = "video"): VideoConfig {
  assertObjectWithKeys(video, VIDEO_CONFIG_KEYS, "VideoConfig", context);
  const res = validateVideoConfigValues(
    getOwnProperty(video, "widthPx"),
    getOwnProperty(video, "heightPx"),
    getOwnProperty(video, "fps"),
    context,
  );
  if (!res.ok) {
    throw new F10Error("INVALID_VALUE", res.messages.join("; "));
  }
  return res.video;
}
