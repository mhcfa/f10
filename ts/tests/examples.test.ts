import { spawnSync } from "node:child_process";
import { existsSync, mkdtempSync, readdirSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { basename, dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

import { afterAll, describe, expect, it } from "vitest";

import {
  DIAGNOSTIC_CODES,
  assetBytes,
  builtDocument,
  document,
  image,
  page,
  theme,
} from "../src/index.js";
import { listFontDirFiles } from "../src/node/fonts.js";
import { compile, loadFonts } from "../src/node/index.js";

const REPO_ROOT = resolve(dirname(fileURLToPath(import.meta.url)), "../..");
const DIST_BIN_PATH = resolve(REPO_ROOT, "dist/node/bin.js");
const EXAMPLE_DIR = resolve(REPO_ROOT, "examples/meridian-grid");
const EXAMPLE_ZH_DIR = resolve(REPO_ROOT, "examples/meridian-grid-zh");
const EXAMPLE_ZH_FONTS_DIR = resolve(EXAMPLE_ZH_DIR, "fonts");
const EXAMPLE_RPG_DIR = resolve(REPO_ROOT, "examples/rpg-character-sheet");

const tempDirs: string[] = [];

afterAll(() => {
  for (const dir of tempDirs) {
    rmSync(dir, { recursive: true, force: true });
  }
});

function makeTempDir(): string {
  const dir = mkdtempSync(join(tmpdir(), "f10-examples-"));
  tempDirs.push(dir);
  return dir;
}

function runCli(args: readonly string[]): {
  readonly status: number | null;
  readonly stdout: string;
  readonly stderr: string;
} {
  const result = spawnSync(process.execPath, [DIST_BIN_PATH, ...args], {
    cwd: REPO_ROOT,
    encoding: "utf8",
  });
  return { status: result.status, stdout: result.stdout, stderr: result.stderr };
}

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

function expectRecord(value: unknown, label: string): Record<string, unknown> {
  if (!isRecord(value)) {
    throw new Error(`expected ${label} to be an object record`);
  }
  return value;
}

function extractPdfFontNames(pdfBytes: Uint8Array): {
  readonly descriptors: readonly string[];
  readonly cidFonts: readonly string[];
} {
  const latin1 = Buffer.from(pdfBytes).toString("latin1");
  const descriptors: string[] = [];
  for (const match of latin1.matchAll(
    /\/Type\s*\/FontDescriptor\b[^>]*\/FontName\s*\/([^\s/<>[\]()]+)/g,
  )) {
    if (match[1] !== undefined) {
      descriptors.push(match[1]);
    }
  }
  const cidFonts: string[] = [];
  for (const match of latin1.matchAll(
    /\/Subtype\s*\/CIDFontType2\b[^>]*\/BaseFont\s*\/([^\s/<>[\]()]+)/g,
  )) {
    if (match[1] !== undefined) {
      cidFonts.push(match[1]);
    }
  }
  return { descriptors, cidFonts };
}

function compileStandaloneSvgPdf(svgPath: string, extraFontDir?: string): Uint8Array {
  const svgBytes = new Uint8Array(readFileSync(svgPath));
  const extraPaths = extraFontDir === undefined ? [] : listFontDirFiles(extraFontDir, REPO_ROOT);
  using fonts = loadFonts(extraPaths, { baseDir: REPO_ROOT });
  const doc = builtDocument({
    spec: document({
      defaultPageSize: { width: 560, height: 240 },
      themes: {
        light: theme({
          colors: { ink: "#111827" },
          fonts: { sans: ["Instrument Sans"] },
          textStyles: {
            body: { fontRole: "sans", size: 10, weight: 400, leading: 14, color: "ink" },
          },
        }),
      },
      defaultTheme: "light",
      pages: [page({}, image("svg", { fit: "contain" }))],
    }),
    assets: { svg: assetBytes(svgBytes) },
  });
  using compiled = compile(doc, { fonts });
  expect(compiled.diagnostics()).toEqual([]);
  return compiled.emitPdf();
}

function assertSelfContainedRawExampleDir(dir: string): void {
  const tsFiles = readdirSync(dir)
    .filter((name) => name.endsWith(".ts"))
    .toSorted();
  expect(tsFiles.length, `expected .ts files in ${dir}`).toBeGreaterThan(0);
  for (const name of tsFiles) {
    const src = readFileSync(resolve(dir, name), "utf8");
    expect(src, `${name} must not import f10-engine/presets/`).not.toContain("f10-engine/presets/");
    expect(src, `${name} must stay self-contained without cross-example imports`).not.toMatch(
      /from\s+["']\.\.\//,
    );
  }
}

describe("examples/meridian-grid E2E showcase", () => {
  it("keeps all examples/meridian-grid/*.ts files on raw f10-engine with zero preset or cross-example imports", () => {
    assertSelfContainedRawExampleDir(EXAMPLE_DIR);
  });

  it("checks and deterministically renders deck-16x9.ts (16 pages incl. Letter A-1)", () => {
    const input = resolve(EXAMPLE_DIR, "deck-16x9.ts");
    const check = runCli(["check", input, "-f", "json"]);
    expect(check.status, check.stderr).toBe(0);

    const parsed = expectRecord(JSON.parse(check.stdout), "deck-16x9 check JSON");
    const summary = expectRecord(parsed.summary, "deck-16x9 summary");
    expect(summary.pageCount).toBe(16);
    expect(summary.errorCount).toBe(0);
    expect(summary.warningCount).toBe(0);
    expect(summary.canEmitPdf).toBe(true);

    const layout = runCli(["check", input, "-f", "layout"]);
    expect(layout.status, layout.stderr).toBe(0);
    for (const preset of [
      "timelineBars",
      "stackedTimelineBars",
      "groupedBars",
      "varianceBridge",
      "multiScenarioLines",
    ]) {
      expect(layout.stdout).toMatch(
        new RegExp(`\\| ${preset} \\| plotBox: \\d+(?:\\.\\d+)?x\\d+(?:\\.\\d+)?pt \\| y: \\[`),
      );
    }
    for (const preset of [
      "horizontalBars",
      "groupedHorizontalBars",
      "stackedHorizontalBars",
      "footballField",
    ]) {
      expect(layout.stdout).toMatch(
        new RegExp(`\\| ${preset} \\| plotBox: \\d+(?:\\.\\d+)?x\\d+(?:\\.\\d+)?pt \\| x: \\[`),
      );
    }
    for (const preset of ["scatter", "bubble"]) {
      expect(layout.stdout).toMatch(
        new RegExp(
          `\\| ${preset} \\| plotBox: \\d+(?:\\.\\d+)?x\\d+(?:\\.\\d+)?pt \\| x: \\[[^\\]]+\\] \\| y: \\[`,
        ),
      );
    }
    expect(layout.stdout).toMatch(/\| y: \[[^\]]+\] \| y2: \[[^\]]+\]/);
    expect(layout.stdout).toMatch(
      /\| stackedHorizontalBars \| plotBox: \d+(?:\.\d+)?x\d+(?:\.\d+)?pt \| x: \[[^\]]+\] \| segLabels: \d+\/\d+/,
    );

    const outDir = makeTempDir();
    const pdfA = join(outDir, "deck-a.pdf");
    const pdfB = join(outDir, "deck-b.pdf");
    const renderA = runCli(["render", input, "-o", pdfA]);
    const renderB = runCli(["render", input, "-o", pdfB]);
    expect(renderA.status, renderA.stderr).toBe(0);
    expect(renderB.status, renderB.stderr).toBe(0);

    const bytesA = readFileSync(pdfA);
    const bytesB = readFileSync(pdfB);
    expect(bytesA.subarray(0, 8).toString("ascii")).toBe("%PDF-1.7");
    expect(bytesA.equals(bytesB)).toBe(true);

    const deckFonts = extractPdfFontNames(bytesA);
    expect(deckFonts.descriptors.some((name) => name.includes("InstrumentSans"))).toBe(true);
    expect(deckFonts.descriptors.some((name) => name.includes("JetBrainsMono"))).toBe(true);
    expect(deckFonts.cidFonts.some((name) => name.includes("InstrumentSans"))).toBe(true);
    expect(deckFonts.cidFonts.some((name) => name.includes("JetBrainsMono"))).toBe(true);
  }, 30_000);

  it("embeds Instrument Sans and JetBrains Mono CIDFont subsets for showcase SVG assets", () => {
    for (const fileName of [
      "grid-architecture.svg",
      "meridian-mark-light.svg",
      "meridian-mark-dark.svg",
    ]) {
      const pdfBytes = compileStandaloneSvgPdf(resolve(EXAMPLE_DIR, "assets", fileName));
      const { descriptors, cidFonts } = extractPdfFontNames(pdfBytes);
      for (const expectedFamily of ["InstrumentSans", "JetBrainsMono"]) {
        expect(
          descriptors.some((name) => name.includes(expectedFamily)),
          `${fileName}: expected FontDescriptor for ${expectedFamily}, got ${JSON.stringify(descriptors)}`,
        ).toBe(true);
        expect(
          cidFonts.some((name) => name.includes(expectedFamily)),
          `${fileName}: expected CIDFontType2 BaseFont for ${expectedFamily}, got ${JSON.stringify(cidFonts)}`,
        ).toBe(true);
      }
    }
  });

  it("renders brief-4x5.ts (6 pages) and tearsheet-letter.ts (2 pages) cleanly", () => {
    const outDir = makeTempDir();
    for (const entry of [
      { file: "brief-4x5.ts", pages: 6 },
      { file: "tearsheet-letter.ts", pages: 2 },
    ]) {
      const input = resolve(EXAMPLE_DIR, entry.file);
      const check = runCli(["check", input, "-f", "json"]);
      expect(check.status, check.stderr).toBe(0);
      const parsed = expectRecord(JSON.parse(check.stdout), `${entry.file} check JSON`);
      const summary = expectRecord(parsed.summary, `${entry.file} summary`);
      expect(summary.pageCount).toBe(entry.pages);
      expect(summary.errorCount).toBe(0);
      expect(summary.warningCount).toBe(0);
      expect(summary.canEmitPdf).toBe(true);

      if (entry.file === "brief-4x5.ts") {
        const layout = runCli(["check", input, "-f", "layout"]);
        expect(layout.status, layout.stderr).toBe(0);
        expect(layout.stdout).toMatch(
          /\| stackedHorizontalBars \| plotBox: \d+(?:\.\d+)?x\d+(?:\.\d+)?pt \| x: \[[^\]]+\] \| segLabels: \d+\/\d+/,
        );
      }

      const pdfA = join(outDir, `${entry.file}.a.pdf`);
      const pdfB = join(outDir, `${entry.file}.b.pdf`);
      const renderA = runCli(["render", input, "-o", pdfA]);
      const renderB = runCli(["render", input, "-o", pdfB]);
      expect(renderA.status, renderA.stderr).toBe(0);
      expect(renderB.status, renderB.stderr).toBe(0);
      const bytesA = readFileSync(pdfA);
      const bytesB = readFileSync(pdfB);
      expect(bytesA.subarray(0, 8).toString("ascii")).toBe("%PDF-1.7");
      expect(bytesA.equals(bytesB)).toBe(true);
      if (entry.file === "tearsheet-letter.ts") {
        const { descriptors, cidFonts } = extractPdfFontNames(bytesA);
        for (const expectedFamily of ["Newsreader", "InstrumentSans", "JetBrainsMono"]) {
          expect(descriptors.some((name) => name.includes(expectedFamily))).toBe(true);
          expect(cidFonts.some((name) => name.includes(expectedFamily))).toBe(true);
        }
      }
    }
  }, 30_000);

  it("triggers all 7 DiagnosticCodes on broken-xray.ts, blocks strict render, and emits debug X-ray PDF", () => {
    const input = resolve(EXAMPLE_DIR, "broken-xray.ts");
    const check = runCli(["check", input, "-f", "json"]);
    expect(check.status, check.stderr).toBe(1);

    const parsed = expectRecord(JSON.parse(check.stdout), "broken-xray check JSON");
    const summary = expectRecord(parsed.summary, "broken-xray summary");
    const diagnosticsByCode = expectRecord(
      summary.diagnosticsByCode,
      "broken-xray diagnosticsByCode",
    );
    expect(summary.canEmitPdf).toBe(false);
    expect(summary.errorCount).toBe(13);
    expect(Object.keys(diagnosticsByCode).toSorted()).toStrictEqual(
      [...DIAGNOSTIC_CODES].toSorted(),
    );

    const outDir = makeTempDir();
    const blockedPath = join(outDir, "blocked.pdf");
    const blocked = runCli(["render", input, "-o", blockedPath]);
    expect(blocked.status).toBe(1);
    expect(blocked.stderr).toContain("EMIT_BLOCKED");
    expect(existsSync(blockedPath)).toBe(false);

    const debugPath = join(outDir, "debug.pdf");
    const debug = runCli(["render", input, "--debug", "-o", debugPath]);
    expect(debug.status, debug.stderr).toBe(0);
    expect(readFileSync(debugPath).subarray(0, 8).toString("ascii")).toBe("%PDF-1.7");
  });
});

describe("examples/meridian-grid-zh E2E showcase", () => {
  it("registers the 3 subsetted Noto CJK SC variable TTF faces with default wght=400", () => {
    const fontFiles = listFontDirFiles(EXAMPLE_ZH_FONTS_DIR, REPO_ROOT);
    expect(fontFiles.map((filePath) => basename(filePath))).toStrictEqual([
      "NotoSansCJKsc-VF.ttf",
      "NotoSansMonoCJKsc-VF.ttf",
      "NotoSerifCJKsc-VF.ttf",
    ]);

    using fonts = loadFonts(fontFiles, { baseDir: REPO_ROOT, bundledLatin: false });
    expect(
      fonts.faces().map((face) => ({
        family: face.family,
        weight: face.weight,
        slant: face.slant,
        axes: face.axes,
      })),
    ).toStrictEqual([
      {
        family: "Noto Sans CJK SC",
        weight: 400,
        slant: "normal",
        axes: [{ tag: "wght", min: 100, default: 400, max: 900 }],
      },
      {
        family: "Noto Sans Mono CJK SC",
        weight: 400,
        slant: "normal",
        axes: [{ tag: "wght", min: 400, default: 400, max: 700 }],
      },
      {
        family: "Noto Serif CJK SC",
        weight: 400,
        slant: "normal",
        axes: [{ tag: "wght", min: 200, default: 400, max: 900 }],
      },
    ]);
  });

  it("checks deck-16x9.ts, brief-4x5.ts, and tearsheet-letter.ts cleanly via --font-dir with zero preset or cross-example imports", () => {
    assertSelfContainedRawExampleDir(EXAMPLE_ZH_DIR);

    const outDir = makeTempDir();
    for (const entry of [
      { file: "deck-16x9.ts", pages: 16 },
      { file: "brief-4x5.ts", pages: 6 },
      { file: "tearsheet-letter.ts", pages: 2 },
    ]) {
      const input = resolve(EXAMPLE_ZH_DIR, entry.file);
      const check = runCli(["check", input, "--font-dir", EXAMPLE_ZH_FONTS_DIR, "-f", "json"]);
      expect(check.status, `${entry.file}: ${check.stderr}`).toBe(0);

      const parsed = expectRecord(JSON.parse(check.stdout), `zh/${entry.file} check JSON`);
      const summary = expectRecord(parsed.summary, `zh/${entry.file} summary`);
      expect(summary.pageCount).toBe(entry.pages);
      expect(summary.errorCount).toBe(0);
      expect(summary.warningCount).toBe(0);
      expect(summary.canEmitPdf).toBe(true);

      if (entry.file === "deck-16x9.ts") {
        const layout = runCli(["check", input, "--font-dir", EXAMPLE_ZH_FONTS_DIR, "-f", "layout"]);
        expect(layout.status, `zh/deck-16x9 layout: ${layout.stderr}`).toBe(0);
        for (const preset of ["stackedHorizontalBars", "scatter", "bubble"]) {
          expect(layout.stdout).toContain(`| ${preset} | plotBox:`);
        }
      }
      if (entry.file === "brief-4x5.ts") {
        const layout = runCli(["check", input, "--font-dir", EXAMPLE_ZH_FONTS_DIR, "-f", "layout"]);
        expect(layout.status, `zh/brief-4x5 layout: ${layout.stderr}`).toBe(0);
        expect(layout.stdout).toContain("| stackedHorizontalBars | plotBox:");
      }

      const pdfA = join(outDir, `${entry.file}.a.pdf`);
      const pdfB = join(outDir, `${entry.file}.b.pdf`);
      const renderA = runCli(["render", input, "--font-dir", EXAMPLE_ZH_FONTS_DIR, "-o", pdfA]);
      const renderB = runCli(["render", input, "--font-dir", EXAMPLE_ZH_FONTS_DIR, "-o", pdfB]);
      expect(renderA.status, `${entry.file} render A: ${renderA.stderr}`).toBe(0);
      expect(renderB.status, `${entry.file} render B: ${renderB.stderr}`).toBe(0);
      const bytesA = readFileSync(pdfA);
      const bytesB = readFileSync(pdfB);
      expect(bytesA.subarray(0, 8).toString("ascii")).toBe("%PDF-1.7");
      expect(bytesA.equals(bytesB)).toBe(true);

      if (entry.file === "tearsheet-letter.ts") {
        const { descriptors, cidFonts } = extractPdfFontNames(bytesA);
        for (const expectedFamily of [
          "Newsreader",
          "InstrumentSans",
          "JetBrainsMono",
          "NotoSansCJK",
          "NotoSerifCJK",
          "NotoSansMonoCJK",
        ]) {
          expect(descriptors.some((name) => name.includes(expectedFamily))).toBe(true);
          expect(cidFonts.some((name) => name.includes(expectedFamily))).toBe(true);
        }
      }
    }

    for (const fileName of [
      "grid-architecture.svg",
      "meridian-mark-light.svg",
      "meridian-mark-dark.svg",
    ]) {
      const pdfBytes = compileStandaloneSvgPdf(
        resolve(EXAMPLE_ZH_DIR, "assets", fileName),
        EXAMPLE_ZH_FONTS_DIR,
      );
      const { descriptors, cidFonts } = extractPdfFontNames(pdfBytes);
      for (const expectedFamily of ["JetBrainsMono", "NotoSansCJK"]) {
        expect(
          descriptors.some((name) => name.includes(expectedFamily)),
          `zh/${fileName}: expected FontDescriptor for ${expectedFamily}, got ${JSON.stringify(descriptors)}`,
        ).toBe(true);
        expect(
          cidFonts.some((name) => name.includes(expectedFamily)),
          `zh/${fileName}: expected CIDFontType2 BaseFont for ${expectedFamily}, got ${JSON.stringify(cidFonts)}`,
        ).toBe(true);
      }
      if (fileName === "grid-architecture.svg") {
        const notoSansSubsets = new Set(descriptors.filter((name) => name.includes("NotoSansCJK")));
        expect(
          notoSansSubsets.size,
          `zh/${fileName}: expected distinct regular and bold variable instances, got ${JSON.stringify([...notoSansSubsets])}`,
        ).toBeGreaterThanOrEqual(2);
      }
    }
  }, 30_000);
});

describe("examples/rpg-character-sheet E2E showcase", () => {
  it("checks and deterministically renders ashen-oath-ledger.ts (3 A4 folios incl. stackedHorizontalBars)", () => {
    const input = resolve(EXAMPLE_RPG_DIR, "ashen-oath-ledger.ts");
    const check = runCli(["check", input, "-f", "json"]);
    expect(check.status, check.stderr).toBe(0);

    const parsed = expectRecord(JSON.parse(check.stdout), "ashen-oath-ledger check JSON");
    const summary = expectRecord(parsed.summary, "ashen-oath-ledger summary");
    expect(summary.pageCount).toBe(3);
    expect(summary.errorCount).toBe(0);
    expect(summary.warningCount).toBe(0);
    expect(summary.canEmitPdf).toBe(true);

    const layout = runCli(["check", input, "-f", "layout"]);
    expect(layout.status, layout.stderr).toBe(0);
    for (const preset of ["multiScenarioLines", "footballField", "stackedHorizontalBars"]) {
      expect(layout.stdout).toContain(`| ${preset} | plotBox:`);
    }

    const outDir = makeTempDir();
    const pdfA = join(outDir, "rpg-a.pdf");
    const pdfB = join(outDir, "rpg-b.pdf");
    const renderA = runCli(["render", input, "-o", pdfA]);
    const renderB = runCli(["render", input, "-o", pdfB]);
    expect(renderA.status, renderA.stderr).toBe(0);
    expect(renderB.status, renderB.stderr).toBe(0);

    const bytesA = readFileSync(pdfA);
    const bytesB = readFileSync(pdfB);
    expect(bytesA.subarray(0, 8).toString("ascii")).toBe("%PDF-1.7");
    expect(bytesA.equals(bytesB)).toBe(true);
  }, 30_000);
});
