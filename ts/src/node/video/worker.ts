/**
 * Dedicated Node `worker_threads` WASM raster worker (`dist/node/video/worker.js`).
 *
 * Initializes Node WASM once, reconstructs `FontSet` + `ImageAssets` + `CompiledDocument` from
 * `workerData`, opens a canvas-sized `RasterSession` (immediately disposing temporary handles),
 * renders `frame` / `transition` `RenderUnit`s, and returns RGBA8 bytes via transferable
 * `ArrayBuffer` zero-copy `postMessage`.
 *
 * @internal
 */

import { parentPort, workerData } from "node:worker_threads";

import type { RasterFrame } from "../../audit.js";
import { F10Error, describeError, formatUnknownValue, rehydrateF10Error } from "../../errors.js";
import type { ErrorCode } from "../../errors.js";
import { FontSet, ImageAssets, compileSpecJson } from "../../runtime.js";
import type { CompiledDocument } from "../../runtime.js";
import { getOwnProperty, isPlainRecord } from "../../validate.js";
import { openRasterSession } from "../../video/runtime.js";
import type { RasterSession } from "../../video/runtime.js";
import type { RenderUnit } from "../../video/timeline/types.js";
import { initNode } from "../wasm.js";
import { rehydrateVideoError } from "./errors.js";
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
      readonly jobId: number;
      readonly error: SerializedWorkerError;
    }
  | { readonly type: "closed"; readonly workerId: number };

function serializeWorkerError(err: unknown): SerializedWorkerError {
  const f10Err = rehydrateF10Error(err);
  if (f10Err !== undefined) {
    return {
      kind: "f10",
      code: f10Err.code,
      message: f10Err.message,
      ...(f10Err.astPath !== undefined ? { astPath: f10Err.astPath } : {}),
    };
  }
  const videoErr = rehydrateVideoError(err);
  if (videoErr !== undefined) {
    return {
      kind: "video",
      code: videoErr.code,
      message: videoErr.message,
    };
  }
  return {
    kind: "generic",
    message: describeError(err),
  };
}

function isPositiveSafeInt(value: unknown): value is number {
  return typeof value === "number" && Number.isSafeInteger(value) && value >= 1;
}

function isNonNegativeSafeInt(value: unknown): value is number {
  return typeof value === "number" && Number.isSafeInteger(value) && value >= 0;
}

function parseInitData(raw: unknown): RasterWorkerInitData {
  if (!isPlainRecord(raw)) {
    throw new F10Error("INVALID_VALUE", "workerData must be a plain object");
  }
  const workerId = getOwnProperty(raw, "workerId");
  const specJson = getOwnProperty(raw, "specJson");
  const bundledLatinFonts = getOwnProperty(raw, "bundledLatinFonts");
  const rawFontBlobs = getOwnProperty(raw, "fontBlobs");
  const rawImageEntries = getOwnProperty(raw, "imageEntries");
  const widthPx = getOwnProperty(raw, "widthPx");
  const heightPx = getOwnProperty(raw, "heightPx");

  if (
    !isNonNegativeSafeInt(workerId) ||
    typeof specJson !== "string" ||
    typeof bundledLatinFonts !== "boolean" ||
    !Array.isArray(rawFontBlobs) ||
    !Array.isArray(rawImageEntries) ||
    !isPositiveSafeInt(widthPx) ||
    !isPositiveSafeInt(heightPx)
  ) {
    throw new F10Error("INVALID_VALUE", "malformed RasterWorkerInitData payload");
  }

  const fontBlobs: Uint8Array[] = [];
  for (let i = 0; i < rawFontBlobs.length; i += 1) {
    const item: unknown = rawFontBlobs[i];
    if (!(item instanceof Uint8Array)) {
      throw new F10Error("INVALID_VALUE", `workerData.fontBlobs[${i}] must be a Uint8Array`);
    }
    fontBlobs.push(item);
  }

  const imageEntries: (readonly [string, Uint8Array])[] = [];
  for (let i = 0; i < rawImageEntries.length; i += 1) {
    const entry: unknown = rawImageEntries[i];
    if (
      !Array.isArray(entry) ||
      entry.length !== 2 ||
      typeof entry[0] !== "string" ||
      !(entry[1] instanceof Uint8Array)
    ) {
      throw new F10Error(
        "INVALID_VALUE",
        `workerData.imageEntries[${i}] must be a [string, Uint8Array] pair`,
      );
    }
    imageEntries.push([entry[0], entry[1]]);
  }

  return {
    workerId,
    specJson,
    bundledLatinFonts,
    fontBlobs,
    imageEntries,
    widthPx,
    heightPx,
  };
}

function isRenderUnit(value: unknown): value is RenderUnit {
  if (!isPlainRecord(value)) {
    return false;
  }
  const unitType = getOwnProperty(value, "type");
  if (unitType === "frame") {
    return (
      typeof getOwnProperty(value, "page") === "number" &&
      typeof getOwnProperty(value, "pageId") === "string" &&
      typeof getOwnProperty(value, "sceneIndex") === "number" &&
      isPlainRecord(getOwnProperty(value, "state"))
    );
  }
  if (unitType === "transition") {
    return (
      typeof getOwnProperty(value, "fromPage") === "number" &&
      typeof getOwnProperty(value, "fromPageId") === "string" &&
      typeof getOwnProperty(value, "fromSceneIndex") === "number" &&
      typeof getOwnProperty(value, "toPage") === "number" &&
      typeof getOwnProperty(value, "toPageId") === "string" &&
      typeof getOwnProperty(value, "toSceneIndex") === "number" &&
      isPlainRecord(getOwnProperty(value, "transition"))
    );
  }
  return false;
}

function parseWorkerRequest(raw: unknown): RasterWorkerRequest | undefined {
  if (!isPlainRecord(raw)) {
    return undefined;
  }
  const reqType = getOwnProperty(raw, "type");
  if (reqType === "shutdown") {
    return { type: "shutdown" };
  }
  if (reqType === "render") {
    const jobId = getOwnProperty(raw, "jobId");
    const unit = getOwnProperty(raw, "unit");
    if (isNonNegativeSafeInt(jobId) && isRenderUnit(unit)) {
      return { type: "render", jobId, unit };
    }
  }
  return undefined;
}

function renderUnit(session: RasterSession, unit: RenderUnit): RasterFrame {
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

function toTransferableBuffer(data: Uint8Array): ArrayBuffer {
  if (
    data.buffer instanceof ArrayBuffer &&
    data.byteOffset === 0 &&
    data.byteLength === data.buffer.byteLength
  ) {
    return data.buffer;
  }
  return new Uint8Array(data).buffer;
}

function runWorker(): void {
  const port = parentPort;
  if (port === null) {
    return;
  }

  let workerId = 0;
  let init: RasterWorkerInitData;
  try {
    if (isPlainRecord(workerData)) {
      const rawId = getOwnProperty(workerData, "workerId");
      if (isNonNegativeSafeInt(rawId)) {
        workerId = rawId;
      }
    }
    init = parseInitData(workerData);
    workerId = init.workerId;
  } catch (err: unknown) {
    const response: RasterWorkerResponse = {
      type: "init-error",
      workerId,
      error: serializeWorkerError(err),
    };
    port.postMessage(response);
    port.close();
    return;
  }

  let session: RasterSession | null = null;
  let fonts: FontSet | null = null;
  let images: ImageAssets | null = null;
  let compiled: CompiledDocument | null = null;

  try {
    initNode();
    fonts = init.bundledLatinFonts ? FontSet.withBundledLatin() : new FontSet();
    for (const blob of init.fontBlobs) {
      fonts.register(blob);
    }
    images = new ImageAssets();
    for (const [key, bytes] of init.imageEntries) {
      images.insert(key, bytes);
    }
    compiled = compileSpecJson(init.specJson, fonts, images);
    session = openRasterSession(compiled, {
      size: { type: "canvas", width: init.widthPx, height: init.heightPx },
    });
  } catch (err: unknown) {
    const response: RasterWorkerResponse = {
      type: "init-error",
      workerId,
      error: serializeWorkerError(err),
    };
    port.postMessage(response);
    port.close();
    return;
  } finally {
    // RasterSession owns Arc<CompiledInner>; release temporary compile handles immediately.
    compiled?.dispose();
    images?.dispose();
    fonts?.dispose();
  }

  const disposeSession = (): void => {
    if (session !== null) {
      session.dispose();
      session = null;
    }
  };

  port.on("close", () => {
    disposeSession();
  });

  port.on("message", (raw: unknown) => {
    const req = parseWorkerRequest(raw);
    if (req === undefined) {
      return;
    }

    switch (req.type) {
      case "shutdown": {
        disposeSession();
        const closedMsg: RasterWorkerResponse = { type: "closed", workerId };
        port.postMessage(closedMsg);
        port.close();
        return;
      }
      case "render": {
        if (session === null) {
          const errMsg: RasterWorkerResponse = {
            type: "error",
            workerId,
            jobId: req.jobId,
            error: {
              kind: "f10",
              code: "HANDLE_DISPOSED",
              message: "RasterSession has been closed",
            },
          };
          port.postMessage(errMsg);
          return;
        }
        try {
          const frame = renderUnit(session, req.unit);
          const buffer = toTransferableBuffer(frame.data);
          const resultMsg: RasterWorkerResponse = {
            type: "result",
            workerId,
            jobId: req.jobId,
            width: frame.width,
            height: frame.height,
            buffer,
          };
          port.postMessage(resultMsg, [buffer]);
        } catch (err: unknown) {
          const errMsg: RasterWorkerResponse = {
            type: "error",
            workerId,
            jobId: req.jobId,
            error: serializeWorkerError(err),
          };
          port.postMessage(errMsg);
        }
        return;
      }
      default: {
        const unreachable: never = req;
        throw new F10Error(
          "INVALID_VALUE",
          `unexpected worker request: ${formatUnknownValue(unreachable)}`,
        );
      }
    }
  });

  const readyMsg: RasterWorkerResponse = { type: "ready", workerId };
  port.postMessage(readyMsg);
}

runWorker();
