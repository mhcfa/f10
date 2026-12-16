import type { DebugPdfOptions } from "../audit.js";
import { assertLiveCompiledDocument } from "../runtime.js";
import type { CompiledDocument } from "../runtime.js";
import { parseBaseDirOptions } from "../validate.js";
import type { BaseDirOptions } from "./fonts.js";
import { persistOutputBytes, resolveOutputPath, splitBaseDirOption } from "./output.js";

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
  const baseDir = parseBaseDirOptions(options, "savePdf options");
  const resolvedPath = resolveOutputPath(outputPath, baseDir, "pdf");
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
  const { baseDir, rest: debugOptions } = splitBaseDirOption<DebugPdfOptions>(
    options,
    "saveDebugPdf options",
    () => ({}),
  );
  const resolvedPath = resolveOutputPath(outputPath, baseDir, "pdf");
  const bytes = compiled.emitDebugPdf(debugOptions);
  persistOutputBytes(outputPath, resolvedPath, bytes, "pdf");
}
