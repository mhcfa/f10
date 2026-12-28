import { spawnSync } from "node:child_process";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

import { afterAll, beforeAll, describe, expect, it } from "vitest";

import {
  F10Error,
  FontSet,
  appendFallbackFonts,
  areaSeries,
  barHighlight,
  barSeries,
  box,
  bridgeDelta,
  bridgeTotal,
  bubble,
  bubbleSeries,
  callout,
  categoryBand,
  categoryLine,
  chart,
  document,
  donut,
  exhibit,
  extendTheme,
  flex,
  footballField,
  footballFieldRange,
  grid,
  gridItem,
  groupedBars,
  groupedHorizontalBars,
  groupedTreemap,
  growthArrow,
  horizontalBars,
  isF10Error,
  lineOverlay,
  lineSeries,
  multiScenarioLines,
  page,
  pageSize,
  pie,
  pieSlice,
  pointMarker,
  referenceLine,
  row,
  sankey,
  sankeyLink,
  sankeyNode,
  sankeyStage,
  scatter,
  scatterSeries,
  stack,
  stackedArea,
  stackedHorizontalBars,
  stackedTimelineBars,
  text,
  theme,
  timelineBars,
  treemap,
  treemapGroup,
  treemapItem,
  valueBand,
  varianceBridge,
  xBand,
  xReferenceLine,
  xyCallout,
  xyLineSeries,
  xyLines,
  xyPointMarker,
  yBand,
  yReferenceLine,
} from "../src/index.js";
import type { ChartThemeSpec, ErrorCode, ThemeSpec } from "../src/index.js";
import { compile, initNode, withFallbackFonts } from "../src/node/index.js";
import {
  DEFAULT_SYNTHETIC_CJK_FAMILY,
  buildSyntheticCjkFont,
} from "./helpers/synthetic-cjk-font.js";
import { parseZip } from "./helpers/zip.js";

const PDF_HEADER = "%PDF-1.7";
const REPO_ROOT = resolve(dirname(fileURLToPath(import.meta.url)), "../..");
const DIST_BIN_PATH = resolve(REPO_ROOT, "dist/node/bin.js");
const PT_RE = String.raw`\d+(?:\.\d+)?`;
const PLOT_BOX_RE = String.raw`plotBox: ${PT_RE}x${PT_RE}pt \(L${PT_RE} T${PT_RE} R${PT_RE} B${PT_RE}\)`;

let tempDir = "";
let cjkFontPath = "";
let cjkFontBytes: Uint8Array = new Uint8Array(0);

function pdfHeaderOf(bytes: Uint8Array): string {
  return new TextDecoder().decode(bytes.subarray(0, 8));
}

function expectF10Error(
  fn: () => unknown,
  expectedCode: ErrorCode,
  expectedAstPath?: string,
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
  return caught;
}

function makeLightChartTheme(): ChartThemeSpec {
  return {
    fontRole: "sans",
    series: ["accent", "#0F766E", "#D97706", "#7C3AED"],
    actualColor: "accent",
    forecastColor: "#93C5FD",
    positiveColor: "#166534",
    negativeColor: "#991B1B",
    mutedBarColor: "#A1A1A1",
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
}

function makeLightTheme(): ThemeSpec {
  return theme({
    colors: {
      canvas: "#FFFFFF",
      surface: "#F8FAFC",
      ink: "#0F172A",
      muted: "#475569",
      accent: "#1D4ED8",
      border: "#CBD5E1",
    },
    fonts: {
      sans: ["Instrument Sans"],
      mono: ["JetBrains Mono"],
    },
    textStyles: {
      title: {
        fontRole: "sans",
        size: 16,
        weight: 700,
        leading: 20,
        color: "ink",
      },
      exhibitTitle: {
        fontRole: "sans",
        size: 12,
        weight: 600,
        leading: 16,
        color: "ink",
      },
      subtitle: {
        fontRole: "sans",
        size: 9,
        weight: 400,
        leading: 12,
        color: "muted",
      },
      source: {
        fontRole: "sans",
        size: 8,
        weight: 400,
        leading: 11,
        color: "muted",
      },
      body: {
        fontRole: "sans",
        size: 10,
        weight: 400,
        leading: 14,
        color: "ink",
      },
    },
    chart: makeLightChartTheme(),
  });
}

function makeDarkTheme(light: ThemeSpec): ThemeSpec {
  return extendTheme(light, {
    colors: {
      canvas: "#0F172A",
      surface: "#1E293B",
      ink: "#F8FAFC",
      muted: "#94A3B8",
      accent: "#38BDF8",
      border: "#334155",
    },
    chart: {
      series: ["accent", "#34D399", "#FBBF24", "#C084FC"],
      actualColor: "accent",
      forecastColor: "#0284C7",
      forecastZoneFill: "#1E293B",
      legendCardFill: "#0F172A",
      calloutFill: "#1E293B",
      markerHaloColor: "canvas",
      referenceLineColor: "#F87171",
    },
  });
}

beforeAll(() => {
  initNode();
  tempDir = mkdtempSync(join(tmpdir(), "f10-s22-charts-"));
  cjkFontBytes = buildSyntheticCjkFont();
  cjkFontPath = join(tempDir, "test-cjk.ttf");
  writeFileSync(cjkFontPath, cjkFontBytes);
});

afterAll(() => {
  if (tempDir.length > 0) {
    rmSync(tempDir, { recursive: true, force: true });
  }
});

describe("Scenario 5: End-to-end TS -> WASM chart compilation (light & dark themes, exhibit, f64 scale, determinism)", () => {
  it("compiles a multi-page light/dark chart deck with exhibit(), marks, and > f32::MAX f64 data to bit-identical PDF bytes", () => {
    const light = makeLightTheme();
    const dark = makeDarkTheme(light);

    const buildDeck = () =>
      document({
        metadata: { title: "S22 Financial Charts Deck" },
        defaultPageSize: pageSize("16:9", "landscape"),
        themes: { light, dark },
        defaultTheme: "light",
        pages: [
          page(
            { id: "light-spread", bookmark: "Light Exhibits", fill: "canvas" },
            box(
              { padding: 28 },
              grid(
                {
                  cols: 2,
                  rows: [{ type: "fr", weight: 1 }],
                  colGap: 20,
                  align: "stretch",
                  valign: "stretch",
                },
                [
                  gridItem(
                    { col: 0, row: 0 },
                    exhibit({
                      title: text("exhibitTitle", "Consolidated Revenue Trajectory"),
                      subtitle: text("subtitle", "USD millions, FY22–FY26E"),
                      body: chart(
                        timelineBars({
                          categories: ["FY22", "FY23", "FY24", "FY25E", "FY26E"],
                          values: [410, 485, 560, 645, 740],
                          forecastStart: 3,
                          actualLabel: "Actual",
                          forecastLabel: "Consensus",
                          axisLabel: "USD M",
                          valueFmt: "${:,.0f}M",
                          showValues: true,
                          legendLoc: "top",
                          marks: [
                            referenceLine(600, { label: "Target $600M", lineStyle: "dashed" }),
                            callout({ categoryIndex: 4, value: 740, text: "+15% YoY" }),
                          ],
                        }),
                        { label: "rev-bars" },
                      ),
                      source: text("source", "Source: Company filings and consensus estimates."),
                      gap: 8,
                      headerGap: 2,
                      padding: 12,
                      fill: "surface",
                      stroke: { weight: 0.75, color: "border" },
                      radius: 6,
                      label: "rev-exhibit",
                    }),
                  ),
                  gridItem(
                    { col: 1, row: 0 },
                    exhibit({
                      title: text("exhibitTitle", "Operating Margin Scenarios"),
                      subtitle: text("subtitle", "Percent of revenue, sparse downside history"),
                      body: chart(
                        multiScenarioLines({
                          categories: ["FY22", "FY23", "FY24", "FY25E", "FY26E"],
                          series: [
                            lineSeries("Bull", [18.2, 20.1, 22.4, 25.0, 27.8], {
                              marker: "circle",
                            }),
                            lineSeries("Base", [18.2, 19.5, 21.0, 22.6, 24.1], {
                              lineStyle: "solid",
                              marker: "square",
                            }),
                            lineSeries("Bear", [null, null, 18.0, 17.2, 16.5], {
                              lineStyle: "dashed",
                              marker: "triangleDown",
                            }),
                          ],
                          forecastStart: 3,
                          axisLabel: "Margin (%)",
                          valueFmt: "{:.1f}%",
                          endLabels: "nameAndValue",
                          marks: [
                            referenceLine(20.0, { label: "20% Floor", lineStyle: "dotted" }),
                            callout({ categoryIndex: 3, value: 25.0, text: "Inflection" }),
                          ],
                        }),
                        { label: "margin-lines" },
                      ),
                      source: text("source", "Source: Internal scenario model."),
                      gap: 8,
                      headerGap: 2,
                      padding: 12,
                      fill: "surface",
                      stroke: { weight: 0.75, color: "border" },
                      radius: 6,
                      label: "margin-exhibit",
                    }),
                  ),
                ],
              ),
            ),
          ),
          page(
            { id: "dark-spread", bookmark: "Dark & F64 Scale", theme: "dark", fill: "canvas" },
            box(
              { padding: 28 },
              stack({ gap: 16, align: "stretch" }, [
                text("title", "Scoped Dark Theme & Extreme f64 Data"),
                flex(
                  1,
                  exhibit({
                    title: text("exhibitTitle", "Large-Scale f64 Series (> f32::MAX)"),
                    subtitle: text("subtitle", "Verifies f64 transport without f32 overflow"),
                    body: chart(
                      timelineBars({
                        categories: ["T1", "T2", "T3", "T4"],
                        values: [1e45, 2.2e45, 3.1e45, 4.0e45],
                        forecastStart: 2,
                        showValues: false,
                        yLim: [0, 5e45],
                        marks: [referenceLine(2.5e45, { label: "Midpoint" })],
                      }),
                      { label: "f64-bars" },
                    ),
                    gap: 6,
                    headerGap: 2,
                    padding: 12,
                    fill: "surface",
                    stroke: { weight: 0.75, color: "border" },
                    radius: 6,
                    label: "f64-exhibit",
                  }),
                ),
              ]),
            ),
          ),
        ],
      });

    using compiledA = compile(buildDeck());
    using compiledB = compile(buildDeck());

    expect(compiledA.diagnostics()).toEqual([]);
    expect(compiledA.hasErrors()).toBe(false);

    const summary = compiledA.summary();
    expect(summary.canEmitPdf).toBe(true);
    expect(summary.errorCount).toBe(0);
    expect(summary.pageCount).toBe(2);
    expect(summary.pages[0]?.theme).toBe("light");
    expect(summary.pages[1]?.theme).toBe("dark");

    const md = compiledA.toMarkdown("layout");
    expect(md).toContain("`chart` (`rev-bars`)");
    expect(md).toContain("| timelineBars | plotBox:");
    expect(md).toContain("`chart` (`margin-lines`)");
    expect(md).toContain("| multiScenarioLines | plotBox:");
    expect(md).toContain("`chart` (`f64-bars`)");
    expect(md).toMatch(/\| timelineBars \| plotBox: \d+(?:\.\d+)?x\d+(?:\.\d+)?pt/);
    expect(md).toMatch(/\| multiScenarioLines \| plotBox: \d+(?:\.\d+)?x\d+(?:\.\d+)?pt/);

    const pdfA1 = compiledA.emitPdf();
    const pdfA2 = compiledA.emitPdf();
    const pdfB = compiledB.emitPdf();
    expect(pdfHeaderOf(pdfA1)).toBe(PDF_HEADER);
    expect(pdfA1.byteLength).toBeGreaterThan(2_000);
    expect(Buffer.compare(Buffer.from(pdfA1), Buffer.from(pdfA2))).toBe(0);
    expect(Buffer.compare(Buffer.from(pdfA1), Buffer.from(pdfB))).toBe(0);
  });

  it("stretches centered titles and right-aligned sources to full inner width inside framed exhibits", () => {
    const light = makeLightTheme();
    const doc = document({
      defaultPageSize: { width: 500, height: 320 },
      themes: { light },
      defaultTheme: "light",
      pages: [
        page(
          { id: "framed", fill: "canvas" },
          box(
            { padding: 20 },
            grid(
              {
                cols: 1,
                rows: [{ type: "pt", value: 260 }],
                align: "stretch",
                valign: "stretch",
              },
              [
                gridItem(
                  { col: 0, row: 0 },
                  exhibit({
                    title: text("exhibitTitle", "Centered Title", {
                      align: "center",
                      label: "framed-title",
                    }),
                    subtitle: text("subtitle", "Right Subtitle", {
                      align: "end",
                      label: "framed-subtitle",
                    }),
                    body: chart(timelineBars({ categories: ["A", "B"], values: [10, 20] }), {
                      label: "framed-chart",
                    }),
                    source: text("source", "Right Source", {
                      align: "end",
                      label: "framed-source",
                    }),
                    gap: 6,
                    headerGap: 2,
                    padding: 12,
                    fill: "surface",
                    label: "framed-exhibit",
                  }),
                ),
              ],
            ),
          ),
        ),
      ],
    });

    using compiled = compile(doc);
    expect(compiled.diagnostics()).toEqual([]);
    const md = compiled.toMarkdown("layout");
    // 500 - 2*20 (page box) = 460pt outer exhibit; 460 - 2*12 (exhibit padding) = 436pt inner width.
    expect(md).toContain("`text` (`framed-title`) [32,32 436x16pt]");
    expect(md).toContain("`text` (`framed-subtitle`) [32,50 436x12pt]");
    expect(md).toContain("`text` (`framed-source`) [32,257 436x11pt]");
  });
});

function buildCjkChartDoc(activeTheme: ThemeSpec) {
  return document({
    metadata: { title: "CJK Chart Parity" },
    defaultPageSize: { width: 560, height: 320 },
    themes: { light: activeTheme },
    defaultTheme: "light",
    pages: [
      page(
        { id: "cjk-chart", fill: "canvas" },
        box(
          { padding: 20 },
          chart(
            timelineBars({
              categories: ["年度1", "年度2", "年度3"],
              values: [120, 185, 240],
              axisLabel: "收入亿元",
              valueFmt: "{:,.0f}",
              marks: [
                referenceLine(160, { label: "目标" }),
                callout({ categoryIndex: 2, value: 240, text: "峰值" }),
              ],
            }),
            { label: "cjk-bars" },
          ),
        ),
      ),
    ],
  });
}

describe("Scenario 6: 'tnum' 1 tabular digits and hermetic synthetic CJK chart parity", () => {
  it("shapes numeric chart labels with 'tnum' 1 tabular width parity (falsifiable vs proportional Name-only labels)", () => {
    const light = makeLightTheme();

    const makeLinesDoc = (
      seriesName: string,
      terminalValue: number,
      endLabels: "nameAndValue" | "name",
    ) =>
      document({
        defaultPageSize: { width: 480, height: 280 },
        themes: { light },
        defaultTheme: "light",
        pages: [
          page(
            { id: "tnum", fill: "canvas" },
            box(
              { padding: 16 },
              chart(
                multiScenarioLines({
                  categories: ["Q1", "Q2"],
                  series: [lineSeries(seriesName, [100_000, terminalValue])],
                  yLim: [0, 1_000_000],
                  valueFmt: "{:,.0f}",
                  endLabels,
                }),
                { label: "tnum-lines" },
              ),
            ),
          ),
        ],
      });

    // Under `nameAndValue` (`'tnum' 1`), "S 111,111" and "S 888,888" have identical tabular advance,
    // yielding identical right-edge label padding and identical `plotBox` width.
    using tnumOnes = compile(makeLinesDoc("S", 111_111, "nameAndValue"));
    using tnumEights = compile(makeLinesDoc("S", 888_888, "nameAndValue"));
    expect(tnumOnes.diagnostics()).toEqual([]);
    expect(tnumEights.diagnostics()).toEqual([]);

    const tnumOnesPlot = tnumOnes
      .toMarkdown("layout")
      .match(/plotBox: (\d+(?:\.\d+)?x\d+(?:\.\d+)?pt)/)?.[1];
    const tnumEightsPlot = tnumEights
      .toMarkdown("layout")
      .match(/plotBox: (\d+(?:\.\d+)?x\d+(?:\.\d+)?pt)/)?.[1];
    expect(tnumOnesPlot).toBeDefined();
    expect(tnumOnesPlot).toBe(tnumEightsPlot);

    // Control (proportional `name` mode without `tnum`): "S 111,111" is narrower than "S 888,888"
    // in Instrument Sans, yielding a measurably wider `plotBox` for the "1" string.
    using propOnes = compile(makeLinesDoc("S 111,111", 100_000, "name"));
    using propEights = compile(makeLinesDoc("S 888,888", 100_000, "name"));
    expect(propOnes.diagnostics()).toEqual([]);
    expect(propEights.diagnostics()).toEqual([]);

    const propOnesPlot = propOnes
      .toMarkdown("layout")
      .match(/plotBox: (\d+(?:\.\d+)?x\d+(?:\.\d+)?pt)/)?.[1];
    const propEightsPlot = propEights
      .toMarkdown("layout")
      .match(/plotBox: (\d+(?:\.\d+)?x\d+(?:\.\d+)?pt)/)?.[1];
    expect(propOnesPlot).toBeDefined();
    expect(propEightsPlot).toBeDefined();
    expect(propOnesPlot).not.toBe(propEightsPlot);

    expect(pdfHeaderOf(tnumOnes.emitPdf())).toBe(PDF_HEADER);
    expect(pdfHeaderOf(tnumEights.emitPdf())).toBe(PDF_HEADER);
  });

  it("emits MISSING_GLYPH on CJK chart text under Latin-only fonts and compiles cleanly with hermetic synthetic CJK font via FontSet.register and withFallbackFonts", () => {
    const latinTheme = makeLightTheme();

    // 1. Latin-only bundled fonts -> MISSING_GLYPH on chart node, blocking emitPdf() with EMIT_BLOCKED.
    using latinCompiled = compile(buildCjkChartDoc(latinTheme));
    const missingDiags = latinCompiled.diagnostics();
    expect(missingDiags.length).toBeGreaterThanOrEqual(1);
    expect(missingDiags.some((d) => d.code === "MISSING_GLYPH")).toBe(true);
    const chartMissing = missingDiags.find((d) => d.code === "MISSING_GLYPH");
    expect(chartMissing?.astPath).toBe("pages[0].root.child");
    expect(chartMissing?.label).toBe("cjk-bars");
    expect(latinCompiled.hasErrors()).toBe(true);
    expect(latinCompiled.summary().canEmitPdf).toBe(false);
    expectF10Error(() => latinCompiled.emitPdf(), "EMIT_BLOCKED");

    // 2. In-memory synthetic CJK font registered via FontSet.register + appendFallbackFonts -> 0 diagnostics, valid PDF.
    using regFonts = FontSet.withBundledLatin();
    const addedFaces = regFonts.register(cjkFontBytes);
    expect(addedFaces.some((f) => f.family === DEFAULT_SYNTHETIC_CJK_FAMILY)).toBe(true);
    const themeViaRegister = appendFallbackFonts(latinTheme, {
      sans: [DEFAULT_SYNTHETIC_CJK_FAMILY],
    });
    using regCompiled = compile(buildCjkChartDoc(themeViaRegister), { fonts: regFonts });
    expect(regCompiled.diagnostics()).toEqual([]);
    expect(regCompiled.summary().canEmitPdf).toBe(true);
    const pdfViaRegister = regCompiled.emitPdf();
    expect(pdfHeaderOf(pdfViaRegister)).toBe(PDF_HEADER);

    // 3. Disk synthetic CJK font loaded via withFallbackFonts -> 0 diagnostics, bit-identical PDF bytes.
    using diskFonts = FontSet.withBundledLatin();
    const themeViaDisk = withFallbackFonts(latinTheme, diskFonts, { sans: cjkFontPath });
    expect(themeViaDisk.fonts.sans).toEqual(["Instrument Sans", DEFAULT_SYNTHETIC_CJK_FAMILY]);
    expect(themeViaDisk.chart).toEqual(latinTheme.chart);

    using diskCompiled = compile(buildCjkChartDoc(themeViaDisk), { fonts: diskFonts });
    expect(diskCompiled.diagnostics()).toEqual([]);
    expect(diskCompiled.summary().canEmitPdf).toBe(true);
    const pdfViaDisk = diskCompiled.emitPdf();
    expect(Buffer.compare(Buffer.from(pdfViaRegister), Buffer.from(pdfViaDisk))).toBe(0);
  });
});

describe("Scenario 7: Chart error/diagnostic lifecycle & debug X-ray PDF", () => {
  it("throws Pass 1 fail-fast F10Error for MISSING_CHART_THEME and INVALID_CHART with exact 0-based astPaths", () => {
    const lightWithChart = makeLightTheme();
    const chartless = extendTheme(lightWithChart, { chart: null });

    // MISSING_CHART_THEME at root
    const missingThemeDoc = document({
      defaultPageSize: { width: 480, height: 280 },
      themes: { bare: chartless },
      defaultTheme: "bare",
      pages: [
        page(
          { id: "p1" },
          chart(timelineBars({ categories: ["A"], values: [10] }), { label: "no-chart-theme" }),
        ),
      ],
    });
    expectF10Error(() => compile(missingThemeDoc), "MISSING_CHART_THEME", "pages[0].root");

    // MISSING_CHART_THEME via scoped box.theme switch
    const scopedMissingDoc = document({
      defaultPageSize: { width: 480, height: 280 },
      themes: { light: lightWithChart, bare: chartless },
      defaultTheme: "light",
      pages: [
        page(
          { id: "p1" },
          box({ theme: "bare" }, chart(timelineBars({ categories: ["A"], values: [10] }))),
        ),
      ],
    });
    expectF10Error(() => compile(scopedMissingDoc), "MISSING_CHART_THEME", "pages[0].root.child");

    // INVALID_CHART: values length mismatch
    const mismatchDoc = document({
      defaultPageSize: { width: 480, height: 280 },
      themes: { light: lightWithChart },
      defaultTheme: "light",
      pages: [page({ id: "p1" }, chart(timelineBars({ categories: ["A", "B"], values: [10] })))],
    });
    expectF10Error(() => compile(mismatchDoc), "INVALID_CHART", "pages[0].root.spec.values");

    // INVALID_CHART: inverted yLim (min >= max)
    const badYLimDoc = document({
      defaultPageSize: { width: 480, height: 280 },
      themes: { light: lightWithChart },
      defaultTheme: "light",
      pages: [
        page(
          { id: "p1" },
          chart(
            multiScenarioLines({
              categories: ["Q1", "Q2"],
              series: [lineSeries("Base", [10, 20])],
              yLim: [50, 10],
            }),
          ),
        ),
      ],
    });
    expectF10Error(() => compile(badYLimDoc), "INVALID_CHART", "pages[0].root.spec.yLim");

    // INVALID_CHART: callout categoryIndex out of range
    const badCalloutDoc = document({
      defaultPageSize: { width: 480, height: 280 },
      themes: { light: lightWithChart },
      defaultTheme: "light",
      pages: [
        page(
          { id: "p1" },
          chart(
            timelineBars({
              categories: ["FY24", "FY25"],
              values: [10, 20],
              marks: [callout({ categoryIndex: 5, value: 20, text: "OOB" })],
            }),
          ),
        ),
      ],
    });
    expectF10Error(
      () => compile(badCalloutDoc),
      "INVALID_CHART",
      "pages[0].root.spec.marks[0].categoryIndex",
    );
  });

  it("collects CHART_TOO_SMALL, CHART_LABEL_COLLISION, and UNBOUNDED_SIZE in Pass 3, blocks emitPdf(), and emits deterministic debug X-ray PDFs", () => {
    const light = makeLightTheme();

    // 1. CHART_TOO_SMALL
    const smallDoc = document({
      defaultPageSize: { width: 320, height: 200 },
      themes: { light },
      defaultTheme: "light",
      pages: [
        page(
          { id: "too-small", fill: "canvas" },
          box(
            { padding: 12 },
            chart(
              timelineBars({
                categories: ["FY22", "FY23", "FY24"],
                values: [10, 20, 30],
                axisLabel: "Revenue",
              }),
              { width: 90, height: 55, label: "cramped-bars" },
            ),
          ),
        ),
      ],
    });
    using smallCompiled = compile(smallDoc);
    expect(smallCompiled.diagnostics().some((d) => d.code === "CHART_TOO_SMALL")).toBe(true);
    expect(smallCompiled.hasErrors()).toBe(true);
    expect(smallCompiled.summary().canEmitPdf).toBe(false);
    expectF10Error(() => smallCompiled.emitPdf(), "EMIT_BLOCKED");
    const smallDebug1 = smallCompiled.emitDebugPdf();
    const smallDebug2 = smallCompiled.emitDebugPdf();
    expect(pdfHeaderOf(smallDebug1)).toBe(PDF_HEADER);
    expect(Buffer.compare(Buffer.from(smallDebug1), Buffer.from(smallDebug2))).toBe(0);

    // 2. CHART_LABEL_COLLISION (dense bars with wide formatted value labels in a narrow chart)
    const collisionDoc = document({
      defaultPageSize: { width: 360, height: 260 },
      themes: { light },
      defaultTheme: "light",
      pages: [
        page(
          { id: "collision", fill: "canvas" },
          box(
            { padding: 12 },
            chart(
              timelineBars({
                categories: ["C1", "C2", "C3", "C4", "C5", "C6", "C7", "C8"],
                values: [123_456, 123_457, 123_458, 123_459, 123_460, 123_461, 123_462, 123_463],
                valueFmt: "${:,.0f}",
                showValues: true,
              }),
              { width: 220, height: 180, label: "crowded-bars" },
            ),
          ),
        ),
      ],
    });
    using collisionCompiled = compile(collisionDoc);
    expect(collisionCompiled.diagnostics().some((d) => d.code === "CHART_LABEL_COLLISION")).toBe(
      true,
    );
    expect(collisionCompiled.hasErrors()).toBe(true);
    expectF10Error(() => collisionCompiled.emitPdf(), "EMIT_BLOCKED");
    const collisionDebug1 = collisionCompiled.emitDebugPdf();
    const collisionDebug2 = collisionCompiled.emitDebugPdf();
    expect(pdfHeaderOf(collisionDebug1)).toBe(PDF_HEADER);
    expect(Buffer.compare(Buffer.from(collisionDebug1), Buffer.from(collisionDebug2))).toBe(0);

    // 3. UNBOUNDED_SIZE (chart placed in an auto-height stack slot with no explicit height)
    const unboundedDoc = document({
      defaultPageSize: { width: 480, height: 320 },
      themes: { light },
      defaultTheme: "light",
      pages: [
        page(
          { id: "unbounded", fill: "canvas" },
          box(
            { padding: 16 },
            stack({ align: "stretch" }, [
              chart(timelineBars({ categories: ["A", "B"], values: [10, 20] }), {
                label: "unbounded-chart",
              }),
            ]),
          ),
        ),
      ],
    });
    using unboundedCompiled = compile(unboundedDoc);
    const unboundedDiags = unboundedCompiled.diagnostics();
    expect(unboundedDiags.some((d) => d.code === "UNBOUNDED_SIZE")).toBe(true);
    expect(unboundedDiags.some((d) => d.code === "CHART_TOO_SMALL")).toBe(false);
    expect(unboundedCompiled.hasErrors()).toBe(true);
    expectF10Error(() => unboundedCompiled.emitPdf(), "EMIT_BLOCKED");
    const unboundedDebug1 = unboundedCompiled.emitDebugPdf();
    const unboundedDebug2 = unboundedCompiled.emitDebugPdf();
    expect(pdfHeaderOf(unboundedDebug1)).toBe(PDF_HEADER);
    expect(Buffer.compare(Buffer.from(unboundedDebug1), Buffer.from(unboundedDebug2))).toBe(0);
  });
});

describe("Scenario 9: stackedTimelineBars WASM E2E, f64 boundary, unknown keys, and determinism", () => {
  it("compiles stackedTimelineBars (diverging, forecastStart, marks, f64 > f32::MAX, CJK) deterministically via Node WASM", () => {
    const light = makeLightTheme();
    using cjkFonts = FontSet.withBundledLatin();
    cjkFonts.register(cjkFontBytes);
    const lightCjk = appendFallbackFonts(light, { sans: [DEFAULT_SYNTHETIC_CJK_FAMILY] });

    const doc = document({
      metadata: { title: "Stacked Bars WASM E2E" },
      defaultPageSize: pageSize("16:9"),
      themes: { light: lightCjk },
      defaultTheme: "light",
      pages: [
        page(
          { id: "mix", fill: "canvas" },
          box(
            { padding: 24 },
            chart(
              stackedTimelineBars({
                categories: ["FY22", "FY23", "FY24E", "FY25E"],
                series: [
                  barSeries("Core", [40, 50, 60, 75], { color: "accent" }),
                  false,
                  null,
                  barSeries("Cloud", [20, 30, 45, 60]),
                  barSeries("Rebates", [-5, -0, 0, -10]),
                ],
                forecastStart: 2,
                axisLabel: "Revenue ($M)",
                valueFmt: "${:.0f}M",
                yLim: [-20, 160],
                marks: [
                  undefined,
                  referenceLine(120, { label: "Plan", lineStyle: "dashed" }),
                  callout({ categoryIndex: 3, value: 135, text: "Peak" }),
                ],
              }),
              { label: "rev-mix" },
            ),
          ),
        ),
        page(
          { id: "f64-scale", fill: "canvas" },
          box(
            { padding: 24 },
            chart(
              stackedTimelineBars({
                categories: ["中文", "测试"],
                series: [barSeries("中文", [1e45, 2e45]), barSeries("测试", [5e44, 1e45])],
                yLim: [0, 4e45],
                showTotals: false,
              }),
              { label: "huge-mix" },
            ),
          ),
        ),
      ],
    });

    using compiledA = compile(doc, { fonts: cjkFonts });
    using compiledB = compile(doc, { fonts: cjkFonts });
    expect(compiledA.diagnostics()).toEqual([]);
    expect(compiledA.summary().canEmitPdf).toBe(true);

    const md = compiledA.toMarkdown("layout");
    expect(md).toContain("(`rev-mix`)");
    expect(md).toContain("(`huge-mix`)");
    expect(md.match(/\| stackedTimelineBars \| plotBox:/g)?.length).toBe(2);

    const pdfA = compiledA.emitPdf();
    const pdfB = compiledB.emitPdf();
    expect(pdfHeaderOf(pdfA)).toBe(PDF_HEADER);
    expect(Buffer.compare(Buffer.from(pdfA), Buffer.from(pdfB))).toBe(0);

    const dbgA = compiledA.emitDebugPdf();
    const dbgB = compiledB.emitDebugPdf();
    expect(pdfHeaderOf(dbgA)).toBe(PDF_HEADER);
    expect(Buffer.compare(Buffer.from(dbgA), Buffer.from(dbgB))).toBe(0);
  });

  it("passes unknown own keys through serializeDocumentSpec to Rust deny_unknown_fields and surfaces Pass 1 astPaths", () => {
    const light = makeLightTheme();

    const unknownSpecDoc = {
      defaultPageSize: { width: 480, height: 280 },
      themes: { light },
      defaultTheme: "light",
      pages: [
        {
          type: "page",
          root: {
            type: "chart",
            spec: {
              type: "stackedTimelineBars",
              categories: ["Q1"],
              series: [{ name: "A", values: [10] }],
              showValues: true,
            },
          },
        },
      ],
    };
    expectF10Error(() => Reflect.apply(compile, undefined, [unknownSpecDoc]), "INVALID_JSON");

    const unknownSeriesDoc = {
      defaultPageSize: { width: 480, height: 280 },
      themes: { light },
      defaultTheme: "light",
      pages: [
        {
          type: "page",
          root: {
            type: "chart",
            spec: {
              type: "stackedTimelineBars",
              categories: ["Q1"],
              series: [{ name: "A", values: [10], unknownKey: 1 }],
            },
          },
        },
      ],
    };
    expectF10Error(() => Reflect.apply(compile, undefined, [unknownSeriesDoc]), "INVALID_JSON");

    const overflowDoc = document({
      defaultPageSize: { width: 480, height: 280 },
      themes: { light },
      defaultTheme: "light",
      pages: [
        page(
          { id: "ov" },
          chart(
            stackedTimelineBars({
              categories: ["Q1", "Q2"],
              series: [barSeries("A", [10, 1e308]), barSeries("B", [10, 1e308])],
            }),
          ),
        ),
      ],
    });
    expectF10Error(
      () => compile(overflowDoc),
      "INVALID_CHART",
      "pages[0].root.spec.series[1].values[1]",
    );
  });
});

describe("Scenario 10: groupedBars WASM E2E, light/dark themes, f64 boundary, unknown keys, and determinism", () => {
  it("compiles groupedBars across light and dark themes (mixed-sign, marks, f64 > f32::MAX, CJK) deterministically via Node WASM", () => {
    const light = makeLightTheme();
    using cjkFonts = FontSet.withBundledLatin();
    cjkFonts.register(cjkFontBytes);
    const lightCjk = appendFallbackFonts(light, { sans: [DEFAULT_SYNTHETIC_CJK_FAMILY] });
    const darkCjk = extendTheme(lightCjk, {
      colors: {
        canvas: "#0f172a",
        ink: "#f8fafc",
        accent: "#38bdf8",
      },
      chart: {
        series: ["#38bdf8", "#34d399", "#fbbf24"],
        labelColor: "ink",
        markerHaloColor: "canvas",
        calloutFill: "canvas",
        legendCardFill: "#1e293b",
      },
    });

    const doc = document({
      metadata: { title: "Grouped Bars WASM E2E" },
      defaultPageSize: pageSize("16:9"),
      themes: { light: lightCjk, dark: darkCjk },
      defaultTheme: "light",
      pages: [
        page(
          { id: "light-cluster", fill: "canvas" },
          box(
            { padding: 24 },
            chart(
              groupedBars({
                categories: ["North", "South", "EMEA", "APAC"],
                series: [
                  barSeries("FY23", [40, 50, 62, 35], { color: "accent" }),
                  false,
                  null,
                  barSeries("FY24", [48, -12, 78, 0]),
                  barSeries("FY25", [55, 22, -0, 46]),
                ],
                axisLabel: "Revenue ($M)",
                valueFmt: "${:.0f}M",
                yLim: [-25, 95],
                marks: [
                  undefined,
                  referenceLine(70, { label: "Plan", lineStyle: "dashed" }),
                  callout({ categoryIndex: 2, value: 78, text: "Peak" }),
                ],
              }),
              { label: "rev-cluster" },
            ),
          ),
        ),
        page(
          { id: "dark-f64", theme: "dark", fill: "canvas" },
          box(
            { padding: 24 },
            chart(
              groupedBars({
                categories: ["中文", "测试"],
                series: [barSeries("中文", [1e100, 2e100]), barSeries("测试", [1e100, 1.5e100])],
                yLim: [0, 3e100],
                showValues: false,
                marks: [referenceLine(1.5e100)],
              }),
              { label: "huge-cluster" },
            ),
          ),
        ),
      ],
    });

    using compiledA = compile(doc, { fonts: cjkFonts });
    using compiledB = compile(doc, { fonts: cjkFonts });
    expect(compiledA.diagnostics()).toEqual([]);
    expect(compiledA.summary().canEmitPdf).toBe(true);

    const md = compiledA.toMarkdown("layout");
    expect(md).toContain("(`rev-cluster`)");
    expect(md).toContain("(`huge-cluster`)");
    expect(md.match(/\| groupedBars \| plotBox:/g)?.length).toBe(2);

    const pdfA = compiledA.emitPdf();
    const pdfB = compiledB.emitPdf();
    expect(pdfHeaderOf(pdfA)).toBe(PDF_HEADER);
    expect(Buffer.compare(Buffer.from(pdfA), Buffer.from(pdfB))).toBe(0);

    const dbgA = compiledA.emitDebugPdf();
    const dbgB = compiledB.emitDebugPdf();
    expect(pdfHeaderOf(dbgA)).toBe(PDF_HEADER);
    expect(Buffer.compare(Buffer.from(dbgA), Buffer.from(dbgB))).toBe(0);
  });

  it("passes unknown own keys through serializeDocumentSpec to Rust deny_unknown_fields and surfaces Pass 1 astPaths", () => {
    const light = makeLightTheme();

    for (const extra of [{ forecastStart: 0 }, { showTotals: true }, { groups: [] }]) {
      const unknownSpecDoc = {
        defaultPageSize: { width: 480, height: 280 },
        themes: { light },
        defaultTheme: "light",
        pages: [
          {
            type: "page",
            root: {
              type: "chart",
              spec: {
                type: "groupedBars",
                categories: ["Q1"],
                series: [{ name: "A", values: [10] }],
                ...extra,
              },
            },
          },
        ],
      };
      expectF10Error(() => Reflect.apply(compile, undefined, [unknownSpecDoc]), "INVALID_JSON");
    }

    // Two series holding 1e308 at same category pass Pass 1 (no cumulative stacking sum overflow).
    // Wide page accommodates 309-digit unformatted fixed tick labels without CHART_TOO_SMALL.
    const noStackOverflowDoc = document({
      defaultPageSize: { width: 2400, height: 280 },
      themes: { light },
      defaultTheme: "light",
      pages: [
        page(
          { id: "ok" },
          chart(
            groupedBars({
              categories: ["Q1"],
              series: [barSeries("A", [1e308]), barSeries("B", [1e308])],
              yLim: [0, 1.5e308],
              showValues: false,
            }),
          ),
        ),
      ],
    });
    using compiledOk = compile(noStackOverflowDoc);
    expect(compiledOk.diagnostics()).toEqual([]);
    expect(compiledOk.summary().canEmitPdf).toBe(true);

    // Per-element valueFmt overflow surfaces exact series[s].values[v] astPath.
    const fmtOverflowDoc = document({
      defaultPageSize: { width: 480, height: 280 },
      themes: { light },
      defaultTheme: "light",
      pages: [
        page(
          { id: "fmt-ov" },
          chart(
            groupedBars({
              categories: ["Q1", "Q2"],
              series: [barSeries("A", [1, 2]), barSeries("B", [3, 1e307])],
              valueFmt: "{:.0%}",
              yLim: [0, 100],
            }),
          ),
        ),
      ],
    });
    expectF10Error(
      () => compile(fmtOverflowDoc),
      "INVALID_CHART",
      "pages[0].root.spec.series[1].values[1]",
    );
  });
});

describe("C02 Scenario 9: varianceBridge WASM E2E, scoped light/dark themes, f64 boundary, unknown keys, and determinism", () => {
  it("compiles varianceBridge (nominal, opt-in legend, scoped dark theme, f64 > f32::MAX, marks) deterministically via Node WASM", () => {
    const light = makeLightTheme();
    const dark = makeDarkTheme(light);

    const doc = document({
      metadata: { title: "Variance Bridge WASM E2E" },
      defaultPageSize: pageSize("16:9"),
      themes: { light, dark },
      defaultTheme: "light",
      pages: [
        page(
          { id: "ebitda-bridge", fill: "canvas" },
          box(
            { padding: 20 },
            chart(
              varianceBridge({
                steps: [
                  bridgeTotal("FY25", 100),
                  false,
                  bridgeDelta("Vol", 30),
                  null,
                  bridgeDelta("Mix", -12),
                  undefined,
                  bridgeDelta("Flat", -0),
                  bridgeTotal("FY26", 118),
                ],
                axisLabel: "EBITDA ($M)",
                valueFmt: "${:,.0f}M",
                legendLoc: "top",
                marks: [
                  referenceLine(115, { label: "Plan", lineStyle: "dashed" }),
                  callout({ categoryIndex: 1, value: 130, text: "Peak" }),
                ],
              }),
              { label: "vb-light" },
            ),
          ),
        ),
        page(
          { id: "dark-f64-bridge", fill: "canvas" },
          box(
            { theme: "dark", fill: "canvas", padding: 20 },
            chart(
              varianceBridge({
                steps: [
                  bridgeTotal("Start", 1e100),
                  bridgeDelta("Gain", 5e99),
                  bridgeTotal("End", 1.5e100),
                ],
                yLim: [0, 2e100],
                showValues: false,
                marks: [],
              }),
              { label: "vb-dark-f64" },
            ),
          ),
        ),
      ],
    });

    using compiledA = compile(doc);
    using compiledB = compile(doc);
    expect(compiledA.diagnostics()).toEqual([]);
    expect(compiledA.summary().canEmitPdf).toBe(true);

    const md = compiledA.toMarkdown("layout");
    expect(md).toContain("(`vb-light`)");
    expect(md).toContain("(`vb-dark-f64`)");
    expect(md.match(/\| varianceBridge \| plotBox: /g)?.length).toBe(2);

    const pdfA = compiledA.emitPdf();
    const pdfB = compiledB.emitPdf();
    expect(pdfHeaderOf(pdfA)).toBe(PDF_HEADER);
    expect(Buffer.compare(Buffer.from(pdfA), Buffer.from(pdfB))).toBe(0);
  });

  it("rejects unknown keys via Rust deny_unknown_fields and surfaces Pass 1 astPaths for varianceBridge", () => {
    const light = makeLightTheme();
    const unknownDoc = {
      defaultPageSize: { width: 480, height: 280 },
      themes: { light },
      defaultTheme: "light",
      pages: [
        {
          type: "page",
          root: {
            type: "chart",
            spec: {
              type: "varianceBridge",
              steps: [{ label: "A", kind: "total", value: 10, extraStepField: true }],
            },
          },
        },
      ],
    };
    expectF10Error(() => Reflect.apply(compile, undefined, [unknownDoc]), "INVALID_JSON");

    const overflowDoc = document({
      defaultPageSize: { width: 480, height: 280 },
      themes: { light },
      defaultTheme: "light",
      pages: [
        page(
          { id: "ov" },
          chart(
            varianceBridge({
              steps: [bridgeTotal("A", 1e308), bridgeDelta("B", 1e308)],
            }),
          ),
        ),
      ],
    });
    expectF10Error(
      () => compile(overflowDoc),
      "INVALID_CHART",
      "pages[0].root.spec.steps[1].value",
    );

    const badThemeSlotDoc = {
      defaultPageSize: { width: 480, height: 280 },
      themes: {
        light: {
          ...light,
          chart: {
            ...light.chart,
            mutedBarColor: "noSuchToken",
          },
        },
      },
      defaultTheme: "light",
      pages: [page({ id: "t" }, chart(varianceBridge({ steps: [bridgeTotal("A", 10)] })))],
    };
    expectF10Error(
      () => Reflect.apply(compile, undefined, [badThemeSlotDoc]),
      "UNKNOWN_COLOR_TOKEN",
      'themes["light"].chart.mutedBarColor',
    );

    // Raw chart() rejects sparse array holes with exact astPath.
    const sparseSteps: unknown[] = [];
    sparseSteps[1] = bridgeTotal("B", 20);
    expectF10Error(
      () => Reflect.apply(chart, undefined, [{ type: "varianceBridge", steps: sparseSteps }]),
      "INVALID_VALUE",
      "spec.steps[0]",
    );
  });
});

describe("C03 Scenario 10: horizontalBars & groupedHorizontalBars WASM E2E, f64 boundary, unknown keys, and determinism", () => {
  it("compiles horizontalBars and groupedHorizontalBars (light/dark, highlightIndex, vertical referenceLine, callout, xLim tuple/object, f64 > f32::MAX, CJK) deterministically via Node WASM", () => {
    const light = makeLightTheme();
    using cjkFonts = FontSet.withBundledLatin();
    cjkFonts.register(cjkFontBytes);
    const lightCjk = appendFallbackFonts(light, { sans: [DEFAULT_SYNTHETIC_CJK_FAMILY] });
    const darkCjk = makeDarkTheme(lightCjk);

    const doc = document({
      metadata: { title: "C03 Horizontal Bars WASM E2E" },
      defaultPageSize: pageSize("16:9"),
      themes: { light: lightCjk, dark: darkCjk },
      defaultTheme: "light",
      pages: [
        page(
          { id: "hb-light", fill: "canvas" },
          box(
            { padding: 24 },
            chart(
              horizontalBars({
                categories: ["Alpha", "Beta", "Gamma", "Delta"],
                values: [-25, 100, 62, -0],
                highlightIndex: 1,
                barLabel: "Peers",
                highlightLabel: "Focus",
                axisLabel: "Net Growth ($M)",
                valueFmt: "${:,.0f}M",
                marks: [
                  false,
                  referenceLine(50, { label: "Median", lineStyle: "dashed" }),
                  null,
                  callout({ categoryIndex: 2, value: 62, text: "Watch" }),
                ],
              }),
              { label: "hb-main" },
            ),
          ),
        ),
        page(
          { id: "ghb-dark", theme: "dark", fill: "canvas" },
          box(
            { padding: 24 },
            chart(
              groupedHorizontalBars({
                categories: ["中文", "测试"],
                series: [
                  barSeries("FY25", [40, 65], { color: "accent" }),
                  undefined,
                  barSeries("FY26", [55, 120]),
                ],
                valueFmt: "{:.0f}",
                xLim: [0, 100],
                marks: [referenceLine(80, { label: "Cap" })],
              }),
              { label: "ghb-cjk-clip" },
            ),
          ),
        ),
        page(
          { id: "hb-f64", fill: "canvas" },
          box(
            { padding: 24 },
            chart(
              horizontalBars({
                categories: ["Huge A", "Huge B"],
                values: [1e100, 1.5e100],
                xLim: { min: 0, max: 2e100 },
                showValues: false,
                marks: [],
              }),
              { label: "hb-huge" },
            ),
          ),
        ),
      ],
    });

    using compiledA = compile(doc, { fonts: cjkFonts });
    using compiledB = compile(doc, { fonts: cjkFonts });
    expect(compiledA.diagnostics()).toEqual([]);
    expect(compiledA.summary().canEmitPdf).toBe(true);

    const md = compiledA.toMarkdown("layout");
    expect(md).toContain("(`hb-main`)");
    expect(md).toContain("| horizontalBars | plotBox: ");
    expect(md).toContain("(`ghb-cjk-clip`)");
    expect(md).toMatch(/\| groupedHorizontalBars \| plotBox: .*\| clipped/);

    const pdfA = compiledA.emitPdf();
    const pdfB = compiledB.emitPdf();
    expect(pdfHeaderOf(pdfA)).toBe(PDF_HEADER);
    expect(Buffer.compare(Buffer.from(pdfA), Buffer.from(pdfB))).toBe(0);

    const dbgA = compiledA.emitDebugPdf();
    const dbgB = compiledB.emitDebugPdf();
    expect(pdfHeaderOf(dbgA)).toBe(PDF_HEADER);
    expect(Buffer.compare(Buffer.from(dbgA), Buffer.from(dbgB))).toBe(0);
  });

  it("rejects unknown yLim/forecastStart via Rust deny_unknown_fields and surfaces Pass 1 astPaths for horizontal presets", () => {
    const light = makeLightTheme();

    for (const badSpec of [
      { type: "horizontalBars", categories: ["A"], values: [10], yLim: { min: 0, max: 20 } },
      { type: "horizontalBars", categories: ["A"], values: [10], forecastStart: 0 },
      {
        type: "groupedHorizontalBars",
        categories: ["A"],
        series: [{ name: "S", values: [10] }],
        yLim: { min: 0, max: 20 },
      },
    ]) {
      const badDoc = {
        defaultPageSize: { width: 480, height: 280 },
        themes: { light },
        defaultTheme: "light",
        pages: [{ type: "page", root: { type: "chart", spec: badSpec } }],
      };
      expectF10Error(() => Reflect.apply(compile, undefined, [badDoc]), "INVALID_JSON");
    }

    const oobHighlight = document({
      defaultPageSize: { width: 480, height: 280 },
      themes: { light },
      defaultTheme: "light",
      pages: [
        page(
          { id: "oob" },
          chart(horizontalBars({ categories: ["A", "B"], values: [10, 20], highlightIndex: 2 })),
        ),
      ],
    });
    expectF10Error(
      () => compile(oobHighlight),
      "INVALID_CHART",
      "pages[0].root.spec.highlightIndex",
    );

    const badXLim = document({
      defaultPageSize: { width: 480, height: 280 },
      themes: { light },
      defaultTheme: "light",
      pages: [
        page(
          { id: "xlim" },
          chart(
            groupedHorizontalBars({
              categories: ["A"],
              series: [barSeries("S", [10])],
              xLim: [50, 10],
            }),
          ),
        ),
      ],
    });
    expectF10Error(() => compile(badXLim), "INVALID_CHART", "pages[0].root.spec.xLim");
  });

  it("compiles FB-007 bySign diverging horizontalBars & FB-008 referenceLine-avoiding labels cleanly via WASM and rejects conflicting mode fields", () => {
    const light = makeLightTheme();
    const dark = makeDarkTheme(light);

    const doc = document({
      metadata: { title: "FB-007 & FB-008 Horizontal Bars WASM E2E" },
      defaultPageSize: pageSize("16:9"),
      themes: { light, dark },
      defaultTheme: "light",
      pages: [
        page(
          { id: "fb007-by-sign", fill: "canvas" },
          box(
            { padding: 24 },
            chart(
              horizontalBars({
                categories: ["Queenstown", "Christchurch", "Hamilton", "Wellington", "Auckland"],
                values: [0.03, 0.025, -0.01, -0.032, -0.047],
                colorMode: "bySign",
                highlightIndex: 4,
                positiveLabel: "YoY Gain",
                negativeLabel: "YoY Decline",
                highlightLabel: "Auckland",
                axisLabel: "12M Median Price Change",
                valueFmt: "{:+.1%}",
                xLim: [-0.06, 0.04],
                marks: [referenceLine(0, { lineStyle: "solid" })],
              }),
              { label: "diverging-bars" },
            ),
          ),
        ),
        page(
          {
            id: "fb008-refline-reloc",
            size: { width: 460, height: 220 },
            theme: "dark",
            fill: "canvas",
          },
          box(
            { padding: 12 },
            chart(
              horizontalBars({
                categories: ["Buy Stabilized", "Build Small", "Build Large", "Resi BTR"],
                values: [0.06, 0.0491, 0.0452, 0.06],
                highlightIndex: 0,
                highlightColor: "#166534",
                barColor: "accent",
                valueFmt: "{:.2%}",
                xLim: [0, 0.08],
                marks: [
                  referenceLine(0.065, {
                    label: "Comm 6.50%",
                    color: "accent",
                    lineStyle: "dashed",
                  }),
                ],
              }),
              { label: "refline-reloc" },
            ),
          ),
        ),
      ],
    });

    using compiledA = compile(doc);
    using compiledB = compile(doc);
    expect(compiledA.diagnostics()).toEqual([]);
    expect(compiledA.summary().canEmitPdf).toBe(true);
    const pdfA = compiledA.emitPdf();
    const pdfB = compiledB.emitPdf();
    expect(pdfHeaderOf(pdfA)).toBe(PDF_HEADER);
    expect(Buffer.compare(Buffer.from(pdfA), Buffer.from(pdfB))).toBe(0);

    // Conflicting colorMode fields fail Pass 1 with INVALID_CHART and exact astPath.
    for (const [badSpec, expectedField] of [
      [
        horizontalBars({
          categories: ["A"],
          values: [1],
          colorMode: "bySign",
          barColor: "accent",
        }),
        "barColor",
      ],
      [
        horizontalBars({
          categories: ["A"],
          values: [1],
          colorMode: "bySign",
          barLabel: "All",
        }),
        "barLabel",
      ],
      [
        horizontalBars({
          categories: ["A"],
          values: [1],
          positiveColor: "accent",
        }),
        "positiveColor",
      ],
      [
        horizontalBars({
          categories: ["A"],
          values: [1],
          negativeLabel: "Loss",
        }),
        "negativeLabel",
      ],
    ] as const) {
      const badDoc = document({
        defaultPageSize: { width: 480, height: 280 },
        themes: { light },
        defaultTheme: "light",
        pages: [page({ id: "bad-mode" }, chart(badSpec))],
      });
      expectF10Error(() => compile(badDoc), "INVALID_CHART", `pages[0].root.spec.${expectedField}`);
    }
  });
});

describe("C04 Scenario 9: footballField WASM E2E, f64 boundary, unknown keys, and determinism", () => {
  it("compiles footballField (light/dark, midpoints, point range, referenceLine avoidance, CJK, f64 > f32::MAX) deterministically via Node WASM", () => {
    const light = makeLightTheme();
    using cjkFonts = FontSet.withBundledLatin();
    cjkFonts.register(cjkFontBytes);
    const lightCjk = appendFallbackFonts(light, { sans: [DEFAULT_SYNTHETIC_CJK_FAMILY] });
    const darkCjk = makeDarkTheme(lightCjk);

    const doc = document({
      metadata: { title: "C04 Football Field WASM E2E" },
      defaultPageSize: pageSize("16:9"),
      themes: { light: lightCjk, dark: darkCjk },
      defaultTheme: "light",
      pages: [
        page(
          { id: "ff-light", fill: "canvas" },
          box(
            { padding: 24 },
            chart(
              footballField({
                ranges: [
                  footballFieldRange("DCF (Perpetuity)", 110, 168, {
                    midpoint: 138,
                    color: "#00356b",
                  }),
                  false,
                  null,
                  footballFieldRange("Trading Comps", 102, 148, {
                    midpoint: 124,
                    color: "#9dc3e6",
                  }),
                  undefined,
                  footballFieldRange("52-Week Spot", 128, 128),
                ],
                rangeLabel: "Valuation Range",
                midpointLabel: "Midpoint",
                axisLabel: "Implied Share Price ($)",
                valueFmt: "${:,.0f}",
                marks: [
                  false,
                  referenceLine(108, { label: "Current $108", lineStyle: "dashed" }),
                  callout({ categoryIndex: 0, value: 168, text: "Upside" }),
                ],
              }),
              { label: "ff-main" },
            ),
          ),
        ),
        page(
          { id: "ff-dark-cjk", theme: "dark", fill: "canvas" },
          box(
            { padding: 24 },
            chart(
              footballField({
                ranges: [
                  footballFieldRange("中文", 80, 165, { midpoint: 120, color: "#6ba8e5" }),
                  footballFieldRange("测试", 100, 195, { color: "#404040" }),
                ],
                rangeLabel: "中文",
                midpointLabel: "测试",
                valueFmt: "{:.0f}",
                xLim: [90, 175],
              }),
              { label: "ff-cjk-clip" },
            ),
          ),
        ),
        page(
          { id: "ff-f64", fill: "canvas" },
          box(
            { padding: 24 },
            chart(
              footballField({
                ranges: [
                  footballFieldRange("Huge", 1e100, 2e100, { midpoint: 1.5e100 }),
                  footballFieldRange("Point", -0, -0),
                ],
                xLim: { min: 0, max: 2.5e100 },
                domainMode: "zeroAnchored",
                showValues: false,
                marks: [],
              }),
              { label: "ff-huge" },
            ),
          ),
        ),
      ],
    });

    using compiledA = compile(doc, { fonts: cjkFonts });
    using compiledB = compile(doc, { fonts: cjkFonts });
    expect(compiledA.diagnostics()).toEqual([]);
    expect(compiledA.summary().canEmitPdf).toBe(true);

    const md = compiledA.toMarkdown("layout");
    expect(md).toContain("(`ff-main`)");
    expect(md).toContain("| footballField | plotBox: ");
    expect(md).toContain("(`ff-cjk-clip`)");
    expect(md).toMatch(/\| footballField \| plotBox: .*\| clipped/);

    const pdfA = compiledA.emitPdf();
    const pdfB = compiledB.emitPdf();
    expect(pdfHeaderOf(pdfA)).toBe(PDF_HEADER);
    expect(Buffer.compare(Buffer.from(pdfA), Buffer.from(pdfB))).toBe(0);

    const dbgA = compiledA.emitDebugPdf();
    const dbgB = compiledB.emitDebugPdf();
    expect(pdfHeaderOf(dbgA)).toBe(PDF_HEADER);
    expect(Buffer.compare(Buffer.from(dbgA), Buffer.from(dbgB))).toBe(0);
  });

  it("rejects unknown keys via Rust deny_unknown_fields and surfaces Pass 1 astPaths for footballField", () => {
    const light = makeLightTheme();

    for (const badSpec of [
      {
        type: "footballField",
        ranges: [{ label: "A", low: 10, high: 20 }],
        yLim: { min: 0, max: 30 },
      },
      { type: "footballField", ranges: [{ label: "A", low: 10, high: 20 }], forecastStart: 0 },
      { type: "footballField", ranges: [{ label: "A", low: 10, high: 20 }], categories: ["A"] },
      { type: "footballField", ranges: [{ label: "A", low: 10, high: 20, extra: true }] },
    ]) {
      const badDoc = {
        defaultPageSize: { width: 480, height: 280 },
        themes: { light },
        defaultTheme: "light",
        pages: [{ type: "page", root: { type: "chart", spec: badSpec } }],
      };
      expectF10Error(() => Reflect.apply(compile, undefined, [badDoc]), "INVALID_JSON");
    }

    const flipped = document({
      defaultPageSize: { width: 480, height: 280 },
      themes: { light },
      defaultTheme: "light",
      pages: [
        page({ id: "flip" }, chart(footballField({ ranges: [footballFieldRange("A", 30, 10)] }))),
      ],
    });
    expectF10Error(() => compile(flipped), "INVALID_CHART", "pages[0].root.spec.ranges[0]");

    const badMid = document({
      defaultPageSize: { width: 480, height: 280 },
      themes: { light },
      defaultTheme: "light",
      pages: [
        page(
          { id: "mid" },
          chart(footballField({ ranges: [footballFieldRange("A", 10, 20, { midpoint: 25 })] })),
        ),
      ],
    });
    expectF10Error(() => compile(badMid), "INVALID_CHART", "pages[0].root.spec.ranges[0].midpoint");

    const badCallout = document({
      defaultPageSize: { width: 480, height: 280 },
      themes: { light },
      defaultTheme: "light",
      pages: [
        page(
          { id: "co" },
          chart(
            footballField({
              ranges: [footballFieldRange("A", 10, 20)],
              marks: [callout({ categoryIndex: 1, value: 15, text: "OOB" })],
            }),
          ),
        ),
      ],
    });
    expectF10Error(
      () => compile(badCallout),
      "INVALID_CHART",
      "pages[0].root.spec.marks[0].categoryIndex",
    );
  });

  it("compiles diverging footballField (split bars, inverted overrides, one-sided, degenerate, light/dark) and rejects invalid cross-mode specs via WASM", () => {
    const light = makeLightTheme();
    const dark = makeDarkTheme(light);

    const divDoc = document({
      metadata: { title: "Diverging Football Field E2E" },
      defaultPageSize: pageSize("16:9"),
      themes: { light, dark },
      defaultTheme: "light",
      pages: [
        page(
          { id: "div-light", fill: "canvas" },
          box(
            { padding: 24 },
            chart(
              footballField({
                colorMode: "diverging",
                ranges: [
                  footballFieldRange("Revenue Growth", 85, 148, { midpoint: 112 }),
                  footballFieldRange("WACC (Inverted)", 92, 136, {
                    midpoint: 112,
                    lowColor: "#16a34a",
                    highColor: "#dc2626",
                  }),
                  footballFieldRange("Upside Only", 112, 130, { midpoint: 112 }),
                  footballFieldRange("Downside Only", 95, 112, { midpoint: 112 }),
                  footballFieldRange("Base Case", 112, 112, { midpoint: 112 }),
                ],
                lowLabel: "Downside",
                highLabel: "Upside",
                midpointLabel: "Base",
                axisLabel: "Implied Share Price ($)",
                valueFmt: "${:,.0f}",
                marks: [referenceLine(82, { label: "Bear Floor" })],
              }),
              { id: "ff-div-light", label: "ff-div-light" },
            ),
          ),
        ),
        page(
          { id: "div-dark", theme: "dark", fill: "canvas" },
          box(
            { padding: 24 },
            chart(
              footballField({
                colorMode: "diverging",
                ranges: [
                  footballFieldRange("DownOnly", 75, 100, { midpoint: 100 }),
                  footballFieldRange("Asym", 80, 145, { midpoint: 100 }),
                ],
                lowColor: "#f87171",
                highColor: "#4ade80",
                lowLabel: "Downside",
                highLabel: "Upside",
                midpointLabel: "Base",
                valueFmt: "${:,.0f}",
              }),
              { id: "ff-div-dark" },
            ),
          ),
        ),
      ],
    });

    using compiledA = compile(divDoc);
    using compiledB = compile(divDoc);
    expect(compiledA.diagnostics()).toEqual([]);
    expect(compiledA.summary().canEmitPdf).toBe(true);

    const pdfA = compiledA.emitPdf();
    const pdfB = compiledB.emitPdf();
    expect(pdfHeaderOf(pdfA)).toBe(PDF_HEADER);
    expect(Buffer.compare(Buffer.from(pdfA), Buffer.from(pdfB))).toBe(0);

    const pptxA = compiledA.emitPptx();
    const pptxB = compiledB.emitPptx();
    expect(Buffer.compare(Buffer.from(pptxA), Buffer.from(pptxB))).toBe(0);

    const pngA = compiledA.emitPng(1);
    const pngB = compiledB.emitPng(1);
    expect(Buffer.compare(Buffer.from(pngA), Buffer.from(pngB))).toBe(0);

    const targets = compiledA.targets();
    const lightNode = targets.pages[0]?.nodes.find((n) => n.id === "ff-div-light");
    expect(lightNode?.detail?.type).toBe("chart");
    if (lightNode?.detail?.type === "chart") {
      expect(lightNode.detail.preset).toBe("footballField");
      expect(lightNode.detail.categories).toEqual([
        "Revenue Growth",
        "WACC (Inverted)",
        "Upside Only",
        "Downside Only",
        "Base Case",
      ]);
      const r0 = lightNode.detail.targets.find(
        (t) => t.target.kind === "range" && t.target.rangeIndex === 0,
      );
      expect(r0?.hasShape).toBe(true);
      expect(r0?.hasLabel).toBe(true);
      expect(r0?.rect?.width).toBeGreaterThan(0);
    }

    // Pass 1 cross-mode and missing-midpoint rejections return INVALID_CHART at exact astPath.
    const invalidCases: readonly [ReturnType<typeof footballField>, string][] = [
      [
        footballField({
          ranges: [footballFieldRange("A", 10, 20, { midpoint: 15 })],
          lowColor: "#dc2626",
        }),
        "pages[0].root.spec.lowColor",
      ],
      [
        footballField({
          colorMode: "uniform",
          ranges: [footballFieldRange("A", 10, 20, { highColor: "#16a34a" })],
        }),
        "pages[0].root.spec.ranges[0].highColor",
      ],
      [
        footballField({
          ranges: [footballFieldRange("A", 10, 20)],
          highLabel: "Upside",
        }),
        "pages[0].root.spec.highLabel",
      ],
      [
        footballField({
          colorMode: "diverging",
          ranges: [footballFieldRange("A", 10, 20)],
        }),
        "pages[0].root.spec.ranges[0].midpoint",
      ],
      [
        footballField({
          colorMode: "diverging",
          ranges: [footballFieldRange("A", 10, 20, { midpoint: 15 })],
          barColor: "accent",
        }),
        "pages[0].root.spec.barColor",
      ],
      [
        footballField({
          colorMode: "diverging",
          ranges: [footballFieldRange("A", 10, 20, { midpoint: 15 })],
          rangeLabel: "Range",
        }),
        "pages[0].root.spec.rangeLabel",
      ],
      [
        footballField({
          colorMode: "diverging",
          ranges: [footballFieldRange("A", 10, 20, { midpoint: 15, color: "accent" })],
        }),
        "pages[0].root.spec.ranges[0].color",
      ],
    ];
    for (const [spec, expectedPath] of invalidCases) {
      const badDoc = document({
        defaultPageSize: { width: 480, height: 280 },
        themes: { light },
        defaultTheme: "light",
        pages: [page({ id: "bad" }, chart(spec))],
      });
      expectF10Error(() => compile(badDoc), "INVALID_CHART", expectedPath);
    }
  });
});

describe("C05 Scenario 9: band, pointMarker & mark legends WASM E2E, diagnostics, and determinism", () => {
  it("compiles valueBand, categoryBand, pointMarker, and mark legends in light & dark themes with bit-identical PDF and debug PDF bytes", () => {
    const light = makeLightTheme();
    const dark = makeDarkTheme(light);

    const doc = document({
      metadata: { title: "C05 Marks & Mark Legends E2E" },
      defaultPageSize: pageSize("16:9"),
      themes: { light, dark },
      defaultTheme: "light",
      pages: [
        page(
          { id: "tb-light", fill: "canvas" },
          box(
            { padding: 24 },
            chart(
              timelineBars({
                categories: ["Q1", "Q2", "Q3", "Q4"],
                values: [42, 68, 57, 84],
                showValues: false,
                marks: [
                  valueBand(50, 75, {
                    label: "Target Zone",
                    labelPlacement: "legend",
                    color: "accent",
                    opacity: 0.16,
                    edgeStyle: "dashed",
                  }),
                  categoryBand(2, 3, {
                    label: "2H Window",
                    labelPlacement: "legend",
                    color: "#10b981",
                    opacity: 0.12,
                  }),
                  referenceLine(62, {
                    label: "Plan",
                    labelPlacement: "legend",
                    lineStyle: "dotted",
                  }),
                  pointMarker({
                    categoryIndex: 3,
                    value: 92,
                    shape: "diamond",
                    label: "Guidance",
                    labelPlacement: "legend",
                    color: "accent",
                  }),
                ],
              }),
              { label: "c05-tb-light" },
            ),
          ),
        ),
        page(
          { id: "ff-dark-clipped", theme: "dark", fill: "canvas" },
          box(
            { padding: 24 },
            chart(
              footballField({
                ranges: [
                  footballFieldRange("DCF", 110, 160, { midpoint: 135 }),
                  footballFieldRange("Comps", 105, 145, { midpoint: 125 }),
                ],
                xLim: [90, 180],
                showValues: false,
                marks: [
                  valueBand(-1e308, 1e308, {
                    label: "Extreme Clamped Band",
                    labelPlacement: "legend",
                    color: "#38bdf880",
                    opacity: 0.2,
                    edgeStyle: "solid",
                  }),
                  categoryBand(0, 0, { color: "accent", opacity: 0.15 }),
                  pointMarker({
                    categoryIndex: 1,
                    value: 130,
                    shape: "triangleUp",
                    label: "Spot",
                    labelPlacement: "inline",
                  }),
                ],
              }),
              { label: "c05-ff-dark" },
            ),
          ),
        ),
        page(
          { id: "suppress-defaults", fill: "canvas" },
          box(
            { padding: 24 },
            stack({ gap: 16 }, [
              flex(
                1,
                chart(
                  multiScenarioLines({
                    categories: ["Y1", "Y2", "Y3"],
                    series: [
                      lineSeries("Bull", [100, 120, 145]),
                      lineSeries("Base", [100, 112, 128]),
                    ],
                    marks: [
                      referenceLine(130, {
                        label: "Hurdle",
                        labelPlacement: "legend",
                      }),
                    ],
                  }),
                  { label: "c05-msl" },
                ),
              ),
              flex(
                1,
                chart(
                  varianceBridge({
                    steps: [
                      bridgeTotal("Start", 100),
                      bridgeDelta("Growth", 25),
                      bridgeTotal("End", 125),
                    ],
                    showValues: false,
                    marks: [
                      pointMarker({
                        categoryIndex: 2,
                        value: 132,
                        shape: "square",
                        label: "Budget",
                        labelPlacement: "legend",
                      }),
                    ],
                  }),
                  { label: "c05-vb" },
                ),
              ),
            ]),
          ),
        ),
      ],
    });

    using compiledA = compile(doc);
    using compiledB = compile(doc);
    expect(compiledA.diagnostics()).toEqual([]);
    expect(compiledA.summary().canEmitPdf).toBe(true);

    const md = compiledA.toMarkdown("layout");
    expect(md).toContain("(`c05-tb-light`)");
    expect(md).toContain("(`c05-ff-dark`)");
    expect(md).toMatch(/\| footballField \| plotBox: .*\| clipped/);
    expect(md).toContain("(`c05-msl`)");
    expect(md).toContain("(`c05-vb`)");

    const pdfA = compiledA.emitPdf();
    const pdfB = compiledB.emitPdf();
    expect(pdfHeaderOf(pdfA)).toBe(PDF_HEADER);
    expect(Buffer.compare(Buffer.from(pdfA), Buffer.from(pdfB))).toBe(0);

    const dbgA = compiledA.emitDebugPdf();
    const dbgB = compiledB.emitDebugPdf();
    expect(pdfHeaderOf(dbgA)).toBe(PDF_HEADER);
    expect(Buffer.compare(Buffer.from(dbgA), Buffer.from(dbgB))).toBe(0);
  });

  it("surfaces Pass 1 errors (deny_unknown_fields, snake_case, labelPlacement, slot_field, opacity, overflow) and Pass 3 diagnostics via WASM", () => {
    const light = makeLightTheme();

    // Rust deny_unknown_fields + snake_case BandSpanSpec::Category rejection -> INVALID_JSON.
    for (const badMark of [
      { type: "band", span: { type: "category", start_index: 0, end_index: 0 } },
      { type: "band", span: { type: "value", start: 0, end: 1, extra: true } },
      { type: "band", span: { type: "value", start: 0, end: 1 }, extra: 1 },
      { type: "pointMarker", categoryIndex: 0, value: 1, extra: 1 },
      { type: "referenceLine", value: 1, label_placement: "legend" },
    ]) {
      const badDoc = {
        defaultPageSize: { width: 480, height: 280 },
        themes: { light },
        defaultTheme: "light",
        pages: [
          {
            type: "page",
            root: {
              type: "chart",
              spec: { type: "timelineBars", categories: ["A"], values: [10], marks: [badMark] },
            },
          },
        ],
      };
      expectF10Error(() => Reflect.apply(compile, undefined, [badDoc]), "INVALID_JSON");
    }

    // labelPlacement without label -> INVALID_CHART at marks[0].labelPlacement.
    expectF10Error(
      () =>
        compile(
          document({
            defaultPageSize: { width: 480, height: 280 },
            themes: { light },
            defaultTheme: "light",
            pages: [
              page(
                { id: "lp" },
                chart(
                  timelineBars({
                    categories: ["A"],
                    values: [10],
                    marks: [valueBand(0, 5, { labelPlacement: "legend" })],
                  }),
                ),
              ),
            ],
          }),
        ),
      "INVALID_CHART",
      "pages[0].root.spec.marks[0].labelPlacement",
    );

    // slot_field attribution on varianceBridge (`steps`) and footballField (`ranges`).
    const vbErr = expectF10Error(
      () =>
        compile(
          document({
            defaultPageSize: { width: 480, height: 280 },
            themes: { light },
            defaultTheme: "light",
            pages: [
              page(
                { id: "vb-oob" },
                chart(
                  varianceBridge({
                    steps: [bridgeTotal("A", 10)],
                    marks: [categoryBand(0, 1)],
                  }),
                ),
              ),
            ],
          }),
        ),
      "INVALID_CHART",
      "pages[0].root.spec.marks[0].span.endIndex",
    );
    expect(vbErr.message).toContain("`steps` length");

    const ffErr = expectF10Error(
      () =>
        compile(
          document({
            defaultPageSize: { width: 480, height: 280 },
            themes: { light },
            defaultTheme: "light",
            pages: [
              page(
                { id: "ff-oob" },
                chart(
                  footballField({
                    ranges: [footballFieldRange("A", 10, 20)],
                    marks: [pointMarker({ categoryIndex: 1, value: 15 })],
                  }),
                ),
              ),
            ],
          }),
        ),
      "INVALID_CHART",
      "pages[0].root.spec.marks[0].categoryIndex",
    );
    expect(ffErr.message).toContain("`ranges` length");

    // opacity out of 0..=1 -> INVALID_VALUE at marks[0].opacity.
    expectF10Error(
      () =>
        compile(
          document({
            defaultPageSize: { width: 480, height: 280 },
            themes: { light },
            defaultTheme: "light",
            pages: [
              page(
                { id: "op" },
                chart(
                  timelineBars({
                    categories: ["A"],
                    values: [10],
                    marks: [valueBand(0, 5, { opacity: 1.5 })],
                  }),
                ),
              ),
            ],
          }),
        ),
      "INVALID_VALUE",
      "pages[0].root.spec.marks[0].opacity",
    );

    // Extreme auto-domain overflow attributed to marks.
    expectF10Error(
      () =>
        compile(
          document({
            defaultPageSize: { width: 480, height: 280 },
            themes: { light },
            defaultTheme: "light",
            pages: [
              page(
                { id: "ovf" },
                chart(
                  timelineBars({
                    categories: ["A"],
                    values: [10],
                    marks: [valueBand(-1e308, 1e308)],
                  }),
                ),
              ),
            ],
          }),
        ),
      "INVALID_CHART",
      "pages[0].root.spec.marks",
    );

    // Pass 3: MISSING_GLYPH parity on legend mark label under CHART_TOO_SMALL.
    using tinyCompiled = compile(
      document({
        defaultPageSize: { width: 60, height: 40 },
        themes: { light },
        defaultTheme: "light",
        pages: [
          page(
            { id: "tiny" },
            chart(
              timelineBars({
                categories: ["A"],
                values: [10],
                showValues: false,
                marks: [valueBand(0, 5, { label: "测", labelPlacement: "legend" })],
              }),
            ),
          ),
        ],
      }),
    );
    const codes = tinyCompiled.diagnostics().map((d) => d.code);
    expect(codes).toContain("CHART_TOO_SMALL");
    expect(codes).toContain("MISSING_GLYPH");

    // Pass 3: CHART_LABEL_COLLISION from colliding inline band labels blocks emitPdf().
    using colCompiled = compile(
      document({
        defaultPageSize: { width: 210, height: 120 },
        themes: { light },
        defaultTheme: "light",
        pages: [
          page(
            { id: "col" },
            chart(
              timelineBars({
                categories: ["A"],
                values: [10],
                yLim: [0, 100],
                showValues: false,
                marks: [0, 1, 2, 3, 4].map((i) =>
                  valueBand(40, 42, { label: `Long Overlapping Label ${i}` }),
                ),
              }),
            ),
          ),
        ],
      }),
    );
    expect(colCompiled.diagnostics().map((d) => d.code)).toContain("CHART_LABEL_COLLISION");
    expect(colCompiled.summary().canEmitPdf).toBe(false);
    expectF10Error(() => colCompiled.emitPdf(), "EMIT_BLOCKED");
  });

  it("compiles chart quality polish fixtures cleanly via rebuilt WASM and rejects sparse holes in compile()", () => {
    const light = makeLightTheme();
    const doc = document({
      defaultPageSize: { width: 600, height: 400 },
      themes: { light },
      defaultTheme: "light",
      pages: [
        page(
          { id: "zero-bridge", fill: "canvas" },
          chart(
            varianceBridge({
              steps: [bridgeTotal("Start", 100), bridgeDelta("Drop", -100), bridgeTotal("End", 0)],
            }),
          ),
        ),
        page(
          { id: "pct-bars", size: { width: 240, height: 150 }, fill: "canvas" },
          chart(
            timelineBars({
              categories: ["A", "B", "C"],
              values: [-0.29, -0.14, 0],
              valueFmt: "{:%}",
            }),
          ),
        ),
      ],
    });
    using compiled = compile(doc);
    expect(compiled.diagnostics()).toEqual([]);
    expect(compiled.summary().canEmitPdf).toBe(true);
    expect(pdfHeaderOf(compiled.emitPdf())).toBe(PDF_HEADER);

    const sparseValues: (number | null)[] = [];
    sparseValues[0] = 1;
    sparseValues[2] = 3;
    const sparseDoc = {
      defaultPageSize: { width: 400, height: 240 },
      themes: { light },
      defaultTheme: "light",
      pages: [
        {
          type: "page",
          root: {
            type: "chart",
            spec: {
              type: "multiScenarioLines",
              categories: ["Q1", "Q2", "Q3"],
              series: [{ name: "Base", values: sparseValues }],
            },
          },
        },
      ],
    };
    expectF10Error(
      () => Reflect.apply(compile, undefined, [sparseDoc]),
      "INVALID_VALUE",
      "pages[0].root.spec.series[0].values[1]",
    );
  });

  it("compiles growthArrow across vertical/horizontal presets with f64 precision, deterministic PDF bytes, and Pass 1-3 error surfacing via WASM (C06 Scenario 12)", () => {
    const light = makeLightTheme();
    const doc = document({
      metadata: { title: "C06 GrowthArrow WASM E2E" },
      defaultPageSize: { width: 540, height: 300 },
      themes: { light },
      defaultTheme: "light",
      pages: [
        page(
          { id: "vertical-bars", fill: "canvas" },
          box(
            { padding: 18 },
            chart(
              timelineBars({
                categories: ["FY21", "FY22", "FY23", "FY24", "FY25"],
                values: [100, 120, 145, 175, 210],
                valueFmt: "${:.0f}M",
                marks: [
                  growthArrow({
                    startIndex: -0,
                    endIndex: 4,
                    startValue: 100,
                    endValue: 210,
                    label: "+20.4% CAGR",
                  }),
                ],
              }),
              { label: "rev-growth" },
            ),
          ),
        ),
        page(
          { id: "horizontal-reverse", fill: "canvas" },
          box(
            { padding: 18 },
            chart(
              horizontalBars({
                categories: ["Alpha", "Beta", "Gamma"],
                values: [90, 130, 180],
                marks: [
                  growthArrow({
                    startIndex: 2,
                    endIndex: 0,
                    startValue: 180,
                    endValue: 90,
                    label: "-50%",
                  }),
                ],
              }),
              { label: "peer-gap" },
            ),
          ),
        ),
        page(
          { id: "f64-scale", fill: "canvas" },
          box(
            { padding: 18 },
            chart(
              timelineBars({
                categories: ["T0", "T1"],
                values: [1e45, 2e45],
                showValues: false,
                marks: [
                  growthArrow({
                    startIndex: 0,
                    endIndex: 1,
                    startValue: 1e45,
                    endValue: 2e45,
                    label: "+100%",
                  }),
                ],
              }),
            ),
          ),
        ),
      ],
    });

    using compiledA = compile(doc);
    using compiledB = compile(doc);
    expect(compiledA.diagnostics()).toEqual([]);
    expect(compiledA.summary().canEmitPdf).toBe(true);

    const pdfA = compiledA.emitPdf();
    const pdfB = compiledB.emitPdf();
    expect(pdfHeaderOf(pdfA)).toBe(PDF_HEADER);
    expect(Buffer.compare(Buffer.from(pdfA), Buffer.from(pdfB))).toBe(0);

    // Unknown field rejected by Rust deny_unknown_fields -> INVALID_JSON.
    const unknownKeyDoc = {
      defaultPageSize: { width: 420, height: 240 },
      themes: { light },
      defaultTheme: "light",
      pages: [
        {
          type: "page",
          root: {
            type: "chart",
            spec: {
              type: "timelineBars",
              categories: ["A", "B"],
              values: [10, 20],
              marks: [
                {
                  type: "growthArrow",
                  startIndex: 0,
                  endIndex: 1,
                  startValue: 10,
                  endValue: 20,
                  label: "+10",
                  lineStyle: "dashed",
                },
              ],
            },
          },
        },
      ],
    };
    expectF10Error(() => Reflect.apply(compile, undefined, [unknownKeyDoc]), "INVALID_JSON");

    // Pass 1 equal indices -> INVALID_CHART at `...marks[0]`.
    const equalIdxDoc = document({
      defaultPageSize: { width: 420, height: 240 },
      themes: { light },
      defaultTheme: "light",
      pages: [
        page(
          {},
          chart(
            timelineBars({
              categories: ["A", "B"],
              values: [10, 20],
              marks: [
                growthArrow({
                  startIndex: 1,
                  endIndex: 1,
                  startValue: 10,
                  endValue: 20,
                  label: "0%",
                }),
              ],
            }),
          ),
        ),
      ],
    });
    expectF10Error(() => compile(equalIdxDoc), "INVALID_CHART", "pages[0].root.spec.marks[0]");

    // Pass 1 unknown color token -> UNKNOWN_COLOR_TOKEN at `...marks[0].color`.
    const badColorDoc = document({
      defaultPageSize: { width: 420, height: 240 },
      themes: { light },
      defaultTheme: "light",
      pages: [
        page(
          {},
          chart(
            timelineBars({
              categories: ["A", "B"],
              values: [10, 20],
              marks: [
                growthArrow({
                  startIndex: 0,
                  endIndex: 1,
                  startValue: 10,
                  endValue: 20,
                  label: "+100%",
                  color: "noSuchToken",
                }),
              ],
            }),
          ),
        ),
      ],
    });
    expectF10Error(
      () => compile(badColorDoc),
      "UNKNOWN_COLOR_TOKEN",
      "pages[0].root.spec.marks[0].color",
    );

    // Pass 3 MISSING_GLYPH surfaced cleanly and blocks strict emitPdf().
    const mgDoc = document({
      defaultPageSize: { width: 420, height: 240 },
      themes: { light },
      defaultTheme: "light",
      pages: [
        page(
          {},
          chart(
            timelineBars({
              categories: ["A", "B"],
              values: [10, 20],
              marks: [
                growthArrow({
                  startIndex: 0,
                  endIndex: 1,
                  startValue: 10,
                  endValue: 20,
                  label: "+\u4E2D",
                }),
              ],
            }),
          ),
        ),
      ],
    });
    using mgCompiled = compile(mgDoc);
    expect(mgCompiled.diagnostics().some((d) => d.code === "MISSING_GLYPH")).toBe(true);
    expectF10Error(() => mgCompiled.emitPdf(), "EMIT_BLOCKED");
  });
});

describe("C07 Scenario 11: lineOverlay WASM E2E, secondary right axis, deterministic PDF, and Pass 1 errors", () => {
  it("compiles vertical combo charts across light & dark themes deterministically via WASM and enforces Pass 1 rejections", () => {
    const light = makeLightTheme();
    const dark = makeDarkTheme(light);

    const comboDoc = document({
      metadata: { title: "C07 LineOverlay WASM E2E" },
      defaultPageSize: pageSize("16:9"),
      themes: { light, dark },
      defaultTheme: "light",
      pages: [
        page(
          { id: "light-combo", fill: "canvas" },
          box(
            { padding: 24 },
            chart(
              timelineBars({
                categories: ["FY22", "FY23", "FY24E", "FY25E"],
                values: [120, 145, 180, 215],
                forecastStart: 2,
                axisLabel: "Revenue ($M)",
                valueFmt: "${:.0f}M",
                showValues: false,
                marks: [
                  lineOverlay({
                    values: [110, null, 172, 204],
                    axis: { type: "primary" },
                    label: "Prior Plan",
                    color: "ink",
                    lineStyle: "dashed",
                  }),
                  lineOverlay({
                    values: [0.22, 0.25, 0.29, 0.32],
                    axis: {
                      type: "secondary",
                      axisLabel: "EBITDA Margin (%)",
                      valueFmt: "{:.0%}",
                      yLim: [-0, 0.45],
                    },
                    label: "EBITDA Margin",
                    color: "#b45309",
                    showValues: true,
                  }),
                ],
              }),
              { label: "combo-light" },
            ),
          ),
        ),
        page(
          { id: "dark-msl", theme: "dark", fill: "canvas" },
          box(
            { padding: 24 },
            chart(
              multiScenarioLines({
                categories: ["Q1", "Q2", "Q3", "Q4"],
                series: [lineSeries("Base", [100, 118, 134, 150])],
                axisLabel: "Revenue ($M)",
                valueFmt: "${:.0f}M",
                endLabels: "none",
                marks: [
                  lineOverlay({
                    values: [0.18, 0.21, 0.24, 0.27],
                    axis: {
                      type: "secondary",
                      axisLabel: "Margin (%)",
                      valueFmt: "{:.0%}",
                      yLim: [0, 0.4],
                    },
                    label: "Margin",
                    showValues: true,
                  }),
                ],
              }),
              { label: "msl-secondary-dark" },
            ),
          ),
        ),
      ],
    });

    using compiledA = compile(comboDoc);
    using compiledB = compile(comboDoc);
    expect(compiledA.diagnostics()).toEqual([]);
    expect(compiledA.summary().canEmitPdf).toBe(true);
    const pdfA = compiledA.emitPdf();
    const pdfB = compiledB.emitPdf();
    expect(pdfA.byteLength).toBeGreaterThan(0);
    expect(pdfHeaderOf(pdfA)).toBe(PDF_HEADER);
    expect(Buffer.compare(Buffer.from(pdfA), Buffer.from(pdfB))).toBe(0);
    const dbg = compiledA.emitDebugPdf();
    expect(pdfHeaderOf(dbg)).toBe(PDF_HEADER);

    // Invalid horizontal preset -> INVALID_CHART at `...marks[0]`.
    const horizDoc = document({
      defaultPageSize: { width: 420, height: 240 },
      themes: { light },
      defaultTheme: "light",
      pages: [
        page(
          {},
          chart(
            horizontalBars({
              categories: ["A", "B"],
              values: [10, 20],
              marks: [lineOverlay({ values: [12, 18], axis: { type: "primary" } })],
            }),
          ),
        ),
      ],
    });
    expectF10Error(() => compile(horizDoc), "INVALID_CHART", "pages[0].root.spec.marks[0]");

    // Duplicate secondary lineOverlay -> INVALID_CHART at `...marks[1].axis`.
    const dupSecDoc = document({
      defaultPageSize: { width: 420, height: 240 },
      themes: { light },
      defaultTheme: "light",
      pages: [
        page(
          {},
          chart(
            timelineBars({
              categories: ["A", "B"],
              values: [10, 20],
              marks: [
                lineOverlay({ values: [0.2, 0.3], axis: { type: "secondary" } }),
                lineOverlay({ values: [0.4, 0.5], axis: { type: "secondary" } }),
              ],
            }),
          ),
        ),
      ],
    });
    expectF10Error(() => compile(dupSecDoc), "INVALID_CHART", "pages[0].root.spec.marks[1].axis");

    // multiScenarioLines with default endLabels + secondary lineOverlay -> INVALID_CHART at `...spec.endLabels`.
    const mslEndLabelsDoc = document({
      defaultPageSize: { width: 420, height: 240 },
      themes: { light },
      defaultTheme: "light",
      pages: [
        page(
          {},
          chart(
            multiScenarioLines({
              categories: ["A", "B"],
              series: [lineSeries("Base", [10, 20])],
              marks: [lineOverlay({ values: [0.2, 0.3], axis: { type: "secondary" } })],
            }),
          ),
        ),
      ],
    });
    expectF10Error(() => compile(mslEndLabelsDoc), "INVALID_CHART", "pages[0].root.spec.endLabels");

    // Extra field on primary axis passes through serializeDocumentSpec and is rejected by Rust deny_unknown_fields.
    const extraPrimaryFieldDoc = {
      defaultPageSize: { width: 420, height: 240 },
      themes: { light },
      defaultTheme: "light",
      pages: [
        {
          type: "page",
          root: {
            type: "chart",
            spec: {
              type: "timelineBars",
              categories: ["A", "B"],
              values: [10, 20],
              marks: [
                {
                  type: "lineOverlay",
                  values: [10, 20],
                  axis: { type: "primary", yLim: { min: 0, max: 30 } },
                },
              ],
            },
          },
        },
      ],
    };
    expectF10Error(() => Reflect.apply(compile, undefined, [extraPrimaryFieldDoc]), "INVALID_JSON");
  });

  it("compiles growthArrow series anchors on grouped presets deterministically and rejects invalid anchors via WASM", () => {
    const light = makeLightTheme();
    const doc = document({
      metadata: { title: "GrowthArrow Series Anchors WASM E2E" },
      defaultPageSize: { width: 540, height: 300 },
      themes: { light },
      defaultTheme: "light",
      pages: [
        page(
          { id: "grouped-v", fill: "canvas" },
          box(
            { padding: 18 },
            chart(
              groupedBars({
                categories: ["FY24", "FY25", "FY26"],
                series: [barSeries("GP", [100, 140, 180]), barSeries("EBITDA", [60, 85, 120])],
                marks: [
                  growthArrow({
                    startIndex: 0,
                    endIndex: 2,
                    startSeriesIndex: 0,
                    endSeriesIndex: 0,
                    startValue: 100,
                    endValue: 180,
                    label: "+80 GP",
                  }),
                  growthArrow({
                    startIndex: 1,
                    endIndex: 1,
                    startSeriesIndex: 0,
                    endSeriesIndex: 1,
                    startValue: 140,
                    endValue: 85,
                    label: "-55",
                  }),
                ],
              }),
            ),
          ),
        ),
        page(
          { id: "grouped-h", fill: "canvas" },
          box(
            { padding: 18 },
            chart(
              groupedHorizontalBars({
                categories: ["FY24", "FY25", "FY26"],
                series: [barSeries("GP", [100, 140, 180]), barSeries("EBITDA", [60, 85, 120])],
                marks: [
                  growthArrow({
                    startIndex: 0,
                    endIndex: 2,
                    startSeriesIndex: 0,
                    startValue: 100,
                    endValue: 150,
                    label: "Mix",
                  }),
                ],
              }),
            ),
          ),
        ),
      ],
    });
    using a = compile(doc);
    using b = compile(doc);
    expect(a.diagnostics()).toEqual([]);
    expect(Buffer.compare(Buffer.from(a.emitPdf()), Buffer.from(b.emitPdf()))).toBe(0);

    const nonGroupedDoc = document({
      defaultPageSize: { width: 420, height: 240 },
      themes: { light },
      defaultTheme: "light",
      pages: [
        page(
          {},
          chart(
            timelineBars({
              categories: ["A", "B"],
              values: [10, 20],
              marks: [
                growthArrow({
                  startIndex: 0,
                  endIndex: 1,
                  startSeriesIndex: 0,
                  startValue: 10,
                  endValue: 20,
                  label: "+10",
                }),
              ],
            }),
          ),
        ),
      ],
    });
    expectF10Error(
      () => compile(nonGroupedDoc),
      "INVALID_CHART",
      "pages[0].root.spec.marks[0].startSeriesIndex",
    );

    const oobDoc = document({
      defaultPageSize: { width: 420, height: 240 },
      themes: { light },
      defaultTheme: "light",
      pages: [
        page(
          {},
          chart(
            groupedBars({
              categories: ["A", "B"],
              series: [barSeries("S0", [10, 20])],
              marks: [
                growthArrow({
                  startIndex: 0,
                  endIndex: 1,
                  endSeriesIndex: 1,
                  startValue: 10,
                  endValue: 20,
                  label: "+10",
                }),
              ],
            }),
          ),
        ),
      ],
    });
    expectF10Error(
      () => compile(oobDoc),
      "INVALID_CHART",
      "pages[0].root.spec.marks[0].endSeriesIndex",
    );
  });
});

describe("C08 Scenario 12 (WASM E2E): scatter & bubble compile, layout audit, determinism & strict errors", () => {
  it("compiles scatter and bubble across light and dark themes with XY marks, tuple limits, hollow opacity, size legends, and f64 > f32::MAX deterministically", () => {
    const light = makeLightTheme();
    using cjkFonts = FontSet.withBundledLatin();
    cjkFonts.register(cjkFontBytes);
    const lightCjk = appendFallbackFonts(light, { sans: [DEFAULT_SYNTHETIC_CJK_FAMILY] });
    const darkCjk = extendTheme(lightCjk, {
      colors: {
        canvas: "#0f172a",
        ink: "#f8fafc",
        accent: "#38bdf8",
      },
      chart: {
        series: ["#38bdf8", "#34d399", "#fbbf24"],
        labelColor: "ink",
        markerHaloColor: "canvas",
        calloutFill: "canvas",
        legendCardFill: "#1e293b",
      },
    });

    const doc = document({
      metadata: { title: "C08 Scatter & Bubble WASM E2E" },
      defaultPageSize: pageSize("16:9"),
      themes: { light: lightCjk, dark: darkCjk },
      defaultTheme: "light",
      pages: [
        page(
          { id: "scatter-light", fill: "canvas" },
          box(
            { padding: 24 },
            chart(
              scatter({
                series: [
                  scatterSeries(
                    "Core",
                    [
                      { x: -10, y: 12, label: "Alpha" },
                      { x: -0, y: 28, label: "Beta" },
                      { x: 25, y: 42 },
                    ],
                    { color: "accent", shape: "diamond" },
                  ),
                  false,
                  null,
                  scatterSeries("Peers", [
                    { x: 5, y: -6 },
                    { x: 18, y: 20, label: "中文" },
                  ]),
                ],
                xAxisLabel: "Revenue Growth (%)",
                yAxisLabel: "Operating Margin (%)",
                xValueFmt: "{:.0f}%",
                yValueFmt: "{:.0f}%",
                xLim: [-20, 40],
                yLim: [-20, 55],
                marks: [
                  undefined,
                  xReferenceLine(10, { label: "Median X", lineStyle: "dashed" }),
                  yReferenceLine(25, {
                    label: "Target Y",
                    labelPlacement: "legend",
                    lineStyle: "dotted",
                  }),
                  xBand(15, 35, { label: "High Growth", labelPlacement: "legend", opacity: 0.12 }),
                  yBand(30, 50, { edgeStyle: "dashed", opacity: 0.08 }),
                  xyPointMarker({ x: 30, y: 46, shape: "plus", label: "Benchmark" }),
                  xyCallout({ x: -10, y: 12, text: "Turnaround" }),
                ],
              }),
              { label: "sc-main" },
            ),
          ),
        ),
        page(
          { id: "bubble-dark", theme: "dark", fill: "canvas" },
          box(
            { padding: 24 },
            chart(
              bubble({
                series: [
                  bubbleSeries(
                    "EMEA",
                    [
                      { x: 12, y: 24, size: 25, label: "E1" },
                      { x: 68, y: 62, size: 100, label: "E2" },
                    ],
                    { color: "accent" },
                  ),
                  bubbleSeries("APAC", [{ x: 38, y: 45, size: 50 }]),
                ],
                xAxisLabel: "Growth",
                yAxisLabel: "ROIC",
                xLim: [0, 100],
                yLim: [0, 100],
                sizeLabel: "EV ($B)",
                sizeFmt: "${:,.0f}B",
                sizeMax: 120,
                sizeLegendLoc: "top",
                fillOpacity: 0,
                marks: [yReferenceLine(50, { label: "Hurdle", lineStyle: "dashed" })],
              }),
              { label: "bb-dark" },
            ),
          ),
        ),
        page(
          { id: "bubble-f64", fill: "canvas" },
          box(
            { padding: 24 },
            chart(
              bubble({
                series: [
                  bubbleSeries("Scale", [
                    { x: 1e45, y: 2e45, size: 1e45 },
                    { x: 3e45, y: 4e45, size: 4e45 },
                  ]),
                ],
                xLim: [0, 5e45],
                yLim: [0, 5e45],
                sizeLegendLoc: "none",
              }),
              { label: "bb-huge" },
            ),
          ),
        ),
      ],
    });

    using compiledA = compile(doc, { fonts: cjkFonts });
    using compiledB = compile(doc, { fonts: cjkFonts });
    expect(compiledA.diagnostics()).toEqual([]);
    expect(compiledA.summary().canEmitPdf).toBe(true);

    const md = compiledA.toMarkdown("layout");
    expect(md).toContain("(`sc-main`)");
    expect(md).toContain("(`bb-dark`)");
    expect(md).toContain("(`bb-huge`)");
    expect(md.match(/\| scatter \| plotBox:/g)?.length).toBe(1);
    expect(md.match(/\| bubble \| plotBox:/g)?.length).toBe(2);

    const pdfA = compiledA.emitPdf();
    const pdfB = compiledB.emitPdf();
    expect(pdfHeaderOf(pdfA)).toBe(PDF_HEADER);
    expect(Buffer.compare(Buffer.from(pdfA), Buffer.from(pdfB))).toBe(0);

    const dbgA = compiledA.emitDebugPdf();
    const dbgB = compiledB.emitDebugPdf();
    expect(pdfHeaderOf(dbgA)).toBe(PDF_HEADER);
    expect(Buffer.compare(Buffer.from(dbgA), Buffer.from(dbgB))).toBe(0);
  });

  it("rejects unknown keys, categorical marks in XY charts, and surfaces Pass 1 astPaths via WASM", () => {
    const light = makeLightTheme();

    const unknownFieldDoc = {
      defaultPageSize: { width: 480, height: 280 },
      themes: { light },
      defaultTheme: "light",
      pages: [
        {
          type: "page",
          root: {
            type: "chart",
            spec: {
              type: "scatter",
              series: [{ name: "S", points: [{ x: 1, y: 2 }] }],
              showValues: true,
            },
          },
        },
      ],
    };
    expectF10Error(() => Reflect.apply(compile, undefined, [unknownFieldDoc]), "INVALID_JSON");

    const categoricalMarkDoc = {
      defaultPageSize: { width: 480, height: 280 },
      themes: { light },
      defaultTheme: "light",
      pages: [
        {
          type: "page",
          root: {
            type: "chart",
            spec: {
              type: "bubble",
              series: [{ name: "B", points: [{ x: 1, y: 2, size: 10 }] }],
              marks: [
                {
                  type: "growthArrow",
                  startIndex: 0,
                  endIndex: 1,
                  startValue: 1,
                  endValue: 2,
                  label: "+1",
                },
              ],
            },
          },
        },
      ],
    };
    expectF10Error(() => Reflect.apply(compile, undefined, [categoricalMarkDoc]), "INVALID_JSON");

    const nonPositiveSize = document({
      defaultPageSize: { width: 480, height: 280 },
      themes: { light },
      defaultTheme: "light",
      pages: [page({}, chart(bubble({ series: [bubbleSeries("B", [{ x: 1, y: 2, size: 0 }])] })))],
    });
    expectF10Error(
      () => compile(nonPositiveSize),
      "INVALID_CHART",
      "pages[0].root.spec.series[0].points[0].size",
    );

    const smallSizeMax = document({
      defaultPageSize: { width: 480, height: 280 },
      themes: { light },
      defaultTheme: "light",
      pages: [
        page(
          {},
          chart(bubble({ series: [bubbleSeries("B", [{ x: 1, y: 2, size: 50 }])], sizeMax: 40 })),
        ),
      ],
    });
    expectF10Error(() => compile(smallSizeMax), "INVALID_CHART", "pages[0].root.spec.sizeMax");

    const badOpacity = document({
      defaultPageSize: { width: 480, height: 280 },
      themes: { light },
      defaultTheme: "light",
      pages: [
        page(
          {},
          chart(
            bubble({ series: [bubbleSeries("B", [{ x: 1, y: 2, size: 10 }])], fillOpacity: 1.5 }),
          ),
        ),
      ],
    });
    expectF10Error(() => compile(badOpacity), "INVALID_VALUE", "pages[0].root.spec.fillOpacity");
  });
});

describe("callout bar-label routing and leader/anchor collision diagnostics", () => {
  it("routes flanked timelineBars callouts and large labeled bubble xyCallout cleanly with deterministic PDFs", () => {
    const light = makeLightTheme();
    const flankedBars = timelineBars({
      categories: ["2026", "2027", "2028", "2029", "2030"],
      values: [7950, 5274, 6100, 4800, 6200],
      valueFmt: "${:,.0f}M",
      showValues: true,
      legendLoc: "none",
      marks: [callout({ categoryIndex: 1, value: 5274, text: "$14.9B due 2026-2028" })],
    });

    const doc = document({
      defaultPageSize: { width: 460, height: 260 },
      themes: { light },
      defaultTheme: "light",
      pages: [
        page(
          { id: "flanked-regular", fill: "canvas" },
          box({ padding: 20 }, chart(flankedBars, { label: "maturity-regular" })),
        ),
        page(
          { id: "flanked-compact", size: { width: 310, height: 180 }, fill: "canvas" },
          box({ padding: 10 }, chart(flankedBars, { label: "maturity-compact" })),
        ),
        page(
          { id: "bubble-callout", fill: "canvas" },
          box(
            { padding: 20 },
            chart(
              bubble({
                series: [
                  bubbleSeries("Cohort", [
                    { x: 50, y: 50, size: 100, label: "A" },
                    { x: 20, y: 25, size: 20 },
                  ]),
                ],
                xLim: [0, 100],
                yLim: [0, 100],
                sizeLegendLoc: "none",
                legendLoc: "none",
                marks: [xyCallout({ x: 50, y: 50, text: "Core asset" })],
              }),
              { label: "large-bubble-callout" },
            ),
          ),
        ),
      ],
    });

    using compiledA = compile(doc);
    using compiledB = compile(doc);
    expect(compiledA.diagnostics()).toEqual([]);
    expect(compiledA.summary().canEmitPdf).toBe(true);

    const pdfA = compiledA.emitPdf();
    const pdfB = compiledB.emitPdf();
    expect(pdfHeaderOf(pdfA)).toBe(PDF_HEADER);
    expect(Buffer.compare(Buffer.from(pdfA), Buffer.from(pdfB))).toBe(0);
  });

  it("emits CHART_LABEL_COLLISION and blocks emitPdf when callout leader or anchor overlaps labels", () => {
    const light = makeLightTheme();

    const categoricalBlocked = document({
      defaultPageSize: { width: 460, height: 260 },
      themes: { light },
      defaultTheme: "light",
      pages: [
        page(
          { id: "cat-blocked", fill: "canvas" },
          box(
            { padding: 20 },
            chart(
              multiScenarioLines({
                categories: ["Q1", "Q2", "Q3", "Q4"],
                series: [
                  lineSeries("Primary Revenue Series", [10, 15, 20, 25]),
                  lineSeries("Secondary Margin Series", [8, 12, 14, 18]),
                ],
                yLim: [0, 100],
                endLabels: "none",
                legendLoc: "upperLeft",
                legendNcol: 1,
                marks: [callout({ categoryIndex: 0, value: 92, text: "Blocked note" })],
              }),
              { label: "msl-blocked" },
            ),
          ),
        ),
      ],
    });

    using catCompiled = compile(categoricalBlocked);
    const catDiags = catCompiled.diagnostics();
    expect(catDiags.length).toBeGreaterThan(0);
    expect(
      catDiags.some(
        (d) =>
          d.code === "CHART_LABEL_COLLISION" &&
          d.message.includes("1 callout with leader or anchor overlapping labels"),
      ),
    ).toBe(true);
    expect(catCompiled.summary().canEmitPdf).toBe(false);
    expectF10Error(() => catCompiled.emitPdf(), "EMIT_BLOCKED");

    const xyBlocked = document({
      defaultPageSize: { width: 460, height: 260 },
      themes: { light },
      defaultTheme: "light",
      pages: [
        page(
          { id: "xy-blocked", fill: "canvas" },
          box(
            { padding: 20 },
            chart(
              scatter({
                series: [
                  scatterSeries("Enterprise Growth", [{ x: 80, y: 25 }]),
                  scatterSeries("Mid-Market Core", [{ x: 70, y: 35 }]),
                ],
                xLim: [0, 100],
                yLim: [0, 100],
                legendLoc: "upperLeft",
                legendNcol: 1,
                marks: [xyCallout({ x: 8, y: 92, text: "Blocked XY" })],
              }),
              { label: "scatter-blocked" },
            ),
          ),
        ),
      ],
    });

    using xyCompiled = compile(xyBlocked);
    const xyDiags = xyCompiled.diagnostics();
    expect(
      xyDiags.some(
        (d) =>
          d.code === "CHART_LABEL_COLLISION" &&
          d.message.includes("1 callout with leader or anchor overlapping labels"),
      ),
    ).toBe(true);
    expect(xyCompiled.summary().canEmitPdf).toBe(false);
    expectF10Error(() => xyCompiled.emitPdf(), "EMIT_BLOCKED");
  });

  it("emits CHART_LABEL_COLLISION and blocks emitPdf when narrow groupedBars value labels overlap adjacent taller bars", () => {
    const light = makeLightTheme();

    const makeGroupedDoc = (slotWidth: number, showValues = true) =>
      document({
        defaultPageSize: pageSize("A4"),
        themes: { light },
        defaultTheme: "light",
        pages: [
          page(
            { id: "narrow-gb", fill: "canvas" },
            chart(
              groupedBars({
                categories: ["FY21", "FY22", "FY23", "FY24", "FY25"],
                valueFmt: "{:,.0f}",
                showValues,
                series: [
                  barSeries("Series A", [980, 1094, 1181, 1320, 1450]),
                  barSeries("Series B", [1850, 2150, 2480, 2790, 3100]),
                ],
              }),
              { label: "narrow-grouped-bars", width: slotWidth, height: 185 },
            ),
          ),
        ],
      });

    using blocked = compile(makeGroupedDoc(255));
    const diags = blocked.diagnostics();
    expect(
      diags.some(
        (d) =>
          d.code === "CHART_LABEL_COLLISION" && d.message.includes("4 labels overlapping bars"),
      ),
    ).toBe(true);
    expect(blocked.summary().canEmitPdf).toBe(false);
    expect(blocked.toMarkdown("layout")).toContain("4 labels overlapping bars");
    expectF10Error(() => blocked.emitPdf(), "EMIT_BLOCKED");

    using widened = compile(makeGroupedDoc(420));
    expect(widened.diagnostics()).toEqual([]);
    expect(widened.summary().canEmitPdf).toBe(true);
    expect(pdfHeaderOf(widened.emitPdf())).toBe(PDF_HEADER);

    using hidden = compile(makeGroupedDoc(255, false));
    expect(hidden.diagnostics()).toEqual([]);
  });
});

describe("Scenario 9: stackedHorizontalBars and inside-segment labels WASM E2E", () => {
  it("compiles fixed-envelope stackedHorizontalBars (showTotals: false, segmentLabels: 'fit') and stackedTimelineBars (segmentLabels: 'fit') deterministically via Node WASM with zero diagnostics", () => {
    const light = makeLightTheme();
    const dark = makeDarkTheme(light);

    const doc = document({
      metadata: { title: "Stacked Horizontal Bars & Inside Labels E2E" },
      defaultPageSize: { width: 560, height: 360 },
      themes: { light, dark },
      defaultTheme: "light",
      pages: [
        page(
          { id: "budget-envelope", fill: "canvas" },
          box(
            { padding: 28 },
            chart(
              stackedHorizontalBars({
                categories: ["Engineering", "Go-to-Market", "Operations"],
                series: [
                  barSeries("Core Platform", [0.58, 0.45, 0.64], { color: "#1e3a8a" }),
                  false,
                  null,
                  barSeries("Growth", [0.4, 0.55, 0.36], { color: "#facc15" }),
                  barSeries("Reserve", [0.02, -0, 0], { color: "#0d9488" }),
                ],
                axisLabel: "Share of Budget",
                valueFmt: "{:.0%}",
                xLim: [0, 1],
                showTotals: false,
                segmentLabels: "fit",
                legendLoc: "top",
                marks: [
                  undefined,
                  referenceLine(0.5, { label: "50%", lineStyle: "dashed" }),
                  callout({ categoryIndex: 0, value: 0.29, text: "Core share" }),
                ],
              }),
              { label: "budget-split" },
            ),
          ),
        ),
        page(
          { id: "vertical-fit", theme: "dark", fill: "canvas" },
          box(
            { padding: 28 },
            chart(
              stackedTimelineBars({
                categories: ["FY24", "FY25", "FY26E"],
                series: [
                  barSeries("Core", [50, 60, 72], { color: "#1e3a8a" }),
                  barSeries("Cloud", [30, 38, 46], { color: "#facc15" }),
                ],
                forecastStart: 2,
                valueFmt: "${:.0f}M",
                yLim: [0, 150],
                showTotals: true,
                segmentLabels: "fit",
                marks: [
                  lineOverlay({
                    values: [25, 30, 36],
                    axis: { type: "primary" },
                    marker: "none",
                    label: "Floor",
                  }),
                ],
              }),
              { label: "vertical-mix" },
            ),
          ),
        ),
      ],
    });

    using compiledA = compile(doc);
    using compiledB = compile(doc);
    expect(compiledA.diagnostics()).toEqual([]);
    expect(compiledA.summary().canEmitPdf).toBe(true);

    const md = compiledA.toMarkdown("layout");
    expect(md).toContain("(`budget-split`)");
    // 7 nonzero segments drawn (2 zero Reserve entries excluded): Engineering 0.02 sliver
    // and Engineering Core 0.29 callout-dot occlusion omit 2 labels -> 5/7.
    expect(md).toMatch(
      new RegExp(
        `\\(\`budget-split\`\\).*\\| stackedHorizontalBars \\| ${PLOT_BOX_RE} \\| x: \\[0, 1\\] \\| legend: top \\(1r\\) \\| segLabels: 5\\/7$`,
        "m",
      ),
    );
    expect(md).toContain("(`vertical-mix`)");
    expect(md).toMatch(
      new RegExp(
        `\\(\`vertical-mix\`\\).*\\| stackedTimelineBars \\| ${PLOT_BOX_RE} \\| y: \\[0, 150\\] \\| legend: top \\(1r\\) \\| segLabels: 6\\/6$`,
        "m",
      ),
    );

    const pdfA = compiledA.emitPdf();
    const pdfB = compiledB.emitPdf();
    expect(pdfHeaderOf(pdfA)).toBe(PDF_HEADER);
    expect(Buffer.compare(Buffer.from(pdfA), Buffer.from(pdfB))).toBe(0);

    const dbgA = compiledA.emitDebugPdf();
    const dbgB = compiledB.emitDebugPdf();
    expect(pdfHeaderOf(dbgA)).toBe(PDF_HEADER);
    expect(Buffer.compare(Buffer.from(dbgA), Buffer.from(dbgB))).toBe(0);
  });

  it("enforces Pass 1 astPaths and strict deny_unknown_fields on stackedHorizontalBars through WASM", () => {
    const light = makeLightTheme();

    const unknownKeyDoc = {
      defaultPageSize: { width: 480, height: 280 },
      themes: { light },
      defaultTheme: "light",
      pages: [
        {
          type: "page",
          root: {
            type: "chart",
            spec: {
              type: "stackedHorizontalBars",
              categories: ["A"],
              series: [{ name: "S", values: [10] }],
              forecastStart: 0,
            },
          },
        },
      ],
    };
    expectF10Error(() => Reflect.apply(compile, undefined, [unknownKeyDoc]), "INVALID_JSON");

    const fitPctOverflow = document({
      defaultPageSize: { width: 480, height: 280 },
      themes: { light },
      defaultTheme: "light",
      pages: [
        page(
          { id: "pct-ovf" },
          chart(
            stackedHorizontalBars({
              categories: ["R0"],
              series: [barSeries("Pos", [1e308]), barSeries("Neg", [-1e308])],
              valueFmt: "{:.0%}",
              xLim: [-1, 1],
              segmentLabels: "fit",
            }),
          ),
        ),
      ],
    });
    expectF10Error(
      () => compile(fitPctOverflow),
      "INVALID_CHART",
      "pages[0].root.spec.series[0].values[0]",
    );
  });
});

describe("Scenario 6: Chart layout audit domain & segLabels WASM/CLI parity", () => {
  it("emits identical domain and segLabels cues from WASM toMarkdown('layout') and CLI f10 check -f layout", () => {
    const light = makeLightTheme();

    const doc = document({
      metadata: { title: "Chart Audit Cues Parity" },
      defaultPageSize: { width: 520, height: 300 },
      themes: { light },
      defaultTheme: "light",
      pages: [
        page(
          { id: "stacked-sec", fill: "canvas" },
          box(
            { padding: 20 },
            chart(
              stackedTimelineBars({
                categories: ["Q1", "Q2"],
                series: [
                  barSeries("Core", [50, 55]),
                  barSeries("Sliver", [1, 0]),
                  barSeries("Cloud", [40, 35]),
                ],
                yLim: [0, 100],
                showTotals: false,
                segmentLabels: "fit",
                legendLoc: "none",
                marks: [
                  lineOverlay({
                    values: [0.15, 0.3],
                    axis: {
                      type: "secondary",
                      yLim: [0, 0.5],
                      valueFmt: "{:.0%}",
                      axisLabel: "Margin",
                    },
                    marker: "none",
                  }),
                ],
              }),
              { label: "parity-stb-sec" },
            ),
          ),
        ),
        page(
          { id: "horiz-stacked", fill: "canvas" },
          box(
            { padding: 20 },
            chart(
              stackedHorizontalBars({
                categories: ["North", "South"],
                series: [barSeries("Core", [60, 60]), barSeries("Overflow", [40, 40])],
                xLim: [0, 50],
                showTotals: false,
                segmentLabels: "fit",
                legendLoc: "none",
              }),
              { label: "parity-shb-clip" },
            ),
          ),
        ),
        page(
          { id: "horiz-bars", fill: "canvas" },
          box(
            { padding: 20 },
            chart(
              horizontalBars({
                categories: ["East", "West"],
                values: [40, 95],
              }),
              { label: "parity-hb" },
            ),
          ),
        ),
        page(
          { id: "xy-bubble", fill: "canvas" },
          box(
            { width: 240, height: 140, align: "stretch", valign: "stretch" },
            chart(
              bubble({
                series: [
                  bubbleSeries("EMEA", [
                    { x: 20, y: 30, size: 25 },
                    { x: 140, y: 50, size: 100 },
                  ]),
                ],
                xLim: [0, 100],
                yLim: [0, 80],
              }),
              { label: "parity-bubble" },
            ),
          ),
        ),
        page(
          { id: "extreme", fill: "canvas" },
          box(
            { padding: 20 },
            chart(
              timelineBars({
                categories: ["T1", "T2"],
                values: [4e15, 8e15],
                yLim: [0, 1e16],
                showValues: false,
              }),
              { label: "parity-extreme" },
            ),
          ),
        ),
      ],
    });

    using compiled = compile(doc);
    expect(compiled.diagnostics()).toEqual([]);
    const wasmMd = compiled.toMarkdown("layout");

    const jsonPath = join(tempDir, "chart-audit-cues-parity.json");
    writeFileSync(jsonPath, JSON.stringify(doc), "utf8");
    const cli = spawnSync(process.execPath, [DIST_BIN_PATH, "check", jsonPath, "-f", "layout"], {
      cwd: REPO_ROOT,
      encoding: "utf8",
    });
    expect(cli.status, cli.stderr).toBe(0);
    expect(cli.stdout).toBe(wasmMd);

    const lineFor = (label: string): string => {
      const line = wasmMd.split("\n").find((entry) => entry.includes(`\`chart\` (\`${label}\`)`));
      if (line === undefined) {
        throw new Error(`missing line for ${label} in:\n${wasmMd}`);
      }
      return line;
    };

    expect(lineFor("parity-stb-sec")).toMatch(
      new RegExp(
        `\\| stackedTimelineBars \\| ${PLOT_BOX_RE} \\| y: \\[0, 100\\] \\| y2: \\[0, 0\\.5\\] \\| segLabels: 4\\/5$`,
      ),
    );
    expect(lineFor("parity-shb-clip")).toMatch(
      new RegExp(
        `\\| stackedHorizontalBars \\| ${PLOT_BOX_RE} \\| x: \\[0, 50\\] \\| segLabels: 2\\/2 \\| clipped$`,
      ),
    );
    expect(lineFor("parity-hb")).toMatch(
      new RegExp(`\\| horizontalBars \\| ${PLOT_BOX_RE} \\| x: \\[0, 100\\]$`),
    );
    expect(lineFor("parity-bubble")).toMatch(
      new RegExp(
        `\\| bubble \\| ${PLOT_BOX_RE} \\| x: \\[0, 100\\] \\| y: \\[0, 80\\] \\| legend: top \\(1r\\) \\| compact\\(narrow, short\\) \\| clipped$`,
      ),
    );
    expect(lineFor("parity-extreme")).toMatch(
      new RegExp(`\\| timelineBars \\| ${PLOT_BOX_RE} \\| y: \\[0, 1e16\\]$`),
    );
  });
});

describe("C10 Scenario 10: pie & donut WASM E2E, audit, PDF, PPTX, errors, and determinism", () => {
  it("compiles multi-slice and 100% single-slice pie & donut charts deterministically to layout audit, PDF, Debug X-ray PDF, and PPTX via WASM", () => {
    const light = makeLightTheme();
    const dark = makeDarkTheme(light);

    const doc = document({
      metadata: { title: "C10 Polar Charts WASM E2E" },
      defaultPageSize: { width: 640, height: 360 },
      themes: { light, dark },
      defaultTheme: "light",
      pages: [
        page(
          { id: "pie-multi-light", fill: "canvas" },
          box(
            { padding: 20 },
            chart(
              pie({
                slices: [
                  pieSlice("Equities", 45),
                  false,
                  null,
                  pieSlice("Fixed Income", 30, { color: "accent" }),
                  undefined,
                  pieSlice("Real Assets", 15),
                  pieSlice("Cash", 10, { color: "#0f766e" }),
                ],
                sliceLabels: "percent",
                labelPlacement: "auto",
                legendLoc: "right",
              }),
              { label: "alloc-pie" },
            ),
          ),
        ),
        page(
          { id: "donut-multi-dark", theme: "dark", fill: "canvas" },
          box(
            { padding: 20 },
            chart(
              donut({
                slices: [
                  pieSlice("North America", 420),
                  pieSlice("EMEA", 260),
                  pieSlice("APAC", 180),
                  pieSlice("LatAm", 75),
                  pieSlice("MEA", 45),
                  pieSlice("Other", 20),
                ],
                innerRadiusRatio: 0.6,
                centerValue: "$1.0B",
                centerLabel: "Total ARR",
                valueFmt: "${:,.0f}M",
                percentFmt: "{:.1%}",
                sliceLabels: "nameAndPercent",
                labelPlacement: "outside",
                legendLoc: "none",
              }),
              { label: "arr-donut" },
            ),
          ),
        ),
        page(
          { id: "pie-single", fill: "canvas" },
          box(
            { padding: 20 },
            chart(
              pie({
                slices: [pieSlice("Core Mandate", 1e100)],
                sliceLabels: "percent",
                legendLoc: "bottom",
              }),
              { label: "single-pie" },
            ),
          ),
        ),
        page(
          { id: "donut-single", fill: "canvas" },
          box(
            { padding: 20 },
            chart(
              donut({
                slices: [pieSlice("Funded", 100)],
                innerRadiusRatio: 0.58,
                centerValue: "100%",
                centerLabel: "Deployed",
                sliceLabels: "none",
                legendLoc: "top",
              }),
              { label: "single-donut" },
            ),
          ),
        ),
      ],
    });

    using compiledA = compile(doc);
    using compiledB = compile(doc);
    expect(compiledA.diagnostics()).toEqual([]);
    expect(compiledA.summary().canEmitPdf).toBe(true);

    // Markdown layout audit reports polar `r` and optional `sliceLabels` cues with no axis domains.
    const md = compiledA.toMarkdown("layout");
    const lineFor = (label: string): string => {
      const line = md.split("\n").find((entry) => entry.includes(`\`chart\` (\`${label}\`)`));
      if (line === undefined) {
        throw new Error(`missing line for ${label} in:\n${md}`);
      }
      return line;
    };
    expect(lineFor("alloc-pie")).toMatch(
      new RegExp(
        `\\| pie \\| ${PLOT_BOX_RE} \\| legend: right \\(4r\\) \\| r: ${PT_RE}pt \\| sliceLabels: 4in\\/0out$`,
      ),
    );
    expect(lineFor("arr-donut")).toMatch(
      new RegExp(`\\| donut \\| ${PLOT_BOX_RE} \\| r: ${PT_RE}pt \\| sliceLabels: 0in\\/6out$`),
    );
    expect(lineFor("single-pie")).toMatch(
      new RegExp(
        `\\| pie \\| ${PLOT_BOX_RE} \\| legend: bottom \\(1r\\) \\| r: ${PT_RE}pt \\| sliceLabels: 1in\\/0out$`,
      ),
    );
    expect(lineFor("single-donut")).toMatch(
      new RegExp(`\\| donut \\| ${PLOT_BOX_RE} \\| legend: top \\(1r\\) \\| r: ${PT_RE}pt$`),
    );
    expect(lineFor("single-donut")).not.toContain("| sliceLabels:");

    // Deterministic PDF and Debug X-ray PDF bytes.
    const pdfA = compiledA.emitPdf();
    const pdfB = compiledB.emitPdf();
    expect(pdfHeaderOf(pdfA)).toBe(PDF_HEADER);
    expect(Buffer.compare(Buffer.from(pdfA), Buffer.from(pdfB))).toBe(0);

    const dbgA = compiledA.emitDebugPdf();
    const dbgB = compiledB.emitDebugPdf();
    expect(pdfHeaderOf(dbgA)).toBe(PDF_HEADER);
    expect(Buffer.compare(Buffer.from(dbgA), Buffer.from(dbgB))).toBe(0);

    // Deterministic PPTX bytes + OOXML structural inspection via parseZip.
    const pptxA = compiledA.emitPptx();
    const pptxB = compiledB.emitPptx();
    expect(Buffer.compare(Buffer.from(pptxA), Buffer.from(pptxB))).toBe(0);

    const zip = parseZip(pptxA);
    const slide1 = zip.readText("ppt/slides/slide1.xml");
    const slide2 = zip.readText("ppt/slides/slide2.xml");
    const slide3 = zip.readText("ppt/slides/slide3.xml");
    const slide4 = zip.readText("ppt/slides/slide4.xml");

    expect(slide1).toContain("<a:cubicBezTo>");
    expect(slide1).toContain('txBox="1"');
    expect(slide1).toContain("Equities");

    expect(slide2).toContain("<a:cubicBezTo>");
    expect(slide2).toContain('txBox="1"');
    expect(slide2).toContain("$1.0B");
    expect(slide2).toContain("Total ARR");

    expect(slide3).toContain('<a:prstGeom prst="ellipse">');
    expect(slide3).toContain("Core Mandate");

    expect(slide4).toContain("<a:cubicBezTo>");
    expect((slide4.match(/<a:moveTo>/g) ?? []).length).toBeGreaterThanOrEqual(2);
    expect((slide4.match(/<a:close\/>/g) ?? []).length).toBeGreaterThanOrEqual(2);
    expect(slide4).toContain("Deployed");
  });

  it("surfaces Pass 1/2/3 fail-fast errors and diagnostics with exact astPaths for pie and donut via WASM", () => {
    const light = makeLightTheme();

    // Unknown fields (`pie` with `innerRadiusRatio`, `donut` with `marks`) -> INVALID_JSON.
    for (const badSpec of [
      { type: "pie", slices: [{ label: "A", value: 1 }], innerRadiusRatio: 0.5 },
      { type: "donut", slices: [{ label: "A", value: 1 }], marks: [] },
      { type: "pie", slices: [{ label: "A", value: 1, extra: true }] },
    ]) {
      const badDoc = {
        defaultPageSize: { width: 480, height: 280 },
        themes: { light },
        defaultTheme: "light",
        pages: [{ type: "page", root: { type: "chart", spec: badSpec } }],
      };
      expectF10Error(() => Reflect.apply(compile, undefined, [badDoc]), "INVALID_JSON");
    }

    const wrap = (spec: ReturnType<typeof pie> | ReturnType<typeof donut>) =>
      document({
        defaultPageSize: { width: 480, height: 280 },
        themes: { light },
        defaultTheme: "light",
        pages: [page({ id: "p0" }, chart(spec))],
      });

    // Pass 1 strict rejections.
    expectF10Error(
      () => compile(wrap(pie({ slices: [] }))),
      "INVALID_CHART",
      "pages[0].root.spec.slices",
    );
    expectF10Error(
      () => compile(wrap(pie({ slices: [pieSlice("Zero", 0)] }))),
      "INVALID_CHART",
      "pages[0].root.spec.slices[0].value",
    );
    expectF10Error(
      () => compile(wrap(pie({ slices: [pieSlice("Neg", -5)] }))),
      "INVALID_CHART",
      "pages[0].root.spec.slices[0].value",
    );
    expectF10Error(
      () => compile(wrap(pie({ slices: [pieSlice("A", 1e308), pieSlice("B", 1e308)] }))),
      "INVALID_CHART",
      "pages[0].root.spec.slices[1].value",
    );
    expectF10Error(
      () => compile(wrap(pie({ slices: [pieSlice("Big", 1e308), pieSlice("Tiny", 1e-308)] }))),
      "INVALID_CHART",
      "pages[0].root.spec.slices[1].value",
    );
    expectF10Error(
      () => compile(wrap(donut({ slices: [pieSlice("A", 10)], innerRadiusRatio: 0.2 }))),
      "INVALID_VALUE",
      "pages[0].root.spec.innerRadiusRatio",
    );
    expectF10Error(
      () => compile(wrap(donut({ slices: [pieSlice("A", 10)], innerRadiusRatio: 0.9 }))),
      "INVALID_VALUE",
      "pages[0].root.spec.innerRadiusRatio",
    );
    expectF10Error(
      () => compile(wrap(donut({ slices: [pieSlice("A", 10)], centerValue: "   " }))),
      "INVALID_VALUE",
      "pages[0].root.spec.centerValue",
    );
    expectF10Error(
      () => compile(wrap(pie({ slices: [pieSlice("A", 10)], legendNcol: 0 }))),
      "INVALID_VALUE",
      "pages[0].root.spec.legendNcol",
    );

    // Pass 2 unknown color token.
    expectF10Error(
      () => compile(wrap(pie({ slices: [pieSlice("A", 10, { color: "nonexistentToken" })] }))),
      "UNKNOWN_COLOR_TOKEN",
      "pages[0].root.spec.slices[0].color",
    );

    // Pass 3: overflowing `inside` slice label emits CHART_LABEL_COLLISION and blocks emitPdf().
    using insideCollision = compile(
      wrap(
        pie({
          slices: [pieSlice("Major", 99), pieSlice("Tiny", 1)],
          sliceLabels: "nameAndPercent",
          labelPlacement: "inside",
          legendLoc: "none",
        }),
      ),
    );
    expect(insideCollision.diagnostics().map((d) => d.code)).toContain("CHART_LABEL_COLLISION");
    expect(insideCollision.summary().canEmitPdf).toBe(false);
    expectF10Error(() => insideCollision.emitPdf(), "EMIT_BLOCKED");
    expect(insideCollision.toMarkdown("layout")).toMatch(
      new RegExp(
        `\\| pie \\| ${PLOT_BOX_RE} \\| r: ${PT_RE}pt \\| sliceLabels: 2in\\/0out \\| !CHART_LABEL_COLLISION$`,
        "m",
      ),
    );

    // Pass 3: tiny viewport preserves CHART_TOO_SMALL + MISSING_GLYPH parity and omits polar cues.
    using tinyMissing = compile(
      document({
        defaultPageSize: { width: 60, height: 40 },
        themes: { light },
        defaultTheme: "light",
        pages: [
          page(
            { id: "tiny" },
            chart(
              donut({
                slices: [pieSlice("Alpha\uE001", 100)],
                centerValue: "$1\uE002",
                centerLabel: "Sum\uE003",
              }),
            ),
          ),
        ],
      }),
    );
    const tinyCodes = tinyMissing.diagnostics().map((d) => d.code);
    expect(tinyCodes).toContain("CHART_TOO_SMALL");
    expect(tinyCodes).toContain("MISSING_GLYPH");
    const tinyMd = tinyMissing.toMarkdown("layout");
    expect(tinyMd).not.toContain("| r:");
    expect(tinyMd).not.toContain("| sliceLabels:");
  });

  it("enforces share-monotonic auto placement and emits polar layout Markdown cues via WASM", () => {
    const light = makeLightTheme();

    const doc = document({
      metadata: { title: "Polar Monotonic Auto & Cues WASM E2E" },
      defaultPageSize: { width: 480, height: 300 },
      themes: { light },
      defaultTheme: "light",
      pages: [
        // Scenario 3: 4-slice donut with orientation bias ([178, 91, 120, 43]) promotes all 4 outside.
        page(
          { id: "monotonic-donut", fill: "canvas" },
          box(
            { width: 420, height: 260 },
            chart(
              donut({
                innerRadiusRatio: 0.58,
                centerValue: "$432M",
                centerLabel: "FY26E Gross Profit",
                percentFmt: "{:.1%}",
                sliceLabels: "nameAndPercent",
                labelPlacement: "auto",
                legendLoc: "none",
                slices: [
                  pieSlice("Storage (LFP)", 178),
                  pieSlice("Power", 91),
                  pieSlice("GridOS Software", 120),
                  pieSlice("Lifecycle O&M", 43),
                ],
              }),
              { label: "monotonic-donut" },
            ),
          ),
        ),
        // Scenario 2(b): Mixed inside/outside `auto` pie emits `<in>in/<out>out` with sum == 6.
        page(
          { id: "mixed-auto-pie", fill: "canvas" },
          box(
            { width: 420, height: 240 },
            chart(
              pie({
                sliceLabels: "percent",
                labelPlacement: "auto",
                legendLoc: "right",
                slices: [
                  pieSlice("Enterprise", 50),
                  pieSlice("Mid-Market", 35),
                  pieSlice("SMB", 5),
                  pieSlice("Direct", 4),
                  pieSlice("Partner", 3.5),
                  pieSlice("Other", 2.5),
                ],
              }),
              { label: "mixed-auto-pie" },
            ),
          ),
        ),
        // Scenario 2(g): UNBOUNDED_SIZE omits both `| r:` and `| sliceLabels:`.
        page(
          { id: "unbounded-polar", fill: "canvas" },
          stack({}, [
            chart(
              donut({
                slices: [pieSlice("A", 60), pieSlice("B", 40)],
              }),
              { label: "unbounded-polar" },
            ),
          ]),
        ),
      ],
    });

    using compiled = compile(doc);
    const diags = compiled.diagnostics();
    expect(diags).toHaveLength(1);
    expect(diags[0]?.code).toBe("UNBOUNDED_SIZE");
    expect(diags[0]?.pageId).toBe("unbounded-polar");

    const md = compiled.toMarkdown("layout");
    const lineFor = (label: string): string => {
      const line = md.split("\n").find((entry) => entry.includes(`\`chart\` (\`${label}\`)`));
      if (line === undefined) {
        throw new Error(`missing line for ${label} in:\n${md}`);
      }
      return line;
    };

    const donutLine = lineFor("monotonic-donut");
    expect(donutLine).toMatch(
      new RegExp(`\\| donut \\| ${PLOT_BOX_RE} \\| r: ${PT_RE}pt \\| sliceLabels: 0in\\/4out$`),
    );
    expect(donutLine).not.toContain("| x:");
    expect(donutLine).not.toContain("| y:");
    expect(donutLine).not.toContain("| segLabels:");

    const mixedLine = lineFor("mixed-auto-pie");
    const mixedMatch = mixedLine.match(
      new RegExp(
        `\\| pie \\| ${PLOT_BOX_RE} \\| legend: right \\(6r\\) \\| r: ${PT_RE}pt \\| sliceLabels: (\\d+)in\\/(\\d+)out$`,
      ),
    );
    expect(mixedMatch).not.toBeNull();
    const insideCount = Number(mixedMatch?.[1]);
    const outsideCount = Number(mixedMatch?.[2]);
    expect(insideCount).toBeGreaterThanOrEqual(2);
    expect(outsideCount).toBeGreaterThanOrEqual(2);
    expect(insideCount + outsideCount).toBe(6);

    const unboundedLine = lineFor("unbounded-polar");
    expect(unboundedLine).toContain("| donut | plotBox: 0x0pt | !UNBOUNDED_SIZE");
    expect(unboundedLine).not.toContain("| r:");
    expect(unboundedLine).not.toContain("| sliceLabels:");
  });
});

function extractPptxCxnSpecs(slideXml: string): readonly {
  readonly cx: number;
  readonly cy: number;
  readonly color: string;
  readonly dash: string;
}[] {
  const specs: { cx: number; cy: number; color: string; dash: string }[] = [];
  for (const match of slideXml.matchAll(/<p:cxnSp>[\s\S]*?<\/p:cxnSp>/g)) {
    const block = match[0];
    const extMatch = block.match(/<a:ext cx="(\d+)" cy="(\d+)"\/>/);
    const colorMatch = block.match(/<a:srgbClr val="([0-9A-Fa-f]{6})"/);
    const dashMatch = block.match(/<a:prstDash val="([^"]+)"\/>/);
    if (extMatch !== null && colorMatch !== null && dashMatch !== null) {
      specs.push({
        cx: Number(extMatch[1]),
        cy: Number(extMatch[2]),
        color: colorMatch[1] ?? "",
        dash: dashMatch[1] ?? "",
      });
    }
  }
  return specs;
}

describe("Scenario 7: categoryLine TypeScript SDK, WASM E2E, PDF & PPTX emission", () => {
  it("compiles vertical and horizontal categoryLine charts deterministically to PDF and PPTX via WASM", async () => {
    const nodeRoot = await import("../src/node/root.js");
    expect(nodeRoot.categoryLine).toBe(categoryLine);

    const light = makeLightTheme();
    const dark = makeDarkTheme(light);

    const buildDoc = (withMarks: boolean) =>
      document({
        metadata: { title: "CategoryLine WASM E2E" },
        defaultPageSize: { width: 540, height: 320 },
        themes: { light, dark },
        defaultTheme: "light",
        pages: [
          page(
            { id: "vertical-catline", fill: "canvas" },
            box(
              { padding: 14 },
              chart(
                timelineBars({
                  categories: ["Q1", "Q2", "Q3", "Q4"],
                  values: [30, 48, 42, 65],
                  axisLabel: "Revenue ($M)",
                  valueFmt: "${:.0f}M",
                  marks: withMarks
                    ? [
                        categoryLine(2, {
                          position: "start",
                          label: "Pricing Reset",
                          labelPlacement: "inline",
                          color: "#E11D48",
                          lineStyle: "dashed",
                        }),
                        nodeRoot.categoryLine(3, {
                          position: "end",
                          label: "Cutoff",
                          labelPlacement: "legend",
                          color: "#0D9488",
                          lineStyle: "dotted",
                        }),
                      ]
                    : [],
                }),
                { label: "tb-catline" },
              ),
            ),
          ),
          page(
            { id: "horizontal-catline", theme: "dark", fill: "canvas" },
            box(
              { padding: 14 },
              chart(
                footballField({
                  ranges: [
                    footballFieldRange("DCF", 40, 66, { midpoint: 52 }),
                    footballFieldRange("Comps", 34, 58, { midpoint: 46 }),
                  ],
                  axisLabel: "Implied Price ($)",
                  valueFmt: "${:.0f}",
                  marks: withMarks
                    ? [
                        categoryLine(1, {
                          position: "start",
                          label: "Intrinsic vs Market",
                          labelPlacement: "inline",
                          color: "#D97706",
                          lineStyle: "solid",
                        }),
                        nodeRoot.categoryLine(1, {
                          position: "end",
                          label: "Floor Cutoff",
                          labelPlacement: "inline",
                          color: "#7C3AED",
                          lineStyle: "dashed",
                        }),
                      ]
                    : [],
                }),
                { label: "ff-catline" },
              ),
            ),
          ),
        ],
      });

    using compiledA = compile(buildDoc(true));
    using compiledB = compile(buildDoc(true));
    expect(compiledA.diagnostics()).toEqual([]);
    expect(compiledA.summary().canEmitPdf).toBe(true);

    const pdfA = compiledA.emitPdf();
    const pdfB = compiledB.emitPdf();
    expect(pdfHeaderOf(pdfA)).toBe(PDF_HEADER);
    expect(Buffer.compare(Buffer.from(pdfA), Buffer.from(pdfB))).toBe(0);

    const debugA = compiledA.emitDebugPdf();
    const debugB = compiledB.emitDebugPdf();
    expect(pdfHeaderOf(debugA)).toBe(PDF_HEADER);
    expect(Buffer.compare(Buffer.from(debugA), Buffer.from(debugB))).toBe(0);

    const pptxA = compiledA.emitPptx();
    const pptxB = compiledB.emitPptx();
    expect(Buffer.compare(Buffer.from(pptxA), Buffer.from(pptxB))).toBe(0);

    using baseline = compile(buildDoc(false));
    expect(baseline.diagnostics()).toEqual([]);
    const baseZip = parseZip(baseline.emitPptx());
    const baseSlide1Cxns = extractPptxCxnSpecs(baseZip.readText("ppt/slides/slide1.xml"));
    const baseSlide2Cxns = extractPptxCxnSpecs(baseZip.readText("ppt/slides/slide2.xml"));

    const zip = parseZip(pptxA);
    const slide1Xml = zip.readText("ppt/slides/slide1.xml");
    const slide2Xml = zip.readText("ppt/slides/slide2.xml");
    const slide1VertCxns = extractPptxCxnSpecs(slide1Xml).filter((c) => c.cx === 0 && c.cy > 0);
    const slide2HorizCxns = extractPptxCxnSpecs(slide2Xml).filter((c) => c.cy === 0 && c.cx > 0);

    expect(slide1VertCxns.some((c) => c.color === "E11D48" && c.dash === "dash")).toBe(true);
    expect(slide1VertCxns.some((c) => c.color === "0D9488" && c.dash === "sysDot")).toBe(true);
    expect(baseSlide1Cxns.some((c) => c.color === "E11D48" || c.color === "0D9488")).toBe(false);
    expect(slide1Xml).toContain("Pricing Reset");
    expect(slide1Xml).toContain("Cutoff");

    expect(slide2HorizCxns.some((c) => c.color === "D97706" && c.dash === "solid")).toBe(true);
    expect(slide2HorizCxns.some((c) => c.color === "7C3AED" && c.dash === "dash")).toBe(true);
    expect(baseSlide2Cxns.some((c) => c.color === "D97706" || c.color === "7C3AED")).toBe(false);
    expect(slide2Xml).toContain("Intrinsic vs Market");
    expect(slide2Xml).toContain("Floor Cutoff");
    expect(slide2Xml).toContain("DCF");

    // Outer-end `position: "end"` connectors survive PPTX ClipRect on f32 rounding-up plot_box.
    // Match Rust's 8/8.5 regular typography so 300x318 crosses the 256pt exponent boundary with
    // f32 right/bottom strictly exceeding f64 x+w / y+h on both vertical and horizontal charts.
    const edgeLight = extendTheme(light, {
      chart: {
        compactThresholds: { narrowWidth: 260, shortHeight: 150 },
        typography: {
          regular: { tickSize: 8, axisLabelSize: 8.5, valueSize: 8, legendSize: 8 },
        },
      },
    });
    const buildEdgeDoc = (withMarks: boolean) =>
      document({
        defaultPageSize: { width: 300, height: 318 },
        themes: { light: edgeLight },
        defaultTheme: "light",
        pages: [
          page(
            { id: "edge-v", fill: "canvas" },
            chart(
              timelineBars({
                categories: ["Q1", "Q2", "Q3", "Q4"],
                values: [20, 45, 60, 85],
                valueFmt: "${:.1f}M",
                yLim: [0, 100],
                showValues: false,
                legendLoc: "none",
                ...(withMarks
                  ? {
                      marks: [
                        categoryLine(3, { position: "end", color: "#0D9488", lineStyle: "dotted" }),
                      ],
                    }
                  : {}),
              }),
            ),
          ),
          page(
            { id: "edge-h", fill: "canvas" },
            chart(
              horizontalBars({
                categories: ["Alpha", "Beta", "Gamma"],
                values: [20, 45, 35],
                axisLabel: "Revenue ($M)",
                showValues: false,
                legendLoc: "top",
                ...(withMarks
                  ? {
                      marks: [
                        categoryLine(2, {
                          position: "end",
                          label: "Bottom Edge",
                          labelPlacement: "legend",
                          color: "#7C3AED",
                          lineStyle: "dashed",
                        }),
                      ],
                    }
                  : {}),
              }),
            ),
          ),
        ],
      });
    using roundingUpCompiled = compile(buildEdgeDoc(true));
    expect(roundingUpCompiled.diagnostics()).toEqual([]);
    const edgeZip = parseZip(roundingUpCompiled.emitPptx());
    const edgeVert = extractPptxCxnSpecs(edgeZip.readText("ppt/slides/slide1.xml")).filter(
      (c) => c.cx === 0 && c.cy > 0,
    );
    const edgeHoriz = extractPptxCxnSpecs(edgeZip.readText("ppt/slides/slide2.xml")).filter(
      (c) => c.cy === 0 && c.cx > 1_000_000,
    );
    expect(edgeVert.some((c) => c.color === "0D9488" && c.dash === "sysDot")).toBe(true);
    expect(edgeHoriz.some((c) => c.color === "7C3AED" && c.dash === "dash")).toBe(true);

    using roundingUpBaseline = compile(buildEdgeDoc(false));
    expect(roundingUpBaseline.diagnostics()).toEqual([]);
    const edgeBaseZip = parseZip(roundingUpBaseline.emitPptx());
    const edgeBaseSlide1 = extractPptxCxnSpecs(edgeBaseZip.readText("ppt/slides/slide1.xml"));
    const edgeBaseSlide2 = extractPptxCxnSpecs(edgeBaseZip.readText("ppt/slides/slide2.xml"));
    expect(edgeBaseSlide1.some((c) => c.color === "0D9488")).toBe(false);
    expect(edgeBaseSlide2.some((c) => c.color === "7C3AED")).toBe(false);
  });

  it("enforces Pass 1 validation and CHART_TOO_SMALL / MISSING_GLYPH parity through WASM", () => {
    const light = makeLightTheme();

    // Out-of-range categoryIndex fails with INVALID_CHART.
    const oobDoc = document({
      defaultPageSize: { width: 480, height: 280 },
      themes: { light },
      defaultTheme: "light",
      pages: [
        page(
          {},
          chart(
            timelineBars({
              categories: ["Q1", "Q2"],
              values: [10, 20],
              marks: [categoryLine(2)],
            }),
          ),
        ),
      ],
    });
    expectF10Error(
      () => compile(oobDoc),
      "INVALID_CHART",
      "pages[0].root.spec.marks[0].categoryIndex",
    );

    // labelPlacement without label fails with INVALID_CHART.
    const badPlacementDoc = document({
      defaultPageSize: { width: 480, height: 280 },
      themes: { light },
      defaultTheme: "light",
      pages: [
        page(
          {},
          chart(
            horizontalBars({
              categories: ["A", "B"],
              values: [10, 20],
              marks: [categoryLine(0, { labelPlacement: "legend" })],
            }),
          ),
        ),
      ],
    });
    expectF10Error(
      () => compile(badPlacementDoc),
      "INVALID_CHART",
      "pages[0].root.spec.marks[0].labelPlacement",
    );

    // Raw JSON categoryLine on scatter fails deserialization with INVALID_JSON.
    const scatterWithCatLine = {
      defaultPageSize: { width: 480, height: 280 },
      themes: { light },
      defaultTheme: "light",
      pages: [
        {
          type: "page",
          root: {
            type: "chart",
            spec: {
              type: "scatter",
              series: [{ name: "S", points: [{ x: 1, y: 2 }] }],
              marks: [{ type: "categoryLine", categoryIndex: 0 }],
            },
          },
        },
      ],
    };
    expectF10Error(() => Reflect.apply(compile, undefined, [scatterWithCatLine]), "INVALID_JSON");

    // Legend-placed categoryLine with unmapped glyph emits both CHART_TOO_SMALL and MISSING_GLYPH.
    using tinyCompiled = compile(
      document({
        defaultPageSize: { width: 60, height: 40 },
        themes: { light },
        defaultTheme: "light",
        pages: [
          page(
            { id: "tiny-catline" },
            chart(
              timelineBars({
                categories: ["Q1", "Q2"],
                values: [10, 20],
                marks: [
                  categoryLine(1, {
                    position: "start",
                    label: "Cut \u6D4B",
                    labelPlacement: "legend",
                  }),
                ],
              }),
            ),
          ),
        ],
      }),
    );
    const tinyCodes = tinyCompiled.diagnostics().map((d) => d.code);
    expect(tinyCodes).toContain("CHART_TOO_SMALL");
    expect(tinyCodes).toContain("MISSING_GLYPH");
  });
});

describe("C11 Scenario 9: stackedArea TypeScript SDK, WASM E2E, PDF & PPTX emission", () => {
  it("compiles stackedArea charts (builder + raw spec + marks + secondary overlay) deterministically to Markdown, PDF, and PPTX via WASM", async () => {
    const nodeRoot = await import("../src/node/root.js");
    expect(nodeRoot.areaSeries).toBe(areaSeries);
    expect(nodeRoot.stackedArea).toBe(stackedArea);

    const light = makeLightTheme();
    const dark = makeDarkTheme(light);

    const doc = document({
      metadata: { title: "C11 StackedArea WASM E2E" },
      defaultPageSize: { width: 540, height: 320 },
      themes: { light, dark },
      defaultTheme: "light",
      pages: [
        page(
          { id: "light-stacked-area", fill: "canvas" },
          box(
            { padding: 14 },
            chart(
              stackedArea({
                categories: ["FY22", "FY23", "FY24", "FY25E", "FY26E"],
                series: [
                  false,
                  areaSeries("Core", [40, 44, 48, 52, 56], { color: "accent" }),
                  nodeRoot.areaSeries("Cloud", [12, 20, 30, 42, 56], { color: "#10b981" }),
                  null,
                  areaSeries("AI", [0, 0, 6, 14, 24], { color: "#f59e0b" }),
                ],
                forecastStart: 3,
                axisLabel: "ARR ($M)",
                valueFmt: "${:.0f}M",
                yLim: [0, 170],
                fillOpacity: 0.78,
                endLabels: "nameAndValue",
                marks: [
                  false,
                  valueBand(140, 160, {
                    label: "Target Zone",
                    labelPlacement: "legend",
                    color: "#10b981",
                  }),
                  referenceLine(125, { label: "Plan $125M", lineStyle: "dashed" }),
                  categoryLine(2, {
                    position: "center",
                    label: "AI Launch",
                    labelPlacement: "legend",
                    lineStyle: "dotted",
                  }),
                  growthArrow({
                    startIndex: 0,
                    startValue: 52,
                    endIndex: 4,
                    endValue: 136,
                    label: "+162%",
                  }),
                  callout({ categoryIndex: 3, value: 108, text: "Inflection" }),
                  lineOverlay({
                    values: [50, 62, 80, 102, 128],
                    axis: { type: "primary" },
                    label: "Prior Plan",
                    color: "ink",
                    lineStyle: "dashed",
                    marker: "none",
                  }),
                  undefined,
                ],
              }),
              { label: "arr-light" },
            ),
          ),
        ),
        page(
          { id: "dark-clipped-area", theme: "dark", fill: "canvas" },
          box(
            { padding: 14 },
            chart(
              {
                type: "stackedArea",
                categories: ["Q1", "Q2", "Q3", "Q4"],
                series: [
                  { name: "Enterprise", values: [35, 65, 45, 50], color: "accent" },
                  { name: "SMB", values: [20, 55, 25, 30], color: "#10b981" },
                ],
                axisLabel: "Bookings ($M)",
                valueFmt: "${:.0f}M",
                yLim: { min: 0, max: 90 },
                fillOpacity: 0.65,
                endLabels: "none",
                marks: [
                  lineOverlay({
                    values: [0.22, 0.28, 0.31, 0.36],
                    axis: {
                      type: "secondary",
                      axisLabel: "Margin (%)",
                      valueFmt: "{:.0%}",
                      yLim: [0, 0.5],
                    },
                    label: "Margin",
                    color: "#f59e0b",
                    showValues: true,
                  }),
                ],
              },
              { label: "arr-dark-clipped" },
            ),
          ),
        ),
      ],
    });

    using compiledA = compile(doc);
    using compiledB = compile(doc);
    expect(compiledA.diagnostics()).toEqual([]);
    expect(compiledA.summary().canEmitPdf).toBe(true);

    const md = compiledA.toMarkdown("layout");
    expect(md).toMatch(
      new RegExp(
        `\`chart\` \\(\`arr-light\`\\).*\\| stackedArea \\| ${PLOT_BOX_RE} \\| y: \\[0, 170\\] \\| legend: top \\(1r\\) \\| endLabels: 3 \\| minBand: ${PT_RE}pt$`,
        "m",
      ),
    );
    expect(md).toMatch(
      new RegExp(
        `\`chart\` \\(\`arr-dark-clipped\`\\).*\\| stackedArea \\| ${PLOT_BOX_RE} \\| y: \\[0, 90\\] \\| y2: \\[0, 0\\.5\\] \\| legend: top \\(1r\\) \\| minBand: ${PT_RE}pt \\| clipped$`,
        "m",
      ),
    );

    const pdfA = compiledA.emitPdf();
    const pdfB = compiledB.emitPdf();
    expect(pdfHeaderOf(pdfA)).toBe(PDF_HEADER);
    expect(Buffer.from(pdfA).equals(Buffer.from(pdfB))).toBe(true);

    const pptxA = compiledA.emitPptx();
    const pptxB = compiledB.emitPptx();
    expect(Buffer.from(pptxA).equals(Buffer.from(pptxB))).toBe(true);
    const zipEntries = parseZip(pptxA);
    const slide1Xml = zipEntries.readText("ppt/slides/slide1.xml");
    const slide2Xml = zipEntries.readText("ppt/slides/slide2.xml");
    expect(slide1Xml).toContain("<a:custGeom>");
    expect(slide1Xml).toContain("Core $56M");
    expect(slide1Xml).toContain("+162%");
    expect(slide2Xml).toContain("<a:custGeom>");
    expect(slide2Xml).toContain("Margin (%)");

    // Pass 1 error attribution via WASM.
    const wrapSpec = (chartSpec: Parameters<typeof chart>[0]) =>
      document({
        defaultPageSize: { width: 480, height: 280 },
        themes: { light },
        defaultTheme: "light",
        pages: [page({}, chart(chartSpec))],
      });

    expectF10Error(
      () =>
        compile(
          wrapSpec(
            stackedArea({
              categories: ["OnlyOne"],
              series: [areaSeries("Core", [10])],
            }),
          ),
        ),
      "INVALID_CHART",
      "pages[0].root.spec.categories",
    );
    expectF10Error(
      () =>
        compile(
          wrapSpec(
            stackedArea({
              categories: ["Q1", "Q2"],
              series: [areaSeries("Core", [10, -5])],
            }),
          ),
        ),
      "INVALID_CHART",
      "pages[0].root.spec.series[0].values[1]",
    );
    expectF10Error(
      () =>
        compile(
          wrapSpec(
            stackedArea({
              categories: ["Q1", "Q2"],
              series: [areaSeries("Core", [10, 20])],
              fillOpacity: 1.5,
            }),
          ),
        ),
      "INVALID_VALUE",
      "pages[0].root.spec.fillOpacity",
    );
    expectF10Error(
      () =>
        compile(
          wrapSpec(
            stackedArea({
              categories: ["Q1", "Q2"],
              series: [areaSeries("Core", [10, 20])],
              marks: [
                lineOverlay({
                  values: [0.2, 0.3],
                  axis: { type: "secondary", axisLabel: "Margin" },
                  label: "GM",
                }),
              ],
            }),
          ),
        ),
      "INVALID_CHART",
      "pages[0].root.spec.endLabels",
    );
  });
});

describe("Sankey Scenario 8: WASM/TS E2E, light & dark PDF/debug/PPTX determinism, and Pass 1/Pass 3 parity", () => {
  it("compiles light P&L and dark lossy funnel sankeys via TS builders with deterministic PDF, debug PDF, and PPTX cubicBezTo", () => {
    const light = makeLightTheme();
    const dark = makeDarkTheme(light);

    const doc = document({
      metadata: { title: "Sankey WASM E2E" },
      defaultPageSize: { width: 564, height: 264 },
      themes: { light, dark },
      defaultTheme: "light",
      pages: [
        page(
          { id: "pnl-light", fill: "canvas" },
          box(
            { padding: 12 },
            chart(
              sankey({
                stages: [
                  sankeyStage(
                    [
                      sankeyNode("cloud", "Cloud"),
                      false,
                      sankeyNode("ent", "Enterprise"),
                      null,
                      sankeyNode("smb", "SMB"),
                      undefined,
                      sankeyNode("svcs", "Services"),
                    ],
                    { label: "Segments" },
                  ),
                  sankeyStage([sankeyNode("rev", "Total Rev")], { label: "Revenue" }),
                  sankeyStage([sankeyNode("gp", "Gross Profit"), sankeyNode("cogs", "COGS")], {
                    label: "Gross",
                  }),
                  sankeyStage(
                    [
                      sankeyNode("opinc", "Operating Inc."),
                      sankeyNode("rd", "R&D"),
                      sankeyNode("sga", "SG&A"),
                    ],
                    { label: "Operating" },
                  ),
                  sankeyStage([sankeyNode("net", "Net Income"), sankeyNode("tax", "Tax")], {
                    label: "Bottom Line",
                  }),
                ],
                links: [
                  sankeyLink("cloud", "rev", 420),
                  sankeyLink("ent", "rev", 310),
                  sankeyLink("smb", "rev", 170),
                  sankeyLink("svcs", "rev", 100),
                  false,
                  sankeyLink("rev", "gp", 720),
                  sankeyLink("rev", "cogs", 280),
                  null,
                  sankeyLink("gp", "opinc", 300),
                  sankeyLink("gp", "rd", 240),
                  sankeyLink("gp", "sga", 180),
                  sankeyLink("opinc", "net", 240),
                  sankeyLink("opinc", "tax", 60),
                ],
                valueFmt: "${:.0f}M",
                nodeLabels: "nameValueAndPercent",
              }),
              { label: "pnl-sankey" },
            ),
          ),
        ),
        page(
          { id: "funnel-dark", theme: "dark", fill: "canvas" },
          box(
            { padding: 12 },
            chart(
              sankey({
                stages: [
                  sankeyStage([sankeyNode("v", "Visitors", { value: 1000, color: "accent" })], {
                    label: "Visit",
                  }),
                  sankeyStage([sankeyNode("s", "Signups")], { label: "Signup" }),
                  sankeyStage([sankeyNode("a", "Activated")], { label: "Active" }),
                  sankeyStage([sankeyNode("p", "Paid")], { label: "Paid" }),
                ],
                links: [
                  sankeyLink("v", "s", 400),
                  sankeyLink("v", "p", 20, { color: "#f59e0b" }),
                  sankeyLink("s", "a", 180),
                  sankeyLink("a", "p", 60),
                ],
                nodeLabels: "nameValueAndPercent",
                linkColorMode: "target",
                fillOpacity: 0.42,
              }),
              { label: "funnel-sankey" },
            ),
          ),
        ),
      ],
    });

    using compiledA = compile(doc);
    using compiledB = compile(doc);
    expect(compiledA.diagnostics()).toEqual([]);
    expect(compiledA.summary().canEmitPdf).toBe(true);

    const md = compiledA.toMarkdown("layout");
    expect(md).toMatch(
      new RegExp(
        `\`chart\` \\(\`pnl-sankey\`\\).*\\| sankey \\| ${PLOT_BOX_RE} \\| stages: 5 \\| nodes: 12 \\| links: 11 \\| colGap: ${PT_RE}pt \\| minNode: ${PT_RE}pt \\| minLabelGap: ${PT_RE}pt$`,
        "m",
      ),
    );
    expect(md).toMatch(
      new RegExp(
        `\`chart\` \\(\`funnel-sankey\`\\).*\\| sankey \\| ${PLOT_BOX_RE} \\| stages: 4 \\| nodes: 4 \\| links: 4 \\| colGap: ${PT_RE}pt \\| minNode: ${PT_RE}pt \\| minLabelGap: ${PT_RE}pt \\| skipOcclusions: 1$`,
        "m",
      ),
    );

    const pdfA = compiledA.emitPdf();
    const pdfB = compiledB.emitPdf();
    expect(pdfHeaderOf(pdfA)).toBe(PDF_HEADER);
    expect(Buffer.from(pdfA).equals(Buffer.from(pdfB))).toBe(true);

    const dbgA = compiledA.emitDebugPdf();
    const dbgB = compiledB.emitDebugPdf();
    expect(pdfHeaderOf(dbgA)).toBe(PDF_HEADER);
    expect(Buffer.from(dbgA).equals(Buffer.from(dbgB))).toBe(true);

    const pptxA = compiledA.emitPptx();
    const pptxB = compiledB.emitPptx();
    expect(Buffer.from(pptxA).equals(Buffer.from(pptxB))).toBe(true);
    const zipEntries = parseZip(pptxA);
    const slide1Xml = zipEntries.readText("ppt/slides/slide1.xml");
    const slide2Xml = zipEntries.readText("ppt/slides/slide2.xml");
    expect(slide1Xml).toContain("<p:grpSp>");
    expect(slide1Xml.match(/<a:cubicBezTo>/g)?.length).toBe(22);
    expect(slide1Xml).toContain("Gross Profit");
    expect(slide1Xml).toContain("$720M (72%)");
    expect(slide2Xml).toContain("<p:grpSp>");
    expect(slide2Xml.match(/<a:cubicBezTo>/g)?.length).toBe(8);
    expect(slide2Xml).toContain("1,000 (100%)");
    expect(slide2Xml).toContain("80 (8%)");
  });

  it("enforces Pass 1 strictness and Pass 3 diagnostics/emit-blocking for sankey via WASM", () => {
    const light = makeLightTheme();

    // Disallowed `marks` field rejected via Rust deny_unknown_fields (`INVALID_JSON`).
    const withMarks = {
      defaultPageSize: { width: 480, height: 240 },
      themes: { light },
      defaultTheme: "light",
      pages: [
        {
          type: "page",
          root: {
            type: "chart",
            spec: {
              type: "sankey",
              stages: [{ nodes: [{ id: "a", label: "A" }] }, { nodes: [{ id: "b", label: "B" }] }],
              links: [{ source: "a", target: "b", value: 10 }],
              marks: [],
            },
          },
        },
      ],
    };
    expectF10Error(() => Reflect.apply(compile, undefined, [withMarks]), "INVALID_JSON");

    const wrapSpec = (chartSpec: Parameters<typeof chart>[0], w = 480, h = 240) =>
      document({
        defaultPageSize: { width: w, height: h },
        themes: { light },
        defaultTheme: "light",
        pages: [page({}, chart(chartSpec))],
      });

    // Pass 1 validation failures with exact 0-based astPaths.
    expectF10Error(
      () =>
        compile(
          wrapSpec(
            sankey({
              stages: [sankeyStage([sankeyNode("a", "A")])],
              links: [sankeyLink("a", "b", 10)],
            }),
          ),
        ),
      "INVALID_CHART",
      "pages[0].root.spec.stages",
    );
    expectF10Error(
      () =>
        compile(
          wrapSpec(
            sankey({
              stages: [sankeyStage([sankeyNode("a", "A")]), sankeyStage([sankeyNode("b", "B")])],
              links: [sankeyLink("b", "a", 10)],
            }),
          ),
        ),
      "INVALID_CHART",
      "pages[0].root.spec.links[0]",
    );
    expectF10Error(
      () =>
        compile(
          wrapSpec(
            sankey({
              stages: [
                sankeyStage([sankeyNode("a", "A", { value: 5 })]),
                sankeyStage([sankeyNode("b", "B")]),
              ],
              links: [sankeyLink("a", "b", 10)],
            }),
          ),
        ),
      "INVALID_CHART",
      "pages[0].root.spec.stages[0].nodes[0].value",
    );
    expectF10Error(
      () =>
        compile(
          wrapSpec(
            sankey({
              stages: [sankeyStage([sankeyNode("a", "A")]), sankeyStage([sankeyNode("b", "B")])],
              links: [sankeyLink("a", "b", 10)],
              fillOpacity: 1.5,
            }),
          ),
        ),
      "INVALID_VALUE",
      "pages[0].root.spec.fillOpacity",
    );
    expectF10Error(
      () =>
        compile(
          wrapSpec(
            sankey({
              stages: [
                sankeyStage([sankeyNode("a", "A", { color: "missingToken" })]),
                sankeyStage([sankeyNode("b", "B")]),
              ],
              links: [sankeyLink("a", "b", 10)],
            }),
          ),
        ),
      "UNKNOWN_COLOR_TOKEN",
      "pages[0].root.spec.stages[0].nodes[0].color",
    );

    // Pass 3 CHART_TOO_SMALL + MISSING_GLYPH parity and EMIT_BLOCKED.
    using tinyCompiled = compile(
      wrapSpec(
        sankey({
          stages: [
            sankeyStage([sankeyNode("a", "Alpha \u{4E2D}")], { label: "In" }),
            sankeyStage([sankeyNode("b", "Beta")]),
          ],
          links: [sankeyLink("a", "b", 10)],
        }),
        90,
        70,
      ),
    );
    const tinyCodes = tinyCompiled.diagnostics().map((d) => d.code);
    expect(tinyCodes).toContain("CHART_TOO_SMALL");
    expect(tinyCodes).toContain("MISSING_GLYPH");
    expect(tinyCompiled.toMarkdown("layout")).not.toContain("| stages:");
    expectF10Error(() => tinyCompiled.emitPdf(), "EMIT_BLOCKED");
    expectF10Error(() => tinyCompiled.emitPptx(), "EMIT_BLOCKED");

    // Pass 3 CHART_LABEL_COLLISION blocks PDF and PPTX emission.
    const crowdedNodes = Array.from({ length: 8 }, (_, i) => sankeyNode(`n${i}`, `Node ${i}`));
    const crowdedLinks = Array.from({ length: 8 }, (_, i) => sankeyLink("root", `n${i}`, 10));
    using crowdedCompiled = compile(
      wrapSpec(
        sankey({
          stages: [sankeyStage([sankeyNode("root", "Root")]), sankeyStage(crowdedNodes)],
          links: crowdedLinks,
        }),
        420,
        100,
      ),
    );
    expect(crowdedCompiled.diagnostics().map((d) => d.code)).toContain("CHART_LABEL_COLLISION");
    expectF10Error(() => crowdedCompiled.emitPdf(), "EMIT_BLOCKED");
    expectF10Error(() => crowdedCompiled.emitPptx(), "EMIT_BLOCKED");
  });
});

describe("Treemap Scenario 10: TS SDK, Node root parity, WASM E2E Markdown/PDF/debug/PPTX determinism", () => {
  it("compiles light treemap and dark groupedTreemap via browser/Node root builders with deterministic Markdown, PDF, debug PDF, and PPTX", async () => {
    const nodeRoot = await import("../src/node/root.js");
    expect(nodeRoot.treemapItem).toBe(treemapItem);
    expect(nodeRoot.treemapGroup).toBe(treemapGroup);
    expect(nodeRoot.treemap).toBe(treemap);
    expect(nodeRoot.groupedTreemap).toBe(groupedTreemap);

    const light = makeLightTheme();
    const dark = makeDarkTheme(light);

    const doc = document({
      metadata: { title: "Treemap WASM E2E" },
      defaultPageSize: { width: 540, height: 300 },
      themes: { light, dark },
      defaultTheme: "light",
      pages: [
        page(
          { id: "flat-light", fill: "canvas" },
          box(
            { padding: 12 },
            chart(
              treemap({
                items: [
                  treemapItem("US Equity", 450, { color: "accent" }),
                  false,
                  nodeRoot.treemapItem("Intl Equity", 250),
                  null,
                  treemapItem("Bonds", 180),
                  undefined,
                  treemapItem("Cash", 120),
                ],
                valueFmt: "${:,.0f}M",
                tileLabels: "nameAndPercent",
                legendLoc: "bottom",
                legendNcol: 2,
              }),
              { label: "flat-treemap" },
            ),
          ),
        ),
        page(
          { id: "grouped-dark", theme: "dark", fill: "canvas" },
          box(
            { padding: 12 },
            chart(
              nodeRoot.groupedTreemap({
                groups: [
                  treemapGroup(
                    "Technology",
                    [
                      treemapItem("Cloud", 300),
                      false,
                      treemapItem("AI", 200, { color: "#f59e0b" }),
                    ],
                    { color: "accent" },
                  ),
                  null,
                  nodeRoot.treemapGroup(
                    "Finance",
                    [treemapItem("Payments", 300), treemapItem("Risk", 200)],
                    { color: "#34d399" },
                  ),
                ],
                valueFmt: "${:,.0f}M",
                tileLabels: "nameValueAndPercent",
                groupLabels: "nameAndPercent",
              }),
              { label: "grouped-treemap" },
            ),
          ),
        ),
        page(
          { id: "f64-scale", fill: "canvas" },
          box(
            { padding: 12 },
            chart(
              treemap({
                items: [treemapItem("Alpha", 6e50), treemapItem("Beta", 4e50)],
                tileLabels: "nameAndPercent",
              }),
              { label: "f64-treemap" },
            ),
          ),
        ),
      ],
    });

    using compiledA = compile(doc);
    using compiledB = compile(doc);
    expect(compiledA.diagnostics()).toEqual([]);
    expect(compiledA.summary().canEmitPdf).toBe(true);

    const md = compiledA.toMarkdown("layout");
    expect(md).toMatch(
      new RegExp(
        `\`chart\` \\(\`flat-treemap\`\\).*\\| treemap \\| ${PLOT_BOX_RE} \\| legend: bottom \\(2r\\) \\| tiles: 4 \\| tileLabels: 4\\/4 \\| minTile: ${PT_RE}pt$`,
        "m",
      ),
    );
    expect(md).toMatch(
      new RegExp(
        `\`chart\` \\(\`grouped-treemap\`\\).*\\| groupedTreemap \\| ${PLOT_BOX_RE} \\| groups: 2 \\| tiles: 4 \\| groupLabels: 2\\/2 \\| tileLabels: 4\\/4 \\| minTile: ${PT_RE}pt$`,
        "m",
      ),
    );
    expect(md).toMatch(
      new RegExp(
        `\`chart\` \\(\`f64-treemap\`\\).*\\| treemap \\| ${PLOT_BOX_RE} \\| tiles: 2 \\| tileLabels: 2\\/2 \\| minTile: ${PT_RE}pt$`,
        "m",
      ),
    );

    const pdfA = compiledA.emitPdf();
    const pdfB = compiledB.emitPdf();
    expect(pdfHeaderOf(pdfA)).toBe(PDF_HEADER);
    expect(Buffer.from(pdfA).equals(Buffer.from(pdfB))).toBe(true);

    const dbgA = compiledA.emitDebugPdf();
    const dbgB = compiledB.emitDebugPdf();
    expect(pdfHeaderOf(dbgA)).toBe(PDF_HEADER);
    expect(Buffer.from(dbgA).equals(Buffer.from(dbgB))).toBe(true);

    const pptxA = compiledA.emitPptx();
    const pptxB = compiledB.emitPptx();
    expect(Buffer.from(pptxA).equals(Buffer.from(pptxB))).toBe(true);
    const zipEntries = parseZip(pptxA);
    const slide1Xml = zipEntries.readText("ppt/slides/slide1.xml");
    const slide2Xml = zipEntries.readText("ppt/slides/slide2.xml");
    expect(slide1Xml).toContain("<p:grpSp>");
    expect(slide1Xml).toContain("US Equity");
    expect(slide1Xml).toContain("45%");
    expect(slide2Xml).toContain("<p:grpSp>");
    expect(slide2Xml).toContain("Technology 50%");
    expect(slide2Xml).toContain("$300M (30%)");
    expect(slide2Xml).toContain("Finance 50%");
  });

  it("wraps tall-narrow treemap tile names and splits composite nameValueAndPercent metrics via WASM", () => {
    const light = makeLightTheme();
    const doc = document({
      metadata: { title: "Treemap Wrapped Labels WASM E2E" },
      defaultPageSize: { width: 492, height: 226 },
      themes: { light },
      defaultTheme: "light",
      pages: [
        page(
          { id: "wrapped-full", fill: "canvas" },
          box(
            { padding: 12 },
            chart(
              treemap({
                items: [
                  treemapItem("Core Infrastructure", 174.5),
                  treemapItem("Freight Rail", 20.5),
                ],
                valueFmt: "${:.1f}B",
                percentFmt: "{:.1%}",
                tileLabels: "nameValueAndPercent",
              }),
              { label: "wrapped-freight" },
            ),
          ),
        ),
        page(
          { id: "wrapped-degrade", fill: "canvas" },
          box(
            { padding: 12 },
            box(
              { width: 464, height: 202 },
              chart(
                treemap({
                  items: [
                    treemapItem("Cloud Infrastructure", 185),
                    treemapItem("Enterprise Software", 142),
                    treemapItem("Digital Payments", 118),
                    treemapItem("Semiconductor Foundry", 96),
                    treemapItem("Global Investment Banking", 74),
                    treemapItem("Utility Grid Storage", 62),
                    treemapItem("Aerospace & Defense Systems", 54),
                    treemapItem("Managed Healthcare", 45),
                  ],
                  valueFmt: "${:.1f}B",
                  percentFmt: "{:.1%}",
                  tileLabels: "nameValueAndPercent",
                }),
                { label: "wrapped-portfolio" },
              ),
            ),
          ),
        ),
      ],
    });

    using compiledA = compile(doc);
    using compiledB = compile(doc);
    expect(compiledA.diagnostics()).toEqual([]);

    const md = compiledA.toMarkdown("layout");
    expect(md).toMatch(
      new RegExp(
        `\`chart\` \\(\`wrapped-freight\`\\).*\\| treemap \\| ${PLOT_BOX_RE} \\| tiles: 2 \\| tileLabels: 2\\/2 \\| minTile: ${PT_RE}pt$`,
        "m",
      ),
    );
    expect(md).toMatch(
      new RegExp(
        `\`chart\` \\(\`wrapped-portfolio\`\\).*\\| treemap \\| ${PLOT_BOX_RE} \\| tiles: 8 \\| tileLabels: 8\\/8 \\| minTile: ${PT_RE}pt$`,
        "m",
      ),
    );

    const pdfA = compiledA.emitPdf();
    const pdfB = compiledB.emitPdf();
    expect(pdfHeaderOf(pdfA)).toBe(PDF_HEADER);
    expect(Buffer.from(pdfA).equals(Buffer.from(pdfB))).toBe(true);

    const pptxA = compiledA.emitPptx();
    const pptxB = compiledB.emitPptx();
    expect(Buffer.from(pptxA).equals(Buffer.from(pptxB))).toBe(true);
    const slide1Xml = parseZip(pptxA).readText("ppt/slides/slide1.xml");
    expect(slide1Xml).toContain(">Freight<");
    expect(slide1Xml).toContain(">Rail<");
    expect(slide1Xml).not.toContain(">Freight Rail<");
    expect(slide1Xml).toContain(">$20.5B<");
    expect(slide1Xml).toContain(">(10.5%)<");
    expect(slide1Xml).not.toContain(">$20.5B (10.5%)<");
  });

  it("enforces Pass 1 strictness, deny_unknown_fields, and Pass 3 diagnostics/emit-blocking for treemap via WASM", () => {
    const light = makeLightTheme();

    // Unknown keys (`marks`, `groups` on `treemap`, `items` on `groupedTreemap`) pass through TS serializer and fail Rust deny_unknown_fields (`INVALID_JSON`).
    for (const badSpec of [
      { type: "treemap", items: [{ label: "A", value: 10 }], marks: [] },
      { type: "treemap", items: [{ label: "A", value: 10 }], groups: [] },
      {
        type: "groupedTreemap",
        groups: [{ label: "G", items: [{ label: "A", value: 10 }] }],
        items: [],
      },
    ]) {
      const rawDoc = {
        defaultPageSize: { width: 480, height: 240 },
        themes: { light },
        defaultTheme: "light",
        pages: [{ type: "page", root: { type: "chart", spec: badSpec } }],
      };
      expectF10Error(() => Reflect.apply(compile, undefined, [rawDoc]), "INVALID_JSON");
    }

    const wrapSpec = (chartSpec: Parameters<typeof chart>[0], w = 480, h = 240) =>
      document({
        defaultPageSize: { width: w, height: h },
        themes: { light },
        defaultTheme: "light",
        pages: [page({}, chart(chartSpec))],
      });

    expectF10Error(
      () => compile(wrapSpec(treemap({ items: [] }))),
      "INVALID_CHART",
      "pages[0].root.spec.items",
    );
    expectF10Error(
      () => compile(wrapSpec(groupedTreemap({ groups: [treemapGroup("G", [])] }))),
      "INVALID_CHART",
      "pages[0].root.spec.groups[0].items",
    );
    expectF10Error(
      () => compile(wrapSpec(treemap({ items: [treemapItem("Zero", 0)] }))),
      "INVALID_CHART",
      "pages[0].root.spec.items[0].value",
    );
    expectF10Error(
      () =>
        compile(
          wrapSpec(
            treemap({
              items: [treemapItem("A", 10)],
              tileLabels: "none",
              valueFmt: "not-a-fmt",
            }),
          ),
        ),
      "INVALID_CHART",
      "pages[0].root.spec.valueFmt",
    );
    expectF10Error(
      () =>
        compile(
          wrapSpec(
            treemap({
              items: [treemapItem("A", 10, { color: "missingToken" })],
            }),
          ),
        ),
      "UNKNOWN_COLOR_TOKEN",
      "pages[0].root.spec.items[0].color",
    );
    expectF10Error(
      () =>
        compile(
          wrapSpec(
            treemap({
              items: [treemapItem("A", 10)],
              legendNcol: 0,
            }),
          ),
        ),
      "INVALID_VALUE",
      "pages[0].root.spec.legendNcol",
    );

    // Pass 3 CHART_TOO_SMALL + MISSING_GLYPH parity and EMIT_BLOCKED.
    using tinyCompiled = compile(
      wrapSpec(
        treemap({
          items: [treemapItem("Core \u{4E2D}", 80), treemapItem("Rest", 20)],
        }),
        60,
        40,
      ),
    );
    const tinyCodes = tinyCompiled.diagnostics().map((d) => d.code);
    expect(tinyCodes).toContain("CHART_TOO_SMALL");
    expect(tinyCodes).toContain("MISSING_GLYPH");
    expect(tinyCompiled.toMarkdown("layout")).not.toContain("| tiles:");
    expectF10Error(() => tinyCompiled.emitPdf(), "EMIT_BLOCKED");
    expectF10Error(() => tinyCompiled.emitPptx(), "EMIT_BLOCKED");

    // Pass 3 CHART_LABEL_COLLISION on overflowing external legend blocks emission.
    using legendColCompiled = compile(
      wrapSpec(
        treemap({
          items: [
            treemapItem("AnExtraordinarilyLongLegendEntryExceedingNarrowViewportWidth", 60),
            treemapItem("Other", 40),
          ],
          legendLoc: "top",
        }),
        140,
        140,
      ),
    );
    expect(legendColCompiled.diagnostics().map((d) => d.code)).toContain("CHART_LABEL_COLLISION");
    expectF10Error(() => legendColCompiled.emitPdf(), "EMIT_BLOCKED");
    expectF10Error(() => legendColCompiled.emitPptx(), "EMIT_BLOCKED");
  });
});

function lineForLabel(md: string, label: string): string {
  const line = md.split("\n").find((entry) => entry.includes(`\`chart\` (\`${label}\`)`));
  if (line === undefined) {
    throw new Error(`missing chart line for ${label} in:\n${md}`);
  }
  return line;
}

describe("Chart layout telemetry & collision details (Scenarios 1-6)", () => {
  it("Scenario 1: emits plotBox (L T R B) margins and legend cues across families, CHART_TOO_SMALL, and UNBOUNDED_SIZE", () => {
    const light = makeLightTheme();
    const doc = document({
      metadata: { title: "Telemetry Scenario 1" },
      defaultPageSize: { width: 520, height: 320 },
      themes: { light },
      defaultTheme: "light",
      pages: [
        page(
          { id: "p-ext-2r", fill: "canvas" },
          box(
            { width: 320, height: 220 },
            chart(
              groupedBars({
                categories: ["Q1", "Q2"],
                series: [
                  barSeries("North America Core", [40, 45]),
                  barSeries("Europe & UK Grid", [30, 35]),
                  barSeries("Asia Pacific Storage", [25, 28]),
                  barSeries("Latin America Power", [18, 22]),
                ],
                legendLoc: "top",
                showValues: false,
              }),
              { label: "ext-2r" },
            ),
          ),
        ),
        page(
          { id: "p-corner-overlap", fill: "canvas" },
          box(
            { width: 360, height: 210 },
            chart(
              multiScenarioLines({
                categories: ["2024", "2025", "2026", "2027"],
                series: [
                  lineSeries("High-Growth Infrastructure Expansion Case", [96, 94, 92, 90]),
                  lineSeries("Central Utility Deployment Trajectory", [84, 82, 80, 78]),
                ],
                yLim: [0, 100],
                legendLoc: "upperLeft",
                endLabels: "none",
              }),
              { label: "corner-overlap" },
            ),
          ),
        ),
        page(
          { id: "p-corner-clean", fill: "canvas" },
          box(
            { width: 420, height: 220 },
            chart(
              multiScenarioLines({
                categories: ["2024", "2025", "2026", "2027"],
                series: [
                  lineSeries("Bull", [92, 94, 96, 98]),
                  lineSeries("Base", [78, 80, 82, 84]),
                ],
                yLim: [0, 100],
                legendLoc: "lowerRight",
                endLabels: "none",
              }),
              { label: "corner-clean" },
            ),
          ),
        ),
        page(
          { id: "p-xy-polar-tree", fill: "canvas" },
          stack({ gap: 8 }, [
            box(
              { width: 460, height: 95 },
              chart(
                scatter({
                  series: [
                    scatterSeries("Peers", [
                      { x: 10, y: 20 },
                      { x: 25, y: 40 },
                    ]),
                    scatterSeries("Focus", [{ x: 18, y: 32 }]),
                  ],
                  legendLoc: "top",
                }),
                { label: "xy-top" },
              ),
            ),
            row({ gap: 8 }, [
              box(
                { width: 226, height: 150 },
                chart(
                  pie({
                    slices: [pieSlice("Core", 60), pieSlice("Cloud", 25), pieSlice("Services", 15)],
                    sliceLabels: "percent",
                    legendLoc: "right",
                  }),
                  { label: "polar-right" },
                ),
              ),
              box(
                { width: 226, height: 150 },
                chart(
                  treemap({
                    items: [treemapItem("Alpha", 60), treemapItem("Beta", 40)],
                    legendLoc: "bottom",
                  }),
                  { label: "tree-bottom" },
                ),
              ),
            ]),
          ]),
        ),
        page(
          { id: "p-too-small", fill: "canvas" },
          box(
            { width: 55, height: 40 },
            chart(
              groupedBars({
                categories: ["A", "B"],
                series: [barSeries("Core", [10, 20]), barSeries("Cloud", [12, 18])],
                legendLoc: "top",
              }),
              { label: "too-small" },
            ),
          ),
        ),
        page(
          { id: "p-unbounded-1d", fill: "canvas" },
          stack({}, [
            chart(
              timelineBars({
                categories: ["A", "B"],
                values: [10, 20],
              }),
              { label: "unbounded-1d" },
            ),
          ]),
        ),
        page(
          { id: "p-unbounded-2d", fill: "canvas" },
          stack({}, [
            row({}, [
              chart(
                timelineBars({
                  categories: ["A", "B"],
                  values: [10, 20],
                }),
                { label: "unbounded-2d" },
              ),
            ]),
          ]),
        ),
      ],
    });

    using compiled = compile(doc);
    const md = compiled.toMarkdown("layout");

    // External multi-row legend + exact viewport-minus-plotBox margin accounting.
    const extLine = lineForLabel(md, "ext-2r");
    const extMatch = extLine.match(
      /\[0,0 (\d+(?:\.\d+)?)x(\d+(?:\.\d+)?)pt\] \| groupedBars \| plotBox: (\d+(?:\.\d+)?)x(\d+(?:\.\d+)?)pt \(L(\d+(?:\.\d+)?) T(\d+(?:\.\d+)?) R(\d+(?:\.\d+)?) B(\d+(?:\.\d+)?)\) \| y: \[[^\]]+\] \| legend: top \((\d+)r\)$/,
    );
    expect(extMatch, extLine).not.toBeNull();
    const nodeW = Number(extMatch?.[1]);
    const nodeH = Number(extMatch?.[2]);
    const plotW = Number(extMatch?.[3]);
    const plotH = Number(extMatch?.[4]);
    const left = Number(extMatch?.[5]);
    const top = Number(extMatch?.[6]);
    const right = Number(extMatch?.[7]);
    const bottom = Number(extMatch?.[8]);
    expect(Math.abs(plotW + left + right - nodeW)).toBeLessThanOrEqual(0.2);
    expect(Math.abs(plotH + top + bottom - nodeH)).toBeLessThanOrEqual(0.2);
    expect(Number(extMatch?.[9])).toBeGreaterThanOrEqual(2);

    // Overlapping vs clean corner legends.
    expect(lineForLabel(md, "corner-overlap")).toMatch(
      new RegExp(
        `\\| multiScenarioLines \\| ${PLOT_BOX_RE} \\| y: \\[0, 100\\] \\| legend: upperLeft \\(overlaps series\\)$`,
      ),
    );
    const cleanCornerLine = lineForLabel(md, "corner-clean");
    expect(cleanCornerLine).toMatch(
      new RegExp(
        `\\| multiScenarioLines \\| ${PLOT_BOX_RE} \\| y: \\[0, 100\\] \\| legend: lowerRight$`,
      ),
    );
    expect(cleanCornerLine).not.toContain("overlaps series");

    // XY, polar, and treemap legends.
    expect(lineForLabel(md, "xy-top")).toMatch(
      new RegExp(
        `\\| scatter \\| ${PLOT_BOX_RE} \\| x: \\[[^\\]]+\\] \\| y: \\[[^\\]]+\\] \\| legend: top \\(1r\\)`,
      ),
    );
    expect(lineForLabel(md, "polar-right")).toMatch(
      new RegExp(`\\| pie \\| ${PLOT_BOX_RE} \\| legend: right \\(3r\\) \\| r: ${PT_RE}pt`),
    );
    expect(lineForLabel(md, "tree-bottom")).toMatch(
      new RegExp(`\\| treemap \\| ${PLOT_BOX_RE} \\| legend: bottom \\(1r\\) \\| tiles: 2`),
    );

    // CHART_TOO_SMALL preserves (L T R B) margins and omits legend.
    const smallLine = lineForLabel(md, "too-small");
    expect(smallLine).toMatch(
      new RegExp(`\\| groupedBars \\| ${PLOT_BOX_RE}.*\\| !CHART_TOO_SMALL$`),
    );
    expect(smallLine).not.toContain("| legend:");

    // 1-axis and 2-axis UNBOUNDED_SIZE emit plotBox: 0x0pt with no margins or legend.
    for (const label of ["unbounded-1d", "unbounded-2d"]) {
      const line = lineForLabel(md, label);
      expect(line).toMatch(/\| timelineBars \| plotBox: 0x0pt \| !UNBOUNDED_SIZE$/);
      expect(line).not.toContain("(L");
      expect(line).not.toContain("| legend:");
    }
  });

  it("Scenario 2: emits stackedArea minBand and stackedArea/multiScenarioLines endLabels displacement cues", () => {
    const light = makeLightTheme();
    const doc = document({
      metadata: { title: "Telemetry Scenario 2" },
      defaultPageSize: { width: 520, height: 280 },
      themes: { light },
      defaultTheme: "light",
      pages: [
        page(
          { id: "p-stacked-thin", fill: "canvas" },
          box(
            { width: 440, height: 220 },
            chart(
              stackedArea({
                categories: ["2023", "2024", "2025", "2026"],
                series: [
                  areaSeries("Core", [90, 95, 100, 105]),
                  areaSeries("Cloud", [90, 95, 100, 105]),
                  areaSeries("Marketplace", [1, 1.5, 2, 2]),
                  areaSeries("Services", [1, 1.5, 2, 2]),
                ],
                legendLoc: "top",
                endLabels: "nameAndValue",
              }),
              { label: "area-thin" },
            ),
          ),
        ),
        page(
          { id: "p-msl-clean", fill: "canvas" },
          box(
            { width: 440, height: 220 },
            chart(
              multiScenarioLines({
                categories: ["2023", "2024", "2025", "2026"],
                series: [
                  lineSeries("Bull", [120, 140, 165, 190]),
                  lineSeries("Base", [100, 110, 120, 130]),
                  lineSeries("Bear", [80, 75, 70, 65]),
                ],
                yLim: [40, 210],
                legendLoc: "none",
                endLabels: "nameAndValue",
              }),
              { label: "msl-clean" },
            ),
          ),
        ),
        page(
          { id: "p-msl-shifted", fill: "canvas" },
          box(
            { width: 440, height: 220 },
            chart(
              multiScenarioLines({
                categories: ["2023", "2024", "2025", "2026"],
                series: [
                  lineSeries("Bull", [100, 115, 130, 152]),
                  lineSeries("Base", [100, 112, 128, 150]),
                  lineSeries("Bear", [100, 110, 126, 148]),
                ],
                yLim: [80, 180],
                legendLoc: "none",
                endLabels: "nameAndValue",
              }),
              { label: "msl-shifted" },
            ),
          ),
        ),
        page(
          { id: "p-msl-none", fill: "canvas" },
          box(
            { width: 440, height: 220 },
            chart(
              multiScenarioLines({
                categories: ["2023", "2024", "2025", "2026"],
                series: [
                  lineSeries("Bull", [100, 115, 130, 152]),
                  lineSeries("Base", [100, 110, 120, 130]),
                ],
                legendLoc: "top",
                endLabels: "none",
              }),
              { label: "msl-none" },
            ),
          ),
        ),
      ],
    });

    using compiled = compile(doc);
    expect(compiled.diagnostics()).toEqual([]);
    const md = compiled.toMarkdown("layout");

    const areaLine = lineForLabel(md, "area-thin");
    const areaMatch = areaLine.match(
      new RegExp(
        `\\| stackedArea \\| ${PLOT_BOX_RE} \\| y: \\[[^\\]]+\\] \\| legend: top \\(1r\\) \\| endLabels: 4 \\((\\d+) displaced, max (${PT_RE})pt\\) \\| minBand: (${PT_RE})pt$`,
      ),
    );
    expect(areaMatch, areaLine).not.toBeNull();
    expect(Number(areaMatch?.[1])).toBeGreaterThanOrEqual(1);
    expect(Number(areaMatch?.[2])).toBeGreaterThan(1);
    expect(Number(areaMatch?.[3])).toBeLessThan(3);

    const cleanLine = lineForLabel(md, "msl-clean");
    expect(cleanLine).toMatch(
      new RegExp(
        `\\| multiScenarioLines \\| ${PLOT_BOX_RE} \\| y: \\[40, 210\\] \\| endLabels: 3$`,
      ),
    );
    expect(cleanLine).not.toContain("displaced");

    const shiftedLine = lineForLabel(md, "msl-shifted");
    expect(shiftedLine).toMatch(
      new RegExp(
        `\\| multiScenarioLines \\| ${PLOT_BOX_RE} \\| y: \\[80, 180\\] \\| endLabels: 3 \\(\\d+ displaced, max ${PT_RE}pt\\)$`,
      ),
    );

    const noneLine = lineForLabel(md, "msl-none");
    expect(noneLine).not.toContain("| endLabels:");
    expect(noneLine).toContain("| legend: top (1r)");
  });

  it("Scenario 3: emits sankey colGap, minNode, minLabelGap, displaced, and skipOcclusions with exact omission rules", () => {
    const light = makeLightTheme();
    const doc = document({
      metadata: { title: "Telemetry Scenario 3" },
      defaultPageSize: { width: 560, height: 280 },
      themes: { light },
      defaultTheme: "light",
      pages: [
        page(
          { id: "p-sankey-full", fill: "canvas" },
          box(
            { width: 520, height: 220 },
            chart(
              sankey({
                stages: [
                  sankeyStage([sankeyNode("rev", "Revenue")], { label: "Input" }),
                  sankeyStage(
                    [
                      sankeyNode("cogs", "COGS"),
                      sankeyNode("sga", "SG&A"),
                      sankeyNode("rnd", "R&D"),
                      sankeyNode("other", "Other Opex"),
                    ],
                    { label: "Mid" },
                  ),
                  sankeyStage([sankeyNode("cost", "Total Cost"), sankeyNode("net", "Net Profit")], {
                    label: "Output",
                  }),
                ],
                links: [
                  sankeyLink("rev", "cogs", 40),
                  sankeyLink("rev", "sga", 4),
                  sankeyLink("rev", "rnd", 3),
                  sankeyLink("rev", "other", 3),
                  sankeyLink("rev", "net", 50),
                  sankeyLink("cogs", "cost", 40),
                  sankeyLink("sga", "cost", 4),
                  sankeyLink("rnd", "cost", 3),
                  sankeyLink("other", "cost", 3),
                ],
              }),
              { label: "sankey-full" },
            ),
          ),
        ),
        page(
          { id: "p-sankey-2stage", fill: "canvas" },
          box(
            { width: 480, height: 200 },
            chart(
              sankey({
                stages: [
                  sankeyStage([sankeyNode("a", "Source A")], { label: "Source" }),
                  sankeyStage([sankeyNode("b", "Dest B"), sankeyNode("c", "Dest C")], {
                    label: "Dest",
                  }),
                ],
                links: [sankeyLink("a", "b", 60), sankeyLink("a", "c", 40)],
              }),
              { label: "sankey-2stage" },
            ),
          ),
        ),
        page(
          { id: "p-sankey-nolabels", fill: "canvas" },
          box(
            { width: 480, height: 200 },
            chart(
              sankey({
                stages: [
                  sankeyStage([sankeyNode("a", "A")], { label: "S0" }),
                  sankeyStage([sankeyNode("b", "B")], { label: "S1" }),
                  sankeyStage([sankeyNode("c", "C")], { label: "S2" }),
                ],
                links: [sankeyLink("a", "b", 100), sankeyLink("b", "c", 100)],
                nodeLabels: "none",
              }),
              { label: "sankey-nolabels" },
            ),
          ),
        ),
      ],
    });

    using compiled = compile(doc);
    expect(compiled.diagnostics()).toEqual([]);
    const md = compiled.toMarkdown("layout");

    const fullLine = lineForLabel(md, "sankey-full");
    expect(fullLine).toMatch(
      new RegExp(
        `\\| sankey \\| ${PLOT_BOX_RE} \\| stages: 3 \\| nodes: 7 \\| links: 9 \\| colGap: ${PT_RE}pt \\| minNode: ${PT_RE}pt \\| minLabelGap: ${PT_RE}pt \\| displaced: \\d+\\/7 \\(max ${PT_RE}pt\\) \\| skipOcclusions: \\d+$`,
      ),
    );

    const twoStageLine = lineForLabel(md, "sankey-2stage");
    expect(twoStageLine).toMatch(
      new RegExp(
        `\\| sankey \\| ${PLOT_BOX_RE} \\| stages: 2 \\| nodes: 3 \\| links: 2 \\| colGap: ${PT_RE}pt \\| minNode: ${PT_RE}pt$`,
      ),
    );
    expect(twoStageLine).not.toContain("minLabelGap:");
    expect(twoStageLine).not.toContain("displaced:");
    expect(twoStageLine).not.toContain("skipOcclusions:");

    const noLabelsLine = lineForLabel(md, "sankey-nolabels");
    expect(noLabelsLine).toMatch(
      new RegExp(
        `\\| sankey \\| ${PLOT_BOX_RE} \\| stages: 3 \\| nodes: 3 \\| links: 2 \\| colGap: ${PT_RE}pt \\| minNode: ${PT_RE}pt$`,
      ),
    );
    expect(noLabelsLine).not.toContain("minLabelGap:");
    expect(noLabelsLine).not.toContain("displaced:");
  });

  it("Scenario 4: emits treemap degradation, share-sorted capped omitted labels, and vanished tile counts", () => {
    const light = makeLightTheme();
    const doc = document({
      metadata: { title: "Telemetry Scenario 4" },
      defaultPageSize: { width: 540, height: 300 },
      themes: { light },
      defaultTheme: "light",
      pages: [
        page(
          { id: "p-tree-degrade", fill: "canvas" },
          box(
            { width: 290, height: 155 },
            chart(
              treemap({
                items: [
                  treemapItem("Core Grid", 45),
                  treemapItem("Storage", 25),
                  treemapItem("Software", 12),
                  treemapItem("O&M", 8),
                  treemapItem("Parts", 5.5),
                  treemapItem("Edge", 4.5),
                ],
                valueFmt: "${:,.1f}M",
                tileLabels: "nameValueAndPercent",
              }),
              { label: "tree-degrade" },
            ),
          ),
        ),
        page(
          { id: "p-tree-omitted", fill: "canvas" },
          box(
            { width: 280, height: 170 },
            chart(
              groupedTreemap({
                groups: [
                  treemapGroup("Core Infrastructure", [
                    treemapItem("Utility Storage", 500),
                    treemapItem("Power Electronics", 300),
                    treemapItem("Freight Rail", 22),
                    treemapItem("Battery Metals", 12),
                    treemapItem("Spare Modules", 8),
                    treemapItem("Site Permits", 5),
                    treemapItem("Insurance", 3),
                  ]),
                  treemapGroup("Software", [treemapItem("GridOS", 150)]),
                ],
                tileLabels: "nameAndPercent",
              }),
              { label: "tree-omitted" },
            ),
          ),
        ),
        page(
          { id: "p-tree-vanished", fill: "canvas" },
          box(
            { width: 300, height: 180 },
            chart(
              treemap({
                items: [treemapItem("Dominant", 1e8), treemapItem("Tiny", 1)],
                tileLabels: "nameAndPercent",
              }),
              { label: "tree-vanished" },
            ),
          ),
        ),
      ],
    });

    using compiled = compile(doc);
    expect(compiled.diagnostics()).toEqual([]);
    const md = compiled.toMarkdown("layout");

    const degradeLine = lineForLabel(md, "tree-degrade");
    const degradeMatch = degradeLine.match(
      new RegExp(
        `\\| treemap \\| ${PLOT_BOX_RE} \\| tiles: 6 \\| tileLabels: 6\\/6 \\((\\d+) full, (\\d+) name-only\\) \\| minTile: ${PT_RE}pt$`,
      ),
    );
    expect(degradeMatch, degradeLine).not.toBeNull();
    expect(Number(degradeMatch?.[1])).toBeGreaterThan(0);
    expect(Number(degradeMatch?.[2])).toBeGreaterThan(0);
    expect(Number(degradeMatch?.[1]) + Number(degradeMatch?.[2])).toBe(6);

    const omittedLine = lineForLabel(md, "tree-omitted");
    const omittedMatch = omittedLine.match(
      /omitted: "([^"]+)" (\d+\.\d%|<0\.1%), "([^"]+)" (\d+\.\d%|<0\.1%), "([^"]+)" (\d+\.\d%|<0\.1%), \+(\d+) more\)/,
    );
    expect(omittedMatch, omittedLine).not.toBeNull();
    // Larger narrow tile ("GridOS", 15.0%) sorts ahead of smaller tiles regardless of input order.
    expect(omittedMatch?.[1]).toBe("GridOS");
    expect(omittedMatch?.[2]).toBe("15.0%");
    expect(omittedMatch?.[3]).toBe("Freight Rail");
    expect(omittedMatch?.[4]).toBe("2.2%");
    expect(omittedMatch?.[5]).toBe("Battery Metals");
    expect(omittedMatch?.[6]).toBe("1.2%");
    expect(Number(omittedMatch?.[7])).toBeGreaterThanOrEqual(1);
    expect(omittedLine).toMatch(new RegExp(`\\| minTile: ${PT_RE}pt`));

    const vanishedLine = lineForLabel(md, "tree-vanished");
    expect(vanishedLine).toMatch(
      new RegExp(
        `\\| treemap \\| ${PLOT_BOX_RE} \\| tiles: 1\\/2 drawn \\| tileLabels: 1\\/2 \\(omitted: "Tiny" <0\\.1%\\) \\| minTile: ${PT_RE}pt$`,
      ),
    );
  });

  it("Scenarios 5 & 6: emits deterministic capped collision culprits across chart families and matches CLI layout/JSON verbatim", () => {
    const light = makeLightTheme();
    const longLegend = 'Alpha"Beta\\GammaDeltaEpsilonZetaEtaTheta';
    const doc = document({
      metadata: { title: "Telemetry Scenarios 5 & 6" },
      defaultPageSize: { width: 520, height: 280 },
      themes: { light },
      defaultTheme: "light",
      pages: [
        page(
          { id: "p-sankey-col", fill: "canvas" },
          box(
            { width: 250, height: 150 },
            chart(
              sankey({
                stages: [
                  sankeyStage(
                    [sankeyNode("a1", "Alpha Revenue"), sankeyNode("a2", "Beta Revenue")],
                    { label: "Stage One" },
                  ),
                  sankeyStage(
                    [
                      sankeyNode("b1", "Node One"),
                      sankeyNode("b2", "Node Two"),
                      sankeyNode("b3", "Node Three"),
                      sankeyNode("b4", "Node Four"),
                      sankeyNode("b5", "Node Five"),
                      sankeyNode("b6", "Node Six"),
                      sankeyNode("b7", "Node Seven"),
                      sankeyNode("b8", "Node Eight"),
                    ],
                    { label: "Stage Two" },
                  ),
                  sankeyStage([sankeyNode("c1", "Total Out")], { label: "Stage Three" }),
                ],
                links: [
                  sankeyLink("a1", "b1", 10),
                  sankeyLink("a1", "b2", 10),
                  sankeyLink("a1", "b3", 10),
                  sankeyLink("a1", "b4", 10),
                  sankeyLink("a2", "b5", 10),
                  sankeyLink("a2", "b6", 10),
                  sankeyLink("a2", "b7", 10),
                  sankeyLink("a2", "b8", 10),
                  sankeyLink("b1", "c1", 10),
                  sankeyLink("b2", "c1", 10),
                  sankeyLink("b3", "c1", 10),
                  sankeyLink("b4", "c1", 10),
                  sankeyLink("b5", "c1", 10),
                  sankeyLink("b6", "c1", 10),
                  sankeyLink("b7", "c1", 10),
                  sankeyLink("b8", "c1", 10),
                ],
              }),
              { label: "sankey-col" },
            ),
          ),
        ),
        page(
          { id: "p-callout-col", fill: "canvas" },
          box(
            { width: 170, height: 110 },
            chart(
              timelineBars({
                categories: ["Q1", "Q2", "Q3", "Q4"],
                values: [95, 96, 97, 98],
                yLim: [0, 100],
                marks: [
                  callout({
                    categoryIndex: 1,
                    value: 96,
                    text: "Peak Quarter Note",
                  }),
                ],
              }),
              { label: "callout-col" },
            ),
          ),
        ),
        page(
          { id: "p-endlabels-col", fill: "canvas" },
          box(
            { width: 320, height: 105 },
            chart(
              multiScenarioLines({
                categories: ["2024", "2025", "2026"],
                series: Array.from({ length: 14 }, (_, idx) =>
                  lineSeries(`Scenario ${idx + 1}`, [10 + idx, 15 + idx, 20 + idx]),
                ),
                legendLoc: "none",
                endLabels: "name",
              }),
              { label: "endlabels-col" },
            ),
          ),
        ),
        page(
          { id: "p-legend-col", fill: "canvas" },
          box(
            { width: 140, height: 140 },
            chart(
              treemap({
                items: [treemapItem(longLegend, 65), treemapItem("Rest", 35)],
                legendLoc: "top",
              }),
              { label: "legend-col" },
            ),
          ),
        ),
        page(
          { id: "p-polar-col", fill: "canvas" },
          box(
            { width: 360, height: 220 },
            chart(
              pie({
                slices: [pieSlice("Dominant", 99), pieSlice("Tiny", 1)],
                sliceLabels: "nameAndPercent",
                labelPlacement: "inside",
                legendLoc: "none",
              }),
              { label: "polar-col" },
            ),
          ),
        ),
      ],
    });

    using compiledA = compile(doc);
    using compiledB = compile(doc);
    const mdA = compiledA.toMarkdown("layout");
    const mdB = compiledB.toMarkdown("layout");
    expect(mdA).toBe(mdB);

    const diagsA = compiledA.diagnostics();
    const diagsB = compiledB.diagnostics();
    expect(diagsA).toEqual(diagsB);

    const diagForPage = (pageId: string): string => {
      const hit = diagsA.find((d) => d.pageId === pageId && d.code === "CHART_LABEL_COLLISION");
      if (hit === undefined) {
        throw new Error(
          `expected CHART_LABEL_COLLISION on ${pageId}, got ${JSON.stringify(diagsA)}`,
        );
      }
      return hit.message;
    };

    const sankeyMsg = diagForPage("p-sankey-col");
    expect(sankeyMsg).toMatch(/^sankey chart labels collide \(/);
    expect(sankeyMsg).toContain("(stage 1)");
    expect(sankeyMsg).toMatch(/, \+\d+ more\]/);

    const calloutMsg = diagForPage("p-callout-col");
    expect(calloutMsg).toMatch(/^chart value labels overlap \(/);
    expect(calloutMsg).toContain('1 callout with residual overlap ["Peak Quarter Note" -> series]');
    expect(calloutMsg).toContain(
      '1 callout with leader or anchor overlapping labels ["Peak Quarter Note"]',
    );

    const endMsg = diagForPage("p-endlabels-col");
    expect(endMsg).toMatch(/^chart labels overlap \(/);
    expect(endMsg).toMatch(/overlapping label pairs \["Scenario \d+" vs "Scenario \d+"/);
    expect(endMsg).toMatch(/, \+\d+ more\]/);

    const legendMsg = diagForPage("p-legend-col");
    expect(legendMsg).toMatch(/^treemap chart labels collide \(/);
    expect(legendMsg).toContain(
      'legend entry outside chart bounds ["Alpha\\"Beta\\\\GammaDeltaEps..."]',
    );

    const polarMsg = diagForPage("p-polar-col");
    expect(polarMsg).toBe(
      'polar chart labels collide (1 inside slice label overflowing wedge ["Tiny 1%"])',
    );

    // Scenario 6: WASM <-> CLI parity for layout Markdown and diagnostic messages.
    const jsonPath = join(tempDir, "telemetry-collision-parity.json");
    writeFileSync(jsonPath, JSON.stringify(doc), "utf8");

    const cliLayout = spawnSync(
      process.execPath,
      [DIST_BIN_PATH, "check", jsonPath, "-f", "layout"],
      { cwd: REPO_ROOT, encoding: "utf8" },
    );
    expect(cliLayout.status).toBe(1);
    expect(cliLayout.stdout).toBe(mdA);

    const cliJson = spawnSync(process.execPath, [DIST_BIN_PATH, "check", jsonPath, "-f", "json"], {
      cwd: REPO_ROOT,
      encoding: "utf8",
    });
    expect(cliJson.status).toBe(1);
    const parsed: unknown = JSON.parse(cliJson.stdout);
    expect(parsed).toMatchObject({
      diagnostics: diagsA.map((d) => ({
        code: d.code,
        pageId: d.pageId,
        message: d.message,
      })),
    });
  });
});

function lineForChart(md: string, label: string): string {
  const needle = `\`chart\` (\`${label}\`)`;
  const hit = md.split("\n").find((line) => line.includes(needle));
  if (hit === undefined) {
    throw new Error(`missing chart line for \`${label}\` in:\n${md}`);
  }
  return hit;
}

function makeConstantAreaSeries(shares: readonly number[]) {
  return shares.map((s, idx) => areaSeries(`S${idx}`, [s, s]));
}

function makeConstantBarSeries(shares: readonly number[]) {
  return shares.map((s, idx) => barSeries(`S${idx}`, [s, s]));
}

describe("Stacked area percent mode, float round-trip precision, and vertical categoryTickStep (Scenarios 1-6)", () => {
  const MONTHS_18 = [
    "Jan'25",
    "Feb'25",
    "Mar'25",
    "Apr'25",
    "May'25",
    "Jun'25",
    "Jul'25",
    "Aug'25",
    "Sep'25",
    "Oct'25",
    "Nov'25",
    "Dec'25",
    "Jan'26",
    "Feb'26",
    "Mar'26",
    "Apr'26",
    "May'26",
    "Jun'26",
  ] as const;

  it("Scenario 1: preserves exact [0, 1] domains without false clipping across JS->JSON->WASM float round-trip and compensated stacking", () => {
    const shares101 = [41, 23, 17, 13, 4, 3].map((v) => v / 101);
    const shares13 = [5, 2, 2, 1, 0, 3].map((v) => v / 13);
    const sharesDec = [0.33, 0.56, 0.11];

    const doc = document({
      defaultPageSize: { width: 480, height: 260 },
      themes: { light: makeLightTheme() },
      defaultTheme: "light",
      pages: [
        page(
          { id: "sa-101-auto", fill: "canvas" },
          chart(
            stackedArea({
              categories: ["Q1", "Q2"],
              series: makeConstantAreaSeries(shares101),
              valueFmt: "{:.0%}",
              legendLoc: "none",
            }),
            { label: "sa-101-auto" },
          ),
        ),
        page(
          { id: "sa-101-lim", fill: "canvas" },
          chart(
            stackedArea({
              categories: ["Q1", "Q2"],
              series: makeConstantAreaSeries(shares101),
              valueFmt: "{:.0%}",
              yLim: [0, 1],
              legendLoc: "none",
            }),
            { label: "sa-101-lim" },
          ),
        ),
        page(
          { id: "sa-13-lim", fill: "canvas" },
          chart(
            stackedArea({
              categories: ["Q1", "Q2"],
              series: makeConstantAreaSeries(shares13),
              valueFmt: "{:.0%}",
              yLim: [0, 1],
              legendLoc: "none",
            }),
            { label: "sa-13-lim" },
          ),
        ),
        page(
          { id: "sa-dec-lim", fill: "canvas" },
          chart(
            stackedArea({
              categories: ["Q1", "Q2"],
              series: makeConstantAreaSeries(sharesDec),
              valueFmt: "{:.0%}",
              yLim: [0, 1],
              legendLoc: "none",
            }),
            { label: "sa-dec-lim" },
          ),
        ),
        page(
          { id: "stb-dec-auto", fill: "canvas" },
          chart(
            stackedTimelineBars({
              categories: ["Q1", "Q2"],
              series: makeConstantBarSeries(sharesDec),
              valueFmt: "{:.0%}",
              showTotals: false,
              legendLoc: "none",
            }),
            { label: "stb-dec-auto" },
          ),
        ),
        page(
          { id: "shb-dec-auto", fill: "canvas" },
          chart(
            stackedHorizontalBars({
              categories: ["Q1", "Q2"],
              series: makeConstantBarSeries(sharesDec),
              valueFmt: "{:.0%}",
              showTotals: false,
              legendLoc: "none",
            }),
            { label: "shb-dec-auto" },
          ),
        ),
        page(
          { id: "sa-ov-auto", fill: "canvas" },
          chart(
            stackedArea({
              categories: ["Q1", "Q2"],
              series: [areaSeries("A", [0.5, 0.5]), areaSeries("B", [0.501, 0.5])],
              valueFmt: "{:.0%}",
              legendLoc: "none",
            }),
            { label: "sa-ov-auto" },
          ),
        ),
        page(
          { id: "sa-ov-lim", fill: "canvas" },
          chart(
            stackedArea({
              categories: ["Q1", "Q2"],
              series: [areaSeries("A", [0.5, 0.5]), areaSeries("B", [0.501, 0.5])],
              valueFmt: "{:.0%}",
              yLim: [0, 1],
              legendLoc: "none",
            }),
            { label: "sa-ov-lim" },
          ),
        ),
      ],
    });

    using compiled = compile(doc);
    expect(compiled.diagnostics()).toEqual([]);
    const md = compiled.toMarkdown("layout");
    for (const label of ["sa-101-auto", "sa-101-lim", "sa-13-lim", "sa-dec-lim", "stb-dec-auto"]) {
      const line = lineForChart(md, label);
      expect(line).toContain("| y: [0, 1]");
      expect(line).not.toContain("| clipped");
    }
    const shbLine = lineForChart(md, "shb-dec-auto");
    expect(shbLine).toContain("| x: [0, 1]");
    expect(shbLine).not.toContain("| clipped");

    const ovAuto = lineForChart(md, "sa-ov-auto");
    expect(ovAuto).not.toContain("| y: [0, 1]");
    const ovLim = lineForChart(md, "sa-ov-lim");
    expect(ovLim).toContain("| y: [0, 1]");
    expect(ovLim).toContain("| clipped");

    expect(pdfHeaderOf(compiled.emitPdf())).toBe(PDF_HEADER);
    expect(parseZip(compiled.emitPptx()).entries.has("ppt/slides/slide1.xml")).toBe(true);
  });

  it("Scenario 2 & 3: compiles stackedArea stackMode percent variants and rejects zero columns and share underflow in Pass 1", () => {
    const baseSeries = [
      areaSeries("S0", [45, 33]),
      areaSeries("S1", [25, 29]),
      areaSeries("S2", [15, 17]),
      areaSeries("S3", [8, 11]),
      areaSeries("S4", [5, 7]),
      areaSeries("S5", [2, 6]),
    ];

    const doc = document({
      defaultPageSize: { width: 480, height: 260 },
      themes: { light: makeLightTheme() },
      defaultTheme: "light",
      pages: [
        page(
          { id: "pct-default", fill: "canvas" },
          chart(
            stackedArea({
              categories: ["FY24", "FY25"],
              series: baseSeries,
              stackMode: "percent",
              endLabels: "nameAndValue",
              marks: [referenceLine(0.5, { label: "50%" })],
            }),
            { label: "pct-default" },
          ),
        ),
        page(
          { id: "pct-explicit-fmt", fill: "canvas" },
          chart(
            stackedArea({
              categories: ["FY24", "FY25"],
              series: baseSeries,
              stackMode: "percent",
              valueFmt: "{:.1%}",
              endLabels: "nameAndValue",
            }),
            { label: "pct-explicit-fmt" },
          ),
        ),
        page(
          { id: "pct-clipped", fill: "canvas" },
          chart(
            stackedArea({
              categories: ["FY24", "FY25"],
              series: [areaSeries("Core", [45, 33]), areaSeries("Cloud", [55, 70])],
              stackMode: "percent",
              yLim: [0, 0.5],
              legendLoc: "none",
            }),
            { label: "pct-clipped" },
          ),
        ),
        page(
          { id: "pct-huge", fill: "canvas" },
          chart(
            stackedArea({
              categories: ["Q1", "Q2"],
              series: [areaSeries("BigA", [1e307, 0]), areaSeries("BigB", [1e307, 2e307])],
              stackMode: "percent",
              endLabels: "nameAndValue",
            }),
            { label: "pct-huge" },
          ),
        ),
        page(
          { id: "pct-overlay", fill: "canvas" },
          chart(
            stackedArea({
              categories: ["Q1", "Q2", "Q3"],
              series: [areaSeries("Core", [60, 50, 40]), areaSeries("Cloud", [40, 50, 60])],
              stackMode: "percent",
              endLabels: "none",
              marks: [
                lineOverlay({
                  values: [0.35, 0.55, 0.75],
                  axis: { type: "primary" },
                  label: "Target",
                  showValues: true,
                }),
              ],
            }),
            { label: "pct-overlay" },
          ),
        ),
      ],
    });

    using compiled = compile(doc);
    expect(compiled.diagnostics()).toEqual([]);
    const md = compiled.toMarkdown("layout");
    for (const label of ["pct-default", "pct-explicit-fmt", "pct-huge", "pct-overlay"]) {
      const line = lineForChart(md, label);
      expect(line).toContain("| y: [0, 1]");
      expect(line).not.toContain("| clipped");
    }
    const clippedLine = lineForChart(md, "pct-clipped");
    expect(clippedLine).toContain("| y: [0, 0.5]");
    expect(clippedLine).toContain("| clipped");
    expect(pdfHeaderOf(compiled.emitPdf())).toBe(PDF_HEADER);
    expect(parseZip(compiled.emitPptx()).entries.has("ppt/slides/slide5.xml")).toBe(true);

    // Scenario 3a: All-zero column fails Pass 1 with INVALID_CHART naming category 1.
    const zeroColErr = expectF10Error(
      () =>
        compile(
          document({
            defaultPageSize: { width: 480, height: 260 },
            themes: { light: makeLightTheme() },
            defaultTheme: "light",
            pages: [
              page(
                { id: "zero-col", fill: "canvas" },
                chart(
                  stackedArea({
                    categories: ["Q1", "Q2"],
                    series: [areaSeries("A", [10, 0]), areaSeries("B", [20, 0])],
                    stackMode: "percent",
                  }),
                ),
              ),
            ],
          }),
        ),
      "INVALID_CHART",
      "pages[0].root.spec.series",
    );
    expect(zeroColErr.message).toContain("category 1");

    // Scenario 3b: Positive share underflow fails Pass 1 with exact series cell astPath.
    expectF10Error(
      () =>
        compile(
          document({
            defaultPageSize: { width: 480, height: 260 },
            themes: { light: makeLightTheme() },
            defaultTheme: "light",
            pages: [
              page(
                { id: "underflow", fill: "canvas" },
                chart(
                  stackedArea({
                    categories: ["Q1", "Q2"],
                    series: [areaSeries("Huge", [10, 1e200]), areaSeries("Tiny", [10, 1e-200])],
                    stackMode: "percent",
                  }),
                ),
              ),
            ],
          }),
        ),
      "INVALID_CHART",
      "pages[0].root.spec.series[1].values[1]",
    );

    // Primary lineOverlay with 1e307 still fails Pass 1 PercentageOverflow under default `{:.0%}`.
    expectF10Error(
      () =>
        compile(
          document({
            defaultPageSize: { width: 480, height: 260 },
            themes: { light: makeLightTheme() },
            defaultTheme: "light",
            pages: [
              page(
                { id: "bad-ov", fill: "canvas" },
                chart(
                  stackedArea({
                    categories: ["Q1", "Q2"],
                    series: [areaSeries("A", [10, 20])],
                    stackMode: "percent",
                    marks: [
                      lineOverlay({
                        values: [0.5, 1e307],
                        axis: { type: "primary" },
                        label: "Bad",
                      }),
                    ],
                  }),
                ),
              ),
            ],
          }),
        ),
      "INVALID_CHART",
      "pages[0].root.spec.marks[0].values[1]",
    );
  });

  it("Scenario 4 & 5: detects overlapping 18-month category ticks, resolves via categoryTickStep across all 6 vertical presets, and verifies xTicks telemetry and omissions", () => {
    // Scenario 4: 18-month `"Jan'25".."Jun'26"` in 410x218pt blocks PDF/PPTX emission & CLI exits 1.
    const denseDoc = document({
      defaultPageSize: { width: 410, height: 218 },
      themes: { light: makeLightTheme() },
      defaultTheme: "light",
      pages: [
        page(
          { id: "dense-18m", fill: "canvas" },
          chart(
            stackedArea({
              categories: MONTHS_18,
              series: [
                areaSeries("Core", Array<number>(18).fill(50)),
                areaSeries("Cloud", Array<number>(18).fill(50)),
              ],
              stackMode: "percent",
            }),
            { label: "dense-18m" },
          ),
        ),
      ],
    });
    using denseCompiled = compile(denseDoc);
    const denseDiag = denseCompiled.diagnostics().find((d) => d.code === "CHART_LABEL_COLLISION");
    expect(denseDiag).toBeDefined();
    expect(denseDiag?.message).toContain('overlapping category tick pairs ["Jan\'25" vs "Feb\'25"');
    expect(denseDiag?.message).toMatch(/, \+\d+ more\]/);
    expectF10Error(() => denseCompiled.emitPdf(), "EMIT_BLOCKED");
    expectF10Error(() => denseCompiled.emitPptx(), "EMIT_BLOCKED");

    const denseJsonPath = join(tempDir, "dense-18m-tick-collision.json");
    writeFileSync(denseJsonPath, JSON.stringify(denseDoc), "utf8");
    const denseCli = spawnSync(process.execPath, [DIST_BIN_PATH, "check", denseJsonPath], {
      cwd: REPO_ROOT,
      encoding: "utf8",
    });
    expect(denseCli.status).toBe(1);

    // Scenario 5: `categoryTickStep: 3` resolves collisions across all 6 vertical presets,
    // emits `| xTicks: 6/18` after `| y:`/`| y2:` and before `| legend:`, handles step > len,
    // omits on `rendered == total`, `CHART_TOO_SMALL`, `UNBOUNDED_SIZE`, and suppresses skipped-tick MISSING_GLYPH.
    const bridgeSteps = MONTHS_18.map((label, idx) =>
      idx === 0
        ? bridgeTotal(label, 100)
        : idx === 17
          ? bridgeTotal(label, 116)
          : bridgeDelta(label, 1),
    );

    const steppedDoc = document({
      defaultPageSize: { width: 440, height: 240 },
      themes: { light: makeLightTheme() },
      defaultTheme: "light",
      pages: [
        page(
          { id: "p-tb", fill: "canvas" },
          chart(
            timelineBars({
              categories: MONTHS_18,
              values: Array<number>(18).fill(50),
              showValues: false,
              categoryTickStep: 3,
              legendLoc: "top",
              marks: [
                lineOverlay({
                  values: Array<number>(18).fill(0.2),
                  axis: { type: "secondary", valueFmt: "{:.0%}", yLim: [0, 0.5] },
                  label: "Margin",
                  showValues: false,
                }),
              ],
            }),
            { label: "v-tb" },
          ),
        ),
        page(
          { id: "p-stb", fill: "canvas" },
          chart(
            stackedTimelineBars({
              categories: MONTHS_18,
              series: [
                barSeries("A", Array<number>(18).fill(30)),
                barSeries("B", Array<number>(18).fill(20)),
              ],
              showTotals: false,
              categoryTickStep: 3,
            }),
            { label: "v-stb" },
          ),
        ),
        page(
          { id: "p-gb", fill: "canvas" },
          chart(
            groupedBars({
              categories: MONTHS_18,
              series: [
                barSeries("A", Array<number>(18).fill(30)),
                barSeries("B", Array<number>(18).fill(20)),
              ],
              showValues: false,
              categoryTickStep: 3,
            }),
            { label: "v-gb" },
          ),
        ),
        page(
          { id: "p-vb", fill: "canvas" },
          chart(
            varianceBridge({
              steps: bridgeSteps,
              showValues: false,
              categoryTickStep: 3,
            }),
            { label: "v-vb" },
          ),
        ),
        page(
          { id: "p-msl", fill: "canvas" },
          chart(
            multiScenarioLines({
              categories: MONTHS_18,
              series: [
                lineSeries("Base", Array<number>(18).fill(40)),
                lineSeries("Upside", Array<number>(18).fill(60)),
              ],
              endLabels: "none",
              categoryTickStep: 3,
            }),
            { label: "v-msl" },
          ),
        ),
        page(
          { id: "p-sa", fill: "canvas" },
          box(
            { width: 410, height: 218 },
            chart(
              stackedArea({
                categories: MONTHS_18,
                series: [
                  areaSeries("Core", Array<number>(18).fill(50)),
                  areaSeries("Cloud", Array<number>(18).fill(50)),
                ],
                stackMode: "percent",
                categoryTickStep: 3,
              }),
              { label: "v-sa" },
            ),
          ),
        ),
        page(
          { id: "p-huge-step", fill: "canvas" },
          chart(
            timelineBars({
              categories: ["Q1", "Q2", "Q3", "Q4"],
              values: [10, 20, 30, 40],
              categoryTickStep: 99,
            }),
            { label: "v-huge-step" },
          ),
        ),
        page(
          { id: "p-step-one", fill: "canvas" },
          chart(
            timelineBars({
              categories: ["Q1", "Q2", "Q3", "Q4"],
              values: [10, 20, 30, 40],
              categoryTickStep: 1,
            }),
            { label: "v-step-one" },
          ),
        ),
        page(
          { id: "p-single-cat", fill: "canvas" },
          chart(
            timelineBars({
              categories: ["Only"],
              values: [40],
              categoryTickStep: 3,
            }),
            { label: "v-single-cat" },
          ),
        ),
        page(
          { id: "p-skip-glyph", fill: "canvas" },
          chart(
            timelineBars({
              categories: ["Q1", "Q2\u4E2D", "Q3\u4E2D", "Q4"],
              values: [10, 20, 30, 40],
              categoryTickStep: 3,
            }),
            { label: "v-skip-glyph" },
          ),
        ),
      ],
    });

    using steppedCompiled = compile(steppedDoc);
    expect(steppedCompiled.diagnostics()).toEqual([]);
    expect(pdfHeaderOf(steppedCompiled.emitPdf())).toBe(PDF_HEADER);
    expect(parseZip(steppedCompiled.emitPptx()).entries.has("ppt/slides/slide10.xml")).toBe(true);

    const md = steppedCompiled.toMarkdown("layout");
    expect(lineForChart(md, "v-tb")).toContain(
      "| y: [0, 50] | y2: [0, 0.5] | xTicks: 6/18 | legend: top (1r)",
    );
    for (const label of ["v-stb", "v-gb", "v-msl"]) {
      expect(lineForChart(md, label)).toContain("| xTicks: 6/18 | legend:");
    }
    expect(lineForChart(md, "v-vb")).toMatch(/\| xTicks: 6\/18$/);
    expect(lineForChart(md, "v-sa")).toContain("| y: [0, 1] | xTicks: 6/18 | endLabels: 2");
    expect(lineForChart(md, "v-huge-step")).toContain("| xTicks: 1/4");
    expect(lineForChart(md, "v-step-one")).not.toContain("| xTicks:");
    expect(lineForChart(md, "v-single-cat")).not.toContain("| xTicks:");
    expect(lineForChart(md, "v-skip-glyph")).toContain("| xTicks: 2/4");

    // Omission on CHART_TOO_SMALL and UNBOUNDED_SIZE.
    const omitFailDoc = document({
      defaultPageSize: { width: 440, height: 240 },
      themes: { light: makeLightTheme() },
      defaultTheme: "light",
      pages: [
        page(
          { id: "p-too-small", fill: "canvas" },
          box(
            { width: 70, height: 45 },
            chart(
              stackedArea({
                categories: MONTHS_18,
                series: [areaSeries("Core", Array<number>(18).fill(50))],
                categoryTickStep: 3,
              }),
              { label: "v-small" },
            ),
          ),
        ),
        page(
          { id: "p-unbounded", fill: "canvas" },
          stack({}, [
            chart(
              stackedArea({
                categories: MONTHS_18,
                series: [areaSeries("Core", Array<number>(18).fill(50))],
                categoryTickStep: 3,
              }),
              { label: "v-unbounded" },
            ),
          ]),
        ),
      ],
    });
    using omitCompiled = compile(omitFailDoc);
    const omitMd = omitCompiled.toMarkdown("layout");
    expect(lineForChart(omitMd, "v-small")).toContain("CHART_TOO_SMALL");
    expect(lineForChart(omitMd, "v-small")).not.toContain("| xTicks:");
    expect(lineForChart(omitMd, "v-unbounded")).toContain("UNBOUNDED_SIZE");
    expect(lineForChart(omitMd, "v-unbounded")).not.toContain("| xTicks:");

    // Pass 1 still rejects blank and control-char skipped categories.
    expectF10Error(
      () =>
        compile(
          document({
            defaultPageSize: { width: 440, height: 240 },
            themes: { light: makeLightTheme() },
            defaultTheme: "light",
            pages: [
              page(
                { id: "blank-skip", fill: "canvas" },
                chart(
                  timelineBars({
                    categories: ["Q1", "   ", "Q3", "Q4"],
                    values: [10, 20, 30, 40],
                    categoryTickStep: 3,
                  }),
                ),
              ),
            ],
          }),
        ),
      "INVALID_VALUE",
      "pages[0].root.spec.categories[1]",
    );
    expectF10Error(
      () =>
        compile(
          document({
            defaultPageSize: { width: 440, height: 240 },
            themes: { light: makeLightTheme() },
            defaultTheme: "light",
            pages: [
              page(
                { id: "ctrl-skip", fill: "canvas" },
                chart(
                  timelineBars({
                    categories: ["Q1", "Feb\r25", "Q3", "Q4"],
                    values: [10, 20, 30, 40],
                    categoryTickStep: 3,
                  }),
                ),
              ),
            ],
          }),
        ),
      "CONTROL_CHARACTER",
      "pages[0].root.spec.categories[1]",
    );
  });

  it("Scenario 6: rejects categoryTickStep 0 (INVALID_VALUE), negative/float (INVALID_JSON), and horizontal presets (INVALID_JSON)", () => {
    const verticalSpecs = [
      (step: number) =>
        timelineBars({ categories: ["Q1", "Q2"], values: [10, 20], categoryTickStep: step }),
      (step: number) =>
        stackedTimelineBars({
          categories: ["Q1", "Q2"],
          series: [barSeries("A", [10, 20])],
          categoryTickStep: step,
        }),
      (step: number) =>
        groupedBars({
          categories: ["Q1", "Q2"],
          series: [barSeries("A", [10, 20])],
          categoryTickStep: step,
        }),
      (step: number) =>
        varianceBridge({
          steps: [bridgeTotal("Start", 100), bridgeTotal("End", 100)],
          categoryTickStep: step,
        }),
      (step: number) =>
        multiScenarioLines({
          categories: ["Q1", "Q2"],
          series: [lineSeries("Base", [10, 20])],
          categoryTickStep: step,
        }),
      (step: number) =>
        stackedArea({
          categories: ["Q1", "Q2"],
          series: [areaSeries("Core", [10, 20])],
          categoryTickStep: step,
        }),
    ];

    for (const makeSpec of verticalSpecs) {
      const wrapDoc = (step: number) =>
        document({
          defaultPageSize: { width: 440, height: 240 },
          themes: { light: makeLightTheme() },
          defaultTheme: "light",
          pages: [page({ id: "p0", fill: "canvas" }, chart(makeSpec(step)))],
        });

      expectF10Error(
        () => compile(wrapDoc(0)),
        "INVALID_VALUE",
        "pages[0].root.spec.categoryTickStep",
      );
      expectF10Error(() => compile(wrapDoc(-1)), "INVALID_JSON");
      expectF10Error(() => compile(wrapDoc(1.5)), "INVALID_JSON");
    }

    // Horizontal preset with raw JSON `categoryTickStep` fails with INVALID_JSON.
    const rawHorizDoc = {
      defaultPageSize: { width: 440, height: 240 },
      themes: { light: makeLightTheme() },
      defaultTheme: "light",
      pages: [
        {
          type: "page",
          id: "h0",
          root: {
            type: "chart",
            spec: {
              type: "horizontalBars",
              categories: ["A", "B"],
              values: [10, 20],
              categoryTickStep: 2,
            },
          },
        },
      ],
    };
    expectF10Error(() => Reflect.apply(compile, undefined, [rawHorizDoc]), "INVALID_JSON");
  });
});

describe("Excel-parity decimal rounding in compiled charts", () => {
  it("renders half-away-from-zero labels and axis ticks identically across WASM PPTX emission and rejects overflow", () => {
    const light = makeLightTheme();
    const doc = document({
      metadata: { title: "Excel Parity Rounding Charts" },
      defaultPageSize: { width: 480, height: 240 },
      themes: { light },
      defaultTheme: "light",
      pages: [
        page(
          { id: "pct-line", fill: "canvas" },
          box(
            { padding: 12 },
            chart(
              multiScenarioLines({
                categories: ["Q1", "Q2"],
                series: [lineSeries("Share", [0.7, 0.7 + 0.1435])],
                valueFmt: "{:.1%}",
                endLabels: "nameAndValue",
              }),
            ),
          ),
        ),
        page(
          { id: "pp-bars", fill: "canvas" },
          box(
            { padding: 12 },
            chart(
              timelineBars({
                categories: ["Q1", "Q2"],
                values: [8.25, 14.35],
                valueFmt: "{:+.1f} pp",
                showValues: true,
              }),
            ),
          ),
        ),
        page(
          { id: "half-tick-bars", fill: "canvas" },
          box(
            { padding: 12 },
            // Height 140pt < shortHeight (150pt) -> compact max_ticks = 5 -> step = 2.5 on [0, 10].
            chart(
              timelineBars({
                categories: ["Q1", "Q2"],
                values: [4, 8],
                yLim: [0, 10],
                valueFmt: "{:.0f}",
                showValues: false,
              }),
              { width: 420, height: 140 },
            ),
          ),
        ),
        page(
          { id: "pp-football", fill: "canvas" },
          box(
            { padding: 12 },
            chart(
              footballField({
                ranges: [footballFieldRange("Spread", 8.25, 14.35)],
                valueFmt: "{:+.1f} pp",
                showValues: true,
              }),
            ),
          ),
        ),
      ],
    });

    using compiled = compile(doc);
    expect(compiled.diagnostics()).toEqual([]);

    const zip = parseZip(compiled.emitPptx());
    const slide1Xml = zip.readText("ppt/slides/slide1.xml");
    const slide2Xml = zip.readText("ppt/slides/slide2.xml");
    const slide3Xml = zip.readText("ppt/slides/slide3.xml");
    const slide4Xml = zip.readText("ppt/slides/slide4.xml");

    expect(slide1Xml).toContain("84.4%");
    expect(slide1Xml).not.toContain("84.3%");

    expect(slide2Xml).toContain("+14.4 pp");
    expect(slide2Xml).not.toContain("+14.3 pp");

    expect(slide3Xml).toContain("<a:t>3</a:t>");
    expect(slide3Xml).toContain("<a:t>8</a:t>");
    expect(slide3Xml).not.toContain("<a:t>2</a:t>");

    expect(slide4Xml).toContain("+14.4 pp");
    expect(slide4Xml).not.toContain("+14.3 pp");

    // Overflowing percentage values still fail fast with INVALID_CHART.
    for (const valueFmt of ["{:.1%}", "{:%}"]) {
      expectF10Error(
        () =>
          compile(
            document({
              defaultPageSize: { width: 440, height: 240 },
              themes: { light },
              defaultTheme: "light",
              pages: [
                page(
                  { id: "pct-overflow", fill: "canvas" },
                  chart(
                    timelineBars({
                      categories: ["Q1"],
                      values: [1e308],
                      valueFmt,
                    }),
                  ),
                ),
              ],
            }),
          ),
        "INVALID_CHART",
        "pages[0].root.spec.values[0]",
      );
    }
  });
});

describe("multiScenarioLines interior null gapMode", () => {
  it("preserves byte-for-bit default parity, bridges interior nulls with yLim clipping, and enforces Pass 1 rejections", () => {
    const light = makeLightTheme();
    const makeDoc = (gapMode?: "break" | "connect") =>
      document({
        defaultPageSize: { width: 480, height: 260 },
        themes: { light },
        defaultTheme: "light",
        pages: [
          page(
            { id: "p1", fill: "canvas" },
            box(
              { padding: 12 },
              chart(
                multiScenarioLines({
                  categories: ["C0", "C1", "C2", "C3", "C4", "C5"],
                  series: [
                    lineSeries("Bridged", [null, 10, null, null, 25, null], {
                      lineStyle: "dashed",
                      marker: "circle",
                    }),
                    lineSeries("FourPt", [10, 20, null, 30, 40, 45]),
                    lineSeries("Spot", [null, 10, null, null, null, null]),
                  ],
                  yLim: [0, 50],
                  ...(gapMode !== undefined ? { gapMode } : {}),
                  endLabels: "nameAndValue",
                  legendLoc: "none",
                }),
              ),
            ),
          ),
        ],
      });

    using compiledOmitted = compile(makeDoc());
    using compiledBreak = compile(makeDoc("break"));
    using compiledConnect = compile(makeDoc("connect"));
    expect(compiledOmitted.diagnostics()).toEqual([]);
    expect(compiledBreak.diagnostics()).toEqual([]);
    expect(compiledConnect.diagnostics()).toEqual([]);

    // Omitted gapMode vs explicit "break" are byte-for-bit identical across PDF, PPTX, and PNG.
    expect(compiledOmitted.emitPdf()).toEqual(compiledBreak.emitPdf());
    expect(compiledOmitted.emitPptx()).toEqual(compiledBreak.emitPptx());
    expect(compiledOmitted.emitPng(1, { size: { type: "scale", scale: 1 } })).toEqual(
      compiledBreak.emitPng(1, { size: { type: "scale", scale: 1 } }),
    );

    // "connect" bridges interior nulls so emitted PPTX & PNG bytes differ from "break".
    expect(compiledConnect.emitPptx()).not.toEqual(compiledBreak.emitPptx());
    expect(compiledConnect.emitPng(1, { size: { type: "scale", scale: 1 } })).not.toEqual(
      compiledBreak.emitPng(1, { size: { type: "scale", scale: 1 } }),
    );

    // Clipped bridged segments ([10, null, 200, null, 15] and [-MAX_VALUE, null, MAX_VALUE])
    // report `clipped` in layout Markdown and compile with 0 diagnostics.
    const clippedDoc = document({
      defaultPageSize: { width: 480, height: 500 },
      themes: { light },
      defaultTheme: "light",
      pages: [
        page(
          { id: "clip", fill: "canvas" },
          stack({ gap: 12 }, [
            box(
              { width: 460, height: 220 },
              chart(
                multiScenarioLines({
                  categories: ["C0", "C1", "C2", "C3", "C4"],
                  series: [lineSeries("Spike", [10, null, 200, null, 15])],
                  yLim: [0, 100],
                  gapMode: "connect",
                  endLabels: "none",
                  legendLoc: "none",
                }),
                { label: "spike-connect" },
              ),
            ),
            box(
              { width: 460, height: 220 },
              chart(
                multiScenarioLines({
                  categories: ["L", "M", "R"],
                  series: [lineSeries("Extreme", [-Number.MAX_VALUE, null, Number.MAX_VALUE])],
                  yLim: [0, 100],
                  gapMode: "connect",
                  endLabels: "none",
                  legendLoc: "none",
                }),
                { label: "extreme-connect" },
              ),
            ),
          ]),
        ),
      ],
    });
    using compiledClipped = compile(clippedDoc);
    expect(compiledClipped.diagnostics()).toEqual([]);
    const clippedMd = compiledClipped.toMarkdown("layout");
    expect(lineForChart(clippedMd, "spike-connect")).toContain("| clipped");
    expect(lineForChart(clippedMd, "extreme-connect")).toContain("| clipped");

    // All-null series under gapMode: "connect" still fails Pass 1 with INVALID_CHART.
    const allNullDoc = document({
      defaultPageSize: { width: 440, height: 240 },
      themes: { light },
      defaultTheme: "light",
      pages: [
        page(
          { id: "nulls", fill: "canvas" },
          chart(
            multiScenarioLines({
              categories: ["C0", "C1", "C2"],
              series: [lineSeries("Empty", [null, null, null])],
              gapMode: "connect",
            }),
          ),
        ),
      ],
    });
    expectF10Error(
      () => compile(allNullDoc),
      "INVALID_CHART",
      "pages[0].root.spec.series[0].values",
    );

    // Raw JSON invalid gapMode, snake_case gap_mode, and lineOverlay.gapMode fail Pass 1 with INVALID_JSON.
    const makeRawDoc = (spec: Record<string, unknown>) => ({
      defaultPageSize: { width: 440, height: 240 },
      themes: { light },
      defaultTheme: "light",
      pages: [{ type: "page", id: "bad", root: { type: "chart", spec } }],
    });
    for (const badSpec of [
      {
        type: "multiScenarioLines",
        categories: ["C0", "C1"],
        series: [{ name: "Base", values: [10, 20] }],
        gapMode: "bridge",
      },
      {
        type: "multiScenarioLines",
        categories: ["C0", "C1"],
        series: [{ name: "Base", values: [10, 20] }],
        gap_mode: "connect",
      },
      {
        type: "multiScenarioLines",
        categories: ["C0", "C1", "C2"],
        series: [{ name: "Base", values: [10, 20, 30] }],
        marks: [
          {
            type: "lineOverlay",
            values: [10, null, 30],
            axis: { type: "primary" },
            gapMode: "connect",
          },
        ],
      },
    ]) {
      expectF10Error(
        () => Reflect.apply(compile, undefined, [makeRawDoc(badSpec)]),
        "INVALID_JSON",
      );
    }
  });
});

describe("Editorial Tier 1a (Scenarios 1–9): E2E WASM frame subtraction, top X-axis, topOnly units, emphasis, and highlights", () => {
  it("compiles editorial vertical, bridge, line, horizontal, and XY charts cleanly to deterministic PDF/PPTX/PNG and enforces Pass 1 rejections", () => {
    const light = makeLightTheme();

    const buildEditorialDeck = () =>
      document({
        defaultPageSize: pageSize("16:9", "landscape"),
        themes: { light },
        defaultTheme: "light",
        pages: [
          page(
            { id: "editorial-vertical", fill: "canvas" },
            box(
              { padding: 24 },
              grid(
                {
                  cols: 2,
                  rows: [{ type: "fr", weight: 1 }],
                  colGap: 20,
                  align: "stretch",
                  valign: "stretch",
                },
                [
                  gridItem(
                    { col: 0, row: 0 },
                    chart(
                      timelineBars({
                        categories: ["FY22", "FY23", "FY24", "FY25E"],
                        values: [120, 155, 210, 260],
                        forecastStart: 3,
                        highlights: [barHighlight([2], "#DC2626", { label: "Breakout" })],
                        axisLabel: "$ millions",
                        valueFmt: "${:,.0f}M",
                        valueAxis: "hidden",
                        gridlines: "hidden",
                        axisSpine: "visible",
                        zeroBaseline: "hidden",
                        tickMarks: "visible",
                        tickUnits: "topOnly",
                        marks: [
                          lineOverlay({
                            values: [18, 20, 24, 27],
                            axis: { type: "secondary", axisLabel: "Margin %", valueFmt: "{:.0f}%" },
                            label: "EBIT %",
                            emphasis: "primary",
                            marker: "circle",
                            markerPlacement: "endpoints",
                            showValues: true,
                          }),
                        ],
                      }),
                      { label: "ed-bars" },
                    ),
                  ),
                  gridItem(
                    { col: 1, row: 0 },
                    chart(
                      varianceBridge({
                        steps: [
                          bridgeTotal("FY23", 100, { color: "ink" }),
                          bridgeDelta("Price", 24),
                          bridgeDelta("FX", -11, { color: "#D97706" }),
                          bridgeTotal("FY24", 113),
                        ],
                        valueFmt: "${:,.0f}M",
                        gridlines: "hidden",
                        axisSpine: "hidden",
                        zeroBaseline: "visible",
                        tickMarks: "visible",
                        tickUnits: "topOnly",
                      }),
                      { label: "ed-bridge" },
                    ),
                  ),
                ],
              ),
            ),
          ),
          page(
            { id: "editorial-lines-horiz-xy", fill: "canvas" },
            box(
              { padding: 24 },
              grid(
                {
                  cols: 3,
                  rows: [{ type: "fr", weight: 1 }],
                  colGap: 16,
                  align: "stretch",
                  valign: "stretch",
                },
                [
                  gridItem(
                    { col: 0, row: 0 },
                    chart(
                      multiScenarioLines({
                        categories: ["Q1", "Q2", "Q3", "Q4"],
                        series: [
                          lineSeries("Focus", [12, 16, 21, 28], {
                            emphasis: "primary",
                            marker: "circle",
                            markerPlacement: "last",
                          }),
                          lineSeries("Peer A", [10, 12, 13, 15], {
                            emphasis: "muted",
                            marker: "square",
                            markerPlacement: "endpoints",
                          }),
                        ],
                        valueFmt: "{:.0f}%",
                        tickUnits: "topOnly",
                        tickMarks: "visible",
                        endLabels: "nameAndValue",
                      }),
                      { label: "ed-lines" },
                    ),
                  ),
                  gridItem(
                    { col: 1, row: 0 },
                    chart(
                      horizontalBars({
                        categories: ["North America", "EMEA", "APAC"],
                        values: [48, 31, 21],
                        axisLabel: "Revenue share",
                        valueFmt: "{:.0f}%",
                        gridlines: "hidden",
                        axisSpine: "visible",
                        tickMarks: "visible",
                        xAxisPosition: "top",
                        tickUnits: "topOnly",
                      }),
                      { label: "ed-horiz" },
                    ),
                  ),
                  gridItem(
                    { col: 2, row: 0 },
                    chart(
                      xyLines({
                        series: [
                          xyLineSeries(
                            "Cohort 24",
                            [
                              { x: 0, y: 0.02 },
                              { x: 6, y: 0.09 },
                              { x: 12, y: 0.16 },
                            ],
                            { emphasis: "primary", marker: "circle", markerPlacement: "last" },
                          ),
                          xyLineSeries(
                            "Cohort 22",
                            [
                              { x: 0, y: 0.01 },
                              { x: 6, y: 0.05 },
                              { x: 12, y: 0.08 },
                            ],
                            { emphasis: "muted", marker: "none" },
                          ),
                        ],
                        xAxisLabel: "Months",
                        yAxisLabel: "Loss Rate",
                        xValueFmt: "{:.0f}m",
                        yValueFmt: "{:.0%}",
                        gridlines: "horizontal",
                        ySpine: "hidden",
                        zeroBaseline: "horizontal",
                        tickMarks: "x",
                        xAxisPosition: "top",
                        tickUnits: "topOnly",
                        endLabels: "name",
                      }),
                      { label: "ed-xy" },
                    ),
                  ),
                ],
              ),
            ),
          ),
        ],
      });

    using compiledA = compile(buildEditorialDeck());
    using compiledB = compile(buildEditorialDeck());
    expect(compiledA.diagnostics()).toEqual([]);
    expect(compiledA.hasErrors()).toBe(false);
    expect(compiledA.summary().canEmitPdf).toBe(true);

    // Deterministic PDF, PPTX, and PNG across runs.
    const pdfA = compiledA.emitPdf();
    const pdfB = compiledB.emitPdf();
    expect(pdfHeaderOf(pdfA)).toBe(PDF_HEADER);
    expect(Buffer.compare(Buffer.from(pdfA), Buffer.from(pdfB))).toBe(0);
    expect(compiledA.emitPptx()).toEqual(compiledB.emitPptx());
    expect(compiledA.emitPng(1, { size: { type: "scale", scale: 1 } })).toEqual(
      compiledB.emitPng(1, { size: { type: "scale", scale: 1 } }),
    );
    expect(compiledA.emitPng(2, { size: { type: "scale", scale: 1 } })).toEqual(
      compiledB.emitPng(2, { size: { type: "scale", scale: 1 } }),
    );

    // Verify topOnly tick formatting reaches PPTX text runs (top/right tick keeps `%`, earlier ticks bare).
    const pptxZip = parseZip(compiledA.emitPptx());
    const slide2Xml = pptxZip.readText("ppt/slides/slide2.xml");
    expect(slide2Xml).toContain("<a:t>50%</a:t>");
    expect(slide2Xml).toContain("<a:t>0</a:t>");

    // Pass 1 WASM error contracts with exact astPaths.
    const wrapSpec = (spec: Parameters<typeof chart>[0]) =>
      document({
        defaultPageSize: { width: 440, height: 240 },
        themes: { light },
        defaultTheme: "light",
        pages: [page({ id: "p", fill: "canvas" }, chart(spec))],
      });

    expectF10Error(
      () =>
        compile(
          wrapSpec(
            horizontalBars({
              categories: ["A"],
              values: [10],
              valueAxis: "hidden",
              tickMarks: "visible",
            }),
          ),
        ),
      "INVALID_CHART",
      "pages[0].root.spec.tickMarks",
    );
    expectF10Error(
      () =>
        compile(
          wrapSpec(
            scatter({
              series: [scatterSeries("A", [{ x: 1, y: 2 }])],
              xAxis: "hidden",
              tickMarks: "x",
            }),
          ),
        ),
      "INVALID_CHART",
      "pages[0].root.spec.tickMarks",
    );
    expectF10Error(
      () =>
        compile(
          wrapSpec(
            multiScenarioLines({
              categories: ["Q1", "Q2"],
              series: [lineSeries("A", [1, 2], { marker: "none", markerPlacement: "last" })],
            }),
          ),
        ),
      "INVALID_CHART",
      "pages[0].root.spec.series[0].markerPlacement",
    );
    expectF10Error(
      () =>
        compile(
          wrapSpec(
            timelineBars({
              categories: ["Q1", "Q2"],
              values: [10, 20],
              highlights: [barHighlight([0, 0], "accent")],
            }),
          ),
        ),
      "INVALID_CHART",
      "pages[0].root.spec.highlights[0].indices[1]",
    );
    expectF10Error(
      () =>
        compile(
          wrapSpec(
            timelineBars({
              categories: ["Q1"],
              values: [10],
              highlights: [barHighlight([0], "noSuchToken")],
            }),
          ),
        ),
      "UNKNOWN_COLOR_TOKEN",
      "pages[0].root.spec.highlights[0].color",
    );

    // Raw JSON chrome keys on non-Cartesian presets and xAxisPosition on vertical fail with INVALID_JSON.
    const makeRaw = (spec: Record<string, unknown>) => ({
      defaultPageSize: { width: 440, height: 240 },
      themes: { light },
      defaultTheme: "light",
      pages: [{ type: "page", id: "bad", root: { type: "chart", spec } }],
    });
    for (const badSpec of [
      { type: "timelineBars", categories: ["Q1"], values: [10], xAxisPosition: "top" },
      { type: "pie", slices: [{ label: "A", value: 1 }], gridlines: "hidden" },
      { type: "donut", slices: [{ label: "A", value: 1 }], tickUnits: "topOnly" },
      { type: "treemap", items: [{ label: "A", value: 1 }], valueAxis: "hidden" },
    ]) {
      expectF10Error(() => Reflect.apply(compile, undefined, [makeRaw(badSpec)]), "INVALID_JSON");
    }
  });

  it("compiles Increment 2 (Tier 1b) inside-bar value labels, multi-line text, overrides, borderless curved/pointer callouts, plain growthArrow, deterministic PDF/PPTX/PNG, layout valLabels telemetry, and Pass 1 error contracts via WASM", () => {
    const light = makeLightTheme();
    const dark = makeDarkTheme(light);

    const buildEditorial1bDeck = () =>
      document({
        metadata: { title: "Editorial Charts Tier 1b WASM E2E" },
        defaultPageSize: pageSize("16:9"),
        themes: { light, dark },
        defaultTheme: "light",
        pages: [
          page(
            { id: "ed1b-bars", fill: "canvas" },
            box(
              { padding: 20 },
              row({ gap: 16 }, [
                flex(
                  1,
                  chart(
                    timelineBars({
                      categories: ["FY22\nAct", "FY23\nAct", "FY24E\nEst", "FY25E\nEst"],
                      values: [80, 100, 125, 160],
                      valueFmt: "${:.0f}M",
                      valueLabelPlacement: "insideEnd",
                      valueLabels: ["$80M", "$100M\n(+25%)", "$125M\n(+25%)", "$160M\n(+28%)"],
                      gridlines: "hidden",
                      marks: [
                        callout({
                          categoryIndex: 2,
                          value: 125,
                          text: "Inflection\nPoint",
                          style: "plain",
                          leaderStyle: "curved",
                          pointer: "anchor",
                        }),
                        growthArrow({
                          startIndex: 0,
                          endIndex: 3,
                          startValue: 80,
                          endValue: 160,
                          label: "+100%",
                          style: "plain",
                        }),
                      ],
                    }),
                    { label: "ed1b-vbars" },
                  ),
                ),
                flex(
                  1,
                  chart(
                    horizontalBars({
                      categories: ["North\nAmerica", "EMEA\nCore", "APAC\nGrowth"],
                      values: [110, 85, 8],
                      valueFmt: "${:.0f}M",
                      valueLabelPlacement: "insideCenter",
                      valueLabels: ["$110M\n(Lead)", null, "$8M"],
                      xAxisPosition: "top",
                      marks: [
                        callout({
                          categoryIndex: 0,
                          value: 110,
                          text: "Core\nRegion",
                          style: "plain",
                          leaderStyle: "curved",
                          pointer: "label",
                        }),
                      ],
                    }),
                    { label: "ed1b-hbars" },
                  ),
                ),
              ]),
            ),
          ),
          page(
            { id: "ed1b-xy-bridge", theme: "dark", fill: "canvas" },
            box(
              { padding: 20 },
              row({ gap: 16 }, [
                flex(
                  1,
                  chart(
                    varianceBridge({
                      steps: [
                        bridgeTotal("FY24\nBase", 100, { valueLabel: "$100M" }),
                        bridgeDelta("Price\nMix", 35, { valueLabel: "35\n(mix)" }),
                        bridgeTotal("FY25\nNet", 135),
                      ],
                      valueFmt: "${:.0f}M",
                      valueLabelPlacement: "insideCenter",
                    }),
                    { label: "ed1b-bridge" },
                  ),
                ),
                flex(
                  1,
                  chart(
                    scatter({
                      series: [
                        scatterSeries("Peers", [
                          { x: 20, y: 35, label: "Alpha\nCo" },
                          { x: 75, y: 80, label: "Beta\nCo" },
                        ]),
                      ],
                      xLim: [0, 100],
                      yLim: [0, 100],
                      xAxis: "hidden",
                      yAxis: "hidden",
                      marks: [
                        xyCallout({
                          x: 75,
                          y: 80,
                          text: "Top\nQuartile",
                          style: "plain",
                          leaderStyle: "curved",
                          pointer: "label",
                        }),
                      ],
                    }),
                    { label: "ed1b-xy" },
                  ),
                ),
              ]),
            ),
          ),
        ],
      });

    using compiledA = compile(buildEditorial1bDeck());
    using compiledB = compile(buildEditorial1bDeck());
    expect(compiledA.diagnostics()).toEqual([]);
    expect(compiledA.hasErrors()).toBe(false);
    expect(compiledA.summary().canEmitPdf).toBe(true);

    // Layout markdown reports `| valLabels: Xin/Yout` on inside-placed charts.
    const md = compiledA.toMarkdown("layout");
    expect(md).toContain("(`ed1b-vbars`)");
    expect(md).toContain("| valLabels: 4in/0out");
    expect(md).toContain("(`ed1b-hbars`)");
    expect(md).toContain("| valLabels: 2in/1out");
    expect(md).toContain("(`ed1b-bridge`)");
    expect(md).toContain("| valLabels: 3in/0out");

    // Deterministic PDF, PPTX, and PNG across runs.
    const pdfA = compiledA.emitPdf();
    const pdfB = compiledB.emitPdf();
    expect(pdfHeaderOf(pdfA)).toBe(PDF_HEADER);
    expect(Buffer.compare(Buffer.from(pdfA), Buffer.from(pdfB))).toBe(0);
    expect(compiledA.emitPptx()).toEqual(compiledB.emitPptx());
    expect(compiledA.emitPng(1, { size: { type: "scale", scale: 1 } })).toEqual(
      compiledB.emitPng(1, { size: { type: "scale", scale: 1 } }),
    );
    expect(compiledA.emitPng(2, { size: { type: "scale", scale: 1 } })).toEqual(
      compiledB.emitPng(2, { size: { type: "scale", scale: 1 } }),
    );

    // Pass 1 WASM error contracts with exact astPaths.
    const wrapSpec = (spec: Parameters<typeof chart>[0]) =>
      document({
        defaultPageSize: { width: 440, height: 240 },
        themes: { light },
        defaultTheme: "light",
        pages: [page({ id: "p", fill: "canvas" }, chart(spec))],
      });

    expectF10Error(
      () =>
        compile(
          wrapSpec(
            timelineBars({
              categories: ["A"],
              values: [10],
              showValues: false,
              valueLabelPlacement: "outside",
            }),
          ),
        ),
      "INVALID_CHART",
      "pages[0].root.spec.valueLabelPlacement",
    );
    expectF10Error(
      () =>
        compile(
          wrapSpec(
            timelineBars({
              categories: ["A", "B"],
              values: [10, 20],
              valueLabels: ["10"],
            }),
          ),
        ),
      "INVALID_CHART",
      "pages[0].root.spec.valueLabels",
    );
    expectF10Error(
      () =>
        compile(
          wrapSpec(
            timelineBars({
              categories: ["A\n\nB"],
              values: [10],
            }),
          ),
        ),
      "INVALID_VALUE",
      "pages[0].root.spec.categories[0]",
    );
    expectF10Error(
      () =>
        compile(
          wrapSpec(
            timelineBars({
              categories: ["A"],
              values: [10],
              axisLabel: "Rev\n($M)",
            }),
          ),
        ),
      "CONTROL_CHARACTER",
      "pages[0].root.spec.axisLabel",
    );

    // Raw stackedArea with series.valueLabels fails serde deny_unknown_fields.
    const rawBadArea = {
      defaultPageSize: { width: 440, height: 240 },
      themes: { light },
      defaultTheme: "light",
      pages: [
        {
          type: "page",
          id: "bad-area",
          root: {
            type: "chart",
            spec: {
              type: "stackedArea",
              categories: ["Q1", "Q2"],
              series: [{ name: "Base", values: [1, 2], valueLabels: ["1", "2"] }],
            },
          },
        },
      ],
    };
    expectF10Error(() => Reflect.apply(compile, undefined, [rawBadArea]), "INVALID_JSON");
  });

  it("compiles Increment 3 (Tier 2a) preset upgrades and smooth curves across PDF, PPTX (<a:cubicBezTo>), PNG, targets, layout markdown, and Pass 1 semantic rejections via WASM", () => {
    const light = makeLightTheme();

    const buildTier2aDeck = () =>
      document({
        metadata: { title: "Editorial Charts Tier 2a WASM E2E" },
        defaultPageSize: pageSize("16:9"),
        themes: { light },
        defaultTheme: "light",
        pages: [
          page(
            { id: "t2a-stacked-ff", fill: "canvas" },
            box(
              { padding: 20 },
              row({ gap: 16 }, [
                flex(
                  1,
                  chart(
                    stackedTimelineBars({
                      categories: ["FY22", "FY23", "FY24"],
                      series: [
                        barSeries("Core", [60, 70, 80]),
                        barSeries("Cloud", [10, 14, 1]),
                        barSeries("AI", [5, 6, 1]),
                      ],
                      valueFmt: "${:.0f}M",
                      endLabels: "nameAndValue",
                    }),
                    { id: "c-stb", label: "t2a-stb" },
                  ),
                ),
                flex(
                  1,
                  chart(
                    footballField({
                      style: "dumbbell",
                      colorMode: "diverging",
                      ranges: [
                        footballFieldRange("DCF\n(WACC)", 20, 80, { midpoint: 50 }),
                        footballFieldRange("Comps", 30, 70, { midpoint: 45 }),
                      ],
                      valueFmt: "${:.0f}M",
                      lowLabel: "Downside",
                      highLabel: "Upside",
                      midpointLabel: "Base",
                      xAxisPosition: "top",
                    }),
                    { id: "c-ff", label: "t2a-ff" },
                  ),
                ),
              ]),
            ),
          ),
          page(
            { id: "t2a-treemap-bubble", fill: "canvas" },
            box(
              { padding: 20 },
              row({ gap: 16 }, [
                flex(
                  1,
                  chart(
                    groupedTreemap({
                      tiling: "columns",
                      tilePercentBase: "group",
                      showGroupTotals: true,
                      valueFmt: "${:.0f}M",
                      groups: [
                        treemapGroup("North America", [
                          treemapItem("Cloud\nCore", 60),
                          treemapItem("Services", 40),
                        ]),
                        treemapGroup("EMEA", [treemapItem("SaaS", 30), treemapItem("Support", 20)]),
                      ],
                    }),
                    { id: "c-gtm", label: "t2a-gtm" },
                  ),
                ),
                flex(
                  1,
                  chart(
                    bubble({
                      series: [
                        bubbleSeries("Peers", [
                          { x: 20, y: 30, size: 10, label: "Alpha" },
                          { x: 50, y: 55, size: 40, label: "Beta" },
                          { x: 80, y: 80, size: 100, label: "Gamma" },
                        ]),
                      ],
                      sizeLabel: "ARR ($M)",
                      sizeFmt: "${:.0f}M",
                      sizeLegendLoc: "top",
                      sizeLegendStyle: "nested",
                      legendLoc: "top",
                      xAxisPosition: "top",
                    }),
                    { id: "c-bub", label: "t2a-bub" },
                  ),
                ),
              ]),
            ),
          ),
          page(
            { id: "t2a-smooth-curves", fill: "canvas" },
            box(
              { padding: 20 },
              row({ gap: 16 }, [
                flex(
                  1,
                  chart(
                    multiScenarioLines({
                      categories: ["Q1", "Q2", "Q3", "Q4", "Q5"],
                      series: [
                        lineSeries("Base", [10, 40, null, 25, 85], {
                          emphasis: "primary",
                          marker: "circle",
                        }),
                        lineSeries("Downside", [15, 25, 20, 35, 50], { emphasis: "muted" }),
                      ],
                      gapMode: "connect",
                      interpolation: "smooth",
                      endLabels: "nameAndValue",
                    }),
                    { id: "c-msl", label: "t2a-msl" },
                  ),
                ),
                flex(
                  1,
                  chart(
                    xyLines({
                      interpolation: "smooth",
                      xLim: [0, 100],
                      yLim: [0, 100],
                      series: [
                        xyLineSeries("SmoothXY", [
                          { x: -10, y: 15 },
                          { x: 20, y: 85 },
                          { x: 55, y: 20 },
                          { x: 90, y: 90 },
                          { x: 115, y: 40 },
                        ]),
                      ],
                      endLabels: "none",
                      legendLoc: "none",
                    }),
                    { id: "c-xy", label: "t2a-xy" },
                  ),
                ),
              ]),
            ),
          ),
        ],
      });

    using compiledA = compile(buildTier2aDeck());
    using compiledB = compile(buildTier2aDeck());
    expect(compiledA.diagnostics()).toEqual([]);
    expect(compiledA.hasErrors()).toBe(false);

    // Layout markdown telemetry for `endLabels` on stackedTimelineBars and `tiling: columns | groupTotals`.
    const md = compiledA.toMarkdown("layout");
    expect(lineForChart(md, "t2a-stb")).toContain("| endLabels: 3 (");
    expect(lineForChart(md, "t2a-gtm")).toContain("| tiling: columns | groupTotals: 2/2");

    // Targets metadata on `groupedTreemap` columns mode (`hasShape: true`, left-to-right `layoutOrder`).
    const targets = compiledA.targets();
    const gtmNode = targets.pages[1]?.nodes.find((n) => n.id === "c-gtm");
    expect(gtmNode?.detail?.type).toBe("chart");
    if (gtmNode?.detail?.type === "chart") {
      const groupTargets = gtmNode.detail.targets.filter((e) => e.target.kind === "treemapGroup");
      expect(groupTargets).toHaveLength(2);
      expect(groupTargets.every((e) => e.hasShape)).toBe(true);
      expect(groupTargets.map((e) => e.layoutOrder)).toEqual([0, 1]);
    }

    // Deterministic PDF, PPTX (verifying native `<a:cubicBezTo>` on smooth slide 3), and PNG.
    const pdfA = compiledA.emitPdf();
    const pdfB = compiledB.emitPdf();
    expect(pdfHeaderOf(pdfA)).toBe(PDF_HEADER);
    expect(Buffer.compare(Buffer.from(pdfA), Buffer.from(pdfB))).toBe(0);

    const pptxA = compiledA.emitPptx();
    expect(pptxA).toEqual(compiledB.emitPptx());
    const pptxZip = parseZip(pptxA);
    const slide3Xml = pptxZip.readText("ppt/slides/slide3.xml");
    expect(slide3Xml).toContain("<a:cubicBezTo>");

    expect(compiledA.emitPng(1, { size: { type: "scale", scale: 1 } })).toEqual(
      compiledB.emitPng(1, { size: { type: "scale", scale: 1 } }),
    );
    expect(compiledA.emitPng(2, { size: { type: "scale", scale: 1 } })).toEqual(
      compiledB.emitPng(2, { size: { type: "scale", scale: 1 } }),
    );
    expect(compiledA.emitPng(3, { size: { type: "scale", scale: 1 } })).toEqual(
      compiledB.emitPng(3, { size: { type: "scale", scale: 1 } }),
    );

    // Pass 1 WASM semantic rejections with exact astPaths.
    const wrapSpec = (spec: Parameters<typeof chart>[0]) =>
      document({
        defaultPageSize: { width: 440, height: 240 },
        themes: { light },
        defaultTheme: "light",
        pages: [page({ id: "p", fill: "canvas" }, chart(spec))],
      });

    expectF10Error(
      () =>
        compile(
          wrapSpec(
            stackedTimelineBars({
              categories: ["Q1", "Q2"],
              series: [barSeries("Core", [10, 20])],
              endLabels: "name",
              marks: [lineOverlay({ values: [0.1, 0.2], axis: { type: "secondary" } })],
            }),
          ),
        ),
      "INVALID_CHART",
      "pages[0].root.spec.endLabels",
    );
    // Canceling diverging final bar (`1e308` + `-1e308` = `0` net total) passes when `endLabels` is
    // omitted, proving `endLabels: "nameAndValue"` validates non-zero last-bar series values at exact astPath.
    expectF10Error(
      () =>
        compile(
          wrapSpec(
            stackedTimelineBars({
              categories: ["Q1", "Q2"],
              series: [barSeries("Pos", [1, 1e308]), barSeries("Neg", [1, -1e308])],
              showTotals: false,
              segmentLabels: "none",
              endLabels: "nameAndValue",
              valueFmt: "{:.1%}",
            }),
          ),
        ),
      "INVALID_CHART",
      "pages[0].root.spec.series[0].values[1]",
    );
    expectF10Error(
      () =>
        compile(
          wrapSpec(
            stackedTimelineBars({
              categories: ["Q1", "Q2"],
              series: [barSeries("Core", [10, 20])],
              showTotals: false,
              segmentLabels: "none",
              endLabels: "nameAndValue",
              valueFmt: "{bad",
            }),
          ),
        ),
      "INVALID_CHART",
      "pages[0].root.spec.valueFmt",
    );
    expectF10Error(
      () =>
        compile(
          wrapSpec(
            groupedTreemap({
              tiling: "squarified",
              showGroupTotals: true,
              groups: [treemapGroup("A", [treemapItem("A1", 10)])],
            }),
          ),
        ),
      "INVALID_CHART",
      "pages[0].root.spec.showGroupTotals",
    );
    expectF10Error(
      () =>
        compile(
          wrapSpec(
            bubble({
              series: [bubbleSeries("S", [{ x: 1, y: 2, size: 10 }])],
              sizeLegendLoc: "none",
              sizeLegendStyle: "nested",
            }),
          ),
        ),
      "INVALID_CHART",
      "pages[0].root.spec.sizeLegendStyle",
    );
    expectF10Error(
      () =>
        compile(
          wrapSpec(
            xyLines({
              interpolation: "smooth",
              series: [
                xyLineSeries("Bad", [
                  { x: 0, y: 1 },
                  { x: 5, y: 2 },
                  { x: 5, y: 3 },
                ]),
              ],
            }),
          ),
        ),
      "INVALID_CHART",
      "pages[0].root.spec.series[0].points[2].x",
    );
    expectF10Error(
      () =>
        compile(
          wrapSpec(
            xyLines({
              interpolation: "smooth",
              series: [
                xyLineSeries("Backwards", [
                  { x: 0, y: 1 },
                  { x: 10, y: 2 },
                  { x: 4, y: 3 },
                ]),
              ],
            }),
          ),
        ),
      "INVALID_CHART",
      "pages[0].root.spec.series[0].points[2].x",
    );
  });

  it("compiles Increment 4 (Tier 2b) log10 XY scales across PDF, PPTX (<a:cubicBezTo>), PNG, layout markdown, linear parity, and Pass 1 semantic rejections via WASM", () => {
    const light = makeLightTheme();

    const buildTier2bDeck = () =>
      document({
        metadata: { title: "Editorial Charts Tier 2b Log10 XY WASM E2E" },
        defaultPageSize: pageSize("16:9"),
        themes: { light },
        defaultTheme: "light",
        pages: [
          page(
            { id: "t2b-scatter-bubble", fill: "canvas" },
            box(
              { padding: 20 },
              row({ gap: 16 }, [
                flex(
                  1,
                  chart(
                    scatter({
                      xScale: "log10",
                      xLim: [1, 1000],
                      yLim: [-20, 80],
                      tickMarks: "both",
                      series: [
                        scatterSeries("SemiX", [
                          { x: 2, y: -10, label: "Seed" },
                          { x: 25, y: 20, label: "Series A" },
                          { x: 400, y: 65, label: "Growth" },
                        ]),
                      ],
                      marks: [
                        xReferenceLine(100, { label: "100x" }),
                        yReferenceLine(0, { label: "Breakeven" }),
                      ],
                    }),
                    { id: "c-sc-semi-x", label: "t2b-semi-x" },
                  ),
                ),
                flex(
                  1,
                  chart(
                    bubble({
                      yScale: "log10",
                      xLim: [-10, 50],
                      yLim: [1, 1000],
                      tickMarks: "y",
                      sizeLegendLoc: "top",
                      sizeLegendStyle: "nested",
                      series: [
                        bubbleSeries("SemiY", [
                          { x: -5, y: 5, size: 15, label: "Alpha" },
                          { x: 15, y: 60, size: 60, label: "Beta" },
                          { x: 40, y: 500, size: 140, label: "Gamma" },
                        ]),
                      ],
                    }),
                    { id: "c-bub-semi-y", label: "t2b-semi-y" },
                  ),
                ),
              ]),
            ),
          ),
          page(
            { id: "t2b-loglog-xy", fill: "canvas" },
            box(
              { padding: 20 },
              chart(
                xyLines({
                  xScale: "log10",
                  yScale: "log10",
                  interpolation: "smooth",
                  tickMarks: "both",
                  xLim: [1, 1000],
                  yLim: [1, 1000],
                  series: [
                    xyLineSeries(
                      "PowerRamp",
                      [
                        { x: 1, y: 2 },
                        { x: 5, y: 15 },
                        { x: 25, y: 80 },
                        { x: 150, y: 300 },
                        { x: 600, y: 800 },
                      ],
                      { marker: "circle", emphasis: "primary" },
                    ),
                  ],
                  marks: [
                    xBand(10, 100, { label: "Scale Zone" }),
                    yBand(50, 500, { label: "Target Y" }),
                    xyPointMarker({ x: 25, y: 80, label: "Inflection" }),
                    xyCallout({ x: 150, y: 300, text: "Breakout" }),
                  ],
                  endLabels: "name",
                }),
                { id: "c-xl-loglog", label: "t2b-loglog" },
              ),
            ),
          ),
        ],
      });

    using compiledA = compile(buildTier2bDeck());
    using compiledB = compile(buildTier2bDeck());
    expect(compiledA.diagnostics()).toEqual([]);
    expect(compiledA.hasErrors()).toBe(false);

    // Layout markdown telemetry emits conditional `x(log10)` / `y(log10)` labels.
    const md = compiledA.toMarkdown("layout");
    expect(lineForChart(md, "t2b-semi-x")).toContain("| x(log10): [1, 1000] | y: [-20, 80]");
    expect(lineForChart(md, "t2b-semi-y")).toContain("| x: [-10, 50] | y(log10): [1, 1000]");
    expect(lineForChart(md, "t2b-loglog")).toContain("| x(log10): [1, 1000] | y(log10): [1, 1000]");

    // Deterministic PDF, PPTX (`<a:cubicBezTo>` preserved on smooth log-log slide 2), and PNG.
    const pdfA = compiledA.emitPdf();
    const pdfB = compiledB.emitPdf();
    expect(pdfHeaderOf(pdfA)).toBe(PDF_HEADER);
    expect(Buffer.compare(Buffer.from(pdfA), Buffer.from(pdfB))).toBe(0);

    const pptxA = compiledA.emitPptx();
    expect(pptxA).toEqual(compiledB.emitPptx());
    const pptxZip = parseZip(pptxA);
    const slide2Xml = pptxZip.readText("ppt/slides/slide2.xml");
    expect(slide2Xml).toContain("<a:cubicBezTo>");

    expect(compiledA.emitPng(1, { size: { type: "scale", scale: 1 } })).toEqual(
      compiledB.emitPng(1, { size: { type: "scale", scale: 1 } }),
    );
    expect(compiledA.emitPng(2, { size: { type: "scale", scale: 1 } })).toEqual(
      compiledB.emitPng(2, { size: { type: "scale", scale: 1 } }),
    );

    // Bit-for-bit linear parity between omitted and explicit "linear".
    const wrapSpec = (spec: Parameters<typeof chart>[0]) =>
      document({
        defaultPageSize: { width: 440, height: 240 },
        themes: { light },
        defaultTheme: "light",
        pages: [page({ id: "p", fill: "canvas" }, chart(spec, { label: "parity" }))],
      });

    using linOmit = compile(
      wrapSpec(
        scatter({
          series: [
            scatterSeries("S", [
              { x: 10, y: 20 },
              { x: 80, y: 90 },
            ]),
          ],
        }),
      ),
    );
    using linExplicit = compile(
      wrapSpec(
        scatter({
          xScale: "linear",
          yScale: "linear",
          series: [
            scatterSeries("S", [
              { x: 10, y: 20 },
              { x: 80, y: 90 },
            ]),
          ],
        }),
      ),
    );
    expect(linOmit.toMarkdown("layout")).toBe(linExplicit.toMarkdown("layout"));
    expect(linOmit.toMarkdown("layout")).not.toContain("log10");
    expect(Buffer.compare(Buffer.from(linOmit.emitPdf()), Buffer.from(linExplicit.emitPdf()))).toBe(
      0,
    );

    // Pass 1 WASM semantic rejections with exact astPaths.
    expectF10Error(
      () =>
        compile(
          wrapSpec(
            scatter({
              xScale: "log10",
              xDomainMode: "zeroAnchored",
              xLim: [1, 100],
              series: [scatterSeries("S", [{ x: 10, y: 20 }])],
            }),
          ),
        ),
      "INVALID_CHART",
      "pages[0].root.spec.xDomainMode",
    );
    expectF10Error(
      () =>
        compile(
          wrapSpec(
            bubble({
              yScale: "log10",
              series: [bubbleSeries("B", [{ x: 10, y: 0, size: 10 }])],
            }),
          ),
        ),
      "INVALID_CHART",
      "pages[0].root.spec.series[0].points[0].y",
    );
    expectF10Error(
      () =>
        compile(
          wrapSpec(
            scatter({
              xScale: "log10",
              xLim: [1, 100],
              series: [scatterSeries("S", [{ x: 10, y: 20 }])],
              marks: [xReferenceLine(0)],
            }),
          ),
        ),
      "INVALID_CHART",
      "pages[0].root.spec.marks[0].value",
    );
    expectF10Error(
      () =>
        compile(
          wrapSpec(
            scatter({
              yScale: "log10",
              yLim: [1, 100],
              series: [scatterSeries("S", [{ x: 10, y: 20 }])],
              marks: [xyCallout({ x: 10, y: -5, text: "Neg" })],
            }),
          ),
        ),
      "INVALID_CHART",
      "pages[0].root.spec.marks[0].y",
    );
    expectF10Error(
      () =>
        compile(
          wrapSpec(
            xyLines({
              xScale: "log10",
              interpolation: "smooth",
              series: [
                xyLineSeries("Collapsed", [
                  { x: 1e15, y: 1 },
                  { x: 1e15 + 1, y: 2 },
                ]),
              ],
            }),
          ),
        ),
      "INVALID_CHART",
      "pages[0].root.spec.series[0].points[1].x",
    );
  });
});

function makeLineWidthsE2eDoc(activeTheme: ThemeSpec) {
  return document({
    defaultPageSize: pageSize("16:9", "landscape"),
    themes: { light: activeTheme },
    defaultTheme: "light",
    pages: [
      page(
        { id: "line-widths", fill: "canvas" },
        box(
          { padding: 20 },
          grid(
            {
              cols: 2,
              rows: [{ type: "fr", weight: 1 }],
              colGap: 20,
              align: "stretch",
              valign: "stretch",
            },
            [
              gridItem(
                { col: 0, row: 0 },
                stack({ gap: 16, align: "stretch" }, [
                  box(
                    { height: 260 },
                    chart(
                      multiScenarioLines({
                        categories: ["Q1", "Q2", "Q3", "Q4"],
                        series: [
                          lineSeries("Lead", [40, 58, 72, 90], { emphasis: "primary" }),
                          lineSeries("Base", [30, 42, 50, 62], { emphasis: "secondary" }),
                          lineSeries("Peer", [22, 26, 30, 35], { emphasis: "muted" }),
                        ],
                        yLim: [0, 100],
                        endLabels: "none",
                        legendLoc: "top",
                      }),
                      { label: "regular-lines" },
                    ),
                  ),
                  box(
                    { width: 240, height: 140 },
                    chart(
                      xyLines({
                        series: [
                          xyLineSeries(
                            "Fast",
                            [
                              { x: 0, y: 20 },
                              { x: 50, y: 65 },
                              { x: 100, y: 92 },
                            ],
                            { emphasis: "primary", marker: "none" },
                          ),
                          xyLineSeries(
                            "Slow",
                            [
                              { x: 0, y: 15 },
                              { x: 50, y: 30 },
                              { x: 100, y: 45 },
                            ],
                            { emphasis: "muted", marker: "none" },
                          ),
                        ],
                        xLim: [0, 100],
                        yLim: [0, 100],
                        endLabels: "none",
                        legendLoc: "none",
                      }),
                      { label: "compact-xy" },
                    ),
                  ),
                ]),
              ),
              gridItem(
                { col: 1, row: 0 },
                chart(
                  timelineBars({
                    categories: ["FY22", "FY23", "FY24", "FY25"],
                    values: [100, 130, 165, 210],
                    yLim: [0, 260],
                    legendLoc: "top",
                    marks: [
                      lineOverlay({
                        values: [115, 148, 185, 232],
                        axis: { type: "primary" },
                        label: "Target",
                        emphasis: "primary",
                        marker: "none",
                        showValues: true,
                      }),
                      growthArrow({
                        startIndex: 0,
                        endIndex: 3,
                        startValue: 100,
                        endValue: 210,
                        label: "+110%",
                      }),
                    ],
                  }),
                  { label: "overlay-bars" },
                ),
              ),
            ],
          ),
        ),
      ),
    ],
  });
}

describe("Configurable Chart Line Widths (WASM E2E parity & Pass 1 validation)", () => {
  it("matches explicit editorial defaults byte-for-bit, applies custom lineWidths across viewports, and enforces Pass 1 validation", () => {
    const baseLight = makeLightTheme();
    const explicitDefaultsTheme = extendTheme(baseLight, {
      chart: {
        lineWidths: {
          regular: { primary: 2.0, secondary: 1.4, muted: 0.95 },
          compact: { primary: 1.6, secondary: 1.15, muted: 0.8 },
        },
      },
    });
    const customTheme = extendTheme(baseLight, {
      chart: {
        lineWidths: {
          regular: { primary: 4.0, secondary: 2.2, muted: 1.2 },
          compact: { primary: 2.2, secondary: 1.5, muted: 0.9 },
        },
      },
    });
    const resetTheme = extendTheme(customTheme, {
      chart: { lineWidths: null },
    });

    using compiledOmitted = compile(makeLineWidthsE2eDoc(baseLight));
    using compiledExplicitDefaults = compile(makeLineWidthsE2eDoc(explicitDefaultsTheme));
    using compiledReset = compile(makeLineWidthsE2eDoc(resetTheme));
    using compiledCustomA = compile(makeLineWidthsE2eDoc(customTheme));
    using compiledCustomB = compile(makeLineWidthsE2eDoc(customTheme));

    expect(compiledOmitted.diagnostics()).toEqual([]);
    expect(compiledExplicitDefaults.diagnostics()).toEqual([]);
    expect(compiledReset.diagnostics()).toEqual([]);
    expect(compiledCustomA.diagnostics()).toEqual([]);

    const pdfOmitted = compiledOmitted.emitPdf();
    const pptxOmitted = compiledOmitted.emitPptx();
    const pngOmitted = compiledOmitted.emitPng(1, { size: { type: "scale", scale: 1 } });

    // Omitted, explicit editorial defaults, and `null`-reset themes emit byte-identical outputs.
    expect(
      Buffer.compare(Buffer.from(pdfOmitted), Buffer.from(compiledExplicitDefaults.emitPdf())),
    ).toBe(0);
    expect(
      Buffer.compare(Buffer.from(pptxOmitted), Buffer.from(compiledExplicitDefaults.emitPptx())),
    ).toBe(0);
    expect(
      Buffer.compare(
        Buffer.from(pngOmitted),
        Buffer.from(compiledExplicitDefaults.emitPng(1, { size: { type: "scale", scale: 1 } })),
      ),
    ).toBe(0);

    expect(Buffer.compare(Buffer.from(pdfOmitted), Buffer.from(compiledReset.emitPdf()))).toBe(0);
    expect(Buffer.compare(Buffer.from(pptxOmitted), Buffer.from(compiledReset.emitPptx()))).toBe(0);
    expect(
      Buffer.compare(
        Buffer.from(pngOmitted),
        Buffer.from(compiledReset.emitPng(1, { size: { type: "scale", scale: 1 } })),
      ),
    ).toBe(0);

    // Custom lineWidths produces deterministic outputs distinct from the defaults across PDF/PPTX/PNG.
    const pdfCustomA = compiledCustomA.emitPdf();
    const pptxCustomA = compiledCustomA.emitPptx();
    const pngCustomA = compiledCustomA.emitPng(1, { size: { type: "scale", scale: 1 } });

    expect(Buffer.compare(Buffer.from(pdfCustomA), Buffer.from(compiledCustomB.emitPdf()))).toBe(0);
    expect(Buffer.compare(Buffer.from(pptxCustomA), Buffer.from(compiledCustomB.emitPptx()))).toBe(
      0,
    );
    expect(
      Buffer.compare(
        Buffer.from(pngCustomA),
        Buffer.from(compiledCustomB.emitPng(1, { size: { type: "scale", scale: 1 } })),
      ),
    ).toBe(0);

    expect(Buffer.compare(Buffer.from(pdfCustomA), Buffer.from(pdfOmitted))).not.toBe(0);
    expect(Buffer.compare(Buffer.from(pptxCustomA), Buffer.from(pptxOmitted))).not.toBe(0);
    expect(Buffer.compare(Buffer.from(pngCustomA), Buffer.from(pngOmitted))).not.toBe(0);

    // Pass 1 validation rejects non-positive, non-finite, missing subfields, and unknown keys.
    const zeroCompactMuted = extendTheme(explicitDefaultsTheme, {
      chart: { lineWidths: { compact: { muted: 0 } } },
    });
    expectF10Error(
      () => compile(makeLineWidthsE2eDoc(zeroCompactMuted)),
      "INVALID_VALUE",
      'themes["light"].chart.lineWidths.compact.muted',
    );

    const negRegularPrimary = extendTheme(explicitDefaultsTheme, {
      chart: { lineWidths: { regular: { primary: -1.5 } } },
    });
    expectF10Error(
      () => compile(makeLineWidthsE2eDoc(negRegularPrimary)),
      "INVALID_VALUE",
      'themes["light"].chart.lineWidths.regular.primary',
    );

    const rawDocWithLineWidths = (lineWidths: unknown) => ({
      ...makeLineWidthsE2eDoc(baseLight),
      themes: {
        light: {
          ...baseLight,
          chart: {
            ...baseLight.chart,
            lineWidths,
          },
        },
      },
    });

    expectF10Error(
      () =>
        Reflect.apply(compile, undefined, [
          rawDocWithLineWidths({
            regular: { primary: Number.NaN, secondary: 1.4, muted: 0.95 },
            compact: { primary: 1.6, secondary: 1.15, muted: 0.8 },
          }),
        ]),
      "INVALID_VALUE",
      'themes["light"].chart.lineWidths.regular.primary',
    );

    expectF10Error(
      () =>
        Reflect.apply(compile, undefined, [
          rawDocWithLineWidths({
            regular: { primary: 2.0, secondary: 1.4, muted: 0.95 },
            compact: { primary: 1.6, secondary: 1.15, muted: Number.POSITIVE_INFINITY },
          }),
        ]),
      "INVALID_VALUE",
      'themes["light"].chart.lineWidths.compact.muted',
    );

    for (const badRawLineWidths of [
      {
        regular: { primary: 2.0, secondary: 1.4, muted: 0.95 },
      },
      {
        regular: { primary: 2.0, secondary: 1.4 },
        compact: { primary: 1.6, secondary: 1.15, muted: 0.8 },
      },
      {
        regular: { primary: 2.0, secondary: 1.4, muted: 0.95, extra: 1.0 },
        compact: { primary: 1.6, secondary: 1.15, muted: 0.8 },
      },
      {
        regular: { primary: 2.0, secondary: 1.4, muted: 0.95 },
        compact: { primary: 1.6, secondary: 1.15, muted: 0.8 },
        extra: true,
      },
    ]) {
      expectF10Error(
        () => Reflect.apply(compile, undefined, [rawDocWithLineWidths(badRawLineWidths)]),
        "INVALID_JSON",
      );
    }
  });

  it("compiles timelineBars and horizontalBars lollipop charts across light/dark themes, validates invalid combinations, emits deterministic PDF/PPTX/PNG, and reports targets() (Lollipop Scenarios 1 & 5)", () => {
    const light = makeLightTheme();
    const dark = makeDarkTheme(light);

    const buildLollipopDoc = () =>
      document({
        metadata: { title: "Lollipop Style E2E" },
        defaultPageSize: pageSize("16:9", "landscape"),
        themes: { light, dark },
        defaultTheme: "light",
        pages: [
          page(
            { id: "light-lollipops", fill: "canvas" },
            box(
              { padding: 24 },
              grid({ cols: 2, rows: [{ type: "fr", weight: 1 }], colGap: 18 }, [
                gridItem(
                  { col: 0, row: 0 },
                  chart(
                    timelineBars({
                      style: "lollipop",
                      categories: ["FY22", "FY23", "FY24", "FY25E"],
                      values: [120, 0, -35, 180],
                      forecastStart: 3,
                      axisLabel: "Revenue ($M)",
                      valueFmt: "${:,.0f}M",
                      showValues: true,
                      valueLabelPlacement: "outside",
                      marks: [
                        referenceLine(100, { label: "Plan $100M", lineStyle: "dashed" }),
                        callout({ categoryIndex: 3, value: 180, text: "Peak" }),
                      ],
                    }),
                    { id: "tb-lolli" },
                  ),
                ),
                gridItem(
                  { col: 1, row: 0 },
                  chart(
                    horizontalBars({
                      style: "lollipop",
                      colorMode: "bySign",
                      categories: ["North", "Flat", "South"],
                      values: [100, 0, -40],
                      positiveLabel: "Gain",
                      negativeLabel: "Loss",
                      axisLabel: "Delta ($M)",
                      valueFmt: "${:,.0f}M",
                      showValues: true,
                      valueLabelPlacement: "outside",
                    }),
                    { id: "hb-lolli" },
                  ),
                ),
              ]),
            ),
          ),
          page(
            { id: "dark-lollipops", theme: "dark", fill: "canvas" },
            box(
              { padding: 24 },
              grid({ cols: 2, rows: [{ type: "fr", weight: 1 }], colGap: 18 }, [
                gridItem(
                  { col: 0, row: 0 },
                  chart(
                    timelineBars({
                      style: "lollipop",
                      categories: ["Q1", "Q2", "Q3"],
                      values: [0, 50, 95],
                      showValues: false,
                    }),
                    { id: "tb-dark-lolli" },
                  ),
                ),
                gridItem(
                  { col: 1, row: 0 },
                  chart(
                    horizontalBars({
                      style: "lollipop",
                      categories: ["Alpha", "Zero", "Beta"],
                      values: [80, 0, 40],
                      xAxisPosition: "top",
                      showValues: false,
                    }),
                    { id: "hb-dark-lolli" },
                  ),
                ),
              ]),
            ),
          ),
        ],
      });

    using compiledA = compile(buildLollipopDoc());
    using compiledB = compile(buildLollipopDoc());
    expect(compiledA.diagnostics()).toEqual([]);

    // Deterministic PDF, debug PDF, PPTX, and PNG outputs.
    const pdfA = compiledA.emitPdf();
    const pdfB = compiledB.emitPdf();
    expect(pdfHeaderOf(pdfA)).toBe(PDF_HEADER);
    expect(Buffer.compare(Buffer.from(pdfA), Buffer.from(pdfB))).toBe(0);

    const dbgA = compiledA.emitDebugPdf();
    const dbgB = compiledB.emitDebugPdf();
    expect(pdfHeaderOf(dbgA)).toBe(PDF_HEADER);
    expect(Buffer.compare(Buffer.from(dbgA), Buffer.from(dbgB))).toBe(0);

    const pptxA = compiledA.emitPptx();
    const pptxB = compiledB.emitPptx();
    expect(Buffer.compare(Buffer.from(pptxA), Buffer.from(pptxB))).toBe(0);
    const zipEntries = parseZip(pptxA);
    const slide2Xml = zipEntries.readText("ppt/slides/slide2.xml");
    // Slide 2 has 3 vertical dots + 3 horizontal dots (including both val == 0 dots) and no legend = 6 native ellipses.
    const ellipseMatches = slide2Xml.match(/<a:prstGeom prst="ellipse"/g) ?? [];
    expect(ellipseMatches.length).toBe(6);

    const png1A = compiledA.emitPng("light-lollipops", { size: { type: "scale", scale: 1 } });
    const png1B = compiledB.emitPng("light-lollipops", { size: { type: "scale", scale: 1 } });
    expect(Buffer.compare(Buffer.from(png1A), Buffer.from(png1B))).toBe(0);
    const png2A = compiledA.emitPng("dark-lollipops", { size: { type: "scale", scale: 1 } });
    const png2B = compiledB.emitPng("dark-lollipops", { size: { type: "scale", scale: 1 } });
    expect(Buffer.compare(Buffer.from(png2A), Buffer.from(png2B))).toBe(0);

    // targets() reports hasShape: true and positive dot-matching rect for every in-domain bar including val == 0.
    const targets = compiledA.targets();
    for (const [pageIdx, id, zeroIdx] of [
      [1, "tb-dark-lolli", 0],
      [1, "hb-dark-lolli", 1],
    ] as const) {
      const node = targets.pages[pageIdx]?.nodes.find((n) => n.id === id);
      expect(node?.detail?.type).toBe("chart");
      if (node?.detail?.type === "chart") {
        expect(node.detail.targets).toHaveLength(3);
        for (const entry of node.detail.targets) {
          expect(entry.hasShape).toBe(true);
          expect(entry.rect).toBeDefined();
          expect(entry.rect?.width ?? 0).toBeGreaterThanOrEqual(8.5);
          expect(entry.rect?.height ?? 0).toBeGreaterThanOrEqual(8.5);
        }
        const zeroEntry = node.detail.targets[zeroIdx];
        expect(zeroEntry?.hasShape).toBe(true);
        expect(zeroEntry?.hasLabel).toBe(false);
        expect(zeroEntry?.rect?.width).toBeCloseTo(8.75, 1);
        expect(zeroEntry?.rect?.height).toBeCloseTo(8.75, 1);
      }
    }

    // Default omitted style vs explicit style: "bar" produce bit-for-bit identical outputs.
    const barDoc = (explicitBar: boolean) =>
      document({
        defaultPageSize: pageSize("16:9", "landscape"),
        themes: { light },
        defaultTheme: "light",
        pages: [
          page(
            { id: "p1", fill: "canvas" },
            box(
              { padding: 20 },
              grid({ cols: 2, rows: [{ type: "fr", weight: 1 }], colGap: 16 }, [
                gridItem(
                  { col: 0, row: 0 },
                  chart(
                    timelineBars({
                      categories: ["A", "B", "C"],
                      values: [30, 0, 70],
                      ...(explicitBar ? { style: "bar" as const } : {}),
                    }),
                  ),
                ),
                gridItem(
                  { col: 1, row: 0 },
                  chart(
                    horizontalBars({
                      categories: ["X", "Y", "Z"],
                      values: [45, 0, 90],
                      ...(explicitBar ? { style: "bar" as const } : {}),
                    }),
                  ),
                ),
              ]),
            ),
          ),
        ],
      });
    using barOmitted = compile(barDoc(false));
    using barExplicit = compile(barDoc(true));
    expect(
      Buffer.compare(Buffer.from(barOmitted.emitPdf()), Buffer.from(barExplicit.emitPdf())),
    ).toBe(0);
    expect(
      Buffer.compare(Buffer.from(barOmitted.emitPptx()), Buffer.from(barExplicit.emitPptx())),
    ).toBe(0);

    // Scenario 1 error checks via WASM Pass 1:
    // - lollipop + insideCenter / insideEnd -> INVALID_CHART at exact valueLabelPlacement astPath
    // - showValues: false + valueLabelPlacement: "outside" -> INVALID_CHART at valueLabelPlacement
    // - invalid runtime `style` string -> INVALID_JSON
    const wrapSingle = (spec: unknown) => ({
      defaultPageSize: { width: 480, height: 270 },
      themes: { light },
      defaultTheme: "light",
      pages: [{ type: "page", root: { type: "chart", spec } }],
    });

    for (const preset of ["timelineBars", "horizontalBars"] as const) {
      for (const badPlacement of ["insideCenter", "insideEnd"] as const) {
        expectF10Error(
          () =>
            Reflect.apply(compile, undefined, [
              wrapSingle({
                type: preset,
                style: "lollipop",
                categories: ["A", "B"],
                values: [10, 20],
                valueLabelPlacement: badPlacement,
              }),
            ]),
          "INVALID_CHART",
          "pages[0].root.spec.valueLabelPlacement",
        );
      }

      expectF10Error(
        () =>
          Reflect.apply(compile, undefined, [
            wrapSingle({
              type: preset,
              style: "lollipop",
              categories: ["A", "B"],
              values: [10, 20],
              showValues: false,
              valueLabelPlacement: "outside",
            }),
          ]),
        "INVALID_CHART",
        "pages[0].root.spec.valueLabelPlacement",
      );

      expectF10Error(
        () =>
          Reflect.apply(compile, undefined, [
            wrapSingle({
              type: preset,
              style: "dumbbell",
              categories: ["A", "B"],
              values: [10, 20],
            }),
          ]),
        "INVALID_JSON",
      );
    }
  });
});
