import { mkdirSync, writeFileSync } from "node:fs";
import { dirname, resolve } from "node:path";

import type { DebugPdfOptions } from "../audit.js";
import { F10Error } from "../errors.js";
import { assertLiveCompiledDocument } from "../runtime.js";
import type { CompiledDocument } from "../runtime.js";
import { isPlainRecord } from "../validate.js";
import type { BaseDirOptions } from "./fonts.js";

export interface SaveDebugPdfOptions extends DebugPdfOptions, BaseDirOptions {}

/**
 * Internal helper shared by `f10 render -o`, `savePdf()`, and `saveDebugPdf()`.
 * Creates missing parent directories recursively and writes raw PDF bytes synchronously.
 */
export function writePdfBytesToFile(resolvedPath: string, bytes: Uint8Array): void {
  mkdirSync(dirname(resolvedPath), { recursive: true });
  writeFileSync(resolvedPath, bytes);
}

function resolveOutputPdfPath(outputPath: string, baseDir?: string): string {
  if (typeof outputPath !== "string") {
    throw new F10Error("INVALID_VALUE", "output PDF path must be a string");
  }
  if (outputPath.trim().length === 0) {
    throw new F10Error("INVALID_VALUE", "output PDF path must not be empty or whitespace-only");
  }
  if (baseDir !== undefined && typeof baseDir !== "string") {
    throw new F10Error("INVALID_VALUE", "baseDir option must be a string when provided");
  }
  return resolve(baseDir ?? process.cwd(), outputPath);
}

function persistPdfBytes(outputPath: string, resolvedPath: string, bytes: Uint8Array): void {
  try {
    writePdfBytesToFile(resolvedPath, bytes);
  } catch (err: unknown) {
    const detail = err instanceof Error && err.message.length > 0 ? err.message : String(err);
    throw new F10Error(
      "PDF_EMIT_FAILED",
      `failed to write PDF file "${outputPath}" (resolved: "${resolvedPath}"): ${detail}`,
      { cause: err },
    );
  }
}

/**
 * Emits strict PDF 1.7 bytes from `compiled` and writes them to `outputPath` (resolved relative
 * to `options.baseDir ?? process.cwd()`), creating missing parent directories only after emission
 * succeeds.
 */
export function savePdf(
  compiled: CompiledDocument,
  outputPath: string,
  options?: BaseDirOptions,
): void {
  assertLiveCompiledDocument(compiled);
  if (options !== undefined && !isPlainRecord(options)) {
    throw new F10Error("INVALID_VALUE", "savePdf options must be an object");
  }
  const resolvedPath = resolveOutputPdfPath(outputPath, options?.baseDir);
  const bytes = compiled.emitPdf();
  persistPdfBytes(outputPath, resolvedPath, bytes);
}

/**
 * Emits permissive debug X-ray PDF bytes from `compiled` and writes them to `outputPath` (resolved
 * relative to `options.baseDir ?? process.cwd()`), stripping `baseDir` before forwarding
 * `DebugPdfOptions` to WASM and creating missing parent directories only after emission succeeds.
 */
export function saveDebugPdf(
  compiled: CompiledDocument,
  outputPath: string,
  options?: SaveDebugPdfOptions,
): void {
  assertLiveCompiledDocument(compiled);
  if (options !== undefined && !isPlainRecord(options)) {
    throw new F10Error("INVALID_VALUE", "saveDebugPdf options must be an object");
  }
  let baseDir: string | undefined;
  let debugOptions: DebugPdfOptions | undefined;
  if (options !== undefined) {
    const { baseDir: rawBaseDir, ...rest } = options;
    baseDir = rawBaseDir;
    debugOptions = Object.keys(rest).length > 0 ? rest : undefined;
  }
  const resolvedPath = resolveOutputPdfPath(outputPath, baseDir);
  const bytes = compiled.emitDebugPdf(debugOptions);
  persistPdfBytes(outputPath, resolvedPath, bytes);
}
