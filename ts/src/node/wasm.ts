import { readFileSync } from "node:fs";
import { createRequire } from "node:module";
import { dirname, join } from "node:path";

import { F10Error } from "../errors.js";
import { initSync, isInitialized, isInitPending } from "../runtime.js";

const require = createRequire(import.meta.url);

/**
 * Automatically initializes the `f10` WASM runtime synchronously from `dist/wasm/f10_wasm_bg.wasm`.
 * Safe to call repeatedly (idempotent).
 */
export function initNode(): void {
  if (isInitialized()) {
    return;
  }
  if (isInitPending()) {
    throw new F10Error(
      "INIT_IN_PROGRESS",
      "cannot call initNode() while async init() is in progress; await init() or initialize synchronously before calling init()",
    );
  }
  let wasmBytes: Uint8Array;
  try {
    const wasmJsPath = require.resolve("#f10-wasm");
    const wasmBinaryPath = join(dirname(wasmJsPath), "f10_wasm_bg.wasm");
    wasmBytes = readFileSync(wasmBinaryPath);
  } catch (err: unknown) {
    const detail = err instanceof Error && err.message.length > 0 ? err.message : String(err);
    throw new F10Error("INIT_FAILED", `failed to load f10 WASM binary in Node.js: ${detail}`, {
      cause: err,
    });
  }
  initSync(wasmBytes);
}
