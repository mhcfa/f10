import type { NodeTargetInfo, Rect, SpanTargetInfo } from "../../audit.js";
import { clamp01, easeInOutCubic, easeOutCubic, normalizeZero } from "../easing.js";
import { computeRectsUnion, frameTargetKey } from "../resolver/index.js";
import type {
  EmphasisBox,
  FrameTarget,
  SpotlightSpec,
  StrokeReveal,
  TargetOverride,
  Transform2D,
  TransformAnchor,
  WipeReveal,
} from "../runtime.js";
import type { AttentionUntil, SolvedBeat } from "../spec.js";
import { RECT_CONTAIN_EPS_PT, TIMING_EPS_SEC, WEIGHT_UNIT_EPS } from "./types.js";
import type {
  SpotlightTimingBase,
  TimedPageSpotlightAction,
  TimedSpotlightAction,
} from "./types.js";

// ---------------------------------------------------------------------------
// Attention weight & spotlight cross-fade math
// ---------------------------------------------------------------------------

export function computeReleaseWindow(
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

export interface CoupledSpotlightEntry<T extends SpotlightTimingBase> {
  readonly action: T & { readonly effectiveRampInSec: number };
  readonly coupledToOutgoing: boolean;
}

export function coupleConsecutiveSpotlights<T extends SpotlightTimingBase>(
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
export function coupleSubTargetSpotlightsWithPage(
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

export interface PageSpotlightCoverage {
  /** Sum of active cutout weights covering the node, clamped to `[0, 1]`. */
  readonly cutoutWeight: number;
  /** Effective page-wash visibility over the node: `1 - (1 - cutoutWeight) * W_p * (1 - d_p)`. */
  readonly pageVisibility: number;
}

export function evaluateNodePageSpotlightCoverage(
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
export function compensatePoolDim(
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

export function evaluateAttentionWeight(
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

export function evaluateEmphasisKinematics(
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

export interface ActiveSpotlightSample<
  T extends { readonly cohortKey: string; readonly dimOpacity: number } = TimedSpotlightAction,
> {
  readonly act: T;
  readonly w: number;
}

export interface PoolDimSummary {
  readonly W: number;
  readonly effDim: number;
  readonly dimLevel: number;
}

export function computePoolDim<
  T extends { readonly cohortKey: string; readonly dimOpacity: number },
>(samples: readonly ActiveSpotlightSample<T>[]): PoolDimSummary {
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

export function computeMembershipShare<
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

export class FrameOverrideComposer {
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
