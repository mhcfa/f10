/// <reference lib="esnext.disposable" preserve="true" />

import * as wasm from "#f10-wasm";
import type {
  CompiledDocument as WasmCompiledDocument,
  FontSet as WasmFontSet,
  ImageAssets as WasmImageAssets,
  RasterSession as WasmRasterSession,
  WasmContractInitInput,
} from "#f10-wasm";

import { isCaptionDiagnosticCode } from "./audit.js";
import type {
  CaptionCheckEntryResult,
  CaptionCheckReport,
  CaptionCheckRequest,
  CaptionDiagnostic,
  CaptionDiagnosticCode,
  ChartMarkKind,
  ChartMarkTargetInfo,
  ChartPreset,
  ChartTarget,
  ChartTargetEntry,
  DebugPdfOptions,
  DiagramBusBranchTargetInfo,
  DiagramConnectorLabelTargetInfo,
  DiagramConnectorTargetInfo,
  DocumentSummary,
  DocumentTargets,
  FontAxisInfo,
  FontFaceInfo,
  FontSlant,
  FrameState,
  ListItemTargetInfo,
  MarkdownOptions,
  MarkdownView,
  NodeTargetInfo,
  PageSelector,
  PageSummary,
  PageTargets,
  PixelSize,
  PptxOptions,
  RasterFrame,
  RasterOptions,
  Rect,
  SankeyStageTargetInfo,
  Size,
  TableBodyRowTargetInfo,
  TableColumnTargetInfo,
  TableRowTargetInfo,
  TargetNodeDetail,
  TargetNodeKind,
  TransitionSpec,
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
import type { TableRowKind } from "./spec.js";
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

type NonFiniteOptionsCode = "INVALID_FRAME_STATE" | "INVALID_CAPTION_OPTIONS";

function assertFiniteNestedNumbers(
  value: unknown,
  context: string,
  activeCode: NonFiniteOptionsCode,
  captionCode: NonFiniteOptionsCode | undefined,
  seen: WeakSet<object>,
): void {
  if (typeof value === "number") {
    if (!Number.isFinite(value)) {
      throw new F10Error(activeCode, `${context} contains non-finite number (${String(value)})`);
    }
    return;
  }
  if (typeof value !== "object" || value === null) {
    return;
  }
  if (seen.has(value)) {
    return;
  }
  seen.add(value);
  if (Array.isArray(value)) {
    for (let idx = 0; idx < value.length; idx += 1) {
      assertFiniteNestedNumbers(value[idx], `${context}[${idx}]`, activeCode, captionCode, seen);
    }
    return;
  }
  if (isPlainRecord(value)) {
    for (const key of Object.keys(value)) {
      const nextCode = key === "caption" && captionCode !== undefined ? captionCode : activeCode;
      assertFiniteNestedNumbers(
        Reflect.get(value, key),
        `${context}.${key}`,
        nextCode,
        captionCode,
        seen,
      );
    }
  }
}

function serializeFiniteOptionsJson(
  options: unknown,
  context: string,
  defaultNonFiniteCode: NonFiniteOptionsCode,
  captionNonFiniteCode?: NonFiniteOptionsCode,
): string {
  assertFiniteNestedNumbers(
    options,
    context,
    defaultNonFiniteCode,
    captionNonFiniteCode,
    new WeakSet<object>(),
  );
  try {
    const json = JSON.stringify(options, (key: string, val: unknown): unknown => {
      if (typeof val === "number" && !Number.isFinite(val)) {
        const code =
          key === "caption" && captionNonFiniteCode !== undefined
            ? captionNonFiniteCode
            : defaultNonFiniteCode;
        throw new F10Error(
          code,
          `${context}${key.length > 0 ? `.${key}` : ""} contains non-finite number (${String(val)})`,
        );
      }
      return val;
    });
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

const CAPTION_REPORT_KEYS: ReadonlySet<string> = new Set([
  "hasErrors",
  "errorCount",
  "warningCount",
  "entries",
  "diagnostics",
]);
const CAPTION_ENTRY_RESULT_KEYS: ReadonlySet<string> = new Set([
  "entryIndex",
  "entryId",
  "lineCount",
  "overflowsBox",
  "missingGlyphCount",
]);
const CAPTION_DIAGNOSTIC_KEYS: ReadonlySet<string> = new Set([
  "code",
  "severity",
  "entryIndex",
  "entryId",
  "lineCount",
  "message",
]);

function assertJsonAllowedKeys(obj: object, allowed: ReadonlySet<string>, context: string): void {
  for (const key of Object.keys(obj)) {
    if (!allowed.has(key)) {
      throw new F10Error("INVALID_JSON", `unexpected key "${key}" in ${context}`);
    }
  }
}

/**
 * Internal helper decoding and deeply freezing serialized `CaptionCheckReport` JSON from WASM.
 *
 * @internal
 */
export function decodeCaptionCheckReport(raw: string): CaptionCheckReport {
  const parsed = parseJson(raw, "caption check report");
  if (!isPlainRecord(parsed)) {
    throw new F10Error("INVALID_JSON", "expected caption check report JSON object");
  }
  assertJsonAllowedKeys(parsed, CAPTION_REPORT_KEYS, "CaptionCheckReport");

  const hasErrors = getOwnProperty(parsed, "hasErrors");
  const errorCount = getOwnProperty(parsed, "errorCount");
  const warningCount = getOwnProperty(parsed, "warningCount");
  const rawEntries = getOwnProperty(parsed, "entries");
  const rawDiagnostics = getOwnProperty(parsed, "diagnostics");

  if (
    typeof hasErrors !== "boolean" ||
    !isNonNegativeInt(errorCount) ||
    !isNonNegativeInt(warningCount) ||
    !Array.isArray(rawEntries) ||
    !Array.isArray(rawDiagnostics) ||
    hasErrors !== errorCount > 0
  ) {
    throw new F10Error("INVALID_JSON", "malformed CaptionCheckReport payload");
  }

  const entries: CaptionCheckEntryResult[] = [];
  for (let idx = 0; idx < rawEntries.length; idx += 1) {
    const item: unknown = rawEntries[idx];
    if (!isPlainRecord(item)) {
      throw new F10Error("INVALID_JSON", `expected object at caption report entries[${idx}]`);
    }
    assertJsonAllowedKeys(item, CAPTION_ENTRY_RESULT_KEYS, `CaptionCheckReport.entries[${idx}]`);
    const entryIndex = getOwnProperty(item, "entryIndex");
    const entryId = getOwnProperty(item, "entryId");
    const lineCount = getOwnProperty(item, "lineCount");
    const overflowsBox = getOwnProperty(item, "overflowsBox");
    const missingGlyphCount = getOwnProperty(item, "missingGlyphCount");
    if (
      !isNonNegativeInt(entryIndex) ||
      (entryId !== undefined && typeof entryId !== "string") ||
      !isNonNegativeInt(lineCount) ||
      typeof overflowsBox !== "boolean" ||
      !isNonNegativeInt(missingGlyphCount)
    ) {
      throw new F10Error("INVALID_JSON", `malformed CaptionCheckEntryResult at index ${idx}`);
    }
    const entry: {
      entryIndex: number;
      entryId?: string;
      lineCount: number;
      overflowsBox: boolean;
      missingGlyphCount: number;
    } = { entryIndex, lineCount, overflowsBox, missingGlyphCount };
    if (entryId !== undefined) {
      entry.entryId = entryId;
    }
    entries.push(Object.freeze(entry));
  }

  const diagnostics: CaptionDiagnostic[] = [];
  for (let idx = 0; idx < rawDiagnostics.length; idx += 1) {
    const item: unknown = rawDiagnostics[idx];
    if (!isPlainRecord(item)) {
      throw new F10Error("INVALID_JSON", `expected object at caption report diagnostics[${idx}]`);
    }
    assertJsonAllowedKeys(item, CAPTION_DIAGNOSTIC_KEYS, `CaptionCheckReport.diagnostics[${idx}]`);
    const code = getOwnProperty(item, "code");
    const severity = getOwnProperty(item, "severity");
    const entryIndex = getOwnProperty(item, "entryIndex");
    const entryId = getOwnProperty(item, "entryId");
    const lineCount = getOwnProperty(item, "lineCount");
    const message = getOwnProperty(item, "message");
    if (
      !isCaptionDiagnosticCode(code) ||
      !isSeverity(severity) ||
      !isNonNegativeInt(entryIndex) ||
      (entryId !== undefined && typeof entryId !== "string") ||
      !isNonNegativeInt(lineCount) ||
      typeof message !== "string"
    ) {
      throw new F10Error("INVALID_JSON", `malformed CaptionDiagnostic at index ${idx}`);
    }
    const diag: {
      code: CaptionDiagnosticCode;
      severity: Severity;
      entryIndex: number;
      entryId?: string;
      lineCount: number;
      message: string;
    } = { code, severity, entryIndex, lineCount, message };
    if (entryId !== undefined) {
      diag.entryId = entryId;
    }
    diagnostics.push(Object.freeze(diag));
  }

  return Object.freeze({
    hasErrors,
    errorCount,
    warningCount,
    entries: Object.freeze(entries),
    diagnostics: Object.freeze(diagnostics),
  });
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

const TARGET_NODE_KINDS: Readonly<Record<TargetNodeKind, true>> = {
  box: true,
  stack: true,
  row: true,
  grid: true,
  layer: true,
  diagram: true,
  text: true,
  list: true,
  table: true,
  image: true,
  chart: true,
  rule: true,
};

const CHART_PRESETS: Readonly<Record<ChartPreset, true>> = {
  timelineBars: true,
  stackedTimelineBars: true,
  groupedBars: true,
  multiScenarioLines: true,
  stackedArea: true,
  varianceBridge: true,
  horizontalBars: true,
  groupedHorizontalBars: true,
  stackedHorizontalBars: true,
  footballField: true,
  scatter: true,
  bubble: true,
  pie: true,
  donut: true,
  sankey: true,
  treemap: true,
  groupedTreemap: true,
};

const CHART_MARK_KINDS: Readonly<Record<ChartMarkKind, true>> = {
  referenceLine: true,
  categoryLine: true,
  band: true,
  pointMarker: true,
  callout: true,
  growthArrow: true,
  lineOverlay: true,
};

const TABLE_ROW_KINDS: Readonly<Record<TableRowKind, true>> = {
  data: true,
  section: true,
  subtotal: true,
  total: true,
};

function isTargetNodeKind(value: unknown): value is TargetNodeKind {
  return typeof value === "string" && Object.hasOwn(TARGET_NODE_KINDS, value);
}

function isChartPreset(value: unknown): value is ChartPreset {
  return typeof value === "string" && Object.hasOwn(CHART_PRESETS, value);
}

function isChartMarkKind(value: unknown): value is ChartMarkKind {
  return typeof value === "string" && Object.hasOwn(CHART_MARK_KINDS, value);
}

function isTableRowKind(value: unknown): value is TableRowKind {
  return typeof value === "string" && Object.hasOwn(TABLE_ROW_KINDS, value);
}

function decodeStringArray(raw: unknown, context: string): readonly string[] {
  if (!Array.isArray(raw)) {
    throw new F10Error("INVALID_JSON", `expected string array at ${context}`);
  }
  const out: string[] = [];
  for (let i = 0; i < raw.length; i += 1) {
    const entry: unknown = raw[i];
    if (typeof entry !== "string") {
      throw new F10Error("INVALID_JSON", `expected string at ${context}[${i}]`);
    }
    out.push(entry);
  }
  return Object.freeze(out);
}

function decodeNonNegativeSize(raw: unknown, context: string): Size {
  if (!isPlainRecord(raw)) {
    throw new F10Error("INVALID_JSON", `expected Size object at ${context}`);
  }
  const width = getOwnProperty(raw, "width");
  const height = getOwnProperty(raw, "height");
  if (
    typeof width !== "number" ||
    !Number.isFinite(width) ||
    width < 0 ||
    typeof height !== "number" ||
    !Number.isFinite(height) ||
    height < 0
  ) {
    throw new F10Error("INVALID_JSON", `malformed Size at ${context}`);
  }
  return Object.freeze({ width: normalizeZero(width), height: normalizeZero(height) });
}

function decodePixelSize(raw: string): PixelSize {
  const parsed = parseJson(raw, "pixel size");
  if (!isPlainRecord(parsed)) {
    throw new F10Error("INVALID_JSON", "expected PixelSize JSON object");
  }
  const width = getOwnProperty(parsed, "width");
  const height = getOwnProperty(parsed, "height");
  if (!isPositiveU32(width) || !isPositiveU32(height)) {
    throw new F10Error("INVALID_JSON", "malformed PixelSize JSON");
  }
  return Object.freeze({ width, height });
}

function decodeRect(raw: unknown, context: string): Rect {
  if (!isPlainRecord(raw)) {
    throw new F10Error("INVALID_JSON", `expected Rect object at ${context}`);
  }
  const x = getOwnProperty(raw, "x");
  const y = getOwnProperty(raw, "y");
  const width = getOwnProperty(raw, "width");
  const height = getOwnProperty(raw, "height");
  if (
    typeof x !== "number" ||
    !Number.isFinite(x) ||
    typeof y !== "number" ||
    !Number.isFinite(y) ||
    typeof width !== "number" ||
    !Number.isFinite(width) ||
    width < 0 ||
    typeof height !== "number" ||
    !Number.isFinite(height) ||
    height < 0
  ) {
    throw new F10Error("INVALID_JSON", `malformed Rect at ${context}`);
  }
  return Object.freeze({
    x: normalizeZero(x),
    y: normalizeZero(y),
    width: normalizeZero(width),
    height: normalizeZero(height),
  });
}

function decodeChartTarget(raw: unknown, context: string): ChartTarget {
  if (!isPlainRecord(raw)) {
    throw new F10Error("INVALID_JSON", `expected ChartTarget object at ${context}`);
  }
  const kind = getOwnProperty(raw, "kind");
  switch (kind) {
    case "bar": {
      const categoryIndex = getOwnProperty(raw, "categoryIndex");
      if (!isNonNegativeInt(categoryIndex)) {
        throw new F10Error("INVALID_JSON", `malformed bar ChartTarget at ${context}`);
      }
      return Object.freeze({ kind, categoryIndex });
    }
    case "groupedBar": {
      const categoryIndex = getOwnProperty(raw, "categoryIndex");
      const seriesIndex = getOwnProperty(raw, "seriesIndex");
      if (!isNonNegativeInt(categoryIndex) || !isNonNegativeInt(seriesIndex)) {
        throw new F10Error("INVALID_JSON", `malformed groupedBar ChartTarget at ${context}`);
      }
      return Object.freeze({ kind, categoryIndex, seriesIndex });
    }
    case "stackedSegment": {
      const categoryIndex = getOwnProperty(raw, "categoryIndex");
      const seriesIndex = getOwnProperty(raw, "seriesIndex");
      if (!isNonNegativeInt(categoryIndex) || !isNonNegativeInt(seriesIndex)) {
        throw new F10Error("INVALID_JSON", `malformed stackedSegment ChartTarget at ${context}`);
      }
      return Object.freeze({ kind, categoryIndex, seriesIndex });
    }
    case "stackCategory": {
      const categoryIndex = getOwnProperty(raw, "categoryIndex");
      if (!isNonNegativeInt(categoryIndex)) {
        throw new F10Error("INVALID_JSON", `malformed stackCategory ChartTarget at ${context}`);
      }
      return Object.freeze({ kind, categoryIndex });
    }
    case "bridgeStep": {
      const stepIndex = getOwnProperty(raw, "stepIndex");
      if (!isNonNegativeInt(stepIndex)) {
        throw new F10Error("INVALID_JSON", `malformed bridgeStep ChartTarget at ${context}`);
      }
      return Object.freeze({ kind, stepIndex });
    }
    case "series": {
      const seriesIndex = getOwnProperty(raw, "seriesIndex");
      if (!isNonNegativeInt(seriesIndex)) {
        throw new F10Error("INVALID_JSON", `malformed series ChartTarget at ${context}`);
      }
      return Object.freeze({ kind, seriesIndex });
    }
    case "range": {
      const rangeIndex = getOwnProperty(raw, "rangeIndex");
      if (!isNonNegativeInt(rangeIndex)) {
        throw new F10Error("INVALID_JSON", `malformed range ChartTarget at ${context}`);
      }
      return Object.freeze({ kind, rangeIndex });
    }
    case "xyPoint": {
      const seriesIndex = getOwnProperty(raw, "seriesIndex");
      const pointIndex = getOwnProperty(raw, "pointIndex");
      if (!isNonNegativeInt(seriesIndex) || !isNonNegativeInt(pointIndex)) {
        throw new F10Error("INVALID_JSON", `malformed xyPoint ChartTarget at ${context}`);
      }
      return Object.freeze({ kind, seriesIndex, pointIndex });
    }
    case "slice": {
      const sliceIndex = getOwnProperty(raw, "sliceIndex");
      if (!isNonNegativeInt(sliceIndex)) {
        throw new F10Error("INVALID_JSON", `malformed slice ChartTarget at ${context}`);
      }
      return Object.freeze({ kind, sliceIndex });
    }
    case "donutCenter":
      return Object.freeze({ kind });
    case "tile": {
      const groupIndex = getOwnProperty(raw, "groupIndex");
      const itemIndex = getOwnProperty(raw, "itemIndex");
      if (
        (groupIndex !== undefined && !isNonNegativeInt(groupIndex)) ||
        !isNonNegativeInt(itemIndex)
      ) {
        throw new F10Error("INVALID_JSON", `malformed tile ChartTarget at ${context}`);
      }
      return groupIndex !== undefined
        ? Object.freeze({ kind, groupIndex, itemIndex })
        : Object.freeze({ kind, itemIndex });
    }
    case "treemapGroup": {
      const groupIndex = getOwnProperty(raw, "groupIndex");
      if (!isNonNegativeInt(groupIndex)) {
        throw new F10Error("INVALID_JSON", `malformed treemapGroup ChartTarget at ${context}`);
      }
      return Object.freeze({ kind, groupIndex });
    }
    case "sankeyStage": {
      const stageIndex = getOwnProperty(raw, "stageIndex");
      if (!isNonNegativeInt(stageIndex)) {
        throw new F10Error("INVALID_JSON", `malformed sankeyStage ChartTarget at ${context}`);
      }
      return Object.freeze({ kind, stageIndex });
    }
    case "sankeyNode": {
      const nodeId = getOwnProperty(raw, "nodeId");
      if (typeof nodeId !== "string") {
        throw new F10Error("INVALID_JSON", `malformed sankeyNode ChartTarget at ${context}`);
      }
      return Object.freeze({ kind, nodeId });
    }
    case "sankeyLink": {
      const sourceId = getOwnProperty(raw, "sourceId");
      const targetId = getOwnProperty(raw, "targetId");
      if (typeof sourceId !== "string" || typeof targetId !== "string") {
        throw new F10Error("INVALID_JSON", `malformed sankeyLink ChartTarget at ${context}`);
      }
      return Object.freeze({ kind, sourceId, targetId });
    }
    case "mark": {
      const markIndex = getOwnProperty(raw, "markIndex");
      if (!isNonNegativeInt(markIndex)) {
        throw new F10Error("INVALID_JSON", `malformed mark ChartTarget at ${context}`);
      }
      return Object.freeze({ kind, markIndex });
    }
    default:
      throw new F10Error("INVALID_JSON", `unknown ChartTarget.kind at ${context}`);
  }
}

function decodeChartDetail(raw: object, context: string): TargetNodeDetail {
  const preset = getOwnProperty(raw, "preset");
  if (!isChartPreset(preset)) {
    throw new F10Error("INVALID_JSON", `malformed ChartTargets.preset at ${context}`);
  }
  const categories = decodeStringArray(getOwnProperty(raw, "categories"), `${context}.categories`);
  const series = decodeStringArray(getOwnProperty(raw, "series"), `${context}.series`);

  const rawMarks = getOwnProperty(raw, "marks");
  if (!Array.isArray(rawMarks)) {
    throw new F10Error("INVALID_JSON", `expected array at ${context}.marks`);
  }
  const marks: ChartMarkTargetInfo[] = rawMarks.map((entry: unknown, idx: number) => {
    const entryCtx = `${context}.marks[${idx}]`;
    if (!isPlainRecord(entry)) {
      throw new F10Error("INVALID_JSON", `expected object at ${entryCtx}`);
    }
    const markIndex = getOwnProperty(entry, "markIndex");
    const kind = getOwnProperty(entry, "kind");
    const label = getOwnProperty(entry, "label");
    if (
      !isNonNegativeInt(markIndex) ||
      !isChartMarkKind(kind) ||
      (label !== undefined && typeof label !== "string")
    ) {
      throw new F10Error("INVALID_JSON", `malformed ChartMarkTargetInfo at ${entryCtx}`);
    }
    return label !== undefined
      ? Object.freeze({ markIndex, kind, label })
      : Object.freeze({ markIndex, kind });
  });

  const rawSankeyStages = getOwnProperty(raw, "sankeyStages");
  if ((preset === "sankey") !== (rawSankeyStages !== undefined)) {
    throw new F10Error(
      "INVALID_JSON",
      `mismatched ChartTargets.sankeyStages presence for preset "${preset}" at ${context}`,
    );
  }
  let sankeyStages: readonly SankeyStageTargetInfo[] | undefined;
  if (rawSankeyStages !== undefined) {
    if (!Array.isArray(rawSankeyStages)) {
      throw new F10Error("INVALID_JSON", `expected array at ${context}.sankeyStages`);
    }
    const decodedStages: SankeyStageTargetInfo[] = rawSankeyStages.map(
      (entry: unknown, idx: number) => {
        const entryCtx = `${context}.sankeyStages[${idx}]`;
        if (!isPlainRecord(entry)) {
          throw new F10Error("INVALID_JSON", `expected object at ${entryCtx}`);
        }
        const stageIndex = getOwnProperty(entry, "stageIndex");
        const label = getOwnProperty(entry, "label");
        if (!isNonNegativeInt(stageIndex) || (label !== undefined && typeof label !== "string")) {
          throw new F10Error("INVALID_JSON", `malformed SankeyStageTargetInfo at ${entryCtx}`);
        }
        const nodeIds = decodeStringArray(getOwnProperty(entry, "nodeIds"), `${entryCtx}.nodeIds`);
        return label !== undefined
          ? Object.freeze({ stageIndex, label, nodeIds })
          : Object.freeze({ stageIndex, nodeIds });
      },
    );
    sankeyStages = Object.freeze(decodedStages);
  }

  const rawTargets = getOwnProperty(raw, "targets");
  if (!Array.isArray(rawTargets)) {
    throw new F10Error("INVALID_JSON", `expected array at ${context}.targets`);
  }
  const targets: ChartTargetEntry[] = rawTargets.map((entry: unknown, idx: number) => {
    const entryCtx = `${context}.targets[${idx}]`;
    if (!isPlainRecord(entry)) {
      throw new F10Error("INVALID_JSON", `expected object at ${entryCtx}`);
    }
    const target = decodeChartTarget(getOwnProperty(entry, "target"), `${entryCtx}.target`);
    const label = getOwnProperty(entry, "label");
    const hasShape = getOwnProperty(entry, "hasShape");
    const hasLabel = getOwnProperty(entry, "hasLabel");
    if (
      (label !== undefined && typeof label !== "string") ||
      typeof hasShape !== "boolean" ||
      typeof hasLabel !== "boolean"
    ) {
      throw new F10Error("INVALID_JSON", `malformed ChartTargetEntry at ${entryCtx}`);
    }
    return label !== undefined
      ? Object.freeze({ target, label, hasShape, hasLabel })
      : Object.freeze({ target, hasShape, hasLabel });
  });

  const out: {
    type: "chart";
    preset: ChartPreset;
    categories: readonly string[];
    series: readonly string[];
    marks: readonly ChartMarkTargetInfo[];
    sankeyStages?: readonly SankeyStageTargetInfo[];
    targets: readonly ChartTargetEntry[];
  } = {
    type: "chart",
    preset,
    categories,
    series,
    marks: Object.freeze(marks),
    targets: Object.freeze(targets),
  };
  if (sankeyStages !== undefined) {
    out.sankeyStages = sankeyStages;
  }
  return Object.freeze(out);
}

function decodeTableDetail(raw: object, context: string): TargetNodeDetail {
  const rawHeaderRows = getOwnProperty(raw, "headerRows");
  const rawBodyRows = getOwnProperty(raw, "bodyRows");
  const rawColumns = getOwnProperty(raw, "columns");
  if (!Array.isArray(rawHeaderRows) || !Array.isArray(rawBodyRows) || !Array.isArray(rawColumns)) {
    throw new F10Error("INVALID_JSON", `malformed TableTargets arrays at ${context}`);
  }

  const headerRows: TableRowTargetInfo[] = rawHeaderRows.map((entry: unknown, idx: number) => {
    const entryCtx = `${context}.headerRows[${idx}]`;
    if (!isPlainRecord(entry)) {
      throw new F10Error("INVALID_JSON", `expected object at ${entryCtx}`);
    }
    const index = getOwnProperty(entry, "index");
    const firstCellText = getOwnProperty(entry, "firstCellText");
    if (
      !isNonNegativeInt(index) ||
      (firstCellText !== undefined && typeof firstCellText !== "string")
    ) {
      throw new F10Error("INVALID_JSON", `malformed TableRowTargetInfo at ${entryCtx}`);
    }
    return firstCellText !== undefined
      ? Object.freeze({ index, firstCellText })
      : Object.freeze({ index });
  });

  const bodyRows: TableBodyRowTargetInfo[] = rawBodyRows.map((entry: unknown, idx: number) => {
    const entryCtx = `${context}.bodyRows[${idx}]`;
    if (!isPlainRecord(entry)) {
      throw new F10Error("INVALID_JSON", `expected object at ${entryCtx}`);
    }
    const index = getOwnProperty(entry, "index");
    const kind = getOwnProperty(entry, "kind");
    const firstCellText = getOwnProperty(entry, "firstCellText");
    if (
      !isNonNegativeInt(index) ||
      !isTableRowKind(kind) ||
      (firstCellText !== undefined && typeof firstCellText !== "string")
    ) {
      throw new F10Error("INVALID_JSON", `malformed TableBodyRowTargetInfo at ${entryCtx}`);
    }
    return firstCellText !== undefined
      ? Object.freeze({ index, kind, firstCellText })
      : Object.freeze({ index, kind });
  });

  const columns: TableColumnTargetInfo[] = rawColumns.map((entry: unknown, idx: number) => {
    const entryCtx = `${context}.columns[${idx}]`;
    if (!isPlainRecord(entry)) {
      throw new F10Error("INVALID_JSON", `expected object at ${entryCtx}`);
    }
    const index = getOwnProperty(entry, "index");
    const headerText = getOwnProperty(entry, "headerText");
    if (!isNonNegativeInt(index) || (headerText !== undefined && typeof headerText !== "string")) {
      throw new F10Error("INVALID_JSON", `malformed TableColumnTargetInfo at ${entryCtx}`);
    }
    return headerText !== undefined
      ? Object.freeze({ index, headerText })
      : Object.freeze({ index });
  });

  return Object.freeze({
    type: "table" as const,
    headerRows: Object.freeze(headerRows),
    bodyRows: Object.freeze(bodyRows),
    columns: Object.freeze(columns),
  });
}

function decodeListDetail(raw: object, context: string): TargetNodeDetail {
  const rawItems = getOwnProperty(raw, "items");
  if (!Array.isArray(rawItems)) {
    throw new F10Error("INVALID_JSON", `expected array at ${context}.items`);
  }
  const items: ListItemTargetInfo[] = rawItems.map((entry: unknown, idx: number) => {
    const entryCtx = `${context}.items[${idx}]`;
    if (!isPlainRecord(entry)) {
      throw new F10Error("INVALID_JSON", `expected object at ${entryCtx}`);
    }
    const index = getOwnProperty(entry, "index");
    const depth = getOwnProperty(entry, "depth");
    const text = getOwnProperty(entry, "text");
    if (!isNonNegativeInt(index) || !isU32(depth) || typeof text !== "string") {
      throw new F10Error("INVALID_JSON", `malformed ListItemTargetInfo at ${entryCtx}`);
    }
    return Object.freeze({ index, depth, text });
  });
  return Object.freeze({
    type: "list" as const,
    items: Object.freeze(items),
  });
}

function decodeDiagramConnectorLabels(
  raw: unknown,
  context: string,
): readonly DiagramConnectorLabelTargetInfo[] {
  if (!Array.isArray(raw)) {
    throw new F10Error("INVALID_JSON", `expected array at ${context}`);
  }
  const out: DiagramConnectorLabelTargetInfo[] = raw.map((entry: unknown, idx: number) => {
    const entryCtx = `${context}[${idx}]`;
    if (!isPlainRecord(entry)) {
      throw new F10Error("INVALID_JSON", `expected object at ${entryCtx}`);
    }
    const index = getOwnProperty(entry, "index");
    const elementId = getOwnProperty(entry, "elementId");
    if (!isNonNegativeInt(index) || (elementId !== undefined && typeof elementId !== "string")) {
      throw new F10Error(
        "INVALID_JSON",
        `malformed DiagramConnectorLabelTargetInfo at ${entryCtx}`,
      );
    }
    return elementId !== undefined ? Object.freeze({ index, elementId }) : Object.freeze({ index });
  });
  return Object.freeze(out);
}

function decodeDiagramDetail(raw: object, context: string): TargetNodeDetail {
  const rawConnectors = getOwnProperty(raw, "connectors");
  if (!Array.isArray(rawConnectors)) {
    throw new F10Error("INVALID_JSON", `expected array at ${context}.connectors`);
  }
  const connectors: DiagramConnectorTargetInfo[] = rawConnectors.map(
    (entry: unknown, idx: number) => {
      const entryCtx = `${context}.connectors[${idx}]`;
      if (!isPlainRecord(entry)) {
        throw new F10Error("INVALID_JSON", `expected object at ${entryCtx}`);
      }
      const kind = getOwnProperty(entry, "kind");
      const index = getOwnProperty(entry, "index");
      const fromAnchor = getOwnProperty(entry, "fromAnchor");
      if (!isNonNegativeInt(index) || typeof fromAnchor !== "string") {
        throw new F10Error("INVALID_JSON", `malformed DiagramConnectorTargetInfo at ${entryCtx}`);
      }
      const labels = decodeDiagramConnectorLabels(
        getOwnProperty(entry, "labels"),
        `${entryCtx}.labels`,
      );
      if (kind === "edge") {
        const toAnchor = getOwnProperty(entry, "toAnchor");
        if (typeof toAnchor !== "string") {
          throw new F10Error("INVALID_JSON", `malformed edge connector at ${entryCtx}`);
        }
        return Object.freeze({ kind, index, fromAnchor, toAnchor, labels });
      }
      if (kind === "bus") {
        const rawBranches = getOwnProperty(entry, "branches");
        if (!Array.isArray(rawBranches)) {
          throw new F10Error("INVALID_JSON", `expected array at ${entryCtx}.branches`);
        }
        const branches: DiagramBusBranchTargetInfo[] = rawBranches.map(
          (branch: unknown, branchIdx: number) => {
            const branchCtx = `${entryCtx}.branches[${branchIdx}]`;
            if (!isPlainRecord(branch)) {
              throw new F10Error("INVALID_JSON", `expected object at ${branchCtx}`);
            }
            const branchIndex = getOwnProperty(branch, "index");
            const toAnchor = getOwnProperty(branch, "toAnchor");
            if (!isNonNegativeInt(branchIndex) || typeof toAnchor !== "string") {
              throw new F10Error(
                "INVALID_JSON",
                `malformed DiagramBusBranchTargetInfo at ${branchCtx}`,
              );
            }
            const branchLabels = decodeDiagramConnectorLabels(
              getOwnProperty(branch, "labels"),
              `${branchCtx}.labels`,
            );
            return Object.freeze({ index: branchIndex, toAnchor, labels: branchLabels });
          },
        );
        return Object.freeze({
          kind,
          index,
          fromAnchor,
          labels,
          branches: Object.freeze(branches),
        });
      }
      throw new F10Error("INVALID_JSON", `unknown DiagramConnectorTargetInfo.kind at ${entryCtx}`);
    },
  );
  return Object.freeze({
    type: "diagram" as const,
    connectors: Object.freeze(connectors),
  });
}

function decodeNodeTargetInfo(raw: unknown, context: string): NodeTargetInfo {
  if (!isPlainRecord(raw)) {
    throw new F10Error("INVALID_JSON", `expected NodeTargetInfo object at ${context}`);
  }
  const id = getOwnProperty(raw, "id");
  const kind = getOwnProperty(raw, "kind");
  const astPath = getOwnProperty(raw, "astPath");
  const label = getOwnProperty(raw, "label");
  if (
    typeof id !== "string" ||
    id.length === 0 ||
    !isTargetNodeKind(kind) ||
    typeof astPath !== "string" ||
    (label !== undefined && typeof label !== "string")
  ) {
    throw new F10Error("INVALID_JSON", `malformed NodeTargetInfo at ${context}`);
  }
  const rect = decodeRect(getOwnProperty(raw, "rect"), `${context}.rect`);
  const rawDetail = getOwnProperty(raw, "detail");

  let detail: TargetNodeDetail | undefined;
  switch (kind) {
    case "chart": {
      if (!isPlainRecord(rawDetail) || getOwnProperty(rawDetail, "type") !== "chart") {
        throw new F10Error("INVALID_JSON", `expected chart detail at ${context}.detail`);
      }
      detail = decodeChartDetail(rawDetail, `${context}.detail`);
      break;
    }
    case "table": {
      if (!isPlainRecord(rawDetail) || getOwnProperty(rawDetail, "type") !== "table") {
        throw new F10Error("INVALID_JSON", `expected table detail at ${context}.detail`);
      }
      detail = decodeTableDetail(rawDetail, `${context}.detail`);
      break;
    }
    case "list": {
      if (!isPlainRecord(rawDetail) || getOwnProperty(rawDetail, "type") !== "list") {
        throw new F10Error("INVALID_JSON", `expected list detail at ${context}.detail`);
      }
      detail = decodeListDetail(rawDetail, `${context}.detail`);
      break;
    }
    case "diagram": {
      if (!isPlainRecord(rawDetail) || getOwnProperty(rawDetail, "type") !== "diagram") {
        throw new F10Error("INVALID_JSON", `expected diagram detail at ${context}.detail`);
      }
      detail = decodeDiagramDetail(rawDetail, `${context}.detail`);
      break;
    }
    case "box":
    case "stack":
    case "row":
    case "grid":
    case "layer":
    case "text":
    case "image":
    case "rule":
      if (rawDetail !== undefined) {
        throw new F10Error("INVALID_JSON", `unexpected detail for kind "${kind}" at ${context}`);
      }
      break;
  }

  const out: {
    id: string;
    kind: TargetNodeKind;
    astPath: string;
    label?: string;
    rect: Rect;
    detail?: TargetNodeDetail;
  } = { id, kind, astPath, rect };
  if (label !== undefined) {
    out.label = label;
  }
  if (detail !== undefined) {
    out.detail = detail;
  }
  return Object.freeze(out);
}

function decodePageTargets(raw: unknown, idx: number): PageTargets {
  const ctx = `targets.pages[${idx}]`;
  if (!isPlainRecord(raw)) {
    throw new F10Error("INVALID_JSON", `expected PageTargets object at ${ctx}`);
  }
  const page = getOwnProperty(raw, "page");
  const pageId = getOwnProperty(raw, "pageId");
  const rawNodes = getOwnProperty(raw, "nodes");
  if (
    !isPositiveU32(page) ||
    (pageId !== undefined && typeof pageId !== "string") ||
    !Array.isArray(rawNodes)
  ) {
    throw new F10Error("INVALID_JSON", `malformed PageTargets at ${ctx}`);
  }
  const size = decodeNonNegativeSize(getOwnProperty(raw, "size"), `${ctx}.size`);
  const nodes: NodeTargetInfo[] = rawNodes.map((entry: unknown, nodeIdx: number) =>
    decodeNodeTargetInfo(entry, `${ctx}.nodes[${nodeIdx}]`),
  );

  const out: {
    page: number;
    pageId?: string;
    size: Size;
    nodes: readonly NodeTargetInfo[];
  } = {
    page,
    size,
    nodes: Object.freeze(nodes),
  };
  if (pageId !== undefined) {
    out.pageId = pageId;
  }
  return Object.freeze(out);
}

/**
 * Internal helper decoding serialized `DocumentTargets` JSON from WASM.
 *
 * @internal
 */
export function decodeDocumentTargets(raw: string): DocumentTargets {
  const parsed = parseJson(raw, "document targets");
  if (!isPlainRecord(parsed)) {
    throw new F10Error("INVALID_JSON", "expected DocumentTargets JSON object");
  }
  const rawPages = getOwnProperty(parsed, "pages");
  if (!Array.isArray(rawPages)) {
    throw new F10Error("INVALID_JSON", "expected DocumentTargets.pages array");
  }
  const pages: PageTargets[] = rawPages.map((entry: unknown, idx: number) =>
    decodePageTargets(entry, idx),
  );
  return Object.freeze({ pages: Object.freeze(pages) });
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
  static #pendingInit: { readonly raw: WasmFontSet; readonly bundledLatin: boolean } | null = null;
  #raw: WasmFontSet | null;
  #bundledLatin: boolean;
  #blobs: Uint8Array[] = [];

  static {
    unwrapFontSet = (fonts: FontSet): WasmFontSet => fonts.#requireRaw();
    extractFontSetSnapshot = (fonts: FontSet): FontSetSnapshot => fonts.#snapshot();
  }

  constructor() {
    if (FontSet.#pendingInit !== null) {
      this.#raw = FontSet.#pendingInit.raw;
      this.#bundledLatin = FontSet.#pendingInit.bundledLatin;
      FontSet.#pendingInit = null;
      return;
    }
    assertInitialized();
    this.#raw = callWasm(() => new wasm.FontSet());
    this.#bundledLatin = false;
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
    FontSet.#pendingInit = { raw, bundledLatin: true };
    try {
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
    this.#blobs = [];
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
    this.#requireRaw();
    return {
      bundledLatin: this.#bundledLatin,
      blobs: this.#blobs.map((blob) => new Uint8Array(blob)),
    };
  }

  register(bytes: Uint8Array): readonly FontFaceInfo[] {
    const raw = this.#requireRaw();
    const json = callWasm(() => raw.register(bytes));
    const faces = decodeFontFaceInfoList(json);
    this.#blobs.push(new Uint8Array(bytes));
    return faces;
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
  #entries = new Map<string, Uint8Array>();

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
    this.#entries.clear();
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
    this.#requireRaw();
    const out: (readonly [string, Uint8Array])[] = [];
    for (const [key, bytes] of this.#entries) {
      out.push([key, new Uint8Array(bytes)]);
    }
    return out;
  }

  insert(key: string, bytes: Uint8Array): void {
    const raw = this.#requireRaw();
    callWasm(() => {
      raw.insert(key, bytes);
    });
    this.#entries.set(key, new Uint8Array(bytes));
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

let makeRasterSession = (_raw: WasmRasterSession): RasterSession => {
  throw new Error("RasterSession factory not initialized");
};

/**
 * Owned stateful pure-Rust rasterization session independent of `CompiledDocument` lifetime.
 */
export class RasterSession implements Disposable {
  #raw: WasmRasterSession | null;

  static {
    makeRasterSession = (raw: WasmRasterSession): RasterSession => new RasterSession(raw);
  }

  private constructor(raw: WasmRasterSession) {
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
    raw.free();
  }

  [Symbol.dispose](): void {
    this.dispose();
  }

  #requireRaw(): WasmRasterSession {
    if (this.#raw === null) {
      throw new F10Error("HANDLE_DISPOSED", "RasterSession handle has been disposed");
    }
    return this.#raw;
  }

  pagePixelSize(page: PageSelector): PixelSize {
    const raw = this.#requireRaw();
    const pageJson = serializeOptionsJson(page, "page selector");
    const json = callWasm(() => raw.pagePixelSize(pageJson));
    return decodePixelSize(json);
  }

  renderFrame(page: PageSelector, state?: FrameState): RasterFrame {
    const raw = this.#requireRaw();
    const pageJson = serializeOptionsJson(page, "page selector");
    const stateJson =
      state !== undefined
        ? serializeFiniteOptionsJson(
            state,
            "frame state",
            "INVALID_FRAME_STATE",
            "INVALID_CAPTION_OPTIONS",
          )
        : undefined;
    const data = callWasm(() => raw.renderFrame(pageJson, stateJson));
    const width = callWasm(() => raw.lastFrameWidth());
    const height = callWasm(() => raw.lastFrameHeight());
    if (!isPositiveU32(width) || !isPositiveU32(height)) {
      throw new F10Error(
        "RASTER_EMIT_FAILED",
        "WASM raster session returned invalid frame dimensions",
      );
    }
    return Object.freeze({ width, height, data });
  }

  renderPng(page: PageSelector, state?: FrameState): Uint8Array {
    const raw = this.#requireRaw();
    const pageJson = serializeOptionsJson(page, "page selector");
    const stateJson =
      state !== undefined
        ? serializeFiniteOptionsJson(
            state,
            "frame state",
            "INVALID_FRAME_STATE",
            "INVALID_CAPTION_OPTIONS",
          )
        : undefined;
    return callWasm(() => raw.renderPng(pageJson, stateJson));
  }

  renderTransition(
    fromPage: PageSelector,
    toPage: PageSelector,
    transition: TransitionSpec,
  ): RasterFrame {
    const raw = this.#requireRaw();
    const fromPageJson = serializeOptionsJson(fromPage, "fromPage selector");
    const toPageJson = serializeOptionsJson(toPage, "toPage selector");
    const transitionJson = serializeFiniteOptionsJson(
      transition,
      "transition spec",
      "INVALID_FRAME_STATE",
      "INVALID_CAPTION_OPTIONS",
    );
    const data = callWasm(() => raw.renderTransition(fromPageJson, toPageJson, transitionJson));
    const width = callWasm(() => raw.lastFrameWidth());
    const height = callWasm(() => raw.lastFrameHeight());
    if (!isPositiveU32(width) || !isPositiveU32(height)) {
      throw new F10Error(
        "RASTER_EMIT_FAILED",
        "WASM raster session returned invalid transition frame dimensions",
      );
    }
    return Object.freeze({ width, height, data });
  }

  renderTransitionPng(
    fromPage: PageSelector,
    toPage: PageSelector,
    transition: TransitionSpec,
  ): Uint8Array {
    const raw = this.#requireRaw();
    const fromPageJson = serializeOptionsJson(fromPage, "fromPage selector");
    const toPageJson = serializeOptionsJson(toPage, "toPage selector");
    const transitionJson = serializeFiniteOptionsJson(
      transition,
      "transition spec",
      "INVALID_FRAME_STATE",
      "INVALID_CAPTION_OPTIONS",
    );
    return callWasm(() => raw.renderTransitionPng(fromPageJson, toPageJson, transitionJson));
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
 * semantic target inventories, Markdown layout maps, strict `emitPdf()` / `emitPptx()`, and
 * permissive `emitDebugPdf()`.
 */
export class CompiledDocument implements Disposable {
  #raw: WasmCompiledDocument | null;
  #diagnostics: readonly Diagnostic[] | null = null;
  #summary: DocumentSummary | null = null;
  #targets: DocumentTargets | null = null;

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

  checkCaptions(request: CaptionCheckRequest): CaptionCheckReport {
    const raw = this.#requireRaw();
    const requestJson = serializeFiniteOptionsJson(
      request,
      "caption check request",
      "INVALID_CAPTION_OPTIONS",
    );
    const json = callWasm(() => raw.checkCaptions(requestJson));
    return decodeCaptionCheckReport(json);
  }

  rasterSession(options?: RasterOptions): RasterSession {
    const raw = this.#requireRaw();
    const optionsJson =
      options !== undefined ? serializeOptionsJson(options, "raster options") : undefined;
    const rawSession = callWasm(() => raw.rasterSession(optionsJson));
    return makeRasterSession(rawSession);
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
