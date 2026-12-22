/**
 * High-level FFmpeg-free Node video check orchestrator (`checkVideo`) unifying Pass 1–3 spatial
 * compilation, audio/estimate duration resolution, and `auditVideoTimeline()`.
 *
 * Imports sibling modules directly (never `./index.js`, `./audio.js`, or `node:child_process`)
 * so `checkVideo()` and `f10 video check` stay 100% FFmpeg-free.
 */

import { resolve } from "node:path";

import type { DocumentSummary } from "../../audit.js";
import type { DocumentInput } from "../../built.js";
import type { Diagnostic } from "../../diagnostics.js";
import { F10Error } from "../../errors.js";
import { CompiledDocument, compileWithFileResolver } from "../../runtime.js";
import type { CompileOptions, FontSet, ImageAssets } from "../../runtime.js";
import { assertPlainOptions, getOwnProperty, keysOf } from "../../validate.js";
import { auditResolvedVideoTimeline } from "../../video/audit.js";
import { normalizeStoryboardSpec } from "../../video/builders.js";
import { resolveNormalizedStoryboard } from "../../video/resolver.js";
import { extractCaptionCues } from "../../video/sidecar.js";
import type {
  CaptionCue,
  StoryboardSpec,
  VIDEO_PRESETS,
  VideoAuditReport,
  VideoAuditThresholds,
  VideoConfig,
} from "../../video/spec.js";
import { readImageFileBytes } from "../images.js";
import { initNode } from "../wasm.js";
import { resolveNormalizedStoryboardAudio, validateResolveAudioOptionFields } from "./cache.js";
import type {
  ResolveStoryboardAudioOptions,
  ResolvedStoryboardAudio,
  TtsProgressEvent,
} from "./cache.js";
import {
  resolveDerivedVideoConfig,
  resolveEffectiveMusicConfig,
  resolveOptionalVideoOption,
  validateThresholdsOption,
  validateVideoMusicOption,
} from "./config.js";
import type { VideoConfigOverrides, VideoMusicOption } from "./config.js";
import { assertMusicFileReadable } from "./music.js";
import type { TtsSynthesizeOptions, TtsSynthesizer } from "./tts.js";

export interface CheckVideoOptions {
  readonly video?: VideoConfig | keyof typeof VIDEO_PRESETS;
  readonly music?: VideoMusicOption;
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
  readonly signal?: AbortSignal;
}

export interface VideoCheckResult {
  readonly hasErrors: boolean;
  readonly spatialSummary: DocumentSummary;
  readonly spatialDiagnostics: readonly Diagnostic[];
  readonly captionCues?: readonly CaptionCue[];
  readonly videoReport: VideoAuditReport;
  readonly audio?: ResolvedStoryboardAudio;
  readonly musicPath?: string;
  readonly durationSource: "audio" | "estimate";
}

const CHECK_VIDEO_OPTION_KEYS = keysOf<CheckVideoOptions>({
  video: true,
  music: true,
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
  signal: true,
});

/**
 * Internal check orchestrator supporting optional partial CLI video dimension overrides applied
 * after page-aspect derivation in a single compile pass.
 *
 * @internal
 */
export async function checkVideoWithOverrides(
  documentInput: DocumentInput | CompiledDocument,
  storyboardInput: StoryboardSpec,
  options?: CheckVideoOptions,
  videoOverrides?: VideoConfigOverrides,
): Promise<VideoCheckResult> {
  const validatedOpts = assertPlainOptions(options, "checkVideo options", CHECK_VIDEO_OPTION_KEYS);

  const explicitVideo = resolveOptionalVideoOption(
    validatedOpts !== undefined ? getOwnProperty(validatedOpts, "video") : undefined,
  );
  const audioFields = validateResolveAudioOptionFields(validatedOpts, "checkVideo");
  const baseDir = audioFields.baseDir;
  const rawOffline = audioFields.offline;

  const rawEstimate =
    validatedOpts !== undefined ? getOwnProperty(validatedOpts, "estimate") : undefined;
  if (rawEstimate !== undefined && typeof rawEstimate !== "boolean") {
    throw new F10Error("INVALID_VALUE", "checkVideo estimate option must be a boolean");
  }
  if (rawOffline === true && rawEstimate === true) {
    throw new F10Error(
      "INVALID_VALUE",
      "checkVideo cannot combine offline: true and estimate: true",
    );
  }

  const thresholds = validateThresholdsOption(
    validatedOpts !== undefined ? getOwnProperty(validatedOpts, "thresholds") : undefined,
  );
  const musicOption = validateVideoMusicOption(
    validatedOpts !== undefined ? getOwnProperty(validatedOpts, "music") : undefined,
  );

  const rawSignal = audioFields.signal;
  const validatedTtsOptions = audioFields.hasTtsOptions ? audioFields.ttsOptions : undefined;

  const hasFontsOpt =
    validatedOpts !== undefined &&
    Object.hasOwn(validatedOpts, "fonts") &&
    options?.fonts !== undefined;
  const hasImagesOpt =
    validatedOpts !== undefined &&
    Object.hasOwn(validatedOpts, "images") &&
    options?.images !== undefined;

  const callerOwnedCompiled = documentInput instanceof CompiledDocument;
  if (callerOwnedCompiled && (hasFontsOpt || hasImagesOpt)) {
    throw new F10Error(
      "INVALID_VALUE",
      "checkVideo cannot accept fonts or images options when documentInput is already a CompiledDocument",
    );
  }

  let compiled: CompiledDocument;
  if (callerOwnedCompiled) {
    compiled = documentInput;
  } else {
    initNode();
    let compileOpts: CompileOptions | undefined;
    if (hasFontsOpt || hasImagesOpt) {
      const stripped: { fonts?: FontSet; images?: ImageAssets } = {};
      if (hasFontsOpt && options?.fonts !== undefined) {
        stripped.fonts = options.fonts;
      }
      if (hasImagesOpt && options?.images !== undefined) {
        stripped.images = options.images;
      }
      compileOpts = stripped;
    }
    compiled = compileWithFileResolver(documentInput, compileOpts, (key, filePath) =>
      readImageFileBytes(key, filePath, baseDir),
    );
  }

  try {
    const spatialSummary = compiled.summary();
    const spatialDiagnostics = compiled.diagnostics();
    const targets = compiled.targets();

    // Normalize once upfront BEFORE audio resolution so malformed storyboards fail fast without TTS calls.
    const normalizedStoryboard = normalizeStoryboardSpec(storyboardInput, {
      allowDuplicateBeatIds: true,
    });
    const effectiveBaseDir = resolve(baseDir ?? process.cwd());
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
      "final",
      videoOverrides,
    );

    const estimate = rawEstimate === true;
    const durationSource: "audio" | "estimate" = estimate ? "estimate" : "audio";
    let audio: ResolvedStoryboardAudio | undefined;

    if (!estimate) {
      const combinedSignal =
        rawSignal !== undefined && validatedTtsOptions?.signal !== undefined
          ? AbortSignal.any([rawSignal, validatedTtsOptions.signal])
          : (rawSignal ?? validatedTtsOptions?.signal);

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
        ...(combinedSignal !== undefined ? { signal: combinedSignal } : {}),
      };

      audio = await resolveNormalizedStoryboardAudio(normalizedStoryboard, audioOpts);
    }

    const resolved = resolveNormalizedStoryboard(normalizedStoryboard, targets, videoConfig);
    const audited = auditResolvedVideoTimeline({
      resolved,
      video: videoConfig,
      ...(audio !== undefined
        ? { beatDurations: audio.beatDurations }
        : { estimateMissingDurations: true }),
      ...(thresholds !== undefined ? { thresholds } : {}),
    });

    const videoReport = audited.report;
    const captionCues =
      audited.timeline !== undefined ? extractCaptionCues(audited.timeline) : undefined;
    const hasErrors = compiled.hasErrors() || videoReport.hasErrors;

    return {
      hasErrors,
      spatialSummary,
      spatialDiagnostics,
      ...(captionCues !== undefined ? { captionCues } : {}),
      videoReport,
      ...(audio !== undefined ? { audio } : {}),
      ...(effectiveMusic !== undefined ? { musicPath: effectiveMusic.filePath } : {}),
      durationSource,
    };
  } finally {
    if (!callerOwnedCompiled) {
      compiled.dispose();
    }
  }
}

/**
 * Runs a complete FFmpeg-free spatial + audio/estimate + temporal video audit.
 *
 * Accepts either a raw `DocumentInput` (compiled via Node WASM and disposed automatically) or a
 * caller-owned `CompiledDocument` (reused without disposal; rejects `fonts`/`images` options).
 */
export async function checkVideo(
  documentInput: DocumentInput | CompiledDocument,
  storyboardInput: StoryboardSpec,
  options?: CheckVideoOptions,
): Promise<VideoCheckResult> {
  return checkVideoWithOverrides(documentInput, storyboardInput, options);
}
