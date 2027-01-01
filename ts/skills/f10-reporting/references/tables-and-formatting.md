# Tables, Formatting, and Exhibit Reference

Inspect full `table`, `ValueFormatSpec`, and `exhibit` option types in `node_modules/f10-engine/dist/builders.d.ts` and `dist/spec.d.ts`. For all 18 chart presets and overlay marks, see `references/charts.md`.

## 1. Tables (`table`)

### Builders, Shorthands & Pass 1 Invariants

- Builders: `table()`, `tableColumn()`, `tableHeaderRow()`, `tableRow()`, and `tableCell()` construct table nodes; border helpers are `solidBorder()`, `dashedBorder()`, `dottedBorder()`, and `doubleBorder()` (`thickness = 2 * weight + gap`).
- Column input: `TableColumnInput` requires an object (`{ width, ... }`, no bare track); `TableColumnWidthSpec` accepts `autoTrack()`, `pt(>= 0)`, or `fr(> 0)`.
- Row and cell inputs: `TableHeaderRowInput` and `TableRowInput` accept cell arrays or objects; `TableCellInput` accepts `InlinesInput` or a cell object.
- Alignment and row kind: Table `align` and `valign` omit `"stretch"`; `TableRowKind` defaults to `"data"` (alternatively `"section"`, `"subtotal"`, or `"total"`).
- Fill asymmetry in TS: `column.fill`, `headerRow.fill`, and `row.fill` accept `FillInput` only (`null` or `noFill()` throws `INVALID_VALUE`), whereas `cell.fill` accepts `CellFillInput` where `null` lowers to `{ type: "none" }`.
- Fill asymmetry in raw JSON: `"fill": null` on any of the four tiers means omitted (`inherit`), not `{ type: "none" }`.
- Structural checks: Pass 1 rejects empty `columns`, empty `headers + rows`, or `sum(colSpan) != columns.length` with `INVALID_TABLE` (see `references/primitives-and-layout.md` Section 6 for `colSpan` and blank `tableStyle` bounds).
- Eager validation and limits: Pass 1 validates `columns[i]` `fill`, `color`, and `textStyle` even on header-only tables; cells do not support `rowSpan` or nested block containers (use `grid`).

### Style Resolution Lattices

Styling reads `ThemeSpec.tableStyles[tableStyle]` (`UNKNOWN_TABLE_STYLE` if absent):

- Header fills: `cell.fill` (`noFill()` or TS `null` clears to transparent) `> headerRow.fill > headerFill > baseFill`; `column.fill` is ignored.
- Body fills: `cell.fill > row.fill` or `column.fill` `> row-kind fill` (`sectionFill`, `subtotalFill`, or `totalFill` falling back to `baseFill`, never `stripeFill`) `> stripeFill > baseFill`.
- `TABLE_FILL_CONFLICT`: Setting both `row.fill` and `column.fill` on an un-overridden `colSpan == 1` body cell fails Pass 1; clear or override via `cell.fill` (`noFill()` or TS `null`; raw JSON `"fill": null` still conflicts).
- Striping parity: Only `"data"` rows stripe and advance 0-based parity (`0` = `baseFill`, `1` = `stripeFill`), even with explicit fills.
- Striping resets: `"section"` resets parity to `0`, whereas `"subtotal"` and `"total"` neither stripe nor reset.
- Cell gradients: Cell `linearGradient` evaluates in cell-local `[0, 1] x [0, 1]` coordinates.
- Body `align` and `textStyle` (`colSpan == 1`): `align` resolves `cell > column > "start"`; `textStyle` resolves `cell > column > row-kind > tableStyle.textStyle`.
- Body `color` (`colSpan == 1`): Inner-entity-wins precedence is `cell.color > cell.textStyle.color > column.color > column.textStyle.color > row-kind textStyle.color > tableStyle.textStyle.color`.
- Header column skipping: Header rows skip `column.fill`, `column.color`, and `column.textStyle`, while `colSpan == 1` headers still inherit `column.align`.
- Spanned cells (`colSpan > 1`): Both header and body spanned cells skip all four column-tier fields: `align`, `fill`, `color`, and `textStyle`, defaulting `align` to `"start"`.
- Vertical alignment and padding: `valign` resolves `cell > row-kind > tableStyle.valign` (default `"start"`). Header padding uses `headerPadding ?? cellPadding`; `cell.indent` adds to left inset.

### Border Collapse & Column Width Solver

- Horizontal border precedence: `outerRule` (`topRule` or `bottomRule`) `> total > subtotal > section > headerBottom > rowRule`; on same-tier interior boundaries, `above.*Bottom` beats `below.*Top`.
- Interior boundaries: `Header | Header` uses `headerRowRule` only; `Header | Body` uses body row-kind top `?? headerBottom` (never `rowRule`).
- Outer edges: Top edge falls back from `topRule` to the first body row's kind top on body-only tables; bottom edge falls back from `bottomRule` to the last row's kind bottom (`headerBottom` on header-only tables).
- Vertical `colRule`: Reserves `(N - 1) * thickness` between columns and breaks at column boundaries crossed by a `colSpan > 1` cell.
- Column solver (`pt -> auto -> fr`): Distributes `colSpan > 1` deficits proportionally across spanned `auto` columns only, then reserves `pt` widths, `colRule` gaps, and a minimum `fr` pool so `auto` cannot starve `fr`.
- Width bounds and diagnostics: Tables with `fr` fill `Tight` or `Loose` width (`UNBOUNDED_SIZE` if unbounded), while no-`fr` tables shrink-wrap under `Loose`.
- Diagnostic deduplication: A table emits at most one horizontal `OVERFLOW`, one vertical `OVERFLOW`, and deduplicated `MISSING_GLYPH`; empty cells add `0pt` text height.

## 2. `ValueFormatSpec` & Standalone Formatters

```text
<prefix>{:[+(]?[,]?[.<prec>]?[fd%]?}<suffix>
```

### Syntax & Sign Splitting

- Syntax: Rejects control characters with `CONTROL_CHARACTER` and requires one `{:...}` block with no stray braces (no brace escaping, width, zero-padding, `-` or space signs, or `e` or `g`).
- Sign modes: Omitted sign shows `-` on negatives, `+` adds `+` on post-rounding positives, and `(` wraps negatives as `(currency + digits + % + suffix)`; post-rounding zero omits all signs and parentheses.
- Prefix sign trap: Put `+` inside `{:...}` or call `formatSignedDelta(value, "${:,.0f}")` rather than in `<prefix>`, because `<prefix>` emits literally (`"+${:,.0f}"` produces `"+-$25"` on `-25`).
- Currency splitting: When `<prefix>` ends flush with a Unicode `Sc` currency symbol (optionally preceded by `[A-Z]{1,3}` after start or non-alphanumeric, e.g., `"US$"`), `-`, `+`, and `(` split before the currency prefix.
- Adjacency requirement: Keep the currency symbol directly adjacent to `{:...}`; any trailing character such as a space or `\u2060` disables splitting (`"$\u2060{:,.1f}B"` renders `"$-18.1B"`).
- Examples: `"${:,.1f}B"` -> `"-$18.1B"`, `"${:+,.0f}"` -> `"+$25"` and `"-$25"`, and `"${:(,.0f}"` -> `"($25)"`.

### Precision, Normalization & Standalone Helpers

- Grouping and precision: `,` adds thousands separators, and `.<prec>` accepts `0..=100` except on `d`; omitted `.<prec>` on default, `f`, or `%` emits shortest decimals without trailing zeros (not 6 decimals).
- Significant-digit normalization: Non-zero finite values normalize to at most 15 significant digits via half-away-from-zero before `%` shifting and fixed-decimal rounding (`0.7 + 0.1435 -> "84.4%"`, `0.1 + 0.2 -> "0.3"`, `1_234_567_890_123_456 -> "1,234,567,890,123,460"`).
- Integer and percent kinds: `d` rounds half-away-from-zero to an integer; `%` shifts the decimal exponent by `+2` and appends `%`, rejecting `value * 100` overflow (`INVALID_CHART` in charts, `INVALID_VALUE` in standalone helpers).
- Standalone helpers (`"f10-engine"`, WASM-backed): `formatNumber()` uses grouped 15-significant-digit normalized decimals when format is omitted; `formatSignedDelta()` forces `+` on post-rounding positives.
- Standalone errors: Both helpers throw `CONTROL_CHARACTER` on control characters and `INVALID_VALUE` (no `astPath`) on syntax, type, precision, or overflow errors.

## 3. `exhibit` Composition Helper

- Lowering: `exhibit()` lowers to a plain `StackSpec` or `BoxSpec` with no canonical `{ type: "exhibit" }` node.
- `headerGap`: Wraps `title` and `subtitle` in an inner `stack` only when `title`, `subtitle`, and `headerGap` are all defined; omitting `headerGap` places both directly in the outer `stack` separated by `gap`.
- `bodySize`: Defaults to `{ type: "flex", weight: 1 }` (takes a `SlotSizeSpec`, not `flex(1, node)`) so `chart` bodies receive bounded height.
- Intrinsic-height bodies: Pass `bodySize: { type: "auto" }` for intrinsic-height bodies such as `table` inside a vertically unbounded `stack` to avoid `UNBOUNDED_SIZE`.
- Framing: Follows shared `BoxWrapperOptions` (`references/primitives-and-layout.md` Section 1); `exhibit()` defaults wrapper `align: "stretch"`, keeps `clip` explicit, and omits wrapper `valign` so `flex` bodies still receive remaining height.
