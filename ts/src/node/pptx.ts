import type { PptxOptions } from "../audit.js";
import { assertLiveCompiledDocument } from "../runtime.js";
import type { CompiledDocument } from "../runtime.js";
import type { BaseDirOptions } from "./fonts.js";
import { persistOutputBytes, resolveOutputPath, splitBaseDirOption } from "./output.js";

export interface SavePptxOptions extends PptxOptions, BaseDirOptions {}

/**
 * Emits deterministic OOXML `.pptx` bytes from `compiled` and writes them to `outputPath`
 * (resolved relative to `options.baseDir ?? process.cwd()`), stripping `baseDir` before
 * forwarding `PptxOptions` to WASM and creating missing parent directories only after emission
 * succeeds.
 */
export function savePptx(
  compiled: CompiledDocument,
  outputPath: string,
  options?: SavePptxOptions,
): void {
  assertLiveCompiledDocument(compiled);
  const { baseDir, rest: pptxOptions } = splitBaseDirOption<PptxOptions>(
    options,
    "savePptx options",
    () => ({}),
  );
  const resolvedPath = resolveOutputPath(outputPath, baseDir, "pptx");
  const bytes = compiled.emitPptx(pptxOptions);
  persistOutputBytes(outputPath, resolvedPath, bytes, "pptx");
}
