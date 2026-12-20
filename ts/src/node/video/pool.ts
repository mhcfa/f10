/**
 * Bounded-window reorder worker pool (`renderUnitsWithPool`) for parallel WASM rasterization
 * with single-worker in-process fast path, zero-copy transferable `ArrayBuffer` frame returns,
 * `AbortSignal` support, and guaranteed `worker.terminate()` teardown.
 *
 * @internal
 */

import { existsSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { Worker } from "node:worker_threads";

import type { RasterFrame } from "../../audit.js";
import {
  F10Error,
  describeError,
  formatUnknownValue,
  isErrorCode,
  rehydrateF10Error,
} from "../../errors.js";
import { FontSet, ImageAssets, compileSpecJson } from "../../runtime.js";
import type { CompiledDocument } from "../../runtime.js";
import { getOwnProperty, isPlainRecord } from "../../validate.js";
import { openRasterSession } from "../../video/runtime.js";
import type { RasterSession } from "../../video/runtime.js";
import type { FrameRun, RenderUnit } from "../../video/spec.js";
import { initNode } from "../wasm.js";
import { VideoError, isVideoErrorCode, rehydrateVideoError } from "./errors.js";
import type {
  RasterWorkerInitData,
  RasterWorkerRequest,
  RasterWorkerResponse,
  SerializedWorkerError,
} from "./worker.js";

export interface RasterPoolInput {
  readonly specJson: string;
  readonly bundledLatinFonts: boolean;
  readonly fontBlobs: readonly Uint8Array[];
  readonly imageEntries: readonly (readonly [string, Uint8Array])[];
  readonly widthPx: number;
  readonly heightPx: number;
  readonly renderPlan: readonly FrameRun[];
  readonly workers: number;
  readonly maxInFlight: number;
  readonly compiled?: CompiledDocument;
  readonly workerUrl?: URL;
  readonly signal?: AbortSignal;
  readonly onFrame: (runIndex: number, run: FrameRun, rgba: Uint8Array) => void | Promise<void>;
}

export interface RasterPoolStats {
  readonly effectiveWorkers: number;
  readonly maxInFlight: number;
  readonly renderedUnits: number;
  readonly usedWorkerThreads: boolean;
}

const SHUTDOWN_GRACE_MS = 250;

function isPositiveSafeInt(value: unknown): value is number {
  return typeof value === "number" && Number.isSafeInteger(value) && value >= 1;
}

function isNonNegativeSafeInt(value: unknown): value is number {
  return typeof value === "number" && Number.isSafeInteger(value) && value >= 0;
}

function isSignalAborted(signal: AbortSignal | undefined): boolean {
  return signal?.aborted === true;
}

/**
 * Resolves the compiled ESM raster worker URL, preferring the sibling `./worker.js` when running
 * from `dist/node/video/pool.js` and falling back to `dist/node/video/worker.js` when Vitest runs
 * TypeScript source directly.
 *
 * @internal
 */
export function resolveWorkerUrl(): URL {
  const sibling = new URL("./worker.js", import.meta.url);
  if (existsSync(fileURLToPath(sibling))) {
    return sibling;
  }
  const distFallback = new URL("../../../../dist/node/video/worker.js", import.meta.url);
  if (existsSync(fileURLToPath(distFallback))) {
    return distFallback;
  }
  throw new VideoError(
    "WORKER_FAILED",
    `compiled raster worker script not found (checked "${fileURLToPath(sibling)}" and "${fileURLToPath(distFallback)}"); run "pnpm run build:ts"`,
  );
}

function renderUnitInProcess(session: RasterSession, unit: RenderUnit): RasterFrame {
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

function parseSerializedWorkerError(raw: unknown): SerializedWorkerError | undefined {
  if (!isPlainRecord(raw)) {
    return undefined;
  }
  const kind = getOwnProperty(raw, "kind");
  const message = getOwnProperty(raw, "message");
  if (typeof message !== "string") {
    return undefined;
  }
  if (kind === "f10") {
    const code = getOwnProperty(raw, "code");
    const astPath = getOwnProperty(raw, "astPath");
    if (isErrorCode(code) && (astPath === undefined || typeof astPath === "string")) {
      return {
        kind: "f10",
        code,
        message,
        ...(astPath !== undefined ? { astPath } : {}),
      };
    }
    return undefined;
  }
  if (kind === "video") {
    const code = getOwnProperty(raw, "code");
    if (isVideoErrorCode(code)) {
      return { kind: "video", code, message };
    }
    return undefined;
  }
  if (kind === "generic") {
    return { kind: "generic", message };
  }
  return undefined;
}

function parseWorkerResponse(raw: unknown): RasterWorkerResponse | undefined {
  if (!isPlainRecord(raw)) {
    return undefined;
  }
  const msgType = getOwnProperty(raw, "type");
  const workerId = getOwnProperty(raw, "workerId");
  if (!isNonNegativeSafeInt(workerId)) {
    return undefined;
  }

  switch (msgType) {
    case "ready":
      return { type: "ready", workerId };
    case "closed":
      return { type: "closed", workerId };
    case "init-error": {
      const error = parseSerializedWorkerError(getOwnProperty(raw, "error"));
      if (error === undefined) {
        return undefined;
      }
      return { type: "init-error", workerId, error };
    }
    case "error": {
      const jobId = getOwnProperty(raw, "jobId");
      const error = parseSerializedWorkerError(getOwnProperty(raw, "error"));
      if (!isNonNegativeSafeInt(jobId) || error === undefined) {
        return undefined;
      }
      return { type: "error", workerId, jobId, error };
    }
    case "result": {
      const jobId = getOwnProperty(raw, "jobId");
      const width = getOwnProperty(raw, "width");
      const height = getOwnProperty(raw, "height");
      const buffer = getOwnProperty(raw, "buffer");
      if (
        !isNonNegativeSafeInt(jobId) ||
        !isPositiveSafeInt(width) ||
        !isPositiveSafeInt(height) ||
        !(buffer instanceof ArrayBuffer)
      ) {
        return undefined;
      }
      return { type: "result", workerId, jobId, width, height, buffer };
    }
    default:
      return undefined;
  }
}

function rehydrateSerializedWorkerError(
  error: SerializedWorkerError,
  workerId: number,
  context: string,
): Error {
  switch (error.kind) {
    case "f10":
      return new F10Error(
        error.code,
        error.message,
        error.astPath !== undefined ? { astPath: error.astPath } : undefined,
      );
    case "video":
      return new VideoError(error.code, error.message, { workerId });
    case "generic":
      return new VideoError("WORKER_FAILED", `worker ${workerId} ${context}: ${error.message}`, {
        workerId,
      });
    default: {
      const unreachable: never = error;
      return new VideoError(
        "WORKER_FAILED",
        `worker ${workerId} ${context}: ${formatUnknownValue(unreachable)}`,
        { workerId },
      );
    }
  }
}

async function runInProcessFastPath(
  input: RasterPoolInput,
  expectedBytes: number,
): Promise<RasterPoolStats> {
  let ownedFonts: FontSet | null = null;
  let ownedImages: ImageAssets | null = null;
  let ownedCompiled: CompiledDocument | null = null;
  let session: RasterSession | null = null;

  try {
    let activeCompiled: CompiledDocument;
    if (input.compiled !== undefined) {
      activeCompiled = input.compiled;
    } else {
      initNode();
      ownedFonts = input.bundledLatinFonts ? FontSet.withBundledLatin() : new FontSet();
      for (const blob of input.fontBlobs) {
        ownedFonts.register(blob);
      }
      ownedImages = new ImageAssets();
      for (const [key, bytes] of input.imageEntries) {
        ownedImages.insert(key, bytes);
      }
      ownedCompiled = compileSpecJson(input.specJson, ownedFonts, ownedImages);
      activeCompiled = ownedCompiled;
    }

    session = openRasterSession(activeCompiled, {
      size: { type: "canvas", width: input.widthPx, height: input.heightPx },
    });

    // Release temporary compile handles immediately once RasterSession owns Arc<CompiledInner>.
    ownedCompiled?.dispose();
    ownedCompiled = null;
    ownedImages?.dispose();
    ownedImages = null;
    ownedFonts?.dispose();
    ownedFonts = null;

    for (let i = 0; i < input.renderPlan.length; i += 1) {
      if (isSignalAborted(input.signal)) {
        throw new VideoError("WORKER_FAILED", "raster worker pool aborted by caller", {
          cause: input.signal?.reason,
        });
      }
      const run = input.renderPlan[i];
      if (run === undefined) {
        continue;
      }
      const frame = renderUnitInProcess(session, run.unit);
      if (
        frame.width !== input.widthPx ||
        frame.height !== input.heightPx ||
        frame.data.byteLength !== expectedBytes
      ) {
        throw new VideoError(
          "WORKER_FAILED",
          `in-process raster unit ${i} returned ${frame.width}x${frame.height} (${frame.data.byteLength} bytes), expected ${input.widthPx}x${input.heightPx} (${expectedBytes} bytes)`,
        );
      }
      if (isSignalAborted(input.signal)) {
        throw new VideoError("WORKER_FAILED", "raster worker pool aborted by caller", {
          cause: input.signal?.reason,
        });
      }
      await input.onFrame(i, run, frame.data);
    }

    return {
      effectiveWorkers: 1,
      maxInFlight: input.maxInFlight,
      renderedUnits: input.renderPlan.length,
      usedWorkerThreads: false,
    };
  } finally {
    session?.dispose();
    ownedCompiled?.dispose();
    ownedImages?.dispose();
    ownedFonts?.dispose();
  }
}

interface WorkerSlot {
  readonly workerId: number;
  readonly worker: Worker;
  ready: boolean;
  busy: boolean;
  currentJobId: number | null;
  shuttingDown: boolean;
  closed: boolean;
  exited: boolean;
}

/**
 * Renders every `FrameRun` in `input.renderPlan` strictly in `0..N-1` order through either the
 * in-process fast path (`effectiveWorkers === 1` without a custom `workerUrl`) or a bounded
 * Node `worker_threads` pool (`inFlightCount + readyMap.size <= maxInFlight`).
 *
 * @internal
 */
export async function renderUnitsWithPool(input: RasterPoolInput): Promise<RasterPoolStats> {
  if (!isPositiveSafeInt(input.workers)) {
    throw new F10Error(
      "INVALID_VALUE",
      `renderUnitsWithPool workers must be an integer >= 1 (got ${formatUnknownValue(input.workers)})`,
    );
  }
  if (!isPositiveSafeInt(input.maxInFlight)) {
    throw new F10Error(
      "INVALID_VALUE",
      `renderUnitsWithPool maxInFlight must be an integer >= 1 (got ${formatUnknownValue(input.maxInFlight)})`,
    );
  }
  if (!isPositiveSafeInt(input.widthPx) || input.widthPx % 2 !== 0) {
    throw new F10Error(
      "INVALID_VALUE",
      `renderUnitsWithPool widthPx must be a positive even integer (got ${formatUnknownValue(input.widthPx)})`,
    );
  }
  if (!isPositiveSafeInt(input.heightPx) || input.heightPx % 2 !== 0) {
    throw new F10Error(
      "INVALID_VALUE",
      `renderUnitsWithPool heightPx must be a positive even integer (got ${formatUnknownValue(input.heightPx)})`,
    );
  }

  if (isSignalAborted(input.signal)) {
    throw new VideoError("WORKER_FAILED", "raster worker pool aborted by caller", {
      cause: input.signal?.reason,
    });
  }

  const totalUnits = input.renderPlan.length;
  if (totalUnits === 0) {
    return {
      effectiveWorkers: 0,
      maxInFlight: input.maxInFlight,
      renderedUnits: 0,
      usedWorkerThreads: false,
    };
  }

  const effectiveWorkers = Math.max(1, Math.min(input.workers, totalUnits, input.maxInFlight));
  const expectedBytes = input.widthPx * input.heightPx * 4;

  if (effectiveWorkers === 1 && input.workerUrl === undefined) {
    return runInProcessFastPath(input, expectedBytes);
  }

  const workerScriptUrl = input.workerUrl ?? resolveWorkerUrl();

  return new Promise<RasterPoolStats>((resolvePool, rejectPool) => {
    const slots: WorkerSlot[] = [];
    const idleWorkers: WorkerSlot[] = [];
    const readyMap = new Map<number, Uint8Array>();

    let nextToDispatch = 0;
    let nextToYield = 0;
    let inFlightCount = 0;
    let draining = false;
    let failed = false;
    let completed = false;
    let settled = false;
    let fatalError: unknown = undefined;
    let teardownStarted = false;
    let shutdownWake: (() => void) | null = null;

    const cleanupSignal = (): void => {
      input.signal?.removeEventListener("abort", onAbort);
    };

    const maybeWakeShutdown = (): void => {
      if (shutdownWake !== null && slots.every((s) => s.closed || s.exited)) {
        const wake = shutdownWake;
        shutdownWake = null;
        wake();
      }
    };

    const terminateAllWorkers = async (): Promise<void> => {
      await Promise.allSettled(slots.map((slot) => slot.worker.terminate()));
    };

    const teardownAndReject = async (): Promise<void> => {
      if (teardownStarted) {
        return;
      }
      teardownStarted = true;
      cleanupSignal();
      readyMap.clear();
      idleWorkers.length = 0;
      for (const slot of slots) {
        slot.shuttingDown = true;
      }
      await terminateAllWorkers();
      if (!settled) {
        settled = true;
        rejectPool(fatalError);
      }
    };

    const shutdownAndResolve = async (): Promise<void> => {
      if (teardownStarted) {
        return;
      }
      teardownStarted = true;
      cleanupSignal();
      readyMap.clear();
      idleWorkers.length = 0;

      for (const slot of slots) {
        slot.shuttingDown = true;
        if (!slot.exited && !slot.closed) {
          try {
            const shutdownReq: RasterWorkerRequest = { type: "shutdown" };
            slot.worker.postMessage(shutdownReq, []);
          } catch {
            // Worker already closed/exiting.
          }
        }
      }

      if (!slots.every((s) => s.closed || s.exited)) {
        await new Promise<void>((resolveGrace) => {
          const timer = setTimeout(() => {
            shutdownWake = null;
            resolveGrace();
          }, SHUTDOWN_GRACE_MS);
          timer.unref();
          shutdownWake = () => {
            clearTimeout(timer);
            resolveGrace();
          };
        });
      }

      await terminateAllWorkers();

      if (!settled) {
        settled = true;
        resolvePool({
          effectiveWorkers,
          maxInFlight: input.maxInFlight,
          renderedUnits: totalUnits,
          usedWorkerThreads: true,
        });
      }
    };

    const fail = (err: unknown): void => {
      if (failed || completed) {
        return;
      }
      failed = true;
      fatalError = err;
      readyMap.clear();
      void teardownAndReject();
    };

    const onAbort = (): void => {
      fail(
        new VideoError("WORKER_FAILED", "raster worker pool aborted by caller", {
          cause: input.signal?.reason,
        }),
      );
    };

    input.signal?.addEventListener("abort", onAbort, { once: true });

    const pump = (): void => {
      if (failed || completed) {
        return;
      }
      while (
        idleWorkers.length > 0 &&
        nextToDispatch < totalUnits &&
        inFlightCount + readyMap.size < input.maxInFlight
      ) {
        const slot = idleWorkers.shift();
        if (slot === undefined) {
          break;
        }
        const jobId = nextToDispatch;
        const run = input.renderPlan[jobId];
        if (run === undefined) {
          idleWorkers.unshift(slot);
          break;
        }
        nextToDispatch += 1;
        inFlightCount += 1;
        slot.busy = true;
        slot.currentJobId = jobId;
        const req: RasterWorkerRequest = { type: "render", jobId, unit: run.unit };
        try {
          slot.worker.postMessage(req, []);
        } catch (err: unknown) {
          fail(
            new VideoError(
              "WORKER_FAILED",
              `failed to dispatch job ${jobId} to worker ${slot.workerId}: ${describeError(err)}`,
              { workerId: slot.workerId, cause: err },
            ),
          );
          return;
        }
      }
    };

    const drain = async (): Promise<void> => {
      if (draining || failed || completed) {
        return;
      }
      draining = true;
      try {
        while (true) {
          if (failed || completed) {
            break;
          }
          const rgba = readyMap.get(nextToYield);
          if (rgba === undefined) {
            break;
          }
          const runIndex = nextToYield;
          const run = input.renderPlan[runIndex];
          if (run === undefined) {
            break;
          }
          readyMap.delete(runIndex);
          nextToYield += 1;
          // Immediately dispatch replacement work so worker rendering overlaps with onFrame I/O.
          pump();
          await input.onFrame(runIndex, run, rgba);
        }
      } catch (err: unknown) {
        fail(err);
        return;
      } finally {
        draining = false;
      }

      if (failed || completed) {
        return;
      }
      if (readyMap.has(nextToYield)) {
        void drain();
        return;
      }
      if (nextToYield === totalUnits) {
        completed = true;
        void shutdownAndResolve();
      }
    };

    const handleMessage = (slot: WorkerSlot, raw: unknown): void => {
      const msg = parseWorkerResponse(raw);
      if (msg === undefined) {
        if (!slot.shuttingDown && !completed && !failed) {
          fail(
            new VideoError("WORKER_FAILED", `worker ${slot.workerId} sent malformed IPC response`, {
              workerId: slot.workerId,
            }),
          );
        }
        return;
      }

      if (msg.type === "closed") {
        slot.closed = true;
        if (slot.shuttingDown || completed) {
          maybeWakeShutdown();
          return;
        }
        if (!failed) {
          fail(
            new VideoError("WORKER_FAILED", `worker ${slot.workerId} closed prematurely`, {
              workerId: slot.workerId,
            }),
          );
        }
        return;
      }

      if (failed || completed || slot.shuttingDown) {
        return;
      }

      switch (msg.type) {
        case "ready": {
          if (slot.ready) {
            fail(
              new VideoError(
                "WORKER_FAILED",
                `worker ${slot.workerId} emitted duplicate ready signal`,
                { workerId: slot.workerId },
              ),
            );
            return;
          }
          slot.ready = true;
          idleWorkers.push(slot);
          pump();
          return;
        }
        case "init-error": {
          fail(rehydrateSerializedWorkerError(msg.error, slot.workerId, "initialization failed"));
          return;
        }
        case "error": {
          fail(
            rehydrateSerializedWorkerError(
              msg.error,
              slot.workerId,
              `failed rendering unit ${msg.jobId}`,
            ),
          );
          return;
        }
        case "result": {
          if (!slot.busy || slot.currentJobId !== msg.jobId) {
            fail(
              new VideoError(
                "WORKER_FAILED",
                `worker ${slot.workerId} returned unexpected jobId ${msg.jobId} (expected ${String(slot.currentJobId)})`,
                { workerId: slot.workerId },
              ),
            );
            return;
          }
          if (
            msg.width !== input.widthPx ||
            msg.height !== input.heightPx ||
            msg.buffer.byteLength !== expectedBytes
          ) {
            fail(
              new VideoError(
                "WORKER_FAILED",
                `worker ${slot.workerId} returned invalid frame for unit ${msg.jobId}: ${msg.width}x${msg.height} (${msg.buffer.byteLength} bytes, expected ${input.widthPx}x${input.heightPx} / ${expectedBytes} bytes)`,
                { workerId: slot.workerId },
              ),
            );
            return;
          }

          slot.busy = false;
          slot.currentJobId = null;
          inFlightCount -= 1;
          readyMap.set(msg.jobId, new Uint8Array(msg.buffer));
          idleWorkers.push(slot);
          pump();
          void drain();
          return;
        }
        default: {
          const unreachable: never = msg;
          fail(
            new VideoError(
              "WORKER_FAILED",
              `unexpected message from worker ${slot.workerId}: ${formatUnknownValue(unreachable)}`,
              { workerId: slot.workerId },
            ),
          );
        }
      }
    };

    try {
      for (let workerId = 0; workerId < effectiveWorkers; workerId += 1) {
        const initData: RasterWorkerInitData = {
          workerId,
          specJson: input.specJson,
          bundledLatinFonts: input.bundledLatinFonts,
          fontBlobs: input.fontBlobs,
          imageEntries: input.imageEntries,
          widthPx: input.widthPx,
          heightPx: input.heightPx,
        };

        const worker = new Worker(workerScriptUrl, {
          workerData: initData,
          execArgv: [],
        });

        const slot: WorkerSlot = {
          workerId,
          worker,
          ready: false,
          busy: false,
          currentJobId: null,
          shuttingDown: false,
          closed: false,
          exited: false,
        };
        slots.push(slot);

        worker.on("message", (raw: unknown) => {
          handleMessage(slot, raw);
        });

        worker.on("messageerror", (err: Error) => {
          if (slot.shuttingDown || completed || failed) {
            return;
          }
          fail(
            new VideoError(
              "WORKER_FAILED",
              `worker ${slot.workerId} message deserialization failed: ${describeError(err)}`,
              { workerId: slot.workerId, cause: err },
            ),
          );
        });

        worker.on("error", (err: Error) => {
          if (slot.shuttingDown || completed || failed) {
            return;
          }
          const f10Err = rehydrateF10Error(err);
          if (f10Err !== undefined) {
            fail(f10Err);
            return;
          }
          const vidErr = rehydrateVideoError(err);
          if (vidErr !== undefined) {
            fail(vidErr);
            return;
          }
          fail(
            new VideoError(
              "WORKER_FAILED",
              `worker ${slot.workerId} crashed: ${describeError(err)}`,
              { workerId: slot.workerId, cause: err },
            ),
          );
        });

        worker.on("exit", (code: number) => {
          slot.exited = true;
          if (slot.shuttingDown || completed) {
            maybeWakeShutdown();
            return;
          }
          if (!failed) {
            fail(
              new VideoError(
                "WORKER_FAILED",
                `worker ${slot.workerId} exited prematurely with code ${code}`,
                { workerId: slot.workerId, exitCode: code },
              ),
            );
          }
        });
      }
    } catch (err: unknown) {
      fail(
        new VideoError(
          "WORKER_FAILED",
          `failed to spawn raster worker thread: ${describeError(err)}`,
          { cause: err },
        ),
      );
    }
  });
}
