import {
  copyFileSync,
  existsSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, relative, resolve } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

import { afterAll, beforeAll, describe, expect, it, vi } from "vitest";

import {
  F10Error,
  FontSet,
  ImageAssets,
  assetBytes,
  assetFile,
  autoTrack,
  box,
  builtDocument,
  dashedBorder,
  document,
  doubleBorder,
  extendTheme,
  flex,
  fontDir,
  fr,
  grid,
  gridItem,
  hRule,
  image,
  isF10Error,
  isInitialized,
  layer,
  layerItem,
  linearGradient,
  link,
  list,
  listItem,
  numberMarker,
  page,
  pageNumber,
  pageRef,
  pageSize,
  row,
  solidBorder,
  spring,
  stack,
  strong,
  table,
  tableCell,
  tableColumn,
  tableHeaderRow,
  tableRow,
  text,
  theme,
  totalPages,
} from "../src/index.js";
import type { DocumentSpec, ErrorCode, ThemeSpec } from "../src/index.js";
import {
  compile,
  hydrateAssetManifest,
  initNode,
  loadFontFile,
  loadFonts,
  loadImageFile,
  saveDebugPdf,
  savePdf,
  savePng,
  savePptx,
  withFallbackFonts,
} from "../src/node/index.js";
import type { SaveDebugPdfOptions, SavePngOptions, SavePptxOptions } from "../src/node/index.js";
import { resolveOutputPath } from "../src/node/output.js";
import { openRasterSession } from "../src/video/runtime.js";
import { parseZip } from "./helpers/zip.js";

const REPO_ROOT = resolve(dirname(fileURLToPath(import.meta.url)), "../..");
const FONTS_DIR = resolve(REPO_ROOT, "crates/f10-fonts/fonts");
const DIST_DIR = resolve(REPO_ROOT, "dist");

const VALID_PNG_1X1 = new Uint8Array([
  137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 1, 0, 0, 0, 1, 8, 2, 0, 0,
  0, 144, 119, 83, 222, 0, 0, 0, 12, 73, 68, 65, 84, 120, 156, 99, 144, 240, 152, 0, 0, 1, 108, 0,
  241, 91, 53, 52, 97, 0, 0, 0, 0, 73, 69, 78, 68, 174, 66, 96, 130,
]);

const VALID_SVG_MARK =
  '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 32 32"><rect x="2" y="2" width="28" height="28" rx="4" fill="#38BDF8"/><path d="M8 22 L16 10 L24 22 Z" fill="#0F172A"/></svg>';

const PDF_HEADER = "%PDF-1.7";

let fixtureDir = "";

function pdfHeaderOf(bytes: Uint8Array): string {
  return new TextDecoder().decode(bytes.subarray(0, 8));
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
  } else {
    expect(Object.hasOwn(caught, "astPath")).toBe(true);
    expect(caught.astPath).toBe(expectedAstPath);
  }
  if (options?.expectCause === true) {
    expect(caught.cause).toBeDefined();
  }
  return caught;
}

function makeLightTheme(): ThemeSpec {
  return theme({
    colors: {
      canvas: "#FFFFFF",
      surface: "#F8FAFC",
      ink: "#0F172A",
      muted: "#475569",
      accent: "#1D4ED8",
      rule: "#CBD5E1",
      ruleDark: "#0F172A",
      subtotalBg: "#EFF6FF",
      totalBg: "#E2E8F0",
    },
    fonts: {
      sans: ["Instrument Sans"],
      mono: ["JetBrains Mono"],
    },
    textStyles: {
      kicker: {
        fontRole: "sans",
        size: 9,
        weight: 600,
        leading: 12,
        letterSpacing: 0.6,
        color: "accent",
      },
      title: {
        fontRole: "sans",
        size: 20,
        weight: 700,
        leading: 25,
        color: "ink",
      },
      h2: {
        fontRole: "sans",
        size: 13,
        weight: 600,
        leading: 17,
        color: "ink",
      },
      body: {
        fontRole: "sans",
        size: 10,
        weight: 400,
        leading: 14,
        color: "ink",
        linkColor: "accent",
        linkUnderline: true,
      },
      caption: {
        fontRole: "sans",
        size: 8.5,
        weight: 400,
        leading: 12,
        color: "muted",
      },
      tableHeader: {
        fontRole: "sans",
        size: 9,
        weight: 600,
        leading: 12,
        color: "ink",
        tnum: true,
      },
      tableNum: {
        fontRole: "sans",
        size: 9.5,
        weight: 400,
        leading: 13,
        color: "ink",
        tnum: true,
      },
      tableSection: {
        fontRole: "sans",
        size: 9.5,
        weight: 600,
        leading: 13,
        color: "accent",
      },
      tableTotal: {
        fontRole: "sans",
        size: 9.5,
        weight: 700,
        leading: 13,
        color: "ink",
        tnum: true,
      },
    },
    tableStyles: {
      financial: {
        cellPadding: [5, 8],
        headerPadding: [6, 8],
        valign: "center",
        textStyle: "tableNum",
        headerTextStyle: "tableHeader",
        sectionTextStyle: "tableSection",
        subtotalTextStyle: "tableTotal",
        totalTextStyle: "tableTotal",
        headerFill: "surface",
        stripeFill: "#F8FAFC",
        sectionFill: "canvas",
        subtotalFill: "subtotalBg",
        totalFill: "totalBg",
        topRule: solidBorder(1.2, "ruleDark"),
        headerRowRule: solidBorder(0.5, "rule"),
        headerBottom: solidBorder(1, "ruleDark"),
        rowRule: dashedBorder(0.5, "rule"),
        sectionBottom: solidBorder(0.6, "rule"),
        subtotalTop: solidBorder(0.75, "ruleDark"),
        totalTop: solidBorder(0.75, "ruleDark"),
        totalBottom: doubleBorder(0.75, 1.5, "ruleDark"),
      },
    },
  });
}

function makeDarkTheme(light: ThemeSpec): ThemeSpec {
  return extendTheme(light, {
    colors: {
      canvas: "#0B1120",
      surface: "#1E293B",
      ink: "#F8FAFC",
      muted: "#CBD5E1",
      accent: "#38BDF8",
      rule: "#334155",
    },
    textStyles: {
      title: {
        size: 32,
        leading: 38,
        color: "ink",
      },
      body: {
        size: 12,
        leading: 18,
        color: "muted",
      },
    },
  });
}

function spreadFooter(note: string) {
  return row({ valign: "center" }, [
    text("caption", note),
    spring(),
    text("caption", ["Page ", pageNumber(), " of ", totalPages()]),
  ]);
}

function buildFourPageSpreadDeck() {
  const light = makeLightTheme();
  const dark = makeDarkTheme(light);

  // Page 1: Full-bleed dark photo + linearGradient scrim + SVG logo + headline inside `layer`
  const coverPage = page(
    { id: "cover", bookmark: "Cover", theme: "dark" },
    layer({ label: "cover-layer" }, [
      layerItem({ align: "stretch", valign: "stretch" }, image("hero-photo", { fit: "cover" })),
      layerItem(
        { align: "stretch", valign: "stretch" },
        box({
          label: "cover-scrim",
          fill: linearGradient({
            start: { x: 0, y: 0 },
            end: { x: 0, y: 1 },
            stops: [
              { offset: 0, color: "#0B112033" },
              { offset: 0.55, color: "#0B1120B3" },
              { offset: 1, color: "#0B1120F2" },
            ],
          }),
        }),
      ),
      layerItem(
        { align: "start", valign: "start", inset: [28, 36, 28, 36] },
        row({ gap: 10, valign: "center" }, [
          image("brand-logo", { width: 28, height: 28, fit: "contain" }),
          text("kicker", "F10 CAPITAL RESEARCH"),
        ]),
      ),
      layerItem(
        { align: "stretch", valign: "end", inset: [36, 40, 36, 40] },
        stack({ gap: 10 }, [
          text("title", "FY2026 Annual Operating Review"),
          text("body", "Fixed-page spreads compiled deterministically from TypeScript to PDF 1.7."),
        ]),
      ),
    ]),
  );

  // Page 2: TOC with `list`, internal `#targetId` links, and `pageRef(...)`
  const tocPage = page(
    { id: "toc", bookmark: "Table of Contents", fill: "canvas" },
    box(
      { padding: [28, 36, 24, 36] },
      stack({ gap: 14, align: "stretch" }, [
        text("kicker", "CONTENTS"),
        text("title", "Executive Navigation"),
        hRule({ weight: 0.75, color: "rule" }),
        flex(
          1,
          list(
            {
              textStyle: "body",
              marker: numberMarker({ start: 1, suffix: "." }),
              markerColor: "accent",
              indent: 22,
              subIndent: 18,
              itemGap: 10,
              label: "toc-list",
            },
            [
              listItem([
                link("#cover", [strong("Cover Spread")]),
                " — Dark canvas photo + gradient scrim (p. ",
                pageRef("cover"),
                ")",
              ]),
              listItem([
                link("#financials", [strong("Consolidated Financial Summary")]),
                " — Spanned headers, subtotals, totals, double/dashed rules & tnum (p. ",
                pageRef("financials"),
                ")",
              ]),
              listItem([
                link("#grid-overview", [strong("Operating Model Matrix")]),
                " — 2D hairline grid with pinned spans (p. ",
                pageRef("grid-overview"),
                ")",
              ]),
            ],
          ),
        ),
        spreadFooter("Confidential — Internal Review"),
      ]),
    ),
  );

  // Page 3: Financial table with colSpan, section/subtotal/total, double/dashed borders, and tnum
  const financialPage = page(
    { id: "financials", bookmark: "Financial Summary", fill: "canvas" },
    box(
      { padding: [28, 36, 24, 36] },
      stack({ gap: 12, align: "stretch" }, [
        text("kicker", "FINANCIAL EXHIBITS"),
        text("title", "Consolidated P&L Summary ($M)"),
        flex(
          1,
          table({
            tableStyle: "financial",
            label: "pnl-table",
            columns: [
              tableColumn(fr(2.4), { align: "start" }),
              tableColumn(fr(1), { align: "end" }),
              tableColumn(fr(1), { align: "end" }),
              tableColumn(fr(1), { align: "end" }),
            ],
            headers: [
              tableHeaderRow([
                tableCell("Line Item", { align: "start" }),
                tableCell("Actuals", { colSpan: 2, align: "center" }),
                tableCell("Guidance", { align: "end" }),
              ]),
              tableHeaderRow(["Metric", "FY24A", "FY25A", "FY26E"]),
            ],
            rows: [
              tableRow([tableCell("Revenue Breakdown", { colSpan: 4 })], { kind: "section" }),
              tableRow([tableCell("Core Platform", { indent: 10 }), "412.5", "488.0", "565.2"]),
              tableRow([
                tableCell("Enterprise Services", { indent: 10 }),
                "128.4",
                "144.6",
                "162.8",
              ]),
              tableRow(["Total Revenue", "540.9", "632.6", "728.0"], { kind: "subtotal" }),
              tableRow([tableCell("Profitability", { colSpan: 4 })], { kind: "section" }),
              tableRow([tableCell("Gross Profit", { indent: 10 }), "389.4", "461.8", "538.7"]),
              tableRow([
                tableCell("Operating Expenses", { indent: 10 }),
                "(241.0)",
                "(268.2)",
                "(295.4)",
              ]),
              tableRow(["Operating Income (EBIT)", "148.4", "193.6", "243.3"], { kind: "total" }),
            ],
          }),
        ),
        spreadFooter("Source: Audited filings; tnum enabled for numeric columns."),
      ]),
    ),
  );

  // Page 4: 2D grid with continuous single-side-owned per-side hairline box strokes
  const hairline = { weight: 0.5, color: "rule" } as const;
  const gridPage = page(
    { id: "grid-overview", bookmark: "Operating Model", fill: "canvas" },
    box(
      { padding: [28, 36, 24, 36] },
      stack({ gap: 12, align: "stretch" }, [
        text("kicker", "OPERATING MODEL"),
        text("title", "Three-Pillar Execution Grid"),
        flex(
          1,
          grid(
            {
              columns: [fr(1), fr(1), fr(1)],
              rows: [autoTrack(), fr(1)],
              colGap: 0,
              rowGap: 0,
              align: "stretch",
              valign: "stretch",
              label: "hairline-grid",
            },
            [
              gridItem(
                { col: 0, row: 0, colSpan: 2 },
                box(
                  {
                    padding: 12,
                    stroke: { right: hairline, bottom: hairline },
                    fill: "surface",
                  },
                  stack({ gap: 4 }, [
                    text("h2", "Commercial & Product Engine"),
                    text(
                      "body",
                      "Spanned header cell across columns 0..1 with single-side-owned right and bottom hairlines.",
                    ),
                  ]),
                ),
              ),
              gridItem(
                { col: 2, row: 0 },
                box(
                  { padding: 12, stroke: { bottom: hairline }, fill: "surface" },
                  stack({ gap: 4 }, [
                    text("h2", "Capital Discipline"),
                    text("body", "Free cash flow conversion > 85%."),
                  ]),
                ),
              ),
              gridItem(
                { col: 0, row: 1 },
                box(
                  { padding: 12, stroke: { right: hairline } },
                  stack({ gap: 6 }, [
                    text("h2", "1. Distribution"),
                    text("body", "Direct enterprise coverage paired with partner channels."),
                  ]),
                ),
              ),
              gridItem(
                { col: 1, row: 1 },
                box(
                  { padding: 12, stroke: { right: hairline } },
                  stack({ gap: 6 }, [
                    text("h2", "2. Platform R&D"),
                    text("body", "Unified layout engine and deterministic artifact builds."),
                  ]),
                ),
              ),
              gridItem(
                { col: 2, row: 1 },
                box(
                  { padding: 12 },
                  stack({ gap: 6 }, [
                    text("h2", "3. Margin Expansion"),
                    text("body", "Cloud unit-cost leverage across multi-region clusters."),
                  ]),
                ),
              ),
            ],
          ),
        ),
        spreadFooter("2D Grid with gap: 0 continuous per-side box hairlines."),
      ]),
    ),
  );

  const spec = document({
    metadata: {
      title: "FY2026 Annual Operating Review",
      author: "f10 Integration Suite",
    },
    defaultPageSize: pageSize("16:9", "landscape"),
    themes: { light, dark },
    defaultTheme: "light",
    pages: [coverPage, tocPage, financialPage, gridPage],
  });

  return builtDocument({
    spec,
    assets: {
      "hero-photo": assetFile("hero.png"),
      "brand-logo": assetFile("logo.svg"),
    },
  });
}

function collectBrowserImports(entryFile: string): ReadonlySet<string> {
  const visited = new Set<string>();
  const specifiers = new Set<string>();
  const queue = [entryFile];
  const importRe = /(?:import|export)\s+(?:[^"']*?\s+from\s+)?["']([^"']+)["']/g;

  while (queue.length > 0) {
    const file = queue.pop();
    if (file === undefined || visited.has(file)) {
      continue;
    }
    visited.add(file);
    const source = readFileSync(file, "utf8");
    for (const match of source.matchAll(importRe)) {
      const spec = match[1];
      if (spec === undefined) continue;
      specifiers.add(spec);
      if (spec.startsWith(".")) {
        queue.push(resolve(dirname(file), spec));
      } else if (spec === "#f10-wasm") {
        queue.push(resolve(DIST_DIR, "wasm/f10_wasm.js"));
      }
    }
  }
  return specifiers;
}

beforeAll(() => {
  fixtureDir = mkdtempSync(join(tmpdir(), "f10-s17-spreads-"));
  writeFileSync(join(fixtureDir, "hero.png"), VALID_PNG_1X1);
  writeFileSync(join(fixtureDir, "logo.svg"), VALID_SVG_MARK, "utf8");
  writeFileSync(join(fixtureDir, "corrupt.ttf"), new Uint8Array([0xde, 0xad, 0xbe, 0xef]));
});

afterAll(() => {
  if (fixtureDir.length > 0) {
    rmSync(fixtureDir, { recursive: true, force: true });
  }
});

describe("Scenario 6: Node auto-init, disk font/image loaders, and atomic withFallbackFonts", () => {
  it("auto-initializes WASM without manual init() and loads fonts from disk", () => {
    // Fresh Vitest file: WASM has NOT been manually initialized yet.
    expect(isInitialized()).toBe(false);

    // First Node helper call auto-initializes WASM from dist/wasm/f10_wasm_bg.wasm.
    using customOnly = loadFonts(["InstrumentSans-Variable.ttf", "JetBrainsMono-Variable.ttf"], {
      baseDir: FONTS_DIR,
      bundledLatin: false,
    });
    expect(isInitialized()).toBe(true);
    expect(customOnly.blobCount()).toBe(2);
    expect(customOnly.faceCount()).toBe(2);
    expect(customOnly.hasFamily("Instrument Sans")).toBe(true);
    expect(customOnly.hasFamily("JetBrains Mono")).toBe(true);

    // Idempotent initNode()
    initNode();
    expect(isInitialized()).toBe(true);

    // Default loadFonts() includes bundled Latin fonts
    using withBundled = loadFonts([], { baseDir: FONTS_DIR });
    expect(withBundled.blobCount()).toBe(6);
    expect(withBundled.familyNames()).toEqual(["Instrument Sans", "JetBrains Mono", "Newsreader"]);

    // loadFontFile registers into existing FontSet and rejects missing/disposed cleanly
    const added = loadFontFile(customOnly, "InstrumentSans-Italic-Variable.ttf", {
      baseDir: FONTS_DIR,
    });
    expect(added).toHaveLength(1);
    expect(added[0]?.family).toBe("Instrument Sans");
    expect(added[0]?.weight).toBe(400);
    expect(added[0]?.slant).toBe("italic");
    expect(customOnly.blobCount()).toBe(3);

    expectF10Error(
      () => loadFontFile(customOnly, "does-not-exist.ttf", { baseDir: FONTS_DIR }),
      "INVALID_FONT",
      undefined,
      { expectCause: true },
    );

    // Failed loadFonts frees its temporary handle cleanly and reports INVALID_FONT
    expectF10Error(
      () =>
        loadFonts(["InstrumentSans-Variable.ttf", join(fixtureDir, "corrupt.ttf")], {
          baseDir: FONTS_DIR,
          bundledLatin: false,
        }),
      "INVALID_FONT",
    );

    // Malformed non-string path entries fail fast with INVALID_VALUE across all font loaders;
    // empty/whitespace strings fail with INVALID_FONT.
    expectF10Error(() => Reflect.apply(loadFonts, undefined, [[123]]), "INVALID_VALUE");
    expectF10Error(
      () => Reflect.apply(loadFontFile, undefined, [customOnly, 123, { baseDir: FONTS_DIR }]),
      "INVALID_VALUE",
    );
    expectF10Error(() => loadFontFile(customOnly, "   ", { baseDir: FONTS_DIR }), "INVALID_FONT");

    const disposedSet = new FontSet();
    disposedSet.dispose();
    expectF10Error(
      () => loadFontFile(disposedSet, "InstrumentSans-Variable.ttf", { baseDir: FONTS_DIR }),
      "HANDLE_DISPOSED",
    );
  });

  it("executes withFallbackFonts deduplicating resolved paths and aborting atomically on errors", () => {
    const base = makeLightTheme();
    const baseSnapshot = JSON.stringify(base);

    using fontSet = new FontSet();
    loadFontFile(fontSet, "InstrumentSans-Variable.ttf", { baseDir: FONTS_DIR });
    expect(fontSet.blobCount()).toBe(1);

    // Deduplicates repeated resolved path across roles; appends family once without duplicating in mono.
    const extended = withFallbackFonts(
      base,
      fontSet,
      {
        sans: ["JetBrainsMono-Variable.ttf", "./JetBrainsMono-Variable.ttf"],
        mono: "JetBrainsMono-Variable.ttf",
      },
      { baseDir: FONTS_DIR },
    );

    expect(fontSet.blobCount()).toBe(2); // loaded ONCE despite 3 references
    expect(extended.fonts.sans).toEqual(["Instrument Sans", "JetBrains Mono"]);
    expect(extended.fonts.mono).toEqual(["JetBrains Mono"]);
    expect(JSON.stringify(base)).toBe(baseSnapshot); // base never mutated

    // Invalid role fails with UNKNOWN_FONT_ROLE + astPath and leaves fontSet untouched.
    expectF10Error(
      () =>
        withFallbackFonts(
          base,
          fontSet,
          { serif: "InstrumentSans-Italic-Variable.ttf" },
          { baseDir: FONTS_DIR },
        ),
      "UNKNOWN_FONT_ROLE",
      'fonts["serif"]',
    );
    expect(fontSet.blobCount()).toBe(2);

    // Unreadable font path fails with INVALID_FONT + cause and leaves fontSet untouched.
    expectF10Error(
      () =>
        withFallbackFonts(
          base,
          fontSet,
          { sans: ["InstrumentSans-Italic-Variable.ttf", "nonexistent-fallback.ttf"] },
          { baseDir: FONTS_DIR },
        ),
      "INVALID_FONT",
      undefined,
      { expectCause: true },
    );
    expect(fontSet.blobCount()).toBe(2);

    // Corrupt font bytes in second file abort atomically without registering first file.
    expectF10Error(
      () =>
        withFallbackFonts(
          base,
          fontSet,
          { sans: ["InstrumentSans-Italic-Variable.ttf", join(fixtureDir, "corrupt.ttf")] },
          { baseDir: FONTS_DIR },
        ),
      "INVALID_FONT",
    );
    expect(fontSet.blobCount()).toBe(2);

    // Invalid base ThemeSpec fails upfront before mutating fontSet.
    const invalidBase: ThemeSpec = {
      ...base,
      textStyles: {
        ...base.textStyles,
        body: {
          fontRole: "sans",
          size: Number.NaN,
          weight: 400,
          leading: 14,
          color: "ink",
        },
      },
    };
    const blobsBeforeInvalidBase = fontSet.blobCount();
    const facesBeforeInvalidBase = fontSet.faceCount();
    expectF10Error(
      () =>
        withFallbackFonts(
          invalidBase,
          fontSet,
          { sans: "InstrumentSans-Italic-Variable.ttf" },
          { baseDir: FONTS_DIR },
        ),
      "INVALID_VALUE",
      'textStyles["body"].size',
    );
    expect(fontSet.blobCount()).toBe(blobsBeforeInvalidBase);
    expect(fontSet.faceCount()).toBe(facesBeforeInvalidBase);

    // Own `undefined`-valued role in base.fonts is stripped during normalization and must fail
    // atomically before mutating fontSet.
    const fontsWithUndefinedRole: Record<string, readonly string[]> = { ...base.fonts };
    Object.defineProperty(fontsWithUndefinedRole, "ghost", {
      value: undefined,
      enumerable: true,
      writable: true,
      configurable: true,
    });
    const baseWithUndefinedRole: ThemeSpec = {
      ...base,
      fonts: fontsWithUndefinedRole,
    };
    const blobsBeforeGhost = fontSet.blobCount();
    const facesBeforeGhost = fontSet.faceCount();
    expectF10Error(
      () =>
        withFallbackFonts(
          baseWithUndefinedRole,
          fontSet,
          { ghost: "InstrumentSans-Italic-Variable.ttf" },
          { baseDir: FONTS_DIR },
        ),
      "UNKNOWN_FONT_ROLE",
      'fonts["ghost"]',
    );
    expect(fontSet.blobCount()).toBe(blobsBeforeGhost);
    expect(fontSet.faceCount()).toBe(facesBeforeGhost);

    // Disposed FontSet throws F10Error("HANDLE_DISPOSED") before touching disk.
    const disposed = new FontSet();
    disposed.dispose();
    expectF10Error(
      () =>
        withFallbackFonts(
          base,
          disposed,
          { sans: "InstrumentSans-Variable.ttf" },
          { baseDir: FONTS_DIR },
        ),
      "HANDLE_DISPOSED",
    );

    // Forged non-FontSet handle fails identity check immediately (even with empty fallbacks).
    expect(() => {
      Reflect.apply(withFallbackFonts, undefined, [base, { disposed: false }, {}]);
    }).toThrow(TypeError);
    expect(() => {
      Reflect.apply(loadFontFile, undefined, [
        { disposed: false },
        "does-not-exist.ttf",
        { baseDir: FONTS_DIR },
      ]);
    }).toThrow(TypeError);
  });

  it("hydrates mixed assetBytes/assetFile manifests relative to baseDir and fails fast on missing files", () => {
    using hydrated = hydrateAssetManifest(
      {
        "inline-png": assetBytes(VALID_PNG_1X1),
        "disk-png": assetFile("hero.png"),
        "disk-svg": assetFile("logo.svg"),
      },
      { baseDir: fixtureDir },
    );
    expect(hydrated.len()).toBe(3);
    expect(hydrated.keys()).toEqual(["inline-png", "disk-png", "disk-svg"]);

    loadImageFile(hydrated, "extra-logo", "logo.svg", { baseDir: fixtureDir });
    expect(hydrated.containsKey("extra-logo")).toBe(true);

    expectF10Error(
      () => loadImageFile(hydrated, "missing", "missing.png", { baseDir: fixtureDir }),
      "INVALID_IMAGE_ASSET",
      undefined,
      { expectCause: true },
    );

    expectF10Error(
      () =>
        hydrateAssetManifest(
          {
            ok: assetFile("hero.png"),
            missing: assetFile("no-such-file.png"),
          },
          { baseDir: fixtureDir },
        ),
      "INVALID_IMAGE_ASSET",
      undefined,
      { expectCause: true },
    );

    // Malformed non-string file paths fail fast with INVALID_VALUE across all image loaders;
    // empty/whitespace strings fail with INVALID_IMAGE_ASSET.
    expectF10Error(
      () =>
        Reflect.apply(hydrateAssetManifest, undefined, [
          { bad: { type: "file", path: 123 } },
          { baseDir: fixtureDir },
        ]),
      "INVALID_VALUE",
    );
    expectF10Error(
      () =>
        Reflect.apply(loadImageFile, undefined, [hydrated, "bad", 123, { baseDir: fixtureDir }]),
      "INVALID_VALUE",
    );
    expectF10Error(
      () => loadImageFile(hydrated, "blank", "   ", { baseDir: fixtureDir }),
      "INVALID_IMAGE_ASSET",
    );

    // Disposed ImageAssets throws F10Error("HANDLE_DISPOSED") before disk I/O; forged handle fails identity check before disk I/O.
    const disposedImgs = new ImageAssets();
    disposedImgs.dispose();
    expectF10Error(
      () => loadImageFile(disposedImgs, "k", "hero.png", { baseDir: fixtureDir }),
      "HANDLE_DISPOSED",
    );
    expect(() => {
      Reflect.apply(loadImageFile, undefined, [
        { disposed: false },
        "k",
        "does-not-exist.png",
        { baseDir: fixtureDir },
      ]);
    }).toThrow(TypeError);

    const builtWithFile = builtDocument({
      spec: document({
        defaultPageSize: { width: 320, height: 200 },
        themes: { light: makeLightTheme() },
        defaultTheme: "light",
        pages: [page({}, image("hero", { width: 64, height: 64 }))],
      }),
      assets: { hero: assetFile("hero.png") },
    });

    // Disposed options.images takes precedence over BuiltDocument.assets mutual-exclusivity check.
    expectF10Error(
      () => compile(builtWithFile, { baseDir: fixtureDir, images: disposedImgs }),
      "HANDLE_DISPOSED",
    );

    // Mutual exclusivity in Node compile()
    expectF10Error(
      () => compile(builtWithFile, { baseDir: fixtureDir, images: hydrated }),
      "INVALID_VALUE",
    );

    // Missing assetFile inside Node compile() reports INVALID_IMAGE_ASSET with cause.
    const missingBuilt = builtDocument({
      spec: builtWithFile.spec,
      assets: { hero: assetFile("missing-hero.png") },
    });
    expectF10Error(
      () => compile(missingBuilt, { baseDir: fixtureDir }),
      "INVALID_IMAGE_ASSET",
      undefined,
      { expectCause: true },
    );

    // Invalid spec fails fast before performing disk reads for BuiltDocument.assets.
    const invalidSpecWithMissingAsset = builtDocument({
      spec: {
        ...builtWithFile.spec,
        defaultPageSize: { width: Number.NaN, height: 200 },
      },
      assets: { hero: assetFile("missing-hero.png") },
    });
    expectF10Error(
      () => compile(invalidSpecWithMissingAsset, { baseDir: fixtureDir }),
      "INVALID_VALUE",
      "defaultPageSize.width",
    );

    // BuiltDocument whose inner spec carries an unknown extra `spec` object property must not be
    // double-unwrapped in Node compile(); f10-core deny_unknown_fields must reject it as INVALID_JSON.
    const specWithUnknownSpecField: DocumentSpec = {
      ...builtWithFile.spec,
    };
    Object.defineProperty(specWithUnknownSpecField, "spec", {
      value: builtWithFile.spec,
      enumerable: true,
      writable: true,
      configurable: true,
    });
    const builtWithUnknownInnerSpec = builtDocument({
      spec: specWithUnknownSpecField,
      assets: { hero: assetFile("hero.png") },
    });
    expectF10Error(
      () => compile(builtWithUnknownInnerSpec, { baseDir: fixtureDir }),
      "INVALID_JSON",
      undefined,
      { expectCause: true },
    );
  });

  it("hydrates BuiltDocument.fonts (assetFile, fontDir, assetBytes) and bundledLatin in Node compile() (Scenario 3)", () => {
    const fontFixtureRoot = mkdtempSync(join(fixtureDir, "built-fonts-"));
    const subFontsDir = join(fontFixtureRoot, "fonts");
    const emptyFontsDir = join(fontFixtureRoot, "empty-fonts");
    mkdirSync(subFontsDir, { recursive: true });
    mkdirSync(emptyFontsDir, { recursive: true });

    const regularPath = join(FONTS_DIR, "InstrumentSans-Variable.ttf");
    const monoPath = join(FONTS_DIR, "JetBrainsMono-Variable.ttf");
    const serifPath = join(FONTS_DIR, "Newsreader-Variable.ttf");

    copyFileSync(regularPath, join(fontFixtureRoot, "a.ttf"));
    copyFileSync(monoPath, join(subFontsDir, "JetBrainsMono-Variable.ttf"));
    writeFileSync(join(subFontsDir, "OFL.txt"), "license\n", "utf8");
    const serifBytes = new Uint8Array(readFileSync(serifPath));

    const multiFamilySpec = document({
      defaultPageSize: { width: 320, height: 180 },
      themes: {
        light: theme({
          colors: { ink: "#111827" },
          fonts: {
            sans: ["Instrument Sans"],
            mono: ["JetBrains Mono"],
            serif: ["Newsreader"],
          },
          textStyles: {
            sans: { fontRole: "sans", size: 11, weight: 400, leading: 15, color: "ink" },
            mono: { fontRole: "mono", size: 10, weight: 400, leading: 14, color: "ink" },
            serif: { fontRole: "serif", size: 11, weight: 400, leading: 15, color: "ink" },
          },
        }),
      },
      defaultTheme: "light",
      pages: [
        page(
          {},
          stack({ gap: 6 }, [
            text("sans", "Sans from assetFile"),
            text("mono", "Mono from fontDir"),
            text("serif", "Serif from assetBytes"),
          ]),
        ),
      ],
    });

    // Mix assetFile + fontDir + assetBytes with bundledLatin: false relative to baseDir
    const mixedDoc = builtDocument({
      spec: multiFamilySpec,
      fonts: [assetFile("a.ttf"), fontDir("fonts"), assetBytes(serifBytes)],
      bundledLatin: false,
    });
    const fontDisposeSpy = vi.spyOn(FontSet.prototype, "dispose");
    const imageDisposeSpy = vi.spyOn(ImageAssets.prototype, "dispose");
    try {
      {
        using compiled = compile(mixedDoc, { baseDir: fontFixtureRoot });
        expect(compiled.hasErrors()).toBe(false);
        expect(compiled.diagnostics()).toEqual([]);
        expect(pdfHeaderOf(compiled.emitPdf())).toBe(PDF_HEADER);
      }
      expect(fontDisposeSpy).toHaveBeenCalledTimes(1);

      // bundledLatin: false without serif font fails Pass 2 UNKNOWN_FONT_FAMILY and disposes temporary FontSet
      fontDisposeSpy.mockClear();
      expectF10Error(
        () =>
          compile(
            builtDocument({
              spec: multiFamilySpec,
              fonts: [assetFile("a.ttf"), fontDir("fonts")],
              bundledLatin: false,
            }),
            { baseDir: fontFixtureRoot },
          ),
        "UNKNOWN_FONT_FAMILY",
        'themes["light"].fonts["serif"][0]',
        { expectCause: true },
      );
      expect(fontDisposeSpy).toHaveBeenCalledTimes(1);

      // Non-file target (directory) on assetFile -> INVALID_FONT (upfront statSync().isFile())
      expectF10Error(
        () =>
          compile(
            builtDocument({
              spec: multiFamilySpec,
              fonts: [assetFile("fonts")],
            }),
            { baseDir: fontFixtureRoot },
          ),
        "INVALID_FONT",
      );
      // loadFonts / loadFontFile also reject directory path with INVALID_FONT
      expectF10Error(
        () => loadFonts(["fonts"], { baseDir: fontFixtureRoot, bundledLatin: false }),
        "INVALID_FONT",
      );

      // Non-directory target (regular file) on fontDir -> INVALID_FONT
      expectF10Error(
        () =>
          compile(
            builtDocument({
              spec: multiFamilySpec,
              fonts: [fontDir("a.ttf")],
            }),
            { baseDir: fontFixtureRoot },
          ),
        "INVALID_FONT",
      );

      // Empty directory on fontDir -> INVALID_FONT
      expectF10Error(
        () =>
          compile(
            builtDocument({
              spec: multiFamilySpec,
              fonts: [fontDir("empty-fonts")],
            }),
            { baseDir: fontFixtureRoot },
          ),
        "INVALID_FONT",
      );

      // Missing font file / dir -> INVALID_FONT with cause
      expectF10Error(
        () =>
          compile(
            builtDocument({
              spec: multiFamilySpec,
              fonts: [assetFile("missing.ttf")],
            }),
            { baseDir: fontFixtureRoot },
          ),
        "INVALID_FONT",
        undefined,
        { expectCause: true },
      );

      // Corrupt font file inside fontDir -> INVALID_FONT (and temporary FontSet disposed cleanly)
      const corruptDir = join(fontFixtureRoot, "corrupt-fonts");
      mkdirSync(corruptDir, { recursive: true });
      copyFileSync(regularPath, join(corruptDir, "a.ttf"));
      writeFileSync(join(corruptDir, "z-corrupt.ttf"), "not-a-valid-ttf", "utf8");
      fontDisposeSpy.mockClear();
      expectF10Error(
        () =>
          compile(
            builtDocument({
              spec: multiFamilySpec,
              fonts: [fontDir("corrupt-fonts")],
              bundledLatin: false,
            }),
            { baseDir: fontFixtureRoot },
          ),
        "INVALID_FONT",
      );
      expect(fontDisposeSpy).toHaveBeenCalledTimes(1);

      // Corrupt image asset alongside BuiltDocument.fonts -> INVALID_IMAGE_ASSET and both temporary handles disposed
      writeFileSync(join(fontFixtureRoot, "corrupt.png"), "not-a-png", "utf8");
      const specWithBadImg = document({
        defaultPageSize: { width: 240, height: 120 },
        themes: multiFamilySpec.themes,
        defaultTheme: "light",
        pages: [page({}, image("bad", { width: 16, height: 16 }))],
      });
      fontDisposeSpy.mockClear();
      imageDisposeSpy.mockClear();
      expectF10Error(
        () =>
          compile(
            builtDocument({
              spec: specWithBadImg,
              assets: { bad: assetFile("corrupt.png") },
              fonts: [assetFile("a.ttf"), fontDir("fonts"), assetBytes(serifBytes)],
              bundledLatin: false,
            }),
            { baseDir: fontFixtureRoot },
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

    // Combining non-empty BuiltDocument.fonts or explicit bundledLatin with options.fonts -> INVALID_VALUE
    {
      using externalFonts = FontSet.withBundledLatin();
      expectF10Error(
        () => compile(mixedDoc, { baseDir: fontFixtureRoot, fonts: externalFonts }),
        "INVALID_VALUE",
      );
      expectF10Error(
        () =>
          compile(builtDocument({ spec: multiFamilySpec, bundledLatin: true }), {
            baseDir: fontFixtureRoot,
            fonts: externalFonts,
          }),
        "INVALID_VALUE",
      );
      expectF10Error(
        () =>
          compile(builtDocument({ spec: multiFamilySpec, fonts: [], bundledLatin: false }), {
            baseDir: fontFixtureRoot,
            fonts: externalFonts,
          }),
        "INVALID_VALUE",
      );
      // Empty fonts: [] with omitted bundledLatin allows options.fonts
      using ok = compile(builtDocument({ spec: multiFamilySpec, fonts: [] }), {
        baseDir: fontFixtureRoot,
        fonts: externalFonts,
      });
      expect(ok.hasErrors()).toBe(false);
    }

    // Invalid spec fails fast before performing disk reads for BuiltDocument.fonts
    expectF10Error(
      () =>
        compile(
          builtDocument({
            spec: {
              ...multiFamilySpec,
              defaultPageSize: { width: Number.NaN, height: 180 },
            },
            fonts: [assetFile("missing-never-read.ttf")],
          }),
          { baseDir: fontFixtureRoot },
        ),
      "INVALID_VALUE",
      "defaultPageSize.width",
    );
  });

  it("resolves disk font and image paths relative to process.cwd() when options.baseDir is omitted", () => {
    const cwdRelativeRegular = relative(
      process.cwd(),
      join(FONTS_DIR, "InstrumentSans-Variable.ttf"),
    );
    const cwdRelativeMono = relative(process.cwd(), join(FONTS_DIR, "JetBrainsMono-Variable.ttf"));
    const cwdRelativeMonoItalic = relative(
      process.cwd(),
      join(FONTS_DIR, "JetBrainsMono-Italic-Variable.ttf"),
    );
    const cwdRelativeHero = relative(process.cwd(), join(fixtureDir, "hero.png"));
    const cwdRelativeLogo = relative(process.cwd(), join(fixtureDir, "logo.svg"));

    using fonts = loadFonts([cwdRelativeRegular], { bundledLatin: false });
    expect(fonts.blobCount()).toBe(1);
    expect(fonts.hasFamily("Instrument Sans")).toBe(true);

    const monoFaces = loadFontFile(fonts, cwdRelativeMono);
    expect(monoFaces).toHaveLength(1);
    expect(fonts.blobCount()).toBe(2);

    const updatedTheme = withFallbackFonts(makeLightTheme(), fonts, {
      sans: cwdRelativeMonoItalic,
    });
    expect(fonts.blobCount()).toBe(3);
    expect(updatedTheme.fonts.sans).toEqual(["Instrument Sans", "JetBrains Mono"]);

    using images = hydrateAssetManifest({
      hero: assetFile(cwdRelativeHero),
    });
    expect(images.containsKey("hero")).toBe(true);
    loadImageFile(images, "logo", cwdRelativeLogo);
    expect(images.containsKey("logo")).toBe(true);
  });

  it("enforces uniform options, baseDir, bundledLatin, BuiltDocument, and AssetSource validation across all f10-engine/node helpers", () => {
    const light = makeLightTheme();
    const simpleSpec = document({
      defaultPageSize: { width: 320, height: 180 },
      themes: { light },
      defaultTheme: "light",
      pages: [page({}, text("body", "Validation check"))],
    });

    const invalidBaseDirOptionSets: readonly unknown[] = [
      null,
      42,
      "not-obj",
      [],
      new Date(),
      new Map(),
      new Set(),
      { baseDir: "" },
      { baseDir: "   " },
      { baseDir: "\t\n" },
      { baseDir: 123 },
      { baseDir: null },
      { extra: true },
      { extra: undefined },
      { baseDir: fixtureDir, extra: undefined },
    ];

    // Node compile(): rejects invalid options, blank/non-string baseDir (even on raw DocumentSpec),
    // unknown BuiltDocument keys, and unknown AssetSource keys.
    for (const badOpts of invalidBaseDirOptionSets) {
      expectF10Error(
        () => Reflect.apply(compile, undefined, [simpleSpec, badOpts]),
        "INVALID_VALUE",
      );
    }
    expectF10Error(
      () =>
        Reflect.apply(compile, undefined, [
          { spec: simpleSpec, asset: { hero: assetFile("hero.png") } },
          { baseDir: fixtureDir },
        ]),
      "INVALID_VALUE",
    );
    expectF10Error(
      () =>
        Reflect.apply(compile, undefined, [
          { spec: simpleSpec, assets: { hero: { type: "file", path: "hero.png", extra: 1 } } },
          { baseDir: fixtureDir },
        ]),
      "INVALID_VALUE",
    );
    // Forged FontSet / ImageAssets handles still fail brand checks with TypeError.
    expect(() => {
      Reflect.apply(compile, undefined, [simpleSpec, { baseDir: fixtureDir, fonts: {} }]);
    }).toThrow(TypeError);
    expect(() => {
      Reflect.apply(compile, undefined, [simpleSpec, { baseDir: fixtureDir, images: {} }]);
    }).toThrow(TypeError);

    // loadFontFile(), loadFonts(), withFallbackFonts()
    using fontSet = new FontSet();
    loadFontFile(fontSet, "InstrumentSans-Variable.ttf", { baseDir: FONTS_DIR });
    const blobsBefore = fontSet.blobCount();

    for (const badOpts of invalidBaseDirOptionSets) {
      expectF10Error(
        () =>
          Reflect.apply(loadFontFile, undefined, [fontSet, "InstrumentSans-Variable.ttf", badOpts]),
        "INVALID_VALUE",
      );
      expectF10Error(() => Reflect.apply(loadFonts, undefined, [[], badOpts]), "INVALID_VALUE");
      expectF10Error(
        () => Reflect.apply(withFallbackFonts, undefined, [light, fontSet, {}, badOpts]),
        "INVALID_VALUE",
      );
    }

    // Strict boolean check for loadFonts options.bundledLatin
    for (const badBool of ["false", "true", 0, 1, null, {}]) {
      expectF10Error(
        () => Reflect.apply(loadFonts, undefined, [[], { bundledLatin: badBool }]),
        "INVALID_VALUE",
      );
    }

    // Non-plain fallbacks object rejected by withFallbackFonts without mutating fontSet
    for (const badFallbacks of [new Map(), new Date(), new Set(), [], null]) {
      expectF10Error(
        () => Reflect.apply(withFallbackFonts, undefined, [light, fontSet, badFallbacks]),
        "INVALID_VALUE",
      );
    }
    expect(fontSet.blobCount()).toBe(blobsBefore);

    // loadImageFile() and hydrateAssetManifest()
    using images = new ImageAssets();
    for (const badOpts of invalidBaseDirOptionSets) {
      expectF10Error(
        () => Reflect.apply(loadImageFile, undefined, [images, "hero", "hero.png", badOpts]),
        "INVALID_VALUE",
      );
      expectF10Error(
        () => Reflect.apply(hydrateAssetManifest, undefined, [{}, badOpts]),
        "INVALID_VALUE",
      );
    }
    expectF10Error(
      () =>
        Reflect.apply(hydrateAssetManifest, undefined, [
          { hero: { type: "file", path: "hero.png", extra: undefined } },
          { baseDir: fixtureDir },
        ]),
      "INVALID_VALUE",
    );

    // resolveOutputPath() rejects blank/whitespace and non-string baseDir directly
    for (const badBaseDir of ["", "   ", "\t\n", 123, null]) {
      expectF10Error(
        () => Reflect.apply(resolveOutputPath, undefined, ["out.pdf", badBaseDir, "pdf"]),
        "INVALID_VALUE",
      );
    }
  });
});

describe("Scenario 7: end-to-end non-chart spreads and compiled dist/ verification", () => {
  it("compiles a 4-page non-chart deck deterministically and gates overflowing spreads with debug X-ray PDF", () => {
    const deck = buildFourPageSpreadDeck();

    let pdf1: Uint8Array;
    let pdf2: Uint8Array;
    {
      using compiled1 = compile(deck, { baseDir: fixtureDir });
      expect(compiled1.diagnostics()).toEqual([]);
      expect(compiled1.hasErrors()).toBe(false);

      const summary = compiled1.summary();
      expect(summary.title).toBe("FY2026 Annual Operating Review");
      expect(summary.pageCount).toBe(4);
      expect(summary.errorCount).toBe(0);
      expect(summary.warningCount).toBe(0);
      expect(summary.canEmitPdf).toBe(true);
      expect(summary.diagnosticsByCode).toEqual({});
      expect(summary.pages.map((p) => p.pageId)).toEqual([
        "cover",
        "toc",
        "financials",
        "grid-overview",
      ]);
      expect(summary.pages.map((p) => p.bookmark)).toEqual([
        "Cover",
        "Table of Contents",
        "Financial Summary",
        "Operating Model",
      ]);

      const md = compiled1.toMarkdown("layout");
      expect(md).toContain("# FY2026 Annual Operating Review");
      expect(md).toContain("Pages: 4 | Nodes: ");
      expect(md).toContain("| Errors: 0 | Warnings: 0 | Emit PDF: ok");
      expect(md).toContain("## Page 1 (`cover`)");
      expect(md).toContain("`layer` (`cover-layer`)");
      expect(md).toContain("`image`");
      expect(md).toContain("PNG");
      expect(md).toContain("SVG");
      expect(md).toContain("## Page 2 (`toc`)");
      expect(md).toContain("`list` (`toc-list`)");
      expect(md).toContain("## Page 3 (`financials`)");
      expect(md).toContain("`table` (`pnl-table`)");
      expect(md).toContain("## Page 4 (`grid-overview`)");
      expect(md).toContain("`grid` (`hairline-grid`)");

      pdf1 = compiled1.emitPdf();
      expect(pdfHeaderOf(pdf1)).toBe(PDF_HEADER);
      expect(pdf1.byteLength).toBeGreaterThan(2000);
    }
    {
      using compiled2 = compile(deck, { baseDir: fixtureDir });
      pdf2 = compiled2.emitPdf();
    }
    expect(pdf1).toEqual(pdf2);

    // Intentional overflow spread: reports OVERFLOW, blocks emitPdf(), permits emitDebugPdf().
    const overflowSpec: DocumentSpec = document({
      metadata: { title: "Overflow Spread" },
      defaultPageSize: { width: 220, height: 80 },
      themes: { light: makeLightTheme() },
      defaultTheme: "light",
      pages: [
        page(
          { id: "bad-page" },
          box(
            { padding: 12, height: 32, label: "too-short" },
            text(
              "body",
              "Line one and line two and line three and line four forcing vertical overflow past thirty-two points.",
              { label: "overflowing-copy" },
            ),
          ),
        ),
      ],
    });

    using overflowing = compile(overflowSpec);
    const diags = overflowing.diagnostics();
    expect(diags.length).toBeGreaterThan(0);
    expect(diags.some((d) => d.code === "OVERFLOW")).toBe(true);
    expect(overflowing.hasErrors()).toBe(true);
    expect(overflowing.summary().canEmitPdf).toBe(false);
    expectF10Error(() => overflowing.emitPdf(), "EMIT_BLOCKED");

    const debugPdf = overflowing.emitDebugPdf();
    expect(pdfHeaderOf(debugPdf)).toBe(PDF_HEADER);
    expect(debugPdf.byteLength).toBeGreaterThan(1000);
  });

  it("verifies compiled dist/index.js has zero node:* imports and dist/node/index.js compiles cleanly", async () => {
    const browserEntry = resolve(DIST_DIR, "index.js");
    const browserSpecifiers = collectBrowserImports(browserEntry);
    const nodeSpecifiers = [...browserSpecifiers].filter((spec) => spec.startsWith("node:"));
    expect(nodeSpecifiers).toEqual([]);

    const distBrowserUrl = pathToFileURL(browserEntry).href;
    const distNodeUrl = pathToFileURL(resolve(DIST_DIR, "node/index.js")).href;

    const distBrowser: unknown = await import(distBrowserUrl);
    const distNode: unknown = await import(distNodeUrl);

    expect(typeof distBrowser).toBe("object");
    expect(distBrowser).not.toBeNull();
    expect(typeof distNode).toBe("object");
    expect(distNode).not.toBeNull();

    if (
      typeof distNode === "object" &&
      distNode !== null &&
      typeof distBrowser === "object" &&
      distBrowser !== null
    ) {
      // Verify dist/index.js exposes the browser runtime surface.
      for (const exportName of [
        "init",
        "initSync",
        "isInitialized",
        "hasBundledFonts",
        "hasPptxSupport",
        "hasSvgSupport",
        "formatNumber",
        "formatSignedDelta",
        "FontSet",
        "ImageAssets",
        "CompiledDocument",
        "compile",
      ]) {
        expect(typeof Reflect.get(distBrowser, exportName)).toBe("function");
      }
      expect(typeof Reflect.get(distNode, "savePptx")).toBe("function");

      const distCompile: unknown = Reflect.get(distNode, "compile");
      expect(typeof distCompile).toBe("function");
      if (typeof distCompile === "function") {
        const deck = buildFourPageSpreadDeck();
        const compiled: unknown = Reflect.apply(distCompile, undefined, [
          deck,
          { baseDir: fixtureDir },
        ]);
        expect(typeof compiled).toBe("object");
        expect(compiled).not.toBeNull();
        if (typeof compiled === "object" && compiled !== null) {
          const emitPdfFn: unknown = Reflect.get(compiled, "emitPdf");
          const disposeFn: unknown = Reflect.get(compiled, "dispose");
          expect(typeof emitPdfFn).toBe("function");
          expect(typeof disposeFn).toBe("function");
          try {
            if (typeof emitPdfFn === "function") {
              const bytes: unknown = Reflect.apply(emitPdfFn, compiled, []);
              expect(bytes).toBeInstanceOf(Uint8Array);
              if (bytes instanceof Uint8Array) {
                expect(pdfHeaderOf(bytes)).toBe(PDF_HEADER);
              }
            }
          } finally {
            if (typeof disposeFn === "function") {
              Reflect.apply(disposeFn, compiled, []);
            }
          }
        }
      }

      // After dist/node initialized dist's WASM instance, dist/index.js compile() also works directly.
      const distBrowserIsInit: unknown = Reflect.get(distBrowser, "isInitialized");
      const distBrowserCompile: unknown = Reflect.get(distBrowser, "compile");
      if (typeof distBrowserIsInit === "function" && typeof distBrowserCompile === "function") {
        expect(Reflect.apply(distBrowserIsInit, undefined, [])).toBe(true);
        const simpleSpec = document({
          defaultPageSize: { width: 320, height: 180 },
          themes: { light: makeLightTheme() },
          defaultTheme: "light",
          pages: [page({}, text("body", "Compiled via dist/index.js"))],
        });
        const browserCompiled: unknown = Reflect.apply(distBrowserCompile, undefined, [simpleSpec]);
        if (typeof browserCompiled === "object" && browserCompiled !== null) {
          const emitPdfFn: unknown = Reflect.get(browserCompiled, "emitPdf");
          const disposeFn: unknown = Reflect.get(browserCompiled, "dispose");
          try {
            if (typeof emitPdfFn === "function") {
              const bytes: unknown = Reflect.apply(emitPdfFn, browserCompiled, []);
              expect(bytes).toBeInstanceOf(Uint8Array);
              if (bytes instanceof Uint8Array) {
                expect(pdfHeaderOf(bytes)).toBe(PDF_HEADER);
              }
            }
          } finally {
            if (typeof disposeFn === "function") {
              Reflect.apply(disposeFn, browserCompiled, []);
            }
          }
        }
      }
    }
  });

  it("writes deterministic PDFs via savePdf and saveDebugPdf, strips baseDir, and enforces validation order without premature mkdir", () => {
    const outRoot = mkdtempSync(join(tmpdir(), "f10-save-pdf-"));
    try {
      const cleanSpec = document({
        metadata: { title: "Save Helper Clean" },
        defaultPageSize: { width: 320, height: 180 },
        themes: { light: makeLightTheme() },
        defaultTheme: "light",
        pages: [page({ id: "p1" }, box({ padding: 12 }, text("body", "Clean PDF output")))],
      });
      const overflowSpec = document({
        metadata: { title: "Save Helper Overflow" },
        defaultPageSize: { width: 200, height: 60 },
        themes: { light: makeLightTheme() },
        defaultTheme: "light",
        pages: [
          page(
            { id: "p1" },
            box(
              { padding: 10, height: 24, label: "tight" },
              text("body", "Overflowing line 1 line 2 line 3 line 4 line 5 line 6 line 7 line 8"),
            ),
          ),
          page({ id: "p2" }, box({ padding: 10 }, text("body", "Page two"))),
        ],
      });

      const cleanDoc = compile(cleanSpec);
      const overflowDoc = compile(overflowSpec);
      try {
        const expectedClean = cleanDoc.emitPdf();
        savePdf(cleanDoc, "nested/dir/doc.pdf", { baseDir: outRoot });
        const writtenClean = new Uint8Array(readFileSync(join(outRoot, "nested/dir/doc.pdf")));
        expect(writtenClean).toEqual(expectedClean);

        // saveDebugPdf strips baseDir before forwarding DebugPdfOptions to WASM.
        const expectedFilteredDebug = overflowDoc.emitDebugPdf({
          pages: [1],
          wrappers: "expanded",
        });
        saveDebugPdf(overflowDoc, "nested/dir/debug.pdf", {
          baseDir: outRoot,
          pages: [1],
          wrappers: "expanded",
        });
        const writtenFilteredDebug = new Uint8Array(
          readFileSync(join(outRoot, "nested/dir/debug.pdf")),
        );
        expect(writtenFilteredDebug).toEqual(expectedFilteredDebug);

        // baseDir-only options strip cleanly to default debug options.
        const expectedDefaultDebug = overflowDoc.emitDebugPdf();
        saveDebugPdf(overflowDoc, "nested/default-debug.pdf", { baseDir: outRoot });
        expect(new Uint8Array(readFileSync(join(outRoot, "nested/default-debug.pdf")))).toEqual(
          expectedDefaultDebug,
        );

        // Omitted baseDir resolves relative to process.cwd().
        const cwdRelClean = relative(process.cwd(), join(outRoot, "cwd-rel/clean.pdf"));
        const cwdRelDebug = relative(process.cwd(), join(outRoot, "cwd-rel/debug.pdf"));
        savePdf(cleanDoc, cwdRelClean);
        saveDebugPdf(overflowDoc, cwdRelDebug);
        expect(new Uint8Array(readFileSync(join(outRoot, "cwd-rel/clean.pdf")))).toEqual(
          expectedClean,
        );
        expect(new Uint8Array(readFileSync(join(outRoot, "cwd-rel/debug.pdf")))).toEqual(
          expectedDefaultDebug,
        );

        // saveDebugPdf ignores prototype-chain `baseDir` accessors and reads own `baseDir` once.
        const objProto: unknown = Object.getPrototypeOf({});
        if (typeof objProto === "object" && objProto !== null) {
          Reflect.defineProperty(objProto, "baseDir", {
            get(): never {
              throw new Error("inherited baseDir getter must not be invoked");
            },
            configurable: true,
          });
          try {
            const protoSafeRel = relative(process.cwd(), join(outRoot, "proto-safe/debug.pdf"));
            saveDebugPdf(overflowDoc, protoSafeRel, { pages: [1], wrappers: "expanded" });
            expect(new Uint8Array(readFileSync(join(outRoot, "proto-safe/debug.pdf")))).toEqual(
              expectedFilteredDebug,
            );
          } finally {
            Reflect.deleteProperty(objProto, "baseDir");
          }
        }
        let debugBaseDirReads = 0;
        const singleReadDebugOpts: SaveDebugPdfOptions = {
          get baseDir(): string {
            debugBaseDirReads += 1;
            return outRoot;
          },
          pages: [1],
          wrappers: "expanded",
        };
        saveDebugPdf(overflowDoc, "single-read/debug.pdf", singleReadDebugOpts);
        expect(debugBaseDirReads).toBe(1);
        expect(new Uint8Array(readFileSync(join(outRoot, "single-read/debug.pdf")))).toEqual(
          expectedFilteredDebug,
        );

        // Forged non-CompiledDocument fails private-field brand check with TypeError before mkdir.
        const forgedDir = join(outRoot, "forged-dir");
        expect(() => {
          Reflect.apply(savePdf, undefined, [
            { emitPdf: () => expectedClean },
            "forged-dir/out.pdf",
            { baseDir: outRoot },
          ]);
        }).toThrow(TypeError);
        expect(() => {
          Reflect.apply(saveDebugPdf, undefined, [
            { emitDebugPdf: () => expectedDefaultDebug },
            "forged-dir/out.pdf",
            { baseDir: outRoot },
          ]);
        }).toThrow(TypeError);
        expect(existsSync(forgedDir)).toBe(false);

        // Empty, whitespace, and non-string outputPath fail with INVALID_VALUE before emission/mkdir.
        for (const badPath of ["", "   ", "\t\n", 123, null, undefined]) {
          expectF10Error(
            () => Reflect.apply(savePdf, undefined, [overflowDoc, badPath, { baseDir: outRoot }]),
            "INVALID_VALUE",
          );
          expectF10Error(
            () =>
              Reflect.apply(saveDebugPdf, undefined, [overflowDoc, badPath, { baseDir: outRoot }]),
            "INVALID_VALUE",
          );
        }

        // Non-object options, non-plain objects, blank/non-string baseDir, or unknown savePdf keys fail with INVALID_VALUE before mkdir.
        for (const badOpt of [
          "not-obj",
          42,
          null,
          [],
          new Date(),
          new Map(),
          { baseDir: 123 },
          { baseDir: "" },
          { baseDir: "   " },
          { baseDir: "\t\n" },
          { baseDir: outRoot, unknownField: true },
          { extra: undefined },
        ]) {
          expectF10Error(
            () => Reflect.apply(savePdf, undefined, [cleanDoc, "bad-opt/out.pdf", badOpt]),
            "INVALID_VALUE",
          );
        }
        for (const badDebugOpt of [
          "not-obj",
          42,
          null,
          [],
          new Date(),
          new Map(),
          { baseDir: 123 },
          { baseDir: "" },
          { baseDir: "   " },
          { baseDir: "\t\n" },
        ]) {
          expectF10Error(
            () =>
              Reflect.apply(saveDebugPdf, undefined, [cleanDoc, "bad-opt/out.pdf", badDebugOpt]),
            "INVALID_VALUE",
          );
        }
        expect(existsSync(join(outRoot, "bad-opt"))).toBe(false);

        // Extra unknown debug options alongside baseDir remain rejected by WASM deny_unknown_fields.
        expectF10Error(
          () =>
            Reflect.apply(saveDebugPdf, undefined, [
              overflowDoc,
              "unknown-opt/out.pdf",
              { baseDir: outRoot, unknownField: true },
            ]),
          "INVALID_JSON",
          undefined,
          { expectCause: true },
        );
        expect(existsSync(join(outRoot, "unknown-opt"))).toBe(false);

        // Overflowing document passed to savePdf throws EMIT_BLOCKED without creating parent dirs.
        const blockedDir = join(outRoot, "blocked-dir");
        expectF10Error(
          () => savePdf(overflowDoc, "blocked-dir/out.pdf", { baseDir: outRoot }),
          "EMIT_BLOCKED",
          undefined,
          { expectCause: true },
        );
        expect(existsSync(blockedDir)).toBe(false);

        // Unwritable paths (regular file as parent, existing directory as target) throw PDF_EMIT_FAILED with cause.
        const regularFile = join(outRoot, "blocker.txt");
        writeFileSync(regularFile, "not a directory", "utf8");
        expectF10Error(
          () => savePdf(cleanDoc, "blocker.txt/out.pdf", { baseDir: outRoot }),
          "PDF_EMIT_FAILED",
          undefined,
          { expectCause: true },
        );
        expectF10Error(
          () => saveDebugPdf(overflowDoc, "blocker.txt/out.pdf", { baseDir: outRoot }),
          "PDF_EMIT_FAILED",
          undefined,
          { expectCause: true },
        );
        expectF10Error(
          () => savePdf(cleanDoc, ".", { baseDir: outRoot }),
          "PDF_EMIT_FAILED",
          undefined,
          { expectCause: true },
        );
        expectF10Error(
          () => saveDebugPdf(overflowDoc, ".", { baseDir: outRoot }),
          "PDF_EMIT_FAILED",
          undefined,
          { expectCause: true },
        );

        // Disposed CompiledDocument throws HANDLE_DISPOSED without creating parent dirs.
        cleanDoc.dispose();
        const disposedDir = join(outRoot, "disposed-dir");
        expectF10Error(
          () => savePdf(cleanDoc, "disposed-dir/out.pdf", { baseDir: outRoot }),
          "HANDLE_DISPOSED",
        );
        expectF10Error(
          () => saveDebugPdf(cleanDoc, "disposed-dir/out.pdf", { baseDir: outRoot }),
          "HANDLE_DISPOSED",
        );
        expect(existsSync(disposedDir)).toBe(false);
      } finally {
        cleanDoc.dispose();
        overflowDoc.dispose();
      }
    } finally {
      rmSync(outRoot, { recursive: true, force: true });
    }
  });

  it("writes deterministic PPTX files via savePptx, strips baseDir, applies fontMap, and enforces validation without premature mkdir", () => {
    const outRoot = mkdtempSync(join(tmpdir(), "f10-save-pptx-"));
    try {
      const cleanSpec = document({
        metadata: { title: "Save PPTX Clean" },
        defaultPageSize: { width: 960, height: 540 },
        themes: { light: makeLightTheme() },
        defaultTheme: "light",
        pages: [
          page({ id: "p1" }, box({ padding: 24 }, text("body", "Clean PPTX slide 1"))),
          page({ id: "p2" }, box({ padding: 24 }, text("body", "Clean PPTX slide 2"))),
        ],
      });
      const overflowSpec = document({
        metadata: { title: "Save PPTX Overflow" },
        defaultPageSize: { width: 200, height: 100 },
        themes: { light: makeLightTheme() },
        defaultTheme: "light",
        pages: [
          page(
            { id: "p1" },
            box(
              { padding: 10, height: 24, label: "tight" },
              text("body", "Overflowing line 1 line 2 line 3 line 4 line 5 line 6 line 7 line 8"),
            ),
          ),
        ],
      });
      const mixedSpec = document({
        metadata: { title: "Save PPTX Mixed" },
        defaultPageSize: { width: 960, height: 540 },
        themes: { light: makeLightTheme() },
        defaultTheme: "light",
        pages: [
          page({ id: "p1" }, box({ padding: 16 }, text("body", "Widescreen slide"))),
          page(
            { id: "p2", size: { width: 612, height: 792 } },
            box({ padding: 16 }, text("body", "Letter slide")),
          ),
        ],
      });

      const cleanDoc = compile(cleanSpec);
      const overflowDoc = compile(overflowSpec);
      const mixedDoc = compile(mixedSpec);
      try {
        // Default savePptx with baseDir creates nested parent dirs and matches emitPptx().
        const expectedUnmapped = cleanDoc.emitPptx();
        savePptx(cleanDoc, "nested/dir/deck.pptx", { baseDir: outRoot });
        const writtenUnmapped = new Uint8Array(readFileSync(join(outRoot, "nested/dir/deck.pptx")));
        expect(writtenUnmapped).toEqual(expectedUnmapped);

        const unmappedZip = parseZip(writtenUnmapped);
        expect(unmappedZip.entryNames()).toContain("ppt/slides/slide1.xml");
        expect(unmappedZip.entryNames()).toContain("ppt/slides/slide2.xml");
        expect(unmappedZip.readText("ppt/slides/slide1.xml")).toContain(
          'typeface="Instrument Sans"',
        );
        expect(unmappedZip.readText("ppt/theme/theme1.xml")).toContain(
          'typeface="Instrument Sans"',
        );

        // savePptx strips baseDir before forwarding PptxOptions.fontMap to WASM.
        const mappedOptions: SavePptxOptions = {
          baseDir: outRoot,
          fontMap: { "Instrument Sans": "Arial" },
        };
        const expectedMapped = cleanDoc.emitPptx({ fontMap: { "Instrument Sans": "Arial" } });
        savePptx(cleanDoc, "nested/dir/mapped.pptx", mappedOptions);
        const writtenMapped = new Uint8Array(readFileSync(join(outRoot, "nested/dir/mapped.pptx")));
        expect(writtenMapped).toEqual(expectedMapped);
        expect(writtenMapped).not.toEqual(writtenUnmapped);

        const mappedZip = parseZip(writtenMapped);
        expect(mappedZip.readText("ppt/slides/slide1.xml")).toContain('typeface="Arial"');
        expect(mappedZip.readText("ppt/slides/slide1.xml")).not.toContain(
          'typeface="Instrument Sans"',
        );
        expect(mappedZip.readText("ppt/theme/theme1.xml")).toContain('typeface="Arial"');
        expect(mappedZip.readText("ppt/theme/theme1.xml")).not.toContain(
          'typeface="Instrument Sans"',
        );

        // Omitted baseDir resolves relative to process.cwd().
        const cwdRelPptx = relative(process.cwd(), join(outRoot, "cwd-rel/deck.pptx"));
        savePptx(cleanDoc, cwdRelPptx);
        expect(new Uint8Array(readFileSync(join(outRoot, "cwd-rel/deck.pptx")))).toEqual(
          expectedUnmapped,
        );

        // savePptx ignores prototype-chain `baseDir` accessors and reads own `baseDir` once.
        const objProto: unknown = Object.getPrototypeOf({});
        if (typeof objProto === "object" && objProto !== null) {
          Reflect.defineProperty(objProto, "baseDir", {
            get(): never {
              throw new Error("inherited baseDir getter must not be invoked");
            },
            configurable: true,
          });
          try {
            const protoSafeRel = relative(process.cwd(), join(outRoot, "proto-safe/mapped.pptx"));
            savePptx(cleanDoc, protoSafeRel, { fontMap: { "Instrument Sans": "Arial" } });
            expect(new Uint8Array(readFileSync(join(outRoot, "proto-safe/mapped.pptx")))).toEqual(
              expectedMapped,
            );
          } finally {
            Reflect.deleteProperty(objProto, "baseDir");
          }
        }
        let pptxBaseDirReads = 0;
        const singleReadPptxOpts: SavePptxOptions = {
          get baseDir(): string {
            pptxBaseDirReads += 1;
            return outRoot;
          },
          fontMap: { "Instrument Sans": "Arial" },
        };
        savePptx(cleanDoc, "single-read/mapped.pptx", singleReadPptxOpts);
        expect(pptxBaseDirReads).toBe(1);
        expect(new Uint8Array(readFileSync(join(outRoot, "single-read/mapped.pptx")))).toEqual(
          expectedMapped,
        );

        // Forged non-CompiledDocument fails private-field brand check with TypeError before mkdir.
        const forgedDir = join(outRoot, "forged-pptx-dir");
        expect(() => {
          Reflect.apply(savePptx, undefined, [
            { emitPptx: () => expectedUnmapped },
            "forged-pptx-dir/out.pptx",
            { baseDir: outRoot },
          ]);
        }).toThrow(TypeError);
        expect(existsSync(forgedDir)).toBe(false);

        // Blank, whitespace, and non-string paths fail with INVALID_VALUE before emission/mkdir.
        for (const badPath of ["", "   ", "\t\n", 123, null, undefined]) {
          expectF10Error(
            () => Reflect.apply(savePptx, undefined, [overflowDoc, badPath, { baseDir: outRoot }]),
            "INVALID_VALUE",
          );
        }

        // Non-object/non-plain options or blank/non-string baseDir fail with INVALID_VALUE before mkdir.
        for (const badOpt of [
          "not-obj",
          42,
          null,
          [],
          new Date(),
          new Map(),
          { baseDir: 123 },
          { baseDir: "" },
          { baseDir: "   " },
          { baseDir: "\t\n" },
        ]) {
          expectF10Error(
            () => Reflect.apply(savePptx, undefined, [cleanDoc, "bad-pptx-opt/out.pptx", badOpt]),
            "INVALID_VALUE",
          );
        }
        expect(existsSync(join(outRoot, "bad-pptx-opt"))).toBe(false);

        // Extra unknown options alongside baseDir remain rejected by WASM deny_unknown_fields.
        expectF10Error(
          () =>
            Reflect.apply(savePptx, undefined, [
              cleanDoc,
              "unknown-pptx-opt/out.pptx",
              { baseDir: outRoot, unknownField: true },
            ]),
          "INVALID_JSON",
          undefined,
          { expectCause: true },
        );
        expect(existsSync(join(outRoot, "unknown-pptx-opt"))).toBe(false);

        // Invalid fontMap fails with INVALID_PPTX_OPTIONS (ahead of EMIT_BLOCKED) without mkdir.
        expectF10Error(
          () =>
            savePptx(overflowDoc, "invalid-fontmap-dir/out.pptx", {
              baseDir: outRoot,
              fontMap: { "": "Arial" },
            }),
          "INVALID_PPTX_OPTIONS",
          undefined,
          { expectCause: true },
        );
        expectF10Error(
          () =>
            savePptx(cleanDoc, "invalid-fontmap-dir/out.pptx", {
              baseDir: outRoot,
              fontMap: { "Instrument Sans": "Arial", "instrument sans": "Calibri" },
            }),
          "INVALID_PPTX_OPTIONS",
          undefined,
          { expectCause: true },
        );
        expect(existsSync(join(outRoot, "invalid-fontmap-dir"))).toBe(false);

        // Hard Pass 3 errors fail with EMIT_BLOCKED without creating parent dirs.
        expectF10Error(
          () => savePptx(overflowDoc, "blocked-pptx-dir/out.pptx", { baseDir: outRoot }),
          "EMIT_BLOCKED",
          undefined,
          { expectCause: true },
        );
        expect(existsSync(join(outRoot, "blocked-pptx-dir"))).toBe(false);

        // Mixed page sizes fail with PPTX_EMIT_FAILED without creating parent dirs.
        expectF10Error(
          () => savePptx(mixedDoc, "mixed-pptx-dir/out.pptx", { baseDir: outRoot }),
          "PPTX_EMIT_FAILED",
          undefined,
          { expectCause: true },
        );
        expect(existsSync(join(outRoot, "mixed-pptx-dir"))).toBe(false);

        // Unwritable paths (regular file as parent, existing directory as target) throw PPTX_EMIT_FAILED with cause.
        const regularFile = join(outRoot, "blocker.txt");
        writeFileSync(regularFile, "not a directory", "utf8");
        expectF10Error(
          () => savePptx(cleanDoc, "blocker.txt/out.pptx", { baseDir: outRoot }),
          "PPTX_EMIT_FAILED",
          undefined,
          { expectCause: true },
        );
        expectF10Error(
          () => savePptx(cleanDoc, ".", { baseDir: outRoot }),
          "PPTX_EMIT_FAILED",
          undefined,
          { expectCause: true },
        );

        // Disposed CompiledDocument throws HANDLE_DISPOSED without creating parent dirs.
        cleanDoc.dispose();
        expectF10Error(
          () => savePptx(cleanDoc, "disposed-pptx-dir/out.pptx", { baseDir: outRoot }),
          "HANDLE_DISPOSED",
        );
        expect(existsSync(join(outRoot, "disposed-pptx-dir"))).toBe(false);
      } finally {
        cleanDoc.dispose();
        overflowDoc.dispose();
        mixedDoc.dispose();
      }
    } finally {
      rmSync(outRoot, { recursive: true, force: true });
    }
  });

  it("writes deterministic PNG files via savePng, strips baseDir, supports Scale and Canvas modes, disposes session on error, and enforces validation without premature mkdir", () => {
    const outRoot = mkdtempSync(join(tmpdir(), "f10-save-png-"));
    try {
      const cleanSpec = document({
        metadata: { title: "Save PNG Clean" },
        defaultPageSize: { width: 400, height: 240 },
        themes: { light: makeLightTheme() },
        defaultTheme: "light",
        pages: [
          page({ id: "p1", fill: "#F8FAFC" }, box({ padding: 20 }, text("body", "PNG page 1"))),
          page({ id: "p2", fill: "#0F172A" }, box({ padding: 20 }, text("body", "PNG page 2"))),
        ],
      });
      const overflowSpec = document({
        metadata: { title: "Save PNG Overflow" },
        defaultPageSize: { width: 200, height: 100 },
        themes: { light: makeLightTheme() },
        defaultTheme: "light",
        pages: [
          page(
            { id: "p1" },
            box(
              { padding: 10, height: 24, label: "tight" },
              text("body", "Overflowing line 1 line 2 line 3 line 4 line 5 line 6 line 7 line 8"),
            ),
          ),
        ],
      });

      const cleanDoc = compile(cleanSpec);
      const overflowDoc = compile(overflowSpec);
      try {
        // Default savePng with baseDir creates nested parent dirs and matches emitPng() + RasterSession.renderPng().
        using defaultSess = openRasterSession(cleanDoc);
        const expectedDefaultP1 = defaultSess.renderPng(1);
        expect(Buffer.compare(cleanDoc.emitPng(1), expectedDefaultP1)).toBe(0);
        const emittedFrameP1 = cleanDoc.emitFrame(1);
        const expectedFrameP1 = defaultSess.renderFrame(1);
        expect(emittedFrameP1.width).toBe(expectedFrameP1.width);
        expect(emittedFrameP1.height).toBe(expectedFrameP1.height);
        expect(Buffer.compare(emittedFrameP1.data, expectedFrameP1.data)).toBe(0);
        savePng(cleanDoc, 1, "nested/dir/page1.png", { baseDir: outRoot });
        const writtenP1 = new Uint8Array(readFileSync(join(outRoot, "nested/dir/page1.png")));
        expect(Buffer.compare(writtenP1, expectedDefaultP1)).toBe(0);
        expect(writtenP1.subarray(0, 8)).toEqual(new Uint8Array([137, 80, 78, 71, 13, 10, 26, 10]));

        // Canvas letterboxing options with baseDir stripped cleanly and page selected by ID.
        const canvasOpts: SavePngOptions = {
          baseDir: outRoot,
          size: { type: "canvas", width: 640, height: 360 },
        };
        using canvasSess = openRasterSession(cleanDoc, {
          size: { type: "canvas", width: 640, height: 360 },
        });
        const expectedCanvasP2 = canvasSess.renderPng("p2");
        expect(
          Buffer.compare(
            cleanDoc.emitPng("p2", { size: { type: "canvas", width: 640, height: 360 } }),
            expectedCanvasP2,
          ),
        ).toBe(0);
        savePng(cleanDoc, "p2", "nested/dir/page2-canvas.png", canvasOpts);
        const writtenCanvasP2 = new Uint8Array(
          readFileSync(join(outRoot, "nested/dir/page2-canvas.png")),
        );
        expect(Buffer.compare(writtenCanvasP2, expectedCanvasP2)).toBe(0);

        // Omitted baseDir resolves relative to process.cwd().
        const cwdRelPng = relative(process.cwd(), join(outRoot, "cwd-rel/page1.png"));
        savePng(cleanDoc, 1, cwdRelPng);
        expect(
          Buffer.compare(
            new Uint8Array(readFileSync(join(outRoot, "cwd-rel/page1.png"))),
            expectedDefaultP1,
          ),
        ).toBe(0);

        // Prototype-chain baseDir is ignored and own baseDir getter is read once.
        const objProto: unknown = Object.getPrototypeOf({});
        if (typeof objProto === "object" && objProto !== null) {
          Reflect.defineProperty(objProto, "baseDir", {
            get(): never {
              throw new Error("inherited baseDir getter must not be invoked");
            },
            configurable: true,
          });
          try {
            const protoSafeRel = relative(process.cwd(), join(outRoot, "proto-safe/page1.png"));
            savePng(cleanDoc, 1, protoSafeRel, { size: { type: "scale", scale: 2 } });
            expect(
              Buffer.compare(
                new Uint8Array(readFileSync(join(outRoot, "proto-safe/page1.png"))),
                expectedDefaultP1,
              ),
            ).toBe(0);
          } finally {
            Reflect.deleteProperty(objProto, "baseDir");
          }
        }
        let pngBaseDirReads = 0;
        const singleReadOpts: SavePngOptions = {
          get baseDir(): string {
            pngBaseDirReads += 1;
            return outRoot;
          },
          size: { type: "scale", scale: 2 },
        };
        savePng(cleanDoc, 1, "single-read/page1.png", singleReadOpts);
        expect(pngBaseDirReads).toBe(1);
        expect(
          Buffer.compare(
            new Uint8Array(readFileSync(join(outRoot, "single-read/page1.png"))),
            expectedDefaultP1,
          ),
        ).toBe(0);

        // Forged non-CompiledDocument fails brand check with TypeError before mkdir.
        const forgedDir = join(outRoot, "forged-png-dir");
        expect(() => {
          Reflect.apply(savePng, undefined, [
            { emitPng: () => expectedDefaultP1 },
            1,
            "forged-png-dir/out.png",
            { baseDir: outRoot },
          ]);
        }).toThrow(TypeError);
        expect(existsSync(forgedDir)).toBe(false);

        // Invalid paths fail with INVALID_VALUE before rendering or mkdir.
        for (const badPath of ["", "   ", "\t\n", 123, null, undefined]) {
          expectF10Error(
            () =>
              Reflect.apply(savePng, undefined, [overflowDoc, 1, badPath, { baseDir: outRoot }]),
            "INVALID_VALUE",
          );
        }

        // Non-plain options or bad baseDir fail with INVALID_VALUE before mkdir.
        for (const badOpt of [
          "not-obj",
          42,
          null,
          [],
          new Date(),
          { baseDir: 123 },
          { baseDir: "" },
          { baseDir: "   " },
        ]) {
          expectF10Error(
            () => Reflect.apply(savePng, undefined, [cleanDoc, 1, "bad-png-opt/out.png", badOpt]),
            "INVALID_VALUE",
          );
        }
        expect(existsSync(join(outRoot, "bad-png-opt"))).toBe(false);

        // Unknown options fail with INVALID_JSON before mkdir.
        expectF10Error(
          () =>
            Reflect.apply(savePng, undefined, [
              cleanDoc,
              1,
              "unknown-png-opt/out.png",
              { baseDir: outRoot, unknownField: true },
            ]),
          "INVALID_JSON",
          undefined,
          { expectCause: true },
        );
        expect(existsSync(join(outRoot, "unknown-png-opt"))).toBe(false);

        // Invalid RasterOptions fail with INVALID_RASTER_OPTIONS ahead of EMIT_BLOCKED without mkdir.
        expectF10Error(
          () =>
            savePng(overflowDoc, 1, "invalid-raster-opt/out.png", {
              baseDir: outRoot,
              size: { type: "scale", scale: 0 },
            }),
          "INVALID_RASTER_OPTIONS",
          undefined,
          { expectCause: true },
        );
        expect(existsSync(join(outRoot, "invalid-raster-opt"))).toBe(false);

        // Hard Pass 3 errors fail with EMIT_BLOCKED without mkdir.
        expectF10Error(
          () => savePng(overflowDoc, 1, "blocked-png-dir/out.png", { baseDir: outRoot }),
          "EMIT_BLOCKED",
          undefined,
          { expectCause: true },
        );
        expect(existsSync(join(outRoot, "blocked-png-dir"))).toBe(false);

        // Invalid page selector fails without mkdir and keeps CompiledDocument healthy.
        expectF10Error(
          () => savePng(cleanDoc, "missing", "bad-page-dir/out.png", { baseDir: outRoot }),
          "INVALID_PAGE_SELECTOR",
          undefined,
          { expectCause: true },
        );
        expectF10Error(
          () => savePng(cleanDoc, 0, "bad-page-dir/out.png", { baseDir: outRoot }),
          "INVALID_JSON",
          undefined,
          { expectCause: true },
        );
        expect(existsSync(join(outRoot, "bad-page-dir"))).toBe(false);

        // Unwritable paths wrap I/O failures as RASTER_EMIT_FAILED preserving cause.
        const regularFile = join(outRoot, "png-blocker.txt");
        writeFileSync(regularFile, "not a directory", "utf8");
        expectF10Error(
          () => savePng(cleanDoc, 1, "png-blocker.txt/out.png", { baseDir: outRoot }),
          "RASTER_EMIT_FAILED",
          undefined,
          { expectCause: true },
        );
        expectF10Error(
          () => savePng(cleanDoc, 1, ".", { baseDir: outRoot }),
          "RASTER_EMIT_FAILED",
          undefined,
          { expectCause: true },
        );

        // Disposed CompiledDocument throws HANDLE_DISPOSED without creating parent dirs.
        cleanDoc.dispose();
        expectF10Error(
          () => savePng(cleanDoc, 1, "disposed-png-dir/out.png", { baseDir: outRoot }),
          "HANDLE_DISPOSED",
        );
        expect(existsSync(join(outRoot, "disposed-png-dir"))).toBe(false);
      } finally {
        cleanDoc.dispose();
        overflowDoc.dispose();
      }
    } finally {
      rmSync(outRoot, { recursive: true, force: true });
    }
  }, 15_000);
});
