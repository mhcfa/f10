import {
  assetFile,
  box,
  bridgeDelta,
  bridgeTotal,
  builtDocument,
  bus,
  busBranch,
  callout,
  categoryBand,
  chart,
  connectorLabel,
  corridorRoute,
  diagram,
  document,
  donut,
  edge,
  exhibit,
  flex,
  footballField,
  footballFieldRange,
  fr,
  growthArrow,
  hRule,
  image,
  layer,
  layerItem,
  linearGradient,
  lineSeries,
  list,
  multiScenarioLines,
  page,
  pageNumber,
  pieSlice,
  port,
  ratioBend,
  referenceLine,
  row,
  sankey,
  sankeyLink,
  sankeyNode,
  sankeyStage,
  span,
  spring,
  squareMarker,
  stack,
  strong,
  table,
  tableCell,
  tableColumn,
  tableHeaderRow,
  tableRow,
  text,
  totalPages,
  varianceBridge,
} from "f10-engine";
import type { BuiltDocument, NodeSpec } from "f10-engine";
import {
  BANDWIDTH_TRAJECTORY,
  CLUSTER_MATRIX_ROWS,
  COMPANY,
  CONSTELLATION_SPECS,
  COST_BRIDGE_STEPS,
  DEPLOYMENT_MILESTONES,
  ENERGY_SANKEY,
  HERO_KPIS,
  LATENCY_BENCHMARKS,
  POWER_BUDGET_SLICES,
} from "./data.ts";
import { obsidian, paperLight } from "./themes.ts";

const PAGE_W = 960;
const PAGE_H = 540;

function slideChrome(opts: {
  readonly theme: "obsidian" | "paperLight";
  readonly headerId: string;
  readonly kicker: string;
  readonly title: string;
  readonly slideNum: string;
  readonly body: NodeSpec;
}): NodeSpec {
  const isDark = opts.theme === "obsidian";
  const markKey = isDark ? "markDark" : "markLight";
  const ruleColor = isDark ? "border" : "border";

  return box(
    {
      padding: [24, 36, 20, 36],
      align: "stretch",
      valign: "stretch",
    },
    stack({ gap: 14, align: "stretch" }, [
      stack({ id: opts.headerId, gap: 8, align: "stretch" }, [
        row({ gap: 16, valign: "end" }, [
          flex(
            1,
            stack({ gap: 3, align: "stretch" }, [
              text("kicker", opts.kicker),
              text("slideTitle", opts.title),
            ]),
          ),
          row({ gap: 8, valign: "center" }, [
            box({ width: 20, height: 20 }, image(markKey, { fit: "contain" })),
            text("footer", `${opts.slideNum} / 06`),
          ]),
        ]),
        hRule({ weight: 0.75, color: ruleColor }),
      ]),
      flex(1, opts.body),
      row({ gap: 12, valign: "center" }, [
        text("footer", COMPANY.kicker),
        spring(),
        text("footer", ["SLIDE ", pageNumber(), " OF ", totalPages()]),
      ]),
    ]),
  );
}

function diagramPill(label: string, accent: "teal" | "cyan" | "amber"): NodeSpec {
  const fillByAccent = {
    teal: "tealDeep",
    cyan: "cyanDeep",
    amber: "amberDeep",
  } as const;
  return box(
    {
      padding: [3, 7],
      fill: fillByAccent[accent],
      stroke: { weight: 0.9, color: accent },
      radius: 4,
    },
    text("diagPill", label),
  );
}

function gatewayCard(anchor: string, title: string, meta: string): NodeSpec {
  return box(
    {
      anchor,
      padding: [11, 14],
      fill: "cardRaised",
      stroke: { weight: 1, color: "borderStrong" },
      radius: 8,
      align: "stretch",
    },
    stack({ gap: 3, align: "stretch" }, [
      text("diagTitle", title),
      text("diagMeta", meta, { color: "teal" }),
    ]),
  );
}

function podCard(
  anchor: string,
  title: string,
  meta: string,
  accent: "teal" | "cyan" | "amber",
): NodeSpec {
  return box(
    {
      anchor,
      padding: [12, 14],
      fill: "cardRaised",
      stroke: { weight: 1.1, color: accent },
      radius: 8,
      align: "stretch",
    },
    stack({ gap: 3, align: "stretch" }, [
      text("diagTitle", title),
      text("diagMeta", meta, { color: accent }),
    ]),
  );
}

// ── Slide 1: Cover (Obsidian) ──────────────────────────────────────────────────
const coverPage = page(
  {
    id: "cover",
    theme: "obsidian",
    fill: linearGradient({
      start: { x: 0, y: 0 },
      end: { x: 1, y: 1 },
      stops: [
        { offset: 0, color: "#060912" },
        { offset: 0.55, color: "#091020" },
        { offset: 1, color: "#0D182D" },
      ],
    }),
    bookmark: "Cover — Vela Orbital",
  },
  layer([
    layerItem(
      { align: "end", valign: "center", inset: [18, 24, 18, 0] },
      box({ width: 410, height: 410 }, image("constellation", { id: "cover-art", fit: "contain" })),
    ),
    layerItem(
      { align: "start", valign: "stretch", inset: [56, 444, 34, 44] },
      stack({ gap: 20, align: "stretch" }, [
        row({ gap: 10, valign: "center" }, [
          box({ width: 26, height: 26 }, image("markDark", { id: "cover-mark", fit: "contain" })),
          text("kicker", "VELA ORBITAL · SERIES C KEYNOTE", { id: "cover-brand" }),
        ]),
        stack({ id: "cover-title", gap: 12, align: "stretch" }, [
          text("coverTitle", "Orbital Photonic\nCompute Fabric"),
          text(
            "coverSubtitle",
            "Zero-cooling AI clusters interconnected by 12.8 Tbps free-space laser rings in low Earth orbit.",
          ),
        ]),
        box({ width: 170 }, hRule({ id: "cover-rule", weight: 2.2, color: "teal" })),
        spring(),
        row(
          { gap: 12, valign: "stretch" },
          HERO_KPIS.map((kpi) =>
            flex(
              1,
              box(
                {
                  id: kpi.id,
                  padding: [13, 14],
                  fill: "card",
                  stroke: { weight: 1, color: "borderStrong" },
                  radius: 8,
                  align: "stretch",
                },
                stack({ gap: 5, align: "stretch" }, [
                  text(
                    "kpiValue",
                    "spanId" in kpi
                      ? [span({ id: kpi.spanId, color: kpi.accent }, kpi.value)]
                      : kpi.value,
                    { color: kpi.accent },
                  ),
                  text("kpiLabel", kpi.label),
                ]),
              ),
            ),
          ),
        ),
        text("footer", COMPANY.date),
      ]),
    ),
  ]),
);

// ── Slide 2: Bandwidth Trajectory & Power Budget (Obsidian) ────────────────────
const trajectoryPage = page(
  {
    id: "trajectory",
    theme: "obsidian",
    fill: "canvas",
    bookmark: "01 — Bandwidth & Power Budget",
  },
  slideChrome({
    theme: "obsidian",
    headerId: "traj-header",
    kicker: "01 · OPTICAL BANDWIDTH & SOLAR POWER",
    title: "Free-Space Laser Rings Outscale Subsea Fiber by 2.1x and RF by 4.2x",
    slideNum: "02",
    body: row({ gap: 18, valign: "stretch" }, [
      flex(
        1.52,
        box(
          {
            padding: [16, 18],
            fill: "card",
            stroke: { weight: 1, color: "border" },
            radius: 10,
            align: "stretch",
            valign: "stretch",
          },
          exhibit({
            title: text("cardTitle", "Cross-Oceanic Backbone Capacity (Tbps, 2024–2029E)"),
            subtitle: text(
              "cardSub",
              "Vela Gen-2 orbital optical ring vs. terrestrial subsea fiber and Ka-band RF",
            ),
            gap: 10,
            headerGap: 2,
            body: chart(
              multiScenarioLines({
                categories: BANDWIDTH_TRAJECTORY.categories,
                forecastStart: BANDWIDTH_TRAJECTORY.forecastStart,
                series: BANDWIDTH_TRAJECTORY.series.map((s) =>
                  lineSeries(s.name, s.values, { color: s.color, lineStyle: s.lineStyle }),
                ),
                valueFmt: "{:.1f}",
                yLim: [0, 15],
                axisLabel: "Tbps",
                endLabels: "nameAndValue",
                marks: [
                  categoryBand(2, 5, {
                    color: "teal",
                    opacity: 0.08,
                    label: "Gen-2 Ring",
                    labelPlacement: "inline",
                  }),
                  referenceLine(BANDWIDTH_TRAJECTORY.hyperscaleThresholdTbps, {
                    color: "amber",
                    label: "10 Tbps Hyperscale",
                    lineStyle: "dashed",
                  }),
                  callout({
                    categoryIndex: 5,
                    value: 12.8,
                    text: "12.8 Tbps · 4.2x RF",
                    color: "teal",
                  }),
                ],
              }),
              { id: "chart-bandwidth" },
            ),
          }),
        ),
      ),
      flex(
        1,
        box(
          {
            id: "traj-donut-card",
            padding: [16, 18],
            fill: "card",
            stroke: { weight: 1, color: "border" },
            radius: 10,
            align: "stretch",
            valign: "stretch",
          },
          stack({ gap: 12, align: "stretch" }, [
            flex(
              1,
              exhibit({
                title: text("cardTitle", "42 MW Orbital Node Power Budget"),
                subtitle: text("cardSub", "Direct solar array allocation per cluster"),
                gap: 6,
                headerGap: 2,
                body: chart(
                  donut({
                    slices: POWER_BUDGET_SLICES.map((s) =>
                      pieSlice(s.label, s.value, { color: s.color }),
                    ),
                    innerRadiusRatio: 0.58,
                    centerValue: "42 MW",
                    centerLabel: "SOLAR NODE",
                    sliceLabels: "nameAndPercent",
                    labelPlacement: "outside",
                    legendLoc: "none",
                  }),
                  { id: "chart-power-donut" },
                ),
              }),
            ),
            box(
              {
                padding: [10, 12],
                fill: "well",
                stroke: { weight: 0.75, color: "borderStrong" },
                radius: 7,
                align: "stretch",
              },
              text("body", [
                "Radiative vacuum cooling trims facility overhead to ",
                span({ id: "traj-pue-span", color: "amber", weight: 700 }, "1.03 PUE"),
                ", sending 81% of solar harvest straight to compute and optics.",
              ]),
            ),
          ]),
        ),
      ),
    ]),
  }),
);

// ── Slide 3: Solar-to-Workload Energy Flow (Editorial Daylight) ────────────────
const energyFlowPage = page(
  {
    id: "energy-flow",
    theme: "paperLight",
    fill: "canvas",
    bookmark: "02 — Solar-to-Silicon Energy Flow",
  },
  slideChrome({
    theme: "paperLight",
    headerId: "flow-header",
    kicker: "02 · SOLAR-TO-SILICON CONVERSION",
    title: "81 MW of Every 100 MW Solar Harvest Reaches Compute & Optics",
    slideNum: "03",
    body: stack({ gap: 14, align: "stretch" }, [
      flex(
        1,
        box(
          {
            id: "flow-sankey-card",
            padding: [14, 18],
            fill: "card",
            stroke: { weight: 1, color: "border" },
            radius: 10,
            align: "stretch",
            valign: "stretch",
          },
          exhibit({
            title: text("cardTitle", "End-to-End Orbital Energy Flow (MW per 100 MW Array)"),
            subtitle: text(
              "cardSub",
              "High-voltage DC distribution eliminates terrestrial chillers and multi-stage AC transformers",
            ),
            gap: 10,
            headerGap: 2,
            body: chart(
              sankey({
                stages: ENERGY_SANKEY.stages.map((st) =>
                  sankeyStage(
                    st.nodes.map((n) => sankeyNode(n.id, n.label, { color: n.color })),
                    { label: st.label },
                  ),
                ),
                links: ENERGY_SANKEY.links.map((l) => sankeyLink(l.source, l.target, l.value)),
                valueFmt: "{:.0f} MW",
                nodeLabels: "nameAndValue",
                linkColorMode: "source",
                fillOpacity: 0.42,
              }),
              { id: "chart-energy-sankey" },
            ),
          }),
        ),
      ),
      box(
        {
          id: "flow-takeaway",
          padding: [12, 18],
          fill: "tint",
          stroke: { weight: 0.9, color: "borderStrong" },
          radius: 8,
          align: "stretch",
        },
        row({ gap: 20, valign: "center" }, [
          flex(
            1,
            text("body", [
              "Eliminating chillers and AC transformers sustains ",
              span(
                { id: "flow-efficiency-span", color: "teal", weight: 700 },
                "81% solar-to-workload efficiency",
              ),
              ", cutting thermal loss to 19 MW.",
            ]),
          ),
          box(
            {
              padding: [6, 14],
              fill: "tealTint",
              stroke: { weight: 1, color: "teal" },
              radius: 6,
            },
            stack({ gap: 1, align: "center" }, [
              text("badgeBig", "81 MW"),
              text("badgeCap", "DELIVERED WORKLOAD"),
            ]),
          ),
        ]),
      ),
    ]),
  }),
);

// ── Slide 4: Unit Economics & Cluster Matrix (Editorial Daylight) ──────────────
const economicsPage = page(
  {
    id: "economics",
    theme: "paperLight",
    fill: "canvas",
    bookmark: "03 — Cluster Unit Economics",
  },
  slideChrome({
    theme: "paperLight",
    headerId: "econ-header",
    kicker: "03 · CLUSTER UNIT ECONOMICS",
    title: "Zero Cooling and Orbital Solar Cut GPU Costs 40% to $2.90/hr",
    slideNum: "04",
    body: row({ gap: 18, valign: "stretch" }, [
      flex(
        1.16,
        box(
          {
            padding: [16, 18],
            fill: "card",
            stroke: { weight: 1, color: "border" },
            radius: 10,
            align: "stretch",
            valign: "stretch",
          },
          exhibit({
            title: text("cardTitle", "All-In Equivalent GPU-Hour Cost Bridge ($/hr)"),
            subtitle: text(
              "cardSub",
              "Hyperscale Tier-4 terrestrial cluster vs. Vela Gen-2 orbital node",
            ),
            gap: 10,
            headerGap: 2,
            body: chart(
              varianceBridge({
                steps: COST_BRIDGE_STEPS.map((st) =>
                  st.kind === "total"
                    ? bridgeTotal(st.label, st.value)
                    : bridgeDelta(st.label, st.value),
                ),
                valueFmt: "${:.2f}",
                yLim: [0, 5.75],
                axisLabel: "$/hr",
                marks: [
                  growthArrow({
                    startIndex: 0,
                    endIndex: 5,
                    startValue: 4.8,
                    endValue: 2.9,
                    label: "-40% ($1.90/hr)",
                    color: "teal",
                  }),
                ],
              }),
              { id: "chart-cost-bridge" },
            ),
          }),
        ),
      ),
      flex(
        1,
        box(
          {
            id: "econ-table-card",
            padding: [16, 18],
            fill: "card",
            stroke: { weight: 1, color: "border" },
            radius: 10,
            align: "stretch",
            valign: "stretch",
          },
          stack({ gap: 14, align: "stretch" }, [
            exhibit({
              title: text("cardTitle", "Cluster Benchmark Matrix"),
              subtitle: text(
                "cardSub",
                "Verified orbital node economics vs. Tier-4 terrestrial baseline",
              ),
              gap: 10,
              headerGap: 2,
              bodySize: { type: "auto" },
              body: table({
                id: "table-economics",
                tableStyle: "editorial",
                columns: [
                  tableColumn(fr(1.45), { align: "start" }),
                  tableColumn(fr(0.95), { align: "end", textStyle: "tableNum" }),
                  tableColumn(fr(0.92), { align: "end", textStyle: "tableHighlight" }),
                  tableColumn(fr(0.8), { align: "end", textStyle: "tableDelta" }),
                ],
                headers: [tableHeaderRow(["Metric", "Terrestrial", "Vela", "Delta"])],
                rows: CLUSTER_MATRIX_ROWS.map((r) =>
                  tableRow([
                    tableCell(r.metric),
                    tableCell(r.terrestrial),
                    tableCell(r.vela),
                    tableCell(r.delta),
                  ]),
                ),
              }),
            }),
            spring(),
            box(
              {
                padding: [10, 12],
                fill: "tint",
                stroke: { weight: 0.75, color: "border" },
                radius: 7,
                align: "stretch",
              },
              text(
                "bodyMuted",
                "Launch CapEx amortizes over a 7-year radiation-hardened node life with 18-month payback at 72% fleet utilization.",
              ),
            ),
          ]),
        ),
      ),
    ]),
  }),
);

// ── Slide 5: Photonic Mesh Architecture (Obsidian) ─────────────────────────────
const architecturePage = page(
  {
    id: "architecture",
    theme: "obsidian",
    fill: "canvas",
    bookmark: "04 — Photonic Mesh Architecture",
  },
  slideChrome({
    theme: "obsidian",
    headerId: "arch-header",
    kicker: "04 · PHOTONIC MESH TOPOLOGY",
    title: "All-Optical Switching Links Ground Gateways to Three Orbital Pods",
    slideNum: "05",
    body: box(
      {
        id: "arch-diagram-card",
        fill: "card",
        stroke: { weight: 1, color: "border" },
        radius: 10,
        align: "stretch",
        valign: "stretch",
      },
      diagram(
        {
          id: "arch-diagram",
          connectors: [
            edge({
              from: port("gw-ny", "bottom"),
              to: port("core", "top", 0.2),
              route: "elbow",
              stroke: { weight: 1.5, color: "teal" },
              endArrow: "triangle",
            }),
            edge({
              from: port("gw-lon", "bottom"),
              to: port("core", "top", 0.5),
              route: "straight",
              stroke: { weight: 1.5, color: "teal" },
              endArrow: "triangle",
              labels: connectorLabel({ at: 0.5 }, diagramPill("12.8 Tbps Uplink", "teal")),
            }),
            edge({
              from: port("gw-tyo", "bottom"),
              to: port("core", "top", 0.8),
              route: "elbow",
              stroke: { weight: 1.5, color: "teal" },
              endArrow: "triangle",
            }),
            bus({
              from: port("core", "bottom"),
              bend: ratioBend(0.28),
              stroke: { weight: 1.6, color: "cyan" },
              endArrow: "triangle",
              branches: [
                busBranch(
                  port("pod-train", "top"),
                  connectorLabel({ at: 0.42 }, diagramPill("38 MW", "cyan")),
                ),
                busBranch(
                  port("pod-infer", "top"),
                  connectorLabel({ at: 0.42 }, diagramPill("14 ms SLA", "cyan")),
                ),
                busBranch(
                  port("pod-store", "top"),
                  connectorLabel({ at: 0.42 }, diagramPill("RDMA", "cyan")),
                ),
              ],
            }),
            edge({
              from: port("pod-store", "right"),
              to: port("core", "right"),
              route: corridorRoute(42),
              stroke: { weight: 1.4, color: "amber", style: "dashed" },
              endArrow: "triangle",
              labels: connectorLabel(
                { segment: 1, at: 0.5, offset: { x: 18, y: 0 } },
                diagramPill("250 µs\nTelemetry", "amber"),
              ),
            }),
          ],
        },
        // Reserve generous corridor space INSIDE diagram.child so pills stay cleanly in bounds.
        box(
          {
            padding: [20, 118, 20, 28],
            align: "stretch",
            valign: "center",
          },
          stack({ gap: 54, align: "stretch" }, [
            row({ id: "arch-tier-ground", gap: 18, valign: "stretch" }, [
              flex(1, gatewayCard("gw-ny", "NY-1 Optical Gateway", "4.2 Tbps · Wall Street")),
              flex(1, gatewayCard("gw-lon", "LON-4 Optical Gateway", "4.4 Tbps · Docklands")),
              flex(1, gatewayCard("gw-tyo", "TYO-2 Optical Gateway", "4.2 Tbps · Otemachi")),
            ]),
            box(
              {
                id: "arch-tier-core",
                anchor: "core",
                padding: [15, 20],
                fill: linearGradient({
                  start: { x: 0, y: 0 },
                  end: { x: 1, y: 0 },
                  stops: [
                    { offset: 0, color: "#0F2F3B" },
                    { offset: 0.5, color: "#132944" },
                    { offset: 1, color: "#14243D" },
                  ],
                }),
                stroke: { weight: 1.5, color: "teal" },
                radius: 9,
                align: "stretch",
              },
              row({ gap: 16, valign: "center" }, [
                flex(
                  1,
                  stack({ gap: 3, align: "stretch" }, [
                    text("kicker", "ORBITAL WAVELENGTH ROUTER"),
                    text("diagTitle", "Vela Photonic Switch Core · 12.8 Tbps WDM"),
                    text(
                      "bodyMuted",
                      "Sub-microsecond all-optical circuit switching with zero electrical hop conversion.",
                    ),
                  ]),
                ),
                box(
                  {
                    padding: [6, 11],
                    fill: "tealDeep",
                    stroke: { weight: 1, color: "teal" },
                    radius: 6,
                  },
                  text("badgeMono", "0.38 pJ/bit"),
                ),
              ]),
            ),
            row({ id: "arch-tier-pods", gap: 18, valign: "stretch" }, [
              flex(1, podCard("pod-train", "Training Pod A", "16,384 GPUs · 38 MW", "teal")),
              flex(1, podCard("pod-infer", "Inference Pod B", "8,192 GPUs · 14 ms SLA", "cyan")),
              flex(1, podCard("pod-store", "Storage Ring C", "480 PB · Zero-Copy RDMA", "amber")),
            ]),
          ]),
        ),
      ),
    ),
  }),
);

// ── Slide 6: Latency Benchmarks & Deployment Roadmap (Obsidian) ───────────────
const roadmapPage = page(
  {
    id: "roadmap",
    theme: "obsidian",
    fill: "canvas",
    bookmark: "05 — Latency Benchmarks & Roadmap",
  },
  slideChrome({
    theme: "obsidian",
    headerId: "road-header",
    kicker: "05 · WORKLOAD LATENCY & DEPLOYMENT",
    title: "Orbital Corridors Undercut Subsea Latency by up to 79% Through 2027",
    slideNum: "06",
    body: stack({ gap: 14, align: "stretch" }, [
      flex(
        1,
        row({ gap: 18, valign: "stretch" }, [
          flex(
            1.28,
            box(
              {
                padding: [16, 18],
                fill: "card",
                stroke: { weight: 1, color: "border" },
                radius: 10,
                align: "stretch",
                valign: "stretch",
              },
              exhibit({
                title: text("cardTitle", "Cross-Oceanic Workload Latency Envelope (ms, P50–P99)"),
                subtitle: text(
                  "cardSub",
                  "Orbital corridor range (diamond = P50 median) vs. 67 ms terrestrial subsea floor",
                ),
                gap: 8,
                headerGap: 2,
                body: chart(
                  footballField({
                    ranges: LATENCY_BENCHMARKS.map((b) =>
                      footballFieldRange(b.label, b.low, b.high, {
                        midpoint: b.midpoint,
                        color: b.color,
                      }),
                    ),
                    valueFmt: "{:.0f} ms",
                    xLim: [0, 76],
                    axisLabel: "Round-Trip Latency (ms)",
                    rangeLabel: "P50–P99 Range",
                    midpointLabel: "P50 Median",
                    marks: [
                      referenceLine(67, {
                        color: "coral",
                        label: "67 ms Subsea",
                        lineStyle: "dashed",
                      }),
                    ],
                  }),
                  { id: "chart-latency-field" },
                ),
              }),
            ),
          ),
          flex(
            0.94,
            box(
              {
                padding: [16, 18],
                fill: "card",
                stroke: { weight: 1, color: "border" },
                radius: 10,
                align: "stretch",
                valign: "stretch",
              },
              stack({ gap: 12, align: "stretch" }, [
                stack({ gap: 2, align: "stretch" }, [
                  text("cardTitle", "Constellation Deployment Milestones"),
                  text("cardSub", "Phased commercial rollout across three orbital shells"),
                ]),
                hRule({ weight: 0.75, color: "border" }),
                list(
                  {
                    id: "list-milestones",
                    textStyle: "body",
                    marker: squareMarker(4.5),
                    markerColor: "teal",
                    indent: 14,
                    subIndent: 12,
                    itemGap: 14,
                  },
                  DEPLOYMENT_MILESTONES.map((m) => [strong(m.lead), m.detail]),
                ),
                spring(),
                row(
                  { gap: 10, valign: "stretch" },
                  CONSTELLATION_SPECS.map((spec) =>
                    flex(
                      1,
                      box(
                        {
                          padding: [9, 10],
                          fill: "well",
                          stroke: { weight: 0.75, color: "borderStrong" },
                          radius: 7,
                          align: "stretch",
                        },
                        stack({ gap: 2, align: "stretch" }, [
                          text("kpiValue", spec.value, { color: spec.accent }),
                          text("kpiLabel", spec.label),
                        ]),
                      ),
                    ),
                  ),
                ),
              ]),
            ),
          ),
        ]),
      ),
      box(
        {
          id: "road-cta-banner",
          padding: [12, 18],
          fill: linearGradient({
            start: { x: 0, y: 0 },
            end: { x: 1, y: 0 },
            stops: [
              { offset: 0, color: "#0D2430" },
              { offset: 0.6, color: "#0F1B30" },
              { offset: 1, color: "#151F34" },
            ],
          }),
          stroke: { weight: 1.1, color: "teal" },
          radius: 9,
          align: "stretch",
        },
        row({ gap: 14, valign: "center" }, [
          box({ width: 24, height: 24 }, image("markDark", { fit: "contain" })),
          flex(
            1,
            text("ctaTitle", [
              "Next-generation AI infrastructure moves above the atmosphere — ",
              span(
                { id: "close-cta-span", color: "amber", weight: 700 },
                "40% lower cost, 79% lower latency, and zero cooling water",
              ),
              ".",
            ]),
          ),
          box(
            {
              padding: [5, 11],
              fill: "tealDeep",
              stroke: { weight: 0.9, color: "teal" },
              radius: 5,
            },
            text("badgeMono", COMPANY.domain),
          ),
        ]),
      ),
    ]),
  }),
);

export const orbitalKeynoteDoc: BuiltDocument = builtDocument({
  spec: document({
    metadata: {
      title: `${COMPANY.name} — ${COMPANY.product}`,
      author: COMPANY.name,
      subject: "16:9 kinetic keynote & narrated video showcase",
    },
    defaultPageSize: { width: PAGE_W, height: PAGE_H },
    themes: {
      obsidian,
      paperLight,
    },
    defaultTheme: "obsidian",
    pages: [
      coverPage,
      trajectoryPage,
      energyFlowPage,
      economicsPage,
      architecturePage,
      roadmapPage,
    ],
  }),
  assets: {
    markDark: assetFile("assets/vela-mark-dark.svg"),
    markLight: assetFile("assets/vela-mark-light.svg"),
    constellation: assetFile("assets/orbital-constellation.svg"),
  },
});

export default orbitalKeynoteDoc;
