---
name: f10-reporting
description: >-
  Author, audit, and render fixed-page PDF, editable PPTX, PNG/RGBA8, and narrated MP4
  deliverables with the f10 TypeScript SDK and CLI. Use for f10 DocumentSpec, StoryboardSpec,
  layout, table, chart, diagram, theme, or video tasks in TS, JS, or JSON. Do not use for non-f10
  document tools or f10 Rust compiler internals.
---

# f10 Document Compiler Guide

Deterministic in-memory document compiler, WebAssembly layout engine, and TypeScript SDK (`"f10-engine"`). Compiles canonical `DocumentSpec` JSON and binary assets into PostScript-point (`1pt = 1/72in`) layouts, structured diagnostics, PDF 1.7, editable `.pptx`, RGBA8/PNG frames, and narrated `.mp4` videos with `.srt` and `.vtt` sidecars.

Inspect full TypeScript signatures in `node_modules/f10-engine/dist/*.d.ts` and CLI flags via `f10 <cmd> --help`.

## Mental Model

- Fixed-page spreads: Author explicit `PageSpec` entries at full-bleed `0pt` with a top-left origin and no `margin` field; content never auto-paginates.
- Page size limits: PDF allows mixed page sizes, whereas PPTX requires uniform dimensions in `72..=4032pt` (`1..=56in`).
- Closed grammar: Compose pages from 6 containers (`box`, `stack`, `row`, `grid`, `layer`, `diagram`) and 6 leaves: `text`, `list`, `table`, `image`, `chart`, and `rule`.
- Node identity: Attach optional page-unique `id` to any node or inline `span`, separate from diagnostic `label` and `diagram`-local `box.anchor`.
- Single ownership: Put sizing, surfaces (`padding`, `fill`, `stroke`, `radius`, `clip`, `opacity`), `anchor`, and scoped `theme` on `box`.
- Container placement: Put slot sizing and placement on parent containers; container `align` and `valign` align children inside that container, never itself.
- Hermetic assets: Supply fonts and images as raw `Uint8Array` buffers or Node-hydrated paths (`FontSet`, `ImageAssets`, or `BuiltDocument`), never base64 in JSON; WASM performs zero OS font discovery or disk I/O.
- Fail-fast errors: `F10Error` (47 `ErrorCode`s = 43 core + 4 runtime, optional 0-based `astPath`) throws on lifecycle, validation, Pass 1–2 ingest or binding, fatal Pass 3 `INVALID_CHART`, and Pass 4 failures; see `references/diagnostics-and-cli.md`.
- Video operational errors: Node video I/O, FFmpeg, worker, abort, and blocked-render failures throw `VideoError` (7 codes; `references/video-audio-and-cli.md`).
- Pass 3 diagnostics: Layout collects 8 `DiagnosticCode`s across all pages with 1-based `page` (7 hard `error` codes plus advisory `warning` `CONNECTOR_COLLISION`; `references/diagnostics-and-cli.md`).
- Emit gating: Strict emitters (`emitPdf()`, `emitPptx()`, `emitPng()`, `emitFrame()`) throw `EMIT_BLOCKED` on hard errors while allowing warnings; `emitDebugPdf()` always renders.

## Workflow

1. Select the `"f10-engine"` entrypoint matching your host runtime:
   - On Node.js `>=22.18.0`, import builders, assets, `compile()`, probes, and formatters from `"f10-engine"` (lazy WASM init; root `compile()` rejects disk `assetFile` and `fontDir`).
   - On Node.js disk workflows, import `initNode()`, file-hydrating `compile()`, disk loaders, and `savePdf()`, `saveDebugPdf()`, `savePptx()`, and `savePng()` from `"f10-engine/node"`.
   - In browsers or non-Node runtimes, call `await init()` or `initSync(bytes)` until `isInitialized() === true` before invoking runtime APIs.
   - For browser-safe `"f10-engine/video"`, resolve the `"browser"` export condition (`"default"` maps to the Node video bundle).
2. Supply canonical `DocumentSpec` JSON directly, or optionally build a `DocumentSpec` or `builtDocument()` with `"f10-engine"` builders for shorthand lowering and upfront `INVALID_VALUE` checks.
3. Call synchronous `compile()` (`init()` is the only async core API); input checks and Pass 1–2 fail fast with `F10Error` before returning `CompiledDocument`.
4. Resolve hard Pass 3 errors before strict emission, because `emitPdf()`, `emitPptx()`, `emitPng()`, and `emitFrame()` gate on `errorCount === 0` and throw `EMIT_BLOCKED` when `compiled.hasErrors() === true`.
   - Optionally inspect `compiled.diagnostics()`, `compiled.summary()`, `compiled.toMarkdown("layout")`, `compiled.targets()`, or `emitDebugPdf()` as needed.
5. Emit artifacts with `CompiledDocument` methods or Node `save*()` helpers, then release `CompiledDocument`, `FontSet`, and `ImageAssets` via `using` or `.dispose()`.
   - Explicit disposal calls `raw.free()` on Rust/WASM linear memory deterministically instead of waiting on `FinalizationRegistry` GC; post-disposal calls throw `HANDLE_DISPOSED`.
6. When authoring narrated video: pair named pages (`PageSpec.id`, `NodeSpec.id`, `span({ id })`) with a `"f10-engine/video"` `StoryboardSpec`, then render via `renderVideo()` or `f10 video render`.
   - `renderVideo()` runs preflight automatically and throws `VIDEO_RENDER_BLOCKED` when `hasErrors === true`; run `checkVideo()` or `f10 video check` as an optional FFmpeg-free fast preflight (`references/video-storyboards.md`, `references/video-motion.md`, `references/video-audio-and-cli.md`).

## CLI Quick Reference

Binary `f10` accepts `.json`, `-` (stdin JSON), or `.js`, `.mjs`, `.cjs`, `.ts`, and `.mts` modules exporting a default spec or zero-arg factory (`references/diagnostics-and-cli.md`):

- Document commands: `f10 check <input>` and `f10 render <input>` (inspect flags via `f10 <cmd> --help`).
- Video commands: `f10 video check <slides> <storyboard>` and `f10 video render <slides> <storyboard>`.
- Skill commands: `f10 guide [--list] [topic]` (`layout`, `tables`, `charts`, `themes`, `diagnostics`, `video`, `video-motion`, `video-audio`, `all`) and `f10 agent init`.
- Exit codes: `0` for clean, warning-only, `--debug`, help, version, `guide`, or `init`; `1` for Pass 3 or video hard errors (`EMIT_BLOCKED`, `VIDEO_RENDER_BLOCKED`); `2` for fail-fast `F10Error`, operational `VideoError`, CLI, input, or I/O errors.

## Core Contracts & Pitfalls

- Wrap fluid or multi-line `row` children in `flex()`, `box({ width })`, `box({ maxWidth })`, or `box({ height, aspect })`, because `auto` children measure unwrapped and emit `OVERFLOW` if oversized.
- Bound the required axes of size-requiring primitives (`chart`, `layer`, `rule`, `flex`, non-`start` `justify`, `fr` tracks, or doubly unbounded `image` and `aspect`-only `box`) to avoid `UNBOUNDED_SIZE`; see `references/primitives-and-layout.md`.
- Leave axes unsized when relying on `stretch`, because `stretch` tightens unsized axes only while explicit `width` or `height` receives loose bounds and emits `OVERFLOW` if oversized.
- Treat `box.clip` as paint-time masking only: `clip: true` masks rendering and PDF link rects without suppressing `OVERFLOW`, whereas only `image` `fit: "cover"` and explicit chart `yLim` or `xLim` clip cleanly.
- Place `diagram` corridor gutters inside `diagram.child`, because `diagram` reserves no outer corridor margin (`references/primitives-and-layout.md` Section 4).
- Prefer `diagram` over text-bearing SVGs for editable PPTX output, because `diagram` exports native vectors and text while SVGs with `<text>` rasterize to PNG (`references/diagnostics-and-cli.md` Section 5).
- Supply exact canonical JSON fields and valid text: core preserves casing and non-breaking spaces verbatim and rejects unknown fields (`INVALID_JSON`).
- Restrict `\n` to inline text runs (see `references/primitives-and-layout.md` Section 6) and multi-line chart display text per `references/charts.md` Section 1; other control characters throw `CONTROL_CHARACTER`.
- Use 1-based indices for page APIs (`Diagnostic.page`, `PageSummary.page`, `PageTargets.page`, `PageSelector`, `--page`).
- Use 0-based indices for `astPath`, `nodeId`, `grid` `col` and `row`, `connectorLabel.segment`, `TABLE_FILL_CONFLICT`, and all chart and mark indices.

## Recommended Conventions

Optional authoring defaults (not compiler-enforced contracts):

- When authoring documents: Prefer `"f10-engine"` TypeScript builders, and inspect `toMarkdown("layout")` or `emitDebugPdf()` on dense pages even when `errorCount === 0` to verify slack and wrapping.
- When pairing mixed-size text in `row`: Place kickers above the `row` and use `valign: "center"` rather than `"end"`, because `row` aligns line-box bottoms rather than baselines.
- When using `Newsreader` below `12pt`: Prefer `weight` or `strongWeight` `600` over `700`, because auto-bound `opsz` thickens hairlines at small sizes.
- When defining `ThemeSpec.chart`: Start near `compactThresholds: { narrowWidth: 260, shortHeight: 165 }`, `minPlotSize: { width: 80, height: 50 }`, `regular` sizes `7.5–8.5pt`, and `compact` sizes `6.5–7.5pt`.
- When targeting Office PPTX via `fontMap`: Map `Instrument Sans` to `Calibri` (or `Aptos`), `Newsreader` to `Times New Roman`, `JetBrains Mono` to `Cascadia Mono` or `Consolas`, and `Noto Sans CJK SC` to `Microsoft YaHei`; avoid `SimSun` for CJK serif because faux bold widens lines.
- When preventing PPTX host metric drift: Leave `5–10%` horizontal slack on tight labels across non-metric-matched fonts, pad tight `table` `auto` columns, and prefer static `.ttf` or Office fonts for macOS PowerPoint.
- When authoring video: Animate an existing print spread directly with `zoom`, spotlights, and `span({ id })`, or build a dedicated `16:9` deck sharing data and themes; iterate with `f10 video check` and `--draft` before final renders.
- When external TTS pads silence: Optionally trim leading and trailing dead air with `ffmpeg` `silenceremove` before passing `.wav` clips to `beat.audioFile`.

## Reference Index

- When authoring document or page shells, node or span `id`s, shorthands, the 6 containers (`box`, `stack`, `row`, `grid`, `layer`, `diagram`), leaves `text`, `list`, `image`, and `rule`, `BoxConstraints`, or Pass 1 bounds: `references/primitives-and-layout.md` via `f10 guide layout`.
- When authoring `table` styling and column layouts, `ValueFormatSpec`, standalone formatters, or `exhibit` frames: `references/tables-and-formatting.md` via `f10 guide tables`.
- When authoring any of the 18 chart presets, frame chrome, categorical or XY overlay marks, or chart clipping: `references/charts.md` via `f10 guide charts`.
- When configuring `ThemeSpec` helpers, bundled fonts, `FontSet`, SVG or raster image decoding rules, `ImageAssets`, `BuiltDocument`, browser vs Node runtimes, or upfront TS boundary guards: `references/themes-assets-and-runtime.md` via `f10 guide themes`.
- When calling `CompiledDocument` audit or emit APIs (`targets()`, `emitPng()`, `emitFrame()`), reading Markdown layout maps, troubleshooting `DiagnosticCode` or `ErrorCode` catalogs, checking unwritten CLI semantics, or exporting PPTX: `references/diagnostics-and-cli.md` via `f10 guide diagnostics`.
- When setting up `"f10-engine/video"` entrypoints, slide-to-storyboard joins, storyboard DSL defaults, canvas presets, or the 30 `target.*` selectors: `references/video-storyboards.md` via `f10 guide video`.
- When authoring the 7 motion actions (`reveal`, `revealRows`, `revealChart`, `draw`, `highlight`, `emphasisBox`, `zoom`), cross-page transitions, or semantic `morph` choreography: `references/video-motion.md` via `f10 guide video-motion`.
- When preparing beat `.wav` audio, configuring `StoryboardMusicSpec` mixing, generating `.srt` or `.vtt` sidecars, running `checkVideo()`, `renderVideo()`, or `f10 video` CLI, or debugging video diagnostics and `VideoError`: `references/video-audio-and-cli.md` via `f10 guide video-audio`.
