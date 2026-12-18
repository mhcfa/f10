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
  name: "Meridian Grid Systems",
  legalName: "Meridian Grid Systems, Inc.",
  ticker: "NYSE: MGS",
  sector: "Power Infrastructure & Grid Software",
  date: "December 2026",
  memoId: "IC-2026-4Q-18",
  author: "Northbridge Institutional Research",
  analyst: "Michael Hu, CFA",
  contactEmail: "research@northbridge.example",
  contactUrl: "https://northbridge.example/research/mgs-fy26",
  spotPrice: 84.5,
  targetPrice12m: 118.0,
  targetUpsideDollar: 33.5,
  targetUpsidePct: 39.6,
  rating: "OVERWEIGHT",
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
    name: "Storage Systems (LFP)",
    group: "hardware",
    fy24: 384,
    fy25: 512,
    fy26e: 648,
    fy27e: 790,
    fy28e: 940,
    grossMarginFy26e: 27.5,
  },
  {
    name: "Power Electronics (SiC)",
    group: "hardware",
    fy24: 148,
    fy25: 196,
    fy26e: 254,
    fy27e: 318,
    fy28e: 386,
    grossMarginFy26e: 35.8,
  },
  {
    name: "GridOS Software & Telemetry",
    group: "recurring",
    fy24: 58,
    fy25: 94,
    fy26e: 146,
    fy27e: 212,
    fy28e: 294,
    grossMarginFy26e: 82.0,
  },
  {
    name: "Lifecycle O&M Services",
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
    label: "Total Revenue ($M)",
    fy24: 636,
    fy25: 864,
    fy26e: 1130,
    fy27e: 1425,
    fy28e: 1750,
    format: "currencyTotal",
    kind: "section_total",
  },
  {
    label: "Cost of Goods Sold",
    fy24: -432,
    fy25: -558,
    fy26e: -698,
    fy27e: -849,
    fy28e: -1008,
    format: "currency",
    indent: 8,
  },
  {
    label: "Gross Profit",
    fy24: 204,
    fy25: 306,
    fy26e: 432,
    fy27e: 576,
    fy28e: 742,
    format: "currencyTotal",
    kind: "subtotal",
  },
  {
    label: "Gross Margin (%)",
    fy24: 32.1,
    fy25: 35.4,
    fy26e: 38.2,
    fy27e: 40.4,
    fy28e: 42.4,
    format: "percent",
    indent: 8,
  },
  {
    label: "R&D Engineering",
    fy24: -68,
    fy25: -86,
    fy26e: -112,
    fy27e: -136,
    fy28e: -164,
    format: "currency",
    indent: 8,
  },
  {
    label: "SG&A & Field Ops",
    fy24: -62,
    fy25: -78,
    fy26e: -100,
    fy27e: -126,
    fy28e: -158,
    format: "currency",
    indent: 8,
  },
  {
    label: "Adjusted EBITDA",
    fy24: 74,
    fy25: 142,
    fy26e: 220,
    fy27e: 314,
    fy28e: 420,
    format: "currencyTotal",
    kind: "subtotal",
  },
  {
    label: "EBITDA Margin (%)",
    fy24: 11.6,
    fy25: 16.4,
    fy26e: 19.5,
    fy27e: 22.0,
    fy28e: 24.0,
    format: "percent",
    indent: 8,
  },
  {
    label: "Capital Expenditures",
    fy24: -49,
    fy25: -58,
    fy26e: -69,
    fy27e: -78,
    fy28e: -84,
    format: "currency",
    indent: 8,
  },
  {
    label: "Free Cash Flow",
    fy24: 18,
    fy25: 68,
    fy26e: 126,
    fy27e: 205,
    fy28e: 308,
    format: "currencyTotal",
    kind: "subtotal",
  },
  {
    label: "Non-GAAP EPS ($/sh)",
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
  categories: ["FY24", "Q2 25", "FY25", "Q2 26", "FY26E", "FY27E", "FY28E"],
  forecastStart: 4,
  spotPrice: 84.5,
  series: [
    { name: "Bull", values: [54, 66, 78, 84.5, 118, 152, 186] },
    { name: "Policy+", values: [54, null, 78, 84.5, 108, 131, 152] },
    { name: "Base", values: [54, 64, 78, 84.5, 104, 126, 148] },
    { name: "Street", values: [54, 62, 76, 84.5, 99, 115, null] },
    { name: "Bear", values: [54, 59, 68, 84.5, 79, 88, 96] },
  ],
} as const;

export const PEER_COMPS: readonly [PeerComp, ...PeerComp[]] = [
  {
    ticker: "MGS",
    company: "Meridian Grid Systems",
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
    company: "Apex Storage Corp.",
    marketCapB: 4.8,
    evRevFy26e: 1.9,
    evEbitdaFy26e: 19.4,
    revGrowthFy26e: 21.5,
    ebitdaMarginFy26e: 9.8,
    recurringSharePct: 8.4,
  },
  {
    ticker: "STEMX",
    company: "VoltEdge Controls",
    marketCapB: 2.4,
    evRevFy26e: 2.8,
    evEbitdaFy26e: 21.2,
    revGrowthFy26e: 18.0,
    ebitdaMarginFy26e: 13.2,
    recurringSharePct: 26.5,
  },
  {
    ticker: "GFOR",
    company: "GridForge Electric",
    marketCapB: 7.2,
    evRevFy26e: 3.6,
    evEbitdaFy26e: 18.8,
    revGrowthFy26e: 16.4,
    ebitdaMarginFy26e: 19.1,
    recurringSharePct: 14.0,
  },
  {
    ticker: "NPRT",
    company: "NorthPeak Inverters",
    marketCapB: 5.5,
    evRevFy26e: 2.5,
    evEbitdaFy26e: 15.2,
    revGrowthFy26e: 14.2,
    ebitdaMarginFy26e: 16.4,
    recurringSharePct: 11.2,
  },
  {
    ticker: "HELI",
    company: "Helion Power Systems",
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
    lead: "Grid-forming software moat:",
    body: "GridOS attaches to 92% of new FY 2026E storage shipments, lifting recurring revenue to $228M (20.2% mix) at 128% net dollar retention.",
    sub: [
      "Sub-8 ms synthetic inertia response meets ERCOT & ENTSO-E rules",
      "Multi-year optimization contracts average 7.4-year remaining duration",
    ],
  },
  {
    code: "02",
    lead: "Structural margin inflection:",
    body: "High-margin software and SiC inverter mix drive +280 bps gross margin expansion in FY 2026E (35.4% to 38.2%) and +303 bps EBITDA leverage.",
    sub: [
      "Houston & Rotterdam lines reached 84% utilization in Q3 2026",
      "LFP cell pass-through clauses insulate unit gross dollars per kWh",
    ],
  },
  {
    code: "03",
    lead: "Self-funded FCF conversion:",
    body: "Following peak gigafactory capex in FY 2022–FY 2023 (-$84M / -$42M), FCF inflected positive in FY 2024 and reaches $126M in FY 2026E (+85% YoY).",
  },
] as const;

export const KEY_RISKS = [
  {
    lead: "Interconnection queues:",
    body: "Transmission siting delays can defer utility commissioning by 2–3 quarters, pushing revenue recognition without altering backlog economics.",
  },
  {
    lead: "Cell supply concentration:",
    body: "Top two LFP suppliers represent 64% of FY 2026E cell volume; third domestic qualification targeted for Q2 2027.",
  },
  {
    lead: "Policy credit durability:",
    body: "Base underwriting assumes current domestic-content incentives expire post-FY 2029; accelerated repeal reduces fair value by ~$18/sh.",
  },
] as const;

export const REGIONAL_MIX_FY26E = [
  {
    region: "North America (ERCOT / CAISO / PJM)",
    revM: 655,
    sharePct: 58.0,
    backlogGwh: 8.6,
    yoyPct: 34.2,
  },
  {
    region: "Europe & UK (ENTSO-E / National Grid)",
    revM: 328,
    sharePct: 29.0,
    backlogGwh: 4.3,
    yoyPct: 28.6,
  },
  {
    region: "APAC & Australia (NEM / JEPX)",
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
  // North America: $315M + $210M + $130M = $655M | 4.1 + 2.8 + 1.7 = 8.6 GWh
  { code: "ERCOT", label: "ERCOT (Texas)", region: "na", revM: 315, backlogGwh: 4.1 },
  { code: "CAISO", label: "CAISO (Calif.)", region: "na", revM: 210, backlogGwh: 2.8 },
  { code: "PJM", label: "PJM (Mid-Atl.)", region: "na", revM: 130, backlogGwh: 1.7 },
  // Europe & UK: $198M + $130M = $328M | 2.6 + 1.7 = 4.3 GWh
  { code: "ENTSO-E", label: "ENTSO-E (EU)", region: "eu", revM: 198, backlogGwh: 2.6 },
  { code: "National Grid", label: "National Grid (UK)", region: "eu", revM: 130, backlogGwh: 1.7 },
  // APAC & Australia: $96M + $51M = $147M | 1.2 + 0.7 = 1.9 GWh
  { code: "NEM (AU)", label: "NEM (Australia)", region: "apac", revM: 96, backlogGwh: 1.2 },
  { code: "JEPX (JP)", label: "JEPX (Japan)", region: "apac", revM: 51, backlogGwh: 0.7 },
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
  // Sums strictly to ANNUAL.fcf: [-84, -42, 18, 68, 126, 205, 308]
  operatingCashFlow: [-14, 24, 67, 126, 195, 283, 392],
  capex: [-70, -66, -49, -58, -69, -78, -84],
} as const;

const round1 = (n: number): number => Math.round(n * 10) / 10;
const impliedSharePrice = (evM: number): number =>
  round1((evM + COMPANY.netCashM) / COMPANY.dilutedSharesM);

export const FY26E_TAX_AND_WC_M = -25; // Reconciles FY26E EBITDA ($220M) - OCF ($195M)

export const VALUATION_RANGES: readonly ValuationRange[] = [
  {
    label: "52-Week Trading",
    shortLabel: "52W Range",
    basis: "LTM spot range",
    low: 52.0,
    high: 91.0,
    midpoint: 74.0,
    tone: "muted",
  },
  {
    label: "Street Targets",
    shortLabel: "Street PT",
    basis: "Consensus (FY27E $115)",
    low: 95.0,
    high: 130.0,
    midpoint: 115.0,
    tone: "primary",
  },
  {
    label: "EV / FY26E Rev",
    shortLabel: "EV/Rev 26E",
    basis: "2.8x–4.1x (mid 3.5x)",
    low: impliedSharePrice(ANNUAL.revenue[4] * 2.8),
    high: impliedSharePrice(ANNUAL.revenue[4] * 4.1),
    midpoint: impliedSharePrice(ANNUAL.revenue[4] * 3.5),
    tone: "primary",
  },
  {
    label: "EV / FY26E EBITDA",
    shortLabel: "EBITDA 26E",
    basis: "16.0x–22.0x (med 19.4x)",
    low: impliedSharePrice(ANNUAL.ebitda[4] * 16.0),
    high: impliedSharePrice(ANNUAL.ebitda[4] * 22.0),
    midpoint: impliedSharePrice(ANNUAL.ebitda[4] * PEER_MEDIAN.evEbitdaFy26e),
    tone: "primary",
  },
  {
    label: "EV / FY27E EBITDA",
    shortLabel: "EBITDA 27E",
    basis: "14.0x–19.0x (mid 16.5x)",
    low: impliedSharePrice(ANNUAL.ebitda[5] * 14.0),
    high: impliedSharePrice(ANNUAL.ebitda[5] * 19.0),
    midpoint: impliedSharePrice(ANNUAL.ebitda[5] * 16.5),
    tone: "primary",
  },
  {
    label: "DCF (10Y Unlev.)",
    shortLabel: "DCF (10Y)",
    basis: "9.5–11.0% WACC, 3.0% g",
    low: 98.0,
    high: 142.0,
    midpoint: 119.0,
    tone: "forecast",
  },
  {
    label: "Sum-of-the-Parts",
    shortLabel: "SOTP",
    basis: "HW 2.2–3.0x + Rec 11–15x",
    low: impliedSharePrice(ANNUAL.hardwareSubtotal[4] * 2.2 + ANNUAL.recurringSubtotal[4] * 11.0),
    high: impliedSharePrice(ANNUAL.hardwareSubtotal[4] * 3.0 + ANNUAL.recurringSubtotal[4] * 15.0),
    midpoint: impliedSharePrice(
      ANNUAL.hardwareSubtotal[4] * 2.6 + ANNUAL.recurringSubtotal[4] * 13.0,
    ),
    tone: "forecast",
  },
  {
    label: "12M Target Price",
    shortLabel: "12M Target",
    basis: "Northbridge underwriting",
    low: COMPANY.targetPrice12m,
    high: COMPANY.targetPrice12m,
    midpoint: COMPANY.targetPrice12m,
    tone: "target",
  },
] as const;

export const DISCLAIMER_TEXT =
  "Illustrative example authored by Michael Hu, CFA: Meridian Grid Systems (MGS), Northbridge Institutional Research, all peer companies, and all financial figures are entirely fictional. Prepared solely as a sample document; does not constitute an offer to sell, solicitation of an offer to buy, or investment advice.";
