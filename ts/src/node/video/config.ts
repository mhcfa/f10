/**
 * Pure zero-I/O video render configuration defaults, draft canvas derivation, and shared
 * option validators used by `check.ts`, `pool.ts`, `render.ts`, and `cli/video.ts`.
 *
 * Contains zero `node:*` imports so `check.js` and `bin.js` remain FFmpeg-free and worker-free.
 */

import { F10Error, formatUnknownValue } from "../../errors.js";
import { assertObjectWithKeys, getOwnProperty, keysOf } from "../../validate.js";
import { VIDEO_PRESETS } from "../../video/spec.js";
import type { VideoAuditThresholds, VideoConfig } from "../../video/spec.js";

export const DEFAULT_RASTER_WORKERS = 4;
export const DEFAULT_MAX_IN_FLIGHT = 8;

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
  return {
    ...(maxWpm !== undefined ? { maxWpm } : {}),
    ...(maxCjkCharsPerMin !== undefined ? { maxCjkCharsPerMin } : {}),
    ...(maxStaticHoldSec !== undefined ? { maxStaticHoldSec } : {}),
    ...(targetDurationSec !== undefined ? { targetDurationSec } : {}),
  };
}
