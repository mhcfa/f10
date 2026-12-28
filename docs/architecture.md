# f10 architecture

Programmatic document compiler: author fixed-page spreads in TypeScript, verify layout deterministically in memory, emit print-grade PDFs, editable PPTX decks, and deterministic RGBA8/PNG frames via a pure Rust core compiled to WASM, and compose audio-driven narrated MP4 briefings with `.srt`/`.vtt` sidecars via `"f10-engine/video"`.

Scope: durable invariants, module boundaries, contracts, and entrypoints. Field-level schemas, validation micro-rules, `pt` constants, and internal helpers belong in source (`crates/f10-core/src/spec/`, `ts/src/spec.ts`) and authoring docs (`ts/skills/f10-reporting/`). Do not fold implementation details or step history here.

---

## 1. Core invariants

1. **Single layout brain:** Text shaping (`parley`), line breaking, container/table sizing, chart fitting, and PDF/PPTX/raster emission (`krilla`, pure-Rust OOXML, `tiny-skia` + `skrifa` + `resvg`) run inside one Rust core using real font bytes. Never approximate text metrics in host SDKs or shell out to external layout/document binaries.
2. **Canonical IR & explicit binary boundary:** `DocumentSpec` is pure canonical JSON (zero shorthand sugar, zero base64). Font and image bytes cross into Rust strictly as raw byte buffers via a reusable `FontSet` (`Arc<[u8]>` blobs) and borrowed per-compile `ImageAssets`.
3. **Pure in-memory, hermetic core:** Zero filesystem I/O, subprocesses, or host OS font discovery inside `f10-core` or `f10-wasm`. `parley` runs with `system_fonts: false`; `usvg` binds strictly to `FontSet` with filesystem image resolution disabled. Unmapped codepoints emit `MISSING_GLYPH` rather than OS fallbacks.
4. **Two-stage error lifecycle:**
   - Pass 1–2 (`Err(F10Error)`, fail-fast): strict `#[serde(deny_unknown_fields)]`, finite numbers, reference integrity, hermetic font resolution, and full asset validation abort `compile()` immediately.
   - Pass 3 (`CompiledDocument.diagnostics()`, collected): layout, glyph, and chart diagnostics collect across all pages in one pass. `emit_pdf()`, `emit_pptx()`, `emit_png()`, `emit_frame()`, and `raster_session()` refuse `Error`-severity diagnostics (`EMIT_BLOCKED`); `emit_debug_pdf()` renders a visual X-ray PDF without any `force` bypass flag.
5. **Bit-for-bit determinism:** Identical `DocumentSpec` JSON + identical asset bytes produce identical coordinates, diagnostics, `.pdf`, `.pptx`, RGBA8 frame, and `.png` bytes across native and WASM SIMD128 (`IndexMap`/`IndexSet` ordering, AST-traversal asset deduplication ignoring unused inputs, no wall-clock PDF/ZIP/PNG timestamps).
6. **Fixed-page spatial isolation:** Every deliverable is an ordered list of explicit, self-contained spreads with independent 1:1 `Page` -> `LaidOutPage` solving. Overflow emits `OVERFLOW` rather than silent clipping or surprise extra pages; `box.clip` is strictly a paint-time mask (only `image` `fit: "cover"` crops without overflowing).
7. **Slot-first `1pt = 1pt` vector charts:** Layout solves container bounds first; `f10_core::charts` emits backend-neutral `ChartScene` primitives directly at the exact resolved `(widthPt, heightPt)` using core `FontMeasurer` and the active theme.
8. **One-way build artifacts:** Emitted `.pdf`, `.pptx`, `.png`, and `.mp4` files are compiled outputs, not two-way editable source.

---

## 2. Compilation pipeline

Linear 4-pass pipeline with zero fixpoint loops and independent per-page layout:

```mermaid
flowchart TD
    Author["TypeScript SDK (DocumentSpec / BuiltDocument)"] --> IR["Canonical IR: DocumentSpec JSON"]
    Assets["FontSet (reusable Arc blobs) + ImageAssets (per-compile bytes)"] --> P2
    IR --> P1["Pass 1: Ingest & Validate (NodeId-indexed AST)"]
    P1 --> P2["Pass 2: Bind & Hydrate (themes, fonts, images, pageRef)"]
    P2 --> P3["Pass 3: Shape, Layout & Charts (parley + solver + charts)"]
    P3 --> Compiled["CompiledDocument (shared CompiledInner: AST + LaidOutDocument + diagnostics)"]
    Compiled --> Audit["Audit Facade (diagnostics, to_markdown, summary, targets)"]
    Compiled --> PDF["PDF Emitter (krilla: emit_pdf / emit_debug_pdf)"]
    Compiled --> PPTX["PPTX Emitter (pure-Rust OOXML: emit_pptx)"]
    Compiled --> Raster["Raster Emitter (tiny-skia + skrifa + resvg: emit_png / emit_frame / RasterSession)"]
    IR -.-> Web["Deferred: Read-Only Web Viewer"]
    Compiled -.-> Future["Deferred: SVG Preview"]
```

| Pass | Module | Input -> Output | Failure mode | Responsibilities |
| :--- | :--- | :--- | :--- | :--- |
| **1. Ingest & validate** | `compiler/ingest/` | UTF-8 JSON -> `ValidatedDocument` | `Err(F10Error)` with 0-based `astPath` | Strict `camelCase` tagged unions (`#[serde(tag = "type", rename_all = "camelCase")]`, `deny_unknown_fields`); pre-order `NodeId` arena; finite `-0.0`-normalized numbers; control-character hygiene; color, token, URL/`#pageId`, page-unique `NodeSpec.id` (`ElementId`, `DUPLICATE_NODE_ID`) and `InlineSpec::Span.id` (`SpanId`, `DUPLICATE_SPAN_ID`), lexically scoped `diagram` anchor/connector, structural, table, format, and eager chart validation. |
| **2. Bind & hydrate** | `compiler/bind/` | `ValidatedDocument` + `FontSet` + `ImageAssets` -> `BoundDocument` | `Err(F10Error)` with 0-based `astPath` | Theme-free lowering; eager font-family checks across all `Document.themes`; lexical `ColorSpec -> Rgba` scoping; static one-pass `pageNumber`/`totalPages`/`pageRef(Page.id)`; WYSIWYG inline run flattening (no core text transforms) with zero-split UTF-8 byte-range sidecar capture for named `InlineSpec::Span`s on `BoundPage.spans`; table style resolution; deterministic AST-order image sniffing/decoding (`PNG`, `JPEG` + EXIF `1..=8`, `WebP`, feature-gated vector-only `SVG`/`SVGZ` rejecting applied `<filter>`). |
| **3. Shape, layout & charts** | `compiler/layout/` | `BoundDocument` -> `LaidOutDocument` + sorted `Diagnostic[]` | Collected Pass 3 diagnostics (`ChartError` still fails fast) | Per-page `measure` -> `place` constraint solver (Pass 3a) + two-phase post-place `diagram` connector routing, `Unbounded` label layout & unified collision audit (Pass 3b) in top-left PostScript points (`1pt = 1/72in`); `parley` shaping (`'tnum' 1`, ligatures, LTR/RTL, CJK `.ttc`, variable-font `wght`/`wdth`/`ital`/`slnt` + auto-bound `opsz` + `MVAR` `cpht`); closed-form `Pt -> Auto -> Fr` table column sizing; layer-preserving semantically tagged `ChartScene` (`ChartPrimitive::Tagged`) emission at solved bounds; error-recovery traversal so every `NodeId` resolves for audit/debug while blocking `emit_pdf()` / `emit_pptx()` / `emit_png()` / `emit_frame()` / `raster_session()` on `Error`-severity diagnostics. |
| **4. Audit & emit** | `compiler/{inspect,emit,compiled}` | `CompiledDocument` -> text / JSON / PDF / PPTX / RGBA8 / PNG bytes | `Err(F10Error)` (`InvalidPageSelector`, `InvalidPptxOptions`, `InvalidRasterOptions`, `InvalidFrameState`, `EmitBlocked`, `PdfEmitFailed`, `PptxEmitFailed`, `RasterEmitFailed`) | In-memory layout audit (`diagnostics`, `to_markdown`, `summary`, `targets`), strict `krilla` PDF 1.7 emission (`emit_pdf`), permissive pasteboard X-ray PDF (`emit_debug_pdf`), feature-gated pure-Rust OOXML `.pptx` emission (`emit_pptx`: uniform-size slides, flat containers + `box -> text` merge, native `<a:tbl>` tables, deduplicated media + `<asvg:svgBlip>`/`resvg` SVG fallback, grouped `<p:grpSp>` charts, unglued native `straightConnector1` / `<p:sp>` `<a:custGeom>` diagram `edge`/`bus` connectors, and `PptxOptions.fontMap`), and feature-gated pure-Rust `tiny-skia` frame/PNG rasterization (stateless `emit_png` / `emit_frame` and `raster_session` -> `RasterSession`: default-on `raster` feature with `tiny-skia/simd`, opaque `#FFFFFF`-backed RGBA8, `skrifa` `SmoothMode::Light` hinted glyph outlines, isolated `resvg` SVG blitting, per-session caches, deterministic PNG output, optional animated `FrameState` overrides including pooled-mask `SpotlightSpec` `Page.fill` dimming, seam-free multi-rect `FrameTarget::Span` compositing, and single-pass canvas-aspect vector `CameraSpec` framing with unified MediaBox clipping, and full-canvas cross-page `Fade` / `Slide` transitions; PDF/PPTX/raster pass through `ChartPrimitive::Tagged` transparently). |

- **Internal state:** `CompiledDocument` wraps immutable `Arc<CompiledInner>` (bound AST, `NodeId`-linked `LaidOutDocument` geometry tree, sorted diagnostics, and snapshot `FontSet`) in `compiler/mod.rs` so `RasterSession` shares compiled state in `O(1)` as an owned `'static + Send + Sync` handle without duplicating semantic payloads or coupling `emit/` to `compiled/`.
- **Indexing convention:** User-facing APIs, `PageSelector`, `summary()`, and `Diagnostic.page` use **1-based** physical page numbers (`NonZeroU32`). JSON `astPath` strings use **0-based** indices (e.g., `pages[0].root`).

---

## 3. Core grammar & layout laws

Core IR is closed, domain-agnostic, and governed by 6 laws:

1. **Single ownership & zero IR sugar:** `box` solely owns sizing (`width`, `height`, `maxWidth`, `aspect`), visual surfaces (`padding`, `fill`, `stroke`, `radius`, `clip`, `opacity`), and optional diagram anchor IDs (`anchor`). `diagram` is a single-child identity pass-through container scoping post-layout `connectors` and composable `NodeSpec` labels without reserving layout space. Parent slots solely own placement (`stack`/`row` `auto | flex`, `grid` 0-based coordinates/spans, `layer` `align`/`valign`/`inset`). Container `align`/`valign` always aligns children inside itself—never itself inside its parent. Ergonomic shorthands live strictly in outer SDKs.
2. **Mathematical identity defaults:** Omitted container geometry defaults strictly to identity (`0pt` padding, gaps, radius, inset, and page margins; no `margin` property; `None` fill/stroke; `1.0` opacity; `start` alignment). Zero hidden Rust magic defaults and zero core text transforms (`uppercase`, auto-NBSP).
3. **Uniform axis boundedness:** Every layout call receives `BoxConstraints { width, height }` where each axis is independently `Tight(Pt)`, `Loose(Pt)`, or `Unbounded`. Violations emit `UNBOUNDED_SIZE`:

   | Boundedness requirement | Primitives |
   | :--- | :--- |
   | **Both axes bounded** | `chart`, `layer` |
   | **Main axis bounded** | `rule`, `stack`/`row` (with `flex` child or `justify != start`), `grid` (with `fr` track on that axis), `table` (with `fr` column horizontally) |
   | **At least one axis bounded** | `image` (derives unbounded axis from natural aspect), `box(aspect)` |
   | **Works unbounded** | `text`, `list`, `box` (explicit or intrinsic), `diagram` (pass-through; inherits `child` requirements; connector labels measure `Unbounded x Unbounded`), all-`auto` `stack`/`row` (`justify: start`), `pt`/`auto`-only `grid`/`table` |

4. **Slot `stretch` vs. explicit child size:** Containers use `start | center | end | stretch` (`text`/`table` use `start | center | end`). `stretch` passes `Tight` constraints only to unsized axes; explicitly sized child `box`es receive `Loose` bounds and align inside the slot (emitting `OVERFLOW` if larger).
5. **Closed-form single-pass solving:** Zero fixpoint loops, zero Flexbox shrink negotiation, zero two-pass elastic cross-axis re-solving, and strictly proportional `fr` tracks in `grid` and `table`.
6. **Explicit resolution lattices:** Lexical complete-theme scoping (`Document.defaultTheme -> Page.theme -> box.theme`), strict `TABLE_FILL_CONFLICT` on colliding explicit body `row.fill` vs. `column.fill`, and deterministic adjacent-row border collapse—zero silent winner-picking.

### Primitive & chart catalog

| Category | Variants |
| :--- | :--- |
| **Shell** | `Document`, `Page` (full-bleed `0pt` margin, per-page size/orientation, optional `id`, `fill`, `pageNumber` override, `bookmark`, `theme`) |
| **Containers (6)** | `box`, `stack`, `row`, `grid`, `layer`, `diagram` (lexical anchor scope + post-layout `edge`/`bus` connectors and composable labels) |
| **Leaves (6)** | `text`, `list`, `table`, `image`, `chart`, `rule` |
| **Inline runs** | `text`, `strong`, `emph`, `sup` (non-nested), `link` (non-nested; `http:`/`https:`/`mailto:` or `#pageId`), `span`, `pageNumber`, `totalPages`, `pageRef` |
| **Chart presets (18)** | `timelineBars`, `stackedTimelineBars`, `groupedBars`, `varianceBridge`, `multiScenarioLines`, `stackedArea`, `horizontalBars`, `groupedHorizontalBars`, `stackedHorizontalBars`, `footballField`, `scatter`, `bubble`, `xyLines` (dual-numeric `linear`/`log10` axes), `pie`, `donut` (polar; no `marks` or axis domains), `treemap`, `groupedTreemap` (proportional area tiling — squarified, plus `columns` mode on `groupedTreemap`; no `marks` or axis domains), `sankey` (staged forward-only flow DAG; no `marks`, legend, or axis domains) |
| **Chart marks (7 + 4 XY)** | Categorical (`ChartMarkSpec`): `referenceLine`, `categoryLine` (`start \| center \| end`, default `center`), `band`, `pointMarker`, `growthArrow`, `callout`, `lineOverlay` (vertical presets only; `primary` + at most one `secondary` right Y-axis). Dual-numeric (`XyChartMarkSpec`, `scatter`/`bubble`/`xyLines` only): `referenceLine` (`axis: "x" \| "y"`), `band` (`span.type: "x" \| "y"`), `pointMarker` (`x`, `y`), `callout` (`x`, `y`) |

- **Node & inline span identity (`NodeSpec.id`, `InlineSpec::Span.id`):** Optional page-unique `ElementId` across all 12 node specs (same strict syntax as `Page.id`/`box.anchor`, distinct namespaces; Pass 1 enforces per-page uniqueness via `DUPLICATE_NODE_ID`, including nodes inside `diagram` connector-label subtrees). `InlineSpec::Span` independently accepts optional `id` (`SpanId`, page-unique via `DUPLICATE_SPAN_ID`, distinct from `NodeSpec.id`) and optional `style` across `text` (including connector labels), `list` items, and `table` cells; Pass 2 records UTF-8 byte ranges in `BoundPage.spans` without splitting shaping runs so PDF/PPTX bytes remain bit-for-bit identical. Both are distinct from non-unique diagnostic `label` and `diagram`-local `box.anchor`.
- **Outer chart chrome, structural controls & semantic tagging:** `ChartSpec` carries no `title`/`subtitle`/`source`; compose outer chrome with `text` / `exhibit` nodes outside the chart slot. Per-chart structural chrome controls (axis/gridline/spine/zero-baseline/tick-mark visibility, top X-axis placement, top-tick unit mode) live as canonical flat chart DTO fields folded into shared Pass 1–3 frame-chrome structs rather than coupling structural switches into visual-only `ChartThemeSpec`. Chart-internal multi-line text (`\n`) emits stacked `ChartPrimitive::Text` leaves under a single `ChartPrimitive::Tagged` wrapper so PDF, PPTX, and raster emitters remain backend-neutral. All 18 presets and 11 marks emit layer-preserving `ChartPrimitive::Tagged` wrappers on `ChartScene` separating `Chrome` from authored-order `ChartTarget` data/mark primitives and geometry anchors (transparent to PDF/PPTX/raster emission).
- **Themes & color:** Named complete themes in `Document.themes` (`colors`, `fonts`, `textStyles`, `tableStyles`, optional `chart`—required when rendering a `chart` under that theme via `MISSING_CHART_THEME`, including optional density-scaled `lineWidths` for `primary`/`secondary`/`muted` series strokes). `Theme.colors` accepts literal `#RRGGBB`/`#RRGGBBAA` hex only (no token aliases); `ColorSpec` disjointly parses `#...` as literal and non-`#` as token. Bidirectional theme switching works on `Page` and `box` (`sRGB` + alpha; `solid` and `linearGradient` fills).
- **Zero-framework boundary:** Custom document layouts, themes, and external data compose in caller code on top of public `"f10-engine"` exports—no bundled opinionated document presets, runtime plugin registries, lifecycle hooks, core AST extensions, or built-in spreadsheet/`f8` adapters.

---

## 4. Diagnostics, audit facade & CLI

- **Pass 3 diagnostics (`DiagnosticCode`, closed 8-variant enum):** Hard errors (`Severity::Error`): `OVERFLOW`, `UNBOUNDED_SIZE`, `GRID_COLLISION`, `GRID_OUT_OF_BOUNDS`, `MISSING_GLYPH`, `CHART_TOO_SMALL`, `CHART_LABEL_COLLISION` (aggregating deterministic capped culprit details across all chart families). Advisory warnings (`Severity::Warning`, non-blocking for `emit_pdf()`/`emit_pptx()`/`emit_png()`/`emit_frame()`/`raster_session()` and `f10 check` exit code `0`): `CONNECTOR_COLLISION` (post-routing `diagram` segment-vs-obstacle, label-vs-obstacle, and label-vs-label intersections with capped culprits). Flat 9-field `Diagnostic` (`code`, `severity`, `page`, `pageId`, `nodeId`, `astPath`, `label`, `ancestorLabel` [mutually exclusive with `label` on compiler diagnostics], `message`), sorted deterministically by `sort_diagnostics`. No heuristic contrast or ink-density linters in core.
- **Fail-fast errors (`ErrorCode`):** Unified flat enum at crate root (`f10_core::ErrorCode`, 43 variants, including `DUPLICATE_SPAN_ID`, `RASTER_EMIT_FAILED`, `INVALID_RASTER_OPTIONS`, and `INVALID_FRAME_STATE`), mirrored 1:1 in `f10-wasm` and TS `CORE_ERROR_CODES`. TS unions `CORE_ERROR_CODES` (43) + `RUNTIME_ERROR_CODES` (4 host lifecycle codes: `NOT_INITIALIZED`, `INIT_IN_PROGRESS`, `INIT_FAILED`, `HANDLE_DISPOSED`) into `ERROR_CODES` (47) on flat `F10Error` (`name = "F10Error"`, `code`, `message`, optional own `astPath`). `F10Error::EmitBlocked` carries `EmitTarget::{Pdf, Pptx, Raster}`. Node video operational failures (WAV, audio files, FFmpeg, worker pool, caller aborts, blocked render) use a dedicated `VideoError` contract (`VIDEO_ERROR_CODES`, 7 codes including `WORKER_FAILED`, `VIDEO_ABORTED`, and `VIDEO_RENDER_BLOCKED`, `ts/src/node/video/errors.ts`), keeping `CORE_ERROR_CODES` (43) and `ERROR_CODES` (47) unchanged.
- **`CompiledDocument` facade (Rust: 11 methods; root TS `"f10-engine"` exposes 10 static methods, while `RasterSession` / `openRasterSession()` stay internal to `ts/src/video/runtime.ts`):**
  - `diagnostics()` — sorted Pass 3 diagnostics.
  - `has_errors()` / `hasErrors()` — `true` iff any Pass 3 diagnostic has `Severity::Error`.
  - `summary()` — `DocumentSummary` with 1-based `PageSummary` entries, `canEmitPdf`, and `diagnosticsByCode`.
  - `targets()` — unconditional, deterministic AST-order `DocumentTargets` inventory across all pages (1-based `page`, `pageId`, `size`), named (`NodeSpec.id`) nodes (`nodes`) with resolved `Rect` and optional composite sub-target details for `chart` (presets, categories/series, marks, authored-order `ChartTarget` entries with `hasShape`/`hasLabel`, squarified `layoutOrder` on `treemap`/`groupedTreemap`, and optional positive-area page-space `rect` matching `resolve_chart_emphasis_bbox`), `table` (page-space `rect`s on header/body rows, physical `cells` [`colStart`, `colSpan`, `rect`], and columns), `list` (DFS items with `depth` and `rect`), `diagram` (AST-pre-order lexical `anchors` with `rect`, optional `elementId`, and `parentAnchor`, plus connectors, branches, and label `elementId`s/`rect`s), and `image` (`TargetImageFormat`, plus on SVGs: pre-order unique `svgElements` with `id`, `SvgElementKind`, viewport-clipped page-space `rect`, and optional `parentId`, and deduplicated `duplicateSvgIds`), and named inline spans (`spans`: `SpanTargetInfo` with `id`, `astPath`, optional nearest named `ownerNodeId`, `text`, and post-shaping per-line typographic `rects`).
  - `to_markdown("layout", options)` / `toMarkdown(...)` — token-efficient exact-geometry tree with `| id=<id>` on named nodes (after `[<x>,<y> <w>x<h>pt]`, before `| theme=<id>`), solved chart layout telemetry (`plotBox` margins, resolved axis domains including `log10` tags, `xTicks`, legends, `valLabels`, `endLabels`, `stackedArea`, `polar`, `sankey`, `treemap`), `diagram` anchor/collision counts, per-connector `[conn i]` telemetry (`edge`/`bus` resolved ports, projection, routes/crossbars, segment counts, arrows, inline `!OVERFLOW` / `!CONNECTOR_COLLISION` cues), `box.anchor`, and indented `[conn i label j]` / `[conn i branch b label j]` subtrees (including inline `!CONNECTOR_COLLISION` on colliding label pairs), supporting `PageSelector` (`Number` / `Id`) and `WrapperDisplay` (`collapsed` default—collapsing only unpainted, unlabeled, unnamed, unanchored, diagnostic-free single-child `box`es so painted `fill`/`stroke`, `id`-bearing, and anchored wrappers stay visible—vs. `expanded`).
  - `emit_pdf()` — strict PDF 1.7 bytes; rejects documents with `Error`-severity diagnostics (`EMIT_BLOCKED`).
  - `emit_debug_pdf(options)` — permissive pasteboard X-ray PDF (`PageSelector` + `WrapperDisplay` collapse parity with `to_markdown`) highlighting slack, bounds, overflows, collisions, missing glyphs, chart plot boxes, and diagram X-ray overlays (teal scope frames, deduplicated port diamonds, `#<anchor>` pills, and amber colliding segment/obstacle/label/overlap highlights).
  - `emit_pptx(options)` — strict editable OOXML `.pptx` bytes with case-insensitive `PptxOptions.fontMap`; validates options (`INVALID_PPTX_OPTIONS`), rejects `Error`-severity diagnostics (`EMIT_BLOCKED`), emits unglued vector diagram `edge` (`straightConnector1` / `<p:sp>` `<a:custGeom>`) and `bus` (`1 + 1 + N` `straightConnector1`) connectors (never `<a:stCxn>`/`<a:endCxn>`), and requires uniform page sizes within `72..=4032pt` (`PPTX_EMIT_FAILED`).
  - `emit_png(page, options)` / `emit_frame(page, options)` (`CompiledDocument.emitPng()` / `emitFrame()` at root `"f10-engine"`) — stateless single-page static PNG or opaque RGBA8 `RasterFrame` emission (rejects `Error`-severity diagnostics with `EMIT_BLOCKED` and invalid options with `INVALID_RASTER_OPTIONS`, managing transient session cleanup internally).
  - `raster_session(options)` (internal TS `openRasterSession(compiled, options?)` -> `RasterSession` in `ts/src/video/runtime.ts`) — opens an owned `'static + Send + Sync` `RasterSession` sharing `Arc<CompiledInner>` in `O(1)`; supports `RasterSize::Scale { scale }` (default `2.0`, max `64.0`) and `RasterSize::Canvas { width, height }` (uniform centered `contain` scaling with `Page.fill`-matched mattes and MediaBox clipping), validates `raster` feature (`RASTER_EMIT_FAILED`), options (`INVALID_RASTER_OPTIONS`), and `Error`-severity diagnostics (`EMIT_BLOCKED`, `EmitTarget::Raster`), and exposes capped (`16_384px` / `256 MiB`) opaque `#FFFFFF`-backed RGBA8 (`alpha == 255`) and deterministic PNG rendering:
    - `page_pixel_size(page)` — resolved `(width, height)` pixel dimensions.
    - `render_frame(page, state?)` / `render_png(page, state?)` — resting-state byte-identical when `state` is `None`/default/identity; optional animated `FrameState` overrides (validated upfront via `INVALID_FRAME_STATE`, including `FrameTarget::TableCell` [`TableSection::{Body, Header}` with `colSpan`-owning canonicalization], `FrameTarget::DiagramAnchor` lowering directly to `ResolvedTarget::Node`, `FrameTarget::SvgElement` allowed in `overrides`/`EmphasisBox`/`SpotlightCutout` while rejecting `WipeReveal` and nested active ancestor-descendant `StrokeReveal`, and `FrameTarget::Span` allowed in `EmphasisBox`/`SpotlightCutout` and rejected in `overrides`) support tight-bbox isolated opacity layers (`ChartRole::Data` dimming keeping `ChartRole::Chrome` crisp), cumulative axis-aligned `Transform2D` (`Center` / `Baseline` anchor, resting-scale glyph-cache reuse and unsnapped vertical motion), chart-only left-to-right `WipeReveal { progress, bounds }` (`WipeBounds::{Target, PlotBox}`, allowed strictly on `ChartRole` and `Chart`), pooled-mask `SpotlightSpec` page dimming (`SpotlightCutout` rounded-rect cutouts in Pass 1 camera space—building one `FillRule::Winding` path across all line rects for multi-rect `FrameTarget::Span` cutouts before applying `weight` once—painting the effective `#FFFFFF`-pre-blended `Page.fill` wash below `EmphasisBox`es), active post-page `EmphasisBox` overlays (`Target` or `Rect`, `EmphasisStyle::{Box, Underline, Wash}`, `EmphasisFillBlend::{Auto, Multiply, Screen, SourceOver}` resolving `Auto` from `Page.fill` WCAG sRGB relative luminance with direct alpha-scaled blend fills, progressive `progress` reveal, single pooled-mask union compositing for multi-rect `Wash`/`Box` fills, and multi-subpath sequential `Underline`/`Box` stroke reveal), adaptive Gauss-Legendre + De Casteljau `QuadTo`/`CubicTo` and piecewise-linear geometric arc-length & generalized even-length `dasharray`/finite-`dashoffset`/dotted `StrokeReveal { progress, fill_mode?, order? }` (`0 px` dash drift, opinionated `LateFade` arrowheads, `AlongStroke` line markers, `Sequential` strokes, `PerSubpath` `LaidOutConnector::Bus` junction-split fan-out, bus tree max-opacity crossbar sub-spans & trunk dimming in ascending opacity groups with zero T-junction double-paint, and pooled-mask dimmed opaque connector-label pill knockout), pure-Rust animated SVG rasterization (`raster/svg.rs`: resting `resvg` fast path, `SvgDrawFillMode::{TraceThenFill, Fade}`, `SvgDrawOrder::{Sequential, Parallel}`, anonymous wrapper hoisting, dynamic isolated-group bounds with scale-aware AA/trace padding, and per-`SvgElement` `opacity`/`transform`/`stroke_reveal`), table row/column/cell overrides with horizontal-rule ownership and dash-preserving, cell-alpha-scaled vertical-rule Y-band clipping, and optional single-pass 2D canvas-aspect vector `CameraSpec { rect }` (max `64x` uniform `contain` framing against target viewport `(vp_w, vp_h)` within the resting canvas matte envelope `[rest_x0, rest_x1] x [rest_y0, rest_y1]` intersecting the page, so zoomed portrait pages expand full-bleed across widescreen canvases while mid-flight optical dolly viewports track asymmetric mattes cleanly, unified zoomed MediaBox clipping for mid-zoom mattes and fractional `Scale` edges, camera-mapped `LinearGradient` `Page.fill` with steady outer `Canvas` borders, resting-scale glyph-cache reuse with unsnapped Pass-1 baselines, and Pass-1 `SpotlightSpec`/`EmphasisBox` camera space).
    - `render_transition(from_page, to_page, transition)` / `render_transition_png(from_page, to_page, transition)` — composites lazily reused full-canvas scratch pixmaps in Rust (`Fade` and `Slide` `Left`/`Right`/`Up`/`Down`; rejecting mismatched `Scale` page pixel sizes with `RASTER_EMIT_FAILED`).
- **CLI (`f10` -> `dist/node/bin.js`):** Zero-dependency Node CLI (`node:util` `parseArgs`) accepting `.json`, `-` (UTF-8 JSON stdin), and native Node ESM/CJS/TS modules exporting a `DocumentSpec`/`BuiltDocument` (or `StoryboardSpec` for `video`) or zero-arg sync/async factory.
  - `f10 check` — `-f`/`--format layout|summary|json`, `-p`/`--page`, repeatable `--font <path>` (regular file or font dir, resolved from `cwd`, composed additively after `BuiltDocument.fonts` respecting `BuiltDocument.bundledLatin ?? true`).
  - `f10 video check <slides> <storyboard>` — FFmpeg-free spatial, local beat-WAV/music-bed readability, and CFR temporal audit (accepts `-` on at most one input); `-f`/`--format text|json`, repeatable `--font <path>`. Canvas dimensions (`storyboard.video`, omitted -> derived from first referenced page's aspect ratio at `1080px` short edge @ `30fps`) and background music (`storyboard.music`) live solely in `StoryboardSpec`.
  - `f10 video render <slides> <storyboard> -o <path>` — lazy dynamic `import("../video/render.js")` (keeping `bin.js` and `check.js` FFmpeg-free and worker-free) rendering portable BT.709 H.264/AAC CFR `.mp4` and optional atomic `.srt`/`.vtt` sidecars (accepts `-` on at most one input; rejects `-` on `-o`/`--srt`/`--vtt`); `-o`/`--output <path>`, `--draft` (`720px` short edge @ `15fps` derived from page aspect ratio or downscaled valid `storyboard.video`), `--srt <path>`, `--vtt <path>`, repeatable `--font <path>`. Reads `F10_FFMPEG_PATH` (default `"ffmpeg"`); writes plain-text status to `stdout` and TTY-aware throttled progress (`200ms` TTY / `2000ms` non-TTY) to `stderr`.
  - `f10 render -o <path|->` — buffers strict PDF, `--debug` X-ray PDF, or editable PPTX fully in memory before creating missing parent directories and writing; `-f`/`--format <pdf|pptx>` (defaults to `pptx` when `-o` ends with `.pptx`, else `pdf`), repeatable `--font-map <from=to>` (PPTX only), `--debug`/`-p` (PDF only), and repeatable `--font <path>`.
  - `f10 guide [--list] [topic]` — streams packaged `dist/skills/f10-reporting` docs (`layout`, `charts`, `themes`, `diagnostics`, `video`, `all`).
  - `f10 agent init [--dest <dir>] [-f|--force]` — scaffolds `dist/skills/f10-reporting` into `<dest>/.agents/skills/f10-reporting` with `realpathSync.native` nearest-ancestor self-copy protection and clean replace under `--force`.
  - **Exit codes:** `0` clean or warnings-only (`check`, `video check`, `video render`, `render` PDF/PPTX/`--debug`, `guide`, `agent init`, help/version), `1` Pass 3 hard diagnostics on `check`, `EMIT_BLOCKED` on strict PDF/PPTX `render`, or spatial/temporal hard errors on `video check` / `video render` (`VIDEO_RENDER_BLOCKED`), `2` fail-fast Pass 1–2, `VideoError` (WAV/audio-file/FFmpeg/worker/abort), lifecycle, selector, PPTX option/mixed-size, usage, input, skill, or I/O error.

---

## 5. Stack, runtime boundaries & workspace

### Rust stack (`edition = "2024"`, `unsafe_code = "forbid"`)

| Concern | Crates | Notes |
| :--- | :--- | :--- |
| **Schema & errors** | `serde`, `serde_json` (`float_roundtrip`), `thiserror`, `indexmap` | Strict exact-float JSON parsing, deterministic ordering, structured errors |
| **Text shaping** | `parley` (`default-features = false, features = ["std"]`), `skrifa` | Hermetic in-memory shaping (`system_fonts: false`), `fvar` validation, `MVAR`-aware `cap_height_pt`, and `SmoothMode::Light` hinted glyph outlines |
| **Layout & charts** | Internal `compiler/layout/` & `charts/` | Custom `measure` -> `place` solver + backend-neutral semantically tagged `ChartScene` (`ChartPrimitive::Tagged`) |
| **Default fonts** | `f10-fonts` (optional `bundled-fonts` feature) | 6 variable Latin `.ttf` faces (`Instrument Sans`, `JetBrains Mono`, `Newsreader`, ~1.68 MiB); `f10-core` stays font-free |
| **Images & PDF** | `krilla` (`raster-images`), `png`, `zune-jpeg`, `image-webp`, optional `krilla-svg` + `usvg` (`text`) + `resvg` + `tiny-skia` | Pure in-memory PDF 1.7 with static/variable font subsetting (`glyf`/`gvar`, `CFF2` -> static `CIDFontType2`), eager raster validation, and SVG fallback PNG rasterization; `svg` feature enabled by default |
| **PPTX (OOXML)** | Optional `flate2`, `crc32fast` (`pptx` feature, enabled by default) | Pure-Rust deterministic ZIP + scoped XML 1.0 OOXML writer (`unsafe_code = "forbid"`, zero external binaries) |
| **Raster / PNG** | Optional `tiny-skia` (`simd` via default-on `raster` feature), `skrifa`, `png`, optional `resvg` | Pure-Rust opaque `#FFFFFF`-backed RGBA8 frame and deterministic PNG emission (`RasterSession`); `[profile.release.package.tiny-skia]` & `tiny-skia-path` set `opt-level = 3` |
| **WASM bridge** | `wasm-bindgen`, `js-sys` | `--target web` pure ESM, zero `fs` imports, `.cargo/config.toml` `-C target-feature=+simd128` for `wasm32-unknown-unknown` |

### WASM & package boundaries

- **WASM transport (`crates/f10-wasm`, default features `bundled-fonts`, `svg`, `pptx`, `raster`; `wasm32-unknown-unknown` `+simd128` via `.cargo/config.toml`):**
  - Specs, options (`FrameState`, `TransitionSpec`), and structured audit outputs (`DocumentSummary`, `DocumentTargets`) cross strictly as UTF-8 JSON strings into/from `serde_json` (no `serde-wasm-bindgen`, no `any` in `ts/src/wasm-contract.d.ts`); TS enforces finite-number serialization on animation/transition payloads (`INVALID_FRAME_STATE`).
  - Font, image, and emitted artifact/RGBA8 frame bytes cross strictly as validated `Uint8Array` views (`FontSet` long-lived, `ImageAssets` per-compile, `RasterSession` owned per-session returning raw RGBA8 `Uint8Array` + `lastFrameWidth()`/`lastFrameHeight()` for `renderFrame()` and `renderTransition()` with zero per-frame JSON overhead).
  - Handles (`FontSet`, `ImageAssets`, `CompiledDocument`, `RasterSession`) expose deterministic `free()` / `[Symbol.dispose]()` (`dispose()` on TS wrappers). Module probes and stateless numeric formatters: `hasBundledFonts()`, `hasPptxSupport()`, `hasRasterSupport()`, `hasSvgSupport()`, `formatNumber(value, format?)`, `formatSignedDelta(value, format?)`.
- **Root `f10-engine` package (pure ESM, zero runtime deps, `node >= 22.18.0`):**
  - `.` (conditional exports sharing `"types": "./dist/index.d.ts"`): `"node"` (`dist/node/root.js`, registers lazy `initNode` auto-init hook on first runtime call and routes no-arg `await init()` to `initNode()`), `"browser"` / `"default"` (`dist/index.js`, browser-safe core SDK with `"types": []`, zero `node:*` imports, and zero `/video/` imports). Exposes document/chart/theme DSL, `builtDocument()` (`assets?`, `fonts?: readonly FontSource[]`, `bundledLatin?: boolean`) + `assetBytes()`/`assetFile()`/`fontDir()`, `compile()`, `targets()`, PDF, PPTX, and stateless `CompiledDocument.emitPng()` / `emitFrame()` (no `RasterSession` or animation/transition types). Root `compile()` hydrates `assetBytes` in `BuiltDocument.assets`/`fonts` and rejects disk `assetFile`/`fontDir` uniformly across browser and Node (and rejects combining non-empty `BuiltDocument.fonts` or explicit `bundledLatin` with `options.fonts`). All TS builders and sub-spec normalizers strictly reject unknown own keys and malformed object/array inputs upfront (`F10Error("INVALID_VALUE")`, keeping `INVALID_BOX_STROKE` on box strokes), while `assertFiniteDocumentSpec()`, `serializeDocumentSpec()`, and `document()`'s `themes[*]` canonical passthrough preserve unknown keys for Rust Pass 1 `deny_unknown_fields`.
  - `./node` (`dist/node/index.js`): `initNode()`, sync font/image disk loaders, `assetFile`/`fontDir` `BuiltDocument` hydration (`assets`, `fonts`, `bundledLatin`), `compile()`, and `savePdf()` / `saveDebugPdf()` / `savePptx()` / `savePng()` (`ts/src/node/png.ts`, delegating directly to `compiled.emitPng()`) file writers.
  - `./video` (conditional exports, isolated from root `"."` so `"."` and `"./video"` `"browser"` stay 100% browser-safe with zero new runtime npm deps): `"browser"` (`dist/video/index.js`, **10 runtime values / 38 types**: `storyboard` [with optional `video?: VideoConfig | keyof typeof VIDEO_PRESETS` and `music?: StoryboardMusicSpec`], `scene`, `beat` [mutually exclusive `audioFile` vs `durationSec`], frozen 30-method `target` namespace with canonical sub-selectors including `span`, `tableCell`, `diagramAnchor`, `svgElement`, and pure-TS composite `sankeyPath`, 7 motion actions [`reveal` (mutually exclusive `target`/`targets[]`, optional `staggerSec` default `0`, including `sankeyPath` unit fade/translate with DAG-frontier whole-node anchor skipping), `revealRows` (`target`/`targets[]`), `revealChart` (`target`/`targets[]` with per-target preset/mark/stacked-category/whole-Sankey timing + `sankeyPath` hop cadence decoupled from `staggerSec` and DAG-frontier whole-node anchor skipping across earlier beats), `draw` (`target`/`targets[]` including SVG `node`/`svgElement` with `fillMode`/`order`), `highlight` (single/multi-target `targets[]` sub-target peer dimming including union-deduplicated `sankeyPath` spotlight pools + page-level `target.node`/`target.span`/`target.svgElement`/`rect` spotlight + fractional `at`/`untilAt` intra-beat sequencing), `emphasisBox` (ink-drawn `box`/`underline`/`wash` with tighter inline `span` defaults + fractional `at`/`untilAt`), `zoom` (canvas-aspect framing with reciprocal-zoom optical dolly interpolation, `durationSec >= 0` for pre-framed transition entry and hard cuts with immediate-release preservation, and matte-aware mid-flight viewports—settled keyframes strictly centered/in-page—over single/multi-target `targets[]` across `node`, `span`, `svgElement`, `chart` sub-targets (with `part` omitted), `sankeyPath`, `diagramAnchor`, `table*`, `listItem`, `diagramConnectorLabel`, or explicit `rect`, plus fractional `at`/`untilAt` intra-beat pans and mid-beat releases)], 4-preset `VIDEO_PRESETS` [`"1080p"`, `"vertical1080p"`, `"square1080p"`, `"portrait4x5"`], `VIDEO_AUDIT_DIAGNOSTIC_CODES` [18 codes: 12 errors + 6 warnings, with `UNREFERENCED_TARGET` opt-in via `thresholds.warnUnreferencedTargets`] / `isVideoAuditDiagnosticCode` / `formatVideoAuditText`, and `formatSrt`/`formatVtt` strictly accepting `readonly CaptionCue[]`, sidecar-only captions with zero WASM wire DTOs or `node:*`/FFmpeg imports); `"node"` / `"default"` (`dist/node/video/index.js`, **16 runtime values / 49 types**: explicitly re-exporting all 10 browser values with exact `Object.is` parity without eager WASM init + `checkVideo()` hydrating `BuiltDocument.assets`/`fonts`/`bundledLatin`, symmetrically gating `storyboard.music` readability and WYSIWYG `beat.audioFile` WAV loading after spatial/static storyboard validation FFmpeg-free, returning `captionCues`, optional `audio`, and optional `musicPath`, and resolving `storyboard.video` or page-aspect default canvas dimensions, single-pass `renderVideo()` with `BuiltDocument.fonts`/`bundledLatin` hydration [mirrored across workers via `snapshotFontSet`] and automatic `quality: "draft"` downscaling of valid `storyboard.video` or page-aspect defaults [preserving invalid `storyboard.video` for `INVALID_VIDEO_CONFIG`] [normalizing, resolving, and analyzing once via unidirectional internal passes; symmetric preflight gates before external audio I/O, IEEE float32 internal voice scratch mastering with bus-normalized `-16 LUFS` voice + ducked music and 4x-oversampled `alimiter`, worker-pool WASM rasterization, unified caller `VIDEO_ABORTED` propagation, FFmpeg BT.709 H.264/AAC CFR muxing, and atomic `.mp4`/`.srt`/`.vtt` output], `VIDEO_ERROR_CODES`, `VideoError`, `isVideoError`, and `isVideoErrorCode`, keeping `RasterSession`/`openRasterSession()`, timeline solver, intermediate Node pipeline stages, and WAV helpers internal).
  - Packaged TS agent skill: `ts/skills/f10-reporting/` (copied to `dist/skills/` on build).

### Workspace & module layout

```text
<repo>/
├── .cargo/config.toml              # Enables wasm32-unknown-unknown +simd128
├── Cargo.toml                      # Rust workspace config, strict lints & tiny-skia release opt-level = 3
├── package.json                    # Root ESM package, exports, bin (`f10`), scripts
├── scripts/build-wasm.mjs          # Builds `f10-wasm` via `wasm-pack --target web` -> `dist/wasm/`
├── crates/
│   ├── f10-core/src/
│   │   ├── lib.rs                  # Core compiler facade + domain submodules (`format`, `targets`, `raster`)
│   │   ├── geometry.rs             # Pt, Point, Size, Rect, pt formatting
│   │   ├── id.rs                   # NodeId, FontBlobId, FontFaceId
│   │   ├── error.rs                # Unified fail-fast F10Error + ErrorCode
│   │   ├── diagnostic.rs           # Unified Pass 3 Diagnostic + DiagnosticCode + Severity
│   │   ├── format.rs               # ValueFormatSpec numeric formatter
│   │   ├── fonts.rs                # Hermetic FontSet + FontBytes (static & variable fonts)
│   │   ├── images/                 # Raster/EXIF/SVG decoding, vector-only SVG validation & pre-order SVG element indexing/bounds
│   │   ├── spec/                   # Canonical DocumentSpec AST, theme, color, table, chart DTOs
│   │   ├── text/                   # Hermetic parley shaper & FontMeasurer
│   │   ├── charts/                 # Grid-decoupled tagged ChartScene engine (tag.rs, legend.rs, cartesian/, marks/, xy/, polar/, treemap/, sankey/, presets)
│   │   └── compiler/               # pub(crate) 4-pass pipeline
│   │       ├── mod.rs              # compile() orchestrator
│   │       ├── ingest/             # Pass 1 JSON ingest, validation & NodeId indexing
│   │       ├── bind/               # Pass 2 static pageRef, theme scoping, asset binding
│   │       ├── layout/             # Pass 3a BoxConstraints solver + Pass 3b `diagram.rs` connector/label layout
│   │       ├── inspect/            # `mod.rs` (PageSelector, WrapperDisplay, slack/overflow inspection) & unconditional `chart.rs` (chart text pre-shaping, target/emphasis bbox resolution)
│   │       ├── emit/               # Pass 4 `common.rs`, unconditional `frame.rs` (FrameState/TransitionSpec DTOs & lowering), `pdf/` (`krilla` + debug X-ray), `pptx/` (OOXML DAG), `raster/` (`tiny-skia` RGBA8/PNG, `svg.rs` animated SVG rasterizer, Bézier & piecewise-linear `stroke.rs` arc-length/pre-dashed reveal)
│   │       └── compiled/           # CompiledDocument facade (mod.rs, markdown.rs, targets.rs)
│   ├── f10-fonts/                  # Optional bundled default Latin fonts
│   └── f10-wasm/src/               # Thin WASM bindings (`lib.rs`, `bridge.rs`, `error.rs`)
├── ts/
│   ├── src/                        # Browser-safe SDK
│   │   ├── node/                   # Host loaders (`pdf.ts`, `pptx.ts`, `png.ts` `savePng()`)
│   │   │   ├── cli/                # Zero-dep CLI (`args.ts`, `common.ts`, `format.ts`, `index.ts`, `input.ts`, `skills.ts`, `video.ts`)
│   │   │   └── video/              # Node `"./video"` runtime (`errors.ts`, `atomic.ts`, `config.ts`, `music.ts`, `preflight.ts`, `wav.ts`, `beat-audio.ts`, `audio.ts`, `check.ts`, `worker.ts`, `pool.ts`, `mux.ts`, `render.ts`, `index.ts`)
│   │   └── video/                  # Browser-safe ES2023 `"./video"` storyboard DSL (`target` namespace, 7 actions), text utils (`text.ts`), internal `resolver/` & `timeline/` passes, sidecar `.srt`/`.vtt` formatters, temporal audit, and internal `runtime.ts` (`RasterSession`/`openRasterSession`)
│   ├── skills/f10-reporting/       # Packaged TypeScript authoring skill + references
│   └── tests/                      # Vitest suites
├── examples/
│   ├── boarding-pass/              # Bilingual EN/Arabic RTL IATA boarding passes & baggage tag
│   ├── client-onboarding-form/     # Static A4 KYC / corporate onboarding form
│   ├── meridian-grid/              # Showcase spreads (16:9 deck, 4:5 brief, Letter tearsheet, X-ray)
│   ├── meridian-grid-zh/           # Self-contained Simplified Chinese showcase with local CJK subsets
│   ├── motion-showcase/            # Silent 7-slide 16:9 motion catalog (Sankey path & chart zoom, diagrams, SVG 2x2 matrix, targets[], camera cuts)
│   ├── orbital-keynote/            # Dual-theme 16:9 kinetic keynote & full 7-action narrated video showcase
│   ├── red-header-notice-zh/       # Simplified Chinese A4 red-header official notice with vector seal
│   ├── restaurant-menus/           # Narrow tasting menu & Traditional Chinese dim sum tick sheet
│   ├── rpg-character-sheet/        # Dark-fantasy A4 character ledger with vector art & charts
│   └── year-in-charts/             # 16-page Letter landscape editorial chartbook showcasing chrome, log10, dumbbell, columns & smooth curves
└── docs/
    └── architecture.md
```

### Dependency & visibility boundaries

- **Unidirectional dependencies:** `text/` and `charts/` depend only on foundational top-level modules (`geometry`, `id`, `diagnostic`, `format`, `fonts`, and pure value enums/types in `spec`) and never import `compiler/`. Inside `compiler/`, passes consume strictly upstream outputs (`ingest` -> `bind` -> `layout` -> `inspect` -> `emit` -> `compiled`).
- **Decoupled shaping interface:** `text/` accepts borrowed shaping runs and opaque caller tags rather than `Bound*` compiler IR; `compiler/layout` adapts across the boundary.
- **Narrow crate facade:** `compiler/` and `charts/` stay `pub(crate)`; `parley`, `krilla`, `skrifa`, `tiny_skia`, `resvg`, `CompiledInner`, `ChartTag`, `ChartScene`, and `LaidOutDocument` never leak through `crates/f10-core/src/lib.rs`, which keeps only the core compiler facade at crate root (including `Chart{Target,Role,Part}`) and groups domain DTOs under `f10_core::{format, targets, raster}` (`targets`: 28 incl. `SpanTargetInfo`, `TableRowKind`, `TableCellTargetInfo`, `DiagramAnchorTargetInfo`, `TargetImageFormat`, `SvgElementKind`, `SvgElementTargetInfo`, `ImageTargets`; `raster`: 26 incl. `TableSection`, `SpotlightCutout`, `SpotlightSpec`, `EmphasisStyle`, `EmphasisFillBlend`, `WipeBounds`, `SvgDrawFillMode`, `SvgDrawOrder`, `CameraRect`, `CameraSpec`). Root `"f10-engine"` mirrors only static document/target/raster types, while `"f10-engine/video"` exposes the trimmed 10-value browser / 16-value Node storyboard, sidecar, and video-render API without leaking raw WASM wire DTOs or `RasterSession`.
- **Flat error contracts:** Keep `error.rs` and `diagnostic.rs` unified at crate root rather than per-pass enums.

---

## 6. Deferred scope & explicit non-goals

### Deferred (unblocked by architecture)

- Python SDK & PyO3 native bindings (`crates/f10-python`, `python/`).
- Automatic multi-page pagination (`FlowSection`) via additive tagged page entries.
- Read-only React / web viewer consuming `DocumentSpec` directly and reusing `f10-wasm` `ChartScene`.
- Pure-Rust SVG preview emitter and PDF/UA tagging.
- Advanced layout features: `row` wrapping, `layer` intrinsic base sizing, `grid` `auto` columns, cross-container optical alignment, baseline-grid snapping, elastic density fitting.

### Explicit non-goals (v1)

- External host document-layout/render subprocesses (Typst, LaTeX, Pandoc, Quarto, LibreOffice, Chromium/Playwright); core layout, PDF, PPTX, RGBA8/PNG rasterization, and `f10 video check` stay subprocess-free, confining user-installed `ffmpeg` strictly to Node audio mastering and MP4 muxing in `f10-engine/video`.
- Host OS / system font discovery inside `f10-core` or `f10-wasm` (including `usvg`).
- Full CSS layout semantics (floats, `flex-wrap`, CSS Grid intrinsic negotiation / spanning across `auto` rows, cyclic percentages, arbitrary z-index).
- Runtime plugin registries, dynamic loaders, lifecycle hooks, or core AST node hooks.
- Bundled opinionated document preset packages (compose document-local helpers directly on `f10-engine`).
- Heuristic visual or authoring linters in core (`CompiledDocument` diagnostics stay closed to objective layout, glyph, and chart facts).
- Automatic newspaper-style multi-column prose balancing (use explicit `grid` columns).
- Freeform/non-rectangular bespoke diagram artwork, obstacle-avoiding auto-routing, or PPTX connector glue (compose rectangular schematics via `diagram` + `box.anchor` + `edge`/`bus`; use vector SVG via `image` for arbitrary illustration).
- LaTeX math typesetting, complex magazine footnotes, or BibTeX citations.
- CMYK / spot-color prepress workflows (`sRGB` + alpha only).
- Live Excel-backed OOXML charts (`<c:chart>` + embedded `.xlsx`) or mixed page sizes inside one `.pptx` deck.
- Two-way sync from hand-edited PDFs or PPTX decks back to code.
- Built-in spreadsheet/`f8` adapter or Excel-to-slide translation.
- Built-in network TTS synthesis, vendor audio caches, or speech duration estimation (acquire and prepare per-beat `.wav` clips externally and reference via `beat.audioFile`).
