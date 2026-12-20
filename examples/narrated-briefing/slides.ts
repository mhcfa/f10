import {
  box,
  chart,
  connectorLabel,
  diagram,
  document,
  doubleBorder,
  edge,
  flex,
  fr,
  growthArrow,
  hRule,
  page,
  pageNumber,
  pageSize,
  port,
  row,
  solidBorder,
  spacer,
  stack,
  strong,
  table,
  tableCell,
  tableColumn,
  tableHeaderRow,
  tableRow,
  text,
  theme,
  timelineBars,
  totalPages,
} from "f10-engine";
import type { DocumentSpec, NodeSpec } from "f10-engine";

// ── Single source of truth for fictional Helios Cloud Systems figures ─────────
const COMPANY = "Helios Cloud Systems";
const DOC_TITLE = "Helios Cloud Systems — FY26E Operating & Platform Briefing";

const ANNUAL_YEARS = ["FY22", "FY23", "FY24", "FY25", "FY26E"] as const;
const ANNUAL_ARR_M = [138, 194, 256, 328, 420] as const;

interface SegmentRow {
  readonly name: string;
  readonly arr: string;
  readonly yoy: string;
  readonly nrr: string;
  readonly grossMargin: string;
  readonly isTotal?: boolean;
}

const SEGMENT_ROWS: readonly SegmentRow[] = [
  {
    name: "Core Compute",
    arr: "$185M",
    yoy: "+22%",
    nrr: "118%",
    grossMargin: "74.5%",
  },
  {
    name: "AI Data Plane",
    arr: "$132M",
    yoy: "+44%",
    nrr: "136%",
    grossMargin: "81.2%",
  },
  {
    name: "Edge Security",
    arr: "$103M",
    yoy: "+21%",
    nrr: "121%",
    grossMargin: "78.0%",
  },
  {
    name: "Total Platform",
    arr: "$420M",
    yoy: "+28%",
    nrr: "124%",
    grossMargin: "77.5%",
    isTotal: true,
  },
];

// ── Theme (bundled Latin variable fonts only: Instrument Sans, Newsreader, JetBrains Mono) ──
const briefingTheme = theme({
  colors: {
    canvas: "#F8FAFC",
    surface: "#FFFFFF",
    surfaceAlt: "#F1F5F9",
    tealTint: "#CCFBF1",
    tealSoft: "#F0FDFA",
    ink: "#0F172A",
    body: "#334155",
    muted: "#64748B",
    border: "#CBD5E1",
    borderLight: "#E2E8F0",
    navy: "#1E3A5F",
    teal: "#0F766E",
    tealBright: "#14B8A6",
    amber: "#B45309",
    negative: "#DC2626",
  },
  fonts: {
    sans: ["Instrument Sans", "JetBrains Mono"],
    serif: ["Newsreader", "Instrument Sans"],
    mono: ["JetBrains Mono"],
  },
  textStyles: {
    eyebrow: {
      fontRole: "mono",
      size: 9,
      weight: 600,
      leading: 12,
      color: "teal",
      letterSpacing: 0.9,
      tnum: true,
    },
    heroTitle: {
      fontRole: "serif",
      size: 32,
      weight: 600,
      leading: 37,
      color: "ink",
      letterSpacing: -0.4,
      tnum: true,
    },
    slideTitle: {
      fontRole: "serif",
      size: 23,
      weight: 600,
      leading: 27,
      color: "ink",
      letterSpacing: -0.25,
      tnum: true,
    },
    lead: {
      fontRole: "sans",
      size: 12.5,
      weight: 400,
      leading: 18,
      color: "body",
      tnum: true,
      strongWeight: 600,
    },
    cardLabel: {
      fontRole: "mono",
      size: 8.5,
      weight: 600,
      leading: 11,
      color: "muted",
      letterSpacing: 0.7,
      tnum: true,
    },
    kpiValue: {
      fontRole: "sans",
      size: 30,
      weight: 700,
      leading: 34,
      color: "navy",
      tnum: true,
    },
    kpiDelta: {
      fontRole: "mono",
      size: 10,
      weight: 600,
      leading: 13.5,
      color: "teal",
      tnum: true,
    },
    sectionHead: {
      fontRole: "sans",
      size: 11.5,
      weight: 700,
      leading: 15,
      color: "ink",
      tnum: true,
    },
    body: {
      fontRole: "sans",
      size: 10.5,
      weight: 400,
      leading: 15,
      color: "body",
      tnum: true,
      strongWeight: 600,
    },
    caption: {
      fontRole: "sans",
      size: 9,
      weight: 400,
      leading: 12.5,
      color: "muted",
      tnum: true,
    },
    videoCaption: {
      fontRole: "sans",
      size: 13.5,
      weight: 500,
      leading: 18,
      color: "canvas",
      tnum: true,
    },
    stageTag: {
      fontRole: "mono",
      size: 8.5,
      weight: 700,
      leading: 11,
      color: "teal",
      letterSpacing: 0.6,
      tnum: true,
    },
    stageTitle: {
      fontRole: "sans",
      size: 12,
      weight: 700,
      leading: 15.5,
      color: "ink",
      tnum: true,
    },
    stageBody: {
      fontRole: "sans",
      size: 9.5,
      weight: 400,
      leading: 13.5,
      color: "body",
      tnum: true,
    },
    connLabel: {
      fontRole: "mono",
      size: 8,
      weight: 600,
      leading: 10.5,
      color: "navy",
      tnum: true,
    },
    tblHeader: {
      fontRole: "sans",
      size: 10,
      weight: 700,
      leading: 13,
      color: "navy",
      tnum: true,
    },
    tblBody: {
      fontRole: "sans",
      size: 10.5,
      weight: 400,
      leading: 14,
      color: "ink",
      tnum: true,
      strongWeight: 600,
    },
    tblTotal: {
      fontRole: "sans",
      size: 10.5,
      weight: 700,
      leading: 14,
      color: "navy",
      tnum: true,
    },
  },
  tableStyles: {
    metrics: {
      cellPadding: [11, 12],
      headerPadding: [10, 12],
      textStyle: "tblBody",
      headerTextStyle: "tblHeader",
      totalTextStyle: "tblTotal",
      valign: "center",
      headerFill: "surfaceAlt",
      stripeFill: "canvas",
      totalFill: "tealSoft",
      topRule: solidBorder(1.5, "navy"),
      headerBottom: solidBorder(1.0, "navy"),
      rowRule: solidBorder(0.5, "borderLight"),
      totalTop: solidBorder(1.0, "teal"),
      bottomRule: doubleBorder(0.75, 1.5, "navy"),
    },
  },
  chart: {
    fontRole: "sans",
    series: ["navy", "teal", "amber"],
    actualColor: "navy",
    forecastColor: "teal",
    positiveColor: "teal",
    negativeColor: "negative",
    mutedBarColor: "border",
    axisColor: "muted",
    gridColor: "borderLight",
    labelColor: "ink",
    mutedLabelColor: "muted",
    forecastZoneFill: "tealSoft",
    legendCardFill: "surface",
    legendCardBorder: "border",
    calloutFill: "surfaceAlt",
    referenceLineColor: "amber",
    markerHaloColor: "surface",
    compactThresholds: { narrowWidth: 260, shortHeight: 165 },
    minPlotSize: { width: 120, height: 80 },
    typography: {
      regular: { tickSize: 9.5, axisLabelSize: 10, valueSize: 10, legendSize: 9.5 },
      compact: { tickSize: 8, axisLabelSize: 8.5, valueSize: 8.5, legendSize: 8 },
    },
  },
});

// ── Author-owned full-bleed bottom caption slot (16:9 slide + 54pt bar) ──────
function withCaptionSlot(content: NodeSpec): NodeSpec {
  return stack({ gap: 0, align: "stretch" }, [
    flex(1, content),
    box(
      {
        id: "caption-slot",
        height: 54,
        fill: "ink",
        stroke: { top: { weight: 1, color: "navy" } },
        padding: [8, 48],
        align: "stretch",
        valign: "center",
        clip: true,
      },
      text("videoCaption", "", { align: "center" }),
    ),
  ]);
}

// ── Shared 16:9 slide chrome helper ─────────────────────────────────────────
function slideFrame(
  sectionTag: string,
  title: string,
  subtitle: string,
  body: NodeSpec,
  sourceNote: string,
): NodeSpec {
  return withCaptionSlot(
    box(
      { padding: [20, 36, 14, 36], align: "stretch", valign: "stretch" },
      stack({ gap: 10, align: "stretch" }, [
        stack({ gap: 5, align: "stretch" }, [
          row({ justify: "space-between", valign: "center" }, [
            text("eyebrow", sectionTag),
            text("cardLabel", `${COMPANY.toUpperCase()}  |  FY26E OPERATING BRIEFING`, {
              align: "end",
            }),
          ]),
          text("slideTitle", title),
          text("body", subtitle, { color: "muted" }),
        ]),
        hRule({ weight: 0.75, color: "border" }),
        flex(1, body),
        row({ justify: "space-between", valign: "center" }, [
          text("caption", sourceNote),
          text("cardLabel", ["SLIDE ", pageNumber(), " / ", totalPages()], { align: "end" }),
        ]),
      ]),
    ),
  );
}

function kpiCard(opts: {
  readonly id: string;
  readonly tag: string;
  readonly value: string;
  readonly delta: string;
  readonly detail: string;
}): NodeSpec {
  return box(
    {
      id: opts.id,
      fill: "surface",
      stroke: {
        top: { weight: 3, color: "teal" },
        right: { weight: 0.75, color: "border" },
        bottom: { weight: 0.75, color: "border" },
        left: { weight: 0.75, color: "border" },
      },
      padding: [18, 20],
      align: "stretch",
    },
    stack({ gap: 8, align: "stretch" }, [
      text("cardLabel", opts.tag),
      text("kpiValue", opts.value),
      text("kpiDelta", opts.delta),
      hRule({ weight: 0.5, color: "borderLight" }),
      text("body", opts.detail),
    ]),
  );
}

function stageCard(opts: {
  readonly id: string;
  readonly anchor: string;
  readonly step: string;
  readonly title: string;
  readonly detail: string;
  readonly accent?: boolean;
}): NodeSpec {
  const isAccent = opts.accent === true;
  return box(
    {
      id: opts.id,
      anchor: opts.anchor,
      width: 170,
      height: 156,
      fill: isAccent ? "tealSoft" : "surface",
      stroke: {
        weight: isAccent ? 1.5 : 1,
        color: isAccent ? "teal" : "border",
      },
      radius: 8,
      padding: [16, 15],
      align: "stretch",
    },
    stack({ gap: 8, align: "stretch" }, [
      text("stageTag", opts.step),
      text("stageTitle", opts.title),
      hRule({ weight: 0.6, color: isAccent ? "tealBright" : "borderLight" }),
      text("stageBody", opts.detail),
    ]),
  );
}

// ── Scene 1: Hero & KPI Overview ────────────────────────────────────────────
const heroOverviewPage = page(
  {
    id: "hero-overview",
    bookmark: "Executive Overview",
    fill: "canvas",
  },
  withCaptionSlot(
    box(
      { padding: [24, 42, 16, 42], align: "stretch", valign: "stretch" },
      stack({ gap: 14, align: "stretch" }, [
        row({ justify: "space-between", valign: "center" }, [
          text("eyebrow", "01  ·  EXECUTIVE OPERATING BRIEFING"),
          text("cardLabel", "Q4 BOARD REVIEW  |  FICTIONAL DATA", { align: "end" }),
        ]),
        stack({ gap: 8, align: "stretch" }, [
          text("heroTitle", "Helios Cloud Scales to $420M ARR\nWith Expanding Operating Leverage"),
          hRule({ id: "hero-accent-rule", weight: 2.5, color: "teal" }),
          text(
            "lead",
            "AI Data Plane adoption lifts FY26E ARR 28% YoY while sustaining 124% net revenue retention and 26.4% operating margin.",
            { id: "hero-takeaway" },
          ),
        ]),
        spacer({ height: 4 }),
        row({ gap: 18, valign: "stretch" }, [
          flex(
            1,
            kpiCard({
              id: "kpi-arr",
              tag: "FY26E ARR",
              value: "$420M",
              delta: "+28% YoY  |  32% 4-yr CAGR",
              detail: "Multi-year enterprise commitments represent 78% of annual bookings.",
            }),
          ),
          flex(
            1,
            kpiCard({
              id: "kpi-nrr",
              tag: "NET REVENUE RETENTION",
              value: "124%",
              delta: "+300 bps YoY",
              detail: "Usage expansion across existing accounts drives two-thirds of net new ARR.",
            }),
          ),
          flex(
            1,
            kpiCard({
              id: "kpi-margin",
              tag: "OPERATING MARGIN",
              value: "26.4%",
              delta: "+420 bps YoY",
              detail: "High-margin software mix offsets GPU cluster capacity investments.",
            }),
          ),
        ]),
        flex(1, spacer({ height: 0 })),
        row({ justify: "space-between", valign: "center" }, [
          text(
            "caption",
            "Source: Helios Cloud Systems operating model (illustrative showcase data).",
          ),
          text("cardLabel", ["SLIDE ", pageNumber(), " / ", totalPages()], { align: "end" }),
        ]),
      ]),
    ),
  ),
);

// ── Scene 2: Revenue Trajectory ─────────────────────────────────────────────
const revenueTrajectoryPage = page(
  {
    id: "revenue-trajectory",
    bookmark: "Revenue Trajectory",
    fill: "canvas",
  },
  slideFrame(
    "02  ·  GROWTH TRAJECTORY",
    "ARR Compounds at 32% CAGR Through FY26E",
    "Consistent annual dollar additions accelerate into the FY26E enterprise expansion cycle.",
    row({ gap: 22, valign: "stretch" }, [
      flex(
        1.75,
        box(
          {
            fill: "surface",
            stroke: { weight: 0.75, color: "border" },
            radius: 6,
            padding: [16, 18],
            align: "stretch",
            valign: "stretch",
          },
          stack({ gap: 8, align: "stretch" }, [
            row({ justify: "space-between", valign: "center" }, [
              text("sectionHead", "Annual Recurring Revenue ($M)"),
              text("cardLabel", "FY22–FY25 ACTUAL  |  FY26E FORECAST", { align: "end" }),
            ]),
            flex(
              1,
              box(
                { align: "stretch", valign: "stretch" },
                chart(
                  timelineBars({
                    categories: [...ANNUAL_YEARS],
                    values: [...ANNUAL_ARR_M],
                    forecastStart: 4,
                    valueFmt: "${:,.0f}M",
                    showValues: true,
                    yLim: [0, 500],
                    marks: [
                      growthArrow({
                        startIndex: 0,
                        endIndex: 4,
                        startValue: ANNUAL_ARR_M[0],
                        endValue: ANNUAL_ARR_M[4],
                        label: "32% CAGR",
                      }),
                    ],
                  }),
                  { id: "rev-chart" },
                ),
              ),
            ),
          ]),
        ),
      ),
      flex(
        1,
        box(
          {
            id: "rev-callout",
            fill: "surface",
            stroke: {
              top: { weight: 3, color: "navy" },
              right: { weight: 0.75, color: "border" },
              bottom: { weight: 0.75, color: "border" },
              left: { weight: 0.75, color: "border" },
            },
            padding: [18, 20],
            align: "stretch",
          },
          stack({ gap: 12, align: "stretch" }, [
            text("eyebrow", "FY26E INFLECTION"),
            text("sectionHead", "$92M Net New ARR Added in FY26E"),
            text("body", [
              "Annual recurring revenue rises from ",
              strong("$328M"),
              " in FY25 to ",
              strong("$420M"),
              " in FY26E, up ",
              strong("+28% YoY"),
              ".",
            ]),
            hRule({ weight: 0.5, color: "borderLight" }),
            stack({ gap: 4, align: "stretch" }, [
              text("cardLabel", "ENTERPRISE MIX"),
              text(
                "body",
                "Accounts above $1M ARR reach 64% of total revenue with 3.1-year average contract duration.",
              ),
            ]),
            hRule({ weight: 0.5, color: "borderLight" }),
            stack({ gap: 4, align: "stretch" }, [
              text("cardLabel", "VISIBILITY"),
              text(
                "body",
                "Remaining performance obligations cover 1.4x forward FY26E subscription revenue.",
              ),
            ]),
          ]),
        ),
      ),
    ]),
    "Source: Helios Cloud Systems FY22–FY25 actuals and FY26E operating plan.",
  ),
);

// ── Scene 3: Segment Unit Economics ─────────────────────────────────────────
const unitEconomicsPage = page(
  {
    id: "unit-economics",
    bookmark: "Segment Unit Economics",
    fill: "canvas",
  },
  slideFrame(
    "03  ·  SEGMENT UNIT ECONOMICS",
    "AI Data Plane Leads Growth and Gross Margin",
    "High-retention software workloads shift the consolidated gross margin profile toward 78%.",
    stack({ gap: 18, align: "stretch" }, [
      box(
        {
          fill: "surface",
          stroke: { weight: 0.75, color: "border" },
          radius: 6,
          padding: [14, 18],
          align: "stretch",
        },
        table({
          id: "segment-table",
          tableStyle: "metrics",
          columns: [
            tableColumn(fr(2.2), { align: "start" }),
            tableColumn(fr(1), { align: "end" }),
            tableColumn(fr(0.9), { align: "end" }),
            tableColumn(fr(0.9), { align: "end" }),
            tableColumn(fr(1.1), { align: "end" }),
          ],
          headers: [
            tableHeaderRow([
              tableCell("Segment"),
              tableCell("FY26E ARR"),
              tableCell("YoY"),
              tableCell("NRR"),
              tableCell("Gross Margin"),
            ]),
          ],
          rows: SEGMENT_ROWS.map((seg) =>
            tableRow(
              [
                tableCell(seg.name),
                tableCell(seg.arr),
                tableCell(seg.yoy),
                tableCell(seg.nrr),
                tableCell(seg.grossMargin),
              ],
              seg.isTotal === true ? { kind: "total" } : undefined,
            ),
          ),
        }),
      ),
      box(
        {
          id: "table-takeaway",
          fill: "tealSoft",
          stroke: {
            left: { weight: 3.5, color: "teal" },
            top: { weight: 0.75, color: "tealTint" },
            right: { weight: 0.75, color: "tealTint" },
            bottom: { weight: 0.75, color: "tealTint" },
          },
          padding: [14, 18],
          align: "stretch",
        },
        row({ gap: 20, valign: "center" }, [
          box({ width: 150 }, text("eyebrow", "MIX TAKEAWAY")),
          flex(
            1,
            text("body", [
              strong("AI Data Plane"),
              " delivers ",
              strong("81.2% gross margin"),
              " and ",
              strong("136% NRR"),
              ", lifting total platform gross margin to ",
              strong("77.5%"),
              " while Core Compute and Edge Security provide steady cash flow.",
            ]),
          ),
        ]),
      ),
    ]),
    "Source: Helios Cloud Systems FY26E segment P&L and cohort retention schedule.",
  ),
);

// ── Scene 4: Platform Execution Flow ────────────────────────────────────────
const platformFlowPage = page(
  {
    id: "platform-flow",
    bookmark: "Platform Architecture",
    fill: "canvas",
  },
  slideFrame(
    "04  ·  PLATFORM ARCHITECTURE",
    "Deterministic Policy Compilation Powers Margin Scale",
    "A single four-stage execution pipeline enforces cost bounds from ingest through metered billing.",
    box(
      {
        fill: "surface",
        stroke: { weight: 0.75, color: "border" },
        radius: 6,
        align: "stretch",
        valign: "center",
      },
      diagram(
        {
          id: "arch-diagram",
          connectors: [
            edge({
              from: port("ingest", "right"),
              to: port("compiler", "left"),
              stroke: { weight: 1.5, color: "navy" },
              endArrow: "triangle",
              labels: connectorLabel(
                { offset: { y: -16 } },
                text("connLabel", "Events", { align: "center" }),
              ),
            }),
            edge({
              from: port("compiler", "right"),
              to: port("runtime", "left"),
              stroke: { weight: 1.5, color: "teal" },
              endArrow: "triangle",
              labels: connectorLabel(
                { offset: { y: -16 } },
                text("connLabel", "Plan", { align: "center" }),
              ),
            }),
            edge({
              from: port("runtime", "right"),
              to: port("billing", "left"),
              stroke: { weight: 1.5, color: "navy" },
              endArrow: "triangle",
              labels: connectorLabel(
                { offset: { y: -16 } },
                text("connLabel", "Usage", { align: "center" }),
              ),
            }),
          ],
        },
        box(
          { padding: [36, 28, 36, 28], align: "center", valign: "center" },
          row({ gap: 50, valign: "center" }, [
            stageCard({
              id: "stage-ingest",
              anchor: "ingest",
              step: "STAGE 01",
              title: "Telemetry Ingest",
              detail:
                "Validates schemas and normalizes edge event streams at sub-millisecond pace.",
            }),
            stageCard({
              id: "stage-compiler",
              anchor: "compiler",
              step: "STAGE 02",
              title: "Policy Compiler",
              detail:
                "Builds deterministic query plans and routes workloads to optimal compute tiers.",
              accent: true,
            }),
            stageCard({
              id: "stage-runtime",
              anchor: "runtime",
              step: "STAGE 03",
              title: "AI Data Plane",
              detail: "Executes vectorized pipelines over cached partitions with zero cold starts.",
            }),
            stageCard({
              id: "stage-billing",
              anchor: "billing",
              step: "STAGE 04",
              title: "Usage Ledger",
              detail: "Records exact metered compute units to reconcile gross margin in real time.",
            }),
          ]),
        ),
      ),
    ),
    "Source: Helios Cloud Systems platform engineering overview.",
  ),
);

const doc: DocumentSpec = document({
  metadata: {
    title: DOC_TITLE,
    author: COMPANY,
    subject: "FY26E Operating & Platform Briefing",
  },
  defaultPageSize: pageSize("16:9", "landscape"),
  themes: { briefing: briefingTheme },
  defaultTheme: "briefing",
  pages: [heroOverviewPage, revenueTrajectoryPage, unitEconomicsPage, platformFlowPage],
});

export default doc;
