import {
  areaSeries,
  assetFile,
  barSeries,
  box,
  bridgeDelta,
  bridgeTotal,
  bubble,
  bubbleSeries,
  builtDocument,
  callout,
  categoryBand,
  categoryLine,
  chart,
  dashedBorder,
  document,
  donut,
  doubleBorder,
  emph,
  extendTheme,
  flex,
  footballField,
  footballFieldRange,
  fr,
  grid,
  gridItem,
  groupedBars,
  groupedHorizontalBars,
  groupedTreemap,
  growthArrow,
  horizontalBars,
  hRule,
  image,
  layer,
  layerItem,
  linearGradient,
  lineOverlay,
  lineSeries,
  link,
  multiScenarioLines,
  page,
  pageRef,
  pie,
  pieSlice,
  pointMarker,
  pt,
  referenceLine,
  row,
  sankey,
  sankeyLink,
  sankeyNode,
  sankeyStage,
  scatter,
  scatterSeries,
  solidBorder,
  span,
  spring,
  stack,
  stackedArea,
  stackedHorizontalBars,
  stackedTimelineBars,
  strong,
  sup,
  table,
  tableCell,
  tableColumn,
  tableHeaderRow,
  tableRow,
  text,
  timelineBars,
  treemap,
  treemapGroup,
  treemapItem,
  valueBand,
  varianceBridge,
  vRule,
  vSpacer,
  xBand,
  xReferenceLine,
  xyCallout,
  xyPointMarker,
  yBand,
  yReferenceLine,
} from "f10-engine";
import type { BuiltDocument, NodeSpec, TableRowSpec, TextStylePatch } from "f10-engine";
import {
  ANNUAL,
  ANNUAL_CASH_FLOW,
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
  VALUATION_RANGES,
  formatScheduleCell,
} from "./data.ts";
import {
  FORMAT_METRICS,
  bulletList,
  exhibitCard,
  heroBlock,
  kpiCard,
  panel,
  slidePage,
  takeawayBox,
  twoColPanels,
} from "./layout.ts";
import { DECK_DARK_THEME, DECK_LIGHT_THEME } from "./themes.ts";

// ── 派生指标（单一数据源：data.ts） ──────────────────────────────────────────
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
const revFy27 = ANNUAL.revenue[idxFy27];
const revFy28 = ANNUAL.revenue[idxFy28];

const revYoyFy26Pct = ((revFy26 - revFy25) / revFy25) * 100;
const revCagr22to28Pct = ((revFy28 / revFy22) ** (1 / 6) - 1) * 100;
const revCagr24to28Pct = ((revFy28 / revFy24) ** (1 / 4) - 1) * 100;

const fcfFy22 = ANNUAL.fcf[idxFy22];
const fcfFy23 = ANNUAL.fcf[1];
const fcfFy24 = ANNUAL.fcf[idxFy24];
const fcfFy25 = ANNUAL.fcf[idxFy25];
const fcfFy26 = ANNUAL.fcf[idxFy26];
const fcfFy28 = ANNUAL.fcf[idxFy28];
const fcfYoyFy26Pct = ((fcfFy26 - fcfFy25) / fcfFy25) * 100;
const fcfMarginFy24Pct = (fcfFy24 / revFy24) * 100;
const fcfMarginFy26Pct = (fcfFy26 / revFy26) * 100;
const fcfMarginFy28Pct = (fcfFy28 / revFy28) * 100;

const gmFy25Pct = (ANNUAL.grossProfit[idxFy25] / revFy25) * 100;
const gmFy26Pct = (ANNUAL.grossProfit[idxFy26] / revFy26) * 100;
const gmFy28Pct = (ANNUAL.grossProfit[idxFy28] / revFy28) * 100;
const gmExpansionBps = Math.round((gmFy26Pct - gmFy25Pct) * 100);

const ebitdaFy25 = ANNUAL.ebitda[idxFy25];
const ebitdaFy26 = ANNUAL.ebitda[idxFy26];
const ebitdaFy28 = ANNUAL.ebitda[idxFy28];
const ebitdaMarginFy25Pct = (ebitdaFy25 / revFy25) * 100;
const ebitdaMarginFy26Pct = (ebitdaFy26 / revFy26) * 100;
const ebitdaMarginFy28Pct = (ebitdaFy28 / revFy28) * 100;

const recShareFy26Pct = (ANNUAL.recurringSubtotal[idxFy26] / revFy26) * 100;
const recShareFy28Pct = (ANNUAL.recurringSubtotal[idxFy28] / revFy28) * 100;
const hwShareFy26Pct = (ANNUAL.hardwareSubtotal[idxFy26] / revFy26) * 100;

const hardwareSegments = SEGMENTS.filter((s) => s.group === "hardware");
const recurringSegments = SEGMENTS.filter((s) => s.group === "recurring");

const hwGmFy26Pct =
  hardwareSegments.reduce((sum, s) => sum + s.fy26e * s.grossMarginFy26e, 0) /
  ANNUAL.hardwareSubtotal[idxFy26];
const recGmFy26Pct =
  recurringSegments.reduce((sum, s) => sum + s.fy26e * s.grossMarginFy26e, 0) /
  ANNUAL.recurringSubtotal[idxFy26];

const subjectPeer = PEER_COMPS.find((p) => p.isSubject === true) ?? PEER_COMPS[0];
const totalRegRevM = REGIONAL_MIX_FY26E.reduce((sum, r) => sum + r.revM, 0);
const totalRegBacklogGwh = REGIONAL_MIX_FY26E.reduce((sum, r) => sum + r.backlogGwh, 0);
const weightedRegYoyPct =
  REGIONAL_MIX_FY26E.reduce((sum, r) => sum + r.revM * r.yoyPct, 0) / totalRegRevM;

const bullSeries = SCENARIOS.series[0];
const bullFy28 = bullSeries.values[idxFy28];
const policySeries = SCENARIOS.series[1];
const baseSeries = SCENARIOS.series[2];
const policyFy28 = policySeries.values[idxFy28];
const baseFy28 = baseSeries.values[idxFy28];
const bearFy28 = SCENARIOS.series[4].values[idxFy28];

const cogsLine = SCHEDULE_LINES[1];
const rdLine = SCHEDULE_LINES[4];
const sgaLine = SCHEDULE_LINES[5];
const capexLine = SCHEDULE_LINES[8];
const capexFy24M = Math.abs(capexLine.fy24);
const capexFy28M = Math.abs(capexLine.fy28e);
const capexRevFy24Pct = (capexFy24M / revFy24) * 100;
const capexRevFy28Pct = (capexFy28M / revFy28) * 100;
const ebitdaMarginLiftBps = Math.round((ebitdaMarginFy26Pct - ebitdaMarginFy25Pct) * 100);
const backlogCoverageX = (COMPANY.backlogB * 1000) / revFy26;

const fy24to28Categories = ANNUAL.categories.slice(idxFy24);
const fy24to28Revenue = ANNUAL.revenue.slice(idxFy24);
const fy24to28SegmentShare = (seg: (typeof SEGMENTS)[number]): readonly number[] =>
  [seg.fy24, seg.fy25, seg.fy26e, seg.fy27e, seg.fy28e].map(
    (rev, i) => Math.round((rev / (fy24to28Revenue[i] ?? 1)) * 100 * 16) / 16,
  );
const gridOsShareFy24to28 = fy24to28SegmentShare(SEGMENTS[2]);
const omShareFy24to28 = fy24to28SegmentShare(SEGMENTS[3]);
const sicShareFy24to28 = fy24to28SegmentShare(SEGMENTS[1]);
const lfpShareFy24to28 = fy24to28Revenue.map(
  (_, i) =>
    100 - (gridOsShareFy24to28[i] ?? 0) - (omShareFy24to28[i] ?? 0) - (sicShareFy24to28[i] ?? 0),
);
const gmPctFy24to28 = [idxFy24, idxFy25, idxFy26, idxFy27, idxFy28].map(
  (i) => ((ANNUAL.grossProfit[i] ?? 0) / (ANNUAL.revenue[i] ?? 1)) * 100,
);
const rdPctFy24to28 = [rdLine.fy24, rdLine.fy25, rdLine.fy26e, rdLine.fy27e, rdLine.fy28e].map(
  (v, i) => (v / (fy24to28Revenue[i] ?? 1)) * 100,
);
const sgaPctFy24to28 = [
  sgaLine.fy24,
  sgaLine.fy25,
  sgaLine.fy26e,
  sgaLine.fy27e,
  sgaLine.fy28e,
].map((v, i) => (v / (fy24to28Revenue[i] ?? 1)) * 100);
const gmFy24Pct = gmPctFy24to28[0] ?? 0;
const opexRatioFy24Pct = Math.abs((rdPctFy24to28[0] ?? 0) + (sgaPctFy24to28[0] ?? 0));
const opexRatioFy28Pct = Math.abs((rdPctFy24to28[4] ?? 0) + (sgaPctFy24to28[4] ?? 0));
const grossMarginRatioAnnual = ANNUAL.revenue.map((rev, i) => (ANNUAL.grossProfit[i] ?? 0) / rev);
const ebitdaMarginRatioFy24to28 = [idxFy24, idxFy25, idxFy26, idxFy27, idxFy28].map(
  (i) => (ANNUAL.ebitda[i] ?? 0) / (ANNUAL.revenue[i] ?? 1),
);
const ebitdaDeltaFy26M = ebitdaFy26 - ebitdaFy25;
const ebitdaDeltaFy26Pct = (ebitdaDeltaFy26M / ebitdaFy25) * 100;
const cogsDeltaFy26M = cogsLine.fy26e - cogsLine.fy25;
const rdDeltaFy26M = rdLine.fy26e - rdLine.fy25;
const sgaDeltaFy26M = sgaLine.fy26e - sgaLine.fy25;
const revDeltaFy26M = revFy26 - revFy25;
const gridOsRatioFy24to28 = gridOsShareFy24to28.map((pct) => pct / 100);
const omRatioFy24to28 = omShareFy24to28.map((pct) => pct / 100);
const sicRatioFy24to28 = sicShareFy24to28.map((pct) => pct / 100);
const lfpRatioFy24to28 = lfpShareFy24to28.map((pct) => pct / 100);
const segGpFy26M = SEGMENTS.map((s) => Math.round((s.fy26e * s.grossMarginFy26e) / 100));
const segCogsFy26M = SEGMENTS.map((s, i) => s.fy26e - (segGpFy26M[i] ?? 0));
const totalGpFy26M = segGpFy26M.reduce((sum, v) => sum + v, 0);
const totalCogsFy26M = Math.abs(cogsLine.fy26e);
const rdFy26M = Math.abs(rdLine.fy26e);
const sgaFy26M = Math.abs(sgaLine.fy26e);
const capexFy26M = Math.abs(capexLine.fy26e);
const taxWcFy26M = Math.abs(FY26E_TAX_AND_WC_M);
const recGpFy26M = (segGpFy26M[2] ?? 0) + (segGpFy26M[3] ?? 0);
const recGpShareFy26Pct = (recGpFy26M / totalGpFy26M) * 100;
const gridOsRevShareFy26Pct = (SEGMENTS[2].fy26e / revFy26) * 100;
const gridOsGpShareFy26Pct = ((segGpFy26M[2] ?? 0) / totalGpFy26M) * 100;
const opexFy26M = rdFy26M + sgaFy26M;
const totalIsoBacklogGwh = ISO_MARKETS_FY26E.reduce((sum, m) => sum + m.backlogGwh, 0);
const naTopTwoBacklogGwh =
  (ISO_MARKETS_FY26E[0]?.backlogGwh ?? 0) + (ISO_MARKETS_FY26E[1]?.backlogGwh ?? 0);
const ISO_REGION_COLORS: Readonly<Record<(typeof ISO_MARKETS_FY26E)[number]["code"], string>> = {
  ERCOT: "series1",
  CAISO: "secondary",
  PJM: "series2",
  "ENTSO-E": "forecast",
  "National Grid": "positive",
  "NEM (澳洲)": "warning",
  "JEPX (日本)": "series3",
};

const peersByEvEbitda = [...PEER_COMPS].toSorted((a, b) => b.evEbitdaFy26e - a.evEbitdaFy26e);
const mgsEvEbitdaIdx = peersByEvEbitda.findIndex((p) => p.isSubject === true);
const medianPeerEvIdx = peersByEvEbitda.findIndex((p) => p.ticker === "FLNC");

const peersByRevGrowth = [...PEER_COMPS].toSorted((a, b) => b.revGrowthFy26e - a.revGrowthFy26e);
const mgsRevGrowthIdx = peersByRevGrowth.findIndex((p) => p.isSubject === true);
const softwareLedPeers = PEER_COMPS.filter(
  (p) => p.isSubject !== true && p.recurringSharePct >= 18,
);
const hardwarePeers = PEER_COMPS.filter((p) => p.isSubject !== true && p.recurringSharePct < 18);
const impliedEvAtPtM = COMPANY.targetPrice12m * COMPANY.dilutedSharesM - COMPANY.netCashM;
const impliedEvEbitdaAtPt = impliedEvAtPtM / ebitdaFy26;
const shortPeerLabel = (p: (typeof PEER_COMPS)[number]): string =>
  `${p.company.split(" ")[0] ?? p.ticker} (${p.ticker})`;

const fmtInt = (n: number): string => Math.round(n).toLocaleString("en-US");
const fmtDollarM = (n: number): string => (n < 0 ? `-$${fmtInt(Math.abs(n))}M` : `$${fmtInt(n)}M`);
const fmtDollarMCell = (n: number, withSymbol = false): string =>
  withSymbol ? `$${fmtInt(n)}` : fmtInt(n);
const fmtPrice = (n: number, decimals = 2): string => `$${n.toFixed(decimals)}`;
const fmtPct = (n: number, decimals = 1): string => `${n.toFixed(decimals)}%`;
const fmtSignedPct = (n: number, decimals = 1): string =>
  `${n >= 0 ? "+" : ""}${n.toFixed(decimals)}%`;

// ── 主题（基于本地 16:9 中文浅色/深色主题扩展封面与附表样式） ──────────────────
const sharedCardTextStyles: Readonly<Record<string, TextStylePatch>> = {
  monoSmall: {
    fontRole: "mono",
    size: 7.2,
    weight: 400,
    leading: 10.6,
    color: "muted",
    tnum: true,
  },
  cardKicker: {
    fontRole: "sans",
    size: 7.4,
    weight: 700,
    leading: 9.8,
    color: "secondary",
    letterSpacing: 0.5,
  },
  cardMetric: {
    fontRole: "sans",
    size: 13.8,
    weight: 700,
    leading: 17,
    color: "primary",
    tnum: true,
  },
  cardBody: {
    fontRole: "sans",
    size: 8.2,
    weight: 400,
    leading: 12.2,
    color: "body",
    tnum: true,
    strongWeight: 700,
  },
};

const lightTheme = extendTheme(DECK_LIGHT_THEME, {
  colors: {
    accentTint: "#EBF2F8",
    forecastTint: "#EEF6F5",
    gradStart: "#D7E8F7",
    gradEnd: "#E6F4F1",
    coverTeal: "#3FB6A8",
    coverSky: "#7CB7EE",
  },
  textStyles: {
    coverSerifTitle: {
      fontRole: "serif",
      size: 35,
      weight: 700,
      leading: 44,
      color: "#FFFFFF",
      letterSpacing: 0.2,
      strongWeight: 700,
    },
    coverSerifSubtitle: {
      extends: "coverSerifTitle",
      size: 13.0,
      weight: 400,
      leading: 20.5,
      color: "#DCE7F3",
      letterSpacing: null,
      strongWeight: null,
    },
    coverKicker: {
      extends: "cardKicker",
      size: 8.4,
      leading: 11.2,
      color: "#7CB7EE",
      letterSpacing: 1.0,
    },
    coverBadge: {
      extends: "cardKicker",
      size: 7.6,
      weight: 700,
      leading: 10.2,
      color: "#061422",
      letterSpacing: 0.4,
      tnum: true,
    },
    coverMetaLabel: {
      extends: "monoSmall",
      size: 7.0,
      leading: 9.6,
      color: "#9EB7D0",
      letterSpacing: 0.4,
      tnum: null,
    },
    coverMetaValue: {
      extends: "cardMetric",
      size: 9.8,
      leading: 13.2,
      color: "#FFFFFF",
    },
    ...sharedCardTextStyles,
    captionBadge: {
      extends: "coverBadge",
      size: 7.0,
      leading: 9.5,
      color: "#FFFFFF",
      letterSpacing: 0.3,
    },
    tblSeg: {
      extends: "cardBody",
      size: 8.0,
      leading: 11.2,
      color: "ink",
    },
    tblSegHeader: {
      extends: "tblSeg",
      size: 7.7,
      weight: 700,
      leading: 10.6,
      color: "primary",
      strongWeight: null,
    },
    tblSegSection: {
      extends: "tblSegHeader",
      letterSpacing: 0.25,
    },
    tblSegSub: {
      extends: "tblSeg",
      weight: 700,
      strongWeight: null,
    },
    tblSegTotal: {
      extends: "tblSegSub",
      size: 8.2,
      weight: 700,
      leading: 11.5,
    },
    tblSched: {
      extends: "tblSeg",
      size: 7.6,
      leading: 10.2,
    },
    tblSchedHeader: {
      extends: "tblSegHeader",
      size: 7.5,
      leading: 10.0,
    },
    tblSchedSection: {
      extends: "tblSchedHeader",
      size: 7.3,
      leading: 9.8,
      letterSpacing: 0.3,
    },
    tblSchedSub: {
      extends: "tblSched",
      weight: 700,
      strongWeight: null,
    },
    tblSchedTotal: {
      extends: "tblSchedSub",
      size: 7.8,
      weight: 700,
      leading: 10.6,
    },
  },
  tableStyles: {
    regular: {
      cellPadding: [4.6, 4.5],
      headerPadding: [4.0, 4.5],
      textStyle: "tblSeg",
      headerTextStyle: "tblSegHeader",
      sectionTextStyle: "tblSegSection",
      subtotalTextStyle: "tblSegSub",
      totalTextStyle: "tblSegTotal",
      valign: "center",
      headerFill: "surface",
      stripeFill: "cardFill",
      sectionFill: "accentTint",
      subtotalFill: "surface",
      totalFill: "accentTint",
      topRule: solidBorder(1.1, "primary"),
      bottomRule: doubleBorder(0.7, 1.5, "primary"),
      headerRowRule: dashedBorder(0.5, "borderStrong"),
      headerBottom: solidBorder(0.75, "primary"),
      rowRule: solidBorder(0.35, "borderLight"),
      sectionTop: solidBorder(0.55, "borderStrong"),
      sectionBottom: solidBorder(0.45, "borderStrong"),
      subtotalTop: dashedBorder(0.6, "secondary"),
      subtotalBottom: solidBorder(0.45, "borderStrong"),
      totalTop: solidBorder(0.8, "primary"),
      colRule: solidBorder(0.35, "borderLight"),
    },
    schedule: {
      extends: "regular",
      cellPadding: [3.1, 4.5],
      headerPadding: [3.6, 4.5],
      textStyle: "tblSched",
      headerTextStyle: "tblSchedHeader",
      sectionTextStyle: "tblSchedSection",
      subtotalTextStyle: "tblSchedSub",
      totalTextStyle: "tblSchedTotal",
      rowRule: solidBorder(0.3, "borderLight"),
      sectionBottom: solidBorder(0.4, "borderStrong"),
      subtotalTop: dashedBorder(0.55, "borderStrong"),
      subtotalBottom: solidBorder(0.4, "borderLight"),
      totalTop: solidBorder(0.75, "primary"),
    },
  },
});

const darkTheme = extendTheme(DECK_DARK_THEME, {
  colors: {
    accentTint: "#1E2E3F",
    forecastTint: "#183330",
    gradStart: "#1F354D",
    gradEnd: "#193A36",
  },
  textStyles: {
    ...sharedCardTextStyles,
    darkListTiny: {
      extends: "cardBody",
      size: 7.4,
      leading: 10.6,
      color: "lead",
    },
    tblDark: {
      extends: "cardBody",
      size: 7.6,
      leading: 10.6,
      color: "ink",
    },
    tblDarkHeader: {
      extends: "tblDark",
      size: 7.2,
      weight: 700,
      leading: 9.6,
      color: "primary",
      strongWeight: null,
    },
    tblDarkSub: {
      extends: "tblDark",
      weight: 700,
      strongWeight: null,
    },
  },
  tableStyles: {
    scenarioTable: {
      cellPadding: [2.2, 4.5],
      headerPadding: [2.6, 4.5],
      textStyle: "tblDark",
      headerTextStyle: "tblDarkHeader",
      subtotalTextStyle: "tblDarkSub",
      valign: "center",
      headerFill: "surface",
      stripeFill: "cardFill",
      topRule: solidBorder(0.9, "primary"),
      bottomRule: doubleBorder(0.6, 1.2, "primary"),
      headerBottom: solidBorder(0.6, "primary"),
      rowRule: solidBorder(0.35, "borderLight"),
      colRule: solidBorder(0.35, "borderLight"),
    },
  },
});

// ── 共享页眉/页脚与目录辅助函数 ──────────────────────────────────────────────
const deckTop = (sectionLabel: string) => ({
  left: { kind: "tracker" as const, text: sectionLabel },
  right: `${COMPANY.ticker} | ${COMPANY.rating}`,
});

const deckFooter = (cite: string, note?: string) => ({
  kind: "footer" as const,
  ...(note !== undefined ? { note } : {}),
  cite,
  pageNumber: "pageOfTotal" as const,
});

const statRow = (label: string, value: string, valueColor = "ink"): NodeSpec =>
  row({ justify: "space-between", valign: "center", gap: 6 }, [
    text("monoSmall", label),
    text("cardBody", strong(value), { color: valueColor, align: "end" }),
  ]);

interface TocEntry {
  readonly number: string;
  readonly title: string;
  readonly target: string;
}

const buildToc = (entries: readonly TocEntry[]): NodeSpec => {
  const half = Math.ceil(entries.length / 2);
  const renderCol = (colEntries: readonly TocEntry[]): NodeSpec =>
    stack({ align: "stretch" }, [
      box(
        {
          padding: { top: 0, right: 4.5, bottom: 4.5, left: 4.5 },
          stroke: { bottom: { weight: 1.5, color: "primary" } },
          align: "stretch",
        },
        row({ gap: 10.5, valign: "end" }, [
          box({ width: 36 }, text("tocHeader", "编号")),
          flex(1, text("tocHeader", "章节")),
          text("tocHeader", "页码", { align: "end" }),
        ]),
      ),
      ...colEntries.map((entry, idx) => {
        const href = `#${entry.target}`;
        const isLast = idx === colEntries.length - 1;
        return box(
          {
            padding: [6.5, 4.5],
            stroke: {
              bottom: isLast
                ? { weight: 1.2, color: "primary" }
                : { weight: 0.5, color: "borderLight" },
            },
            align: "stretch",
          },
          row({ gap: 10.5, valign: "center" }, [
            box({ width: 36 }, text("tocNum", entry.number)),
            flex(1, text("tocBody", [link(href, entry.title)])),
            text("tocPage", [link(href, [pageRef(entry.target)])], { align: "end" }),
          ]),
        );
      }),
    ]);

  return box(
    {
      padding: { top: 3, right: 0, bottom: 0, left: 0 },
      align: "stretch",
      valign: "start",
      label: "main-toc",
    },
    row({ gap: 18, valign: "start" }, [
      flex(1, renderCol(entries.slice(0, half))),
      flex(1, renderCol(entries.slice(half))),
    ]),
  );
};

// ── 第 1 页：封面（全出血 layer 叠加） ───────────────────────────────────────
const coverPage = page(
  {
    id: "cover",
    pageNumber: "i",
    bookmark: "封面",
    fill: "#061422",
  },
  layer({ label: "cover-layer" }, [
    layerItem(
      { align: "stretch", valign: "stretch" },
      image("coverSubstation", { fit: "cover", label: "cover-bg-photo" }),
    ),
    layerItem(
      { align: "stretch", valign: "stretch" },
      box({
        label: "cover-scrim",
        fill: linearGradient({
          start: { x: 0.0, y: 1.0 },
          end: { x: 0.92, y: 0.08 },
          stops: [
            { offset: 0.0, color: "#050F1AF5" },
            { offset: 0.42, color: "#071626DE" },
            { offset: 0.72, color: "#091B2E78" },
            { offset: 1.0, color: "#091B2E26" },
          ],
        }),
      }),
    ),
    layerItem(
      { align: "stretch", valign: "start", inset: [28, 36, 0, 36] },
      row({ justify: "space-between", valign: "center" }, [
        image("markLight", { height: 35, label: "cover-logo" }),
        row({ gap: 8, valign: "center" }, [
          box(
            {
              fill: "#3FB6A8",
              padding: [4, 9],
              radius: 2,
              label: "cover-rating-pill",
            },
            text(
              "coverBadge",
              `${COMPANY.rating}  |  目标价 ${fmtPrice(COMPANY.targetPrice12m, 0)}`,
            ),
          ),
          box(
            {
              fill: "#071626CC",
              stroke: { weight: 0.6, color: "#7CB7EE80" },
              padding: [4, 9],
              radius: 2,
            },
            text("coverMetaLabel", COMPANY.memoId, { color: "#DCE7F3" }),
          ),
        ]),
      ]),
    ),
    layerItem(
      { align: "stretch", valign: "end", inset: [0, 36, 30, 36] },
      stack({ gap: 14, align: "stretch", label: "cover-copy-stack" }, [
        box(
          { maxWidth: 660, label: "cover-headline-box" },
          stack({ gap: 10, align: "start" }, [
            text("coverKicker", "权益投资委员会备忘录"),
            box({ width: 54, height: 2.5, fill: "#3FB6A8" }),
            text("coverSerifTitle", `${COMPANY.name}\n构网型储能的规模化拐点`),
            text(
              "coverSerifSubtitle",
              `高搭载率软件赋能型公用事业储能推动 FY26E 营收增至 ${fmtDollarM(revFy26)}（同比 ${fmtSignedPct(revYoyFy26Pct)}），\n正式开启内生现金流周期；12个月目标价 ${fmtPrice(COMPANY.targetPrice12m)}（上行空间 ${fmtSignedPct(COMPANY.targetUpsidePct)}）。`,
            ),
          ]),
        ),
        vSpacer(8),
        box(
          {
            fill: "#061321D9",
            stroke: {
              top: { weight: 0.9, color: "#3FB6A8" },
              right: { weight: 0.4, color: "#7CB7EE40" },
              bottom: { weight: 0.4, color: "#7CB7EE40" },
              left: { weight: 0.4, color: "#7CB7EE40" },
            },
            padding: [11, 18],
            label: "cover-meta-strip",
          },
          row({ justify: "space-between", valign: "stretch", gap: 18 }, [
            stack({ gap: 2 }, [
              text("coverMetaLabel", "股票代码"),
              text("coverMetaValue", COMPANY.ticker),
            ]),
            vRule({ weight: 0.5, color: "#7CB7EE40" }),
            stack({ gap: 2 }, [
              text("coverMetaLabel", "评级 / 现价"),
              text("coverMetaValue", `${COMPANY.rating} (${fmtPrice(COMPANY.spotPrice)})`),
            ]),
            vRule({ weight: 0.5, color: "#7CB7EE40" }),
            stack({ gap: 2 }, [
              text("coverMetaLabel", "12个月目标价 / 空间"),
              text(
                "coverMetaValue",
                `${fmtPrice(COMPANY.targetPrice12m)} (${fmtSignedPct(COMPANY.targetUpsidePct)})`,
              ),
            ]),
            vRule({ weight: 0.5, color: "#7CB7EE40" }),
            stack({ gap: 2 }, [
              text("coverMetaLabel", "报告日期"),
              text("coverMetaValue", COMPANY.date),
            ]),
            vRule({ weight: 0.5, color: "#7CB7EE40" }),
            stack({ gap: 2 }, [
              text("coverMetaLabel", "备忘录编号"),
              text("coverMetaValue", COMPANY.memoId),
            ]),
            vRule({ weight: 0.5, color: "#7CB7EE40" }),
            stack({ gap: 2 }, [
              text("coverMetaLabel", "研究机构"),
              text("coverMetaValue", COMPANY.author),
            ]),
          ]),
        ),
      ]),
    ),
  ]),
);

// ── 第 2 页：目录 ────────────────────────────────────────────────────────────
const tocPage = slidePage(
  "16:9",
  {
    id: "toc",
    pageNumber: "ii",
    bookmark: "目录",
    top: {
      left: { kind: "branding", title: COMPANY.name, subtitle: "投资委员会备忘录" },
      right: COMPANY.memoId,
    },
    bottom: {
      kind: "footer",
      note: `财务预测口径截至 ${COMPANY.date}，除另有说明外均以美元计价。`,
      cite: COMPANY.author,
      pageNumber: "page",
    },
    eyebrow: "目录",
    title: "投委会汇报框架与标的估值速览",
    lead: `${COMPANY.sector} —— ${COMPANY.date}季度承销更新（${COMPANY.ticker}）。`,
  },
  twoColPanels(
    panel(
      {
        dividers: ["right"],
        tag: "内容导航",
        title: "文档章节路线图",
        subtitle: "点击任意章节标题或印刷页码即可直接跳转至对应页面。",
        footer:
          "覆盖 FY22–FY28E 历史数据与模型预测、23 幅财务与运营图表、同业定位矩阵与足球场估值汇总。",
        label: "toc-list-module",
      },
      buildToc([
        { number: "01", title: "投资逻辑概览", target: "sec-exec" },
        { number: "01", title: "执行摘要与核心指标", target: "exec-summary" },
        { number: "02", title: "分部结构与损益附表", target: "sec-financials" },
        { number: "03", title: "营收与现金流轨迹", target: "sec-trajectory" },
        { number: "04", title: "分部结构与利润池", target: "sec-mix-margins" },
        { number: "05", title: "规模扩张与结构演变", target: "sec-revenue-composition" },
        { number: "06", title: "EBITDA 与现金流桥梁", target: "sec-bridges" },
        { number: "07", title: "收入结构与利润率拆解", target: "sec-margin-mix" },
        { number: "08", title: "FY26E 营收与毛利池", target: "sec-profit-pool" },
        { number: "09", title: "分部毛利与现金流向", target: "sec-margin-flow" },
        { number: "10", title: "FY26E 损益至现金流向", target: "sec-pnl-flow" },
        { number: "11", title: "成本分配与在手订单", target: "sec-allocation-map" },
        { number: "12", title: "五情景估值路径", target: "sec-scenarios" },
        { number: "13", title: "同业倍数与经营画像", target: "sec-peers" },
        { number: "14", title: "同业定位与市值矩阵", target: "sec-peer-matrix" },
        { number: "15", title: "足球场估值区间", target: "sec-valuation-range" },
        { number: "16", title: "平台架构与区域运营", target: "sec-architecture" },
        { number: "—", title: "结语与重要信息披露", target: "closing" },
      ]),
    ),
    panel(
      {
        fill: "surface",
        tag: "快速参考",
        title: "证券标的概览",
        subtitle: `${COMPANY.legalName} (${COMPANY.ticker})`,
        footer: `除另有说明外均以美元计价。来源：${COMPANY.author}。`,
        label: "toc-profile-module",
      },
      stack({ gap: 4.2, align: "stretch" }, [
        box(
          {
            fill: "canvas",
            stroke: { weight: 0.6, color: "borderStrong" },
            padding: [8, 11],
            radius: 3,
          },
          row({ justify: "space-between", valign: "center" }, [
            stack({ gap: 1 }, [
              text("cardKicker", "投资评级"),
              text("cardMetric", COMPANY.rating, { color: "positive" }),
            ]),
            stack({ gap: 1, align: "end" }, [
              text("cardKicker", "12个月目标价", { align: "end" }),
              text("cardMetric", fmtPrice(COMPANY.targetPrice12m), { align: "end" }),
            ]),
          ]),
        ),
        statRow("当前现货价", fmtPrice(COMPANY.spotPrice)),
        hRule({ weight: 0.35, color: "borderLight" }),
        statRow(
          "隐含上行空间",
          `+$${COMPANY.targetUpsideDollar.toFixed(2)} (${fmtSignedPct(COMPANY.targetUpsidePct)})`,
          "positive",
        ),
        hRule({ weight: 0.35, color: "borderLight" }),
        statRow("摊薄股本", `${COMPANY.dilutedSharesM.toFixed(1)}M 股`),
        hRule({ weight: 0.35, color: "borderLight" }),
        statRow("总市值", fmtDollarM(COMPANY.marketCapM)),
        hRule({ weight: 0.35, color: "borderLight" }),
        statRow("净现金", fmtDollarM(COMPANY.netCashM)),
        hRule({ weight: 0.35, color: "borderLight" }),
        statRow("企业价值 (EV)", fmtDollarM(COMPANY.enterpriseValueM)),
        hRule({ weight: 0.35, color: "borderLight" }),
        statRow("EV / FY26E 营收", `${subjectPeer.evRevFy26e.toFixed(1)}x`),
        hRule({ weight: 0.35, color: "borderLight" }),
        statRow("EV / FY26E EBITDA", `${subjectPeer.evEbitdaFy26e.toFixed(1)}x`),
        hRule({ weight: 0.35, color: "borderLight" }),
        statRow(
          "在手签约订单",
          `$${COMPANY.backlogB.toFixed(1)}B (${COMPANY.backlogGwh.toFixed(1)} GWh)`,
        ),
        hRule({ weight: 0.35, color: "borderLight" }),
        statRow("GridOS ARR / NDR", `${fmtDollarM(COMPANY.gridOsArrM)} / ${COMPANY.gridOsNdrPct}%`),
        hRule({ weight: 0.35, color: "borderLight" }),
        statRow(
          "场站规模 / 可用率",
          `${COMPANY.deployedSites} 座 / ${fmtPct(COMPANY.availabilityPct)}`,
        ),
      ]),
    ),
    { weights: [8, 4], label: "toc-grid" },
  ),
);

// ── 第 3 页：章节分隔页（深色 hero） ─────────────────────────────────────────
const sectionExecPage = slidePage(
  "16:9",
  {
    id: "sec-exec",
    theme: "dark",
    bookmark: "01 投资逻辑",
    top: {
      left: { kind: "tracker", text: "第 01 章  |  投资逻辑" },
      right: COMPANY.ticker,
    },
    bottom: deckFooter(`${COMPANY.author}；公司模型预测`),
  },
  heroBlock("16:9", {
    valign: "optical",
    eyebrow: "投资委员会专题审阅",
    numeral: "01",
    title: "核心投资逻辑与利润率拐点",
    titleScale: "display",
    subtitle: `高搭载率 GridOS 与 SiC 电力电子推动${COMPANY.name}由硬件制造商转型为高现金流电网平台。`,
    meta: [
      { label: "投资评级", value: strong(COMPANY.rating) },
      {
        label: "现价 / 目标价",
        value: `${fmtPrice(COMPANY.spotPrice)} / ${fmtPrice(COMPANY.targetPrice12m)}`,
      },
      {
        label: "FY26E 营业收入",
        value: `${fmtDollarM(revFy26)} (${fmtSignedPct(revYoyFy26Pct)})`,
      },
      {
        label: "在手订单",
        value: `$${COMPANY.backlogB.toFixed(1)}B (同比 +${COMPANY.backlogYoyPct.toFixed(0)}%)`,
      },
    ],
    note: "后续章节：执行摘要 KPI 矩阵、分部损益附表、财务与运营图表、多情景路径与足球场估值汇总。",
    label: "sec-exec-hero",
  }),
);

// ── 第 4 页：执行摘要（高密度 12x6 网格） ────────────────────────────────────
const execSummaryPage = slidePage(
  "16:9",
  {
    id: "exec-summary",
    bookmark: "执行摘要",
    top: deckTop("01 投资逻辑  |  执行摘要"),
    bottom: deckFooter(
      `${COMPANY.author}预测；FY26E–FY28E 模型口径`,
      "Non-GAAP 数据剔除股权激励费用；电网可用率按近 12 个月滚动统计。",
    ),
    eyebrow: "01  |  执行摘要",
    title: `软件赋能规模扩张释放 +${ebitdaMarginLiftBps} bps EBITDA 杠杆`,
    lead: `$${COMPANY.backlogB.toFixed(1)}B（${COMPANY.backlogGwh.toFixed(1)} GWh）在手签约订单覆盖 FY26E 营收 ${backlogCoverageX.toFixed(1)}x，GridOS 净留存率达 ${COMPANY.gridOsNdrPct}%。`,
    titleBand: "auto",
  },
  stack({ gap: 9, align: "stretch", label: "exec-body-stack" }, [
    flex(
      1,
      grid(
        {
          columns: Array.from({ length: 12 }, () => fr(1)),
          rows: Array.from({ length: 6 }, () => fr(1)),
          align: "stretch",
          valign: "stretch",
          label: "exec-slide-grid",
        },
        [
          gridItem(
            { col: 0, row: 0, colSpan: 3, rowSpan: 2 },
            panel(
              {
                dividers: ["right", "bottom"],
                footer: `FY22–FY28E CAGR：${fmtPct(revCagr22to28Pct)}`,
                label: "kpi-revenue-mod",
              },
              kpiCard({
                label: "FY26E 营业总收入",
                value: fmtDollarM(revFy26),
                delta: `同比 ${fmtSignedPct(revYoyFy26Pct)}`,
                deltaTone: "positive",
                deltaLayout: "inline",
                note: `硬件占比 ${fmtPct(hwShareFy26Pct)} / 经常性 ${fmtPct(recShareFy26Pct)}。`,
                nodeLabel: "kpi-revenue",
              }),
            ),
          ),
          gridItem(
            { col: 3, row: 0, colSpan: 3, rowSpan: 2 },
            panel(
              {
                dividers: ["left", "right", "bottom"],
                footer: `FY28E 经常性收入占比升至 ${fmtPct(recShareFy28Pct)}`,
                label: "kpi-arr-mod",
              },
              kpiCard({
                label: "GridOS 软件 ARR",
                value: fmtDollarM(COMPANY.gridOsArrM),
                delta: `${COMPANY.gridOsNdrPct}% 净金额留存率 (NDR)`,
                deltaTone: "primary",
                deltaLayout: "below",
                note: `分部毛利率 ${fmtPct(SEGMENTS[2].grossMarginFy26e)}。`,
                nodeLabel: "kpi-arr",
              }),
            ),
          ),
          gridItem(
            { col: 6, row: 0, colSpan: 3, rowSpan: 2 },
            panel(
              {
                dividers: ["left", "right", "bottom"],
                footer: `FCF 率：${fmtPct(fcfMarginFy26Pct)}（FY24 ${fmtPct(fcfMarginFy24Pct)}）`,
                label: "kpi-fcf-mod",
              },
              kpiCard({
                label: "FY26E 自由现金流",
                value: fmtDollarM(fcfFy26),
                delta: `同比 ${fmtSignedPct(fcfYoyFy26Pct)}`,
                deltaTone: "positive",
                deltaLayout: "inline",
                note: `已度过 ${fmtDollarM(fcfFy22)} / ${fmtDollarM(fcfFy23)} 扩产高峰。`,
                nodeLabel: "kpi-fcf",
              }),
            ),
          ),
          gridItem(
            { col: 9, row: 0, colSpan: 3, rowSpan: 2 },
            panel(
              {
                dividers: ["left", "bottom"],
                footer: `现价 ${fmtPrice(COMPANY.spotPrice)}  |  EV ${fmtDollarM(COMPANY.enterpriseValueM)}`,
                label: "kpi-target-mod",
              },
              kpiCard({
                label: "12个月目标价",
                value: fmtPrice(COMPANY.targetPrice12m),
                delta: `+\u2060$${COMPANY.targetUpsideDollar.toFixed(2)}/股 (${fmtSignedPct(COMPANY.targetUpsidePct)})`,
                deltaTone: "positive",
                deltaLayout: "below",
                note: `现价对应 ${subjectPeer.evEbitdaFy26e.toFixed(1)}x FY26E EBITDA。`,
                nodeLabel: "kpi-target",
              }),
            ),
          ),

          gridItem(
            { col: 0, row: 2, colSpan: 5, rowSpan: 4 },
            panel(
              {
                dividers: ["top", "right"],
                title: "支撑「增持」评级的三大支柱",
                footer: [sup("1"), " 订单规模 > 50 MWh。", sup("2"), " FY26E 对比 FY25。"],
                label: "exec-thesis-mod",
              },
              bulletList(
                "16:9",
                [
                  {
                    lead: `${THESIS_PILLARS[0].code}  ${THESIS_PILLARS[0].lead}`,
                    body: [THESIS_PILLARS[0].body, sup("1"), emph("（高粘性）")],
                    children: THESIS_PILLARS[0].sub,
                  },
                  {
                    lead: `${THESIS_PILLARS[1].code}  ${THESIS_PILLARS[1].lead}`,
                    body: [THESIS_PILLARS[1].body, sup("2")],
                    children: THESIS_PILLARS[1].sub,
                  },
                  {
                    lead: `${THESIS_PILLARS[2].code}  ${THESIS_PILLARS[2].lead}`,
                    body: THESIS_PILLARS[2].body,
                  },
                ],
                { marker: "square", itemGap: 2.5, label: "thesis-bullets" },
              ),
            ),
          ),

          gridItem(
            { col: 5, row: 2, colSpan: 4, rowSpan: 4 },
            panel(
              {
                dividers: ["left", "top", "right"],
                title: "核心风险与 2027 催化节点",
                footer: `FY28E 情景区间：${fmtPrice(bearFy28, 0)}–${fmtPrice(bullFy28, 0)}/股。`,
                label: "exec-risks-mod",
              },
              stack({ gap: 2.0, align: "stretch" }, [
                text("cardKicker", "承销风险提示"),
                bulletList(
                  "16:9",
                  KEY_RISKS.map((r) => ({
                    lead: r.lead,
                    body: r.body,
                  })),
                  { marker: "dash", itemGap: 1.2, markerColor: "accent", label: "risk-bullets" },
                ),
                hRule({ weight: 0.4, color: "borderLight", style: "dashed" }),
                text("cardKicker", "催化事件顺序"),
                bulletList(
                  "16:9",
                  [
                    "第三家本土 LFP 电芯供应商认证落地（2027年 Q2）",
                    `FY26E 全年营收跨越十亿美元（${fmtDollarM(revFy26)}）`,
                    `FY27E 自由现金流进一步扩张至 ${fmtDollarM(ANNUAL.fcf[idxFy27])}`,
                  ],
                  {
                    marker: "number",
                    itemGap: 1.0,
                    markerColor: "secondary",
                    label: "catalyst-bullets",
                  },
                ),
              ]),
            ),
          ),

          // 浅色页内的局部深色主题卡片（验证词法主题切换与描边隔离）
          gridItem(
            { col: 9, row: 2, colSpan: 3, rowSpan: 4 },
            panel(
              {
                theme: "dark",
                fill: "canvas",
                title: "估值定位与评级",
                footer: `完整 ${PEER_COMPS.length} 家同业对比见第 13–14 章。`,
                label: "exec-dark-callout",
              },
              stack({ gap: 2.5, align: "stretch" }, [
                box(
                  {
                    fill: "accentTint",
                    stroke: { weight: 0.6, color: "secondary" },
                    padding: [5, 8],
                    radius: 3,
                  },
                  stack({ gap: 1 }, [
                    text("cardKicker", "投资建议"),
                    text("cardMetric", `${COMPANY.rating}  @  ${fmtPrice(COMPANY.spotPrice)}`, {
                      color: "positive",
                    }),
                    text(
                      "darkListTiny",
                      `12个月目标价 ${fmtPrice(COMPANY.targetPrice12m)} (+\u2060$${COMPANY.targetUpsideDollar.toFixed(2)}/股)`,
                    ),
                  ]),
                ),
                vSpacer(2),
                statRow("EV / FY26E EBITDA", `${subjectPeer.evEbitdaFy26e.toFixed(1)}x`, "primary"),
                hRule({ weight: 0.35, color: "borderLight" }),
                statRow("同业中位数", `${PEER_MEDIAN.evEbitdaFy26e.toFixed(1)}x`),
                hRule({ weight: 0.35, color: "borderLight" }),
                statRow(
                  "相对同业折价",
                  `${(subjectPeer.evEbitdaFy26e - PEER_MEDIAN.evEbitdaFy26e).toFixed(1)}x`,
                  "positive",
                ),
                hRule({ weight: 0.35, color: "borderLight" }),
                statRow("FY26E 毛利率", `${fmtPct(gmFy26Pct)} (+${gmExpansionBps} bps)`),
                hRule({ weight: 0.35, color: "borderLight" }),
                statRow("FY26E EBITDA 率", fmtPct(ebitdaMarginFy26Pct)),
                hRule({ weight: 0.35, color: "borderLight" }),
                statRow(
                  "净现金 / 场站数",
                  `${fmtDollarM(COMPANY.netCashM)} / ${COMPANY.deployedSites}`,
                ),
              ]),
            ),
          ),
        ],
      ),
    ),
    takeawayBox(
      "16:9",
      [
        strong("核心结论："),
        `MGS 当前 EV/FY26E EBITDA 为 ${subjectPeer.evEbitdaFy26e.toFixed(1)}x —— 较同业中位数（${PEER_MEDIAN.evEbitdaFy26e.toFixed(1)}x）折价 ${(PEER_MEDIAN.evEbitdaFy26e - subjectPeer.evEbitdaFy26e).toFixed(1)}x，但营收增速领先 +${(subjectPeer.revGrowthFy26e - PEER_MEDIAN.revGrowthFy26e).toFixed(1)}pp（${fmtPct(subjectPeer.revGrowthFy26e)} 对比 ${fmtPct(PEER_MEDIAN.revGrowthFy26e)}）。`,
      ],
      { tone: "primary", label: "exec-takeaway" },
    ),
  ]),
);

// ── 第 5 页：财务附表（成对常规表 + 财务明细表） ─────────────────────────────
const highlightGradient = linearGradient({
  start: { x: 0, y: 0 },
  end: { x: 1, y: 1 },
  stops: [
    { offset: 0, color: "gradStart" },
    { offset: 1, color: "gradEnd" },
  ],
});

const segmentTableRows: TableRowSpec[] = [
  tableRow([tableCell("硬件系统", { colSpan: 7 })], { kind: "section" }),
  ...hardwareSegments.map((s) =>
    tableRow([
      tableCell(s.name, { indent: 6 }),
      fmtDollarMCell(s.fy24),
      fmtDollarMCell(s.fy25),
      fmtDollarMCell(s.fy26e),
      fmtDollarMCell(s.fy27e),
      fmtDollarMCell(s.fy28e),
      fmtPct(s.grossMarginFy26e),
    ]),
  ),
  tableRow(
    [
      "硬件业务小计",
      fmtDollarMCell(ANNUAL.hardwareSubtotal[idxFy24], true),
      fmtDollarMCell(ANNUAL.hardwareSubtotal[idxFy25], true),
      fmtDollarMCell(ANNUAL.hardwareSubtotal[idxFy26], true),
      fmtDollarMCell(ANNUAL.hardwareSubtotal[idxFy27], true),
      fmtDollarMCell(ANNUAL.hardwareSubtotal[idxFy28], true),
      fmtPct(hwGmFy26Pct),
    ],
    { kind: "subtotal" },
  ),
  tableRow([tableCell("经常性软件与服务", { colSpan: 7 })], { kind: "section" }),
  ...recurringSegments.map((s) =>
    tableRow([
      tableCell(s.name, { indent: 6 }),
      fmtDollarMCell(s.fy24),
      fmtDollarMCell(s.fy25),
      tableCell(fmtDollarMCell(s.fy26e), {
        fill: s.name.startsWith("GridOS") ? highlightGradient : undefined,
      }),
      fmtDollarMCell(s.fy27e),
      fmtDollarMCell(s.fy28e),
      tableCell(fmtPct(s.grossMarginFy26e), {
        color: s.grossMarginFy26e >= 80 ? "positive" : undefined,
      }),
    ]),
  ),
  tableRow(
    [
      "经常性业务小计",
      fmtDollarMCell(ANNUAL.recurringSubtotal[idxFy24], true),
      fmtDollarMCell(ANNUAL.recurringSubtotal[idxFy25], true),
      fmtDollarMCell(ANNUAL.recurringSubtotal[idxFy26], true),
      fmtDollarMCell(ANNUAL.recurringSubtotal[idxFy27], true),
      fmtDollarMCell(ANNUAL.recurringSubtotal[idxFy28], true),
      fmtPct(recGmFy26Pct),
    ],
    { kind: "subtotal" },
  ),
  tableRow(
    [
      "营业总收入 ($M)",
      fmtDollarMCell(revFy24, true),
      fmtDollarMCell(revFy25, true),
      tableCell(fmtDollarMCell(revFy26, true), { fill: highlightGradient }),
      fmtDollarMCell(revFy27, true),
      fmtDollarMCell(revFy28, true),
      fmtPct(gmFy26Pct),
    ],
    { kind: "total" },
  ),
];

const scheduleTableRows: TableRowSpec[] = [
  tableRow([tableCell("收入与毛利", { colSpan: 6 })], { kind: "section" }),
  ...SCHEDULE_LINES.slice(0, 4).map((line) => {
    const kind = "kind" in line ? (line.kind === "section_total" ? "subtotal" : line.kind) : "data";
    const indent = "indent" in line ? line.indent : undefined;
    return tableRow(
      [
        tableCell(line.label, { indent }),
        formatScheduleCell(line.fy24, line.format),
        formatScheduleCell(line.fy25, line.format),
        tableCell(formatScheduleCell(line.fy26e, line.format), {
          fill: line.label.startsWith("毛利润") ? highlightGradient : undefined,
          color: kind !== "data" ? "primary" : undefined,
        }),
        formatScheduleCell(line.fy27e, line.format),
        formatScheduleCell(line.fy28e, line.format),
      ],
      { kind },
    );
  }),
  tableRow([tableCell("营业费用与 EBITDA", { colSpan: 6 })], { kind: "section" }),
  ...SCHEDULE_LINES.slice(4, 8).map((line) => {
    const kind = "kind" in line ? (line.kind === "subtotal" ? "subtotal" : "data") : "data";
    const indent = "indent" in line ? line.indent : undefined;
    return tableRow(
      [
        tableCell(line.label, { indent }),
        formatScheduleCell(line.fy24, line.format),
        formatScheduleCell(line.fy25, line.format),
        tableCell(formatScheduleCell(line.fy26e, line.format), {
          fill: line.label.startsWith("经调整 EBITDA") ? highlightGradient : undefined,
          color: kind !== "data" ? "primary" : undefined,
        }),
        formatScheduleCell(line.fy27e, line.format),
        formatScheduleCell(line.fy28e, line.format),
      ],
      { kind },
    );
  }),
  tableRow([tableCell("现金流与每股指标", { colSpan: 6 })], { kind: "section" }),
  ...SCHEDULE_LINES.slice(8).map((line) => {
    const kind =
      "kind" in line
        ? line.kind === "total"
          ? "total"
          : line.kind === "subtotal"
            ? "subtotal"
            : "data"
        : "data";
    const indent = "indent" in line ? line.indent : undefined;
    return tableRow(
      [
        tableCell(line.label, { indent }),
        formatScheduleCell(line.fy24, line.format),
        formatScheduleCell(line.fy25, line.format),
        tableCell(formatScheduleCell(line.fy26e, line.format), {
          fill: kind === "total" ? highlightGradient : undefined,
          color: kind !== "data" ? "primary" : undefined,
        }),
        formatScheduleCell(line.fy27e, line.format),
        formatScheduleCell(line.fy28e, line.format),
      ],
      { kind },
    );
  }),
];

const financialsPage = slidePage(
  "16:9",
  {
    id: "sec-financials",
    bookmark: "02 财务摘要",
    top: deckTop("02 财务摘要  |  分部结构与损益表"),
    bottom: deckFooter(
      `${COMPANY.author}财务模型；FY24–FY25 实际数，FY26E–FY28E 预测数`,
      "括号内数值表示现金流出或费用；除每股指标外，金额单位均为百万美元。",
    ),
    eyebrow: "02  |  财务摘要",
    title: "经常性收入占比提升驱动毛利率与 EBITDA 率双升",
    lead: `FY24–FY28E 营收复合增速达 ${fmtPct(revCagr24to28Pct)}，综合毛利率由 ${fmtPct(gmFy25Pct)} 攀升至 ${fmtPct(gmFy28Pct)}。`,
  },
  twoColPanels(
    panel(
      {
        dividers: ["right"],
        tag: "表 1  |  业务分部结构",
        title: "分业务线营业收入拆解 ($M)",
        subtitle: "FY24–FY25 实际数与 FY26E–FY28E 分部营收预测（$M），重点列示 FY26E。",
        footer: `GridOS FY26E 毛利率 ${fmtPct(SEGMENTS[2].grossMarginFy26e)}，拉动经常性综合毛利率至 ${fmtPct(recGmFy26Pct)}（硬件 ${fmtPct(hwGmFy26Pct)}）。`,
        label: "segment-table-mod",
      },
      stack({ gap: 10, align: "stretch" }, [
        table({
          tableStyle: "regular",
          label: "segment-breakdown-table",
          columns: [
            tableColumn(fr(2.6), { align: "start" }),
            tableColumn(pt(40), { align: "end" }),
            tableColumn(pt(40), { align: "end" }),
            tableColumn(pt(44), { align: "end", fill: "forecastTint", color: "primary" }),
            tableColumn(pt(42), { align: "end" }),
            tableColumn(pt(42), { align: "end" }),
            tableColumn(pt(44), { align: "end" }),
          ],
          headers: [
            tableHeaderRow([
              tableCell("业务分部 ($M)", { align: "start" }),
              tableCell("实际", { colSpan: 2, align: "center" }),
              tableCell("预测", { colSpan: 3, align: "center", fill: "forecastTint" }),
              tableCell("FY26E", { align: "end" }),
            ]),
            tableHeaderRow([
              tableCell("业务条线", { align: "start" }),
              "FY24",
              "FY25",
              tableCell("FY26E", { fill: "forecastTint" }),
              "FY27E",
              "FY28E",
              "毛利率",
            ]),
          ],
          rows: segmentTableRows,
        }),
        grid({ cols: 3, gap: 8, align: "stretch", valign: "stretch" }, [
          box(
            {
              fill: "surface",
              stroke: { weight: 0.45, color: "borderLight" },
              padding: [7, 9],
              radius: 3,
            },
            stack({ gap: 2 }, [
              text("cardKicker", "FY24–FY28E CAGR"),
              text("cardMetric", fmtPct(revCagr24to28Pct)),
              text("monoSmall", `${fmtDollarM(revFy24)} → ${fmtDollarM(revFy28)}`),
            ]),
          ),
          box(
            {
              fill: "forecastTint",
              stroke: { weight: 0.45, color: "borderLight" },
              padding: [7, 9],
              radius: 3,
            },
            stack({ gap: 2 }, [
              text("cardKicker", "FY26E 经常性占比"),
              text("cardMetric", fmtPct(recShareFy26Pct), { color: "positive" }),
              text("monoSmall", `合计 ${fmtDollarM(ANNUAL.recurringSubtotal[idxFy26])}`),
            ]),
          ),
          box(
            {
              fill: "accentTint",
              stroke: { weight: 0.45, color: "borderLight" },
              padding: [7, 9],
              radius: 3,
            },
            stack({ gap: 2 }, [
              text("cardKicker", "FY28E 经常性占比"),
              text("cardMetric", fmtPct(recShareFy28Pct)),
              text("monoSmall", `合计 ${fmtDollarM(ANNUAL.recurringSubtotal[idxFy28])}`),
            ]),
          ),
        ]),
      ]),
    ),
    panel(
      {
        dividers: ["left"],
        tag: "表 2  |  损益与现金流",
        title: "损益及自由现金流摘要 ($M)",
        subtitle: "Non-GAAP 合并损益、资本开支、自由现金流及摊薄每股收益预测（FY24–FY28E）。",
        footer: `FY26E 摊薄股本 ${COMPANY.dilutedSharesM.toFixed(1)}M 股；FY28E EBITDA 达 ${fmtDollarM(ebitdaFy28)}（${fmtPct(ebitdaMarginFy28Pct)}）。`,
        label: "schedule-table-mod",
      },
      table({
        tableStyle: "schedule",
        label: "pnl-schedule-table",
        columns: [
          tableColumn(fr(2.6), { align: "start" }),
          tableColumn(pt(46), { align: "end" }),
          tableColumn(pt(46), { align: "end" }),
          tableColumn(pt(50), { align: "end", fill: "forecastTint" }),
          tableColumn(pt(48), { align: "end" }),
          tableColumn(pt(48), { align: "end" }),
        ],
        headers: [
          tableHeaderRow([
            tableCell("财务明细表", { align: "start" }),
            tableCell("实际", { colSpan: 2, align: "center" }),
            tableCell("预测", { colSpan: 3, align: "center", fill: "forecastTint" }),
          ]),
          tableHeaderRow([
            tableCell("财务科目（$M，EPS 除外）", { align: "start" }),
            "FY24",
            "FY25",
            tableCell("FY26E", { fill: "forecastTint" }),
            "FY27E",
            "FY28E",
          ]),
        ],
        rows: scheduleTableRows,
      }),
    ),
    { label: "financials-grid" },
  ),
);

// ── 第 6 页：timelineBars 展板 ───────────────────────────────────────────────
const trajectoryPage = slidePage(
  "16:9",
  {
    id: "sec-trajectory",
    bookmark: "03 增长与现金流",
    top: deckTop("03 增长与现金流  |  历史与预测轨迹"),
    bottom: deckFooter(
      `${COMPANY.author}预测；FY22–FY25 实际数，FY26E–FY28E 预测数`,
      "灰色阴影区域表示预测期（FY26E 起）。",
    ),
    eyebrow: "03  |  增长与现金流",
    title: "营收跨越十亿美元里程碑，自由现金流全面转正",
    lead: `六年营收复合增速达 ${fmtPct(revCagr22to28Pct)}，年度自由现金流较 FY22 低谷向 FY28E 改善 +$${fmtInt(fcfFy28 - fcfFy22)}M。`,
  },
  stack({ gap: 9, align: "stretch", label: "trajectory-stack" }, [
    flex(
      1,
      twoColPanels(
        panel(
          { dividers: ["right"], label: "rev-chart-mod" },
          flex(
            1,
            exhibitCard("16:9", {
              tag: "图表 1  |  营收规模与毛利率",
              title: "年度营业总收入 ($M) 与综合毛利率 (%)",
              subtitle: `FY26E 突破 $1,000M（${fmtDollarM(revFy26)}，同比 ${fmtSignedPct(revYoyFy26Pct)}）；毛利率升至 ${fmtPct(gmFy28Pct)}。`,
              body: chart(
                timelineBars({
                  categories: ANNUAL.categories,
                  values: ANNUAL.revenue,
                  forecastStart: ANNUAL.forecastStart,
                  actualLabel: "实际",
                  forecastLabel: "预测",
                  axisLabel: "百万美元",
                  valueFmt: "${:,.0f}",
                  showValues: true,
                  legendLoc: "top",
                  marks: [
                    referenceLine(1000, {
                      label: "$1B 里程碑",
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
                        axisLabel: "综合毛利率",
                        valueFmt: "{:.0%}",
                        domainMode: "zeroAnchored",
                      },
                      label: "毛利率 %",
                      color: "warning",
                      lineStyle: "solid",
                      marker: "circle",
                      showValues: true,
                    }),
                  ],
                }),
                { label: "chart-revenue-bars" },
              ),
              source: `FY22–FY28E CAGR：${fmtPct(revCagr22to28Pct)} | 右侧次坐标轴展示综合毛利率（FY22–FY28E）。`,
              label: "exhibit-revenue",
            }),
          ),
        ),
        panel(
          { dividers: ["left"], label: "fcf-chart-mod" },
          flex(
            1,
            exhibitCard("16:9", {
              tag: "图表 2  |  现金转化",
              title: "自由现金流 FCF（$M，FY22–FY28E）",
              subtitle: `超级工厂资本开支高峰期（${fmtDollarM(fcfFy22)} / ${fmtDollarM(fcfFy23)}）已成过去。`,
              body: chart(
                timelineBars({
                  categories: ANNUAL.categories,
                  values: ANNUAL.fcf,
                  forecastStart: ANNUAL.forecastStart,
                  actualLabel: "实际",
                  forecastLabel: "预测",
                  axisLabel: "百万美元",
                  valueFmt: "${:,.0f}",
                  showValues: true,
                  legendLoc: "top",
                  marks: [
                    categoryBand(idxFy22, 1, {
                      label: "扩产高峰",
                      labelPlacement: "legend",
                      color: "negative",
                      opacity: 0.09,
                      edgeStyle: "dotted",
                    }),
                    pointMarker({
                      categoryIndex: idxFy24,
                      value: fcfFy24,
                      shape: "diamond",
                      label: "FCF 转正点",
                      labelPlacement: "legend",
                      color: "positive",
                    }),
                    callout({
                      categoryIndex: idxFy26,
                      value: fcfFy26,
                      text: `FY26E 拐点: $${fmtInt(fcfFy26)}M`,
                      color: "forecast",
                    }),
                  ],
                }),
                { label: "chart-fcf-bars" },
              ),
              source: `FCF 利润率由 FY24 的 ${fmtPct(fcfMarginFy24Pct)} 提升至 FY26E 的 ${fmtPct(fcfMarginFy26Pct)} 及 FY28E 的 ${fmtPct(fcfMarginFy28Pct)}。`,
              label: "exhibit-fcf",
            }),
          ),
        ),
        { label: "trajectory-grid" },
      ),
    ),
    takeawayBox(
      "16:9",
      [
        strong("资本效率拐点："),
        `资本开支占营收比重由 FY24 的 ${fmtPct(capexRevFy24Pct)} 降至 FY28E 的 ${fmtPct(capexRevFy28Pct)}（${fmtDollarM(capexFy28M)} / ${fmtDollarM(revFy28)}），推动 FY28E EBITDA 至 FCF 转化率达到 ${fmtPct((fcfFy28 / ebitdaFy28) * 100)}。`,
      ],
      { tone: "positive", label: "trajectory-takeaway" },
    ),
  ]),
);

// ── 第 7 页：stackedTimelineBars + groupedBars 展板 ──────────────────────────
const mixMarginsPage = slidePage(
  "16:9",
  {
    id: "sec-mix-margins",
    bookmark: "04 分部结构与利润率",
    top: deckTop("04 分部结构与盈利能力  |  营收结构与利润池"),
    bottom: deckFooter(
      `${COMPANY.author}分部模型；FY24–FY25 实际数，FY26E–FY28E 预测数`,
      "阴影区域为预测期（FY26E 起）；自由现金流以左侧百万美元刻度列示。",
    ),
    eyebrow: "04  |  分部结构与盈利能力",
    title: "经常性业务扩张持续抬升 FY24–FY28E 盈利中枢",
    lead: `GridOS 与全生命周期运维收入由 FY24 的 ${fmtDollarM(ANNUAL.recurringSubtotal[idxFy24])} 增至 FY28E 的 ${fmtDollarM(ANNUAL.recurringSubtotal[idxFy28])}（占比 ${fmtPct(recShareFy28Pct)}），EBITDA 率升至 ${fmtPct(ebitdaMarginFy28Pct)}。`,
  },
  stack({ gap: 9, align: "stretch", label: "mix-margins-stack" }, [
    flex(
      1,
      twoColPanels(
        panel(
          { dividers: ["right"], label: "stacked-seg-mod" },
          flex(
            1,
            exhibitCard("16:9", {
              tag: "图表 3  |  营收结构与利润率",
              title: "分业务线营收 ($M) 与 EBITDA 利润率",
              subtitle: "年度分业务线营业收入 ($M) 与右侧经调整 EBITDA 利润率 (%) 对比。",
              body: chart(
                stackedTimelineBars({
                  categories: fy24to28Categories,
                  forecastStart: 2,
                  axisLabel: "百万美元",
                  valueFmt: "${:,.0f}",
                  showTotals: true,
                  legendLoc: "top",
                  series: [
                    barSeries("储能系统 (LFP)", [
                      SEGMENTS[0].fy24,
                      SEGMENTS[0].fy25,
                      SEGMENTS[0].fy26e,
                      SEGMENTS[0].fy27e,
                      SEGMENTS[0].fy28e,
                    ]),
                    barSeries("电力电子 (SiC)", [
                      SEGMENTS[1].fy24,
                      SEGMENTS[1].fy25,
                      SEGMENTS[1].fy26e,
                      SEGMENTS[1].fy27e,
                      SEGMENTS[1].fy28e,
                    ]),
                    barSeries(
                      "GridOS 软件",
                      [
                        SEGMENTS[2].fy24,
                        SEGMENTS[2].fy25,
                        SEGMENTS[2].fy26e,
                        SEGMENTS[2].fy27e,
                        SEGMENTS[2].fy28e,
                      ],
                      { color: "forecast" },
                    ),
                    barSeries(
                      "运维服务",
                      [
                        SEGMENTS[3].fy24,
                        SEGMENTS[3].fy25,
                        SEGMENTS[3].fy26e,
                        SEGMENTS[3].fy27e,
                        SEGMENTS[3].fy28e,
                      ],
                      { color: "series3" },
                    ),
                  ],
                  marks: [
                    lineOverlay({
                      values: ebitdaMarginRatioFy24to28,
                      axis: {
                        type: "secondary",
                        axisLabel: "EBITDA 率",
                        valueFmt: "{:.1%}",
                        domainMode: "zeroAnchored",
                      },
                      label: "EBITDA 率 %",
                      color: "accent",
                      lineStyle: "solid",
                      marker: "triangleUp",
                      showValues: true,
                    }),
                  ],
                }),
                { label: "chart-stacked-segments" },
              ),
              source: `合计与第 2 章分部表严格勾稽（FY24 ${fmtDollarM(revFy24)} → FY28E ${fmtDollarM(revFy28)}）。`,
              label: "exhibit-stacked-segments",
            }),
          ),
        ),
        panel(
          { dividers: ["left"], label: "grouped-profit-mod" },
          flex(
            1,
            exhibitCard("16:9", {
              tag: "图表 4  |  经营杠杆",
              title: "毛利润 vs. 经调整 EBITDA 及 FCF 叠加 ($M)",
              subtitle: "年度毛利润与经调整 EBITDA 对比 ($M)，叠加自由现金流演变轨迹。",
              body: chart(
                groupedBars({
                  categories: fy24to28Categories,
                  axisLabel: "百万美元",
                  valueFmt: "${:,.0f}",
                  showValues: true,
                  legendLoc: "top",
                  series: [
                    barSeries("毛利润", ANNUAL.grossProfit.slice(idxFy24), {
                      color: "series1",
                    }),
                    barSeries("经调整 EBITDA", ANNUAL.ebitda.slice(idxFy24), { color: "series2" }),
                  ],
                  marks: [
                    categoryLine(2, {
                      position: "start",
                      label: "预测期 →",
                      color: "muted",
                      lineStyle: "dashed",
                    }),
                    lineOverlay({
                      values: ANNUAL.fcf.slice(idxFy24),
                      axis: { type: "primary" },
                      label: "自由现金流",
                      color: "positive",
                      lineStyle: "dashed",
                      marker: "diamond",
                      showValues: true,
                    }),
                    growthArrow({
                      startIndex: 0,
                      endIndex: 4,
                      startSeriesIndex: 0,
                      endSeriesIndex: 0,
                      startValue: ANNUAL.grossProfit[idxFy24],
                      endValue: ANNUAL.grossProfit[idxFy28],
                      label: `+$${fmtInt(ANNUAL.grossProfit[idxFy28] - ANNUAL.grossProfit[idxFy24])}M 毛利`,
                    }),
                  ],
                }),
                { label: "chart-grouped-profit" },
              ),
              source: `FY28E FCF 占经调整 EBITDA 转化率达 ${fmtPct((fcfFy28 / ebitdaFy28) * 100)}（较 FY24 的 ${fmtPct((fcfFy24 / ANNUAL.ebitda[idxFy24]) * 100)} 大幅提升）。`,
              label: "exhibit-grouped-profit",
            }),
          ),
        ),
        { label: "mix-margins-grid" },
      ),
    ),
    takeawayBox(
      "16:9",
      [
        strong("结构驱动的经营杠杆："),
        `GridOS 软件每增加 1 美元收入即贡献 ${fmtPct(SEGMENTS[2].grossMarginFy26e)} 毛利 —— 高出 LFP 储能硬件（${fmtPct(SEGMENTS[0].grossMarginFy26e)}）达 ${(SEGMENTS[2].grossMarginFy26e - SEGMENTS[0].grossMarginFy26e).toFixed(1)}pp。`,
      ],
      { tone: "primary", label: "mix-margins-takeaway" },
    ),
  ]),
);

// ── 第 8 页：stackedArea 营收规模扩张与 100% 结构演变 ───────────────────────
const revenueCompositionPage = slidePage(
  "16:9",
  {
    id: "sec-revenue-composition",
    bookmark: "05 规模扩张与结构演变",
    top: deckTop("05 规模扩张与结构演变  |  多年期业务线结构变化"),
    bottom: deckFooter(
      `${COMPANY.author}分部模型；FY24–FY25 实际数，FY26E–FY28E 预测数`,
      "经常性业务（GridOS 软件与运维服务）置于底部基线，直观呈现结构占比抬升轨迹。",
    ),
    eyebrow: "05  |  规模扩张与结构演变",
    title: `总营收扩张至 ${(revFy28 / revFy24).toFixed(1)}x，经常性占比抬升 +${(recShareFy28Pct - (ANNUAL.recurringSubtotal[idxFy24] / revFy24) * 100).toFixed(1)}pp`,
    lead: `FY24 至 FY28E 合并营收由 ${fmtDollarM(revFy24)} 增至 ${fmtDollarM(revFy28)}，GridOS 与运维合计占比由 ${fmtPct((ANNUAL.recurringSubtotal[idxFy24] / revFy24) * 100)} 扩张至 ${fmtPct(recShareFy28Pct)}。`,
  },
  stack({ gap: 9, align: "stretch", label: "revenue-composition-stack" }, [
    flex(
      1,
      twoColPanels(
        panel(
          { dividers: ["right"], label: "area-scale-mod" },
          flex(
            1,
            exhibitCard("16:9", {
              tag: "图表 5  |  分部营收规模扩张 ($M)",
              title: "分业务线年度营收演变（FY24–FY28E）",
              subtitle: "经常性业务置于底部基线，直观反映高毛利收入与硬件体量共同扩张。",
              body: chart(
                stackedArea({
                  categories: fy24to28Categories,
                  forecastStart: 2,
                  axisLabel: "百万美元",
                  valueFmt: "${:,.0f}",
                  endLabels: "nameAndValue",
                  series: [
                    areaSeries(
                      "GridOS 软件",
                      [
                        SEGMENTS[2].fy24,
                        SEGMENTS[2].fy25,
                        SEGMENTS[2].fy26e,
                        SEGMENTS[2].fy27e,
                        SEGMENTS[2].fy28e,
                      ],
                      { color: "forecast" },
                    ),
                    areaSeries(
                      "运维服务",
                      [
                        SEGMENTS[3].fy24,
                        SEGMENTS[3].fy25,
                        SEGMENTS[3].fy26e,
                        SEGMENTS[3].fy27e,
                        SEGMENTS[3].fy28e,
                      ],
                      { color: "series3" },
                    ),
                    areaSeries(
                      "电力电子",
                      [
                        SEGMENTS[1].fy24,
                        SEGMENTS[1].fy25,
                        SEGMENTS[1].fy26e,
                        SEGMENTS[1].fy27e,
                        SEGMENTS[1].fy28e,
                      ],
                      { color: "series2" },
                    ),
                    areaSeries(
                      "储能系统 (LFP)",
                      [
                        SEGMENTS[0].fy24,
                        SEGMENTS[0].fy25,
                        SEGMENTS[0].fy26e,
                        SEGMENTS[0].fy27e,
                        SEGMENTS[0].fy28e,
                      ],
                      { color: "series1" },
                    ),
                  ],
                  marks: [
                    referenceLine(1000, {
                      label: "$1B 里程碑",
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
                { label: "chart-area-scale" },
              ),
              source: `FY24 至 FY28E 营收净增 +$${fmtInt(revFy28 - revFy24)}M（${fmtDollarM(revFy24)} → ${fmtDollarM(revFy28)}）；右侧标注为 FY28E 分部收入。`,
              label: "exhibit-area-scale",
            }),
          ),
        ),
        panel(
          { dividers: ["left"], label: "area-mix-mod" },
          flex(
            1,
            exhibitCard("16:9", {
              tag: "图表 6  |  100% 营收结构占比演变",
              title: "分业务线标准化收入占比（FY24–FY28E）",
              subtitle: "100% 构成占比直观反映经常性收入于 FY26E 突破 20% 关键门槛。",
              body: chart(
                stackedArea({
                  categories: fy24to28Categories,
                  forecastStart: 2,
                  axisLabel: "占年度营收比重",
                  valueFmt: "{:.0%}",
                  endLabels: "nameAndValue",
                  series: [
                    areaSeries("GridOS 软件", gridOsRatioFy24to28, { color: "forecast" }),
                    areaSeries("运维服务", omRatioFy24to28, { color: "series3" }),
                    areaSeries("电力电子", sicRatioFy24to28, { color: "series2" }),
                    areaSeries("储能系统 (LFP)", lfpRatioFy24to28, { color: "series1" }),
                  ],
                  marks: [
                    referenceLine(0.2, {
                      label: "20% 经常性门槛",
                      labelPlacement: "legend",
                      color: "positive",
                      lineStyle: "dashed",
                    }),
                    pointMarker({
                      categoryIndex: 4,
                      value: recShareFy28Pct / 100,
                      shape: "diamond",
                      label: `FY28E 经常性 (${fmtPct(recShareFy28Pct)})`,
                      labelPlacement: "legend",
                      color: "positive",
                    }),
                  ],
                }),
                { label: "chart-area-mix" },
              ),
              source: `GridOS 单项占比由 FY24 的 ${fmtPct((SEGMENTS[2].fy24 / revFy24) * 100)} 升至 FY28E 的 ${fmtPct((SEGMENTS[2].fy28e / revFy28) * 100)}，LFP 硬件降至 ${fmtPct((SEGMENTS[0].fy28e / revFy28) * 100)}。`,
              label: "exhibit-area-mix",
            }),
          ),
        ),
        { label: "revenue-composition-grid" },
      ),
    ),
    takeawayBox(
      "16:9",
      [
        strong("复利驱动的收入结构升级："),
        `经常性软件与运维 FY24–FY28E 复合增速达 ${fmtPct(((ANNUAL.recurringSubtotal[idxFy28] / ANNUAL.recurringSubtotal[idxFy24]) ** (1 / 4) - 1) * 100)} —— 接近硬件增速（${fmtPct(((ANNUAL.hardwareSubtotal[idxFy28] / ANNUAL.hardwareSubtotal[idxFy24]) ** (1 / 4) - 1) * 100)}）的两倍，持续夯实综合毛利率中枢。`,
      ],
      { tone: "positive", label: "revenue-composition-takeaway" },
    ),
  ]),
);

// ── 第 9 页：varianceBridge + 双向堆叠 stackedTimelineBars ───────────────────
const bridgesPage = slidePage(
  "16:9",
  {
    id: "sec-bridges",
    bookmark: "06 EBITDA 与现金流桥梁",
    top: deckTop("06 EBITDA 与现金流桥梁  |  盈利拆解与现金转化"),
    bottom: deckFooter(
      `${COMPANY.author}预测；与损益明细表严格勾稽`,
      `FY26E 税费、利息及营运资金（${fmtDollarM(FY26E_TAX_AND_WC_M)}）调节经调整 EBITDA（${fmtDollarM(ebitdaFy26)}）至经营现金流（${fmtDollarM(ANNUAL_CASH_FLOW.operatingCashFlow[idxFy26] ?? 0)}）。`,
    ),
    eyebrow: "06  |  EBITDA 与现金流桥梁",
    title: `营收扩张推动 FY26E EBITDA 增长 +$${fmtInt(ebitdaDeltaFy26M)}M，OCF 充分覆盖开支`,
    lead: `增量营收（${fmtDollarM(revDeltaFy26M)}）远超成本与研发增量；FY26E 经营现金流对资本开支的覆盖倍数达 ${((ANNUAL_CASH_FLOW.operatingCashFlow[idxFy26] ?? 0) / Math.abs(ANNUAL_CASH_FLOW.capex[idxFy26] ?? 1)).toFixed(1)}x。`,
  },
  stack({ gap: 9, align: "stretch", label: "bridges-stack" }, [
    flex(
      1,
      twoColPanels(
        panel(
          { dividers: ["right"], label: "ebitda-bridge-mod" },
          flex(
            1,
            exhibitCard("16:9", {
              tag: "图表 7  |  同比盈利桥梁",
              title: "FY25 → FY26E 经调整 EBITDA 拆解 ($M)",
              subtitle: "营收、营业成本、研发与销管费用对 FY26E 经调整 EBITDA 的同比贡献拆解。",
              body: chart(
                varianceBridge({
                  axisLabel: "百万美元",
                  valueFmt: "${:,.0f}",
                  showValues: true,
                  legendLoc: "top",
                  totalLabel: "经调整 EBITDA",
                  positiveLabel: "正向拉动",
                  negativeLabel: "成本增长",
                  steps: [
                    bridgeTotal("FY25", ebitdaFy25),
                    bridgeDelta("营收", revDeltaFy26M),
                    bridgeDelta("成本", cogsDeltaFy26M),
                    bridgeDelta("研发", rdDeltaFy26M),
                    bridgeDelta("销管", sgaDeltaFy26M),
                    bridgeTotal("FY26E", ebitdaFy26),
                  ],
                  marks: [
                    growthArrow({
                      startIndex: 0,
                      endIndex: 5,
                      startValue: ebitdaFy25,
                      endValue: ebitdaFy26,
                      label: `+$${fmtInt(ebitdaDeltaFy26M)}M (+${fmtPct(ebitdaDeltaFy26Pct)})`,
                    }),
                  ],
                }),
                { label: "chart-ebitda-bridge" },
              ),
              source: `毛利净增量 +$${fmtInt(revDeltaFy26M + cogsDeltaFy26M)}M 完全消化 $${fmtInt(Math.abs(rdDeltaFy26M + sgaDeltaFy26M))}M 费用投入。`,
              label: "exhibit-ebitda-bridge",
            }),
          ),
        ),
        panel(
          { dividers: ["left"], label: "fcf-diverging-mod" },
          flex(
            1,
            exhibitCard("16:9", {
              tag: "图表 8  |  现金流拆解",
              title: "经营现金流 vs. 资本开支 → 净 FCF（$M，FY22–FY28E）",
              subtitle: "经营现金流入位于 $0 上方，资本开支位于下方；加粗数值为年度净 FCF。",
              body: chart(
                stackedTimelineBars({
                  categories: ANNUAL.categories,
                  forecastStart: ANNUAL.forecastStart,
                  axisLabel: "百万美元",
                  valueFmt: "${:,.0f}",
                  showTotals: true,
                  legendLoc: "top",
                  series: [
                    barSeries("经营现金流", ANNUAL_CASH_FLOW.operatingCashFlow, {
                      color: "series1",
                    }),
                    barSeries("资本开支", ANNUAL_CASH_FLOW.capex, { color: "negative" }),
                  ],
                  marks: [
                    categoryBand(idxFy22, 1, {
                      label: "扩产高峰",
                      labelPlacement: "inline",
                      color: "warning",
                      opacity: 0.11,
                      edgeStyle: "dashed",
                    }),
                    referenceLine(100, {
                      label: "$100M FCF 门槛",
                      labelPlacement: "legend",
                      color: "positive",
                      lineStyle: "dashed",
                    }),
                  ],
                }),
                { label: "chart-fcf-diverging" },
              ),
              source: `FY22 经营现金流 (-$14M) 与资本开支 (-$70M) 合计净 FCF ${fmtDollarM(fcfFy22)}；FY24 起全面转正。`,
              label: "exhibit-fcf-diverging",
            }),
          ),
        ),
        { label: "bridges-grid" },
      ),
    ),
    takeawayBox(
      "16:9",
      [
        strong("增量利润率韧性："),
        `FY26E 增量 EBITDA 利润率达 ${fmtPct((ebitdaDeltaFy26M / revDeltaFy26M) * 100)}（营收增量 ${fmtDollarM(revDeltaFy26M)} 带来 ${fmtDollarM(ebitdaDeltaFy26M)} EBITDA 增量），无需外部股权融资即可覆盖扩产开支。`,
      ],
      { tone: "positive", label: "bridges-takeaway" },
    ),
  ]),
);

// ── 第 10 页：stackedHorizontalBars 展板（100% 结构 + 双向利润率） ──────────────
const marginMixPage = slidePage(
  "16:9",
  {
    id: "sec-margin-mix",
    bookmark: "07 收入结构与利润率",
    top: deckTop("07 收入结构与利润率  |  营收构成与利润率拆解"),
    bottom: deckFooter(
      `${COMPANY.author}分部与损益模型；FY24–FY25 实际数，FY26E–FY28E 预测数`,
      "经常性收入包含 GridOS 软件与全生命周期运维；右侧数值为净经调整 EBITDA 利润率。",
    ),
    eyebrow: "07  |  收入结构与利润率拆解",
    title: "经常性收入占比跨越 20%，费用杠杆驱动 EBITDA 率翻倍",
    lead: `GridOS 与运维占比由 FY24 的 ${fmtPct((ANNUAL.recurringSubtotal[idxFy24] / revFy24) * 100)} 升至 FY28E 的 ${fmtPct(recShareFy28Pct)}，毛利率扩张 +${(gmFy28Pct - gmFy24Pct).toFixed(1)}pp 且费用率由 ${fmtPct(opexRatioFy24Pct)} 降至 ${fmtPct(opexRatioFy28Pct)}。`,
  },
  stack({ gap: 9, align: "stretch", label: "margin-mix-stack" }, [
    flex(
      1,
      twoColPanels(
        panel(
          { dividers: ["right"], label: "mix-share-hstacked-mod" },
          flex(
            1,
            exhibitCard("16:9", {
              tag: "图表 9  |  分部营收构成 (%)",
              title: "分业务线营收占比构成（占总营收 %）",
              subtitle: "经常性收入占比持续抬升，并于 FY26E 突破 20% 关键门槛。",
              body: chart(
                stackedHorizontalBars({
                  categories: fy24to28Categories,
                  axisLabel: "占年度营收比重 (%)",
                  valueFmt: "{:.0f}%",
                  showTotals: false,
                  segmentLabels: "fit",
                  legendLoc: "top",
                  series: [
                    barSeries("GridOS 软件", gridOsShareFy24to28, { color: "forecast" }),
                    barSeries("运维服务", omShareFy24to28, { color: "series3" }),
                    barSeries("电力电子 (SiC)", sicShareFy24to28, { color: "series2" }),
                    barSeries("储能系统 (LFP)", lfpShareFy24to28, { color: "series1" }),
                  ],
                  marks: [
                    referenceLine(20, {
                      label: "20% 经常性门槛",
                      labelPlacement: "legend",
                      color: "positive",
                      lineStyle: "dashed",
                    }),
                    pointMarker({
                      categoryIndex: 4,
                      value: recShareFy28Pct,
                      shape: "diamond",
                      label: `FY28E 经常性 (${fmtPct(recShareFy28Pct)})`,
                      labelPlacement: "legend",
                      color: "positive",
                    }),
                  ],
                }),
                { label: "chart-mix-share-hstacked" },
              ),
              source: `GridOS 与运维合计占比由 FY24 的 ${fmtPct((ANNUAL.recurringSubtotal[idxFy24] / revFy24) * 100)} 提升至 FY26E 的 ${fmtPct(recShareFy26Pct)} 及 FY28E 的 ${fmtPct(recShareFy28Pct)}。`,
              label: "exhibit-mix-share-hstacked",
            }),
          ),
        ),
        panel(
          { dividers: ["left"], label: "margin-decomp-hstacked-mod" },
          flex(
            1,
            exhibitCard("16:9", {
              tag: "图表 10  |  利润率结构拆解",
              title: "毛利率 (+) vs. 营业费用 (-) → 经调整 EBITDA 率 (%)",
              subtitle: "毛利率位于零轴右侧，研发与销管费用率位于左侧；加粗数值为净 EBITDA 率。",
              body: chart(
                stackedHorizontalBars({
                  categories: fy24to28Categories,
                  axisLabel: "占营收比重 (%)",
                  valueFmt: "{:.1f}%",
                  xLim: [-25, 50],
                  showTotals: true,
                  segmentLabels: "fit",
                  legendLoc: "top",
                  series: [
                    barSeries("毛利率", gmPctFy24to28, { color: "series1" }),
                    barSeries("研发费用率", rdPctFy24to28, { color: "negative" }),
                    barSeries("销管费用率", sgaPctFy24to28, { color: "warning" }),
                  ],
                  marks: [
                    valueBand(-25, 0, {
                      label: "营业费用项",
                      labelPlacement: "legend",
                      color: "negative",
                      opacity: 0.08,
                      edgeStyle: "dotted",
                    }),
                    growthArrow({
                      startIndex: 0,
                      endIndex: 4,
                      startValue: gmFy24Pct,
                      endValue: gmFy28Pct,
                      label: `+${(gmFy28Pct - gmFy24Pct).toFixed(1)}pp 毛利率`,
                      color: "positive",
                    }),
                  ],
                }),
                { label: "chart-margin-decomp-hstacked" },
              ),
              source: `净合计与第 2 章损益表 EBITDA 利润率严格勾稽（FY24 ${fmtPct((ANNUAL.ebitda[idxFy24] / revFy24) * 100)} → FY28E ${fmtPct(ebitdaMarginFy28Pct)}）。`,
              label: "exhibit-margin-decomp-hstacked",
            }),
          ),
        ),
        { label: "margin-mix-grid" },
      ),
    ),
    takeawayBox(
      "16:9",
      [
        strong("双引擎驱动利润率扩张："),
        `软件主导的结构升级（毛利率 +${(gmFy28Pct - gmFy24Pct).toFixed(1)}pp）叠加研发与销管费用率下降（+${(opexRatioFy24Pct - opexRatioFy28Pct).toFixed(1)}pp 经营杠杆），推动 EBITDA 利润率翻倍（${fmtPct((ANNUAL.ebitda[idxFy24] / revFy24) * 100)} → ${fmtPct(ebitdaMarginFy28Pct)}）。`,
      ],
      { tone: "primary", label: "margin-mix-takeaway" },
    ),
  ]),
);

// ── 第 11 页：pie + donut 极坐标营收与毛利池展板 ──────────────────────────────
const profitPoolPage = slidePage(
  "16:9",
  {
    id: "sec-profit-pool",
    bookmark: "08 营收与毛利池",
    top: deckTop("08 营收与毛利池  |  分部收入与毛利构成"),
    bottom: deckFooter(
      `${COMPANY.author}分部模型；FY26E 营收 (${fmtDollarM(revFy26)}) 与毛利 (${fmtDollarM(totalGpFy26M)})`,
      "FY26E 分部毛利基于各业务线预期营收与预计毛利率汇总。",
    ),
    eyebrow: "08  |  FY26E 营收与毛利池构成",
    title: `经常性业务以 ${fmtPct(recShareFy26Pct, 0)} 营收贡献 ${fmtPct(recGpShareFy26Pct, 0)} 毛利池`,
    lead: `FY26E GridOS 软件与运维合计占营收 ${fmtDollarM(ANNUAL.recurringSubtotal[idxFy26])}（${fmtPct(recShareFy26Pct)}），却贡献 ${fmtDollarM(recGpFy26M)}（${fmtPct(recGpShareFy26Pct)}）毛利 —— 由 GridOS ${fmtPct(SEGMENTS[2].grossMarginFy26e)} 毛利率驱动。`,
  },
  stack({ gap: 9, align: "stretch", label: "profit-pool-stack" }, [
    flex(
      1,
      twoColPanels(
        panel(
          { dividers: ["right"], label: "rev-mix-pie-mod" },
          flex(
            1,
            exhibitCard("16:9", {
              tag: "图表 11  |  FY26E 营收占比",
              title: `FY26E 分业务线营收构成 (${fmtDollarM(revFy26)})`,
              subtitle: "FY26E 硬件与经常性业务线的预期营业收入占比构成。",
              body: chart(
                pie({
                  percentFmt: "{:.1%}",
                  sliceLabels: "percent",
                  labelPlacement: "auto",
                  legendLoc: "right",
                  slices: [
                    pieSlice("储能系统 (LFP)", SEGMENTS[0].fy26e, { color: "series1" }),
                    pieSlice("电力电子 (SiC)", SEGMENTS[1].fy26e, { color: "series2" }),
                    pieSlice("GridOS 软件", SEGMENTS[2].fy26e, { color: "forecast" }),
                    pieSlice("运维服务", SEGMENTS[3].fy26e, { color: "series3" }),
                  ],
                }),
                { label: "chart-rev-mix-pie" },
              ),
              source: `硬件合计 ${fmtDollarM(ANNUAL.hardwareSubtotal[idxFy26])}（${fmtPct(hwShareFy26Pct)}）；GridOS（${fmtDollarM(SEGMENTS[2].fy26e)}）与运维（${fmtDollarM(SEGMENTS[3].fy26e)}）合计占比 ${fmtPct(recShareFy26Pct)}。`,
              label: "exhibit-rev-mix-pie",
            }),
          ),
        ),
        panel(
          { dividers: ["left"], label: "gp-pool-donut-mod" },
          flex(
            1,
            exhibitCard("16:9", {
              tag: "图表 12  |  FY26E 毛利池占比",
              title: `FY26E 分业务线毛利池 (${fmtDollarM(totalGpFy26M)})`,
              subtitle: "FY26E 分业务线毛利池贡献构成，显现 GridOS 软件高毛利优势。",
              body: chart(
                donut({
                  innerRadiusRatio: 0.58,
                  centerValue: fmtDollarM(totalGpFy26M),
                  centerLabel: "FY26E 毛利总额",
                  percentFmt: "{:.1%}",
                  sliceLabels: "nameAndPercent",
                  labelPlacement: "auto",
                  slices: [
                    pieSlice("储能系统 (LFP)", segGpFy26M[0] ?? 0, { color: "series1" }),
                    pieSlice("电力电子 (SiC)", segGpFy26M[1] ?? 0, { color: "series2" }),
                    pieSlice("GridOS 软件", segGpFy26M[2] ?? 0, { color: "forecast" }),
                    pieSlice("运维服务", segGpFy26M[3] ?? 0, { color: "series3" }),
                  ],
                }),
                { label: "chart-gp-pool-donut" },
              ),
              source: `GridOS（${fmtDollarM(segGpFy26M[2] ?? 0)}，毛利率 ${fmtPct(SEGMENTS[2].grossMarginFy26e)}）以 ${fmtPct(gridOsRevShareFy26Pct)} 营收贡献 ${fmtPct(gridOsGpShareFy26Pct)} 毛利池。`,
              label: "exhibit-gp-pool-donut",
            }),
          ),
        ),
        { label: "profit-pool-grid" },
      ),
    ),
    takeawayBox(
      "16:9",
      [
        strong("软件超额毛利贡献："),
        `GridOS 软件毛利占比达营收权重的 ${(gridOsGpShareFy26Pct / gridOsRevShareFy26Pct).toFixed(1)}x（${fmtPct(gridOsGpShareFy26Pct)} vs. ${fmtPct(gridOsRevShareFy26Pct)}），带动 FY26E 综合毛利率升至 ${fmtPct(gmFy26Pct)}。`,
      ],
      { tone: "positive", label: "profit-pool-takeaway" },
    ),
  ]),
);

// ── 第 12 页：深色 4 阶段分部毛利与现金流向（sankey） ─────────────────────────
const marginFlowPage = slidePage(
  "16:9",
  {
    id: "sec-margin-flow",
    theme: "dark",
    bookmark: "09 分部毛利流向",
    top: deckTop("09 分部毛利流向  |  业务线盈利转化与现金流"),
    bottom: deckFooter(
      `${COMPANY.author} FY26E 分部与损益模型；与表 1、表 2 严格勾稽`,
      "百分比为占 FY26E 合并总营收（$1,130M）比重；各业务线直接拆分为毛利与营业成本。",
    ),
    eyebrow: "09  |  分部毛利与现金流向",
    title: `GridOS 软件 ${fmtPct(SEGMENTS[2].grossMarginFy26e, 0)} 收入转化为毛利，LFP 硬件为 ${fmtPct(SEGMENTS[0].grossMarginFy26e, 1)}`,
    lead: `追踪四大业务线直接分流至毛利润（${fmtDollarM(totalGpFy26M)}）与营业成本（${fmtDollarM(totalCogsFy26M)}），显现 ${fmtDollarM(SEGMENTS[2].fy26e)} 软件收入如何支撑 ${fmtDollarM(fcfFy26)} 自由现金流。`,
  },
  stack({ gap: 9, align: "stretch", label: "margin-flow-stack" }, [
    flex(
      1,
      exhibitCard("16:9", {
        tag: "图表 13  |  FY26E 分部毛利与现金转化流向（$M，占总营收 %）",
        title: "业务线直接拆解至毛利、营业成本、EBITDA 与自由现金流",
        subtitle:
          "FY26E 各业务线收入直接拆分至毛利贡献与直接营业成本，进而覆盖研发、销管、资本开支并留存自由现金流。",
        body: chart(
          sankey({
            valueFmt: "${:,.0f}M",
            percentFmt: "{:.1%}",
            nodeLabels: "nameValueAndPercent",
            linkColorMode: "source",
            fillOpacity: 0.42,
            stages: [
              sankeyStage(
                [
                  sankeyNode("lfp", "储能系统 (LFP)", { color: "series1" }),
                  sankeyNode("sic", "电力电子 (SiC)", { color: "series2" }),
                  sankeyNode("gridos", "GridOS 软件", { color: "forecast" }),
                  sankeyNode("om", "运维服务", { color: "series3" }),
                ],
                { label: "业务分部" },
              ),
              sankeyStage(
                [
                  sankeyNode("gp", "毛利润", { color: "positive" }),
                  sankeyNode("cogs", "营业成本", { color: "negative" }),
                ],
                { label: "毛利拆分" },
              ),
              sankeyStage(
                [
                  sankeyNode("ebitda", "经调整 EBITDA", { color: "positive" }),
                  sankeyNode("rd", "研发费用", { color: "warning" }),
                  sankeyNode("sga", "销管费用", { color: "negative" }),
                ],
                { label: "经营盈利" },
              ),
              sankeyStage(
                [
                  sankeyNode("fcf", "自由现金流", { color: "positive" }),
                  sankeyNode("capex", "资本开支", { color: "warning" }),
                  sankeyNode("taxwc", "税费/营运资金", { color: "series5" }),
                ],
                { label: "现金转化" },
              ),
            ],
            links: [
              sankeyLink("lfp", "gp", segGpFy26M[0] ?? 0),
              sankeyLink("lfp", "cogs", segCogsFy26M[0] ?? 0),
              sankeyLink("sic", "gp", segGpFy26M[1] ?? 0),
              sankeyLink("sic", "cogs", segCogsFy26M[1] ?? 0),
              sankeyLink("gridos", "gp", segGpFy26M[2] ?? 0),
              sankeyLink("gridos", "cogs", segCogsFy26M[2] ?? 0),
              sankeyLink("om", "gp", segGpFy26M[3] ?? 0),
              sankeyLink("om", "cogs", segCogsFy26M[3] ?? 0),
              sankeyLink("gp", "ebitda", ebitdaFy26, { color: "positive" }),
              sankeyLink("gp", "rd", rdFy26M, { color: "warning" }),
              sankeyLink("gp", "sga", sgaFy26M, { color: "negative" }),
              sankeyLink("ebitda", "fcf", fcfFy26, { color: "positive" }),
              sankeyLink("ebitda", "capex", capexFy26M, { color: "warning" }),
              sankeyLink("ebitda", "taxwc", taxWcFy26M, { color: "series5" }),
            ],
          }),
          { label: "chart-margin-capture-sankey" },
        ),
        fill: "cardFill",
        stroke: { weight: 0.55, color: "borderLight" },
        padding: [9, 12],
        radius: 4,
        label: "exhibit-margin-capture-sankey",
      }),
    ),
    grid({ cols: 4, gap: 10, align: "stretch", valign: "stretch" }, [
      box(
        {
          fill: "surface",
          stroke: { top: { weight: 2, color: "series1" } },
          padding: [6, 9],
        },
        stack({ gap: 1.5 }, [
          text("cardKicker", "储能系统 (LFP)  ·  FY26E 毛利率"),
          row({ justify: "space-between", valign: "end" }, [
            text("cardMetric", fmtPct(SEGMENTS[0].grossMarginFy26e)),
            text("monoSmall", `毛利 ${fmtDollarM(segGpFy26M[0] ?? 0)}`, { align: "end" }),
          ]),
          text(
            "monoSmall",
            `营收 ${fmtDollarM(SEGMENTS[0].fy26e)} · 成本 ${fmtDollarM(segCogsFy26M[0] ?? 0)}`,
          ),
        ]),
      ),
      box(
        {
          fill: "surface",
          stroke: { top: { weight: 2, color: "series2" } },
          padding: [6, 9],
        },
        stack({ gap: 1.5 }, [
          text("cardKicker", "电力电子 (SiC)  ·  FY26E 毛利率"),
          row({ justify: "space-between", valign: "end" }, [
            text("cardMetric", fmtPct(SEGMENTS[1].grossMarginFy26e)),
            text("monoSmall", `毛利 ${fmtDollarM(segGpFy26M[1] ?? 0)}`, { align: "end" }),
          ]),
          text(
            "monoSmall",
            `营收 ${fmtDollarM(SEGMENTS[1].fy26e)} · 成本 ${fmtDollarM(segCogsFy26M[1] ?? 0)}`,
          ),
        ]),
      ),
      box(
        {
          fill: "forecastTint",
          stroke: { top: { weight: 2, color: "forecast" } },
          padding: [6, 9],
        },
        stack({ gap: 1.5 }, [
          text("cardKicker", "GridOS 软件  ·  FY26E 毛利率"),
          row({ justify: "space-between", valign: "end" }, [
            text("cardMetric", fmtPct(SEGMENTS[2].grossMarginFy26e), { color: "positive" }),
            text("monoSmall", `毛利 ${fmtDollarM(segGpFy26M[2] ?? 0)}`, {
              color: "positive",
              align: "end",
            }),
          ]),
          text(
            "monoSmall",
            `营收 ${fmtDollarM(SEGMENTS[2].fy26e)} · 成本 ${fmtDollarM(segCogsFy26M[2] ?? 0)}`,
          ),
        ]),
      ),
      box(
        {
          fill: "surface",
          stroke: { top: { weight: 2, color: "series3" } },
          padding: [6, 9],
        },
        stack({ gap: 1.5 }, [
          text("cardKicker", "运维服务  ·  FY26E 毛利率"),
          row({ justify: "space-between", valign: "end" }, [
            text("cardMetric", fmtPct(SEGMENTS[3].grossMarginFy26e)),
            text("monoSmall", `毛利 ${fmtDollarM(segGpFy26M[3] ?? 0)}`, { align: "end" }),
          ]),
          text(
            "monoSmall",
            `营收 ${fmtDollarM(SEGMENTS[3].fy26e)} · 成本 ${fmtDollarM(segCogsFy26M[3] ?? 0)}`,
          ),
        ]),
      ),
    ]),
  ]),
);

// ── 第 13 页：浅色 5 阶段合并损益至自由现金流向（sankey） ──────────────────────
const pnlFlowPage = slidePage(
  "16:9",
  {
    id: "sec-pnl-flow",
    bookmark: "10 FY26E 损益至现金流",
    top: deckTop("10 FY26E 损益至现金流  |  合并盈利转化路径"),
    bottom: deckFooter(
      `${COMPANY.author} FY26E 财务模型；全部流向与表 1、表 2 严格勾稽`,
      "百分比为占 FY26E 合并总营收（$1,130M）比重；全部金额与附表损益及现金流口径完全一致。",
    ),
    eyebrow: "10  |  FY26E 损益至现金流向",
    title: `${fmtDollarM(revFy26)} 合并营收转化为 ${fmtDollarM(ebitdaFy26)} EBITDA 与 ${fmtDollarM(fcfFy26)} FCF`,
    lead: `五阶段 FY26E 盈利流向全景呈现四大业务线汇入总营收后，经由 ${fmtPct(gmFy26Pct)} 毛利率与 ${fmtPct(ebitdaMarginFy26Pct)} EBITDA 率转化为 ${fmtPct(fcfMarginFy26Pct)} 自由现金流。`,
  },
  stack({ gap: 9, align: "stretch", label: "pnl-flow-stack" }, [
    flex(
      1,
      exhibitCard("16:9", {
        tag: "图表 14  |  FY26E 合并损益表至自由现金流转化流向 ($M)",
        title: "端到端营收、成本结构、经调整 EBITDA 与自由现金流路径",
        subtitle:
          "展示 FY26E 分部营收汇总（$1,130M）、毛利（$432M）、经调整 EBITDA（$220M）及自由现金流（$126M）全链路。",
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
                  sankeyNode("lfp", "储能系统 (LFP)", { color: "series1" }),
                  sankeyNode("sic", "电力电子 (SiC)", { color: "series2" }),
                  sankeyNode("gridos", "GridOS 软件", { color: "forecast" }),
                  sankeyNode("om", "运维服务", { color: "series3" }),
                ],
                { label: "业务分部" },
              ),
              sankeyStage([sankeyNode("rev", "营业总收入", { color: "primary" })], {
                label: "合并营收",
              }),
              sankeyStage(
                [
                  sankeyNode("gp", "毛利润", { color: "positive" }),
                  sankeyNode("cogs", "营业成本", { color: "negative" }),
                ],
                { label: "毛利拆分" },
              ),
              sankeyStage(
                [
                  sankeyNode("ebitda", "经调整 EBITDA", { color: "positive" }),
                  sankeyNode("rd", "研发费用", { color: "warning" }),
                  sankeyNode("sga", "销管费用", { color: "negative" }),
                ],
                { label: "经营盈利" },
              ),
              sankeyStage(
                [
                  sankeyNode("fcf", "自由现金流", { color: "positive" }),
                  sankeyNode("capex", "资本开支", { color: "warning" }),
                  sankeyNode("taxwc", "税费/营运资金", { color: "series5" }),
                ],
                { label: "现金转化" },
              ),
            ],
            links: [
              sankeyLink("lfp", "rev", SEGMENTS[0].fy26e, { color: "series1" }),
              sankeyLink("sic", "rev", SEGMENTS[1].fy26e, { color: "series2" }),
              sankeyLink("gridos", "rev", SEGMENTS[2].fy26e, { color: "forecast" }),
              sankeyLink("om", "rev", SEGMENTS[3].fy26e, { color: "series3" }),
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
          { label: "chart-pnl-flow-sankey" },
        ),
        fill: "cardFill",
        stroke: { weight: 0.55, color: "borderLight" },
        padding: [9, 12],
        radius: 4,
        label: "exhibit-pnl-flow-sankey",
      }),
    ),
    takeawayBox(
      "16:9",
      [
        strong("全链路现金转化效率："),
        `FY26E 每 $100 合并营收留存 $${gmFy26Pct.toFixed(2)} 毛利，扣除 $${(((rdFy26M + sgaFy26M) / revFy26) * 100).toFixed(2)} 研发与销管费用后实现 $${ebitdaMarginFy26Pct.toFixed(2)} 经调整 EBITDA，最终形成 $${fcfMarginFy26Pct.toFixed(2)} 内生自由现金流（占 EBITDA ${fmtPct((fcfFy26 / ebitdaFy26) * 100)}）。`,
      ],
      { tone: "positive", label: "pnl-flow-takeaway" },
    ),
  ]),
);

// ── 第 14 页：groupedTreemap + treemap 成本分配与订单版图 ───────────────────────
const allocationMapPage = slidePage(
  "16:9",
  {
    id: "sec-allocation-map",
    bookmark: "11 成本分配与订单版图",
    top: deckTop("11 成本分配与订单版图  |  损益结构与区域电网"),
    bottom: deckFooter(
      `${COMPANY.author} FY26E 财务与区域模型；与表 1、表 2 及在手订单严格勾稽`,
      "左图按 FY26E 合并总营收（$1,130M）拆分成本与现金池；右图展示 14.8 GWh 在手订单的主要电网分布。",
    ),
    eyebrow: "11  |  成本分配与订单版图",
    title: `直接成本占 ${fmtPct((totalCogsFy26M / revFy26) * 100)}，北美三大电网承载 ${fmtPct((REGIONAL_MIX_FY26E[0].backlogGwh / totalIsoBacklogGwh) * 100, 0)} 在手订单`,
    lead: `矩形比例图将 FY26E ${fmtDollarM(revFy26)} 营收按直接成本（${fmtDollarM(totalCogsFy26M)}）、经调整 EBITDA（${fmtDollarM(ebitdaFy26)}）与经营费用（${fmtDollarM(opexFy26M)}）三层拆解，并呈现在手订单 ${totalIsoBacklogGwh.toFixed(1)} GWh 的主要电网分布。`,
  },
  stack({ gap: 9, align: "stretch", label: "allocation-map-stack" }, [
    flex(
      1,
      twoColPanels(
        panel(
          { dividers: ["right"], label: "pnl-grouped-treemap-mod" },
          flex(
            1,
            exhibitCard("16:9", {
              tag: "图表 15  |  FY26E 营收成本与盈利分配 ($M，占总营收 %)",
              title: `FY26E 成本、费用与现金流层级分配（${fmtDollarM(revFy26)}）`,
              subtitle:
                "两层分组矩形图呈现直接营业成本、经调整 EBITDA 与经营费用构成，色块大小对应合并营收占比。",
              body: chart(
                groupedTreemap({
                  valueFmt: "${:,.0f}M",
                  percentFmt: "{:.1%}",
                  groupLabels: "nameValueAndPercent",
                  tileLabels: "nameValueAndPercent",
                  legendLoc: "top",
                  groups: [
                    treemapGroup(
                      "直接营业成本",
                      [
                        treemapItem("储能 (LFP)", segCogsFy26M[0] ?? 0, { color: "series1" }),
                        treemapItem("电力电子 (SiC)", segCogsFy26M[1] ?? 0, {
                          color: "secondary",
                        }),
                        treemapItem("运维服务", segCogsFy26M[3] ?? 0, { color: "series2" }),
                        treemapItem("GridOS", segCogsFy26M[2] ?? 0, { color: "series3" }),
                      ],
                      { color: "series1" },
                    ),
                    treemapGroup(
                      "经调整 EBITDA",
                      [
                        treemapItem("自由现金流", fcfFy26, { color: "positive" }),
                        treemapItem("资本开支", capexFy26M, { color: "forecast" }),
                        treemapItem("税费/WC", taxWcFy26M, { color: "series5" }),
                      ],
                      { color: "positive" },
                    ),
                    treemapGroup(
                      "经营费用",
                      [
                        treemapItem("研发费用", rdFy26M, { color: "warning" }),
                        treemapItem("销管费用", sgaFy26M, { color: "negative" }),
                      ],
                      { color: "warning" },
                    ),
                  ],
                }),
                { label: "chart-pnl-grouped-treemap" },
              ),
              source: `合计 ${fmtDollarM(revFy26)}（直接成本 ${fmtPct((totalCogsFy26M / revFy26) * 100)} · 经调整 EBITDA ${fmtPct(ebitdaMarginFy26Pct)} · 经营费用 ${fmtPct((opexFy26M / revFy26) * 100)}）。`,
              label: "exhibit-pnl-grouped-treemap",
            }),
          ),
        ),
        panel(
          { dividers: ["left"], label: "backlog-treemap-mod" },
          flex(
            1,
            exhibitCard("16:9", {
              tag: "图表 16  |  公用事业在手订单分布 (14.8 GWh)",
              title: `全球主要电网在手订单分布（${totalIsoBacklogGwh.toFixed(1)} GWh）`,
              subtitle:
                "单层矩形图按体量降序排布 14.8 GWh 公用事业在手订单，覆盖北美、欧洲及亚太主要电网。",
              body: chart(
                treemap({
                  valueFmt: "{:.1f} GWh",
                  percentFmt: "{:.1%}",
                  tileLabels: "nameValueAndPercent",
                  legendLoc: "none",
                  items: ISO_MARKETS_FY26E.map((m) =>
                    treemapItem(m.code, m.backlogGwh, { color: ISO_REGION_COLORS[m.code] }),
                  ),
                }),
                { label: "chart-backlog-treemap" },
              ),
              source: `与 $${COMPANY.backlogB.toFixed(1)}B 在手订单一致：北美 ${REGIONAL_MIX_FY26E[0].backlogGwh.toFixed(1)} GWh（${fmtPct((REGIONAL_MIX_FY26E[0].backlogGwh / totalIsoBacklogGwh) * 100)}）· 欧洲及英国 ${REGIONAL_MIX_FY26E[1].backlogGwh.toFixed(1)} GWh · 亚太及澳洲 ${REGIONAL_MIX_FY26E[2].backlogGwh.toFixed(1)} GWh。`,
              label: "exhibit-backlog-treemap",
            }),
          ),
        ),
        { label: "allocation-map-grid" },
      ),
    ),
    takeawayBox(
      "16:9",
      [
        strong("成本控制与区域布局："),
        `LFP 储能直接成本（${fmtDollarM(segCogsFy26M[0] ?? 0)}，占总营收 ${fmtPct(((segCogsFy26M[0] ?? 0) / revFy26) * 100)}）为最大成本项，而 GridOS 直接成本仅 ${fmtDollarM(segCogsFy26M[2] ?? 0)}；北美 ERCOT 与 CAISO 两大电网合计承载 ${naTopTwoBacklogGwh.toFixed(1)} GWh（${fmtPct((naTopTwoBacklogGwh / totalIsoBacklogGwh) * 100)}）在手订单。`,
      ],
      { tone: "primary", label: "allocation-map-takeaway" },
    ),
  ]),
);

// ── 第 15 页：multiScenarioLines 展板（深色主题） ────────────────────────────
const scenarioDrivers: Readonly<Record<string, string>> = {
  乐观: "GridOS 搭载率 96%；ITC 延期",
  "政策+": "本土化补贴红利延续",
  基准: "模型核心承销情景",
  一致预期: "预测期止于 FY27E*",
  悲观: "并网延期 + 补贴退坡",
};

const scenarioRows: TableRowSpec[] = SCENARIOS.series.map((s) => {
  const fy28Val = s.values[idxFy28];
  const fy27Val = s.values[idxFy27];
  const isEarlyEnd = fy28Val === null;
  const terminal = fy28Val ?? fy27Val;
  const epsDenom = isEarlyEnd ? ANNUAL.eps[idxFy27] : ANNUAL.eps[idxFy28];
  const upsidePct = ((terminal - SCENARIOS.spotPrice) / SCENARIOS.spotPrice) * 100;
  const impliedPe = terminal / epsDenom;
  return tableRow(
    [
      tableCell(s.name, {
        color: s.name === "乐观" ? "positive" : s.name === "悲观" ? "negative" : "ink",
      }),
      isEarlyEnd ? `${fmtPrice(terminal, 0)}*` : fmtPrice(terminal, 0),
      tableCell(fmtSignedPct(upsidePct, 0), {
        color: upsidePct >= 0 ? "positive" : "negative",
      }),
      `${impliedPe.toFixed(1)}x`,
    ],
    { kind: s.name === "基准" ? "subtotal" : "data" },
  );
});

const scenariosPage = slidePage(
  "16:9",
  {
    id: "sec-scenarios",
    theme: "dark",
    bookmark: "12 情景估值",
    top: deckTop("12 情景估值  |  五情景股价路径"),
    bottom: deckFooter(
      `${COMPANY.author}情景模型；现价截至 ${COMPANY.date}`,
      "政策+ 情景不含 25Q2 阶段报价。*市场一致预期止于 FY27E。",
    ),
    eyebrow: "12  |  情景估值",
    title: "五大估值情景呈现显著非对称上行空间",
    lead: `FY28E 政策+（${fmtPrice(policyFy28, 0)}）与基准（${fmtPrice(baseFy28, 0)}）均较现价 ${fmtPrice(SCENARIOS.spotPrice)} 提供超 75% 上行空间；悲观情景（${fmtPrice(bearFy28, 0)}）下风险可控。`,
  },
  grid(
    {
      columns: [fr(2), fr(1)],
      rows: [fr(1), fr(1)],
      align: "stretch",
      valign: "stretch",
      label: "scenarios-grid",
    },
    [
      gridItem(
        { col: 0, row: 0, rowSpan: 2 },
        panel(
          { dividers: ["right"], label: "scenario-main-chart-mod" },
          flex(
            1,
            exhibitCard("16:9", {
              tag: "图表 17  |  多情景股价路径（美元/股）",
              title: "隐含股权价值演变轨迹（FY24–FY28E）",
              subtitle:
                "五大情景至 FY28E 的隐含股价路径，对比当前现价 ($84.50) 与 12个月目标价 ($118)。",
              body: chart(
                multiScenarioLines({
                  categories: SCENARIOS.categories,
                  forecastStart: SCENARIOS.forecastStart,
                  axisLabel: "美元/股",
                  valueFmt: "${:,.0f}",
                  endLabels: "nameAndValue",
                  series: [
                    lineSeries(SCENARIOS.series[0].name, SCENARIOS.series[0].values, {
                      color: "positive",
                      lineStyle: "solid",
                    }),
                    lineSeries(SCENARIOS.series[1].name, SCENARIOS.series[1].values, {
                      color: "series2",
                      lineStyle: "dashed",
                    }),
                    lineSeries(SCENARIOS.series[2].name, SCENARIOS.series[2].values, {
                      color: "series1",
                      lineStyle: "solid",
                    }),
                    lineSeries(SCENARIOS.series[3].name, SCENARIOS.series[3].values, {
                      color: "series3",
                      lineStyle: "dotted",
                    }),
                    lineSeries(SCENARIOS.series[4].name, SCENARIOS.series[4].values, {
                      color: "negative",
                      lineStyle: "dashed",
                    }),
                  ],
                  marks: [
                    valueBand(104, 130, {
                      label: "核心目标区间 ($104–$130)",
                      labelPlacement: "legend",
                      color: "positive",
                      opacity: 0.13,
                      edgeStyle: "dotted",
                    }),
                    referenceLine(SCENARIOS.spotPrice, {
                      label: `现价 ${fmtPrice(SCENARIOS.spotPrice)}`,
                      color: "warning",
                      lineStyle: "dashed",
                    }),
                    categoryLine(3, {
                      label: "26Q2 现价锚定",
                      color: "warning",
                      lineStyle: "dotted",
                    }),
                    pointMarker({
                      categoryIndex: idxFy26,
                      value: COMPANY.targetPrice12m,
                      shape: "diamond",
                      label: `12M 目标价 (${fmtPrice(COMPANY.targetPrice12m, 0)})`,
                      labelPlacement: "legend",
                      color: "positive",
                    }),
                    callout({
                      categoryIndex: idxFy28,
                      value: bullFy28,
                      text: `乐观 FY28E: ${fmtPrice(bullFy28, 0)}`,
                      color: "positive",
                    }),
                  ],
                }),
                { label: "chart-scenarios-main" },
              ),
              source: `现价参考 ${fmtPrice(SCENARIOS.spotPrice)} | 12个月目标价 ${fmtPrice(COMPANY.targetPrice12m)} 对应 FY26E 乐观 / FY27E 中段基准路径。`,
              label: "exhibit-scenarios-main",
            }),
          ),
        ),
      ),
      gridItem(
        { col: 1, row: 0 },
        panel(
          {
            dividers: ["left", "bottom"],
            title: "终值与对应市盈率",
            label: "scenario-table-mod",
          },
          stack({ gap: 5, align: "stretch" }, [
            table({
              tableStyle: "scenarioTable",
              label: "scenario-summary-table",
              columns: [
                tableColumn(fr(1.5), { align: "start" }),
                tableColumn(pt(46), { align: "end" }),
                tableColumn(pt(46), { align: "end" }),
                tableColumn(pt(40), { align: "end" }),
              ],
              headers: [
                tableHeaderRow([
                  tableCell("情景", { align: "start" }),
                  "目标终值",
                  "较现价",
                  "P/E",
                ]),
              ],
              rows: scenarioRows,
            }),
            text(
              "monoSmall",
              `${SCENARIOS.series.map((s) => `${s.name}：${scenarioDrivers[s.name] ?? ""}`).join(" · ")}。`,
            ),
          ]),
        ),
      ),
      gridItem(
        { col: 1, row: 1 },
        panel(
          {
            dividers: ["left", "top"],
            label: "scenario-clipped-mod",
          },
          flex(
            1,
            exhibitCard("16:9", {
              tag: "图表 18  |  核心价格窗口",
              title: "核心价格区间（$70–$140/股）",
              subtitle: "重点展示现价 ($84.50) 与 12个月目标价 ($118) 附近的多情景路径对比。",
              body: chart(
                multiScenarioLines({
                  categories: SCENARIOS.categories,
                  forecastStart: SCENARIOS.forecastStart,
                  valueFmt: "${:,.0f}",
                  yLim: [70, 140],
                  endLabels: "none",
                  legendLoc: "none",
                  series: [
                    lineSeries(SCENARIOS.series[0].name, SCENARIOS.series[0].values, {
                      color: "positive",
                    }),
                    lineSeries(SCENARIOS.series[1].name, SCENARIOS.series[1].values, {
                      color: "series2",
                      lineStyle: "dashed",
                    }),
                    lineSeries(SCENARIOS.series[2].name, SCENARIOS.series[2].values, {
                      color: "series1",
                    }),
                    lineSeries(SCENARIOS.series[3].name, SCENARIOS.series[3].values, {
                      color: "series3",
                      lineStyle: "dotted",
                    }),
                    lineSeries(SCENARIOS.series[4].name, SCENARIOS.series[4].values, {
                      color: "negative",
                      lineStyle: "dashed",
                    }),
                  ],
                  marks: [
                    referenceLine(SCENARIOS.spotPrice, {
                      color: "warning",
                      lineStyle: "dashed",
                    }),
                  ],
                }),
                { label: "chart-scenarios-clipped" },
              ),
              label: "exhibit-scenarios-clipped",
            }),
          ),
        ),
      ),
    ],
  ),
);

// ── 第 16 页：horizontalBars + groupedHorizontalBars 展板 ────────────────────
const peersPage = slidePage(
  "16:9",
  {
    id: "sec-peers",
    bookmark: "13 同业对标",
    top: deckTop("13 同业对标  |  估值倍数与经营画像"),
    bottom: deckFooter(
      `${COMPANY.author}；日历化 FY26E 市场一致预期倍数`,
      "同业中位数不含标的公司 MGS；倍数已按 FY26E 市场一致预期日历化。",
    ),
    eyebrow: "13  |  同业对标",
    title: `增速领跑行业但 EV/EBITDA 仍折价 ${(PEER_MEDIAN.evEbitdaFy26e - subjectPeer.evEbitdaFy26e).toFixed(1)}x`,
    lead: `FY26E 营收增速全行业第一（${fmtPct(subjectPeer.revGrowthFy26e)} 对比中位数 ${fmtPct(PEER_MEDIAN.revGrowthFy26e)}）、EBITDA 率最高（${fmtPct(subjectPeer.ebitdaMarginFy26e)}），而估值仅 ${subjectPeer.evEbitdaFy26e.toFixed(1)}x。`,
  },
  stack({ gap: 9, align: "stretch", label: "peers-stack" }, [
    flex(
      1,
      twoColPanels(
        panel(
          { dividers: ["right"], label: "peers-ev-ebitda-mod" },
          flex(
            1,
            exhibitCard("16:9", {
              tag: "图表 19  |  估值倍数",
              title: "EV / FY26E 经调整 EBITDA (x)",
              subtitle: "按 FY26E EV/EBITDA 倍数排序，对比同业中位数（19.4x）与标的折价。",
              body: chart(
                horizontalBars({
                  categories: peersByEvEbitda.map(shortPeerLabel),
                  values: peersByEvEbitda.map((p) => p.evEbitdaFy26e),
                  highlightIndex: mgsEvEbitdaIdx,
                  highlightLabel: "子午电网（标的）",
                  barLabel: "可比同业",
                  axisLabel: "EV / FY26E EBITDA (x)",
                  valueFmt: "{:.1f}x",
                  showValues: true,
                  legendLoc: "top",
                  marks: [
                    referenceLine(PEER_MEDIAN.evEbitdaFy26e, {
                      label: `中位 ${PEER_MEDIAN.evEbitdaFy26e.toFixed(1)}x`,
                      color: "accent",
                      lineStyle: "dashed",
                    }),
                    growthArrow({
                      startIndex: medianPeerEvIdx,
                      endIndex: mgsEvEbitdaIdx,
                      startValue: PEER_MEDIAN.evEbitdaFy26e,
                      endValue: subjectPeer.evEbitdaFy26e,
                      label: `折价 ${(subjectPeer.evEbitdaFy26e - PEER_MEDIAN.evEbitdaFy26e).toFixed(1)}x`,
                      color: "positive",
                    }),
                    callout({
                      categoryIndex: 0,
                      value: peersByEvEbitda[0]?.evEbitdaFy26e ?? 22.6,
                      text: "行业最高: 22.6x",
                      color: "series1",
                    }),
                  ],
                }),
                { label: "chart-peers-ev-ebitda" },
              ),
              source: `同业中位数（${PEER_MEDIAN.evEbitdaFy26e.toFixed(1)}x）不含标的公司 MGS（${subjectPeer.evEbitdaFy26e.toFixed(1)}x）。`,
              label: "exhibit-peers-ev-ebitda",
            }),
          ),
        ),
        panel(
          { dividers: ["left"], label: "peers-ops-mod" },
          flex(
            1,
            exhibitCard("16:9", {
              tag: "图表 20  |  经营画像",
              title: "FY26E 营收增速 vs. EBITDA 利润率 (%)",
              subtitle: "按 FY26E 营收增速排序，并列对比 EBITDA 利润率及 MGS 经常性收入占比。",
              body: chart(
                groupedHorizontalBars({
                  categories: peersByRevGrowth.map(shortPeerLabel),
                  axisLabel: "FY26E (%)",
                  valueFmt: "{:.1f}%",
                  showValues: true,
                  legendLoc: "top",
                  series: [
                    barSeries(
                      "营收增速 %",
                      peersByRevGrowth.map((p) => p.revGrowthFy26e),
                      { color: "series1" },
                    ),
                    barSeries(
                      "EBITDA 率 %",
                      peersByRevGrowth.map((p) => p.ebitdaMarginFy26e),
                      { color: "forecast" },
                    ),
                  ],
                  marks: [
                    valueBand(13.0, 19.5, {
                      label: "利润率区间",
                      labelPlacement: "legend",
                      color: "series2",
                      opacity: 0.13,
                      edgeStyle: "dotted",
                    }),
                    referenceLine(PEER_MEDIAN.revGrowthFy26e, {
                      label: `中位 ${PEER_MEDIAN.revGrowthFy26e.toFixed(0)}%`,
                      labelPlacement: "legend",
                      color: "accent",
                      lineStyle: "dashed",
                    }),
                    pointMarker({
                      categoryIndex: mgsRevGrowthIdx,
                      value: subjectPeer.recurringSharePct,
                      shape: "triangleUp",
                      label: "MGS 经常性占比",
                      labelPlacement: "legend",
                      color: "warning",
                    }),
                  ],
                }),
                { label: "chart-peers-ops" },
              ),
              source: `等效 Rule-of-40（营收增速 + EBITDA 率）：MGS ${(subjectPeer.revGrowthFy26e + subjectPeer.ebitdaMarginFy26e).toFixed(1)}% vs 同业中位 ${(PEER_MEDIAN.revGrowthFy26e + PEER_MEDIAN.ebitdaMarginFy26e).toFixed(1)}%。`,
              label: "exhibit-peers-ops",
            }),
          ),
        ),
        { label: "peers-grid" },
      ),
    ),
    takeawayBox(
      "16:9",
      [
        strong("估值错配机会："),
        `MGS 同时拥有行业第 1 的营收增速（${fmtPct(subjectPeer.revGrowthFy26e)}）、第 1 的 EBITDA 利润率（${fmtPct(subjectPeer.ebitdaMarginFy26e)}）以及第 2 的经常性收入占比（${fmtPct(subjectPeer.recurringSharePct)}），却仅以行业次低倍数交易。`,
      ],
      { tone: "primary", label: "peers-takeaway" },
    ),
  ]),
);

// ── 第 17 页：scatter + bubble 同业定位矩阵 ──────────────────────────────────
const peerMatrixPage = slidePage(
  "16:9",
  {
    id: "sec-peer-matrix",
    bookmark: "14 同业定位矩阵",
    top: deckTop("14 同业定位  |  估值分布与盈利质量矩阵"),
    bottom: deckFooter(
      `${COMPANY.author}；日历化 FY26E 市场一致预期倍数与市值`,
      "按经常性收入占比划分软件驱动（>=18%）与硬件同业；图形大小对应股权总市值。",
    ),
    eyebrow: "14  |  同业定位矩阵",
    title: "领先增速与盈利质量支撑软件重估空间",
    lead: `MGS 位于高增速、高利润率领先位置（营收增速 ${fmtPct(subjectPeer.revGrowthFy26e)}、EBITDA 率 ${fmtPct(subjectPeer.ebitdaMarginFy26e)}），而估值低于同业中位数；${fmtPrice(COMPANY.targetPrice12m, 0)} 目标价隐含 ${impliedEvEbitdaAtPt.toFixed(1)}x。`,
  },
  stack({ gap: 9, align: "stretch", label: "peer-matrix-stack" }, [
    flex(
      1,
      twoColPanels(
        panel(
          { dividers: ["right"], label: "peer-scatter-mod" },
          flex(
            1,
            exhibitCard("16:9", {
              tag: "图表 21  |  估值与增速分布",
              title: "EV / FY26E EBITDA (x) vs. 营收增速 (%)",
              subtitle: "按经常性收入占比划分同业，叠加中位数参考线、重估带与 $118 目标价标记。",
              body: chart(
                scatter({
                  xAxisLabel: "FY26E 营收增速 (%)",
                  yAxisLabel: "EV / FY26E EBITDA (x)",
                  xValueFmt: "{:.0f}%",
                  yValueFmt: "{:.1f}x",
                  legendLoc: "top",
                  series: [
                    scatterSeries(
                      "子午电网 (MGS)",
                      [
                        {
                          x: subjectPeer.revGrowthFy26e,
                          y: subjectPeer.evEbitdaFy26e,
                          label: subjectPeer.ticker,
                        },
                      ],
                      { color: "primary", shape: "diamond" },
                    ),
                    scatterSeries(
                      "软件驱动",
                      softwareLedPeers.map((p) => ({
                        x: p.revGrowthFy26e,
                        y: p.evEbitdaFy26e,
                        label: p.ticker,
                      })),
                      { color: "forecast", shape: "triangleUp" },
                    ),
                    scatterSeries(
                      "硬件同业",
                      hardwarePeers.map((p) => ({
                        x: p.revGrowthFy26e,
                        y: p.evEbitdaFy26e,
                        label: p.ticker,
                      })),
                      { color: "series5", shape: "circle" },
                    ),
                  ],
                  marks: [
                    yBand(PEER_MEDIAN.evEbitdaFy26e, 23.0, {
                      label: "重估区间",
                      labelPlacement: "legend",
                      color: "forecast",
                      opacity: 0.1,
                      edgeStyle: "dotted",
                    }),
                    xReferenceLine(PEER_MEDIAN.revGrowthFy26e, {
                      label: `中位 ${fmtPct(PEER_MEDIAN.revGrowthFy26e)}`,
                      color: "accent",
                      lineStyle: "dashed",
                    }),
                    yReferenceLine(PEER_MEDIAN.evEbitdaFy26e, {
                      label: `中位 ${PEER_MEDIAN.evEbitdaFy26e.toFixed(1)}x`,
                      color: "accent",
                      lineStyle: "dashed",
                    }),
                    xyPointMarker({
                      x: subjectPeer.revGrowthFy26e,
                      y: impliedEvEbitdaAtPt,
                      shape: "plus",
                      label: `MGS $118 目标价 (${impliedEvEbitdaAtPt.toFixed(1)}x)`,
                      color: "positive",
                    }),
                    xyCallout({
                      x: subjectPeer.revGrowthFy26e,
                      y: subjectPeer.evEbitdaFy26e,
                      text: `现价 ${subjectPeer.evEbitdaFy26e.toFixed(1)}x (-${(PEER_MEDIAN.evEbitdaFy26e - subjectPeer.evEbitdaFy26e).toFixed(1)}x)`,
                      color: "primary",
                    }),
                  ],
                }),
                { label: "chart-peer-scatter" },
              ),
              source: `软件驱动同业为经常性收入占比 >=18% 的企业（STEMX、HELI）；MGS $118 目标价隐含 ${impliedEvEbitdaAtPt.toFixed(1)}x FY26E EBITDA。`,
              label: "exhibit-peer-scatter",
            }),
          ),
        ),
        panel(
          { dividers: ["left"], label: "peer-bubble-mod" },
          flex(
            1,
            exhibitCard("16:9", {
              tag: "图表 22  |  质量与规模矩阵",
              title: "FY26E EBITDA 利润率 (%) vs. 营收增速 (%)",
              subtitle: "图形按总市值 ($B) 比例缩放，叠加 20%+ 高增速带与 Rule-of-40 标注。",
              body: chart(
                bubble({
                  xAxisLabel: "FY26E 营收增速 (%)",
                  yAxisLabel: "FY26E EBITDA 利润率 (%)",
                  xValueFmt: "{:.0f}%",
                  yValueFmt: "{:.0f}%",
                  sizeLabel: "总市值",
                  sizeFmt: "${:.1f}B",
                  sizeLegendLoc: "bottom",
                  legendLoc: "top",
                  series: [
                    bubbleSeries(
                      "子午电网 (MGS)",
                      [
                        {
                          x: subjectPeer.revGrowthFy26e,
                          y: subjectPeer.ebitdaMarginFy26e,
                          size: subjectPeer.marketCapB,
                          label: subjectPeer.ticker,
                        },
                      ],
                      { color: "primary" },
                    ),
                    bubbleSeries(
                      "软件驱动",
                      softwareLedPeers.map((p) => ({
                        x: p.revGrowthFy26e,
                        y: p.ebitdaMarginFy26e,
                        size: p.marketCapB,
                        label: p.ticker,
                      })),
                      { color: "forecast" },
                    ),
                    bubbleSeries(
                      "硬件同业",
                      hardwarePeers.map((p) => ({
                        x: p.revGrowthFy26e,
                        y: p.ebitdaMarginFy26e,
                        size: p.marketCapB,
                        label: p.ticker,
                      })),
                      { color: "series5" },
                    ),
                  ],
                  marks: [
                    xBand(20.0, 35.0, {
                      label: "20%+ 高增速",
                      labelPlacement: "legend",
                      color: "positive",
                      opacity: 0.1,
                      edgeStyle: "dotted",
                    }),
                    xReferenceLine(PEER_MEDIAN.revGrowthFy26e, {
                      label: `中位 ${fmtPct(PEER_MEDIAN.revGrowthFy26e)}`,
                      color: "accent",
                      lineStyle: "dashed",
                    }),
                    yReferenceLine(PEER_MEDIAN.ebitdaMarginFy26e, {
                      label: `中位 ${fmtPct(PEER_MEDIAN.ebitdaMarginFy26e)}`,
                      color: "accent",
                      lineStyle: "dashed",
                    }),
                    xyCallout({
                      x: subjectPeer.revGrowthFy26e,
                      y: subjectPeer.ebitdaMarginFy26e,
                      text: `Rule-of-40: ${(subjectPeer.revGrowthFy26e + subjectPeer.ebitdaMarginFy26e).toFixed(1)}%`,
                      color: "primary",
                    }),
                  ],
                }),
                { label: "chart-peer-bubble" },
              ),
              source: `大小按股权总市值缩放（$2.4B–$9.1B；MGS $${subjectPeer.marketCapB.toFixed(1)}B 对比同业中位 $${PEER_MEDIAN.marketCapB.toFixed(1)}B）。`,
              label: "exhibit-peer-bubble",
            }),
          ),
        ),
        { label: "peer-matrix-grid" },
      ),
    ),
    takeawayBox(
      "16:9",
      [
        strong("双维度估值空间："),
        `MGS 以行业第一的 Rule-of-40（${(subjectPeer.revGrowthFy26e + subjectPeer.ebitdaMarginFy26e).toFixed(1)}%）交易于远低于 Helion 的市值体量（$${subjectPeer.marketCapB.toFixed(1)}B 对比 $9.1B）；估值向 ${impliedEvEbitdaAtPt.toFixed(1)}x 重估即对应 ${fmtPrice(COMPANY.targetPrice12m, 0)} 目标价。`,
      ],
      { tone: "primary", label: "peer-matrix-takeaway" },
    ),
  ]),
);

// ── 第 18 页：footballField 估值汇总（深色主题） ─────────────────────────────
const RANGE_TONE_COLOR: Readonly<Record<(typeof VALUATION_RANGES)[number]["tone"], string>> = {
  muted: "series5",
  primary: "series1",
  forecast: "forecast",
  target: "positive",
};

const valuationSummaryRows: TableRowSpec[] = VALUATION_RANGES.map((r) => {
  const isPoint = r.low === r.high;
  const mid = r.midpoint ?? (r.low + r.high) / 2;
  const midUpsidePct = ((mid - COMPANY.spotPrice) / COMPANY.spotPrice) * 100;
  return tableRow(
    [
      tableCell(isPoint ? strong(r.shortLabel) : r.shortLabel, {
        color: isPoint ? "positive" : "ink",
      }),
      isPoint ? fmtPrice(r.low, 0) : `${fmtPrice(r.low, 0)}–${fmtPrice(r.high, 0)}`,
      fmtPrice(mid, 0),
      tableCell(fmtSignedPct(midUpsidePct, 0), {
        color: midUpsidePct >= 0 ? "positive" : "negative",
      }),
    ],
    { kind: isPoint ? "subtotal" : "data" },
  );
});

const valuationRangePage = slidePage(
  "16:9",
  {
    id: "sec-valuation-range",
    theme: "dark",
    bookmark: "15 估值汇总",
    top: deckTop("15 估值汇总  |  足球场交叉验证"),
    bottom: deckFooter(
      `${COMPANY.author}估值模型；摊薄股本 ${COMPANY.dilutedSharesM.toFixed(1)}M 股，净现金 ${fmtDollarM(COMPANY.netCashM)}`,
      "各项估值区间基于 FY26E–FY27E 盈利预测与可比倍数构建；12M 目标价为综合承销估值。",
    ),
    eyebrow: "15  |  估值交叉验证",
    title: `多方法估值锚定 ${fmtPrice(COMPANY.targetPrice12m, 0)} 目标价（${fmtSignedPct(COMPANY.targetUpsidePct)}）`,
    lead: `六种独立估值方法集中于 $104–$132/股（现价 ${fmtPrice(COMPANY.spotPrice)}），共同支撑 ${fmtPrice(COMPANY.targetPrice12m)} 的 12 个月承销目标价。`,
  },
  twoColPanels(
    panel(
      { dividers: ["right"], label: "football-field-mod" },
      flex(
        1,
        exhibitCard("16:9", {
          tag: "图表 23  |  足球场估值图（美元 / 摊薄股）",
          title: "各估值方法隐含每股价值区间",
          subtitle: "交易区间、同业倍数、DCF 与 SOTP 估值对比现价 ($84.50) 及目标价 ($118)。",
          body: chart(
            footballField({
              axisLabel: "美元/股",
              valueFmt: "${:,.0f}",
              rangeLabel: "隐含区间",
              midpointLabel: "中值 / 中位数",
              showValues: true,
              legendLoc: "top",
              ranges: VALUATION_RANGES.map((r) =>
                footballFieldRange(r.label, r.low, r.high, {
                  midpoint: r.midpoint,
                  color: RANGE_TONE_COLOR[r.tone],
                }),
              ),
              marks: [
                valueBand(104, 132, {
                  label: "核心价值带 ($104–$132)",
                  labelPlacement: "legend",
                  color: "positive",
                  opacity: 0.14,
                  edgeStyle: "dotted",
                }),
                referenceLine(COMPANY.spotPrice, {
                  label: `现价 ${fmtPrice(COMPANY.spotPrice)}`,
                  color: "warning",
                  lineStyle: "dashed",
                }),
                referenceLine(COMPANY.targetPrice12m, {
                  label: `目标 ${fmtPrice(COMPANY.targetPrice12m, 0)}`,
                  color: "positive",
                  lineStyle: "solid",
                }),
                categoryLine(5, {
                  position: "start",
                  label: "↓ 内在估值 / DCF",
                  color: "forecast",
                  lineStyle: "dashed",
                }),
                growthArrow({
                  startIndex: 0,
                  endIndex: 7,
                  startValue: COMPANY.spotPrice,
                  endValue: COMPANY.targetPrice12m,
                  label: `+${fmtPrice(COMPANY.targetUpsideDollar)} (${fmtSignedPct(COMPANY.targetUpsidePct)})`,
                }),
              ],
            }),
            { label: "chart-football-field" },
          ),
          source: `EV 转股权价值加回净现金 ${fmtDollarM(COMPANY.netCashM)}（$${(COMPANY.netCashM / COMPANY.dilutedSharesM).toFixed(2)}/股），对应 ${COMPANY.dilutedSharesM.toFixed(1)}M 摊薄股本。`,
          label: "exhibit-football-field",
        }),
      ),
    ),
    panel(
      {
        fill: "surface",
        tag: "综合矩阵",
        title: "估值方法汇总 ($/股)",
        subtitle: `中值对比现价 ${fmtPrice(COMPANY.spotPrice)}`,
        footer: "完整同业估值倍数对比见第 13–14 章。",
        label: "football-summary-mod",
      },
      stack({ gap: 4, align: "stretch" }, [
        table({
          tableStyle: "scenarioTable",
          label: "football-summary-table",
          columns: [
            tableColumn(fr(1.5), { align: "start" }),
            tableColumn(pt(58), { align: "end" }),
            tableColumn(pt(34), { align: "end" }),
            tableColumn(pt(40), { align: "end" }),
          ],
          headers: [
            tableHeaderRow([tableCell("估值方法", { align: "start" }), "区间", "中值", "较现价"]),
          ],
          rows: valuationSummaryRows,
        }),
        box(
          {
            fill: "accentTint",
            stroke: { weight: 0.6, color: "secondary" },
            padding: [5, 8],
            radius: 3,
          },
          stack({ gap: 1.4 }, [
            text("cardKicker", "关键估值假设"),
            ...VALUATION_RANGES.slice(2, 7).map((r) =>
              text("darkListTiny", [strong(`${r.shortLabel}：`), r.basis]),
            ),
          ]),
        ),
        statRow(
          "$118 目标价隐含 EV",
          fmtDollarM(COMPANY.targetPrice12m * COMPANY.dilutedSharesM - COMPANY.netCashM),
          "primary",
        ),
        hRule({ weight: 0.35, color: "borderLight" }),
        statRow(
          "隐含 FY26E EV/EBITDA",
          `${((COMPANY.targetPrice12m * COMPANY.dilutedSharesM - COMPANY.netCashM) / ebitdaFy26).toFixed(1)}x`,
        ),
        hRule({ weight: 0.35, color: "borderLight" }),
        statRow(
          "隐含 FY27E EV/EBITDA",
          `${((COMPANY.targetPrice12m * COMPANY.dilutedSharesM - COMPANY.netCashM) / ANNUAL.ebitda[idxFy27]).toFixed(1)}x`,
          "positive",
        ),
      ]),
    ),
    { weights: [8, 4], label: "valuation-range-grid" },
  ),
);

// ── 第 19 页：混合运营模式与硬件栈（原生 f10 卡片 + SVG 架构图 + 实景照片） ──
const tierCard = (
  slug: string,
  kicker: string,
  titleStr: string,
  revM: number,
  gmPct: number,
  detail: string,
  ruleStyle: "dashed" | "dotted",
  tint: string,
): NodeSpec =>
  box(
    {
      fill: tint,
      stroke: { weight: 0.6, color: "borderStrong" },
      radius: 6,
      clip: true,
      opacity: 0.96,
      padding: [9, 11],
      label: `tier-card-${slug}`,
    },
    stack({ gap: 4.5, align: "stretch" }, [
      text("cardKicker", kicker),
      text("cardBody", strong(titleStr), { color: "ink" }),
      hRule({ weight: 0.55, color: "borderStrong", style: ruleStyle }),
      row({ justify: "space-between", valign: "center" }, [
        text("cardMetric", fmtDollarM(revM)),
        text("monoSmall", `毛利率 ${fmtPct(gmPct)}`, { color: "positive", align: "end" }),
      ]),
      text("monoSmall", detail),
    ]),
  );

const architecturePage = slidePage(
  "16:9",
  {
    id: "sec-architecture",
    bookmark: "16 平台架构",
    top: deckTop("16 平台架构  |  硬件与 GridOS 技术栈"),
    bottom: deckFooter(
      `${COMPANY.name}技术简报；${COMPANY.author}区域结构预测`,
      "场站运营指标统计口径覆盖北美、欧洲及亚太 142 座已投运公用事业级储能场站。",
    ),
    eyebrow: "16  |  平台架构",
    title: "垂直整合技术栈夯实高毛利软件护城河",
    lead: `已投运 ${COMPANY.deployedSites} 座公用事业级场站横跨三大核心电力市场，平均可用率达 ${fmtPct(COMPANY.availabilityPct)}。`,
  },
  row({ gap: 16, valign: "stretch", label: "arch-main-row" }, [
    flex(
      1.42,
      stack({ gap: 12, align: "stretch", label: "arch-left-col" }, [
        box(
          {
            fill: "cardFill",
            stroke: { weight: 0.7, color: "borderStrong" },
            radius: 8,
            clip: true,
            padding: [12, 14],
            label: "svg-diagram-card",
          },
          stack({ gap: 8, align: "stretch" }, [
            row({ justify: "space-between", valign: "center" }, [
              stack({ gap: 1 }, [
                text("cardKicker", "系统控制架构"),
                text("moduleTitle", "三层构网型储能控制架构"),
              ]),
              box(
                {
                  fill: "accentTint",
                  stroke: { weight: 0.45, color: "secondary" },
                  radius: 3,
                  padding: [3, 7],
                },
                text("monoSmall", "< 8 ms 虚拟惯量", { color: "primary" }),
              ),
            ]),
            hRule({ weight: 0.5, color: "borderLight", style: "dashed" }),
            box(
              {
                fill: "canvas",
                radius: 4,
                padding: [6, 8],
                stroke: { weight: 0.4, color: "borderLight" },
                align: "center",
                valign: "center",
              },
              image("gridArchitecture", {
                width: 396,
                fit: "contain",
                label: "grid-arch-svg",
              }),
            ),
            text("monoSmall", "端到端遥测链路贯通云端智能竞价优化与边缘侧 <8 ms 自主下垂控制。"),
          ]),
        ),
        flex(
          1,
          row({ gap: 10, valign: "stretch", label: "tier-cards-row" }, [
            flex(
              1,
              tierCard(
                "layer01",
                "层级 01  |  云端",
                SEGMENTS[2].name,
                SEGMENTS[2].fy26e,
                SEGMENTS[2].grossMarginFy26e,
                `92% 搭载率 · ${COMPANY.gridOsNdrPct}% NDR · 7.4 年均期`,
                "dashed",
                "forecastTint",
              ),
            ),
            flex(
              1,
              tierCard(
                "layer02",
                "层级 02  |  边缘",
                SEGMENTS[1].name,
                SEGMENTS[1].fy26e,
                SEGMENTS[1].grossMarginFy26e,
                "SiC 逆变器 · <8 ms 虚拟惯量响应",
                "dotted",
                "accentTint",
              ),
            ),
            flex(
              1,
              tierCard(
                "layer03",
                "层级 03  |  储能",
                SEGMENTS[0].name,
                SEGMENTS[0].fy26e,
                SEGMENTS[0].grossMarginFy26e,
                "模块化液冷 LFP · 电芯成本传导",
                "dashed",
                "surface",
              ),
            ),
          ]),
        ),
      ]),
    ),

    flex(
      1,
      stack({ gap: 12, align: "stretch", label: "arch-right-col" }, [
        box(
          {
            fill: "cardFill",
            stroke: { weight: 0.7, color: "borderStrong" },
            radius: 8,
            clip: true,
            label: "inverter-photo-card",
          },
          stack({ align: "stretch" }, [
            box(
              { height: 142, align: "stretch", valign: "stretch", label: "inverter-photo-slot" },
              layer([
                layerItem(
                  { align: "stretch", valign: "stretch" },
                  image("inverterModule", { fit: "cover", label: "inverter-photo" }),
                ),
                layerItem(
                  { align: "start", valign: "end", inset: [0, 10, 8, 10] },
                  box(
                    {
                      fill: "#0B1E33CC",
                      radius: 3,
                      padding: [3, 7],
                      opacity: 0.92,
                    },
                    text(
                      "captionBadge",
                      `模块化 SiC 逆变器机柜  |  ${COMPANY.deployedSites} 座场站`,
                    ),
                  ),
                ),
              ]),
            ),
            box(
              { padding: [7, 11], fill: "surface" },
              row({ justify: "space-between", valign: "center" }, [
                text("monoSmall", "休斯敦与鹿特丹产线利用率：84%"),
                text("monoSmall", `可用率 ${fmtPct(COMPANY.availabilityPct)}`, {
                  color: "positive",
                  align: "end",
                }),
              ]),
            ),
          ]),
        ),
        flex(
          1,
          box(
            {
              fill: "cardFill",
              stroke: { weight: 0.65, color: "borderStrong" },
              radius: 8,
              clip: true,
              padding: [11, 13],
              label: "regional-mix-card",
            },
            stack({ gap: 5, align: "stretch" }, [
              row({ justify: "space-between", valign: "center" }, [
                text("cardKicker", "FY26E 区域营收结构"),
                text("monoSmall", `在手订单 ${totalRegBacklogGwh.toFixed(1)} GWh`, {
                  align: "end",
                }),
              ]),
              hRule({ weight: 0.5, color: "borderLight", style: "dotted" }),
              ...REGIONAL_MIX_FY26E.map((r) =>
                stack({ gap: 2.5, align: "stretch" }, [
                  row({ justify: "space-between", valign: "center" }, [
                    text("cardBody", strong(r.region)),
                    text("monoSmall", `${fmtDollarM(r.revM)} (${fmtPct(r.sharePct, 0)})`, {
                      color: "primary",
                      align: "end",
                    }),
                  ]),
                  box(
                    {
                      height: 5.5,
                      fill: "borderLight",
                      radius: 2,
                      clip: true,
                      align: "stretch",
                      valign: "stretch",
                    },
                    row({ valign: "stretch" }, [
                      r.sharePct > 0 &&
                        flex(
                          r.sharePct,
                          box({
                            fill:
                              r.sharePct > 50
                                ? "primary"
                                : r.sharePct > 20
                                  ? "forecast"
                                  : "series2",
                          }),
                        ),
                      r.sharePct < 100 && flex(100 - r.sharePct, box({})),
                    ]),
                  ),
                  row({ justify: "space-between" }, [
                    text("monoSmall", `在手订单：${r.backlogGwh.toFixed(1)} GWh`),
                    text("monoSmall", `同比 ${fmtSignedPct(r.yoyPct)}`, {
                      color: "positive",
                      align: "end",
                    }),
                  ]),
                ]),
              ),
              spring(1),
              hRule({ weight: 0.45, color: "borderStrong", style: "dotted" }),
              row({ justify: "space-between", valign: "center" }, [
                text("cardBody", strong("全球合计 (FY26E)")),
                text(
                  "cardBody",
                  strong(`${fmtDollarM(totalRegRevM)}  |  ${fmtSignedPct(weightedRegYoyPct)}`),
                  { color: "primary", align: "end" },
                ),
              ]),
            ]),
          ),
        ),
      ]),
    ),
  ]),
);

// ── 第 20 页：结语与重要信息披露 ─────────────────────────────────────────────
const closingPage = slidePage(
  "16:9",
  {
    id: "closing",
    bookmark: "重要披露",
    top: {
      left: { kind: "branding", title: COMPANY.name, subtitle: "信息披露与机构联络" },
      right: COMPANY.date,
    },
    bottom: { kind: "disclaimer", runs: DISCLAIMER_TEXT },
  },
  stack({ gap: 16, align: "center", justify: "center", label: "closing-center-stack" }, [
    spring(0.85),
    image("markDark", { height: 41, label: "closing-logo" }),
    box(
      { maxWidth: 680, align: "center" },
      heroBlock("16:9", {
        align: "center",
        valign: "top",
        eyebrow: COMPANY.author,
        title: `${COMPANY.legalName} — 研究联络`,
        titleScale: "section",
        subtitle: `如需获取 ${COMPANY.ticker} 底层财务预测模型与并网队列数据集，\n或预约分析师路演，请联系电力基础设施研究团队。`,
        meta: [
          {
            label: "研究门户",
            value: link(COMPANY.contactUrl, "northbridge.example/research/mgs-fy26"),
          },
          {
            label: "分析师邮箱",
            value: link(`mailto:${COMPANY.contactEmail}`, COMPANY.contactEmail),
          },
          {
            label: "备忘录编号",
            value: span({ fontRole: "mono" }, COMPANY.memoId),
          },
        ],
        note: [
          "快速跳转：",
          link("#cover", "封面"),
          "  ·  ",
          link("#toc", "目录"),
          "  ·  ",
          link("#exec-summary", "执行摘要"),
          "  ·  ",
          link("#sec-pnl-flow", "损益流向"),
          "  ·  ",
          link("#sec-valuation-range", "足球场估值"),
          "  ·  ",
          link("#sec-architecture", "平台架构"),
        ],
        label: "closing-hero",
      }),
    ),
    spring(1.15),
  ]),
);

// ── 组装 BuiltDocument ───────────────────────────────────────────────────────
const spec = document({
  metadata: {
    title: `${COMPANY.name} (${COMPANY.ticker}) — 投资委员会演示文稿`,
    author: COMPANY.author,
    subject: `${COMPANY.sector} — ${COMPANY.memoId}`,
    keywords: ["子午电网系统", "MGS", "电网储能", "股票研究"],
  },
  defaultPageSize: FORMAT_METRICS["16:9"].pageSize,
  themes: {
    light: lightTheme,
    dark: darkTheme,
  },
  defaultTheme: "light",
  pages: [
    coverPage,
    tocPage,
    sectionExecPage,
    execSummaryPage,
    financialsPage,
    trajectoryPage,
    mixMarginsPage,
    revenueCompositionPage,
    bridgesPage,
    marginMixPage,
    profitPoolPage,
    marginFlowPage,
    pnlFlowPage,
    allocationMapPage,
    scenariosPage,
    peersPage,
    peerMatrixPage,
    valuationRangePage,
    architecturePage,
    closingPage,
  ],
});

const doc: BuiltDocument = builtDocument({
  spec,
  assets: {
    coverSubstation: assetFile("assets/cover-substation.jpg"),
    inverterModule: assetFile("assets/inverter-module.jpg"),
    markLight: assetFile("assets/meridian-mark-light.svg"),
    markDark: assetFile("assets/meridian-mark-dark.svg"),
    gridArchitecture: assetFile("assets/grid-architecture.svg"),
  },
});

export default doc;
