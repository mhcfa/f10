/**
 * Audio-driven constant-frame-rate (CFR) timeline solver, 7-action kinematics,
 * zero-flash spotlight cross-fading, piecewise continuous camera framing,
 * cross-page transition composition, and contiguous `(RenderUnit, repeatCount)`
 * run-length deduplication.
 */

import type {
  ChartPreset,
  ChartTarget,
  ChartTargets,
  DiagramTargets,
  NodeTargetInfo,
  Rect,
  Size,
  SpanTargetInfo,
} from "../audit.js";
import { F10Error } from "../errors.js";
import { clamp01, easeInOutCubic, easeOutCubic, lateFade, lerp, normalizeZero } from "./easing.js";
import { beatKey, estimateSpeechDurationSec, resolveBeatSpeech } from "./pronunciation.js";
import {
  STACKED_BAR_PRESETS,
  actionResolvedTargets,
  chartTargetKey,
  computeRectsUnion,
  frameTargetKey,
  frameTargetsOverlapForEntrance,
  resolveStoryboard,
} from "./resolver.js";
import type {
  ResolvedActionEntry,
  ResolvedScenePlan,
  ResolvedStoryboardResult,
  ResolvedTargetResult,
} from "./resolver.js";
import type {
  CameraRect,
  CameraSpec,
  ChartPart,
  ChartRole,
  EmphasisBox,
  EmphasisFillBlend,
  EmphasisStyle,
  FrameState,
  FrameTarget,
  SpotlightCutout,
  SpotlightSpec,
  StrokeReveal,
  TargetOverride,
  Transform2D,
  TransformAnchor,
  TransitionSpec,
  WipeReveal,
} from "./runtime.js";
import {
  DEFAULT_ATTENTION_RAMP_IN_SEC,
  DEFAULT_BEAT_PAUSE_SEC,
  DEFAULT_DIM_OPACITY,
  DEFAULT_DRAW_DURATION_SEC,
  DEFAULT_DRAW_STAGGER_SEC,
  DEFAULT_EMPHASIS_COLOR,
  DEFAULT_EMPHASIS_DRAW_DURATION_SEC,
  DEFAULT_EMPHASIS_PADDING,
  DEFAULT_EMPHASIS_RADIUS,
  DEFAULT_EMPHASIS_STROKE_WIDTH,
  DEFAULT_EMPHASIS_WASH_COLOR,
  DEFAULT_RELEASE_DURATION_SEC,
  DEFAULT_REVEAL_CHART_TIMING,
  DEFAULT_REVEAL_DISTANCE_PT,
  DEFAULT_REVEAL_DURATION_SEC,
  DEFAULT_REVEAL_STAGGER_SEC,
  DEFAULT_REVEAL_ROWS_DISTANCE_PT,
  DEFAULT_REVEAL_ROWS_DURATION_SEC,
  DEFAULT_REVEAL_ROWS_STAGGER_SEC,
  DEFAULT_SCENE_END_PAUSE_SEC,
  DEFAULT_SPAN_EMPHASIS_PADDING,
  DEFAULT_SPAN_EMPHASIS_RADIUS,
  DEFAULT_SPAN_UNDERLINE_PADDING,
  DEFAULT_TRANSITION_DURATION_SEC,
  DEFAULT_VOICE_SPEED,
  DEFAULT_ZOOM_DURATION_SEC,
  DEFAULT_ZOOM_MAX_ZOOM,
  DEFAULT_ZOOM_PADDING_PT,
} from "./spec.js";
import type {
  AttentionUntil,
  BeatDurationInput,
  FrameRun,
  RenderUnit,
  SceneTransitionSpec,
  SolveVideoTimelineInput,
  SolvedBeat,
  SolvedScene,
  SolvedVideoTimeline,
  StoryboardSpec,
  VideoAuditDiagnostic,
  VideoConfig,
} from "./spec.js";

export { beatKey };

const TIMING_EPS_SEC = 1e-6;
const WEIGHT_UNIT_EPS = 1e-12;
const CHART_OPACITY_EPS = 1e-6;
const RECT_CONTAIN_EPS_PT = 1e-3;

function assertExhaustive(value: never, context: string): never {
  throw new F10Error("INVALID_VALUE", `unexpected ${context}: ${String(value)}`);
}

// ---------------------------------------------------------------------------
// Shared `revealChart` timing & auto-mark ownership helpers (Pass 1 & Pass 2)
// ---------------------------------------------------------------------------

function isAutoChartMarkOwned(
  autoMark: { readonly frameTarget: FrameTarget },
  resolvedPlan: ResolvedScenePlan,
): boolean {
  return !resolvedPlan.explicitEntranceTargets.some((et) =>
    frameTargetsOverlapForEntrance(autoMark.frameTarget, et, resolvedPlan.nodeById),
  );
}

interface WholeSankeyTiming {
  readonly stageWindow: (stageIndex: number) => { readonly start: number; readonly end: number };
  readonly linkWindow: (
    sourceId: string,
    targetId: string,
  ) => { readonly start: number; readonly end: number };
  readonly maxEndSec: number;
}

function createWholeSankeyTiming(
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

function lookupBeatDuration(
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

function resolveVoiceSpeed(storyboard: StoryboardSpec): number {
  const voice = storyboard.voice;
  if (voice === undefined || voice.provider === "prerecorded") {
    return DEFAULT_VOICE_SPEED;
  }
  return voice.speed ?? DEFAULT_VOICE_SPEED;
}

// ---------------------------------------------------------------------------
// Timed internal scene representations
// ---------------------------------------------------------------------------

interface SpotlightTimingBase {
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

interface TimedSpotlightAction extends SpotlightTimingBase {
  readonly target: FrameTarget;
  readonly targetKey: string;
  readonly ownerNodeId: string;
  readonly isMarkHighlight: boolean;
  readonly diagramAnchorName?: string;
  readonly effectiveRampInSec: number;
}

interface TimedPageSpotlightAction extends SpotlightTimingBase {
  readonly region: EmphasisBox["region"];
  readonly cutoutKey: string;
  readonly padding: number;
  readonly radius: number;
  readonly effectiveRampInSec: number;
}

function spotlightCutoutKey(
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

interface TimedEmphasisAction {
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

interface TimedRevealChartTarget {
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

interface TimedEntranceRecord {
  readonly entry: ResolvedActionEntry;
  readonly tStart: number;
  readonly itemDurationSec: number;
  readonly staggerSec: number;
  readonly maxEndSec: number;
  readonly revealChartTargets?: ReadonlyMap<number, TimedRevealChartTarget>;
}

interface CameraViewport {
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

interface CameraPose {
  readonly viewX: number;
  readonly viewY: number;
  readonly zoom: number;
}

interface CameraSegment {
  readonly startSec: number;
  readonly endSec: number;
  readonly fromPose: CameraPose;
  readonly toPose: CameraPose;
}

interface RawZoomAction {
  readonly beatIndex: number;
  readonly actionIndex: number;
  readonly tStart: number;
  readonly durationSec: number;
  readonly relStart: number;
  readonly relEnd: number;
  readonly targetPose: CameraPose;
}

interface CompiledSceneEvaluatorData {
  readonly solvedScene: SolvedScene;
  readonly resolvedPlan: ResolvedScenePlan;
  readonly entrances: readonly TimedEntranceRecord[];
  readonly chartSpotlightsByNode: ReadonlyMap<string, readonly TimedSpotlightAction[]>;
  readonly tableRowSpotlightsByNode: ReadonlyMap<string, readonly TimedSpotlightAction[]>;
  readonly tableColSpotlightsByNode: ReadonlyMap<string, readonly TimedSpotlightAction[]>;
  readonly listSpotlightsByNode: ReadonlyMap<string, readonly TimedSpotlightAction[]>;
  readonly diagramSpotlightsByNode: ReadonlyMap<string, readonly TimedSpotlightAction[]>;
  readonly diagramAnchorSpotlightsByNode: ReadonlyMap<string, readonly TimedSpotlightAction[]>;
  readonly pageSpotlights: readonly TimedPageSpotlightAction[];
  readonly emphasisBoxes: readonly TimedEmphasisAction[];
  readonly cameraViewport?: CameraViewport;
  readonly cameraSegments: readonly CameraSegment[];
}

// ---------------------------------------------------------------------------
// Camera framing & piecewise continuous camera choreography
// ---------------------------------------------------------------------------

function computeUnionRect(resolvedList: readonly ResolvedTargetResult[]): Rect | undefined {
  let minX = Number.POSITIVE_INFINITY;
  let minY = Number.POSITIVE_INFINITY;
  let maxX = Number.NEGATIVE_INFINITY;
  let maxY = Number.NEGATIVE_INFINITY;
  for (const rt of resolvedList) {
    if (rt.selectorType === "sankeyPath") {
      return undefined;
    }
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

function createCameraViewport(
  pageSize: Size,
  vpW: number,
  vpH: number,
): CameraViewport | undefined {
  const pageW = pageSize.width;
  const pageH = pageSize.height;
  if (
    !Number.isFinite(pageW) ||
    !Number.isFinite(pageH) ||
    pageW <= 0 ||
    pageH <= 0 ||
    !Number.isFinite(vpW) ||
    !Number.isFinite(vpH) ||
    vpW <= 0 ||
    vpH <= 0
  ) {
    return undefined;
  }
  const scaleX = vpW / pageW;
  const scaleY = vpH / pageH;
  const restScale = Math.min(scaleX, scaleY);
  if (!Number.isFinite(restScale) || restScale <= 0) {
    return undefined;
  }
  const vwRest = scaleX <= scaleY ? pageW : vpW / restScale;
  const vhRest = scaleY <= scaleX ? pageH : vpH / restScale;
  const restX0 = scaleX <= scaleY ? 0 : normalizeZero(Math.min(0, (pageW - vwRest) * 0.5));
  const restY0 = scaleY <= scaleX ? 0 : normalizeZero(Math.min(0, (pageH - vhRest) * 0.5));
  const restX1 = scaleX <= scaleY ? pageW : normalizeZero(pageW - restX0);
  const restY1 = scaleY <= scaleX ? pageH : normalizeZero(pageH - restY0);
  return {
    pageW,
    pageH,
    vpW,
    vpH,
    restScale,
    vwRest,
    vhRest,
    restX0,
    restY0,
    restX1,
    restY1,
  };
}

function restingCameraPose(vp: CameraViewport): CameraPose {
  return {
    viewX: vp.restX0,
    viewY: vp.restY0,
    zoom: 1,
  };
}

function cameraPosesEqual(a: CameraPose, b: CameraPose): boolean {
  return a.viewX === b.viewX && a.viewY === b.viewY && a.zoom === b.zoom;
}

function clampSettledCameraPose(
  cx: number,
  cy: number,
  rawZoom: number,
  vp: CameraViewport,
): CameraPose {
  const zoom = rawZoom <= 1 + 1e-9 ? 1 : rawZoom;
  if (zoom === 1) {
    return restingCameraPose(vp);
  }
  const vw = vp.vwRest / zoom;
  const vh = vp.vhRest / zoom;
  const viewX =
    vw >= vp.pageW ? (vp.pageW - vw) * 0.5 : Math.min(Math.max(0, cx - vw * 0.5), vp.pageW - vw);
  const viewY =
    vh >= vp.pageH ? (vp.pageH - vh) * 0.5 : Math.min(Math.max(0, cy - vh * 0.5), vp.pageH - vh);
  return {
    viewX: normalizeZero(viewX),
    viewY: normalizeZero(viewY),
    zoom: normalizeZero(zoom),
  };
}

function cameraPoseToRect(pose: CameraPose, vp: CameraViewport): CameraRect {
  if (pose.zoom <= 1 + 1e-9) {
    return {
      x: 0,
      y: 0,
      width: normalizeZero(vp.pageW),
      height: normalizeZero(vp.pageH),
    };
  }
  const width = normalizeZero(vp.vwRest / pose.zoom);
  const height = normalizeZero(vp.vhRest / pose.zoom);
  return {
    x: normalizeZero(pose.viewX),
    y: normalizeZero(pose.viewY),
    width,
    height,
  };
}

function computeZoomTargetPose(
  vp: CameraViewport,
  targetRect: Rect,
  paddingPt: number,
  maxZoom: number,
): CameraPose {
  const px0 = Math.max(0, targetRect.x - paddingPt);
  const py0 = Math.max(0, targetRect.y - paddingPt);
  const px1 = Math.min(vp.pageW, targetRect.x + targetRect.width + paddingPt);
  const py1 = Math.min(vp.pageH, targetRect.y + targetRect.height + paddingPt);
  const pw = px1 - px0;
  const ph = py1 - py0;
  if (!Number.isFinite(pw) || !Number.isFinite(ph) || pw <= 0 || ph <= 0) {
    return restingCameraPose(vp);
  }

  const pcx = (px0 + px1) * 0.5;
  const pcy = (py0 + py1) * 0.5;
  const effScaleRaw = Math.min(vp.vpW / pw, vp.vpH / ph);
  const zoomRaw = effScaleRaw / vp.restScale;
  const zoom = Math.min(maxZoom, Math.max(1, zoomRaw));
  if (!Number.isFinite(zoom) || zoom <= 1 + 1e-9) {
    return restingCameraPose(vp);
  }

  return clampSettledCameraPose(pcx, pcy, zoom, vp);
}

function interpolateCameraPose(
  a: CameraPose,
  b: CameraPose,
  e: number,
  vp: CameraViewport,
): CameraPose {
  const maxZoom = Math.max(a.zoom, b.zoom);
  let zoom: number;
  let alpha: number;
  if (Math.abs(b.zoom - a.zoom) <= 1e-12 * maxZoom) {
    zoom = a.zoom;
    alpha = e;
  } else {
    const logRatio = Math.log(b.zoom / a.zoom);
    zoom = a.zoom * Math.exp(e * logRatio);
    alpha = Math.abs(logRatio) <= 1e-7 ? e : Math.expm1(-e * logRatio) / Math.expm1(-logRatio);
  }
  if (zoom <= 1 + 1e-9) {
    return restingCameraPose(vp);
  }
  const vw = vp.vwRest / zoom;
  const vh = vp.vhRest / zoom;
  const maxVx = Math.max(vp.restX0, vp.restX1 - vw);
  const maxVy = Math.max(vp.restY0, vp.restY1 - vh);
  const viewX = Math.min(Math.max(vp.restX0, lerp(a.viewX, b.viewX, alpha)), maxVx);
  const viewY = Math.min(Math.max(vp.restY0, lerp(a.viewY, b.viewY, alpha)), maxVy);
  return {
    viewX: normalizeZero(viewX),
    viewY: normalizeZero(viewY),
    zoom: normalizeZero(zoom),
  };
}

function evaluateCameraSegments(
  segments: readonly CameraSegment[],
  vp: CameraViewport,
  t: number,
): CameraPose {
  let active: CameraSegment | undefined;
  for (let i = segments.length - 1; i >= 0; i -= 1) {
    const seg = segments[i];
    if (seg !== undefined && seg.startSec <= t + TIMING_EPS_SEC) {
      active = seg;
      break;
    }
  }
  if (active === undefined) {
    return restingCameraPose(vp);
  }
  if (t >= active.endSec - TIMING_EPS_SEC) {
    return active.toPose;
  }
  if (t <= active.startSec + TIMING_EPS_SEC) {
    return active.fromPose;
  }
  const span = active.endSec - active.startSec;
  if (span <= TIMING_EPS_SEC) {
    return active.toPose;
  }
  const u = clamp01((t - active.startSec) / span);
  const e = easeInOutCubic(u);
  return interpolateCameraPose(active.fromPose, active.toPose, e, vp);
}

function compileCameraSegments(
  rawZooms: readonly RawZoomAction[],
  vp: CameraViewport,
): readonly CameraSegment[] {
  const activeZooms = rawZooms
    .filter((z) => !(Number.isFinite(z.relStart) && z.tStart >= z.relEnd - TIMING_EPS_SEC))
    .toSorted(
      (a, b) => a.tStart - b.tStart || a.beatIndex - b.beatIndex || a.actionIndex - b.actionIndex,
    );

  const restPose = restingCameraPose(vp);
  const segments: CameraSegment[] = [];
  const pushSegment = (
    segStart: number,
    segEnd: number,
    toPose: CameraPose,
    explicitFromPose?: CameraPose,
  ): void => {
    while (segments.length > 0) {
      const last = segments[segments.length - 1];
      if (last !== undefined && last.startSec >= segStart - TIMING_EPS_SEC) {
        segments.pop();
      } else {
        break;
      }
    }
    const fromPose = explicitFromPose ?? evaluateCameraSegments(segments, vp, segStart);
    if (!cameraPosesEqual(fromPose, toPose)) {
      segments.push({
        startSec: normalizeZero(segStart),
        endSec: normalizeZero(Math.max(segStart, segEnd)),
        fromPose,
        toPose,
      });
    }
  };

  for (const z of activeZooms) {
    const effRelStart = Number.isFinite(z.relStart)
      ? Math.max(z.tStart, z.relStart)
      : Number.POSITIVE_INFINITY;
    if (
      z.durationSec === 0 &&
      Number.isFinite(effRelStart) &&
      effRelStart <= z.tStart + TIMING_EPS_SEC
    ) {
      if (!cameraPosesEqual(z.targetPose, restPose)) {
        pushSegment(z.tStart, z.relEnd, restPose, z.targetPose);
      } else {
        pushSegment(z.tStart, z.tStart, restPose);
      }
    } else {
      pushSegment(z.tStart, z.tStart + z.durationSec, z.targetPose);
      if (Number.isFinite(effRelStart)) {
        pushSegment(effRelStart, z.relEnd, restPose);
      }
    }
  }

  return segments;
}

// ---------------------------------------------------------------------------
// Attention weight & spotlight cross-fade math (Decision 6)
// ---------------------------------------------------------------------------

function computeReleaseWindow(
  until: AttentionUntil,
  beatIndex: number,
  tStart: number,
  releaseDurationSec: number,
  beatByIndex: ReadonlyMap<number, SolvedBeat>,
  totalBeats: number,
  transitionStartSec: number,
): { readonly relStart: number; readonly relEnd: number } {
  if (until === "sceneEnd") {
    return { relStart: Number.POSITIVE_INFINITY, relEnd: Number.POSITIVE_INFINITY };
  }
  if (beatIndex < totalBeats - 1) {
    const nextBeat = beatByIndex.get(beatIndex + 1);
    const relStart = nextBeat !== undefined ? nextBeat.startSec : transitionStartSec;
    const relEnd = Math.min(relStart + releaseDurationSec, transitionStartSec);
    return { relStart, relEnd };
  }
  const relEnd = transitionStartSec;
  const relStart = Math.max(tStart, relEnd - releaseDurationSec);
  return { relStart, relEnd };
}

interface CoupledSpotlightEntry<T extends SpotlightTimingBase> {
  readonly action: T & { readonly effectiveRampInSec: number };
  readonly coupledToOutgoing: boolean;
}

function coupleConsecutiveSpotlights<T extends SpotlightTimingBase>(
  rawList: readonly T[],
): readonly CoupledSpotlightEntry<T>[] {
  const ordered = rawList.toSorted(
    (a, b) => a.tStart - b.tStart || a.beatIndex - b.beatIndex || a.actionIndex - b.actionIndex,
  );
  const out: CoupledSpotlightEntry<T>[] = [];
  for (let i = 0; i < ordered.length; i += 1) {
    const cur = ordered[i];
    if (cur === undefined) {
      continue;
    }
    let effectiveRampInSec = cur.rampInSec;
    let coupledToOutgoing = false;
    // Choose the latest chronologically earlier releasing entry (either `until: "nextBeat"` or
    // `untilAt`) whose `[prev.relStart, prev.relEnd)` window contains `cur.tStart`.
    for (let j = i - 1; j >= 0; j -= 1) {
      const prev = ordered[j];
      if (
        prev === undefined ||
        prev.tStart >= cur.tStart - TIMING_EPS_SEC ||
        !Number.isFinite(prev.relStart)
      ) {
        continue;
      }
      if (
        cur.tStart >= prev.relStart - TIMING_EPS_SEC &&
        cur.tStart < prev.relEnd - TIMING_EPS_SEC
      ) {
        effectiveRampInSec = Math.max(0, prev.relEnd - cur.tStart);
        coupledToOutgoing = true;
        break;
      }
    }
    out.push({ action: { ...cur, effectiveRampInSec }, coupledToOutgoing });
  }
  return out;
}

function resolveSpotlightRegionRect(
  region: EmphasisBox["region"],
  nodeById: ReadonlyMap<string, NodeTargetInfo>,
  spanById: ReadonlyMap<string, SpanTargetInfo>,
): Rect | undefined {
  if (region.type === "rect") {
    return { x: region.x, y: region.y, width: region.width, height: region.height };
  }
  if (region.target.type === "node") {
    return nodeById.get(region.target.id)?.rect;
  }
  if (region.target.type === "span") {
    const sp = spanById.get(region.target.id);
    return sp !== undefined ? computeRectsUnion(sp.rects) : undefined;
  }
  if (region.target.type === "svgElement") {
    const owner = nodeById.get(region.target.id);
    if (owner?.detail?.type === "image" && owner.detail.format === "svg") {
      const elemId = region.target.elementId;
      return owner.detail.svgElements?.find((el) => el.id === elemId)?.rect;
    }
    return undefined;
  }
  return undefined;
}

function spotlightCutoutCoversNode(
  region: EmphasisBox["region"],
  padding: number,
  ownerNodeId: string,
  nodeById: ReadonlyMap<string, NodeTargetInfo>,
  spanById: ReadonlyMap<string, SpanTargetInfo>,
): boolean {
  if (
    region.type === "target" &&
    region.target.type === "node" &&
    region.target.id === ownerNodeId
  ) {
    return true;
  }
  const ownerRect = nodeById.get(ownerNodeId)?.rect;
  const cutRect = resolveSpotlightRegionRect(region, nodeById, spanById);
  if (ownerRect === undefined || cutRect === undefined) {
    return false;
  }
  const pad = Math.max(0, padding);
  const cx0 = cutRect.x - pad;
  const cy0 = cutRect.y - pad;
  const cx1 = cutRect.x + cutRect.width + pad;
  const cy1 = cutRect.y + cutRect.height + pad;
  const ox0 = ownerRect.x;
  const oy0 = ownerRect.y;
  const ox1 = ownerRect.x + ownerRect.width;
  const oy1 = ownerRect.y + ownerRect.height;
  return (
    cx0 <= ox0 + RECT_CONTAIN_EPS_PT &&
    cy0 <= oy0 + RECT_CONTAIN_EPS_PT &&
    cx1 >= ox1 - RECT_CONTAIN_EPS_PT &&
    cy1 >= oy1 - RECT_CONTAIN_EPS_PT
  );
}

/**
 * Aligns an incoming sub-target spotlight's ramp-in duration with its enclosing page-level
 * spotlight cutout when the page cutout is cross-fading in against an earlier beat's page cutout.
 */
function coupleSubTargetSpotlightsWithPage(
  subEntries: readonly CoupledSpotlightEntry<Omit<TimedSpotlightAction, "effectiveRampInSec">>[],
  pageEntries: readonly CoupledSpotlightEntry<
    Omit<TimedPageSpotlightAction, "effectiveRampInSec">
  >[],
  nodeById: ReadonlyMap<string, NodeTargetInfo>,
  spanById: ReadonlyMap<string, SpanTargetInfo>,
): readonly TimedSpotlightAction[] {
  return subEntries.map((entry) => {
    const act = entry.action;
    if (entry.coupledToOutgoing) {
      return act;
    }
    for (const pageEntry of pageEntries) {
      if (!pageEntry.coupledToOutgoing) {
        continue;
      }
      const pageAct = pageEntry.action;
      if (
        pageAct.beatIndex === act.beatIndex &&
        Math.abs(pageAct.tStart - act.tStart) <= TIMING_EPS_SEC &&
        spotlightCutoutCoversNode(
          pageAct.region,
          pageAct.padding,
          act.ownerNodeId,
          nodeById,
          spanById,
        )
      ) {
        return { ...act, effectiveRampInSec: pageAct.effectiveRampInSec };
      }
    }
    return act;
  });
}

interface PageSpotlightCoverage {
  /** Sum of active cutout weights covering the node, clamped to `[0, 1]`. */
  readonly cutoutWeight: number;
  /** Effective page-wash visibility over the node: `1 - (1 - cutoutWeight) * W_p * (1 - d_p)`. */
  readonly pageVisibility: number;
}

function evaluateNodePageSpotlightCoverage(
  ownerNodeId: string,
  spotlight: SpotlightSpec | undefined,
  nodeById: ReadonlyMap<string, NodeTargetInfo>,
  spanById: ReadonlyMap<string, SpanTargetInfo>,
): PageSpotlightCoverage | undefined {
  if (spotlight === undefined) {
    return undefined;
  }
  const washOpacity = clamp01(spotlight.opacity ?? 1);
  const dimOpacity = clamp01(spotlight.dimOpacity);
  if (washOpacity <= 0 || dimOpacity >= 1) {
    return undefined;
  }
  let rawWeight = 0;
  for (const cutout of spotlight.cutouts) {
    const w = clamp01(cutout.weight ?? 1);
    if (w <= 0) {
      continue;
    }
    if (
      spotlightCutoutCoversNode(cutout.region, cutout.padding ?? 0, ownerNodeId, nodeById, spanById)
    ) {
      rawWeight += w;
    }
  }
  const cutoutWeight = snapUnitWeight(rawWeight);
  // Only compensate when the node is inside an actively opening or closing cutout (`0 < c < 1`).
  // At `0` the node is outside all cutouts; at `1` the page wash is zero over the node (`V_page = 1`).
  if (cutoutWeight <= 0 || cutoutWeight >= 1) {
    return undefined;
  }
  const pageVisibility = normalizeZero(
    clamp01(1 - (1 - cutoutWeight) * washOpacity * (1 - dimOpacity)),
  );
  return { cutoutWeight, pageVisibility };
}

/**
 * Compensates sub-target peer opacity for concurrent page-spotlight wash so effective ink
 * visibility (`V_page * O_peer`) transitions monotonically between `d_page` and `d_sub` without
 * multiplicative midpoint brightening bumps or dark dips, while remaining continuous across all
 * `(cutoutWeight, W_sub)` boundaries (including `until: "sceneEnd"` under a closing cutout).
 */
function compensatePoolDim(
  pool: PoolDimSummary,
  coverage: PageSpotlightCoverage | undefined,
): number {
  if (coverage === undefined || pool.W <= 0 || pool.effDim >= 1) {
    return pool.dimLevel;
  }
  const { cutoutWeight, pageVisibility } = coverage;
  if (pageVisibility <= 0 || cutoutWeight <= 0 || cutoutWeight >= 1) {
    return pool.dimLevel;
  }
  const dimDrop = 1 - pool.effDim;
  const wCoupled = Math.min(pool.W, cutoutWeight);
  const wExcess = pool.W - wCoupled;
  const coupledFactor = clamp01(1 - (wCoupled * dimDrop) / pageVisibility);
  const excessFactor = 1 - wExcess * dimDrop;
  return normalizeZero(clamp01(coupledFactor * excessFactor));
}

function evaluateAttentionWeight(
  t: number,
  tStart: number,
  rampInSec: number,
  relStart: number,
  relEnd: number,
): number {
  if (t < tStart - TIMING_EPS_SEC) {
    return 0;
  }
  const rampIn =
    rampInSec <= 0 ? 1 : t >= tStart + rampInSec ? 1 : easeInOutCubic((t - tStart) / rampInSec);

  if (!Number.isFinite(relStart)) {
    return rampIn;
  }
  let release: number;
  if (t <= relStart) {
    release = 1;
  } else if (relEnd <= relStart) {
    release = 0;
  } else if (t >= relEnd) {
    release = 0;
  } else {
    release = normalizeZero(1 - easeInOutCubic((t - relStart) / (relEnd - relStart)));
  }

  return normalizeZero(Math.min(rampIn, release));
}

function evaluateEmphasisKinematics(
  t: number,
  tStart: number,
  drawDurationSec: number,
  relStart: number,
  relEnd: number,
): { readonly progress: number; readonly opacity: number } | undefined {
  if (t < tStart - TIMING_EPS_SEC) {
    return undefined;
  }
  const progress =
    drawDurationSec <= 0 || t >= tStart + drawDurationSec
      ? 1
      : normalizeZero(easeOutCubic(clamp01((t - tStart) / drawDurationSec)));

  let opacity: number;
  if (!Number.isFinite(relStart) || t <= relStart) {
    opacity = 1;
  } else if (relEnd <= relStart || t >= relEnd) {
    opacity = 0;
  } else {
    opacity = normalizeZero(1 - easeInOutCubic((t - relStart) / (relEnd - relStart)));
  }

  if (progress <= 0 || opacity <= 0) {
    return undefined;
  }
  return { progress, opacity };
}

function snapUnitWeight(sum: number): number {
  const clamped = clamp01(sum);
  return Math.abs(clamped - 1) <= WEIGHT_UNIT_EPS ? 1 : clamped;
}

interface ActiveSpotlightSample<
  T extends { readonly cohortKey: string; readonly dimOpacity: number } = TimedSpotlightAction,
> {
  readonly act: T;
  readonly w: number;
}

interface PoolDimSummary {
  readonly W: number;
  readonly effDim: number;
  readonly dimLevel: number;
}

function computePoolDim<T extends { readonly cohortKey: string; readonly dimOpacity: number }>(
  samples: readonly ActiveSpotlightSample<T>[],
): PoolDimSummary {
  if (samples.length === 0) {
    return { W: 0, effDim: 1, dimLevel: 1 };
  }
  const byCohort = new Map<string, { maxW: number; sumW: number; sumDimW: number }>();
  for (const { act, w } of samples) {
    const cur = byCohort.get(act.cohortKey);
    if (cur === undefined) {
      byCohort.set(act.cohortKey, { maxW: w, sumW: w, sumDimW: w * act.dimOpacity });
    } else {
      if (w > cur.maxW) {
        cur.maxW = w;
      }
      cur.sumW += w;
      cur.sumDimW += w * act.dimOpacity;
    }
  }
  let totalCohortW = 0;
  let totalCohortDimW = 0;
  for (const c of byCohort.values()) {
    const cohortDim = c.sumW > 0 ? c.sumDimW / c.sumW : 1;
    totalCohortW += c.maxW;
    totalCohortDimW += c.maxW * cohortDim;
  }
  const W = snapUnitWeight(totalCohortW);
  const effDim = normalizeZero(totalCohortW > 0 ? totalCohortDimW / totalCohortW : 1);
  const dimLevel = normalizeZero(1 - W * (1 - effDim));
  return { W, effDim, dimLevel };
}

function computeMembershipShare<
  T extends { readonly cohortKey: string; readonly dimOpacity: number },
>(samples: readonly ActiveSpotlightSample<T>[], W: number, matches: (act: T) => boolean): number {
  if (W <= 0) {
    return 1;
  }
  const maxByCohort = new Map<string, number>();
  for (const { act, w } of samples) {
    if (!matches(act)) {
      continue;
    }
    const prev = maxByCohort.get(act.cohortKey) ?? 0;
    if (w > prev) {
      maxByCohort.set(act.cohortKey, w);
    }
  }
  let mSum = 0;
  for (const cw of maxByCohort.values()) {
    mSum += cw;
  }
  const m = snapUnitWeight(mSum);
  return snapUnitWeight(m / W);
}

// ---------------------------------------------------------------------------
// Per-frame TargetOverride accumulator & merger
// ---------------------------------------------------------------------------

interface MutableOverride {
  readonly target: FrameTarget;
  opacity?: number;
  tx: number;
  ty: number;
  sx: number;
  sy: number;
  anchor?: TransformAnchor;
  hasTransform: boolean;
  wipe?: WipeReveal;
  strokeReveal?: StrokeReveal;
}

class FrameOverrideComposer {
  readonly #map = new Map<string, MutableOverride>();

  #getOrCreate(target: FrameTarget): MutableOverride {
    const key = frameTargetKey(target);
    let entry = this.#map.get(key);
    if (entry === undefined) {
      entry = {
        target,
        tx: 0,
        ty: 0,
        sx: 1,
        sy: 1,
        hasTransform: false,
      };
      this.#map.set(key, entry);
    }
    return entry;
  }

  setOpacity(target: FrameTarget, opacity: number): void {
    const entry = this.#getOrCreate(target);
    entry.opacity = clamp01(opacity);
  }

  multiplyOpacity(target: FrameTarget, factor: number): void {
    const entry = this.#getOrCreate(target);
    const current = entry.opacity ?? 1;
    entry.opacity = clamp01(current * clamp01(factor));
  }

  addTransform(target: FrameTarget, tr: Transform2D): void {
    const entry = this.#getOrCreate(target);
    entry.hasTransform = true;
    if (tr.translateX !== undefined) {
      entry.tx = normalizeZero(entry.tx + tr.translateX);
    }
    if (tr.translateY !== undefined) {
      entry.ty = normalizeZero(entry.ty + tr.translateY);
    }
    if (tr.scaleX !== undefined) {
      entry.sx = normalizeZero(entry.sx * tr.scaleX);
    }
    if (tr.scaleY !== undefined) {
      entry.sy = normalizeZero(entry.sy * tr.scaleY);
    }
    if (tr.anchor !== undefined) {
      // Preserve baseline anchor over default center anchor
      if (entry.anchor === undefined || entry.anchor.type === "center") {
        entry.anchor = tr.anchor;
      }
    }
  }

  setWipe(target: FrameTarget, wipe: WipeReveal): void {
    const entry = this.#getOrCreate(target);
    const progress = normalizeZero(clamp01(wipe.progress));
    if (progress >= 1) {
      entry.wipe = undefined;
      return;
    }
    entry.wipe =
      wipe.bounds === undefined || wipe.bounds === "target"
        ? { progress }
        : { progress, bounds: wipe.bounds };
  }

  setStrokeReveal(target: FrameTarget, sr: StrokeReveal): void {
    const entry = this.#getOrCreate(target);
    entry.strokeReveal = sr;
  }

  /**
   * Emits sorted canonical `TargetOverride[]`, stripping exact resting-state no-ops.
   * Chart opacity overrides are already filtered minimally by the 5-tier chart opacity
   * resolver (`|intended - inherited| > 1e-6`), so explicit `opacity: 1` on `type: "chart"`
   * is preserved verbatim when overriding a dimmed lower tier.
   */
  build(): readonly TargetOverride[] {
    const sortedKeys = [...this.#map.keys()].toSorted((a, b) => (a < b ? -1 : a > b ? 1 : 0));
    const out: TargetOverride[] = [];

    for (const key of sortedKeys) {
      const entry = this.#map.get(key);
      if (entry === undefined) {
        continue;
      }

      const opacity =
        entry.opacity !== undefined && (entry.opacity < 1 || entry.target.type === "chart")
          ? normalizeZero(entry.opacity)
          : undefined;

      let transform: Transform2D | undefined;
      if (entry.hasTransform) {
        const isIdentity = entry.tx === 0 && entry.ty === 0 && entry.sx === 1 && entry.sy === 1;
        if (!isIdentity) {
          transform = {
            ...(entry.tx !== 0 ? { translateX: normalizeZero(entry.tx) } : {}),
            ...(entry.ty !== 0 ? { translateY: normalizeZero(entry.ty) } : {}),
            ...(entry.sx !== 1 ? { scaleX: normalizeZero(entry.sx) } : {}),
            ...(entry.sy !== 1 ? { scaleY: normalizeZero(entry.sy) } : {}),
            ...(entry.anchor !== undefined && entry.anchor.type !== "center"
              ? { anchor: entry.anchor }
              : {}),
          };
        }
      }

      const wipe =
        entry.wipe !== undefined && entry.wipe.progress < 1
          ? entry.wipe.bounds !== undefined && entry.wipe.bounds !== "target"
            ? { progress: normalizeZero(entry.wipe.progress), bounds: entry.wipe.bounds }
            : { progress: normalizeZero(entry.wipe.progress) }
          : undefined;

      const strokeReveal =
        entry.strokeReveal !== undefined && entry.strokeReveal.progress < 1
          ? entry.strokeReveal
          : undefined;

      if (
        opacity === undefined &&
        transform === undefined &&
        wipe === undefined &&
        strokeReveal === undefined
      ) {
        continue;
      }

      out.push({
        target: entry.target,
        ...(opacity !== undefined ? { opacity } : {}),
        ...(transform !== undefined ? { transform } : {}),
        ...(wipe !== undefined ? { wipe } : {}),
        ...(strokeReveal !== undefined ? { strokeReveal } : {}),
      });
    }

    return out;
  }
}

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

interface ChartEntranceState {
  readonly roleFactor: Map<ChartRole, number>;
  readonly targets: Map<string, ChartTarget>;
  readonly wholeFactor: Map<string, number>;
  readonly partFactors: Map<string, Map<ChartPart, number>>;
}

interface ChartSpotlightState {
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

function evaluateChartSpotlightState(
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
function emitChartOpacitiesForNode(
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

// ---------------------------------------------------------------------------
// Per-frame scene evaluation (`stateAt` core)
// ---------------------------------------------------------------------------

function evaluateSceneFrameState(sceneData: CompiledSceneEvaluatorData, t: number): FrameState {
  const composer = new FrameOverrideComposer();
  const { resolvedPlan } = sceneData;

  // Track un-entered non-chart targets (e.g. diagram connector labels) so spotlights never unhide them
  const unenteredKeys = new Set<string>();
  // Per-chart entrance opacity factors (< 1) resolved uniformly in Step 2 via the 5-tier resolver
  const chartEntrances = new Map<string, ChartEntranceState>();

  const getOrCreateChartEntrance = (chartId: string): ChartEntranceState => {
    let state = chartEntrances.get(chartId);
    if (state === undefined) {
      state = {
        roleFactor: new Map(),
        targets: new Map(),
        wholeFactor: new Map(),
        partFactors: new Map(),
      };
      chartEntrances.set(chartId, state);
    }
    return state;
  };

  const recordChartRoleEntrance = (chartId: string, role: ChartRole, factor: number): void => {
    const f = clamp01(factor);
    if (f >= 1) {
      return;
    }
    const state = getOrCreateChartEntrance(chartId);
    const prev = state.roleFactor.get(role);
    state.roleFactor.set(role, prev === undefined ? f : clamp01(prev * f));
  };

  const recordChartEntrance = (
    chartId: string,
    target: ChartTarget,
    part: ChartPart | undefined,
    factor: number,
  ): void => {
    const f = clamp01(factor);
    if (f >= 1) {
      return;
    }
    const state = getOrCreateChartEntrance(chartId);
    const tk = chartTargetKey(target);
    state.targets.set(tk, target);
    if (part === undefined) {
      const prev = state.wholeFactor.get(tk);
      state.wholeFactor.set(tk, prev === undefined ? f : clamp01(prev * f));
    } else {
      let pm = state.partFactors.get(tk);
      if (pm === undefined) {
        pm = new Map<ChartPart, number>();
        state.partFactors.set(tk, pm);
      }
      const prev = pm.get(part);
      pm.set(part, prev === undefined ? f : clamp01(prev * f));
    }
  };

  const markUnentered = (item: {
    readonly frameTarget: FrameTarget;
    readonly targetKey: string;
  }): void => {
    if (item.frameTarget.type === "chart") {
      recordChartEntrance(item.frameTarget.id, item.frameTarget.target, item.frameTarget.part, 0);
    } else if (item.frameTarget.type === "chartRole") {
      recordChartRoleEntrance(item.frameTarget.id, item.frameTarget.role, 0);
    } else {
      composer.multiplyOpacity(item.frameTarget, 0);
    }
    unenteredKeys.add(item.targetKey);
  };

  const applySankeyNodeParts = (cid: string, ct: ChartTarget, u: number, e: number): void => {
    composer.addTransform({ type: "chart", id: cid, target: ct, part: "shape" }, { scaleY: e });
    recordChartEntrance(cid, ct, "shape", e);
    const fade = lateFade(u, 0.5, 1.0);
    recordChartEntrance(cid, ct, "leader", fade);
    recordChartEntrance(cid, ct, "backdrop", fade);
    recordChartEntrance(cid, ct, "label", fade);
  };

  // 1. Evaluate all 4 entrance actions (non-opacity overrides compose directly; chart opacities
  //    record into `chartEntrances` for unified 5-tier emission in Step 2)
  for (const rec of sceneData.entrances) {
    const { entry, tStart, itemDurationSec, staggerSec } = rec;
    const action = entry.action;

    switch (action.effect) {
      case "reveal": {
        const from = action.from ?? "up";
        const dist = from === "none" ? 0 : DEFAULT_REVEAL_DISTANCE_PT;
        for (const item of entry.entranceItems) {
          const itemStart = tStart + item.staggerSlot * staggerSec;
          const itemEnd = itemStart + itemDurationSec;
          if (t < itemStart - TIMING_EPS_SEC) {
            markUnentered(item);
          } else if (t < itemEnd - TIMING_EPS_SEC) {
            const u = (t - itemStart) / itemDurationSec;
            const e = easeOutCubic(u);
            if (item.frameTarget.type === "chart") {
              recordChartEntrance(
                item.frameTarget.id,
                item.frameTarget.target,
                item.frameTarget.part,
                e,
              );
            } else if (item.frameTarget.type === "chartRole") {
              recordChartRoleEntrance(item.frameTarget.id, item.frameTarget.role, e);
            } else {
              composer.multiplyOpacity(item.frameTarget, e);
            }
            const offset = normalizeZero((1 - e) * dist);
            if (offset !== 0 && from !== "none") {
              if (from === "up") {
                composer.addTransform(item.frameTarget, { translateY: offset });
              } else if (from === "down") {
                composer.addTransform(item.frameTarget, { translateY: -offset });
              } else if (from === "left") {
                composer.addTransform(item.frameTarget, { translateX: -offset });
              } else {
                composer.addTransform(item.frameTarget, { translateX: offset });
              }
            }
          }
        }
        break;
      }

      case "revealChart": {
        const targetsMap = rec.revealChartTargets;
        if (targetsMap === undefined) {
          break;
        }

        for (const item of entry.entranceItems) {
          if (item.frameTarget.type !== "chart") {
            continue;
          }
          const targetInfo = targetsMap.get(item.targetIndex);
          if (targetInfo === undefined) {
            continue;
          }
          const ct = item.frameTarget.target;
          const cid = item.frameTarget.id;
          const preset = item.chartPreset ?? targetInfo.preset;
          const itemDur = targetInfo.itemDurationSec;

          if (targetInfo.wholeSankeyTiming !== undefined) {
            if (ct.kind === "sankeyStage") {
              const { start, end } = targetInfo.wholeSankeyTiming.stageWindow(ct.stageIndex);
              if (t < start - TIMING_EPS_SEC) {
                markUnentered(item);
              } else if (t < end - TIMING_EPS_SEC) {
                const u = (t - start) / itemDur;
                applySankeyNodeParts(cid, ct, u, easeOutCubic(u));
              }
            } else if (ct.kind === "sankeyLink") {
              const { start, end } = targetInfo.wholeSankeyTiming.linkWindow(
                ct.sourceId,
                ct.targetId,
              );
              if (t < start - TIMING_EPS_SEC) {
                markUnentered(item);
              } else if (end > start + TIMING_EPS_SEC && t < end - TIMING_EPS_SEC) {
                const lu = (t - start) / (end - start);
                composer.setWipe(
                  { type: "chart", id: cid, target: ct, part: "shape" },
                  { progress: easeInOutCubic(lu) },
                );
              }
            }
            continue;
          }

          const itemStart = targetInfo.isSankeyPath
            ? targetInfo.targetStartSec + (item.sankeyPathHopIndex ?? 0) * itemDur
            : targetInfo.targetStartSec + item.staggerSlot * targetInfo.internalStaggerSec;
          const itemEnd = itemStart + itemDur;

          if (t < itemStart - TIMING_EPS_SEC) {
            markUnentered(item);
          } else if (t < itemEnd - TIMING_EPS_SEC) {
            const u = (t - itemStart) / itemDur;
            const e = easeOutCubic(u);

            switch (preset) {
              case "timelineBars":
              case "groupedBars":
              case "stackedTimelineBars": {
                const scaleTr: Transform2D = { scaleY: e, anchor: { type: "baseline" } };
                composer.addTransform(
                  { type: "chart", id: cid, target: ct, part: "shape" },
                  scaleTr,
                );
                if (ct.kind === "stackCategory") {
                  composer.addTransform(
                    { type: "chart", id: cid, target: ct, part: "stroke" },
                    scaleTr,
                  );
                }
                const lblFade = lateFade(u, 0.6, 1.0);
                recordChartEntrance(cid, ct, "label", lblFade);
                recordChartEntrance(cid, ct, "backdrop", lblFade);
                break;
              }
              case "horizontalBars":
              case "groupedHorizontalBars":
              case "stackedHorizontalBars": {
                const scaleTr: Transform2D = { scaleX: e, anchor: { type: "baseline" } };
                composer.addTransform(
                  { type: "chart", id: cid, target: ct, part: "shape" },
                  scaleTr,
                );
                if (ct.kind === "stackCategory") {
                  composer.addTransform(
                    { type: "chart", id: cid, target: ct, part: "stroke" },
                    scaleTr,
                  );
                }
                const lblFade = lateFade(u, 0.6, 1.0);
                recordChartEntrance(cid, ct, "label", lblFade);
                recordChartEntrance(cid, ct, "backdrop", lblFade);
                break;
              }
              case "varianceBridge": {
                if (ct.kind === "bridgeStep") {
                  if (ct.stepIndex === 0) {
                    composer.addTransform(
                      { type: "chart", id: cid, target: ct, part: "shape" },
                      { scaleY: e, anchor: { type: "baseline" } },
                    );
                  } else {
                    if (u < 0.35) {
                      composer.setStrokeReveal(
                        { type: "chart", id: cid, target: ct, part: "connector" },
                        { progress: easeOutCubic(u / 0.35) },
                      );
                    }
                    if (u < 0.15) {
                      recordChartEntrance(cid, ct, "shape", 0);
                    } else {
                      const p = easeOutCubic((u - 0.15) / 0.85);
                      composer.addTransform(
                        { type: "chart", id: cid, target: ct, part: "shape" },
                        { scaleY: p, anchor: { type: "baseline" } },
                      );
                    }
                  }
                  const lblFade = lateFade(u, 0.6, 1.0);
                  recordChartEntrance(cid, ct, "label", lblFade);
                  recordChartEntrance(cid, ct, "backdrop", lblFade);
                }
                break;
              }
              case "multiScenarioLines": {
                composer.setStrokeReveal(
                  { type: "chart", id: cid, target: ct, part: "stroke" },
                  { progress: e },
                );
                const lblFade = lateFade(u, 0.85, 1.0);
                recordChartEntrance(cid, ct, "leader", lblFade);
                recordChartEntrance(cid, ct, "label", lblFade);
                recordChartEntrance(cid, ct, "backdrop", lblFade);
                break;
              }
              case "stackedArea": {
                composer.setWipe(
                  { type: "chart", id: cid, target: ct, part: "shape" },
                  { progress: e, bounds: "plotBox" },
                );
                composer.setWipe(
                  { type: "chart", id: cid, target: ct, part: "stroke" },
                  { progress: e, bounds: "plotBox" },
                );
                const lblFade = lateFade(u, 0.85, 1.0);
                recordChartEntrance(cid, ct, "leader", lblFade);
                recordChartEntrance(cid, ct, "label", lblFade);
                recordChartEntrance(cid, ct, "backdrop", lblFade);
                break;
              }
              case "footballField": {
                composer.addTransform(
                  { type: "chart", id: cid, target: ct, part: "shape" },
                  { scaleX: e },
                );
                if (u < 0.35) {
                  recordChartEntrance(cid, ct, "marker", 0);
                } else {
                  const mp = easeOutCubic((u - 0.35) / 0.65);
                  composer.addTransform(
                    { type: "chart", id: cid, target: ct, part: "marker" },
                    { scaleX: mp, scaleY: mp },
                  );
                }
                const lblFade = lateFade(u, 0.6, 1.0);
                recordChartEntrance(cid, ct, "label", lblFade);
                recordChartEntrance(cid, ct, "backdrop", lblFade);
                break;
              }
              case "scatter":
              case "bubble": {
                const bodyPart: ChartPart = preset === "scatter" ? "marker" : "shape";
                composer.addTransform(
                  { type: "chart", id: cid, target: ct, part: bodyPart },
                  { scaleX: e, scaleY: e },
                );
                recordChartEntrance(cid, ct, bodyPart, e);
                const lblFade = lateFade(u, 0.6, 1.0);
                recordChartEntrance(cid, ct, "label", lblFade);
                recordChartEntrance(cid, ct, "backdrop", lblFade);
                break;
              }
              case "pie":
              case "donut": {
                if (ct.kind === "slice") {
                  composer.addTransform(
                    { type: "chart", id: cid, target: ct, part: "shape" },
                    { scaleX: e, scaleY: e },
                  );
                  recordChartEntrance(cid, ct, "shape", e);
                  if (u < 0.5) {
                    recordChartEntrance(cid, ct, "leader", 0);
                  } else {
                    composer.setStrokeReveal(
                      { type: "chart", id: cid, target: ct, part: "leader" },
                      { progress: easeOutCubic((u - 0.5) / 0.5) },
                    );
                  }
                  recordChartEntrance(cid, ct, "label", lateFade(u, 0.65, 1.0));
                } else if (ct.kind === "donutCenter") {
                  const s = lerp(0.85, 1.0, e);
                  composer.addTransform(
                    { type: "chart", id: cid, target: ct, part: "label" },
                    { scaleX: s, scaleY: s },
                  );
                  recordChartEntrance(cid, ct, "label", e);
                }
                break;
              }
              case "treemap": {
                const s = lerp(0.85, 1.0, e);
                composer.addTransform(
                  { type: "chart", id: cid, target: ct, part: "shape" },
                  { scaleX: s, scaleY: s },
                );
                recordChartEntrance(cid, ct, "shape", e);
                recordChartEntrance(cid, ct, "label", lateFade(u, 0.6, 1.0));
                break;
              }
              case "groupedTreemap": {
                if (ct.kind === "treemapGroup") {
                  recordChartEntrance(cid, ct, "shape", e);
                  recordChartEntrance(cid, ct, "label", lateFade(u, 0.5, 1.0));
                } else {
                  const s = lerp(0.85, 1.0, e);
                  composer.addTransform(
                    { type: "chart", id: cid, target: ct, part: "shape" },
                    { scaleX: s, scaleY: s },
                  );
                  recordChartEntrance(cid, ct, "shape", e);
                  recordChartEntrance(cid, ct, "label", lateFade(u, 0.6, 1.0));
                }
                break;
              }
              case "sankey": {
                if (ct.kind === "sankeyLink") {
                  composer.setWipe(
                    { type: "chart", id: cid, target: ct, part: "shape" },
                    { progress: easeInOutCubic(u) },
                  );
                } else {
                  applySankeyNodeParts(cid, ct, u, e);
                }
                break;
              }
              default:
                assertExhaustive(preset, "ChartPreset");
            }
          }
        }

        // Stacked chart `order: "series"` holds StackCategory separators (stroke) & totals (label/backdrop)
        // hidden until late-fading [0.6, 1.0] with each chart's final series S - 1.
        for (const sco of entry.stackedCategoryOwners) {
          const ownerNode = resolvedPlan.nodeById.get(sco.ownerNodeId);
          const targetInfo = targetsMap.get(sco.targetIndex);
          if (ownerNode?.detail?.type !== "chart" || targetInfo === undefined) {
            continue;
          }
          const chart = ownerNode.detail;
          const finalSeriesSlot = Math.max(0, chart.series.length - 1);
          const finalStart =
            targetInfo.targetStartSec + finalSeriesSlot * targetInfo.internalStaggerSec;
          const finalEnd = finalStart + targetInfo.itemDurationSec;

          if (t < finalEnd - TIMING_EPS_SEC) {
            const fade =
              t < finalStart - TIMING_EPS_SEC
                ? 0
                : lateFade((t - finalStart) / targetInfo.itemDurationSec, 0.6, 1.0);
            for (let c = 0; c < chart.categories.length; c += 1) {
              const catTarget: ChartTarget = { kind: "stackCategory", categoryIndex: c };
              recordChartEntrance(sco.ownerNodeId, catTarget, "stroke", fade);
              recordChartEntrance(sco.ownerNodeId, catTarget, "label", fade);
              recordChartEntrance(sco.ownerNodeId, catTarget, "backdrop", fade);
            }
          }
        }

        // Whole-chart `revealChart` auto-late-fades unowned overlay marks over each chart's own
        // `[max(targetStart_k, targetEnd_k - 0.4 * itemDur_k), targetEnd_k]`.
        for (const autoMark of entry.autoChartMarks) {
          if (!isAutoChartMarkOwned(autoMark, resolvedPlan)) {
            continue;
          }
          if (autoMark.frameTarget.type !== "chart") {
            continue;
          }
          const targetInfo = targetsMap.get(autoMark.targetIndex);
          if (targetInfo === undefined) {
            continue;
          }
          const fadeStart = normalizeZero(
            Math.max(
              targetInfo.targetStartSec,
              targetInfo.targetEndSec - 0.4 * targetInfo.itemDurationSec,
            ),
          );
          const fadeDur = targetInfo.targetEndSec - fadeStart;
          if (t < fadeStart - TIMING_EPS_SEC) {
            markUnentered(autoMark);
          } else if (t < targetInfo.targetEndSec - TIMING_EPS_SEC) {
            const alpha = fadeDur > TIMING_EPS_SEC ? clamp01((t - fadeStart) / fadeDur) : 1;
            recordChartEntrance(
              autoMark.frameTarget.id,
              autoMark.frameTarget.target,
              undefined,
              alpha,
            );
          }
        }
        break;
      }

      case "draw": {
        for (const item of entry.entranceItems) {
          const itemStart = tStart + item.staggerSlot * staggerSec;
          const itemEnd = itemStart + itemDurationSec;

          if (t < itemStart - TIMING_EPS_SEC) {
            markUnentered(item);
          } else if (t < itemEnd - TIMING_EPS_SEC) {
            const u = (t - itemStart) / itemDurationSec;
            const p = easeOutCubic(u);
            const lblFade = lateFade(u, 0.85, 1.0);

            if (item.frameTarget.type === "chart") {
              const cid = item.frameTarget.id;
              const ct = item.frameTarget.target;
              const explicitPart = item.frameTarget.part;

              if (ct.kind === "mark" && item.chartMarkKind === "callout") {
                composer.setStrokeReveal(
                  { type: "chart", id: cid, target: ct, part: "leader" },
                  { progress: p },
                );
                if (explicitPart === undefined) {
                  recordChartEntrance(cid, ct, "marker", p > 0 ? 1 : 0);
                  recordChartEntrance(cid, ct, "backdrop", lblFade);
                  recordChartEntrance(cid, ct, "label", lblFade);
                }
              } else {
                // multiScenarioLines series or referenceLine / categoryLine / growthArrow / lineOverlay mark
                composer.setStrokeReveal(
                  { type: "chart", id: cid, target: ct, part: "stroke" },
                  { progress: p },
                );
                if (explicitPart === undefined) {
                  recordChartEntrance(cid, ct, "label", lblFade);
                  recordChartEntrance(cid, ct, "backdrop", lblFade);
                  if (ct.kind === "series" && item.chartPreset === "multiScenarioLines") {
                    recordChartEntrance(cid, ct, "leader", lblFade);
                  }
                }
              }
            } else {
              // Rule node, SVG node, SvgElement, diagramConnector, or diagramBusBranch
              const sr: StrokeReveal = {
                progress: p,
                ...(action.fillMode !== undefined ? { fillMode: action.fillMode } : {}),
                ...(action.order !== undefined ? { order: action.order } : {}),
              };
              composer.setStrokeReveal(item.frameTarget, sr);
            }
          }
        }

        // Auto-enter attached diagram connector labels that do NOT have their own explicit entrance
        for (const autoLbl of entry.autoConnectorLabels) {
          if (resolvedPlan.explicitEntranceKeys.has(autoLbl.targetKey)) {
            continue;
          }
          const lblStart = tStart + autoLbl.staggerSlot * staggerSec;
          const lblEnd = lblStart + itemDurationSec;
          if (t < lblStart - TIMING_EPS_SEC) {
            markUnentered(autoLbl);
          } else if (t < lblEnd - TIMING_EPS_SEC) {
            const u = (t - lblStart) / itemDurationSec;
            composer.multiplyOpacity(autoLbl.frameTarget, lateFade(u, 0.85, 1.0));
          }
        }
        break;
      }

      case "revealRows": {
        for (const item of entry.entranceItems) {
          const itemStart = tStart + item.staggerSlot * staggerSec;
          const itemEnd = itemStart + itemDurationSec;
          if (t < itemStart - TIMING_EPS_SEC) {
            markUnentered(item);
          } else if (t < itemEnd - TIMING_EPS_SEC) {
            const u = (t - itemStart) / itemDurationSec;
            const e = easeOutCubic(u);
            composer.multiplyOpacity(item.frameTarget, e);
            const offset = normalizeZero((1 - e) * DEFAULT_REVEAL_ROWS_DISTANCE_PT);
            if (offset !== 0) {
              composer.addTransform(item.frameTarget, { translateY: offset });
            }
          }
        }
        break;
      }

      case "highlight":
      case "emphasisBox":
      case "zoom":
        break;

      default: {
        const exhaustive: never = action;
        throw new F10Error("INVALID_VALUE", `unexpected ActionSpec: ${String(exhaustive)}`);
      }
    }
  }

  // 2. Evaluate page-level spotlight dimming first (pooled mask wash) so sub-target pools can
  //    apply monotonic cross-pool effective-visibility compensation during cutout entry/exit.
  let spotlight: SpotlightSpec | undefined;
  if (sceneData.pageSpotlights.length > 0) {
    const active: ActiveSpotlightSample<TimedPageSpotlightAction>[] = [];
    for (const act of sceneData.pageSpotlights) {
      const w = evaluateAttentionWeight(
        t,
        act.tStart,
        act.effectiveRampInSec,
        act.relStart,
        act.relEnd,
      );
      if (w > 0) {
        active.push({ act, w });
      }
    }
    if (active.length > 0) {
      const pool = computePoolDim(active);
      if (pool.W > 0 && pool.effDim < 1) {
        const seenKeys = new Set<string>();
        const cutouts: SpotlightCutout[] = [];
        for (const { act } of active) {
          if (seenKeys.has(act.cutoutKey)) {
            continue;
          }
          seenKeys.add(act.cutoutKey);
          const share = computeMembershipShare(
            active,
            pool.W,
            (candidate) => candidate.cutoutKey === act.cutoutKey,
          );
          if (share > 0) {
            cutouts.push({
              region: act.region,
              padding: act.padding,
              radius: act.radius,
              weight: normalizeZero(share),
            });
          }
        }
        if (cutouts.length > 0) {
          spotlight = {
            cutouts,
            dimOpacity: pool.effDim,
            opacity: normalizeZero(pool.W),
          };
        }
      }
    }
  }

  // 3. Unified 5-tier chart opacity resolution across all affected charts
  const affectedChartIds = new Set<string>(chartEntrances.keys());
  for (const chartId of sceneData.chartSpotlightsByNode.keys()) {
    affectedChartIds.add(chartId);
  }
  for (const chartId of affectedChartIds) {
    const chartNode = resolvedPlan.nodeById.get(chartId);
    const chart = chartNode?.detail?.type === "chart" ? chartNode.detail : undefined;
    const entrance = chartEntrances.get(chartId);
    const spotActs = sceneData.chartSpotlightsByNode.get(chartId);
    const pageCoverage =
      spotActs !== undefined
        ? evaluateNodePageSpotlightCoverage(
            chartId,
            spotlight,
            resolvedPlan.nodeById,
            resolvedPlan.spanById,
          )
        : undefined;
    const chartSpotlight =
      spotActs !== undefined ? evaluateChartSpotlightState(spotActs, t, pageCoverage) : undefined;
    emitChartOpacitiesForNode(chartId, chart, entrance, chartSpotlight, composer);
  }

  // 4. Apply unified table row + cell spotlights (top-down relative opacity; body cells keep headers crisp)
  for (const [tableId, acts] of sceneData.tableRowSpotlightsByNode.entries()) {
    const node = resolvedPlan.nodeById.get(tableId);
    if (node?.detail?.type !== "table") {
      continue;
    }
    const tbl = node.detail;
    const active: ActiveSpotlightSample[] = [];
    const activeHeader: ActiveSpotlightSample[] = [];

    for (const act of acts) {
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
      active.push({ act, w });
      if (
        act.target.type === "tableHeaderRow" ||
        (act.target.type === "tableCell" && (act.target.section ?? "body") === "header")
      ) {
        activeHeader.push({ act, w });
      }
    }
    if (active.length === 0) {
      continue;
    }

    const pageCoverage = evaluateNodePageSpotlightCoverage(
      tableId,
      spotlight,
      resolvedPlan.nodeById,
      resolvedPlan.spanById,
    );
    const bodyPool = computePoolDim(active);
    const bodyDimLevel = compensatePoolDim(bodyPool, pageCoverage);
    for (const br of tbl.bodyRows) {
      const hasActiveCellOnRow = active.some(
        ({ act }) =>
          act.target.type === "tableCell" &&
          (act.target.section ?? "body") === "body" &&
          act.target.rowIndex === br.index,
      );
      const shareRow = computeMembershipShare(
        active,
        bodyPool.W,
        (act) =>
          (act.target.type === "tableBodyRow" && act.target.index === br.index) ||
          (act.target.type === "tableCell" &&
            (act.target.section ?? "body") === "body" &&
            act.target.rowIndex === br.index),
      );
      const opRow = lerp(bodyDimLevel, 1, shareRow);
      if (opRow < 1) {
        composer.multiplyOpacity({ type: "tableBodyRow", id: tableId, index: br.index }, opRow);
      }
      if (hasActiveCellOnRow) {
        for (const cell of br.cells) {
          const shareCell = computeMembershipShare(
            active,
            bodyPool.W,
            (act) =>
              (act.target.type === "tableBodyRow" && act.target.index === br.index) ||
              (act.target.type === "tableCell" &&
                (act.target.section ?? "body") === "body" &&
                act.target.rowIndex === br.index &&
                act.target.colIndex === cell.colStart),
          );
          const desiredCellOp = lerp(bodyDimLevel, 1, shareCell);
          const relCellOp = opRow > 0 ? clamp01(desiredCellOp / opRow) : 1;
          if (relCellOp < 1) {
            composer.multiplyOpacity(
              {
                type: "tableCell",
                id: tableId,
                section: "body",
                rowIndex: br.index,
                colIndex: cell.colStart,
              },
              relCellOp,
            );
          }
        }
      }
    }

    if (activeHeader.length > 0) {
      const headerPool = computePoolDim(activeHeader);
      const headerDimLevel = compensatePoolDim(headerPool, pageCoverage);
      for (const hr of tbl.headerRows) {
        const hasActiveCellOnRow = activeHeader.some(
          ({ act }) =>
            act.target.type === "tableCell" &&
            (act.target.section ?? "body") === "header" &&
            act.target.rowIndex === hr.index,
        );
        const shareRow = computeMembershipShare(
          activeHeader,
          headerPool.W,
          (act) =>
            (act.target.type === "tableHeaderRow" && act.target.index === hr.index) ||
            (act.target.type === "tableCell" &&
              (act.target.section ?? "body") === "header" &&
              act.target.rowIndex === hr.index),
        );
        const opRow = lerp(headerDimLevel, 1, shareRow);
        if (opRow < 1) {
          composer.multiplyOpacity({ type: "tableHeaderRow", id: tableId, index: hr.index }, opRow);
        }
        if (hasActiveCellOnRow) {
          for (const cell of hr.cells) {
            const shareCell = computeMembershipShare(
              activeHeader,
              headerPool.W,
              (act) =>
                (act.target.type === "tableHeaderRow" && act.target.index === hr.index) ||
                (act.target.type === "tableCell" &&
                  (act.target.section ?? "body") === "header" &&
                  act.target.rowIndex === hr.index &&
                  act.target.colIndex === cell.colStart),
            );
            const desiredCellOp = lerp(headerDimLevel, 1, shareCell);
            const relCellOp = opRow > 0 ? clamp01(desiredCellOp / opRow) : 1;
            if (relCellOp < 1) {
              composer.multiplyOpacity(
                {
                  type: "tableCell",
                  id: tableId,
                  section: "header",
                  rowIndex: hr.index,
                  colIndex: cell.colStart,
                },
                relCellOp,
              );
            }
          }
        }
      }
    }
  }

  // 5. Apply table column spotlights (independent dim pool)
  for (const [tableId, acts] of sceneData.tableColSpotlightsByNode.entries()) {
    const node = resolvedPlan.nodeById.get(tableId);
    if (node?.detail?.type !== "table") {
      continue;
    }
    const active: ActiveSpotlightSample[] = [];
    for (const act of acts) {
      const w = evaluateAttentionWeight(
        t,
        act.tStart,
        act.effectiveRampInSec,
        act.relStart,
        act.relEnd,
      );
      if (w > 0) {
        active.push({ act, w });
      }
    }
    if (active.length === 0) {
      continue;
    }
    const pageCoverage = evaluateNodePageSpotlightCoverage(
      tableId,
      spotlight,
      resolvedPlan.nodeById,
      resolvedPlan.spanById,
    );
    const pool = computePoolDim(active);
    const dimLevel = compensatePoolDim(pool, pageCoverage);
    for (const col of node.detail.columns) {
      const share = computeMembershipShare(
        active,
        pool.W,
        (act) => act.target.type === "tableColumn" && act.target.index === col.index,
      );
      const op = lerp(dimLevel, 1, share);
      if (op < 1) {
        composer.multiplyOpacity({ type: "tableColumn", id: tableId, index: col.index }, op);
      }
    }
  }

  // 6. Apply list item spotlights
  for (const [listId, acts] of sceneData.listSpotlightsByNode.entries()) {
    const node = resolvedPlan.nodeById.get(listId);
    if (node?.detail?.type !== "list") {
      continue;
    }
    const active: ActiveSpotlightSample[] = [];
    for (const act of acts) {
      const w = evaluateAttentionWeight(
        t,
        act.tStart,
        act.effectiveRampInSec,
        act.relStart,
        act.relEnd,
      );
      if (w > 0) {
        active.push({ act, w });
      }
    }
    if (active.length === 0) {
      continue;
    }
    const pageCoverage = evaluateNodePageSpotlightCoverage(
      listId,
      spotlight,
      resolvedPlan.nodeById,
      resolvedPlan.spanById,
    );
    const pool = computePoolDim(active);
    const dimLevel = compensatePoolDim(pool, pageCoverage);
    for (const item of node.detail.items) {
      const share = computeMembershipShare(
        active,
        pool.W,
        (act) => act.target.type === "listItem" && act.target.index === item.index,
      );
      const op = lerp(dimLevel, 1, share);
      if (op < 1) {
        composer.multiplyOpacity({ type: "listItem", id: listId, index: item.index }, op);
      }
    }
  }

  // 7. Apply diagram connector / bus-branch spotlights (multiplicative connector x bus-branch)
  for (const [diagId, acts] of sceneData.diagramSpotlightsByNode.entries()) {
    const node = resolvedPlan.nodeById.get(diagId);
    if (node?.detail?.type !== "diagram") {
      continue;
    }
    const diag: DiagramTargets = node.detail;
    const active: ActiveSpotlightSample[] = [];
    for (const act of acts) {
      const w = evaluateAttentionWeight(
        t,
        act.tStart,
        act.effectiveRampInSec,
        act.relStart,
        act.relEnd,
      );
      if (w > 0) {
        active.push({ act, w });
      }
    }
    if (active.length === 0) {
      continue;
    }
    const pageCoverage = evaluateNodePageSpotlightCoverage(
      diagId,
      spotlight,
      resolvedPlan.nodeById,
      resolvedPlan.spanById,
    );
    const pool = computePoolDim(active);
    const dimLevel = compensatePoolDim(pool, pageCoverage);

    const dimLabel = (
      connIndex: number,
      branchIndex: number | undefined,
      labelIndex: number,
      elementId: string | undefined,
      factor: number,
    ): void => {
      if (factor >= 1) {
        return;
      }
      const lblTarget: FrameTarget =
        elementId !== undefined
          ? { type: "node", id: elementId }
          : branchIndex !== undefined
            ? {
                type: "diagramConnectorLabel",
                id: diagId,
                connectorIndex: connIndex,
                branchIndex,
                labelIndex,
              }
            : {
                type: "diagramConnectorLabel",
                id: diagId,
                connectorIndex: connIndex,
                labelIndex,
              };
      if (unenteredKeys.has(frameTargetKey(lblTarget))) {
        return;
      }
      composer.multiplyOpacity(lblTarget, factor);
    };

    for (const conn of diag.connectors) {
      const hasActiveBranchOnConn = active.some(
        ({ act }) =>
          act.target.type === "diagramBusBranch" && act.target.connectorIndex === conn.index,
      );
      const shareConnAny = computeMembershipShare(
        active,
        pool.W,
        (act) =>
          (act.target.type === "diagramConnector" && act.target.index === conn.index) ||
          (act.target.type === "diagramBusBranch" && act.target.connectorIndex === conn.index),
      );
      const opConn = lerp(dimLevel, 1, shareConnAny);
      if (opConn < 1) {
        composer.multiplyOpacity(
          { type: "diagramConnector", id: diagId, index: conn.index },
          opConn,
        );
      }
      for (const lbl of conn.labels) {
        dimLabel(conn.index, undefined, lbl.index, lbl.elementId, opConn);
      }

      if (conn.kind === "bus") {
        for (const br of conn.branches) {
          let desiredBranchOp = opConn;
          if (hasActiveBranchOnConn) {
            const shareBranch = computeMembershipShare(
              active,
              pool.W,
              (act) =>
                (act.target.type === "diagramConnector" && act.target.index === conn.index) ||
                (act.target.type === "diagramBusBranch" &&
                  act.target.connectorIndex === conn.index &&
                  act.target.branchIndex === br.index),
            );
            desiredBranchOp = lerp(dimLevel, 1, shareBranch);
            const relBranchOp = opConn > 0 ? clamp01(desiredBranchOp / opConn) : 1;
            if (relBranchOp < 1) {
              composer.multiplyOpacity(
                {
                  type: "diagramBusBranch",
                  id: diagId,
                  connectorIndex: conn.index,
                  branchIndex: br.index,
                },
                relBranchOp,
              );
            }
          }
          for (const lbl of br.labels) {
            dimLabel(conn.index, br.index, lbl.index, lbl.elementId, desiredBranchOp);
          }
        }
      }
    }
  }

  // 7b. Apply independent diagram lexical anchor spotlights (nested-anchor top-down relative opacity)
  for (const [diagId, acts] of sceneData.diagramAnchorSpotlightsByNode.entries()) {
    const node = resolvedPlan.nodeById.get(diagId);
    if (node?.detail?.type !== "diagram") {
      continue;
    }
    const diag: DiagramTargets = node.detail;
    const active: ActiveSpotlightSample[] = [];
    for (const act of acts) {
      const w = evaluateAttentionWeight(
        t,
        act.tStart,
        act.effectiveRampInSec,
        act.relStart,
        act.relEnd,
      );
      if (w > 0) {
        active.push({ act, w });
      }
    }
    if (active.length === 0) {
      continue;
    }
    const pageCoverage = evaluateNodePageSpotlightCoverage(
      diagId,
      spotlight,
      resolvedPlan.nodeById,
      resolvedPlan.spanById,
    );
    const pool = computePoolDim(active);
    const dimLevel = compensatePoolDim(pool, pageCoverage);

    const parentOf = new Map<string, string | undefined>();
    for (const anchor of diag.anchors) {
      parentOf.set(anchor.name, anchor.parentAnchor);
    }
    const isAncestorOrSelf = (ancestor: string, candidate: string): boolean => {
      let cur: string | undefined = candidate;
      let steps = 0;
      const limit = parentOf.size + 1;
      while (cur !== undefined && steps < limit) {
        if (cur === ancestor) {
          return true;
        }
        cur = parentOf.get(cur);
        steps += 1;
      }
      return false;
    };
    const anchorActionCovers = (targetAnchor: string, candidate: string): boolean =>
      candidate === targetAnchor ||
      isAncestorOrSelf(targetAnchor, candidate) ||
      isAncestorOrSelf(candidate, targetAnchor);

    const intendedByAnchor = new Map<string, number>();
    for (const anchor of diag.anchors) {
      const share = computeMembershipShare(
        active,
        pool.W,
        (act) =>
          act.diagramAnchorName !== undefined &&
          anchorActionCovers(act.diagramAnchorName, anchor.name),
      );
      const intendedOp = lerp(dimLevel, 1, share);
      intendedByAnchor.set(anchor.name, intendedOp);
      const parentOp =
        anchor.parentAnchor !== undefined ? (intendedByAnchor.get(anchor.parentAnchor) ?? 1) : 1;
      const relOp = parentOp > 0 ? clamp01(intendedOp / parentOp) : 1;
      if (relOp < 1) {
        const anchorTarget: FrameTarget =
          anchor.elementId !== undefined
            ? { type: "node", id: anchor.elementId }
            : { type: "diagramAnchor", id: diagId, anchor: anchor.name };
        if (!unenteredKeys.has(frameTargetKey(anchorTarget))) {
          composer.multiplyOpacity(anchorTarget, relOp);
        }
      }
    }
  }

  // 8. Evaluate active EmphasisBox overlays (ink-drawn entry, steady hold, opacity release fade)
  const emphasisBoxes: EmphasisBox[] = [];
  for (const eb of sceneData.emphasisBoxes) {
    const kin = evaluateEmphasisKinematics(
      t,
      eb.tStart,
      eb.drawDurationSec,
      eb.relStart,
      eb.relEnd,
    );
    if (kin === undefined) {
      continue;
    }
    emphasisBoxes.push({
      region: eb.region,
      style: eb.style,
      ...(eb.strokeColor !== undefined ? { strokeColor: eb.strokeColor } : {}),
      ...(eb.style !== "wash" ? { strokeWidth: eb.strokeWidth } : {}),
      ...(eb.fillColor !== undefined ? { fillColor: eb.fillColor, fillBlend: eb.fillBlend } : {}),
      padding: eb.padding,
      radius: eb.radius,
      progress: kin.progress,
      opacity: kin.opacity,
    });
  }

  // 9. Evaluate piecewise continuous camera track (omitted when at full-page resting view)
  let camera: CameraSpec | undefined;
  if (sceneData.cameraSegments.length > 0 && sceneData.cameraViewport !== undefined) {
    const pose = evaluateCameraSegments(sceneData.cameraSegments, sceneData.cameraViewport, t);
    if (pose.zoom > 1 + 1e-9) {
      camera = { rect: cameraPoseToRect(pose, sceneData.cameraViewport) };
    }
  }

  const overrides = composer.build();

  // Resting-state identity: exact `{}` when zero overrides, zero emphasisBoxes, no spotlight, and no camera
  if (
    overrides.length === 0 &&
    emphasisBoxes.length === 0 &&
    spotlight === undefined &&
    camera === undefined
  ) {
    return {};
  }

  return {
    ...(overrides.length > 0 ? { overrides } : {}),
    ...(emphasisBoxes.length > 0 ? { emphasisBoxes } : {}),
    ...(spotlight !== undefined ? { spotlight } : {}),
    ...(camera !== undefined ? { camera } : {}),
  };
}

function isEmptyFrameState(state: FrameState): boolean {
  return (
    (state.overrides === undefined || state.overrides.length === 0) &&
    (state.emphasisBoxes === undefined || state.emphasisBoxes.length === 0) &&
    state.spotlight === undefined &&
    state.camera === undefined
  );
}

// ---------------------------------------------------------------------------
// Shared analysis pipeline (Single source of truth for solve + audit)
// ---------------------------------------------------------------------------

export interface AnalyzeResolvedVideoTimelineInput {
  readonly resolved: ResolvedStoryboardResult;
  readonly video: VideoConfig;
  readonly beatDurations?: BeatDurationInput;
  readonly estimateMissingDurations?: boolean;
}

export interface AnalyzedVideoTimeline {
  readonly diagnostics: readonly VideoAuditDiagnostic[];
  readonly resolved: ResolvedStoryboardResult;
  readonly solvedScenes?: readonly SolvedScene[];
  readonly timeline?: SolvedVideoTimeline;
}

/**
 * Analyzes an already-resolved storyboard into CFR timing, diagnostics, and a `SolvedVideoTimeline`.
 *
 * @internal
 */
export function analyzeResolvedVideoTimeline(
  input: AnalyzeResolvedVideoTimelineInput,
): AnalyzedVideoTimeline {
  const { resolved, video, beatDurations } = input;
  const estimateMissing = input.estimateMissingDurations === true;

  const storyboard = resolved.storyboard;
  const diagnostics: VideoAuditDiagnostic[] = [...resolved.diagnostics];

  const voiceSpeed = resolveVoiceSpeed(storyboard);
  const defaultBeatPause = storyboard.defaults?.beatPauseSec ?? DEFAULT_BEAT_PAUSE_SEC;
  const defaultSceneEndPause = storyboard.defaults?.sceneEndPauseSec ?? DEFAULT_SCENE_END_PAUSE_SEC;
  const defaultTransitionDur =
    storyboard.defaults?.transitionDurationSec ?? DEFAULT_TRANSITION_DURATION_SEC;
  const defaultDimOpacity = storyboard.defaults?.dimOpacity ?? DEFAULT_DIM_OPACITY;
  const defaultReleaseDur = storyboard.defaults?.releaseDurationSec ?? DEFAULT_RELEASE_DURATION_SEC;
  const defaultEmphasisColor = storyboard.defaults?.emphasisColor ?? DEFAULT_EMPHASIS_COLOR;
  const defaultEmphasisWashColor =
    storyboard.defaults?.emphasisWashColor ?? DEFAULT_EMPHASIS_WASH_COLOR;

  // Timing & CFR tick snapping across all scenes/beats (collects all timing errors even if other errors exist)
  const canSnapFrames = resolved.videoValid;
  const fps = canSnapFrames ? video.fps : 30;
  let cursorFrame = 0;
  let hasTimingError = false;
  const solvedScenes: SolvedScene[] = [];

  for (let s = 0; s < resolved.scenes.length; s += 1) {
    const plan = resolved.scenes[s];
    if (plan === undefined) {
      continue;
    }
    const { scene, pageTargets } = plan;
    const isFinalScene = s === resolved.scenes.length - 1;
    const rawTransition: SceneTransitionSpec = scene.transition ?? { type: "cut" };
    const activeTransition: SceneTransitionSpec = isFinalScene ? { type: "cut" } : rawTransition;

    let transitionDurationSec = 0;
    let transitionFrames = 0;
    if (activeTransition.type !== "cut") {
      transitionDurationSec = activeTransition.durationSec ?? defaultTransitionDur;
      transitionFrames = Math.max(1, Math.round(transitionDurationSec * fps));
    }

    const solvedBeats: SolvedBeat[] = [];
    for (let b = 0; b < scene.beats.length; b += 1) {
      const beat = scene.beats[b];
      if (beat === undefined) {
        continue;
      }
      const isFinalBeat = b === scene.beats.length - 1;
      const key = beatKey(s, b, beat.id);
      const speech = resolveBeatSpeech(beat, storyboard.pronunciations);

      // Duration precedence: (1) beatDurations, (2) beat.durationSec, (3) silent -> 0, (4) estimate -> estimateSpeechDurationSec, else MISSING_BEAT_DURATION
      const externalDur = lookupBeatDuration(beatDurations, s, b, key);
      let speechDurationSec: number | undefined;
      if (externalDur !== undefined) {
        speechDurationSec = externalDur;
      } else if (beat.durationSec !== undefined) {
        speechDurationSec = beat.durationSec;
      } else if (speech.spokenText === undefined && beat.audioFile === undefined) {
        speechDurationSec = 0;
      } else if (estimateMissing && speech.spokenText !== undefined) {
        speechDurationSec = estimateSpeechDurationSec(speech.spokenText, voiceSpeed);
      } else {
        diagnostics.push({
          code: "MISSING_BEAT_DURATION",
          severity: "error",
          sceneIndex: s,
          beatIndex: b,
          pageId: scene.pageId,
          message: `missing speech duration for beat "${key}" (supply beatDurations, beat.durationSec, or estimateMissingDurations: true)`,
        });
        hasTimingError = true;
        continue;
      }

      if (!Number.isFinite(speechDurationSec) || speechDurationSec < 0) {
        diagnostics.push({
          code: "INVALID_BEAT_TIMING",
          severity: "error",
          sceneIndex: s,
          beatIndex: b,
          pageId: scene.pageId,
          message: `beat "${key}" speechDurationSec (${String(speechDurationSec)}) must be finite and >= 0`,
        });
        hasTimingError = true;
        continue;
      }

      const pauseAfterSec =
        beat.pauseAfter ?? (isFinalBeat ? defaultSceneEndPause : defaultBeatPause);
      if (!Number.isFinite(pauseAfterSec) || pauseAfterSec < 0) {
        diagnostics.push({
          code: "INVALID_BEAT_TIMING",
          severity: "error",
          sceneIndex: s,
          beatIndex: b,
          pageId: scene.pageId,
          message: `beat "${key}" pauseAfter (${String(pauseAfterSec)}) must be finite and >= 0`,
        });
        hasTimingError = true;
        continue;
      }

      if (speechDurationSec + pauseAfterSec <= 0) {
        diagnostics.push({
          code: "INVALID_BEAT_TIMING",
          severity: "error",
          sceneIndex: s,
          beatIndex: b,
          pageId: scene.pageId,
          message: `beat "${key}" total duration (speechDurationSec + pauseAfterSec = 0) must be > 0`,
        });
        hasTimingError = true;
        continue;
      }

      if (isFinalBeat && activeTransition.type !== "cut" && transitionDurationSec > 0) {
        if (pauseAfterSec + TIMING_EPS_SEC < transitionDurationSec) {
          diagnostics.push({
            code: "INVALID_TRANSITION_DURATION",
            severity: "error",
            sceneIndex: s,
            beatIndex: b,
            pageId: scene.pageId,
            message: `scene ${s} final beat pauseAfter (${pauseAfterSec}s) is shorter than ${activeTransition.type} transition duration (${transitionDurationSec}s)`,
          });
          hasTimingError = true;
        }
      }

      const speechFrames =
        speechDurationSec === 0 ? 0 : Math.max(1, Math.ceil(speechDurationSec * fps - 1e-9));
      const targetFrames = Math.max(1, Math.round((speechDurationSec + pauseAfterSec) * fps));
      const minEndFrames =
        isFinalBeat && activeTransition.type !== "cut" && transitionFrames > 0
          ? speechFrames + transitionFrames
          : speechFrames;
      const beatFrames = Math.max(minEndFrames, targetFrames);

      const startFrame = cursorFrame;
      const speechEndFrame = startFrame + speechFrames;
      const endFrame = startFrame + beatFrames;
      cursorFrame = endFrame;

      const exactSilencePadSec = Math.max(0, normalizeZero(beatFrames / fps - speechDurationSec));

      solvedBeats.push({
        sceneIndex: s,
        beatIndex: b,
        beatKey: key,
        ...(beat.id !== undefined ? { beatId: beat.id } : {}),
        startFrame,
        speechEndFrame,
        endFrame,
        startSec: normalizeZero(startFrame / fps),
        speechEndSec: normalizeZero(speechEndFrame / fps),
        endSec: normalizeZero(endFrame / fps),
        speechDurationSec: normalizeZero(speechDurationSec),
        pauseAfterSec: normalizeZero(pauseAfterSec),
        exactSilencePadSec,
        ...(speech.captionText !== undefined ? { captionText: speech.captionText } : {}),
        ...(speech.spokenText !== undefined ? { spokenText: speech.spokenText } : {}),
      });
    }

    if (solvedBeats.length > 0) {
      const firstBeat = solvedBeats[0];
      const lastBeat = solvedBeats[solvedBeats.length - 1];
      if (firstBeat !== undefined && lastBeat !== undefined) {
        const startFrame = firstBeat.startFrame;
        const endFrame = lastBeat.endFrame;
        // Zero effectiveTransitionFrames whenever the final beat failed timing so partial timing
        // failures never produce a negative transitionStartFrame or bogus ACTION_EXCEEDS_BEAT warnings.
        const hasFinalBeat = lastBeat.beatIndex === scene.beats.length - 1;
        const effectiveTransitionFrames = hasFinalBeat ? transitionFrames : 0;
        const transitionStartFrame = endFrame - effectiveTransitionFrames;
        solvedScenes.push({
          sceneIndex: s,
          ...(scene.id !== undefined ? { sceneId: scene.id } : {}),
          page: pageTargets?.page ?? s + 1,
          pageId: scene.pageId,
          startFrame,
          transitionStartFrame,
          endFrame,
          startSec: normalizeZero(startFrame / fps),
          transitionStartSec: normalizeZero(transitionStartFrame / fps),
          endSec: normalizeZero(endFrame / fps),
          transitionFrames: effectiveTransitionFrames,
          transition: activeTransition,
          beats: solvedBeats,
        });
      }
    }
  }

  // Compile per-scene timed actions & emit timed warnings (`ACTION_EXCEEDS_BEAT`, `ATTENTION_BEFORE_ENTRANCE`)
  const compiledScenes: CompiledSceneEvaluatorData[] = [];

  for (const solvedScene of solvedScenes) {
    const resolvedPlan = resolved.scenes[solvedScene.sceneIndex];
    if (resolvedPlan === undefined) {
      continue;
    }

    const entrances: TimedEntranceRecord[] = [];
    const chartSpotlightsRaw = new Map<
      string,
      Omit<TimedSpotlightAction, "effectiveRampInSec">[]
    >();
    const tableRowSpotlightsRaw = new Map<
      string,
      Omit<TimedSpotlightAction, "effectiveRampInSec">[]
    >();
    const tableColSpotlightsRaw = new Map<
      string,
      Omit<TimedSpotlightAction, "effectiveRampInSec">[]
    >();
    const listSpotlightsRaw = new Map<string, Omit<TimedSpotlightAction, "effectiveRampInSec">[]>();
    const diagramSpotlightsRaw = new Map<
      string,
      Omit<TimedSpotlightAction, "effectiveRampInSec">[]
    >();
    const diagramAnchorSpotlightsRaw = new Map<
      string,
      Omit<TimedSpotlightAction, "effectiveRampInSec">[]
    >();
    const pageSpotlightsRaw: Omit<TimedPageSpotlightAction, "effectiveRampInSec">[] = [];
    const emphasisBoxes: TimedEmphasisAction[] = [];
    const rawZooms: RawZoomAction[] = [];
    const pageSize = resolvedPlan.pageTargets?.size;
    const cameraViewport =
      pageSize !== undefined
        ? createCameraViewport(
            pageSize,
            canSnapFrames ? video.widthPx : pageSize.width,
            canSnapFrames ? video.heightPx : pageSize.height,
          )
        : undefined;

    const beatByIndex = new Map<number, SolvedBeat>();
    for (const sb of solvedScene.beats) {
      beatByIndex.set(sb.beatIndex, sb);
    }
    const totalRawBeats = resolvedPlan.scene.beats.length;

    // First pass: build timed entrances (needed for ATTENTION_BEFORE_ENTRANCE checks)
    interface EntranceTimingSpan {
      readonly frameTarget: FrameTarget;
      readonly targetKey: string;
      readonly ownerNodeId: string;
      readonly tStart: number;
    }
    const entranceSpans: EntranceTimingSpan[] = [];

    for (const entry of resolvedPlan.actions) {
      const solvedBeat = beatByIndex.get(entry.beatIndex);
      if (solvedBeat === undefined) {
        continue;
      }
      const action = entry.action;
      const delay = action.delaySec ?? 0;
      const tStart = normalizeZero(solvedBeat.startSec + delay);

      if (entry.entranceItems.length > 0) {
        let itemDur = 0;
        let stagger = 0;
        let maxEndSec = tStart;
        let revealChartTargets: Map<number, TimedRevealChartTarget> | undefined;

        switch (action.effect) {
          case "reveal": {
            itemDur = action.durationSec ?? DEFAULT_REVEAL_DURATION_SEC;
            stagger = action.staggerSec ?? DEFAULT_REVEAL_STAGGER_SEC;
            let maxSlot = 0;
            for (const item of entry.entranceItems) {
              if (item.staggerSlot > maxSlot) {
                maxSlot = item.staggerSlot;
              }
              entranceSpans.push({
                frameTarget: item.frameTarget,
                targetKey: item.targetKey,
                ownerNodeId: item.ownerNodeId,
                tStart: normalizeZero(tStart + item.staggerSlot * stagger),
              });
            }
            maxEndSec = normalizeZero(tStart + maxSlot * stagger + itemDur);
            break;
          }
          case "revealChart": {
            const resolvedList = actionResolvedTargets(entry);
            const firstOwner = resolvedList[0]?.ownerNode;
            const firstPreset: ChartPreset =
              firstOwner?.detail?.type === "chart" ? firstOwner.detail.preset : "timelineBars";
            const firstDefaults = DEFAULT_REVEAL_CHART_TIMING[firstPreset];
            const targetStagger = action.staggerSec ?? firstDefaults.staggerSec;
            itemDur = action.durationSec ?? firstDefaults.durationSec;
            stagger = targetStagger;
            revealChartTargets = new Map<number, TimedRevealChartTarget>();
            maxEndSec = tStart;

            for (let k = 0; k < resolvedList.length; k += 1) {
              const rt = resolvedList[k];
              const owner = rt?.ownerNode;
              if (rt === undefined || owner?.detail?.type !== "chart") {
                continue;
              }
              const chart = owner.detail;
              const preset = chart.preset;
              const defaults = DEFAULT_REVEAL_CHART_TIMING[preset];
              const itemDurK = action.durationSec ?? defaults.durationSec;
              const internalStaggerK = action.staggerSec ?? defaults.staggerSec;
              const targetStartK = normalizeZero(tStart + k * targetStagger);
              const isWholeSankey = rt.selectorType === "node" && preset === "sankey";
              const isSankeyPath = rt.selectorType === "sankeyPath";
              const wholeSankeyTiming = isWholeSankey
                ? createWholeSankeyTiming(chart, targetStartK, itemDurK, internalStaggerK)
                : undefined;

              let targetEndK = normalizeZero(targetStartK + itemDurK);
              if (wholeSankeyTiming !== undefined) {
                for (const item of entry.entranceItems) {
                  if (item.targetIndex !== k) {
                    continue;
                  }
                  let itemStart = targetStartK;
                  if (item.frameTarget.type === "chart") {
                    if (item.frameTarget.target.kind === "sankeyStage") {
                      itemStart = wholeSankeyTiming.stageWindow(
                        item.frameTarget.target.stageIndex,
                      ).start;
                    } else if (item.frameTarget.target.kind === "sankeyLink") {
                      itemStart = wholeSankeyTiming.linkWindow(
                        item.frameTarget.target.sourceId,
                        item.frameTarget.target.targetId,
                      ).start;
                    }
                  }
                  entranceSpans.push({
                    frameTarget: item.frameTarget,
                    targetKey: item.targetKey,
                    ownerNodeId: item.ownerNodeId,
                    tStart: itemStart,
                  });
                }
                targetEndK = wholeSankeyTiming.maxEndSec;
              } else if (isSankeyPath) {
                let maxHopEnd = targetStartK;
                for (const item of entry.entranceItems) {
                  if (item.targetIndex !== k) {
                    continue;
                  }
                  const hop = item.sankeyPathHopIndex ?? 0;
                  const itemStart = normalizeZero(targetStartK + hop * itemDurK);
                  const itemEnd = normalizeZero(itemStart + itemDurK);
                  if (itemEnd > maxHopEnd) {
                    maxHopEnd = itemEnd;
                  }
                  entranceSpans.push({
                    frameTarget: item.frameTarget,
                    targetKey: item.targetKey,
                    ownerNodeId: item.ownerNodeId,
                    tStart: itemStart,
                  });
                }
                targetEndK = maxHopEnd;
              } else {
                let maxSlotK = 0;
                for (const item of entry.entranceItems) {
                  if (item.targetIndex !== k) {
                    continue;
                  }
                  if (item.staggerSlot > maxSlotK) {
                    maxSlotK = item.staggerSlot;
                  }
                  entranceSpans.push({
                    frameTarget: item.frameTarget,
                    targetKey: item.targetKey,
                    ownerNodeId: item.ownerNodeId,
                    tStart: normalizeZero(targetStartK + item.staggerSlot * internalStaggerK),
                  });
                }
                targetEndK = normalizeZero(targetStartK + maxSlotK * internalStaggerK + itemDurK);
              }

              revealChartTargets.set(k, {
                targetIndex: k,
                ownerNodeId: owner.id,
                preset,
                isSankeyPath,
                targetStartSec: targetStartK,
                itemDurationSec: itemDurK,
                internalStaggerSec: internalStaggerK,
                targetEndSec: targetEndK,
                ...(wholeSankeyTiming !== undefined ? { wholeSankeyTiming } : {}),
              });
              if (targetEndK > maxEndSec) {
                maxEndSec = targetEndK;
              }
            }

            for (const autoMark of entry.autoChartMarks) {
              if (isAutoChartMarkOwned(autoMark, resolvedPlan)) {
                const targetInfo = revealChartTargets.get(autoMark.targetIndex);
                entranceSpans.push({
                  frameTarget: autoMark.frameTarget,
                  targetKey: autoMark.targetKey,
                  ownerNodeId: autoMark.ownerNodeId,
                  tStart: targetInfo?.targetStartSec ?? tStart,
                });
              }
            }
            break;
          }
          case "draw": {
            itemDur = action.durationSec ?? DEFAULT_DRAW_DURATION_SEC;
            stagger = action.staggerSec ?? DEFAULT_DRAW_STAGGER_SEC;
            let maxSlot = 0;
            for (const item of entry.entranceItems) {
              if (item.staggerSlot > maxSlot) {
                maxSlot = item.staggerSlot;
              }
              entranceSpans.push({
                frameTarget: item.frameTarget,
                targetKey: item.targetKey,
                ownerNodeId: item.ownerNodeId,
                tStart: normalizeZero(tStart + item.staggerSlot * stagger),
              });
            }
            maxEndSec = normalizeZero(tStart + maxSlot * stagger + itemDur);
            for (const autoLbl of entry.autoConnectorLabels) {
              if (!resolvedPlan.explicitEntranceKeys.has(autoLbl.targetKey)) {
                entranceSpans.push({
                  frameTarget: autoLbl.frameTarget,
                  targetKey: autoLbl.targetKey,
                  ownerNodeId: autoLbl.ownerNodeId,
                  tStart: normalizeZero(tStart + autoLbl.staggerSlot * stagger),
                });
              }
            }
            break;
          }
          case "revealRows": {
            itemDur = action.durationSec ?? DEFAULT_REVEAL_ROWS_DURATION_SEC;
            stagger = action.staggerSec ?? DEFAULT_REVEAL_ROWS_STAGGER_SEC;
            let maxSlot = 0;
            for (const item of entry.entranceItems) {
              if (item.staggerSlot > maxSlot) {
                maxSlot = item.staggerSlot;
              }
              entranceSpans.push({
                frameTarget: item.frameTarget,
                targetKey: item.targetKey,
                ownerNodeId: item.ownerNodeId,
                tStart: normalizeZero(tStart + item.staggerSlot * stagger),
              });
            }
            maxEndSec = normalizeZero(tStart + maxSlot * stagger + itemDur);
            break;
          }
          case "highlight":
          case "emphasisBox":
          case "zoom":
            break;
          default: {
            const exhaustive: never = action;
            throw new F10Error("INVALID_VALUE", `unexpected ActionSpec: ${String(exhaustive)}`);
          }
        }

        const beatLimit = Math.min(solvedBeat.endSec, solvedScene.transitionStartSec);
        if (maxEndSec > beatLimit + TIMING_EPS_SEC) {
          diagnostics.push({
            code: "ACTION_EXCEEDS_BEAT",
            severity: "warning",
            sceneIndex: solvedScene.sceneIndex,
            beatIndex: entry.beatIndex,
            pageId: solvedScene.pageId,
            target: entry.targetDescription,
            message: `${action.effect} on "${entry.targetDescription}" ends at ${maxEndSec.toFixed(2)}s, exceeding beat limit ${beatLimit.toFixed(2)}s`,
          });
        }

        entrances.push({
          entry,
          tStart,
          itemDurationSec: itemDur,
          staggerSec: stagger,
          maxEndSec,
          ...(revealChartTargets !== undefined ? { revealChartTargets } : {}),
        });
      }
    }

    const checkAttentionBeforeEntrance = (entry: ResolvedActionEntry, tStart: number): void => {
      const resolvedList = actionResolvedTargets(entry);
      if (resolvedList.length === 0) {
        return;
      }

      let latestEntranceStart: number | undefined;
      for (const rt of resolvedList) {
        const targetFts: readonly FrameTarget[] =
          rt.selectorType === "sankeyPath" ? rt.pathTargets : [rt.frameTarget];
        const ownerId = rt.ownerNode?.id;

        for (const targetFt of targetFts) {
          const targetKey = frameTargetKey(targetFt);
          for (const span of entranceSpans) {
            const matchesDirectly =
              span.targetKey === targetKey ||
              frameTargetsOverlapForEntrance(targetFt, span.frameTarget, resolvedPlan.nodeById);
            const matchesOwnerContainer =
              ownerId !== undefined &&
              span.frameTarget.type === "node" &&
              span.frameTarget.id === ownerId;
            if (matchesDirectly || matchesOwnerContainer) {
              if (latestEntranceStart === undefined || span.tStart > latestEntranceStart) {
                latestEntranceStart = span.tStart;
              }
            }
          }
        }
      }

      if (latestEntranceStart !== undefined && tStart + TIMING_EPS_SEC < latestEntranceStart) {
        diagnostics.push({
          code: "ATTENTION_BEFORE_ENTRANCE",
          severity: "warning",
          sceneIndex: solvedScene.sceneIndex,
          beatIndex: entry.beatIndex,
          pageId: solvedScene.pageId,
          target: entry.targetDescription,
          message: `${entry.action.effect} on "${entry.targetDescription}" starts at ${tStart.toFixed(2)}s before target entrance at ${latestEntranceStart.toFixed(2)}s`,
        });
      }
    };

    const resolveAttentionWindow = (
      entry: ResolvedActionEntry,
      solvedBeat: SolvedBeat,
      at: number | undefined,
      untilAt: number | undefined,
      delaySec: number | undefined,
      until: AttentionUntil | undefined,
      releaseDurationSec: number,
    ):
      | { readonly tStart: number; readonly relStart: number; readonly relEnd: number }
      | undefined => {
      if ((at !== undefined || untilAt !== undefined) && solvedBeat.speechDurationSec <= 0) {
        diagnostics.push({
          code: "INVALID_BEAT_TIMING",
          severity: "error",
          sceneIndex: solvedScene.sceneIndex,
          beatIndex: entry.beatIndex,
          pageId: solvedScene.pageId,
          target: entry.targetDescription,
          message: `${entry.action.effect} fractional timing (at/untilAt) requires speechDurationSec > 0 on beat "${solvedBeat.beatKey}"`,
        });
        hasTimingError = true;
        return undefined;
      }
      const tStart =
        at !== undefined
          ? normalizeZero(solvedBeat.startSec + at * solvedBeat.speechDurationSec)
          : normalizeZero(solvedBeat.startSec + (delaySec ?? 0));
      if (untilAt !== undefined) {
        const relStart = normalizeZero(
          solvedBeat.startSec + untilAt * solvedBeat.speechDurationSec,
        );
        const relEnd = normalizeZero(
          Math.min(relStart + releaseDurationSec, solvedScene.transitionStartSec),
        );
        return { tStart, relStart, relEnd };
      }
      const { relStart, relEnd } = computeReleaseWindow(
        until ?? "nextBeat",
        entry.beatIndex,
        tStart,
        releaseDurationSec,
        beatByIndex,
        totalRawBeats,
        solvedScene.transitionStartSec,
      );
      return { tStart, relStart, relEnd };
    };

    // Second pass: attention actions
    for (const entry of resolvedPlan.actions) {
      const solvedBeat = beatByIndex.get(entry.beatIndex);
      if (solvedBeat === undefined) {
        continue;
      }
      const action = entry.action;

      switch (action.effect) {
        case "highlight": {
          const resolvedList = actionResolvedTargets(entry);
          const isPageRectSpotlight = resolvedList.length === 0 && action.rect !== undefined;
          if (!isPageRectSpotlight && resolvedList.length === 0) {
            break;
          }
          const dimOpacity = action.dimOpacity ?? defaultDimOpacity;
          const rampInSec = DEFAULT_ATTENTION_RAMP_IN_SEC;
          const releaseDurationSec = defaultReleaseDur;
          const win = resolveAttentionWindow(
            entry,
            solvedBeat,
            action.at,
            action.untilAt,
            action.delaySec,
            action.until,
            releaseDurationSec,
          );
          if (win === undefined) {
            break;
          }
          const { tStart, relStart, relEnd } = win;
          const cohortKey = `${entry.beatIndex}:${tStart}`;

          const beatLimit = Math.min(solvedBeat.endSec, solvedScene.transitionStartSec);
          if (tStart + rampInSec > beatLimit + TIMING_EPS_SEC) {
            diagnostics.push({
              code: "ACTION_EXCEEDS_BEAT",
              severity: "warning",
              sceneIndex: solvedScene.sceneIndex,
              beatIndex: entry.beatIndex,
              pageId: solvedScene.pageId,
              target: entry.targetDescription,
              message: `${action.effect} ramp-in on "${entry.targetDescription}" ends at ${(tStart + rampInSec).toFixed(2)}s, exceeding beat limit ${beatLimit.toFixed(2)}s`,
            });
          }
          if (resolvedList.length > 0) {
            checkAttentionBeforeEntrance(entry, tStart);
          }

          if (isPageRectSpotlight && action.rect !== undefined) {
            const region: EmphasisBox["region"] = {
              type: "rect",
              x: action.rect.x,
              y: action.rect.y,
              width: action.rect.width,
              height: action.rect.height,
            };
            const padding = action.padding ?? DEFAULT_EMPHASIS_PADDING;
            const radius = action.radius ?? DEFAULT_EMPHASIS_RADIUS;
            pageSpotlightsRaw.push({
              actionIndex: entry.actionIndex,
              beatIndex: entry.beatIndex,
              cohortKey,
              region,
              cutoutKey: spotlightCutoutKey(region, padding, radius),
              padding,
              radius,
              dimOpacity,
              tStart,
              rampInSec,
              releaseDurationSec,
              relStart,
              relEnd,
            });
            break;
          }

          const pushToPool = (
            map: Map<string, Omit<TimedSpotlightAction, "effectiveRampInSec">[]>,
            id: string,
            rawSpot: Omit<TimedSpotlightAction, "effectiveRampInSec">,
          ): void => {
            const list = map.get(id) ?? [];
            list.push(rawSpot);
            map.set(id, list);
          };

          const seenChartTargetKeys = new Set<string>();
          for (const rt of resolvedList) {
            if (rt.selectorType === "sankeyPath") {
              const ownerNodeId = rt.ownerNode.id;
              for (const pt of rt.pathTargets) {
                const targetKey = frameTargetKey(pt);
                if (seenChartTargetKeys.has(targetKey)) {
                  continue;
                }
                seenChartTargetKeys.add(targetKey);
                pushToPool(chartSpotlightsRaw, ownerNodeId, {
                  actionIndex: entry.actionIndex,
                  beatIndex: entry.beatIndex,
                  cohortKey,
                  target: pt,
                  targetKey,
                  ownerNodeId,
                  isMarkHighlight: false,
                  dimOpacity,
                  tStart,
                  rampInSec,
                  releaseDurationSec,
                  relStart,
                  relEnd,
                });
              }
              continue;
            }

            if (
              rt.selectorType === "node" ||
              rt.selectorType === "span" ||
              rt.selectorType === "svgElement"
            ) {
              const isSpan = rt.selectorType === "span";
              const region: EmphasisBox["region"] = { type: "target", target: rt.frameTarget };
              const padding =
                action.padding ??
                (isSpan ? DEFAULT_SPAN_EMPHASIS_PADDING : DEFAULT_EMPHASIS_PADDING);
              const radius =
                action.radius ?? (isSpan ? DEFAULT_SPAN_EMPHASIS_RADIUS : DEFAULT_EMPHASIS_RADIUS);
              pageSpotlightsRaw.push({
                actionIndex: entry.actionIndex,
                beatIndex: entry.beatIndex,
                cohortKey,
                region,
                cutoutKey: spotlightCutoutKey(region, padding, radius),
                padding,
                radius,
                dimOpacity,
                tStart,
                rampInSec,
                releaseDurationSec,
                relStart,
                relEnd,
              });
              continue;
            }

            if (rt.ownerNode === undefined) {
              continue;
            }
            const ownerNodeId = rt.ownerNode.id;
            const targetKey = frameTargetKey(rt.frameTarget);
            if (rt.frameTarget.type === "chart") {
              if (seenChartTargetKeys.has(targetKey)) {
                continue;
              }
              seenChartTargetKeys.add(targetKey);
            }
            const rawSpot: Omit<TimedSpotlightAction, "effectiveRampInSec"> = {
              actionIndex: entry.actionIndex,
              beatIndex: entry.beatIndex,
              cohortKey,
              target: rt.frameTarget,
              targetKey,
              ownerNodeId,
              isMarkHighlight:
                rt.frameTarget.type === "chart" && rt.frameTarget.target.kind === "mark",
              ...(rt.diagramAnchorName !== undefined
                ? { diagramAnchorName: rt.diagramAnchorName }
                : {}),
              dimOpacity,
              tStart,
              rampInSec,
              releaseDurationSec,
              relStart,
              relEnd,
            };

            if (rt.selectorType === "diagramAnchor") {
              pushToPool(diagramAnchorSpotlightsRaw, ownerNodeId, rawSpot);
            } else if (rt.frameTarget.type === "chart") {
              pushToPool(chartSpotlightsRaw, ownerNodeId, rawSpot);
            } else if (
              rt.frameTarget.type === "tableBodyRow" ||
              rt.frameTarget.type === "tableHeaderRow" ||
              rt.frameTarget.type === "tableCell"
            ) {
              pushToPool(tableRowSpotlightsRaw, ownerNodeId, rawSpot);
            } else if (rt.frameTarget.type === "tableColumn") {
              pushToPool(tableColSpotlightsRaw, ownerNodeId, rawSpot);
            } else if (rt.frameTarget.type === "listItem") {
              pushToPool(listSpotlightsRaw, ownerNodeId, rawSpot);
            } else if (
              rt.frameTarget.type === "diagramConnector" ||
              rt.frameTarget.type === "diagramBusBranch"
            ) {
              pushToPool(diagramSpotlightsRaw, ownerNodeId, rawSpot);
            }
          }
          break;
        }
        case "emphasisBox": {
          const drawDurationSec = action.durationSec ?? DEFAULT_EMPHASIS_DRAW_DURATION_SEC;
          const releaseDurationSec = defaultReleaseDur;
          const win = resolveAttentionWindow(
            entry,
            solvedBeat,
            action.at,
            action.untilAt,
            action.delaySec,
            action.until,
            releaseDurationSec,
          );
          if (win === undefined) {
            break;
          }
          const { tStart, relStart, relEnd } = win;

          const beatLimit = Math.min(solvedBeat.endSec, solvedScene.transitionStartSec);
          if (tStart + drawDurationSec > beatLimit + TIMING_EPS_SEC) {
            diagnostics.push({
              code: "ACTION_EXCEEDS_BEAT",
              severity: "warning",
              sceneIndex: solvedScene.sceneIndex,
              beatIndex: entry.beatIndex,
              pageId: solvedScene.pageId,
              target: entry.targetDescription,
              message: `emphasisBox draw on "${entry.targetDescription}" ends at ${(tStart + drawDurationSec).toFixed(2)}s, exceeding beat limit ${beatLimit.toFixed(2)}s`,
            });
          }
          if (entry.resolvedTarget !== undefined) {
            checkAttentionBeforeEntrance(entry, tStart);
          }

          const region: EmphasisBox["region"] | undefined =
            entry.resolvedTarget !== undefined && entry.resolvedTarget.selectorType !== "sankeyPath"
              ? { type: "target", target: entry.resolvedTarget.frameTarget }
              : action.rect !== undefined
                ? {
                    type: "rect",
                    x: action.rect.x,
                    y: action.rect.y,
                    width: action.rect.width,
                    height: action.rect.height,
                  }
                : undefined;

          if (region !== undefined) {
            const style: EmphasisStyle = action.style ?? "box";
            const isSpan = entry.resolvedTarget?.selectorType === "span";
            const defaultPadding = isSpan
              ? style === "underline"
                ? DEFAULT_SPAN_UNDERLINE_PADDING
                : DEFAULT_SPAN_EMPHASIS_PADDING
              : DEFAULT_EMPHASIS_PADDING;
            const defaultRadius = isSpan ? DEFAULT_SPAN_EMPHASIS_RADIUS : DEFAULT_EMPHASIS_RADIUS;
            const strokeColor =
              style === "wash" ? undefined : (action.strokeColor ?? defaultEmphasisColor);
            const fillColor =
              style === "wash"
                ? (action.fillColor ?? defaultEmphasisWashColor)
                : style === "box"
                  ? action.fillColor
                  : undefined;
            emphasisBoxes.push({
              beatIndex: entry.beatIndex,
              region,
              style,
              ...(strokeColor !== undefined ? { strokeColor } : {}),
              strokeWidth: action.strokeWidth ?? DEFAULT_EMPHASIS_STROKE_WIDTH,
              ...(fillColor !== undefined ? { fillColor } : {}),
              fillBlend: action.fillBlend ?? "auto",
              padding: action.padding ?? defaultPadding,
              radius: action.radius ?? defaultRadius,
              tStart,
              drawDurationSec,
              relStart,
              relEnd,
            });
          }
          break;
        }
        case "zoom": {
          const durationSec = action.durationSec ?? DEFAULT_ZOOM_DURATION_SEC;
          const paddingPt = action.paddingPt ?? DEFAULT_ZOOM_PADDING_PT;
          const maxZoom = action.maxZoom ?? DEFAULT_ZOOM_MAX_ZOOM;
          const releaseDurationSec = defaultReleaseDur;
          const win = resolveAttentionWindow(
            entry,
            solvedBeat,
            action.at,
            action.untilAt,
            action.delaySec,
            action.until,
            releaseDurationSec,
          );
          if (win === undefined) {
            break;
          }
          const { tStart, relStart, relEnd } = win;

          const beatLimit = Math.min(solvedBeat.endSec, solvedScene.transitionStartSec);
          if (tStart + durationSec > beatLimit + TIMING_EPS_SEC) {
            diagnostics.push({
              code: "ACTION_EXCEEDS_BEAT",
              severity: "warning",
              sceneIndex: solvedScene.sceneIndex,
              beatIndex: entry.beatIndex,
              pageId: solvedScene.pageId,
              target: entry.targetDescription,
              message: `zoom on "${entry.targetDescription}" ends at ${(tStart + durationSec).toFixed(2)}s, exceeding beat limit ${beatLimit.toFixed(2)}s`,
            });
          }
          const resolvedList = actionResolvedTargets(entry);
          if (resolvedList.length > 0) {
            checkAttentionBeforeEntrance(entry, tStart);
          }

          if (cameraViewport !== undefined) {
            const subjectRect =
              resolvedList.length > 0 ? computeUnionRect(resolvedList) : action.rect;
            if (subjectRect !== undefined) {
              const targetPose = computeZoomTargetPose(
                cameraViewport,
                subjectRect,
                paddingPt,
                maxZoom,
              );
              rawZooms.push({
                beatIndex: entry.beatIndex,
                actionIndex: entry.actionIndex,
                tStart,
                durationSec,
                relStart,
                relEnd,
                targetPose,
              });
            }
          }
          break;
        }
        case "reveal":
        case "revealRows":
        case "revealChart":
        case "draw":
          break;
        default: {
          const exhaustive: never = action;
          throw new F10Error("INVALID_VALUE", `unexpected ActionSpec: ${String(exhaustive)}`);
        }
      }
    }

    const coupledPageSpotlights = coupleConsecutiveSpotlights(pageSpotlightsRaw);
    const coupleMap = (
      raw: Map<string, Omit<TimedSpotlightAction, "effectiveRampInSec">[]>,
    ): ReadonlyMap<string, readonly TimedSpotlightAction[]> => {
      const res = new Map<string, readonly TimedSpotlightAction[]>();
      for (const [id, list] of raw.entries()) {
        res.set(
          id,
          coupleSubTargetSpotlightsWithPage(
            coupleConsecutiveSpotlights(list),
            coupledPageSpotlights,
            resolvedPlan.nodeById,
            resolvedPlan.spanById,
          ),
        );
      }
      return res;
    };

    const cameraSegments =
      cameraViewport !== undefined && rawZooms.length > 0
        ? compileCameraSegments(rawZooms, cameraViewport)
        : [];

    compiledScenes.push({
      solvedScene,
      resolvedPlan,
      entrances,
      chartSpotlightsByNode: coupleMap(chartSpotlightsRaw),
      tableRowSpotlightsByNode: coupleMap(tableRowSpotlightsRaw),
      tableColSpotlightsByNode: coupleMap(tableColSpotlightsRaw),
      listSpotlightsByNode: coupleMap(listSpotlightsRaw),
      diagramSpotlightsByNode: coupleMap(diagramSpotlightsRaw),
      diagramAnchorSpotlightsByNode: coupleMap(diagramAnchorSpotlightsRaw),
      pageSpotlights: coupledPageSpotlights.map((entry) => entry.action),
      emphasisBoxes,
      ...(cameraViewport !== undefined ? { cameraViewport } : {}),
      cameraSegments,
    });
  }

  const hasHardErrors = hasTimingError || diagnostics.some((diag) => diag.severity === "error");

  if (hasHardErrors || solvedScenes.length === 0 || cursorFrame === 0) {
    return {
      diagnostics,
      resolved,
      ...(solvedScenes.length > 0 && !hasTimingError ? { solvedScenes } : {}),
    };
  }

  // Evaluate every integer CFR frame and coalesce contiguous identical RenderUnits
  const totalFrames = cursorFrame;
  const durationSec = normalizeZero(totalFrames / fps);

  const evaluateUnitAtFrame = (frame: number): RenderUnit => {
    // Locate scene containing `frame`
    let sceneIdx = 0;
    for (let i = 0; i < compiledScenes.length; i += 1) {
      const sc = compiledScenes[i];
      if (
        sc !== undefined &&
        frame >= sc.solvedScene.startFrame &&
        frame < sc.solvedScene.endFrame
      ) {
        sceneIdx = i;
        break;
      }
    }
    const scData = compiledScenes[sceneIdx];
    if (scData === undefined) {
      throw new F10Error("INVALID_VALUE", `frame ${frame} out of timeline range`);
    }
    const sc = scData.solvedScene;

    // Cross-page transition frame
    if (sc.transitionFrames > 0 && frame >= sc.transitionStartFrame) {
      const nextData = compiledScenes[sceneIdx + 1];
      if (nextData === undefined || sc.transition.type === "cut") {
        throw new F10Error("INVALID_VALUE", `invalid transition state at frame ${frame}`);
      }
      const k = frame - sc.transitionStartFrame;
      const u = (k + 1) / (sc.transitionFrames + 1);
      const progress = easeInOutCubic(u);

      const fromState = evaluateSceneFrameState(scData, sc.transitionStartSec);
      const toState = evaluateSceneFrameState(nextData, nextData.solvedScene.startSec);

      const kind: TransitionSpec["kind"] =
        sc.transition.type === "fade"
          ? { type: "fade" }
          : { type: "slide", direction: sc.transition.direction };

      const transition: TransitionSpec = {
        kind,
        progress,
        ...(!isEmptyFrameState(fromState) ? { fromState } : {}),
        ...(!isEmptyFrameState(toState) ? { toState } : {}),
      };

      return {
        type: "transition",
        fromPage: sc.page,
        fromPageId: sc.pageId,
        fromSceneIndex: sc.sceneIndex,
        toPage: nextData.solvedScene.page,
        toPageId: nextData.solvedScene.pageId,
        toSceneIndex: nextData.solvedScene.sceneIndex,
        transition,
      };
    }

    // Normal scene frame
    const t = normalizeZero(frame / fps);
    const state = evaluateSceneFrameState(scData, t);
    return {
      type: "frame",
      page: sc.page,
      pageId: sc.pageId,
      sceneIndex: sc.sceneIndex,
      state,
    };
  };

  const renderPlan: FrameRun[] = [];
  let prevKey: string | undefined;
  let currentStart = 0;
  let currentCount = 0;
  let currentUnit: RenderUnit | undefined;

  const flushRun = (): void => {
    if (currentUnit === undefined || currentCount <= 0) {
      return;
    }
    renderPlan.push({
      startFrame: currentStart,
      repeatCount: currentCount,
      isStaticHold: currentUnit.type === "frame" && currentCount > 1,
      unit: currentUnit,
    });
  };

  for (let f = 0; f < totalFrames; f += 1) {
    const unit = evaluateUnitAtFrame(f);
    const key = JSON.stringify(unit);
    if (prevKey !== undefined && key === prevKey) {
      currentCount += 1;
    } else {
      flushRun();
      prevKey = key;
      currentStart = f;
      currentCount = 1;
      currentUnit = unit;
    }
  }
  flushRun();

  let activeFrames = 0;
  let staticHoldFrames = 0;
  let transitionFramesTotal = 0;
  for (const run of renderPlan) {
    if (run.unit.type === "transition") {
      transitionFramesTotal += run.repeatCount;
    } else if (run.isStaticHold) {
      staticHoldFrames += run.repeatCount;
    } else {
      activeFrames += run.repeatCount;
    }
  }

  const stateAt = (frame: number): RenderUnit => {
    if (
      typeof frame !== "number" ||
      !Number.isSafeInteger(frame) ||
      frame < 0 ||
      frame >= totalFrames
    ) {
      throw new F10Error(
        "INVALID_VALUE",
        `frame (${String(frame)}) must be an integer in [0, ${totalFrames - 1}]`,
      );
    }
    // Binary search over contiguous renderPlan
    let lo = 0;
    let hi = renderPlan.length - 1;
    while (lo <= hi) {
      const mid = (lo + hi) >>> 1;
      const run = renderPlan[mid];
      if (run === undefined) {
        break;
      }
      if (frame < run.startFrame) {
        hi = mid - 1;
      } else if (frame >= run.startFrame + run.repeatCount) {
        lo = mid + 1;
      } else {
        return run.unit;
      }
    }
    throw new F10Error("INVALID_VALUE", `frame ${frame} not found in renderPlan`);
  };

  const timeline: SolvedVideoTimeline = {
    video: { widthPx: video.widthPx, heightPx: video.heightPx, fps: video.fps },
    totalFrames,
    durationSec,
    scenes: solvedScenes,
    renderPlan,
    uniqueRenderUnits: renderPlan.length,
    activeFrames,
    staticHoldFrames,
    transitionFrames: transitionFramesTotal,
    stateAt,
  };

  return {
    diagnostics,
    resolved,
    solvedScenes,
    timeline,
  };
}

export function analyzeVideoTimeline(input: SolveVideoTimelineInput): AnalyzedVideoTimeline {
  const resolved = resolveStoryboard(input.storyboard, input.targets, input.video);
  return analyzeResolvedVideoTimeline({
    resolved,
    video: input.video,
    ...(input.beatDurations !== undefined ? { beatDurations: input.beatDurations } : {}),
    ...(input.estimateMissingDurations !== undefined
      ? { estimateMissingDurations: input.estimateMissingDurations }
      : {}),
  });
}

/**
 * Solves an audio-driven CFR timeline from a `StoryboardSpec`, `DocumentTargets`, and `VideoConfig`.
 * Fails fast with `F10Error("INVALID_VALUE")` if any hard error exists.
 */
export function solveVideoTimeline(input: SolveVideoTimelineInput): SolvedVideoTimeline {
  const analyzed = analyzeVideoTimeline(input);
  const errors = analyzed.diagnostics.filter((d) => d.severity === "error");
  if (errors.length > 0 || analyzed.timeline === undefined) {
    const first = errors[0];
    const summary =
      first !== undefined
        ? `${first.code}: ${first.message}${errors.length > 1 ? ` (+${errors.length - 1} more error(s))` : ""}`
        : "unable to solve video timeline";
    throw new F10Error("INVALID_VALUE", summary);
  }
  return analyzed.timeline;
}
