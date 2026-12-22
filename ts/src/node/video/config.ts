/**
 * Pure zero-I/O video render configuration defaults, draft canvas derivation, music bed option
 * resolution, and shared validators used by `check.ts`, `pool.ts`, `render.ts`, and `cli/video.ts`.
 *
 * Contains zero FFmpeg, filesystem I/O, or worker imports so `check.js` and `bin.js` remain
 * FFmpeg-free and worker-free.
 */

import { resolve } from "node:path";

import type { DocumentTargets, Size } from "../../audit.js";
import { F10Error, formatUnknownValue } from "../../errors.js";
import { assertObjectWithKeys, getOwnProperty, isPlainRecord, keysOf } from "../../validate.js";
import { normalizeMusicOverrideOptions } from "../../video/builders.js";
import {
  DEFAULT_MUSIC_DUCK_ATTACK_SEC,
  DEFAULT_MUSIC_DUCK_DB,
  DEFAULT_MUSIC_DUCK_HOLD_SEC,
  DEFAULT_MUSIC_DUCK_RELEASE_SEC,
  DEFAULT_MUSIC_FADE_IN_SEC,
  DEFAULT_MUSIC_FADE_OUT_SEC,
  DEFAULT_MUSIC_LOOP,
  DEFAULT_MUSIC_START_OFFSET_SEC,
  DEFAULT_MUSIC_VOLUME_DB,
  DEFAULT_VIDEO_MAX_CANVAS_BYTES,
  DEFAULT_VIDEO_MAX_EDGE_PX,
  DEFAULT_VIDEO_MIN_EDGE_PX,
  VIDEO_PRESETS,
} from "../../video/spec.js";
import type {
  StoryboardMusicSpec,
  StoryboardSpec,
  VideoAuditThresholds,
  VideoConfig,
} from "../../video/spec.js";
import type { VideoQuality } from "./mux.js";

export interface MusicOverrideOptions {
  readonly file?: string;
  readonly volumeDb?: number;
  readonly duckDb?: number;
  readonly fadeInSec?: number;
  readonly fadeOutSec?: number;
  readonly loop?: boolean;
  readonly startOffsetSec?: number;
  readonly duckAttackSec?: number;
  readonly duckReleaseSec?: number;
  readonly duckHoldSec?: number;
}

export type VideoMusicOption = false | MusicOverrideOptions;

/**
 * Fully materialized background music bed configuration passed to `masterNarrationAudio()`.
 *
 * @internal
 */
export interface ResolvedMusicBedConfig {
  readonly filePath: string;
  readonly volumeDb: number;
  readonly duckDb: number;
  readonly fadeInSec: number;
  readonly fadeOutSec: number;
  readonly loop: boolean;
  readonly startOffsetSec: number;
  readonly duckAttackSec: number;
  readonly duckReleaseSec: number;
  readonly duckHoldSec: number;
}

export const DEFAULT_RASTER_WORKERS = 4;
export const DEFAULT_MAX_IN_FLIGHT = 8;

const FINAL_TARGET_SHORT_EDGE_PX = 1080;
const FINAL_DEFAULT_FPS = 30;
const DRAFT_TARGET_SHORT_EDGE_PX = 720;
const DRAFT_MAX_FPS = 15;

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
  warnUnreferencedTargets: true,
});

const VIDEO_PRESET_MAP: ReadonlyMap<string, VideoConfig> = new Map(Object.entries(VIDEO_PRESETS));

function assertPositiveEvenPx(value: unknown, field: string): number {
  if (typeof value !== "number" || !Number.isSafeInteger(value) || value < 2 || value % 2 !== 0) {
    throw new F10Error(
      "INVALID_VALUE",
      `${field} must be a positive even integer >= 2 (got ${formatUnknownValue(value)})`,
    );
  }
  return value;
}

function assertPositiveSafeInt(value: unknown, field: string): number {
  if (typeof value !== "number" || !Number.isSafeInteger(value) || value < 1) {
    throw new F10Error(
      "INVALID_VALUE",
      `${field} must be a positive integer >= 1 (got ${formatUnknownValue(value)})`,
    );
  }
  return value;
}

/**
 * Derives a fast preview `VideoConfig` preserving aspect ratio with a `<= 720px` short edge
 * (rounded to nearest positive even integer) and `fps <= 15`.
 */
export function deriveDraftVideoConfig(video: VideoConfig): VideoConfig {
  assertObjectWithKeys(video, VIDEO_CONFIG_KEYS, "VideoConfig", "video");
  const widthPx = assertPositiveEvenPx(getOwnProperty(video, "widthPx"), "video.widthPx");
  const heightPx = assertPositiveEvenPx(getOwnProperty(video, "heightPx"), "video.heightPx");
  const fps = assertPositiveSafeInt(getOwnProperty(video, "fps"), "video.fps");

  const shortEdge = Math.min(widthPx, heightPx);
  let draftWidth = widthPx;
  let draftHeight = heightPx;

  if (shortEdge > DRAFT_TARGET_SHORT_EDGE_PX) {
    const scale = DRAFT_TARGET_SHORT_EDGE_PX / shortEdge;
    draftWidth = Math.max(2, Math.round((widthPx * scale) / 2) * 2);
    draftHeight = Math.max(2, Math.round((heightPx * scale) / 2) * 2);
  }

  return {
    widthPx: draftWidth,
    heightPx: draftHeight,
    fps: Math.min(fps, DRAFT_MAX_FPS),
  };
}

function floorEvenCanvasPx(px: number): number {
  return Math.min(
    DEFAULT_VIDEO_MAX_EDGE_PX,
    Math.max(DEFAULT_VIDEO_MIN_EDGE_PX, Math.floor(px / 2) * 2),
  );
}

/**
 * Derives default video canvas dimensions from a document page size, targeting a `1080px @ 30fps`
 * (`final`) or `720px @ 15fps` (`draft`) short edge as positive even integers clamped within
 * `DEFAULT_VIDEO_MAX_EDGE_PX` (`16_384px`) and `DEFAULT_VIDEO_MAX_CANVAS_BYTES` (`256 MiB`).
 */
export function deriveDefaultVideoConfig(
  pageSize: Size,
  quality: VideoQuality = "final",
): VideoConfig {
  const targetShort = quality === "draft" ? DRAFT_TARGET_SHORT_EDGE_PX : FINAL_TARGET_SHORT_EDGE_PX;
  const fps = quality === "draft" ? DRAFT_MAX_FPS : FINAL_DEFAULT_FPS;
  const widthPt = pageSize.width;
  const heightPt = pageSize.height;

  if (!Number.isFinite(widthPt) || !Number.isFinite(heightPt) || widthPt <= 0 || heightPt <= 0) {
    return VIDEO_PRESETS[quality === "draft" ? "720pDraft" : "1080p"];
  }

  const shortPt = Math.min(widthPt, heightPt);
  const longPt = Math.max(widthPt, heightPt);
  const targetScale = targetShort / shortPt;
  const edgeCapScale = DEFAULT_VIDEO_MAX_EDGE_PX / longPt;
  const byteCapScale = Math.sqrt(DEFAULT_VIDEO_MAX_CANVAS_BYTES / (4 * widthPt * heightPt));
  const maxScale = Math.min(targetScale, edgeCapScale, byteCapScale);

  if (maxScale === targetScale) {
    const roundedWidth = Math.max(
      DEFAULT_VIDEO_MIN_EDGE_PX,
      Math.round((widthPt * maxScale) / 2) * 2,
    );
    const roundedHeight = Math.max(
      DEFAULT_VIDEO_MIN_EDGE_PX,
      Math.round((heightPt * maxScale) / 2) * 2,
    );
    if (
      roundedWidth <= DEFAULT_VIDEO_MAX_EDGE_PX &&
      roundedHeight <= DEFAULT_VIDEO_MAX_EDGE_PX &&
      roundedWidth * roundedHeight * 4 <= DEFAULT_VIDEO_MAX_CANVAS_BYTES
    ) {
      return { widthPx: roundedWidth, heightPx: roundedHeight, fps };
    }
  }

  return {
    widthPx: floorEvenCanvasPx(widthPt * maxScale),
    heightPx: floorEvenCanvasPx(heightPt * maxScale),
    fps,
  };
}

/**
 * Selects the reference page size for default video canvas derivation: the first scene in
 * `storyboard.scenes` whose `pageId` resolves in `targets.pages`, falling back to
 * `targets.pages[0].size`, or `undefined` when no page exists.
 *
 * @internal
 */
export function selectReferencePageSize(
  targets: DocumentTargets,
  storyboard: StoryboardSpec,
): Size | undefined {
  const pageSizeById = new Map<string, Size>();
  for (const page of targets.pages) {
    if (page.pageId !== undefined && !pageSizeById.has(page.pageId)) {
      pageSizeById.set(page.pageId, page.size);
    }
  }
  for (const scene of storyboard.scenes) {
    const size = pageSizeById.get(scene.pageId);
    if (size !== undefined) {
      return size;
    }
  }
  return targets.pages[0]?.size;
}

/**
 * Partial CLI canvas overrides applied on top of a derived or preset base `VideoConfig`.
 *
 * @internal
 */
export interface VideoConfigOverrides {
  readonly widthPx?: number;
  readonly heightPx?: number;
  readonly fps?: number;
}

/**
 * Validates an optional `video` option fail-fast before document compilation, returning `undefined`
 * when omitted so callers can derive default dimensions from the document's page aspect ratio.
 *
 * @internal
 */
export function resolveOptionalVideoOption(rawVideo: unknown): VideoConfig | undefined {
  if (rawVideo === undefined) {
    return undefined;
  }
  return resolveVideoOption(rawVideo);
}

/**
 * Resolves the final `VideoConfig` from an optional explicit `VideoConfig`, document targets +
 * storyboard reference page aspect ratio, quality preset, and optional partial CLI overrides.
 *
 * @internal
 */
export function resolveDerivedVideoConfig(
  explicitVideo: VideoConfig | undefined,
  targets: DocumentTargets,
  storyboard: StoryboardSpec,
  quality: VideoQuality = "final",
  overrides?: VideoConfigOverrides,
): VideoConfig {
  let base: VideoConfig;
  if (explicitVideo !== undefined) {
    base = explicitVideo;
  } else {
    const refSize = selectReferencePageSize(targets, storyboard);
    base =
      refSize !== undefined
        ? deriveDefaultVideoConfig(refSize, quality)
        : VIDEO_PRESETS[quality === "draft" ? "720pDraft" : "1080p"];
  }
  if (overrides === undefined) {
    return base;
  }
  return {
    widthPx: overrides.widthPx ?? base.widthPx,
    heightPx: overrides.heightPx ?? base.heightPx,
    fps: overrides.fps ?? base.fps,
  };
}

/**
 * Shared option resolver accepting an explicit `VideoConfig`, a preset name from `VIDEO_PRESETS`,
 * or `undefined` (falling back to `defaultPreset`, default `"1080p"`).
 *
 * @internal
 */
export function resolveVideoOption(
  rawVideo: unknown,
  defaultPreset: keyof typeof VIDEO_PRESETS = "1080p",
): VideoConfig {
  if (rawVideo === undefined) {
    return VIDEO_PRESETS[defaultPreset];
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

/**
 * Shared strict validator for optional `VideoAuditThresholds` objects.
 *
 * @internal
 */
export function validateThresholdsOption(raw: unknown): VideoAuditThresholds | undefined {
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
  const rawWarnUnref = getOwnProperty(raw, "warnUnreferencedTargets");
  if (rawWarnUnref !== undefined && typeof rawWarnUnref !== "boolean") {
    throw new F10Error(
      "INVALID_VALUE",
      `thresholds.warnUnreferencedTargets must be a boolean (got ${formatUnknownValue(rawWarnUnref)})`,
    );
  }
  return {
    ...(maxWpm !== undefined ? { maxWpm } : {}),
    ...(maxCjkCharsPerMin !== undefined ? { maxCjkCharsPerMin } : {}),
    ...(maxStaticHoldSec !== undefined ? { maxStaticHoldSec } : {}),
    ...(targetDurationSec !== undefined ? { targetDurationSec } : {}),
    ...(rawWarnUnref !== undefined ? { warnUnreferencedTargets: rawWarnUnref } : {}),
  };
}

/**
 * Validates a caller-supplied `options.music` value upfront (`undefined`, `false`, or a strict
 * `MusicOverrideOptions` plain object).
 *
 * @internal
 */
export function validateVideoMusicOption(raw: unknown): VideoMusicOption | undefined {
  if (raw === undefined) {
    return undefined;
  }
  if (raw === false) {
    return false;
  }
  if (!isPlainRecord(raw)) {
    throw new F10Error(
      "INVALID_VALUE",
      `music option must be false or a plain MusicOverrideOptions object (got ${formatUnknownValue(raw)})`,
      { astPath: "music" },
    );
  }
  return normalizeMusicOverrideOptions(raw, "music");
}

/**
 * Merges optional caller music overrides (`options.music`) over `storyboard.music`, resolves the
 * effective audio path against `baseDir`, and materializes all music bed defaults.
 *
 * @internal
 */
export function resolveEffectiveMusicConfig(
  storyboardMusic: StoryboardMusicSpec | undefined,
  optionMusic: VideoMusicOption | undefined,
  baseDir: string,
): ResolvedMusicBedConfig | undefined {
  if (optionMusic === false) {
    return undefined;
  }
  if (optionMusic === undefined) {
    if (storyboardMusic === undefined) {
      return undefined;
    }
    return {
      filePath: resolve(baseDir, storyboardMusic.file),
      volumeDb: storyboardMusic.volumeDb ?? DEFAULT_MUSIC_VOLUME_DB,
      duckDb: storyboardMusic.duckDb ?? DEFAULT_MUSIC_DUCK_DB,
      fadeInSec: storyboardMusic.fadeInSec ?? DEFAULT_MUSIC_FADE_IN_SEC,
      fadeOutSec: storyboardMusic.fadeOutSec ?? DEFAULT_MUSIC_FADE_OUT_SEC,
      loop: storyboardMusic.loop ?? DEFAULT_MUSIC_LOOP,
      startOffsetSec: storyboardMusic.startOffsetSec ?? DEFAULT_MUSIC_START_OFFSET_SEC,
      duckAttackSec: storyboardMusic.duckAttackSec ?? DEFAULT_MUSIC_DUCK_ATTACK_SEC,
      duckReleaseSec: storyboardMusic.duckReleaseSec ?? DEFAULT_MUSIC_DUCK_RELEASE_SEC,
      duckHoldSec: storyboardMusic.duckHoldSec ?? DEFAULT_MUSIC_DUCK_HOLD_SEC,
    };
  }

  const file = optionMusic.file ?? storyboardMusic?.file;
  if (file === undefined) {
    throw new F10Error("INVALID_VALUE", "music.file is required when storyboard.music is not set", {
      astPath: "music.file",
    });
  }

  return {
    filePath: resolve(baseDir, file),
    volumeDb: optionMusic.volumeDb ?? storyboardMusic?.volumeDb ?? DEFAULT_MUSIC_VOLUME_DB,
    duckDb: optionMusic.duckDb ?? storyboardMusic?.duckDb ?? DEFAULT_MUSIC_DUCK_DB,
    fadeInSec: optionMusic.fadeInSec ?? storyboardMusic?.fadeInSec ?? DEFAULT_MUSIC_FADE_IN_SEC,
    fadeOutSec: optionMusic.fadeOutSec ?? storyboardMusic?.fadeOutSec ?? DEFAULT_MUSIC_FADE_OUT_SEC,
    loop: optionMusic.loop ?? storyboardMusic?.loop ?? DEFAULT_MUSIC_LOOP,
    startOffsetSec:
      optionMusic.startOffsetSec ??
      storyboardMusic?.startOffsetSec ??
      DEFAULT_MUSIC_START_OFFSET_SEC,
    duckAttackSec:
      optionMusic.duckAttackSec ?? storyboardMusic?.duckAttackSec ?? DEFAULT_MUSIC_DUCK_ATTACK_SEC,
    duckReleaseSec:
      optionMusic.duckReleaseSec ??
      storyboardMusic?.duckReleaseSec ??
      DEFAULT_MUSIC_DUCK_RELEASE_SEC,
    duckHoldSec:
      optionMusic.duckHoldSec ?? storyboardMusic?.duckHoldSec ?? DEFAULT_MUSIC_DUCK_HOLD_SEC,
  };
}
