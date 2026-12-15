import type { PptxOptions } from "../audit.js";
import { F10Error } from "../errors.js";
import { assertLiveCompiledDocument } from "../runtime.js";
import type { CompiledDocument } from "../runtime.js";
import { isPlainRecord } from "../validate.js";
import type { BaseDirOptions } from "./fonts.js";
import { persistOutputBytes, resolveOutputPath } from "./output.js";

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
  if (options !== undefined && !isPlainRecord(options)) {
    throw new F10Error("INVALID_VALUE", "savePptx options must be an object");
  }
  let baseDir: string | undefined;
  let pptxOptions: PptxOptions | undefined;
  if (options !== undefined) {
    const { baseDir: rawBaseDir, ...rest } = options;
    baseDir = rawBaseDir;
    pptxOptions = Object.keys(rest).length > 0 ? rest : undefined;
  }
  const resolvedPath = resolveOutputPath(outputPath, baseDir, "pptx");
  const bytes = compiled.emitPptx(pptxOptions);
  persistOutputBytes(outputPath, resolvedPath, bytes, "pptx");
}
