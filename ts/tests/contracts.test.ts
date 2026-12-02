import { describe, expect, it } from "vitest";

import type {
  DebugPdfOptions,
  DocumentSummary,
  FontFaceInfo,
  MarkdownOptions,
  PageSummary,
} from "../src/audit.js";
import { assetBytes, assetFile, builtDocument, isBuiltDocument } from "../src/built.js";
import type { DocumentInput } from "../src/built.js";
import { CORE_DIAGNOSTIC_CODES, isCoreDiagnosticCode } from "../src/diagnostics.js";
import type { Diagnostic, DiagnosticCode } from "../src/diagnostics.js";
import { ERROR_CODES, F10Error, isErrorCode, isF10Error } from "../src/errors.js";
import type { DocumentSpec } from "../src/spec.js";

function minimalSpec(): DocumentSpec {
  return {
    defaultPageSize: { width: 960, height: 540 },
    themes: {
      light: {
        colors: { ink: "#111827" },
        fonts: { sans: ["Instrument Sans"] },
        textStyles: {
          body: {
            fontRole: "sans",
            size: 10,
            weight: 400,
            leading: 14,
            color: "ink",
          },
        },
        tableStyles: {},
      },
    },
    defaultTheme: "light",
    pages: [{ type: "page" }],
  };
}

describe("errors contract", () => {
  it("enumerates all 32 f10-core ErrorCode variants in exact order", () => {
    expect(ERROR_CODES).toHaveLength(32);
    expect(new Set(ERROR_CODES).size).toBe(32);
    expect(ERROR_CODES).toEqual([
      "INVALID_GEOMETRY",
      "EMPTY_FONT_DATA",
      "INVALID_FONT",
      "UNSUPPORTED_VARIABLE_FONT",
      "FONT_REGISTRY_CAPACITY_EXCEEDED",
      "INVALID_JSON",
      "EMPTY_DOCUMENT",
      "DUPLICATE_PAGE_ID",
      "CONTROL_CHARACTER",
      "INVALID_IDENTIFIER",
      "INVALID_COLOR",
      "INVALID_VALUE",
      "UNKNOWN_THEME",
      "UNKNOWN_COLOR_TOKEN",
      "UNKNOWN_FONT_ROLE",
      "UNKNOWN_FONT_FAMILY",
      "UNKNOWN_TEXT_STYLE",
      "UNKNOWN_TABLE_STYLE",
      "UNKNOWN_PAGE_REF",
      "UNKNOWN_IMAGE_ASSET",
      "INVALID_IMAGE_ASSET",
      "INVALID_BOX_SIZING",
      "INVALID_BOX_STROKE",
      "INVALID_GRID",
      "INVALID_TABLE",
      "TABLE_FILL_CONFLICT",
      "NESTED_INLINE",
      "INVALID_LINK_URL",
      "NODE_CAPACITY_EXCEEDED",
      "EMIT_BLOCKED",
      "PDF_EMIT_FAILED",
      "INVALID_PAGE_SELECTOR",
    ]);

    for (const code of ERROR_CODES) {
      expect(isErrorCode(code)).toBe(true);
    }
    expect(isErrorCode("UNKNOWN_CUSTOM_CODE")).toBe(false);
    expect(isErrorCode(42)).toBe(false);
  });

  it("sets F10Error astPath as own property iff options.astPath is defined", () => {
    const withoutPath = new F10Error("EMIT_BLOCKED", "blocked");
    expect(withoutPath).toBeInstanceOf(Error);
    expect(withoutPath).toBeInstanceOf(F10Error);
    expect(isF10Error(withoutPath)).toBe(true);
    expect(isF10Error(new Error("plain"))).toBe(false);
    expect(withoutPath.name).toBe("F10Error");
    expect(withoutPath.code).toBe("EMIT_BLOCKED");
    expect(withoutPath.message).toBe("blocked");
    expect(withoutPath.astPath).toBeUndefined();
    expect(Object.hasOwn(withoutPath, "astPath")).toBe(false);
    expect(Object.hasOwn(withoutPath, "cause")).toBe(false);

    const cause = new Error("root cause");
    const withPath = new F10Error("INVALID_VALUE", "bad width", {
      astPath: "pages[0].root.width",
      cause,
    });
    expect(withPath.code).toBe("INVALID_VALUE");
    expect(withPath.astPath).toBe("pages[0].root.width");
    expect(Object.hasOwn(withPath, "astPath")).toBe(true);
    expect(withPath.cause).toBe(cause);
  });
});

describe("diagnostics & audit wire contracts", () => {
  it("enumerates all 7 core diagnostic codes and permits custom preset codes", () => {
    expect(CORE_DIAGNOSTIC_CODES).toEqual([
      "OVERFLOW",
      "UNBOUNDED_SIZE",
      "GRID_COLLISION",
      "GRID_OUT_OF_BOUNDS",
      "MISSING_GLYPH",
      "CHART_TOO_SMALL",
      "CHART_LABEL_COLLISION",
    ]);

    for (const code of CORE_DIAGNOSTIC_CODES) {
      expect(isCoreDiagnosticCode(code)).toBe(true);
    }
    expect(isCoreDiagnosticCode("FOOTNOTE_PARITY")).toBe(false);

    const coreDiag: Diagnostic = {
      code: "OVERFLOW",
      severity: "error",
      page: 1,
      pageId: "cover",
      nodeId: 3,
      astPath: "pages[0].root",
      label: "body",
      message: "overflow by 12pt",
    };
    const customCode: DiagnosticCode = "FOOTNOTE_PARITY";
    const presetDiag: Diagnostic = {
      code: customCode,
      severity: "warning",
      page: 2,
      message: "missing source (1)",
    };

    expect(coreDiag.code).toBe("OVERFLOW");
    expect(presetDiag.code).toBe("FOOTNOTE_PARITY");
  });

  it("models audit wire types 1:1 with f10-core and f10-wasm", () => {
    const face: FontFaceInfo = {
      id: 0,
      blobId: 0,
      faceIndex: 0,
      family: "Instrument Sans",
      weight: 400,
      slant: "normal",
    };
    const mdOpts: MarkdownOptions = { pages: [1, "summary"], wrappers: "collapsed" };
    const debugOpts: DebugPdfOptions = { pages: [1], wrappers: "expanded" };
    const pageSummary: PageSummary = {
      page: 1,
      pageId: "p1",
      pageNumber: "1",
      bookmark: "Cover",
      theme: "light",
      size: { width: 960, height: 540 },
      nodeCount: 4,
      errorCount: 0,
      warningCount: 0,
    };
    const docSummary: DocumentSummary = {
      title: "Deck",
      pageCount: 1,
      nodeCount: 4,
      errorCount: 0,
      warningCount: 0,
      canEmitPdf: true,
      diagnosticsByCode: {},
      pages: [pageSummary],
    };

    expect(face.family).toBe("Instrument Sans");
    expect(mdOpts.wrappers).toBe("collapsed");
    expect(debugOpts.wrappers).toBe("expanded");
    expect(docSummary.canEmitPdf).toBe(true);
  });
});

describe("BuiltDocument & AssetSource contract", () => {
  it("constructs BuiltDocument, validates AssetSource, and distinguishes DocumentInput", () => {
    const spec = minimalSpec();
    const rawBytes = new Uint8Array([1, 2]);
    const built = builtDocument({
      spec,
      assets: {
        hero: assetBytes(rawBytes),
        logo: assetFile("./logo.svg"),
      },
      diagnostics: [
        {
          code: "FOOTNOTE_PARITY",
          severity: "error",
          page: 1,
          message: "missing source (1)",
        },
      ],
    });

    const specInput: DocumentInput = spec;
    const builtInput: DocumentInput = built;
    expect(isBuiltDocument(builtInput)).toBe(true);
    expect(isBuiltDocument(specInput)).toBe(false);
    expect(Reflect.apply(isBuiltDocument, undefined, [[]])).toBe(false);
    expect(Reflect.apply(isBuiltDocument, undefined, [{ spec: [] }])).toBe(false);

    expect(built.spec).toBe(spec);
    expect(built.assets?.hero).toEqual({ type: "bytes", bytes: rawBytes });
    expect(built.assets?.logo).toEqual({ type: "file", path: "./logo.svg" });
    expect(built.diagnostics).toHaveLength(1);

    const minimalBuilt = builtDocument({ spec });
    expect(Object.hasOwn(minimalBuilt, "assets")).toBe(false);
    expect(Object.hasOwn(minimalBuilt, "diagnostics")).toBe(false);

    // Preserve own __proto__ asset key without mutating assets prototype.
    const protoAssets: Record<string, ReturnType<typeof assetFile>> = {};
    Object.defineProperty(protoAssets, "__proto__", {
      value: assetFile("./proto.svg"),
      enumerable: true,
      writable: true,
      configurable: true,
    });
    const builtWithProtoAsset = builtDocument({ spec, assets: protoAssets });
    expect(builtWithProtoAsset.assets).toBeDefined();
    if (builtWithProtoAsset.assets !== undefined) {
      expect(Object.getPrototypeOf(builtWithProtoAsset.assets)).toBe(Object.prototype);
      expect(Object.hasOwn(builtWithProtoAsset.assets, "__proto__")).toBe(true);
      expect(JSON.stringify(builtWithProtoAsset.assets)).toBe(
        '{"__proto__":{"type":"file","path":"./proto.svg"}}',
      );
    }
  });

  it("accepts valid Uint8Array views (empty, Buffer, subarray, in-bounds RAB) and rejects non-Uint8Array, detached, and OOB RAB views", () => {
    const buf = Buffer.from([10, 20]);
    expect(assetBytes(buf)).toEqual({ type: "bytes", bytes: buf });

    const empty = new Uint8Array(0);
    expect(assetBytes(empty)).toEqual({ type: "bytes", bytes: empty });

    const sub = new Uint8Array([1, 2, 3, 4]).subarray(1, 3);
    expect(assetBytes(sub)).toEqual({ type: "bytes", bytes: sub });

    const rabInBounds = new ArrayBuffer(16, { maxByteLength: 32 });
    const inBoundsView = new Uint8Array(rabInBounds, 4, 4);
    rabInBounds.resize(12);
    expect(assetBytes(inBoundsView)).toEqual({ type: "bytes", bytes: inBoundsView });

    const detachedBuf = new ArrayBuffer(8);
    const detachedView = new Uint8Array(detachedBuf);
    detachedBuf.transfer();

    const detachedZeroBuf = new ArrayBuffer(8);
    const detachedZeroView = new Uint8Array(detachedZeroBuf, 0, 0);
    detachedZeroBuf.transfer();

    const rabFixedOob = new ArrayBuffer(16, { maxByteLength: 32 });
    const rabFixedView = new Uint8Array(rabFixedOob, 8, 4);
    rabFixedOob.resize(10);

    const rabTrackingOob = new ArrayBuffer(16, { maxByteLength: 32 });
    const rabTrackingView = new Uint8Array(rabTrackingOob, 8);
    rabTrackingOob.resize(4);

    const invalidInputs: readonly unknown[] = [
      null,
      undefined,
      [1, 2, 3],
      "bytes",
      new Int8Array([1, 2]),
      new ArrayBuffer(4),
      { [Symbol.toStringTag]: "Uint8Array", length: 2 },
      detachedView,
      detachedZeroView,
      rabFixedView,
      rabTrackingView,
    ];
    for (const invalid of invalidInputs) {
      let caught: unknown;
      try {
        Reflect.apply(assetBytes, undefined, [invalid]);
      } catch (err) {
        caught = err;
      }
      expect(caught).toBeInstanceOf(F10Error);
      if (isF10Error(caught)) {
        expect(caught.code).toBe("INVALID_VALUE");
        expect(Object.hasOwn(caught, "astPath")).toBe(false);
      }
    }
  });

  it("rejects empty or whitespace-only paths in assetFile", () => {
    for (const badPath of ["", "   ", "\t\n"]) {
      let caught: unknown;
      try {
        assetFile(badPath);
      } catch (err) {
        caught = err;
      }
      expect(caught).toBeInstanceOf(F10Error);
      if (isF10Error(caught)) {
        expect(caught.code).toBe("INVALID_VALUE");
      }
    }
  });
});
