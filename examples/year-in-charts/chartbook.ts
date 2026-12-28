import {
  assetFile,
  barHighlight,
  barSeries,
  box,
  bridgeDelta,
  bridgeTotal,
  bubble,
  bubbleSeries,
  builtDocument,
  callout,
  chart,
  document,
  flex,
  footballField,
  footballFieldRange,
  groupedTreemap,
  growthArrow,
  horizontalBars,
  hRule,
  lineOverlay,
  lineSeries,
  link,
  multiScenarioLines,
  referenceLine,
  row,
  span,
  stack,
  stackedTimelineBars,
  strong,
  text,
  timelineBars,
  treemapGroup,
  treemapItem,
  varianceBridge,
  vRule,
  xBand,
  xReferenceLine,
  xyCallout,
  xyLineSeries,
  xyLines,
  xyPointMarker,
} from "f10-engine";
import type { BuiltDocument, NodeSpec } from "f10-engine";
import {
  AI_VALUE_AT_STAKE,
  ARENA_TRAJECTORIES,
  ARENA_YEARS,
  INVESTMENT_BY_ECONOMY,
  LEARNING_CURVES,
  OCCUPATIONAL_TRANSITIONS,
  RAMP_UP_CLUSTERS,
  RETURN_SENSITIVITY,
  WEALTH_DECOMPOSITION,
  WORKFORCE_BRIDGE,
} from "./data.ts";
import {
  backCoverPage,
  chartSpreadPage,
  coverPage,
  introPage,
  sectionDividerPage,
} from "./layout.ts";
import {
  EDITORIAL_COBALT_THEME,
  EDITORIAL_DARK_THEME,
  EDITORIAL_LIGHT_THEME,
  PAGE_HEIGHT_PT,
  PAGE_WIDTH_PT,
} from "./themes.ts";

function buildSpread1Body(): NodeSpec {
  return stack({ gap: 12, align: "stretch" }, [
    flex(
      1,
      chart(
        groupedTreemap({
          tiling: "columns",
          sort: "none",
          tileLabels: "nameAndValue",
          tilePercentBase: "group",
          groupLabels: "name",
          showGroupTotals: true,
          valueFmt: "{:.0f}",
          legendLoc: "none",
          groups: AI_VALUE_AT_STAKE.map((group) =>
            treemapGroup(
              group.label,
              group.items.map((item) => treemapItem(item.label, item.value)),
              { color: group.color },
            ),
          ),
        }),
        { id: "chart-ai-value-columns", label: "ai-value-columns" },
      ),
    ),
    hRule({ weight: 0.6, color: "border" }),
    row({ gap: 20, valign: "center" }, [
      stack({ gap: 1, align: "start" }, [
        text("statKicker", "Total enterprise value at stake"),
        text("statHero", [
          "54%  ",
          span({ size: 11, weight: 600, color: "cobalt" }, "·  $11.4 trillion"),
        ]),
      ]),
      box({ height: 30 }, vRule({ weight: 0.6, color: "border" })),
      flex(
        1,
        row(
          { gap: 16, valign: "center" },
          AI_VALUE_AT_STAKE.map((g) =>
            flex(
              1,
              stack({ gap: 1, align: "start" }, [
                text("statKicker", g.label),
                text("exhibitSubtitle", [strong(`${g.shareOfTotalPct}%`), " share of 54%"]),
              ]),
            ),
          ),
        ),
      ),
    ]),
  ]);
}

function buildSpread2Body(): NodeSpec {
  return chart(
    multiScenarioLines({
      categories: ARENA_YEARS,
      series: [
        lineSeries("AI compute & cloud arenas", ARENA_TRAJECTORIES.aiCompute, {
          color: "cobalt",
          emphasis: "primary",
          marker: "circle",
          markerPlacement: "last",
        }),
        lineSeries("Grid & electrification", ARENA_TRAJECTORIES.gridElectrification, {
          color: "royalNavy",
          emphasis: "secondary",
          marker: "none",
        }),
        lineSeries("Industrial software", ARENA_TRAJECTORIES.industrialSoftware, {
          color: "cerulean",
          emphasis: "secondary",
          marker: "none",
        }),
        lineSeries("Non-arena peer median", ARENA_TRAJECTORIES.nonArenaPeers, {
          color: "slate",
          emphasis: "muted",
          lineStyle: "dashed",
          marker: "none",
        }),
      ],
      forecastStart: 7,
      yLim: [0, 600],
      valueFmt: "{:.0f}%",
      tickUnits: "topOnly",
      axisSpine: "hidden",
      zeroBaseline: "visible",
      gridlines: "visible",
      tickMarks: "hidden",
      gapMode: "connect",
      interpolation: "smooth",
      endLabels: "nameAndValue",
      legendLoc: "none",
      marks: [
        callout({
          categoryIndex: 3,
          value: 202,
          text: "2022 reporting\nreclassification\nbridged cleanly",
          style: "plain",
          leaderStyle: "straight",
          pointer: "anchor",
          color: "cobalt",
        }),
        callout({
          categoryIndex: 6,
          value: 438,
          text: "4.4× 2019 base\nin six years",
          style: "plain",
          leaderStyle: "straight",
          pointer: "anchor",
          color: "midnight",
        }),
      ],
    }),
    { id: "chart-arena-trajectories", label: "arena-trajectories" },
  );
}

function buildSpread3Body(): NodeSpec {
  return chart(
    stackedTimelineBars({
      categories: WEALTH_DECOMPOSITION.categories,
      series: WEALTH_DECOMPOSITION.series.map((s) =>
        barSeries(s.name, s.values, {
          color: s.color,
          valueLabels: s.valueLabels,
        }),
      ),
      valueFmt: "{:+.1f}%",
      yLim: [-2.8, 11.2],
      showTotals: true,
      totalLabels: WEALTH_DECOMPOSITION.totals,
      segmentLabels: "fit",
      endLabels: "name",
      legendLoc: "none",
      valueAxis: "hidden",
      gridlines: "hidden",
      axisSpine: "hidden",
      zeroBaseline: "visible",
      tickMarks: "hidden",
      marks: [
        growthArrow({
          startIndex: 0,
          endIndex: 2,
          startValue: 5.6,
          endValue: 8.8,
          label: "+1.9pp net CAGR",
          color: "midnight",
          style: "plain",
        }),
        callout({
          categoryIndex: 2,
          value: -1.5,
          text: "Cross-border borrowing\nsubtracted 1.5pp",
          style: "plain",
          leaderStyle: "straight",
          pointer: "anchor",
          color: "royalNavy",
        }),
      ],
    }),
    { id: "chart-wealth-decomposition", label: "wealth-decomposition" },
  );
}

function buildSpread4Body(): NodeSpec {
  return row({ gap: 16, valign: "stretch" }, [
    flex(
      1,
      stack({ gap: 6, align: "stretch" }, [
        text("panelHeading", "GROSS PRODUCTIVE INVESTMENT"),
        text("panelSubheading", "Proxy for current scale, $ trillion"),
        flex(
          1,
          chart(
            horizontalBars({
              categories: INVESTMENT_BY_ECONOMY.economies,
              values: INVESTMENT_BY_ECONOMY.grossTrillion,
              barColor: "royalNavy",
              highlightIndex: 0,
              highlightColor: "cobalt",
              xLim: [0, 6.2],
              valueFmt: "${:.1f}T",
              tickUnits: "topOnly",
              xAxisPosition: "top",
              gridlines: "visible",
              axisSpine: "hidden",
              zeroBaseline: "visible",
              tickMarks: "hidden",
              showValues: true,
              valueLabelPlacement: "insideEnd",
              legendLoc: "none",
              marks: [
                referenceLine(2.5, {
                  label: "Avg $2.5T",
                  lineStyle: "dashed",
                  color: "slateDark",
                }),
              ],
            }),
            { id: "chart-investment-gross", label: "investment-gross" },
          ),
        ),
      ]),
    ),
    vRule({ weight: 0.6, color: "border" }),
    flex(
      1,
      stack({ gap: 6, align: "stretch" }, [
        text("panelHeading", "NET PRODUCTIVE INVESTMENT"),
        text("panelSubheading", "After capital depreciation, $ trillion"),
        flex(
          1,
          chart(
            horizontalBars({
              categories: INVESTMENT_BY_ECONOMY.economies,
              values: INVESTMENT_BY_ECONOMY.netTrillion,
              barColor: "royalNavy",
              highlightIndex: 0,
              highlightColor: "cobalt",
              xLim: [0, 6.2],
              valueFmt: "${:.1f}T",
              tickUnits: "topOnly",
              xAxisPosition: "top",
              gridlines: "visible",
              axisSpine: "hidden",
              zeroBaseline: "visible",
              tickMarks: "hidden",
              showValues: true,
              valueLabelPlacement: "insideEnd",
              legendLoc: "none",
              marks: [
                callout({
                  categoryIndex: 1,
                  value: 1.1,
                  text: "US net investment drops\n78% after depreciation",
                  style: "plain",
                  leaderStyle: "straight",
                  pointer: "anchor",
                  color: "cobalt",
                }),
              ],
            }),
            { id: "chart-investment-net", label: "investment-net" },
          ),
        ),
      ]),
    ),
  ]);
}

function buildSpread5Body(): NodeSpec {
  return chart(
    footballField({
      style: "dumbbell",
      colorMode: "diverging",
      ranges: RETURN_SENSITIVITY.map((r) =>
        footballFieldRange(r.label, r.low, r.high, { midpoint: r.midpoint }),
      ),
      lowColor: "coral",
      highColor: "cobalt",
      midpointColor: "midnight",
      lowLabel: "Downside quartile",
      highLabel: "Upside quartile",
      midpointLabel: "Scenario median",
      xLim: [-3.5, 12],
      valueFmt: "{:.1f}%",
      tickUnits: "topOnly",
      xAxisPosition: "top",
      gridlines: "visible",
      axisSpine: "hidden",
      zeroBaseline: "visible",
      tickMarks: "visible",
      showValues: true,
      legendLoc: "top",
      marks: [
        referenceLine(5.8, {
          label: "25-yr historical median (5.8%)",
          lineStyle: "dashed",
          color: "slateDark",
        }),
        callout({
          categoryIndex: 5,
          value: 2.8,
          text: "Weakest upside:\ncapped at 2.8%",
          style: "plain",
          leaderStyle: "straight",
          pointer: "anchor",
          color: "coral",
        }),
      ],
    }),
    { id: "chart-return-dumbbell", label: "return-dumbbell" },
  );
}

function buildSpread6Body(): NodeSpec {
  return chart(
    bubble({
      series: RAMP_UP_CLUSTERS.map((cluster) =>
        bubbleSeries(cluster.name, cluster.points, { color: cluster.color }),
      ),
      xScale: "log10",
      xLim: [0.55, 25],
      yLim: [15, 102],
      xAxisLabel: "Ramp-up factor (log scale)",
      yAxisLabel: "Concentration index",
      xValueFmt: "{:.1f}×",
      yValueFmt: "{:.0f}",
      xAxisPosition: "top",
      gridlines: "both",
      xSpine: "visible",
      ySpine: "hidden",
      zeroBaseline: "none",
      tickMarks: "x",
      sizeLabel: "US imports ($B)",
      sizeFmt: "${:.0f}B",
      sizeMax: 200,
      sizeLegendLoc: "top",
      sizeLegendStyle: "nested",
      fillOpacity: 0.84,
      legendLoc: "bottom",
      legendNcol: 2,
      marks: [
        xReferenceLine(1.0, {
          label: "1× recent peak",
          lineStyle: "dashed",
          color: "midnight",
        }),
        xBand(5.0, 25.0, {
          label: "High expansion zone (>5×)",
          color: "cobalt",
          opacity: 0.06,
        }),
      ],
    }),
    { id: "chart-rampup-bubble", label: "rampup-bubble" },
  );
}

function buildSpread7Body(): NodeSpec {
  return chart(
    xyLines({
      series: [
        xyLineSeries("AI inference tokens", LEARNING_CURVES.aiInference, {
          color: "cobalt",
          emphasis: "primary",
          marker: "circle",
          markerPlacement: "endpoints",
        }),
        xyLineSeries("Grid LFP batteries", LEARNING_CURVES.lfpBatteries, {
          color: "teal",
          emphasis: "primary",
          marker: "square",
          markerPlacement: "endpoints",
        }),
        xyLineSeries("Utility solar PV", LEARNING_CURVES.utilitySolar, {
          color: "royalNavy",
          emphasis: "secondary",
          marker: "none",
        }),
        xyLineSeries("Gas turbines (mature)", LEARNING_CURVES.gasTurbines, {
          color: "slate",
          emphasis: "muted",
          lineStyle: "dashed",
          marker: "none",
        }),
      ],
      xScale: "log10",
      yScale: "log10",
      xLim: [0.8, 1500],
      yLim: [0.6, 140],
      xAxisLabel: "Cumulative global deployment (indexed, log scale)",
      yAxisLabel: "Real unit cost (initial = 100, log scale)",
      interpolation: "smooth",
      gridlines: "both",
      xSpine: "visible",
      ySpine: "visible",
      zeroBaseline: "none",
      tickMarks: "both",
      endLabels: "name",
      legendLoc: "none",
      marks: [
        xyPointMarker({
          x: 70,
          y: 5.8,
          shape: "diamond",
          color: "cobalt",
        }),
        xyCallout({
          x: 70,
          y: 5.8,
          text: "Architecture leap\naccelerates cost drop",
          style: "plain",
          leaderStyle: "straight",
          pointer: "anchor",
          color: "cobalt",
        }),
        xyCallout({
          x: 120,
          y: 16.5,
          text: "LFP storage reaches\nutility parity",
          style: "plain",
          leaderStyle: "straight",
          pointer: "anchor",
          color: "teal",
        }),
      ],
    }),
    { id: "chart-learning-curves", label: "learning-curves" },
  );
}

function buildSpread8Body(): NodeSpec {
  return chart(
    timelineBars({
      categories: OCCUPATIONAL_TRANSITIONS.categories,
      values: OCCUPATIONAL_TRANSITIONS.annualThousand,
      forecastStart: 5,
      actualColor: "slate",
      forecastColor: "cobalt",
      actualLabel: "Historical 3-year average",
      forecastLabel: "Projected next decade",
      highlights: [barHighlight([3], "royalNavy", { label: "COVID-19 shock" })],
      yLim: [0, 1020],
      valueFmt: "{:,.0f}",
      showValues: true,
      valueLabelPlacement: "insideEnd",
      valueAxis: "hidden",
      gridlines: "hidden",
      axisSpine: "hidden",
      zeroBaseline: "visible",
      tickMarks: "hidden",
      legendLoc: "top",
      marks: [
        referenceLine(215, {
          label: "215k non-COVID average",
          lineStyle: "dashed",
          color: "slateDark",
        }),
        callout({
          categoryIndex: 3,
          value: 788,
          text: "COVID\nspike",
          style: "plain",
          leaderStyle: "straight",
          pointer: "label",
          color: "royalNavy",
        }),
        growthArrow({
          startIndex: 4,
          endIndex: 5,
          startValue: 215,
          endValue: 770,
          label: "3.6× baseline",
          color: "cobalt",
          style: "plain",
        }),
        lineOverlay({
          values: OCCUPATIONAL_TRANSITIONS.retrainingSharePct,
          axis: {
            type: "secondary",
            axisLabel: "Retraining share of payroll",
            valueFmt: "{:.1f}%",
            yLim: [0, 5.2],
          },
          label: "Retraining payroll share",
          color: "teal",
          interpolation: "smooth",
          emphasis: "primary",
          marker: "circle",
          markerPlacement: "last",
        }),
      ],
    }),
    { id: "chart-transitions-bars", label: "transitions-bars" },
  );
}

function buildSpread9Body(): NodeSpec {
  return chart(
    varianceBridge({
      steps: WORKFORCE_BRIDGE.map((step) =>
        step.kind === "total"
          ? bridgeTotal(step.label, step.value, {
              ...(step.color !== undefined ? { color: step.color } : {}),
              ...(step.valueLabel !== undefined ? { valueLabel: step.valueLabel } : {}),
            })
          : bridgeDelta(step.label, step.value, {
              ...(step.color !== undefined ? { color: step.color } : {}),
              ...(step.valueLabel !== undefined ? { valueLabel: step.valueLabel } : {}),
            }),
      ),
      totalColor: "slate",
      yLim: [125, 182],
      valueFmt: "{:.1f}M",
      showValues: true,
      valueLabelPlacement: "insideCenter",
      valueAxis: "hidden",
      gridlines: "hidden",
      axisSpine: "hidden",
      zeroBaseline: "hidden",
      tickMarks: "hidden",
      legendLoc: "none",
      marks: [
        growthArrow({
          startIndex: 0,
          endIndex: 5,
          startValue: 162.0,
          endValue: 168.5,
          label: "+6.5M net jobs (+4.0%)",
          color: "cobalt",
          style: "plain",
        }),
        callout({
          categoryIndex: 1,
          value: 147.2,
          text: "Routine clerical &\nadmin roles shrink",
          style: "plain",
          leaderStyle: "straight",
          pointer: "anchor",
          color: "coral",
        }),
      ],
    }),
    { id: "chart-workforce-bridge", label: "workforce-bridge" },
  );
}

export default function buildYearInCharts(): BuiltDocument {
  const spec = document({
    metadata: {
      title: "Cairn Global Institute: 2026 in charts",
      author: "Cairn Global Institute",
      subject: "Editorial chartbook showcasing f10's chart typography, chrome, and scale upgrades",
    },
    defaultPageSize: { width: PAGE_WIDTH_PT, height: PAGE_HEIGHT_PT },
    themes: {
      light: EDITORIAL_LIGHT_THEME,
      dark: EDITORIAL_DARK_THEME,
      cobalt: EDITORIAL_COBALT_THEME,
    },
    defaultTheme: "light",
    pages: [
      // Page 1: Cover
      coverPage({
        id: "cover",
        bookmark: "Cover",
        coverImageKey: "coverHighways",
        dateLabel: "December 2026",
        subtitle:
          "Selected data visualizations exploring AI,\ncapital formation, energy, and work in 2026.",
      }),

      // Page 2: Opening Essay
      introPage({
        id: "intro",
        bookmark: "Introduction",
        paragraphs: [
          [
            strong("AI's advance"),
            " will leave few sectors untouched, yet it was not the only force reshaping the global economy in 2026. Research across our practice traced how software and silicon are concentrating corporate value even as supply chains and power grids adjust at physical-world speed.",
          ],
          [
            "Productive investment diverged sharply across major economies, while paper asset gains continued to outrun real capital formation. In manufacturing and clean infrastructure, steep deployment learning curves met concentrated upstream bottlenecks.",
          ],
          [
            "In labor markets, net job creation over the coming decade can still exceed automation displacement, but only through a sustained wave of occupational transitions. The nine exhibits ahead—grouped into ",
            link("#sec-tech", "four core research themes"),
            "—highlight our defining findings from a remarkable year.",
          ],
        ],
      }),

      // Page 3: Section 1 Divider
      sectionDividerPage({
        id: "sec-tech",
        bookmark: "1. Technologies and markets",
        title: "Technologies and\nmarkets of the future",
        subtitle: "Examining the next arenas of enterprise value and competitive separation",
      }),

      // Page 4: Spread 1 — Columnar groupedTreemap
      chartSpreadPage({
        id: "spread-ai-value",
        bookmark: "AI value at stake",
        sidebar: [
          [
            strong("Efficiency accounts for under 40 percent of AI's value at stake."),
            " By 2035, enterprise AI deployment could put roughly ",
            span({ color: "cobalt", weight: 500 }, "$11.4 trillion of annual value"),
            " in play—equivalent to 54 percent of 2025 corporate value added.",
          ],
          "Internal company efficiency drives 39 percent of that pool, led by automating cognitive workflows at 13 percentage points. Yet cost reductions alone are easily competed away as rivals adopt equivalent models.",
          "Better customer propositions (44 percent) and ecosystem shifts (17 percent) represent the larger, more durable prize—built on proprietary data, workflow integration, and institutional trust.",
        ],
        headline:
          "Company efficiency is less than 40 percent of AI's value at stake; customer propositions and ecosystem shifts drive the rest.",
        subtitle: [
          strong("Enterprise AI value at stake by mechanism"),
          ", by 2035, % of 2025 corporate value added",
        ],
        body: buildSpread1Body(),
        source:
          "Source: The business value of enterprise AI, Cairn Global Institute, December 2026",
      }),

      // Page 5: Spread 2 — Smooth focus-vs-context multiScenarioLines
      chartSpreadPage({
        id: "spread-arenas",
        bookmark: "Future arenas growth",
        sidebar: [
          [
            strong("Frontier compute arenas have pulled decisively away from the broader market."),
            " Indexed to 2019, revenues across ",
            span({ color: "cobalt", weight: 500 }, "AI compute and cloud infrastructure"),
            " expanded more than fourfold by 2025, while grid electrification more than doubled.",
          ],
          "Even through a 2022 segment reclassification pause, capital intensity and software pull-through kept compounding ahead of legacy peers. Non-arena corporate revenues grew roughly one-quarter as fast over the same span.",
          "With growth concentrated in a narrow set of capital-heavy ecosystems, portfolio allocation and supplier positioning matter far more than broad cyclical timing.",
        ],
        headline:
          "AI compute and grid arenas expanded more than twice as fast as legacy corporate peers.",
        subtitle: [
          strong("Cumulative revenue index by corporate arena"),
          ", 2019–26E, % of 2019 revenue base (2019 = 100%)",
        ],
        body: buildSpread2Body(),
        source: "Source: Arenas of industrial compounding, Cairn Global Institute, March 2026",
      }),

      // Page 6: Section 2 Divider
      sectionDividerPage({
        id: "sec-capital",
        bookmark: "2. Capital and prosperity",
        title: "Capital, wealth,\nand competitiveness",
        subtitle: "Tracking real productive investment, balance sheets, and long-run returns",
      }),

      // Page 7: Spread 3 — Stacked bars with right-edge PAV endLabels + dual-metric labels
      chartSpreadPage({
        id: "spread-wealth",
        bookmark: "Global wealth growth",
        sidebar: [
          [
            strong("Household net worth hit a record, yet most recent gains arrived on paper."),
            " Only one-fifth of global wealth expansion between 2021 and 2025 reflected net new real investment—down from more than one-third in the prior decade.",
          ],
          "Nearly 60 percent stemmed from valuation re-rating above general inflation, even as cross-border net borrowing subtracted 1.5 percentage points from headline compounding.",
          [
            span({ color: "cobalt", weight: 500 }, "Outsized balance sheets"),
            " typically resolve via productivity acceleration, prolonged inflation, or asset valuation resets—each carrying distinct policy trade-offs.",
          ],
        ],
        headline: "Most global household wealth growth since 2021 was generated on paper.",
        subtitle: [
          strong("Decomposition of global household net worth growth"),
          ", annualized CAGR, % (share of net CAGR)",
        ],
        body: buildSpread3Body(),
        source: "Source: The global balance sheet 2026, Cairn Global Institute, July 2026",
      }),

      // Page 8: Spread 4 — Paired top-axis horizontalBars with insideEnd labels
      chartSpreadPage({
        id: "spread-investment",
        bookmark: "Productive investment",
        sidebar: [
          [
            strong(
              "China leads global productive investment by a wide margin—especially in net terms.",
            ),
            " Its $5.9 trillion annual gross capital formation exceeds the United States ($5.1 trillion) and the EU-27 ($3.1 trillion).",
          ],
          "Once depreciation and replacement of aging stock are deducted, the divergence sharpens dramatically: China adds four times as much net productive capital each year as the United States and six times as much as Europe.",
          [
            span({ color: "cobalt", weight: 500 }, "Sustained net additions"),
            " compound industrial cost advantages across grid equipment, clean manufacturing, and advanced logistics.",
          ],
        ],
        headline:
          "China's lead in productive investment widens sharply once capital depreciation is deducted.",
        subtitle: [
          strong("Gross and net productive investment by economy"),
          ", 2025 or latest available, $ trillion at market exchange rates",
        ],
        body: buildSpread4Body(),
        source:
          "Source: Catalyzing competitiveness: Where capital deepens, Cairn Global Institute, June 2026",
      }),

      // Page 9: Spread 5 — Diverging dumbbell footballField
      chartSpreadPage({
        id: "spread-returns",
        bookmark: "Return sensitivity",
        sidebar: [
          [
            strong("Only broad-based productivity acceleration sustains historical real returns."),
            " Across six macroeconomic scenarios for the next decade, dispersion between top- and bottom-quartile markets widens sharply whenever balance sheets unwind.",
          ],
          "Under a productivity-led expansion, median real equity returns reach 7.8 percent—two percentage points above the 25-year norm. By contrast, persistent inflation or an AI capex overbuild pulls median real compounding below 3 percent.",
          "A simultaneous valuation correction and trade fragmentation pulls median returns near zero and pushes downside-quartile outcomes to -2.4 percent.",
        ],
        headline:
          "Productivity acceleration is the only macro path lifting 10-year real returns above historical norms.",
        subtitle: [
          strong("Projected 10-year real equity return range by scenario"),
          ", % annualized (interquartile range and median)",
        ],
        body: buildSpread5Body(),
        source:
          "Source: Balance sheets and long-run capital returns, Cairn Global Institute, August 2026",
      }),

      // Page 10: Section 3 Divider
      sectionDividerPage({
        id: "sec-supply",
        bookmark: "3. Connections and resources",
        title: "Global connections\nand resources",
        subtitle: "Mapping supply-chain expansion thresholds and industrial learning curves",
      }),

      // Page 11: Spread 6 — Log10 bubble plot with top axis & nested concentric size legend
      chartSpreadPage({
        id: "spread-rampup",
        bookmark: "Manufacturing ramp-up",
        sidebar: [
          [
            strong(
              "Replacing exposed manufactured imports would require multi-fold domestic expansion.",
            ),
            " Products sitting past the ",
            span({ color: "cobalt", weight: 500 }, "5× ramp-up threshold"),
            "—from laptops and AI servers to active pharmaceutical ingredients—combine high import scale with tightly concentrated upstream suppliers.",
          ],
          "Doubling domestic manufacturing output on average hides extreme category tails: building sufficient local capacity for compute hardware, solar wafers, and apparel would require five to seventeen times recent peak production.",
          "Resilience strategies therefore hinge on selective diversification rather than across-the-board autarky.",
        ],
        headline:
          "With ramp-up factors above 5×, categories from pharma inputs to servers require huge capacity expansion.",
        subtitle: [
          strong("Sustained domestic ramp-up factor vs. supplier concentration"),
          ", 2025 (bubble area = US import volume)",
        ],
        body: buildSpread6Body(),
        source: "Source: Ramping up industrial capacity, Cairn Global Institute, May 2026",
      }),

      // Page 12: Spread 7 — Log-log smooth xyLines
      chartSpreadPage({
        id: "spread-learning",
        bookmark: "Technology learning curves",
        sidebar: [
          [
            strong(
              "Modular clean energy and inference silicon keep sliding down steep log-log cost curves.",
            ),
            " Across three orders of magnitude of cumulative deployment, real unit costs for ",
            span({ color: "cobalt", weight: 500 }, "AI inference and LFP storage"),
            " fell by 90 to 99 percent.",
          ],
          "Utility-scale solar PV followed a closely parallel modular trajectory, whereas large bespoke thermal turbines flattened once mature plant designs converged.",
          "Because learning compounds with unit count rather than calendar time, deployment scale itself becomes the decisive cost moat.",
        ],
        headline:
          "Modular compute, batteries, and solar maintain steep cost declines across orders of magnitude of scale.",
        subtitle: [
          strong("Real unit cost vs. cumulative global deployment"),
          ", log-log index (initial commercial deployment = 100)",
        ],
        body: buildSpread7Body(),
        source:
          "Source: Scale economics in compute and clean power, Cairn Global Institute, October 2026",
      }),

      // Page 13: Section 4 Divider
      sectionDividerPage({
        id: "sec-work",
        bookmark: "4. Human potential",
        title: "Human potential\nand work in motion",
        subtitle: "Preparing labor markets for sustained occupational mobility and net job growth",
      }),

      // Page 14: Spread 8 — Highlighted timelineBars + secondary smooth lineOverlay
      chartSpreadPage({
        id: "spread-transitions",
        bookmark: "Occupational transitions",
        sidebar: [
          [
            strong(
              "Roughly 770,000 US workers may need to switch occupations annually—3.6× the prior norm.",
            ),
            " Between 2010 and 2018, roughly ",
            span({ color: "cobalt", weight: 500 }, "215,000 workers per year"),
            " made major occupational leaps in non-pandemic periods.",
          ],
          "The labor market absorbed a comparable surge during 2019–21, yet that episode lasted barely three years. AI-era reallocation looks likely to persist across a full decade.",
          "Absorbing that velocity smoothly implies more than doubling corporate retraining investment as a share of total payroll.",
        ],
        headline:
          "Annual US occupational transitions could average 770,000 over the next decade—3.6× historical norms.",
        subtitle: [
          strong("Workers transitioning across occupational groups"),
          ", annual average (thousand) vs. retraining share of payroll (%)",
        ],
        body: buildSpread8Body(),
        source:
          "Source: Workforce in motion: Skills and pathways to future jobs, Cairn Global Institute, September 2026",
      }),

      // Page 15: Spread 9 — Variance bridge with per-step colors & insideCenter dual-metric labels
      chartSpreadPage({
        id: "spread-workforce-bridge",
        bookmark: "Net job creation walk",
        sidebar: [
          [
            strong(
              "Net job creation can still outpace automation displacement by 6.5 million roles.",
            ),
            " While roughly 14.8 million routine clerical and administrative positions face automation pressure by 2035, demand expansion across ",
            span({ color: "cobalt", weight: 500 }, "AI-native STEM, healthcare, and grid buildout"),
            " generates 21.3 million new roles.",
          ],
          "The challenge is therefore not an aggregate shortage of work, but a structural mismatch in skills, credentials, and regional mobility.",
          "Regions that pair employer-led apprenticeships with portable credentials capture the upside fastest.",
        ],
        headline:
          "Expanding demand in STEM, care, and infrastructure more than offsets automation displacement by 2035.",
        subtitle: [
          strong("Projected US employment bridge by demand driver"),
          ", 2025–35E, millions of workers (axis starts at 125M)",
        ],
        body: buildSpread9Body(),
        source:
          "Source: Agents, demographics, and the 2035 labor ledger, Cairn Global Institute, November 2026",
      }),

      // Page 16: Back Cover
      backCoverPage({
        id: "back-cover",
        bookmark: "Colophon",
        lines: [
          { style: "colophonHeading", runs: "Cairn Global Institute" },
          { style: "colophonBody", runs: "December 2026" },
          {
            style: "colophonBody",
            runs: "Editorial chartbook showcase compiled deterministically in TypeScript with f10.",
            gapBefore: 14,
          },
          {
            style: "colophonBody",
            runs: [
              "Jump back to ",
              link("#cover", "Cover"),
              "  ·  ",
              link("#sec-tech", "Technologies"),
              "  ·  ",
              link("#sec-capital", "Capital"),
              "  ·  ",
              link("#sec-supply", "Resources"),
              "  ·  ",
              link("#sec-work", "Human potential"),
            ],
            gapBefore: 18,
          },
          {
            style: "colophonBody",
            runs: "All exhibits render natively to vector PDF 1.7, editable OOXML PPTX, and deterministic PNG using bundled Newsreader and Instrument Sans variable fonts.",
            gapBefore: 18,
          },
        ],
      }),
    ],
  });

  return builtDocument({
    spec,
    assets: {
      coverHighways: assetFile("assets/cover-highways.jpg"),
    },
  });
}
