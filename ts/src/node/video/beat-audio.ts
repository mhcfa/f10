/**
 * FFmpeg-free local beat WAV loader (`resolveNormalizedStoryboardBeatAudio`) with `stat().isFile()`
 * parity against `music.ts`, `{ signal }` abort propagation mapped to `VIDEO_ABORTED`, strict
 * WYSIWYG `parseWav()` validation, and per-call resolved-path deduplication in storyboard order.
 *
 * Kept strictly free of `node:child_process`, `node:worker_threads`, network I/O, and disk caches
 * so `check.js` and `bin.js` remain 100% FFmpeg-free and worker-free.
 */

import type { Stats } from "node:fs";
import { readFile, stat } from "node:fs/promises";
import { resolve } from "node:path";

import { F10Error, describeError } from "../../errors.js";
import {
  assertOptionalBaseDir,
  assertPlainOptions,
  getOwnProperty,
  keysOf,
} from "../../validate.js";
import type { StoryboardSpec } from "../../video/spec.js";
import { beatKey } from "../../video/text.js";
import { VideoError, getErrnoCode, isSignalAborted, isVideoError } from "./errors.js";
import { parseWav } from "./wav.js";
import type { WavAudio } from "./wav.js";

export interface LoadedBeatAudio {
  readonly beatKey: string;
  readonly sceneIndex: number;
  readonly beatIndex: number;
  readonly wavPath: string;
  readonly wavBytes: Uint8Array;
  readonly durationSec: number;
  readonly sampleRate: number;
  readonly channels: 1 | 2;
  readonly frameCount: number;
}

export interface ResolvedStoryboardAudio {
  readonly clips: ReadonlyMap<string, LoadedBeatAudio>;
  readonly beatDurations: ReadonlyMap<string, number>;
  readonly stats: {
    readonly totalBeats: number;
    readonly audioBeats: number;
    readonly silentBeats: number;
  };
}

/** @internal */
export interface ResolveBeatAudioOptions {
  readonly baseDir?: string;
  readonly signal?: AbortSignal;
}

const RESOLVE_BEAT_AUDIO_OPTION_KEYS = keysOf<ResolveBeatAudioOptions>({
  baseDir: true,
  signal: true,
});

function isAbortError(err: unknown): boolean {
  return getErrnoCode(err) === "ABORT_ERR" || (err instanceof Error && err.name === "AbortError");
}

function createAbortError(signal: AbortSignal | undefined, cause?: unknown): VideoError {
  return new VideoError("VIDEO_ABORTED", "beat audio loading aborted by caller", {
    cause: signal?.reason ?? cause,
  });
}

/**
 * Loads and strictly validates all `beat.audioFile` WAV clips from a normalized `StoryboardSpec`
 * in deterministic storyboard order, deduplicating disk reads and WAV parses by resolved `wavPath`
 * within a single call.
 *
 * @internal
 */
export async function resolveNormalizedStoryboardBeatAudio(
  storyboard: StoryboardSpec,
  options?: ResolveBeatAudioOptions,
): Promise<ResolvedStoryboardAudio> {
  const validatedOpts = assertPlainOptions(
    options,
    "resolveNormalizedStoryboardBeatAudio options",
    RESOLVE_BEAT_AUDIO_OPTION_KEYS,
  );
  const baseDir = assertOptionalBaseDir(
    validatedOpts !== undefined ? getOwnProperty(validatedOpts, "baseDir") : undefined,
  );
  const rawSignal =
    validatedOpts !== undefined ? getOwnProperty(validatedOpts, "signal") : undefined;
  if (rawSignal !== undefined && !(rawSignal instanceof AbortSignal)) {
    throw new F10Error(
      "INVALID_VALUE",
      "resolveNormalizedStoryboardBeatAudio signal option must be an AbortSignal",
    );
  }

  if (isSignalAborted(rawSignal)) {
    throw createAbortError(rawSignal);
  }

  const effectiveBaseDir = resolve(baseDir ?? process.cwd());
  const clips = new Map<string, LoadedBeatAudio>();
  const beatDurations = new Map<string, number>();
  const loadedByPath = new Map<
    string,
    { readonly wavBytes: Uint8Array; readonly parsed: WavAudio }
  >();

  let totalBeats = 0;
  let audioBeats = 0;
  let silentBeats = 0;

  for (let sceneIndex = 0; sceneIndex < storyboard.scenes.length; sceneIndex += 1) {
    const currentScene = storyboard.scenes[sceneIndex];
    if (currentScene === undefined) {
      continue;
    }
    for (let beatIndex = 0; beatIndex < currentScene.beats.length; beatIndex += 1) {
      const currentBeat = currentScene.beats[beatIndex];
      if (currentBeat === undefined) {
        continue;
      }
      totalBeats += 1;

      if (currentBeat.audioFile === undefined) {
        silentBeats += 1;
        continue;
      }

      audioBeats += 1;
      const key = beatKey(sceneIndex, beatIndex, currentBeat.id);

      if (isSignalAborted(rawSignal)) {
        throw createAbortError(rawSignal);
      }

      const wavPath = resolve(effectiveBaseDir, currentBeat.audioFile);
      let cached = loadedByPath.get(wavPath);

      if (cached === undefined) {
        let info: Stats;
        try {
          info = await stat(wavPath);
        } catch (err: unknown) {
          if (isSignalAborted(rawSignal) || isAbortError(err)) {
            throw createAbortError(rawSignal, err);
          }
          throw new VideoError(
            "AUDIO_FILE_NOT_FOUND",
            `beat "${key}" audioFile not found or unreadable: "${wavPath}" (${describeError(err)})`,
            { beatKey: key, cause: err },
          );
        }

        if (isSignalAborted(rawSignal)) {
          throw createAbortError(rawSignal);
        }

        if (!info.isFile()) {
          throw new VideoError(
            "AUDIO_FILE_NOT_FOUND",
            `beat "${key}" audioFile path is not a regular file: "${wavPath}"`,
            { beatKey: key },
          );
        }

        let buf: Buffer;
        try {
          buf = await readFile(
            wavPath,
            rawSignal !== undefined ? { signal: rawSignal } : undefined,
          );
        } catch (err: unknown) {
          if (isSignalAborted(rawSignal) || isAbortError(err)) {
            throw createAbortError(rawSignal, err);
          }
          throw new VideoError(
            "AUDIO_FILE_NOT_FOUND",
            `beat "${key}" audioFile not found or unreadable: "${wavPath}" (${describeError(err)})`,
            { beatKey: key, cause: err },
          );
        }

        if (isSignalAborted(rawSignal)) {
          throw createAbortError(rawSignal);
        }

        const wavBytes = new Uint8Array(buf.buffer, buf.byteOffset, buf.byteLength);
        let parsed: WavAudio;
        try {
          parsed = parseWav(wavBytes);
        } catch (err: unknown) {
          if (isVideoError(err) && err.code === "INVALID_WAV") {
            throw new VideoError(
              "INVALID_WAV",
              `beat "${key}" audioFile "${wavPath}" is not a valid WAV: ${err.message}`,
              { beatKey: key, cause: err },
            );
          }
          throw err;
        }

        cached = { wavBytes, parsed };
        loadedByPath.set(wavPath, cached);
      }

      const clip: LoadedBeatAudio = {
        beatKey: key,
        sceneIndex,
        beatIndex,
        wavPath,
        wavBytes: cached.wavBytes,
        durationSec: cached.parsed.durationSec,
        sampleRate: cached.parsed.sampleRate,
        channels: cached.parsed.channels,
        frameCount: cached.parsed.frameCount,
      };
      clips.set(key, clip);
      beatDurations.set(key, cached.parsed.durationSec);
    }
  }

  return {
    clips,
    beatDurations,
    stats: {
      totalBeats,
      audioBeats,
      silentBeats,
    },
  };
}
