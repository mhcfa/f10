# Cairn Global Institute: 2026 in charts (`f10` editorial chartbook)

16-page US Letter landscape (`792×612pt`) editorial chartbook styled after flagship global research year-in-charts publications, built entirely on raw `f10-engine` primitives and bundled `Newsreader` + `Instrument Sans` variable fonts (plus one local cover photograph in `assets/`).

## Structure & Editorial Chart Features

| Pages        | Section / Spread           | Featured `f10` Chart Capabilities                                                                                                                                                                                                                                                                                                                                       |
| :----------- | :------------------------- | :---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 1–2          | Cover & Opening Essay      | 45/55 full-bleed photographic cover (`image` `fit: "cover"`) + midnight-navy (`#051C2C`) intro essay with internal `#sec-tech` jump link                                                                                                                                                                                                                                |
| 3, 6, 10, 13 | Four Section Dividers      | Full-bleed electric cobalt (`#1E4FFF`) theme switches with giant `Newsreader` display typography                                                                                                                                                                                                                                                                        |
| 4            | AI value at stake          | `groupedTreemap` with `tiling: "columns"`, `tilePercentBase: "group"`, `showGroupTotals: true`, wrapped outside column headers, clean white gutters, and multi-line (`\n`) tile labels (`10/10` fitted)                                                                                                                                                                 |
| 5            | Future arenas growth       | `multiScenarioLines` with `interpolation: "smooth"`, `gapMode: "connect"` interior null bridging, focus-vs-context `emphasis` (`primary`/`secondary`/`muted`), `markerPlacement: "last"`, `tickUnits: "topOnly"`, hidden spines, right-edge PAV `endLabels`, and borderless straight `callout` marks (`style: "plain"`, `leaderStyle: "straight"`, `pointer: "anchor"`) |
| 7            | Global wealth growth       | `stackedTimelineBars` with right-edge PAV `endLabels`, multi-line (`\n`) dual-metric `valueLabels` overrides (`+4.3\n(+59%)`), `totalLabels`, hidden value axis & gridlines with visible zero baseline, unboxed `growthArrow` (`style: "plain"`), and borderless straight `callout`                                                                                     |
| 8            | Productive investment      | Paired same-scale (`0..$6.2T`) `horizontalBars` with `xAxisPosition: "top"`, `tickUnits: "topOnly"`, `highlightIndex: 0`, WCAG auto-contrast `valueLabelPlacement: "insideEnd"` with automatic outside fallback, dashed `referenceLine`, and borderless straight `callout`                                                                                              |
| 9            | Return sensitivity         | `footballField` with `style: "dumbbell"`, `colorMode: "diverging"`, `xAxisPosition: "top"`, `tickUnits: "topOnly"`, `tickMarks: "visible"`, multi-line (`\n`) range labels, dashed `referenceLine`, and borderless straight `callout`                                                                                                                                   |
| 11           | Manufacturing ramp-up      | Semi-log `bubble` (`xScale: "log10"`) with `xAxisPosition: "top"`, minor log tick marks (`tickMarks: "x"`), concentric nested bubble size legend (`sizeLegendStyle: "nested"`), shared single-row `yAxisLabel`/`xAxisLabel`, multi-line point labels, `xReferenceLine`, and `xBand`                                                                                     |
| 12           | Technology learning curves | Log-log `xyLines` (`xScale: "log10"`, `yScale: "log10"`) with transformed-space `interpolation: "smooth"`, `emphasis` tiers, `markerPlacement: "endpoints"`, `tickMarks: "both"`, aligned right-edge `endLabels` (`4/4`), `xyPointMarker`, and borderless straight `xyCallout` marks                                                                                    |
| 14           | Occupational transitions   | `timelineBars` with `highlights` (`barHighlight`) + `forecastStart`, `valueLabelPlacement: "insideEnd"` (`7in/0out`), hidden primary axis & gridlines, `COVID\nspike` label-pointer `callout` (`pointer: "label"`), unboxed `growthArrow`, and smooth secondary-axis `lineOverlay`                                                                                      |
| 15           | Net job creation walk      | `varianceBridge` with per-step `color` overrides, multi-line `valueLabel` overrides, `valueLabelPlacement: "insideCenter"` (`6in/0out`), hidden axis & gridlines, unboxed `growthArrow`, and borderless straight `callout`                                                                                                                                              |
| 16           | Back Cover                 | Midnight-navy closing colophon with clickable internal section jump links                                                                                                                                                                                                                                                                                               |

## Commands

Build `f10` once (`pnpm build`), then run via `./dist/node/bin.js` (requires Node `>=22.18.0`; outputs under `out/` are gitignored):

```bash
# Audit layout geometry & diagnostics
./dist/node/bin.js check examples/year-in-charts/chartbook.ts -f summary
./dist/node/bin.js check examples/year-in-charts/chartbook.ts -f layout

# Render print-grade PDF & optional X-ray debug PDF
mkdir -p examples/year-in-charts/out
./dist/node/bin.js render examples/year-in-charts/chartbook.ts -o examples/year-in-charts/out/year-in-charts.pdf
./dist/node/bin.js render examples/year-in-charts/chartbook.ts --debug -o examples/year-in-charts/out/year-in-charts-debug.pdf

# Render editable 16-slide PPTX
./dist/node/bin.js render examples/year-in-charts/chartbook.ts -o examples/year-in-charts/out/year-in-charts.pptx \
  --font-map "Instrument Sans=Calibri" --font-map "Newsreader=Times New Roman"
```
