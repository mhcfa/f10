/**
 * High-level Node video render orchestrator (`renderVideo`) unifying pre-flight spatial/
 * audio/temporal gating, `-16 LUFS` WAV mastering in a temp workspace, bounded worker-pool WASM
 * rasterization, BT.709 H.264/AAC CFR MP4 muxing, and atomic `.mp4` + `.srt`/`.vtt` commits.
 */

import { randomUUID } from "node:crypto";
import { mkdir, mkdtemp, rename, rm, stat, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";

import { BUILT_DOCUMENT_KEYS, isBuiltDocument } from "../../built.js";
import type { DocumentInput } from "../../built.js";
import { F10Error, describeError, formatUnknownValue, isF10Error } from "../../errors.js";
import {
  CompiledDocument,
  FontSet,
  ImageAssets,
  compileSpecJson,
  hasRasterSupport,
  resolveAssetManifestEntries,
  snapshotFontSet,
  snapshotImageAssets,
} from "../../runtime.js";
import type { FontSetSnapshot } from "../../runtime.js";
import {
  assertAllowedKeys,
  getOwnProperty,
  isPlainRecord,
  keysOf,
  serializeDocumentValue,
} from "../../validate.js";
import { auditResolvedVideoTimeline } from "../../video/audit.js";
import { normalizeStoryboardSpec } from "../../video/builders.js";
import { resolveNormalizedStoryboard } from "../../video/resolver.js";
import { extractCaptionCues, formatSrt, formatVtt } from "../../video/sidecar.js";
import type {
  SidecarFormatOptions,
  StoryboardSpec,
  VIDEO_PRESETS,
  VideoAuditThresholds,
  VideoConfig,
} from "../../video/spec.js";
import { readImageFileBytes } from "../images.js";
import { initNode } from "../wasm.js";
import { masterNarrationAudio } from "./audio.js";
import type { LoudnessStats, MasteredAudioResult } from "./audio.js";
import { resolveNormalizedStoryboardAudio, validateResolveAudioOptionFields } from "./cache.js";
import type {
  ResolveStoryboardAudioOptions,
  ResolvedStoryboardAudio,
  TtsProgressEvent,
} from "./cache.js";
import type { VideoCheckResult } from "./check.js";
import {
  DEFAULT_MAX_IN_FLIGHT,
  DEFAULT_RASTER_WORKERS,
  resolveDerivedVideoConfig,
  resolveEffectiveMusicConfig,
  resolveOptionalVideoOption,
  validateThresholdsOption,
  validateVideoMusicOption,
} from "./config.js";
import type { VideoConfigOverrides, VideoMusicOption } from "./config.js";
import { VideoError, isVideoError } from "./errors.js";
import { assertMusicFileReadable } from "./music.js";
import { openFfmpegMuxSession } from "./mux.js";
import type { FfmpegMuxSession, VideoQuality } from "./mux.js";
import { renderUnitsWithPool } from "./pool.js";
import type { RasterPoolStats } from "./pool.js";
import type { TtsSynthesizeOptions, TtsSynthesizer } from "./tts.js";

export type VideoRenderProgressEvent =
  | { readonly phase: "preflight"; readonly status: "started" | "completed" }
  | {
      readonly phase: "audio";
      readonly status: "started" | "completed";
      readonly normalizationType?: LoudnessStats["normalizationType"];
    }
  | {
      readonly phase: "raster";
      readonly completedUnits: number;
      readonly totalUnits: number;
      readonly writtenFrames: number;
      readonly totalFrames: number;
    }
  | { readonly phase: "mux"; readonly status: "finalizing" | "completed" };

export interface RenderVideoOptions {
  readonly outputPath: string;
  readonly video?: VideoConfig | keyof typeof VIDEO_PRESETS;
  readonly music?: VideoMusicOption;
  readonly quality?: VideoQuality;
  readonly workers?: number;
  readonly maxInFlight?: number;
  readonly srtPath?: string;
  readonly vttPath?: string;
  readonly sidecarOptions?: SidecarFormatOptions;
  readonly ffmpegPath?: string;
  readonly fonts?: FontSet;
  readonly images?: ImageAssets;
  readonly baseDir?: string;
  readonly cacheDir?: string;
  readonly offline?: boolean;
  readonly estimate?: boolean;
  readonly concurrency?: number;
  readonly trim?: boolean;
  readonly trimPrerecorded?: boolean;
  readonly thresholds?: VideoAuditThresholds;
  readonly synthesizer?: TtsSynthesizer;
  readonly ttsOptions?: TtsSynthesizeOptions;
  readonly onProgress?: (event: TtsProgressEvent) => void;
  readonly onRenderProgress?: (event: VideoRenderProgressEvent) => void;
  readonly signal?: AbortSignal;
}

export interface RenderVideoResult {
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
  readonly checkResult: VideoCheckResult;
  readonly elapsedMs: number;
}

const RENDER_VIDEO_OPTION_KEYS = keysOf<RenderVideoOptions>({
  outputPath: true,
  video: true,
  music: true,
  quality: true,
  workers: true,
  maxInFlight: true,
  srtPath: true,
  vttPath: true,
  sidecarOptions: true,
  ffmpegPath: true,
  fonts: true,
  images: true,
  baseDir: true,
  cacheDir: true,
  offline: true,
  estimate: true,
  concurrency: true,
  trim: true,
  trimPrerecorded: true,
  thresholds: true,
  synthesizer: true,
  ttsOptions: true,
  onProgress: true,
  onRenderProgress: true,
  signal: true,
});

const SIDECAR_OPTION_KEYS = keysOf<SidecarFormatOptions>({
  maxCharsPerLine: true,
});

function getErrnoCode(err: unknown): string | undefined {
  if (typeof err === "object" && err !== null && "code" in err) {
    const code: unknown = Reflect.get(err, "code");
    return typeof code === "string" ? code : undefined;
  }
  return undefined;
}

function isRenderProgressCallback(
  value: unknown,
): value is (event: VideoRenderProgressEvent) => void {
  return typeof value === "function";
}

function validateOptionalSidecarOptions(raw: unknown): SidecarFormatOptions | undefined {
  if (raw === undefined) {
    return undefined;
  }
  if (!isPlainRecord(raw)) {
    throw new F10Error("INVALID_VALUE", "renderVideo sidecarOptions must be a plain object");
  }
  assertAllowedKeys(raw, SIDECAR_OPTION_KEYS, "SidecarFormatOptions");
  const rawMax = getOwnProperty(raw, "maxCharsPerLine");
  if (rawMax !== undefined && typeof rawMax !== "number") {
    throw new F10Error(
      "INVALID_VALUE",
      `renderVideo sidecarOptions.maxCharsPerLine must be a number (got ${formatUnknownValue(rawMax)})`,
    );
  }
  const normalized: SidecarFormatOptions = rawMax !== undefined ? { maxCharsPerLine: rawMax } : {};
  // Delegate canonical range/integer rules to formatSrt as the single source of truth.
  formatSrt([], normalized);
  return normalized;
}

async function assertNotExistingDirectory(filePath: string, label: string): Promise<void> {
  try {
    const info = await stat(filePath);
    if (info.isDirectory()) {
      throw new F10Error(
        "INVALID_VALUE",
        `renderVideo ${label} "${filePath}" is an existing directory`,
      );
    }
  } catch (err: unknown) {
    if (isF10Error(err)) {
      throw err;
    }
    if (getErrnoCode(err) !== "ENOENT") {
      throw new F10Error(
        "INVALID_VALUE",
        `unable to inspect renderVideo ${label} "${filePath}": ${describeError(err)}`,
        { cause: err },
      );
    }
  }
}

function buildRenderBlockedMessage(checkResult: VideoCheckResult): string {
  const spatialErrors = checkResult.spatialSummary.errorCount;
  const videoErrors = checkResult.videoReport.errorCount;
  const parts: string[] = [];
  if (spatialErrors > 0) {
    parts.push(`${spatialErrors} spatial ${spatialErrors === 1 ? "error" : "errors"}`);
  }
  if (videoErrors > 0) {
    parts.push(`${videoErrors} video ${videoErrors === 1 ? "error" : "errors"}`);
  }
  const summary = parts.length > 0 ? parts.join(" and ") : "pre-flight audit errors";
  return `video render blocked by ${summary}`;
}

function createCallerAbortError(signal: AbortSignal | undefined): VideoError {
  return new VideoError("WORKER_FAILED", "video render aborted by caller", {
    cause: signal?.reason,
  });
}

function isSignalAborted(signal: AbortSignal | undefined): boolean {
  return signal?.aborted === true;
}

/**
 * Internal render orchestrator accepting an untyped raw document object (used by `cli/video.ts`
 * without unsafe type assertions) alongside the public `renderVideo()` typed facade.
 *
 * @internal
 */
export async function renderVideoInput(
  documentInput: unknown,
  storyboardInput: StoryboardSpec,
  options: RenderVideoOptions,
  videoOverrides?: VideoConfigOverrides,
): Promise<RenderVideoResult> {
  const startMs = performance.now();

  if (documentInput instanceof CompiledDocument) {
    throw new F10Error(
      "INVALID_VALUE",
      "renderVideo requires a DocumentSpec or BuiltDocument (not a CompiledDocument) so worker threads can reconstruct identical documents",
    );
  }

  if (!isPlainRecord(options)) {
    throw new F10Error("INVALID_VALUE", "renderVideo options must be a plain object");
  }
  assertAllowedKeys(options, RENDER_VIDEO_OPTION_KEYS, "renderVideo options");

  const rawOutputPath = getOwnProperty(options, "outputPath");
  if (typeof rawOutputPath !== "string" || rawOutputPath.trim().length === 0) {
    throw new F10Error("INVALID_VALUE", "renderVideo outputPath must be a non-empty string");
  }

  const rawQuality = getOwnProperty(options, "quality");
  let quality: VideoQuality = "final";
  if (rawQuality !== undefined) {
    if (rawQuality !== "final" && rawQuality !== "draft") {
      throw new F10Error(
        "INVALID_VALUE",
        `renderVideo quality must be "final" or "draft" (got ${formatUnknownValue(rawQuality)})`,
      );
    }
    quality = rawQuality;
  }

  const explicitVideo = resolveOptionalVideoOption(getOwnProperty(options, "video"));

  const rawWorkers = getOwnProperty(options, "workers");
  let workers = DEFAULT_RASTER_WORKERS;
  if (rawWorkers !== undefined) {
    if (typeof rawWorkers !== "number" || !Number.isSafeInteger(rawWorkers) || rawWorkers < 1) {
      throw new F10Error(
        "INVALID_VALUE",
        `renderVideo workers must be an integer >= 1 (got ${formatUnknownValue(rawWorkers)})`,
      );
    }
    workers = rawWorkers;
  }

  const rawMaxInFlight = getOwnProperty(options, "maxInFlight");
  let maxInFlight = DEFAULT_MAX_IN_FLIGHT;
  if (rawMaxInFlight !== undefined) {
    if (
      typeof rawMaxInFlight !== "number" ||
      !Number.isSafeInteger(rawMaxInFlight) ||
      rawMaxInFlight < 1
    ) {
      throw new F10Error(
        "INVALID_VALUE",
        `renderVideo maxInFlight must be an integer >= 1 (got ${formatUnknownValue(rawMaxInFlight)})`,
      );
    }
    maxInFlight = rawMaxInFlight;
  }

  const rawSrtPath = getOwnProperty(options, "srtPath");
  if (
    rawSrtPath !== undefined &&
    (typeof rawSrtPath !== "string" || rawSrtPath.trim().length === 0)
  ) {
    throw new F10Error(
      "INVALID_VALUE",
      "renderVideo srtPath must be a non-empty string when provided",
    );
  }

  const rawVttPath = getOwnProperty(options, "vttPath");
  if (
    rawVttPath !== undefined &&
    (typeof rawVttPath !== "string" || rawVttPath.trim().length === 0)
  ) {
    throw new F10Error(
      "INVALID_VALUE",
      "renderVideo vttPath must be a non-empty string when provided",
    );
  }

  const sidecarOptions = validateOptionalSidecarOptions(getOwnProperty(options, "sidecarOptions"));

  const rawFfmpegPath = getOwnProperty(options, "ffmpegPath");
  if (
    rawFfmpegPath !== undefined &&
    (typeof rawFfmpegPath !== "string" || rawFfmpegPath.trim().length === 0)
  ) {
    throw new F10Error(
      "INVALID_VALUE",
      "renderVideo ffmpegPath must be a non-empty string when provided",
    );
  }
  const ffmpegPath = rawFfmpegPath ?? "ffmpeg";

  const rawOnRenderProgress = getOwnProperty(options, "onRenderProgress");
  if (rawOnRenderProgress !== undefined && !isRenderProgressCallback(rawOnRenderProgress)) {
    throw new F10Error("INVALID_VALUE", "renderVideo onRenderProgress must be a function");
  }
  const onRenderProgress = rawOnRenderProgress;

  const thresholds = validateThresholdsOption(getOwnProperty(options, "thresholds"));
  const musicOption = validateVideoMusicOption(getOwnProperty(options, "music"));
  const audioFields = validateResolveAudioOptionFields(options, "renderVideo");
  const baseDir = audioFields.baseDir;
  const rawOffline = audioFields.offline;

  const rawEstimate = getOwnProperty(options, "estimate");
  if (rawEstimate !== undefined && typeof rawEstimate !== "boolean") {
    throw new F10Error("INVALID_VALUE", "renderVideo estimate option must be a boolean");
  }
  if (rawOffline === true && rawEstimate === true) {
    throw new F10Error(
      "INVALID_VALUE",
      "renderVideo cannot combine offline: true and estimate: true",
    );
  }
  const estimate = rawEstimate === true;

  const rawFonts = getOwnProperty(options, "fonts");
  let fontsOpt: FontSet | undefined;
  if (rawFonts !== undefined) {
    if (!(rawFonts instanceof FontSet)) {
      throw new F10Error("INVALID_VALUE", "renderVideo fonts option must be a FontSet instance");
    }
    fontsOpt = rawFonts;
  }

  const rawImages = getOwnProperty(options, "images");
  let imagesOpt: ImageAssets | undefined;
  if (rawImages !== undefined) {
    if (!(rawImages instanceof ImageAssets)) {
      throw new F10Error(
        "INVALID_VALUE",
        "renderVideo images option must be an ImageAssets instance",
      );
    }
    imagesOpt = rawImages;
  }

  // Validate caller handles upfront so disposed handles fail fast with HANDLE_DISPOSED.
  let fontSnapshot: FontSetSnapshot | undefined;
  if (fontsOpt !== undefined) {
    fontSnapshot = snapshotFontSet(fontsOpt);
  }
  let imageEntries: readonly (readonly [string, Uint8Array])[] | undefined;
  if (imagesOpt !== undefined) {
    imageEntries = snapshotImageAssets(imagesOpt);
  }

  let spec: unknown;
  let pendingAssets: unknown;
  if (isBuiltDocument(documentInput)) {
    assertAllowedKeys(documentInput, BUILT_DOCUMENT_KEYS, "BuiltDocument");
    spec = documentInput.spec;
    const rawAssets = getOwnProperty(documentInput, "assets");
    if (rawAssets !== undefined) {
      if (!isPlainRecord(rawAssets)) {
        throw new F10Error("INVALID_VALUE", "BuiltDocument.assets must be an object");
      }
      const hasAssets = Object.entries(rawAssets).some(([, source]) => source !== undefined);
      if (hasAssets) {
        if (imagesOpt !== undefined) {
          throw new F10Error(
            "INVALID_VALUE",
            "cannot combine non-empty BuiltDocument.assets with options.images; supply image assets via only one path",
          );
        }
        pendingAssets = rawAssets;
      }
    }
  } else {
    spec = documentInput;
  }

  const effectiveBaseDir = resolve(baseDir ?? process.cwd());
  const resolvedOutputPath = resolve(effectiveBaseDir, rawOutputPath);
  const resolvedSrtPath =
    rawSrtPath !== undefined ? resolve(effectiveBaseDir, rawSrtPath) : undefined;
  const resolvedVttPath =
    rawVttPath !== undefined ? resolve(effectiveBaseDir, rawVttPath) : undefined;

  if (resolvedSrtPath !== undefined && resolvedSrtPath === resolvedOutputPath) {
    throw new F10Error(
      "INVALID_VALUE",
      `renderVideo outputPath and srtPath resolve to the same path "${resolvedOutputPath}"`,
    );
  }
  if (resolvedVttPath !== undefined && resolvedVttPath === resolvedOutputPath) {
    throw new F10Error(
      "INVALID_VALUE",
      `renderVideo outputPath and vttPath resolve to the same path "${resolvedOutputPath}"`,
    );
  }
  if (
    resolvedSrtPath !== undefined &&
    resolvedVttPath !== undefined &&
    resolvedSrtPath === resolvedVttPath
  ) {
    throw new F10Error(
      "INVALID_VALUE",
      `renderVideo srtPath and vttPath resolve to the same path "${resolvedSrtPath}"`,
    );
  }

  await assertNotExistingDirectory(resolvedOutputPath, "outputPath");
  if (resolvedSrtPath !== undefined) {
    await assertNotExistingDirectory(resolvedSrtPath, "srtPath");
  }
  if (resolvedVttPath !== undefined) {
    await assertNotExistingDirectory(resolvedVttPath, "vttPath");
  }

  const callerSignal = audioFields.signal;
  if (isSignalAborted(callerSignal)) {
    throw createCallerAbortError(callerSignal);
  }

  initNode();
  if (!hasRasterSupport()) {
    throw new F10Error(
      "RASTER_EMIT_FAILED",
      "pure-Rust rasterization support is not included in this f10 WASM build",
    );
  }

  const specJson = serializeDocumentValue(spec);
  const resolvedBuiltAssets =
    pendingAssets !== undefined
      ? resolveAssetManifestEntries(
          pendingAssets,
          (key, filePath) => readImageFileBytes(key, filePath, baseDir),
          "BuiltDocument.assets",
        )
      : undefined;

  let ownedFonts: FontSet | null = null;
  let ownedImages: ImageAssets | null = null;
  let compiled: CompiledDocument | null = null;
  let tempDir: string | undefined;
  let tempMp4Path: string | undefined;
  let tempSrtPath: string | undefined;
  let tempVttPath: string | undefined;
  let muxSession: FfmpegMuxSession | undefined;
  let mp4Committed = false;
  let srtCommitted = false;
  let vttCommitted = false;

  try {
    const activeFonts = fontsOpt ?? (ownedFonts = FontSet.withBundledLatin());
    fontSnapshot ??= snapshotFontSet(activeFonts);

    let activeImages: ImageAssets;
    if (imagesOpt !== undefined) {
      activeImages = imagesOpt;
      imageEntries ??= snapshotImageAssets(activeImages);
    } else {
      ownedImages = new ImageAssets();
      if (resolvedBuiltAssets !== undefined) {
        for (const [key, bytes] of resolvedBuiltAssets) {
          ownedImages.insert(key, bytes);
        }
      }
      activeImages = ownedImages;
      imageEntries = snapshotImageAssets(ownedImages);
    }

    compiled = compileSpecJson(specJson, activeFonts, activeImages);

    // Temporary owned FontSet/ImageAssets are no longer needed once compiled & snapshotted.
    ownedImages?.dispose();
    ownedImages = null;
    ownedFonts?.dispose();
    ownedFonts = null;

    onRenderProgress?.({ phase: "preflight", status: "started" });

    const spatialSummary = compiled.summary();
    const spatialDiagnostics = compiled.diagnostics();
    const targets = compiled.targets();

    // Normalize and statically resolve once upfront BEFORE any TTS call so malformed storyboards,
    // missing music beds, spatial errors, static storyboard errors, or invalid video config fail
    // fast with zero TTS calls.
    const normalizedStoryboard = normalizeStoryboardSpec(storyboardInput, {
      allowDuplicateBeatIds: true,
    });
    const effectiveMusic = resolveEffectiveMusicConfig(
      normalizedStoryboard.music,
      musicOption,
      effectiveBaseDir,
    );
    if (effectiveMusic !== undefined) {
      await assertMusicFileReadable(effectiveMusic.filePath);
    }
    const videoConfig = resolveDerivedVideoConfig(
      explicitVideo,
      targets,
      normalizedStoryboard,
      quality,
      videoOverrides,
    );
    const staticResolved = resolveNormalizedStoryboard(normalizedStoryboard, targets, videoConfig);
    const hasStaticErrors = staticResolved.diagnostics.some((diag) => diag.severity === "error");

    if (compiled.hasErrors() || hasStaticErrors) {
      const blockedAudit = auditResolvedVideoTimeline({
        resolved: staticResolved,
        video: videoConfig,
        estimateMissingDurations: true,
        ...(thresholds !== undefined ? { thresholds } : {}),
      });
      const blockedCues =
        blockedAudit.timeline !== undefined ? extractCaptionCues(blockedAudit.timeline) : undefined;
      const checkResult: VideoCheckResult = {
        hasErrors: true,
        spatialSummary,
        spatialDiagnostics,
        ...(blockedCues !== undefined ? { captionCues: blockedCues } : {}),
        videoReport: blockedAudit.report,
        ...(effectiveMusic !== undefined ? { musicPath: effectiveMusic.filePath } : {}),
        durationSource: "estimate",
      };
      throw new VideoError("VIDEO_RENDER_BLOCKED", buildRenderBlockedMessage(checkResult), {
        checkResult,
      });
    }

    if (isSignalAborted(callerSignal)) {
      throw createCallerAbortError(callerSignal);
    }

    const durationSource: "audio" | "estimate" = estimate ? "estimate" : "audio";
    let audio: ResolvedStoryboardAudio | undefined;

    if (!estimate) {
      const validatedTtsOptions = audioFields.hasTtsOptions ? audioFields.ttsOptions : undefined;
      const combinedAudioSignal =
        callerSignal !== undefined && validatedTtsOptions?.signal !== undefined
          ? AbortSignal.any([callerSignal, validatedTtsOptions.signal])
          : (callerSignal ?? validatedTtsOptions?.signal);

      const audioOpts: ResolveStoryboardAudioOptions = {
        ...(baseDir !== undefined ? { baseDir } : {}),
        ...(audioFields.cacheDir !== undefined ? { cacheDir: audioFields.cacheDir } : {}),
        ...(rawOffline !== undefined ? { offline: rawOffline } : {}),
        ...(audioFields.concurrency !== undefined ? { concurrency: audioFields.concurrency } : {}),
        ...(audioFields.hasTrim ? { trim: audioFields.trimEnabled } : {}),
        ...(audioFields.trimPrerecorded !== undefined
          ? { trimPrerecorded: audioFields.trimPrerecorded }
          : {}),
        ...(audioFields.synthesizer !== undefined ? { synthesizer: audioFields.synthesizer } : {}),
        ...(validatedTtsOptions !== undefined ? { ttsOptions: validatedTtsOptions } : {}),
        ...(audioFields.onProgress !== undefined ? { onProgress: audioFields.onProgress } : {}),
        ...(combinedAudioSignal !== undefined ? { signal: combinedAudioSignal } : {}),
      };

      try {
        audio = await resolveNormalizedStoryboardAudio(normalizedStoryboard, audioOpts);
      } catch (err: unknown) {
        if (isSignalAborted(callerSignal)) {
          throw createCallerAbortError(callerSignal);
        }
        throw err;
      }
    }

    const audited = auditResolvedVideoTimeline({
      resolved: staticResolved,
      video: videoConfig,
      ...(audio !== undefined
        ? { beatDurations: audio.beatDurations }
        : { estimateMissingDurations: true }),
      ...(thresholds !== undefined ? { thresholds } : {}),
    });

    const videoReport = audited.report;
    const timeline = audited.timeline;
    const cues = timeline !== undefined ? extractCaptionCues(timeline) : undefined;

    const checkResult: VideoCheckResult = {
      hasErrors: compiled.hasErrors() || videoReport.hasErrors,
      spatialSummary,
      spatialDiagnostics,
      ...(cues !== undefined ? { captionCues: cues } : {}),
      videoReport,
      ...(audio !== undefined ? { audio } : {}),
      ...(effectiveMusic !== undefined ? { musicPath: effectiveMusic.filePath } : {}),
      durationSource,
    };

    if (checkResult.hasErrors || timeline === undefined) {
      throw new VideoError("VIDEO_RENDER_BLOCKED", buildRenderBlockedMessage(checkResult), {
        checkResult,
      });
    }

    onRenderProgress?.({ phase: "preflight", status: "completed" });

    const finalCues = cues ?? [];
    const srtContent =
      resolvedSrtPath !== undefined ? formatSrt(finalCues, sidecarOptions) : undefined;
    const vttContent =
      resolvedVttPath !== undefined ? formatVtt(finalCues, sidecarOptions) : undefined;

    if (isSignalAborted(callerSignal)) {
      throw createCallerAbortError(callerSignal);
    }

    tempDir = await mkdtemp(join(tmpdir(), "f10-video-"));
    const narrationWavPath = join(tempDir, "narration.wav");

    onRenderProgress?.({ phase: "audio", status: "started" });
    let masteredAudio: MasteredAudioResult;
    try {
      masteredAudio = await masterNarrationAudio(timeline, audio?.clips ?? new Map(), {
        outputPath: narrationWavPath,
        ffmpegPath,
        ...(effectiveMusic !== undefined ? { music: effectiveMusic } : {}),
        ...(callerSignal !== undefined ? { signal: callerSignal } : {}),
      });
    } catch (err: unknown) {
      if (isSignalAborted(callerSignal)) {
        throw createCallerAbortError(callerSignal);
      }
      throw err;
    }
    onRenderProgress?.({
      phase: "audio",
      status: "completed",
      normalizationType: masteredAudio.loudness.normalizationType,
    });

    if (isSignalAborted(callerSignal)) {
      throw createCallerAbortError(callerSignal);
    }

    const outputParentDir = dirname(resolvedOutputPath);
    await mkdir(outputParentDir, { recursive: true });
    tempMp4Path = join(outputParentDir, `.f10-video-${process.pid}-${randomUUID()}.tmp.mp4`);

    const activeMuxSession = openFfmpegMuxSession({
      widthPx: videoConfig.widthPx,
      heightPx: videoConfig.heightPx,
      fps: videoConfig.fps,
      audioWavPath: narrationWavPath,
      outputMp4Path: tempMp4Path,
      quality,
      ffmpegPath,
      ...(callerSignal !== undefined ? { signal: callerSignal } : {}),
    });
    muxSession = activeMuxSession;

    const poolSignal =
      callerSignal !== undefined
        ? AbortSignal.any([callerSignal, activeMuxSession.abortSignal])
        : activeMuxSession.abortSignal;

    let completedUnits = 0;
    let writtenFrames = 0;
    let muxWriteError: unknown = undefined;

    let poolStats: RasterPoolStats;
    try {
      poolStats = await renderUnitsWithPool({
        specJson,
        bundledLatinFonts: fontSnapshot.bundledLatin,
        fontBlobs: fontSnapshot.blobs,
        imageEntries,
        widthPx: videoConfig.widthPx,
        heightPx: videoConfig.heightPx,
        renderPlan: timeline.renderPlan,
        workers,
        maxInFlight,
        compiled,
        signal: poolSignal,
        onFrame: async (_runIndex, run, rgba) => {
          try {
            await activeMuxSession.writeFrame(rgba, run.repeatCount);
          } catch (err: unknown) {
            if (muxWriteError === undefined) {
              muxWriteError = err;
            }
            throw err;
          }
          completedUnits += 1;
          writtenFrames += run.repeatCount;
          onRenderProgress?.({
            phase: "raster",
            completedUnits,
            totalUnits: timeline.renderPlan.length,
            writtenFrames,
            totalFrames: timeline.totalFrames,
          });
        },
      });
    } catch (poolErr: unknown) {
      // Root-cause precedence: caller abort > FFmpeg failure > worker-pool failure.
      if (isSignalAborted(callerSignal)) {
        await activeMuxSession.abort().catch(() => undefined);
        throw createCallerAbortError(callerSignal);
      }
      if (muxWriteError !== undefined) {
        await activeMuxSession.abort().catch(() => undefined);
        throw muxWriteError;
      }
      if (activeMuxSession.abortSignal.aborted) {
        let muxRootErr: unknown;
        try {
          await activeMuxSession.finish();
        } catch (err: unknown) {
          muxRootErr = err;
        }
        await activeMuxSession.abort().catch(() => undefined);
        if (isSignalAborted(callerSignal)) {
          throw createCallerAbortError(callerSignal);
        }
        if (muxRootErr !== undefined) {
          throw muxRootErr;
        }
        if (isVideoError(activeMuxSession.abortSignal.reason)) {
          throw activeMuxSession.abortSignal.reason;
        }
      }
      await activeMuxSession.abort().catch(() => undefined);
      throw poolErr;
    }

    onRenderProgress?.({ phase: "mux", status: "finalizing" });
    try {
      await activeMuxSession.finish();
    } catch (err: unknown) {
      if (isSignalAborted(callerSignal)) {
        throw createCallerAbortError(callerSignal);
      }
      throw err;
    }

    if (isSignalAborted(callerSignal)) {
      throw createCallerAbortError(callerSignal);
    }

    // Stage optional sidecars as sibling temp files BEFORE committing the final MP4.
    if (resolvedSrtPath !== undefined && srtContent !== undefined) {
      const srtParent = dirname(resolvedSrtPath);
      await mkdir(srtParent, { recursive: true });
      tempSrtPath = join(srtParent, `.f10-video-${process.pid}-${randomUUID()}.tmp.srt`);
      await writeFile(tempSrtPath, srtContent, "utf8");
    }
    if (resolvedVttPath !== undefined && vttContent !== undefined) {
      const vttParent = dirname(resolvedVttPath);
      await mkdir(vttParent, { recursive: true });
      tempVttPath = join(vttParent, `.f10-video-${process.pid}-${randomUUID()}.tmp.vtt`);
      await writeFile(tempVttPath, vttContent, "utf8");
    }

    await rename(tempMp4Path, resolvedOutputPath);
    mp4Committed = true;

    if (tempSrtPath !== undefined && resolvedSrtPath !== undefined) {
      await rename(tempSrtPath, resolvedSrtPath);
      srtCommitted = true;
    }
    if (tempVttPath !== undefined && resolvedVttPath !== undefined) {
      await rename(tempVttPath, resolvedVttPath);
      vttCommitted = true;
    }

    const outInfo = await stat(resolvedOutputPath);
    onRenderProgress?.({ phase: "mux", status: "completed" });

    return {
      outputPath: resolvedOutputPath,
      byteLength: outInfo.size,
      ...(resolvedSrtPath !== undefined ? { srtPath: resolvedSrtPath } : {}),
      ...(resolvedVttPath !== undefined ? { vttPath: resolvedVttPath } : {}),
      ...(effectiveMusic !== undefined ? { musicPath: effectiveMusic.filePath } : {}),
      captionCueCount: finalCues.length,
      video: {
        widthPx: videoConfig.widthPx,
        heightPx: videoConfig.heightPx,
        fps: videoConfig.fps,
      },
      quality,
      durationSec: timeline.durationSec,
      totalFrames: timeline.totalFrames,
      uniqueRenderUnits: timeline.uniqueRenderUnits,
      activeFrames: timeline.activeFrames,
      staticHoldFrames: timeline.staticHoldFrames,
      transitionFrames: timeline.transitionFrames,
      workers: poolStats.effectiveWorkers,
      maxInFlight: poolStats.maxInFlight,
      durationSource,
      loudness: masteredAudio.loudness,
      checkResult,
      elapsedMs: Math.max(0, Math.round(performance.now() - startMs)),
    };
  } finally {
    if (muxSession !== undefined && !mp4Committed) {
      await muxSession.abort().catch(() => undefined);
    }
    if (tempMp4Path !== undefined && !mp4Committed) {
      await rm(tempMp4Path, { force: true }).catch(() => undefined);
    }
    if (tempSrtPath !== undefined && !srtCommitted) {
      await rm(tempSrtPath, { force: true }).catch(() => undefined);
    }
    if (tempVttPath !== undefined && !vttCommitted) {
      await rm(tempVttPath, { force: true }).catch(() => undefined);
    }
    if (tempDir !== undefined) {
      await rm(tempDir, { recursive: true, force: true }).catch(() => undefined);
    }
    compiled?.dispose();
    ownedImages?.dispose();
    ownedFonts?.dispose();
  }
}

/**
 * Compiles slides, runs pre-flight spatial/audio/temporal checks, masters narration to
 * `-16 LUFS`, rasterizes solved CFR units across a bounded worker pool, and atomically emits a
 * portable BT.709 H.264/AAC `+faststart` `.mp4` (plus optional `.srt`/`.vtt` sidecars).
 */
export async function renderVideo(
  documentInput: DocumentInput,
  storyboardInput: StoryboardSpec,
  options: RenderVideoOptions,
): Promise<RenderVideoResult> {
  return renderVideoInput(documentInput, storyboardInput, options);
}
