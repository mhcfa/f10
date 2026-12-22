---
name: f10-reporting
description: >-
  Author, compile, inspect, and render fixed-page PDF, editable PPTX, RGBA8/PNG, and narrated MP4
  video deliverables with the f10 TypeScript SDK and Node CLI. Use when building, auditing,
  debugging, or exporting f10 DocumentSpec specs, layouts, tables, charts, diagrams, themes, or
  StoryboardSpec videos in TypeScript, JavaScript, or JSON. Do not use for non-f10 document
  generators or modifying f10 Rust compiler internals.
---

# f10 Document Compiler Guide

Deterministic in-memory document compiler, WebAssembly layout engine, and TypeScript SDK. Compiles fixed-page canonical `DocumentSpec` JSON and binary font/image assets into exact PostScript-point (`1pt = 1/72in`) layouts, structured diagnostics, PDF 1.7 bytes, editable OOXML `.pptx` decks, deterministic RGBA8/PNG frames, and audio-driven narrated `.mp4` videos with `.srt`/`.vtt` sidecars.

## Mental Model

- Fixed-page spreads: Author explicit, spatially isolated `PageSpec` entries at full-bleed `0pt` with a top-left origin and no `margin` field. Content never auto-paginates; PDF allows mixed page sizes, while PPTX requires uniform dimensions in `72..=4032pt` (`1..=56in`).
- Closed grammar: Compose documents from the document/page shell, 6 containers (`box`, `stack`, `row`, `grid`, `layer`, `diagram`), and 6 leaves (`text`, `list`, `table`, `image`, `chart`, `rule`). Any node accepts an optional page-unique `id` (and inline `span` accepts its own page-unique `id`), distinct from diagnostic `label` and `diagram`-local `box.anchor`.
- Single ownership: Put dimensions, surfaces (`padding`, `fill`, `stroke`, `radius`, `clip`, `opacity`), diagram `anchor` IDs, and scoped `theme` on `box`. Put slot sizing and placement on parent containers; container `align`/`valign` align children inside that container, never the container inside its parent.
- Hermetic assets: Pass binary fonts (`FontSet`) and images (`ImageAssets` or `BuiltDocument.assets`) as `Uint8Array` buffers or Node-hydrated `assetFile` paths, never base64 inside `DocumentSpec` JSON. WASM performs zero OS font discovery or filesystem I/O.
- Two-stage error lifecycle:
  - Fail-fast `F10Error` (47 `ErrorCode`s = 43 core + 4 runtime, optional 0-based `astPath`) throws on runtime lifecycle guards, upfront TS/Node input validation, Pass 1–2 ingest/binding, fatal Pass 3 `INVALID_CHART`, and Pass 4 audit/emit failures. Node video audio, TTS, cache, FFmpeg, worker, and blocked-render failures throw `VideoError` (`12` `VIDEO_ERROR_CODES`, `references/video-and-storyboards.md`).
  - Pass 3 (layout, glyphs, charts, diagrams) collects `Diagnostic` entries (8 `DiagnosticCode`s: 7 hard `error` codes plus advisory `warning` `CONNECTOR_COLLISION`, 1-based `page`) across all pages on `CompiledDocument`. `emitPdf()`, `emitPptx()`, `emitPng()`, and `emitFrame()` reject hard errors (`EMIT_BLOCKED`) while allowing warnings; `emitDebugPdf()` always renders an X-ray PDF.

## Workflow

1. Select runtime entrypoint:
   - In Node.js (`>=22.18.0`), import builders, helpers, `FontSet`, `ImageAssets`, probes, formatters, `compile`, and `F10Error` from `"f10-engine"` (lazy WASM auto-init on first runtime call; root `compile()` rejects `assetFile`). Import disk loaders, `assetFile`-hydrating `compile()`, `initNode()`, and `savePdf()`/`saveDebugPdf()`/`savePptx()`/`savePng()` from `"f10-engine/node"`. For narrated video, import `storyboard()`, `scene()`, `beat()`, `target`, `VIDEO_PRESETS`, `formatVideoAuditText()`, `formatSrt()`, `formatVtt()`, `checkVideo()`, `renderVideo()`, and `VideoError` from `"f10-engine/video"` (`references/video-and-storyboards.md`).
   - In browsers or non-Node runtimes, import from `"f10-engine"` (and browser-safe storyboard, audit, and sidecar helpers from `"f10-engine/video"`) and call `await init()` or `initSync(wasmBytes)` until `isInitialized() === true` before invoking any runtime class, probe, formatter, or `compile()`.
2. Author the document: Build a `DocumentSpec` (or `builtDocument({ spec, assets })` when bundling images) with `"f10-engine"` builders so shorthands lower cleanly and upfront finiteness checks pass.
3. Compile synchronously: Call `compile(input, options?)` (`init()` is the only async runtime API) and resolve any Pass 1–2 or input `F10Error` until a `CompiledDocument` handle returns.
4. Audit before emitting: Inspect `compiled.diagnostics()`, `compiled.summary()`, and `compiled.toMarkdown("layout")` until `compiled.hasErrors() === false` and layout slack, clipping, and wrapping match intent. Call `compiled.targets()` to inspect named-node inventories or `emitDebugPdf()` when debugging geometry.
5. Emit and dispose: Call `emitPdf()`, `emitDebugPdf(options?)`, `emitPptx(options?)`, stateless `emitPng(page, options?)` / `emitFrame(page, options?)`, or Node `savePdf()`/`saveDebugPdf()`/`savePptx()`/`savePng()` (creating parent directories only after emission succeeds). Release WASM memory on `CompiledDocument`, `FontSet`, and `ImageAssets` via `using` or `.dispose()`.
6. When authoring narrated video: Animate a single-source document directly with `zoom`, page-level `highlight` spotlighting, and inline `span({ id })` prose emphasis, or author dedicated video-first slides sharing data and themes. Pair named pages (`PageSpec.id` + `NodeSpec.id` / `span({ id })`) with a `"f10-engine/video"` `StoryboardSpec`, audit offline or with TTS via `checkVideo()` / `f10 video check` until `hasErrors === false`, and render `.mp4` + `.srt`/`.vtt` via `renderVideo()` / `f10 video render` (`references/video-and-storyboards.md`).

## CLI Quick Reference

Binary `f10` accepts `.json`, `-` (stdin JSON), or `.js`/`.mjs`/`.cjs`/`.ts`/`.mts` default exports or zero-arg factories (`references/diagnostics-and-cli.md`):

- `f10 check <input> [-f layout|summary|json] [-p <sel>...] [--wrappers collapsed|expanded] [--font <path>...] [--font-dir <dir>...] [--no-bundled-fonts] [--base-dir <dir>]`
- `f10 render <input> -o <path|-> [-f pdf|pptx] [--font-map <from=to>...] [--debug [-p <sel>...] [--wrappers collapsed|expanded]] [--font <path>...] [--font-dir <dir>...] [--no-bundled-fonts] [--base-dir <dir>]`
- `f10 video check <slides> <storyboard> [-f text|json] [--preset <name>] [--width <px>] [--height <px>] [--fps <n>] [--cache-dir <dir>] [--offline | --estimate] [--concurrency <n>] [--warn-unreferenced-targets] [--music <path> | --no-music] [--music-volume <db>] [--music-duck <db>] [--music-fade-in <sec>] [--music-fade-out <sec>] [--music-offset <sec>] [--no-music-loop]` (FFmpeg-free; plus shared `--font`/`--font-dir`/`--no-bundled-fonts`/`--base-dir` flags)
- `f10 video render <slides> <storyboard> -o <path> [--draft] [--workers <n>] [--max-in-flight <n>] [--srt <path>] [--vtt <path>] [--ffmpeg <path>] [-q] [-f text|json]` (plus shared `video check` and font/base-dir flags)
- `f10 guide [--list] [--all] [topic]` (`layout`, `charts`, `themes`, `diagnostics`, `video`, `all`)
- `f10 agent init [--dest <dir>] [-f|--force]` (scaffolds `.agents/skills/f10-reporting`)
- Exit codes: `0` clean or warning-only check/render/video, help, guide, init, or `--debug` PDF; `1` Pass 3 hard error diagnostics (`check`, `EMIT_BLOCKED`), or spatial/temporal hard errors (`video check`, `VIDEO_RENDER_BLOCKED`); `2` fail-fast `F10Error`, operational `VideoError`, usage, input, skill, or I/O error.

## Core Contracts & Pitfalls

- Bound `row` children when wrapping is needed: In `row`, `auto` children measure unwrapped and emit `OVERFLOW` if too wide. Wrap fluid or multi-line slots in `flex(weight, node)`, `box({ width })`, `box({ maxWidth })`, or `box({ height, aspect })` (`table` `auto` columns do negotiate wrapping).
- Respect the boundedness law: Layout axes are `Tight`, `Loose`, or `Unbounded`. Unbounded axes emit `UNBOUNDED_SIZE` on size-requiring primitives (`chart`, `layer`, `rule`, `flex`, non-`start` `justify`, `fr` tracks, or doubly unbounded `image` / `aspect`-only `box`; see `references/primitives-and-layout.md`).
- Distinguish `stretch` from explicit `box` sizing: `stretch` tightens unsized axes only. Explicit `width`/`height` receives loose bounds and emits `OVERFLOW` if oversized; `aspect`-only `box` fits inside bounds without `OVERFLOW`; `maxWidth` caps `Tight` bounds while keeping them `Tight`.
- Treat `box.clip` as visual masking only: `clip: true` masks paint and PDF link hit rects, never suppressing `OVERFLOW`. Media cropping (`image` `fit: "cover"`) and chart clipping under explicit `yLim`/`xLim` do not emit `OVERFLOW`.
- Reserve gutters inside `diagram.child`: `diagram` passes layout through without adding corridor space and checks connector/label `OVERFLOW` against its own bounds, so put corridor `padding`, `gap`, `colGap`, or `vSpacer` inside `diagram.child` rather than on an outer wrapper `box`.
- Prefer `diagram` over text-bearing SVG schematics: Use `diagram` for rectangular flowcharts and architecture maps so text shapes natively and exports editably to PPTX; reserve SVG `image` for freeform vector artwork.
- Rely on WYSIWYG Unicode and strict JSON: Core preserves casing and non-breaking spaces (`\u00A0`, `\u2060`) verbatim, enforces `deny_unknown_fields`, and rejects control characters everywhere except `\n` inside inline text runs.
- Track 1-based vs 0-based indices: Page APIs (`Diagnostic.page`, `PageSummary.page`, `PageTargets.page`, `PageSelector`, `--page`) are 1-based. `astPath`, `Diagnostic.nodeId`, `grid` `col`/`row`, `connectorLabel.segment`, `TABLE_FILL_CONFLICT` coordinates, and all chart indices (`forecastStart`, `highlightIndex`, mark category/series indices) are 0-based.

## Reference Index

Load only the references needed for the current task:

- `references/primitives-and-layout.md`: Document/page shell, node `id`, shorthands, 6 containers (`diagram` and connectors), `text`/`list`/`image`/`rule` leaves, `BoxConstraints` boundedness law, and Pass 1 numeric/string rules.
- `references/tables-and-charts.md`: `table` styling and column solver, all 17 chart presets, categorical and XY overlay marks, `ValueFormatSpec`, and `exhibit`.
- `references/themes-assets-and-runtime.md`: `ThemeSpec` and helpers, bundled font coverage, `FontSet`, `ImageAssets`, `BuiltDocument`, browser vs Node runtimes, and builder/serialization guards.
- `references/diagnostics-and-cli.md`: `CompiledDocument` inspection (`targets()`, static `emitPng()`/`emitFrame()`), Markdown layout cues, `DiagnosticCode` and `ErrorCode` catalogs, CLI flags, and editable PPTX authoring.
- `references/video-and-storyboards.md`: `"f10-engine/video"` single-source & video-first authoring, storyboards, page-aspect default dimensions, frozen 30-method `target` namespace (`span`, `tableCell`, `diagramAnchor`, `svgElement`, `sankeyPath`), 7 motion actions (multi-target `targets[]` across all 4 entrances, Sankey path choreography with DAG-frontier anchor skipping, SVG `draw` with `fillMode`/`order`, intra-beat `at`/`untilAt` handoffs, multi-target `highlight`/`zoom`, ink-drawn `emphasisBox` with inline prose spans, and pre-framed `durationSec: 0` vector camera `zoom`), TTS providers and caching, background music beds with automatic speech ducking, `.srt`/`.vtt` sidecar captions (`formatSrt()`/`formatVtt()`), `checkVideo()`/`renderVideo()`, `VIDEO_AUDIT_DIAGNOSTIC_CODES`, `VideoError`, and `f10 video` CLI.
