# Tables and Charts Reference

Presentation `table` contracts, all 18 chart presets, categorical and XY overlay marks, `ValueFormatSpec`, and `exhibit` composition. Inspect full TypeScript option types in `node_modules/f10-engine/dist/builders.d.ts`, `dist/builders-chart.d.ts`, and `dist/spec.d.ts`.

## 1. Tables (`table`)

### Builders, Shorthands & Pass 1 Invariants

- **Builders:** `table({ id?, tableStyle, columns, headers?, rows?, label? })`, `tableColumn(width, opts?)`, `tableHeaderRow(cells, opts?)`, `tableRow(cells, opts?)`, `tableCell(runs, opts?)`, and borders `solidBorder`/`dashedBorder`/`dottedBorder(weight, color)` and `doubleBorder(weight, gap, color)` (`thickness = 2 * weight + gap`).
- **Shorthand traps:**
  - `TableColumnInput` requires an object (`{ width, ... }`, no bare track); `TableHeaderRowInput`/`TableRowInput` accept cell arrays or objects; `TableCellInput` accepts `InlinesInput` or a cell object.
  - `TableColumnWidthSpec` accepts `autoTrack()`, `pt(>= 0)`, or `fr(> 0)`; `align`/`valign` omit `"stretch"`; `TableRowKind` defaults to `"data"` (`"section" | "subtotal" | "total"`).
- **Fill asymmetry (`null` vs `noFill()`):** In TS builders, `column.fill`/`headerRow.fill`/`row.fill` accept `FillInput` only (`null` or `noFill()` throws `INVALID_VALUE`), while `cell.fill` accepts `CellFillInput` (`null` -> `{ type: "none" }`). In raw JSON, `"fill": null` on any of the four means omitted (`inherit`), not `{ type: "none" }`.
- **Pass 1 checks:**
  - Empty `columns`, empty `headers + rows`, or `sum(colSpan) != columns.length` throws `INVALID_TABLE` (see `references/primitives-and-layout.md` Section 6 for `colSpan` and blank `tableStyle` bounds).
  - Pass 1 eagerly validates `columns[i].{fill,color,textStyle}` even on header-only tables. Cells do not support `rowSpan` or nested block containers (use `grid`).

### Style Resolution Lattices

Styling reads `ThemeSpec.tableStyles[tableStyle]` (`UNKNOWN_TABLE_STYLE` if absent):

- **Header fills (`column.fill` ignored):** `cell.fill` (`noFill()` / TS `null` clears to transparent) `> headerRow.fill > headerFill > baseFill`.
- **Body fills:** `cell.fill > row.fill` (for `colSpan == 1`, `row.fill` XOR `column.fill`; for `colSpan > 1`, `column.fill` is skipped) `> row-kind fill` (`sectionFill`/`subtotalFill`/`totalFill` -> `baseFill`, never `stripeFill`) `> stripeFill > baseFill`.
- **`TABLE_FILL_CONFLICT`:** Setting both `row.fill` and `column.fill` on an un-overridden `colSpan == 1` body cell fails Pass 1. Clear or override via `cell.fill` (`noFill()` / TS `null`; raw JSON `"fill": null` still conflicts).
- **Striping & gradients:** Only `"data"` rows stripe and advance 0-based parity (`0` = `baseFill`, `1` = `stripeFill`), even when given explicit fills. `"section"` resets parity to `0`; `"subtotal"`/`"total"` neither stripe nor reset. Cell `linearGradient` uses cell-local `[0, 1] x [0, 1]` coordinates.
- **Typography, alignment & padding:**
  - `colSpan == 1` body cells: `align` resolves `cell > column > "start"`; `textStyle` resolves `cell > column > row-kind > tableStyle.textStyle`.
  - `colSpan == 1` body `color` resolves inner-entity-wins: `cell.color > cell.textStyle.color > column.color > column.textStyle.color > row-kind textStyle.color > tableStyle.textStyle.color`.
  - Header rows skip `column.fill`, `column.color`, and `column.textStyle` (`colSpan == 1` headers still inherit `column.align`). `colSpan > 1` cells (header or body) skip all four column-tier fields (`align`, `fill`, `color`, `textStyle`) and default `align` to `"start"`.
  - `valign` resolves `cell > row-kind > tableStyle.valign` (`"start"`). Header padding uses `headerPadding ?? cellPadding`; `cell.indent` adds to left inset.

### Border Collapse & Column Width Solver

- **Horizontal border precedence:** `outerRule` (`topRule`/`bottomRule`) `> total > subtotal > section > headerBottom > rowRule`. On same-tier interior boundaries, `above.*Bottom` beats `below.*Top`.
- **Boundary rules:**
  - Interior: `Header | Header` uses `headerRowRule` only; `Header | Body` uses body row-kind top `?? headerBottom` (never `rowRule`).
  - Outer edges: Top edge falls back from `topRule` to the first body row's kind top on body-only tables; bottom edge falls back from `bottomRule` to the last row's kind bottom (`headerBottom` on header-only tables).
- **Vertical `colRule`:** Reserves `(N - 1) * thickness` between columns and breaks at column boundaries crossed by a `colSpan > 1` cell.
- **Column solver (`pt -> auto -> fr`):**
  - Distributes `colSpan > 1` deficits proportionally across spanned `auto` columns only, then reserves `pt` widths, `colRule` gaps, and a minimum `fr` pool so `auto` cannot starve `fr`.
  - Tables with `fr` fill `Tight`/`Loose` width (`UNBOUNDED_SIZE` if unbounded); no-`fr` tables shrink-wrap under `Loose`. Emits at most one horizontal `OVERFLOW`, vertical `OVERFLOW`, and deduplicated `MISSING_GLYPH`; empty cells add `0pt` text height.

## 2. Charts (18 Presets & Overlay Marks)

### `chart(spec, options?)` & Shared Chart Rules

- **Wrapper vs leaf & boundedness:** See `references/primitives-and-layout.md` for `BoxWrapperOptions` (`id` placement, explicit `clip`, and both-axis `UNBOUNDED_SIZE`). Canonical `chart({...})` and raw JSON require `{ min, max }` objects for `yLim`/`xLim`/`lineOverlay.axis.yLim`; `[min, max]` tuples work only in preset builders and `lineOverlay()`.
- **Active theme & chrome:** The active scoped theme must define `ThemeSpec.chart` (`MISSING_CHART_THEME`). Charts emit no title/subtitle/source chrome (compose with `exhibit()`).
- **Eager Pass 1 string & format checks:**
  - Every supplied chart string must be non-blank (`INVALID_VALUE`) and reject control chars (`CONTROL_CHARACTER`), even when unused (e.g., `forecastLabel` without `forecastStart`, `sizeLabel` when `sizeLegendLoc === "none"`).
  - Multi-line (`\n`) is allowed on chart-internal display text: `categories[i]`, `varianceBridge.steps[i].label`, `footballField.ranges[i].label`, `callout.text` / `xyCallout.text`, `scatter`/`bubble` point `label`, `pie`/`donut` `slice.label` and `centerLabel`, `treemap`/`groupedTreemap` `item.label`, `sankey` `stage.label`/`node.label`, and per-datum `valueLabels`/`totalLabels`/`valueLabel` overrides. Each line must be non-blank (`INVALID_VALUE`); legends flatten `\n` to `' '`.
  - All other chart strings (`series[i].name`, `axisLabel`, `xAxisLabel`/`yAxisLabel`, `donut.centerValue`, `groupedTreemap` `group.label`, `growthArrow.label`, `sankey` `node.id`/`link.{source,target}`, and legend-only labels) stay single-line (`CONTROL_CHARACTER` on `\n`).
  - Pass 1 checks every chart format spec (`valueFmt`, `xValueFmt`, `yValueFmt`, `sizeFmt`, `percentFmt`, secondary `lineOverlay.axis.valueFmt`) against data values, totals, shares, samples, and candidate ticks even when labels are `"none"` (`INVALID_CHART` on syntax, precision, or `%` overflow).
  - On `stackedTimelineBars`/`stackedHorizontalBars`, per-segment `series[s].values[c]` check when `segmentLabels: "fit"` (and `stackedTimelineBars` final-category non-zero segments check when `endLabels: "nameAndValue"`); `stackedArea` `"percent"` checks normalized `[0, 1]` shares/totals.
- **Domain, headroom & clipping:**
  - Zero-size or wholly out-of-range bars omit rect emission; explicit `yLim`/`xLim` clips plotted geometry without `OVERFLOW` (out-of-range bar labels clamp unclipped).
  - Vertical bar/bridge presets add `12%` auto-domain headroom when `yLim` is omitted and outside value/total labels are enabled; `valueLabelPlacement: "insideCenter" | "insideEnd"` disables this headroom, while `style: "lollipop"` keeps `12%` headroom on both `timelineBars` and `horizontalBars` regardless of `showValues`.
  - Horizontal `"bar"` presets and `footballField` add no headroom and reserve exact measured margins.
- **Shared preset options:**
  - `forecastStart` (`u32 < categories.length`, on `timelineBars`, `stackedTimelineBars`, `multiScenarioLines`, `stackedArea`): Shades forecast zone, draws dashed divider (`> 0`), and contrast-tints forecast ticks. Only `timelineBars` adds Actual/Forecast legend entries and tints forecast bars/value labels.
  - `categoryTickStep` (`u32 >= 1`, on all 6 vertical Cartesian presets): Anchors index `0` and renders `idx % step === 0`. Pass 1 validates all category strings; Pass 3 checks `MISSING_GLYPH` and tick collisions only on rendered ticks.
  - `segmentLabels: "fit"` (`stackedTimelineBars`, `stackedHorizontalBars`): Centers WCAG-contrasting labels inside segments that fit and clear legends/markers/callouts. Rendered segment labels add a `calloutFill` backdrop when crossed by a `lineOverlay`, while non-fitting or occluded segments omit silently without `CHART_LABEL_COLLISION`.
  - `legendNcol`: Defaults to `1` on `"right"` (`pie`, `donut`, `treemap`, `groupedTreemap`) and Cartesian/XY corner legends (`"upperLeft" | "upperRight" | "lowerLeft" | "lowerRight"`), and auto-wraps on `"top"`/`"bottom"`.

### Preset Capability Overview (18 Presets)

| Preset family                                                      | Axis / limits      | `domainMode`   | `forecastStart` | `categoryTickStep` | Marks       |
| :----------------------------------------------------------------- | :----------------- | :------------- | :-------------- | :----------------- | :---------- |
| `timelineBars`, `stackedTimelineBars`, `stackedArea`               | Vertical `yLim`    | `zeroAnchored` | Yes             | Yes                | Categorical |
| `groupedBars`, `varianceBridge`                                    | Vertical `yLim`    | `zeroAnchored` | No              | Yes                | Categorical |
| `multiScenarioLines`                                               | Vertical `yLim`    | `autoFit`*     | Yes             | Yes                | Categorical |
| `horizontalBars`, `groupedHorizontalBars`, `stackedHorizontalBars` | Horiz `xLim`       | `zeroAnchored` | No              | No                 | Categorical |
| `footballField`                                                    | Horiz `xLim`       | `autoFit`*     | No              | No                 | Categorical |
| `scatter`, `bubble`, `xyLines`                                     | Dual `xLim`/`yLim` | `autoFit`*     | No              | No                 | XY only     |
| `pie`, `donut`, `treemap`, `groupedTreemap`, `sankey`              | Non-Cartesian      | None           | No              | No                 | None        |

\*Default `"autoFit"`; supports `"zeroAnchored"`.

### Frame Chrome Controls (Cartesian vs XY)

Structural axis, gridline, spine, baseline, and tick toggles live as flat chart options (never on `ChartThemeSpec`). Categorical Cartesian presets (`CartesianChromeOptions` / `HorizontalCartesianChromeOptions`) use `"visible" | "hidden"` toggles (defaults shown in parentheses), while dual-numeric XY presets (`XyChromeOptions`) use per-axis names and 4-way enums:

| Option          | Vertical Cartesian             | Horizontal Cartesian              | Dual-Numeric XY (`scatter`, `bubble`, `xyLines`)                          |
| :-------------- | :----------------------------- | :-------------------------------- | :------------------------------------------------------------------------ |
| Axis ticks      | `valueAxis` (`visible`)        | `valueAxis` (`visible`)           | `xAxis`, `yAxis` (`visible`)                                              |
| Gridlines       | `gridlines` (`visible`)        | `gridlines` (`visible`)           | `gridlines` (`both`\|`horizontal`\|`vertical`\|`none`, default `both`)    |
| Axis spines     | `axisSpine` (`visible`)        | `axisSpine` (`visible`)           | `xSpine`, `ySpine` (`visible`)                                            |
| Zero baseline   | `zeroBaseline` (`visible`)     | `zeroBaseline` (`visible`)        | `zeroBaseline` (`both`\|`horizontal`\|`vertical`\|`none`, default `both`) |
| Outward ticks   | `tickMarks` (`hidden`)         | `tickMarks` (`hidden`)            | `tickMarks` (`both`\|`x`\|`y`\|`none`, default `none`)                    |
| X-axis edge     | Bottom only                    | `xAxisPosition` (`bottom`\|`top`) | `xAxisPosition` (`bottom`\|`top`)                                         |
| Tick unit affix | `tickUnits` (`all`\|`topOnly`) | `tickUnits` (`all`\|`topOnly`)    | `tickUnits` (`all`\|`topOnly`)                                            |

- **Cartesian vs XY trap:** Never pass `valueAxis`, `axisSpine`, or `"hidden"` for `gridlines`/`zeroBaseline`/`tickMarks` to `scatter`, `bubble`, or `xyLines` (`valueAxis`/`axisSpine` throw `INVALID_VALUE` on unknown keys in TS builders and `INVALID_JSON` in raw JSON; `"hidden"` fails at `compile()` with `INVALID_JSON`). Use `xAxis`/`yAxis`, `xSpine`/`ySpine` (`"visible" | "hidden"`), and `"none"` for disabled XY `gridlines`, `zeroBaseline`, or `tickMarks`.
- **Hiding value ticks:** Setting `valueAxis`, `xAxis`, or `yAxis` to `"hidden"` omits tick labels and reclaims their margin without hiding `axisLabel`/`xAxisLabel`/`yAxisLabel`. Pass 1 still validates value formats eagerly.
- **Outward `tickMarks` rejections (`INVALID_CHART`):**
  - On vertical presets, `tickMarks: "visible"` draws ticks along the category baseline and stays valid with `valueAxis: "hidden"`.
  - On horizontal presets, `tickMarks: "visible"` draws value-axis ticks and fails when `valueAxis: "hidden"`.
  - On XY presets, `tickMarks` enabling X (`"both" | "x"`) fails when `xAxis: "hidden"`, and enabling Y (`"both" | "y"`) fails when `yAxis: "hidden"`.
- **`tickUnits: "topOnly"`:** Renders currency, unit, and `%` affixes on the terminal tick only (topmost Y or rightmost X, inherited by secondary `lineOverlay`).
- **`xAxisPosition: "top"`:** Moves numeric X ticks, outward X `tickMarks`, and `axisLabel`/`xAxisLabel` to the top edge on horizontal and XY presets, and moves `xSpine` to the top edge on XY presets (horizontal Cartesian presets draw only a left category spine); unsupported on vertical presets.

### Vertical & Horizontal Bar Presets

- **Shared bar value labels (`valueLabelPlacement`):**
  - Available on `timelineBars`, `groupedBars`, `horizontalBars`, `groupedHorizontalBars`, and `varianceBridge`; defaults to `"outside"`.
  - `"insideCenter"` and `"insideEnd"` place WCAG-contrasting labels inside bars that fit (falling back outside on tiny, zero, or occluded bars) and disable `12%` auto-domain headroom.
  - Rejects explicit `valueLabelPlacement` when `showValues: false`, and rejects `"insideCenter"`/`"insideEnd"` under `style: "lollipop"` (`INVALID_CHART`).
- **Per-datum label overrides (`\n` allowed):**
  - `timelineBars` and `horizontalBars` accept `valueLabels?: (string | null)[]`; `barSeries()` accepts `valueLabels?: (string | null)[]` (grouped presets require `showValues: true`; stacked presets require `segmentLabels: "fit"`).
  - `stackedTimelineBars` and `stackedHorizontalBars` accept `totalLabels?: (string | null)[]` (requires `showTotals: true`); `bridgeTotal`/`bridgeDelta` accept `valueLabel?: string` (requires `showValues: true`).
  - Array overrides must match `categories.length`; providing overrides when their target labels are disabled fails Pass 1 (`INVALID_CHART`).
- **`timelineBars`:**
  - Requires non-empty `categories` and same-length dense `f64` `values`; `style` defaults `"bar"` (`"bar" | "lollipop"`), `showValues` defaults `true`, and `legendLoc` defaults `"top"` when entries exist.
  - `style: "lollipop"` draws baseline-anchored stems with unclipped haloed endpoint dots (including on `0`, with no stem), uses circular marker legend swatches, adds `12%` auto-domain headroom even when `showValues: false`, and offsets outside value labels past the dot.
  - `highlights?: BarHighlightSpec[]` via `barHighlight(indices, color, { label? })` recolors specific category indices without auto-muting other bars, upgrades highlighted label weight, and appends optional legend entries. Rejects empty, out-of-bounds, or duplicate indices across groups (`INVALID_CHART`).
  - `forecastStart` tints forecast bars and value labels with `forecastColor` and adds Actual/Forecast legend entries (`forecastStart === 0` emits Forecast only unless `actualLabel` is set; `actualLabel` without `forecastStart` emits one legend entry).
- **`stackedTimelineBars`:**
  - Uses `barSeries(name, values, { color?, valueLabels? })`; positive values stack up and negative values stack down from `0` (per-column sums must stay finite `f64`, else `INVALID_CHART`).
  - `showTotals` defaults `true` (placed below only when `posSum == 0 && negSum < 0`). Supports `totalLabels`, `segmentLabels: "none" | "fit"`, `forecastStart`, and `legendLoc` (default `"top"`).
  - `endLabels` defaults `"none"` (`"name" | "nameAndValue"`): places PAV-separated right-edge segment labels beside the last bar, suppresses the default series legend only when all series are non-zero in the last category, and rejects combining non-`"none"` `endLabels` with a secondary `lineOverlay` (`INVALID_CHART`).
- **`groupedBars`:** Uses `barSeries(name, values, { color?, valueLabels? })`; side-by-side bars in category-major, series-inner order. `showValues` defaults `true`; `legendLoc` defaults `"top"` (including 1 series).
- **`varianceBridge`:** Uses `bridgeTotal(label, value, { color?, valueLabel? })` and `bridgeDelta(label, value, { color?, valueLabel? })` (`steps` non-empty; marks index `steps`).
  - Running cursor starts at `0`: `"total"` draws `[0, value]` and resets cursor; `"delta"` spans `[cursor, cursor + value]` (`INVALID_CHART` on overflow).
  - Per-step `color` overrides step-kind coloring and excludes that step from kind legend presence.
  - `showValues` defaults `true` (deltas use `formatSignedDelta`). Omitted `legendLoc` suppresses step entries (showing marks-only `"top"` if marks add entries); explicit visible `legendLoc` filters `[Total, Positive, Negative]` to present kinds.
- **`horizontalBars`:** `categories[0]` at top; `style` defaults `"bar"` (`"bar" | "lollipop"`), `showValues` defaults `true`.
  - `colorMode: "uniform"` (default) rejects `positive*`/`negative*` fields (with `highlightIndex`, peers use `barColor ?? mutedBarColor`).
  - `colorMode: "bySign"` rejects `barColor`/`barLabel`. Under `style: "lollipop"`, unhighlighted `0` dots use `mutedBarColor` while `positiveLabel`/`negativeLabel` presence still requires `v > 0` / `v < 0`.
  - `style: "lollipop"` draws horizontal stems with unclipped haloed dots (including on `0`), circular marker legend swatches, `12%` auto-domain headroom, and coupled deficit outer label padding.
  - Preset legend entries are opt-in (`legendLoc` defaults `"top"` when non-empty): `highlightLabel` (emitted only when `highlightIndex` is set), then `barLabel` (`"uniform"`) or present-sign `positiveLabel`/`negativeLabel` (`"bySign"`).
- **`groupedHorizontalBars` & `stackedHorizontalBars`:** Horizontal twins of `groupedBars` and `stackedTimelineBars` reusing `barSeries()` with `xLim`, `legendLoc` default `"top"`, and `showValues`/`valueLabelPlacement` or `showTotals`/`totalLabels`/`segmentLabels` parity (no `endLabels` on `stackedHorizontalBars`).

### Line, Area & Range Presets

- **`multiScenarioLines`:** Uses `lineSeries(name, values, { color?, lineStyle?, marker?, emphasis?, markerPlacement? })` where `values` is sparse `(number | null)[]` with `>= 1` non-`null` point (`marker` defaults `"auto"` cycling 6 shapes).
  - `emphasis` defaults `"secondary"` (`"primary"` bold focal line, `"muted"` thin dimmed context; paints `muted -> secondary -> primary` while keeping legends in authored order). `markerPlacement` accepts `"all"` (default), `"last"`, or `"endpoints"`, and fails when `marker: "none"` (`INVALID_CHART`).
  - `interpolation` defaults `"linear"`; `"smooth"` draws monotone cubic curves per contiguous segment (or across interior `null`s under `gapMode: "connect"`).
  - `gapMode` defaults `"break"` (splitting polylines across `null` entries).
  - `gapMode: "connect"` bridges interior `null`s with continuous slab-clipped segments preserving dash/dot phase and continuous stroke drawing, while leaving leading/trailing `null`s unbridged, markers only at non-`null` points, and `endLabels` terminal selection unchanged.
  - `endLabels` defaults `"nameAndValue"` (`"name"` | `"none"`), labeling early-ending series inline and separating crowded right-edge labels with connectors. Omitted `legendLoc` suppresses series entries while `endLabels != "none"` (showing marks-only `"top"` if marks add entries).
- **`stackedArea`:** Uses `areaSeries(name, values, { color? })` (dedicated `AreaSeriesSpec`; does not accept `valueLabels`), requiring `categories.length >= 2`, non-negative dense `f64` values (`>= 0`), and finite cumulative sums; stacks bottom-to-top (`series[0]` at bottom). `fillOpacity` defaults `0.78` (`0` omits fills; inactive `[0, 0]` intervals omit top-edge strokes).
  - `stackMode`: `"absolute"` (default) or `"percent"`. Under `"percent"`, each column normalizes to `[0, 1]` and omitted `valueFmt` defaults to `"{:.0%}"`.
  - Under `"percent"`, primary marks/overlays operate in `[0, 1]` while secondary `lineOverlay` stays on `y2`; all-zero columns or positive `value / total` underflow fail with `INVALID_CHART`.
  - `endLabels` defaults `"nameAndValue"` (formats final value or normalized share under `"percent"`); same legend suppression rule as `multiScenarioLines`.
- **`footballField`:** Uses `footballFieldRange(label, low, high, { midpoint?, color?, lowColor?, highColor? })` (`ranges[0]` at top; marks index `ranges`). Requires `low <= high` and optional `midpoint` in `[low, high]` (`midpoint: null` throws `INVALID_VALUE` in builders; omitted in raw JSON).
  - `style`: `"bar"` (default) or `"dumbbell"` (orthogonal to `colorMode`). `"dumbbell"` draws a connecting stem with haloed endpoint circles (plus midpoint diamond when set), keeps value labels outside without flipping inside, draws one circle when `low == high` without a midpoint, and uses line/circle legend swatches.
  - `colorMode`: `"uniform"` (default) or `"diverging"` (sensitivity tornado split around `midpoint`).
    - `"uniform"` allows `barColor`, `rangeLabel`, and per-range `color`, and rejects `lowColor`/`highColor`/`lowLabel`/`highLabel` and per-range `lowColor`/`highColor` (`INVALID_CHART`).
    - `"diverging"` requires `midpoint` on every range, allows `lowColor` (default `negativeColor`), `highColor` (default `positiveColor`), `lowLabel`, `highLabel`, and optional per-range `lowColor`/`highColor` overrides, and rejects `barColor`/`rangeLabel` and per-range `color` (`INVALID_CHART`).
    - In `"diverging"` mode, omitted `midpointColor` defaults to `(labelColor, markerHaloColor)` for contrast across split halves; degenerate `low == midpoint == high` rows with tiny bar height fall back to a point tick in `midpointColor ?? labelColor`.
  - Degenerate `low == high` rows in `"bar"` style draw a vertical tick (unless an explicit `midpoint` diamond renders with positive radius).
  - `showValues` defaults `true`, placing `(low, left)` and `(high, right)` outside (`low == high` picks `(low, right)` and flips left if blocked).
  - Under `"bar"`, labels crossing reference lines, legends, or obstacles flip inside with WCAG contrast; under `"diverging"`, each endpoint flips within its own half using that half's resolved color.
  - Preset legend entries are opt-in (defaulting `legendLoc` to `"top"` when non-empty): `"uniform"` emits `[rangeLabel, midpointLabel]` (emitting `midpointLabel` only when at least one range sets `midpoint`); `"diverging"` emits `[lowLabel, highLabel, midpointLabel]` filtered to present raw data spans (`low < midpoint` / `midpoint < high`), always showing `midpointLabel` when set.

### XY Presets (`scatter`, `bubble` & `xyLines`)

- Use `scatterSeries(name, points, { color?, shape? })`, `bubbleSeries(name, points, { color? })`, and `xyLineSeries(name, points, { color?, lineStyle?, marker?, emphasis?, markerPlacement? })` (all require non-empty `series` and non-empty `points` per series). Omitted `xLim`/`yLim` add `5%` (`scatter`), `12%` (`bubble`), or `0%` (`xyLines`) headroom; explicit limits add none and clip/omit out-of-range geometry.
- **Logarithmic scales (`xScale`, `yScale`):** Default `"linear"`; `"log10"` transforms the axis multiplicatively with `{1, 2, 5} * 10^k` major ticks, density-guarded minor tick marks, and no zero baseline.
  - On any `"log10"` axis, every series point, explicit limit, and XY mark value on that axis must be `> 0`, `xDomainMode`/`yDomainMode: "zeroAnchored"` is rejected, and `log10`-collapsed spans fail Pass 1 (`INVALID_CHART`).
- **`scatter`:** `shape` cycles 6 `ChartMarkerShape` variants (no `"none"`). Optional `point.label` places around the marker perimeter (with `calloutFill` backdrop if crossing geometry) and falls back to radial hairline leaders when dense points collide or exit the viewport. Series legend defaults `"top"` (`1..N` series).
- **`bubble`:** Every `point.size` must be `> 0`; optional `sizeMax` must be `> 0` and `>=` max `point.size` across all points including clipped ones so zooming does not rescale radii. Draws largest bubbles first (`fillOpacity` default `0.72`); `point.label` prefers centered inside-circle placement when fitting cleanly, falling back to perimeter or radial leaders. Series legend defaults `"top"` (`1..N` series).
- **`bubble` size legend (`sizeLegendLoc`, `sizeLegendStyle`):**
  - `sizeLegendLoc` defaults `"bottom"` (`"top"` | `"none"`); `sizeLegendStyle` defaults `"inline"` (`"nested"` draws compact bottom-aligned concentric circles with PAV-spaced leaders). Setting `sizeLegendStyle` with `sizeLegendLoc: "none"` fails Pass 1 (`INVALID_CHART`).
  - When a single-row `"inline"` or `"nested"` size legend shares `"top"` or `"bottom"` with a one-row series legend and both fit, series (left) and size (right) share one row; when stacked, `"bottom"` puts the size legend below (outside) and `"top"` puts it below (inside) the series legend.
- **`xyLines`:** Plots multi-series lines in authored point order (`points: [{ x, y }]`, supporting irregular numeric X spacing and phase trajectories) with `0%` auto-domain headroom and overflow-free 2D slab clipping under explicit `xLim`/`yLim`.
  - Supports `emphasis` and `markerPlacement` (same rules as `multiScenarioLines`) and `interpolation: "linear" | "smooth"` (default `"linear"`; `"smooth"` requires strictly increasing `x` per series, and strictly increasing `log10(x)` when `xScale: "log10"`, else `INVALID_CHART`).
  - `marker` defaults `"auto"` (cycling 6 shapes, or `"none"`); `endLabels` defaults `"nameAndValue"` (`"name"` | `"none"`, formatting raw terminal `y` via `yValueFmt`), and omitted `legendLoc` suppresses series entries while `endLabels != "none"` (same rule as `multiScenarioLines`).
  - Terminal points within `15%` of `x_domain.max` (when equal to the rightmost in-X-range plotted point) promote to outside right-edge 1D PAV labels with connectors; earlier or looping terminals route inline, and terminals with `x` outside `[x_min, x_max]` omit end labels.

### Non-Cartesian Presets (`pie`/`donut`, `treemap`/`groupedTreemap`, `sankey`)

- **`pie` & `donut`:** Use `pieSlice(label, value > 0, { color? })` (finite sum, positive non-underflowing shares; sweeps clockwise from 12 o'clock in input order). `donut` adds `innerRadiusRatio` (`0.25..=0.85`, default `0.58`), `centerValue`, and `centerLabel` (`CHART_LABEL_COLLISION` if overflowing hole).
  - `sliceLabels` defaults `"percent"` (`percentFmt` defaults `"{:.0%}"`); `labelPlacement` defaults `"auto"` (inside when fitting, else outside with share-monotonic promotion; `"inside"` emits `CHART_LABEL_COLLISION` if any slice overflows).
  - `legendLoc` defaults `"none"` for `"nameAndPercent"`/`"nameAndValue"` and `"right"` otherwise.
- **`treemap` & `groupedTreemap`:** Use `treemapItem(label, value > 0, { color? })` and `treemapGroup(label, items, { color? })` (`percentFmt` defaults `"{:.0%}"`). Palette cycling and external legend order follow input order; `sort` (`"descending"` default | `"none"`) affects spatial packing only.
  - On `groupedTreemap`, `tiling` defaults `"squarified"`; `"columns"` builds Marimekko-style 100%-height columns sized by group share with wrapped outside top group headers and clean gutters.
  - `tilePercentBase` defaults `"total"` (grand-total share); `"group"` formats tile percentages as within-group shares. `showGroupTotals: true` adds bottom group totals and requires `tiling: "columns"` (`INVALID_CHART` otherwise).
  - Tile labels (`tileLabels` default `"nameAndPercent"`) degrade progressively (`stacked -> 1-line -> name-only -> silent omit`) and group headers (`groupLabels` default `"name"`) and column totals omit silently when tight, without emitting `CHART_LABEL_COLLISION`. External legend defaults `"none"`; when enabled, external legend entries overflowing chart bounds still emit `CHART_LABEL_COLLISION`.
- **`sankey`:**
  - Uses `sankeyStage(nodes, { label? })`, `sankeyNode(id, label, { color?, value? })`, and `sankeyLink(source, target, value > 0, { color? })`.
  - Topology (`INVALID_CHART`): Requires `>= 2` stages, non-empty nodes per stage, `>= 1` link, unique `node.id`, strict forward `source.stage < target.stage` (skip-column links supported), no duplicate `(source, target)` links, and no isolated nodes.
  - Node value defaults to `max(sum_in, sum_out)`; optional explicit `node.value` must be `>= max(sum_in, sum_out)` for lossy funnels (`percentFmt` formats `val / totalInflow` where `totalInflow = sum_v max(0, val(v) - sum_in(v))`, default `"{:.0%}"`).
  - `linkColorMode` defaults `"source"` (`"target"` | `"neutral"` using `mutedBarColor`), with `fillOpacity` default `0.38`.
  - `nodeLabels` defaults `"nameAndValue"` (outer stages anchor outside; interior stages anchor right with a backdrop when crossing visible ribbons); displaced labels draw connectors, and optional `stages[c].label` reserves one top header band.

### Categorical Overlay Marks (`marks`)

0-based `u32` slot indices index `categories`, `steps`, or `ranges`. `labelPlacement` defaults `"inline"` (`"legend"` adds a legend entry; setting `labelPlacement` without `label` fails Pass 1 with `INVALID_CHART`):

- **`referenceLine(value, opts?)`:** Value-axis line (defaults `referenceLineColor`, `"dashed"`). On horizontal bars, crossing outside labels relocate inside host bars when clean; remaining hits gap-break the line.
- **`categoryLine(categoryIndex, opts?)`:** Category divider (`position` default `"center"` | `"start"` | `"end"`; defaults `referenceLineColor`, `"dashed"`). Contributes nothing to value domains and is never value-clipped.
- **`valueBand(start, end, opts?)` / `categoryBand(startIndex, endIndex, opts?)`:** Paints behind series (`color` default `actualColor`, `opacity` default `0.12` scaling resolved alpha; pass `1` to keep `#RRGGBBAA` verbatim; optional `edgeStyle`). `value` requires `start < end`; `category` requires `startIndex <= endIndex < slotLen`.
- **`pointMarker({ categoryIndex, value, shape?, label?, labelPlacement?, color? })`:** Haloed marker (default `"diamond"`, `referenceLineColor`).
- **`growthArrow({ startIndex, endIndex, startSeriesIndex?, endSeriesIndex?, startValue, endValue, label, color?, style? })`:** Stepped bracket with required single-line `label` (no legend). `startSeriesIndex`/`endSeriesIndex` work only on `groupedBars` and `groupedHorizontalBars` (`startIndex == endIndex` requires distinct series indices). Omitted `color` resolves by sign (`positiveColor`/`negativeColor`/`referenceLineColor`); `style` defaults `"pill"` (`"plain"` drops the bordered pill box).
- **`callout({ categoryIndex, value, text, color?, style?, leaderStyle?, pointer? })`:** Unclipped obstacle-avoiding leader and annotation (`color` defaults `series[0]`; `\n` allowed in `text`). Across bar presets, relocates blocking bar-crown labels inside or lifts a stem past them.
  - `style` defaults `"card"` (`"plain"` drops the card border, backdrop, and anchor dot); `leaderStyle` defaults `"straight"` (`"curved"` draws a cubic Bézier leader).
  - `pointer` defaults `"none"`; `"anchor"` draws a filled pointer triangle at the data point (replacing the `"card"` anchor dot), and `"label"` attaches a filled pointer triangle to whichever annotation edge (`bottom` when above, `top` when below, `left`/`right` when to the side) faces the anchor.
- **`lineOverlay({ values, axis, label?, color?, lineStyle?, interpolation?, marker?, emphasis?, markerPlacement?, showValues? })`:**
  - Vertical presets only (`INVALID_CHART` on horizontal presets and `footballField`). Accepts sparse `values` (`>= 1` non-`null`; always breaks across `null` entries with no `gapMode`), and `label` always adds a legend entry.
  - Defaults: `color = referenceLineColor`, `lineStyle = "solid"`, `interpolation = "linear"`, `marker = "auto"`, `emphasis = "secondary"`, `showValues = false` (`markerPlacement` fails when `marker: "none"`, `INVALID_CHART`).
  - `axis: { type: "primary" }`: Multiple allowed; shares left Y-axis and inherits preset `valueFmt`.
  - `axis: { type: "secondary", axisLabel?, valueFmt?, yLim?, domainMode? }`: At most 1 per chart (`INVALID_CHART` on a 2nd); draws spineless right Y-axis (`domainMode` default `"autoFit"`) without inheriting primary `valueFmt`, and requires `endLabels: "none"` on `multiScenarioLines`/`stackedArea`/`stackedTimelineBars` (`INVALID_CHART`).
- **Mark domains, clipping & layering:**
  - Primary value-bearing marks (excluding secondary `lineOverlay`) feed omitted primary auto-domains. Under explicit `yLim`/`xLim`, out-of-range marks and `growthArrow`s with either endpoint outside omit; partial `value` bands clamp and drop clamped edges; `lineOverlay` clips per axis.
  - Legend-contributing marks append in declaration order (persisting when clipped) and auto-show a marks-only `"top"` legend when the preset hides its own legend (`legendLoc: "none"` hides all). Cartesian layers paint `band`s behind series and finish with `-> legend` on top.

### Dual-Numeric XY Overlay Marks (`scatter`, `bubble` & `xyLines` Only)

- Use separate XY constructors: `xReferenceLine`/`yReferenceLine`, `xBand`/`yBand` (`start < end`), `xyPointMarker({ x, y, ... })`, and `xyCallout({ x, y, text, color?, style?, leaderStyle?, pointer? })` (same `style`/`leaderStyle`/`pointer` options as categorical `callout`).
- TS builders reject unknown categorical mark types and keys upfront with `INVALID_VALUE`; categorical `referenceLine()` (whose keys are a subset of XY `referenceLine` keys, missing required `axis`) and raw JSON fail at `compile()` with `INVALID_JSON`.
- X/Y marks feed their respective omitted auto-domains without headroom and clip independently per axis (`pointMarker`/`callout` omit if outside either axis).

### Compact Mode & `clipped` Audit Triggers

- **Compact mode:** Activates `typography.compact` and `lineWidths.compact` when `viewport.width < narrowWidth` or `viewport.height < shortHeight`; max axis ticks drop `6 -> 5` on the corresponding constrained axis.
- **`clipped` cue (`toMarkdown("layout")`):**
  - Fires only when explicit `yLim`/`xLim` (or secondary `lineOverlay.axis.yLim`) clips drawn data or marks (`v < min || v > max`; exact boundary equality is unclipped).
  - Zero-anchored presets also check `0.0` (truncated non-zero baselines report `clipped`); `footballField`, `multiScenarioLines`, `scatter`, `bubble`, and `xyLines` exclude `0.0`. Category marks and non-Cartesian presets never report `clipped`.

## 3. `ValueFormatSpec` & Standalone Formatters

```text
<prefix>{:[+(]?[,]?[.<prec>]?[fd%]?}<suffix>
```

- **Syntax:** Rejects control chars (`CONTROL_CHARACTER`) and requires one `{:...}` block with no stray braces (no brace escaping, width/zero-padding, `-`/space signs, or `e`/`g`).
- **Sign & currency splitting:**
  - Omitted sign shows `-` on negatives, `+` adds `+` on post-rounding positives, and `(` wraps negatives as `(currency + digits + % + suffix)`; post-rounding zero omits all signs and parentheses.
  - Put `+` inside `{:...}` (or call `formatSignedDelta(value, "${:,.0f}")`) rather than in `<prefix>`, because `<prefix>` emits literally on every value (`"+${:,.0f}"` produces `"+-$25"` on `-25`).
  - When `<prefix>` ends flush with a Unicode `Sc` currency symbol (optionally preceded by `[A-Z]{1,3}` after start or non-alphanumeric, e.g., `"US$"`), `-`, `+`, and `(` split before the currency prefix.
  - Keep the currency symbol directly adjacent to `{:...}`; any trailing character such as a space or invisible `\u2060` disables splitting (`"$\u2060{:,.1f}B"` renders `"$-18.1B"`).
  - Examples: `"${:,.1f}B"` -> `"-$18.1B"`, `"${:+,.0f}"` -> `"+$25"` / `"-$25"`, and `"${:(,.0f}"` -> `"($25)"`.
- **Grouping, precision, normalization & kind:**
  - `,` adds thousands separators; `.<prec>` accepts `0..=100` (disallowed on `d`). Omitted `.<prec>` on default/`f`/`%` emits normalized shortest decimals without trailing fractional zeros (not 6 decimals).
  - Non-zero finite values normalize to at most 15 significant decimal digits via half-away-from-zero before `%` exponent shifting and fixed-decimal rounding, matching Excel display parity (`0.7 + 0.1435 -> "84.4%"`, `0.1 + 0.2 -> "0.3"`, `1_234_567_890_123_456 -> "1,234,567,890,123,460"`).
  - `d` rounds half-away-from-zero to integer; `%` shifts the decimal exponent by `+2` and appends `%`, rejecting `value * 100` overflow (`INVALID_CHART` in charts, `INVALID_VALUE` in standalone helpers).
- **Standalone helpers (`"f10-engine"`, WASM-backed):** `formatNumber(value, format?)` (omitted format uses grouped 15-significant-digit normalized decimals) and `formatSignedDelta(value, format?)` (forces `+` on post-rounding positives). Throw `CONTROL_CHARACTER` on control chars and `INVALID_VALUE` (no `astPath`) on syntax/type/precision/overflow errors.

## 4. `exhibit` Composition Helper

- `exhibit({ title?, subtitle?, body, source?, gap?, headerGap?, bodySize?, id?, label?, ...BoxWrapperOptions })` lowers to a plain `StackSpec` or `BoxSpec` (no canonical `{ type: "exhibit" }` node).
- **`headerGap`:** Wraps `title` and `subtitle` in an inner `stack` only when `title`, `subtitle`, **and `headerGap`** are all defined; omitting `headerGap` places both directly in the outer `stack` separated by `gap`.
- **`bodySize`:** Defaults to `{ type: "flex", weight: 1 }` (takes a `SlotSizeSpec`, not `flex(1, node)`) so `chart` bodies receive bounded height. Pass `{ type: "auto" }` for intrinsic-height bodies (`table`) inside a vertically unbounded `stack` to avoid `UNBOUNDED_SIZE`.
- **Framing:** Any `BoxWrapperOptions` key wraps the inner `stack` in a `box` (placing `id`/`label` on the wrapper, defaulting wrapper `align: "stretch"`, keeping `clip` explicit, and leaving wrapper `valign` omitted so `flex` bodies still receive remaining height).
