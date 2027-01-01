/**
 * Shared FFmpeg-free preflight helpers for `checkVideo()` and `renderVideo()`.
 *
 * Contains zero FFmpeg, `node:child_process`, `node:worker_threads`, or duplicate timeline-solver
 * references so `check.js` and `bin.js` stay FFmpeg-free and worker-free while `render.ts`
 * preserves its single-pass normalization and timeline analysis invariant.
 *
 * @internal
 */

import type { DocumentSummary } from "../../audit.js";
import type { Diagnostic } from "../../diagnostics.js";
import { F10Error } from "../../errors.js";
import { assertOptionalBaseDir, getOwnProperty } from "../../validate.js";
import { validateAuditThresholds } from "../../video/audit.js";
import type { AuditedVideoTimeline } from "../../video/audit.js";
import { extractCaptionCues } from "../../video/sidecar.js";
import type { VideoAuditThresholds } from "../../video/spec.js";
import type { ResolvedStoryboardAudio } from "./beat-audio.js";
import type { VideoCheckResult } from "./check.js";

/** @internal */
export interface ValidatedSharedCheckRenderOptions {
  readonly baseDir: string | undefined;
  readonly thresholds: VideoAuditThresholds | undefined;
  readonly signal: AbortSignal | undefined;
}

/** @internal */
export interface AssembleVideoCheckResultParams {
  readonly spatialHasErrors: boolean;
  readonly spatialSummary: DocumentSummary;
  readonly spatialDiagnostics: readonly Diagnostic[];
  readonly audited: AuditedVideoTimeline;
  readonly audio?: ResolvedStoryboardAudio;
  readonly musicPath?: string;
}

/**
 * Validates the option fields shared across `checkVideo()` and `renderVideo()` after top-level
 * allowed-key validation (`baseDir`, `thresholds`, and `signal`).
 *
 * @internal
 */
export function validateSharedCheckRenderOptions(
  options: object | undefined,
  context: "checkVideo" | "renderVideo",
): ValidatedSharedCheckRenderOptions {
  const baseDir = assertOptionalBaseDir(
    options !== undefined ? getOwnProperty(options, "baseDir") : undefined,
  );
  const thresholds = validateAuditThresholds(
    options !== undefined ? getOwnProperty(options, "thresholds") : undefined,
  );
  const rawSignal = options !== undefined ? getOwnProperty(options, "signal") : undefined;
  if (rawSignal !== undefined && !(rawSignal instanceof AbortSignal)) {
    throw new F10Error("INVALID_VALUE", `${context} signal option must be an AbortSignal`);
  }

  return {
    baseDir,
    thresholds,
    signal: rawSignal,
  };
}

/**
 * Assembles a canonical `VideoCheckResult` from compiled spatial audit data and an
 * `auditResolvedVideoTimeline()` result (extracting sidecar caption cues whenever a timeline was
 * solved).
 *
 * @internal
 */
export function assembleVideoCheckResult(params: AssembleVideoCheckResultParams): VideoCheckResult {
  const { spatialHasErrors, spatialSummary, spatialDiagnostics, audited, audio, musicPath } =
    params;
  const videoReport = audited.report;
  const captionCues =
    audited.timeline !== undefined ? extractCaptionCues(audited.timeline) : undefined;

  return {
    hasErrors: spatialHasErrors || videoReport.hasErrors,
    spatialSummary,
    spatialDiagnostics,
    ...(captionCues !== undefined ? { captionCues } : {}),
    videoReport,
    ...(audio !== undefined ? { audio } : {}),
    ...(musicPath !== undefined ? { musicPath } : {}),
  };
}
