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
import { getOwnProperty } from "../../validate.js";
import type { AuditedVideoTimeline } from "../../video/audit.js";
import { extractCaptionCues } from "../../video/sidecar.js";
import type { VideoAuditThresholds } from "../../video/spec.js";
import { validateResolveAudioOptionFields } from "./cache.js";
import type {
  ResolveStoryboardAudioOptions,
  ResolvedStoryboardAudio,
  ValidatedResolveAudioOptionFields,
} from "./cache.js";
import type { VideoCheckResult } from "./check.js";
import { validateThresholdsOption } from "./config.js";

/** @internal */
export interface ValidatedSharedCheckRenderOptions {
  readonly audioFields: ValidatedResolveAudioOptionFields;
  readonly estimate: boolean;
  readonly thresholds: VideoAuditThresholds | undefined;
}

/** @internal */
export interface AssembleVideoCheckResultParams {
  readonly spatialHasErrors: boolean;
  readonly spatialSummary: DocumentSummary;
  readonly spatialDiagnostics: readonly Diagnostic[];
  readonly audited: AuditedVideoTimeline;
  readonly durationSource: "audio" | "estimate";
  readonly audio?: ResolvedStoryboardAudio;
  readonly musicPath?: string;
}

/**
 * Validates the option fields shared across `checkVideo()` and `renderVideo()` after top-level
 * allowed-key validation (`audioFields`, `estimate`, `offline`/`estimate` mutual exclusion,
 * and `thresholds`).
 *
 * @internal
 */
export function validateSharedCheckRenderOptions(
  options: object | undefined,
  context: "checkVideo" | "renderVideo",
): ValidatedSharedCheckRenderOptions {
  const audioFields = validateResolveAudioOptionFields(options, context);

  const rawEstimate = options !== undefined ? getOwnProperty(options, "estimate") : undefined;
  if (rawEstimate !== undefined && typeof rawEstimate !== "boolean") {
    throw new F10Error("INVALID_VALUE", `${context} estimate option must be a boolean`);
  }
  if (audioFields.offline === true && rawEstimate === true) {
    throw new F10Error(
      "INVALID_VALUE",
      `${context} cannot combine offline: true and estimate: true`,
    );
  }

  const thresholds = validateThresholdsOption(
    options !== undefined ? getOwnProperty(options, "thresholds") : undefined,
  );

  return {
    audioFields,
    estimate: rawEstimate === true,
    thresholds,
  };
}

/**
 * Builds canonical `ResolveStoryboardAudioOptions` from validated shared audio fields and an
 * optional caller `AbortSignal` (composing with `ttsOptions.signal` via `AbortSignal.any`).
 *
 * @internal
 */
export function buildAudioResolveOptions(
  audioFields: ValidatedResolveAudioOptionFields,
  callerSignal: AbortSignal | undefined,
): ResolveStoryboardAudioOptions {
  const validatedTtsOptions = audioFields.hasTtsOptions ? audioFields.ttsOptions : undefined;
  const combinedSignal =
    callerSignal !== undefined && validatedTtsOptions?.signal !== undefined
      ? AbortSignal.any([callerSignal, validatedTtsOptions.signal])
      : (callerSignal ?? validatedTtsOptions?.signal);

  return {
    ...(audioFields.baseDir !== undefined ? { baseDir: audioFields.baseDir } : {}),
    ...(audioFields.cacheDir !== undefined ? { cacheDir: audioFields.cacheDir } : {}),
    ...(audioFields.offline !== undefined ? { offline: audioFields.offline } : {}),
    ...(audioFields.concurrency !== undefined ? { concurrency: audioFields.concurrency } : {}),
    ...(audioFields.hasTrim ? { trim: audioFields.trimEnabled } : {}),
    ...(audioFields.trimPrerecorded !== undefined
      ? { trimPrerecorded: audioFields.trimPrerecorded }
      : {}),
    ...(audioFields.synthesizer !== undefined ? { synthesizer: audioFields.synthesizer } : {}),
    ...(validatedTtsOptions !== undefined ? { ttsOptions: validatedTtsOptions } : {}),
    ...(audioFields.onProgress !== undefined ? { onProgress: audioFields.onProgress } : {}),
    ...(combinedSignal !== undefined ? { signal: combinedSignal } : {}),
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
  const {
    spatialHasErrors,
    spatialSummary,
    spatialDiagnostics,
    audited,
    durationSource,
    audio,
    musicPath,
  } = params;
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
    durationSource,
  };
}
