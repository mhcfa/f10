import { existsSync, readFileSync } from "node:fs";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";

import { beforeAll, describe, expect, it } from "vitest";

import {
  assetBytes,
  barSeries,
  box,
  bridgeDelta,
  bridgeTotal,
  bubble,
  builtDocument,
  bus,
  busBranch,
  callout,
  chart,
  connectorLabel,
  diagram,
  discMarker,
  document,
  donut,
  edge,
  flex,
  footballField,
  fr,
  grid,
  gridItem,
  groupedBars,
  groupedHorizontalBars,
  groupedTreemap,
  growthArrow,
  hRule,
  horizontalBars,
  image,
  layer,
  layerItem,
  lineSeries,
  list,
  listItem,
  multiScenarioLines,
  page,
  pie,
  port,
  pt,
  referenceLine,
  row,
  sankey,
  sankeyLink,
  sankeyNode,
  sankeyStage,
  scatter,
  solidBorder,
  stack,
  stackedArea,
  stackedHorizontalBars,
  stackedTimelineBars,
  table,
  tableCell,
  tableColumn,
  tableHeaderRow,
  tableRow,
  text,
  theme,
  timelineBars,
  treemap,
  varianceBridge,
  xReferenceLine,
  xyLineSeries,
  xyLines,
  yBand,
} from "../../src/index.js";
import { compile, initNode } from "../../src/node/index.js";
import { auditVideoTimeline } from "../../src/video/audit.js";
import * as videoBarrel from "../../src/video/index.js";
import { beat, scene, storyboard, target } from "../../src/video/index.js";
import { openRasterSession } from "../../src/video/runtime.js";
import { solveVideoTimeline } from "../../src/video/timeline/index.js";

const REPO_ROOT = resolve(dirname(fileURLToPath(import.meta.url)), "../../..");
const DIST_DIR = resolve(REPO_ROOT, "dist");

const VALID_PNG_1X1 = new Uint8Array([
  137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 1, 0, 0, 0, 1, 8, 2, 0, 0,
  0, 144, 119, 83, 222, 0, 0, 0, 12, 73, 68, 65, 84, 120, 156, 99, 144, 240, 152, 0, 0, 1, 108, 0,
  241, 91, 53, 52, 97, 0, 0, 0, 0, 73, 69, 78, 68, 174, 66, 96, 130,
]);

function buildIntegrationDoc() {
  const lightTheme = theme({
    colors: {
      bg: "#FFFFFF",
      surface: "#F3F4F6",
      ink: "#111827",
      muted: "#6B7280",
      border: "#D1D5DB",
      accent: "#0F766E",
      accent2: "#2563EB",
      neg: "#DC2626",
    },
    fonts: {
      sans: ["Instrument Sans"],
      mono: ["JetBrains Mono"],
    },
    textStyles: {
      title: { fontRole: "sans", size: 22, weight: 700, leading: 26, color: "ink" },
      body: { fontRole: "sans", size: 11, weight: 400, leading: 15, color: "ink" },
      small: { fontRole: "sans", size: 9, weight: 500, leading: 12, color: "muted" },
      caption: { fontRole: "sans", size: 11, weight: 500, leading: 14, color: "bg" },
    },
    tableStyles: {
      clean: {
        headerTextStyle: "small",
        textStyle: "body",
        headerFill: "surface",
        cellPadding: 6,
      },
    },
    chart: {
      fontRole: "sans",
      series: ["accent", "accent2", "muted"],
      actualColor: "accent",
      forecastColor: "accent2",
      positiveColor: "accent",
      negativeColor: "neg",
      mutedBarColor: "muted",
      axisColor: "ink",
      gridColor: "border",
      labelColor: "ink",
      mutedLabelColor: "muted",
      forecastZoneFill: "surface",
      legendCardFill: "bg",
      legendCardBorder: "border",
      calloutFill: "surface",
      referenceLineColor: "muted",
      markerHaloColor: "bg",
      compactThresholds: { narrowWidth: 260, shortHeight: 150 },
      minPlotSize: { width: 80, height: 50 },
      typography: {
        regular: { tickSize: 8.5, axisLabelSize: 9, valueSize: 8.5, legendSize: 8.5 },
        compact: { tickSize: 7, axisLabelSize: 7.5, valueSize: 7, legendSize: 7 },
      },
    },
  });

  const spec = document({
    defaultPageSize: { width: 960, height: 540 },
    themes: { light: lightTheme },
    defaultTheme: "light",
    pages: [
      page(
        { id: "overview", fill: "bg" },
        box(
          { padding: 24 },
          stack({ gap: 12 }, [
            row({ gap: 12, valign: "center" }, [
              flex(1, text("title", "FY26 Performance Overview", { id: "title" })),
              box(
                { id: "badge", padding: [4, 10], fill: "surface", radius: 4 },
                text("small", "Q4 Final"),
              ),
              box(
                { id: "photo-frame", width: 48, height: 28 },
                image("photo", { id: "photo", fit: "cover" }),
              ),
            ]),
            hRule({ id: "divider", color: "border", weight: 1 }),
            flex(
              1,
              grid({ columns: [fr(1), fr(1)], rows: [fr(1), fr(1)], gap: 12 }, [
                gridItem(
                  { col: 0, row: 0 },
                  box(
                    { id: "panel-vbars", padding: 8, fill: "surface", radius: 4 },
                    chart(
                      timelineBars({
                        categories: ["Q1", "Q2", "Q3", "Q4"],
                        values: [100, 120, 140, 175],
                        marks: [
                          growthArrow({
                            startIndex: 0,
                            startValue: 100,
                            endIndex: 3,
                            endValue: 175,
                            label: "+75%",
                          }),
                          callout({
                            categoryIndex: 3,
                            value: 175,
                            text: "Peak Q4",
                          }),
                        ],
                      }),
                      { id: "vbars" },
                    ),
                  ),
                ),
                gridItem(
                  { col: 1, row: 0 },
                  box(
                    { id: "panel-hbars", padding: 8, fill: "surface", radius: 4 },
                    chart(
                      horizontalBars({
                        categories: ["North", "South", "EMEA"],
                        values: [64, 48, 36],
                      }),
                      { id: "hbars" },
                    ),
                  ),
                ),
                gridItem(
                  { col: 0, row: 1 },
                  box(
                    { id: "panel-bridge", padding: 8, fill: "surface", radius: 4 },
                    chart(
                      varianceBridge({
                        steps: [
                          bridgeTotal("FY25", 100),
                          bridgeDelta("Volume", 45),
                          bridgeDelta("FX", -10),
                          bridgeTotal("FY26", 135),
                        ],
                      }),
                      { id: "bridge" },
                    ),
                  ),
                ),
                gridItem(
                  { col: 1, row: 1 },
                  box(
                    { id: "panel-lines", padding: 8, fill: "surface", radius: 4 },
                    chart(
                      multiScenarioLines({
                        categories: ["2024", "2025", "2026"],
                        series: [
                          lineSeries("Base", [100, 120, 145]),
                          lineSeries("Upside", [100, 130, 170]),
                        ],
                      }),
                      { id: "lines" },
                    ),
                  ),
                ),
              ]),
            ),
            box(
              {
                id: "cap-slot",
                width: 912,
                height: 36,
                fill: "ink",
                padding: [6, 12],
                radius: 4,
                align: "stretch",
                valign: "center",
              },
              text("caption", "", { align: "center" }),
            ),
          ]),
        ),
      ),
      page(
        { id: "details", fill: "bg" },
        box(
          { padding: 24 },
          stack({ gap: 16 }, [
            text("title", "Operational Breakdown", { id: "details-title" }),
            flex(
              1,
              row({ gap: 16 }, [
                flex(
                  1,
                  stack({ gap: 12 }, [
                    table({
                      id: "tbl",
                      tableStyle: "clean",
                      columns: [tableColumn(fr(2)), tableColumn(fr(1), { align: "end" })],
                      headers: [tableHeaderRow(["Metric", "FY26E"])],
                      rows: [
                        tableRow([tableCell("Revenue"), tableCell("$175M")]),
                        tableRow([tableCell("Gross Margin"), tableCell("68.4%")]),
                        tableRow([tableCell("EBITDA"), tableCell("$48M")], { kind: "total" }),
                      ],
                    }),
                    list(
                      {
                        id: "lst",
                        textStyle: "body",
                        marker: discMarker(4),
                        indent: 12,
                        subIndent: 12,
                        itemGap: 4,
                      },
                      [
                        listItem("Enterprise expansion", [listItem("Net retention 118%")]),
                        listItem("Operating leverage"),
                      ],
                    ),
                  ]),
                ),
                flex(
                  1,
                  diagram(
                    {
                      id: "diag",
                      connectors: [
                        edge({
                          from: port("ingest", "bottom"),
                          to: port("hub", "top"),
                          stroke: { weight: 1.5, color: "accent" },
                          endArrow: "triangle",
                          labels: [
                            connectorLabel({}, text("small", "JSON IR", { id: "lbl-edge" })),
                          ],
                        }),
                        bus({
                          from: port("hub", "bottom"),
                          stroke: { weight: 1.5, color: "accent2" },
                          endArrow: "triangle",
                          branches: [busBranch(port("pdf", "top")), busBranch(port("mp4", "top"))],
                        }),
                      ],
                    },
                    box(
                      { padding: 12, fill: "surface", radius: 6 },
                      stack({ gap: 36, align: "center" }, [
                        box(
                          {
                            id: "node-ingest",
                            anchor: "ingest",
                            padding: 8,
                            fill: "bg",
                            stroke: { weight: 1, color: "border" },
                            radius: 4,
                          },
                          text("body", "Ingest"),
                        ),
                        box(
                          {
                            id: "node-hub",
                            anchor: "hub",
                            padding: 8,
                            fill: "bg",
                            stroke: { weight: 1, color: "border" },
                            radius: 4,
                          },
                          text("body", "Core Engine"),
                        ),
                        row({ gap: 24 }, [
                          box(
                            {
                              id: "node-pdf",
                              anchor: "pdf",
                              padding: 8,
                              fill: "bg",
                              stroke: { weight: 1, color: "border" },
                              radius: 4,
                            },
                            text("body", "PDF"),
                          ),
                          box(
                            {
                              id: "node-mp4",
                              anchor: "mp4",
                              padding: 8,
                              fill: "bg",
                              stroke: { weight: 1, color: "border" },
                              radius: 4,
                            },
                            text("body", "MP4"),
                          ),
                        ]),
                      ]),
                    ),
                  ),
                ),
              ]),
            ),
            box(
              {
                id: "cap-slot",
                width: 912,
                height: 36,
                fill: "ink",
                padding: [6, 12],
                radius: 4,
                align: "stretch",
                valign: "center",
              },
              text("caption", "", { align: "center" }),
            ),
          ]),
        ),
      ),
      page(
        { id: "closing", fill: "bg" },
        box({ padding: 40 }, text("title", "Thank You", { id: "closing-title" })),
      ),
    ],
  });

  return builtDocument({
    spec,
    assets: {
      photo: assetBytes(VALID_PNG_1X1),
    },
  });
}

function collectTransitiveImports(entryFile: string): ReadonlySet<string> {
  const visited = new Set<string>();
  const queue: string[] = [entryFile];
  const importRe = /(?:import|export)\s+(?:[^'"]*?\s+from\s+)?["']([^"']+)["']/g;

  while (queue.length > 0) {
    const file = queue.pop();
    if (file === undefined || visited.has(file)) {
      continue;
    }
    visited.add(file);
    const content = readFileSync(file, "utf8");
    for (const match of content.matchAll(importRe)) {
      const spec = match[1];
      if (spec === undefined) {
        continue;
      }
      expect(spec.startsWith("node:")).toBe(false);
      expect(spec.includes("/node/")).toBe(false);
      if (spec.startsWith(".")) {
        const resolved = resolve(dirname(file), spec);
        if (existsSync(resolved)) {
          queue.push(resolved);
        }
      }
    }
  }
  return visited;
}

function measureColorInk(
  rgba: Uint8Array,
  width: number,
  height: number,
  xStart: number,
  xEnd: number,
  channelFn: (r: number, g: number, b: number) => number,
): number {
  let total = 0;
  for (let y = 0; y < height; y += 1) {
    for (let x = xStart; x < xEnd; x += 1) {
      const idx = (y * width + x) * 4;
      const r = rgba[idx] ?? 255;
      const g = rgba[idx + 1] ?? 255;
      const b = rgba[idx + 2] ?? 255;
      total += channelFn(r, g, b);
    }
  }
  return total;
}

function redExcess(r: number, g: number, b: number): number {
  return r > g + 10 && r > b + 10 ? r - Math.max(g, b) : 0;
}

function tealExcess(r: number, g: number, b: number): number {
  return g > r + 10 && b > r + 10 ? Math.min(g, b) - r : 0;
}

function greenExcess(r: number, g: number, b: number): number {
  return g > r + 10 && g > b + 10 ? g - Math.max(r, b) : 0;
}

function isStrongRedPixel(r: number, g: number, b: number): boolean {
  return r > 180 && g < 100 && b < 100;
}

function isStrongGreenPixel(r: number, g: number, b: number): boolean {
  return g > 130 && r < 90 && b < 110;
}

function expectSingleDim25(
  actual: readonly [number, number, number],
  rest: readonly [number, number, number],
  label: string,
): void {
  for (let c = 0; c < 3; c += 1) {
    const restCh = rest[c] ?? 255;
    const expectedOnce = Math.round(255 * 0.75 + restCh * 0.25);
    const doubleDim = Math.round(255 * (1 - 0.0625) + restCh * 0.0625);
    expect(Math.abs((actual[c] ?? 0) - expectedOnce), `${label} ch ${c}`).toBeLessThanOrEqual(2);
    if (Math.abs(expectedOnce - doubleDim) > 10) {
      expect(Math.abs((actual[c] ?? 0) - doubleDim), `${label} not double-dimmed`).toBeGreaterThan(
        8,
      );
    }
  }
}

describe("end-to-end WASM openRasterSession integration + browser isolation", () => {
  beforeAll(() => {
    initNode();
  });

  it("audits, solves, and renders every FrameRun across all 7 actions + page spotlight + fade/slide transitions with zero WASM errors and byte-identical resting frames", () => {
    using compiled = compile(buildIntegrationDoc());
    expect(compiled.hasErrors()).toBe(false);

    const targets = compiled.targets();
    const video = { widthPx: 480, heightPx: 270, fps: 10 };

    const sb = storyboard({
      defaults: { releaseDurationSec: 0.2 },
      scenes: [
        scene({
          pageId: "overview",
          transition: { type: "fade", durationSec: 0.3 },
          beats: [
            {
              id: "ov-1",
              caption: "FY26 revenue accelerated across all four quarters.",
              durationSec: 0.6,
              pauseAfter: 0.2,
              actions: [
                { effect: "reveal", target: target.node("title"), durationSec: 0.4 },
                { effect: "reveal", target: target.node("badge"), from: "none", durationSec: 0.3 },
                { effect: "reveal", target: target.node("panel-hbars"), durationSec: 0.3 },
                { effect: "draw", target: target.node("divider"), durationSec: 0.3 },
                {
                  effect: "revealChart",
                  target: target.node("vbars"),
                  durationSec: 0.3,
                  staggerSec: 0.04,
                },
                {
                  effect: "revealChart",
                  target: target.node("hbars"),
                  durationSec: 0.3,
                  staggerSec: 0.04,
                },
                {
                  effect: "revealChart",
                  target: target.node("bridge"),
                  durationSec: 0.3,
                  staggerSec: 0.04,
                },
                {
                  effect: "draw",
                  target: target.node("lines"),
                  durationSec: 0.3,
                  staggerSec: 0.05,
                },
                { effect: "reveal", target: target.node("photo"), from: "none", durationSec: 0.3 },
              ],
            },
            {
              id: "ov-2",
              caption: "Q1 laid the foundation before Q4 surged 75%.",
              durationSec: 0.5,
              pauseAfter: 0.2,
              actions: [
                {
                  effect: "draw",
                  target: target.mark("vbars", { kind: "growthArrow" }),
                  durationSec: 0.3,
                },
                {
                  effect: "draw",
                  target: target.mark("vbars", { kind: "callout" }),
                  durationSec: 0.3,
                },
                {
                  effect: "highlight",
                  target: target.bar("vbars", "Q1"),
                  dimOpacity: 0.25,
                },
              ],
            },
            {
              id: "ov-3",
              caption: "Q4 finished at peak momentum.",
              durationSec: 0.5,
              pauseAfter: 0.5,
              actions: [
                {
                  effect: "highlight",
                  target: target.bar("vbars", "Q4"),
                  dimOpacity: 0.25,
                },
                {
                  effect: "emphasisBox",
                  target: target.node("panel-vbars"),
                },
              ],
            },
          ],
        }),
        scene({
          pageId: "details",
          transition: { type: "slide", direction: "left", durationSec: 0.3 },
          beats: [
            {
              id: "det-1",
              caption: "Margin expansion flows straight through our core architecture.",
              durationSec: 0.6,
              pauseAfter: 0.2,
              actions: [
                { effect: "reveal", target: target.node("details-title"), durationSec: 0.3 },
                {
                  effect: "revealRows",
                  target: target.node("tbl"),
                  durationSec: 0.25,
                  staggerSec: 0.05,
                },
                {
                  effect: "revealRows",
                  target: target.node("lst"),
                  durationSec: 0.25,
                  staggerSec: 0.05,
                },
                {
                  effect: "draw",
                  target: target.node("diag"),
                  durationSec: 0.3,
                  staggerSec: 0.05,
                },
                {
                  effect: "highlight",
                  target: target.tableBodyRow("tbl", "Revenue"),
                },
              ],
            },
            {
              id: "det-2",
              caption: "EBITDA reached $48M with unified MP4 output.",
              durationSec: 0.5,
              pauseAfter: 0.5,
              actions: [
                {
                  effect: "highlight",
                  target: target.tableBodyRow("tbl", "EBITDA"),
                },
                {
                  effect: "highlight",
                  target: target.diagramBusBranch("diag", { fromAnchor: "hub" }, "mp4"),
                },
                {
                  effect: "emphasisBox",
                  rect: { x: 20, y: 20, width: 200, height: 40 },
                },
              ],
            },
          ],
        }),
        scene({
          pageId: "closing",
          beats: [
            {
              id: "close-1",
              durationSec: 0.5,
              pauseAfter: 0.5,
              actions: [
                { effect: "reveal", target: target.node("closing-title"), durationSec: 0.2 },
              ],
            },
          ],
        }),
      ],
    });

    // 1. Temporal audit
    const auditReport = auditVideoTimeline({
      storyboard: sb,
      targets,
      video,
    });
    expect(auditReport.hasErrors).toBe(false);

    // 2. Solve full CFR timeline
    const timeline = solveVideoTimeline({ storyboard: sb, targets, video });
    expect(timeline.totalFrames).toBeGreaterThan(0);
    expect(timeline.uniqueRenderUnits).toBeLessThan(timeline.totalFrames);

    // 3. Render EVERY unique FrameRun through real WASM openRasterSession
    using session = openRasterSession(compiled, {
      size: { type: "canvas", width: video.widthPx, height: video.heightPx },
    });

    let transitionCount = 0;
    let restingMatched = false;
    const rawRestingClosing = session.renderFrame("closing");

    for (const run of timeline.renderPlan) {
      if (run.unit.type === "frame") {
        const rendered = session.renderFrame(run.unit.page, run.unit.state);
        expect(rendered.width).toBe(video.widthPx);
        expect(rendered.height).toBe(video.heightPx);
        expect(rendered.data.byteLength).toBe(video.widthPx * video.heightPx * 4);

        // Resting frame on "closing" scene (after reveal completed) MUST be exact `{}` and byte-identical!
        if (run.unit.pageId === "closing" && Object.keys(run.unit.state).length === 0) {
          expect(rendered.data).toEqual(rawRestingClosing.data);
          restingMatched = true;
        }
      } else {
        const rendered = session.renderTransition(
          run.unit.fromPage,
          run.unit.toPage,
          run.unit.transition,
        );
        expect(rendered.width).toBe(video.widthPx);
        expect(rendered.height).toBe(video.heightPx);
        expect(rendered.data.byteLength).toBe(video.widthPx * video.heightPx * 4);
        transitionCount += 1;
      }
    }

    expect(transitionCount).toBeGreaterThanOrEqual(6);
    expect(restingMatched).toBe(true);
  }, 15_000);

  it("enforces the 5-tier chart overwrite lattice in real WASM RasterSession pixels (stacked revealChart + reveal during highlight)", () => {
    const latticeTheme = theme({
      colors: {
        bg: "#FFFFFF",
        ink: "#111827",
        muted: "#6B7280",
        border: "#D1D5DB",
        teal: "#0F766E",
        red: "#DC2626",
        blue: "#2563EB",
        green: "#16A34A",
      },
      fonts: {
        sans: ["Instrument Sans"],
      },
      textStyles: {
        body: { fontRole: "sans", size: 10, weight: 400, leading: 14, color: "ink" },
      },
      tableStyles: {},
      chart: {
        fontRole: "sans",
        series: ["teal", "red", "blue"],
        actualColor: "teal",
        forecastColor: "blue",
        positiveColor: "teal",
        negativeColor: "red",
        mutedBarColor: "muted",
        axisColor: "ink",
        gridColor: "border",
        labelColor: "ink",
        mutedLabelColor: "muted",
        forecastZoneFill: "bg",
        legendCardFill: "bg",
        legendCardBorder: "border",
        calloutFill: "bg",
        referenceLineColor: "muted",
        markerHaloColor: "bg",
        compactThresholds: { narrowWidth: 200, shortHeight: 120 },
        minPlotSize: { width: 80, height: 50 },
        typography: {
          regular: { tickSize: 8, axisLabelSize: 9, valueSize: 8, legendSize: 8 },
          compact: { tickSize: 7, axisLabelSize: 7.5, valueSize: 7, legendSize: 7 },
        },
      },
    });

    const labeledTheme = theme({
      colors: {
        bg: "#FFFFFF",
        ink: "#111827",
        muted: "#6B7280",
        border: "#D1D5DB",
        teal: "#0F766E",
        red: "#DC2626",
        blue: "#2563EB",
        green: "#16A34A",
      },
      fonts: {
        sans: ["Instrument Sans"],
      },
      textStyles: {
        body: { fontRole: "sans", size: 10, weight: 400, leading: 14, color: "ink" },
      },
      tableStyles: {},
      chart: {
        fontRole: "sans",
        series: ["red", "blue"],
        actualColor: "red",
        forecastColor: "blue",
        positiveColor: "red",
        negativeColor: "blue",
        mutedBarColor: "muted",
        axisColor: "border",
        gridColor: "border",
        labelColor: "green",
        mutedLabelColor: "muted",
        forecastZoneFill: "bg",
        legendCardFill: "bg",
        legendCardBorder: "border",
        calloutFill: "bg",
        referenceLineColor: "muted",
        markerHaloColor: "bg",
        compactThresholds: { narrowWidth: 200, shortHeight: 120 },
        minPlotSize: { width: 80, height: 50 },
        typography: {
          regular: { tickSize: 8, axisLabelSize: 9, valueSize: 10, legendSize: 8 },
          compact: { tickSize: 7, axisLabelSize: 7.5, valueSize: 8, legendSize: 7 },
        },
      },
    });

    const spec = document({
      defaultPageSize: { width: 480, height: 270 },
      themes: { light: latticeTheme, labeled: labeledTheme },
      defaultTheme: "light",
      pages: [
        // Page 1: stackedTimelineBars with distinct teal (Series 0) and bright red (Series 1), no legend/totals
        page(
          { id: "stacked-page", fill: "bg" },
          box(
            { padding: 16 },
            chart(
              stackedTimelineBars({
                categories: ["Q1", "Q2"],
                series: [
                  barSeries("Core", [50, 50], { color: "teal" }),
                  barSeries("Cloud", [50, 50], { color: "red" }),
                ],
                showTotals: false,
                segmentLabels: "none",
                legendLoc: "none",
              }),
              { id: "sbars" },
            ),
          ),
        ),
        // Page 2: single timelineBars with 2 teal bars
        page(
          { id: "bars-page", fill: "bg" },
          box(
            { padding: 16 },
            chart(
              timelineBars({
                categories: ["Q1", "Q2"],
                values: [100, 100],
                showValues: false,
              }),
              { id: "vbars" },
            ),
          ),
        ),
        // Page 3: groupedBars with bright red Series 0 and blue Series 1, no legend/value labels
        page(
          { id: "grouped-page", fill: "bg" },
          box(
            { padding: 16 },
            chart(
              groupedBars({
                categories: ["Q1", "Q2"],
                series: [
                  barSeries("Actual", [100, 100], { color: "red" }),
                  barSeries("Plan", [100, 100], { color: "blue" }),
                ],
                showValues: false,
                legendLoc: "none",
              }),
              { id: "gbars" },
            ),
          ),
        ),
        // Page 4: groupedBars with green value labels (`showValues: true`) on neutral axes/ticks
        page(
          { id: "grouped-labeled-page", fill: "bg", theme: "labeled" },
          box(
            { padding: 16 },
            chart(
              groupedBars({
                categories: ["Q1", "Q2"],
                series: [
                  barSeries("Actual", [100, 100], { color: "red" }),
                  barSeries("Plan", [100, 100], { color: "blue" }),
                ],
                showValues: true,
                legendLoc: "none",
              }),
              { id: "gbars-lbl" },
            ),
          ),
        ),
        // Page 5: stackedTimelineBars with fitted inside segment labels (`segmentLabels: "fit"`)
        page(
          { id: "stacked-labeled-page", fill: "bg" },
          box(
            { padding: 16 },
            chart(
              stackedTimelineBars({
                categories: ["Q1", "Q2"],
                series: [
                  barSeries("Core", [50, 50], { color: "teal" }),
                  barSeries("Cloud", [50, 50], { color: "red" }),
                ],
                showTotals: true,
                segmentLabels: "fit",
                legendLoc: "none",
              }),
              { id: "sbars-lbl" },
            ),
          ),
        ),
      ],
    });

    using compiled = compile(builtDocument({ spec }));
    expect(compiled.hasErrors()).toBe(false);
    const targets = compiled.targets();
    const video = { widthPx: 480, heightPx: 270, fps: 10 };
    using session = openRasterSession(compiled, {
      size: { type: "canvas", width: video.widthPx, height: video.heightPx },
    });

    // Case 1: highlight(stackCategory 0) during revealChart(order: "series") while Series 1 is un-entered
    const sbStacked = storyboard({
      scenes: [
        scene({
          pageId: "stacked-page",
          beats: [
            {
              durationSec: 2.0,
              pauseAfter: 0,
              actions: [
                {
                  effect: "revealChart",
                  target: target.node("sbars"),
                  order: "series",
                  staggerSec: 1.0,
                  durationSec: 0.5,
                },
                {
                  effect: "highlight",
                  target: target.stackCategory("sbars", 0),
                  dimOpacity: 0.25,
                  delaySec: 0.5,
                  until: "sceneEnd",
                },
              ],
            },
          ],
        }),
      ],
    });
    const tlStacked = solveVideoTimeline({ storyboard: sbStacked, targets, video });
    const unitUnentered = tlStacked.stateAt(8); // t = 0.8s: Series 1 un-entered (< 1.0s), stackCategory 0 highlighted
    const unitEntered = tlStacked.stateAt(18); // t = 1.8s: Series 1 fully entered
    expect(unitUnentered.type).toBe("frame");
    expect(unitEntered.type).toBe("frame");
    if (unitUnentered.type === "frame" && unitEntered.type === "frame") {
      const frameUnentered = session.renderFrame(unitUnentered.page, unitUnentered.state);
      const frameEntered = session.renderFrame(unitEntered.page, unitEntered.state);
      const redWhileUnentered = measureColorInk(
        frameUnentered.data,
        video.widthPx,
        video.heightPx,
        0,
        video.widthPx,
        redExcess,
      );
      const redAfterEntered = measureColorInk(
        frameEntered.data,
        video.widthPx,
        video.heightPx,
        0,
        video.widthPx,
        redExcess,
      );
      // Zero un-entered Series 1 red pixels may leak through Tier 2 stackCategory(0)!
      expect(redWhileUnentered).toBe(0);
      expect(redAfterEntered).toBeGreaterThan(50_000);
    }

    // Case 2: reveal(bar 1) during active highlight(bar 0) never flashes above dimOpacity (0.25)
    const sbReveal = storyboard({
      scenes: [
        scene({
          pageId: "bars-page",
          beats: [
            {
              durationSec: 2.0,
              pauseAfter: 0,
              actions: [
                {
                  effect: "highlight",
                  target: target.bar("vbars", 0),
                  dimOpacity: 0.25,
                  until: "sceneEnd",
                },
                {
                  effect: "reveal",
                  target: target.bar("vbars", 1),
                  from: "none",
                  delaySec: 0.2,
                  durationSec: 0.8,
                },
              ],
            },
          ],
        }),
      ],
    });
    const tlReveal = solveVideoTimeline({ storyboard: sbReveal, targets, video });
    const revBefore = tlReveal.stateAt(0); // t = 0.0s (bar 1 opacity 0)
    const revMid = tlReveal.stateAt(4); // t = 0.4s (u = 0.25, e * 0.25 ~= 0.145 < 0.25)
    const revSettled = tlReveal.stateAt(15); // t = 1.5s (bar 1 settled at dimOpacity 0.25)
    if (revBefore.type === "frame" && revMid.type === "frame" && revSettled.type === "frame") {
      const fBefore = session.renderFrame(revBefore.page, revBefore.state);
      const fMid = session.renderFrame(revMid.page, revMid.state);
      const fSettled = session.renderFrame(revSettled.page, revSettled.state);
      const midX = Math.floor(video.widthPx / 2);
      const inkBefore = measureColorInk(
        fBefore.data,
        video.widthPx,
        video.heightPx,
        midX,
        video.widthPx,
        tealExcess,
      );
      const inkMid = measureColorInk(
        fMid.data,
        video.widthPx,
        video.heightPx,
        midX,
        video.widthPx,
        tealExcess,
      );
      const inkSettled = measureColorInk(
        fSettled.data,
        video.widthPx,
        video.heightPx,
        midX,
        video.widthPx,
        tealExcess,
      );
      expect(inkBefore).toBe(0);
      expect(inkMid).toBeGreaterThan(0);
      expect(inkMid).toBeLessThan(inkSettled);
    }

    // Case 3: reveal(series 0) during highlight(groupedBar(0, 0)):
    // spotlighted leaf stays modulated by entering ancestor (never pops to 1.0), sibling never exceeds dimOpacity!
    const sbGrouped = storyboard({
      scenes: [
        scene({
          pageId: "grouped-page",
          beats: [
            {
              durationSec: 2.0,
              pauseAfter: 0,
              actions: [
                {
                  effect: "highlight",
                  target: target.groupedBar("gbars", { category: 0, series: 0 }),
                  dimOpacity: 0.25,
                  until: "sceneEnd",
                },
                {
                  effect: "reveal",
                  target: target.series("gbars", 0),
                  from: "none",
                  delaySec: 0.2,
                  durationSec: 0.8,
                },
              ],
            },
          ],
        }),
      ],
    });
    const tlGrouped = solveVideoTimeline({ storyboard: sbGrouped, targets, video });
    const gBefore = tlGrouped.stateAt(0);
    const gMid = tlGrouped.stateAt(3); // t = 0.3s (u = 0.125, e ~= 0.330)
    const gSettled = tlGrouped.stateAt(15); // t = 1.5s
    if (gBefore.type === "frame" && gMid.type === "frame" && gSettled.type === "frame") {
      const fBefore = session.renderFrame(gBefore.page, gBefore.state);
      const fMid = session.renderFrame(gMid.page, gMid.state);
      const fSettled = session.renderFrame(gSettled.page, gSettled.state);
      const midX = Math.floor(video.widthPx / 2);

      // Left half: spotlighted leaf groupedBar(0, 0) (red Series 0)
      const leftBefore = measureColorInk(
        fBefore.data,
        video.widthPx,
        video.heightPx,
        0,
        midX,
        redExcess,
      );
      const leftMid = measureColorInk(fMid.data, video.widthPx, video.heightPx, 0, midX, redExcess);
      const leftSettled = measureColorInk(
        fSettled.data,
        video.widthPx,
        video.heightPx,
        0,
        midX,
        redExcess,
      );
      expect(leftBefore).toBe(0);
      expect(leftMid).toBeGreaterThan(0);
      expect(leftMid).toBeLessThan(leftSettled * 0.6);

      // Right half: un-spotlighted sibling groupedBar(1, 0) (red Series 0)
      const rightBefore = measureColorInk(
        fBefore.data,
        video.widthPx,
        video.heightPx,
        midX,
        video.widthPx,
        redExcess,
      );
      const rightMid = measureColorInk(
        fMid.data,
        video.widthPx,
        video.heightPx,
        midX,
        video.widthPx,
        redExcess,
      );
      const rightSettled = measureColorInk(
        fSettled.data,
        video.widthPx,
        video.heightPx,
        midX,
        video.widthPx,
        redExcess,
      );
      expect(rightBefore).toBe(0);
      expect(rightMid).toBeGreaterThan(0);
      expect(rightMid).toBeLessThan(rightSettled);
    }

    // Case 4 (Pass 2): revealChart(order: "series", durationSec: 0.8) + highlight(groupedBar(0, 0), dimOpacity: 0.25)
    // on groupedBars (`showValues: true`): zero premature green label pixels at u < 0.6!
    const sbGrowLabels = storyboard({
      scenes: [
        scene({
          pageId: "grouped-labeled-page",
          beats: [
            {
              durationSec: 2.0,
              pauseAfter: 0,
              actions: [
                {
                  effect: "revealChart",
                  target: target.node("gbars-lbl"),
                  order: "series",
                  durationSec: 0.8,
                  staggerSec: 0.2,
                },
                {
                  effect: "highlight",
                  target: target.groupedBar("gbars-lbl", { category: 0, series: 0 }),
                  dimOpacity: 0.25,
                  until: "sceneEnd",
                },
              ],
            },
          ],
        }),
      ],
    });
    const tlGrowLabels = solveVideoTimeline({ storyboard: sbGrowLabels, targets, video });
    const glEarly = tlGrowLabels.stateAt(2); // t = 0.2s (u = 0.25 < 0.6)
    const glLate = tlGrowLabels.stateAt(6); // t = 0.6s (u = 0.75, lateFade = 0.375)
    const glSettled = tlGrowLabels.stateAt(15); // t = 1.5s
    expect(glEarly.type).toBe("frame");
    expect(glLate.type).toBe("frame");
    expect(glSettled.type).toBe("frame");
    if (glEarly.type === "frame" && glLate.type === "frame" && glSettled.type === "frame") {
      // Verify exact solver states render cleanly, and measure data-only green label pixels by
      // masking ChartRole::Chrome (which owns X-axis category ticks) without altering data overrides.
      session.renderFrame(glEarly.page, glEarly.state);
      session.renderFrame(glLate.page, glLate.state);
      session.renderFrame(glSettled.page, glSettled.state);
      const maskChrome = (state: typeof glEarly.state) => ({
        ...state,
        overrides: [
          ...(state.overrides ?? []),
          {
            target: { type: "chartRole" as const, id: "gbars-lbl", role: "chrome" as const },
            opacity: 0,
          },
        ],
      });
      const fEarly = session.renderFrame(glEarly.page, maskChrome(glEarly.state));
      const fLate = session.renderFrame(glLate.page, maskChrome(glLate.state));
      const fSettled = session.renderFrame(glSettled.page, maskChrome(glSettled.state));
      const midX = Math.floor(video.widthPx / 2);

      const greenEarly = measureColorInk(
        fEarly.data,
        video.widthPx,
        video.heightPx,
        0,
        video.widthPx,
        greenExcess,
      );
      const greenLateLeft = measureColorInk(
        fLate.data,
        video.widthPx,
        video.heightPx,
        0,
        midX,
        greenExcess,
      );
      const greenSettledLeft = measureColorInk(
        fSettled.data,
        video.widthPx,
        video.heightPx,
        0,
        midX,
        greenExcess,
      );
      expect(greenEarly).toBe(0);
      expect(greenSettledLeft).toBeGreaterThan(1_000);
      expect(greenLateLeft).toBeGreaterThan(0);
      expect(greenLateLeft).toBeLessThan(greenSettledLeft);
    }

    // Case 5 (Pass 2): reveal(series(0), part: "shape", delaySec: 0.5) + highlight(groupedBar(0, 0)):
    // zero un-entered red bar pixel leak at t = 0.2s, smooth mid-entrance fade at t = 0.7s!
    const sbPartReveal = storyboard({
      scenes: [
        scene({
          pageId: "grouped-page",
          beats: [
            {
              durationSec: 2.0,
              pauseAfter: 0,
              actions: [
                {
                  effect: "reveal",
                  target: target.series("gbars", 0, "shape"),
                  from: "none",
                  delaySec: 0.5,
                  durationSec: 0.8,
                },
                {
                  effect: "highlight",
                  target: target.groupedBar("gbars", { category: 0, series: 0 }),
                  dimOpacity: 0.25,
                  until: "sceneEnd",
                },
              ],
            },
          ],
        }),
      ],
    });
    const tlPartReveal = solveVideoTimeline({ storyboard: sbPartReveal, targets, video });
    const prUn = tlPartReveal.stateAt(2); // t = 0.2s
    const prMid = tlPartReveal.stateAt(7); // t = 0.7s (u = 0.25)
    const prDone = tlPartReveal.stateAt(15); // t = 1.5s
    expect(prUn.type).toBe("frame");
    expect(prMid.type).toBe("frame");
    expect(prDone.type).toBe("frame");
    if (prUn.type === "frame" && prMid.type === "frame" && prDone.type === "frame") {
      const fUn = session.renderFrame(prUn.page, prUn.state);
      const fMid = session.renderFrame(prMid.page, prMid.state);
      const fDone = session.renderFrame(prDone.page, prDone.state);
      const midX = Math.floor(video.widthPx / 2);

      const redUn = measureColorInk(
        fUn.data,
        video.widthPx,
        video.heightPx,
        0,
        video.widthPx,
        redExcess,
      );
      const redMidLeft = measureColorInk(
        fMid.data,
        video.widthPx,
        video.heightPx,
        0,
        midX,
        redExcess,
      );
      const redDoneLeft = measureColorInk(
        fDone.data,
        video.widthPx,
        video.heightPx,
        0,
        midX,
        redExcess,
      );
      expect(redUn).toBe(0);
      expect(redDoneLeft).toBeGreaterThan(50_000);
      expect(redMidLeft).toBeGreaterThan(0);
      expect(redMidLeft).toBeLessThan(redDoneLeft * 0.8);
    }

    // Case 6a (Pass 2): reveal(stackCategory(1), delaySec: 0.2, durationSec: 0.8) + highlight(series(0), dimOpacity: 0.25)
    // on stackedTimelineBars: smooth monotonic teal progression on right half into 1.0 without 0.25x crush / 4x jump!
    const sbStackCatMid = storyboard({
      scenes: [
        scene({
          pageId: "stacked-page",
          beats: [
            {
              durationSec: 2.0,
              pauseAfter: 0,
              actions: [
                {
                  effect: "reveal",
                  target: target.stackCategory("sbars", 1),
                  from: "none",
                  delaySec: 0.2,
                  durationSec: 0.8,
                },
                {
                  effect: "highlight",
                  target: target.series("sbars", 0),
                  dimOpacity: 0.25,
                  until: "sceneEnd",
                },
              ],
            },
          ],
        }),
      ],
    });
    const tlStackCatMid = solveVideoTimeline({ storyboard: sbStackCatMid, targets, video });
    const scFrames = [1, 4, 6, 9, 15].map((f) => tlStackCatMid.stateAt(f));
    const midX = Math.floor(video.widthPx / 2);
    const tealRightSamples: number[] = [];
    const redRightSamples: number[] = [];
    for (const u of scFrames) {
      expect(u.type).toBe("frame");
      if (u.type === "frame") {
        const rendered = session.renderFrame(u.page, u.state);
        tealRightSamples.push(
          measureColorInk(
            rendered.data,
            video.widthPx,
            video.heightPx,
            midX,
            video.widthPx,
            tealExcess,
          ),
        );
        redRightSamples.push(
          measureColorInk(
            rendered.data,
            video.widthPx,
            video.heightPx,
            midX,
            video.widthPx,
            redExcess,
          ),
        );
      }
    }
    const [tealT01, tealT04, tealT06, tealT09, tealT15] = tealRightSamples;
    expect(tealT01).toBe(0);
    expect(tealT04).toBeGreaterThan(0);
    expect(tealT06).toBeGreaterThan(tealT04 ?? 0);
    expect(tealT09).toBeGreaterThan(tealT06 ?? 0);
    expect(tealT15).toBeGreaterThan(50_000);
    expect(tealT09).toBeLessThanOrEqual(tealT15 ?? 0);
    // At t = 0.9s (u = 0.875, e ~= 0.998), teal ink must be > 90% of settled (zero 0.25x crush / 4x jump!)
    expect(tealT09).toBeGreaterThan((tealT15 ?? 0) * 0.9);
    // Un-spotlighted red Series 1 in category 1 stays dimmed (monotonic <= settled 0.25x)
    const [redT01, redT04, , redT09, redT15] = redRightSamples;
    expect(redT01).toBe(0);
    expect(redT04).toBeGreaterThan(0);
    expect(redT09).toBeLessThanOrEqual((redT15 ?? 0) + 1);

    // Case 6b (Pass 2): reveal(stackCategory(1)) un-entered + highlight(series(0), part: "shape"):
    // zero un-entered teal leak on right half at t = 0.2s!
    const sbStackCatPartSpot = storyboard({
      scenes: [
        scene({
          pageId: "stacked-page",
          beats: [
            {
              durationSec: 2.0,
              pauseAfter: 0,
              actions: [
                {
                  effect: "reveal",
                  target: target.stackCategory("sbars", 1),
                  from: "none",
                  delaySec: 0.5,
                  durationSec: 0.8,
                },
                {
                  effect: "highlight",
                  target: target.series("sbars", 0, "shape"),
                  dimOpacity: 0.25,
                  until: "sceneEnd",
                },
              ],
            },
          ],
        }),
      ],
    });
    const tlStackCatPartSpot = solveVideoTimeline({
      storyboard: sbStackCatPartSpot,
      targets,
      video,
    });
    const scpsUn = tlStackCatPartSpot.stateAt(2); // t = 0.2s
    const scpsDone = tlStackCatPartSpot.stateAt(15); // t = 1.5s
    expect(scpsUn.type).toBe("frame");
    expect(scpsDone.type).toBe("frame");
    if (scpsUn.type === "frame" && scpsDone.type === "frame") {
      const fUn = session.renderFrame(scpsUn.page, scpsUn.state);
      const fDone = session.renderFrame(scpsDone.page, scpsDone.state);
      const tealRightUn = measureColorInk(
        fUn.data,
        video.widthPx,
        video.heightPx,
        midX,
        video.widthPx,
        tealExcess,
      );
      const tealRightDone = measureColorInk(
        fDone.data,
        video.widthPx,
        video.heightPx,
        midX,
        video.widthPx,
        tealExcess,
      );
      expect(tealRightUn).toBe(0);
      expect(tealRightDone).toBeGreaterThan(50_000);
    }

    // Case 7 (Pass 2): reveal(series(1), part: "shape", delaySec: 0.5) + highlight(stackCategory(0), part: "shape")
    // on stackedTimelineBars: zero un-entered red segment leak at t = 0.2s, smooth fade at t = 0.7s!
    const sbSeriesPartStackPart = storyboard({
      scenes: [
        scene({
          pageId: "stacked-page",
          beats: [
            {
              durationSec: 2.0,
              pauseAfter: 0,
              actions: [
                {
                  effect: "reveal",
                  target: target.series("sbars", 1, "shape"),
                  from: "none",
                  delaySec: 0.5,
                  durationSec: 0.8,
                },
                {
                  effect: "highlight",
                  target: target.stackCategory("sbars", 0, "shape"),
                  dimOpacity: 0.25,
                  until: "sceneEnd",
                },
              ],
            },
          ],
        }),
      ],
    });
    const tlSeriesPartStackPart = solveVideoTimeline({
      storyboard: sbSeriesPartStackPart,
      targets,
      video,
    });
    const spspUn = tlSeriesPartStackPart.stateAt(2); // t = 0.2s
    const spspMid = tlSeriesPartStackPart.stateAt(7); // t = 0.7s
    const spspDone = tlSeriesPartStackPart.stateAt(15); // t = 1.5s
    expect(spspUn.type).toBe("frame");
    expect(spspMid.type).toBe("frame");
    expect(spspDone.type).toBe("frame");
    if (spspUn.type === "frame" && spspMid.type === "frame" && spspDone.type === "frame") {
      const fUn = session.renderFrame(spspUn.page, spspUn.state);
      const fMid = session.renderFrame(spspMid.page, spspMid.state);
      const fDone = session.renderFrame(spspDone.page, spspDone.state);
      const redUn = measureColorInk(
        fUn.data,
        video.widthPx,
        video.heightPx,
        0,
        video.widthPx,
        redExcess,
      );
      const redMidLeft = measureColorInk(
        fMid.data,
        video.widthPx,
        video.heightPx,
        0,
        midX,
        redExcess,
      );
      const redDoneLeft = measureColorInk(
        fDone.data,
        video.widthPx,
        video.heightPx,
        0,
        midX,
        redExcess,
      );
      expect(redUn).toBe(0);
      expect(redDoneLeft).toBeGreaterThan(50_000);
      expect(redMidLeft).toBeGreaterThan(0);
      expect(redMidLeft).toBeLessThan(redDoneLeft * 0.8);
    }

    // Case 8 (Blocker 1): highlight(series(0), "shape") -> highlight(stackCategory(0), "shape")
    // cross-fade on stackedTimelineBars: shared stackedSegment(0, 0) stays full teal across EVERY
    // cross-fade frame with zero 0.25x drop!
    const sbPartCrossFade = storyboard({
      defaults: { releaseDurationSec: 0.4 },
      scenes: [
        scene({
          pageId: "stacked-page",
          beats: [
            {
              durationSec: 1.0,
              pauseAfter: 0,
              actions: [
                {
                  effect: "highlight",
                  target: target.series("sbars", 0, "shape"),
                  dimOpacity: 0.25,
                  until: "nextBeat",
                },
              ],
            },
            {
              durationSec: 1.0,
              pauseAfter: 0,
              actions: [
                {
                  effect: "highlight",
                  target: target.stackCategory("sbars", 0, "shape"),
                  dimOpacity: 0.25,
                  until: "sceneEnd",
                },
              ],
            },
          ],
        }),
      ],
    });
    const tlPartCrossFade = solveVideoTimeline({ storyboard: sbPartCrossFade, targets, video });
    const pcfBase = tlPartCrossFade.stateAt(5); // t = 0.5s: pure beat 0 (series(0).shape at 1.0)
    expect(pcfBase.type).toBe("frame");
    if (pcfBase.type === "frame") {
      const fBase = session.renderFrame(pcfBase.page, pcfBase.state);
      const baseTealLeft = measureColorInk(
        fBase.data,
        video.widthPx,
        video.heightPx,
        0,
        midX,
        tealExcess,
      );
      expect(baseTealLeft).toBeGreaterThan(50_000);

      let prevRedLeft = 0;
      let prevTealRight = Number.POSITIVE_INFINITY;
      for (const frameIdx of [10, 11, 12, 13, 14]) {
        const unit = tlPartCrossFade.stateAt(frameIdx);
        expect(unit.type).toBe("frame");
        if (unit.type === "frame") {
          const rendered = session.renderFrame(unit.page, unit.state);
          const tealLeft = measureColorInk(
            rendered.data,
            video.widthPx,
            video.heightPx,
            0,
            midX,
            tealExcess,
          );
          const redLeft = measureColorInk(
            rendered.data,
            video.widthPx,
            video.heightPx,
            0,
            midX,
            redExcess,
          );
          const tealRight = measureColorInk(
            rendered.data,
            video.widthPx,
            video.heightPx,
            midX,
            video.widthPx,
            tealExcess,
          );
          // Shared stackedSegment(0, 0) MUST stay full teal on every cross-fade frame (zero 0.25x drop;
          // 1% tolerance accounts only for the 1px anti-aliased seam against the brightening red bar above).
          expect(tealLeft).toBeGreaterThanOrEqual(baseTealLeft * 0.99);
          expect(tealLeft).toBeLessThanOrEqual(baseTealLeft * 1.01);
          expect(redLeft).toBeGreaterThanOrEqual(prevRedLeft);
          expect(tealRight).toBeLessThanOrEqual(prevTealRight);
          prevRedLeft = redLeft;
          prevTealRight = tealRight;
        }
      }
      expect(prevRedLeft).toBeGreaterThan(50_000);
    }

    // Case 9a (Blocker 2): reveal(groupedBar(0, 0)) + highlight(series(0), "shape") on groupedBars:
    // smooth monotonic progression into 1.0 with zero 0.25x crush / 4x completion jump!
    const sbLeafRevealGrouped = storyboard({
      scenes: [
        scene({
          pageId: "grouped-page",
          beats: [
            {
              durationSec: 2.0,
              pauseAfter: 0,
              actions: [
                {
                  effect: "reveal",
                  target: target.groupedBar("gbars", { category: 0, series: 0 }),
                  from: "none",
                  delaySec: 0.2,
                  durationSec: 0.8,
                },
                {
                  effect: "highlight",
                  target: target.series("gbars", 0, "shape"),
                  dimOpacity: 0.25,
                  until: "sceneEnd",
                },
              ],
            },
          ],
        }),
      ],
    });
    const tlLeafRevealGrouped = solveVideoTimeline({
      storyboard: sbLeafRevealGrouped,
      targets,
      video,
    });
    const lrgInk: number[] = [];
    for (const fIdx of [1, 4, 6, 9, 15]) {
      const unit = tlLeafRevealGrouped.stateAt(fIdx);
      expect(unit.type).toBe("frame");
      if (unit.type === "frame") {
        const rendered = session.renderFrame(unit.page, unit.state);
        lrgInk.push(
          measureColorInk(rendered.data, video.widthPx, video.heightPx, 0, midX, redExcess),
        );
      }
    }
    const [lrgT01, lrgT04, lrgT06, lrgT09, lrgT15] = lrgInk;
    expect(lrgT01).toBe(0);
    expect(lrgT04).toBeGreaterThan(0);
    expect(lrgT06).toBeGreaterThan(lrgT04 ?? 0);
    expect(lrgT09).toBeGreaterThan(lrgT06 ?? 0);
    expect(lrgT15).toBeGreaterThan(50_000);
    expect(lrgT09).toBeLessThanOrEqual(lrgT15 ?? 0);
    // At t = 0.9s (u = 0.875, e ~= 0.998), ink MUST be > 90% of settled (zero 0.25x crush / 4x jump!)
    expect(lrgT09).toBeGreaterThan((lrgT15 ?? 0) * 0.9);

    // Case 9b (Blocker 2): reveal(stackedSegment(0, 0)) + highlight(series(0), "shape") on stackedTimelineBars:
    // smooth monotonic progression into 1.0 with zero 0.25x crush / 4x completion jump!
    const sbLeafRevealStacked = storyboard({
      scenes: [
        scene({
          pageId: "stacked-page",
          beats: [
            {
              durationSec: 2.0,
              pauseAfter: 0,
              actions: [
                {
                  effect: "reveal",
                  target: target.stackedSegment("sbars", { category: 0, series: 0 }),
                  from: "none",
                  delaySec: 0.2,
                  durationSec: 0.8,
                },
                {
                  effect: "highlight",
                  target: target.series("sbars", 0, "shape"),
                  dimOpacity: 0.25,
                  until: "sceneEnd",
                },
              ],
            },
          ],
        }),
      ],
    });
    const tlLeafRevealStacked = solveVideoTimeline({
      storyboard: sbLeafRevealStacked,
      targets,
      video,
    });
    const lrsInk: number[] = [];
    for (const fIdx of [1, 4, 6, 9, 15]) {
      const unit = tlLeafRevealStacked.stateAt(fIdx);
      expect(unit.type).toBe("frame");
      if (unit.type === "frame") {
        const rendered = session.renderFrame(unit.page, unit.state);
        lrsInk.push(
          measureColorInk(rendered.data, video.widthPx, video.heightPx, 0, midX, tealExcess),
        );
      }
    }
    const [lrsT01, lrsT04, lrsT06, lrsT09, lrsT15] = lrsInk;
    expect(lrsT01).toBe(0);
    expect(lrsT04).toBeGreaterThan(0);
    expect(lrsT06).toBeGreaterThan(lrsT04 ?? 0);
    expect(lrsT09).toBeGreaterThan(lrsT06 ?? 0);
    expect(lrsT15).toBeGreaterThan(50_000);
    expect(lrsT09).toBeLessThanOrEqual(lrsT15 ?? 0);
    // At t = 0.9s (u = 0.875, e ~= 0.998), ink MUST be > 90% of settled (zero 0.25x crush / 4x jump!)
    expect(lrsT09).toBeGreaterThan((lrsT15 ?? 0) * 0.9);

    // Case 10 (Blocker 3): revealChart(order: "series") on stackedTimelineBars (`segmentLabels: "fit"`)
    // + highlight(stackedSegment(0, 1)): inside segment label renders at exact `lateFade(u_1, 0.6, 1.0)`
    // (NOT `fade^2`), verified in real WASM pixels against explicit `fade` vs `fade^2` reference frames.
    const sbStackedGrowSegSpot = storyboard({
      scenes: [
        scene({
          pageId: "stacked-labeled-page",
          beats: [
            {
              durationSec: 2.0,
              pauseAfter: 0,
              actions: [
                {
                  effect: "revealChart",
                  target: target.node("sbars-lbl"),
                  order: "series",
                  staggerSec: 0.6,
                  durationSec: 0.8,
                },
                {
                  effect: "highlight",
                  target: target.stackedSegment("sbars-lbl", { category: 0, series: 1 }),
                  dimOpacity: 0.25,
                  until: "sceneEnd",
                },
              ],
            },
          ],
        }),
      ],
    });
    const tlStackedGrowSegSpot = solveVideoTimeline({
      storyboard: sbStackedGrowSegSpot,
      targets,
      video,
    });
    const sgsMid = tlStackedGrowSegSpot.stateAt(12); // t = 1.2s -> u_1 = 0.75 -> lateFade = 0.375
    expect(sgsMid.type).toBe("frame");
    if (sgsMid.type === "frame") {
      const actualFrame = session.renderFrame(sgsMid.page, sgsMid.state);
      const expectedFade = 0.375;
      const squaredState = {
        ...sgsMid.state,
        overrides: (sgsMid.state.overrides ?? []).map((ov) =>
          ov.target.type === "chart" &&
          ov.target.id === "sbars-lbl" &&
          ov.target.target.kind === "stackedSegment" &&
          ov.target.target.categoryIndex === 0 &&
          ov.target.target.seriesIndex === 1 &&
          ov.target.part === "label"
            ? { ...ov, opacity: expectedFade * expectedFade }
            : ov,
        ),
      };
      const squaredFrame = session.renderFrame(sgsMid.page, squaredState);
      // Actual solver pixels must strictly differ from the double-multiplied `fade^2` render
      expect(actualFrame.data).not.toEqual(squaredFrame.data);
      // Verify exact `fade` (0.375) override on stackedSegment(0, 1).label
      const seg01LabelOv = (sgsMid.state.overrides ?? []).find(
        (ov) =>
          ov.target.type === "chart" &&
          ov.target.id === "sbars-lbl" &&
          ov.target.target.kind === "stackedSegment" &&
          ov.target.target.categoryIndex === 0 &&
          ov.target.target.seriesIndex === 1 &&
          ov.target.part === "label",
      );
      expect(seg01LabelOv?.opacity).toBeCloseTo(expectedFade, 12);
    }
  });

  it("preserves strict browser isolation and explicit public exports on dist/video/index.js while leaving root exports untouched", () => {
    const videoEntry = resolve(DIST_DIR, "video/index.js");
    expect(existsSync(videoEntry)).toBe(true);

    const videoIndexSrc = readFileSync(resolve(REPO_ROOT, "ts/src/video/index.ts"), "utf8");
    expect(videoIndexSrc).not.toMatch(/\bexport\s+\*/);

    const exportedNames = new Set(Object.keys(videoBarrel));
    for (const internalName of [
      "normalizeStoryboardSpec",
      "normalizeTargetSelector",
      "normalizeCaptionStyle",
      "hasForbiddenControlChar",
      "isValidHexColor",
      "resolveStoryboard",
      "resolveTargetSelector",
      "analyzeVideoTimeline",
      "mergeCaptionStyles",
      "toBurnedCaptionMode",
      "countSpeechUnits",
    ]) {
      expect(exportedNames.has(internalName)).toBe(false);
    }

    const transitiveFiles = collectTransitiveImports(videoEntry);
    expect(transitiveFiles.size).toBeGreaterThanOrEqual(9);

    for (const file of transitiveFiles) {
      expect(file.includes("/dist/node/")).toBe(false);
      const src = readFileSync(file, "utf8");
      expect(src).not.toMatch(/["']node:/);
      expect(src).not.toMatch(/["'][^"']*\/node\//);
      expect(src).not.toMatch(/\bprocess\b/);
      expect(src).not.toMatch(/\bBuffer\b/);
      expect(src).not.toMatch(/\brequire\s*\(/);
    }

    // Root browser & Node entrypoints must NOT import dist/video/
    const rootBrowserSrc = readFileSync(resolve(DIST_DIR, "index.js"), "utf8");
    const rootNodeSrc = readFileSync(resolve(DIST_DIR, "node/root.js"), "utf8");
    expect(rootBrowserSrc).not.toContain("./video/");
    expect(rootNodeSrc).not.toContain("../video/");
  });

  it("animates all 18 chart presets via polymorphic revealChart in real WASM RasterSession pixels (Scenarios 5–6)", () => {
    const lightTheme = theme({
      colors: {
        bg: "#FFFFFF",
        ink: "#111827",
        muted: "#6B7280",
        border: "#D1D5DB",
        accent: "#2563EB",
        green: "#16A34A",
        red: "#DC2626",
        amber: "#D97706",
      },
      fonts: { sans: ["Instrument Sans"] },
      textStyles: {
        body: { fontRole: "sans", size: 11, weight: 400, leading: 15, color: "ink" },
      },
      tableStyles: {},
      chart: {
        fontRole: "sans",
        series: ["accent", "green", "red", "amber"],
        actualColor: "accent",
        forecastColor: "#93C5FD",
        positiveColor: "green",
        negativeColor: "red",
        mutedBarColor: "#94A3B8",
        axisColor: "#64748B",
        gridColor: "#E5E7EB",
        labelColor: "ink",
        mutedLabelColor: "muted",
        forecastZoneFill: "#F3F4F6",
        legendCardFill: "#FFFFFFEE",
        legendCardBorder: "border",
        calloutFill: "#FFFFFF",
        referenceLineColor: "red",
        markerHaloColor: "bg",
        compactThresholds: { narrowWidth: 220, shortHeight: 140 },
        minPlotSize: { width: 80, height: 50 },
        typography: {
          regular: { tickSize: 8.5, axisLabelSize: 9, valueSize: 8.5, legendSize: 8.5 },
          compact: { tickSize: 7.5, axisLabelSize: 8, valueSize: 7.5, legendSize: 7.5 },
        },
      },
    });

    const doc = document({
      defaultPageSize: { width: 480, height: 270 },
      themes: { light: lightTheme },
      defaultTheme: "light",
      pages: [
        // 1. timelineBars with 2 marks (referenceLine + growthArrow) for Scenario 6 pixel verification
        makeRevealChartPage(
          "p-timeline",
          chart(
            timelineBars({
              categories: ["Q1", "Q2", "Q3"],
              values: [40, 65, 95],
              showValues: true,
              marks: [
                referenceLine(55, { label: "Goal", color: "#DC2626" }),
                growthArrow({
                  startIndex: 0,
                  endIndex: 2,
                  startValue: 40,
                  endValue: 95,
                  label: "+138%",
                  color: "#16A34A",
                }),
              ],
            }),
            { id: "c-timeline" },
          ),
        ),
        // 2. horizontalBars
        makeRevealChartPage(
          "p-hbars",
          chart(
            horizontalBars({
              categories: ["North", "South", "West"],
              values: [40, 75, 55],
              showValues: true,
            }),
            { id: "c-hbars" },
          ),
        ),
        // 3. groupedBars
        makeRevealChartPage(
          "p-grouped",
          chart(
            groupedBars({
              categories: ["FY24", "FY25"],
              series: [
                barSeries("Actual", [50, 80], { color: "#2563EB" }),
                barSeries("Plan", [60, 70], { color: "#16A34A" }),
              ],
              showValues: true,
            }),
            { id: "c-grouped" },
          ),
        ),
        // 4. groupedHorizontalBars
        makeRevealChartPage(
          "p-hgrouped",
          chart(
            groupedHorizontalBars({
              categories: ["US", "EU"],
              series: [
                barSeries("2024", [45, 65], { color: "#2563EB" }),
                barSeries("2025", [70, 85], { color: "#16A34A" }),
              ],
              showValues: true,
            }),
            { id: "c-hgrouped" },
          ),
        ),
        // 5. stackedTimelineBars
        makeRevealChartPage(
          "p-stacked",
          chart(
            stackedTimelineBars({
              categories: ["Q1", "Q2"],
              series: [
                barSeries("Core", [40, 55], { color: "#2563EB" }),
                barSeries("Cloud", [25, 45], { color: "#16A34A" }),
              ],
              showTotals: true,
            }),
            { id: "c-stacked" },
          ),
        ),
        // 6. stackedHorizontalBars
        makeRevealChartPage(
          "p-hstacked",
          chart(
            stackedHorizontalBars({
              categories: ["A", "B"],
              series: [
                barSeries("S1", [30, 50], { color: "#2563EB" }),
                barSeries("S2", [40, 35], { color: "#16A34A" }),
              ],
              showTotals: true,
            }),
            { id: "c-hstacked" },
          ),
        ),
        // 7. varianceBridge
        makeRevealChartPage(
          "p-bridge",
          chart(
            varianceBridge({
              steps: [
                bridgeTotal("Start", 100),
                bridgeDelta("Volume", 35),
                bridgeDelta("FX", -15),
                bridgeTotal("End", 120),
              ],
              showValues: true,
            }),
            { id: "c-bridge" },
          ),
        ),
        // 8. multiScenarioLines
        makeRevealChartPage(
          "p-lines",
          chart(
            multiScenarioLines({
              categories: ["24", "25", "26", "27"],
              series: [
                lineSeries("Base", [30, 45, 62, 85], { color: "#2563EB", marker: "circle" }),
                lineSeries("Upside", [30, 55, 80, 110], { color: "#16A34A", marker: "diamond" }),
              ],
            }),
            { id: "c-lines" },
          ),
        ),
        // 9. stackedArea with leading zeros on Series 1 (PlotBox wipe sync!)
        makeRevealChartPage(
          "p-area",
          chart(
            stackedArea({
              categories: ["Q1", "Q2", "Q3", "Q4"],
              series: [
                barSeries("Base", [50, 50, 50, 50], { color: "#2563EB" }),
                barSeries("Late", [0, 0, 50, 50], { color: "#16A34A" }),
              ],
              legendLoc: "none",
            }),
            { id: "c-area" },
          ),
        ),
        // 10. footballField including degenerate low == high with & without midpoint
        makeRevealChartPage(
          "p-ff",
          chart(
            footballField({
              ranges: [
                { label: "DCF", low: 20, high: 80, midpoint: 50, color: "#2563EB" },
                { label: "SpotMid", low: 40, high: 40, midpoint: 40, color: "#16A34A" },
                { label: "SpotTick", low: 65, high: 65, color: "#DC2626" },
              ],
            }),
            { id: "c-ff" },
          ),
        ),
        // 11. scatter
        makeRevealChartPage(
          "p-scatter",
          chart(
            scatter({
              series: [
                {
                  name: "Peers",
                  color: "#2563EB",
                  points: [
                    { x: 15, y: 30, label: "Alpha" },
                    { x: 50, y: 70, label: "Beta" },
                    { x: 85, y: 45, label: "Gamma" },
                  ],
                },
              ],
            }),
            { id: "c-scatter" },
          ),
        ),
        // 12. bubble
        makeRevealChartPage(
          "p-bubble",
          chart(
            bubble({
              series: [
                {
                  name: "Regions",
                  color: "#16A34A",
                  points: [
                    { x: 20, y: 35, size: 30, label: "US" },
                    { x: 65, y: 70, size: 80, label: "EU" },
                  ],
                },
              ],
            }),
            { id: "c-bubble" },
          ),
        ),
        // 12b. xyLines (18th preset)
        makeRevealChartPage(
          "p-xylines",
          chart(
            xyLines({
              series: [
                xyLineSeries(
                  "Vintage 24",
                  [
                    { x: 0, y: 0 },
                    { x: 4, y: 0.14 },
                    { x: 13, y: 0.31 },
                    { x: 19, y: 0.42 },
                  ],
                  { color: "#2563EB", marker: "circle" },
                ),
                xyLineSeries(
                  "Baseline",
                  [
                    { x: 0, y: 0 },
                    { x: 4, y: 0.05 },
                    { x: 13, y: 0.02 },
                    { x: 19, y: 0 },
                  ],
                  { color: "#16A34A", lineStyle: "dashed", marker: "square" },
                ),
              ],
              xValueFmt: "{:.0f} mo",
              yValueFmt: "{:.1%}",
              marks: [xReferenceLine(12, { label: "1Y" }), yBand(0.1, 0.2)],
            }),
            { id: "c-xylines" },
          ),
        ),
        // 13. pie (small slices force outside leader lines!)
        makeRevealChartPage(
          "p-pie",
          chart(
            pie({
              slices: [
                { label: "Core", value: 65, color: "#2563EB" },
                { label: "Growth", value: 25, color: "#16A34A" },
                { label: "Other", value: 10, color: "#DC2626" },
              ],
              labelPlacement: "outside",
              legendLoc: "none",
            }),
            { id: "c-pie" },
          ),
        ),
        // 14a. donut with centerValue/centerLabel
        makeRevealChartPage(
          "p-donut-center",
          chart(
            donut({
              slices: [
                { label: "Direct", value: 60, color: "#2563EB" },
                { label: "Partner", value: 40, color: "#16A34A" },
              ],
              centerValue: "$100M",
              centerLabel: "Total",
              legendLoc: "none",
            }),
            { id: "c-donut-center" },
          ),
        ),
        // 14b. donut without centerValue/centerLabel
        makeRevealChartPage(
          "p-donut-plain",
          chart(
            donut({
              slices: [
                { label: "Direct", value: 60, color: "#2563EB" },
                { label: "Partner", value: 40, color: "#16A34A" },
              ],
              legendLoc: "none",
            }),
            { id: "c-donut-plain" },
          ),
        ),
        // 15. treemap descending ([10 red, 50 blue, 30 green] -> visual order: blue, green, red)
        makeRevealChartPage(
          "p-tm",
          chart(
            treemap({
              sort: "descending",
              items: [
                { label: "Small", value: 10, color: "#DC2626" },
                { label: "Big", value: 50, color: "#2563EB" },
                { label: "Mid", value: 30, color: "#16A34A" },
              ],
            }),
            { id: "c-tm" },
          ),
        ),
        // 16. groupedTreemap descending (Small: [10 red], Big: [20 green, 60 blue])
        makeRevealChartPage(
          "p-gtm",
          chart(
            groupedTreemap({
              sort: "descending",
              groups: [
                { label: "Small", items: [{ label: "S0", value: 10, color: "#DC2626" }] },
                {
                  label: "Big",
                  items: [
                    { label: "B0", value: 20, color: "#16A34A" },
                    { label: "B1", value: 60, color: "#2563EB" },
                  ],
                },
              ],
            }),
            { id: "c-gtm" },
          ),
        ),
        // 17. 3-stage sankey with skip-stage link (s0 -> e0) + interior nodes
        makeRevealChartPage(
          "p-sankey",
          chart(
            sankey({
              stages: [
                sankeyStage([sankeyNode("s0", "Rev", { color: "#2563EB" })], { label: "In" }),
                sankeyStage(
                  [
                    sankeyNode("m0", "Gross", { color: "#16A34A" }),
                    sankeyNode("m1", "Cost", { color: "#DC2626" }),
                  ],
                  { label: "Mid" },
                ),
                sankeyStage([sankeyNode("e0", "Net", { color: "#D97706" })], { label: "Out" }),
              ],
              links: [
                sankeyLink("s0", "m0", 60),
                sankeyLink("s0", "m1", 20),
                sankeyLink("s0", "e0", 20),
                sankeyLink("m0", "e0", 60),
              ],
            }),
            { id: "c-sankey" },
          ),
        ),
      ],
    });

    using compiled = compile(doc);
    expect(compiled.diagnostics().filter((d) => d.severity === "error")).toEqual([]);
    const targets = compiled.targets();
    const video = { widthPx: 480, heightPx: 270, fps: 10 };
    using session = openRasterSession(compiled, {
      size: { type: "canvas", width: video.widthPx, height: video.heightPx },
    });

    const presetsToTest: readonly {
      readonly pageId: string;
      readonly chartId: string;
      readonly order?: "category" | "series";
      readonly midFrame: number;
    }[] = [
      { pageId: "p-timeline", chartId: "c-timeline", midFrame: 4 },
      { pageId: "p-hbars", chartId: "c-hbars", midFrame: 4 },
      { pageId: "p-grouped", chartId: "c-grouped", order: "category", midFrame: 4 },
      { pageId: "p-grouped", chartId: "c-grouped", order: "series", midFrame: 4 },
      { pageId: "p-hgrouped", chartId: "c-hgrouped", order: "series", midFrame: 4 },
      { pageId: "p-stacked", chartId: "c-stacked", order: "category", midFrame: 4 },
      { pageId: "p-stacked", chartId: "c-stacked", order: "series", midFrame: 4 },
      { pageId: "p-hstacked", chartId: "c-hstacked", order: "category", midFrame: 4 },
      { pageId: "p-bridge", chartId: "c-bridge", midFrame: 5 },
      { pageId: "p-lines", chartId: "c-lines", midFrame: 5 },
      { pageId: "p-area", chartId: "c-area", midFrame: 5 },
      { pageId: "p-ff", chartId: "c-ff", midFrame: 5 },
      { pageId: "p-scatter", chartId: "c-scatter", midFrame: 4 },
      { pageId: "p-bubble", chartId: "c-bubble", midFrame: 4 },
      { pageId: "p-xylines", chartId: "c-xylines", midFrame: 5 },
      { pageId: "p-pie", chartId: "c-pie", midFrame: 4 },
      { pageId: "p-donut-center", chartId: "c-donut-center", midFrame: 5 },
      { pageId: "p-donut-plain", chartId: "c-donut-plain", midFrame: 4 },
      { pageId: "p-tm", chartId: "c-tm", midFrame: 4 },
      { pageId: "p-gtm", chartId: "c-gtm", midFrame: 5 },
      { pageId: "p-sankey", chartId: "c-sankey", midFrame: 9 },
    ];

    for (const tc of presetsToTest) {
      const sb = storyboard({
        scenes: [
          scene({
            pageId: tc.pageId,
            beats: [
              {
                durationSec: 2.0,
                pauseAfter: 0,
                actions: [
                  {
                    effect: "revealChart",
                    target: target.node(tc.chartId),
                    delaySec: 0.2,
                    ...(tc.order !== undefined ? { order: tc.order } : {}),
                  },
                ],
              },
            ],
          }),
        ],
      });
      const tl = solveVideoTimeline({ storyboard: sb, targets, video });
      const restingPng = session.renderPng(tc.pageId);
      const restingFrame = session.renderFrame(tc.pageId);

      // Pre-entrance frame (t = 0.0s < 0.2s): all data + marks hidden, exact chrome-only parity
      const chromeOnly = session.renderFrame(tc.pageId, {
        overrides: [
          { target: { type: "chartRole", id: tc.chartId, role: "data" }, opacity: 0 },
          { target: { type: "chartRole", id: tc.chartId, role: "mark" }, opacity: 0 },
        ],
      });
      const u0 = tl.stateAt(0);
      expect(u0.type).toBe("frame");
      const uMid = tl.stateAt(tc.midFrame);
      expect(uMid.type).toBe("frame");
      const uEnd = tl.stateAt(19);
      expect(uEnd.type).toBe("frame");

      if (u0.type === "frame" && uMid.type === "frame" && uEnd.type === "frame") {
        const f0 = session.renderFrame(u0.page, u0.state);
        const fMid = session.renderFrame(uMid.page, uMid.state);
        const endPng = session.renderPng(uEnd.page, uEnd.state);

        // Resting state is exact `{}` and PNG bytes match resting bit-for-bit
        expect(uEnd.state).toEqual({});
        expect(endPng).toEqual(restingPng);

        // Pre-entrance matches chrome-only frame bit-for-bit (all data/marks hidden, chrome intact),
        // differs from resting (data actually non-empty), and mid-entrance differs from BOTH f0 and resting!
        expect(
          Buffer.compare(f0.data, chromeOnly.data),
          `${tc.pageId} (${tc.order ?? "default"}) pre-entrance must match chrome-only RGBA8 bytes`,
        ).toBe(0);
        expect(diffRgbPixels(f0.data, restingFrame.data)).toBeGreaterThan(20);
        expect(diffRgbPixels(fMid.data, f0.data)).toBeGreaterThan(0);
        expect(diffRgbPixels(fMid.data, restingFrame.data)).toBeGreaterThan(0);
      }
    }

    // Visual-order pixel verification on treemap descending (`Big` blue rank 0 appears before `Small` red rank 2)
    for (const [pageId, chartId] of [
      ["p-tm", "c-tm"],
      ["p-gtm", "c-gtm"],
    ] as const) {
      const sbTm = storyboard({
        scenes: [
          scene({
            pageId,
            beats: [
              {
                durationSec: 2.0,
                pauseAfter: 0,
                actions: [
                  {
                    effect: "revealChart",
                    target: target.node(chartId),
                    durationSec: 0.4,
                    staggerSec: 0.3,
                  },
                ],
              },
            ],
          }),
        ],
      });
      const tlTm = solveVideoTimeline({ storyboard: sbTm, targets, video });
      // For p-tm: slot 0 (Big blue) starts at 0.0s, slot 2 (Small red) starts at 0.6s -> at t=0.4s (frame 4), blue visible, red 0!
      // For p-gtm: slot 0 BigGrp @ 0.0s, slot 1 B1 blue @ 0.3s, slot 4 S0 red @ 1.2s -> at t=0.5s (frame 5), blue visible, red 0!
      const checkFrame = pageId === "p-tm" ? 4 : 5;
      const unit = tlTm.stateAt(checkFrame);
      expect(unit.type).toBe("frame");
      if (unit.type === "frame") {
        const rendered = session.renderFrame(unit.page, unit.state);
        expect(countRgbPixels(rendered.data, isBlueRgb)).toBeGreaterThan(200);
        expect(countRgbPixels(rendered.data, isRedRgb)).toBe(0);
      }
    }

    // Scenario 6 real-WASM pixel verification: auto-late-fade marks + mark yielding
    const sbMarksYield = storyboard({
      scenes: [
        scene({
          pageId: "p-timeline",
          beats: [
            {
              durationSec: 1.0,
              pauseAfter: 0,
              actions: [
                {
                  effect: "revealChart",
                  target: target.node("c-timeline"),
                  durationSec: 0.5,
                  staggerSec: 0.1,
                },
              ],
            },
            {
              durationSec: 1.0,
              pauseAfter: 0,
              actions: [{ effect: "draw", target: target.mark("c-timeline", 1), durationSec: 0.4 }],
            },
          ],
        }),
      ],
    });
    const tlMarks = solveVideoTimeline({ storyboard: sbMarksYield, targets, video });
    const mEarly = tlMarks.stateAt(2); // t = 0.2s (< fadeStart = 0.5s): red refLine = 0, green arrow = 0
    const mBeat1End = tlMarks.stateAt(8); // t = 0.8s (>= maxEndSec = 0.7s): red refLine visible, green arrow yielded & hidden
    const mBeat2End = tlMarks.stateAt(16); // t = 1.6s: both marks visible, resting `{}`
    expect(
      mEarly.type === "frame" && mBeat1End.type === "frame" && mBeat2End.type === "frame",
    ).toBe(true);
    if (mEarly.type === "frame" && mBeat1End.type === "frame" && mBeat2End.type === "frame") {
      const fEarly = session.renderFrame(mEarly.page, mEarly.state);
      const fB1End = session.renderFrame(mBeat1End.page, mBeat1End.state);
      const fB2End = session.renderFrame(mBeat2End.page, mBeat2End.state);
      expect(countRgbPixels(fEarly.data, isRedRgb)).toBe(0);
      expect(countRgbPixels(fEarly.data, isGreenRgb)).toBe(0);
      expect(countRgbPixels(fB1End.data, isRedRgb)).toBeGreaterThan(20);
      expect(countRgbPixels(fB1End.data, isGreenRgb)).toBe(0);
      expect(countRgbPixels(fB2End.data, isRedRgb)).toBeGreaterThan(20);
      expect(countRgbPixels(fB2End.data, isGreenRgb)).toBeGreaterThan(20);
      expect(mBeat2End.state).toEqual({});
    }
  });

  it("renders zoomed + page-level spotlight highlight (node, rect, zero-flash A->B cross-fade, emphasisBox z-order) and outgoing transition end-to-end through real WASM RasterSession (Scenarios 4, 6 & 7)", () => {
    const zoomTheme = theme({
      colors: {
        bg: "#FFFFFF",
        ink: "#111827",
        red: "#DC2626",
        blue: "#2563EB",
        green: "#16A34A",
        hudBg: "#0F172A",
      },
      fonts: { sans: ["Instrument Sans"] },
      textStyles: {
        body: { fontRole: "sans", size: 12, weight: 600, leading: 16, color: "ink" },
      },
      tableStyles: {},
    });

    const doc = document({
      defaultPageSize: { width: 480, height: 270 },
      themes: { light: zoomTheme },
      defaultTheme: "light",
      pages: [
        page(
          { id: "zoom-slide", fill: "bg" },
          layer([
            layerItem(
              { inset: { top: 30, left: 40 } },
              box({ id: "red-target", width: 100, height: 60, fill: "red" }),
            ),
            layerItem(
              { inset: { top: 30, left: 320 } },
              box({ id: "blue-other", width: 100, height: 60, fill: "blue" }),
            ),
            layerItem(
              { inset: { top: 160, left: 180 } },
              box({ id: "green-ambient", width: 120, height: 60, fill: "green" }),
            ),
          ]),
        ),
        page({ id: "outro", fill: "hudBg" }, box({ width: 480, height: 270 })),
      ],
    });

    using compiled = compile(builtDocument({ spec: doc }));
    expect(compiled.hasErrors()).toBe(false);
    const targets = compiled.targets();
    const video = { widthPx: 480, heightPx: 270, fps: 10 };

    const sb = storyboard({
      defaults: { releaseDurationSec: 0.4 },
      scenes: [
        scene({
          pageId: "zoom-slide",
          transition: { type: "fade", durationSec: 0.2 },
          beats: [
            {
              id: "rest-beat",
              caption: "Full slide overview.",
              durationSec: 0.4,
              pauseAfter: 0,
            },
            {
              id: "spot-a",
              caption: "Spotlight red target at 1x.",
              durationSec: 0.8,
              pauseAfter: 0,
              actions: [
                {
                  effect: "highlight",
                  target: target.node("red-target"),
                  dimOpacity: 0.25,
                  padding: 4,
                  radius: 6,
                  until: "nextBeat",
                },
              ],
            },
            {
              id: "spot-b",
              caption: "Cross-fade spotlight to blue target without dimming ambient wash.",
              durationSec: 0.8,
              pauseAfter: 0,
              actions: [
                {
                  effect: "highlight",
                  target: target.node("blue-other"),
                  dimOpacity: 0.25,
                  until: "nextBeat",
                },
              ],
            },
            {
              id: "zoom-spot-beat",
              caption: "Zoomed detail with explicit rect spotlight and emphasis box.",
              durationSec: 0.8,
              pauseAfter: 0.2,
              actions: [
                {
                  effect: "zoom",
                  target: target.node("red-target"),
                  paddingPt: 10,
                  maxZoom: 3,
                  durationSec: 0.4,
                  until: "sceneEnd",
                },
                {
                  effect: "highlight",
                  rect: { x: 40, y: 30, width: 100, height: 60 },
                  dimOpacity: 0.2,
                  padding: 4,
                  radius: 4,
                  until: "sceneEnd",
                },
                {
                  effect: "emphasisBox",
                  target: target.node("red-target"),
                  strokeColor: "#0F172A",
                  strokeWidth: 2,
                  until: "sceneEnd",
                },
              ],
            },
          ],
        }),
        scene({
          pageId: "outro",
          beats: [{ id: "end", durationSec: 0.3, pauseAfter: 0 }],
        }),
      ],
    });

    const timeline = solveVideoTimeline({ storyboard: sb, targets, video });
    using session = openRasterSession(compiled, {
      size: { type: "canvas", width: video.widthPx, height: video.heightPx },
    });

    const restUnit = timeline.stateAt(1); // t=0.1s (resting `{}`)
    const spotAHold = timeline.stateAt(10); // t=1.0s (held red spotlight)
    const crossFadeMid = timeline.stateAt(14); // t=1.4s (mid A -> B cross-fade)
    const spotBHold = timeline.stateAt(18); // t=1.8s (held blue spotlight)
    const zoomedUnit = timeline.stateAt(26); // t=2.6s (held zoomed + rect spotlight + emphasisBox)
    const trUnit = timeline.stateAt(28); // t=2.8s (outgoing fade from zoomed + spotlighted slide)

    expect(restUnit.type).toBe("frame");
    expect(spotAHold.type).toBe("frame");
    expect(crossFadeMid.type).toBe("frame");
    expect(spotBHold.type).toBe("frame");
    expect(zoomedUnit.type).toBe("frame");
    expect(trUnit.type).toBe("transition");

    if (
      restUnit.type === "frame" &&
      spotAHold.type === "frame" &&
      crossFadeMid.type === "frame" &&
      spotBHold.type === "frame" &&
      zoomedUnit.type === "frame" &&
      trUnit.type === "transition"
    ) {
      expect(restUnit.state).toEqual({});
      expect(spotAHold.state.spotlight?.opacity).toBe(1);
      expect(crossFadeMid.state.spotlight?.opacity).toBe(1);
      expect(crossFadeMid.state.spotlight?.cutouts).toHaveLength(2);
      expect(zoomedUnit.state.camera).toBeDefined();
      expect(zoomedUnit.state.spotlight).toBeDefined();
      expect(zoomedUnit.state.emphasisBoxes).toHaveLength(1);
      expect(trUnit.transition.fromState?.camera).toEqual(zoomedUnit.state.camera);
      expect(trUnit.transition.fromState?.spotlight).toEqual(zoomedUnit.state.spotlight);

      const fRest = session.renderFrame(restUnit.page, restUnit.state);
      const fSpotA = session.renderFrame(spotAHold.page, spotAHold.state);
      const fCrossMid = session.renderFrame(crossFadeMid.page, crossFadeMid.state);
      const fSpotB = session.renderFrame(spotBHold.page, spotBHold.state);
      const fZoom = session.renderFrame(zoomedUnit.page, zoomedUnit.state);
      const fTr = session.renderTransition(trUnit.fromPage, trUnit.toPage, trUnit.transition);

      // Resting pixel samples: center of red (90, 60), blue (370, 60), green ambient (240, 190)
      const redRestPx = readRgbPixel(fRest.data, 480, 90, 60);
      const blueRestPx = readRgbPixel(fRest.data, 480, 370, 60);
      const greenRestPx = readRgbPixel(fRest.data, 480, 240, 190);
      expect(redRestPx).toEqual([0xdc, 0x26, 0x26]);
      expect(blueRestPx).toEqual([0x25, 0x63, 0xeb]);
      expect(greenRestPx).toEqual([0x16, 0xa3, 0x4a]);

      // During spotA hold: red stays exact 100% brightness; blue and green ambient are washed toward #FFFFFF at dimOpacity 0.25!
      expect(readRgbPixel(fSpotA.data, 480, 90, 60)).toEqual(redRestPx);
      const blueDimPx = readRgbPixel(fSpotA.data, 480, 370, 60);
      const greenDimA = readRgbPixel(fSpotA.data, 480, 240, 190);
      expect(blueDimPx[0]).toBeGreaterThan(180); // washed toward white
      expect(greenDimA[0]).toBeGreaterThan(180);

      // Zero-flash A -> B cross-fade: ambient green pixel stays CONSTANT at exact dimmed RGB across A -> mid -> B!
      const greenDimMid = readRgbPixel(fCrossMid.data, 480, 240, 190);
      const greenDimB = readRgbPixel(fSpotB.data, 480, 240, 190);
      expect(greenDimMid).toEqual(greenDimA);
      expect(greenDimB).toEqual(greenDimA);
      // During spotB hold: blue is exact 100% brightness, red is dimmed!
      expect(readRgbPixel(fSpotB.data, 480, 370, 60)).toEqual(blueRestPx);
      expect(readRgbPixel(fSpotB.data, 480, 90, 60)[1]).toBeGreaterThan(180);

      // Under zoom + rect spotlight: red target expands massively (> 4x resting area) and stays crisp red!
      const redRest = countRgbPixels(fRest.data, isRedRgb);
      const redZoom = countRgbPixels(fZoom.data, isRedRgb);
      expect(redRest).toBeGreaterThan(5000);
      expect(redZoom).toBeGreaterThan(redRest * 4);

      // Outgoing zoomed fade transition renders cleanly at exact canvas dimensions.
      expect(fTr.width).toBe(480);
      expect(fTr.height).toBe(270);
      expect(diffRgbPixels(fTr.data, fZoom.data)).toBeGreaterThan(10_000);
    }
  });

  it("Track 2 E2E WASM raster: TableCell + colSpan, nested & dual-tagged DiagramAnchor, multi-target zoom, and ink-drawn EmphasisBox (box/underline/wash on light & dark pages)", () => {
    const doc = document({
      defaultTheme: "t2",
      defaultPageSize: { width: 480, height: 270 },
      themes: {
        t2: theme({
          colors: {
            paper: "#FBF9F5",
            darkBg: "#0F172A",
            ink: "#111827",
            lightInk: "#F8FAFC",
            accent: "#2563EB",
            crimson: "#DC2626",
            emerald: "#16A34A",
            border: "#334155",
            cardFill: "#E2E8F0",
          },
          fonts: { sans: ["Instrument Sans"] },
          textStyles: {
            body: { fontRole: "sans", size: 11, weight: 600, leading: 14, color: "ink" },
            darkBody: { fontRole: "sans", size: 11, weight: 600, leading: 14, color: "lightInk" },
          },
          tableStyles: {
            grid: {
              cellPadding: [4, 6],
              headerPadding: [4, 6],
              textStyle: "body",
              headerTextStyle: "body",
              colRule: solidBorder(1.5, "border"),
              headerBottom: solidBorder(1.5, "border"),
            },
          },
        }),
      },
      pages: [
        page(
          { id: "light", fill: "paper" },
          box(
            { padding: 12, width: 480, height: 270 },
            stack({ gap: 10 }, [
              table({
                id: "tbl",
                tableStyle: "grid",
                columns: [
                  tableColumn(pt(140), { align: "start" }),
                  tableColumn(pt(140), { align: "end" }),
                  tableColumn(pt(140), { align: "end" }),
                ],
                headers: [tableHeaderRow(["Metric", "FY25", "FY26E"])],
                rows: [
                  tableRow([tableCell("SECTION", { colSpan: 3 })], { kind: "section" }),
                  tableRow(["EBITDA", "$142M", tableCell("$220M", { color: "crimson" })]),
                  tableRow(["FCF", "$68M", tableCell("$126M", { color: "accent" })]),
                ],
              }),
              diagram(
                {
                  id: "arch",
                  connectors: [
                    edge({
                      from: port("childB", "right"),
                      to: port("dual", "left"),
                      stroke: { weight: 1.5, color: "border" },
                    }),
                  ],
                },
                row({ gap: 12 }, [
                  box(
                    { anchor: "parent", fill: "cardFill", padding: 6, width: 220, height: 80 },
                    row({ gap: 8 }, [
                      box({ anchor: "childA", fill: "crimson", width: 96, height: 64 }),
                      box({ anchor: "childB", fill: "accent", width: 96, height: 64 }),
                    ]),
                  ),
                  box({
                    id: "dual-box",
                    anchor: "dual",
                    fill: "emerald",
                    width: 140,
                    height: 80,
                  }),
                ]),
              ),
            ]),
          ),
        ),
        page(
          { id: "dark", fill: "darkBg" },
          box(
            { padding: 40, width: 480, height: 270 },
            box(
              { id: "dark-card", width: 300, height: 80, padding: 12 },
              text("darkBody", "DARK PAGE INK CONTRAST"),
            ),
          ),
        ),
      ],
    });

    using compiled = compile(doc);
    expect(compiled.diagnostics()).toEqual([]);

    const targets = compiled.targets();
    const lightPage = targets.pages[0];
    const tblNode = lightPage?.nodes.find((n) => n.id === "tbl");
    const archNode = lightPage?.nodes.find((n) => n.id === "arch");
    expect(tblNode?.detail?.type).toBe("table");
    if (tblNode?.detail?.type === "table") {
      expect(tblNode.detail.bodyRows[0]?.cells).toHaveLength(1);
      expect(tblNode.detail.bodyRows[0]?.cells[0]?.colSpan).toBe(3);
    }
    expect(archNode?.detail?.type).toBe("diagram");
    if (archNode?.detail?.type === "diagram") {
      expect(archNode.detail.anchors.map((a) => [a.name, a.parentAnchor, a.elementId])).toEqual([
        ["parent", undefined, undefined],
        ["childA", "parent", undefined],
        ["childB", "parent", undefined],
        ["dual", undefined, "dual-box"],
      ]);
    }

    const sb = storyboard({
      defaults: { releaseDurationSec: 0.3, beatPauseSec: 0, sceneEndPauseSec: 0 },
      scenes: [
        scene({
          pageId: "light",
          beats: [
            {
              id: "b-light",
              durationSec: 2.0,
              actions: [
                {
                  effect: "highlight",
                  targets: [
                    target.tableCell("tbl", { row: "EBITDA", column: 0 }),
                    target.tableCell("tbl", { row: "EBITDA", column: "FY26E" }),
                  ],
                  dimOpacity: 0.25,
                  at: 0,
                  untilAt: 0.5,
                },
                {
                  effect: "highlight",
                  targets: [
                    target.tableCell("tbl", { row: "FCF", column: 0 }),
                    target.tableCell("tbl", { row: "FCF", column: "FY26E" }),
                  ],
                  dimOpacity: 0.25,
                  at: 0.5,
                  until: "sceneEnd",
                },
                {
                  effect: "highlight",
                  target: target.diagramAnchor("arch", "childA"),
                  dimOpacity: 0.25,
                  at: 0,
                  until: "sceneEnd",
                },
                {
                  effect: "emphasisBox",
                  target: target.tableCell("tbl", { row: "EBITDA", column: "FY26E" }),
                  style: "wash",
                  fillColor: "#F5C54266",
                  durationSec: 0.4,
                  at: 0,
                  untilAt: 0.5,
                },
                {
                  effect: "emphasisBox",
                  target: target.tableCell("tbl", { row: "FCF", column: "FY26E" }),
                  style: "underline",
                  strokeColor: "#DC2626",
                  strokeWidth: 2,
                  durationSec: 0.4,
                  at: 0.5,
                  until: "sceneEnd",
                },
                {
                  effect: "zoom",
                  targets: [
                    target.diagramAnchor("arch", "childA"),
                    target.diagramAnchor("arch", "dual"),
                  ],
                  paddingPt: 10,
                  durationSec: 0.3,
                  until: "sceneEnd",
                },
              ],
            },
          ],
        }),
        scene({
          pageId: "dark",
          beats: [
            {
              id: "b-dark",
              durationSec: 1.0,
              actions: [
                {
                  effect: "emphasisBox",
                  target: target.node("dark-card"),
                  style: "wash",
                  fillColor: "#F5C54259",
                  durationSec: 0.3,
                  at: 0,
                  until: "sceneEnd",
                },
              ],
            },
          ],
        }),
      ],
    });

    const video = { widthPx: 480, heightPx: 270, fps: 10 } as const;
    const tl = solveVideoTimeline({ storyboard: sb, targets, video });
    using session = openRasterSession(compiled, {
      size: { type: "canvas", width: video.widthPx, height: video.heightPx },
    });

    // Rasterize every frame across both light and dark scenes cleanly with zero WASM errors
    const fRest = tl.stateAt(0);
    const fLightMid1 = tl.stateAt(6); // wash hold + childA + EBITDA cell + zoom
    const fLightMid2 = tl.stateAt(16); // underline hold + FCF cell + zoom
    const fDarkHold = tl.stateAt(26); // dark page auto Screen wash hold
    expect(fRest.type).toBe("frame");
    expect(fLightMid1.type).toBe("frame");
    expect(fLightMid2.type).toBe("frame");
    expect(fDarkHold.type).toBe("frame");

    if (
      fRest.type === "frame" &&
      fLightMid1.type === "frame" &&
      fLightMid2.type === "frame" &&
      fDarkHold.type === "frame"
    ) {
      const pxRest = session.renderFrame(fRest.page, fRest.state);
      const pxMid1 = session.renderFrame(fLightMid1.page, fLightMid1.state);
      const pxMid2 = session.renderFrame(fLightMid2.page, fLightMid2.state);
      const pxDarkRest = session.renderFrame(2, {});
      const pxDarkWash = session.renderFrame(fDarkHold.page, fDarkHold.state);

      expect(diffRgbPixels(pxRest.data, pxMid1.data)).toBeGreaterThan(2000);
      expect(diffRgbPixels(pxMid1.data, pxMid2.data)).toBeGreaterThan(500);
      // Dark-page Auto wash (Screen blend) brightens pixels while keeping alpha strictly 255
      expect(diffRgbPixels(pxDarkRest.data, pxDarkWash.data)).toBeGreaterThan(2000);
      for (let i = 3; i < pxDarkWash.data.length; i += 4) {
        expect(pxDarkWash.data[i]).toBe(255);
      }
      const restLum = readRgbPixel(pxDarkRest.data, 480, 120, 80).reduce((a, b) => a + b, 0);
      const washLum = readRgbPixel(pxDarkWash.data, 480, 120, 80).reduce((a, b) => a + b, 0);
      expect(washLum).toBeGreaterThan(restLum);
    }
  }, 15_000);

  it("Optical dolly E2E WASM raster: mid-flight matte-overlapping corner zoom tracks straight screen centroid without leftward shove", () => {
    const doc = document({
      defaultTheme: "letter",
      defaultPageSize: { width: 612, height: 792 },
      themes: {
        letter: theme({
          colors: {
            paper: "#FBF9F5",
            ink: "#111827",
            crimson: "#DC2626",
          },
          fonts: { sans: ["Instrument Sans"] },
          textStyles: {
            body: { fontRole: "sans", size: 12, weight: 400, leading: 16, color: "ink" },
          },
          tableStyles: {},
        }),
      },
      pages: [
        page(
          { id: "p1", fill: "paper" },
          layer([
            layerItem(
              { inset: { top: 48, left: 32 } },
              box({ id: "corner-card", width: 220, height: 140, fill: "crimson" }),
            ),
          ]),
        ),
      ],
    });

    using compiled = compile(doc);
    const targets = compiled.targets();
    const video = { widthPx: 480, heightPx: 270, fps: 30 };
    const tl = solveVideoTimeline({
      storyboard: storyboard({
        scenes: [
          scene({
            pageId: "p1",
            beats: [
              beat({
                id: "zoom-corner",
                durationSec: 0.8,
                pauseAfter: 0,
                actions: [
                  {
                    effect: "zoom",
                    target: target.node("corner-card"),
                    paddingPt: 14,
                    durationSec: 0.6,
                    until: "sceneEnd",
                  },
                ],
              }),
            ],
          }),
        ],
      }),
      targets,
      video,
    });

    using session = openRasterSession(compiled, {
      size: { type: "canvas", width: video.widthPx, height: video.heightPx },
    });

    const centroids: (readonly [number, number])[] = [];
    let sawMatteOverlapUnderPageWidth = false;
    for (let f = 0; f <= 18; f += 2) {
      const unit = tl.stateAt(f);
      expect(unit.type).toBe("frame");
      if (unit.type === "frame") {
        const cam = unit.state.camera?.rect;
        if (cam !== undefined && cam.width < 612 && cam.x < -1) {
          sawMatteOverlapUnderPageWidth = true;
        }
        const frame = session.renderFrame(unit.page, unit.state);
        centroids.push(centroidOfRed(frame.data, frame.width, frame.height));
      }
    }

    expect(sawMatteOverlapUnderPageWidth).toBe(true);
    const first = centroids[0];
    const last = centroids.at(-1);
    expect(first).toBeDefined();
    expect(last).toBeDefined();
    if (first !== undefined && last !== undefined) {
      const dx = last[0] - first[0];
      const dy = last[1] - first[1];
      const len = Math.hypot(dx, dy);
      expect(len).toBeGreaterThan(20);
      const minX = Math.min(first[0], last[0]);
      const maxX = Math.max(first[0], last[0]);
      const minY = Math.min(first[1], last[1]);
      const maxY = Math.max(first[1], last[1]);
      for (const [cx, cy] of centroids) {
        // Rendered pixel centroid moves monotonically along the straight diagonal (within 1.5px rasterization quantization).
        expect(cx).toBeGreaterThanOrEqual(minX - 1.5);
        expect(cx).toBeLessThanOrEqual(maxX + 1.5);
        expect(cy).toBeGreaterThanOrEqual(minY - 1.5);
        expect(cy).toBeLessThanOrEqual(maxY + 1.5);
        const perpDev = Math.abs((cx - first[0]) * dy - (cy - first[1]) * dx) / len;
        expect(perpDev).toBeLessThan(1.5);
      }
    }
  });

  it("Intra-beat Zoom Scenario 5 E2E WASM raster: 3-stop horizontal pan and mid-flight matte-crossing interrupt render cleanly on 16:9 and portrait canvases with zero validate_camera errors", () => {
    const doc = document({
      defaultTheme: "letter",
      defaultPageSize: { width: 612, height: 792 },
      themes: {
        letter: theme({
          colors: {
            paper: "#FBF9F5",
            ink: "#111827",
            crimson: "#DC2626",
            blue: "#2563EB",
            green: "#16A34A",
          },
          fonts: { sans: ["Instrument Sans"] },
          textStyles: {
            body: { fontRole: "sans", size: 12, weight: 600, leading: 16, color: "ink" },
          },
          tableStyles: {},
        }),
      },
      pages: [
        page(
          { id: "p1", fill: "paper" },
          layer([
            layerItem(
              { inset: { top: 90, left: 32 } },
              box({ id: "left-card", width: 160, height: 180, fill: "crimson" }),
            ),
            layerItem(
              { inset: { top: 90, left: 226 } },
              box({ id: "mid-card", width: 160, height: 180, fill: "blue" }),
            ),
            layerItem(
              { inset: { top: 90, left: 420 } },
              box({ id: "right-card", width: 160, height: 180, fill: "green" }),
            ),
            layerItem(
              { inset: { top: 540, left: 380 } },
              box({ id: "bot-right-card", width: 190, height: 160, fill: "blue" }),
            ),
          ]),
        ),
      ],
    });

    using compiled = compile(doc);
    expect(compiled.diagnostics()).toEqual([]);
    const targets = compiled.targets();

    const sb = storyboard({
      defaults: { releaseDurationSec: 0.3 },
      scenes: [
        scene({
          pageId: "p1",
          beats: [
            // Beat 0: 3-stop horizontal equal-zoom rect-slice pan (left -> mid -> right)
            beat({
              id: "pan-3-stop",
              durationSec: 4.0,
              pauseAfter: 0.4,
              actions: [
                {
                  effect: "zoom",
                  rect: { x: 32, y: 80, width: 290, height: 252 },
                  paddingPt: 10,
                  at: 0,
                  untilAt: 0.35,
                  durationSec: 0.55,
                },
                {
                  effect: "zoom",
                  rect: { x: 161, y: 80, width: 290, height: 252 },
                  paddingPt: 10,
                  at: 0.35,
                  untilAt: 0.68,
                  durationSec: 0.55,
                },
                {
                  effect: "zoom",
                  rect: { x: 290, y: 80, width: 290, height: 252 },
                  paddingPt: 10,
                  at: 0.68,
                  until: "nextBeat",
                  durationSec: 0.55,
                },
              ],
            }),
            // Beat 1: Mid-flight interruption (Stop 1 durationSec=0.6 interrupted at at=0.1 -> tOffset=0.4s)
            beat({
              id: "mid-flight-int",
              durationSec: 4.0,
              pauseAfter: 0,
              actions: [
                {
                  effect: "zoom",
                  target: target.node("left-card"),
                  paddingPt: 14,
                  at: 0,
                  untilAt: 0.1,
                  durationSec: 0.6,
                },
                {
                  effect: "zoom",
                  target: target.node("bot-right-card"),
                  paddingPt: 14,
                  at: 0.1,
                  until: "sceneEnd",
                  durationSec: 0.6,
                },
              ],
            }),
          ],
        }),
      ],
    });

    for (const video of [
      { widthPx: 480, heightPx: 270, fps: 15 },
      { widthPx: 360, heightPx: 466, fps: 15 },
    ] as const) {
      const tl = solveVideoTimeline({ storyboard: sb, targets, video });
      using session = openRasterSession(compiled, {
        size: { type: "canvas", width: video.widthPx, height: video.heightPx },
      });

      // Render every unique FrameRun through real WASM validate_camera + tiny-skia
      for (const run of tl.renderPlan) {
        expect(run.unit.type).toBe("frame");
        if (run.unit.type === "frame") {
          const frame = session.renderFrame(run.unit.page, run.unit.state);
          expect(frame.width).toBe(video.widthPx);
          expect(frame.height).toBe(video.heightPx);
          expect(frame.data.byteLength).toBe(video.widthPx * video.heightPx * 4);
        }
      }

      // Pixel evidence across 3-stop pan: crimson dominates Stop 1, blue peaks on Stop 2, green dominates Stop 3
      const b0 = tl.scenes[0]?.beats[0];
      expect(b0).toBeDefined();
      if (b0 !== undefined) {
        const renderAtSec = (sec: number) => {
          const u = tl.stateAt(Math.round(sec * video.fps));
          expect(u.type).toBe("frame");
          if (u.type !== "frame") {
            throw new Error("expected frame");
          }
          return session.renderFrame(u.page, u.state);
        };
        const fStop1 = renderAtSec(1.0); // settled on left slice
        const fStop2 = renderAtSec(2.3); // settled on middle slice
        const fStop3 = renderAtSec(3.5); // settled on right slice

        const red1 = countRgbPixels(fStop1.data, isRedRgb);
        const green1 = countRgbPixels(fStop1.data, isGreenRgb);
        const blue2 = countRgbPixels(fStop2.data, isBlueRgb);
        const red3 = countRgbPixels(fStop3.data, isRedRgb);
        const green3 = countRgbPixels(fStop3.data, isGreenRgb);

        expect(red1).toBeGreaterThan(green1 * 2);
        expect(blue2).toBeGreaterThan(2000);
        expect(green3).toBeGreaterThan(red3 * 2);
        expect(diffRgbPixels(fStop1.data, fStop2.data)).toBeGreaterThan(5000);
        expect(diffRgbPixels(fStop2.data, fStop3.data)).toBeGreaterThan(5000);
      }

      // Mid-flight interrupt beat renders continuously before, at, and after tOffset = 0.4s
      const b1 = tl.scenes[0]?.beats[1];
      expect(b1).toBeDefined();
      if (b1 !== undefined) {
        const fBefore = tl.stateAt(b1.startFrame + 5);
        const fAt = tl.stateAt(b1.startFrame + 6); // tOffset = 0.4s
        const fSettled = tl.stateAt(b1.startFrame + 18); // settled on bot-right-card
        expect(fBefore.type).toBe("frame");
        expect(fAt.type).toBe("frame");
        expect(fSettled.type).toBe("frame");
        if (fBefore.type === "frame" && fAt.type === "frame" && fSettled.type === "frame") {
          const pxBefore = session.renderFrame(fBefore.page, fBefore.state);
          const pxAt = session.renderFrame(fAt.page, fAt.state);
          const pxSettled = session.renderFrame(fSettled.page, fSettled.state);
          expect(countRgbPixels(pxSettled.data, isBlueRgb)).toBeGreaterThan(
            countRgbPixels(pxBefore.data, isBlueRgb),
          );
          expect(diffRgbPixels(pxBefore.data, pxAt.data)).toBeGreaterThan(100);
          expect(diffRgbPixels(pxAt.data, pxSettled.data)).toBeGreaterThan(5000);
        }
      }
    }
  });

  it("Scenario 1 & 9: compiles multi-layer SVG cover via WASM, inventories targets(), and renders draw/reveal/highlight/emphasisBox/zoom with verified pixel deltas and resting parity", () => {
    const pngB64 = Buffer.from(VALID_PNG_1X1).toString("base64");
    const coverSvg = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 400 240" width="400" height="240">
      <rect x="0" y="0" width="400" height="240" fill="#0c1e35"/>
      <g id="bathy">
        <circle cx="100" cy="120" r="45" fill="none" stroke="#38bdf8" stroke-width="14"/>
        <circle cx="100" cy="120" r="45" fill="none" stroke="#0c1e35" stroke-width="8"/>
      </g>
      <g id="coast-layer">
        <path id="coast-a" d="M 30 50 L 180 50" stroke="#ef4444" stroke-width="4" fill="none" stroke-dasharray="6 3"/>
        <path id="coast-b" d="M 30 70 L 180 70" stroke="#ef4444" stroke-width="4" fill="none"/>
      </g>
      <g id="emblem">
        <rect id="emblem-box" x="220" y="40" width="80" height="50" fill="#2563eb"/>
      </g>
      <g id="beacon-a">
        <circle cx="310" cy="160" r="18" fill="#22c55e"/>
      </g>
      <image id="thumb" x="200" y="150" width="24" height="24" href="data:image/png;base64,${pngB64}"/>
      <path id="bleed" d="M -40 10 L 20 10 L 20 30 L -40 30 Z" fill="#94a3b8"/>
      <rect id="dup" x="370" y="10" width="10" height="10" fill="#ffffff"/>
      <rect id="dup" x="370" y="30" width="10" height="10" fill="#ffffff"/>
    </svg>`;

    const lightTheme = theme({
      colors: {
        bg: "#FFFFFF",
        ink: "#111827",
        accent: "#0F766E",
      },
      fonts: { sans: ["Instrument Sans"] },
      textStyles: {
        title: { fontRole: "sans", size: 20, weight: 700, leading: 24, color: "ink" },
      },
    });

    const doc = builtDocument({
      spec: document({
        defaultPageSize: { width: 480, height: 270 },
        themes: { light: lightTheme },
        defaultTheme: "light",
        pages: [
          page(
            { id: "cover", fill: "bg" },
            layer([
              layerItem(
                { inset: { top: 8, right: 0, bottom: 0, left: 20 } },
                text("title", "Oceanic Cover", { id: "cover-title" }),
              ),
              layerItem(
                { inset: { top: 8, right: 0, bottom: 0, left: 400 } },
                box({ width: 40, height: 20 }, image("photo", { id: "photo-png", fit: "contain" })),
              ),
              layerItem(
                { inset: { top: 30, right: 0, bottom: 0, left: 40 } },
                box(
                  { width: 400, height: 240 },
                  image("cover-svg", { id: "hero-svg", fit: "contain" }),
                ),
              ),
            ]),
          ),
        ],
      }),
      assets: {
        photo: assetBytes(VALID_PNG_1X1),
        "cover-svg": assetBytes(new TextEncoder().encode(coverSvg)),
      },
    });

    using compiled = compile(doc);
    expect(compiled.hasErrors()).toBe(false);

    // Scenario 1: WASM targets() emits ImageTargets for PNG and SVG with exact structure
    const targets = compiled.targets();
    const coverPage = targets.pages[0];
    expect(coverPage).toBeDefined();
    const pngNode = coverPage?.nodes.find((n) => n.id === "photo-png");
    expect(pngNode?.detail).toEqual({ type: "image", format: "png" });

    const svgNode = coverPage?.nodes.find((n) => n.id === "hero-svg");
    expect(svgNode?.detail?.type).toBe("image");
    if (svgNode?.detail?.type === "image") {
      expect(svgNode.detail.format).toBe("svg");
      expect(svgNode.detail.duplicateSvgIds).toEqual(["dup"]);
      const ids = svgNode.detail.svgElements?.map((e) => e.id) ?? [];
      expect(ids).toEqual([
        "bathy",
        "coast-layer",
        "coast-a",
        "coast-b",
        "emblem",
        "emblem-box",
        "beacon-a",
        "thumb",
        "bleed",
      ]);
      expect(svgNode.detail.svgElements?.find((e) => e.id === "thumb")?.kind).toBe("image");
      expect(svgNode.detail.svgElements?.find((e) => e.id === "coast-a")?.parentId).toBe(
        "coast-layer",
      );
      const bleedEl = svgNode.detail.svgElements?.find((e) => e.id === "bleed");
      expect(bleedEl?.rect.x).toBeGreaterThanOrEqual(40);
      expect(bleedEl?.rect.width).toBeCloseTo(20, 1);
    }

    // Scenario 9: Multi-layer storyboard exercising draw (traceThenFill/fade, sequential/parallel),
    // reveal, highlight (mixed node + svgElement), emphasisBox, and zoom through openRasterSession.
    const sb = storyboard({
      defaults: { releaseDurationSec: 0.2 },
      scenes: [
        scene({
          pageId: "cover",
          beats: [
            {
              id: "b1-draw",
              durationSec: 1.0,
              pauseAfter: 0.2,
              actions: [
                {
                  effect: "draw",
                  target: target.svgElement("hero-svg", "coast-layer"),
                  fillMode: "fade",
                  order: "parallel",
                  durationSec: 0.8,
                },
                {
                  effect: "draw",
                  target: target.svgElement("hero-svg", "emblem"),
                  fillMode: "traceThenFill",
                  order: "sequential",
                  durationSec: 0.8,
                },
                {
                  effect: "reveal",
                  target: target.svgElement("hero-svg", "bathy"),
                  from: "none",
                  durationSec: 0.8,
                },
              ],
            },
            {
              id: "b2-focus",
              durationSec: 1.0,
              pauseAfter: 0.4,
              actions: [
                {
                  effect: "highlight",
                  targets: [target.node("cover-title"), target.svgElement("hero-svg", "beacon-a")],
                  dimOpacity: 0.3,
                  padding: 4,
                  radius: 4,
                  until: "nextBeat",
                },
                {
                  effect: "emphasisBox",
                  target: target.svgElement("hero-svg", "beacon-a"),
                  strokeColor: "#22C55E",
                  until: "nextBeat",
                },
                {
                  effect: "zoom",
                  target: target.svgElement("hero-svg", "beacon-a"),
                  until: "nextBeat",
                  durationSec: 0.4,
                },
              ],
            },
            {
              id: "b3-rest",
              durationSec: 0.6,
              pauseAfter: 0.4,
              actions: [],
            },
          ],
        }),
      ],
    });

    const video = { widthPx: 480, heightPx: 270, fps: 10 };
    const audit = auditVideoTimeline({ storyboard: sb, targets, video });
    expect(audit.hasErrors).toBe(false);

    const tl = solveVideoTimeline({ storyboard: sb, targets, video });
    using session = openRasterSession(compiled, {
      size: { type: "canvas", width: video.widthPx, height: video.heightPx },
    });

    const restingFrame = session.renderFrame(1);

    // Frame 0 (start of beat 1): coast-layer, emblem, bathy at 0 -> significantly fewer red/blue pixels than resting
    const u0 = tl.stateAt(0);
    const uMidDraw = tl.stateAt(4); // t = 0.4s: mid draw & mid bathy fade
    const uFocus = tl.stateAt(17); // t = 1.7s: settled highlight + emphasisBox + zoom on beacon-a
    const uEnd = tl.stateAt(tl.totalFrames - 1); // resting tail

    expect(u0.type).toBe("frame");
    expect(uMidDraw.type).toBe("frame");
    expect(uFocus.type).toBe("frame");
    expect(uEnd.type).toBe("frame");

    if (
      u0.type === "frame" &&
      uMidDraw.type === "frame" &&
      uFocus.type === "frame" &&
      uEnd.type === "frame"
    ) {
      const f0 = session.renderFrame(u0.page, u0.state);
      const fMid = session.renderFrame(uMidDraw.page, uMidDraw.state);
      const fFocus = session.renderFrame(uFocus.page, uFocus.state);
      const fEnd = session.renderFrame(uEnd.page, uEnd.state);
      const fMidRepeat = session.renderFrame(uMidDraw.page, uMidDraw.state);

      // Determinism: identical RGBA8 bytes across repeated WASM renders
      expect(fMid.data).toEqual(fMidRepeat.data);

      // Progressive draw & reveal deltas: 0 < mid < resting (red coast-layer + blue emblem)
      const red0 = countRgbPixels(f0.data, isRedRgb);
      const redMid = countRgbPixels(fMid.data, isRedRgb);
      const redRest = countRgbPixels(restingFrame.data, isRedRgb);
      expect(red0).toBe(0);
      expect(redMid).toBeGreaterThan(0);
      expect(redMid).toBeLessThan(redRest);

      const blue0 = countRgbPixels(f0.data, isBlueRgb);
      const blueMid = countRgbPixels(fMid.data, isBlueRgb);
      const blueRest = countRgbPixels(restingFrame.data, isBlueRgb);
      expect(blue0).toBe(0);
      expect(blueMid).toBeGreaterThan(0);
      expect(blueMid).toBeLessThan(blueRest);

      // Spotlight + emphasisBox + zoom frame shifts pixels massively and enlarges green beacon
      expect(diffRgbPixels(fFocus.data, restingFrame.data)).toBeGreaterThan(5000);
      expect(countRgbPixels(fFocus.data, isGreenRgb)).toBeGreaterThan(
        countRgbPixels(restingFrame.data, isGreenRgb) * 2,
      );

      // Resting tail matches resting renderFrame(1) bit-for-bit
      expect(fEnd.data).toEqual(restingFrame.data);
    }
  }, 15_000);

  it("Scenario 8: renders pre-framed zoom(durationSec: 0) transitions and Sankey path hop/reveal/highlight frames cleanly through Rust RasterSession", () => {
    const doc = document({
      defaultPageSize: { width: 960, height: 540 },
      defaultTheme: "base",
      themes: {
        base: theme({
          colors: {
            bg: "#E2E8F0",
            darkBg: "#0F172A",
            ink: "#0F172A",
            white: "#FFFFFF",
            muted: "#64748B",
            border: "#CBD5E1",
            red: "#DC2626",
            blue: "#2563EB",
            green: "#16A34A",
            amber: "#D97706",
          },
          fonts: { sans: ["Instrument Sans"] },
          textStyles: {
            title: { fontRole: "sans", size: 22, weight: 700, leading: 26, color: "white" },
            head: { fontRole: "sans", size: 16, weight: 700, leading: 20, color: "ink" },
            body: { fontRole: "sans", size: 10, weight: 400, leading: 13, color: "ink" },
          },
          chart: {
            fontRole: "sans",
            series: ["blue", "green", "red", "amber"],
            actualColor: "blue",
            forecastColor: "green",
            positiveColor: "green",
            negativeColor: "red",
            mutedBarColor: "muted",
            axisColor: "ink",
            gridColor: "border",
            labelColor: "ink",
            mutedLabelColor: "muted",
            forecastZoneFill: "bg",
            legendCardFill: "white",
            legendCardBorder: "border",
            calloutFill: "bg",
            referenceLineColor: "muted",
            markerHaloColor: "white",
            compactThresholds: { narrowWidth: 260, shortHeight: 150 },
            minPlotSize: { width: 80, height: 50 },
            typography: {
              regular: { tickSize: 8.5, axisLabelSize: 9, valueSize: 8.5, legendSize: 8.5 },
              compact: { tickSize: 7, axisLabelSize: 7.5, valueSize: 7, legendSize: 7 },
            },
          },
        }),
      },
      pages: [
        page(
          { id: "intro", size: { width: 960, height: 540 }, fill: "darkBg" },
          box(
            { id: "intro-card", padding: 32, align: "center", valign: "center" },
            text("title", "Quarterly Flow"),
          ),
        ),
        page(
          { id: "flow", size: { width: 612, height: 792 }, fill: "bg" },
          box(
            { padding: 24, align: "stretch", valign: "stretch" },
            stack({ gap: 16, align: "stretch" }, [
              box(
                {
                  id: "hero-band",
                  padding: 16,
                  fill: "white",
                  height: 280,
                  align: "stretch",
                  valign: "stretch",
                },
                chart(
                  sankey({
                    stages: [
                      sankeyStage([sankeyNode("rev", "Revenue", { color: "red" })], {
                        label: "In",
                      }),
                      sankeyStage([sankeyNode("gp", "Gross Profit", { color: "green" })], {
                        label: "Mid",
                      }),
                      sankeyStage(
                        [
                          sankeyNode("rd", "R&D", { color: "blue" }),
                          sankeyNode("sga", "SG&A", { color: "amber" }),
                        ],
                        { label: "Out" },
                      ),
                    ],
                    links: [
                      sankeyLink("rev", "gp", 100),
                      sankeyLink("gp", "rd", 60),
                      sankeyLink("gp", "sga", 40),
                    ],
                    valueFmt: "${:.0f}M",
                    nodeLabels: "nameAndValue",
                    linkColorMode: "source",
                    fillOpacity: 0.65,
                  }),
                  { id: "sk" },
                ),
              ),
              box(
                { id: "footer-card", padding: 12, fill: "white", height: 80 },
                text("head", "Margin Breakdown"),
              ),
            ]),
          ),
        ),
      ],
    });

    using compiled = compile(doc);
    expect(compiled.diagnostics()).toEqual([]);
    const targets = compiled.targets();

    const sb = storyboard({
      scenes: [
        scene({
          pageId: "intro",
          transition: { type: "slide", direction: "left", durationSec: 0.3 },
          beats: [{ id: "b-intro", durationSec: 0.2, pauseAfter: 0.4 }],
        }),
        scene({
          pageId: "flow",
          beats: [
            {
              // Beat 0: pre-framed zoom(durationSec: 0) + spine revealChart
              id: "b-spine",
              durationSec: 1.2,
              pauseAfter: 0,
              actions: [
                {
                  effect: "zoom",
                  target: target.node("hero-band"),
                  paddingPt: 6,
                  delaySec: 0,
                  durationSec: 0,
                  until: "sceneEnd",
                },
                {
                  effect: "revealChart",
                  target: target.sankeyPath("sk", ["rev", "gp"]),
                  durationSec: 0.3,
                },
              ],
            },
            {
              // Beat 1: concurrent branches (`staggerSec: 0`) skipping `gp` + reveal on footer
              id: "b-branches",
              durationSec: 1.0,
              pauseAfter: 0,
              actions: [
                {
                  effect: "revealChart",
                  targets: [
                    target.sankeyPath("sk", ["gp", "rd"]),
                    target.sankeyPath("sk", ["gp", "sga"]),
                  ],
                  staggerSec: 0,
                  durationSec: 0.3,
                },
              ],
            },
            {
              // Beat 2: highlight on branching sankeyPath targets[]
              id: "b-focus",
              durationSec: 0.8,
              pauseAfter: 0,
              actions: [
                {
                  effect: "highlight",
                  targets: [
                    target.sankeyPath("sk", ["rev", "gp", "rd"]),
                    target.sankeyNode("sk", "gp"),
                  ],
                  dimOpacity: 0.2,
                  until: "sceneEnd",
                },
              ],
            },
          ],
        }),
      ],
    });

    const video = { widthPx: 480, heightPx: 270, fps: 10 } as const;
    const audit = auditVideoTimeline({ storyboard: sb, targets, video });
    expect(audit.hasErrors).toBe(false);

    const tl = solveVideoTimeline({ storyboard: sb, targets, video });
    using session = openRasterSession(compiled, {
      size: { type: "canvas", width: video.widthPx, height: video.heightPx },
    });

    const sc0 = tl.scenes[0];
    const sc1 = tl.scenes[1];
    expect(sc0).toBeDefined();
    expect(sc1).toBeDefined();
    if (sc0 === undefined || sc1 === undefined) {
      return;
    }

    // 1. Cross-page transition validates & renders cleanly, and `toState` pixels match Scene 1 frame 0 bit-for-bit
    const trUnit = tl.stateAt(sc0.transitionStartFrame);
    const sc1F0Unit = tl.stateAt(sc1.startFrame);
    expect(trUnit.type).toBe("transition");
    expect(sc1F0Unit.type).toBe("frame");
    if (trUnit.type === "transition" && sc1F0Unit.type === "frame") {
      const trFrame = session.renderTransition(trUnit.fromPage, trUnit.toPage, trUnit.transition);
      expect(trFrame.width).toBe(480);
      expect(trFrame.height).toBe(270);

      const toFrame = session.renderFrame(trUnit.toPage, trUnit.transition.toState);
      const sc1F0 = session.renderFrame(sc1F0Unit.page, sc1F0Unit.state);
      expect(Buffer.from(toFrame.data).equals(Buffer.from(sc1F0.data))).toBe(true);

      // Pre-framed zoomed portrait page replaces the resting left pillarbox matte (`#E2E8F0`) at
      // (x=40, y=135) with the zoomed `#FFFFFF` hero-band card across the 16:9 canvas.
      const restPage2 = session.renderFrame(2);
      const matteIdx = (135 * 480 + 40) * 4;
      expect([
        restPage2.data[matteIdx],
        restPage2.data[matteIdx + 1],
        restPage2.data[matteIdx + 2],
      ]).toEqual([0xe2, 0xe8, 0xf0]);
      expect([
        toFrame.data[matteIdx],
        toFrame.data[matteIdx + 1],
        toFrame.data[matteIdx + 2],
      ]).toEqual([0xff, 0xff, 0xff]);
      expect(diffRgbPixels(toFrame.data, restPage2.data)).toBeGreaterThan(20_000);
    }

    // 2. Sankey path hop reveal progression & spotlight pixel deltas pass Rust validate_frame_state
    const b0 = sc1.beats[0];
    const b1 = sc1.beats[1];
    const b2 = sc1.beats[2];
    expect(b0).toBeDefined();
    expect(b1).toBeDefined();
    expect(b2).toBeDefined();
    if (b0 !== undefined && b1 !== undefined && b2 !== undefined) {
      const uStart = tl.stateAt(b0.startFrame); // t=0 into beat 0: rev & gp hidden
      const uSpineDone = tl.stateAt(b0.endFrame - 1); // spine settled, rd/sga hidden
      const uBranchMid = tl.stateAt(b1.startFrame + 1); // t=0.1s into beat 1: links wiping immediately
      const uBranchDone = tl.stateAt(b1.endFrame - 1); // all nodes & links settled
      const uSpotlight = tl.stateAt(b2.endFrame - 1); // rev->gp->rd spotlighted, gp->sga & sga dimmed

      expect(uStart.type).toBe("frame");
      expect(uSpineDone.type).toBe("frame");
      expect(uBranchMid.type).toBe("frame");
      expect(uBranchDone.type).toBe("frame");
      expect(uSpotlight.type).toBe("frame");

      if (
        uStart.type === "frame" &&
        uSpineDone.type === "frame" &&
        uBranchMid.type === "frame" &&
        uBranchDone.type === "frame" &&
        uSpotlight.type === "frame"
      ) {
        const fStart = session.renderFrame(uStart.page, uStart.state);
        const fSpineDone = session.renderFrame(uSpineDone.page, uSpineDone.state);
        const fBranchMid = session.renderFrame(uBranchMid.page, uBranchMid.state);
        const fBranchDone = session.renderFrame(uBranchDone.page, uBranchDone.state);
        const fSpotlight = session.renderFrame(uSpotlight.page, uSpotlight.state);

        expect(diffRgbPixels(fStart.data, fSpineDone.data)).toBeGreaterThan(500);
        expect(diffRgbPixels(fSpineDone.data, fBranchMid.data)).toBeGreaterThan(100);
        expect(diffRgbPixels(fBranchMid.data, fBranchDone.data)).toBeGreaterThan(500);
        expect(diffRgbPixels(fBranchDone.data, fSpotlight.data)).toBeGreaterThan(300);
      }
    }

    // 3. `reveal` on `sankeyPath` (opacity + translateY) also validates & renders cleanly in Rust
    const revealPathSb = storyboard({
      scenes: [
        scene({
          pageId: "flow",
          beats: [
            {
              durationSec: 0.6,
              pauseAfter: 0,
              actions: [
                {
                  effect: "reveal",
                  target: target.sankeyPath("sk", ["rev", "gp", "rd"]),
                  from: "up",
                  durationSec: 0.4,
                },
              ],
            },
          ],
        }),
      ],
    });
    const revealPathTl = solveVideoTimeline({ storyboard: revealPathSb, targets, video });
    const rpU0 = revealPathTl.stateAt(0);
    const rpUMid = revealPathTl.stateAt(2);
    const rpUEnd = revealPathTl.stateAt(5);
    if (rpU0.type === "frame" && rpUMid.type === "frame" && rpUEnd.type === "frame") {
      const f0 = session.renderFrame(rpU0.page, rpU0.state);
      const fMid = session.renderFrame(rpUMid.page, rpUMid.state);
      const fEnd = session.renderFrame(rpUEnd.page, rpUEnd.state);
      expect(diffRgbPixels(f0.data, fMid.data)).toBeGreaterThan(100);
      expect(diffRgbPixels(fMid.data, fEnd.data)).toBeGreaterThan(100);
    }
  });

  it("Scenario 6: renders chart sub-target and sankeyPath zoom (with highlight & emphasisBox) end-to-end through WASM RasterSession with resting parity after release", () => {
    const doc = document({
      defaultPageSize: { width: 960, height: 540 },
      defaultTheme: "base",
      themes: {
        base: theme({
          colors: {
            bg: "#F8FAFC",
            white: "#FFFFFF",
            ink: "#0F172A",
            muted: "#64748B",
            border: "#CBD5E1",
            red: "#DC2626",
            blue: "#2563EB",
            green: "#16A34A",
            amber: "#D97706",
          },
          fonts: { sans: ["Instrument Sans"] },
          textStyles: {
            head: { fontRole: "sans", size: 16, weight: 700, leading: 20, color: "ink" },
            body: { fontRole: "sans", size: 10, weight: 400, leading: 13, color: "ink" },
          },
          chart: {
            fontRole: "sans",
            series: ["blue", "green", "red", "amber"],
            actualColor: "blue",
            forecastColor: "green",
            positiveColor: "green",
            negativeColor: "red",
            mutedBarColor: "muted",
            axisColor: "ink",
            gridColor: "border",
            labelColor: "ink",
            mutedLabelColor: "muted",
            forecastZoneFill: "bg",
            legendCardFill: "white",
            legendCardBorder: "border",
            calloutFill: "bg",
            referenceLineColor: "muted",
            markerHaloColor: "white",
            compactThresholds: { narrowWidth: 260, shortHeight: 150 },
            minPlotSize: { width: 80, height: 50 },
            typography: {
              regular: { tickSize: 8.5, axisLabelSize: 9, valueSize: 8.5, legendSize: 8.5 },
              compact: { tickSize: 7, axisLabelSize: 7.5, valueSize: 7, legendSize: 7 },
            },
          },
        }),
      },
      pages: [
        page(
          { id: "charts", fill: "bg" },
          box(
            { padding: 24, align: "stretch", valign: "start" },
            stack({ gap: 16, align: "stretch" }, [
              text("head", "Revenue Flow & Quarterly Trend"),
              box(
                { height: 220, align: "stretch", valign: "stretch" },
                row({ gap: 20, valign: "stretch" }, [
                  {
                    size: { type: "flex", weight: 1 },
                    node: box(
                      { padding: 14, fill: "white", align: "stretch", valign: "stretch" },
                      chart(
                        sankey({
                          stages: [
                            sankeyStage([sankeyNode("rev", "Revenue", { color: "red" })], {
                              label: "In",
                            }),
                            sankeyStage([sankeyNode("gp", "Gross Profit", { color: "green" })], {
                              label: "Mid",
                            }),
                            sankeyStage(
                              [
                                sankeyNode("rd", "R&D", { color: "blue" }),
                                sankeyNode("sga", "SG&A", { color: "amber" }),
                              ],
                              { label: "Out" },
                            ),
                          ],
                          links: [
                            sankeyLink("rev", "gp", 100),
                            sankeyLink("gp", "rd", 60),
                            sankeyLink("gp", "sga", 40),
                          ],
                          valueFmt: "${:.0f}M",
                          nodeLabels: "nameAndValue",
                          linkColorMode: "source",
                          fillOpacity: 0.65,
                        }),
                        { id: "sk" },
                      ),
                    ),
                  },
                  {
                    size: { type: "flex", weight: 1 },
                    node: box(
                      { padding: 14, fill: "white", align: "stretch", valign: "stretch" },
                      chart(
                        timelineBars({
                          categories: ["Q1", "Q2", "Q3"],
                          values: [80, 140, 110],
                          showValues: true,
                        }),
                        { id: "bars" },
                      ),
                    ),
                  },
                ]),
              ),
            ]),
          ),
        ),
      ],
    });

    using compiled = compile(doc);
    expect(compiled.diagnostics()).toEqual([]);
    const targets = compiled.targets();

    // Verify real WASM targets() decodes frozen positive-area ChartTargetEntry.rect on both charts.
    const page0 = targets.pages[0];
    const skNode = page0?.nodes.find((n) => n.id === "sk");
    const barsNode = page0?.nodes.find((n) => n.id === "bars");
    expect(skNode?.detail?.type).toBe("chart");
    expect(barsNode?.detail?.type).toBe("chart");
    if (skNode?.detail?.type === "chart") {
      for (const entry of skNode.detail.targets) {
        expect(entry.rect).toBeDefined();
        expect(Object.isFrozen(entry.rect)).toBe(true);
        expect(entry.rect?.width).toBeGreaterThan(0);
        expect(entry.rect?.height).toBeGreaterThan(0);
      }
    }
    if (barsNode?.detail?.type === "chart") {
      for (const entry of barsNode.detail.targets) {
        expect(entry.rect).toBeDefined();
        expect(Object.isFrozen(entry.rect)).toBe(true);
        expect(entry.rect?.width).toBeGreaterThan(0);
        expect(entry.rect?.height).toBeGreaterThan(0);
      }
    }

    const sb = storyboard({
      scenes: [
        scene({
          pageId: "charts",
          beats: [
            {
              id: "b-sankey-path",
              durationSec: 1.2,
              pauseAfter: 0,
              actions: [
                {
                  effect: "zoom",
                  target: target.sankeyPath("sk", ["rev", "gp", "rd"]),
                  paddingPt: 16,
                  maxZoom: 2.8,
                  durationSec: 0.3,
                  until: "nextBeat",
                },
                {
                  effect: "highlight",
                  target: target.sankeyPath("sk", ["rev", "gp", "rd"]),
                  dimOpacity: 0.2,
                  until: "nextBeat",
                },
              ],
            },
            {
              id: "b-sankey-node",
              durationSec: 1.2,
              pauseAfter: 0,
              actions: [
                {
                  effect: "zoom",
                  target: target.sankeyNode("sk", "rev"),
                  paddingPt: 16,
                  maxZoom: 3.0,
                  durationSec: 0.3,
                  until: "nextBeat",
                },
                {
                  effect: "emphasisBox",
                  target: target.sankeyNode("sk", "rev"),
                  style: "box",
                  strokeColor: "#DC2626",
                  until: "nextBeat",
                },
              ],
            },
            {
              id: "b-bar-and-release",
              durationSec: 1.6,
              pauseAfter: 0,
              actions: [
                {
                  effect: "zoom",
                  target: target.bar("bars", "Q2"),
                  paddingPt: 18,
                  maxZoom: 3.0,
                  durationSec: 0.3,
                  at: 0,
                  untilAt: 0.5,
                },
                {
                  effect: "highlight",
                  target: target.bar("bars", "Q2"),
                  dimOpacity: 0.25,
                  at: 0,
                  untilAt: 0.5,
                },
                {
                  effect: "emphasisBox",
                  target: target.bar("bars", "Q2"),
                  style: "box",
                  strokeColor: "#2563EB",
                  at: 0,
                  untilAt: 0.5,
                },
              ],
            },
          ],
        }),
      ],
    });

    const video = { widthPx: 480, heightPx: 270, fps: 10 } as const;
    const audit = auditVideoTimeline({ storyboard: sb, targets, video });
    expect(audit.hasErrors).toBe(false);

    const tl = solveVideoTimeline({ storyboard: sb, targets, video });
    using session = openRasterSession(compiled, {
      size: { type: "canvas", width: video.widthPx, height: video.heightPx },
    });

    const resting = session.renderFrame(1);

    // Render EVERY frame across all 3 beats — zero INVALID_FRAME_STATE errors.
    for (let f = 0; f < tl.totalFrames; f += 1) {
      const unit = tl.stateAt(f);
      expect(unit.type).toBe("frame");
      if (unit.type === "frame") {
        const rendered = session.renderFrame(unit.page, unit.state);
        expect(rendered.width).toBe(480);
        expect(rendered.height).toBe(270);
      }
    }

    // Verify zoomed framing produces real pixel expansion for sankeyPath, sankeyNode, and bar.
    const uPath = tl.stateAt(6); // t = 0.6s: settled sankeyPath zoom + highlight
    const uNode = tl.stateAt(18); // t = 1.8s: settled sankeyNode("rev") zoom + emphasisBox
    const uBar = tl.stateAt(28); // t = 2.8s: settled bar("Q2") zoom + highlight + emphasisBox
    const uReleased = tl.stateAt(tl.totalFrames - 1); // t = 3.9s: fully released back to resting

    expect(uPath.type).toBe("frame");
    expect(uNode.type).toBe("frame");
    expect(uBar.type).toBe("frame");
    expect(uReleased.type).toBe("frame");

    if (
      uPath.type === "frame" &&
      uNode.type === "frame" &&
      uBar.type === "frame" &&
      uReleased.type === "frame"
    ) {
      expect(uPath.state.camera).toBeDefined();
      expect(uNode.state.camera).toBeDefined();
      expect(uBar.state.camera).toBeDefined();
      expect(uReleased.state.camera).toBeUndefined();
      expect(uReleased.state).toEqual({});

      const fPath = session.renderFrame(uPath.page, uPath.state);
      const fNode = session.renderFrame(uNode.page, uNode.state);
      const fBar = session.renderFrame(uBar.page, uBar.state);
      const fReleased = session.renderFrame(uReleased.page, uReleased.state);

      // Zoomed sankeyNode("rev", red) enlarges red pixels significantly over resting.
      const restRed = countRgbPixels(resting.data, isRedRgb);
      const nodeZoomRed = countRgbPixels(fNode.data, isRedRgb);
      expect(nodeZoomRed).toBeGreaterThan(restRed * 2);

      // Zoomed bar("Q2", blue) enlarges blue pixels significantly over resting.
      const restBlue = countRgbPixels(resting.data, isBlueRgb);
      const barZoomBlue = countRgbPixels(fBar.data, isBlueRgb);
      expect(barZoomBlue).toBeGreaterThan(restBlue * 2);

      // Zoomed sankeyPath frames distinct viewport from both resting and bar zoom.
      expect(diffRgbPixels(fPath.data, resting.data)).toBeGreaterThan(10_000);
      expect(diffRgbPixels(fPath.data, fBar.data)).toBeGreaterThan(10_000);

      // After release, rendered frame matches resting bit-for-bit.
      expect(Buffer.from(fReleased.data).equals(Buffer.from(resting.data))).toBe(true);
    }
  }, 15_000);

  it("reveals asymmetric diverging footballField outward from midpoint seam with zero gap and dims cleanly under highlight", () => {
    const lightTheme = theme({
      colors: {
        bg: "#FFFFFF",
        ink: "#111827",
        muted: "#6B7280",
        border: "#D1D5DB",
        accent: "#2563EB",
        pos: "#16A34A",
        neg: "#DC2626",
      },
      fonts: { sans: ["Instrument Sans"] },
      textStyles: {
        body: { fontRole: "sans", size: 10, weight: 400, leading: 14, color: "ink" },
      },
      tableStyles: {},
      chart: {
        fontRole: "sans",
        series: ["accent", "pos", "neg"],
        actualColor: "accent",
        forecastColor: "accent",
        positiveColor: "pos",
        negativeColor: "neg",
        mutedBarColor: "muted",
        axisColor: "border",
        gridColor: "border",
        labelColor: "ink",
        mutedLabelColor: "muted",
        forecastZoneFill: "bg",
        legendCardFill: "bg",
        legendCardBorder: "border",
        calloutFill: "bg",
        referenceLineColor: "neg",
        markerHaloColor: "bg",
        compactThresholds: { narrowWidth: 200, shortHeight: 120 },
        minPlotSize: { width: 60, height: 40 },
        typography: {
          regular: { tickSize: 8, axisLabelSize: 8.5, valueSize: 8, legendSize: 8 },
          compact: { tickSize: 7, axisLabelSize: 7.5, valueSize: 7, legendSize: 7 },
        },
      },
    });

    const doc = document({
      defaultPageSize: { width: 480, height: 270 },
      themes: { light: lightTheme },
      defaultTheme: "light",
      pages: [
        makeRevealChartPage(
          "p-div-ff",
          chart(
            footballField({
              colorMode: "diverging",
              ranges: [
                { label: "Asymmetric", low: 10, high: 90, midpoint: 30 },
                { label: "Peer", low: 20, high: 80, midpoint: 50 },
              ],
              lowLabel: "Downside",
              highLabel: "Upside",
              midpointLabel: "Base",
              xLim: [0, 100],
            }),
            { id: "c-div-ff" },
          ),
        ),
      ],
    });

    using compiled = compile(doc);
    expect(compiled.diagnostics()).toEqual([]);

    const sb = storyboard({
      video: { widthPx: 960, heightPx: 540, fps: 30 },
      scenes: [
        scene({
          pageId: "p-div-ff",
          beats: [
            beat({
              id: "b-reveal",
              durationSec: 1.0,
              pauseAfter: 0.2,
              actions: [{ effect: "revealChart", target: target.node("c-div-ff") }],
            }),
            beat({
              id: "b-focus",
              durationSec: 1.0,
              pauseAfter: 0.2,
              actions: [
                {
                  effect: "highlight",
                  target: target.range("c-div-ff", "Peer"),
                  dimOpacity: 0.35,
                  until: "sceneEnd",
                },
              ],
            }),
          ],
        }),
      ],
    });

    const video = { widthPx: 960, heightPx: 540, fps: 30 } as const;
    const targets = compiled.targets();
    const audit = auditVideoTimeline({ storyboard: sb, targets, video });
    expect(audit.hasErrors).toBe(false);

    const solved = solveVideoTimeline({ storyboard: sb, targets, video });

    using session = openRasterSession(compiled, {
      size: { type: "canvas", width: video.widthPx, height: video.heightPx },
    });
    const resting = session.renderFrame(1);

    // Locate Row 0's upper bar scanline (strictly above midpoint diamond) via red pixels.
    const chartDetail = targets.pages[0]?.nodes.find((n) => n.id === "c-div-ff")?.detail;
    expect(chartDetail?.type).toBe("chart");
    const r0Rect =
      chartDetail?.type === "chart"
        ? chartDetail.targets.find((t) => t.target.kind === "range" && t.target.rangeIndex === 0)
            ?.rect
        : undefined;
    expect(r0Rect).toBeDefined();
    const scale = 2;
    const rx0 = Math.floor((r0Rect?.x ?? 0) * scale);
    const rx1 = Math.ceil(((r0Rect?.x ?? 0) + (r0Rect?.width ?? 0)) * scale);
    const ry0 = Math.floor((r0Rect?.y ?? 0) * scale);
    const ry1 = Math.ceil(((r0Rect?.y ?? 0) + (r0Rect?.height ?? 0)) * scale);

    let barTop = -1;
    for (let y = ry0; y < ry1; y += 1) {
      let reds = 0;
      for (let x = rx0; x < rx1; x += 1) {
        const [r, g, b] = readRgbPixel(resting.data, resting.width, x, y);
        if (isRedRgb(r, g, b)) reds += 1;
      }
      if (reds > 20) {
        barTop = y;
        break;
      }
    }
    expect(barTop).toBeGreaterThan(0);
    const yProbe = barTop + 2;

    const scanRow = (rgba: Uint8Array, width: number) => {
      let rMin = Infinity;
      let rMax = -1;
      let gMin = Infinity;
      let gMax = -1;
      for (let x = rx0; x < rx1; x += 1) {
        const [r, g, b] = readRgbPixel(rgba, width, x, yProbe);
        if (isRedRgb(r, g, b)) {
          rMin = Math.min(rMin, x);
          rMax = Math.max(rMax, x);
        }
        if (isGreenRgb(r, g, b)) {
          gMin = Math.min(gMin, x);
          gMax = Math.max(gMax, x);
        }
      }
      expect(rMin).toBeLessThanOrEqual(rMax);
      expect(gMin).toBeLessThanOrEqual(gMax);
      for (let x = rMin; x <= gMax; x += 1) {
        const [r, g, b] = readRgbPixel(rgba, width, x, yProbe);
        expect(r > 245 && g > 245 && b > 245).toBe(false);
      }
      return { rMin, rMax, gMin, gMax, seam: 0.5 * (rMax + gMin) };
    };

    const restScan = scanRow(resting.data, resting.width);

    // Mid-reveal frame (frame 4 @ 30fps -> t = 0.133s, Range 0 durationSec = 0.4s -> u = 0.333):
    // Shape scales with baseline anchor, keeping seam pinned at resting x_mid with zero white gap.
    const midUnit = solved.stateAt(4);
    expect(midUnit.type).toBe("frame");
    if (midUnit.type === "frame") {
      const shapeOv = midUnit.state.overrides?.find(
        (o) =>
          o.target.type === "chart" &&
          o.target.target.kind === "range" &&
          o.target.target.rangeIndex === 0 &&
          o.target.part === "shape",
      );
      expect(shapeOv?.transform?.anchor).toEqual({ type: "baseline" });
      const midFrame = session.renderFrame(midUnit.page, midUnit.state);
      const midScan = scanRow(midFrame.data, midFrame.width);
      expect(Math.abs(midScan.seam - restScan.seam)).toBeLessThanOrEqual(1.0);
      expect(midScan.rMin).toBeGreaterThan(restScan.rMin + 2);
      expect(midScan.gMax).toBeLessThan(restScan.gMax - 2);
    }

    // Settled reveal frame (frame 24 @ 30fps -> t = 0.8s): matches resting byte-for-byte.
    const settledUnit = solved.stateAt(24);
    expect(settledUnit.type).toBe("frame");
    if (settledUnit.type === "frame") {
      expect(settledUnit.state).toEqual({});
      const settledFrame = session.renderFrame(settledUnit.page, settledUnit.state);
      expect(Buffer.from(settledFrame.data).equals(Buffer.from(resting.data))).toBe(true);
    }

    // Highlight beat (frame 48 @ 30fps -> t = 1.6s, Peer focused -> Row 0 dimmed to 0.35):
    // isolated opacity layer produces zero double-paint darkening and zero white gap across seam.
    const dimUnit = solved.stateAt(48);
    expect(dimUnit.type).toBe("frame");
    if (dimUnit.type === "frame") {
      const dimFrame = session.renderFrame(dimUnit.page, dimUnit.state);
      const dimLow = readRgbPixel(dimFrame.data, dimFrame.width, restScan.rMin + 4, yProbe);
      const dimHigh = readRgbPixel(dimFrame.data, dimFrame.width, restScan.gMax - 4, yProbe);
      const minDimSum = Math.min(
        dimLow[0] + dimLow[1] + dimLow[2],
        dimHigh[0] + dimHigh[1] + dimHigh[2],
      );
      const seamCol = Math.round(restScan.seam);
      for (let x = seamCol - 3; x <= seamCol + 3; x += 1) {
        const p = readRgbPixel(dimFrame.data, dimFrame.width, x, yProbe);
        expect(p[0] + p[1] + p[2]).toBeGreaterThanOrEqual(minDimSum - 6);
        expect(p[0] > 245 && p[1] > 245 && p[2] > 245).toBe(false);
      }
    }
  }, 15_000);
});

function makeRevealChartPage(pageId: string, chartNode: ReturnType<typeof chart>) {
  return page({ id: pageId, fill: "bg" }, box({ padding: 20, width: 480, height: 270 }, chartNode));
}

function centroidOfRed(rgba: Uint8Array, w: number, h: number): readonly [number, number] {
  let sx = 0;
  let sy = 0;
  let n = 0;
  for (let y = 0; y < h; y += 1) {
    for (let x = 0; x < w; x += 1) {
      const idx = (y * w + x) * 4;
      if (isRedRgb(rgba[idx] ?? 0, rgba[idx + 1] ?? 0, rgba[idx + 2] ?? 0)) {
        sx += x;
        sy += y;
        n += 1;
      }
    }
  }
  expect(n).toBeGreaterThan(200);
  return [sx / n, sy / n];
}

function diffRgbPixels(a: Uint8Array, b: Uint8Array): number {
  let count = 0;
  for (let i = 0; i < a.length; i += 4) {
    if (a[i] !== b[i] || a[i + 1] !== b[i + 1] || a[i + 2] !== b[i + 2]) {
      count += 1;
    }
  }
  return count;
}

function countRgbPixels(
  data: Uint8Array,
  pred: (r: number, g: number, b: number) => boolean,
): number {
  let c = 0;
  for (let i = 0; i < data.length; i += 4) {
    if (pred(data[i] ?? 0, data[i + 1] ?? 0, data[i + 2] ?? 0)) {
      c += 1;
    }
  }
  return c;
}

function isBlueRgb(r: number, g: number, b: number): boolean {
  return b > 180 && b > r + 40 && b > g + 20;
}

function isRedRgb(r: number, g: number, b: number): boolean {
  return r > 180 && r > g + 40 && r > b + 40;
}

function isGreenRgb(r: number, g: number, b: number): boolean {
  return g > 130 && g > r + 25 && g > b + 25;
}

function readRgbPixel(
  data: Uint8Array,
  width: number,
  x: number,
  y: number,
): readonly [number, number, number] {
  const idx = (y * width + x) * 4;
  return [data[idx] ?? 0, data[idx + 1] ?? 0, data[idx + 2] ?? 0];
}

describe("xyLines end-to-end compile, PDF/PPTX/PNG emit, and full video choreography", () => {
  it("renders xyLines across PDF/PPTX/PNG and choreographs draw, highlight, emphasisBox, and zoom in real WASM pixels", () => {
    const t = theme({
      colors: {
        bg: "#FFFFFF",
        ink: "#0F172A",
        muted: "#64748B",
        border: "#E2E8F0",
        accent: "#2563EB",
        green: "#16A34A",
      },
      fonts: { sans: ["Instrument Sans"] },
      textStyles: {
        body: { fontRole: "sans", size: 10, weight: 400, leading: 14, color: "ink" },
      },
      tableStyles: {},
      chart: {
        fontRole: "sans",
        series: ["accent", "green"],
        actualColor: "accent",
        forecastColor: "#93C5FD",
        positiveColor: "green",
        negativeColor: "#DC2626",
        mutedBarColor: "#94A3B8",
        axisColor: "#64748B",
        gridColor: "border",
        labelColor: "ink",
        mutedLabelColor: "muted",
        forecastZoneFill: "#F1F5F9",
        legendCardFill: "#FFFFFFEE",
        legendCardBorder: "border",
        calloutFill: "#FFFFFF",
        referenceLineColor: "#DC2626",
        markerHaloColor: "bg",
        compactThresholds: { narrowWidth: 220, shortHeight: 140 },
        minPlotSize: { width: 80, height: 50 },
        typography: {
          regular: { tickSize: 8.5, axisLabelSize: 9, valueSize: 8.5, legendSize: 8.5 },
          compact: { tickSize: 7.5, axisLabelSize: 8, valueSize: 7.5, legendSize: 7.5 },
        },
      },
    });

    const doc = document({
      defaultPageSize: { width: 480, height: 270 },
      themes: { light: t },
      defaultTheme: "light",
      pages: [
        page(
          { id: "p-xy" },
          box(
            { padding: 14 },
            chart(
              xyLines({
                series: [
                  xyLineSeries(
                    "Cohort 24",
                    [
                      { x: 0, y: 0 },
                      { x: 4, y: 0.14 },
                      { x: 13, y: 0.31 },
                      { x: 19, y: 0.42 },
                    ],
                    { color: "#2563EB", marker: "circle" },
                  ),
                  xyLineSeries(
                    "Baseline",
                    [
                      { x: 0, y: 0 },
                      { x: 4, y: 0.05 },
                      { x: 13, y: 0.02 },
                      { x: 19, y: 0 },
                    ],
                    { color: "#16A34A", lineStyle: "dashed", marker: "square" },
                  ),
                ],
                xAxisLabel: "Lag Months",
                yAxisLabel: "Loss Rate",
                xValueFmt: "{:.0f} mo",
                yValueFmt: "{:.1%}",
                marks: [xReferenceLine(12, { label: "1Y" }), yBand(0.1, 0.25)],
              }),
              { id: "lag-chart" },
            ),
          ),
        ),
      ],
    });

    using compiled = compile(doc);
    expect(compiled.diagnostics()).toEqual([]);
    const md = compiled.toMarkdown("layout");
    expect(md).toContain("| xyLines | plotBox:");
    expect(md).toContain("| endLabels: 2");

    // Deterministic PDF / PPTX / PNG emission
    expect(compiled.emitPdf()).toEqual(compiled.emitPdf());
    expect(compiled.emitPptx()).toEqual(compiled.emitPptx());
    expect(compiled.emitPng("p-xy")).toEqual(compiled.emitPng("p-xy"));

    // Targets contract
    const targets = compiled.targets();
    const node = targets.pages[0]?.nodes.find((n) => n.id === "lag-chart");
    expect(node?.detail?.type).toBe("chart");
    if (node?.detail?.type === "chart") {
      expect(node.detail.preset).toBe("xyLines");
      expect(node.detail.categories).toEqual([]);
      expect(node.detail.series).toEqual(["Cohort 24", "Baseline"]);
      expect(node.detail.targets).toHaveLength(4);
      for (const entry of node.detail.targets) {
        expect(entry.rect).toBeDefined();
      }
    }

    // Full video choreography: draw + highlight + emphasisBox + zoom
    const video = { widthPx: 480, heightPx: 270, fps: 10 };
    const sb = storyboard({
      scenes: [
        scene({
          pageId: "p-xy",
          beats: [
            beat({
              durationSec: 1.5,
              pauseAfter: 0,
              actions: [
                {
                  effect: "draw",
                  target: target.node("lag-chart"),
                  durationSec: 0.6,
                  staggerSec: 0.2,
                },
              ],
            }),
            beat({
              durationSec: 1.2,
              pauseAfter: 0,
              actions: [
                {
                  effect: "highlight",
                  target: target.series("lag-chart", "Cohort 24"),
                  until: "sceneEnd",
                },
                {
                  effect: "emphasisBox",
                  target: target.series("lag-chart", "Cohort 24"),
                  style: "box",
                },
                {
                  effect: "zoom",
                  target: target.series("lag-chart", "Cohort 24"),
                  durationSec: 0.4,
                },
              ],
            }),
          ],
        }),
      ],
    });

    const audit = auditVideoTimeline({ storyboard: sb, targets, video });
    expect(audit.diagnostics.filter((d) => d.severity === "error")).toEqual([]);

    const tl = solveVideoTimeline({ storyboard: sb, targets, video });
    // Verify draw emits strokeReveal + late-fade leader/label/backdrop on xyLines series 0
    const midDrawState = tl.stateAt(3);
    const drawOverrides = midDrawState.type === "frame" ? (midDrawState.state.overrides ?? []) : [];
    expect(
      drawOverrides.some(
        (o) =>
          o.target.type === "chart" &&
          o.target.id === "lag-chart" &&
          o.target.target.kind === "series" &&
          o.target.target.seriesIndex === 0 &&
          o.target.part === "stroke" &&
          (o.strokeReveal?.progress ?? 0) > 0 &&
          (o.strokeReveal?.progress ?? 1) < 1,
      ),
    ).toBe(true);
    expect(
      drawOverrides.some(
        (o) =>
          o.target.type === "chart" &&
          o.target.id === "lag-chart" &&
          o.target.target.kind === "series" &&
          o.target.target.seriesIndex === 0 &&
          o.target.part === "leader" &&
          o.opacity === 0,
      ),
    ).toBe(true);

    // Render keyframes across draw, highlight, emphasisBox, and zoom in real WASM RasterSession
    using session = openRasterSession(compiled, {
      size: { type: "canvas", width: video.widthPx, height: video.heightPx },
    });
    const resting = session.renderFrame("p-xy");
    const drawStart = tl.stateAt(0);
    const drawMid = tl.stateAt(3);
    const drawDone = tl.stateAt(14);
    const focusMid = tl.stateAt(21);
    expect(drawStart.type).toBe("frame");
    expect(drawMid.type).toBe("frame");
    expect(drawDone.type).toBe("frame");
    expect(focusMid.type).toBe("frame");
    if (
      drawStart.type === "frame" &&
      drawMid.type === "frame" &&
      drawDone.type === "frame" &&
      focusMid.type === "frame"
    ) {
      const fStart = session.renderFrame("p-xy", drawStart.state);
      const fMid = session.renderFrame("p-xy", drawMid.state);
      const fDone = session.renderFrame("p-xy", drawDone.state);
      const fFocus = session.renderFrame("p-xy", focusMid.state);
      expect(diffRgbPixels(fStart.data, fMid.data)).toBeGreaterThan(50);
      expect(diffRgbPixels(fMid.data, fDone.data)).toBeGreaterThan(50);
      expect(fDone.data).toEqual(resting.data);
      expect(diffRgbPixels(fFocus.data, resting.data)).toBeGreaterThan(500);
    }
  });

  it("animates timelineBars and horizontalBars lollipops through RasterSession growing stems before popping dots (Lollipop Scenario 6)", () => {
    const t = theme({
      colors: {
        bg: "#FFFFFF",
        ink: "#111827",
        muted: "#6B7280",
        grid: "#E5E7EB",
        red: "#DC2626",
        blue: "#2563EB",
      },
      fonts: { sans: ["Instrument Sans"] },
      textStyles: {
        body: { fontRole: "sans", size: 10, weight: 400, leading: 13, color: "ink" },
      },
      chart: {
        fontRole: "sans",
        series: ["red", "blue"],
        actualColor: "red",
        forecastColor: "blue",
        positiveColor: "blue",
        negativeColor: "red",
        mutedBarColor: "muted",
        axisColor: "ink",
        gridColor: "grid",
        labelColor: "ink",
        mutedLabelColor: "muted",
        forecastZoneFill: "grid",
        legendCardFill: "bg",
        legendCardBorder: "grid",
        calloutFill: "bg",
        referenceLineColor: "muted",
        markerHaloColor: "bg",
        compactThresholds: { narrowWidth: 160, shortHeight: 110 },
        minPlotSize: { width: 60, height: 40 },
        typography: {
          regular: { tickSize: 8, axisLabelSize: 8.5, valueSize: 8, legendSize: 8 },
          compact: { tickSize: 7, axisLabelSize: 7.5, valueSize: 7, legendSize: 7 },
        },
      },
    });

    const width = 480;
    const height = 270;
    const doc = document({
      defaultPageSize: { width, height },
      themes: { light: t },
      defaultTheme: "light",
      pages: [
        page(
          { id: "p-lolli", fill: "bg" },
          box(
            { padding: 14 },
            grid({ columns: [fr(1), fr(1)], rows: [fr(1)], gap: 16 }, [
              gridItem(
                { col: 0, row: 0 },
                chart(
                  timelineBars({
                    style: "lollipop",
                    categories: ["A", "Zero"],
                    values: [100, 0],
                    actualColor: "red",
                    showValues: false,
                  }),
                  { id: "tb-lolli" },
                ),
              ),
              gridItem(
                { col: 1, row: 0 },
                chart(
                  horizontalBars({
                    style: "lollipop",
                    categories: ["A", "Zero"],
                    values: [100, 0],
                    barColor: "blue",
                    showValues: false,
                  }),
                  { id: "hb-lolli" },
                ),
              ),
            ]),
          ),
        ),
      ],
    });

    using compiled = compile(doc);
    expect(compiled.diagnostics()).toEqual([]);
    const targets = compiled.targets();

    const getZeroDotRect = (id: string) => {
      const node = targets.pages[0]?.nodes.find((n) => n.id === id);
      if (node?.detail?.type !== "chart") {
        throw new Error(`expected chart detail for ${id}`);
      }
      const zeroEntry = node.detail.targets[1];
      if (zeroEntry?.rect === undefined) {
        throw new Error(`expected positive dot rect for ${id} bar 1 (val == 0)`);
      }
      return zeroEntry.rect;
    };
    const tbZeroRect = getZeroDotRect("tb-lolli");
    const hbZeroRect = getZeroDotRect("hb-lolli");

    const countColoredInRect = (
      data: Uint8Array,
      rect: { x: number; y: number; width: number; height: number },
      pred: (r: number, g: number, b: number) => boolean,
    ): number => {
      const x0 = Math.max(0, Math.floor(rect.x) - 1);
      const y0 = Math.max(0, Math.floor(rect.y) - 1);
      const x1 = Math.min(width - 1, Math.ceil(rect.x + rect.width) + 1);
      const y1 = Math.min(height - 1, Math.ceil(rect.y + rect.height) + 1);
      let count = 0;
      for (let y = y0; y <= y1; y += 1) {
        for (let x = x0; x <= x1; x += 1) {
          const idx = (y * width + x) * 4;
          if (pred(data[idx] ?? 0, data[idx + 1] ?? 0, data[idx + 2] ?? 0)) {
            count += 1;
          }
        }
      }
      return count;
    };

    const video = { widthPx: width, heightPx: height, fps: 20 };
    const sb = storyboard({
      scenes: [
        scene({
          pageId: "p-lolli",
          beats: [
            beat({
              durationSec: 1.4,
              pauseAfter: 0,
              actions: [
                {
                  effect: "revealChart",
                  target: target.node("tb-lolli"),
                  durationSec: 1.0,
                  staggerSec: 0,
                },
                {
                  effect: "revealChart",
                  target: target.node("hb-lolli"),
                  durationSec: 1.0,
                  staggerSec: 0,
                },
              ],
            }),
          ],
        }),
      ],
    });

    const audit = auditVideoTimeline({ storyboard: sb, targets, video });
    expect(audit.diagnostics.filter((d) => d.severity === "error")).toEqual([]);
    const tl = solveVideoTimeline({ storyboard: sb, targets, video });

    using session = openRasterSession(compiled, {
      size: { type: "canvas", width, height },
    });
    const resting = session.renderFrame("p-lolli");

    // Frame 0 (u=0): stems & dots hidden.
    // Frame 4 (u=0.2 < 0.35): stems visibly grown while dots remain hidden (`opacity: 0`).
    // Frame 10 (u=0.5): dots pop in (`scaleX == scaleY > 0`).
    // Frame 16 (u=0.8): dots grow larger toward full diameter.
    // Frame 24 (t=1.2s): settled resting `{}` matches un-animated resting frame byte-for-byte.
    const f0State = tl.stateAt(0);
    const f4State = tl.stateAt(4);
    const f10State = tl.stateAt(10);
    const f16State = tl.stateAt(16);
    const f24State = tl.stateAt(24);
    expect(f0State.type).toBe("frame");
    expect(f4State.type).toBe("frame");
    expect(f10State.type).toBe("frame");
    expect(f16State.type).toBe("frame");
    expect(f24State.type).toBe("frame");
    if (
      f0State.type === "frame" &&
      f4State.type === "frame" &&
      f10State.type === "frame" &&
      f16State.type === "frame" &&
      f24State.type === "frame"
    ) {
      const f0 = session.renderFrame("p-lolli", f0State.state);
      const f4 = session.renderFrame("p-lolli", f4State.state);
      const f10 = session.renderFrame("p-lolli", f10State.state);
      const f16 = session.renderFrame("p-lolli", f16State.state);
      const f24 = session.renderFrame("p-lolli", f24State.state);

      // At u = 0: zero stem/dot colored pixels.
      expect(countRgbPixels(f0.data, isRedRgb)).toBe(0);
      expect(countRgbPixels(f0.data, isBlueRgb)).toBe(0);

      // At u = 0.2 (< 0.35): stems already grown (`> 10` colored pixels), but dot-only val == 0 markers still hidden (`0` pixels)!
      expect(countRgbPixels(f4.data, isRedRgb)).toBeGreaterThan(10);
      expect(countRgbPixels(f4.data, isBlueRgb)).toBeGreaterThan(10);
      expect(countColoredInRect(f4.data, tbZeroRect, isRedRgb)).toBe(0);
      expect(countColoredInRect(f4.data, hbZeroRect, isBlueRgb)).toBe(0);

      // At u = 0.5: dots popped in on BOTH vertical and horizontal lollipops!
      const tbDot5 = countColoredInRect(f10.data, tbZeroRect, isRedRgb);
      const hbDot5 = countColoredInRect(f10.data, hbZeroRect, isBlueRgb);
      expect(tbDot5).toBeGreaterThan(5);
      expect(hbDot5).toBeGreaterThan(5);

      // At u = 0.8: dots expanded further toward full diameter.
      const tbDot8 = countColoredInRect(f16.data, tbZeroRect, isRedRgb);
      const hbDot8 = countColoredInRect(f16.data, hbZeroRect, isBlueRgb);
      expect(tbDot8).toBeGreaterThan(tbDot5);
      expect(hbDot8).toBeGreaterThan(hbDot5);

      // At settled frame (t = 1.2s): byte-for-byte identical to resting render.
      expect(f24State.state).toEqual({});
      expect(f24.data).toEqual(resting.data);
    }
  });

  it("solves and renders slide-to-slide morph transitions end-to-end through WASM RasterSession (matched vector morph, zero-match fade fallback, hidden exit, and composite revealChart chrome continuity) (Scenario 7)", () => {
    const svgEmblem = new TextEncoder().encode(
      `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64"><circle id="ring" cx="32" cy="32" r="24" fill="#0F766E" stroke="#111827" stroke-width="4"/></svg>`,
    );

    const morphLight = theme({
      colors: {
        bg: "#F8FAFC",
        card: "#FFFFFF",
        ink: "#0F172A",
        accent: "#0F766E",
        border: "#CBD5E1",
        muted: "#64748B",
      },
      fonts: { sans: ["Instrument Sans"] },
      textStyles: {
        title: { fontRole: "sans", size: 20, weight: 700, leading: 24, color: "ink" },
        body: { fontRole: "sans", size: 11, weight: 400, leading: 15, color: "ink" },
      },
      tableStyles: {},
      chart: {
        fontRole: "sans",
        series: ["accent", "border"],
        actualColor: "accent",
        forecastColor: "border",
        positiveColor: "accent",
        negativeColor: "border",
        mutedBarColor: "muted",
        axisColor: "ink",
        gridColor: "border",
        labelColor: "ink",
        mutedLabelColor: "muted",
        forecastZoneFill: "card",
        legendCardFill: "card",
        legendCardBorder: "border",
        calloutFill: "card",
        referenceLineColor: "muted",
        markerHaloColor: "card",
        compactThresholds: { narrowWidth: 200, shortHeight: 120 },
        minPlotSize: { width: 80, height: 50 },
        typography: {
          regular: { tickSize: 8, axisLabelSize: 8.5, valueSize: 8, legendSize: 8 },
          compact: { tickSize: 7, axisLabelSize: 7.5, valueSize: 7, legendSize: 7 },
        },
      },
    });

    const morphDark = theme({
      colors: {
        bg: "#0B1120",
        card: "#1E293B",
        ink: "#F8FAFC",
        accent: "#38BDF8",
        border: "#334155",
        muted: "#94A3B8",
      },
      fonts: { sans: ["Instrument Sans"] },
      textStyles: {
        title: { fontRole: "sans", size: 20, weight: 700, leading: 24, color: "ink" },
        body: { fontRole: "sans", size: 11, weight: 400, leading: 15, color: "ink" },
      },
      tableStyles: {},
      chart: {
        fontRole: "sans",
        series: ["accent", "border"],
        actualColor: "accent",
        forecastColor: "border",
        positiveColor: "accent",
        negativeColor: "border",
        mutedBarColor: "muted",
        axisColor: "ink",
        gridColor: "border",
        labelColor: "ink",
        mutedLabelColor: "muted",
        forecastZoneFill: "card",
        legendCardFill: "card",
        legendCardBorder: "border",
        calloutFill: "card",
        referenceLineColor: "muted",
        markerHaloColor: "card",
        compactThresholds: { narrowWidth: 200, shortHeight: 120 },
        minPlotSize: { width: 80, height: 50 },
        typography: {
          regular: { tickSize: 8, axisLabelSize: 8.5, valueSize: 8, legendSize: 8 },
          compact: { tickSize: 7, axisLabelSize: 7.5, valueSize: 7, legendSize: 7 },
        },
      },
    });

    const doc = builtDocument({
      spec: document({
        defaultPageSize: { width: 480, height: 270 },
        themes: { light: morphLight, dark: morphDark },
        defaultTheme: "light",
        pages: [
          // Page 1: Vector morph source (light theme)
          page(
            { id: "vec-a", theme: "light", fill: "bg" },
            box(
              { padding: 20 },
              stack({ gap: 10 }, [
                text("title", "Morph Headline", { id: "m-title" }),
                hRule({ id: "m-rule", weight: 2, color: "accent", endArrow: "triangle" }),
                row({ gap: 16, valign: "center" }, [
                  box(
                    {
                      id: "m-card",
                      clip: true,
                      width: 180,
                      height: 110,
                      padding: 12,
                      fill: "card",
                      stroke: { weight: 1.5, color: "accent" },
                      radius: 8,
                    },
                    text("body", "Source card"),
                  ),
                  box({ width: 56, height: 56 }, image("badge", { id: "m-svg", fit: "contain" })),
                ]),
              ]),
            ),
          ),
          // Page 2: Vector morph destination (dark theme, moved & resized actors)
          page(
            { id: "vec-b", theme: "dark", fill: "bg" },
            box(
              { padding: 20 },
              stack({ gap: 12 }, [
                row({ gap: 16, valign: "center" }, [
                  box({ width: 92, height: 92 }, image("badge", { id: "m-svg", fit: "contain" })),
                  flex(
                    1,
                    stack({ gap: 8 }, [
                      text("title", "Morph Headline", { id: "m-title" }),
                      hRule({ id: "m-rule", weight: 2.5, color: "accent", endArrow: "triangle" }),
                    ]),
                  ),
                ]),
                box(
                  {
                    id: "m-card",
                    clip: true,
                    width: 320,
                    height: 96,
                    padding: 14,
                    fill: "card",
                    stroke: { weight: 2, color: "accent" },
                    radius: 14,
                  },
                  text("body", "Expanded target card"),
                ),
              ]),
            ),
          ),
          // Page 3: Disjoint IDs (for zero-match fade fallback)
          page(
            { id: "disjoint", theme: "light", fill: "bg" },
            box(
              { padding: 24 },
              box({ id: "only-disjoint", width: 200, height: 80, fill: "accent", radius: 6 }),
            ),
          ),
          // Page 4 & 5: Composite chart morph with revealChart on destination
          page(
            { id: "chart-a", theme: "light", fill: "bg" },
            box(
              { padding: 20 },
              box(
                { width: 240, height: 150 },
                chart(timelineBars({ categories: ["Q1", "Q2", "Q3"], values: [40, 70, 95] }), {
                  id: "shared-chart",
                }),
              ),
            ),
          ),
          page(
            { id: "chart-b", theme: "light", fill: "bg" },
            box(
              { padding: 20, align: "end" },
              box(
                { width: 320, height: 180 },
                chart(timelineBars({ categories: ["Q1", "Q2", "Q3"], values: [50, 80, 110] }), {
                  id: "shared-chart",
                }),
              ),
            ),
          ),
        ],
      }),
      assets: { badge: assetBytes(svgEmblem) },
    });

    using compiled = compile(doc);
    expect(compiled.diagnostics()).toEqual([]);
    const targets = compiled.targets();
    const video = { widthPx: 320, heightPx: 180, fps: 10 };

    using session = openRasterSession(compiled, {
      size: { type: "canvas", width: video.widthPx, height: video.heightPx },
    });

    // 1. Matched vector morph (`vec-a` -> `vec-b`): clean audit, midpoint differs from both endpoints
    const vecSb = storyboard({
      scenes: [
        scene({ pageId: "vec-a", transition: "morph", beats: [{ durationSec: 0.4 }] }),
        scene({
          pageId: "vec-b",
          beats: [
            {
              durationSec: 0.5,
              actions: [{ effect: "emphasisBox", target: target.node("m-card"), delaySec: 0.2 }],
            },
          ],
        }),
      ],
    });
    const vecAudit = auditVideoTimeline({
      storyboard: vecSb,
      targets,
      video,
      thresholds: { warnUnreferencedTargets: true },
    });
    expect(vecAudit.hasErrors).toBe(false);
    expect(vecAudit.warningCount).toBe(0);
    expect(vecAudit.unreferencedTargets).toEqual([]);

    const vecTl = solveVideoTimeline({ storyboard: vecSb, targets, video });
    const vecTrRuns = vecTl.renderPlan.filter((r) => r.unit.type === "transition");
    expect(vecTrRuns).toHaveLength(6); // 0.6s @ 10fps
    const vecFromRest = session.renderFrame("vec-a");
    const vecToRest = session.renderFrame("vec-b");
    const midVecRun = vecTrRuns[Math.floor(vecTrRuns.length / 2)];
    expect(midVecRun?.unit.type).toBe("transition");
    if (midVecRun?.unit.type === "transition") {
      expect(midVecRun.unit.transition.kind).toEqual({ type: "morph" });
      const midFrame = session.renderTransition(
        midVecRun.unit.fromPage,
        midVecRun.unit.toPage,
        midVecRun.unit.transition,
      );
      expect(Buffer.from(midFrame.data).equals(Buffer.from(vecFromRest.data))).toBe(false);
      expect(Buffer.from(midFrame.data).equals(Buffer.from(vecToRest.data))).toBe(false);
    }

    // 2. Zero-match fade fallback (`vec-a` -> `disjoint`): advisory warning + byte-identical to Fade!
    const zeroMatchSb = storyboard({
      scenes: [
        scene({ pageId: "vec-a", transition: "morph", beats: [{ durationSec: 0.4 }] }),
        scene({ pageId: "disjoint", beats: [{ durationSec: 0.4 }] }),
      ],
    });
    const zeroAudit = auditVideoTimeline({ storyboard: zeroMatchSb, targets, video });
    expect(zeroAudit.hasErrors).toBe(false);
    expect(zeroAudit.diagnostics.map((d) => d.code)).toContain("MORPH_NO_MATCHED_TARGETS");
    const zeroTl = solveVideoTimeline({ storyboard: zeroMatchSb, targets, video });
    const zeroMid = zeroTl.renderPlan.filter((r) => r.unit.type === "transition")[2];
    expect(zeroMid?.unit.type).toBe("transition");
    if (zeroMid?.unit.type === "transition") {
      const morphFallback = session.renderTransition(
        zeroMid.unit.fromPage,
        zeroMid.unit.toPage,
        zeroMid.unit.transition,
      );
      const explicitFade = session.renderTransition(zeroMid.unit.fromPage, zeroMid.unit.toPage, {
        ...zeroMid.unit.transition,
        kind: { type: "fade" },
      });
      expect(Buffer.from(morphFallback.data).equals(Buffer.from(explicitFade.data))).toBe(true);
    }

    // 3. Whole-node hidden exit (`vec-a` -> `vec-b` with reveal on `m-card`):
    //    emits MORPH_TARGET_HIDDEN_ON_ENTRY, sets m-card opacity=0 in toState, and renders cleanly
    //    with visible difference from the unhidden morph midpoint!
    const hiddenExitSb = storyboard({
      scenes: [
        scene({ pageId: "vec-a", transition: "morph", beats: [{ durationSec: 0.4 }] }),
        scene({
          pageId: "vec-b",
          beats: [
            {
              durationSec: 0.6,
              actions: [{ effect: "reveal", target: target.node("m-card"), durationSec: 0.4 }],
            },
          ],
        }),
      ],
    });
    const hiddenAudit = auditVideoTimeline({ storyboard: hiddenExitSb, targets, video });
    expect(hiddenAudit.hasErrors).toBe(false);
    expect(
      hiddenAudit.diagnostics.filter((d) => d.code === "MORPH_TARGET_HIDDEN_ON_ENTRY"),
    ).toEqual([expect.objectContaining({ target: "m-card", sceneIndex: 1, beatIndex: 0 })]);
    const hiddenTl = solveVideoTimeline({ storyboard: hiddenExitSb, targets, video });
    const hiddenMid = hiddenTl.renderPlan.filter((r) => r.unit.type === "transition")[3];
    expect(hiddenMid?.unit.type).toBe("transition");
    if (hiddenMid?.unit.type === "transition" && midVecRun?.unit.type === "transition") {
      expect(
        hiddenMid.unit.transition.toState?.overrides?.some(
          (ov) => ov.target.type === "node" && ov.target.id === "m-card" && ov.opacity === 0,
        ),
      ).toBe(true);
      const hiddenMidFrame = session.renderTransition(
        hiddenMid.unit.fromPage,
        hiddenMid.unit.toPage,
        hiddenMid.unit.transition,
      );
      const unhiddenMidFrame = session.renderTransition(
        midVecRun.unit.fromPage,
        midVecRun.unit.toPage,
        midVecRun.unit.transition,
      );
      expect(Buffer.from(hiddenMidFrame.data).equals(Buffer.from(unhiddenMidFrame.data))).toBe(
        false,
      );
    }

    // 4. Composite `revealChart` chrome continuity (`chart-a` -> `chart-b` with revealChart on `shared-chart`):
    //    emits MORPH_TARGET_HIDDEN_ON_ENTRY, keeps chrome visible while hiding data bars in toState,
    //    and renders cleanly through WASM with visual delta from both resting endpoints!
    const chartMorphSb = storyboard({
      scenes: [
        scene({ pageId: "chart-a", transition: "morph", beats: [{ durationSec: 0.4 }] }),
        scene({
          pageId: "chart-b",
          beats: [
            {
              durationSec: 0.8,
              actions: [
                { effect: "revealChart", target: target.node("shared-chart"), durationSec: 0.4 },
              ],
            },
          ],
        }),
      ],
    });
    const chartAudit = auditVideoTimeline({ storyboard: chartMorphSb, targets, video });
    expect(chartAudit.hasErrors).toBe(false);
    expect(chartAudit.diagnostics.filter((d) => d.code === "MORPH_TARGET_HIDDEN_ON_ENTRY")).toEqual(
      [expect.objectContaining({ target: "shared-chart", sceneIndex: 1, beatIndex: 0 })],
    );
    const chartTl = solveVideoTimeline({ storyboard: chartMorphSb, targets, video });
    const chartMid = chartTl.renderPlan.filter((r) => r.unit.type === "transition")[3];
    expect(chartMid?.unit.type).toBe("transition");
    if (chartMid?.unit.type === "transition") {
      // Bar data items are hidden at toState, while chart node itself is NOT hidden (chrome stays visible)
      const toOvs = chartMid.unit.transition.toState?.overrides ?? [];
      expect(toOvs.some((ov) => ov.target.type === "node" && ov.target.id === "shared-chart")).toBe(
        false,
      );
      expect(
        toOvs.some(
          (ov) =>
            ov.target.type === "chart" &&
            ov.target.id === "shared-chart" &&
            ov.target.target.kind === "bar" &&
            ov.opacity === 0,
        ),
      ).toBe(true);
      const chartFromRest = session.renderFrame("chart-a");
      const chartToRest = session.renderFrame("chart-b");
      const chartMidFrame = session.renderTransition(
        chartMid.unit.fromPage,
        chartMid.unit.toPage,
        chartMid.unit.transition,
      );
      expect(Buffer.from(chartMidFrame.data).equals(Buffer.from(chartFromRest.data))).toBe(false);
      expect(Buffer.from(chartMidFrame.data).equals(Buffer.from(chartToRest.data))).toBe(false);
    }

    // 5. End-to-end morph pair overrides (`exclude` + `pairs`) through solveVideoTimeline -> WASM RasterSession (Scenario 10):
    //    (a) `vec-a` -> `vec-b` excluding `m-card` produces a distinct transition frame from plain morph;
    //    (b) `vec-a` -> `disjoint` pairing `m-card -> only-disjoint` cleanly resolves with zero warnings and differs from Fade.
    const ovSb = storyboard({
      scenes: [
        scene({
          pageId: "vec-a",
          transition: {
            type: "morph",
            durationSec: 0.6,
            exclude: ["m-card"],
            pairs: [{ from: "m-title", to: "m-title" }],
          },
          beats: [{ durationSec: 0.4, pauseAfter: 0.6 }],
        }),
        scene({ pageId: "vec-b", beats: [{ durationSec: 0.4 }] }),
      ],
    });
    const ovAudit = auditVideoTimeline({ storyboard: ovSb, targets, video });
    expect(ovAudit.hasErrors).toBe(false);
    expect(ovAudit.warningCount).toBe(0);
    const ovTl = solveVideoTimeline({ storyboard: ovSb, targets, video });
    const ovMidRun = ovTl.renderPlan.filter((r) => r.unit.type === "transition")[3];
    expect(ovMidRun?.unit.type).toBe("transition");
    if (ovMidRun?.unit.type === "transition" && midVecRun?.unit.type === "transition") {
      expect(ovMidRun.unit.transition.kind).toEqual({
        type: "morph",
        exclude: ["m-card"],
        pairs: [{ from: "m-title", to: "m-title" }],
      });
      const ovFrame = session.renderTransition(
        ovMidRun.unit.fromPage,
        ovMidRun.unit.toPage,
        ovMidRun.unit.transition,
      );
      const plainFrame = session.renderTransition(
        midVecRun.unit.fromPage,
        midVecRun.unit.toPage,
        midVecRun.unit.transition,
      );
      expect(Buffer.from(ovFrame.data).equals(Buffer.from(plainFrame.data))).toBe(false);
    }

    const crossDisjointSb = storyboard({
      scenes: [
        scene({
          pageId: "vec-a",
          transition: {
            type: "morph",
            durationSec: 0.6,
            pairs: [{ from: "m-card", to: "only-disjoint" }],
          },
          beats: [{ durationSec: 0.4, pauseAfter: 0.6 }],
        }),
        scene({ pageId: "disjoint", beats: [{ durationSec: 0.4 }] }),
      ],
    });
    const crossAudit = auditVideoTimeline({ storyboard: crossDisjointSb, targets, video });
    expect(crossAudit.hasErrors).toBe(false);
    expect(crossAudit.warningCount).toBe(0);
    const crossTl = solveVideoTimeline({ storyboard: crossDisjointSb, targets, video });
    const crossMidRun = crossTl.renderPlan.filter((r) => r.unit.type === "transition")[3];
    expect(crossMidRun?.unit.type).toBe("transition");
    if (crossMidRun?.unit.type === "transition") {
      const crossFrame = session.renderTransition(
        crossMidRun.unit.fromPage,
        crossMidRun.unit.toPage,
        crossMidRun.unit.transition,
      );
      const fadeFrame = session.renderTransition(
        crossMidRun.unit.fromPage,
        crossMidRun.unit.toPage,
        { kind: { type: "fade" }, progress: crossMidRun.unit.transition.progress },
      );
      expect(Buffer.from(crossFrame.data).equals(Buffer.from(fadeFrame.data))).toBe(false);
    }
  });

  it("verifies Step 3 diagram-scoped morph parity and mixed highlight pixel brightness against real WASM RasterSession", () => {
    const probeTheme = theme({
      colors: {
        bg: "#FFFFFF",
        ink: "#111827",
        muted: "#6B7280",
        border: "#D1D5DB",
        red: "#DC2626",
        blue: "#2563EB",
        green: "#16A34A",
        amber: "#D97706",
      },
      fonts: { sans: ["Instrument Sans"] },
      textStyles: {
        body: { fontRole: "sans", size: 10, weight: 700, leading: 13, color: "ink" },
        white: { fontRole: "sans", size: 10, weight: 700, leading: 13, color: "bg" },
      },
      tableStyles: {
        solid: {
          headerTextStyle: "body",
          textStyle: "body",
          headerFill: "border",
          cellPadding: 6,
        },
      },
      chart: {
        fontRole: "sans",
        series: ["red", "blue"],
        actualColor: "red",
        forecastColor: "blue",
        positiveColor: "green",
        negativeColor: "red",
        mutedBarColor: "muted",
        axisColor: "ink",
        gridColor: "border",
        labelColor: "ink",
        mutedLabelColor: "muted",
        forecastZoneFill: "bg",
        legendCardFill: "bg",
        legendCardBorder: "border",
        calloutFill: "bg",
        referenceLineColor: "muted",
        markerHaloColor: "bg",
        compactThresholds: { narrowWidth: 160, shortHeight: 100 },
        minPlotSize: { width: 60, height: 40 },
        typography: {
          regular: { tickSize: 8, axisLabelSize: 8.5, valueSize: 8, legendSize: 8 },
          compact: { tickSize: 7, axisLabelSize: 7.5, valueSize: 7, legendSize: 7 },
        },
      },
    });

    const W = 480;
    const H = 270;

    // Part A: Step 3 diagram-scoped morph WASM parity
    // Page 1 (480x270): red anchored box "hub" (id: hub-p1) at left (x=20..80), green unnamed anchored box "one" at left (x=20..80, y=140..190),
    // unique edge hub->dst with label id: lbl-p1.
    // Page 2 (480x270): red anchored box "hub" (id: hub-p2) moved to right (x=360..420), green named anchored box "one" (id: one-p2) moved to right (x=360..420, y=140..190),
    // unique edge hub->dst with label id: lbl-p2.
    // Page 3 (400x270, DIFFERENT size!): red anchored box "hub" (id: hub-diff) at right (x=300..360) -> Step 3 MUST NOT morph!
    const morphDoc = document({
      defaultPageSize: { width: W, height: H },
      themes: { light: probeTheme },
      defaultTheme: "light",
      pages: [
        page(
          { id: "m-d1", fill: "bg" },
          diagram(
            {
              id: "shared-diag",
              connectors: [
                edge({
                  from: port("hub", "right"),
                  to: port("dst", "left"),
                  stroke: { weight: 1.5, color: "ink" },
                  labels: [
                    connectorLabel({}, box({ id: "lbl-p1", width: 32, height: 14, fill: "blue" })),
                  ],
                }),
              ],
            },
            layer({}, [
              layerItem(
                { inset: { left: 20, top: 30 } },
                box({ id: "hub-p1", anchor: "hub", width: 60, height: 50, fill: "red" }),
              ),
              layerItem(
                { inset: { left: 20, top: 150 } },
                box({ anchor: "one", width: 60, height: 50, fill: "green" }),
              ),
              layerItem(
                { inset: { left: 400, top: 90 } },
                box({ anchor: "dst", width: 40, height: 40, fill: "border" }),
              ),
            ]),
          ),
        ),
        page(
          { id: "m-d2", fill: "bg" },
          diagram(
            {
              id: "shared-diag",
              connectors: [
                edge({
                  from: port("hub", "left"),
                  to: port("dst", "right"),
                  stroke: { weight: 1.5, color: "ink" },
                  labels: [
                    connectorLabel({}, box({ id: "lbl-p2", width: 32, height: 14, fill: "blue" })),
                  ],
                }),
              ],
            },
            layer({}, [
              layerItem(
                { inset: { left: 360, top: 30 } },
                box({ id: "hub-p2", anchor: "hub", width: 60, height: 50, fill: "red" }),
              ),
              layerItem(
                { inset: { left: 360, top: 150 } },
                box({ id: "one-p2", anchor: "one", width: 60, height: 50, fill: "green" }),
              ),
              layerItem(
                { inset: { left: 20, top: 90 } },
                box({ anchor: "dst", width: 40, height: 40, fill: "border" }),
              ),
            ]),
          ),
        ),
        page(
          { id: "m-diff", size: { width: 400, height: H }, fill: "bg" },
          diagram(
            { id: "shared-diag", connectors: [] },
            layer({}, [
              layerItem(
                { inset: { left: 300, top: 30 } },
                box({ id: "hub-diff", anchor: "hub", width: 60, height: 50, fill: "red" }),
              ),
            ]),
          ),
        ),
      ],
    });

    using compiledMorph = compile(morphDoc);
    expect(compiledMorph.diagnostics()).toEqual([]);
    const morphTargets = compiledMorph.targets();
    const morphVideo = { widthPx: W, heightPx: H, fps: 10 };

    // Audit parity: same-size m-d1 -> m-d2 detects Step 3 matches (`hub-p1 -> hub-p2`, unnamed -> `one-p2`, `lbl-p1 -> lbl-p2`)
    const step3Audit = auditVideoTimeline({
      storyboard: storyboard({
        scenes: [
          scene({ pageId: "m-d1", transition: "morph", beats: [{ durationSec: 0.4 }] }),
          scene({
            pageId: "m-d2",
            beats: [
              {
                durationSec: 0.6,
                actions: [
                  { effect: "reveal", target: target.node("hub-p2") },
                  { effect: "reveal", target: target.node("one-p2") },
                  { effect: "reveal", target: target.node("lbl-p2") },
                ],
              },
            ],
          }),
        ],
      }),
      targets: morphTargets,
      video: morphVideo,
      thresholds: { warnUnreferencedTargets: true },
    });
    expect(step3Audit.hasErrors).toBe(false);
    expect(step3Audit.unreferencedTargets).toEqual([]);
    expect(
      step3Audit.diagnostics
        .filter((d) => d.code === "MORPH_TARGET_HIDDEN_ON_ENTRY")
        .map((d) => d.target),
    ).toEqual(["hub-p2", "one-p2", "lbl-p2"]);

    // Different page size m-d1 -> m-diff skips Step 3 in BOTH TS audit and Rust WASM renderTransition!
    const diffSizeAudit = auditVideoTimeline({
      storyboard: storyboard({
        scenes: [
          scene({ pageId: "m-d1", transition: "morph", beats: [{ durationSec: 0.4 }] }),
          scene({
            pageId: "m-diff",
            beats: [
              {
                durationSec: 0.6,
                actions: [{ effect: "reveal", target: target.node("hub-diff") }],
              },
            ],
          }),
        ],
      }),
      targets: morphTargets,
      video: morphVideo,
    });
    expect(
      diffSizeAudit.diagnostics.filter((d) => d.code === "MORPH_TARGET_HIDDEN_ON_ENTRY"),
    ).toEqual([]);

    using morphSession = openRasterSession(compiledMorph, {
      size: { type: "canvas", width: W, height: H },
    });

    const countInBox = (
      rgba: Uint8Array,
      x0: number,
      y0: number,
      x1: number,
      y1: number,
      pred: (r: number, g: number, b: number) => boolean,
    ): number => {
      let n = 0;
      for (let y = y0; y < y1; y += 1) {
        for (let x = x0; x < x1; x += 1) {
          const i = (y * W + x) * 4;
          if (pred(rgba[i] ?? 255, rgba[i + 1] ?? 255, rgba[i + 2] ?? 255)) {
            n += 1;
          }
        }
      }
      return n;
    };
    // Midpoint (p = 0.5): hub travels x=20 -> x=360 (midpoint x=190..250, y=30..80);
    // unnamed "one" -> named "one-p2" travels x=20 -> x=360 (midpoint x=190..250, y=150..200)!
    const midMorph = morphSession.renderTransition("m-d1", "m-d2", {
      kind: { type: "morph" },
      progress: 0.5,
    });
    expect(countInBox(midMorph.data, 195, 35, 245, 75, isStrongRedPixel)).toBeGreaterThan(1500);
    expect(countInBox(midMorph.data, 195, 155, 245, 195, isStrongGreenPixel)).toBeGreaterThan(1500);

    // Excluding `hub-p1` cancels Step 3 morph of hub (zero red pixels in midpoint corridor)
    // while `one -> one-p2` continues morphing!
    const midExcluded = morphSession.renderTransition("m-d1", "m-d2", {
      kind: { type: "morph", exclude: ["hub-p1"] },
      progress: 0.5,
    });
    expect(countInBox(midExcluded.data, 195, 35, 245, 75, isStrongRedPixel)).toBe(0);
    expect(countInBox(midExcluded.data, 195, 155, 245, 195, isStrongGreenPixel)).toBeGreaterThan(
      1500,
    );

    // Different-size m-d1 -> m-diff: Rust skips Step 3 so zero strong-red pixels travel through midpoint corridor!
    const midDiffSize = morphSession.renderTransition("m-d1", "m-diff", {
      kind: { type: "morph" },
      progress: 0.5,
    });
    expect(countInBox(midDiffSize.data, 170, 35, 230, 75, isStrongRedPixel)).toBe(0);

    // Part B: Mixed page-level + sub-target highlight WASM pixel-brightness verification
    const mixedDoc = document({
      defaultPageSize: { width: W, height: H },
      themes: { light: probeTheme },
      defaultTheme: "light",
      pages: [
        page(
          { id: "mix-p", fill: "bg" },
          layer({}, [
            // Disjoint highlighted page card (solid red)
            layerItem(
              { inset: { left: 16, top: 16 } },
              box({ id: "card-a", width: 80, height: 50, fill: "red" }),
            ),
            // Unhighlighted disjoint card (solid blue)
            layerItem(
              { inset: { left: 16, top: 80 } },
              box({ id: "card-c", width: 80, height: 50, fill: "blue" }),
            ),
            // 0pt-gap adjacent neighbor touching chart-b's exact left edge (x=120..160 vs chart-b x=160..340)
            layerItem(
              { inset: { left: 120, top: 16 } },
              box({ id: "adj-neighbor", width: 40, height: 110, fill: "amber" }),
            ),
            // Bar chart (2 bars: Q1 and Q2, both solid red)
            layerItem(
              { inset: { left: 160, top: 16 } },
              box(
                { width: 180, height: 110 },
                chart(
                  timelineBars({
                    categories: ["Q1", "Q2"],
                    values: [100, 100],
                    actualColor: "red",
                    showValues: false,
                  }),
                  { id: "chart-b" },
                ),
              ),
            ),
            // Table (2 body rows with solid red / blue cell fills)
            layerItem(
              { inset: { left: 16, top: 150 } },
              box(
                { width: 180, height: 100 },
                table({
                  id: "tbl",
                  tableStyle: "solid",
                  columns: [tableColumn(fr(1))],
                  headers: [tableHeaderRow(["H"])],
                  rows: [
                    tableRow([tableCell("R0", { fill: "red" })]),
                    tableRow([tableCell("R1", { fill: "red" })]),
                  ],
                }),
              ),
            ),
            // Diagram (2 solid green anchored boxes)
            layerItem(
              { inset: { left: 220, top: 150 } },
              diagram(
                { id: "diag", connectors: [] },
                row({ gap: 20 }, [
                  box({ anchor: "a", width: 60, height: 60, fill: "green" }),
                  box({ anchor: "b", width: 60, height: 60, fill: "green" }),
                ]),
              ),
            ),
            // Sankey chart (rev -> gp highlighted via sankeyPath, cogs sibling dimmed once)
            layerItem(
              { inset: { left: 348, top: 16 } },
              box(
                { width: 120, height: 110 },
                chart(
                  sankey({
                    stages: [
                      sankeyStage([sankeyNode("rev", "Rev", { color: "blue" })]),
                      sankeyStage([
                        sankeyNode("gp", "GP", { color: "green" }),
                        sankeyNode("cogs", "COGS", { color: "red" }),
                      ]),
                    ],
                    links: [sankeyLink("rev", "gp", 60), sankeyLink("rev", "cogs", 40)],
                  }),
                  { id: "sk" },
                ),
              ),
            ),
          ]),
        ),
      ],
    });

    using compiledMix = compile(mixedDoc);
    expect(compiledMix.diagnostics()).toEqual([]);
    const mixTargets = compiledMix.targets();

    const avgRgbAtCenter = (
      rgba: Uint8Array,
      rect: {
        readonly x: number;
        readonly y: number;
        readonly width: number;
        readonly height: number;
      },
    ): readonly [number, number, number] => {
      const cx = Math.round(rect.x + rect.width * 0.5);
      const cy = Math.round(rect.y + rect.height * 0.5);
      const idx = (cy * W + cx) * 4;
      return [rgba[idx] ?? 0, rgba[idx + 1] ?? 0, rgba[idx + 2] ?? 0];
    };

    const page0 = mixTargets.pages[0];
    expect(page0).toBeDefined();
    const nodeRect = (id: string) => {
      const r = page0?.nodes.find((n) => n.id === id)?.rect;
      if (r === undefined) {
        throw new Error(`missing node rect ${id}`);
      }
      return r;
    };
    const chartNode = page0?.nodes.find((n) => n.id === "chart-b");
    const tblNode = page0?.nodes.find((n) => n.id === "tbl");
    const diagNode = page0?.nodes.find((n) => n.id === "diag");
    const skNode = page0?.nodes.find((n) => n.id === "sk");
    const bar0Rect =
      chartNode?.detail?.type === "chart" ? chartNode.detail.targets[0]?.rect : undefined;
    const bar1Rect =
      chartNode?.detail?.type === "chart" ? chartNode.detail.targets[1]?.rect : undefined;
    const row0Rect =
      tblNode?.detail?.type === "table" ? tblNode.detail.bodyRows[0]?.rect : undefined;
    const row1Rect =
      tblNode?.detail?.type === "table" ? tblNode.detail.bodyRows[1]?.rect : undefined;
    const ancARect =
      diagNode?.detail?.type === "diagram" ? diagNode.detail.anchors[0]?.rect : undefined;
    const ancBRect =
      diagNode?.detail?.type === "diagram" ? diagNode.detail.anchors[1]?.rect : undefined;
    const skGpRect =
      skNode?.detail?.type === "chart"
        ? skNode.detail.targets.find(
            (t) => t.target.kind === "sankeyNode" && t.target.nodeId === "gp",
          )?.rect
        : undefined;
    const skCogsRect =
      skNode?.detail?.type === "chart"
        ? skNode.detail.targets.find(
            (t) => t.target.kind === "sankeyNode" && t.target.nodeId === "cogs",
          )?.rect
        : undefined;
    if (
      bar0Rect === undefined ||
      bar1Rect === undefined ||
      row0Rect === undefined ||
      row1Rect === undefined ||
      ancARect === undefined ||
      ancBRect === undefined ||
      skGpRect === undefined ||
      skCogsRect === undefined
    ) {
      throw new Error("missing sub-target rects in mixed highlight probe");
    }

    const mixSb = storyboard({
      scenes: [
        scene({
          pageId: "mix-p",
          beats: [
            {
              durationSec: 1.0,
              pauseAfter: 0,
              actions: [
                {
                  effect: "highlight",
                  targets: [
                    target.node("card-a"),
                    target.bar("chart-b", 0),
                    target.tableBodyRow("tbl", 0),
                    target.diagramAnchor("diag", "a"),
                    target.sankeyPath("sk", ["rev", "gp"]),
                  ],
                  dimOpacity: 0.25,
                  until: "sceneEnd",
                },
              ],
            },
          ],
        }),
      ],
    });
    const mixTl = solveVideoTimeline({
      storyboard: mixSb,
      targets: mixTargets,
      video: { widthPx: W, heightPx: H, fps: 10 },
    });
    const holdUnit = mixTl.stateAt(6);
    expect(holdUnit.type).toBe("frame");

    using mixSession = openRasterSession(compiledMix, {
      size: { type: "canvas", width: W, height: H },
    });
    const restFrame = mixSession.renderFrame("mix-p");
    if (holdUnit.type === "frame") {
      const hiFrame = mixSession.renderFrame("mix-p", holdUnit.state);

      // 1. Highlighted page card + highlighted sub-targets render at EXACT full resting brightness (1.0)!
      const cardARest = avgRgbAtCenter(restFrame.data, nodeRect("card-a"));
      const cardAHi = avgRgbAtCenter(hiFrame.data, nodeRect("card-a"));
      expect(cardAHi).toEqual(cardARest);

      const bar0Rest = avgRgbAtCenter(restFrame.data, bar0Rect);
      const bar0Hi = avgRgbAtCenter(hiFrame.data, bar0Rect);
      expect(bar0Hi).toEqual(bar0Rest);

      const row0Rest = avgRgbAtCenter(restFrame.data, {
        x: row0Rect.x + row0Rect.width - 20,
        y: row0Rect.y,
        width: 16,
        height: row0Rect.height,
      });
      const row0Hi = avgRgbAtCenter(hiFrame.data, {
        x: row0Rect.x + row0Rect.width - 20,
        y: row0Rect.y,
        width: 16,
        height: row0Rect.height,
      });
      expect(row0Hi).toEqual(row0Rest);

      const ancARest = avgRgbAtCenter(restFrame.data, ancARect);
      const ancAHi = avgRgbAtCenter(hiFrame.data, ancARect);
      expect(ancAHi).toEqual(ancARest);

      const skGpRest = avgRgbAtCenter(restFrame.data, skGpRect);
      const skGpHi = avgRgbAtCenter(hiFrame.data, skGpRect);
      expect(skGpHi).toEqual(skGpRest);

      // 2. Sibling sub-targets dim ONCE to 0.25 over white bg (expected = 255 * 0.75 + rest * 0.25),
      //    NOT double-dimmed to 0.0625!
      expectSingleDim25(
        avgRgbAtCenter(hiFrame.data, bar1Rect),
        avgRgbAtCenter(restFrame.data, bar1Rect),
        "bar1",
      );
      expectSingleDim25(
        avgRgbAtCenter(hiFrame.data, {
          x: row1Rect.x + row1Rect.width - 20,
          y: row1Rect.y,
          width: 16,
          height: row1Rect.height,
        }),
        avgRgbAtCenter(restFrame.data, {
          x: row1Rect.x + row1Rect.width - 20,
          y: row1Rect.y,
          width: 16,
          height: row1Rect.height,
        }),
        "row1",
      );
      expectSingleDim25(
        avgRgbAtCenter(hiFrame.data, ancBRect),
        avgRgbAtCenter(restFrame.data, ancBRect),
        "ancB",
      );
      expectSingleDim25(
        avgRgbAtCenter(hiFrame.data, skCogsRect),
        avgRgbAtCenter(restFrame.data, skCogsRect),
        "skCogs",
      );
      expectSingleDim25(
        avgRgbAtCenter(hiFrame.data, nodeRect("card-c")),
        avgRgbAtCenter(restFrame.data, nodeRect("card-c")),
        "card-c",
      );

      // 3. 0pt-gap adjacent neighbor right next to chart-b's left edge (x=158, 2px left of chart-b x=160)
      //    stays cleanly dimmed to 0.25 with ZERO cutout padding bleed!
      const adjEdgeRect = { x: 156, y: 60, width: 2, height: 2 };
      expectSingleDim25(
        avgRgbAtCenter(hiFrame.data, adjEdgeRect),
        avgRgbAtCenter(restFrame.data, adjEdgeRect),
        "0pt-gap adjacent neighbor edge",
      );
    }
  });
});
