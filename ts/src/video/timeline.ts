/**
 * Audio-driven constant-frame-rate (CFR) timeline solver, 14-action kinematics,
 * zero-flash spotlight cross-fading, cross-page transition composition, and
 * contiguous `(RenderUnit, repeatCount)` run-length deduplication.
 */

import type {
  ArrowheadReveal,
  CaptionMode,
  CaptionOverlay,
  CaptionStyle,
  ChartPart,
  ChartRole,
  ChartTarget,
  ChartTargets,
  ClipOverride,
  DiagramTargets,
  EmphasisBox,
  FrameState,
  FrameTarget,
  ImageTransform,
  MarkerReveal,
  StrokeReveal,
  StrokeRevealMode,
  TargetOverride,
  TextCursor,
  TextReveal,
  Transform2D,
  TransformAnchor,
  TransitionSpec,
} from "../audit.js";
import { F10Error } from "../errors.js";
import {
  clamp01,
  easeInOutCubic,
  easeOutCubic,
  lateFade,
  lerp,
  linear,
  normalizeZero,
  popOvershootScale,
} from "./easing.js";
import { beatKey, estimateSpeechDurationSec, resolveBeatSpeech } from "./pronunciation.js";
import {
  HORIZONTAL_BAR_PRESETS,
  STACKED_BAR_PRESETS,
  chartTargetKey,
  frameTargetKey,
  frameTargetsOverlapForEntrance,
  resolveStoryboard,
} from "./resolver.js";
import type {
  ResolvedActionEntry,
  ResolvedScenePlan,
  ResolvedStoryboardResult,
} from "./resolver.js";
import {
  DEFAULT_ATTENTION_RAMP_IN_SEC,
  DEFAULT_BEAT_PAUSE_SEC,
  DEFAULT_DIM_OPACITY,
  DEFAULT_DRAW_CONNECTOR_DURATION_SEC,
  DEFAULT_DRAW_CONNECTOR_STAGGER_SEC,
  DEFAULT_DRAW_LINE_DURATION_SEC,
  DEFAULT_DRAW_LINE_STAGGER_SEC,
  DEFAULT_EMPHASIS_COLOR,
  DEFAULT_EMPHASIS_PADDING,
  DEFAULT_EMPHASIS_PULSE_AMPLITUDE,
  DEFAULT_EMPHASIS_PULSE_PERIOD_SEC,
  DEFAULT_EMPHASIS_RADIUS,
  DEFAULT_EMPHASIS_STROKE_WIDTH,
  DEFAULT_GROW_BARS_DURATION_SEC,
  DEFAULT_GROW_BARS_STAGGER_SEC,
  DEFAULT_KEN_BURNS_FROM_SCALE,
  DEFAULT_KEN_BURNS_TO_SCALE,
  DEFAULT_POP_IN_DURATION_SEC,
  DEFAULT_POP_IN_FROM_SCALE,
  DEFAULT_POP_IN_OVERSHOOT,
  DEFAULT_PULSE_DURATION_SEC,
  DEFAULT_PULSE_SCALE,
  DEFAULT_RELEASE_DURATION_SEC,
  DEFAULT_REVEAL_DISTANCE_PT,
  DEFAULT_REVEAL_DURATION_SEC,
  DEFAULT_REVEAL_ROWS_DISTANCE_PT,
  DEFAULT_REVEAL_ROWS_DURATION_SEC,
  DEFAULT_REVEAL_ROWS_STAGGER_SEC,
  DEFAULT_SCENE_END_PAUSE_SEC,
  DEFAULT_STEP_BRIDGE_DURATION_SEC,
  DEFAULT_STEP_BRIDGE_STAGGER_SEC,
  DEFAULT_TRANSITION_DURATION_SEC,
  DEFAULT_TYPEWRITER_MIN_DURATION_SEC,
  DEFAULT_VOICE_SPEED,
  DEFAULT_WIPE_DURATION_SEC,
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
  StoryboardCaptionMode,
  StoryboardSpec,
  VideoAuditDiagnostic,
  VideoConfig,
} from "./spec.js";

export { beatKey };

const TIMING_EPS_SEC = 1e-6;
const WEIGHT_UNIT_EPS = 1e-12;
const CHART_OPACITY_EPS = 1e-6;

// ---------------------------------------------------------------------------
// Caption mode & style helpers
// ---------------------------------------------------------------------------

/**
 * Resolves the default burned-in caption mode from canvas aspect ratio:
 * `"safeZone"` for tall vertical presets (`heightPx * 2 >= widthPx * 3`, e.g., `9:16`),
 * `"outerBar"` otherwise (`16:9`, `1:1`, `4:5`).
 */
export function resolveDefaultCaptionMode(video: VideoConfig): "outerBar" | "safeZone" {
  return video.heightPx * 2 >= video.widthPx * 3 ? "safeZone" : "outerBar";
}

export function toBurnedCaptionMode(mode: StoryboardCaptionMode): CaptionMode {
  return mode === "outerBar" || mode === "safeZone" ? mode : "none";
}

export function mergeCaptionStyles(
  base: CaptionStyle | undefined,
  over: CaptionStyle | undefined,
): CaptionStyle | undefined {
  if (base === undefined && over === undefined) {
    return undefined;
  }
  if (over === undefined) {
    return base;
  }
  if (base === undefined) {
    return over;
  }
  const merged: CaptionStyle = {
    ...(over.fontFamilies !== undefined
      ? { fontFamilies: over.fontFamilies }
      : base.fontFamilies !== undefined
        ? { fontFamilies: base.fontFamilies }
        : {}),
    ...(over.fontSize !== undefined
      ? { fontSize: over.fontSize }
      : base.fontSize !== undefined
        ? { fontSize: base.fontSize }
        : {}),
    ...(over.fontWeight !== undefined
      ? { fontWeight: over.fontWeight }
      : base.fontWeight !== undefined
        ? { fontWeight: base.fontWeight }
        : {}),
    ...(over.italic !== undefined
      ? { italic: over.italic }
      : base.italic !== undefined
        ? { italic: base.italic }
        : {}),
    ...(over.leading !== undefined
      ? { leading: over.leading }
      : base.leading !== undefined
        ? { leading: base.leading }
        : {}),
    ...(over.textColor !== undefined
      ? { textColor: over.textColor }
      : base.textColor !== undefined
        ? { textColor: base.textColor }
        : {}),
    ...(over.backgroundColor !== undefined
      ? { backgroundColor: over.backgroundColor }
      : base.backgroundColor !== undefined
        ? { backgroundColor: base.backgroundColor }
        : {}),
    ...(over.borderColor !== undefined
      ? { borderColor: over.borderColor }
      : base.borderColor !== undefined
        ? { borderColor: base.borderColor }
        : {}),
    ...(over.align !== undefined
      ? { align: over.align }
      : base.align !== undefined
        ? { align: base.align }
        : {}),
    ...(over.barHeightRatio !== undefined
      ? { barHeightRatio: over.barHeightRatio }
      : base.barHeightRatio !== undefined
        ? { barHeightRatio: base.barHeightRatio }
        : {}),
    ...(over.safeZone !== undefined
      ? { safeZone: over.safeZone }
      : base.safeZone !== undefined
        ? { safeZone: base.safeZone }
        : {}),
  };
  return Object.keys(merged).length > 0 ? merged : undefined;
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

interface TimedSpotlightAction {
  readonly actionIndex: number;
  readonly beatIndex: number;
  readonly target: FrameTarget;
  readonly targetKey: string;
  readonly ownerNodeId: string;
  readonly isMarkHighlight: boolean;
  readonly dimOpacity: number;
  readonly until: AttentionUntil;
  readonly tStart: number;
  readonly rampInSec: number;
  readonly releaseDurationSec: number;
  readonly relStart: number;
  readonly relEnd: number;
  readonly effectiveRampInSec: number;
}

interface TimedEmphasisAction {
  readonly beatIndex: number;
  readonly region: EmphasisBox["region"];
  readonly strokeColor: string;
  readonly strokeWidth: number;
  readonly strokeStyle: NonNullable<EmphasisBox["strokeStyle"]>;
  readonly fillColor?: string;
  readonly padding: number;
  readonly radius: number;
  readonly pulse: boolean;
  readonly until: AttentionUntil;
  readonly tStart: number;
  readonly rampInSec: number;
  readonly relStart: number;
  readonly relEnd: number;
}

interface TimedPulseAction {
  readonly target: FrameTarget;
  readonly targetKey: string;
  readonly scale: number;
  readonly rotateDeg: number;
  readonly count: number;
  readonly tStart: number;
  readonly tEnd: number;
}

interface TimedKenBurnsAction {
  readonly target: FrameTarget;
  readonly targetKey: string;
  readonly imageNodeId: string;
  readonly fromScale: number;
  readonly toScale: number;
  readonly fromPanX: number;
  readonly toPanX: number;
  readonly fromPanY: number;
  readonly toPanY: number;
  readonly tStart: number;
  readonly tEnd: number;
  readonly explicitDuration: boolean;
}

interface TimedEntranceRecord {
  readonly entry: ResolvedActionEntry;
  readonly tStart: number;
  readonly itemDurationSec: number;
  readonly staggerSec: number;
  readonly maxEndSec: number;
}

interface CompiledSceneEvaluatorData {
  readonly solvedScene: SolvedScene;
  readonly resolvedPlan: ResolvedScenePlan;
  readonly captionStyle?: CaptionStyle;
  readonly entrances: readonly TimedEntranceRecord[];
  readonly chartSpotlightsByNode: ReadonlyMap<string, readonly TimedSpotlightAction[]>;
  readonly tableRowSpotlightsByNode: ReadonlyMap<string, readonly TimedSpotlightAction[]>;
  readonly tableColSpotlightsByNode: ReadonlyMap<string, readonly TimedSpotlightAction[]>;
  readonly listSpotlightsByNode: ReadonlyMap<string, readonly TimedSpotlightAction[]>;
  readonly diagramSpotlightsByNode: ReadonlyMap<string, readonly TimedSpotlightAction[]>;
  readonly emphasisBoxes: readonly TimedEmphasisAction[];
  readonly pulses: readonly TimedPulseAction[];
  readonly kenBurnsByImage: ReadonlyMap<string, readonly TimedKenBurnsAction[]>;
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

function coupleConsecutiveSpotlights(
  rawList: readonly Omit<TimedSpotlightAction, "effectiveRampInSec">[],
): readonly TimedSpotlightAction[] {
  const out: TimedSpotlightAction[] = [];
  for (let i = 0; i < rawList.length; i += 1) {
    const cur = rawList[i];
    if (cur === undefined) {
      continue;
    }
    let effectiveRampInSec = cur.rampInSec;
    // Find the latest outgoing action in the same pool from an earlier beat whose release window
    // contains or coincides with `cur.tStart`.
    for (let j = i - 1; j >= 0; j -= 1) {
      const prev = rawList[j];
      if (prev === undefined || prev.beatIndex >= cur.beatIndex || prev.until !== "nextBeat") {
        continue;
      }
      if (
        cur.tStart >= prev.relStart - TIMING_EPS_SEC &&
        cur.tStart < prev.relEnd - TIMING_EPS_SEC
      ) {
        effectiveRampInSec = Math.max(0, prev.relEnd - cur.tStart);
        break;
      }
    }
    out.push({ ...cur, effectiveRampInSec });
  }
  return out;
}

function evaluateAttentionWeight(
  t: number,
  tStart: number,
  rampInSec: number,
  until: AttentionUntil,
  relStart: number,
  relEnd: number,
): number {
  if (t < tStart - TIMING_EPS_SEC) {
    return 0;
  }
  const rampIn =
    rampInSec <= 0 ? 1 : t >= tStart + rampInSec ? 1 : easeInOutCubic((t - tStart) / rampInSec);

  if (until === "sceneEnd") {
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

function snapUnitWeight(sum: number): number {
  const clamped = clamp01(sum);
  return Math.abs(clamped - 1) <= WEIGHT_UNIT_EPS ? 1 : clamped;
}

interface ActiveSpotlightSample {
  readonly act: TimedSpotlightAction;
  readonly w: number;
}

interface PoolDimSummary {
  readonly W: number;
  readonly dimLevel: number;
}

function computePoolDim(samples: readonly ActiveSpotlightSample[]): PoolDimSummary {
  if (samples.length === 0) {
    return { W: 0, dimLevel: 1 };
  }
  const byBeat = new Map<number, { maxW: number; sumW: number; sumDimW: number }>();
  for (const { act, w } of samples) {
    const cur = byBeat.get(act.beatIndex);
    if (cur === undefined) {
      byBeat.set(act.beatIndex, { maxW: w, sumW: w, sumDimW: w * act.dimOpacity });
    } else {
      if (w > cur.maxW) {
        cur.maxW = w;
      }
      cur.sumW += w;
      cur.sumDimW += w * act.dimOpacity;
    }
  }
  let totalBeatW = 0;
  let totalBeatDimW = 0;
  for (const b of byBeat.values()) {
    const beatDim = b.sumW > 0 ? b.sumDimW / b.sumW : 1;
    totalBeatW += b.maxW;
    totalBeatDimW += b.maxW * beatDim;
  }
  const W = snapUnitWeight(totalBeatW);
  const effDim = totalBeatW > 0 ? totalBeatDimW / totalBeatW : 1;
  const dimLevel = normalizeZero(1 - W * (1 - effDim));
  return { W, dimLevel };
}

function computeMembershipShare(
  samples: readonly ActiveSpotlightSample[],
  W: number,
  matches: (act: TimedSpotlightAction) => boolean,
): number {
  if (W <= 0) {
    return 1;
  }
  const maxByBeat = new Map<number, number>();
  for (const { act, w } of samples) {
    if (!matches(act)) {
      continue;
    }
    const prev = maxByBeat.get(act.beatIndex) ?? 0;
    if (w > prev) {
      maxByBeat.set(act.beatIndex, w);
    }
  }
  let mSum = 0;
  for (const bw of maxByBeat.values()) {
    mSum += bw;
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
  rot: number;
  anchor?: TransformAnchor;
  hasTransform: boolean;
  clip?: ClipOverride;
  strokeReveal?: StrokeReveal;
  textReveal?: TextReveal;
  imageTransform?: ImageTransform;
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
        rot: 0,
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
    if (tr.rotateDeg !== undefined) {
      entry.rot = normalizeZero(entry.rot + tr.rotateDeg);
    }
    if (tr.anchor !== undefined) {
      // Preserve baseline/topLeft/point anchors over default center anchor
      if (entry.anchor === undefined || entry.anchor.type === "center") {
        entry.anchor = tr.anchor;
      }
    }
  }

  setClip(target: FrameTarget, clip: ClipOverride): void {
    const entry = this.#getOrCreate(target);
    entry.clip = clip;
  }

  setStrokeReveal(target: FrameTarget, sr: StrokeReveal): void {
    const entry = this.#getOrCreate(target);
    entry.strokeReveal = sr;
  }

  setTextReveal(target: FrameTarget, tr: TextReveal): void {
    const entry = this.#getOrCreate(target);
    entry.textReveal = tr;
  }

  setImageTransform(target: FrameTarget, it: ImageTransform): void {
    const entry = this.#getOrCreate(target);
    entry.imageTransform = it;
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
        const isIdentity =
          entry.tx === 0 && entry.ty === 0 && entry.sx === 1 && entry.sy === 1 && entry.rot === 0;
        if (!isIdentity) {
          transform = {
            ...(entry.tx !== 0 ? { translateX: normalizeZero(entry.tx) } : {}),
            ...(entry.ty !== 0 ? { translateY: normalizeZero(entry.ty) } : {}),
            ...(entry.sx !== 1 ? { scaleX: normalizeZero(entry.sx) } : {}),
            ...(entry.sy !== 1 ? { scaleY: normalizeZero(entry.sy) } : {}),
            ...(entry.rot !== 0 ? { rotateDeg: normalizeZero(entry.rot) } : {}),
            ...(entry.anchor !== undefined && entry.anchor.type !== "center"
              ? { anchor: entry.anchor }
              : {}),
          };
        }
      }

      const clip =
        entry.clip !== undefined && !(entry.clip.type === "wipe" && entry.clip.progress >= 1)
          ? entry.clip
          : undefined;

      const strokeReveal =
        entry.strokeReveal !== undefined && entry.strokeReveal.progress < 1
          ? entry.strokeReveal
          : undefined;

      const textReveal = entry.textReveal;

      const imageTransform =
        entry.imageTransform !== undefined &&
        !(
          (entry.imageTransform.scale ?? 1) === 1 &&
          (entry.imageTransform.panX ?? 0) === 0 &&
          (entry.imageTransform.panY ?? 0) === 0
        )
          ? entry.imageTransform
          : undefined;

      if (
        opacity === undefined &&
        transform === undefined &&
        clip === undefined &&
        strokeReveal === undefined &&
        textReveal === undefined &&
        imageTransform === undefined
      ) {
        continue;
      }

      out.push({
        target: entry.target,
        ...(opacity !== undefined ? { opacity } : {}),
        ...(transform !== undefined ? { transform } : {}),
        ...(clip !== undefined ? { clip } : {}),
        ...(strokeReveal !== undefined ? { strokeReveal } : {}),
        ...(textReveal !== undefined ? { textReveal } : {}),
        ...(imageTransform !== undefined ? { imageTransform } : {}),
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
 * (`Series` -> `StackCategory`) so `growBars(order: "series")` never squares `lateFade`.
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
): ChartSpotlightState | undefined {
  const activeActions: ActiveSpotlightSample[] = [];
  const activeMarkActions: ActiveSpotlightSample[] = [];
  for (const act of actions) {
    const w = evaluateAttentionWeight(
      t,
      act.tStart,
      act.effectiveRampInSec,
      act.until,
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
    dataDimLevel: dataPool.dimLevel,
    Wmark: markPool.W,
    markDimLevel: markPool.dimLevel,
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

function evaluateSceneFrameState(
  sceneData: CompiledSceneEvaluatorData,
  t: number,
  captionOverlay: CaptionOverlay | undefined,
): FrameState {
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

  // 1. Evaluate all 9 entrance actions (non-opacity overrides compose directly; chart opacities
  //    record into `chartEntrances` for unified 5-tier emission in Step 2)
  for (const rec of sceneData.entrances) {
    const { entry, tStart, itemDurationSec, staggerSec } = rec;
    const action = entry.action;

    switch (action.effect) {
      case "reveal": {
        const item = entry.entranceItems[0];
        if (item === undefined) {
          break;
        }
        const tEnd = tStart + itemDurationSec;
        if (t < tStart - TIMING_EPS_SEC) {
          markUnentered(item);
        } else if (t < tEnd - TIMING_EPS_SEC) {
          const u = (t - tStart) / itemDurationSec;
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
          const from = action.from ?? "up";
          const dist = action.distancePt ?? (from === "none" ? 0 : DEFAULT_REVEAL_DISTANCE_PT);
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
        break;
      }

      case "popIn": {
        const item = entry.entranceItems[0];
        if (item === undefined) {
          break;
        }
        const tEnd = tStart + itemDurationSec;
        if (t < tStart - TIMING_EPS_SEC) {
          markUnentered(item);
        } else if (t < tEnd - TIMING_EPS_SEC) {
          const u = (t - tStart) / itemDurationSec;
          const e = easeOutCubic(u);
          const fromScale = action.fromScale ?? DEFAULT_POP_IN_FROM_SCALE;
          const overshoot = action.overshoot ?? DEFAULT_POP_IN_OVERSHOOT;
          const s = popOvershootScale(u, fromScale, overshoot);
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
          composer.addTransform(item.frameTarget, {
            scaleX: s,
            scaleY: s,
            anchor: { type: "center" },
          });
        }
        break;
      }

      case "wipe": {
        const item = entry.entranceItems[0];
        if (item === undefined) {
          break;
        }
        const tEnd = tStart + itemDurationSec;
        if (t < tStart - TIMING_EPS_SEC) {
          markUnentered(item);
        } else if (t < tEnd - TIMING_EPS_SEC) {
          const u = (t - tStart) / itemDurationSec;
          composer.setClip(item.frameTarget, {
            type: "wipe",
            direction: action.direction ?? "leftToRight",
            progress: easeOutCubic(u),
          });
        }
        break;
      }

      case "typewriter": {
        const item = entry.entranceItems[0];
        if (item === undefined) {
          break;
        }
        const tEnd = tStart + itemDurationSec;
        if (t < tStart - TIMING_EPS_SEC) {
          markUnentered(item);
        } else if (t < tEnd - TIMING_EPS_SEC) {
          const u = linear((t - tStart) / itemDurationSec);
          const unit = action.unit ?? "char";
          const rawCursor = action.cursor ?? false;
          const cursor: TextCursor | undefined =
            rawCursor === false ? undefined : rawCursor === true ? {} : rawCursor;
          const textReveal: TextReveal = {
            cutoff: { type: "progress", progress: u, unit },
            ...(cursor !== undefined ? { cursor } : {}),
          };
          composer.setTextReveal(item.frameTarget, textReveal);
        }
        break;
      }

      case "growBars": {
        const owner = entry.resolvedTarget?.ownerNode;
        const chart = owner?.detail?.type === "chart" ? owner.detail : undefined;
        const isHorizontal = chart !== undefined && HORIZONTAL_BAR_PRESETS.has(chart.preset);

        for (const item of entry.entranceItems) {
          if (item.frameTarget.type !== "chart") {
            continue;
          }
          const itemStart = tStart + item.staggerSlot * staggerSec;
          const itemEnd = itemStart + itemDurationSec;
          const ct = item.frameTarget.target;
          const cid = item.frameTarget.id;

          if (t < itemStart - TIMING_EPS_SEC) {
            markUnentered(item);
          } else if (t < itemEnd - TIMING_EPS_SEC) {
            const u = (t - itemStart) / itemDurationSec;
            const p = easeOutCubic(u);
            const lblFade = lateFade(u, 0.6, 1.0);
            const scaleTr: Transform2D = isHorizontal
              ? { scaleX: p, anchor: { type: "baseline" } }
              : { scaleY: p, anchor: { type: "baseline" } };

            composer.addTransform({ type: "chart", id: cid, target: ct, part: "shape" }, scaleTr);
            if (ct.kind === "stackCategory") {
              composer.addTransform(
                { type: "chart", id: cid, target: ct, part: "stroke" },
                scaleTr,
              );
            }
            recordChartEntrance(cid, ct, "label", lblFade);
            recordChartEntrance(cid, ct, "backdrop", lblFade);
          }
        }

        // Stacked chart `order: "series"` holds StackCategory separators (stroke) & totals (label/backdrop)
        // hidden until late-fading [0.6, 1.0] with the final series S - 1.
        if (entry.ownsStackedCategories && owner !== undefined && chart !== undefined) {
          const finalSeriesSlot = Math.max(0, chart.series.length - 1);
          const finalStart = tStart + finalSeriesSlot * staggerSec;
          const finalEnd = finalStart + itemDurationSec;

          if (t < finalEnd - TIMING_EPS_SEC) {
            const fade =
              t < finalStart - TIMING_EPS_SEC
                ? 0
                : lateFade((t - finalStart) / itemDurationSec, 0.6, 1.0);
            for (let c = 0; c < chart.categories.length; c += 1) {
              const catTarget: ChartTarget = { kind: "stackCategory", categoryIndex: c };
              recordChartEntrance(owner.id, catTarget, "stroke", fade);
              recordChartEntrance(owner.id, catTarget, "label", fade);
              recordChartEntrance(owner.id, catTarget, "backdrop", fade);
            }
          }
        }
        break;
      }

      case "stepBridge": {
        for (const item of entry.entranceItems) {
          if (item.frameTarget.type !== "chart" || item.frameTarget.target.kind !== "bridgeStep") {
            continue;
          }
          const itemStart = tStart + item.staggerSlot * staggerSec;
          const itemEnd = itemStart + itemDurationSec;
          const ct = item.frameTarget.target;
          const cid = item.frameTarget.id;

          if (t < itemStart - TIMING_EPS_SEC) {
            markUnentered(item);
          } else if (t < itemEnd - TIMING_EPS_SEC) {
            const u = (t - itemStart) / itemDurationSec;
            if (ct.stepIndex === 0) {
              const p = easeOutCubic(u);
              composer.addTransform(
                { type: "chart", id: cid, target: ct, part: "shape" },
                { scaleY: p, anchor: { type: "baseline" } },
              );
            } else {
              if (u < 0.35) {
                composer.setStrokeReveal(
                  { type: "chart", id: cid, target: ct, part: "connector" },
                  {
                    progress: easeOutCubic(u / 0.35),
                    mode: "sequential",
                    arrowhead: "lateFade",
                    markers: "atEnd",
                  },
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
        }
        break;
      }

      case "drawLine": {
        const mode: StrokeRevealMode = action.mode ?? "sequential";
        const arrowhead: ArrowheadReveal = action.arrowhead ?? "lateFade";
        const markers: MarkerReveal = action.markers ?? "alongStroke";
        const owner = entry.resolvedTarget?.ownerNode;
        const chart = owner?.detail?.type === "chart" ? owner.detail : undefined;
        const markKind = entry.resolvedTarget?.chartMarkKind;

        for (const item of entry.entranceItems) {
          const itemStart = tStart + item.staggerSlot * staggerSec;
          const itemEnd = itemStart + itemDurationSec;

          if (t < itemStart - TIMING_EPS_SEC) {
            markUnentered(item);
          } else if (t < itemEnd - TIMING_EPS_SEC) {
            const u = (t - itemStart) / itemDurationSec;
            const p = easeOutCubic(u);
            const lblFade = lateFade(u, 0.85, 1.0);

            if (item.frameTarget.type === "node") {
              // Rule node
              composer.setStrokeReveal(item.frameTarget, {
                progress: p,
                mode,
                arrowhead,
                markers,
              });
            } else if (item.frameTarget.type === "chart") {
              const cid = item.frameTarget.id;
              const ct = item.frameTarget.target;
              const explicitPart = item.frameTarget.part;

              if (ct.kind === "mark" && markKind === "callout") {
                composer.setStrokeReveal(
                  { type: "chart", id: cid, target: ct, part: "leader" },
                  { progress: p, mode, arrowhead, markers },
                );
                if (explicitPart === undefined) {
                  if (markers === "atEnd") {
                    recordChartEntrance(cid, ct, "marker", lateFade(p, 0.85, 1.0));
                  } else if (markers === "alongStroke") {
                    recordChartEntrance(cid, ct, "marker", p > 0 ? 1 : 0);
                  }
                  recordChartEntrance(cid, ct, "backdrop", lblFade);
                  recordChartEntrance(cid, ct, "label", lblFade);
                }
              } else {
                // multiScenarioLines series or referenceLine / categoryLine / growthArrow / lineOverlay mark
                composer.setStrokeReveal(
                  { type: "chart", id: cid, target: ct, part: "stroke" },
                  { progress: p, mode, arrowhead, markers },
                );
                if (explicitPart === undefined) {
                  recordChartEntrance(cid, ct, "label", lblFade);
                  recordChartEntrance(cid, ct, "backdrop", lblFade);
                  if (ct.kind === "series" && chart?.preset === "multiScenarioLines") {
                    recordChartEntrance(cid, ct, "leader", lblFade);
                  }
                }
              }
            }
          }
        }
        break;
      }

      case "drawConnector": {
        const arrowhead: ArrowheadReveal = action.arrowhead ?? "lateFade";
        const owner = entry.resolvedTarget?.ownerNode;
        const diagram = owner?.detail?.type === "diagram" ? owner.detail : undefined;

        for (const item of entry.entranceItems) {
          const itemStart = tStart + item.staggerSlot * staggerSec;
          const itemEnd = itemStart + itemDurationSec;

          if (t < itemStart - TIMING_EPS_SEC) {
            markUnentered(item);
          } else if (t < itemEnd - TIMING_EPS_SEC) {
            const u = (t - itemStart) / itemDurationSec;
            const p = easeOutCubic(u);
            let defaultMode: StrokeRevealMode = "sequential";
            if (item.frameTarget.type === "diagramConnector" && diagram !== undefined) {
              const connIdx = item.frameTarget.index;
              const connInfo = diagram.connectors.find((c) => c.index === connIdx);
              if (connInfo?.kind === "bus") {
                defaultMode = "perSubpath";
              }
            }
            composer.setStrokeReveal(item.frameTarget, {
              progress: p,
              mode: action.mode ?? defaultMode,
              arrowhead,
              markers: "atEnd",
            });
          }
        }

        // Auto-enter attached labels that do NOT have their own explicit entrance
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
        const distancePt = action.distancePt ?? DEFAULT_REVEAL_ROWS_DISTANCE_PT;
        for (const item of entry.entranceItems) {
          const itemStart = tStart + item.staggerSlot * staggerSec;
          const itemEnd = itemStart + itemDurationSec;
          if (t < itemStart - TIMING_EPS_SEC) {
            markUnentered(item);
          } else if (t < itemEnd - TIMING_EPS_SEC) {
            const u = (t - itemStart) / itemDurationSec;
            const e = easeOutCubic(u);
            composer.multiplyOpacity(item.frameTarget, e);
            const offset = normalizeZero((1 - e) * distancePt);
            if (offset !== 0) {
              composer.addTransform(item.frameTarget, { translateY: offset });
            }
          }
        }
        break;
      }

      case "highlight":
      case "focusRow":
      case "emphasisBox":
      case "pulse":
      case "kenBurns":
        break;

      default: {
        const exhaustive: never = action;
        throw new F10Error("INVALID_VALUE", `unexpected ActionSpec: ${String(exhaustive)}`);
      }
    }
  }

  // 2. Unified 5-tier chart opacity resolution across all affected charts
  const affectedChartIds = new Set<string>(chartEntrances.keys());
  for (const chartId of sceneData.chartSpotlightsByNode.keys()) {
    affectedChartIds.add(chartId);
  }
  for (const chartId of affectedChartIds) {
    const chartNode = resolvedPlan.nodeById.get(chartId);
    const chart = chartNode?.detail?.type === "chart" ? chartNode.detail : undefined;
    const entrance = chartEntrances.get(chartId);
    const spotActs = sceneData.chartSpotlightsByNode.get(chartId);
    const spotlight = spotActs !== undefined ? evaluateChartSpotlightState(spotActs, t) : undefined;
    emitChartOpacitiesForNode(chartId, chart, entrance, spotlight, composer);
  }

  // 3. Apply table row spotlights (multiplicative, body rows vs header rows)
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
        act.until,
        act.relStart,
        act.relEnd,
      );
      if (w <= 0) {
        continue;
      }
      active.push({ act, w });
      if (act.target.type === "tableHeaderRow") {
        activeHeader.push({ act, w });
      }
    }
    if (active.length === 0) {
      continue;
    }

    const bodyPool = computePoolDim(active);
    for (const br of tbl.bodyRows) {
      const share = computeMembershipShare(
        active,
        bodyPool.W,
        (act) => act.target.type === "tableBodyRow" && act.target.index === br.index,
      );
      const op = lerp(bodyPool.dimLevel, 1, share);
      if (op < 1) {
        composer.multiplyOpacity({ type: "tableBodyRow", id: tableId, index: br.index }, op);
      }
    }

    if (activeHeader.length > 0) {
      const headerPool = computePoolDim(activeHeader);
      for (const hr of tbl.headerRows) {
        const share = computeMembershipShare(
          activeHeader,
          headerPool.W,
          (act) => act.target.type === "tableHeaderRow" && act.target.index === hr.index,
        );
        const op = lerp(headerPool.dimLevel, 1, share);
        if (op < 1) {
          composer.multiplyOpacity({ type: "tableHeaderRow", id: tableId, index: hr.index }, op);
        }
      }
    }
  }

  // 4. Apply table column spotlights (independent dim pool)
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
        act.until,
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
    const pool = computePoolDim(active);
    for (const col of node.detail.columns) {
      const share = computeMembershipShare(
        active,
        pool.W,
        (act) => act.target.type === "tableColumn" && act.target.index === col.index,
      );
      const op = lerp(pool.dimLevel, 1, share);
      if (op < 1) {
        composer.multiplyOpacity({ type: "tableColumn", id: tableId, index: col.index }, op);
      }
    }
  }

  // 5. Apply list item spotlights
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
        act.until,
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
    const pool = computePoolDim(active);
    for (const item of node.detail.items) {
      const share = computeMembershipShare(
        active,
        pool.W,
        (act) => act.target.type === "listItem" && act.target.index === item.index,
      );
      const op = lerp(pool.dimLevel, 1, share);
      if (op < 1) {
        composer.multiplyOpacity({ type: "listItem", id: listId, index: item.index }, op);
      }
    }
  }

  // 6. Apply diagram connector / bus-branch spotlights (multiplicative connector x bus-branch)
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
        act.until,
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
    const pool = computePoolDim(active);
    const dimLevel = pool.dimLevel;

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

  // 7. Evaluate pulses
  for (const p of sceneData.pulses) {
    if (t >= p.tStart - TIMING_EPS_SEC && t < p.tEnd - TIMING_EPS_SEC) {
      const dur = p.tEnd - p.tStart;
      if (dur > 0) {
        const u = clamp01((t - p.tStart) / dur);
        const wave = 0.5 * (1 - Math.cos(2 * Math.PI * u * p.count));
        const s = lerp(1, p.scale, wave);
        const r = lerp(0, p.rotateDeg, wave);
        composer.addTransform(p.target, {
          scaleX: s,
          scaleY: s,
          ...(r !== 0 ? { rotateDeg: r } : {}),
          anchor: { type: "center" },
        });
      }
    }
  }

  // 8. Evaluate kenBurns (holds from* before tStart, interpolates tStart..tEnd, holds to* after tEnd)
  for (const kbList of sceneData.kenBurnsByImage.values()) {
    if (kbList.length === 0) {
      continue;
    }
    // Select latest segment whose tStart <= t, or the first segment before its tStart
    let chosen = kbList[0];
    for (let i = 1; i < kbList.length; i += 1) {
      const candidate = kbList[i];
      if (candidate !== undefined && t >= candidate.tStart - TIMING_EPS_SEC) {
        chosen = candidate;
      }
    }
    if (chosen === undefined) {
      continue;
    }
    let scale: number;
    let panX: number;
    let panY: number;
    if (t <= chosen.tStart) {
      scale = normalizeZero(chosen.fromScale);
      panX = normalizeZero(chosen.fromPanX);
      panY = normalizeZero(chosen.fromPanY);
    } else if (t >= chosen.tEnd || chosen.tEnd <= chosen.tStart) {
      scale = normalizeZero(chosen.toScale);
      panX = normalizeZero(chosen.toPanX);
      panY = normalizeZero(chosen.toPanY);
    } else {
      const u = clamp01((t - chosen.tStart) / (chosen.tEnd - chosen.tStart));
      scale = lerp(chosen.fromScale, chosen.toScale, u);
      panX = lerp(chosen.fromPanX, chosen.toPanX, u);
      panY = lerp(chosen.fromPanY, chosen.toPanY, u);
    }
    const it: ImageTransform = { scale, panX, panY };
    composer.setImageTransform(chosen.target, it);
  }

  // 9. Evaluate EmphasisBox overlays (omitted completely when w === 0)
  const emphasisBoxes: EmphasisBox[] = [];
  for (const eb of sceneData.emphasisBoxes) {
    const w = evaluateAttentionWeight(t, eb.tStart, eb.rampInSec, eb.until, eb.relStart, eb.relEnd);
    if (w <= 0) {
      continue;
    }
    const scale = eb.pulse
      ? normalizeZero(
          1 +
            DEFAULT_EMPHASIS_PULSE_AMPLITUDE *
              Math.sin((2 * Math.PI * (t - eb.tStart)) / DEFAULT_EMPHASIS_PULSE_PERIOD_SEC) *
              w,
        )
      : 1;
    emphasisBoxes.push({
      region: eb.region,
      strokeColor: eb.strokeColor,
      strokeWidth: eb.strokeWidth,
      strokeStyle: eb.strokeStyle,
      ...(eb.fillColor !== undefined ? { fillColor: eb.fillColor } : {}),
      padding: eb.padding,
      radius: eb.radius,
      opacity: w,
      scale,
    });
  }

  const overrides = composer.build();

  // Resting-state identity: exact `{}` when zero overrides, zero emphasisBoxes, and no caption
  if (overrides.length === 0 && emphasisBoxes.length === 0 && captionOverlay === undefined) {
    return {};
  }

  return {
    ...(overrides.length > 0 ? { overrides } : {}),
    ...(emphasisBoxes.length > 0 ? { emphasisBoxes } : {}),
    ...(captionOverlay !== undefined ? { caption: captionOverlay } : {}),
  };
}

function isEmptyFrameState(state: FrameState): boolean {
  return (
    (state.overrides === undefined || state.overrides.length === 0) &&
    (state.emphasisBoxes === undefined || state.emphasisBoxes.length === 0) &&
    state.caption === undefined
  );
}

// ---------------------------------------------------------------------------
// Shared analysis pipeline (Single source of truth for solve + audit)
// ---------------------------------------------------------------------------

export interface AnalyzedVideoTimeline {
  readonly diagnostics: readonly VideoAuditDiagnostic[];
  readonly resolved: ResolvedStoryboardResult;
  readonly defaultCaptionMode: StoryboardCaptionMode;
  readonly solvedScenes?: readonly SolvedScene[];
  readonly timeline?: SolvedVideoTimeline;
}

export function analyzeVideoTimeline(input: SolveVideoTimelineInput): AnalyzedVideoTimeline {
  const { targets, video, beatDurations } = input;
  const estimateMissing = input.estimateMissingDurations === true;

  const resolved = resolveStoryboard(input.storyboard, targets, video);
  const storyboard = resolved.storyboard;
  const diagnostics: VideoAuditDiagnostic[] = [...resolved.diagnostics];
  const defaultCaptionMode: StoryboardCaptionMode =
    storyboard.captions?.mode ?? resolveDefaultCaptionMode(video);

  const voiceSpeed = resolveVoiceSpeed(storyboard);
  const defaultBeatPause = storyboard.defaults?.beatPauseSec ?? DEFAULT_BEAT_PAUSE_SEC;
  const defaultSceneEndPause = storyboard.defaults?.sceneEndPauseSec ?? DEFAULT_SCENE_END_PAUSE_SEC;
  const defaultTransitionDur =
    storyboard.defaults?.transitionDurationSec ?? DEFAULT_TRANSITION_DURATION_SEC;
  const defaultDimOpacity = storyboard.defaults?.dimOpacity ?? DEFAULT_DIM_OPACITY;
  const defaultReleaseDur = storyboard.defaults?.releaseDurationSec ?? DEFAULT_RELEASE_DURATION_SEC;
  const defaultEmphasisColor = storyboard.defaults?.emphasisColor ?? DEFAULT_EMPHASIS_COLOR;

  // Pre-compute per-scene caption mode/style for transition mismatch warnings even if timing fails
  const sceneCaptionModes: StoryboardCaptionMode[] = [];
  const sceneBurnedModes: CaptionMode[] = [];
  const sceneCaptionStyles: (CaptionStyle | undefined)[] = [];
  for (const scene of storyboard.scenes) {
    const mode = scene.captions?.mode ?? defaultCaptionMode;
    sceneCaptionModes.push(mode);
    sceneBurnedModes.push(toBurnedCaptionMode(mode));
    sceneCaptionStyles.push(mergeCaptionStyles(storyboard.captions?.style, scene.captions?.style));
  }

  for (let s = 0; s < storyboard.scenes.length - 1; s += 1) {
    const scene = storyboard.scenes[s];
    if (scene === undefined) {
      continue;
    }
    const tr = scene.transition ?? { type: "cut" };
    if (tr.type !== "cut") {
      const outOuter = sceneBurnedModes[s] === "outerBar";
      const inOuter = sceneBurnedModes[s + 1] === "outerBar";
      if (outOuter !== inOuter) {
        diagnostics.push({
          code: "TRANSITION_CAPTION_MODE_MISMATCH",
          severity: "warning",
          sceneIndex: s,
          pageId: scene.pageId,
          message: `non-cut transition from scene ${s} (${sceneCaptionModes[s]}) to scene ${s + 1} (${sceneCaptionModes[s + 1]}) crosses outerBar/non-outerBar caption modes; stationary transition chrome will be omitted`,
        });
      }
    }
  }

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
          captionMode: sceneCaptionModes[s] ?? defaultCaptionMode,
          burnedCaptionMode: sceneBurnedModes[s] ?? "none",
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

  // Compile per-scene timed actions & emit timed warnings/errors (`CONFLICTING_ACTION` for
  // dynamic kenBurns overlap, `ACTION_EXCEEDS_BEAT`, `ATTENTION_BEFORE_ENTRANCE`)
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
    const emphasisBoxes: TimedEmphasisAction[] = [];
    const pulses: TimedPulseAction[] = [];
    const kenBurnsByImage = new Map<string, TimedKenBurnsAction[]>();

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
        switch (action.effect) {
          case "reveal":
            itemDur = action.durationSec ?? DEFAULT_REVEAL_DURATION_SEC;
            break;
          case "popIn":
            itemDur = action.durationSec ?? DEFAULT_POP_IN_DURATION_SEC;
            break;
          case "wipe":
            itemDur = action.durationSec ?? DEFAULT_WIPE_DURATION_SEC;
            break;
          case "typewriter":
            if (action.durationSec !== undefined) {
              itemDur = action.durationSec;
            } else {
              const baseDur =
                solvedBeat.speechDurationSec > 0
                  ? solvedBeat.speechDurationSec
                  : solvedBeat.endSec - solvedBeat.startSec;
              itemDur = Math.max(DEFAULT_TYPEWRITER_MIN_DURATION_SEC, baseDur - delay);
            }
            break;
          case "growBars":
            itemDur = action.durationSec ?? DEFAULT_GROW_BARS_DURATION_SEC;
            stagger = action.staggerSec ?? DEFAULT_GROW_BARS_STAGGER_SEC;
            break;
          case "stepBridge":
            itemDur = action.durationSec ?? DEFAULT_STEP_BRIDGE_DURATION_SEC;
            stagger = action.staggerSec ?? DEFAULT_STEP_BRIDGE_STAGGER_SEC;
            break;
          case "drawLine":
            itemDur = action.durationSec ?? DEFAULT_DRAW_LINE_DURATION_SEC;
            stagger = action.staggerSec ?? DEFAULT_DRAW_LINE_STAGGER_SEC;
            break;
          case "drawConnector":
            itemDur = action.durationSec ?? DEFAULT_DRAW_CONNECTOR_DURATION_SEC;
            stagger = action.staggerSec ?? DEFAULT_DRAW_CONNECTOR_STAGGER_SEC;
            break;
          case "revealRows":
            itemDur = action.durationSec ?? DEFAULT_REVEAL_ROWS_DURATION_SEC;
            stagger = action.staggerSec ?? DEFAULT_REVEAL_ROWS_STAGGER_SEC;
            break;
          case "highlight":
          case "focusRow":
          case "emphasisBox":
          case "pulse":
          case "kenBurns":
            break;
          default: {
            const exhaustive: never = action;
            throw new F10Error("INVALID_VALUE", `unexpected ActionSpec: ${String(exhaustive)}`);
          }
        }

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
        for (const autoLbl of entry.autoConnectorLabels) {
          if (!resolvedPlan.explicitEntranceKeys.has(autoLbl.targetKey)) {
            entranceSpans.push({
              frameTarget: autoLbl.frameTarget,
              targetKey: autoLbl.targetKey,
              ownerNodeId: entry.resolvedTarget?.ownerNode.id ?? "",
              tStart: normalizeZero(tStart + autoLbl.staggerSlot * stagger),
            });
          }
        }

        const maxEndSec = normalizeZero(tStart + maxSlot * stagger + itemDur);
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
        });
      }
    }

    const checkAttentionBeforeEntrance = (entry: ResolvedActionEntry, tStart: number): void => {
      const rt = entry.resolvedTarget;
      if (rt === undefined) {
        return;
      }
      const targetFt = rt.frameTarget;
      const targetKey = frameTargetKey(targetFt);
      const ownerId = rt.ownerNode.id;

      let latestEntranceStart: number | undefined;
      for (const span of entranceSpans) {
        const matchesDirectly =
          span.targetKey === targetKey ||
          frameTargetsOverlapForEntrance(targetFt, span.frameTarget, resolvedPlan.nodeById);
        const matchesOwnerContainer =
          span.frameTarget.type === "node" && span.frameTarget.id === ownerId;
        if (matchesDirectly || matchesOwnerContainer) {
          if (latestEntranceStart === undefined || span.tStart > latestEntranceStart) {
            latestEntranceStart = span.tStart;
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

    // Second pass: attention & continuous media actions
    for (const entry of resolvedPlan.actions) {
      const solvedBeat = beatByIndex.get(entry.beatIndex);
      if (solvedBeat === undefined) {
        continue;
      }
      const action = entry.action;
      const delay = action.delaySec ?? 0;
      const tStart = normalizeZero(solvedBeat.startSec + delay);

      switch (action.effect) {
        case "highlight":
        case "focusRow": {
          const rt = entry.resolvedTarget;
          if (rt === undefined) {
            break;
          }
          const dimOpacity = action.dimOpacity ?? defaultDimOpacity;
          const until = action.until ?? "nextBeat";
          const rampInSec = action.rampInSec ?? DEFAULT_ATTENTION_RAMP_IN_SEC;
          const releaseDurationSec = action.releaseDurationSec ?? defaultReleaseDur;
          const { relStart, relEnd } = computeReleaseWindow(
            until,
            entry.beatIndex,
            tStart,
            releaseDurationSec,
            beatByIndex,
            totalRawBeats,
            solvedScene.transitionStartSec,
          );

          if (tStart + rampInSec > solvedBeat.endSec + TIMING_EPS_SEC) {
            diagnostics.push({
              code: "ACTION_EXCEEDS_BEAT",
              severity: "warning",
              sceneIndex: solvedScene.sceneIndex,
              beatIndex: entry.beatIndex,
              pageId: solvedScene.pageId,
              target: entry.targetDescription,
              message: `${action.effect} ramp-in on "${entry.targetDescription}" ends at ${(tStart + rampInSec).toFixed(2)}s, exceeding beat end ${solvedBeat.endSec.toFixed(2)}s`,
            });
          }
          checkAttentionBeforeEntrance(entry, tStart);

          const rawSpot: Omit<TimedSpotlightAction, "effectiveRampInSec"> = {
            actionIndex: entry.actionIndex,
            beatIndex: entry.beatIndex,
            target: rt.frameTarget,
            targetKey: frameTargetKey(rt.frameTarget),
            ownerNodeId: rt.ownerNode.id,
            isMarkHighlight:
              rt.frameTarget.type === "chart" && rt.frameTarget.target.kind === "mark",
            dimOpacity,
            until,
            tStart,
            rampInSec,
            releaseDurationSec,
            relStart,
            relEnd,
          };

          const pushToPool = (
            map: Map<string, Omit<TimedSpotlightAction, "effectiveRampInSec">[]>,
            id: string,
          ): void => {
            const list = map.get(id) ?? [];
            list.push(rawSpot);
            map.set(id, list);
          };

          if (rt.frameTarget.type === "chart") {
            pushToPool(chartSpotlightsRaw, rt.ownerNode.id);
          } else if (
            rt.frameTarget.type === "tableBodyRow" ||
            rt.frameTarget.type === "tableHeaderRow"
          ) {
            pushToPool(tableRowSpotlightsRaw, rt.ownerNode.id);
          } else if (rt.frameTarget.type === "tableColumn") {
            pushToPool(tableColSpotlightsRaw, rt.ownerNode.id);
          } else if (rt.frameTarget.type === "listItem") {
            pushToPool(listSpotlightsRaw, rt.ownerNode.id);
          } else if (
            rt.frameTarget.type === "diagramConnector" ||
            rt.frameTarget.type === "diagramBusBranch"
          ) {
            pushToPool(diagramSpotlightsRaw, rt.ownerNode.id);
          }
          break;
        }
        case "emphasisBox": {
          const until = action.until ?? "nextBeat";
          const rampInSec = action.rampInSec ?? DEFAULT_ATTENTION_RAMP_IN_SEC;
          const releaseDurationSec = action.releaseDurationSec ?? defaultReleaseDur;
          const { relStart, relEnd } = computeReleaseWindow(
            until,
            entry.beatIndex,
            tStart,
            releaseDurationSec,
            beatByIndex,
            totalRawBeats,
            solvedScene.transitionStartSec,
          );

          if (tStart + rampInSec > solvedBeat.endSec + TIMING_EPS_SEC) {
            diagnostics.push({
              code: "ACTION_EXCEEDS_BEAT",
              severity: "warning",
              sceneIndex: solvedScene.sceneIndex,
              beatIndex: entry.beatIndex,
              pageId: solvedScene.pageId,
              target: entry.targetDescription,
              message: `emphasisBox ramp-in on "${entry.targetDescription}" ends at ${(tStart + rampInSec).toFixed(2)}s, exceeding beat end ${solvedBeat.endSec.toFixed(2)}s`,
            });
          }
          if (entry.resolvedTarget !== undefined) {
            checkAttentionBeforeEntrance(entry, tStart);
          }

          const region: EmphasisBox["region"] | undefined =
            entry.resolvedTarget !== undefined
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
            emphasisBoxes.push({
              beatIndex: entry.beatIndex,
              region,
              strokeColor: action.strokeColor ?? defaultEmphasisColor,
              strokeWidth: action.strokeWidth ?? DEFAULT_EMPHASIS_STROKE_WIDTH,
              strokeStyle: action.strokeStyle ?? "solid",
              ...(action.fillColor !== undefined ? { fillColor: action.fillColor } : {}),
              padding: action.padding ?? DEFAULT_EMPHASIS_PADDING,
              radius: action.radius ?? DEFAULT_EMPHASIS_RADIUS,
              pulse: action.pulse ?? false,
              until,
              tStart,
              rampInSec,
              relStart,
              relEnd,
            });
          }
          break;
        }
        case "pulse": {
          const rt = entry.resolvedTarget;
          if (rt === undefined) {
            break;
          }
          const dur = action.durationSec ?? DEFAULT_PULSE_DURATION_SEC;
          const tEnd = normalizeZero(tStart + dur);
          const beatLimit = Math.min(solvedBeat.endSec, solvedScene.transitionStartSec);
          if (tEnd > beatLimit + TIMING_EPS_SEC) {
            diagnostics.push({
              code: "ACTION_EXCEEDS_BEAT",
              severity: "warning",
              sceneIndex: solvedScene.sceneIndex,
              beatIndex: entry.beatIndex,
              pageId: solvedScene.pageId,
              target: entry.targetDescription,
              message: `pulse on "${entry.targetDescription}" ends at ${tEnd.toFixed(2)}s, exceeding beat limit ${beatLimit.toFixed(2)}s`,
            });
          }
          checkAttentionBeforeEntrance(entry, tStart);
          pulses.push({
            target: rt.frameTarget,
            targetKey: frameTargetKey(rt.frameTarget),
            scale: action.scale ?? DEFAULT_PULSE_SCALE,
            rotateDeg: action.rotateDeg ?? 0,
            count: action.count ?? 1,
            tStart,
            tEnd,
          });
          break;
        }
        case "kenBurns": {
          const rt = entry.resolvedTarget;
          if (rt === undefined) {
            break;
          }
          const explicitDuration = action.durationSec !== undefined;
          const tEnd = explicitDuration
            ? normalizeZero(tStart + action.durationSec)
            : solvedScene.transitionStartSec;
          if (explicitDuration && tEnd > solvedScene.transitionStartSec + TIMING_EPS_SEC) {
            diagnostics.push({
              code: "ACTION_EXCEEDS_BEAT",
              severity: "warning",
              sceneIndex: solvedScene.sceneIndex,
              beatIndex: entry.beatIndex,
              pageId: solvedScene.pageId,
              target: entry.targetDescription,
              message: `kenBurns on "${entry.targetDescription}" ends at ${tEnd.toFixed(2)}s, exceeding scene transition start ${solvedScene.transitionStartSec.toFixed(2)}s`,
            });
          }
          checkAttentionBeforeEntrance(entry, tStart);

          const imgId = rt.ownerNode.id;
          const list = kenBurnsByImage.get(imgId) ?? [];
          const overlapsExisting = list.some(
            (prev) =>
              (tStart < prev.tEnd - TIMING_EPS_SEC && prev.tStart < tEnd - TIMING_EPS_SEC) ||
              Math.abs(tStart - prev.tStart) <= TIMING_EPS_SEC,
          );
          if (overlapsExisting) {
            diagnostics.push({
              code: "CONFLICTING_ACTION",
              severity: "error",
              sceneIndex: solvedScene.sceneIndex,
              beatIndex: entry.beatIndex,
              pageId: solvedScene.pageId,
              target: entry.targetDescription,
              message: `overlapping kenBurns interval [${tStart.toFixed(2)}s, ${tEnd.toFixed(2)}s) on image "${imgId}"`,
            });
          } else {
            list.push({
              target: rt.frameTarget,
              targetKey: frameTargetKey(rt.frameTarget),
              imageNodeId: imgId,
              fromScale: action.fromScale ?? DEFAULT_KEN_BURNS_FROM_SCALE,
              toScale: action.toScale ?? DEFAULT_KEN_BURNS_TO_SCALE,
              fromPanX: action.fromPanX ?? 0,
              toPanX: action.toPanX ?? 0,
              fromPanY: action.fromPanY ?? 0,
              toPanY: action.toPanY ?? 0,
              tStart,
              tEnd,
              explicitDuration,
            });
            list.sort((a, b) => a.tStart - b.tStart);
            kenBurnsByImage.set(imgId, list);
          }
          break;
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
          break;
        default: {
          const exhaustive: never = action;
          throw new F10Error("INVALID_VALUE", `unexpected ActionSpec: ${String(exhaustive)}`);
        }
      }
    }

    const coupleMap = (
      raw: Map<string, Omit<TimedSpotlightAction, "effectiveRampInSec">[]>,
    ): ReadonlyMap<string, readonly TimedSpotlightAction[]> => {
      const res = new Map<string, readonly TimedSpotlightAction[]>();
      for (const [id, list] of raw.entries()) {
        res.set(id, coupleConsecutiveSpotlights(list));
      }
      return res;
    };

    compiledScenes.push({
      solvedScene,
      resolvedPlan,
      ...(sceneCaptionStyles[solvedScene.sceneIndex] !== undefined
        ? { captionStyle: sceneCaptionStyles[solvedScene.sceneIndex] }
        : {}),
      entrances,
      chartSpotlightsByNode: coupleMap(chartSpotlightsRaw),
      tableRowSpotlightsByNode: coupleMap(tableRowSpotlightsRaw),
      tableColSpotlightsByNode: coupleMap(tableColSpotlightsRaw),
      listSpotlightsByNode: coupleMap(listSpotlightsRaw),
      diagramSpotlightsByNode: coupleMap(diagramSpotlightsRaw),
      emphasisBoxes,
      pulses,
      kenBurnsByImage,
    });
  }

  const hasHardErrors = hasTimingError || diagnostics.some((diag) => diag.severity === "error");

  if (hasHardErrors || solvedScenes.length === 0 || cursorFrame === 0) {
    return {
      diagnostics,
      resolved,
      defaultCaptionMode,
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

      const fromState = evaluateSceneFrameState(scData, sc.transitionStartSec, undefined);
      const toState = evaluateSceneFrameState(nextData, nextData.solvedScene.startSec, undefined);

      const bothOuterBar =
        sc.burnedCaptionMode === "outerBar" &&
        nextData.solvedScene.burnedCaptionMode === "outerBar";
      const transitionCaption: CaptionOverlay | undefined = bothOuterBar
        ? {
            mode: "outerBar",
            ...(scData.captionStyle !== undefined ? { style: scData.captionStyle } : {}),
          }
        : undefined;

      const kind: TransitionSpec["kind"] =
        sc.transition.type === "fade"
          ? { type: "fade" }
          : { type: "slide", direction: sc.transition.direction };

      const transition: TransitionSpec = {
        kind,
        progress,
        ...(!isEmptyFrameState(fromState) ? { fromState } : {}),
        ...(!isEmptyFrameState(toState) ? { toState } : {}),
        ...(transitionCaption !== undefined ? { caption: transitionCaption } : {}),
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
    let activeBeat: SolvedBeat | undefined;
    for (const b of sc.beats) {
      if (frame >= b.startFrame && frame < b.endFrame) {
        activeBeat = b;
        break;
      }
    }

    let captionOverlay: CaptionOverlay | undefined;
    if (sc.burnedCaptionMode === "outerBar") {
      captionOverlay = {
        mode: "outerBar",
        ...(activeBeat?.captionText !== undefined ? { text: activeBeat.captionText } : {}),
        ...(scData.captionStyle !== undefined ? { style: scData.captionStyle } : {}),
      };
    } else if (sc.burnedCaptionMode === "safeZone" && activeBeat?.captionText !== undefined) {
      captionOverlay = {
        mode: "safeZone",
        text: activeBeat.captionText,
        ...(scData.captionStyle !== undefined ? { style: scData.captionStyle } : {}),
      };
    }

    const state = evaluateSceneFrameState(scData, t, captionOverlay);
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
    defaultCaptionMode,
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
    defaultCaptionMode,
    solvedScenes,
    timeline,
  };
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
