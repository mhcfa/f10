# Diagnostics, Audit, Export, and CLI Reference

Inspect full audit, diagnostic, error, and runtime interfaces in `node_modules/f10-engine/dist/{audit,diagnostics,errors,runtime}.d.ts` and CLI flags via `f10 <cmd> --help`. For video storyboards, see `references/video-storyboards.md`; for motion and `morph`, `references/video-motion.md`; for `checkVideo()`, `renderVideo()`, and `VideoError`, `references/video-audio-and-cli.md`.

## 1. `CompiledDocument` API

All methods throw `HANDLE_DISPOSED` after `using` or `.dispose()` (see `references/themes-assets-and-runtime.md` Section 4).

### Audit Methods

- `diagnostics()` and `hasErrors()`: Return cached, frozen, deterministically sorted Pass 3 diagnostics and an error-presence boolean.
- `summary()`: Returns `DocumentSummary` with `title` omitted when `metadata.title` is absent or blank and `diagnosticsByCode` listing non-zero entries only.
- PPTX readiness: Check `summary.errorCount === 0` and Section 5 PPTX page-size limits, because `canEmitPdf` ignores PPTX limits.

#### `targets()`

Returns a cached, deep-frozen AST pre-order inventory across all pages, succeeding even when Pass 3 errors exist:

- `PageTargets`: Lists 1-based `page`, optional `pageId`, `size`, named `nodes`, and named inline `spans` (`SpanTargetInfo` with optional `ownerNodeId`, `text`, and post-shaping per-line `rects`; `rects: []` on empty or whitespace-only spans).
- `chart` detail: Emits authored-order 16-variant `targets` with `hasShape` and `hasLabel`, treemap `layoutOrder`, and optional positive-area page-space `rect` (enclosing child rects on containers; omitted on zero-primitive or `CHART_TOO_SMALL` entries).
- `table` and `list` detail: `table` includes header and body rows, columns, and physical `cells` (`colStart`, `colSpan`, `rect`); `list` lists DFS items.
- `diagram` and `image` detail: `diagram` lists lexical `anchors`, `edge` and `bus` connectors, and labels; `image` reports `format`, and SVGs also emit pre-order unique `svgElements` (viewport-clipped `rect`) plus optional `duplicateSvgIds`.

#### `toMarkdown()`

- Options and validation: Defaults to `view = "layout"` with `{ pages?, wrappers? }`; unknown keys or invalid `wrappers` throw `INVALID_JSON`, and unsupported `view` throws `INVALID_VALUE`.
- `PageSelector`: Accepts 1-based `u32` (`1..=4294967295`) or `Page.id` deduplicated ascending; `pages: []` returns only the 2-line document header.
- Selector error split: Non-finite numbers (`NaN` or `±Infinity`) throw `INVALID_VALUE`; other malformed selectors such as `0`, `-1`, `1.5`, `> 4294967295`, `null`, or objects throw `INVALID_JSON`; out-of-range positive `u32`, `""`, or unknown IDs throw `INVALID_PAGE_SELECTOR`.
- `wrappers: "collapsed"`: Default across `toMarkdown("layout")` and `emitDebugPdf()`, transitively hiding unpainted, unlabeled, unnamed, unanchored, diagnostic-free single-child `box`es while keeping painted, named, anchored, and childless `box`es visible.

### Emit Methods

For Node disk-writing helpers (`savePdf()`, `saveDebugPdf()`, `savePptx()`, `savePng()`), see `references/themes-assets-and-runtime.md` Section 4.

- `emitPdf()`: Emits deterministic PDF 1.7 bytes; throws `EMIT_BLOCKED` on any `"error"` diagnostic (advisory `"warning"` allowed) and `PDF_EMIT_FAILED` on emitter failure.
- `emitDebugPdf()`: Permissive pasteboard X-ray PDF rendering even with Pass 3 errors, remapping `/PageLabels`, `/Outlines`, destinations, and internal links onto emitted pages.
- `emitDebugPdf()` options: Accepts `{ pages?, wrappers? }`; `pages: []` throws `INVALID_PAGE_SELECTOR`, and unknown keys or malformed selectors throw `INVALID_JSON`.
- `emitPptx()`: Emits deterministic OOXML `.pptx` bytes accepting `{ fontMap? }` (unknown keys or non-string values throw `INVALID_JSON`).
- `emitPptx()` precondition order:
  1. `!hasPptxSupport()` throws `PPTX_EMIT_FAILED`.
  2. Invalid `fontMap` (blank key or target, control char, `U+FFFE` or `U+FFFF`, case-insensitive duplicate keys) throws `INVALID_PPTX_OPTIONS`.
  3. `errorCount > 0` throws `EMIT_BLOCKED`.
  4. Section 5 page-size violations throw `PPTX_EMIT_FAILED`.
- `emitPng()` and `emitFrame()`: Stateless single-page rasterizers returning deterministic PNG bytes or opaque `#FFFFFF`-backed straight RGBA8 `RasterFrame` (`alpha === 255`).
- Raster sizing: `options.size` defaults to `{ type: "scale", scale: 2.0 }` (144 DPI), while `{ type: "canvas", width, height }` `contain`-fits with `Page.fill` mattes.
- Raster input errors: Non-finite numbers in options or `page` selectors throw `INVALID_VALUE`; unknown keys or other malformed inputs throw `INVALID_JSON`.
- Raster precondition order:
  1. `!hasRasterSupport()` throws `RASTER_EMIT_FAILED`.
  2. Invalid `RasterOptions` (`scale <= 0` or `> 64`, edge `0` or `> 16384`, canvas `> 256 MiB`) throws `INVALID_RASTER_OPTIONS`.
  3. `errorCount > 0` throws `EMIT_BLOCKED`.
  4. Out-of-range `u32`, `""`, or unknown `Page.id` throws `INVALID_PAGE_SELECTOR`.
  5. Resolved frame `> 16384px` or `> 256 MiB` throws `RASTER_EMIT_FAILED`.

### Interpreting `toMarkdown("layout")` & `emitDebugPdf()`

- Geometry and diagnostics: Lists whole-document totals, scoped `## Diagnostics` (omitted when 0 fall on selected pages), and per-page trees with `| id=<id>`, `| anchor=<id>`, `[conn i]`, `| slack`, `| overflow`, and `| !CODE` markers.
- `| slack`: Reports unused space `>= 0.1pt` (only `row` reports `+h`; painted childless `box`es and `spacer()` count as occupied, while unsized `spring()` stays `0x0`).
- `| overflow`: Reports extents exceeding bounds by `>= 0.05pt`; non-geometric diagnostics (`list` marker-gutter, `layer` inset, `rule` cross-axis, or `< 0.05pt`) appear in `## Diagnostics` without `| overflow`.

#### Chart Audit Cues

- Frame and scales: Reports `plotBox` margins `(L T R B)` unless `UNBOUNDED_SIZE` or `0x0`, solved raw domains (`x`, `y`, `y2`, tagged `x(log10)` or `y(log10)`), `xTicks: <rendered>/<total>`, `compact(...)`, and `clipped`.
- `CHART_TOO_SMALL` cues: Emits only `plotBox` margins, domains, and `compact(...)`.
- Cartesian and XY cues: Reports `legend` (external row counts or corner overlap notice), `valLabels: <in>in/<out>out`, `segLabels`, `endLabels` with `displaced`, and `minBand`.
- Non-Cartesian cues: Reports `pie` and `donut` `r` and `sliceLabels`, `sankey` `minLabelGap < 0` overlap and `skipOcclusions`, and `treemap` (`tiling: columns`, `groupTotals`, `<drawn>/<total> drawn`, `name-only`, top-3 omitted labels).

#### Debug X-Ray (`emitDebugPdf()`)

- Guides and overlays: Draws cyan slack hatching, container, padding, track, and chart `plotBox` guides, plus `diagram` scope frames, ports, and `#<anchor>` pills.
- Diagnostic highlights: Vector overlays mark colliding diagram segments, obstacles, labels, and overlaps, while amber `!CONNECTOR_COLLISION` pills attach to diagnostic-bearing `diagram` or colliding label nodes.
- ASCII font fallback: When no single registered font covers ASCII `0x20..=0x7E`, status text and pills omit while vector overlays still draw.

## 2. Pass 3 Diagnostics (`DIAGNOSTIC_CODES`, 8 Codes)

Type guard: `isDiagnosticCode(value)`. Compiler diagnostics never set both `label` and `ancestorLabel`. Seven codes emit at `severity: "error"` (blocking strict emit); `CONNECTOR_COLLISION` emits at advisory `severity: "warning"`.

- `OVERFLOW` (`error`): Fires when content, `box` insets, `rule` cross-axis weight or arrowhead width, fixed tracks, `list` markers exceeding indent, `layer` `children[i].inset`, or `diagram` elements `> 1e-3pt` outside bounds overflow; list marker overflow fires even when unbounded.
- `OVERFLOW` fixes: Resize slots, wrap children in `flex()`, reduce insets, gaps, or font size, raise `list.indent`, or add gutters inside `diagram.child`.
- `UNBOUNDED_SIZE` (`error`): Size-requiring primitive received an unbounded axis per `references/primitives-and-layout.md` Section 3; fix by bounding with `flex()`, explicit `box` size, or `pt` or `fr` tracks, or removing `flex` and `fr` with `justify: "start"`.
- `GRID_COLLISION` and `GRID_OUT_OF_BOUNDS` (`error`): Overlapping pinned ranges or items extending past `columns` or explicit `rows` on the offending child; fix coordinates or spans, add tracks, or omit explicit `rows`.
- `MISSING_GLYPH` (`error`): Unmapped codepoint or unmatched font stack deduplicated per node, still checking chart chrome and pre-measured labels under `CHART_TOO_SMALL`; fix by registering fonts, appending fallback families, or replacing characters.
- `CHART_TOO_SMALL` (`error`): Fires when inner `plotBox < minPlotSize`, polar diameter is too small, `right` legend exceeds viewport height, or `sankey` lacks minimum gaps, clearing chart body and skipping `CHART_LABEL_COLLISION`.
- `CHART_TOO_SMALL` fixes: Enlarge the slot, move or hide legends, disable dense labels, or lower `minPlotSize` and chart typography.

### `CHART_LABEL_COLLISION` (`error`)

Aggregated per chart with up to 3 capped culprits per reason clause:

- Cartesian and XY labels: Checks primary and inline mark labels against each other, legends, axes, ticks, viewport bounds, primary vs secondary `axisLabel`, adjacent vertical ticks, non-host bars, `footballField` diamonds, `pointMarker` shapes, and unresolvable `lineOverlay` markers.
- Cartesian and XY legends and callouts: Checks corner and external legend bounds plus `callout` and `xyCallout` overlaps, exits, and leader or anchor hits against labels (skips value tick-vs-tick, horizontal Y-tick-vs-tick, frame-vs-legend, and frame-vs-viewport).
- Polar (`pie` and `donut`): Checks slice label overlaps, legend overlaps, viewport and external legend exits, outside leaders hitting non-host slice labels, donut center labels, or legend entries, `labelPlacement: "inside"` wedge overflows, and `donut` center overflows.
- Treemap (`treemap` and `groupedTreemap`): Checks external legend viewport bounds only; silently omitted tiny tiles and headers never emit collisions.
- Sankey (`sankey`): Checks node label AABBs against other node labels, bars, stage headers, and viewport bounds, plus stage header pairs, header-vs-bar hits, and header exits.
- Fixes: Enlarge the slot, set `categoryTickStep`, adjust `yLim`, `xLim`, `legendLoc`, `sizeLegendLoc`, or `innerRadiusRatio`, shorten or disable labels, or lower chart typography.

### `CONNECTOR_COLLISION` (`warning`)

Post-routing `diagram` audit (`1e-3pt` tolerance; non-blocking for strict emit and CLI exit `0`):

- Checked hits: Flags segment-vs-obstacle, label-vs-obstacle, and label-vs-label collisions, including sibling connectors' labels.
- Obstacle geometry: Excludes only proper enclosing ancestors, uses visible-line ink bounds for `text`, and stops descending into painted cards.
- Corridor hint and fixes: Appends `increase corridor clearance above <X>pt to clear` when a `corridor` edge's outer lane crosses obstacles; fix by widening gutters inside `diagram.child` or adjusting `port`, `bend`, `corridorRoute`, or label offsets.

## 3. Fail-Fast Errors (`F10Error` & 47 `ERROR_CODES`)

`ERROR_CODES` concatenates 43 `CORE_ERROR_CODES` and 4 TS lifecycle `RUNTIME_ERROR_CODES`. `F10Error` carries `code`, `message`, optional own `astPath`, and optional `cause`, rehydrating structured WASM error payloads:

- Geometry and JSON: `INVALID_GEOMETRY`, `INVALID_JSON`, `INVALID_VALUE`, `CONTROL_CHARACTER`, `INVALID_IDENTIFIER`, `INVALID_COLOR`.
- Fonts: `EMPTY_FONT_DATA`, `INVALID_FONT`, `FONT_REGISTRY_CAPACITY_EXCEEDED`, `UNKNOWN_FONT_ROLE`, `UNKNOWN_FONT_FAMILY`.
- Document and refs: `EMPTY_DOCUMENT`, `DUPLICATE_PAGE_ID`, `DUPLICATE_NODE_ID`, `DUPLICATE_SPAN_ID`, `UNKNOWN_THEME`, `UNKNOWN_COLOR_TOKEN`, `UNKNOWN_TEXT_STYLE`, `UNKNOWN_TABLE_STYLE`, `UNKNOWN_PAGE_REF`, `NODE_CAPACITY_EXCEEDED`.
- Images: `UNKNOWN_IMAGE_ASSET`, `INVALID_IMAGE_ASSET`.
- Node invariants: `INVALID_BOX_SIZING`, `INVALID_BOX_STROKE`, `INVALID_GRID`, `INVALID_TABLE`, `TABLE_FILL_CONFLICT`, `NESTED_INLINE`, `INVALID_LINK_URL`.
- Diagrams: `DUPLICATE_ANCHOR`, `UNKNOWN_ANCHOR`, `INVALID_DIAGRAM`.
- Charts: `MISSING_CHART_THEME`, `INVALID_CHART`.
- Audit and emit: `EMIT_BLOCKED`, `PDF_EMIT_FAILED`, `PPTX_EMIT_FAILED`, `INVALID_PPTX_OPTIONS`, `RASTER_EMIT_FAILED`, `INVALID_RASTER_OPTIONS`, `INVALID_FRAME_STATE`, `INVALID_PAGE_SELECTOR`.
- Runtime lifecycle (TS only, no `astPath`): `NOT_INITIALIZED`, `INIT_IN_PROGRESS`, `INIT_FAILED`, `HANDLE_DISPOSED`.

## 4. CLI (`f10`)

Runs on Node `>=22.18.0` with zero runtime dependencies. Bare `f10`, `f10 video`, and `f10 agent` print help (exit `0`). Run `f10 <cmd> --help` for full flag listings.

### Unwritten CLI Semantics

- Flag parsing: Long `--flag=value` works, whereas short flags attach values without stripping `=` (`-fjson`, `-oout.pdf`, `-p1` work; `-o=out.pdf` writes `=out.pdf`, `-p=1` looks up `"=1"`, `-f=json` fails).
- Option termination and version: `--` ends options, duplicate single-value flags use last-one-wins, and `-V` or `--version` is top-level only (rejects `-v`).
- Stdin and path base: `-` reads UTF-8 JSON from stdin resolving relative paths from `cwd` (`f10 video` allows `-` on at most one input); file inputs resolve relative paths from `dirname(input)`.
- Module extension matching: `.json` matches case-insensitively, whereas `.js`, `.mjs`, `.cjs`, `.ts`, and `.mts` match case-sensitively (`.cts`, `.jsx`, and `.tsx` fail) and default-export a spec object or zero-arg sync or async factory.
- `--font <path>`: Resolves from `cwd`, auto-detects regular files vs directories in non-recursive UTF-16 order, and exits `2` on empty directories with `INVALID_FONT` or 0-byte files with `EMPTY_FONT_DATA`.
- `--font` composition order: Applies `BuiltDocument.bundledLatin ?? true`, then `BuiltDocument.fonts`, then CLI `--font` additively in flag order.
- `--page <selector>` (`check -f layout` and `render --debug` only): Leading `#` strips only the first `#` to force `Page.id` lookup, required for all-digit IDs like `#1` while bare `#` fails with `INVALID_PAGE_SELECTOR`.
- `--page` bare strings: Bare ASCII digits parse as 1-based `u32`; other strings pass verbatim as `Page.id` without trimming or comma splitting.
- `f10 render`: `-o -` streams raw bytes to stdout and moves status to stderr, output buffers fully before creating missing parent directories, and `--font-map <from=to>` (PPTX only) splits on the first `=`.
- `f10 video check` and `f10 video render`: See `references/video-audio-and-cli.md` Sections 3–4 for flags, `F10_FFMPEG_PATH`, and `VideoError`.
- `f10 guide all`: Concatenates `SKILL.md` and all reference guides joined by `\n\n---\n\n`.
- `f10 agent init`: Refuses target overlaps with the package root or packaged skill directory even under `--force` (exit `2`).

### Exit Codes

- `0`: Help, version, `guide`, `agent init`, clean or warning-only `check`, `render`, `video check`, or `video render`, and `--debug`.
- `1`: Pass 3 hard `error` diagnostics (`check` across the whole document even with `-p`, strict `render`), or video hard errors and `VIDEO_RENDER_BLOCKED`; `check` and `video check` still write full reports to `stdout`.
- `2`: Fail-fast `F10Error`, operational `VideoError`, CLI usage or conflict, input load, skill, or I/O error (writes errors to `stderr` only).

## 5. Editable PPTX Export Contracts

### Geometry, Diagrams & SVGs

- Page size requirement: Requires uniform page sizes in `72..=4032pt` (`1..=56in`); mixed page sizes or out-of-range dimensions throw `PPTX_EMIT_FAILED`.
- Grouping: Containers emit flat in z-order (painted single-child `box -> text` merges when geometry allows), whereas `chart` nodes emit as grouped shapes so all 18 presets and 11 marks stay click-through editable.
- `diagram` shapes: Emits flat editable cards and labels respecting `fontMap`, unglued `straightConnector1` shapes for arrowed rules, straight edges, and bus segments, and open `<a:custGeom>` polylines for multi-segment `elbow` and `corridor` routes (never connector glue).
- `SVG` and `SVGZ`: Pure-vector SVGs embed with a 2x fallback PNG; SVGs containing `<text>`, embedded `WebP`, or nested `SVG` rasterize to PNG capped at `2048px` max edge.

### Fonts & Host Metrics

- Host font lookup: `f10` does not embed fonts inside `.pptx`; PowerPoint resolves family names on the host OS after case-insensitive `fontMap`.
- Overflow-safe wrapping: Non-soft-wrapped text boxes set `wrap="none"` when horizontal slack is below `max(4pt, 8% of text width)`; table cells have no `wrap="none"` equivalent in DrawingML.
- Paragraph alignment: Omitted `text.align` resolves `"start"` (left for LTR, right with `rtl="1"` for RTL); set explicit `align: "center"` or `"end"` when text is positioned by a parent container so substituted fonts stay anchored.
- Figures and weight: DrawingML lacks an OpenType `tnum` toggle so tabular digits depend on host font defaults, and font weights map to binary bold (`weight >= 600` bold, `< 600` regular).

### Other Fidelity Bounds

- Raster and rounded images: EXIF `2..=8` JPEGs and `WebP` normalize losslessly to PNG; zero-padding `box(clip: true, radius > 0) -> image` emits rounded image shapes.
- Links and navigation: Hyperlinks keep run color, but PowerPoint always underlines links even when `linkUnderline: false`; `Page.bookmark` omits, while `pageNumber`, `totalPages`, `pageRef`, and `#pageId` slide jumps emit.
- Opacity: `box.opacity` multiplies into child alpha rather than flattened PDF group compositing.
- List numbering: Auto-numbering inherits bold and italic from the first run; custom suffixes other than `.` or `)`, depths `> 8`, or `start > 32767` emit styled prefix runs instead.
- Clipped chart strokes: Clipped chart rects, circles, polygons, and closed paths pre-clip geometrically, splitting clipped stroked shapes into a borderless clipped fill shape and an open clipped stroke shape so clip edges are never stroked.
