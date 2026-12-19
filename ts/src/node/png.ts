import type { PageSelector, RasterOptions } from "../audit.js";
import { assertLiveCompiledDocument } from "../runtime.js";
import type { CompiledDocument } from "../runtime.js";
import type { BaseDirOptions } from "./fonts.js";
import { persistOutputBytes, resolveOutputPath, splitBaseDirOption } from "./output.js";

export interface SavePngOptions extends RasterOptions, BaseDirOptions {}

/**
 * Renders a single page of `compiled` to deterministic PNG bytes and writes them to `outputPath`
 * (resolved relative to `options.baseDir ?? process.cwd()`), stripping `baseDir` before
 * forwarding `RasterOptions` to WASM, always disposing its temporary `RasterSession`, and
 * creating missing parent directories only after rendering succeeds.
 */
export function savePng(
  compiled: CompiledDocument,
  page: PageSelector,
  outputPath: string,
  options?: SavePngOptions,
): void {
  assertLiveCompiledDocument(compiled);
  const { baseDir, rest: rasterOptions } = splitBaseDirOption<RasterOptions>(
    options,
    "savePng options",
    () => ({}),
  );
  const resolvedPath = resolveOutputPath(outputPath, baseDir, "png");
  const session = compiled.rasterSession(rasterOptions);
  let bytes: Uint8Array;
  try {
    bytes = session.renderPng(page);
  } finally {
    session.dispose();
  }
  persistOutputBytes(outputPath, resolvedPath, bytes, "png");
}
