# Diagnostics, Audit, Export, and CLI Reference

`CompiledDocument` audit and emit APIs (PDF, debug PDF, PPTX, static PNG/RGBA8), Markdown layout maps, Pass 3 `DiagnosticCode`s, fail-fast `ErrorCode`s, the `f10` CLI, and PPTX export contracts. Inspect full TypeScript interfaces in `node_modules/f10-engine/dist/{audit,diagnostics,errors,runtime}.d.ts` and CLI flags via `f10 <cmd> --help`. (For narrated video storyboards, see `references/video-storyboards.md`; for motion and `morph`, `references/video-motion.md`; for `checkVideo()`, `renderVideo()`, and `VideoError`, `references/video-audio-and-cli.md`.)

## 1. `CompiledDocument` API

All methods throw `HANDLE_DISPOSED` after `using`/`.dispose()` (see `references/themes-assets-and-runtime.md` Section 4).

### Audit Methods

- **`diagnostics()` / `hasErrors()` / `summary()`:**
  - Return cached, frozen Pass 3 diagnostics (sorted deterministically), error presence boolean, and `DocumentSummary` (`title` omitted when `metadata.title` is absent/blank; `diagnosticsByCode` includes non-zero entries only).
  - For PPTX readiness, check `summary.errorCount === 0` and Section 5 PPTX page-size limits (`canEmitPdf` does not check PPTX limits).
- **`targets(): DocumentTargets`:** Returns a cached, deep-frozen AST pre-order inventory across all pages, succeeding even when Pass 3 errors exist:
  - Each `PageTargets` lists 1-based `page`, `pageId?`, `size`, named `nodes`, and named inline `spans` (`SpanTargetInfo` with `ownerNodeId?`, `text`, and post-shaping per-line `rects`; `rects: []` for empty/whitespace-only spans).
  - Composite `detail` on `chart`: authored-order 16-variant `targets` with `hasShape`/`hasLabel`, treemap `layoutOrder`, and optional positive-area page-space `rect` (enclosing child rects on containers; omitted on zero-primitive or `CHART_TOO_SMALL` entries).
  - Composite `detail` on `table` and `list`: `table` includes header/body rows, columns, and physical `cells` (`colStart`/`colSpan`/`rect`); `list` lists DFS items.
  - Composite `detail` on `diagram` and `image`: `diagram` lists lexical `anchors`, `edge`/`bus` connectors, and labels; `image` reports `format`, and SVGs also emit pre-order unique `svgElements` (viewport-clipped `rect`) plus optional `duplicateSvgIds`.
- **`toMarkdown(view = "layout", options?)`:** Accepts `{ pages?: PageSelector[], wrappers?: "collapsed" | "expanded" }`. Unknown keys or invalid `wrappers` throw `INVALID_JSON`; unsupported `view` throws `INVALID_VALUE`.
  - `PageSelector` accepts 1-based `u32` (`1..=4294967295`) or `Page.id` (deduplicated ascending). Non-finite numbers (`NaN`/`±Infinity`) throw `INVALID_VALUE`; other malformed selectors (`0`, `-1`, `1.5`, `> 4294967295`, `null`, objects) throw `INVALID_JSON`; out-of-range positive `u32`, `""`, or unknown IDs throw `INVALID_PAGE_SELECTOR`. `pages: []` returns only the 2-line document header.
  - `wrappers: "collapsed"` (default across both `toMarkdown("layout")` and `emitDebugPdf()`) transitively hides unpainted, unlabeled, unnamed, unanchored, diagnostic-free single-child `box`es while keeping painted (`fill`/`stroke`), named (`id`), anchored (`box.anchor`), and childless `box`es visible.

### Emit Methods

For Node disk-writing helpers (`savePdf()`, `saveDebugPdf()`, `savePptx()`, `savePng()`), see `references/themes-assets-and-runtime.md` Section 4.

- **`emitPdf()`:** Emits deterministic PDF 1.7 bytes; throws `EMIT_BLOCKED` on any `"error"` diagnostic (advisory `"warning"` allowed) and `PDF_EMIT_FAILED` on emitter failure.
- **`emitDebugPdf(options?)`:** Permissive pasteboard X-ray PDF that renders even with Pass 3 errors. Accepts `{ pages?, wrappers? }` (`pages: []` throws `INVALID_PAGE_SELECTOR`; unknown keys/malformed selectors throw `INVALID_JSON`) and remaps `/PageLabels`, `/Outlines`, destinations, and internal links onto emitted pages (dropping links to excluded pages).
- **`emitPptx(options?)`:** Emits deterministic OOXML `.pptx` bytes (`{ fontMap?: Record<string, string> }`; unknown keys or non-string values throw `INVALID_JSON`).
  - Preconditions check in order: `!hasPptxSupport()` -> `PPTX_EMIT_FAILED`; invalid `fontMap` (blank key/target, control char, `U+FFFE`/`U+FFFF`, case-insensitive duplicate keys) -> `INVALID_PPTX_OPTIONS`; `errorCount > 0` -> `EMIT_BLOCKED`; page-size violations (Section 5) -> `PPTX_EMIT_FAILED`.
- **`emitPng(page: PageSelector, options?: RasterOptions)` / `emitFrame(page: PageSelector, options?: RasterOptions)`:** Stateless single-page rasterizers returning deterministic PNG bytes or opaque `#FFFFFF`-backed straight RGBA8 `RasterFrame` (`alpha === 255`).
  - `options.size` defaults to `{ type: "scale", scale: 2.0 }` (144 DPI); `{ type: "canvas", width, height }` uniformly `contain`-fits with `Page.fill`-matched mattes. Non-finite numbers in options or `page` selectors throw `INVALID_VALUE`; unknown keys or other malformed options/selectors throw `INVALID_JSON`.
  - Preconditions check in order: (1) `!hasRasterSupport()` -> `RASTER_EMIT_FAILED`; (2) invalid `RasterOptions` (`scale <= 0` or `> 64`, edge `0` or `> 16384`, canvas `> 256 MiB`) -> `INVALID_RASTER_OPTIONS`; (3) `errorCount > 0` -> `EMIT_BLOCKED`; (4) out-of-range `u32`, `""`, or unknown `Page.id` -> `INVALID_PAGE_SELECTOR`; (5) resolved frame `> 16384px` or `> 256 MiB` -> `RASTER_EMIT_FAILED`.

### Interpreting `toMarkdown("layout")` & `emitDebugPdf()`

- **Geometry & diagnostics:** Lists whole-document totals, scoped `## Diagnostics` (omitted when 0 fall on selected pages), and per-page trees with `| id=<id>`, `| anchor=<id>`, `diagram` `[conn i]` telemetry, `| slack`, `| overflow`, and `| !CODE` markers.
- **`| slack`:** Reports unused space `>= 0.1pt` (only `row` reports `+h`; painted childless `box`es and `spacer()` count as occupied, while unsized `spring()` stays `0x0`).
- **`| overflow`:** Reports extents exceeding bounds by `>= 0.05pt` (non-geometric diagnostics such as `list` marker-gutter, `layer` inset, `rule` cross-axis, or `< 0.05pt` appear in `## Diagnostics` without `| overflow`).
- **Key chart audit cues:**
  - Frame & scales: `plotBox` margins `(L T R B)` (omitted on `UNBOUNDED_SIZE` or `0x0` viewport), solved raw domains (`x`/`y`/`y2`, tagged `x(log10)`/`y(log10)` on log axes), `xTicks: <rendered>/<total>` (when `categoryTickStep` thins ticks), `compact(...)`, and `clipped`. Under `CHART_TOO_SMALL`, only `plotBox` margins, domains, and `compact(...)` emit.
  - Cartesian & XY details: `legend` (external row counts or corner `(overlaps series)`), `valLabels: <in>in/<out>out` (when inside-bar placement renders labels), `segLabels`, `endLabels` (`displaced`), and `minBand`.
  - Non-Cartesian details: `pie`/`donut` `r` & `sliceLabels`, `sankey` (`minLabelGap < 0` flags interior overlap; `skipOcclusions` counts ribbons behind intermediate bars), and `treemap` (`tiling: columns`, `groupTotals`, `<drawn>/<total> drawn`, `name-only`, top-3 omitted labels).
- **Debug X-ray (`emitDebugPdf`):**
  - Marks slack (cyan hatch), containers/padding/tracks/chart `plotBox` guides, `diagram` scope frames/ports/`#<anchor>` pills, and diagnostic overlays (vector highlights mark colliding diagram segments/obstacles/labels/overlaps, while amber `!CONNECTOR_COLLISION` pills attach to diagnostic-bearing `diagram` or colliding label nodes).
  - If no single registered font covers ASCII `0x20..=0x7E`, status text and pills omit while vector overlays remain.

## 2. Pass 3 Diagnostics (`DIAGNOSTIC_CODES`, 8 Codes)

Type guard: `isDiagnosticCode(value)`. Compiler diagnostics never set both `label` and `ancestorLabel`. Seven codes emit at `severity: "error"` (blocking strict emit); `CONNECTOR_COLLISION` emits at advisory `severity: "warning"`:

- **`OVERFLOW` (`error`):**
  - Emits when content, `box` insets, `rule` cross-axis (`weight` or arrowhead width), fixed tracks, `list` markers (`(marker exceeds indent)` even under unbounded width), `layer` insets (`(children[i].inset)`), or `diagram` connectors/labels (`> 1e-3pt` outside `diagram` bounds) exceed bounds.
  - Fix by resizing slots, wrapping in `flex`, reducing insets/gaps/font size, raising `list.indent`, or adding gutters inside `diagram.child`.
- **`UNBOUNDED_SIZE` (`error`):** Size-requiring primitive received an unbounded axis (`references/primitives-and-layout.md` Section 3). Fix by bounding with `flex`, explicit `box` size, or `pt`/`fr` tracks, or removing `flex`/`fr` and setting `justify: "start"`.
- **`GRID_COLLISION` / `GRID_OUT_OF_BOUNDS` (`error`):** Overlapping pinned ranges or items extending past `columns`/explicit `rows` (attributed to the offending child). Fix coordinates/spans, add tracks, or omit explicit `rows`.
- **`MISSING_GLYPH` (`error`):** Unmapped codepoint or unmatched font stack, deduplicated per node (still checks chart frame/axis/legend and pre-measured labels even under `CHART_TOO_SMALL`). Fix by registering fonts (`BuiltDocument.fonts`, `FontSet`, `--font`), appending fallback families, or replacing characters.
- **`CHART_TOO_SMALL` (`error`):** Inner `plotBox < minPlotSize`, polar diameter too small, `right` legend taller than viewport, or `sankey` lacks minimum column/node gaps; clears chart body and skips `CHART_LABEL_COLLISION`. Fix by enlarging the slot, moving/hiding legends, disabling dense labels, or lowering `minPlotSize`/chart typography.
- **`CHART_LABEL_COLLISION` (`error`):** Aggregated per chart with up to 3 capped culprits per reason clause:
  - **Cartesian & XY labels:** Checks primary/inline mark labels against each other, legends, axes/ticks, viewport bounds, primary vs secondary `axisLabel`, adjacent vertical category ticks, non-host bars (incl. adjacent `footballField` diamonds), `pointMarker` shapes, and unresolvable `lineOverlay` markers.
  - **Cartesian & XY legends & callouts:** Checks corner/external legend bounds and `callout`/`xyCallout` overlaps, exits, and leader/anchor-vs-label hits (does not check value tick-vs-tick, horizontal Y-tick-vs-tick, frame-vs-legend, or frame-vs-viewport).
  - **Polar (`pie`/`donut`):** Checks slice label overlaps, legend overlaps, viewport exits, external legend exits, outside leaders hitting non-host slice labels, donut center labels, or legend entries, `labelPlacement: "inside"` wedge overflows, and `donut` center overflows.
  - **Treemap (`treemap`/`groupedTreemap`):** Checks external legend viewport bounds only (silently omitted tiny tiles/headers never emit collisions).
  - **Sankey (`sankey`):** Checks node label AABBs against other node labels, bars, stage headers, and viewport bounds, plus stage header pairs, header-vs-bar hits, and header viewport exits.
  - Fix by enlarging the slot, setting `categoryTickStep`, adjusting `yLim`/`xLim`/`legendLoc`/`sizeLegendLoc`/`innerRadiusRatio`, shortening/disabling labels, or lowering chart typography.
- **`CONNECTOR_COLLISION` (`warning`):** Post-routing `diagram` audit (`1e-3pt` tolerance) for segment-vs-obstacle, label-vs-obstacle, and label-vs-label hits (non-blocking for strict emit and CLI exit `0`).
  - Excludes only proper enclosing ancestors, checks sibling connectors' labels, uses visible-line ink bounds for `text`, stops descending into painted cards, and appends a total minimum `corridorRoute(clearance)` threshold (`increase corridor clearance above <X>pt to clear`) when a `corridor` edge's outer lane crosses obstacles. Fix by widening gutters inside `diagram.child` or adjusting `port`, `bend`, `corridorRoute`, or label offsets.

## 3. Fail-Fast Errors (`F10Error` & 47 `ERROR_CODES`)

`ERROR_CODES` (47) concatenates `CORE_ERROR_CODES` (43) and `RUNTIME_ERROR_CODES` (4 TS lifecycle codes). `F10Error` carries `code`, `message`, optional own `astPath`, and optional `cause`; structured WASM error payloads rehydrate into `F10Error`:

- **Geometry & JSON:** `INVALID_GEOMETRY`, `INVALID_JSON`, `INVALID_VALUE`, `CONTROL_CHARACTER`, `INVALID_IDENTIFIER`, `INVALID_COLOR`.
- **Fonts:** `EMPTY_FONT_DATA`, `INVALID_FONT`, `FONT_REGISTRY_CAPACITY_EXCEEDED`, `UNKNOWN_FONT_ROLE`, `UNKNOWN_FONT_FAMILY`.
- **Document & refs:** `EMPTY_DOCUMENT`, `DUPLICATE_PAGE_ID`, `DUPLICATE_NODE_ID`, `DUPLICATE_SPAN_ID`, `UNKNOWN_THEME`, `UNKNOWN_COLOR_TOKEN`, `UNKNOWN_TEXT_STYLE`, `UNKNOWN_TABLE_STYLE`, `UNKNOWN_PAGE_REF`, `NODE_CAPACITY_EXCEEDED`.
- **Images:** `UNKNOWN_IMAGE_ASSET`, `INVALID_IMAGE_ASSET`.
- **Node invariants:** `INVALID_BOX_SIZING`, `INVALID_BOX_STROKE`, `INVALID_GRID`, `INVALID_TABLE`, `TABLE_FILL_CONFLICT`, `NESTED_INLINE`, `INVALID_LINK_URL`.
- **Diagrams:** `DUPLICATE_ANCHOR`, `UNKNOWN_ANCHOR`, `INVALID_DIAGRAM`.
- **Charts:** `MISSING_CHART_THEME`, `INVALID_CHART`.
- **Audit & emit:** `EMIT_BLOCKED`, `PDF_EMIT_FAILED`, `PPTX_EMIT_FAILED`, `INVALID_PPTX_OPTIONS`, `RASTER_EMIT_FAILED`, `INVALID_RASTER_OPTIONS`, `INVALID_FRAME_STATE`, `INVALID_PAGE_SELECTOR`.
- **Runtime lifecycle (TS only, no `astPath`):** `NOT_INITIALIZED`, `INIT_IN_PROGRESS`, `INIT_FAILED`, `HANDLE_DISPOSED`.

## 4. CLI (`f10`)

Runs on Node `>=22.18.0` with zero runtime dependencies. Bare `f10`, `f10 video`, and `f10 agent` print help (exit `0`). Run `f10 <cmd> --help` for full flag listings.

### Unwritten CLI Semantics

- **Flag parsing:** Long `--flag=value` works; short flags attach values without stripping `=` (`-fjson`, `-oout.pdf`, `-p1` work; `-o=out.pdf` writes `=out.pdf`, `-p=1` looks up `"=1"`, `-f=json` fails). `--` ends options; duplicate single-value flags use last-one-wins. `-V`/`--version` is top-level only (rejects `-v`).
- **Input resolution & module case-sensitivity:**
  - `-` reads UTF-8 JSON from stdin resolving relative paths from `cwd` (`f10 video` allows `-` on at most one input); file inputs resolve relative paths from `dirname(input)`.
  - `.json` matches case-insensitively, whereas `.js`/`.mjs`/`.cjs`/`.ts`/`.mts` match case-sensitively (`.cts`/`.jsx`/`.tsx` rejected) and default-export a spec object or zero-arg sync/async factory.
- **`--font <path>` composition & edge errors:** Resolves from `cwd` and auto-detects regular files vs directories (non-recursive UTF-16 order). Empty directories throw `INVALID_FONT` and 0-byte regular files throw `EMPTY_FONT_DATA` (both exit `2`), composing additively as `BuiltDocument.bundledLatin ?? true`, then `BuiltDocument.fonts`, then CLI `--font` in flag order.
- **`--page <selector>` (`check -f layout` and `render --debug` only):** Leading `#` strips only the first `#` to force `Page.id` lookup (required for all-digit IDs like `#1`; bare `#` fails with `INVALID_PAGE_SELECTOR`). Bare ASCII digits parse as 1-based `u32`; other strings pass verbatim as `Page.id` without trimming or comma splitting.
- **`f10 render` specifics:** `-o -` streams raw bytes to stdout and moves status to stderr. Output buffers fully in memory before creating missing parent directories, and `--font-map <from=to>` (PPTX only) splits on the first `=`.
- **`f10 video check` / `render`, `f10 guide` & `f10 agent init`:**
  - See `references/video-audio-and-cli.md` Sections 3–4 for `f10 video check`/`render` flags, `F10_FFMPEG_PATH`, and `VideoError`.
  - `f10 guide all` concatenates `SKILL.md` and all reference guides joined by `\n\n---\n\n`; `f10 agent init` refuses target overlaps with the package root or packaged skill directory even under `--force` (exit `2`).

### Exit Codes

- `0`: Help/version, `guide`, `agent init`, clean or warning-only `check`/`render`/`video check`/`video render`, or `--debug`.
- `1`: Pass 3 hard `error` diagnostics (`check` across whole document even with `-p`, strict `render`), or video hard errors / `VIDEO_RENDER_BLOCKED`. `check` and `video check` still write the full report to `stdout` on exit `1`.
- `2`: Fail-fast `F10Error`, operational `VideoError`, CLI usage/conflict, input load, skill, or I/O error (writes errors to `stderr` only).

## 5. Editable PPTX Export Contracts

- **Geometry & grouping:** Requires uniform page sizes in `72..=4032pt` (`1..=56in`; mixed page sizes or out-of-range dimensions throw `PPTX_EMIT_FAILED`). Containers emit flat in z-order (painted single-child `box -> text` merges when geometry allows); `chart` nodes emit as grouped shapes so all 18 presets and 11 marks stay click-through editable.
- **Diagrams vs SVGs:** `diagram` nodes emit flat editable cards/labels (respecting `fontMap`), unglued `straightConnector1` shapes for arrowed rules/straight edges/bus segments, and open `<a:custGeom>` polylines for multi-segment `elbow`/`corridor` routes (never connector glue).
  - Pure-vector `SVG`/`SVGZ` embeds with a 2x fallback PNG; SVGs containing `<text>`, embedded `WebP`, or nested `SVG` rasterize to PNG (capped at `2048px` max edge).
- **Fonts & host metric behavior:** `f10` does not embed fonts inside `.pptx`; PowerPoint resolves family names (after case-insensitive `fontMap`) on the host OS.
  - Non-soft-wrapped text boxes automatically set `wrap="none"` when horizontal slack is below `max(4pt, 8% of text width)`; table cells have no `wrap="none"` equivalent in DrawingML.
  - Omitted `text.align` resolves `"start"`, emitting left alignment for LTR paragraphs and right alignment (`rtl="1"`) for RTL paragraphs; set explicit `align: "center"` or `"end"` when text is positioned by a parent container so substituted fonts stay anchored.
  - DrawingML has no OpenType `tnum` toggle (tabular digit alignment depends on the host font's default figures) and maps font weights to binary bold (`weight >= 600` bold, `< 600` regular).
- **Other PowerPoint fidelity bounds:**
  - EXIF `2..=8` JPEGs and `WebP` normalize losslessly to PNG; zero-padding `box(clip: true, radius > 0) -> image` emits rounded image shapes.
  - Hyperlinks keep run color, but PowerPoint always underlines links even when `linkUnderline: false`. `Page.bookmark` outlines omit; `pageNumber`, `totalPages`, `pageRef`, and `#pageId` slide jumps emit.
  - `box.opacity` multiplies into child alpha rather than flattened PDF group compositing.
  - `list` auto-numbering inherits bold/italic from the first run; custom suffixes (other than `.` or `)`), depths `> 8`, or `start > 32767` emit styled prefix runs instead.
  - Clipped chart circles, polygons, closed paths, and rects pre-clip geometrically, splitting clipped stroked shapes into a borderless clipped fill shape and an open clipped stroke shape so no stroke is drawn along the clip edge.
