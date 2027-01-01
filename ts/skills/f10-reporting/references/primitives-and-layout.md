# Primitives and Layout Reference

All coordinates and lengths use top-left PostScript points (`1pt = 1/72in`). Inspect full builder and AST types in `node_modules/f10-engine/dist/builders.d.ts` and `dist/spec.d.ts`.

## 1. Authoring Conventions & Shorthands

### `Maybe<T>` Compaction & Canonical Unions

- Compacted arrays: `Maybe<T> = T | null | undefined | false` drops falsy placeholders in structural builder arrays (`document.pages`, `children`, `diagram.connectors`, `bus.branches`, array `labels`, `list`, `table`, inline `runs`, and chart arrays).
- Compacted optional slots: Optional single-node slots (`page.root`, `box.child`, `exhibit` `title`, `subtitle`, and `source`) also drop falsy placeholders, while `""` stays preserved inside inline runs.
- Non-compacted slots: Required single-node slots `diagram.child` and `connectorLabel.node` plus single-item `labels` (`labels: null | false` throws `INVALID_VALUE`) do not compact.
- Non-compacted arrays: Track, gradient, metadata, and theme arrays, raw canonical `ChartSpec` arrays passed to `chart()`, and chart data arrays (`null` marks a line gap) do not compact.
- Tagged unions: All 20 tagged unions use `{ type: "<camelCase>", ... }` with zero extra keys on empty tags (`deny_unknown_fields`).
- Surface defaults: Spacing, `radius`, and `inset` default to `0pt`, `fill` and `stroke` omit, `clip` defaults `false`, `opacity` defaults `1.0`, and stroke `style` defaults `"solid"`.
- Layout slot defaults: `align`, `valign`, and `justify` default to `"start"`, slot size defaults to `"auto"`, and `colSpan` and `rowSpan` default to `1`.
- Connector defaults: Arrows default to `"none"`, edge `route` defaults to `"straight"`, `bend` defaults to `ratioBend(0.5)`, `at` defaults to `0.5`, and `connectorLabel()` or object-form labels lower `offset` with `0` defaults.

### Shorthands & Constructors

| Shorthand         | Accepted forms                                                    | Canonical output                              |
| :---------------- | :---------------------------------------------------------------- | :-------------------------------------------- |
| `EdgesInput`      | `n` \| `[v, h]` \| `[t, r, b, l]` \| `Partial<EdgesSpec>`         | `{ top, right, bottom, left }` (unset -> `0`) |
| `FillInput`       | `string` \| `FillSpec`                                            | `solid` or `linearGradient` `FillSpec`        |
| `CellFillInput`   | `null` \| `string` \| `CellFillSpec`                              | `null` -> `{ type: "none" }` (TS only)        |
| `BoxStrokeInput`  | `{ weight, color, style? }` \| `{ top?, right?, bottom?, left? }` | 4-side `BoxStrokeSpec`                        |
| `AxisLimitsInput` | `[min, max]` \| `{ min, max }`                                    | `{ min, max }` (`f64`-finite)                 |

- Transparent cell fill trap: Never pass `"none"` for a transparent fill (`"none"` resolves as a theme color token in TS, throwing `UNKNOWN_COLOR_TOKEN` unless defined, and fails raw JSON with `INVALID_JSON`).
- Valid transparent cell fills: Pass `null` or `noFill()` in TS builders, or `{ type: "none" }` in raw JSON.
- `noFill()` scope: Valid only on `table` cells, never on `FillSpec` (`INVALID_VALUE` in TS builders, `INVALID_JSON` in raw JSON).
- `BoxStrokeInput` normalization: Accepts `{ weight, color, style: undefined }` (omitting `style`) and omits `stroke` for `{}` or all-`undefined` per-side keys.
- `BoxStrokeInput` errors: Rejects non-plain inputs, mixed uniform and per-side keys, unknown own keys, invalid `style`, or missing or wrong-type `weight` or `color` with `F10Error("INVALID_BOX_STROKE")`; non-finite `weight` throws `INVALID_VALUE`.
- Connector strokes: `StrokeSideSpec` on `edge()` and `bus()` throws `INVALID_VALUE` rather than `INVALID_BOX_STROKE`.
- Fill and edge helpers: `edges()` normalizes `EdgesInput`, `solidFill()` builds solid fills, and `linearGradient()` requires `[0, 1] x [0, 1]` endpoints (`start != end`) with `>= 2` non-decreasing stops in `0..=1`.
- Track helpers: `pt(>= 0)`, `fr(> 0)`, and `autoTrack()` (valid for `grid` rows and `table` columns; rejected in `grid` columns with `INVALID_VALUE` in TS `grid()` and `INVALID_JSON` in raw JSON).

### Node & Inline Span Identity (`NodeSpec.id`, `span.id`)

- Attaching `id`: Attach optional `id?: string` to any of the 12 nodes, `spacer()`, `exhibit()`, or inline `span()` to expose targets in `CompiledDocument.targets()` without changing PDF or PPTX bytes.
- Upfront `id` check: `page()`, `span()`, and node builders check `typeof id === "string"` upfront (`INVALID_VALUE` at `id`).
- Syntax and uniqueness: `NodeSpec.id`, `span.id`, `Page.id`, and `box.anchor` occupy separate namespaces sharing identifier syntax (non-empty, no `#`, whitespace, or control chars).
- Duplicate ID errors: Duplicating a node `id` on the same page (including inside `diagram` label subtrees) throws `DUPLICATE_NODE_ID`; duplicating a `span.id` on the same page throws `DUPLICATE_SPAN_ID`.

#### `BoxWrapperOptions` (`image()`, `chart()`, `exhibit()`)

- Leaf vs wrapper `id`: Passing `{ id }` without `BoxWrapperOptions` attaches `id` directly to the `image` or `chart` leaf or the inner `exhibit` `stack`.
- Moving `id` and `label`: Combining any `BoxWrapperOptions` key wraps the node in an outer `box` and moves `id` and `label` onto that wrapper.
- Keeping leaf sub-targets: Wrap manually as `box({ height }, chart(spec, { id }))` to keep `id` on the inner leaf; setting `id` on an unpainted single-child `box` keeps it visible under `wrappers: "collapsed"`.
- `clip` default: `image()` auto-sets `clip: true` when `radius > 0` and `clip` is omitted, whereas `chart()` and `exhibit()` keep `clip` explicit (`false` unless set).
- `image()` and `chart()` wrapper defaults: Default wrapper `align` and `valign` to `"start"`, so pair `{ width, height }` on `image()` with `align: "stretch", valign: "stretch"` for `fit: "cover"` or `"fill"`.
- `exhibit()` wrapper defaults: Defaults wrapper `align: "stretch"` and omits wrapper `valign` so `flex` bodies still receive remaining height.

## 2. Document & Page Shell

### `PAGE_SIZES` & `pageSize()`

| Preset   | Native size (`pt`) |
| :------- | :----------------- |
| `"16:9"` | `960 x 540`        |
| `"4:5"`  | `540 x 675`        |
| `A4`     | `595.28 x 841.89`  |
| `Letter` | `612 x 792`        |

- `pageSize(preset, orientation?)`: Returns native dimensions when `orientation` is omitted, or swaps to `"portrait"` or `"landscape"` (`INVALID_VALUE` on unknown args).

### `document()`

- `metadata`: Rejects control characters first, normalizes blank `title`, `author`, and `subject` to absent, drops blank `keywords`, and preserves non-blank strings verbatim.
- Required fields: `pages` must stay non-empty after `Maybe` compaction (`EMPTY_DOCUMENT`), `defaultPageSize` requires `width > 0` and `height > 0`, and `defaultTheme` must exist in `themes` or throw `UNKNOWN_THEME`.
- Eager theme validation: Pass 1–2 validate every entry in `themes`, including unreferenced themes.

### `page()`

- Duplicate `root` guard: Setting `root !== undefined` in both `options` and argument 2 throws `INVALID_VALUE` before `Maybe` compaction.
- Theme and root bounds: `theme` activates before `page.fill` and `page.root`; `page.root` measures at `page.size` with stretch semantics (unsized axes `Tight`, explicit `box` or `rule` cross axes `Loose`).
- Page identity: `id` is document-unique (`DUPLICATE_PAGE_ID`) and powers `#targetId` links, `pageRef()`, PDF destinations, and `PageSelector`.
- `pageNumber` and `bookmark`: `pageNumber` overrides the printed number (non-blank, spaces and `#` allowed; emits PDF `/PageLabels` when differing from 1-based index); `bookmark` sets a verbatim non-blank flat PDF `/Outlines` entry.

## 3. `BoxConstraints` Boundedness Law

Every layout call passes independent horizontal and vertical bounds (`Tight(pt)`, `Loose(pt)`, or `Unbounded`). Violating a boundedness requirement emits Pass 3 `UNBOUNDED_SIZE` and recovers so other diagnostics still collect:

- Both axes bounded: `chart` resolves unbounded axes to `0pt` and skips body rendering and chart diagnostics; `layer` resolves unbounded axes to `0pt` and forwards `Unbounded` only on those axes.
- Main axis bounded on `rule`: Requires a bounded main axis except as a direct cross-axis child under single-pass cross-axis stretch (recovers main axis to `0pt`).
- Main axis bounded on `stack` and `row`: Any `flex` child or `justify != "start"` requires a bounded main axis (recovers as `auto` with `justify: "start"`).
- Track axis bounded on `grid` and `table`: Any `fr` track on `grid` or `fr` column on `table` resolves to `0pt` when unbounded (`table` suppresses horizontal `OVERFLOW` only on cells spanning `fr`).
- At least one axis bounded: `image` recovers to `0x0`; `box({ aspect })` without `width`, `height`, or `maxWidth` drops `aspect` and uses intrinsic size.
- Works unbounded on both axes: `text`, `list`, explicit or intrinsic `box`, `diagram` (inherits `child` requirements; labels measure `Unbounded x Unbounded`), all-`auto` `stack` or `row` with `justify: "start"`, and `pt` or `auto`-only `grid` and `table`.
- Container alignment enums: Containers accept `"start"`, `"center"`, `"end"`, or `"stretch"` for horizontal `align` and vertical `valign`.
- Leaf alignment enums: `text` accepts `align` only and `table` accepts `align` and `valign` (`"start"`, `"center"`, or `"end"`); `list` has no alignment field and defaults `"start"`.

## 4. Layout Containers (6)

### `box`

- Border-box sizing: `width` and `height` include `padding` and `stroke`; when `padding + stroke` exceeds bounds, `box` emits `OVERFLOW` and clamps inner space to `0pt`.
- Sizing conflicts: Setting `child !== undefined` in both `options` and argument 2 throws `INVALID_VALUE`; Pass 1 rejects `width` with `maxWidth` and `width` with `height` and `aspect` (`INVALID_BOX_SIZING`).
- `stretch`: `align` or `valign: "stretch"` passes `Tight` only when the box's axis is resolved and the child is unsized on that axis, passing `Loose` under an unsized `Loose` parent.
- `maxWidth`: Caps `Tight` bounds while keeping them `Tight`, and produces `Loose` under `Loose` or `Unbounded`.
- `aspect` with explicit size (`width / height > 0`): Derives the other axis from explicit `width` or `height` and emits `OVERFLOW` if exceeding effective parent bounds including `maxWidth`.
- `aspect` without explicit size: One bounded axis derives the other, two bounded axes fit inside without `OVERFLOW`, and two unbounded axes emit `UNBOUNDED_SIZE`.
- Surfaces and `theme`: `theme` activates before `fill`, `stroke`, and `child`; `radius >= 0` clamps at paint time to `min(w, h) * 0.5`, and `opacity` is `0..=1`.
- Paint order: Evaluates `opacity -> fill -> optional clip -> child -> stroke`.
- Uniform strokes (drawn inward): 4-side uniform strokes paint a closed inset path and fill solid when `weight >= min(w, h)`.
- Partial strokes and `radius`: Partial or non-uniform `stroke` with `radius > 0` fails Pass 1 (`INVALID_BOX_STROKE`).
- Stroke uniformity check: Compares color tokens vs parsed RGBA literals before token resolution (`#112233` matches `#112233ff`, while token `ink` does not match its hex).
- Shared dash patterns: Across `box`, `rule`, `table`, `chart`, and `diagram`, `"dashed"` uses `[4w, 2w]` and `"dotted"` uses `[w, 2w]`.
- `anchor`: Uses `Page.id` syntax (`CONTROL_CHARACTER` on control chars; `INVALID_IDENTIFIER` if blank or containing `#` or whitespace) and stays visible under `wrappers: "collapsed"`.
- `anchor` scope errors: Must stay unique per enclosing `diagram`, throwing `DUPLICATE_ANCHOR`, and is forbidden inside connector label subtrees (`INVALID_DIAGRAM`).
- Spacers and visual leaves: `spacer()`, `vSpacer()`, and `hSpacer()` build childless `box`es (`0` allowed; omitting both `width` and `height` throws `INVALID_VALUE`), and childless `box`es with `fill` or `stroke` count as occupied in layout slack.

### `stack` & `row`

- Slots and gaps: Bare nodes wrap as `autoSlot(node)`; use `flex(weight > 0, node)` for remaining space (`0pt` when `auto + gap` fills the bound) or `spring(weight = 1, label?)` for a flex empty `box`.
- Gap placement: `gap` inserts between every consecutive child including `hRule`, `vSpacer`, and `spring()`.
- Main-axis `auto` sizing: `auto` children measure unbounded on the main axis, emitting horizontal `OVERFLOW` in `row` if too wide.
- Main-axis `Loose` expansion: Under `Loose` main-axis bounds, `stack` and `row` expand to fill the bound whenever any `flex` child or non-`"start"` `justify` exists; `space-between` adds space above `gap` for `>= 2` children.
- Vertical text alignment in `row`: `row` aligns children by line-box bounding boxes rather than typographic baselines, so `valign: "end"` drops smaller text below a larger sibling's baseline.

#### Single-Pass Cross-Axis Stretch

- Eligible children: Under `Loose` or `Unbounded` cross bounds, `row({ valign: "stretch" })`, `stack({ align: "stretch" })`, and `grid` `auto` rows stretch direct unsized `box`es (honoring `maxWidth`, excluding `aspect`) and direct cross-axis `rule`s without re-layout.
- Clamping difference: `row` and `stack` clamp that extent under `Loose`, whereas `grid` `auto` rows measure `Unbounded` vertically and stretch unclamped (emitting `OVERFLOW` if total height exceeds `Loose`).
- Unbounded wrapper trap: Under an `Unbounded` cross axis (`auto`-height `row` in `stack`, or `grid` `auto` row), vertical `flex`, `chart`, or `rule` inside an unsized wrapper `box` still emits `UNBOUNDED_SIZE`, because `stretch` skips child re-layout.

### `grid`

- Column tracks: Pass `cols` (`1..=10_000` integer lowering to equal `fr(1)` tracks, else `INVALID_VALUE`) XOR `columns` of `pt` or `fr` tracks without `auto` columns, throwing `INVALID_GRID` if empty, both, or neither.
- TS shorthands: `cols` and `gap` exist only in TS builders; canonical JSON uses `columns`, `colGap`, and `rowGap` (`colGap` and `rowGap` override `gap` individually).
- Rows: Optional `rows` accepts `pt`, `fr`, or `auto` (`rows: []` throws `INVALID_GRID`); omitting `rows` solves sparse implicit `auto` rows where `rowIdx * rowGap` still applies above pinned rows.
- Positioned items: Wrap positioned items in `gridItem()` using 0-based `u32` `col` and `row` coordinates and spans `>= 1`.
- Pass 1 placement (`INVALID_GRID`): Forbids partial `col` XOR `row` pins, requires all-pinned or all-auto children, requires `rowSpan == 1` in row-major auto mode without hole-filling, and forbids `rowSpan > 1` crossing `auto` or omitted rows.
- Pass 3 placement: Checked on the child: `GRID_OUT_OF_BOUNDS` first (recovering at `(0, 0)`), then `GRID_COLLISION`.

### `layer`

- Inputs: Accepts `layer(children)` or `layer(options, children)` with bare nodes or `layerItem()`.
- Sizing and paint order: Requires both axes bounded (`UNBOUNDED_SIZE` otherwise), fills `(maxWidth, maxHeight)` under `Tight` or `Loose`, and paints back-to-front inside each child's `inset` slot.
- Inset overflow: Inset sums exceeding bounds emit `OVERFLOW` on `layer` (`children[i].inset`) and clamp the child slot to `0pt`.

### `diagram` & Connectors (`edge`, `bus`)

- Builders and option guards: Inspect full `diagram`, `port`, `edge`, `bus`, `busBranch`, route, bend, and `connectorLabel` signatures in `dist/builders.d.ts`; setting `child !== undefined` in both `diagram(options)` and argument 2 throws `INVALID_VALUE`.
- Nested `stroke` required: Unlike `hRule` and `vRule`, `EdgeOptions` and `BusOptions` require nested `stroke: { weight > 0, color, style? }`.
- Branch and label shorthands: `BusOptions.branches` accepts `busBranch()`, `{ to, labels? }`, or a bare `PortSpec`; `labels` accepts a bare `NodeSpec`, `connectorLabel()`, `{ node, at?, segment?, offset? }`, or a `Maybe`-compacted array.
- Pass-through geometry and z-order: `diagram` inherits `child` bounds without outer corridor space, checks connector and label `OVERFLOW` against `child` bounds, and paints `child -> connectors -> labels`; reserve corridor gutters inside `diagram.child`.
- Lexical anchor scope: `box.anchor` (also via `BoxWrapperOptions` on `image`, `chart`, and `exhibit`) registers in the nearest enclosing `diagram`; nested `diagram`s isolate scopes, and neither `box.anchor` nor nested `diagram` may appear inside connector label subtrees.
- `port.at`: Value in `0..=1` (default `0.5`) runs left-to-right on `top` and `bottom` and top-to-bottom on `left` and `right`.
- `edge` elbow routes: Perpendicular `elbow` leaves along `from.side` (`segment 0`) then turns into `to` at `segment 1` without `bend`; opposite `elbow` accepts `ratioBend(0..=1)` defaulting to `0.5` or `offsetBend(>= 0)` outward from `from.side`.
- `edge` corridor routes: `corridorRoute(clearance > 0)` requires `from.side === to.side` and routes past the outermost endpoint.
- Automatic opposite-side alignment: When both `from.at` and `to.at` omit on an opposite-side `edge` with cross-axis anchor overlap, both ports project to the overlap midpoint, collapsing opposite `elbow` into a straight line.
- `bus` routing: Connects `from` to one or more opposite-side `branches` via a shared crossbar (`ratioBend` interpolates to the nearest branch; `offsetBend` measures outward from `from.side`), emitting `1 + 1 + N` non-overlapping segments.
- `bus` arrowheads: `startArrow` draws once on the trunk at `from`, and `endArrow` draws on every branch drop at `branch.to`.
- Composable labels: Labels measure `Unbounded x Unbounded` (wrap in `box({ width })` or `box({ maxWidth })` for wrapping) and center on `(anchorPoint + offset)`.
- Label `at` and `segment`: `at` in `0..=1` (default `0.5`) interpolates along 0-based `segment < logicalSegments`: `1` for `straight` or `bus` trunk and drops, `2` for perpendicular `elbow`, and `3` for opposite `elbow` or `corridor`.
- `bus` label directions: Trunk runs `from (0) -> crossbar (1)` and drops run `crossbar (0) -> branch.to (1)`.
- Multi-segment arc interpolation: Omitting `segment` on multi-segment `edge` routes interpolates by total polyline arc length; pass `segment: 1` to target the middle bar explicitly.
- Pass 1 anchor errors: `DUPLICATE_ANCHOR` fires on duplicate `box.anchor` in one scope; `UNKNOWN_ANCHOR` fires on missing port anchors.
- Pass 1 diagram errors (`INVALID_DIAGRAM`): Fires on self-loop ports, invalid route and side pairs, perpendicular `elbow.bend`, empty, wrong-side, or duplicate-target `bus.branches`, `segment >= logicalSegments`, or `box.anchor` or nested `diagram` inside label subtrees.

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

### `text` & Inline Builders (9 Variants)

- Alignment and wrapping: Under `Unbounded` width, `align` aligns within shaped width; under `Loose`, within `min(shapedWidth, maxWidth)`. Supply a `Tight` width (`stretch` or `box({ width })`) to center or end-align across a wider slot.
- RTL and unbreakable words: `start` and `end` flip for RTL paragraphs, whitespace stays verbatim, and unbreakable words emit horizontal `OVERFLOW`.
- Leading and `sup`: Uniform paragraph `leading` comes from `textStyle`; `sup` renders at `0.65x` size with `-0.35 * size` baseline shift relative to the run's base size without expanding line boxes.

#### Inline Builders

- `textRun()` and bare `string`: Allows `\n`; rejects all other control characters including `\r` and `\t`.
- `strong()`: Applies lexical `strongWeight` (fallback `max(current.weight, 700)`) and `strongColor`.
- `emph()`: Sets `italic: true` without toggling when nested (use `span({ italic: false }, ...)` for upright).
- `sup()` and `link()`: Forbid self-nesting (`NESTED_INLINE`).
- `link()` URLs: Applies lexical `linkColor` and `linkUnderline`; accepts `http://` or `https://` without `@` userinfo, `mailto:` with a single `local@domain` and no `#` before `?`, or internal `#<Page.id>` (`INVALID_LINK_URL` or `UNKNOWN_PAGE_REF`).
- PDF `/Link` omission: Omits annotations on empty or newline-only runs, wrap-trailing whitespace, clipped rects, or `emitDebugPdf`-excluded targets.
- `span()`: When `textStyle` is set, rebases the 7 inline axes plus lexical `strong` and `link` context while keeping enclosing `leading`, outer `sup`, and outer `link`.
- `span()` overrides: Explicit fields override on top of rebased `textStyle`; `style` omits when only `id` is passed.
- `pageNumber()`, `totalPages()`, and `pageRef()`: Resolve statically in Pass 2 (`pageRef` takes `Page.id` without `#`; `INVALID_IDENTIFIER` or `UNKNOWN_PAGE_REF`).

### `list`

- Duplicate-arg guard: Inspect full `ListOptions` in `dist/builders.d.ts`; setting `items !== undefined` in both `options` and argument 2 throws `INVALID_VALUE`.
- Required `subIndent`: `subIndent >= 0` is required in both TS `ListOptions` and canonical JSON even on flat lists without nested `children` (pass `subIndent: 0` or a nesting step).
- Markers: `discMarker(size > 0)`, `squareMarker(size > 0)`, `dashMarker(w > 0, t > 0)`, and `numberMarker()` (defaults `start: 1`, `suffix: "."`; `start >= 1`, `suffix` may be `""`, restarts per sibling group).
- Marker color and validation: Precedence is `markerColor > markerTextStyle.color > color > textStyle.color`; Pass 1 validates `markerTextStyle` eagerly even for vector markers.
- Indents and gaps: Markers sit at `depth * subIndent`, body wraps at `depth * subIndent + indent`, and `itemGap` inserts between every consecutive DFS item.
- Baseline alignment: Vector markers center on half cap height (fallback `0.70 * size`), whereas `number` markers align on the first baseline.
- Empty items and marker overflow: Empty-run items occupy `leading`, `items: []` measures `0x0`, and markers wider than `indent` emit horizontal `OVERFLOW` (`marker exceeds indent`) even under unbounded width.

### `image`

- Key and `fit`: `key` must be non-blank and control-char-free matching `ImageAssets` or `BuiltDocument.assets`; `fit` defaults to `"contain"` (alternatively `"cover"` or `"fill"`).
- Bounded sizing: `Tight x Tight` fills the slot and activates `fit` where `"cover"` crops without `OVERFLOW`, `Loose x Loose` aspect-fits, and mixed `Tight` plus `Loose` clamps without `OVERFLOW` (activating `fit` if clamping alters aspect ratio).
- Unbounded sizing: One bounded axis derives the other; both axes unbounded emits `UNBOUNDED_SIZE`.
- Wrapper defaults: Follows shared `BoxWrapperOptions` per Section 1; `image()` auto-sets `clip: true` when `radius > 0` and `clip` omits, and defaults wrapper `align` and `valign` to `"start"` (use `"stretch"` for `fit: "cover"` or `"fill"`).

### `rule`, `hRule`, and `vRule`

- Required options: `rule()`, `hRule()`, and `vRule()` require `weight > 0` and `color`; `horizontal` runs left to right and `vertical` runs top to bottom.
- Stroke and arrow defaults: `style` defaults to `"solid"`, and `startArrow` and `endArrow` default to `"none"`, accepting `"triangle"`.
- Arrowhead scaling: Active `"triangle"` caps scale from `base = max(weight, 2.0)` with `length = 3.0 * base` and `width = 2.8 * base` (`6.0 x 5.6pt` for `weight <= 2.0pt`).
- Axis sizing: Fills its bounded main axis (`UNBOUNDED_SIZE` if unbounded, except as a direct cross-axis child under single-pass stretch) and takes `max(weight, arrowWidth)` on the cross axis, emitting cross-axis `OVERFLOW` if oversized.
- Fixed-length rules: Wrap in `box({ width })` or `box({ height })`.
- Cross-axis stretching: Keep a stretching `vRule` or `hRule` as a direct child spaced with `gap`, `hSpacer()`, or `vSpacer()`, because wrapping it in an unsized `box` under an `Unbounded` cross axis emits `UNBOUNDED_SIZE` (Section 4).
- Padded cross-axis dividers: Use a direct child `box` with `fill` or a side `stroke` when padding around a stretching divider is needed.

## 6. Pass 1 Numeric & Hygiene Rules

### Numeric Precision & Integer Types

All numbers must be finite (`-0` normalizes to `+0`):

- `f64`: All chart data values including sparse `f64 | null` in `multiScenarioLines` and `lineOverlay`, `bubble.sizeMax`, axis limits (`xLim`, `yLim`, `lineOverlay.axis.yLim`), and numeric mark coordinates, values, and spans.
- `u16` in `1..=1000`: Font `weight` and `strongWeight` (`0` or `1001..=65535` throws `INVALID_VALUE`; negative, fractional, or `> 65535` throws `INVALID_JSON`); `flex`, `fr`, stroke, border, and rule `weight` fields are `f32`.
- Non-negative `u32` (`>= 0`): `grid` `col` and `row`, `connectorLabel.segment` validated upfront in TS builders as `INVALID_VALUE`, and 0-based chart and mark indices.
- Positive `u32` (`>= 1`): `colSpan`, `rowSpan`, `numberMarker.start`, `legendNcol`, and `categoryTickStep`, where `0` throws `INVALID_VALUE`.
- Out-of-range `u32` values: Other negative, fractional, or `> 4_294_967_295` `u32` values fail JSON parsing with `INVALID_JSON` (values overflowing `f32` fail earlier in TS with `INVALID_VALUE`).
- `f32`: All other numeric fields, including signed `connectorLabel.offset` `x` and `y`, negative-allowed `letterSpacing`, and opacity fields.

### Numeric Range Bounds

| Constraint     | Error code                        | Fields                                                                                                                                                                                                                                                                                   |
| :------------- | :-------------------------------- | :--------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `>= 0`         | `INVALID_VALUE`                   | `padding`, `cellPadding`, `headerPadding`, `gap`, `colGap`, `rowGap`, `radius`, `inset`, `pt`, `indent`, `subIndent`, `itemGap`, double-border `gap`, `width`, `height`, `maxWidth`, `offsetBend.value`                                                                                  |
| `> 0`          | `INVALID_VALUE`                   | Page `width` and `height`, `flex` and `fr` weight, `aspect`, stroke, border, and rule `weight`, `corridorRoute.clearance`, font `size` and `leading`, vector list marker dimensions (for `ThemeSpec.chart` positive dimensions, see `references/themes-assets-and-runtime.md` Section 1) |
| `0..=1`        | `INVALID_VALUE`                   | `box.opacity`, `port.at`, `ratioBend.value`, `connectorLabel.at`, chart `opacity` and `fillOpacity`, gradient coordinates and offsets                                                                                                                                                    |
| Chart-specific | `INVALID_CHART` / `INVALID_VALUE` | Chart data limits, format validation, and `donut.innerRadiusRatio` (see `references/charts.md`)                                                                                                                                                                                          |

### Control Characters & Blank Strings

- Control characters: `U+0000..=U+001F` and `U+007F..=U+009F` are checked before format rules everywhere, throwing `CONTROL_CHARACTER`; `\n` is allowed only in inline `{ type: "text", text }` runs and multi-line chart display text (`references/charts.md` Section 1).

Blank-string validation rules:

| Error code                                  | Blank fields                                                                                                               |
| :------------------------------------------ | :------------------------------------------------------------------------------------------------------------------------- |
| `INVALID_VALUE`                             | `bookmark` (plus chart text strings and `sankey` node and link IDs; see `references/charts.md` Section 1)                  |
| `INVALID_CHART`                             | Chart format strings (`valueFmt`, `xValueFmt`, `yValueFmt`, `sizeFmt`, `percentFmt`; see `references/charts.md` Section 1) |
| `INVALID_COLOR`                             | `theme.colors[*]` hex values (see `references/themes-assets-and-runtime.md` Section 1)                                     |
| `INVALID_LINK_URL`                          | `link.href`                                                                                                                |
| `INVALID_IDENTIFIER` (no `#` or whitespace) | `page.id`, `node.id`, `span.id`, `box.anchor`, `port.anchor`, `pageRef.targetId`                                           |
| `INVALID_IDENTIFIER` (non-blank)            | `page.pageNumber`, `node.label`, `image.key`, font family names, theme, token, and style IDs and refs                      |
| Allowed                                     | `metadata.*` (normalized to absent or dropped), `list` `marker.suffix`, inline text runs                                   |
