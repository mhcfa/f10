# Tables and Charts Reference

Presentation `table` contracts, `timelineBars`, `stackedTimelineBars`, `groupedBars`, `varianceBridge`, `multiScenarioLines`, `horizontalBars`, `groupedHorizontalBars`, and `footballField` chart presets, orientation-aware overlay marks (`referenceLine`, `band`, `pointMarker`, `callout`), mark legend placement, `ValueFormatSpec` syntax, and `exhibit` composition.

## 1. Tables (`table`)

### Builders & Types

```ts
table({
  tableStyle: string,                       // references ThemeSpec.tableStyles
  columns: readonly Maybe<TableColumnInput>[],
  headers?: readonly Maybe<TableHeaderRowInput>[],
  rows?: readonly Maybe<TableRowInput>[],
  label?: string,
}): TableSpec

tableColumn(width: TableColumnWidthSpec, { align?, fill? }?): TableColumnSpec
tableHeaderRow(cells: readonly Maybe<TableCellInput>[], { fill? }?): TableHeaderRowSpec
tableRow(cells: readonly Maybe<TableCellInput>[], { kind?, fill? }?): TableRowSpec
tableCell(runs: InlinesInput, { colSpan?, align?, valign?, indent?, fill?, color?, textStyle? }?): TableCellSpec
```

- Shorthand inputs: `TableColumnInput` requires an object `{ width, align?, fill? }` (no bare track shorthand). `TableHeaderRowInput` and `TableRowInput` accept a bare cell array or object; `TableCellInput` accepts `string | InlineSpec | readonly Maybe<InlineInput>[] | TableCellObjectInput`.
- Fill asymmetry & canonical JSON: In TS builders, `column.fill`, `headerRow.fill`, and `row.fill` accept `FillInput` (`string | FillSpec`) only (`null`, `noFill()`, and `{ type: "none" }` throw `INVALID_VALUE`), while `cell.fill` accepts `CellFillInput` (`null | string | CellFillSpec`, normalizing `null` -> `{ type: "none" }`). Raw canonical JSON requires explicit discriminators (`type: "table"`, border `type`, etc.) and rejects bare shorthands and bare color strings; `"fill": null` on any of those four fields is **not** parse-rejected — it silently deserializes as omitted (`inherit`, not a `{ type: "none" }` clear; see below).
- `TableColumnWidthSpec`: `autoTrack()` | `pt(value)` (`>= 0`) | `fr(weight)` (`> 0`). `align` and `valign` use `TextAlign` (`"start" | "center" | "end"`, rejecting `"stretch"`).
- `TableRowKind`: `"data"` (default) | `"section"` | `"subtotal"` | `"total"`.
- `TableBorderSpec` constructors (`weight > 0`; `double` `gap >= 0`, total thickness `2 * weight + gap`):
  - `solidBorder(weight, color)`
  - `dashedBorder(weight, color)`
  - `dottedBorder(weight, color)`
  - `doubleBorder(weight, gap, color)`
- Pass 1 invariants: `columns.length >= 1`, `headers.length + rows.length >= 1`, `colSpan` is `u32 >= 1` (`0` -> `INVALID_VALUE`; negative/fractional -> `INVALID_JSON`), `sum(colSpan) == columns.length` on every header and body row (`INVALID_TABLE`), non-negative `indent`/`cellPadding`/`headerPadding`. Empty/whitespace `tableStyle` fails with `INVALID_IDENTIFIER` (not `UNKNOWN_TABLE_STYLE`). Cells do not support `rowSpan` or nested block containers (`grid` supports both).

### Style Resolution Lattices

Styling comes from `ThemeSpec.tableStyles[tableStyle]` (`UNKNOWN_TABLE_STYLE` if absent):

- **Fill precedence:**
  - Header rows (`column.fill` does not apply): `cell.fill` (`{ type: "none" }` / `noFill()`, or TS builder `null`, clears to transparent) > `headerRow.fill` > `headerFill` > `baseFill`.
  - Body rows: `cell.fill` (`{ type: "none" }` / `noFill()` / TS `null` clears) > `row.fill` (for `colSpan == 1`, `row.fill` XOR `column.fill`; for `colSpan > 1`, `column.fill` is skipped while `row.fill` still applies) > row-kind fill (`sectionFill` / `subtotalFill` / `totalFill`; omitted falls directly to `baseFill`, never `stripeFill`) > `stripeFill` > `baseFill`.
  - Setting both explicit `row.fill` and explicit `column.fill` on an un-overridden `colSpan == 1` body cell fails Pass 1 with `TABLE_FILL_CONFLICT`. Passing `cell.fill: noFill()` / `{ type: "none" }` (or `null` in TS builders) counts as an override and resolves the conflict. **Raw JSON caveat:** `"fill": null` in canonical JSON deserializes as omitted (`inherit`, still triggering `TABLE_FILL_CONFLICT`), not `{ "type": "none" }`.
  - Striping: Only `"data"` rows stripe and advance 0-based parity (`0` = `baseFill`, `1` = `stripeFill`), even when given explicit `row`/`column`/`cell` fills. `"section"` resets parity to `0`. `"subtotal"` and `"total"` neither stripe nor change parity.
  - Cell `linearGradient` fills always use cell-local `[0, 1] x [0, 1]` coordinates, even when inherited.
- **Alignment & `colSpan > 1`:**
  - `colSpan == 1` (both header and body rows): `cell.align > column.align > "start"`.
  - `colSpan > 1`: Skips the column tier (`column.align` and `column.fill` ignored; alignment defaults to `"start"` unless `cell.align` is set).
- **Typography & `valign`:** `cell` > row-kind (`header` / `section` / `subtotal` / `total`) > base `tableStyle` (`valign` defaults to `"start"`; `cell.color` overrides resolved `textStyle.color`). Each `textStyle` keeps its own explicit `tnum` flag.
- **Padding:** Header rows use `headerPadding ?? cellPadding`; body rows use `cellPadding`. `cell.indent` adds to the cell's left inset.

### Border Collapse & Paint Order

- Across `R + 1` horizontal boundaries (`0..=R`), adjacent borders collapse to at most one rule by precedence:
  `outerRule` (`topRule` / `bottomRule`) > `total` > `subtotal` > `section` > `headerBottom` > `rowRule`.
- Same-tier interior tie-break prefers `above.*Bottom > below.*Top`.
- `Header | Header` uses `headerRowRule` only. `Header | Body` uses the below row's kind top rule (`totalTop` / `subtotalTop` / `sectionTop`) `?? headerBottom` (never `rowRule`). With `R = headers.length + rows.length` indexing concatenated `allRows = headers ++ rows`, outer top boundary `b == 0` falls back from `topRule` to `allRows[0]`'s kind top rule (`sectionTop`/`subtotalTop`/`totalTop` on body-only tables); outer bottom boundary `b == R` falls back from `bottomRule` to `allRows[R - 1]`'s kind bottom rule (`headerBottom` on header-only tables, or `sectionBottom`/`subtotalBottom`/`totalBottom`).
- Interior vertical `colRule` reserves `(N - 1) * thickness` between columns (`2 * weight + gap` for `double`, `weight` otherwise) and emits vertically contiguous segments across rows where boundary `j | j+1` is not crossed by a `colSpan > 1` cell.
- Paint order: cell fills -> vertical `colRule` segments -> collapsed horizontal rules -> cell text/links.

### Column Width Solver (`Pt -> Auto -> Fr`)

1. Computes `col_min`/`col_max` per column from `colSpan == 1` cells (`padding.left + indent + padding.right + text_min/max`; `colRule` thickness is accounted between columns, not inside per-column `col_min`/`col_max`). `colSpan > 1` deficits distribute **before** track resolution in deterministic `(colSpan, rowIdx, colStart)` order proportionally across spanned `auto` columns only (`pt` and `fr` columns never receive `colSpan` deficits, though spanned `fr` columns still subtract their `col_min`/`col_max` even under `Unbounded` horizontal width; if spanned `auto` sums to `0`, splits equally).
2. Unbounded horizontal width with any `fr` column emits `UNBOUNDED_SIZE` and recovers `fr -> 0pt` (suppressing horizontal cell `OVERFLOW` only for cells spanning at least one `fr` column, while keeping horizontal checks on non-`fr` cells and vertical `OVERFLOW` checks on the table).
3. Reserves `sum(pt.value) + fr_min_pool + (N - 1) * colRule.thickness`, where `fr_min_pool = (sum_j w_j) * max_j(col_min_j / w_j)`, so `auto` columns do not starve proportional `fr` tracks.
4. Tables with `fr` columns expand to `outer_w = avail` under both `Tight` and `Loose`. No-`fr` tables resolve `tracks_total = sum(pt.value) + sum(resolved_auto) + (N - 1) * colRule.thickness` (`outer_w = avail` under `Tight`, `min(tracks_total, avail)` under `Loose`). When `auto` budget `< sum(auto.col_max)`, `auto` columns expand above `col_min` proportionally to `col_max - col_min` (never below `col_min`). Remaining width splits proportionally by `fr` weight (shrinking `fr` down to `0pt` if remaining `< fr_min_pool`).
5. Emits at most one horizontal `OVERFLOW` (reporting `max` of table excess `min_table_w - avail` and worst cell/span excess, where `min_table_w = sum(pt.value) + sum(auto.col_min) + sum(fr.col_min) + (N - 1) * colRule.thickness`), vertical `OVERFLOW` if total height exceeds `max_h`, and row-major deduplicated `MISSING_GLYPH`. Empty cells (`runs: []` or `""`) contribute `0pt` text height.

## 2. Charts (`chart`, `timelineBars`, `stackedTimelineBars`, `groupedBars`, `varianceBridge`, `multiScenarioLines`, `horizontalBars`, `groupedHorizontalBars`, `footballField`)

Charts declare data and marks without outer title/subtitle/source chrome or container size. Layout resolves exact `(width, height)` first; charts render directly at `1pt = 1pt`. The active scoped theme must define `ThemeSpec.chart` whenever a `chart` renders under it (`MISSING_CHART_THEME`).

Numeric chart values (`timelineBars.values[*]`, `stackedTimelineBars.series[*].values[*]`, `groupedBars.series[*].values[*]`, `varianceBridge.steps[*].value`, non-`null` `multiScenarioLines.series[*].values[*]`, `horizontalBars.values[*]`, `groupedHorizontalBars.series[*].values[*]`, `footballField.ranges[*].{low,high,midpoint}`, `yLim.{min,max}`, `xLim.{min,max}`, `marks[*].value` [`referenceLine`, `pointMarker`, `callout`], `marks[*].span.{start,end}` [`band` with `span.type === "value"`]) use full finite IEEE-754 `f64` (`-0 -> 0`; `band.opacity` is finite `f32` in `0..=1`, and mark indices `categoryIndex`/`span.startIndex`/`span.endIndex` are `u32`). Every provided chart string (`categories[*]`, `steps[*].label`, `ranges[*].label`, `actualLabel`, `forecastLabel`, `totalLabel`, `positiveLabel`, `negativeLabel`, `barLabel`, `highlightLabel`, `rangeLabel`, `midpointLabel`, `axisLabel`, `series[*].name`, `referenceLine.label`, `band.label`, `pointMarker.label`, `callout.text`) must be non-empty, not whitespace-only (`INVALID_VALUE`), and free of control characters including `\n` (`CONTROL_CHARACTER`), even when unused (for example `forecastLabel` without `forecastStart`, `highlightLabel` without `highlightIndex`, `midpointLabel` without any `ranges[*].midpoint`, or `totalLabel`/`positiveLabel`/`negativeLabel` when `legendLoc` is omitted or `"none"`). Setting `labelPlacement` without `label` on `referenceLine`, `band`, or `pointMarker` fails Pass 1 with `INVALID_CHART` at `...marks[i].labelPlacement`.

### `chart(spec: ChartSpec, options?: ChartOptions): ChartNodeSpec | BoxSpec`

- Leaf options: `{ label? }`. Canonical `spec` requires `{ min, max }` for `yLim` / `xLim` (the `[min, max]` tuple shorthand is accepted only by `timelineBars()`, `stackedTimelineBars()`, `groupedBars()`, `varianceBridge()`, `multiScenarioLines()`, `horizontalBars()`, `groupedHorizontalBars()`, and `footballField()`, not raw `chart({...})` or canonical JSON).
- Passing any `BoxWrapperOptions` returns a wrapping `BoxSpec` (with `label` on the wrapper). Unlike `image()`, `clip` is explicit (not auto-enabled on `radius > 0`).
- Requires bounded width and height: inside a height-bounded `stack`, height can be bounded via `flex(weight, chart(...))`, `{ height }`, or `{ aspect }` with a bounded width; inside a vertically unbounded `stack`, height requires explicit `{ height }` or `{ aspect }` with a bounded width (`flex` inside an unbounded `stack` emits `UNBOUNDED_SIZE`).

### `timelineBars(options: TimelineBarsOptions): TimelineBarsSpec`

| Option                          | Type                              | Default / validation                                                                                                                                                                                                                                                                                                                                                                        |
| :------------------------------ | :-------------------------------- | :------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| `categories`                    | `readonly string[]`               | Required; non-empty, each non-blank, no control chars                                                                                                                                                                                                                                                                                                                                       |
| `values`                        | `readonly number[]`               | Required; finite `f64`, same length as `categories`                                                                                                                                                                                                                                                                                                                                         |
| `forecastStart`                 | `number`                          | Optional 0-based `u32` `< categories.length`; colors bars `idx >= forecastStart` with `forecastColor`, draws forecast zone, and adds box legend (`forecastStart > 0`: Actual + Forecast; `forecastStart === 0`: Forecast only unless `actualLabel` is set)                                                                                                                                  |
| `actualColor` / `forecastColor` | `string`                          | Optional color ref (defaults to `ThemeSpec.chart.actualColor` / `forecastColor`)                                                                                                                                                                                                                                                                                                            |
| `actualLabel` / `forecastLabel` | `string`                          | Defaults `"Actual"` / `"Forecast"`. Explicit `actualLabel` without `forecastStart` emits a single box legend entry                                                                                                                                                                                                                                                                          |
| `axisLabel`                     | `string`                          | Optional value-axis label                                                                                                                                                                                                                                                                                                                                                                   |
| `valueFmt`                      | `string`                          | Optional `ValueFormatSpec` (when omitted: step-aware auto decimals on axis ticks; minimal grouped decimals on bar value labels, e.g. `"4"` not `"4.0"`)                                                                                                                                                                                                                                     |
| `yLim`                          | `[min, max] \| { min, max }`      | Optional explicit bounds (`min < max`); bars clamp symmetrically inside `plotBox` (`ClipRect`), zero (`0.0`) / wholly out-of-range / sub-`f32` zero-size bars omit rect emission, out-of-range value labels clamp unclipped                                                                                                                                                                 |
| `showValues`                    | `boolean`                         | Default `true`; adds `0.12 * (hi - lo)` (total zero-anchored bar span before marks; skipped when `span == 0`) headroom above positive `hi` and below negative `lo` when `yLim` is omitted, or pre-measures all value labels in category order under explicit `yLim` (reserving `top_pad` for above-placed labels and forwarding pre-measured `MISSING_GLYPH`s even under `CHART_TOO_SMALL`) |
| `legendLoc`                     | `ChartLegendLoc`                  | Default `"top"` when legend entries exist                                                                                                                                                                                                                                                                                                                                                   |
| `legendNcol`                    | `number`                          | Optional `u32 >= 1` (clamped to entry count; omitted: max fitting columns for `"top"`/`"bottom"`, `1` for corner cards)                                                                                                                                                                                                                                                                     |
| `marks`                         | `readonly Maybe<ChartMarkSpec>[]` | Optional overlay marks (`referenceLine`, `band`, `pointMarker`, `callout`)                                                                                                                                                                                                                                                                                                                  |

Always vertical, `zeroAnchored` domain, `band_padding = 0.34`, square corners (`radius = 0pt`), tabular digits (`tnum`) on value-axis ticks and bar values (category ticks use `tnum: false`).

### `stackedTimelineBars(options: StackedTimelineBarsOptions): StackedTimelineBarsSpec`

```ts
barSeries(name: string, values: readonly number[], options?: { color?: string }): BarSeriesSpec
```

- `categories`: Required non-empty `readonly string[]` (each non-blank, no control chars). Always vertical, `zeroAnchored` domain, `band_padding = 0.34`, square corners (`radius = 0pt`).
- `series`: Non-empty `readonly Maybe<BarSeriesSpec>[]` (compacted in `stackedTimelineBars()`; raw `ChartSpec` rejects `Maybe`). Each `name` is non-blank; each `values` array is dense finite `f64` matching `categories.length` (`null`, sparse holes, `NaN`, and `±Infinity` are rejected). Running per-column positive and negative sums must remain finite `f64` (`INVALID_CHART` at `...series[s].values[i]` on cumulative overflow).
- Stacking & separators: Positive values stack upward from `0.0` and negative values stack downward from `0.0` in declaration order. Zero entries (`0.0`), `f64`-absorbed zero-delta steps, and sub-`f32`-precision zero-height segments omit rect/separator/obstacle emission. Drawn touching segments share a `0.5pt` solid horizontal separator line in `ThemeSpec.chart.markerHaloColor` strictly inside `(min, max)` (including at `0.0` when both positive and negative segments are drawn in that column), painted after all column rects.
- `series[i].color`: Optional color ref; defaults to cycling `ThemeSpec.chart.series[i % len]`.
- `showTotals`: Default `true`. Renders SemiBold (`600`) `'tnum'` net column totals (`pos_sum + neg_sum`, minimal grouped decimals when `valueFmt` is omitted; `3.5pt` regular / `2.5pt` compact gap) placed below `neg_sum` (`Hanging`) iff `pos_sum == 0 && neg_sum < 0`, otherwise above `pos_sum` (`Alphabetic`). Adds `0.12 * (hi - lo)` headroom over `[pos_sums..., neg_sums...]` when `yLim` is omitted (skipped when `span == 0`), or pre-measures all total labels in column order under explicit `yLim` (reserving `top_pad` for above-placed totals and forwarding all pre-measured `MISSING_GLYPH`s even under `CHART_TOO_SMALL`).
- `forecastStart`: Optional 0-based `u32` `< categories.length`. Shades the background forecast zone (`forecastZoneFill`) only — segment fills preserve series palette colors and legend stays strictly the series list (no auto Actual/Forecast entries).
- `legendLoc`: Box swatch entries in series declaration order; defaults to `"top"`.
- Also accepts `axisLabel`, `valueFmt`, `yLim` (`[min, max] | { min, max }`), `legendNcol`, and `marks` (`readonly Maybe<ChartMarkSpec>[]`; omitted when empty).

### `groupedBars(options: GroupedBarsOptions): GroupedBarsSpec`

Reuses `barSeries(name, values, { color? })` (`BarSeriesSpec`).

- `categories`: Required non-empty `readonly string[]` (each non-blank, no control chars). Always vertical, `zeroAnchored` domain, `band_padding = 0.26`, sub-slot `inner_fill_ratio = 0.88` (uniform un-clamped `bar_w = (band_w / series.length) * 0.88` across all `series.length >= 1`), square corners (`radius = 0pt`).
- `series`: Non-empty `readonly Maybe<BarSeriesSpec>[]` (compacted in `groupedBars()`; raw `ChartSpec` rejects `Maybe`). Each `name` is non-blank; each `values` array is dense finite `f64` matching `categories.length` (`null`, sparse holes, `NaN`, and `±Infinity` are rejected). Bars sit side-by-side in category-major, series-inner order (no cumulative cross-series sum).
- `series[i].color`: Optional color ref; defaults to cycling `ThemeSpec.chart.series[i % len]`.
- Zero & clipped bars: Zero values (`0.0`), wholly out-of-range bars (`bar_hi <= min || bar_lo >= max`), and sub-`f32` zero-size bars omit rect and obstacle emission (no minimum width/height clamp).
- `showValues`: Default `true`. Renders Medium (`500`) `'tnum'` labels at exact theme `valueSize` (`3.5pt` regular / `2.5pt` compact gap; minimal grouped decimals when `valueFmt` is omitted) for every `(category, series)` entry (including `0.0` and clipped/omitted bars), placed below (`Hanging`) when `val < baseline || (val == baseline && val < 0)` else above (`Alphabetic`), where `baseline = clamp(0.0, min, max)`. Adds `0.12 * (hi - lo)` headroom when `yLim` is omitted (skipped when `span == 0`), or pre-measures all value labels in category-major, series-inner order under explicit `yLim` (reserving `top_pad` for above-placed labels and forwarding pre-measured `MISSING_GLYPH`s even under `CHART_TOO_SMALL`).
- `legendLoc`: Box swatch entries in series declaration order; defaults to `"top"` (including single-series `series.length === 1`).
- Also accepts `axisLabel`, `valueFmt`, `yLim` (`[min, max] | { min, max }`), `legendNcol`, and `marks` (`readonly Maybe<ChartMarkSpec>[]`; omitted when empty). Does **not** accept `forecastStart`.

### `varianceBridge(options: VarianceBridgeOptions): VarianceBridgeSpec`

```ts
bridgeTotal(label: string, value: number): VarianceBridgeStepSpec
bridgeDelta(label: string, value: number): VarianceBridgeStepSpec
```

- Always vertical, `zeroAnchored` domain, `band_padding = 0.34`, square corners (`radius = 0pt`). Uses typed `steps` rather than top-level `categories` (`categoryIndex` and `band.span.{startIndex,endIndex}` index `0..steps.length` and report `` `steps` length `` when out of range).
- `steps`: Non-empty `readonly Maybe<VarianceBridgeStepSpec>[]` (compacted in `varianceBridge()`; raw `ChartSpec` rejects `Maybe` and sparse holes). Each step has non-blank control-char-free `label`, `kind: "total" | "delta"` (`BridgeStepKind`), and finite `f64` `value` (`-0 -> 0`; `null`, `undefined`, `NaN`, and `±Infinity` rejected).
- Running cursor & overflow: Starts at implicit `0.0`. Every `"total"` step requires an explicit `value`, draws `[0, value]`, and resets the running cursor to `value` (supports baselines, delta-first bridges, mid-bridge subtotals, negative/zero totals, and rounded closing totals without equality reconciliation). Every `"delta"` step spans `[cursor, cursor + value]` and updates `cursor`; non-finite `cursor + value` fails Pass 1 with `INVALID_CHART` at `...steps[i].value`. Zero (`0.0`), `f64`-absorbed (`lo == hi`), wholly out-of-range, and sub-`f32` zero-size bars omit rect and obstacle emission.
- Colors: Defaults `total -> ThemeSpec.chart.actualColor`, `delta > 0 -> positiveColor`, `delta < 0 -> negativeColor`. Optional spec overrides: `totalColor`, `positiveColor`, `negativeColor` (no per-step color override).
- Step connectors: Emits `0.5pt` `dotted` horizontal lines in `ThemeSpec.chart.axisColor` inside `ClipRect` (after bar rects) between `bar_right[i]` and `bar_left[i + 1]` at `step_end[i]` for `0 <= i < steps.length - 1`. Skipped when `step_end[i]` is outside `[min, max]` or quantized `start.x >= end.x`. Every emitted connector registers in `SeriesObstacles.segments` for callout avoidance.
- `showValues`: Default `true`. Renders `'tnum'` labels in `ThemeSpec.chart.labelColor`: `"total"` uses `format_number` + SemiBold (`600`) anchored via `value_label_placement(value, baseline)`; `"delta"` uses `format_signed_delta` + Medium (`500`) placed `Above` `end` when `value > 0`, `Below` `end` when `value < 0`, and `value_label_placement(start, baseline)` when `value == 0` (`baseline = clamp(0.0, min, max)`). Adds `0.12 * (hi - lo)` headroom over all step `start`/`end` endpoints when `yLim` is omitted (skipped when `span == 0`), or pre-measures all labels once in step order using per-step `600`/`500` weights under explicit `yLim` (reserving `top_pad` and forwarding pre-measured `MISSING_GLYPH`s even under `CHART_TOO_SMALL`).
- `legendLoc`: Suppresses waterfall entries by default when omitted (auto-shows a **marks-only** `"top"` legend if any mark sets `labelPlacement: "legend"`, else `"none"`). When explicitly set to a visible location, emits `LegendSwatch::Box` entries in deterministic `[Total, Positive, Negative]` order filtered strictly to present bar kinds/signs (`kind == "total"`, `delta > 0`, `delta < 0`; zero deltas excluded; all-zero-delta bridges omit preset entries) followed by any legend-placed mark entries. Explicit `"none"` suppresses all legend entries. Optional `totalLabel`, `positiveLabel`, and `negativeLabel` (defaults `"Total"`, `"Positive"`, `"Negative"`) validate eagerly even when unused.
- Also accepts `axisLabel`, `valueFmt`, `yLim` (`[min, max] | { min, max }`), `legendNcol`, and `marks` (`readonly Maybe<ChartMarkSpec>[]`; omitted when empty). Does **not** accept `forecastStart`.

### `multiScenarioLines(options: MultiScenarioLinesOptions): MultiScenarioLinesSpec`

```ts
lineSeries(
  name: string,
  values: readonly (number | null)[],
  options?: { color?: string; lineStyle?: StrokeStyle; marker?: SeriesMarker },
): LineSeriesSpec
```

- `categories`: Required non-empty `readonly string[]` (each non-blank, no control chars). Uses `band_padding = 0`.
- `series`: Non-empty `readonly Maybe<LineSeriesSpec>[]`. Each `name` non-blank; each `values` matches `categories.length` with `>= 1` finite non-`null` point (`null` creates line gaps; isolated points draw markers only when `marker !== "none"`).
- `series[i].color`: Defaults to cycling `ThemeSpec.chart.series`.
- `series[i].lineStyle`: `"solid"` (default) | `"dashed"` | `"dotted"`.
- `series[i].marker` (`SeriesMarker`): `"auto"` (default, cycles `"circle" -> "triangleUp" -> "square" -> "diamond" -> "triangleDown" -> "plus"`) | `"none"` | explicit `ChartMarkerShape`. Drawn with `markerHaloColor` halo stroke (out-of-range markers omitted).
- `domainMode` (`ValueDomainMode`): `"autoFit"` (default) | `"zeroAnchored"`.
- `endLabels` (`EndLabelMode`): `"nameAndValue"` (default, `"{name} {value}"` with `tnum: true`; minimal grouped decimals when `valueFmt` omitted) | `"name"` (`tnum: false`) | `"none"`. Direct endpoint labels reserve measured `right_pad`/`top_pad` (when at least one series ends at `categories.length - 1`) and relax vertically via 1D PAV with `0.6pt` connectors when shifted by `> 1.0pt`. Early-ending series (trailing `null`s) label inline near their last point.
- `legendLoc` (`ChartLegendLoc`): `"top" | "bottom" | "upperLeft" | "upperRight" | "lowerLeft" | "lowerRight" | "none"`. When `endLabels != "none"` and `legendLoc` is omitted, suppresses series legend entries (auto-showing a **marks-only** `"top"` legend if any mark sets `labelPlacement: "legend"`, which PAV endpoint labels automatically clear; else `"none"`). When `endLabels == "none"` or `legendLoc` is explicitly set to a visible location, emits series entries followed by any legend-placed mark entries. Explicit `"none"` suppresses all legend entries.
- Also accepts `forecastStart` (shades forecast zone background only — does **not** add Actual/Forecast legend entries; no `actualColor`/`forecastColor`/`actualLabel`/`forecastLabel`/`showValues`), `axisLabel`, `valueFmt`, `yLim`, `legendNcol`, `marks`.

### `horizontalBars(options: HorizontalBarsOptions): HorizontalBarsSpec`

- Always horizontal (`categories[0]` at top), `zeroAnchored` domain, `band_padding = 0.34`, square corners (`radius = 0pt`), unstroked rects clipped inside `plotBox`. Does **not** accept `yLim` or `forecastStart`.
- `categories`: Required non-empty `readonly string[]` (each non-blank, no control chars). `values`: Required dense finite `f64` matching `categories.length` (`-0 -> 0`; zero, wholly out-of-range, and sub-`f32` zero-width bars omit rect and obstacle emission).
- `highlightIndex` & colors: Optional 0-based `u32` `< categories.length` (`INVALID_CHART` when out of range; JS `> f32::MAX` throws `INVALID_VALUE`). When `highlightIndex` is omitted, all bars use `barColor ?? ThemeSpec.chart.actualColor`. When `highlightIndex` is set, bar `highlightIndex` uses `highlightColor ?? actualColor` and other bars use `barColor ?? mutedBarColor`. Both `barColor` and `highlightColor` validate eagerly even when `highlightIndex` is omitted.
- `barLabel` / `highlightLabel` & legend: No default legend (emitted strictly when active explicit labels are set). `highlightLabel` emits a box swatch in `highlightColor ?? actualColor` **only when `highlightIndex` is set** (first in `[highlightLabel, barLabel]` order; ignored without `highlightIndex` while still eagerly validated). `barLabel` emits a box swatch whenever set (in `barColor ?? mutedBarColor` when `highlightIndex` is set, else `barColor ?? actualColor`, even when `categories.length === 1` and `highlightIndex === 0`). When legend entries are non-empty, `legendLoc` defaults to `"top"` (overridable incl. `"none"`).
- `showValues`: Default `true`. Renders uniform Medium (`500`) `'tnum'` labels (`CapCenter` baseline, `3.5pt` regular / `2.5pt` compact gap) for every entry (including `0.0` and clipped/omitted bars): `Left` (`End`) when `val < baseline || (val == baseline && val < 0)`, else `Right` (`Start`), where `baseline = clamp(0.0, min, max)`. **Zero `12%` X-domain headroom** — instead, all labels are always pre-measured once via `FontMeasurer` (under both auto-domain and valid explicit `xLim`) to reserve exact `left_pad` (gutter between Y category labels and `plotBox.x`; `0pt` when no `Left` labels exist) and `right_pad` (horizontal `margin_right = pad_outer + max(0.5 * last_value_tick_w, right_pad)`), forwarding deduplicated `MISSING_GLYPH`s even under `CHART_TOO_SMALL`.
- Also accepts `axisLabel`, `valueFmt`, `xLim` (`[min, max] | { min, max }`), `legendLoc`, `legendNcol`, and `marks` (`readonly Maybe<ChartMarkSpec>[]`; omitted when empty).

### `groupedHorizontalBars(options: GroupedHorizontalBarsOptions): GroupedHorizontalBarsSpec`

Horizontal twin of `groupedBars`, reusing `barSeries(name, values, { color? })` (`BarSeriesSpec`).

- Always horizontal (`categories[0]` at top), `zeroAnchored` domain, `band_padding = 0.26`, `inner_fill_ratio = 0.88` (uniform un-clamped `bar_h = (band_h / series.length) * 0.88`), square corners (`radius = 0pt`), unstroked rects clipped inside `plotBox`. Does **not** accept `yLim` or `forecastStart`.
- `series`: Non-empty `readonly Maybe<BarSeriesSpec>[]` (compacted in `groupedHorizontalBars()`). Dense finite `f64` values matching `categories.length`; omitted `color` cycles `ThemeSpec.chart.series[i % len]`. Emits in category-major, top-to-bottom series-inner order matching declaration-order box legend (`legendLoc` defaults to `"top"`, including `series.length === 1`).
- `showValues`: Default `true`. Uniform Medium (`500`) `'tnum'` `CapCenter` labels using the same zero-`12%`-headroom always-pre-measured `FontMeasurer` `left_pad` / `right_pad` contract and `CHART_TOO_SMALL` `MISSING_GLYPH` parity (in category-major, series-inner order) as `horizontalBars`.
- Also accepts `axisLabel`, `valueFmt`, `xLim` (`[min, max] | { min, max }`), `legendNcol`, and `marks` (`readonly Maybe<ChartMarkSpec>[]`; omitted when empty).

### `footballField(options: FootballFieldOptions): FootballFieldSpec`

```ts
footballFieldRange(
  label: string,
  low: number,
  high: number,
  options?: { midpoint?: number; color?: string },
): FootballFieldRangeSpec
```

- Always horizontal (`ranges[0]` at top), `band_padding = 0.34`, square corners (`radius = 0pt`), unstroked floating interval rects clipped inside `plotBox`. Uses row-oriented `ranges` rather than top-level `categories` (`categoryIndex` and `band.span.{startIndex,endIndex}` index `0..ranges.length` and report `` `ranges` length `` when out of range). Does **not** accept `yLim` or `forecastStart`.
- `ranges`: Non-empty `readonly Maybe<FootballFieldRangeSpec>[]` (compacted in `footballField()`; raw `ChartSpec` rejects `Maybe` and sparse holes). Each entry has non-blank control-char-free `label`, finite `f64` `low <= high` (`-0 -> 0`; `low > high` fails Pass 1 with `INVALID_CHART` at `...ranges[i]`), optional finite `f64` `midpoint` within `[low, high]` (`INVALID_CHART` at `...ranges[i].midpoint`; `footballFieldRange()` / `chart()` reject `midpoint: null` with `INVALID_VALUE`, while raw canonical JSON treats `"midpoint": null` as omitted `None`), and optional per-row `color`.
- Colors & domain: Default fill resolves `range.color ?? barColor ?? ThemeSpec.chart.actualColor` (`barColor` and `midpointColor` validate eagerly even when unused). `domainMode` (`ValueDomainMode`) defaults to `"autoFit"` (tight nice domain; optional `"zeroAnchored"`). Zero `12%` X-domain headroom.
- Degenerate point ranges & midpoints: Zero-width (`low == high`), wholly out-of-range, and sub-`f32` zero-width spans omit bar `Rect` emission. When `low == high`, `midpoint` is omitted, and `low` is in `[min, max]`, draws a solid vertical tick (`1.5pt` regular / `1.25pt` compact, registered in `SeriesObstacles.segments`). Optional `midpoint` renders as a `diamond` marker inside `ClipRect` after bar rects (`3.25pt` regular / `2.5pt` compact, `0.75pt` solid stroke, capped to `(0.45 * bar_h - 0.375).max(0)` and omitted when quantized `<= 0pt`; omitted `midpointColor` uses WCAG 2.1 contrasting fill against `bar_color` with `bar_color` stroke, explicit `midpointColor` uses `markerHaloColor` stroke).
- `showValues`: Default `true`. Pre-measures Medium (`500`) `'tnum'` `CapCenter` endpoint labels once via `FontMeasurer` (row order: `(low, Left)` + `(high, Right)` for `low < high`, or single `(low, Right)` for `low == high`, so `left_pad = 0pt` when all rows are point ranges) with `CHART_TOO_SMALL` `MISSING_GLYPH` parity. Prefers outside labels (`labelColor`), expanding anchors past boundary diamond/tick tips clamped to `[plot_left, plot_right]`. Evaluates O(1) 4-combo `[(Out, Out), (In, Out), (Out, In), (In, In)]` per `low < high` row (and `[Right, Left]` for `low == high`) to flip labels inside the bar when crossing an in-range vertical `referenceLine` band (`0.5 * ref_stroke_w + 1.5pt`) or corner `legend_card_box` / hard obstacle, provided the inside box fits vertically and horizontally inside the visible bar and clears the midpoint diamond and sibling label. Inside text picks higher WCAG 2.1 relative-luminance contrast between `labelColor` and `markerHaloColor` (sRGB alpha-composited over `markerHaloColor` for translucent `#RRGGBBAA` bars; `labelColor` tie-break).
- `rangeLabel` / `midpointLabel` & legend: Explicit-only (no legend when both omitted). Emits `[rangeLabel, midpointLabel]` defaulting to `"top"` when non-empty: `rangeLabel` uses a `Box` swatch (`barColor ?? actualColor`); `midpointLabel` uses a `Marker` (`diamond`) swatch **only when at least one range sets `midpoint`** (still eagerly validated when unused).
- Also accepts `axisLabel`, `valueFmt`, `xLim` (`[min, max] | { min, max }`), `legendLoc`, `legendNcol`, and `marks` (`readonly Maybe<ChartMarkSpec>[]`; omitted when empty).

### Overlay Marks (`marks`)

Shared `MarkLabelPlacement = "inline" | "legend"` applies to `referenceLine`, `band`, and `pointMarker` (`labelPlacement` defaults to `"inline"` when `label` is set; setting `labelPlacement` without `label` fails Pass 1 with `INVALID_CHART` at `...marks[i].labelPlacement`). Category-slot indices (`categoryIndex`, `band.span.startIndex`, `band.span.endIndex`) are 0-based `u32` `< slot_len`, reporting `` `categories` length `` on bar/line presets, `` `steps` length `` on `varianceBridge`, and `` `ranges` length `` on `footballField`.

- `referenceLine(value: number, { label?, labelPlacement?, color?, lineStyle? }?)`: Orientation-aware value-axis line at `value` — **horizontal** on vertical charts (`RightAbove -> LeftAbove -> RightBelow -> LeftBelow` inline label slots), **vertical** on horizontal charts (`TopRight -> TopLeft -> BottomRight -> BottomLeft` unrotated horizontal inline label slots). Defaults: `color = ThemeSpec.chart.referenceLineColor`, `lineStyle = "dashed"`. Breaks around intersecting primary and prior inline mark label boxes (`0.5pt` perpendicular / `1.5pt` along-line pads). With `labelPlacement: "legend"`, emits no inline label and adds a `Line` swatch (`marker: None`) to the legend.
- `valueBand(start: number, end: number, { label?, labelPlacement?, color?, opacity?, edgeStyle? }?)` / `categoryBand(startIndex: number, endIndex: number, options?)`: Both produce canonical `{ type: "band", span, ... }` (`BandMarkSpec`) with nested tagged `BandSpanSpec` (`{ type: "value", start, end }` requiring strict finite `f64` `start < end`, or `{ type: "category", startIndex, endIndex }` checking bounds `< slot_len` before inclusive `startIndex <= endIndex`). Defaults: `color = ThemeSpec.chart.referenceLineColor`, `opacity = 0.12` (`f32` in `0..=1`, scaling resolved `color.a` half-away-from-zero including `#RRGGBBAA` literals; pass `opacity: 1` to keep literal alpha verbatim; omits fill `Rect` when scaled `a == 0` or quantized zero-size). Full-alpha resolved `color` paints optional `edgeStyle` (`"solid" | "dashed" | "dotted"`) span-boundary `Line`s (`0.75pt` regular / `0.5pt` compact; clamped endpoints omitted; coincident quantized edges deduplicated) and inline label text. `category` bands span seamless unpadded slots `[slot_start(startIndex), slot_end(endIndex)]` (exact adjacent seams and final `plotBox` edge). Fill and edge lines prepend inside `ClipRect` **behind** series and are excluded from `SeriesObstacles`. Inline labels place inside 4 corner slots when fitting (`extent >= label_extent + 2 * gap`), else 4 outside-adjacent thin-strip slots (`HorizontalStrip`: `Vertical`+`value` or `Horizontal`+`category`; `VerticalStrip`: `Vertical`+`category` or `Horizontal`+`value`). With `labelPlacement: "legend"`, contributes a `Band` swatch (`12x6pt`) filled with the alpha-scaled band color.
- `pointMarker({ categoryIndex, value, shape?, label?, labelPlacement?, color? })`: Standalone point marker anchored at `(category, value)` on vertical charts and `(value, category)` on horizontal charts. Defaults: `shape = "diamond"` (accepts all 6 `ChartMarkerShape` variants), `color = ThemeSpec.chart.series[0]`. Renders at `3.5pt` regular / `2.75pt` compact with a `0.75pt` solid `markerHaloColor` halo stroke inside `ClipRect` after series and `referenceLine`s. All in-range marker `Aabb`s register in augmented `SeriesObstacles` before inline `pointMarker` labels (8 close-in slots `[N, E, W, S, NE, NW, SE, SW]`) and `callout`s are placed. With `labelPlacement: "legend"`, contributes a `Marker` swatch (`shape`, `markerHaloColor` stroke).
- `callout({ categoryIndex, value, text, color? })`: Point callout anchored at `(category, value)` on vertical charts and `(value, category)` on horizontal charts. `color` defaults to `ThemeSpec.chart.series[0]` (leader line, anchor dot, card stroke; fill is `calloutFill`, text is `labelColor`). Placed via 3-tier x 8-direction obstacle search checking candidate cards against legend cards, external legend boxes, frame/series/prior inline mark/prior-callout labels, and bars/markers (`series` + `pointMarker`)/polylines/connectors (prior callout leader segments constrain leader-vs-leader crossings only as a tie-breaker — never card overlap or `CHART_LABEL_COLLISION`).
- Paint z-order (independent of `marks` array order): `band` fills & edge lines (clipped, behind series) -> series & primary labels -> `referenceLine` lines & inline labels -> `band` inline labels -> `pointMarker` shapes & inline labels -> `callout` leaders/dots & cards/text. All inline `referenceLine`/`band`/`pointMarker` labels (`weight: 500`, `valueSize`) add an opaque `calloutFill` backdrop pill iff overlapping series geometry.
- Mark-contributed legends: Legend-placed marks append in exact `marks` declaration order (no string deduplication), remain present even when clipped under explicit `yLim`/`xLim`, and are measured in `solve_plot_box` before `CHART_TOO_SMALL` (preserving `MISSING_GLYPH` parity). Presets showing legends by default (`timelineBars`, `stackedTimelineBars`, `groupedBars`, `horizontalBars`, `groupedHorizontalBars`, `footballField`, and `multiScenarioLines` with `endLabels: "none"`) show `[preset..., marks...]` at `"top"` when `legendLoc` is omitted and combined entries are non-empty. Presets suppressing default series legends (`multiScenarioLines` with `endLabels != "none"`, `varianceBridge`) auto-show a **marks-only** `"top"` legend when `legendLoc` is omitted and legend-placed marks exist. Explicit visible `legendLoc` renders `[preset..., marks...]`; explicit `legendLoc: "none"` hides all legend entries.
- Domain & clipping: When `yLim` / `xLim` is omitted, auto-domain resolution includes `referenceLine`/`pointMarker`/`callout` `value` and `band` `value`-span `[start, end]` (`category` bands contribute nothing). Under explicit `yLim` / `xLim`, out-of-range `referenceLine`/`pointMarker`/`callout` (`value < min || value > max`) and wholly out-of-range or boundary-touching `value` bands (`end <= min || start >= max`) are **omitted** (not rendered, measured, or collision-checked); partially overlapping `value` bands clamp to `[min, max]` before scale mapping (handling extreme finite spans such as `[-1e308, 1e308]`) and omit edge lines at clamped endpoints; `category` bands are never value-axis clipped. For in-range callouts, leader lines and anchor dots clip to `plotBox` while cards render unclipped and are checked against viewport edges.

### Chart Diagnostics

All chart diagnostics emit at `severity: "error"`:

- `UNBOUNDED_SIZE`: Either chart axis is `Unbounded` (skips `render_chart`, recovering the unbounded axis to `0pt`).
- `CHART_TOO_SMALL`: Unclamped `f64` inner `plotBox` width or height after axes/legend is strictly `< ThemeSpec.chart.minPlotSize` (clears the entire `ChartScene` — axes, ticks, gridlines, legend, and plot — and skips `CHART_LABEL_COLLISION`, while still checking frame and pre-measured `MISSING_GLYPH`s: `multiScenarioLines` endpoint labels, explicit-`yLim` vertical bar value/total labels, and horizontal bar / `footballField` value labels under both auto-domain and explicit `xLim`).
- `CHART_LABEL_COLLISION`: Aggregated per chart when `primary` (value/total/endpoint) or inline mark (`referenceLine`, `band`, `pointMarker`) labels overlap each other (including intra- and inter-cluster overlaps on `groupedBars` and `groupedHorizontalBars`), overlap the corner legend card / external legend boxes / `frame_label_boxes`, or exit the viewport; or when a `callout` card has residual overlap `> 0` (against hard or series/`pointMarker` obstacles) or exits the viewport (`timelineBars`, `groupedBars`, `varianceBridge`, `horizontalBars`, `groupedHorizontalBars`, and `footballField` prefix `"chart value labels overlap"` when `showValues: true`; `stackedTimelineBars` prefixes `"chart total labels overlap"` when `showTotals: true`; else `"chart labels overlap"`). Does **not** check frame-vs-frame (e.g. adjacent ticks), frame-vs-legend, frame-vs-viewport, or legend-vs-viewport overlaps.
- `MISSING_GLYPH`: Deduplicated unmapped codepoints in chart text/labels.
- Compact mode activates when `viewport.width < compactThresholds.narrowWidth` or `viewport.height < compactThresholds.shortHeight` using `typography.compact`. `max_ticks` switches `6 -> 5` strictly when `viewport.height < compactThresholds.shortHeight` (vertical charts) or `viewport.width < compactThresholds.narrowWidth` (horizontal charts).
- Layout Markdown audit cues (`toMarkdown("layout")`): `| <preset> | plotBox: <W>x<H>pt[ | compact(<narrow|short|narrow, short>)][ | clipped]`.
  - `compact(...)`: omitted for regular viewports; prints `narrow`, `short`, or `narrow, short` matching strict `<` thresholds.
  - `clipped`: emitted strictly when explicit `yLim` / `xLim` clips drawn geometry (`v < min || v > max`; exact boundary equality stays unclipped) — `timelineBars` and `horizontalBars` check bar values, the zero-anchored baseline `0.0` (so truncated non-zero baselines report `clipped`), and mark values (`referenceLine`/`pointMarker`/`callout` `value`, `band` `value`-span `[start, end]`; `category` bands never set `clipped`); `stackedTimelineBars` checks the zero-anchored baseline `0.0`, every nonzero segment endpoint `[seg_lo, seg_hi]` (even when zero-visible-height after clamping/quantization), and mark values; `groupedBars` and `groupedHorizontalBars` check the zero-anchored baseline `0.0`, every series value (even when wholly out-of-range/omitted), and mark values; `varianceBridge` checks the zero-anchored baseline `0.0`, every step span `[lo, hi]` (even when omitted), and mark values; `footballField` checks every range endpoint `[low, high]` and mark values (excludes `0.0`); `multiScenarioLines` checks non-null series points and mark values (excludes `0.0`).
  - Failure states: `CHART_TOO_SMALL` emits its resolved `compact(...)` mode without `| clipped`; `UNBOUNDED_SIZE` emits neither `| compact(...)` nor `| clipped`.

## 3. `ValueFormatSpec` Grammar

```text
<prefix>{:[+(]?[,]?[.<prec>]?[fd%]?}<suffix>
```

- Control characters rejected (`CONTROL_CHARACTER`). Exactly one `{:...}` block; no stray `{` or `}` (no brace escaping, width/zero-padding, `-`/space sign flags, or scientific notation `e`/`g`).
- Sign flag: omitted = minus-only; `+` = show `+` on post-rounding strictly positive values (`0.001` with `{:+.0f}` -> `"0"`); `(` = accounting parentheses wrapping `(currency_prefix + digits + percent + suffix)` for negatives (e.g. `"${:(,.1f}"` -> `"($12.3)"`, `"Rev: US${:(,.0f}M"` -> `"Rev: (US$45M)"`).
- Grouping: `,` inserts ASCII thousands separators.
- Precision: `.<prec>` with `0 <= prec <= 100` (fixed precision rounds binary `f64` half-to-even). Disallowed on `d` integer kind. Omitting `.<prec>` on default, `f`, or `%` emits minimal shortest decimal digits (not Python's 6-decimal default; e.g. `"{:f}"` on `12.5` -> `"12.5"`, `"{:%}"` on `0.25` -> `"25%"`; note `{:%}` formats raw binary `value * 100.0`, so floats like `0.14` produce `"14.000000000000002%"`).
- Kind: omitted (default) | `f` (fixed) | `d` (integer, `prec = 0`, rounds fractional `f64` inputs) | `%` (multiplies finite input by `100` and appends `%`; overflow fails Pass 1 with `INVALID_CHART`).
- Sign-before-currency splitting activates when `<prefix>` **ends** with a Unicode `Sc` currency symbol (`$`, `€`, `£`, `¥`, etc.), optionally preceded by `[A-Z]{1,3}` bounded on the left by start-of-string or a non-alphanumeric char (so negative `"${:,.1f}"` -> `"-$12.3"` and `"Rev: US${:,.0f}M"` -> `"Rev: -US$45M"`, while `"$ "` with trailing space does not split).
- Post-rounding zero (whether originally positive or negative) omits `-`, `+`, and `(...)`.
- Pass 1 eagerly validates `valueFmt` against all `timelineBars` and `horizontalBars` values (`...values[i]`, even when `showValues: false`), all `stackedTimelineBars` column net totals (`pos_sum + neg_sum`, even when `showTotals: false`), all `groupedBars` and `groupedHorizontalBars` series values (`...series[s].values[v]`, even when `showValues: false`), all `varianceBridge` step values (`format` for `"total"` and `format_signed_delta` for `"delta"`, attributed to `...steps[i].value`, even when `showValues: false`), all `footballField` range `low` and `high` values (`...ranges[i].low` / `...ranges[i].high`, even when `showValues: false`; `midpoint` finiteness is implied by `low <= midpoint <= high`), all non-`null` `multiScenarioLines` series values (even when `endLabels: "none" | "name"`), and candidate ticks for both compact (`5`) and regular (`6`) `max_ticks`, under whichever domain mode (auto-domain or explicit `yLim` / `xLim`) is configured on that chart (`INVALID_CHART` on syntax, precision, or `%` overflow).

## 4. `exhibit` Composition Helper

```ts
exhibit({
  title?: Maybe<NodeSpec>,
  subtitle?: Maybe<NodeSpec>,
  body: NodeSpec,
  source?: Maybe<NodeSpec>,
  gap?: number,
  headerGap?: number,      // when set with both title & subtitle, groups them in an inner stack
  bodySize?: SlotSizeSpec, // default: { type: "flex", weight: 1 }
  label?: string,
  ...BoxWrapperOptions,    // optional framing; defaults wrapper align: "stretch", explicit clip
}): StackSpec | BoxSpec
```

- Lowers to plain `StackSpec` or `BoxSpec` (there is no canonical `{ type: "exhibit" }` node).
- Default `bodySize: { type: "flex", weight: 1 }` bounds `chart` bodies inside height-bounded vertical slots without extra wrappers (note: expects a `SlotSizeSpec` object, not `flex(1)` — `flex(weight, node)` is a 2-arg `FlexItemSpec` builder). `bodySize: { type: "auto" }` avoids `UNBOUNDED_SIZE` for any intrinsic-height body (e.g. a `table`) inside a vertically unbounded `stack`.
- If any `BoxWrapperOptions` key is `!== undefined`, `exhibit()` wraps the `align: "stretch"` inner `stack` in a `box` (with `label` placed on the wrapper box and `align` defaulting to `"stretch"` unless explicitly set). Wrapper `valign` is omitted by default; `flex` bodies inside a height-constrained framed `exhibit` still receive remaining height without `valign: "stretch"` (because `box` passes `Loose(inner_avail)` and the inner `stack` allocates `Tight` flex slots for non-height-explicit bodies, or `Loose` for height-explicit bodies). Wrapper `valign` positions or stretches the **inner `stack`** (not an `{ type: "auto" }` body's height, which measures `Unbounded` and remains top-aligned) whenever wrapper height is `Tight`, explicit, `aspect`-derived, or stretched via `AutoCrossStretch`.
