/**
 * Zero-`worker_threads`, side-effect-free IPC wire types, safe-integer guards, and shared
 * `RenderUnit` raster dispatch helper shared by `pool.ts` and `worker.ts`.
 *
 * @internal
 */

import type { RasterFrame } from "../../audit.js";
import { F10Error, formatUnknownValue } from "../../errors.js";
import type { ErrorCode } from "../../errors.js";
import type { RasterSession } from "../../video/runtime.js";
import type { RenderUnit } from "../../video/timeline/types.js";
import type { VideoErrorCode } from "./errors.js";

export interface RasterWorkerInitData {
  readonly workerId: number;
  readonly specJson: string;
  readonly bundledLatinFonts: boolean;
  readonly fontBlobs: readonly Uint8Array[];
  readonly imageEntries: readonly (readonly [string, Uint8Array])[];
  readonly widthPx: number;
  readonly heightPx: number;
}

export type RasterWorkerRequest =
  | { readonly type: "render"; readonly jobId: number; readonly unit: RenderUnit }
  | { readonly type: "shutdown" };

export type SerializedWorkerError =
  | {
      readonly kind: "f10";
      readonly code: ErrorCode;
      readonly message: string;
      readonly astPath?: string;
    }
  | { readonly kind: "video"; readonly code: VideoErrorCode; readonly message: string }
  | { readonly kind: "generic"; readonly message: string };

export type RasterWorkerResponse =
  | { readonly type: "ready"; readonly workerId: number }
  | {
      readonly type: "init-error";
      readonly workerId: number;
      readonly error: SerializedWorkerError;
    }
  | {
      readonly type: "result";
      readonly workerId: number;
      readonly jobId: number;
      readonly width: number;
      readonly height: number;
      readonly buffer: ArrayBuffer;
    }
  | {
      readonly type: "error";
      readonly workerId: number;
      readonly jobId?: number;
      readonly error: SerializedWorkerError;
    }
  | { readonly type: "closed"; readonly workerId: number };

export function isPositiveSafeInt(value: unknown): value is number {
  return typeof value === "number" && Number.isSafeInteger(value) && value >= 1;
}

export function isNonNegativeSafeInt(value: unknown): value is number {
  return typeof value === "number" && Number.isSafeInteger(value) && value >= 0;
}

export function renderUnit(session: RasterSession, unit: RenderUnit): RasterFrame {
  switch (unit.type) {
    case "frame":
      return session.renderFrame(unit.page, unit.state);
    case "transition":
      return session.renderTransition(unit.fromPage, unit.toPage, unit.transition);
    default: {
      const unreachable: never = unit;
      throw new F10Error(
        "INVALID_VALUE",
        `unexpected RenderUnit: ${formatUnknownValue(unreachable)}`,
      );
    }
  }
}
