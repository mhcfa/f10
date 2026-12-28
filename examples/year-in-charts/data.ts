/**
 * Cohesive synthetic 2026 research dataset for the Cairn Global Institute chartbook.
 * Values are authored to illustrate macroeconomic, technology, energy, and labor
 * relationships cleanly across f10's editorial chart presets.
 */

export interface AiValueMechanismItem {
  readonly label: string;
  readonly value: number;
}

export interface AiValueMechanismGroup {
  readonly label: string;
  readonly color: string;
  readonly shareOfTotalPct: number;
  readonly items: readonly AiValueMechanismItem[];
}

// Spread 1: Columnar Marimekko (groupedTreemap tiling: "columns")
export const AI_VALUE_AT_STAKE: readonly AiValueMechanismGroup[] = [
  {
    label: "Company efficiency",
    color: "royalNavy",
    shareOfTotalPct: 39,
    items: [
      { label: "Automate cognitive\nwork", value: 13 },
      { label: "Automate physical\nwork", value: 4 },
      { label: "Optimize capital", value: 2 },
      { label: "Reduce waste & losses", value: 2 },
    ],
  },
  {
    label: "Customer proposition",
    color: "cerulean",
    shareOfTotalPct: 44,
    items: [
      { label: "Enhance\naffordability", value: 9 },
      { label: "Develop new\nofferings", value: 8 },
      { label: "Increase\ncustomization", value: 5 },
      { label: "Improve reliability", value: 2 },
    ],
  },
  {
    label: "Ecosystem shifts",
    color: "cobalt",
    shareOfTotalPct: 17,
    items: [
      { label: "Improve market\ntransparency", value: 5 },
      { label: "Disintermediate\nvalue chains", value: 4 },
    ],
  },
];

// Spread 2: Smooth focus-vs-context revenue trajectories (multiScenarioLines)
export const ARENA_YEARS = ["2019", "2020", "2021", "2022", "2023", "2024", "2025", "2026E"];

export const ARENA_TRAJECTORIES = {
  aiCompute: [100, 118, 152, null, 258, 342, 438, 535] as readonly (number | null)[],
  gridElectrification: [100, 108, 126, 149, 174, 202, 232, 266] as readonly (number | null)[],
  industrialSoftware: [100, 104, 117, 129, 141, 154, 168, 182] as readonly (number | null)[],
  nonArenaPeers: [100, 96, 106, 111, 114, 118, 121, 125] as readonly (number | null)[],
};

// Spread 3: Global household net-worth growth decomposition (stackedTimelineBars)
export const WEALTH_DECOMPOSITION = {
  categories: ["2000–14\nPre-QE norm", "2015–20\nLow-rate cycle", "2021–25E\nPaper-gain surge"],
  totals: ["+5.4%", "+6.1%", "+7.3%"],
  series: [
    {
      name: "New real investment",
      color: "royalNavy",
      values: [1.9, 1.8, 1.5],
      valueLabels: ["+1.9\n(+35%)", "+1.8\n(+30%)", "+1.5\n(+20%)"],
    },
    {
      name: "Asset prices with inflation",
      color: "teal",
      values: [2.1, 2.2, 3.0],
      valueLabels: ["+2.1\n(+39%)", "+2.2\n(+36%)", "+3.0\n(+41%)"],
    },
    {
      name: "Paper valuation gains",
      color: "cobalt",
      values: [1.6, 2.3, 4.3],
      valueLabels: ["+1.6\n(+30%)", "+2.3\n(+38%)", "+4.3\n(+59%)"],
    },
    {
      name: "Net cross-border borrowing",
      color: "cerulean",
      values: [-0.2, -0.2, -1.5],
      valueLabels: [null, null, "-1.5\n(-20%)"],
    },
  ],
} as const;

// Spread 4: Gross vs. Net productive investment by economy (paired horizontalBars)
export const INVESTMENT_BY_ECONOMY = {
  economies: ["China", "United States", "EU-27", "India", "Japan", "South Korea", "United Kingdom"],
  grossTrillion: [5.9, 5.1, 3.1, 1.2, 0.9, 0.7, 0.6],
  netTrillion: [4.4, 1.1, 0.7, 0.8, 0.1, 0.2, 0.2],
} as const;

// Spread 5: 10-year real equity return sensitivity (footballField dumbbell + diverging)
export interface ReturnSensitivityRow {
  readonly label: string;
  readonly low: number;
  readonly midpoint: number;
  readonly high: number;
}

export const RETURN_SENSITIVITY: readonly ReturnSensitivityRow[] = [
  { label: "Productivity\nacceleration", low: 5.4, midpoint: 7.8, high: 10.6 },
  { label: "Balanced\ngrowth baseline", low: 3.8, midpoint: 5.6, high: 7.4 },
  { label: "Gradual fiscal\ndeleveraging", low: 2.2, midpoint: 4.1, high: 5.8 },
  { label: "AI capex\noverbuild", low: 0.4, midpoint: 2.9, high: 5.2 },
  { label: "Persistent\ninflation", low: -0.8, midpoint: 1.8, high: 4.1 },
  { label: "Valuation reset &\ntrade shock", low: -2.4, midpoint: 0.6, high: 2.8 },
];

// Spread 6: Import ramp-up factor (log10 X) vs. supplier concentration (bubble + nested legend)
export interface RampUpBubblePoint {
  readonly x: number;
  readonly y: number;
  readonly size: number;
  readonly label?: string;
}

export const RAMP_UP_CLUSTERS: readonly {
  readonly name: string;
  readonly color: string;
  readonly points: readonly RampUpBubblePoint[];
}[] = [
  {
    name: "Electronics & compute",
    color: "cobalt",
    points: [
      { x: 1.5, y: 42, size: 58, label: "Semiconductors" },
      { x: 2.3, y: 52, size: 44, label: "Power\ntransformers" },
      { x: 3.1, y: 57, size: 84, label: "Batteries &\ncells" },
      { x: 6.4, y: 74, size: 112, label: "Communications\nequipment" },
      { x: 13.5, y: 82, size: 195, label: "Laptops, PCs\nand servers" },
    ],
  },
  {
    name: "Chemicals & healthcare",
    color: "coral",
    points: [
      { x: 1.25, y: 31, size: 46, label: "Petrochemicals" },
      { x: 4.8, y: 69, size: 96, label: "Active pharma\ningredients" },
      { x: 3.4, y: 65, size: 42, label: "Diagnostics" },
    ],
  },
  {
    name: "Metals & industrial",
    color: "teal",
    points: [
      { x: 0.72, y: 26, size: 42, label: "Steel & iron" },
      { x: 7.8, y: 64, size: 78, label: "Nonferrous\nrefining" },
      { x: 11.2, y: 53, size: 62, label: "Solar wafers &\npolysilicon" },
    ],
  },
  {
    name: "Apparel & consumer",
    color: "plum",
    points: [
      { x: 8.6, y: 88, size: 82, label: "Cut-and-sew\napparel" },
      { x: 17.5, y: 92, size: 34, label: "Footwear" },
      { x: 15.0, y: 71, size: 48, label: "Consumer\ngoods" },
    ],
  },
];

// Spread 7: Learning curves across cumulative deployment (log-log smooth xyLines)
export const LEARNING_CURVES = {
  aiInference: [
    { x: 1, y: 100 },
    { x: 4, y: 62 },
    { x: 16, y: 24 },
    { x: 70, y: 5.8 },
    { x: 320, y: 1.9 },
    { x: 1400, y: 0.85 },
  ],
  lfpBatteries: [
    { x: 1, y: 100 },
    { x: 5, y: 74 },
    { x: 25, y: 36 },
    { x: 120, y: 16.5 },
    { x: 480, y: 9.8 },
    { x: 1400, y: 7.0 },
  ],
  utilitySolar: [
    { x: 1.6, y: 96 },
    { x: 10, y: 54 },
    { x: 55, y: 27 },
    { x: 300, y: 15.2 },
    { x: 1400, y: 10.6 },
  ],
  gasTurbines: [
    { x: 2.2, y: 94 },
    { x: 15, y: 84 },
    { x: 90, y: 76 },
    { x: 450, y: 70 },
    { x: 1400, y: 67 },
  ],
} as const;

// Spread 8: US occupational transitions per year (timelineBars + highlights + lineOverlay)
export const OCCUPATIONAL_TRANSITIONS = {
  categories: [
    "2010–12",
    "2013–15",
    "2016–18",
    "2019–21\nCOVID",
    "2022–24",
    "2026–30E\nAI ramp",
    "2031–35E\nSteady",
  ],
  annualThousand: [210, 265, 255, 788, 130, 770, 690],
  retrainingSharePct: [1.6, 1.8, 1.9, 2.9, 2.0, 4.1, 4.5],
} as const;

// Spread 9: US net job creation walk, 2025–35E (varianceBridge)
export interface WorkforceBridgeStep {
  readonly label: string;
  readonly kind: "total" | "delta";
  readonly value: number;
  readonly color?: string;
  readonly valueLabel?: string;
}

export const WORKFORCE_BRIDGE: readonly WorkforceBridgeStep[] = [
  { label: "2025 US\nworkforce", kind: "total", value: 162.0, valueLabel: "162.0M" },
  {
    label: "Automation\ndisplacement",
    kind: "delta",
    value: -14.8,
    color: "coral",
    valueLabel: "-14.8M\n(-9%)",
  },
  {
    label: "AI-native &\nSTEM roles",
    kind: "delta",
    value: 9.6,
    color: "cobalt",
    valueLabel: "+9.6M\n(+6%)",
  },
  {
    label: "Healthcare &\ncare economy",
    kind: "delta",
    value: 7.4,
    color: "teal",
    valueLabel: "+7.4M\n(+5%)",
  },
  {
    label: "Grid, build &\nservices",
    kind: "delta",
    value: 4.3,
    color: "cerulean",
    valueLabel: "+4.3M\n(+3%)",
  },
  {
    label: "2035E US\nworkforce",
    kind: "total",
    value: 168.5,
    color: "royalNavy",
    valueLabel: "168.5M\n(+4% net)",
  },
];
