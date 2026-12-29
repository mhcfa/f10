import {
  areaSeries,
  assetFile,
  barSeries,
  box,
  builtDocument,
  bus,
  busBranch,
  callout,
  chart,
  connectorLabel,
  corridorRoute,
  diagram,
  document,
  edge,
  exhibit,
  flex,
  fr,
  grid,
  gridItem,
  groupedTreemap,
  hRule,
  image,
  list,
  page,
  pageNumber,
  port,
  ratioBend,
  referenceLine,
  row,
  sankey,
  sankeyLink,
  sankeyNode,
  sankeyStage,
  span,
  spring,
  squareMarker,
  stack,
  stackedArea,
  stackedTimelineBars,
  strong,
  table,
  tableCell,
  tableColumn,
  tableHeaderRow,
  tableRow,
  text,
  totalPages,
  treemapGroup,
  treemapItem,
} from "f10-engine";
import type { BuiltDocument, NodeSpec } from "f10-engine";
import { obsidian, paperLight } from "./themes.ts";

const PAGE_W = 960;
const PAGE_H = 540;

function slideChrome(opts: {
  readonly headerId?: string;
  readonly kicker: string;
  readonly title: string;
  readonly slideNum: string;
  readonly body: NodeSpec;
}): NodeSpec {
  return box(
    {
      padding: [22, 34, 18, 34],
      align: "stretch",
      valign: "stretch",
    },
    stack({ gap: 12, align: "stretch" }, [
      stack(
        {
          ...(opts.headerId !== undefined ? { id: opts.headerId } : {}),
          gap: 7,
          align: "stretch",
        },
        [
          row({ gap: 16, valign: "end" }, [
            flex(
              1,
              stack({ gap: 2, align: "stretch" }, [
                text("kicker", opts.kicker),
                text("slideTitle", opts.title),
              ]),
            ),
            text("footer", `${opts.slideNum} / 09`),
          ]),
          hRule({ weight: 0.75, color: "border" }),
        ],
      ),
      flex(1, opts.body),
      row({ gap: 12, valign: "center" }, [
        text("footer", "F10-ENGINE/VIDEO · SILENT MOTION CATALOG"),
        spring(),
        text("footer", ["SLIDE ", pageNumber(), " OF ", totalPages()]),
      ]),
    ]),
  );
}

function stepChip(opts: {
  readonly id?: string;
  readonly label: string;
  readonly detail: string;
  readonly dark?: boolean;
}): NodeSpec {
  return box(
    {
      ...(opts.id !== undefined ? { id: opts.id } : {}),
      padding: [6, 10],
      fill: opts.dark === true ? "well" : "tint",
      stroke: { weight: 0.75, color: "border" },
      radius: 6,
      align: "stretch",
    },
    stack({ gap: 1, align: "stretch" }, [
      text("monoTag", opts.label),
      text("bodyMuted", opts.detail),
    ]),
  );
}

function darkPill(
  label: string,
  accent: "teal" | "cyan" | "amber" | "violet",
  id?: string,
): NodeSpec {
  const fillByAccent = {
    teal: "tealDeep",
    cyan: "cyanDeep",
    amber: "amberDeep",
    violet: "violetDeep",
  } as const;
  return box(
    {
      ...(id !== undefined ? { id } : {}),
      padding: [3, 7],
      fill: fillByAccent[accent],
      stroke: { weight: 0.9, color: accent },
      radius: 4,
    },
    text("diagPill", label),
  );
}

function lightPill(label: string, accent: "teal" | "cyan" | "amber"): NodeSpec {
  const fillByAccent = {
    teal: "tealTint",
    cyan: "cyanTint",
    amber: "amberTint",
  } as const;
  return box(
    {
      padding: [3, 7],
      fill: fillByAccent[accent],
      stroke: { weight: 0.9, color: accent },
      radius: 4,
    },
    text("diagPill", label),
  );
}

function darkAnchorCard(
  anchor: string,
  title: string,
  meta: string,
  accent: "teal" | "cyan" | "amber" | "violet",
): NodeSpec {
  return box(
    {
      anchor,
      padding: [10, 12],
      fill: "cardRaised",
      stroke: { weight: 1.1, color: accent },
      radius: 8,
      align: "stretch",
    },
    stack({ gap: 2, align: "stretch" }, [
      text("diagTitle", title),
      text("diagMeta", meta, { color: accent }),
    ]),
  );
}

function lightAnchorCard(
  anchor: string,
  title: string,
  meta: string,
  accent: "teal" | "cyan" | "amber",
): NodeSpec {
  return box(
    {
      anchor,
      padding: [11, 13],
      fill: "card",
      stroke: { weight: 1.2, color: accent },
      radius: 8,
      align: "stretch",
    },
    stack({ gap: 2, align: "stretch" }, [
      text("diagTitle", title),
      text("diagMeta", meta, { color: accent }),
    ]),
  );
}

// ── Shared 3-stage Sankey spec for Slide 2 side-by-side comparison ──────────────
function makePowerSplitSankey() {
  return sankey({
    stages: [
      sankeyStage(
        [
          sankeyNode("solar", "Solar", { color: "amber" }),
          sankeyNode("wind", "Wind", { color: "cyan" }),
        ],
        { label: "Supply" },
      ),
      sankeyStage(
        [
          sankeyNode("dc", "DC Bus", { color: "teal" }),
          sankeyNode("ac", "AC Grid", { color: "violet" }),
        ],
        { label: "Bus" },
      ),
      sankeyStage(
        [
          sankeyNode("compute", "Compute", { color: "teal" }),
          sankeyNode("loss", "Loss", { color: "neutral" }),
        ],
        { label: "Load" },
      ),
    ],
    links: [
      sankeyLink("solar", "dc", 48),
      sankeyLink("solar", "ac", 8),
      sankeyLink("solar", "loss", 4),
      sankeyLink("wind", "dc", 8),
      sankeyLink("wind", "ac", 32),
      sankeyLink("dc", "compute", 52),
      sankeyLink("dc", "loss", 4),
      sankeyLink("ac", "compute", 28),
      sankeyLink("ac", "loss", 12),
    ],
    valueFmt: "{:.0f} MW",
    nodeLabels: "nameAndValue",
    linkColorMode: "source",
    fillOpacity: 0.44,
  });
}

// ── Shared Stacked Bar spec for Slide 6 category-vs-series comparison ───────────
const STACK_CATEGORIES = ["Q1", "Q2", "Q3", "Q4"] as const;
const STACK_SERIES = [
  barSeries("Core", [24, 28, 33, 39], { color: "teal" }),
  barSeries("Cloud", [12, 17, 23, 31], { color: "cyan" }),
  barSeries("Services", [8, 9, 10, 12], { color: "amber" }),
];

// ── Slide 1: Sankey sankeyPath Choreography (Paper Light) ─────────────────────
const sankeyPathsPage = page(
  {
    id: "sankey-paths",
    theme: "paperLight",
    fill: "canvas",
    bookmark: "01 — Sankey Path Choreography",
  },
  slideChrome({
    headerId: "s1-header",
    kicker: "01 · SANKEY PATH CHOREOGRAPHY",
    title: "Draw Sankey Flows by Path: Hop-by-Hop, Concurrent Fan-Out & Unit Reveal",
    slideNum: "01",
    body: stack({ gap: 10, align: "stretch" }, [
      flex(
        1,
        box(
          {
            padding: [14, 18],
            fill: "card",
            stroke: { weight: 1, color: "border" },
            radius: 10,
            align: "stretch",
            valign: "stretch",
          },
          exhibit({
            title: text("cardTitle", "Capital Flow DAG ($100M ARR Allocation)"),
            subtitle: text(
              "cardSub",
              "Beat 1: spine path -> Beat 2: targets[] concurrent fan-out -> Beat 3: reveal unit paths + cross-links -> Beat 4: path highlight & zoom",
            ),
            gap: 8,
            headerGap: 2,
            body: chart(
              sankey({
                stages: [
                  sankeyStage([sankeyNode("rev", "Gross ARR", { color: "amber" })], {
                    label: "Revenue",
                  }),
                  sankeyStage(
                    [
                      sankeyNode("ent", "Enterprise", { color: "teal" }),
                      sankeyNode("plg", "Self-Serve", { color: "cyan" }),
                      sankeyNode("part", "Partners", { color: "amber" }),
                    ],
                    { label: "Channel" },
                  ),
                  sankeyStage(
                    [
                      sankeyNode("rnd", "R&D Core", { color: "teal" }),
                      sankeyNode("gtm", "Sales & GTM", { color: "cyan" }),
                      sankeyNode("infra", "Cloud Infra", { color: "blueDeep" }),
                      sankeyNode("ga", "G&A Ops", { color: "slate" }),
                    ],
                    { label: "Function" },
                  ),
                  sankeyStage(
                    [
                      sankeyNode("fcf", "Free Cash", { color: "teal" }),
                      sankeyNode("reinv", "Growth Reinv.", { color: "cyan" }),
                      sankeyNode("opex", "Fixed Cost", { color: "neutral" }),
                    ],
                    { label: "Outcome" },
                  ),
                ],
                links: [
                  sankeyLink("rev", "ent", 58),
                  sankeyLink("rev", "plg", 28),
                  sankeyLink("rev", "part", 14),
                  sankeyLink("ent", "rnd", 24),
                  sankeyLink("ent", "gtm", 22),
                  sankeyLink("ent", "infra", 12),
                  sankeyLink("plg", "rnd", 10),
                  sankeyLink("plg", "infra", 10),
                  sankeyLink("plg", "ga", 8),
                  sankeyLink("part", "gtm", 8),
                  sankeyLink("part", "opex", 6),
                  sankeyLink("rnd", "fcf", 22),
                  sankeyLink("rnd", "reinv", 12),
                  sankeyLink("gtm", "reinv", 20),
                  sankeyLink("gtm", "opex", 10),
                  sankeyLink("infra", "fcf", 10),
                  sankeyLink("infra", "opex", 12),
                  sankeyLink("ga", "opex", 8),
                ],
                valueFmt: "${:.0f}M",
                nodeLabels: "nameAndValue",
                linkColorMode: "source",
                fillOpacity: 0.42,
              }),
              { id: "chart-sankey-paths" },
            ),
          }),
        ),
      ),
      row({ gap: 10, valign: "stretch" }, [
        flex(
          1,
          stepChip({
            id: "s1-chip-1",
            label: "1 · revealChart(sankeyPath)",
            detail: "Hop-by-hop: node scale -> link wipe",
          }),
        ),
        flex(
          1,
          stepChip({
            id: "s1-chip-2",
            label: "2 · targets[] staggerSec: 0",
            detail: "Concurrent fan-out; DAG skips shared hub",
          }),
        ),
        flex(
          1,
          stepChip({
            id: "s1-chip-3",
            label: "3 · reveal(targets[sankeyPath])",
            detail: "Whole-path slide+fade unit entrance",
          }),
        ),
        flex(
          1,
          stepChip({
            id: "s1-chip-4",
            label: "4 · highlight + zoom + box",
            detail: "sankeyPath union zoom, dedup pools & box",
          }),
        ),
      ]),
    ]),
  }),
);

// ── Slide 2: Whole-Chart Stage Wave vs. Granular targets[] (Obsidian) ─────────
const sankeyVariantsPage = page(
  {
    id: "sankey-variants",
    theme: "obsidian",
    fill: "canvas",
    bookmark: "02 — Sankey Entrance Variants",
  },
  slideChrome({
    headerId: "s2-header",
    kicker: "02 · SANKEY ENTRANCE VARIANTS",
    title: "Whole-Chart Stage Wave vs. Explicit sankeyStage / sankeyNode / sankeyLink",
    slideNum: "02",
    body: row({ gap: 16, valign: "stretch" }, [
      flex(
        1,
        box(
          {
            padding: [14, 16],
            fill: "card",
            stroke: { weight: 1, color: "border" },
            radius: 10,
            align: "stretch",
            valign: "stretch",
          },
          exhibit({
            title: text("cardTitle", "A · Whole-Chart revealChart(target.node)"),
            subtitle: text(
              "cardSub",
              "Automatic stage-by-stage scale + interleaved left-to-right ribbon wipes",
            ),
            gap: 8,
            headerGap: 2,
            body: chart(makePowerSplitSankey(), { id: "chart-sankey-whole" }),
          }),
        ),
      ),
      flex(
        1,
        box(
          {
            padding: [14, 16],
            fill: "card",
            stroke: { weight: 1, color: "border" },
            radius: 10,
            align: "stretch",
            valign: "stretch",
          },
          exhibit({
            title: text("cardTitle", "B · Manual targets[] Assembly"),
            subtitle: text(
              "cardSub",
              "Endpoints (stage 0 & 2) first -> middle hub nodes -> prioritized links",
            ),
            gap: 8,
            headerGap: 2,
            body: chart(makePowerSplitSankey(), { id: "chart-sankey-manual" }),
          }),
        ),
      ),
    ]),
  }),
);

// ── Slide 3: Diagram Staged Draw-Out (Obsidian) ───────────────────────────────
const diagramStagedPage = page(
  {
    id: "diagram-staged",
    theme: "obsidian",
    fill: "canvas",
    bookmark: "03 — Diagram Staged Build",
  },
  slideChrome({
    headerId: "s3-header",
    kicker: "03 · DIAGRAM GRANULAR DRAW-OUT",
    title: "Draw a Diagram Piece by Piece: Anchors, Edges, Bus Branches & Explicit Labels",
    slideNum: "03",
    body: box(
      {
        fill: "card",
        stroke: { weight: 1, color: "border" },
        radius: 10,
        align: "stretch",
        valign: "stretch",
      },
      diagram(
        {
          id: "diag-staged",
          connectors: [
            edge({
              from: port("src-web", "bottom"),
              to: port("router", "top", 0.25),
              route: "elbow",
              stroke: { weight: 1.5, color: "teal" },
              endArrow: "triangle",
            }),
            edge({
              from: port("src-api", "bottom"),
              to: port("router", "top", 0.68),
              route: "elbow",
              stroke: { weight: 1.5, color: "teal" },
              endArrow: "triangle",
              labels: connectorLabel(
                { segment: 1, at: 0.5 },
                darkPill("12.8 Tbps · Explicit reveal", "teal", "lbl-ingress"),
              ),
            }),
            edge({
              from: port("src-iot", "bottom"),
              to: port("cache", "top"),
              route: "straight",
              stroke: { weight: 1.5, color: "cyan" },
              endArrow: "triangle",
            }),
            edge({
              from: port("cache", "left"),
              to: port("router", "right"),
              route: "straight",
              stroke: { weight: 1.6, color: "violet", style: "dotted" },
              endArrow: "triangle",
              labels: connectorLabel({ at: 0.5 }, darkPill("Dotted\nPolicy", "violet")),
            }),
            bus({
              from: port("router", "bottom"),
              bend: ratioBend(0.32),
              stroke: { weight: 1.6, color: "cyan" },
              endArrow: "triangle",
              branches: [
                busBranch(
                  port("wk-train", "top"),
                  connectorLabel({ at: 0.45 }, darkPill("Branch 0 · Train", "cyan")),
                ),
                busBranch(
                  port("wk-infer", "top"),
                  connectorLabel({ at: 0.45 }, darkPill("Branch 1 · Infer", "cyan")),
                ),
                busBranch(
                  port("wk-batch", "top"),
                  connectorLabel({ at: 0.45 }, darkPill("Branch 2 · Batch", "cyan")),
                ),
              ],
            }),
            edge({
              from: port("wk-train", "left"),
              to: port("router", "left"),
              route: corridorRoute(38),
              stroke: { weight: 1.5, color: "amber", style: "dashed" },
              endArrow: "triangle",
              labels: connectorLabel(
                { segment: 1, at: 0.5, offset: { x: -20, y: 0 } },
                darkPill("Dashed\nCorridor", "amber"),
              ),
            }),
          ],
        },
        box(
          {
            padding: [18, 28, 18, 126],
            align: "stretch",
            valign: "center",
          },
          stack({ gap: 58, align: "stretch" }, [
            row({ gap: 18, valign: "stretch" }, [
              flex(1, darkAnchorCard("src-web", "Web Edge", "HTTP/3 · TLS", "teal")),
              flex(1, darkAnchorCard("src-api", "REST Gateway", "gRPC · Auth", "teal")),
              flex(1, darkAnchorCard("src-iot", "IoT Stream", "MQTT · Telemetry", "cyan")),
            ]),
            row({ gap: 82, valign: "stretch" }, [
              flex(
                2.05,
                box(
                  {
                    anchor: "router",
                    padding: [13, 18],
                    fill: "well",
                    stroke: { weight: 1.5, color: "teal" },
                    radius: 9,
                    align: "stretch",
                  },
                  stack({ gap: 3, align: "stretch" }, [
                    text("kicker", "OPTICAL SWITCH FABRIC"),
                    text("diagTitle", "Core Wavelength Router · Individual Bus Branch Fan-Out"),
                    text(
                      "bodyMuted",
                      "Trunk & crossbar arms sweep progressively via draw({ targets: [diagramBusBranch(...)] })",
                    ),
                  ]),
                ),
              ),
              flex(0.95, darkAnchorCard("cache", "Policy Cache", "Dotted edge sync", "violet")),
            ]),
            row({ gap: 18, valign: "stretch" }, [
              flex(1, darkAnchorCard("wk-train", "Training Pod", "38 MW · Feedback", "teal")),
              flex(1, darkAnchorCard("wk-infer", "Inference Pod", "14 ms SLA", "cyan")),
              flex(1, darkAnchorCard("wk-batch", "Batch Archive", "RDMA Cold Tier", "amber")),
            ]),
          ]),
        ),
      ),
    ),
  }),
);

// ── Slide 4: Horizontal Bus Fan-Out & Pre-Framed Camera (Paper Light) ─────────
const diagramBusCameraPage = page(
  {
    id: "diagram-bus-camera",
    theme: "paperLight",
    fill: "canvas",
    bookmark: "04 — Whole-Diagram Bus Fan-Out & Camera Cuts",
  },
  slideChrome({
    kicker: "04 · WHOLE-DIAGRAM BUS FAN-OUT & CAMERA KINEMATICS",
    title: "Horizontal Bus Junction Fan-Out + Pre-Framed zoom (durationSec: 0) & Hard Cuts",
    slideNum: "04",
    body: box(
      {
        fill: "card",
        stroke: { weight: 1, color: "border" },
        radius: 10,
        align: "stretch",
        valign: "stretch",
      },
      diagram(
        {
          id: "diag-bus-flow",
          connectors: [
            bus({
              from: port("ingest", "right"),
              bend: ratioBend(0.38),
              stroke: { weight: 1.8, color: "teal" },
              endArrow: "triangle",
              branches: [
                busBranch(
                  port("eng-parse", "left"),
                  connectorLabel({ at: 0.45 }, lightPill("Parse", "teal")),
                ),
                busBranch(
                  port("eng-enrich", "left"),
                  connectorLabel({ at: 0.45 }, lightPill("Enrich", "teal")),
                ),
                busBranch(
                  port("eng-score", "left"),
                  connectorLabel({ at: 0.45 }, lightPill("Score", "teal")),
                ),
              ],
            }),
            edge({
              from: port("eng-parse", "right"),
              to: port("ledger", "left", 0.22),
              route: "elbow",
              stroke: { weight: 1.5, color: "cyan" },
              endArrow: "triangle",
            }),
            edge({
              from: port("eng-enrich", "right"),
              to: port("ledger", "left", 0.5),
              route: "straight",
              stroke: { weight: 1.5, color: "cyan" },
              endArrow: "triangle",
            }),
            edge({
              from: port("eng-score", "right"),
              to: port("ledger", "left", 0.78),
              route: "elbow",
              stroke: { weight: 1.5, color: "cyan" },
              endArrow: "triangle",
            }),
            edge({
              from: port("ledger", "top"),
              to: port("ingest", "top"),
              route: corridorRoute(122),
              stroke: { weight: 1.4, color: "amber", style: "dashed" },
              endArrow: "triangle",
              labels: connectorLabel(
                { segment: 1, at: 0.5 },
                lightPill("End-to-End Audit Return (corridorRoute)", "amber"),
              ),
            }),
          ],
        },
        box(
          {
            padding: [68, 28, 22, 28],
            align: "stretch",
            valign: "center",
          },
          row({ gap: 96, valign: "center" }, [
            box(
              { width: 176, align: "stretch" },
              lightAnchorCard("ingest", "Ingest Hub", "Pre-framed zoom (0s)", "teal"),
            ),
            flex(
              1,
              stack({ gap: 28, align: "stretch" }, [
                lightAnchorCard("eng-parse", "Schema Parser", "Strict AST validation", "cyan"),
                lightAnchorCard("eng-enrich", "Feature Enricher", "Real-time joins", "cyan"),
                lightAnchorCard("eng-score", "Risk Scorer", "Deterministic rules", "cyan"),
              ]),
            ),
            box(
              { width: 176, align: "stretch" },
              lightAnchorCard("ledger", "Audit Ledger", "Hard-cut zoom target", "amber"),
            ),
          ]),
        ),
      ),
    ),
  }),
);

// ── Slide 5: SVG Draw-On 2x2 Matrix + Layered svgElement targets[] (Obsidian) ─
function svgModeCard(opts: {
  readonly cardId: string;
  readonly svgId: string;
  readonly modeLabel: string;
  readonly subLabel: string;
}): NodeSpec {
  return box(
    {
      id: opts.cardId,
      padding: [10, 12],
      fill: "card",
      stroke: { weight: 1, color: "border" },
      radius: 9,
      align: "stretch",
      valign: "stretch",
    },
    stack({ gap: 6, align: "stretch" }, [
      stack({ gap: 1, align: "stretch" }, [
        text("monoTag", opts.modeLabel),
        text("bodyMuted", opts.subLabel),
      ]),
      flex(
        1,
        box(
          { align: "center", valign: "center" },
          box({ width: 122, height: 122 }, image("emblem", { id: opts.svgId, fit: "contain" })),
        ),
      ),
    ]),
  );
}

const svgMatrixPage = page(
  {
    id: "svg-draw-matrix",
    theme: "obsidian",
    fill: "canvas",
    bookmark: "05 — SVG Draw-On Matrix",
  },
  slideChrome({
    headerId: "s5-header",
    kicker: "05 · SVG DRAW-ON STYLING MATRIX",
    title: "All 4 SVG draw Modes (fillMode × order) + Per-Layer target.svgElement targets[]",
    slideNum: "05",
    body: row({ gap: 16, valign: "stretch" }, [
      flex(
        1.48,
        grid(
          {
            columns: [fr(1), fr(1)],
            rows: [fr(1), fr(1)],
            colGap: 12,
            rowGap: 12,
          },
          [
            gridItem(
              { col: 0, row: 0 },
              svgModeCard({
                cardId: "s5-card-ts",
                svgId: "svg-ts",
                modeLabel: 'fillMode: "traceThenFill" · "sequential"',
                subLabel: "Traces every shape one-by-one, then cross-fades fills",
              }),
            ),
            gridItem(
              { col: 1, row: 0 },
              svgModeCard({
                cardId: "s5-card-tp",
                svgId: "svg-tp",
                modeLabel: 'fillMode: "traceThenFill" · "parallel"',
                subLabel: "Traces all outlines simultaneously, then fills together",
              }),
            ),
            gridItem(
              { col: 0, row: 1 },
              svgModeCard({
                cardId: "s5-card-fs",
                svgId: "svg-fs",
                modeLabel: 'fillMode: "fade" · "sequential"',
                subLabel: "Traces stroked paths in order; fades fill-only shapes",
              }),
            ),
            gridItem(
              { col: 1, row: 1 },
              svgModeCard({
                cardId: "s5-card-fp",
                svgId: "svg-fp",
                modeLabel: 'fillMode: "fade" · "parallel"',
                subLabel: "Traces all strokes together; fades fill-only shapes",
              }),
            ),
          ],
        ),
      ),
      flex(
        1,
        box(
          {
            id: "s5-layered-card",
            padding: [14, 16],
            fill: "card",
            stroke: { weight: 1, color: "borderStrong" },
            radius: 10,
            align: "stretch",
            valign: "stretch",
          },
          stack({ gap: 10, align: "stretch" }, [
            stack({ gap: 2, align: "stretch" }, [
              text("monoTag", "LAYERED target.svgElement targets[]"),
              text("cardTitle", "Staged Layer Draw + Element Spotlight"),
              text(
                "cardSub",
                "1. #outer-frame -> 2. #dash-track -> 3. #signal-rays -> 4. #core-hex",
              ),
            ]),
            flex(
              1,
              box(
                { align: "center", valign: "center" },
                box(
                  { width: 224, height: 224 },
                  image("emblem", { id: "svg-layered", fit: "contain" }),
                ),
              ),
            ),
            stepChip({
              dark: true,
              label: "Zero-Drift Dashed Orbit",
              detail: "#dash-track pre-dashes resting arcs before clipping",
            }),
          ]),
        ),
      ),
    ]),
  }),
);

// ── Slide 6: Chart Choreography & Mixed targets[] (Paper Light) ───────────────
const chartChoreographyPage = page(
  {
    id: "chart-choreography",
    theme: "paperLight",
    fill: "canvas",
    bookmark: "06 — Chart Reveal Choreography",
  },
  slideChrome({
    headerId: "s6-header",
    kicker: "06 · CHART CHOREOGRAPHY & MIXED targets[]",
    title: "Stacked Bar Order, Plot-Box Wipe, Squarified Treemap & Stroke Mark draw",
    slideNum: "06",
    body: stack({ gap: 10, align: "stretch" }, [
      flex(
        1,
        grid(
          {
            columns: [fr(1), fr(1)],
            rows: [fr(1), fr(1)],
            colGap: 14,
            rowGap: 12,
          },
          [
            gridItem(
              { col: 0, row: 0 },
              box(
                {
                  padding: [10, 14],
                  fill: "card",
                  stroke: { weight: 1, color: "border" },
                  radius: 9,
                  align: "stretch",
                  valign: "stretch",
                },
                exhibit({
                  title: text("cardTitle", 'stackedTimelineBars · order: "category"'),
                  gap: 4,
                  body: chart(
                    stackedTimelineBars({
                      categories: [...STACK_CATEGORIES],
                      series: STACK_SERIES,
                      valueFmt: "${:.0f}M",
                      yLim: [0, 95],
                    }),
                    { id: "chart-stack-cat" },
                  ),
                }),
              ),
            ),
            gridItem(
              { col: 1, row: 0 },
              box(
                {
                  padding: [10, 14],
                  fill: "card",
                  stroke: { weight: 1, color: "border" },
                  radius: 9,
                  align: "stretch",
                  valign: "stretch",
                },
                exhibit({
                  title: text("cardTitle", 'stackedTimelineBars · order: "series"'),
                  gap: 4,
                  body: chart(
                    stackedTimelineBars({
                      categories: [...STACK_CATEGORIES],
                      series: STACK_SERIES,
                      valueFmt: "${:.0f}M",
                      yLim: [0, 95],
                    }),
                    { id: "chart-stack-ser" },
                  ),
                }),
              ),
            ),
            gridItem(
              { col: 0, row: 1 },
              box(
                {
                  padding: [10, 14],
                  fill: "card",
                  stroke: { weight: 1, color: "border" },
                  radius: 9,
                  align: "stretch",
                  valign: "stretch",
                },
                exhibit({
                  title: text("cardTitle", "stackedArea Wipe + draw(targets[marks])"),
                  gap: 4,
                  body: chart(
                    stackedArea({
                      categories: ["2024", "2025", "2026E", "2027E"],
                      series: [
                        areaSeries("Compute", [18, 28, 42, 58], { color: "teal" }),
                        areaSeries("Optical", [10, 15, 22, 30], { color: "cyan" }),
                      ],
                      valueFmt: "{:.0f} MW",
                      yLim: [0, 100],
                      marks: [
                        referenceLine(75, {
                          color: "amber",
                          label: "75 MW Target",
                          lineStyle: "dashed",
                        }),
                        callout({
                          categoryIndex: 3,
                          value: 88,
                          text: "88 MW Peak",
                          color: "teal",
                        }),
                      ],
                    }),
                    { id: "chart-area" },
                  ),
                }),
              ),
            ),
            gridItem(
              { col: 1, row: 1 },
              box(
                {
                  padding: [10, 14],
                  fill: "card",
                  stroke: { weight: 1, color: "border" },
                  radius: 9,
                  align: "stretch",
                  valign: "stretch",
                },
                exhibit({
                  title: text("cardTitle", "groupedTreemap · Squarified layoutOrder Cascade"),
                  gap: 4,
                  body: chart(
                    groupedTreemap({
                      groups: [
                        treemapGroup(
                          "Compute",
                          [
                            treemapItem("Training", 42),
                            treemapItem("Inference", 26),
                            treemapItem("Fine-Tune", 12),
                          ],
                          { color: "teal" },
                        ),
                        treemapGroup(
                          "Fabric",
                          [treemapItem("Laser Ring", 14), treemapItem("Switch", 6)],
                          { color: "cyan" },
                        ),
                      ],
                    }),
                    { id: "chart-treemap" },
                  ),
                }),
              ),
            ),
          ],
        ),
      ),
      box(
        {
          id: "s6-note",
          padding: [8, 14],
          fill: "tint",
          stroke: { weight: 0.75, color: "border" },
          radius: 7,
          align: "stretch",
        },
        text("body", [
          "Mixed-preset ",
          strong("revealChart({ targets: [stackedArea, groupedTreemap] })"),
          " pairs with mixed ",
          strong("zoom([treemapGroup, span])"),
          " and light-theme ",
          span({ id: "s6-wash-span", color: "teal", weight: 700 }, 'fillBlend: "auto" -> Multiply'),
          ".",
        ]),
      ),
    ]),
  }),
);

// ── Slide 7: 5 Reveal Directions, Rules, Rows & 3 Emphasis Styles (Obsidian) ─
function directionChip(id: string, dir: string, desc: string, accent: string): NodeSpec {
  return box(
    {
      id,
      padding: [9, 12],
      fill: "cardRaised",
      stroke: { weight: 1.1, color: accent },
      radius: 8,
      align: "stretch",
    },
    stack({ gap: 2, align: "stretch" }, [
      text("chipTitle", `from: "${dir}"`, { color: accent }),
      text("chipSub", desc),
    ]),
  );
}

const entrancesAndEmphasisPage = page(
  {
    id: "entrances-and-emphasis",
    theme: "obsidian",
    fill: "canvas",
    bookmark: "07 — Entrances, Rows & Emphasis Palette",
  },
  slideChrome({
    headerId: "s7-header",
    kicker: "07 · ENTRANCES, RULES, ROWS & EMPHASIS OVERLAYS",
    title: "5 reveal Directions, Arrowed Rules, revealRows(targets[]) & 3 emphasisBox Styles",
    slideNum: "07",
    body: stack({ gap: 14, align: "stretch" }, [
      box(
        {
          padding: [12, 16],
          fill: "card",
          stroke: { weight: 1, color: "border" },
          radius: 10,
          align: "stretch",
        },
        stack({ gap: 10, align: "stretch" }, [
          row({ gap: 10, valign: "stretch" }, [
            flex(1, directionChip("rev-up", "up", "12pt rise + fade", "teal")),
            flex(1, directionChip("rev-down", "down", "12pt drop + fade", "cyan")),
            flex(1, directionChip("rev-left", "left", "12pt slide right", "amber")),
            flex(1, directionChip("rev-right", "right", "12pt slide left", "violet")),
            flex(1, directionChip("rev-none", "none", "Pure opacity fade", "coral")),
          ]),
          row({ gap: 16, valign: "center" }, [
            flex(
              1,
              stack({ gap: 4, align: "stretch" }, [
                text("diagMeta", 'hRule · solid + endArrow: "triangle"'),
                hRule({ id: "rule-solid", weight: 2.0, color: "teal", endArrow: "triangle" }),
              ]),
            ),
            flex(
              1,
              stack({ gap: 4, align: "stretch" }, [
                text("diagMeta", 'hRule · dashed + endArrow: "triangle"'),
                hRule({
                  id: "rule-dashed",
                  weight: 2.0,
                  color: "cyan",
                  style: "dashed",
                  endArrow: "triangle",
                }),
              ]),
            ),
            flex(
              1,
              stack({ gap: 4, align: "stretch" }, [
                text("diagMeta", "hRule · dotted + dual triangle arrows"),
                hRule({
                  id: "rule-dotted",
                  weight: 2.0,
                  color: "amber",
                  style: "dotted",
                  startArrow: "triangle",
                  endArrow: "triangle",
                }),
              ]),
            ),
          ]),
        ]),
      ),
      flex(
        1,
        row({ gap: 16, valign: "stretch" }, [
          flex(
            1.08,
            box(
              {
                padding: [14, 16],
                fill: "card",
                stroke: { weight: 1, color: "border" },
                radius: 10,
                align: "stretch",
                valign: "stretch",
              },
              stack({ gap: 10, align: "stretch" }, [
                text("cardTitle", "revealRows({ targets: [table, list] }) + tableCell highlight"),
                table({
                  id: "s7-table",
                  tableStyle: "darkGrid",
                  columns: [
                    tableColumn(fr(1.1), { align: "start", textStyle: "tableCode" }),
                    tableColumn(fr(1.2), { align: "start" }),
                    tableColumn(fr(1.1), { align: "end" }),
                  ],
                  headers: [tableHeaderRow(["Action", "Supports targets[]", "Primary Motion"])],
                  rows: [
                    tableRow([
                      tableCell("reveal"),
                      tableCell("Yes (+ staggerSec)"),
                      tableCell("Fade + 12pt"),
                    ]),
                    tableRow([
                      tableCell("revealRows"),
                      tableCell("Yes (table + list)"),
                      tableCell("Staggered 8pt"),
                    ]),
                    tableRow([
                      tableCell("draw"),
                      tableCell("Yes (SVG/rule/diag)"),
                      tableCell("Arc-length stroke"),
                    ]),
                  ],
                }),
                list(
                  {
                    id: "s7-list",
                    textStyle: "bodyMuted",
                    marker: squareMarker(4),
                    markerColor: "teal",
                    indent: 12,
                    subIndent: 10,
                    itemGap: 6,
                  },
                  [
                    [
                      strong("Shared stagger slot: "),
                      "list items continue right after table rows.",
                    ],
                    [strong("Cell spotlight: "), "tableCell dimming keeps headers crisp at 1.0."],
                  ],
                ),
              ]),
            ),
          ),
          flex(
            1,
            box(
              {
                id: "s7-emph-card",
                padding: [14, 16],
                fill: "card",
                stroke: { weight: 1, color: "border" },
                radius: 10,
                align: "stretch",
                valign: "stretch",
              },
              stack({ gap: 12, align: "stretch" }, [
                text("cardTitle", "All 3 emphasisBox Styles (Dark Screen Auto-Blend)"),
                box(
                  {
                    id: "s7-emph-box",
                    padding: [9, 12],
                    fill: "well",
                    stroke: { weight: 0.9, color: "borderStrong" },
                    radius: 7,
                    align: "stretch",
                  },
                  row({ gap: 10, valign: "center" }, [
                    text("monoTag", 'style: "box"'),
                    spring(),
                    text("bodyMuted", "Progressive rounded ink border"),
                  ]),
                ),
                box(
                  {
                    padding: [9, 12],
                    fill: "well",
                    stroke: { weight: 0.75, color: "border" },
                    radius: 7,
                    align: "stretch",
                  },
                  text("body", [
                    'style: "underline" sweeps ',
                    span(
                      { id: "s7-emph-underline", color: "cyan", weight: 600 },
                      "sequentially across wrapped multi-line inline spans without seam glitches",
                    ),
                    " inside paragraph text.",
                  ]),
                ),
                box(
                  {
                    padding: [9, 12],
                    fill: "well",
                    stroke: { weight: 0.75, color: "border" },
                    radius: 7,
                    align: "stretch",
                  },
                  text("body", [
                    'style: "wash" uses ',
                    span(
                      { id: "s7-emph-wash", color: "amber", weight: 600 },
                      "single pooled-mask union compositing with automatic Screen blending on dark slides",
                    ),
                    " above any page spotlight.",
                  ]),
                ),
              ]),
            ),
          ),
        ]),
      ),
    ]),
  }),
);

// ── Slide 8: Slide-to-Slide Vector Morph Overview (Paper Light) ───────────────
const morphOverviewPage = page(
  {
    id: "morph-overview",
    theme: "paperLight",
    fill: "canvas",
    bookmark: "08 — Slide-to-Slide Morph (Overview)",
  },
  slideChrome({
    kicker: "08 · SLIDE-TO-SLIDE VECTOR MORPH",
    title: "Automatic 1:1 NodeId Continuity Across Light & Dark Themes",
    slideNum: "08",
    body: row({ gap: 20, valign: "stretch" }, [
      flex(
        1.15,
        stack({ gap: 12, align: "stretch" }, [
          text("slideTitle", "Vector Morph Continuity", { id: "morph-headline" }),
          hRule({ id: "morph-rule", weight: 2.0, color: "teal", endArrow: "triangle" }),
          flex(
            1,
            box(
              {
                id: "morph-card",
                clip: true,
                padding: [16, 18],
                fill: "card",
                stroke: { weight: 1.2, color: "teal" },
                radius: 10,
                align: "stretch",
                valign: "stretch",
              },
              stack({ gap: 10, align: "stretch" }, [
                text("monoTag", "MATCHED ACTOR · box(clip: true) + FILL / STROKE / RADIUS"),
                text("cardTitle", "Overview Surface (Paper Light)"),
                text(
                  "body",
                  'Assign the same page-unique NodeSpec.id on consecutive slides and set transition: "morph". Rust morphs box geometry, rounded clip continuity, whole-SVG emblems, vector text ink, and arrowed rules directly in page-point space.',
                ),
                row({ gap: 10, valign: "stretch" }, [
                  flex(
                    1,
                    stepChip({
                      label: "4 Matched IDs",
                      detail: "box · SVG image · text · hRule",
                    }),
                  ),
                  flex(
                    1,
                    stepChip({
                      label: "Chrome Cross-Fade",
                      detail: "Unmatched headers fade cleanly",
                    }),
                  ),
                ]),
              ]),
            ),
          ),
          stepChip({
            id: "s8-overview-note",
            label: 'transition: { type: "morph", durationSec: 0.7 }',
            detail: "Matches 1:1 NodeSpec.ids; default shorthand duration is 0.6s",
          }),
        ]),
      ),
      flex(
        0.85,
        box(
          {
            padding: [16, 18],
            fill: "tint",
            stroke: { weight: 0.9, color: "border" },
            radius: 10,
            align: "stretch",
            valign: "stretch",
          },
          stack({ gap: 10, align: "stretch" }, [
            text("monoTag", "WHOLE-SVG IMAGE ACTOR"),
            text("cardTitle", "Compact Emblem -> Hero Scale"),
            flex(
              1,
              box(
                { align: "center", valign: "center" },
                box(
                  { width: 118, height: 118 },
                  image("emblem", { id: "morph-emblem", fit: "contain" }),
                ),
              ),
            ),
            text(
              "bodyMuted",
              "Unmatched sidebar frame dissolves while #morph-emblem glides left and scales up into Slide 09.",
            ),
          ]),
        ),
      ),
    ]),
  }),
);

// ── Slide 9: Slide-to-Slide Vector Morph Detail (Obsidian) ────────────────────
const morphDetailPage = page(
  {
    id: "morph-detail",
    theme: "obsidian",
    fill: "canvas",
    bookmark: "09 — Slide-to-Slide Morph (Detail)",
  },
  slideChrome({
    kicker: "09 · SLIDE-TO-SLIDE VECTOR MORPH",
    title: "Expanded Dark-Theme Detail with Attention-Only Post-Landing Focus",
    slideNum: "09",
    body: row({ gap: 20, valign: "stretch" }, [
      flex(
        0.82,
        box(
          {
            padding: [16, 18],
            fill: "card",
            stroke: { weight: 1, color: "border" },
            radius: 10,
            align: "stretch",
            valign: "stretch",
          },
          stack({ gap: 10, align: "stretch" }, [
            text("monoTag", "HERO SVG ACTOR · #morph-emblem"),
            flex(
              1,
              box(
                { align: "center", valign: "center" },
                box(
                  { width: 184, height: 184 },
                  image("emblem", { id: "morph-emblem", fit: "contain" }),
                ),
              ),
            ),
            text(
              "bodyMuted",
              "No beat actions target #morph-emblem, #morph-headline, or #morph-rule: morph matching marks them referenced on both pages.",
            ),
          ]),
        ),
      ),
      flex(
        1.28,
        stack({ gap: 12, align: "stretch" }, [
          text("slideTitle", "Vector Morph Continuity", { id: "morph-headline" }),
          hRule({ id: "morph-rule", weight: 2.2, color: "cyan", endArrow: "triangle" }),
          flex(
            1,
            box(
              {
                id: "morph-card",
                clip: true,
                padding: [18, 22],
                fill: "cardRaised",
                stroke: { weight: 1.6, color: "cyan" },
                radius: 14,
                align: "stretch",
                valign: "stretch",
              },
              stack({ gap: 12, align: "stretch" }, [
                text("monoTag", "EXPANDED DETAIL SURFACE · OBSIDIAN"),
                text("cardTitle", "Attention-Only Post-Landing Highlight & Emphasis Box"),
                text(
                  "body",
                  "Because #morph-card uses attention-only actions (highlight and emphasisBox) on arrival rather than a hiding entrance, it stays visible at scene entry and emits zero MORPH_TARGET_HIDDEN_ON_ENTRY warnings.",
                ),
                row({ gap: 12, valign: "stretch" }, [
                  flex(
                    1,
                    stepChip({
                      dark: true,
                      label: "Theme Ink Flip",
                      detail: "Headline morphs #111827 -> #F1F5F9 directly",
                    }),
                  ),
                  flex(
                    1,
                    stepChip({
                      dark: true,
                      label: "Clipped Card Morph",
                      detail: "Radius 10 -> 14pt, teal -> cyan stroke & fill",
                    }),
                  ),
                ]),
              ]),
            ),
          ),
        ]),
      ),
    ]),
  }),
);

export const motionShowcaseDoc: BuiltDocument = builtDocument({
  spec: document({
    metadata: {
      title: "f10 Motion Showcase — Silent Animation & Choreography Catalog",
      author: "f10",
      subject:
        "Silent showcase of Sankey, diagram, SVG, chart, camera, targets[], and slide-to-slide morph choreography",
    },
    defaultPageSize: { width: PAGE_W, height: PAGE_H },
    themes: {
      obsidian,
      paperLight,
    },
    defaultTheme: "obsidian",
    pages: [
      sankeyPathsPage,
      sankeyVariantsPage,
      diagramStagedPage,
      diagramBusCameraPage,
      svgMatrixPage,
      chartChoreographyPage,
      entrancesAndEmphasisPage,
      morphOverviewPage,
      morphDetailPage,
    ],
  }),
  assets: {
    emblem: assetFile("assets/circuit-emblem.svg"),
  },
});

export default motionShowcaseDoc;
