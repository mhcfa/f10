import {
  ANNUAL,
  COMPANY,
  FY26E_TAX_AND_WC_M,
  REGIONAL_MIX_FY26E,
  SCHEDULE_LINES,
  SEGMENTS,
} from "./data.ts";

const FONT = "Noto Sans CJK SC";

interface DiagramPalette {
  readonly canvas: string;
  readonly surface: string;
  readonly surfaceBlue: string;
  readonly surfaceTeal: string;
  readonly surfaceRed: string;
  readonly surfaceAmber: string;
  readonly ink: string;
  readonly body: string;
  readonly muted: string;
  readonly navy: string;
  readonly slate: string;
  readonly teal: string;
  readonly crimson: string;
  readonly amber: string;
  readonly ruleMid: string;
  readonly ruleLight: string;
}

const DECK_PALETTE: DiagramPalette = {
  canvas: "#FFFFFF",
  surface: "#F5F7FA",
  surfaceBlue: "#EEF4FA",
  surfaceTeal: "#ECF6F5",
  surfaceRed: "#FDF2F1",
  surfaceAmber: "#FDF6EE",
  ink: "#171717",
  body: "#262626",
  muted: "#646B73",
  navy: "#00356B",
  slate: "#0F4D92",
  teal: "#17786C",
  crimson: "#C0392B",
  amber: "#C46A1B",
  ruleMid: "#C5CBD3",
  ruleLight: "#E2E6EC",
};

const TEARSHEET_PALETTE: DiagramPalette = {
  canvas: "#FCFBF8",
  surface: "#F4F0E8",
  surfaceBlue: "#EDF3F8",
  surfaceTeal: "#ECF5F4",
  surfaceRed: "#FAF1F0",
  surfaceAmber: "#FAF4E8",
  ink: "#1A1917",
  body: "#2B2926",
  muted: "#6B655D",
  navy: "#0E2A47",
  slate: "#2A5B84",
  teal: "#1B6B63",
  crimson: "#8F2D2A",
  amber: "#9C641C",
  ruleMid: "#B8B0A2",
  ruleLight: "#DED8CC",
};

function esc(value: string): string {
  return value
    .replaceAll("&", "&amp;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;")
    .replaceAll('"', "&quot;")
    .replaceAll("'", "&apos;");
}

function svgText(
  x: number,
  y: number,
  content: string,
  opts: {
    readonly size: number;
    readonly weight?: 400 | 500 | 600 | 700;
    readonly fill: string;
    readonly anchor?: "start" | "middle" | "end";
    readonly letterSpacing?: number;
  },
): string {
  const w = opts.weight ?? 400;
  const anchor = opts.anchor ?? "start";
  const ls = opts.letterSpacing !== undefined ? ` letter-spacing="${opts.letterSpacing}"` : "";
  return `<text x="${x}" y="${y}" font-family="${FONT}" font-size="${opts.size}" font-weight="${w}" fill="${opts.fill}" text-anchor="${anchor}"${ls}>${esc(content)}</text>`;
}

function arrowHead(
  tipX: number,
  tipY: number,
  dir: "up" | "down" | "left" | "right",
  fill: string,
  size = 6,
): string {
  const half = size * 0.6;
  let pts: string;
  if (dir === "down") {
    pts = `${tipX},${tipY} ${tipX - half},${tipY - size} ${tipX + half},${tipY - size}`;
  } else if (dir === "up") {
    pts = `${tipX},${tipY} ${tipX - half},${tipY + size} ${tipX + half},${tipY + size}`;
  } else if (dir === "right") {
    pts = `${tipX},${tipY} ${tipX - size},${tipY - half} ${tipX - size},${tipY + half}`;
  } else {
    pts = `${tipX},${tipY} ${tipX + size},${tipY - half} ${tipX + size},${tipY + half}`;
  }
  return `<polygon points="${pts}" fill="${fill}" />`;
}

function nodeBox(
  x: number,
  y: number,
  w: number,
  h: number,
  opts: {
    readonly fill: string;
    readonly stroke: string;
    readonly strokeWidth?: number;
    readonly topBarColor?: string;
    readonly leftBarColor?: string;
    readonly dash?: string;
  },
): string {
  const sw = opts.strokeWidth ?? 1.25;
  const dashAttr = opts.dash !== undefined ? ` stroke-dasharray="${opts.dash}"` : "";
  const parts = [
    `<rect x="${x}" y="${y}" width="${w}" height="${h}" fill="${opts.fill}" stroke="${opts.stroke}" stroke-width="${sw}"${dashAttr} />`,
  ];
  if (opts.topBarColor !== undefined) {
    parts.push(`<rect x="${x}" y="${y}" width="${w}" height="4" fill="${opts.topBarColor}" />`);
  }
  if (opts.leftBarColor !== undefined) {
    parts.push(`<rect x="${x}" y="${y}" width="3.5" height="${h}" fill="${opts.leftBarColor}" />`);
  }
  return parts.join("");
}

function tagBox(
  cx: number,
  cy: number,
  w: number,
  h: number,
  label: string,
  opts: {
    readonly fill: string;
    readonly stroke: string;
    readonly textColor: string;
    readonly fontSize?: number;
  },
): string {
  const x = cx - w / 2;
  const y = cy - h / 2;
  const fs = opts.fontSize ?? 8.8;
  return [
    `<rect x="${x}" y="${y}" width="${w}" height="${h}" fill="${opts.fill}" stroke="${opts.stroke}" stroke-width="0.9" />`,
    svgText(cx, cy + fs * 0.35, label, {
      size: fs,
      weight: 700,
      fill: opts.textColor,
      anchor: "middle",
    }),
  ].join("");
}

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

/**
 * 生成 16:9 横版平台架构与现金流转化矢量图（960x340），用于演示文稿第 19 页。
 */
export function buildMeridianLandscapeDiagramSvg(): string {
  const C = DECK_PALETTE;
  const W = 960;
  const H = 340;
  const parts: string[] = [
    `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${W} ${H}" width="${W}" height="${H}">`,
    `<rect x="0" y="0" width="${W}" height="${H}" fill="${C.canvas}" />`,
  ];

  // ===========================================================================
  // 0. 顶部四维图例栏 (y = 4..28)
  // ===========================================================================
  parts.push(
    `<rect x="6" y="4" width="948" height="24" fill="${C.surface}" stroke="${C.ruleLight}" stroke-width="0.9" />`,
    `<line x1="20" y1="16" x2="44" y2="16" stroke="${C.navy}" stroke-width="2" />`,
    arrowHead(48, 16, "right", C.navy, 5),
    svgText(55, 19.5, "1. 电力与并网控制链路", { size: 9.0, weight: 700, fill: C.navy }),
    `<line x1="238" y1="16" x2="262" y2="16" stroke="${C.teal}" stroke-width="2" stroke-dasharray="5,3" />`,
    arrowHead(266, 16, "right", C.teal, 5),
    svgText(273, 19.5, "2. GridOS 软件与遥测回路", { size: 9.0, weight: 700, fill: C.teal }),
    `<line x1="490" y1="16" x2="514" y2="16" stroke="${C.slate}" stroke-width="2" />`,
    arrowHead(518, 16, "right", C.slate, 5),
    svgText(525, 19.5, "3. 经常性搭载与现金转化链", { size: 9.0, weight: 700, fill: C.slate }),
    `<line x1="736" y1="16" x2="760" y2="16" stroke="${C.crimson}" stroke-width="2" stroke-dasharray="3,2.5" />`,
    arrowHead(764, 16, "right", C.crimson, 5),
    svgText(771, 19.5, "4. 供应、并网与政策约束", { size: 9.0, weight: 700, fill: C.crimson }),
  );

  // ===========================================================================
  // 1. 顶部反馈走廊：GridOS 云端 -> 边缘控制器 (y = 42)
  // ===========================================================================
  parts.push(
    `<polyline points="614,56 614,42 358,42 358,52" fill="none" stroke="${C.teal}" stroke-width="1.8" stroke-dasharray="5,3" />`,
    arrowHead(358, 56, "down", C.teal, 5.5),
    tagBox(486, 42, 196, 15, "TLS 250 ms 同步 · 5 分钟 LMP 协同调度", {
      fill: C.surfaceTeal,
      stroke: C.teal,
      textColor: C.teal,
      fontSize: 8.0,
    }),
  );

  // ===========================================================================
  // 2. 第一列：上游供应、产线制造与政策 (x = 6..204)
  // ===========================================================================
  parts.push(
    nodeBox(6, 56, 198, 86, {
      fill: C.surfaceRed,
      stroke: C.crimson,
      strokeWidth: 1.2,
      topBarColor: C.crimson,
    }),
    svgText(16, 75, "LFP 电芯与 SiC 供应链", { size: 10.0, weight: 700, fill: C.crimson }),
    svgText(16, 92, "前两大供应商占 FY26E 64%", { size: 8.6, weight: 700, fill: C.ink }),
    svgText(16, 106, "价格传导条款锁定单 kWh 毛利", { size: 8.4, fill: C.body }),
    svgText(16, 120, "第三家本土认证目标 2027Q2", { size: 8.4, fill: C.body }),
    svgText(16, 134, "约束：电芯采购集中度风险", { size: 8.1, weight: 700, fill: C.crimson }),
  );

  parts.push(
    nodeBox(6, 150, 198, 90, {
      fill: C.surface,
      stroke: C.navy,
      strokeWidth: 1.2,
      topBarColor: C.navy,
    }),
    svgText(16, 169, "产线制造与政策基准", { size: 10.0, weight: 700, fill: C.navy }),
    svgText(16, 186, "休斯敦 / 鹿特丹 Q3 利用率 84%", { size: 8.6, weight: 700, fill: C.ink }),
    svgText(16, 200, "资本开支高峰已过 (-$84M/-$42M)", { size: 8.4, fill: C.body }),
    svgText(16, 214, "本土化税收抵免假设延至 FY29", { size: 8.4, fill: C.body }),
    svgText(16, 229, "提前退坡影响：约 -$18/股", { size: 8.1, weight: 700, fill: C.crimson }),
  );

  // 连接器 Col 1 -> Col 2
  parts.push(
    `<line x1="204" y1="99" x2="234" y2="99" stroke="${C.crimson}" stroke-width="1.8" stroke-dasharray="3,2.5" />`,
    arrowHead(240, 99, "right", C.crimson, 5.5),
    svgText(220, 92, "电芯", { size: 7.8, weight: 700, fill: C.crimson, anchor: "middle" }),
    `<line x1="204" y1="195" x2="234" y2="195" stroke="${C.navy}" stroke-width="1.8" />`,
    arrowHead(240, 195, "right", C.navy, 5.5),
    svgText(220, 188, "出货", { size: 7.8, weight: 700, fill: C.navy, anchor: "middle" }),
  );

  // ===========================================================================
  // 3. 第二列：垂直整合硬件与边缘控制中枢 (x = 240..476)
  // ===========================================================================
  parts.push(
    nodeBox(240, 56, 236, 184, {
      fill: C.canvas,
      stroke: C.navy,
      strokeWidth: 1.8,
      topBarColor: C.navy,
    }),
    svgText(252, 76, "垂直整合硬件与边缘控制中枢", { size: 10.6, weight: 700, fill: C.navy }),
    svgText(
      252,
      91,
      `硬件小计：${fmtM(hwFy26)}（占 ${fmtPct(hwSharePct)} · 毛利率 ${fmtPct(hwGmPct)}）`,
      { size: 8.3, weight: 700, fill: C.muted },
    ),
    `<line x1="252" y1="98" x2="464" y2="98" stroke="${C.ruleLight}" stroke-width="0.9" />`,
    nodeBox(252, 104, 212, 38, {
      fill: C.surfaceBlue,
      stroke: C.ruleLight,
      strokeWidth: 0.8,
      leftBarColor: C.navy,
    }),
    svgText(262, 119, `储能系统 (LFP) · ${fmtM(segLfp.fy26e)}`, {
      size: 8.8,
      weight: 700,
      fill: C.ink,
    }),
    svgText(262, 134, `${fmtPct(segLfp.grossMarginFy26e)} 毛利 · 5.0 MWh 液冷电池舱`, {
      size: 8.0,
      fill: C.body,
    }),
    nodeBox(252, 148, 212, 38, {
      fill: C.surfaceBlue,
      stroke: C.ruleLight,
      strokeWidth: 0.8,
      leftBarColor: C.slate,
    }),
    svgText(262, 163, `电力电子 (SiC) · ${fmtM(segSic.fy26e)}`, {
      size: 8.8,
      weight: 700,
      fill: C.ink,
    }),
    svgText(262, 178, `${fmtPct(segSic.grossMarginFy26e)} 毛利 · 峰值 98.7% · 4.2 MVA`, {
      size: 8.0,
      fill: C.body,
    }),
    nodeBox(252, 192, 212, 38, {
      fill: C.surfaceTeal,
      stroke: C.teal,
      strokeWidth: 0.8,
      leftBarColor: C.teal,
    }),
    svgText(262, 207, "边缘场站控制器 · < 8 ms 惯量", { size: 8.8, weight: 700, fill: C.teal }),
    svgText(262, 222, "自主下垂控制，满足 ERCOT / ENTSO-E", { size: 8.0, fill: C.body }),
  );

  // 连接器 Col 2 -> Col 3
  parts.push(
    `<line x1="476" y1="104" x2="510" y2="104" stroke="${C.teal}" stroke-width="1.8" stroke-dasharray="5,3" />`,
    arrowHead(516, 104, "right", C.teal, 5.5),
    svgText(495, 97, "92%", { size: 8.0, weight: 700, fill: C.teal, anchor: "middle" }),
    svgText(495, 116, "搭载", { size: 7.4, fill: C.muted, anchor: "middle" }),
    `<line x1="476" y1="196" x2="510" y2="196" stroke="${C.slate}" stroke-width="1.8" />`,
    arrowHead(516, 196, "right", C.slate, 5.5),
    svgText(495, 189, "SoH", { size: 7.8, weight: 700, fill: C.slate, anchor: "middle" }),
  );

  // ===========================================================================
  // 4. 第三列：经常性软件与全生命周期运维平台 (x = 516..716)
  // ===========================================================================
  parts.push(
    nodeBox(516, 56, 200, 94, {
      fill: C.surfaceTeal,
      stroke: C.teal,
      strokeWidth: 1.5,
      topBarColor: C.teal,
    }),
    svgText(526, 76, "GridOS 软件与遥测中枢", { size: 10.0, weight: 700, fill: C.teal }),
    svgText(
      526,
      93,
      `${fmtM(COMPANY.gridOsArrM)} ARR · ${fmtPct(segGridOs.grossMarginFy26e)} 毛利率`,
      {
        size: 9.0,
        weight: 700,
        fill: C.ink,
      },
    ),
    svgText(526, 109, `${COMPANY.gridOsNdrPct}% NDR · 新出货搭载率 92%`, {
      size: 8.4,
      fill: C.body,
    }),
    svgText(526, 123, "5 分钟 LMP 竞价优化与场站管控", { size: 8.4, fill: C.body }),
    svgText(526, 138, `经常性收入：${fmtM(recFy26)}（占 ${fmtPct(recSharePct)}）`, {
      size: 8.3,
      weight: 700,
      fill: C.teal,
    }),
  );

  parts.push(
    `<line x1="616" y1="158" x2="616" y2="152" stroke="${C.teal}" stroke-width="1.5" stroke-dasharray="3,2" />`,
  );

  parts.push(
    nodeBox(516, 158, 200, 82, {
      fill: C.surface,
      stroke: C.slate,
      strokeWidth: 1.2,
      topBarColor: C.slate,
    }),
    svgText(526, 177, "全生命周期运维与数字孪生", { size: 9.9, weight: 700, fill: C.slate }),
    svgText(526, 194, `${fmtM(segOm.fy26e)} FY26E · ${fmtPct(segOm.grossMarginFy26e)} 毛利率`, {
      size: 8.8,
      weight: 700,
      fill: C.ink,
    }),
    svgText(526, 209, "平均剩余合同期 7.4 年 · 质保预测", { size: 8.4, fill: C.body }),
    svgText(526, 224, `经常性占比 FY28E 升至 ${fmtPct(recShare28Pct)}`, {
      size: 8.2,
      fill: C.muted,
    }),
  );

  // 连接器 Col 3 -> Col 4
  parts.push(
    `<line x1="716" y1="104" x2="746" y2="104" stroke="${C.teal}" stroke-width="1.8" stroke-dasharray="5,3" />`,
    arrowHead(752, 104, "right", C.teal, 5.5),
    svgText(733, 97, "竞价", { size: 7.6, weight: 700, fill: C.teal, anchor: "middle" }),
    `<line x1="716" y1="196" x2="746" y2="196" stroke="${C.slate}" stroke-width="1.8" />`,
    arrowHead(752, 196, "right", C.slate, 5.5),
    svgText(733, 189, "运维", { size: 7.6, weight: 700, fill: C.slate, anchor: "middle" }),
  );

  // ===========================================================================
  // 5. 第四列：全球公用事业并网与场站集群 (x = 752..954)
  // ===========================================================================
  parts.push(
    nodeBox(752, 56, 202, 184, {
      fill: C.canvas,
      stroke: C.navy,
      strokeWidth: 1.6,
      topBarColor: C.teal,
    }),
    svgText(762, 76, "全球并网互联与场站网络", { size: 10.2, weight: 700, fill: C.navy }),
    svgText(
      762,
      92,
      `${COMPANY.deployedSites} 座已投运场站 · ${fmtPct(COMPANY.availabilityPct)} 可用率`,
      { size: 8.8, weight: 700, fill: C.teal },
    ),
    svgText(
      762,
      107,
      `在手订单 $${COMPANY.backlogB.toFixed(1)}B (${COMPANY.backlogGwh.toFixed(1)} GWh, +${COMPANY.backlogYoyPct.toFixed(0)}%)`,
      { size: 8.3, weight: 700, fill: C.ink },
    ),
    `<line x1="762" y1="115" x2="944" y2="115" stroke="${C.ruleLight}" stroke-width="0.9" />`,
    svgText(
      762,
      130,
      `北美：${fmtM(regNa.revM)} (${fmtPct(regNa.sharePct, 0)}) · ${regNa.backlogGwh.toFixed(1)} GWh`,
      { size: 8.4, weight: 700, fill: C.ink },
    ),
    svgText(762, 143, "ERCOT · CAISO · PJM", { size: 7.9, fill: C.muted }),
    svgText(
      762,
      159,
      `欧英：${fmtM(regEu.revM)} (${fmtPct(regEu.sharePct, 0)}) · ${regEu.backlogGwh.toFixed(1)} GWh`,
      { size: 8.4, weight: 700, fill: C.ink },
    ),
    svgText(762, 172, "ENTSO-E · National Grid", { size: 7.9, fill: C.muted }),
    svgText(
      762,
      188,
      `亚太：${fmtM(regApac.revM)} (${fmtPct(regApac.sharePct, 0)}) · ${regApac.backlogGwh.toFixed(1)} GWh`,
      { size: 8.4, weight: 700, fill: C.ink },
    ),
    svgText(762, 200, "NEM (澳洲) · JEPX (日本)", { size: 7.9, fill: C.muted }),
    nodeBox(762, 209, 182, 22, {
      fill: C.surfaceRed,
      stroke: C.crimson,
      strokeWidth: 0.8,
      dash: "3,2",
    }),
    svgText(853, 223, "并网排队约束：投运延后 2–3 季", {
      size: 8.0,
      weight: 700,
      fill: C.crimson,
      anchor: "middle",
    }),
  );

  // ===========================================================================
  // 6. 专用 345 kV 并网电力母线走廊 (y = 240..264)
  // ===========================================================================
  parts.push(
    `<polyline points="358,240 358,255 853,255 853,245" fill="none" stroke="${C.navy}" stroke-width="2" />`,
    arrowHead(853, 240, "up", C.navy, 5.5),
    tagBox(616, 255, 228, 15, "345 kV 升压变电站与双向交直流输电母线", {
      fill: C.canvas,
      stroke: C.navy,
      textColor: C.navy,
      fontSize: 8.0,
    }),
  );

  // ===========================================================================
  // 7. 底部五阶段价值创造与现金流转化阶梯 (y = 272..334)
  // ===========================================================================
  interface LadderStage {
    readonly x: number;
    readonly w: number;
    readonly kicker: string;
    readonly metric: string;
    readonly detail: string;
    readonly fill: string;
    readonly border: string;
    readonly accent: string;
    readonly strongBorder?: boolean;
  }

  const stages: readonly LadderStage[] = [
    {
      x: 6,
      w: 175,
      kicker: "01 · 在手签约订单",
      metric: `$${COMPANY.backlogB.toFixed(1)}B (${COMPANY.backlogGwh.toFixed(1)} GWh)`,
      detail: `覆盖 FY26E 营收 ${backlogCoverX.toFixed(1)}x`,
      fill: C.surfaceBlue,
      border: C.navy,
      accent: C.navy,
    },
    {
      x: 199,
      w: 175,
      kicker: "02 · FY26E 营业收入",
      metric: `${fmtM(revFy26)} (+${fmtPct(revYoyPct)})`,
      detail: `硬件 ${fmtPct(hwSharePct)} · 经常性 ${fmtPct(recSharePct)}`,
      fill: C.surfaceBlue,
      border: C.slate,
      accent: C.slate,
    },
    {
      x: 392,
      w: 175,
      kicker: "03 · 合并毛利润",
      metric: `${fmtM(gpFy26)} (${fmtPct(gmFy26Pct)} 毛利)`,
      detail: `经常性贡献 ${fmtPct(recGpSharePct)} 毛利`,
      fill: C.surfaceTeal,
      border: C.teal,
      accent: C.teal,
    },
    {
      x: 585,
      w: 175,
      kicker: "04 · 经调整 EBITDA",
      metric: `${fmtM(ebitdaFy26)} (${fmtPct(ebitdaMgnFy26Pct)})`,
      detail: `+${ebitdaLiftBps} bps · 费用 ${fmtM(opexFy26)}`,
      fill: C.surface,
      border: C.ruleMid,
      accent: C.ink,
    },
    {
      x: 778,
      w: 176,
      kicker: "05 · 内生自由现金流",
      metric: `${fmtM(fcfFy26)} (${fmtPct(fcfMgnPct)})`,
      detail: `${fmtPct(fcfConvPct)} 转化 · Capex ${fmtM(capexFy26)}`,
      fill: C.surfaceTeal,
      border: C.teal,
      accent: C.teal,
      strongBorder: true,
    },
  ];

  for (let i = 0; i < stages.length; i += 1) {
    const s = stages[i];
    if (s === undefined) continue;
    parts.push(
      nodeBox(s.x, 272, s.w, 62, {
        fill: s.fill,
        stroke: s.border,
        strokeWidth: s.strongBorder === true ? 1.7 : 1.15,
        topBarColor: s.accent,
      }),
      svgText(s.x + 9, 290, s.kicker, { size: 7.9, weight: 700, fill: s.accent }),
      svgText(s.x + 9, 308, s.metric, { size: 10.2, weight: 700, fill: C.ink }),
      svgText(s.x + 9, 324, s.detail, { size: 8.1, fill: C.muted }),
    );
    if (i < stages.length - 1) {
      const next = stages[i + 1];
      if (next !== undefined) {
        const ax1 = s.x + s.w + 2;
        const ax2 = next.x - 2;
        const midY = 303;
        parts.push(
          `<line x1="${ax1}" y1="${midY}" x2="${ax2 - 4}" y2="${midY}" stroke="${C.slate}" stroke-width="1.7" />`,
          arrowHead(ax2, midY, "right", C.slate, 5.5),
        );
      }
    }
  }

  parts.push("</svg>");
  return parts.join("");
}

/**
 * 生成 US Letter 竖版四维平台架构、遥测回路与现金流转化全景图谱（880x612），用于研究简报第 5 页。
 */
export function buildMeridianPortraitDiagramSvg(): string {
  const C = TEARSHEET_PALETTE;
  const W = 880;
  const H = 612;
  const parts: string[] = [
    `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${W} ${H}" width="${W}" height="${H}">`,
    `<rect x="0" y="0" width="${W}" height="${H}" fill="${C.canvas}" />`,
  ];

  // ===========================================================================
  // 0. 顶部图例栏 (y = 6..36)
  // ===========================================================================
  parts.push(
    `<rect x="12" y="6" width="856" height="30" fill="${C.surface}" stroke="${C.ruleLight}" stroke-width="1" />`,
    `<line x1="26" y1="21" x2="52" y2="21" stroke="${C.navy}" stroke-width="2.2" />`,
    arrowHead(56, 21, "right", C.navy, 5.5),
    svgText(63, 25, "1. 电力与并网控制链", { size: 10.6, weight: 700, fill: C.navy }),
    `<line x1="224" y1="21" x2="250" y2="21" stroke="${C.teal}" stroke-width="2.2" stroke-dasharray="5,3" />`,
    arrowHead(254, 21, "right", C.teal, 5.5),
    svgText(261, 25, "2. GridOS 遥测回路", { size: 10.6, weight: 700, fill: C.teal }),
    `<line x1="436" y1="21" x2="462" y2="21" stroke="${C.slate}" stroke-width="2.2" />`,
    arrowHead(466, 21, "right", C.slate, 5.5),
    svgText(473, 25, "3. 经常性与现金转化", { size: 10.6, weight: 700, fill: C.slate }),
    `<line x1="646" y1="21" x2="672" y2="21" stroke="${C.crimson}" stroke-width="2.2" stroke-dasharray="3,2.5" />`,
    arrowHead(676, 21, "right", C.crimson, 5.5),
    svgText(683, 25, "4. 供应与并网约束", { size: 10.6, weight: 700, fill: C.crimson }),
  );

  // ===========================================================================
  // 1. 第一层：上游供应链、制造基地与政策标准 (y = 50..128)
  // ===========================================================================
  parts.push(
    nodeBox(12, 50, 246, 78, {
      fill: C.surfaceRed,
      stroke: C.crimson,
      strokeWidth: 1.5,
      topBarColor: C.crimson,
    }),
    svgText(24, 71, "LFP 电芯与 SiC 供应链", { size: 11.6, weight: 700, fill: C.crimson }),
    svgText(24, 90, "前两大供应商占 FY26E 采购量 64%", { size: 10.0, weight: 700, fill: C.ink }),
    svgText(24, 108, "价格传导条款护航 · 第三家 2027Q2 认证", { size: 9.8, fill: C.body }),
  );

  parts.push(
    `<line x1="258" y1="89" x2="292" y2="89" stroke="${C.crimson}" stroke-width="2.0" stroke-dasharray="3,2.5" />`,
    arrowHead(298, 89, "right", C.crimson, 6),
    svgText(276, 80, "电芯", { size: 9.2, weight: 700, fill: C.crimson, anchor: "middle" }),
  );

  parts.push(
    nodeBox(298, 50, 272, 78, {
      fill: C.surfaceBlue,
      stroke: C.navy,
      strokeWidth: 1.7,
      topBarColor: C.navy,
    }),
    svgText(310, 71, "欧美超级工厂产线", { size: 11.6, weight: 700, fill: C.navy }),
    svgText(310, 90, "休斯敦与鹿特丹 26Q3 利用率 84%", { size: 10.0, weight: 700, fill: C.ink }),
    svgText(310, 108, "峰值资本开支已过 · 规模出货 LFP/SiC", { size: 9.8, fill: C.body }),
  );

  parts.push(
    nodeBox(600, 50, 268, 78, {
      fill: C.surfaceAmber,
      stroke: C.amber,
      strokeWidth: 1.5,
      topBarColor: C.amber,
    }),
    svgText(612, 71, "并网规范与政策抵免", { size: 11.6, weight: 700, fill: C.amber }),
    svgText(612, 90, "ERCOT / ENTSO-E < 8 ms 虚拟惯量规范", {
      size: 10.0,
      weight: 700,
      fill: C.ink,
    }),
    svgText(612, 108, "本土抵免至 FY29 · 提前取消约 -$18/股", {
      size: 9.8,
      weight: 700,
      fill: C.crimson,
    }),
  );

  // ===========================================================================
  // 2. 第二层：核心整合硬件中枢 + 左右侧栏 (y = 172..276)
  // ===========================================================================
  parts.push(
    `<line x1="426" y1="128" x2="426" y2="166" stroke="${C.navy}" stroke-width="2.2" />`,
    arrowHead(426, 172, "down", C.navy, 6.5),
    tagBox(426, 150, 162, 18, "垂直整合规模出货", {
      fill: C.canvas,
      stroke: C.navy,
      textColor: C.navy,
      fontSize: 9.4,
    }),
  );

  parts.push(
    `<polyline points="680,128 680,150 582,150 582,166" fill="none" stroke="${C.crimson}" stroke-width="1.9" stroke-dasharray="3,2.5" />`,
    arrowHead(582, 172, "down", C.crimson, 6),
    tagBox(718, 150, 164, 18, "< 8 ms 规范与补贴框架", {
      fill: C.surfaceAmber,
      stroke: C.amber,
      textColor: C.amber,
      fontSize: 9.2,
    }),
  );

  parts.push(
    nodeBox(216, 172, 420, 104, {
      fill: C.canvas,
      stroke: C.navy,
      strokeWidth: 2.2,
      topBarColor: C.navy,
    }),
    svgText(230, 196, "子午电网垂直整合硬件与边缘控制中枢", {
      size: 12.4,
      weight: 700,
      fill: C.navy,
    }),
    svgText(
      230,
      216,
      `硬件小计：${fmtM(hwFy26)}（占营收 ${fmtPct(hwSharePct)} · 综合毛利率 ${fmtPct(hwGmPct)}）`,
      { size: 10.3, weight: 700, fill: C.ink },
    ),
    svgText(
      230,
      236,
      `LFP 储能 ${fmtM(segLfp.fy26e)} (${fmtPct(segLfp.grossMarginFy26e)}) · SiC 逆变器 ${fmtM(segSic.fy26e)} (${fmtPct(segSic.grossMarginFy26e)})`,
      { size: 10.2, fill: C.body },
    ),
    svgText(
      230,
      256,
      `边缘场站控制器 (< 8 ms 下垂控制) · 在手订单 $${COMPANY.backlogB.toFixed(1)}B (${COMPANY.backlogGwh.toFixed(1)} GWh)`,
      { size: 10.1, weight: 700, fill: C.teal },
    ),
  );

  parts.push(
    `<polyline points="84,334 84,150 248,150 248,166" fill="none" stroke="${C.teal}" stroke-width="2.1" stroke-dasharray="5,3" />`,
    arrowHead(248, 172, "down", C.teal, 6),
    nodeBox(12, 176, 182, 96, {
      fill: C.surfaceTeal,
      stroke: C.teal,
      strokeWidth: 1.4,
      dash: "5,3",
    }),
    svgText(23, 196, "GridOS 遥测同步回路", { size: 10.8, weight: 700, fill: C.teal }),
    svgText(23, 215, "TLS 250 ms 场站实时同步", { size: 9.8, fill: C.ink }),
    svgText(23, 233, "5 分钟 LMP 协同竞价优化", { size: 9.8, fill: C.body }),
    svgText(23, 251, `92% 搭载率 · ${COMPANY.gridOsNdrPct}% NDR`, {
      size: 10.0,
      weight: 700,
      fill: C.teal,
    }),
  );

  parts.push(
    nodeBox(688, 176, 180, 96, {
      fill: C.surfaceRed,
      stroke: C.crimson,
      strokeWidth: 1.4,
      dash: "3,2.5",
    }),
    svgText(699, 196, "承销风控与现金缓冲", { size: 10.8, weight: 700, fill: C.crimson }),
    svgText(699, 215, `净现金缓冲：${fmtM(COMPANY.netCashM)}`, {
      size: 9.8,
      weight: 700,
      fill: C.ink,
    }),
    svgText(699, 233, "并网排队 2–3 季延后缓冲", { size: 9.8, fill: C.body }),
    svgText(699, 251, `Capex ${fmtM(capexFy26)} · 税及营运 ${fmtM(taxWcFy26)}`, {
      size: 9.4,
      fill: C.muted,
    }),
  );

  // ===========================================================================
  // 3. 交付母线 + 遥测返回走廊 (y = 276..334)
  // ===========================================================================
  parts.push(
    `<line x1="426" y1="276" x2="426" y2="304" stroke="${C.navy}" stroke-width="2.1" />`,
    `<line x1="168" y1="304" x2="736" y2="304" stroke="${C.navy}" stroke-width="2.1" />`,
    `<line x1="168" y1="304" x2="168" y2="328" stroke="${C.navy}" stroke-width="2.1" />`,
    arrowHead(168, 334, "down", C.navy, 6.5),
    `<line x1="440" y1="304" x2="440" y2="328" stroke="${C.navy}" stroke-width="2.1" />`,
    arrowHead(440, 334, "down", C.navy, 6.5),
    `<line x1="736" y1="304" x2="736" y2="328" stroke="${C.navy}" stroke-width="2.1" />`,
    arrowHead(736, 334, "down", C.navy, 6.5),
    `<rect x="657" y="299" width="10" height="10" fill="${C.canvas}" />`,
    `<polyline points="662,334 662,204 642,204" fill="none" stroke="${C.teal}" stroke-width="1.9" stroke-dasharray="5,3" />`,
    arrowHead(636, 204, "left", C.teal, 6),
    `<rect x="657" y="243" width="10" height="10" fill="${C.canvas}" />`,
    `<line x1="688" y1="248" x2="642" y2="248" stroke="${C.crimson}" stroke-width="1.7" stroke-dasharray="3,2.5" />`,
    arrowHead(636, 248, "left", C.crimson, 5.5),
    tagBox(238, 304, 88, 17, "92% 搭载率", {
      fill: C.canvas,
      stroke: C.teal,
      textColor: C.teal,
      fontSize: 9.2,
    }),
    tagBox(440, 304, 146, 17, "345 kV 升压并网互联", {
      fill: C.canvas,
      stroke: C.navy,
      textColor: C.navy,
      fontSize: 9.2,
    }),
    tagBox(736, 304, 108, 17, "7.4 年运维合约", {
      fill: C.canvas,
      stroke: C.slate,
      textColor: C.slate,
      fontSize: 9.2,
    }),
  );

  // ===========================================================================
  // 4. 第三层：三大商业与全球运营平台 (y = 334..462)
  // ===========================================================================
  parts.push(
    nodeBox(12, 334, 264, 128, {
      fill: C.surfaceTeal,
      stroke: C.teal,
      strokeWidth: 1.7,
      topBarColor: C.teal,
    }),
    svgText(24, 357, "GridOS 软件与遥测中枢", { size: 11.6, weight: 700, fill: C.teal }),
    svgText(
      24,
      376,
      `${fmtM(COMPANY.gridOsArrM)} ARR · ${fmtPct(segGridOs.grossMarginFy26e)} 毛利率`,
      {
        size: 10.3,
        weight: 700,
        fill: C.ink,
      },
    ),
    svgText(24, 394, `${COMPANY.gridOsNdrPct}% NDR · 新出货搭载率 92%`, {
      size: 10.0,
      fill: C.body,
    }),
    svgText(24, 412, "5 分钟 LMP 协同竞价与实时管控", { size: 10.0, fill: C.body }),
    svgText(24, 430, "收入由 FY24 $58M 扩至 FY28E $294M", { size: 9.9, fill: C.body }),
    svgText(24, 449, "以 12.9% 营收贡献 27.8% 毛利", { size: 9.8, weight: 700, fill: C.teal }),
  );

  parts.push(
    nodeBox(294, 334, 292, 128, {
      fill: C.canvas,
      stroke: C.navy,
      strokeWidth: 1.7,
      topBarColor: C.navy,
    }),
    svgText(306, 357, "全球公用事业场站与 7 大电网", { size: 11.6, weight: 700, fill: C.navy }),
    svgText(
      306,
      376,
      `${COMPANY.deployedSites} 座已投运场站 · ${fmtPct(COMPANY.availabilityPct)} 可用率`,
      { size: 10.3, weight: 700, fill: C.teal },
    ),
    svgText(
      306,
      394,
      `北美地区：${fmtM(regNa.revM)} (${fmtPct(regNa.sharePct, 0)}) · ${regNa.backlogGwh.toFixed(1)} GWh`,
      { size: 10.0, fill: C.ink },
    ),
    svgText(
      306,
      412,
      `欧洲及英国：${fmtM(regEu.revM)} (${fmtPct(regEu.sharePct, 0)}) · ${regEu.backlogGwh.toFixed(1)} GWh`,
      { size: 10.0, fill: C.body },
    ),
    svgText(
      306,
      430,
      `亚太及澳洲：${fmtM(regApac.revM)} (${fmtPct(regApac.sharePct, 0)}) · ${regApac.backlogGwh.toFixed(1)} GWh`,
      { size: 10.0, fill: C.body },
    ),
    svgText(306, 449, "ERCOT · CAISO · PJM · ENTSO-E · NG · NEM · JEPX", {
      size: 9.3,
      weight: 700,
      fill: C.muted,
    }),
  );

  parts.push(
    nodeBox(604, 334, 264, 128, {
      fill: C.surface,
      stroke: C.slate,
      strokeWidth: 1.6,
      topBarColor: C.slate,
    }),
    svgText(616, 357, "全生命周期运维与数字孪生", { size: 11.6, weight: 700, fill: C.slate }),
    svgText(616, 376, `${fmtM(segOm.fy26e)} FY26E · ${fmtPct(segOm.grossMarginFy26e)} 毛利率`, {
      size: 10.3,
      weight: 700,
      fill: C.ink,
    }),
    svgText(616, 394, "平均剩余多年度合同期 7.4 年", { size: 10.0, fill: C.body }),
    svgText(616, 412, "电芯健康数字孪生与质保跟踪", { size: 10.0, fill: C.body }),
    svgText(616, 430, `经常性收入合计：${fmtM(recFy26)} (${fmtPct(recSharePct)})`, {
      size: 10.0,
      weight: 700,
      fill: C.slate,
    }),
    svgText(616, 449, `FY28E 扩张至 ${fmtM(recFy28)} (${fmtPct(recShare28Pct)})`, {
      size: 9.8,
      fill: C.muted,
    }),
  );

  // ===========================================================================
  // 5. 第四层：FY26E 五阶段经济价值与自由现金流转化阶梯 (y = 498..602)
  // ===========================================================================
  parts.push(
    `<line x1="736" y1="462" x2="736" y2="492" stroke="${C.slate}" stroke-width="2.0" />`,
    arrowHead(736, 498, "down", C.slate, 6),
    tagBox(736, 480, 148, 17, "经常性现金流转化", {
      fill: C.surfaceBlue,
      stroke: C.slate,
      textColor: C.slate,
      fontSize: 9.2,
    }),
    svgText(14, 488, "FY26E 价值链与内生自由现金流转化阶梯（与表 1 及表 3 严格勾稽）", {
      size: 10.6,
      weight: 700,
      fill: C.navy,
    }),
  );

  interface TierCard {
    readonly x: number;
    readonly w: number;
    readonly badge: string;
    readonly title: string;
    readonly line1: string;
    readonly line2: string;
    readonly footer: string;
    readonly fill: string;
    readonly border: string;
    readonly accent: string;
  }

  const tierCards: readonly TierCard[] = [
    {
      x: 12,
      w: 158,
      badge: "01 · 在手订单",
      title: "签约需求支撑",
      line1: `$${COMPANY.backlogB.toFixed(1)}B (${COMPANY.backlogGwh.toFixed(1)} GWh)`,
      line2: `覆盖营收 ${backlogCoverX.toFixed(1)}x`,
      footer: `同比 +${COMPANY.backlogYoyPct.toFixed(0)}% · 7 大电网`,
      fill: C.surfaceBlue,
      border: C.navy,
      accent: C.navy,
    },
    {
      x: 184,
      w: 158,
      badge: "02 · 营业收入",
      title: "跨过十亿美元",
      line1: `${fmtM(revFy26)} (+${fmtPct(revYoyPct)})`,
      line2: `经常性占 ${fmtPct(recSharePct)}`,
      footer: `硬件 ${fmtM(hwFy26)} · 软件运维 ${fmtM(recFy26)}`,
      fill: C.surfaceBlue,
      border: C.slate,
      accent: C.slate,
    },
    {
      x: 356,
      w: 158,
      badge: "03 · 毛利润",
      title: "结构驱动扩张",
      line1: `${fmtM(gpFy26)} (${fmtPct(gmFy26Pct)})`,
      line2: `经常性占 ${fmtPct(recGpSharePct)}`,
      footer: "GridOS 82% 对比 LFP 27.5%",
      fill: C.surfaceTeal,
      border: C.teal,
      accent: C.teal,
    },
    {
      x: 528,
      w: 158,
      badge: "04 · EBITDA",
      title: "经营杠杆释放",
      line1: `${fmtM(ebitdaFy26)} (${fmtPct(ebitdaMgnFy26Pct)})`,
      line2: `同比 +${ebitdaLiftBps} bps`,
      footer: `研发及销管费用 ${fmtM(opexFy26)}`,
      fill: C.surface,
      border: C.ruleMid,
      accent: C.ink,
    },
    {
      x: 700,
      w: 168,
      badge: "05 · 自由现金流",
      title: "内生造血引擎",
      line1: `${fmtM(fcfFy26)} (${fmtPct(fcfMgnPct)})`,
      line2: `${fmtPct(fcfConvPct)} EBITDA 转化`,
      footer: `Capex ${fmtM(capexFy26)} · 税费 ${fmtM(taxWcFy26)}`,
      fill: C.surfaceTeal,
      border: C.teal,
      accent: C.teal,
    },
  ];

  for (let i = 0; i < tierCards.length; i += 1) {
    const c = tierCards[i];
    if (c === undefined) continue;
    parts.push(
      nodeBox(c.x, 498, c.w, 104, {
        fill: c.fill,
        stroke: c.border,
        strokeWidth: i === tierCards.length - 1 ? 1.8 : 1.4,
        topBarColor: c.accent,
      }),
      svgText(c.x + 9, 517, c.badge, { size: 9.4, weight: 700, fill: c.accent }),
      svgText(c.x + 9, 535, c.title, { size: 10.8, weight: 700, fill: C.ink }),
      `<line x1="${c.x + 9}" y1="543" x2="${c.x + c.w - 9}" y2="543" stroke="${C.ruleLight}" stroke-width="0.8" />`,
      svgText(c.x + 9, 560, c.line1, { size: 10.0, weight: 700, fill: C.body }),
      svgText(c.x + 9, 578, c.line2, { size: 10.2, weight: 700, fill: c.accent }),
      svgText(c.x + 9, 594, c.footer, { size: 8.8, fill: C.muted }),
    );
    if (i < tierCards.length - 1) {
      const next = tierCards[i + 1];
      if (next !== undefined) {
        const ax1 = c.x + c.w + 1;
        const ax2 = next.x - 1;
        const midY = 550;
        parts.push(
          `<line x1="${ax1}" y1="${midY}" x2="${ax2 - 4}" y2="${midY}" stroke="${C.amber}" stroke-width="1.8" />`,
          arrowHead(ax2, midY, "right", C.amber, 5.8),
        );
      }
    }
  }

  parts.push("</svg>");
  return parts.join("");
}

/** 纯 ES2024 UTF-8 编码器（零 DOM/Node 全局类型依赖）。 */
export function encodeUtf8(value: string): Uint8Array {
  const bytes: number[] = [];
  for (let i = 0; i < value.length; i += 1) {
    const code = value.codePointAt(i);
    if (code === undefined) continue;
    if (code > 0xffff) i += 1;
    if (code <= 0x7f) {
      bytes.push(code);
    } else if (code <= 0x7ff) {
      bytes.push(0xc0 | (code >> 6), 0x80 | (code & 0x3f));
    } else if (code <= 0xffff) {
      bytes.push(0xe0 | (code >> 12), 0x80 | ((code >> 6) & 0x3f), 0x80 | (code & 0x3f));
    } else {
      bytes.push(
        0xf0 | (code >> 18),
        0x80 | ((code >> 12) & 0x3f),
        0x80 | ((code >> 6) & 0x3f),
        0x80 | (code & 0x3f),
      );
    }
  }
  return Uint8Array.from(bytes);
}
