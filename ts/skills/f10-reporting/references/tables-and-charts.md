# Tables and Charts Reference

Presentation `table` contracts, all 17 chart presets, categorical and XY overlay marks, `ValueFormatSpec` formatting, and `exhibit` composition.

## 1. Tables (`table`)

### Builders & Types

```ts
table({
  id?: string,
  tableStyle: string, // references ThemeSpec.tableStyles
  columns: readonly Maybe<TableColumnInput>[],
  headers?: readonly Maybe<TableHeaderRowInput>[],
  rows?: readonly Maybe<TableRowInput>[],
  label?: string,
}): TableSpec;

tableColumn(width: TableColumnWidthSpec, { align?, fill?, color?, textStyle? }?): TableColumnSpec;
tableHeaderRow(cells: readonly Maybe<TableCellInput>[], { fill? }?): TableHeaderRowSpec;
tableRow(cells: readonly Maybe<TableCellInput>[], { kind?, fill? }?): TableRowSpec;
tableCell(runs: InlinesInput, { colSpan?, align?, valign?, indent?, fill?, color?, textStyle? }?): TableCellSpec;
```

- Shorthand inputs: `TableColumnInput` requires `{ width, align?, fill?, color?, textStyle? }` (no bare track). `TableHeaderRowInput` and `TableRowInput` accept a cell array or object; `TableCellInput` accepts `string`, `InlineSpec`, an inline array, or a cell object.
- Fill asymmetry & raw JSON caveat:
  - In TS builders, `column.fill`, `headerRow.fill`, and `row.fill` accept `FillInput` (`string | FillSpec`) only (`null` or `noFill()` throws `INVALID_VALUE`), while `cell.fill` accepts `CellFillInput` (`null` -> `{ type: "none" }`).
  - In raw canonical JSON, `"fill": null` on any of those four fields deserializes as omitted (`inherit`), not `{ "type": "none" }`.
- Enums & borders: `TableColumnWidthSpec` takes `autoTrack()`, `pt(value)` (`>= 0`), or `fr(weight)` (`> 0`). `align`/`valign` accept `"start" | "center" | "end"` (no `"stretch"`). `TableRowKind` takes `"data"` (default), `"section"`, `"subtotal"`, or `"total"`. Borders (`weight > 0`; `double` `gap >= 0`, thickness `2 * weight + gap`): `solidBorder(weight, color)`, `dashedBorder(weight, color)`, `dottedBorder(weight, color)`, `doubleBorder(weight, gap, color)`.
- Pass 1 invariants:
  - Requires `columns.length >= 1`, `headers.length + rows.length >= 1`, `colSpan >= 1`, `sum(colSpan) == columns.length` on every header and body row (`INVALID_TABLE`), and non-negative `indent`/`cellPadding`/`headerPadding`.
  - Validates `columns[i].{fill,color,textStyle}` eagerly even on header-only tables; blank `tableStyle` fails with `INVALID_IDENTIFIER`. Cells do not support `rowSpan` or nested block containers (use `grid`).

### Style Resolution Lattices

Styling reads `ThemeSpec.tableStyles[tableStyle]` (`UNKNOWN_TABLE_STYLE` if absent):

- Header row fills (`column.fill` ignored): `cell.fill` (`noFill()` / TS `null` clears to transparent) `> headerRow.fill > headerFill > baseFill`.
- Body row fills: `cell.fill` `> row.fill` (for `colSpan == 1`, `row.fill` XOR `column.fill`; for `colSpan > 1`, `column.fill` is skipped) `> row-kind fill` (`sectionFill`/`subtotalFill`/`totalFill`, falling back to `baseFill`, never `stripeFill`) `> stripeFill > baseFill`.
- `TABLE_FILL_CONFLICT`: Setting both explicit `row.fill` and `column.fill` on an un-overridden `colSpan == 1` body cell fails Pass 1. Override with `cell.fill: noFill()` / `{ type: "none" }` (or `null` in TS builders; raw JSON `"fill": null` means inherit and still conflicts).
- Row striping & gradients: Only `"data"` rows stripe and advance 0-based parity (`0` = `baseFill`, `1` = `stripeFill`), even with explicit fills. `"section"` resets parity to `0`; `"subtotal"`/`"total"` do neither. Cell `linearGradient` fills use cell-local `[0, 1] x [0, 1]` coordinates.
- Alignment & `colSpan > 1`: For `colSpan == 1`, alignment resolves `cell.align > column.align > "start"`. For `colSpan > 1`, all column-tier fields (`align`, `fill`, `color`, `textStyle`) are skipped and alignment defaults to `"start"`.
- Typography, color & `valign`:
  - Body rows (`colSpan == 1`): `textStyle` resolves `cell.textStyle > column.textStyle > row-kind > tableStyle.textStyle`; `color` resolves inner-entity-wins `cell.color > cell.textStyle.color > column.color > column.textStyle.color > row-kind.color > tableStyle.textStyle.color`.
  - Header rows & `colSpan > 1`: Skip `column.textStyle` and `column.color` (`cell.textStyle > row-kind > tableStyle.textStyle`; `cell.color > effectiveTextStyle.color`).
  - `valign` resolves `cell > row-kind > tableStyle.valign` (default `"start"`). Each `textStyle` keeps its own `tnum` flag.
- Padding: Header rows use `headerPadding ?? cellPadding`; body rows use `cellPadding`. `cell.indent` adds to left inset.

### Border Collapse, Paint Order & Column Width Solver

- Horizontal border precedence: `outerRule` (`topRule`/`bottomRule`) `> total > subtotal > section > headerBottom > rowRule`. On same-tier interior boundaries, `above.*Bottom` beats `below.*Top`.
- Interior boundaries: `Header | Header` uses `headerRowRule` only; `Header | Body` uses the body row's kind top rule `?? headerBottom` (never `rowRule`).
- Outer boundaries: Top edge falls back from `topRule` to the first body row's kind top rule on body-only tables; bottom edge falls back from `bottomRule` to the last row's kind bottom rule (`headerBottom` on header-only tables).
- Vertical `colRule` & paint order: `colRule` reserves `(N - 1) * thickness` between columns and breaks across `colSpan > 1` rows. Paints `cell fills -> vertical colRules -> collapsed horizontal rules -> cell text/links`.
- Column width solver (`Pt -> Auto -> Fr`):
  - Computes minimum and unwrapped widths from `colSpan == 1` cells, then distributes `colSpan > 1` deficits proportionally across spanned `auto` columns only before resolving tracks.
  - Unbounded horizontal width with any `fr` column emits `UNBOUNDED_SIZE` (`references/primitives-and-layout.md`).
  - Reserves `pt` widths, `colRule` gaps, and a proportional minimum pool for `fr` tracks so `auto` columns do not starve `fr` columns.
  - Tables with `fr` columns fill available width under `Tight` and `Loose`; no-`fr` tables shrink-wrap under `Loose` and expand `auto` columns proportionally toward unwrapped width when constrained.
  - Emits at most one horizontal `OVERFLOW` (max of table minimum overrun and worst cell/span overrun), vertical `OVERFLOW` if total height exceeds bounds, and deduplicated `MISSING_GLYPH`. Empty cells contribute `0pt` text height.

## 2. Charts (17 Presets & Overlay Marks)

### `chart(spec: ChartSpec, options?: ChartOptions): ChartNodeSpec | BoxSpec`

- Leaf vs wrapper: `{ id?, label? }` returns `ChartNodeSpec`. Any `BoxWrapperOptions` wraps the chart in a `BoxSpec` (placing `id` and `label` on the wrapper); unlike `image()`, `clip` is explicit and not auto-enabled on `radius > 0`. Wrap manually (`box({ height }, chart(spec, { id }))`) when you need `id` on the inner chart for `targets()` sub-target discovery.
- Raw `ChartSpec` limits: Canonical `chart({...})` and raw JSON require `{ min, max }` objects for `yLim`, `xLim`, and `lineOverlay.axis.yLim`; `[min, max]` tuples work only in preset builders and `lineOverlay()`.
- Boundedness: Charts require bounded width and height (`UNBOUNDED_SIZE` otherwise; `references/primitives-and-layout.md`). Inside a vertically unbounded `stack`, supply `{ height }` or `{ aspect }` with a bounded width rather than `flex`.

### Shared Chart Rules

- Active theme: The active scoped theme must define `ThemeSpec.chart` (`MISSING_CHART_THEME`). Charts render at `1pt = 1pt` without title/subtitle/source chrome (use `exhibit()`).
- Numeric precision & bounds: See `references/primitives-and-layout.md` Section 6 for `f64`/`f32`/`u32` rules across all 17 presets and marks.
- Eager string validation: Every supplied chart string (categories, step/range/slice/item/group/stage/node/link/series/point/axis/legend/mark/center labels and IDs) must be non-blank (`INVALID_VALUE`) and free of control characters including `\n` (`CONTROL_CHARACTER`), even when unused (for example `forecastLabel` without `forecastStart` or `sizeLabel` when `sizeLegendLoc === "none"`).
- Mark `labelPlacement`: Setting `labelPlacement` without `label` on `referenceLine`, `categoryLine`, `band`, or `pointMarker` fails Pass 1 with `INVALID_CHART`.
- Zero, clipped & degenerate bars: Zero-size, wholly out-of-range, or sub-`f32` zero-size bars omit rect emission. Explicit `yLim`/`xLim` clips plotted geometry without `OVERFLOW` (out-of-range bar labels clamp unclipped).
- Label headroom: Vertical bar/bridge presets add `12%` auto-domain headroom when `yLim` is omitted and value/total labels are enabled (or reserve minimal outer margin padding under explicit `yLim`). Horizontal bar presets and `footballField` add zero `12%` headroom and always reserve exact measured left/right margins.
- Vertical category tick stride (`categoryTickStep?`): Accepted on all 6 vertical Cartesian presets (`timelineBars`, `stackedTimelineBars`, `groupedBars`, `varianceBridge`, `multiScenarioLines`, `stackedArea`) as `u32 >= 1` (`0` -> `INVALID_VALUE`; negative/fractional -> `INVALID_JSON`; rejected on horizontal/non-Cartesian presets). Always anchors index `0` and renders `idx % step === 0` (`step > categories.length` renders index `0` only). Pass 1 still eagerly validates every category/step string; Pass 3 measures, renders, and checks `MISSING_GLYPH` and adjacent tick collisions strictly on rendered ticks.
- Diagnostics & audit cues: See `references/diagnostics-and-cli.md` for `CHART_TOO_SMALL`, `CHART_LABEL_COLLISION` (including vertical adjacent category tick overlaps and Cartesian/XY legend viewport-bounds checks), `MISSING_GLYPH` pre-measurement parity, and `toMarkdown("layout")` cues.

### `timelineBars(options: TimelineBarsOptions): TimelineBarsSpec`

- Required: Non-empty `categories: readonly string[]` and same-length dense finite `f64` `values`. Vertical, `zeroAnchored`, square corners, tabular digits (`tnum`) on value ticks and bar labels.
- `forecastStart?`: 0-based `u32 < categories.length`. Colors bars `idx >= forecastStart` with `forecastColor`, shades the forecast zone, draws a `0.75pt` dashed divider when `forecastStart > 0`, and tints forecast ticks (weight `500`, WCAG `>= 3.0`). Adds Actual + Forecast legend entries (`forecastStart > 0`), or Forecast only (`forecastStart === 0` unless `actualLabel` is set).
- Colors & legend: `actualColor`/`forecastColor` default to theme colors; `actualLabel`/`forecastLabel` default to `"Actual"`/`"Forecast"`. Setting `actualLabel` without `forecastStart` emits one box legend entry.
- Display & marks: `showValues` defaults to `true`; accepts `axisLabel`, `valueFmt` (omitted -> step-aware tick decimals and minimal grouped bar decimals), `yLim`, `categoryTickStep` (`u32 >= 1`), `legendLoc` (default `"top"` when entries exist), `legendNcol` (`u32 >= 1`), and `marks`.

### `stackedTimelineBars(options: StackedTimelineBarsOptions): StackedTimelineBarsSpec`

```ts
barSeries(name: string, values: readonly number[], options?: { color?: string }): BarSeriesSpec;
```

- Required: Non-empty `categories` and `series: readonly Maybe<BarSeriesSpec>[]` (dense finite `f64` `values` matching `categories.length`). Running per-column positive and negative sums must stay finite `f64` (`INVALID_CHART` on overflow).
- Stacking & colors: Positive values stack upward and negative values stack downward from `0` in declaration order, separated by `0.5pt` solid `markerHaloColor` hairlines. Omitted `series[i].color` cycles `ThemeSpec.chart.series`.
- `showTotals`: Default `true`. Renders SemiBold (`600`) `'tnum'` net totals (`posSum + negSum`), placed below only when `posSum == 0 && negSum < 0`, else above.
- `segmentLabels`: `"none"` (default) | `"fit"`.
  - Under `"fit"`, Pass 1 eagerly checks every `series[s].values[c]` against `valueFmt`, and Pass 3 centers Medium (`500`) `'tnum'` labels inside drawn segments when they fit with margin and clear corner legends, `pointMarker`s, `lineOverlay` markers, and `callout` dots.
  - Non-fitting or occluded segments omit silently without emitting `CHART_LABEL_COLLISION`. Rendered segment labels pick higher WCAG contrast between `labelColor` and `markerHaloColor` and add a `calloutFill` backdrop when crossed by a `lineOverlay` polyline.
- `forecastStart?`: Shades the forecast zone, draws the dashed divider (`forecastStart > 0`), and tints forecast category ticks while preserving series colors and keeping the legend to series entries (`legendLoc` defaults to `"top"`). Also accepts `axisLabel`, `valueFmt`, `yLim`, `categoryTickStep`, `legendNcol`, and `marks`.

### `groupedBars(options: GroupedBarsOptions): GroupedBarsSpec`

- Reuses `barSeries()`. Vertical, `zeroAnchored`, side-by-side bars in category-major, series-inner order (no cross-series sum, no `forecastStart`).
- `showValues`: Default `true` (Medium `500` `'tnum'` labels on every `(category, series)` entry, below baseline when negative else above).
- `legendLoc`: Series box swatches in declaration order, defaulting to `"top"` (including 1 series). Accepts `axisLabel`, `valueFmt`, `yLim`, `categoryTickStep`, `legendNcol`, and `marks`.

### `varianceBridge(options: VarianceBridgeOptions): VarianceBridgeSpec`

```ts
bridgeTotal(label: string, value: number): VarianceBridgeStepSpec;
bridgeDelta(label: string, value: number): VarianceBridgeStepSpec;
```

- Required: Non-empty `steps: readonly Maybe<VarianceBridgeStepSpec>[]`. Vertical, `zeroAnchored`, square corners (no `categories` or `forecastStart`; categorical marks index `steps`).
- Running cursor: Starts at `0`. Each `"total"` step draws `[0, value]` and resets cursor to `value` (no equality reconciliation). Each `"delta"` step spans `[cursor, cursor + value]` and updates cursor (`INVALID_CHART` on non-finite overflow).
- Colors & connectors: Defaults `total -> actualColor`, `delta > 0 -> positiveColor`, `delta < 0 -> negativeColor`, overridable via `totalColor`/`positiveColor`/`negativeColor` (no per-step color). Draws `0.75pt` dotted horizontal `mutedLabelColor` connectors between adjacent endpoints inside `[min, max]`.
- `showValues`: Default `true`. Totals use `formatNumber` (SemiBold `600`, `labelColor`); deltas use `formatSignedDelta` (Medium `500`, WCAG `>= 3.0` contrast-gated sign color, `labelColor` for `0`) and flip sides to clear the `0` spine when clean.
- `legendLoc`: Suppressed when omitted (auto-showing a marks-only `"top"` legend if marks add legend entries). Explicit visible `legendLoc` emits `[Total, Positive, Negative]` swatches filtered to present total, positive-delta, and negative-delta steps (`totalLabel`/`positiveLabel`/`negativeLabel` default to `"Total"`/`"Positive"`/`"Negative"`). Accepts `axisLabel`, `valueFmt`, `yLim`, `categoryTickStep`, `legendNcol`, and `marks`.

### `multiScenarioLines(options: MultiScenarioLinesOptions): MultiScenarioLinesSpec`

```ts
lineSeries(
  name: string,
  values: readonly (number | null)[],
  options?: { color?: string; lineStyle?: StrokeStyle; marker?: SeriesMarker },
): LineSeriesSpec;
```

- Required: Non-empty `categories` and `series: readonly Maybe<LineSeriesSpec>[]`. Each `values` matches `categories.length` with `>= 1` non-`null` finite value (`null` breaks lines; isolated points draw markers unless `marker === "none"`).
- Styling & domain: `color` cycles `ThemeSpec.chart.series`; `lineStyle` takes `"solid"` (default) | `"dashed"` | `"dotted"`; `marker` takes `"auto"` (default, cycling `"circle"`, `"triangleUp"`, `"square"`, `"diamond"`, `"triangleDown"`, `"plus"`), `"none"`, or a `ChartMarkerShape` (haloed, out-of-range omitted). `domainMode` defaults to `"autoFit"` (`"zeroAnchored"` optional).
- `endLabels`: `"nameAndValue"` (default, `"{name} {value}"`, `tnum: true`) | `"name"` (`tnum: false`) | `"none"`. Reserves right margin padding, tints via contrast-gated (`>= 3.0`) series color, separates vertically with `0.6pt` connectors when shifted `> 1.0pt`, and labels early-ending series inline near their last point.
- `legendLoc`: `"top" | "bottom" | "upperLeft" | "upperRight" | "lowerLeft" | "lowerRight" | "none"`.
  - When `endLabels != "none"` and `legendLoc` is omitted, series entries are suppressed (showing a marks-only `"top"` legend if marks contribute one). When `endLabels === "none"` or `legendLoc` is explicitly visible, emits series plus mark entries.
  - Combining a `secondary` `lineOverlay` with `endLabels != "none"` fails Pass 1 (`INVALID_CHART`; set `endLabels: "none"`).
- Also accepts `forecastStart` (zone + divider + tinted ticks, no Actual/Forecast legend), `axisLabel`, `valueFmt`, `yLim`, `categoryTickStep`, `legendNcol`, and `marks`.

### `stackedArea(options: StackedAreaOptions): StackedAreaSpec`

```ts
areaSeries(name: string, values: readonly number[], options?: { color?: string }): AreaSeriesSpec;

stackedArea({
  categories: readonly string[],            // >= 2 categories
  series: readonly Maybe<AreaSeriesSpec>[], // stacks bottom-to-top: series[0] at bottom -> series[S - 1] at top
  forecastStart?, axisLabel?, valueFmt?, yLim?,
  fillOpacity?,                             // f32 in 0..=1, default 0.78
  stackMode?,                               // "absolute" (default) | "percent"
  endLabels?,                               // "nameAndValue" (default) | "name" | "none"
  categoryTickStep?, legendLoc?, legendNcol?,
  marks?: readonly Maybe<ChartMarkSpec>[],
}): StackedAreaSpec;
```

- Required & stack order: `categories` (`categories.length >= 2`) and non-empty `series: readonly Maybe<AreaSeriesSpec>[]` (`AreaSeriesSpec = BarSeriesSpec`), stacking bottom-to-top (`series[0]` at bottom -> `series[S - 1]` at top). Each `values` must match `categories.length` with dense finite non-negative `f64` values (`>= 0`) and finite cumulative column sums (`INVALID_CHART` on `< 2` categories, negative values, or sum overflow).
- Domain & `stackMode`: Always `zeroAnchored` (`domainMode`, `showTotals`, `segmentLabels` omitted/rejected). `stackMode` takes `"absolute"` (default, raw cumulative sums with compensated stacking) | `"percent"` (monotonically normalizes each column to `[0, 1]` with top envelope flush at `1.0`; defaults omitted `valueFmt` to `"{:.0%}"` while explicit `valueFmt` overrides it; primary marks and `lineOverlay` operate in `[0, 1]` while secondary `lineOverlay` stays independent on `y2`). Under `"percent"`, zero-valued entries remain valid when column total `> 0`, while all-zero columns or positive entries whose `value / total` underflows to `0` fail Pass 1 with `INVALID_CHART`; Pass 1 checks effective `valueFmt` against normalized shares/totals and primary overlays (never raw unnormalized series values).
- Geometry & `fillOpacity`: Straight polylines centered on category slots; paints all translucent filled band polygons first (`fillOpacity` `f32` in `0..=1`, default `0.78`; `0` omits fills), then opaque top-edge strokes (`1.25pt`/`1.0pt`, omitted on inactive zero intervals `[0, 0]` so zero-value series never overpaint lower series). Filled stack bands register as obstacles so `callout` cards prefer open whitespace above the stack and inline mark labels over filled bands receive `calloutFill` backdrops.
- `endLabels`: `"nameAndValue"` (default, formats each series's own final value—or normalized final share `values[s][last] / total[last]` under `stackMode: "percent"`—with `tnum: true`) | `"name"` (`tnum: false`) | `"none"`. Targets the clamped visible midpoint of each band at the final category, separates vertically with `0.6pt` connectors when shifted `> 1.0pt` (preserving top-to-bottom stack order on ties), and tints via contrast-gated (`>= 3.0`) series color.
- `legendLoc`: Bordered band swatches in declaration order; suppresses series entries when `endLabels != "none"` and `legendLoc` is omitted (auto-showing marks-only `"top"` legend if marks contribute one), and defaults to `"top"` when `endLabels === "none"`. Combining a `secondary` `lineOverlay` with `endLabels != "none"` fails Pass 1 (`INVALID_CHART`; set `endLabels: "none"`).
- Also accepts `forecastStart` (zone + divider + tinted ticks, no Actual/Forecast legend), `axisLabel`, `valueFmt`, `yLim`, `categoryTickStep`, `legendNcol`, and all 7 categorical `marks`.

### `horizontalBars(options: HorizontalBarsOptions): HorizontalBarsSpec`

- Required: Non-empty `categories` (`categories[0]` at top) and dense finite `f64` `values`. Horizontal, `zeroAnchored`, uses `xLim` (no `yLim` or `forecastStart`).
- `colorMode`: `"uniform"` (default) | `"bySign"`.
  - `"uniform"` rejects `positiveColor`/`negativeColor`/`positiveLabel`/`negativeLabel` (`INVALID_CHART`). Without `highlightIndex`, bars use `barColor ?? actualColor`; with `highlightIndex` (`u32 < categories.length`), the highlighted bar uses `highlightColor ?? actualColor` and peers use `barColor ?? mutedBarColor`.
  - `"bySign"` rejects `barColor`/`barLabel` (`INVALID_CHART`). Positive/negative bars use `positiveColor`/`negativeColor`, and optional `highlightIndex` bolds its label (`600`) and uses `highlightColor ?? signColor`.
- Explicit-only legend: Emitted only when active labels are set (`legendLoc` defaults to `"top"` when non-empty). `highlightLabel` emits only when `highlightIndex` is set, followed by `barLabel` (`"uniform"`) or present-sign `positiveLabel`/`negativeLabel` (`"bySign"`).
- `showValues`: Default `true` (`600` on `highlightIndex`, `500` on peers; left of negative bars, right of zero/positive bars). Accepts `axisLabel`, `valueFmt`, `xLim`, `legendLoc`, `legendNcol`, and `marks`.

### `groupedHorizontalBars` & `stackedHorizontalBars`

- `groupedHorizontalBars`: Horizontal twin of `groupedBars` reusing `barSeries()`, using `xLim` (no `yLim`/`forecastStart`), category-major top-to-bottom series order, `showValues` default `true`, and `legendLoc` default `"top"` (incl. 1 series).
- `stackedHorizontalBars`:
  - Horizontal twin of `stackedTimelineBars` reusing `barSeries()`, using `xLim` (no `yLim`/`forecastStart`), with positive segments stacking right and negative segments stacking left separated by `0.5pt` vertical hairlines.
  - Supports `showTotals` (default `true`, SemiBold `600`, placed left only when `posSum == 0 && negSum < 0`), `segmentLabels: "none" | "fit"` (same omission and WCAG contrast rules as `stackedTimelineBars`, `3.5pt`/`2.5pt` horizontal insets), and `legendLoc` default `"top"`.

### `footballField(options: FootballFieldOptions): FootballFieldSpec`

```ts
footballFieldRange(
  label: string,
  low: number,
  high: number,
  options?: { midpoint?: number; color?: string },
): FootballFieldRangeSpec;
```

- Required: Non-empty `ranges: readonly Maybe<FootballFieldRangeSpec>[]` (`ranges[0]` at top). Horizontal, uses `xLim` and `domainMode` (default `"autoFit"`); categorical marks index `ranges` (no `yLim`/`forecastStart`).
- Bounds: Requires finite `f64` `low <= high` (`INVALID_CHART` if `low > high`) and optional `midpoint` in `[low, high]` (`midpoint: null` throws `INVALID_VALUE` in TS builders; raw JSON treats `"midpoint": null` as omitted).
- Colors, point ranges & midpoints:
  - Fill resolves `range.color ?? barColor ?? actualColor`. Degenerate `low == high` rows omit bar rects and draw a vertical tick (`1.5pt`/`1.25pt`) unless an explicit `midpoint` diamond renders.
  - Optional `midpoint` renders a diamond marker capped to stay inside bar height; omitted `midpointColor` picks contrasting fill against the bar color (or `range.color` on point ranges).
- `showValues`: Default `true`. Prefers outside endpoint labels (`(low, left)` + `(high, right)`, or single `(low, right)` for `low == high`), flipping labels inside with WCAG-contrasting text when crossing a vertical `referenceLine`, corner legend, or obstacle if space clears the midpoint diamond and sibling label.
- Legend: Explicit-only (`[rangeLabel, midpointLabel]`, defaulting to `"top"` when non-empty; `midpointLabel` emits only when at least one range sets `midpoint`). Accepts `axisLabel`, `valueFmt`, `xLim`, `legendLoc`, `legendNcol`, and `marks`.

### `scatter` & `bubble`

```ts
scatterSeries(name: string, points: readonly ScatterPointSpec[], options?: { color?: string; shape?: ChartMarkerShape }): ScatterSeriesSpec;
bubbleSeries(name: string, points: readonly BubblePointSpec[], options?: { color?: string }): BubbleSeriesSpec;

scatter({
  series: readonly Maybe<ScatterSeriesSpec>[],
  xAxisLabel?, yAxisLabel?, xValueFmt?, yValueFmt?, xLim?, yLim?,
  xDomainMode?, yDomainMode?, // both default "autoFit"
  legendLoc?, legendNcol?, marks?: readonly Maybe<XyChartMarkSpec>[],
}): ScatterSpec;

bubble({
  series: readonly Maybe<BubbleSeriesSpec>[],
  xAxisLabel?, yAxisLabel?, xValueFmt?, yValueFmt?, xLim?, yLim?,
  xDomainMode?, yDomainMode?, // both default "autoFit"
  sizeLabel?, sizeFmt?, sizeMax?, sizeLegendLoc?, // default "bottom" ("bottom" | "top" | "none")
  fillOpacity?, // f32 in 0..=1, default 0.72
  legendLoc?, legendNcol?, marks?: readonly Maybe<XyChartMarkSpec>[],
}): BubbleSpec;
```

- Dual-linear XY frame: Independent X and Y linear axes with horizontal and vertical `0.5pt` gridlines, `0.75pt` bottom/left spines, elevated zero baselines when crossing `0`, centered bottom `xAxisLabel`, and top-left `yAxisLabel`.
- Series & auto-domain: Requires non-empty `series` and non-empty `points` per series (`INVALID_CHART`); `color` cycles `ThemeSpec.chart.series`. Omitted `xLim`/`yLim` add `5%` (`scatter`) or `12%` (`bubble`) headroom on non-degenerate spans (keeping `zeroAnchored` anchored at `0`); explicit limits add zero headroom and omit out-of-range points and labels.
- `scatter` markers: `shape` cycles all 6 `ChartMarkerShape` variants when omitted (no `"none"`), drawn at `3.5pt` regular / `2.75pt` compact with a `0.75pt` `markerHaloColor` halo.
- `bubble` scaling & draw order:
  - Every `point.size` must be finite `> 0`; optional `sizeMax` must be finite, `> 0`, and `>=` the max `point.size` across all points including clipped points so zooming never rescales radii.
  - Radius scales by zero-anchored proportional area (`3.0..14.0pt` regular / `2.25..10.0pt` compact), drawing largest bubbles first with fill alpha scaled by `fillOpacity` (default `0.72`) and solid ring stroke.
- `bubble` inline size legend (`sizeLegendLoc: "bottom" | "top" | "none"`, default `"bottom"`): Draws deterministic 1:1 hollow sample circles with optional `sizeLabel` and `sizeFmt`, stacking outside any series legend on the same edge (`"none"` skips rendering while Pass 1 still validates `sizeLabel`/`sizeFmt`/samples).
- Series legend & `point.label`:
  - Series legend defaults to `"top"` for `1..N` series (`legendLoc: "none"` hides it).
  - Optional `point.label` needs no flag: `bubble` prefers centered inside-circle labels (WCAG contrast) when fitting cleanly without hitting smaller bubbles, legends, or callout dots; otherwise labels place around the marker perimeter (as `scatter` always does) with a `calloutFill` backdrop when crossing series geometry.

### `pie` & `donut`

```ts
pieSlice(label: string, value: number, options?: { color?: string }): PieSliceSpec;

pie({
  slices: readonly Maybe<PieSliceSpec>[],
  valueFmt?, percentFmt?, // formats unit share value / total (default "{:.0%}")
  sliceLabels?,           // "percent" (default) | "value" | "nameAndPercent" | "nameAndValue" | "none"
  labelPlacement?,        // "auto" (default) | "inside" | "outside"
  legendLoc?,             // "right" | "bottom" | "top" | "none"
  legendNcol?,
}): PieSpec;

donut({
  slices: readonly Maybe<PieSliceSpec>[],
  innerRadiusRatio?,      // f32 in 0.25..=0.85, default 0.58
  centerValue?,           // explicit WYSIWYG KPI string (weight 600, tnum, 1.35 * axisLabelSize)
  centerLabel?,           // explicit WYSIWYG muted caption (weight 400, tickSize, mutedLabelColor)
  valueFmt?, percentFmt?, sliceLabels?, labelPlacement?, legendLoc?, legendNcol?,
}): DonutSpec;
```

- Non-Cartesian polar presets: Emit zero axes, gridlines, or `marks` (`marks` rejected; `pie` also rejects `innerRadiusRatio`, `centerValue`, and `centerLabel`).
- Slice validation: Requires non-empty `slices`, each with finite `value > 0`, finite cumulative `f64` sum, and non-underflowing positive shares `value / total` (`INVALID_CHART`). Omitted `color` cycles `ThemeSpec.chart.series`. Pass 1 eagerly format-checks every slice against `valueFmt` and `percentFmt` even when `sliceLabels === "none"`.
- Sweep & hole geometry: Sweeps clockwise from 12 o'clock in input order (never auto-sorts) with `markerHaloColor` hairlines (`1.0pt`/`0.75pt`), omitting the radial separator on 100% single-slice charts. `donut` centers `centerValue`/`centerLabel` inside the hole and emits `CHART_LABEL_COLLISION` if they overflow the inner safe radius.
- Slice labels (`tnum: true`, weight `500`, `valueSize`):
  - `"auto"` (default): Places labels inside wedges (WCAG contrast) when fitting cleanly, falling back to outside radial elbow callouts (`0.6pt` `axisColor` leaders). Enforces share-monotonic outside promotion so if a slice of value `v` moves outside, every slice with `value <= v` also moves outside.
  - `"outside"`: Renders all slice labels as outside radial elbow callouts.
  - `"inside"`: Inside-only (`CHART_LABEL_COLLISION` if any label cannot fit its wedge).
- Legend (`PieLegendLoc`): Defaults to `"none"` for `"nameAndPercent"` / `"nameAndValue"` and `"right"` for `"percent"`, `"value"`, or `"none"`. `legendNcol` defaults to `1` on `"right"` and auto-wraps on `"top"`/`"bottom"`. Paint order: wedges -> leaders -> slice labels -> donut center text -> legend.

### `treemap` & `groupedTreemap`

```ts
treemapItem(label: string, value: number, options?: { color?: string }): TreemapItemSpec;
treemapGroup(
  label: string,
  items: readonly Maybe<TreemapItemSpec>[],
  options?: { color?: string },
): TreemapGroupSpec;

treemap({
  items: readonly Maybe<TreemapItemSpec>[],
  sort?,        // "descending" (default) | "none"
  valueFmt?, percentFmt?, // formats item value and unit share value / grandTotal (default "{:.0%}")
  tileLabels?,  // "nameAndPercent" (default) | "nameAndValue" | "nameValueAndPercent" | "name" | "none"
  legendLoc?,   // "top" | "bottom" | "right" | "none" (default "none")
  legendNcol?,
}): TreemapSpec;

groupedTreemap({
  groups: readonly Maybe<TreemapGroupSpec>[],
  sort?,        // "descending" (default) | "none"
  valueFmt?, percentFmt?, // all percentages format share of grandTotal (never parent group)
  tileLabels?,  // default "nameAndPercent"
  groupLabels?, // default "name" ("nameAndPercent" | "nameAndValue" | "nameValueAndPercent" | "name" | "none")
  legendLoc?,   // "top" | "bottom" | "right" | "none" (default "none"); emits group swatches
  legendNcol?,
}): GroupedTreemapSpec;
```

- Non-Cartesian proportional-area tiling: Emits zero axes, gridlines, or `marks` (`marks` rejected; `treemap` rejects `groups`/`groupLabels`, `groupedTreemap` rejects `items`).
- Value & format validation:
  - `treemap` requires non-empty `items`; `groupedTreemap` requires non-empty `groups` and non-empty `items` per group (`INVALID_CHART`). Every `item.value` must be finite `f64 > 0`, with finite cumulative sums and non-underflowing positive shares (both within-group and grand-total on `groupedTreemap`).
  - Pass 1 eagerly format-checks every item value and share (plus every group sum and group share on `groupedTreemap`) against `valueFmt` and `percentFmt` even when `tileLabels === "none"` and `groupLabels === "none"`.
- Sorting, colors & squarified packing:
  - Default palette cycling (`ThemeSpec.chart.series`) and external legend entry order always follow input declaration order (`items` on `treemap`; `groups` on `groupedTreemap`, with child tiles inheriting `item.color ?? groupColor`). `sort` affects spatial packing order only (`"descending"` sorts largest-first with stable declaration-order ties; `"none"` preserves declaration order).
  - Uses deterministic Bruls-Huizing-van Wijk squarified packing with pure geometric interior gutters (`1.5pt`/`1.0pt` tiles, `4.0pt`/`3.0pt` groups, outer edges flush with `plotBox`, `radius: 0pt`, zero tile strokes). Sub-`f32` zero-size tiles/groups omit rect emission cleanly, reporting `<drawn>/<total> drawn` in `toMarkdown("layout")` while keeping total counts exact.
- Group cards, typography, progressive `"fit"` labels & legend:
  - `groupedTreemap` frames each group with a `forecastZoneFill` card and `0.5pt` inset `gridColor` border (omitting only the border stroke when `< 2pt` wide or tall) plus a uniform header strip (`tickSize`, weight `600`, `tnum: true` when a metric is present else `false`, WCAG ink) when space preserves `minGroupBodyH` (`8pt` regular / `6pt` compact) and a candidate (`"{label} {metric}"` -> `"{label}"`) fits; otherwise omits the header silently to maximize child tile area.
  - Tile labels place top-left inset with WCAG contrasting ink and fall back progressively (`stacked full -> 1-line inline -> name-only -> silent omit`), never emitting `CHART_LABEL_COLLISION` for omitted tiny tiles (degraded `name-only` counts and top-3 omitted labels surface in `toMarkdown("layout")`). Typography: tile name uses `tickSize` weight `500` (`tnum: false`), stacked metric uses `valueSize` weight `400` (`tnum: true`), and 1-line inline `"{label} {metric}"` uses `tickSize` weight `500` (`tnum: true`). Under `nameValueAndPercent`, metrics format as `"{val} ({pct})"` and split onto 2 lines (`"{val}"` / `"({pct})"`) when wider than inner width; multi-word or CJK/RTL tile names lazily word-wrap via `parley` UAX #14 (`2–3` lines, no mid-word breaks) with tighter intra-block spacing (`0.5pt`/`0.25pt`) than the name-to-metric gap (`1.5pt`/`1.0pt`).
  - External legend defaults to `"none"` (`legendNcol` defaults to `1` on `"right"` and auto-wraps on `"top"`/`"bottom"`). Paint order: tile/group rects -> group header labels -> tile labels -> external legend.

### `sankey`

```ts
sankeyNode(id: string, label: string, options?: { color?: string; value?: number }): SankeyNodeSpec;
sankeyStage(nodes: readonly Maybe<SankeyNodeSpec>[], options?: { label?: string }): SankeyStageSpec;
sankeyLink(source: string, target: string, value: number, options?: { color?: string }): SankeyLinkSpec;

sankey({
  stages: readonly Maybe<SankeyStageSpec>[], // >= 2 stages; each stage >= 1 node
  links: readonly Maybe<SankeyLinkSpec>[],   // >= 1 strict forward link (source.stage < target.stage)
  valueFmt?, percentFmt?,                    // formats node value and share val / totalInflow (default "{:.0%}")
  nodeLabels?,                               // "nameAndValue" (default) | "nameAndPercent" | "nameValueAndPercent" | "name" | "none"
  linkColorMode?,                            // "source" (default) | "target" | "neutral"
  fillOpacity?,                              // f32 in 0..=1, default 0.38
}): SankeySpec;
```

- Non-Cartesian staged flow DAG: Emits zero axes, gridlines, legends, or `marks` (`marks` rejected).
- Topology & value validation:
  - Requires `stages.length >= 2`, non-empty `nodes` per stage, non-empty `links`, unique non-blank `node.id` across all stages, resolved `link.source`/`link.target`, strict forward stage order `source.stage < target.stage` (skip-column links supported directly), no duplicate `(source, target)` links, and no isolated nodes (`INVALID_CHART`).
  - Every `link.value` must be finite `f64 > 0`; each node's derived value is `max(sum_in, sum_out)`, with optional explicit `node.value >= max(sum_in, sum_out)` for lossy funnels (`INVALID_CHART` if `<= 0` or below `max(sum_in, sum_out)`). Per-node/stage sums and `totalInflow = sum_v max(0, val(v) - sum_in(v))` must stay finite `f64` with non-underflowing positive shares and link ratios. Pass 1 eagerly format-checks all resolved node values and shares against `valueFmt`/`percentFmt` even when `nodeLabels === "none"`.
- Layout, ports & ribbons:
  - Packs stage `0` centered in declared top-to-bottom order and aligns stages `c > 0` in one pass via incoming-link outgoing-port barycenters + order-preserving 1D PAV (anchoring `in_degree == 0` mid-stage nodes without pulling anchored siblings).
  - Sorts outgoing ports by target normalized rank and incoming ports by source port Y; paints closed horizontal-tangent cubic Bézier ribbons in descending value order (`link.color ?? modeColor` scaled by `fillOpacity`, where `linkColorMode: "neutral"` uses `mutedBarColor`; `a == 0` omits ribbons and backdrops) behind node bars (`radius: 0pt`, omitting `node.color` cycles `ThemeSpec.chart.series` in stage-major order).
- Labels, stage headers & outer margins:
  - Stage `0` labels anchor `End` outside-left; stage `C - 1` anchors `Start` outside-right; interior stages `1..C-2` anchor `Start` right of their bar (adding a `markerHaloColor` backdrop with alpha scaled by `0.85` only when intersecting a visible ribbon).
  - Multi-part modes render stacked two-line labels (`name` at `tickSize` weight `500` `labelColor`; metric at `valueSize` weight `400` `tnum` `mutedLabelColor`, formatting `nameValueAndPercent` as `"{val} ({pct})"`). Per-column 1D PAV separates labels vertically inside `plotBox` and draws a `0.6pt` `axisColor` connector when a label center shifts outside its bar `[y, y + h]`.
  - Optional `stages[c].label` reserves one top header band (`axisLabelSize`, weight `600`, `mutedLabelColor`) above `plotBox`. Horizontal header anchoring: stage `0` anchors `End` on bar right when `nodeLabels !== "none"` (`Start` on bar left when `"none"`); last stage (`C - 1`) anchors `Start` on bar left when `nodeLabels !== "none"` (`End` on bar right when `"none"`); interior stages always anchor `Start` on bar left. Left/right outer margins reserve `pad_outer + max(outerLabelW + labelGap, max(0, outerHeaderW - nodeWidth))` when `nodeLabels !== "none"`, or `pad_outer` when `"none"`. Paint order: ribbons -> node bars -> stage headers -> displaced connectors -> interior label backdrops -> node labels.

### Categorical Overlay Marks (`marks`)

Shared `MarkLabelPlacement = "inline" | "legend"` applies to `referenceLine`, `categoryLine`, `band`, and `pointMarker` (default `"inline"` when `label` is set; setting `labelPlacement` without `label` fails Pass 1 with `INVALID_CHART`). 0-based `u32` slot indices index `categories`, `steps`, or `ranges`:

- `referenceLine(value, { label?, labelPlacement?, color?, lineStyle? }?)`:
  - Draws a value-axis line (horizontal on vertical charts, vertical on horizontal charts; defaults `referenceLineColor`, `"dashed"`).
  - On horizontal bar presets, outside bar labels crossing an in-range vertical reference line relocate inside their host bar end (WCAG contrast, skipping stacked segments holding a `"fit"` label) when clean; remaining intersections gap-break the line around labels. `labelPlacement: "legend"` adds a line swatch.
- `categoryLine(categoryIndex, { position?, label?, labelPlacement?, color?, lineStyle? }?)`: Orientation-aware category divider (vertical on vertical charts, horizontal on horizontal charts; defaults `position = "center"` from `"start" | "center" | "end"`, `referenceLineColor`, `"dashed"`). `"start"`/`"end"` align to slot gutters including outer edges; contributes nothing to value auto-domains and is never value-clipped.
- `valueBand(start, end, options?)` / `categoryBand(startIndex, endIndex, options?)`:
  - Produces canonical `{ type: "band", span, label?, labelPlacement?, color?, opacity?, edgeStyle? }` (`value` requires finite `start < end`; `category` requires `startIndex <= endIndex < slotLen` across seamless unpadded slots).
  - Defaults `color = actualColor`, `opacity = 0.12` (`f32` `0..=1`, scaling resolved alpha; pass `1` to keep `#RRGGBBAA` verbatim), with optional `edgeStyle` (`"solid" | "dashed" | "dotted"`) gap-broken boundary lines.
  - Paints behind series; inline labels sit inside corners when fitting, else outside thin strips; `labelPlacement: "legend"` emits a bordered band swatch.
- `pointMarker({ categoryIndex, value, shape?, label?, labelPlacement?, color? })`: Standalone haloed marker (`3.5pt`/`2.75pt`, defaults `shape = "diamond"`, `color = referenceLineColor`) painted after series and lines; `labelPlacement: "legend"` adds a marker swatch.
- `growthArrow({ startIndex, endIndex, startSeriesIndex?, endSeriesIndex?, startValue, endValue, label, color? })`: Stepped delta/CAGR bracket between explicit endpoints (bidirectional; arrowhead at `end`; non-blank `label` required, no legend entry, always solid).
  - Optional 0-based `startSeriesIndex`/`endSeriesIndex` target clustered bar centers on `groupedBars` and `groupedHorizontalBars` only (`INVALID_CHART` elsewhere or when `>= series.length`). `startIndex == endIndex` requires both series indices to be set and distinct.
  - Omitted `color` resolves semantically (`endValue > startValue` -> `positiveColor`, `<` -> `negativeColor`, `==` -> `referenceLineColor`); SemiBold `'tnum'` pill text contrast-gates over `calloutFill`.
  - Reserves minimal outer margin padding across lanes and paints unclipped mitered brackets (gap-broken around labels and point markers, never bars) with filled arrowhead and bordered pill.
- `callout({ categoryIndex, value, text, color? })`: Unclipped leader, anchor dot, and `calloutFill` card (`color` defaults to `series[0]`). Searches obstacle-avoiding placements with viewport clamping; across all 8 bar presets, bar-endpoint callouts relocate blocking bar-crown labels inside the bar or lift a dotless stem past the label to keep leaders clean.
- `lineOverlay({ values, axis, label?, color?, lineStyle?, marker?, showValues? })`: Vertical presets only (rejected on horizontal presets and `footballField` with `INVALID_CHART`). `values` is sparse `(number | null)[]` matching slot length with `>= 1` non-`null` point. `axis` is required:
  - `{ type: "primary" }`: Multiple allowed; shares left Y-axis, feeds primary auto-domain, inherits preset `valueFmt`.
  - `{ type: "secondary", axisLabel?, valueFmt?, yLim?, domainMode? }`: At most 1 per chart (`INVALID_CHART` on a second); excluded from primary domain; `domainMode` defaults to `"autoFit"`; draws a spineless right Y-axis with contrast-tinted ticks and top-right `axisLabel`; requires `endLabels: "none"` on `multiScenarioLines` and `stackedArea`. Other marks stay on the primary axis.
  - Styling & labels: Defaults `color = referenceLineColor`, `lineStyle = "solid"`, `marker = "auto"`, `showValues = false`. Optional `label` always adds a legend entry (no `labelPlacement`). When `showValues: true`, points format with the overlay's own axis `valueFmt` (`secondary` never inherits primary `valueFmt`).
  - Label collision handling: Primary labels crossed by overlay polylines get a `calloutFill` backdrop; vertical bar labels overlapping overlay markers automatically relocate inside the bar crown or outward past the marker when clean (unresolvable overlaps emit `CHART_LABEL_COLLISION`).
- Paint z-order (independent of `marks` order): `band` fills & gap-broken edges -> series -> `lineOverlay` polylines & markers -> gap-broken `referenceLine`/`categoryLine`s -> `pointMarker` shapes -> primary-label backdrops & primary labels -> `lineOverlay` `showValues` labels -> inline `referenceLine`/`categoryLine`/`band`/`pointMarker` labels -> gap-broken `growthArrow` brackets/arrowheads/pills -> `callout` leaders/dots/cards.
- Mark legends, auto-domain & clipping:
  - Legend-contributing marks append in `marks` declaration order (persisting even when clipped); presets without default legends (`varianceBridge`, and `multiScenarioLines`/`stackedArea` with `endLabels != "none"`) auto-show a marks-only `"top"` legend when any mark contributes one (`legendLoc: "none"` hides all).
  - Value-bearing marks (`referenceLine`, `value` `band`, `pointMarker`, `growthArrow`, `callout`, `primary` `lineOverlay`) feed omitted primary auto-domains. Under explicit `yLim`/`xLim`, out-of-range marks and `growthArrow`s with either endpoint outside omit completely; partial `value` `band`s clamp and drop clamped edges; `lineOverlay` clips independently per axis.

### Dual-Numeric XY Overlay Marks (`XyChartMarkSpec`, `scatter` & `bubble` Only)

Separate tagged union rejecting categorical marks (`categoryLine`, `categoryBand`, `growthArrow`, `lineOverlay`):

- `xReferenceLine(value, options?)` / `yReferenceLine(value, options?)`: `{ type: "referenceLine", axis: "x" | "y", value, ... }`.
- `xBand(start, end, options?)` / `yBand(start, end, options?)`: `{ type: "band", span: { type: "x" | "y", start, end }, ... }` (`start < end`, same `opacity`/`edgeStyle`/legend rules as `valueBand`).
- `xyPointMarker({ x, y, shape?, label?, labelPlacement?, color? })`: Numeric `(x, y)` haloed marker (default `"diamond"`, `referenceLineColor`).
- `xyCallout({ x, y, text, color? })`: Unclipped obstacle-avoiding callout at `(x, y)` (default `series[0]`).
- Auto-domain & clipping: X marks feed omitted X auto-domain and Y marks feed omitted Y auto-domain without extra headroom; clipping evaluates X and Y independently (`pointMarker`/`callout` omit if outside either axis).
- Paint order: `band`s -> series -> `referenceLine`s -> `pointMarker`s -> direct `point.label`s -> mark inline labels -> `callout`s -> series & bubble size legends.

### Compact Mode & `clipped` Audit Triggers

- Compact mode activates using `typography.compact` when `viewport.width < compactThresholds.narrowWidth` or `viewport.height < compactThresholds.shortHeight`. Maximum axis ticks drop `6 -> 5` when height `< shortHeight` (vertical charts & XY Y-axis) or width `< narrowWidth` (horizontal charts & XY X-axis).
- `clipped` in `toMarkdown("layout")` fires only when an explicit `yLim` or `xLim` clips drawn data or marks (`v < min || v > max`; exact boundary equality stays unclipped):
  - Zero-anchored presets (`timelineBars`, `stackedTimelineBars`, `groupedBars`, `varianceBridge`, `stackedArea`, `horizontalBars`, `groupedHorizontalBars`, `stackedHorizontalBars`): check values/segments/totals, `0.0` baseline (truncated non-zero baselines report `clipped`), and primary/secondary mark values.
  - Non-zero-anchored presets (`footballField`, `multiScenarioLines`, `scatter`, `bubble`): check data points/range bounds and marks (excluding `0.0`); `scatter`, `bubble`, and `secondary` `lineOverlay` evaluate each axis independently against its explicit limit.
  - `categoryLine`, `category` bands, and non-Cartesian presets (`pie`/`donut`/`treemap`/`groupedTreemap`/`sankey`) never report `clipped`.

## 3. `ValueFormatSpec` Grammar & Standalone Formatters

```text
<prefix>{:[+(]?[,]?[.<prec>]?[fd%]?}<suffix>
```

- Syntax: Control chars fail with `CONTROL_CHARACTER`. Requires one `{:...}` block with no stray `{` or `}` (no brace escaping, width/zero-padding, `-`/space sign flags, or `e`/`g` notation).
- Sign flag: Omitted shows `-` only; `+` shows `+` on post-rounding positive values; `(` wraps negatives in accounting parentheses around `(currencyPrefix + digits + percent + suffix)` (e.g. `"${:(,.1f}"` -> `"($12.3)"`, `"Rev: US${:(,.0f}M"` -> `"Rev: (US$45M)"`). Post-rounding zero omits `-`, `+`, and `(...)`.
- Grouping & precision:
  - `,` inserts ASCII thousands separators; `.<prec>` allows `0..=100` with half-to-even rounding (disallowed on `d`).
  - Omitting `.<prec>` on default, `f`, or `%` emits shortest round-trip decimals (not 6 decimals: `"{:f}"` on `12.5` -> `"12.5"`). On `{:%}` without `.<prec>`, shifts the shortest decimal right by 2 places to avoid binary `value * 100` noise (`0.29` -> `"29%"`, `0.125` -> `"12.5%"`), still failing on overflow.
- Kind: Omitted (default) | `f` (fixed) | `d` (integer, rounds fractional inputs) | `%` (multiplies by `100` and appends `%`; overflow fails Pass 1 with `INVALID_CHART`).
- Sign-before-currency splitting: Activates when `<prefix>` ends with a Unicode `Sc` currency symbol (`$`, `€`, `£`, `¥`, etc.), optionally preceded by `[A-Z]{1,3}` after start-of-string or a non-alphanumeric char (`"${:,.1f}"` -> `"-$12.3"`, `"Rev: US${:,.0f}M"` -> `"Rev: -US$45M"`, while `"$ "` does not split).
- Standalone SDK helpers (`"f10-engine"`, WASM-backed, no disposal needed):
  - `formatNumber(value: number, format?: string): string` (omitted `format` uses grouped shortest decimals).
  - `formatSignedDelta(value: number, format?: string): string` (forces `+` on post-rounding positive values).
  - Requires initialized WASM (lazy auto-init in Node); throws `CONTROL_CHARACTER` on control chars and `INVALID_VALUE` (no `astPath`) on invalid syntax, non-finite values, precision `> 100` or on `d`, `%` overflow, or wrong argument types.
- Pass 1 eager validation: Validates all chart format specs (`valueFmt`, `xValueFmt`, `yValueFmt`, `sizeFmt`, `percentFmt`, and `lineOverlay` secondary `valueFmt`) against every series/net-total/step/range/slice/treemap-item/treemap-group/sankey-node/overlay value (checking individual stacked segment values when `segmentLabels: "fit"`, `stackedArea` series values and column totals, `bubble` size-legend samples even when `sizeLegendLoc === "none"`, `treemap`/`groupedTreemap` item values, group sums, and shares even when labels are `"none"`, `sankey` resolved node values and shares even when `nodeLabels === "none"`, and candidate compact/regular axis ticks, even when labels are disabled), throwing `INVALID_CHART` on syntax, precision, or `%` overflow.

## 4. `exhibit` Composition Helper

```ts
exhibit({
  title?: Maybe<NodeSpec>,
  subtitle?: Maybe<NodeSpec>,
  body: NodeSpec,
  source?: Maybe<NodeSpec>,
  gap?: number,
  headerGap?: number,      // groups title & subtitle in an inner stack when both exist
  bodySize?: SlotSizeSpec, // default: { type: "flex", weight: 1 }
  id?: string,
  label?: string,
  ...BoxWrapperOptions,    // optional framing; wrapper align defaults to "stretch", explicit clip
}): StackSpec | BoxSpec;
```

- Lowering: Produces a plain `StackSpec` or `BoxSpec` (no canonical `{ type: "exhibit" }` node).
- `bodySize`: Defaults to `{ type: "flex", weight: 1 }` to bound `chart` bodies inside height-bounded slots (expects a `SlotSizeSpec` object, not `flex(1, node)`). Pass `{ type: "auto" }` for intrinsic-height bodies (`table`) inside a vertically unbounded `stack` to avoid `UNBOUNDED_SIZE`.
- Framing:
  - Setting any `BoxWrapperOptions` key wraps the `align: "stretch"` inner `stack` in a `box` (placing `id` and `label` on the wrapper and defaulting wrapper `align` to `"stretch"`).
  - Wrapper `valign` is omitted by default (`flex` bodies inside height-bounded framed `exhibit`s still receive remaining height); setting `valign` aligns or stretches the inner `stack` whenever wrapper height is resolved, not an `{ type: "auto" }` body's height.
