import { readFileSync } from "node:fs";
import { createRequire } from "node:module";
import { dirname, join } from "node:path";

import { initSync, isInitialized } from "../runtime.js";

const require = createRequire(import.meta.url);

/**
 * Automatically initializes the `f10` WASM runtime synchronously from `dist/wasm/f10_wasm_bg.wasm`.
 * Safe to call repeatedly (idempotent).
 */
export function initNode(): void {
  if (isInitialized()) {
    return;
  }
  const wasmJsPath = require.resolve("#f10-wasm");
  const wasmBinaryPath = join(dirname(wasmJsPath), "f10_wasm_bg.wasm");
  const wasmBytes = readFileSync(wasmBinaryPath);
  initSync(wasmBytes);
}
