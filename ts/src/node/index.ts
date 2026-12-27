import type { DocumentInput } from "../built.js";
import { compileWithFileResolver } from "../runtime.js";
import type { CompiledDocument, CompileOptions, FontSet, ImageAssets } from "../runtime.js";
import { assertOptionalBaseDir, assertPlainOptions, getOwnProperty } from "../validate.js";
import { createNodeFontSourceResolver } from "./fonts.js";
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
export { savePng } from "./png.js";
export type { SavePngOptions } from "./png.js";

export interface NodeCompileOptions extends CompileOptions {
  readonly baseDir?: string;
}

const NODE_COMPILE_OPTION_KEYS: ReadonlySet<string> = new Set(["fonts", "images", "baseDir"]);

/**
 * Automatically initializes WASM in Node.js, hydrates `BuiltDocument.assets` and
 * `BuiltDocument.fonts` (supporting `assetBytes`, disk `assetFile`, and `fontDir` entries
 * relative to `options.baseDir ?? process.cwd()`, plus `BuiltDocument.bundledLatin`), and compiles
 * the document deterministically with guaranteed cleanup of temporary WASM handles.
 */
export function compile(input: DocumentInput, options?: NodeCompileOptions): CompiledDocument {
  initNode();
  const validatedOptions = assertPlainOptions(options, "compile options", NODE_COMPILE_OPTION_KEYS);
  const baseDir =
    validatedOptions !== undefined
      ? assertOptionalBaseDir(getOwnProperty(validatedOptions, "baseDir"))
      : undefined;

  let runtimeOptions: CompileOptions | undefined;
  if (validatedOptions !== undefined) {
    const stripped: { fonts?: FontSet; images?: ImageAssets } = {};
    if (Object.hasOwn(validatedOptions, "fonts") && options?.fonts !== undefined) {
      stripped.fonts = options.fonts;
    }
    if (Object.hasOwn(validatedOptions, "images") && options?.images !== undefined) {
      stripped.images = options.images;
    }
    runtimeOptions = stripped;
  }

  return compileWithFileResolver(
    input,
    runtimeOptions,
    (key, filePath) => readImageFileBytes(key, filePath, baseDir),
    createNodeFontSourceResolver(baseDir),
  );
}
