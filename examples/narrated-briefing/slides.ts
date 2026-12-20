import {
  areaSeries,
  box,
  bridgeDelta,
  bridgeTotal,
  bus,
  chart,
  connectorLabel,
  diagram,
  discMarker,
  document,
  donut,
  edge,
  flex,
  fr,
  growthArrow,
  hRule,
  layer,
  layerItem,
  list,
  page,
  pieSlice,
  port,
  pt,
  ratioBend,
  referenceLine,
  row,
  solidBorder,
  span,
  spring,
  stack,
  stackedArea,
  strong,
  table,
  tableColumn,
  tableHeaderRow,
  tableRow,
  text,
  theme,
  vSpacer,
  varianceBridge,
} from "f10-engine";
import type { BoxStrokeSpec, NodeSpec, PageSpec, ThemeSpec } from "f10-engine";

// ---------------------------------------------------------------------------
// Theme ("vespera" — bundled Latin fonts only: Instrument Sans, Newsreader, JetBrains Mono)
// ---------------------------------------------------------------------------

const vesperaTheme: ThemeSpec = theme({
  colors: {
    canvas: "#F8FAFC",
    surface: "#FFFFFF",
    surfaceMuted: "#F1F5F9",
    surfaceCobalt: "#EFF6FF",
    surfaceTeal: "#F0FDFA",
    ink: "#0F172A",
    body: "#334155",
    muted: "#64748B",
    primary: "#1D4ED8",
    navy: "#1E3A8A",
    teal: "#0F766E",
    amber: "#D97706",
    negative: "#DC2626",
    border: "#E2E8F0",
    borderStrong: "#CBD5E1",
    borderCobalt: "#BFDBFE",
    borderTeal: "#99F6E4",
    captionBg: "#0F172A",
    captionFg: "#F8FAFC",
  },
  fonts: {
    sans: ["Instrument Sans"],
    serif: ["Newsreader"],
    mono: ["JetBrains Mono"],
  },
  textStyles: {
    kicker: {
      fontRole: "mono",
      size: 9.5,
      weight: 600,
      leading: 12,
      letterSpacing: 0.7,
      color: "primary",
      tnum: true,
    },
    tracker: {
      fontRole: "mono",
      size: 8.5,
      weight: 500,
      leading: 12,
      letterSpacing: 0.4,
      color: "muted",
      tnum: true,
    },
    slideTitle: {
      fontRole: "serif",
      size: 25,
      weight: 500,
      leading: 29,
      letterSpacing: -0.35,
      color: "ink",
      strongWeight: 600,
      tnum: true,
    },
    slideSubtitle: {
      fontRole: "sans",
      size: 10.5,
      weight: 400,
      leading: 14,
      color: "muted",
      tnum: true,
    },
    cardEyebrow: {
      fontRole: "mono",
      size: 8.5,
      weight: 600,
      leading: 11,
      letterSpacing: 0.55,
      color: "muted",
      tnum: true,
    },
    cardTitle: {
      fontRole: "sans",
      size: 12.5,
      weight: 600,
      leading: 16,
      color: "ink",
      tnum: true,
    },
    cardMeta: {
      fontRole: "sans",
      size: 9.5,
      weight: 400,
      leading: 13.5,
      color: "muted",
      tnum: true,
    },
    kpiValue: {
      fontRole: "sans",
      size: 32,
      weight: 700,
      leading: 36,
      letterSpacing: -0.6,
      color: "ink",
      tnum: true,
    },
    kpiDelta: {
      fontRole: "sans",
      size: 11,
      weight: 600,
      leading: 15,
      color: "teal",
      tnum: true,
    },
    kpiNote: {
      fontRole: "sans",
      size: 9.5,
      weight: 400,
      leading: 13.5,
      color: "body",
      tnum: true,
    },
    diagramTitle: {
      fontRole: "sans",
      size: 10.5,
      weight: 600,
      leading: 14,
      color: "ink",
      tnum: true,
    },
    diagramSub: {
      fontRole: "mono",
      size: 8.2,
      weight: 500,
      leading: 11,
      color: "muted",
      tnum: true,
    },
    diagramBadge: {
      fontRole: "mono",
      size: 8.5,
      weight: 600,
      leading: 11,
      color: "navy",
      tnum: true,
    },
    tableHeader: {
      fontRole: "mono",
      size: 8.5,
      weight: 600,
      leading: 11,
      letterSpacing: 0.4,
      color: "muted",
      tnum: true,
    },
    tableCell: {
      fontRole: "sans",
      size: 10.5,
      weight: 500,
      leading: 14,
      color: "ink",
      tnum: true,
    },
    tableValue: {
      fontRole: "mono",
      size: 10.5,
      weight: 600,
      leading: 14,
      color: "navy",
      tnum: true,
    },
    tableTotal: {
      fontRole: "sans",
      size: 10.5,
      weight: 700,
      leading: 14,
      color: "teal",
      tnum: true,
    },
    listBody: {
      fontRole: "sans",
      size: 10,
      weight: 400,
      leading: 14.5,
      color: "body",
      strongWeight: 600,
      strongColor: "ink",
      tnum: true,
    },
    guidanceLabel: {
      fontRole: "sans",
      size: 9.5,
      weight: 600,
      leading: 13,
      color: "muted",
      tnum: true,
    },
    guidanceValue: {
      fontRole: "sans",
      size: 18,
      weight: 700,
      leading: 22,
      letterSpacing: -0.3,
      color: "navy",
      tnum: true,
    },
    guidanceNote: {
      fontRole: "sans",
      size: 9.5,
      weight: 400,
      leading: 13,
      color: "body",
      tnum: true,
    },
    bannerTitle: {
      fontRole: "sans",
      size: 11.5,
      weight: 600,
      leading: 15,
      color: "navy",
      strongWeight: 700,
      tnum: true,
    },
    bannerBody: {
      fontRole: "sans",
      size: 10,
      weight: 400,
      leading: 14,
      color: "body",
      strongWeight: 600,
      strongColor: "navy",
      tnum: true,
    },
    caption: {
      fontRole: "sans",
      size: 12,
      weight: 500,
      leading: 16,
      color: "captionFg",
      tnum: true,
    },
  },
  tableStyles: {
    metrics: {
      cellPadding: [8, 10],
      headerPadding: [7, 10],
      valign: "center",
      textStyle: "tableCell",
      headerTextStyle: "tableHeader",
      totalTextStyle: "tableTotal",
      baseFill: "surface",
      headerFill: "surfaceMuted",
      stripeFill: "canvas",
      totalFill: "surfaceTeal",
      topRule: solidBorder(1, "borderStrong"),
      headerBottom: solidBorder(1, "borderStrong"),
      rowRule: solidBorder(0.5, "border"),
      totalTop: solidBorder(1, "teal"),
      bottomRule: solidBorder(1, "borderStrong"),
    },
  },
  chart: {
    fontRole: "sans",
    series: ["#1D4ED8", "#0F766E", "#D97706", "#64748B"],
    actualColor: "#1E3A8A",
    forecastColor: "#3B82F6",
    positiveColor: "#0F766E",
    negativeColor: "#DC2626",
    mutedBarColor: "#94A3B8",
    axisColor: "#94A3B8",
    gridColor: "#E2E8F0",
    labelColor: "#0F172A",
    mutedLabelColor: "#64748B",
    forecastZoneFill: "#F1F5F9",
    legendCardFill: "#FFFFFF",
    legendCardBorder: "#CBD5E1",
    calloutFill: "#F8FAFC",
    referenceLineColor: "#B45309",
    markerHaloColor: "#FFFFFF",
    compactThresholds: { narrowWidth: 260, shortHeight: 165 },
    minPlotSize: { width: 80, height: 50 },
    typography: {
      regular: { tickSize: 9.5, axisLabelSize: 10, valueSize: 9.5, legendSize: 9.5 },
      compact: { tickSize: 8.5, axisLabelSize: 9, valueSize: 8.5, legendSize: 8.5 },
    },
  },
});

// ---------------------------------------------------------------------------
// Shared video-first slide helpers (16:9 canvas with root-layer caption slot)
// ---------------------------------------------------------------------------

function accentLeftStroke(accentColor: string): BoxStrokeSpec {
  return {
    top: { weight: 0.75, color: "border" },
    right: { weight: 0.75, color: "border" },
    bottom: { weight: 0.75, color: "border" },
    left: { weight: 3.5, color: accentColor },
  };
}

function slideShell(id: string, bookmark: string, content: NodeSpec): PageSpec {
  return page(
    {
      id,
      bookmark,
      fill: "canvas",
    },
    layer([
      layerItem(
        { align: "stretch", valign: "stretch" },
        box({ padding: [26, 40, 76, 40], align: "stretch", valign: "stretch" }, content),
      ),
      layerItem(
        { align: "center", valign: "end", inset: { bottom: 12 } },
        box(
          {
            id: "caption-slot",
            width: 848,
            height: 50,
            padding: [8, 20],
            align: "center",
            valign: "center",
            fill: "captionBg",
            radius: 8,
          },
          text("caption", "", { align: "center" }),
        ),
      ),
    ]),
  );
}

function slideHeader(id: string, kickerText: string, titleText: string, subtitleText?: string) {
  return stack({ id, gap: 4, align: "stretch" }, [
    row({ valign: "center" }, [
      text("kicker", kickerText),
      spring(),
      text("tracker", "VESPERA CLOUD · Q4 FY26 BRIEFING"),
    ]),
    text("slideTitle", titleText),
    subtitleText !== undefined ? text("slideSubtitle", subtitleText) : undefined,
  ]);
}

function kpiCard(opts: {
  readonly id: string;
  readonly eyebrow: string;
  readonly value: string;
  readonly delta: string;
  readonly note: string;
  readonly accentColor: string;
  readonly valueColor: string;
}): NodeSpec {
  return box(
    {
      id: opts.id,
      padding: [18, 20],
      fill: "surface",
      stroke: accentLeftStroke(opts.accentColor),
      align: "stretch",
      valign: "center",
    },
    stack({ gap: 6, align: "stretch" }, [
      text("cardEyebrow", opts.eyebrow),
      text("kpiValue", opts.value, { color: opts.valueColor }),
      text("kpiDelta", opts.delta, { color: opts.accentColor }),
      text("kpiNote", opts.note),
    ]),
  );
}

function diagramNodeCard(opts: {
  readonly anchor: string;
  readonly title: string;
  readonly subtitle: string;
  readonly fill: string;
  readonly borderColor: string;
}): NodeSpec {
  return box(
    {
      anchor: opts.anchor,
      padding: [9, 14],
      fill: opts.fill,
      stroke: { weight: 1, color: opts.borderColor },
      radius: 6,
      align: "center",
      valign: "center",
    },
    stack({ gap: 2, align: "center" }, [
      text("diagramTitle", opts.title, { align: "center" }),
      text("diagramSub", opts.subtitle, { align: "center" }),
    ]),
  );
}

function connectorPill(labelText: string, fill: string, borderColor: string): NodeSpec {
  return box(
    {
      padding: [3, 9],
      fill,
      stroke: { weight: 0.75, color: borderColor },
      radius: 999,
      align: "center",
      valign: "center",
    },
    text("diagramBadge", labelText, { align: "center" }),
  );
}

// ---------------------------------------------------------------------------
// Scene 1: Revenue Mix (`revenue-mix`)
// ---------------------------------------------------------------------------

const revenueMixPage = slideShell(
  "revenue-mix",
  "01 · Revenue Scale & Mix",
  stack({ gap: 12, align: "stretch" }, [
    slideHeader(
      "rev-headline",
      "01 / REVENUE SCALE",
      "ARR Reaches $420M as AI Inference Doubles YoY",
    ),
    hRule({ id: "rev-rule", weight: 1.5, color: "primary" }),
    flex(
      1,
      row({ gap: 20, valign: "stretch" }, [
        flex(
          1,
          box(
            {
              padding: [16, 18],
              fill: "surface",
              stroke: { weight: 0.75, color: "border" },
              radius: 8,
              align: "stretch",
              valign: "stretch",
            },
            stack({ gap: 8, align: "stretch" }, [
              row({ valign: "center" }, [
                text("cardTitle", "Annual Recurring Revenue by Product Line"),
                spring(),
                text("cardMeta", "USD millions · FY23–FY26"),
              ]),
              flex(
                1,
                box(
                  { align: "stretch", valign: "stretch" },
                  chart(
                    stackedArea({
                      categories: ["FY23", "FY24", "FY25", "FY26"],
                      series: [
                        areaSeries("Core Compute", [126, 142, 154, 174], { color: "#1E3A8A" }),
                        areaSeries("Managed Storage", [44, 52, 62, 78], { color: "#475569" }),
                        areaSeries("AI Inference", [20, 46, 84, 168], { color: "#0F766E" }),
                      ],
                      valueFmt: "${:,.0f}M",
                      yLim: [0, 480],
                      endLabels: "nameAndValue",
                      legendLoc: "top",
                      marks: [referenceLine(400, { label: "$400M FY26 Target" })],
                    }),
                    { id: "arr-area" },
                  ),
                ),
              ),
            ]),
          ),
        ),
        box(
          { width: 256, align: "stretch", valign: "stretch" },
          stack({ gap: 16, align: "stretch" }, [
            flex(
              1,
              kpiCard({
                id: "kpi-arr",
                eyebrow: "TOTAL FY26 ARR",
                value: "$420M",
                delta: "+40% YoY · $20M above target",
                note: "Broad-based growth across all three cloud product lines.",
                accentColor: "primary",
                valueColor: "navy",
              }),
            ),
            flex(
              1,
              kpiCard({
                id: "kpi-inference",
                eyebrow: "AI INFERENCE ARR",
                value: "$168M",
                delta: "+100% YoY · 40% of total ARR",
                note: "Doubled from $84M in FY25 on dedicated cluster demand.",
                accentColor: "teal",
                valueColor: "teal",
              }),
            ),
          ]),
        ),
      ]),
    ),
  ]),
);

// ---------------------------------------------------------------------------
// Scene 2: Profitability Bridge (`ebitda-bridge`)
// ---------------------------------------------------------------------------

const ebitdaBridgePage = slideShell(
  "ebitda-bridge",
  "02 · Adjusted EBITDA Bridge",
  stack({ gap: 14, align: "stretch" }, [
    slideHeader(
      "ebitda-headline",
      "02 / PROFITABILITY",
      "Adjusted EBITDA Expands +65% YoY to $112M",
      "Operating leverage and GPU fleet efficiency lift EBITDA margin +400 bps to 26.7%",
    ),
    flex(
      1,
      box(
        {
          padding: [16, 20],
          fill: "surface",
          stroke: { weight: 0.75, color: "border" },
          radius: 8,
          align: "stretch",
          valign: "stretch",
        },
        stack({ gap: 8, align: "stretch" }, [
          row({ valign: "center" }, [
            text("cardTitle", "FY25 to FY26 Adjusted EBITDA Bridge"),
            spring(),
            text("cardMeta", "USD millions · Excludes stock-based compensation"),
          ]),
          flex(
            1,
            box(
              { align: "stretch", valign: "stretch" },
              chart(
                varianceBridge({
                  steps: [
                    bridgeTotal("FY25 EBITDA", 68),
                    bridgeDelta("ARR Scale", 54),
                    bridgeDelta("GPU Efficiency", 22),
                    bridgeDelta("R&D Expansion", -18),
                    bridgeDelta("GTM Hiring", -14),
                    bridgeTotal("FY26 EBITDA", 112),
                  ],
                  valueFmt: "${:,.0f}M",
                  showValues: true,
                  marks: [
                    growthArrow({
                      startIndex: 0,
                      startValue: 68,
                      endIndex: 5,
                      endValue: 112,
                      label: "+65% YoY",
                    }),
                  ],
                }),
                { id: "ebitda-bridge-chart" },
              ),
            ),
          ),
        ]),
      ),
    ),
  ]),
);

// ---------------------------------------------------------------------------
// Scene 3: Platform Architecture & Unit Economics (`platform-architecture`)
// ---------------------------------------------------------------------------

const platformArchitecturePage = slideShell(
  "platform-architecture",
  "03 · Platform & Unit Economics",
  stack({ gap: 14, align: "stretch" }, [
    slideHeader(
      "arch-headline",
      "03 / PLATFORM & UNIT ECONOMICS",
      "Regional GPU Fabric Sustains 99.99% SLA and 126% NRR",
    ),
    flex(
      1,
      row({ gap: 20, valign: "stretch" }, [
        box(
          {
            id: "panel-diagram",
            width: 472,
            padding: [16, 18],
            fill: "surface",
            stroke: { weight: 0.75, color: "border" },
            radius: 8,
            align: "stretch",
            valign: "stretch",
          },
          stack({ gap: 8, align: "stretch" }, [
            row({ valign: "center" }, [
              text("cardTitle", "Vespera Inference Fabric"),
              spring(),
              text("cardMeta", "Active-active topology"),
            ]),
            flex(
              1,
              diagram(
                {
                  id: "fabric-diagram",
                  connectors: [
                    edge({
                      from: port("ingress", "bottom"),
                      to: port("scheduler", "top"),
                      stroke: { weight: 1.5, color: "primary" },
                      endArrow: "triangle",
                      labels: connectorLabel(
                        { at: 0.48 },
                        connectorPill("14 ms p99", "surfaceCobalt", "borderCobalt"),
                      ),
                    }),
                    bus({
                      from: port("scheduler", "bottom"),
                      branches: [port("pod-us", "top"), port("pod-eu", "top")],
                      bend: ratioBend(0.32),
                      stroke: { weight: 1.5, color: "teal" },
                      endArrow: "triangle",
                      labels: connectorLabel(
                        { at: 1, offset: { y: 17 } },
                        connectorPill("Zero-copy RDMA", "surfaceTeal", "borderTeal"),
                      ),
                    }),
                  ],
                },
                box(
                  { padding: [8, 12], align: "stretch", valign: "center" },
                  stack({ gap: 0, align: "stretch" }, [
                    box(
                      { padding: [0, 68], align: "stretch" },
                      diagramNodeCard({
                        anchor: "ingress",
                        title: "Global Anycast Ingress",
                        subtitle: "TLS 1.3 · Token Routing",
                        fill: "surfaceCobalt",
                        borderColor: "borderCobalt",
                      }),
                    ),
                    vSpacer(68),
                    box(
                      { padding: [0, 52], align: "stretch" },
                      diagramNodeCard({
                        anchor: "scheduler",
                        title: "KV-Cache Aware Scheduler",
                        subtitle: "Batch Packing · SLA Guard",
                        fill: "surfaceMuted",
                        borderColor: "borderStrong",
                      }),
                    ),
                    vSpacer(76),
                    row({ gap: 24, valign: "stretch" }, [
                      flex(
                        1,
                        diagramNodeCard({
                          anchor: "pod-us",
                          title: "US-East GPU Pod",
                          subtitle: "2,048 H200 · 85% Util",
                          fill: "surfaceTeal",
                          borderColor: "borderTeal",
                        }),
                      ),
                      flex(
                        1,
                        diagramNodeCard({
                          anchor: "pod-eu",
                          title: "EU-Central GPU Pod",
                          subtitle: "1,536 H200 · Sovereign",
                          fill: "surfaceTeal",
                          borderColor: "borderTeal",
                        }),
                      ),
                    ]),
                  ]),
                ),
              ),
            ),
          ]),
        ),
        flex(
          1,
          stack({ gap: 14, align: "stretch" }, [
            box(
              {
                id: "metrics-card",
                padding: [14, 16],
                fill: "surface",
                stroke: { weight: 0.75, color: "border" },
                radius: 8,
                align: "stretch",
              },
              stack({ gap: 10, align: "stretch" }, [
                row({ valign: "center" }, [
                  text("cardTitle", "Unit Economics & Reliability"),
                  spring(),
                  text("cardMeta", "Q4 FY26"),
                ]),
                table({
                  id: "unit-table",
                  tableStyle: "metrics",
                  columns: [
                    tableColumn(fr(1)),
                    tableColumn(pt(100), { align: "end", textStyle: "tableValue" }),
                  ],
                  headers: [tableHeaderRow(["Unit Metric", "FY26"])],
                  rows: [
                    tableRow(["GPU Utilization", "84%"]),
                    tableRow(["Gross Margin", "76.4%"]),
                    tableRow(["Net Retention (NRR)", "126%"]),
                    tableRow(["P99 Inference SLA", "99.99%"], { kind: "total" }),
                  ],
                }),
              ]),
            ),
            flex(
              1,
              box(
                {
                  padding: [14, 16],
                  fill: "surface",
                  stroke: { weight: 0.75, color: "border" },
                  radius: 8,
                  align: "stretch",
                  valign: "center",
                },
                stack({ gap: 8, align: "stretch" }, [
                  text("cardEyebrow", "OPERATIONAL GUARANTEES"),
                  list(
                    {
                      id: "sla-list",
                      textStyle: "listBody",
                      marker: discMarker(4),
                      markerColor: "primary",
                      indent: 14,
                      subIndent: 14,
                      itemGap: 8,
                    },
                    [
                      [
                        strong("Active-active failover"),
                        " reroutes regional inference traffic within 50 ms without dropping sessions.",
                      ],
                      [
                        strong("Isolated RDMA links"),
                        " protect dedicated enterprise clusters from multi-tenant tail latency.",
                      ],
                    ],
                  ),
                ]),
              ),
            ),
          ]),
        ),
      ]),
    ),
  ]),
);

// ---------------------------------------------------------------------------
// Scene 4: Capital Allocation & FY27 Outlook (`capital-outlook`)
// ---------------------------------------------------------------------------

function guidanceItem(labelText: string, valueText: string, noteText: string): NodeSpec {
  return box(
    {
      padding: [10, 14],
      fill: "canvas",
      stroke: { weight: 0.75, color: "border" },
      radius: 6,
      align: "stretch",
    },
    stack({ gap: 2, align: "stretch" }, [
      text("guidanceLabel", labelText),
      text("guidanceValue", valueText),
      text("guidanceNote", noteText),
    ]),
  );
}

const capitalOutlookPage = slideShell(
  "capital-outlook",
  "04 · Capital Allocation & FY27 Outlook",
  stack({ gap: 14, align: "stretch" }, [
    slideHeader(
      "outlook-headline",
      "04 / FY27 OUTLOOK",
      "Self-Funded $180M CapEx Plan Powers FY27 Expansion",
    ),
    flex(
      1,
      row({ gap: 20, valign: "stretch" }, [
        box(
          {
            id: "donut-card",
            width: 486,
            padding: [14, 18],
            fill: "surface",
            stroke: { weight: 0.75, color: "border" },
            radius: 8,
            align: "stretch",
            valign: "stretch",
          },
          stack({ gap: 6, align: "stretch" }, [
            row({ valign: "center" }, [
              text("cardTitle", "FY27 Capital Allocation"),
              spring(),
              text("cardMeta", "USD millions · Share of total"),
            ]),
            flex(
              1,
              box(
                { align: "stretch", valign: "stretch" },
                chart(
                  donut({
                    slices: [
                      pieSlice("AI Clusters", 86),
                      pieSlice("Regional Fabrics", 45),
                      pieSlice("R&D Kernels", 31),
                      pieSlice("Security & Ops", 18),
                    ],
                    centerValue: "$180M",
                    centerLabel: "FY27 CapEx",
                    sliceLabels: "percent",
                    labelPlacement: "outside",
                    legendLoc: "bottom",
                  }),
                  { id: "capex-donut" },
                ),
              ),
            ),
          ]),
        ),
        flex(
          1,
          box(
            {
              id: "outlook-guidance",
              padding: [14, 18],
              fill: "surface",
              stroke: { weight: 0.75, color: "border" },
              radius: 8,
              align: "stretch",
              valign: "stretch",
            },
            stack({ gap: 10, align: "stretch" }, [
              text("cardTitle", "FY27 Financial Guidance"),
              flex(
                1,
                stack({ gap: 9, align: "stretch", justify: "space-between" }, [
                  guidanceItem("FY27 ARR TARGET", "$560M – $580M", "+33% to +38% YoY growth"),
                  guidanceItem("ADJUSTED EBITDA MARGIN", "28% – 30%", "+130 to +330 bps expansion"),
                  guidanceItem("FCF CONVERSION", "> 75%", "Fully funds $180M CapEx plan"),
                ]),
              ),
            ]),
          ),
        ),
      ]),
    ),
    box(
      {
        height: 54,
        padding: [10, 20],
        fill: "surfaceCobalt",
        stroke: { weight: 0.75, color: "borderCobalt" },
        radius: 8,
        align: "stretch",
        valign: "center",
      },
      row({ gap: 12, valign: "center" }, [
        text("bannerTitle", span({ color: "primary" }, "FY27 SUMMARY")),
        spring(),
        text("bannerBody", [
          "Self-funded ",
          strong("$180M"),
          " CapEx  ·  ",
          strong("$570M"),
          " midpoint ARR  ·  ",
          strong("29%"),
          " EBITDA margin  ·  ",
          strong(">75%"),
          " FCF conversion",
        ]),
      ]),
    ),
  ]),
);

// ---------------------------------------------------------------------------
// Document export
// ---------------------------------------------------------------------------

export default document({
  metadata: {
    title: "Vespera Cloud — Q4 FY26 Executive Briefing",
    author: "Vespera Cloud Investor Relations",
    subject: "Video-first narrated executive briefing showcase",
    keywords: ["f10", "video", "narrated-briefing", "vespera-cloud"],
  },
  defaultTheme: "vespera",
  defaultPageSize: { width: 960, height: 540 },
  themes: { vespera: vesperaTheme },
  pages: [revenueMixPage, ebitdaBridgePage, platformArchitecturePage, capitalOutlookPage],
});
