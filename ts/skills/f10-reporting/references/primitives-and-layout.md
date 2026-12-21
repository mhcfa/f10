# Primitives and Layout Reference

Canonical `DocumentSpec` AST, `"f10-engine"` builders, shorthands, `BoxConstraints` boundedness rules, and Pass 1 numeric and string contracts. All coordinates and lengths use top-left PostScript points (`1pt = 1/72in`).

## 1. Authoring Conventions & Shorthands

### `Maybe<T>` Compaction

`Maybe<T> = T | null | undefined | false` omits falsy placeholders in TS builders while keeping other falsy values such as `""` in inline arrays:

- Compacts builder arrays: `document.pages`, container `children` (`stack`, `row`, `grid`, `layer`), `diagram.connectors`, `bus.branches`, single-or-array `edge.labels`/`bus.labels`/`busBranch.labels`, `list.items`, `listItem.children`, `table` `columns`/`headers`/`rows`/`cells`, inline `runs`, and chart preset `series`/`steps`/`ranges`/`slices`/`marks`, plus `treemap.items`, `treemapGroup.items`, `groupedTreemap.groups`, `sankey.stages`, `sankeyStage.nodes`, and `sankey.links`.
- Compacts optional single-node slots: `page.root`, `box.child`, and `exhibit.{title,subtitle,source}`. Required single-node slots (`diagram.child`, `connectorLabel.node`) accept a `NodeSpec` directly and do not compact falsy values.
- Does not compact (exact entries required): `grid.columns`, `grid.rows`, `linearGradient.stops`, `metadata.keywords`, `theme.fonts[role]`, `theme.chart.series`, `appendFallbackFonts` `fallbacks[role]`, nested `.runs` inside raw `InlineSpec`, raw `ChartSpec` arrays (`series`, `steps`, `ranges`, `slices`, `items`, `groups`, `stages`, `nodes`, `links`, `marks`) passed to `chart(spec)`, chart `categories`/`values`, `barSeries.values`, `areaSeries.values`, `scatterSeries.points`, `bubbleSeries.points`, and sparse `lineSeries.values`/`lineOverlay.values` (`null` marks a data gap).

### Canonical JSON Unions & Defaults

- Use `{ type: "<camelCase>", ... }` across all 20 tagged unions: `PageEntrySpec`, `NodeSpec`, `InlineSpec`, `FillSpec`, `SlotSizeSpec`, `GridColumnTrackSpec`, `GridRowTrackSpec`, `ListMarkerSpec`, `TableBorderSpec`, `TableColumnWidthSpec`, `CellFillSpec`, `ChartSpec`, `ChartMarkSpec`, `BandSpanSpec`, `LineOverlayAxisSpec`, `XyChartMarkSpec`, `XyBandSpanSpec`, `ConnectorSpec`, `EdgeRouteSpec`, and `ElbowBendSpec`.
- Omit extra keys on zero-field tags (`deny_unknown_fields`).
- Default omitted fields:
  - Container & surface defaults: `0pt` `padding`/`gap`/`colGap`/`rowGap`/`radius`/`inset`, no fill or stroke, `clip: false`, `opacity: 1.0`, `align`/`valign`/`justify: "start"`, `StrokeSideSpec.style: "solid"`, `FlexItemSpec.size: { type: "auto" }`, and `GridItemSpec.colSpan`/`rowSpan: 1`. No primitive accepts `margin`.
  - Arrow & connector defaults: `RuleSpec`/`EdgeConnectorSpec`/`BusConnectorSpec` `{startArrow,endArrow}: "none"`, `EdgeConnectorSpec.route: { type: "straight" }`, `ElbowBendSpec: { type: "ratio", value: 0.5 }`, `PortSpec.at: 0.5` (except opposite-side `edge` automatic overlap projection), and `ConnectorLabelSpec.at: 0.5`. TS `connectorLabel` lowers `offset?: Partial<OffsetSpec>` to canonical `{ x, y }` with `0` defaults.

### Shorthands & Constructors

| Shorthand         | Accepted forms                                                    | Canonical output                              |
| :---------------- | :---------------------------------------------------------------- | :-------------------------------------------- |
| `EdgesInput`      | `n` \| `[v, h]` \| `[t, r, b, l]` \| `Partial<EdgesSpec>`         | `{ top, right, bottom, left }` (unset -> `0`) |
| `FillInput`       | `string` \| `FillSpec`                                            | `solid` or `linearGradient` `FillSpec`        |
| `CellFillInput`   | `null` \| `string` \| `CellFillSpec`                              | `null` -> `{ type: "none" }` (TS only)        |
| `BoxStrokeInput`  | `{ weight, color, style? }` \| `{ top?, right?, bottom?, left? }` | 4-side `BoxStrokeSpec`                        |
| `AxisLimitsInput` | `[min, max]` \| `{ min, max }`                                    | `{ min, max }` (`f64`-finite)                 |

- `CellFillInput`: Never pass `"none"` for a transparent fill (`"none"` resolves as a color token). Pass `null` or `noFill()` in TS builders, or `{ type: "none" }` in raw JSON.
- `BoxStrokeInput`: Rejects mixed uniform and per-side keys, unknown own keys, or `undefined`-valued uniform keys upfront with `F10Error("INVALID_BOX_STROKE")`. `{}` or all-`undefined` per-side keys omit `stroke`.
- `edges(input: EdgesInput): EdgesSpec`: Normalizes scalar, 2-tuple, 4-tuple, or partial edges (partial edge objects reject unknown own keys upfront with `INVALID_VALUE`).
- `solidFill(color: string): SolidFillSpec`: Builds a solid fill from a color token or hex literal.
- `linearGradient({ start, end, stops }): LinearGradientFillSpec`: Uses `{ x, y }` points in `[0, 1] x [0, 1]` (`start != end`) and `stops: { offset, color }[]` (`stops.length >= 2`, non-decreasing offsets in `0..=1`).
- `noFill(): { readonly type: "none" }`: Valid only for `CellFillSpec` on `table` cells, never for `FillSpec`.
- Track constructors: `pt(value)` (`>= 0`), `fr(weight)` (`> 0`), and `autoTrack()` (valid for `GridRowTrackSpec` and `TableColumnWidthSpec`, not `GridColumnTrackSpec`).

### Node Identity (`NodeSpec.id`)

- Attach optional `id?: string` on any of the 12 canonical node specs, `spacer()`, or `exhibit()` to expose addressable node targets in `CompiledDocument.targets()`. Attach optional `id?: string` on inline `span()` inside `text` (including `diagram` connector labels), `list` items, and `table` cells to expose addressable prose targets (`PageTargets.spans`) without splitting shaping runs or changing emitted PDF/PPTX bytes.
- Follow `Page.id` identifier syntax: require a non-empty string with no `#`, whitespace, or control characters (`INVALID_IDENTIFIER` / `CONTROL_CHARACTER`). `NodeSpec.id`, inline `span.id`, `Page.id`, and `box.anchor` occupy separate namespaces.
- Keep `id` unique within each page: reusing an `id` on another page is valid, while duplicating a node `id` on the same page (including inside `diagram` connector-label subtrees) fails Pass 1 with `DUPLICATE_NODE_ID` at `<astPath>.id`, and duplicating a `span.id` on the same page fails Pass 1 with `DUPLICATE_SPAN_ID` at `<astPath>.id`.
- Distinguish `id` from `label` and `box.anchor`: `label` is non-unique diagnostic text and `box.anchor` scopes to its enclosing `diagram`. Setting `id` on an unpainted single-child `box` keeps it visible under `wrappers: "collapsed"` in `toMarkdown("layout")` and `emitDebugPdf()`.
- When calling `chart()`, `image()`, or `exhibit()`:
  - Pass `{ id }` without `BoxWrapperOptions` to attach `id` directly to the returned leaf or stack.
  - Combine `{ id }` with `BoxWrapperOptions` to place `id` on the outer `BoxSpec`; wrap manually (`box({ height }, chart(spec, { id }))`) to keep `id` on the inner chart for `targets()` sub-target discovery.
- Pass strings only: TS node builders validate `typeof id === "string"` upfront and throw `F10Error("INVALID_VALUE")` at `astPath: "id"` for non-string values.

## 2. Document & Page Shell

```ts
PAGE_SIZES = {
  "16:9": { width: 960, height: 540 },
  "4:5": { width: 540, height: 675 },
  A4: { width: 595.28, height: 841.89 },
  Letter: { width: 612, height: 792 },
};
pageSize(preset: PageSizePreset, orientation?: "portrait" | "landscape"): PageSizeSpec;
```

- `pageSize(preset, orientation?)`: Omitting `orientation` returns native preset dimensions (`"16:9"` landscape, others portrait). Pass `"landscape"` (`{ width: max, height: min }`) or `"portrait"` (`{ width: min, height: max }`); invalid values throw `INVALID_VALUE`.
- `document({ metadata?, defaultPageSize, themes, defaultTheme, pages }): DocumentSpec`:
  - `metadata`: `{ title?, author?, subject?, keywords? }` with no wall-clock dates. Pass 1 checks control characters first on every string, normalizes empty or whitespace-only `title`/`author`/`subject` to absent, drops empty or whitespace-only `keywords` entries, and preserves non-blank strings verbatim.
  - `pages`: Must remain non-empty after `Maybe` compaction (`EMPTY_DOCUMENT` if empty).
  - `defaultPageSize`: Requires `{ width, height }` with both `> 0`.
  - `defaultTheme`: Must exist in `themes` (`UNKNOWN_THEME`). Pass 1–2 validate all `themes` entries, including unreferenced themes.
- `page(options?: PageOptions, root?: Maybe<NodeSpec>): PageSpec`:
  - `options`: `{ id?, size?, fill?, pageNumber?, bookmark?, theme?, root? }`. Setting `root !== undefined` in both `options` and the second argument throws `INVALID_VALUE` before `Maybe` compaction.
  - `theme`: Activates before resolving `page.fill` and `page.root`.
  - `id`: Unique across the document (`DUPLICATE_PAGE_ID`), non-empty, and free of `#`, whitespace, and control chars (`INVALID_IDENTIFIER` / `CONTROL_CHARACTER`). Used by `#targetId` links, `pageRef(targetId)`, PDF `/Names /Dests`, and `PageSelector`.
  - `pageNumber`: Optional printed override string (non-blank, no control chars; spaces and `#` allowed, e.g. `"A-1"`, `"ii"`). Emits PDF `/PageLabels` when any emitted page's printed number differs from its 1-based position.
  - `bookmark`: Optional PDF outline title (non-blank, no control chars, preserved verbatim). Emits flat physical-order `/Outlines` when set on any emitted page.
  - Canvas model: Full-bleed with no `margin` field. `page.root` measures at `page.size` with stretch semantics (unsized axes `Tight`, explicit `box`/`rule` cross axes `Loose`); build margins, headers, and footers inside `root`.

## 3. `BoxConstraints` Boundedness Law

Every layout call passes horizontal and vertical constraints of `Tight(pt)` (`min == max`), `Loose(pt)` (`0..=max`), or `Unbounded`. Violating a requirement emits `UNBOUNDED_SIZE` (Pass 3 hard error) and recovers so remaining diagnostics still collect:

- Both axes must be bounded: `chart`, `layer`.
  - Recovery: Unbounded axes resolve to `0pt`. `chart` skips body rendering (suppressing `CHART_TOO_SMALL`, `CHART_LABEL_COLLISION`, and chart `MISSING_GLYPH`); `layer` passes `Unbounded` only on the unbounded axis.
- Main or track axis must be bounded: `rule` (except a direct cross-axis `rule` under single-pass cross-axis stretch), `stack`/`row` with any `flex` child or `justify != "start"`, `grid` with any `fr` track on that axis, and `table` with any `fr` column.
  - Recovery: `stack`/`row` treat `flex` as `auto` (`Unbounded`) with `justify: "start"`; `rule` sets main axis to `0pt` (cross stays `max(weight, arrowWidth)`); `grid` sets `fr` tracks to `0pt` while checking child `OVERFLOW`; `table` sets `fr` columns to `0pt` and suppresses horizontal `OVERFLOW` only for cells spanning `fr`.
- At least one axis must be bounded: `image`, and `box({ aspect })` when `width`, `height`, and `maxWidth` are all omitted.
  - Recovery: `image` resolves to `0x0`; `box({ aspect })` drops `aspect` and resolves to intrinsic padding, stroke, and child size.
- Works unbounded on both axes: `text`, `list`, explicit or intrinsic `box`, `diagram` (pass-through inheriting `child`'s boundedness requirements; connector labels measure `Unbounded x Unbounded` unless wrapped in an explicitly sized `box({ width | maxWidth | height })`), all-`auto` `stack`/`row` with `justify: "start"`, `pt`-column `grid` (with `pt`/`auto`/omitted `rows`), and `pt`/`auto`-only `table`.
- Alignment enums: Containers accept `"start" | "center" | "end" | "stretch"` for `align` (horizontal) and `valign` (vertical). `text` accepts `align` only (`"start" | "center" | "end"`), `table` uses `"start" | "center" | "end"` for column/cell `align` and style/cell `valign`, and `list` accepts neither (always `"start"`).

## 4. Layout Containers (6)

### `box(options?: BoxOptions, child?: Maybe<NodeSpec>): BoxSpec`

- Sizing & layout options: `id`, `width`, `height`, `maxWidth`, `aspect` (`width / height`, `> 0`), `align`, `valign`, `padding`, `label`, `anchor`, and `child` (cannot set `child !== undefined` in both `options` and the second arg).
- `anchor`: Uses `Page.id` identifier syntax (`INVALID_IDENTIFIER` if blank or containing `#`, whitespace, or control chars). Must be unique per enclosing `diagram` (`DUPLICATE_ANCHOR`), is forbidden inside connector label subtrees (`INVALID_DIAGRAM`), and keeps unpainted single-child `box`es visible under `wrappers: "collapsed"`.
- Surface & scoping options: `fill`, `stroke`, `radius` (`>= 0`, clamped at paint time to `min(w, h) * 0.5`), `clip`, `opacity` (`0..=1`), and `theme` (activates before `box.fill`, `box.stroke`, and `box.child`).
- Border-box sizing: `width`/`height` include `padding` and `stroke`. When `padding + stroke` exceeds explicit, `aspect`-derived, or parent bounds (including `maxWidth`), `box` emits `OVERFLOW` and clamps inner space to `0pt`.
- Stretch & `maxWidth`: `align`/`valign: "stretch"` sends `Tight` only when the box's own axis is resolved and the child is unsized on that axis (under a `Loose` parent with no explicit size, `box` passes `Loose`). `maxWidth` caps `Tight` bounds while keeping them `Tight`, and produces `Loose` under `Loose` or `Unbounded`.
- Sizing conflicts: Pass 1 rejects `width` + `maxWidth` and `width` + `height` + `aspect` (`INVALID_BOX_SIZING`).
- `aspect` resolution:
  - With explicit `width` or `height`: Derives the other axis and emits `OVERFLOW` if exceeding the effective parent max (including `maxWidth` under `height` + `aspect` + `maxWidth`).
  - Without `width` or `height`: One bounded axis (including via `maxWidth`) derives the other without `OVERFLOW`; two bounded axes fit the largest aspect-preserving rect without `OVERFLOW`; two unbounded axes emit `UNBOUNDED_SIZE`.
- Strokes (drawn inside box bounds):
  - Uniform 4-side strokes paint one closed inset rounded-rect path (miter limit `10`), solid-filling the outer rounded rect when `weight >= min(w, h)` (ignoring dash style).
  - Per-side strokes paint separate inward-offset (`weight / 2`) edge segments in `top -> right -> bottom -> left` order.
  - Partial or non-uniform `stroke` with `radius > 0` fails Pass 1 (`INVALID_BOX_STROKE`). Uniformity compares raw color refs before token resolution, so mixing a token and its hex literal counts as per-side.
  - Passing `{ stroke: {} }` to `image()`, `chart()`, or `exhibit()` still triggers box wrapping (`options.stroke !== undefined`) with `stroke` omitted.
- Paint order & dashes: Paints `opacity -> fill -> optional rounded clip -> child -> pop clip -> stroke -> pop opacity`. Shared dash patterns (`box`, `rule`, `table`, `chart`, `diagram`) use `"dashed" = [4w, 2w]` and `"dotted" = [w, 2w]` with butt caps (overflowing `f32` fails with `PDF_EMIT_FAILED`).
- Visual-leaf and spacer shorthands:
  - `spacer({ id?, width?, height?, label? })`, `vSpacer(height, label?)`, and `hSpacer(width, label?)` build childless `box`es (`0` allowed; omitting both `width` and `height` throws `INVALID_VALUE`).
  - Childless `box`es with `fill` or `stroke` act as visual leaves counted as occupied in layout slack (`references/diagnostics-and-cli.md`).

### `stack` & `row`

```ts
stack(children: readonly Maybe<FlexChildInput>[]): StackSpec;
stack(options: StackOptions, children?: readonly Maybe<FlexChildInput>[]): StackSpec;
row(children: readonly Maybe<FlexChildInput>[]): RowSpec;
row(options: RowOptions, children?: readonly Maybe<FlexChildInput>[]): RowSpec;
```

- Options: `StackOptions` takes `{ id?, gap?, align?, justify?, label? }` (`align` = horizontal cross-axis); `RowOptions` takes `{ id?, gap?, valign?, justify?, label? }` (`valign` = vertical cross-axis).
- `justify`: `"start" | "center" | "end" | "space-between"`. Non-`"start"` on an unbounded main axis emits `UNBOUNDED_SIZE`. Under a `Loose` main axis, `stack`/`row` fill the bound when any `flex` child or non-`"start"` `justify` exists; with `>= 2` children, `space-between` adds space on top of `gap`.
- Child slots (`FlexChildInput = NodeSpec | FlexItemSpec`): Bare nodes wrap via `autoSlot(node)`. Use `flex(weight, node)` (`weight > 0`) for remaining space (`0pt` if `auto + gap` fills the bound) or `spring(weight = 1, label?)` for a flex empty `box`.
- `gap` & `auto` sizing: `gap` inserts between every consecutive child slot, including `hRule`, `vSpacer`, and `spring()`. `auto` children measure unbounded on the main axis (emitting horizontal `OVERFLOW` in `row` if wider than available space).
- Mixed-size text `valign`: When pairing a title with smaller side metadata in `row`, place any kicker above the `row` and use `valign: "center"`. `valign: "end"` aligns line-box bottoms rather than baselines, dropping smaller text below the larger title.
- Single-pass cross-axis stretch:
  - Under `Loose` or `Unbounded` cross constraints, `row({ valign: "stretch" })`, `grid` `auto` rows (`valign: "stretch"`), and `stack({ align: "stretch" })` stretch unsized direct child `box`es (honoring `maxWidth` in `stack`, excluding `box({ aspect })`) and direct cross-axis `rule`s to the largest sibling cross extent without re-layout (clamped under `Loose`).
  - When the cross axis is `Unbounded` (for example an `auto`-height `row` inside `stack`, or a `grid` `auto` row), internal vertical `flex` or `chart` inside a stretched child still emits `UNBOUNDED_SIZE`.

### `grid(options: GridOptions, children?: readonly Maybe<GridChildInput>[]): GridSpec`

- `GridOptions`: `{ id?, cols?, columns?, rows?, gap?, colGap?, rowGap?, align?, valign?, label? }`.
- Columns: Pass `cols` (`1..=10_000` integer -> equal `fr(1)` tracks; invalid throws `INVALID_VALUE`) XOR `columns` (`pt | fr` array; no `auto` columns; `[]` fails Pass 1 with `INVALID_GRID`). Both or neither throws `INVALID_GRID`.
- Canonical JSON fields: `cols` and `gap` are TS shorthands only; canonical JSON uses `columns`, `colGap`, and `rowGap` (no per-item `align`/`valign`). `colGap`/`rowGap` override `gap` individually.
- Rows: Optional `rows: GridRowTrackSpec[]` (`pt | fr | auto`; `rows: []` fails Pass 1 with `INVALID_GRID`). Omitting `rows` solves implicit `auto` rows sparsely (`rowIdx * rowGap` still applies above pinned rows).
- Child slots (`GridChildInput = NodeSpec | GridItemSpec`): Bare nodes wrap as `{ node }`. Use `gridItem({ col?, row?, colSpan?, rowSpan? }, node)` with 0-based `u32` `col`/`row` and `colSpan`/`rowSpan >= 1` (`0` -> `INVALID_VALUE`).
- Pass 1 placement rules (`INVALID_GRID`):
  - Forbid partial pins (`col` without `row`, or `row` without `col`).
  - Use all-pinned or all-auto across all children in a grid.
  - Require `rowSpan == 1` in all-auto mode (row-major wrapping; no hole-filling).
  - Forbid `rowSpan > 1` crossing any `auto` row (including pinned `rowSpan > 1` when `rows` is omitted).
- Pass 3 placement errors (attributed to the child): Out-of-bounds items emit `GRID_OUT_OF_BOUNDS` (checked first, recovering at `(0, 0)`); overlapping claims emit `GRID_COLLISION`.
- Seam precision: Column tracks (`pt -> fr`), explicit row tracks (`auto -> pt/fr`), and zero-gap implicit rows use cumulative `f64` edge quantization so `gap: 0` cells align seamlessly.

### `layer`

```ts
layer(children: readonly Maybe<LayerChildInput>[]): LayerSpec;
layer(options: LayerOptions, children?: readonly Maybe<LayerChildInput>[]): LayerSpec;
layerItem({ align?, valign?, inset? }, node): LayerItemSpec;
```

- Options & slots: `LayerOptions` accepts `{ id?, label? }`. Slots accept a bare node, `layerItem(...)`, or `{ node, align?, valign?, inset? }` with `EdgesInput`.
- Geometry & insets: Requires bounded constraints on both axes (`UNBOUNDED_SIZE` otherwise), fills `(maxWidth, maxHeight)` under `Tight` or `Loose`, and paints back-to-front inside each child's `inset` slot. Inset sums exceeding bounds emit `OVERFLOW` on `layer` with `(children[i].inset)`, clamping the child slot to `0pt` at `(inset.left, inset.top)`.

### `diagram` & Connectors (`edge`, `bus`)

```ts
diagram(options: DiagramOptions, child?: NodeSpec): DiagramSpec;
port(anchor: string, side: "top" | "right" | "bottom" | "left", at?: number): PortSpec;
edge(options: EdgeOptions): EdgeConnectorSpec;
bus(options: BusOptions): BusConnectorSpec;
busBranch(to: PortSpec, labels?: ConnectorLabelInput | readonly Maybe<ConnectorLabelInput>[]): BusBranchSpec;
elbowRoute(bend?: ElbowBendSpec): EdgeRouteSpec;
corridorRoute(clearance: number): EdgeRouteSpec;
ratioBend(value: number): ElbowBendSpec;
offsetBend(value: number): ElbowBendSpec;
connectorLabel(options: ConnectorLabelOptions, node: NodeSpec): ConnectorLabelSpec;
```

- Option shapes & shorthands:
  - `DiagramOptions`: `{ id?, child?, connectors: readonly Maybe<ConnectorSpec>[], label? }`. Rejects specifying `child` in both `options` and the second argument (`INVALID_VALUE`).
  - `EdgeOptions`: `{ from: PortSpec, to: PortSpec, route?: "straight" | "elbow" | EdgeRouteSpec, stroke: { weight, color, style? }, startArrow?, endArrow?, labels? }`. Unlike `hRule`/`vRule`, `stroke` is a required nested object (`weight > 0`, `color`, optional `style`).
  - `BusOptions`: `{ from: PortSpec, branches: readonly Maybe<BusBranchInput>[], bend?: ElbowBendSpec, stroke: { weight, color, style? }, startArrow?, endArrow?, labels? }`. `BusBranchInput` accepts `busBranch(to, labels?)`, `{ to, labels? }`, or a bare `PortSpec` when unlabeled.
  - `ConnectorLabelOptions` & `ConnectorLabelInput`: `connectorLabel({ at?, segment?, offset?: { x?, y? } }, node)` requires both arguments; `labels` fields also accept a bare `NodeSpec` (using default `at: 0.5`, zero offset) or `{ node, at?, segment?, offset? }`, as a single item or `Maybe`-compacted array.
- Pass-through container & gutters: `diagram` inherits its `child`'s geometry and boundedness without reserving corridor space and checks connector/label `OVERFLOW` strictly against its own (`child`'s) bounds. Place outer corridor `padding`, `gap`, `colGap`, or `vSpacer` **inside** `diagram`'s `child`, not on an outer `box` wrapping `diagram`.
- Lexical anchor scoping: Anchors (`box.anchor`, also available via `BoxWrapperOptions` on `image`, `chart`, and `exhibit`) register strictly in the nearest enclosing `diagram`. Nested `diagram`s isolate their own anchor scopes, and neither `box.anchor` nor nested `diagram` may appear inside connector label subtrees.
- `port.at` & `edge` routing:
  - `port.at` (`0..=1`, default `0.5`) runs left-to-right on `top`/`bottom` and top-to-bottom on `left`/`right`.
  - `edge` accepts `route`: `"straight"` (default), `"elbow"` / `elbowRoute(bend?)`, or `corridorRoute(clearance > 0)`.
  - Perpendicular `elbow` leaves `from` along `from.side`'s axis (`segment 0`), then turns perpendicular into `to` (`segment 1`) with no `bend`. Opposite `elbow` takes optional `ratioBend(0..=1)` (default `0.5`, interpolating `from -> to`) or `offsetBend(>= 0)` (measured outward from `from.side`). `corridorRoute(clearance)` requires `from.side === to.side` and runs outward past the outermost endpoint (`min - clearance` on `top`/`left`, `max + clearance` on `bottom`/`right`).
  - Opposite-side automatic overlap projection fires only when **both** `from.at` and `to.at` are omitted and the two anchor rects share positive cross-axis overlap, projecting both ports onto the overlap midpoint so straight links stay axis-aligned (otherwise both default to `0.5`).
- `bus` 1-to-N routing: Connects `from` to one or more opposite-side `branches` via a shared crossbar (`bend`: `ratioBend` default `0.5` interpolating from `from` to the nearest branch along the exit axis, or `offsetBend` measured outward from `from.side`). Emits `1 + 1 + N` non-overlapping segments (trunk, crossbar, drops) so dashed, dotted, or translucent strokes never double-paint.
- Composable labels:
  - Each label measures `Unbounded x Unbounded` (wrap in a sized `box({ width | maxWidth })` when wrapping text) and centers its rect on `(anchorPoint + offset)`.
  - `at` (`0..=1`, default `0.5`) interpolates along 0-based `segment` (`< logicalSegments`: `1` for `straight` or `bus` trunk/drops, `2` for perpendicular `elbow`, `3` for opposite `elbow` or `corridor`). On `bus`, trunk `at` runs `from (0) -> crossbar (1)` and each branch drop `at` runs `crossbar (0) -> branch.to (1)` (so `{ at: 0 }` centers a pill on the crossbar).
  - Omitting `segment` on multi-segment `edge` routes interpolates by total arc length across the uncollapsed logical polyline; set `segment: 1` explicitly on asymmetric `corridor` or opposite `elbow` routes to center pills on the middle bar.
- SVG boundary: Use `diagram` over text-bearing SVG `image` for rectangular schematics so labels shape natively and export editably to PPTX; reserve SVG for freeform vector artwork.
- Pass 1 validation:
  - `DUPLICATE_ANCHOR`: Duplicate `box.anchor` within one enclosing `diagram` scope.
  - `UNKNOWN_ANCHOR`: Connector `port.anchor` missing from the enclosing `diagram` scope.
  - `INVALID_DIAGRAM`: Self-loop identical `edge` ports, invalid route/side pairings, perpendicular `elbow.bend`, empty/wrong-side/duplicate-target `bus.branches`, `connectorLabel.segment >= logicalSegments`, or `box.anchor` / nested `diagram` inside label subtrees.

```ts
diagram(
  {
    label: "flow",
    connectors: [
      bus({
        from: port("hub", "bottom"),
        branches: [
          port("a", "top"),
          busBranch(port("b", "top"), connectorLabel({ at: 0 }, pill("Sync"))),
        ],
        bend: ratioBend(0.5),
        stroke: { weight: 1.25, color: "accent" },
        endArrow: "triangle",
      }),
      edge({
        from: port("b", "right"),
        to: port("hub", "right"),
        route: corridorRoute(20),
        stroke: { weight: 1, color: "muted", style: "dashed" },
        endArrow: "triangle",
        labels: connectorLabel({ segment: 1, at: 0.5 }, pill("Feedback")),
      }),
    ],
  },
  // Reserve outer corridor room INSIDE diagram.child so connectors/pills stay within diagram bounds.
  box(
    { padding: [8, 48, 8, 8], align: "stretch" },
    stack({ gap: 36, align: "stretch" }, [hubCard, rowCards]),
  ),
);
```

## 5. Leaves (`text`, `list`, `image`, `rule`)

See `references/tables-and-charts.md` for `table`, `chart`, and `exhibit`.

### `text(textStyle: string, runs: InlinesInput, options?: TextOptions): TextSpec`

- `options`: `{ id?, color?, align?: TextAlign, label? }`. `InlineInput = string | InlineSpec`; `InlinesInput = InlineInput | readonly Maybe<InlineInput>[]`.
- Alignment & wrapping: Under `Unbounded` width, `align` aligns within shaped width; under `Loose`, within `min(shapedWidth, maxWidth)`. Give `text` a `Tight` width (`stretch` or `box({ width })`) to center or end-align across a wider slot. `start`/`end` flip for RTL paragraphs, whitespace is preserved, and unbreakable words emit horizontal `OVERFLOW`.
- Leading & superscripts: Paragraph `leading` comes from `textStyle` in `pt` and stays uniform across lines. `sup` renders at `0.65x` size with `-0.35 * size` baseline shift relative to the run's base `size` (including `span({ size })`) without expanding line boxes.

#### Inline Builders (9 Variants)

- `textRun(s)` / bare `string` -> `{ type: "text", text }`: Allows `\n`; rejects all other control characters including `\r` and `\t`.
- `strong(runs)` -> `{ type: "strong", runs }`: Applies lexical `strongWeight` (or `Math.max(current.weight, 700)`) and `strongColor` when set.
- `emph(runs)` -> `{ type: "emph", runs }`: Sets `italic: true` without toggling when nested (use `span({ italic: false }, ...)` for upright text).
- `sup(runs)` -> `{ type: "sup", runs }`: Rejects nesting `sup` inside `sup` (`NESTED_INLINE`).
- `link(href, runs)` -> `{ type: "link", href, runs }`:
  - Rejects nesting `link` inside `link` (`NESTED_INLINE`) and applies lexical `linkColor` and `linkUnderline`.
  - Accepts `http://` or `https://` (no `@` userinfo), `mailto:` (single `local@domain`, no `#` before `?`) with ASCII case-insensitive schemes and no whitespace/control chars, or internal `#<Page.id>` (`INVALID_LINK_URL` / `UNKNOWN_PAGE_REF`).
  - Omits PDF `/Link` annotations for empty runs, newline-only runs, zero-width wrap-trailing whitespace, fully clipped rects, or `emitDebugPdf`-excluded internal targets (non-empty unwrapped whitespace such as `"   "` or `"\u00A0"` emits `/Link`).
- `span(options, runs)` -> `{ type: "span", id?, style?, runs }`:
  - `SpanOptions` accepts `{ id?, ...SpanStyleSpec }` where `SpanStyleSpec` accepts `{ textStyle?, fontRole?, size?, weight?, italic?, letterSpacing?, color?, tnum? }` (no `leading`, `align`, `strongWeight`, `strongColor`, `linkColor`, or `linkUnderline`). `style` is optional in canonical JSON and omitted by `span({ id }, runs)` when no style overrides are set.
  - `id`: Optional page-unique span identifier (`DUPLICATE_SPAN_ID` on same-page duplicates; separate namespace from `NodeSpec.id`; supports nesting and static `pageNumber`/`totalPages`/`pageRef` tokens) extracted into `PageTargets.spans` with zero shaping-run split.
  - `style.textStyle` rebases the 7 inline axes and lexical `strong`/`link` context while keeping enclosing `leading`, outer `sup`, and outer `link` underline/target; explicit fields override on top.
- `pageNumber()` -> `{ type: "pageNumber" }`: Resolves statically to the page's printed `pageNumber`.
- `totalPages()` -> `{ type: "totalPages" }`: Resolves statically to the document's physical page count.
- `pageRef(targetId)` -> `{ type: "pageRef", targetId }`: Targets `Page.id` without leading `#` (`INVALID_IDENTIFIER` / `UNKNOWN_PAGE_REF`) and resolves to the target page's printed `pageNumber`.

### `list(options: ListOptions, items?: readonly Maybe<ListItemInput>[]): ListSpec`

- `options`: `{ id?, textStyle, color?, marker, markerColor?, markerTextStyle?, indent, subIndent, itemGap?, label?, items? }`. Cannot set `items !== undefined` in both `options` and the second arg.
- Markers: `discMarker(size)` (`size > 0`), `squareMarker(size)` (`size > 0`), `dashMarker(width, thickness)` (both `> 0`), and `numberMarker({ start?, suffix? }?)` (defaults `start: 1`, `suffix: "."`; `start >= 1`, `suffix` may be `""`, no control chars; restarts per sibling group).
- Marker color precedence (vector and `number`): `markerColor > markerTextStyle.color > color > textStyle.color`. Pass 1 validates `markerTextStyle` eagerly even for vector markers.
- Items: `ListItemInput` accepts `InlinesInput`, `{ runs: InlinesInput, children? }`, or `listItem(runs, children?)`.
- Geometry & overflow:
  - Markers place flush-left at `depth * subIndent`, body text wraps at `depth * subIndent + indent`, and `itemGap` inserts between every consecutive DFS pre-order item across nesting levels.
  - Vector markers center on half cap height above the first baseline (fallback `0.70 * size`), while `number` markers align on the first baseline.
  - Empty-run items occupy height `leading`, `items: []` has `0x0` occupied size, and markers wider than `indent` emit one worst-case horizontal `OVERFLOW` (`(marker exceeds indent)`) even under unbounded width.

### `image(key: string, options?: ImageOptions): ImageSpec | BoxSpec`

- Overload: Returns `ImageSpec` for `{ id?, fit?, label? }`, or wraps in a `BoxSpec` (placing `id` and `label` on the wrapper) when any `BoxWrapperOptions` (`width`, `height`, `maxWidth`, `aspect`, `padding`, `fill`, `stroke`, `radius`, `clip`, `opacity`, `align`, `valign`, `theme`, `anchor`, shared with `chart`/`exhibit`) are set.
- `key` & `fit`: `key` must be non-blank and control-char-free matching `ImageAssets` / `BuiltDocument.assets`. `fit` accepts `"contain"` (default), `"cover"`, or `"fill"`.
- Sizing: `Tight x Tight` fills the slot so `fit` activates (`"cover"` crops without `OVERFLOW`); `Loose x Loose` aspect-fits (scaling up or down); mixed `Tight` + `Loose` clamps without `OVERFLOW`; a single bounded axis derives the other; both unbounded emits `UNBOUNDED_SIZE`.
- Wrapper defaults: Unlike `chart()` and `exhibit()`, `image()` auto-sets `clip: true` when `radius > 0` and `clip` is omitted. Wrapper `align`/`valign` do not default to `"stretch"`; pair `{ width, height }` with `align: "stretch", valign: "stretch"` so `fit: "cover"`/`"fill"` always receive `Tight x Tight` bounds.

### `rule` / `hRule` / `vRule`

```ts
rule(
  direction: "horizontal" | "vertical",
  { id?, weight, color, style?, startArrow?, endArrow?, label? },
): RuleSpec;
hRule(options: RuleOptions): RuleSpec;
vRule(options: RuleOptions): RuleSpec;
```

- Requires `weight > 0`, `style: "solid" | "dashed" | "dotted"` (default `"solid"`), and optional `startArrow` / `endArrow: ArrowHead` (`"none" | "triangle"`, default `"none"`).
- Direction & arrowheads: `horizontal` rules run left (`startArrow`) to right (`endArrow`); `vertical` rules run top (`startArrow`) to bottom (`endArrow`). Active `"triangle"` caps scale as `base = max(weight, 2.0)` with `length = 3.0 * base` and `width = 2.8 * base` (`6.0pt x 5.6pt` for `weight <= 2.0pt`), matching PowerPoint desktop `w="med" len="med"` arrowheads on unglued `straightConnector1` shapes.
- Sizing: Fills its bounded main axis (`UNBOUNDED_SIZE` if unbounded, except a direct cross-axis `rule` under single-pass cross-axis stretch) and takes `max(weight, arrowWidth)` on the cross axis (`weight` when arrowless, `2.8 * max(weight, 2.0)` when either arrow is active; emits cross-axis `OVERFLOW` if exceeding bounds). Wrap in `box({ width })` or `box({ height })` for fixed-length rules.

## 6. Pass 1 Numeric & Hygiene Rules

### Numeric Precision & Integer Types

All numbers must be finite (`-0` normalizes to `+0`):

- Dense `f64` chart data: `timelineBars.values[*]`, `stackedTimelineBars.series[*].values[*]`, `groupedBars.series[*].values[*]`, `stackedArea.series[*].values[*]`, `varianceBridge.steps[*].value`, `horizontalBars.values[*]`, `groupedHorizontalBars.series[*].values[*]`, `stackedHorizontalBars.series[*].values[*]`, `footballField.ranges[*].{low,high,midpoint}`, `scatter.series[*].points[*].{x,y}`, `bubble.series[*].points[*].{x,y,size}`, `bubble.sizeMax`, `pie.slices[*].value`, `donut.slices[*].value`, `treemap.items[*].value`, `groupedTreemap.groups[*].items[*].value`, `sankey.stages[*].nodes[*].value`, and `sankey.links[*].value`.
- Sparse `f64 | null` chart data: `multiScenarioLines.series[*].values[*]` and `lineOverlay.values[*]`.
- `f64` chart limits & marks: `yLim.{min,max}`, `xLim.{min,max}`, secondary `lineOverlay.axis.yLim.{min,max}`, categorical mark `value` (`referenceLine`, `pointMarker`, `callout`), `value` `band.span.{start,end}`, `growthArrow.{startValue,endValue}`, and XY mark `value` (`referenceLine`), `{x,y}` (`pointMarker`, `callout`), and `span.{start,end}` (`band`).
- `u16` (`1..=1000`): Font `weight` and `strongWeight` (`0` or `1001..=65535` -> `INVALID_VALUE`; negative, fractional, or `> 65535` -> `INVALID_JSON`). `flex`/`fr`/`stroke`/`border`/`rule` `weight` fields are `f32`.
- `u32` (`>= 0`): `grid` `col`/`row`, `connectorLabel.segment` (must be `< logicalSegments`), `forecastStart`, `highlightIndex`, `categoryLine.categoryIndex`, `band.span.{startIndex,endIndex}`, `pointMarker.categoryIndex`, `growthArrow.{startIndex,endIndex,startSeriesIndex,endSeriesIndex}`, and `callout.categoryIndex`.
- `u32` (`>= 1`): `colSpan`, `rowSpan`, `list` number marker `start`, `legendNcol`, and `categoryTickStep` (`0` -> `INVALID_VALUE`). Negative, fractional, or `> 4_294_967_295` values fail JSON parsing with `INVALID_JSON` (values overflowing `f32` fail earlier in TS builders / `serializeDocumentSpec` with `INVALID_VALUE`).
- `f32`: All other numeric fields, including signed finite `connectorLabel.offset.{x,y}`, negative-allowed `letterSpacing`, `band.opacity`, `bubble.fillOpacity`, `stackedArea.fillOpacity`, `sankey.fillOpacity`, and `donut.innerRadiusRatio`.

### Numeric Range Bounds

- `>= 0`: `padding`, `cellPadding`, `headerPadding`, `gap`, `colGap`, `rowGap`, `radius`, `inset`, `pt`, `indent`, `subIndent`, `itemGap`, double-border `gap`, `width`, `height`, `maxWidth`, `offsetBend.value`, and `stackedArea.series[*].values[*]`.
- `> 0`: Page `width`/`height`, `flex`/`fr` weight, `aspect`, stroke/border/rule `weight`, `corridorRoute.clearance`, font `size`, `leading`, vector list marker dimensions, chart theme `compactThresholds`/`minPlotSize`/`typography` sizes, `bubble` `point.size`/`sizeMax`, `pie`/`donut` `slices[*].value`, `treemap` `items[*].value`, `groupedTreemap` `groups[*].items[*].value`, and `sankey` `stages[*].nodes[*].value` / `links[*].value`.
- `0..=1`: `box.opacity`, `port.at`, `ratioBend.value`, `connectorLabel.at`, `band.opacity`, `bubble.fillOpacity`, `stackedArea.fillOpacity`, `sankey.fillOpacity`, and gradient coordinates/offsets.
- `0.25..=0.85`: `donut.innerRadiusRatio` (`INVALID_VALUE` outside range).

### Control Characters, Blank Strings & Capacity

- Control characters (`U+0000..=U+001F` incl. `\r`/`\t`, `U+007F`, `U+0080..=U+009F`): Rejected before format checks everywhere with `CONTROL_CHARACTER`. `\n` is permitted only in inline `{ type: "text", text }` runs (`text`, `list` items, `table` cells).
- Blank-string error codes:
  - `INVALID_VALUE`: `bookmark` and all chart text strings.
  - `INVALID_CHART`: `valueFmt`, `xValueFmt`, `yValueFmt`, `sizeFmt`, `percentFmt`.
  - `INVALID_COLOR`: `theme.colors[*]` hex values.
  - `INVALID_LINK_URL`: `link.href`.
  - `INVALID_IDENTIFIER`: `page.id`, `page.pageNumber`, `node.id`, `span.id`, `node.label`, `box.anchor`, `port.anchor`, `image.key`, font family names (`theme.fonts[*][*]`), theme/token/style IDs and refs, and `pageRef.targetId` (`page.id`, `node.id`, `span.id`, `box.anchor`, `port.anchor`, and `pageRef.targetId` also forbid `#` and whitespace).
  - Allowed: `metadata.*` (normalized to absent or dropped after control-char checks), `list` `marker.suffix`, and inline text runs.
- Node arena limit: Maximum `2^32` nodes per document (`NODE_CAPACITY_EXCEEDED`).
