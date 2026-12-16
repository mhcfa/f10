---
name: f10-reporting
description: >-
  Author, compile, inspect, and render fixed-page PDF and editable PPTX documents with the f10
  TypeScript SDK and Node CLI. Use when building, auditing, debugging, or exporting f10
  DocumentSpec specs, layouts, tables, charts, or themes in TypeScript, JavaScript, or JSON. Do not
  use for non-f10 document generators or modifying f10 Rust compiler internals.
---

# f10 Document Compiler Guide

Deterministic in-memory document compiler, WebAssembly layout engine, and TypeScript SDK. Compiles fixed-page canonical `DocumentSpec` JSON plus hermetic binary font and image assets into exact PostScript-point (`1pt = 1/72in`) layouts, structured diagnostics, PDF 1.7 bytes, and editable OOXML `.pptx` decks.

## Mental Model

- Fixed-page spreads: A `DocumentSpec` holds explicit, spatially isolated `PageSpec` entries (no `margin` field; always full-bleed `0pt`, top-left origin, optional mixed orientations/sizes for PDF). Content never auto-paginates across pages. PPTX emission requires uniform page sizes within OOXML's `72..=4032pt` (`1..=56in`) range.
- Closed grammar: 1 document/page shell, 5 containers (`box`, `stack`, `row`, `grid`, `layer`), and 6 leaves (`text`, `list`, `table`, `image`, `chart`, `rule`).
- Single ownership: `box` owns node dimensions (`width`/`height`/`maxWidth`/`aspect`), surfaces (`padding`/`fill`/`stroke`/`radius`/`clip`/`opacity`), and scoped `theme`. Parent slots own placement (`stack`/`row`: `auto | flex(weight)`; `grid`: 0-based `col`/`row`/`colSpan`/`rowSpan`; `layer`: per-item `align`/`valign`/`inset`). Container `align`/`valign` align children inside that container (for `layer`, each item aligns inside its own `inset` slot), never the container inside its parent.
- Hermetic assets: Zero OS font discovery or filesystem reads inside WASM. Binary fonts (`FontSet`) and images (`ImageAssets`) cross the WASM boundary as raw `Uint8Array` buffers, never base64 inside `DocumentSpec` JSON (`BuiltDocument.assets` accepts `assetBytes` or Node-hydrated `assetFile`).
- Two-stage error lifecycle:
  - Fail-fast `F10Error` (`code` across 39 `ErrorCode`s = 35 `CORE_ERROR_CODES` + 4 `RUNTIME_ERROR_CODES`, optional 0-based `astPath`): thrown by runtime lifecycle/disposal guards (`NOT_INITIALIZED`, `INIT_IN_PROGRESS`, `INIT_FAILED`, `HANDLE_DISPOSED`), `formatNumber()` / `formatSignedDelta()`, `FontSet.register()` / `FontSet.withBundledLatin()`, `ImageAssets.insert()`, TS/Node helpers, Pass 1–2 ingest/binding, Pass 3 fatal `INVALID_CHART`, and Pass 4 audit/emit (`INVALID_VALUE`, `INVALID_JSON`, `INVALID_PAGE_SELECTOR`, `INVALID_PPTX_OPTIONS`, `EMIT_BLOCKED`, `PDF_EMIT_FAILED`, `PPTX_EMIT_FAILED`).
  - Pass 3 (layout, glyphs, charts) collects `Diagnostic` entries (7 `DiagnosticCode`s, 1-based `page`) across all pages inside `CompiledDocument`. `emitPdf()` and `emitPptx()` reject hard errors (`EMIT_BLOCKED`); `emitDebugPdf()` emits a pasteboard X-ray PDF even when errors exist.

## Workflow & CLI

1. Choose entrypoint:
   - Node.js (`>=22.18.0`): Import builders, theme/asset helpers, `formatNumber`/`formatSignedDelta`, `FontSet`, `ImageAssets`, probes, `compile`, and `F10Error` from `"f10-engine"` — the `"node"` export condition lazily auto-initializes WASM on the first runtime call (including no-arg `await init()`, while `isInitialized()` stays `false` until then). Root `"f10-engine"` `compile()` rejects `assetFile` uniformly across browser and Node; use `"f10-engine/node"` for disk font/image loaders, `compile()` with `assetFile` hydration, explicit `initNode()`, and `savePdf()` / `saveDebugPdf()` / `savePptx()`.
   - Browser / non-Node: Import from `"f10-engine"` and call `await init()` (or `initSync(wasmBytes)`) once before constructing `FontSet` (including `FontSet.withBundledLatin()`) / `ImageAssets`, calling `hasBundledFonts()` / `hasPptxSupport()` / `hasSvgSupport()` / `formatNumber()` / `formatSignedDelta()`, or calling `compile()`.
2. Author: Build a `DocumentSpec` (or `builtDocument({ spec, assets })` when bundling images).
3. Compile: Call `compile(input, options?)` (synchronous; `init()` is the only async runtime API) to get a `CompiledDocument`.
4. Inspect: Check `compiled.hasErrors()`, `compiled.diagnostics()`, `compiled.summary()`, and `compiled.toMarkdown("layout", { pages, wrappers })`.
5. Emit & dispose: Emit `compiled.emitPdf()` (strict PDF), `compiled.emitDebugPdf(options)` (permissive X-ray PDF), or `compiled.emitPptx(options?)` (strict editable PPTX with optional `fontMap`) — or `savePdf()` / `saveDebugPdf()` / `savePptx()` from `"f10-engine/node"` (creates missing parent dirs only after emission succeeds) — and release WASM memory on `CompiledDocument` (and any caller-created `FontSet` / `ImageAssets`) via `.dispose()` or `using`.

CLI (`f10`, provided by `f10-engine`; accepts `.json`, `-` stdin JSON, or `.js`/`.mjs`/`.cjs`/`.ts`/`.mts` default export / zero-arg factory):

- `f10 check <input> [-f layout|summary|json] [-p <sel>...] [--wrappers collapsed|expanded] [--font <path>...] [--font-dir <dir>...] [--no-bundled-fonts] [--base-dir <dir>]` (`-p`/`--wrappers` require `-f layout`)
- `f10 render <input> -o <path|-> [-f pdf|pptx] [--font-map <from=to>...] [--debug [-p <sel>...] [--wrappers collapsed|expanded]] [--font <path>...] [--font-dir <dir>...] [--no-bundled-fonts] [--base-dir <dir>]` (format defaults to `pptx` when `-o` ends with `.pptx` case-insensitively, else `pdf`; `--font-map` is PPTX-only; `--debug`/`-p`/`--wrappers` are PDF-only; creates missing parent directories after emission succeeds)
- `f10 guide [--list] [--all] [topic]` (`layout`, `charts`, `themes`, `diagnostics`, `all`)
- `f10 agent init [--dest <dir>] [-f|--force]` (scaffolds `.agents/skills/f10-reporting`)
- Exit codes: `0` help/version, `guide`, `agent init`, clean `check`, or `render` written (PDF, `--debug` PDF, or PPTX), `1` Pass 3 hard diagnostics (`check` even with `-p`, or strict PDF/PPTX `render` `EMIT_BLOCKED`), `2` fail-fast / lifecycle / selector / PPTX option or mixed-size / usage / input / skill / I/O error.

## Core Contracts & Divergences

- `row` `auto` sizing (no shrink/wrap negotiation): In `row`, `auto` children measure at unwrapped intrinsic `max_w`; the parent `row` emits `OVERFLOW` if wider than available space. Fluid or multi-line slots bound width via `flex(weight, node)`, `box({ width })`, `box({ maxWidth })`, or `box({ height, aspect })` (by contrast, `table` `auto` columns negotiate between `col_min` and `col_max`).
- Boundedness law: Every axis is `Tight(pt)`, `Loose(pt)`, or `Unbounded`. `UNBOUNDED_SIZE` emits when `chart` or `layer` has either axis unbounded, `rule`/`flex`/non-`start` `justify` has an unbounded main axis (except direct cross-axis `rule`s under `AutoCrossStretch`), `grid`/`table` has `fr` tracks on an unbounded track axis, or `image` / `box({ aspect })` (with `width`, `height`, and `maxWidth` all omitted) has **both** axes unbounded (`references/primitives-and-layout.md`).
- `stretch` vs explicit `box`: `stretch` sends tight constraints only to unsized axes. Explicit `width`/`height` receives loose slot bounds and emits `OVERFLOW` if larger; `box({ aspect })` (without `width`/`height`) receives loose bounds and fits inside without `OVERFLOW`; `box({ maxWidth })` caps `Tight` bounds while keeping them `Tight` (no `OVERFLOW`).
- `box.clip` is non-layout: It masks painted visuals (for example rounded corners) and clips PDF link annotation hit rects, and never suppresses `OVERFLOW`. Media cropping via `image` `fit: "cover"` and `chart` primitive clipping under explicit `yLim` / `xLim` do not emit `OVERFLOW`.
- WYSIWYG Unicode & JSON strictness: Core applies no automatic uppercasing or non-breaking spaces (honors `\u00A0` / `\u2060` verbatim). `DocumentSpec` enforces `deny_unknown_fields`, rejects control characters (`\n` allowed strictly in inline `{ type: "text", text }` runs, never in `label` fields or chart strings), uses unsigned integers for `u16` font weights and `u32` indices/counts, requires finite `f64` for chart data/limits/mark values, and requires finite `f32` for other numbers.
- Indexing: User-facing page APIs (`Diagnostic.page`, `PageSummary.page`, `PageSelector` numbers, `--page`) are 1-based physical indices; `astPath` (`pages[0]`), `Diagnostic.nodeId`, `grid` `col`/`row`, `table` `TABLE_FILL_CONFLICT` `row`/`col`, `chart` `forecastStart`, `highlightIndex`, `categoryLine.categoryIndex`, `band.span.startIndex`, `band.span.endIndex`, `pointMarker.categoryIndex`, `growthArrow.startIndex`, `growthArrow.endIndex`, `growthArrow.startSeriesIndex`, `growthArrow.endSeriesIndex`, and `callout.categoryIndex` are 0-based.

## Reference Index

Read on demand — load only the files needed for the current task:

- `references/primitives-and-layout.md`: `Document`/`Page` shell, shorthands, 5 containers, `text`/`list`/`image`/`rule`, 9 inline runs, `BoxConstraints` boundedness table, and Pass 1 rules.
- `references/tables-and-charts.md`: `table` lattices, border collapse, column solver, `timelineBars`, `stackedTimelineBars`, `groupedBars`, `varianceBridge` (`bridgeTotal`/`bridgeDelta`), `multiScenarioLines`, `horizontalBars`, `groupedHorizontalBars`, `stackedHorizontalBars`, `footballField` (`footballFieldRange`), `scatter` (`scatterSeries`), `bubble` (`bubbleSeries`), polar `pie` & `donut` (`pieSlice`, `PieLegendLoc`, `SliceLabelMode`, `SliceLabelPlacement`, `innerRadiusRatio`, `centerValue`/`centerLabel`), inside-segment `segmentLabels` (`"none" | "fit"`), orientation-aware `referenceLine`/`categoryLine`/`band` (`valueBand`/`categoryBand`)/`pointMarker`/`growthArrow`/`callout` marks, vertical-only `lineOverlay` (primary & secondary right Y-axis), dual-numeric XY marks (`xReferenceLine`/`yReferenceLine`/`xBand`/`yBand`/`xyPointMarker`/`xyCallout`), mark legend placement, `ValueFormatSpec`, `formatNumber`/`formatSignedDelta`, and `exhibit`.
- `references/themes-assets-and-runtime.md`: `ThemeSpec`, `theme`/`extendTheme`/`appendFallbackFonts`, bundled fonts, `FontSet`, `ImageAssets`, `BuiltDocument`/`AssetSource`, image formats, browser vs Node runtime (lazy `"f10-engine"` auto-init, `hasPptxSupport`, `savePdf`/`saveDebugPdf`/`savePptx`), WASM disposal, and numeric/serialization guards.
- `references/diagnostics-and-cli.md`: `CompiledDocument` API (`toMarkdown`, `emitPdf`, `emitDebugPdf`, `emitPptx`), 7 `DiagnosticCode`s, 39 `ErrorCode`s (35 core + 4 runtime), `F10Error`, CLI (`check`, `render` PDF/PPTX, `guide`, `agent init`), and editable PPTX authoring, `fontMap`, and PowerPoint fidelity guidance.
