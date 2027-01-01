# Primitives and Layout Reference

Canonical `DocumentSpec` AST, `"f10-engine"` builders, shorthands, `BoxConstraints` boundedness rules, and Pass 1 numeric and string contracts. All coordinates and lengths use top-left PostScript points (`1pt = 1/72in`). Inspect full builder signatures in `node_modules/f10-engine/dist/builders.d.ts` and `dist/spec.d.ts`.

## 1. Authoring Conventions & Shorthands

### `Maybe<T>` Compaction & Canonical Unions

- **`Maybe<T> = T | null | undefined | false`:**
  - Structural builder arrays (`document.pages`, container `children`, `diagram.connectors`, `bus.branches`, array-form connector `labels`, `list`/`table` arrays, inline `runs`, chart item/series/mark arrays) drop falsy placeholders.
  - Optional single-node slots (`page.root`, `box.child`, `exhibit.{title,subtitle,source}`) also drop falsy placeholders, while `""` stays preserved inside inline runs.
- **Non-compacted inputs:**
  - Required single-node slots (`diagram.child`, `connectorLabel.node`) and single-item `labels` (`labels: null | false` throws `INVALID_VALUE`) do not compact.
  - Track, gradient, metadata, and theme arrays, raw canonical `ChartSpec` arrays passed to `chart(spec)`, and chart data arrays (`null` marks a line gap) do not compact.
- **Tagged unions:** All 20 tagged unions use `{ type: "<camelCase>", ... }` with zero extra keys on empty tags (`deny_unknown_fields`).
- **Omitted defaults:**
  - Layout surfaces: spacing, `radius`, and `inset` default to `0pt`, `fill`/`stroke` omit, `clip: false`, `opacity: 1.0`, `align`/`valign`/`justify` default to `"start"`, stroke `style` defaults to `"solid"`, slot size defaults to `"auto"`, and `colSpan`/`rowSpan` default to `1`.
  - Connectors: arrows default to `"none"`, edge `route` defaults to `"straight"`, `bend` defaults to `ratioBend(0.5)`, `at` defaults to `0.5`, and `connectorLabel()` or object-form labels lower `offset?: Partial<OffsetSpec>` with `0` defaults.

### Shorthands & Constructors

| Shorthand         | Accepted forms                                                    | Canonical output                              |
| :---------------- | :---------------------------------------------------------------- | :-------------------------------------------- |
| `EdgesInput`      | `n` \| `[v, h]` \| `[t, r, b, l]` \| `Partial<EdgesSpec>`         | `{ top, right, bottom, left }` (unset -> `0`) |
| `FillInput`       | `string` \| `FillSpec`                                            | `solid` or `linearGradient` `FillSpec`        |
| `CellFillInput`   | `null` \| `string` \| `CellFillSpec`                              | `null` -> `{ type: "none" }` (TS only)        |
| `BoxStrokeInput`  | `{ weight, color, style? }` \| `{ top?, right?, bottom?, left? }` | 4-side `BoxStrokeSpec`                        |
| `AxisLimitsInput` | `[min, max]` \| `{ min, max }`                                    | `{ min, max }` (`f64`-finite)                 |

- **`CellFillInput`:** Never pass `"none"` for a transparent fill (`"none"` resolves as a color token in TS builders, failing Pass 1 with `UNKNOWN_COLOR_TOKEN` unless the active theme defines a `"none"` token, and fails raw JSON with `INVALID_JSON`). Pass `null` or `noFill()` in TS builders, or `{ type: "none" }` in raw JSON. `noFill()` is valid only on `table` cells, never for `FillSpec` (`INVALID_VALUE` in TS builders, `INVALID_JSON` in raw JSON).
- **`BoxStrokeInput`:** Accepts `{ weight, color, style: undefined }` (omitting `style`) and omits `stroke` for `{}` or all-`undefined` per-side keys.
  - Rejects non-plain inputs, mixed uniform/per-side keys, unknown own keys, invalid `style`, or missing/wrong-type `weight`/`color` on uniform or per-side strokes with `F10Error("INVALID_BOX_STROKE")`; non-finite `weight` throws `INVALID_VALUE`.
  - Connector `StrokeSideSpec` on `edge({ stroke })` and `bus({ stroke })` throws `INVALID_VALUE` rather than `INVALID_BOX_STROKE`.
- **Fill & edge helpers:** `edges(input)` normalizes `EdgesInput`; `solidFill(color)` builds a solid fill; `linearGradient({ start, end, stops })` requires `{ x, y }` in `[0, 1] x [0, 1]` (`start != end`) and `>= 2` non-decreasing stops in `0..=1`.
- **Track helpers:** `pt(value >= 0)`, `fr(weight > 0)`, and `autoTrack()` (valid for `grid` rows and `table` columns; rejected in `grid` columns with `INVALID_VALUE` in TS `grid()` and `INVALID_JSON` in raw JSON).

### Node & Inline Span Identity (`NodeSpec.id`, `span.id`)

- Attach optional `id?: string` to any of the 12 nodes, `spacer()`, `exhibit()`, or inline `span()` to expose targets in `CompiledDocument.targets()` without changing PDF/PPTX bytes. `page()`, `span()`, and node builders check `typeof id === "string"` upfront (`INVALID_VALUE` at `id`).
- **Syntax & uniqueness:** `NodeSpec.id`, `span.id`, `Page.id`, and `box.anchor` occupy separate namespaces sharing identifier syntax (non-empty, no `#`, whitespace, or control chars). Duplicating a node `id` on the same page (including inside `diagram` label subtrees) throws `DUPLICATE_NODE_ID`; duplicating a `span.id` on the same page throws `DUPLICATE_SPAN_ID`.
- **`BoxWrapperOptions` (`image()`, `chart()`, `exhibit()`):**
  - Passing `{ id }` without `BoxWrapperOptions` attaches `id` directly to the leaf (`image`/`chart`) or inner `stack` (`exhibit`); combining any `BoxWrapperOptions` key wraps the node in an outer `box` and moves `id` and `label` onto that wrapper (wrap manually as `box({ height }, chart(spec, { id }))` to keep `id` on the inner leaf and expose sub-targets). Setting `id` on an unpainted single-child `box` keeps it visible under `wrappers: "collapsed"`.
  - `clip` default: `image()` auto-sets `clip: true` when `radius > 0` and `clip` is omitted, whereas `chart()` and `exhibit()` keep `clip` explicit (`false` unless set).
  - `align`/`valign` defaults: `image()` and `chart()` default wrapper `align`/`valign` to `"start"` (so pair `{ width, height }` on `image()` with `align: "stretch", valign: "stretch"` for `fit: "cover"`/`"fill"`), whereas `exhibit()` defaults wrapper `align: "stretch"` and omits wrapper `valign` so `flex` bodies still receive remaining height.

## 2. Document & Page Shell

- **`PAGE_SIZES` (`pt`):** `"16:9"` (`960 x 540`), `"4:5"` (`540 x 675`), `A4` (`595.28 x 841.89`), `Letter` (`612 x 792`). `pageSize(preset, orientation?)` returns native dimensions when `orientation` is omitted, or swaps to `"portrait"`/`"landscape"` (`INVALID_VALUE` on unknown args).
- **`document({ metadata?, defaultPageSize, themes, defaultTheme, pages })`:**
  - `metadata` (`{ title?, author?, subject?, keywords? }`): Rejects control characters first, normalizes blank `title`/`author`/`subject` to absent, drops blank `keywords`, and preserves non-blank strings verbatim.
  - `pages` must stay non-empty after `Maybe` compaction (`EMPTY_DOCUMENT`); `defaultPageSize` requires `width > 0` and `height > 0`; `defaultTheme` must exist in `themes` (`UNKNOWN_THEME`). Pass 1–2 validate every entry in `themes`, even unreferenced ones.
- **`page(options?, root?)`:**
  - Setting `root !== undefined` in both `options` and the second argument throws `INVALID_VALUE` before `Maybe` compaction.
  - `theme` activates before `page.fill` and `page.root`. `page.root` measures at `page.size` with stretch semantics (unsized axes `Tight`, explicit `box`/`rule` cross axes `Loose`).
  - `id` is document-unique (`DUPLICATE_PAGE_ID`) and used by `#targetId` links, `pageRef(targetId)`, PDF destinations, and `PageSelector`.
  - `pageNumber` overrides the printed number (non-blank, spaces and `#` allowed; triggers PDF `/PageLabels` when differing from 1-based index). `bookmark` sets a flat PDF `/Outlines` entry (non-blank, verbatim).

## 3. `BoxConstraints` Boundedness Law

Every layout call passes independent horizontal and vertical bounds: `Tight(pt)`, `Loose(pt)`, or `Unbounded`. Violating a requirement emits Pass 3 `UNBOUNDED_SIZE` and recovers so other diagnostics still collect:

- **Both axes bounded:** `chart` (resolves unbounded axes to `0pt` and skips body rendering/chart diagnostics) and `layer` (resolves unbounded axes to `0pt` and forwards `Unbounded` only on those axes).
- **Main or track axis bounded:**
  - `rule` (except direct cross-axis `rule` under single-pass cross-axis stretch; recovers main axis to `0pt`).
  - `stack`/`row` with any `flex` child or `justify != "start"` (recovers as `auto` + `justify: "start"`).
  - `grid` with any `fr` track on that axis (`fr` -> `0pt`), and `table` with any `fr` column (`fr` -> `0pt`, suppressing horizontal `OVERFLOW` only on cells spanning `fr`).
- **At least one axis bounded:** `image` (recovers to `0x0`) and `box({ aspect })` without `width`/`height`/`maxWidth` (drops `aspect` and uses intrinsic size).
- **Works unbounded on both axes:** `text`, `list`, explicit/intrinsic `box`, `diagram` (inherits `child` requirements; connector labels measure `Unbounded x Unbounded`), all-`auto` `stack`/`row` (`justify: "start"`), `pt`-column `grid` (with `pt`/`auto`/omitted `rows`), and `pt`/`auto`-only `table`.
- **Alignment enums:** Containers accept `"start" | "center" | "end" | "stretch"` (`align` horizontal, `valign` vertical). `text` accepts `align` only (`"start" | "center" | "end"`); `table` accepts `"start" | "center" | "end"` for `align`/`valign`; `list` has no alignment field (`"start"`).

## 4. Layout Containers (6)

### `box(options?, child?)`

- **Sizing & conflicts:**
  - Border-box model: `width`/`height` include `padding` and `stroke`; when `padding + stroke` exceeds bounds, `box` emits `OVERFLOW` and clamps inner space to `0pt`.
  - Setting `child !== undefined` in both `options` and arg 2 throws `INVALID_VALUE`; Pass 1 rejects `width` + `maxWidth` and `width` + `height` + `aspect` (`INVALID_BOX_SIZING`).
- **`stretch` & `maxWidth`:** `align`/`valign: "stretch"` passes `Tight` only when the box's axis is resolved and the child is unsized on that axis (under a `Loose` unsized parent, passes `Loose`). `maxWidth` caps `Tight` bounds while keeping them `Tight`, and produces `Loose` under `Loose`/`Unbounded`.
- **`aspect` (`width / height > 0`):** With explicit `width` or `height`, derives the other axis and emits `OVERFLOW` if exceeding effective parent bounds (including `maxWidth`). Without explicit size, 1 bounded axis derives the other and 2 bounded axes fit inside without `OVERFLOW`; 2 unbounded axes emit `UNBOUNDED_SIZE`.
- **Surfaces & `theme`:** `theme` activates before `fill`, `stroke`, and `child`. `radius` (`>= 0`) clamps at paint time to `min(w, h) * 0.5`; `opacity` is `0..=1`. Paint order: `opacity -> fill -> optional clip -> child -> stroke`.
- **Strokes (drawn inward):**
  - Uniform 4-side strokes paint a closed inset path (filling solid when `weight >= min(w, h)`).
  - Partial or non-uniform `stroke` with `radius > 0` fails Pass 1 (`INVALID_BOX_STROKE`); uniformity compares color tokens vs parsed RGBA literals before token resolution (so `#112233` matches `#112233ff`, but token `ink` does not match its hex).
  - Shared dash patterns (`box`, `rule`, `table`, `chart`, `diagram`) use `"dashed" = [4w, 2w]` and `"dotted" = [w, 2w]`.
- **`anchor`:** Uses `Page.id` syntax (`CONTROL_CHARACTER` on control chars; `INVALID_IDENTIFIER` if blank or containing `#`/whitespace). Unique per enclosing `diagram` (`DUPLICATE_ANCHOR`), forbidden inside connector label subtrees (`INVALID_DIAGRAM`), and kept visible under `wrappers: "collapsed"`.
- **Spacers & visual leaves:** `spacer({ id?, width?, height?, label? })`, `vSpacer(h, label?)`, and `hSpacer(w, label?)` build childless `box`es (`0` allowed; omitting both `width` and `height` throws `INVALID_VALUE`). Childless `box`es with `fill`/`stroke` count as occupied in layout slack.

### `stack` & `row`

- **Slots & gaps:** Bare nodes wrap as `autoSlot(node)`; use `flex(weight > 0, node)` for remaining space (`0pt` when `auto + gap` fills the bound) or `spring(weight = 1, label?)` for a flex empty `box`. `gap` inserts between every consecutive child including `hRule`, `vSpacer`, and `spring()`.
- **Main-axis sizing & `justify`:** `auto` children measure unbounded on the main axis (emitting horizontal `OVERFLOW` in `row` if too wide). Under `Loose` main-axis bounds, `stack`/`row` expand to fill the bound when any `flex` child or non-`"start"` `justify` exists; `space-between` adds space on top of `gap` for `>= 2` children.
- **Vertical text alignment in `row`:** `row` aligns children by line-box bounding boxes rather than typographic baselines, so `valign: "end"` drops smaller text below a larger sibling's baseline.
- **Single-pass cross-axis stretch:**
  - Under `Loose` or `Unbounded` cross bounds, `row({ valign: "stretch" })`, `stack({ align: "stretch" })`, and `grid` `auto` rows (`valign: "stretch"`) stretch direct unsized child `box`es (honoring `maxWidth`, excluding `box({ aspect })`) and direct cross-axis `rule`s to the largest sibling extent without re-layout.
  - `row`/`stack` clamp that extent under `Loose`, whereas `grid` `auto` rows measure `Unbounded` vertically and stretch unclamped (emitting `OVERFLOW` if total height exceeds `Loose`).
  - When the cross axis is `Unbounded` (e.g., an `auto`-height `row` inside `stack`, or a `grid` `auto` row): placing vertical `flex`, `chart`, or a `rule` inside an unsized wrapper `box` still emits `UNBOUNDED_SIZE`, because `stretch` resizes the outer `box` without re-measuring its child.

### `grid(options, children?)`

- **Tracks:**
  - Pass `cols` (`1..=10_000` integer -> equal `fr(1)` tracks; `INVALID_VALUE` if invalid) XOR `columns` (`pt | fr` array, no `auto` columns; `INVALID_GRID` if empty, both, or neither).
  - `cols` and `gap` are TS shorthands only; canonical JSON uses `columns`, `colGap`, and `rowGap` (`colGap`/`rowGap` override `gap` individually).
- **Rows & items:**
  - Optional `rows` accepts `pt | fr | auto` (`rows: []` -> `INVALID_GRID`); omitting `rows` solves sparse implicit `auto` rows (`rowIdx * rowGap` still applies above pinned rows).
  - Wrap positioned items with `gridItem({ col?, row?, colSpan?, rowSpan? }, node)` (0-based `u32` coords, spans `>= 1`).
- **Pass 1 placement rules (`INVALID_GRID`):**
  - Forbid partial pins (`col` XOR `row`) and require all-pinned or all-auto children.
  - Require `rowSpan == 1` in auto mode (row-major, no hole-filling) and forbid `rowSpan > 1` crossing any `auto` row (including omitted `rows`).
- **Pass 3 placement errors:** Checked on the child: `GRID_OUT_OF_BOUNDS` first (recovering at `(0, 0)`), then `GRID_COLLISION`.

### `layer`

- Accepts `layer(children)` or `layer({ id?, label? }, children)` with bare nodes or `layerItem({ align?, valign?, inset? }, node)`.
- Requires both axes bounded (`UNBOUNDED_SIZE` otherwise), fills `(maxWidth, maxHeight)` under `Tight`/`Loose`, and paints back-to-front inside each child's `inset` slot. Inset sums exceeding bounds emit `OVERFLOW` on `layer` (`(children[i].inset)`) and clamp the child slot to `0pt`.

### `diagram` & Connectors (`edge`, `bus`)

- **Builders & options:** Inspect full `diagram`, `port`, `edge`, `bus`, `busBranch`, route, bend, and `connectorLabel` signatures in `dist/builders.d.ts`.
  - Passing `child !== undefined` in both `diagram(options)` and arg 2 throws `INVALID_VALUE`.
  - Unlike `hRule`/`vRule`, `EdgeOptions` and `BusOptions` require nested `stroke: { weight > 0, color, style? }`.
  - `BusOptions.branches` accepts `busBranch(...)`, `{ to, labels? }`, or a bare `PortSpec`; `labels` accepts a bare `NodeSpec`, `connectorLabel(...)`, `{ node, at?, segment?, offset? }`, or a `Maybe`-compacted array.
- **Pass-through geometry & paint order:** `diagram` inherits `child` bounds and boundedness without adding corridor space and checks connector/label `OVERFLOW` against `child` bounds. Put corridor `padding`/`gap`/`colGap`/`vSpacer` inside `diagram.child`, not on an outer `box`. Paint z-order is `child -> connectors -> labels`.
- **Lexical anchor scope:** `box.anchor` (also settable via `BoxWrapperOptions` on `image`/`chart`/`exhibit`) registers in the nearest enclosing `diagram`. Nested `diagram`s isolate scopes; neither `box.anchor` nor nested `diagram` may appear inside connector label subtrees.
- **`port.at` & `edge` routing:** `port.at` (`0..=1`, default `0.5`) runs left-to-right on `top`/`bottom` and top-to-bottom on `left`/`right`.
  - Perpendicular `elbow` leaves along `from.side` (`segment 0`), then turns into `to` (`segment 1`, no `bend`). Opposite `elbow` accepts `ratioBend(0..=1)` (default `0.5`) or `offsetBend(>= 0)` outward from `from.side`. `corridorRoute(clearance > 0)` requires `from.side === to.side` and routes past the outermost endpoint.
  - When both `from.at` and `to.at` are omitted on any opposite-side `edge` (including opposite-side `elbow`) whose anchor rects share positive cross-axis overlap, both ports project to the overlap midpoint (collapsing an opposite `elbow` into a straight line).
- **`bus` routing & arrowheads:**
  - Connects `from` to one or more opposite-side `branches` via a shared crossbar (`ratioBend` interpolates from `from` to the nearest branch; `offsetBend` measures outward from `from.side`), emitting `1 + 1 + N` non-overlapping segments.
  - `startArrow` draws once on the trunk at `from`; `endArrow` draws on every branch drop at `branch.to`.
- **Composable labels:** Labels measure `Unbounded x Unbounded` (wrap in `box({ width | maxWidth })` for wrapping) and center on `(anchorPoint + offset)`.
  - `at` (`0..=1`, default `0.5`) interpolates along 0-based `segment` (`< logicalSegments`: `1` for `straight` or `bus` trunk/drops, `2` for perpendicular `elbow`, `3` for opposite `elbow` or `corridor`).
  - On `bus`, trunk runs `from (0) -> crossbar (1)` and drops run `crossbar (0) -> branch.to (1)`.
  - Omitting `segment` on multi-segment `edge` routes interpolates by total polyline arc length; pass `segment: 1` to target the middle bar explicitly.
- **Pass 1 errors:**
  - `DUPLICATE_ANCHOR` fires on duplicate `box.anchor` in one scope; `UNKNOWN_ANCHOR` fires on missing port anchors.
  - `INVALID_DIAGRAM` fires on self-loop ports, invalid route/side pairs, perpendicular `elbow.bend`, empty/wrong-side/duplicate-target `bus.branches`, `segment >= logicalSegments`, or `box.anchor`/nested `diagram` inside label subtrees.

```ts
diagram(
  {
    label: "flow",
    connectors: [
      bus({
        from: port("hub", "bottom"),
        branches: [
          port("a", "top"),
          busBranch(port("b", "top"), connectorLabel({ at: 0 }, text("caption", "Sync"))),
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
        labels: connectorLabel({ segment: 1, at: 0.5 }, text("caption", "Feedback")),
      }),
    ],
  },
  // Reserve outer corridor room inside diagram.child so connectors stay within diagram bounds.
  box(
    { padding: [8, 48, 8, 8], align: "stretch" },
    stack({ gap: 36, align: "stretch" }, [hubCard, rowCards]),
  ),
);
```

## 5. Leaves (`text`, `list`, `image`, `rule`)

See `references/tables-and-formatting.md` for `table` and `exhibit`, and `references/charts.md` for `chart`.

### `text(textStyle, runs, options?)` & Inline Builders (9 Variants)

- **Alignment & wrapping:** Under `Unbounded` width, `align` aligns within shaped width; under `Loose`, within `min(shapedWidth, maxWidth)`. Supply a `Tight` width (`stretch` or `box({ width })`) to center or end-align across a wider slot. `start`/`end` flip for RTL paragraphs, whitespace stays verbatim, and unbreakable words emit horizontal `OVERFLOW`.
- **Leading & `sup`:** Uniform paragraph `leading` comes from `textStyle`. `sup` renders at `0.65x` size with `-0.35 * size` baseline shift relative to the run's base size without expanding line boxes.
- **Inline variants:**
  - `textRun(s)` / bare `string`: Allows `\n`; rejects all other control chars including `\r`/`\t`.
  - `strong(runs)`: Applies lexical `strongWeight` (fallback `max(current.weight, 700)`) and `strongColor`.
  - `emph(runs)`: Sets `italic: true` without toggling when nested (use `span({ italic: false }, ...)` for upright).
  - `sup(runs)` & `link(href, runs)`: Forbid self-nesting (`NESTED_INLINE`).
  - `link` URLs: Applies lexical `linkColor`/`linkUnderline`; accepts `http://`/`https://` (no `@` userinfo), `mailto:` (single `local@domain`, no `#` before `?`), or internal `#<Page.id>` (`INVALID_LINK_URL` / `UNKNOWN_PAGE_REF`).
  - PDF `/Link` omission: Omits annotations on empty/newline-only runs, wrap-trailing whitespace, clipped rects, or `emitDebugPdf`-excluded targets.
  - `span({ id?, ...SpanStyleSpec }, runs)`: Rebases the 7 inline axes plus lexical `strong`/`link` context when `textStyle` is set (keeping enclosing `leading`, outer `sup`, and outer `link`); explicit fields override on top. Omits `style` when only `id` is passed.
  - `pageNumber()`, `totalPages()`, `pageRef(targetId)`: Resolve statically in Pass 2 (`pageRef` takes `Page.id` without `#`; `INVALID_IDENTIFIER` / `UNKNOWN_PAGE_REF`).

### `list(options, items?)`

- **Options & duplicate-arg guard:** Inspect full `ListOptions` in `dist/builders.d.ts`; setting `items !== undefined` in both `options` and arg 2 throws `INVALID_VALUE`.
- **`subIndent` on flat lists:** `subIndent` (`>= 0`) is required in both TS `ListOptions` and canonical JSON even when `items` has no nested `children` (pass `subIndent: 0` or a nesting step).
- **Markers:** `discMarker(size > 0)`, `squareMarker(size > 0)`, `dashMarker(w > 0, t > 0)`, and `numberMarker({ start?, suffix? }?)` (defaults `start: 1`, `suffix: "."`; `start >= 1`, `suffix` may be `""`, restarts per sibling group).
- **Marker color & validation:** Precedence is `markerColor > markerTextStyle.color > color > textStyle.color`. Pass 1 validates `markerTextStyle` eagerly even for vector markers.
- **Geometry & overflow:** Markers sit at `depth * subIndent`, body wraps at `depth * subIndent + indent`, and `itemGap` inserts between every consecutive DFS item.
  - Vector markers center on half cap height (fallback `0.70 * size`); `number` markers align on the first baseline.
  - Empty-run items occupy `leading`, `items: []` is `0x0`, and markers wider than `indent` emit horizontal `OVERFLOW` (`(marker exceeds indent)`) even under unbounded width.

### `image(key, options?)`

- `key` must be non-blank and control-char-free matching `ImageAssets`/`BuiltDocument.assets`. `fit` accepts `"contain"` (default), `"cover"`, or `"fill"`.
- **Sizing:** `Tight x Tight` fills the slot and activates `fit` (`"cover"` crops without `OVERFLOW`). `Loose x Loose` aspect-fits. Mixed `Tight` + `Loose` clamps without `OVERFLOW` (activating `fit` when clamping alters the aspect ratio). One bounded axis derives the other; both unbounded emits `UNBOUNDED_SIZE`.
- **Wrapper options:** Uses shared `BoxWrapperOptions` (Section 1: `image()` auto-sets `clip: true` when `radius > 0` and `clip` is omitted; wrapper `align`/`valign` default to `"start"`, so pair `{ width, height }` with `align: "stretch", valign: "stretch"` for `fit: "cover"`/`"fill"`).

### `rule` / `hRule` / `vRule`

- `rule(direction, options)`, `hRule(options)`, and `vRule(options)` require `weight > 0` and `color` (`style` defaults `"solid"`; `startArrow`/`endArrow` default `"none"` | `"triangle"`). `horizontal` runs left -> right; `vertical` runs top -> bottom.
- Active `"triangle"` caps scale from `base = max(weight, 2.0)` (`length = 3.0 * base`, `width = 2.8 * base`, i.e., `6.0 x 5.6pt` for `weight <= 2.0pt`).
- Fills its bounded main axis (`UNBOUNDED_SIZE` if unbounded, except when placed as a direct cross-axis child under single-pass cross-axis stretch) and takes `max(weight, arrowWidth)` on the cross axis (emitting cross-axis `OVERFLOW` if exceeding bounds).
- Wrap in `box({ width })` or `box({ height })` for fixed-length rules.
- **Cross-axis stretching:** Keep a stretching `vRule` or `hRule` as a direct child spaced with `gap`/`hSpacer()`/`vSpacer()` (or use a direct child `box` with `fill` or a side `stroke` when padding is needed), because wrapping a `rule` in an unsized `box` under an `Unbounded` cross axis emits `UNBOUNDED_SIZE` (see Section 4 `stack` & `row`).

## 6. Pass 1 Numeric & Hygiene Rules

### Numeric Precision & Integer Types

All numbers must be finite (`-0` normalizes to `+0`):

- **`f64`:** All chart data values (including sparse `f64 | null` in `multiScenarioLines` and `lineOverlay`), `bubble.sizeMax`, axis limits (`xLim`/`yLim`/`lineOverlay.axis.yLim`), and numeric mark coordinates/values/spans.
- **`u16` (`1..=1000`):** Font `weight` and `strongWeight` (`0` or `1001..=65535` -> `INVALID_VALUE`; negative/fractional/`> 65535` -> `INVALID_JSON`). `flex`/`fr`/stroke/border/rule `weight` fields are `f32`.
- **`u32`:**
  - Non-negative (`>= 0`): `grid` `col`/`row`, `connectorLabel.segment` (validated upfront in TS builders as `INVALID_VALUE`), and 0-based chart/mark indices.
  - Positive (`>= 1`): `colSpan`, `rowSpan`, `numberMarker.start`, `legendNcol`, and `categoryTickStep` (`0` -> `INVALID_VALUE`).
  - Invalid integers: Other negative, fractional, or `> 4_294_967_295` `u32` values fail JSON parsing with `INVALID_JSON` (values overflowing `f32` fail earlier in TS with `INVALID_VALUE`).
- **`f32`:** All other numeric fields (including signed `connectorLabel.offset.{x,y}`, negative-allowed `letterSpacing`, and opacity fields).

### Numeric Range Bounds

| Constraint     | Error code                        | Fields                                                                                                                                                                                                                                                                 |
| :------------- | :-------------------------------- | :--------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `>= 0`         | `INVALID_VALUE`                   | `padding`, `cellPadding`, `headerPadding`, `gap`, `colGap`, `rowGap`, `radius`, `inset`, `pt`, `indent`, `subIndent`, `itemGap`, double-border `gap`, `width`, `height`, `maxWidth`, `offsetBend.value`                                                                |
| `> 0`          | `INVALID_VALUE`                   | Page `width`/`height`, `flex`/`fr` weight, `aspect`, stroke/border/rule `weight`, `corridorRoute.clearance`, font `size`/`leading`, vector list marker dimensions (for `ThemeSpec.chart` positive dimensions, see `references/themes-assets-and-runtime.md` Section 1) |
| `0..=1`        | `INVALID_VALUE`                   | `box.opacity`, `port.at`, `ratioBend.value`, `connectorLabel.at`, chart `opacity`/`fillOpacity`, gradient coordinates/offsets                                                                                                                                          |
| Chart-specific | `INVALID_CHART` / `INVALID_VALUE` | Chart data limits, format validation, and `donut.innerRadiusRatio` (see `references/charts.md`)                                                                                                                                                                        |

### Control Characters & Blank Strings

- **Control characters (`U+0000..=U+001F`, `U+007F..=U+009F`):** Checked before format rules everywhere (`CONTROL_CHARACTER`). `\n` is allowed inside inline `{ type: "text", text }` runs and multi-line chart-internal display text fields (`references/charts.md` Section 1).

Blank-string validation rules:

| Error code                               | Blank fields                                                                                                               |
| :--------------------------------------- | :------------------------------------------------------------------------------------------------------------------------- |
| `INVALID_VALUE`                          | `bookmark` (plus chart text strings and `sankey` node/link IDs; see `references/charts.md` Section 1)                      |
| `INVALID_CHART`                          | Chart format strings (`valueFmt`, `xValueFmt`, `yValueFmt`, `sizeFmt`, `percentFmt`; see `references/charts.md` Section 1) |
| `INVALID_COLOR`                          | `theme.colors[*]` hex values (see `references/themes-assets-and-runtime.md` Section 1)                                     |
| `INVALID_LINK_URL`                       | `link.href`                                                                                                                |
| `INVALID_IDENTIFIER` (no `#`/whitespace) | `page.id`, `node.id`, `span.id`, `box.anchor`, `port.anchor`, `pageRef.targetId`                                           |
| `INVALID_IDENTIFIER` (non-blank)         | `page.pageNumber`, `node.label`, `image.key`, font family names, theme/token/style IDs and refs                            |
| Allowed                                  | `metadata.*` (normalized to absent/dropped), `list` `marker.suffix`, inline text runs                                      |
