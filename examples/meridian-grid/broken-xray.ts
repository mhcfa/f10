import {
  box,
  builtDocument,
  callout,
  chart,
  document,
  extendTheme,
  flex,
  fr,
  grid,
  gridItem,
  hRule,
  lineSeries,
  multiScenarioLines,
  pt,
  referenceLine,
  row,
  stack,
  strong,
  text,
  timelineBars,
  vRule,
} from "f10-engine";
import type { BuiltDocument, NodeSpec } from "f10-engine";
import { ANNUAL, COMPANY, DISCLAIMER_TEXT, SCENARIOS, THESIS_PILLARS } from "./data.ts";
import { FORMAT_METRICS, slidePage } from "./layout.ts";
import { DECK_LIGHT_THEME } from "./themes.ts";

const panel = (badge: string, heading: string, caption: string, content: NodeSpec): NodeSpec =>
  box(
    {
      fill: "cardFill",
      stroke: { weight: 0.65, color: "borderStrong" },
      radius: 4,
      padding: [10, 12],
      align: "stretch",
      valign: "stretch",
    },
    stack({ gap: 6, align: "stretch" }, [
      row({ justify: "space-between", valign: "center", gap: 8 }, [
        flex(1, text("moduleTitle", heading)),
        box(
          {
            fill: "surface",
            stroke: { weight: 0.45, color: "accent" },
            padding: [2, 6],
            radius: 2,
          },
          text("mono", badge, { color: "accent" }),
        ),
      ]),
      text("subtitle", caption),
      hRule({ weight: 0.45, color: "borderLight", style: "dashed" }),
      content,
    ]),
  );

// ── Page 1: OVERFLOW (v & h), UNBOUNDED_SIZE, GRID_COLLISION, GRID_OUT_OF_BOUNDS
const page1 = slidePage(
  "16:9",
  {
    id: "xray-layout",
    bookmark: "01 Layout & Grid Diagnostics",
    top: {
      left: { kind: "branding", title: COMPANY.name, subtitle: "X-Ray Diagnostic Stress Harness" },
      right: "INTENTIONAL ERRORS",
    },
    bottom: {
      kind: "footer",
      note: "Strict f10 render must exit 1 (EMIT_BLOCKED) and write no file; --debug renders pasteboard overlays.",
      cite: COMPANY.author,
      credit: COMPANY.analyst,
      pageNumber: "pageOfTotal",
    },
    eyebrow: "Diagnostic X-Ray  |  Page 1 of 2",
    title: "Layout, Boundedness & Grid Placement Diagnostics",
    lead: "Deliberately triggers OVERFLOW (vertical ~N lines & horizontal), UNBOUNDED_SIZE, GRID_COLLISION, and GRID_OUT_OF_BOUNDS.",
    titleBand: "auto",
  },
  grid(
    {
      columns: [fr(1), fr(1)],
      rows: [fr(1), fr(1)],
      colGap: 18,
      rowGap: 16,
      align: "stretch",
      valign: "stretch",
      label: "xray-p1-grid",
    },
    [
      // 1. Vertical text OVERFLOW (~N lines)
      panel(
        "OVERFLOW (v)",
        "1. Vertical Text Overflow (~N lines)",
        "Long serif/sans narrative trapped inside a fixed 44pt box height.",
        stack({ gap: 8, align: "start" }, [
          box(
            {
              width: 390,
              height: 44,
              fill: "canvas",
              stroke: { weight: 0.6, color: "borderStrong" },
              padding: [5, 8],
              label: "err-box-v-overflow",
            },
            text(
              "body",
              `${COMPANY.legalName} (${COMPANY.ticker}) FY 2026E revenue is projected at $${ANNUAL.revenue[4].toLocaleString("en-US")}M across ${COMPANY.deployedSites} utility sites. ${THESIS_PILLARS[0].body} ${THESIS_PILLARS[1].body} ${THESIS_PILLARS[2].body}`,
              { label: "err-text-v-overflow" },
            ),
          ),
        ]),
      ),

      // 2. Horizontal OVERFLOW (row auto + unbreakable word)
      panel(
        "OVERFLOW (h)",
        "2. Horizontal Auto-Row & Word Overflow",
        "Bare auto slots in row never shrink-wrap; unbreakable tokens overflow narrow boxes.",
        stack({ gap: 14, align: "start" }, [
          box(
            {
              width: 260,
              fill: "canvas",
              stroke: { weight: 0.6, color: "borderStrong" },
              padding: [6, 8],
              label: "err-row-bounds",
            },
            row({ gap: 12, label: "err-row-h-overflow" }, [
              text("body", strong(`${COMPANY.name} (${COMPANY.ticker})`)),
              text("body", `Spot $${COMPANY.spotPrice.toFixed(2)}`),
              text("body", `Target $${COMPANY.targetPrice12m.toFixed(2)}`),
              text("body", `EV $${COMPANY.enterpriseValueM.toLocaleString("en-US")}M`),
            ]),
          ),
          box(
            {
              width: 110,
              fill: "canvas",
              stroke: { weight: 0.6, color: "borderStrong" },
              padding: [5, 8],
              label: "err-word-bounds",
            },
            text("mono", "MERIDIAN_GRID_SYSTEMS_UNBREAKABLE_IDENTIFIER", {
              label: "err-word-h-overflow",
            }),
          ),
        ]),
      ),

      // 3. UNBOUNDED_SIZE (chart & vRule on unbounded vertical axis)
      panel(
        "UNBOUNDED_SIZE",
        "3. Unbounded Vertical Axis Recovery",
        "Direct chart in an auto stack slot and vRule in valign:center row lack bounded height.",
        stack({ gap: 10, align: "stretch", label: "err-unbounded-parent" }, [
          chart(
            timelineBars({
              categories: ANNUAL.categories,
              values: ANNUAL.revenue,
              valueFmt: "${:,.0f}",
            }),
            { label: "err-unbounded-chart" },
          ),
          box(
            {
              fill: "canvas",
              stroke: { weight: 0.5, color: "borderLight" },
              padding: [6, 10],
            },
            row({ gap: 10, valign: "center", label: "err-unbounded-row" }, [
              text("mono", `Backlog: $${COMPANY.backlogB.toFixed(1)}B`),
              vRule({ weight: 1, color: "accent", label: "err-unbounded-vrule" }),
              text("mono", `GridOS ARR: $${COMPANY.gridOsArrM}M`),
            ]),
          ),
        ]),
      ),

      // 4. GRID_COLLISION & GRID_OUT_OF_BOUNDS
      panel(
        "GRID_*",
        "4. Grid Collision & Out-of-Bounds",
        "3-column x 2-row explicit grid with overlapping pin and out-of-bounds spans.",
        grid(
          {
            columns: [fr(1), fr(1), fr(1)],
            rows: [pt(44), pt(44)],
            gap: 6,
            align: "stretch",
            valign: "stretch",
            label: "err-broken-grid",
          },
          [
            gridItem(
              { col: 0, row: 0, colSpan: 2, rowSpan: 1 },
              box(
                {
                  fill: "surface",
                  stroke: { weight: 0.6, color: "primary" },
                  padding: [4, 6],
                  label: "ok-grid-anchor",
                },
                text("mono", "Anchor (0,0 2x1) — OK"),
              ),
            ),
            gridItem(
              { col: 1, row: 0, colSpan: 2, rowSpan: 1 },
              box(
                {
                  fill: "canvas",
                  stroke: { weight: 0.8, color: "accent" },
                  padding: [4, 6],
                  label: "err-grid-collision",
                },
                text("mono", "Collides (1,0 2x1)"),
              ),
            ),
            gridItem(
              { col: 2, row: 1, colSpan: 2, rowSpan: 1 },
              box(
                {
                  fill: "canvas",
                  stroke: { weight: 0.8, color: "accent" },
                  padding: [4, 6],
                  label: "err-grid-oob-col",
                },
                text("mono", "OOB col (2,1 2x1)"),
              ),
            ),
            gridItem(
              { col: 0, row: 2, colSpan: 1, rowSpan: 1 },
              box(
                {
                  fill: "canvas",
                  stroke: { weight: 0.8, color: "accent" },
                  padding: [4, 6],
                  label: "err-grid-oob-row",
                },
                text("mono", "OOB row (0,2 1x1)"),
              ),
            ),
          ],
        ),
      ),
    ],
  ),
);

// ── Page 2: CHART_TOO_SMALL, CHART_LABEL_COLLISION, MISSING_GLYPH ───────────
const page2 = slidePage(
  "16:9",
  {
    id: "xray-charts-glyphs",
    bookmark: "02 Chart & Glyph Diagnostics",
    top: {
      left: { kind: "branding", title: COMPANY.name, subtitle: "X-Ray Diagnostic Stress Harness" },
      right: "INTENTIONAL ERRORS",
    },
    bottom: { kind: "disclaimer", runs: DISCLAIMER_TEXT },
    eyebrow: "Diagnostic X-Ray  |  Page 2 of 2",
    title: "Chart Viewport, Label Collision & Missing Glyph Diagnostics",
    lead: "Deliberately triggers CHART_TOO_SMALL, CHART_LABEL_COLLISION, and MISSING_GLYPH (unmapped CJK & symbol codepoints).",
    titleBand: "auto",
  },
  row({ gap: 18, valign: "stretch", label: "xray-p2-row" }, [
    // 5. CHART_TOO_SMALL
    flex(
      0.85,
      panel(
        "CHART_TOO_SMALL",
        "5. Sub-Minimum plotBox",
        "105x68pt viewport shrinks inner plotBox below 80x50pt minPlotSize.",
        stack({ gap: 12, align: "start" }, [
          box(
            {
              width: 105,
              height: 68,
              fill: "canvas",
              stroke: { weight: 0.6, color: "borderStrong" },
              align: "stretch",
              valign: "stretch",
              label: "err-tiny-chart-slot",
            },
            chart(
              timelineBars({
                categories: ANNUAL.categories,
                values: ANNUAL.revenue,
                forecastStart: ANNUAL.forecastStart,
                axisLabel: "USD Millions",
                valueFmt: "${:,.0f}",
                legendLoc: "top",
              }),
              { label: "err-chart-too-small" },
            ),
          ),
          text(
            "source",
            "When unclamped plotBox < ThemeSpec.chart.minPlotSize, the entire ChartScene clears and skips label-collision checks.",
          ),
        ]),
      ),
    ),

    // 6. CHART_LABEL_COLLISION
    flex(
      1.3,
      panel(
        "CHART_LABEL_COLLISION",
        "6. Overlapping Chart Labels",
        "Verbose valueFmt on narrow bar spacing + colliding reference lines.",
        stack({ gap: 12, align: "stretch" }, [
          box(
            {
              width: 180,
              height: 132,
              fill: "canvas",
              stroke: { weight: 0.5, color: "borderLight" },
              align: "stretch",
              valign: "stretch",
              label: "err-bar-collision-slot",
            },
            chart(
              timelineBars({
                categories: ANNUAL.categories,
                values: ANNUAL.revenue,
                forecastStart: ANNUAL.forecastStart,
                valueFmt: "US${:,.2f}M",
                showValues: true,
                legendLoc: "none",
              }),
              { label: "err-chart-bar-collision" },
            ),
          ),
          box(
            {
              height: 124,
              fill: "canvas",
              stroke: { weight: 0.5, color: "borderLight" },
              align: "stretch",
              valign: "stretch",
              label: "err-line-collision-slot",
            },
            chart(
              multiScenarioLines({
                categories: SCENARIOS.categories,
                valueFmt: "${:,.0f}",
                endLabels: "nameAndValue",
                legendLoc: "upperRight",
                series: SCENARIOS.series.map((s) => lineSeries(s.name, s.values)),
                marks: [
                  referenceLine(SCENARIOS.spotPrice, {
                    label: `Spot Price Benchmark $${SCENARIOS.spotPrice.toFixed(2)}/sh`,
                  }),
                  callout({
                    categoryIndex: 6,
                    value: SCENARIOS.series[2].values[6],
                    text: "Very Long Overlapping Scenario Callout Note For Base FY28E",
                  }),
                ],
              }),
              { label: "err-chart-line-collision" },
            ),
          ),
        ]),
      ),
    ),

    // 7. MISSING_GLYPH
    flex(
      0.95,
      panel(
        "MISSING_GLYPH",
        "7. Unmapped Codepoints",
        "Bundled Latin fonts lack CJK ideographs and geometric star glyphs.",
        stack({ gap: 12, align: "stretch" }, [
          box(
            {
              fill: "canvas",
              stroke: { weight: 0.6, color: "borderStrong" },
              padding: [8, 10],
              label: "err-cjk-box",
            },
            stack({ gap: 4 }, [
              text("kpiLabel", "CJK text (Instrument Sans — Latin only):"),
              text("body", `${COMPANY.name} — 电网储能系统 (FY26E: $${ANNUAL.revenue[4]}M)`, {
                label: "err-missing-glyph-cjk",
              }),
            ]),
          ),
          box(
            {
              fill: "canvas",
              stroke: { weight: 0.6, color: "borderStrong" },
              padding: [8, 10],
              label: "err-sym-box",
            },
            stack({ gap: 4 }, [
              text("kpiLabel", "Unmapped symbols:"),
              text("body", `Rating: ${COMPANY.rating} ★☆ (U+2605 / U+2606)`, {
                label: "err-missing-glyph-symbols",
              }),
            ]),
          ),
          text(
            "source",
            "Remediation: register a static CJK .ttf/.otf/.ttc via FontSet.register() or CLI --font, then append to theme.fonts via appendFallbackFonts().",
          ),
        ]),
      ),
    ),
  ]),
);

const xrayTheme = extendTheme(DECK_LIGHT_THEME, {
  fonts: { mono: ["JetBrains Mono"] },
  textStyles: {
    mono: { fontRole: "mono", size: 9, weight: 400, leading: 13.5, color: "body", tnum: true },
  },
});

const spec = document({
  metadata: {
    title: `${COMPANY.name} — Broken X-Ray Diagnostic Stress Document`,
    author: COMPANY.analyst,
    subject: "All 7 Pass 3 DiagnosticCodes",
  },
  defaultPageSize: FORMAT_METRICS["16:9"].pageSize,
  themes: { light: xrayTheme },
  defaultTheme: "light",
  pages: [page1, page2],
});

const doc: BuiltDocument = builtDocument({ spec });

export default doc;
