/**
 * `f10 video` subcommand parser, help topics, and FFmpeg-free `f10 video check` executor.
 *
 * Imports `../video/check.js` directly (never `../video/index.js`, `../video/audio.js`, or
 * `node:child_process`) so `dist/node/bin.js` stays 100% FFmpeg-free for `video check`, while
 * leaving a direct `VideoCommand` union seam for Increment 6's `f10 video render`.
 */

import { resolve } from "node:path";
import { parseArgs } from "node:util";

import type { DocumentSummary } from "../../audit.js";
import type { Diagnostic } from "../../diagnostics.js";
import { formatUnknownValue } from "../../errors.js";
import type { CompiledDocument, FontSet } from "../../runtime.js";
import { formatVideoAuditText } from "../../video/audit.js";
import { VIDEO_PRESETS } from "../../video/spec.js";
import type { VideoAuditReport, VideoConfig } from "../../video/spec.js";
import { DEFAULT_TTS_CONCURRENCY } from "../video/cache.js";
import type { TtsProgressEvent } from "../video/cache.js";
import { checkVideo } from "../video/check.js";
import type { VideoCheckResult } from "../video/check.js";
import type { FetchLike, TtsSynthesizeOptions } from "../video/tts.js";
import {
  CliUsageError,
  extractFontSources,
  validateOptionalBaseDir,
  wrapParseArgsError,
} from "./common.js";
import type { CliFontSource } from "./common.js";
import { formatDiagnosticLine } from "./format.js";
import { loadDocumentInput, loadStoryboardInput } from "./input.js";
import type { CliInputSourceIo, LoadedDocumentInput } from "./input.js";

export type VideoCheckFormat = "text" | "json";

export interface VideoCheckCommand {
  readonly kind: "video-check";
  readonly slides: string;
  readonly storyboard: string;
  readonly format: VideoCheckFormat;
  readonly video: VideoConfig;
  readonly fontSources: readonly CliFontSource[];
  readonly bundledFonts: boolean;
  readonly baseDir?: string;
  readonly cacheDir?: string;
  readonly offline: boolean;
  readonly estimate: boolean;
  readonly concurrency: number;
}

export type VideoCommand = VideoCheckCommand;

export type VideoHelpCommand = {
  readonly kind: "help";
  readonly topic: "video" | "video-check";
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
const VIDEO_PRESET_MAP: ReadonlyMap<string, VideoConfig> = new Map(Object.entries(VIDEO_PRESETS));
const VIDEO_PRESET_NAMES = [...VIDEO_PRESET_MAP.keys()].join(", ");

export const VIDEO_HELP = `Usage:
  f10 video <subcommand> [options]

Subcommands:
  check <slides> <storyboard>  Audit slide layout, captions, audio/estimates, and CFR timeline

Options:
  -h, --help                   Show video help

Run "f10 video <subcommand> --help" for subcommand-specific options.
`;

export const VIDEO_CHECK_HELP = `Usage:
  f10 video check <slides> <storyboard> [options]

Audit a slides DocumentSpec/BuiltDocument and a StoryboardSpec (.json, "-" for stdin on
at most one input, or .js/.mjs/.cjs/.ts/.mts module) without requiring FFmpeg.

Options:
  -f, --format <text|json>    Output format (default: text)
      --preset <name>         Video canvas preset (${VIDEO_PRESET_NAMES}; default: 1080p)
      --width <px>            Override canvas width in pixels (integer)
      --height <px>           Override canvas height in pixels (integer)
      --fps <n>               Override frame rate in fps (integer)
      --cache-dir <dir>       TTS audio cache directory (resolved from cwd; default: .f10-cache/tts)
      --offline               Fail fast on any uncached TTS beat (0 network calls)
      --estimate              Estimate speech durations without synthesizing audio
      --concurrency <n>       Max concurrent cold TTS requests (default: ${DEFAULT_TTS_CONCURRENCY})
      --font <path>           Register extra font file (repeatable; resolved from cwd)
      --font-dir <dir>        Register .ttf/.otf/.ttc/.otc files in dir (repeatable; resolved from cwd)
      --no-bundled-fonts      Disable preloaded bundled Latin fonts
      --base-dir <dir>        Override base directory for slide assetFile and storyboard audio paths
  -h, --help                  Show video check help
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

function parseVideoCheckFormat(raw: string | undefined): VideoCheckFormat {
  if (raw === undefined) {
    return "text";
  }
  if (raw === "text" || raw === "json") {
    return raw;
  }
  throw new CliUsageError(`invalid --format "${raw}" (expected "text" or "json")`);
}

function parseVideoPreset(raw: string | undefined): VideoConfig {
  const name = raw ?? "1080p";
  const preset = VIDEO_PRESET_MAP.get(name);
  if (preset === undefined) {
    throw new CliUsageError(`unknown --preset "${name}" (expected one of: ${VIDEO_PRESET_NAMES})`);
  }
  return preset;
}

function runVideoCheckParseArgs(args: readonly string[]) {
  try {
    return parseArgs({
      args: [...args],
      options: {
        format: { type: "string", short: "f" },
        preset: { type: "string" },
        width: { type: "string" },
        height: { type: "string" },
        fps: { type: "string" },
        "cache-dir": { type: "string" },
        offline: { type: "boolean" },
        estimate: { type: "boolean" },
        concurrency: { type: "string" },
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

  const slides = parsed.positionals[0];
  const storyboardPath = parsed.positionals[1];
  if (slides === undefined) {
    throw new CliUsageError("video check requires <slides> and <storyboard> input paths");
  }
  if (storyboardPath === undefined) {
    throw new CliUsageError("video check requires a <storyboard> input path");
  }
  if (parsed.positionals.length > 2) {
    throw new CliUsageError(`unexpected extra positional argument "${parsed.positionals[2]}"`);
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

  const format = parseVideoCheckFormat(parsed.values.format);
  const baseVideo = parseVideoPreset(parsed.values.preset);
  const widthPx =
    parsed.values.width !== undefined
      ? parseStrictBase10SafeInt(parsed.values.width, "--width")
      : baseVideo.widthPx;
  const heightPx =
    parsed.values.height !== undefined
      ? parseStrictBase10SafeInt(parsed.values.height, "--height")
      : baseVideo.heightPx;
  const fps =
    parsed.values.fps !== undefined
      ? parseStrictBase10SafeInt(parsed.values.fps, "--fps")
      : baseVideo.fps;

  const rawCacheDir = parsed.values["cache-dir"];
  if (rawCacheDir !== undefined && rawCacheDir.trim().length === 0) {
    throw new CliUsageError("--cache-dir must not be empty");
  }

  const offline = parsed.values.offline === true;
  const estimate = parsed.values.estimate === true;
  if (offline && estimate) {
    throw new CliUsageError("cannot combine --offline and --estimate");
  }

  let concurrency = DEFAULT_TTS_CONCURRENCY;
  if (parsed.values.concurrency !== undefined) {
    const parsedConc = parseStrictBase10SafeInt(parsed.values.concurrency, "--concurrency");
    if (parsedConc < 1) {
      throw new CliUsageError(
        `invalid --concurrency "${parsed.values.concurrency}" (must be >= 1)`,
      );
    }
    concurrency = parsedConc;
  }

  const fontSources = extractFontSources(parsed.tokens);
  const bundledFonts = parsed.values["no-bundled-fonts"] !== true;
  const baseDir = validateOptionalBaseDir(parsed.values["base-dir"]);

  return {
    kind: "video-check",
    slides,
    storyboard: storyboardPath,
    format,
    video: { widthPx, heightPx, fps },
    fontSources,
    bundledFonts,
    ...(baseDir !== undefined ? { baseDir } : {}),
    ...(rawCacheDir !== undefined ? { cacheDir: rawCacheDir } : {}),
    offline,
    estimate,
    concurrency,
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
    throw new CliUsageError(`unknown video subcommand "${sub}" (expected "check")`);
  }

  const unknownSub = parsed.positionals[0];
  if (unknownSub !== undefined) {
    throw new CliUsageError(`unknown video subcommand "${unknownSub}" (expected "check")`);
  }
  throw new CliUsageError('missing video subcommand (expected "check")');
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
  const payload: VideoCheckJsonOutput = {
    hasErrors: result.hasErrors,
    durationSource: result.durationSource,
    spatial: {
      summary: result.spatialSummary,
      diagnostics: result.spatialDiagnostics,
    },
    video: result.videoReport,
    ...(result.audio !== undefined
      ? {
          audio: {
            cacheDir: result.audio.cacheDir,
            totalBeats: result.audio.stats.totalBeats,
            audioBeats: result.audio.stats.audioBeats,
            silentBeats: result.audio.stats.silentBeats,
            cacheHits: result.audio.stats.cacheHits,
            synthesized: result.audio.stats.synthesized,
            prerecorded: result.audio.stats.prerecorded,
          },
        }
      : {}),
  };
  return `${JSON.stringify(payload, null, 2)}\n`;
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
      result = await checkVideo(compiled, loadedStoryboard.storyboard, {
        video: cmd.video,
        baseDir: loadedStoryboard.baseDir,
        ...(cmd.cacheDir !== undefined ? { cacheDir: resolve(io.cwd, cmd.cacheDir) } : {}),
        offline: cmd.offline,
        estimate: cmd.estimate,
        concurrency: cmd.concurrency,
        ...(ttsOptions !== undefined ? { ttsOptions } : {}),
        onProgress,
      });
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
    default: {
      const unreachable: never = cmd.kind;
      throw new Error(`unexpected video command: ${formatUnknownValue(unreachable)}`);
    }
  }
}
