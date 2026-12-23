/**
 * Structured operational error contract (`VideoError`, closed 12-code `VIDEO_ERROR_CODES`)
 * for Node TTS adapters, content-hash audio cache, WAV parsing, FFmpeg mastering/muxing,
 * raster worker pools, and blocked video renders.
 *
 * Kept strictly separate from `ts/src/errors.ts` so `CORE_ERROR_CODES` (43) and
 * `RUNTIME_ERROR_CODES` (4) stay locked 1:1 with `f10-core` and `f10-wasm`.
 */

import { keysOf } from "../../validate.js";
import type { VoiceSpec } from "../../video/spec.js";
import type { VideoCheckResult } from "./check.js";

export const VIDEO_ERROR_CODES = Object.freeze([
  "INVALID_WAV",
  "TTS_AUTH_MISSING",
  "TTS_REQUEST_FAILED",
  "TTS_TIMEOUT",
  "TTS_INVALID_RESPONSE",
  "AUDIO_FILE_NOT_FOUND",
  "TTS_CACHE_MISS",
  "TTS_CACHE_CORRUPT",
  "FFMPEG_NOT_FOUND",
  "FFMPEG_FAILED",
  "WORKER_FAILED",
  "VIDEO_RENDER_BLOCKED",
] as const);

export type VideoErrorCode = (typeof VIDEO_ERROR_CODES)[number];

const VIDEO_ERROR_CODE_SET: ReadonlySet<string> = new Set(VIDEO_ERROR_CODES);

const VOICE_PROVIDERS: ReadonlySet<string> = keysOf<Record<VoiceSpec["provider"], true>>({
  gemini: true,
  elevenlabs: true,
  openai: true,
  prerecorded: true,
});

function isVoiceProvider(value: unknown): value is VoiceSpec["provider"] {
  return typeof value === "string" && VOICE_PROVIDERS.has(value);
}

function isNonArrayObject(value: unknown): value is object {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

function isVideoCheckResultLike(value: unknown): value is VideoCheckResult {
  if (!isNonArrayObject(value)) {
    return false;
  }
  const hasErrors: unknown = Reflect.get(value, "hasErrors");
  const durationSource: unknown = Reflect.get(value, "durationSource");
  const spatialSummary: unknown = Reflect.get(value, "spatialSummary");
  const spatialDiagnostics: unknown = Reflect.get(value, "spatialDiagnostics");
  const videoReport: unknown = Reflect.get(value, "videoReport");
  const captionCues: unknown = Reflect.get(value, "captionCues");
  const audio: unknown = Reflect.get(value, "audio");
  const musicPath: unknown = Reflect.get(value, "musicPath");

  if (
    typeof hasErrors !== "boolean" ||
    (durationSource !== "audio" && durationSource !== "estimate") ||
    !isNonArrayObject(spatialSummary) ||
    !Array.isArray(spatialDiagnostics) ||
    !isNonArrayObject(videoReport)
  ) {
    return false;
  }

  if (
    typeof Reflect.get(spatialSummary, "pageCount") !== "number" ||
    typeof Reflect.get(spatialSummary, "errorCount") !== "number" ||
    typeof Reflect.get(spatialSummary, "warningCount") !== "number" ||
    !Array.isArray(Reflect.get(spatialSummary, "pages"))
  ) {
    return false;
  }

  if (
    typeof Reflect.get(videoReport, "hasErrors") !== "boolean" ||
    !Array.isArray(Reflect.get(videoReport, "scenes")) ||
    !Array.isArray(Reflect.get(videoReport, "diagnostics"))
  ) {
    return false;
  }

  if (captionCues !== undefined && !Array.isArray(captionCues)) {
    return false;
  }

  if (audio !== undefined && !isNonArrayObject(audio)) {
    return false;
  }

  if (musicPath !== undefined && typeof musicPath !== "string") {
    return false;
  }

  return true;
}

export interface VideoErrorOptions {
  readonly provider?: VoiceSpec["provider"];
  readonly beatKey?: string;
  readonly status?: number;
  readonly cacheHash?: string;
  readonly exitCode?: number;
  readonly workerId?: number;
  readonly checkResult?: VideoCheckResult;
  readonly cause?: unknown;
}

/**
 * Structured operational error for Node video audio/TTS/cache/FFmpeg/worker/render failures.
 *
 * Sets optional diagnostic attributes (`provider`, `beatKey`, `status`, `cacheHash`, `exitCode`,
 * `workerId`, `checkResult`) as own properties iff defined in `options`.
 */
export class VideoError extends Error {
  override readonly name = "VideoError";
  readonly code: VideoErrorCode;
  declare readonly provider?: VoiceSpec["provider"];
  declare readonly beatKey?: string;
  declare readonly status?: number;
  declare readonly cacheHash?: string;
  declare readonly exitCode?: number;
  declare readonly workerId?: number;
  declare readonly checkResult?: VideoCheckResult;

  constructor(code: VideoErrorCode, message: string, options?: VideoErrorOptions) {
    super(message, options?.cause !== undefined ? { cause: options.cause } : undefined);
    this.code = code;
    if (options?.provider !== undefined) {
      this.provider = options.provider;
    }
    if (options?.beatKey !== undefined) {
      this.beatKey = options.beatKey;
    }
    if (options?.status !== undefined) {
      this.status = options.status;
    }
    if (options?.cacheHash !== undefined) {
      this.cacheHash = options.cacheHash;
    }
    if (options?.exitCode !== undefined) {
      this.exitCode = options.exitCode;
    }
    if (options?.workerId !== undefined) {
      this.workerId = options.workerId;
    }
    if (options?.checkResult !== undefined) {
      this.checkResult = options.checkResult;
    }
  }
}

export function isVideoErrorCode(value: unknown): value is VideoErrorCode {
  return typeof value === "string" && VIDEO_ERROR_CODE_SET.has(value);
}

export function isVideoError(value: unknown): value is VideoError {
  return value instanceof VideoError;
}

/**
 * Extracts a Node.js `ErrnoException`-style string `code` (e.g. `"ENOENT"`) if present.
 *
 * @internal
 */
export function getErrnoCode(err: unknown): string | undefined {
  if (typeof err === "object" && err !== null && "code" in err) {
    const code: unknown = Reflect.get(err, "code");
    return typeof code === "string" ? code : undefined;
  }
  return undefined;
}

/**
 * Returns `true` when an optional `AbortSignal` is already in the aborted state.
 *
 * @internal
 */
export function isSignalAborted(signal: AbortSignal | undefined): boolean {
  return signal?.aborted === true;
}

/**
 * Internal helper returning `err` directly when already a `VideoError`, or rehydrating a
 * structural `{ name: "VideoError", code, message, ... }` payload (e.g., from another package
 * instance or JS realm) into a genuine `VideoError` preserving `cause`.
 *
 * @internal
 */
export function rehydrateVideoError(err: unknown): VideoError | undefined {
  if (isVideoError(err)) {
    return err;
  }
  if (typeof err === "object" && err !== null) {
    try {
      const name: unknown = Reflect.get(err, "name");
      const code: unknown = Reflect.get(err, "code");
      if (name === "VideoError" && isVideoErrorCode(code)) {
        const rawMessage: unknown = Reflect.get(err, "message");
        const message = typeof rawMessage === "string" && rawMessage.length > 0 ? rawMessage : code;
        const rawProvider: unknown = Object.hasOwn(err, "provider")
          ? Reflect.get(err, "provider")
          : undefined;
        const rawBeatKey: unknown = Object.hasOwn(err, "beatKey")
          ? Reflect.get(err, "beatKey")
          : undefined;
        const rawStatus: unknown = Object.hasOwn(err, "status")
          ? Reflect.get(err, "status")
          : undefined;
        const rawCacheHash: unknown = Object.hasOwn(err, "cacheHash")
          ? Reflect.get(err, "cacheHash")
          : undefined;
        const rawExitCode: unknown = Object.hasOwn(err, "exitCode")
          ? Reflect.get(err, "exitCode")
          : undefined;
        const rawWorkerId: unknown = Object.hasOwn(err, "workerId")
          ? Reflect.get(err, "workerId")
          : undefined;
        const rawCheckResult: unknown = Object.hasOwn(err, "checkResult")
          ? Reflect.get(err, "checkResult")
          : undefined;

        return new VideoError(code, message, {
          ...(isVoiceProvider(rawProvider) ? { provider: rawProvider } : {}),
          ...(typeof rawBeatKey === "string" ? { beatKey: rawBeatKey } : {}),
          ...(typeof rawStatus === "number" && Number.isFinite(rawStatus)
            ? { status: rawStatus }
            : {}),
          ...(typeof rawCacheHash === "string" ? { cacheHash: rawCacheHash } : {}),
          ...(typeof rawExitCode === "number" && Number.isFinite(rawExitCode)
            ? { exitCode: rawExitCode }
            : {}),
          ...(typeof rawWorkerId === "number" &&
          Number.isSafeInteger(rawWorkerId) &&
          rawWorkerId >= 0
            ? { workerId: rawWorkerId }
            : {}),
          ...(isVideoCheckResultLike(rawCheckResult) ? { checkResult: rawCheckResult } : {}),
          cause: err,
        });
      }
    } catch {
      return undefined;
    }
  }
  return undefined;
}
