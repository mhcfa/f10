# Diagnostics, Audit, Export, and CLI Reference

`CompiledDocument` inspection, caption audit, and emit API, `RasterSession` animated RGBA8/PNG and transition rendering, Markdown layout maps, X-ray debug PDFs, Pass 3 `DiagnosticCode`s, fail-fast `ErrorCode`s, the `f10` CLI, and editable PPTX authoring guidance.

## 1. `CompiledDocument` API

```ts
using compiled = compile(doc); // or try { ... } finally { compiled.dispose(); }
```

- `diagnostics(): readonly Diagnostic[]`: Returns cached, frozen, deterministically sorted Pass 3 diagnostics.
- `hasErrors(): boolean`: Returns `true` if any diagnostic has `severity === "error"`.
- `summary(): DocumentSummary`: Returns a cached, frozen summary:
  - Fields: `{ title?, pageCount, nodeCount, errorCount, warningCount, canEmitPdf, diagnosticsByCode, pages: readonly PageSummary[] }`.
  - `title`: Omitted (`undefined`) when `metadata.title` is absent or blank (normalized in Pass 1), matching `toMarkdown("layout")`'s `# Document` fallback.
  - `PageSummary`: `{ page (1-based), pageId?, pageNumber: string, bookmark?, theme, size: { width, height }, nodeCount, errorCount, warningCount }`.
  - `diagnosticsByCode`: Includes only non-zero entries in `DiagnosticCode` enum order.
  - PPTX readiness: Verify `summary.errorCount === 0` and uniform `summary.pages[].size` within `72..=4032pt` (`DocumentSummary` keeps `canEmitPdf` unchanged).
- `targets(): DocumentTargets`: Returns a cached, deep-frozen, deterministic AST-order target inventory across every page, succeeding even when Pass 3 emits hard errors:
  - `PageTargets`: `{ page (1-based), pageId?, size: { width, height }, nodes: readonly NodeTargetInfo[] }` listing every named (`id`-bearing) node in AST pre-order.
  - `NodeTargetInfo`: `{ id, kind, astPath, label?, rect: { x, y, width, height }, detail? }`.
  - Composite `detail` (`TargetNodeDetail`) attaches to named `chart`, `table`, `list`, and `diagram` nodes:
    - `chart`: `{ type: "chart", preset, categories, series, marks, sankeyStages?, targets }` pairing each authored-order `ChartTarget` (16-variant union) with optional `label` and emitted `hasShape`/`hasLabel` flags (`false`/`false` on skipped or error-recovered charts).
    - `table`: `{ type: "table", headerRows, bodyRows, columns }` with normalized `firstCellText`, `TableRowKind`, and bottom-up single-span `headerText`.
    - `list`: `{ type: "list", items }` in DFS pre-order with 0-based `index`, `depth`, and normalized `text`.
    - `diagram`: `{ type: "diagram", connectors }` listing `edge` and `bus` connectors, anchor names, branch targets, and connector-label `elementId`s.
- `toMarkdown(view: "layout" = "layout", options?: MarkdownOptions): string`:
  - `options`: `{ pages?: readonly PageSelector[], wrappers?: "collapsed" | "expanded" }`. Unknown keys or invalid `wrappers` throw `INVALID_JSON`; unsupported `view` throws `INVALID_VALUE`.
  - `PageSelector`: 1-based integer (`1..=4294967295`) or `Page.id` string, deduplicated in ascending page order. Out-of-range integers, `""`, or unknown IDs throw `INVALID_PAGE_SELECTOR`; malformed numbers (`0`, `-1`, `1.5`, `> 4294967295`, `NaN`/`Infinity`) throw `INVALID_JSON`.
  - Explicit `pages: []` returns only the 2-line document header with whole-document totals.
  - `wrappers: "collapsed"` (default) transitively collapses **unpainted** (no `fill` or `stroke`), unlabeled, unnamed (no `id`), unanchored, diagnostic-free single-child wrapper `box`es while preserving slot tags and `maxWidth`-capped inner bounds across both `toMarkdown("layout")` and `emitDebugPdf()`. Painted (`fill` or `stroke`, including per-side hairlines), named (`id`), anchored (`box.anchor`), and childless `box`es stay visible with their outer/inner bounds and debug outlines (without double-reporting slack on their child). Pass `"expanded"` to show every wrapper.
- `emitPdf(): Uint8Array`: Emits deterministic PDF 1.7 bytes. Zero-arg and repeatable; throws `EMIT_BLOCKED` on any `"error"` diagnostic (advisory `"warning"` allowed) and `PDF_EMIT_FAILED` on coordinate/emitter failure.
- `emitDebugPdf(options?: DebugPdfOptions): Uint8Array`: Emits a permissive pasteboard-framed X-ray PDF (`(pageW + 48pt) x (pageH + 60pt)`, `24pt` side/bottom bleed, `36pt` top band with `22pt` status bar) even when Pass 3 errors exist.
  - Accepts `{ pages?, wrappers? }`; unknown keys or malformed selectors throw `INVALID_JSON`, and empty `pages: []` throws `INVALID_PAGE_SELECTOR`.
  - Remaps `/PageLabels`, `/Outlines`, `/Names /Dests`, and internal `#targetId` links onto emitted pages, dropping links targeting excluded pages.
- `emitPptx(options?: PptxOptions): Uint8Array`: Emits deterministic OOXML `.pptx` bytes; repeatable alongside `emitPdf()` on the same handle. Accepts `{ fontMap?: Readonly<Record<string, string>> }` (unknown keys or non-string values throw `INVALID_JSON`). Validates preconditions in order:
  1. Disabled PPTX feature (`!hasPptxSupport()`) -> `PPTX_EMIT_FAILED`.
  2. Invalid `fontMap` (blank key/target, control char, XML 1.0 illegal `U+FFFE`/`U+FFFF`, or case-insensitive duplicate keys) -> `INVALID_PPTX_OPTIONS`.
  3. Any Pass 3 hard error (`errorCount > 0`) -> `EMIT_BLOCKED`.
  4. Mixed page sizes across pages or dimensions outside `72..=4032pt` (`1..=56in`) -> `PPTX_EMIT_FAILED`.
- `checkCaptions(request: CaptionCheckRequest): CaptionCheckReport`: Hermetically audits caption cues against the compiled document's snapshotted `FontSet` and `defaultTheme` body font stack (`system_fonts: false`, `ref_scale = min(canvasWidth, canvasHeight) / 540` so 720p and 1080p wrap identically). Succeeds even when Pass 3 emits hard errors or `hasRasterSupport() === false`:
  - `request`: `{ canvasWidth (1..=16384), canvasHeight (1..=16384), mode: "none" | "outerBar" | "safeZone", style?, maxLines? (default 2), entries: readonly [{ id?, text, mode?, style? }] }`. Malformed canvas dimensions, non-finite numbers, invalid `SafeZoneRect` bounds, unknown `fontFamilies`, bad hex colors, or forbidden control characters throw `INVALID_CAPTION_OPTIONS`; unknown keys or wrong JSON types throw `INVALID_JSON`.
  - Returns a deep-frozen `{ hasErrors, errorCount, warningCount, entries, diagnostics }` report using `CAPTION_DIAGNOSTIC_CODES` (guard: `isCaptionDiagnosticCode`): `MISSING_GLYPH` (`error`), `CAPTION_LINE_LIMIT_EXCEEDED` (`warning`), and `CAPTION_OVERFLOW` (`warning`).
- `rasterSession(options?: RasterOptions): RasterSession`: Opens an owned pure-Rust rasterizer handle (`tiny-skia` + `skrifa` + `resvg`) sharing compiled state independently of `CompiledDocument`.
  - Options: `{ size?: { type: "scale", scale } | { type: "canvas", width, height } }`. Default is `{ type: "scale", scale: 2.0 }` (144 DPI); `canvas` scales pages uniformly with centered `contain` fit, `Page.fill`-matched mattes, and MediaBox clipping. Unknown keys or malformed/non-finite values throw `INVALID_JSON`.
  - Preconditions (checked in order):
    1. Disabled raster feature (`!hasRasterSupport()`) -> `RASTER_EMIT_FAILED`.
    2. Invalid `RasterOptions` (`scale <= 0` or `> 64`, zero or `> 16384` edge, or canvas `> 256 MiB`) -> `INVALID_RASTER_OPTIONS`.
    3. Any Pass 3 hard error (`errorCount > 0`) -> `EMIT_BLOCKED` (advisory warnings allowed).
  - Session methods (reusing per-session glyph, image, chart-text, dashed-path, caption, pixmap, and transition scratch caches):
    - `pagePixelSize(page: PageSelector): PixelSize` — returns resolved `{ width, height }` in pixels.
    - `renderFrame(page: PageSelector, state?: FrameState): RasterFrame` — returns `{ width, height, data }` as opaque `#FFFFFF`-backed straight RGBA8 (`alpha === 255` everywhere). Omitted, empty, or identity `state` produces byte-identical resting output.
    - `renderPng(page: PageSelector, state?: FrameState): Uint8Array` — encodes deterministic PNG bytes matching `renderFrame(page, state)` pixel-for-pixel.
    - `renderTransition(fromPage: PageSelector, toPage: PageSelector, transition: TransitionSpec): RasterFrame` and `renderTransitionPng(fromPage: PageSelector, toPage: PageSelector, transition: TransitionSpec): Uint8Array` — composites `kind: { type: "fade" } | { type: "slide", direction: "left" | "right" | "up" | "down" }` (`progress` in `0..=1`) with optional `fromState`, `toState`, and stationary `caption` (`outerBar` / `safeZone`). Rejects `fromState.caption` or `toState.caption` with `INVALID_FRAME_STATE` and mismatched `scale`-mode page pixel sizes with `RASTER_EMIT_FAILED`.
  - `FrameState` (`{ overrides?, emphasisBoxes?, caption? }`):
    - `overrides`: Address `node`, `chartRole`, `chart` (`ChartTarget` + optional `ChartPart`), `tableHeaderRow`, `tableBodyRow`, `tableColumn`, `listItem`, `diagramConnector`, `diagramBusBranch`, and `diagramConnectorLabel`. Supports isolated tight-bbox `opacity`, affine/baseline-anchored `transform` (`Transform2D`), `clip` (`rect` or directional `wipe`), `strokeReveal` (geometric arc-length and pre-dashed `0 px` drift plus `bus` fan-out on `rule`, chart strokes, and connectors), `textReveal` (RTL/BiDi-safe logical `char`/`word`/`line`/`byteOffset` typewriter with optional `cursor`), and `imageTransform` (`kenBurns` scale/pan clipped inside `image` slots).
    - `emphasisBoxes`: Draws post-page stroked/filled highlight boxes around a `target` or explicit page `rect`.
    - `caption`: Burns in hermetic `outerBar` (reserves bottom bar and `contain`-scales the inner page viewport with `Page.fill`-matched mattes) or aspect-aware `safeZone` backdrop pill captions.
    - Validation errors: Unknown target IDs, wrong node kinds, out-of-bounds indices, duplicate targets, incompatible override fields, non-finite numbers, or out-of-range values throw `INVALID_FRAME_STATE`; invalid `caption` styles or text throw `INVALID_CAPTION_OPTIONS`; unknown keys throw `INVALID_JSON`; out-of-range or unknown `page` throws `INVALID_PAGE_SELECTOR`; resolved frames exceeding `16384px` per edge or `256 MiB` throw `RASTER_EMIT_FAILED`.
- Disposal: `CompiledDocument` and `RasterSession` expose idempotent `dispose()` and `[Symbol.dispose]()`, and `.disposed` never throws. Active `RasterSession` handles remain valid after `compiled.dispose()`; calling methods on a disposed handle throws `F10Error("HANDLE_DISPOSED")` (no `astPath`).

### Reading `toMarkdown("layout")` Output

- Header lines: `# <title>` (`# Document` when `metadata.title` is omitted or blank) and `Pages: N | Nodes: N | Errors: N | Warnings: N | Emit PDF: ok|blocked` (whole-document totals).
- Scoped `## Diagnostics` section: Omitted when 0 diagnostics fall on selected pages (page-less diagnostics drop when `pages` filters output). Shared format across `layout`, `summary`, and strict `render` stderr (`label` overrides `ancestorLabel`):
  `- [<severity>][ Page <n>][ (\`<pageId>\`)] \`<CODE>\`[ \`<astPath>\`][ (\`<label>\`) | (in \`<ancestorLabel>\`)]: <message>`
- Per-page tree (`## Page <n>`):
  - Page summary line prints `Canvas: <W>x<H>pt | Theme: <id> | Nodes: N | Errors: E[ | Warnings: W][ | Fill: <kind>]` (`| Warnings: W` appears only when `warningCount > 0`).
  - Prints node kind, slot tags, optional node `id` (`| id=<id>`, immediately after `[<x>,<y> <w>x<h>pt]` and before `| theme=<id>`), `box` anchor cues (`| anchor=<id>`), `diagram` cues (`| connectors: N | anchors: A[ | collisions: C]`), run-length-encoded `grid` tracks (explicit and dense `0..k` implicit rows; sparse implicit rows print `r<idx>:<h>pt`), `table` column tracks, text line counts, wrapped-cell counts, image crop/letterbox cues, `rule` style and active arrow cues (`| arrows: start=triangle`, `| arrows: end=triangle`, or `| arrows: start=triangle, end=triangle`), and chart cues.
  - Appends trailing suffixes in fixed order: `| slack: ...` -> `| overflow: ...` -> `| !CODE` -> `| "<preview>"` (`text` leaves only, 48 chars + `...`).
- Diagram connector telemetry (listed under each `diagram` node after its `child` subtree):
  - `[conn i] edge`: `<from> -> <to> | <straight|elbow|elbow(...)|corridor(...pt)>[ (projected)] | (<x1>,<y1>) -> (<x2>,<y2>) | <collapsed|1 seg|K segs via ...>[ | arrows: ...][ | !OVERFLOW][ | !CONNECTOR_COLLISION]` (joined with `, ` when both occur).
  - `[conn i] bus`: `<from> -> [<targets...>] | <bend> | (<x>,<y>) bar <x|y>=<coord>pt[ [<lo>..<hi>]] | <drawn>/<total> segs[ | arrows: ...][ | !OVERFLOW][ | !CONNECTOR_COLLISION]` (joined with `, ` when both occur).
  - Label subtrees indent directly under their owning connector with slot tags `[conn i label j]` (for `edge` labels and `bus` trunk labels) and `[conn i branch b label j]` (for `bus` branch labels). Colliding `LabelLabel` pairs also print `| !CONNECTOR_COLLISION` on both label roots and stay uncollapsed under `wrappers: "collapsed"`.
- `| slack: +<v>pt v, +<h>pt h`:
  - Reports partitioned unused space on active axes (`>= 0.1pt`; only `row` reports `+h`).
  - Painted childless `box`es (`fill`/`stroke`) count as occupied at outer bounds, explicitly sized empty boxes (`spacer()`) keep their dimensions, and unsized unpainted empty boxes (`spring(1)`) stay `0x0`.
  - Vertical slack propagates across collapsed shrink-wrapped `box`es wrapping slack-reporting children (`row` under a collapsed `box` gains horizontal slack; `grid`/`layer`/`rule`/empty `box` drop vertical slack).
- `| overflow: +<h>pt h, +<v>pt v`: Reports half-away-from-zero tenths (`0.1pt`) where occupied content exceeds bounds by `>= 0.05pt`. Matches geometric `Diagnostic.message` and debug pills except on narrow interior `table` cell overruns or non-geometric `list` marker-gutter / `layer`-inset / `rule` cross-axis / oversized-explicit-`box` / `< 0.05pt` (`by <0.1pt`) diagnostics.
- Chart audit cues (fixed 13-cue order): `| <preset> | plotBox: <W>x<H>pt[ (L<l> T<t> R<r> B<b>)][ | x: [<min>, <max>]][ | y: [<min>, <max>]][ | y2: [<min>, <max>]][ | xTicks: <rendered>/<total>][ | legend: <loc> (<rows>r) | legend: <cornerLoc>[ (overlaps series)]][ | segLabels: <fitted>/<drawn>][ | endLabels: <total>[ (<displaced> displaced, max <shift>pt)]][ | minBand: <h>pt][ | r: <R>pt[ | sliceLabels: <in>in/<out>out]][ | stages: <S> | nodes: <N> | links: <L> | colGap: <g>pt | minNode: <h>pt[ | minLabelGap: <c>pt][ | displaced: <d>/<N> (max <m>pt)][ | skipOcclusions: <k>]][ | groups: <G> | groups: <drawn>/<G> drawn][ | tiles: <T> | tiles: <drawn>/<T> drawn][ | groupLabels: <fitted>/<G>[ (<details>)]][ | tileLabels: <fitted>/<T>[ (<details>)]][ | minTile: <d>pt][ | compact(<narrow|short|narrow, short>)][ | clipped]`.
  - `plotBox` margins `(L<l> T<t> R<r> B<b>)`: Derived viewport-minus-`plotBox` insets across all 17 presets (including `CHART_TOO_SMALL`), omitted iff the node has `UNBOUNDED_SIZE` (1-axis or 2-axis) or a bounded `0x0` viewport.
  - Axis domains (`x`, `y`, `y2`): Raw `-0`-normalized solved bounds in data units (ignoring `valueFmt`; magnitudes `>= 1e15` or non-zero `< 1e-6` use scientific notation). Vertical presets emit `y` (plus `y2` with a secondary `lineOverlay`), horizontal presets emit `x`, `scatter`/`bubble` emit `x` then `y`, and `pie`/`donut`/`treemap`/`groupedTreemap`/`sankey` omit domains.
  - `xTicks: <rendered>/<total>`: Emitted on rendered vertical Cartesian charts only when `categoryTickStep` thins ticks (`1 <= rendered < total`; omitted when `rendered == total`, including `step == 1` and 1-category charts with `step > 1`).
  - `legend`: Tracks the rendered series legend (`legendLoc`); external edges (`top`/`bottom`/`right`) report row counts (`(<rows>r)`), while Cartesian/XY corner cards (`upperLeft`/`upperRight`/`lowerLeft`/`lowerRight`) append `(overlaps series)` when intersecting primary series geometry (`bubble`'s separate `sizeLegendLoc` appears in `plotBox` margins only).
  - `segLabels: <fitted>/<drawn>`: Emitted on rendered stacked bar charts when `segmentLabels: "fit"` (`0/0` if zero segments draw).
  - `endLabels` & `minBand`: `multiScenarioLines` and `stackedArea` emit `endLabels: <total>` for right-edge PAV labels (omitted when `"none"` or when all `multiScenarioLines` series end early), appending `(<displaced> displaced, max <shift>pt)` when any label shifts `> 1pt` (matching connector emission). `stackedArea` also emits `minBand: <h>pt` (minimum across series of each series's peak visible band height inside `[yMin, yMax]`, omitted when all series are zero or wholly clipped).
  - `r: <R>pt` and `sliceLabels: <in>in/<out>out`: Emitted on rendered `pie`/`donut` charts (`sliceLabels` omitted when `"none"`).
  - `sankey` cues: Emits `stages`, `nodes`, `links`, `colGap`, and `minNode`, plus `minLabelGap` on `>= 3`-stage labeled charts (minimum interior label clearance to the next stage's bar column, negative when overlapping), `displaced: <d>/<N> (max <m>pt)` when any node label center shifts outside its bar `[y, y + h]`, and `skipOcclusions: <k>` when visible skip-stage ribbons cross behind intermediate node bars.
  - `treemap` / `groupedTreemap` cues: Emits `groups` (on `groupedTreemap`) and `tiles`, switching to `<drawn>/<total> drawn` when sub-`f32` quantization drops items; `groupLabels` and `tileLabels` (omitted when `"none"`) append `(<full> full, <name_only> name-only)` when multi-part modes degrade to name-only and/or `omitted: "<label>" <pct>[, ...][, +<rest> more]` (top 3 by descending grand-total share, tenths with `<0.1%` floor, 24-char inline truncation); `minTile: <d>pt` reports the minimum width/height across drawn tiles.
  - `compact(...)` & `clipped`: `compact` prints `narrow`, `short`, or `narrow, short` when active; `clipped` fires when explicit `xLim`/`yLim` clips plotted data or marks (`references/tables-and-charts.md`).
  - Failure states: `CHART_TOO_SMALL` prints `plotBox` with `(L T R B)` margins (except bounded `0x0` viewports), solved Cartesian/XY domains, and `compact(...)` without `xTicks`/`legend`/`segLabels`/`endLabels`/`minBand`/`r`/`sliceLabels`/`sankey`/`treemap`/`clipped`; `UNBOUNDED_SIZE` prints `plotBox: 0x0pt` with no margins or trailing chart cues.

### X-Ray Debug Overlays (`emitDebugPdf`)

- Guides & slack: Cyan hatched fills mark partitioned slack regions; guide lines mark containers, padding, `grid` tracks (including sparse implicit rows), and dashed chart `plotBox`es. Default `wrappers: "collapsed"` keeps painted (`fill` or `stroke`), named (`id`), and anchored (`box.anchor`) single-child `box`es outlined while collapsing unpainted layout-only wrappers (`wrappers: "expanded"` also outlines unpainted wrappers and unlabeled leaves).
- Diagram overlays: Draws teal scope frames around `diagram` bounds, deduplicated teal port diamonds, teal `#<anchor>` pills on anchored `box`es, and amber highlights and pills for colliding segments, obstacles, labels, and overlap rects. Warning-only pages keep the dark-slate status header displaying `N warning(s): CONNECTOR_COLLISION`.
- Diagnostic markers: Red hatches + solid red border (`OVERFLOW`), dashed amber outlines or `0pt`/off-bounds crosshairs (`UNBOUNDED_SIZE`), translucent crimson fills + solid border (`GRID_COLLISION`), dashed crimson outlines or crosshairs (`GRID_OUT_OF_BOUNDS`), amber outlines (`MISSING_GLYPH`, `CHART_LABEL_COLLISION`, `CONNECTOR_COLLISION`), and red outlines (`CHART_TOO_SMALL`).
- Pill badges: Nudge up to 6 vertical steps per direction; diagnostic/label pills fall back to base position while slack pills omit when crowded (`ancestorLabel` does not duplicate badges inside labeled ancestors). Without a single registered font covering ASCII `0x20..=0x7E`, status text and all pills omit while vector overlays remain.

## 2. Pass 3 Diagnostics (`DIAGNOSTIC_CODES`, 8 Codes)

```ts
interface Diagnostic {
  readonly code: DiagnosticCode;
  readonly severity: "error" | "warning";
  readonly page?: number; // 1-based physical index
  readonly pageId?: string;
  readonly nodeId?: number; // 0-based u32
  readonly astPath?: string; // 0-based JSON path
  readonly label?: string;
  readonly ancestorLabel?: string; // nearest labeled ancestor when label is absent
  readonly message: string;
}
```

Check codes with `isDiagnosticCode(value)`. Compiler diagnostics never set both `label` and `ancestorLabel`, and sort deterministically (breaking ties on `ancestorLabel` right after `label`). Seven codes emit at `severity: "error"` (blocking strict emit); `CONNECTOR_COLLISION` emits at advisory `severity: "warning"`:

- `OVERFLOW` (`error`): Content, `box` insets, `rule` cross-axis extent (`weight` or active arrowhead width), fixed tracks, `list` markers, or `diagram` connector/label bounds (`> 1e-3pt` outside `diagram` bounds) exceed bounds (including `box` insets exceeding explicit size or `list` markers exceeding `indent` under unbounded parents). Reports tenths (`+<X>pt`, or `by <0.1pt` below `0.05pt`) with cues `(~N line/lines)` on `text`, `(children[i].inset)` on `layer`, and `(marker exceeds indent)` on `list`.
  - Fix: Widen/heighten slot, wrap `row`/`stack` children in `flex`, reduce padding/gap/stroke/size/leading/inset, shrink `pt` tracks, lower `rule.weight` (or allow `>= 5.6pt` cross-axis clearance for arrowed rules), increase `list.indent`, or reserve gutter padding for `diagram` corridors and labels.
- `UNBOUNDED_SIZE` (`error`): Size-requiring primitive received an unbounded axis (`references/primitives-and-layout.md` Section 3 for trigger and recovery rules).
  - Fix: Bound via `flex(weight, node)`, `box({ width/height/maxWidth })`, or `fr`/`pt` tracks, or remove `flex`/`fr` and set `justify: "start"`.
- `GRID_COLLISION` (`error`): Overlapping pinned cell ranges in `grid` (attributed to the later colliding child). Fix by adjusting coordinates/spans or switching to auto-placement.
- `GRID_OUT_OF_BOUNDS` (`error`): `grid` item extends past `columns` or explicit `rows` (attributed to the offending child). Fix by shrinking coordinates/spans, adding tracks, or omitting explicit `rows`.
- `MISSING_GLYPH` (`error`): Unmapped codepoint or unmatched font stack, deduplicated per node (`missing glyph: U+XXXX`, `missing glyphs: ...` for 2–8, `missing N unique glyphs: ... (+K more)` above 8).
  - Fix: Register fallback fonts (`FontSet`, `--font`/`--font-dir`) and append via `appendFallbackFonts`/`withFallbackFonts`, or replace unsupported characters.
- `CHART_TOO_SMALL` (`error`): Inner `plotBox` `< minPlotSize`, polar circle diameter `< min(minPlotSize.width, minPlotSize.height)`, polar or treemap `right` legend taller than vertical viewport minus outer padding, or `sankey` plot width/height insufficient for minimum column/node gaps. Clears the chart body and skips `CHART_LABEL_COLLISION`.
  - `MISSING_GLYPH` parity: Even under `CHART_TOO_SMALL`, Pass 3 still reports `MISSING_GLYPH` for frame/axis/legend text (including secondary axis ticks/label, rendered `lineOverlay` legend labels, and rendered `bubble` size legends when `sizeLegendLoc !== "none"`).
  - Pre-measured labels also preserve `MISSING_GLYPH` parity: `multiScenarioLines` / `stackedArea` endpoints, explicit-`yLim` vertical bar labels/totals, horizontal/stacked-horizontal/`footballField` labels, `segmentLabels: "fit"` nonzero labels, `scatter`/`bubble` `point.label`, in-domain `growthArrow` pills, `pie`/`donut` slice labels, legend labels, and `centerValue`/`centerLabel`, `treemap`/`groupedTreemap` enabled tile labels, group headers, and visible legend labels, and `sankey` enabled node labels and stage headers.
  - Fix: Enlarge chart slot, move/hide legend (or raise `legendNcol`), switch polar `labelPlacement`, disable `endLabels`/`nodeLabels`, shorten labels, or lower `minPlotSize`/chart typography.
- `CHART_LABEL_COLLISION` (`error`): Aggregated per chart when chart labels, legends, or callouts collide or exit viewport bounds:
  - Prefixes: `"chart value labels overlap"` (bar/bridge/footballField presets with `showValues: true`, or stacked bars with `showTotals: false, segmentLabels: "fit"`), `"chart total labels overlap"` (stacked bars with `showTotals: true, segmentLabels: "none"`), `"polar chart labels collide"` (`pie`/`donut`), `"treemap chart labels collide"` (`treemap`/`groupedTreemap`), `"sankey chart labels collide"` (`sankey`), and `"chart labels overlap"` (all other Cartesian/XY cases including `scatter`/`bubble`).
  - Actionable culprit suffixes: Every counted reason clause appends ` [<item1>, <item2>, <item3>, +<rest> more]` (deterministic order, capped at 3 items, inline-normalized and `\`/`"`-escaped text truncated after 24 Unicode chars with `...`). Uncounted boolean clauses (`"legend card outside chart bounds"`, `"primary and secondary axis labels overlap"`) omit `[...]`.
  - Cartesian & XY labels and legends: Checks primary and inline mark labels against each other (`"{a}" vs "{b}"`), legends (corner cards, external legends, `bubble` size legends), axis/tick labels, and viewport bounds (`"{text}"`), plus primary vs secondary `axisLabel` (`"primary and secondary axis labels overlap"`) and adjacent rendered vertical category tick pairs (`"{n} overlapping category tick pair/pairs [\"{a}\" vs \"{b}\", ...]"` on vertical Cartesian presets).
  - Cartesian & XY legend bounds: Checks corner legend cards (`"legend card outside chart bounds"`) and external legend entries including `bubble` `sizeLegend` titles/samples (`"{n} legend entry/entries outside chart bounds [\"{entry_label}\", ...]"`) against chart viewport bounds.
  - Cartesian & XY geometry: Checks primary bar labels against non-host series bars across all 8 bar presets including adjacent `footballField` midpoint diamonds (`"{n} label(s) overlapping bars [\"{text}\", ...]"`), and primary labels still hitting `lineOverlay` markers after relocation (`"{n} label(s) overlapping lineOverlay markers [\"{text}\", ...]"`).
  - Callouts: Checks `callout`/`xyCallout` cards for residual overlap (`"{callout_text}" -> <kinds>` joining overlapping obstacle kinds in fixed order `label`/`legend`/`axis`/`series` with `/`), viewport exit (`"{callout_text}"`), and leaders or anchor dots overlapping labels (`"{n} callout(s) with leader or anchor overlapping labels [\"{callout_text}\", ...]"`).
  - Polar (`pie`/`donut`): Checks slice label overlaps (`"{a}" vs "{b}"`), legend overlaps, viewport exit, external legend entry exit, outside leaders hitting non-host slice labels, `labelPlacement: "inside"` wedge overflow, and `donut` `centerValue`/`centerLabel` overflowing inner safe radius (all 7 clauses include `["{text}", ...]` / `["{a}" vs "{b}", ...]`).
  - Treemap (`treemap`/`groupedTreemap`): Checks external legend entries against chart viewport bounds (`"{n} legend entry/entries outside chart bounds [\"{entry_label}\", ...]"`). Silently omitted tiny tile and group labels never emit `CHART_LABEL_COLLISION`.
  - Sankey (`sankey`): Checks effective node label AABBs (backdrop pill when present) against other node labels (`"{a}" vs "{b}" (stage {s})` or `"{a}" (stage {sa}) vs "{b}" (stage {sb})`), node bars (`"{label}" (stage {s}) -> stage {bar_s}` using first stage-major hit), stage headers, and viewport bounds, plus stage header pairs (`"{a}" (stage {sa}) vs "{b}" (stage {sb})`), header-vs-bar hits, and header viewport exit (`"{text}" (stage {s})`, all stages 0-based).
  - Not checked on Cartesian/XY charts: Value tick-vs-tick, horizontal Y-category tick-vs-tick, frame-vs-legend, and frame-vs-viewport overlaps.
  - Fix: Enlarge chart slot, set `categoryTickStep` on dense vertical category axes, shorten/omit labels, adjust `yLim`/`xLim`/`legendLoc`/`sizeLegendLoc`/`marks`/`innerRadiusRatio`, switch `labelPlacement` or `nodeLabels`, disable `sliceLabels`/`endLabels`/`showValues`/`showTotals`/`segmentLabels`, or lower chart typography.
- `CONNECTOR_COLLISION` (`warning`): Advisory post-routing `diagram` audit checking 3 collision kinds (`SegmentObstacle`, `LabelObstacle`, `LabelLabel`) with `1e-3pt` tolerance. Non-blocking for `emitPdf()`/`emitPptx()`/`rasterSession()` and CLI exit `0`.
  - Exclusions & obstacle bounds: Excludes only proper enclosing ancestors (e.g. painted swimlanes or wrapping `group` containers); non-ancestor endpoints still warn if a segment pierces their interior (`> 1e-3pt`) or a label overlaps them, segments also check sibling connectors' labels (`entry.connector_index != conn_idx`), `text` obstacles use exact visible-line ink bounds (so stretched `Tight` headings never block empty side channels), painted-card hits stop descending to avoid child spam, and culprits cap at 3 items with `, +K more`.
  - Fix: Widen gutters or spacers (`gap`, `colGap`, `vSpacer`, or `padding` inside `diagram.child`), adjust `port.side`/`port.at`, `bend`, or `corridorRoute` clearance, or offset/shorten connector labels.

## 3. Fail-Fast Errors (`F10Error` & 47 `ERROR_CODES`)

```ts
class F10Error extends Error {
  override readonly name = "F10Error";
  readonly code: ErrorCode;
  readonly astPath?: string; // own property present iff defined
  constructor(code: ErrorCode, message: string, options?: F10ErrorOptions); // { astPath?, cause? }
}
```

`ERROR_CODES` (47) concatenates `CORE_ERROR_CODES` (43, mirroring `f10-core`) and `RUNTIME_ERROR_CODES` (4 TS lifecycle codes). Guards: `isF10Error`, `isErrorCode`, `isCoreErrorCode`, `isRuntimeErrorCode`. Structured WASM `{ name: "F10Error", code }` payloads rehydrate into `F10Error` preserving `cause`:

- Geometry & JSON: `INVALID_GEOMETRY`, `INVALID_JSON`, `INVALID_VALUE`, `CONTROL_CHARACTER`, `INVALID_IDENTIFIER`, `INVALID_COLOR`.
- Fonts (`FontSet` / Pass 1–2): `EMPTY_FONT_DATA`, `INVALID_FONT`, `FONT_REGISTRY_CAPACITY_EXCEEDED`, `UNKNOWN_FONT_ROLE` (Pass 1–2 and TS theme helpers), `UNKNOWN_FONT_FAMILY`.
- Document & refs: `EMPTY_DOCUMENT`, `DUPLICATE_PAGE_ID`, `DUPLICATE_NODE_ID`, `UNKNOWN_THEME`, `UNKNOWN_COLOR_TOKEN`, `UNKNOWN_TEXT_STYLE`, `UNKNOWN_TABLE_STYLE`, `UNKNOWN_PAGE_REF`, `NODE_CAPACITY_EXCEEDED`.
- Images: `UNKNOWN_IMAGE_ASSET`, `INVALID_IMAGE_ASSET`.
- Node invariants: `INVALID_BOX_SIZING`, `INVALID_BOX_STROKE`, `INVALID_GRID`, `INVALID_TABLE`, `TABLE_FILL_CONFLICT`, `NESTED_INLINE`, `INVALID_LINK_URL`.
- Diagrams (Pass 1): `DUPLICATE_ANCHOR`, `UNKNOWN_ANCHOR`, `INVALID_DIAGRAM`.
- Charts (Pass 1 & fatal Pass 3): `MISSING_CHART_THEME`, `INVALID_CHART`.
- Pass 4 audit & emit: `EMIT_BLOCKED`, `PDF_EMIT_FAILED`, `PPTX_EMIT_FAILED`, `INVALID_PPTX_OPTIONS`, `RASTER_EMIT_FAILED`, `INVALID_RASTER_OPTIONS`, `INVALID_FRAME_STATE`, `INVALID_CAPTION_OPTIONS`, `INVALID_PAGE_SELECTOR`.
- Runtime lifecycle (TS only, no `astPath`): `NOT_INITIALIZED`, `INIT_IN_PROGRESS`, `INIT_FAILED`, `HANDLE_DISPOSED`.

## 4. CLI (`f10`)

Binary `f10` runs on Node `>=22.18.0` with zero runtime dependencies. Bare `f10` prints help (`exit 0`).

- Global flags: `-h`/`--help [check|render|video|guide|agent]` (also `f10 <cmd> -h`, `f10 video check|render -h`, `f10 agent init -h`), `-V`/`--version` (top-level only, prints `f10 <version>`, rejects `-v`, positionals, or combining with help).
- Option parsing: Long `--flag=value` works; short flags use POSIX attached values without stripping `=` (`-fjson`, `-oout.pdf`, `-p1` work; `-o=out.pdf` writes `=out.pdf`, `-p=1` looks up `"=1"`, `-f=json` fails). `--` ends options; duplicate single-value flags use last-one-wins. Stderr errors print `error[<CODE>] (<astPath>): <msg>`, `error[<CODE>]: <msg>`, or `error: <msg>`.

### Accepted `<input>` Forms

- `-`: UTF-8 JSON on stdin (`DocumentSpec`, `BuiltDocument`, or `StoryboardSpec` plain object; `baseDir` defaults to `cwd`; `f10 video` accepts `-` on at most one of `<slides>` or `<storyboard>`).
- `.json` (case-insensitive): JSON file (`baseDir` defaults to `dirname(input)`).
- `.js`, `.mjs`, `.cjs`, `.ts`, `.mts` (case-sensitive; `.cts`/`.jsx`/`.tsx` rejected): Native Node module whose `default` export is a plain `DocumentSpec`/`BuiltDocument` (or `StoryboardSpec` for `f10 video`; class instances rejected) or zero-arg sync/async factory returning one (`baseDir` defaults to `dirname(input)`).

### `f10 check <input> [options]`

- `-f, --format <layout|summary|json>`: Default `layout`. `summary` prints `# <title>`, counts, optional `Codes:`, `Pages:`, and `Diagnostics:`. `json` prints 2-space `{ summary, diagnostics }`. On exit `1`, stdout still receives the full report.
- `-p, --page <selector>` and `--wrappers <collapsed|expanded>`: Valid only with `-f layout` (rejected on `summary`/`json`, even `--wrappers collapsed`).
- `--font <path>` / `--font-dir <dir>`: Repeatable font file or directory resolved from `cwd` (interleaved order preserved). `--font-dir` non-recursively registers top-level `.ttf`/`.otf`/`.ttc`/`.otc` regular files (case-insensitive, follows symlinks, ignores subdirectories) in UTF-16 order, failing with `INVALID_FONT` (exit `2`) if empty, missing, broken symlink, or invalid.
- `--no-bundled-fonts`: Disables bundled `Instrument Sans`, `JetBrains Mono`, and `Newsreader`.
- `--base-dir <dir>`: Overrides base directory for `BuiltDocument` `assetFile` paths (resolved from `cwd`).

### `f10 render <input> -o <path> [options]`

- `-o, --output <path>` (required): Writes buffered PDF/PPTX to any non-blank path (creating missing parent directories only after emission succeeds; status prints to stdout) or `-` for raw bytes on stdout (status prints to stderr).
  - Status lines: `Wrote <path|stdout> (<bytes> bytes, <N> page|pages)`, `Wrote debug PDF <path|stdout> (<bytes> bytes, <E> error|errors, <W> warning|warnings)` (whole-doc counts even with `-p`), or `Wrote PPTX <path|stdout> (<bytes> bytes, <N> slide|slides)`.
- `-f, --format <pdf|pptx>`: Defaults to `"pptx"` when `-o` ends with `.pptx` (case-insensitive), else `"pdf"`. Use `-f pptx -o -` to stream PPTX to stdout.
- `--font-map <from=to>`: Repeatable, PPTX-only; splits on the first `=`. Usage error (exit `2`) on missing `=`, blank source/target, exact duplicates, or PDF output; case-insensitive duplicates fail with `INVALID_PPTX_OPTIONS` (exit `2`).
- `--debug`, `-p, --page`, `--wrappers`: PDF-only (`--debug` rejected on PPTX; `-p`/`--wrappers` require `--debug`).
- `--font`, `--font-dir`, `--no-bundled-fonts`, `--base-dir`: Same as `check`.

### `f10 video check` & `f10 video render`

- `f10 video check <slides> <storyboard> [options]`: Runs FFmpeg-free spatial, hermetic caption, TTS/audio (or `--estimate`), and CFR temporal audit.
- `f10 video render <slides> <storyboard> -o <path> [options]`: Masters audio (`-16 LUFS` stereo), rasterizes frames via worker pool, muxes BT.709 H.264/AAC CFR `.mp4`, and writes optional atomic `.srt`/`.vtt` sidecars (requires `ffmpeg`; rejects `-` on `-o`/`--srt`/`--vtt`).
- See `references/video-and-storyboards.md` for full `f10 video` flags, presets, caching, `VIDEO_AUDIT_DIAGNOSTIC_CODES`, and `VideoError`.

### `f10 guide` & `f10 agent init`

- `f10 guide [--list] [--all] [topic]`: Prints `SKILL.md` (no args), topic list (`--list`: `layout`, `charts`, `themes`, `diagnostics`, `video`, `all`), one reference (`<topic>`), or all 6 concatenated with `\n\n---\n\n` (`--all`/`all`). Conflicting flags, unknown topics, or missing resources exit `2`.
- `f10 agent init [--dest <dir>] [-f|--force]`:
  - Bare `f10 agent` prints help (`exit 0`). Copies packaged `f10-reporting` skill into `<dest>/.agents/skills/f10-reporting` (`dest` defaults to `cwd`) and prints `Initialized f10-reporting skill in <targetDir>`.
  - Missing or empty target directories succeed without `--force`; non-empty directories, files, or symlinks require `-f`/`--force`. Refuses overlaps with the `f10` package root or packaged skill directory with exit `2` even under `--force`.

### `--page` Selector Grammar & Exit Codes

- `--page` grammar:
  - Leading `#` strips only the first `#` to force a `Page.id` lookup (required for all-digit IDs like `#1`; bare `#` fails with `INVALID_PAGE_SELECTOR`).
  - Bare ASCII digits parse as 1-based physical `u32` (`1..=4294967295`; `0` or overflow fails with `INVALID_PAGE_SELECTOR`). Any other string passes verbatim as a `Page.id` without trimming or comma splitting (repeat `-p` for multiple pages).

| Exit | Meaning                                                                                                                                   |
| :--- | :---------------------------------------------------------------------------------------------------------------------------------------- |
| `0`  | Help/version, `guide`, `agent init`, clean or warning-only `check`/`render`/`video check`/`video render`, or `--debug`                    |
| `1`  | Pass 3 hard `error` diagnostics (`check` across whole doc even with `-p`, strict `render`), or video hard errors / `VIDEO_RENDER_BLOCKED` |
| `2`  | Any fail-fast `F10Error`, operational `VideoError`, CLI usage/conflict, input load, skill, disk I/O, or stdout error                      |

## 5. Editable PPTX Export & Authoring Guidance

`emitPptx()` targets Microsoft PowerPoint desktop (Windows and macOS) for light post-export edits from the same source used for PDF.

### Deck Structure & Page Geometry

- Keep slide sizes uniform: OOXML allows one slide size per deck (`72..=4032pt` / `1..=56in`). Use identical `PageSpec` dimensions for dual PDF + PPTX; mixed-size decks emit PDF cleanly but fail PPTX with `PPTX_EMIT_FAILED`.
- Know what groups: Layout containers (`stack`, `row`, `grid`, `layer`, `diagram`) emit flat in z-order to avoid ungrouping friction, and painted single-child `box -> text` nodes merge into one `<p:sp>` when alignment and corner insets allow.
- Charts group cleanly: Only `chart` nodes emit as grouped `<p:grpSp>` shapes so all 17 presets and 11 marks remain pixel-accurate and click-through editable.
- Diagrams emit native editable vectors:
  - Cards and connector labels emit as flat `<p:sp>` shapes that respect `fontMap`.
  - Arrowed `rule`s, 2-point straight `edge`s, and `bus` segments emit as unglued `<p:cxnSp prst="straightConnector1">` connectors; multi-segment `elbow` and `corridor` routes emit as `<p:sp>` shapes with `<a:custGeom>` open polylines.
  - Emitted PPTX never writes `<a:custGeom>` on `<p:cxnSp>` or `<a:stCxn>`/`<a:endCxn>` glue elements so connectors remain drag-editable without snapping glitches.
  - Prefer `diagram` over text-bearing SVG `image` schematics so diagram copy and routes stay editable rather than rasterizing to PNG.

### Font Mapping & Host Metric Drift

`f10` shapes text hermetically and does not embed fonts into `.pptx` archives; PowerPoint renders emitted typefaces using host OS fonts:

- For exact parity on controlled hosts, install the 3 bundled SIL OFL fonts (`Instrument Sans`, `Newsreader`, `JetBrains Mono`) and omit `fontMap`.
- For standard Windows/macOS Office hosts without extra font installs, map families (case-insensitive) via `fontMap` / `--font-map`:
  - `Instrument Sans` -> `Calibri` (narrower, avoiding overflow; `Aptos` is a modern M365 option).
  - `Newsreader` -> `Times New Roman` (tighter, avoiding title overflow; `Aptos Serif` or `Cambria` work when titles have slack).
  - `JetBrains Mono` -> `Cascadia Mono` (Windows 11) or `Consolas` (older Windows/macOS).
  - CJK sans: map `Noto Sans CJK SC` -> `Microsoft YaHei` on Windows (native Bold weight and clean 1.0em CJK metrics).
  - CJK serif: install static `Noto Serif CJK SC` on the host and omit its mapping for exact Songti parity, or fall back to `Microsoft YaHei` on Windows (`Songti SC` on macOS). Avoid mapping tight or bold `Noto Serif CJK SC` blocks to `SimSun`, because its faux bold and small-size bitmap metrics widen lines.
- For tightest dual PDF/PPTX parity on external decks, compile with metric-compatible OFL fonts and map at emit time (`Carlito` -> `Calibri`, `Liberation Serif`/`Tinos` -> `Times New Roman`, `Liberation Sans`/`Arimo` -> `Arial`, `Caladea` -> `Cambria`).
- Leave ~5–10% horizontal slack on tight titles and labels when mapping across non-metric-compatible families. `wrap="none"` activates automatically on non-soft-wrapped text boxes (single-line or explicit-`\n` blocks) with horizontal slack below `max(4pt, 8% of text width)`.
- Set explicit `align: "end"` or `align: "center"` on single-line `text` nodes placed at the right or center via container `align` or `row` `justify`: omitted `text.align` emits `algn="l"` verbatim, causing substituted or edited text to pull off the right/center edge.
- Rely on host fonts with tabular default digits (`Calibri`, `Times New Roman`, `Arial`, `Aptos`, `Cascadia Mono`, `Consolas`) for aligned figures, since DrawingML has no OpenType `tnum` toggle.
- Prefer static `.ttf` fonts or map to standard Office/system typefaces via `fontMap` for macOS PowerPoint recipients (third-party variable fonts render inconsistently on macOS).
- Add modest cell padding or slightly wider `pt`/`fr` tracks on tight `table` `auto` columns targeting PPTX, because DrawingML `<a:tc>` cells have no `wrap="none"` option.

### Images, SVGs & Accepted PowerPoint Fidelity Bounds

- Raster & SVG media:
  - `PNG` and normal-orientation `JPEG` store uncompressed inside the `.pptx` ZIP; EXIF `2..=8` JPEGs and `WebP` normalize losslessly to `PNG`.
  - Pure-vector `SVG`/`SVGZ` embeds as `<asvg:svgBlip>` paired with a 2x fallback `PNG`; SVGs with `<text>`, embedded `WebP`, or nested `SVG` rasterize to `PNG` for hermetic fidelity. Direct zero-padding `box(clip: true, radius > 0) -> image` nodes emit rounded `<p:pic>` shapes.
- Typography & styling bounds:
  - Font weights map to binary bold (`weight >= 600` -> `b="1"`, `< 600` -> `b="0"`).
  - Hyperlinks preserve run color (`<ahyp:hlinkClr val="tx"/>`), but PowerPoint desktop always underlines `<a:hlinkClick>` runs even when `linkUnderline: false`.
  - `Page.bookmark` outlines are omitted; `pageNumber`, `totalPages`, `pageRef`, and internal `#pageId` slide jumps emit normally.
  - `box.opacity` multiplies into child fill/stroke/image alpha rather than flattened PDF group compositing.
  - `list` auto-numbering (`<a:buAutoNum>`) inherits bold/italic from the first run; custom suffixes, depths `> 8`, or `start > 32767` emit an exact styled prefix run instead.
  - Table `double` borders emit `cmpd="dbl"` (fixed ratio); large cell leading ratios (e.g. `2.0x`) shift `valign: "center"`/`"end"` slightly downward in PowerPoint.
  - Chart `yLim`/`xLim` clipping pre-clips shapes geometrically; stroked clipped circles, polygons, or rects draw a stroke segment along the clip edge.
