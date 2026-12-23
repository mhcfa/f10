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
import { CompiledDocument, FontSet, ImageAssets, compileWithFileResolver } from "../../runtime.js";
import type { CompileOptions } from "../../runtime.js";
import { assertPlainOptions, getOwnProperty, keysOf } from "../../validate.js";
import { auditResolvedVideoTimeline } from "../../video/audit.js";
import { normalizeStoryboardSpec } from "../../video/builders.js";
import { resolveNormalizedStoryboard } from "../../video/resolver/index.js";
import type {
  CaptionCue,
  StoryboardSpec,
  VideoAuditReport,
  VideoAuditThresholds,
} from "../../video/spec.js";
import { createNodeFontSourceResolver } from "../fonts.js";
import { readImageFileBytes } from "../images.js";
import { initNode } from "../wasm.js";
import { resolveNormalizedStoryboardAudio } from "./cache.js";
import type { ResolvedStoryboardAudio, TtsProgressEvent } from "./cache.js";
import { materializeMusicConfig, resolveDerivedVideoConfig } from "./config.js";
import { VideoError, isSignalAborted } from "./errors.js";
import { assertMusicFileReadable } from "./music.js";
import {
  assembleVideoCheckResult,
  buildAudioResolveOptions,
  validateSharedCheckRenderOptions,
} from "./preflight.js";
import type { TtsSynthesizeOptions, TtsSynthesizer } from "./tts.js";

export interface CheckVideoOptions {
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
 * Runs a complete FFmpeg-free spatial + audio/estimate + temporal video audit.
 *
 * Accepts either a raw `DocumentInput` (compiled via Node WASM with `BuiltDocument` assets/fonts
 * hydration and disposed automatically) or a caller-owned `CompiledDocument` (reused without
 * disposal; rejects `fonts`/`images` options).
 */
export async function checkVideo(
  documentInput: DocumentInput | CompiledDocument,
  storyboardInput: StoryboardSpec,
  options?: CheckVideoOptions,
): Promise<VideoCheckResult> {
  const validatedOpts = assertPlainOptions(options, "checkVideo options", CHECK_VIDEO_OPTION_KEYS);

  const { audioFields, estimate, thresholds } = validateSharedCheckRenderOptions(
    validatedOpts,
    "checkVideo",
  );
  const baseDir = audioFields.baseDir;
  const rawSignal = audioFields.signal;

  const rawFonts = validatedOpts !== undefined ? getOwnProperty(validatedOpts, "fonts") : undefined;
  if (rawFonts !== undefined && !(rawFonts instanceof FontSet)) {
    throw new F10Error("INVALID_VALUE", "checkVideo options.fonts must be a FontSet instance");
  }
  const rawImages =
    validatedOpts !== undefined ? getOwnProperty(validatedOpts, "images") : undefined;
  if (rawImages !== undefined && !(rawImages instanceof ImageAssets)) {
    throw new F10Error(
      "INVALID_VALUE",
      "checkVideo options.images must be an ImageAssets instance",
    );
  }

  const callerOwnedCompiled = documentInput instanceof CompiledDocument;
  if (callerOwnedCompiled && (rawFonts !== undefined || rawImages !== undefined)) {
    throw new F10Error(
      "INVALID_VALUE",
      "checkVideo cannot accept fonts or images options when documentInput is already a CompiledDocument",
    );
  }

  if (isSignalAborted(rawSignal)) {
    throw new VideoError("TTS_REQUEST_FAILED", "video check aborted by caller", {
      cause: rawSignal?.reason,
    });
  }

  let compiled: CompiledDocument;
  if (callerOwnedCompiled) {
    compiled = documentInput;
  } else {
    initNode();
    let compileOpts: CompileOptions | undefined;
    if (rawFonts !== undefined || rawImages !== undefined) {
      const stripped: { fonts?: FontSet; images?: ImageAssets } = {};
      if (rawFonts !== undefined) {
        stripped.fonts = rawFonts;
      }
      if (rawImages !== undefined) {
        stripped.images = rawImages;
      }
      compileOpts = stripped;
    }
    compiled = compileWithFileResolver(
      documentInput,
      compileOpts,
      (key, filePath) => readImageFileBytes(key, filePath, baseDir),
      createNodeFontSourceResolver(baseDir),
    );
  }

  try {
    const spatialSummary = compiled.summary();
    const spatialDiagnostics = compiled.diagnostics();
    const targets = compiled.targets();

    // Normalize and statically resolve once upfront BEFORE any TTS call so malformed storyboards,
    // missing music beds, spatial errors, static storyboard errors, or invalid video config fail
    // fast with zero TTS calls (matching renderVideo's pre-TTS gate).
    const normalizedStoryboard = normalizeStoryboardSpec(storyboardInput, {
      allowDuplicateBeatIds: true,
    });
    const effectiveBaseDir = resolve(baseDir ?? process.cwd());
    const effectiveMusic = materializeMusicConfig(normalizedStoryboard.music, effectiveBaseDir);
    if (effectiveMusic !== undefined) {
      await assertMusicFileReadable(effectiveMusic.filePath);
    }
    if (isSignalAborted(rawSignal)) {
      throw new VideoError("TTS_REQUEST_FAILED", "video check aborted by caller", {
        cause: rawSignal?.reason,
      });
    }
    const videoConfig = resolveDerivedVideoConfig(targets, normalizedStoryboard, "final");
    const resolved = resolveNormalizedStoryboard(normalizedStoryboard, targets, videoConfig);
    const hasStaticErrors = resolved.diagnostics.some((diag) => diag.severity === "error");

    const blockedBeforeAudio = !estimate && (compiled.hasErrors() || hasStaticErrors);
    const skipAudio = estimate || blockedBeforeAudio;
    const durationSource: "audio" | "estimate" = skipAudio ? "estimate" : "audio";
    let audio: ResolvedStoryboardAudio | undefined;

    if (!skipAudio) {
      const audioOpts = buildAudioResolveOptions(audioFields, rawSignal);
      audio = await resolveNormalizedStoryboardAudio(normalizedStoryboard, audioOpts);
    }

    const audited = auditResolvedVideoTimeline({
      resolved,
      video: videoConfig,
      ...(audio !== undefined
        ? { beatDurations: audio.beatDurations, missingDurationPolicy: "strict" as const }
        : {
            missingDurationPolicy: blockedBeforeAudio
              ? ("blocked-preflight" as const)
              : ("estimate" as const),
          }),
      ...(thresholds !== undefined ? { thresholds } : {}),
    });

    return assembleVideoCheckResult({
      spatialHasErrors: compiled.hasErrors(),
      spatialSummary,
      spatialDiagnostics,
      audited,
      durationSource,
      ...(audio !== undefined ? { audio } : {}),
      ...(effectiveMusic !== undefined ? { musicPath: effectiveMusic.filePath } : {}),
    });
  } finally {
    if (!callerOwnedCompiled) {
      compiled.dispose();
    }
  }
}
