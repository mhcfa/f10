import { readFileSync } from "node:fs";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { runInNewContext } from "node:vm";

import { describe, expect, it, vi } from "vitest";

import {
  CompiledDocument,
  F10Error,
  FontSet,
  ImageAssets,
  assetBytes,
  assetFile,
  box,
  builtDocument,
  bus,
  busBranch,
  chart,
  compile,
  connectorLabel,
  corridorRoute,
  diagram,
  discMarker,
  document,
  edge,
  elbowRoute,
  exhibit,
  fontDir,
  formatNumber,
  formatSignedDelta,
  fr,
  grid,
  groupedTreemap,
  hasBundledFonts,
  hasPptxSupport,
  hasRasterSupport,
  hasSvgSupport,
  hRule,
  image,
  init,
  initSync,
  isF10Error,
  isInitialized,
  layer,
  list,
  listItem,
  offsetBend,
  page,
  port,
  ratioBend,
  referenceLine,
  row,
  rule,
  sankey,
  sankeyLink,
  sankeyNode,
  sankeyStage,
  spacer,
  span,
  stack,
  strong,
  table,
  tableCell,
  tableColumn,
  tableHeaderRow,
  tableRow,
  text,
  theme,
  timelineBars,
  treemap,
  vRule,
} from "../src/index.js";
import type {
  ArrowHead,
  ChartThemeSpec,
  DocumentSpec,
  DocumentTargets,
  ErrorCode,
  RasterFrame,
  RasterOptions,
  RasterSize,
  WasmResponseLike,
} from "../src/index.js";
import {
  decodeDiagnosticList,
  decodeDocumentSummary,
  decodeDocumentTargets,
  decodeFontFaceInfoList,
} from "../src/decode.js";
import { RasterSession, openRasterSession } from "../src/video/runtime.js";
import type { FrameState, PixelSize, TransitionSpec } from "../src/video/runtime.js";
import {
  DEFAULT_SYNTHETIC_VARIABLE_FAMILY,
  buildSyntheticStaticFont,
  buildSyntheticVariableFont,
} from "./helpers/synthetic-variable-font.js";
import { parseZip } from "./helpers/zip.js";

const REPO_ROOT = resolve(dirname(fileURLToPath(import.meta.url)), "../..");
const WASM_PATH = resolve(REPO_ROOT, "dist/wasm/f10_wasm_bg.wasm");
const INSTRUMENT_SANS_VARIABLE_PATH = resolve(
  REPO_ROOT,
  "crates/f10-fonts/fonts/InstrumentSans-Variable.ttf",
);

const VALID_PNG_1X1 = new Uint8Array([
  137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 1, 0, 0, 0, 1, 8, 2, 0, 0,
  0, 144, 119, 83, 222, 0, 0, 0, 12, 73, 68, 65, 84, 120, 156, 99, 144, 240, 152, 0, 0, 1, 108, 0,
  241, 91, 53, 52, 97, 0, 0, 0, 0, 73, 69, 78, 68, 174, 66, 96, 130,
]);

const VALID_SVG_BYTES = new TextEncoder().encode(
  '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><rect x="2" y="2" width="20" height="20" fill="#1D4ED8"/></svg>',
);

const PDF_HEADER = "%PDF-1.7";

function readWasmBytes(): Uint8Array {
  return new Uint8Array(readFileSync(WASM_PATH));
}

function pdfHeaderOf(bytes: Uint8Array): string {
  return new TextDecoder().decode(bytes.subarray(0, 8));
}

function readWasmTargetFeatures(
  wasmBytes: Uint8Array,
): readonly { readonly prefix: string; readonly name: string }[] {
  if (
    wasmBytes.byteLength < 8 ||
    wasmBytes[0] !== 0x00 ||
    wasmBytes[1] !== 0x61 ||
    wasmBytes[2] !== 0x73 ||
    wasmBytes[3] !== 0x6d
  ) {
    throw new Error("invalid WASM magic header");
  }
  const features: { readonly prefix: string; readonly name: string }[] = [];
  const decoder = new TextDecoder();
  let offset = 8;
  const readUleb128 = (limit: number): number => {
    let result = 0;
    let shift = 0;
    while (offset < limit) {
      const byte = wasmBytes[offset] ?? 0;
      offset += 1;
      result |= (byte & 0x7f) << shift;
      if ((byte & 0x80) === 0) {
        return result >>> 0;
      }
      shift += 7;
    }
    throw new Error("truncated LEB128 in WASM binary");
  };
  while (offset < wasmBytes.byteLength) {
    const sectionId = wasmBytes[offset] ?? 0;
    offset += 1;
    const sectionLen = readUleb128(wasmBytes.byteLength);
    const sectionEnd = offset + sectionLen;
    if (sectionEnd > wasmBytes.byteLength) {
      throw new Error("truncated WASM section");
    }
    if (sectionId === 0) {
      const nameLen = readUleb128(sectionEnd);
      const sectionName = decoder.decode(wasmBytes.subarray(offset, offset + nameLen));
      offset += nameLen;
      if (sectionName === "target_features") {
        const count = readUleb128(sectionEnd);
        for (let i = 0; i < count; i += 1) {
          const prefixByte = wasmBytes[offset] ?? 0;
          offset += 1;
          const prefix = String.fromCharCode(prefixByte);
          const len = readUleb128(sectionEnd);
          const name = decoder.decode(wasmBytes.subarray(offset, offset + len));
          offset += len;
          features.push({ prefix, name });
        }
      }
    }
    offset = sectionEnd;
  }
  return features;
}

function invokeRawOpenRasterSession(doc: CompiledDocument, rawOptions: unknown): unknown {
  return Reflect.apply(openRasterSession, undefined, [doc, rawOptions]);
}

function invokeRawCompiledMethod(
  doc: CompiledDocument,
  methodName: "emitPng" | "emitFrame",
  pageSel: unknown,
  rawOptions?: unknown,
): unknown {
  const method: unknown = Reflect.get(doc, methodName);
  if (typeof method !== "function") {
    throw new Error(`expected ${methodName} method on CompiledDocument`);
  }
  return Reflect.apply(method, doc, rawOptions === undefined ? [pageSel] : [pageSel, rawOptions]);
}

function invokeRawEmitPng(doc: CompiledDocument, pageSel: unknown, rawOptions?: unknown): unknown {
  return invokeRawCompiledMethod(doc, "emitPng", pageSel, rawOptions);
}

function invokeRawEmitFrame(
  doc: CompiledDocument,
  pageSel: unknown,
  rawOptions?: unknown,
): unknown {
  return invokeRawCompiledMethod(doc, "emitFrame", pageSel, rawOptions);
}

function invokeRawSessionMethod(
  session: RasterSession,
  methodName: "pagePixelSize" | "renderFrame" | "renderPng",
  rawPage: unknown,
  rawState?: unknown,
): unknown {
  const method: unknown = Reflect.get(session, methodName);
  if (typeof method !== "function") {
    throw new Error(`expected ${methodName} method on RasterSession`);
  }
  return Reflect.apply(method, session, rawState === undefined ? [rawPage] : [rawPage, rawState]);
}

function invokeRawEmitPptx(doc: CompiledDocument, rawOptions: unknown): unknown {
  const method: unknown = Reflect.get(doc, "emitPptx");
  if (typeof method !== "function") {
    throw new Error("expected emitPptx method on CompiledDocument");
  }
  return Reflect.apply(method, doc, [rawOptions]);
}

function baseTheme() {
  return theme({
    colors: {
      ink: "#111827",
      muted: "#6B7280",
      surface: "#F9FAFB",
    },
    fonts: {
      sans: ["Instrument Sans"],
      mono: ["JetBrains Mono"],
    },
    textStyles: {
      body: {
        fontRole: "sans",
        size: 11,
        weight: 400,
        leading: 15,
        color: "ink",
      },
      title: {
        fontRole: "sans",
        size: 18,
        weight: 700,
        leading: 24,
        color: "ink",
      },
    },
  });
}

function makeSimpleSpec(title = "Runtime Test"): DocumentSpec {
  return document({
    metadata: { title },
    defaultPageSize: { width: 400, height: 240 },
    themes: { light: baseTheme() },
    defaultTheme: "light",
    pages: [
      page(
        { id: "p1", bookmark: "First" },
        box({ padding: 16 }, text("body", "Hello from f10 WASM runtime.")),
      ),
    ],
  });
}

function makeOverflowSpec(): DocumentSpec {
  return document({
    metadata: { title: "Overflow Deck" },
    defaultPageSize: { width: 200, height: 60 },
    themes: { light: baseTheme() },
    defaultTheme: "light",
    pages: [
      page(
        { id: "p1", fill: "#F9FAFB" },
        box(
          { label: "tight-box", height: 24 },
          text(
            "body",
            "This paragraph is intentionally long enough to wrap across several lines and overflow the 24pt box height.",
            { label: "overflow-text" },
          ),
        ),
      ),
      page({ id: "p2" }, text("body", "Clean second page.")),
    ],
  });
}

function expectF10Error(
  fn: () => unknown,
  expectedCode: ErrorCode,
  expectedAstPath?: string,
  options?: { readonly expectCause?: boolean },
): F10Error {
  let caught: unknown;
  try {
    fn();
  } catch (err: unknown) {
    caught = err;
  }
  expect(isF10Error(caught)).toBe(true);
  expect(caught).toBeInstanceOf(F10Error);
  if (!isF10Error(caught)) {
    throw new Error(`expected F10Error(${expectedCode}), got ${String(caught)}`);
  }
  expect(caught.code).toBe(expectedCode);
  expect(caught.message.length).toBeGreaterThan(0);
  if (expectedAstPath === undefined) {
    expect(Object.hasOwn(caught, "astPath")).toBe(false);
    expect(caught.astPath).toBeUndefined();
  } else {
    expect(Object.hasOwn(caught, "astPath")).toBe(true);
    expect(caught.astPath).toBe(expectedAstPath);
  }
  if (options?.expectCause === true) {
    expect(caught.cause).toBeInstanceOf(Error);
  }
  return caught;
}

function makeBoxedNumber(value: number): object {
  const boxed: unknown = Reflect.construct(Number, [value]);
  if (typeof boxed !== "object" || boxed === null) {
    throw new Error("expected boxed Number object");
  }
  return boxed;
}

describe("Scenario 1: uninitialized guard, idempotent init, and capability probes", () => {
  it("guards all runtime entrypoints before initialization and stays uninitialized on failed init", async () => {
    expect(isInitialized()).toBe(false);

    const spec = makeSimpleSpec();
    const calls: readonly (() => unknown)[] = [
      () => hasBundledFonts(),
      () => hasPptxSupport(),
      () => hasRasterSupport(),
      () => hasSvgSupport(),
      () => formatNumber(42),
      () => formatSignedDelta(42),
      () => new FontSet(),
      () => FontSet.withBundledLatin(),
      () => new ImageAssets(),
      () => compile(spec),
    ];

    for (const call of calls) {
      const err = expectF10Error(call, "NOT_INITIALIZED");
      expect(err.message).toMatch(/not initialized/i);
    }

    const failedResponse: WasmResponseLike = {
      ok: false,
      status: 404,
      statusText: "Not Found",
      url: "https://example.invalid/f10_wasm_bg.wasm",
      arrayBuffer: () => Promise.resolve(new ArrayBuffer(0)),
    };
    let failedRespErr: unknown;
    try {
      await init(failedResponse);
    } catch (err: unknown) {
      failedRespErr = err;
    }
    expect(isF10Error(failedRespErr)).toBe(true);
    if (isF10Error(failedRespErr)) {
      expect(failedRespErr.code).toBe("INIT_FAILED");
      expect(failedRespErr.message).toContain("404");
      expect(Object.hasOwn(failedRespErr, "astPath")).toBe(false);
    }
    expect(isInitialized()).toBe(false);

    // Corrupt WASM bytes throw/reject F10Error("INIT_FAILED") with cause and stay uninitialized.
    const corruptBytes = new Uint8Array([0x00, 0x61, 0x73, 0x6d, 0xff, 0xff]);
    const syncCorruptErr = expectF10Error(() => initSync(corruptBytes), "INIT_FAILED", undefined, {
      expectCause: true,
    });
    expect(syncCorruptErr.cause).toBeDefined();
    expect(isInitialized()).toBe(false);

    let asyncCorruptErr: unknown;
    try {
      await init(corruptBytes);
    } catch (err: unknown) {
      asyncCorruptErr = err;
    }
    expect(isF10Error(asyncCorruptErr)).toBe(true);
    if (isF10Error(asyncCorruptErr)) {
      expect(asyncCorruptErr.code).toBe("INIT_FAILED");
      expect(asyncCorruptErr.cause).toBeInstanceOf(Error);
      expect(Object.hasOwn(asyncCorruptErr, "astPath")).toBe(false);
    }
    expect(isInitialized()).toBe(false);
  });

  it("initializes idempotently via initSync and init and reports default capabilities", async () => {
    const wasmBytes = readWasmBytes();

    initSync(wasmBytes);
    expect(isInitialized()).toBe(true);

    // Repeated sync and async init calls are idempotent no-ops.
    initSync(wasmBytes);
    await init(wasmBytes);
    await init();
    expect(isInitialized()).toBe(true);
    expect(hasBundledFonts()).toBe(true);
    expect(hasPptxSupport()).toBe(true);
    expect(hasRasterSupport()).toBe(true);
    expect(hasSvgSupport()).toBe(true);
  });

  it("initializes cleanly via async init() with WasmResponseLike and raw bytes in isolated modules", async () => {
    const wasmBytes = readWasmBytes();
    const arrayBuf = new ArrayBuffer(wasmBytes.byteLength);
    new Uint8Array(arrayBuf).set(wasmBytes);

    vi.resetModules();
    const responseMod = await import("../src/runtime.js");
    expect(responseMod.isInitialized()).toBe(false);

    const responseLike: WasmResponseLike = {
      ok: true,
      status: 200,
      statusText: "OK",
      url: "https://example.invalid/f10_wasm_bg.wasm",
      arrayBuffer: () => Promise.resolve(arrayBuf),
    };
    await responseMod.init(responseLike);
    expect(responseMod.isInitialized()).toBe(true);
    expect(responseMod.hasBundledFonts()).toBe(true);
    expect(responseMod.hasPptxSupport()).toBe(true);
    expect(responseMod.hasRasterSupport()).toBe(true);
    expect(responseMod.hasSvgSupport()).toBe(true);

    // Direct raw Uint8Array bytes (with non-zero byteOffset subarray) on a fresh module.
    const padded = new Uint8Array(wasmBytes.byteLength + 16);
    padded.set(wasmBytes, 8);
    const wasmSubarray = padded.subarray(8, 8 + wasmBytes.byteLength);

    vi.resetModules();
    const bytesMod = await import("../src/runtime.js");
    expect(bytesMod.isInitialized()).toBe(false);
    await bytesMod.init(wasmSubarray);
    expect(bytesMod.isInitialized()).toBe(true);
    expect(bytesMod.hasBundledFonts()).toBe(true);
    expect(bytesMod.hasPptxSupport()).toBe(true);
    expect(bytesMod.hasRasterSupport()).toBe(true);
    expect(bytesMod.hasSvgSupport()).toBe(true);
    vi.resetModules();
  });

  it("rejects initSync() while an async init() is in progress without clobbering WASM state", async () => {
    const wasmBytes = readWasmBytes();

    vi.resetModules();
    const freshMod = await import("../src/runtime.js");
    expect(freshMod.isInitialized()).toBe(false);

    let releaseStream: (() => void) | undefined;
    const streamGate = new Promise<void>((resolveGate) => {
      releaseStream = resolveGate;
    });
    const stream = new ReadableStream<Uint8Array>({
      async start(controller) {
        await streamGate;
        controller.enqueue(wasmBytes);
        controller.close();
      },
    });
    const delayedResponse = new Response(stream, {
      status: 200,
      headers: { "Content-Type": "application/wasm" },
    });

    const pendingInit = freshMod.init(delayedResponse);
    const freshErrors = await import("../src/errors.js");
    const spec = makeSimpleSpec();
    const concurrentCalls: readonly (() => unknown)[] = [
      () => freshMod.initSync(wasmBytes),
      () => freshMod.hasBundledFonts(),
      () => freshMod.hasPptxSupport(),
      () => freshMod.hasRasterSupport(),
      () => freshMod.hasSvgSupport(),
      () => freshMod.formatNumber(12),
      () => freshMod.formatSignedDelta(12),
      () => new freshMod.FontSet(),
      () => freshMod.FontSet.withBundledLatin(),
      () => new freshMod.ImageAssets(),
      () => freshMod.compile(spec),
    ];
    for (const call of concurrentCalls) {
      let caught: unknown;
      try {
        call();
      } catch (err: unknown) {
        caught = err;
      }
      expect(freshErrors.isF10Error(caught)).toBe(true);
      if (freshErrors.isF10Error(caught)) {
        expect(caught.code).toBe("INIT_IN_PROGRESS");
        expect(Object.hasOwn(caught, "astPath")).toBe(false);
      }
    }
    expect(freshMod.isInitialized()).toBe(false);

    // Concurrent init() shares the in-flight promise.
    const joinedInit = freshMod.init(delayedResponse);
    expect(joinedInit).toBe(pendingInit);

    releaseStream?.();
    await pendingInit;

    expect(freshMod.isInitialized()).toBe(true);
    using fonts = freshMod.FontSet.withBundledLatin();
    expect(fonts.blobCount()).toBe(6);
    expect(fonts.familyNames()).toEqual(["Instrument Sans", "JetBrains Mono", "Newsreader"]);
    vi.resetModules();
  });

  it("allows initSync() to succeed after a failed async init()", async () => {
    const wasmBytes = readWasmBytes();

    vi.resetModules();
    const freshMod = await import("../src/runtime.js");

    const failedResponse: WasmResponseLike = {
      ok: false,
      status: 500,
      statusText: "Internal Server Error",
      url: "https://example.invalid/f10_wasm_bg.wasm",
      arrayBuffer: () => Promise.resolve(new ArrayBuffer(0)),
    };
    const freshErrors = await import("../src/errors.js");
    let rejected: unknown;
    try {
      await freshMod.init(failedResponse);
    } catch (err: unknown) {
      rejected = err;
    }
    expect(freshErrors.isF10Error(rejected)).toBe(true);
    if (freshErrors.isF10Error(rejected)) {
      expect(rejected.code).toBe("INIT_FAILED");
      expect(rejected.message).toContain("500");
      expect(Object.hasOwn(rejected, "astPath")).toBe(false);
    }
    expect(freshMod.isInitialized()).toBe(false);

    // Rejecting arrayBuffer() wraps underlying error as cause on F10Error("INIT_FAILED").
    const rootCause = new Error("socket closed");
    const rejectingResponse: WasmResponseLike = {
      ok: true,
      status: 200,
      statusText: "OK",
      url: "https://example.invalid/f10_wasm_bg.wasm",
      arrayBuffer: () => Promise.reject(rootCause),
    };
    let readRejected: unknown;
    try {
      await freshMod.init(rejectingResponse);
    } catch (err: unknown) {
      readRejected = err;
    }
    expect(freshErrors.isF10Error(readRejected)).toBe(true);
    if (freshErrors.isF10Error(readRejected)) {
      expect(readRejected.code).toBe("INIT_FAILED");
      expect(readRejected.cause).toBe(rootCause);
      expect(Object.hasOwn(readRejected, "astPath")).toBe(false);
    }
    expect(freshMod.isInitialized()).toBe(false);

    freshMod.initSync(wasmBytes);
    expect(freshMod.isInitialized()).toBe(true);
    expect(freshMod.hasBundledFonts()).toBe(true);
    vi.resetModules();
  });
});

describe("Scenario 2: reusable handles and deterministic disposal", () => {
  it("supports reusable FontSet/ImageAssets, idempotent dispose(), using blocks, and post-dispose guards", () => {
    const ttfBytes = new Uint8Array(readFileSync(INSTRUMENT_SANS_VARIABLE_PATH));

    const emptyFonts = new FontSet();
    expect(emptyFonts.disposed).toBe(false);
    expect(emptyFonts.blobCount()).toBe(0);
    expect(emptyFonts.faceCount()).toBe(0);
    expect(emptyFonts.hasFamily("Instrument Sans")).toBe(false);
    expect(emptyFonts.familyNames()).toEqual([]);
    expect(emptyFonts.faces()).toEqual([]);

    const registered = emptyFonts.register(ttfBytes);
    expect(registered).toHaveLength(1);
    expect(registered[0]?.family).toBe("Instrument Sans");
    expect(emptyFonts.blobCount()).toBe(1);
    expect(emptyFonts.faceCount()).toBe(1);
    expect(emptyFonts.hasFamily("instrument sans")).toBe(true);
    emptyFonts.dispose();
    expect(emptyFonts.disposed).toBe(true);
    emptyFonts.dispose(); // idempotent no-op
    expectF10Error(() => emptyFonts.blobCount(), "HANDLE_DISPOSED");
    expectF10Error(() => emptyFonts.faceCount(), "HANDLE_DISPOSED");
    expectF10Error(() => emptyFonts.hasFamily("Instrument Sans"), "HANDLE_DISPOSED");
    expectF10Error(() => emptyFonts.familyNames(), "HANDLE_DISPOSED");
    expectF10Error(() => emptyFonts.faces(), "HANDLE_DISPOSED");
    expectF10Error(() => emptyFonts.register(ttfBytes), "HANDLE_DISPOSED");

    const fonts = FontSet.withBundledLatin();
    expect(fonts.blobCount()).toBe(6);
    expect(fonts.faceCount()).toBe(6);
    expect(fonts.hasFamily("Instrument Sans")).toBe(true);
    expect(fonts.hasFamily("JetBrains Mono")).toBe(true);
    expect(fonts.hasFamily("Newsreader")).toBe(true);
    expect(fonts.familyNames()).toEqual(["Instrument Sans", "JetBrains Mono", "Newsreader"]);
    const bundledFaces = fonts.faces();
    expect(bundledFaces).toHaveLength(6);
    const instrumentAxes = [
      { tag: "wdth", min: 75, default: 100, max: 100 },
      { tag: "wght", min: 400, default: 400, max: 700 },
    ];
    const monoAxes = [{ tag: "wght", min: 100, default: 400, max: 800 }];
    const serifAxes = [
      { tag: "wght", min: 200, default: 400, max: 800 },
      { tag: "opsz", min: 6, default: 18, max: 72 },
    ];
    expect(bundledFaces).toEqual([
      {
        id: 0,
        blobId: 0,
        faceIndex: 0,
        family: "Instrument Sans",
        weight: 400,
        slant: "normal",
        axes: instrumentAxes,
      },
      {
        id: 1,
        blobId: 1,
        faceIndex: 0,
        family: "Instrument Sans",
        weight: 400,
        slant: "italic",
        axes: instrumentAxes,
      },
      {
        id: 2,
        blobId: 2,
        faceIndex: 0,
        family: "JetBrains Mono",
        weight: 400,
        slant: "normal",
        axes: monoAxes,
      },
      {
        id: 3,
        blobId: 3,
        faceIndex: 0,
        family: "JetBrains Mono",
        weight: 400,
        slant: "italic",
        axes: monoAxes,
      },
      {
        id: 4,
        blobId: 4,
        faceIndex: 0,
        family: "Newsreader",
        weight: 400,
        slant: "normal",
        axes: serifAxes,
      },
      {
        id: 5,
        blobId: 5,
        faceIndex: 0,
        family: "Newsreader",
        weight: 400,
        slant: "italic",
        axes: serifAxes,
      },
    ]);
    for (const face of bundledFaces) {
      expect(Object.isFrozen(face)).toBe(true);
      expect(Object.isFrozen(face.axes)).toBe(true);
      for (const axis of face.axes ?? []) {
        expect(Object.isFrozen(axis)).toBe(true);
      }
    }

    const images = new ImageAssets();
    expect(images.len()).toBe(0);
    expect(images.isEmpty()).toBe(true);
    expect(images.containsKey("hero")).toBe(false);
    expect(images.keys()).toEqual([]);

    images.insert("hero", VALID_PNG_1X1);
    expect(images.len()).toBe(1);
    expect(images.isEmpty()).toBe(false);
    expect(images.containsKey("hero")).toBe(true);
    expect(images.keys()).toEqual(["hero"]);

    const imageSpec = document({
      defaultPageSize: { width: 320, height: 200 },
      themes: { light: baseTheme() },
      defaultTheme: "light",
      pages: [page({}, image("hero", { width: 80, height: 80, fit: "cover" }))],
    });

    const doc1 = compile(makeSimpleSpec("Doc 1"), { fonts, images });
    const doc2 = compile(imageSpec, { fonts, images });
    expect(doc1).toBeInstanceOf(CompiledDocument);

    // Caller disposes FontSet and ImageAssets before emitting PDFs; compiled docs remain valid.
    fonts.dispose();
    fonts.dispose();
    images.dispose();
    images.dispose();
    expect(fonts.disposed).toBe(true);
    expect(images.disposed).toBe(true);
    expectF10Error(() => images.insert("after", VALID_PNG_1X1), "HANDLE_DISPOSED");
    expectF10Error(() => images.len(), "HANDLE_DISPOSED");
    expectF10Error(() => images.isEmpty(), "HANDLE_DISPOSED");
    expectF10Error(() => images.containsKey("hero"), "HANDLE_DISPOSED");
    expectF10Error(() => images.keys(), "HANDLE_DISPOSED");
    expectF10Error(() => compile(makeSimpleSpec(), { fonts }), "HANDLE_DISPOSED");
    expectF10Error(() => compile(makeSimpleSpec(), { images }), "HANDLE_DISPOSED");

    const pdf1 = doc1.emitPdf();
    const pdf2 = doc2.emitPdf();
    expect(pdfHeaderOf(pdf1)).toBe(PDF_HEADER);
    expect(pdfHeaderOf(pdf2)).toBe(PDF_HEADER);

    doc1.dispose();
    doc1.dispose();
    doc2.dispose();
    expect(doc1.disposed).toBe(true);
    expectF10Error(() => doc1.diagnostics(), "HANDLE_DISPOSED");
    expectF10Error(() => doc1.hasErrors(), "HANDLE_DISPOSED");
    expectF10Error(() => doc1.summary(), "HANDLE_DISPOSED");
    expectF10Error(() => doc1.toMarkdown(), "HANDLE_DISPOSED");
    expectF10Error(() => doc1.emitPdf(), "HANDLE_DISPOSED");
    expectF10Error(() => doc1.emitDebugPdf(), "HANDLE_DISPOSED");
    expectF10Error(() => doc1.emitPptx(), "HANDLE_DISPOSED");

    // Explicit `using` scope auto-disposal.
    let scopedFonts: FontSet;
    let scopedImages: ImageAssets;
    let scopedDoc: CompiledDocument;
    {
      using fs = FontSet.withBundledLatin();
      using imgs = new ImageAssets();
      imgs.insert("logo", VALID_SVG_BYTES);
      using compiled = compile(makeSimpleSpec("Using Scope"), { fonts: fs, images: imgs });
      scopedFonts = fs;
      scopedImages = imgs;
      scopedDoc = compiled;
      expect(scopedFonts.disposed).toBe(false);
      expect(scopedImages.disposed).toBe(false);
      expect(scopedDoc.disposed).toBe(false);
      expect(pdfHeaderOf(compiled.emitPdf())).toBe(PDF_HEADER);
    }
    expect(scopedFonts.disposed).toBe(true);
    expect(scopedImages.disposed).toBe(true);
    expect(scopedDoc.disposed).toBe(true);
  });
});

describe("Scenario 3: F10Error rehydration and S16 pre-validation boundary", () => {
  it("rehydrates Pass 1, Pass 2, Pass 4, and font/image boundary errors into genuine F10Error instances", () => {
    // S16 finite-number pre-validation (NaN / Infinity)
    const nanSpec: DocumentSpec = {
      ...makeSimpleSpec(),
      defaultPageSize: { width: Number.NaN, height: 240 },
    };
    expectF10Error(() => compile(nanSpec), "INVALID_VALUE", "defaultPageSize.width");

    const infSpec: DocumentSpec = {
      ...makeSimpleSpec(),
      defaultPageSize: { width: 400, height: Number.POSITIVE_INFINITY },
    };
    expectF10Error(() => compile(infSpec), "INVALID_VALUE", "defaultPageSize.height");

    // Pass 1: UNKNOWN_THEME
    const unknownThemeSpec: DocumentSpec = {
      ...makeSimpleSpec(),
      defaultTheme: "missing-theme",
    };
    expectF10Error(() => compile(unknownThemeSpec), "UNKNOWN_THEME", "defaultTheme", {
      expectCause: true,
    });

    // Pass 2: UNKNOWN_FONT_FAMILY
    const unknownFontSpec = document({
      defaultPageSize: { width: 400, height: 240 },
      themes: {
        light: theme({
          colors: { ink: "#111827" },
          fonts: { sans: ["Nonexistent Font Family"] },
          textStyles: {
            body: { fontRole: "sans", size: 11, weight: 400, leading: 15, color: "ink" },
          },
        }),
      },
      defaultTheme: "light",
      pages: [page({}, text("body", "hello"))],
    });
    expectF10Error(
      () => compile(unknownFontSpec),
      "UNKNOWN_FONT_FAMILY",
      'themes["light"].fonts["sans"][0]',
      { expectCause: true },
    );

    // Pass 2: UNKNOWN_IMAGE_ASSET
    const missingImgSpec = document({
      defaultPageSize: { width: 400, height: 240 },
      themes: { light: baseTheme() },
      defaultTheme: "light",
      pages: [page({}, image("missing-key", { width: 64, height: 64 }))],
    });
    expectF10Error(
      () => compile(missingImgSpec),
      "UNKNOWN_IMAGE_ASSET",
      "pages[0].root.child.key",
      {
        expectCause: true,
      },
    );

    // FontSet.register: INVALID_FONT and non-Uint8Array INVALID_VALUE (no astPath)
    {
      using fonts = new FontSet();
      expectF10Error(
        () => fonts.register(new Uint8Array([1, 2, 3, 4])),
        "INVALID_FONT",
        undefined,
        {
          expectCause: true,
        },
      );
      expectF10Error(
        () => {
          const registerMethod: unknown = Reflect.get(fonts, "register");
          if (typeof registerMethod === "function") {
            Reflect.apply(registerMethod, fonts, [[1, 2, 3]]);
          }
        },
        "INVALID_VALUE",
        undefined,
        { expectCause: true },
      );
    }

    // ImageAssets.insert: detached Uint8Array -> INVALID_VALUE (no astPath)
    {
      using images = new ImageAssets();
      const buf = new ArrayBuffer(4);
      const detached = new Uint8Array(buf);
      buf.transfer();
      expectF10Error(() => images.insert("bad", detached), "INVALID_VALUE", undefined, {
        expectCause: true,
      });
    }

    // Pass 4: EMIT_BLOCKED and INVALID_PAGE_SELECTOR (no astPath)
    {
      using overflowing = compile(makeOverflowSpec());
      expectF10Error(() => overflowing.emitPdf(), "EMIT_BLOCKED", undefined, { expectCause: true });
      expectF10Error(
        () => overflowing.toMarkdown("layout", { pages: ["does-not-exist"] }),
        "INVALID_PAGE_SELECTOR",
        undefined,
        { expectCause: true },
      );
      expectF10Error(
        () => overflowing.toMarkdown("layout", { pages: [99] }),
        "INVALID_PAGE_SELECTOR",
        undefined,
        { expectCause: true },
      );
      expectF10Error(
        () => overflowing.emitDebugPdf({ pages: [] }),
        "INVALID_PAGE_SELECTOR",
        undefined,
        { expectCause: true },
      );
    }
  });
});

describe("Scenario 4: browser-safe compile() with DocumentSpec and BuiltDocument", () => {
  it("compiles DocumentSpec and BuiltDocument(assetBytes) deterministically without mutating inputs", () => {
    const spec = makeSimpleSpec("Determinism Check");
    let pdfA: Uint8Array;
    let pdfB: Uint8Array;
    {
      using d1 = compile(spec);
      pdfA = d1.emitPdf();
    }
    {
      using fonts = FontSet.withBundledLatin();
      using d2 = compile(spec, { fonts });
      pdfB = d2.emitPdf();
    }
    expect(pdfHeaderOf(pdfA)).toBe(PDF_HEADER);
    expect(pdfA).toEqual(pdfB);

    const pngCopy = new Uint8Array(VALID_PNG_1X1);
    const svgCopy = new Uint8Array(VALID_SVG_BYTES);
    const built = builtDocument({
      spec: document({
        metadata: { title: "Media Built" },
        defaultPageSize: { width: 320, height: 200 },
        themes: { light: baseTheme() },
        defaultTheme: "light",
        pages: [
          page({}, box({ padding: 12 }, image("photo", { width: 100, height: 60, fit: "cover" }))),
          page({}, box({ padding: 12 }, image("badge", { width: 40, height: 40, fit: "contain" }))),
        ],
      }),
      assets: {
        photo: assetBytes(pngCopy),
        badge: assetBytes(svgCopy),
      },
    });
    const beforeSnapshot = JSON.stringify(built.spec);

    let builtPdf1: Uint8Array;
    let builtPdf2: Uint8Array;
    {
      using c1 = compile(built);
      expect(c1.diagnostics()).toEqual([]);
      expect(c1.hasErrors()).toBe(false);
      builtPdf1 = c1.emitPdf();
    }
    {
      using c2 = compile(built);
      builtPdf2 = c2.emitPdf();
    }
    expect(pdfHeaderOf(builtPdf1)).toBe(PDF_HEADER);
    expect(builtPdf1).toEqual(builtPdf2);
    expect(JSON.stringify(built.spec)).toBe(beforeSnapshot);
    expect(pngCopy).toEqual(VALID_PNG_1X1);
    expect(svgCopy).toEqual(VALID_SVG_BYTES);

    // Empty BuiltDocument.assets `{}` may be combined with explicit options.images.
    {
      using images = new ImageAssets();
      images.insert("photo", VALID_PNG_1X1);
      const emptyAssetsBuilt = builtDocument({
        spec: document({
          defaultPageSize: { width: 200, height: 150 },
          themes: { light: baseTheme() },
          defaultTheme: "light",
          pages: [page({}, image("photo", { width: 40, height: 40 }))],
        }),
        assets: {},
      });
      using compiled = compile(emptyAssetsBuilt, { images });
      expect(pdfHeaderOf(compiled.emitPdf())).toBe(PDF_HEADER);
    }
  });

  it("rejects assetFile entries and non-empty BuiltDocument.assets combined with options.images", () => {
    const fileBuilt = builtDocument({
      spec: makeSimpleSpec(),
      assets: { hero: assetFile("./hero.png") },
    });
    expectF10Error(() => compile(fileBuilt), "INVALID_VALUE");

    const bytesBuilt = builtDocument({
      spec: makeSimpleSpec(),
      assets: { hero: assetBytes(VALID_PNG_1X1) },
    });
    {
      using images = new ImageAssets();
      expectF10Error(() => compile(bytesBuilt, { images }), "INVALID_VALUE");
    }
  });

  it("supports BuiltDocument.fonts assetBytes and bundledLatin: false in browser-safe compile(), rejecting file/dir and options.fonts conflicts (Scenario 3)", () => {
    const ttfPath = resolve(
      dirname(fileURLToPath(import.meta.url)),
      "../../crates/f10-fonts/fonts/InstrumentSans-Variable.ttf",
    );
    const ttfBytes = new Uint8Array(readFileSync(ttfPath));

    const sansOnlySpec = document({
      defaultPageSize: { width: 240, height: 120 },
      themes: {
        light: theme({
          colors: { ink: "#111827" },
          fonts: { sans: ["Instrument Sans"] },
          textStyles: {
            body: { fontRole: "sans", size: 11, weight: 400, leading: 15, color: "ink" },
          },
        }),
      },
      defaultTheme: "light",
      pages: [page({}, text("body", "Browser bytes-only font compile"))],
    });

    // BuiltDocument with assetBytes + bundledLatin: false compiles cleanly using only supplied bytes and disposes temporary handles
    const bytesOnlyDoc = builtDocument({
      spec: sansOnlySpec,
      fonts: [assetBytes(ttfBytes)],
      bundledLatin: false,
    });
    const fontDisposeSpy = vi.spyOn(FontSet.prototype, "dispose");
    const imageDisposeSpy = vi.spyOn(ImageAssets.prototype, "dispose");
    try {
      {
        using compiled = compile(bytesOnlyDoc);
        expect(compiled.hasErrors()).toBe(false);
        expect(pdfHeaderOf(compiled.emitPdf())).toBe(PDF_HEADER);
      }
      expect(fontDisposeSpy).toHaveBeenCalledTimes(1);
      expect(imageDisposeSpy).toHaveBeenCalledTimes(1);

      // BuiltDocument with both assetBytes fonts and image assets disposes both temporary handles
      fontDisposeSpy.mockClear();
      imageDisposeSpy.mockClear();
      const fontsAndImgSpec = document({
        defaultPageSize: { width: 240, height: 120 },
        themes: {
          light: theme({
            colors: { ink: "#111827" },
            fonts: { sans: ["Instrument Sans"] },
            textStyles: {
              body: { fontRole: "sans", size: 11, weight: 400, leading: 15, color: "ink" },
            },
          }),
        },
        defaultTheme: "light",
        pages: [page({}, image("dot", { width: 16, height: 16 }))],
      });
      {
        using compiled = compile(
          builtDocument({
            spec: fontsAndImgSpec,
            assets: { dot: assetBytes(VALID_PNG_1X1) },
            fonts: [assetBytes(ttfBytes)],
            bundledLatin: false,
          }),
        );
        expect(compiled.hasErrors()).toBe(false);
      }
      expect(fontDisposeSpy).toHaveBeenCalledTimes(1);
      expect(imageDisposeSpy).toHaveBeenCalledTimes(1);

      // bundledLatin: false without JetBrains Mono fails Pass 2 UNKNOWN_FONT_FAMILY and disposes temporary FontSet
      const monoSpec = document({
        defaultPageSize: { width: 240, height: 120 },
        themes: {
          light: theme({
            colors: { ink: "#111827" },
            fonts: { mono: ["JetBrains Mono"] },
            textStyles: {
              body: { fontRole: "mono", size: 11, weight: 400, leading: 15, color: "ink" },
            },
          }),
        },
        defaultTheme: "light",
        pages: [page({}, text("body", "Needs mono"))],
      });
      fontDisposeSpy.mockClear();
      expectF10Error(
        () =>
          compile(
            builtDocument({ spec: monoSpec, fonts: [assetBytes(ttfBytes)], bundledLatin: false }),
          ),
        "UNKNOWN_FONT_FAMILY",
        'themes["light"].fonts["mono"][0]',
        { expectCause: true },
      );
      expect(fontDisposeSpy).toHaveBeenCalledTimes(1);

      fontDisposeSpy.mockClear();
      expectF10Error(
        () => compile(builtDocument({ spec: monoSpec, bundledLatin: false })),
        "UNKNOWN_FONT_FAMILY",
        'themes["light"].fonts["mono"][0]',
        { expectCause: true },
      );
      expect(fontDisposeSpy).toHaveBeenCalledTimes(1);

      // Corrupt font bytes fail with INVALID_FONT and dispose temporary FontSet cleanly
      fontDisposeSpy.mockClear();
      expectF10Error(
        () =>
          compile(
            builtDocument({
              spec: sansOnlySpec,
              fonts: [assetBytes(new Uint8Array([0, 1, 2, 3]))],
              bundledLatin: false,
            }),
          ),
        "INVALID_FONT",
      );
      expect(fontDisposeSpy).toHaveBeenCalledTimes(1);

      // Corrupt image asset alongside BuiltDocument.fonts fails with INVALID_IMAGE_ASSET and disposes both handles
      fontDisposeSpy.mockClear();
      imageDisposeSpy.mockClear();
      expectF10Error(
        () =>
          compile(
            builtDocument({
              spec: fontsAndImgSpec,
              assets: { dot: assetBytes(new Uint8Array([0, 1, 2, 3])) },
              fonts: [assetBytes(ttfBytes)],
              bundledLatin: false,
            }),
          ),
        "INVALID_IMAGE_ASSET",
        "pages[0].root.child.key",
        { expectCause: true },
      );
      expect(fontDisposeSpy).toHaveBeenCalledTimes(1);
      expect(imageDisposeSpy).toHaveBeenCalledTimes(1);
    } finally {
      fontDisposeSpy.mockRestore();
      imageDisposeSpy.mockRestore();
    }

    // Browser-safe compile() rejects assetFile and fontDir in BuiltDocument.fonts with INVALID_VALUE
    expectF10Error(
      () => compile(builtDocument({ spec: sansOnlySpec, fonts: [assetFile("a.ttf")] })),
      "INVALID_VALUE",
    );
    expectF10Error(
      () => compile(builtDocument({ spec: sansOnlySpec, fonts: [fontDir("fonts")] })),
      "INVALID_VALUE",
    );

    // Combining non-empty BuiltDocument.fonts or explicit bundledLatin with options.fonts throws INVALID_VALUE
    {
      using externalFonts = FontSet.withBundledLatin();
      expectF10Error(() => compile(bytesOnlyDoc, { fonts: externalFonts }), "INVALID_VALUE");
      expectF10Error(
        () =>
          compile(builtDocument({ spec: sansOnlySpec, bundledLatin: true }), {
            fonts: externalFonts,
          }),
        "INVALID_VALUE",
      );
      expectF10Error(
        () =>
          compile(builtDocument({ spec: sansOnlySpec, fonts: [], bundledLatin: false }), {
            fonts: externalFonts,
          }),
        "INVALID_VALUE",
      );
      // Empty fonts: [] with omitted bundledLatin does NOT conflict with options.fonts
      using ok = compile(builtDocument({ spec: sansOnlySpec, fonts: [] }), {
        fonts: externalFonts,
      });
      expect(ok.hasErrors()).toBe(false);
    }

    // Malformed raw BuiltDocument.fonts entries throw INVALID_VALUE
    const sparse: unknown[] = [assetBytes(ttfBytes)];
    sparse.length = 2;
    for (const badDoc of [
      { spec: sansOnlySpec, fonts: "fonts" },
      { spec: sansOnlySpec, fonts: sparse },
      { spec: sansOnlySpec, fonts: [undefined] },
      { spec: sansOnlySpec, fonts: [{ type: "bytes", bytes: ttfBytes, extra: 1 }] },
      { spec: sansOnlySpec, fonts: [{ type: "bytes", bytes: "nope" }] },
      { spec: sansOnlySpec, fonts: [{ type: "file", path: "a.ttf", extra: 1 }] },
      { spec: sansOnlySpec, fonts: [{ type: "dir", path: "fonts", extra: 1 }] },
      { spec: sansOnlySpec, fonts: [{ type: "unknown", path: "x" }] },
      { spec: sansOnlySpec, bundledLatin: "false" },
    ]) {
      expectF10Error(() => Reflect.apply(compile, undefined, [badDoc]), "INVALID_VALUE");
    }
  });

  it("enforces strict BuiltDocument, AssetSource, and CompileOptions validation in browser-safe compile()", () => {
    const spec = makeSimpleSpec();

    // Unknown own keys on BuiltDocument (including undefined values) throw INVALID_VALUE, never silently dropped or falling through to INVALID_JSON.
    expectF10Error(
      () =>
        Reflect.apply(compile, undefined, [{ spec, asset: { hero: assetBytes(VALID_PNG_1X1) } }]),
      "INVALID_VALUE",
    );
    expectF10Error(
      () => Reflect.apply(compile, undefined, [{ spec, extra: undefined }]),
      "INVALID_VALUE",
    );

    // Unknown own keys on AssetSource (bytes and file, including undefined values) throw INVALID_VALUE.
    const nullProtoType: unknown = Object.create(null);
    const invalidAssetEnvelopes: readonly unknown[] = [
      { spec, assets: { hero: { type: "bytes", bytes: VALID_PNG_1X1, extra: 1 } } },
      { spec, assets: { hero: { type: "bytes", bytes: VALID_PNG_1X1, extra: undefined } } },
      { spec, assets: { hero: { type: "bytes", bytes: VALID_PNG_1X1, path: "./a.png" } } },
      { spec, assets: { hero: { type: "file", path: "./a.png", extra: 1 } } },
      { spec, assets: { hero: { type: "file", path: "./a.png", extra: undefined } } },
      { spec, assets: { hero: { type: "file", path: "./a.png", bytes: VALID_PNG_1X1 } } },
      { spec, assets: { hero: { type: nullProtoType } } },
      { spec, assets: { hero: { type: Symbol("asset") } } },
      {
        spec,
        assets: {
          hero: {
            type: {
              toString(): string {
                throw new Error("hostile sourceType");
              },
            },
          },
        },
      },
      { spec, assets: new Map() },
      { spec, assets: { hero: new Date() } },
    ];
    for (const badDoc of invalidAssetEnvelopes) {
      expectF10Error(() => Reflect.apply(compile, undefined, [badDoc]), "INVALID_VALUE");
    }

    // Invalid compile options (non-plain, Node-only baseDir, unknown own keys including undefined) throw INVALID_VALUE.
    const invalidOptions: readonly unknown[] = [
      null,
      42,
      "opts",
      [],
      new Date(),
      new Map(),
      new Set(),
      { baseDir: "." },
      { font: undefined },
      { extra: undefined },
      { extra: true },
    ];
    for (const badOpts of invalidOptions) {
      expectF10Error(() => Reflect.apply(compile, undefined, [spec, badOpts]), "INVALID_VALUE");
    }

    // Forged FontSet / ImageAssets handles still fail private-field brand checks with TypeError.
    expect(() => {
      Reflect.apply(compile, undefined, [spec, { fonts: {} }]);
    }).toThrow(TypeError);
    expect(() => {
      Reflect.apply(compile, undefined, [spec, { images: {} }]);
    }).toThrow(TypeError);

    // Prototype-chain keys on BuiltDocument, AssetSource, and CompileOptions are ignored.
    const objProto: unknown = Object.getPrototypeOf({});
    if (typeof objProto === "object" && objProto !== null) {
      Reflect.defineProperty(objProto, "assets", {
        value: { polluted: assetFile("./polluted.png") },
        configurable: true,
        writable: true,
      });
      Reflect.defineProperty(objProto, "type", {
        value: "bytes",
        configurable: true,
        writable: true,
      });
      Reflect.defineProperty(objProto, "bytes", {
        value: VALID_PNG_1X1,
        configurable: true,
        writable: true,
      });
      Reflect.defineProperty(objProto, "fonts", {
        value: {},
        configurable: true,
        writable: true,
      });
      Reflect.defineProperty(objProto, "bundledLatin", {
        value: false,
        configurable: true,
        writable: true,
      });
      try {
        // BuiltDocument without own assets/fonts/bundledLatin + compile options without own fonts compiles cleanly.
        using clean = compile({ spec }, {});
        expect(clean.hasErrors()).toBe(false);

        // AssetSource missing own type/bytes fails cleanly instead of reading Object.prototype.
        expectF10Error(
          () => Reflect.apply(compile, undefined, [{ spec, assets: { hero: {} } }]),
          "INVALID_VALUE",
        );
        expectF10Error(
          () => Reflect.apply(compile, undefined, [{ spec, assets: { hero: { type: "bytes" } } }]),
          "INVALID_VALUE",
        );
      } finally {
        Reflect.deleteProperty(objProto, "assets");
        Reflect.deleteProperty(objProto, "type");
        Reflect.deleteProperty(objProto, "bytes");
        Reflect.deleteProperty(objProto, "fonts");
        Reflect.deleteProperty(objProto, "bundledLatin");
      }
    }
  });

  it("wraps hostile non-Error init failures (null-prototype, Symbol, throwing toString) cleanly in INIT_FAILED", async () => {
    const hostileErrors: readonly unknown[] = [
      Object.create(null),
      Symbol("init-boom"),
      {
        toString(): string {
          throw new Error("toString-boom");
        },
      },
    ];
    for (const hostile of hostileErrors) {
      vi.resetModules();
      const freshMod = await import("../src/runtime.js");
      const freshErrors = await import("../src/errors.js");
      const rejectingResp: WasmResponseLike = {
        ok: true,
        status: 200,
        statusText: "OK",
        url: "https://example.invalid/f10_wasm_bg.wasm",
        arrayBuffer: () => Promise.reject(hostile),
      };
      let caught: unknown;
      try {
        await freshMod.init(rejectingResp);
      } catch (err: unknown) {
        caught = err;
      }
      expect(freshErrors.isF10Error(caught)).toBe(true);
      if (freshErrors.isF10Error(caught)) {
        expect(caught.code).toBe("INIT_FAILED");
        expect(caught.cause).toBe(hostile);
        expect(caught.message.length).toBeGreaterThan(0);
      }
    }
    vi.resetModules();
  });
});

describe("Scenario 5: Pass 3 audit facade, toMarkdown(), and strict emitPdf() gating", () => {
  it("exposes immutable Pass 3 diagnostics, summary(), filtered toMarkdown(), strict emitPdf(), and permissive emitDebugPdf()", () => {
    using compiled = compile(makeOverflowSpec());

    const diags = compiled.diagnostics();
    expect(Object.isFrozen(diags)).toBe(true);
    expect(diags.length).toBeGreaterThan(0);
    expect(diags[0]?.code).toBe("OVERFLOW");
    expect(diags[0]?.severity).toBe("error");
    expect(diags[0]?.page).toBe(1);
    expect(diags[0]?.pageId).toBe("p1");
    expect(compiled.hasErrors()).toBe(true);

    // Repeated calls return the cached immutable diagnostics array.
    expect(compiled.diagnostics()).toBe(diags);

    const summary = compiled.summary();
    expect(Object.isFrozen(summary)).toBe(true);
    expect(Object.isFrozen(summary.diagnosticsByCode)).toBe(true);
    expect(summary.pageCount).toBe(2);
    expect(summary.errorCount).toBe(diags.length);
    expect(summary.warningCount).toBe(0);
    expect(summary.canEmitPdf).toBe(false);
    expect(summary.diagnosticsByCode).toEqual({ OVERFLOW: diags.length });
    expect(summary.pages[0]?.errorCount).toBe(diags.length);
    expect(summary.pages[0]?.warningCount).toBe(0);
    expect(summary.pages[1]?.errorCount).toBe(0);
    expect(summary.pages[1]?.warningCount).toBe(0);

    // Full Markdown report
    const fullMd = compiled.toMarkdown("layout");
    expect(fullMd).toContain("# Overflow Deck");
    expect(fullMd).toContain(`| Errors: ${diags.length} | Warnings: 0 | Emit PDF: blocked`);
    expect(fullMd).toContain("## Diagnostics");
    expect(fullMd).toContain("`OVERFLOW`");
    expect(fullMd).toContain("## Page 1 (`p1`)");
    expect(fullMd).toContain("## Page 2 (`p2`)");

    // Page-filtered Markdown (page 2 by pageId excludes page 1 overflow diagnostics)
    const p2Md = compiled.toMarkdown("layout", { pages: ["p2"] });
    expect(p2Md).toContain(`| Errors: ${diags.length} | Warnings: 0 | Emit PDF: blocked`);
    expect(p2Md).not.toContain("## Diagnostics");
    expect(p2Md).not.toContain("## Page 1");
    expect(p2Md).toContain("## Page 2 (`p2`)");

    // Page-filtered Markdown by 1-based numeric PageSelector and wrappers: "expanded"
    const p2ByNumberMd = compiled.toMarkdown("layout", { pages: [2] });
    expect(p2ByNumberMd).toBe(p2Md);

    const p1ExpandedMd = compiled.toMarkdown("layout", { pages: [1], wrappers: "expanded" });
    expect(p1ExpandedMd).toContain("## Diagnostics");
    expect(p1ExpandedMd).toContain("## Page 1 (`p1`)");
    expect(p1ExpandedMd).not.toContain("## Page 2");

    // Empty allowlist `pages: []` emits strictly 2-line header
    const emptyMd = compiled.toMarkdown("layout", { pages: [] });
    const emptyLines = emptyMd.trimEnd().split("\n");
    expect(emptyLines).toHaveLength(2);
    expect(emptyLines[0]).toBe("# Overflow Deck");
    expect(emptyLines[1]).toContain(`| Errors: ${diags.length} | Warnings: 0 | Emit PDF: blocked`);

    // Invalid selector throws F10Error(INVALID_PAGE_SELECTOR)
    expectF10Error(
      () => compiled.toMarkdown("layout", { pages: ["missing"] }),
      "INVALID_PAGE_SELECTOR",
      undefined,
      { expectCause: true },
    );

    // emitPdf() is strictly blocked; emitDebugPdf() succeeds permissively (with and without options)
    expectF10Error(() => compiled.emitPdf(), "EMIT_BLOCKED", undefined, { expectCause: true });
    const debugPdf = compiled.emitDebugPdf();
    expect(pdfHeaderOf(debugPdf)).toBe(PDF_HEADER);
    const filteredDebugPdf = compiled.emitDebugPdf({ pages: [1], wrappers: "expanded" });
    expect(pdfHeaderOf(filteredDebugPdf)).toBe(PDF_HEADER);
  });

  it("reports clean summary and allows emitPdf() when layout has zero diagnostics", () => {
    using compiled = compile(makeSimpleSpec("Clean Deck"));

    expect(compiled.diagnostics()).toEqual([]);
    expect(compiled.hasErrors()).toBe(false);

    const summary = compiled.summary();
    expect(summary.title).toBe("Clean Deck");
    expect(summary.pageCount).toBe(1);
    expect(summary.errorCount).toBe(0);
    expect(summary.warningCount).toBe(0);
    expect(summary.canEmitPdf).toBe(true);
    expect(summary.diagnosticsByCode).toEqual({});

    const md = compiled.toMarkdown("layout");
    expect(md).toContain("# Clean Deck");
    expect(md).toContain("| Errors: 0 | Warnings: 0 | Emit PDF: ok");
    expect(md).not.toContain("## Diagnostics");

    expect(pdfHeaderOf(compiled.emitPdf())).toBe(PDF_HEADER);
  });

  it("decodes optional Diagnostic.ancestorLabel and rejects non-string ancestorLabel with INVALID_JSON", () => {
    const valid = decodeDiagnosticList(
      JSON.stringify([
        {
          code: "OVERFLOW",
          severity: "error",
          page: 1,
          pageId: "p1",
          nodeId: 3,
          astPath: "pages[0].root.child.child",
          ancestorLabel: "exec-risks-mod",
          message: "vertical overflow by +12pt",
        },
        {
          code: "OVERFLOW",
          severity: "error",
          page: 1,
          label: "self",
          message: "horizontal overflow by +4pt",
        },
      ]),
    );

    expect(valid).toHaveLength(2);
    expect(valid[0]).toEqual({
      code: "OVERFLOW",
      severity: "error",
      page: 1,
      pageId: "p1",
      nodeId: 3,
      astPath: "pages[0].root.child.child",
      ancestorLabel: "exec-risks-mod",
      message: "vertical overflow by +12pt",
    });
    expect(Object.isFrozen(valid[0])).toBe(true);
    expect("label" in (valid[0] ?? {})).toBe(false);
    expect("ancestorLabel" in (valid[1] ?? {})).toBe(false);

    for (const bad of [42, true, null, { name: "x" }, ["x"]]) {
      const payload = JSON.stringify([
        {
          code: "OVERFLOW",
          severity: "error",
          ancestorLabel: bad,
          message: "bad ancestorLabel",
        },
      ]);
      try {
        decodeDiagnosticList(payload);
        expect.unreachable(`expected INVALID_JSON for ancestorLabel=${JSON.stringify(bad)}`);
      } catch (err: unknown) {
        expect(isF10Error(err)).toBe(true);
        if (isF10Error(err)) {
          expect(err.code).toBe("INVALID_JSON");
          expect(err.message).toContain("ancestorLabel");
        }
      }
    }
  });

  it("compiles `tableColumn` `color`/`textStyle` identically to per-cell single-column overrides and fails fast on header-only invalid refs", () => {
    initSync(readFileSync(WASM_PATH));
    const fonts = new FontSet();
    fonts.register(readFileSync(INSTRUMENT_SANS_VARIABLE_PATH));
    const images = new ImageAssets();

    const colTheme = theme({
      colors: { ink: "#111827", accent: "#2563eb" },
      fonts: { sans: ["Instrument Sans"] },
      textStyles: {
        body: { fontRole: "sans", size: 10, weight: 400, leading: 14, color: "ink" },
        colLabel: { fontRole: "sans", size: 9, weight: 400, leading: 12, color: "ink", tnum: true },
        override: { fontRole: "sans", size: 11, weight: 400, leading: 15, color: "ink" },
      },
      tableStyles: {
        basic: { cellPadding: [4, 6], textStyle: "body" },
      },
    });

    try {
      const viaColumn = document({
        defaultPageSize: { width: 400, height: 220 },
        themes: { light: colTheme },
        defaultTheme: "light",
        pages: [
          page(
            {},
            table({
              tableStyle: "basic",
              columns: [
                tableColumn(fr(1), { color: "accent", textStyle: "colLabel" }),
                tableColumn(fr(1)),
              ],
              headers: [tableHeaderRow(["A", "B"])],
              rows: [
                ["100", "200"],
                [tableCell("span", { colSpan: 2 })],
                [tableCell("ovr", { textStyle: "override" }), "300"],
              ],
            }),
          ),
        ],
      });
      const viaCells = document({
        defaultPageSize: { width: 400, height: 220 },
        themes: { light: colTheme },
        defaultTheme: "light",
        pages: [
          page(
            {},
            table({
              tableStyle: "basic",
              columns: [tableColumn(fr(1)), tableColumn(fr(1))],
              headers: [tableHeaderRow(["A", "B"])],
              rows: [
                [tableCell("100", { color: "accent", textStyle: "colLabel" }), "200"],
                [tableCell("span", { colSpan: 2 })],
                [tableCell("ovr", { textStyle: "override" }), "300"],
              ],
            }),
          ),
        ],
      });

      const c1 = compile(viaColumn, { fonts, images });
      const c2 = compile(viaCells, { fonts, images });
      try {
        expect(c1.diagnostics()).toEqual([]);
        expect(c1.emitPdf()).toEqual(c2.emitPdf());
      } finally {
        c1.dispose();
        c2.dispose();
      }

      const invalidCases: readonly (readonly [
        ReturnType<typeof tableColumn>,
        ErrorCode,
        string,
      ])[] = [
        [
          tableColumn(fr(1), { textStyle: "missing" }),
          "UNKNOWN_TEXT_STYLE",
          "pages[0].root.columns[0].textStyle",
        ],
        [
          tableColumn(fr(1), { textStyle: "   " }),
          "INVALID_IDENTIFIER",
          "pages[0].root.columns[0].textStyle",
        ],
        [
          tableColumn(fr(1), { textStyle: "bad\tref" }),
          "CONTROL_CHARACTER",
          "pages[0].root.columns[0].textStyle",
        ],
        [
          tableColumn(fr(1), { color: "missing" }),
          "UNKNOWN_COLOR_TOKEN",
          "pages[0].root.columns[0].color",
        ],
        [tableColumn(fr(1), { color: "#12" }), "INVALID_COLOR", "pages[0].root.columns[0].color"],
        [
          tableColumn(fr(1), { color: "   " }),
          "INVALID_IDENTIFIER",
          "pages[0].root.columns[0].color",
        ],
        [
          tableColumn(fr(1), { color: "bad\ncolor" }),
          "CONTROL_CHARACTER",
          "pages[0].root.columns[0].color",
        ],
      ];

      for (const [col, expectedCode, expectedPath] of invalidCases) {
        const badDoc = document({
          defaultPageSize: { width: 300, height: 150 },
          themes: { light: colTheme },
          defaultTheme: "light",
          pages: [
            page(
              {},
              table({
                tableStyle: "basic",
                columns: [col],
                headers: [tableHeaderRow(["Header"])],
              }),
            ),
          ],
        });
        try {
          compile(badDoc, { fonts, images });
          expect.unreachable(`expected ${expectedCode} at ${expectedPath}`);
        } catch (err: unknown) {
          expect(isF10Error(err)).toBe(true);
          if (isF10Error(err)) {
            expect(err.code).toBe(expectedCode);
            expect(err.astPath).toBe(expectedPath);
          }
        }
      }
    } finally {
      images.dispose();
      fonts.dispose();
    }
  });
});

describe("WASM numeric formatters (formatNumber / formatSignedDelta)", () => {
  it("matches f10_core::format across defaults, currency, accounting, percent, integer, rounding, and large values", () => {
    // Omitted default format (grouped minimal decimals)
    expect(formatNumber(45.25)).toBe("45.25");
    expect(formatNumber(45.25, undefined)).toBe("45.25");
    expect(formatNumber(-0.0)).toBe("0");
    expect(formatNumber(-1234.5)).toBe("-1,234.5");
    expect(formatNumber(1e22)).toBe("10,000,000,000,000,000,000,000");

    expect(formatSignedDelta(38)).toBe("+38");
    expect(formatSignedDelta(-14.5)).toBe("-14.5");
    expect(formatSignedDelta(0)).toBe("0");
    expect(formatSignedDelta(-0.0)).toBe("0");

    // Currency, multi-letter currency codes, Unicode Sc symbols, accounting, percent, integer
    expect(formatNumber(1234.56, "${:,.1f}M")).toBe("$1,234.6M");
    expect(formatNumber(-45, "${:,.1f}M")).toBe("-$45.0M");
    expect(formatNumber(0, "${:,.1f}M")).toBe("$0.0M");
    expect(formatNumber(45, "${:+.0f}M")).toBe("+$45M");
    expect(formatNumber(-0.001, "${:+.0f}M")).toBe("$0M");
    expect(formatNumber(-45, "{:(,.1f}")).toBe("(45.0)");
    expect(formatNumber(-0.001, "{:(,.1f}")).toBe("0.0");
    expect(formatNumber(-45, "${:(,.0f}M")).toBe("($45M)");
    expect(formatNumber(-45, "Rev: US${:(,.0f}M")).toBe("Rev: (US$45M)");
    expect(formatNumber(45, "Rev: US${:(,.0f}M")).toBe("Rev: US$45M");
    expect(formatNumber(-45, "Rev: US${:,.0f}M")).toBe("Rev: -US$45M");
    expect(formatNumber(-50, "HK${:,.0f}")).toBe("-HK$50");
    expect(formatNumber(-50, "CAD${:(,.0f}")).toBe("(CAD$50)");
    expect(formatNumber(-45, "ABCD${:,.0f}")).toBe("ABCD-$45");
    expect(formatNumber(-45, "fooUS${:,.0f}")).toBe("fooUS-$45");
    expect(formatNumber(-1234.5, "€{:,.2f}")).toBe("-€1,234.50");
    expect(formatNumber(1234.5, "€{:,.2f}")).toBe("€1,234.50");
    expect(formatNumber(-12.5, "£{:,.2f}")).toBe("-£12.50");
    expect(formatNumber(-5000, "¥{:,.0f}")).toBe("-¥5,000");
    expect(formatNumber(-250, "₹{:,.0f}")).toBe("-₹250");
    expect(formatNumber(0.342, "{:.1%}")).toBe("34.2%");
    expect(formatNumber(-0.342, "{:.1%}")).toBe("-34.2%");
    expect(formatNumber(-0.0001, "{:.1%}")).toBe("0.0%");
    expect(formatNumber(0.125, "{:%}")).toBe("12.5%");
    expect(formatNumber(12345.6, "{:,d}")).toBe("12,346");
    expect(formatNumber(-12345.4, "{:,d}")).toBe("-12,345");
    expect(formatNumber(-0.1, "{:,d}")).toBe("0");
    expect(formatNumber(1234.5, "{:}")).toBe("1234.5");
    expect(formatNumber(-0.0, "{:}")).toBe("0");
    expect(formatNumber(1234.5, "{:,}")).toBe("1,234.5");

    // Negative zero, post-rounding zero, Excel half-away-from-zero rounding, 15-sig-fig normalization,
    // 100-decimal boundary, and large values
    expect(formatNumber(-0.001, "{:.1f}")).toBe("0.0");
    expect(formatNumber(-0.0, "{:.1f}")).toBe("0.0");
    expect(formatNumber(2.5, "{:.0f}")).toBe("3");
    expect(formatNumber(-2.5, "{:.0f}")).toBe("-3");
    expect(formatNumber(3.5, "{:.0f}")).toBe("4");
    expect(formatNumber(2.5, "{:d}")).toBe("3");
    expect(formatNumber(-2.5, "{:d}")).toBe("-3");
    expect(formatNumber(0.7 + 0.1435, "{:.1%}")).toBe("84.4%");
    expect(formatNumber(0.8435, "{:.1%}")).toBe("84.4%");
    expect(formatNumber(14.35, "{:+.1f} pp")).toBe("+14.4 pp");
    expect(formatNumber(0.1435, "{:.1%}")).toBe("14.4%");
    expect(formatNumber(0.145, "{:.0%}")).toBe("15%");
    expect(formatNumber(0.285, "{:.0%}")).toBe("29%");
    expect(formatNumber(2.675, "{:.2f}")).toBe("2.68");
    expect(formatNumber(1.25, "{:.1f}")).toBe("1.3");
    expect(formatNumber(0.1 + 0.2)).toBe("0.3");
    expect(formatNumber(0.1 + 0.2, "{:}")).toBe("0.3");
    expect(formatNumber(0.7 + 0.1435)).toBe("0.8435");
    expect(formatNumber(0.7 + 0.1435, "{:%}")).toBe("84.35%");
    expect(formatNumber(0.29, "{:%}")).toBe("29%");
    expect(formatNumber(0, "{:%}")).toBe("0%");
    expect(formatNumber(-0, "{:%}")).toBe("0%");
    expect(formatNumber(1_234_567_890_123_456)).toBe("1,234,567,890,123,460");
    expect(formatNumber(0.9999999999999999, "{:.2f}")).toBe("1.00");
    expect(formatNumber(0.9999999999999999, "{:}")).toBe("1");
    expect(formatNumber(999.95, "{:,.1f}")).toBe("1,000.0");
    expect(formatNumber(-0.05, "{:.1f}")).toBe("-0.1");
    expect(formatNumber(-0.049, "{:.1f}")).toBe("0.0");
    expect(formatNumber(0.1, "{:.20f}")).toBe("0.10000000000000000000");
    expect(formatNumber(1, "{:.100f}")).toBe(`1.${"0".repeat(100)}`);
    expect(formatNumber(5e-101, "{:.100f}")).toBe(`0.${"0".repeat(99)}1`);
    expect(formatNumber(1e22, "{:,.0f}")).toBe("10,000,000,000,000,000,000,000");
    expect(formatNumber(-1e22, "{:,.0f}")).toBe("-10,000,000,000,000,000,000,000");
    expect(formatNumber(Number.MAX_VALUE, "{:.0f}")).toBe(`179769313486232${"0".repeat(294)}`);

    // Signed deltas on accounting specs and midpoints
    expect(formatSignedDelta(38, "${:(,.0f}M")).toBe("+$38M");
    expect(formatSignedDelta(-14, "${:(,.0f}M")).toBe("($14M)");
    expect(formatSignedDelta(0, "${:(,.0f}M")).toBe("$0M");
    expect(formatSignedDelta(-0.001, "${:(,.0f}M")).toBe("$0M");
    expect(formatSignedDelta(45, "Rev: US${:(,.0f}M")).toBe("Rev: +US$45M");
    expect(formatSignedDelta(-45, "Rev: US${:(,.0f}M")).toBe("Rev: (US$45M)");
    expect(formatSignedDelta(14.35, "{:.1f} pp")).toBe("+14.4 pp");
    expect(formatSignedDelta(2.5, "{:.0f}")).toBe("+3");
    expect(formatSignedDelta(-2.5, "{:.0f}")).toBe("-3");
  });

  it("rejects control characters, invalid specs, non-finite numbers, percentage overflow, and wrong JS types without astPath", () => {
    const fns = [formatNumber, formatSignedDelta] as const;

    for (const fn of fns) {
      for (const ctrlFmt of ["\n{:}", "\r{:}", "\t{:}", "\u0007{:}", "${:}\u0000"]) {
        expectF10Error(() => fn(1, ctrlFmt), "CONTROL_CHARACTER", undefined, { expectCause: true });
      }

      const invalidWasmCases: readonly (readonly [number, string | undefined])[] = [
        [1, ""],
        [1, "plain"],
        [1, "{}"],
        [1, "{:x}"],
        [1, "{:.f}"],
        [1, "{:}{:}"],
        [1, "{:.1d}"],
        [1, "{:.0d}"],
        [1, "{:.101f}"],
        [1, "{:.999%}"],
        [Number.NaN, undefined],
        [Number.NaN, "{:.1f}"],
        [Number.POSITIVE_INFINITY, undefined],
        [Number.NEGATIVE_INFINITY, "{:.1f}"],
        [1e308, "{:.1%}"],
        [1e308, "{:%}"],
      ];
      for (const [val, fmt] of invalidWasmCases) {
        expectF10Error(() => fn(val, fmt), "INVALID_VALUE", undefined, { expectCause: true });
      }

      // Wrong JS runtime types must not be coerced by wasm-bindgen.
      const wrongTypeCalls: readonly (readonly unknown[])[] = [
        ["42"],
        ["42", "{:.1f}"],
        [null],
        [undefined],
        [{}],
        [42, null],
        [42, 123],
        [42, true],
        [42, {}],
      ];
      for (const args of wrongTypeCalls) {
        expectF10Error(() => Reflect.apply(fn, undefined, args), "INVALID_VALUE");
      }
    }
  });
});

describe("Variable fonts: decodeFontFaceInfoList and FontSet.register()", () => {
  it("decodes static and variable FontFaceInfo payloads (deeply frozen) and rejects malformed axes with INVALID_JSON", () => {
    const decoded = decodeFontFaceInfoList(
      JSON.stringify([
        {
          id: 0,
          blobId: 0,
          faceIndex: 0,
          family: "Instrument Sans",
          weight: 400,
          slant: "normal",
        },
        {
          id: 1,
          blobId: 1,
          faceIndex: 0,
          family: "Var Sans",
          weight: 400,
          slant: "normal",
          axes: [
            { tag: "wght", min: 100, default: 400, max: 900 },
            { tag: "slnt", min: -10, default: 0, max: 0 },
          ],
        },
      ]),
    );

    expect(decoded).toHaveLength(2);
    expect(Object.isFrozen(decoded)).toBe(true);
    const staticFace = decoded[0];
    const varFace = decoded[1];
    expect(staticFace).toBeDefined();
    expect(varFace).toBeDefined();
    if (staticFace !== undefined) {
      expect(Object.isFrozen(staticFace)).toBe(true);
      expect(Object.hasOwn(staticFace, "axes")).toBe(false);
    }
    if (varFace !== undefined) {
      expect(Object.isFrozen(varFace)).toBe(true);
      expect(varFace.axes).toEqual([
        { tag: "wght", min: 100, default: 400, max: 900 },
        { tag: "slnt", min: -10, default: 0, max: 0 },
      ]);
      expect(Object.isFrozen(varFace.axes)).toBe(true);
      expect(Object.isFrozen(varFace.axes?.[0])).toBe(true);
      expect(Object.isFrozen(varFace.axes?.[1])).toBe(true);
    }

    const baseFace = {
      id: 0,
      blobId: 0,
      faceIndex: 0,
      family: "Bad Var",
      weight: 400,
      slant: "normal",
    };

    const malformedAxesCases: readonly unknown[] = [
      null,
      "wght",
      42,
      {},
      [],
      [null],
      ["wght"],
      [{ tag: "wgh", min: 100, default: 400, max: 900 }],
      [{ tag: "wghtx", min: 100, default: 400, max: 900 }],
      [{ tag: "\u0000ght", min: 100, default: 400, max: 900 }],
      [{ tag: "\u0080ght", min: 100, default: 400, max: 900 }],
      [{ tag: 1234, min: 100, default: 400, max: 900 }],
      [{ tag: "wght", min: "100", default: 400, max: 900 }],
      [{ tag: "wght", min: 100, default: null, max: 900 }],
      [{ tag: "wght", min: 100, default: 400 }],
      [{ tag: "wght", min: 900, default: 400, max: 100 }],
      [{ tag: "wght", min: 300, default: 200, max: 900 }],
      [{ tag: "wght", min: 100, default: 950, max: 900 }],
      [
        { tag: "wght", min: 100, default: 400, max: 900 },
        { tag: "wght", min: 200, default: 400, max: 800 },
      ],
    ];

    for (const badAxes of malformedAxesCases) {
      const payload = JSON.stringify([{ ...baseFace, axes: badAxes }]);
      expectF10Error(() => decodeFontFaceInfoList(payload), "INVALID_JSON");
    }
  });

  it("registers a variable font via FontSet.register() with deeply frozen axes and emits multi-weight PDF", () => {
    initSync(readWasmBytes());
    const varBytes = buildSyntheticVariableFont();
    const staticBytes = buildSyntheticStaticFont();

    using fonts = new FontSet();
    const staticAdded = fonts.register(staticBytes);
    expect(staticAdded).toHaveLength(1);
    expect(Object.hasOwn(staticAdded[0] ?? {}, "axes")).toBe(false);

    const varAdded = fonts.register(varBytes);
    expect(varAdded).toHaveLength(1);
    const varFace = varAdded[0];
    expect(varFace).toEqual({
      id: 1,
      blobId: 1,
      faceIndex: 0,
      family: DEFAULT_SYNTHETIC_VARIABLE_FAMILY,
      weight: 400,
      slant: "normal",
      axes: [{ tag: "wght", min: 100, default: 400, max: 900 }],
    });
    expect(Object.isFrozen(varFace)).toBe(true);
    expect(Object.isFrozen(varFace?.axes)).toBe(true);
    expect(Object.isFrozen(varFace?.axes?.[0])).toBe(true);

    const varSpec = document({
      defaultPageSize: { width: 400, height: 200 },
      themes: {
        light: theme({
          colors: { ink: "#111827" },
          fonts: { sans: [DEFAULT_SYNTHETIC_VARIABLE_FAMILY] },
          textStyles: {
            body: { fontRole: "sans", size: 12, weight: 400, leading: 16, color: "ink" },
            bold: { fontRole: "sans", size: 12, weight: 700, leading: 16, color: "ink" },
          },
        }),
      },
      defaultTheme: "light",
      pages: [
        page(
          {},
          stack({ gap: 8 }, [
            text("body", "HELLO", { label: "w400" }),
            text("bold", "HELLO", { label: "w700" }),
            text("body", ["Regular ", strong("Bold")]),
          ]),
        ),
      ],
    });

    using compiled = compile(varSpec, { fonts });
    expect(compiled.diagnostics()).toEqual([]);
    const layoutMd = compiled.toMarkdown("layout");
    expect(layoutMd).toContain("`w400`");
    expect(layoutMd).toContain("`w700`");

    // Extract widths from layout Markdown to confirm weight 700 is genuinely wider via HVAR.
    const widthOf = (label: string): number => {
      const line = layoutMd.split("\n").find((l) => l.includes(`(\`${label}\`)`));
      expect(line).toBeDefined();
      const match = /\[[\d.]+,[\d.]+\s+([\d.]+)x[\d.]+pt\]/.exec(line ?? "");
      expect(match?.[1]).toBeDefined();
      return Number(match?.[1]);
    };
    expect(widthOf("w700")).toBeGreaterThan(widthOf("w400"));

    const pdf = compiled.emitPdf();
    expect(pdfHeaderOf(pdf)).toBe(PDF_HEADER);
  });
});

describe("PPTX emission via CompiledDocument.emitPptx()", () => {
  it("emits deterministic valid OOXML PPTX ZIPs and applies fontMap inside slide and theme XML", () => {
    const spec = makeSimpleSpec("PPTX Runtime Deck");

    let unmapped1: Uint8Array;
    let unmapped2: Uint8Array;
    let mapped: Uint8Array;
    {
      using compiled = compile(spec);
      expect(compiled.diagnostics()).toEqual([]);

      unmapped1 = compiled.emitPptx();
      unmapped2 = compiled.emitPptx();
      expect(unmapped1).toEqual(unmapped2);
      expect(compiled.emitPptx({})).toEqual(unmapped1);
      expect(compiled.emitPptx({ fontMap: {} })).toEqual(unmapped1);

      mapped = compiled.emitPptx({
        fontMap: { "Instrument Sans": "Arial", "JetBrains Mono": "Consolas" },
      });
      expect(mapped).not.toEqual(unmapped1);
    }
    // Separate compile produces bit-for-bit identical bytes.
    {
      using compiled2 = compile(spec);
      expect(compiled2.emitPptx()).toEqual(unmapped1);
      expect(
        compiled2.emitPptx({
          fontMap: { "Instrument Sans": "Arial", "JetBrains Mono": "Consolas" },
        }),
      ).toEqual(mapped);
    }

    const unmappedZip = parseZip(unmapped1);
    expect(unmappedZip.entryNames()).toEqual([
      "[Content_Types].xml",
      "_rels/.rels",
      "docProps/core.xml",
      "docProps/app.xml",
      "ppt/presentation.xml",
      "ppt/_rels/presentation.xml.rels",
      "ppt/theme/theme1.xml",
      "ppt/slideMasters/slideMaster1.xml",
      "ppt/slideMasters/_rels/slideMaster1.xml.rels",
      "ppt/slideLayouts/slideLayout1.xml",
      "ppt/slideLayouts/_rels/slideLayout1.xml.rels",
      "ppt/slides/slide1.xml",
      "ppt/slides/_rels/slide1.xml.rels",
    ]);
    const unmappedSlide = unmappedZip.readText("ppt/slides/slide1.xml");
    const unmappedTheme = unmappedZip.readText("ppt/theme/theme1.xml");
    expect(unmappedSlide).toContain('typeface="Instrument Sans"');
    expect(unmappedSlide).toContain("Hello from f10 WASM runtime.");
    expect(unmappedTheme).toContain('typeface="Instrument Sans"');

    const mappedZip = parseZip(mapped);
    const mappedSlide = mappedZip.readText("ppt/slides/slide1.xml");
    const mappedTheme = mappedZip.readText("ppt/theme/theme1.xml");
    expect(mappedSlide).toContain('typeface="Arial"');
    expect(mappedSlide).not.toContain('typeface="Instrument Sans"');
    expect(mappedTheme).toContain('typeface="Arial"');
    expect(mappedTheme).not.toContain('typeface="Instrument Sans"');
  });

  it("enforces PPTX fail-fast error contracts (INVALID_JSON, INVALID_PPTX_OPTIONS, EMIT_BLOCKED, PPTX_EMIT_FAILED)", () => {
    // Unknown/wrong-type options JSON -> INVALID_JSON; invalid fontMap -> INVALID_PPTX_OPTIONS.
    {
      using clean = compile(makeSimpleSpec("PPTX Errors"));
      const invalidOptionInputs: readonly unknown[] = [
        null,
        "bad",
        42,
        { unknown: true },
        { font_map: { "Instrument Sans": "Arial" } },
        { fontMap: ["Arial"] },
        { fontMap: { "Instrument Sans": 123 } },
        { fontMap: null },
      ];
      for (const badOpts of invalidOptionInputs) {
        expectF10Error(() => invokeRawEmitPptx(clean, badOpts), "INVALID_JSON", undefined, {
          expectCause: true,
        });
      }

      // Circular object fails client-side JSON serialization with INVALID_JSON.
      const circular: Record<string, unknown> = {};
      circular.self = circular;
      expectF10Error(() => invokeRawEmitPptx(clean, circular), "INVALID_JSON", undefined, {
        expectCause: true,
      });

      const invalidFontMaps: readonly Readonly<Record<string, string>>[] = [
        { "": "Arial" },
        { "   ": "Arial" },
        { "Instrument Sans": "" },
        { "Instrument Sans": "   " },
        { "Instrument Sans": "Arial", "instrument sans": "Calibri" },
        { "Instrument Sans": "Ari\nal" },
        { "Instrument Sans": "Ari\uFFFEal" },
        { "Instrument Sans": "Ari\uFFFFal" },
      ];
      for (const fontMap of invalidFontMaps) {
        expectF10Error(() => clean.emitPptx({ fontMap }), "INVALID_PPTX_OPTIONS", undefined, {
          expectCause: true,
        });
      }
    }

    // Overflowing doc: INVALID_JSON and INVALID_PPTX_OPTIONS fail ahead of EMIT_BLOCKED.
    {
      using overflowing = compile(makeOverflowSpec());
      expectF10Error(
        () => invokeRawEmitPptx(overflowing, { unknown: true }),
        "INVALID_JSON",
        undefined,
        { expectCause: true },
      );
      expectF10Error(
        () => overflowing.emitPptx({ fontMap: { "": "Arial" } }),
        "INVALID_PPTX_OPTIONS",
        undefined,
        { expectCause: true },
      );
      const blockedErr = expectF10Error(() => overflowing.emitPptx(), "EMIT_BLOCKED", undefined, {
        expectCause: true,
      });
      expect(blockedErr.message).toContain("PPTX");
    }

    // Mixed page sizes -> PPTX_EMIT_FAILED.
    {
      const mixedSpec = document({
        metadata: { title: "Mixed Size Deck" },
        defaultPageSize: { width: 960, height: 540 },
        themes: { light: baseTheme() },
        defaultTheme: "light",
        pages: [
          page({ id: "wide" }, box({ padding: 16 }, text("body", "Slide 1"))),
          page(
            { id: "letter", size: { width: 612, height: 792 } },
            box({ padding: 16 }, text("body", "Slide 2")),
          ),
        ],
      });
      using mixed = compile(mixedSpec);
      expect(mixed.diagnostics()).toEqual([]);
      expectF10Error(() => mixed.emitPptx(), "PPTX_EMIT_FAILED", undefined, { expectCause: true });
    }

    // Out-of-range slide dimensions (< 72pt or > 4032pt) -> PPTX_EMIT_FAILED.
    for (const badSize of [
      { width: 60, height: 200 },
      { width: 4100, height: 200 },
    ]) {
      const oobSpec = document({
        defaultPageSize: badSize,
        themes: { light: baseTheme() },
        defaultTheme: "light",
        pages: [page({}, box({ padding: 4 }, text("body", "Hi")))],
      });
      using oob = compile(oobSpec);
      expect(oob.diagnostics()).toEqual([]);
      expectF10Error(() => oob.emitPptx(), "PPTX_EMIT_FAILED", undefined, { expectCause: true });
    }
  });

  it("compiles, audits, and emits PDF + PPTX for arrowed rule builders end-to-end via WASM", () => {
    const startHead: ArrowHead = "triangle";
    const endHead: ArrowHead = "triangle";

    const arrowSpec = document({
      metadata: { title: "Arrowed Rules E2E" },
      defaultPageSize: { width: 400, height: 240 },
      themes: { light: baseTheme() },
      defaultTheme: "light",
      pages: [
        page(
          {},
          stack({ gap: 8, align: "start" }, [
            box(
              { width: 100 },
              hRule({
                weight: 1.5,
                color: "ink",
                style: "dashed",
                endArrow: endHead,
                label: "h-end",
              }),
            ),
            box(
              { width: 100 },
              rule("horizontal", {
                weight: 1.5,
                color: "ink",
                startArrow: "none",
                endArrow: "none",
                label: "h-plain",
              }),
            ),
            row({ gap: 8, valign: "stretch" }, [
              box({ width: 20, height: 40 }),
              vRule({
                weight: 1.5,
                color: "ink",
                startArrow: startHead,
                endArrow: endHead,
                label: "v-both",
              }),
            ]),
          ]),
        ),
      ],
    });

    using compiled = compile(arrowSpec);
    expect(compiled.diagnostics()).toEqual([]);
    expect(compiled.hasErrors()).toBe(false);

    const md = compiled.toMarkdown("layout");
    expect(md).toContain(
      "`rule` (`h-end`) [0,0 100x5.6pt] | horizontal 1.5pt dashed | arrows: end=triangle",
    );
    expect(md).toContain("`rule` (`h-plain`) [0,13.6 100x1.5pt] | horizontal 1.5pt");
    expect(md).not.toContain("`rule` (`h-plain`) [0,13.6 100x1.5pt] | horizontal 1.5pt | arrows:");
    expect(md).toContain(
      "`rule` (`v-both`) [28,23.1 5.6x40pt] | vertical 1.5pt | arrows: start=triangle, end=triangle",
    );

    const pdfA = compiled.emitPdf();
    const pdfB = compiled.emitPdf();
    expect(pdfHeaderOf(pdfA)).toBe(PDF_HEADER);
    expect(pdfA).toEqual(pdfB);

    const pptxA = compiled.emitPptx();
    const pptxB = compiled.emitPptx();
    expect(pptxA).toEqual(pptxB);
    const slideXml = parseZip(pptxA).readText("ppt/slides/slide1.xml");
    expect(slideXml).toContain('prst="straightConnector1"');
    expect(slideXml).toContain('prst="line"');
    expect(slideXml).toContain('<a:headEnd type="triangle" w="med" len="med"/>');
    expect(slideXml).toContain('<a:tailEnd type="triangle" w="med" len="med"/>');

    // Constrained cross-axis emits OVERFLOW (+1.6pt) and blocks emitPdf/emitPptx.
    const overflowSpec = document({
      defaultPageSize: { width: 400, height: 240 },
      themes: { light: baseTheme() },
      defaultTheme: "light",
      pages: [
        page(
          {},
          box(
            { width: 80, height: 4 },
            hRule({ weight: 1.5, color: "ink", endArrow: "triangle", label: "tight-arrow" }),
          ),
        ),
      ],
    });
    using overflowing = compile(overflowSpec);
    expect(overflowing.diagnostics()).toHaveLength(1);
    expect(overflowing.diagnostics()[0]?.code).toBe("OVERFLOW");
    expect(overflowing.diagnostics()[0]?.message).toBe("vertical overflow by +1.6pt");
    expectF10Error(() => overflowing.emitPdf(), "EMIT_BLOCKED");
    expectF10Error(() => overflowing.emitPptx(), "EMIT_BLOCKED");

    // Invalid arrow enum value fails fast in Rust Pass 1 with INVALID_JSON.
    const invalidArrowSpec: unknown = {
      defaultPageSize: { width: 400, height: 240 },
      themes: { light: baseTheme() },
      defaultTheme: "light",
      pages: [
        {
          type: "page",
          root: {
            type: "rule",
            direction: "horizontal",
            weight: 1.5,
            color: "ink",
            endArrow: "open",
          },
        },
      ],
    };
    expectF10Error(
      () => Reflect.apply(compile, undefined, [invalidArrowSpec]),
      "INVALID_JSON",
      undefined,
      { expectCause: true },
    );
  });

  it("Scenario 9: compiles TS diagram builders E2E through WASM (markdown, PDF, debug PDF, PPTX, determinism, and Pass 1 diagram errors)", () => {
    const diagramSpec = document({
      defaultPageSize: { width: 480, height: 280 },
      themes: { light: baseTheme() },
      defaultTheme: "light",
      pages: [
        page(
          { id: "arch" },
          diagram(
            {
              label: "service-flow",
              connectors: [
                edge({
                  from: port("api", "right"),
                  to: port("db", "left"),
                  route: "straight",
                  stroke: { weight: 1.5, color: "ink" },
                  endArrow: "triangle",
                  labels: connectorLabel(
                    { offset: { y: -12 } },
                    box({ padding: [2, 6], fill: "surface", radius: 4 }, text("body", "SQL")),
                  ),
                }),
                edge({
                  from: port("api", "bottom"),
                  to: port("worker", "left"),
                  route: elbowRoute(),
                  stroke: { weight: 1.5, color: "ink", style: "dashed" },
                  startArrow: "triangle",
                  endArrow: "triangle",
                }),
                edge({
                  from: port("api", "top"),
                  to: port("db", "top"),
                  route: corridorRoute(18),
                  stroke: { weight: 1, color: "ink", style: "dotted" },
                  endArrow: "triangle",
                }),
                edge({
                  from: port("db", "bottom"),
                  to: port("worker", "top"),
                  route: elbowRoute(ratioBend(0.5)),
                  stroke: { weight: 1, color: "ink" },
                }),
              ],
            },
            box(
              { padding: [24, 16] },
              stack({ gap: 40 }, [
                row({ gap: 80 }, [
                  box(
                    { anchor: "api", width: 80, height: 36, fill: "surface" },
                    text("body", "API"),
                  ),
                  box({ anchor: "db", width: 80, height: 36, fill: "surface" }, text("body", "DB")),
                ]),
                row({ gap: 80 }, [
                  box({ width: 80, height: 36 }),
                  box(
                    { anchor: "worker", width: 80, height: 36, fill: "surface" },
                    text("body", "Worker"),
                  ),
                ]),
              ]),
            ),
          ),
        ),
      ],
    });

    using compiled = compile(diagramSpec);
    expect(compiled.diagnostics()).toEqual([]);
    expect(compiled.hasErrors()).toBe(false);

    const md = compiled.toMarkdown("layout");
    expect(md).toContain("`diagram` (`service-flow`)");
    expect(md).toContain("| connectors: 4");
    expect(md).toContain("| anchor=api");
    expect(md).toContain("| anchor=db");
    expect(md).toContain("| anchor=worker");
    expect(md).toContain("[conn 0 label 0]");

    const pdfA = compiled.emitPdf();
    const pdfB = compiled.emitPdf();
    expect(pdfHeaderOf(pdfA)).toBe(PDF_HEADER);
    expect(pdfA).toEqual(pdfB);

    const debugPdf = compiled.emitDebugPdf();
    expect(pdfHeaderOf(debugPdf)).toBe(PDF_HEADER);

    const pptxA = compiled.emitPptx();
    const pptxB = compiled.emitPptx();
    expect(pptxA).toEqual(pptxB);
    const slideXml = parseZip(pptxA).readText("ppt/slides/slide1.xml");
    expect(slideXml).toContain('prst="straightConnector1"');
    expect(slideXml).toContain("<a:custGeom>");
    expect(slideXml).toContain('fill="none"');
    expect(slideXml).toContain("SQL");
    expect(slideXml).not.toContain("a:stCxn");
    expect(slideXml).not.toContain("a:endCxn");

    // Pass 1 fail-fast diagram error codes and exact astPath across WASM boundary:
    const dupAnchorSpec = document({
      defaultPageSize: { width: 300, height: 200 },
      themes: { light: baseTheme() },
      defaultTheme: "light",
      pages: [
        page(
          {},
          diagram(
            { connectors: [] },
            row([
              box({ anchor: "dup", width: 40, height: 20 }),
              box({ anchor: "dup", width: 40, height: 20 }),
            ]),
          ),
        ),
      ],
    });
    expectF10Error(
      () => compile(dupAnchorSpec),
      "DUPLICATE_ANCHOR",
      "pages[0].root.child.children[1].node.anchor",
      { expectCause: true },
    );

    const unknownAnchorSpec = document({
      defaultPageSize: { width: 300, height: 200 },
      themes: { light: baseTheme() },
      defaultTheme: "light",
      pages: [
        page(
          {},
          diagram(
            {
              connectors: [
                edge({
                  from: port("a", "right"),
                  to: port("ghost", "left"),
                  stroke: { weight: 1, color: "ink" },
                }),
              ],
            },
            box({ anchor: "a", width: 40, height: 20 }),
          ),
        ),
      ],
    });
    expectF10Error(
      () => compile(unknownAnchorSpec),
      "UNKNOWN_ANCHOR",
      "pages[0].root.connectors[0].to.anchor",
      { expectCause: true },
    );

    const invalidDiagramSpec = document({
      defaultPageSize: { width: 300, height: 200 },
      themes: { light: baseTheme() },
      defaultTheme: "light",
      pages: [
        page(
          {},
          diagram(
            {
              connectors: [
                edge({
                  from: port("a", "top"),
                  to: port("b", "bottom"),
                  route: corridorRoute(12),
                  stroke: { weight: 1, color: "ink" },
                }),
              ],
            },
            row([
              box({ anchor: "a", width: 40, height: 20 }),
              box({ anchor: "b", width: 40, height: 20 }),
            ]),
          ),
        ),
      ],
    });
    expectF10Error(
      () => compile(invalidDiagramSpec),
      "INVALID_DIAGRAM",
      "pages[0].root.connectors[0].route",
      { expectCause: true },
    );
  });

  it("Scenario 11: compiles TS bus builders E2E through WASM (markdown, PDF, debug PDF, PPTX, determinism, and Pass 1 bus errors)", () => {
    const busSpec = document({
      defaultPageSize: { width: 480, height: 260 },
      themes: { light: baseTheme() },
      defaultTheme: "light",
      pages: [
        page(
          { id: "org" },
          diagram(
            {
              label: "delivery-bus",
              connectors: [
                bus({
                  from: port("hub", "bottom"),
                  branches: [
                    busBranch(
                      port("leaf-a", "top"),
                      connectorLabel(
                        { at: 0.5 },
                        box({ padding: [2, 5], fill: "surface" }, text("body", "NA")),
                      ),
                    ),
                    port("leaf-b", "top"),
                    {
                      to: port("leaf-c", "top"),
                      labels: box({ padding: [2, 5], fill: "surface" }, text("body", "APAC")),
                    },
                  ],
                  bend: ratioBend(0.5),
                  stroke: { weight: 1.5, color: "ink" },
                  endArrow: "triangle",
                  labels: box({ padding: [2, 5], fill: "surface" }, text("body", "CORE")),
                }),
                bus({
                  from: port("hub", "right"),
                  branches: [port("side-leaf", "left")],
                  bend: offsetBend(18),
                  stroke: { weight: 1, color: "ink", style: "dashed" },
                  startArrow: "triangle",
                  endArrow: "triangle",
                }),
              ],
            },
            box(
              { padding: [20, 20] },
              stack({ gap: 70 }, [
                row({ gap: 60 }, [
                  box(
                    { anchor: "hub", width: 90, height: 32, fill: "surface" },
                    text("body", "Hub"),
                  ),
                  box(
                    { anchor: "side-leaf", width: 80, height: 32, fill: "surface" },
                    text("body", "Side"),
                  ),
                ]),
                row({ gap: 36 }, [
                  box(
                    { anchor: "leaf-a", width: 80, height: 32, fill: "surface" },
                    text("body", "A"),
                  ),
                  box(
                    { anchor: "leaf-b", width: 80, height: 32, fill: "surface" },
                    text("body", "B"),
                  ),
                  box(
                    { anchor: "leaf-c", width: 80, height: 32, fill: "surface" },
                    text("body", "C"),
                  ),
                ]),
              ]),
            ),
          ),
        ),
      ],
    });

    using compiled = compile(busSpec);
    expect(compiled.diagnostics()).toEqual([]);
    expect(compiled.hasErrors()).toBe(false);

    const md = compiled.toMarkdown("layout");
    const deliveryBusLine = md
      .split("\n")
      .find((line) => line.includes("`diagram` (`delivery-bus`)"));
    expect(deliveryBusLine).toBeDefined();
    expect(deliveryBusLine).toContain("| connectors: 2 | anchors: 5");
    expect(deliveryBusLine).not.toContain("| collisions:");
    expect(deliveryBusLine).not.toContain("!CONNECTOR_COLLISION");
    expect(md).toContain("- [conn 0] `bus` hub.bottom -> [leaf-a.top, leaf-b.top, leaf-c.top]");
    expect(md).toContain("- [conn 1] `bus` hub.right -> [side-leaf.left]");
    expect(md).toContain("[conn 0 label 0]");
    expect(md).toContain("[conn 0 branch 0 label 0]");
    expect(md).toContain("[conn 0 branch 2 label 0]");

    const pdfA = compiled.emitPdf();
    const pdfB = compiled.emitPdf();
    expect(pdfHeaderOf(pdfA)).toBe(PDF_HEADER);
    expect(pdfA).toEqual(pdfB);

    const debugPdf = compiled.emitDebugPdf();
    expect(pdfHeaderOf(debugPdf)).toBe(PDF_HEADER);

    const pptxA = compiled.emitPptx();
    const pptxB = compiled.emitPptx();
    expect(pptxA).toEqual(pptxB);
    const slideXml = parseZip(pptxA).readText("ppt/slides/slide1.xml");
    expect(slideXml).toContain('prst="straightConnector1"');
    expect(slideXml).not.toContain("<a:custGeom>");
    expect(slideXml).not.toContain("a:stCxn");
    expect(slideXml).not.toContain("a:endCxn");
    expect(slideXml).toContain("CORE");
    expect(slideXml).toContain("NA");
    expect(slideXml).toContain("APAC");

    // Pass 1 fail-fast bus errors cross WASM cleanly with exact ErrorCode and astPath.
    const emptyBranchesSpec = document({
      defaultPageSize: { width: 300, height: 200 },
      themes: { light: baseTheme() },
      defaultTheme: "light",
      pages: [
        page(
          {},
          diagram(
            {
              connectors: [
                bus({
                  from: port("hub", "bottom"),
                  branches: [],
                  stroke: { weight: 1, color: "ink" },
                }),
              ],
            },
            box({ anchor: "hub", width: 40, height: 20 }),
          ),
        ),
      ],
    });
    expectF10Error(
      () => compile(emptyBranchesSpec),
      "INVALID_DIAGRAM",
      "pages[0].root.connectors[0].branches",
      { expectCause: true },
    );

    const dupBranchPortSpec = document({
      defaultPageSize: { width: 300, height: 200 },
      themes: { light: baseTheme() },
      defaultTheme: "light",
      pages: [
        page(
          {},
          diagram(
            {
              connectors: [
                bus({
                  from: port("hub", "bottom"),
                  branches: [port("dst", "top"), port("dst", "top", 0.5)],
                  stroke: { weight: 1, color: "ink" },
                }),
              ],
            },
            row([
              box({ anchor: "hub", width: 40, height: 20 }),
              box({ anchor: "dst", width: 40, height: 20 }),
            ]),
          ),
        ),
      ],
    });
    expectF10Error(
      () => compile(dupBranchPortSpec),
      "INVALID_DIAGRAM",
      "pages[0].root.connectors[0].branches[1].to",
      { expectCause: true },
    );
  });

  it("Scenario 12: audits advisory CONNECTOR_COLLISION warnings across WASM/TS SDK, Markdown telemetry, and non-blocking PDF/PPTX/debug emission", () => {
    const warningSpec = document({
      metadata: { title: "Advisory Collision Deck" },
      defaultPageSize: { width: 420, height: 240 },
      themes: { light: baseTheme() },
      defaultTheme: "light",
      pages: [
        page(
          { id: "warn-diag" },
          diagram(
            {
              label: "cramped-flow",
              connectors: [
                // conn 0: straight edge piercing painted `mid` card
                edge({
                  from: port("src", "right"),
                  to: port("dst", "left"),
                  route: "straight",
                  stroke: { weight: 1.5, color: "ink" },
                  endArrow: "triangle",
                }),
                // conn 1: bus whose trunk pierces painted `mid` card
                bus({
                  from: port("top-hub", "bottom"),
                  branches: [port("bot-a", "top"), port("bot-b", "top")],
                  bend: ratioBend(0.5),
                  stroke: { weight: 1, color: "ink" },
                }),
              ],
            },
            box(
              { padding: 16 },
              stack({ gap: 24 }, [
                row({ gap: 20 }, [
                  box({ width: 90, height: 28 }),
                  box(
                    { anchor: "top-hub", width: 80, height: 28, fill: "surface" },
                    text("body", "Hub"),
                  ),
                ]),
                row({ gap: 30 }, [
                  box(
                    { anchor: "src", width: 60, height: 32, fill: "surface" },
                    text("body", "Src"),
                  ),
                  box(
                    { anchor: "mid", width: 80, height: 32, fill: "surface" },
                    text("body", "Mid"),
                  ),
                  box(
                    { anchor: "dst", width: 60, height: 32, fill: "surface" },
                    text("body", "Dst"),
                  ),
                ]),
                row({ gap: 80 }, [
                  box(
                    { anchor: "bot-a", width: 70, height: 28, fill: "surface" },
                    text("body", "A"),
                  ),
                  box(
                    { anchor: "bot-b", width: 70, height: 28, fill: "surface" },
                    text("body", "B"),
                  ),
                ]),
              ]),
            ),
          ),
        ),
      ],
    });

    using compiled = compile(warningSpec);
    const diags = compiled.diagnostics();
    expect(diags.length).toBe(2);
    for (const d of diags) {
      expect(d.code).toBe("CONNECTOR_COLLISION");
      expect(d.severity).toBe("warning");
      expect(d.page).toBe(1);
      expect(d.pageId).toBe("warn-diag");
      expect(d.label).toBe("cramped-flow");
      expect(d.ancestorLabel).toBeUndefined();
    }
    expect(diags[0]?.astPath).toBe("pages[0].root.connectors[0]");
    expect(diags[0]?.message).toContain('anchor "mid"');
    expect(diags[1]?.astPath).toBe("pages[0].root.connectors[1]");
    expect(diags[1]?.message).toContain('anchor "src"');
    expect(diags[1]?.message).toContain('anchor "mid"');

    expect(compiled.hasErrors()).toBe(false);
    const summary = compiled.summary();
    expect(summary.errorCount).toBe(0);
    expect(summary.warningCount).toBe(2);
    expect(summary.canEmitPdf).toBe(true);
    expect(summary.diagnosticsByCode).toEqual({ CONNECTOR_COLLISION: 2 });

    const mdA = compiled.toMarkdown("layout");
    const mdB = compiled.toMarkdown("layout");
    expect(mdA).toBe(mdB);
    const mdLines = mdA.split("\n");
    const crampedLine = mdLines.find((line) => line.includes("`diagram` (`cramped-flow`)"));
    expect(crampedLine).toBeDefined();
    expect(crampedLine).toContain(
      "| connectors: 2 | anchors: 6 | collisions: 3 | !CONNECTOR_COLLISION",
    );
    const conn0Line = mdLines.find((line) =>
      line.includes("- [conn 0] `edge` src.right -> dst.left | straight"),
    );
    expect(conn0Line).toBeDefined();
    expect(conn0Line?.endsWith("| !CONNECTOR_COLLISION")).toBe(true);
    const conn1Line = mdLines.find((line) =>
      line.includes("- [conn 1] `bus` top-hub.bottom -> [bot-a.top, bot-b.top]"),
    );
    expect(conn1Line).toBeDefined();
    expect(conn1Line?.endsWith("| !CONNECTOR_COLLISION")).toBe(true);

    // Warning-only documents emit strict PDF, PPTX, and debug PDF without EMIT_BLOCKED.
    const pdfA = compiled.emitPdf();
    const pdfB = compiled.emitPdf();
    expect(pdfHeaderOf(pdfA)).toBe(PDF_HEADER);
    expect(pdfA).toEqual(pdfB);

    const pptxA = compiled.emitPptx();
    const pptxB = compiled.emitPptx();
    expect(pptxA).toEqual(pptxB);
    expect(parseZip(pptxA).entryNames()).toContain("ppt/slides/slide1.xml");

    const debugA = compiled.emitDebugPdf();
    const debugB = compiled.emitDebugPdf();
    expect(pdfHeaderOf(debugA)).toBe(PDF_HEADER);
    expect(debugA).toEqual(debugB);

    // Pairing CONNECTOR_COLLISION with a hard OVERFLOW error keeps canonical code order and blocks emit.
    const mixedSpec = document({
      defaultPageSize: { width: 320, height: 120 },
      themes: { light: baseTheme() },
      defaultTheme: "light",
      pages: [
        page(
          {},
          diagram(
            {
              label: "mixed-flow",
              connectors: [
                edge({
                  from: port("a", "right"),
                  to: port("b", "left"),
                  stroke: { weight: 1, color: "ink" },
                  labels: connectorLabel(
                    { offset: { y: -180 } },
                    box({ width: 30, height: 18 }, text("body", "OOB")),
                  ),
                }),
              ],
            },
            box(
              { padding: 12 },
              row({ gap: 24 }, [
                box({ anchor: "a", width: 50, height: 30, fill: "surface" }),
                box({ anchor: "mid", width: 50, height: 30, fill: "surface" }),
                box({ anchor: "b", width: 50, height: 30, fill: "surface" }),
              ]),
            ),
          ),
        ),
      ],
    });
    using mixed = compile(mixedSpec);
    expect(mixed.hasErrors()).toBe(true);
    const mixedSummary = mixed.summary();
    expect(mixedSummary.errorCount).toBe(1);
    expect(mixedSummary.warningCount).toBe(1);
    expect(mixedSummary.canEmitPdf).toBe(false);
    expect(Object.keys(mixedSummary.diagnosticsByCode)).toStrictEqual([
      "OVERFLOW",
      "CONNECTOR_COLLISION",
    ]);
    expectF10Error(() => mixed.emitPdf(), "EMIT_BLOCKED", undefined, { expectCause: true });
    expectF10Error(() => mixed.emitPptx(), "EMIT_BLOCKED", undefined, { expectCause: true });

    // Inline `[conn i]` `!OVERFLOW`, `LabelLabel` `!CONNECTOR_COLLISION`, and stretched text ink bounds through WASM.
    const telemetrySpec = document({
      defaultPageSize: { width: 420, height: 180 },
      themes: { light: baseTheme() },
      defaultTheme: "light",
      pages: [
        page(
          { id: "diag-cues" },
          box(
            { padding: 16, align: "stretch" },
            diagram(
              {
                label: "cues-flow",
                connectors: [
                  edge({
                    from: port("top-r", "top"),
                    to: port("top-r", "top", 0.8),
                    route: corridorRoute(24),
                    stroke: { weight: 1, color: "ink" },
                  }),
                  edge({
                    from: port("top-r", "bottom"),
                    to: port("bot-r", "top"),
                    stroke: { weight: 1, color: "ink" },
                    labels: [
                      connectorLabel({ at: 0.45 }, text("body", "L1")),
                      connectorLabel({ at: 0.55 }, text("body", "L2")),
                    ],
                  }),
                ],
              },
              stack({ gap: 16, align: "stretch" }, [
                row({ justify: "end" }, [
                  box({ anchor: "top-r", width: 80, height: 24, fill: "surface" }),
                ]),
                text("body", "Short"),
                row({ justify: "end" }, [
                  box({ anchor: "bot-r", width: 80, height: 24, fill: "surface" }),
                ]),
              ]),
            ),
          ),
        ),
      ],
    });
    using cues = compile(telemetrySpec);
    const cuesMd = cues.toMarkdown("layout");
    const cuesLines = cuesMd.split("\n");
    const cueConn0 = cuesLines.find((line) => line.includes("- [conn 0] `edge` top-r.top"));
    const cueConn1 = cuesLines.find((line) =>
      line.includes("- [conn 1] `edge` top-r.bottom -> bot-r.top"),
    );
    const cueLbl0 = cuesLines.find((line) => line.includes("- [conn 1 label 0] `text`"));
    const cueLbl1 = cuesLines.find((line) => line.includes("- [conn 1 label 1] `text`"));
    expect(cueConn0?.endsWith("| !OVERFLOW")).toBe(true);
    // Stretched heading "Short" on the left must NOT falsely collide with conn 1 on the far right.
    expect(cueConn1?.includes("!CONNECTOR_COLLISION")).toBe(false);
    // Overlapping LabelLabel pair marks both label lines inline.
    expect(cueLbl0).toContain("| !CONNECTOR_COLLISION");
    expect(cueLbl1).toContain("| !CONNECTOR_COLLISION");
  });

  it("Scenario 13 (Increment 1 Scenario 9): exposes cached deep-frozen targets() matching f10-core 1:1, rehydrates DUPLICATE_NODE_ID, and rejects malformed target JSON", () => {
    const chartTheme: ChartThemeSpec = {
      fontRole: "sans",
      series: ["#1D4ED8", "#0F766E", "#D97706"],
      actualColor: "#1D4ED8",
      forecastColor: "#93C5FD",
      positiveColor: "#166534",
      negativeColor: "#991B1B",
      mutedBarColor: "#9CA3AF",
      axisColor: "ink",
      gridColor: "border",
      labelColor: "ink",
      mutedLabelColor: "muted",
      forecastZoneFill: "surface",
      legendCardFill: "canvas",
      legendCardBorder: "border",
      calloutFill: "canvas",
      referenceLineColor: "#DC2626",
      markerHaloColor: "canvas",
      compactThresholds: { narrowWidth: 260, shortHeight: 150 },
      minPlotSize: { width: 80, height: 50 },
      typography: {
        regular: { tickSize: 8.5, axisLabelSize: 9, valueSize: 8.5, legendSize: 8.5 },
        compact: { tickSize: 7, axisLabelSize: 7.5, valueSize: 7, legendSize: 7 },
      },
    };
    const targetsTheme = theme({
      colors: {
        canvas: "#FFFFFF",
        ink: "#111827",
        muted: "#6B7280",
        surface: "#F9FAFB",
        border: "#CBD5E1",
      },
      fonts: {
        sans: ["Instrument Sans"],
        mono: ["JetBrains Mono"],
      },
      textStyles: {
        body: { fontRole: "sans", size: 9, weight: 400, leading: 12, color: "ink" },
        title: { fontRole: "sans", size: 12, weight: 700, leading: 16, color: "ink" },
      },
      tableStyles: {
        clean: {
          cellPadding: 3,
          textStyle: "body",
        },
      },
      chart: chartTheme,
    });

    const spec = document({
      metadata: { title: "Target Inventory Parity" },
      defaultPageSize: { width: 640, height: 520 },
      themes: { light: targetsTheme },
      defaultTheme: "light",
      pages: [
        page(
          { id: "p-main" },
          box(
            { id: "root-box", padding: 12 },
            stack({ id: "main-stack", gap: 6 }, [
              row({ id: "header-row", gap: 8 }, [
                text("title", "Overview", { id: "headline", label: "Headline" }),
                spacer({ width: 12, id: "head-gap" }),
                rule("horizontal", { id: "head-rule", weight: 1, color: "border" }),
              ]),
              exhibit({
                id: "ex-chart",
                body: box(
                  { height: 110 },
                  chart(
                    timelineBars({
                      categories: ["Q1", "Q2"],
                      values: [12, 0],
                      showValues: true,
                      marks: [referenceLine(8, { label: "Target" })],
                    }),
                    { id: "rev-bars", label: "Revenue Bars" },
                  ),
                ),
              }),
              box(
                { height: 95 },
                chart(
                  sankey({
                    stages: [
                      sankeyStage([sankeyNode("rev", "Revenue")], { label: "Inflow" }),
                      sankeyStage([sankeyNode("ebitda", "EBITDA")], { label: "Profit" }),
                    ],
                    links: [sankeyLink("rev", "ebitda", 100)],
                  }),
                  { id: "flow-sankey" },
                ),
              ),
              grid({ id: "meta-grid", cols: 2, gap: 8 }, [
                table({
                  id: "kpi-table",
                  tableStyle: "clean",
                  columns: [tableColumn(fr(1)), tableColumn(fr(1)), tableColumn(fr(1))],
                  headers: [
                    tableHeaderRow([tableCell("Metric"), tableCell("FY25-26", { colSpan: 2 })]),
                    tableHeaderRow([tableCell(""), tableCell("FY25"), tableCell("FY26")]),
                  ],
                  rows: [
                    tableRow([tableCell("Core\nRev"), tableCell("10"), tableCell("12")], {
                      kind: "data",
                    }),
                    tableRow([tableCell("Subtotal"), tableCell("10"), tableCell("12")], {
                      kind: "subtotal",
                    }),
                    tableRow([tableCell("Total"), tableCell("10"), tableCell("12")], {
                      kind: "total",
                    }),
                  ],
                }),
                stack({ gap: 4 }, [
                  list(
                    {
                      id: "takeaways",
                      textStyle: "body",
                      marker: discMarker(3),
                      indent: 10,
                      subIndent: 8,
                    },
                    [listItem("Line 1\nLine 2", [listItem("Sub item")])],
                  ),
                  layer({ id: "badge-layer" }, [image("logo", { id: "logo-img", fit: "contain" })]),
                ]),
              ]),
              diagram(
                {
                  id: "arch-diagram",
                  connectors: [
                    edge({
                      from: port("src", "right"),
                      to: port("dst-a", "left"),
                      stroke: { weight: 1, color: "ink" },
                      labels: [
                        connectorLabel({ at: 0.5 }, text("body", "Sync", { id: "edge-lbl-0" })),
                      ],
                    }),
                    bus({
                      from: port("src", "bottom"),
                      branches: [
                        busBranch(port("dst-a", "top"), [
                          connectorLabel({ at: 0.5 }, text("body", "B0", { id: "branch-lbl-0" })),
                        ]),
                        port("dst-b", "top"),
                      ],
                      stroke: { weight: 1, color: "ink" },
                      labels: [connectorLabel({ at: 0.4 }, text("body", "Trunk"))],
                    }),
                  ],
                },
                stack({ gap: 16 }, [
                  row({ gap: 36 }, [
                    box({ id: "src-box", anchor: "src", width: 44, height: 18 }),
                    box({ id: "dst-a-box", anchor: "dst-a", width: 44, height: 18 }),
                  ]),
                  box({ id: "dst-b-box", anchor: "dst-b", width: 44, height: 18 }),
                ]),
              ),
            ]),
          ),
        ),
        page(
          { id: "p-repeat" },
          box(
            { id: "root-box", padding: 12 },
            text("body", "Reused IDs on page 2", { id: "headline" }),
          ),
        ),
      ],
    });

    using images = new ImageAssets();
    images.insert("logo", VALID_PNG_1X1);

    const compiled = compile(spec, { images });
    try {
      const targets1: DocumentTargets = compiled.targets();
      const targets2: DocumentTargets = compiled.targets();
      // Referentially cached across repeated calls.
      expect(targets1).toBe(targets2);
      expect(Object.isFrozen(targets1)).toBe(true);
      expect(Object.isFrozen(targets1.pages)).toBe(true);

      expect(targets1.pages).toHaveLength(2);
      const p1 = targets1.pages[0];
      const p2 = targets1.pages[1];
      expect(p1).toBeDefined();
      expect(p2).toBeDefined();
      if (p1 === undefined || p2 === undefined) {
        return;
      }

      // Page 2 reuses page 1 IDs cleanly.
      expect(p2.page).toBe(2);
      expect(p2.pageId).toBe("p-repeat");
      expect(p2.nodes.map((n) => n.id)).toEqual(["root-box", "headline"]);

      // Recursive deep-freeze verification helper.
      const assertDeepFrozen = (value: unknown): void => {
        if (typeof value !== "object" || value === null) {
          return;
        }
        expect(Object.isFrozen(value)).toBe(true);
        if (Array.isArray(value)) {
          for (const item of value) {
            assertDeepFrozen(item);
          }
        } else {
          for (const entry of Object.values(value)) {
            assertDeepFrozen(entry);
          }
        }
      };
      assertDeepFrozen(targets1);

      expect(p1.page).toBe(1);
      expect(p1.pageId).toBe("p-main");
      expect(p1.size).toEqual({ width: 640, height: 520 });

      const byId = new Map(p1.nodes.map((node) => [node.id, node]));
      expect([...byId.keys()]).toEqual([
        "root-box",
        "main-stack",
        "header-row",
        "headline",
        "head-gap",
        "head-rule",
        "ex-chart",
        "rev-bars",
        "flow-sankey",
        "meta-grid",
        "kpi-table",
        "takeaways",
        "badge-layer",
        "logo-img",
        "arch-diagram",
        "src-box",
        "dst-a-box",
        "dst-b-box",
        "edge-lbl-0",
        "branch-lbl-0",
      ]);

      // Chart targets: timelineBars with 0-value bar (hasShape: false, hasLabel: true) + mark.
      const barsNode = byId.get("rev-bars");
      expect(barsNode?.kind).toBe("chart");
      expect(barsNode?.label).toBe("Revenue Bars");
      expect(barsNode?.detail?.type).toBe("chart");
      if (barsNode?.detail?.type === "chart") {
        expect(barsNode.detail.preset).toBe("timelineBars");
        expect(barsNode.detail.categories).toEqual(["Q1", "Q2"]);
        expect(barsNode.detail.series).toEqual([]);
        expect(barsNode.detail.marks).toEqual([
          { markIndex: 0, kind: "referenceLine", label: "Target" },
        ]);
        expect(Object.hasOwn(barsNode.detail, "sankeyStages")).toBe(false);
        for (const entry of barsNode.detail.targets) {
          expect(Object.hasOwn(entry, "layoutOrder")).toBe(false);
        }
        expect(
          barsNode.detail.targets.map(({ target, label, hasShape, hasLabel }) => ({
            target,
            label,
            hasShape,
            hasLabel,
          })),
        ).toEqual([
          {
            target: { kind: "bar", categoryIndex: 0 },
            label: "Q1",
            hasShape: true,
            hasLabel: true,
          },
          {
            target: { kind: "bar", categoryIndex: 1 },
            label: "Q2",
            hasShape: false,
            hasLabel: true,
          },
          {
            target: { kind: "mark", markIndex: 0 },
            label: "Target",
            hasShape: true,
            hasLabel: true,
          },
        ]);
        for (const entry of barsNode.detail.targets) {
          expect(entry.rect).toBeDefined();
          expect(Object.isFrozen(entry.rect)).toBe(true);
          expect(entry.rect?.width).toBeGreaterThan(0);
          expect(entry.rect?.height).toBeGreaterThan(0);
        }
      }

      // Sankey targets expose sankeyStages and stage/node/link targets.
      const sankeyNodeEntry = byId.get("flow-sankey");
      expect(sankeyNodeEntry?.detail?.type).toBe("chart");
      if (sankeyNodeEntry?.detail?.type === "chart") {
        expect(sankeyNodeEntry.detail.preset).toBe("sankey");
        expect(sankeyNodeEntry.detail.sankeyStages).toEqual([
          { stageIndex: 0, label: "Inflow", nodeIds: ["rev"] },
          { stageIndex: 1, label: "Profit", nodeIds: ["ebitda"] },
        ]);
      }

      // Table targets: normalized firstCellText + bottom-up single-span headerText + page-space rects & physical cells.
      const tableNode = byId.get("kpi-table");
      expect(tableNode?.detail?.type).toBe("table");
      if (tableNode?.detail?.type === "table") {
        expect(
          tableNode.detail.headerRows.map(({ index, firstCellText }) => ({
            index,
            ...(firstCellText !== undefined ? { firstCellText } : {}),
          })),
        ).toEqual([{ index: 0, firstCellText: "Metric" }, { index: 1 }]);
        expect(
          tableNode.detail.bodyRows.map(({ index, kind, firstCellText }) => ({
            index,
            kind,
            ...(firstCellText !== undefined ? { firstCellText } : {}),
          })),
        ).toEqual([
          { index: 0, kind: "data", firstCellText: "Core Rev" },
          { index: 1, kind: "subtotal", firstCellText: "Subtotal" },
          { index: 2, kind: "total", firstCellText: "Total" },
        ]);
        expect(
          tableNode.detail.columns.map(({ index, headerText }) => ({
            index,
            ...(headerText !== undefined ? { headerText } : {}),
          })),
        ).toEqual([
          { index: 0, headerText: "Metric" },
          { index: 1, headerText: "FY25" },
          { index: 2, headerText: "FY26" },
        ]);
        for (const hr of tableNode.detail.headerRows) {
          expect(hr.rect.width).toBeGreaterThan(0);
          expect(hr.rect.height).toBeGreaterThan(0);
          expect(hr.cells.length).toBeGreaterThan(0);
          for (const c of hr.cells) {
            expect(c.rect.width).toBeGreaterThan(0);
            expect(c.rect.height).toBeGreaterThan(0);
          }
        }
        expect(tableNode.detail.headerRows[0]?.cells.map((c) => [c.colStart, c.colSpan])).toEqual([
          [0, 1],
          [1, 2],
        ]);
        for (const br of tableNode.detail.bodyRows) {
          expect(br.rect.width).toBeGreaterThan(0);
          expect(br.rect.height).toBeGreaterThan(0);
          expect(br.cells).toHaveLength(3);
        }
        for (const col of tableNode.detail.columns) {
          expect(col.rect.width).toBeGreaterThan(0);
          expect(col.rect.height).toBeGreaterThan(0);
        }
      }

      // List targets: DFS pre-order depth + normalized text + positive page-space rect.
      const listNode = byId.get("takeaways");
      expect(listNode?.detail?.type).toBe("list");
      if (listNode?.detail?.type === "list") {
        expect(
          listNode.detail.items.map((item) => ({
            index: item.index,
            depth: item.depth,
            text: item.text,
          })),
        ).toEqual([
          { index: 0, depth: 0, text: "Line 1 Line 2" },
          { index: 1, depth: 1, text: "Sub item" },
        ]);
        for (const item of listNode.detail.items) {
          expect(item.rect.width).toBeGreaterThan(0);
          expect(item.rect.height).toBeGreaterThan(0);
        }
      }

      // Diagram targets: lexical anchors + edge + bus with optional elementId and page-space rects on labels.
      const diagNode = byId.get("arch-diagram");
      expect(diagNode?.detail?.type).toBe("diagram");
      if (diagNode?.detail?.type === "diagram") {
        expect(diagNode.detail.anchors.map((a) => a.name)).toEqual(["src", "dst-a", "dst-b"]);
        for (const a of diagNode.detail.anchors) {
          expect(a.rect.width).toBeGreaterThan(0);
          expect(a.rect.height).toBeGreaterThan(0);
        }
        expect(
          diagNode.detail.connectors.map((c) =>
            c.kind === "edge"
              ? {
                  kind: c.kind,
                  index: c.index,
                  fromAnchor: c.fromAnchor,
                  toAnchor: c.toAnchor,
                  labels: c.labels.map(({ index, elementId }) => ({
                    index,
                    ...(elementId !== undefined ? { elementId } : {}),
                  })),
                }
              : {
                  kind: c.kind,
                  index: c.index,
                  fromAnchor: c.fromAnchor,
                  labels: c.labels.map(({ index, elementId }) => ({
                    index,
                    ...(elementId !== undefined ? { elementId } : {}),
                  })),
                  branches: c.branches.map((br) => ({
                    index: br.index,
                    toAnchor: br.toAnchor,
                    labels: br.labels.map(({ index, elementId }) => ({
                      index,
                      ...(elementId !== undefined ? { elementId } : {}),
                    })),
                  })),
                },
          ),
        ).toEqual([
          {
            kind: "edge",
            index: 0,
            fromAnchor: "src",
            toAnchor: "dst-a",
            labels: [{ index: 0, elementId: "edge-lbl-0" }],
          },
          {
            kind: "bus",
            index: 1,
            fromAnchor: "src",
            labels: [{ index: 0 }],
            branches: [
              {
                index: 0,
                toAnchor: "dst-a",
                labels: [{ index: 0, elementId: "branch-lbl-0" }],
              },
              {
                index: 1,
                toAnchor: "dst-b",
                labels: [],
              },
            ],
          },
        ]);
      }
    } finally {
      compiled.dispose();
    }

    // Disposed handle throws HANDLE_DISPOSED on targets().
    expectF10Error(() => compiled.targets(), "HANDLE_DISPOSED");

    // Same-page duplicate node ID rehydrates as F10Error("DUPLICATE_NODE_ID") with exact astPath.
    const dupSiblingSpec = document({
      defaultPageSize: { width: 300, height: 200 },
      themes: { light: baseTheme() },
      defaultTheme: "light",
      pages: [
        page({}, stack([text("body", "A", { id: "dup" }), text("body", "B", { id: "dup" })])),
      ],
    });
    expectF10Error(
      () => compile(dupSiblingSpec),
      "DUPLICATE_NODE_ID",
      "pages[0].root.children[1].node.id",
      { expectCause: true },
    );

    // Duplicate ID between diagram body and connector label also fails with exact astPath.
    const dupDiagramLabelSpec = document({
      defaultPageSize: { width: 300, height: 200 },
      themes: { light: baseTheme() },
      defaultTheme: "light",
      pages: [
        page(
          {},
          diagram(
            {
              connectors: [
                edge({
                  from: port("a", "right"),
                  to: port("b", "left"),
                  stroke: { weight: 1, color: "ink" },
                  labels: [connectorLabel({}, text("body", "X", { id: "shared" }))],
                }),
              ],
            },
            row([
              box({ id: "shared", anchor: "a", width: 40, height: 20 }),
              box({ anchor: "b", width: 40, height: 20 }),
            ]),
          ),
        ),
      ],
    });
    expectF10Error(
      () => compile(dupDiagramLabelSpec),
      "DUPLICATE_NODE_ID",
      "pages[0].root.connectors[0].labels[0].node.id",
      { expectCause: true },
    );

    // Malformed target JSON rejection across decodeDocumentTargets.
    const basePage = {
      page: 1,
      size: { width: 100, height: 100 },
      nodes: [],
      spans: [],
    };
    const baseRect = { x: 0, y: 0, width: 10, height: 10 };
    const malformedPayloads: readonly string[] = [
      "{bad",
      "[]",
      "{}",
      JSON.stringify({ pages: [{ page: 1, size: { width: 100, height: 100 }, nodes: [] }] }),
      JSON.stringify({ pages: [{ ...basePage, spans: "not-array" }] }),
      JSON.stringify({
        pages: [
          {
            ...basePage,
            spans: [{ id: "", astPath: "pages[0].root.runs[0]", text: "x", rects: [baseRect] }],
          },
        ],
      }),
      JSON.stringify({
        pages: [
          {
            ...basePage,
            spans: [
              {
                id: "s1",
                astPath: "pages[0].root.runs[0]",
                ownerNodeId: "",
                text: "x",
                rects: [baseRect],
              },
            ],
          },
        ],
      }),
      JSON.stringify({
        pages: [
          {
            ...basePage,
            spans: [{ id: "s1", astPath: "pages[0].root.runs[0]", text: 42, rects: [baseRect] }],
          },
        ],
      }),
      JSON.stringify({
        pages: [
          {
            ...basePage,
            spans: [
              {
                id: "s1",
                astPath: "pages[0].root.runs[0]",
                text: "x",
                rects: [{ x: 0, y: 0, width: -1, height: 5 }],
              },
            ],
          },
        ],
      }),
      JSON.stringify({
        pages: [
          {
            ...basePage,
            spans: [{ id: "s1", astPath: "pages[0].root.runs[0]", text: "x", rects: "bad" }],
          },
        ],
      }),
      JSON.stringify({ pages: [{ ...basePage, page: 0 }] }),
      JSON.stringify({ pages: [{ ...basePage, pageId: 123 }] }),
      JSON.stringify({ pages: [{ ...basePage, size: { width: -1, height: 10 } }] }),
      JSON.stringify({
        pages: [
          {
            ...basePage,
            nodes: [{ id: "", kind: "box", astPath: "pages[0].root", rect: baseRect }],
          },
        ],
      }),
      JSON.stringify({
        pages: [
          {
            ...basePage,
            nodes: [{ id: "n", kind: "widget", astPath: "pages[0].root", rect: baseRect }],
          },
        ],
      }),
      JSON.stringify({
        pages: [
          {
            ...basePage,
            nodes: [
              {
                id: "n",
                kind: "box",
                astPath: "pages[0].root",
                rect: { x: 0, y: 0, width: -1, height: 5 },
              },
            ],
          },
        ],
      }),
      // Unexpected detail on non-composite node
      JSON.stringify({
        pages: [
          {
            ...basePage,
            nodes: [
              {
                id: "n",
                kind: "text",
                astPath: "pages[0].root",
                rect: baseRect,
                detail: { type: "list", items: [] },
              },
            ],
          },
        ],
      }),
      // Missing detail on composite node
      JSON.stringify({
        pages: [
          {
            ...basePage,
            nodes: [{ id: "c", kind: "chart", astPath: "pages[0].root", rect: baseRect }],
          },
        ],
      }),
      // Invalid ChartPreset
      JSON.stringify({
        pages: [
          {
            ...basePage,
            nodes: [
              {
                id: "c",
                kind: "chart",
                astPath: "pages[0].root",
                rect: baseRect,
                detail: {
                  type: "chart",
                  preset: "radar",
                  categories: [],
                  series: [],
                  marks: [],
                  targets: [],
                },
              },
            ],
          },
        ],
      }),
      // Missing sankeyStages on sankey preset
      JSON.stringify({
        pages: [
          {
            ...basePage,
            nodes: [
              {
                id: "c",
                kind: "chart",
                astPath: "pages[0].root",
                rect: baseRect,
                detail: {
                  type: "chart",
                  preset: "sankey",
                  categories: [],
                  series: [],
                  marks: [],
                  targets: [],
                },
              },
            ],
          },
        ],
      }),
      // Unexpected sankeyStages on non-sankey preset
      JSON.stringify({
        pages: [
          {
            ...basePage,
            nodes: [
              {
                id: "c",
                kind: "chart",
                astPath: "pages[0].root",
                rect: baseRect,
                detail: {
                  type: "chart",
                  preset: "timelineBars",
                  categories: [],
                  series: [],
                  marks: [],
                  sankeyStages: [],
                  targets: [],
                },
              },
            ],
          },
        ],
      }),
      // Unknown ChartTarget.kind
      JSON.stringify({
        pages: [
          {
            ...basePage,
            nodes: [
              {
                id: "c",
                kind: "chart",
                astPath: "pages[0].root",
                rect: baseRect,
                detail: {
                  type: "chart",
                  preset: "timelineBars",
                  categories: [],
                  series: [],
                  marks: [],
                  targets: [
                    { target: { kind: "wedge", index: 0 }, hasShape: true, hasLabel: false },
                  ],
                },
              },
            ],
          },
        ],
      }),
      // Bad ChartMarkKind
      JSON.stringify({
        pages: [
          {
            ...basePage,
            nodes: [
              {
                id: "c",
                kind: "chart",
                astPath: "pages[0].root",
                rect: baseRect,
                detail: {
                  type: "chart",
                  preset: "timelineBars",
                  categories: [],
                  series: [],
                  marks: [{ markIndex: 0, kind: "sparkline" }],
                  targets: [],
                },
              },
            ],
          },
        ],
      }),
      // Missing layoutOrder on treemap tile
      JSON.stringify({
        pages: [
          {
            ...basePage,
            nodes: [
              {
                id: "c",
                kind: "chart",
                astPath: "pages[0].root",
                rect: baseRect,
                detail: {
                  type: "chart",
                  preset: "treemap",
                  categories: ["A"],
                  series: [],
                  marks: [],
                  targets: [
                    { target: { kind: "tile", itemIndex: 0 }, hasShape: true, hasLabel: true },
                  ],
                },
              },
            ],
          },
        ],
      }),
      // Missing layoutOrder on groupedTreemap group
      JSON.stringify({
        pages: [
          {
            ...basePage,
            nodes: [
              {
                id: "c",
                kind: "chart",
                astPath: "pages[0].root",
                rect: baseRect,
                detail: {
                  type: "chart",
                  preset: "groupedTreemap",
                  categories: [],
                  series: ["G0"],
                  marks: [],
                  targets: [
                    {
                      target: { kind: "treemapGroup", groupIndex: 0 },
                      hasShape: true,
                      hasLabel: true,
                    },
                  ],
                },
              },
            ],
          },
        ],
      }),
      // Malformed negative layoutOrder on groupedTreemap tile
      JSON.stringify({
        pages: [
          {
            ...basePage,
            nodes: [
              {
                id: "c",
                kind: "chart",
                astPath: "pages[0].root",
                rect: baseRect,
                detail: {
                  type: "chart",
                  preset: "groupedTreemap",
                  categories: [],
                  series: ["G0"],
                  marks: [],
                  targets: [
                    {
                      target: { kind: "tile", groupIndex: 0, itemIndex: 0 },
                      hasShape: true,
                      hasLabel: true,
                      layoutOrder: -1,
                    },
                  ],
                },
              },
            ],
          },
        ],
      }),
      // Malformed fractional layoutOrder on treemap tile
      JSON.stringify({
        pages: [
          {
            ...basePage,
            nodes: [
              {
                id: "c",
                kind: "chart",
                astPath: "pages[0].root",
                rect: baseRect,
                detail: {
                  type: "chart",
                  preset: "treemap",
                  categories: ["A"],
                  series: [],
                  marks: [],
                  targets: [
                    {
                      target: { kind: "tile", itemIndex: 0 },
                      hasShape: true,
                      hasLabel: true,
                      layoutOrder: 0.5,
                    },
                  ],
                },
              },
            ],
          },
        ],
      }),
      // Unexpected layoutOrder on non-treemap preset
      JSON.stringify({
        pages: [
          {
            ...basePage,
            nodes: [
              {
                id: "c",
                kind: "chart",
                astPath: "pages[0].root",
                rect: baseRect,
                detail: {
                  type: "chart",
                  preset: "timelineBars",
                  categories: ["Q1"],
                  series: [],
                  marks: [],
                  targets: [
                    {
                      target: { kind: "bar", categoryIndex: 0 },
                      hasShape: true,
                      hasLabel: true,
                      layoutOrder: 0,
                    },
                  ],
                },
              },
            ],
          },
        ],
      }),
      // Bad TableRowKind
      JSON.stringify({
        pages: [
          {
            ...basePage,
            nodes: [
              {
                id: "t",
                kind: "table",
                astPath: "pages[0].root",
                rect: baseRect,
                detail: {
                  type: "table",
                  headerRows: [],
                  bodyRows: [{ index: 0, kind: "footer" }],
                  columns: [],
                },
              },
            ],
          },
        ],
      }),
      // Negative list depth
      JSON.stringify({
        pages: [
          {
            ...basePage,
            nodes: [
              {
                id: "l",
                kind: "list",
                astPath: "pages[0].root",
                rect: baseRect,
                detail: { type: "list", items: [{ index: 0, depth: -1, text: "bad" }] },
              },
            ],
          },
        ],
      }),
      // Unknown diagram connector kind
      JSON.stringify({
        pages: [
          {
            ...basePage,
            nodes: [
              {
                id: "d",
                kind: "diagram",
                astPath: "pages[0].root",
                rect: baseRect,
                detail: {
                  type: "diagram",
                  connectors: [{ kind: "arc", index: 0, fromAnchor: "a", labels: [] }],
                },
              },
            ],
          },
        ],
      }),
      // Non-string connector label elementId
      JSON.stringify({
        pages: [
          {
            ...basePage,
            nodes: [
              {
                id: "d",
                kind: "diagram",
                astPath: "pages[0].root",
                rect: baseRect,
                detail: {
                  type: "diagram",
                  anchors: [],
                  connectors: [
                    {
                      kind: "edge",
                      index: 0,
                      fromAnchor: "a",
                      toAnchor: "b",
                      labels: [{ index: 0, elementId: 99, rect: baseRect }],
                    },
                  ],
                },
              },
            ],
          },
        ],
      }),
      // Missing table row cells / rect or invalid table cell colSpan == 0
      JSON.stringify({
        pages: [
          {
            ...basePage,
            nodes: [
              {
                id: "t",
                kind: "table",
                astPath: "pages[0].root",
                rect: baseRect,
                detail: {
                  type: "table",
                  headerRows: [],
                  bodyRows: [
                    {
                      index: 0,
                      kind: "data",
                      rect: baseRect,
                      cells: [{ colStart: 0, colSpan: 0, rect: baseRect }],
                    },
                  ],
                  columns: [{ index: 0, rect: baseRect }],
                },
              },
            ],
          },
        ],
      }),
      // Missing diagram anchors array
      JSON.stringify({
        pages: [
          {
            ...basePage,
            nodes: [
              {
                id: "d",
                kind: "diagram",
                astPath: "pages[0].root",
                rect: baseRect,
                detail: {
                  type: "diagram",
                  connectors: [],
                },
              },
            ],
          },
        ],
      }),
      // Missing detail on image node
      JSON.stringify({
        pages: [
          {
            ...basePage,
            nodes: [{ id: "img", kind: "image", astPath: "pages[0].root", rect: baseRect }],
          },
        ],
      }),
      // Invalid ImageTargets.format
      JSON.stringify({
        pages: [
          {
            ...basePage,
            nodes: [
              {
                id: "img",
                kind: "image",
                astPath: "pages[0].root",
                rect: baseRect,
                detail: { type: "image", format: "gif" },
              },
            ],
          },
        ],
      }),
      // Unexpected svgElements on raster image
      JSON.stringify({
        pages: [
          {
            ...basePage,
            nodes: [
              {
                id: "img",
                kind: "image",
                astPath: "pages[0].root",
                rect: baseRect,
                detail: { type: "image", format: "png", svgElements: [] },
              },
            ],
          },
        ],
      }),
      // Unexpected duplicateSvgIds on raster image
      JSON.stringify({
        pages: [
          {
            ...basePage,
            nodes: [
              {
                id: "img",
                kind: "image",
                astPath: "pages[0].root",
                rect: baseRect,
                detail: { type: "image", format: "jpeg", duplicateSvgIds: ["dup"] },
              },
            ],
          },
        ],
      }),
      // Missing svgElements on SVG image
      JSON.stringify({
        pages: [
          {
            ...basePage,
            nodes: [
              {
                id: "img",
                kind: "image",
                astPath: "pages[0].root",
                rect: baseRect,
                detail: { type: "image", format: "svg" },
              },
            ],
          },
        ],
      }),
      // Invalid SvgElementKind
      JSON.stringify({
        pages: [
          {
            ...basePage,
            nodes: [
              {
                id: "img",
                kind: "image",
                astPath: "pages[0].root",
                rect: baseRect,
                detail: {
                  type: "image",
                  format: "svg",
                  svgElements: [{ id: "el", kind: "circle", rect: baseRect }],
                },
              },
            ],
          },
        ],
      }),
      // Empty SvgElementTargetInfo.parentId
      JSON.stringify({
        pages: [
          {
            ...basePage,
            nodes: [
              {
                id: "img",
                kind: "image",
                astPath: "pages[0].root",
                rect: baseRect,
                detail: {
                  type: "image",
                  format: "svg",
                  svgElements: [{ id: "el", kind: "path", rect: baseRect, parentId: "" }],
                },
              },
            ],
          },
        ],
      }),
      // Empty entry inside duplicateSvgIds
      JSON.stringify({
        pages: [
          {
            ...basePage,
            nodes: [
              {
                id: "img",
                kind: "image",
                astPath: "pages[0].root",
                rect: baseRect,
                detail: {
                  type: "image",
                  format: "svg",
                  svgElements: [],
                  duplicateSvgIds: [""],
                },
              },
            ],
          },
        ],
      }),
    ];
    for (const payload of malformedPayloads) {
      expectF10Error(() => decodeDocumentTargets(payload), "INVALID_JSON");
    }

    // Valid raster & SVG ImageTargets decode and freeze cleanly.
    const decoded = decodeDocumentTargets(
      JSON.stringify({
        pages: [
          {
            ...basePage,
            nodes: [
              {
                id: "hero-png",
                kind: "image",
                astPath: "pages[0].root.children[0].node",
                rect: baseRect,
                detail: { type: "image", format: "png" },
              },
              {
                id: "hero-svg",
                kind: "image",
                astPath: "pages[0].root.children[1].node",
                rect: baseRect,
                detail: {
                  type: "image",
                  format: "svg",
                  svgElements: [
                    { id: "outer", kind: "group", rect: baseRect },
                    { id: "line", kind: "path", rect: baseRect, parentId: "outer" },
                    { id: "pic", kind: "image", rect: baseRect, parentId: "outer" },
                  ],
                  duplicateSvgIds: ["dup"],
                },
              },
            ],
          },
        ],
      }),
    );
    const pngNode = decoded.pages[0]?.nodes[0];
    expect(pngNode?.detail).toEqual({ type: "image", format: "png" });
    expect(Object.hasOwn(pngNode?.detail ?? {}, "svgElements")).toBe(false);
    const svgNode = decoded.pages[0]?.nodes[1];
    expect(svgNode?.detail).toEqual({
      type: "image",
      format: "svg",
      svgElements: [
        { id: "outer", kind: "group", rect: baseRect },
        { id: "line", kind: "path", rect: baseRect, parentId: "outer" },
        { id: "pic", kind: "image", rect: baseRect, parentId: "outer" },
      ],
      duplicateSvgIds: ["dup"],
    });
    expect(Object.isFrozen(svgNode?.detail)).toBe(true);
  });
});

describe("RasterSession, PNG output, and release WASM SIMD128 verification", () => {
  it("preserves +simd128 in the release stripped dist/wasm/f10_wasm_bg.wasm target_features section", () => {
    const features = readWasmTargetFeatures(readWasmBytes());
    expect(features.some((f) => f.prefix === "+" && f.name === "simd128")).toBe(true);
  });

  it("renders opaque RGBA8 frames and deterministic PNGs across Scale and Canvas letterboxing modes, survives CompiledDocument disposal, and enforces all error contracts", () => {
    expect(hasRasterSupport()).toBe(true);

    const spec = document({
      metadata: { title: "Raster Runtime Test" },
      defaultPageSize: { width: 400, height: 240 },
      themes: { light: baseTheme() },
      defaultTheme: "light",
      pages: [
        page(
          { id: "cover", fill: "#111827" },
          box({ padding: 16, fill: "#FFFFFF", radius: 6 }, text("body", "Raster cover")),
        ),
        page(
          { id: "square", size: { width: 200, height: 200 }, fill: "#0F172A" },
          box({ width: 200, height: 200, fill: "#2563EB" }),
        ),
      ],
    });

    const doc = compile(spec);
    let detachedSession: RasterSession | null = null;
    let expectedDetachedRgba: Uint8Array;
    let expectedDetachedPng: Uint8Array;
    try {
      // Default Scale { scale: 2.0 } -> 800x480 for cover, 400x400 for square.
      using defaultSession = openRasterSession(doc);
      expect(defaultSession).toBeInstanceOf(RasterSession);
      expect(defaultSession.disposed).toBe(false);

      const coverSize: PixelSize = defaultSession.pagePixelSize(1);
      expect(coverSize).toEqual({ width: 800, height: 480 });
      expect(defaultSession.pagePixelSize("cover")).toEqual(coverSize);
      expect(defaultSession.pagePixelSize("square")).toEqual({ width: 400, height: 400 });

      const frame1: RasterFrame = defaultSession.renderFrame(1);
      expect(frame1.width).toBe(800);
      expect(frame1.height).toBe(480);
      expect(frame1.data).toBeInstanceOf(Uint8Array);
      expect(frame1.data.byteLength).toBe(800 * 480 * 4);
      let allOpaque = true;
      for (let i = 3; i < frame1.data.byteLength; i += 4) {
        if (frame1.data[i] !== 255) {
          allOpaque = false;
          break;
        }
      }
      expect(allOpaque).toBe(true);

      const png1 = defaultSession.renderPng("cover");
      expect(png1.subarray(0, 8)).toEqual(new Uint8Array([137, 80, 78, 71, 13, 10, 26, 10]));
      expect(Buffer.compare(defaultSession.renderFrame("cover").data, frame1.data)).toBe(0);
      expect(Buffer.compare(defaultSession.renderPng(1), png1)).toBe(0);

      // Stateless root `CompiledDocument.emitPng()` / `emitFrame()` match `openRasterSession()` bit-for-bit.
      const staticFrame1 = doc.emitFrame(1);
      expect(staticFrame1.width).toBe(frame1.width);
      expect(staticFrame1.height).toBe(frame1.height);
      expect(Buffer.compare(staticFrame1.data, frame1.data)).toBe(0);
      expect(Buffer.compare(doc.emitPng("cover"), png1)).toBe(0);

      // Canvas letterboxing: 200x200 square inside 400x200 canvas -> centered at x=100..300,
      // left/right mattes carry Page.fill (#0F172A) with opaque alpha=255.
      const canvasSize: RasterSize = { type: "canvas", width: 400, height: 200 };
      const canvasOpts: RasterOptions = { size: canvasSize };
      using canvasSession = openRasterSession(doc, canvasOpts);
      expect(canvasSession.pagePixelSize("square")).toEqual({ width: 400, height: 200 });
      const letterboxed = canvasSession.renderFrame("square");
      expect(letterboxed.width).toBe(400);
      expect(letterboxed.height).toBe(200);
      expect(Buffer.compare(doc.emitFrame("square", canvasOpts).data, letterboxed.data)).toBe(0);
      expect(
        Buffer.compare(doc.emitPng("square", canvasOpts), canvasSession.renderPng("square")),
      ).toBe(0);
      const pxAt = (x: number, y: number): readonly number[] => {
        const off = (y * letterboxed.width + x) * 4;
        return [
          letterboxed.data[off] ?? -1,
          letterboxed.data[off + 1] ?? -1,
          letterboxed.data[off + 2] ?? -1,
          letterboxed.data[off + 3] ?? -1,
        ];
      };
      expect(pxAt(10, 100)).toEqual([0x0f, 0x17, 0x2a, 255]);
      expect(pxAt(200, 100)).toEqual([0x25, 0x63, 0xeb, 255]);
      expect(pxAt(390, 100)).toEqual([0x0f, 0x17, 0x2a, 255]);

      // Error contracts on valid doc.
      for (const badOpts of [{ unknown: true }, { size: { type: "pixel", width: 100 } }]) {
        expectF10Error(() => invokeRawOpenRasterSession(doc, badOpts), "INVALID_JSON");
        expectF10Error(() => invokeRawEmitPng(doc, 1, badOpts), "INVALID_JSON");
        expectF10Error(() => invokeRawEmitFrame(doc, 1, badOpts), "INVALID_JSON");
      }

      for (const nonFiniteOpts of [
        { size: { type: "scale", scale: Number.NaN } },
        { size: { type: "scale", scale: Number.POSITIVE_INFINITY } },
        { size: { type: "scale", scale: Number.NEGATIVE_INFINITY } },
      ]) {
        expectF10Error(
          () => invokeRawOpenRasterSession(doc, nonFiniteOpts),
          "INVALID_VALUE",
          "size.scale",
        );
        expectF10Error(
          () => invokeRawEmitPng(doc, 1, nonFiniteOpts),
          "INVALID_VALUE",
          "size.scale",
        );
        expectF10Error(
          () => invokeRawEmitFrame(doc, 1, nonFiniteOpts),
          "INVALID_VALUE",
          "size.scale",
        );
      }

      for (const invalidOpts of [
        { size: { type: "scale", scale: 0 } },
        { size: { type: "scale", scale: -1 } },
        { size: { type: "scale", scale: 100 } },
        { size: { type: "canvas", width: 0, height: 100 } },
        { size: { type: "canvas", width: 100, height: 0 } },
        { size: { type: "canvas", width: 20_000, height: 100 } },
        { size: { type: "canvas", width: 16_384, height: 16_384 } },
      ] satisfies readonly RasterOptions[]) {
        expectF10Error(() => openRasterSession(doc, invalidOpts), "INVALID_RASTER_OPTIONS");
        expectF10Error(() => doc.emitPng(1, invalidOpts), "INVALID_RASTER_OPTIONS");
        expectF10Error(() => doc.emitFrame(1, invalidOpts), "INVALID_RASTER_OPTIONS");
      }

      for (const badPage of [0, -1, 1.5, null, undefined, {}]) {
        expectF10Error(
          () => invokeRawSessionMethod(defaultSession, "pagePixelSize", badPage),
          "INVALID_JSON",
        );
        expectF10Error(
          () => invokeRawSessionMethod(defaultSession, "renderFrame", badPage),
          "INVALID_JSON",
        );
        expectF10Error(
          () => invokeRawSessionMethod(defaultSession, "renderPng", badPage),
          "INVALID_JSON",
        );
        expectF10Error(() => invokeRawEmitPng(doc, badPage), "INVALID_JSON");
        expectF10Error(() => invokeRawEmitFrame(doc, badPage), "INVALID_JSON");
      }

      for (const nonFinitePage of [
        Number.NaN,
        Number.POSITIVE_INFINITY,
        Number.NEGATIVE_INFINITY,
      ]) {
        expectF10Error(
          () => invokeRawSessionMethod(defaultSession, "pagePixelSize", nonFinitePage),
          "INVALID_VALUE",
        );
        expectF10Error(
          () => invokeRawSessionMethod(defaultSession, "renderFrame", nonFinitePage),
          "INVALID_VALUE",
        );
        expectF10Error(
          () => invokeRawSessionMethod(defaultSession, "renderPng", nonFinitePage),
          "INVALID_VALUE",
        );
        expectF10Error(() => invokeRawEmitPng(doc, nonFinitePage), "INVALID_VALUE");
        expectF10Error(() => invokeRawEmitFrame(doc, nonFinitePage), "INVALID_VALUE");
      }

      for (const missingPage of [99, "", "missing"] as const) {
        expectF10Error(() => defaultSession.pagePixelSize(missingPage), "INVALID_PAGE_SELECTOR");
        expectF10Error(() => defaultSession.renderFrame(missingPage), "INVALID_PAGE_SELECTOR");
        expectF10Error(() => defaultSession.renderPng(missingPage), "INVALID_PAGE_SELECTOR");
        expectF10Error(() => doc.emitPng(missingPage), "INVALID_PAGE_SELECTOR");
        expectF10Error(() => doc.emitFrame(missingPage), "INVALID_PAGE_SELECTOR");
      }

      // Scale { scale: 50 } on 400x240pt -> 20000x12000 > MAX_RASTER_EDGE_PX -> RASTER_EMIT_FAILED.
      using overflowScaleSession = openRasterSession(doc, { size: { type: "scale", scale: 50 } });
      expectF10Error(() => overflowScaleSession.pagePixelSize(1), "RASTER_EMIT_FAILED");
      expectF10Error(() => overflowScaleSession.renderFrame(1), "RASTER_EMIT_FAILED");
      expectF10Error(() => overflowScaleSession.renderPng(1), "RASTER_EMIT_FAILED");

      detachedSession = openRasterSession(doc, { size: { type: "scale", scale: 1 } });
      expectedDetachedRgba = detachedSession.renderFrame(1).data;
      expectedDetachedPng = detachedSession.renderPng(1);
    } finally {
      doc.dispose();
    }

    // Disposed CompiledDocument rejects openRasterSession / emitPng / emitFrame with HANDLE_DISPOSED.
    expectF10Error(() => openRasterSession(doc), "HANDLE_DISPOSED");
    expectF10Error(() => doc.emitPng(1), "HANDLE_DISPOSED");
    expectF10Error(() => doc.emitFrame(1), "HANDLE_DISPOSED");

    // Detached RasterSession survives CompiledDocument disposal and yields byte-identical output.
    expect(detachedSession).not.toBeNull();
    if (detachedSession !== null) {
      expect(detachedSession.pagePixelSize(1)).toEqual({ width: 400, height: 240 });
      expect(Buffer.compare(detachedSession.renderFrame(1).data, expectedDetachedRgba)).toBe(0);
      expect(Buffer.compare(detachedSession.renderPng(1), expectedDetachedPng)).toBe(0);

      detachedSession.dispose();
      expect(detachedSession.disposed).toBe(true);
      // Idempotent double-dispose is a safe no-op.
      detachedSession.dispose();
      expectF10Error(() => detachedSession?.pagePixelSize(1), "HANDLE_DISPOSED");
      expectF10Error(() => detachedSession?.renderFrame(1), "HANDLE_DISPOSED");
      expectF10Error(() => detachedSession?.renderPng(1), "HANDLE_DISPOSED");
    }

    // Pass 3 error document blocks openRasterSession / emitPng / emitFrame with EMIT_BLOCKED, while invalid options fail first.
    using overflowDoc = compile(makeOverflowSpec());
    expectF10Error(
      () => openRasterSession(overflowDoc, { size: { type: "scale", scale: 0 } }),
      "INVALID_RASTER_OPTIONS",
    );
    expectF10Error(() => openRasterSession(overflowDoc), "EMIT_BLOCKED");
    expectF10Error(
      () => overflowDoc.emitPng(1, { size: { type: "scale", scale: 0 } }),
      "INVALID_RASTER_OPTIONS",
    );
    expectF10Error(() => overflowDoc.emitPng(1), "EMIT_BLOCKED");
    expectF10Error(
      () => overflowDoc.emitFrame(1, { size: { type: "scale", scale: 0 } }),
      "INVALID_RASTER_OPTIONS",
    );
    expectF10Error(() => overflowDoc.emitFrame(1), "EMIT_BLOCKED");
  });

  it("renders animated FrameState overrides, SpotlightSpec wash, transitions, and rejects NaN/Infinity and removed fields", () => {
    const spec = document({
      metadata: { title: "Spotlight & RasterSession TS Runtime Test" },
      defaultPageSize: { width: 640, height: 360 },
      themes: { light: baseTheme() },
      defaultTheme: "light",
      pages: [
        page(
          { id: "s1", fill: "#1e3a8a" },
          stack({ gap: 12, align: "stretch" }, [
            box(
              { id: "card1", padding: 24, fill: "#2563eb" },
              text("body", "Animated slide one headline", { id: "title1" }),
            ),
            box(
              { id: "card1b", padding: 16, fill: "#0f766e" },
              text("body", "Secondary metric card", { id: "subtitle1" }),
            ),
          ]),
        ),
        page(
          { id: "s2", fill: "#14532d" },
          box(
            { id: "card2", padding: 24, fill: "#16a34a" },
            text("body", "Animated slide two headline", { id: "title2" }),
          ),
        ),
      ],
    });

    using compiled = compile(spec);
    expect(compiled.diagnostics()).toEqual([]);

    // 0. `targets()` exposes named nodes without any removed `textFillSlot` metadata.
    const targets = compiled.targets();
    const s1Nodes = targets.pages[0]?.nodes ?? [];
    const card1Info = s1Nodes.find((n) => n.id === "card1");
    expect(card1Info).toBeDefined();
    expect(card1Info !== undefined && "textFillSlot" in card1Info).toBe(false);

    // 1. Animated renderFrame / renderPng with SpotlightSpec + EmphasisBox & resting identity parity.
    using sess = openRasterSession(compiled, { size: { type: "canvas", width: 640, height: 360 } });
    const rest1 = sess.renderFrame(1);
    const restEmpty = sess.renderFrame(1, {});
    expect(Buffer.compare(restEmpty.data, rest1.data)).toBe(0);
    const restSpotZero = sess.renderFrame(1, {
      spotlight: {
        cutouts: [{ region: { type: "target", target: { type: "node", id: "card1" } } }],
        dimOpacity: 0.25,
        opacity: 0,
      },
    });
    expect(Buffer.compare(restSpotZero.data, rest1.data)).toBe(0);

    const animState: FrameState = {
      overrides: [
        {
          target: { type: "node", id: "card1" },
          opacity: 0.5,
          transform: { translateY: 4.5, scaleX: 0.98, scaleY: 0.98 },
        },
        {
          target: { type: "node", id: "title1" },
          opacity: 0.75,
        },
      ],
      spotlight: {
        cutouts: [
          {
            region: { type: "target", target: { type: "node", id: "card1" } },
            padding: 4,
            radius: 6,
            weight: 1,
          },
        ],
        dimOpacity: 0.25,
        opacity: 1,
      },
      emphasisBoxes: [
        {
          region: { type: "target", target: { type: "node", id: "card1" } },
          strokeColor: "#dc2626",
          strokeWidth: 2,
          padding: 4,
        },
      ],
    };
    const animFrame = sess.renderFrame("s1", animState);
    expect(animFrame.width).toBe(640);
    expect(animFrame.height).toBe(360);
    expect(Buffer.compare(animFrame.data, rest1.data)).not.toBe(0);
    const animPng = sess.renderPng("s1", animState);
    expect(animPng.subarray(0, 8)).toEqual(new Uint8Array([137, 80, 78, 71, 13, 10, 26, 10]));

    // 2. Cross-page renderTransition / renderTransitionPng across full canvas.
    const startRef = sess.renderFrame("s1");
    const endRef = sess.renderFrame("s2");
    const t0: TransitionSpec = {
      kind: { type: "slide", direction: "left" },
      progress: 0,
    };
    const t50: TransitionSpec = {
      kind: { type: "slide", direction: "left" },
      progress: 0.5,
    };
    const t100: TransitionSpec = {
      kind: { type: "slide", direction: "left" },
      progress: 1,
    };
    const f0 = sess.renderTransition("s1", "s2", t0);
    const f50 = sess.renderTransition("s1", "s2", t50);
    const f100 = sess.renderTransition("s1", "s2", t100);
    expect(Buffer.compare(f0.data, startRef.data)).toBe(0);
    expect(Buffer.compare(f100.data, endRef.data)).toBe(0);
    expect(Buffer.compare(f50.data, f0.data)).not.toBe(0);
    expect(Buffer.compare(f50.data, f100.data)).not.toBe(0);

    const tPng = sess.renderTransitionPng("s1", "s2", t50);
    expect(tPng.subarray(0, 8)).toEqual(new Uint8Array([137, 80, 78, 71, 13, 10, 26, 10]));

    // 3. Non-finite JS numbers and invalid SpotlightSpec fail fast with INVALID_FRAME_STATE.
    expectF10Error(
      () =>
        sess.renderFrame(1, {
          overrides: [{ target: { type: "node", id: "card1" }, opacity: Number.NaN }],
        }),
      "INVALID_FRAME_STATE",
    );
    expectF10Error(
      () =>
        sess.renderPng(1, {
          overrides: [
            {
              target: { type: "node", id: "card1" },
              transform: { translateX: Number.POSITIVE_INFINITY },
            },
          ],
        }),
      "INVALID_FRAME_STATE",
    );
    expectF10Error(
      () =>
        sess.renderFrame(1, {
          spotlight: { cutouts: [], dimOpacity: 0.25 },
        }),
      "INVALID_FRAME_STATE",
    );
    expectF10Error(
      () =>
        sess.renderFrame(1, {
          spotlight: {
            cutouts: [{ region: { type: "rect", x: 0, y: 0, width: 20, height: 20 } }],
            dimOpacity: Number.NaN,
          },
        }),
      "INVALID_FRAME_STATE",
    );
    expectF10Error(
      () =>
        sess.renderTransition(1, 2, {
          kind: { type: "fade" },
          progress: Number.NaN,
        }),
      "INVALID_FRAME_STATE",
    );

    // 4. Removed `textFill` / `pinnedNodes` wire fields fail fast with INVALID_JSON.
    expectF10Error(
      () =>
        invokeRawSessionMethod(sess, "renderFrame", 1, {
          overrides: [{ target: { type: "node", id: "card1" }, textFill: { text: "removed" } }],
        }),
      "INVALID_JSON",
    );
    expectF10Error(
      () =>
        invokeRawSessionMethod(sess, "renderFrame", 1, {
          camera: { rect: { x: 0, y: 0, width: 320, height: 180 }, pinnedNodes: ["card1"] },
        }),
      "INVALID_JSON",
    );

    // 5. Disposed handles throw HANDLE_DISPOSED on video runtime functions too.
    sess.dispose();
    expectF10Error(() => sess.renderTransition(1, 2, t50), "HANDLE_DISPOSED");
    expectF10Error(() => sess.renderTransitionPng(1, 2, t50), "HANDLE_DISPOSED");
    compiled.dispose();
    expectF10Error(() => openRasterSession(compiled), "HANDLE_DISPOSED");
  });

  it("Scenario 15 (Increment 2 Scenario 3): exposes treemap and groupedTreemap layoutOrder via WASM targets() while preserving declaration order", () => {
    initSync(readWasmBytes());

    const chartTheme: ChartThemeSpec = {
      fontRole: "sans",
      series: ["#1D4ED8", "#0F766E", "#D97706"],
      actualColor: "#1D4ED8",
      forecastColor: "#93C5FD",
      positiveColor: "#166534",
      negativeColor: "#991B1B",
      mutedBarColor: "#9CA3AF",
      axisColor: "ink",
      gridColor: "border",
      labelColor: "ink",
      mutedLabelColor: "muted",
      forecastZoneFill: "surface",
      legendCardFill: "canvas",
      legendCardBorder: "border",
      calloutFill: "canvas",
      referenceLineColor: "#DC2626",
      markerHaloColor: "canvas",
      compactThresholds: { narrowWidth: 260, shortHeight: 150 },
      minPlotSize: { width: 80, height: 50 },
      typography: {
        regular: { tickSize: 8.5, axisLabelSize: 9, valueSize: 8.5, legendSize: 8.5 },
        compact: { tickSize: 7, axisLabelSize: 7.5, valueSize: 7, legendSize: 7 },
      },
    };
    const treemapTheme = theme({
      colors: {
        canvas: "#FFFFFF",
        ink: "#111827",
        muted: "#6B7280",
        surface: "#F9FAFB",
        border: "#CBD5E1",
      },
      fonts: {
        sans: ["Instrument Sans"],
        mono: ["JetBrains Mono"],
      },
      textStyles: {
        body: { fontRole: "sans", size: 9, weight: 400, leading: 12, color: "ink" },
      },
      tableStyles: {
        clean: {
          cellPadding: 3,
          textStyle: "body",
        },
      },
      chart: chartTheme,
    });

    const spec = document({
      defaultPageSize: { width: 612, height: 820 },
      themes: { light: treemapTheme },
      defaultTheme: "light",
      pages: [
        page(
          { id: "p1" },
          stack({ gap: 8 }, [
            box(
              { height: 140 },
              chart(
                treemap({
                  sort: "descending",
                  items: [
                    { label: "Small", value: 10 },
                    { label: "Big", value: 50 },
                    { label: "Mid", value: 30 },
                  ],
                }),
                { id: "tm-desc" },
              ),
            ),
            box(
              { height: 140 },
              chart(
                treemap({
                  sort: "none",
                  items: [
                    { label: "Small", value: 10 },
                    { label: "Big", value: 50 },
                    { label: "Mid", value: 30 },
                  ],
                }),
                { id: "tm-none" },
              ),
            ),
            box(
              { height: 160 },
              chart(
                groupedTreemap({
                  sort: "descending",
                  groups: [
                    { label: "Small", items: [{ label: "S0", value: 10 }] },
                    {
                      label: "Big",
                      items: [
                        { label: "B0", value: 20 },
                        { label: "B1", value: 60 },
                      ],
                    },
                  ],
                }),
                { id: "gtm-desc" },
              ),
            ),
            box(
              { height: 160 },
              chart(
                groupedTreemap({
                  sort: "none",
                  groups: [
                    { label: "Small", items: [{ label: "S0", value: 10 }] },
                    {
                      label: "Big",
                      items: [
                        { label: "B0", value: 20 },
                        { label: "B1", value: 60 },
                      ],
                    },
                  ],
                }),
                { id: "gtm-none" },
              ),
            ),
            box(
              { width: 30, height: 20 },
              chart(
                treemap({
                  sort: "descending",
                  items: [
                    { label: "Small", value: 10 },
                    { label: "Big", value: 50 },
                    { label: "Mid", value: 30 },
                  ],
                }),
                { id: "tm-small" },
              ),
            ),
          ]),
        ),
      ],
    });

    const compiled = compile(spec);
    try {
      expect(compiled.diagnostics().some((d) => d.code === "CHART_TOO_SMALL")).toBe(true);
      const docTargets = compiled.targets();
      const byId = new Map(docTargets.pages[0]?.nodes.map((n) => [n.id, n]));

      const tmDesc = byId.get("tm-desc")?.detail;
      expect(tmDesc?.type).toBe("chart");
      if (tmDesc?.type === "chart") {
        expect(tmDesc.targets.map((e) => e.target)).toEqual([
          { kind: "tile", itemIndex: 0 },
          { kind: "tile", itemIndex: 1 },
          { kind: "tile", itemIndex: 2 },
        ]);
        expect(tmDesc.targets.map((e) => e.layoutOrder)).toEqual([2, 0, 1]);
      }

      const tmNone = byId.get("tm-none")?.detail;
      expect(tmNone?.type).toBe("chart");
      if (tmNone?.type === "chart") {
        expect(tmNone.targets.map((e) => e.layoutOrder)).toEqual([0, 1, 2]);
      }

      const gtmDesc = byId.get("gtm-desc")?.detail;
      expect(gtmDesc?.type).toBe("chart");
      if (gtmDesc?.type === "chart") {
        expect(gtmDesc.targets.map((e) => e.target)).toEqual([
          { kind: "treemapGroup", groupIndex: 0 },
          { kind: "treemapGroup", groupIndex: 1 },
          { kind: "tile", groupIndex: 0, itemIndex: 0 },
          { kind: "tile", groupIndex: 1, itemIndex: 0 },
          { kind: "tile", groupIndex: 1, itemIndex: 1 },
        ]);
        expect(gtmDesc.targets.map((e) => e.layoutOrder)).toEqual([1, 0, 0, 1, 0]);
      }

      const gtmNone = byId.get("gtm-none")?.detail;
      expect(gtmNone?.type).toBe("chart");
      if (gtmNone?.type === "chart") {
        expect(gtmNone.targets.map((e) => e.layoutOrder)).toEqual([0, 1, 0, 0, 1]);
      }

      const tmSmall = byId.get("tm-small")?.detail;
      expect(tmSmall?.type).toBe("chart");
      if (tmSmall?.type === "chart") {
        expect(tmSmall.targets.map((e) => [e.hasShape, e.hasLabel, e.layoutOrder])).toEqual([
          [false, false, 2],
          [false, false, 0],
          [false, false, 1],
        ]);
      }
    } finally {
      compiled.dispose();
    }
  });

  it("compiles inline span({ id }), decodes PageTargets.spans, surfaces DUPLICATE_SPAN_ID, and renders FrameTarget.span through WASM", () => {
    initSync(readWasmBytes());

    const makeSpanDoc = (withIds: boolean) =>
      document({
        defaultPageSize: { width: 612, height: 792 },
        themes: { light: baseTheme() },
        defaultTheme: "light",
        pages: [
          page(
            { id: "p1", fill: "#FFFFFF" },
            box(
              { id: "col", padding: 32, width: 220 },
              text(
                "body",
                [
                  "Lead text before ",
                  withIds
                    ? span(
                        { id: "wrapped-metric" },
                        "a long inline span that wraps cleanly across two lines of prose",
                      )
                    : "a long inline span that wraps cleanly across two lines of prose",
                  " and trailing text.",
                ],
                { id: "lead-para" },
              ),
            ),
          ),
        ],
      });

    using tagged = compile(makeSpanDoc(true));
    using untagged = compile(makeSpanDoc(false));
    expect(tagged.hasErrors()).toBe(false);
    expect(Buffer.compare(tagged.emitPdf(), untagged.emitPdf())).toBe(0);

    const p1 = tagged.targets().pages[0];
    expect(p1?.spans).toHaveLength(1);
    const spanInfo = p1?.spans[0];
    expect(spanInfo?.id).toBe("wrapped-metric");
    expect(spanInfo?.ownerNodeId).toBe("lead-para");
    expect(spanInfo?.text).toContain("two lines of prose");
    expect(spanInfo?.rects.length).toBeGreaterThanOrEqual(2);

    // Duplicate span ID on same page throws F10Error with code DUPLICATE_SPAN_ID
    const dupDoc = document({
      defaultPageSize: { width: 400, height: 240 },
      themes: { light: baseTheme() },
      defaultTheme: "light",
      pages: [
        page(
          { id: "p1" },
          box(
            { padding: 16 },
            text("body", [span({ id: "dup-span" }, "first "), span({ id: "dup-span" }, "second")]),
          ),
        ),
      ],
    });
    expectF10Error(() => compile(dupDoc), "DUPLICATE_SPAN_ID", "pages[0].root.child.runs[1].id");

    // RasterSession supports FrameTarget::Span in emphasisBoxes & spotlight, rejects it in overrides,
    // and supports full-bleed widescreen zoom on portrait Letter pages.
    using sess = openRasterSession(tagged, { size: { type: "canvas", width: 640, height: 360 } });
    const rest = sess.renderFrame("p1");
    const wash = sess.renderFrame("p1", {
      emphasisBoxes: [
        {
          region: { type: "target", target: { type: "span", id: "wrapped-metric" } },
          style: "wash",
          fillColor: "#F5C54259",
          fillBlend: "auto",
          padding: 1.5,
          radius: 2,
          progress: 1,
        },
      ],
    });
    expect(Buffer.compare(wash.data, rest.data)).not.toBe(0);

    const spot = sess.renderFrame("p1", {
      spotlight: {
        cutouts: [
          {
            region: { type: "target", target: { type: "span", id: "wrapped-metric" } },
            padding: 1.5,
            radius: 2,
            weight: 1,
          },
        ],
        dimOpacity: 0.25,
        opacity: 1,
      },
    });
    expect(Buffer.compare(spot.data, rest.data)).not.toBe(0);

    expectF10Error(
      () =>
        sess.renderFrame("p1", {
          overrides: [{ target: { type: "span", id: "wrapped-metric" }, opacity: 0.5 }],
        }),
      "INVALID_FRAME_STATE",
    );
  });

  it("validates non-finite emit options and page selectors with path attribution while preserving INVALID_JSON, INVALID_RASTER_OPTIONS, and INVALID_FRAME_STATE contracts", () => {
    const spec = document({
      defaultPageSize: { width: 320, height: 180 },
      themes: { light: baseTheme() },
      defaultTheme: "light",
      pages: [
        page({ id: "p1" }, text("body", "Page 1")),
        page({ id: "p2" }, text("body", "Page 2")),
      ],
    });
    using doc = compile(spec);
    using session = openRasterSession(doc, { size: { type: "scale", scale: 1 } });

    const invokeRawToMarkdown = (rawOptions: unknown): unknown => {
      const method: unknown = Reflect.get(doc, "toMarkdown");
      if (typeof method !== "function") {
        throw new Error("expected toMarkdown method");
      }
      return Reflect.apply(method, doc, ["layout", rawOptions]);
    };
    const invokeRawEmitDebugPdf = (rawOptions: unknown): unknown => {
      const method: unknown = Reflect.get(doc, "emitDebugPdf");
      if (typeof method !== "function") {
        throw new Error("expected emitDebugPdf method");
      }
      return Reflect.apply(method, doc, [rawOptions]);
    };
    const invokeRawTransition = (
      methodName: "renderTransition" | "renderTransitionPng",
      fromPage: unknown,
      toPage: unknown,
      transition: unknown,
    ): unknown => {
      const method: unknown = Reflect.get(session, methodName);
      if (typeof method !== "function") {
        throw new Error(`expected ${methodName} method`);
      }
      return Reflect.apply(method, session, [fromPage, toPage, transition]);
    };

    // Nested non-finite emit options report full AST path across all CompiledDocument option entrypoints.
    expectF10Error(() => invokeRawToMarkdown({ pages: [Number.NaN] }), "INVALID_VALUE", "pages[0]");
    expectF10Error(
      () => invokeRawEmitDebugPdf({ pages: [1, Number.NEGATIVE_INFINITY] }),
      "INVALID_VALUE",
      "pages[1]",
    );
    expectF10Error(
      () => invokeRawEmitPptx(doc, { fontMap: { "A B": Number.NaN } }),
      "INVALID_VALUE",
      'fontMap["A B"]',
    );
    expectF10Error(
      () => invokeRawEmitPptx(doc, { "": Number.POSITIVE_INFINITY }),
      "INVALID_VALUE",
      '[""]',
    );
    expectF10Error(
      () =>
        invokeRawEmitPng(doc, 1, {
          size: { type: "canvas", width: Number.POSITIVE_INFINITY, height: 100 },
        }),
      "INVALID_VALUE",
      "size.width",
    );

    // Boxed Number instances (same-realm, cross-realm, prototype-mutated, and overridden coercion hooks)
    // coerce via ToNumber once, fail with INVALID_VALUE and full path when non-finite, and never re-invoke ToNumber.
    const sameRealmBoxed = makeBoxedNumber(Number.NaN);
    const crossRealmBoxed: unknown = runInNewContext("new Number(Infinity)");
    const protoMutatedBoxed = makeBoxedNumber(Number.NEGATIVE_INFINITY);
    Object.setPrototypeOf(protoMutatedBoxed, Object.prototype);

    for (const boxed of [sameRealmBoxed, crossRealmBoxed, protoMutatedBoxed]) {
      expectF10Error(
        () => invokeRawEmitPng(doc, 1, { size: { type: "scale", scale: boxed } }),
        "INVALID_VALUE",
        "size.scale",
      );
      expectF10Error(() => invokeRawEmitPng(doc, boxed), "INVALID_VALUE");
    }

    const nanValueOfBoxed = makeBoxedNumber(1);
    Reflect.defineProperty(nanValueOfBoxed, "valueOf", {
      value: () => Number.NaN,
      configurable: true,
      writable: true,
    });
    expectF10Error(
      () => invokeRawEmitPng(doc, 1, { size: { type: "scale", scale: nanValueOfBoxed } }),
      "INVALID_VALUE",
      "size.scale",
    );
    expectF10Error(
      () =>
        invokeRawSessionMethod(session, "renderFrame", 1, {
          camera: { rect: { x: 0, y: 0, width: nanValueOfBoxed, height: 100 } },
        }),
      "INVALID_FRAME_STATE",
    );

    const infToPrimitiveBoxed = makeBoxedNumber(1);
    Reflect.defineProperty(infToPrimitiveBoxed, Symbol.toPrimitive, {
      value: () => Number.POSITIVE_INFINITY,
      configurable: true,
      writable: true,
    });
    expectF10Error(
      () => invokeRawEmitPng(doc, 1, { size: { type: "scale", scale: infToPrimitiveBoxed } }),
      "INVALID_VALUE",
      "size.scale",
    );

    const protoMutatedFiniteBoxed = makeBoxedNumber(2);
    Object.setPrototypeOf(protoMutatedFiniteBoxed, Object.prototype);
    expectF10Error(
      () => invokeRawEmitPng(doc, 1, { size: { type: "scale", scale: protoMutatedFiniteBoxed } }),
      "INVALID_VALUE",
      "size.scale",
    );

    let valueOfCalls = 0;
    const finiteValueOfBoxed = makeBoxedNumber(Number.NaN);
    Reflect.defineProperty(finiteValueOfBoxed, "valueOf", {
      value: (): number => {
        valueOfCalls += 1;
        return 1;
      },
      configurable: true,
      writable: true,
    });
    const pngFromFiniteBoxed = invokeRawEmitPng(doc, 1, {
      size: { type: "scale", scale: finiteValueOfBoxed },
    });
    expect(pngFromFiniteBoxed).toBeInstanceOf(Uint8Array);
    if (pngFromFiniteBoxed instanceof Uint8Array) {
      expect(pngFromFiniteBoxed.byteLength).toBeGreaterThan(0);
    }
    expect(valueOfCalls).toBe(1);

    const pollutedTagBoxed = makeBoxedNumber(Number.NaN);
    Object.setPrototypeOf(pollutedTagBoxed, Object.prototype);
    const objProtoForTag: object = Object.prototype;
    Reflect.defineProperty(objProtoForTag, Symbol.toStringTag, {
      value: "Object",
      configurable: true,
      writable: true,
    });
    try {
      expectF10Error(
        () => invokeRawEmitPng(doc, 1, { size: { type: "scale", scale: pollutedTagBoxed } }),
        "INVALID_VALUE",
        "size.scale",
      );
    } finally {
      Reflect.deleteProperty(objProtoForTag, Symbol.toStringTag);
    }

    const crossRealmPollutedTagBoxed: unknown = runInNewContext(
      'Object.prototype[Symbol.toStringTag] = "Object"; const n = new Number(NaN); Object.setPrototypeOf(n, Object.prototype); n',
    );
    expectF10Error(
      () =>
        invokeRawEmitPng(doc, 1, { size: { type: "scale", scale: crossRealmPollutedTagBoxed } }),
      "INVALID_VALUE",
      "size.scale",
    );

    const throwingValueOfBoxed = makeBoxedNumber(1);
    Reflect.defineProperty(throwingValueOfBoxed, "valueOf", {
      value: (): never => {
        throw new Error("valueOf exploded");
      },
      configurable: true,
      writable: true,
    });
    expectF10Error(
      () => invokeRawEmitPng(doc, 1, { size: { type: "scale", scale: throwingValueOfBoxed } }),
      "INVALID_JSON",
      undefined,
      { expectCause: true },
    );

    const nullProtoBoxed = makeBoxedNumber(2);
    Object.setPrototypeOf(nullProtoBoxed, null);
    expectF10Error(
      () => invokeRawEmitPng(doc, 1, { size: { type: "scale", scale: nullProtoBoxed } }),
      "INVALID_JSON",
      undefined,
      { expectCause: true },
    );

    // Spoofed [Symbol.toStringTag]: "Number" plain object does not false-positive as non-finite.
    const spoofedPlain: {
      readonly [Symbol.toStringTag]: string;
      readonly fontMap: Readonly<Record<string, string>>;
    } = {
      [Symbol.toStringTag]: "Number",
      fontMap: {},
    };
    expect(doc.emitPptx(spoofedPlain).byteLength).toBeGreaterThan(0);

    // Nested objects and root primitives returned by toJSON() preserve exact path attribution.
    expectF10Error(
      () =>
        invokeRawEmitPng(doc, 1, {
          size: { toJSON: () => ({ type: "scale", scale: Number.NaN }) },
        }),
      "INVALID_VALUE",
      "size.scale",
    );
    expectF10Error(() => invokeRawEmitPng(doc, { toJSON: () => Number.NaN }), "INVALID_VALUE");

    // RasterSession transition page selectors reject non-finite numbers with INVALID_VALUE (no own astPath).
    const fadeTransition: TransitionSpec = { kind: { type: "fade" }, progress: 0.5 };
    for (const bad of [Number.NaN, Number.POSITIVE_INFINITY, Number.NEGATIVE_INFINITY]) {
      expectF10Error(
        () => invokeRawTransition("renderTransition", bad, 2, fadeTransition),
        "INVALID_VALUE",
      );
      expectF10Error(
        () => invokeRawTransition("renderTransition", 1, bad, fadeTransition),
        "INVALID_VALUE",
      );
      expectF10Error(
        () => invokeRawTransition("renderTransitionPng", bad, 2, fadeTransition),
        "INVALID_VALUE",
      );
      expectF10Error(
        () => invokeRawTransition("renderTransitionPng", 1, bad, fadeTransition),
        "INVALID_VALUE",
      );
    }

    // Getters evaluate strictly once; throwing getters, BigInt, circular options, and [1, undefined] keep INVALID_JSON.
    let reads = 0;
    const singleReadOpts: Record<string, unknown> = {};
    Object.defineProperty(singleReadOpts, "size", {
      enumerable: true,
      get(): { readonly type: "scale"; readonly scale: number } {
        reads += 1;
        return { type: "scale", scale: 1 };
      },
    });
    expect(doc.emitPng(1, singleReadOpts).byteLength).toBeGreaterThan(0);
    expect(reads).toBe(1);

    const throwingGetter: Record<string, unknown> = {};
    Object.defineProperty(throwingGetter, "size", {
      enumerable: true,
      get(): never {
        throw new Error("getter exploded");
      },
    });
    expectF10Error(() => invokeRawEmitPng(doc, 1, throwingGetter), "INVALID_JSON", undefined, {
      expectCause: true,
    });
    expectF10Error(
      () => invokeRawEmitPptx(doc, { fontMap: { sans: 1n } }),
      "INVALID_JSON",
      undefined,
      { expectCause: true },
    );
    expectF10Error(() => invokeRawToMarkdown({ pages: [1, undefined] }), "INVALID_JSON");

    // Finite f64 values like 1e40 pass TS serialization to Rust INVALID_RASTER_OPTIONS validation.
    expectF10Error(
      () => doc.emitPng(1, { size: { type: "scale", scale: 1e40 } }),
      "INVALID_RASTER_OPTIONS",
    );

    // FrameState and TransitionSpec non-finite values (including boxed Number & toJSON) keep INVALID_FRAME_STATE without own astPath.
    expectF10Error(
      () =>
        invokeRawSessionMethod(session, "renderFrame", 1, {
          camera: { toJSON: () => ({ rect: { x: 0, y: 0, width: Number.NaN, height: 100 } }) },
        }),
      "INVALID_FRAME_STATE",
    );
    expectF10Error(
      () =>
        invokeRawTransition("renderTransition", 1, 2, {
          kind: { type: "fade" },
          progress: sameRealmBoxed,
        }),
      "INVALID_FRAME_STATE",
    );
  });

  it("decodes frozen DocumentSummary payloads with -0 normalization and prototype isolation, rejecting malformed sizes and pageCount mismatches with INVALID_JSON", () => {
    const validRaw =
      '{"title":"Quarterly Report","pageCount":1,"nodeCount":-0,"errorCount":-0,"warningCount":-0,"canEmitPdf":true,"diagnosticsByCode":{"CONNECTOR_COLLISION":-0},"pages":[{"page":1,"pageId":"cover","pageNumber":"1","bookmark":"Cover","theme":"light","size":{"width":612,"height":792},"nodeCount":-0,"errorCount":-0,"warningCount":-0}]}';

    const parsedValidRaw: unknown = JSON.parse(validRaw);
    expect(typeof parsedValidRaw === "object" && parsedValidRaw !== null).toBe(true);
    if (typeof parsedValidRaw === "object" && parsedValidRaw !== null) {
      expect(Object.is(Reflect.get(parsedValidRaw, "nodeCount"), -0)).toBe(true);
      expect(Object.is(Reflect.get(parsedValidRaw, "errorCount"), -0)).toBe(true);
      expect(Object.is(Reflect.get(parsedValidRaw, "warningCount"), -0)).toBe(true);
      const rawDiagMap: unknown = Reflect.get(parsedValidRaw, "diagnosticsByCode");
      expect(typeof rawDiagMap === "object" && rawDiagMap !== null).toBe(true);
      if (typeof rawDiagMap === "object" && rawDiagMap !== null) {
        expect(Object.is(Reflect.get(rawDiagMap, "CONNECTOR_COLLISION"), -0)).toBe(true);
      }
      const rawPages: unknown = Reflect.get(parsedValidRaw, "pages");
      expect(Array.isArray(rawPages)).toBe(true);
      if (Array.isArray(rawPages)) {
        const rawPage0: unknown = rawPages[0];
        expect(typeof rawPage0 === "object" && rawPage0 !== null).toBe(true);
        if (typeof rawPage0 === "object" && rawPage0 !== null) {
          expect(Object.is(Reflect.get(rawPage0, "nodeCount"), -0)).toBe(true);
          expect(Object.is(Reflect.get(rawPage0, "errorCount"), -0)).toBe(true);
          expect(Object.is(Reflect.get(rawPage0, "warningCount"), -0)).toBe(true);
        }
      }
    }

    const decoded = decodeDocumentSummary(validRaw);
    expect(decoded.title).toBe("Quarterly Report");
    expect(decoded.pageCount).toBe(1);
    expect(Object.is(decoded.nodeCount, 0)).toBe(true);
    expect(Object.is(decoded.errorCount, 0)).toBe(true);
    expect(Object.is(decoded.warningCount, 0)).toBe(true);
    expect(Object.is(decoded.diagnosticsByCode.CONNECTOR_COLLISION, 0)).toBe(true);
    expect(decoded.canEmitPdf).toBe(true);
    expect(decoded.pages).toHaveLength(1);
    const p0 = decoded.pages[0];
    expect(p0?.page).toBe(1);
    expect(p0?.pageId).toBe("cover");
    expect(p0?.bookmark).toBe("Cover");
    expect(p0?.size).toEqual({ width: 612, height: 792 });
    expect(Object.is(p0?.nodeCount, 0)).toBe(true);
    expect(Object.is(p0?.errorCount, 0)).toBe(true);
    expect(Object.is(p0?.warningCount, 0)).toBe(true);
    expect(Object.isFrozen(decoded)).toBe(true);
    expect(Object.isFrozen(decoded.diagnosticsByCode)).toBe(true);
    expect(Object.isFrozen(decoded.pages)).toBe(true);
    expect(Object.isFrozen(p0)).toBe(true);
    expect(Object.isFrozen(p0?.size)).toBe(true);

    // Zero-page summary with -0 pageCount normalizes cleanly to +0.
    const emptySummaryRaw =
      '{"pageCount":-0,"nodeCount":-0,"errorCount":-0,"warningCount":-0,"canEmitPdf":true,"diagnosticsByCode":{},"pages":[]}';
    const parsedEmptyRaw: unknown = JSON.parse(emptySummaryRaw);
    expect(typeof parsedEmptyRaw === "object" && parsedEmptyRaw !== null).toBe(true);
    if (typeof parsedEmptyRaw === "object" && parsedEmptyRaw !== null) {
      expect(Object.is(Reflect.get(parsedEmptyRaw, "pageCount"), -0)).toBe(true);
    }
    const emptySummary = decodeDocumentSummary(emptySummaryRaw);
    expect(Object.is(emptySummary.pageCount, 0)).toBe(true);
    expect(Object.hasOwn(emptySummary, "title")).toBe(false);

    // Inherited Object.prototype properties are ignored for optional and required summary fields.
    const objProto: object = Object.prototype;
    const pollutedKeys = ["title", "pageId", "bookmark", "width", "height"] as const;
    for (const key of pollutedKeys) {
      Reflect.defineProperty(objProto, key, {
        value: key === "width" || key === "height" ? 500 : "polluted",
        configurable: true,
        writable: true,
      });
    }
    try {
      const cleanMinimal = decodeDocumentSummary(
        JSON.stringify({
          pageCount: 1,
          nodeCount: 1,
          errorCount: 0,
          warningCount: 0,
          canEmitPdf: true,
          diagnosticsByCode: {},
          pages: [
            {
              page: 1,
              pageNumber: "1",
              theme: "light",
              size: { width: 100, height: 100 },
              nodeCount: 1,
              errorCount: 0,
              warningCount: 0,
            },
          ],
        }),
      );
      expect(Object.hasOwn(cleanMinimal, "title")).toBe(false);
      expect(Object.hasOwn(cleanMinimal.pages[0] ?? {}, "pageId")).toBe(false);
      expect(Object.hasOwn(cleanMinimal.pages[0] ?? {}, "bookmark")).toBe(false);

      // Missing own size.width must still fail even when Object.prototype.width is polluted.
      expectF10Error(
        () =>
          decodeDocumentSummary(
            JSON.stringify({
              pageCount: 1,
              nodeCount: 1,
              errorCount: 0,
              warningCount: 0,
              canEmitPdf: true,
              diagnosticsByCode: {},
              pages: [
                {
                  page: 1,
                  pageNumber: "1",
                  theme: "light",
                  size: { height: 100 },
                  nodeCount: 1,
                  errorCount: 0,
                  warningCount: 0,
                },
              ],
            }),
          ),
        "INVALID_JSON",
      );
    } finally {
      for (const key of pollutedKeys) {
        Reflect.deleteProperty(objProto, key);
      }
    }

    const baseSummary = {
      pageCount: 1,
      nodeCount: 2,
      errorCount: 0,
      warningCount: 0,
      canEmitPdf: true,
      diagnosticsByCode: {},
      pages: [
        {
          page: 1,
          pageNumber: "1",
          theme: "light",
          size: { width: 612, height: 792 },
          nodeCount: 2,
          errorCount: 0,
          warningCount: 0,
        },
      ],
    };

    const malformedPayloads: readonly string[] = [
      "{not json",
      "null",
      "[]",
      "42",
      '"summary"',
      JSON.stringify({ ...baseSummary, title: 123 }),
      JSON.stringify({ ...baseSummary, pageCount: -1 }),
      JSON.stringify({ ...baseSummary, pageCount: 1.5 }),
      JSON.stringify({ ...baseSummary, pageCount: "1" }),
      JSON.stringify({ ...baseSummary, pageCount: 2 }),
      JSON.stringify({ ...baseSummary, pageCount: 0 }),
      JSON.stringify({ ...baseSummary, nodeCount: -1 }),
      JSON.stringify({ ...baseSummary, errorCount: 0.5 }),
      JSON.stringify({ ...baseSummary, warningCount: -2 }),
      JSON.stringify({ ...baseSummary, canEmitPdf: "yes" }),
      JSON.stringify({ ...baseSummary, diagnosticsByCode: [] }),
      JSON.stringify({ ...baseSummary, diagnosticsByCode: { NOT_A_CODE: 1 } }),
      JSON.stringify({ ...baseSummary, diagnosticsByCode: { OVERFLOW: -1 } }),
      JSON.stringify({ ...baseSummary, diagnosticsByCode: { OVERFLOW: 1.5 } }),
      '{"pageCount":0,"nodeCount":0,"errorCount":0,"warningCount":0,"canEmitPdf":true,"diagnosticsByCode":{"__proto__":1},"pages":[]}',
      JSON.stringify({ ...baseSummary, pages: {} }),
      JSON.stringify({ ...baseSummary, pages: [null] }),
      JSON.stringify({ ...baseSummary, pages: [{ ...baseSummary.pages[0], page: 0 }] }),
      JSON.stringify({ ...baseSummary, pages: [{ ...baseSummary.pages[0], page: 1.5 }] }),
      JSON.stringify({ ...baseSummary, pages: [{ ...baseSummary.pages[0], page: 0x1_0000_0000 }] }),
      JSON.stringify({ ...baseSummary, pages: [{ ...baseSummary.pages[0], pageId: 12 }] }),
      JSON.stringify({ ...baseSummary, pages: [{ ...baseSummary.pages[0], pageNumber: 1 }] }),
      JSON.stringify({ ...baseSummary, pages: [{ ...baseSummary.pages[0], bookmark: false }] }),
      JSON.stringify({ ...baseSummary, pages: [{ ...baseSummary.pages[0], theme: null }] }),
      JSON.stringify({ ...baseSummary, pages: [{ ...baseSummary.pages[0], size: null }] }),
      JSON.stringify({
        ...baseSummary,
        pages: [{ ...baseSummary.pages[0], size: { width: 0, height: 100 } }],
      }),
      '{"pageCount":1,"nodeCount":2,"errorCount":0,"warningCount":0,"canEmitPdf":true,"diagnosticsByCode":{},"pages":[{"page":1,"pageNumber":"1","theme":"light","size":{"width":-0,"height":100},"nodeCount":2,"errorCount":0,"warningCount":0}]}',
      JSON.stringify({
        ...baseSummary,
        pages: [{ ...baseSummary.pages[0], size: { width: -10, height: 100 } }],
      }),
      JSON.stringify({
        ...baseSummary,
        pages: [{ ...baseSummary.pages[0], size: { width: 100, height: 0 } }],
      }),
      '{"pageCount":1,"nodeCount":2,"errorCount":0,"warningCount":0,"canEmitPdf":true,"diagnosticsByCode":{},"pages":[{"page":1,"pageNumber":"1","theme":"light","size":{"width":100,"height":-0},"nodeCount":2,"errorCount":0,"warningCount":0}]}',
      JSON.stringify({
        ...baseSummary,
        pages: [{ ...baseSummary.pages[0], size: { width: 100, height: -5 } }],
      }),
      JSON.stringify({
        ...baseSummary,
        pages: [{ ...baseSummary.pages[0], size: { width: "100", height: 100 } }],
      }),
      JSON.stringify({ ...baseSummary, pages: [{ ...baseSummary.pages[0], nodeCount: -1 }] }),
      JSON.stringify({ ...baseSummary, pages: [{ ...baseSummary.pages[0], errorCount: 1.5 }] }),
      JSON.stringify({ ...baseSummary, pages: [{ ...baseSummary.pages[0], warningCount: "0" }] }),
    ];

    for (const payload of malformedPayloads) {
      expectF10Error(() => decodeDocumentSummary(payload), "INVALID_JSON");
    }
  });
});
