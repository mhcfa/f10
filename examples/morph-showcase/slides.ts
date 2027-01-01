import {
  assetFile,
  barHighlight,
  barSeries,
  box,
  bubble,
  bubbleSeries,
  builtDocument,
  bus,
  busBranch,
  callout,
  chart,
  connectorLabel,
  diagram,
  document,
  donut,
  edge,
  exhibit,
  flex,
  groupedBars,
  groupedTreemap,
  hRule,
  image,
  linearGradient,
  page,
  pageNumber,
  pieSlice,
  port,
  ratioBend,
  referenceLine,
  row,
  span,
  spring,
  stack,
  stackedTimelineBars,
  strong,
  text,
  timelineBars,
  totalPages,
  treemapGroup,
  treemapItem,
  xReferenceLine,
  yReferenceLine,
} from "f10-engine";
import type { BuiltDocument, NodeSpec } from "f10-engine";
import {
  CAPEX_REGION_COLORS,
  CAPEX_REGION_TOTALS,
  CAPEX_REGIONS,
  CAPEX_SERIES,
  CAPEX_TOTALS_2024,
  CLEAN_SOURCES_2024,
  CLEAN_SOURCES_2030,
  COVER_KPIS,
  OUTLOOK,
  TOTAL_CAPEX_2024,
  TOTAL_TWH_2024,
  TOTAL_TWH_2030,
} from "./data.ts";
import type { SourceColorToken } from "./data.ts";
import { daylight, midnight } from "./themes.ts";

const PAGE_W = 960;
const PAGE_H = 540;

function slideChrome(opts: {
  readonly theme: "midnight" | "daylight";
  readonly kicker: string;
  readonly title: string;
  readonly headlineId?: string;
  readonly slideNum: string;
  readonly body: NodeSpec;
}): NodeSpec {
  const ruleColor = "wind";

  return box(
    {
      padding: [22, 34, 18, 34],
      align: "stretch",
      valign: "stretch",
    },
    stack({ gap: 12, align: "stretch" }, [
      stack({ gap: 7, align: "stretch" }, [
        row({ gap: 14, valign: "end" }, [
          flex(
            1,
            stack({ gap: 2, align: "stretch" }, [
              text("kicker", opts.kicker),
              text(
                "slideTitle",
                opts.title,
                opts.headlineId !== undefined ? { id: opts.headlineId } : undefined,
              ),
            ]),
          ),
          row({ gap: 8, valign: "center" }, [
            box({ width: 20, height: 20 }, image("mark", { id: "brand-mark", fit: "contain" })),
            text("brand", OUTLOOK.brand, { id: "brand-wordmark" }),
            text("footer", `${opts.slideNum} / 12`),
          ]),
        ]),
        hRule({ id: "accent-rule", weight: 1.5, color: ruleColor, endArrow: "triangle" }),
      ]),
      flex(1, opts.body),
      row({ gap: 12, valign: "center" }, [
        text("footer", OUTLOOK.sourceNote),
        spring(),
        text("footer", ["SLIDE ", pageNumber(), " OF ", totalPages()]),
      ]),
    ]),
  );
}

function metricChip(opts: {
  readonly label: string;
  readonly value: string;
  readonly accent: SourceColorToken;
  readonly dark: boolean;
}): NodeSpec {
  return box(
    {
      padding: [8, 10],
      fill: opts.dark ? "well" : "well",
      stroke: { weight: 0.75, color: "border" },
      radius: 7,
      align: "stretch",
    },
    stack({ gap: 2, align: "stretch" }, [
      text("metricLabel", opts.label),
      text("metricValue", opts.value, { color: opts.accent }),
    ]),
  );
}

function sidebarHeroCard(opts: {
  readonly dark: boolean;
  readonly width: number;
  readonly eyebrow: string;
  readonly heroMetric: string;
  readonly heroAccent: SourceColorToken;
  readonly heroSub: string;
  readonly narrative: NodeSpec;
  readonly chips: readonly {
    readonly label: string;
    readonly value: string;
    readonly accent: SourceColorToken;
  }[];
}): NodeSpec {
  return box(
    {
      id: "hero-card",
      width: opts.width,
      clip: true,
      padding: [16, 18],
      fill: opts.dark ? "cardRaised" : "card",
      stroke: { weight: 1, color: opts.dark ? "borderStrong" : "border" },
      radius: 10,
      align: "stretch",
      valign: "stretch",
    },
    stack({ gap: 12, align: "stretch" }, [
      row({ gap: 10, valign: "center" }, [
        box({ width: 42, height: 42 }, image("gridEmblem", { id: "grid-emblem", fit: "contain" })),
        flex(
          1,
          stack({ gap: 2, align: "stretch" }, [
            text("metricLabel", opts.eyebrow),
            text("metricHero", opts.heroMetric, { color: opts.heroAccent }),
          ]),
        ),
      ]),
      text("cardSub", opts.heroSub),
      hRule({ weight: 0.75, color: "border" }),
      opts.narrative,
      spring(),
      stack(
        { gap: 7, align: "stretch" },
        opts.chips.map((c) => metricChip({ ...c, dark: opts.dark })),
      ),
    ]),
  );
}

function stageExhibitCard(opts: {
  readonly dark: boolean;
  readonly title: string;
  readonly subtitle: string;
  readonly chartNode: NodeSpec;
}): NodeSpec {
  return box(
    {
      id: "stage-card",
      clip: true,
      padding: [14, 18],
      fill: opts.dark ? "card" : "card",
      stroke: { weight: 1, color: "border" },
      radius: 10,
      align: "stretch",
      valign: "stretch",
    },
    exhibit({
      title: text("cardTitle", opts.title),
      subtitle: text("cardSub", opts.subtitle),
      gap: 8,
      headerGap: 2,
      body: opts.chartNode,
    }),
  );
}

function diagramPill(label: string, accent: "solar" | "wind" | "storage" | "nuclear"): NodeSpec {
  const fillByAccent = {
    solar: "solarDeep",
    wind: "windDeep",
    storage: "storageDeep",
    nuclear: "nuclearDeep",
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

function gridNodeCard(opts: {
  readonly anchor: string;
  readonly title: string;
  readonly meta: string;
  readonly accent: SourceColorToken;
  readonly compact?: boolean;
}): NodeSpec {
  return box(
    {
      anchor: opts.anchor,
      padding: opts.compact === true ? [8, 12] : [11, 14],
      fill: "cardRaised",
      stroke: { weight: 1.15, color: opts.accent },
      radius: 8,
      align: "stretch",
    },
    stack({ gap: 2.5, align: "stretch" }, [
      text("diagTitle", opts.title),
      text("diagMeta", opts.meta, { color: opts.accent }),
    ]),
  );
}

// ── Slide 1: Cover (Midnight Dark) ────────────────────────────────────────────
const coverPage = page(
  {
    id: "cover",
    theme: "midnight",
    fill: linearGradient({
      start: { x: 0, y: 0 },
      end: { x: 1, y: 1 },
      stops: [
        { offset: 0, color: "#060A13" },
        { offset: 0.55, color: "#0A1222" },
        { offset: 1, color: "#101E36" },
      ],
    }),
    bookmark: "01 — Cover: The Clean Power Inflection",
  },
  box(
    {
      padding: [42, 44, 30, 44],
      align: "stretch",
      valign: "stretch",
    },
    stack({ gap: 18, align: "stretch" }, [
      flex(
        1,
        row({ gap: 36, valign: "stretch" }, [
          flex(
            1.15,
            stack({ gap: 18, align: "stretch" }, [
              row({ gap: 12, valign: "center" }, [
                box({ width: 44, height: 44 }, image("mark", { id: "brand-mark", fit: "contain" })),
                stack({ gap: 2, align: "stretch" }, [
                  text("brand", OUTLOOK.brand, { id: "brand-wordmark" }),
                  text("kicker", "GLOBAL POWER OUTLOOK · 2024–2030"),
                ]),
              ]),
              spring(),
              text("coverTitle", "The Clean Power\nInflection", { id: "slide-headline" }),
              text(
                "coverSubtitle",
                "How utility-scale solar, wind, and four-hour battery storage overtake legacy baseload and rewire transmission architecture by 2030.",
              ),
              box(
                { width: 200 },
                hRule({ id: "accent-rule", weight: 2.2, color: "wind", endArrow: "triangle" }),
              ),
              spring(),
            ]),
          ),
          flex(
            0.95,
            box(
              {
                id: "hero-card",
                clip: true,
                padding: [20, 22],
                fill: "cardRaised",
                stroke: { weight: 1.4, color: "wind" },
                radius: 14,
                align: "stretch",
                valign: "stretch",
              },
              stack({ gap: 14, align: "stretch" }, [
                text("kicker", "2030 OUTLOOK SNAPSHOT"),
                flex(
                  1,
                  box(
                    { align: "center", valign: "center" },
                    box(
                      { width: 152, height: 152 },
                      image("gridEmblem", { id: "grid-emblem", fit: "contain" }),
                    ),
                  ),
                ),
                row(
                  { gap: 8, valign: "stretch" },
                  COVER_KPIS.map((kpi) =>
                    flex(
                      1,
                      box(
                        {
                          padding: [9, 10],
                          fill: "well",
                          stroke: { weight: 0.85, color: "borderStrong" },
                          radius: 8,
                          align: "stretch",
                        },
                        stack({ gap: 3, align: "stretch" }, [
                          text("metricValue", kpi.value, { color: kpi.accent }),
                          text("metricLabel", kpi.label),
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
      row({ gap: 12, valign: "center" }, [
        text("footer", OUTLOOK.kicker),
        spring(),
        text("footer", "12-SLIDE CONTINUOUS MORPH EDITION"),
      ]),
    ]),
  ),
);

// ── Slide 2: 2024 Clean Generation Ranking (Daylight) ─────────────────────────
const ranking2024Page = page(
  {
    id: "ranking-2024",
    theme: "daylight",
    fill: "canvas",
    bookmark: "02 — 2024 Clean Generation Baseline",
  },
  slideChrome({
    theme: "daylight",
    kicker: "01 · 2024 BASELINE RANKING",
    title: "Legacy Hydro and Nuclear Still Anchor Clean Generation in 2024",
    headlineId: "slide-headline",
    slideNum: "02",
    body: row({ gap: 18, valign: "stretch" }, [
      sidebarHeroCard({
        dark: false,
        width: 248,
        eyebrow: "2024 CLEAN TOTAL",
        heroMetric: `${TOTAL_TWH_2024.toLocaleString("en-US")} TWh`,
        heroAccent: "hydro",
        heroSub: "Global zero-carbon electricity output by technology",
        narrative: text("body", [
          "In 2024, ",
          strong("hydro and nuclear"),
          " still supply 58% of global clean generation, while utility-scale solar ranks fourth at 2,140 TWh.",
        ]),
        chips: [
          { label: "#1 CLEAN SOURCE", value: "Hydro · 4,350", accent: "hydro" },
          { label: "SOLAR RANK (2024)", value: "#4 · 2,140 TWh", accent: "solar" },
        ],
      }),
      flex(
        1,
        stageExhibitCard({
          dark: false,
          title: "Global Clean Electricity Generation by Source (2024, TWh)",
          subtitle:
            "Ranked descending by annual output; dashed line marks 4,500 TWh scale threshold",
          chartNode: chart(
            timelineBars({
              categories: CLEAN_SOURCES_2024.map((d) => d.label),
              values: CLEAN_SOURCES_2024.map((d) => d.value),
              highlights: CLEAN_SOURCES_2024.map((d, i) => barHighlight([i], d.color)),
              valueFmt: "{:,.0f}",
              valueLabelPlacement: "insideEnd",
              yLim: [0, 7600],
              valueAxis: "hidden",
              gridlines: "hidden",
              axisSpine: "hidden",
              zeroBaseline: "visible",
              legendLoc: "none",
              marks: [
                referenceLine(4500, {
                  label: "4,500 TWh Scale",
                  color: "solar",
                  lineStyle: "dashed",
                }),
              ],
            }),
            { id: "mix-chart" },
          ),
        }),
      ),
    ]),
  }),
);

// ── Slide 3: 2030E Clean Generation Rank Surge (Daylight) ─────────────────────
const ranking2030Page = page(
  {
    id: "ranking-2030",
    theme: "daylight",
    fill: "canvas",
    bookmark: "03 — 2030E Clean Generation Projection",
  },
  slideChrome({
    theme: "daylight",
    kicker: "02 · 2030 PROJECTION · RANK REORDER",
    title: "Solar Triples to #1 While Enhanced Geothermal Enters the Clean Mix",
    slideNum: "03",
    body: row({ gap: 18, valign: "stretch" }, [
      sidebarHeroCard({
        dark: false,
        width: 248,
        eyebrow: "2030E CLEAN TOTAL",
        heroMetric: `${TOTAL_TWH_2030.toLocaleString("en-US")} TWh`,
        heroAccent: "solar",
        heroSub: "+80% net expansion in six years (+9,720 TWh added)",
        narrative: text("body", [
          strong("Solar leaps from #4 to #1"),
          " at 6,850 TWh, wind overtakes hydro for #2, grid storage scales 4.7x, and next-gen geothermal enters at 680 TWh.",
        ]),
        chips: [
          { label: "#1 CLEAN SOURCE", value: "Solar · 6,850", accent: "solar" },
          { label: "STORAGE SURGE", value: "4.7x · 1,960 TWh", accent: "storage" },
        ],
      }),
      flex(
        1,
        stageExhibitCard({
          dark: false,
          title: "Projected Clean Electricity Generation by Source (2030E, TWh)",
          subtitle: "Same scale (0–7,600 TWh); solar and wind both clear the 4,500 TWh benchmark",
          chartNode: chart(
            timelineBars({
              categories: CLEAN_SOURCES_2030.map((d) => d.label),
              values: CLEAN_SOURCES_2030.map((d) => d.twh2030),
              highlights: CLEAN_SOURCES_2030.map((d, i) => barHighlight([i], d.color)),
              valueFmt: "{:,.0f}",
              valueLabelPlacement: "insideEnd",
              yLim: [0, 7600],
              valueAxis: "hidden",
              gridlines: "hidden",
              axisSpine: "hidden",
              zeroBaseline: "visible",
              legendLoc: "none",
              marks: [
                referenceLine(4500, {
                  label: "4,500 TWh Scale",
                  color: "solar",
                  lineStyle: "dashed",
                }),
                callout({
                  categoryIndex: 0,
                  value: 6850,
                  text: "3.2x vs. 2024",
                  color: "solar",
                  style: "plain",
                  pointer: "anchor",
                }),
              ],
            }),
            { id: "mix-chart" },
          ),
        }),
      ),
    ]),
  }),
);

// ── Slide 4: 2030E Share Donut — Bars -> Donut Contour Morph (Daylight) ───────
const shareDonutPage = page(
  {
    id: "share-donut",
    theme: "daylight",
    fill: "canvas",
    bookmark: "04 — 2030E Global Clean Share",
  },
  slideChrome({
    theme: "daylight",
    kicker: "03 · GLOBAL CLEAN SHARE · CONTOUR MORPH",
    title: "Solar and Wind Together Cross Half of All Clean Electricity",
    slideNum: "04",
    body: row({ gap: 18, valign: "stretch" }, [
      sidebarHeroCard({
        dark: false,
        width: 248,
        eyebrow: "COMBINED VARIABLE SHARE",
        heroMetric: "53.0%",
        heroAccent: "wind",
        heroSub: "Solar (31%) + Wind (22%) overtake all legacy firm sources combined",
        narrative: text("body", [
          "By 2030, variable renewables account for ",
          span({ id: "share-span", color: "wind", weight: 700 }, "53% of global clean power"),
          ", shifting grid design from fuel procurement to real-time flexibility.",
        ]),
        chips: [
          { label: "SOLAR + WIND", value: "11,570 TWh", accent: "solar" },
          { label: "FIRM + STORAGE", value: "10,260 TWh", accent: "storage" },
        ],
      }),
      flex(
        1,
        stageExhibitCard({
          dark: false,
          title: "Share of Global Clean Generation (2030E, % of 21,830 TWh)",
          subtitle:
            "Every 2030E generation bar transforms into its proportional share of the clean mix",
          chartNode: chart(
            donut({
              slices: CLEAN_SOURCES_2030.map((d) =>
                pieSlice(d.label, d.twh2030, { color: d.color }),
              ),
              innerRadiusRatio: 0.56,
              centerValue: "21.8k",
              centerLabel: "TWh · 2030E",
              sliceLabels: "nameAndPercent",
              labelPlacement: "outside",
              legendLoc: "none",
            }),
            { id: "mix-chart" },
          ),
        }),
      ),
    ]),
  }),
);

// ── Slide 5: Cost vs. Growth Bubble — Donut -> Bubble Contour Morph (Daylight)
const costGrowthBubblePage = page(
  {
    id: "cost-growth-bubble",
    theme: "daylight",
    fill: "canvas",
    bookmark: "05 — LCOE Cost vs. Growth Velocity",
  },
  slideChrome({
    theme: "daylight",
    kicker: "04 · UNIT ECONOMICS · COST VS. VELOCITY",
    title: "Sub-$50/MWh Cost Parity Drives Double-Digit Solar and Wind Velocity",
    headlineId: "slide-headline",
    slideNum: "05",
    body: row({ gap: 18, valign: "stretch" }, [
      sidebarHeroCard({
        dark: false,
        width: 248,
        eyebrow: "COST FLOOR (2030E)",
        heroMetric: "$28 / MWh",
        heroAccent: "solar",
        heroSub: "Utility solar undercuts new thermal generation in every major grid",
        narrative: text("body", [
          strong("Solar ($28) and wind ($38)"),
          " sit firmly inside the sub-$50 rapid-growth quadrant, while storage posts the fastest compound growth at 29% per year.",
        ]),
        chips: [
          { label: "FASTEST CAGR", value: "Storage · 29%", accent: "storage" },
          { label: "LOWEST LCOE", value: "Solar · $28", accent: "solar" },
        ],
      }),
      flex(
        1,
        stageExhibitCard({
          dark: false,
          title: "2030E Levelized Cost ($/MWh) vs. 2024–2030 CAGR (%), Sized by Output",
          subtitle:
            "Lower-left to upper-left quadrant marks the sub-$50/MWh rapid-scaling sweet spot",
          chartNode: chart(
            bubble({
              series: [
                bubbleSeries(
                  "Clean Sources",
                  CLEAN_SOURCES_2030.map((d) => ({
                    x: d.lcoeUsdMwh,
                    y: d.cagrPct,
                    size: d.twh2030,
                    label: d.label,
                  })),
                  { color: "wind" },
                ),
              ],
              xAxisLabel: "2030E LCOE ($/MWh)",
              yAxisLabel: "2024–2030 CAGR",
              xValueFmt: "${:.0f}",
              yValueFmt: "{:.0f}%",
              xLim: [14, 102],
              yLim: [-3, 35],
              sizeMax: 7200,
              sizeLabel: "2030E TWh",
              sizeFmt: "{:,.0f}",
              sizeLegendLoc: "bottom",
              sizeLegendStyle: "nested",
              legendLoc: "none",
              xSpine: "hidden",
              ySpine: "hidden",
              zeroBaseline: "none",
              tickUnits: "topOnly",
              marks: [
                xReferenceLine(50, {
                  label: "$50 Parity",
                  color: "solar",
                  lineStyle: "dashed",
                }),
                yReferenceLine(10, {
                  label: "10% Rapid Growth",
                  color: "wind",
                  lineStyle: "dashed",
                }),
              ],
            }),
            { id: "mix-chart" },
          ),
        }),
      ),
    ]),
  }),
);

// ── Slide 6: 2024 Regional Capex Totals (Midnight Dark — Act II Opener) ───────
const capexTotalsPage = page(
  {
    id: "capex-totals",
    theme: "midnight",
    fill: "canvas",
    bookmark: "06 — 2024 Regional Capital Baseline",
  },
  slideChrome({
    theme: "midnight",
    kicker: "05 · ACT II · 2024 CAPITAL BASELINE",
    title: "Global Clean Capital Starts at $720B Across Three Core Regions",
    headlineId: "slide-headline",
    slideNum: "06",
    body: row({ gap: 18, valign: "stretch" }, [
      sidebarHeroCard({
        dark: true,
        width: 248,
        eyebrow: "2024 ANNUAL CAPEX",
        heroMetric: `$${TOTAL_CAPEX_2024}B`,
        heroAccent: "solar",
        heroSub: "Regional clean power deployment before the 2030 scaling wave",
        narrative: text("body", [
          "In 2024, ",
          strong("APAC deploys $330B/yr"),
          " alongside Europe ($210B) and the Americas ($180B), setting the launchpad for a 65% expansion.",
        ]),
        chips: [
          { label: "APAC (2024)", value: "$330B · 46%", accent: "solar" },
          { label: "2030E TARGET", value: "$1.19T (+65%)", accent: "wind" },
        ],
      }),
      flex(
        1,
        stageExhibitCard({
          dark: true,
          title: "2024 Annual Clean Power Capital Deployment by Region ($B/yr)",
          subtitle: "Regional totals on the 2030E scale (0–$620B) ready to split by technology mix",
          chartNode: chart(
            timelineBars({
              categories: [...CAPEX_REGIONS],
              values: [...CAPEX_TOTALS_2024],
              highlights: CAPEX_REGION_COLORS.map((color, i) => barHighlight([i], color)),
              valueFmt: "${:.0f}B",
              yLim: [0, 620],
              axisSpine: "hidden",
              tickUnits: "topOnly",
              legendLoc: "none",
            }),
            { id: "capex-totals-chart" },
          ),
        }),
      ),
    ]),
  }),
);

// ── Slide 7: Regional Capex Stacked Bars — 1-to-N Rect Split + Live Total Tick
const capexStackedPage = page(
  {
    id: "capex-stacked",
    theme: "midnight",
    fill: "canvas",
    bookmark: "07 — 2030E Regional Capital Stacks",
  },
  slideChrome({
    theme: "midnight",
    kicker: "06 · REGIONAL DECOMPOSITION · 1-TO-N RECT SPLIT",
    title: "Each Regional Bar Splits into Solar, Wind & Storage as APAC Hits $540B",
    slideNum: "07",
    body: row({ gap: 18, valign: "stretch" }, [
      sidebarHeroCard({
        dark: true,
        width: 248,
        eyebrow: "APAC REGIONAL TOTAL",
        heroMetric: "$540B",
        heroAccent: "solar",
        heroSub: "45% of global annual clean capex concentrated in Asia-Pacific",
        narrative: text("body", [
          "Splitting regional bars by technology reveals ",
          strong("APAC scaling from $330B to $540B/yr"),
          ", outpacing Europe ($340B) and the Americas ($310B).",
        ]),
        chips: [
          { label: "EUROPE TOTAL", value: "$340B · 29%", accent: "wind" },
          { label: "AMERICAS TOTAL", value: "$310B · 26%", accent: "storage" },
        ],
      }),
      flex(
        1,
        stageExhibitCard({
          dark: true,
          title: "2030E Clean Power Capital Deployment by Region & Technology ($B/yr)",
          subtitle:
            "Regional totals split into stacked solar, wind, and storage segments as totals tick up",
          chartNode: chart(
            stackedTimelineBars({
              categories: [...CAPEX_REGIONS],
              series: CAPEX_SERIES.map((s) => barSeries(s.name, [...s.values], { color: s.color })),
              valueFmt: "${:.0f}B",
              yLim: [0, 620],
              showTotals: true,
              segmentLabels: "fit",
              endLabels: "none",
              axisSpine: "hidden",
              tickUnits: "topOnly",
              legendLoc: "top",
            }),
            { id: "capex-stacked-chart" },
          ),
        }),
      ),
    ]),
  }),
);

// ── Slide 8: Regional Capex Donut — N-to-1 Polar Contour Merge ───────────────
const capexRegionDonutPage = page(
  {
    id: "capex-region-donut",
    theme: "midnight",
    fill: "canvas",
    bookmark: "08 — Global Capital Share by Region (Donut)",
  },
  slideChrome({
    theme: "midnight",
    kicker: "07 · REGIONAL SHARE · POLAR CONTOUR MERGE",
    title: "Asia-Pacific Claims 45% of the $1.19T Clean Power Capital Pool",
    slideNum: "08",
    body: row({ gap: 18, valign: "stretch" }, [
      sidebarHeroCard({
        dark: true,
        width: 248,
        eyebrow: "APAC GLOBAL SHARE",
        heroMetric: "45.4%",
        heroAccent: "solar",
        heroSub: "Stacked regional bars merge into curved shares of the $1.19T pool",
        narrative: text("body", [
          "Viewed as a global pool, ",
          strong("APAC anchors 45% of deployment"),
          " while Europe (29%) and the Americas (26%) form a balanced Western bloc.",
        ]),
        chips: [
          { label: "APAC POOL", value: "$540B / yr", accent: "solar" },
          { label: "EUROPE + AMER.", value: "$650B / yr", accent: "wind" },
        ],
      }),
      flex(
        1,
        stageExhibitCard({
          dark: true,
          title: "Regional Share of Annual Clean Capital Deployment (2030E, $1.19T)",
          subtitle:
            "Each region's stacked bars merge into one annular slice before unpacking into grouped bars",
          chartNode: chart(
            donut({
              // Order clockwise `APAC -> Europe -> Americas` so APAC anchors the right arc,
              // Europe the lower arc, and Americas the left arc — matching the left-to-right
              // bar positions on Slides 7 & 9 with zero mid-flight crossovers.
              slices: [...CAPEX_REGIONS].toReversed().map((region, revIdx) => {
                const i = CAPEX_REGIONS.length - 1 - revIdx;
                return pieSlice(region, CAPEX_REGION_TOTALS[i] ?? 0, {
                  color: CAPEX_REGION_COLORS[i] ?? "solar",
                });
              }),
              innerRadiusRatio: 0.56,
              centerValue: "$1.19T",
              centerLabel: "2030E CAPEX",
              sliceLabels: "nameAndPercent",
              labelPlacement: "outside",
              legendLoc: "none",
            }),
            { id: "capex-donut-chart" },
          ),
        }),
      ),
    ]),
  }),
);

// ── Slide 9: Regional Capex Grouped Bars — 1-to-N Polar Contour Split ────────
const capexGroupedPage = page(
  {
    id: "capex-grouped",
    theme: "midnight",
    fill: "canvas",
    bookmark: "09 — Regional Technology Mix (Grouped)",
  },
  slideChrome({
    theme: "midnight",
    kicker: "08 · TECHNOLOGY LEADERS · 1-TO-N POLAR SPLIT",
    title: "Each Regional Slice Unpacks Side by Side: Solar Leads APAC, Wind Leads Europe",
    slideNum: "09",
    body: row({ gap: 18, valign: "stretch" }, [
      sidebarHeroCard({
        dark: true,
        width: 248,
        eyebrow: "2030E ANNUAL CAPEX",
        heroMetric: "$1.19T",
        heroAccent: "wind",
        heroSub: "Solar, wind, and battery deployment across Americas, Europe, and APAC",
        narrative: text("body", [
          "Side-by-side comparison highlights ",
          strong("APAC solar scale ($290B)"),
          " and Europe's balanced wind-led buildout ($145B).",
        ]),
        chips: [
          { label: "SOLAR GLOBAL", value: "$560B / yr", accent: "solar" },
          { label: "WIND + STORAGE", value: "$630B / yr", accent: "wind" },
        ],
      }),
      flex(
        1,
        stageExhibitCard({
          dark: true,
          title: "2030E Clean Power Capital Deployment by Region & Technology ($B/yr)",
          subtitle:
            "Annular regional slices subdivide into clustered bars for direct tech comparison",
          chartNode: chart(
            groupedBars({
              categories: [...CAPEX_REGIONS],
              series: CAPEX_SERIES.map((s) => barSeries(s.name, [...s.values], { color: s.color })),
              valueFmt: "${:.0f}B",
              yLim: [0, 340],
              axisSpine: "hidden",
              tickUnits: "topOnly",
              legendLoc: "top",
            }),
            { id: "capex-grouped-chart" },
          ),
        }),
      ),
    ]),
  }),
);

// ── Slide 10: Regional Capex Marimekko Treemap (Midnight Dark) ────────────────
const capexTreemapPage = page(
  {
    id: "capex-treemap",
    theme: "midnight",
    fill: "canvas",
    bookmark: "10 — Capital Pool Proportions (Marimekko)",
  },
  slideChrome({
    theme: "midnight",
    kicker: "09 · PROPORTIONAL POOL · GROUPED -> MARIMEKKO",
    title: "Solar Accounts for Over Half of APAC Capex and 47% Worldwide",
    headlineId: "slide-headline",
    slideNum: "10",
    body: row({ gap: 18, valign: "stretch" }, [
      sidebarHeroCard({
        dark: true,
        width: 248,
        eyebrow: "SOLAR SHARE OF CAPEX",
        heroMetric: "47.1%",
        heroAccent: "solar",
        heroSub: "Proportional column widths map regional spend; heights map tech mix",
        narrative: text("body", [
          "Reshaping grouped bars into proportional columns shows ",
          strong("solar taking 54% of APAC spend"),
          ", while wind still leads Europe at 43%.",
        ]),
        chips: [
          { label: "STORAGE POOL", value: "$225B · 19%", accent: "storage" },
          { label: "WIND POOL", value: "$405B · 34%", accent: "wind" },
        ],
      }),
      flex(
        1,
        stageExhibitCard({
          dark: true,
          title: "Global Clean Capex Pool by Region & Technology (2030E, $1.19T Total)",
          subtitle:
            "Column width = share of global spend; tile percentage = share within each region",
          chartNode: chart(
            groupedTreemap({
              tiling: "columns",
              sort: "none",
              tilePercentBase: "group",
              showGroupTotals: true,
              valueFmt: "${:.0f}B",
              // Reverse series order (`Storage -> Wind -> Solar`) so top-to-bottom column order
              // keeps visual balance cleanly while each `(region, source)` tile matches 1:1.
              groups: CAPEX_REGIONS.map((region, rIdx) =>
                treemapGroup(
                  region,
                  CAPEX_SERIES.toReversed().map((s) =>
                    treemapItem(s.name, s.values[rIdx] ?? 0, { color: s.color }),
                  ),
                  { color: rIdx === 2 ? "solar" : rIdx === 1 ? "wind" : "storage" },
                ),
              ),
            }),
            { id: "capex-treemap-chart" },
          ),
        }),
      ),
    ]),
  }),
);

// ── Slide 11: 2024 Legacy One-Way Grid Topology (Midnight Dark — Act III) ─────
const gridLegacyPage = page(
  {
    id: "grid-legacy",
    theme: "midnight",
    fill: "canvas",
    bookmark: "11 — 2024 Legacy Grid Architecture",
  },
  slideChrome({
    theme: "midnight",
    kicker: "10 · ACT III · LEGACY TRANSMISSION TOPOLOGY",
    title: "2024 Grids Were Engineered for One-Way Centralized Dispatch",
    headlineId: "slide-headline",
    slideNum: "11",
    body: stack({ gap: 12, align: "stretch" }, [
      flex(
        1,
        box(
          {
            id: "stage-card",
            clip: true,
            padding: [12, 16],
            fill: "card",
            stroke: { weight: 1, color: "border" },
            radius: 10,
            align: "stretch",
            valign: "stretch",
          },
          exhibit({
            title: text(
              "cardTitle",
              "2024 Centralized Power Topology — Bulk Generation to Passive Feeders",
            ),
            subtitle: text(
              "cardSub",
              "Thermal baseload dominates upstream dispatch while variable renewables sit on secondary feeders",
            ),
            gap: 8,
            headerGap: 2,
            body: diagram(
              {
                id: "grid-diagram",
                connectors: [
                  edge({
                    from: port("thermal", "right"),
                    to: port("core", "left", 0.34),
                    route: "elbow",
                    stroke: { weight: 1.9, color: "nuclear" },
                    endArrow: "triangle",
                    labels: connectorLabel(
                      { segment: 0, at: 1.0, offset: { x: 0, y: -15 } },
                      diagramPill("Bulk Thermal", "nuclear"),
                    ),
                  }),
                  edge({
                    from: port("gen-clean", "right"),
                    to: port("core", "left", 0.68),
                    route: "elbow",
                    stroke: { weight: 1.8, color: "wind" },
                    endArrow: "triangle",
                    labels: connectorLabel(
                      { segment: 0, at: 1.0, offset: { x: 0, y: 15 } },
                      diagramPill("1-Way Feed", "wind"),
                    ),
                  }),
                  bus({
                    from: port("core", "right"),
                    bend: ratioBend(0.62),
                    stroke: { weight: 2.0, color: "solar" },
                    endArrow: "triangle",
                    labels: connectorLabel(
                      { at: 0.5, offset: { x: 0, y: -16 } },
                      diagramPill("1-Way Bus", "solar"),
                    ),
                    branches: [
                      busBranch(port("industrial", "left")),
                      busBranch(port("commercial", "left")),
                      busBranch(port("residential", "left")),
                    ],
                  }),
                ],
              },
              box(
                {
                  padding: [14, 14],
                  align: "stretch",
                  valign: "stretch",
                },
                row({ gap: 124, valign: "stretch" }, [
                  box(
                    { width: 192, align: "stretch", valign: "center" },
                    stack({ gap: 46, align: "stretch" }, [
                      gridNodeCard({
                        anchor: "thermal",
                        title: "Coal & Gas Plants",
                        meta: "62% dispatch · Centralized",
                        accent: "nuclear",
                      }),
                      gridNodeCard({
                        anchor: "gen-clean",
                        title: "Solar & Wind",
                        meta: "18% share · Secondary feed",
                        accent: "wind",
                      }),
                    ]),
                  ),
                  box(
                    { width: 184, align: "stretch", valign: "center" },
                    gridNodeCard({
                      anchor: "core",
                      title: "HV Transmission Hub",
                      meta: "One-way 400 kV step-down",
                      accent: "solar",
                    }),
                  ),
                  flex(
                    1,
                    box(
                      { align: "stretch", valign: "center" },
                      stack({ gap: 26, align: "stretch" }, [
                        gridNodeCard({
                          anchor: "industrial",
                          title: "Industrial Plants",
                          meta: "Fixed baseload draw",
                          accent: "nuclear",
                        }),
                        gridNodeCard({
                          anchor: "commercial",
                          title: "Commercial Districts",
                          meta: "Daytime peak demand",
                          accent: "nuclear",
                        }),
                        gridNodeCard({
                          anchor: "residential",
                          title: "Residential Feeders",
                          meta: "Passive evening load",
                          accent: "nuclear",
                        }),
                      ]),
                    ),
                  ),
                ]),
              ),
            ),
          }),
        ),
      ),
      box(
        {
          id: "topology-bar",
          clip: true,
          padding: [10, 16],
          fill: "cardRaised",
          stroke: { weight: 1, color: "borderStrong" },
          radius: 9,
          align: "stretch",
        },
        row({ gap: 12, valign: "center" }, [
          box(
            { width: 32, height: 32 },
            image("gridEmblem", { id: "grid-emblem", fit: "contain" }),
          ),
          flex(
            1,
            text("body", [
              strong("Legacy bottleneck: "),
              "Unidirectional substations cannot absorb midday solar surges or route stored power back during evening peaks.",
            ]),
          ),
          box(
            {
              padding: [5, 10],
              fill: "well",
              stroke: { weight: 0.75, color: "border" },
              radius: 6,
            },
            text("diagMeta", "TOPOLOGY · 2024 BASELINE", { color: "solar" }),
          ),
        ]),
      ),
    ]),
  }),
);

// ── Slide 12: 2030 Bidirectional Clean Grid — Semantic Diagram Morph ──────────
const gridDistributedPage = page(
  {
    id: "grid-distributed",
    theme: "midnight",
    fill: "canvas",
    bookmark: "12 — 2030 Bidirectional Clean Grid",
  },
  slideChrome({
    theme: "midnight",
    kicker: "11 · 2030 ARCHITECTURE · SEMANTIC DIAGRAM MORPH",
    title: "2030 Grids Rewire Around Clean Primary Power, Storage & AI Loads",
    slideNum: "12",
    body: stack({ gap: 12, align: "stretch" }, [
      flex(
        1,
        box(
          {
            id: "stage-card",
            clip: true,
            padding: [12, 16],
            fill: "card",
            stroke: { weight: 1, color: "border" },
            radius: 10,
            align: "stretch",
            valign: "stretch",
          },
          exhibit({
            title: text(
              "cardTitle",
              "2030 Bidirectional Clean Topology — Renewables, Storage & Flexible Demand",
            ),
            subtitle: text(
              "cardSub",
              "Solar & wind ascend to primary supply, four-hour storage balances the core, and EV + AI clusters join the bus",
            ),
            gap: 8,
            headerGap: 2,
            body: diagram(
              {
                id: "grid-diagram",
                connectors: [
                  edge({
                    from: port("gen-clean", "right"),
                    to: port("core", "left", 0.34),
                    route: "elbow",
                    stroke: { weight: 2.2, color: "solar" },
                    endArrow: "triangle",
                    labels: connectorLabel(
                      { segment: 0, at: 1.0, offset: { x: 0, y: -15 } },
                      diagramPill("Primary 53%", "solar"),
                    ),
                  }),
                  edge({
                    from: port("storage", "right"),
                    to: port("core", "left", 0.68),
                    route: "elbow",
                    stroke: { weight: 2.0, color: "storage" },
                    startArrow: "triangle",
                    endArrow: "triangle",
                    labels: connectorLabel(
                      { segment: 0, at: 1.0, offset: { x: 0, y: 15 } },
                      diagramPill("Bi-Dir Dispatch", "storage"),
                    ),
                  }),
                  bus({
                    from: port("core", "right"),
                    bend: ratioBend(0.62),
                    stroke: { weight: 2.2, color: "wind" },
                    endArrow: "triangle",
                    labels: connectorLabel(
                      { at: 0.5, offset: { x: 0, y: -16 } },
                      diagramPill("Smart Bus", "wind"),
                    ),
                    branches: [
                      busBranch(port("industrial", "left")),
                      busBranch(port("commercial", "left")),
                      busBranch(port("residential", "left")),
                      busBranch(port("ev-dc", "left")),
                    ],
                  }),
                ],
              },
              box(
                {
                  padding: [10, 14],
                  align: "stretch",
                  valign: "stretch",
                },
                row({ gap: 124, valign: "stretch" }, [
                  box(
                    { width: 192, align: "stretch", valign: "center" },
                    stack({ gap: 46, align: "stretch" }, [
                      gridNodeCard({
                        anchor: "gen-clean",
                        title: "Solar & Wind",
                        meta: "53% share · Primary supply",
                        accent: "solar",
                      }),
                      gridNodeCard({
                        anchor: "storage",
                        title: "Grid Battery Buffer",
                        meta: "4-hr peak shaving · Bi-dir",
                        accent: "storage",
                      }),
                    ]),
                  ),
                  box(
                    { width: 184, align: "stretch", valign: "center" },
                    gridNodeCard({
                      anchor: "core",
                      title: "Bi-Dir HVDC Hub",
                      meta: "AI-balanced 400 kV routing",
                      accent: "wind",
                    }),
                  ),
                  flex(
                    1,
                    box(
                      { align: "stretch", valign: "center" },
                      stack({ gap: 12, align: "stretch" }, [
                        gridNodeCard({
                          anchor: "industrial",
                          title: "Industrial Plants",
                          meta: "Electrified heat & H2",
                          accent: "wind",
                          compact: true,
                        }),
                        gridNodeCard({
                          anchor: "commercial",
                          title: "Commercial Microgrids",
                          meta: "Rooftop + V2G return",
                          accent: "wind",
                          compact: true,
                        }),
                        gridNodeCard({
                          anchor: "residential",
                          title: "Smart Homes",
                          meta: "Heat pumps & rooftop",
                          accent: "wind",
                          compact: true,
                        }),
                        gridNodeCard({
                          anchor: "ev-dc",
                          title: "EV Fleet & AI Clusters",
                          meta: "Flexible 24/7 demand",
                          accent: "storage",
                          compact: true,
                        }),
                      ]),
                    ),
                  ),
                ]),
              ),
            ),
          }),
        ),
      ),
      box(
        {
          id: "topology-bar",
          clip: true,
          padding: [10, 16],
          fill: "cardRaised",
          stroke: { weight: 1, color: "wind" },
          radius: 9,
          align: "stretch",
        },
        row({ gap: 12, valign: "center" }, [
          box(
            { width: 32, height: 32 },
            image("gridEmblem", { id: "grid-emblem", fit: "contain" }),
          ),
          flex(
            1,
            text("body", [
              strong("2030 equilibrium: "),
              "Paired solar, storage, and flexible EV and AI loads turn volatility into dispatchable resilience across the grid.",
            ]),
          ),
          box(
            {
              padding: [5, 10],
              fill: "windDeep",
              stroke: { weight: 0.9, color: "wind" },
              radius: 6,
            },
            text("diagMeta", "TOPOLOGY · 2030 TARGET", { color: "wind" }),
          ),
        ]),
      ),
    ]),
  }),
);

export const morphShowcaseDoc: BuiltDocument = builtDocument({
  spec: document({
    metadata: {
      title: "Solstice Energy — The Clean Power Inflection (2024–2030)",
      author: "f10",
      subject:
        "Cohesive editorial showcase of f10 slide-to-slide vector, semantic chart, cross-family closed-contour, optical dolly, and diagram morph transitions",
    },
    defaultPageSize: { width: PAGE_W, height: PAGE_H },
    themes: {
      midnight,
      daylight,
    },
    defaultTheme: "midnight",
    pages: [
      coverPage,
      ranking2024Page,
      ranking2030Page,
      shareDonutPage,
      costGrowthBubblePage,
      capexTotalsPage,
      capexStackedPage,
      capexRegionDonutPage,
      capexGroupedPage,
      capexTreemapPage,
      gridLegacyPage,
      gridDistributedPage,
    ],
  }),
  assets: {
    mark: assetFile("assets/solstice-mark.svg"),
    gridEmblem: assetFile("assets/solar-grid.svg"),
  },
});

export default morphShowcaseDoc;
