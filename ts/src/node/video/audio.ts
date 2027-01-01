/**
 * Pure-TS CFR timeline audio assembly (`assembleTimelineWav`) and FFmpeg pan-before-2-pass
 * stereo `-16 LUFS` mastering (`masterNarrationAudio`) to deterministic 48 kHz 16-bit stereo WAV.
 */

import { spawn } from "node:child_process";
import { mkdtemp, readFile, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";

import { F10Error, describeError, formatUnknownValue } from "../../errors.js";
import {
  assertAllowedKeys,
  assertOptionalBaseDir,
  assertPlainOptions,
  getOwnProperty,
  isPlainRecord,
  keysOf,
} from "../../validate.js";
import { normalizeZero } from "../../video/easing.js";
import {
  MAX_MUSIC_DUCK_DB,
  MAX_MUSIC_VOLUME_DB,
  MIN_MUSIC_DUCK_DB,
  MIN_MUSIC_VOLUME_DB,
} from "../../video/spec.js";
import type { SolvedBeat } from "../../video/spec.js";
import type { SolvedVideoTimeline } from "../../video/timeline/types.js";
import { writeFileAtomic } from "./atomic.js";
import type { ResolvedMusicBedConfig } from "./config.js";
import { VideoError, getErrnoCode, isSignalAborted } from "./errors.js";
import { createFfmpegTeardown, trimStderrSnippet } from "./ffmpeg.js";
import { assertMusicFileReadable } from "./music.js";
import type { AbortSignalLike, LoadedBeatAudio, LoudnessStats } from "./types.js";
import {
  assertValidSampleRate,
  createSilenceWavPcm16,
  encodeWavFloat32,
  parseWav,
  parseWavHeader,
} from "./wav.js";
import type { WavAudio } from "./wav.js";

const DEFAULT_MASTER_SAMPLE_RATE = 48_000;
const DEFAULT_LOUDNESS_TARGET_LUFS = -16;
const DEFAULT_TRUE_PEAK_DBTP = -1.5;
const DEFAULT_LRA_LU = 11;

const MAX_CLIP_OVERRUN_MS = 10;
const MUSIC_LOOP_CROSSFADE_SEC = 0.05;
const MAX_LIMITER_OVERSAMPLE_RATE = 384_000;
const LOUDNORM_JSON_RE = /\{[^{}]*"input_i"\s*:[^{}]*\}/g;

const LOUDNORM_MEASURED_I_MIN = -99;
const LOUDNORM_MEASURED_I_MAX = 0;
const LOUDNORM_MEASURED_LRA_MIN = 0;
const LOUDNORM_MEASURED_LRA_MAX = 99;
const LOUDNORM_MEASURED_TP_MIN = -99;
const LOUDNORM_MEASURED_TP_MAX = 99;
const LOUDNORM_MEASURED_THRESH_MIN = -99;
const LOUDNORM_MEASURED_THRESH_MAX = 0;
const LOUDNORM_OFFSET_MIN = -99;
const LOUDNORM_OFFSET_MAX = 99;
const LOUDNORM_SATURATED_I_THRESHOLD = 25;
const HEADROOM_MARGIN_DB = 6;
const MAX_HEADROOM_ATTENUATION_DB = 1_000;

export type BeatClipInput = ReadonlyMap<string, LoadedBeatAudio | Uint8Array>;

export interface MasterAudioOptions {
  readonly outputPath?: string;
  readonly baseDir?: string;
  readonly ffmpegPath?: string;
  readonly targetLufs?: number;
  readonly targetTruePeakDbtp?: number;
  readonly targetLraLu?: number;
  readonly sampleRate?: number;
  readonly music?: ResolvedMusicBedConfig;
  readonly signal?: AbortSignalLike;
}

export interface MasteredAudioResult {
  readonly wavBytes: Uint8Array;
  readonly outputPath?: string;
  readonly sampleRate: number;
  readonly channels: 2;
  readonly frameCount: number;
  readonly durationSec: number;
  readonly targetDurationSec: number;
  readonly durationDriftMs: number;
  readonly loudness: LoudnessStats;
}

const ASSEMBLE_OPTION_KEYS: ReadonlySet<string> = new Set(["defaultSampleRate"]);

const MASTER_OPTION_KEYS = keysOf<MasterAudioOptions>({
  outputPath: true,
  baseDir: true,
  ffmpegPath: true,
  targetLufs: true,
  targetTruePeakDbtp: true,
  targetLraLu: true,
  sampleRate: true,
  music: true,
  signal: true,
});

const RESOLVED_MUSIC_BED_KEYS = keysOf<ResolvedMusicBedConfig>({
  filePath: true,
  volumeDb: true,
  duckDb: true,
  fadeInSec: true,
  fadeOutSec: true,
  loop: true,
  startOffsetSec: true,
  duckAttackSec: true,
  duckReleaseSec: true,
  duckHoldSec: true,
});

function assertValidTimeline(timeline: SolvedVideoTimeline): void {
  if (typeof timeline !== "object" || timeline === null) {
    throw new F10Error("INVALID_VALUE", "timeline must be a SolvedVideoTimeline object");
  }
  if (
    typeof timeline.totalFrames !== "number" ||
    !Number.isSafeInteger(timeline.totalFrames) ||
    timeline.totalFrames < 0 ||
    typeof timeline.video?.fps !== "number" ||
    !Number.isFinite(timeline.video.fps) ||
    timeline.video.fps <= 0 ||
    !Array.isArray(timeline.scenes)
  ) {
    throw new F10Error("INVALID_VALUE", "malformed SolvedVideoTimeline");
  }
}

function assertClipMap(clips: BeatClipInput, context: string): void {
  const raw: unknown = clips;
  if (!(raw instanceof Map)) {
    throw new F10Error("INVALID_VALUE", `${context} clips must be a Map`);
  }
}

function extractClipBytes(entry: unknown, beatKey: string): Uint8Array {
  if (entry instanceof Uint8Array) {
    return entry;
  }
  if (typeof entry === "object" && entry !== null) {
    const wavBytes: unknown = Reflect.get(entry, "wavBytes");
    if (wavBytes instanceof Uint8Array) {
      return wavBytes;
    }
  }
  throw new F10Error(
    "INVALID_VALUE",
    `clip entry for beat "${beatKey}" must be a LoadedBeatAudio or Uint8Array`,
  );
}

function measurePeak(samples: Float32Array): number {
  let peak = 0;
  for (let i = 0; i < samples.length; i += 1) {
    const abs = Math.abs(samples[i] ?? 0);
    if (abs > peak) {
      peak = abs;
    }
  }
  return peak;
}

/**
 * Pure-TS CFR audio track assembly: anchors each beat directly to
 * `Math.round((beat.startFrame / fps) * sampleRate)` with zero cumulative rounding drift,
 * upmixes mono clips losslessly when mixed with stereo clips, rejects heterogeneous sample
 * rates or overruns `> 10 ms`, and leaves unvoiced beats as zero-filled silence.
 */
export function assembleTimelineWav(
  timeline: SolvedVideoTimeline,
  clips: BeatClipInput,
  options?: { readonly defaultSampleRate?: number },
): WavAudio {
  assertValidTimeline(timeline);
  assertClipMap(clips, "assembleTimelineWav");

  const validatedOpts = assertPlainOptions(
    options,
    "assembleTimelineWav options",
    ASSEMBLE_OPTION_KEYS,
  );
  const rawDefaultRate =
    validatedOpts !== undefined ? getOwnProperty(validatedOpts, "defaultSampleRate") : undefined;
  const defaultSampleRate =
    rawDefaultRate !== undefined
      ? assertValidSampleRate(rawDefaultRate, "assembleTimelineWav defaultSampleRate")
      : DEFAULT_MASTER_SAMPLE_RATE;

  const decodedByBeat = new Map<string, WavAudio>();
  let commonSampleRate: number | undefined;
  let anyStereo = false;

  for (const currentScene of timeline.scenes) {
    for (const currentBeat of currentScene.beats) {
      const clipEntry = clips.get(currentBeat.beatKey);
      if (clipEntry === undefined) {
        continue;
      }
      const bytes = extractClipBytes(clipEntry, currentBeat.beatKey);
      const parsed = parseWav(bytes);
      if (commonSampleRate === undefined) {
        commonSampleRate = parsed.sampleRate;
      } else if (parsed.sampleRate !== commonSampleRate) {
        throw new F10Error(
          "INVALID_VALUE",
          `heterogeneous clip sample rates in assembleTimelineWav: beat "${currentBeat.beatKey}" is ${parsed.sampleRate} Hz, expected ${commonSampleRate} Hz`,
        );
      }
      if (parsed.channels === 2) {
        anyStereo = true;
      }
      decodedByBeat.set(currentBeat.beatKey, parsed);
    }
  }

  const sampleRate = commonSampleRate ?? defaultSampleRate;
  const channels: 1 | 2 = decodedByBeat.size === 0 ? 2 : anyStereo ? 2 : 1;
  const fps = timeline.video.fps;
  const totalAudioFrames = Math.round((timeline.totalFrames / fps) * sampleRate);
  const outSamples = new Float32Array(totalAudioFrames * channels);

  for (const currentScene of timeline.scenes) {
    for (const currentBeat of currentScene.beats) {
      const clip = decodedByBeat.get(currentBeat.beatKey);
      if (clip === undefined) {
        continue;
      }
      const startSample = Math.round((currentBeat.startFrame / fps) * sampleRate);
      const slotEndSample = Math.round((currentBeat.endFrame / fps) * sampleRate);
      const boundedSlotEnd = Math.min(slotEndSample, totalAudioFrames);
      const slotFrames = Math.max(0, boundedSlotEnd - startSample);

      const overrunFrames = clip.frameCount - slotFrames;
      const overrunMs = (overrunFrames / sampleRate) * 1000;
      if (overrunMs > MAX_CLIP_OVERRUN_MS + 1e-9) {
        throw new F10Error(
          "INVALID_VALUE",
          `clip for beat "${currentBeat.beatKey}" overruns its solved slot by ${overrunMs.toFixed(2)} ms (max ${MAX_CLIP_OVERRUN_MS} ms)`,
        );
      }

      const copyFrames = Math.max(
        0,
        Math.min(clip.frameCount, slotFrames, totalAudioFrames - startSample),
      );
      if (copyFrames === 0) {
        continue;
      }

      if (channels === 1) {
        outSamples.set(clip.samples.subarray(0, copyFrames), startSample);
      } else if (clip.channels === 2) {
        outSamples.set(clip.samples.subarray(0, copyFrames * 2), startSample * 2);
      } else {
        for (let f = 0; f < copyFrames; f += 1) {
          const s = clip.samples[f] ?? 0;
          const dst = (startSample + f) * 2;
          outSamples[dst] = s;
          outSamples[dst + 1] = s;
        }
      }
    }
  }

  return {
    sampleRate,
    channels,
    frameCount: totalAudioFrames,
    durationSec: normalizeZero(totalAudioFrames / sampleRate),
    samples: outSamples,
  };
}

const MAX_AUDIO_STDERR_BUFFER_CHARS = 64 * 1024;

function runFfmpeg(
  ffmpegPath: string,
  args: readonly string[],
  signal: AbortSignalLike | undefined,
): Promise<{ readonly stderr: string }> {
  if (signal?.aborted === true) {
    return Promise.reject(
      new VideoError("VIDEO_ABORTED", "ffmpeg execution aborted by caller", {
        cause: signal.reason,
      }),
    );
  }

  return new Promise<{ readonly stderr: string }>((resolveRun, rejectRun) => {
    const child = spawn(ffmpegPath, args, { stdio: ["ignore", "pipe", "pipe"] });
    let stderr = "";
    let settled = false;
    const teardown = createFfmpegTeardown(child, () => settled);

    const cleanupSignal = (): void => {
      signal?.removeEventListener("abort", onAbort);
      teardown.cancel();
    };

    const onAbort = (): void => {
      teardown.terminate();
    };

    if (signal !== undefined) {
      signal.addEventListener("abort", onAbort, { once: true });
    }

    // Drain stdout to avoid pipe backpressure stalls.
    child.stdout.resume();
    child.stderr.setEncoding("utf8");
    child.stderr.on("data", (chunk: string) => {
      stderr += chunk;
      if (stderr.length > MAX_AUDIO_STDERR_BUFFER_CHARS) {
        stderr = stderr.slice(stderr.length - MAX_AUDIO_STDERR_BUFFER_CHARS);
      }
    });

    child.once("error", (err: Error) => {
      if (settled) {
        return;
      }
      settled = true;
      cleanupSignal();
      if (signal?.aborted === true) {
        rejectRun(
          new VideoError("VIDEO_ABORTED", "ffmpeg execution aborted by caller", {
            cause: signal.reason,
          }),
        );
        return;
      }
      if (getErrnoCode(err) === "ENOENT") {
        rejectRun(
          new VideoError("FFMPEG_NOT_FOUND", `ffmpeg executable not found at "${ffmpegPath}"`, {
            cause: err,
          }),
        );
        return;
      }
      rejectRun(
        new VideoError(
          "FFMPEG_FAILED",
          `failed to spawn ffmpeg at "${ffmpegPath}": ${describeError(err)}`,
          { cause: err },
        ),
      );
    });

    child.once("close", (code, termSignal) => {
      if (settled) {
        return;
      }
      settled = true;
      cleanupSignal();

      if (signal?.aborted === true) {
        rejectRun(
          new VideoError("VIDEO_ABORTED", "ffmpeg execution aborted by caller", {
            ...(typeof code === "number" ? { exitCode: code } : {}),
            cause: signal.reason,
          }),
        );
        return;
      }

      if (code !== 0) {
        const snippet = trimStderrSnippet(stderr);
        const reason =
          code !== null ? `exit code ${code}` : `terminated by signal ${String(termSignal)}`;
        rejectRun(
          new VideoError(
            "FFMPEG_FAILED",
            `ffmpeg failed (${reason})${snippet.length > 0 ? `: ${snippet}` : ""}`,
            typeof code === "number" ? { exitCode: code } : undefined,
          ),
        );
        return;
      }

      resolveRun({ stderr });
    });
  });
}

interface LoudnormMeasurement {
  readonly inputI: number;
  readonly inputLra: number;
  readonly inputTp: number;
  readonly inputThresh: number;
  readonly targetOffset: number;
  readonly outputI: number;
  readonly outputTp: number;
  readonly outputLra: number;
  readonly normalizationType?: string;
}

function parseLoudnormNumber(obj: object, key: string): number {
  const raw = getOwnProperty(obj, key);
  if (typeof raw === "number") {
    return raw;
  }
  if (typeof raw === "string") {
    const trimmed = raw.trim().toLowerCase();
    if (trimmed.length === 0) {
      return Number.NaN;
    }
    if (trimmed === "-inf") {
      return Number.NEGATIVE_INFINITY;
    }
    if (trimmed === "inf" || trimmed === "+inf") {
      return Number.POSITIVE_INFINITY;
    }
    return Number(trimmed);
  }
  return Number.NaN;
}

function parseLoudnormJsonFromStderr(stderr: string, passLabel: string): LoudnormMeasurement {
  let lastMatch: string | undefined;
  for (const match of stderr.matchAll(LOUDNORM_JSON_RE)) {
    lastMatch = match[0];
  }
  if (lastMatch === undefined) {
    throw new VideoError(
      "FFMPEG_FAILED",
      `ffmpeg ${passLabel} did not emit loudnorm JSON telemetry: ${trimStderrSnippet(stderr)}`,
    );
  }

  let parsed: unknown;
  try {
    parsed = JSON.parse(lastMatch);
  } catch (err: unknown) {
    throw new VideoError(
      "FFMPEG_FAILED",
      `failed to parse ffmpeg ${passLabel} loudnorm JSON: ${describeError(err)}`,
      { cause: err },
    );
  }

  if (!isPlainRecord(parsed)) {
    throw new VideoError(
      "FFMPEG_FAILED",
      `ffmpeg ${passLabel} loudnorm JSON payload was not an object`,
    );
  }

  const rawNormType = getOwnProperty(parsed, "normalization_type");

  return {
    inputI: parseLoudnormNumber(parsed, "input_i"),
    inputLra: parseLoudnormNumber(parsed, "input_lra"),
    inputTp: parseLoudnormNumber(parsed, "input_tp"),
    inputThresh: parseLoudnormNumber(parsed, "input_thresh"),
    targetOffset: parseLoudnormNumber(parsed, "target_offset"),
    outputI: parseLoudnormNumber(parsed, "output_i"),
    outputTp: parseLoudnormNumber(parsed, "output_tp"),
    outputLra: parseLoudnormNumber(parsed, "output_lra"),
    ...(typeof rawNormType === "string"
      ? { normalizationType: rawNormType.trim().toLowerCase() }
      : {}),
  };
}

function isAllPass1Finite(measured: LoudnormMeasurement): boolean {
  return (
    Number.isFinite(measured.inputI) &&
    Number.isFinite(measured.inputLra) &&
    Number.isFinite(measured.inputTp) &&
    Number.isFinite(measured.inputThresh) &&
    Number.isFinite(measured.targetOffset)
  );
}

function isWithinLoudnormBounds(measured: LoudnormMeasurement): boolean {
  return (
    isAllPass1Finite(measured) &&
    measured.inputI >= LOUDNORM_MEASURED_I_MIN &&
    measured.inputI <= LOUDNORM_MEASURED_I_MAX &&
    measured.inputLra >= LOUDNORM_MEASURED_LRA_MIN &&
    measured.inputLra <= LOUDNORM_MEASURED_LRA_MAX &&
    measured.inputTp >= LOUDNORM_MEASURED_TP_MIN &&
    measured.inputTp <= LOUDNORM_MEASURED_TP_MAX &&
    measured.inputThresh >= LOUDNORM_MEASURED_THRESH_MIN &&
    measured.inputThresh <= LOUDNORM_MEASURED_THRESH_MAX &&
    measured.targetOffset >= LOUDNORM_OFFSET_MIN &&
    measured.targetOffset <= LOUDNORM_OFFSET_MAX
  );
}

function finiteOrNull(value: number): number | null {
  return Number.isFinite(value) ? normalizeZero(value) : null;
}

function assertRequiredRangeOption(
  value: unknown,
  min: number,
  max: number,
  label: string,
): number {
  if (typeof value !== "number" || !Number.isFinite(value) || value < min || value > max) {
    throw new F10Error(
      "INVALID_VALUE",
      `${label} must be a finite number in [${min}, ${max}] (got ${formatUnknownValue(value)})`,
    );
  }
  return normalizeZero(value);
}

function assertRangeOption(
  value: unknown,
  fallback: number,
  min: number,
  max: number,
  label: string,
): number {
  if (value === undefined) {
    return fallback;
  }
  return assertRequiredRangeOption(value, min, max, label);
}

function assertNonNegativeOption(value: unknown, label: string): number {
  if (typeof value !== "number" || !Number.isFinite(value) || value < 0) {
    throw new F10Error(
      "INVALID_VALUE",
      `${label} must be a finite number >= 0 (got ${formatUnknownValue(value)})`,
    );
  }
  return normalizeZero(value);
}

function validateMusicBedInput(raw: unknown): ResolvedMusicBedConfig | undefined {
  if (raw === undefined) {
    return undefined;
  }
  if (!isPlainRecord(raw)) {
    throw new F10Error("INVALID_VALUE", "masterNarrationAudio music must be a plain object");
  }
  assertAllowedKeys(raw, RESOLVED_MUSIC_BED_KEYS, "masterNarrationAudio music");

  const rawFilePath = getOwnProperty(raw, "filePath");
  if (typeof rawFilePath !== "string" || rawFilePath.trim().length === 0) {
    throw new F10Error(
      "INVALID_VALUE",
      "masterNarrationAudio music.filePath must be a non-empty string",
    );
  }
  const volumeDb = assertRequiredRangeOption(
    getOwnProperty(raw, "volumeDb"),
    MIN_MUSIC_VOLUME_DB,
    MAX_MUSIC_VOLUME_DB,
    "masterNarrationAudio music.volumeDb",
  );
  const duckDb = assertRequiredRangeOption(
    getOwnProperty(raw, "duckDb"),
    MIN_MUSIC_DUCK_DB,
    MAX_MUSIC_DUCK_DB,
    "masterNarrationAudio music.duckDb",
  );
  const fadeInSec = assertNonNegativeOption(
    getOwnProperty(raw, "fadeInSec"),
    "masterNarrationAudio music.fadeInSec",
  );
  const fadeOutSec = assertNonNegativeOption(
    getOwnProperty(raw, "fadeOutSec"),
    "masterNarrationAudio music.fadeOutSec",
  );
  const rawLoop = getOwnProperty(raw, "loop");
  if (typeof rawLoop !== "boolean") {
    throw new F10Error(
      "INVALID_VALUE",
      `masterNarrationAudio music.loop must be a boolean (got ${formatUnknownValue(rawLoop)})`,
    );
  }
  const startOffsetSec = assertNonNegativeOption(
    getOwnProperty(raw, "startOffsetSec"),
    "masterNarrationAudio music.startOffsetSec",
  );
  const duckAttackSec = assertNonNegativeOption(
    getOwnProperty(raw, "duckAttackSec"),
    "masterNarrationAudio music.duckAttackSec",
  );
  const duckReleaseSec = assertNonNegativeOption(
    getOwnProperty(raw, "duckReleaseSec"),
    "masterNarrationAudio music.duckReleaseSec",
  );
  const duckHoldSec = assertNonNegativeOption(
    getOwnProperty(raw, "duckHoldSec"),
    "masterNarrationAudio music.duckHoldSec",
  );

  return {
    filePath: rawFilePath,
    volumeDb,
    duckDb,
    fadeInSec,
    fadeOutSec,
    loop: rawLoop,
    startOffsetSec,
    duckAttackSec,
    duckReleaseSec,
    duckHoldSec,
  };
}

interface SampleInterval {
  readonly start: number;
  readonly end: number;
}

function prepareMusicBedTimeline(
  sourceSamples: Float32Array,
  sourceFrames: number,
  expectedFrames: number,
  sampleRate: number,
  loop: boolean,
): { readonly samples: Float32Array; readonly activeFrames: number } {
  if (!loop) {
    const activeFrames = Math.min(sourceFrames, expectedFrames);
    return {
      samples: sourceSamples.subarray(0, activeFrames * 2),
      activeFrames,
    };
  }

  if (sourceFrames >= expectedFrames) {
    return {
      samples: sourceSamples.subarray(0, expectedFrames * 2),
      activeFrames: expectedFrames,
    };
  }

  const out = new Float32Array(expectedFrames * 2);
  const crossfadeFrames = Math.min(
    Math.round(MUSIC_LOOP_CROSSFADE_SEC * sampleRate),
    Math.floor(sourceFrames / 4),
  );

  if (crossfadeFrames >= 1) {
    const stride = sourceFrames - crossfadeFrames;
    for (let start = 0, iter = 0; start < expectedFrames; start += stride, iter += 1) {
      const hasNext = start + stride < expectedFrames;
      const limit = Math.min(sourceFrames, expectedFrames - start);
      for (let i = 0; i < limit; i += 1) {
        let weight = 1;
        if (iter > 0 && i < crossfadeFrames) {
          weight = 0.5 * (1 - Math.cos((Math.PI * i) / crossfadeFrames));
        } else if (hasNext && i >= sourceFrames - crossfadeFrames) {
          const k = i - (sourceFrames - crossfadeFrames);
          weight = 0.5 * (1 + Math.cos((Math.PI * k) / crossfadeFrames));
        }
        const dst = (start + i) * 2;
        const src = i * 2;
        out[dst] = (out[dst] ?? 0) + (sourceSamples[src] ?? 0) * weight;
        out[dst + 1] = (out[dst + 1] ?? 0) + (sourceSamples[src + 1] ?? 0) * weight;
      }
    }
  } else {
    for (let i = 0; i < expectedFrames; i += 1) {
      const src = (i % sourceFrames) * 2;
      const dst = i * 2;
      out[dst] = sourceSamples[src] ?? 0;
      out[dst + 1] = sourceSamples[src + 1] ?? 0;
    }
  }

  return { samples: out, activeFrames: expectedFrames };
}

function mergeSampleIntervals(
  intervals: readonly SampleInterval[],
  holdSamples: number,
): readonly SampleInterval[] {
  if (intervals.length <= 1) {
    return intervals;
  }
  const sorted = intervals.toSorted((a, b) => a.start - b.start || a.end - b.end);
  const merged: { start: number; end: number }[] = [];
  for (const iv of sorted) {
    const prev = merged[merged.length - 1];
    if (prev !== undefined && iv.start - prev.end <= holdSamples) {
      if (iv.end > prev.end) {
        prev.end = iv.end;
      }
    } else {
      merged.push({ start: iv.start, end: iv.end });
    }
  }
  return merged;
}

function buildDuckWeights(
  activeFrames: number,
  mergedIntervals: readonly SampleInterval[],
  attackSamples: number,
  releaseSamples: number,
): Float32Array {
  const weights = new Float32Array(activeFrames);
  for (const { start: s0, end: s1 } of mergedIntervals) {
    if (attackSamples > 0) {
      const aStart = Math.max(0, s0 - attackSamples);
      const aEnd = Math.min(activeFrames, s0);
      for (let i = aStart; i < aEnd; i += 1) {
        const u = (i - (s0 - attackSamples)) / attackSamples;
        const w = 0.5 * (1 - Math.cos(Math.PI * u));
        if (w > (weights[i] ?? 0)) {
          weights[i] = w;
        }
      }
    }
    const hStart = Math.max(0, s0);
    const hEnd = Math.min(activeFrames, s1);
    for (let i = hStart; i < hEnd; i += 1) {
      weights[i] = 1;
    }
    if (releaseSamples > 0) {
      const rStart = Math.max(0, s1);
      const rEnd = Math.min(activeFrames, s1 + releaseSamples);
      for (let i = rStart; i < rEnd; i += 1) {
        const u = (i - s1) / releaseSamples;
        const w = 0.5 * (1 + Math.cos(Math.PI * u));
        if (w > (weights[i] ?? 0)) {
          weights[i] = w;
        }
      }
    }
  }
  return weights;
}

function mixVoiceAndMusic(
  voiceSamples: Float32Array | undefined,
  musicSamples: Float32Array,
  activeFrames: number,
  expectedFrames: number,
  sampleRate: number,
  music: ResolvedMusicBedConfig,
  voicedIntervals: readonly SampleInterval[],
): Float32Array {
  const mix = new Float32Array(expectedFrames * 2);
  if (voiceSamples !== undefined) {
    mix.set(voiceSamples.subarray(0, expectedFrames * 2));
  }
  if (activeFrames <= 0) {
    return mix;
  }

  let duckWeights: Float32Array | undefined;
  if (voicedIntervals.length > 0 && music.duckDb !== 0) {
    const holdSamples = Math.round(music.duckHoldSec * sampleRate);
    const attackSamples = Math.round(music.duckAttackSec * sampleRate);
    const releaseSamples = Math.round(music.duckReleaseSec * sampleRate);
    const merged = mergeSampleIntervals(voicedIntervals, holdSamples);
    duckWeights = buildDuckWeights(activeFrames, merged, attackSamples, releaseSamples);
  }

  const fadeInSamples = Math.min(Math.round(music.fadeInSec * sampleRate), activeFrames);
  const fadeOutSamples = Math.min(Math.round(music.fadeOutSec * sampleRate), activeFrames);
  const baseGain = 10 ** (music.volumeDb / 20);

  for (let i = 0; i < activeFrames; i += 1) {
    const inGain =
      fadeInSamples > 0 && i < fadeInSamples
        ? 0.5 * (1 - Math.cos((Math.PI * i) / fadeInSamples))
        : 1;
    const outGain =
      fadeOutSamples > 0 && i >= activeFrames - fadeOutSamples
        ? 0.5 * (1 - Math.cos((Math.PI * (activeFrames - 1 - i)) / fadeOutSamples))
        : 1;
    const w = duckWeights !== undefined ? (duckWeights[i] ?? 0) : 0;
    const levelGain = w > 0 ? 10 ** ((music.volumeDb + w * music.duckDb) / 20) : baseGain;
    const gain = levelGain * inGain * outGain;
    const idx = i * 2;
    mix[idx] = (mix[idx] ?? 0) + (musicSamples[idx] ?? 0) * gain;
    mix[idx + 1] = (mix[idx + 1] ?? 0) + (musicSamples[idx + 1] ?? 0) * gain;
  }

  return mix;
}

interface BusLoudnormResult {
  readonly loudness: LoudnessStats;
  readonly outputBytes: Uint8Array;
}

async function runBusTwoPassLoudnorm(params: {
  readonly ffmpegPath: string;
  readonly inputPath: string;
  readonly outputPath: string;
  readonly monoPrefix: string;
  readonly sampleRate: number;
  readonly expectedFrames: number;
  readonly targetLufs: number;
  readonly targetTruePeakDbtp: number;
  readonly targetLraLu: number;
  readonly outputCodec: "pcm_s16le" | "pcm_f32le";
  readonly passPrefix: string;
  readonly signal: AbortSignalLike | undefined;
}): Promise<BusLoudnormResult> {
  const pass1Filter = `${params.monoPrefix}loudnorm=I=${params.targetLufs}:TP=${params.targetTruePeakDbtp}:LRA=${params.targetLraLu}:print_format=json`;
  const pass1 = await runFfmpeg(
    params.ffmpegPath,
    [
      "-hide_banner",
      "-nostats",
      "-f",
      "wav",
      "-i",
      params.inputPath,
      "-af",
      pass1Filter,
      "-f",
      "null",
      "-",
    ],
    params.signal,
  );
  const measured = parseLoudnormJsonFromStderr(pass1.stderr, `${params.passPrefix}pass 1`);

  let activeMeasured = measured;
  let attenuationDb = 0;
  let volumePrefix = "";

  if (
    isAllPass1Finite(measured) &&
    !isWithinLoudnormBounds(measured) &&
    measured.inputLra >= LOUDNORM_MEASURED_LRA_MIN &&
    measured.inputLra <= LOUDNORM_MEASURED_LRA_MAX &&
    (measured.inputI > LOUDNORM_MEASURED_I_MAX ||
      measured.inputThresh > LOUDNORM_MEASURED_THRESH_MAX ||
      measured.inputTp > LOUDNORM_MEASURED_TP_MAX)
  ) {
    const baseOverDb = Math.max(
      measured.inputI > LOUDNORM_MEASURED_I_MAX ? measured.inputI : 0,
      measured.inputThresh > LOUDNORM_MEASURED_THRESH_MAX ? measured.inputThresh : 0,
      measured.inputTp > LOUDNORM_MEASURED_TP_MAX ? measured.inputTp - LOUDNORM_MEASURED_TP_MAX : 0,
    );
    const overDb =
      measured.inputI >= LOUDNORM_SATURATED_I_THRESHOLD && measured.inputTp > baseOverDb
        ? measured.inputTp
        : baseOverDb;
    const candidateAttenuationDb = Math.ceil(overDb) + HEADROOM_MARGIN_DB;
    if (candidateAttenuationDb <= MAX_HEADROOM_ATTENUATION_DB) {
      attenuationDb = candidateAttenuationDb;
      volumePrefix = `volume=-${attenuationDb}dB,`;
      const restagedPass1Filter = `${params.monoPrefix}${volumePrefix}loudnorm=I=${params.targetLufs}:TP=${params.targetTruePeakDbtp}:LRA=${params.targetLraLu}:print_format=json`;
      const restagedPass1 = await runFfmpeg(
        params.ffmpegPath,
        [
          "-hide_banner",
          "-nostats",
          "-f",
          "wav",
          "-i",
          params.inputPath,
          "-af",
          restagedPass1Filter,
          "-f",
          "null",
          "-",
        ],
        params.signal,
      );
      activeMeasured = parseLoudnormJsonFromStderr(
        restagedPass1.stderr,
        `${params.passPrefix}pass 1 (headroom)`,
      );
    }
  }

  let loudness: LoudnessStats;

  if (isWithinLoudnormBounds(activeMeasured)) {
    const pass2Filter =
      `${params.monoPrefix}${volumePrefix}loudnorm=I=${params.targetLufs}:TP=${params.targetTruePeakDbtp}:LRA=${params.targetLraLu}` +
      `:measured_I=${activeMeasured.inputI}:measured_LRA=${activeMeasured.inputLra}` +
      `:measured_TP=${activeMeasured.inputTp}:measured_thresh=${activeMeasured.inputThresh}` +
      `:offset=${activeMeasured.targetOffset}:linear=true:print_format=json,aresample=${params.sampleRate},apad,atrim=end_sample=${params.expectedFrames}`;

    const pass2 = await runFfmpeg(
      params.ffmpegPath,
      [
        "-y",
        "-hide_banner",
        "-nostats",
        "-f",
        "wav",
        "-i",
        params.inputPath,
        "-af",
        pass2Filter,
        "-map_metadata",
        "-1",
        "-fflags",
        "+bitexact",
        "-ar",
        String(params.sampleRate),
        "-ac",
        "2",
        "-c:a",
        params.outputCodec,
        params.outputPath,
      ],
      params.signal,
    );
    const outStats = parseLoudnormJsonFromStderr(pass2.stderr, `${params.passPrefix}pass 2`);
    loudness = {
      inputLufs:
        attenuationDb > 0
          ? finiteOrNull(Math.round((activeMeasured.inputI + attenuationDb) * 100) / 100)
          : finiteOrNull(measured.inputI),
      outputLufs: finiteOrNull(outStats.outputI),
      outputTruePeakDbtp: finiteOrNull(outStats.outputTp),
      outputLraLu: finiteOrNull(outStats.outputLra),
      normalizationType: outStats.normalizationType === "dynamic" ? "dynamic" : "linear",
    };
  } else {
    const bypassFilter = `${params.monoPrefix}aresample=${params.sampleRate},apad,atrim=end_sample=${params.expectedFrames}`;
    await runFfmpeg(
      params.ffmpegPath,
      [
        "-y",
        "-hide_banner",
        "-nostats",
        "-f",
        "wav",
        "-i",
        params.inputPath,
        "-af",
        bypassFilter,
        "-map_metadata",
        "-1",
        "-fflags",
        "+bitexact",
        "-ar",
        String(params.sampleRate),
        "-ac",
        "2",
        "-c:a",
        params.outputCodec,
        params.outputPath,
      ],
      params.signal,
    );
    loudness = {
      inputLufs: finiteOrNull(measured.inputI),
      outputLufs: null,
      outputTruePeakDbtp: null,
      outputLraLu: null,
      normalizationType: "bypass",
    };
  }

  const outBuf = await readFile(params.outputPath);
  return {
    loudness,
    outputBytes: new Uint8Array(outBuf.buffer, outBuf.byteOffset, outBuf.byteLength),
  };
}

/**
 * Assembles beat clips onto the solved CFR frame grid and masters narration audio (plus optional
 * bus-normalized ducked background music bed) to deterministic 48 kHz 16-bit stereo PCM WAV
 * (`-16 LUFS` / `-1.5 dBTP` / `LRA 11`) with `0.000 ms` duration drift.
 */
export async function masterNarrationAudio(
  timeline: SolvedVideoTimeline,
  clips: BeatClipInput,
  options?: MasterAudioOptions,
): Promise<MasteredAudioResult> {
  assertValidTimeline(timeline);
  assertClipMap(clips, "masterNarrationAudio");

  const validatedOpts = assertPlainOptions(
    options,
    "masterNarrationAudio options",
    MASTER_OPTION_KEYS,
  );

  const rawOutputPath =
    validatedOpts !== undefined ? getOwnProperty(validatedOpts, "outputPath") : undefined;
  if (
    rawOutputPath !== undefined &&
    (typeof rawOutputPath !== "string" || rawOutputPath.trim().length === 0)
  ) {
    throw new F10Error(
      "INVALID_VALUE",
      "masterNarrationAudio outputPath must be a non-empty string when provided",
    );
  }

  const baseDir = assertOptionalBaseDir(
    validatedOpts !== undefined ? getOwnProperty(validatedOpts, "baseDir") : undefined,
  );
  const resolvedOutputPath =
    rawOutputPath !== undefined ? resolve(baseDir ?? process.cwd(), rawOutputPath) : undefined;

  const rawFfmpegPath =
    validatedOpts !== undefined ? getOwnProperty(validatedOpts, "ffmpegPath") : undefined;
  if (
    rawFfmpegPath !== undefined &&
    (typeof rawFfmpegPath !== "string" || rawFfmpegPath.trim().length === 0)
  ) {
    throw new F10Error(
      "INVALID_VALUE",
      "masterNarrationAudio ffmpegPath must be a non-empty string when provided",
    );
  }
  const ffmpegPath = rawFfmpegPath ?? "ffmpeg";

  const targetLufs = assertRangeOption(
    validatedOpts !== undefined ? getOwnProperty(validatedOpts, "targetLufs") : undefined,
    DEFAULT_LOUDNESS_TARGET_LUFS,
    -70,
    -5,
    "masterNarrationAudio targetLufs",
  );
  const targetTruePeakDbtp = assertRangeOption(
    validatedOpts !== undefined ? getOwnProperty(validatedOpts, "targetTruePeakDbtp") : undefined,
    DEFAULT_TRUE_PEAK_DBTP,
    -9,
    0,
    "masterNarrationAudio targetTruePeakDbtp",
  );
  const targetLraLu = assertRangeOption(
    validatedOpts !== undefined ? getOwnProperty(validatedOpts, "targetLraLu") : undefined,
    DEFAULT_LRA_LU,
    1,
    50,
    "masterNarrationAudio targetLraLu",
  );

  const rawSampleRate =
    validatedOpts !== undefined ? getOwnProperty(validatedOpts, "sampleRate") : undefined;
  const sampleRate =
    rawSampleRate !== undefined
      ? assertValidSampleRate(rawSampleRate, "masterNarrationAudio sampleRate")
      : DEFAULT_MASTER_SAMPLE_RATE;

  const music = validateMusicBedInput(
    validatedOpts !== undefined ? getOwnProperty(validatedOpts, "music") : undefined,
  );

  const rawSignal =
    validatedOpts !== undefined ? getOwnProperty(validatedOpts, "signal") : undefined;
  if (rawSignal !== undefined && !(rawSignal instanceof AbortSignal)) {
    throw new F10Error("INVALID_VALUE", "masterNarrationAudio signal must be an AbortSignal");
  }

  if (isSignalAborted(rawSignal)) {
    throw new VideoError("VIDEO_ABORTED", "audio mastering aborted by caller", {
      cause: rawSignal?.reason,
    });
  }

  if (music !== undefined) {
    await assertMusicFileReadable(music.filePath, rawSignal);
  }

  const targetDurationSec = normalizeZero(timeline.totalFrames / timeline.video.fps);
  const expectedFrames = Math.round(targetDurationSec * sampleRate);

  // Inspect referenced beat clips to detect all-silent timelines and heterogeneous sample rates.
  const referencedEntries: {
    readonly beat: SolvedBeat;
    readonly beatKey: string;
    readonly wavBytes: Uint8Array;
    readonly parsed: WavAudio;
  }[] = [];
  const sampleRates = new Set<number>();
  let anyNonZeroSample = false;

  for (const currentScene of timeline.scenes) {
    for (const currentBeat of currentScene.beats) {
      const entry = clips.get(currentBeat.beatKey);
      if (entry === undefined) {
        continue;
      }
      const wavBytes = extractClipBytes(entry, currentBeat.beatKey);
      const parsed = parseWav(wavBytes);
      sampleRates.add(parsed.sampleRate);
      if (!anyNonZeroSample && measurePeak(parsed.samples) > 0) {
        anyNonZeroSample = true;
      }
      referencedEntries.push({ beat: currentBeat, beatKey: currentBeat.beatKey, wavBytes, parsed });
    }
  }

  const emitSilentResult = async (): Promise<MasteredAudioResult> => {
    const wavBytes = createSilenceWavPcm16(expectedFrames, sampleRate, 2);
    const durationSec = normalizeZero(expectedFrames / sampleRate);
    const durationDriftMs = normalizeZero((durationSec - targetDurationSec) * 1000);
    if (resolvedOutputPath !== undefined) {
      await writeFileAtomic(resolvedOutputPath, wavBytes);
    }
    return {
      wavBytes,
      ...(resolvedOutputPath !== undefined ? { outputPath: resolvedOutputPath } : {}),
      sampleRate,
      channels: 2,
      frameCount: expectedFrames,
      durationSec,
      targetDurationSec,
      durationDriftMs,
      loudness: {
        inputLufs: null,
        outputLufs: null,
        outputTruePeakDbtp: null,
        outputLraLu: null,
        normalizationType: "silent",
      },
    };
  };

  if (expectedFrames === 0) {
    return emitSilentResult();
  }

  const hasVoiceCandidates = referencedEntries.length > 0 && anyNonZeroSample;
  if (music === undefined && !hasVoiceCandidates) {
    return emitSilentResult();
  }

  const tmpDir = await mkdtemp(join(tmpdir(), "f10-audio-"));
  try {
    // Prepare voice bus assembly whenever voiced clips exist.
    let assembledVoice: WavAudio | undefined;
    if (hasVoiceCandidates) {
      let uniformClips: Map<string, Uint8Array>;
      const singleRate = sampleRates.size === 1 ? sampleRates.values().next().value : undefined;
      const needsPreResample =
        sampleRates.size > 1 ||
        (singleRate !== undefined &&
          singleRate !== sampleRate &&
          ((timeline.totalFrames * singleRate) % timeline.video.fps !== 0 ||
            (timeline.totalFrames * sampleRate) % timeline.video.fps !== 0));
      if (needsPreResample) {
        uniformClips = new Map<string, Uint8Array>();
        for (let i = 0; i < referencedEntries.length; i += 1) {
          const item = referencedEntries[i];
          if (item === undefined) {
            continue;
          }
          if (item.parsed.sampleRate === sampleRate) {
            uniformClips.set(item.beatKey, item.wavBytes);
            continue;
          }
          const inPath = join(tmpDir, `clip-${i}-in.wav`);
          const outPath = join(tmpDir, `clip-${i}-resamp.wav`);
          await writeFile(inPath, item.wavBytes);
          const prefix = item.parsed.channels === 1 ? "pan=stereo|c0=c0|c1=c0," : "";
          await runFfmpeg(
            ffmpegPath,
            [
              "-y",
              "-hide_banner",
              "-nostats",
              "-f",
              "wav",
              "-i",
              inPath,
              "-af",
              `${prefix}aresample=${sampleRate}`,
              "-map_metadata",
              "-1",
              "-fflags",
              "+bitexact",
              "-ar",
              String(sampleRate),
              "-ac",
              "2",
              "-c:a",
              "pcm_f32le",
              outPath,
            ],
            rawSignal,
          );
          const resampledBuf = await readFile(outPath);
          uniformClips.set(
            item.beatKey,
            new Uint8Array(resampledBuf.buffer, resampledBuf.byteOffset, resampledBuf.byteLength),
          );
        }
      } else {
        uniformClips = new Map<string, Uint8Array>();
        for (const item of referencedEntries) {
          uniformClips.set(item.beatKey, item.wavBytes);
        }
      }

      const assembled = assembleTimelineWav(timeline, uniformClips, {
        defaultSampleRate: sampleRate,
      });
      if (measurePeak(assembled.samples) > 0) {
        assembledVoice = assembled;
      }
    }

    // Decode & slice optional background music bed before deciding whether to run combine.
    let preparedMusic:
      | { readonly samples: Float32Array; readonly activeFrames: number }
      | undefined;
    if (music !== undefined) {
      const musicDecodedPath = join(tmpDir, "music-decoded.wav");
      await runFfmpeg(
        ffmpegPath,
        [
          "-y",
          "-hide_banner",
          "-nostats",
          "-i",
          music.filePath,
          "-map",
          "0:a:0",
          "-vn",
          "-sn",
          "-dn",
          "-af",
          `aresample=${sampleRate}`,
          "-map_metadata",
          "-1",
          "-fflags",
          "+bitexact",
          "-ar",
          String(sampleRate),
          "-ac",
          "2",
          "-c:a",
          "pcm_f32le",
          musicDecodedPath,
        ],
        rawSignal,
      );
      const decodedBuf = await readFile(musicDecodedPath);
      const decodedBytes = new Uint8Array(
        decodedBuf.buffer,
        decodedBuf.byteOffset,
        decodedBuf.byteLength,
      );
      const decoded = parseWav(decodedBytes);
      if (decoded.channels !== 2 || decoded.sampleRate !== sampleRate) {
        throw new VideoError(
          "FFMPEG_FAILED",
          `ffmpeg decoded music bed into unexpected format (${decoded.sampleRate} Hz, ${decoded.channels}ch)`,
        );
      }
      if (decoded.frameCount === 0) {
        throw new VideoError(
          "FFMPEG_FAILED",
          `music file "${music.filePath}" decoded to zero audio frames`,
        );
      }

      const offsetFrames = Math.round(music.startOffsetSec * sampleRate);
      if (music.startOffsetSec >= decoded.durationSec || offsetFrames >= decoded.frameCount) {
        throw new F10Error(
          "INVALID_VALUE",
          `music startOffsetSec (${music.startOffsetSec}s) must be less than decoded track duration (${decoded.durationSec.toFixed(3)}s)`,
          { astPath: "music.startOffsetSec" },
        );
      }

      const postOffsetSamples = decoded.samples.subarray(offsetFrames * 2);
      const sourceFrames = decoded.frameCount - offsetFrames;
      const candidate = prepareMusicBedTimeline(
        postOffsetSamples,
        sourceFrames,
        expectedFrames,
        sampleRate,
        music.loop,
      );
      if (candidate.activeFrames > 0 && measurePeak(candidate.samples) > 0) {
        preparedMusic = candidate;
      }
    }

    if (assembledVoice === undefined && preparedMusic === undefined) {
      return await emitSilentResult();
    }

    let wavBytes: Uint8Array;
    let loudness: LoudnessStats;

    if (preparedMusic === undefined || music === undefined) {
      // Narration-only parity path: exact unchanged pan-before-2-pass loudnorm to PCM16 WAV.
      if (assembledVoice === undefined) {
        return await emitSilentResult();
      }
      const assembledPath = join(tmpDir, "assembled.wav");
      const masteredPath = join(tmpDir, "mastered.wav");
      await writeFile(
        assembledPath,
        encodeWavFloat32(
          assembledVoice.samples,
          assembledVoice.sampleRate,
          assembledVoice.channels,
        ),
      );
      const monoPrefix = assembledVoice.channels === 1 ? "pan=stereo|c0=c0|c1=c0," : "";
      const voiceRes = await runBusTwoPassLoudnorm({
        ffmpegPath,
        inputPath: assembledPath,
        outputPath: masteredPath,
        monoPrefix,
        sampleRate,
        expectedFrames,
        targetLufs,
        targetTruePeakDbtp,
        targetLraLu,
        outputCodec: "pcm_s16le",
        passPrefix: "",
        signal: rawSignal,
      });
      wavBytes = voiceRes.outputBytes;
      loudness = voiceRes.loudness;
    } else {
      // Bus-normalized voice + music combine path:
      // 1) Level voice bus independently to targetLufs (when voiced clips exist).
      let voiceSamples: Float32Array | undefined;
      let voiceBusLoudness: LoudnessStats | undefined;
      const voicedIntervals: SampleInterval[] = [];

      if (assembledVoice !== undefined) {
        const assembledPath = join(tmpDir, "assembled.wav");
        const voiceBusPath = join(tmpDir, "voice-bus.wav");
        await writeFile(
          assembledPath,
          encodeWavFloat32(
            assembledVoice.samples,
            assembledVoice.sampleRate,
            assembledVoice.channels,
          ),
        );
        const monoPrefix = assembledVoice.channels === 1 ? "pan=stereo|c0=c0|c1=c0," : "";
        const voiceRes = await runBusTwoPassLoudnorm({
          ffmpegPath,
          inputPath: assembledPath,
          outputPath: voiceBusPath,
          monoPrefix,
          sampleRate,
          expectedFrames,
          targetLufs,
          targetTruePeakDbtp,
          targetLraLu,
          outputCodec: "pcm_f32le",
          passPrefix: "voice ",
          signal: rawSignal,
        });
        const parsedVoiceBus = parseWav(voiceRes.outputBytes);
        if (
          parsedVoiceBus.channels !== 2 ||
          parsedVoiceBus.sampleRate !== sampleRate ||
          parsedVoiceBus.frameCount !== expectedFrames
        ) {
          throw new VideoError(
            "FFMPEG_FAILED",
            `voice bus produced unexpected frame count ${parsedVoiceBus.frameCount} (expected ${expectedFrames})`,
          );
        }
        voiceSamples = parsedVoiceBus.samples;
        voiceBusLoudness = voiceRes.loudness;

        const fps = timeline.video.fps;
        for (const item of referencedEntries) {
          if (measurePeak(item.parsed.samples) <= 0) {
            continue;
          }
          const s0 = Math.round((item.beat.startFrame / fps) * sampleRate);
          const slotEnd = Math.min(
            Math.round((item.beat.endFrame / fps) * sampleRate),
            expectedFrames,
          );
          const clipFramesAtMaster = Math.round(
            (item.parsed.frameCount / item.parsed.sampleRate) * sampleRate,
          );
          const s1 = Math.min(s0 + clipFramesAtMaster, slotEnd);
          if (s1 > s0) {
            voicedIntervals.push({ start: s0, end: s1 });
          }
        }
      }

      // 2) Level music bus independently to targetLufs before applying volumeDb / duckDb / fades.
      const musicPrepPath = join(tmpDir, "music-prep.wav");
      const musicBusPath = join(tmpDir, "music-bus.wav");
      await writeFile(musicPrepPath, encodeWavFloat32(preparedMusic.samples, sampleRate, 2));
      const musicRes = await runBusTwoPassLoudnorm({
        ffmpegPath,
        inputPath: musicPrepPath,
        outputPath: musicBusPath,
        monoPrefix: "",
        sampleRate,
        expectedFrames: preparedMusic.activeFrames,
        targetLufs,
        targetTruePeakDbtp,
        targetLraLu,
        outputCodec: "pcm_f32le",
        passPrefix: "music ",
        signal: rawSignal,
      });
      const parsedMusicBus = parseWav(musicRes.outputBytes);
      if (
        parsedMusicBus.channels !== 2 ||
        parsedMusicBus.sampleRate !== sampleRate ||
        parsedMusicBus.frameCount !== preparedMusic.activeFrames
      ) {
        throw new VideoError(
          "FFMPEG_FAILED",
          `music bus produced unexpected frame count ${parsedMusicBus.frameCount} (expected ${preparedMusic.activeFrames})`,
        );
      }

      // 3) Pure-TS gap-merged ducking, raised-cosine fades, and unclipped float32 sum.
      const mixedSamples = mixVoiceAndMusic(
        voiceSamples,
        parsedMusicBus.samples,
        preparedMusic.activeFrames,
        expectedFrames,
        sampleRate,
        music,
        voicedIntervals,
      );
      const mixFloatPath = join(tmpDir, "mix-float32.wav");
      const masteredPath = join(tmpDir, "mastered.wav");
      await writeFile(mixFloatPath, encodeWavFloat32(mixedSamples, sampleRate, 2));

      // 4) Integer-factor oversampled lookahead true-peak limiter to exact-length 16-bit stereo PCM WAV.
      const oversampleRate =
        Math.min(4, Math.max(1, Math.floor(MAX_LIMITER_OVERSAMPLE_RATE / sampleRate))) * sampleRate;
      const tpLinear = 10 ** (targetTruePeakDbtp / 20);
      const limiterFilter = `aresample=${oversampleRate},alimiter=level=false:limit=${tpLinear}:attack=5:release=50:latency=true,aresample=${sampleRate},apad,atrim=end_sample=${expectedFrames}`;
      await runFfmpeg(
        ffmpegPath,
        [
          "-y",
          "-hide_banner",
          "-nostats",
          "-f",
          "wav",
          "-i",
          mixFloatPath,
          "-af",
          limiterFilter,
          "-map_metadata",
          "-1",
          "-fflags",
          "+bitexact",
          "-ar",
          String(sampleRate),
          "-ac",
          "2",
          "-c:a",
          "pcm_s16le",
          masteredPath,
        ],
        rawSignal,
      );

      // 5) Single null loudnorm pass measuring the actual final file (`input_*` fields).
      const telemetryPass = await runFfmpeg(
        ffmpegPath,
        [
          "-hide_banner",
          "-nostats",
          "-f",
          "wav",
          "-i",
          masteredPath,
          "-af",
          `loudnorm=I=${targetLufs}:TP=${targetTruePeakDbtp}:LRA=${targetLraLu}:print_format=json`,
          "-f",
          "null",
          "-",
        ],
        rawSignal,
      );
      const finalTelemetry = parseLoudnormJsonFromStderr(telemetryPass.stderr, "final telemetry");
      const primaryBus = voiceBusLoudness ?? musicRes.loudness;

      const outBuf = await readFile(masteredPath);
      wavBytes = new Uint8Array(outBuf.buffer, outBuf.byteOffset, outBuf.byteLength);
      loudness = {
        inputLufs: primaryBus.inputLufs,
        outputLufs: finiteOrNull(finalTelemetry.inputI),
        outputTruePeakDbtp: finiteOrNull(finalTelemetry.inputTp),
        outputLraLu: finiteOrNull(finalTelemetry.inputLra),
        normalizationType: primaryBus.normalizationType,
      };
    }

    const header = parseWavHeader(wavBytes);
    if (
      header.channels !== 2 ||
      header.sampleRate !== sampleRate ||
      header.audioFormat !== "pcm" ||
      header.bitsPerSample !== 16
    ) {
      throw new VideoError(
        "FFMPEG_FAILED",
        `ffmpeg emitted unexpected mastered WAV format (${header.sampleRate} Hz, ${header.channels}ch, ${header.audioFormat}${header.bitsPerSample})`,
      );
    }
    if (header.frameCount !== expectedFrames) {
      throw new VideoError(
        "FFMPEG_FAILED",
        `ffmpeg emitted mastered WAV with ${header.frameCount} frames (expected ${expectedFrames})`,
      );
    }

    const durationSec = header.durationSec;
    const durationDriftMs = normalizeZero((durationSec - targetDurationSec) * 1000);

    if (isSignalAborted(rawSignal)) {
      throw new VideoError("VIDEO_ABORTED", "audio mastering aborted by caller", {
        cause: rawSignal?.reason,
      });
    }

    if (resolvedOutputPath !== undefined) {
      await writeFileAtomic(resolvedOutputPath, wavBytes);
    }

    return {
      wavBytes,
      ...(resolvedOutputPath !== undefined ? { outputPath: resolvedOutputPath } : {}),
      sampleRate: header.sampleRate,
      channels: 2,
      frameCount: header.frameCount,
      durationSec,
      targetDurationSec,
      durationDriftMs,
      loudness,
    };
  } finally {
    await rm(tmpDir, { recursive: true, force: true }).catch(() => undefined);
  }
}
