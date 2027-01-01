---
name: f10-reporting
description: >-
  Author, audit, and render fixed-page PDF, editable PPTX, PNG/RGBA8, and narrated MP4
  deliverables with the f10 TypeScript SDK and CLI. Use for f10 DocumentSpec, StoryboardSpec,
  layout, table, chart, diagram, theme, or video tasks in TS, JS, or JSON. Do not use for non-f10
  document tools or f10 Rust compiler internals.
---

# f10 Document Compiler Guide

Deterministic in-memory document compiler, WebAssembly layout engine, and TypeScript SDK (`"f10-engine"`). Compiles canonical `DocumentSpec` JSON and binary assets into PostScript-point (`1pt = 1/72in`) layouts, structured diagnostics, PDF 1.7, editable `.pptx`, RGBA8/PNG frames, and narrated `.mp4` videos with `.srt`/`.vtt` sidecars.

Inspect full TypeScript signatures in `node_modules/f10-engine/dist/*.d.ts` and CLI flags via `f10 <cmd> --help`. This skill documents compiler contracts, defaults, and failure modes that types alone do not express.

## Mental Model

- **Fixed-page spreads:** Author explicit `PageSpec` entries at full-bleed `0pt` with a top-left origin and no `margin` field. Content never auto-paginates; PDF allows mixed page sizes, while PPTX requires uniform dimensions in `72..=4032pt` (`1..=56in`).
- **Closed grammar:** Compose pages from 6 containers (`box`, `stack`, `row`, `grid`, `layer`, `diagram`) and 6 leaves (`text`, `list`, `table`, `image`, `chart`, `rule`). Any node and any inline `span` accept an optional page-unique `id`, separate from diagnostic `label` and `diagram`-local `box.anchor`.
- **Single ownership:** Put sizing, surfaces (`padding`, `fill`, `stroke`, `radius`, `clip`, `opacity`), `anchor`, and scoped `theme` on `box`. Put slot sizing and placement on parent containers; container `align`/`valign` align children inside that container, never itself inside its parent.
- **Hermetic assets:** Supply fonts and images as raw `Uint8Array` buffers or Node-hydrated file/directory paths (`FontSet`, `ImageAssets`, or `BuiltDocument`), never base64 in `DocumentSpec` JSON. WASM performs zero OS font discovery or filesystem I/O.
- **Two-stage errors:**
  - Fail-fast `F10Error` (47 `ErrorCode`s = 43 core + 4 runtime, optional 0-based `astPath`; `references/diagnostics-and-cli.md`) throws on lifecycle, builder/input validation, Pass 1–2 ingest/binding, fatal Pass 3 `INVALID_CHART`, and Pass 4 audit/emit failures. Node video operational failures throw `VideoError` (`7` codes, `references/video-and-storyboards.md`).
  - Pass 3 collects `Diagnostic` entries (8 `DiagnosticCode`s: 7 hard `error` codes plus advisory `warning` `CONNECTOR_COLLISION`, 1-based `page`; `references/diagnostics-and-cli.md`) across all pages on `CompiledDocument`. `emitPdf()`, `emitPptx()`, `emitPng()`, and `emitFrame()` reject hard errors (`EMIT_BLOCKED`) while allowing warnings; `emitDebugPdf()` always renders.

## Workflow

1. **Select the runtime entrypoint:**
   - In Node.js (`>=22.18.0`), import builders, assets, `compile()`, probes, and formatters from `"f10-engine"` (lazy WASM auto-init; root `compile()` rejects disk `assetFile`/`fontDir`).
   - Import disk loaders, file-hydrating `compile()`, `initNode()`, and `savePdf()`, `saveDebugPdf()`, `savePptx()`, and `savePng()` from `"f10-engine/node"`.
   - In browsers or non-Node runtimes, call `await init()` or `initSync(bytes)` until `isInitialized() === true` before invoking runtime APIs. For browser-safe `"f10-engine/video"`, resolve the `"browser"` export condition (`"default"` maps to the Node video bundle).
2. **Author the document:** Supply canonical `DocumentSpec` JSON directly, or optionally build a `DocumentSpec` or `builtDocument({ spec, assets?, fonts?, bundledLatin? })` with `"f10-engine"` builders for shorthand lowering and upfront `INVALID_VALUE` finiteness/key checks.
3. **Compile synchronously:** Call `compile(input, options?)` (`init()` is the only async core API); input validation and Pass 1–2 fail fast with `F10Error` until `CompiledDocument` returns.
4. **Audit before emitting:** Strict emitters (`emitPdf()`, `emitPptx()`, `emitPng()`, `emitFrame()`) gate on `errorCount === 0` (throwing `EMIT_BLOCKED` when `errorCount > 0` / `compiled.hasErrors() === true`). Optionally inspect `compiled.diagnostics()`, `compiled.summary()`, `compiled.toMarkdown("layout")`, `compiled.targets()`, or `emitDebugPdf()` as needed.
5. **Emit and dispose:** Call `emitPdf()`, `emitDebugPdf(options?)`, `emitPptx(options?)`, `emitPng(page, options?)`, `emitFrame(page, options?)`, or Node `save*()` helpers. Release `CompiledDocument`, `FontSet`, and `ImageAssets` via `using` or `.dispose()` to free Rust/WASM linear memory (`raw.free()`) deterministically instead of waiting on non-deterministic JS `FinalizationRegistry` GC (post-disposal calls throw `HANDLE_DISPOSED`).
6. **For narrated video:** Pair named pages (`PageSpec.id`, `NodeSpec.id`, `span({ id })`) with a `"f10-engine/video"` `StoryboardSpec`, optionally run an FFmpeg-free fast preflight with `checkVideo()` / `f10 video check`, and render via `renderVideo()` / `f10 video render` (which runs the same preflight gate and throws `VIDEO_RENDER_BLOCKED` on `hasErrors === true`; `references/video-and-storyboards.md`).

## CLI Quick Reference

Binary `f10` accepts `.json`, `-` (stdin JSON), or `.js`/`.mjs`/`.cjs`/`.ts`/`.mts` modules with a default spec or zero-arg factory export (`references/diagnostics-and-cli.md`):

- `f10 check <input> [-f layout|summary|json] [-p <sel>...] [--font <path>...]`
- `f10 render <input> -o <path|-> [-f pdf|pptx] [--font-map <from=to>...] [--debug [-p <sel>...]] [--font <path>...]`
- `f10 video check <slides> <storyboard> [-f text|json] [--font <path>...]`
- `f10 video render <slides> <storyboard> -o <path> [--draft] [--srt <path>] [--vtt <path>] [--font <path>...]`
- `f10 guide [--list] [topic]` (`layout`, `charts`, `themes`, `diagnostics`, `video`, `all`) and `f10 agent init [--dest <dir>] [-f|--force]`
- Exit codes: `0` clean, warning-only, `--debug`, help/version/guide/init; `1` Pass 3 or video hard errors (`EMIT_BLOCKED`, `VIDEO_RENDER_BLOCKED`); `2` fail-fast `F10Error`, operational `VideoError`, CLI, input, or I/O error.

## Core Contracts & Pitfalls

- **Bound `row` children for wrapping:** In `row`, `auto` children measure unwrapped and emit `OVERFLOW` if wider than available space. Wrap fluid or multi-line children in `flex(weight, node)`, `box({ width })`, `box({ maxWidth })`, or `box({ height, aspect })`.
- **Respect axis boundedness:** Passing an unbounded axis to size-requiring primitives (`chart`, `layer`, `rule`, `flex`, non-`start` `justify`, `fr` tracks, or doubly unbounded `image` / `aspect`-only `box`) emits `UNBOUNDED_SIZE` (`references/primitives-and-layout.md`).
- **Distinguish `stretch` from explicit sizing:** `stretch` tightens unsized axes only, whereas explicit `width`/`height` receives loose bounds and emits `OVERFLOW` if oversized (`references/primitives-and-layout.md`).
- **Treat `box.clip` as paint-time masking only:** `clip: true` masks rendering and PDF link rects without suppressing `OVERFLOW`. Only `image` `fit: "cover"` and explicit chart `yLim`/`xLim` clip without `OVERFLOW`.
- **Put `diagram` corridor gutters inside `diagram.child`:** `diagram` reserves no extra space and checks connector/label `OVERFLOW` against `child` bounds, so place gutters inside `diagram.child` rather than on an outer wrapper `box` (`references/primitives-and-layout.md`).
- **Know `diagram` vs SVG PPTX behavior:** `diagram` shapes text natively and exports editable PPTX vectors/text, whereas SVGs containing `<text>` rasterize to PNG in PPTX (`references/diagnostics-and-cli.md`).
- **Rely on WYSIWYG text and strict JSON:** Core preserves casing and non-breaking spaces verbatim, rejects unknown JSON fields (`INVALID_JSON`), and rejects control characters everywhere except `\n` in inline text runs and multi-line chart display text (`references/tables-and-charts.md`).
- **Track 1-based vs 0-based indices:** Page APIs (`Diagnostic.page`, `PageSummary.page`, `PageTargets.page`, `PageSelector`, `--page`) are 1-based. `astPath`, `nodeId`, `grid` `col`/`row`, `connectorLabel.segment`, `TABLE_FILL_CONFLICT`, and all chart/mark indices are 0-based.

## Reference Index

Load only the references needed for the current task:

- `references/primitives-and-layout.md`: Document/page shell, node/span `id`, shorthands, 6 containers (`diagram`), 4 leaves, `BoxConstraints` law, and Pass 1 bounds.
- `references/tables-and-charts.md`: `table` styling and column solver, all 18 chart presets, categorical/XY marks, `ValueFormatSpec`, and `exhibit`.
- `references/themes-assets-and-runtime.md`: `ThemeSpec` and helpers, bundled fonts, `FontSet`, `ImageAssets`, `BuiltDocument`, browser vs Node runtimes, and builder guards.
- `references/diagnostics-and-cli.md`: `CompiledDocument` API (`targets()`, `emitPng()`, `emitFrame()`), layout maps, `DiagnosticCode`/`ErrorCode` catalogs, CLI flags, and PPTX export.
- `references/video-and-storyboards.md`: `"f10-engine/video"` storyboards, canvas presets, `target` selectors, 7 motion actions, transitions (`fade`/`slide`/`morph`), local WAV audio/music mastering, `.srt`/`.vtt` sidecars, diagnostics, `VideoError`, and `f10 video` CLI.
