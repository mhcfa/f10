import {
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
  pageNumber,
  pageRef,
  pageSize,
  pie,
  pieSlice,
  pointMarker,
  pt,
  referenceLine,
  row,
  scatter,
  scatterSeries,
  solidBorder,
  span,
  spring,
  stack,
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

// ── Derived metrics from data.ts (single source of truth) ─────────────────────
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
const totalRegSharePct = REGIONAL_MIX_FY26E.reduce((sum, r) => sum + r.sharePct, 0);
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
const segGpFy26M = SEGMENTS.map((s) => Math.round((s.fy26e * s.grossMarginFy26e) / 100));
const totalGpFy26M = segGpFy26M.reduce((sum, v) => sum + v, 0);
const recGpFy26M = (segGpFy26M[2] ?? 0) + (segGpFy26M[3] ?? 0);
const recGpShareFy26Pct = (recGpFy26M / totalGpFy26M) * 100;
const gridOsRevShareFy26Pct = (SEGMENTS[2].fy26e / revFy26) * 100;
const gridOsGpShareFy26Pct = ((segGpFy26M[2] ?? 0) / totalGpFy26M) * 100;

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

// ── Themes (extended from local 16:9 light & dark base themes) ───────────────
const sharedCardTextStyles: Readonly<Record<string, TextStylePatch>> = {
  monoSmall: {
    fontRole: "mono",
    size: 7.5,
    weight: 400,
    leading: 10.5,
    color: "muted",
    tnum: true,
  },
  cardKicker: {
    fontRole: "sans",
    size: 7.5,
    weight: 600,
    leading: 9.5,
    color: "secondary",
    letterSpacing: 0.8,
  },
  cardMetric: {
    fontRole: "sans",
    size: 14,
    weight: 600,
    leading: 17,
    color: "primary",
    tnum: true,
  },
  cardBody: {
    fontRole: "sans",
    size: 8.5,
    weight: 400,
    leading: 12,
    color: "body",
    tnum: true,
    strongWeight: 600,
  },
};

const lightTheme = extendTheme(DECK_LIGHT_THEME, {
  colors: {
    accentTint: "#EBF2F8",
    forecastTint: "#EEF6F5",
    subjectTint: "#E6EFF8",
    gradStart: "#D7E8F7",
    gradEnd: "#E6F4F1",
    coverTeal: "#3FB6A8",
    coverSky: "#7CB7EE",
  },
  textStyles: {
    body: {
      size: 8.0,
      leading: 10.6,
    },
    coverSerifTitle: {
      fontRole: "serif",
      size: 38,
      weight: 400,
      leading: 42.5,
      color: "#FFFFFF",
      letterSpacing: -0.5,
      strongWeight: 700,
    },
    coverSerifSubtitle: {
      extends: "coverSerifTitle",
      size: 14.5,
      leading: 20.5,
      color: "#DCE7F3",
      letterSpacing: null,
      strongWeight: null,
      italic: true,
    },
    coverKicker: {
      extends: "cardKicker",
      size: 8.5,
      leading: 11,
      color: "#7CB7EE",
      letterSpacing: 1.5,
    },
    coverBadge: {
      extends: "monoSmall",
      weight: 700,
      leading: 10,
      color: "#061422",
      letterSpacing: 0.7,
    },
    coverMetaLabel: {
      extends: "monoSmall",
      size: 7.2,
      leading: 9.5,
      color: "#9EB7D0",
      letterSpacing: 0.7,
      tnum: null,
    },
    coverMetaValue: {
      extends: "cardMetric",
      size: 10,
      leading: 13,
      color: "#FFFFFF",
    },
    ...sharedCardTextStyles,
    captionBadge: {
      extends: "coverBadge",
      size: 7.2,
      leading: 9.5,
      color: "#FFFFFF",
      letterSpacing: 0.5,
    },
    tblSeg: {
      extends: "cardBody",
      size: 8.3,
      leading: 11.2,
      color: "ink",
    },
    tblSegHeader: {
      extends: "tblSeg",
      size: 8,
      weight: 600,
      leading: 10.5,
      color: "primary",
      strongWeight: null,
    },
    tblSegSection: {
      extends: "tblSegHeader",
      letterSpacing: 0.3,
    },
    tblSegSub: {
      extends: "tblSeg",
      weight: 600,
      strongWeight: null,
    },
    tblSegTotal: {
      extends: "tblSegSub",
      size: 8.5,
      weight: 700,
      leading: 11.5,
    },
    tblSched: {
      extends: "tblSeg",
      size: 7.9,
      leading: 10.2,
    },
    tblSchedHeader: {
      extends: "tblSegHeader",
      size: 7.8,
      leading: 10,
    },
    tblSchedSection: {
      extends: "tblSchedHeader",
      size: 7.6,
      leading: 9.8,
      letterSpacing: 0.4,
    },
    tblSchedSub: {
      extends: "tblSched",
      weight: 600,
      strongWeight: null,
    },
    tblSchedTotal: {
      extends: "tblSchedSub",
      size: 8.1,
      weight: 700,
      leading: 10.5,
    },
    tblPeer: {
      extends: "tblSeg",
      size: 8.6,
      leading: 11.5,
    },
    tblPeerHeader: {
      extends: "tblSegHeader",
    },
    tblPeerSub: {
      extends: "tblPeer",
      weight: 600,
      strongWeight: null,
    },
    tblPeerTotal: {
      extends: "tblPeerSub",
      weight: 700,
      color: "primary",
    },
  },
  tableStyles: {
    regular: {
      cellPadding: [4.8, 4.5],
      headerPadding: [4.2, 4.5],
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
      cellPadding: [3.2, 4.5],
      headerPadding: [3.8, 4.5],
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
    appendixRegular: {
      extends: "regular",
      cellPadding: [4.2, 5],
      headerPadding: [4, 5],
      textStyle: "tblPeer",
      headerTextStyle: "tblPeerHeader",
      sectionTextStyle: "tblPeerHeader",
      subtotalTextStyle: "tblPeerSub",
      totalTextStyle: "tblPeerTotal",
      sectionFill: null,
      sectionTop: null,
      sectionBottom: null,
      subtotalTop: dashedBorder(0.65, "secondary"),
      subtotalBottom: doubleBorder(0.7, 1.5, "primary"),
      totalTop: solidBorder(0.75, "primary"),
    },
    regionalCompact: {
      extends: "regular",
      cellPadding: [3.6, 5],
      headerPadding: [3.5, 5],
      sectionTextStyle: null,
      sectionFill: null,
      subtotalFill: null,
      topRule: solidBorder(0.9, "primary"),
      bottomRule: doubleBorder(0.6, 1.2, "primary"),
      headerRowRule: null,
      headerBottom: solidBorder(0.6, "primary"),
      rowRule: solidBorder(0.3, "borderLight"),
      sectionTop: null,
      sectionBottom: null,
      subtotalTop: null,
      subtotalBottom: null,
      totalTop: dashedBorder(0.55, "secondary"),
      colRule: solidBorder(0.3, "borderLight"),
    },
  },
});

const darkTheme = extendTheme(DECK_DARK_THEME, {
  colors: {
    accentTint: "#1E2E3F",
    forecastTint: "#183330",
    subjectTint: "#203347",
    gradStart: "#1F354D",
    gradEnd: "#193A36",
  },
  textStyles: {
    ...sharedCardTextStyles,
    darkListTiny: {
      extends: "cardBody",
      size: 7.8,
      leading: 10.5,
      color: "lead",
    },
    tblDark: {
      extends: "cardBody",
      size: 7.9,
      leading: 10.5,
      color: "ink",
    },
    tblDarkHeader: {
      extends: "tblDark",
      size: 7.4,
      weight: 600,
      leading: 9.5,
      color: "primary",
      strongWeight: null,
    },
    tblDarkSub: {
      extends: "tblDark",
      weight: 600,
      strongWeight: null,
    },
  },
  tableStyles: {
    scenarioTable: {
      cellPadding: [2.3, 4.5],
      headerPadding: [2.8, 4.5],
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

// ── Shared chrome & TOC helpers ──────────────────────────────────────────────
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
          box({ width: 36 }, text("tocHeader", "SEC.")),
          flex(1, text("tocHeader", "SECTION")),
          text("tocHeader", "PG", { align: "end" }),
        ]),
      ),
      ...colEntries.map((entry, idx) => {
        const href = `#${entry.target}`;
        const isLast = idx === colEntries.length - 1;
        return box(
          {
            padding: [9, 4.5],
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

// ── Page 1: Cover (raw full-bleed layer) ─────────────────────────────────────
const coverPage = page(
  {
    id: "cover",
    pageNumber: "i",
    bookmark: "Cover",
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
            text("coverBadge", `${COMPANY.rating}  |  PT ${fmtPrice(COMPANY.targetPrice12m, 0)}`),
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
          { maxWidth: 640, label: "cover-headline-box" },
          stack({ gap: 10, align: "start" }, [
            text("coverKicker", "EQUITY INVESTMENT COMMITTEE MEMORANDUM"),
            box({ width: 54, height: 2.5, fill: "#3FB6A8" }),
            text("coverSerifTitle", `${COMPANY.name}\nGrid-Forming Scale at an Inflection`),
            text(
              "coverSerifSubtitle",
              `Software-attached utility storage lifting FY\u00A02026E revenue to ${fmtDollarM(revFy26)} (${fmtSignedPct(revYoyFy26Pct)} YoY) and initiating a self-funded cash-flow cycle — ${fmtPrice(COMPANY.targetPrice12m)} 12-month target (${fmtSignedPct(COMPANY.targetUpsidePct)} upside).`,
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
              text("coverMetaLabel", "TICKER"),
              text("coverMetaValue", COMPANY.ticker),
            ]),
            vRule({ weight: 0.5, color: "#7CB7EE40" }),
            stack({ gap: 2 }, [
              text("coverMetaLabel", "RATING / SPOT"),
              text("coverMetaValue", `${COMPANY.rating} (${fmtPrice(COMPANY.spotPrice)})`),
            ]),
            vRule({ weight: 0.5, color: "#7CB7EE40" }),
            stack({ gap: 2 }, [
              text("coverMetaLabel", "12M TARGET / UPSIDE"),
              text(
                "coverMetaValue",
                `${fmtPrice(COMPANY.targetPrice12m)} (${fmtSignedPct(COMPANY.targetUpsidePct)})`,
              ),
            ]),
            vRule({ weight: 0.5, color: "#7CB7EE40" }),
            stack({ gap: 2 }, [
              text("coverMetaLabel", "DATE"),
              text("coverMetaValue", COMPANY.date),
            ]),
            vRule({ weight: 0.5, color: "#7CB7EE40" }),
            stack({ gap: 2 }, [
              text("coverMetaLabel", "MEMO ID"),
              text("coverMetaValue", COMPANY.memoId),
            ]),
            vRule({ weight: 0.5, color: "#7CB7EE40" }),
            stack({ gap: 2 }, [
              text("coverMetaLabel", "AUTHOR"),
              text("coverMetaValue", COMPANY.author),
            ]),
          ]),
        ),
      ]),
    ),
  ]),
);

// ── Page 2: Contents ─────────────────────────────────────────────────────────
const tocPage = slidePage(
  "16:9",
  {
    id: "toc",
    pageNumber: "ii",
    bookmark: "Contents",
    top: {
      left: { kind: "branding", title: COMPANY.name, subtitle: "Investment Committee Memorandum" },
      right: COMPANY.memoId,
    },
    bottom: {
      kind: "footer",
      note: "Section titles and page references are interactive internal PDF links.",
      cite: COMPANY.author,
      pageNumber: "page",
    },
    eyebrow: "Contents",
    title: "Committee Briefing Structure & Valuation Snapshot",
    lead: `${COMPANY.sector} — ${COMPANY.date} quarterly underwriting update (${COMPANY.ticker}).`,
  },
  twoColPanels(
    panel(
      {
        dividers: ["right"],
        tag: "Navigation",
        title: "Document Roadmap",
        subtitle: "Click any section title or printed page number to jump directly.",
        footer: [
          "Covers FY\u00A02022–FY\u00A02028E historicals and model forecasts. Appendix ",
          link("#appendix-comps", strong("A-1")),
          " renders on a portrait US Letter insert.",
        ],
        label: "toc-list-module",
      },
      buildToc([
        { number: "01", title: "Investment Thesis Divider", target: "sec-exec" },
        { number: "01", title: "Executive Summary & KPIs", target: "exec-summary" },
        { number: "02", title: "Segment Mix & P&L Tables", target: "sec-financials" },
        { number: "03", title: "Revenue & FCF Trajectory", target: "sec-trajectory" },
        { number: "04", title: "Stacked Mix & Profit Pools", target: "sec-mix-margins" },
        { number: "05", title: "EBITDA & Cash Flow Bridges", target: "sec-bridges" },
        { number: "06", title: "Mix Share & Margin Structure", target: "sec-margin-mix" },
        { number: "07", title: "FY26E Revenue & Profit Pools", target: "sec-profit-pool" },
        { number: "08", title: "5-Case Scenario Paths (Dark)", target: "sec-scenarios" },
        { number: "09", title: "Peer Multiples & Ops Profile", target: "sec-peers" },
        { number: "10", title: "Peer Positioning & Scale Matrix", target: "sec-peer-matrix" },
        { number: "11", title: "Football Field Range (Dark)", target: "sec-valuation-range" },
        { number: "12", title: "Platform Architecture & Ops", target: "sec-architecture" },
        { number: "A", title: "Appendix A — Comps (Letter)", target: "appendix-comps" },
        { number: "—", title: "Closing & Disclosures", target: "closing" },
      ]),
    ),
    panel(
      {
        fill: "surface",
        tag: "Quick Reference",
        title: "Security Profile",
        subtitle: `${COMPANY.legalName} (${COMPANY.ticker})`,
        footer: `All figures in USD unless stated. Source: ${COMPANY.author}.`,
        label: "toc-profile-module",
      },
      stack({ gap: 4.4, align: "stretch" }, [
        box(
          {
            fill: "canvas",
            stroke: { weight: 0.6, color: "borderStrong" },
            padding: [8, 11],
            radius: 3,
          },
          row({ justify: "space-between", valign: "center" }, [
            stack({ gap: 1 }, [
              text("cardKicker", "RATING"),
              text("cardMetric", COMPANY.rating, { color: "positive" }),
            ]),
            stack({ gap: 1, align: "end" }, [
              text("cardKicker", "12M TARGET", { align: "end" }),
              text("cardMetric", fmtPrice(COMPANY.targetPrice12m), { align: "end" }),
            ]),
          ]),
        ),
        statRow("Current Spot Price", fmtPrice(COMPANY.spotPrice)),
        hRule({ weight: 0.35, color: "borderLight" }),
        statRow(
          "Implied Upside",
          `+$${COMPANY.targetUpsideDollar.toFixed(2)} (${fmtSignedPct(COMPANY.targetUpsidePct)})`,
          "positive",
        ),
        hRule({ weight: 0.35, color: "borderLight" }),
        statRow("Diluted Shares", `${COMPANY.dilutedSharesM.toFixed(1)}M`),
        hRule({ weight: 0.35, color: "borderLight" }),
        statRow("Market Capitalization", fmtDollarM(COMPANY.marketCapM)),
        hRule({ weight: 0.35, color: "borderLight" }),
        statRow("Net Cash", fmtDollarM(COMPANY.netCashM)),
        hRule({ weight: 0.35, color: "borderLight" }),
        statRow("Enterprise Value", fmtDollarM(COMPANY.enterpriseValueM)),
        hRule({ weight: 0.35, color: "borderLight" }),
        statRow("EV / FY26E Revenue", `${subjectPeer.evRevFy26e.toFixed(1)}x`),
        hRule({ weight: 0.35, color: "borderLight" }),
        statRow("EV / FY26E EBITDA", `${subjectPeer.evEbitdaFy26e.toFixed(1)}x`),
        hRule({ weight: 0.35, color: "borderLight" }),
        statRow(
          "Contracted Backlog",
          `$${COMPANY.backlogB.toFixed(1)}B (${COMPANY.backlogGwh.toFixed(1)} GWh)`,
        ),
        hRule({ weight: 0.35, color: "borderLight" }),
        statRow("GridOS ARR / NDR", `${fmtDollarM(COMPANY.gridOsArrM)} / ${COMPANY.gridOsNdrPct}%`),
        hRule({ weight: 0.35, color: "borderLight" }),
        statRow(
          "Fleet Scale / Uptime",
          `${COMPANY.deployedSites} sites / ${fmtPct(COMPANY.availabilityPct)}`,
        ),
      ]),
    ),
    { weights: [8, 4], label: "toc-grid" },
  ),
);

// ── Page 3: Section Divider (dark hero) ──────────────────────────────────────
const sectionExecPage = slidePage(
  "16:9",
  {
    id: "sec-exec",
    theme: "dark",
    bookmark: "01 Investment Thesis",
    top: {
      left: { kind: "tracker", text: "Section 01  |  Investment Thesis" },
      right: COMPANY.ticker,
    },
    bottom: deckFooter(`${COMPANY.author}; company model estimates`),
  },
  heroBlock("16:9", {
    valign: "optical",
    eyebrow: "Investment Committee Review",
    numeral: "01",
    title: "Investment Thesis & Margin Inflection",
    titleScale: "display",
    subtitle: `High-attach GridOS software and SiC power electronics transition ${COMPANY.name} from capital-intensive hardware builder to cash-generative grid platform.`,
    meta: [
      { label: "Rating", value: strong(COMPANY.rating) },
      {
        label: "Spot / Target",
        value: `${fmtPrice(COMPANY.spotPrice)} / ${fmtPrice(COMPANY.targetPrice12m)}`,
      },
      {
        label: "FY 2026E Revenue",
        value: `${fmtDollarM(revFy26)} (${fmtSignedPct(revYoyFy26Pct)})`,
      },
      {
        label: "Backlog",
        value: `$${COMPANY.backlogB.toFixed(1)}B (+${COMPANY.backlogYoyPct.toFixed(0)}% YoY)`,
      },
    ],
    note: `Next: Executive Summary KPI matrix, segment P&L schedule, full 13-preset chart exhibits, scenario paths, and football field valuation.`,
    label: "sec-exec-hero",
  }),
);

// ── Page 4: Executive Summary (dense 12x6 hairline grid) ─────────────────────
const execSummaryPage = slidePage(
  "16:9",
  {
    id: "exec-summary",
    bookmark: "Executive Summary",
    top: deckTop("01 Investment Thesis  |  Executive Summary"),
    bottom: deckFooter(
      `${COMPANY.author} estimates; FY\u00A02026E–FY\u00A02028E projections`,
      "Non-GAAP figures exclude stock-based compensation; grid uptime measured over trailing 12 months.",
    ),
    eyebrow: "01  |  Executive Summary",
    title: `Software-Attached Scale Unlocks +${ebitdaMarginLiftBps} bps EBITDA Leverage`,
    lead: `Contracted $${COMPANY.backlogB.toFixed(1)}B backlog (${COMPANY.backlogGwh.toFixed(1)} GWh) covers ${backlogCoverageX.toFixed(1)}x FY\u00A02026E revenue while GridOS NDR reaches ${COMPANY.gridOsNdrPct}%.`,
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
          // Row 0..1: 4 KPI modules (exercising both inline and below deltaLayout)
          gridItem(
            { col: 0, row: 0, colSpan: 3, rowSpan: 2 },
            panel(
              {
                dividers: ["right", "bottom"],
                footer: `FY\u00A02022–FY\u00A02028E CAGR: ${fmtPct(revCagr22to28Pct)}`,
                label: "kpi-revenue-mod",
              },
              kpiCard({
                label: "FY 2026E Revenue",
                value: fmtDollarM(revFy26),
                delta: `${fmtSignedPct(revYoyFy26Pct)} YoY`,
                deltaTone: "positive",
                deltaLayout: "inline",
                note: `Hardware ${fmtPct(hwShareFy26Pct)} / recurring ${fmtPct(recShareFy26Pct)}.`,
                nodeLabel: "kpi-revenue",
              }),
            ),
          ),
          gridItem(
            { col: 3, row: 0, colSpan: 3, rowSpan: 2 },
            panel(
              {
                dividers: ["left", "right", "bottom"],
                footer: `Recurring mix reaches ${fmtPct(recShareFy28Pct)} by FY\u00A02028E`,
                label: "kpi-arr-mod",
              },
              kpiCard({
                label: "GridOS Software ARR",
                value: fmtDollarM(COMPANY.gridOsArrM),
                delta: `${COMPANY.gridOsNdrPct}% Net Dollar Retention`,
                deltaTone: "primary",
                deltaLayout: "below",
                note: `${fmtPct(SEGMENTS[2].grossMarginFy26e)} segment gross margin.`,
                nodeLabel: "kpi-arr",
              }),
            ),
          ),
          gridItem(
            { col: 6, row: 0, colSpan: 3, rowSpan: 2 },
            panel(
              {
                dividers: ["left", "right", "bottom"],
                footer: `FCF margin: ${fmtPct(fcfMarginFy26Pct)} (vs ${fmtPct(fcfMarginFy24Pct)} FY24)`,
                label: "kpi-fcf-mod",
              },
              kpiCard({
                label: "FY 2026E Free Cash Flow",
                value: fmtDollarM(fcfFy26),
                delta: `${fmtSignedPct(fcfYoyFy26Pct)} YoY`,
                deltaTone: "positive",
                deltaLayout: "inline",
                note: `Post ${fmtDollarM(fcfFy22)} / ${fmtDollarM(fcfFy23)} peak buildout.`,
                nodeLabel: "kpi-fcf",
              }),
            ),
          ),
          gridItem(
            { col: 9, row: 0, colSpan: 3, rowSpan: 2 },
            panel(
              {
                dividers: ["left", "bottom"],
                footer: `Spot ${fmtPrice(COMPANY.spotPrice)}  |  EV ${fmtDollarM(COMPANY.enterpriseValueM)}`,
                label: "kpi-target-mod",
              },
              kpiCard({
                label: "12-Month Target Price",
                value: fmtPrice(COMPANY.targetPrice12m),
                delta: `+\u2060$${COMPANY.targetUpsideDollar.toFixed(2)}\u2060/\u2060sh (${fmtSignedPct(COMPANY.targetUpsidePct)})`,
                deltaTone: "positive",
                deltaLayout: "below",
                note: `${subjectPeer.evEbitdaFy26e.toFixed(1)}x FY\u00A02026E EBITDA at spot.`,
                nodeLabel: "kpi-target",
              }),
            ),
          ),

          // Row 2..5: T-junctions at (3,2), (5,2), (6,2) & 4-way hairline join at (9,2)
          gridItem(
            { col: 0, row: 2, colSpan: 5, rowSpan: 4 },
            panel(
              {
                dividers: ["top", "right"],
                title: "Three Pillars Supporting Overweight",
                footer: [
                  sup("1"),
                  " Orders > 50 MWh. ",
                  sup("2"),
                  " FY\u00A02026E vs FY\u00A02025.",
                ],
                label: "exec-thesis-mod",
              },
              bulletList(
                "16:9",
                [
                  {
                    lead: `${THESIS_PILLARS[0].code}  ${THESIS_PILLARS[0].lead}`,
                    body: [THESIS_PILLARS[0].body, sup("1"), " ", emph("(sticky).")],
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
                title: "Key Risks & 2027 Sequence",
                footer: `Scenario range: ${fmtPrice(bearFy28, 0)}–${fmtPrice(bullFy28, 0)}\u2060/\u2060sh by FY\u00A02028E.`,
                label: "exec-risks-mod",
              },
              stack({ gap: 2.0, align: "stretch" }, [
                text("cardKicker", "UNDERWRITING RISKS (DASH)"),
                bulletList(
                  "16:9",
                  KEY_RISKS.map((r) => ({
                    lead: r.lead,
                    body: r.body,
                  })),
                  { marker: "dash", itemGap: 1.2, markerColor: "accent", label: "risk-bullets" },
                ),
                hRule({ weight: 0.4, color: "borderLight", style: "dashed" }),
                text("cardKicker", "CATALYST SEQUENCE (NUMBER)"),
                bulletList(
                  "16:9",
                  [
                    "Third domestic LFP supplier qualification (Q2\u00A02027)",
                    `FY\u00A02026E revenue passing $1B (${fmtDollarM(revFy26)})`,
                    `FCF expansion toward ${fmtDollarM(ANNUAL.fcf[idxFy27])} in FY\u00A02027E`,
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

          // Scoped dark callout module inside light slide (verifies stroke isolation)
          gridItem(
            { col: 9, row: 2, colSpan: 3, rowSpan: 4 },
            panel(
              {
                theme: "dark",
                fill: "canvas",
                title: "Valuation & Position",
                footer: `Full ${PEER_COMPS.length}-name sheet in Appendix A-1.`,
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
                    text("cardKicker", "RECOMMENDATION"),
                    text("cardMetric", `${COMPANY.rating}  @  ${fmtPrice(COMPANY.spotPrice)}`, {
                      color: "positive",
                    }),
                    text(
                      "darkListTiny",
                      `12M target ${fmtPrice(COMPANY.targetPrice12m)} (+\u2060$${COMPANY.targetUpsideDollar.toFixed(2)}\u2060/\u2060sh)`,
                    ),
                  ]),
                ),
                vSpacer(2),
                statRow("EV / FY26E EBITDA", `${subjectPeer.evEbitdaFy26e.toFixed(1)}x`, "primary"),
                hRule({ weight: 0.35, color: "borderLight" }),
                statRow("Peer Median", `${PEER_MEDIAN.evEbitdaFy26e.toFixed(1)}x`),
                hRule({ weight: 0.35, color: "borderLight" }),
                statRow(
                  "Discount vs Peers",
                  `${(subjectPeer.evEbitdaFy26e - PEER_MEDIAN.evEbitdaFy26e).toFixed(1)}x`,
                  "positive",
                ),
                hRule({ weight: 0.35, color: "borderLight" }),
                statRow("Gross Margin FY26E", `${fmtPct(gmFy26Pct)} (+${gmExpansionBps} bps)`),
                hRule({ weight: 0.35, color: "borderLight" }),
                statRow("EBITDA Margin FY26E", fmtPct(ebitdaMarginFy26Pct)),
                hRule({ weight: 0.35, color: "borderLight" }),
                statRow(
                  "Net Cash / Fleet",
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
        strong("Bottom line: "),
        `MGS trades at ${subjectPeer.evEbitdaFy26e.toFixed(1)}x FY\u00A02026E EBITDA — a ${(PEER_MEDIAN.evEbitdaFy26e - subjectPeer.evEbitdaFy26e).toFixed(1)}x discount to peer median (${PEER_MEDIAN.evEbitdaFy26e.toFixed(1)}x) despite growing revenue +${(subjectPeer.revGrowthFy26e - PEER_MEDIAN.revGrowthFy26e).toFixed(1)}pp faster (${fmtPct(subjectPeer.revGrowthFy26e)} vs ${fmtPct(PEER_MEDIAN.revGrowthFy26e)}).`,
      ],
      { tone: "primary", label: "exec-takeaway" },
    ),
  ]),
);

// ── Page 5: Financial Tables (paired regular + schedule) ─────────────────────
const highlightGradient = linearGradient({
  start: { x: 0, y: 0 },
  end: { x: 1, y: 1 },
  stops: [
    { offset: 0, color: "gradStart" },
    { offset: 1, color: "gradEnd" },
  ],
});

const segmentTableRows: TableRowSpec[] = [
  tableRow([tableCell("HARDWARE SYSTEMS", { colSpan: 7 })], { kind: "section" }),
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
      "Hardware Subtotal",
      fmtDollarMCell(ANNUAL.hardwareSubtotal[idxFy24], true),
      fmtDollarMCell(ANNUAL.hardwareSubtotal[idxFy25], true),
      fmtDollarMCell(ANNUAL.hardwareSubtotal[idxFy26], true),
      fmtDollarMCell(ANNUAL.hardwareSubtotal[idxFy27], true),
      fmtDollarMCell(ANNUAL.hardwareSubtotal[idxFy28], true),
      fmtPct(hwGmFy26Pct),
    ],
    { kind: "subtotal" },
  ),
  tableRow([tableCell("RECURRING SOFTWARE & SERVICES", { colSpan: 7 })], { kind: "section" }),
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
      "Recurring Subtotal",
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
      "Total Revenue ($M)",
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
  tableRow([tableCell("REVENUE & GROSS MARGIN", { colSpan: 6 })], { kind: "section" }),
  ...SCHEDULE_LINES.slice(0, 4).map((line) => {
    const kind = "kind" in line ? (line.kind === "section_total" ? "subtotal" : line.kind) : "data";
    const indent = "indent" in line ? line.indent : undefined;
    return tableRow(
      [
        tableCell(line.label, { indent }),
        formatScheduleCell(line.fy24, line.format),
        formatScheduleCell(line.fy25, line.format),
        tableCell(formatScheduleCell(line.fy26e, line.format), {
          fill: line.label.startsWith("Gross Profit") ? highlightGradient : undefined,
          color: kind !== "data" ? "primary" : undefined,
        }),
        formatScheduleCell(line.fy27e, line.format),
        formatScheduleCell(line.fy28e, line.format),
      ],
      { kind },
    );
  }),
  tableRow([tableCell("OPERATING EXPENSES & EBITDA", { colSpan: 6 })], { kind: "section" }),
  ...SCHEDULE_LINES.slice(4, 8).map((line) => {
    const kind = "kind" in line ? (line.kind === "subtotal" ? "subtotal" : "data") : "data";
    const indent = "indent" in line ? line.indent : undefined;
    return tableRow(
      [
        tableCell(line.label, { indent }),
        formatScheduleCell(line.fy24, line.format),
        formatScheduleCell(line.fy25, line.format),
        tableCell(formatScheduleCell(line.fy26e, line.format), {
          fill: line.label.startsWith("Adjusted EBITDA") ? highlightGradient : undefined,
          color: kind !== "data" ? "primary" : undefined,
        }),
        formatScheduleCell(line.fy27e, line.format),
        formatScheduleCell(line.fy28e, line.format),
      ],
      { kind },
    );
  }),
  tableRow([tableCell("CASH FLOW & PER-SHARE", { colSpan: 6 })], { kind: "section" }),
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
    bookmark: "02 Financial Summary",
    top: deckTop("02 Financial Summary  |  Segment Mix & P&L"),
    bottom: deckFooter(
      `${COMPANY.author} financial model; FY\u00A02024–FY\u00A02025 actuals, FY\u00A02026E–FY\u00A02028E estimates`,
      "Parentheses denote outflows / expenses. Double bottom rules mark audited-style terminal totals.",
    ),
    eyebrow: "02  |  Financial Summary",
    title: "Recurring Mix Expansion Drives Gross & EBITDA Margin Lift",
    lead: `Revenue compounds at ${fmtPct(revCagr24to28Pct)} (FY\u00A02024–FY\u00A02028E) while gross margin rises from ${fmtPct(gmFy25Pct)} to ${fmtPct(gmFy28Pct)}.`,
  },
  twoColPanels(
    panel(
      {
        dividers: ["right"],
        tag: "Regular Table  |  Segment Mix",
        title: "Revenue Breakdown by Segment ($M)",
        subtitle:
          "Grouped Actual vs Forecast headers; FY26E column tinted; dashed subtotal & double total rules.",
        footer: `GridOS FY\u00A02026E GM of ${fmtPct(SEGMENTS[2].grossMarginFy26e)} lifts blended recurring GM to ${fmtPct(recGmFy26Pct)} (vs ${fmtPct(hwGmFy26Pct)} hardware).`,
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
              tableCell("Segment ($M)", { align: "start" }),
              tableCell("Actual", { colSpan: 2, align: "center" }),
              tableCell("Forecast", { colSpan: 3, align: "center", fill: "forecastTint" }),
              tableCell("FY26E", { align: "end" }),
            ]),
            tableHeaderRow([
              tableCell("Line of Business", { align: "start" }),
              "FY24",
              "FY25",
              tableCell("FY26E", { fill: "forecastTint" }),
              "FY27E",
              "FY28E",
              "GM %",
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
              text("monoSmall", `${fmtDollarM(revFy24)} to ${fmtDollarM(revFy28)}`),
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
              text("cardKicker", "RECURRING MIX FY26E"),
              text("cardMetric", fmtPct(recShareFy26Pct), { color: "positive" }),
              text("monoSmall", `${fmtDollarM(ANNUAL.recurringSubtotal[idxFy26])} total`),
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
              text("cardKicker", "RECURRING MIX FY28E"),
              text("cardMetric", fmtPct(recShareFy28Pct)),
              text("monoSmall", `${fmtDollarM(ANNUAL.recurringSubtotal[idxFy28])} total`),
            ]),
          ),
        ]),
      ]),
    ),
    panel(
      {
        dividers: ["left"],
        tag: "Schedule Table  |  Income & Cash Flow",
        title: "Summary P&L & Free Cash Flow ($M)",
        subtitle:
          "Tabular numerals ('tnum' 1), row indents, parentheses & gradient FY26E focus cells.",
        footer: `FY\u00A02026E diluted share count: ${COMPANY.dilutedSharesM.toFixed(1)}M; FY\u00A02028E EBITDA reaches ${fmtDollarM(ebitdaFy28)} (${fmtPct(ebitdaMarginFy28Pct)}).`,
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
            tableCell("Financial Schedule", { align: "start" }),
            tableCell("Actual", { colSpan: 2, align: "center" }),
            tableCell("Forecast", { colSpan: 3, align: "center", fill: "forecastTint" }),
          ]),
          tableHeaderRow([
            tableCell("Line Item ($M, except EPS)", { align: "start" }),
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

// ── Page 6: timelineBars Exhibit ─────────────────────────────────────────────
const trajectoryPage = slidePage(
  "16:9",
  {
    id: "sec-trajectory",
    bookmark: "03 Growth & Cash Flow",
    top: deckTop("03 Growth & Cash Flow  |  Historical & Forecast Trajectory"),
    bottom: deckFooter(
      `${COMPANY.author} estimates; FY\u00A02022–FY\u00A02025 actuals, FY\u00A02026E–FY\u00A02028E forecasts`,
      "Shaded regions denote forecast periods (FY\u00A02026E onward).",
    ),
    eyebrow: "03  |  Growth & Cash Flow",
    title: "Revenue Crosses $1B Milestone as Free Cash Flow Inflects",
    lead: `Six-year revenue trajectory compounds at ${fmtPct(revCagr22to28Pct)} CAGR while annual FCF swings by +$${fmtInt(fcfFy28 - fcfFy22)}M from FY\u00A02022 trough to FY\u00A02028E.`,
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
              tag: "Exhibit 1  |  Top-Line Scale & Margin",
              title: "Total Annual Revenue ($M) vs. Gross Margin (%)",
              subtitle: `Surpasses $1,000M in FY 2026E (${fmtDollarM(revFy26)}, ${fmtSignedPct(revYoyFy26Pct)} YoY); GM rises to ${fmtPct(gmFy28Pct)}.`,
              body: chart(
                timelineBars({
                  categories: ANNUAL.categories,
                  values: ANNUAL.revenue,
                  forecastStart: ANNUAL.forecastStart,
                  actualLabel: "Actual",
                  forecastLabel: "Forecast",
                  axisLabel: "USD Millions",
                  valueFmt: "${:,.0f}",
                  showValues: true,
                  legendLoc: "top",
                  marks: [
                    referenceLine(1000, {
                      label: "$1B milestone",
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
                        axisLabel: "Gross Margin",
                        valueFmt: "{:.0%}",
                        domainMode: "zeroAnchored",
                      },
                      label: "Gross Margin %",
                      color: "warning",
                      lineStyle: "solid",
                      marker: "circle",
                      showValues: true,
                    }),
                  ],
                }),
                { label: "chart-revenue-bars" },
              ),
              source: `FY 2022–FY 2028E CAGR: ${fmtPct(revCagr22to28Pct)} | Secondary axis plots blended gross margin (FY22–FY28E).`,
              label: "exhibit-revenue",
            }),
          ),
        ),
        panel(
          { dividers: ["left"], label: "fcf-chart-mod" },
          flex(
            1,
            exhibitCard("16:9", {
              tag: "Exhibit 2  |  Cash Conversion",
              title: "Free Cash Flow ($M, FY22–FY28E)",
              subtitle: `Peak gigafactory capex (${fmtDollarM(fcfFy22)} / ${fmtDollarM(fcfFy23)}) behind the business.`,
              body: chart(
                timelineBars({
                  categories: ANNUAL.categories,
                  values: ANNUAL.fcf,
                  forecastStart: ANNUAL.forecastStart,
                  actualLabel: "Actual",
                  forecastLabel: "Forecast",
                  axisLabel: "USD Millions",
                  valueFmt: "${:,.0f}",
                  showValues: true,
                  legendLoc: "top",
                  marks: [
                    categoryBand(idxFy22, 1, {
                      label: "Peak capex",
                      labelPlacement: "legend",
                      color: "negative",
                      opacity: 0.09,
                      edgeStyle: "dotted",
                    }),
                    pointMarker({
                      categoryIndex: idxFy24,
                      value: fcfFy24,
                      shape: "diamond",
                      label: "FCF breakeven",
                      labelPlacement: "legend",
                      color: "positive",
                    }),
                    callout({
                      categoryIndex: idxFy26,
                      value: fcfFy26,
                      text: `FY26E inflection: $${fmtInt(fcfFy26)}M`,
                      color: "forecast",
                    }),
                  ],
                }),
                { label: "chart-fcf-bars" },
              ),
              source: `FCF margin expands from ${fmtPct(fcfMarginFy24Pct)} (FY 2024) to ${fmtPct(fcfMarginFy26Pct)} (FY 2026E) and ${fmtPct(fcfMarginFy28Pct)} (FY 2028E).`,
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
        strong("Capital efficiency inflection: "),
        `Capex declines from ${fmtPct(capexRevFy24Pct)} of revenue in FY\u00A02024 to ${fmtPct(capexRevFy28Pct)} in FY\u00A02028E (${fmtDollarM(capexFy28M)} on ${fmtDollarM(revFy28)}), pushing FY\u00A02028E EBITDA-to-FCF conversion to ${fmtPct((fcfFy28 / ebitdaFy28) * 100)}.`,
      ],
      { tone: "positive", label: "trajectory-takeaway" },
    ),
  ]),
);

// ── Page 7: stackedTimelineBars + groupedBars Exhibit ────────────────────────
const mixMarginsPage = slidePage(
  "16:9",
  {
    id: "sec-mix-margins",
    bookmark: "04 Segment Mix & Margins",
    top: deckTop("04 Segment Mix & Profitability  |  Stacked & Grouped Exhibits"),
    bottom: deckFooter(
      `${COMPANY.author} segment model; FY\u00A02024–FY\u00A02025 actuals, FY\u00A02026E–FY\u00A02028E estimates`,
      "Stacked segments preserve palette colors across the shaded forecast zone; primary overlay shares the left USD scale.",
    ),
    eyebrow: "04  |  Segment Mix & Profitability",
    title: "Recurring Mix Shifts Margin Profile Higher Across FY24–FY28E",
    lead: `GridOS & Lifecycle O&M expand from ${fmtDollarM(ANNUAL.recurringSubtotal[idxFy24])} (FY\u00A02024) to ${fmtDollarM(ANNUAL.recurringSubtotal[idxFy28])} (${fmtPct(recShareFy28Pct)} share) by FY\u00A02028E, lifting EBITDA margin to ${fmtPct(ebitdaMarginFy28Pct)}.`,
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
              tag: "Exhibit 3  |  Revenue Mix & Margin (Stacked)",
              title: "Revenue by Line of Business ($M) vs. EBITDA Margin",
              subtitle:
                "4-segment stack with net column totals and secondary right-axis EBITDA margin overlay.",
              body: chart(
                stackedTimelineBars({
                  categories: fy24to28Categories,
                  forecastStart: 2,
                  axisLabel: "USD Millions",
                  valueFmt: "${:,.0f}",
                  showTotals: true,
                  legendLoc: "top",
                  series: [
                    barSeries("Storage (LFP)", [
                      SEGMENTS[0].fy24,
                      SEGMENTS[0].fy25,
                      SEGMENTS[0].fy26e,
                      SEGMENTS[0].fy27e,
                      SEGMENTS[0].fy28e,
                    ]),
                    barSeries("Power Elec. (SiC)", [
                      SEGMENTS[1].fy24,
                      SEGMENTS[1].fy25,
                      SEGMENTS[1].fy26e,
                      SEGMENTS[1].fy27e,
                      SEGMENTS[1].fy28e,
                    ]),
                    barSeries(
                      "GridOS Software",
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
                      "Lifecycle O&M",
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
                        axisLabel: "EBITDA Margin",
                        valueFmt: "{:.1%}",
                        domainMode: "zeroAnchored",
                      },
                      label: "EBITDA Mgn %",
                      color: "accent",
                      lineStyle: "solid",
                      marker: "triangleUp",
                      showValues: true,
                    }),
                  ],
                }),
                { label: "chart-stacked-segments" },
              ),
              source: `Totals reconcile to Table 1 (${fmtDollarM(revFy24)} FY24 → ${fmtDollarM(revFy28)} FY28E). 0.5pt separator rules isolate segments.`,
              label: "exhibit-stacked-segments",
            }),
          ),
        ),
        panel(
          { dividers: ["left"], label: "grouped-profit-mod" },
          flex(
            1,
            exhibitCard("16:9", {
              tag: "Exhibit 4  |  Operating Leverage (Grouped)",
              title: "Gross Profit vs. Adj. EBITDA & FCF Overlay ($M)",
              subtitle:
                "Clustered annual profit pools with primary-axis FCF overlay & forecast divider.",
              body: chart(
                groupedBars({
                  categories: fy24to28Categories,
                  axisLabel: "USD Millions",
                  valueFmt: "${:,.0f}",
                  showValues: true,
                  legendLoc: "top",
                  series: [
                    barSeries("Gross Profit", ANNUAL.grossProfit.slice(idxFy24), {
                      color: "series1",
                    }),
                    barSeries("Adj. EBITDA", ANNUAL.ebitda.slice(idxFy24), { color: "series2" }),
                  ],
                  marks: [
                    categoryLine(2, {
                      position: "start",
                      label: "Forecast →",
                      color: "muted",
                      lineStyle: "dashed",
                    }),
                    lineOverlay({
                      values: ANNUAL.fcf.slice(idxFy24),
                      axis: { type: "primary" },
                      label: "Free Cash Flow",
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
                      label: `+$${fmtInt(ANNUAL.grossProfit[idxFy28] - ANNUAL.grossProfit[idxFy24])}M GP`,
                    }),
                  ],
                }),
                { label: "chart-grouped-profit" },
              ),
              source: `FCF conversion reaches ${fmtPct((fcfFy28 / ebitdaFy28) * 100)} of Adj. EBITDA in FY 2028E (up from ${fmtPct((fcfFy24 / ANNUAL.ebitda[idxFy24]) * 100)} in FY 2024).`,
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
        strong("Mix-driven operating leverage: "),
        `Every incremental dollar of GridOS software contributes ${fmtPct(SEGMENTS[2].grossMarginFy26e)} gross margin — ${(SEGMENTS[2].grossMarginFy26e - SEGMENTS[0].grossMarginFy26e).toFixed(1)}pp above LFP storage hardware (${fmtPct(SEGMENTS[0].grossMarginFy26e)}).`,
      ],
      { tone: "primary", label: "mix-margins-takeaway" },
    ),
  ]),
);

// ── Page 8: varianceBridge + Diverging stackedTimelineBars ───────────────────
const bridgesPage = slidePage(
  "16:9",
  {
    id: "sec-bridges",
    bookmark: "05 EBITDA & Cash Bridges",
    top: deckTop("05 EBITDA & Cash Flow Bridges  |  Waterfall & Diverging Stacks"),
    bottom: deckFooter(
      `${COMPANY.author} estimates; reconciled strictly to P&L schedule`,
      `FY\u00A02026E tax, interest & working capital (${fmtDollarM(FY26E_TAX_AND_WC_M)}) bridges Adj. EBITDA (${fmtDollarM(ebitdaFy26)}) to Operating CF (${fmtDollarM(ANNUAL_CASH_FLOW.operatingCashFlow[idxFy26] ?? 0)}).`,
    ),
    eyebrow: "05  |  EBITDA & Cash Flow Bridges",
    title: `Top-Line Scale Lifts FY26E EBITDA +$${fmtInt(ebitdaDeltaFy26M)}M as OCF Funds Capex`,
    lead: `Revenue growth (${fmtDollarM(revDeltaFy26M)}) more than offsets incremental COGS and engineering spend; operating cash flow covers FY\u00A02026E capex by ${((ANNUAL_CASH_FLOW.operatingCashFlow[idxFy26] ?? 0) / Math.abs(ANNUAL_CASH_FLOW.capex[idxFy26] ?? 1)).toFixed(1)}x.`,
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
              tag: "Exhibit 5  |  YoY Earnings Bridge (Waterfall)",
              title: "FY25 → FY26E Adjusted EBITDA Bridge ($M)",
              subtitle:
                "Signed delta steps with dotted running-cursor connectors and explicit bridge legend.",
              body: chart(
                varianceBridge({
                  axisLabel: "USD Millions",
                  valueFmt: "${:,.0f}",
                  showValues: true,
                  legendLoc: "top",
                  totalLabel: "Adj. EBITDA",
                  positiveLabel: "Tailwind",
                  negativeLabel: "Cost Growth",
                  steps: [
                    bridgeTotal("FY25", ebitdaFy25),
                    bridgeDelta("Revenue", revDeltaFy26M),
                    bridgeDelta("COGS", cogsDeltaFy26M),
                    bridgeDelta("R&D", rdDeltaFy26M),
                    bridgeDelta("SG&A", sgaDeltaFy26M),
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
              source: `Net gross profit expansion of +$${fmtInt(revDeltaFy26M + cogsDeltaFy26M)}M absorbs $${fmtInt(Math.abs(rdDeltaFy26M + sgaDeltaFy26M))}M OpEx investment.`,
              label: "exhibit-ebitda-bridge",
            }),
          ),
        ),
        panel(
          { dividers: ["left"], label: "fcf-diverging-mod" },
          flex(
            1,
            exhibitCard("16:9", {
              tag: "Exhibit 6  |  Diverging Stacked Cash Flow",
              title: "Operating CF vs. Capex → Net FCF ($M, FY22–FY28E)",
              subtitle:
                "Positive inflows stack above $0 and capex below $0; bold labels display net annual FCF.",
              body: chart(
                stackedTimelineBars({
                  categories: ANNUAL.categories,
                  forecastStart: ANNUAL.forecastStart,
                  axisLabel: "USD Millions",
                  valueFmt: "${:,.0f}",
                  showTotals: true,
                  legendLoc: "top",
                  series: [
                    barSeries("Operating CF", ANNUAL_CASH_FLOW.operatingCashFlow, {
                      color: "series1",
                    }),
                    barSeries("Capex", ANNUAL_CASH_FLOW.capex, { color: "negative" }),
                  ],
                  marks: [
                    categoryBand(idxFy22, 1, {
                      label: "Peak buildout",
                      labelPlacement: "inline",
                      color: "warning",
                      opacity: 0.11,
                      edgeStyle: "dashed",
                    }),
                    referenceLine(100, {
                      label: "$100M FCF gate",
                      labelPlacement: "legend",
                      color: "positive",
                      lineStyle: "dashed",
                    }),
                  ],
                }),
                { label: "chart-fcf-diverging" },
              ),
              source: `FY22 both negative (net ${fmtDollarM(fcfFy22)} below bar); FY23–FY28E diverge across zero separator.`,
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
        strong("Incremental margin durability: "),
        `FY\u00A02026E delivers ${fmtPct((ebitdaDeltaFy26M / revDeltaFy26M) * 100)} incremental EBITDA margin (${fmtDollarM(ebitdaDeltaFy26M)} on ${fmtDollarM(revDeltaFy26M)} revenue lift), funding expansion capex without external equity.`,
      ],
      { tone: "positive", label: "bridges-takeaway" },
    ),
  ]),
);

// ── Page 9: stackedHorizontalBars Exhibit (100% Mix + Diverging Margin) ──────
const marginMixPage = slidePage(
  "16:9",
  {
    id: "sec-margin-mix",
    bookmark: "06 Mix & Margin Structure",
    top: deckTop("06 Mix & Margin Structure  |  Stacked Horizontal Exhibits"),
    bottom: deckFooter(
      `${COMPANY.author} segment & P&L model; FY\u00A02024–FY\u00A02025 actuals, FY\u00A02026E–FY\u00A02028E forecasts`,
      "Inside-segment labels auto-fit with WCAG contrast selection; diverging rows print net Adjusted EBITDA margin at bar end.",
    ),
    eyebrow: "06  |  Mix Share & Margin Structure",
    title: `Recurring Mix Crosses 20% as OpEx Leverage Doubles EBITDA Margin`,
    lead: `GridOS & O&M expand from ${fmtPct((ANNUAL.recurringSubtotal[idxFy24] / revFy24) * 100)} (FY\u00A02024) to ${fmtPct(recShareFy28Pct)} (FY\u00A02028E) while gross margin rises +${(gmFy28Pct - gmFy24Pct).toFixed(1)}pp and OpEx ratio tightens from ${fmtPct(opexRatioFy24Pct)} to ${fmtPct(opexRatioFy28Pct)}.`,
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
              tag: "Exhibit 7  |  100% Composition (Stacked Horizontal)",
              title: "Revenue Share by Line of Business (% of Total)",
              subtitle:
                "Recurring streams anchored at 0% with inside-segment labels crossing the 20% gate in FY26E.",
              body: chart(
                stackedHorizontalBars({
                  categories: fy24to28Categories,
                  axisLabel: "Share of Annual Revenue (%)",
                  valueFmt: "{:.0f}%",
                  showTotals: false,
                  segmentLabels: "fit",
                  legendLoc: "top",
                  series: [
                    barSeries("GridOS Software", gridOsShareFy24to28, { color: "forecast" }),
                    barSeries("Lifecycle O&M", omShareFy24to28, { color: "series3" }),
                    barSeries("Power Elec. (SiC)", sicShareFy24to28, { color: "series2" }),
                    barSeries("Storage (LFP)", lfpShareFy24to28, { color: "series1" }),
                  ],
                  marks: [
                    referenceLine(20, {
                      label: "20% recurring gate",
                      labelPlacement: "legend",
                      color: "positive",
                      lineStyle: "dashed",
                    }),
                    pointMarker({
                      categoryIndex: 4,
                      value: recShareFy28Pct,
                      shape: "diamond",
                      label: `FY28E recur. (${fmtPct(recShareFy28Pct)})`,
                      labelPlacement: "legend",
                      color: "positive",
                    }),
                  ],
                }),
                { label: "chart-mix-share-hstacked" },
              ),
              source: `GridOS + O&M combined share rises from ${fmtPct((ANNUAL.recurringSubtotal[idxFy24] / revFy24) * 100)} (FY24) to ${fmtPct(recShareFy26Pct)} (FY26E) and ${fmtPct(recShareFy28Pct)} (FY28E).`,
              label: "exhibit-mix-share-hstacked",
            }),
          ),
        ),
        panel(
          { dividers: ["left"], label: "margin-decomp-hstacked-mod" },
          flex(
            1,
            exhibitCard("16:9", {
              tag: "Exhibit 8  |  Diverging Margin Structure (Stacked Horizontal)",
              title: "Gross Margin (+) vs. OpEx (-) → Adj. EBITDA Margin (%)",
              subtitle:
                "Positive gross margin stacks right of 0% and R&D / SG&A left; bold labels show net EBITDA margin.",
              body: chart(
                stackedHorizontalBars({
                  categories: fy24to28Categories,
                  axisLabel: "% of Revenue",
                  valueFmt: "{:.1f}%",
                  xLim: [-25, 50],
                  showTotals: true,
                  segmentLabels: "fit",
                  legendLoc: "top",
                  series: [
                    barSeries("Gross Margin", gmPctFy24to28, { color: "series1" }),
                    barSeries("R&D % Rev", rdPctFy24to28, { color: "negative" }),
                    barSeries("SG&A % Rev", sgaPctFy24to28, { color: "warning" }),
                  ],
                  marks: [
                    valueBand(-25, 0, {
                      label: "OpEx drag",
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
                      label: `+${(gmFy28Pct - gmFy24Pct).toFixed(1)}pp GM`,
                      color: "positive",
                    }),
                  ],
                }),
                { label: "chart-margin-decomp-hstacked" },
              ),
              source: `Net totals reconcile to Schedule Table EBITDA Margin (${fmtPct((ANNUAL.ebitda[idxFy24] / revFy24) * 100)} FY24 → ${fmtPct(ebitdaMarginFy28Pct)} FY28E).`,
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
        strong("Two-engine margin expansion: "),
        `Software-led mix lift (+${(gmFy28Pct - gmFy24Pct).toFixed(1)}pp gross margin) combines with +${(opexRatioFy24Pct - opexRatioFy28Pct).toFixed(1)}pp of R&D and SG&A operating leverage to more than double EBITDA margin (${fmtPct((ANNUAL.ebitda[idxFy24] / revFy24) * 100)} → ${fmtPct(ebitdaMarginFy28Pct)}).`,
      ],
      { tone: "primary", label: "margin-mix-takeaway" },
    ),
  ]),
);

// ── Page 10: pie + donut Polar Mix Breakdown ─────────────────────────────────
const profitPoolPage = slidePage(
  "16:9",
  {
    id: "sec-profit-pool",
    bookmark: "07 Revenue & Profit Pools",
    top: deckTop("07 Revenue & Profit Pools  |  Polar Pie & Donut Exhibits"),
    bottom: deckFooter(
      `${COMPANY.author} segment model; FY\u00A02026E revenue (${fmtDollarM(revFy26)}) & gross profit (${fmtDollarM(totalGpFy26M)})`,
      "Pie places WCAG-contrasting labels inside with right legend; donut pairs center KPI readout with outside elbow leaders.",
    ),
    eyebrow: "07  |  FY 2026E Revenue & Profit Pools",
    title: `Recurring Streams Drive ${fmtPct(recGpShareFy26Pct, 0)} of Gross Profit on ${fmtPct(recShareFy26Pct, 0)} of Revenue`,
    lead: `In FY\u00A02026E, GridOS Software & Lifecycle O&M contribute ${fmtDollarM(ANNUAL.recurringSubtotal[idxFy26])} (${fmtPct(recShareFy26Pct)}) of revenue yet generate ${fmtDollarM(recGpFy26M)} (${fmtPct(recGpShareFy26Pct)}) of gross profit — led by GridOS at ${fmtPct(SEGMENTS[2].grossMarginFy26e)} gross margin.`,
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
              tag: "Exhibit 9  |  FY26E Revenue Mix (Pie)",
              title: `FY 2026E Revenue by Line of Business (${fmtDollarM(revFy26)})`,
              subtitle:
                "Clockwise segment share with WCAG-contrasting inside labels and right-side swatch legend.",
              body: chart(
                pie({
                  percentFmt: "{:.1%}",
                  sliceLabels: "percent",
                  labelPlacement: "auto",
                  legendLoc: "right",
                  slices: [
                    pieSlice("Storage (LFP)", SEGMENTS[0].fy26e, { color: "series1" }),
                    pieSlice("Power Elec. (SiC)", SEGMENTS[1].fy26e, { color: "series2" }),
                    pieSlice("GridOS Software", SEGMENTS[2].fy26e, { color: "forecast" }),
                    pieSlice("Lifecycle O&M", SEGMENTS[3].fy26e, { color: "series3" }),
                  ],
                }),
                { label: "chart-rev-mix-pie" },
              ),
              source: `Hardware accounts for ${fmtDollarM(ANNUAL.hardwareSubtotal[idxFy26])} (${fmtPct(hwShareFy26Pct)}); GridOS (${fmtDollarM(SEGMENTS[2].fy26e)}) + O&M (${fmtDollarM(SEGMENTS[3].fy26e)}) reach ${fmtPct(recShareFy26Pct)}.`,
              label: "exhibit-rev-mix-pie",
            }),
          ),
        ),
        panel(
          { dividers: ["left"], label: "gp-pool-donut-mod" },
          flex(
            1,
            exhibitCard("16:9", {
              tag: "Exhibit 10  |  FY26E Gross Profit Pool (Donut)",
              title: `FY 2026E Gross Profit by Line of Business (${fmtDollarM(totalGpFy26M)})`,
              subtitle:
                "Center KPI readout with auto-promoted name-and-percent labels and radial elbow leaders.",
              body: chart(
                donut({
                  innerRadiusRatio: 0.58,
                  centerValue: fmtDollarM(totalGpFy26M),
                  centerLabel: "FY26E Gross Profit",
                  percentFmt: "{:.1%}",
                  sliceLabels: "nameAndPercent",
                  labelPlacement: "auto",
                  slices: [
                    pieSlice("Storage (LFP)", segGpFy26M[0] ?? 0, { color: "series1" }),
                    pieSlice("Power Elec. (SiC)", segGpFy26M[1] ?? 0, { color: "series2" }),
                    pieSlice("GridOS Software", segGpFy26M[2] ?? 0, { color: "forecast" }),
                    pieSlice("Lifecycle O&M", segGpFy26M[3] ?? 0, { color: "series3" }),
                  ],
                }),
                { label: "chart-gp-pool-donut" },
              ),
              source: `GridOS (${fmtDollarM(segGpFy26M[2] ?? 0)}, ${fmtPct(SEGMENTS[2].grossMarginFy26e)} GM) delivers ${fmtPct(gridOsGpShareFy26Pct)} of gross profit on ${fmtPct(gridOsRevShareFy26Pct)} of revenue.`,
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
        strong("Disproportionate software profit capture: "),
        `GridOS Software generates ${(gridOsGpShareFy26Pct / gridOsRevShareFy26Pct).toFixed(1)}x its revenue weight in gross profit (${fmtPct(gridOsGpShareFy26Pct)} vs. ${fmtPct(gridOsRevShareFy26Pct)}), lifting consolidated FY\u00A02026E gross margin to ${fmtPct(gmFy26Pct)}.`,
      ],
      { tone: "positive", label: "profit-pool-takeaway" },
    ),
  ]),
);

// ── Page 11: multiScenarioLines Exhibit (dark theme) ─────────────────────────
const scenarioDrivers: Readonly<Record<string, string>> = {
  Bull: "96% GridOS attach; ITC extended",
  "Policy+": "Domestic content bonus sustained",
  Base: "Model underwriting case",
  Street: "Consensus horizon ends FY27E*",
  Bear: "Queue delays + early credit repeal",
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
        color: s.name === "Bull" ? "positive" : s.name === "Bear" ? "negative" : "ink",
      }),
      isEarlyEnd ? `${fmtPrice(terminal, 0)}*` : fmtPrice(terminal, 0),
      tableCell(fmtSignedPct(upsidePct, 0), {
        color: upsidePct >= 0 ? "positive" : "negative",
      }),
      `${impliedPe.toFixed(1)}x`,
    ],
    { kind: s.name === "Base" ? "subtotal" : "data" },
  );
});

const scenariosPage = slidePage(
  "16:9",
  {
    id: "sec-scenarios",
    theme: "dark",
    bookmark: "08 Scenario Valuation",
    top: deckTop("08 Scenario Valuation  |  Five-Case Price Paths"),
    bottom: deckFooter(
      `${COMPANY.author} scenario model; spot as of ${COMPANY.date}`,
      "Policy+ omits Q2 25 sparse print (null gap). *Street consensus ends at FY\u00A02027E.",
    ),
    eyebrow: "08  |  Scenario Valuation",
    title: "Asymmetric Upside Across Five Valuation Scenarios",
    lead: `Clustered FY\u00A02028E Policy+ (${fmtPrice(policyFy28, 0)}) vs Base (${fmtPrice(baseFy28, 0)}) outcomes both deliver >75% upside vs ${fmtPrice(SCENARIOS.spotPrice)} spot; Bear (${fmtPrice(bearFy28, 0)}) limits downside.`,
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
              tag: "Exhibit 11  |  Multi-Scenario Price Paths (USD / Share)",
              title: "Implied Equity Value Trajectories (FY24–FY28E)",
              subtitle:
                "5-series path with sparse null gap, early-ending Street series, PAV-relaxed endpoints & marks-only auto legend.",
              body: chart(
                multiScenarioLines({
                  categories: SCENARIOS.categories,
                  forecastStart: SCENARIOS.forecastStart,
                  axisLabel: "USD per Share",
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
                      label: "Core target zone ($104–$130)",
                      labelPlacement: "legend",
                      color: "positive",
                      opacity: 0.13,
                      edgeStyle: "dotted",
                    }),
                    referenceLine(SCENARIOS.spotPrice, {
                      label: `Spot ${fmtPrice(SCENARIOS.spotPrice)}`,
                      color: "warning",
                      lineStyle: "dashed",
                    }),
                    categoryLine(3, {
                      label: "Q2 26 spot",
                      color: "warning",
                      lineStyle: "dotted",
                    }),
                    pointMarker({
                      categoryIndex: idxFy26,
                      value: COMPANY.targetPrice12m,
                      shape: "diamond",
                      label: `12M Target (${fmtPrice(COMPANY.targetPrice12m, 0)})`,
                      labelPlacement: "legend",
                      color: "positive",
                    }),
                    callout({
                      categoryIndex: idxFy28,
                      value: bullFy28,
                      text: `Bull FY28E: ${fmtPrice(bullFy28, 0)}`,
                      color: "positive",
                    }),
                  ],
                }),
                { label: "chart-scenarios-main" },
              ),
              source: `Spot reference ${fmtPrice(SCENARIOS.spotPrice)} | 12M target ${fmtPrice(COMPANY.targetPrice12m)} aligns with FY\u00A02026E Bull / mid-FY\u00A02027E Base.`,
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
            title: "Terminal Value & Multiples",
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
                  tableCell("Case", { align: "start" }),
                  "Terminal",
                  "vs Spot",
                  "P/E",
                ]),
              ],
              rows: scenarioRows,
            }),
            text(
              "monoSmall",
              `${SCENARIOS.series.map((s) => `${s.name}: ${scenarioDrivers[s.name]}`).join(" · ")}.`,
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
              tag: "Exhibit 12  |  Clipped Zoom",
              title: "Forecast Window (yLim $70–$140)",
              subtitle: "Explicit yLim clips Bull/Policy+/Base tails without OVERFLOW.",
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

// ── Page 12: horizontalBars + groupedHorizontalBars Exhibit ──────────────────
const peersPage = slidePage(
  "16:9",
  {
    id: "sec-peers",
    bookmark: "09 Peer Benchmarking",
    top: deckTop("09 Peer Benchmarking  |  Multiples & Operating Profile"),
    bottom: deckFooter(
      `${COMPANY.author}; calendarized FY\u00A02026E consensus multiples`,
      "Subject company MGS highlighted via highlightIndex; horizontal marks orient vertically across bar lanes.",
    ),
    eyebrow: "09  |  Peer Benchmarking",
    title: `MGS Trades at a ${(PEER_MEDIAN.evEbitdaFy26e - subjectPeer.evEbitdaFy26e).toFixed(1)}x Discount Despite Sector-Leading Growth`,
    lead: `Fastest FY\u00A02026E revenue growth (${fmtPct(subjectPeer.revGrowthFy26e)} vs ${fmtPct(PEER_MEDIAN.revGrowthFy26e)} median) and highest EBITDA margin (${fmtPct(subjectPeer.ebitdaMarginFy26e)}) at just ${subjectPeer.evEbitdaFy26e.toFixed(1)}x EV/EBITDA.`,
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
              tag: "Exhibit 13  |  Valuation Multiples (Horizontal)",
              title: "EV / FY 2026E Adjusted EBITDA (x)",
              subtitle:
                "Sorted descending with subject highlight, vertical median rule & horizontal discount bracket.",
              body: chart(
                horizontalBars({
                  categories: peersByEvEbitda.map(shortPeerLabel),
                  values: peersByEvEbitda.map((p) => p.evEbitdaFy26e),
                  highlightIndex: mgsEvEbitdaIdx,
                  highlightLabel: "Meridian (Subject)",
                  barLabel: "Peer Group",
                  axisLabel: "EV / FY26E EBITDA (x)",
                  valueFmt: "{:.1f}x",
                  showValues: true,
                  legendLoc: "top",
                  marks: [
                    referenceLine(PEER_MEDIAN.evEbitdaFy26e, {
                      label: `Median ${PEER_MEDIAN.evEbitdaFy26e.toFixed(1)}x`,
                      color: "accent",
                      lineStyle: "dashed",
                    }),
                    growthArrow({
                      startIndex: medianPeerEvIdx,
                      endIndex: mgsEvEbitdaIdx,
                      startValue: PEER_MEDIAN.evEbitdaFy26e,
                      endValue: subjectPeer.evEbitdaFy26e,
                      label: `${(subjectPeer.evEbitdaFy26e - PEER_MEDIAN.evEbitdaFy26e).toFixed(1)}x vs med.`,
                      color: "positive",
                    }),
                    callout({
                      categoryIndex: 0,
                      value: peersByEvEbitda[0]?.evEbitdaFy26e ?? 22.6,
                      text: "Sector high: 22.6x",
                      color: "series1",
                    }),
                  ],
                }),
                { label: "chart-peers-ev-ebitda" },
              ),
              source: `Peer median (${PEER_MEDIAN.evEbitdaFy26e.toFixed(1)}x) excludes subject company MGS (${subjectPeer.evEbitdaFy26e.toFixed(1)}x).`,
              label: "exhibit-peers-ev-ebitda",
            }),
          ),
        ),
        panel(
          { dividers: ["left"], label: "peers-ops-mod" },
          flex(
            1,
            exhibitCard("16:9", {
              tag: "Exhibit 14  |  Operating Profile (Grouped Horizontal)",
              title: "FY 2026E Revenue Growth vs. EBITDA Margin (%)",
              subtitle:
                "Clustered horizontal peers sorted by growth, with recurring-mix marker & median rule.",
              body: chart(
                groupedHorizontalBars({
                  categories: peersByRevGrowth.map(shortPeerLabel),
                  axisLabel: "FY 2026E (%)",
                  valueFmt: "{:.1f}%",
                  showValues: true,
                  legendLoc: "top",
                  series: [
                    barSeries(
                      "Rev Gr %",
                      peersByRevGrowth.map((p) => p.revGrowthFy26e),
                      { color: "series1" },
                    ),
                    barSeries(
                      "EBITDA %",
                      peersByRevGrowth.map((p) => p.ebitdaMarginFy26e),
                      { color: "forecast" },
                    ),
                  ],
                  marks: [
                    valueBand(13.0, 19.5, {
                      label: "Margin band",
                      labelPlacement: "legend",
                      color: "series2",
                      opacity: 0.13,
                      edgeStyle: "dotted",
                    }),
                    referenceLine(PEER_MEDIAN.revGrowthFy26e, {
                      label: `Med. ${PEER_MEDIAN.revGrowthFy26e.toFixed(0)}%`,
                      labelPlacement: "legend",
                      color: "accent",
                      lineStyle: "dashed",
                    }),
                    pointMarker({
                      categoryIndex: mgsRevGrowthIdx,
                      value: subjectPeer.recurringSharePct,
                      shape: "triangleUp",
                      label: "MGS recur.",
                      labelPlacement: "legend",
                      color: "warning",
                    }),
                  ],
                }),
                { label: "chart-peers-ops" },
              ),
              source: `Rule-of-40 equivalent (Rev Growth + EBITDA Margin): MGS ${(subjectPeer.revGrowthFy26e + subjectPeer.ebitdaMarginFy26e).toFixed(1)}% vs peer median ${(PEER_MEDIAN.revGrowthFy26e + PEER_MEDIAN.ebitdaMarginFy26e).toFixed(1)}%.`,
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
        strong("Re-rating disconnect: "),
        `MGS combines #1 revenue growth (${fmtPct(subjectPeer.revGrowthFy26e)}) and #1 EBITDA margin (${fmtPct(subjectPeer.ebitdaMarginFy26e)}) with #2 recurring share (${fmtPct(subjectPeer.recurringSharePct)}), yet trades at the second-lowest multiple.`,
      ],
      { tone: "primary", label: "peers-takeaway" },
    ),
  ]),
);

// ── Page 13: scatter + bubble Peer Positioning Matrix ──────────────────────────
const peerMatrixPage = slidePage(
  "16:9",
  {
    id: "sec-peer-matrix",
    bookmark: "10 Peer Positioning",
    top: deckTop("10 Peer Positioning  |  Valuation Dispersion & Quality Matrix"),
    bottom: deckFooter(
      `${COMPANY.author}; calendarized FY\u00A02026E consensus multiples & market caps`,
      "Dual-linear XY exhibits with direct point labels, quadrant reference lines, bands, target marker, and 1:1 bubble size legend.",
    ),
    eyebrow: "10  |  Peer Positioning Matrix",
    title: `Outlier Growth & Margin Profile Warrants Software-Led Re-Rating`,
    lead: `MGS occupies the top-right operating quadrant (${fmtPct(subjectPeer.revGrowthFy26e)} growth, ${fmtPct(subjectPeer.ebitdaMarginFy26e)} EBITDA margin) while trading below the peer median multiple; our ${fmtPrice(COMPANY.targetPrice12m, 0)} PT implies ${impliedEvEbitdaAtPt.toFixed(1)}x.`,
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
              tag: "Exhibit 15  |  Valuation vs. Growth (Scatter)",
              title: "EV / FY 2026E EBITDA (x) vs. Revenue Growth (%)",
              subtitle:
                "Peer cohorts by recurring mix with median crosshairs, re-rating band & $118 PT marker.",
              body: chart(
                scatter({
                  xAxisLabel: "FY 2026E Revenue Growth (%)",
                  yAxisLabel: "EV / FY26E EBITDA (x)",
                  xValueFmt: "{:.0f}%",
                  yValueFmt: "{:.1f}x",
                  legendLoc: "top",
                  series: [
                    scatterSeries(
                      "Meridian (MGS)",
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
                      "Software-Led",
                      softwareLedPeers.map((p) => ({
                        x: p.revGrowthFy26e,
                        y: p.evEbitdaFy26e,
                        label: p.ticker,
                      })),
                      { color: "forecast", shape: "triangleUp" },
                    ),
                    scatterSeries(
                      "Hardware Peers",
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
                      label: "Re-rating zone",
                      labelPlacement: "legend",
                      color: "forecast",
                      opacity: 0.1,
                      edgeStyle: "dotted",
                    }),
                    xReferenceLine(PEER_MEDIAN.revGrowthFy26e, {
                      label: `Med. ${fmtPct(PEER_MEDIAN.revGrowthFy26e)}`,
                      color: "accent",
                      lineStyle: "dashed",
                    }),
                    yReferenceLine(PEER_MEDIAN.evEbitdaFy26e, {
                      label: `Med. ${PEER_MEDIAN.evEbitdaFy26e.toFixed(1)}x`,
                      color: "accent",
                      lineStyle: "dashed",
                    }),
                    xyPointMarker({
                      x: subjectPeer.revGrowthFy26e,
                      y: impliedEvEbitdaAtPt,
                      shape: "plus",
                      label: `MGS @ $118 PT (${impliedEvEbitdaAtPt.toFixed(1)}x)`,
                      color: "positive",
                    }),
                    xyCallout({
                      x: subjectPeer.revGrowthFy26e,
                      y: subjectPeer.evEbitdaFy26e,
                      text: `Spot ${subjectPeer.evEbitdaFy26e.toFixed(1)}x (-${(PEER_MEDIAN.evEbitdaFy26e - subjectPeer.evEbitdaFy26e).toFixed(1)}x)`,
                      color: "primary",
                    }),
                  ],
                }),
                { label: "chart-peer-scatter" },
              ),
              source: `Software-Led peers have >=18% recurring mix (STEMX, HELI). MGS @ $118 PT implies ${impliedEvEbitdaAtPt.toFixed(1)}x FY26E EBITDA.`,
              label: "exhibit-peer-scatter",
            }),
          ),
        ),
        panel(
          { dividers: ["left"], label: "peer-bubble-mod" },
          flex(
            1,
            exhibitCard("16:9", {
              tag: "Exhibit 16  |  Quality & Scale Matrix (Bubble)",
              title: "FY 2026E EBITDA Margin (%) vs. Revenue Growth (%)",
              subtitle:
                "Bubble area scaled to market cap ($B) with 20%+ growth zone & Rule-of-40 callout.",
              body: chart(
                bubble({
                  xAxisLabel: "FY 2026E Revenue Growth (%)",
                  yAxisLabel: "FY 2026E EBITDA Margin (%)",
                  xValueFmt: "{:.0f}%",
                  yValueFmt: "{:.0f}%",
                  sizeLabel: "Market Cap",
                  sizeFmt: "${:.1f}B",
                  sizeLegendLoc: "bottom",
                  legendLoc: "top",
                  series: [
                    bubbleSeries(
                      "Meridian (MGS)",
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
                      "Software-Led",
                      softwareLedPeers.map((p) => ({
                        x: p.revGrowthFy26e,
                        y: p.ebitdaMarginFy26e,
                        size: p.marketCapB,
                        label: p.ticker,
                      })),
                      { color: "forecast" },
                    ),
                    bubbleSeries(
                      "Hardware Peers",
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
                      label: "20%+ growth",
                      labelPlacement: "legend",
                      color: "positive",
                      opacity: 0.1,
                      edgeStyle: "dotted",
                    }),
                    xReferenceLine(PEER_MEDIAN.revGrowthFy26e, {
                      label: `Med. ${fmtPct(PEER_MEDIAN.revGrowthFy26e)}`,
                      color: "accent",
                      lineStyle: "dashed",
                    }),
                    yReferenceLine(PEER_MEDIAN.ebitdaMarginFy26e, {
                      label: `Med. ${fmtPct(PEER_MEDIAN.ebitdaMarginFy26e)}`,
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
              source: `Bubble area proportional to equity market cap ($2.4B–$9.1B; MGS $${subjectPeer.marketCapB.toFixed(1)}B vs peer median $${PEER_MEDIAN.marketCapB.toFixed(1)}B).`,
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
        strong("Valuation gap in two dimensions: "),
        `MGS leads the sector on Rule-of-40 (${(subjectPeer.revGrowthFy26e + subjectPeer.ebitdaMarginFy26e).toFixed(1)}%) at half Helion's market cap ($${subjectPeer.marketCapB.toFixed(1)}B vs $9.1B); closing the multiple gap to ${impliedEvEbitdaAtPt.toFixed(1)}x drives our ${fmtPrice(COMPANY.targetPrice12m, 0)} target.`,
      ],
      { tone: "primary", label: "peer-matrix-takeaway" },
    ),
  ]),
);

// ── Page 14: footballField Valuation Summary (dark theme) ────────────────────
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
    bookmark: "11 Valuation Summary",
    top: deckTop("11 Valuation Summary  |  Football Field Triangulation"),
    bottom: deckFooter(
      `${COMPANY.author} valuation model; ${COMPANY.dilutedSharesM.toFixed(1)}M diluted shares, ${fmtDollarM(COMPANY.netCashM)} net cash`,
      "Final row renders a degenerate point range (low == high == $118). Labels near vertical rules flip inside bar automatically.",
    ),
    eyebrow: "11  |  Valuation Triangulation",
    title: `Multi-Method Valuation Supports ${fmtPrice(COMPANY.targetPrice12m, 0)} Target (${fmtSignedPct(COMPANY.targetUpsidePct)})`,
    lead: `Six independent methodologies center on $104–$132\u2060/\u2060sh vs ${fmtPrice(COMPANY.spotPrice)} current spot, anchoring our ${fmtPrice(COMPANY.targetPrice12m)} 12-month underwriting price target.`,
  },
  twoColPanels(
    panel(
      { dividers: ["right"], label: "football-field-mod" },
      flex(
        1,
        exhibitCard("16:9", {
          tag: "Exhibit 17  |  Valuation Football Field (USD / Diluted Share)",
          title: "Implied Share Price Across Valuation Methodologies",
          subtitle:
            "Auto-fit floating bars with midpoints, vertical Spot/Target rules, intrinsic divider & core band.",
          body: chart(
            footballField({
              axisLabel: "USD per Share",
              valueFmt: "${:,.0f}",
              rangeLabel: "Implied Range",
              midpointLabel: "Midpoint / Median",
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
                  label: "Core value zone ($104–$132)",
                  labelPlacement: "legend",
                  color: "positive",
                  opacity: 0.14,
                  edgeStyle: "dotted",
                }),
                referenceLine(COMPANY.spotPrice, {
                  label: `Spot ${fmtPrice(COMPANY.spotPrice)}`,
                  color: "warning",
                  lineStyle: "dashed",
                }),
                referenceLine(COMPANY.targetPrice12m, {
                  label: `PT ${fmtPrice(COMPANY.targetPrice12m, 0)}`,
                  color: "positive",
                  lineStyle: "solid",
                }),
                categoryLine(5, {
                  position: "start",
                  label: "↓ Intrinsic / DCF",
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
          source: `EV-to-equity bridge adds ${fmtDollarM(COMPANY.netCashM)} net cash ($${(COMPANY.netCashM / COMPANY.dilutedSharesM).toFixed(2)}/sh) on ${COMPANY.dilutedSharesM.toFixed(1)}M diluted shares.`,
          label: "exhibit-football-field",
        }),
      ),
    ),
    panel(
      {
        fill: "surface",
        tag: "Synthesis",
        title: "Methodology Matrix ($/sh)",
        subtitle: `Midpoints vs. ${fmtPrice(COMPANY.spotPrice)} spot`,
        footer: `Full peer multiples schedule in Appendix A-1.`,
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
            tableHeaderRow([tableCell("Method", { align: "start" }), "Range", "Mid", "vs Spot"]),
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
            text("cardKicker", "KEY ASSUMPTIONS"),
            ...VALUATION_RANGES.slice(2, 7).map((r) =>
              text("darkListTiny", [strong(`${r.shortLabel}: `), r.basis]),
            ),
          ]),
        ),
        statRow(
          "Implied EV @ $118 PT",
          fmtDollarM(COMPANY.targetPrice12m * COMPANY.dilutedSharesM - COMPANY.netCashM),
          "primary",
        ),
        hRule({ weight: 0.35, color: "borderLight" }),
        statRow(
          "Implied FY26E EV/EBITDA",
          `${((COMPANY.targetPrice12m * COMPANY.dilutedSharesM - COMPANY.netCashM) / ebitdaFy26).toFixed(1)}x`,
        ),
        hRule({ weight: 0.35, color: "borderLight" }),
        statRow(
          "Implied FY27E EV/EBITDA",
          `${((COMPANY.targetPrice12m * COMPANY.dilutedSharesM - COMPANY.netCashM) / ANNUAL.ebitda[idxFy27]).toFixed(1)}x`,
          "positive",
        ),
      ]),
    ),
    { weights: [8, 4], label: "valuation-range-grid" },
  ),
);

// ── Page 15: Hybrid Operating Model & Hardware (raw f10 cards + SVG + photo) ──
const tierCard = (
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
      label: `tier-card-${kicker.toLowerCase().replace(/[^a-z0-9]/g, "")}`,
    },
    stack({ gap: 4.5, align: "stretch" }, [
      text("cardKicker", kicker),
      text("cardBody", strong(titleStr), { color: "ink" }),
      hRule({ weight: 0.55, color: "borderStrong", style: ruleStyle }),
      row({ justify: "space-between", valign: "center" }, [
        text("cardMetric", fmtDollarM(revM)),
        text("monoSmall", `${fmtPct(gmPct)} GM`, { color: "positive", align: "end" }),
      ]),
      text("monoSmall", detail),
    ]),
  );

const architecturePage = slidePage(
  "16:9",
  {
    id: "sec-architecture",
    bookmark: "12 Platform Architecture",
    top: deckTop("12 Platform Architecture  |  Hardware & GridOS Stack"),
    bottom: deckFooter(
      `${COMPANY.name} technical briefings; ${COMPANY.author} regional mix estimates`,
      "Diagram embedded as pure vector SVG referencing bundled Instrument Sans & JetBrains Mono.",
    ),
    eyebrow: "12  |  Platform Architecture",
    title: "Vertically Integrated Stack Anchors High-Margin Software",
    lead: `${COMPANY.deployedSites} commissioned utility sites operate at ${fmtPct(COMPANY.availabilityPct)} fleet availability across three core power markets.`,
  },
  row({ gap: 16, valign: "stretch", label: "arch-main-row" }, [
    // Left column: SVG vector diagram card + 3 rounded layer cards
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
                text("cardKicker", "PURE-VECTOR SYSTEM DIAGRAM (SVG)"),
                text("moduleTitle", "Three-Layer Grid-Forming Control Architecture"),
              ]),
              box(
                {
                  fill: "accentTint",
                  stroke: { weight: 0.45, color: "secondary" },
                  radius: 3,
                  padding: [3, 7],
                },
                text("monoSmall", "< 8 ms inertia", { color: "primary" }),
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
            text(
              "monoSmall",
              "Pure-vector SVG labels bound hermetically to bundled Instrument Sans & JetBrains Mono.",
            ),
          ]),
        ),
        flex(
          1,
          row({ gap: 10, valign: "stretch", label: "tier-cards-row" }, [
            flex(
              1,
              tierCard(
                "LAYER 01  |  CLOUD",
                SEGMENTS[2].name,
                SEGMENTS[2].fy26e,
                SEGMENTS[2].grossMarginFy26e,
                `92% attach; ${COMPANY.gridOsNdrPct}% NDR; 7.4-yr avg term`,
                "dashed",
                "forecastTint",
              ),
            ),
            flex(
              1,
              tierCard(
                "LAYER 02  |  EDGE",
                SEGMENTS[1].name,
                SEGMENTS[1].fy26e,
                SEGMENTS[1].grossMarginFy26e,
                "SiC inverters; sub-8 ms synthetic inertia",
                "dotted",
                "accentTint",
              ),
            ),
            flex(
              1,
              tierCard(
                "LAYER 03  |  STORAGE",
                SEGMENTS[0].name,
                SEGMENTS[0].fy26e,
                SEGMENTS[0].grossMarginFy26e,
                "Modular LFP enclosures; cell pass-through",
                "dashed",
                "surface",
              ),
            ),
          ]),
        ),
      ]),
    ),

    // Right column: Rounded-clipped inverter photo + regional mix card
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
                      `MODULAR SiC INVERTER CABINET  |  ${COMPANY.deployedSites} SITES`,
                    ),
                  ),
                ),
              ]),
            ),
            box(
              { padding: [7, 11], fill: "surface" },
              row({ justify: "space-between", valign: "center" }, [
                text("monoSmall", `Houston & Rotterdam: 84% line util.`),
                text("monoSmall", `${fmtPct(COMPANY.availabilityPct)} uptime`, {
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
                text("cardKicker", "FY 2026E REGIONAL REVENUE MIX"),
                text("monoSmall", `${totalRegBacklogGwh.toFixed(1)} GWh backlog`, {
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
                    text("monoSmall", `Backlog: ${r.backlogGwh.toFixed(1)} GWh`),
                    text("monoSmall", `${fmtSignedPct(r.yoyPct)} YoY`, {
                      color: "positive",
                      align: "end",
                    }),
                  ]),
                ]),
              ),
              spring(1),
              hRule({ weight: 0.45, color: "borderStrong", style: "dotted" }),
              row({ justify: "space-between", valign: "center" }, [
                text("cardBody", strong("Global Total (FY 2026E)")),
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

// ── Page 16: Appendix — Peer Comps (Portrait US Letter 612x792pt insert!) ───
const peerRows: TableRowSpec[] = [
  ...PEER_COMPS.map((p) => {
    const rowFill = p.isSubject ? "subjectTint" : undefined;
    const textColor = p.isSubject ? "primary" : undefined;
    return tableRow(
      [
        tableCell(p.isSubject ? strong(p.ticker) : p.ticker, { color: textColor }),
        tableCell(p.isSubject ? strong(p.company) : p.company, { color: textColor }),
        `$${p.marketCapB.toFixed(1)}B`,
        `${p.evRevFy26e.toFixed(1)}x`,
        tableCell(`${p.evEbitdaFy26e.toFixed(1)}x`, {
          color: p.isSubject ? "positive" : undefined,
        }),
        fmtPct(p.revGrowthFy26e),
        fmtPct(p.ebitdaMarginFy26e),
        fmtPct(p.recurringSharePct),
      ],
      { fill: rowFill },
    );
  }),
  tableRow(
    [
      "MED",
      "Peer Group Median (excl. MGS)",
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

const regionalTableRows: TableRowSpec[] = [
  ...REGIONAL_MIX_FY26E.map((r) =>
    tableRow([
      r.region,
      fmtDollarM(r.revM),
      fmtPct(r.sharePct),
      `${r.backlogGwh.toFixed(1)} GWh`,
      fmtSignedPct(r.yoyPct),
    ]),
  ),
  tableRow(
    [
      "Total Global Operations",
      fmtDollarM(totalRegRevM),
      fmtPct(totalRegSharePct),
      `${totalRegBacklogGwh.toFixed(1)} GWh`,
      fmtSignedPct(weightedRegYoyPct),
    ],
    { kind: "total" },
  ),
];

const appendixCompsPage = slidePage(
  "16:9",
  {
    id: "appendix-comps",
    size: pageSize("Letter"),
    pageNumber: "A-1",
    bookmark: "Appendix A: Peer Comps",
    top: {
      left: {
        kind: "branding",
        title: COMPANY.name,
        subtitle: "Appendix A  |  Portrait US Letter Insert (612x792pt)",
      },
      right: ["Page ", pageNumber()],
    },
    bottom: {
      kind: "footer",
      note: "Subject company MGS highlighted in blue tint. Multiples based on FY\u00A02026E consensus / Northbridge estimates.",
      cite: `${COMPANY.author}; public filings`,
      pageNumber: "page",
    },
    eyebrow: "Appendix A  |  Comparable Company Analysis",
    title: "Peer Valuation Multiples & Regional Backlog Detail",
    lead: "Mixed-dimension portrait US Letter sheet demonstrating per-page canvas sizes inside a single compiled PDF.",
    titleBand: "auto",
  },
  stack({ gap: 10, align: "stretch", label: "appendix-body-stack" }, [
    // Peer Comps table section
    stack({ gap: 5, align: "stretch" }, [
      row({ justify: "space-between", valign: "center" }, [
        text("moduleTitle", "Table A-1: Utility Storage & Grid Controls Peer Set (FY 2026E)"),
        text("monoSmall", `Prices as of ${COMPANY.date}`, { align: "end" }),
      ]),
      table({
        tableStyle: "appendixRegular",
        label: "appendix-peer-table",
        columns: [
          tableColumn(pt(46), { align: "start" }),
          tableColumn(fr(2.2), { align: "start" }),
          tableColumn(pt(56), { align: "end" }),
          tableColumn(pt(54), { align: "end" }),
          tableColumn(pt(62), { align: "end" }),
          tableColumn(pt(54), { align: "end" }),
          tableColumn(pt(56), { align: "end" }),
          tableColumn(pt(56), { align: "end" }),
        ],
        headers: [
          tableHeaderRow([
            tableCell("Security", { colSpan: 2, align: "start" }),
            tableCell("Valuation (FY26E)", { colSpan: 3, align: "center" }),
            tableCell("Operating Profile (FY26E)", { colSpan: 3, align: "center" }),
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
        rows: peerRows,
      }),
    ]),

    // Subject vs peer median variance cards
    grid({ cols: 4, gap: 10, align: "stretch", valign: "stretch" }, [
      box(
        {
          fill: "subjectTint",
          stroke: { weight: 0.55, color: "secondary" },
          radius: 4,
          padding: [9, 10],
        },
        stack({ gap: 2 }, [
          text("cardKicker", "EV / EBITDA SPREAD"),
          text(
            "cardMetric",
            `${(subjectPeer.evEbitdaFy26e - PEER_MEDIAN.evEbitdaFy26e).toFixed(1)}x`,
            { color: "positive" },
          ),
          text(
            "monoSmall",
            `${subjectPeer.evEbitdaFy26e.toFixed(1)}x vs ${PEER_MEDIAN.evEbitdaFy26e.toFixed(1)}x med.`,
          ),
        ]),
      ),
      box(
        {
          fill: "forecastTint",
          stroke: { weight: 0.55, color: "borderStrong" },
          radius: 4,
          padding: [9, 10],
        },
        stack({ gap: 2 }, [
          text("cardKicker", "REV GROWTH SPREAD"),
          text(
            "cardMetric",
            `+${(subjectPeer.revGrowthFy26e - PEER_MEDIAN.revGrowthFy26e).toFixed(1)}pp`,
            { color: "positive" },
          ),
          text(
            "monoSmall",
            `${fmtPct(subjectPeer.revGrowthFy26e)} vs ${fmtPct(PEER_MEDIAN.revGrowthFy26e)} med.`,
          ),
        ]),
      ),
      box(
        {
          fill: "surface",
          stroke: { weight: 0.55, color: "borderStrong" },
          radius: 4,
          padding: [9, 10],
        },
        stack({ gap: 2 }, [
          text("cardKicker", "EBITDA MARGIN SPREAD"),
          text(
            "cardMetric",
            `+${(subjectPeer.ebitdaMarginFy26e - PEER_MEDIAN.ebitdaMarginFy26e).toFixed(1)}pp`,
          ),
          text(
            "monoSmall",
            `${fmtPct(subjectPeer.ebitdaMarginFy26e)} vs ${fmtPct(PEER_MEDIAN.ebitdaMarginFy26e)} med.`,
          ),
        ]),
      ),
      box(
        {
          fill: "surface",
          stroke: { weight: 0.55, color: "borderStrong" },
          radius: 4,
          padding: [9, 10],
        },
        stack({ gap: 2 }, [
          text("cardKicker", "RECURRING SHARE"),
          text(
            "cardMetric",
            `+${(subjectPeer.recurringSharePct - PEER_MEDIAN.recurringSharePct).toFixed(1)}pp`,
          ),
          text(
            "monoSmall",
            `${fmtPct(subjectPeer.recurringSharePct)} vs ${fmtPct(PEER_MEDIAN.recurringSharePct)} med.`,
          ),
        ]),
      ),
    ]),

    // Regional mix table
    stack({ gap: 5, align: "stretch" }, [
      row({ justify: "space-between", valign: "center" }, [
        text("moduleTitle", "Table A-2: Geographic Revenue & Contracted Backlog (FY 2026E)"),
        text("monoSmall", "ISO / grid operator groupings", { align: "end" }),
      ]),
      table({
        tableStyle: "regionalCompact",
        label: "appendix-regional-table",
        columns: [
          tableColumn(fr(2.6), { align: "start" }),
          tableColumn(pt(74), { align: "end" }),
          tableColumn(pt(64), { align: "end" }),
          tableColumn(pt(78), { align: "end" }),
          tableColumn(pt(68), { align: "end" }),
        ],
        headers: [
          tableHeaderRow([
            "Region / Primary Grid Operators",
            "FY26E Rev",
            "Rev Share",
            "Backlog (GWh)",
            "YoY Growth",
          ]),
        ],
        rows: regionalTableRows,
      }),
    ]),

    // Implied valuation bridge on peer median multiple
    box(
      {
        fill: "cardFill",
        stroke: { weight: 0.6, color: "borderStrong" },
        radius: 5,
        padding: [12, 14],
        label: "appendix-methodology-box",
      },
      stack({ gap: 7, align: "stretch" }, [
        text("cardKicker", "METHODOLOGY & VALUATION NOTES"),
        bulletList(
          "16:9",
          [
            {
              lead: "Enterprise value basis:",
              body: `MGS market cap (${fmtDollarM(COMPANY.marketCapM)} on ${COMPANY.dilutedSharesM.toFixed(1)}M diluted shares at ${fmtPrice(COMPANY.spotPrice)}) less net cash (${fmtDollarM(COMPANY.netCashM)}) equals ${fmtDollarM(COMPANY.enterpriseValueM)} EV.`,
            },
            {
              lead: "Re-rating sensitivity:",
              body: `Applying the peer median ${PEER_MEDIAN.evEbitdaFy26e.toFixed(1)}x FY\u00A02026E EV/EBITDA multiple to ${fmtDollarM(ebitdaFy26)} EBITDA plus ${fmtDollarM(COMPANY.netCashM)} net cash implies $${((ebitdaFy26 * PEER_MEDIAN.evEbitdaFy26e + COMPANY.netCashM) / COMPANY.dilutedSharesM).toFixed(2)}\u2060/\u2060sh — before assigning any software-mix premium.`,
            },
            {
              lead: "Target price construction:",
              body: `12-month target of ${fmtPrice(COMPANY.targetPrice12m)} reflects ${((COMPANY.targetPrice12m * COMPANY.dilutedSharesM - COMPANY.netCashM) / ebitdaFy26).toFixed(1)}x FY\u00A02026E EBITDA (${((COMPANY.targetPrice12m * COMPANY.dilutedSharesM - COMPANY.netCashM) / ANNUAL.ebitda[idxFy27]).toFixed(1)}x FY\u00A02027E), anchored between Base and Bull trajectories.`,
            },
            {
              lead: "Recurring revenue definition:",
              body: `Combines GridOS software telemetry (${fmtDollarM(SEGMENTS[2].fy26e)}) and multi-year lifecycle O&M contracts (${fmtDollarM(SEGMENTS[3].fy26e)}), excluding one-time commissioning fees.`,
            },
            {
              lead: "Historical comparability:",
              body: "FY\u00A02024–FY\u00A02025 reflect audited company reporting; peer group figures use calendarized FY\u00A02026E consensus multiples normalized for stock-based compensation.",
            },
          ],
          { marker: "square", itemGap: 4.5, label: "appendix-method-bullets" },
        ),
      ]),
    ),

    spring(1),

    takeawayBox(
      "16:9",
      [
        strong("Takeaway: "),
        `Peer-median EV/EBITDA alone implies +\u2060$${((ebitdaFy26 * PEER_MEDIAN.evEbitdaFy26e + COMPANY.netCashM) / COMPANY.dilutedSharesM - COMPANY.spotPrice).toFixed(2)}\u2060/\u2060sh upside. `,
        link("#toc", strong("Return to Contents →")),
      ],
      { tone: "primary", label: "appendix-takeaway" },
    ),
  ]),
);

// ── Page 17: Closing & Disclosures ──────────────────────────────────────────
const closingPage = slidePage(
  "16:9",
  {
    id: "closing",
    bookmark: "Disclosures",
    top: {
      left: {
        kind: "branding",
        title: COMPANY.name,
        subtitle: "Disclosures & Institutional Contact",
      },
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
        title: `${COMPANY.legalName} — Research Contact`,
        titleScale: "section",
        subtitle: `For underlying model spreadsheets, utility interconnection datasets, or analyst briefings on ${COMPANY.ticker}, contact the power infrastructure research desk.`,
        meta: [
          {
            label: "Research Portal",
            value: link(COMPANY.contactUrl, "northbridge.example/research/mgs-fy26"),
          },
          {
            label: "Analyst Desk",
            value: link(`mailto:${COMPANY.contactEmail}`, COMPANY.contactEmail),
          },
          {
            label: "Memo Reference",
            value: span({ fontRole: "mono" }, COMPANY.memoId),
          },
        ],
        note: [
          "Quick jump: ",
          link("#cover", "Cover"),
          "  ·  ",
          link("#toc", "Contents"),
          "  ·  ",
          link("#exec-summary", "Executive Summary"),
          "  ·  ",
          link("#sec-valuation-range", "Football Field"),
          "  ·  ",
          link("#appendix-comps", "Appendix A-1"),
        ],
        label: "closing-hero",
      }),
    ),
    spring(1.15),
  ]),
);

// ── Assemble BuiltDocument ───────────────────────────────────────────────────
const spec = document({
  metadata: {
    title: `${COMPANY.name} (${COMPANY.ticker}) — Investment Committee Deck`,
    author: COMPANY.author,
    subject: `${COMPANY.sector} — ${COMPANY.memoId}`,
    keywords: ["Meridian Grid Systems", "MGS", "Grid Storage", "Equity Research", "f10"],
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
    bridgesPage,
    marginMixPage,
    profitPoolPage,
    scenariosPage,
    peersPage,
    peerMatrixPage,
    valuationRangePage,
    architecturePage,
    appendixCompsPage,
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
