/// <reference lib="esnext.disposable" preserve="true" />

import * as wasm from "#f10-wasm";
import type {
  CompiledDocument as WasmCompiledDocument,
  FontSet as WasmFontSet,
  ImageAssets as WasmImageAssets,
  WasmContractInitInput,
} from "#f10-wasm";

import type {
  DebugPdfOptions,
  DocumentSummary,
  DocumentTargets,
  FontFaceInfo,
  MarkdownOptions,
  MarkdownView,
  PageSelector,
  PptxOptions,
  RasterFrame,
  RasterOptions,
} from "./audit.js";
import { BUILT_DOCUMENT_KEYS, isBuiltDocument, isGenuineUint8Array } from "./built.js";
import type { DocumentInput } from "./built.js";
import {
  decodeDiagnosticList,
  decodeDocumentSummary,
  decodeDocumentTargets,
  decodeFontFaceInfoList,
  isPositiveU32,
} from "./decode.js";
import type { Diagnostic } from "./diagnostics.js";
import {
  F10Error,
  describeError,
  formatUnknownValue,
  isF10Error,
  rehydrateF10Error,
} from "./errors.js";
import {
  assertAllowedKeys,
  assertPlainOptions,
  getOwnProperty,
  isPlainRecord,
  serializeDocumentValue,
  serializeFiniteJson,
} from "./validate.js";

export interface WasmResponseLike {
  readonly ok: boolean;
  readonly status: number;
  readonly statusText: string;
  readonly url: string;
  arrayBuffer(): Promise<ArrayBuffer>;
}

export interface WasmUrlLike {
  readonly href: string;
  toString(): string;
}

export type WasmSyncInitInput = ArrayBuffer | ArrayBufferView;
export type WasmInitInput = string | WasmUrlLike | WasmResponseLike | WasmSyncInitInput;

export interface CompileOptions {
  readonly fonts?: FontSet;
  readonly images?: ImageAssets;
}

let initialized = false;
let initPromise: Promise<void> | null = null;
let autoInitHook: (() => void) | null = null;

function wrapInitFailure(err: unknown): F10Error {
  if (isF10Error(err) && (err.code === "INIT_FAILED" || err.code === "INIT_IN_PROGRESS")) {
    return err;
  }
  const rehydrated = rehydrateF10Error(err);
  if (
    rehydrated !== undefined &&
    (rehydrated.code === "INIT_FAILED" || rehydrated.code === "INIT_IN_PROGRESS")
  ) {
    return rehydrated;
  }
  return new F10Error(
    "INIT_FAILED",
    `failed to initialize f10 WASM runtime: ${describeError(err)}`,
    { cause: err },
  );
}

/**
 * Internal hook allowing host entrypoints (e.g. Node conditional root export) to register lazy
 * synchronous WASM auto-initialization without pulling host imports into the browser bundle.
 *
 * @internal
 */
export function registerAutoInit(hook: () => void): void {
  autoInitHook = hook;
}

/**
 * Internal query returning `true` while an asynchronous `init()` call is currently in flight.
 *
 * @internal
 */
export function isInitPending(): boolean {
  return initPromise !== null;
}

function invokeAutoInit(hook: () => void): void {
  try {
    hook();
  } catch (err: unknown) {
    throw wrapInitFailure(err);
  }
  if (!initialized) {
    throw new F10Error(
      "INIT_FAILED",
      "f10 WASM runtime auto-initialization hook completed without initializing runtime",
    );
  }
}

function assertInitialized(): void {
  if (initialized) {
    return;
  }
  if (initPromise !== null) {
    throw new F10Error(
      "INIT_IN_PROGRESS",
      "f10 WASM runtime initialization is in progress; await init() before calling runtime APIs",
    );
  }
  if (autoInitHook !== null) {
    invokeAutoInit(autoInitHook);
    return;
  }
  throw new F10Error(
    "NOT_INITIALIZED",
    'f10 WASM runtime is not initialized; call init() or initSync() first (or use "f10-engine/node" in Node.js)',
  );
}

function isInstanceOfGlobal(value: object, globalName: string): boolean {
  const ctor: unknown = Reflect.get(globalThis, globalName);
  return typeof ctor === "function" && value instanceof ctor;
}

function isWasmResponseLike(value: WasmInitInput): value is WasmResponseLike {
  if (typeof value !== "object" || value === null) {
    return false;
  }
  return (
    typeof Reflect.get(value, "arrayBuffer") === "function" &&
    typeof Reflect.get(value, "ok") === "boolean"
  );
}

function isWasmUrlLike(value: WasmInitInput): value is WasmUrlLike {
  if (typeof value !== "object" || value === null) {
    return false;
  }
  return (
    !(value instanceof ArrayBuffer) &&
    !ArrayBuffer.isView(value) &&
    typeof Reflect.get(value, "href") === "string"
  );
}

/**
 * Rehydrates `f10-wasm` JS `Error` payloads (`name === "F10Error"`) into genuine TypeScript
 * `F10Error` instances preserving `code`, `message`, conditional own-property `astPath`, and `cause`.
 */
function rethrowWasmError(err: unknown): never {
  const rehydrated = rehydrateF10Error(err);
  if (rehydrated !== undefined) {
    throw rehydrated;
  }
  throw err;
}

/** @internal */
export function callWasm<T>(fn: () => T): T {
  try {
    return fn();
  } catch (err: unknown) {
    return rethrowWasmError(err);
  }
}

/** @internal */
export function serializeOptionsJson(options: unknown, context: string): string {
  return serializeFiniteJson(options, context, (num, astPath) => {
    const reason = Number.isNaN(num)
      ? "value (NaN) must be finite"
      : `value (${String(num)}) must be finite`;
    if (astPath.length > 0) {
      throw new F10Error("INVALID_VALUE", `invalid ${context} at \`${astPath}\`: ${reason}`, {
        astPath,
      });
    }
    throw new F10Error("INVALID_VALUE", `invalid ${context}: ${reason}`);
  });
}

async function runAsyncInit(source?: WasmInitInput): Promise<void> {
  if (source === undefined) {
    await wasm.default();
    return;
  }

  let resolved: WasmContractInitInput;
  if (isWasmResponseLike(source)) {
    if (isInstanceOfGlobal(source, "Response")) {
      resolved = source;
    } else {
      if (!source.ok) {
        throw new F10Error(
          "INIT_FAILED",
          `failed to fetch Wasm: ${source.status} ${source.statusText} fetching '${source.url}'`,
        );
      }
      resolved = await source.arrayBuffer();
    }
  } else if (isWasmUrlLike(source)) {
    resolved = isInstanceOfGlobal(source, "URL") ? source : source.href;
  } else {
    resolved = source;
  }

  await wasm.default({ module_or_path: resolved });
}

/**
 * Asynchronously initializes the `f10` WASM runtime. Safe to call repeatedly (idempotent).
 */
export function init(source?: WasmInitInput): Promise<void> {
  if (initialized) {
    return Promise.resolve();
  }
  if (initPromise !== null) {
    return initPromise;
  }
  if (source === undefined && autoInitHook !== null) {
    try {
      invokeAutoInit(autoInitHook);
    } catch (err: unknown) {
      return Promise.reject(wrapInitFailure(err));
    }
    return Promise.resolve();
  }
  const pending = Promise.resolve()
    .then(() => runAsyncInit(source))
    .then(
      () => {
        initialized = true;
        initPromise = null;
      },
      (err: unknown) => {
        initPromise = null;
        throw wrapInitFailure(err);
      },
    );
  initPromise = pending;
  return pending;
}

/**
 * Synchronously initializes the `f10` WASM runtime from raw `.wasm` bytes. Safe to call repeatedly.
 * Throws `F10Error("INIT_IN_PROGRESS")` if an asynchronous `init()` call is currently in progress.
 */
export function initSync(source: WasmSyncInitInput): void {
  if (initialized) {
    return;
  }
  if (initPromise !== null) {
    throw new F10Error(
      "INIT_IN_PROGRESS",
      "cannot call initSync() while async init() is in progress; await init() or initialize synchronously before calling init()",
    );
  }
  try {
    wasm.initSync({ module: source });
  } catch (err: unknown) {
    throw wrapInitFailure(err);
  }
  initialized = true;
}

/**
 * Returns `true` once `init()` or `initSync()` has successfully initialized the WASM runtime.
 */
export function isInitialized(): boolean {
  return initialized;
}

/**
 * Returns `true` when the active WASM build includes the bundled Latin font set.
 */
export function hasBundledFonts(): boolean {
  assertInitialized();
  return callWasm(() => wasm.hasBundledFonts());
}

/**
 * Returns `true` when the active WASM build supports PPTX emission.
 */
export function hasPptxSupport(): boolean {
  assertInitialized();
  return callWasm(() => wasm.hasPptxSupport());
}

/**
 * Returns `true` when the active WASM build supports pure-Rust frame/PNG rasterization.
 */
export function hasRasterSupport(): boolean {
  assertInitialized();
  return callWasm(() => wasm.hasRasterSupport());
}

/**
 * Returns `true` when the active WASM build supports SVG image assets.
 */
export function hasSvgSupport(): boolean {
  assertInitialized();
  return callWasm(() => wasm.hasSvgSupport());
}

function validateFormatArgs(value: unknown, format: unknown): void {
  if (typeof value !== "number") {
    throw new F10Error("INVALID_VALUE", "format value must be a number");
  }
  if (format !== undefined && typeof format !== "string") {
    throw new F10Error("INVALID_VALUE", "format specifier must be a string when provided");
  }
}

/**
 * Formats a finite number using `f10-core`'s canonical `ValueFormatSpec` syntax.
 * When `format` is omitted, defaults to grouped minimal decimals.
 */
export function formatNumber(value: number, format?: string): string {
  assertInitialized();
  validateFormatArgs(value, format);
  return callWasm(() => wasm.formatNumber(value, format));
}

/**
 * Formats a finite number as a signed delta (`+` on positive, spec sign on negative, unsigned zero)
 * using `f10-core`'s canonical `ValueFormatSpec` syntax.
 */
export function formatSignedDelta(value: number, format?: string): string {
  assertInitialized();
  validateFormatArgs(value, format);
  return callWasm(() => wasm.formatSignedDelta(value, format));
}

/**
 * Immutable snapshot of the bundled-Latin flag and registered font blobs in a `FontSet`.
 *
 * @internal
 */
export interface FontSetSnapshot {
  readonly bundledLatin: boolean;
  readonly blobs: readonly Uint8Array[];
}

let unwrapFontSet = (_fonts: FontSet): WasmFontSet => {
  throw new Error("FontSet unwrapper not initialized");
};

let extractFontSetSnapshot = (_fonts: FontSet): FontSetSnapshot => {
  throw new Error("FontSet snapshot extractor not initialized");
};

/**
 * Reusable, hermetic in-memory font registry backed by `f10-wasm`.
 */
export class FontSet implements Disposable {
  static #pendingInit: {
    readonly raw: WasmFontSet;
    readonly bundledLatin: boolean;
    readonly bundledBlobCount: number;
  } | null = null;
  #raw: WasmFontSet | null;
  #bundledLatin: boolean;
  #bundledBlobCount: number;

  static {
    unwrapFontSet = (fonts: FontSet): WasmFontSet => fonts.#requireRaw();
    extractFontSetSnapshot = (fonts: FontSet): FontSetSnapshot => fonts.#snapshot();
  }

  constructor() {
    if (FontSet.#pendingInit !== null) {
      this.#raw = FontSet.#pendingInit.raw;
      this.#bundledLatin = FontSet.#pendingInit.bundledLatin;
      this.#bundledBlobCount = FontSet.#pendingInit.bundledBlobCount;
      FontSet.#pendingInit = null;
      return;
    }
    assertInitialized();
    this.#raw = callWasm(() => new wasm.FontSet());
    this.#bundledLatin = false;
    this.#bundledBlobCount = 0;
  }

  static withBundledLatin(): FontSet {
    assertInitialized();
    const factory = wasm.FontSet.withBundledLatin;
    if (!wasm.hasBundledFonts() || typeof factory !== "function") {
      throw new F10Error(
        "INVALID_FONT",
        "bundled Latin fonts are not included in this f10 WASM build",
      );
    }
    const raw = callWasm(() => Reflect.apply(factory, wasm.FontSet, []));
    try {
      const bundledBlobCount = callWasm(() => raw.blobCount());
      FontSet.#pendingInit = { raw, bundledLatin: true, bundledBlobCount };
      return new FontSet();
    } catch (err: unknown) {
      raw.free();
      throw err;
    } finally {
      FontSet.#pendingInit = null;
    }
  }

  get disposed(): boolean {
    return this.#raw === null;
  }

  dispose(): void {
    const raw = this.#raw;
    if (raw === null) {
      return;
    }
    this.#raw = null;
    this.#bundledLatin = false;
    this.#bundledBlobCount = 0;
    raw.free();
  }

  [Symbol.dispose](): void {
    this.dispose();
  }

  #requireRaw(): WasmFontSet {
    if (this.#raw === null) {
      throw new F10Error("HANDLE_DISPOSED", "FontSet handle has been disposed");
    }
    return this.#raw;
  }

  #snapshot(): FontSetSnapshot {
    const raw = this.#requireRaw();
    const totalBlobs = callWasm(() => raw.blobCount());
    const blobs: Uint8Array[] = [];
    for (let i = this.#bundledBlobCount; i < totalBlobs; i += 1) {
      const bytes = callWasm(() => raw.blobBytes(i));
      if (bytes === undefined) {
        throw new F10Error(
          "INVALID_FONT",
          `missing font blob at index ${i} during FontSet snapshot`,
        );
      }
      blobs.push(bytes);
    }
    return {
      bundledLatin: this.#bundledLatin,
      blobs,
    };
  }

  register(bytes: Uint8Array): readonly FontFaceInfo[] {
    const raw = this.#requireRaw();
    const json = callWasm(() => raw.register(bytes));
    return decodeFontFaceInfoList(json);
  }

  blobCount(): number {
    const raw = this.#requireRaw();
    return callWasm(() => raw.blobCount());
  }

  faceCount(): number {
    const raw = this.#requireRaw();
    return callWasm(() => raw.faceCount());
  }

  hasFamily(name: string): boolean {
    const raw = this.#requireRaw();
    return callWasm(() => raw.hasFamily(name));
  }

  familyNames(): readonly string[] {
    const raw = this.#requireRaw();
    return Object.freeze([...callWasm(() => raw.familyNames())]);
  }

  faces(): readonly FontFaceInfo[] {
    const raw = this.#requireRaw();
    const json = callWasm(() => raw.faces());
    return decodeFontFaceInfoList(json);
  }
}

let unwrapImageAssets = (_images: ImageAssets): WasmImageAssets => {
  throw new Error("ImageAssets unwrapper not initialized");
};

let extractImageAssetsSnapshot = (
  _images: ImageAssets,
): readonly (readonly [string, Uint8Array])[] => {
  throw new Error("ImageAssets snapshot extractor not initialized");
};

/**
 * Per-compile in-memory binary image asset bundle backed by `f10-wasm`.
 */
export class ImageAssets implements Disposable {
  #raw: WasmImageAssets | null;

  static {
    unwrapImageAssets = (images: ImageAssets): WasmImageAssets => images.#requireRaw();
    extractImageAssetsSnapshot = (
      images: ImageAssets,
    ): readonly (readonly [string, Uint8Array])[] => images.#snapshot();
  }

  constructor() {
    assertInitialized();
    this.#raw = callWasm(() => new wasm.ImageAssets());
  }

  get disposed(): boolean {
    return this.#raw === null;
  }

  dispose(): void {
    const raw = this.#raw;
    if (raw === null) {
      return;
    }
    this.#raw = null;
    raw.free();
  }

  [Symbol.dispose](): void {
    this.dispose();
  }

  #requireRaw(): WasmImageAssets {
    if (this.#raw === null) {
      throw new F10Error("HANDLE_DISPOSED", "ImageAssets handle has been disposed");
    }
    return this.#raw;
  }

  #snapshot(): readonly (readonly [string, Uint8Array])[] {
    const raw = this.#requireRaw();
    const keys = callWasm(() => raw.keys());
    const out: (readonly [string, Uint8Array])[] = [];
    for (const key of keys) {
      const bytes = callWasm(() => raw.get(key));
      if (bytes === undefined) {
        throw new F10Error(
          "INVALID_IMAGE_ASSET",
          `missing image asset "${key}" during ImageAssets snapshot`,
        );
      }
      out.push([key, bytes]);
    }
    return out;
  }

  insert(key: string, bytes: Uint8Array): void {
    const raw = this.#requireRaw();
    callWasm(() => {
      raw.insert(key, bytes);
    });
  }

  len(): number {
    const raw = this.#requireRaw();
    return callWasm(() => raw.len());
  }

  isEmpty(): boolean {
    const raw = this.#requireRaw();
    return callWasm(() => raw.isEmpty());
  }

  containsKey(key: string): boolean {
    const raw = this.#requireRaw();
    return callWasm(() => raw.containsKey(key));
  }

  keys(): readonly string[] {
    const raw = this.#requireRaw();
    return Object.freeze([...callWasm(() => raw.keys())]);
  }
}

let makeCompiledDocument = (_raw: WasmCompiledDocument): CompiledDocument => {
  throw new Error("CompiledDocument factory not initialized");
};

let unwrapCompiledDocumentRaw = (_doc: CompiledDocument): WasmCompiledDocument => {
  throw new Error("CompiledDocument unwrapper not initialized");
};

/**
 * Internal unwrapper bridging `CompiledDocument` into sibling subpaths (`f10-engine/video`,
 * `f10-engine/node`) while preserving JS private-field brand and disposal checks.
 *
 * @internal
 */
export function unwrapCompiledDocument(doc: CompiledDocument): WasmCompiledDocument {
  return unwrapCompiledDocumentRaw(doc);
}

/**
 * Opaque compiled document handle exposing Pass 3 layout/glyph/chart diagnostics, audit summaries,
 * semantic target inventories, Markdown layout maps, strict `emitPdf()` / `emitPptx()` /
 * `emitPng()` / `emitFrame()`, and permissive `emitDebugPdf()`.
 */
export class CompiledDocument implements Disposable {
  #raw: WasmCompiledDocument | null;
  #diagnostics: readonly Diagnostic[] | null = null;
  #summary: DocumentSummary | null = null;
  #targets: DocumentTargets | null = null;

  static {
    makeCompiledDocument = (raw: WasmCompiledDocument): CompiledDocument =>
      new CompiledDocument(raw);
    unwrapCompiledDocumentRaw = (doc: CompiledDocument): WasmCompiledDocument => doc.#requireRaw();
  }

  private constructor(raw: WasmCompiledDocument) {
    this.#raw = raw;
  }

  get disposed(): boolean {
    return this.#raw === null;
  }

  dispose(): void {
    const raw = this.#raw;
    if (raw === null) {
      return;
    }
    this.#raw = null;
    this.#diagnostics = null;
    this.#summary = null;
    this.#targets = null;
    raw.free();
  }

  [Symbol.dispose](): void {
    this.dispose();
  }

  #requireRaw(): WasmCompiledDocument {
    if (this.#raw === null) {
      throw new F10Error("HANDLE_DISPOSED", "CompiledDocument handle has been disposed");
    }
    return this.#raw;
  }

  diagnostics(): readonly Diagnostic[] {
    const raw = this.#requireRaw();
    if (this.#diagnostics === null) {
      const json = callWasm(() => raw.diagnostics());
      this.#diagnostics = decodeDiagnosticList(json);
    }
    return this.#diagnostics;
  }

  hasErrors(): boolean {
    return this.diagnostics().some((diag) => diag.severity === "error");
  }

  summary(): DocumentSummary {
    const raw = this.#requireRaw();
    if (this.#summary === null) {
      const json = callWasm(() => raw.summary());
      this.#summary = decodeDocumentSummary(json);
    }
    return this.#summary;
  }

  targets(): DocumentTargets {
    const raw = this.#requireRaw();
    if (this.#targets === null) {
      const json = callWasm(() => raw.targets());
      this.#targets = decodeDocumentTargets(json);
    }
    return this.#targets;
  }

  toMarkdown(view: MarkdownView = "layout", options?: MarkdownOptions): string {
    const raw = this.#requireRaw();
    const optionsJson =
      options !== undefined ? serializeOptionsJson(options, "markdown options") : undefined;
    return callWasm(() => raw.toMarkdown(view, optionsJson));
  }

  emitPdf(): Uint8Array {
    const raw = this.#requireRaw();
    return callWasm(() => raw.emitPdf());
  }

  emitDebugPdf(options?: DebugPdfOptions): Uint8Array {
    const raw = this.#requireRaw();
    const optionsJson =
      options !== undefined ? serializeOptionsJson(options, "debug PDF options") : undefined;
    return callWasm(() => raw.emitDebugPdf(optionsJson));
  }

  emitPptx(options?: PptxOptions): Uint8Array {
    const raw = this.#requireRaw();
    const optionsJson =
      options !== undefined ? serializeOptionsJson(options, "PPTX options") : undefined;
    return callWasm(() => raw.emitPptx(optionsJson));
  }

  emitPng(page: PageSelector, options?: RasterOptions): Uint8Array {
    const raw = this.#requireRaw();
    const optionsJson =
      options !== undefined ? serializeOptionsJson(options, "raster options") : undefined;
    const session = callWasm(() => raw.rasterSession(optionsJson));
    try {
      const pageJson = serializeOptionsJson(page, "page selector");
      return callWasm(() => session.renderPng(pageJson));
    } finally {
      session.free();
    }
  }

  emitFrame(page: PageSelector, options?: RasterOptions): RasterFrame {
    const raw = this.#requireRaw();
    const optionsJson =
      options !== undefined ? serializeOptionsJson(options, "raster options") : undefined;
    const session = callWasm(() => raw.rasterSession(optionsJson));
    try {
      const pageJson = serializeOptionsJson(page, "page selector");
      const data = callWasm(() => session.renderFrame(pageJson));
      const width = callWasm(() => session.lastFrameWidth());
      const height = callWasm(() => session.lastFrameHeight());
      if (!isPositiveU32(width) || !isPositiveU32(height)) {
        throw new F10Error(
          "RASTER_EMIT_FAILED",
          "WASM raster session returned invalid frame dimensions",
        );
      }
      return Object.freeze({ width, height, data });
    } finally {
      session.free();
    }
  }
}

/** Internal liveness and identity check for `f10-engine/node` host loaders before disk I/O. */
export function assertLiveFontSet(fonts: FontSet): void {
  unwrapFontSet(fonts);
}

/** Internal liveness and identity check for `f10-engine/node` host loaders before disk I/O. */
export function assertLiveImageAssets(images: ImageAssets): void {
  unwrapImageAssets(images);
}

/** Internal liveness and identity check for `f10-engine/node` output save helpers before disk I/O. */
export function assertLiveCompiledDocument(compiled: CompiledDocument): void {
  unwrapCompiledDocument(compiled);
}

/**
 * Internal snapshot helper returning independent `Uint8Array` copies of registered font blobs
 * and bundled-Latin flag from a live `FontSet` so Node worker threads can reconstruct it.
 *
 * @internal
 */
export function snapshotFontSet(fonts: FontSet): FontSetSnapshot {
  if (!(fonts instanceof FontSet)) {
    throw new F10Error("INVALID_VALUE", "snapshotFontSet expects a FontSet instance");
  }
  return extractFontSetSnapshot(fonts);
}

/**
 * Internal snapshot helper returning insertion-ordered `[key, Uint8Array]` copies from a live
 * `ImageAssets` handle so Node worker threads can reconstruct identical image bundles.
 *
 * @internal
 */
export function snapshotImageAssets(
  images: ImageAssets,
): readonly (readonly [string, Uint8Array])[] {
  if (!(images instanceof ImageAssets)) {
    throw new F10Error("INVALID_VALUE", "snapshotImageAssets expects an ImageAssets instance");
  }
  return extractImageAssetsSnapshot(images);
}

/**
 * Internal compiler entrypoint accepting pre-serialized canonical `DocumentSpec` JSON directly
 * against live `FontSet` and `ImageAssets` handles without redundant JS re-validation.
 *
 * @internal
 */
export function compileSpecJson(
  specJson: string,
  fonts: FontSet,
  images: ImageAssets,
): CompiledDocument {
  assertInitialized();
  if (typeof specJson !== "string") {
    throw new F10Error("INVALID_VALUE", "compileSpecJson specJson must be a string");
  }
  if (!(fonts instanceof FontSet)) {
    throw new F10Error("INVALID_VALUE", "compileSpecJson fonts must be a FontSet instance");
  }
  if (!(images instanceof ImageAssets)) {
    throw new F10Error("INVALID_VALUE", "compileSpecJson images must be an ImageAssets instance");
  }
  const rawDoc = callWasm(() =>
    wasm.compile(specJson, unwrapFontSet(fonts), unwrapImageAssets(images)),
  );
  return makeCompiledDocument(rawDoc);
}

export type FileAssetResolver = (key: string, filePath: string) => Uint8Array;

/**
 * Host resolver seam translating `BuiltDocument.fonts` disk entries (`file` / `dir`) into raw
 * font byte blobs.
 *
 * @internal
 */
export interface FontSourceResolver {
  readonly resolveFile: (filePath: string) => Uint8Array;
  readonly resolveDir: (dirPath: string) => readonly Uint8Array[];
}

/**
 * Validated extraction of a `DocumentSpec` or `BuiltDocument` envelope shared across
 * `compileWithFileResolver()`, `renderVideoInput()`, and CLI document preparation.
 *
 * @internal
 */
export interface ExtractedDocumentInput {
  readonly isBuilt: boolean;
  readonly spec: unknown;
  readonly assets: object | undefined;
  readonly fonts: readonly unknown[] | undefined;
  readonly bundledLatin: boolean | undefined;
}

/**
 * Programmatic conflict flags passed to `extractBuiltDocumentInput()`.
 *
 * @internal
 */
export interface ExtractDocumentConflictOptions {
  readonly hasFontsOption?: boolean;
  readonly hasImagesOption?: boolean;
}

function rejectBrowserFileAsset(key: string, filePath: string): never {
  throw new F10Error(
    "INVALID_VALUE",
    `asset "${key}" uses file source (${filePath}), which is unsupported in browser-safe f10-engine compile(); use assetBytes() or "f10-engine/node" compile()`,
  );
}

const REJECT_BROWSER_FONT_SOURCE_RESOLVER: FontSourceResolver = {
  resolveFile(filePath: string): never {
    throw new F10Error(
      "INVALID_VALUE",
      `font source uses file path (${filePath}), which is unsupported in browser-safe f10-engine compile(); use assetBytes() or "f10-engine/node" compile()`,
    );
  },
  resolveDir(dirPath: string): never {
    throw new F10Error(
      "INVALID_VALUE",
      `font source uses dir path (${dirPath}), which is unsupported in browser-safe f10-engine compile(); use assetBytes() or "f10-engine/node" compile()`,
    );
  },
};

const COMPILE_OPTION_KEYS: ReadonlySet<string> = new Set(["fonts", "images"]);
const ASSET_BYTES_KEYS: ReadonlySet<string> = new Set(["type", "bytes"]);
const ASSET_FILE_KEYS: ReadonlySet<string> = new Set(["type", "path"]);

/**
 * Internal shared `BuiltDocument` extractor and programmatic conflict guard used by
 * `compileWithFileResolver()`, `renderVideoInput()`, and CLI hydration.
 *
 * @internal
 */
export function extractBuiltDocumentInput(
  input: unknown,
  conflicts?: ExtractDocumentConflictOptions,
): ExtractedDocumentInput {
  if (!isBuiltDocument(input)) {
    return {
      isBuilt: false,
      spec: input,
      assets: undefined,
      fonts: undefined,
      bundledLatin: undefined,
    };
  }

  assertAllowedKeys(input, BUILT_DOCUMENT_KEYS, "BuiltDocument");
  const spec: unknown = input.spec;

  let assets: object | undefined;
  const rawAssets = getOwnProperty(input, "assets");
  if (rawAssets !== undefined) {
    if (!isPlainRecord(rawAssets)) {
      throw new F10Error("INVALID_VALUE", "BuiltDocument.assets must be an object");
    }
    const hasAssets = Object.entries(rawAssets).some(([, source]) => source !== undefined);
    if (hasAssets) {
      if (conflicts?.hasImagesOption === true) {
        throw new F10Error(
          "INVALID_VALUE",
          "cannot combine non-empty BuiltDocument.assets with options.images; supply image assets via only one path",
        );
      }
      assets = rawAssets;
    }
  }

  let fonts: readonly unknown[] | undefined;
  const rawFonts = getOwnProperty(input, "fonts");
  if (rawFonts !== undefined) {
    if (!Array.isArray(rawFonts)) {
      throw new F10Error("INVALID_VALUE", "BuiltDocument.fonts must be an array");
    }
    const denseFonts: unknown[] = [];
    for (let i = 0; i < rawFonts.length; i += 1) {
      if (!Object.hasOwn(rawFonts, i)) {
        throw new F10Error("INVALID_VALUE", `BuiltDocument.fonts[${i}] must not be a sparse hole`);
      }
      const entry: unknown = rawFonts[i];
      if (entry === undefined) {
        throw new F10Error("INVALID_VALUE", `BuiltDocument.fonts[${i}] must not be undefined`);
      }
      denseFonts.push(entry);
    }
    if (denseFonts.length > 0) {
      fonts = denseFonts;
    }
  }

  let bundledLatin: boolean | undefined;
  const rawBundledLatin = getOwnProperty(input, "bundledLatin");
  if (rawBundledLatin !== undefined) {
    if (typeof rawBundledLatin !== "boolean") {
      throw new F10Error("INVALID_VALUE", "BuiltDocument.bundledLatin must be a boolean");
    }
    bundledLatin = rawBundledLatin;
  }

  if ((fonts !== undefined || bundledLatin !== undefined) && conflicts?.hasFontsOption === true) {
    throw new F10Error(
      "INVALID_VALUE",
      "cannot combine BuiltDocument.fonts or BuiltDocument.bundledLatin with options.fonts; supply fonts via only one path",
    );
  }

  return {
    isBuilt: true,
    spec,
    assets,
    fonts,
    bundledLatin,
  };
}

/**
 * Internal canonical `FontSource[]` validator/resolver shared across browser-safe `compile()`,
 * `f10-engine/node` `compile()`, `renderVideoInput()`, and CLI hydration.
 *
 * @internal
 */
export function resolveFontSourceEntries(
  sources: readonly unknown[],
  resolver: FontSourceResolver,
  context = "BuiltDocument.fonts",
): readonly Uint8Array[] {
  const blobs: Uint8Array[] = [];
  for (let i = 0; i < sources.length; i += 1) {
    if (!Object.hasOwn(sources, i)) {
      throw new F10Error("INVALID_VALUE", `${context}[${i}] must not be a sparse hole`);
    }
    const rawSource: unknown = sources[i];
    if (!isPlainRecord(rawSource)) {
      throw new F10Error(
        "INVALID_VALUE",
        `invalid font source at ${context}[${i}]: expected object`,
      );
    }
    const sourceType = getOwnProperty(rawSource, "type");
    if (sourceType === "bytes") {
      assertAllowedKeys(rawSource, ASSET_BYTES_KEYS, `${context}[${i}] bytes source`);
      const rawBytes = getOwnProperty(rawSource, "bytes");
      if (!isGenuineUint8Array(rawBytes)) {
        throw new F10Error("INVALID_VALUE", `${context}[${i}] bytes must be a valid Uint8Array`);
      }
      blobs.push(rawBytes);
    } else if (sourceType === "file") {
      assertAllowedKeys(rawSource, ASSET_FILE_KEYS, `${context}[${i}] file source`);
      const rawPath = getOwnProperty(rawSource, "path");
      if (typeof rawPath !== "string") {
        throw new F10Error("INVALID_VALUE", `${context}[${i}] file source path must be a string`);
      }
      blobs.push(resolver.resolveFile(rawPath));
    } else if (sourceType === "dir") {
      assertAllowedKeys(rawSource, ASSET_FILE_KEYS, `${context}[${i}] dir source`);
      const rawPath = getOwnProperty(rawSource, "path");
      if (typeof rawPath !== "string") {
        throw new F10Error("INVALID_VALUE", `${context}[${i}] dir source path must be a string`);
      }
      blobs.push(...resolver.resolveDir(rawPath));
    } else {
      throw new F10Error(
        "INVALID_VALUE",
        `invalid font source at ${context}[${i}]: unsupported type "${formatUnknownValue(sourceType)}"`,
      );
    }
  }
  return blobs;
}

/**
 * Internal canonical `AssetManifest` validator/resolver shared across browser-safe `compile()`,
 * `f10-engine/node` `compile()`, and `hydrateAssetManifest()`.
 */
export function resolveAssetManifestEntries(
  manifest: unknown,
  resolveFile: FileAssetResolver,
  context = "AssetManifest",
): readonly (readonly [string, Uint8Array])[] {
  if (!isPlainRecord(manifest)) {
    throw new F10Error("INVALID_VALUE", `${context} must be an object`);
  }

  const entries: (readonly [string, Uint8Array])[] = [];
  for (const [key, rawSource] of Object.entries(manifest)) {
    if (rawSource === undefined) {
      continue;
    }
    if (!isPlainRecord(rawSource)) {
      throw new F10Error("INVALID_VALUE", `invalid asset source for "${key}": expected object`);
    }
    const sourceType = getOwnProperty(rawSource, "type");
    if (sourceType === "bytes") {
      assertAllowedKeys(rawSource, ASSET_BYTES_KEYS, `asset "${key}" bytes source`);
      const rawBytes = getOwnProperty(rawSource, "bytes");
      if (!isGenuineUint8Array(rawBytes)) {
        throw new F10Error("INVALID_VALUE", `asset "${key}" bytes must be a valid Uint8Array`);
      }
      entries.push([key, rawBytes]);
    } else if (sourceType === "file") {
      assertAllowedKeys(rawSource, ASSET_FILE_KEYS, `asset "${key}" file source`);
      const rawPath = getOwnProperty(rawSource, "path");
      if (typeof rawPath !== "string") {
        throw new F10Error("INVALID_VALUE", `asset "${key}" file source path must be a string`);
      }
      entries.push([key, resolveFile(key, rawPath)]);
    } else {
      throw new F10Error(
        "INVALID_VALUE",
        `invalid asset source for "${key}": unsupported type "${formatUnknownValue(sourceType)}"`,
      );
    }
  }

  return entries;
}

/**
 * Internal unified compile pipeline shared by browser-safe `f10-engine` and Node `f10-engine/node`.
 */
export function compileWithFileResolver(
  input: unknown,
  options: CompileOptions | undefined,
  resolveFile: FileAssetResolver,
  resolveFonts: FontSourceResolver = REJECT_BROWSER_FONT_SOURCE_RESOLVER,
): CompiledDocument {
  assertInitialized();

  const validatedOptions = assertPlainOptions(options, "compile options", COMPILE_OPTION_KEYS);
  const fontsOpt =
    validatedOptions !== undefined && Object.hasOwn(validatedOptions, "fonts")
      ? options?.fonts
      : undefined;
  const imagesOpt =
    validatedOptions !== undefined && Object.hasOwn(validatedOptions, "images")
      ? options?.images
      : undefined;

  if (fontsOpt !== undefined) {
    unwrapFontSet(fontsOpt);
  }
  if (imagesOpt !== undefined) {
    unwrapImageAssets(imagesOpt);
  }

  const extracted = extractBuiltDocumentInput(input, {
    hasFontsOption: fontsOpt !== undefined,
    hasImagesOption: imagesOpt !== undefined,
  });

  const specJson = serializeDocumentValue(extracted.spec);
  const resolvedFonts =
    extracted.fonts !== undefined
      ? resolveFontSourceEntries(extracted.fonts, resolveFonts, "BuiltDocument.fonts")
      : undefined;
  const resolvedAssets =
    extracted.assets !== undefined
      ? resolveAssetManifestEntries(extracted.assets, resolveFile, "BuiltDocument.assets")
      : undefined;

  let ownedFonts: FontSet | null = null;
  let ownedImages: ImageAssets | null = null;
  try {
    let fonts: FontSet;
    if (fontsOpt !== undefined) {
      fonts = fontsOpt;
    } else {
      const useBundledLatin = extracted.bundledLatin ?? true;
      ownedFonts = useBundledLatin ? FontSet.withBundledLatin() : new FontSet();
      if (resolvedFonts !== undefined) {
        for (const bytes of resolvedFonts) {
          ownedFonts.register(bytes);
        }
      }
      fonts = ownedFonts;
    }

    let images: ImageAssets;
    if (imagesOpt !== undefined) {
      images = imagesOpt;
    } else {
      ownedImages = new ImageAssets();
      if (resolvedAssets !== undefined) {
        for (const [key, bytes] of resolvedAssets) {
          ownedImages.insert(key, bytes);
        }
      }
      images = ownedImages;
    }

    const rawDoc = callWasm(() =>
      wasm.compile(specJson, unwrapFontSet(fonts), unwrapImageAssets(images)),
    );
    return makeCompiledDocument(rawDoc);
  } finally {
    ownedImages?.dispose();
    ownedFonts?.dispose();
  }
}

/**
 * Compiles a canonical `DocumentSpec` or `BuiltDocument` against hermetic fonts and images.
 *
 * Browser-safe: accepts `assetBytes` entries in `BuiltDocument.assets` and `BuiltDocument.fonts`
 * (and `BuiltDocument.bundledLatin`), rejecting disk `assetFile` / `fontDir` entries or combining
 * `BuiltDocument` assets/fonts with `options.images` / `options.fonts`.
 */
export function compile(input: DocumentInput, options?: CompileOptions): CompiledDocument {
  return compileWithFileResolver(input, options, rejectBrowserFileAsset);
}
