import {
  appendFallbackFonts,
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
import { ZH_FONT_FALLBACKS } from "./fonts.ts";

const c = createConsulting("4:5");

// ── 派生指标（单一数据源：data.ts） ──────────────────────────────────────────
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

const zhSource = (cite: string, note?: string) =>
  c.source(
    note !== undefined
      ? { note, cite, noteLabel: "注：", sourceLabel: "来源：" }
      : { cite, sourceLabel: "来源：" },
  );

// ── 主题（基于 consulting 4:5 浅色/深色主题并追加中文字体回退栈） ──────────────
const lightTheme = extendTheme(appendFallbackFonts(c.themes.light, ZH_FONT_FALLBACKS), {
  colors: {
    accentTint: "#EBF2F8",
    forecastTint: "#EEF6F5",
  },
  textStyles: {
    brandTitle: { letterSpacing: 0 },
    tracker: { letterSpacing: 0.3 },
    slideTitle: { size: 20.5, leading: 26, letterSpacing: 0 },
    lead: { size: 10.5, leading: 15.5 },
    moduleTitle: { size: 12, leading: 16.5 },
    subtitle: { size: 8.8, leading: 12.5 },
    body: { size: 9.6, leading: 14.2 },
    kpiLabel: { size: 9.0, leading: 12.2 },
    kpiValue: { size: 22.5, leading: 26 },
    kpiDelta: { size: 9.2, leading: 12.5 },
    kpiNote: { size: 8.4, leading: 11.8 },
    takeaway: { size: 9.4, leading: 13.8 },
    cardFooter: { size: 8.0, leading: 11.0 },
    source: { size: 7.6, leading: 10.6 },
    ribbonKicker: {
      fontRole: "sans",
      size: 7.2,
      weight: 500,
      leading: 9.8,
      color: "muted",
      letterSpacing: 0.2,
    },
    ribbonVal: {
      fontRole: "sans",
      size: 13.5,
      weight: 700,
      leading: 16.5,
      color: "primary",
      tnum: true,
    },
    sectionKicker: {
      fontRole: "sans",
      size: 8.4,
      weight: 700,
      leading: 11.2,
      color: "secondary",
      letterSpacing: 0.6,
    },
  },
});

const darkTheme = extendTheme(appendFallbackFonts(c.themes.dark, ZH_FONT_FALLBACKS), {
  colors: {
    subjectTint: "#20344A",
    accentTint: "#1C2B3B",
  },
  textStyles: {
    tracker: { letterSpacing: 0.3 },
    slideTitle: { size: 19.5, leading: 25, letterSpacing: 0 },
    lead: { size: 10.2, leading: 14.8 },
    moduleTitle: { size: 11.8, leading: 15.8 },
    subtitle: { size: 8.5, leading: 12 },
    source: { size: 7.6, leading: 10.6 },
    heroTitleDisplay: {
      fontRole: "serif",
      size: 34,
      weight: 700,
      leading: 42,
      letterSpacing: 0,
      color: "#FFFFFF",
      strongWeight: 700,
    },
    heroSubtitle: {
      size: 12.2,
      leading: 18.5,
      color: "#DCE7F3",
    },
    coverPill: {
      fontRole: "sans",
      size: 8.0,
      weight: 700,
      leading: 10.5,
      color: "#061422",
      letterSpacing: 0.4,
      tnum: true,
    },
    coverMemo: {
      extends: "coverPill",
      weight: 400,
      color: "#CBD9E8",
      letterSpacing: 0.3,
      tnum: null,
    },
    linkBar: {
      fontRole: "sans",
      size: 8.4,
      weight: 500,
      leading: 12,
      color: "lead",
      linkColor: "secondary",
      linkUnderline: true,
      tnum: true,
    },
    tblBrief: {
      fontRole: "sans",
      size: 8.4,
      weight: 400,
      leading: 11.4,
      color: "ink",
      tnum: true,
      strongWeight: 700,
    },
    tblBriefHeader: {
      extends: "tblBrief",
      size: 7.8,
      weight: 700,
      leading: 10.6,
      color: "primary",
      strongWeight: null,
    },
    tblBriefSub: {
      extends: "tblBrief",
      weight: 700,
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

// ── 第 1 页：封面（全出血摄影背景 + 渐变遮罩 + 4:5 竖版元信息） ────────────────
const coverPage = page(
  {
    id: "cover",
    theme: "dark",
    bookmark: "封面",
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
          text("coverPill", `${COMPANY.rating}  |  目标价 ${fmtPrice(COMPANY.targetPrice12m, 0)}`),
        ),
      ]),
    ),
    layerItem(
      { align: "stretch", valign: "stretch", inset: [86, 36, 54, 36] },
      c.hero({
        align: "start",
        valign: "optical",
        eyebrow: `执行摘要简报  ·  ${COMPANY.ticker}`,
        rule: "accent",
        title: `${COMPANY.name}：\n构网型储能规模拐点`,
        titleScale: "display",
        subtitle: `高搭载率软件储能推动 FY26E 营收增至 ${fmtDollarM(revFy26)}（同比 ${fmtSignedPct(revYoyFy26Pct)}），迈入内生正自由现金流周期。`,
        meta: [
          {
            label: "评级与现价",
            value: `${COMPANY.rating}  ·  ${fmtPrice(COMPANY.spotPrice)}`,
          },
          {
            label: "12个月目标价 / 上行空间",
            value: `${fmtPrice(COMPANY.targetPrice12m)}  (+$${COMPANY.targetUpsideDollar.toFixed(2)}/股, ${fmtSignedPct(COMPANY.targetUpsidePct)})`,
          },
          {
            label: "FY26E 营收 / 自由现金流",
            value: `${fmtDollarM(revFy26)}  /  ${fmtDollarM(fcfFy26)} (${fmtPct(fcfMarginFy26Pct)} 利润率)`,
          },
          {
            label: "在手签约订单",
            value: `$${COMPANY.backlogB.toFixed(1)}B  (${COMPANY.backlogGwh.toFixed(1)} GWh, 同比 +${COMPANY.backlogYoyPct.toFixed(0)}%)`,
          },
        ],
        byline: {
          author: COMPANY.author,
          date: COMPANY.date,
        },
        note: "阅读导览：核心指标与论点 · 营收与现金流 · 结构与利润率 · 损益转化与估值 · 情景与同业。",
        label: "brief-cover-hero",
      }),
    ),
    layerItem(
      { align: "stretch", valign: "end", inset: [0, 36, 22, 36] },
      stack({ gap: 6, align: "stretch" }, [
        hRule({ weight: 0.6, color: "#7CB7EE55" }),
        row({ justify: "space-between", valign: "center" }, [
          text("coverMemo", COMPANY.sector),
          text("coverMemo", [`${COMPANY.memoId}  ·  `, pageNumber(), " / ", totalPages()]),
        ]),
      ]),
    ),
  ]),
);

// ── 第 2 页：核心投资逻辑与 KPI 概览 ─────────────────────────────────────────
const thesisPage = c.page(
  {
    id: "thesis",
    bookmark: "核心逻辑与指标",
    top: {
      left: c.branding(COMPANY.name, "执行简报"),
      right: c.sticker("01 / 投资逻辑"),
    },
    bottom: c.footer({
      source: zhSource(`${COMPANY.author}；公司模型预测`),
      pageNumber: "pageOfTotal",
    }),
    eyebrow: "01  |  投资逻辑",
    title: "四大核心指标与三大看多支柱",
    lead: `高搭载率 GridOS 推动收入向经常性业务倾斜（FY26E 占 ${fmtPct(recShareFy26Pct)}），实现内生现金流。`,
    titleBand: "auto",
  },
  stack({ gap: 14, align: "stretch", label: "brief-thesis-stack" }, [
    box(
      { height: 228, align: "stretch", valign: "stretch", label: "brief-kpi-box" },
      c.slideGrid({ cols: 12, rows: 4, label: "brief-kpi-grid" }, [
        c.module(
          {
            col: 0,
            row: 0,
            span: "6x2",
            footer: `FY22–28E 复合增速：${fmtPct(revCagr22to28Pct)}`,
            label: "b-kpi-rev",
          },
          c.kpi({
            label: "FY26E 营业总收入",
            value: fmtDollarM(revFy26),
            delta: fmtSignedPct(revYoyFy26Pct),
            deltaTone: "positive",
            deltaLayout: "inline",
            note: `对比 FY25 ${fmtDollarM(revFy25)}`,
          }),
        ),
        c.module(
          {
            col: 6,
            row: 0,
            span: "6x2",
            footer: `分部毛利率 ${fmtPct(SEGMENTS[2].grossMarginFy26e)}`,
            label: "b-kpi-arr",
          },
          c.kpi({
            label: "GridOS 年度经常性收入",
            value: fmtDollarM(COMPANY.gridOsArrM),
            delta: `${COMPANY.gridOsNdrPct}% 净留存率 (NDR)`,
            deltaTone: "primary",
            deltaLayout: "below",
            note: `已投运 ${COMPANY.deployedSites} 座场站`,
          }),
        ),
        c.module(
          {
            col: 0,
            row: 2,
            span: "6x2",
            footer: `FCF 利润率 ${fmtPct(fcfMarginFy26Pct)}`,
            label: "b-kpi-fcf",
          },
          c.kpi({
            label: "FY26E 自由现金流",
            value: fmtDollarM(fcfFy26),
            delta: fmtSignedPct(fcfYoyFy26Pct),
            deltaTone: "positive",
            deltaLayout: "inline",
            note: `较 FY24 ${fmtDollarM(fcfFy24)} 大幅抬升`,
          }),
        ),
        c.module(
          {
            col: 6,
            row: 2,
            span: "6x2",
            footer: `当前现货价：${fmtPrice(COMPANY.spotPrice)}`,
            label: "b-kpi-pt",
          },
          c.kpi({
            label: "12个月目标价",
            value: fmtPrice(COMPANY.targetPrice12m),
            delta: `${fmtSignedPct(COMPANY.targetUpsidePct)} 上行空间`,
            deltaTone: "positive",
            deltaLayout: "below",
            note: `现价对应 ${subjectPeer.evEbitdaFy26e.toFixed(1)}x EV/EBITDA`,
          }),
        ),
      ]),
    ),
    hRule({ weight: 0.75, color: "borderStrong" }),
    flex(
      1,
      stack({ gap: 8, align: "stretch", label: "brief-pillars-stack" }, [
        text("sectionKicker", "核心承销支柱"),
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
        strong("核心结论："),
        `尽管 MGS 营收增速领先同业中位数 +${(subjectPeer.revGrowthFy26e - PEER_MEDIAN.revGrowthFy26e).toFixed(1)}pp，当前 EV/FY26E EBITDA 仅为 ${subjectPeer.evEbitdaFy26e.toFixed(1)}x，较同业中位数 ${PEER_MEDIAN.evEbitdaFy26e.toFixed(1)}x 存在显著折价。`,
      ],
      { tone: "primary", label: "brief-takeaway" },
    ),
  ]),
);

// ── 第 3 页：营收与自由现金流双图（触发 4:5 紧凑图表字号阈值） ────────────────
const chartsPage = c.page(
  {
    id: "charts",
    bookmark: "营收与现金流",
    top: {
      left: c.tracker("02  |  财务轨迹"),
      right: c.sticker(COMPANY.ticker),
    },
    bottom: c.footer({
      source: zhSource(
        `${COMPANY.author}预测`,
        "两幅图表高度均低于 4:5 紧凑阈值 (180pt)，自动启用紧凑图表排版尺度。",
      ),
      pageNumber: "pageOfTotal",
    }),
    eyebrow: "02  |  增长与现金流",
    title: "营收跨越十亿美元，FCF 迎来拐点",
    lead: `FY22–FY28E 历史与预测显示，度过扩产高峰（${fmtDollarM(fcfFy22)} / ${fmtDollarM(fcfFy23)}）后 FCF 强劲转正。`,
    titleBand: "auto",
  },
  stack({ gap: 11, align: "stretch", label: "brief-charts-stack" }, [
    flex(
      1,
      c.exhibitFrame({
        tag: "图表 1  |  营收规模",
        title: "年度营业总收入（百万美元，FY22–FY28E）",
        body: chart(
          timelineBars({
            categories: ANNUAL.categories,
            values: ANNUAL.revenue,
            forecastStart: ANNUAL.forecastStart,
            actualLabel: "实际",
            forecastLabel: "预测",
            axisLabel: "$M",
            valueFmt: "${:,.0f}",
            showValues: true,
            legendLoc: "top",
            marks: [
              referenceLine(1000, {
                label: "$1B 里程碑",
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
        tag: "图表 2  |  现金转化",
        title: "自由现金流 FCF（百万美元，FY22–FY28E）",
        body: chart(
          timelineBars({
            categories: ANNUAL.categories,
            values: ANNUAL.fcf,
            forecastStart: ANNUAL.forecastStart,
            actualLabel: "实际",
            forecastLabel: "预测",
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
          text("ribbonKicker", "营收 CAGR 22-28E"),
          text("ribbonVal", fmtPct(revCagr22to28Pct)),
        ]),
      ),
      box(
        { fill: "surface", padding: [6, 8], radius: 3 },
        stack({ gap: 1.5 }, [
          text("ribbonKicker", "FY26E 毛利率"),
          text("ribbonVal", fmtPct(gmFy26Pct)),
        ]),
      ),
      box(
        { fill: "surface", padding: [6, 8], radius: 3 },
        stack({ gap: 1.5 }, [
          text("ribbonKicker", "FY26E EBITDA 率"),
          text("ribbonVal", fmtPct(ebitdaMarginFy26Pct)),
        ]),
      ),
      box(
        { fill: "forecastTint", padding: [6, 8], radius: 3 },
        stack({ gap: 1.5 }, [
          text("ribbonKicker", "FY28E FCF 利润率"),
          text("ribbonVal", fmtPct(fcfMarginFy28Pct), { color: "positive" }),
        ]),
      ),
    ]),
  ]),
);

// ── 第 4 页：横向堆叠收入结构 + 双向利润率拆解（4:5 紧凑尺度） ─────────────────
const mixMarginPage = c.page(
  {
    id: "mix-margin",
    bookmark: "结构与利润率",
    top: {
      left: c.tracker("03  |  收入结构与利润率"),
      right: c.sticker(COMPANY.ticker),
    },
    bottom: c.footer({
      source: zhSource(
        `${COMPANY.author}预测`,
        "4:5 竖版紧凑横向堆叠双展板：段内标签自动适配对比度，双向图末端加粗显示净 EBITDA 率。",
      ),
      pageNumber: "pageOfTotal",
    }),
    eyebrow: "03  |  收入结构与利润率拆解",
    title: "经常性占比跨越 20%，EBITDA 率翻倍",
    lead: `GridOS 与运维占比于 FY28E 达 ${fmtPct(recShareFy28Pct)}，毛利率 +${(gmFy28Pct - gmFy24Pct).toFixed(1)}pp 叠加费用杠杆推升 EBITDA 率至 ${fmtPct(ebitdaMarginFy28Pct)}。`,
    titleBand: "auto",
  },
  stack({ gap: 11, align: "stretch", label: "brief-mix-margin-stack" }, [
    flex(
      1,
      c.exhibitFrame({
        tag: "图表 3  |  100% 分部占比（横向堆叠）",
        title: "分业务线营收占比构成（占总营收 %）",
        body: chart(
          stackedHorizontalBars({
            categories: fy24to28Categories,
            axisLabel: "营收占比 (%)",
            valueFmt: "{:.0f}%",
            showTotals: false,
            segmentLabels: "fit",
            legendLoc: "top",
            series: [
              barSeries("GridOS", gridOsShareFy24to28, { color: "forecast" }),
              barSeries("运维", omShareFy24to28, { color: "series3" }),
              barSeries("电力电子", sicShareFy24to28, { color: "series2" }),
              barSeries("储能系统", lfpShareFy24to28, { color: "series1" }),
            ],
            marks: [
              referenceLine(20, {
                label: "20% 门槛",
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
        tag: "图表 4  |  双向利润率拆解（占营收 %）",
        title: "毛利率 (+) vs. 营业费用 (-) → 经调整 EBITDA 率",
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

// ── 第 5 页：FY26E 损益至现金流瀑布图 + 浅色足球场估值图 ────────────────────
const RANGE_TONE_COLOR: Readonly<Record<(typeof VALUATION_RANGES)[number]["tone"], string>> = {
  muted: "series5",
  primary: "series1",
  forecast: "forecast",
  target: "positive",
};

const bridgeRangePage = c.page(
  {
    id: "bridge-range",
    bookmark: "损益桥与估值区间",
    top: {
      left: c.tracker("04  |  利润转化与估值"),
      right: c.sticker(COMPANY.ticker),
    },
    bottom: c.footer({
      source: zhSource(
        `${COMPANY.author}预测`,
        "4:5 竖版双展板：含中间小计的紧凑瀑布图（仅标注自动图例）及浅色足球场估值图。",
      ),
      pageNumber: "pageOfTotal",
    }),
    eyebrow: "04  |  损益转化与估值",
    title: "营收至 FCF 转化路径与公允价值区间",
    lead: `FY26E 将 ${fmtDollarM(revFy26)} 营收转化为 ${fmtDollarM(fcfFy26)} 自由现金流（${fmtPct(fcfMarginFy26Pct)}）；多维估值中枢锚定 ${fmtPrice(COMPANY.targetPrice12m, 0)}/股。`,
    titleBand: "auto",
  },
  stack({ gap: 11, align: "stretch", label: "brief-bridge-range-stack" }, [
    flex(
      1,
      c.exhibitFrame({
        tag: "图表 5  |  FY26E 营收至 FCF 桥梁 ($M)",
        title: "全口径损益至现金流转化瀑布图",
        body: chart(
          varianceBridge({
            axisLabel: "$M",
            valueFmt: "${:,.0f}",
            totalLabel: "小计/合计",
            positiveLabel: "正向拉动",
            negativeLabel: "成本/流出",
            showValues: true,
            steps: [
              bridgeTotal("营收", revFy26),
              bridgeDelta("成本", cogsFy26M),
              bridgeTotal("毛利", ANNUAL.grossProfit[idxFy26]),
              bridgeDelta("费用", opexFy26M),
              bridgeTotal("EBITDA", ANNUAL.ebitda[idxFy26]),
              bridgeDelta("资本开支", capexFy26M),
              bridgeDelta("税费/WC", FY26E_TAX_AND_WC_M),
              bridgeTotal("FCF", fcfFy26),
            ],
            marks: [
              referenceLine(100, {
                label: "$100M FCF 底线",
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
        tag: "图表 6  |  足球场估值汇总 ($/股)",
        title: "隐含每股价值区间（浅色主题）",
        body: chart(
          footballField({
            axisLabel: "$/股",
            valueFmt: "${:,.0f}",
            rangeLabel: "估值区间",
            midpointLabel: "中值",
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
                label: "核心价值带",
                labelPlacement: "legend",
                color: "positive",
                opacity: 0.12,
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

// ── 第 6 页：多情景估值 + 同业倍数速览 + 披露链接 ────────────────────────────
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
      "同业中位数",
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
    bookmark: "情景路径与同业",
    top: {
      left: c.tracker("05  |  估值与可比公司"),
      right: c.sticker([`${COMPANY.rating} · `, pageNumber(), " / ", totalPages()]),
    },
    bottom: c.disclaimer(DISCLAIMER_TEXT),
    eyebrow: "05  |  情景估值与同业",
    title: `风险收益比显著偏正（${fmtPrice(bearFy28, 0)}–${fmtPrice(bullFy28, 0)}）`,
    lead: `FY28E 基准情景（${fmtPrice(baseFy28, 0)}）与乐观情景（${fmtPrice(bullFy28, 0)}）均反映向软件赋能型同业倍数的估值重估。`,
    titleBand: "auto",
  },
  stack({ gap: 11, align: "stretch", label: "brief-val-stack" }, [
    flex(
      1,
      c.exhibitFrame({
        tag: "图表 7  |  五情景股价路径（美元/股）",
        title: "隐含每股价值演变轨迹（FY24–FY28E）",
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
                label: `现价 ${fmtPrice(SCENARIOS.spotPrice)}`,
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
        text("moduleTitle", "FY26E 可比公司估值倍数速览"),
        text("subtitle", "* 标的公司（高亮显示）"),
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
          tableHeaderRow([
            "代码",
            "EV / 营收",
            "EV / EBITDA",
            "营收增速",
            "EBITDA 率",
            "经常性占比",
          ]),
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
          "完整报告与信息披露：",
          link(COMPANY.contactUrl, "northbridge.example/mgs-fy26"),
        ]),
        text("linkBar", [
          link(`mailto:${COMPANY.contactEmail}`, "联系研究团队"),
          "  ·  ",
          link("#cover", "返回封面 ↑"),
        ]),
      ]),
    ),
  ]),
);

const spec = c.document({
  metadata: {
    title: `${COMPANY.name} (${COMPANY.ticker}) — 4:5 执行摘要简报`,
    author: COMPANY.author,
    subject: `${COMPANY.sector} — ${COMPANY.memoId}`,
    keywords: ["子午电网系统", "MGS", "4:5 简报", "中文示例", "f10"],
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
