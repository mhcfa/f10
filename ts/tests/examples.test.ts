import { spawnSync } from "node:child_process";
import { existsSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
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
  isBuiltDocument,
  page,
  theme,
} from "../src/index.js";
import type { BuiltDocument, DocumentSpec, PageSpec } from "../src/index.js";
import { loadDocumentInput, loadStoryboardInput } from "../src/node/cli/input.js";
import { listFontDirFiles } from "../src/node/fonts.js";
import { compile, loadFonts, savePptx } from "../src/node/index.js";
import { checkVideo, formatSrt, formatVideoAuditText, formatVtt } from "../src/node/video/index.js";
import { openRasterSession } from "../src/video/runtime.js";
import { solveVideoTimeline } from "../src/video/timeline/index.js";
import { assertFaststartMoovBeforeMdat, probeMp4 } from "./helpers/mp4.js";
import { extractPdfPageText } from "./helpers/pdf.js";
import { parseZip } from "./helpers/zip.js";
import type { ParsedZip } from "./helpers/zip.js";

const REPO_ROOT = resolve(dirname(fileURLToPath(import.meta.url)), "../..");
const DIST_BIN_PATH = resolve(REPO_ROOT, "dist/node/bin.js");
const EXAMPLE_DIR = resolve(REPO_ROOT, "examples/meridian-grid");
const EXAMPLE_ZH_DIR = resolve(REPO_ROOT, "examples/meridian-grid-zh");
const EXAMPLE_ZH_FONTS_DIR = resolve(EXAMPLE_ZH_DIR, "fonts");
const EXAMPLE_ORBITAL_DIR = resolve(REPO_ROOT, "examples/orbital-keynote");
const EXAMPLE_MOTION_DIR = resolve(REPO_ROOT, "examples/motion-showcase");
const EXAMPLE_MORPH_DIR = resolve(REPO_ROOT, "examples/morph-showcase");
const EXAMPLE_RPG_DIR = resolve(REPO_ROOT, "examples/rpg-character-sheet");
const EXAMPLE_BOARDING_DIR = resolve(REPO_ROOT, "examples/boarding-pass");
const EXAMPLE_MENUS_DIR = resolve(REPO_ROOT, "examples/restaurant-menus");
const EXAMPLE_YEAR_IN_CHARTS_DIR = resolve(REPO_ROOT, "examples/year-in-charts");
const PT_RE = String.raw`\d+(?:\.\d+)?`;
const PLOT_BOX_RE = String.raw`plotBox: ${PT_RE}x${PT_RE}pt \(L${PT_RE} T${PT_RE} R${PT_RE} B${PT_RE}\)`;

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

function runCli(
  args: readonly string[],
  env?: Readonly<Record<string, string | undefined>>,
): {
  readonly status: number | null;
  readonly stdout: string;
  readonly stderr: string;
} {
  const result = spawnSync(process.execPath, [DIST_BIN_PATH, ...args], {
    cwd: REPO_ROOT,
    ...(env !== undefined ? { env } : {}),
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

function compileStandaloneSvgBytesPdf(svgBytes: Uint8Array, extraFontDir?: string): Uint8Array {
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

function compileStandaloneSvgPdf(svgPath: string, extraFontDir?: string): Uint8Array {
  return compileStandaloneSvgBytesPdf(new Uint8Array(readFileSync(svgPath)), extraFontDir);
}

function assertNativeDiagramPptxSlide(
  zip: ParsedZip,
  slideNum: number,
  expected: {
    readonly straightConnectors: number;
    readonly custGeoms: number;
    readonly expectedTexts: readonly string[];
    readonly expectedTypefaces?: readonly string[];
    readonly forbiddenTypefaces?: readonly string[];
    readonly expectedEaTypefaces?: readonly string[];
    readonly forbiddenEaTypefaces?: readonly string[];
  },
): void {
  const slideXml = zip.readText(`ppt/slides/slide${slideNum}.xml`);
  expect(countMatches(slideXml, /<p:pic\b/g), `slide ${slideNum} must have 0 <p:pic>`).toBe(0);
  expect(
    countMatches(slideXml, /<a:(?:stCxn|endCxn)\b/g),
    `slide ${slideNum} must have 0 connector glue elements`,
  ).toBe(0);

  const cxnSpBlocks = slideXml.match(/<p:cxnSp>[\s\S]*?<\/p:cxnSp>/g) ?? [];
  const spBlocks = slideXml.match(/<p:sp>[\s\S]*?<\/p:sp>/g) ?? [];
  expect(
    cxnSpBlocks.filter((block) => block.includes('prst="straightConnector1"')),
    `slide ${slideNum} unglued straightConnector1 count`,
  ).toHaveLength(expected.straightConnectors);
  expect(
    cxnSpBlocks.every((block) => !block.includes("<a:custGeom")),
    `slide ${slideNum} must never emit <a:custGeom> on <p:cxnSp>`,
  ).toBe(true);
  expect(
    spBlocks.filter((block) => block.includes("<a:custGeom")),
    `slide ${slideNum} <p:sp> <a:custGeom> count`,
  ).toHaveLength(expected.custGeoms);
  expect(countMatches(slideXml, /prst="straightConnector1"/g)).toBe(expected.straightConnectors);
  expect(countMatches(slideXml, /<a:custGeom\b/g)).toBe(expected.custGeoms);

  for (const needle of expected.expectedTexts) {
    expect(slideXml, `slide ${slideNum} missing native diagram text "${needle}"`).toContain(needle);
  }
  for (const typeface of expected.expectedTypefaces ?? []) {
    expect(slideXml, `slide ${slideNum} missing typeface "${typeface}"`).toContain(
      `typeface="${typeface}"`,
    );
  }
  for (const typeface of expected.forbiddenTypefaces ?? []) {
    expect(slideXml, `slide ${slideNum} unexpected typeface "${typeface}"`).not.toContain(
      `typeface="${typeface}"`,
    );
  }
  for (const typeface of expected.expectedEaTypefaces ?? []) {
    expect(slideXml, `slide ${slideNum} missing EA typeface "${typeface}"`).toContain(
      `<a:ea typeface="${typeface}"/>`,
    );
  }
  for (const typeface of expected.forbiddenEaTypefaces ?? []) {
    expect(slideXml, `slide ${slideNum} unexpected EA typeface "${typeface}"`).not.toContain(
      `<a:ea typeface="${typeface}"/>`,
    );
  }
}

function assertNoLegacySvgDiagramArtifacts(dir: string): void {
  const tsFiles = readdirSync(dir)
    .filter((name) => name.endsWith(".ts"))
    .toSorted();
  for (const name of tsFiles) {
    const src = readFileSync(resolve(dir, name), "utf8");
    for (const forbidden of [
      "buildMeridianLandscapeDiagramSvg",
      "buildMeridianPortraitDiagramSvg",
      "encodeUtf8",
      "gridArchitecture",
      "architecturePortrait",
      "assetBytes",
    ]) {
      expect(src, `${name} must not retain legacy SVG diagram token "${forbidden}"`).not.toContain(
        forbidden,
      );
    }
  }
}

function countMatches(haystack: string, pattern: RegExp): number {
  return haystack.match(pattern)?.length ?? 0;
}

function parseRelationshipMap(relsXml: string): ReadonlyMap<string, string> {
  const map = new Map<string, string>();
  for (const tagMatch of relsXml.matchAll(/<Relationship\b[^>]*>/g)) {
    const tag = tagMatch[0];
    const idMatch = /\bId="([^"]+)"/.exec(tag);
    const targetMatch = /\bTarget="([^"]+)"/.exec(tag);
    if (idMatch?.[1] !== undefined && targetMatch?.[1] !== undefined) {
      expect(map.has(idMatch[1]), `duplicate relationship Id ${idMatch[1]}`).toBe(false);
      map.set(idMatch[1], targetMatch[1]);
    }
  }
  return map;
}

function assertValidPptxArchive(
  bytes: Uint8Array,
  expectedSlides: number,
  expectedSizePt: { readonly width: number; readonly height: number },
): ParsedZip {
  const zip = parseZip(bytes);
  for (const requiredPart of [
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
  ]) {
    expect(zip.entries.has(requiredPart), `missing OPC part ${requiredPart}`).toBe(true);
  }

  const contentTypesXml = zip.readText("[Content_Types].xml");
  for (const name of zip.entryNames()) {
    if (name.startsWith("ppt/media/")) {
      const dotIdx = name.lastIndexOf(".");
      expect(dotIdx, `media entry missing extension: ${name}`).toBeGreaterThan(-1);
      const ext = name.slice(dotIdx + 1).toLowerCase();
      expect(
        contentTypesXml,
        `missing [Content_Types].xml Default for media extension .${ext}`,
      ).toMatch(new RegExp(`<Default\\s+Extension="${ext}"\\s+ContentType="[^"]+"\\s*/>`));
    }
  }

  const expectedCx = Math.round(expectedSizePt.width * 12_700);
  const expectedCy = Math.round(expectedSizePt.height * 12_700);
  const presentationXml = zip.readText("ppt/presentation.xml");
  expect(presentationXml).toContain(`<p:sldSz cx="${expectedCx}" cy="${expectedCy}"/>`);

  const presRels = parseRelationshipMap(zip.readText("ppt/_rels/presentation.xml.rels"));
  const declaredSlideTargets: string[] = [];
  for (const match of presentationXml.matchAll(/<p:sldId\b[^>]*\br:id="([^"]+)"[^>]*\/>/g)) {
    const rid = match[1];
    expect(rid).toBeDefined();
    if (rid !== undefined) {
      const target = presRels.get(rid);
      expect(target, `dangling presentation slide r:id="${rid}"`).toBeDefined();
      if (target !== undefined) {
        declaredSlideTargets.push(target);
      }
    }
  }
  const expectedSlideTargets = Array.from(
    { length: expectedSlides },
    (_, idx) => `slides/slide${idx + 1}.xml`,
  );
  expect(declaredSlideTargets).toStrictEqual(expectedSlideTargets);

  const appXml = zip.readText("docProps/app.xml");
  expect(appXml).toContain(`<Slides>${expectedSlides}</Slides>`);

  for (let slideIdx = 1; slideIdx <= expectedSlides; slideIdx += 1) {
    const slidePart = `ppt/slides/slide${slideIdx}.xml`;
    const relsPart = `ppt/slides/_rels/slide${slideIdx}.xml.rels`;
    expect(zip.entries.has(slidePart), `missing ${slidePart}`).toBe(true);
    expect(zip.entries.has(relsPart), `missing ${relsPart}`).toBe(true);
    expect(contentTypesXml).toContain(
      `<Override PartName="/${slidePart}" ContentType="application/vnd.openxmlformats-officedocument.presentationml.slide+xml"/>`,
    );

    const relsXml = zip.readText(relsPart);
    const slideRels = parseRelationshipMap(relsXml);
    expect([...slideRels.values()]).toContain("../slideLayouts/slideLayout1.xml");
    for (const target of slideRels.values()) {
      if (target.startsWith("../media/")) {
        const mediaPath = `ppt/${target.slice(3)}`;
        expect(zip.entries.has(mediaPath), `broken media rel ${mediaPath} in ${relsPart}`).toBe(
          true,
        );
      } else if (/^slide\d+\.xml$/.test(target)) {
        const slideTargetPath = `ppt/slides/${target}`;
        expect(
          zip.entries.has(slideTargetPath),
          `broken slide rel ${slideTargetPath} in ${relsPart}`,
        ).toBe(true);
      }
    }

    const slideXml = zip.readText(slidePart);
    for (const refMatch of slideXml.matchAll(/\br:(?:id|embed)="([^"]+)"/g)) {
      const refId = refMatch[1];
      if (refId !== undefined) {
        expect(slideRels.has(refId), `dangling ${refMatch[0]} in ${slidePart}`).toBe(true);
      }
    }
  }
  expect(zip.entries.has(`ppt/slides/slide${expectedSlides + 1}.xml`)).toBe(false);

  return zip;
}

function readAllSlidesXml(zip: ParsedZip, slideCount: number): string {
  let combined = "";
  for (let slideIdx = 1; slideIdx <= slideCount; slideIdx += 1) {
    combined += zip.readText(`ppt/slides/slide${slideIdx}.xml`);
  }
  return combined;
}

async function loadExampleBuiltDocument(filePath: string): Promise<{
  readonly doc: BuiltDocument;
  readonly baseDir: string;
}> {
  const loaded = await loadDocumentInput(filePath, {
    cwd: REPO_ROOT,
    readStdin: () => Promise.resolve(""),
  });
  if (!isBuiltDocument(loaded.document)) {
    throw new Error(`expected BuiltDocument export from ${filePath}`);
  }
  return { doc: loaded.document, baseDir: loaded.baseDir };
}

function buildUniformSliceDocument(
  doc: BuiltDocument,
  selectPages: (pages: readonly PageSpec[]) => readonly PageSpec[],
): BuiltDocument {
  const spec: DocumentSpec = {
    ...doc.spec,
    pages: selectPages(doc.spec.pages),
  };
  return builtDocument({
    spec,
    ...(doc.assets !== undefined ? { assets: doc.assets } : {}),
    ...(doc.fonts !== undefined ? { fonts: doc.fonts } : {}),
    ...(doc.bundledLatin !== undefined ? { bundledLatin: doc.bundledLatin } : {}),
  });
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
  it("keeps all examples/meridian-grid/*.ts files on raw f10-engine with zero preset, cross-example, or legacy SVG diagram artifacts", () => {
    assertSelfContainedRawExampleDir(EXAMPLE_DIR);
    assertNoLegacySvgDiagramArtifacts(EXAMPLE_DIR);
  });

  it("checks and deterministically renders deck-16x9.ts (20 16:9 pages) to PDF and PPTX", () => {
    const input = resolve(EXAMPLE_DIR, "deck-16x9.ts");
    const check = runCli(["check", input, "-f", "json"]);
    expect(check.status, check.stderr).toBe(0);

    const parsed = expectRecord(JSON.parse(check.stdout), "deck-16x9 check JSON");
    const summary = expectRecord(parsed.summary, "deck-16x9 summary");
    expect(summary.pageCount).toBe(20);
    expect(summary.errorCount).toBe(0);
    expect(summary.warningCount).toBe(0);
    expect(summary.canEmitPdf).toBe(true);

    const layout = runCli(["check", input, "-f", "layout"]);
    expect(layout.status, layout.stderr).toBe(0);
    for (const preset of [
      "timelineBars",
      "stackedTimelineBars",
      "groupedBars",
      "stackedArea",
      "varianceBridge",
      "multiScenarioLines",
    ]) {
      expect(layout.stdout).toMatch(new RegExp(`\\| ${preset} \\| ${PLOT_BOX_RE} \\| y: \\[`));
    }
    for (const preset of [
      "horizontalBars",
      "groupedHorizontalBars",
      "stackedHorizontalBars",
      "footballField",
    ]) {
      expect(layout.stdout).toMatch(new RegExp(`\\| ${preset} \\| ${PLOT_BOX_RE} \\| x: \\[`));
    }
    for (const preset of ["scatter", "bubble"]) {
      expect(layout.stdout).toMatch(
        new RegExp(`\\| ${preset} \\| ${PLOT_BOX_RE} \\| x: \\[[^\\]]+\\] \\| y: \\[`),
      );
    }
    expect(layout.stdout).toMatch(
      new RegExp(
        `\\| pie \\| ${PLOT_BOX_RE} \\| legend: right \\(4r\\) \\| r: ${PT_RE}pt \\| sliceLabels: 4in\\/0out$`,
        "m",
      ),
    );
    expect(layout.stdout).toMatch(
      new RegExp(
        `\\| donut \\| ${PLOT_BOX_RE} \\| r: ${PT_RE}pt \\| sliceLabels: 0in\\/4out$`,
        "m",
      ),
    );
    expect(layout.stdout).toMatch(
      new RegExp(
        `\\| sankey \\| ${PLOT_BOX_RE} \\| stages: 4 \\| nodes: 12 \\| links: 14 \\| colGap: ${PT_RE}pt \\| minNode: ${PT_RE}pt \\| minLabelGap: ${PT_RE}pt \\| displaced: 1\\/12 \\(max ${PT_RE}pt\\)$`,
        "m",
      ),
    );
    expect(layout.stdout).toMatch(
      new RegExp(
        `\\| sankey \\| ${PLOT_BOX_RE} \\| stages: 5 \\| nodes: 13 \\| links: 12 \\| colGap: ${PT_RE}pt \\| minNode: ${PT_RE}pt \\| minLabelGap: ${PT_RE}pt$`,
        "m",
      ),
    );
    expect(layout.stdout).toMatch(
      new RegExp(
        `\\| groupedTreemap \\| ${PLOT_BOX_RE} \\| groups: 3 \\| tiles: 9 \\| groupLabels: 3\\/3 \\| tileLabels: 9\\/9 \\| minTile: ${PT_RE}pt$`,
        "m",
      ),
    );
    expect(layout.stdout).toMatch(
      new RegExp(
        `\\| treemap \\| ${PLOT_BOX_RE} \\| tiles: 7 \\| tileLabels: 7\\/7 \\| minTile: ${PT_RE}pt$`,
        "m",
      ),
    );
    expect(layout.stdout).toMatch(/\| y: \[[^\]]+\] \| y2: \[[^\]]+\]/);
    expect(layout.stdout).toMatch(
      new RegExp(
        `\\| stackedHorizontalBars \\| ${PLOT_BOX_RE} \\| x: \\[[^\\]]+\\] \\| legend: top \\(\\dr\\) \\| segLabels: \\d+\\/\\d+`,
      ),
    );
    expect(layout.stdout).toMatch(
      /`diagram` \(`grid-architecture-diagram`\) \[[^\]]+\] \| connectors: 8 \| anchors: 6$/m,
    );
    expect(layout.stdout).not.toContain("collisions:");
    expect(layout.stdout).toContain("| corridor(12pt) |");
    expect(layout.stdout).toContain("| straight (projected) |");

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

    const deckP19Text = extractPdfPageText(bytesA, 19);
    expect(deckP19Text).toContain("Vertically Integrated Edge Core");
    expect(deckP19Text).toContain("TLS 250 ms sync");
    expect(deckP19Text).toContain("345 kV Step-Up Substation");
    expect(extractPdfPageText(bytesA, 1)).not.toContain("TLS 250 ms sync");

    const deckFonts = extractPdfFontNames(bytesA);
    expect(deckFonts.descriptors.some((name) => name.includes("InstrumentSans"))).toBe(true);
    expect(deckFonts.descriptors.some((name) => name.includes("Newsreader"))).toBe(true);
    expect(deckFonts.descriptors.some((name) => name.includes("JetBrainsMono"))).toBe(false);
    expect(deckFonts.cidFonts.some((name) => name.includes("InstrumentSans"))).toBe(true);
    expect(deckFonts.cidFonts.some((name) => name.includes("Newsreader"))).toBe(true);
    expect(deckFonts.cidFonts.some((name) => name.includes("JetBrainsMono"))).toBe(false);

    const pptxA = join(outDir, "deck-a.pptx");
    const pptxB = join(outDir, "deck-b.pptx");
    const pptxRenderA = runCli(["render", input, "-o", pptxA]);
    const pptxRenderB = runCli(["render", input, "-o", pptxB]);
    expect(pptxRenderA.status, pptxRenderA.stderr).toBe(0);
    expect(pptxRenderB.status, pptxRenderB.stderr).toBe(0);
    expect(pptxRenderA.stdout).toContain(`Wrote PPTX ${pptxA}`);
    expect(pptxRenderA.stdout).toContain("20 slides");
    const pptxBytesA = readFileSync(pptxA);
    const pptxBytesB = readFileSync(pptxB);
    expect(pptxBytesA.equals(pptxBytesB)).toBe(true);
    assertValidPptxArchive(pptxBytesA, 20, { width: 960, height: 540 });
  }, 30_000);

  it("emits deterministic 20-slide 16:9 PPTX from deck-16x9.ts with native Slide 19 diagram, fontMap, and savePptx", async () => {
    const { doc, baseDir } = await loadExampleBuiltDocument(resolve(EXAMPLE_DIR, "deck-16x9.ts"));
    expect(doc.spec.pages).toHaveLength(20);
    expect(doc.assets?.gridArchitecture).toBeUndefined();

    using compiled = compile(doc, { baseDir });
    expect(compiled.diagnostics()).toEqual([]);

    const unmappedA = compiled.emitPptx();
    const unmappedB = compiled.emitPptx();
    expect(Buffer.from(unmappedA).equals(Buffer.from(unmappedB))).toBe(true);

    const unmappedZip = assertValidPptxArchive(unmappedA, 20, { width: 960, height: 540 });
    const unmappedThemeXml = unmappedZip.readText("ppt/theme/theme1.xml");
    const unmappedSlidesXml = readAllSlidesXml(unmappedZip, 20);
    expect(unmappedThemeXml).toContain('typeface="Instrument Sans"');
    expect(unmappedThemeXml).toContain('typeface="Newsreader"');
    expect(unmappedSlidesXml).toContain('typeface="Instrument Sans"');
    expect(unmappedSlidesXml).toContain('typeface="Newsreader"');
    expect(unmappedSlidesXml).not.toContain('typeface="JetBrains Mono"');
    expect(countMatches(unmappedSlidesXml, /<p:grpSp>/g)).toBe(23);
    expect(countMatches(unmappedSlidesXml, /<a:tbl>/g)).toBe(4);
    expect(countMatches(unmappedSlidesXml, /ppaction:\/\/hlinksldjump/g)).toBe(42);
    const unmappedMedia = unmappedZip.entryNames().filter((name) => name.startsWith("ppt/media/"));
    expect(unmappedMedia).toHaveLength(4);
    expect(unmappedMedia.some((name) => name.endsWith(".svg"))).toBe(false);
    expect(unmappedSlidesXml).not.toContain("<asvg:svgBlip");
    assertNativeDiagramPptxSlide(unmappedZip, 19, {
      straightConnectors: 14,
      custGeoms: 2,
      expectedTexts: [
        "Vertically Integrated Edge Core",
        "TLS 250 ms sync",
        "345 kV Step-Up Substation",
      ],
      expectedTypefaces: ["Instrument Sans"],
      forbiddenTypefaces: ["JetBrains Mono"],
    });

    const fontMap = {
      "Instrument Sans": "Calibri",
      Newsreader: "Georgia",
    } as const;
    const mappedBytes = compiled.emitPptx({ fontMap });
    const outDir = makeTempDir();
    const savedPath = join(outDir, "nested-save", "meridian-20.pptx");
    savePptx(compiled, savedPath, { fontMap });
    expect(readFileSync(savedPath).equals(Buffer.from(mappedBytes))).toBe(true);

    const mappedZip = assertValidPptxArchive(mappedBytes, 20, { width: 960, height: 540 });
    const mappedThemeXml = mappedZip.readText("ppt/theme/theme1.xml");
    const mappedSlidesXml = readAllSlidesXml(mappedZip, 20);
    expect(mappedThemeXml).toContain('typeface="Calibri"');
    expect(mappedThemeXml).toContain('typeface="Georgia"');
    expect(mappedThemeXml).not.toContain('typeface="Instrument Sans"');
    expect(mappedThemeXml).not.toContain('typeface="Newsreader"');
    expect(mappedThemeXml).not.toContain('typeface="JetBrains Mono"');

    expect(mappedSlidesXml).toContain('typeface="Calibri"');
    expect(mappedSlidesXml).toContain('typeface="Georgia"');
    expect(mappedSlidesXml).not.toContain('typeface="Instrument Sans"');
    expect(mappedSlidesXml).not.toContain('typeface="Newsreader"');
    expect(mappedSlidesXml).not.toContain('typeface="JetBrains Mono"');
    assertNativeDiagramPptxSlide(mappedZip, 19, {
      straightConnectors: 14,
      custGeoms: 2,
      expectedTexts: [
        "Vertically Integrated Edge Core",
        "TLS 250 ms sync",
        "345 kV Step-Up Substation",
      ],
      expectedTypefaces: ["Calibri"],
      forbiddenTypefaces: ["Instrument Sans", "Newsreader", "JetBrains Mono"],
    });
  }, 30_000);

  it("embeds Instrument Sans CIDFont subsets (zero monospace) for showcase logo SVGs and omits legacy diagram SVG assets", async () => {
    const { doc: deckDoc } = await loadExampleBuiltDocument(resolve(EXAMPLE_DIR, "deck-16x9.ts"));
    const { doc: tearsheetDoc } = await loadExampleBuiltDocument(
      resolve(EXAMPLE_DIR, "tearsheet-letter.ts"),
    );
    expect(deckDoc.assets?.gridArchitecture).toBeUndefined();
    expect(tearsheetDoc.assets?.architecturePortrait).toBeUndefined();

    const svgCases: readonly { readonly label: string; readonly pdfBytes: Uint8Array }[] = [
      {
        label: "meridian-mark-light.svg",
        pdfBytes: compileStandaloneSvgPdf(
          resolve(EXAMPLE_DIR, "assets", "meridian-mark-light.svg"),
        ),
      },
      {
        label: "meridian-mark-dark.svg",
        pdfBytes: compileStandaloneSvgPdf(resolve(EXAMPLE_DIR, "assets", "meridian-mark-dark.svg")),
      },
    ];

    for (const { label, pdfBytes } of svgCases) {
      const { descriptors, cidFonts } = extractPdfFontNames(pdfBytes);
      expect(
        descriptors.some((name) => name.includes("InstrumentSans")),
        `${label}: expected FontDescriptor for InstrumentSans, got ${JSON.stringify(descriptors)}`,
      ).toBe(true);
      expect(
        cidFonts.some((name) => name.includes("InstrumentSans")),
        `${label}: expected CIDFontType2 BaseFont for InstrumentSans, got ${JSON.stringify(cidFonts)}`,
      ).toBe(true);
      expect(
        descriptors.some((name) => name.includes("JetBrainsMono")),
        `${label}: unexpected JetBrainsMono descriptor ${JSON.stringify(descriptors)}`,
      ).toBe(false);
    }
  });

  it("renders brief-4x5.ts (8 pages) and tearsheet-letter.ts (5 pages) cleanly to PDF and PPTX", () => {
    const outDir = makeTempDir();
    for (const entry of [
      {
        file: "brief-4x5.ts",
        pages: 8,
        size: { width: 540, height: 675 },
        charts: 11,
        tables: 1,
        media: 2,
      },
      {
        file: "tearsheet-letter.ts",
        pages: 5,
        size: { width: 612, height: 792 },
        charts: 9,
        tables: 5,
        media: 2,
      },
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
          new RegExp(
            `\\| stackedHorizontalBars \\| ${PLOT_BOX_RE} \\| x: \\[[^\\]]+\\] \\| legend: top \\(1r\\) \\| segLabels: \\d+\\/\\d+`,
          ),
        );
        expect(layout.stdout).toMatch(
          new RegExp(
            `\\| stackedArea \\| ${PLOT_BOX_RE} \\| y: \\[[^\\]]+\\] \\| legend: top \\(1r\\) \\| endLabels: 4 \\(2 displaced, max ${PT_RE}pt\\) \\| minBand: ${PT_RE}pt`,
          ),
        );
        expect(layout.stdout).toMatch(
          new RegExp(
            `\\| sankey \\| ${PLOT_BOX_RE} \\| stages: 4 \\| nodes: 12 \\| links: 14 \\| colGap: ${PT_RE}pt \\| minNode: ${PT_RE}pt \\| minLabelGap: ${PT_RE}pt \\| displaced: 4\\/12 \\(max ${PT_RE}pt\\)$`,
            "m",
          ),
        );
        expect(layout.stdout).toMatch(
          new RegExp(
            `\\| groupedTreemap \\| ${PLOT_BOX_RE} \\| legend: top \\(1r\\) \\| groups: 3 \\| tiles: 7 \\| groupLabels: 3\\/3 \\| tileLabels: 7\\/7 \\| minTile: ${PT_RE}pt$`,
            "m",
          ),
        );
        expect(layout.stdout).toMatch(
          new RegExp(
            `\\| treemap \\| ${PLOT_BOX_RE} \\| tiles: 6 \\| tileLabels: 6\\/6 \\| minTile: ${PT_RE}pt$`,
            "m",
          ),
        );
      }
      if (entry.file === "tearsheet-letter.ts") {
        const layout = runCli(["check", input, "-f", "layout"]);
        expect(layout.status, layout.stderr).toBe(0);
        expect(layout.stdout).toMatch(
          new RegExp(
            `\\| stackedArea \\| ${PLOT_BOX_RE} \\| y: \\[[^\\]]+\\] \\| legend: top \\(1r\\) \\| endLabels: 4 \\| minBand: ${PT_RE}pt`,
          ),
        );
        expect(layout.stdout).toMatch(
          new RegExp(
            `\\| sankey \\| ${PLOT_BOX_RE} \\| stages: 5 \\| nodes: 13 \\| links: 12 \\| colGap: ${PT_RE}pt \\| minNode: ${PT_RE}pt \\| minLabelGap: ${PT_RE}pt$`,
            "m",
          ),
        );
        expect(layout.stdout).toMatch(
          new RegExp(
            `\\| groupedTreemap \\| ${PLOT_BOX_RE} \\| legend: top \\(1r\\) \\| groups: 3 \\| tiles: 9 \\| groupLabels: 3\\/3 \\| tileLabels: 9\\/9 \\(8 full, 1 name-only\\) \\| minTile: ${PT_RE}pt$`,
            "m",
          ),
        );
        expect(layout.stdout).toMatch(
          new RegExp(
            `\\| groupedTreemap \\| ${PLOT_BOX_RE} \\| groups: 3 \\| tiles: 7 \\| groupLabels: 3\\/3 \\| tileLabels: 7\\/7 \\| minTile: ${PT_RE}pt$`,
            "m",
          ),
        );
        expect(layout.stdout).toMatch(
          new RegExp(
            `\\| treemap \\| ${PLOT_BOX_RE} \\| tiles: 6 \\| tileLabels: 6\\/6 \\| minTile: ${PT_RE}pt \\| compact\\(narrow\\)$`,
            "m",
          ),
        );
        expect(layout.stdout).toMatch(
          /`diagram` \(`p5-arch-diagram`\) \[[^\]]+\] \| connectors: 9 \| anchors: 10$/m,
        );
        expect(layout.stdout).not.toContain("collisions:");
        expect(layout.stdout).toContain("| corridor(14pt) |");
        expect(layout.stdout).toContain("| straight (projected) |");
        expect(layout.stdout).toMatch(
          /\[conn 5\] `bus` core\.bottom -> \[gridos\.top@0\.8, fleet\.top@0\.5, om\.top@0\.62\] \| offset=15pt \| [^\n]+ \| 5\/5 segs \| arrows: end=triangle$/m,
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

      const pptxA = join(outDir, `${entry.file}.a.pptx`);
      const pptxB = join(outDir, `${entry.file}.b.pptx`);
      const pptxRenderA = runCli(["render", input, "-o", pptxA]);
      const pptxRenderB = runCli(["render", input, "-o", pptxB]);
      expect(pptxRenderA.status, pptxRenderA.stderr).toBe(0);
      expect(pptxRenderB.status, pptxRenderB.stderr).toBe(0);
      expect(pptxRenderA.stdout).toContain(`Wrote PPTX ${pptxA}`);
      expect(pptxRenderA.stdout).toContain(`${entry.pages} slides`);
      const pptxBytesA = readFileSync(pptxA);
      const pptxBytesB = readFileSync(pptxB);
      expect(pptxBytesA.equals(pptxBytesB)).toBe(true);
      const pptxZip = assertValidPptxArchive(pptxBytesA, entry.pages, entry.size);
      const themeXml = pptxZip.readText("ppt/theme/theme1.xml");
      const slidesXml = readAllSlidesXml(pptxZip, entry.pages);
      expect(countMatches(slidesXml, /<p:grpSp>/g)).toBe(entry.charts);
      expect(countMatches(slidesXml, /<a:tbl>/g)).toBe(entry.tables);
      const mediaEntries = pptxZip.entryNames().filter((name) => name.startsWith("ppt/media/"));
      expect(mediaEntries).toHaveLength(entry.media);
      expect(mediaEntries.some((name) => name.endsWith(".svg"))).toBe(false);
      expect(slidesXml).not.toContain("<asvg:svgBlip");

      if (entry.file === "tearsheet-letter.ts") {
        const tearsheetP5Text = extractPdfPageText(bytesA, 5);
        expect(tearsheetP5Text).toContain("345 kV grid interconnect");

        const { descriptors, cidFonts } = extractPdfFontNames(bytesA);
        for (const expectedFamily of ["Newsreader", "InstrumentSans"]) {
          expect(descriptors.some((name) => name.includes(expectedFamily))).toBe(true);
          expect(cidFonts.some((name) => name.includes(expectedFamily))).toBe(true);
        }
        expect(descriptors.some((name) => name.includes("JetBrainsMono"))).toBe(false);
        expect(cidFonts.some((name) => name.includes("JetBrainsMono"))).toBe(false);

        expect(themeXml).toContain('typeface="Instrument Sans"');
        expect(themeXml).toContain('typeface="Newsreader"');
        expect(slidesXml).toContain('typeface="Instrument Sans"');
        expect(slidesXml).toContain('typeface="Newsreader"');
        expect(slidesXml).not.toContain('typeface="JetBrains Mono"');
        assertNativeDiagramPptxSlide(pptxZip, 5, {
          straightConnectors: 18,
          custGeoms: 3,
          expectedTexts: ["345 kV grid interconnect"],
          expectedTypefaces: ["Instrument Sans"],
          forbiddenTypefaces: ["JetBrains Mono"],
        });

        const mappedPptx = join(outDir, "tearsheet-mapped.pptx");
        const mappedRender = runCli([
          "render",
          input,
          "-o",
          mappedPptx,
          "--font-map",
          "Instrument Sans=Calibri",
          "--font-map",
          "Newsreader=Georgia",
        ]);
        expect(mappedRender.status, mappedRender.stderr).toBe(0);
        const mappedZip = assertValidPptxArchive(readFileSync(mappedPptx), entry.pages, entry.size);
        const mappedThemeXml = mappedZip.readText("ppt/theme/theme1.xml");
        const mappedSlidesXml = readAllSlidesXml(mappedZip, entry.pages);
        expect(mappedThemeXml).toContain('typeface="Calibri"');
        expect(mappedThemeXml).toContain('typeface="Georgia"');
        expect(mappedThemeXml).not.toContain('typeface="Instrument Sans"');
        expect(mappedThemeXml).not.toContain('typeface="Newsreader"');
        expect(mappedThemeXml).not.toContain('typeface="JetBrains Mono"');

        expect(mappedSlidesXml).toContain('typeface="Calibri"');
        expect(mappedSlidesXml).toContain('typeface="Georgia"');
        expect(mappedSlidesXml).not.toContain('typeface="Instrument Sans"');
        expect(mappedSlidesXml).not.toContain('typeface="Newsreader"');
        expect(mappedSlidesXml).not.toContain('typeface="JetBrains Mono"');
        assertNativeDiagramPptxSlide(mappedZip, 5, {
          straightConnectors: 18,
          custGeoms: 3,
          expectedTexts: ["345 kV grid interconnect"],
          expectedTypefaces: ["Calibri"],
          forbiddenTypefaces: ["Instrument Sans", "Newsreader", "JetBrains Mono"],
        });
      }
    }
  }, 30_000);

  it("triggers all 7 hard-error DiagnosticCodes on broken-xray.ts, blocks strict PDF/PPTX render, and emits debug X-ray PDF", () => {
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
    expect(summary.warningCount).toBe(0);
    expect(Object.keys(diagnosticsByCode).toSorted()).toStrictEqual(
      DIAGNOSTIC_CODES.filter((code) => code !== "CONNECTOR_COLLISION").toSorted(),
    );

    const outDir = makeTempDir();
    const blockedPath = join(outDir, "blocked.pdf");
    const blocked = runCli(["render", input, "-o", blockedPath]);
    expect(blocked.status).toBe(1);
    expect(blocked.stderr).toContain("EMIT_BLOCKED");
    expect(existsSync(blockedPath)).toBe(false);

    const blockedPptxDir = join(outDir, "nested-blocked-pptx");
    const blockedPptxPath = join(blockedPptxDir, "blocked.pptx");
    const blockedPptx = runCli(["render", input, "-o", blockedPptxPath]);
    expect(blockedPptx.status).toBe(1);
    expect(blockedPptx.stderr).toContain("EMIT_BLOCKED");
    expect(blockedPptx.stderr).toContain("cannot emit PPTX");
    expect(existsSync(blockedPptxPath)).toBe(false);
    expect(existsSync(blockedPptxDir)).toBe(false);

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

  it("checks and renders deck-16x9.ts, brief-4x5.ts, and tearsheet-letter.ts cleanly with zero CLI font flags (Scenario 8)", async () => {
    assertSelfContainedRawExampleDir(EXAMPLE_ZH_DIR);
    assertNoLegacySvgDiagramArtifacts(EXAMPLE_ZH_DIR);

    const outDir = makeTempDir();
    for (const entry of [
      {
        file: "deck-16x9.ts",
        pages: 20,
        size: { width: 960, height: 540 },
        charts: 23,
        tables: 4,
        media: 4,
      },
      {
        file: "brief-4x5.ts",
        pages: 8,
        size: { width: 540, height: 675 },
        charts: 11,
        tables: 1,
        media: 2,
      },
      {
        file: "tearsheet-letter.ts",
        pages: 5,
        size: { width: 612, height: 792 },
        charts: 9,
        tables: 5,
        media: 2,
      },
    ]) {
      const input = resolve(EXAMPLE_ZH_DIR, entry.file);
      const check = runCli(["check", input, "-f", "json"]);
      expect(check.status, `${entry.file}: ${check.stderr}`).toBe(0);

      const parsed = expectRecord(JSON.parse(check.stdout), `zh/${entry.file} check JSON`);
      const summary = expectRecord(parsed.summary, `zh/${entry.file} summary`);
      expect(summary.pageCount).toBe(entry.pages);
      expect(summary.errorCount).toBe(0);
      expect(summary.warningCount).toBe(0);
      expect(summary.canEmitPdf).toBe(true);
      expect(parsed.diagnostics).toEqual([]);

      if (entry.file === "deck-16x9.ts") {
        const layout = runCli(["check", input, "-f", "layout"]);
        expect(layout.status, `zh/deck-16x9 layout: ${layout.stderr}`).toBe(0);
        for (const preset of [
          "stackedArea",
          "stackedHorizontalBars",
          "pie",
          "donut",
          "sankey",
          "groupedTreemap",
          "treemap",
          "scatter",
          "bubble",
        ]) {
          expect(layout.stdout).toContain(`| ${preset} | plotBox:`);
        }
        expect(layout.stdout).toMatch(
          new RegExp(
            `\\| pie \\| ${PLOT_BOX_RE} \\| legend: right \\(4r\\) \\| r: ${PT_RE}pt \\| sliceLabels: 4in\\/0out$`,
            "m",
          ),
        );
        expect(layout.stdout).toMatch(
          new RegExp(
            `\\| donut \\| ${PLOT_BOX_RE} \\| r: ${PT_RE}pt \\| sliceLabels: 0in\\/4out$`,
            "m",
          ),
        );
        expect(layout.stdout).toMatch(
          new RegExp(
            `\\| sankey \\| ${PLOT_BOX_RE} \\| stages: 4 \\| nodes: 12 \\| links: 14 \\| colGap: ${PT_RE}pt \\| minNode: ${PT_RE}pt \\| minLabelGap: ${PT_RE}pt \\| displaced: 1\\/12 \\(max ${PT_RE}pt\\)$`,
            "m",
          ),
        );
        expect(layout.stdout).toMatch(
          new RegExp(
            `\\| sankey \\| ${PLOT_BOX_RE} \\| stages: 5 \\| nodes: 13 \\| links: 12 \\| colGap: ${PT_RE}pt \\| minNode: ${PT_RE}pt \\| minLabelGap: ${PT_RE}pt$`,
            "m",
          ),
        );
        expect(layout.stdout).toMatch(
          new RegExp(
            `\\| groupedTreemap \\| ${PLOT_BOX_RE} \\| groups: 3 \\| tiles: 9 \\| groupLabels: 3\\/3 \\| tileLabels: 9\\/9 \\| minTile: ${PT_RE}pt$`,
            "m",
          ),
        );
        expect(layout.stdout).toMatch(
          new RegExp(
            `\\| treemap \\| ${PLOT_BOX_RE} \\| tiles: 7 \\| tileLabels: 7\\/7 \\| minTile: ${PT_RE}pt$`,
            "m",
          ),
        );
        expect(layout.stdout).toMatch(
          /`diagram` \(`grid-architecture-diagram`\) \[[^\]]+\] \| connectors: 8 \| anchors: 6$/m,
        );
        expect(layout.stdout).not.toContain("collisions:");
        expect(layout.stdout).toContain("| corridor(12pt) |");
        expect(layout.stdout).toContain("| straight (projected) |");
      }
      if (entry.file === "brief-4x5.ts") {
        const layout = runCli(["check", input, "-f", "layout"]);
        expect(layout.status, `zh/brief-4x5 layout: ${layout.stderr}`).toBe(0);
        expect(layout.stdout).toContain("| stackedHorizontalBars | plotBox:");
        expect(layout.stdout).toContain("| stackedArea | plotBox:");
        expect(layout.stdout).toMatch(
          new RegExp(
            `\\| sankey \\| ${PLOT_BOX_RE} \\| stages: 4 \\| nodes: 12 \\| links: 14 \\| colGap: ${PT_RE}pt \\| minNode: ${PT_RE}pt \\| minLabelGap: ${PT_RE}pt \\| displaced: 3\\/12 \\(max ${PT_RE}pt\\)$`,
            "m",
          ),
        );
        expect(layout.stdout).toMatch(
          new RegExp(
            `\\| groupedTreemap \\| ${PLOT_BOX_RE} \\| legend: top \\(1r\\) \\| groups: 3 \\| tiles: 7 \\| groupLabels: 3\\/3 \\| tileLabels: 7\\/7 \\| minTile: ${PT_RE}pt$`,
            "m",
          ),
        );
        expect(layout.stdout).toMatch(
          new RegExp(
            `\\| treemap \\| ${PLOT_BOX_RE} \\| tiles: 6 \\| tileLabels: 6\\/6 \\| minTile: ${PT_RE}pt$`,
            "m",
          ),
        );
      }
      if (entry.file === "tearsheet-letter.ts") {
        const layout = runCli(["check", input, "-f", "layout"]);
        expect(layout.status, `zh/tearsheet-letter layout: ${layout.stderr}`).toBe(0);
        expect(layout.stdout).toContain("| stackedArea | plotBox:");
        expect(layout.stdout).toMatch(
          new RegExp(
            `\\| sankey \\| ${PLOT_BOX_RE} \\| stages: 5 \\| nodes: 13 \\| links: 12 \\| colGap: ${PT_RE}pt \\| minNode: ${PT_RE}pt \\| minLabelGap: ${PT_RE}pt$`,
            "m",
          ),
        );
        expect(layout.stdout).toMatch(
          new RegExp(
            `\\| groupedTreemap \\| ${PLOT_BOX_RE} \\| legend: top \\(1r\\) \\| groups: 3 \\| tiles: 9 \\| groupLabels: 3\\/3 \\| tileLabels: 9\\/9 \\(8 full, 1 name-only\\) \\| minTile: ${PT_RE}pt$`,
            "m",
          ),
        );
        expect(layout.stdout).toMatch(
          new RegExp(
            `\\| groupedTreemap \\| ${PLOT_BOX_RE} \\| groups: 3 \\| tiles: 7 \\| groupLabels: 3\\/3 \\| tileLabels: 7\\/7 \\| minTile: ${PT_RE}pt$`,
            "m",
          ),
        );
        expect(layout.stdout).toMatch(
          new RegExp(
            `\\| treemap \\| ${PLOT_BOX_RE} \\| tiles: 6 \\| tileLabels: 6\\/6 \\| minTile: ${PT_RE}pt \\| compact\\(narrow\\)$`,
            "m",
          ),
        );
        expect(layout.stdout).toMatch(
          /`diagram` \(`p5-arch-diagram`\) \[[^\]]+\] \| connectors: 9 \| anchors: 10$/m,
        );
        expect(layout.stdout).not.toContain("collisions:");
        expect(layout.stdout).toContain("| corridor(14pt) |");
        expect(layout.stdout).toContain("| straight (projected) |");
        expect(layout.stdout).toMatch(
          /\[conn 5\] `bus` core\.bottom -> \[gridos\.top@0\.8, fleet\.top@0\.5, om\.top@0\.62\] \| offset=15pt \| [^\n]+ \| 5\/5 segs \| arrows: end=triangle$/m,
        );
      }

      const pdfA = join(outDir, `${entry.file}.a.pdf`);
      const pdfB = join(outDir, `${entry.file}.b.pdf`);
      const renderA = runCli(["render", input, "-o", pdfA]);
      const renderB = runCli(["render", input, "-o", pdfB]);
      expect(renderA.status, `${entry.file} render A: ${renderA.stderr}`).toBe(0);
      expect(renderB.status, `${entry.file} render B: ${renderB.stderr}`).toBe(0);
      const bytesA = readFileSync(pdfA);
      const bytesB = readFileSync(pdfB);
      expect(bytesA.subarray(0, 8).toString("ascii")).toBe("%PDF-1.7");
      expect(bytesA.equals(bytesB)).toBe(true);

      const pptxA = join(outDir, `${entry.file}.a.pptx`);
      const pptxB = join(outDir, `${entry.file}.b.pptx`);
      const pptxRenderA = runCli(["render", input, "-o", pptxA]);
      const pptxRenderB = runCli(["render", input, "-o", pptxB]);
      expect(pptxRenderA.status, `zh/${entry.file} pptx A: ${pptxRenderA.stderr}`).toBe(0);
      expect(pptxRenderB.status, `zh/${entry.file} pptx B: ${pptxRenderB.stderr}`).toBe(0);
      expect(pptxRenderA.stdout).toContain(`Wrote PPTX ${pptxA}`);
      expect(pptxRenderA.stdout).toContain(`${entry.pages} slides`);
      const pptxBytesA = readFileSync(pptxA);
      const pptxBytesB = readFileSync(pptxB);
      expect(pptxBytesA.equals(pptxBytesB)).toBe(true);
      const pptxZip = assertValidPptxArchive(pptxBytesA, entry.pages, entry.size);
      const slidesXml = readAllSlidesXml(pptxZip, entry.pages);
      expect(slidesXml).toContain('<a:ea typeface="Noto Sans CJK SC"/>');
      expect(slidesXml).toContain('<a:ea typeface="Noto Serif CJK SC"/>');
      expect(countMatches(slidesXml, /<p:grpSp>/g)).toBe(entry.charts);
      expect(countMatches(slidesXml, /<a:tbl>/g)).toBe(entry.tables);
      const mediaEntries = pptxZip.entryNames().filter((name) => name.startsWith("ppt/media/"));
      expect(mediaEntries).toHaveLength(entry.media);
      expect(mediaEntries.some((name) => name.endsWith(".svg"))).toBe(false);
      expect(slidesXml).not.toContain("<asvg:svgBlip");

      if (entry.file === "deck-16x9.ts" || entry.file === "tearsheet-letter.ts") {
        const { descriptors, cidFonts } = extractPdfFontNames(bytesA);
        for (const expectedFamily of [
          "Newsreader",
          "InstrumentSans",
          "NotoSansCJK",
          "NotoSerifCJK",
        ]) {
          expect(
            descriptors.some((name) => name.includes(expectedFamily)),
            `zh/${entry.file}: expected FontDescriptor for ${expectedFamily}`,
          ).toBe(true);
          expect(
            cidFonts.some((name) => name.includes(expectedFamily)),
            `zh/${entry.file}: expected CIDFontType2 for ${expectedFamily}`,
          ).toBe(true);
        }
        const notoSansSubsets = new Set(descriptors.filter((name) => name.includes("NotoSansCJK")));
        expect(
          notoSansSubsets.size,
          `zh/${entry.file}: expected distinct regular and bold NotoSansCJK variable subsets, got ${JSON.stringify([...notoSansSubsets])}`,
        ).toBeGreaterThanOrEqual(2);
        expect(descriptors.some((name) => name.includes("JetBrainsMono"))).toBe(false);
        expect(descriptors.some((name) => name.includes("NotoSansMonoCJK"))).toBe(false);
      }

      if (entry.file === "deck-16x9.ts") {
        const zhDeckP19Text = extractPdfPageText(bytesA, 19);
        expect(zhDeckP19Text).toContain("垂直整合硬件与边缘控制中枢");
        expect(zhDeckP19Text).toContain("345 kV 升压变电站与双向交直流输电母线");
        assertNativeDiagramPptxSlide(pptxZip, 19, {
          straightConnectors: 14,
          custGeoms: 2,
          expectedTexts: ["垂直整合硬件与边缘控制中枢", "345 kV 升压变电站与双向交直流输电母线"],
          expectedTypefaces: ["Instrument Sans"],
          forbiddenTypefaces: ["JetBrains Mono"],
          expectedEaTypefaces: ["Noto Sans CJK SC"],
          forbiddenEaTypefaces: ["Noto Sans Mono CJK SC"],
        });
      }

      if (entry.file === "tearsheet-letter.ts") {
        const zhTearsheetP5Text = extractPdfPageText(bytesA, 5);
        expect(zhTearsheetP5Text).toContain("345 kV 升压并网互联");
        assertNativeDiagramPptxSlide(pptxZip, 5, {
          straightConnectors: 18,
          custGeoms: 3,
          expectedTexts: ["345 kV 升压并网互联"],
          expectedTypefaces: ["Instrument Sans"],
          forbiddenTypefaces: ["JetBrains Mono"],
          expectedEaTypefaces: ["Noto Sans CJK SC"],
          forbiddenEaTypefaces: ["Noto Sans Mono CJK SC"],
        });

        const mappedPptx = join(outDir, "zh-tearsheet-mapped.pptx");
        const mappedRender = runCli([
          "render",
          input,
          "-o",
          mappedPptx,
          "--font-map",
          "Instrument Sans=Calibri",
          "--font-map",
          "Newsreader=Georgia",
          "--font-map",
          "Noto Sans CJK SC=Microsoft YaHei",
          "--font-map",
          "Noto Serif CJK SC=SimSun",
        ]);
        expect(mappedRender.status, mappedRender.stderr).toBe(0);
        const mappedZip = assertValidPptxArchive(readFileSync(mappedPptx), entry.pages, entry.size);
        const mappedSlidesXml = readAllSlidesXml(mappedZip, entry.pages);
        expect(mappedSlidesXml).toContain('typeface="Calibri"');
        expect(mappedSlidesXml).toContain('<a:ea typeface="Microsoft YaHei"/>');
        expect(mappedSlidesXml).toContain('<a:ea typeface="SimSun"/>');
        expect(mappedSlidesXml).not.toContain('typeface="Instrument Sans"');
        expect(mappedSlidesXml).not.toContain('typeface="Newsreader"');
        expect(mappedSlidesXml).not.toContain('typeface="Noto Sans CJK SC"');
        expect(mappedSlidesXml).not.toContain('typeface="Noto Serif CJK SC"');
        assertNativeDiagramPptxSlide(mappedZip, 5, {
          straightConnectors: 18,
          custGeoms: 3,
          expectedTexts: ["345 kV 升压并网互联"],
          expectedTypefaces: ["Calibri"],
          forbiddenTypefaces: ["Instrument Sans", "Newsreader", "JetBrains Mono"],
          expectedEaTypefaces: ["Microsoft YaHei"],
          forbiddenEaTypefaces: ["Noto Sans CJK SC", "Noto Sans Mono CJK SC"],
        });
      }
    }

    for (const fileName of ["meridian-mark-light.svg", "meridian-mark-dark.svg"]) {
      const pdfBytes = compileStandaloneSvgPdf(
        resolve(EXAMPLE_ZH_DIR, "assets", fileName),
        EXAMPLE_ZH_FONTS_DIR,
      );
      const { descriptors, cidFonts } = extractPdfFontNames(pdfBytes);
      for (const expectedFamily of ["InstrumentSans", "NotoSansCJK"]) {
        expect(
          descriptors.some((name) => name.includes(expectedFamily)),
          `zh/${fileName}: expected FontDescriptor for ${expectedFamily}, got ${JSON.stringify(descriptors)}`,
        ).toBe(true);
        expect(
          cidFonts.some((name) => name.includes(expectedFamily)),
          `zh/${fileName}: expected CIDFontType2 BaseFont for ${expectedFamily}, got ${JSON.stringify(cidFonts)}`,
        ).toBe(true);
      }
      expect(descriptors.some((name) => name.includes("JetBrainsMono"))).toBe(false);
      expect(descriptors.some((name) => name.includes("NotoSansMonoCJK"))).toBe(false);
    }

    const { doc: zhDeckDoc } = await loadExampleBuiltDocument(
      resolve(EXAMPLE_ZH_DIR, "deck-16x9.ts"),
    );
    const { doc: zhTearsheetDoc } = await loadExampleBuiltDocument(
      resolve(EXAMPLE_ZH_DIR, "tearsheet-letter.ts"),
    );
    expect(zhDeckDoc.assets?.gridArchitecture).toBeUndefined();
    expect(zhTearsheetDoc.assets?.architecturePortrait).toBeUndefined();
  }, 30_000);

  it("emits deterministic 20-slide 16:9 CJK PPTX from deck-16x9.ts with native Slide 19 diagram and fontMap", async () => {
    const { doc, baseDir } = await loadExampleBuiltDocument(
      resolve(EXAMPLE_ZH_DIR, "deck-16x9.ts"),
    );
    expect(doc.spec.pages).toHaveLength(20);
    expect(doc.assets?.gridArchitecture).toBeUndefined();

    using compiled = compile(doc, { baseDir });
    expect(compiled.diagnostics()).toEqual([]);

    const unmappedA = compiled.emitPptx();
    const unmappedB = compiled.emitPptx();
    expect(Buffer.from(unmappedA).equals(Buffer.from(unmappedB))).toBe(true);
    const unmappedZip = assertValidPptxArchive(unmappedA, 20, { width: 960, height: 540 });
    const unmappedThemeXml = unmappedZip.readText("ppt/theme/theme1.xml");
    const unmappedSlidesXml = readAllSlidesXml(unmappedZip, 20);
    expect(unmappedThemeXml).toContain('typeface="Instrument Sans"');
    expect(unmappedThemeXml).toContain('typeface="Newsreader"');
    expect(unmappedSlidesXml).toContain('<a:ea typeface="Noto Sans CJK SC"/>');
    expect(unmappedSlidesXml).toContain('<a:ea typeface="Noto Serif CJK SC"/>');
    expect(unmappedSlidesXml).not.toContain('typeface="JetBrains Mono"');
    expect(unmappedSlidesXml).not.toContain('typeface="Noto Sans Mono CJK SC"');
    expect(countMatches(unmappedSlidesXml, /<p:grpSp>/g)).toBe(23);
    expect(countMatches(unmappedSlidesXml, /<a:tbl>/g)).toBe(4);
    expect(countMatches(unmappedSlidesXml, /ppaction:\/\/hlinksldjump/g)).toBe(42);
    const unmappedMedia = unmappedZip.entryNames().filter((name) => name.startsWith("ppt/media/"));
    expect(unmappedMedia).toHaveLength(4);
    expect(unmappedMedia.some((name) => name.endsWith(".svg"))).toBe(false);
    expect(unmappedSlidesXml).not.toContain("<asvg:svgBlip");
    assertNativeDiagramPptxSlide(unmappedZip, 19, {
      straightConnectors: 14,
      custGeoms: 2,
      expectedTexts: ["垂直整合硬件与边缘控制中枢", "345 kV 升压变电站与双向交直流输电母线"],
      expectedTypefaces: ["Instrument Sans"],
      forbiddenTypefaces: ["JetBrains Mono"],
      expectedEaTypefaces: ["Noto Sans CJK SC"],
      forbiddenEaTypefaces: ["Noto Sans Mono CJK SC"],
    });

    const mappedBytes = compiled.emitPptx({
      fontMap: {
        "Instrument Sans": "Calibri",
        Newsreader: "Georgia",
        "Noto Sans CJK SC": "Microsoft YaHei",
        "Noto Serif CJK SC": "SimSun",
      },
    });
    const mappedZip = assertValidPptxArchive(mappedBytes, 20, { width: 960, height: 540 });
    const mappedThemeXml = mappedZip.readText("ppt/theme/theme1.xml");
    const mappedSlidesXml = readAllSlidesXml(mappedZip, 20);
    expect(mappedThemeXml).toContain('typeface="Calibri"');
    expect(mappedThemeXml).toContain('typeface="Georgia"');
    expect(mappedThemeXml).not.toContain('typeface="Instrument Sans"');
    expect(mappedThemeXml).not.toContain('typeface="Newsreader"');

    expect(mappedSlidesXml).toContain('typeface="Calibri"');
    expect(mappedSlidesXml).toContain('<a:ea typeface="Microsoft YaHei"/>');
    expect(mappedSlidesXml).toContain('<a:ea typeface="SimSun"/>');
    expect(mappedSlidesXml).not.toContain('typeface="Instrument Sans"');
    expect(mappedSlidesXml).not.toContain('typeface="Newsreader"');
    expect(mappedSlidesXml).not.toContain('typeface="Noto Sans CJK SC"');
    expect(mappedSlidesXml).not.toContain('typeface="Noto Serif CJK SC"');
    expect(mappedSlidesXml).not.toContain('typeface="Noto Sans Mono CJK SC"');
    assertNativeDiagramPptxSlide(mappedZip, 19, {
      straightConnectors: 14,
      custGeoms: 2,
      expectedTexts: ["垂直整合硬件与边缘控制中枢", "345 kV 升压变电站与双向交直流输电母线"],
      expectedTypefaces: ["Calibri"],
      forbiddenTypefaces: ["Instrument Sans", "Newsreader", "JetBrains Mono"],
      expectedEaTypefaces: ["Microsoft YaHei"],
      forbiddenEaTypefaces: ["Noto Sans CJK SC", "Noto Sans Mono CJK SC"],
    });
  }, 30_000);
});

describe("examples/rpg-character-sheet E2E showcase", () => {
  it("checks and deterministically renders ashen-oath-ledger.ts (3 A4 folios) to PDF and PPTX", () => {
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

    const pptxA = join(outDir, "rpg-a.pptx");
    const pptxB = join(outDir, "rpg-b.pptx");
    const pptxRenderA = runCli(["render", input, "-o", pptxA]);
    const pptxRenderB = runCli(["render", input, "-o", pptxB]);
    expect(pptxRenderA.status, pptxRenderA.stderr).toBe(0);
    expect(pptxRenderB.status, pptxRenderB.stderr).toBe(0);
    expect(pptxRenderA.stdout).toContain(`Wrote PPTX ${pptxA}`);
    expect(pptxRenderA.stdout).toContain("3 slides");
    const pptxBytesA = readFileSync(pptxA);
    const pptxBytesB = readFileSync(pptxB);
    expect(pptxBytesA.equals(pptxBytesB)).toBe(true);

    const pptxZip = assertValidPptxArchive(pptxBytesA, 3, { width: 595.28, height: 841.89 });
    const slidesXml = readAllSlidesXml(pptxZip, 3);
    const mediaEntries = pptxZip.entryNames().filter((name) => name.startsWith("ppt/media/"));
    expect(mediaEntries.filter((name) => name.endsWith(".svg"))).toHaveLength(15);
    expect(mediaEntries.filter((name) => name.endsWith("_fallback.png"))).toHaveLength(15);
    expect(countMatches(slidesXml, /<asvg:svgBlip\b/g)).toBe(34);
    expect(countMatches(slidesXml, /<p:grpSp>/g)).toBe(4);
    expect(countMatches(slidesXml, /<a:tbl>/g)).toBe(6);
    expect(countMatches(slidesXml, /ppaction:\/\/hlinksldjump/g)).toBe(6);
  }, 30_000);
});

describe("examples/restaurant-menus E2E showcase", () => {
  it("checks and renders dim-sum-sheet-zh.ts cleanly with zero CLI font flags (Scenario 8)", () => {
    const input = resolve(EXAMPLE_MENUS_DIR, "dim-sum-sheet-zh.ts");
    const check = runCli(["check", input, "-f", "json"]);
    expect(check.status, check.stderr).toBe(0);
    const parsed = expectRecord(JSON.parse(check.stdout), "dim-sum-sheet-zh check JSON");
    const summary = expectRecord(parsed.summary, "dim-sum-sheet-zh summary");
    expect(summary.pageCount).toBe(1);
    expect(summary.errorCount).toBe(0);
    expect(summary.warningCount).toBe(0);
    expect(summary.canEmitPdf).toBe(true);
    expect(parsed.diagnostics).toEqual([]);

    const outDir = makeTempDir();
    const pdfA = join(outDir, "dim-sum-a.pdf");
    const pdfB = join(outDir, "dim-sum-b.pdf");
    expect(runCli(["render", input, "-o", pdfA]).status).toBe(0);
    expect(runCli(["render", input, "-o", pdfB]).status).toBe(0);
    const bytesA = readFileSync(pdfA);
    const bytesB = readFileSync(pdfB);
    expect(bytesA.subarray(0, 8).toString("ascii")).toBe("%PDF-1.7");
    expect(bytesA.equals(bytesB)).toBe(true);
  }, 30_000);
});

describe("examples/boarding-pass E2E showcase", () => {
  it("checks and renders boarding-pass-ar.ts with zero CLI font flags, rejects mixed-size PPTX, and emits deterministic 2-slide RTL PPTX on uniform passes (Scenario 8)", async () => {
    const input = resolve(EXAMPLE_BOARDING_DIR, "boarding-pass-ar.ts");
    const outDir = makeTempDir();

    const check = runCli(["check", input, "-f", "json"]);
    expect(check.status, check.stderr).toBe(0);
    const checkJson = expectRecord(JSON.parse(check.stdout), "boarding-pass-ar check JSON");
    const checkSummary = expectRecord(checkJson.summary, "boarding-pass-ar summary");
    expect(checkSummary.pageCount).toBe(3);
    expect(checkSummary.errorCount).toBe(0);
    expect(checkSummary.warningCount).toBe(0);
    expect(checkJson.diagnostics).toEqual([]);

    const pdfOut = join(outDir, "boarding-pass-ar.pdf");
    const pdfRender = runCli(["render", input, "-o", pdfOut]);
    expect(pdfRender.status, pdfRender.stderr).toBe(0);
    expect(readFileSync(pdfOut).subarray(0, 8).toString("ascii")).toBe("%PDF-1.7");

    const blockedDir = join(outDir, "mixed-boarding");
    const blockedPptx = join(blockedDir, "boarding.pptx");
    const mixed = runCli(["render", input, "-o", blockedPptx]);
    expect(mixed.status).toBe(2);
    expect(mixed.stderr).toContain("PPTX_EMIT_FAILED");
    expect(mixed.stderr).toContain("page 3");
    expect(existsSync(blockedPptx)).toBe(false);
    expect(existsSync(blockedDir)).toBe(false);

    const { doc, baseDir } = await loadExampleBuiltDocument(input);
    const uniformPasses = buildUniformSliceDocument(doc, (pages) => pages.slice(0, 2));
    expect(uniformPasses.spec.pages).toHaveLength(2);
    expect(uniformPasses.fonts).toEqual(doc.fonts);

    using compiled = compile(uniformPasses, { baseDir });
    expect(compiled.diagnostics()).toEqual([]);

    const pptxA = compiled.emitPptx();
    const pptxB = compiled.emitPptx();
    expect(Buffer.from(pptxA).equals(Buffer.from(pptxB))).toBe(true);

    const zip = assertValidPptxArchive(pptxA, 2, { width: 576, height: 234 });
    const slidesXml = readAllSlidesXml(zip, 2);
    expect(slidesXml).toContain('rtl="1"');
    expect(slidesXml).toContain('<a:cs typeface="Noto Kufi Arabic"/>');
    expect(slidesXml).toContain('<a:cs typeface="Noto Sans Arabic"/>');
    expect(countMatches(slidesXml, /<asvg:svgBlip\b/g)).toBe(16);
  }, 30_000);
});

describe("examples/orbital-keynote E2E showcase", () => {
  it("compiles slides.ts deterministically to PDF and editable PPTX (6 dual-theme 16:9 slides)", () => {
    const input = resolve(EXAMPLE_ORBITAL_DIR, "slides.ts");
    const check = runCli(["check", input, "-f", "json"]);
    expect(check.status, check.stderr).toBe(0);

    const parsed = expectRecord(JSON.parse(check.stdout), "orbital-keynote check JSON");
    const summary = expectRecord(parsed.summary, "orbital-keynote summary");
    expect(summary.pageCount).toBe(6);
    expect(summary.errorCount).toBe(0);
    expect(summary.warningCount).toBe(0);
    expect(summary.canEmitPdf).toBe(true);

    const layout = runCli(["check", input, "-f", "layout"]);
    expect(layout.status, layout.stderr).toBe(0);
    for (const preset of [
      "multiScenarioLines",
      "donut",
      "sankey",
      "varianceBridge",
      "footballField",
    ]) {
      expect(layout.stdout).toContain(`| ${preset} | plotBox:`);
    }

    const outDir = makeTempDir();
    const pdfA = join(outDir, "orbital-a.pdf");
    const pdfB = join(outDir, "orbital-b.pdf");
    expect(runCli(["render", input, "-o", pdfA]).status).toBe(0);
    expect(runCli(["render", input, "-o", pdfB]).status).toBe(0);
    const pdfBytesA = readFileSync(pdfA);
    const pdfBytesB = readFileSync(pdfB);
    expect(pdfBytesA.subarray(0, 8).toString("ascii")).toBe("%PDF-1.7");
    expect(pdfBytesA.equals(pdfBytesB)).toBe(true);

    const pptxA = join(outDir, "orbital-a.pptx");
    const pptxB = join(outDir, "orbital-b.pptx");
    const pptxRenderA = runCli(["render", input, "-o", pptxA]);
    const pptxRenderB = runCli(["render", input, "-o", pptxB]);
    expect(pptxRenderA.status, pptxRenderA.stderr).toBe(0);
    expect(pptxRenderB.status, pptxRenderB.stderr).toBe(0);
    const pptxBytesA = readFileSync(pptxA);
    const pptxBytesB = readFileSync(pptxB);
    expect(pptxBytesA.equals(pptxBytesB)).toBe(true);

    const pptxZip = assertValidPptxArchive(pptxBytesA, 6, { width: 960, height: 540 });
    const slidesXml = readAllSlidesXml(pptxZip, 6);
    const mediaEntries = pptxZip.entryNames().filter((name) => name.startsWith("ppt/media/"));
    expect(mediaEntries.filter((name) => name.endsWith(".svg"))).toHaveLength(3);
    expect(mediaEntries.filter((name) => name.endsWith("_fallback.png"))).toHaveLength(3);
    expect(countMatches(slidesXml, /<p:grpSp>/g)).toBe(5);
    expect(countMatches(slidesXml, /<a:tbl>/g)).toBe(1);
    const slide5Xml = pptxZip.readText("ppt/slides/slide5.xml");
    expect(countMatches(slide5Xml, /<a:(?:stCxn|endCxn)\b/g)).toBe(0);
    expect(slide5Xml).toContain('prst="straightConnector1"');
    expect(slide5Xml).toContain("<a:custGeom");
    expect(slide5Xml).toContain("Vela Photonic Switch Core");
  }, 30_000);

  it("audits, solves, and renders the 6-scene 16:9 kinetic keynote across all 7 actions and transitions", async () => {
    const slidesPath = resolve(EXAMPLE_ORBITAL_DIR, "slides.ts");
    const storyboardPath = resolve(EXAMPLE_ORBITAL_DIR, "storyboard.ts");
    const io = {
      cwd: REPO_ROOT,
      readStdin: () => Promise.resolve(""),
    };

    const { doc, baseDir } = await loadExampleBuiltDocument(slidesPath);
    const { storyboard } = await loadStoryboardInput(storyboardPath, io);

    // Exercises all 6 scenes, 13 beats, all 7 motion actions, all 3 transitions, and all 3 emphasis styles.
    expect(storyboard.scenes.map((sc) => sc.pageId)).toEqual([
      "cover",
      "trajectory",
      "energy-flow",
      "economics",
      "architecture",
      "roadmap",
    ]);
    expect(storyboard.scenes.flatMap((sc) => sc.beats)).toHaveLength(13);

    const allActions = storyboard.scenes.flatMap((sc) => sc.beats.flatMap((b) => b.actions ?? []));
    expect([...new Set(allActions.map((a) => a.effect))].toSorted()).toEqual([
      "draw",
      "emphasisBox",
      "highlight",
      "reveal",
      "revealChart",
      "revealRows",
      "zoom",
    ]);
    expect(
      [
        ...new Set(
          storyboard.scenes.map((sc) =>
            typeof sc.transition === "string" ? sc.transition : (sc.transition?.type ?? "cut"),
          ),
        ),
      ].toSorted(),
    ).toEqual(["cut", "fade", "slide"]);
    expect(
      new Set(allActions.filter((a) => a.effect === "emphasisBox").map((a) => a.style ?? "box")),
    ).toEqual(new Set(["box", "underline", "wash"]));

    // Exercises whole-SVG draw + svgElement draw (both fillModes & orders), reveal, highlight, emphasisBox, zoom.
    const svgDrawActions = allActions
      .filter((a) => a.effect === "draw")
      .filter((a) => {
        const targets = a.targets ?? (a.target !== undefined ? [a.target] : []);
        return targets.some(
          (t) => t.type === "svgElement" || (t.type === "node" && t.id === "cover-mark"),
        );
      });
    expect(svgDrawActions.length).toBeGreaterThanOrEqual(8);
    expect(new Set(svgDrawActions.map((a) => a.fillMode))).toEqual(
      new Set(["traceThenFill", "fade"]),
    );
    expect(new Set(svgDrawActions.map((a) => a.order))).toEqual(
      new Set(["sequential", "parallel"]),
    );
    const svgElementActionEffects = new Set(
      allActions
        .filter(
          (a) =>
            ("target" in a && a.target?.type === "svgElement") ||
            ("targets" in a && a.targets?.some((t) => t.type === "svgElement") === true),
        )
        .map((a) => a.effect),
    );
    expect(svgElementActionEffects).toEqual(
      new Set(["draw", "reveal", "highlight", "emphasisBox", "zoom"]),
    );

    using compiled = compile(doc, { baseDir });
    expect(compiled.hasErrors()).toBe(false);

    const targets = compiled.targets();
    expect(targets.pages.flatMap((p) => p.spans).map((s) => s.id)).toEqual([
      "cover-eff-span",
      "traj-pue-span",
      "flow-efficiency-span",
      "close-cta-span",
    ]);
    const coverNodes = targets.pages[0]?.nodes ?? [];
    const coverMark = coverNodes.find((n) => n.id === "cover-mark");
    expect(coverMark?.detail).toEqual({ type: "image", format: "svg", svgElements: [] });
    const coverArt = coverNodes.find((n) => n.id === "cover-art");
    expect(coverArt?.detail?.type).toBe("image");
    if (coverArt?.detail?.type === "image") {
      expect(coverArt.detail.format).toBe("svg");
      expect(coverArt.detail.duplicateSvgIds).toBeUndefined();
      expect(coverArt.detail.svgElements?.map((el) => el.id)).toEqual([
        "space-halo",
        "telemetry-dial",
        "starfield",
        "back-orbits",
        "planet-body",
        "planet-grid",
        "planet-rim",
        "ground-beacons",
        "primary-ring",
        "laser-mesh",
        "constellation-nodes",
        "node-west",
        "node-zenith",
        "node-east",
        "node-se",
        "node-sw",
      ]);
      expect(coverArt.detail.svgElements?.find((el) => el.id === "node-zenith")?.parentId).toBe(
        "constellation-nodes",
      );
    }

    const checkResult = await checkVideo(compiled, storyboard, {
      thresholds: { warnUnreferencedTargets: true },
    });
    expect(checkResult.hasErrors).toBe(false);
    expect(Object.hasOwn(checkResult, "durationSource")).toBe(false);
    expect(checkResult.audio?.stats).toEqual({ totalBeats: 13, audioBeats: 0, silentBeats: 13 });
    expect(checkResult.spatialDiagnostics).toEqual([]);
    expect(checkResult.videoReport.errorCount).toBe(0);
    expect(checkResult.videoReport.warningCount).toBe(0);
    expect(checkResult.videoReport.unreferencedTargets).toEqual([]);
    expect(checkResult.videoReport.video).toEqual({ widthPx: 1920, heightPx: 1080, fps: 30 });

    const cues = checkResult.captionCues;
    expect(cues).toBeDefined();
    if (cues === undefined) {
      return;
    }
    expect(cues).toHaveLength(13);
    expect(formatSrt(cues)).toContain("12.8 Tbps");
    expect(formatVtt(cues).startsWith("WEBVTT\n\n")).toBe(true);

    // Timeline invariants: equal-zoom horizontal Sankey pan + mid-beat release, and fade/slide transitions.
    const tl = solveVideoTimeline({
      storyboard,
      targets,
      video: checkResult.videoReport.video,
    });
    expect(tl.scenes).toHaveLength(6);

    const scene0 = tl.scenes[0];
    expect(scene0).toBeDefined();
    if (scene0 !== undefined) {
      // Scene 0 SVG animation timeline & WASM raster invariants:
      // frame 0 keeps static backdrop visible while hiding animated layers, mid-draw differs
      // from frame 0 and settled Beat 1, and Beat 2 settles into zoomed node-zenith spotlight.
      const u0 = tl.stateAt(0);
      const uMid = tl.stateAt(Math.round(2.15 * 30));
      const uSettledB1 = tl.stateAt(Math.round(4.6 * 30));
      const uZoom = tl.stateAt(scene0.transitionStartFrame - 2);
      expect(u0.type).toBe("frame");
      expect(uMid.type).toBe("frame");
      expect(uSettledB1.type).toBe("frame");
      expect(uZoom.type).toBe("frame");
      if (
        u0.type === "frame" &&
        uMid.type === "frame" &&
        uSettledB1.type === "frame" &&
        uZoom.type === "frame"
      ) {
        expect(
          uMid.state.overrides?.some(
            (ov) =>
              ov.target.type === "svgElement" &&
              ov.target.id === "cover-art" &&
              ov.target.elementId === "constellation-nodes" &&
              ov.strokeReveal !== undefined &&
              ov.strokeReveal.progress > 0 &&
              ov.strokeReveal.progress < 1,
          ),
        ).toBe(true);
        expect(uZoom.state.camera).toBeDefined();
        expect(
          uZoom.state.spotlight?.cutouts.some(
            (c) =>
              c.region.type === "target" &&
              c.region.target.type === "svgElement" &&
              c.region.target.elementId === "node-zenith",
          ),
        ).toBe(true);
        expect(
          uZoom.state.emphasisBoxes?.some(
            (eb) =>
              eb.region.type === "target" &&
              eb.region.target.type === "svgElement" &&
              eb.region.target.elementId === "node-zenith",
          ),
        ).toBe(true);

        using session = openRasterSession(compiled, {
          size: { type: "canvas", width: 480, height: 270 },
        });
        const f0 = session.renderFrame(u0.page, u0.state);
        const fMid = session.renderFrame(uMid.page, uMid.state);
        const fSettled = session.renderFrame(uSettledB1.page, uSettledB1.state);
        const fZoom = session.renderFrame(uZoom.page, uZoom.state);
        expect(Buffer.from(fMid.data).equals(Buffer.from(f0.data))).toBe(false);
        expect(Buffer.from(fMid.data).equals(Buffer.from(fSettled.data))).toBe(false);
        expect(Buffer.from(fZoom.data).equals(Buffer.from(fSettled.data))).toBe(false);
      }

      const tr0 = tl.stateAt(scene0.transitionStartFrame);
      expect(tr0.type).toBe("transition");
      if (tr0.type === "transition") {
        expect(tr0.transition.kind).toEqual({ type: "fade" });
      }
    }
    const scene4 = tl.scenes[4];
    expect(scene4).toBeDefined();
    if (scene4 !== undefined) {
      const tr4 = tl.stateAt(scene4.transitionStartFrame);
      expect(tr4.type).toBe("transition");
      if (tr4.type === "transition") {
        expect(tr4.transition.kind).toEqual({ type: "slide", direction: "up" });
      }
    }

    const scene2 = tl.scenes[2];
    const flowPanBeat = scene2?.beats[1];
    expect(flowPanBeat?.beatId).toBe("flow-pan");
    if (scene2 !== undefined && flowPanBeat !== undefined) {
      const tMid1 = flowPanBeat.startSec + 0.25 * flowPanBeat.activeDurationSec;
      const tMid2 = flowPanBeat.startSec + 0.62 * flowPanBeat.activeDurationSec;
      const u1 = tl.stateAt(Math.round(tMid1 * 30));
      const u2 = tl.stateAt(Math.round(tMid2 * 30));
      const u3 = tl.stateAt(scene2.transitionStartFrame - 2);
      expect(u1.type).toBe("frame");
      expect(u2.type).toBe("frame");
      expect(u3.type).toBe("frame");
      if (u1.type === "frame" && u2.type === "frame" && u3.type === "frame") {
        expect(u1.state.camera).toBeDefined();
        expect(u2.state.camera).toBeDefined();
        if (u1.state.camera !== undefined && u2.state.camera !== undefined) {
          expect(u2.state.camera.rect.width).toBeCloseTo(u1.state.camera.rect.width, 5);
          expect(u2.state.camera.rect.y).toBeCloseTo(u1.state.camera.rect.y, 5);
          expect(u2.state.camera.rect.x).toBeGreaterThan(u1.state.camera.rect.x + 100);
        }
        // Released back to resting full-slide view before outgoing transition begins.
        expect(u3.state.camera).toBeUndefined();
      }
    }

    // FFmpeg-free CLI `video check` passes cleanly with PATH="".
    const cliCheck = runCli(["video", "check", slidesPath, storyboardPath, "-f", "json"], {
      PATH: "",
    });
    expect(cliCheck.status, cliCheck.stderr).toBe(0);
    expect(cliCheck.stderr).toBe("");
    const cliCheckJson = expectRecord(JSON.parse(cliCheck.stdout), "orbital video check JSON");
    const cliVideo = expectRecord(cliCheckJson.video, "orbital video check report");
    expect(cliCheckJson.hasErrors).toBe(false);
    expect(cliVideo.errorCount).toBe(0);
    expect(cliVideo.warningCount).toBe(0);
    expect(cliVideo.unreferencedTargets).toEqual([]);

    // CLI draft MP4 + .srt/.vtt render emits 1280x720 @ 15fps BT.709 H.264/AAC CFR +faststart.
    const outDir = makeTempDir();
    const mp4Path = join(outDir, "orbital-keynote.mp4");
    const srtPath = join(outDir, "orbital-keynote.srt");
    const vttPath = join(outDir, "orbital-keynote.vtt");
    const cliRender = runCli([
      "video",
      "render",
      slidesPath,
      storyboardPath,
      "--draft",
      "-o",
      mp4Path,
      "--srt",
      srtPath,
      "--vtt",
      vttPath,
    ]);
    expect(cliRender.status, cliRender.stderr).toBe(0);
    expect(cliRender.stdout).toContain(`Rendered ${mp4Path}`);
    expect(cliRender.stdout).toContain("1280x720 @ 15fps, draft");
    expect(cliRender.stdout).toContain("warnings=0");
    expect(cliRender.stdout).toContain(`SRT: ${srtPath} (13 cues)`);
    expect(cliRender.stdout).toContain(`VTT: ${vttPath} (13 cues)`);
    expect(cliRender.stderr).toContain("Finalizing MP4...");

    assertFaststartMoovBeforeMdat(mp4Path);
    const probe = await probeMp4(mp4Path);
    expect(probe.video.codecName).toBe("h264");
    expect(probe.video.pixFmt).toBe("yuv420p");
    expect(probe.video.width).toBe(1280);
    expect(probe.video.height).toBe(720);
    expect(probe.video.rFrameRate).toBe("15/1");
    expect(probe.video.colorPrimaries).toBe("bt709");
    expect(probe.video.colorTransfer).toBe("bt709");
    expect(probe.video.colorSpace).toBe("bt709");
    expect(probe.audio.codecName).toBe("aac");
    expect(probe.audio.sampleRate).toBe(48_000);
    expect(probe.audio.channels).toBe(2);

    expect(readFileSync(srtPath, "utf8")).toContain("12.8 Tbps");
    expect(readFileSync(vttPath, "utf8")).toContain("WEBVTT");
  }, 60_000);

  it("audits FFmpeg-free and renders orbital-keynote draft MP4 with an ephemeral looping storyboard.music MP3 bed", async () => {
    const slidesPath = resolve(EXAMPLE_ORBITAL_DIR, "slides.ts");
    const storyboardPath = resolve(EXAMPLE_ORBITAL_DIR, "storyboard.ts");
    const outDir = makeTempDir();
    const musicMp3Path = join(outDir, "orbital-bed.mp3");

    const genMp3 = spawnSync(
      "ffmpeg",
      [
        "-y",
        "-hide_banner",
        "-f",
        "lavfi",
        "-i",
        "sine=frequency=220:sample_rate=48000:duration=3",
        "-ac",
        "2",
        "-c:a",
        "libmp3lame",
        "-b:a",
        "128k",
        musicMp3Path,
      ],
      { encoding: "utf8" },
    );
    expect(genMp3.status, genMp3.stderr).toBe(0);

    const { storyboard: baseStoryboard } = await loadStoryboardInput(storyboardPath, {
      cwd: REPO_ROOT,
      readStdin: () => Promise.resolve(""),
    });
    const musicStoryboardPath = join(outDir, "storyboard-music.json");
    writeFileSync(
      musicStoryboardPath,
      JSON.stringify({
        ...baseStoryboard,
        video: { widthPx: 640, heightPx: 360, fps: 15 },
        music: { file: basename(musicMp3Path) },
      }),
      "utf8",
    );

    // FFmpeg-free video check validates storyboard.music readability and reports resolved musicPath
    const cliCheck = runCli(["video", "check", slidesPath, musicStoryboardPath, "-f", "json"], {
      PATH: "",
    });
    expect(cliCheck.status, cliCheck.stderr).toBe(0);
    expect(cliCheck.stderr).toBe("");
    const checkJson = expectRecord(JSON.parse(cliCheck.stdout), "orbital music check JSON");
    const checkVideoReport = expectRecord(checkJson.video, "orbital music check report");
    expect(checkJson.hasErrors).toBe(false);
    expect(checkJson.musicPath).toBe(musicMp3Path);
    expect(checkVideoReport.errorCount).toBe(0);
    expect(checkVideoReport.warningCount).toBe(0);

    // Draft MP4 render with looping storyboard.music bed produces non-silent music audio
    const mp4Path = join(outDir, "orbital-keynote-music.mp4");
    const cliRender = runCli([
      "video",
      "render",
      slidesPath,
      musicStoryboardPath,
      "--draft",
      "-o",
      mp4Path,
    ]);
    expect(cliRender.status, cliRender.stderr).toBe(0);
    expect(cliRender.stdout).toContain(`Rendered ${mp4Path}`);
    expect(cliRender.stdout).toContain("640x360 @ 15fps, draft");
    expect(cliRender.stdout).toContain("warnings=0");
    expect(cliRender.stdout).toContain(`music=${basename(musicMp3Path)}`);
    expect(cliRender.stdout).toMatch(/normalization=(linear|dynamic)/);

    assertFaststartMoovBeforeMdat(mp4Path);
    const probe = await probeMp4(mp4Path);
    expect(probe.video.codecName).toBe("h264");
    expect(probe.video.pixFmt).toBe("yuv420p");
    expect(probe.video.width).toBe(640);
    expect(probe.video.height).toBe(360);
    expect(probe.video.rFrameRate).toBe("15/1");
    expect(probe.video.colorPrimaries).toBe("bt709");
    expect(probe.video.colorTransfer).toBe("bt709");
    expect(probe.video.colorSpace).toBe("bt709");
    expect(probe.audio.codecName).toBe("aac");
    expect(probe.audio.sampleRate).toBe(48_000);
    expect(probe.audio.channels).toBe(2);
  }, 60_000);

  it("compiles, audits FFmpeg-free, and renders silent motion-showcase example cleanly", async () => {
    const slidesPath = resolve(EXAMPLE_MOTION_DIR, "slides.ts");
    const storyboardPath = resolve(EXAMPLE_MOTION_DIR, "storyboard.ts");
    const { document: doc, baseDir } = await loadDocumentInput(slidesPath, {
      cwd: REPO_ROOT,
      readStdin: () => Promise.resolve(""),
    });
    const { storyboard } = await loadStoryboardInput(storyboardPath, {
      cwd: REPO_ROOT,
      readStdin: () => Promise.resolve(""),
    });

    expect(isBuiltDocument(doc)).toBe(true);
    if (!isBuiltDocument(doc)) {
      return;
    }

    expect(storyboard.scenes).toHaveLength(9);

    using compiled = compile(doc, { baseDir });
    expect(compiled.hasErrors()).toBe(false);
    expect(compiled.diagnostics()).toEqual([]);

    const checkResult = await checkVideo(compiled, storyboard, {
      thresholds: { warnUnreferencedTargets: true },
    });
    expect(checkResult.hasErrors).toBe(false);
    expect(Object.hasOwn(checkResult, "durationSource")).toBe(false);
    expect(checkResult.spatialDiagnostics).toEqual([]);
    expect(checkResult.videoReport.errorCount).toBe(0);
    expect(checkResult.videoReport.warningCount).toBe(0);
    expect(checkResult.videoReport.unreferencedTargets).toEqual([]);
    expect(checkResult.videoReport.video).toEqual({ widthPx: 1920, heightPx: 1080, fps: 30 });
    expect(checkResult.captionCues).toEqual([]);

    // Silent beats must report `duration` rather than `audio` in human-readable audit output.
    const auditText = formatVideoAuditText(checkResult.videoReport);
    expect(auditText).toContain("(duration 2.60s + pad ");
    expect(auditText).not.toContain("(audio ");

    // Verify Scene 0 (`sankeyPath` union zoom + pan), Scene 3 (pre-framed camera), and
    // Scene 5 (mixed `[treemapGroup, span]` zoom) solve cleanly and render via WASM RasterSession.
    const tl = solveVideoTimeline({
      storyboard,
      targets: compiled.targets(),
      video: checkResult.videoReport.video,
    });
    const scene0 = tl.scenes[0];
    const scene3 = tl.scenes[3];
    const scene5 = tl.scenes[5];
    const scene7 = tl.scenes[7];
    const scene8 = tl.scenes[8];
    expect(scene0).toBeDefined();
    expect(scene3).toBeDefined();
    expect(scene5).toBeDefined();
    expect(scene7).toBeDefined();
    expect(scene8).toBeDefined();
    using session = openRasterSession(compiled, {
      size: { type: "canvas", width: 320, height: 180 },
    });

    if (scene0 !== undefined) {
      const highlightBeat = scene0.beats[3];
      expect(highlightBeat).toBeDefined();
      if (highlightBeat !== undefined) {
        const z1Frame =
          highlightBeat.startFrame + Math.round(0.32 * 30 * highlightBeat.activeDurationSec);
        const z2Frame =
          highlightBeat.startFrame + Math.round(0.8 * 30 * highlightBeat.activeDurationSec);
        const u1 = tl.stateAt(z1Frame);
        const u2 = tl.stateAt(z2Frame);
        expect(u1.type).toBe("frame");
        expect(u2.type).toBe("frame");
        if (u1.type === "frame" && u2.type === "frame") {
          expect(u1.state.camera).toBeDefined();
          expect(u2.state.camera).toBeDefined();
          expect(u2.state.camera?.rect.width).toBeLessThan(u1.state.camera?.rect.width ?? 0);
          session.renderFrame(u1.page, u1.state);
          session.renderFrame(u2.page, u2.state);
        }
      }
    }

    if (scene3 !== undefined) {
      const preFramed = tl.stateAt(scene3.startFrame);
      expect(preFramed.type).toBe("frame");
      if (preFramed.type === "frame") {
        expect(preFramed.state.camera).toBeDefined();
      }
    }

    if (scene5 !== undefined) {
      const mixedBeat = scene5.beats[1];
      expect(mixedBeat).toBeDefined();
      if (mixedBeat !== undefined) {
        const zFrame = mixedBeat.startFrame + Math.round(0.9 * 30 * mixedBeat.activeDurationSec);
        const u = tl.stateAt(zFrame);
        expect(u.type).toBe("frame");
        if (u.type === "frame") {
          expect(u.state.camera).toBeDefined();
          expect(u.state.camera?.rect.x).toBeGreaterThan(200);
          expect(u.state.camera?.rect.y).toBeGreaterThan(150);
          session.renderFrame(u.page, u.state);
        }
      }
    }

    if (scene7 !== undefined && scene8 !== undefined) {
      expect(scene7.pageId).toBe("morph-overview");
      expect(scene8.pageId).toBe("morph-detail");
      expect(scene7.transition).toEqual({ type: "morph", durationSec: 0.7 });
      expect(scene7.transitionFrames).toBe(Math.round(0.7 * 30));
      const midFrameIdx = scene7.transitionStartFrame + Math.floor(scene7.transitionFrames / 2);
      const midUnit = tl.stateAt(midFrameIdx);
      expect(midUnit.type).toBe("transition");
      if (midUnit.type === "transition") {
        expect(midUnit.transition.kind).toEqual({ type: "morph" });
        expect(midUnit.transition.progress).toBeGreaterThan(0);
        expect(midUnit.transition.progress).toBeLessThan(1);
        const fromRest = session.renderFrame(midUnit.fromPage);
        const toRest = session.renderFrame(midUnit.toPage);
        const midMorph = session.renderTransition(
          midUnit.fromPage,
          midUnit.toPage,
          midUnit.transition,
        );
        expect(Buffer.from(midMorph.data).equals(Buffer.from(fromRest.data))).toBe(false);
        expect(Buffer.from(midMorph.data).equals(Buffer.from(toRest.data))).toBe(false);
      }
    }

    // Scenario 9: FFmpeg-free CLI `video check` (PATH="") and `video render --draft` pass with 0 errors and 0 warnings
    const cliCheck = runCli(["video", "check", slidesPath, storyboardPath, "-f", "json"], {
      PATH: "",
    });
    expect(cliCheck.status, cliCheck.stderr).toBe(0);
    expect(cliCheck.stderr).toBe("");
    const cliCheckJson = expectRecord(JSON.parse(cliCheck.stdout), "motion video check JSON");
    const cliVideo = expectRecord(cliCheckJson.video, "motion video check report");
    expect(cliCheckJson.hasErrors).toBe(false);
    expect(cliVideo.errorCount).toBe(0);
    expect(cliVideo.warningCount).toBe(0);

    const outDir = makeTempDir();
    const mp4Path = join(outDir, "motion-showcase.mp4");
    const cliRender = runCli([
      "video",
      "render",
      slidesPath,
      storyboardPath,
      "--draft",
      "-o",
      mp4Path,
    ]);
    expect(cliRender.status, cliRender.stderr).toBe(0);
    expect(cliRender.stdout).toContain(`Rendered ${mp4Path}`);
    expect(cliRender.stdout).toContain("1280x720 @ 15fps, draft");
    expect(cliRender.stdout).toContain("warnings=0");

    assertFaststartMoovBeforeMdat(mp4Path);
    const probe = await probeMp4(mp4Path);
    expect(probe.video.codecName).toBe("h264");
    expect(probe.video.pixFmt).toBe("yuv420p");
    expect(probe.video.width).toBe(1280);
    expect(probe.video.height).toBe(720);
    expect(probe.video.rFrameRate).toBe("15/1");
    expect(probe.video.colorPrimaries).toBe("bt709");
    expect(probe.video.colorTransfer).toBe("bt709");
    expect(probe.video.colorSpace).toBe("bt709");
    expect(probe.audio.codecName).toBe("aac");
    expect(probe.audio.sampleRate).toBe(48_000);
    expect(probe.audio.channels).toBe(2);
  }, 60_000);
});

describe("examples/year-in-charts editorial chartbook", () => {
  it("keeps all examples/year-in-charts/*.ts files self-contained on raw f10-engine", () => {
    assertSelfContainedRawExampleDir(EXAMPLE_YEAR_IN_CHARTS_DIR);
  });

  it("checks and deterministically renders chartbook.ts (16 US Letter landscape pages) to PDF and PPTX", () => {
    const input = resolve(EXAMPLE_YEAR_IN_CHARTS_DIR, "chartbook.ts");
    const check = runCli(["check", input, "-f", "json"]);
    expect(check.status, check.stderr).toBe(0);

    const parsed = expectRecord(JSON.parse(check.stdout), "year-in-charts check JSON");
    const summary = expectRecord(parsed.summary, "year-in-charts summary");
    expect(summary.pageCount).toBe(16);
    expect(summary.errorCount).toBe(0);
    expect(summary.warningCount).toBe(0);
    expect(summary.canEmitPdf).toBe(true);

    const layout = runCli(["check", input, "-f", "layout"]);
    expect(layout.status, layout.stderr).toBe(0);
    expect(layout.stdout).toMatch(
      new RegExp(
        `\\| groupedTreemap \\| ${PLOT_BOX_RE} \\| tiling: columns \\| groupTotals: 3\\/3 \\| groups: 3 \\| tiles: 10 \\| groupLabels: 3\\/3 \\| tileLabels: 10\\/10`,
      ),
    );
    expect(layout.stdout).toMatch(
      new RegExp(`\\| multiScenarioLines \\| ${PLOT_BOX_RE} \\| y: \\[0, 600\\] \\| endLabels: 4`),
    );
    expect(layout.stdout).toMatch(
      new RegExp(
        `\\| stackedTimelineBars \\| ${PLOT_BOX_RE} \\| y: \\[-2\\.8, 11\\.2\\] \\| segLabels: 10\\/12 \\| endLabels: 4`,
      ),
    );
    expect(layout.stdout).toMatch(
      new RegExp(
        `\\| horizontalBars \\| ${PLOT_BOX_RE} \\| x: \\[0, 6\\.2\\] \\| valLabels: 4in\\/3out`,
      ),
    );
    expect(layout.stdout).toMatch(
      new RegExp(
        `\\| footballField \\| ${PLOT_BOX_RE} \\| x: \\[-3\\.5, 12\\] \\| legend: top \\(1r\\)`,
      ),
    );
    expect(layout.stdout).toMatch(
      new RegExp(
        `\\| bubble \\| ${PLOT_BOX_RE} \\| x\\(log10\\): \\[0\\.55, 25\\] \\| y: \\[15, 102\\]`,
      ),
    );
    expect(layout.stdout).toMatch(
      new RegExp(
        `\\| xyLines \\| ${PLOT_BOX_RE} \\| x\\(log10\\): \\[0\\.8, 1500\\] \\| y\\(log10\\): \\[0\\.6, 140\\] \\| endLabels: 4`,
      ),
    );
    expect(layout.stdout).toMatch(
      new RegExp(
        `\\| timelineBars \\| ${PLOT_BOX_RE} \\| y: \\[0, 1020\\] \\| y2: \\[0, 5\\.2\\] \\| legend: top \\(1r\\) \\| valLabels: 7in\\/0out`,
      ),
    );
    expect(layout.stdout).toMatch(
      new RegExp(
        `\\| varianceBridge \\| ${PLOT_BOX_RE} \\| y: \\[125, 182\\] \\| valLabels: 6in\\/0out`,
      ),
    );

    const outDir = makeTempDir();
    const pdfA = join(outDir, "chartbook-a.pdf");
    const pdfB = join(outDir, "chartbook-b.pdf");
    const renderA = runCli(["render", input, "-o", pdfA]);
    const renderB = runCli(["render", input, "-o", pdfB]);
    expect(renderA.status, renderA.stderr).toBe(0);
    expect(renderB.status, renderB.stderr).toBe(0);

    const bytesA = readFileSync(pdfA);
    const bytesB = readFileSync(pdfB);
    expect(bytesA.subarray(0, 8).toString("ascii")).toBe("%PDF-1.7");
    expect(bytesA.equals(bytesB)).toBe(true);

    const fonts = extractPdfFontNames(bytesA);
    expect(fonts.descriptors.some((name) => name.includes("InstrumentSans"))).toBe(true);
    expect(fonts.descriptors.some((name) => name.includes("Newsreader"))).toBe(true);
    expect(fonts.descriptors.some((name) => name.includes("JetBrainsMono"))).toBe(false);

    const pptxA = join(outDir, "chartbook-a.pptx");
    const pptxB = join(outDir, "chartbook-b.pptx");
    const pptxRenderA = runCli(["render", input, "-o", pptxA]);
    const pptxRenderB = runCli(["render", input, "-o", pptxB]);
    expect(pptxRenderA.status, pptxRenderA.stderr).toBe(0);
    expect(pptxRenderB.status, pptxRenderB.stderr).toBe(0);

    const pptxBytesA = readFileSync(pptxA);
    const pptxBytesB = readFileSync(pptxB);
    expect(pptxBytesA.equals(pptxBytesB)).toBe(true);

    const zip = assertValidPptxArchive(pptxBytesA, 16, { width: 792, height: 612 });
    const slidesXml = readAllSlidesXml(zip, 16);
    expect(countMatches(slidesXml, /<p:grpSp>/g)).toBe(10);
    expect(slidesXml).toContain("<a:cubicBezTo>");
  }, 30_000);
});

describe("examples/morph-showcase E2E showcase", () => {
  it("keeps all examples/morph-showcase/*.ts files self-contained on raw f10-engine", () => {
    assertSelfContainedRawExampleDir(EXAMPLE_MORPH_DIR);
  });

  it("compiles, audits FFmpeg-free, verifies marquee morph transitions via WASM, and renders draft MP4 + sidecars cleanly", async () => {
    const slidesPath = resolve(EXAMPLE_MORPH_DIR, "slides.ts");
    const storyboardPath = resolve(EXAMPLE_MORPH_DIR, "storyboard.ts");
    const { document: doc, baseDir } = await loadDocumentInput(slidesPath, {
      cwd: REPO_ROOT,
      readStdin: () => Promise.resolve(""),
    });
    const { storyboard } = await loadStoryboardInput(storyboardPath, {
      cwd: REPO_ROOT,
      readStdin: () => Promise.resolve(""),
    });

    expect(isBuiltDocument(doc)).toBe(true);
    if (!isBuiltDocument(doc)) {
      return;
    }

    expect(storyboard.scenes).toHaveLength(12);

    using compiled = compile(doc, { baseDir });
    expect(compiled.hasErrors()).toBe(false);
    expect(compiled.diagnostics()).toEqual([]);

    const checkResult = await checkVideo(compiled, storyboard, {
      thresholds: { warnUnreferencedTargets: true },
    });
    expect(checkResult.hasErrors).toBe(false);
    expect(checkResult.spatialDiagnostics).toEqual([]);
    expect(checkResult.videoReport.errorCount).toBe(0);
    expect(checkResult.videoReport.warningCount).toBe(0);
    expect(checkResult.videoReport.unreferencedTargets).toEqual([]);
    expect(checkResult.videoReport.video).toEqual({ widthPx: 1920, heightPx: 1080, fps: 30 });
    expect(checkResult.captionCues).toHaveLength(13);

    // Verify marquee morph midpoints across Specs 1–9 (theme/vector, live numeric ticking,
    // closed-contour 1:1, explicit exclude/pairs, 1-to-N rect split + DualStyleLive total ticking,
    // optical dolly camera + N-to-1 polar contour merge, 1-to-N polar contour split, cross-ID
    // container pairing, and semantic diagram topology) render distinctly via WASM.
    const tl = solveVideoTimeline({
      storyboard,
      targets: compiled.targets(),
      video: checkResult.videoReport.video,
    });
    using session = openRasterSession(compiled, {
      size: { type: "canvas", width: 320, height: 180 },
    });

    const marqueeMorphScenes: readonly {
      readonly sceneIdx: number;
      readonly fromPageId: string;
      readonly expectFromCamera?: boolean;
      readonly expectExclude?: readonly string[];
      readonly expectPairs?: readonly { readonly from: string; readonly to: string }[];
    }[] = [
      { sceneIdx: 0, fromPageId: "cover" },
      { sceneIdx: 1, fromPageId: "ranking-2024" },
      { sceneIdx: 2, fromPageId: "ranking-2030" },
      { sceneIdx: 3, fromPageId: "share-donut" },
      { sceneIdx: 4, fromPageId: "cost-growth-bubble", expectExclude: ["slide-headline"] },
      {
        sceneIdx: 5,
        fromPageId: "capex-totals",
        expectPairs: [{ from: "capex-totals-chart", to: "capex-stacked-chart" }],
      },
      {
        sceneIdx: 6,
        fromPageId: "capex-stacked",
        expectFromCamera: true,
        expectPairs: [{ from: "capex-stacked-chart", to: "capex-donut-chart" }],
      },
      {
        sceneIdx: 7,
        fromPageId: "capex-region-donut",
        expectPairs: [{ from: "capex-donut-chart", to: "capex-grouped-chart" }],
      },
      {
        sceneIdx: 9,
        fromPageId: "capex-treemap",
        expectExclude: ["slide-headline"],
      },
      { sceneIdx: 10, fromPageId: "grid-legacy" },
    ];

    for (const check of marqueeMorphScenes) {
      const solved = tl.scenes[check.sceneIdx];
      expect(solved).toBeDefined();
      if (solved === undefined) {
        continue;
      }
      expect(solved.pageId).toBe(check.fromPageId);
      expect(solved.transition.type).toBe("morph");
      expect(solved.transitionFrames).toBeGreaterThan(0);

      const midIdx = solved.transitionStartFrame + Math.floor(solved.transitionFrames / 2);
      const midUnit = tl.stateAt(midIdx);
      expect(midUnit.type).toBe("transition");
      if (midUnit.type === "transition") {
        expect(midUnit.transition.kind).toEqual({
          type: "morph",
          ...(check.expectExclude !== undefined ? { exclude: check.expectExclude } : {}),
          ...(check.expectPairs !== undefined ? { pairs: check.expectPairs } : {}),
        });
        expect(midUnit.transition.progress).toBeGreaterThan(0);
        expect(midUnit.transition.progress).toBeLessThan(1);
        if (check.expectFromCamera === true) {
          expect(midUnit.transition.fromState?.camera).toBeDefined();
        }
        const fromImg = session.renderFrame(midUnit.fromPage, midUnit.transition.fromState);
        const toImg = session.renderFrame(midUnit.toPage, midUnit.transition.toState);
        const midImg = session.renderTransition(
          midUnit.fromPage,
          midUnit.toPage,
          midUnit.transition,
        );
        expect(Buffer.from(midImg.data).equals(Buffer.from(fromImg.data))).toBe(false);
        expect(Buffer.from(midImg.data).equals(Buffer.from(toImg.data))).toBe(false);
      }
    }

    // FFmpeg-free CLI `video check` passes with 0 errors and 0 warnings.
    const cliCheck = runCli(["video", "check", slidesPath, storyboardPath, "-f", "json"], {
      PATH: "",
    });
    expect(cliCheck.status, cliCheck.stderr).toBe(0);
    expect(cliCheck.stderr).toBe("");
    const cliCheckJson = expectRecord(JSON.parse(cliCheck.stdout), "morph video check JSON");
    const cliVideo = expectRecord(cliCheckJson.video, "morph video check report");
    expect(cliCheckJson.hasErrors).toBe(false);
    expect(cliVideo.errorCount).toBe(0);
    expect(cliVideo.warningCount).toBe(0);

    // Static PDF & PPTX determinism from the exact same slides.
    const outDir = makeTempDir();
    const pdfPath = join(outDir, "morph-showcase.pdf");
    const pptxPath = join(outDir, "morph-showcase.pptx");
    const pdfRender = runCli(["render", slidesPath, "-o", pdfPath]);
    const pptxRender = runCli(["render", slidesPath, "-o", pptxPath]);
    expect(pdfRender.status, pdfRender.stderr).toBe(0);
    expect(pptxRender.status, pptxRender.stderr).toBe(0);
    expect(readFileSync(pdfPath).subarray(0, 8).toString("ascii")).toBe("%PDF-1.7");
    assertValidPptxArchive(readFileSync(pptxPath), 12, { width: 960, height: 540 });

    // CLI draft MP4 + .srt/.vtt render emits 1280x720 @ 15fps BT.709 H.264/AAC CFR +faststart.
    const mp4Path = join(outDir, "morph-showcase.mp4");
    const srtPath = join(outDir, "morph-showcase.srt");
    const vttPath = join(outDir, "morph-showcase.vtt");
    const cliRender = runCli([
      "video",
      "render",
      slidesPath,
      storyboardPath,
      "--draft",
      "-o",
      mp4Path,
      "--srt",
      srtPath,
      "--vtt",
      vttPath,
    ]);
    expect(cliRender.status, cliRender.stderr).toBe(0);
    expect(cliRender.stdout).toContain(`Rendered ${mp4Path}`);
    expect(cliRender.stdout).toContain("1280x720 @ 15fps, draft");
    expect(cliRender.stdout).toContain("warnings=0");
    expect(cliRender.stdout).toContain(`SRT: ${srtPath} (13 cues)`);
    expect(cliRender.stdout).toContain(`VTT: ${vttPath} (13 cues)`);

    assertFaststartMoovBeforeMdat(mp4Path);
    const probe = await probeMp4(mp4Path);
    expect(probe.video.codecName).toBe("h264");
    expect(probe.video.pixFmt).toBe("yuv420p");
    expect(probe.video.width).toBe(1280);
    expect(probe.video.height).toBe(720);
    expect(probe.video.rFrameRate).toBe("15/1");
    expect(probe.video.colorPrimaries).toBe("bt709");
    expect(probe.video.colorTransfer).toBe("bt709");
    expect(probe.video.colorSpace).toBe("bt709");
    expect(probe.audio.codecName).toBe("aac");
    expect(probe.audio.sampleRate).toBe(48_000);
    expect(probe.audio.channels).toBe(2);

    expect(readFileSync(srtPath, "utf8")).toContain("Clean electricity crosses");
    expect(readFileSync(vttPath, "utf8")).toContain("WEBVTT");
  }, 60_000);
});
