/**
 * `f10 video` subcommand parser, help topics, FFmpeg-free `f10 video check` executor, and
 * lazy-loaded `f10 video render` executor.
 *
 * Statically imports only `../video/check.js`, `../video/config.js`, `../video/cache.js`, and
 * `../video/errors.js` (never `../video/index.js`, `../video/audio.js`, `../video/mux.js`,
 * `../video/pool.js`, `../video/worker.js`, `node:child_process`, or `node:worker_threads`),
 * loading `../video/render.js` dynamically inside `runVideoRender()` so `dist/node/bin.js` stays
 * 100% FFmpeg-free and worker-free on `f10 video check`.
 */

import { basename, normalize, resolve } from "node:path";
import { parseArgs } from "node:util";

import type { DocumentSummary } from "../../audit.js";
import { BUILT_DOCUMENT_KEYS, isBuiltDocument } from "../../built.js";
import type { Diagnostic } from "../../diagnostics.js";
import { F10Error, formatUnknownValue } from "../../errors.js";
import type { CompiledDocument, FontSet, ImageAssets } from "../../runtime.js";
import { assertAllowedKeys, getOwnProperty, isPlainRecord } from "../../validate.js";
import { formatVideoAuditText } from "../../video/audit.js";
import {
  DEFAULT_MUSIC_DUCK_DB,
  DEFAULT_MUSIC_FADE_IN_SEC,
  DEFAULT_MUSIC_FADE_OUT_SEC,
  DEFAULT_MUSIC_START_OFFSET_SEC,
  DEFAULT_MUSIC_VOLUME_DB,
  MAX_MUSIC_DUCK_DB,
  MAX_MUSIC_VOLUME_DB,
  MIN_MUSIC_DUCK_DB,
  MIN_MUSIC_VOLUME_DB,
  VIDEO_PRESETS,
} from "../../video/spec.js";
import type { VideoAuditReport, VideoConfig } from "../../video/spec.js";
import { hydrateAssetManifest } from "../images.js";
import type { LoudnessStats } from "../video/audio.js";
import { DEFAULT_TTS_CONCURRENCY } from "../video/cache.js";
import type { TtsProgressEvent } from "../video/cache.js";
import { checkVideoWithOverrides } from "../video/check.js";
import type { VideoCheckResult } from "../video/check.js";
import {
  DEFAULT_MAX_IN_FLIGHT,
  DEFAULT_RASTER_WORKERS,
  deriveDraftVideoConfig,
} from "../video/config.js";
import type {
  MusicOverrideOptions,
  VideoConfigOverrides,
  VideoMusicOption,
} from "../video/config.js";
import { isVideoError } from "../video/errors.js";
import type { VideoQuality } from "../video/mux.js";
import type { RenderVideoResult, VideoRenderProgressEvent } from "../video/render.js";
import type { FetchLike, TtsSynthesizeOptions } from "../video/tts.js";
import {
  CliUsageError,
  extractFontSources,
  validateOptionalBaseDir,
  wrapParseArgsError,
} from "./common.js";
import type { CliFontSource } from "./common.js";
import { formatDiagnosticLine, formatError } from "./format.js";
import { loadDocumentInput, loadStoryboardInput } from "./input.js";
import type { CliInputSourceIo, LoadedDocumentInput } from "./input.js";

export type VideoCheckFormat = "text" | "json";

export interface VideoCheckCommand {
  readonly kind: "video-check";
  readonly slides: string;
  readonly storyboard: string;
  readonly format: VideoCheckFormat;
  readonly video?: VideoConfig;
  readonly videoOverrides?: VideoConfigOverrides;
  readonly music?: VideoMusicOption;
  readonly fontSources: readonly CliFontSource[];
  readonly bundledFonts: boolean;
  readonly baseDir?: string;
  readonly cacheDir?: string;
  readonly offline: boolean;
  readonly estimate: boolean;
  readonly concurrency: number;
  readonly warnUnreferencedTargets: boolean;
}

export interface VideoRenderCommand {
  readonly kind: "video-render";
  readonly slides: string;
  readonly storyboard: string;
  readonly output: string;
  readonly format: VideoCheckFormat;
  readonly video?: VideoConfig;
  readonly videoOverrides?: VideoConfigOverrides;
  readonly music?: VideoMusicOption;
  readonly quality: VideoQuality;
  readonly workers: number;
  readonly maxInFlight: number;
  readonly srt?: string;
  readonly vtt?: string;
  readonly ffmpeg?: string;
  readonly quiet: boolean;
  readonly fontSources: readonly CliFontSource[];
  readonly bundledFonts: boolean;
  readonly baseDir?: string;
  readonly cacheDir?: string;
  readonly offline: boolean;
  readonly estimate: boolean;
  readonly concurrency: number;
  readonly warnUnreferencedTargets: boolean;
}

export type VideoCommand = VideoCheckCommand | VideoRenderCommand;

export type VideoHelpCommand = {
  readonly kind: "help";
  readonly topic: "video" | "video-check" | "video-render";
};

export interface VideoCheckAudioSummary {
  readonly cacheDir: string;
  readonly totalBeats: number;
  readonly audioBeats: number;
  readonly silentBeats: number;
  readonly cacheHits: number;
  readonly synthesized: number;
  readonly prerecorded: number;
}

export interface VideoCheckJsonOutput {
  readonly hasErrors: boolean;
  readonly durationSource: "audio" | "estimate";
  readonly spatial: {
    readonly summary: DocumentSummary;
    readonly diagnostics: readonly Diagnostic[];
  };
  readonly video: VideoAuditReport;
  readonly audio?: VideoCheckAudioSummary;
  readonly musicPath?: string;
}

export interface VideoRenderJsonOutput {
  readonly outputPath: string;
  readonly byteLength: number;
  readonly srtPath?: string;
  readonly vttPath?: string;
  readonly musicPath?: string;
  readonly captionCueCount: number;
  readonly video: VideoConfig;
  readonly quality: VideoQuality;
  readonly durationSec: number;
  readonly totalFrames: number;
  readonly uniqueRenderUnits: number;
  readonly activeFrames: number;
  readonly staticHoldFrames: number;
  readonly transitionFrames: number;
  readonly workers: number;
  readonly maxInFlight: number;
  readonly durationSource: "audio" | "estimate";
  readonly loudness: LoudnessStats;
  readonly warningCount: number;
  readonly elapsedMs: number;
  readonly audio?: VideoCheckAudioSummary;
}

export interface VideoCliIo extends CliInputSourceIo {
  readonly writeStdout: (text: string) => void | Promise<void>;
  readonly writeStderr: (text: string) => void | Promise<void>;
  readonly env?: Readonly<Record<string, string | undefined>>;
  readonly fetch?: FetchLike;
}

export interface VideoCliRuntimeHelpers {
  readonly loadCliFonts: (
    sources: readonly CliFontSource[],
    bundledFonts: boolean,
    cwd: string,
  ) => FontSet;
  readonly compileLoadedDocument: (loaded: LoadedDocumentInput, fonts: FontSet) => CompiledDocument;
}

const SIGNED_INT_RE = /^-?[0-9]+$/;
const SIGNED_FLOAT_RE = /^[+-]?(?:\d+(?:\.\d+)?|\.\d+)$/;
const NEGATIVE_NUM_TOKEN_RE = /^-(?:\d+(?:\.\d+)?|\.\d+)$/;
const NUMERIC_MUSIC_FLAGS: ReadonlySet<string> = new Set([
  "--music-volume",
  "--music-duck",
  "--music-fade-in",
  "--music-fade-out",
  "--music-offset",
]);
const VIDEO_PRESET_MAP: ReadonlyMap<string, VideoConfig> = new Map(Object.entries(VIDEO_PRESETS));
const VIDEO_PRESET_NAMES = [...VIDEO_PRESET_MAP.keys()].join(", ");
const RASTER_PROGRESS_THROTTLE_MS = 200;

export const VIDEO_HELP = `Usage:
  f10 video <subcommand> [options]

Subcommands:
  check <slides> <storyboard>              Audit slide layout, captions, audio/estimates, and CFR timeline
  render <slides> <storyboard> -o <path>   Render BT.709 H.264/AAC CFR MP4 (and optional .srt/.vtt sidecars)

Options:
  -h, --help                               Show video help

Run "f10 video <subcommand> --help" for subcommand-specific options.
`;

export const VIDEO_CHECK_HELP = `Usage:
  f10 video check <slides> <storyboard> [options]

Audit a slides DocumentSpec/BuiltDocument and a StoryboardSpec (.json, "-" for stdin on
at most one input, or .js/.mjs/.cjs/.ts/.mts module) without requiring FFmpeg.

Options:
  -f, --format <text|json>    Output format (default: text)
      --preset <name>         Video canvas preset (${VIDEO_PRESET_NAMES}; default: page aspect ratio)
      --width <px>            Override canvas width in pixels (integer)
      --height <px>           Override canvas height in pixels (integer)
      --fps <n>               Override frame rate in fps (integer)
      --cache-dir <dir>       TTS audio cache directory (resolved from cwd; default: .f10-cache/tts)
      --offline               Fail fast on any uncached TTS beat (0 network calls)
      --estimate              Estimate speech durations without synthesizing audio
      --warn-unreferenced-targets  Emit UNREFERENCED_TARGET warnings for unused named nodes
      --concurrency <n>       Max concurrent cold TTS requests (default: ${DEFAULT_TTS_CONCURRENCY})
      --music <path>          Background music file (resolved from cwd; .wav/.mp3/.flac/.m4a)
      --no-music              Disable background music even if set in storyboard
      --music-volume <db>     Unducked bed level relative to -16 LUFS ([${MIN_MUSIC_VOLUME_DB}, ${MAX_MUSIC_VOLUME_DB}]; default: ${DEFAULT_MUSIC_VOLUME_DB})
      --music-duck <db>       Additional attenuation under narration ([${MIN_MUSIC_DUCK_DB}, ${MAX_MUSIC_DUCK_DB}]; default: ${DEFAULT_MUSIC_DUCK_DB})
      --music-fade-in <sec>   Music fade-in duration in seconds (default: ${DEFAULT_MUSIC_FADE_IN_SEC})
      --music-fade-out <sec>  Music fade-out duration in seconds (default: ${DEFAULT_MUSIC_FADE_OUT_SEC})
      --music-offset <sec>    Start offset into music file in seconds (default: ${DEFAULT_MUSIC_START_OFFSET_SEC})
      --no-music-loop         Play music once without looping to timeline length
      --font <path>           Register extra font file (repeatable; resolved from cwd)
      --font-dir <dir>        Register .ttf/.otf/.ttc/.otc files in dir (repeatable; resolved from cwd)
      --no-bundled-fonts      Disable preloaded bundled Latin fonts
      --base-dir <dir>        Override base directory for slide assetFile and storyboard audio paths
  -h, --help                  Show video check help
`;

export const VIDEO_RENDER_HELP = `Usage:
  f10 video render <slides> <storyboard> -o <path> [options]

Render a slides DocumentSpec/BuiltDocument and StoryboardSpec (.json, "-" for stdin on
at most one input, or .js/.mjs/.cjs/.ts/.mts module) into a portable BT.709 H.264/AAC CFR MP4.

Options:
  -o, --output <path>         Output .mp4 file path (required; "-" stdout unsupported)
      --preset <name>         Video canvas preset (${VIDEO_PRESET_NAMES}; default: page aspect ratio)
      --draft                 Fast preview render (short edge <= 720px, <= 15fps, ultrafast crf 23)
      --width <px>            Override canvas width in pixels (integer)
      --height <px>           Override canvas height in pixels (integer)
      --fps <n>               Override frame rate in fps (integer)
      --workers <n>           Raster worker thread count (default: ${DEFAULT_RASTER_WORKERS})
      --max-in-flight <n>     Max queued/in-flight raster units (default: ${DEFAULT_MAX_IN_FLIGHT})
      --srt <path>            Write atomic SubRip (.srt) caption sidecar
      --vtt <path>            Write atomic WebVTT (.vtt) caption sidecar
      --ffmpeg <path>         FFmpeg binary name or path (default: F10_FFMPEG_PATH or "ffmpeg")
  -f, --format <text|json>    Stdout summary format (default: text)
  -q, --quiet                 Suppress progress output on stderr
      --cache-dir <dir>       TTS audio cache directory (resolved from cwd; default: .f10-cache/tts)
      --offline               Fail fast on any uncached TTS beat (0 network calls)
      --estimate              Estimate durations with exact-length silent stereo AAC track
      --warn-unreferenced-targets  Emit UNREFERENCED_TARGET warnings for unused named nodes
      --concurrency <n>       Max concurrent cold TTS requests (default: ${DEFAULT_TTS_CONCURRENCY})
      --music <path>          Background music file (resolved from cwd; .wav/.mp3/.flac/.m4a)
      --no-music              Disable background music even if set in storyboard
      --music-volume <db>     Unducked bed level relative to -16 LUFS ([${MIN_MUSIC_VOLUME_DB}, ${MAX_MUSIC_VOLUME_DB}]; default: ${DEFAULT_MUSIC_VOLUME_DB})
      --music-duck <db>       Additional attenuation under narration ([${MIN_MUSIC_DUCK_DB}, ${MAX_MUSIC_DUCK_DB}]; default: ${DEFAULT_MUSIC_DUCK_DB})
      --music-fade-in <sec>   Music fade-in duration in seconds (default: ${DEFAULT_MUSIC_FADE_IN_SEC})
      --music-fade-out <sec>  Music fade-out duration in seconds (default: ${DEFAULT_MUSIC_FADE_OUT_SEC})
      --music-offset <sec>    Start offset into music file in seconds (default: ${DEFAULT_MUSIC_START_OFFSET_SEC})
      --no-music-loop         Play music once without looping to timeline length
      --font <path>           Register extra font file (repeatable; resolved from cwd)
      --font-dir <dir>        Register .ttf/.otf/.ttc/.otc files in dir (repeatable; resolved from cwd)
      --no-bundled-fonts      Disable preloaded bundled Latin fonts
      --base-dir <dir>        Override base directory for slide assetFile and storyboard audio paths
  -h, --help                  Show video render help
`;

function parseStrictBase10SafeInt(raw: string, flagName: string): number {
  if (!SIGNED_INT_RE.test(raw)) {
    throw new CliUsageError(`invalid ${flagName} "${raw}" (expected base-10 integer)`);
  }
  const value = Number(raw);
  if (!Number.isSafeInteger(value)) {
    throw new CliUsageError(`invalid ${flagName} "${raw}" (integer out of safe range)`);
  }
  return value === 0 ? 0 : value;
}

function parsePositiveIntFlag(raw: string | undefined, fallback: number, flagName: string): number {
  if (raw === undefined) {
    return fallback;
  }
  const parsed = parseStrictBase10SafeInt(raw, flagName);
  if (parsed < 1) {
    throw new CliUsageError(`invalid ${flagName} "${raw}" (must be >= 1)`);
  }
  return parsed;
}

function parseStrictFiniteFloat(raw: string, flagName: string): number {
  if (!SIGNED_FLOAT_RE.test(raw)) {
    throw new CliUsageError(`invalid ${flagName} "${raw}" (expected finite decimal number)`);
  }
  const value = Number(raw);
  if (!Number.isFinite(value)) {
    throw new CliUsageError(`invalid ${flagName} "${raw}" (number out of finite range)`);
  }
  return value === 0 ? 0 : value;
}

function parseFloatRangeFlag(
  raw: string | undefined,
  min: number,
  max: number,
  flagName: string,
): number | undefined {
  if (raw === undefined) {
    return undefined;
  }
  const parsed = parseStrictFiniteFloat(raw, flagName);
  if (parsed < min || parsed > max) {
    throw new CliUsageError(`invalid ${flagName} "${raw}" (must be in [${min}, ${max}])`);
  }
  return parsed;
}

function parseNonNegativeFloatFlag(raw: string | undefined, flagName: string): number | undefined {
  if (raw === undefined) {
    return undefined;
  }
  const parsed = parseStrictFiniteFloat(raw, flagName);
  if (parsed < 0) {
    throw new CliUsageError(`invalid ${flagName} "${raw}" (must be >= 0)`);
  }
  return parsed;
}

function coalesceSignedMusicFlags(args: readonly string[]): string[] {
  const out: string[] = [];
  let afterTerminator = false;
  for (let i = 0; i < args.length; i += 1) {
    const arg = args[i];
    if (arg === undefined) {
      continue;
    }
    if (afterTerminator) {
      out.push(arg);
      continue;
    }
    if (arg === "--") {
      afterTerminator = true;
      out.push(arg);
      continue;
    }
    const next = args[i + 1];
    if (NUMERIC_MUSIC_FLAGS.has(arg) && next !== undefined && NEGATIVE_NUM_TOKEN_RE.test(next)) {
      out.push(`${arg}=${next}`);
      i += 1;
      continue;
    }
    out.push(arg);
  }
  return out;
}

interface RawMusicCliFlags {
  readonly music?: string;
  readonly "no-music"?: boolean;
  readonly "music-volume"?: string;
  readonly "music-duck"?: string;
  readonly "music-fade-in"?: string;
  readonly "music-fade-out"?: string;
  readonly "music-offset"?: string;
  readonly "no-music-loop"?: boolean;
}

function buildCliMusicOption(values: RawMusicCliFlags): VideoMusicOption | undefined {
  const rawMusic = values.music;
  const noMusic = values["no-music"] === true;
  const rawVolume = values["music-volume"];
  const rawDuck = values["music-duck"];
  const rawFadeIn = values["music-fade-in"];
  const rawFadeOut = values["music-fade-out"];
  const rawOffset = values["music-offset"];
  const noLoop = values["no-music-loop"] === true;

  const hasMusicSettings =
    rawMusic !== undefined ||
    rawVolume !== undefined ||
    rawDuck !== undefined ||
    rawFadeIn !== undefined ||
    rawFadeOut !== undefined ||
    rawOffset !== undefined ||
    noLoop;

  if (noMusic) {
    if (hasMusicSettings) {
      throw new CliUsageError(
        "cannot combine --no-music with --music, --music-*, or --no-music-loop",
      );
    }
    return false;
  }

  if (!hasMusicSettings) {
    return undefined;
  }

  if (rawMusic !== undefined) {
    if (rawMusic.trim().length === 0) {
      throw new CliUsageError("--music path must not be empty");
    }
    if (rawMusic === "-") {
      throw new CliUsageError(
        '--music does not support "-" (stdin); specify a background audio file path',
      );
    }
  }

  const volumeDb = parseFloatRangeFlag(
    rawVolume,
    MIN_MUSIC_VOLUME_DB,
    MAX_MUSIC_VOLUME_DB,
    "--music-volume",
  );
  const duckDb = parseFloatRangeFlag(rawDuck, MIN_MUSIC_DUCK_DB, MAX_MUSIC_DUCK_DB, "--music-duck");
  const fadeInSec = parseNonNegativeFloatFlag(rawFadeIn, "--music-fade-in");
  const fadeOutSec = parseNonNegativeFloatFlag(rawFadeOut, "--music-fade-out");
  const startOffsetSec = parseNonNegativeFloatFlag(rawOffset, "--music-offset");

  const override: MusicOverrideOptions = {
    ...(rawMusic !== undefined ? { file: rawMusic } : {}),
    ...(volumeDb !== undefined ? { volumeDb } : {}),
    ...(duckDb !== undefined ? { duckDb } : {}),
    ...(fadeInSec !== undefined ? { fadeInSec } : {}),
    ...(fadeOutSec !== undefined ? { fadeOutSec } : {}),
    ...(startOffsetSec !== undefined ? { startOffsetSec } : {}),
    ...(noLoop ? { loop: false } : {}),
  };
  return override;
}

function resolveCliMusicOption(
  cmdMusic: VideoMusicOption | undefined,
  cwd: string,
): VideoMusicOption | undefined {
  if (cmdMusic === undefined || cmdMusic === false) {
    return cmdMusic;
  }
  if (cmdMusic.file === undefined) {
    return cmdMusic;
  }
  return {
    ...cmdMusic,
    file: resolve(cwd, cmdMusic.file),
  };
}

function parseVideoCheckFormat(raw: string | undefined): VideoCheckFormat {
  if (raw === undefined) {
    return "text";
  }
  if (raw === "text" || raw === "json") {
    return raw;
  }
  throw new CliUsageError(`invalid --format "${raw}" (expected "text" or "json")`);
}

function parseOptionalVideoPreset(raw: string | undefined): VideoConfig | undefined {
  if (raw === undefined) {
    return undefined;
  }
  const preset = VIDEO_PRESET_MAP.get(raw);
  if (preset === undefined) {
    throw new CliUsageError(`unknown --preset "${raw}" (expected one of: ${VIDEO_PRESET_NAMES})`);
  }
  return preset;
}

function buildCliVideoFields(
  presetVideo: VideoConfig | undefined,
  rawWidth: string | undefined,
  rawHeight: string | undefined,
  rawFps: string | undefined,
): { readonly video?: VideoConfig; readonly videoOverrides?: VideoConfigOverrides } {
  const widthPx =
    rawWidth !== undefined ? parseStrictBase10SafeInt(rawWidth, "--width") : undefined;
  const heightPx =
    rawHeight !== undefined ? parseStrictBase10SafeInt(rawHeight, "--height") : undefined;
  const fps = rawFps !== undefined ? parseStrictBase10SafeInt(rawFps, "--fps") : undefined;

  if (presetVideo !== undefined) {
    return {
      video: {
        widthPx: widthPx ?? presetVideo.widthPx,
        heightPx: heightPx ?? presetVideo.heightPx,
        fps: fps ?? presetVideo.fps,
      },
    };
  }
  if (widthPx !== undefined && heightPx !== undefined && fps !== undefined) {
    return { video: { widthPx, heightPx, fps } };
  }
  if (widthPx !== undefined || heightPx !== undefined || fps !== undefined) {
    return {
      videoOverrides: {
        ...(widthPx !== undefined ? { widthPx } : {}),
        ...(heightPx !== undefined ? { heightPx } : {}),
        ...(fps !== undefined ? { fps } : {}),
      },
    };
  }
  return {};
}

function validateVideoInputs(
  positionals: readonly string[],
  subcommand: "check" | "render",
): { readonly slides: string; readonly storyboard: string } {
  const slides = positionals[0];
  const storyboardPath = positionals[1];
  if (slides === undefined) {
    throw new CliUsageError(`video ${subcommand} requires <slides> and <storyboard> input paths`);
  }
  if (storyboardPath === undefined) {
    throw new CliUsageError(`video ${subcommand} requires a <storyboard> input path`);
  }
  if (positionals.length > 2) {
    throw new CliUsageError(`unexpected extra positional argument "${positionals[2]}"`);
  }
  if (slides.trim().length === 0) {
    throw new CliUsageError("<slides> path must not be empty");
  }
  if (storyboardPath.trim().length === 0) {
    throw new CliUsageError("<storyboard> path must not be empty");
  }
  if (slides === "-" && storyboardPath === "-") {
    throw new CliUsageError('cannot read both <slides> and <storyboard> from stdin ("-")');
  }
  return { slides, storyboard: storyboardPath };
}

function normalizePathForCollisionCheck(rawPath: string): string {
  return normalize(rawPath);
}

function assertDistinctCliOutputPaths(
  outputPath: string,
  srtPath: string | undefined,
  vttPath: string | undefined,
): void {
  if (srtPath !== undefined && srtPath === outputPath) {
    throw new CliUsageError("--output and --srt must not point to the same path");
  }
  if (vttPath !== undefined && vttPath === outputPath) {
    throw new CliUsageError("--output and --vtt must not point to the same path");
  }
  if (srtPath !== undefined && vttPath !== undefined && srtPath === vttPath) {
    throw new CliUsageError("--srt and --vtt must not point to the same path");
  }
}

function runVideoCheckParseArgs(args: readonly string[]) {
  try {
    return parseArgs({
      args: coalesceSignedMusicFlags(args),
      options: {
        format: { type: "string", short: "f" },
        preset: { type: "string" },
        width: { type: "string" },
        height: { type: "string" },
        fps: { type: "string" },
        "cache-dir": { type: "string" },
        offline: { type: "boolean" },
        estimate: { type: "boolean" },
        "warn-unreferenced-targets": { type: "boolean" },
        concurrency: { type: "string" },
        music: { type: "string" },
        "no-music": { type: "boolean" },
        "music-volume": { type: "string" },
        "music-duck": { type: "string" },
        "music-fade-in": { type: "string" },
        "music-fade-out": { type: "string" },
        "music-offset": { type: "string" },
        "no-music-loop": { type: "boolean" },
        font: { type: "string", multiple: true },
        "font-dir": { type: "string", multiple: true },
        "no-bundled-fonts": { type: "boolean" },
        "base-dir": { type: "string" },
        help: { type: "boolean", short: "h" },
      },
      allowPositionals: true,
      strict: true,
      tokens: true,
    });
  } catch (err: unknown) {
    return wrapParseArgsError(err);
  }
}

function parseVideoCheckArgs(args: readonly string[]): VideoCheckCommand | VideoHelpCommand {
  const parsed = runVideoCheckParseArgs(args);

  if (parsed.values.help === true) {
    return { kind: "help", topic: "video-check" };
  }

  const { slides, storyboard: storyboardPath } = validateVideoInputs(parsed.positionals, "check");

  const format = parseVideoCheckFormat(parsed.values.format);
  const presetVideo = parseOptionalVideoPreset(parsed.values.preset);
  const videoFields = buildCliVideoFields(
    presetVideo,
    parsed.values.width,
    parsed.values.height,
    parsed.values.fps,
  );

  const rawCacheDir = parsed.values["cache-dir"];
  if (rawCacheDir !== undefined && rawCacheDir.trim().length === 0) {
    throw new CliUsageError("--cache-dir must not be empty");
  }

  const offline = parsed.values.offline === true;
  const estimate = parsed.values.estimate === true;
  if (offline && estimate) {
    throw new CliUsageError("cannot combine --offline and --estimate");
  }

  const concurrency = parsePositiveIntFlag(
    parsed.values.concurrency,
    DEFAULT_TTS_CONCURRENCY,
    "--concurrency",
  );
  const fontSources = extractFontSources(parsed.tokens);
  const bundledFonts = parsed.values["no-bundled-fonts"] !== true;
  const baseDir = validateOptionalBaseDir(parsed.values["base-dir"]);
  const warnUnreferencedTargets = parsed.values["warn-unreferenced-targets"] === true;
  const music = buildCliMusicOption(parsed.values);

  return {
    kind: "video-check",
    slides,
    storyboard: storyboardPath,
    format,
    ...videoFields,
    ...(music !== undefined ? { music } : {}),
    fontSources,
    bundledFonts,
    ...(baseDir !== undefined ? { baseDir } : {}),
    ...(rawCacheDir !== undefined ? { cacheDir: rawCacheDir } : {}),
    offline,
    estimate,
    concurrency,
    warnUnreferencedTargets,
  };
}

function runVideoRenderParseArgs(args: readonly string[]) {
  try {
    return parseArgs({
      args: coalesceSignedMusicFlags(args),
      options: {
        output: { type: "string", short: "o" },
        format: { type: "string", short: "f" },
        preset: { type: "string" },
        draft: { type: "boolean" },
        width: { type: "string" },
        height: { type: "string" },
        fps: { type: "string" },
        workers: { type: "string" },
        "max-in-flight": { type: "string" },
        srt: { type: "string" },
        vtt: { type: "string" },
        ffmpeg: { type: "string" },
        quiet: { type: "boolean", short: "q" },
        "cache-dir": { type: "string" },
        offline: { type: "boolean" },
        estimate: { type: "boolean" },
        "warn-unreferenced-targets": { type: "boolean" },
        concurrency: { type: "string" },
        music: { type: "string" },
        "no-music": { type: "boolean" },
        "music-volume": { type: "string" },
        "music-duck": { type: "string" },
        "music-fade-in": { type: "string" },
        "music-fade-out": { type: "string" },
        "music-offset": { type: "string" },
        "no-music-loop": { type: "boolean" },
        font: { type: "string", multiple: true },
        "font-dir": { type: "string", multiple: true },
        "no-bundled-fonts": { type: "boolean" },
        "base-dir": { type: "string" },
        help: { type: "boolean", short: "h" },
      },
      allowPositionals: true,
      strict: true,
      tokens: true,
    });
  } catch (err: unknown) {
    return wrapParseArgsError(err);
  }
}

function parseVideoRenderArgs(args: readonly string[]): VideoRenderCommand | VideoHelpCommand {
  const parsed = runVideoRenderParseArgs(args);

  if (parsed.values.help === true) {
    return { kind: "help", topic: "video-render" };
  }

  const { slides, storyboard: storyboardPath } = validateVideoInputs(parsed.positionals, "render");

  const rawOutput = parsed.values.output;
  if (rawOutput === undefined) {
    throw new CliUsageError("video render requires -o, --output <path>");
  }
  if (rawOutput.trim().length === 0) {
    throw new CliUsageError("--output path must not be empty");
  }
  if (rawOutput === "-") {
    throw new CliUsageError(
      'video render does not support "-" (stdout) for --output; MP4 +faststart requires a seekable file path',
    );
  }

  const rawSrt = parsed.values.srt;
  if (rawSrt !== undefined) {
    if (rawSrt.trim().length === 0) {
      throw new CliUsageError("--srt path must not be empty");
    }
    if (rawSrt === "-") {
      throw new CliUsageError('--srt does not support "-" (stdout); specify a file path');
    }
  }

  const rawVtt = parsed.values.vtt;
  if (rawVtt !== undefined) {
    if (rawVtt.trim().length === 0) {
      throw new CliUsageError("--vtt path must not be empty");
    }
    if (rawVtt === "-") {
      throw new CliUsageError('--vtt does not support "-" (stdout); specify a file path');
    }
  }

  const normOut = normalizePathForCollisionCheck(rawOutput);
  const normSrt = rawSrt !== undefined ? normalizePathForCollisionCheck(rawSrt) : undefined;
  const normVtt = rawVtt !== undefined ? normalizePathForCollisionCheck(rawVtt) : undefined;
  assertDistinctCliOutputPaths(normOut, normSrt, normVtt);

  const rawFfmpeg = parsed.values.ffmpeg;
  if (rawFfmpeg !== undefined && rawFfmpeg.trim().length === 0) {
    throw new CliUsageError("--ffmpeg must not be empty");
  }

  const format = parseVideoCheckFormat(parsed.values.format);
  const quality: VideoQuality = parsed.values.draft === true ? "draft" : "final";
  const presetVideo = parseOptionalVideoPreset(parsed.values.preset);
  const baseVideo =
    presetVideo !== undefined
      ? quality === "draft"
        ? deriveDraftVideoConfig(presetVideo)
        : presetVideo
      : undefined;
  const videoFields = buildCliVideoFields(
    baseVideo,
    parsed.values.width,
    parsed.values.height,
    parsed.values.fps,
  );

  const workers = parsePositiveIntFlag(parsed.values.workers, DEFAULT_RASTER_WORKERS, "--workers");
  const maxInFlight = parsePositiveIntFlag(
    parsed.values["max-in-flight"],
    DEFAULT_MAX_IN_FLIGHT,
    "--max-in-flight",
  );

  const rawCacheDir = parsed.values["cache-dir"];
  if (rawCacheDir !== undefined && rawCacheDir.trim().length === 0) {
    throw new CliUsageError("--cache-dir must not be empty");
  }

  const offline = parsed.values.offline === true;
  const estimate = parsed.values.estimate === true;
  if (offline && estimate) {
    throw new CliUsageError("cannot combine --offline and --estimate");
  }

  const concurrency = parsePositiveIntFlag(
    parsed.values.concurrency,
    DEFAULT_TTS_CONCURRENCY,
    "--concurrency",
  );
  const quiet = parsed.values.quiet === true;
  const fontSources = extractFontSources(parsed.tokens);
  const bundledFonts = parsed.values["no-bundled-fonts"] !== true;
  const baseDir = validateOptionalBaseDir(parsed.values["base-dir"]);
  const warnUnreferencedTargets = parsed.values["warn-unreferenced-targets"] === true;
  const music = buildCliMusicOption(parsed.values);

  return {
    kind: "video-render",
    slides,
    storyboard: storyboardPath,
    output: rawOutput,
    format,
    ...videoFields,
    ...(music !== undefined ? { music } : {}),
    quality,
    workers,
    maxInFlight,
    ...(rawSrt !== undefined ? { srt: rawSrt } : {}),
    ...(rawVtt !== undefined ? { vtt: rawVtt } : {}),
    ...(rawFfmpeg !== undefined ? { ffmpeg: rawFfmpeg } : {}),
    quiet,
    fontSources,
    bundledFonts,
    ...(baseDir !== undefined ? { baseDir } : {}),
    ...(rawCacheDir !== undefined ? { cacheDir: rawCacheDir } : {}),
    offline,
    estimate,
    concurrency,
    warnUnreferencedTargets,
  };
}

function runVideoTopParseArgs(args: readonly string[]) {
  try {
    return parseArgs({
      args: [...args],
      options: {
        help: { type: "boolean", short: "h" },
      },
      allowPositionals: true,
      strict: true,
    });
  } catch (err: unknown) {
    return wrapParseArgsError(err);
  }
}

/**
 * Parses `f10 video ...` subcommand arguments into a discriminated `VideoCommand` or help command.
 */
export function parseVideoArgs(args: readonly string[]): VideoCommand | VideoHelpCommand {
  if (args.length === 0) {
    return { kind: "help", topic: "video" };
  }
  if (args[0] === "check") {
    return parseVideoCheckArgs(args.slice(1));
  }
  if (args[0] === "render") {
    return parseVideoRenderArgs(args.slice(1));
  }

  const parsed = runVideoTopParseArgs(args);
  if (parsed.values.help === true) {
    const sub = parsed.positionals[0];
    if (sub === undefined) {
      return { kind: "help", topic: "video" };
    }
    if (parsed.positionals.length > 1) {
      throw new CliUsageError(`unexpected extra argument "${parsed.positionals[1]}"`);
    }
    if (sub === "check") {
      return { kind: "help", topic: "video-check" };
    }
    if (sub === "render") {
      return { kind: "help", topic: "video-render" };
    }
    throw new CliUsageError(`unknown video subcommand "${sub}" (expected "check" or "render")`);
  }

  const unknownSub = parsed.positionals[0];
  if (unknownSub !== undefined) {
    throw new CliUsageError(
      `unknown video subcommand "${unknownSub}" (expected "check" or "render")`,
    );
  }
  throw new CliUsageError('missing video subcommand (expected "check" or "render")');
}

function buildAudioSummary(result: VideoCheckResult): VideoCheckAudioSummary | undefined {
  if (result.audio === undefined) {
    return undefined;
  }
  return {
    cacheDir: result.audio.cacheDir,
    totalBeats: result.audio.stats.totalBeats,
    audioBeats: result.audio.stats.audioBeats,
    silentBeats: result.audio.stats.silentBeats,
    cacheHits: result.audio.stats.cacheHits,
    synthesized: result.audio.stats.synthesized,
    prerecorded: result.audio.stats.prerecorded,
  };
}

export function formatVideoCheckText(result: VideoCheckResult): string {
  const videoText = formatVideoAuditText(result.videoReport);
  if (result.spatialDiagnostics.length === 0) {
    return videoText;
  }
  const spatialLines = [
    `Spatial Diagnostics (${result.spatialDiagnostics.length}):`,
    ...result.spatialDiagnostics.map(formatDiagnosticLine),
  ];
  return `${spatialLines.join("\n")}\n\n${videoText}`;
}

export function formatVideoCheckJson(result: VideoCheckResult): string {
  const audio = buildAudioSummary(result);
  const payload: VideoCheckJsonOutput = {
    hasErrors: result.hasErrors,
    durationSource: result.durationSource,
    spatial: {
      summary: result.spatialSummary,
      diagnostics: result.spatialDiagnostics,
    },
    video: result.videoReport,
    ...(audio !== undefined ? { audio } : {}),
    ...(result.musicPath !== undefined ? { musicPath: result.musicPath } : {}),
  };
  return `${JSON.stringify(payload, null, 2)}\n`;
}

export function formatVideoRenderText(result: RenderVideoResult): string {
  const warningCount =
    result.checkResult.spatialSummary.warningCount + result.checkResult.videoReport.warningCount;
  const musicSuffix =
    result.musicPath !== undefined ? ` | music=${basename(result.musicPath)}` : "";
  const lines: string[] = [
    `Rendered ${result.outputPath} (${result.byteLength} bytes, ${result.video.widthPx}x${result.video.heightPx} @ ${result.video.fps}fps, ${result.quality})`,
    `Timeline: ${result.durationSec.toFixed(2)}s | frames=${result.totalFrames} (unique=${result.uniqueRenderUnits}, active=${result.activeFrames}, staticHold=${result.staticHoldFrames}, transition=${result.transitionFrames}) | workers=${result.workers}`,
    `Audio: source=${result.durationSource} | normalization=${result.loudness.normalizationType} | warnings=${warningCount} | elapsed=${result.elapsedMs}ms${musicSuffix}`,
  ];
  if (result.srtPath !== undefined) {
    lines.push(`SRT: ${result.srtPath} (${result.captionCueCount} cues)`);
  }
  if (result.vttPath !== undefined) {
    lines.push(`VTT: ${result.vttPath} (${result.captionCueCount} cues)`);
  }
  return `${lines.join("\n")}\n`;
}

export function formatVideoRenderJson(result: RenderVideoResult): string {
  const audio = buildAudioSummary(result.checkResult);
  const warningCount =
    result.checkResult.spatialSummary.warningCount + result.checkResult.videoReport.warningCount;
  const payload: VideoRenderJsonOutput = {
    outputPath: result.outputPath,
    byteLength: result.byteLength,
    ...(result.srtPath !== undefined ? { srtPath: result.srtPath } : {}),
    ...(result.vttPath !== undefined ? { vttPath: result.vttPath } : {}),
    ...(result.musicPath !== undefined ? { musicPath: result.musicPath } : {}),
    captionCueCount: result.captionCueCount,
    video: result.video,
    quality: result.quality,
    durationSec: result.durationSec,
    totalFrames: result.totalFrames,
    uniqueRenderUnits: result.uniqueRenderUnits,
    activeFrames: result.activeFrames,
    staticHoldFrames: result.staticHoldFrames,
    transitionFrames: result.transitionFrames,
    workers: result.workers,
    maxInFlight: result.maxInFlight,
    durationSource: result.durationSource,
    loudness: result.loudness,
    warningCount,
    elapsedMs: result.elapsedMs,
    ...(audio !== undefined ? { audio } : {}),
  };
  return `${JSON.stringify(payload, null, 2)}\n`;
}

function resolveCliFfmpegPath(cmdFfmpeg: string | undefined, io: VideoCliIo): string {
  const env = io.env ?? process.env;
  const envFfmpeg = env.F10_FFMPEG_PATH?.trim();
  const raw = cmdFfmpeg ?? (envFfmpeg !== undefined && envFfmpeg.length > 0 ? envFfmpeg : "ffmpeg");
  if (raw.includes("/") || raw.includes("\\")) {
    return resolve(io.cwd, raw);
  }
  return raw;
}

async function runVideoCheck(
  cmd: VideoCheckCommand,
  io: VideoCliIo,
  helpers: VideoCliRuntimeHelpers,
): Promise<number> {
  const loadedSlides = await loadDocumentInput(cmd.slides, cmd.baseDir, io);
  const loadedStoryboard = await loadStoryboardInput(cmd.storyboard, cmd.baseDir, io);

  const ttsOptions: TtsSynthesizeOptions | undefined =
    io.env !== undefined || io.fetch !== undefined
      ? {
          ...(io.env !== undefined ? { env: io.env } : {}),
          ...(io.fetch !== undefined ? { fetch: io.fetch } : {}),
        }
      : undefined;

  let progressQueue: Promise<void> = Promise.resolve();
  const onProgress = (event: TtsProgressEvent): void => {
    if (event.status !== "synthesizing" && event.status !== "synthesized") {
      return;
    }
    const line =
      event.status === "synthesizing"
        ? `Synthesizing beat "${event.beatKey}" (${event.completed + 1}/${event.total})...\n`
        : `Synthesized beat "${event.beatKey}" (${event.completed}/${event.total}${
            event.durationSec !== undefined ? `, ${event.durationSec.toFixed(2)}s` : ""
          })\n`;
    progressQueue = progressQueue.then(() => io.writeStderr(line)).catch(() => undefined);
  };

  let result: VideoCheckResult;
  const fonts = helpers.loadCliFonts(cmd.fontSources, cmd.bundledFonts, io.cwd);
  try {
    const compiled = helpers.compileLoadedDocument(loadedSlides, fonts);
    try {
      const resolvedMusic = resolveCliMusicOption(cmd.music, io.cwd);
      result = await checkVideoWithOverrides(
        compiled,
        loadedStoryboard.storyboard,
        {
          ...(cmd.video !== undefined ? { video: cmd.video } : {}),
          ...(resolvedMusic !== undefined ? { music: resolvedMusic } : {}),
          baseDir: loadedStoryboard.baseDir,
          ...(cmd.cacheDir !== undefined ? { cacheDir: resolve(io.cwd, cmd.cacheDir) } : {}),
          offline: cmd.offline,
          estimate: cmd.estimate,
          concurrency: cmd.concurrency,
          ...(cmd.warnUnreferencedTargets ? { thresholds: { warnUnreferencedTargets: true } } : {}),
          ...(ttsOptions !== undefined ? { ttsOptions } : {}),
          onProgress,
        },
        cmd.videoOverrides,
      );
    } finally {
      await progressQueue;
      compiled.dispose();
    }
  } finally {
    fonts.dispose();
  }

  const output =
    cmd.format === "json" ? formatVideoCheckJson(result) : formatVideoCheckText(result);
  await io.writeStdout(output);
  return result.hasErrors ? 1 : 0;
}

async function runVideoRender(
  cmd: VideoRenderCommand,
  io: VideoCliIo,
  helpers: VideoCliRuntimeHelpers,
): Promise<number> {
  const outputPath = resolve(io.cwd, cmd.output);
  const srtPath = cmd.srt !== undefined ? resolve(io.cwd, cmd.srt) : undefined;
  const vttPath = cmd.vtt !== undefined ? resolve(io.cwd, cmd.vtt) : undefined;
  assertDistinctCliOutputPaths(outputPath, srtPath, vttPath);

  const loadedSlides = await loadDocumentInput(cmd.slides, cmd.baseDir, io);
  const loadedStoryboard = await loadStoryboardInput(cmd.storyboard, cmd.baseDir, io);

  const ttsOptions: TtsSynthesizeOptions | undefined =
    io.env !== undefined || io.fetch !== undefined
      ? {
          ...(io.env !== undefined ? { env: io.env } : {}),
          ...(io.fetch !== undefined ? { fetch: io.fetch } : {}),
        }
      : undefined;

  let progressQueue: Promise<void> = Promise.resolve();
  let lastRasterLogMs = -Infinity;

  const enqueueStderr = (line: string): void => {
    if (cmd.quiet) {
      return;
    }
    progressQueue = progressQueue.then(() => io.writeStderr(line)).catch(() => undefined);
  };

  const onProgress = (event: TtsProgressEvent): void => {
    if (event.status !== "synthesizing" && event.status !== "synthesized") {
      return;
    }
    const line =
      event.status === "synthesizing"
        ? `Synthesizing beat "${event.beatKey}" (${event.completed + 1}/${event.total})...\n`
        : `Synthesized beat "${event.beatKey}" (${event.completed}/${event.total}${
            event.durationSec !== undefined ? `, ${event.durationSec.toFixed(2)}s` : ""
          })\n`;
    enqueueStderr(line);
  };

  const onRenderProgress = (event: VideoRenderProgressEvent): void => {
    switch (event.phase) {
      case "preflight":
        return;
      case "audio":
        if (event.status === "completed") {
          enqueueStderr(`Mastered narration audio (${event.normalizationType ?? "unknown"})\n`);
        }
        return;
      case "raster": {
        const now = performance.now();
        const isEdge = event.completedUnits === 1 || event.completedUnits === event.totalUnits;
        if (isEdge || now - lastRasterLogMs >= RASTER_PROGRESS_THROTTLE_MS) {
          lastRasterLogMs = now;
          enqueueStderr(
            `Rendering frames: ${event.writtenFrames}/${event.totalFrames} (${event.completedUnits}/${event.totalUnits} units)\n`,
          );
        }
        return;
      }
      case "mux":
        if (event.status === "finalizing") {
          enqueueStderr("Finalizing MP4...\n");
        }
        return;
      default: {
        const unreachable: never = event;
        throw new Error(`unexpected render progress event: ${formatUnknownValue(unreachable)}`);
      }
    }
  };

  const ffmpegPath = resolveCliFfmpegPath(cmd.ffmpeg, io);
  const cacheDir = cmd.cacheDir !== undefined ? resolve(io.cwd, cmd.cacheDir) : undefined;

  const { renderVideoInput } = await import("../video/render.js");

  let result: RenderVideoResult;
  const fonts = helpers.loadCliFonts(cmd.fontSources, cmd.bundledFonts, io.cwd);
  let hydratedImages: ImageAssets | undefined;

  try {
    let docInputForRender: unknown = loadedSlides.document;
    if (isBuiltDocument(loadedSlides.document)) {
      assertAllowedKeys(loadedSlides.document, BUILT_DOCUMENT_KEYS, "BuiltDocument");
      const rawAssets = getOwnProperty(loadedSlides.document, "assets");
      if (rawAssets !== undefined) {
        if (!isPlainRecord(rawAssets)) {
          throw new F10Error("INVALID_VALUE", "BuiltDocument.assets must be an object");
        }
        const hasAssets = Object.entries(rawAssets).some(([, source]) => source !== undefined);
        if (hasAssets && loadedSlides.document.assets !== undefined) {
          hydratedImages = hydrateAssetManifest(loadedSlides.document.assets, {
            baseDir: loadedSlides.baseDir,
          });
          docInputForRender = loadedSlides.document.spec;
        }
      }
    }

    try {
      const resolvedMusic = resolveCliMusicOption(cmd.music, io.cwd);
      result = await renderVideoInput(
        docInputForRender,
        loadedStoryboard.storyboard,
        {
          outputPath,
          ...(cmd.video !== undefined ? { video: cmd.video } : {}),
          ...(resolvedMusic !== undefined ? { music: resolvedMusic } : {}),
          quality: cmd.quality,
          workers: cmd.workers,
          maxInFlight: cmd.maxInFlight,
          ...(srtPath !== undefined ? { srtPath } : {}),
          ...(vttPath !== undefined ? { vttPath } : {}),
          ffmpegPath,
          fonts,
          ...(hydratedImages !== undefined ? { images: hydratedImages } : {}),
          baseDir: loadedStoryboard.baseDir,
          ...(cacheDir !== undefined ? { cacheDir } : {}),
          offline: cmd.offline,
          estimate: cmd.estimate,
          concurrency: cmd.concurrency,
          ...(cmd.warnUnreferencedTargets ? { thresholds: { warnUnreferencedTargets: true } } : {}),
          ...(ttsOptions !== undefined ? { ttsOptions } : {}),
          onProgress,
          onRenderProgress,
        },
        cmd.videoOverrides,
      );
    } catch (err: unknown) {
      await progressQueue;
      if (
        isVideoError(err) &&
        err.code === "VIDEO_RENDER_BLOCKED" &&
        err.checkResult !== undefined
      ) {
        const blockedOutput =
          cmd.format === "json"
            ? formatVideoCheckJson(err.checkResult)
            : `${formatError(err)}${formatVideoCheckText(err.checkResult)}`;
        await io.writeStderr(blockedOutput);
        return 1;
      }
      throw err;
    } finally {
      await progressQueue;
    }
  } finally {
    hydratedImages?.dispose();
    fonts.dispose();
  }

  const output =
    cmd.format === "json" ? formatVideoRenderJson(result) : formatVideoRenderText(result);
  await io.writeStdout(output);
  return 0;
}

/**
 * Executes any parsed `f10 video <subcommand>` command, returning exit code `0` or `1`.
 */
export async function runVideoCommand(
  cmd: VideoCommand,
  io: VideoCliIo,
  helpers: VideoCliRuntimeHelpers,
): Promise<number> {
  switch (cmd.kind) {
    case "video-check":
      return await runVideoCheck(cmd, io, helpers);
    case "video-render":
      return await runVideoRender(cmd, io, helpers);
    default: {
      const unreachable: never = cmd;
      throw new Error(`unexpected video command: ${formatUnknownValue(unreachable)}`);
    }
  }
}
