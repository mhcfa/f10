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
  isBuiltDocument,
  page,
  theme,
} from "../src/index.js";
import type { BuiltDocument, DocumentSpec, PageSpec } from "../src/index.js";
import { loadDocumentInput, loadStoryboardInput } from "../src/node/cli/input.js";
import { listFontDirFiles } from "../src/node/fonts.js";
import { compile, loadFonts, savePptx } from "../src/node/index.js";
import { checkVideo, formatSrt, formatVtt } from "../src/node/video/index.js";
import { openRasterSession } from "../src/video/runtime.js";
import { solveVideoTimeline } from "../src/video/timeline.js";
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
const EXAMPLE_RPG_DIR = resolve(REPO_ROOT, "examples/rpg-character-sheet");
const EXAMPLE_BOARDING_DIR = resolve(REPO_ROOT, "examples/boarding-pass");
const EXAMPLE_BOARDING_FONTS_DIR = resolve(EXAMPLE_BOARDING_DIR, "fonts");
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

function envWithoutTtsKeys(): Readonly<Record<string, string | undefined>> {
  const filtered: Record<string, string | undefined> = {};
  for (const [key, value] of Object.entries(process.env)) {
    if (key === "GEMINI_API_KEY" || key === "OPENAI_API_KEY" || key === "ELEVENLABS_API_KEY") {
      continue;
    }
    filtered[key] = value;
  }
  return filtered;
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
  const loaded = await loadDocumentInput(filePath, undefined, {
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
          /`diagram` \(`p5-arch-diagram`\) \[[^\]]+\] \| id=p5-arch-diagram \| connectors: 9 \| anchors: 10$/m,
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

  it("audits and renders the 5-page tearsheet-letter.ts printed-memo video walkthrough (native US Letter + sidecars)", async () => {
    const tearsheetPath = resolve(EXAMPLE_DIR, "tearsheet-letter.ts");
    const storyboardPath = resolve(EXAMPLE_DIR, "tearsheet-storyboard.ts");
    const io = {
      cwd: REPO_ROOT,
      readStdin: () => Promise.resolve(""),
    };

    const { doc, baseDir } = await loadExampleBuiltDocument(tearsheetPath);
    const { storyboard } = await loadStoryboardInput(storyboardPath, undefined, io);

    // Pure printed-memo tour: zero entrance actions across all 5 scenes / 17 beats
    const allActions = storyboard.scenes.flatMap((sc) => sc.beats.flatMap((b) => b.actions ?? []));
    expect(storyboard.scenes.map((sc) => sc.pageId)).toEqual(["p1", "p2", "p3", "p4", "p5"]);
    expect(storyboard.scenes.flatMap((sc) => sc.beats)).toHaveLength(17);
    const seenEffects = new Set(allActions.map((a) => a.effect));
    expect([...seenEffects].toSorted()).toEqual(["emphasisBox", "highlight", "zoom"]);

    // Exercises intra-beat fractional zoom pans (`p3-sankey-flow` 3-stop rect slices + `p3-unit-econ`
    // semantic `node -> span`), `p5-flywheel` multi-target `diagramAnchor` zoom with zero hardcoded
    // diagram rects, `at`/`untilAt`, `target.tableCell`, `target.span`, and ink-drawn `emphasisBox`.
    const zoomActions = allActions.filter((a) => a.effect === "zoom");
    expect(zoomActions.some((z) => z.targets !== undefined && z.targets.length > 1)).toBe(true);
    expect(zoomActions.some((z) => z.at !== undefined || z.untilAt !== undefined)).toBe(true);

    const p3SankeyZooms =
      storyboard.scenes[2]?.beats[0]?.actions?.filter((a) => a.effect === "zoom") ?? [];
    expect(p3SankeyZooms).toHaveLength(3);
    expect(p3SankeyZooms.every((z) => z.rect !== undefined)).toBe(true);
    expect(p3SankeyZooms.map((z) => [z.at, z.untilAt, z.until])).toEqual([
      [0, 0.35, undefined],
      [0.35, 0.68, undefined],
      [0.68, undefined, "nextBeat"],
    ]);

    const p3UnitEconZooms =
      storyboard.scenes[2]?.beats[2]?.actions?.filter((a) => a.effect === "zoom") ?? [];
    expect(p3UnitEconZooms).toHaveLength(2);
    expect(p3UnitEconZooms[0]).toMatchObject({
      target: { type: "node", id: "p3-kpi-rec-gp" },
      at: 0,
      untilAt: 0.5,
      paddingPt: 24,
      maxZoom: 2.6,
    });
    expect(p3UnitEconZooms[1]).toMatchObject({
      target: { type: "span", id: "p3-fcf-conversion" },
      at: 0.5,
      until: "sceneEnd",
      paddingPt: 24,
      maxZoom: 2.6,
    });

    const p5FlywheelZooms =
      storyboard.scenes[4]?.beats[1]?.actions?.filter((a) => a.effect === "zoom") ?? [];
    expect(p5FlywheelZooms).toHaveLength(1);
    expect(p5FlywheelZooms[0]?.rect).toBeUndefined();
    expect(p5FlywheelZooms[0]?.targets?.every((t) => t.type === "diagramAnchor")).toBe(true);
    // Zero hardcoded zoom rects outside the wide Sankey exhibit pan
    const nonSankeyZooms = storyboard.scenes
      .flatMap((sc) => sc.beats)
      .filter((b) => b.id !== "p3-sankey-flow")
      .flatMap((b) => (b.actions ?? []).filter((a) => a.effect === "zoom"));
    expect(nonSankeyZooms.every((z) => z.rect === undefined)).toBe(true);
    const allSelectors = allActions.flatMap((a) => {
      const out = [];
      if ("target" in a && a.target !== undefined) {
        out.push(a.target);
      }
      if ("targets" in a && a.targets !== undefined) {
        out.push(...a.targets);
      }
      return out;
    });
    expect(allSelectors.some((s) => s.type === "tableCell")).toBe(true);
    expect(allSelectors.some((s) => s.type === "diagramAnchor")).toBe(true);
    expect(allSelectors.some((s) => s.type === "span")).toBe(true);
    expect(
      allActions.some(
        (a) =>
          (a.effect === "highlight" || a.effect === "emphasisBox") &&
          (a.at !== undefined || a.untilAt !== undefined),
      ),
    ).toBe(true);
    expect(
      allActions.some(
        (a) => a.effect === "highlight" && a.targets !== undefined && a.targets.length > 1,
      ),
    ).toBe(true);
    const emphasisStyles = new Set(
      allActions.filter((a) => a.effect === "emphasisBox").map((a) => a.style ?? "box"),
    );
    expect(emphasisStyles).toEqual(new Set(["box", "underline", "wash"]));

    // Programmatic checkVideo: zero errors/warnings, auto-derived US Letter 1080x1398 @ 30fps
    using compiled = compile(doc, { baseDir });
    const checkResult = await checkVideo(compiled, storyboard, { estimate: true });
    expect(checkResult.hasErrors).toBe(false);
    expect(checkResult.durationSource).toBe("estimate");
    expect(checkResult.spatialDiagnostics).toEqual([]);
    expect(checkResult.videoReport.errorCount).toBe(0);
    expect(checkResult.videoReport.warningCount).toBe(0);
    expect(checkResult.videoReport.unreferencedTargets).toEqual([]);
    expect(checkResult.videoReport.video).toEqual({ widthPx: 1080, heightPx: 1398, fps: 30 });

    // Sidecar captions: 17 cues with VTT entity escaping for `GridOS & O&M`
    const cues = checkResult.captionCues;
    expect(cues).toBeDefined();
    if (cues === undefined) {
      return;
    }
    expect(cues).toHaveLength(17);
    const srt = formatSrt(cues);
    const vtt = formatVtt(cues);
    expect(srt).toContain("GridOS & O&M");
    expect(vtt.startsWith("WEBVTT\n\n")).toBe(true);
    expect(vtt).toContain("GridOS &amp; O&amp;M");
    expect(vtt).not.toContain("GridOS & O&M");

    // Pronunciations expansion vs verbatim `say` escape hatch (`p2-bridge`)
    const p1Call = checkResult.videoReport.scenes[0]?.beats[0];
    expect(p1Call?.beatId).toBe("p1-call");
    expect(p1Call?.captionText).toContain("FY26E");
    expect(p1Call?.spokenText).toContain("fiscal year twenty-six");
    const p2Bridge = checkResult.videoReport.scenes[1]?.beats[1];
    expect(p2Bridge?.beatId).toBe("p2-bridge");
    expect(p2Bridge?.spokenText).toBe(storyboard.scenes[1]?.beats[1]?.say);

    // Timeline invariants: resting full-page entry on every scene, continuous zoom & zero-flash spotlight cross-fades
    const tl = solveVideoTimeline({
      storyboard,
      targets: compiled.targets(),
      video: checkResult.videoReport.video,
      estimateMissingDurations: true,
    });
    expect(tl.scenes).toHaveLength(5);
    for (const sc of tl.scenes) {
      const opening = tl.stateAt(sc.startFrame);
      expect(opening.type).toBe("frame");
      if (opening.type === "frame") {
        expect(opening.state).toEqual({});
      }
    }

    // Scene 0 (Page 1): Beat 2 -> Beat 3 -> Beat 4 continuous zoom pan & zero-flash cross-pool
    // spotlight handoffs (no 0.40 brightening bump on p1-chart-rev entry/exit or p1-pnl-table entry),
    // then calm `until: "sceneEnd"` focus hold across the outgoing `slide(left)` page turn.
    const scene0 = tl.scenes[0];
    expect(scene0).toBeDefined();
    if (scene0 !== undefined) {
      const b2 = scene0.beats[1];
      const b3 = scene0.beats[2];
      const b4 = scene0.beats[3];
      expect(b2).toBeDefined();
      expect(b3).toBeDefined();
      expect(b4).toBeDefined();
      if (b2 !== undefined && b3 !== undefined && b4 !== undefined) {
        const b2Mid = Math.floor((b2.startFrame + b2.endFrame) / 2);
        const b3Settled = Math.min(b3.startFrame + 24, b3.endFrame - 1);
        let sawCrossFade = false;
        for (let f = b2Mid; f <= b3Settled; f += 1) {
          const unit = tl.stateAt(f);
          expect(unit.type).toBe("frame");
          if (unit.type === "frame") {
            expect(unit.state.camera?.rect.width).toBeLessThan(612);
            expect(unit.state.spotlight?.opacity).toBe(1);
            if ((unit.state.spotlight?.cutouts.length ?? 0) === 2) {
              sawCrossFade = true;
            }
          }
        }
        expect(sawCrossFade).toBe(true);

        // Verify monotonic zero-flash effective peer ink visibility (`V_page * O_peer`) across
        // p1-chart-rev entry (0.24 -> 0.30) and exit (0.30 -> 0.24).
        const p1Nodes = new Map((compiled.targets().pages[0]?.nodes ?? []).map((n) => [n.id, n]));
        const p1ChartVisibility = (state: {
          readonly spotlight?: {
            readonly dimOpacity: number;
            readonly opacity?: number;
            readonly cutouts: readonly {
              readonly region:
                | {
                    readonly type: "target";
                    readonly target: { readonly type: string; readonly id?: string };
                  }
                | {
                    readonly type: "rect";
                    readonly x: number;
                    readonly y: number;
                    readonly width: number;
                    readonly height: number;
                  };
              readonly padding?: number;
              readonly weight?: number;
            }[];
          };
          readonly overrides?: readonly {
            readonly target: {
              readonly type: string;
              readonly id?: string;
              readonly role?: string;
            };
            readonly opacity?: number;
          }[];
        }): number => {
          const sp = state.spotlight;
          const chartRect = p1Nodes.get("p1-chart-rev")?.rect;
          let vPage = 1;
          if (sp !== undefined && chartRect !== undefined) {
            let cutW = 0;
            for (const c of sp.cutouts) {
              const pad = c.padding ?? 0;
              const r =
                c.region.type === "rect"
                  ? c.region
                  : c.region.target.type === "node" && c.region.target.id !== undefined
                    ? p1Nodes.get(c.region.target.id)?.rect
                    : undefined;
              if (
                r !== undefined &&
                r.x - pad <= chartRect.x + 1e-3 &&
                r.y - pad <= chartRect.y + 1e-3 &&
                r.x + r.width + pad >= chartRect.x + chartRect.width - 1e-3 &&
                r.y + r.height + pad >= chartRect.y + chartRect.height - 1e-3
              ) {
                cutW = Math.min(1, cutW + (c.weight ?? 1));
              }
            }
            vPage = 1 - (1 - cutW) * (sp.opacity ?? 1) * (1 - sp.dimOpacity);
          }
          const dataOv = (state.overrides ?? []).find(
            (o) =>
              o.target.type === "chartRole" &&
              o.target.id === "p1-chart-rev" &&
              o.target.role === "data",
          );
          return vPage * (dataOv?.opacity ?? 1);
        };

        let prevEntry = 0.24;
        for (let f = b3.startFrame; f <= b3.startFrame + 12; f += 1) {
          const u = tl.stateAt(f);
          expect(u.type).toBe("frame");
          if (u.type === "frame") {
            const eff = p1ChartVisibility(u.state);
            expect(eff).toBeGreaterThanOrEqual(prevEntry - 1e-6);
            expect(eff).toBeLessThanOrEqual(0.3 + 1e-6);
            prevEntry = eff;
          }
        }
        let prevExit = 0.3;
        for (let f = b4.startFrame; f <= b4.startFrame + 12; f += 1) {
          const u = tl.stateAt(f);
          expect(u.type).toBe("frame");
          if (u.type === "frame") {
            const eff = p1ChartVisibility(u.state);
            expect(eff).toBeLessThanOrEqual(prevExit + 1e-6);
            expect(eff).toBeGreaterThanOrEqual(0.24 - 1e-6);
            prevExit = eff;
          }
        }
      }

      // Final beat (`until: "sceneEnd"`) holds calm spotlight + zoom across outgoing slide(left)
      // without an un-dim bounce, while Page 2 enters cleanly at full US Letter resting view.
      expect(scene0.transitionFrames).toBeGreaterThan(0);
      const tr0 = tl.stateAt(scene0.transitionStartFrame);
      expect(tr0.type).toBe("transition");
      if (tr0.type === "transition") {
        expect(tr0.transition.kind).toEqual({ type: "slide", direction: "left" });
        expect(tr0.transition.fromState?.spotlight?.opacity).toBe(1);
        expect(tr0.transition.fromState?.camera?.rect.width).toBeLessThan(612);
        expect(tr0.transition.toState).toBeUndefined();
      }
    }

    // FFmpeg-free CLI `f10 video check --estimate` passes cleanly with PATH=""
    const cliCheck = runCli(
      ["video", "check", tearsheetPath, storyboardPath, "--estimate", "-f", "json"],
      { PATH: "" },
    );
    expect(cliCheck.status, cliCheck.stderr).toBe(0);
    expect(cliCheck.stderr).toBe("");
    const cliCheckJson = expectRecord(JSON.parse(cliCheck.stdout), "meridian video check JSON");
    const cliVideo = expectRecord(cliCheckJson.video, "meridian video check report");
    expect(cliCheckJson.hasErrors).toBe(false);
    expect(cliVideo.errorCount).toBe(0);
    expect(cliVideo.warningCount).toBe(0);
    expect(cliVideo.unreferencedTargets).toEqual([]);
    expect(cliVideo.video).toEqual({ widthPx: 1080, heightPx: 1398, fps: 30 });

    // CLI draft MP4 + .srt/.vtt render derives 720x932 @ 15fps BT.709 H.264/AAC CFR +faststart
    const outDir = makeTempDir();
    const mp4Path = join(outDir, "tearsheet-tour.mp4");
    const srtPath = join(outDir, "tearsheet-tour.srt");
    const vttPath = join(outDir, "tearsheet-tour.vtt");
    const cliRender = runCli(
      [
        "video",
        "render",
        tearsheetPath,
        storyboardPath,
        "--draft",
        "--estimate",
        "-o",
        mp4Path,
        "--srt",
        srtPath,
        "--vtt",
        vttPath,
        "-f",
        "json",
        "-q",
      ],
      envWithoutTtsKeys(),
    );
    expect(cliRender.status, cliRender.stderr).toBe(0);
    expect(cliRender.stderr).toBe("");
    const renderJson = expectRecord(JSON.parse(cliRender.stdout), "meridian video render JSON");
    expect(renderJson.quality).toBe("draft");
    expect(renderJson.video).toEqual({ widthPx: 720, heightPx: 932, fps: 15 });
    expect(renderJson.warningCount).toBe(0);
    expect(renderJson.captionCueCount).toBe(17);

    assertFaststartMoovBeforeMdat(mp4Path);
    const probe = await probeMp4(mp4Path);
    expect(probe.video.codecName).toBe("h264");
    expect(probe.video.pixFmt).toBe("yuv420p");
    expect(probe.video.width).toBe(720);
    expect(probe.video.height).toBe(932);
    expect(probe.video.rFrameRate).toBe("15/1");
    expect(probe.video.colorPrimaries).toBe("bt709");
    expect(probe.video.colorTransfer).toBe("bt709");
    expect(probe.video.colorSpace).toBe("bt709");
    expect(probe.audio.codecName).toBe("aac");
    expect(probe.audio.sampleRate).toBe(48_000);
    expect(probe.audio.channels).toBe(2);

    expect(readFileSync(srtPath, "utf8")).toContain("GridOS & O&M");
    expect(readFileSync(vttPath, "utf8")).toContain("GridOS &amp; O&amp;M");
  }, 60_000);

  it("audits, solves, and renders the Meridian Grid tearsheet at both 1920x1080 (16:9) and 1080x1398 (portrait) with inline prose spans and >2.0x widescreen exhibit zoom (Scenario 9)", async () => {
    const tearsheetPath = resolve(EXAMPLE_DIR, "tearsheet-letter.ts");
    const storyboardPath = resolve(EXAMPLE_DIR, "tearsheet-storyboard.ts");
    const io = {
      cwd: REPO_ROOT,
      readStdin: () => Promise.resolve(""),
    };

    const { doc, baseDir } = await loadExampleBuiltDocument(tearsheetPath);
    const { storyboard } = await loadStoryboardInput(storyboardPath, undefined, io);

    using compiled = compile(doc, { baseDir });
    expect(compiled.hasErrors()).toBe(false);

    // Every named inline prose span resolves with positive tight rects.
    const targets = compiled.targets();
    const allSpans = targets.pages.flatMap((p) => p.spans);
    expect(allSpans.map((s) => s.id)).toEqual([
      "p1-deck-target",
      "p1-backlog-metric",
      "p1-discount-phrase",
      "p3-fcf-conversion",
      "p5-gm-lift",
    ]);
    for (const sp of allSpans) {
      expect(sp.rects.length).toBeGreaterThan(0);
      for (const rect of sp.rects) {
        expect(rect.width).toBeGreaterThan(0);
        expect(rect.height).toBeGreaterThan(0);
      }
    }

    // Both portrait (1080x1398) and widescreen 16:9 (1920x1080) pass audit with zero errors/warnings.
    const portraitVideo = { widthPx: 1080, heightPx: 1398, fps: 30 } as const;
    const widescreenVideo = { widthPx: 1920, heightPx: 1080, fps: 30 } as const;

    const portraitCheck = await checkVideo(compiled, storyboard, {
      estimate: true,
      video: portraitVideo,
    });
    expect(portraitCheck.hasErrors).toBe(false);
    expect(portraitCheck.videoReport.errorCount).toBe(0);
    expect(portraitCheck.videoReport.warningCount).toBe(0);
    expect(portraitCheck.videoReport.unreferencedTargets).toEqual([]);

    const widescreenCheck = await checkVideo(compiled, storyboard, {
      estimate: true,
      video: widescreenVideo,
    });
    expect(widescreenCheck.hasErrors).toBe(false);
    expect(widescreenCheck.videoReport.errorCount).toBe(0);
    expect(widescreenCheck.videoReport.warningCount).toBe(0);
    expect(widescreenCheck.videoReport.unreferencedTargets).toEqual([]);

    const portraitTl = solveVideoTimeline({
      storyboard,
      targets,
      video: portraitVideo,
      estimateMissingDurations: true,
    });
    const widescreenTl = solveVideoTimeline({
      storyboard,
      targets,
      video: widescreenVideo,
      estimateMissingDurations: true,
    });
    expect(portraitTl.scenes).toHaveLength(5);
    expect(widescreenTl.scenes).toHaveLength(5);

    // Full-width exhibits zoom > 2.0x on 1920x1080 while staying inside US Letter [0..612, 0..792].
    const pageW = 612;
    const pageH = 792;
    const restScale16x9 = Math.min(
      widescreenVideo.widthPx / pageW,
      widescreenVideo.heightPx / pageH,
    );
    const fullWidthBeats: readonly (readonly [number, number, string])[] = [
      [0, 0, "p1-call"],
      [1, 2, "p2-peers"],
      [2, 0, "p3-sankey-flow"],
      [3, 0, "p4-cost-pool"],
    ];
    for (const [sceneIdx, beatIdx, beatId] of fullWidthBeats) {
      const b = widescreenTl.scenes[sceneIdx]?.beats[beatIdx];
      expect(b?.beatId).toBe(beatId);
      if (b === undefined) continue;
      const settledFrame = Math.min(b.startFrame + 30, b.endFrame - 1);
      const unit = widescreenTl.stateAt(settledFrame);
      expect(unit.type).toBe("frame");
      if (unit.type === "frame") {
        const cam = unit.state.camera?.rect;
        expect(cam).toBeDefined();
        if (cam !== undefined) {
          expect(cam.x).toBeGreaterThanOrEqual(-1e-6);
          expect(cam.y).toBeGreaterThanOrEqual(-1e-6);
          expect(cam.x + cam.width).toBeLessThanOrEqual(pageW + 1e-6);
          expect(cam.y + cam.height).toBeLessThanOrEqual(pageH + 1e-6);
          const effScale = Math.min(
            widescreenVideo.widthPx / cam.width,
            widescreenVideo.heightPx / cam.height,
          );
          expect(effScale / restScale16x9).toBeGreaterThan(2.0);
        }
      }
    }

    // Intra-beat Zoom Scenario 6: verify clean equal-zoom horizontal Sankey pan (`p3-sankey-flow`)
    // and semantic `node -> span` pan (`p3-unit-econ`) on BOTH portrait (1080x1398) and 16:9 (1920x1080).
    for (const [label, tl, video] of [
      ["portrait 1080x1398", portraitTl, portraitVideo],
      ["widescreen 1920x1080", widescreenTl, widescreenVideo],
    ] as const) {
      const p3Scene = tl.scenes[2];
      expect(p3Scene, label).toBeDefined();
      if (p3Scene === undefined) continue;

      const sankeyBeat = p3Scene.beats[0];
      const unitEconBeat = p3Scene.beats[2];
      expect(sankeyBeat?.beatId, label).toBe("p3-sankey-flow");
      expect(unitEconBeat?.beatId, label).toBe("p3-unit-econ");

      if (sankeyBeat !== undefined) {
        const t1 = sankeyBeat.startSec + 0.35 * sankeyBeat.speechDurationSec;
        const t2 = sankeyBeat.startSec + 0.68 * sankeyBeat.speechDurationSec;
        const camAt = (sec: number) => {
          const u = tl.stateAt(Math.round(sec * video.fps));
          expect(u.type, label).toBe("frame");
          if (u.type !== "frame" || u.state.camera === undefined) {
            throw new Error(`expected camera frame at ${sec}s on ${label}`);
          }
          return u.state.camera.rect;
        };

        const c1 = camAt(sankeyBeat.startSec + 0.8);
        const c2 = camAt(t1 + 0.8);
        const c3 = camAt(t2 + 0.8);

        // All 3 slices stay strictly in-page, equal zoom & y, strictly increasing x
        for (const c of [c1, c2, c3]) {
          expect(c.x, label).toBeGreaterThanOrEqual(-1e-6);
          expect(c.y, label).toBeGreaterThanOrEqual(-1e-6);
          expect(c.x + c.width, label).toBeLessThanOrEqual(pageW + 1e-6);
          expect(c.y + c.height, label).toBeLessThanOrEqual(pageH + 1e-6);
        }
        expect(c2.width, label).toBeCloseTo(c1.width, 5);
        expect(c3.width, label).toBeCloseTo(c1.width, 5);
        expect(c2.height, label).toBeCloseTo(c1.height, 5);
        expect(c3.height, label).toBeCloseTo(c1.height, 5);
        expect(c2.y, label).toBeCloseTo(c1.y, 5);
        expect(c3.y, label).toBeCloseTo(c1.y, 5);
        expect(c2.x, label).toBeGreaterThan(c1.x + 50);
        expect(c3.x, label).toBeGreaterThan(c2.x + 50);

        // Zero zoom-out bounce across both intra-beat handoffs
        const startF1 = Math.floor(t1 * video.fps);
        const endF2 = Math.ceil((t2 + 0.55) * video.fps);
        let prevX = c1.x;
        for (let f = startF1; f <= endF2; f += 1) {
          const u = tl.stateAt(f);
          expect(u.type, label).toBe("frame");
          if (u.type === "frame") {
            const r = u.state.camera?.rect;
            expect(r, label).toBeDefined();
            if (r !== undefined) {
              expect(r.width, label).toBeCloseTo(c1.width, 5);
              expect(r.y, label).toBeCloseTo(c1.y, 5);
              expect(r.x, label).toBeGreaterThanOrEqual(prevX - 1e-5);
              prevX = r.x;
            }
          }
        }
      }

      if (unitEconBeat !== undefined) {
        const tPan = unitEconBeat.startSec + 0.5 * unitEconBeat.speechDurationSec;
        const uStop1 = tl.stateAt(Math.round((unitEconBeat.startSec + 0.8) * video.fps));
        const uStop2 = tl.stateAt(Math.round((tPan + 0.8) * video.fps));
        const trP3 = tl.stateAt(p3Scene.transitionStartFrame);
        expect(uStop1.type, label).toBe("frame");
        expect(uStop2.type, label).toBe("frame");
        expect(trP3.type, label).toBe("transition");
        if (uStop1.type === "frame" && uStop2.type === "frame" && trP3.type === "transition") {
          const r1 = uStop1.state.camera?.rect;
          const r2 = uStop2.state.camera?.rect;
          expect(r1, label).toBeDefined();
          expect(r2, label).toBeDefined();
          if (r1 !== undefined && r2 !== undefined) {
            const p3Targets = targets.pages[2];
            const kpiRect = p3Targets?.nodes.find((n) => n.id === "p3-kpi-rec-gp")?.rect;
            const spanRects = p3Targets?.spans.find((s) => s.id === "p3-fcf-conversion")?.rects;
            expect(kpiRect, label).toBeDefined();
            expect(spanRects?.length, label).toBeGreaterThan(0);

            // Both stops stay strictly in-page, frame their semantic targets, pan right-to-left, and honor maxZoom <= 2.6
            const restScaleCanvas = Math.min(video.widthPx / pageW, video.heightPx / pageH);
            for (const r of [r1, r2]) {
              expect(r.x, label).toBeGreaterThanOrEqual(-1e-6);
              expect(r.y, label).toBeGreaterThanOrEqual(-1e-6);
              expect(r.x + r.width, label).toBeLessThanOrEqual(pageW + 1e-6);
              expect(r.y + r.height, label).toBeLessThanOrEqual(pageH + 1e-6);
              const effScale = Math.min(video.widthPx / r.width, video.heightPx / r.height);
              expect(effScale / restScaleCanvas, label).toBeLessThanOrEqual(2.6 + 1e-5);
            }
            if (kpiRect !== undefined) {
              expect(r1.x, label).toBeLessThanOrEqual(kpiRect.x + 1e-5);
              expect(r1.x + r1.width, label).toBeGreaterThanOrEqual(
                kpiRect.x + kpiRect.width - 1e-5,
              );
              expect(r1.y, label).toBeLessThanOrEqual(kpiRect.y + 1e-5);
              expect(r1.y + r1.height, label).toBeGreaterThanOrEqual(
                kpiRect.y + kpiRect.height - 1e-5,
              );
            }
            if (spanRects !== undefined) {
              for (const sr of spanRects) {
                expect(r2.x, label).toBeLessThanOrEqual(sr.x + 1e-5);
                expect(r2.x + r2.width, label).toBeGreaterThanOrEqual(sr.x + sr.width - 1e-5);
                expect(r2.y, label).toBeLessThanOrEqual(sr.y + 1e-5);
                expect(r2.y + r2.height, label).toBeGreaterThanOrEqual(sr.y + sr.height - 1e-5);
              }
            }
            expect(r1.x, label).toBeGreaterThan(r2.x + 20);
            expect(trP3.transition.fromState?.camera?.rect, label).toEqual(r2);
          }
        }
      }
    }

    // Inline span emphasisBoxes resolve with tight defaults and render cleanly on 1920x1080 via WASM.
    const thesisBeat = widescreenTl.scenes[0]?.beats[1];
    expect(thesisBeat?.beatId).toBe("p1-thesis");
    if (thesisBeat !== undefined) {
      const midSpanFrame = Math.floor((thesisBeat.startFrame + thesisBeat.endFrame) * 0.65);
      const unit = widescreenTl.stateAt(midSpanFrame);
      expect(unit.type).toBe("frame");
      if (unit.type === "frame") {
        const spanBox = (unit.state.emphasisBoxes ?? []).find(
          (eb) => eb.region.type === "target" && eb.region.target.type === "span",
        );
        expect(spanBox).toBeDefined();
        expect(spanBox?.padding).toBe(1.5);
        expect(spanBox?.radius).toBe(2.0);

        using sess = openRasterSession(compiled, {
          size: { type: "canvas", width: 640, height: 360 },
        });
        const frame = sess.renderFrame(unit.page, unit.state);
        expect(frame.width).toBe(640);
        expect(frame.height).toBe(360);
      }
    }
  }, 30_000);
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

  it("checks deck-16x9.ts, brief-4x5.ts, and tearsheet-letter.ts cleanly via --font-dir with zero preset, cross-example, or legacy SVG diagram artifacts", async () => {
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
        const layout = runCli(["check", input, "--font-dir", EXAMPLE_ZH_FONTS_DIR, "-f", "layout"]);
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
        const layout = runCli(["check", input, "--font-dir", EXAMPLE_ZH_FONTS_DIR, "-f", "layout"]);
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
      const renderA = runCli(["render", input, "--font-dir", EXAMPLE_ZH_FONTS_DIR, "-o", pdfA]);
      const renderB = runCli(["render", input, "--font-dir", EXAMPLE_ZH_FONTS_DIR, "-o", pdfB]);
      expect(renderA.status, `${entry.file} render A: ${renderA.stderr}`).toBe(0);
      expect(renderB.status, `${entry.file} render B: ${renderB.stderr}`).toBe(0);
      const bytesA = readFileSync(pdfA);
      const bytesB = readFileSync(pdfB);
      expect(bytesA.subarray(0, 8).toString("ascii")).toBe("%PDF-1.7");
      expect(bytesA.equals(bytesB)).toBe(true);

      const pptxA = join(outDir, `${entry.file}.a.pptx`);
      const pptxB = join(outDir, `${entry.file}.b.pptx`);
      const pptxRenderA = runCli([
        "render",
        input,
        "--font-dir",
        EXAMPLE_ZH_FONTS_DIR,
        "-o",
        pptxA,
      ]);
      const pptxRenderB = runCli([
        "render",
        input,
        "--font-dir",
        EXAMPLE_ZH_FONTS_DIR,
        "-o",
        pptxB,
      ]);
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
          "--font-dir",
          EXAMPLE_ZH_FONTS_DIR,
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

    const fontFiles = listFontDirFiles(EXAMPLE_ZH_FONTS_DIR, REPO_ROOT);
    using fonts = loadFonts(fontFiles, { baseDir: REPO_ROOT });
    using compiled = compile(doc, { fonts, baseDir });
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

describe("examples/boarding-pass E2E showcase", () => {
  it("rejects mixed-size boarding-pass-ar.ts for PPTX and emits deterministic 2-slide RTL PPTX on uniform passes", async () => {
    const input = resolve(EXAMPLE_BOARDING_DIR, "boarding-pass-ar.ts");
    const outDir = makeTempDir();
    const blockedDir = join(outDir, "mixed-boarding");
    const blockedPptx = join(blockedDir, "boarding.pptx");
    const mixed = runCli([
      "render",
      input,
      "--font-dir",
      EXAMPLE_BOARDING_FONTS_DIR,
      "-o",
      blockedPptx,
    ]);
    expect(mixed.status).toBe(2);
    expect(mixed.stderr).toContain("PPTX_EMIT_FAILED");
    expect(mixed.stderr).toContain("page 3");
    expect(existsSync(blockedPptx)).toBe(false);
    expect(existsSync(blockedDir)).toBe(false);

    const { doc, baseDir } = await loadExampleBuiltDocument(input);
    const uniformPasses = buildUniformSliceDocument(doc, (pages) => pages.slice(0, 2));
    expect(uniformPasses.spec.pages).toHaveLength(2);

    const fontFiles = listFontDirFiles(EXAMPLE_BOARDING_FONTS_DIR, REPO_ROOT);
    using fonts = loadFonts(fontFiles, { baseDir: REPO_ROOT });
    using compiled = compile(uniformPasses, { fonts, baseDir });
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
    const { storyboard } = await loadStoryboardInput(storyboardPath, undefined, io);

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
      estimate: true,
      thresholds: { warnUnreferencedTargets: true },
    });
    expect(checkResult.hasErrors).toBe(false);
    expect(checkResult.durationSource).toBe("estimate");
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

    // Pronunciations expansion vs verbatim `say` escape hatch (`econ-bridge`).
    const coverKpis = checkResult.videoReport.scenes[0]?.beats[1];
    expect(coverKpis?.beatId).toBe("cover-kpis");
    expect(coverKpis?.spokenText).toContain("terabits per second");
    expect(coverKpis?.spokenText).toContain("picojoules per bit");
    const econBridge = checkResult.videoReport.scenes[3]?.beats[0];
    expect(econBridge?.beatId).toBe("econ-bridge");
    expect(econBridge?.spokenText).toBe(storyboard.scenes[3]?.beats[0]?.say);

    // Timeline invariants: equal-zoom horizontal Sankey pan + mid-beat release, and fade/slide transitions.
    const tl = solveVideoTimeline({
      storyboard,
      targets,
      video: checkResult.videoReport.video,
      estimateMissingDurations: true,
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
      const tMid1 = flowPanBeat.startSec + 0.25 * flowPanBeat.speechDurationSec;
      const tMid2 = flowPanBeat.startSec + 0.62 * flowPanBeat.speechDurationSec;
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
    const cliCheck = runCli(
      [
        "video",
        "check",
        slidesPath,
        storyboardPath,
        "--estimate",
        "--warn-unreferenced-targets",
        "-f",
        "json",
      ],
      { PATH: "" },
    );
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
    const cliRender = runCli(
      [
        "video",
        "render",
        slidesPath,
        storyboardPath,
        "--draft",
        "--estimate",
        "-o",
        mp4Path,
        "--srt",
        srtPath,
        "--vtt",
        vttPath,
        "-f",
        "json",
        "-q",
      ],
      envWithoutTtsKeys(),
    );
    expect(cliRender.status, cliRender.stderr).toBe(0);
    expect(cliRender.stderr).toBe("");
    const renderJson = expectRecord(JSON.parse(cliRender.stdout), "orbital video render JSON");
    expect(renderJson.quality).toBe("draft");
    expect(renderJson.video).toEqual({ widthPx: 1280, heightPx: 720, fps: 15 });
    expect(renderJson.warningCount).toBe(0);
    expect(renderJson.captionCueCount).toBe(13);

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

  it("audits FFmpeg-free and renders orbital-keynote draft MP4 with an ephemeral looping --music MP3 bed (Scenario 6)", async () => {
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

    // FFmpeg-free video check accepts --music and reports resolved musicPath
    const cliCheck = runCli(
      [
        "video",
        "check",
        slidesPath,
        storyboardPath,
        "--estimate",
        "--music",
        musicMp3Path,
        "-f",
        "json",
      ],
      { PATH: "" },
    );
    expect(cliCheck.status, cliCheck.stderr).toBe(0);
    expect(cliCheck.stderr).toBe("");
    const checkJson = expectRecord(JSON.parse(cliCheck.stdout), "orbital music check JSON");
    const checkVideoReport = expectRecord(checkJson.video, "orbital music check report");
    expect(checkJson.hasErrors).toBe(false);
    expect(checkJson.musicPath).toBe(musicMp3Path);
    expect(checkVideoReport.errorCount).toBe(0);
    expect(checkVideoReport.warningCount).toBe(0);

    // Draft MP4 render with looping --music bed under --estimate produces non-silent music audio
    const mp4Path = join(outDir, "orbital-keynote-music.mp4");
    const cliRender = runCli(
      [
        "video",
        "render",
        slidesPath,
        storyboardPath,
        "--draft",
        "--estimate",
        "--width",
        "640",
        "--height",
        "360",
        "--music",
        musicMp3Path,
        "-o",
        mp4Path,
        "-f",
        "json",
        "-q",
      ],
      envWithoutTtsKeys(),
    );
    expect(cliRender.status, cliRender.stderr).toBe(0);
    expect(cliRender.stderr).toBe("");
    const renderJson = expectRecord(JSON.parse(cliRender.stdout), "orbital music render JSON");
    const loudness = expectRecord(renderJson.loudness, "orbital music loudness");
    expect(renderJson.musicPath).toBe(musicMp3Path);
    expect(renderJson.warningCount).toBe(0);
    expect(["linear", "dynamic"]).toContain(loudness.normalizationType);
    expect(typeof loudness.outputLufs).toBe("number");
    expect(Number(loudness.outputLufs)).toBeGreaterThan(-25);
    expect(Number(loudness.outputLufs)).toBeLessThan(-19);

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
});
