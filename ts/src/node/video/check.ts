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
import { assertPlainOptions, keysOf } from "../../validate.js";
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

    // Normalize once upfront BEFORE audio resolution so malformed storyboards fail fast without TTS calls.
    const normalizedStoryboard = normalizeStoryboardSpec(storyboardInput, {
      allowDuplicateBeatIds: true,
    });
    const effectiveBaseDir = resolve(baseDir ?? process.cwd());
    const effectiveMusic = materializeMusicConfig(normalizedStoryboard.music, effectiveBaseDir);
    if (effectiveMusic !== undefined) {
      await assertMusicFileReadable(effectiveMusic.filePath);
    }
    const videoConfig = resolveDerivedVideoConfig(targets, normalizedStoryboard, "final");

    const durationSource: "audio" | "estimate" = estimate ? "estimate" : "audio";
    let audio: ResolvedStoryboardAudio | undefined;

    if (!estimate) {
      const audioOpts = buildAudioResolveOptions(audioFields, rawSignal);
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
