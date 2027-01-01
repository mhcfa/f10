import type { ChartPreset, ChartTargets, DocumentTargets, Rect } from "../../audit.js";
import { F10Error } from "../../errors.js";
import { normalizeZero } from "../easing.js";
import { frameTargetKey, frameTargetsOverlapForEntrance } from "../resolver/index.js";
import type {
  ResolvedActionEntry,
  ResolvedScenePlan,
  ResolvedTargetResult,
} from "../resolver/index.js";
import type { EmphasisBox, FrameState, FrameTarget, TransitionSpec } from "../runtime.js";
import type {
  BeatDurationInput,
  EmphasisFillBlend,
  EmphasisStyle,
  SolvedScene,
  StoryboardSpec,
  VideoConfig,
} from "../spec.js";

export interface SolveVideoTimelineInput {
  readonly storyboard: StoryboardSpec;
  readonly targets: DocumentTargets;
  readonly video: VideoConfig;
  readonly beatDurations?: BeatDurationInput;
}

export type RenderUnit =
  | {
      readonly type: "frame";
      readonly page: number;
      readonly pageId: string;
      readonly sceneIndex: number;
      readonly state: FrameState;
    }
  | {
      readonly type: "transition";
      readonly fromPage: number;
      readonly fromPageId: string;
      readonly fromSceneIndex: number;
      readonly toPage: number;
      readonly toPageId: string;
      readonly toSceneIndex: number;
      readonly transition: TransitionSpec;
    };

export interface FrameRun {
  readonly startFrame: number;
  readonly repeatCount: number;
  readonly isStaticHold: boolean;
  readonly unit: RenderUnit;
}

export interface SolvedVideoTimeline {
  readonly video: VideoConfig;
  readonly totalFrames: number;
  readonly durationSec: number;
  readonly scenes: readonly SolvedScene[];
  readonly renderPlan: readonly FrameRun[];
  readonly uniqueRenderUnits: number;
  readonly activeFrames: number;
  readonly staticHoldFrames: number;
  readonly transitionFrames: number;
  stateAt(frame: number): RenderUnit;
}

export const TIMING_EPS_SEC = 1e-6;
export const WEIGHT_UNIT_EPS = 1e-12;
export const CHART_OPACITY_EPS = 1e-6;
export const RECT_CONTAIN_EPS_PT = 1e-3;

export function assertExhaustive(value: never, context: string): never {
  throw new F10Error("INVALID_VALUE", `unexpected ${context}: ${String(value)}`);
}

// ---------------------------------------------------------------------------
// Shared `revealChart` timing & auto-mark ownership helpers (Pass 1 & Pass 2)
// ---------------------------------------------------------------------------

export function isAutoChartMarkOwned(
  autoMark: { readonly frameTarget: FrameTarget },
  resolvedPlan: ResolvedScenePlan,
): boolean {
  return !resolvedPlan.explicitEntranceTargets.some((et) =>
    frameTargetsOverlapForEntrance(autoMark.frameTarget, et, resolvedPlan.nodeById),
  );
}

export interface WholeSankeyTiming {
  readonly stageWindow: (stageIndex: number) => { readonly start: number; readonly end: number };
  readonly linkWindow: (
    sourceId: string,
    targetId: string,
  ) => { readonly start: number; readonly end: number };
  readonly maxEndSec: number;
}

export function createWholeSankeyTiming(
  chart: ChartTargets,
  tStart: number,
  stageDur: number,
  flowGap: number,
): WholeSankeyTiming {
  const stages = chart.sankeyStages ?? [];
  const nodeToStage = new Map<string, number>();
  let maxStageIndex = 0;
  for (const st of stages) {
    if (st.stageIndex > maxStageIndex) {
      maxStageIndex = st.stageIndex;
    }
    for (const nodeId of st.nodeIds) {
      nodeToStage.set(nodeId, st.stageIndex);
    }
  }
  const step = stageDur + flowGap;
  const stageWindow = (stageIndex: number): { readonly start: number; readonly end: number } => {
    const start = normalizeZero(tStart + stageIndex * step);
    const end = normalizeZero(start + stageDur);
    return { start, end };
  };
  const linkWindow = (
    sourceId: string,
    targetId: string,
  ): { readonly start: number; readonly end: number } => {
    const srcStage = nodeToStage.get(sourceId) ?? 0;
    const dstStage = nodeToStage.get(targetId) ?? srcStage + 1;
    return {
      start: stageWindow(srcStage).end,
      end: stageWindow(dstStage).start,
    };
  };
  const maxEndSec =
    stages.length > 0 ? stageWindow(maxStageIndex).end : normalizeZero(tStart + stageDur);
  return { stageWindow, linkWindow, maxEndSec };
}

// ---------------------------------------------------------------------------
// Beat duration lookup (prototype-safe)
// ---------------------------------------------------------------------------

export function lookupBeatDuration(
  beatDurations: BeatDurationInput | undefined,
  sceneIndex: number,
  beatIndex: number,
  key: string,
): number | undefined {
  if (beatDurations === undefined) {
    return undefined;
  }
  if (Array.isArray(beatDurations)) {
    const row: unknown = beatDurations[sceneIndex];
    if (!Array.isArray(row)) {
      return undefined;
    }
    const val: unknown = row[beatIndex];
    return typeof val === "number" ? val : undefined;
  }
  if (beatDurations instanceof Map) {
    const val: unknown = beatDurations.get(key);
    return typeof val === "number" ? val : undefined;
  }
  if (typeof beatDurations === "object" && beatDurations !== null) {
    if (!Object.hasOwn(beatDurations, key)) {
      return undefined;
    }
    const val: unknown = Reflect.get(beatDurations, key);
    return typeof val === "number" ? val : undefined;
  }
  return undefined;
}

// ---------------------------------------------------------------------------
// Timed internal scene representations
// ---------------------------------------------------------------------------

export interface SpotlightTimingBase {
  readonly beatIndex: number;
  readonly actionIndex: number;
  readonly cohortKey: string;
  readonly dimOpacity: number;
  readonly tStart: number;
  readonly rampInSec: number;
  readonly releaseDurationSec: number;
  readonly relStart: number;
  readonly relEnd: number;
}

export interface TimedSpotlightAction extends SpotlightTimingBase {
  readonly target: FrameTarget;
  readonly targetKey: string;
  readonly ownerNodeId: string;
  readonly isMarkHighlight: boolean;
  readonly diagramAnchorName?: string;
  readonly effectiveRampInSec: number;
}

export interface TimedPageSpotlightAction extends SpotlightTimingBase {
  readonly region: EmphasisBox["region"];
  readonly cutoutKey: string;
  readonly padding: number;
  readonly radius: number;
  readonly effectiveRampInSec: number;
}

export function spotlightCutoutKey(
  region: EmphasisBox["region"],
  padding: number,
  radius: number,
): string {
  const regionPart =
    region.type === "target"
      ? `target:${frameTargetKey(region.target)}`
      : `rect:${region.x},${region.y},${region.width},${region.height}`;
  return `${regionPart}|p=${padding}|r=${radius}`;
}

export interface TimedEmphasisAction {
  readonly beatIndex: number;
  readonly region: EmphasisBox["region"];
  readonly style: EmphasisStyle;
  readonly strokeColor?: string;
  readonly strokeWidth: number;
  readonly fillColor?: string;
  readonly fillBlend: EmphasisFillBlend;
  readonly padding: number;
  readonly radius: number;
  readonly tStart: number;
  readonly drawDurationSec: number;
  readonly relStart: number;
  readonly relEnd: number;
}

export interface TimedRevealChartTarget {
  readonly targetIndex: number;
  readonly ownerNodeId: string;
  readonly preset: ChartPreset;
  readonly isSankeyPath: boolean;
  readonly targetStartSec: number;
  readonly itemDurationSec: number;
  readonly internalStaggerSec: number;
  readonly targetEndSec: number;
  readonly wholeSankeyTiming?: WholeSankeyTiming;
}

export interface TimedEntranceRecord {
  readonly entry: ResolvedActionEntry;
  readonly tStart: number;
  readonly itemDurationSec: number;
  readonly staggerSec: number;
  readonly maxEndSec: number;
  readonly revealChartTargets?: ReadonlyMap<number, TimedRevealChartTarget>;
}

export interface CameraViewport {
  readonly pageW: number;
  readonly pageH: number;
  readonly vpW: number;
  readonly vpH: number;
  readonly restScale: number;
  readonly vwRest: number;
  readonly vhRest: number;
  readonly restX0: number;
  readonly restY0: number;
  readonly restX1: number;
  readonly restY1: number;
}

export interface CameraPose {
  readonly viewX: number;
  readonly viewY: number;
  readonly zoom: number;
}

export interface CameraSegment {
  readonly startSec: number;
  readonly endSec: number;
  readonly fromPose: CameraPose;
  readonly toPose: CameraPose;
}

export interface RawZoomAction {
  readonly beatIndex: number;
  readonly actionIndex: number;
  readonly tStart: number;
  readonly durationSec: number;
  readonly relStart: number;
  readonly relEnd: number;
  readonly targetPose: CameraPose;
}

export interface CompiledSceneEvaluatorData {
  readonly solvedScene: SolvedScene;
  readonly resolvedPlan: ResolvedScenePlan;
  readonly entrances: readonly TimedEntranceRecord[];
  readonly chartSpotlightsByNode: ReadonlyMap<string, readonly TimedSpotlightAction[]>;
  readonly tableSpotlightsByNode: ReadonlyMap<string, readonly TimedSpotlightAction[]>;
  readonly listSpotlightsByNode: ReadonlyMap<string, readonly TimedSpotlightAction[]>;
  readonly diagramSpotlightsByNode: ReadonlyMap<string, readonly TimedSpotlightAction[]>;
  readonly diagramAnchorSpotlightsByNode: ReadonlyMap<string, readonly TimedSpotlightAction[]>;
  readonly pageSpotlights: readonly TimedPageSpotlightAction[];
  readonly emphasisBoxes: readonly TimedEmphasisAction[];
  readonly cameraViewport?: CameraViewport;
  readonly cameraSegments: readonly CameraSegment[];
}

export function computeUnionRect(resolvedList: readonly ResolvedTargetResult[]): Rect | undefined {
  let minX = Number.POSITIVE_INFINITY;
  let minY = Number.POSITIVE_INFINITY;
  let maxX = Number.NEGATIVE_INFINITY;
  let maxY = Number.NEGATIVE_INFINITY;
  for (const rt of resolvedList) {
    const r = rt.rect;
    if (r === undefined) {
      return undefined;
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
    !Number.isFinite(maxY)
  ) {
    return undefined;
  }
  return {
    x: normalizeZero(minX),
    y: normalizeZero(minY),
    width: normalizeZero(Math.max(0, maxX - minX)),
    height: normalizeZero(Math.max(0, maxY - minY)),
  };
}
