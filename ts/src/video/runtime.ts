/// <reference lib="esnext.disposable" preserve="true" />

/**
 * Browser-safe video & temporal rasterization runtime bridge (`RasterSession`, `openRasterSession`,
 * `checkTextFills`, `TEXT_FILL_DIAGNOSTIC_CODES`, and all 32 animation/transition/text-fill types).
 *
 * Zero `node:*`, `process`, `Buffer`, or FFmpeg dependencies; WASM initializes lazily when a
 * compiled document handle is constructed via `f10-engine`.
 */

import type { RasterSession as WasmRasterSession } from "#f10-wasm";

import type { ChartTarget, PageSelector, RasterFrame, RasterOptions } from "../audit.js";
import type { Severity } from "../diagnostics.js";
import { F10Error, isF10Error } from "../errors.js";
import {
  assertJsonAllowedKeys,
  callWasm,
  isNonNegativeInt,
  isPositiveU32,
  isSeverity,
  parseJson,
  serializeOptionsJson,
  unwrapCompiledDocument,
} from "../runtime.js";
import type { CompiledDocument } from "../runtime.js";
import type { StrokeStyle } from "../spec.js";
import { getOwnProperty, isPlainRecord } from "../validate.js";

// ---------------------------------------------------------------------------
// Pixel size, animation, transition, and dynamic TextFill wire types (32)
// ---------------------------------------------------------------------------

export interface PixelSize {
  readonly width: number;
  readonly height: number;
}

export type ChartRole = "chrome" | "data" | "mark";

export type ChartPart =
  | "shape"
  | "stroke"
  | "connector"
  | "marker"
  | "arrowhead"
  | "leader"
  | "label"
  | "backdrop";

export type FrameTarget =
  | { readonly type: "node"; readonly id: string }
  | { readonly type: "chartRole"; readonly id: string; readonly role: ChartRole }
  | {
      readonly type: "chart";
      readonly id: string;
      readonly target: ChartTarget;
      readonly part?: ChartPart;
    }
  | { readonly type: "tableHeaderRow"; readonly id: string; readonly index: number }
  | { readonly type: "tableBodyRow"; readonly id: string; readonly index: number }
  | { readonly type: "tableColumn"; readonly id: string; readonly index: number }
  | { readonly type: "listItem"; readonly id: string; readonly index: number }
  | { readonly type: "diagramConnector"; readonly id: string; readonly index: number }
  | {
      readonly type: "diagramBusBranch";
      readonly id: string;
      readonly connectorIndex: number;
      readonly branchIndex: number;
    }
  | {
      readonly type: "diagramConnectorLabel";
      readonly id: string;
      readonly connectorIndex: number;
      readonly branchIndex?: number;
      readonly labelIndex: number;
    };

export type TransformAnchor =
  | { readonly type: "center" }
  | { readonly type: "baseline" }
  | { readonly type: "topLeft" }
  | { readonly type: "point"; readonly x: number; readonly y: number };

export interface Transform2D {
  readonly translateX?: number;
  readonly translateY?: number;
  readonly scaleX?: number;
  readonly scaleY?: number;
  readonly rotateDeg?: number;
  readonly anchor?: TransformAnchor;
}

export type WipeDirection = "leftToRight" | "rightToLeft" | "topToBottom" | "bottomToTop";

export type ClipOverride =
  | {
      readonly type: "rect";
      readonly x: number;
      readonly y: number;
      readonly width: number;
      readonly height: number;
    }
  | {
      readonly type: "wipe";
      readonly direction: WipeDirection;
      readonly progress: number;
    };

export type StrokeRevealMode = "sequential" | "perSubpath";

export type ArrowheadReveal = "lateFade" | "trackTip" | "hidden";

export type MarkerReveal = "atEnd" | "alongStroke" | "explicit";

export interface StrokeReveal {
  readonly progress: number;
  readonly mode?: StrokeRevealMode;
  readonly arrowhead?: ArrowheadReveal;
  readonly markers?: MarkerReveal;
}

export type TextRevealUnit = "char" | "word" | "line";

export type TextRevealCutoff =
  | { readonly type: "progress"; readonly progress: number; readonly unit?: TextRevealUnit }
  | { readonly type: "byteOffset"; readonly bytes: number };

export interface TextCursor {
  readonly width?: number;
  readonly color?: string;
  readonly opacity?: number;
}

export interface TextReveal {
  readonly cutoff: TextRevealCutoff;
  readonly cursor?: TextCursor;
}

export interface ImageTransform {
  readonly scale?: number;
  readonly panX?: number;
  readonly panY?: number;
}

export type TextFillFit = "fixed" | "hug";

export interface TextFill {
  readonly text: string;
  readonly fit?: TextFillFit;
}

export interface TargetOverride {
  readonly target: FrameTarget;
  readonly opacity?: number;
  readonly transform?: Transform2D;
  readonly clip?: ClipOverride;
  readonly strokeReveal?: StrokeReveal;
  readonly textReveal?: TextReveal;
  readonly imageTransform?: ImageTransform;
  readonly textFill?: TextFill;
}

export type EmphasisBoxRegion =
  | { readonly type: "target"; readonly target: FrameTarget }
  | {
      readonly type: "rect";
      readonly x: number;
      readonly y: number;
      readonly width: number;
      readonly height: number;
    };

export interface EmphasisBox {
  readonly region: EmphasisBoxRegion;
  readonly strokeColor: string;
  readonly strokeWidth?: number;
  readonly strokeStyle?: StrokeStyle;
  readonly fillColor?: string;
  readonly padding?: number;
  readonly radius?: number;
  readonly opacity?: number;
  readonly scale?: number;
}

export interface FrameState {
  readonly overrides?: readonly TargetOverride[];
  readonly emphasisBoxes?: readonly EmphasisBox[];
}

export type SlideDirection = "left" | "right" | "up" | "down";

export type TransitionKind =
  | { readonly type: "fade" }
  | { readonly type: "slide"; readonly direction: SlideDirection };

export interface TransitionSpec {
  readonly kind: TransitionKind;
  readonly progress: number;
  readonly fromState?: FrameState;
  readonly toState?: FrameState;
}

export const TEXT_FILL_DIAGNOSTIC_CODES = [
  "MISSING_GLYPH",
  "LINE_LIMIT_EXCEEDED",
  "OVERFLOW",
] as const;

export type TextFillDiagnosticCode = (typeof TEXT_FILL_DIAGNOSTIC_CODES)[number];

const TEXT_FILL_DIAGNOSTIC_CODE_SET: ReadonlySet<string> = new Set(TEXT_FILL_DIAGNOSTIC_CODES);

export function isTextFillDiagnosticCode(value: unknown): value is TextFillDiagnosticCode {
  return typeof value === "string" && TEXT_FILL_DIAGNOSTIC_CODE_SET.has(value);
}

export interface TextFillCheckEntry {
  readonly id?: string;
  readonly page: PageSelector;
  readonly target: string;
  readonly text: string;
  readonly maxLines?: number;
}

export interface TextFillCheckRequest {
  readonly maxLines?: number;
  readonly entries: readonly TextFillCheckEntry[];
}

export interface TextFillDiagnostic {
  readonly code: TextFillDiagnosticCode;
  readonly severity: Severity;
  readonly entryIndex: number;
  readonly entryId?: string;
  readonly lineCount: number;
  readonly message: string;
}

export interface TextFillCheckEntryResult {
  readonly entryIndex: number;
  readonly entryId?: string;
  readonly lineCount: number;
  readonly overflowsBox: boolean;
  readonly missingGlyphCount: number;
}

export interface TextFillCheckReport {
  readonly hasErrors: boolean;
  readonly errorCount: number;
  readonly warningCount: number;
  readonly entries: readonly TextFillCheckEntryResult[];
  readonly diagnostics: readonly TextFillDiagnostic[];
}

// ---------------------------------------------------------------------------
// Strict finite-number serialization & JSON report decoding
// ---------------------------------------------------------------------------

function assertFiniteNestedNumbers(value: unknown, context: string, seen: WeakSet<object>): void {
  if (typeof value === "number") {
    if (!Number.isFinite(value)) {
      throw new F10Error(
        "INVALID_FRAME_STATE",
        `${context} contains non-finite number (${String(value)})`,
      );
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
      assertFiniteNestedNumbers(value[idx], `${context}[${idx}]`, seen);
    }
    return;
  }
  if (isPlainRecord(value)) {
    for (const key of Object.keys(value)) {
      assertFiniteNestedNumbers(Reflect.get(value, key), `${context}.${key}`, seen);
    }
  }
}

function serializeFiniteFrameJson(options: unknown, context: string): string {
  assertFiniteNestedNumbers(options, context, new WeakSet<object>());
  try {
    const json = JSON.stringify(options, (key: string, val: unknown): unknown => {
      if (typeof val === "number" && !Number.isFinite(val)) {
        throw new F10Error(
          "INVALID_FRAME_STATE",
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

const TEXT_FILL_REPORT_KEYS: ReadonlySet<string> = new Set([
  "hasErrors",
  "errorCount",
  "warningCount",
  "entries",
  "diagnostics",
]);
const TEXT_FILL_ENTRY_RESULT_KEYS: ReadonlySet<string> = new Set([
  "entryIndex",
  "entryId",
  "lineCount",
  "overflowsBox",
  "missingGlyphCount",
]);
const TEXT_FILL_DIAGNOSTIC_KEYS: ReadonlySet<string> = new Set([
  "code",
  "severity",
  "entryIndex",
  "entryId",
  "lineCount",
  "message",
]);

/**
 * Internal helper decoding and deeply freezing serialized `TextFillCheckReport` JSON from WASM.
 *
 * @internal
 */
export function decodeTextFillCheckReport(raw: string): TextFillCheckReport {
  const parsed = parseJson(raw, "text fill check report");
  if (!isPlainRecord(parsed)) {
    throw new F10Error("INVALID_JSON", "expected text fill check report JSON object");
  }
  assertJsonAllowedKeys(parsed, TEXT_FILL_REPORT_KEYS, "TextFillCheckReport");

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
    throw new F10Error("INVALID_JSON", "malformed TextFillCheckReport payload");
  }

  const entries: TextFillCheckEntryResult[] = [];
  for (let idx = 0; idx < rawEntries.length; idx += 1) {
    const item: unknown = rawEntries[idx];
    if (!isPlainRecord(item)) {
      throw new F10Error("INVALID_JSON", `expected object at text fill report entries[${idx}]`);
    }
    assertJsonAllowedKeys(item, TEXT_FILL_ENTRY_RESULT_KEYS, `TextFillCheckReport.entries[${idx}]`);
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
      throw new F10Error("INVALID_JSON", `malformed TextFillCheckEntryResult at index ${idx}`);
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

  const diagnostics: TextFillDiagnostic[] = [];
  for (let idx = 0; idx < rawDiagnostics.length; idx += 1) {
    const item: unknown = rawDiagnostics[idx];
    if (!isPlainRecord(item)) {
      throw new F10Error("INVALID_JSON", `expected object at text fill report diagnostics[${idx}]`);
    }
    assertJsonAllowedKeys(
      item,
      TEXT_FILL_DIAGNOSTIC_KEYS,
      `TextFillCheckReport.diagnostics[${idx}]`,
    );
    const code = getOwnProperty(item, "code");
    const severity = getOwnProperty(item, "severity");
    const entryIndex = getOwnProperty(item, "entryIndex");
    const entryId = getOwnProperty(item, "entryId");
    const lineCount = getOwnProperty(item, "lineCount");
    const message = getOwnProperty(item, "message");
    if (
      !isTextFillDiagnosticCode(code) ||
      !isSeverity(severity) ||
      !isNonNegativeInt(entryIndex) ||
      (entryId !== undefined && typeof entryId !== "string") ||
      !isNonNegativeInt(lineCount) ||
      typeof message !== "string"
    ) {
      throw new F10Error("INVALID_JSON", `malformed TextFillDiagnostic at index ${idx}`);
    }
    const diag: {
      code: TextFillDiagnosticCode;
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

// ---------------------------------------------------------------------------
// Stateful RasterSession & free-function WASM bridges
// ---------------------------------------------------------------------------

let makeRasterSession = (_raw: WasmRasterSession): RasterSession => {
  throw new Error("RasterSession factory not initialized");
};

/**
 * Owned stateful pure-Rust rasterization session independent of `CompiledDocument` lifetime.
 * Open via `openRasterSession(compiled, options?)` from `"f10-engine/video"`.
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
      state !== undefined ? serializeFiniteFrameJson(state, "frame state") : undefined;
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
      state !== undefined ? serializeFiniteFrameJson(state, "frame state") : undefined;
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
    const transitionJson = serializeFiniteFrameJson(transition, "transition spec");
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
    const transitionJson = serializeFiniteFrameJson(transition, "transition spec");
    return callWasm(() => raw.renderTransitionPng(fromPageJson, toPageJson, transitionJson));
  }
}

/**
 * Opens an owned stateful `RasterSession` over `compiled` for multi-frame animation and transition
 * rendering. Rejects documents with Pass 3 hard errors (`EMIT_BLOCKED`) and invalid raster options
 * (`INVALID_RASTER_OPTIONS`).
 */
export function openRasterSession(
  compiled: CompiledDocument,
  options?: RasterOptions,
): RasterSession {
  const raw = unwrapCompiledDocument(compiled);
  const optionsJson =
    options !== undefined ? serializeOptionsJson(options, "raster options") : undefined;
  const rawSession = callWasm(() => raw.rasterSession(optionsJson));
  return makeRasterSession(rawSession);
}

/**
 * Hermetically checks dynamic `TextFill` entries against authored `box -> text` slots in
 * `compiled` using the exact Pass 3 typography, shaping, and `Pt` overflow engine.
 */
export function checkTextFills(
  compiled: CompiledDocument,
  request: TextFillCheckRequest,
): TextFillCheckReport {
  const raw = unwrapCompiledDocument(compiled);
  const requestJson = serializeFiniteFrameJson(request, "text fill check request");
  const json = callWasm(() => raw.checkTextFills(requestJson));
  return decodeTextFillCheckReport(json);
}
