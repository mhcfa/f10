/**
 * Pure temporal video audit (`auditVideoTimeline` and `auditResolvedVideoTimeline`).
 */

import { F10Error, formatUnknownValue } from "../errors.js";
import { assertObjectWithKeys, getOwnProperty, keysOf, normalizeFiniteF64 } from "../validate.js";
import { describeAction, resolveStoryboard, validateVideoConfig } from "./resolver/index.js";
import type { ResolvedStoryboardResult } from "./resolver/index.js";
import {
  DEFAULT_MAX_CJK_CHARS_PER_MIN,
  DEFAULT_MAX_STATIC_HOLD_SEC,
  DEFAULT_MAX_WPM,
  VIDEO_AUDIT_DIAGNOSTIC_CODES,
  isVideoAuditDiagnosticCode,
} from "./spec.js";
import type {
  BeatDurationInput,
  VideoAuditBeatEntry,
  VideoAuditDiagnostic,
  VideoAuditReport,
  VideoAuditSceneEntry,
  VideoAuditThresholds,
  VideoConfig,
} from "./spec.js";
import { beatKey, countSpeechUnits, normalizeCaptionText } from "./text.js";
import { analyzeResolvedVideoTimeline } from "./timeline/index.js";
import type { MissingDurationPolicy } from "./timeline/index.js";
import type { SolveVideoTimelineInput, SolvedVideoTimeline } from "./timeline/types.js";

export { VIDEO_AUDIT_DIAGNOSTIC_CODES, isVideoAuditDiagnosticCode };

export interface AuditVideoTimelineInput extends SolveVideoTimelineInput {
  readonly thresholds?: VideoAuditThresholds;
}

export interface AuditResolvedVideoTimelineInput {
  readonly resolved: ResolvedStoryboardResult;
  readonly video: VideoConfig;
  readonly beatDurations?: BeatDurationInput;
  readonly missingDurationPolicy?: MissingDurationPolicy;
  readonly thresholds?: VideoAuditThresholds;
}

export interface AuditedVideoTimeline {
  readonly report: VideoAuditReport;
  readonly timeline?: SolvedVideoTimeline;
}

const THRESHOLDS_KEYS = keysOf<VideoAuditThresholds>({
  maxWpm: true,
  maxCjkCharsPerMin: true,
  maxStaticHoldSec: true,
  targetDurationSec: true,
  warnUnreferencedTargets: true,
});

const VIDEO_CONFIG_KEYS = keysOf<VideoConfig>({
  widthPx: true,
  heightPx: true,
  fps: true,
});

/**
 * Shared strict validator for optional `VideoAuditThresholds` objects.
 *
 * @internal
 */
export function validateAuditThresholds(raw: unknown): VideoAuditThresholds | undefined {
  if (raw === undefined) {
    return undefined;
  }
  assertObjectWithKeys(raw, THRESHOLDS_KEYS, "VideoAuditThresholds", "thresholds");
  const parsePositive = (key: string): number | undefined => {
    const val = getOwnProperty(raw, key);
    if (val === undefined) {
      return undefined;
    }
    if (typeof val !== "number" || !Number.isFinite(val) || val <= 0) {
      throw new F10Error(
        "INVALID_VALUE",
        `thresholds.${key} must be a finite number > 0 (got ${formatUnknownValue(val)})`,
      );
    }
    return val;
  };
  const maxWpm = parsePositive("maxWpm");
  const maxCjkCharsPerMin = parsePositive("maxCjkCharsPerMin");
  const maxStaticHoldSec = parsePositive("maxStaticHoldSec");
  const targetDurationSec = parsePositive("targetDurationSec");
  const rawWarnUnref = getOwnProperty(raw, "warnUnreferencedTargets");
  if (rawWarnUnref !== undefined && typeof rawWarnUnref !== "boolean") {
    throw new F10Error(
      "INVALID_VALUE",
      `thresholds.warnUnreferencedTargets must be a boolean (got ${formatUnknownValue(rawWarnUnref)})`,
    );
  }
  return {
    ...(maxWpm !== undefined ? { maxWpm } : {}),
    ...(maxCjkCharsPerMin !== undefined ? { maxCjkCharsPerMin } : {}),
    ...(maxStaticHoldSec !== undefined ? { maxStaticHoldSec } : {}),
    ...(targetDurationSec !== undefined ? { targetDurationSec } : {}),
    ...(rawWarnUnref !== undefined ? { warnUnreferencedTargets: rawWarnUnref } : {}),
  };
}

function parseFiniteVideoField(raw: object, key: "widthPx" | "heightPx" | "fps"): number {
  const val = getOwnProperty(raw, key);
  const astPath = `video.${key}`;
  if (typeof val !== "number") {
    throw new F10Error(
      "INVALID_VALUE",
      `invalid value at \`${astPath}\`: expected finite number, got ${formatUnknownValue(val)}`,
      { astPath },
    );
  }
  return normalizeFiniteF64(val, astPath);
}

function normalizeAuditVideoConfig(raw: unknown): VideoConfig {
  assertObjectWithKeys(raw, VIDEO_CONFIG_KEYS, "VideoConfig", "video");
  return {
    widthPx: parseFiniteVideoField(raw, "widthPx"),
    heightPx: parseFiniteVideoField(raw, "heightPx"),
    fps: parseFiniteVideoField(raw, "fps"),
  };
}

/**
 * Audits an already-resolved storyboard in a single timeline analysis pass, returning both
 * the `VideoAuditReport` and the solved `SolvedVideoTimeline` (when error-free).
 *
 * @internal
 */
export function auditResolvedVideoTimeline(
  input: AuditResolvedVideoTimelineInput,
): AuditedVideoTimeline {
  const thresholds = validateAuditThresholds(input.thresholds);
  const video = normalizeAuditVideoConfig(input.video);
  if (input.resolved.videoValid && validateVideoConfig(video).length > 0) {
    throw new F10Error(
      "INVALID_VALUE",
      `video config (${video.widthPx}x${video.heightPx} @ ${video.fps}fps) is invalid for a resolved storyboard marked videoValid`,
    );
  }
  const analyzed = analyzeResolvedVideoTimeline({
    resolved: input.resolved,
    video,
    ...(input.beatDurations !== undefined ? { beatDurations: input.beatDurations } : {}),
    ...(input.missingDurationPolicy !== undefined
      ? { missingDurationPolicy: input.missingDurationPolicy }
      : {}),
  });
  const storyboard = analyzed.resolved.storyboard;
  const diagnostics: VideoAuditDiagnostic[] = [...analyzed.diagnostics];

  if (thresholds?.warnUnreferencedTargets === true) {
    for (const u of analyzed.resolved.unreferencedTargets) {
      diagnostics.push({
        code: "UNREFERENCED_TARGET",
        severity: "warning",
        pageId: u.pageId,
        target: u.nodeId,
        message: `named node "${u.nodeId}" on page "${u.pageId}" is never referenced by any storyboard action`,
      });
    }
  }

  const maxWpm = thresholds?.maxWpm ?? DEFAULT_MAX_WPM;
  const maxCjkCpm = thresholds?.maxCjkCharsPerMin ?? DEFAULT_MAX_CJK_CHARS_PER_MIN;
  const maxStaticHoldSec = thresholds?.maxStaticHoldSec ?? DEFAULT_MAX_STATIC_HOLD_SEC;
  const budgetSec = thresholds?.targetDurationSec ?? storyboard.targetDurationSec;

  const solvedSceneByIndex = new Map<number, NonNullable<typeof analyzed.solvedScenes>[number]>();
  if (analyzed.solvedScenes !== undefined) {
    for (const sc of analyzed.solvedScenes) {
      solvedSceneByIndex.set(sc.sceneIndex, sc);
    }
  }

  // Build scene/beat audit entries
  const sceneEntries: VideoAuditSceneEntry[] = [];

  for (let s = 0; s < storyboard.scenes.length; s += 1) {
    const rawScene = storyboard.scenes[s];
    if (rawScene === undefined) {
      continue;
    }
    const solvedSc = solvedSceneByIndex.get(s);
    const resolvedPlan = analyzed.resolved.scenes[s];
    const effectiveTransition =
      solvedSc?.transition ??
      (s === storyboard.scenes.length - 1
        ? { type: "cut" as const }
        : (rawScene.transition ?? { type: "cut" as const }));

    const beatEntries: VideoAuditBeatEntry[] = [];
    for (let b = 0; b < rawScene.beats.length; b += 1) {
      const rawBeat = rawScene.beats[b];
      if (rawBeat === undefined) {
        continue;
      }
      const key = beatKey(s, b, rawBeat.id);

      const solvedBeat = solvedSc?.beats.find((sb) => sb.beatIndex === b);
      const captionText =
        solvedBeat !== undefined
          ? solvedBeat.captionText
          : rawBeat.caption !== undefined
            ? normalizeCaptionText(rawBeat.caption)
            : undefined;

      // HIGH_SPEECH_PACE check using shared word/CJK counter against captionText and activeDurationSec
      if (
        solvedBeat !== undefined &&
        solvedBeat.captionText !== undefined &&
        solvedBeat.activeDurationSec > 0
      ) {
        const { wordCount, cjkCount } = countSpeechUnits(solvedBeat.captionText);
        const load =
          (wordCount / maxWpm + cjkCount / maxCjkCpm) * (60 / solvedBeat.activeDurationSec);
        if (load > 1.0 + 1e-9) {
          const paceDetail =
            cjkCount > 0 && wordCount > 0
              ? `${wordCount} words + ${cjkCount} CJK chars in ${solvedBeat.activeDurationSec.toFixed(2)}s (load ${(load * 100).toFixed(0)}%)`
              : cjkCount > 0
                ? `${Math.round((cjkCount * 60) / solvedBeat.activeDurationSec)} CJK chars/min > ${maxCjkCpm}`
                : `${Math.round((wordCount * 60) / solvedBeat.activeDurationSec)} WPM > ${maxWpm}`;
          diagnostics.push({
            code: "HIGH_SPEECH_PACE",
            severity: "warning",
            sceneIndex: s,
            beatIndex: b,
            pageId: rawScene.pageId,
            message: `beat "${key}" speech pace exceeds threshold (${paceDetail})`,
          });
        }
      }

      beatEntries.push({
        sceneIndex: s,
        beatIndex: b,
        beatKey: key,
        ...(rawBeat.id !== undefined ? { beatId: rawBeat.id } : {}),
        ...(rawBeat.audioFile !== undefined ? { audioFile: rawBeat.audioFile } : {}),
        ...(solvedBeat !== undefined
          ? {
              startSec: solvedBeat.startSec,
              activeEndSec: solvedBeat.activeEndSec,
              endSec: solvedBeat.endSec,
              activeDurationSec: solvedBeat.activeDurationSec,
              pauseAfterSec: solvedBeat.pauseAfterSec,
              exactSilencePadSec: solvedBeat.exactSilencePadSec,
            }
          : {}),
        ...(captionText !== undefined ? { captionText } : {}),
        actions: (rawBeat.actions ?? []).map(describeAction),
      });
    }

    sceneEntries.push({
      sceneIndex: s,
      ...(rawScene.id !== undefined ? { sceneId: rawScene.id } : {}),
      ...(resolvedPlan?.pageTargets !== undefined ? { page: resolvedPlan.pageTargets.page } : {}),
      pageId: rawScene.pageId,
      ...(solvedSc !== undefined ? { startSec: solvedSc.startSec, endSec: solvedSc.endSec } : {}),
      transition: effectiveTransition,
      beats: beatEntries,
    });
  }

  // LONG_STATIC_HOLD & DURATION_BUDGET_EXCEEDED checks
  const tl = analyzed.timeline;
  if (tl !== undefined) {
    for (const run of tl.renderPlan) {
      if (run.isStaticHold && run.unit.type === "frame") {
        const holdSec = run.repeatCount / tl.video.fps;
        if (holdSec > maxStaticHoldSec + 1e-6) {
          const sc = tl.scenes[run.unit.sceneIndex];
          const beatInRun = sc?.beats.find(
            (b) => run.startFrame >= b.startFrame && run.startFrame < b.endFrame,
          );
          diagnostics.push({
            code: "LONG_STATIC_HOLD",
            severity: "warning",
            sceneIndex: run.unit.sceneIndex,
            ...(beatInRun !== undefined ? { beatIndex: beatInRun.beatIndex } : {}),
            pageId: run.unit.pageId,
            message: `static hold of ${holdSec.toFixed(2)}s (${run.repeatCount} frames at frame ${run.startFrame}) exceeds threshold ${maxStaticHoldSec.toFixed(2)}s`,
          });
        }
      }
    }

    if (budgetSec !== undefined && tl.durationSec > budgetSec + 1e-6) {
      diagnostics.push({
        code: "DURATION_BUDGET_EXCEEDED",
        severity: "warning",
        message: `total duration ${tl.durationSec.toFixed(2)}s exceeds target budget ${budgetSec.toFixed(2)}s`,
      });
    }
  }

  let errorCount = 0;
  let warningCount = 0;
  for (const d of diagnostics) {
    if (d.severity === "error") {
      errorCount += 1;
    } else {
      warningCount += 1;
    }
  }

  const report: VideoAuditReport = {
    hasErrors: errorCount > 0,
    errorCount,
    warningCount,
    video: {
      widthPx: video.widthPx,
      heightPx: video.heightPx,
      fps: video.fps,
    },
    ...(tl !== undefined
      ? {
          totalDurationSec: tl.durationSec,
          totalFrames: tl.totalFrames,
          uniqueRenderUnits: tl.uniqueRenderUnits,
          activeFrames: tl.activeFrames,
          staticHoldFrames: tl.staticHoldFrames,
          transitionFrames: tl.transitionFrames,
        }
      : {}),
    scenes: sceneEntries,
    unreferencedTargets: analyzed.resolved.unreferencedTargets,
    diagnostics,
  };

  return {
    report,
    ...(tl !== undefined ? { timeline: tl } : {}),
  };
}

/**
 * Audits a storyboard against `DocumentTargets`, `VideoConfig`, and temporal pacing/budget
 * thresholds, collecting all errors and warnings into a plain JSON-serializable `VideoAuditReport`.
 */
export function auditVideoTimeline(input: AuditVideoTimelineInput): VideoAuditReport {
  const thresholds = validateAuditThresholds(input.thresholds);
  const video = normalizeAuditVideoConfig(input.video);
  const resolved = resolveStoryboard(input.storyboard, input.targets, video);
  return auditResolvedVideoTimeline({
    resolved,
    video,
    ...(input.beatDurations !== undefined ? { beatDurations: input.beatDurations } : {}),
    missingDurationPolicy: "strict",
    ...(thresholds !== undefined ? { thresholds } : {}),
  }).report;
}
