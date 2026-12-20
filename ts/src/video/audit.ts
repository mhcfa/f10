/**
 * Pure temporal video audit (`auditVideoTimeline`), `TextFillCheckRequest` seam for
 * `checkTextFills()`, and token-efficient text audit formatter.
 */

import type { DocumentTargets, PageTargets } from "../audit.js";
import { F10Error } from "../errors.js";
import { normalizeStoryboardSpec, resolveSceneCaptionConfig } from "./builders.js";
import { beatKey, countSpeechUnits, resolveBeatSpeech } from "./pronunciation.js";
import { describeAction, resolveStoryboard } from "./resolver.js";
import type { ResolvedStoryboardResult } from "./resolver.js";
import type { TextFillCheckEntry, TextFillCheckReport, TextFillCheckRequest } from "./runtime.js";
import {
  DEFAULT_CAPTION_MAX_LINES,
  DEFAULT_MAX_CJK_CHARS_PER_MIN,
  DEFAULT_MAX_STATIC_HOLD_SEC,
  DEFAULT_MAX_WPM,
  VIDEO_AUDIT_DIAGNOSTIC_CODES,
  isVideoAuditDiagnosticCode,
} from "./spec.js";
import type {
  AuditVideoTimelineInput,
  BeatDurationInput,
  SolvedVideoTimeline,
  StoryboardSpec,
  VideoAuditBeatEntry,
  VideoAuditDiagnostic,
  VideoAuditReport,
  VideoAuditSceneEntry,
  VideoAuditThresholds,
  VideoConfig,
} from "./spec.js";
import { analyzeResolvedVideoTimeline } from "./timeline.js";

export { VIDEO_AUDIT_DIAGNOSTIC_CODES, isVideoAuditDiagnosticCode };

/**
 * Builds the `TextFillCheckRequest` payload from an already-normalized `StoryboardSpec`.
 *
 * @internal
 */
export function buildCaptionCheckRequestFromNormalized(
  storyboard: StoryboardSpec,
  targets: DocumentTargets,
): TextFillCheckRequest | undefined {
  const pageById = new Map<string, PageTargets>();
  for (const page of targets.pages) {
    if (page.pageId !== undefined) {
      pageById.set(page.pageId, page);
    }
  }

  const storyboardMaxLines = storyboard.captions?.maxLines ?? DEFAULT_CAPTION_MAX_LINES;

  const entries: TextFillCheckEntry[] = [];
  for (let s = 0; s < storyboard.scenes.length; s += 1) {
    const scene = storyboard.scenes[s];
    if (scene === undefined) {
      continue;
    }
    const capCfg = resolveSceneCaptionConfig(storyboard.captions, scene.captions);
    if (capCfg.mode !== "slot" || capCfg.target === undefined) {
      continue;
    }
    const pageTargets = pageById.get(scene.pageId);
    if (pageTargets === undefined) {
      continue;
    }
    const slotNode = pageTargets.nodes.find((node) => node.id === capCfg.target);
    if (slotNode?.textFillSlot === undefined) {
      continue;
    }

    for (let b = 0; b < scene.beats.length; b += 1) {
      const beat = scene.beats[b];
      if (beat === undefined) {
        continue;
      }
      const speech = resolveBeatSpeech(beat, storyboard.pronunciations);
      if (speech.captionText === undefined) {
        continue;
      }
      entries.push({
        id: beatKey(s, b, beat.id),
        page: pageTargets.page,
        target: capCfg.target,
        text: speech.captionText,
        ...(capCfg.maxLines !== storyboardMaxLines ? { maxLines: capCfg.maxLines } : {}),
      });
    }
  }

  if (entries.length === 0) {
    return undefined;
  }

  return {
    maxLines: storyboardMaxLines,
    entries,
  };
}

/**
 * Builds the `TextFillCheckRequest` payload for `checkTextFills()` covering every beat with
 * non-empty `captionText` on a `"slot"` scene whose target resolves to a valid `box -> text`
 * slot in `targets`.
 *
 * Invalid pages or non-slot targets are skipped cleanly here (reported by `resolveStoryboard()`).
 * Returns `undefined` when zero valid `"slot"` caption entries exist.
 */
export function buildCaptionCheckRequest(
  rawStoryboard: StoryboardSpec,
  targets: DocumentTargets,
): TextFillCheckRequest | undefined {
  const storyboard = normalizeStoryboardSpec(rawStoryboard, { allowDuplicateBeatIds: true });
  return buildCaptionCheckRequestFromNormalized(storyboard, targets);
}

export interface AuditResolvedVideoTimelineInput {
  readonly resolved: ResolvedStoryboardResult;
  readonly video: VideoConfig;
  readonly beatDurations?: BeatDurationInput;
  readonly estimateMissingDurations?: boolean;
  readonly captionReport?: TextFillCheckReport;
  readonly thresholds?: VideoAuditThresholds;
}

export interface AuditedVideoTimeline {
  readonly report: VideoAuditReport;
  readonly timeline?: SolvedVideoTimeline;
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
  const analyzed = analyzeResolvedVideoTimeline({
    resolved: input.resolved,
    video: input.video,
    ...(input.beatDurations !== undefined ? { beatDurations: input.beatDurations } : {}),
    ...(input.estimateMissingDurations !== undefined
      ? { estimateMissingDurations: input.estimateMissingDurations }
      : {}),
  });
  const storyboard = analyzed.resolved.storyboard;
  const diagnostics: VideoAuditDiagnostic[] = [...analyzed.diagnostics];

  const maxWpm = input.thresholds?.maxWpm ?? DEFAULT_MAX_WPM;
  const maxCjkCpm = input.thresholds?.maxCjkCharsPerMin ?? DEFAULT_MAX_CJK_CHARS_PER_MIN;
  const maxStaticHoldSec = input.thresholds?.maxStaticHoldSec ?? DEFAULT_MAX_STATIC_HOLD_SEC;
  const budgetSec = input.thresholds?.targetDurationSec ?? storyboard.targetDurationSec;

  const solvedSceneByIndex = new Map<number, NonNullable<typeof analyzed.solvedScenes>[number]>();
  if (analyzed.solvedScenes !== undefined) {
    for (const sc of analyzed.solvedScenes) {
      solvedSceneByIndex.set(sc.sceneIndex, sc);
    }
  }

  // Build scene/beat audit entries + lookup map for TextFillCheckReport attribution
  const beatMetaByKey = new Map<
    string,
    { readonly sceneIndex: number; readonly beatIndex: number; readonly pageId: string }
  >();
  const sceneEntries: VideoAuditSceneEntry[] = [];

  for (let s = 0; s < storyboard.scenes.length; s += 1) {
    const rawScene = storyboard.scenes[s];
    if (rawScene === undefined) {
      continue;
    }
    const solvedSc = solvedSceneByIndex.get(s);
    const resolvedPlan = analyzed.resolved.scenes[s];
    const capCfg = resolveSceneCaptionConfig(storyboard.captions, rawScene.captions);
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
      beatMetaByKey.set(key, { sceneIndex: s, beatIndex: b, pageId: rawScene.pageId });

      const solvedBeat = solvedSc?.beats.find((sb) => sb.beatIndex === b);
      const speech =
        solvedBeat !== undefined
          ? {
              ...(solvedBeat.captionText !== undefined
                ? { captionText: solvedBeat.captionText }
                : {}),
              ...(solvedBeat.spokenText !== undefined ? { spokenText: solvedBeat.spokenText } : {}),
            }
          : resolveBeatSpeech(rawBeat, storyboard.pronunciations);

      // HIGH_SPEECH_PACE check using shared word/CJK counter
      if (
        solvedBeat !== undefined &&
        solvedBeat.spokenText !== undefined &&
        solvedBeat.speechDurationSec > 0
      ) {
        const { wordCount, cjkCount } = countSpeechUnits(solvedBeat.spokenText);
        const load =
          (wordCount / maxWpm + cjkCount / maxCjkCpm) * (60 / solvedBeat.speechDurationSec);
        if (load > 1.0 + 1e-9) {
          const paceDetail =
            cjkCount > 0 && wordCount > 0
              ? `${wordCount} words + ${cjkCount} CJK chars in ${solvedBeat.speechDurationSec.toFixed(2)}s (load ${(load * 100).toFixed(0)}%)`
              : cjkCount > 0
                ? `${Math.round((cjkCount * 60) / solvedBeat.speechDurationSec)} CJK chars/min > ${maxCjkCpm}`
                : `${Math.round((wordCount * 60) / solvedBeat.speechDurationSec)} WPM > ${maxWpm}`;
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
        ...(solvedBeat !== undefined
          ? {
              startSec: solvedBeat.startSec,
              speechEndSec: solvedBeat.speechEndSec,
              endSec: solvedBeat.endSec,
              speechDurationSec: solvedBeat.speechDurationSec,
              pauseAfterSec: solvedBeat.pauseAfterSec,
              exactSilencePadSec: solvedBeat.exactSilencePadSec,
            }
          : {}),
        ...(speech.captionText !== undefined ? { captionText: speech.captionText } : {}),
        ...(speech.spokenText !== undefined ? { spokenText: speech.spokenText } : {}),
        actions: (rawBeat.actions ?? []).map(describeAction),
      });
    }

    sceneEntries.push({
      sceneIndex: s,
      ...(rawScene.id !== undefined ? { sceneId: rawScene.id } : {}),
      ...(resolvedPlan?.pageTargets !== undefined ? { page: resolvedPlan.pageTargets.page } : {}),
      pageId: rawScene.pageId,
      captionMode: capCfg.mode,
      ...(capCfg.mode === "slot" && capCfg.target !== undefined
        ? { captionTarget: capCfg.target }
        : {}),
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

  // Integrate optional TextFillCheckReport from checkTextFills()
  if (input.captionReport !== undefined) {
    for (const diag of input.captionReport.diagnostics) {
      const meta = diag.entryId !== undefined ? beatMetaByKey.get(diag.entryId) : undefined;
      switch (diag.code) {
        case "MISSING_GLYPH":
          diagnostics.push({
            code: "CAPTION_MISSING_GLYPH",
            severity: "error",
            ...(meta !== undefined
              ? { sceneIndex: meta.sceneIndex, beatIndex: meta.beatIndex, pageId: meta.pageId }
              : {}),
            ...(diag.entryId !== undefined ? { target: diag.entryId } : {}),
            message: diag.message,
          });
          break;
        case "LINE_LIMIT_EXCEEDED":
          diagnostics.push({
            code: "CAPTION_LINE_LIMIT_EXCEEDED",
            severity: "warning",
            ...(meta !== undefined
              ? { sceneIndex: meta.sceneIndex, beatIndex: meta.beatIndex, pageId: meta.pageId }
              : {}),
            ...(diag.entryId !== undefined ? { target: diag.entryId } : {}),
            message: diag.message,
          });
          break;
        case "OVERFLOW":
          diagnostics.push({
            code: "CAPTION_OVERFLOW",
            severity: "error",
            ...(meta !== undefined
              ? { sceneIndex: meta.sceneIndex, beatIndex: meta.beatIndex, pageId: meta.pageId }
              : {}),
            ...(diag.entryId !== undefined ? { target: diag.entryId } : {}),
            message: diag.message,
          });
          break;
        default: {
          const exhaustive: never = diag.code;
          throw new F10Error(
            "INVALID_VALUE",
            `unexpected TextFillDiagnosticCode: ${String(exhaustive)}`,
          );
        }
      }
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
      widthPx: input.video.widthPx,
      heightPx: input.video.heightPx,
      fps: input.video.fps,
    },
    defaultCaptionMode: analyzed.defaultCaptionMode,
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
 * Audits a storyboard against `DocumentTargets`, `VideoConfig`, optional `TextFillCheckReport`,
 * and temporal pacing/budget thresholds, collecting all errors and warnings into a plain
 * JSON-serializable `VideoAuditReport`.
 */
export function auditVideoTimeline(input: AuditVideoTimelineInput): VideoAuditReport {
  const resolved = resolveStoryboard(input.storyboard, input.targets, input.video);
  return auditResolvedVideoTimeline({
    resolved,
    video: input.video,
    ...(input.beatDurations !== undefined ? { beatDurations: input.beatDurations } : {}),
    ...(input.estimateMissingDurations !== undefined
      ? { estimateMissingDurations: input.estimateMissingDurations }
      : {}),
    ...(input.captionReport !== undefined ? { captionReport: input.captionReport } : {}),
    ...(input.thresholds !== undefined ? { thresholds: input.thresholds } : {}),
  }).report;
}

// ---------------------------------------------------------------------------
// Token-efficient text formatter for `f10 video check`
// ---------------------------------------------------------------------------

function formatClock(sec: number): string {
  const totalCs = Math.round(Math.max(0, sec) * 100);
  const mins = Math.floor(totalCs / 6000);
  const remSec = (totalCs % 6000) / 100;
  return `${String(mins).padStart(2, "0")}:${remSec.toFixed(2).padStart(5, "0")}`;
}

function formatTransitionLabel(tr: VideoAuditSceneEntry["transition"]): string {
  if (tr.type === "cut") {
    return "cut";
  }
  if (tr.type === "fade") {
    return tr.durationSec !== undefined ? `fade(${tr.durationSec}s)` : "fade";
  }
  return tr.durationSec !== undefined
    ? `slide(${tr.direction}, ${tr.durationSec}s)`
    : `slide(${tr.direction})`;
}

/** Formats a `VideoAuditReport` into a concise, deterministic plain-text audit view. */
export function formatVideoAuditText(report: VideoAuditReport): string {
  const lines: string[] = [];
  const status = report.hasErrors ? "FAIL" : "OK";
  lines.push(
    `Video Audit [${status}] ${report.video.widthPx}x${report.video.heightPx} @ ${report.video.fps}fps | captions=${report.defaultCaptionMode} | errors=${report.errorCount} warnings=${report.warningCount}`,
  );

  if (
    report.totalDurationSec !== undefined &&
    report.totalFrames !== undefined &&
    report.uniqueRenderUnits !== undefined &&
    report.activeFrames !== undefined &&
    report.staticHoldFrames !== undefined &&
    report.transitionFrames !== undefined
  ) {
    lines.push(
      `Timeline: ${report.totalDurationSec.toFixed(2)}s | frames=${report.totalFrames} (unique=${report.uniqueRenderUnits}, active=${report.activeFrames}, staticHold=${report.staticHoldFrames}, transition=${report.transitionFrames})`,
    );
  }

  for (const sc of report.scenes) {
    const pagePart = sc.page !== undefined ? `page ${sc.page} ` : "";
    const rangePart =
      sc.startSec !== undefined && sc.endSec !== undefined
        ? ` [${formatClock(sc.startSec)} - ${formatClock(sc.endSec)}]`
        : "";
    const captionLabel =
      sc.captionTarget !== undefined ? `${sc.captionMode}(${sc.captionTarget})` : sc.captionMode;
    lines.push(
      `Scene ${sc.sceneIndex} (${pagePart}pageId="${sc.pageId}", captions=${captionLabel}, transition=${formatTransitionLabel(sc.transition)})${rangePart}`,
    );
    for (const b of sc.beats) {
      const timePrefix =
        b.startSec !== undefined && b.endSec !== undefined
          ? `[${formatClock(b.startSec)} - ${formatClock(b.endSec)}] `
          : "";
      const timingDetail =
        b.speechDurationSec !== undefined && b.exactSilencePadSec !== undefined
          ? ` (speech ${b.speechDurationSec.toFixed(2)}s + pad ${b.exactSilencePadSec.toFixed(2)}s)`
          : "";
      const actionsDetail = b.actions.length > 0 ? ` | actions: ${b.actions.join(", ")}` : "";
      const captionDetail =
        b.captionText !== undefined ? ` | caption: ${JSON.stringify(b.captionText)}` : "";
      lines.push(
        `  ${timePrefix}beat "${b.beatKey}"${timingDetail}${actionsDetail}${captionDetail}`,
      );
    }
  }

  if (report.unreferencedTargets.length > 0) {
    const items = report.unreferencedTargets.map((u) => `${u.pageId}#${u.nodeId}`).join(", ");
    lines.push(`Unreferenced targets (${report.unreferencedTargets.length}): ${items}`);
  }

  if (report.diagnostics.length > 0) {
    lines.push(`Diagnostics (${report.diagnostics.length}):`);
    for (const d of report.diagnostics) {
      const sev = d.severity === "error" ? "ERROR" : "WARN";
      const locParts: string[] = [];
      if (d.sceneIndex !== undefined) {
        locParts.push(`scene ${d.sceneIndex}`);
      }
      if (d.beatIndex !== undefined) {
        locParts.push(`beat ${d.beatIndex}`);
      }
      if (d.pageId !== undefined) {
        locParts.push(`pageId="${d.pageId}"`);
      }
      if (d.target !== undefined) {
        locParts.push(`target="${d.target}"`);
      }
      const loc = locParts.length > 0 ? ` (${locParts.join(", ")})` : "";
      lines.push(`  ${sev} [${d.code}]${loc}: ${d.message}`);
    }
  }

  return `${lines.join("\n")}\n`;
}
