/**
 * Audio-driven constant-frame-rate (CFR) timeline solver, 7-action kinematics,
 * zero-flash spotlight cross-fading, piecewise continuous camera framing,
 * cross-page transition composition, and contiguous `(RenderUnit, repeatCount)`
 * run-length deduplication.
 */

import type { ChartPreset, Rect } from "../../audit.js";
import { F10Error } from "../../errors.js";
import { easeInOutCubic, normalizeZero } from "../easing.js";
import {
  actionResolvedTargets,
  assertExhaustive,
  computeRectsUnion,
  frameTargetKey,
  frameTargetsOverlapForEntrance,
  resolveStoryboard,
} from "../resolver/index.js";
import type {
  ResolvedActionEntry,
  ResolvedStoryboardResult,
  ResolvedTargetResult,
} from "../resolver/index.js";
import type { EmphasisBox, FrameTarget, TransitionSpec } from "../runtime.js";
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
  DEFAULT_MORPH_DURATION_SEC,
  DEFAULT_RELEASE_DURATION_SEC,
  DEFAULT_REVEAL_CHART_TIMING,
  DEFAULT_REVEAL_DURATION_SEC,
  DEFAULT_REVEAL_ROWS_DURATION_SEC,
  DEFAULT_REVEAL_ROWS_STAGGER_SEC,
  DEFAULT_REVEAL_STAGGER_SEC,
  DEFAULT_SCENE_END_PAUSE_SEC,
  DEFAULT_SPAN_EMPHASIS_PADDING,
  DEFAULT_SPAN_EMPHASIS_RADIUS,
  DEFAULT_SPAN_UNDERLINE_PADDING,
  DEFAULT_TRANSITION_DURATION_SEC,
  DEFAULT_ZOOM_DURATION_SEC,
  DEFAULT_ZOOM_MAX_ZOOM,
  DEFAULT_ZOOM_PADDING_PT,
} from "../spec.js";
import type {
  AttentionUntil,
  BeatDurationInput,
  EmphasisStyle,
  SceneTransitionSpec,
  SolvedBeat,
  SolvedScene,
  VideoAuditDiagnostic,
  VideoConfig,
} from "../spec.js";
import { beatKey, normalizeCaptionText } from "../text.js";
import {
  computeReleaseWindow,
  coupleConsecutiveSpotlights,
  coupleSubTargetSpotlightsWithPage,
  spotlightCutoutCoversNode,
} from "./attention.js";
import { compileCameraSegments, computeZoomTargetPose, createCameraViewport } from "./camera.js";
import { evaluateSceneFrameState, isEmptyFrameState } from "./evaluate.js";
import {
  TIMING_EPS_SEC,
  createWholeSankeyTiming,
  isAutoChartMarkOwned,
  lookupBeatDuration,
  spotlightCutoutKey,
} from "./types.js";
import type {
  CompiledSceneEvaluatorData,
  FrameRun,
  RawZoomAction,
  RenderUnit,
  SolveVideoTimelineInput,
  SolvedVideoTimeline,
  TimedEmphasisAction,
  TimedEntranceRecord,
  TimedPageSpotlightAction,
  TimedRevealChartTarget,
  TimedSpotlightAction,
} from "./types.js";

export { beatKey };

function pushToPool(
  map: Map<string, Omit<TimedSpotlightAction, "effectiveRampInSec">[]>,
  id: string,
  rawSpot: Omit<TimedSpotlightAction, "effectiveRampInSec">,
): void {
  const list = map.get(id) ?? [];
  list.push(rawSpot);
  map.set(id, list);
}

interface SyntheticOwnerPageSpotlight {
  readonly ownerNodeId: string;
  readonly spotlight: Omit<TimedPageSpotlightAction, "effectiveRampInSec">;
}

function timingBoundariesMatch(a: number, b: number): boolean {
  if (!Number.isFinite(a) || !Number.isFinite(b)) {
    return a === b;
  }
  return Math.abs(a - b) <= TIMING_EPS_SEC;
}

function resolveZoomTargetsUnionRect(
  resolvedList: readonly ResolvedTargetResult[],
): Rect | undefined {
  const rects: Rect[] = [];
  for (const rt of resolvedList) {
    if (rt.rect === undefined) {
      return undefined;
    }
    rects.push(rt.rect);
  }
  return computeRectsUnion(rects);
}

// ---------------------------------------------------------------------------
// Shared analysis pipeline (Single source of truth for solve + audit)
// ---------------------------------------------------------------------------

/**
 * Controls how `analyzeResolvedVideoTimeline` handles beats without an external `beatDurations`
 * entry or explicit `beat.durationSec`:
 * - `"strict"`: emit `MISSING_BEAT_DURATION` for any beat requiring a duration (`beat.audioFile`
 *   or non-empty `captionText`) without `beatDurations` or explicit `beat.durationSec`.
 * - `"blocked-preflight"`: audio loading was skipped due to upstream spatial/static errors —
 *   defer unloaded `audioFile` beats without fabricating false `MISSING_BEAT_DURATION`
 *   (keeping `timeline` omitted because exact durations are unknown).
 *
 * @internal
 */
export type MissingDurationPolicy = "strict" | "blocked-preflight";

export interface AnalyzeResolvedVideoTimelineInput {
  readonly resolved: ResolvedStoryboardResult;
  readonly video: VideoConfig;
  readonly beatDurations?: BeatDurationInput;
  readonly missingDurationPolicy?: MissingDurationPolicy;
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
  const missingDurationPolicy: MissingDurationPolicy = input.missingDurationPolicy ?? "strict";

  const storyboard = resolved.storyboard;
  const diagnostics: VideoAuditDiagnostic[] = [...resolved.diagnostics];

  const defaultBeatPause = storyboard.defaults?.beatPauseSec ?? DEFAULT_BEAT_PAUSE_SEC;
  const defaultSceneEndPause = storyboard.defaults?.sceneEndPauseSec ?? DEFAULT_SCENE_END_PAUSE_SEC;
  const explicitDefaultTransitionDur = storyboard.defaults?.transitionDurationSec;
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
    switch (activeTransition.type) {
      case "cut":
        break;
      case "fade":
      case "slide":
        transitionDurationSec =
          activeTransition.durationSec ??
          explicitDefaultTransitionDur ??
          DEFAULT_TRANSITION_DURATION_SEC;
        transitionFrames = Math.max(1, Math.round(transitionDurationSec * fps));
        break;
      case "morph":
        transitionDurationSec =
          activeTransition.durationSec ??
          explicitDefaultTransitionDur ??
          DEFAULT_MORPH_DURATION_SEC;
        transitionFrames = Math.max(1, Math.round(transitionDurationSec * fps));
        break;
      default:
        assertExhaustive(activeTransition, "SceneTransitionSpec");
    }

    const solvedBeats: SolvedBeat[] = [];
    for (let b = 0; b < scene.beats.length; b += 1) {
      const beat = scene.beats[b];
      if (beat === undefined) {
        continue;
      }
      const isFinalBeat = b === scene.beats.length - 1;
      const key = beatKey(s, b, beat.id);
      const captionText =
        beat.caption !== undefined ? normalizeCaptionText(beat.caption) : undefined;

      // Duration precedence: (1) beatDurations, (2) beat.durationSec, (3) pure pause beat -> 0,
      // (4) blocked-preflight unloaded audioFile -> defer without false MISSING_BEAT_DURATION,
      // else MISSING_BEAT_DURATION.
      const externalDur = lookupBeatDuration(beatDurations, s, b, key);
      let activeDurationSec: number | undefined;
      if (externalDur !== undefined) {
        activeDurationSec = externalDur;
      } else if (beat.durationSec !== undefined) {
        activeDurationSec = beat.durationSec;
      } else if (beat.audioFile === undefined && captionText === undefined) {
        activeDurationSec = 0;
      } else if (missingDurationPolicy === "blocked-preflight" && beat.audioFile !== undefined) {
        // Audio loading was skipped due to upstream spatial/static errors; omit timeline
        // without fabricating a false MISSING_BEAT_DURATION for an unloaded local audioFile beat.
        hasTimingError = true;
        continue;
      } else {
        diagnostics.push({
          code: "MISSING_BEAT_DURATION",
          severity: "error",
          sceneIndex: s,
          beatIndex: b,
          pageId: scene.pageId,
          message: `missing duration for beat "${key}" (supply beat.audioFile, beat.durationSec, or beatDurations)`,
        });
        hasTimingError = true;
        continue;
      }

      if (!Number.isFinite(activeDurationSec) || activeDurationSec < 0) {
        diagnostics.push({
          code: "INVALID_BEAT_TIMING",
          severity: "error",
          sceneIndex: s,
          beatIndex: b,
          pageId: scene.pageId,
          message: `beat "${key}" activeDurationSec (${String(activeDurationSec)}) must be finite and >= 0`,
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

      if (activeDurationSec + pauseAfterSec <= 0) {
        diagnostics.push({
          code: "INVALID_BEAT_TIMING",
          severity: "error",
          sceneIndex: s,
          beatIndex: b,
          pageId: scene.pageId,
          message: `beat "${key}" total duration (activeDurationSec + pauseAfterSec = 0) must be > 0`,
        });
        hasTimingError = true;
        continue;
      }

      if (isFinalBeat && transitionDurationSec > 0) {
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

      const activeFrames =
        activeDurationSec === 0 ? 0 : Math.max(1, Math.ceil(activeDurationSec * fps - 1e-9));
      const targetFrames = Math.max(1, Math.round((activeDurationSec + pauseAfterSec) * fps));
      const minEndFrames =
        isFinalBeat && transitionFrames > 0 ? activeFrames + transitionFrames : activeFrames;
      const beatFrames = Math.max(minEndFrames, targetFrames);

      const startFrame = cursorFrame;
      const activeEndFrame = startFrame + activeFrames;
      const endFrame = startFrame + beatFrames;
      cursorFrame = endFrame;

      const exactSilencePadSec = Math.max(0, normalizeZero(beatFrames / fps - activeDurationSec));

      solvedBeats.push({
        sceneIndex: s,
        beatIndex: b,
        beatKey: key,
        ...(beat.id !== undefined ? { beatId: beat.id } : {}),
        ...(beat.audioFile !== undefined ? { audioFile: beat.audioFile } : {}),
        startFrame,
        activeEndFrame,
        endFrame,
        startSec: normalizeZero(startFrame / fps),
        activeEndSec: normalizeZero(activeEndFrame / fps),
        endSec: normalizeZero(endFrame / fps),
        activeDurationSec: normalizeZero(activeDurationSec),
        pauseAfterSec: normalizeZero(pauseAfterSec),
        exactSilencePadSec,
        ...(captionText !== undefined ? { captionText } : {}),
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
    const tableSpotlightsRaw = new Map<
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
    const syntheticPageSpotlightsRaw: SyntheticOwnerPageSpotlight[] = [];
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
      if ((at !== undefined || untilAt !== undefined) && solvedBeat.activeDurationSec <= 0) {
        diagnostics.push({
          code: "INVALID_BEAT_TIMING",
          severity: "error",
          sceneIndex: solvedScene.sceneIndex,
          beatIndex: entry.beatIndex,
          pageId: solvedScene.pageId,
          target: entry.targetDescription,
          message: `${entry.action.effect} fractional timing (at/untilAt) requires activeDurationSec > 0 on beat "${solvedBeat.beatKey}"`,
        });
        hasTimingError = true;
        return undefined;
      }
      const tStart =
        at !== undefined
          ? normalizeZero(solvedBeat.startSec + at * solvedBeat.activeDurationSec)
          : normalizeZero(solvedBeat.startSec + (delaySec ?? 0));
      if (untilAt !== undefined) {
        const relStart = normalizeZero(
          solvedBeat.startSec + untilAt * solvedBeat.activeDurationSec,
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

          const seenChartTargetKeys = new Set<string>();
          let hasPageTarget = false;
          const mixedSubTargetOwnerIds = new Set<string>();
          for (const rt of resolvedList) {
            if (rt.selectorType === "sankeyPath") {
              const ownerNodeId = rt.ownerNode.id;
              mixedSubTargetOwnerIds.add(ownerNodeId);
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
              hasPageTarget = true;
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
              mixedSubTargetOwnerIds.add(ownerNodeId);
              pushToPool(diagramAnchorSpotlightsRaw, ownerNodeId, rawSpot);
            } else if (rt.frameTarget.type === "chart") {
              mixedSubTargetOwnerIds.add(ownerNodeId);
              pushToPool(chartSpotlightsRaw, ownerNodeId, rawSpot);
            } else if (
              rt.frameTarget.type === "tableBodyRow" ||
              rt.frameTarget.type === "tableHeaderRow" ||
              rt.frameTarget.type === "tableCell" ||
              rt.frameTarget.type === "tableColumn"
            ) {
              mixedSubTargetOwnerIds.add(ownerNodeId);
              pushToPool(tableSpotlightsRaw, ownerNodeId, rawSpot);
            } else if (rt.frameTarget.type === "listItem") {
              mixedSubTargetOwnerIds.add(ownerNodeId);
              pushToPool(listSpotlightsRaw, ownerNodeId, rawSpot);
            } else if (
              rt.frameTarget.type === "diagramConnector" ||
              rt.frameTarget.type === "diagramBusBranch"
            ) {
              mixedSubTargetOwnerIds.add(ownerNodeId);
              pushToPool(diagramSpotlightsRaw, ownerNodeId, rawSpot);
            }
          }

          if (hasPageTarget && mixedSubTargetOwnerIds.size > 0) {
            for (const ownerNodeId of mixedSubTargetOwnerIds) {
              const region: EmphasisBox["region"] = {
                type: "target",
                target: { type: "node", id: ownerNodeId },
              };
              syntheticPageSpotlightsRaw.push({
                ownerNodeId,
                spotlight: {
                  actionIndex: entry.actionIndex,
                  beatIndex: entry.beatIndex,
                  cohortKey,
                  region,
                  cutoutKey: spotlightCutoutKey(region, 0, 0),
                  padding: 0,
                  radius: 0,
                  dimOpacity,
                  tStart,
                  rampInSec,
                  releaseDurationSec,
                  relStart,
                  relEnd,
                },
              });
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
              resolvedList.length > 0 ? resolveZoomTargetsUnionRect(resolvedList) : action.rect;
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

    if (syntheticPageSpotlightsRaw.length > 0) {
      const explicitPageSpotlights = [...pageSpotlightsRaw];
      const acceptedSyntheticSpotlights: SyntheticOwnerPageSpotlight[] = [];
      for (const synth of syntheticPageSpotlightsRaw) {
        const coveredByExplicit = explicitPageSpotlights.some(
          (exp) =>
            exp.cohortKey === synth.spotlight.cohortKey &&
            timingBoundariesMatch(exp.relStart, synth.spotlight.relStart) &&
            timingBoundariesMatch(exp.relEnd, synth.spotlight.relEnd) &&
            spotlightCutoutCoversNode(
              exp.region,
              exp.padding,
              synth.ownerNodeId,
              resolvedPlan.nodeById,
              resolvedPlan.spanById,
            ),
        );
        if (coveredByExplicit) {
          continue;
        }
        const duplicateSynthetic = acceptedSyntheticSpotlights.some(
          (prev) =>
            prev.ownerNodeId === synth.ownerNodeId &&
            prev.spotlight.cohortKey === synth.spotlight.cohortKey &&
            timingBoundariesMatch(prev.spotlight.relStart, synth.spotlight.relStart) &&
            timingBoundariesMatch(prev.spotlight.relEnd, synth.spotlight.relEnd),
        );
        if (duplicateSynthetic) {
          continue;
        }
        acceptedSyntheticSpotlights.push(synth);
        pageSpotlightsRaw.push(synth.spotlight);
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
      tableSpotlightsByNode: coupleMap(tableSpotlightsRaw),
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
      if (nextData === undefined) {
        throw new F10Error("INVALID_VALUE", `invalid transition state at frame ${frame}`);
      }
      let kind: TransitionSpec["kind"];
      switch (sc.transition.type) {
        case "cut":
          throw new F10Error("INVALID_VALUE", `invalid transition state at frame ${frame}`);
        case "fade":
          kind = { type: "fade" };
          break;
        case "slide":
          kind = { type: "slide", direction: sc.transition.direction };
          break;
        case "morph":
          kind = {
            type: "morph",
            ...(sc.transition.exclude !== undefined && sc.transition.exclude.length > 0
              ? { exclude: sc.transition.exclude }
              : {}),
            ...(sc.transition.pairs !== undefined && sc.transition.pairs.length > 0
              ? { pairs: sc.transition.pairs }
              : {}),
          };
          break;
        default:
          return assertExhaustive(sc.transition, "SceneTransitionSpec");
      }

      const k = frame - sc.transitionStartFrame;
      const u = (k + 1) / (sc.transitionFrames + 1);
      const progress = easeInOutCubic(u);

      const fromState = evaluateSceneFrameState(scData, sc.transitionStartSec);
      const toState = evaluateSceneFrameState(nextData, nextData.solvedScene.startSec);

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

/**
 * Solves an audio-driven CFR timeline from a `StoryboardSpec`, `DocumentTargets`, and `VideoConfig`.
 * Fails fast with `F10Error("INVALID_VALUE")` if any hard error exists.
 */
export function solveVideoTimeline(input: SolveVideoTimelineInput): SolvedVideoTimeline {
  const resolved = resolveStoryboard(input.storyboard, input.targets, input.video);
  const analyzed = analyzeResolvedVideoTimeline({
    resolved,
    video: input.video,
    ...(input.beatDurations !== undefined ? { beatDurations: input.beatDurations } : {}),
    missingDurationPolicy: "strict",
  });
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
