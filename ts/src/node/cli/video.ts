/**
 * `f10 video` subcommand parser, help topics, FFmpeg-free `f10 video check` executor, and
 * lazy-loaded `f10 video render` executor.
 *
 * Statically imports only `../video/check.js` and `../video/errors.js` (never `../video/index.js`,
 * `../video/audio.js`, `../video/mux.js`, `../video/pool.js`, `../video/worker.js`,
 * `node:child_process`, or `node:worker_threads`), loading `../video/render.js` dynamically inside
 * `runVideoRender()` so `dist/node/bin.js` stays 100% FFmpeg-free and worker-free on
 * `f10 video check`.
 */

import { basename, normalize, resolve } from "node:path";
import { parseArgs } from "node:util";

import type { DocumentSummary } from "../../audit.js";
import type { Diagnostic } from "../../diagnostics.js";
import { formatUnknownValue } from "../../errors.js";
import type { CompiledDocument, FontSet, ImageAssets } from "../../runtime.js";
import { formatVideoAuditText } from "../../video/audit.js";
import type { VideoAuditReport } from "../../video/spec.js";
import { hydrateRawAssetManifest } from "../images.js";
import type { TtsProgressEvent } from "../video/cache.js";
import { checkVideo } from "../video/check.js";
import type { VideoCheckResult } from "../video/check.js";
import { isVideoError } from "../video/errors.js";
import type { VideoQuality } from "../video/mux.js";
import type { RenderVideoResult, VideoRenderProgressEvent } from "../video/render.js";
import type { FetchLike, TtsSynthesizeOptions } from "../video/tts.js";
import { CliUsageError, wrapParseArgsError } from "./common.js";
import { formatDiagnosticLine, formatError } from "./format.js";
import { loadDocumentInput, loadStoryboardInput } from "./input.js";
import type { CliInputSourceIo, LoadedDocumentInput } from "./input.js";

export type VideoCheckFormat = "text" | "json";

export interface VideoCheckCommand {
  readonly kind: "video-check";
  readonly slides: string;
  readonly storyboard: string;
  readonly format: VideoCheckFormat;
  readonly fontPaths: readonly string[];
  readonly offline: boolean;
  readonly estimate: boolean;
}

export interface VideoRenderCommand {
  readonly kind: "video-render";
  readonly slides: string;
  readonly storyboard: string;
  readonly output: string;
  readonly quality: VideoQuality;
  readonly srt?: string;
  readonly vtt?: string;
  readonly fontPaths: readonly string[];
  readonly offline: boolean;
  readonly estimate: boolean;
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

export interface VideoCliIo extends CliInputSourceIo {
  readonly writeStdout: (text: string) => void | Promise<void>;
  readonly writeStderr: (text: string) => void | Promise<void>;
  readonly stderrIsTty?: boolean;
  readonly env?: Readonly<Record<string, string | undefined>>;
  readonly fetch?: FetchLike;
  readonly signal?: AbortSignal;
}

export interface PreparedCliDocument {
  readonly isBuilt: boolean;
  readonly document: unknown;
  readonly spec: unknown;
  readonly assets: object | undefined;
  readonly fonts: FontSet;
}

export interface VideoCliRuntimeHelpers {
  readonly prepareCliDocument: (
    loaded: LoadedDocumentInput,
    cliFontPaths: readonly string[],
    cwd: string,
  ) => PreparedCliDocument;
  readonly compilePreparedDocument: (
    prepared: PreparedCliDocument,
    baseDir: string,
  ) => CompiledDocument;
}

const RASTER_PROGRESS_THROTTLE_TTY_MS = 200;
const RASTER_PROGRESS_THROTTLE_NON_TTY_MS = 2000;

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
  -f, --format <text|json>  Output format (default: text)
      --estimate            Estimate speech durations without synthesizing audio
      --offline             Fail fast on any uncached TTS beat (0 network calls)
      --font <path>         Register extra font file or directory (repeatable; resolved from cwd)
  -h, --help                Show video check help

Environment:
  F10_TTS_CACHE_DIR         TTS audio cache directory (default: <storyboardDir>/.f10-cache/tts)
`;

export const VIDEO_RENDER_HELP = `Usage:
  f10 video render <slides> <storyboard> -o <path> [options]

Render a slides DocumentSpec/BuiltDocument and StoryboardSpec (.json, "-" for stdin on
at most one input, or .js/.mjs/.cjs/.ts/.mts module) into a portable BT.709 H.264/AAC CFR MP4.

Options:
  -o, --output <path>  Output .mp4 file path (required; "-" stdout unsupported)
      --draft          Fast preview render (short edge <= 720px, <= 15fps, ultrafast crf 23)
      --estimate       Estimate durations with exact-length silent stereo AAC track
      --offline        Fail fast on any uncached TTS beat (0 network calls)
      --srt <path>     Write atomic SubRip (.srt) caption sidecar
      --vtt <path>     Write atomic WebVTT (.vtt) caption sidecar
      --font <path>    Register extra font file or directory (repeatable; resolved from cwd)
  -h, --help           Show video render help

Environment:
  F10_FFMPEG_PATH      FFmpeg binary name or path (default: "ffmpeg")
  F10_TTS_CACHE_DIR    TTS audio cache directory (default: <storyboardDir>/.f10-cache/tts)
`;

function parseVideoCheckFormat(raw: string | undefined): VideoCheckFormat {
  if (raw === undefined) {
    return "text";
  }
  if (raw === "text" || raw === "json") {
    return raw;
  }
  throw new CliUsageError(`invalid --format "${raw}" (expected "text" or "json")`);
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
      args: [...args],
      options: {
        format: { type: "string", short: "f" },
        offline: { type: "boolean" },
        estimate: { type: "boolean" },
        font: { type: "string", multiple: true },
        help: { type: "boolean", short: "h" },
      },
      allowPositionals: true,
      strict: true,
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

  const offline = parsed.values.offline === true;
  const estimate = parsed.values.estimate === true;
  if (offline && estimate) {
    throw new CliUsageError("cannot combine --offline and --estimate");
  }

  const fontPaths = parsed.values.font ?? [];

  return {
    kind: "video-check",
    slides,
    storyboard: storyboardPath,
    format,
    fontPaths,
    offline,
    estimate,
  };
}

function runVideoRenderParseArgs(args: readonly string[]) {
  try {
    return parseArgs({
      args: [...args],
      options: {
        output: { type: "string", short: "o" },
        draft: { type: "boolean" },
        srt: { type: "string" },
        vtt: { type: "string" },
        offline: { type: "boolean" },
        estimate: { type: "boolean" },
        font: { type: "string", multiple: true },
        help: { type: "boolean", short: "h" },
      },
      allowPositionals: true,
      strict: true,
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

  const quality: VideoQuality = parsed.values.draft === true ? "draft" : "final";
  const offline = parsed.values.offline === true;
  const estimate = parsed.values.estimate === true;
  if (offline && estimate) {
    throw new CliUsageError("cannot combine --offline and --estimate");
  }

  const fontPaths = parsed.values.font ?? [];

  return {
    kind: "video-render",
    slides,
    storyboard: storyboardPath,
    output: rawOutput,
    quality,
    ...(rawSrt !== undefined ? { srt: rawSrt } : {}),
    ...(rawVtt !== undefined ? { vtt: rawVtt } : {}),
    fontPaths,
    offline,
    estimate,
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

function resolveCliFfmpegPath(io: VideoCliIo): string {
  const env = io.env ?? process.env;
  const envFfmpeg = env.F10_FFMPEG_PATH?.trim();
  const raw = envFfmpeg !== undefined && envFfmpeg.length > 0 ? envFfmpeg : "ffmpeg";
  if (raw.includes("/") || raw.includes("\\")) {
    return resolve(io.cwd, raw);
  }
  return raw;
}

function resolveCliCacheDir(io: VideoCliIo): string | undefined {
  const env = io.env ?? process.env;
  const envCacheDir = env.F10_TTS_CACHE_DIR?.trim();
  if (envCacheDir === undefined || envCacheDir.length === 0) {
    return undefined;
  }
  return resolve(io.cwd, envCacheDir);
}

async function runVideoCheck(
  cmd: VideoCheckCommand,
  io: VideoCliIo,
  helpers: VideoCliRuntimeHelpers,
): Promise<number> {
  const loadedSlides = await loadDocumentInput(cmd.slides, io);
  const loadedStoryboard = await loadStoryboardInput(cmd.storyboard, io);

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

  const cacheDir = resolveCliCacheDir(io);

  let result: VideoCheckResult;
  const prepared = helpers.prepareCliDocument(loadedSlides, cmd.fontPaths, io.cwd);
  try {
    const compiled = helpers.compilePreparedDocument(prepared, loadedSlides.baseDir);
    try {
      result = await checkVideo(compiled, loadedStoryboard.storyboard, {
        baseDir: loadedStoryboard.baseDir,
        ...(cacheDir !== undefined ? { cacheDir } : {}),
        offline: cmd.offline,
        estimate: cmd.estimate,
        ...(ttsOptions !== undefined ? { ttsOptions } : {}),
        ...(io.signal !== undefined ? { signal: io.signal } : {}),
        onProgress,
      });
    } finally {
      await progressQueue;
      compiled.dispose();
    }
  } finally {
    prepared.fonts.dispose();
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

  const loadedSlides = await loadDocumentInput(cmd.slides, io);
  const loadedStoryboard = await loadStoryboardInput(cmd.storyboard, io);

  const ttsOptions: TtsSynthesizeOptions | undefined =
    io.env !== undefined || io.fetch !== undefined
      ? {
          ...(io.env !== undefined ? { env: io.env } : {}),
          ...(io.fetch !== undefined ? { fetch: io.fetch } : {}),
        }
      : undefined;

  const rasterThrottleMs =
    io.stderrIsTty === true ? RASTER_PROGRESS_THROTTLE_TTY_MS : RASTER_PROGRESS_THROTTLE_NON_TTY_MS;

  let progressQueue: Promise<void> = Promise.resolve();
  let lastRasterLogMs = -Infinity;

  const enqueueStderr = (line: string): void => {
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
        if (isEdge || now - lastRasterLogMs >= rasterThrottleMs) {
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

  const ffmpegPath = resolveCliFfmpegPath(io);
  const cacheDir = resolveCliCacheDir(io);

  const { renderVideoInput } = await import("../video/render.js");

  let result: RenderVideoResult;
  const prepared = helpers.prepareCliDocument(loadedSlides, cmd.fontPaths, io.cwd);
  let hydratedImages: ImageAssets | undefined;

  try {
    if (prepared.assets !== undefined) {
      hydratedImages = hydrateRawAssetManifest(
        prepared.assets,
        loadedSlides.baseDir,
        "BuiltDocument.assets",
      );
    }

    const renderInput: unknown = prepared.isBuilt ? { spec: prepared.spec } : prepared.spec;
    try {
      result = await renderVideoInput(renderInput, loadedStoryboard.storyboard, {
        outputPath,
        quality: cmd.quality,
        ...(srtPath !== undefined ? { srtPath } : {}),
        ...(vttPath !== undefined ? { vttPath } : {}),
        ffmpegPath,
        fonts: prepared.fonts,
        ...(hydratedImages !== undefined ? { images: hydratedImages } : {}),
        baseDir: loadedStoryboard.baseDir,
        ...(cacheDir !== undefined ? { cacheDir } : {}),
        offline: cmd.offline,
        estimate: cmd.estimate,
        ...(ttsOptions !== undefined ? { ttsOptions } : {}),
        ...(io.signal !== undefined ? { signal: io.signal } : {}),
        onProgress,
        onRenderProgress,
      });
    } catch (err: unknown) {
      await progressQueue;
      if (
        isVideoError(err) &&
        err.code === "VIDEO_RENDER_BLOCKED" &&
        err.checkResult !== undefined
      ) {
        await io.writeStderr(`${formatError(err)}${formatVideoCheckText(err.checkResult)}`);
        return 1;
      }
      throw err;
    } finally {
      await progressQueue;
    }
  } finally {
    hydratedImages?.dispose();
    prepared.fonts.dispose();
  }

  await io.writeStdout(formatVideoRenderText(result));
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
