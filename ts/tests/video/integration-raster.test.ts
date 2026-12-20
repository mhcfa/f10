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
  builtDocument,
  bus,
  busBranch,
  callout,
  chart,
  connectorLabel,
  diagram,
  discMarker,
  document,
  edge,
  flex,
  fr,
  grid,
  gridItem,
  groupedBars,
  growthArrow,
  hRule,
  horizontalBars,
  image,
  lineSeries,
  list,
  listItem,
  multiScenarioLines,
  page,
  port,
  row,
  stack,
  stackedTimelineBars,
  table,
  tableCell,
  tableColumn,
  tableHeaderRow,
  tableRow,
  text,
  theme,
  timelineBars,
  varianceBridge,
} from "../../src/index.js";
import { compile, initNode } from "../../src/node/index.js";
import * as videoBarrel from "../../src/video/index.js";
import {
  auditVideoTimeline,
  barTarget,
  buildCaptionCheckRequest,
  checkTextFills,
  diagramBusBranchTarget,
  groupedBarTarget,
  markTarget,
  nodeTarget,
  openRasterSession,
  scene,
  seriesTarget,
  solveVideoTimeline,
  stackCategoryTarget,
  stackedSegmentTarget,
  storyboard,
  tableBodyRowTarget,
} from "../../src/video/index.js";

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

describe("end-to-end Increment 3 WASM openRasterSession & checkTextFills integration + browser isolation (Scenario 5 & 6)", () => {
  beforeAll(() => {
    initNode();
  });

  it("audits, solves, and renders every FrameRun across all 14 actions + slot captions + fade/slide transitions with zero WASM errors and byte-identical resting frames", () => {
    using compiled = compile(buildIntegrationDoc());
    expect(compiled.hasErrors()).toBe(false);

    const targets = compiled.targets();
    const video = { widthPx: 480, heightPx: 270, fps: 10 };

    const sb = storyboard({
      captions: { mode: "slot", target: "cap-slot", fit: "fixed", maxLines: 2 },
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
                {
                  effect: "typewriter",
                  target: nodeTarget("title"),
                  cursor: true,
                  durationSec: 0.4,
                },
                { effect: "popIn", target: nodeTarget("badge"), durationSec: 0.3 },
                { effect: "wipe", target: nodeTarget("panel-hbars"), durationSec: 0.3 },
                { effect: "drawLine", target: nodeTarget("divider"), durationSec: 0.3 },
                {
                  effect: "growBars",
                  target: nodeTarget("vbars"),
                  durationSec: 0.3,
                  staggerSec: 0.04,
                },
                {
                  effect: "growBars",
                  target: nodeTarget("hbars"),
                  durationSec: 0.3,
                  staggerSec: 0.04,
                },
                {
                  effect: "stepBridge",
                  target: nodeTarget("bridge"),
                  durationSec: 0.3,
                  staggerSec: 0.04,
                },
                {
                  effect: "drawLine",
                  target: nodeTarget("lines"),
                  durationSec: 0.3,
                  staggerSec: 0.05,
                },
                { effect: "kenBurns", target: nodeTarget("photo"), fromScale: 1.0, toScale: 1.08 },
              ],
            },
            {
              id: "ov-2",
              caption: "Q1 laid the foundation before Q4 surged 75%.",
              durationSec: 0.5,
              pauseAfter: 0.2,
              actions: [
                {
                  effect: "drawLine",
                  target: markTarget("vbars", { kind: "growthArrow" }),
                  durationSec: 0.3,
                },
                {
                  effect: "drawLine",
                  target: markTarget("vbars", { kind: "callout" }),
                  durationSec: 0.3,
                },
                {
                  effect: "highlight",
                  target: barTarget("vbars", "Q1"),
                  dimOpacity: 0.25,
                  releaseDurationSec: 0.2,
                },
                { effect: "pulse", target: nodeTarget("badge"), scale: 1.06, durationSec: 0.3 },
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
                  target: barTarget("vbars", "Q4"),
                  dimOpacity: 0.25,
                  releaseDurationSec: 0.2,
                },
                {
                  effect: "emphasisBox",
                  target: nodeTarget("panel-vbars"),
                  rampInSec: 0.1,
                  releaseDurationSec: 0.1,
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
                { effect: "reveal", target: nodeTarget("details-title"), durationSec: 0.3 },
                {
                  effect: "revealRows",
                  target: nodeTarget("tbl"),
                  durationSec: 0.25,
                  staggerSec: 0.05,
                },
                {
                  effect: "revealRows",
                  target: nodeTarget("lst"),
                  groupSubtrees: true,
                  durationSec: 0.25,
                  staggerSec: 0.05,
                },
                {
                  effect: "drawConnector",
                  target: nodeTarget("diag"),
                  durationSec: 0.3,
                  staggerSec: 0.05,
                },
                {
                  effect: "focusRow",
                  target: tableBodyRowTarget("tbl", "Revenue"),
                  releaseDurationSec: 0.2,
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
                  effect: "focusRow",
                  target: tableBodyRowTarget("tbl", "EBITDA"),
                  releaseDurationSec: 0.2,
                },
                {
                  effect: "highlight",
                  target: diagramBusBranchTarget("diag", { fromAnchor: "hub" }, "mp4"),
                  releaseDurationSec: 0.2,
                },
                {
                  effect: "emphasisBox",
                  rect: { x: 20, y: 20, width: 200, height: 40 },
                  rampInSec: 0.1,
                  releaseDurationSec: 0.1,
                },
              ],
            },
          ],
        }),
        scene({
          pageId: "closing",
          captions: { mode: "none" },
          beats: [
            {
              id: "close-1",
              durationSec: 0.5,
              pauseAfter: 0.5,
              actions: [
                { effect: "reveal", target: nodeTarget("closing-title"), durationSec: 0.2 },
              ],
            },
          ],
        }),
      ],
    });

    // 1. Hermetic caption check via real checkTextFills()
    const capReq = buildCaptionCheckRequest(sb, targets);
    expect(capReq).toBeDefined();
    if (capReq === undefined) {
      throw new Error("expected text-fill check request");
    }
    const capReport = checkTextFills(compiled, capReq);
    expect(capReport.hasErrors).toBe(false);

    // 2. Temporal audit integrating TextFillCheckReport
    const auditReport = auditVideoTimeline({
      storyboard: sb,
      targets,
      video,
      captionReport: capReport,
    });
    expect(auditReport.hasErrors).toBe(false);

    // 3. Solve full CFR timeline
    const timeline = solveVideoTimeline({ storyboard: sb, targets, video });
    expect(timeline.totalFrames).toBeGreaterThan(0);
    expect(timeline.uniqueRenderUnits).toBeLessThan(timeline.totalFrames);

    // 4. Render EVERY unique FrameRun through real Increment 3 WASM openRasterSession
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

        // Resting frame on "closing" scene (caption mode "none", after reveal completed) MUST be exact `{}` and byte-identical!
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

  it("enforces the 5-tier chart overwrite lattice in real WASM RasterSession pixels (stacked growBars + reveal/popIn during highlight)", () => {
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

    // Case 1: highlight(stackCategory 0) during growBars(order: "series") while Series 1 is un-entered
    const sbStacked = storyboard({
      captions: { mode: "none" },
      scenes: [
        scene({
          pageId: "stacked-page",
          beats: [
            {
              durationSec: 2.0,
              pauseAfter: 0,
              actions: [
                {
                  effect: "growBars",
                  target: nodeTarget("sbars"),
                  order: "series",
                  staggerSec: 1.0,
                  durationSec: 0.5,
                },
                {
                  effect: "highlight",
                  target: stackCategoryTarget("sbars", 0),
                  dimOpacity: 0.25,
                  delaySec: 0.5,
                  rampInSec: 0,
                  until: "sceneEnd",
                },
              ],
            },
          ],
        }),
      ],
    });
    const tlStacked = solveVideoTimeline({ storyboard: sbStacked, targets, video });
    const unitUnentered = tlStacked.stateAt(6); // t = 0.6s: Series 1 un-entered (< 1.0s), stackCategory 0 highlighted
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
      captions: { mode: "none" },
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
                  target: barTarget("vbars", 0),
                  dimOpacity: 0.25,
                  rampInSec: 0,
                  until: "sceneEnd",
                },
                {
                  effect: "reveal",
                  target: barTarget("vbars", 1),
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

    // Case 3: reveal(series 0) & popIn(series 0) during highlight(groupedBar(0, 0)):
    // spotlighted leaf stays modulated by entering ancestor (never pops to 1.0), sibling never exceeds dimOpacity!
    for (const effect of ["reveal", "popIn"] as const) {
      const sbGrouped = storyboard({
        captions: { mode: "none" },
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
                    target: groupedBarTarget("gbars", { category: 0, series: 0 }),
                    dimOpacity: 0.25,
                    rampInSec: 0,
                    until: "sceneEnd",
                  },
                  effect === "reveal"
                    ? {
                        effect: "reveal",
                        target: seriesTarget("gbars", 0),
                        from: "none",
                        delaySec: 0.2,
                        durationSec: 0.8,
                      }
                    : {
                        effect: "popIn",
                        target: seriesTarget("gbars", 0),
                        fromScale: 0.85,
                        overshoot: 1.04,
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
        const leftMid = measureColorInk(
          fMid.data,
          video.widthPx,
          video.heightPx,
          0,
          midX,
          redExcess,
        );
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
    }

    // Case 4 (Pass 2): growBars(order: "series", durationSec: 0.8) + highlight(groupedBar(0, 0), dimOpacity: 0.25)
    // on groupedBars (`showValues: true`): zero premature green label pixels at u < 0.6!
    const sbGrowLabels = storyboard({
      captions: { mode: "none" },
      scenes: [
        scene({
          pageId: "grouped-labeled-page",
          beats: [
            {
              durationSec: 2.0,
              pauseAfter: 0,
              actions: [
                {
                  effect: "growBars",
                  target: nodeTarget("gbars-lbl"),
                  order: "series",
                  durationSec: 0.8,
                  staggerSec: 0.2,
                },
                {
                  effect: "highlight",
                  target: groupedBarTarget("gbars-lbl", { category: 0, series: 0 }),
                  dimOpacity: 0.25,
                  rampInSec: 0,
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
      captions: { mode: "none" },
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
                  target: seriesTarget("gbars", 0, "shape"),
                  from: "none",
                  delaySec: 0.5,
                  durationSec: 0.8,
                },
                {
                  effect: "highlight",
                  target: groupedBarTarget("gbars", { category: 0, series: 0 }),
                  dimOpacity: 0.25,
                  rampInSec: 0,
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
      captions: { mode: "none" },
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
                  target: stackCategoryTarget("sbars", 1),
                  from: "none",
                  delaySec: 0.2,
                  durationSec: 0.8,
                },
                {
                  effect: "highlight",
                  target: seriesTarget("sbars", 0),
                  dimOpacity: 0.25,
                  rampInSec: 0,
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
      captions: { mode: "none" },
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
                  target: stackCategoryTarget("sbars", 1),
                  from: "none",
                  delaySec: 0.5,
                  durationSec: 0.8,
                },
                {
                  effect: "highlight",
                  target: seriesTarget("sbars", 0, "shape"),
                  dimOpacity: 0.25,
                  rampInSec: 0,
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
      captions: { mode: "none" },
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
                  target: seriesTarget("sbars", 1, "shape"),
                  from: "none",
                  delaySec: 0.5,
                  durationSec: 0.8,
                },
                {
                  effect: "highlight",
                  target: stackCategoryTarget("sbars", 0, "shape"),
                  dimOpacity: 0.25,
                  rampInSec: 0,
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
      captions: { mode: "none" },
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
                  target: seriesTarget("sbars", 0, "shape"),
                  dimOpacity: 0.25,
                  rampInSec: 0,
                  releaseDurationSec: 0.4,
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
                  target: stackCategoryTarget("sbars", 0, "shape"),
                  dimOpacity: 0.25,
                  rampInSec: 0.4,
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
      captions: { mode: "none" },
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
                  target: groupedBarTarget("gbars", { category: 0, series: 0 }),
                  from: "none",
                  delaySec: 0.2,
                  durationSec: 0.8,
                },
                {
                  effect: "highlight",
                  target: seriesTarget("gbars", 0, "shape"),
                  dimOpacity: 0.25,
                  rampInSec: 0,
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
      captions: { mode: "none" },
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
                  target: stackedSegmentTarget("sbars", { category: 0, series: 0 }),
                  from: "none",
                  delaySec: 0.2,
                  durationSec: 0.8,
                },
                {
                  effect: "highlight",
                  target: seriesTarget("sbars", 0, "shape"),
                  dimOpacity: 0.25,
                  rampInSec: 0,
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

    // Case 10 (Blocker 3): growBars(order: "series") on stackedTimelineBars (`segmentLabels: "fit"`)
    // + highlight(stackedSegment(0, 1)): inside segment label renders at exact `lateFade(u_1, 0.6, 1.0)`
    // (NOT `fade^2`), verified in real WASM pixels against explicit `fade` vs `fade^2` reference frames.
    const sbStackedGrowSegSpot = storyboard({
      captions: { mode: "none" },
      scenes: [
        scene({
          pageId: "stacked-labeled-page",
          beats: [
            {
              durationSec: 2.0,
              pauseAfter: 0,
              actions: [
                {
                  effect: "growBars",
                  target: nodeTarget("sbars-lbl"),
                  order: "series",
                  staggerSec: 0.6,
                  durationSec: 0.8,
                },
                {
                  effect: "highlight",
                  target: stackedSegmentTarget("sbars-lbl", { category: 0, series: 1 }),
                  dimOpacity: 0.25,
                  rampInSec: 0,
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
});
