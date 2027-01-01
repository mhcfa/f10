export type SourceColorToken = "solar" | "wind" | "hydro" | "nuclear" | "storage" | "geothermal";

export interface CleanSourceDatum {
  readonly label: string;
  readonly color: SourceColorToken;
  readonly twh2024: number | null;
  readonly twh2030: number;
  readonly lcoeUsdMwh: number;
  readonly cagrPct: number;
}

export const OUTLOOK = {
  brand: "SOLSTICE ENERGY",
  kicker: "SOLSTICE ENERGY · GLOBAL POWER OUTLOOK 2024–2030",
  sourceNote: "Illustrative editorial outlook · Solstice Energy Research",
} as const;

export const COVER_KPIS = [
  { value: "21.8k", label: "2030E CLEAN TWH", accent: "solar" as const },
  { value: "53%", label: "SOLAR + WIND SHARE", accent: "wind" as const },
  { value: "$1.19T", label: "ANNUAL CLEAN CAPEX", accent: "storage" as const },
] as const;

/**
 * Single source of truth for Act I clean generation across Slides 2–5.
 * Exact label strings pair across `timelineBars` (2024) -> `timelineBars` (2030E)
 * -> `donut` -> `bubble` via unified `SingleItem(label)` semantic keys.
 */
export const CLEAN_SOURCES_2024: readonly {
  readonly label: string;
  readonly value: number;
  readonly color: SourceColorToken;
}[] = [
  { label: "Hydro", value: 4350, color: "hydro" },
  { label: "Nuclear", value: 2720, color: "nuclear" },
  { label: "Wind", value: 2480, color: "wind" },
  { label: "Solar", value: 2140, color: "solar" },
  { label: "Storage", value: 420, color: "storage" },
];

export const CLEAN_SOURCES_2030: readonly CleanSourceDatum[] = [
  { label: "Solar", color: "solar", twh2024: 2140, twh2030: 6850, lcoeUsdMwh: 28, cagrPct: 21.4 },
  { label: "Wind", color: "wind", twh2024: 2480, twh2030: 4720, lcoeUsdMwh: 38, cagrPct: 11.3 },
  { label: "Hydro", color: "hydro", twh2024: 4350, twh2030: 4580, lcoeUsdMwh: 54, cagrPct: 0.9 },
  {
    label: "Nuclear",
    color: "nuclear",
    twh2024: 2720,
    twh2030: 3040,
    lcoeUsdMwh: 88,
    cagrPct: 1.9,
  },
  {
    label: "Storage",
    color: "storage",
    twh2024: 420,
    twh2030: 1960,
    lcoeUsdMwh: 64,
    cagrPct: 29.3,
  },
  {
    label: "Geothermal",
    color: "geothermal",
    twh2024: null,
    twh2030: 680,
    lcoeUsdMwh: 74,
    cagrPct: 16.5,
  },
];

export const TOTAL_TWH_2024 = 12_110;
export const TOTAL_TWH_2030 = 21_830;

/**
 * Single source of truth for Act II regional annual clean capex ($B/yr, 2024 -> 2030E) across
 * Slides 6–10. Exact region labels pair 1-to-N (`timelineBars` -> `stackedTimelineBars`,
 * `donut` -> `groupedBars`) and N-to-1 (`stackedTimelineBars` -> `donut`) via Pass 2 Axis 1
 * split/merge, while `(region, source)` pairs match 1:1 across `groupedBars` -> `groupedTreemap`.
 */
export const CAPEX_REGIONS = ["Americas", "Europe", "APAC"] as const;

export const CAPEX_REGION_COLORS: readonly SourceColorToken[] = ["storage", "wind", "solar"];

export const CAPEX_TOTALS_2024 = [180, 210, 330] as const;
export const TOTAL_CAPEX_2024 = 720;

export const CAPEX_SERIES: readonly {
  readonly name: string;
  readonly color: SourceColorToken;
  readonly values: readonly [number, number, number];
}[] = [
  { name: "Solar", color: "solar", values: [140, 130, 290] },
  { name: "Wind", color: "wind", values: [105, 145, 155] },
  { name: "Storage", color: "storage", values: [65, 65, 95] },
];

export const CAPEX_REGION_TOTALS = [310, 340, 540] as const;
export const TOTAL_CAPEX_2030 = 1190;
