# Primitives and Layout Reference

Canonical `DocumentSpec` AST, `"f10-engine"` functional builders, shorthands, `BoxConstraints` boundedness rules, and Pass 1–4 contracts. All coordinates and lengths use top-left PostScript points (`1pt = 1/72in`).

## 1. Authoring Conventions & Shorthands

- `Maybe<T> = T | null | undefined | false`: Omitted automatically in builder child/item/page/column/header/row/cell/series/mark/inline arrays and optional single-node positions (`page`, `box`, `exhibit`). Other falsy values (such as `""` in inline arrays) are retained. Arrays that do **not** accept `Maybe`: `grid.columns`, `grid.rows`, `linearGradient.stops`, `metadata.keywords`, `theme.fonts[role]`, `theme.chart.series`, `appendFallbackFonts` `fallbacks[role]`, nested `.runs` inside raw `InlineSpec`, `series`/`marks` inside raw `ChartSpec` passed directly to `chart(spec)`, chart `categories`/`values`, `barSeries.values`, and `lineSeries.values` (`null` is a data gap).
- Canonical JSON unions use `{ type: "<camelCase>", ... }` across `PageEntrySpec`, `NodeSpec`, `InlineSpec`, `FillSpec`, `SlotSizeSpec`, `GridColumnTrackSpec`, `GridRowTrackSpec`, `ListMarkerSpec`, `TableBorderSpec`, `TableColumnWidthSpec`, `CellFillSpec`, `ChartSpec`, `ChartMarkSpec`, and `BandSpanSpec`. Zero-field tags carry no extra keys (`deny_unknown_fields`).
- Omitted container/slot defaults: `0pt` padding/gap/colGap/rowGap/radius/inset, no fill/stroke, `clip: false`, `opacity: 1.0`, `align`/`valign`/`justify: "start"`, `StrokeSideSpec.style: "solid"`, `FlexItemSpec.size: { type: "auto" }`, `GridItemSpec.colSpan`/`rowSpan: 1`; no `margin` property anywhere.

| Shorthand type    | Accepted forms                                                    | Canonical output                                                                                    |
| :---------------- | :---------------------------------------------------------------- | :-------------------------------------------------------------------------------------------------- |
| `EdgesInput`      | `n` \| `[v, h]` \| `[t, r, b, l]` \| `Partial<EdgesSpec>`         | `{ top, right, bottom, left }` (omitted partial sides -> `0`)                                       |
| `FillInput`       | `string` (color ref) \| `FillSpec`                                | `{ type: "solid", color }` or `{ type: "linearGradient", start, end, stops }`                       |
| `CellFillInput`   | `null` \| `string` \| `CellFillSpec`                              | `null` -> `{ type: "none" }` (TS builders only; never string-sniffs `"none"`)                       |
| `BoxStrokeInput`  | `{ weight, color, style? }` \| `{ top?, right?, bottom?, left? }` | 4-side `BoxStrokeSpec`; cannot mix uniform and per-side keys; `{}` / all-`undefined` -> `undefined` |
| `AxisLimitsInput` | `[min, max]` \| `{ min, max }`                                    | `{ min, max }` (`f64`-finite)                                                                       |

Helper constructors:

- `edges(input: EdgesInput): EdgesSpec`
- `solidFill(color: string): SolidFillSpec`
- `linearGradient({ start, end, stops }): LinearGradientFillSpec` — `start`/`end`: `{ x, y }` normalized `[0, 1] x [0, 1]` box coordinates (`start != end`); `stops`: `{ offset, color }[]` (`stops.length >= 2`, non-decreasing `offset` in `0..=1`).
- `noFill(): { readonly type: "none" }` — valid only for `CellFillSpec` (`table` cells), not `FillSpec`.
- `pt(value: number): { readonly type: "pt"; readonly value: number }` (`>= 0` in Pass 1), `fr(weight: number): { readonly type: "fr"; readonly weight: number }` (`> 0` in Pass 1), `autoTrack(): { readonly type: "auto" }` (valid for `GridRowTrackSpec` and `TableColumnWidthSpec`, not `GridColumnTrackSpec`).

## 2. Document & Page Shell

```ts
PAGE_SIZES = {
  "16:9": { width: 960, height: 540 },
  "4:5": { width: 540, height: 675 },
  A4: { width: 595.28, height: 841.89 },
  Letter: { width: 612, height: 792 },
}
pageSize(preset: PageSizePreset, orientation?: "portrait" | "landscape"): PageSizeSpec
```

- `pageSize(preset, orientation?)`: Omitting `orientation` returns native preset dimensions (`"16:9"` landscape; others portrait). `"landscape"` returns `{ width: max, height: min }`; `"portrait"` returns `{ width: min, height: max }`. Invalid arguments throw `INVALID_VALUE`.
- `document({ metadata?, defaultPageSize, themes, defaultTheme, pages }): DocumentSpec`
  - `metadata`: `{ title?, author?, subject?, keywords? }` (no wall-clock dates; control chars rejected; empty strings allowed).
  - `pages`: Non-empty after omitting `Maybe` (`null | undefined | false`) entries (`EMPTY_DOCUMENT` if empty).
  - `defaultPageSize`: `{ width, height }`, both `> 0`.
  - `defaultTheme`: Must exist in `themes` (`UNKNOWN_THEME`). Pass 1–2 validate all entries in `themes`, including unreferenced ones.
- `page(options?: PageOptions, root?: Maybe<NodeSpec>): PageSpec`
  - `options`: `{ id?, size?, fill?, pageNumber?, bookmark?, theme?, root? }`. Passing `root !== undefined` in both `options` and second arg throws `INVALID_VALUE` (checked before stripping `Maybe`). `page.theme` activates before resolving `page.fill` and `page.root`.
  - `id`: Unique across document (`DUPLICATE_PAGE_ID`), non-empty, no `#`, whitespace, or control chars (`INVALID_IDENTIFIER` / `CONTROL_CHARACTER`). Used by `#targetId` links (forward or backward), `pageRef(targetId)`, PDF `/Names /Dests` targets, and `PageSelector`.
  - `pageNumber`: Optional printed override string (non-empty, not whitespace-only, no control chars; spaces and `#` allowed; e.g. `"A-1"`, `"ii"`). Emits PDF `/PageLabels` when any emitted page's printed `pageNumber` differs from its 1-based emitted position.
  - `bookmark`: Optional PDF outline title (non-empty, not whitespace-only, no control chars; preserved verbatim). Emits flat physical-order `/Outlines` when set on any emitted page.
  - Full-bleed canvas (no `margin` field); `page.root` is measured at `page.size` with stretch semantics (unsized axes `Tight`, explicit `box`/`rule` cross axes `Loose`). Margins, headers, and footers compose via containers inside `root`.

## 3. BoxConstraints Boundedness Law

Every layout call passes `BoxConstraints { width, height }` where each axis is `Tight(pt)` (`min == max`), `Loose(pt)` (`0..=max`), or `Unbounded`. Violations emit `UNBOUNDED_SIZE` (Pass 3 hard error) and run error recovery so remaining diagnostics still collect.

| Boundedness requirement   | Primitives                                                                                                                                                                                         | Recovery on unbounded axis                                                                                                                                                                                                                                                                             |
| :------------------------ | :------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | :----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Both axes bounded         | `chart`, `layer`                                                                                                                                                                                   | Unbounded axis resolves to `0pt` (`chart` skips `render_chart`, suppressing `CHART_TOO_SMALL`/`CHART_LABEL_COLLISION`/chart `MISSING_GLYPH`; `layer` passes `Unbounded` only on the unbounded axis)                                                                                                    |
| Main / track axis bounded | `rule` (except direct cross-axis `rule` in `AutoCrossStretch`), `stack`/`row` (if any `flex` child or `justify != "start"`), `grid` (if any `fr` track on that axis), `table` (if any `fr` column) | `stack`/`row` treat `flex` as `auto` (`Unbounded`) with `justify: "start"`; `rule` recovers main axis to `0pt` (cross stays `weight`); `grid` recovers `fr` to `0pt` (child `OVERFLOW` still checked); `table` recovers `fr` to `0pt` (suppressing horizontal `OVERFLOW` only for cells spanning `fr`) |
| At least one axis bounded | `image`, `box({ aspect })` (only when `width`, `height`, and `maxWidth` are all omitted)                                                                                                           | `image` recovers to `0x0`; `box({ aspect })` drops `aspect` and resolves to intrinsic `padding + stroke + child` size                                                                                                                                                                                  |
| Works unbounded           | `text`, `list`, `box` (explicit or intrinsic), all-`auto` `stack`/`row` (`justify: "start"`), `pt`-column `grid` (with `pt`/`auto`/omitted `rows`), `pt`/`auto`-only `table`                       | —                                                                                                                                                                                                                                                                                                      |

`align` (horizontal) and `valign` (vertical) values: `"start" | "center" | "end" | "stretch"`. `text` accepts `align` only (`"start" | "center" | "end"`); `table` uses `"start" | "center" | "end"` for column/cell `align` and style/cell `valign`; `list` has neither (always `"start"`).

## 4. Layout Containers (5)

### `box(options?: BoxOptions, child?: Maybe<NodeSpec>): BoxSpec`

- Sizing & layout: `width`, `height`, `maxWidth`, `aspect` (`width / height`, `> 0`), `align`, `valign`, `padding`, `label`, `child` (cannot pass `child !== undefined` in both `options` and second arg).
- Surface: `fill`, `stroke`, `radius` (`>= 0`, clamped at paint time to `min(w, h) * 0.5`), `clip` (masks painted visuals to the outer border-box and clips PDF link annotation hit rects; never suppresses `OVERFLOW`), `opacity` (`0..=1`), `theme` (scoped lexical switch activating _before_ resolving `box.fill`, `box.stroke`, and `box.child`).
- `border-box` sizing: `width`/`height` includes `padding` + `stroke`. If `padding + stroke` exceeds explicit, `aspect`-derived, or parent `Tight`/`Loose` bounds (including `maxWidth`), emits `OVERFLOW` and clamps inner space to `0pt`.
- `box.align`/`valign: "stretch"` sends `Tight` only when the `box`'s own axis is resolved (explicit `width`/`height`/`aspect` or `Tight` parent) **and** the child is not explicitly sized on that axis (explicit `box` `width`/`height`/`aspect` and `rule` cross axes still receive `Loose`); under a `Loose` parent with no explicit size, `box` passes `Loose` to its child.
- `maxWidth` preserves `Tight` constraints (`Tight(bound)` -> `Tight(min(bound, maxWidth))`, not `Loose`); under `Loose` or `Unbounded`, it produces `Loose`.
- Pass 1 rejects `width` + `maxWidth`, and `width` + `height` + `aspect` (`INVALID_BOX_SIZING`).
- `aspect`: With explicit `width` or `height`, derives the other axis and emits `OVERFLOW` if exceeding the effective parent max (including `maxWidth` when combining `height` + `aspect` + `maxWidth`, even under an unbounded parent). With neither `width` nor `height` set: if **one** axis is bounded (`Tight` or `Loose`, including via `maxWidth`), derives the unbounded axis without `OVERFLOW`; if **both** axes are bounded (`Tight` or `Loose`, including `Tight` + `Loose`), fits the largest aspect-preserving rect inside `(max_w, max_h)` without `OVERFLOW` and lets the parent slot align the box; if both are unbounded, emits `UNBOUNDED_SIZE`.
- Strokes draw inside box bounds:
  - Uniform 4-side strokes paint one closed inset rounded-rect path (miter joins, limit `10`), falling back to solid-filling the entire outer rounded rect when `weight >= min(w, h)` (ignoring `dashed`/`dotted`).
  - Per-side strokes paint separate full `0..w` / `0..h` inward-offset (`weight / 2`) edge segments in `top -> right -> bottom -> left` order.
  - Partial or non-uniform `stroke` combined with `radius > 0` fails Pass 1 (`INVALID_BOX_STROKE`). Uniformity compares raw `ColorSpec` before token resolution (mixing a token and its equivalent hex literal counts as per-side). Note: passing `{ stroke: {} }` to `image()`/`chart()`/`exhibit()` still triggers box wrapping (`options.stroke !== undefined`) with `stroke` omitted.
- Paint order: `opacity -> fill -> optional rounded clip -> child -> pop clip -> stroke -> pop opacity`.
- Dash patterns (shared across `box`, `rule`, `table`, and `chart`): `"dashed" = [4w, 2w]`, `"dotted" = [w, 2w]`, butt caps (if `4w` or `2w` overflows `f32`, emission fails with `PDF_EMIT_FAILED`).
- Spacer & visual-leaf shorthands (childless `box`): `spacer({ width?, height?, label? })` (throws `INVALID_VALUE` if both `width` and `height` are omitted; `0` allowed), `vSpacer(height, label?)`, `hSpacer(width, label?)`. A childless `box` with `fill` or `stroke` acts as a visual leaf (accent bar, progress segment, scrim) whose Pass 3 `content_size` includes its resolved outer dimensions (preserving `insets` when `padding + stroke` overflows); unsized unpainted childless `box`es (such as `spring(1)`) keep `0x0` `content_size` (explicitly sized empty boxes / `spacer()` retain their explicit dimensions in `content_size`).

### `stack` & `row`

```ts
stack(children: readonly Maybe<FlexChildInput>[]): StackSpec
stack(options: StackOptions, children?: readonly Maybe<FlexChildInput>[]): StackSpec
row(children: readonly Maybe<FlexChildInput>[]): RowSpec
row(options: RowOptions, children?: readonly Maybe<FlexChildInput>[]): RowSpec
```

- `StackOptions`: `{ gap?, align?, justify?, label? }` (`align` = horizontal cross-axis).
- `RowOptions`: `{ gap?, valign?, justify?, label? }` (`valign` = vertical cross-axis).
- `justify`: `"start" | "center" | "end" | "space-between"`. Non-`"start"` on an unbounded main axis emits `UNBOUNDED_SIZE`. Under a `Loose` main axis, `stack`/`row` expand to fill `max` whenever any active `flex` child exists or `justify != "start"`. With `>= 2` children, `space-between` adds extra space on top of `gap`.
- Child slots (`FlexChildInput = NodeSpec | FlexItemSpec`): bare `NodeSpec` wraps as `autoSlot(node)`. Use `flex(weight, node)` (`weight > 0`) for proportional remaining space (each slot gets `0pt` if `auto + gap` already exceeds `max`), or `spring(weight = 1, label?)` for a flex empty `box`. `gap` inserts between every consecutive child slot — including `hRule`, `vSpacer`, and `spring()` — creating two `gap` intervals around a divider or spring in `stack({ gap })`.
- `row` `auto` children measure at unwrapped intrinsic `max_w` (respecting explicit `\n`, `box({ width })`, `box({ maxWidth })`, or `box({ height, aspect })`). The parent `row` emits horizontal `OVERFLOW` if wider than available space (symmetrically, `stack` `auto` children measure vertically `Unbounded`).
- Single-pass cross-axis stretch (`AutoCrossStretch`): under `Loose` or `Unbounded` cross constraints, `row` (`valign: "stretch"`), `grid` `auto` row (`valign: "stretch"`, whose items always measure vertically `Unbounded` even when the `grid` has bounded height), or `stack` (`align: "stretch"`) stretches unsized direct child `box`es (honoring `maxWidth` in `stack`; excluding `box({ aspect })`) and direct cross-axis `rule`s to the largest sibling cross extent without re-layout (clamped to `bound` under `Loose(bound)`; `box.valign`/`box.align` offsets the inner child). When the cross axis is `Unbounded` (for example an `auto`-height `row` inside a `stack`, or a `grid` `auto` row), internal vertical `flex`/`chart` still emits `UNBOUNDED_SIZE` — under a `Loose` cross bound, children receive `Loose(bound)` and do not.

### `grid(options: GridOptions, children?: readonly Maybe<GridChildInput>[]): GridSpec`

- `GridOptions`: `{ cols?, columns?, rows?, gap?, colGap?, rowGap?, align?, valign?, label? }`.
  - Pass `cols` (`1..=10_000` integer -> equal `fr(1)` tracks; invalid/out-of-range throws `INVALID_VALUE`) XOR `columns` (`GridColumnTrackSpec[]`: `pt | fr`; no `auto` column tracks; `[]` fails Pass 1 with `INVALID_GRID`). Both or neither throws `INVALID_GRID`.
  - `cols` and `gap` are TS-builder-only shorthands; canonical `GridSpec` JSON uses `columns`, `colGap`, and `rowGap` (no per-item `align`/`valign`).
  - `rows`: Optional `GridRowTrackSpec[]` (`pt | fr | auto`). When omitted, implicit `auto` rows solve sparsely via `BTreeMap` (`row_idx * rowGap` still applies above pinned rows). Explicit `rows: []` fails Pass 1 (`INVALID_GRID`).
  - `colGap` / `rowGap` override `gap` individually.
- Child slots (`GridChildInput = NodeSpec | GridItemSpec`): bare `NodeSpec` wraps as `{ node }`. `gridItem({ col?, row?, colSpan?, rowSpan? }, node): GridItemSpec` — 0-based `u32` `col`/`row`, `colSpan >= 1`, `rowSpan >= 1` (`0` fails Pass 1 with `INVALID_VALUE`).
- Pass 1 placement rules (`INVALID_GRID`):
  - No partial pins (`col` without `row`, or `row` without `col`).
  - All-pinned XOR all-auto across children.
  - All-auto mode requires `rowSpan == 1` (row-major wrapping before placement; no dense hole-filling).
  - `rowSpan > 1` may not cross `auto` rows (including any pinned `rowSpan > 1` when `rows` is omitted; if explicit `rows` is present and `row >= rows.length`, Pass 3 emits `GRID_OUT_OF_BOUNDS`).
- Pass 3 placement errors (attributed to the offending child node, not the `grid`): items past `columns` or explicit `rows` emit `GRID_OUT_OF_BOUNDS` (checked first, recovering at `(0, 0)`); overlapping claims emit `GRID_COLLISION` (one per colliding item).
- Column tracks (`pt -> fr`), explicit row tracks (`auto -> pt/fr`), and implicit `grid` rows with `rowGap == 0` resolve with cumulative `f64` edge quantization (`cell = end - start`) so `gap: 0` cells meet without seam drift.

### `layer`

```ts
layer(children: readonly Maybe<LayerChildInput>[]): LayerSpec
layer(options: LayerOptions, children?: readonly Maybe<LayerChildInput>[]): LayerSpec
layerItem({ align?, valign?, inset? }, node): LayerItemSpec
```

- `LayerOptions`: `{ label? }`. Child slots (`LayerChildInput = NodeSpec | LayerItemInput`) accept bare `NodeSpec`, `layerItem(...)`, or plain `{ node, align?, valign?, inset? }` with `EdgesInput` shorthand.
- Bounded-only Z-stack (requires bounded parent on both axes; fills `(max_w, max_h)` under `Tight` or `Loose`).
- Children paint back-to-front in source order inside their `inset` slot (`EdgesInput`), positioned by per-item `align`/`valign`.
- Inset sums exceeding `layer` bounds emit `OVERFLOW` attributed to `layer` with `(children[i].inset)`, clamping the child slot to `0pt` at origin `(inset.left, inset.top)`.

## 5. Leaves (`text`, `list`, `image`, `rule`)

See `references/tables-and-charts.md` for `table`, `chart`, and `exhibit`.

### `text(textStyle: string, runs: InlinesInput, options?: TextOptions): TextSpec`

- `options`: `{ color?, align?: TextAlign, label? }`. Under `Unbounded` width, `align` aligns lines within `shaped.width`; under `Loose(max_w)`, within `min(shaped.width, max_w)` (a `Tight` width is required to center/end-align across a wider container). `start`/`end` flip for RTL paragraphs. Whitespace is preserved with normal word wrapping (unbreakable words emit horizontal `OVERFLOW`).
- `InlineInput = string | InlineSpec`; `InlinesInput = InlineInput | readonly Maybe<InlineInput>[]`.
- Paragraph `leading` comes from `textStyle` in `pt` and stays uniform across lines (`sup` uses `0.65x` size and `-0.35 * size` baseline shift relative to the run's base `size`, including any `span({ size })`, without expanding line boxes).

Inline builders (9 variants):

| Builder                         | Canonical `InlineSpec`          | Constraints & notes                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                         |
| :------------------------------ | :------------------------------ | :---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `textRun(s)` (or bare `string`) | `{ type: "text", text }`        | `\n` permitted; other control chars (incl. `\r`, `\t`) rejected                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                             |
| `strong(runs)`                  | `{ type: "strong", runs }`      | Reads lexical `textStyle`: replaces weight with `strongWeight` if set (else `Math.max(current.weight, 700)`); overrides color with `strongColor` if set                                                                                                                                                                                                                                                                                                                                                                                                                                                     |
| `emph(runs)`                    | `{ type: "emph", runs }`        | Sets `italic: true` (does not toggle when nested; use `span({ italic: false }, ...)`)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                       |
| `sup(runs)`                     | `{ type: "sup", runs }`         | Cannot nest `sup` inside `sup` (`NESTED_INLINE`)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                            |
| `link(href, runs)`              | `{ type: "link", href, runs }`  | Cannot nest `link` inside `link` (`NESTED_INLINE`). Applies lexical `linkColor` and `linkUnderline`. External `http://`, `https://` (no `@` userinfo), `mailto:` (single `local@domain`, no `#` in address before `?`) — ASCII case-insensitive schemes, no whitespace/control chars — or internal `#<Page.id>` (`INVALID_LINK_URL` / `UNKNOWN_PAGE_REF`). Empty, newline-only (`\n`), hanging wrap-trailing whitespace trimmed to `0` width, fully clipped, or `emitDebugPdf`-excluded internal links emit no PDF annotations (non-empty unwrapped whitespace such as `"   "` or `"\u00A0"` emits `/Link`) |
| `span(style, runs)`             | `{ type: "span", style, runs }` | `SpanStyleSpec`: `{ textStyle?, fontRole?, size?, weight?, italic?, letterSpacing?, color?, tnum? }` (no `leading`/`align`/`strongWeight`/`strongColor`/`linkColor`/`linkUnderline`). `style.textStyle` rebases the 7 inline axes and lexical `strong`/`link` context while keeping enclosing paragraph `leading`, outer `sup`, and outer `link` underline/target; explicit `style` fields override on top                                                                                                                                                                                                  |
| `pageNumber()`                  | `{ type: "pageNumber" }`        | Resolves statically to page's printed `pageNumber` string                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                   |
| `totalPages()`                  | `{ type: "totalPages" }`        | Resolves statically to physical page count                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                  |
| `pageRef(targetId)`             | `{ type: "pageRef", targetId }` | Targets `Page.id` (no `#`; `INVALID_IDENTIFIER` on malformed syntax); resolves to target page's printed `pageNumber` (`UNKNOWN_PAGE_REF` if missing)                                                                                                                                                                                                                                                                                                                                                                                                                                                        |

### `list(options: ListOptions, items?: readonly Maybe<ListItemInput>[]): ListSpec`

- `options`: `{ textStyle, color?, marker, markerColor?, markerTextStyle?, indent, subIndent, itemGap?, label?, items? }`. Cannot pass `items !== undefined` in both `options` and second arg.
- Marker builders:
  - `discMarker(size)` (`size > 0`, diameter in `pt`, vector circle)
  - `squareMarker(size)` (`size > 0`, vector square)
  - `dashMarker(width, thickness)` (both `> 0`, vector bar)
  - `numberMarker(options?: NumberMarkerOptions)` — `{ start?, suffix? }` (optional arg; defaults `start: 1`, `suffix: "."`; `start >= 1`, `suffix` may be `""`, no control chars; restarts at `start` per sibling group)
- Color precedence (for both vector and `number` markers): `markerColor > markerTextStyle.color > color > textStyle.color`. `markerTextStyle` is validated eagerly even for vector markers.
- `ListItemInput`: `InlinesInput | { runs: InlinesInput, children? }` (or `listItem(runs, children?)`).
- Geometry: Marker flush-left at `x = depth * subIndent`; wrapped body at `x = depth * subIndent + indent`. `itemGap` inserts between every consecutive DFS pre-order item (including across nesting boundaries). Vector markers center on `cap_height_pt / 2` above `first_baseline` (`OS/2` `sCapHeight` fallback `0.70 * size`); `number` markers align on `first_baseline`. Empty-run items occupy height `leading`. Empty `items: []` has `content_size` `0x0` (outer `size` is `0x0` under `Loose`/`Unbounded`, or preserves `Tight` bounds). Markers wider than `indent` emit one worst-case horizontal `OVERFLOW` (`(marker exceeds indent)`) even under unbounded width, in addition to any outer horizontal `OVERFLOW`.

### `image(key: string, options?: ImageOptions): ImageSpec | BoxSpec`

- Overload: `image(key, options?: ImageLeafOptions): ImageSpec` when no `BoxWrapperOptions` are supplied.
- `key`: Non-empty, not whitespace-only asset key matching `ImageAssets` / `BuiltDocument.assets` (no control chars).
- `fit`: `"contain"` (default) | `"cover"` | `"fill"`.
- Sizing: `Tight x Tight` fills slot so `fit` activates (`"cover"` clips without `OVERFLOW`). `Loose x Loose` aspect-fits (scaling up as well as down). Mixed `Tight` + `Loose` clamps without `OVERFLOW` (activating `fit` when clamped). Single bounded axis derives the other from decoded natural aspect. Both axes unbounded emits `UNBOUNDED_SIZE`.
- Passing any `BoxWrapperOptions` (`width`, `height`, `maxWidth`, `aspect`, `padding`, `fill`, `stroke`, `radius`, `clip`, `opacity`, `align`, `valign`, `theme`) returns a wrapping `BoxSpec` (with `label` placed on the wrapper). Unlike `chart()` and `exhibit()`, `image()` auto-sets `clip: true` when `radius > 0` and `clip` is omitted. Wrapper `align`/`valign` are **not** defaulted to `"stretch"` — alongside explicit `{ width, height }`, `align: "stretch", valign: "stretch"` gives `Tight x Tight` bounds so `fit: "cover"` / `"fill"` always activate (single-axis stretch yields `Tight x Loose`, activating `fit` only when the derived axis clamps).

### `rule` / `hRule` / `vRule`

```ts
rule(direction: "horizontal" | "vertical", { weight, color, style?, label? }): RuleSpec
hRule(options: RuleOptions): RuleSpec
vRule(options: RuleOptions): RuleSpec
```

- `weight > 0`; `style`: `"solid"` (default) | `"dashed"` | `"dotted"`.
- Fills its bounded main axis (`UNBOUNDED_SIZE` if unbounded, except direct cross-axis `rule`s under `AutoCrossStretch`). Cross axis equals `weight` (emits cross-axis `OVERFLOW` if `weight > max_cross`). Wrap in `box({ width })` or `box({ height })` for fixed-length rules.

## 6. Pass 1 Numeric & Hygiene Rules

- Precision & types: Finite numbers (`-0` normalized to `+0`). `f64`: chart `values` / step values / range bounds / XY coordinates & sizes (dense `f64` for `timelineBars.values[*]`, `stackedTimelineBars.series[*].values[*]`, `groupedBars.series[*].values[*]`, `varianceBridge.steps[*].value`, `horizontalBars.values[*]`, `groupedHorizontalBars.series[*].values[*]`, `stackedHorizontalBars.series[*].values[*]`, `footballField.ranges[*].{low,high,midpoint}`, `scatter.series[*].points[*].{x,y}`, `bubble.series[*].points[*].{x,y,size}`, and `bubble.sizeMax`; `f64 | null` for `multiScenarioLines.series[*].values[*]` and `lineOverlay.values[*]`), `yLim.{min,max}`, `xLim.{min,max}`, `lineOverlay.axis.yLim.{min,max}` (when `axis.type === "secondary"`), categorical mark `value` (`referenceLine`, `pointMarker`, `callout`), `band.span.{start,end}` (when `span.type === "value"`), `growthArrow.{startValue,endValue}`, and XY mark `value` (`referenceLine`), `{x,y}` (`pointMarker`, `callout`), and `span.{start,end}` (`band`). `u16` (`1..=1000`): font `weight` and `strongWeight` (`0` or `1001..=65535` -> `INVALID_VALUE`; negative/fractional/`> 65535` -> `INVALID_JSON`; `flex`/`fr`/`stroke`/`border`/`rule` `weight` are `f32`). `u32`: `col`, `row`, `forecastStart`, `highlightIndex`, `categoryLine.categoryIndex`, `band.span.startIndex`, `band.span.endIndex`, `pointMarker.categoryIndex`, `growthArrow.startIndex`, `growthArrow.endIndex`, `growthArrow.startSeriesIndex`, `growthArrow.endSeriesIndex`, `callout.categoryIndex` (`>= 0`); `colSpan`, `rowSpan`, `list` number marker `start`, `legendNcol` (`>= 1`; `0` -> `INVALID_VALUE`). Negative, fractional, or `> 4_294_967_295` (`u32::MAX`) values on any `u32` field fail serde with `INVALID_JSON` (JS values overflowing `f32` throw `INVALID_VALUE` in TS builders / `serializeDocumentSpec` first). All other numeric fields (including `band.opacity` and `bubble.fillOpacity`) are finite `f32` (`letterSpacing` may be negative).
- Bounds: `>= 0`: `padding`, `cellPadding`, `headerPadding`, `gap`, `colGap`, `rowGap`, `radius`, `inset`, `pt`, `indent`, `subIndent`, `itemGap`, double-border `gap`, `width`/`height`/`maxWidth`. `> 0`: page `width`/`height`, `flex` weight, `fr` weight, `aspect`, stroke/border/rule `weight`, font `size`, `leading`, vector list marker dimensions, chart theme `compactThresholds`/`minPlotSize`/`typography` sizes. `0..=1`: `opacity` and gradient coords/offsets.
- Control characters (`U+0000..=U+001F` incl. `\r`/`\t`, `U+007F`, `U+0080..=U+009F`): Rejected before format checks everywhere (`CONTROL_CHARACTER`). `\n` is permitted strictly in inline `{ type: "text", text }` runs (`text`, `list` items, `table` cells), never in metadata, IDs, `label` fields, URLs, `bookmark`, `pageNumber`, `list` `marker.suffix`, chart strings/`valueFmt`, or asset keys.
- Blank strings: `bookmark` and chart strings reject empty/whitespace-only with `INVALID_VALUE`; `valueFmt` rejects with `INVALID_CHART`; `theme.colors[*]` hex values reject with `INVALID_COLOR`; `link.href` rejects with `INVALID_LINK_URL`; `page.id`, `page.pageNumber`, `node.label`, `image.key`, font family names (`theme.fonts[*][*]`), theme/token/style IDs & refs, and `pageRef.targetId` reject with `INVALID_IDENTIFIER`; `metadata.*`, `list` `marker.suffix`, and inline text runs allow empty/whitespace-only. Node arena max capacity is `2^32` (`NODE_CAPACITY_EXCEEDED`).
