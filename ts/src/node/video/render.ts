/**
 * High-level Node video render orchestrator (`renderVideo`) unifying pre-flight spatial/
 * audio/temporal gating, `-16 LUFS` WAV mastering in a temp workspace, bounded worker-pool WASM
 * rasterization, BT.709 H.264/AAC CFR MP4 muxing, and atomic `.mp4` + `.srt`/`.vtt` commits.
 */

import { randomUUID } from "node:crypto";
import { mkdir, mkdtemp, rename, rm, stat, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";

import type { DocumentInput } from "../../built.js";
import { F10Error, describeError, formatUnknownValue, isF10Error } from "../../errors.js";
import {
  CompiledDocument,
  FontSet,
  ImageAssets,
  assertLiveFontSet,
  assertLiveImageAssets,
  compileSpecJson,
  extractBuiltDocumentInput,
  hasRasterSupport,
  resolveAssetManifestEntries,
  resolveFontSourceEntries,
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
import { resolveNormalizedStoryboard } from "../../video/resolver/index.js";
import { formatSrt, formatVtt, validateSidecarOptions } from "../../video/sidecar.js";
import type { SidecarFormatOptions, StoryboardSpec, VideoConfig } from "../../video/spec.js";
import { createNodeFontSourceResolver } from "../fonts.js";
import { readImageFileBytes } from "../images.js";
import { initNode } from "../wasm.js";
import { masterNarrationAudio } from "./audio.js";
import type { MasteredAudioResult } from "./audio.js";
import { resolveNormalizedStoryboardBeatAudio } from "./beat-audio.js";
import type { CheckVideoOptions } from "./check.js";
import {
  DEFAULT_MAX_IN_FLIGHT,
  DEFAULT_RASTER_WORKERS,
  materializeMusicConfig,
  resolveDerivedVideoConfig,
} from "./config.js";
import { VideoError, getErrnoCode, isSignalAborted, isVideoError } from "./errors.js";
import { assertMusicFileReadable } from "./music.js";
import { openFfmpegMuxSession } from "./mux.js";
import type { FfmpegMuxSession } from "./mux.js";
import { renderUnitsWithPool } from "./pool.js";
import type { RasterPoolStats } from "./pool.js";
import { assembleVideoCheckResult, validateSharedCheckRenderOptions } from "./preflight.js";
import type {
  AbortSignalLike,
  LoudnessStats,
  ResolvedStoryboardAudio,
  VideoCheckResult,
  VideoQuality,
} from "./types.js";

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

export interface RenderVideoOptions extends CheckVideoOptions {
  readonly outputPath: string;
  readonly quality?: VideoQuality;
  readonly workers?: number;
  readonly maxInFlight?: number;
  readonly srtPath?: string;
  readonly vttPath?: string;
  readonly sidecarOptions?: SidecarFormatOptions;
  readonly ffmpegPath?: string;
  readonly onRenderProgress?: (event: VideoRenderProgressEvent) => void;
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
  readonly loudness: LoudnessStats;
  readonly checkResult: VideoCheckResult;
  readonly elapsedMs: number;
}

const RENDER_VIDEO_OPTION_KEYS = keysOf<RenderVideoOptions>({
  outputPath: true,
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
  thresholds: true,
  onRenderProgress: true,
  signal: true,
});

function isRenderProgressCallback(
  value: unknown,
): value is (event: VideoRenderProgressEvent) => void {
  return typeof value === "function";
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

function createCallerAbortError(signal: AbortSignalLike | undefined): VideoError {
  return new VideoError("VIDEO_ABORTED", "video render aborted by caller", {
    cause: signal?.reason,
  });
}

function linkAbortSignals(
  a: AbortSignalLike,
  b: AbortSignalLike,
): { readonly signal: AbortSignalLike; readonly dispose: () => void } {
  const controller = new AbortController();
  if (a.aborted) {
    controller.abort(a.reason);
    return { signal: controller.signal, dispose: () => undefined };
  }
  if (b.aborted) {
    controller.abort(b.reason);
    return { signal: controller.signal, dispose: () => undefined };
  }

  const detach = (): void => {
    a.removeEventListener("abort", onA);
    b.removeEventListener("abort", onB);
  };
  const onA = (): void => {
    detach();
    controller.abort(a.reason);
  };
  const onB = (): void => {
    detach();
    controller.abort(b.reason);
  };
  a.addEventListener("abort", onA, { once: true });
  b.addEventListener("abort", onB, { once: true });

  return {
    signal: controller.signal,
    dispose: detach,
  };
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

  const rawSidecarOptions = getOwnProperty(options, "sidecarOptions");
  const sidecarOptions: SidecarFormatOptions | undefined =
    rawSidecarOptions !== undefined
      ? { maxCharsPerLine: validateSidecarOptions(rawSidecarOptions) }
      : undefined;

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

  const {
    baseDir,
    thresholds,
    signal: callerSignal,
  } = validateSharedCheckRenderOptions(options, "renderVideo");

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
  if (fontsOpt !== undefined) {
    assertLiveFontSet(fontsOpt);
  }
  if (imagesOpt !== undefined) {
    assertLiveImageAssets(imagesOpt);
  }

  const extracted = extractBuiltDocumentInput(documentInput, {
    hasFontsOption: fontsOpt !== undefined,
    hasImagesOption: imagesOpt !== undefined,
  });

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

  const specJson = serializeDocumentValue(extracted.spec);
  const resolvedBuiltFonts =
    extracted.fonts !== undefined
      ? resolveFontSourceEntries(
          extracted.fonts,
          createNodeFontSourceResolver(baseDir),
          "BuiltDocument.fonts",
        )
      : undefined;
  const resolvedBuiltAssets =
    extracted.assets !== undefined
      ? resolveAssetManifestEntries(
          extracted.assets,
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
    const useBundledLatin = extracted.bundledLatin ?? true;
    let activeFonts: FontSet;
    if (fontsOpt !== undefined) {
      activeFonts = fontsOpt;
    } else {
      ownedFonts = useBundledLatin ? FontSet.withBundledLatin() : new FontSet();
      if (resolvedBuiltFonts !== undefined) {
        for (const bytes of resolvedBuiltFonts) {
          ownedFonts.register(bytes);
        }
      }
      activeFonts = ownedFonts;
    }

    let activeImages: ImageAssets;
    if (imagesOpt !== undefined) {
      activeImages = imagesOpt;
    } else {
      ownedImages = new ImageAssets();
      if (resolvedBuiltAssets !== undefined) {
        for (const [key, bytes] of resolvedBuiltAssets) {
          ownedImages.insert(key, bytes);
        }
      }
      activeImages = ownedImages;
    }

    compiled = compileSpecJson(specJson, activeFonts, activeImages);

    // Snapshot BuiltDocument buffers directly in JS into tight standalone Uint8Array copies
    // synchronously after compile (before onRenderProgress and async audio I/O) so caller
    // mutations/detachments cannot race with worker spawn and workerData structured cloning never
    // copies oversized subarray or slab-pooled Buffer backing stores.
    const fontSnapshot: FontSetSnapshot =
      fontsOpt !== undefined
        ? snapshotFontSet(activeFonts)
        : {
            bundledLatin: useBundledLatin,
            blobs:
              resolvedBuiltFonts !== undefined
                ? resolvedBuiltFonts.map((blob) => new Uint8Array(blob))
                : [],
          };
    const imageEntries: readonly (readonly [string, Uint8Array])[] =
      imagesOpt !== undefined
        ? snapshotImageAssets(activeImages)
        : resolvedBuiltAssets !== undefined
          ? resolvedBuiltAssets.map(([key, bytes]): readonly [string, Uint8Array] => [
              key,
              new Uint8Array(bytes),
            ])
          : [];

    // Temporary owned FontSet/ImageAssets are no longer needed once compiled.
    ownedImages?.dispose();
    ownedImages = null;
    ownedFonts?.dispose();
    ownedFonts = null;

    onRenderProgress?.({ phase: "preflight", status: "started" });

    const spatialSummary = compiled.summary();
    const spatialDiagnostics = compiled.diagnostics();
    const targets = compiled.targets();

    // Normalize and statically resolve once upfront BEFORE any external audio I/O so spatial
    // errors, static storyboard errors, or invalid video config short-circuit symmetrically
    // without touching storyboard.music or beat.audioFile files on disk.
    const normalizedStoryboard = normalizeStoryboardSpec(storyboardInput, {
      allowDuplicateBeatIds: true,
    });
    const videoConfig = resolveDerivedVideoConfig(targets, normalizedStoryboard, quality);
    const staticResolved = resolveNormalizedStoryboard(normalizedStoryboard, targets, videoConfig);
    const hasStaticErrors = staticResolved.diagnostics.some((diag) => diag.severity === "error");

    if (compiled.hasErrors() || hasStaticErrors) {
      const blockedAudit = auditResolvedVideoTimeline({
        resolved: staticResolved,
        video: videoConfig,
        missingDurationPolicy: "blocked-preflight",
        ...(thresholds !== undefined ? { thresholds } : {}),
      });
      const checkResult = assembleVideoCheckResult({
        spatialHasErrors: compiled.hasErrors(),
        spatialSummary,
        spatialDiagnostics,
        audited: blockedAudit,
      });
      throw new VideoError("VIDEO_RENDER_BLOCKED", buildRenderBlockedMessage(checkResult), {
        checkResult,
      });
    }

    if (isSignalAborted(callerSignal)) {
      throw createCallerAbortError(callerSignal);
    }

    const effectiveMusic = materializeMusicConfig(normalizedStoryboard.music, effectiveBaseDir);
    if (effectiveMusic !== undefined) {
      await assertMusicFileReadable(effectiveMusic.filePath, callerSignal);
    }
    if (isSignalAborted(callerSignal)) {
      throw createCallerAbortError(callerSignal);
    }

    let audio: ResolvedStoryboardAudio;
    try {
      audio = await resolveNormalizedStoryboardBeatAudio(normalizedStoryboard, {
        baseDir: effectiveBaseDir,
        ...(callerSignal !== undefined ? { signal: callerSignal } : {}),
      });
    } catch (err: unknown) {
      if (isSignalAborted(callerSignal)) {
        throw createCallerAbortError(callerSignal);
      }
      throw err;
    }

    const audited = auditResolvedVideoTimeline({
      resolved: staticResolved,
      video: videoConfig,
      beatDurations: audio.beatDurations,
      missingDurationPolicy: "strict",
      ...(thresholds !== undefined ? { thresholds } : {}),
    });

    const timeline = audited.timeline;
    const checkResult = assembleVideoCheckResult({
      spatialHasErrors: compiled.hasErrors(),
      spatialSummary,
      spatialDiagnostics,
      audited,
      audio,
      ...(effectiveMusic !== undefined ? { musicPath: effectiveMusic.filePath } : {}),
    });

    if (checkResult.hasErrors || timeline === undefined) {
      throw new VideoError("VIDEO_RENDER_BLOCKED", buildRenderBlockedMessage(checkResult), {
        checkResult,
      });
    }

    onRenderProgress?.({ phase: "preflight", status: "completed" });

    const finalCues = checkResult.captionCues ?? [];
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
      masteredAudio = await masterNarrationAudio(timeline, audio.clips, {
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

    const linkedPoolSignal =
      callerSignal !== undefined
        ? linkAbortSignals(callerSignal, activeMuxSession.abortSignal)
        : undefined;
    const poolSignal = linkedPoolSignal?.signal ?? activeMuxSession.abortSignal;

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
    } finally {
      linkedPoolSignal?.dispose();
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
