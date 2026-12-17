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
  exhibit,
  flex,
  fr,
  grid,
  growthArrow,
  hRule,
  image,
  linearGradient,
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
  varianceBridge,
  vRule,
  vSpacer,
} from "f10-engine";
import type { BuiltDocument, NodeSpec, TableRowSpec } from "f10-engine";
import {
  ANNUAL,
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
  formatScheduleCell,
} from "./data.ts";
import { ZH_FONT_FALLBACKS } from "./fonts.ts";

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
const recGpFy26M = (segGpFy26M[2] ?? 0) + (segGpFy26M[3] ?? 0);
const recGpShareFy26Pct = (recGpFy26M / totalGpFy26M) * 100;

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

// ── 从零构建的编辑风格主题（纯核心 f10-engine） ───────────────────────────────
const editorialTheme = theme({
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
    gradStart: "#DFECF5",
    gradEnd: "#E6F3F0",
  },
  fonts: {
    serif: ["Newsreader", ...ZH_FONT_FALLBACKS.serif],
    sans: ["Instrument Sans", ...ZH_FONT_FALLBACKS.sans],
    mono: ["JetBrains Mono", ...ZH_FONT_FALLBACKS.mono],
  },
  textStyles: {
    // 衬线体排版（Newsreader + Noto Serif CJK SC，字重 400 / 700）
    displayHeadline: {
      fontRole: "serif",
      size: 17.5,
      weight: 700,
      leading: 23.0,
      color: "ink",
      letterSpacing: 0,
      strongWeight: 700,
    },
    deckItalic: {
      fontRole: "serif",
      size: 8.8,
      weight: 400,
      leading: 13.0,
      color: "muted",
      strongWeight: 700,
      tnum: true,
    },
    sectionHeading: {
      fontRole: "serif",
      size: 11.2,
      weight: 700,
      leading: 14.8,
      color: "navy",
      letterSpacing: 0,
    },
    prose: {
      fontRole: "serif",
      size: 8.0,
      weight: 400,
      leading: 12.2,
      color: "body",
      strongWeight: 700,
      strongColor: "ink",
      linkColor: "navy",
      linkUnderline: true,
      tnum: true,
    },
    proseCompact: {
      fontRole: "serif",
      size: 7.25,
      weight: 400,
      leading: 10.6,
      color: "body",
      strongWeight: 700,
      strongColor: "ink",
      tnum: true,
    },
    pullQuote: {
      fontRole: "serif",
      size: 8.6,
      weight: 400,
      leading: 13.0,
      color: "navy",
      strongWeight: 700,
    },
    // 无衬线体栏眉与 UI 标签（Instrument Sans + Noto Sans CJK SC）
    mastheadPub: {
      fontRole: "sans",
      size: 8.4,
      weight: 700,
      leading: 10.8,
      color: "navy",
      letterSpacing: 0.8,
    },
    kicker: {
      fontRole: "sans",
      size: 6.9,
      weight: 700,
      leading: 9.2,
      color: "oxblood",
      letterSpacing: 0.6,
    },
    kickerNavy: {
      fontRole: "sans",
      size: 6.8,
      weight: 700,
      leading: 9.0,
      color: "navy",
      letterSpacing: 0.55,
    },
    ratingBadge: {
      fontRole: "sans",
      size: 8.0,
      weight: 700,
      leading: 10.2,
      color: "white",
      letterSpacing: 0.8,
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
      size: 8.6,
      weight: 700,
      leading: 11.4,
      color: "ink",
    },
    exhibitSub: {
      fontRole: "sans",
      size: 6.9,
      weight: 400,
      leading: 9.6,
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
    // 等宽体元信息、代码与脚注（JetBrains Mono + Noto Sans Mono CJK SC）
    monoMeta: {
      fontRole: "mono",
      size: 6.6,
      weight: 400,
      leading: 9.2,
      color: "muted",
      letterSpacing: 0.15,
      tnum: true,
    },
    monoMetaBold: {
      fontRole: "mono",
      size: 6.8,
      weight: 700,
      leading: 9.4,
      color: "ink",
      tnum: true,
    },
    monoCaption: {
      fontRole: "sans",
      size: 6.3,
      weight: 400,
      leading: 9.0,
      color: "muted",
      tnum: true,
      strongWeight: 700,
      strongColor: "ink",
      linkColor: "navy",
      linkUnderline: true,
    },
    monoPageNum: {
      fontRole: "mono",
      size: 6.8,
      weight: 700,
      leading: 9.2,
      color: "navy",
      tnum: true,
    },
    // 表格字号
    tblHdr: {
      fontRole: "sans",
      size: 6.7,
      weight: 700,
      leading: 8.8,
      color: "navy",
      tnum: true,
    },
    tblSec: {
      fontRole: "sans",
      size: 6.3,
      weight: 700,
      leading: 8.4,
      color: "oxblood",
      letterSpacing: 0.4,
      tnum: true,
    },
    tblCell: {
      fontRole: "mono",
      size: 6.6,
      weight: 400,
      leading: 9.0,
      color: "ink",
      strongWeight: 700,
      tnum: true,
    },
    tblCellSub: {
      fontRole: "mono",
      size: 6.6,
      weight: 700,
      leading: 9.0,
      color: "ink",
      tnum: true,
    },
    tblCellTot: {
      fontRole: "mono",
      size: 6.8,
      weight: 700,
      leading: 9.2,
      color: "navy",
      tnum: true,
    },
    tblLabel: {
      fontRole: "sans",
      size: 6.6,
      weight: 400,
      leading: 9.0,
      color: "body",
      strongWeight: 700,
      tnum: true,
    },
    tblPeerHdr: {
      fontRole: "sans",
      size: 7.2,
      weight: 700,
      leading: 9.4,
      color: "navy",
      tnum: true,
    },
    tblPeerCell: {
      fontRole: "mono",
      size: 7.1,
      weight: 400,
      leading: 9.6,
      color: "ink",
      strongWeight: 700,
      tnum: true,
    },
    tblPeerSub: {
      fontRole: "mono",
      size: 7.1,
      weight: 700,
      leading: 9.6,
      color: "navy",
      tnum: true,
    },
    tblPeerName: {
      fontRole: "sans",
      size: 7.2,
      weight: 400,
      leading: 9.6,
      color: "ink",
      strongWeight: 700,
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
      stripeFill: "white",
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
      stripeFill: "white",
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
    legendCardFill: "white",
    legendCardBorder: "ruleLight",
    calloutFill: "white",
    referenceLineColor: "oxblood",
    markerHaloColor: "paper",
    compactThresholds: { narrowWidth: 260, shortHeight: 165 },
    minPlotSize: { width: 70, height: 48 },
    typography: {
      regular: { tickSize: 6.8, axisLabelSize: 7.0, valueSize: 6.3, legendSize: 6.7 },
      compact: { tickSize: 6.2, axisLabelSize: 6.4, valueSize: 5.8, legendSize: 6.2 },
    },
  },
});

const gradHighlight = linearGradient({
  start: { x: 0, y: 0 },
  end: { x: 1, y: 1 },
  stops: [
    { offset: 0, color: "gradStart" },
    { offset: 1, color: "gradEnd" },
  ],
});

const kvLine = (label: string, value: string, valColor = "ink"): NodeSpec =>
  row({ justify: "space-between", valign: "center", gap: 4 }, [
    text("monoMeta", label),
    text("monoMetaBold", value, { color: valColor, align: "end" }),
  ]);

const runningFooter = (noteText: string): NodeSpec =>
  stack({ gap: 4, align: "stretch" }, [
    hRule({ weight: 0.55, color: "ruleDark" }),
    row({ justify: "space-between", valign: "center", gap: 12 }, [
      flex(1, text("monoCaption", noteText)),
      text("monoPageNum", ["第 ", pageNumber(), " 页 / 共 ", totalPages(), " 页"], {
        align: "end",
      }),
    ]),
  ]);

// ── 紧凑损益表行（第 1 页右栏） ──────────────────────────────────────────────
const pnlRows: TableRowSpec[] = [
  tableRow([tableCell("利润表摘要", { colSpan: 6 })], { kind: "section" }),
  ...SCHEDULE_LINES.slice(0, 8).map((line) => {
    const kind = "kind" in line ? (line.kind === "section_total" ? "subtotal" : line.kind) : "data";
    const indent = "indent" in line ? 5 : undefined;
    const shortLabel = line.label
      .replace("营业总收入 ($M)", "营业收入 ($M)")
      .replace("毛利率 (%)", "毛利率")
      .replace("研发与工程费用", "研发费用")
      .replace("销售、管理与现场运维", "销管及运维")
      .replace("EBITDA 利润率 (%)", "EBITDA 率");
    return tableRow(
      [
        tableCell(kind === "data" ? shortLabel : strong(shortLabel), {
          indent,
          color: kind !== "data" ? "navy" : undefined,
        }),
        formatScheduleCell(line.fy24, line.format),
        formatScheduleCell(line.fy25, line.format),
        tableCell(formatScheduleCell(line.fy26e, line.format), {
          fill: shortLabel === "经调整 EBITDA" ? gradHighlight : undefined,
          color: kind !== "data" ? "navy" : undefined,
        }),
        formatScheduleCell(line.fy27e, line.format),
        formatScheduleCell(line.fy28e, line.format),
      ],
      { kind },
    );
  }),
  tableRow([tableCell("现金流与每股收益", { colSpan: 6 })], { kind: "section" }),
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
      .replace("资本开支 (Capex)", "资本开支")
      .replace("自由现金流 (FCF)", "自由现金流")
      .replace("Non-GAAP EPS ($/股)", "EPS ($/股)");
    return tableRow(
      [
        tableCell(kind === "data" ? shortLabel : strong(shortLabel), {
          indent,
          color: kind !== "data" ? "navy" : undefined,
        }),
        formatScheduleCell(line.fy24, line.format),
        formatScheduleCell(line.fy25, line.format),
        tableCell(formatScheduleCell(line.fy26e, line.format), {
          fill: kind === "total" ? gradHighlight : undefined,
          color: kind !== "data" ? "navy" : undefined,
        }),
        formatScheduleCell(line.fy27e, line.format),
        formatScheduleCell(line.fy28e, line.format),
      ],
      { kind },
    );
  }),
];

// ── 第 1 页：股票研究简报首页 ────────────────────────────────────────────────
const page1 = page(
  {
    id: "p1",
    size: pageSize("Letter"),
    fill: "paper",
    bookmark: "第 1 页 — 投资逻辑与财务摘要",
  },
  box(
    {
      padding: [26, 32, 22, 32],
      align: "stretch",
      valign: "stretch",
      label: "p1-frame",
    },
    stack({ gap: 7, align: "stretch", label: "p1-root-stack" }, [
      // 报头
      stack({ gap: 4, align: "stretch", label: "p1-masthead" }, [
        hRule({ weight: 2.0, color: "navy" }),
        row({ justify: "space-between", valign: "center", gap: 10 }, [
          image("markDark", { height: 26, label: "masthead-logo" }),
          stack({ gap: 1, align: "end" }, [
            text("mastheadPub", COMPANY.author, { align: "end" }),
            text(
              "monoMeta",
              `${COMPANY.ticker}  ·  股票研究双页简报  ·  ${COMPANY.date}  ·  ${COMPANY.memoId}`,
              { align: "end" },
            ),
          ]),
        ]),
        hRule({ weight: 0.6, color: "ruleMid" }),
      ]),

      // 主标题 + 评级目标价信息框
      row({ gap: 14, valign: "stretch", label: "p1-hero-band" }, [
        flex(
          1.78,
          stack({ gap: 5.5, align: "stretch" }, [
            text("kicker", `股票更新报告  ·  ${COMPANY.sector}`),
            text("displayHeadline", `${COMPANY.name}：\n软件赋能型储能迈向内生现金流拐点`),
            text(
              "deckItalic",
              `高毛利 GridOS 遥测软件（毛利率 ${fmtPct(SEGMENTS[2].grossMarginFy26e)}，NDR ${COMPANY.gridOsNdrPct}%）推动 FY26E 经常性收入占比升至 ${fmtPct(recShareFy26Pct)}，同期营收突破十亿美元（${fmtDollarM(revFy26)}，同比 ${fmtSignedPct(revYoyFy26Pct)}）。维持「${COMPANY.rating}」评级，12个月目标价 ${fmtPrice(COMPANY.targetPrice12m)}。`,
            ),
            vSpacer(1),
            row({ gap: 12, valign: "center" }, [
              text("monoMeta", `发布日期：${COMPANY.date}`),
              text(
                "monoMeta",
                `场站规模：${COMPANY.deployedSites} 座（${fmtPct(COMPANY.availabilityPct)} 可用率）`,
              ),
              text(
                "monoMeta",
                `在手订单：$${COMPANY.backlogB.toFixed(1)}B（${COMPANY.backlogGwh.toFixed(1)} GWh）`,
              ),
            ]),
          ]),
        ),
        box(
          {
            width: 178,
            fill: "parchment",
            stroke: {
              top: { weight: 2.0, color: "navy" },
              right: { weight: 0.5, color: "ruleMid" },
              bottom: { weight: 0.75, color: "navy" },
              left: { weight: 0.5, color: "ruleMid" },
            },
            padding: [5.5, 9],
            label: "p1-rating-box",
          },
          stack({ gap: 2.2, align: "stretch" }, [
            row({ justify: "space-between", valign: "center" }, [
              box(
                { fill: "teal", padding: [2.5, 6], radius: 1.5 },
                text("ratingBadge", COMPANY.rating),
              ),
              text("monoMetaBold", COMPANY.ticker, { color: "navy", align: "end" }),
            ]),
            row({ justify: "space-between", valign: "end" }, [
              stack({ gap: 0.5 }, [
                text("monoMeta", "12个月目标价"),
                text("targetBig", fmtPrice(COMPANY.targetPrice12m)),
              ]),
              stack({ gap: 0.5, align: "end" }, [
                text("monoMeta", "隐含上行空间", { align: "end" }),
                text(
                  "monoMetaBold",
                  `+\u2060$${COMPANY.targetUpsideDollar.toFixed(2)}/股 (${fmtSignedPct(COMPANY.targetUpsidePct)})`,
                  { color: "teal", align: "end" },
                ),
              ]),
            ]),
            hRule({ weight: 0.4, color: "ruleMid" }),
            kvLine("当前股价", fmtPrice(COMPANY.spotPrice)),
            kvLine("总市值", fmtDollarM(COMPANY.marketCapM)),
            kvLine("净现金", fmtDollarM(COMPANY.netCashM)),
            kvLine("企业价值 (EV)", fmtDollarM(COMPANY.enterpriseValueM)),
            kvLine("EV / FY26E EBITDA", `${subjectPeer.evEbitdaFy26e.toFixed(1)}x`, "teal"),
            kvLine("摊薄股本", `${COMPANY.dilutedSharesM.toFixed(1)}M 股`),
          ]),
        ),
      ]),

      // 双线编辑分隔符
      stack({ gap: 1.8, align: "stretch" }, [
        hRule({ weight: 1.0, color: "navy" }),
        hRule({ weight: 0.35, color: "ruleMid" }),
      ]),

      // 双栏主体
      flex(
        1,
        row({ gap: 12, valign: "stretch", label: "p1-two-col" }, [
          // 左栏：叙事正文、引文框、核心支柱、实景图
          flex(
            1.02,
            stack({ gap: 5.5, align: "stretch", label: "p1-left-col" }, [
              stack({ gap: 2 }, [
                text("kickerNavy", "第一部分  ·  投资逻辑"),
                text("sectionHeading", "从硬件制造商迈向电网平台"),
              ]),
              text("prose", [
                `${COMPANY.legalName}（`,
                strong(COMPANY.ticker),
                `）正步入 FY26E 决定性的经营拐点。在经历 FY22–FY23 产能建设高峰期（自由现金流分别为 ${fmtDollarM(fcfFy22)} 与 ${fmtDollarM(fcfFy23)}）之后，公用事业签约订单同比增长 +${COMPANY.backlogYoyPct.toFixed(0)}% 至 `,
                strong(`$${COMPANY.backlogB.toFixed(1)}B（${COMPANY.backlogGwh.toFixed(1)} GWh）`),
                `，对 FY26E 预期营收（${fmtDollarM(revFy26)}）的覆盖倍数达 ${backlogCoverX.toFixed(1)}x。`,
                sup("1"),
              ]),
              text("prose", [
                "更关键的是，收入结构质量的改善速度远超表观规模扩张。",
                strong("GridOS 软件与遥测平台"),
                ` FY26E 年度经常性收入（ARR）达到 ${fmtDollarM(COMPANY.gridOsArrM)}，分部毛利率高达 ${fmtPct(SEGMENTS[2].grossMarginFy26e)}，带动综合毛利率由 FY25 的 ${fmtPct(gmFy25Pct)} 提升至 FY26E 的 ${fmtPct(gmFy26Pct)}，推动经调整 EBITDA 利润率扩张 +${ebitdaLiftBps} bps（${fmtPct(ebitdaMarginFy25Pct)} 升至 ${fmtPct(ebitdaMarginFy26Pct)}）。`,
              ]),
              // 引文框
              box(
                {
                  fill: "parchment",
                  stroke: {
                    top: { weight: 0.85, color: "oxblood" },
                    bottom: { weight: 0.85, color: "oxblood" },
                  },
                  padding: [6.5, 9],
                  label: "p1-pull-quote",
                },
                stack({ gap: 2.5 }, [
                  text(
                    "pullQuote",
                    `「尽管营收增速领先同业 +${(subjectPeer.revGrowthFy26e - PEER_MEDIAN.revGrowthFy26e).toFixed(1)}pp、经常性收入占比高出 +${(subjectPeer.recurringSharePct - PEER_MEDIAN.recurringSharePct).toFixed(1)}pp，MGS 当前 EV/EBITDA 仍较同业中位数折价 ${(PEER_MEDIAN.evEbitdaFy26e - subjectPeer.evEbitdaFy26e).toFixed(1)}x。」`,
                  ),
                  text("monoCaption", `—— ${COMPANY.author}，${COMPANY.date}`),
                ]),
              ),
              // 三大核心支柱
              stack({ gap: 3 }, [
                text("kickerNavy", "三大核心看多支柱"),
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
                      [strong(`${p.code} ${p.lead}`), p.body],
                      "sub" in p ? p.sub.map((s) => listItem(s)) : undefined,
                    ),
                  ),
                ),
              ]),
              spring(1),
              // 逆变器实景照片与图注
              stack({ gap: 3, align: "stretch", label: "p1-photo-figure" }, [
                box(
                  {
                    height: 126,
                    stroke: { weight: 0.6, color: "ruleMid" },
                    align: "stretch",
                    valign: "stretch",
                  },
                  image("inverterModule", { fit: "cover", label: "p1-inverter-img" }),
                ),
                text(
                  "monoCaption",
                  `图 1 — 模块化 SiC 构网型逆变器机柜。已部署 ${COMPANY.deployedSites} 座场站，平均可用率 ${fmtPct(COMPANY.availabilityPct)}；FY26E 分部毛利率 ${fmtPct(SEGMENTS[1].grossMarginFy26e)}。`,
                ),
              ]),
            ]),
          ),

          vRule({ weight: 0.5, color: "ruleMid" }),

          // 右栏：营收柱状图 + 紧凑损益表 + 指标卡片条
          flex(
            1.08,
            stack({ gap: 7, align: "stretch", label: "p1-right-col" }, [
              exhibit({
                title: stack({ gap: 1 }, [
                  text("kickerNavy", "图表 1  ·  营收规模与毛利率"),
                  text("exhibitTitle", "年度营业收入 ($M) 与综合毛利率 (%)"),
                ]),
                subtitle: text(
                  "exhibitSub",
                  `6 年 CAGR ${fmtPct(revCagr22to28Pct)} | FY26E 突破 $1B（${fmtSignedPct(revYoyFy26Pct)}）；右轴：毛利率 %。`,
                ),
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
                          axisLabel: "毛利率 %",
                          valueFmt: "{:.0%}",
                          domainMode: "zeroAnchored",
                        },
                        label: "毛利率",
                        color: "ochre",
                        lineStyle: "solid",
                        marker: "circle",
                      }),
                    ],
                  }),
                  { label: "p1-chart-rev" },
                ),
                source: text(
                  "monoCaption",
                  `来源：公司公告（FY22–FY25）；${COMPANY.author}预测（FY26E–FY28E）。`,
                ),
                gap: 4,
                headerGap: 1.5,
                height: 212,
                fill: "white",
                stroke: { weight: 0.5, color: "ruleLight" },
                padding: [6, 8],
                label: "p1-exhibit-rev",
              }),

              // 紧凑损益与现金流量表
              stack({ gap: 3, align: "stretch", label: "p1-pnl-wrap" }, [
                text("kickerNavy", "表 1  ·  损益及现金流摘要 ($M)"),
                row({ justify: "space-between", valign: "center" }, [
                  text("exhibitTitle", "简明财务预测表（FY24–FY28E）"),
                  text("monoCaption", "Non-GAAP 口径", { align: "end" }),
                ]),
                table({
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
                      tableCell("财务科目", { align: "start" }),
                      tableCell("实际", { colSpan: 2, align: "center" }),
                      tableCell("预测", { colSpan: 3, align: "center", fill: "forecastTint" }),
                    ]),
                    tableHeaderRow([
                      tableCell("$M，EPS 除外", { align: "start" }),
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
                  "monoCaption",
                  `括号内数值表示现金流出或费用。FY24–FY28E 营收 CAGR：${fmtPct(revCagr24to28Pct)}；FY28E 毛利率：${fmtPct(gmFy28Pct)}。`,
                ),
              ]),

              spring(1),

              // 底部高亮指标条
              grid({ cols: 3, gap: 6, align: "stretch", valign: "stretch" }, [
                box(
                  {
                    fill: "parchment",
                    stroke: { top: { weight: 1.2, color: "navy" } },
                    padding: [5, 7],
                  },
                  stack({ gap: 1 }, [
                    text("monoCaption", "FY26E 自由现金流"),
                    text("tileValue", fmtDollarM(fcfFy26), { color: "teal" }),
                    text("monoCaption", `同比 ${fmtSignedPct(fcfYoyFy26Pct)}`),
                  ]),
                ),
                box(
                  {
                    fill: "parchment",
                    stroke: { top: { weight: 1.2, color: "teal" } },
                    padding: [5, 7],
                  },
                  stack({ gap: 1 }, [
                    text("monoCaption", "GridOS ARR"),
                    text("tileValue", fmtDollarM(COMPANY.gridOsArrM)),
                    text("monoCaption", `${COMPANY.gridOsNdrPct}% 净留存率`),
                  ]),
                ),
                box(
                  {
                    fill: "parchment",
                    stroke: { top: { weight: 1.2, color: "oxblood" } },
                    padding: [5, 7],
                  },
                  stack({ gap: 1 }, [
                    text("monoCaption", "同业均值重估"),
                    text("tileValue", fmtPrice(peerMedianImpliedPrice, 0)),
                    text("monoCaption", `按 ${PEER_MEDIAN.evEbitdaFy26e.toFixed(1)}x EBITDA`),
                  ]),
                ),
              ]),
            ]),
          ),
        ]),
      ),

      runningFooter(
        "¹ 公用事业在手订单包含已签署的多年期 GridOS 软件及运维附带合同。接第 2 页（估值与同业）及第 3 页（盈利流向与结构）。",
      ),
    ]),
  ),
);

// ── 第 2 页：估值、同业对比、分部/区域明细与风险 ────────────────────────────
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
      "中位",
      strong("可比公司中位数（不含 MGS）"),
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
  tableRow([tableCell("硬件系统", { colSpan: 5 })], { kind: "section" }),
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
      strong("硬件业务小计"),
      `$${fmtInt(ANNUAL.hardwareSubtotal[idxFy24])}`,
      `$${fmtInt(ANNUAL.hardwareSubtotal[idxFy26])}`,
      `$${fmtInt(ANNUAL.hardwareSubtotal[idxFy28])}`,
      fmtPct(hwGmFy26Pct),
    ],
    { kind: "subtotal" },
  ),
  tableRow([tableCell("经常性软件与运维", { colSpan: 5 })], { kind: "section" }),
  ...recurringSegs.map((s) =>
    tableRow([
      tableCell(s.name, { indent: 5 }),
      fmtInt(s.fy24),
      tableCell(fmtInt(s.fy26e), {
        fill: s.name.startsWith("GridOS") ? gradHighlight : undefined,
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
      strong("经常性业务小计"),
      `$${fmtInt(ANNUAL.recurringSubtotal[idxFy24])}`,
      `$${fmtInt(ANNUAL.recurringSubtotal[idxFy26])}`,
      `$${fmtInt(ANNUAL.recurringSubtotal[idxFy28])}`,
      fmtPct(recGmFy26Pct),
    ],
    { kind: "subtotal" },
  ),
  tableRow(
    [
      tableCell(strong("营业总收入 ($M)"), { color: "navy" }),
      `$${fmtInt(revFy24)}`,
      tableCell(`$${fmtInt(revFy26)}`, { fill: gradHighlight, color: "navy" }),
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
      tableCell(strong("FY26E 合计"), { color: "navy" }),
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
    bookmark: "第 2 页 — 估值、可比公司与风险",
  },
  box(
    {
      padding: [26, 32, 22, 32],
      align: "stretch",
      valign: "stretch",
      label: "p2-frame",
    },
    stack({ gap: 6.5, align: "stretch", label: "p2-root-stack" }, [
      // 续页页眉
      stack({ gap: 4, align: "stretch", label: "p2-header" }, [
        row({ justify: "space-between", valign: "center" }, [
          text("mastheadPub", `${COMPANY.name}  (${COMPANY.ticker})`),
          text("monoMeta", `情景估值、可比公司与风险  ·  ${COMPANY.memoId}  ·  ${COMPANY.date}`, {
            align: "end",
          }),
        ]),
        hRule({ weight: 1.0, color: "navy" }),
      ]),

      // 顶部双栏图表带：多情景折线 + EBITDA 瀑布图
      box(
        { height: 236, align: "stretch", valign: "stretch", label: "p2-charts-band" },
        row({ gap: 12, valign: "stretch" }, [
          flex(
            1.35,
            exhibit({
              title: stack({ gap: 1 }, [
                text("kickerNavy", "图表 2  ·  五情景估值路径（美元/股）"),
                text("exhibitTitle", "多情景隐含股价演变轨迹（FY24–FY28E）"),
              ]),
              subtitle: text(
                "exhibitSub",
                `五大情景对比现价 ${fmtPrice(SCENARIOS.spotPrice)}；市场一致预期止于 FY27E（${fmtPrice(streetFy27, 0)}）。`,
              ),
              body: chart(
                multiScenarioLines({
                  categories: SCENARIOS.categories,
                  forecastStart: SCENARIOS.forecastStart,
                  axisLabel: "$/股",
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
                      label: `现价 ${fmtPrice(SCENARIOS.spotPrice)}`,
                      color: "ochre",
                    }),
                    callout({
                      categoryIndex: idxFy28,
                      value: bullFy28,
                      text: `乐观: ${fmtPrice(bullFy28, 0)}`,
                      color: "teal",
                    }),
                  ],
                }),
                { label: "p2-chart-scenarios" },
              ),
              source: text(
                "monoCaption",
                `FY28E 区间：悲观 ${fmtPrice(bearFy28, 0)} | 基准 ${fmtPrice(baseFy28, 0)} | 政策+ ${fmtPrice(policyFy28, 0)} | 乐观 ${fmtPrice(bullFy28, 0)}。`,
              ),
              gap: 4,
              headerGap: 1.5,
              fill: "white",
              stroke: { weight: 0.5, color: "ruleLight" },
              padding: [6, 8],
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
                    text("kickerNavy", "图表 3  ·  盈利桥梁 ($M)"),
                    text("exhibitTitle", "FY25 → FY26E 经调整 EBITDA 拆解"),
                  ]),
                  subtitle: text(
                    "exhibitSub",
                    `同比 +$${fmtInt(ebitdaFy26 - ebitdaFy25)}M（利润率扩张 +${ebitdaLiftBps} bps）。`,
                  ),
                  body: chart(
                    varianceBridge({
                      valueFmt: "${:,.0f}",
                      showValues: true,
                      steps: [
                        bridgeTotal("FY25", ebitdaFy25),
                        bridgeDelta("营收", revDeltaFy26M),
                        bridgeDelta("成本", cogsDeltaFy26M),
                        bridgeDelta("研发", rdDeltaFy26M),
                        bridgeDelta("销管", sgaDeltaFy26M),
                        bridgeTotal("FY26E", ebitdaFy26),
                      ],
                    }),
                    { label: "p2-chart-ebitda-bridge" },
                  ),
                  gap: 3.5,
                  headerGap: 1.5,
                  fill: "white",
                  stroke: { weight: 0.5, color: "ruleLight" },
                  padding: [6, 8],
                  label: "p2-exhibit-ebitda-bridge",
                }),
              ),
              text("proseCompact", [
                strong("收益偏度："),
                `基于现价 ${fmtPrice(SCENARIOS.spotPrice)}，FY28E 基准情景（${fmtPrice(baseFy28, 0)}）隐含 ${fmtSignedPct(((baseFy28 - SCENARIOS.spotPrice) / SCENARIOS.spotPrice) * 100, 0)} 空间，悲观情景（${fmtPrice(bearFy28, 0)}）仍具 ${fmtSignedPct(((bearFy28 - SCENARIOS.spotPrice) / SCENARIOS.spotPrice) * 100, 0)} 缓冲，且有 ${fmtDollarM(COMPANY.netCashM)} 净现金托底。`,
              ]),
            ]),
          ),
        ]),
      ),

      hRule({ weight: 0.5, color: "ruleMid" }),

      // 中部通栏可比公司表
      stack({ gap: 3.5, align: "stretch", label: "p2-peer-section" }, [
        row({ justify: "space-between", valign: "end" }, [
          stack({ gap: 1 }, [
            text("kickerNavy", "表 2  ·  可比公司估值分析"),
            text("sectionHeading", "电网储能与电力控制同业估值对比（FY26E）"),
          ]),
          text(
            "monoCaption",
            `标的公司 (${subjectPeer.ticker}) 高亮 · EV/EBITDA 折价：${(subjectPeer.evEbitdaFy26e - PEER_MEDIAN.evEbitdaFy26e).toFixed(1)}x`,
            { align: "end" },
          ),
        ]),
        table({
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
              tableCell("证券标的", { colSpan: 2, align: "start" }),
              tableCell("估值倍数", { colSpan: 3, align: "center" }),
              tableCell("经营质量", { colSpan: 3, align: "center" }),
            ]),
            tableHeaderRow([
              "代码",
              "公司名称",
              "总市值",
              "EV / 营收",
              "EV / EBITDA",
              "营收增速",
              "EBITDA 率",
              "经常性占比",
            ]),
          ],
          rows: peerEditorialRows,
        }),
      ]),

      hRule({ weight: 0.5, color: "ruleMid" }),

      // 底部双栏明细：左为分部+区域表，右为风险+催化剂
      flex(
        1,
        row({ gap: 12, valign: "stretch", label: "p2-bottom-cols" }, [
          flex(
            1.1,
            stack({ gap: 5.5, align: "stretch" }, [
              stack({ gap: 2.5, align: "stretch" }, [
                text("kickerNavy", "表 3  ·  业务分部结构 ($M)"),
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
                      "业务分部",
                      "FY24",
                      tableCell("FY26E", { fill: "forecastTint" }),
                      "FY28E",
                      "26毛利率",
                    ]),
                  ],
                  rows: segRowsCompact,
                }),
              ]),
              stack({ gap: 2.5, align: "stretch" }, [
                text("kickerNavy", "表 4  ·  FY26E 区域收入结构"),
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
                  headers: [tableHeaderRow(["区域市场（电网）", "营收 $M", "占比", "GWh", "同比"])],
                  rows: regionalRowsCompact,
                }),
              ]),
            ]),
          ),
          vRule({ weight: 0.5, color: "ruleMid" }),
          flex(
            0.94,
            stack({ gap: 4.0, align: "stretch" }, [
              stack({ gap: 1.5 }, [
                text("kicker", "第二部分  ·  核心风险与催化剂"),
                text("sectionHeading", "下行风险与关键跟踪节点"),
              ]),
              list(
                {
                  textStyle: "proseCompact",
                  marker: dashMarker(4.5, 0.85),
                  markerColor: "oxblood",
                  indent: 9,
                  subIndent: 10,
                  itemGap: 2.5,
                  label: "p2-risks-list",
                },
                KEY_RISKS.map((r) => listItem([strong(r.lead), r.body])),
              ),
              hRule({ weight: 0.4, color: "ruleMid", style: "dashed" }),
              text("kickerNavy", "近期催化事件时间轴"),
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
                    strong("FY26E Q4 营收里程碑："),
                    `全年营收突破 $1,000M（预期 ${fmtDollarM(revFy26)}），经常性收入占比达 ${fmtPct(recShareFy26Pct)}。`,
                  ]),
                  listItem([
                    strong("2027年 Q2 电芯供应商认证："),
                    "引入第三家本土 LFP 电芯供应商，分散前两大供应商 64% 的采购集中度。",
                  ]),
                  listItem([
                    strong("FY27E 现金流扩张："),
                    `依托经营杠杆释放，FCF 由 ${fmtDollarM(fcfFy26)} 进一步抬升至 ${fmtDollarM(ANNUAL.fcf[idxFy27])}。`,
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
                text("monoCaption", [
                  strong("重估逻辑："),
                  `FY28E EBITDA 达 ${fmtDollarM(ebitdaFy28)}（利润率 ${fmtPct(ebitdaMarginFy28Pct)}），FCF 达 ${fmtDollarM(fcfFy28)}（转化率 ${fmtPct((fcfFy28 / ebitdaFy28) * 100)}），支撑持续复利增长。`,
                ]),
              ),
            ]),
          ),
        ]),
      ),

      runningFooter(
        `${COMPANY.author}  ·  ${COMPANY.memoId}  ·  接第 3 页（FY26E 盈利流向、收入结构演变与重要信息披露）。`,
      ),
    ]),
  ),
);

// ── 第 3 页：FY26E 损益至现金流向、多年期收入结构演变与披露 ───────────────────
const page3 = page(
  {
    id: "p3",
    size: pageSize("Letter"),
    fill: "paper",
    bookmark: "第 3 页 — 盈利流向与收入结构",
  },
  box(
    {
      padding: [26, 32, 22, 32],
      align: "stretch",
      valign: "stretch",
      label: "p3-frame",
    },
    stack({ gap: 7, align: "stretch", label: "p3-root-stack" }, [
      // 续页页眉
      stack({ gap: 4, align: "stretch", label: "p3-header" }, [
        row({ justify: "space-between", valign: "center" }, [
          text("mastheadPub", `${COMPANY.name}  (${COMPANY.ticker})`),
          text("monoMeta", `盈利流向与收入结构演变  ·  ${COMPANY.memoId}  ·  ${COMPANY.date}`, {
            align: "end",
          }),
        ]),
        hRule({ weight: 1.0, color: "navy" }),
      ]),

      // 顶部通栏 5 阶段 FY26E 合并损益至现金流向
      exhibit({
        title: stack({ gap: 1 }, [
          text("kickerNavy", "图表 4  ·  FY26E 合并损益至自由现金流转化流向 ($M)"),
          text("exhibitTitle", "端到端营收、成本结构、经调整 EBITDA 与自由现金流路径"),
        ]),
        subtitle: text(
          "exhibitSub",
          `合并 FY26E 营收（${fmtDollarM(revFy26)}）经由 ${fmtPct(gmFy26Pct)} 毛利率与 ${fmtPct(ebitdaMarginFy26Pct)} EBITDA 率转化为 ${fmtDollarM(fcfFy26)} 自由现金流（${fmtPct(fcfMarginFy26Pct)}）。`,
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
                  sankeyNode("lfp", "储能系统 (LFP)", { color: "navy" }),
                  sankeyNode("sic", "电力电子 (SiC)", { color: "slateBlue" }),
                  sankeyNode("gridos", "GridOS 软件", { color: "teal" }),
                  sankeyNode("om", "运维服务", { color: "skyBlue" }),
                ],
                { label: "业务分部" },
              ),
              sankeyStage([sankeyNode("rev", "营业总收入", { color: "navy" })], {
                label: "合并营收",
              }),
              sankeyStage(
                [
                  sankeyNode("gp", "毛利润", { color: "teal" }),
                  sankeyNode("cogs", "营业成本", { color: "oxblood" }),
                ],
                { label: "毛利拆分" },
              ),
              sankeyStage(
                [
                  sankeyNode("ebitda", "经调整 EBITDA", { color: "teal" }),
                  sankeyNode("rd", "研发费用", { color: "ochre" }),
                  sankeyNode("sga", "销管费用", { color: "oxblood" }),
                ],
                { label: "经营盈利" },
              ),
              sankeyStage(
                [
                  sankeyNode("fcf", "自由现金流", { color: "teal" }),
                  sankeyNode("capex", "资本开支", { color: "ochre" }),
                  sankeyNode("taxwc", "税费/营运资金", { color: "ruleMid" }),
                ],
                { label: "现金转化" },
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
          { label: "p3-chart-pnl-sankey" },
        ),
        source: text(
          "monoCaption",
          "与表 1、表 3 严格勾稽；括号内百分比为占 FY26E 合并总营收（$1,130M）比重。",
        ),
        gap: 4.5,
        headerGap: 1.5,
        height: 270,
        fill: "white",
        stroke: { weight: 0.5, color: "ruleLight" },
        padding: [7, 9],
        label: "p3-exhibit-pnl-sankey",
      }),

      hRule({ weight: 0.5, color: "ruleMid" }),

      // 中部双栏 stackedArea：分部营收规模 + 100% 结构占比
      box(
        { height: 224, align: "stretch", valign: "stretch", label: "p3-area-band" },
        row({ gap: 12, valign: "stretch" }, [
          flex(
            1.06,
            exhibit({
              title: stack({ gap: 1 }, [
                text("kickerNavy", "图表 5  ·  分部营收规模扩张 ($M)"),
                text("exhibitTitle", "分业务线年度营收（FY24–FY28E）"),
              ]),
              subtitle: text(
                "exhibitSub",
                `规模扩张至 ${(revFy28 / revFy24).toFixed(1)}x（+${fmtPct(revCagr24to28Pct)} CAGR）；经常性置于底部基线。`,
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
                      "运维",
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
                      "电力电子",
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
                      "储能",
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
                "monoCaption",
                `右侧标注为 FY28E 各业务线收入，合计达 ${fmtDollarM(revFy28)}。`,
              ),
              gap: 3.5,
              headerGap: 1.5,
              fill: "white",
              stroke: { weight: 0.5, color: "ruleLight" },
              padding: [6, 8],
              label: "p3-exhibit-area-scale",
            }),
          ),
          vRule({ weight: 0.5, color: "ruleMid" }),
          flex(
            1,
            exhibit({
              title: stack({ gap: 1 }, [
                text("kickerNavy", "图表 6  ·  100% 结构占比演变"),
                text("exhibitTitle", "标准化分部收入构成（FY24–FY28E）"),
              ]),
              subtitle: text(
                "exhibitSub",
                `经常性收入占比由 ${fmtPct((ANNUAL.recurringSubtotal[idxFy24] / revFy24) * 100)} 升至 FY28E 的 ${fmtPct(recShareFy28Pct)}。`,
              ),
              body: chart(
                stackedArea({
                  categories: fy24to28Categories,
                  forecastStart: 2,
                  axisLabel: "占比 %",
                  valueFmt: "{:.0%}",
                  endLabels: "nameAndValue",
                  series: [
                    areaSeries("GridOS", gridOsRatioFy24to28, { color: "teal" }),
                    areaSeries("运维", omRatioFy24to28, { color: "skyBlue" }),
                    areaSeries("电力电子", sicRatioFy24to28, { color: "slateBlue" }),
                    areaSeries("储能", lfpRatioFy24to28, { color: "navy" }),
                  ],
                  marks: [
                    referenceLine(0.2, {
                      label: "20% 经常性",
                      labelPlacement: "legend",
                      color: "teal",
                      lineStyle: "dashed",
                    }),
                  ],
                }),
                { label: "p3-chart-area-mix" },
              ),
              source: text(
                "monoCaption",
                `GridOS 与运维合计于 FY26E 跨越 20% 关键门槛（${fmtPct(recShareFy26Pct)}）。`,
              ),
              gap: 3.5,
              headerGap: 1.5,
              fill: "white",
              stroke: { weight: 0.5, color: "ruleLight" },
              padding: [6, 8],
              label: "p3-exhibit-area-mix",
            }),
          ),
        ]),
      ),

      hRule({ weight: 0.5, color: "ruleMid" }),

      // 下部核心指标卡与双栏点评
      flex(
        1,
        stack({ gap: 7, align: "stretch", label: "p3-synthesis-stack" }, [
          grid({ cols: 4, gap: 7, align: "stretch", valign: "stretch" }, [
            box(
              {
                fill: "parchment",
                stroke: { top: { weight: 1.4, color: "navy" } },
                padding: [5, 7],
              },
              stack({ gap: 1 }, [
                text("monoCaption", "FY26E 毛利率"),
                text("tileValue", fmtPct(gmFy26Pct)),
                text("monoCaption", `毛利 ${fmtDollarM(totalGpFy26M)} / ${fmtDollarM(revFy26)}`),
              ]),
            ),
            box(
              {
                fill: "parchment",
                stroke: { top: { weight: 1.4, color: "teal" } },
                padding: [5, 7],
              },
              stack({ gap: 1 }, [
                text("monoCaption", "EBITDA 利润率"),
                text("tileValue", fmtPct(ebitdaMarginFy26Pct), { color: "teal" }),
                text("monoCaption", `${fmtDollarM(ebitdaFy26)}（+${ebitdaLiftBps} bps）`),
              ]),
            ),
            box(
              {
                fill: "parchment",
                stroke: { top: { weight: 1.4, color: "slateBlue" } },
                padding: [5, 7],
              },
              stack({ gap: 1 }, [
                text("monoCaption", "EBITDA → FCF 转化"),
                text("tileValue", fmtPct((fcfFy26 / ebitdaFy26) * 100)),
                text(
                  "monoCaption",
                  `扣 ${fmtDollarM(capexFy26M)} 资本开支后 ${fmtDollarM(fcfFy26)}`,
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
                text("monoCaption", "经常性毛利占比"),
                text("tileValue", fmtPct(recGpShareFy26Pct), { color: "teal" }),
                text("monoCaption", `对应 ${fmtPct(recShareFy26Pct)} 营收权重`),
              ]),
            ),
          ]),
          row({ gap: 0, valign: "stretch" }, [
            flex(
              1,
              box(
                { padding: { top: 0, right: 12, bottom: 0, left: 0 }, align: "stretch" },
                stack({ gap: 2.5 }, [
                  text("kickerNavy", "第三部分  ·  盈利转化路径拆解"),
                  text("proseCompact", [
                    strong("规模化阶段的现金流转化："),
                    "FY26E 每 $100 营业收入中，$61.80 用于直接营业成本，$38.20 留存为毛利润；研发费用（$112M，9.9%）与销管费用（$100M，8.8%）合计控于 19% 以内，实现 $220M 经调整 EBITDA，扣除 $69M 资本开支与 $25M 税费及营运资金后留存 $126M 自由现金流。",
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
                  text("kickerNavy", "多年期收入结构升级"),
                  text("proseCompact", [
                    strong("软件复利抬升盈利中枢："),
                    `尽管 LFP 储能仍为体量基础（FY28E 达 ${fmtDollarM(SEGMENTS[0].fy28e)}），GridOS 软件收入由 FY24 的 ${fmtDollarM(SEGMENTS[2].fy24)} 扩张超 5x 至 FY28E 的 ${fmtDollarM(SEGMENTS[2].fy28e)}。经常性业务合计占比升至 ${fmtPct(recShareFy28Pct)}，驱动综合毛利率达 ${fmtPct(gmFy28Pct)}、FCF 达 ${fmtDollarM(fcfFy28)}。`,
                  ]),
                ]),
              ),
            ),
          ]),
          spring(1),
        ]),
      ),

      // 重要披露与分析师联系方式（位于第 3 页底部）
      box(
        {
          fill: "parchment",
          stroke: { weight: 0.45, color: "ruleMid" },
          padding: [6, 9],
          label: "p3-disclosure-box",
        },
        stack({ gap: 3, align: "stretch" }, [
          row({ justify: "space-between", valign: "center" }, [
            text("monoMetaBold", "重要信息披露与分析师联络", { color: "navy" }),
            text(
              "monoCaption",
              [
                link(COMPANY.contactUrl, "研究门户"),
                "  ·  ",
                link(`mailto:${COMPANY.contactEmail}`, COMPANY.contactEmail),
                "  ·  ",
                link("#p1", "返回第 1 页 ↑"),
                "  ·  ",
                link("#p2", "第 2 页 ↑"),
              ],
              { align: "end" },
            ),
          ]),
          text("monoCaption", DISCLAIMER_TEXT),
        ]),
      ),

      runningFooter(
        `${COMPANY.author}  ·  ${COMPANY.memoId}  ·  除另有说明外，全部金额单位均为百万美元。`,
      ),
    ]),
  ),
);

const spec = document({
  metadata: {
    title: `${COMPANY.name} (${COMPANY.ticker}) — 股票研究简报`,
    author: COMPANY.author,
    subject: `${COMPANY.sector} — ${COMPANY.memoId}`,
    keywords: ["子午电网系统", "MGS", "电网储能", "研究简报"],
  },
  defaultPageSize: pageSize("Letter"),
  themes: {
    editorial: editorialTheme,
  },
  defaultTheme: "editorial",
  pages: [page1, page2, page3],
});

const doc: BuiltDocument = builtDocument({
  spec,
  assets: {
    markDark: assetFile("assets/meridian-mark-dark.svg"),
    inverterModule: assetFile("assets/inverter-module.jpg"),
  },
});

export default doc;
