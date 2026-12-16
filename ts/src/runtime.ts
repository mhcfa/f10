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
  FontAxisInfo,
  FontFaceInfo,
  FontSlant,
  MarkdownOptions,
  MarkdownView,
  PageSummary,
  PptxOptions,
} from "./audit.js";
import { BUILT_DOCUMENT_KEYS, isBuiltDocument, isGenuineUint8Array } from "./built.js";
import type { DocumentInput } from "./built.js";
import { isDiagnosticCode } from "./diagnostics.js";
import type { Diagnostic, DiagnosticCode, Severity } from "./diagnostics.js";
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

const MAX_U32 = 0xffff_ffff;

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

function isNonNegativeInt(value: unknown): value is number {
  return typeof value === "number" && Number.isInteger(value) && value >= 0;
}

function isPositiveU32(value: unknown): value is number {
  return typeof value === "number" && Number.isInteger(value) && value >= 1 && value <= MAX_U32;
}

function isU32(value: unknown): value is number {
  return typeof value === "number" && Number.isInteger(value) && value >= 0 && value <= MAX_U32;
}

function isFontSlant(value: unknown): value is FontSlant {
  return value === "normal" || value === "italic" || value === "oblique";
}

function isSeverity(value: unknown): value is Severity {
  return value === "error" || value === "warning";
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

function callWasm<T>(fn: () => T): T {
  try {
    return fn();
  } catch (err: unknown) {
    return rethrowWasmError(err);
  }
}

function parseJson(raw: string, context: string): unknown {
  try {
    const parsed: unknown = JSON.parse(raw);
    return parsed;
  } catch (err: unknown) {
    throw new F10Error("INVALID_JSON", `failed to parse ${context} JSON`, { cause: err });
  }
}

function serializeOptionsJson(options: unknown, context: string): string {
  try {
    const json = JSON.stringify(options);
    if (typeof json !== "string") {
      throw new F10Error("INVALID_JSON", `failed to serialize ${context} JSON`);
    }
    return json;
  } catch (err: unknown) {
    if (isF10Error(err)) {
      throw err;
    }
    throw new F10Error("INVALID_JSON", `failed to serialize ${context} JSON`, { cause: err });
  }
}

function isPrintableAsciiTag(value: unknown): value is string {
  if (typeof value !== "string" || value.length !== 4) {
    return false;
  }
  for (let i = 0; i < 4; i += 1) {
    const code = value.charCodeAt(i);
    if (code < 0x20 || code > 0x7e) {
      return false;
    }
  }
  return true;
}

function normalizeZero(value: number): number {
  return value === 0 ? 0 : value;
}

function decodeFontAxisInfoList(rawAxes: unknown, faceIdx: number): readonly FontAxisInfo[] {
  if (!Array.isArray(rawAxes) || rawAxes.length === 0) {
    throw new F10Error("INVALID_JSON", `malformed FontFaceInfo.axes at index ${faceIdx}`);
  }
  const seenTags = new Set<string>();
  const axes: FontAxisInfo[] = [];
  for (let axisIdx = 0; axisIdx < rawAxes.length; axisIdx += 1) {
    const rawAxis: unknown = rawAxes[axisIdx];
    if (!isPlainRecord(rawAxis)) {
      throw new F10Error(
        "INVALID_JSON",
        `expected object at font faces[${faceIdx}].axes[${axisIdx}]`,
      );
    }
    const tag: unknown = Reflect.get(rawAxis, "tag");
    const min: unknown = Reflect.get(rawAxis, "min");
    const defaultVal: unknown = Reflect.get(rawAxis, "default");
    const max: unknown = Reflect.get(rawAxis, "max");
    if (
      !isPrintableAsciiTag(tag) ||
      seenTags.has(tag) ||
      typeof min !== "number" ||
      !Number.isFinite(min) ||
      typeof defaultVal !== "number" ||
      !Number.isFinite(defaultVal) ||
      typeof max !== "number" ||
      !Number.isFinite(max) ||
      min > defaultVal ||
      defaultVal > max
    ) {
      throw new F10Error(
        "INVALID_JSON",
        `malformed FontAxisInfo at font faces[${faceIdx}].axes[${axisIdx}]`,
      );
    }
    seenTags.add(tag);
    axes.push(
      Object.freeze({
        tag,
        min: normalizeZero(min),
        default: normalizeZero(defaultVal),
        max: normalizeZero(max),
      }),
    );
  }
  return Object.freeze(axes);
}

/**
 * Internal helper decoding serialized `FontFaceInfo[]` JSON from WASM.
 *
 * @internal
 */
export function decodeFontFaceInfoList(raw: string): readonly FontFaceInfo[] {
  const parsed = parseJson(raw, "font faces");
  if (!Array.isArray(parsed)) {
    throw new F10Error("INVALID_JSON", "expected font faces JSON array");
  }

  const out: FontFaceInfo[] = [];
  for (let idx = 0; idx < parsed.length; idx += 1) {
    const item: unknown = parsed[idx];
    if (!isPlainRecord(item)) {
      throw new F10Error("INVALID_JSON", `expected object at font faces[${idx}]`);
    }
    const id: unknown = Reflect.get(item, "id");
    const blobId: unknown = Reflect.get(item, "blobId");
    const faceIndex: unknown = Reflect.get(item, "faceIndex");
    const family: unknown = Reflect.get(item, "family");
    const weight: unknown = Reflect.get(item, "weight");
    const slant: unknown = Reflect.get(item, "slant");
    if (
      !isNonNegativeInt(id) ||
      !isNonNegativeInt(blobId) ||
      !isNonNegativeInt(faceIndex) ||
      typeof family !== "string" ||
      typeof weight !== "number" ||
      !Number.isFinite(weight) ||
      !isFontSlant(slant)
    ) {
      throw new F10Error("INVALID_JSON", `malformed FontFaceInfo at index ${idx}`);
    }

    const face: {
      id: number;
      blobId: number;
      faceIndex: number;
      family: string;
      weight: number;
      slant: FontSlant;
      axes?: readonly FontAxisInfo[];
    } = { id, blobId, faceIndex, family, weight, slant };

    const rawAxes: unknown = Reflect.get(item, "axes");
    if (rawAxes !== undefined) {
      face.axes = decodeFontAxisInfoList(rawAxes, idx);
    }

    out.push(Object.freeze(face));
  }
  return Object.freeze(out);
}

/**
 * Internal helper decoding serialized `Diagnostic[]` JSON from WASM.
 *
 * @internal
 */
export function decodeDiagnosticList(raw: string): readonly Diagnostic[] {
  const parsed = parseJson(raw, "diagnostics");
  if (!Array.isArray(parsed)) {
    throw new F10Error("INVALID_JSON", "expected diagnostics JSON array");
  }

  const out: Diagnostic[] = [];
  for (let idx = 0; idx < parsed.length; idx += 1) {
    const item: unknown = parsed[idx];
    if (!isPlainRecord(item)) {
      throw new F10Error("INVALID_JSON", `expected object at diagnostics[${idx}]`);
    }
    const code: unknown = Reflect.get(item, "code");
    const severity: unknown = Reflect.get(item, "severity");
    const message: unknown = Reflect.get(item, "message");
    if (!isDiagnosticCode(code) || !isSeverity(severity) || typeof message !== "string") {
      throw new F10Error("INVALID_JSON", `malformed Diagnostic at index ${idx}`);
    }

    const diag: {
      code: DiagnosticCode;
      severity: Severity;
      page?: number;
      pageId?: string;
      nodeId?: number;
      astPath?: string;
      label?: string;
      ancestorLabel?: string;
      message: string;
    } = { code, severity, message };

    const page: unknown = Reflect.get(item, "page");
    if (page !== undefined) {
      if (!isPositiveU32(page)) {
        throw new F10Error("INVALID_JSON", `malformed Diagnostic.page at index ${idx}`);
      }
      diag.page = page;
    }

    const pageId: unknown = Reflect.get(item, "pageId");
    if (pageId !== undefined) {
      if (typeof pageId !== "string") {
        throw new F10Error("INVALID_JSON", `malformed Diagnostic.pageId at index ${idx}`);
      }
      diag.pageId = pageId;
    }

    const nodeId: unknown = Reflect.get(item, "nodeId");
    if (nodeId !== undefined) {
      if (!isU32(nodeId)) {
        throw new F10Error("INVALID_JSON", `malformed Diagnostic.nodeId at index ${idx}`);
      }
      diag.nodeId = nodeId;
    }

    const astPath: unknown = Reflect.get(item, "astPath");
    if (astPath !== undefined) {
      if (typeof astPath !== "string") {
        throw new F10Error("INVALID_JSON", `malformed Diagnostic.astPath at index ${idx}`);
      }
      diag.astPath = astPath;
    }

    const label: unknown = Reflect.get(item, "label");
    if (label !== undefined) {
      if (typeof label !== "string") {
        throw new F10Error("INVALID_JSON", `malformed Diagnostic.label at index ${idx}`);
      }
      diag.label = label;
    }

    const ancestorLabel: unknown = Reflect.get(item, "ancestorLabel");
    if (ancestorLabel !== undefined) {
      if (typeof ancestorLabel !== "string") {
        throw new F10Error("INVALID_JSON", `malformed Diagnostic.ancestorLabel at index ${idx}`);
      }
      diag.ancestorLabel = ancestorLabel;
    }

    out.push(Object.freeze(diag));
  }
  return Object.freeze(out);
}

function decodePageSummary(item: unknown, idx: number): PageSummary {
  if (!isPlainRecord(item)) {
    throw new F10Error("INVALID_JSON", `expected object at summary.pages[${idx}]`);
  }
  const page: unknown = Reflect.get(item, "page");
  const pageId: unknown = Reflect.get(item, "pageId");
  const pageNumber: unknown = Reflect.get(item, "pageNumber");
  const bookmark: unknown = Reflect.get(item, "bookmark");
  const theme: unknown = Reflect.get(item, "theme");
  const size: unknown = Reflect.get(item, "size");
  const nodeCount: unknown = Reflect.get(item, "nodeCount");
  const errorCount: unknown = Reflect.get(item, "errorCount");
  const warningCount: unknown = Reflect.get(item, "warningCount");

  if (!isPlainRecord(size)) {
    throw new F10Error("INVALID_JSON", `malformed PageSummary.size at index ${idx}`);
  }
  const width: unknown = Reflect.get(size, "width");
  const height: unknown = Reflect.get(size, "height");

  if (
    !isPositiveU32(page) ||
    (pageId !== undefined && typeof pageId !== "string") ||
    typeof pageNumber !== "string" ||
    (bookmark !== undefined && typeof bookmark !== "string") ||
    typeof theme !== "string" ||
    typeof width !== "number" ||
    !Number.isFinite(width) ||
    typeof height !== "number" ||
    !Number.isFinite(height) ||
    !isNonNegativeInt(nodeCount) ||
    !isNonNegativeInt(errorCount) ||
    !isNonNegativeInt(warningCount)
  ) {
    throw new F10Error("INVALID_JSON", `malformed PageSummary at index ${idx}`);
  }

  const out: {
    page: number;
    pageId?: string;
    pageNumber: string;
    bookmark?: string;
    theme: string;
    size: { readonly width: number; readonly height: number };
    nodeCount: number;
    errorCount: number;
    warningCount: number;
  } = {
    page,
    pageNumber,
    theme,
    size: Object.freeze({ width, height }),
    nodeCount,
    errorCount,
    warningCount,
  };
  if (pageId !== undefined) {
    out.pageId = pageId;
  }
  if (bookmark !== undefined) {
    out.bookmark = bookmark;
  }
  return Object.freeze(out);
}

function decodeDocumentSummary(raw: string): DocumentSummary {
  const parsed = parseJson(raw, "document summary");
  if (!isPlainRecord(parsed)) {
    throw new F10Error("INVALID_JSON", "expected DocumentSummary JSON object");
  }
  const title: unknown = Reflect.get(parsed, "title");
  const pageCount: unknown = Reflect.get(parsed, "pageCount");
  const nodeCount: unknown = Reflect.get(parsed, "nodeCount");
  const errorCount: unknown = Reflect.get(parsed, "errorCount");
  const warningCount: unknown = Reflect.get(parsed, "warningCount");
  const canEmitPdf: unknown = Reflect.get(parsed, "canEmitPdf");
  const rawByCode: unknown = Reflect.get(parsed, "diagnosticsByCode");
  const rawPages: unknown = Reflect.get(parsed, "pages");

  if (
    (title !== undefined && typeof title !== "string") ||
    !isNonNegativeInt(pageCount) ||
    !isNonNegativeInt(nodeCount) ||
    !isNonNegativeInt(errorCount) ||
    !isNonNegativeInt(warningCount) ||
    typeof canEmitPdf !== "boolean" ||
    !isPlainRecord(rawByCode) ||
    !Array.isArray(rawPages)
  ) {
    throw new F10Error("INVALID_JSON", "malformed DocumentSummary JSON");
  }

  const diagnosticsByCode: Partial<Record<DiagnosticCode, number>> = {};
  for (const [key, value] of Object.entries(rawByCode)) {
    if (!isDiagnosticCode(key) || !isNonNegativeInt(value)) {
      throw new F10Error("INVALID_JSON", `malformed diagnosticsByCode entry for "${key}"`);
    }
    diagnosticsByCode[key] = value;
  }
  Object.freeze(diagnosticsByCode);

  const pages: PageSummary[] = rawPages.map((entry: unknown, idx: number) =>
    decodePageSummary(entry, idx),
  );

  const out: {
    title?: string;
    pageCount: number;
    nodeCount: number;
    errorCount: number;
    warningCount: number;
    canEmitPdf: boolean;
    diagnosticsByCode: Readonly<Partial<Record<DiagnosticCode, number>>>;
    pages: readonly PageSummary[];
  } = {
    pageCount,
    nodeCount,
    errorCount,
    warningCount,
    canEmitPdf,
    diagnosticsByCode,
    pages: Object.freeze(pages),
  };
  if (title !== undefined) {
    out.title = title;
  }
  return Object.freeze(out);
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

let unwrapFontSet = (_fonts: FontSet): WasmFontSet => {
  throw new Error("FontSet unwrapper not initialized");
};

/**
 * Reusable, hermetic in-memory font registry backed by `f10-wasm`.
 */
export class FontSet implements Disposable {
  static #pendingRaw: WasmFontSet | null = null;
  #raw: WasmFontSet | null;

  static {
    unwrapFontSet = (fonts: FontSet): WasmFontSet => fonts.#requireRaw();
  }

  constructor() {
    if (FontSet.#pendingRaw !== null) {
      this.#raw = FontSet.#pendingRaw;
      FontSet.#pendingRaw = null;
      return;
    }
    assertInitialized();
    this.#raw = callWasm(() => new wasm.FontSet());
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
    FontSet.#pendingRaw = raw;
    try {
      return new FontSet();
    } catch (err: unknown) {
      raw.free();
      throw err;
    } finally {
      FontSet.#pendingRaw = null;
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

/**
 * Per-compile in-memory binary image asset bundle backed by `f10-wasm`.
 */
export class ImageAssets implements Disposable {
  #raw: WasmImageAssets | null;

  static {
    unwrapImageAssets = (images: ImageAssets): WasmImageAssets => images.#requireRaw();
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

let unwrapCompiledDocument = (_doc: CompiledDocument): WasmCompiledDocument => {
  throw new Error("CompiledDocument unwrapper not initialized");
};

/**
 * Opaque compiled document handle exposing Pass 3 layout/glyph/chart diagnostics, audit summaries,
 * Markdown layout maps, strict `emitPdf()` / `emitPptx()`, and permissive `emitDebugPdf()`.
 */
export class CompiledDocument implements Disposable {
  #raw: WasmCompiledDocument | null;
  #diagnostics: readonly Diagnostic[] | null = null;
  #summary: DocumentSummary | null = null;

  static {
    makeCompiledDocument = (raw: WasmCompiledDocument): CompiledDocument =>
      new CompiledDocument(raw);
    unwrapCompiledDocument = (doc: CompiledDocument): WasmCompiledDocument => doc.#requireRaw();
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

export type FileAssetResolver = (key: string, filePath: string) => Uint8Array;

function rejectBrowserFileAsset(key: string, filePath: string): never {
  throw new F10Error(
    "INVALID_VALUE",
    `asset "${key}" uses file source (${filePath}), which is unsupported in browser-safe f10-engine compile(); use assetBytes() or "f10-engine/node" compile()`,
  );
}

const COMPILE_OPTION_KEYS: ReadonlySet<string> = new Set(["fonts", "images"]);
const ASSET_BYTES_KEYS: ReadonlySet<string> = new Set(["type", "bytes"]);
const ASSET_FILE_KEYS: ReadonlySet<string> = new Set(["type", "path"]);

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

  let spec: unknown;
  let pendingAssets: unknown;

  if (isBuiltDocument(input)) {
    assertAllowedKeys(input, BUILT_DOCUMENT_KEYS, "BuiltDocument");
    spec = input.spec;
    const rawAssets = getOwnProperty(input, "assets");
    if (rawAssets !== undefined) {
      if (!isPlainRecord(rawAssets)) {
        throw new F10Error("INVALID_VALUE", "BuiltDocument.assets must be an object");
      }
      const hasAssets = Object.entries(rawAssets).some(([, source]) => source !== undefined);
      if (hasAssets) {
        if (imagesOpt !== undefined) {
          throw new F10Error(
            "INVALID_VALUE",
            "cannot combine non-empty BuiltDocument.assets with options.images; supply image assets via only one path",
          );
        }
        pendingAssets = rawAssets;
      }
    }
  } else {
    spec = input;
  }

  const specJson = serializeDocumentValue(spec);
  const resolvedAssets =
    pendingAssets !== undefined
      ? resolveAssetManifestEntries(pendingAssets, resolveFile, "BuiltDocument.assets")
      : undefined;

  let ownedFonts: FontSet | null = null;
  let ownedImages: ImageAssets | null = null;
  try {
    const fonts = fontsOpt ?? (ownedFonts = FontSet.withBundledLatin());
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
 * Browser-safe: accepts `assetBytes` entries in `BuiltDocument.assets` and rejects `assetFile`
 * entries or combining non-empty `BuiltDocument.assets` with `options.images`.
 */
export function compile(input: DocumentInput, options?: CompileOptions): CompiledDocument {
  return compileWithFileResolver(input, options, rejectBrowserFileAsset);
}
