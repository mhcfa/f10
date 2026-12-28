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
  - `colSpan == 1` body cells: `align` resolves `cell > column > "start"`; `textStyle` resolves `cell > column > row-kind > tableStyle.textStyle`; `color` resolves inner-entity-wins (`cell.color > cell.textStyle.color > column.color > column.textStyle.color > row-kind.color > tableStyle.textStyle.color`).
  - Header rows skip `column.fill`, `column.color`, and `column.textStyle` (`colSpan == 1` headers still inherit `column.align`). `colSpan > 1` cells (header or body) skip all four column-tier fields (`align`, `fill`, `color`, `textStyle`) and default `align` to `"start"`.
  - `valign` resolves `cell > row-kind > tableStyle.valign` (`"start"`). Header padding uses `headerPadding ?? cellPadding`; `cell.indent` adds to left inset.

### Border Collapse & Column Width Solver

- **Horizontal border precedence:** `outerRule` (`topRule`/`bottomRule`) `> total > subtotal > section > headerBottom > rowRule`. On same-tier interior boundaries, `above.*Bottom` beats `below.*Top`.
- **Boundary rules:**
  - Interior: `Header | Header` uses `headerRowRule` only; `Header | Body` uses body row-kind top `?? headerBottom` (never `rowRule`).
  - Outer edges: Top edge falls back from `topRule` to the first body row's kind top on body-only tables; bottom edge falls back from `bottomRule` to the last row's kind bottom (`headerBottom` on header-only tables).
- **Vertical `colRule`:** Reserves `(N - 1) * thickness` between columns and breaks across `colSpan > 1` rows.
- **Column solver (`pt -> auto -> fr`):**
  - Distributes `colSpan > 1` deficits proportionally across spanned `auto` columns only, then reserves `pt` widths, `colRule` gaps, and a minimum `fr` pool so `auto` cannot starve `fr`.
  - Tables with `fr` fill `Tight`/`Loose` width (`UNBOUNDED_SIZE` if unbounded); no-`fr` tables shrink-wrap under `Loose`. Emits at most one horizontal `OVERFLOW`, vertical `OVERFLOW`, and deduplicated `MISSING_GLYPH`; empty cells add `0pt` text height.

## 2. Charts (18 Presets & Overlay Marks)

### `chart(spec, options?)` & Shared Chart Rules

- **Wrapper vs leaf & boundedness:** See `references/primitives-and-layout.md` for `BoxWrapperOptions` (`id` placement, explicit `clip`, and both-axis `UNBOUNDED_SIZE`). Canonical `chart({...})` and raw JSON require `{ min, max }` objects for `yLim`/`xLim`/`lineOverlay.axis.yLim`; `[min, max]` tuples work only in preset builders and `lineOverlay()`.
- **Active theme & chrome:** The active scoped theme must define `ThemeSpec.chart` (`MISSING_CHART_THEME`). Charts emit no title/subtitle/source chrome (compose with `exhibit()`).
- **Eager Pass 1 string & format checks:**
  - Every supplied chart string must be non-blank (`INVALID_VALUE`) and control-char-free including `\n` (`CONTROL_CHARACTER`), even when unused (e.g., `forecastLabel` without `forecastStart`, `sizeLabel` when `sizeLegendLoc === "none"`).
  - Pass 1 checks every chart format spec (`valueFmt`, `xValueFmt`, `yValueFmt`, `sizeFmt`, `percentFmt`, secondary `lineOverlay.axis.valueFmt`) against data values, totals, shares, samples, and candidate ticks even when labels are `"none"` (`INVALID_CHART` on syntax, precision, or `%` overflow). On `stackedTimelineBars`/`stackedHorizontalBars`, per-segment `series[s].values[c]` check only when `segmentLabels: "fit"`; `stackedArea` `"percent"` checks normalized `[0, 1]` shares/totals.
- **Domain, headroom & clipping:**
  - Zero-size or wholly out-of-range bars omit rect emission; explicit `yLim`/`xLim` clips plotted geometry without `OVERFLOW` (out-of-range bar labels clamp unclipped).
  - Vertical bar/bridge presets add `12%` auto-domain headroom when `yLim` is omitted and value/total labels are enabled (and `style: "lollipop"` adds `12%` headroom on both `timelineBars` and `horizontalBars` regardless of `showValues`); horizontal `"bar"` presets and `footballField` add no headroom and reserve exact measured margins.
- **Shared preset options:**
  - `forecastStart` (`u32 < categories.length`, on `timelineBars`, `stackedTimelineBars`, `multiScenarioLines`, `stackedArea`): Shades forecast zone, draws dashed divider (`> 0`), and contrast-tints forecast ticks. Only `timelineBars` adds Actual/Forecast legend entries and tints forecast bars/value labels.
  - `categoryTickStep` (`u32 >= 1`, on all 6 vertical Cartesian presets): Anchors index `0` and renders `idx % step === 0`. Pass 1 validates all category strings; Pass 3 checks `MISSING_GLYPH` and tick collisions only on rendered ticks.
  - `segmentLabels: "fit"` (`stackedTimelineBars`, `stackedHorizontalBars`): Centers WCAG-contrasting labels inside segments that fit and clear legends/markers/callouts. Rendered segment labels add a `calloutFill` backdrop when crossed by a `lineOverlay`, while non-fitting or occluded segments omit silently without `CHART_LABEL_COLLISION`.
  - `legendNcol`: Defaults to `1` on `"right"` (`pie`, `donut`, `treemap`, `groupedTreemap`) and auto-wraps on `"top"`/`"bottom"`.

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

### Vertical & Horizontal Bar Presets

- **`timelineBars`:**
  - Requires non-empty `categories` and same-length dense `f64` `values`; `style` defaults `"bar"` (`"bar" | "lollipop"`), `showValues` defaults `true`, and `legendLoc` defaults `"top"` when entries exist.
  - `style: "lollipop"` draws baseline-anchored stems with unclipped haloed endpoint dots (including on `0`, with no stem), uses circular marker legend swatches, adds `12%` auto-domain headroom even when `showValues: false`, offsets outside value labels past the dot, and rejects `valueLabelPlacement: "insideCenter" | "insideEnd"` (`INVALID_CHART`).
  - `forecastStart` tints forecast bars and value labels with `forecastColor` and adds Actual/Forecast legend entries (`forecastStart === 0` emits Forecast only unless `actualLabel` is set; `actualLabel` without `forecastStart` emits one legend entry).
- **`stackedTimelineBars`:**
  - Uses `barSeries(name, values, { color? })`; positive values stack up and negative values stack down from `0` (per-column sums must stay finite `f64`, else `INVALID_CHART`).
  - `showTotals` defaults `true` (placed below only when `posSum == 0 && negSum < 0`). Supports `segmentLabels: "none" | "fit"`, `forecastStart`, and `legendLoc` (default `"top"`).
- **`groupedBars`:** Uses `barSeries()`; side-by-side bars in category-major, series-inner order. `showValues` defaults `true`; `legendLoc` defaults `"top"` (including 1 series).
- **`varianceBridge`:** Uses `bridgeTotal(label, value)` and `bridgeDelta(label, value)` (`steps` non-empty; marks index `steps`).
  - Running cursor starts at `0`: `"total"` draws `[0, value]` and resets cursor; `"delta"` spans `[cursor, cursor + value]` (`INVALID_CHART` on overflow).
  - `showValues` defaults `true` (deltas use `formatSignedDelta`). Omitted `legendLoc` suppresses step entries (showing marks-only `"top"` if marks add entries); explicit visible `legendLoc` filters `[Total, Positive, Negative]` to present kinds.
- **`horizontalBars`:** `categories[0]` at top; `style` defaults `"bar"` (`"bar" | "lollipop"`), `showValues` defaults `true`.
  - `colorMode: "uniform"` (default) rejects `positive*`/`negative*` fields (with `highlightIndex`, peers use `barColor ?? mutedBarColor`); `"bySign"` rejects `barColor`/`barLabel` (under `style: "lollipop"`, unhighlighted `0` dots use `mutedBarColor` while keeping `positiveLabel`/`negativeLabel` presence strictly `v > 0` / `v < 0`).
  - `style: "lollipop"` draws horizontal stems with unclipped haloed dots (including on `0`), circular marker legend swatches, `12%` auto-domain headroom, coupled deficit outer label padding, and rejects `valueLabelPlacement: "insideCenter" | "insideEnd"` (`INVALID_CHART`).
  - Preset legend entries are opt-in (`legendLoc` defaults `"top"` when non-empty): `highlightLabel` (emitted only when `highlightIndex` is set), then `barLabel` (`"uniform"`) or present-sign `positiveLabel`/`negativeLabel` (`"bySign"`).
- **`groupedHorizontalBars` & `stackedHorizontalBars`:** Horizontal twins of `groupedBars` and `stackedTimelineBars` reusing `barSeries()` with `xLim`, `legendLoc` default `"top"`, and `showValues` / `showTotals` + `segmentLabels` parity.

### Line, Area & Range Presets

- **`multiScenarioLines`:** Uses `lineSeries(name, values, { color?, lineStyle?, marker? })` where `values` is sparse `(number | null)[]` with `>= 1` non-`null` point (`marker` defaults `"auto"` cycling 6 shapes).
  - `gapMode` defaults `"break"` (splitting polylines across `null` entries); `"connect"` bridges interior `null`s with continuous slab-clipped segments (preserving dash/dot phase and `StrokeReveal` + `AlongStroke` progression) while keeping leading/trailing `null`s unbridged, markers strictly at non-`null` points, and `endLabels` terminal selection unchanged.
  - `endLabels` defaults `"nameAndValue"` (`"name"` | `"none"`), labeling early-ending series inline and separating crowded right-edge labels with connectors. Omitted `legendLoc` suppresses series entries while `endLabels != "none"` (showing marks-only `"top"` if marks add entries).
- **`stackedArea`:** Uses `areaSeries(name, values, { color? })` (`AreaSeriesSpec = BarSeriesSpec`), requiring `categories.length >= 2`, non-negative dense `f64` values (`>= 0`), and finite cumulative sums; stacks bottom-to-top (`series[0]` at bottom). `fillOpacity` defaults `0.78` (`0` omits fills; inactive `[0, 0]` intervals omit top-edge strokes).
  - `stackMode`: `"absolute"` (default) or `"percent"`. Under `"percent"`, each column normalizes to `[0, 1]` and omitted `valueFmt` defaults to `"{:.0%}"`.
  - Under `"percent"`, primary marks/overlays operate in `[0, 1]` while secondary `lineOverlay` stays on `y2`; all-zero columns or positive `value / total` underflow fail with `INVALID_CHART`.
  - `endLabels` defaults `"nameAndValue"` (formats final value or normalized share under `"percent"`); same legend suppression rule as `multiScenarioLines`.
- **`footballField`:** Uses `footballFieldRange(label, low, high, { midpoint?, color?, lowColor?, highColor? })` (`ranges[0]` at top; marks index `ranges`). Requires `low <= high` and optional `midpoint` in `[low, high]` (`midpoint: null` throws `INVALID_VALUE` in builders; omitted in raw JSON).
  - `colorMode`: `"uniform"` (default) or `"diverging"` (sensitivity tornado split around `midpoint`).
    - `"uniform"` allows `barColor`, `rangeLabel`, and per-range `color`, and rejects `lowColor`/`highColor`/`lowLabel`/`highLabel` and per-range `lowColor`/`highColor` (`INVALID_CHART`).
    - `"diverging"` requires `midpoint` on every range, allows `lowColor` (default `negativeColor`), `highColor` (default `positiveColor`), `lowLabel`, `highLabel`, and optional per-range `lowColor`/`highColor` overrides (for inverted drivers), and rejects `barColor`/`rangeLabel` and per-range `color` (`INVALID_CHART`). Omitted `midpointColor` defaults to `(labelColor, markerHaloColor)` for diamond contrast across split halves; degenerate `low == midpoint == high` rows with tiny bar height fall back to a point tick in `midpointColor ?? labelColor`.
  - Degenerate `low == high` rows draw a vertical tick (unless an explicit `midpoint` diamond renders with positive radius).
  - `showValues` defaults `true`, placing `(low, left)` + `(high, right)` outside (flipping inside with WCAG contrast when crossing reference lines/legends/obstacles; under `"diverging"`, each endpoint flips strictly within its own `[low, midpoint]` or `[midpoint, high]` half using that half's resolved color); `low == high` picks `(low, right)` and flips left if right hits viewport, obstacles, or reference lines.
  - Preset legend entries are opt-in (defaulting `legendLoc` to `"top"` when non-empty): `"uniform"` emits `[rangeLabel, midpointLabel]` (emitting `midpointLabel` only when at least one range sets `midpoint`); `"diverging"` emits `[lowLabel, highLabel, midpointLabel]` filtered to present raw data spans (`low < midpoint` / `midpoint < high`), always showing `midpointLabel` when set.

### XY Presets (`scatter`, `bubble` & `xyLines`)

- Use `scatterSeries(name, points, { color?, shape? })`, `bubbleSeries(name, points, { color? })`, and `xyLineSeries(name, points, { color?, lineStyle?, marker? })` (all require non-empty `series` and non-empty `points` per series). Omitted `xLim`/`yLim` add `5%` (`scatter`), `12%` (`bubble`), or `0%` (`xyLines`) headroom; explicit limits add none and clip/omit out-of-range geometry.
- **`scatter`:** `shape` cycles 6 `ChartMarkerShape` variants (no `"none"`). Optional `point.label` places around the marker perimeter (with `calloutFill` backdrop if crossing geometry). Series legend defaults `"top"` (`1..N` series).
- **`bubble`:** Every `point.size` must be `> 0`; optional `sizeMax` must be `> 0` and `>=` max `point.size` across all points including clipped ones so zooming does not rescale radii. Draws largest bubbles first (`fillOpacity` default `0.72`); `point.label` prefers centered inside-circle placement when fitting cleanly. Series legend defaults `"top"` (`1..N` series).
- **`bubble` size legend (`sizeLegendLoc`: `"bottom"` default | `"top"` | `"none"`):** When sharing `"top"` or `"bottom"` with `legendLoc` and both fit on one row, series (left) and size (right) render side-by-side on one shared row; when stacked, `"bottom"` puts size legend outside (below) and `"top"` puts it inside (below) the series legend.
- **`xyLines`:** Plots multi-series lines in authored point order (`points: [{ x, y }]`, supporting irregular numeric X spacing and phase trajectories) with `0%` auto-domain headroom and overflow-free 2D slab clipping under explicit `xLim`/`yLim`. `marker` defaults `"auto"` (cycling 6 shapes, or `"none"`); `endLabels` defaults `"nameAndValue"` (`"name"` | `"none"`, formatting raw terminal `y` via `yValueFmt`), promoting rightmost terminal series within `15%` of `x_domain.max` (when equal to the rightmost in-X-range plotted point) to outside right-edge 1D PAV labels with connectors, routing earlier or wide-gap/looping terminals inline, and omitting end labels whose terminal `x` falls outside `[x_min, x_max]`. Omitted `legendLoc` suppresses series entries while `endLabels != "none"` (same rule as `multiScenarioLines`).

### Non-Cartesian Presets (`pie`/`donut`, `treemap`/`groupedTreemap`, `sankey`)

- **`pie` & `donut`:** Use `pieSlice(label, value > 0, { color? })` (finite sum, positive non-underflowing shares; sweeps clockwise from 12 o'clock in input order). `donut` adds `innerRadiusRatio` (`0.25..=0.85`, default `0.58`), `centerValue`, and `centerLabel` (`CHART_LABEL_COLLISION` if overflowing hole).
  - `sliceLabels` defaults `"percent"` (`percentFmt` defaults `"{:.0%}"`); `labelPlacement` defaults `"auto"` (inside when fitting, else outside with share-monotonic promotion; `"inside"` emits `CHART_LABEL_COLLISION` if any slice overflows).
  - `legendLoc` defaults `"none"` for `"nameAndPercent"`/`"nameAndValue"` and `"right"` otherwise.
- **`treemap` & `groupedTreemap`:** Use `treemapItem(label, value > 0, { color? })` and `treemapGroup(label, items, { color? })` (`percentFmt` defaults `"{:.0%}"`; all percentages on `groupedTreemap` are shares of `grandTotal`). Palette cycling and external legend order follow input order; `sort` (`"descending"` default | `"none"`) affects spatial packing only.
  - Tile labels (`tileLabels` default `"nameAndPercent"`) degrade progressively (`stacked -> 1-line -> name-only -> silent omit`) and group headers (`groupLabels` default `"name"`) omit silently when tight, never emitting `CHART_LABEL_COLLISION`. External legend defaults `"none"`.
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
- **`growthArrow({ startIndex, endIndex, startSeriesIndex?, endSeriesIndex?, startValue, endValue, label, color? })`:** Stepped bracket with required `label` (no legend). `startSeriesIndex`/`endSeriesIndex` work only on `groupedBars` and `groupedHorizontalBars` (`startIndex == endIndex` requires distinct series indices). Omitted `color` resolves by sign (`positiveColor`/`negativeColor`/`referenceLineColor`).
- **`callout({ categoryIndex, value, text, color? })`:** Unclipped obstacle-avoiding leader and card (`color` defaults `series[0]`). Across bar presets, relocates blocking bar-crown labels inside or lifts a stem past them.
- **`lineOverlay({ values, axis, label?, color?, lineStyle?, marker?, showValues? })`:** Vertical presets only (`INVALID_CHART` on horizontal/`footballField`). Sparse `values` (`>= 1` non-`null`; always breaks across `null` entries with no `gapMode` option); `label` always adds a legend entry. Defaults: `color = referenceLineColor`, `lineStyle = "solid"`, `marker = "auto"`, `showValues = false`.
  - `axis: { type: "primary" }`: Multiple allowed; shares left Y-axis and inherits preset `valueFmt`.
  - `axis: { type: "secondary", axisLabel?, valueFmt?, yLim?, domainMode? }`: At most 1 per chart (`INVALID_CHART` on a 2nd); draws spineless right Y-axis (`domainMode` default `"autoFit"`) without inheriting primary `valueFmt`, and requires `endLabels: "none"` on `multiScenarioLines`/`stackedArea` (`INVALID_CHART`).
- **Mark domains, clipping & layering:**
  - Primary value-bearing marks (excluding secondary `lineOverlay`) feed omitted primary auto-domains. Under explicit `yLim`/`xLim`, out-of-range marks and `growthArrow`s with either endpoint outside omit; partial `value` bands clamp and drop clamped edges; `lineOverlay` clips per axis.
  - Legend-contributing marks append in declaration order (persisting when clipped) and auto-show a marks-only `"top"` legend when the preset hides its own legend (`legendLoc: "none"` hides all). Cartesian layers paint `band`s behind series and finish with `-> legend` on top.

### Dual-Numeric XY Overlay Marks (`scatter`, `bubble` & `xyLines` Only)

Rejects all categorical `ChartMarkSpec` shapes (`INVALID_VALUE` in TS builders, `INVALID_JSON` in raw JSON), using separate XY constructors: `xReferenceLine`/`yReferenceLine`, `xBand`/`yBand` (`start < end`), `xyPointMarker({ x, y, ... })`, and `xyCallout({ x, y, text, color? })`. X/Y marks feed their respective omitted auto-domains without headroom and clip independently per axis (`pointMarker`/`callout` omit if outside either axis).

### Compact Mode & `clipped` Audit Triggers

- **Compact mode:** Activates `typography.compact` when `viewport.width < narrowWidth` or `viewport.height < shortHeight`; max axis ticks drop `6 -> 5` on the corresponding constrained axis.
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
- **Grouping, precision, normalization & kind:** `,` adds thousands separators; `.<prec>` accepts `0..=100` (disallowed on `d`). All `ValueFormatSpec`, `formatNumber`, and `formatSignedDelta` formatting normalizes non-zero finite values to at most 15 significant decimal digits via half-away-from-zero before `%` exponent shifting and fixed-decimal half-away-from-zero rounding (matching Excel display parity on binary64 arithmetic such as `0.7 + 0.1435` -> `"84.4%"` and `0.1 + 0.2` -> `"0.3"`, while 16-digit safe integers such as `1_234_567_890_123_456` round half-away-from-zero to 15 significant digits -> `"1,234,567,890,123,460"`).
  - Omitted `.<prec>` on default/`f`/`%` emits normalized shortest decimals without trailing fractional zeros (not 6 decimals). `d` rounds half-away-from-zero to integer; `%` shifts the decimal exponent by `+2` and appends `%` while retaining finite `value * 100` overflow validation (`INVALID_CHART` in charts or `INVALID_VALUE` in standalone helpers).
- **Standalone helpers (`"f10-engine"`, WASM-backed):** `formatNumber(value, format?)` (omitted format uses grouped 15-significant-digit normalized decimals) and `formatSignedDelta(value, format?)` (forces `+` on post-rounding positives). Throw `CONTROL_CHARACTER` on control chars and `INVALID_VALUE` (no `astPath`) on syntax/type/precision/overflow errors.

## 4. `exhibit` Composition Helper

- `exhibit({ title?, subtitle?, body, source?, gap?, headerGap?, bodySize?, id?, label?, ...BoxWrapperOptions })` lowers to a plain `StackSpec` or `BoxSpec` (no canonical `{ type: "exhibit" }` node).
- **`headerGap`:** Wraps `title` and `subtitle` in an inner `stack` only when `title`, `subtitle`, **and `headerGap`** are all defined; omitting `headerGap` places both directly in the outer `stack` separated by `gap`.
- **`bodySize`:** Defaults to `{ type: "flex", weight: 1 }` (takes a `SlotSizeSpec`, not `flex(1, node)`) so `chart` bodies receive bounded height. Pass `{ type: "auto" }` for intrinsic-height bodies (`table`) inside a vertically unbounded `stack` to avoid `UNBOUNDED_SIZE`.
- **Framing:** Any `BoxWrapperOptions` key wraps the inner `stack` in a `box` (placing `id`/`label` on the wrapper, defaulting wrapper `align: "stretch"`, keeping `clip` explicit, and leaving wrapper `valign` omitted so `flex` bodies still receive remaining height).
