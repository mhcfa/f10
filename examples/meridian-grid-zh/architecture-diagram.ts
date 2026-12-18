import {
  box,
  bus,
  busBranch,
  connectorLabel,
  corridorRoute,
  diagram,
  edge,
  elbowRoute,
  extendTheme,
  flex,
  fr,
  grid,
  hRule,
  hSpacer,
  offsetBend,
  port,
  ratioBend,
  row,
  spring,
  stack,
  text,
  vSpacer,
} from "f10-engine";
import type { BoxStrokeSpec, FlexChildInput, NodeSpec, StrokeStyle, ThemeSpec } from "f10-engine";
import {
  ANNUAL,
  COMPANY,
  FY26E_TAX_AND_WC_M,
  REGIONAL_MIX_FY26E,
  SCHEDULE_LINES,
  SEGMENTS,
} from "./data.ts";

// ── 单一数据源派生口径（源自 data.ts） ────────────────────────────────────────
const idxFy25 = 3;
const idxFy26 = 4;
const idxFy28 = 6;

const revFy25 = ANNUAL.revenue[idxFy25];
const revFy26 = ANNUAL.revenue[idxFy26];
const revYoyPct = ((revFy26 - revFy25) / revFy25) * 100;
const hwFy26 = ANNUAL.hardwareSubtotal[idxFy26];
const recFy26 = ANNUAL.recurringSubtotal[idxFy26];
const recFy28 = ANNUAL.recurringSubtotal[idxFy28];
const hwSharePct = (hwFy26 / revFy26) * 100;
const recSharePct = (recFy26 / revFy26) * 100;
const recShare28Pct = (recFy28 / ANNUAL.revenue[idxFy28]) * 100;

const gpFy26 = ANNUAL.grossProfit[idxFy26];
const gmFy26Pct = (gpFy26 / revFy26) * 100;
const ebitdaFy25 = ANNUAL.ebitda[idxFy25];
const ebitdaFy26 = ANNUAL.ebitda[idxFy26];
const ebitdaMgnFy25Pct = (ebitdaFy25 / revFy25) * 100;
const ebitdaMgnFy26Pct = (ebitdaFy26 / revFy26) * 100;
const ebitdaLiftBps = Math.round((ebitdaMgnFy26Pct - ebitdaMgnFy25Pct) * 100);
const fcfFy26 = ANNUAL.fcf[idxFy26];
const fcfMgnPct = (fcfFy26 / revFy26) * 100;
const fcfConvPct = (fcfFy26 / ebitdaFy26) * 100;
const capexFy26 = Math.abs(SCHEDULE_LINES[8].fy26e);
const opexFy26 = Math.abs(SCHEDULE_LINES[4].fy26e) + Math.abs(SCHEDULE_LINES[5].fy26e);
const taxWcFy26 = Math.abs(FY26E_TAX_AND_WC_M);

const segLfp = SEGMENTS[0];
const segSic = SEGMENTS[1];
const segGridOs = SEGMENTS[2];
const segOm = SEGMENTS[3];
const hwGmPct =
  (segLfp.fy26e * segLfp.grossMarginFy26e + segSic.fy26e * segSic.grossMarginFy26e) / hwFy26;
const gridOsGpM = Math.round((segGridOs.fy26e * segGridOs.grossMarginFy26e) / 100);
const gridOsRevSharePct = (segGridOs.fy26e / revFy26) * 100;
const gridOsGpSharePct = (gridOsGpM / gpFy26) * 100;
const recGpM = Math.round(
  (segGridOs.fy26e * segGridOs.grossMarginFy26e + segOm.fy26e * segOm.grossMarginFy26e) / 100,
);
const recGpSharePct = (recGpM / gpFy26) * 100;
const backlogCoverX = (COMPANY.backlogB * 1000) / revFy26;

const regNa = REGIONAL_MIX_FY26E[0];
const regEu = REGIONAL_MIX_FY26E[1];
const regApac = REGIONAL_MIX_FY26E[2];

const fmtM = (n: number): string => `$${Math.round(n).toLocaleString("en-US")}M`;
const fmtPct = (n: number, d = 1): string => `${n.toFixed(d)}%`;

// ── 共享原生描边辅助函数 ──────────────────────────────────────────────────────
function cardStroke(
  topColor: string,
  sideColor = topColor,
  sideWeight = 1.0,
  topWeight = 3.2,
): BoxStrokeSpec {
  return {
    top: { weight: topWeight, color: topColor },
    right: { weight: sideWeight, color: sideColor },
    bottom: { weight: sideWeight, color: sideColor },
    left: { weight: sideWeight, color: sideColor },
  };
}

function leftBarStroke(barColor: string, borderColor: string): BoxStrokeSpec {
  return {
    top: { weight: 0.75, color: borderColor },
    right: { weight: 0.75, color: borderColor },
    bottom: { weight: 0.75, color: borderColor },
    left: { weight: 3.2, color: barColor },
  };
}

/** 扩展 16:9 演示文稿主题，注入架构图浅底色块令牌与等宽数字无衬线样式。 */
export function withDeckDiagramTheme(base: ThemeSpec): ThemeSpec {
  return extendTheme(base, {
    colors: {
      diagSurface: "#F5F7FA",
      diagBlue: "#EEF4FA",
      diagTeal: "#ECF6F5",
      diagRed: "#FDF2F1",
      diagAmber: "#FDF6EE",
      diagRuleMid: "#C5CBD3",
      diagRuleLight: "#E2E6EC",
    },
    textStyles: {
      diagLegend: {
        fontRole: "sans",
        size: 8.6,
        weight: 600,
        leading: 11.0,
        color: "primary",
        tnum: true,
      },
      diagCardTitle: {
        fontRole: "sans",
        size: 9.6,
        weight: 700,
        leading: 12.2,
        color: "primary",
        tnum: true,
      },
      diagCoreTitle: {
        fontRole: "sans",
        size: 10.2,
        weight: 700,
        leading: 13.0,
        color: "primary",
        tnum: true,
      },
      diagLead: {
        fontRole: "sans",
        size: 8.4,
        weight: 600,
        leading: 11.2,
        color: "ink",
        tnum: true,
      },
      diagBody: {
        fontRole: "sans",
        size: 8.1,
        weight: 400,
        leading: 10.8,
        color: "body",
        tnum: true,
      },
      diagSubTitle: {
        fontRole: "sans",
        size: 8.5,
        weight: 700,
        leading: 11.0,
        color: "ink",
        tnum: true,
      },
      diagSubBody: {
        fontRole: "sans",
        size: 7.8,
        weight: 400,
        leading: 10.4,
        color: "body",
        tnum: true,
      },
      diagNote: {
        fontRole: "sans",
        size: 7.9,
        weight: 600,
        leading: 10.5,
        color: "muted",
        tnum: true,
      },
      diagMuted: {
        fontRole: "sans",
        size: 7.6,
        weight: 400,
        leading: 10.2,
        color: "muted",
        tnum: true,
      },
      diagPill: {
        fontRole: "sans",
        size: 7.6,
        weight: 600,
        leading: 9.6,
        color: "primary",
        tnum: true,
      },
      diagEdge: {
        fontRole: "sans",
        size: 7.3,
        weight: 700,
        leading: 9.0,
        color: "primary",
        tnum: true,
      },
      diagEdgeSub: {
        fontRole: "sans",
        size: 7.0,
        weight: 400,
        leading: 8.6,
        color: "muted",
        tnum: true,
      },
      diagStageKicker: {
        fontRole: "sans",
        size: 7.3,
        weight: 700,
        leading: 9.2,
        letterSpacing: 0,
        color: "primary",
        tnum: true,
      },
      diagStageMetric: {
        fontRole: "sans",
        size: 9.8,
        weight: 700,
        leading: 12.6,
        color: "ink",
        tnum: true,
      },
      diagStageDetail: {
        fontRole: "sans",
        size: 7.6,
        weight: 400,
        leading: 10.0,
        color: "muted",
        tnum: true,
      },
    },
  });
}

/** 扩展 US Letter 研究简报主题，注入架构图浅底色块令牌与等宽数字无衬线样式。 */
export function withTearsheetDiagramTheme(base: ThemeSpec): ThemeSpec {
  return extendTheme(base, {
    colors: {
      diagSurface: "#F4F0E8",
      diagBlue: "#EDF3F8",
      diagTeal: "#ECF5F4",
      diagRed: "#FAF1F0",
      diagAmber: "#FAF4E8",
      diagRuleMid: "#B8B0A2",
      diagRuleLight: "#DED8CC",
    },
    textStyles: {
      diagLegend: {
        fontRole: "sans",
        size: 6.9,
        weight: 700,
        leading: 9.0,
        color: "navy",
        tnum: true,
      },
      diagCardTitle: {
        fontRole: "sans",
        size: 7.5,
        weight: 700,
        leading: 9.6,
        color: "navy",
        tnum: true,
      },
      diagCoreTitle: {
        fontRole: "sans",
        size: 8.1,
        weight: 700,
        leading: 10.4,
        color: "navy",
        tnum: true,
      },
      diagSideTitle: {
        fontRole: "sans",
        size: 7.1,
        weight: 700,
        leading: 9.2,
        color: "teal",
        tnum: true,
      },
      diagLead: {
        fontRole: "sans",
        size: 6.7,
        weight: 600,
        leading: 8.9,
        color: "ink",
        tnum: true,
      },
      diagBody: {
        fontRole: "sans",
        size: 6.5,
        weight: 400,
        leading: 8.6,
        color: "body",
        tnum: true,
      },
      diagMuted: {
        fontRole: "sans",
        size: 6.2,
        weight: 400,
        leading: 8.2,
        color: "muted",
        tnum: true,
      },
      diagPill: {
        fontRole: "sans",
        size: 6.0,
        weight: 600,
        leading: 7.8,
        color: "navy",
        tnum: true,
      },
      diagEdge: {
        fontRole: "sans",
        size: 6.1,
        weight: 700,
        leading: 7.8,
        color: "oxblood",
        tnum: true,
      },
      diagSection: {
        fontRole: "sans",
        size: 7.0,
        weight: 700,
        leading: 9.0,
        color: "navy",
        tnum: true,
      },
      diagStageBadge: {
        fontRole: "sans",
        size: 6.1,
        weight: 700,
        leading: 8.0,
        color: "navy",
        tnum: true,
      },
      diagStageTitle: {
        fontRole: "sans",
        size: 7.1,
        weight: 700,
        leading: 9.2,
        color: "ink",
        tnum: true,
      },
      diagStageLine: {
        fontRole: "sans",
        size: 6.6,
        weight: 600,
        leading: 8.6,
        color: "body",
        tnum: true,
      },
      diagStageFooter: {
        fontRole: "sans",
        size: 5.9,
        weight: 400,
        leading: 7.7,
        color: "muted",
        tnum: true,
      },
    },
  });
}

function landscapeLegendItem(label: string, color: string, style: StrokeStyle): NodeSpec {
  return row({ gap: 6, valign: "center" }, [
    box(
      { width: 24, valign: "center" },
      hRule({ weight: 1.7, color, style, endArrow: "triangle" }),
    ),
    text("diagLegend", label, { color }),
  ]);
}

function landscapePill(
  label: string,
  fill: string,
  strokeColor: string,
  textColor: string,
): NodeSpec {
  return box(
    { fill, stroke: { weight: 0.85, color: strokeColor }, padding: [2, 7.5] },
    text("diagPill", label, { color: textColor }),
  );
}

/** 构建 16:9 横版原生可组合平台架构与现金流转化图（演示文稿第 19 页）。 */
export function buildMeridianLandscapeDiagram(): NodeSpec {
  const legendBar = box(
    {
      fill: "diagSurface",
      stroke: { weight: 0.8, color: "diagRuleLight" },
      padding: [4.5, 12],
      align: "stretch",
    },
    row({ justify: "space-between", valign: "center", gap: 8 }, [
      landscapeLegendItem("1. 电力与并网控制链路", "primary", "solid"),
      landscapeLegendItem("2. GridOS 软件与遥测回路", "positive", "dashed"),
      landscapeLegendItem("3. 经常性搭载与现金转化链", "secondary", "solid"),
      landscapeLegendItem("4. 供应、并网与政策约束", "negative", "dotted"),
    ]),
  );

  // 第一列：上游供应、产线制造与政策
  const col1 = stack({ gap: 8, align: "stretch" }, [
    flex(
      1,
      box(
        {
          anchor: "supply",
          fill: "diagRed",
          stroke: cardStroke("negative", "negative", 1.1, 3.4),
          padding: [6, 9],
          align: "stretch",
          valign: "center",
        },
        stack({ gap: 2.8, align: "stretch" }, [
          text("diagCardTitle", "LFP 电芯与 SiC 供应链", { color: "negative" }),
          text("diagLead", "前两大供应商占 FY26E 64%"),
          text("diagBody", "价格传导条款锁定单 kWh 毛利"),
          text("diagBody", "第三家本土认证目标 2027Q2"),
          text("diagNote", "约束：电芯采购集中度风险", { color: "negative" }),
        ]),
      ),
    ),
    flex(
      1,
      box(
        {
          anchor: "mfg",
          fill: "diagSurface",
          stroke: cardStroke("primary", "primary", 1.1, 3.4),
          padding: [6, 9],
          align: "stretch",
          valign: "center",
        },
        stack({ gap: 2.8, align: "stretch" }, [
          text("diagCardTitle", "产线制造与政策基准", { color: "primary" }),
          text("diagLead", "休斯敦 / 鹿特丹 Q3 利用率 84%"),
          text("diagBody", "资本开支高峰已过 (-$84M/-$42M)"),
          text("diagBody", "本土化税收抵免假设延至 FY29"),
          text("diagNote", "提前退坡影响：约 -$18/股", { color: "negative" }),
        ]),
      ),
    ),
  ]);

  // 第二列：垂直整合硬件与边缘控制中枢
  const col2 = box(
    {
      anchor: "core",
      fill: "canvas",
      stroke: cardStroke("primary", "primary", 1.6, 3.6),
      padding: [7, 10],
      align: "stretch",
      valign: "stretch",
    },
    stack({ gap: 5, align: "stretch" }, [
      stack({ gap: 2, align: "stretch" }, [
        text("diagCoreTitle", "垂直整合硬件与边缘控制中枢"),
        text(
          "diagNote",
          `硬件小计：${fmtM(hwFy26)}（占 ${fmtPct(hwSharePct)} · 毛利率 ${fmtPct(hwGmPct)}）`,
        ),
      ]),
      hRule({ weight: 0.75, color: "diagRuleLight" }),
      flex(
        1,
        box(
          {
            fill: "diagBlue",
            stroke: leftBarStroke("primary", "diagRuleLight"),
            padding: [4.5, 8],
            align: "stretch",
            valign: "center",
          },
          stack({ gap: 2, align: "stretch" }, [
            text("diagSubTitle", `储能系统 (LFP) · ${fmtM(segLfp.fy26e)}`),
            text("diagSubBody", `${fmtPct(segLfp.grossMarginFy26e)} 毛利 · 5.0 MWh 液冷电池舱`),
          ]),
        ),
      ),
      flex(
        1,
        box(
          {
            fill: "diagBlue",
            stroke: leftBarStroke("secondary", "diagRuleLight"),
            padding: [4.5, 8],
            align: "stretch",
            valign: "center",
          },
          stack({ gap: 2, align: "stretch" }, [
            text("diagSubTitle", `电力电子 (SiC) · ${fmtM(segSic.fy26e)}`),
            text("diagSubBody", `${fmtPct(segSic.grossMarginFy26e)} 毛利 · 峰值 98.7% · 4.2 MVA`),
          ]),
        ),
      ),
      flex(
        1,
        box(
          {
            fill: "diagTeal",
            stroke: leftBarStroke("positive", "positive"),
            padding: [4.5, 8],
            align: "stretch",
            valign: "center",
          },
          stack({ gap: 2, align: "stretch" }, [
            text("diagSubTitle", "边缘场站控制器 · < 8 ms 惯量", { color: "positive" }),
            text("diagSubBody", "自主下垂控制，满足 ERCOT / ENTSO-E"),
          ]),
        ),
      ),
    ]),
  );

  // 第三列：经常性软件与全生命周期运维平台
  const col3 = stack({ gap: 8, align: "stretch" }, [
    flex(
      1.1,
      box(
        {
          anchor: "gridos",
          fill: "diagTeal",
          stroke: cardStroke("positive", "positive", 1.3, 3.4),
          padding: [6, 9],
          align: "stretch",
          valign: "center",
        },
        stack({ gap: 3.0, align: "stretch" }, [
          text("diagCardTitle", "GridOS 软件与遥测中枢", { color: "positive" }),
          text(
            "diagLead",
            `${fmtM(COMPANY.gridOsArrM)} ARR · ${fmtPct(segGridOs.grossMarginFy26e)} 毛利率`,
          ),
          text("diagBody", `${COMPANY.gridOsNdrPct}% NDR · 新出货搭载率 92%`),
          text("diagBody", "5 分钟 LMP 竞价优化与场站管控"),
          text("diagNote", `经常性收入：${fmtM(recFy26)}（占 ${fmtPct(recSharePct)}）`, {
            color: "positive",
          }),
        ]),
      ),
    ),
    flex(
      0.9,
      box(
        {
          anchor: "om",
          fill: "diagSurface",
          stroke: cardStroke("secondary", "secondary", 1.1, 3.4),
          padding: [6, 9],
          align: "stretch",
          valign: "center",
        },
        stack({ gap: 2.8, align: "stretch" }, [
          text("diagCardTitle", "全生命周期运维与数字孪生", { color: "secondary" }),
          text("diagLead", `${fmtM(segOm.fy26e)} FY26E · ${fmtPct(segOm.grossMarginFy26e)} 毛利率`),
          text("diagBody", "平均剩余合同期 7.4 年 · 质保预测"),
          text("diagMuted", `经常性占比 FY28E 升至 ${fmtPct(recShare28Pct)}`),
        ]),
      ),
    ),
  ]);

  // 第四列：全球公用事业并网与场站网络
  const col4 = box(
    {
      anchor: "fleet",
      fill: "canvas",
      stroke: cardStroke("positive", "primary", 1.4, 3.6),
      padding: [7, 9],
      align: "stretch",
      valign: "stretch",
    },
    stack({ gap: 3.2, align: "stretch" }, [
      text("diagCardTitle", "全球并网互联与场站网络", { color: "primary" }),
      text(
        "diagLead",
        `${COMPANY.deployedSites} 座已投运场站 · ${fmtPct(COMPANY.availabilityPct)} 可用率`,
        { color: "positive" },
      ),
      text(
        "diagLead",
        `在手订单 $${COMPANY.backlogB.toFixed(1)}B (${COMPANY.backlogGwh.toFixed(1)} GWh, +${COMPANY.backlogYoyPct.toFixed(0)}%)`,
      ),
      hRule({ weight: 0.75, color: "diagRuleLight" }),
      stack({ gap: 1.0, align: "stretch" }, [
        text(
          "diagLead",
          `北美：${fmtM(regNa.revM)} (${fmtPct(regNa.sharePct, 0)}) · ${regNa.backlogGwh.toFixed(1)} GWh`,
        ),
        text("diagMuted", "ERCOT · CAISO · PJM"),
      ]),
      stack({ gap: 1.0, align: "stretch" }, [
        text(
          "diagLead",
          `欧英：${fmtM(regEu.revM)} (${fmtPct(regEu.sharePct, 0)}) · ${regEu.backlogGwh.toFixed(1)} GWh`,
        ),
        text("diagMuted", "ENTSO-E · National Grid"),
      ]),
      stack({ gap: 1.0, align: "stretch" }, [
        text(
          "diagLead",
          `亚太：${fmtM(regApac.revM)} (${fmtPct(regApac.sharePct, 0)}) · ${regApac.backlogGwh.toFixed(1)} GWh`,
        ),
        text("diagMuted", "NEM (澳洲) · JEPX (日本)"),
      ]),
      spring(1),
      box(
        {
          fill: "diagRed",
          stroke: { weight: 0.8, color: "negative", style: "dashed" },
          padding: [3.5, 6],
          align: "center",
        },
        text("diagNote", "并网排队约束：投运延后 2–3 季", { color: "negative", align: "center" }),
      ),
    ]),
  );

  // 底部五阶段价值创造与现金流转化阶梯
  interface LadderStage {
    readonly kicker: string;
    readonly metric: string;
    readonly detail: string;
    readonly fill: string;
    readonly accent: string;
    readonly border?: string;
    readonly strongBorder?: boolean;
  }

  const stages: readonly LadderStage[] = [
    {
      kicker: "01 · 在手签约订单",
      metric: `$${COMPANY.backlogB.toFixed(1)}B (${COMPANY.backlogGwh.toFixed(1)} GWh)`,
      detail: `覆盖 FY26E 营收 ${backlogCoverX.toFixed(1)}x`,
      fill: "diagBlue",
      accent: "primary",
    },
    {
      kicker: "02 · FY26E 营业收入",
      metric: `${fmtM(revFy26)} (+${fmtPct(revYoyPct)})`,
      detail: `硬件 ${fmtPct(hwSharePct)} · 经常性 ${fmtPct(recSharePct)}`,
      fill: "diagBlue",
      accent: "secondary",
    },
    {
      kicker: "03 · 合并毛利润",
      metric: `${fmtM(gpFy26)} (${fmtPct(gmFy26Pct)} 毛利)`,
      detail: `经常性贡献 ${fmtPct(recGpSharePct)} 毛利`,
      fill: "diagTeal",
      accent: "positive",
    },
    {
      kicker: "04 · 经调整 EBITDA",
      metric: `${fmtM(ebitdaFy26)} (${fmtPct(ebitdaMgnFy26Pct)})`,
      detail: `+${ebitdaLiftBps} bps · 费用 ${fmtM(opexFy26)}`,
      fill: "diagSurface",
      accent: "ink",
      border: "diagRuleMid",
    },
    {
      kicker: "05 · 内生自由现金流",
      metric: `${fmtM(fcfFy26)} (${fmtPct(fcfMgnPct)})`,
      detail: `${fmtPct(fcfConvPct)} 转化 · Capex ${fmtM(capexFy26)}`,
      fill: "diagTeal",
      accent: "positive",
      strongBorder: true,
    },
  ];

  const ladderChildren: FlexChildInput[] = [];
  for (let i = 0; i < stages.length; i += 1) {
    const s = stages[i];
    if (s === undefined) continue;
    ladderChildren.push(
      flex(
        1,
        box(
          {
            fill: s.fill,
            stroke: cardStroke(
              s.accent,
              s.border ?? s.accent,
              s.strongBorder === true ? 1.5 : 1.0,
              3.2,
            ),
            padding: [5.5, 8],
            align: "stretch",
          },
          stack({ gap: 2.2, align: "stretch" }, [
            text("diagStageKicker", s.kicker, { color: s.accent }),
            text("diagStageMetric", s.metric),
            text("diagStageDetail", s.detail),
          ]),
        ),
      ),
    );
    if (i < stages.length - 1) {
      ladderChildren.push(
        box(
          { width: 14, valign: "center" },
          hRule({ weight: 1.6, color: "secondary", endArrow: "triangle" }),
        ),
      );
    }
  }

  return diagram(
    {
      label: "grid-architecture-diagram",
      connectors: [
        edge({
          from: port("gridos", "top"),
          to: port("core", "top"),
          route: corridorRoute(12),
          stroke: { weight: 1.6, color: "positive", style: "dashed" },
          endArrow: "triangle",
          labels: connectorLabel(
            { segment: 1, at: 0.5 },
            landscapePill(
              "TLS 250 ms 同步 · 5 分钟 LMP 协同调度",
              "diagTeal",
              "positive",
              "positive",
            ),
          ),
        }),
        edge({
          from: port("supply", "right"),
          to: port("core", "left"),
          route: "straight",
          stroke: { weight: 1.6, color: "negative", style: "dotted" },
          endArrow: "triangle",
          labels: connectorLabel(
            { at: 0.45, offset: { y: -7.5 } },
            text("diagEdge", "电芯", { color: "negative" }),
          ),
        }),
        edge({
          from: port("mfg", "right"),
          to: port("core", "left"),
          route: "straight",
          stroke: { weight: 1.6, color: "primary" },
          endArrow: "triangle",
          labels: connectorLabel(
            { at: 0.45, offset: { y: -7.5 } },
            text("diagEdge", "出货", { color: "primary" }),
          ),
        }),
        edge({
          from: port("core", "right"),
          to: port("gridos", "left"),
          route: "straight",
          stroke: { weight: 1.6, color: "positive", style: "dashed" },
          endArrow: "triangle",
          labels: [
            connectorLabel(
              { at: 0.45, offset: { y: -7.5 } },
              text("diagEdge", "92%", { color: "positive" }),
            ),
            connectorLabel({ at: 0.45, offset: { y: 7.5 } }, text("diagEdgeSub", "搭载")),
          ],
        }),
        edge({
          from: port("core", "right"),
          to: port("om", "left"),
          route: "straight",
          stroke: { weight: 1.6, color: "secondary" },
          endArrow: "triangle",
          labels: connectorLabel(
            { at: 0.45, offset: { y: -7.5 } },
            text("diagEdge", "SoH", { color: "secondary" }),
          ),
        }),
        edge({
          from: port("om", "top"),
          to: port("gridos", "bottom"),
          route: "straight",
          stroke: { weight: 1.4, color: "positive", style: "dashed" },
        }),
        edge({
          from: port("gridos", "right"),
          to: port("fleet", "left"),
          route: "straight",
          stroke: { weight: 1.6, color: "positive", style: "dashed" },
          endArrow: "triangle",
          labels: connectorLabel(
            { at: 0.45, offset: { y: -7.5 } },
            text("diagEdge", "竞价", { color: "positive" }),
          ),
        }),
        edge({
          from: port("om", "right"),
          to: port("fleet", "left"),
          route: "straight",
          stroke: { weight: 1.6, color: "secondary" },
          endArrow: "triangle",
          labels: connectorLabel(
            { at: 0.45, offset: { y: -7.5 } },
            text("diagEdge", "运维", { color: "secondary" }),
          ),
        }),
        edge({
          from: port("core", "bottom"),
          to: port("fleet", "bottom"),
          route: corridorRoute(12),
          stroke: { weight: 1.8, color: "primary" },
          endArrow: "triangle",
          labels: connectorLabel(
            { segment: 1, at: 0.5 },
            landscapePill("345 kV 升压变电站与双向交直流输电母线", "canvas", "primary", "primary"),
          ),
        }),
      ],
    },
    stack({ gap: 0, align: "stretch" }, [
      legendBar,
      flex(
        1,
        box(
          { padding: [22, 0, 22, 0], align: "stretch", valign: "stretch" },
          grid(
            {
              columns: [fr(1.0), fr(1.22), fr(1.02), fr(1.06)],
              rows: [fr(1)],
              colGap: 34,
              align: "stretch",
              valign: "stretch",
            },
            [col1, col2, col3, col4],
          ),
        ),
      ),
      row({ gap: 2, valign: "stretch" }, ladderChildren),
    ]),
  );
}

function portraitLegendItem(label: string, color: string, style: StrokeStyle): NodeSpec {
  return row({ gap: 4, valign: "center" }, [
    box(
      { width: 18, valign: "center" },
      hRule({ weight: 1.4, color, style, endArrow: "triangle" }),
    ),
    text("diagLegend", label, { color }),
  ]);
}

function portraitPill(
  label: string,
  fill: string,
  strokeColor: string,
  textColor: string,
): NodeSpec {
  return box(
    { fill, stroke: { weight: 0.75, color: strokeColor }, padding: [1.8, 5.5] },
    text("diagPill", label, { color: textColor }),
  );
}

/** 构建 US Letter 竖版原生可组合平台架构与价值链全景图（研究简报第 5 页）。 */
export function buildMeridianPortraitDiagram(): NodeSpec {
  const legendBar = box(
    {
      fill: "diagSurface",
      stroke: { weight: 0.75, color: "diagRuleLight" },
      padding: [4, 8],
      align: "stretch",
    },
    row({ justify: "space-between", valign: "center", gap: 6 }, [
      portraitLegendItem("1. 电力与并网控制链", "navy", "solid"),
      portraitLegendItem("2. GridOS 遥测回路", "teal", "dashed"),
      portraitLegendItem("3. 经常性与现金转化", "slateBlue", "solid"),
      portraitLegendItem("4. 供应与并网约束", "oxblood", "dotted"),
    ]),
  );

  // 第一层：上游供应链、制造基地与政策标准
  const tier1 = row({ gap: 0, valign: "stretch" }, [
    flex(
      0.92,
      box(
        {
          anchor: "supply",
          fill: "diagRed",
          stroke: cardStroke("oxblood", "oxblood", 0.9, 2.8),
          padding: [5, 6.5],
          align: "stretch",
        },
        stack({ gap: 2.2, align: "stretch" }, [
          text("diagCardTitle", "LFP 电芯与 SiC 供应链", { color: "oxblood" }),
          text("diagLead", "前两大供应商占 FY26E 采购量 64%"),
          text("diagBody", "价格传导条款护航 · 第三家 2027Q2 认证"),
        ]),
      ),
    ),
    hSpacer(24),
    flex(
      1.02,
      box(
        {
          anchor: "mfg",
          fill: "diagBlue",
          stroke: cardStroke("navy", "navy", 1.0, 2.8),
          padding: [5, 6.5],
          align: "stretch",
        },
        stack({ gap: 2.2, align: "stretch" }, [
          text("diagCardTitle", "欧美超级工厂产线", { color: "navy" }),
          text("diagLead", "休斯敦与鹿特丹 26Q3 利用率 84%"),
          text("diagBody", "峰值资本开支已过 · 规模出货 LFP/SiC"),
        ]),
      ),
    ),
    hSpacer(14),
    flex(
      1.0,
      box(
        {
          anchor: "policy",
          fill: "diagAmber",
          stroke: cardStroke("ochre", "ochre", 0.9, 2.8),
          padding: [5, 6.5],
          align: "stretch",
        },
        stack({ gap: 2.2, align: "stretch" }, [
          text("diagCardTitle", "并网规范与政策抵免", { color: "ochre" }),
          text("diagLead", "ERCOT / ENTSO-E < 8 ms 虚拟惯量规范"),
          text("diagBody", "本土抵免至 FY29 · 提前取消约 -$18/股", { color: "oxblood" }),
        ]),
      ),
    ),
  ]);

  // 第二层：核心整合硬件中枢 + 左右侧栏
  const tier2 = row({ gap: 0, valign: "stretch" }, [
    box(
      {
        anchor: "sync",
        width: 112,
        fill: "diagTeal",
        stroke: { weight: 0.95, color: "teal", style: "dashed" },
        padding: [5.5, 6.5],
        align: "stretch",
        valign: "center",
      },
      stack({ gap: 2.2, align: "stretch" }, [
        text("diagSideTitle", "GridOS 遥测同步回路", { color: "teal" }),
        text("diagBody", "TLS 250 ms 场站实时同步"),
        text("diagBody", "5 分钟 LMP 协同竞价优化"),
        text("diagLead", `92% 搭载率 · ${COMPANY.gridOsNdrPct}% NDR`, { color: "teal" }),
      ]),
    ),
    hSpacer(14),
    flex(
      1,
      box(
        {
          anchor: "core",
          fill: "paper",
          stroke: cardStroke("navy", "navy", 1.4, 3.0),
          padding: [6, 8],
          align: "stretch",
          valign: "center",
        },
        stack({ gap: 2.6, align: "stretch" }, [
          text("diagCoreTitle", "子午电网垂直整合硬件与边缘控制中枢"),
          text(
            "diagLead",
            `硬件小计：${fmtM(hwFy26)}（占营收 ${fmtPct(hwSharePct)} · 综合毛利率 ${fmtPct(hwGmPct)}）`,
          ),
          text(
            "diagBody",
            `LFP 储能 ${fmtM(segLfp.fy26e)} (${fmtPct(segLfp.grossMarginFy26e)}) · SiC 逆变器 ${fmtM(segSic.fy26e)} (${fmtPct(segSic.grossMarginFy26e)})`,
          ),
          text(
            "diagLead",
            `边缘场站控制器 (< 8 ms 下垂控制) · 在手订单 $${COMPANY.backlogB.toFixed(1)}B (${COMPANY.backlogGwh.toFixed(1)} GWh)`,
            { color: "teal" },
          ),
        ]),
      ),
    ),
    hSpacer(26),
    box(
      {
        anchor: "guardrails",
        width: 118,
        fill: "diagRed",
        stroke: { weight: 0.95, color: "oxblood", style: "dotted" },
        padding: [5.5, 6.5],
        align: "stretch",
        valign: "center",
      },
      stack({ gap: 2.2, align: "stretch" }, [
        text("diagSideTitle", "承销风控与现金缓冲", { color: "oxblood" }),
        text("diagLead", `净现金缓冲：${fmtM(COMPANY.netCashM)}`),
        text("diagBody", "并网排队 2–3 季延后缓冲"),
        text("diagMuted", `Capex ${fmtM(capexFy26)} · 税及营运 ${fmtM(taxWcFy26)}`),
      ]),
    ),
  ]);

  // 第三层：三大商业与全球运营平台
  const tier3 = grid(
    {
      columns: [fr(1.0), fr(1.1), fr(1.0)],
      rows: [fr(1)],
      colGap: 12,
      align: "stretch",
      valign: "stretch",
    },
    [
      box(
        {
          anchor: "gridos",
          fill: "diagTeal",
          stroke: cardStroke("teal", "teal", 1.1, 2.8),
          padding: [5.5, 7],
          align: "stretch",
          valign: "center",
        },
        stack({ gap: 2.2, align: "stretch" }, [
          text("diagCardTitle", "GridOS 软件与遥测中枢", { color: "teal" }),
          text(
            "diagLead",
            `${fmtM(COMPANY.gridOsArrM)} ARR · ${fmtPct(segGridOs.grossMarginFy26e)} 毛利率`,
          ),
          text("diagBody", `${COMPANY.gridOsNdrPct}% NDR · 新出货搭载率 92%`),
          text("diagBody", "5 分钟 LMP 协同竞价与实时管控"),
          text(
            "diagBody",
            `收入由 FY24 ${fmtM(segGridOs.fy24)} 扩至 FY28E ${fmtM(segGridOs.fy28e)}`,
          ),
          text(
            "diagLead",
            `以 ${fmtPct(gridOsRevSharePct)} 营收贡献 ${fmtPct(gridOsGpSharePct)} 毛利`,
            { color: "teal" },
          ),
        ]),
      ),
      box(
        {
          anchor: "fleet",
          fill: "paper",
          stroke: cardStroke("navy", "navy", 1.1, 2.8),
          padding: [5.5, 7],
          align: "stretch",
          valign: "center",
        },
        stack({ gap: 2.2, align: "stretch" }, [
          text("diagCardTitle", "全球公用事业场站与 7 大电网", { color: "navy" }),
          text(
            "diagLead",
            `${COMPANY.deployedSites} 座已投运场站 · ${fmtPct(COMPANY.availabilityPct)} 可用率`,
            { color: "teal" },
          ),
          text(
            "diagBody",
            `北美地区：${fmtM(regNa.revM)} (${fmtPct(regNa.sharePct, 0)}) · ${regNa.backlogGwh.toFixed(1)} GWh`,
          ),
          text(
            "diagBody",
            `欧洲及英国：${fmtM(regEu.revM)} (${fmtPct(regEu.sharePct, 0)}) · ${regEu.backlogGwh.toFixed(1)} GWh`,
          ),
          text(
            "diagBody",
            `亚太及澳洲：${fmtM(regApac.revM)} (${fmtPct(regApac.sharePct, 0)}) · ${regApac.backlogGwh.toFixed(1)} GWh`,
          ),
          text("diagMuted", "ERCOT · CAISO · PJM · ENTSO-E · NG · NEM · JEPX"),
        ]),
      ),
      box(
        {
          anchor: "om",
          fill: "diagSurface",
          stroke: cardStroke("slateBlue", "slateBlue", 1.0, 2.8),
          padding: [5.5, 7],
          align: "stretch",
          valign: "center",
        },
        stack({ gap: 2.2, align: "stretch" }, [
          text("diagCardTitle", "全生命周期运维与数字孪生", { color: "slateBlue" }),
          text("diagLead", `${fmtM(segOm.fy26e)} FY26E · ${fmtPct(segOm.grossMarginFy26e)} 毛利率`),
          text("diagBody", "平均剩余多年度合同期 7.4 年"),
          text("diagBody", "电芯健康数字孪生与质保跟踪"),
          text("diagLead", `经常性收入合计：${fmtM(recFy26)} (${fmtPct(recSharePct)})`, {
            color: "slateBlue",
          }),
          text("diagMuted", `FY28E 扩张至 ${fmtM(recFy28)} (${fmtPct(recShare28Pct)})`),
        ]),
      ),
    ],
  );

  // 第四层：FY26E 五阶段经济价值与自由现金流转化阶梯
  interface TierCard {
    readonly anchor?: string;
    readonly badge: string;
    readonly title: string;
    readonly line1: string;
    readonly line2: string;
    readonly footer: string;
    readonly fill: string;
    readonly accent: string;
    readonly border?: string;
    readonly strongBorder?: boolean;
  }

  const tierCards: readonly TierCard[] = [
    {
      badge: "01 · 在手订单",
      title: "签约需求支撑",
      line1: `$${COMPANY.backlogB.toFixed(1)}B (${COMPANY.backlogGwh.toFixed(1)} GWh)`,
      line2: `覆盖营收 ${backlogCoverX.toFixed(1)}x`,
      footer: `同比 +${COMPANY.backlogYoyPct.toFixed(0)}% · 7 大电网`,
      fill: "diagBlue",
      accent: "navy",
    },
    {
      badge: "02 · 营业收入",
      title: "跨过十亿美元",
      line1: `${fmtM(revFy26)} (+${fmtPct(revYoyPct)})`,
      line2: `经常性占 ${fmtPct(recSharePct)}`,
      footer: `硬件 ${fmtM(hwFy26)} · 软件运维 ${fmtM(recFy26)}`,
      fill: "diagBlue",
      accent: "slateBlue",
    },
    {
      badge: "03 · 毛利润",
      title: "结构驱动扩张",
      line1: `${fmtM(gpFy26)} (${fmtPct(gmFy26Pct)})`,
      line2: `经常性占 ${fmtPct(recGpSharePct)}`,
      footer: `GridOS ${fmtPct(segGridOs.grossMarginFy26e, 0)} 对比 LFP ${fmtPct(segLfp.grossMarginFy26e)}`,
      fill: "diagTeal",
      accent: "teal",
    },
    {
      badge: "04 · EBITDA",
      title: "经营杠杆释放",
      line1: `${fmtM(ebitdaFy26)} (${fmtPct(ebitdaMgnFy26Pct)})`,
      line2: `同比 +${ebitdaLiftBps} bps`,
      footer: `研发及销管费用 ${fmtM(opexFy26)}`,
      fill: "diagSurface",
      accent: "ink",
      border: "diagRuleMid",
    },
    {
      anchor: "stage5",
      badge: "05 · 自由现金流",
      title: "内生造血引擎",
      line1: `${fmtM(fcfFy26)} (${fmtPct(fcfMgnPct)})`,
      line2: `${fmtPct(fcfConvPct)} EBITDA 转化`,
      footer: `Capex ${fmtM(capexFy26)} · 税费 ${fmtM(taxWcFy26)}`,
      fill: "diagTeal",
      accent: "teal",
      strongBorder: true,
    },
  ];

  const ladderChildren: FlexChildInput[] = [];
  for (let i = 0; i < tierCards.length; i += 1) {
    const c = tierCards[i];
    if (c === undefined) continue;
    ladderChildren.push(
      flex(
        i === tierCards.length - 1 ? 1.08 : 1,
        box(
          {
            ...(c.anchor !== undefined ? { anchor: c.anchor } : {}),
            fill: c.fill,
            stroke: cardStroke(
              c.accent,
              c.border ?? c.accent,
              c.strongBorder === true ? 1.3 : 0.9,
              2.8,
            ),
            padding: [4.5, 5.5],
            align: "stretch",
          },
          stack({ gap: 2.0, align: "stretch" }, [
            text("diagStageBadge", c.badge, { color: c.accent }),
            text("diagStageTitle", c.title),
            hRule({ weight: 0.6, color: "diagRuleLight" }),
            text("diagStageLine", c.line1),
            text("diagStageLine", c.line2, { color: c.accent }),
            text("diagStageFooter", c.footer),
          ]),
        ),
      ),
    );
    if (i < tierCards.length - 1) {
      ladderChildren.push(
        box(
          { width: 9, valign: "center" },
          hRule({ weight: 1.3, color: "ochre", endArrow: "triangle" }),
        ),
      );
    }
  }

  return diagram(
    {
      label: "p5-arch-diagram",
      connectors: [
        edge({
          from: port("supply", "right"),
          to: port("mfg", "left"),
          route: "straight",
          stroke: { weight: 1.4, color: "oxblood", style: "dotted" },
          endArrow: "triangle",
          labels: connectorLabel(
            { at: 0.45, offset: { y: -6.5 } },
            text("diagEdge", "电芯", { color: "oxblood" }),
          ),
        }),
        edge({
          from: port("mfg", "bottom"),
          to: port("core", "top"),
          route: "straight",
          stroke: { weight: 1.6, color: "navy" },
          endArrow: "triangle",
          labels: connectorLabel(
            { at: 0.42 },
            portraitPill("垂直整合规模出货", "paper", "navy", "navy"),
          ),
        }),
        edge({
          from: port("policy", "bottom", 0.35),
          to: port("core", "top", 0.88),
          route: elbowRoute(ratioBend(0.46)),
          stroke: { weight: 1.4, color: "oxblood", style: "dotted" },
          endArrow: "triangle",
          labels: connectorLabel(
            { segment: 1, at: 0.0, offset: { x: 48 } },
            portraitPill("< 8 ms 规范与补贴框架", "diagAmber", "ochre", "ochre"),
          ),
        }),
        edge({
          from: port("gridos", "top"),
          to: port("sync", "bottom"),
          route: "straight",
          stroke: { weight: 1.5, color: "teal", style: "dashed" },
        }),
        edge({
          from: port("sync", "top"),
          to: port("core", "top", 0.12),
          route: corridorRoute(14),
          stroke: { weight: 1.5, color: "teal", style: "dashed" },
          endArrow: "triangle",
        }),
        bus({
          from: port("core", "bottom"),
          bend: offsetBend(15),
          stroke: { weight: 1.6, color: "navy" },
          endArrow: "triangle",
          branches: [
            busBranch(
              port("gridos", "top", 0.8),
              connectorLabel({ at: 0.0 }, portraitPill("92% 搭载率", "paper", "teal", "teal")),
            ),
            busBranch(
              port("fleet", "top", 0.5),
              connectorLabel(
                { at: 0.0 },
                portraitPill("345 kV 升压并网互联", "paper", "navy", "navy"),
              ),
            ),
            busBranch(
              port("om", "top", 0.62),
              connectorLabel(
                { at: 0.0 },
                portraitPill("7.4 年运维合约", "paper", "slateBlue", "slateBlue"),
              ),
            ),
          ],
        }),
        edge({
          from: port("om", "top", 0.21),
          to: port("core", "right", 0.28),
          route: "elbow",
          stroke: { weight: 1.4, color: "teal", style: "dashed" },
          endArrow: "triangle",
        }),
        edge({
          from: port("guardrails", "left", 0.72),
          to: port("core", "right", 0.72),
          route: "straight",
          stroke: { weight: 1.3, color: "oxblood", style: "dotted" },
          endArrow: "triangle",
        }),
        edge({
          from: port("om", "bottom"),
          to: port("stage5", "top"),
          route: "straight",
          stroke: { weight: 1.5, color: "slateBlue" },
          endArrow: "triangle",
          labels: connectorLabel(
            { at: 0.42 },
            portraitPill("经常性现金流转化", "diagBlue", "slateBlue", "slateBlue"),
          ),
        }),
      ],
    },
    box(
      { padding: [6, 6], align: "stretch", valign: "stretch" },
      stack({ gap: 0, align: "stretch" }, [
        legendBar,
        vSpacer(9),
        tier1,
        vSpacer(29),
        tier2,
        vSpacer(34),
        flex(1, tier3),
        box(
          {
            height: 25,
            align: "start",
            valign: "end",
            padding: { top: 0, right: 0, bottom: 4, left: 2 },
          },
          text("diagSection", "FY26E 价值链与内生自由现金流转化阶梯"),
        ),
        row({ gap: 1, valign: "stretch" }, ladderChildren),
      ]),
    ),
  );
}
