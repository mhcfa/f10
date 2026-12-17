import {
  areaSeries,
  assetFile,
  barSeries,
  box,
  bridgeDelta,
  bridgeTotal,
  builtDocument,
  callout,
  chart,
  document,
  flex,
  footballField,
  footballFieldRange,
  fr,
  grid,
  gridItem,
  groupedTreemap,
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
  sankey,
  sankeyLink,
  sankeyNode,
  sankeyStage,
  stack,
  stackedArea,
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
  treemap,
  treemapGroup,
  treemapItem,
  valueBand,
  varianceBridge,
} from "f10-engine";
import type { BuiltDocument, TableRowSpec } from "f10-engine";
import {
  ANNUAL,
  COMPANY,
  DISCLAIMER_TEXT,
  FY26E_TAX_AND_WC_M,
  ISO_MARKETS_FY26E,
  PEER_COMPS,
  PEER_MEDIAN,
  REGIONAL_MIX_FY26E,
  SCENARIOS,
  SCHEDULE_LINES,
  SEGMENTS,
  THESIS_PILLARS,
  VALUATION_RANGES,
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
} from "./layout.ts";
import { BRIEF_DARK_THEME, BRIEF_LIGHT_THEME } from "./themes.ts";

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
const segGpFy26M = SEGMENTS.map((s) => Math.round((s.fy26e * s.grossMarginFy26e) / 100));
const segCogsFy26M = SEGMENTS.map((s, i) => s.fy26e - (segGpFy26M[i] ?? 0));
const rdAbsFy26M = Math.abs(rdLine.fy26e);
const sgaAbsFy26M = Math.abs(sgaLine.fy26e);
const capexAbsFy26M = Math.abs(capexFy26M);
const taxWcAbsFy26M = Math.abs(FY26E_TAX_AND_WC_M);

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
const totalPeerMktCapB = PEER_COMPS.reduce((sum, p) => sum + p.marketCapB, 0);
const mgsMktCapSharePct = (subjectPeer.marketCapB / totalPeerMktCapB) * 100;
const naMarkets = ISO_MARKETS_FY26E.filter((m) => m.region === "na");
const euMarkets = ISO_MARKETS_FY26E.filter((m) => m.region === "eu");
const apacMarkets = ISO_MARKETS_FY26E.filter((m) => m.region === "apac");
const PEER_TREEMAP_COLOR: Readonly<Record<string, string>> = {
  MGS: "warning",
  HELI: "forecast",
  STEMX: "positive",
  GFOR: "series1",
  NPRT: "series2",
  FLNC: "series5",
};
const PEER_TREEMAP_LABEL: Readonly<Record<string, string>> = {
  MGS: "MGS",
  HELI: "Helion",
  GFOR: "GridForge",
  NPRT: "NorthPeak",
  FLNC: "Apex",
  STEMX: "VoltEdge",
};
const bullFy28 = SCENARIOS.series[0].values[idxFy28];
const baseFy28 = SCENARIOS.series[2].values[idxFy28];
const bearFy28 = SCENARIOS.series[4].values[idxFy28];

const fmtInt = (n: number): string => Math.round(n).toLocaleString("en-US");
const fmtDollarM = (n: number): string => (n < 0 ? `-$${fmtInt(Math.abs(n))}M` : `$${fmtInt(n)}M`);
const fmtPrice = (n: number, d = 2): string => `$${n.toFixed(d)}`;
const fmtPct = (n: number, d = 1): string => `${n.toFixed(d)}%`;
const fmtSignedPct = (n: number, d = 1): string => `${n >= 0 ? "+" : ""}${n.toFixed(d)}%`;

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
      heroBlock("4:5", {
        align: "start",
        valign: "optical",
        eyebrow: `Executive Brief  ·  ${COMPANY.ticker}`,
        title: `${COMPANY.name}:\nGrid-Forming Scale`,
        titleScale: "display",
        subtitle: `Software-attached storage lifting FY\u00A02026E revenue to ${fmtDollarM(revFy26)} (${fmtSignedPct(revYoyFy26Pct)} YoY) and driving positive free cash flow.`,
        meta: [
          {
            label: "Rating & Spot Price",
            value: `${COMPANY.rating}  ·  ${fmtPrice(COMPANY.spotPrice)}`,
          },
          {
            label: "12-Month Target / Upside",
            value: `${fmtPrice(COMPANY.targetPrice12m)}  (+\u2060$${COMPANY.targetUpsideDollar.toFixed(2)}\u2060/\u2060sh, ${fmtSignedPct(COMPANY.targetUpsidePct)})`,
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
        note: `Swipe / page through: KPIs · Trajectory · Mix & Margins · Scale & Flow · Regions & Peers · Bridge & Range · Scenarios.`,
        label: "brief-cover-hero",
      }),
    ),
    layerItem(
      { align: "stretch", valign: "end", inset: [0, 36, 22, 36] },
      stack({ gap: 6, align: "stretch" }, [
        hRule({ weight: 0.6, color: "#7CB7EE55" }),
        row({ justify: "space-between", valign: "center" }, [
          text("coverMemo", COMPANY.sector.toUpperCase()),
          text("coverMemo", [`${COMPANY.memoId}  ·  `, pageNumber(), " / ", totalPages()], {
            align: "end",
          }),
        ]),
      ]),
    ),
  ]),
);

// ── Page 2: Key Thesis & KPI Snapshot ────────────────────────────────────────
const thesisPage = slidePage(
  "4:5",
  {
    id: "thesis",
    bookmark: "Thesis & KPIs",
    top: {
      left: { kind: "branding", title: COMPANY.name, subtitle: "Brief" },
      right: "01 / THESIS",
    },
    bottom: {
      kind: "footer",
      cite: `${COMPANY.author}; company estimates`,
      pageNumber: "pageOfTotal",
    },
    eyebrow: "01  |  Investment Thesis",
    title: "Four Key Metrics & Three Core Pillars",
    lead: `High-attach GridOS software shifts mix toward recurring revenue (${fmtPct(recShareFy26Pct)} in FY\u00A02026E) and self-funded cash flow.`,
    titleBand: "auto",
  },
  stack({ gap: 14, align: "stretch", label: "brief-thesis-stack" }, [
    box(
      { height: 232, align: "stretch", valign: "stretch", label: "brief-kpi-box" },
      grid(
        {
          columns: [fr(1), fr(1)],
          rows: [fr(1), fr(1)],
          align: "stretch",
          valign: "stretch",
          label: "brief-kpi-grid",
        },
        [
          gridItem(
            { col: 0, row: 0 },
            panel(
              {
                format: "4:5",
                dividers: ["right", "bottom"],
                footer: `FY22–28E CAGR: ${fmtPct(revCagr22to28Pct)}`,
                label: "b-kpi-rev",
              },
              kpiCard({
                label: "FY 2026E Revenue",
                value: fmtDollarM(revFy26),
                delta: fmtSignedPct(revYoyFy26Pct),
                deltaTone: "positive",
                deltaLayout: "inline",
                note: `vs ${fmtDollarM(revFy25)} in FY\u00A02025`,
              }),
            ),
          ),
          gridItem(
            { col: 1, row: 0 },
            panel(
              {
                format: "4:5",
                dividers: ["left", "bottom"],
                footer: `${fmtPct(SEGMENTS[2].grossMarginFy26e)} gross margin`,
                label: "b-kpi-arr",
              },
              kpiCard({
                label: "GridOS ARR",
                value: fmtDollarM(COMPANY.gridOsArrM),
                delta: `${COMPANY.gridOsNdrPct}% NDR`,
                deltaTone: "primary",
                deltaLayout: "below",
                note: `${COMPANY.deployedSites} live sites`,
              }),
            ),
          ),
          gridItem(
            { col: 0, row: 1 },
            panel(
              {
                format: "4:5",
                dividers: ["right", "top"],
                footer: `${fmtPct(fcfMarginFy26Pct)} FCF margin`,
                label: "b-kpi-fcf",
              },
              kpiCard({
                label: "FY 2026E FCF",
                value: fmtDollarM(fcfFy26),
                delta: fmtSignedPct(fcfYoyFy26Pct),
                deltaTone: "positive",
                deltaLayout: "inline",
                note: `Up from ${fmtDollarM(fcfFy24)} FY24`,
              }),
            ),
          ),
          gridItem(
            { col: 1, row: 1 },
            panel(
              {
                format: "4:5",
                dividers: ["left", "top"],
                footer: `Spot: ${fmtPrice(COMPANY.spotPrice)}`,
                label: "b-kpi-pt",
              },
              kpiCard({
                label: "12M Target Price",
                value: fmtPrice(COMPANY.targetPrice12m),
                delta: `${fmtSignedPct(COMPANY.targetUpsidePct)} upside`,
                deltaTone: "positive",
                deltaLayout: "below",
                note: `${subjectPeer.evEbitdaFy26e.toFixed(1)}x EV/EBITDA`,
              }),
            ),
          ),
        ],
      ),
    ),
    hRule({ weight: 0.75, color: "borderStrong" }),
    flex(
      1,
      stack({ gap: 8, align: "stretch", label: "brief-pillars-stack" }, [
        text("sectionKicker", "UNDERWRITING PILLARS"),
        bulletList(
          "4:5",
          THESIS_PILLARS.map((pillar) => ({
            lead: `${pillar.code}  ${pillar.lead}`,
            body: pillar.body,
            children: "sub" in pillar ? pillar.sub.slice(0, 1) : undefined,
          })),
          { marker: "square", itemGap: 6.5, label: "brief-thesis-bullets" },
        ),
      ]),
    ),
    takeawayBox(
      "4:5",
      [
        strong("Bottom line: "),
        `MGS trades at ${subjectPeer.evEbitdaFy26e.toFixed(1)}x FY\u00A02026E EBITDA vs ${PEER_MEDIAN.evEbitdaFy26e.toFixed(1)}x peer median despite +${(subjectPeer.revGrowthFy26e - PEER_MEDIAN.revGrowthFy26e).toFixed(1)}pp faster top-line growth.`,
      ],
      { tone: "primary", label: "brief-takeaway" },
    ),
  ]),
);

// ── Page 3: Revenue & FCF Dual Charts (tests compact 4:5 isShort threshold) ──
const chartsPage = slidePage(
  "4:5",
  {
    id: "charts",
    bookmark: "Revenue & FCF",
    top: {
      left: { kind: "tracker", text: "02  |  Financial Trajectory" },
      right: COMPANY.ticker,
    },
    bottom: {
      kind: "footer",
      note: "Shaded regions denote forecast periods (FY\u00A02026E–FY\u00A02028E).",
      cite: `${COMPANY.author} estimates`,
      pageNumber: "pageOfTotal",
    },
    eyebrow: "02  |  Growth & Cash Flow",
    title: "Revenue Crosses $1B as FCF Inflects",
    lead: `Six-year FY\u00A02022–FY\u00A02028E history & forecast showing negative peak-capex years (${fmtDollarM(fcfFy22)} / ${fmtDollarM(fcfFy23)}) turning sharply positive.`,
    titleBand: "auto",
  },
  stack({ gap: 11, align: "stretch", label: "brief-charts-stack" }, [
    flex(
      1,
      exhibitCard("4:5", {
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
      exhibitCard("4:5", {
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
const mixMarginPage = slidePage(
  "4:5",
  {
    id: "mix-margin",
    bookmark: "Mix & Margin Structure",
    top: {
      left: { kind: "tracker", text: "03  |  Mix & Margin Structure" },
      right: COMPANY.ticker,
    },
    bottom: {
      kind: "footer",
      note: "Recurring revenue includes GridOS Software and Lifecycle O&M; right-hand labels show net Adj. EBITDA margin.",
      cite: `${COMPANY.author} estimates`,
      pageNumber: "pageOfTotal",
    },
    eyebrow: "03  |  Mix & Margin Structure",
    title: "Recurring Mix Crosses 20% as Margin Doubles",
    lead: `GridOS & O&M reach ${fmtPct(recShareFy28Pct)} of revenue by FY\u00A02028E while gross margin (+${(gmFy28Pct - gmFy24Pct).toFixed(1)}pp) and OpEx discipline lift EBITDA margin to ${fmtPct(ebitdaMarginFy28Pct)}.`,
    titleBand: "auto",
  },
  stack({ gap: 11, align: "stretch", label: "brief-mix-margin-stack" }, [
    flex(
      1,
      exhibitCard("4:5", {
        tag: "Exhibit 3  |  Segment Revenue Mix (%)",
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
      exhibitCard("4:5", {
        tag: "Exhibit 4  |  Margin Structure (% of Revenue)",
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

// ── Page 5: Stacked Area Revenue Scale + 4-Stage Segment Margin Flow Sankey ──
const scaleFlowPage = slidePage(
  "4:5",
  {
    id: "scale-flow",
    bookmark: "Scale & Profit Flow",
    top: {
      left: { kind: "tracker", text: "04  |  Revenue Scale & Profit Flow" },
      right: COMPANY.ticker,
    },
    bottom: {
      kind: "footer",
      note: "FY\u00A02026E segment revenues split directly into gross profit and COGS before funding OpEx, Capex, and FCF.",
      cite: `${COMPANY.author} estimates`,
      pageNumber: "pageOfTotal",
    },
    eyebrow: "04  |  Revenue Scale & Profit Flow",
    title: "Segment Scale Feeds High-Margin Cash Flow",
    lead: `Revenue compounds +${fmtPct(revCagr24to28Pct)} (FY\u00A02024–FY\u00A02028E) while GridOS (${fmtPct(SEGMENTS[2].grossMarginFy26e, 0)} GM) anchors FY\u00A02026E profit conversion.`,
    titleBand: "auto",
  },
  stack({ gap: 11, align: "stretch", label: "brief-scale-flow-stack" }, [
    flex(
      1,
      exhibitCard("4:5", {
        tag: "Exhibit 5  |  Cumulative Segment Scale ($M)",
        title: "Annual Revenue by Line of Business (FY24–FY28E)",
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
                { color: "forecast" },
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
                { color: "series3" },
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
                { color: "series2" },
              ),
              areaSeries(
                "Storage (LFP)",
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
                label: "$1B gate",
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
          { label: "brief-chart-stacked-area" },
        ),
        fill: "cardFill",
        stroke: { weight: 0.55, color: "borderLight" },
        padding: [8, 10],
        radius: 4,
        label: "brief-exhibit-stacked-area",
      }),
    ),
    flex(
      1.12,
      exhibitCard("4:5", {
        tag: "Exhibit 6  |  FY26E Margin Capture & Cash Flow ($M)",
        title: "Segment Revenue → Gross Profit / COGS → EBITDA → FCF",
        body: chart(
          sankey({
            valueFmt: "${:,.0f}M",
            nodeLabels: "nameAndValue",
            linkColorMode: "source",
            fillOpacity: 0.38,
            stages: [
              sankeyStage(
                [
                  sankeyNode("lfp", "Storage (LFP)", { color: "series1" }),
                  sankeyNode("sic", "Power Elec.", { color: "series2" }),
                  sankeyNode("gridos", "GridOS", { color: "forecast" }),
                  sankeyNode("om", "O&M", { color: "series3" }),
                ],
                { label: "Segments" },
              ),
              sankeyStage(
                [
                  sankeyNode("gp", "Gross Profit", { color: "positive" }),
                  sankeyNode("cogs", "COGS", { color: "negative" }),
                ],
                { label: "Margin" },
              ),
              sankeyStage(
                [
                  sankeyNode("ebitda", "Adj. EBITDA", { color: "positive" }),
                  sankeyNode("rd", "R&D", { color: "warning" }),
                  sankeyNode("sga", "SG&A", { color: "negative" }),
                ],
                { label: "Operating" },
              ),
              sankeyStage(
                [
                  sankeyNode("fcf", "FCF", { color: "positive" }),
                  sankeyNode("capex", "Capex", { color: "warning" }),
                  sankeyNode("taxwc", "Tax/WC", { color: "series5" }),
                ],
                { label: "Cash" },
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
              sankeyLink("gp", "ebitda", ANNUAL.ebitda[idxFy26], { color: "positive" }),
              sankeyLink("gp", "rd", rdAbsFy26M, { color: "warning" }),
              sankeyLink("gp", "sga", sgaAbsFy26M, { color: "negative" }),
              sankeyLink("ebitda", "fcf", fcfFy26, { color: "positive" }),
              sankeyLink("ebitda", "capex", capexAbsFy26M, { color: "warning" }),
              sankeyLink("ebitda", "taxwc", taxWcAbsFy26M, { color: "series5" }),
            ],
          }),
          { label: "brief-chart-sankey" },
        ),
        fill: "cardFill",
        stroke: { weight: 0.55, color: "borderLight" },
        padding: [8, 10],
        radius: 4,
        label: "brief-exhibit-sankey",
      }),
    ),
  ]),
);

// ── Page 6: Dark Regional Footprint groupedTreemap + Peer Market Cap treemap ─
const regionsPeersPage = slidePage(
  "4:5",
  {
    id: "allocation-footprint",
    theme: "dark",
    bookmark: "Regions & Peer Scale",
    top: {
      left: { kind: "tracker", text: "05  |  Regions & Peer Scale" },
      right: COMPANY.ticker,
    },
    bottom: {
      kind: "footer",
      note: "Regional tiles reconcile strictly to FY\u00A02026E revenue ($1,130M); peer market cap reflects 6-name sector pool ($32.7B).",
      cite: `${COMPANY.author} estimates`,
      pageNumber: "pageOfTotal",
    },
    eyebrow: "05  |  Regions & Peer Scale",
    title: "Regional Scale & Sector Market Cap Pool",
    lead: `North America drives ${fmtPct(REGIONAL_MIX_FY26E[0].sharePct)} of revenue (${fmtDollarM(REGIONAL_MIX_FY26E[0].revM)}); MGS is ${fmtPct(mgsMktCapSharePct)} of peer cap.`,
    titleBand: "auto",
  },
  stack({ gap: 11, align: "stretch", label: "brief-treemaps-stack" }, [
    flex(
      1.08,
      exhibitCard("4:5", {
        tag: "Exhibit 7  |  FY26E Regional Revenue by Power Market ($M)",
        title: `Revenue Footprint Across Three Regions & Seven Grids (${fmtDollarM(revFy26)})`,
        body: chart(
          groupedTreemap({
            sort: "none",
            valueFmt: "${:,.0f}M",
            percentFmt: "{:.0%}",
            groupLabels: "nameAndPercent",
            tileLabels: "nameAndValue",
            legendLoc: "top",
            groups: [
              treemapGroup(
                "North America",
                naMarkets.map((m) => treemapItem(m.code, m.revM)),
                { color: "series1" },
              ),
              treemapGroup(
                "Europe & UK",
                euMarkets.map((m) => treemapItem(m.code, m.revM)),
                { color: "forecast" },
              ),
              treemapGroup(
                "APAC",
                apacMarkets.map((m) =>
                  treemapItem(m.code.replace(" (AU)", "").replace(" (JP)", ""), m.revM),
                ),
                { color: "warning" },
              ),
            ],
          }),
          { label: "brief-chart-regional-treemap" },
        ),
        fill: "cardFill",
        stroke: { weight: 0.55, color: "borderLight" },
        padding: [8, 10],
        radius: 4,
        label: "brief-exhibit-regional-treemap",
      }),
    ),
    flex(
      1,
      exhibitCard("4:5", {
        tag: `Exhibit 8  |  Sector Equity Market Cap Pool ($${totalPeerMktCapB.toFixed(1)}B)`,
        title: "Grid Storage Peer Market Cap Share (MGS Highlighted)",
        body: chart(
          treemap({
            valueFmt: "${:.1f}B",
            percentFmt: "{:.1%}",
            tileLabels: "nameValueAndPercent",
            legendLoc: "none",
            items: PEER_COMPS.map((p) =>
              treemapItem(PEER_TREEMAP_LABEL[p.ticker] ?? p.ticker, p.marketCapB, {
                color: PEER_TREEMAP_COLOR[p.ticker] ?? "series5",
              }),
            ),
          }),
          { label: "brief-chart-peer-treemap" },
        ),
        fill: "cardFill",
        stroke: { weight: 0.55, color: "borderLight" },
        padding: [8, 10],
        radius: 4,
        label: "brief-exhibit-peer-treemap",
      }),
    ),
  ]),
);

// ── Page 7: FY26E P&L-to-FCF Waterfall + Light Football Field (compact 4:5) ─
const RANGE_TONE_COLOR: Readonly<Record<(typeof VALUATION_RANGES)[number]["tone"], string>> = {
  muted: "series5",
  primary: "series1",
  forecast: "forecast",
  target: "positive",
};

const bridgeRangePage = slidePage(
  "4:5",
  {
    id: "bridge-range",
    bookmark: "Bridge & Valuation Range",
    top: {
      left: { kind: "tracker", text: "06  |  Conversion & Range" },
      right: COMPANY.ticker,
    },
    bottom: {
      kind: "footer",
      note: "FY\u00A02026E cash conversion reconciles to P&L schedule; valuation reflects 44.0M diluted shares and $185M net cash.",
      cite: `${COMPANY.author} estimates`,
      pageNumber: "pageOfTotal",
    },
    eyebrow: "06  |  P&L Conversion & Valuation",
    title: "Revenue-to-FCF Walk & Fair Value Range",
    lead: `FY\u00A02026E converts ${fmtDollarM(revFy26)} revenue into ${fmtDollarM(fcfFy26)} FCF (${fmtPct(fcfMarginFy26Pct)}); triangulation centers around ${fmtPrice(COMPANY.targetPrice12m, 0)}\u2060/\u2060sh.`,
    titleBand: "auto",
  },
  stack({ gap: 11, align: "stretch", label: "brief-bridge-range-stack" }, [
    flex(
      1,
      exhibitCard("4:5", {
        tag: "Exhibit 9  |  FY26E Revenue to FCF Walk ($M)",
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
      exhibitCard("4:5", {
        tag: "Exhibit 10  |  Valuation Football Field ($/sh)",
        title: "Implied Share Price Across Methodologies",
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

// ── Page 8: Scenario Valuation + Peer Multiples Snapshot + Disclosures link ──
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

const valuationPage = slidePage(
  "4:5",
  {
    id: "valuation",
    theme: "dark",
    bookmark: "Scenarios & Peers",
    top: {
      left: { kind: "tracker", text: "07  |  Valuation & Comps" },
      right: [`${COMPANY.rating} · `, pageNumber(), " / ", totalPages()],
    },
    bottom: { kind: "disclaimer", runs: DISCLAIMER_TEXT },
    eyebrow: "07  |  Scenario Valuation & Peers",
    title: `Risk / Reward Skews Positive (${fmtPrice(bearFy28, 0)}–${fmtPrice(bullFy28, 0)})`,
    lead: `Base FY\u00A02028E (${fmtPrice(baseFy28, 0)}) and Bull (${fmtPrice(bullFy28, 0)}) reflect re-rating toward software-enabled peer multiples.`,
    titleBand: "auto",
  },
  stack({ gap: 11, align: "stretch", label: "brief-val-stack" }, [
    flex(
      1,
      exhibitCard("4:5", {
        tag: "Exhibit 11  |  Five-Scenario Paths (USD / sh)",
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
        text("subtitle", "* Subject company (highlighted)", { align: "end" }),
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
        text(
          "linkBar",
          [
            link(`mailto:${COMPANY.contactEmail}`, "Email desk"),
            "  ·  ",
            link("#cover", "Cover ↑"),
          ],
          { align: "end" },
        ),
      ]),
    ),
  ]),
);

const spec = document({
  metadata: {
    title: `${COMPANY.name} (${COMPANY.ticker}) — 4:5 Executive Brief`,
    author: COMPANY.author,
    subject: `${COMPANY.sector} — ${COMPANY.memoId}`,
    keywords: ["Meridian Grid Systems", "MGS", "Grid Storage", "Executive Brief"],
  },
  defaultPageSize: FORMAT_METRICS["4:5"].pageSize,
  themes: {
    light: BRIEF_LIGHT_THEME,
    dark: BRIEF_DARK_THEME,
  },
  defaultTheme: "light",
  pages: [
    coverPage,
    thesisPage,
    chartsPage,
    mixMarginPage,
    scaleFlowPage,
    regionsPeersPage,
    bridgeRangePage,
    valuationPage,
  ],
});

const doc: BuiltDocument = builtDocument({
  spec,
  assets: {
    coverSubstation: assetFile("assets/cover-substation.jpg"),
    markLight: assetFile("assets/meridian-mark-light.svg"),
  },
});

export default doc;
