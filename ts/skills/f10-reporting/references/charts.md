# Charts Reference

Inspect full chart preset and mark option types in `node_modules/f10-engine/dist/builders-chart.d.ts` and `dist/spec.d.ts`. For `table`, `ValueFormatSpec`, and `exhibit`, see `references/tables-and-formatting.md`.

## 1. Shared Chart Rules, Capabilities & Frame Chrome

### `chart()` & Shared Rules

#### Wrapper, Theme & Domain Rules

- Wrapper and boundedness: `chart()` uses shared `BoxWrapperOptions` (`references/primitives-and-layout.md` Section 1: explicit `clip`, wrapper `align` and `valign` `"start"`) and requires both axes bounded, else `UNBOUNDED_SIZE` per `references/primitives-and-layout.md` Section 3.
- Axis limit forms: Canonical `chart()` and raw JSON require `{ min, max }` objects for `yLim`, `xLim`, and `lineOverlay.axis.yLim`; `[min, max]` tuples work only in preset builders and `lineOverlay()`.
- Active theme and chrome: The active scoped theme must define `ThemeSpec.chart` (`MISSING_CHART_THEME`; `references/themes-assets-and-runtime.md` Section 1); charts emit no outer title, subtitle, or source chrome, so compose with `exhibit()` per `references/tables-and-formatting.md` Section 3.
- Zero-size and clipped geometry: Zero-size or wholly out-of-range bars omit rect emission; explicit `yLim` or `xLim` clips plotted geometry without `OVERFLOW`, while out-of-range bar labels clamp unclipped.
- Auto-domain headroom: Vertical bar and bridge presets add `12%` headroom when `yLim` is omitted and outside value or total labels are enabled; `valueLabelPlacement` `"insideCenter"` or `"insideEnd"` disables this headroom.
- Lollipop headroom: `style: "lollipop"` keeps `12%` auto-domain headroom on `timelineBars` and `horizontalBars` regardless of `showValues`.
- Zero-headroom horizontal presets: Horizontal `"bar"` presets and `footballField` add no headroom and reserve exact measured margins.

#### Eager Pass 1 String & Format Validation

- Non-blank eager checks: Every supplied chart string must be non-blank, throwing `INVALID_VALUE`, and reject control characters with `CONTROL_CHARACTER`, even when unused such as `forecastLabel` without `forecastStart` or `sizeLabel` with `sizeLegendLoc: "none"`.
- Multi-line validation: Each `\n`-delimited line in multi-line display text must be non-blank (`INVALID_VALUE`), and legends flatten `\n` to `' '`.
- Single-line strings (`CONTROL_CHARACTER` on `\n`): `series[i].name`, `axisLabel`, `xAxisLabel`, `yAxisLabel`, `donut.centerValue`, `groupedTreemap` `group.label`, `growthArrow.label`, `sankey` `node.id`, `link.source`, `link.target`, and legend-only labels disallow `\n`.

Multi-line (`\n` allowed) chart display text fields:

| Chart family         | Multi-line fields                                                                                                                       |
| :------------------- | :-------------------------------------------------------------------------------------------------------------------------------------- |
| Categorical & range  | `categories[i]`, `varianceBridge.steps[i].label`, `footballField.ranges[i].label`                                                       |
| Callouts & XY points | `callout.text`, `xyCallout.text`, `scatter` and `bubble` point `label`                                                                  |
| Non-Cartesian        | `pie` and `donut` `slice.label` and `centerLabel`, `treemap` and `groupedTreemap` `item.label`, `sankey` `stage.label` and `node.label` |
| Per-datum overrides  | `valueLabels`, `totalLabels`, `valueLabel`                                                                                              |

- Eager format checks: Pass 1 validates every format spec (`valueFmt`, `xValueFmt`, `yValueFmt`, `sizeFmt`, `percentFmt`, secondary `lineOverlay.axis.valueFmt`; `references/tables-and-formatting.md` Section 2) against values, totals, shares, samples, and ticks even when labels are `"none"`, throwing `INVALID_CHART`.
- Stacked format coverage: On `stackedTimelineBars` and `stackedHorizontalBars`, per-segment `series[s].values[c]` check under `segmentLabels: "fit"` (and final-category non-zero segments check on `stackedTimelineBars` under `endLabels: "nameAndValue"`); `stackedArea` `"percent"` checks normalized `[0, 1]` shares and totals.

#### Shared Preset Options

- `forecastStart`: Valid on `timelineBars`, `stackedTimelineBars`, `multiScenarioLines`, and `stackedArea` (`u32 < categories.length`), shading the forecast zone, drawing a dashed divider when `> 0`, and tinting forecast ticks.
- `forecastStart` on `timelineBars`: Only `timelineBars` adds Actual and Forecast legend entries and tints forecast bars and value labels.
- `categoryTickStep`: Valid on all 6 vertical Cartesian presets (`u32 >= 1`), anchoring index `0` and rendering `idx % step === 0`.
- `categoryTickStep` validation: Pass 1 validates all category strings, while Pass 3 checks `MISSING_GLYPH` and tick collisions only on rendered ticks.
- `segmentLabels`: Defaults `"none"` (or `"fit"`) on `stackedTimelineBars` and `stackedHorizontalBars`, centering WCAG-contrasting labels inside fitting segments that clear legends, markers, and callouts.
- `segmentLabels` occlusion: Adds a `calloutFill` backdrop when crossed by `lineOverlay`, and omits tight or occluded segments silently without `CHART_LABEL_COLLISION`.
- `markerPlacement`: Defaults `"all"` (or `"last"`, `"endpoints"`) on `multiScenarioLines`, `xyLines`, and `lineOverlay`, throwing `INVALID_CHART` if set when `marker: "none"`.
- `legendNcol`: Defaults to `1` on `"right"` (`pie`, `donut`, `treemap`, `groupedTreemap`) and corner legends `"upperLeft"`, `"upperRight"`, `"lowerLeft"`, and `"lowerRight"`, auto-wrapping on `"top"` and `"bottom"`.

### Preset Capability Overview (18 Presets)

| Preset family                                                      | Axis / limits       | `domainMode`   | `forecastStart` | `categoryTickStep` | Marks       |
| :----------------------------------------------------------------- | :------------------ | :------------- | :-------------- | :----------------- | :---------- |
| `timelineBars`, `stackedTimelineBars`, `stackedArea`               | Vertical `yLim`     | `zeroAnchored` | Yes             | Yes                | Categorical |
| `groupedBars`, `varianceBridge`                                    | Vertical `yLim`     | `zeroAnchored` | No              | Yes                | Categorical |
| `multiScenarioLines`                                               | Vertical `yLim`     | `autoFit`*     | Yes             | Yes                | Categorical |
| `horizontalBars`, `groupedHorizontalBars`, `stackedHorizontalBars` | Horiz `xLim`        | `zeroAnchored` | No              | No                 | Categorical |
| `footballField`                                                    | Horiz `xLim`        | `autoFit`*     | No              | No                 | Categorical |
| `scatter`, `bubble`, `xyLines`                                     | Dual `xLim`, `yLim` | `autoFit`*     | No              | No                 | XY only     |
| `pie`, `donut`, `treemap`, `groupedTreemap`, `sankey`              | Non-Cartesian       | None           | No              | No                 | None        |

\*Default `"autoFit"`; supports `"zeroAnchored"`.

### Frame Chrome Controls (Cartesian vs XY)

Structural axis, gridline, spine, baseline, and tick toggles live as flat chart options (never on `ChartThemeSpec`). Categorical Cartesian presets use `"visible"` or `"hidden"` toggles (defaults in parentheses), while dual-numeric XY presets use per-axis names and 4-way enums:

| Option          | Vertical Cartesian             | Horizontal Cartesian              | Dual-Numeric XY (`scatter`, `bubble`, `xyLines`)                          |
| :-------------- | :----------------------------- | :-------------------------------- | :------------------------------------------------------------------------ |
| Axis ticks      | `valueAxis` (`visible`)        | `valueAxis` (`visible`)           | `xAxis`, `yAxis` (`visible`)                                              |
| Gridlines       | `gridlines` (`visible`)        | `gridlines` (`visible`)           | `gridlines` (`both`, `horizontal`, `vertical`, `none`; default `both`)    |
| Axis spines     | `axisSpine` (`visible`)        | `axisSpine` (`visible`)           | `xSpine`, `ySpine` (`visible`)                                            |
| Zero baseline   | `zeroBaseline` (`visible`)     | `zeroBaseline` (`visible`)        | `zeroBaseline` (`both`, `horizontal`, `vertical`, `none`; default `both`) |
| Outward ticks   | `tickMarks` (`hidden`)         | `tickMarks` (`hidden`)            | `tickMarks` (`both`, `x`, `y`, `none`; default `none`)                    |
| X-axis edge     | Bottom only                    | `xAxisPosition` (`bottom`, `top`) | `xAxisPosition` (`bottom`, `top`)                                         |
| Tick unit affix | `tickUnits` (`all`, `topOnly`) | `tickUnits` (`all`, `topOnly`)    | `tickUnits` (`all`, `topOnly`)                                            |

- When authoring XY presets (`scatter`, `bubble`, `xyLines`): Use `xAxis`, `yAxis`, `xSpine`, and `ySpine` set to `"visible"` or `"hidden"`, and `"none"` for disabled `gridlines`, `zeroBaseline`, or `tickMarks`.
- Rejected XY chrome options: Never pass `valueAxis`, `axisSpine`, or `"hidden"` for XY `gridlines`, `zeroBaseline`, or `tickMarks`; `valueAxis` and `axisSpine` throw `INVALID_VALUE` in TS builders and `INVALID_JSON` in raw JSON, while `"hidden"` fails `compile()` with `INVALID_JSON`.
- Hiding value ticks: Setting `valueAxis`, `xAxis`, or `yAxis` to `"hidden"` omits tick labels and reclaims margin without hiding `axisLabel`, `xAxisLabel`, or `yAxisLabel`; Pass 1 still validates value formats eagerly.
- Outward `tickMarks` on vertical presets: `tickMarks: "visible"` draws along the category baseline and stays valid with `valueAxis: "hidden"`.
- Outward `tickMarks` rejections (`INVALID_CHART`): Fails on horizontal presets when `valueAxis: "hidden"`, and on XY presets when `tickMarks` enables X with `xAxis: "hidden"` or Y with `yAxis: "hidden"`.
- `tickUnits: "topOnly"`: Renders currency, unit, and `%` affixes on the terminal tick only (topmost Y or rightmost X, inherited by secondary `lineOverlay`).
- `xAxisPosition: "top"`: Moves numeric X ticks, outward X `tickMarks`, and `axisLabel` or `xAxisLabel` to the top edge on horizontal and XY presets; unsupported on vertical presets.
- `xAxisPosition: "top"` spine: Moves `xSpine` to the top edge on XY presets; horizontal Cartesian presets draw only a left category spine.

## 2. Vertical & Horizontal Bar Presets (7)

### Shared Bar Value Labels & Overrides

- `valueLabelPlacement`: Available on `timelineBars`, `groupedBars`, `horizontalBars`, `groupedHorizontalBars`, and `varianceBridge` (default `"outside"`).
- Inside placement: `"insideCenter"` and `"insideEnd"` place WCAG-contrasting labels inside fitting bars (falling back outside on tiny, zero, or occluded bars) and disable `12%` auto-domain headroom.
- Placement rejections (`INVALID_CHART`): Rejects explicit `valueLabelPlacement` when `showValues: false`, and rejects `"insideCenter"` or `"insideEnd"` under `style: "lollipop"`.
- Single-series and grouped overrides: `timelineBars`, `horizontalBars`, and `barSeries()` accept `\n`-allowed `valueLabels` (grouped requires `showValues: true`; stacked requires `segmentLabels: "fit"`).
- Total and bridge overrides (`\n` allowed): `stackedTimelineBars` and `stackedHorizontalBars` accept `totalLabels` when `showTotals: true`, and `bridgeTotal()` and `bridgeDelta()` accept `valueLabel` when `showValues: true`.
- Override validation (`INVALID_CHART`): Array overrides must match `categories.length`, and supplying overrides when target labels are disabled fails Pass 1.

### `timelineBars`

- Core inputs and defaults: Requires non-empty `categories` and same-length dense `f64` `values`; `style` defaults `"bar"` (or `"lollipop"`), `showValues` defaults `true`, and `legendLoc` defaults `"top"` when entries exist.
- When `style: "lollipop"`: Draws baseline-anchored stems with unclipped haloed dots (including on `0`, with no stem), circular marker legend swatches, `12%` headroom per Section 1, and outside value labels offset past the dot.
- `highlights`: `barHighlight()` recolors specified category indices without auto-muting peers, upgrades highlighted label weight, appends optional legend entries, and rejects empty, out-of-bounds, or duplicate indices across groups (`INVALID_CHART`).
- `forecastStart`: Tints forecast bars and value labels with `forecastColor` and adds Actual and Forecast legend entries (`forecastStart === 0` emits Forecast only unless `actualLabel` is set; `actualLabel` without `forecastStart` emits one legend entry).

### `stackedTimelineBars`

- Series stacking: Uses `barSeries()`; positive values stack up and negative values stack down from `0` (per-column sums must stay finite `f64`, else `INVALID_CHART`).
- Totals and shared options: `showTotals` defaults `true` (placed below only when `posSum == 0 && negSum < 0`), alongside `totalLabels`, `segmentLabels` per Section 1, `forecastStart`, and default `legendLoc: "top"`.
- `endLabels`: Defaults `"none"` (or `"name"`, `"nameAndValue"`), placing PAV-separated right-edge labels beside the last bar and suppressing the default series legend only when all series are non-zero in the last category.
- `endLabels` conflict: Combining non-`"none"` `endLabels` with a secondary `lineOverlay` fails Pass 1 (`INVALID_CHART`).

### `groupedBars`

- Uses `barSeries()` to draw side-by-side bars in category-major, series-inner order; `showValues` defaults `true` and `legendLoc` defaults `"top"` including for 1 series.

### `varianceBridge`

- Steps and cursor: Uses `bridgeTotal()` and `bridgeDelta()` (`steps` non-empty; marks index `steps`); running cursor starts at `0`, `"total"` draws `[0, value]` and resets cursor, and `"delta"` spans `[cursor, cursor + value]` or throws `INVALID_CHART`.
- Color and value labels: Per-step `color` overrides step-kind color and excludes that step from kind legend presence; `showValues` defaults `true` with deltas formatted via `formatSignedDelta`.
- Legend filtering: Omitted `legendLoc` suppresses step entries (showing marks-only `"top"` if marks add entries); explicit visible `legendLoc` filters `[Total, Positive, Negative]` to present kinds.

### `horizontalBars`

- Ordering and defaults: `categories[0]` renders at top; `style` defaults `"bar"` (or `"lollipop"`), and `showValues` defaults `true`.
- When `colorMode: "uniform"` (default): Rejects `positive*` and `negative*` fields; with `highlightIndex`, peers use `barColor ?? mutedBarColor`.
- When `colorMode: "bySign"`: Rejects `barColor` and `barLabel`; under `style: "lollipop"`, unhighlighted `0` dots use `mutedBarColor` while `positiveLabel` and `negativeLabel` presence still requires `v > 0` or `v < 0`.
- When `style: "lollipop"`: Draws horizontal stems with unclipped haloed dots (including on `0`), circular marker legend swatches, `12%` headroom per Section 1, and coupled deficit outer label padding.
- Opt-in legend: Defaults `legendLoc` to `"top"` when non-empty, emitting `highlightLabel` when `highlightIndex` is set, then `barLabel` in `"uniform"` mode or present-sign `positiveLabel` and `negativeLabel` in `"bySign"` mode.

### `groupedHorizontalBars` & `stackedHorizontalBars`

- Horizontal twins of `groupedBars` and `stackedTimelineBars` reusing `barSeries()` with `xLim`, `legendLoc` default `"top"`, and `showValues` and `valueLabelPlacement` or `showTotals`, `totalLabels`, and `segmentLabels` parity (no `endLabels` on `stackedHorizontalBars`).

## 3. Line, Area & Range Presets (3)

### `multiScenarioLines`

- Series and markers: Uses `lineSeries()` with sparse `(number | null)[]` `values` containing `>= 1` non-`null` point (`marker` defaults `"auto"` cycling 6 shapes; supports `markerPlacement`, Section 1).
- `emphasis`: Defaults `"secondary"` (`"primary"` bold focal line, `"muted"` thin dimmed context); paints `muted -> secondary -> primary` while keeping legends in authored order.
- `interpolation`: Defaults `"linear"`; `"smooth"` draws monotone cubic curves per contiguous segment (or across interior `null`s under `gapMode: "connect"`).
- `gapMode`: Defaults `"break"` (splitting polylines at `null`); `"connect"` bridges interior `null`s with continuous slab-clipped segments preserving dash phase while keeping leading and trailing `null`s unbridged, markers on non-`null` points, and `endLabels` selection unchanged.
- `endLabels`: Defaults `"nameAndValue"` (or `"name"`, `"none"`), labeling early-ending series inline and separating crowded right-edge labels with connectors.
- Legend suppression: Omitted `legendLoc` suppresses series entries while `endLabels != "none"`, showing a marks-only `"top"` legend if marks add entries.

### `stackedArea`

- Series stacking: Uses `areaSeries()` without `valueLabels`, requiring `categories.length >= 2`, non-negative dense `f64` values (`>= 0`), and finite cumulative sums, stacking bottom-to-top with `series[0]` at bottom.
- Fill opacity: `fillOpacity` defaults `0.78` (`0` omits fills; inactive `[0, 0]` intervals omit top-edge strokes).
- When `stackMode: "percent"` (default `"absolute"`): Normalizes each column to `[0, 1]` and defaults omitted `valueFmt` to `"{:.0%}"`; primary marks stay in `[0, 1]` while secondary `lineOverlay` stays on `y2`.
- `"percent"` errors (`INVALID_CHART`): All-zero columns or positive `value / total` underflow fail Pass 1.
- `endLabels` and legend: `endLabels` defaults `"nameAndValue"` (formatting final value or normalized share under `"percent"`) with the same legend suppression rule as `multiScenarioLines`.

### `footballField`

- Ranges: Uses `footballFieldRange()` with `ranges[0]` at top and marks indexing `ranges`, requiring `low <= high` and optional `midpoint` in `[low, high]` (`midpoint: null` throws `INVALID_VALUE` in builders and omits in raw JSON).
- When `style: "dumbbell"` (orthogonal to `colorMode`): Draws a stem with haloed endpoint circles and optional midpoint diamond, keeps value labels outside, uses line and circle swatches, and draws one circle on `low == high` without a midpoint.
- When `style: "bar"` (default) and `low == high`: Draws a vertical tick unless an explicit `midpoint` diamond renders with positive radius.
- When `colorMode: "uniform"`: Default mode allowing `barColor`, `rangeLabel`, and per-range `color`, while rejecting `lowColor`, `highColor`, `lowLabel`, `highLabel`, and per-range `lowColor` or `highColor` (`INVALID_CHART`).
- When `colorMode: "diverging"`: Requires `midpoint` on every range, allows `lowColor` defaulting to `negativeColor`, `highColor` defaulting to `positiveColor`, `lowLabel`, `highLabel`, and per-range overrides, and rejects `barColor`, `rangeLabel`, and per-range `color` (`INVALID_CHART`).
- Diverging midpoint fallback: Omitted `midpointColor` defaults to `(labelColor, markerHaloColor)` for contrast across split halves; degenerate `low == midpoint == high` rows with tiny bar height fall back to a point tick in `midpointColor ?? labelColor`.
- Value labels (`showValues` default `true`): Places `(low, left)` and `(high, right)` outside; when `low == high`, picks right and flips left if blocked.
- Blocked value label flips: Under `"bar"`, blocked labels flip inside with WCAG contrast; under `"diverging"`, each endpoint flips inside its own half using that half's color.
- Opt-in legend: Defaults `legendLoc` to `"top"` when non-empty; `"uniform"` emits `[rangeLabel, midpointLabel]`, including `midpointLabel` only when a range sets `midpoint`.
- `"diverging"` legend: Filters `[lowLabel, highLabel, midpointLabel]` to present raw data spans (`low < midpoint` and `midpoint < high`), always keeping `midpointLabel` when set.

## 4. Dual-Numeric XY Presets (3: `scatter`, `bubble`, `xyLines`)

### Shared XY Limits & Logarithmic Scales (`xScale`, `yScale`)

- Series builders: Use `scatterSeries()`, `bubbleSeries()`, and `xyLineSeries()`, all requiring non-empty `series` and non-empty `points` per series.
- Auto-domain headroom: Omitted `xLim` and `yLim` add `5%` on `scatter`, `12%` on `bubble`, and `0%` on `xyLines`; explicit limits add none and clip or omit out-of-range geometry.
- When `xScale` or `yScale` is `"log10"` (default `"linear"`): Draws `{1, 2, 5} * 10^k` major ticks with density-guarded minor ticks and no zero baseline.
- `"log10"` validation (`INVALID_CHART`): Every series point, explicit limit, and XY mark value on that axis must be `> 0`, `xDomainMode` or `yDomainMode: "zeroAnchored"` is rejected, and `log10`-collapsed spans fail Pass 1.

### `scatter`

- `shape` cycles 6 `ChartMarkerShape` variants (no `"none"`), and series legend defaults `"top"` for `1..N` series.
- Optional `point.label` places around the marker perimeter (adding a `calloutFill` backdrop if crossing geometry) and falls back to radial hairline leaders when dense points collide or exit the viewport.

### `bubble`

- Positive sizes: Every `point.size` must be `> 0`; optional `sizeMax` must be `> 0` and `>=` max `point.size` across all points including clipped ones so zooming does not rescale radii.
- Drawing and labels: Draws largest bubbles first (`fillOpacity` default `0.72`), centers `point.label` inside clean-fitting circles before falling back to perimeter or radial leaders, and defaults series legend to `"top"`.
- Size legend options: `sizeLegendLoc` defaults `"bottom"` (or `"top"`, `"none"`); `sizeLegendStyle` defaults `"inline"`, `"nested"` draws concentric circles with PAV-spaced leaders, and setting it with `sizeLegendLoc: "none"` fails Pass 1 with `INVALID_CHART`.
- Size legend co-location: When single-row size and series legends share `"top"` or `"bottom"` and fit, series sits left and size sits right on one row.
- Stacked size legend order: When stacked, `"bottom"` places size below and outside the series legend, while `"top"` places size below and inside the series legend.

### `xyLines`

- Line plotting: Plots multi-series `points: [{ x, y }]` in authored order (supporting irregular X spacing and phase trajectories) with `0%` headroom and overflow-free 2D slab clipping under explicit `xLim` and `yLim`.
- Smooth interpolation and styling: Supports `emphasis` matching `multiScenarioLines`, `markerPlacement` per Section 1, and `interpolation` (`"linear"` default, or `"smooth"`, requiring strictly increasing `x` per series and strictly increasing `log10(x)` under `xScale: "log10"`, else `INVALID_CHART`).
- Markers and end labels: `marker` defaults to `"auto"`, cycling 6 shapes, with alternative `"none"`; `endLabels` defaults `"nameAndValue"` formatting terminal `y` via `yValueFmt`, and omitted `legendLoc` suppresses series entries while `endLabels != "none"`.
- Terminal promotion: Rightmost in-X-range terminals within `15%` of `x_domain.max` promote to outside right-edge 1D PAV labels with connectors; earlier or looping terminals route inline, and terminals outside `[x_min, x_max]` omit end labels.

## 5. Non-Cartesian Presets (5: `pie`, `donut`, `treemap`, `groupedTreemap`, `sankey`)

### `pie` & `donut`

- Slices: Use `pieSlice()` with `value > 0`, finite sum, and positive non-underflowing shares, sweeping clockwise from 12 o'clock in input order.
- Donut hole: `donut` adds `innerRadiusRatio` in `0.25..=0.85` (`INVALID_VALUE`, default `0.58`), plus `centerValue` and `centerLabel`, which emit `CHART_LABEL_COLLISION` if overflowing the hole.
- Slice labels and legend: `sliceLabels` defaults `"percent"` with `percentFmt` `"{:.0%}"`, and `legendLoc` defaults `"none"` for `"nameAndPercent"` or `"nameAndValue"` and `"right"` otherwise.
- `labelPlacement`: Defaults to `"auto"` (inside when fitting, else outside with share-monotonic promotion), whereas `"inside"` emits `CHART_LABEL_COLLISION` if any slice overflows.

### `treemap` & `groupedTreemap`

- Ordering and packing: Use `treemapItem()` with `value > 0` and `treemapGroup()` with default `percentFmt: "{:.0%}"`; palette cycling and legend order follow input order while `sort` (`"descending"` default, or `"none"`) affects packing only.
- When `groupedTreemap` sets `tiling: "columns"` (default `"squarified"`): Builds Marimekko-style 100%-height columns sized by group share with wrapped outside top group headers and clean gutters.
- Column totals: `showGroupTotals: true` adds bottom group totals and requires `tiling: "columns"` (`INVALID_CHART` otherwise).
- Percentage base: `tilePercentBase` defaults `"total"` (grand-total share); `"group"` formats within-group shares.
- Progressive tile omission: `tileLabels` defaulting to `"nameAndPercent"` degrade `stacked -> 1-line -> name-only -> silent omit`, and `groupLabels` defaulting to `"name"` plus column totals omit silently when tight without `CHART_LABEL_COLLISION`.
- External treemap legends: Default `"none"`; when enabled, external legend entries overflowing chart bounds still emit `CHART_LABEL_COLLISION`.

### `sankey`

- Builders and topology (`INVALID_CHART`): Uses `sankeyStage()`, `sankeyNode()`, and `sankeyLink()` with `value > 0`; requires `>= 2` stages, non-empty nodes per stage, `>= 1` link, and unique `node.id`.
- Link graph rules: Requires strict forward `source.stage < target.stage` (skip-column links allowed), no duplicate `(source, target)` links, and no isolated nodes, else `INVALID_CHART`.
- Node values: Default to `max(sum_in, sum_out)`; optional explicit `node.value` must be `>= max(sum_in, sum_out)` for lossy funnels.
- Percentage shares: `percentFmt` defaults `"{:.0%}"` and formats `val / totalInflow` where `totalInflow = sum_v max(0, val(v) - sum_in(v))`.
- Link styling: `linkColorMode` defaults `"source"` (or `"target"`, `"neutral"` using `mutedBarColor`) with `fillOpacity` default `0.38`.
- Node and stage labels: `nodeLabels` defaults `"nameAndValue"` (outer stages anchor outside, interior stages anchor right with a backdrop over ribbons, displaced labels draw connectors); optional `stages[c].label` reserves one top header band.

## 6. Overlay Marks (11 Marks)

### Categorical Marks (`marks`)

0-based `u32` slot indices index `categories`, `steps`, or `ranges`. `labelPlacement` defaults `"inline"` (`"legend"` adds a legend entry; setting `labelPlacement` without `label` fails Pass 1 with `INVALID_CHART`):

- `referenceLine()`: Value-axis line defaulting to `referenceLineColor` and `"dashed"`; on horizontal bars, crossing outside labels relocate inside host bars when clean and remaining hits gap-break the line.
- `categoryLine()`: Category divider (`position` defaults `"center"`, or `"start"`, `"end"`; defaults `referenceLineColor`, `"dashed"`) that never feeds value domains or value-clips.
- `valueBand()` and `categoryBand()`: Paint behind series with default `color: actualColor`, `opacity: 0.12` scaling resolved alpha (`1` keeps `#RRGGBBAA` verbatim), and optional `edgeStyle`.
- Band index bounds: `valueBand()` requires `start < end`, and `categoryBand()` requires `startIndex <= endIndex < slotLen`.
- `pointMarker()`: Haloed marker defaulting to `"diamond"` and `referenceLineColor`.
- `growthArrow()`: Stepped bracket with required single-line `label` and no legend; omitted `color` resolves by sign (`positiveColor`, `negativeColor`, or `referenceLineColor`), and `style` defaults `"pill"` while `"plain"` drops the box.
- `growthArrow()` series indices: `startSeriesIndex` and `endSeriesIndex` work only on `groupedBars` and `groupedHorizontalBars`, where `startIndex == endIndex` requires distinct series indices.

### `callout`

- Placement: `callout()` draws an unclipped obstacle-avoiding leader and annotation (`color` defaults `series[0]`; `\n` allowed in `text`), relocating blocking bar-crown labels inside or lifting a stem past them across bar presets.
- Style and leader: `style` defaults `"card"`, whereas `"plain"` drops card border, backdrop, and anchor dot; `leaderStyle` defaults `"straight"`, whereas `"curved"` draws a cubic Bézier leader.
- Pointer triangle: `pointer` defaults `"none"`; `"anchor"` draws a filled triangle at the data point replacing the `"card"` dot, and `"label"` attaches a triangle to whichever annotation edge (`bottom`, `top`, `left`, or `right`) faces the anchor.

### `lineOverlay`

- Scope and sparse values: `lineOverlay()` works on vertical presets only (`INVALID_CHART` on horizontal presets and `footballField`), accepts sparse `values` with `>= 1` non-`null`, breaks at `null` without `gapMode`, and adds a legend entry for `label`.
- Defaults: `color = referenceLineColor`, `lineStyle = "solid"`, `interpolation = "linear"`, `marker = "auto"`, `emphasis = "secondary"`, `showValues = false` (supports `markerPlacement`, Section 1).
- When `axis: { type: "primary" }`: Multiple allowed; shares the left Y-axis and inherits preset `valueFmt`.
- When `axis: { type: "secondary", ... }`: At most 1 per chart (`INVALID_CHART` on a 2nd); draws a spineless right Y-axis with default `domainMode: "autoFit"` without inheriting primary `valueFmt`.
- Secondary axis `endLabels` conflict: Secondary `lineOverlay` requires `endLabels: "none"` on `multiScenarioLines`, `stackedArea`, and `stackedTimelineBars` (`INVALID_CHART`).

### Mark Domains, Clipping & Layering

- Domains and clipping: Primary value-bearing marks (excluding secondary `lineOverlay`) feed omitted primary auto-domains; under explicit `yLim` or `xLim`, out-of-range marks and `growthArrow`s with either endpoint outside omit, partial value bands clamp without clamped edges, and `lineOverlay` clips per axis.
- Legends: Legend-contributing marks append in declaration order even when clipped and auto-show a marks-only `"top"` legend when the preset hides its own (`legendLoc: "none"` hides all).
- Layer z-order: Cartesian layers paint bands behind series and finish with legends on top.

### Dual-Numeric XY Marks (`scatter`, `bubble` & `xyLines` Only)

- Constructors: Use `xReferenceLine()`, `yReferenceLine()`, `xBand()`, `yBand()` requiring `start < end`, `xyPointMarker()`, and `xyCallout()` (same `style`, `leaderStyle`, and `pointer` options as categorical `callout()`).
- Cross-family rejections: TS builders reject unknown categorical mark types and keys upfront with `INVALID_VALUE`, while categorical `referenceLine()` (missing required `axis`) and raw JSON fail `compile()` with `INVALID_JSON`.
- Domains and clipping: X and Y marks feed their respective omitted auto-domains without headroom and clip independently per axis (`xyPointMarker` and `xyCallout` omit if outside either axis).

## 7. Compact Mode & `clipped` Audit Triggers

- Compact mode: Activates `typography.compact` and `lineWidths.compact` when `viewport.width < narrowWidth` or `viewport.height < shortHeight`, dropping max axis ticks `6 -> 5` on the corresponding constrained axis.
- `clipped` cue in `toMarkdown("layout")`: Fires only when explicit `yLim`, `xLim`, or secondary `lineOverlay.axis.yLim` clips drawn data or marks (`v < min || v > max`; exact boundary equality is unclipped).
- Zero-baseline `clipped` scope: Zero-anchored presets also check `0.0` (truncated non-zero baselines report `clipped`), whereas `footballField`, `multiScenarioLines`, `scatter`, `bubble`, and `xyLines` exclude `0.0` while still reporting `clipped` on out-of-range data or marks.
- Non-clipping targets: Category marks and non-Cartesian presets never report `clipped`.
