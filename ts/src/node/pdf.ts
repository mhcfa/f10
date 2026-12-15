import type { DebugPdfOptions } from "../audit.js";
import { F10Error } from "../errors.js";
import { assertLiveCompiledDocument } from "../runtime.js";
import type { CompiledDocument } from "../runtime.js";
import { isPlainRecord } from "../validate.js";
import type { BaseDirOptions } from "./fonts.js";
import { persistOutputBytes, resolveOutputPath } from "./output.js";

export interface SaveDebugPdfOptions extends DebugPdfOptions, BaseDirOptions {}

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
  const resolvedPath = resolveOutputPath(outputPath, options?.baseDir, "pdf");
  const bytes = compiled.emitPdf();
  persistOutputBytes(outputPath, resolvedPath, bytes, "pdf");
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
  const resolvedPath = resolveOutputPath(outputPath, baseDir, "pdf");
  const bytes = compiled.emitDebugPdf(debugOptions);
  persistOutputBytes(outputPath, resolvedPath, bytes, "pdf");
}
