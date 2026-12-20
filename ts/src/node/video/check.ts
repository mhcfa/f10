/**
 * High-level FFmpeg-free Node video check orchestrator (`checkVideo`) unifying Pass 1–3 spatial
 * compilation, unconditional hermetic `checkCaptions()`, audio/estimate duration resolution,
 * and `auditVideoTimeline()`.
 *
 * Imports sibling modules directly (never `./index.js`, `./audio.js`, or `node:child_process`)
 * so `checkVideo()` and `f10 video check` stay 100% FFmpeg-free.
 */

import type { CaptionCheckReport, DocumentSummary } from "../../audit.js";
import type { DocumentInput } from "../../built.js";
import type { Diagnostic } from "../../diagnostics.js";
import { F10Error, formatUnknownValue } from "../../errors.js";
import { CompiledDocument, compileWithFileResolver } from "../../runtime.js";
import type { CompileOptions, FontSet, ImageAssets } from "../../runtime.js";
import {
  assertObjectWithKeys,
  assertPlainOptions,
  getOwnProperty,
  keysOf,
} from "../../validate.js";
import { auditVideoTimeline, buildCaptionCheckRequest } from "../../video/audit.js";
import { VIDEO_PRESETS } from "../../video/spec.js";
import type {
  StoryboardSpec,
  VideoAuditReport,
  VideoAuditThresholds,
  VideoConfig,
} from "../../video/spec.js";
import { readImageFileBytes } from "../images.js";
import { initNode } from "../wasm.js";
import { resolveStoryboardAudio, validateResolveAudioOptionFields } from "./cache.js";
import type {
  ResolveStoryboardAudioOptions,
  ResolvedStoryboardAudio,
  TtsProgressEvent,
} from "./cache.js";
import type { TtsSynthesizeOptions, TtsSynthesizer } from "./tts.js";
import type { TrimAndLevelOptions } from "./wav.js";

export interface CheckVideoOptions {
  readonly video?: VideoConfig | keyof typeof VIDEO_PRESETS;
  readonly fonts?: FontSet;
  readonly images?: ImageAssets;
  readonly baseDir?: string;
  readonly cacheDir?: string;
  readonly offline?: boolean;
  readonly estimate?: boolean;
  readonly concurrency?: number;
  readonly trim?: boolean | TrimAndLevelOptions;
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
  readonly captionReport?: CaptionCheckReport;
  readonly videoReport: VideoAuditReport;
  readonly audio?: ResolvedStoryboardAudio;
  readonly durationSource: "audio" | "estimate";
}

const CHECK_VIDEO_OPTION_KEYS = keysOf<CheckVideoOptions>({
  video: true,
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

const VIDEO_CONFIG_KEYS = keysOf<VideoConfig>({
  widthPx: true,
  heightPx: true,
  fps: true,
});

const THRESHOLDS_KEYS = keysOf<VideoAuditThresholds>({
  maxWpm: true,
  maxCjkCharsPerMin: true,
  maxStaticHoldSec: true,
  targetDurationSec: true,
});

const VIDEO_PRESET_MAP: ReadonlyMap<string, VideoConfig> = new Map(Object.entries(VIDEO_PRESETS));

function resolveVideoOption(rawVideo: unknown): VideoConfig {
  if (rawVideo === undefined) {
    return VIDEO_PRESETS["1080p"];
  }
  if (typeof rawVideo === "string") {
    const preset = VIDEO_PRESET_MAP.get(rawVideo);
    if (preset === undefined) {
      const valid = [...VIDEO_PRESET_MAP.keys()].join(", ");
      throw new F10Error(
        "INVALID_VALUE",
        `unknown video preset "${rawVideo}" (expected one of: ${valid})`,
      );
    }
    return preset;
  }
  assertObjectWithKeys(rawVideo, VIDEO_CONFIG_KEYS, "VideoConfig", "video");
  const widthPx = getOwnProperty(rawVideo, "widthPx");
  const heightPx = getOwnProperty(rawVideo, "heightPx");
  const fps = getOwnProperty(rawVideo, "fps");
  if (typeof widthPx !== "number") {
    throw new F10Error(
      "INVALID_VALUE",
      `video.widthPx must be a number (got ${formatUnknownValue(widthPx)})`,
    );
  }
  if (typeof heightPx !== "number") {
    throw new F10Error(
      "INVALID_VALUE",
      `video.heightPx must be a number (got ${formatUnknownValue(heightPx)})`,
    );
  }
  if (typeof fps !== "number") {
    throw new F10Error(
      "INVALID_VALUE",
      `video.fps must be a number (got ${formatUnknownValue(fps)})`,
    );
  }
  return { widthPx, heightPx, fps };
}

function validateThresholdsOption(raw: unknown): VideoAuditThresholds | undefined {
  if (raw === undefined) {
    return undefined;
  }
  assertObjectWithKeys(raw, THRESHOLDS_KEYS, "VideoAuditThresholds", "thresholds");
  const parsePositive = (key: string): number | undefined => {
    const val = getOwnProperty(raw, key);
    if (val === undefined) {
      return undefined;
    }
    if (typeof val !== "number" || !Number.isFinite(val) || val <= 0) {
      throw new F10Error(
        "INVALID_VALUE",
        `thresholds.${key} must be a finite number > 0 (got ${formatUnknownValue(val)})`,
      );
    }
    return val;
  };
  const maxWpm = parsePositive("maxWpm");
  const maxCjkCharsPerMin = parsePositive("maxCjkCharsPerMin");
  const maxStaticHoldSec = parsePositive("maxStaticHoldSec");
  const targetDurationSec = parsePositive("targetDurationSec");
  return {
    ...(maxWpm !== undefined ? { maxWpm } : {}),
    ...(maxCjkCharsPerMin !== undefined ? { maxCjkCharsPerMin } : {}),
    ...(maxStaticHoldSec !== undefined ? { maxStaticHoldSec } : {}),
    ...(targetDurationSec !== undefined ? { targetDurationSec } : {}),
  };
}

/**
 * Runs a complete FFmpeg-free spatial + hermetic caption + audio/estimate + temporal video audit.
 *
 * Accepts either a raw `DocumentInput` (compiled via Node WASM and disposed automatically) or a
 * caller-owned `CompiledDocument` (reused without disposal; rejects `fonts`/`images` options).
 */
export async function checkVideo(
  documentInput: DocumentInput | CompiledDocument,
  storyboardInput: StoryboardSpec,
  options?: CheckVideoOptions,
): Promise<VideoCheckResult> {
  const validatedOpts = assertPlainOptions(options, "checkVideo options", CHECK_VIDEO_OPTION_KEYS);

  const videoConfig = resolveVideoOption(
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

    // Run unconditional hermetic caption check BEFORE audio resolution so malformed storyboards
    // or INVALID_CAPTION_OPTIONS fail fast without triggering TTS calls.
    const captionRequest = buildCaptionCheckRequest(storyboardInput, videoConfig);
    const captionReport =
      captionRequest !== undefined ? compiled.checkCaptions(captionRequest) : undefined;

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
        ...(audioFields.hasTrim
          ? {
              trim: audioFields.trimSpec.enabled ? (audioFields.trimSpec.options ?? true) : false,
            }
          : {}),
        ...(audioFields.trimPrerecorded !== undefined
          ? { trimPrerecorded: audioFields.trimPrerecorded }
          : {}),
        ...(audioFields.synthesizer !== undefined ? { synthesizer: audioFields.synthesizer } : {}),
        ...(validatedTtsOptions !== undefined ? { ttsOptions: validatedTtsOptions } : {}),
        ...(audioFields.onProgress !== undefined ? { onProgress: audioFields.onProgress } : {}),
        ...(combinedSignal !== undefined ? { signal: combinedSignal } : {}),
      };

      audio = await resolveStoryboardAudio(storyboardInput, audioOpts);
    }

    const videoReport = auditVideoTimeline({
      storyboard: storyboardInput,
      targets,
      video: videoConfig,
      ...(audio !== undefined
        ? { beatDurations: audio.beatDurations }
        : { estimateMissingDurations: true }),
      ...(captionReport !== undefined ? { captionReport } : {}),
      ...(thresholds !== undefined ? { thresholds } : {}),
    });

    const hasErrors = compiled.hasErrors() || videoReport.hasErrors;

    return {
      hasErrors,
      spatialSummary,
      spatialDiagnostics,
      ...(captionReport !== undefined ? { captionReport } : {}),
      videoReport,
      ...(audio !== undefined ? { audio } : {}),
      durationSource,
    };
  } finally {
    if (!callerOwnedCompiled) {
      compiled.dispose();
    }
  }
}
