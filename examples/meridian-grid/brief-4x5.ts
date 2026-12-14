import {
  assetFile,
  barSeries,
  box,
  bridgeDelta,
  bridgeTotal,
  builtDocument,
  callout,
  chart,
  dashedBorder,
  doubleBorder,
  extendTheme,
  flex,
  footballField,
  footballFieldRange,
  fr,
  grid,
  growthArrow,
  hRule,
  image,
  layer,
  layerItem,
  linearGradient,
  lineSeries,
  link,
  multiScenarioLines,
  page,
  pageNumber,
  pointMarker,
  pt,
  referenceLine,
  row,
  solidBorder,
  stack,
  stackedHorizontalBars,
  strong,
  table,
  tableCell,
  tableColumn,
  tableHeaderRow,
  tableRow,
  text,
  timelineBars,
  totalPages,
  valueBand,
  varianceBridge,
} from "f10-engine";
import type { BuiltDocument, TableRowSpec } from "f10-engine";
import { createConsulting } from "f10-engine/presets/consulting";
import {
  ANNUAL,
  COMPANY,
  DISCLAIMER_TEXT,
  FY26E_TAX_AND_WC_M,
  PEER_COMPS,
  PEER_MEDIAN,
  SCENARIOS,
  SCHEDULE_LINES,
  SEGMENTS,
  THESIS_PILLARS,
  VALUATION_RANGES,
} from "./data.ts";

const c = createConsulting("4:5");

// ── Derived metrics from data.ts ──────────────────────────────────────────────
const idxFy22 = 0;
const idxFy24 = 2;
const idxFy25 = 3;
const idxFy26 = 4;
const idxFy27 = 5;
const idxFy28 = 6;

const revFy22 = ANNUAL.revenue[idxFy22];
const revFy25 = ANNUAL.revenue[idxFy25];
const revFy26 = ANNUAL.revenue[idxFy26];
const revFy28 = ANNUAL.revenue[idxFy28];
const revYoyFy26Pct = ((revFy26 - revFy25) / revFy25) * 100;
const revCagr22to28Pct = ((revFy28 / revFy22) ** (1 / 6) - 1) * 100;

const fcfFy22 = ANNUAL.fcf[idxFy22];
const fcfFy23 = ANNUAL.fcf[1];
const fcfFy24 = ANNUAL.fcf[idxFy24];
const fcfFy25 = ANNUAL.fcf[idxFy25];
const fcfFy26 = ANNUAL.fcf[idxFy26];
const fcfFy28 = ANNUAL.fcf[idxFy28];
const fcfYoyFy26Pct = ((fcfFy26 - fcfFy25) / fcfFy25) * 100;
const fcfMarginFy26Pct = (fcfFy26 / revFy26) * 100;
const fcfMarginFy28Pct = (fcfFy28 / revFy28) * 100;

const gmFy26Pct = (ANNUAL.grossProfit[idxFy26] / revFy26) * 100;
const gmFy28Pct = (ANNUAL.grossProfit[idxFy28] / revFy28) * 100;
const ebitdaMarginFy26Pct = (ANNUAL.ebitda[idxFy26] / revFy26) * 100;
const ebitdaMarginFy28Pct = (ANNUAL.ebitda[idxFy28] / revFy28) * 100;
const recShareFy26Pct = (ANNUAL.recurringSubtotal[idxFy26] / revFy26) * 100;
const recShareFy28Pct = (ANNUAL.recurringSubtotal[idxFy28] / revFy28) * 100;
const cogsFy26M = SCHEDULE_LINES[1].fy26e;
const rdLine = SCHEDULE_LINES[4];
const sgaLine = SCHEDULE_LINES[5];
const opexFy26M = rdLine.fy26e + sgaLine.fy26e;
const capexFy26M = SCHEDULE_LINES[8].fy26e;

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

const subjectPeer = PEER_COMPS.find((p) => p.isSubject === true) ?? PEER_COMPS[0];
const bullFy28 = SCENARIOS.series[0].values[idxFy28];
const baseFy28 = SCENARIOS.series[2].values[idxFy28];
const bearFy28 = SCENARIOS.series[4].values[idxFy28];

const fmtInt = (n: number): string => Math.round(n).toLocaleString("en-US");
const fmtDollarM = (n: number): string => (n < 0 ? `-$${fmtInt(Math.abs(n))}M` : `$${fmtInt(n)}M`);
const fmtPrice = (n: number, d = 2): string => `$${n.toFixed(d)}`;
const fmtPct = (n: number, d = 1): string => `${n.toFixed(d)}%`;
const fmtSignedPct = (n: number, d = 1): string => `${n >= 0 ? "+" : ""}${n.toFixed(d)}%`;

// ── Themes (derived from consulting 4:5 light & dark) ────────────────────────
const lightTheme = extendTheme(c.themes.light, {
  colors: {
    accentTint: "#EBF2F8",
    forecastTint: "#EEF6F5",
  },
  textStyles: {
    slideTitle: { size: 22, leading: 25.5 },
    lead: { size: 11.5, leading: 15.5 },
    moduleTitle: { size: 13, leading: 16.5 },
    subtitle: { size: 9.5, leading: 12.5 },
    body: { size: 10.2, leading: 14.0 },
    kpiLabel: { size: 9.5, leading: 12 },
    kpiValue: { size: 23, leading: 26 },
    kpiDelta: { size: 9.5, leading: 12.5 },
    kpiNote: { size: 8.8, leading: 11.5 },
    takeaway: { size: 10, leading: 13.8 },
    cardFooter: { size: 8.2, leading: 10.5 },
    ribbonKicker: {
      fontRole: "mono",
      size: 7.4,
      weight: 400,
      leading: 9.5,
      color: "muted",
      letterSpacing: 0.5,
    },
    ribbonVal: {
      fontRole: "sans",
      size: 13.5,
      weight: 600,
      leading: 16,
      color: "primary",
      tnum: true,
    },
    sectionKicker: {
      fontRole: "sans",
      size: 8.5,
      weight: 600,
      leading: 11,
      color: "secondary",
      letterSpacing: 0.8,
    },
  },
});

const darkTheme = extendTheme(c.themes.dark, {
  colors: {
    subjectTint: "#20344A",
    accentTint: "#1C2B3B",
  },
  textStyles: {
    slideTitle: { size: 21, leading: 24.5 },
    lead: { size: 11, leading: 14.8 },
    moduleTitle: { size: 12.5, leading: 15.5 },
    subtitle: { size: 9, leading: 12 },
    heroTitleDisplay: {
      fontRole: "serif",
      size: 38,
      weight: 400,
      leading: 42,
      color: "#FFFFFF",
      strongWeight: 700,
    },
    heroSubtitle: {
      size: 13.5,
      leading: 18.5,
      color: "#DCE7F3",
    },
    coverPill: {
      fontRole: "mono",
      size: 8,
      weight: 700,
      leading: 10,
      color: "#061422",
      letterSpacing: 0.7,
      tnum: true,
    },
    coverMemo: {
      extends: "coverPill",
      weight: 400,
      color: "#CBD9E8",
      letterSpacing: 0.6,
      tnum: null,
    },
    linkBar: {
      fontRole: "sans",
      size: 8.8,
      weight: 500,
      leading: 12,
      color: "lead",
      linkColor: "secondary",
      linkUnderline: true,
      tnum: true,
    },
    tblBrief: {
      fontRole: "sans",
      size: 8.8,
      weight: 400,
      leading: 11.2,
      color: "ink",
      tnum: true,
      strongWeight: 600,
    },
    tblBriefHeader: {
      extends: "tblBrief",
      size: 8.2,
      weight: 600,
      leading: 10.5,
      color: "primary",
      strongWeight: null,
    },
    tblBriefSub: {
      extends: "tblBrief",
      weight: 600,
      strongWeight: null,
    },
  },
  tableStyles: {
    peerBrief: {
      cellPadding: [3.6, 5],
      headerPadding: [3.6, 5],
      textStyle: "tblBrief",
      headerTextStyle: "tblBriefHeader",
      subtotalTextStyle: "tblBriefSub",
      valign: "center",
      headerFill: "surface",
      stripeFill: "cardFill",
      subtotalFill: "accentTint",
      topRule: solidBorder(0.95, "primary"),
      bottomRule: doubleBorder(0.65, 1.3, "primary"),
      headerBottom: solidBorder(0.65, "primary"),
      rowRule: solidBorder(0.35, "borderLight"),
      subtotalTop: dashedBorder(0.6, "secondary"),
      colRule: solidBorder(0.35, "borderLight"),
    },
  },
});

// ── Page 1: Cover Hero (full-bleed photo + gradient scrim + stacked 4:5 meta) ─
const coverPage = page(
  {
    id: "cover",
    theme: "dark",
    bookmark: "Cover",
    fill: "#061422",
  },
  layer({ label: "brief-cover-layer" }, [
    layerItem(
      { align: "stretch", valign: "stretch" },
      image("coverSubstation", { fit: "cover", label: "brief-cover-photo" }),
    ),
    layerItem(
      { align: "stretch", valign: "stretch" },
      box({
        label: "brief-cover-scrim",
        fill: linearGradient({
          start: { x: 0.2, y: 1.0 },
          end: { x: 0.85, y: 0.0 },
          stops: [
            { offset: 0.0, color: "#050E1AF6" },
            { offset: 0.55, color: "#071626E0" },
            { offset: 0.85, color: "#091B2E99" },
            { offset: 1.0, color: "#091B2E52" },
          ],
        }),
      }),
    ),
    layerItem(
      { align: "stretch", valign: "start", inset: [32, 36, 0, 36] },
      row({ justify: "space-between", valign: "center" }, [
        image("markLight", { height: 32, label: "brief-cover-logo" }),
        box(
          { fill: "#3FB6A8", radius: 2, padding: [4, 9] },
          text("coverPill", `${COMPANY.rating}  |  ${fmtPrice(COMPANY.targetPrice12m, 0)}`),
        ),
      ]),
    ),
    layerItem(
      { align: "stretch", valign: "stretch", inset: [86, 36, 54, 36] },
      c.hero({
        align: "start",
        valign: "optical",
        eyebrow: `Executive Brief  ·  ${COMPANY.ticker}`,
        rule: "accent",
        title: `${COMPANY.name}:\nGrid-Forming Scale`,
        titleScale: "display",
        subtitle: `Software-attached storage lifting FY 2026E revenue to ${fmtDollarM(revFy26)} (${fmtSignedPct(revYoyFy26Pct)} YoY) and driving positive free cash flow.`,
        meta: [
          {
            label: "Rating & Spot Price",
            value: `${COMPANY.rating}  ·  ${fmtPrice(COMPANY.spotPrice)}`,
          },
          {
            label: "12-Month Target / Upside",
            value: `${fmtPrice(COMPANY.targetPrice12m)}  (+$${COMPANY.targetUpsideDollar.toFixed(2)}/sh, ${fmtSignedPct(COMPANY.targetUpsidePct)})`,
          },
          {
            label: "FY 2026E Revenue / FCF",
            value: `${fmtDollarM(revFy26)}  /  ${fmtDollarM(fcfFy26)} (${fmtPct(fcfMarginFy26Pct)} margin)`,
          },
          {
            label: "Contracted Backlog",
            value: `$${COMPANY.backlogB.toFixed(1)}B  (${COMPANY.backlogGwh.toFixed(1)} GWh, +${COMPANY.backlogYoyPct.toFixed(0)}% YoY)`,
          },
        ],
        byline: {
          author: COMPANY.author,
          date: COMPANY.date,
        },
        note: `Swipe / page through: KPIs · Trajectory · Mix & Margins · P&L Bridge & Range · Scenarios & Peers.`,
        label: "brief-cover-hero",
      }),
    ),
    layerItem(
      { align: "stretch", valign: "end", inset: [0, 36, 22, 36] },
      stack({ gap: 6, align: "stretch" }, [
        hRule({ weight: 0.6, color: "#7CB7EE55" }),
        row({ justify: "space-between", valign: "center" }, [
          text("coverMemo", COMPANY.sector.toUpperCase()),
          text("coverMemo", [`${COMPANY.memoId}  ·  `, pageNumber(), " / ", totalPages()]),
        ]),
      ]),
    ),
  ]),
);

// ── Page 2: Key Thesis & KPI Snapshot ────────────────────────────────────────
const thesisPage = c.page(
  {
    id: "thesis",
    bookmark: "Thesis & KPIs",
    top: {
      left: c.branding(COMPANY.name, "Brief"),
      right: c.sticker("01 / THESIS"),
    },
    bottom: c.footer({
      source: c.source(`${COMPANY.author}; company estimates`),
      pageNumber: "pageOfTotal",
    }),
    eyebrow: "01  |  Investment Thesis",
    title: "Four Key Metrics & Three Core Pillars",
    lead: `High-attach GridOS software shifts mix toward recurring revenue (${fmtPct(recShareFy26Pct)} in FY 2026E) and self-funded cash flow.`,
    titleBand: "auto",
  },
  stack({ gap: 14, align: "stretch", label: "brief-thesis-stack" }, [
    box(
      { height: 232, align: "stretch", valign: "stretch", label: "brief-kpi-box" },
      c.slideGrid({ cols: 12, rows: 4, label: "brief-kpi-grid" }, [
        c.module(
          {
            col: 0,
            row: 0,
            span: "6x2",
            footer: `FY22–28E CAGR: ${fmtPct(revCagr22to28Pct)}`,
            label: "b-kpi-rev",
          },
          c.kpi({
            label: "FY 2026E Revenue",
            value: fmtDollarM(revFy26),
            delta: fmtSignedPct(revYoyFy26Pct),
            deltaTone: "positive",
            deltaLayout: "inline",
            note: `vs ${fmtDollarM(revFy25)} in FY 2025`,
          }),
        ),
        c.module(
          {
            col: 6,
            row: 0,
            span: "6x2",
            footer: `${fmtPct(SEGMENTS[2].grossMarginFy26e)} gross margin`,
            label: "b-kpi-arr",
          },
          c.kpi({
            label: "GridOS ARR",
            value: fmtDollarM(COMPANY.gridOsArrM),
            delta: `${COMPANY.gridOsNdrPct}% NDR`,
            deltaTone: "primary",
            deltaLayout: "below",
            note: `${COMPANY.deployedSites} live sites`,
          }),
        ),
        c.module(
          {
            col: 0,
            row: 2,
            span: "6x2",
            footer: `${fmtPct(fcfMarginFy26Pct)} FCF margin`,
            label: "b-kpi-fcf",
          },
          c.kpi({
            label: "FY 2026E FCF",
            value: fmtDollarM(fcfFy26),
            delta: fmtSignedPct(fcfYoyFy26Pct),
            deltaTone: "positive",
            deltaLayout: "inline",
            note: `Up from ${fmtDollarM(fcfFy24)} FY24`,
          }),
        ),
        c.module(
          {
            col: 6,
            row: 2,
            span: "6x2",
            footer: `Spot: ${fmtPrice(COMPANY.spotPrice)}`,
            label: "b-kpi-pt",
          },
          c.kpi({
            label: "12M Target Price",
            value: fmtPrice(COMPANY.targetPrice12m),
            delta: `${fmtSignedPct(COMPANY.targetUpsidePct)} upside`,
            deltaTone: "positive",
            deltaLayout: "below",
            note: `${subjectPeer.evEbitdaFy26e.toFixed(1)}x EV/EBITDA`,
          }),
        ),
      ]),
    ),
    hRule({ weight: 0.75, color: "borderStrong" }),
    flex(
      1,
      stack({ gap: 8, align: "stretch", label: "brief-pillars-stack" }, [
        text("sectionKicker", "UNDERWRITING PILLARS"),
        c.bullets(
          THESIS_PILLARS.map((pillar) => ({
            lead: `${pillar.code}  ${pillar.lead}`,
            body: pillar.body,
            children: "sub" in pillar ? pillar.sub.slice(0, 1) : undefined,
          })),
          { marker: "square", itemGap: 6.5, label: "brief-thesis-bullets" },
        ),
      ]),
    ),
    c.takeaway(
      [
        strong("Bottom line: "),
        `MGS trades at ${subjectPeer.evEbitdaFy26e.toFixed(1)}x FY 2026E EBITDA vs ${PEER_MEDIAN.evEbitdaFy26e.toFixed(1)}x peer median despite +${(subjectPeer.revGrowthFy26e - PEER_MEDIAN.revGrowthFy26e).toFixed(1)}pp faster top-line growth.`,
      ],
      { tone: "primary", label: "brief-takeaway" },
    ),
  ]),
);

// ── Page 3: Revenue & FCF Dual Charts (tests compact 4:5 isShort threshold) ──
const chartsPage = c.page(
  {
    id: "charts",
    bookmark: "Revenue & FCF",
    top: {
      left: c.tracker("02  |  Financial Trajectory"),
      right: c.sticker(COMPANY.ticker),
    },
    bottom: c.footer({
      source: c.source({
        note: "Both viewports sit below 4:5 shortHeight (180pt), activating compact chart typography.",
        cite: `${COMPANY.author} estimates`,
      }),
      pageNumber: "pageOfTotal",
    }),
    eyebrow: "02  |  Growth & Cash Flow",
    title: "Revenue Crosses $1B as FCF Inflects",
    lead: `Six-year FY 2022–FY 2028E bar history & forecast showing negative peak-capex years (${fmtDollarM(fcfFy22)} / ${fmtDollarM(fcfFy23)}) turning sharply positive.`,
    titleBand: "auto",
  },
  stack({ gap: 11, align: "stretch", label: "brief-charts-stack" }, [
    flex(
      1,
      c.exhibitFrame({
        tag: "Exhibit 1  |  Top-Line Scale",
        title: "Total Annual Revenue ($M, FY22–FY28E)",
        body: chart(
          timelineBars({
            categories: ANNUAL.categories,
            values: ANNUAL.revenue,
            forecastStart: ANNUAL.forecastStart,
            axisLabel: "$M",
            valueFmt: "${:,.0f}",
            showValues: true,
            legendLoc: "top",
            marks: [
              referenceLine(1000, {
                label: "$1B milestone",
                lineStyle: "dashed",
              }),
            ],
          }),
          { label: "brief-chart-rev" },
        ),
        fill: "cardFill",
        stroke: { weight: 0.55, color: "borderLight" },
        padding: [8, 10],
        radius: 4,
        label: "brief-exhibit-rev",
      }),
    ),
    flex(
      1,
      c.exhibitFrame({
        tag: "Exhibit 2  |  Cash Conversion",
        title: "Free Cash Flow ($M, FY22–FY28E)",
        body: chart(
          timelineBars({
            categories: ANNUAL.categories,
            values: ANNUAL.fcf,
            forecastStart: ANNUAL.forecastStart,
            axisLabel: "$M",
            valueFmt: "${:,.0f}",
            showValues: true,
            legendLoc: "top",
            marks: [
              callout({
                categoryIndex: idxFy26,
                value: fcfFy26,
                text: `FY26E: $${fmtInt(fcfFy26)}M`,
                color: "forecast",
              }),
            ],
          }),
          { label: "brief-chart-fcf" },
        ),
        fill: "cardFill",
        stroke: { weight: 0.55, color: "borderLight" },
        padding: [8, 10],
        radius: 4,
        label: "brief-exhibit-fcf",
      }),
    ),
    grid({ cols: 4, gap: 8, align: "stretch", valign: "stretch" }, [
      box(
        { fill: "accentTint", padding: [6, 8], radius: 3 },
        stack({ gap: 1.5 }, [
          text("ribbonKicker", "REV CAGR 22-28E"),
          text("ribbonVal", fmtPct(revCagr22to28Pct)),
        ]),
      ),
      box(
        { fill: "surface", padding: [6, 8], radius: 3 },
        stack({ gap: 1.5 }, [
          text("ribbonKicker", "FY26E GROSS MGN"),
          text("ribbonVal", fmtPct(gmFy26Pct)),
        ]),
      ),
      box(
        { fill: "surface", padding: [6, 8], radius: 3 },
        stack({ gap: 1.5 }, [
          text("ribbonKicker", "FY26E EBITDA MGN"),
          text("ribbonVal", fmtPct(ebitdaMarginFy26Pct)),
        ]),
      ),
      box(
        { fill: "forecastTint", padding: [6, 8], radius: 3 },
        stack({ gap: 1.5 }, [
          text("ribbonKicker", "FY28E FCF MGN"),
          text("ribbonVal", fmtPct(fcfMarginFy28Pct), { color: "positive" }),
        ]),
      ),
    ]),
  ]),
);

// ── Page 4: Stacked Horizontal Mix & Diverging Margin Structure (4:5 compact) ─
const mixMarginPage = c.page(
  {
    id: "mix-margin",
    bookmark: "Mix & Margin Structure",
    top: {
      left: c.tracker("03  |  Mix & Margin Structure"),
      right: c.sticker(COMPANY.ticker),
    },
    bottom: c.footer({
      source: c.source({
        note: "Compact 4:5 stackedHorizontalBars exhibits with auto-fit inside-segment labels and WCAG contrast selection.",
        cite: `${COMPANY.author} estimates`,
      }),
      pageNumber: "pageOfTotal",
    }),
    eyebrow: "03  |  Mix & Margin Structure",
    title: "Recurring Mix Crosses 20% as Margin Doubles",
    lead: `GridOS & O&M reach ${fmtPct(recShareFy28Pct)} of revenue by FY 2028E while gross margin (+${(gmFy28Pct - gmFy24Pct).toFixed(1)}pp) and OpEx discipline lift EBITDA margin to ${fmtPct(ebitdaMarginFy28Pct)}.`,
    titleBand: "auto",
  },
  stack({ gap: 11, align: "stretch", label: "brief-mix-margin-stack" }, [
    flex(
      1,
      c.exhibitFrame({
        tag: "Exhibit 3  |  100% Segment Mix (Stacked Horizontal)",
        title: "Revenue Share by Line of Business (% of Total)",
        body: chart(
          stackedHorizontalBars({
            categories: fy24to28Categories,
            axisLabel: "Share (%)",
            valueFmt: "{:.0f}%",
            showTotals: false,
            segmentLabels: "fit",
            legendLoc: "top",
            series: [
              barSeries("GridOS", gridOsShareFy24to28, { color: "forecast" }),
              barSeries("O&M", omShareFy24to28, { color: "series3" }),
              barSeries("Power Elec.", sicShareFy24to28, { color: "series2" }),
              barSeries("Storage (LFP)", lfpShareFy24to28, { color: "series1" }),
            ],
            marks: [
              referenceLine(20, {
                label: "20% recur.",
                labelPlacement: "legend",
                color: "positive",
                lineStyle: "dashed",
              }),
              pointMarker({
                categoryIndex: 4,
                value: recShareFy28Pct,
                shape: "diamond",
                label: `FY28E ${fmtPct(recShareFy28Pct)}`,
                labelPlacement: "legend",
                color: "positive",
              }),
            ],
          }),
          { label: "brief-chart-mix-hstacked" },
        ),
        fill: "cardFill",
        stroke: { weight: 0.55, color: "borderLight" },
        padding: [8, 10],
        radius: 4,
        label: "brief-exhibit-mix-hstacked",
      }),
    ),
    flex(
      1.05,
      c.exhibitFrame({
        tag: "Exhibit 4  |  Diverging Margin Structure (% of Rev)",
        title: "Gross Margin (+) vs. OpEx (-) → Adj. EBITDA Margin",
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
              barSeries("R&D %", rdPctFy24to28, { color: "negative" }),
              barSeries("SG&A %", sgaPctFy24to28, { color: "warning" }),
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
          { label: "brief-chart-margin-hstacked" },
        ),
        fill: "cardFill",
        stroke: { weight: 0.55, color: "borderLight" },
        padding: [8, 10],
        radius: 4,
        label: "brief-exhibit-margin-hstacked",
      }),
    ),
  ]),
);

// ── Page 5: FY26E P&L-to-FCF Waterfall + Light Football Field (compact 4:5) ─
const RANGE_TONE_COLOR: Readonly<Record<(typeof VALUATION_RANGES)[number]["tone"], string>> = {
  muted: "series5",
  primary: "series1",
  forecast: "forecast",
  target: "positive",
};

const bridgeRangePage = c.page(
  {
    id: "bridge-range",
    bookmark: "Bridge & Valuation Range",
    top: {
      left: c.tracker("04  |  Conversion & Range"),
      right: c.sticker(COMPANY.ticker),
    },
    bottom: c.footer({
      source: c.source({
        note: "4:5 portrait exhibits: compact mid-bridge subtotal waterfall (marks-only auto legend) & light-theme football field.",
        cite: `${COMPANY.author} estimates`,
      }),
      pageNumber: "pageOfTotal",
    }),
    eyebrow: "04  |  P&L Conversion & Valuation",
    title: "Revenue-to-FCF Walk & Fair Value Range",
    lead: `FY 2026E converts ${fmtDollarM(revFy26)} revenue into ${fmtDollarM(fcfFy26)} FCF (${fmtPct(fcfMarginFy26Pct)}); triangulation centers around ${fmtPrice(COMPANY.targetPrice12m, 0)}/sh.`,
    titleBand: "auto",
  },
  stack({ gap: 11, align: "stretch", label: "brief-bridge-range-stack" }, [
    flex(
      1,
      c.exhibitFrame({
        tag: "Exhibit 5  |  FY26E Revenue to FCF Walk ($M)",
        title: "Full P&L-to-Cash Conversion Waterfall",
        body: chart(
          varianceBridge({
            axisLabel: "$M",
            valueFmt: "${:,.0f}",
            showValues: true,
            steps: [
              bridgeTotal("Rev", revFy26),
              bridgeDelta("COGS", cogsFy26M),
              bridgeTotal("GP", ANNUAL.grossProfit[idxFy26]),
              bridgeDelta("OpEx", opexFy26M),
              bridgeTotal("EBITDA", ANNUAL.ebitda[idxFy26]),
              bridgeDelta("Capex", capexFy26M),
              bridgeDelta("Tax/WC", FY26E_TAX_AND_WC_M),
              bridgeTotal("FCF", fcfFy26),
            ],
            marks: [
              referenceLine(100, {
                label: "$100M FCF floor",
                labelPlacement: "legend",
                color: "positive",
                lineStyle: "dashed",
              }),
            ],
          }),
          { label: "brief-chart-bridge" },
        ),
        fill: "cardFill",
        stroke: { weight: 0.55, color: "borderLight" },
        padding: [8, 10],
        radius: 4,
        label: "brief-exhibit-bridge",
      }),
    ),
    flex(
      1.15,
      c.exhibitFrame({
        tag: "Exhibit 6  |  Valuation Football Field ($/sh)",
        title: "Implied Share Price Range (Light Theme)",
        body: chart(
          footballField({
            axisLabel: "$/sh",
            valueFmt: "${:,.0f}",
            rangeLabel: "Range",
            midpointLabel: "Midpoint",
            showValues: true,
            legendLoc: "top",
            ranges: VALUATION_RANGES.slice(0, 7).map((r) =>
              footballFieldRange(r.shortLabel, r.low, r.high, {
                midpoint: r.midpoint,
                color: RANGE_TONE_COLOR[r.tone],
              }),
            ),
            marks: [
              valueBand(104, 132, {
                label: "Core zone",
                labelPlacement: "legend",
                color: "positive",
                opacity: 0.12,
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
            ],
          }),
          { label: "brief-chart-football" },
        ),
        fill: "cardFill",
        stroke: { weight: 0.55, color: "borderLight" },
        padding: [8, 10],
        radius: 4,
        label: "brief-exhibit-football",
      }),
    ),
  ]),
);

// ── Page 6: Scenario Valuation + Peer Multiples Snapshot + Disclosures link ──
const peerBriefRows: TableRowSpec[] = [
  ...PEER_COMPS.map((p) =>
    tableRow(
      [
        tableCell(p.isSubject ? strong(`${p.ticker}*`) : p.ticker, {
          color: p.isSubject ? "primary" : undefined,
        }),
        `${p.evRevFy26e.toFixed(1)}x`,
        tableCell(`${p.evEbitdaFy26e.toFixed(1)}x`, {
          color: p.isSubject ? "positive" : undefined,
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
      "Median",
      `${PEER_MEDIAN.evRevFy26e.toFixed(1)}x`,
      `${PEER_MEDIAN.evEbitdaFy26e.toFixed(1)}x`,
      fmtPct(PEER_MEDIAN.revGrowthFy26e),
      fmtPct(PEER_MEDIAN.ebitdaMarginFy26e),
      fmtPct(PEER_MEDIAN.recurringSharePct),
    ],
    { kind: "subtotal" },
  ),
];

const valuationPage = c.page(
  {
    id: "valuation",
    theme: "dark",
    bookmark: "Scenarios & Peers",
    top: {
      left: c.tracker("05  |  Valuation & Comps"),
      right: c.sticker([`${COMPANY.rating} · `, pageNumber(), " / ", totalPages()]),
    },
    bottom: c.disclaimer(DISCLAIMER_TEXT),
    eyebrow: "05  |  Scenario Valuation & Peers",
    title: `Risk / Reward Skews Positive (${fmtPrice(bearFy28, 0)}–${fmtPrice(bullFy28, 0)})`,
    lead: `Base FY 2028E (${fmtPrice(baseFy28, 0)}) and Bull (${fmtPrice(bullFy28, 0)}) reflect re-rating toward software-enabled peer multiples.`,
    titleBand: "auto",
  },
  stack({ gap: 11, align: "stretch", label: "brief-val-stack" }, [
    flex(
      1,
      c.exhibitFrame({
        tag: "Exhibit 7  |  Five-Scenario Paths (USD / sh)",
        title: "Implied Share Price Trajectories (FY24–FY28E)",
        body: chart(
          multiScenarioLines({
            categories: SCENARIOS.categories,
            forecastStart: SCENARIOS.forecastStart,
            valueFmt: "${:,.0f}",
            endLabels: "nameAndValue",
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
                label: `Spot ${fmtPrice(SCENARIOS.spotPrice)}`,
                color: "warning",
              }),
            ],
          }),
          { label: "brief-chart-scenarios" },
        ),
        fill: "cardFill",
        stroke: { weight: 0.55, color: "borderLight" },
        padding: [8, 10],
        radius: 4,
        label: "brief-exhibit-scenarios",
      }),
    ),
    stack({ gap: 4, align: "stretch" }, [
      row({ justify: "space-between", valign: "center" }, [
        text("moduleTitle", "FY 2026E Peer Multiples Snapshot"),
        text("subtitle", "* Subject company (highlighted)"),
      ]),
      table({
        tableStyle: "peerBrief",
        label: "brief-peer-table",
        columns: [
          tableColumn(fr(1.5), { align: "start" }),
          tableColumn(pt(64), { align: "end" }),
          tableColumn(pt(72), { align: "end" }),
          tableColumn(pt(68), { align: "end" }),
          tableColumn(pt(68), { align: "end" }),
          tableColumn(pt(64), { align: "end" }),
        ],
        headers: [
          tableHeaderRow(["Ticker", "EV / Rev", "EV / EBITDA", "Rev Gr %", "EBITDA %", "Rec. Mix"]),
        ],
        rows: peerBriefRows,
      }),
    ]),
    box(
      {
        fill: "surface",
        stroke: { weight: 0.55, color: "borderStrong" },
        radius: 3,
        padding: [7, 10],
        label: "brief-links-bar",
      },
      row({ justify: "space-between", valign: "center", gap: 8 }, [
        text("linkBar", [
          "Full report & disclosures: ",
          link(COMPANY.contactUrl, "northbridge.example/mgs-fy26"),
        ]),
        text("linkBar", [
          link(`mailto:${COMPANY.contactEmail}`, "Email desk"),
          "  ·  ",
          link("#cover", "Cover ↑"),
        ]),
      ]),
    ),
  ]),
);

const spec = c.document({
  metadata: {
    title: `${COMPANY.name} (${COMPANY.ticker}) — 4:5 Executive Brief`,
    author: COMPANY.author,
    subject: `${COMPANY.sector} — ${COMPANY.memoId}`,
    keywords: ["Meridian Grid Systems", "MGS", "4:5 Brief", "f10"],
  },
  themes: {
    light: lightTheme,
    dark: darkTheme,
  },
  defaultTheme: "light",
  pages: [coverPage, thesisPage, chartsPage, mixMarginPage, bridgeRangePage, valuationPage],
});

const doc: BuiltDocument = builtDocument({
  spec,
  assets: {
    coverSubstation: assetFile("assets/cover-substation.jpg"),
    markLight: assetFile("assets/meridian-mark-light.svg"),
  },
});

export default doc;
