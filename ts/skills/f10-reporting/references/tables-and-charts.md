# Tables and Charts Reference

Presentation `table` contracts, `timelineBars` and `multiScenarioLines` chart presets, overlay marks (`referenceLine`, `callout`), `ValueFormatSpec` syntax, and `exhibit` composition.

## 1. Tables (`table`)

### Builders & Types

```ts
table({
  tableStyle: string,                       // references Theme.tableStyles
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
- Fill asymmetry & canonical JSON: `column.fill`, `headerRow.fill`, and `row.fill` accept `FillInput` (`string | FillSpec`) only — `null`, `noFill()`, and `{ type: "none" }` are disallowed there. Only `cell.fill` accepts `CellFillInput` (`null | string | CellFillSpec`). Raw canonical JSON requires explicit discriminators (`type: "table"`, border `type`, etc.) and rejects bare shorthands, bare color strings, and `cell.fill: null` as a clear (see below).
- `TableColumnWidthSpec`: `autoTrack()` | `pt(value)` (`>= 0`) | `fr(weight)` (`> 0`). `align` and `valign` use `TextAlign` (`"start" | "center" | "end"`, rejecting `"stretch"`).
- `TableRowKind`: `"data"` (default) | `"section"` | `"subtotal"` | `"total"`.
- `TableBorderSpec` constructors (`weight > 0`; `double` `gap >= 0`, total thickness `2 * weight + gap`):
  - `solidBorder(weight, color)`
  - `dashedBorder(weight, color)`
  - `dottedBorder(weight, color)`
  - `doubleBorder(weight, gap, color)`
- Pass 1 invariants: `columns.length >= 1`, `headers.length + rows.length >= 1`, `colSpan` is `u32 >= 1` (`0` -> `INVALID_VALUE`; negative/fractional -> `INVALID_JSON`), `sum(colSpan) == columns.length` on every header and body row (`INVALID_TABLE`), non-negative `indent`/`cellPadding`/`headerPadding`. Empty/whitespace `tableStyle` fails with `INVALID_IDENTIFIER` (not `UNKNOWN_TABLE_STYLE`). No `rowSpan` or nested block containers in cells (use `grid` for block matrices).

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
- `Header | Header` uses `headerRowRule` only. `Header | Body` uses the below row's kind top rule (`totalTop` / `subtotalTop` / `sectionTop`) `?? headerBottom` (never `rowRule`). Outer top boundary `b == 0` falls back from `topRule` to `rows[0]`'s kind top rule (`sectionTop`/`subtotalTop`/`totalTop` on body-only tables); outer bottom boundary `b == R` falls back from `bottomRule` to `rows[R - 1]`'s kind bottom rule (`headerBottom`, `sectionBottom`, `subtotalBottom`, or `totalBottom`).
- Interior vertical `colRule` reserves `(N - 1) * thickness` between columns (`2 * weight + gap` for `double`, `weight` otherwise) and emits vertically contiguous segments across rows where boundary `j | j+1` is not crossed by a `colSpan > 1` cell.
- Paint order: cell fills -> vertical `colRule` segments -> collapsed horizontal rules -> cell text/links.

### Column Width Solver (`Pt -> Auto -> Fr`)

1. Unbounded horizontal width with any `fr` column emits `UNBOUNDED_SIZE` and recovers `fr -> 0pt` (suppressing horizontal cell `OVERFLOW` only for cells spanning at least one `fr` column, while keeping checks on all non-`fr` cells).
2. Computes `col_min`/`col_max` per column from `colSpan == 1` cells (`padding.left + indent + padding.right + text_min/max`; `colRule` thickness is accounted between columns, not inside per-column `col_min`/`col_max`). `colSpan > 1` deficits distribute in deterministic `(colSpan, rowIdx, colStart)` order proportionally across spanned `auto` columns only (`pt` and `fr` columns never receive `colSpan` deficits; if spanned `auto` sums to `0`, splits equally).
3. Reserves `sum(pt.value) + fr_min_pool + (N - 1) * colRule.thickness`, where `fr_min_pool = (sum_j w_j) * max_j(col_min_j / w_j)`, so `auto` columns do not starve proportional `fr` tracks.
4. Tables with `fr` columns expand to `outer_w = avail` under both `Tight` and `Loose`. No-`fr` tables resolve `tracks_total = sum(pt.value) + sum(resolved_auto) + (N - 1) * colRule.thickness` (`outer_w = avail` under `Tight`, `min(tracks_total, avail)` under `Loose`). When `auto` budget `< sum(auto.col_max)`, `auto` columns expand above `col_min` proportionally to `col_max - col_min` (never below `col_min`). Remaining width splits proportionally by `fr` weight (shrinking `fr` down to `0pt` if remaining `< fr_min_pool`).
5. Emits at most one horizontal `OVERFLOW` (reporting `max` of table excess `min_table_w - avail` and worst cell/span excess, where `min_table_w = sum(pt.value) + sum(auto.col_min) + sum(fr.col_min) + (N - 1) * colRule.thickness`), vertical `OVERFLOW` if total height exceeds `max_h`, and row-major deduplicated `MISSING_GLYPH`. Empty cells (`runs: []` or `""`) contribute `0pt` text height.

## 2. Charts (`chart`, `timelineBars`, `multiScenarioLines`)

Charts declare data and marks without outer title/subtitle/source chrome or container size. Layout resolves exact `(width, height)` first; charts render directly at `1pt = 1pt`. The active scoped theme must define `ThemeSpec.chart` whenever a `chart` renders under it (`MISSING_CHART_THEME`).

Numeric chart values (`timelineBars.values[*]`, non-`null` `multiScenarioLines.series[*].values[*]`, `yLim.{min,max}`, `marks[*].value`) use full finite IEEE-754 `f64` (`-0 -> 0`). Every provided chart string (`categories[*]`, `actualLabel`, `forecastLabel`, `axisLabel`, `series[*].name`, `referenceLine.label`, `callout.text`) must be non-empty, not whitespace-only (`INVALID_VALUE`), and free of control characters including `\n` (`CONTROL_CHARACTER`), even when unused (for example `forecastLabel` without `forecastStart`).

### `chart(spec: ChartSpec, options?: ChartOptions): ChartNodeSpec | BoxSpec`

- Leaf options: `{ label? }`. Canonical `spec` requires `{ min, max }` for `yLim` (the `[min, max]` tuple shorthand is accepted only by `timelineBars()` and `multiScenarioLines()`, not raw `chart({...})` or canonical JSON).
- Passing any `BoxWrapperOptions` returns a wrapping `BoxSpec` (with `label` on the wrapper). Unlike `image()`, `clip` is explicit (not auto-enabled on `radius > 0`).
- Requires bounded width and height: inside a height-bounded `stack`, move the chart out of an `auto` slot with `flex(1, chart(...))` or set `{ height }`; inside a vertically unbounded `stack`, explicit `{ height }` is required (`flex` inside an unbounded `stack` emits `UNBOUNDED_SIZE`).

### `timelineBars(options: TimelineBarsOptions): TimelineBarsSpec`

| Option                          | Type                              | Default / validation                                                                                                                                                                                                                                       |
| :------------------------------ | :-------------------------------- | :--------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `categories`                    | `readonly string[]`               | Required; non-empty, each non-blank, no control chars                                                                                                                                                                                                      |
| `values`                        | `readonly number[]`               | Required; finite `f64`, same length as `categories`                                                                                                                                                                                                        |
| `forecastStart`                 | `number`                          | Optional 0-based `u32` `< categories.length`; colors bars `idx >= forecastStart` with `forecastColor`, draws forecast zone, and adds box legend (`forecastStart > 0`: Actual + Forecast; `forecastStart === 0`: Forecast only unless `actualLabel` is set) |
| `actualColor` / `forecastColor` | `string`                          | Optional color ref (defaults to `ThemeSpec.chart.actualColor` / `forecastColor`)                                                                                                                                                                           |
| `actualLabel` / `forecastLabel` | `string`                          | Defaults `"Actual"` / `"Forecast"`. Explicit `actualLabel` without `forecastStart` emits a single box legend entry                                                                                                                                         |
| `axisLabel`                     | `string`                          | Optional value-axis label                                                                                                                                                                                                                                  |
| `valueFmt`                      | `string`                          | Optional `ValueFormatSpec` (when omitted: step-aware auto decimals on axis ticks; minimal grouped decimals on bar value labels, e.g. `"4"` not `"4.0"`)                                                                                                    |
| `yLim`                          | `[min, max] \| { min, max }`      | Optional explicit bounds (`min < max`); baseline clamps `0` into `[min, max]`, bars clip to `plotBox`, out-of-range value labels clamp unclipped                                                                                                           |
| `showValues`                    | `boolean`                         | Default `true`; adds `12%` auto-domain headroom to positive `hi` and negative `lo` (bar values before marks) when `yLim` omitted, or `top_pad` when any bar places a label above under explicit `yLim`                                                     |
| `legendLoc`                     | `ChartLegendLoc`                  | Default `"top"` when legend entries exist                                                                                                                                                                                                                  |
| `legendNcol`                    | `number`                          | Optional `u32 >= 1` (clamped to entry count; omitted: max fitting columns for `"top"`/`"bottom"`, `1` for corner cards)                                                                                                                                    |
| `marks`                         | `readonly Maybe<ChartMarkSpec>[]` | Optional overlay marks (`referenceLine`, `callout`)                                                                                                                                                                                                        |

Always vertical, `zeroAnchored` domain, `band_padding = 0.34`, square corners (`radius = 0pt`), tabular digits (`tnum`) on value-axis ticks and bar values (category ticks use `tnum: false`).

### `multiScenarioLines(options: MultiScenarioLinesOptions): MultiScenarioLinesSpec`

```ts
lineSeries(
  name: string,
  values: readonly (number | null)[],
  options?: { color?: string; lineStyle?: StrokeStyle; marker?: SeriesMarker },
): LineSeriesSpec
```

- `categories`: Required non-empty `readonly string[]` (each non-blank, no control chars). Uses `band_padding = 0`.
- `series`: Non-empty `readonly Maybe<LineSeriesSpec>[]`. Each `name` non-blank; each `values` matches `categories.length` with `>= 1` finite non-`null` point (`null` creates line gaps; isolated points draw markers only).
- `series[i].color`: Defaults to cycling `ThemeSpec.chart.series`.
- `series[i].lineStyle`: `"solid"` (default) | `"dashed"` | `"dotted"`.
- `series[i].marker` (`SeriesMarker`): `"auto"` (default, cycles `"circle" -> "triangleUp" -> "square" -> "diamond" -> "triangleDown" -> "plus"`) | `"none"` | explicit `ChartMarkerShape`. Drawn with `markerHaloColor` halo stroke (out-of-range markers omitted).
- `domainMode` (`ValueDomainMode`): `"autoFit"` (default) | `"zeroAnchored"`.
- `endLabels` (`EndLabelMode`): `"nameAndValue"` (default, `"{name} {value}"` with `tnum: true`; minimal grouped decimals when `valueFmt` omitted) | `"name"` (`tnum: false`) | `"none"`. Direct endpoint labels reserve measured `right_pad`/`top_pad` (when at least one series ends at `categories.length - 1`) and relax vertically via 1D PAV with `0.6pt` connectors when shifted by `> 1.0pt`. Early-ending series (trailing `null`s) label inline near their last point.
- `legendLoc` (`ChartLegendLoc`): `"top" | "bottom" | "upperLeft" | "upperRight" | "lowerLeft" | "lowerRight" | "none"`. Defaults to `"none"` when `endLabels != "none"`, else `"top"`.
- Also accepts `forecastStart` (shades forecast zone background only — does **not** add Actual/Forecast legend entries; no `actualColor`/`forecastColor`/`actualLabel`/`forecastLabel`/`showValues`), `axisLabel`, `valueFmt`, `yLim`, `legendNcol`, `marks`.

### Overlay Marks (`marks`)

- `referenceLine(value: number, { label?, color?, lineStyle? }?)`: Horizontal line at `value`. Defaults: `color = ThemeSpec.chart.referenceLineColor`, `lineStyle = "dashed"`. Auto-scores `label` across 4 slots (`RightAbove -> LeftAbove -> RightBelow -> LeftBelow`). All `referenceLine` marks render before `callout` marks regardless of array order.
- `callout({ categoryIndex, value, text, color? })`: Point callout (`0 <= categoryIndex < categories.length`). `color` defaults to `ThemeSpec.chart.series[0]` (leader line, anchor dot, card stroke; fill is `calloutFill`, text is `labelColor`). Placed via 3-tier x 8-direction obstacle search honoring legend cards, external legend boxes, frame/series/reference/prior-callout labels, bars/markers/polylines, and prior callout leader segments.
- Auto-domain resolution includes both series and mark `value` extents when `yLim` is omitted. Under explicit `yLim`, out-of-range marks (`value < min || value > max`) are **omitted** (not rendered, measured, or collision-checked); for in-range callouts, leader lines and anchor dots clip to `plotBox` while cards render unclipped and are checked against viewport edges.

### Chart Diagnostics

All chart diagnostics emit at `severity: "error"`:

- `UNBOUNDED_SIZE`: Either chart axis is `Unbounded` (skips `render_chart`, recovering the unbounded axis to `0pt`).
- `CHART_TOO_SMALL`: Unclamped `f64` inner `plotBox` width or height after axes/legend is strictly `< ThemeSpec.chart.minPlotSize` (skips plot rendering and `CHART_LABEL_COLLISION`, while still checking frame and pre-measured endpoint `MISSING_GLYPH`).
- `CHART_LABEL_COLLISION`: Aggregated per chart on positive AABB overlap across value/endpoint/reference-line labels, corner legend card, external legend boxes, frame labels, label or callout viewport-edge exit, or callout residual overlap `> 0`.
- `MISSING_GLYPH`: Deduplicated unmapped codepoints in chart text/labels.
- Compact mode activates when `viewport.width < compactThresholds.narrowWidth` or `viewport.height < compactThresholds.shortHeight` using `typography.compact`. Vertical `max_ticks` switches `6 -> 5` strictly when `viewport.height < compactThresholds.shortHeight`.

## 3. `ValueFormatSpec` Grammar

```text
<prefix>{:[+(]?[,]?[.<prec>]?[fd%]?}<suffix>
```

- Control characters rejected (`CONTROL_CHARACTER`). Exactly one `{:...}` block; no stray `{` or `}` (no brace escaping, width/zero-padding, `-`/space sign flags, or scientific notation `e`/`g`).
- Sign flag: omitted = minus-only; `+` = show `+` on post-rounding strictly positive values (`0.001` with `{:+.0f}` -> `"0"`); `(` = accounting parentheses wrapping `(currency_prefix + digits + percent + suffix)` for negatives (e.g. `"${:(,.1f}"` -> `"($12.3)"`, `"Rev: US${:(,.0f}M"` -> `"Rev: (US$45M)"`).
- Grouping: `,` inserts ASCII thousands separators.
- Precision: `.<prec>` with `0 <= prec <= 100`. Disallowed on `d` integer kind. Omitting `.<prec>` on default, `f`, or `%` emits minimal shortest decimal digits (not Python's 6-decimal default; e.g. `"{:f}"` on `12.5` -> `"12.5"`, `"{:%}"` on `0.25` -> `"25%"`).
- Kind: omitted (default) | `f` (fixed) | `d` (integer, `prec = 0`) | `%` (multiplies finite input by `100` and appends `%`; overflow fails Pass 1 with `INVALID_CHART`).
- Sign-before-currency splitting activates when `<prefix>` **ends** with a Unicode `Sc` currency symbol (`$`, `€`, `£`, `¥`, etc.), optionally preceded by `[A-Z]{1,3}` bounded on the left by start-of-string or a non-alphanumeric char (so negative `"${:,.1f}"` -> `"-$12.3"` and `"Rev: US${:,.0f}M"` -> `"Rev: -US$45M"`, while `"$ "` with trailing space does not split).
- Post-rounding zero (whether originally positive or negative) omits `-`, `+`, and `(...)`.
- Pass 1 eagerly validates `valueFmt` against all series values and candidate ticks for both compact (`5`) and regular (`6`) `max_ticks`, under both auto-domain and explicit `yLim` (`INVALID_CHART` on syntax, precision, or `%` overflow).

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
- Default `bodySize: { type: "flex", weight: 1 }` bounds `chart` bodies inside height-bounded vertical slots without extra wrappers (note: pass a `SlotSizeSpec` object, not `flex(1)` — `flex(weight, node)` is a 2-arg `FlexItemSpec` builder). Pass `bodySize: { type: "auto" }` when wrapping an intrinsic-height `table` inside an unbounded `stack`.
- If any `BoxWrapperOptions` key is `!== undefined`, `exhibit()` wraps the `align: "stretch"` inner `stack` in a `box` (with `label` placed on the wrapper box and `align` defaulting to `"stretch"` unless explicitly set). Wrapper `valign` is omitted by default; `flex` children inside a height-constrained framed `exhibit` still receive remaining height without `valign: "stretch"` (because `box` passes `Loose(inner_avail)` and the inner `stack` allocates `Tight` flex slots). `valign` only affects positioning or height of compact `{ type: "auto" }` bodies inside `Tight` or explicit-height boxes.
