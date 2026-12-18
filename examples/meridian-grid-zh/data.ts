export interface SegmentRow {
  readonly name: string;
  readonly group: "hardware" | "recurring";
  readonly fy24: number;
  readonly fy25: number;
  readonly fy26e: number;
  readonly fy27e: number;
  readonly fy28e: number;
  readonly grossMarginFy26e: number;
}

export interface AnnualFinancials {
  readonly categories: readonly string[];
  readonly forecastStart: number;
  readonly revenue: readonly number[];
  readonly hardwareSubtotal: readonly number[];
  readonly recurringSubtotal: readonly number[];
  readonly fcf: readonly number[];
  readonly grossProfit: readonly number[];
  readonly ebitda: readonly number[];
  readonly eps: readonly number[];
}

export interface PeerComp {
  readonly ticker: string;
  readonly company: string;
  readonly marketCapB: number;
  readonly evRevFy26e: number;
  readonly evEbitdaFy26e: number;
  readonly revGrowthFy26e: number;
  readonly ebitdaMarginFy26e: number;
  readonly recurringSharePct: number;
  readonly isSubject?: boolean;
}

export const COMPANY = {
  name: "子午电网系统",
  legalName: "子午电网系统股份有限公司",
  ticker: "NYSE: MGS",
  sector: "电力基础设施与电网软件",
  date: "2026年12月",
  memoId: "IC-2026-4Q-18",
  author: "北桥机构研究",
  analyst: "Michael Hu, CFA",
  contactEmail: "research@northbridge.example",
  contactUrl: "https://northbridge.example/research/mgs-fy26",
  spotPrice: 84.5,
  targetPrice12m: 118.0,
  targetUpsideDollar: 33.5,
  targetUpsidePct: 39.6,
  rating: "增持",
  dilutedSharesM: 44.0,
  marketCapM: 3718,
  netCashM: 185,
  enterpriseValueM: 3533,
  backlogGwh: 14.8,
  backlogB: 4.1,
  backlogYoyPct: 41.0,
  gridOsArrM: 146,
  gridOsNdrPct: 128,
  deployedSites: 142,
  availabilityPct: 99.4,
} as const;

export const ANNUAL = {
  categories: ["FY22", "FY23", "FY24", "FY25", "FY26E", "FY27E", "FY28E"],
  forecastStart: 4,
  revenue: [298, 440, 636, 864, 1130, 1425, 1750],
  hardwareSubtotal: [256, 374, 532, 708, 902, 1108, 1326],
  recurringSubtotal: [42, 66, 104, 156, 228, 317, 424],
  fcf: [-84, -42, 18, 68, 126, 205, 308],
  grossProfit: [72, 125, 204, 306, 432, 576, 742],
  ebitda: [-18, 19, 74, 142, 220, 314, 420],
  eps: [-1.14, -0.22, 0.82, 1.94, 3.15, 4.62, 6.38],
} as const satisfies AnnualFinancials;

export const SEGMENTS = [
  {
    name: "储能系统 (LFP)",
    group: "hardware",
    fy24: 384,
    fy25: 512,
    fy26e: 648,
    fy27e: 790,
    fy28e: 940,
    grossMarginFy26e: 27.5,
  },
  {
    name: "电力电子 (SiC)",
    group: "hardware",
    fy24: 148,
    fy25: 196,
    fy26e: 254,
    fy27e: 318,
    fy28e: 386,
    grossMarginFy26e: 35.8,
  },
  {
    name: "GridOS 软件与遥测",
    group: "recurring",
    fy24: 58,
    fy25: 94,
    fy26e: 146,
    fy27e: 212,
    fy28e: 294,
    grossMarginFy26e: 82.0,
  },
  {
    name: "全生命周期运维服务",
    group: "recurring",
    fy24: 46,
    fy25: 62,
    fy26e: 82,
    fy27e: 105,
    fy28e: 130,
    grossMarginFy26e: 52.4,
  },
] as const satisfies readonly SegmentRow[];

export type ScheduleLineFormat = "currency" | "currencyTotal" | "percent" | "eps";

export interface ScheduleLine {
  readonly label: string;
  readonly fy24: number;
  readonly fy25: number;
  readonly fy26e: number;
  readonly fy27e: number;
  readonly fy28e: number;
  readonly format: ScheduleLineFormat;
  readonly kind?: "section_total" | "subtotal" | "total";
  readonly indent?: number;
}

export function formatScheduleCell(value: number, format: ScheduleLineFormat): string {
  switch (format) {
    case "currency": {
      const formatted = Math.round(Math.abs(value)).toLocaleString("en-US");
      return value < 0 ? `(${formatted})` : formatted;
    }
    case "currencyTotal": {
      const formatted = Math.round(Math.abs(value)).toLocaleString("en-US");
      return value < 0 ? `($${formatted})` : `$${formatted}`;
    }
    case "percent":
      return `${value.toFixed(1)}%`;
    case "eps": {
      const formatted = Math.abs(value).toFixed(2);
      return value < 0 ? `($${formatted})` : `$${formatted}`;
    }
    default: {
      const exhaustive: never = format;
      throw new Error(`unexpected ScheduleLineFormat: ${String(exhaustive)}`);
    }
  }
}

export const SCHEDULE_LINES = [
  {
    label: "营业总收入 ($M)",
    fy24: 636,
    fy25: 864,
    fy26e: 1130,
    fy27e: 1425,
    fy28e: 1750,
    format: "currencyTotal",
    kind: "section_total",
  },
  {
    label: "营业成本",
    fy24: -432,
    fy25: -558,
    fy26e: -698,
    fy27e: -849,
    fy28e: -1008,
    format: "currency",
    indent: 8,
  },
  {
    label: "毛利润",
    fy24: 204,
    fy25: 306,
    fy26e: 432,
    fy27e: 576,
    fy28e: 742,
    format: "currencyTotal",
    kind: "subtotal",
  },
  {
    label: "毛利率 (%)",
    fy24: 32.1,
    fy25: 35.4,
    fy26e: 38.2,
    fy27e: 40.4,
    fy28e: 42.4,
    format: "percent",
    indent: 8,
  },
  {
    label: "研发与工程费用",
    fy24: -68,
    fy25: -86,
    fy26e: -112,
    fy27e: -136,
    fy28e: -164,
    format: "currency",
    indent: 8,
  },
  {
    label: "销售、管理与现场运维",
    fy24: -62,
    fy25: -78,
    fy26e: -100,
    fy27e: -126,
    fy28e: -158,
    format: "currency",
    indent: 8,
  },
  {
    label: "经调整 EBITDA",
    fy24: 74,
    fy25: 142,
    fy26e: 220,
    fy27e: 314,
    fy28e: 420,
    format: "currencyTotal",
    kind: "subtotal",
  },
  {
    label: "EBITDA 利润率 (%)",
    fy24: 11.6,
    fy25: 16.4,
    fy26e: 19.5,
    fy27e: 22.0,
    fy28e: 24.0,
    format: "percent",
    indent: 8,
  },
  {
    label: "资本开支 (Capex)",
    fy24: -49,
    fy25: -58,
    fy26e: -69,
    fy27e: -78,
    fy28e: -84,
    format: "currency",
    indent: 8,
  },
  {
    label: "自由现金流 (FCF)",
    fy24: 18,
    fy25: 68,
    fy26e: 126,
    fy27e: 205,
    fy28e: 308,
    format: "currencyTotal",
    kind: "subtotal",
  },
  {
    label: "Non-GAAP EPS ($/股)",
    fy24: 0.82,
    fy25: 1.94,
    fy26e: 3.15,
    fy27e: 4.62,
    fy28e: 6.38,
    format: "eps",
    kind: "total",
  },
] as const satisfies readonly ScheduleLine[];

export const SCENARIOS = {
  categories: ["FY24", "25Q2", "FY25", "26Q2", "FY26E", "FY27E", "FY28E"],
  forecastStart: 4,
  spotPrice: 84.5,
  series: [
    { name: "乐观", values: [54, 66, 78, 84.5, 118, 152, 186] },
    { name: "政策+", values: [54, null, 78, 84.5, 108, 131, 152] },
    { name: "基准", values: [54, 64, 78, 84.5, 104, 126, 148] },
    { name: "一致预期", values: [54, 62, 76, 84.5, 99, 115, null] },
    { name: "悲观", values: [54, 59, 68, 84.5, 79, 88, 96] },
  ],
} as const;

export const PEER_COMPS: readonly [PeerComp, ...PeerComp[]] = [
  {
    ticker: "MGS",
    company: "子午电网系统",
    marketCapB: 3.7,
    evRevFy26e: 3.1,
    evEbitdaFy26e: 16.1,
    revGrowthFy26e: 30.8,
    ebitdaMarginFy26e: 19.5,
    recurringSharePct: 20.2,
    isSubject: true,
  },
  {
    ticker: "FLNC",
    company: "顶峰储能科技 (Apex)",
    marketCapB: 4.8,
    evRevFy26e: 1.9,
    evEbitdaFy26e: 19.4,
    revGrowthFy26e: 21.5,
    ebitdaMarginFy26e: 9.8,
    recurringSharePct: 8.4,
  },
  {
    ticker: "STEMX",
    company: "伏特边缘控制 (VoltEdge)",
    marketCapB: 2.4,
    evRevFy26e: 2.8,
    evEbitdaFy26e: 21.2,
    revGrowthFy26e: 18.0,
    ebitdaMarginFy26e: 13.2,
    recurringSharePct: 26.5,
  },
  {
    ticker: "GFOR",
    company: "网铸电气 (GridForge)",
    marketCapB: 7.2,
    evRevFy26e: 3.6,
    evEbitdaFy26e: 18.8,
    revGrowthFy26e: 16.4,
    ebitdaMarginFy26e: 19.1,
    recurringSharePct: 14.0,
  },
  {
    ticker: "NPRT",
    company: "北峰逆变器 (NorthPeak)",
    marketCapB: 5.5,
    evRevFy26e: 2.5,
    evEbitdaFy26e: 15.2,
    revGrowthFy26e: 14.2,
    ebitdaMarginFy26e: 16.4,
    recurringSharePct: 11.2,
  },
  {
    ticker: "HELI",
    company: "赫利昂动力 (Helion)",
    marketCapB: 9.1,
    evRevFy26e: 4.1,
    evEbitdaFy26e: 22.6,
    revGrowthFy26e: 24.8,
    ebitdaMarginFy26e: 18.1,
    recurringSharePct: 19.8,
  },
];

export const PEER_MEDIAN = {
  marketCapB: 5.5,
  evRevFy26e: 2.8,
  evEbitdaFy26e: 19.4,
  revGrowthFy26e: 18.0,
  ebitdaMarginFy26e: 16.4,
  recurringSharePct: 14.0,
} as const;

export const THESIS_PILLARS = [
  {
    code: "01",
    lead: "构网型软件护城河：",
    body: "GridOS 在 FY26E 新增储能出货中的搭载率达 92%，推动经常性收入升至 $228M（占比 20.2%），净金额留存率 (NDR) 达 128%。",
    sub: [
      "小于 8 ms 的虚拟惯量响应，满足 ERCOT 与 ENTSO-E 并网规范",
      "多年期电力优化服务合同平均剩余期限达 7.4 年",
    ],
  },
  {
    code: "02",
    lead: "结构性利润率拐点：",
    body: "高毛利软件与 SiC 逆变器占比提升，推动 FY26E 毛利率扩张 +280 bps（由 35.4% 升至 38.2%），EBITDA 利润率提升 +303 bps。",
    sub: [
      "休斯敦与鹿特丹产线在 2026 年 Q3 产能利用率达 84%",
      "LFP 电芯价格传导条款锁定单 kWh 毛利额空间",
    ],
  },
  {
    code: "03",
    lead: "内生造血的现金流转化：",
    body: "经历 FY22–FY23 超级工厂资本开支高峰（-$84M / -$42M）后，FCF 于 FY24 转正，FY26E 预计达 $126M（同比 +85%）。",
  },
] as const;

export const KEY_RISKS = [
  {
    lead: "并网排队周期：",
    body: "输电选址与审批延迟可能使公用事业项目投运延后 2–3 个季度，推迟收入确认时点，但不改变在手订单经济性。",
  },
  {
    lead: "电芯供应集中度：",
    body: "前两大 LFP 电芯供应商占 FY26E 采购量的 64%；第三家本土供应商认证目标定于 2027 年 Q2 完成。",
  },
  {
    lead: "政策补贴持续性：",
    body: "基准假设认为现行本土化税收抵免于 FY29 后到期；若提前取消，公允价值将下调约 $18/股。",
  },
] as const;

export const REGIONAL_MIX_FY26E = [
  {
    region: "北美地区 (ERCOT / CAISO / PJM)",
    revM: 655,
    sharePct: 58.0,
    backlogGwh: 8.6,
    yoyPct: 34.2,
  },
  {
    region: "欧洲及英国 (ENTSO-E / National Grid)",
    revM: 328,
    sharePct: 29.0,
    backlogGwh: 4.3,
    yoyPct: 28.6,
  },
  {
    region: "亚太及澳洲 (NEM / JEPX)",
    revM: 147,
    sharePct: 13.0,
    backlogGwh: 1.9,
    yoyPct: 21.5,
  },
] as const;

export interface IsoMarketRow {
  readonly code: string;
  readonly label: string;
  readonly region: "na" | "eu" | "apac";
  readonly revM: number;
  readonly backlogGwh: number;
}

export const ISO_MARKETS_FY26E = [
  // 北美地区：$315M + $210M + $130M = $655M | 4.1 + 2.8 + 1.7 = 8.6 GWh
  { code: "ERCOT", label: "ERCOT (北美)", region: "na", revM: 315, backlogGwh: 4.1 },
  { code: "CAISO", label: "CAISO (北美)", region: "na", revM: 210, backlogGwh: 2.8 },
  { code: "PJM", label: "PJM (北美)", region: "na", revM: 130, backlogGwh: 1.7 },
  // 欧洲及英国：$198M + $130M = $328M | 2.6 + 1.7 = 4.3 GWh
  { code: "ENTSO-E", label: "ENTSO-E (欧洲)", region: "eu", revM: 198, backlogGwh: 2.6 },
  {
    code: "National Grid",
    label: "National Grid (英国)",
    region: "eu",
    revM: 130,
    backlogGwh: 1.7,
  },
  // 亚太及澳洲：$96M + $51M = $147M | 1.2 + 0.7 = 1.9 GWh
  { code: "NEM (澳洲)", label: "NEM (澳洲)", region: "apac", revM: 96, backlogGwh: 1.2 },
  { code: "JEPX (日本)", label: "JEPX (日本)", region: "apac", revM: 51, backlogGwh: 0.7 },
] as const satisfies readonly IsoMarketRow[];

export interface ValuationRange {
  readonly label: string;
  readonly shortLabel: string;
  readonly basis: string;
  readonly low: number;
  readonly high: number;
  readonly midpoint?: number;
  readonly tone: "muted" | "primary" | "forecast" | "target";
}

export interface AnnualCashFlowSplit {
  readonly operatingCashFlow: readonly number[];
  readonly capex: readonly number[];
}

export const ANNUAL_CASH_FLOW: AnnualCashFlowSplit = {
  // 严格加总等于 ANNUAL.fcf: [-84, -42, 18, 68, 126, 205, 308]
  operatingCashFlow: [-14, 24, 67, 126, 195, 283, 392],
  capex: [-70, -66, -49, -58, -69, -78, -84],
} as const;

const round1 = (n: number): number => Math.round(n * 10) / 10;
const impliedSharePrice = (evM: number): number =>
  round1((evM + COMPANY.netCashM) / COMPANY.dilutedSharesM);

export const FY26E_TAX_AND_WC_M = -25; // 调节 FY26E EBITDA ($220M) - 经营现金流 ($195M)

export const VALUATION_RANGES: readonly ValuationRange[] = [
  {
    label: "52周交易区间",
    shortLabel: "52周区间",
    basis: "近12个月现货区间",
    low: 52.0,
    high: 91.0,
    midpoint: 74.0,
    tone: "muted",
  },
  {
    label: "市场目标价区间",
    shortLabel: "一致目标价",
    basis: "一致预期 (FY27E $115)",
    low: 95.0,
    high: 130.0,
    midpoint: 115.0,
    tone: "primary",
  },
  {
    label: "EV / FY26E 营收",
    shortLabel: "EV/营收 26E",
    basis: "2.8x–4.1x (中值 3.5x)",
    low: impliedSharePrice(ANNUAL.revenue[4] * 2.8),
    high: impliedSharePrice(ANNUAL.revenue[4] * 4.1),
    midpoint: impliedSharePrice(ANNUAL.revenue[4] * 3.5),
    tone: "primary",
  },
  {
    label: "EV / FY26E EBITDA",
    shortLabel: "EBITDA 26E",
    basis: "16.0x–22.0x (中位 19.4x)",
    low: impliedSharePrice(ANNUAL.ebitda[4] * 16.0),
    high: impliedSharePrice(ANNUAL.ebitda[4] * 22.0),
    midpoint: impliedSharePrice(ANNUAL.ebitda[4] * PEER_MEDIAN.evEbitdaFy26e),
    tone: "primary",
  },
  {
    label: "EV / FY27E EBITDA",
    shortLabel: "EBITDA 27E",
    basis: "14.0x–19.0x (中值 16.5x)",
    low: impliedSharePrice(ANNUAL.ebitda[5] * 14.0),
    high: impliedSharePrice(ANNUAL.ebitda[5] * 19.0),
    midpoint: impliedSharePrice(ANNUAL.ebitda[5] * 16.5),
    tone: "primary",
  },
  {
    label: "DCF (10年无杠杆)",
    shortLabel: "DCF (10年)",
    basis: "9.5–11.0% WACC, 3.0% g",
    low: 98.0,
    high: 142.0,
    midpoint: 119.0,
    tone: "forecast",
  },
  {
    label: "分部加总估值 (SOTP)",
    shortLabel: "SOTP",
    basis: "硬件 2.2–3.0x + 经常性 11–15x",
    low: impliedSharePrice(ANNUAL.hardwareSubtotal[4] * 2.2 + ANNUAL.recurringSubtotal[4] * 11.0),
    high: impliedSharePrice(ANNUAL.hardwareSubtotal[4] * 3.0 + ANNUAL.recurringSubtotal[4] * 15.0),
    midpoint: impliedSharePrice(
      ANNUAL.hardwareSubtotal[4] * 2.6 + ANNUAL.recurringSubtotal[4] * 13.0,
    ),
    tone: "forecast",
  },
  {
    label: "12个月目标价",
    shortLabel: "12M 目标价",
    basis: "北桥机构承销基准",
    low: COMPANY.targetPrice12m,
    high: COMPANY.targetPrice12m,
    midpoint: COMPANY.targetPrice12m,
    tone: "target",
  },
] as const;

export const DISCLAIMER_TEXT =
  "虚构示例（Michael Hu, CFA）：子午电网系统（MGS）、北桥机构研究、可比公司及全部财务数据均为虚构，仅供演示参考，不构成任何证券的出售要约、认购邀请或投资建议。";
