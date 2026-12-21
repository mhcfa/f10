import {
  areaSeries,
  assetFile,
  box,
  bridgeDelta,
  bridgeTotal,
  builtDocument,
  callout,
  chart,
  dashedBorder,
  dashMarker,
  document,
  doubleBorder,
  emph,
  exhibit,
  flex,
  fr,
  grid,
  groupedTreemap,
  growthArrow,
  hRule,
  image,
  lineOverlay,
  lineSeries,
  link,
  list,
  listItem,
  multiScenarioLines,
  numberMarker,
  page,
  pageNumber,
  pageSize,
  pt,
  referenceLine,
  row,
  sankey,
  sankeyLink,
  sankeyNode,
  sankeyStage,
  solidBorder,
  span,
  spring,
  squareMarker,
  stack,
  stackedArea,
  strong,
  sup,
  table,
  tableCell,
  tableColumn,
  tableHeaderRow,
  tableRow,
  text,
  theme,
  timelineBars,
  totalPages,
  treemap,
  treemapGroup,
  treemapItem,
  varianceBridge,
  vRule,
  vSpacer,
} from "f10-engine";
import type { BuiltDocument, InlinesInput, NodeSpec, TableRowSpec } from "f10-engine";
import { buildMeridianPortraitDiagram, withTearsheetDiagramTheme } from "./architecture-diagram.ts";
import {
  ANNUAL,
  COMPANY,
  DISCLAIMER_TEXT,
  FY26E_TAX_AND_WC_M,
  ISO_MARKETS_FY26E,
  KEY_RISKS,
  PEER_COMPS,
  PEER_MEDIAN,
  REGIONAL_MIX_FY26E,
  SCENARIOS,
  SCHEDULE_LINES,
  SEGMENTS,
  THESIS_PILLARS,
  formatScheduleCell,
} from "./data.ts";

// ── Derived metrics from data.ts ──────────────────────────────────────────────
const idxFy22 = 0;
const idxFy24 = 2;
const idxFy25 = 3;
const idxFy26 = 4;
const idxFy27 = 5;
const idxFy28 = 6;

const revFy22 = ANNUAL.revenue[idxFy22];
const revFy24 = ANNUAL.revenue[idxFy24];
const revFy25 = ANNUAL.revenue[idxFy25];
const revFy26 = ANNUAL.revenue[idxFy26];
const revFy28 = ANNUAL.revenue[idxFy28];
const revYoyFy26Pct = ((revFy26 - revFy25) / revFy25) * 100;
const revCagr22to28Pct = ((revFy28 / revFy22) ** (1 / 6) - 1) * 100;
const revCagr24to28Pct = ((revFy28 / revFy24) ** (1 / 4) - 1) * 100;

const fcfFy22 = ANNUAL.fcf[idxFy22];
const fcfFy23 = ANNUAL.fcf[1];
const fcfFy25 = ANNUAL.fcf[idxFy25];
const fcfFy26 = ANNUAL.fcf[idxFy26];
const fcfFy28 = ANNUAL.fcf[idxFy28];
const fcfYoyFy26Pct = ((fcfFy26 - fcfFy25) / fcfFy25) * 100;

const gmFy25Pct = (ANNUAL.grossProfit[idxFy25] / revFy25) * 100;
const gmFy26Pct = (ANNUAL.grossProfit[idxFy26] / revFy26) * 100;
const gmFy28Pct = (ANNUAL.grossProfit[idxFy28] / revFy28) * 100;
const ebitdaFy25 = ANNUAL.ebitda[idxFy25];
const ebitdaFy26 = ANNUAL.ebitda[idxFy26];
const ebitdaFy28 = ANNUAL.ebitda[idxFy28];
const grossMarginRatioAnnual = ANNUAL.revenue.map((rev, i) => (ANNUAL.grossProfit[i] ?? 0) / rev);
const revDeltaFy26M = revFy26 - revFy25;
const cogsDeltaFy26M = SCHEDULE_LINES[1].fy26e - SCHEDULE_LINES[1].fy25;
const rdDeltaFy26M = SCHEDULE_LINES[4].fy26e - SCHEDULE_LINES[4].fy25;
const sgaDeltaFy26M = SCHEDULE_LINES[5].fy26e - SCHEDULE_LINES[5].fy25;
const ebitdaMarginFy25Pct = (ANNUAL.ebitda[idxFy25] / revFy25) * 100;
const ebitdaMarginFy26Pct = (ebitdaFy26 / revFy26) * 100;
const ebitdaMarginFy28Pct = (ebitdaFy28 / revFy28) * 100;
const ebitdaLiftBps = Math.round((ebitdaMarginFy26Pct - ebitdaMarginFy25Pct) * 100);

const recShareFy26Pct = (ANNUAL.recurringSubtotal[idxFy26] / revFy26) * 100;
const recShareFy28Pct = (ANNUAL.recurringSubtotal[idxFy28] / revFy28) * 100;
const fcfMarginFy26Pct = (fcfFy26 / revFy26) * 100;
const backlogCoverX = (COMPANY.backlogB * 1000) / revFy26;
const totalGpFy26M = ANNUAL.grossProfit[idxFy26];
const totalCogsFy26M = Math.abs(SCHEDULE_LINES[1].fy26e);
const rdFy26M = Math.abs(SCHEDULE_LINES[4].fy26e);
const sgaFy26M = Math.abs(SCHEDULE_LINES[5].fy26e);
const capexFy26M = Math.abs(SCHEDULE_LINES[8].fy26e);
const taxWcFy26M = Math.abs(FY26E_TAX_AND_WC_M);
const fy24to28Categories = ANNUAL.categories.slice(idxFy24);
const fy24to28Revenue = ANNUAL.revenue.slice(idxFy24);
const fy24to28SegShare = (seg: (typeof SEGMENTS)[number]): readonly number[] =>
  [seg.fy24, seg.fy25, seg.fy26e, seg.fy27e, seg.fy28e].map(
    (rev, i) => Math.round((rev / (fy24to28Revenue[i] ?? 1)) * 100 * 16) / 1600,
  );
const gridOsRatioFy24to28 = fy24to28SegShare(SEGMENTS[2]);
const omRatioFy24to28 = fy24to28SegShare(SEGMENTS[3]);
const sicRatioFy24to28 = fy24to28SegShare(SEGMENTS[1]);
const lfpRatioFy24to28 = fy24to28Revenue.map(
  (_, i) =>
    1 - (gridOsRatioFy24to28[i] ?? 0) - (omRatioFy24to28[i] ?? 0) - (sicRatioFy24to28[i] ?? 0),
);
const segGpFy26M = SEGMENTS.map((s) => Math.round((s.fy26e * s.grossMarginFy26e) / 100));
const segCogsFy26M = SEGMENTS.map((s, i) => s.fy26e - (segGpFy26M[i] ?? 0));
const opexFy26M = rdFy26M + sgaFy26M;
const recGpFy26M = (segGpFy26M[2] ?? 0) + (segGpFy26M[3] ?? 0);
const recGpShareFy26Pct = (recGpFy26M / totalGpFy26M) * 100;
const totalPeerMktCapB = PEER_COMPS.reduce((sum, p) => sum + p.marketCapB, 0);
const naMarkets = ISO_MARKETS_FY26E.filter((m) => m.region === "na");
const euMarkets = ISO_MARKETS_FY26E.filter((m) => m.region === "eu");
const apacMarkets = ISO_MARKETS_FY26E.filter((m) => m.region === "apac");
const EDITORIAL_PEER_COLOR: Readonly<Record<string, string>> = {
  MGS: "oxblood",
  HELI: "teal",
  STEMX: "ochre",
  GFOR: "navy",
  NPRT: "slateBlue",
  FLNC: "skyBlue",
};
const EDITORIAL_PEER_LABEL: Readonly<Record<string, string>> = {
  MGS: "MGS",
  HELI: "Helion",
  GFOR: "GridForge",
  NPRT: "NorthPeak",
  FLNC: "Apex",
  STEMX: "VoltEdge",
};

const hardwareSegs = SEGMENTS.filter((s) => s.group === "hardware");
const recurringSegs = SEGMENTS.filter((s) => s.group === "recurring");
const hwGmFy26Pct =
  hardwareSegs.reduce((a, s) => a + s.fy26e * s.grossMarginFy26e, 0) /
  ANNUAL.hardwareSubtotal[idxFy26];
const recGmFy26Pct =
  recurringSegs.reduce((a, s) => a + s.fy26e * s.grossMarginFy26e, 0) /
  ANNUAL.recurringSubtotal[idxFy26];

const subjectPeer = PEER_COMPS.find((p) => p.isSubject === true) ?? PEER_COMPS[0];
const bullFy28 = SCENARIOS.series[0].values[idxFy28];
const policyFy28 = SCENARIOS.series[1].values[idxFy28];
const baseFy28 = SCENARIOS.series[2].values[idxFy28];
const bearFy28 = SCENARIOS.series[4].values[idxFy28];
const streetFy27 = SCENARIOS.series[3].values[idxFy27];

const peerMedianImpliedPrice =
  (ebitdaFy26 * PEER_MEDIAN.evEbitdaFy26e + COMPANY.netCashM) / COMPANY.dilutedSharesM;
const totalRegRevM = REGIONAL_MIX_FY26E.reduce((a, r) => a + r.revM, 0);
const totalRegGwh = REGIONAL_MIX_FY26E.reduce((a, r) => a + r.backlogGwh, 0);
const weightedRegYoy = REGIONAL_MIX_FY26E.reduce((a, r) => a + r.revM * r.yoyPct, 0) / totalRegRevM;

const fmtInt = (n: number): string => Math.round(n).toLocaleString("en-US");
const fmtDollarM = (n: number): string =>
  n < 0 ? `-\u2060$${fmtInt(Math.abs(n))}M` : `$${fmtInt(n)}M`;
const fmtPrice = (n: number, d = 2): string => `$${n.toFixed(d)}`;
const fmtPct = (n: number, d = 1): string => `${n.toFixed(d)}%`;
const fmtSignedPct = (n: number, d = 1): string => `${n >= 0 ? "+" : ""}${n.toFixed(d)}%`;

// ── Custom Editorial Theme Built From Scratch (raw f10-engine) ───────────────
const editorialTheme = withTearsheetDiagramTheme(
  theme({
    colors: {
      paper: "#FCFBF8",
      parchment: "#F4F0E8",
      parchmentDeep: "#EAE4D7",
      white: "#FFFFFF",
      ink: "#1A1917",
      body: "#2B2926",
      muted: "#6B655D",
      navy: "#0E2A47",
      slateBlue: "#2A5B84",
      skyBlue: "#6C9AC2",
      teal: "#1B6B63",
      oxblood: "#8F2D2A",
      ochre: "#9C641C",
      ruleDark: "#24221F",
      ruleMid: "#B8B0A2",
      ruleLight: "#DED8CC",
      forecastTint: "#ECF4F2",
      subjectTint: "#E7EFF6",
    },
    fonts: {
      serif: ["Newsreader"],
      sans: ["Instrument Sans"],
    },
    textStyles: {
      // Editorial serif styles (Newsreader variable wght 200..=800)
      displayHeadline: {
        fontRole: "serif",
        size: 19.2,
        weight: 400,
        leading: 21.8,
        color: "ink",
        letterSpacing: -0.35,
        strongWeight: 700,
        tnum: true,
      },
      deckItalic: {
        fontRole: "serif",
        size: 9.1,
        weight: 400,
        leading: 12.2,
        color: "muted",
        italic: true,
        strongWeight: 600,
        tnum: true,
      },
      sectionHeading: {
        fontRole: "serif",
        size: 10.6,
        weight: 600,
        leading: 13,
        color: "navy",
        letterSpacing: -0.1,
        tnum: true,
      },
      prose: {
        fontRole: "serif",
        size: 7.8,
        weight: 400,
        leading: 10.7,
        color: "body",
        strongWeight: 600,
        strongColor: "ink",
        linkColor: "navy",
        linkUnderline: true,
        tnum: true,
      },
      proseCompact: {
        fontRole: "serif",
        size: 7.05,
        weight: 400,
        leading: 9.2,
        color: "body",
        strongWeight: 600,
        strongColor: "ink",
        tnum: true,
      },
      pullQuote: {
        fontRole: "serif",
        size: 8.8,
        weight: 400,
        leading: 11.8,
        color: "navy",
        italic: true,
        strongWeight: 600,
        tnum: true,
      },
      // Crisp sans-serif kickers & UI labels (Instrument Sans + tabular nums)
      mastheadPub: {
        fontRole: "sans",
        size: 8.2,
        weight: 700,
        leading: 10,
        color: "navy",
        letterSpacing: 1.1,
        tnum: true,
      },
      kicker: {
        fontRole: "sans",
        size: 7.0,
        weight: 700,
        leading: 9.0,
        color: "oxblood",
        letterSpacing: 0.95,
        tnum: true,
      },
      kickerNavy: {
        fontRole: "sans",
        size: 6.9,
        weight: 700,
        leading: 8.8,
        color: "navy",
        letterSpacing: 0.85,
        tnum: true,
      },
      ratingBadge: {
        fontRole: "sans",
        size: 8.0,
        weight: 700,
        leading: 10,
        color: "white",
        letterSpacing: 0.9,
        tnum: true,
      },
      targetBig: {
        fontRole: "sans",
        size: 17,
        weight: 700,
        leading: 19,
        color: "navy",
        tnum: true,
      },
      exhibitTitle: {
        fontRole: "sans",
        size: 8.8,
        weight: 700,
        leading: 11,
        color: "ink",
        tnum: true,
      },
      exhibitSub: {
        fontRole: "sans",
        size: 7.1,
        weight: 400,
        leading: 9.4,
        color: "muted",
        tnum: true,
      },
      tileValue: {
        fontRole: "sans",
        size: 11.5,
        weight: 700,
        leading: 13.5,
        color: "navy",
        tnum: true,
      },
      // Tabular sans metadata, tickers, captions & footnotes
      meta: {
        fontRole: "sans",
        size: 7.0,
        weight: 500,
        leading: 9.2,
        color: "muted",
        letterSpacing: 0.35,
        tnum: true,
      },
      metaBold: {
        fontRole: "sans",
        size: 7.2,
        weight: 700,
        leading: 9.4,
        color: "ink",
        tnum: true,
      },
      caption: {
        fontRole: "sans",
        size: 6.6,
        weight: 400,
        leading: 8.9,
        color: "muted",
        tnum: true,
        strongWeight: 600,
        strongColor: "ink",
        linkColor: "navy",
        linkUnderline: true,
      },
      pageNum: {
        fontRole: "sans",
        size: 7.1,
        weight: 700,
        leading: 9.2,
        color: "navy",
        tnum: true,
      },
      // Table typography (Instrument Sans tabular figures)
      tblHdr: {
        fontRole: "sans",
        size: 6.9,
        weight: 700,
        leading: 8.6,
        color: "navy",
        tnum: true,
      },
      tblSec: {
        fontRole: "sans",
        size: 6.5,
        weight: 700,
        leading: 8.3,
        color: "oxblood",
        letterSpacing: 0.55,
        tnum: true,
      },
      tblCell: {
        fontRole: "sans",
        size: 7.0,
        weight: 400,
        leading: 9.0,
        color: "ink",
        strongWeight: 700,
        tnum: true,
      },
      tblCellSub: {
        fontRole: "sans",
        size: 7.0,
        weight: 700,
        leading: 9.0,
        color: "ink",
        tnum: true,
      },
      tblCellTot: {
        fontRole: "sans",
        size: 7.2,
        weight: 700,
        leading: 9.2,
        color: "navy",
        tnum: true,
      },
      tblLabel: {
        fontRole: "sans",
        size: 6.9,
        weight: 400,
        leading: 9.0,
        color: "body",
        strongWeight: 600,
        tnum: true,
      },
      tblPeerHdr: {
        fontRole: "sans",
        size: 7.4,
        weight: 700,
        leading: 9.2,
        color: "navy",
        tnum: true,
      },
      tblPeerCell: {
        fontRole: "sans",
        size: 7.4,
        weight: 400,
        leading: 9.6,
        color: "ink",
        strongWeight: 700,
        tnum: true,
      },
      tblPeerSub: {
        fontRole: "sans",
        size: 7.4,
        weight: 700,
        leading: 9.6,
        color: "navy",
        tnum: true,
      },
      tblPeerName: {
        fontRole: "sans",
        size: 7.5,
        weight: 400,
        leading: 9.5,
        color: "ink",
        strongWeight: 700,
        tnum: true,
      },
    },
    tableStyles: {
      pnlCompact: {
        cellPadding: [2.0, 2.8],
        headerPadding: [2.2, 2.8],
        textStyle: "tblCell",
        headerTextStyle: "tblHdr",
        sectionTextStyle: "tblSec",
        subtotalTextStyle: "tblCellSub",
        totalTextStyle: "tblCellTot",
        valign: "center",
        baseFill: "paper",
        headerFill: "parchment",
        sectionFill: "parchment",
        subtotalFill: "parchment",
        totalFill: "subjectTint",
        topRule: solidBorder(1.1, "navy"),
        bottomRule: doubleBorder(0.6, 1.2, "navy"),
        headerRowRule: dashedBorder(0.4, "ruleMid"),
        headerBottom: solidBorder(0.65, "navy"),
        rowRule: solidBorder(0.25, "ruleLight"),
        sectionTop: solidBorder(0.45, "ruleMid"),
        sectionBottom: solidBorder(0.35, "ruleMid"),
        subtotalTop: dashedBorder(0.45, "navy"),
        subtotalBottom: solidBorder(0.3, "ruleMid"),
        totalTop: solidBorder(0.65, "navy"),
        colRule: solidBorder(0.25, "ruleLight"),
      },
      peerEditorial: {
        cellPadding: [2.4, 4.8],
        headerPadding: [2.5, 4.8],
        textStyle: "tblPeerCell",
        headerTextStyle: "tblPeerHdr",
        subtotalTextStyle: "tblPeerSub",
        valign: "center",
        baseFill: "paper",
        headerFill: "parchment",
        subtotalFill: "parchmentDeep",
        topRule: solidBorder(1.2, "navy"),
        bottomRule: doubleBorder(0.65, 1.3, "navy"),
        headerRowRule: dashedBorder(0.45, "ruleMid"),
        headerBottom: solidBorder(0.7, "navy"),
        rowRule: solidBorder(0.3, "ruleLight"),
        subtotalTop: dashedBorder(0.55, "oxblood"),
        colRule: solidBorder(0.3, "ruleLight"),
      },
    },
    chart: {
      fontRole: "sans",
      series: ["teal", "slateBlue", "navy", "skyBlue", "oxblood"],
      actualColor: "navy",
      forecastColor: "teal",
      positiveColor: "teal",
      negativeColor: "oxblood",
      mutedBarColor: "ruleMid",
      axisColor: "ruleMid",
      gridColor: "ruleLight",
      labelColor: "ink",
      mutedLabelColor: "muted",
      forecastZoneFill: "parchment",
      legendCardFill: "paper",
      legendCardBorder: "ruleLight",
      calloutFill: "paper",
      referenceLineColor: "oxblood",
      markerHaloColor: "paper",
      compactThresholds: { narrowWidth: 260, shortHeight: 165 },
      minPlotSize: { width: 70, height: 48 },
      typography: {
        regular: { tickSize: 7.0, axisLabelSize: 7.2, valueSize: 6.4, legendSize: 6.9 },
        compact: { tickSize: 6.3, axisLabelSize: 6.6, valueSize: 5.8, legendSize: 6.3 },
      },
    },
  }),
);

const highlightTint = "subjectTint";

const kvLine = (label: string, value: string, valColor = "ink"): NodeSpec =>
  row({ justify: "space-between", valign: "center", gap: 4 }, [
    text("meta", label),
    text("metaBold", value, { color: valColor, align: "end" }),
  ]);

const runningFooter = (noteText: InlinesInput): NodeSpec =>
  stack({ gap: 4, align: "stretch" }, [
    hRule({ weight: 0.55, color: "ruleDark" }),
    row({ justify: "space-between", valign: "center", gap: 12 }, [
      flex(1, text("caption", noteText)),
      text(
        "pageNum",
        [
          span({ color: "muted", weight: 400 }, `${COMPANY.analyst}  ·  `),
          "Page ",
          pageNumber(),
          " of ",
          totalPages(),
        ],
        { align: "end" },
      ),
    ]),
  ]);

// ── Compact P&L Table rows (Page 1 right col) ────────────────────────────────
const pnlRows: TableRowSpec[] = [
  tableRow([tableCell("INCOME STATEMENT", { colSpan: 6 })], { kind: "section" }),
  ...SCHEDULE_LINES.slice(0, 8).map((line) => {
    const kind = "kind" in line ? (line.kind === "section_total" ? "subtotal" : line.kind) : "data";
    const indent = "indent" in line ? 5 : undefined;
    const shortLabel = line.label
      .replace("Total Revenue ($M)", "Revenue ($M)")
      .replace("Cost of Goods Sold", "COGS")
      .replace("Gross Margin (%)", "Gross Margin")
      .replace("SG&A & Field Ops", "SG&A / Ops")
      .replace("Adjusted EBITDA", "Adj. EBITDA")
      .replace("EBITDA Margin (%)", "EBITDA Mgn");
    return tableRow(
      [
        tableCell(kind === "data" ? shortLabel : strong(shortLabel), {
          indent,
          color: kind !== "data" ? "navy" : undefined,
        }),
        formatScheduleCell(line.fy24, line.format),
        formatScheduleCell(line.fy25, line.format),
        tableCell(formatScheduleCell(line.fy26e, line.format), {
          fill: shortLabel === "Adj. EBITDA" ? highlightTint : undefined,
          color: kind !== "data" ? "navy" : undefined,
        }),
        formatScheduleCell(line.fy27e, line.format),
        formatScheduleCell(line.fy28e, line.format),
      ],
      { kind },
    );
  }),
  tableRow([tableCell("CASH FLOW & EPS", { colSpan: 6 })], { kind: "section" }),
  ...SCHEDULE_LINES.slice(8).map((line) => {
    const kind =
      "kind" in line
        ? line.kind === "total"
          ? "total"
          : line.kind === "subtotal"
            ? "subtotal"
            : "data"
        : "data";
    const indent = "indent" in line ? 5 : undefined;
    const shortLabel = line.label
      .replace("Capital Expenditures", "Capex")
      .replace("Non-GAAP EPS ($/sh)", "EPS ($/sh)");
    return tableRow(
      [
        tableCell(kind === "data" ? shortLabel : strong(shortLabel), {
          indent,
          color: kind !== "data" ? "navy" : undefined,
        }),
        formatScheduleCell(line.fy24, line.format),
        formatScheduleCell(line.fy25, line.format),
        tableCell(formatScheduleCell(line.fy26e, line.format), {
          fill: kind === "total" ? highlightTint : undefined,
          color: kind !== "data" ? "navy" : undefined,
        }),
        formatScheduleCell(line.fy27e, line.format),
        formatScheduleCell(line.fy28e, line.format),
      ],
      { kind },
    );
  }),
];

// ── Page 1: Editorial Research Front Page ────────────────────────────────────
const page1 = page(
  {
    id: "p1",
    size: pageSize("Letter"),
    fill: "paper",
    bookmark: "Page 1 — Thesis & Financial Summary",
  },
  box(
    {
      padding: [26, 32, 22, 32],
      align: "stretch",
      valign: "stretch",
      label: "p1-frame",
    },
    stack({ gap: 7, align: "stretch", label: "p1-root-stack" }, [
      // Masthead
      stack({ gap: 4, align: "stretch", label: "p1-masthead" }, [
        hRule({ weight: 2.0, color: "navy" }),
        row({ justify: "space-between", valign: "center", gap: 10 }, [
          image("markDark", { height: 26, label: "masthead-logo" }),
          stack({ gap: 1, align: "end" }, [
            text("mastheadPub", COMPANY.author.toUpperCase(), { align: "end" }),
            text(
              "meta",
              `ILLUSTRATIVE EXAMPLE  ·  ${COMPANY.ticker}  ·  EQUITY RESEARCH TEARSHEET  ·  ${COMPANY.date.toUpperCase()}  ·  ${COMPANY.memoId}`,
              { align: "end" },
            ),
          ]),
        ]),
        hRule({ weight: 0.6, color: "ruleMid" }),
      ]),

      // Headline + Rating/Target Box band
      row({ id: "p1-hero-band", gap: 14, valign: "stretch", label: "p1-hero-band" }, [
        flex(
          1.78,
          stack({ gap: 5.5, align: "stretch" }, [
            text("kicker", `EQUITY UPDATE  ·  ${COMPANY.sector.toUpperCase()}`),
            text(
              "displayHeadline",
              `${COMPANY.name}: Software-Attached Storage Inflects to Self-Funded Cash Flow`,
            ),
            text("deckItalic", [
              `High-margin GridOS telemetry (${fmtPct(SEGMENTS[2].grossMarginFy26e)} gross margin, ${COMPANY.gridOsNdrPct}% NDR) lifts recurring mix to ${fmtPct(recShareFy26Pct)} in FY\u00A02026E while revenue crosses $1B (${fmtDollarM(revFy26)}, ${fmtSignedPct(revYoyFy26Pct)} YoY). `,
              span(
                { id: "p1-deck-target" },
                `We reiterate ${COMPANY.rating} with a ${fmtPrice(COMPANY.targetPrice12m)} 12-month price target.`,
              ),
            ]),
            vSpacer(1),
            row({ gap: 14, valign: "center" }, [
              text("meta", `ANALYST: ${COMPANY.analyst.toUpperCase()}`),
              text(
                "meta",
                `SITES: ${COMPANY.deployedSites} (${fmtPct(COMPANY.availabilityPct)} UPTIME)`,
              ),
              text(
                "meta",
                `BACKLOG: $${COMPANY.backlogB.toFixed(1)}B (${COMPANY.backlogGwh.toFixed(1)} GWh)`,
              ),
            ]),
          ]),
        ),
        box(
          {
            id: "p1-rating-box",
            width: 178,
            fill: "parchment",
            stroke: {
              top: { weight: 2.0, color: "navy" },
              bottom: { weight: 0.75, color: "navy" },
            },
            padding: [5.5, 9],
            label: "p1-rating-box",
          },
          stack({ gap: 2.2, align: "stretch" }, [
            row({ justify: "space-between", valign: "center" }, [
              box({ fill: "teal", padding: [2.5, 6] }, text("ratingBadge", COMPANY.rating)),
              text("metaBold", COMPANY.ticker, { color: "navy", align: "end" }),
            ]),
            row({ justify: "space-between", valign: "end" }, [
              stack({ gap: 0.5 }, [
                text("meta", "12M TARGET"),
                text("targetBig", fmtPrice(COMPANY.targetPrice12m)),
              ]),
              stack({ gap: 0.5, align: "end" }, [
                text("meta", "IMPLIED UPSIDE", { align: "end" }),
                text(
                  "metaBold",
                  `+\u2060$${COMPANY.targetUpsideDollar.toFixed(2)}\u2060/\u2060sh (${fmtSignedPct(COMPANY.targetUpsidePct)})`,
                  { color: "teal", align: "end" },
                ),
              ]),
            ]),
            hRule({ weight: 0.4, color: "ruleMid" }),
            kvLine("Spot Share Price", fmtPrice(COMPANY.spotPrice)),
            kvLine("Market Cap", fmtDollarM(COMPANY.marketCapM)),
            kvLine("Net Cash", fmtDollarM(COMPANY.netCashM)),
            kvLine("Enterprise Value", fmtDollarM(COMPANY.enterpriseValueM)),
            kvLine("EV / FY26E EBITDA", `${subjectPeer.evEbitdaFy26e.toFixed(1)}x`, "teal"),
            kvLine("Diluted Shares", `${COMPANY.dilutedSharesM.toFixed(1)}M`),
          ]),
        ),
      ]),

      // Double editorial separator
      stack({ gap: 1.8, align: "stretch" }, [
        hRule({ weight: 1.0, color: "navy" }),
        hRule({ weight: 0.35, color: "ruleMid" }),
      ]),

      // Main 2-column body
      flex(
        1,
        row({ gap: 12, valign: "stretch", label: "p1-two-col" }, [
          // Left editorial column: narrative, pull quote, pillars, inverter photo
          flex(
            1.02,
            stack({ gap: 5.5, align: "stretch", label: "p1-left-col" }, [
              stack({ id: "p1-thesis-section", gap: 5.5, align: "stretch" }, [
                stack({ gap: 2 }, [
                  text("kickerNavy", "SECTION I  ·  INVESTMENT THESIS"),
                  text("sectionHeading", "From Hardware Builder to Grid Platform"),
                ]),
                text("prose", [
                  `${COMPANY.legalName} (`,
                  strong(COMPANY.ticker),
                  `) enters FY\u00A02026E at a decisive operating inflection. Following peak manufacturing buildout across FY\u00A02022–FY\u00A02023 (free cash flow of ${fmtDollarM(fcfFy22)} and ${fmtDollarM(fcfFy23)}), `,
                  span({ id: "p1-backlog-metric" }, [
                    `contracted utility backlog has expanded +${COMPANY.backlogYoyPct.toFixed(0)}% YoY to `,
                    strong(
                      `$${COMPANY.backlogB.toFixed(1)}B (${COMPANY.backlogGwh.toFixed(1)} GWh)`,
                    ),
                  ]),
                  `, providing ${backlogCoverX.toFixed(1)}x coverage of projected FY\u00A02026E revenue (${fmtDollarM(revFy26)}).`,
                  sup("1"),
                ]),
                text("prose", [
                  `Critically, mix quality is shifting faster than headline scale implies. `,
                  emph("GridOS Software & Telemetry"),
                  ` reaches ${fmtDollarM(COMPANY.gridOsArrM)} ARR in FY\u00A02026E at an ${fmtPct(SEGMENTS[2].grossMarginFy26e)} gross margin, lifting blended gross margin from ${fmtPct(gmFy25Pct)} in FY\u00A02025 to ${fmtPct(gmFy26Pct)} in FY\u00A02026E and driving +${ebitdaLiftBps} bps of adjusted EBITDA leverage (${fmtPct(ebitdaMarginFy25Pct)} to ${fmtPct(ebitdaMarginFy26Pct)}).`,
                ]),
                // Pull quote
                box(
                  {
                    id: "p1-pull-quote",
                    fill: "parchment",
                    stroke: {
                      top: { weight: 0.85, color: "oxblood" },
                      bottom: { weight: 0.85, color: "oxblood" },
                    },
                    padding: [6.5, 9],
                    label: "p1-pull-quote",
                  },
                  stack({ gap: 2.5 }, [
                    text("pullQuote", [
                      `“Despite growing revenue +${(subjectPeer.revGrowthFy26e - PEER_MEDIAN.revGrowthFy26e).toFixed(1)}pp faster than peers with +${(subjectPeer.recurringSharePct - PEER_MEDIAN.recurringSharePct).toFixed(1)}pp higher recurring mix, `,
                      span(
                        { id: "p1-discount-phrase" },
                        `MGS trades at a ${(PEER_MEDIAN.evEbitdaFy26e - subjectPeer.evEbitdaFy26e).toFixed(1)}x EV/EBITDA discount.`,
                      ),
                      `”`,
                    ]),
                    text(
                      "caption",
                      `— ${COMPANY.author.toUpperCase()}, ${COMPANY.date.toUpperCase()}`,
                    ),
                  ]),
                ),
              ]),
              // Core Thesis Pillars list
              stack({ gap: 3 }, [
                text("kickerNavy", "THREE PILLARS OF CONVICTION"),
                list(
                  {
                    textStyle: "proseCompact",
                    marker: squareMarker(2.6),
                    markerColor: "oxblood",
                    indent: 8.5,
                    subIndent: 10,
                    itemGap: 1.8,
                    label: "p1-thesis-list",
                  },
                  THESIS_PILLARS.map((p) =>
                    listItem(
                      [strong(`${p.code} ${p.lead} `), p.body],
                      "sub" in p ? p.sub.map((s) => listItem(s)) : undefined,
                    ),
                  ),
                ),
              ]),
              spring(1),
              // Embedded inverter photograph with hairline border & caption
              stack({ gap: 3, align: "stretch", label: "p1-photo-figure" }, [
                box(
                  {
                    height: 102,
                    stroke: { weight: 0.6, color: "ruleMid" },
                    align: "stretch",
                    valign: "stretch",
                  },
                  image("inverterModule", { fit: "cover", label: "p1-inverter-img" }),
                ),
                text(
                  "caption",
                  `Fig. 1 — Modular SiC grid-forming inverter cabinets. ${COMPANY.deployedSites} deployed sites averaging ${fmtPct(COMPANY.availabilityPct)} availability; FY\u00A02026E segment GM ${fmtPct(SEGMENTS[1].grossMarginFy26e)}.`,
                ),
              ]),
            ]),
          ),

          vRule({ weight: 0.5, color: "ruleMid" }),

          // Right editorial column: Revenue timelineBars + compact P&L table + metric tiles
          flex(
            1.08,
            stack({ gap: 7, align: "stretch", label: "p1-right-col" }, [
              exhibit({
                title: stack({ gap: 1 }, [
                  text("kickerNavy", "EXHIBIT 1  ·  TOP-LINE SCALE & MARGIN"),
                  text("exhibitTitle", "Annual Revenue ($M) vs. Gross Margin (%)"),
                ]),
                subtitle: text(
                  "exhibitSub",
                  `6-yr CAGR ${fmtPct(revCagr22to28Pct)} | Surpasses $1B in FY\u00A02026E (${fmtSignedPct(revYoyFy26Pct)}); right axis: GM %.`,
                ),
                body: chart(
                  timelineBars({
                    categories: ANNUAL.categories,
                    values: ANNUAL.revenue,
                    forecastStart: ANNUAL.forecastStart,
                    actualLabel: "Actual",
                    forecastLabel: "Forecast",
                    axisLabel: "$M",
                    valueFmt: "${:,.0f}",
                    showValues: true,
                    legendLoc: "top",
                    marks: [
                      referenceLine(1000, {
                        label: "$1B",
                        labelPlacement: "legend",
                        lineStyle: "dashed",
                      }),
                      growthArrow({
                        startIndex: idxFy22,
                        endIndex: idxFy28,
                        startValue: revFy22,
                        endValue: revFy28,
                        label: `+${fmtPct(revCagr22to28Pct)} CAGR`,
                      }),
                      lineOverlay({
                        values: grossMarginRatioAnnual,
                        axis: {
                          type: "secondary",
                          axisLabel: "GM %",
                          valueFmt: "{:.0%}",
                          domainMode: "zeroAnchored",
                        },
                        label: "Gross Mgn",
                        color: "ochre",
                        lineStyle: "solid",
                        marker: "circle",
                      }),
                    ],
                  }),
                  { id: "p1-chart-rev", label: "p1-chart-rev" },
                ),
                source: text(
                  "caption",
                  `Source: Company filings (FY22–FY25); ${COMPANY.author} estimates (FY26E–FY28E).`,
                ),
                gap: 4,
                headerGap: 1.5,
                height: 204,
                id: "p1-exhibit-rev",
                label: "p1-exhibit-rev",
              }),

              hRule({ weight: 0.5, color: "ruleMid" }),

              // Compact P&L & Cash Flow table
              stack({ id: "p1-pnl-wrap", gap: 3, align: "stretch", label: "p1-pnl-wrap" }, [
                text("kickerNavy", "TABLE 1  ·  SUMMARY P&L & CASH FLOW ($M)"),
                row({ justify: "space-between", valign: "center" }, [
                  text("exhibitTitle", "Condensed Financial Schedule (FY24–FY28E)"),
                  text("caption", "Non-GAAP", { align: "end" }),
                ]),
                table({
                  id: "p1-pnl-table",
                  tableStyle: "pnlCompact",
                  label: "p1-pnl-table",
                  columns: [
                    tableColumn(fr(2.1), { align: "start", textStyle: "tblLabel" }),
                    tableColumn(pt(32), { align: "end" }),
                    tableColumn(pt(32), { align: "end" }),
                    tableColumn(pt(35), { align: "end", fill: "forecastTint" }),
                    tableColumn(pt(34), { align: "end" }),
                    tableColumn(pt(35), { align: "end" }),
                  ],
                  headers: [
                    tableHeaderRow([
                      tableCell("Line Item", { align: "start" }),
                      tableCell("Actual", { colSpan: 2, align: "center" }),
                      tableCell("Forecast", { colSpan: 3, align: "center", fill: "forecastTint" }),
                    ]),
                    tableHeaderRow([
                      tableCell("$M, exc. EPS", { align: "start" }),
                      "FY24",
                      "FY25",
                      tableCell("FY26E", { fill: "forecastTint" }),
                      "FY27E",
                      "FY28E",
                    ]),
                  ],
                  rows: pnlRows,
                }),
                text(
                  "caption",
                  `Parentheses denote outflows. FY24–FY28E revenue CAGR: ${fmtPct(revCagr24to28Pct)}; FY28E GM: ${fmtPct(gmFy28Pct)}.`,
                ),
              ]),

              spring(1),

              // Bottom highlight strip
              grid({ cols: 3, gap: 6, align: "stretch", valign: "stretch" }, [
                box(
                  {
                    fill: "parchment",
                    stroke: { top: { weight: 1.2, color: "navy" } },
                    padding: [5, 7],
                  },
                  stack({ gap: 1 }, [
                    text("caption", "FY26E FCF"),
                    text("tileValue", fmtDollarM(fcfFy26), { color: "teal" }),
                    text("caption", `${fmtSignedPct(fcfYoyFy26Pct)} YoY`),
                  ]),
                ),
                box(
                  {
                    fill: "parchment",
                    stroke: { top: { weight: 1.2, color: "teal" } },
                    padding: [5, 7],
                  },
                  stack({ gap: 1 }, [
                    text("caption", "GRIDOS ARR"),
                    text("tileValue", fmtDollarM(COMPANY.gridOsArrM)),
                    text("caption", `${COMPANY.gridOsNdrPct}% NDR`),
                  ]),
                ),
                box(
                  {
                    fill: "parchment",
                    stroke: { top: { weight: 1.2, color: "oxblood" } },
                    padding: [5, 7],
                  },
                  stack({ gap: 1 }, [
                    text("caption", "PEER RE-RATE"),
                    text("tileValue", fmtPrice(peerMedianImpliedPrice, 0)),
                    text("caption", `@ ${PEER_MEDIAN.evEbitdaFy26e.toFixed(1)}x EBITDA`),
                  ]),
                ),
              ]),
            ]),
          ),
        ]),
      ),

      runningFooter([
        sup("1"),
        " Utility backlog includes signed GridOS & O&M contracts. Illustrative example: all companies and figures are fictional (see Page 5 disclosures).",
      ]),
    ]),
  ),
);

// ── Page 2: Valuation, Comps, Segment/Regional Detail & Risks ────────────────
const peerEditorialRows: TableRowSpec[] = [
  ...PEER_COMPS.map((p) =>
    tableRow(
      [
        tableCell(p.isSubject ? strong(p.ticker) : p.ticker, {
          color: p.isSubject ? "navy" : undefined,
        }),
        tableCell(p.isSubject ? strong(p.company) : p.company, {
          color: p.isSubject ? "navy" : undefined,
        }),
        `$${p.marketCapB.toFixed(1)}B`,
        `${p.evRevFy26e.toFixed(1)}x`,
        tableCell(`${p.evEbitdaFy26e.toFixed(1)}x`, {
          color: p.isSubject ? "teal" : undefined,
        }),
        fmtPct(p.revGrowthFy26e),
        fmtPct(p.ebitdaMarginFy26e),
        fmtPct(p.recurringSharePct),
      ],
      { fill: p.isSubject ? "subjectTint" : undefined },
    ),
  ),
  tableRow(
    [
      "MED",
      strong("Peer Group Median (excl. MGS)"),
      `$${PEER_MEDIAN.marketCapB.toFixed(1)}B`,
      `${PEER_MEDIAN.evRevFy26e.toFixed(1)}x`,
      `${PEER_MEDIAN.evEbitdaFy26e.toFixed(1)}x`,
      fmtPct(PEER_MEDIAN.revGrowthFy26e),
      fmtPct(PEER_MEDIAN.ebitdaMarginFy26e),
      fmtPct(PEER_MEDIAN.recurringSharePct),
    ],
    { kind: "subtotal" },
  ),
];

const segRowsCompact: TableRowSpec[] = [
  tableRow([tableCell("HARDWARE SYSTEMS", { colSpan: 5 })], { kind: "section" }),
  ...hardwareSegs.map((s) =>
    tableRow([
      tableCell(s.name, { indent: 5 }),
      fmtInt(s.fy24),
      tableCell(fmtInt(s.fy26e), { color: "navy" }),
      fmtInt(s.fy28e),
      fmtPct(s.grossMarginFy26e),
    ]),
  ),
  tableRow(
    [
      strong("Hardware Subtotal"),
      `$${fmtInt(ANNUAL.hardwareSubtotal[idxFy24])}`,
      `$${fmtInt(ANNUAL.hardwareSubtotal[idxFy26])}`,
      `$${fmtInt(ANNUAL.hardwareSubtotal[idxFy28])}`,
      fmtPct(hwGmFy26Pct),
    ],
    { kind: "subtotal" },
  ),
  tableRow([tableCell("RECURRING SOFTWARE & O&M", { colSpan: 5 })], { kind: "section" }),
  ...recurringSegs.map((s) =>
    tableRow([
      tableCell(s.name, { indent: 5 }),
      fmtInt(s.fy24),
      tableCell(fmtInt(s.fy26e), {
        fill: s.name.startsWith("GridOS") ? highlightTint : undefined,
        color: "navy",
      }),
      fmtInt(s.fy28e),
      tableCell(fmtPct(s.grossMarginFy26e), {
        color: s.grossMarginFy26e >= 80 ? "teal" : undefined,
      }),
    ]),
  ),
  tableRow(
    [
      strong("Recurring Subtotal"),
      `$${fmtInt(ANNUAL.recurringSubtotal[idxFy24])}`,
      `$${fmtInt(ANNUAL.recurringSubtotal[idxFy26])}`,
      `$${fmtInt(ANNUAL.recurringSubtotal[idxFy28])}`,
      fmtPct(recGmFy26Pct),
    ],
    { kind: "subtotal" },
  ),
  tableRow(
    [
      tableCell(strong("Total Revenue ($M)"), { color: "navy" }),
      `$${fmtInt(revFy24)}`,
      tableCell(`$${fmtInt(revFy26)}`, { fill: highlightTint, color: "navy" }),
      `$${fmtInt(revFy28)}`,
      fmtPct(gmFy26Pct),
    ],
    { kind: "total" },
  ),
];

const regionalRowsCompact: TableRowSpec[] = [
  ...REGIONAL_MIX_FY26E.map((r) =>
    tableRow([
      r.region,
      `$${fmtInt(r.revM)}`,
      fmtPct(r.sharePct, 0),
      r.backlogGwh.toFixed(1),
      fmtSignedPct(r.yoyPct),
    ]),
  ),
  tableRow(
    [
      tableCell(strong("Total FY 2026E"), { color: "navy" }),
      `$${fmtInt(totalRegRevM)}`,
      "100%",
      totalRegGwh.toFixed(1),
      fmtSignedPct(weightedRegYoy),
    ],
    { kind: "total" },
  ),
];

const page2 = page(
  {
    id: "p2",
    size: pageSize("Letter"),
    fill: "paper",
    bookmark: "Page 2 — Valuation, Comps & Risks",
  },
  box(
    {
      padding: [26, 32, 22, 32],
      align: "stretch",
      valign: "stretch",
      label: "p2-frame",
    },
    stack({ gap: 6.5, align: "stretch", label: "p2-root-stack" }, [
      // Running header
      stack({ gap: 4, align: "stretch", label: "p2-header" }, [
        row({ justify: "space-between", valign: "center" }, [
          text("mastheadPub", `${COMPANY.name.toUpperCase()}  (${COMPANY.ticker})`),
          text(
            "meta",
            `SCENARIO VALUATION, PEER COMPS & RISKS  ·  ${COMPANY.memoId}  ·  ${COMPANY.date.toUpperCase()}`,
            { align: "end" },
          ),
        ]),
        hRule({ weight: 1.0, color: "navy" }),
      ]),

      // Top 2-column chart band: multiScenarioLines + EBITDA bridge
      box(
        { height: 236, align: "stretch", valign: "stretch", label: "p2-charts-band" },
        row({ gap: 12, valign: "stretch" }, [
          flex(
            1.35,
            exhibit({
              title: stack({ gap: 1 }, [
                text("kickerNavy", "EXHIBIT 2  ·  FIVE-CASE VALUATION PATHS (USD / SH)"),
                text("exhibitTitle", "Multi-Scenario Share Price Trajectories (FY24–FY28E)"),
              ]),
              subtitle: text(
                "exhibitSub",
                `Five-case implied share price paths vs. ${fmtPrice(SCENARIOS.spotPrice)} spot; Street consensus ends FY27E (${fmtPrice(streetFy27, 0)}).`,
              ),
              body: chart(
                multiScenarioLines({
                  categories: SCENARIOS.categories,
                  forecastStart: SCENARIOS.forecastStart,
                  axisLabel: "$/sh",
                  valueFmt: "${:,.0f}",
                  endLabels: "nameAndValue",
                  legendLoc: "none",
                  series: [
                    lineSeries(SCENARIOS.series[0].name, SCENARIOS.series[0].values, {
                      color: "teal",
                    }),
                    lineSeries(SCENARIOS.series[1].name, SCENARIOS.series[1].values, {
                      color: "slateBlue",
                      lineStyle: "dashed",
                    }),
                    lineSeries(SCENARIOS.series[2].name, SCENARIOS.series[2].values, {
                      color: "navy",
                    }),
                    lineSeries(SCENARIOS.series[3].name, SCENARIOS.series[3].values, {
                      color: "skyBlue",
                      lineStyle: "dotted",
                    }),
                    lineSeries(SCENARIOS.series[4].name, SCENARIOS.series[4].values, {
                      color: "oxblood",
                      lineStyle: "dashed",
                    }),
                  ],
                  marks: [
                    referenceLine(SCENARIOS.spotPrice, {
                      label: `Spot ${fmtPrice(SCENARIOS.spotPrice)}`,
                      color: "ochre",
                    }),
                    callout({
                      categoryIndex: idxFy28,
                      value: bullFy28,
                      text: `Bull: ${fmtPrice(bullFy28, 0)}`,
                      color: "teal",
                    }),
                  ],
                }),
                { id: "p2-chart-scenarios", label: "p2-chart-scenarios" },
              ),
              source: text(
                "caption",
                `FY28E spread: Bear ${fmtPrice(bearFy28, 0)} | Base ${fmtPrice(baseFy28, 0)} | Policy+ ${fmtPrice(policyFy28, 0)} | Bull ${fmtPrice(bullFy28, 0)}.`,
              ),
              gap: 4,
              headerGap: 1.5,
              id: "p2-exhibit-scenarios",
              label: "p2-exhibit-scenarios",
            }),
          ),
          vRule({ weight: 0.5, color: "ruleMid" }),
          flex(
            1,
            stack({ gap: 6, align: "stretch" }, [
              flex(
                1,
                exhibit({
                  title: stack({ gap: 1 }, [
                    text("kickerNavy", "EXHIBIT 3  ·  EARNINGS BRIDGE ($M)"),
                    text("exhibitTitle", "FY25 → FY26E Adj. EBITDA Walk"),
                  ]),
                  subtitle: text(
                    "exhibitSub",
                    `+$${fmtInt(ebitdaFy26 - ebitdaFy25)}M YoY (+${ebitdaLiftBps} bps margin expansion).`,
                  ),
                  body: chart(
                    varianceBridge({
                      valueFmt: "${:,.0f}",
                      showValues: true,
                      steps: [
                        bridgeTotal("FY25", ebitdaFy25),
                        bridgeDelta("Rev", revDeltaFy26M),
                        bridgeDelta("COGS", cogsDeltaFy26M),
                        bridgeDelta("R&D", rdDeltaFy26M),
                        bridgeDelta("SG&A", sgaDeltaFy26M),
                        bridgeTotal("FY26E", ebitdaFy26),
                      ],
                    }),
                    { id: "p2-chart-ebitda-bridge", label: "p2-chart-ebitda-bridge" },
                  ),
                  gap: 3.5,
                  headerGap: 1.5,
                  id: "p2-exhibit-ebitda-bridge",
                  label: "p2-exhibit-ebitda-bridge",
                }),
              ),
              text("proseCompact", [
                strong("Valuation skew: "),
                `From ${fmtPrice(SCENARIOS.spotPrice)} spot, FY\u00A02028E Base (${fmtPrice(baseFy28, 0)}) offers ${fmtSignedPct(((baseFy28 - SCENARIOS.spotPrice) / SCENARIOS.spotPrice) * 100, 0)} upside vs ${fmtSignedPct(((bearFy28 - SCENARIOS.spotPrice) / SCENARIOS.spotPrice) * 100, 0)} in the Bear case (${fmtPrice(bearFy28, 0)}), supported by ${fmtDollarM(COMPANY.netCashM)} net cash.`,
              ]),
            ]),
          ),
        ]),
      ),

      hRule({ weight: 0.5, color: "ruleMid" }),

      // Middle full-width Peer Comps table
      stack({ id: "p2-peer-section", gap: 3.5, align: "stretch", label: "p2-peer-section" }, [
        stack({ gap: 1, align: "stretch" }, [
          text("kickerNavy", "TABLE 2  ·  COMPARABLE COMPANY ANALYSIS"),
          row({ justify: "space-between", valign: "center" }, [
            text("sectionHeading", "Grid Storage & Power Controls Peer Valuation (FY 2026E)"),
            text(
              "caption",
              `Subject company (${subjectPeer.ticker}) highlighted · EV/EBITDA discount: ${(subjectPeer.evEbitdaFy26e - PEER_MEDIAN.evEbitdaFy26e).toFixed(1)}x`,
              { align: "end" },
            ),
          ]),
        ]),
        table({
          id: "p2-peer-table",
          tableStyle: "peerEditorial",
          label: "p2-peer-table",
          columns: [
            tableColumn(pt(42), { align: "start" }),
            tableColumn(fr(2.2), { align: "start", textStyle: "tblPeerName" }),
            tableColumn(pt(54), { align: "end" }),
            tableColumn(pt(54), { align: "end" }),
            tableColumn(pt(62), { align: "end" }),
            tableColumn(pt(54), { align: "end" }),
            tableColumn(pt(56), { align: "end" }),
            tableColumn(pt(54), { align: "end" }),
          ],
          headers: [
            tableHeaderRow([
              tableCell("Security", { colSpan: 2, align: "start" }),
              tableCell("Valuation Multiples", { colSpan: 3, align: "center" }),
              tableCell("Operating Profile", { colSpan: 3, align: "center" }),
            ]),
            tableHeaderRow([
              "Ticker",
              "Company",
              "Mkt Cap",
              "EV / Rev",
              "EV / EBITDA",
              "Rev Gr %",
              "EBITDA %",
              "Rec. Mix",
            ]),
          ],
          rows: peerEditorialRows,
        }),
      ]),

      hRule({ weight: 0.5, color: "ruleMid" }),

      // Bottom 2-column detail: Segment + Regional tables left, Risks + Catalysts right
      flex(
        1,
        row({ gap: 12, valign: "stretch", label: "p2-bottom-cols" }, [
          flex(
            1.1,
            stack({ gap: 5.5, align: "stretch" }, [
              stack({ gap: 2.5, align: "stretch" }, [
                text("kickerNavy", "TABLE 3  ·  SEGMENT MIX ($M)"),
                table({
                  tableStyle: "pnlCompact",
                  label: "p2-segment-table",
                  columns: [
                    tableColumn(fr(2.3), { align: "start", textStyle: "tblLabel" }),
                    tableColumn(pt(34), { align: "end" }),
                    tableColumn(pt(36), { align: "end", fill: "forecastTint" }),
                    tableColumn(pt(36), { align: "end" }),
                    tableColumn(pt(36), { align: "end" }),
                  ],
                  headers: [
                    tableHeaderRow([
                      "Segment",
                      "FY24",
                      tableCell("FY26E", { fill: "forecastTint" }),
                      "FY28E",
                      "GM26",
                    ]),
                  ],
                  rows: segRowsCompact,
                }),
              ]),
              stack({ gap: 2.5, align: "stretch" }, [
                text("kickerNavy", "TABLE 4  ·  FY 2026E REGIONAL MIX"),
                table({
                  tableStyle: "pnlCompact",
                  label: "p2-regional-table",
                  columns: [
                    tableColumn(fr(2.4), { align: "start", textStyle: "tblLabel" }),
                    tableColumn(pt(35), { align: "end" }),
                    tableColumn(pt(30), { align: "end" }),
                    tableColumn(pt(30), { align: "end" }),
                    tableColumn(pt(35), { align: "end" }),
                  ],
                  headers: [tableHeaderRow(["Region (ISOs)", "Rev $M", "Share", "GWh", "YoY"])],
                  rows: regionalRowsCompact,
                }),
              ]),
            ]),
          ),
          vRule({ weight: 0.5, color: "ruleMid" }),
          flex(
            0.94,
            stack({ id: "p2-risks-section", gap: 4.0, align: "stretch" }, [
              stack({ gap: 1.5 }, [
                text("kicker", "SECTION II  ·  KEY RISKS & CATALYSTS"),
                text("sectionHeading", "Downside Factors & Watch Items"),
              ]),
              list(
                {
                  id: "p2-risks-list",
                  textStyle: "proseCompact",
                  marker: dashMarker(4.5, 0.85),
                  markerColor: "oxblood",
                  indent: 9,
                  subIndent: 10,
                  itemGap: 2.5,
                  label: "p2-risks-list",
                },
                KEY_RISKS.map((r) => listItem([strong(`${r.lead} `), r.body])),
              ),
              hRule({ weight: 0.4, color: "ruleMid", style: "dashed" }),
              text("kickerNavy", "NEAR-TERM CATALYST SEQUENCE"),
              list(
                {
                  textStyle: "proseCompact",
                  marker: numberMarker({ start: 1, suffix: "." }),
                  markerColor: "navy",
                  indent: 12,
                  subIndent: 12,
                  itemGap: 1.8,
                  label: "p2-catalyst-list",
                },
                [
                  listItem([
                    strong("Q4 FY\u00A02026E revenue milestone: "),
                    `Full-year revenue surpassing $1,000M (${fmtDollarM(revFy26)} estimate) with recurring mix at ${fmtPct(recShareFy26Pct)}.`,
                  ]),
                  listItem([
                    strong("Q2 2027 cell qualification: "),
                    "Onboarding third domestic LFP cell supplier to diversify top-two 64% concentration.",
                  ]),
                  listItem([
                    strong("FY\u00A02027E cash expansion: "),
                    `FCF progressing from ${fmtDollarM(fcfFy26)} toward ${fmtDollarM(ANNUAL.fcf[idxFy27])} on expanding operating leverage.`,
                  ]),
                ],
              ),
              spring(1),
              box(
                {
                  fill: "parchment",
                  stroke: { left: { weight: 2.0, color: "navy" } },
                  padding: [6, 9],
                },
                text("caption", [
                  strong("Implied re-rate: "),
                  `FY\u00A02028E EBITDA of ${fmtDollarM(ebitdaFy28)} (${fmtPct(ebitdaMarginFy28Pct)} mgn) and FCF of ${fmtDollarM(fcfFy28)} (${fmtPct((fcfFy28 / ebitdaFy28) * 100)} conversion) support durable compounding.`,
                ]),
              ),
            ]),
          ),
        ]),
      ),

      runningFooter(
        `${COMPANY.author}  ·  ${COMPANY.memoId}  ·  Continued on Pages 3–5 (Earnings Flow, Allocation & Platform Architecture).`,
      ),
    ]),
  ),
);

// ── Page 3: FY 2026E Earnings Flow Sankey, Stacked Area Revenue Mix & Disclosures
const page3 = page(
  {
    id: "p3",
    size: pageSize("Letter"),
    fill: "paper",
    bookmark: "Page 3 — Earnings Flow & Revenue Mix",
  },
  box(
    {
      padding: [26, 32, 22, 32],
      align: "stretch",
      valign: "stretch",
      label: "p3-frame",
    },
    stack({ gap: 7, align: "stretch", label: "p3-root-stack" }, [
      // Running header
      stack({ gap: 4, align: "stretch", label: "p3-header" }, [
        row({ justify: "space-between", valign: "center" }, [
          text("mastheadPub", `${COMPANY.name.toUpperCase()}  (${COMPANY.ticker})`),
          text(
            "meta",
            `EARNINGS FLOW & REVENUE COMPOSITION  ·  ${COMPANY.memoId}  ·  ${COMPANY.date.toUpperCase()}`,
            { align: "end" },
          ),
        ]),
        hRule({ weight: 1.0, color: "navy" }),
      ]),

      // Top full-width 5-stage FY26E Income & Cash Flow Sankey
      exhibit({
        title: stack({ gap: 1 }, [
          text("kickerNavy", "EXHIBIT 4  ·  FY 2026E CONSOLIDATED INCOME & CASH FLOW WALK ($M)"),
          text(
            "exhibitTitle",
            "End-to-End Revenue, Cost Structure, Operating Earnings & Free Cash Flow",
          ),
        ]),
        subtitle: text(
          "exhibitSub",
          `Consolidated FY\u00A02026E dollar flow (${fmtDollarM(revFy26)}) through ${fmtPct(gmFy26Pct)} gross margin and ${fmtPct(ebitdaMarginFy26Pct)} EBITDA margin into ${fmtDollarM(fcfFy26)} FCF (${fmtPct(fcfMarginFy26Pct)}).`,
        ),
        body: chart(
          sankey({
            valueFmt: "${:,.0f}M",
            percentFmt: "{:.1%}",
            nodeLabels: "nameValueAndPercent",
            linkColorMode: "target",
            fillOpacity: 0.36,
            stages: [
              sankeyStage(
                [
                  sankeyNode("lfp", "Storage (LFP)", { color: "navy" }),
                  sankeyNode("sic", "Power Elec. (SiC)", { color: "slateBlue" }),
                  sankeyNode("gridos", "GridOS Software", { color: "teal" }),
                  sankeyNode("om", "Lifecycle O&M", { color: "skyBlue" }),
                ],
                { label: "Lines of Business" },
              ),
              sankeyStage([sankeyNode("rev", "Total Revenue", { color: "navy" })], {
                label: "Consolidated",
              }),
              sankeyStage(
                [
                  sankeyNode("gp", "Gross Profit", { color: "teal" }),
                  sankeyNode("cogs", "COGS", { color: "oxblood" }),
                ],
                { label: "Gross Margin" },
              ),
              sankeyStage(
                [
                  sankeyNode("ebitda", "Adj. EBITDA", { color: "teal" }),
                  sankeyNode("rd", "R&D Eng.", { color: "ochre" }),
                  sankeyNode("sga", "SG&A / Ops", { color: "oxblood" }),
                ],
                { label: "Operating" },
              ),
              sankeyStage(
                [
                  sankeyNode("fcf", "Free Cash Flow", { color: "teal" }),
                  sankeyNode("capex", "Capex", { color: "ochre" }),
                  sankeyNode("taxwc", "Tax & WC", { color: "ruleMid" }),
                ],
                { label: "Cash Flow" },
              ),
            ],
            links: [
              sankeyLink("lfp", "rev", SEGMENTS[0].fy26e, { color: "navy" }),
              sankeyLink("sic", "rev", SEGMENTS[1].fy26e, { color: "slateBlue" }),
              sankeyLink("gridos", "rev", SEGMENTS[2].fy26e, { color: "teal" }),
              sankeyLink("om", "rev", SEGMENTS[3].fy26e, { color: "skyBlue" }),
              sankeyLink("rev", "gp", totalGpFy26M),
              sankeyLink("rev", "cogs", totalCogsFy26M),
              sankeyLink("gp", "ebitda", ebitdaFy26),
              sankeyLink("gp", "rd", rdFy26M),
              sankeyLink("gp", "sga", sgaFy26M),
              sankeyLink("ebitda", "fcf", fcfFy26),
              sankeyLink("ebitda", "capex", capexFy26M),
              sankeyLink("ebitda", "taxwc", taxWcFy26M),
            ],
          }),
          { id: "p3-chart-pnl-sankey", label: "p3-chart-pnl-sankey" },
        ),
        source: text(
          "caption",
          `Source: ${COMPANY.author} FY\u00A02026E model. Percentages express each line as share of consolidated revenue ($1,130M).`,
        ),
        gap: 4.5,
        headerGap: 1.5,
        height: 292,
        id: "p3-exhibit-pnl-sankey",
        label: "p3-exhibit-pnl-sankey",
      }),

      hRule({ weight: 0.5, color: "ruleMid" }),

      // Middle 2-column stackedArea band: Cumulative Revenue ($M) + 100% Mix Shift
      box(
        { height: 244, align: "stretch", valign: "stretch", label: "p3-area-band" },
        row({ gap: 12, valign: "stretch" }, [
          flex(
            1.06,
            exhibit({
              title: stack({ gap: 1 }, [
                text("kickerNavy", "EXHIBIT 5  ·  CUMULATIVE REVENUE SCALE ($M)"),
                text("exhibitTitle", "Revenue by Segment (FY24–FY28E)"),
              ]),
              subtitle: text(
                "exhibitSub",
                `Scales ${(revFy28 / revFy24).toFixed(1)}x (+${fmtPct(revCagr24to28Pct)} CAGR); recurring anchored at baseline.`,
              ),
              body: chart(
                stackedArea({
                  categories: fy24to28Categories,
                  forecastStart: 2,
                  axisLabel: "$M",
                  valueFmt: "${:,.0f}",
                  endLabels: "nameAndValue",
                  series: [
                    areaSeries(
                      "GridOS",
                      [
                        SEGMENTS[2].fy24,
                        SEGMENTS[2].fy25,
                        SEGMENTS[2].fy26e,
                        SEGMENTS[2].fy27e,
                        SEGMENTS[2].fy28e,
                      ],
                      { color: "teal" },
                    ),
                    areaSeries(
                      "O&M",
                      [
                        SEGMENTS[3].fy24,
                        SEGMENTS[3].fy25,
                        SEGMENTS[3].fy26e,
                        SEGMENTS[3].fy27e,
                        SEGMENTS[3].fy28e,
                      ],
                      { color: "skyBlue" },
                    ),
                    areaSeries(
                      "Power Elec.",
                      [
                        SEGMENTS[1].fy24,
                        SEGMENTS[1].fy25,
                        SEGMENTS[1].fy26e,
                        SEGMENTS[1].fy27e,
                        SEGMENTS[1].fy28e,
                      ],
                      { color: "slateBlue" },
                    ),
                    areaSeries(
                      "Storage",
                      [
                        SEGMENTS[0].fy24,
                        SEGMENTS[0].fy25,
                        SEGMENTS[0].fy26e,
                        SEGMENTS[0].fy27e,
                        SEGMENTS[0].fy28e,
                      ],
                      { color: "navy" },
                    ),
                  ],
                  marks: [
                    referenceLine(1000, {
                      label: "$1B",
                      labelPlacement: "legend",
                      lineStyle: "dashed",
                    }),
                    growthArrow({
                      startIndex: 0,
                      endIndex: 4,
                      startValue: revFy24,
                      endValue: revFy28,
                      label: `+${fmtPct(revCagr24to28Pct)} CAGR`,
                    }),
                  ],
                }),
                { label: "p3-chart-area-scale" },
              ),
              source: text(
                "caption",
                `End labels show FY28E segment revenue totaling ${fmtDollarM(revFy28)}.`,
              ),
              gap: 3.5,
              headerGap: 1.5,
              label: "p3-exhibit-area-scale",
            }),
          ),
          vRule({ weight: 0.5, color: "ruleMid" }),
          flex(
            1,
            exhibit({
              title: stack({ gap: 1 }, [
                text("kickerNavy", "EXHIBIT 6  ·  100% MIX EVOLUTION"),
                text("exhibitTitle", "Normalized Revenue Share (FY24–FY28E)"),
              ]),
              subtitle: text(
                "exhibitSub",
                `Recurring share rises from ${fmtPct((ANNUAL.recurringSubtotal[idxFy24] / revFy24) * 100)} to ${fmtPct(recShareFy28Pct)} by FY\u00A02028E.`,
              ),
              body: chart(
                stackedArea({
                  categories: fy24to28Categories,
                  forecastStart: 2,
                  axisLabel: "Mix %",
                  valueFmt: "{:.0%}",
                  endLabels: "nameAndValue",
                  series: [
                    areaSeries("GridOS", gridOsRatioFy24to28, { color: "teal" }),
                    areaSeries("O&M", omRatioFy24to28, { color: "skyBlue" }),
                    areaSeries("Power Elec.", sicRatioFy24to28, { color: "slateBlue" }),
                    areaSeries("Storage", lfpRatioFy24to28, { color: "navy" }),
                  ],
                  marks: [
                    referenceLine(0.2, {
                      label: "20% recur.",
                      labelPlacement: "legend",
                      color: "teal",
                      lineStyle: "dashed",
                    }),
                  ],
                }),
                { id: "p3-chart-area-mix", label: "p3-chart-area-mix" },
              ),
              source: text(
                "caption",
                `GridOS + O&M clear the 20% threshold in FY\u00A02026E (${fmtPct(recShareFy26Pct)}).`,
              ),
              gap: 3.5,
              headerGap: 1.5,
              id: "p3-exhibit-area-mix",
              label: "p3-exhibit-area-mix",
            }),
          ),
        ]),
      ),

      hRule({ weight: 0.5, color: "ruleMid" }),

      // Lower unit-economics KPI tiles + concise 2-column synthesis prose
      flex(
        1,
        stack({ id: "p3-synthesis-stack", gap: 7, align: "stretch", label: "p3-synthesis-stack" }, [
          grid({ cols: 4, gap: 7, align: "stretch", valign: "stretch" }, [
            box(
              {
                fill: "parchment",
                stroke: { top: { weight: 1.4, color: "navy" } },
                padding: [5, 7],
              },
              stack({ gap: 1 }, [
                text("caption", "FY26E GROSS MARGIN"),
                text("tileValue", fmtPct(gmFy26Pct)),
                text("caption", `${fmtDollarM(totalGpFy26M)} on ${fmtDollarM(revFy26)}`),
              ]),
            ),
            box(
              {
                fill: "parchment",
                stroke: { top: { weight: 1.4, color: "teal" } },
                padding: [5, 7],
              },
              stack({ gap: 1 }, [
                text("caption", "ADJ. EBITDA MARGIN"),
                text("tileValue", fmtPct(ebitdaMarginFy26Pct), { color: "teal" }),
                text("caption", `${fmtDollarM(ebitdaFy26)} (+${ebitdaLiftBps} bps)`),
              ]),
            ),
            box(
              {
                fill: "parchment",
                stroke: { top: { weight: 1.4, color: "slateBlue" } },
                padding: [5, 7],
              },
              stack({ gap: 1 }, [
                text("caption", "EBITDA → FCF CONV."),
                text("tileValue", fmtPct((fcfFy26 / ebitdaFy26) * 100)),
                text("caption", `${fmtDollarM(fcfFy26)} after ${fmtDollarM(capexFy26M)} capex`),
              ]),
            ),
            box(
              {
                id: "p3-kpi-rec-gp",
                fill: "parchment",
                stroke: { top: { weight: 1.4, color: "oxblood" } },
                padding: [5, 7],
              },
              stack({ gap: 1 }, [
                text("caption", "RECURRING GP SHARE"),
                text("tileValue", fmtPct(recGpShareFy26Pct), { color: "teal" }),
                text("caption", `On ${fmtPct(recShareFy26Pct)} revenue weight`),
              ]),
            ),
          ]),
          row({ gap: 0, valign: "stretch" }, [
            flex(
              1,
              box(
                { padding: { top: 0, right: 12, bottom: 0, left: 0 }, align: "stretch" },
                stack({ gap: 2.5 }, [
                  text("kickerNavy", "SECTION III  ·  EARNINGS CONVERSION ANATOMY"),
                  text("proseCompact", [
                    strong("Cash-flow discipline at scale: "),
                    `Of every $100 in FY\u00A02026E revenue, $61.80 covers direct COGS and $38.20 flows to gross profit. Operating discipline holds R&D ($112M, 9.9%) and SG&A ($100M, 8.8%) below 19% combined, `,
                    span(
                      { id: "p3-fcf-conversion" },
                      `preserving $220M in Adjusted EBITDA and $126M in Free Cash Flow`,
                    ),
                    ` after $69M of expansion capex and $25M of cash tax & working capital.`,
                  ]),
                ]),
              ),
            ),
            flex(
              1,
              box(
                {
                  padding: { top: 0, right: 0, bottom: 0, left: 12 },
                  stroke: { left: { weight: 0.45, color: "ruleMid" } },
                  align: "stretch",
                },
                stack({ gap: 2.5 }, [
                  text("kickerNavy", "MULTI-YEAR MIX INFLECTION"),
                  text("proseCompact", [
                    strong("Software compounding lifts floor margins: "),
                    `While LFP storage remains the volume anchor (${fmtDollarM(SEGMENTS[0].fy28e)} by FY\u00A02028E), GridOS software scales more than 5x from ${fmtDollarM(SEGMENTS[2].fy24)} in FY\u00A02024 to ${fmtDollarM(SEGMENTS[2].fy28e)} in FY\u00A02028E. Combined recurring streams reach ${fmtPct(recShareFy28Pct)} of revenue, driving gross margin to ${fmtPct(gmFy28Pct)} and FCF to ${fmtDollarM(fcfFy28)}.`,
                  ]),
                ]),
              ),
            ),
          ]),
          spring(1),
        ]),
      ),

      runningFooter(
        `${COMPANY.author}  ·  ${COMPANY.memoId}  ·  Continued on Pages 4–5 (Capital Allocation, Architecture & Disclosures).`,
      ),
    ]),
  ),
);

// ── Page 4: Capital Allocation, Regional Footprint & Peer Scale ──────────────
const page4 = page(
  {
    id: "p4",
    size: pageSize("Letter"),
    fill: "paper",
    bookmark: "Page 4 — Capital Allocation & Market Footprint",
  },
  box(
    {
      padding: [26, 32, 22, 32],
      align: "stretch",
      valign: "stretch",
      label: "p4-frame",
    },
    stack({ gap: 7, align: "stretch", label: "p4-root-stack" }, [
      // Running header
      stack({ gap: 4, align: "stretch", label: "p4-header" }, [
        row({ justify: "space-between", valign: "center" }, [
          text("mastheadPub", `${COMPANY.name.toUpperCase()}  (${COMPANY.ticker})`),
          text(
            "meta",
            `CAPITAL ALLOCATION & MARKET FOOTPRINT  ·  ${COMPANY.memoId}  ·  ${COMPANY.date.toUpperCase()}`,
            { align: "end" },
          ),
        ]),
        hRule({ weight: 1.0, color: "navy" }),
      ]),

      // Top full-width 2-level groupedTreemap: FY26E Revenue Allocation by P&L & Cash Tier
      exhibit({
        title: stack({ gap: 1 }, [
          text("kickerNavy", "EXHIBIT 7  ·  FY 2026E REVENUE ALLOCATION BY P&L & CASH TIER ($M)"),
          text(
            "exhibitTitle",
            `Proportional Cost Structure, Operating Expenses & Cash Conversion Pool (${fmtDollarM(revFy26)})`,
          ),
        ]),
        subtitle: text(
          "exhibitSub",
          `Every dollar of FY\u00A02026E revenue mapped across Direct COGS (${fmtDollarM(totalCogsFy26M)}), Adj. EBITDA (${fmtDollarM(ebitdaFy26)}), and OpEx (${fmtDollarM(opexFy26M)}).`,
        ),
        body: chart(
          groupedTreemap({
            valueFmt: "${:,.0f}M",
            percentFmt: "{:.1%}",
            groupLabels: "nameValueAndPercent",
            tileLabels: "nameValueAndPercent",
            legendLoc: "top",
            groups: [
              treemapGroup(
                "Direct COGS",
                [
                  treemapItem("Storage (LFP)", segCogsFy26M[0] ?? 0, { color: "navy" }),
                  treemapItem("Power Elec. (SiC)", segCogsFy26M[1] ?? 0, { color: "slateBlue" }),
                  treemapItem("O&M", segCogsFy26M[3] ?? 0, { color: "skyBlue" }),
                  treemapItem("GridOS", segCogsFy26M[2] ?? 0, { color: "ruleMid" }),
                ],
                { color: "navy" },
              ),
              treemapGroup(
                "EBITDA",
                [
                  treemapItem("Free Cash Flow", fcfFy26, { color: "teal" }),
                  treemapItem("Capex", capexFy26M, { color: "ochre" }),
                  treemapItem("Tax/WC", taxWcFy26M, { color: "ruleMid" }),
                ],
                { color: "teal" },
              ),
              treemapGroup(
                "OpEx",
                [
                  treemapItem("R&D Engineering", rdFy26M, { color: "ochre" }),
                  treemapItem("SG&A & Field Ops", sgaFy26M, { color: "oxblood" }),
                ],
                { color: "ochre" },
              ),
            ],
          }),
          { id: "p4-chart-pnl-treemap", label: "p4-chart-pnl-treemap" },
        ),
        source: text(
          "caption",
          `Source: ${COMPANY.author} FY\u00A02026E model. Group and tile shares express % of consolidated revenue (${fmtDollarM(revFy26)}).`,
        ),
        gap: 4.5,
        headerGap: 1.5,
        height: 266,
        id: "p4-exhibit-pnl-treemap",
        label: "p4-exhibit-pnl-treemap",
      }),

      hRule({ weight: 0.5, color: "ruleMid" }),

      // Middle 2-column treemap band: Regional ISO groupedTreemap + Peer Market Cap treemap
      box(
        { height: 268, align: "stretch", valign: "stretch", label: "p4-treemap-band" },
        row({ gap: 12, valign: "stretch" }, [
          flex(
            1.1,
            exhibit({
              title: stack({ gap: 1 }, [
                text("kickerNavy", "EXHIBIT 8  ·  REGIONAL REVENUE BY POWER MARKET ($M)"),
                text("exhibitTitle", `FY 2026E ISO Grid Footprint (${fmtDollarM(totalRegRevM)})`),
              ]),
              subtitle: text(
                "exhibitSub",
                `Three regions in Table 4 order (NA ${fmtPct(REGIONAL_MIX_FY26E[0].sharePct, 0)} · EU/UK ${fmtPct(REGIONAL_MIX_FY26E[1].sharePct, 0)} · APAC ${fmtPct(REGIONAL_MIX_FY26E[2].sharePct, 0)}).`,
              ),
              body: chart(
                groupedTreemap({
                  sort: "none",
                  valueFmt: "${:,.0f}M",
                  percentFmt: "{:.0%}",
                  groupLabels: "nameAndPercent",
                  tileLabels: "nameAndValue",
                  legendLoc: "none",
                  groups: [
                    treemapGroup(
                      "North America",
                      naMarkets.map((m) => treemapItem(m.code, m.revM)),
                      { color: "navy" },
                    ),
                    treemapGroup(
                      "Europe & UK",
                      euMarkets.map((m) => treemapItem(m.code, m.revM)),
                      { color: "teal" },
                    ),
                    treemapGroup(
                      "APAC",
                      apacMarkets.map((m) =>
                        treemapItem(m.code.replace(" (AU)", "").replace(" (JP)", ""), m.revM),
                      ),
                      { color: "ochre" },
                    ),
                  ],
                }),
                { id: "p4-chart-regional-treemap", label: "p4-chart-regional-treemap" },
              ),
              source: text(
                "caption",
                `Source: Company regional model (${totalRegGwh.toFixed(1)} GWh total contracted backlog across seven ISOs).`,
              ),
              gap: 3.5,
              headerGap: 1.5,
              id: "p4-exhibit-regional-treemap",
              label: "p4-exhibit-regional-treemap",
            }),
          ),
          vRule({ weight: 0.5, color: "ruleMid" }),
          flex(
            1,
            exhibit({
              title: stack({ gap: 1 }, [
                text(
                  "kickerNavy",
                  `EXHIBIT 9  ·  SECTOR MARKET CAP POOL ($${totalPeerMktCapB.toFixed(1)}B)`,
                ),
                text("exhibitTitle", "Peer Group Equity Value Weight"),
              ]),
              subtitle: text(
                "exhibitSub",
                `MGS (${fmtPrice(subjectPeer.marketCapB, 1)}B, ${fmtPct((subjectPeer.marketCapB / totalPeerMktCapB) * 100)}) highlighted in crimson.`,
              ),
              body: chart(
                treemap({
                  valueFmt: "${:.1f}B",
                  percentFmt: "{:.1%}",
                  tileLabels: "nameValueAndPercent",
                  legendLoc: "none",
                  items: PEER_COMPS.map((p) =>
                    treemapItem(EDITORIAL_PEER_LABEL[p.ticker] ?? p.ticker, p.marketCapB, {
                      color: EDITORIAL_PEER_COLOR[p.ticker] ?? "ruleMid",
                    }),
                  ),
                }),
                { id: "p4-chart-peer-treemap", label: "p4-chart-peer-treemap" },
              ),
              source: text(
                "caption",
                `Six-company grid storage & controls cohort from Table 2 ($2.4B–$9.1B range).`,
              ),
              gap: 3.5,
              headerGap: 1.5,
              id: "p4-exhibit-peer-treemap",
              label: "p4-exhibit-peer-treemap",
            }),
          ),
        ]),
      ),

      hRule({ weight: 0.5, color: "ruleMid" }),

      // Lower KPI strip + concise 2-column synthesis prose
      flex(
        1,
        stack({ gap: 7, align: "stretch", label: "p4-synthesis-stack" }, [
          grid({ cols: 3, gap: 7, align: "stretch", valign: "stretch" }, [
            box(
              {
                fill: "parchment",
                stroke: { top: { weight: 1.4, color: "navy" } },
                padding: [5, 7],
              },
              stack({ gap: 1 }, [
                text("caption", "DIRECT COGS WEIGHT"),
                text("tileValue", fmtPct((totalCogsFy26M / revFy26) * 100)),
                text(
                  "caption",
                  `${fmtDollarM(totalCogsFy26M)} (${fmtDollarM(segCogsFy26M[0] ?? 0)} LFP)`,
                ),
              ]),
            ),
            box(
              {
                fill: "parchment",
                stroke: { top: { weight: 1.4, color: "teal" } },
                padding: [5, 7],
              },
              stack({ gap: 1 }, [
                text("caption", "NORTH AMERICA SHARE"),
                text("tileValue", fmtPct(REGIONAL_MIX_FY26E[0].sharePct), { color: "teal" }),
                text(
                  "caption",
                  `${fmtDollarM(REGIONAL_MIX_FY26E[0].revM)} · ${REGIONAL_MIX_FY26E[0].backlogGwh.toFixed(1)} GWh`,
                ),
              ]),
            ),
            box(
              {
                fill: "parchment",
                stroke: { top: { weight: 1.4, color: "oxblood" } },
                padding: [5, 7],
              },
              stack({ gap: 1 }, [
                text("caption", "MGS PEER CAP SHARE"),
                text("tileValue", fmtPct((subjectPeer.marketCapB / totalPeerMktCapB) * 100), {
                  color: "oxblood",
                }),
                text(
                  "caption",
                  `$${subjectPeer.marketCapB.toFixed(1)}B of $${totalPeerMktCapB.toFixed(1)}B pool`,
                ),
              ]),
            ),
          ]),
          row({ gap: 0, valign: "stretch" }, [
            flex(
              1,
              box(
                { padding: { top: 0, right: 12, bottom: 0, left: 0 }, align: "stretch" },
                stack({ gap: 2.5 }, [
                  text("kickerNavy", "SECTION IV  ·  COST & MARKET CONCENTRATION"),
                  text("proseCompact", [
                    strong("Hardware cost anchor vs. software leverage: "),
                    `Storage LFP COGS (${fmtDollarM(segCogsFy26M[0] ?? 0)}) accounts for ${fmtPct(((segCogsFy26M[0] ?? 0) / totalCogsFy26M) * 100)} of direct costs, whereas GridOS requires just ${fmtDollarM(segCogsFy26M[2] ?? 0)} in COGS. Geographically, ERCOT (${fmtDollarM(ISO_MARKETS_FY26E[0].revM)}) and CAISO (${fmtDollarM(ISO_MARKETS_FY26E[1].revM)}) anchor North America's 58% share while ENTSO-E leads European expansion.`,
                  ]),
                ]),
              ),
            ),
            flex(
              1,
              box(
                {
                  padding: { top: 0, right: 0, bottom: 0, left: 12 },
                  stroke: { left: { weight: 0.45, color: "ruleMid" } },
                  align: "stretch",
                },
                stack({ gap: 2.5 }, [
                  text("kickerNavy", "PEER SCALE & RE-RATING HEADROOM"),
                  text("proseCompact", [
                    strong("Mid-cap valuation asymmetry: "),
                    `At $${subjectPeer.marketCapB.toFixed(1)}B equity value (${fmtPct((subjectPeer.marketCapB / totalPeerMktCapB) * 100)} of the 6-peer pool), Meridian represents less than half of Helion ($9.1B) despite sector-leading ${fmtPct(subjectPeer.revGrowthFy26e)} growth and ${fmtPct(subjectPeer.ebitdaMarginFy26e)} EBITDA margin—leaving substantial multiple expansion runway toward our ${fmtPrice(COMPANY.targetPrice12m, 0)} target.`,
                  ]),
                ]),
              ),
            ),
          ]),
          spring(1),
        ]),
      ),

      runningFooter(
        `${COMPANY.author}  ·  ${COMPANY.memoId}  ·  Continued on Page 5 (Platform Architecture, Value Chain & Disclosures).`,
      ),
    ]),
  ),
);

// ── Page 5: Platform Architecture, Value-Chain Schematic & Disclosures ───────
const platformStackRows: TableRowSpec[] = [
  tableRow([
    tableCell(strong("GridOS Software"), { color: "teal" }),
    fmtDollarM(SEGMENTS[2].fy26e),
    fmtPct(SEGMENTS[2].grossMarginFy26e),
    "92% attach · 128% NDR · 5-min LMP bidding & 250 ms TLS hub",
  ]),
  tableRow([
    tableCell(strong("Power Elec. (SiC)"), { color: "navy" }),
    fmtDollarM(SEGMENTS[1].fy26e),
    fmtPct(SEGMENTS[1].grossMarginFy26e),
    "98.7% peak eff. · 4.2 MVA inverters · <8 ms synthetic inertia",
  ]),
  tableRow([
    tableCell(strong("Storage (LFP)"), { color: "navy" }),
    fmtDollarM(SEGMENTS[0].fy26e),
    fmtPct(SEGMENTS[0].grossMarginFy26e),
    "5.0 MWh liquid-cooled blocks · cell pass-through clauses",
  ]),
  tableRow([
    tableCell(strong("Lifecycle O&M"), { color: "slateBlue" }),
    fmtDollarM(SEGMENTS[3].fy26e),
    fmtPct(SEGMENTS[3].grossMarginFy26e),
    "7.4-yr avg SLA · cell SoH digital twin & warranty coverage",
  ]),
];

const page5 = page(
  {
    id: "p5",
    size: pageSize("Letter"),
    fill: "paper",
    bookmark: "Page 5 — Platform Architecture & Disclosures",
  },
  box(
    {
      padding: [26, 32, 22, 32],
      align: "stretch",
      valign: "stretch",
      label: "p5-frame",
    },
    stack({ gap: 7, align: "stretch", label: "p5-root-stack" }, [
      // Running header
      stack({ gap: 4, align: "stretch", label: "p5-header" }, [
        row({ justify: "space-between", valign: "center" }, [
          text("mastheadPub", `${COMPANY.name.toUpperCase()}  (${COMPANY.ticker})`),
          text(
            "meta",
            `PLATFORM ARCHITECTURE, VALUE CHAIN & DISCLOSURES  ·  ${COMPANY.memoId}  ·  ${COMPANY.date.toUpperCase()}`,
            { align: "end" },
          ),
        ]),
        hRule({ weight: 1.0, color: "navy" }),
      ]),

      // Top 2-column institutional synthesis + stack table (Vanke Page 2 layout)
      row({ gap: 12, valign: "stretch", label: "p5-top-band" }, [
        flex(
          1.16,
          stack({ id: "p5-stack-section", gap: 4.5, align: "stretch" }, [
            text("kickerNavy", "SECTION V  ·  INTEGRATED PLATFORM ARCHITECTURE"),
            text("proseCompact", [
              `Meridian vertically integrates LFP storage enclosures, SiC grid-forming inverters, and GridOS cloud telemetry across ${COMPANY.deployedSites} utility sites (${fmtPct(COMPANY.availabilityPct)} uptime). Hardware delivers $${fmtInt(ANNUAL.hardwareSubtotal[idxFy26])}M scale while `,
              span(
                { id: "p5-gm-lift" },
                `software and O&M lift blended FY\u00A02026E gross margin to ${fmtPct(gmFy26Pct)}`,
              ),
              `.`,
            ]),
            table({
              id: "p5-stack-table",
              tableStyle: "pnlCompact",
              label: "p5-stack-table",
              columns: [
                tableColumn(fr(1.15), { align: "start", textStyle: "tblLabel" }),
                tableColumn(pt(38), { align: "end" }),
                tableColumn(pt(34), { align: "end" }),
                tableColumn(fr(2.2), { align: "start", textStyle: "tblLabel" }),
              ],
              headers: [
                tableHeaderRow(["Platform Layer", "FY26E", "GM %", "Technical & Commercial Role"]),
              ],
              rows: platformStackRows,
            }),
          ]),
        ),
        vRule({ weight: 0.5, color: "ruleMid" }),
        flex(
          0.84,
          stack({ gap: 4.5, align: "stretch" }, [
            text("kicker", "SOFTWARE FLYWHEEL & EXECUTION BOUNDARIES"),
            text(
              "proseCompact",
              `Sub-8\u00A0ms autonomous droop control satisfies ERCOT and ENTSO-E synthetic inertia mandates, creating an architectural pull-through for GridOS (92% attach on new shipments, ${COMPANY.gridOsNdrPct}% NDR, 7.4-year average contract duration). Closed-loop 250\u00A0ms TLS telemetry feeds both 5-minute LMP bidding and cell state-of-health warranty modeling.`,
            ),
            text(
              "proseCompact",
              `Execution guardrails center on cell sourcing and interconnection timing: Houston and Rotterdam lines operate at 84% utilization with LFP pass-through clauses protecting unit gross dollars, while a third domestic cell supplier qualifies in Q2\u00A02027 to diversify top-two 64% concentration. Base underwriting models domestic credits expiring post-FY\u00A02029 and retains ${fmtDollarM(COMPANY.netCashM)} net cash.`,
            ),
          ]),
        ),
      ]),

      hRule({ weight: 0.5, color: "ruleMid" }),

      // Hero portrait architecture & value-chain schematic (Vanke Page 2 centerpiece)
      exhibit({
        gap: 3.5,
        headerGap: 1.5,
        bodySize: { type: "auto" },
        title: stack({ gap: 1, align: "stretch" }, [
          text(
            "kickerNavy",
            "EXHIBIT 10  ·  PLATFORM ARCHITECTURE, TELEMETRY LOOP & CASH-FLOW MAP",
          ),
          text(
            "exhibitTitle",
            `Four-Layer Supply, Edge Control, GridOS Loop & FY 2026E Value-Conversion Schematic (${fmtDollarM(revFy26)} → ${fmtDollarM(fcfFy26)} FCF)`,
          ),
        ]),
        subtitle: text(
          "exhibitSub",
          "End-to-end vector schematic mapping power/control flow, GridOS telemetry loop, recurring attach, and supply/queue constraints (all figures USD, FY26E model basis).",
        ),
        body: box(
          {
            height: 382,
            align: "stretch",
            valign: "stretch",
            stroke: { weight: 0.45, color: "ruleLight" },
            fill: "paper",
            label: "p5-diagram-wrapper",
          },
          buildMeridianPortraitDiagram(),
        ),
        source: text(
          "caption",
          `Source: ${COMPANY.name} technical briefings and ${COMPANY.author} FY\u00A02026E model.`,
        ),
        id: "p5-exhibit-architecture",
        label: "p5-exhibit-architecture",
      }),

      spring(1),

      // Editorial disclosure & contact strip (sharp top/bottom rules, zero side borders)
      box(
        {
          fill: "parchment",
          stroke: {
            top: { weight: 1.0, color: "navy" },
            bottom: { weight: 0.45, color: "ruleMid" },
          },
          padding: [6, 9],
          label: "p5-disclosure-box",
        },
        stack({ gap: 3, align: "stretch" }, [
          row({ justify: "space-between", valign: "center" }, [
            text("metaBold", "IMPORTANT DISCLOSURES & ANALYST CONTACT", { color: "navy" }),
            text(
              "caption",
              [
                link(COMPANY.contactUrl, "Research Portal"),
                "  ·  ",
                link(`mailto:${COMPANY.contactEmail}`, COMPANY.contactEmail),
                "  ·  ",
                link("#p1", "Page 1 ↑"),
                "  ·  ",
                link("#p2", "Page 2 ↑"),
                "  ·  ",
                link("#p3", "Page 3 ↑"),
                "  ·  ",
                link("#p4", "Page 4 ↑"),
              ],
              { align: "end" },
            ),
          ]),
          text("caption", DISCLAIMER_TEXT),
        ]),
      ),

      runningFooter(
        `${COMPANY.author}  ·  ${COMPANY.memoId}  ·  All dollar figures in USD millions unless otherwise stated.`,
      ),
    ]),
  ),
);

const spec = document({
  metadata: {
    title: `${COMPANY.name} (${COMPANY.ticker}) — Equity Research Tearsheet`,
    author: COMPANY.analyst,
    subject: `${COMPANY.sector} — ${COMPANY.memoId}`,
    keywords: ["Meridian Grid Systems", "MGS", "Grid Storage", "Equity Research"],
  },
  defaultPageSize: pageSize("Letter"),
  themes: {
    editorial: editorialTheme,
  },
  defaultTheme: "editorial",
  pages: [page1, page2, page3, page4, page5],
});

const doc: BuiltDocument = builtDocument({
  spec,
  assets: {
    markDark: assetFile("assets/meridian-mark-dark.svg"),
    inverterModule: assetFile("assets/inverter-module.jpg"),
  },
});

export default doc;
