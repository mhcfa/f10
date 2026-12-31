/// <reference lib="esnext.disposable" preserve="true" />

/**
 * Browser-safe video & temporal rasterization runtime bridge (`RasterSession`, `openRasterSession`,
 * and trimmed animation, spotlight, camera, and transition wire types).
 *
 * Zero `node:*`, `process`, `Buffer`, or FFmpeg dependencies; WASM initializes lazily when a
 * compiled document handle is constructed via `f10-engine`.
 */

import type { RasterSession as WasmRasterSession } from "#f10-wasm";

import type { ChartTarget, PageSelector, RasterFrame, RasterOptions } from "../audit.js";
import { isPositiveU32, parseJson } from "../decode.js";
import { F10Error, isF10Error } from "../errors.js";
import {
  CompiledDocument,
  callWasm,
  serializeOptionsJson,
  unwrapCompiledDocument,
} from "../runtime.js";
import { getOwnProperty, isPlainRecord } from "../validate.js";

// ---------------------------------------------------------------------------
// Pixel size, animation, spotlight, camera, and transition wire types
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

export type TableSection = "header" | "body";

export type EmphasisStyle = "box" | "underline" | "wash";

export type EmphasisFillBlend = "auto" | "multiply" | "screen" | "sourceOver";

export type SvgDrawFillMode = "traceThenFill" | "fade";

export type SvgDrawOrder = "sequential" | "parallel";

export type FrameTarget =
  | { readonly type: "node"; readonly id: string }
  | { readonly type: "span"; readonly id: string }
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
  | {
      readonly type: "tableCell";
      readonly id: string;
      readonly section?: TableSection;
      readonly rowIndex: number;
      readonly colIndex: number;
    }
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
    }
  | {
      readonly type: "diagramAnchor";
      readonly id: string;
      readonly anchor: string;
    }
  | {
      readonly type: "svgElement";
      readonly id: string;
      readonly elementId: string;
    };

export type TransformAnchor = { readonly type: "center" } | { readonly type: "baseline" };

export interface Transform2D {
  readonly translateX?: number;
  readonly translateY?: number;
  readonly scaleX?: number;
  readonly scaleY?: number;
  readonly anchor?: TransformAnchor;
}

export type WipeBounds = "target" | "plotBox";

export interface WipeReveal {
  readonly progress: number;
  readonly bounds?: WipeBounds;
}

export interface StrokeReveal {
  readonly progress: number;
  readonly fillMode?: SvgDrawFillMode;
  readonly order?: SvgDrawOrder;
}

export interface TargetOverride {
  readonly target: FrameTarget;
  readonly opacity?: number;
  readonly transform?: Transform2D;
  readonly wipe?: WipeReveal;
  readonly strokeReveal?: StrokeReveal;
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
  readonly style?: EmphasisStyle;
  readonly strokeColor?: string;
  readonly strokeWidth?: number;
  readonly fillColor?: string;
  readonly fillBlend?: EmphasisFillBlend;
  readonly padding?: number;
  readonly radius?: number;
  readonly progress?: number;
  readonly opacity?: number;
}

export interface SpotlightCutout {
  readonly region: EmphasisBoxRegion;
  readonly padding?: number;
  readonly radius?: number;
  readonly weight?: number;
}

export interface SpotlightSpec {
  readonly cutouts: readonly SpotlightCutout[];
  readonly dimOpacity: number;
  readonly opacity?: number;
}

export interface CameraRect {
  readonly x: number;
  readonly y: number;
  readonly width: number;
  readonly height: number;
}

export interface CameraSpec {
  readonly rect: CameraRect;
}

export interface FrameState {
  readonly overrides?: readonly TargetOverride[];
  readonly emphasisBoxes?: readonly EmphasisBox[];
  readonly spotlight?: SpotlightSpec;
  readonly camera?: CameraSpec;
}

export type SlideDirection = "left" | "right" | "up" | "down";

export type TransitionKind =
  | { readonly type: "fade" }
  | { readonly type: "slide"; readonly direction: SlideDirection }
  | {
      readonly type: "morph";
      readonly exclude?: readonly string[];
      readonly pairs?: readonly { readonly from: string; readonly to: string }[];
    };

export interface TransitionSpec {
  readonly kind: TransitionKind;
  readonly progress: number;
  readonly fromState?: FrameState;
  readonly toState?: FrameState;
}

// ---------------------------------------------------------------------------
// Strict finite-number serialization & JSON decoding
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

// ---------------------------------------------------------------------------
// Stateful RasterSession & free-function WASM bridges
// ---------------------------------------------------------------------------

let makeRasterSession = (_raw: WasmRasterSession): RasterSession => {
  throw new Error("RasterSession factory not initialized");
};

/**
 * Owned stateful pure-Rust rasterization session independent of `CompiledDocument` lifetime.
 * Open via internal `openRasterSession(compiled, options?)` in `ts/src/video/runtime.ts`.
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
  if (!(compiled instanceof CompiledDocument)) {
    throw new F10Error("INVALID_VALUE", "openRasterSession requires a CompiledDocument instance");
  }
  const raw = unwrapCompiledDocument(compiled);
  const optionsJson =
    options !== undefined ? serializeOptionsJson(options, "raster options") : undefined;
  const rawSession = callWasm(() => raw.rasterSession(optionsJson));
  return makeRasterSession(rawSession);
}
