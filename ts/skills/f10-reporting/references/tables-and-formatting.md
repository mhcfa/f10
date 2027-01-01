# Tables, Formatting, and Exhibit Reference

Presentation `table` contracts, `ValueFormatSpec` and standalone formatters, and `exhibit` composition. Inspect full TypeScript option types in `node_modules/f10-engine/dist/builders.d.ts` and `dist/spec.d.ts`. For all 18 chart presets and overlay marks, see `references/charts.md`.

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
  - Header rows skip `column.fill`, `column.color`, and `column.textStyle` (`colSpan == 1` headers still inherit `column.align`). When `colSpan > 1` (header or body): skips all four column-tier fields (`align`, `fill`, `color`, `textStyle`) and defaults `align` to `"start"`.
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

## 2. `ValueFormatSpec` & Standalone Formatters

```text
<prefix>{:[+(]?[,]?[.<prec>]?[fd%]?}<suffix>
```

- **Syntax:** Rejects control chars (`CONTROL_CHARACTER`) and requires one `{:...}` block with no stray braces (no brace escaping, width/zero-padding, `-`/space signs, or `e`/`g`).
- **Sign & currency splitting:**
  - Omitted sign shows `-` on negatives, `+` adds `+` on post-rounding positives, and `(` wraps negatives as `(currency + digits + % + suffix)`; post-rounding zero omits all signs and parentheses.
  - Put `+` inside `{:...}` (or call `formatSignedDelta(value, "${:,.0f}")`) rather than in `<prefix>`, because `<prefix>` emits literally on every value (`"+${:,.0f}"` produces `"+-$25"` on `-25`).
  - When `<prefix>` ends flush with a Unicode `Sc` currency symbol (optionally preceded by `[A-Z]{1,3}` after start or non-alphanumeric, e.g., `"US$"`): `-`, `+`, and `(` split before the currency prefix.
  - Keep the currency symbol directly adjacent to `{:...}`; any trailing character such as a space or invisible `\u2060` disables splitting (`"$\u2060{:,.1f}B"` renders `"$-18.1B"`).
  - Examples: `"${:,.1f}B"` -> `"-$18.1B"`, `"${:+,.0f}"` -> `"+$25"` / `"-$25"`, and `"${:(,.0f}"` -> `"($25)"`.
- **Grouping, precision, normalization & kind:**
  - `,` adds thousands separators; `.<prec>` accepts `0..=100` (disallowed on `d`). Omitted `.<prec>` on default/`f`/`%` emits normalized shortest decimals without trailing fractional zeros (not 6 decimals).
  - Non-zero finite values normalize to at most 15 significant decimal digits via half-away-from-zero before `%` exponent shifting and fixed-decimal rounding, matching Excel display parity (`0.7 + 0.1435 -> "84.4%"`, `0.1 + 0.2 -> "0.3"`, `1_234_567_890_123_456 -> "1,234,567,890,123,460"`).
  - `d` rounds half-away-from-zero to integer; `%` shifts the decimal exponent by `+2` and appends `%`, rejecting `value * 100` overflow (`INVALID_CHART` in charts, `INVALID_VALUE` in standalone helpers).
- **Standalone helpers (`"f10-engine"`, WASM-backed):** `formatNumber(value, format?)` (omitted format uses grouped 15-significant-digit normalized decimals) and `formatSignedDelta(value, format?)` (forces `+` on post-rounding positives). Throw `CONTROL_CHARACTER` on control chars and `INVALID_VALUE` (no `astPath`) on syntax/type/precision/overflow errors.

## 3. `exhibit` Composition Helper

- `exhibit({ title?, subtitle?, body, source?, gap?, headerGap?, bodySize?, id?, label?, ...BoxWrapperOptions })` lowers to a plain `StackSpec` or `BoxSpec` (no canonical `{ type: "exhibit" }` node).
- **`headerGap`:** Wraps `title` and `subtitle` in an inner `stack` only when `title`, `subtitle`, **and `headerGap`** are all defined; omitting `headerGap` places both directly in the outer `stack` separated by `gap`.
- **`bodySize`:** Defaults to `{ type: "flex", weight: 1 }` (takes a `SlotSizeSpec`, not `flex(1, node)`) so `chart` bodies receive bounded height. Pass `{ type: "auto" }` for intrinsic-height bodies (`table`) inside a vertically unbounded `stack` to avoid `UNBOUNDED_SIZE`.
- **Framing (`BoxWrapperOptions`):** Follows shared `BoxWrapperOptions` (`references/primitives-and-layout.md` Section 1); `exhibit()` defaults wrapper `align: "stretch"`, keeps `clip` explicit, and leaves wrapper `valign` omitted so `flex` bodies still receive remaining height.
