export const COMPANY = {
  name: "Vela Orbital",
  product: "Orbital Photonic Compute Fabric",
  kicker: "VELA ORBITAL · PHOTONIC KEYNOTE",
  domain: "velaorbital.io",
  date: "Q2 2026 Architecture & Unit Economics Briefing",
} as const;

export const HERO_KPIS = [
  {
    id: "cover-kpi-bw",
    value: "12.8 Tbps",
    label: "Laser Ring Capacity",
    accent: "teal",
  },
  {
    id: "cover-kpi-lat",
    value: "14 ms",
    label: "NY–London Optical RTT",
    accent: "cyan",
  },
  {
    id: "cover-kpi-eff",
    value: "0.38 pJ/bit",
    label: "Photonic Link Energy",
    accent: "amber",
    spanId: "cover-eff-span",
  },
] as const;

export const BANDWIDTH_TRAJECTORY = {
  categories: ["2024", "2025", "2026E", "2027E", "2028E", "2029E"] as const,
  forecastStart: 2,
  series: [
    {
      name: "Vela Optical",
      values: [1.4, 2.8, 5.2, 8.1, 10.6, 12.8] as const,
      color: "teal",
      lineStyle: "solid" as const,
    },
    {
      name: "Subsea Fiber",
      values: [2.2, 2.9, 3.6, 4.4, 5.2, 6.1] as const,
      color: "cyan",
      lineStyle: "solid" as const,
    },
    {
      name: "RF Satellite",
      values: [0.8, 1.1, 1.5, 2.0, 2.5, 3.0] as const,
      color: "muted",
      lineStyle: "dashed" as const,
    },
  ],
  hyperscaleThresholdTbps: 10,
} as const;

export const POWER_BUDGET_SLICES = [
  { label: "AI Compute", value: 22.7, color: "teal" },
  { label: "Optical Fabric", value: 11.3, color: "cyan" },
  { label: "Thermal", value: 4.6, color: "amber" },
  { label: "Avionics", value: 3.4, color: "violet" },
] as const;

/** Exact 100 MW solar-to-workload balance (81 MW compute + optical links, 19 MW thermal/aux). */
export const ENERGY_SANKEY = {
  stages: [
    {
      label: "Harvest",
      nodes: [{ id: "solar", label: "Solar Array", color: "amber" }],
    },
    {
      label: "Bus",
      nodes: [
        { id: "dc_bus", label: "HV DC Bus", color: "teal" },
        { id: "battery", label: "Eclipse Buffer", color: "cyan" },
        { id: "conv_loss", label: "DC Loss", color: "neutral" },
      ],
    },
    {
      label: "Subsystems",
      nodes: [
        { id: "ai_rack", label: "GPU Clusters", color: "teal" },
        { id: "opt_core", label: "Optical Mesh", color: "cyan" },
        { id: "radiator", label: "Radiators", color: "amber" },
        { id: "house", label: "Avionics", color: "slate" },
      ],
    },
    {
      label: "Delivered",
      nodes: [
        { id: "training", label: "Frontier Training", color: "teal" },
        { id: "inference", label: "Low-Lat Inference", color: "cyan" },
        { id: "interlink", label: "Laser Backhaul", color: "blueDeep" },
        { id: "rejected", label: "Heat & Aux", color: "neutral" },
      ],
    },
  ],
  links: [
    { source: "solar", target: "dc_bus", value: 82 },
    { source: "solar", target: "battery", value: 13 },
    { source: "solar", target: "conv_loss", value: 5 },
    { source: "dc_bus", target: "ai_rack", value: 54 },
    { source: "dc_bus", target: "opt_core", value: 18 },
    { source: "dc_bus", target: "radiator", value: 7 },
    { source: "dc_bus", target: "house", value: 3 },
    { source: "battery", target: "ai_rack", value: 5 },
    { source: "battery", target: "opt_core", value: 4 },
    { source: "battery", target: "radiator", value: 2 },
    { source: "battery", target: "house", value: 2 },
    { source: "ai_rack", target: "training", value: 38 },
    { source: "ai_rack", target: "inference", value: 21 },
    { source: "opt_core", target: "interlink", value: 22 },
    { source: "radiator", target: "rejected", value: 9 },
    { source: "house", target: "rejected", value: 5 },
    { source: "conv_loss", target: "rejected", value: 5 },
  ],
} as const;

/** Exact cost walk: 4.80 - 1.15 - 0.82 - 0.48 + 0.55 = 2.90 ($/GPU-hr). */
export const COST_BRIDGE_STEPS = [
  { kind: "total" as const, label: "Terrestrial", value: 4.8 },
  { kind: "delta" as const, label: "Orbital Solar", value: -1.15 },
  { kind: "delta" as const, label: "Zero Cooling", value: -0.82 },
  { kind: "delta" as const, label: "Optical Mesh", value: -0.48 },
  { kind: "delta" as const, label: "Launch CapEx", value: 0.55 },
  { kind: "total" as const, label: "Vela Orbital", value: 2.9 },
] as const;

export const CLUSTER_MATRIX_ROWS = [
  { metric: "Compute Cost", terrestrial: "$4.80/hr", vela: "$2.90/hr", delta: "-40%" },
  { metric: "Power Cost", terrestrial: "$0.08/kWh", vela: "$0.01/kWh", delta: "-88%" },
  { metric: "Cooling PUE", terrestrial: "1.38x", vela: "1.03x", delta: "-0.35x" },
  { metric: "Cooling Water", terrestrial: "1.8 L/kWh", vela: "0.0 L/kWh", delta: "-100%" },
  { metric: "NY–LON RTT", terrestrial: "67 ms", vela: "14 ms", delta: "-79%" },
  { metric: "Carbon Load", terrestrial: "310 g/kWh", vela: "0 g/kWh", delta: "-100%" },
] as const;

export const LATENCY_BENCHMARKS = [
  { label: "NY–London FinOps", low: 12, high: 18, midpoint: 14, color: "teal" },
  { label: "Multi-Region LLM Sync", low: 16, high: 26, midpoint: 20, color: "cyan" },
  { label: "Live Video Ingest", low: 19, high: 31, midpoint: 24, color: "cyan" },
  { label: "Tokyo–EU Replication", low: 28, high: 42, midpoint: 34, color: "violet" },
  { label: "Global Checkpoint", low: 36, high: 54, midpoint: 44, color: "amber" },
] as const;

export const DEPLOYMENT_MILESTONES = [
  {
    lead: "Q3 2026 · Orbital Ring Alpha — ",
    detail: "First 12 photonic nodes go live across the North Atlantic corridor at 12.8 Tbps.",
  },
  {
    lead: "Q1 2027 · Gen-2 Training Pods — ",
    detail: "42 MW solar compute clusters enter commercial SLA for multi-region LLM workloads.",
  },
  {
    lead: "Q4 2027 · Global Mesh Scale — ",
    detail:
      "48-node orbital constellation delivers sub-35 ms optical fabric across all continents.",
  },
] as const;

export const CONSTELLATION_SPECS = [
  { value: "48", label: "Orbital Nodes", accent: "teal" },
  { value: "3", label: "Orbital Shells", accent: "cyan" },
  { value: "99.99%", label: "Optical SLA", accent: "amber" },
] as const;
