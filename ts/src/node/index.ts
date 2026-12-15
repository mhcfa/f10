import type { DocumentInput } from "../built.js";
import { compileWithFileResolver } from "../runtime.js";
import type { CompiledDocument, CompileOptions } from "../runtime.js";
import { readImageFileBytes } from "./images.js";
import { initNode } from "./wasm.js";

export { initNode } from "./wasm.js";
export { loadFontFile, loadFonts, withFallbackFonts } from "./fonts.js";
export type { BaseDirOptions, FallbackFontPaths, LoadFontsOptions } from "./fonts.js";
export { hydrateAssetManifest, loadImageFile } from "./images.js";
export { saveDebugPdf, savePdf } from "./pdf.js";
export type { SaveDebugPdfOptions } from "./pdf.js";
export { savePptx } from "./pptx.js";
export type { SavePptxOptions } from "./pptx.js";

export interface NodeCompileOptions extends CompileOptions {
  readonly baseDir?: string;
}

/**
 * Automatically initializes WASM in Node.js, hydrates `BuiltDocument.assets` (supporting both
 * `assetBytes` and disk `assetFile` entries relative to `options.baseDir ?? process.cwd()`), and
 * compiles the document deterministically with guaranteed cleanup of temporary WASM handles.
 */
export function compile(input: DocumentInput, options?: NodeCompileOptions): CompiledDocument {
  initNode();
  return compileWithFileResolver(input, options, (key, filePath) =>
    readImageFileBytes(key, filePath, options?.baseDir),
  );
}
