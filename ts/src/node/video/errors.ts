/**
 * Structured operational error contract (`VideoError`, closed 10-code `VIDEO_ERROR_CODES`)
 * for Node TTS adapters, content-hash audio cache, WAV parsing, and FFmpeg mastering.
 *
 * Kept strictly separate from `ts/src/errors.ts` so `CORE_ERROR_CODES` (43) and
 * `RUNTIME_ERROR_CODES` (4) stay locked 1:1 with `f10-core` and `f10-wasm`.
 */

import { keysOf } from "../../validate.js";
import type { VoiceSpec } from "../../video/spec.js";

export const VIDEO_ERROR_CODES = [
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
] as const;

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

export interface VideoErrorOptions {
  readonly provider?: VoiceSpec["provider"];
  readonly beatKey?: string;
  readonly status?: number;
  readonly cacheHash?: string;
  readonly exitCode?: number;
  readonly cause?: unknown;
}

/**
 * Structured operational error for Node video audio/TTS/cache/FFmpeg failures.
 *
 * Sets optional diagnostic attributes (`provider`, `beatKey`, `status`, `cacheHash`, `exitCode`)
 * as own properties iff defined in `options`.
 */
export class VideoError extends Error {
  override readonly name = "VideoError";
  readonly code: VideoErrorCode;
  declare readonly provider?: VoiceSpec["provider"];
  declare readonly beatKey?: string;
  declare readonly status?: number;
  declare readonly cacheHash?: string;
  declare readonly exitCode?: number;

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
  }
}

export function isVideoErrorCode(value: unknown): value is VideoErrorCode {
  return typeof value === "string" && VIDEO_ERROR_CODE_SET.has(value);
}

export function isVideoError(value: unknown): value is VideoError {
  return value instanceof VideoError;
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
          cause: err,
        });
      }
    } catch {
      return undefined;
    }
  }
  return undefined;
}
