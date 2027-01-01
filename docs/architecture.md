# f10 architecture

Programmatic document and narrated video compiler: author fixed-page spreads in TypeScript, verify layout deterministically in memory inside a pure Rust/WASM core, emit PDF 1.7, editable PPTX, and RGBA8/PNG frames, and compose narrated MP4 briefings via `"f10-engine/video"`.

- Scope: High-level invariants, pipeline stages, layout laws, module and package boundaries, entrypoints, and non-goals.
- Out of scope: Field-level schemas, exact enum/export counts, CLI flags, algorithm internals, and leaf file or example listings (see source and `ts/skills/f10-reporting/`).

## 1. Core invariants

- Single layout brain: Text shaping, line breaking, sizing, chart fitting, and PDF/PPTX/raster emission run in one Rust core (`f10-core`) using real font bytes; host SDKs never approximate layout metrics or shell out to document renderers.
- Canonical IR and binary boundary: `DocumentSpec` is strict canonical JSON (no shorthand sugar, no base64); fonts and images cross into Rust strictly as raw byte buffers (`FontSet`, `ImageAssets`).
- Pure, hermetic core: Zero filesystem I/O, subprocesses, wall-clock timestamps, `unsafe` code (`unsafe_code = "forbid"`), or OS font discovery in `f10-core` or `f10-wasm`; unmapped glyphs emit `MISSING_GLYPH` instead of system fallbacks.
- Two-stage error lifecycle: Pass 1–2 validation fails fast (`Err(F10Error)`); Pass 3 collects layout, glyph, and chart diagnostics across all pages, blocking strict emission on `Error` diagnostics (`EMIT_BLOCKED`, no `force` bypass) while keeping warnings non-blocking and `emit_debug_pdf` permissive.
- Bit-for-bit determinism: Identical `DocumentSpec` JSON and asset bytes produce identical geometry, diagnostics, PDF, PPTX, RGBA8, and PNG output across native and WASM SIMD128.
- Fixed-page isolation: Every page lays out independently 1:1 (`Page` -> `LaidOutPage`); overflow emits `OVERFLOW` instead of silent clipping or auto-pagination (`box.clip` is paint-time only; only `image` `fit: "cover"` crops).
- Slot-first vector charts: Layout solves container bounds first, then `charts/` renders backend-neutral, semantically tagged `ChartScene` primitives at exact resolved point dimensions.
- One-way build artifacts: Emitted PDF, PPTX, PNG, and MP4 files are compiled outputs, not two-way editable source.

## 2. Compilation pipeline

Linear four-pass pipeline with zero fixpoint loops and independent per-page layout:

```mermaid
flowchart TD
    Author["TypeScript SDK"] --> IR["Canonical DocumentSpec JSON"]
    Assets["FontSet + ImageAssets bytes"] --> P2
    IR --> P1["Pass 1: Ingest & Validate"]
    P1 --> P2["Pass 2: Bind & Hydrate"]
    P2 --> P3["Pass 3: Shape, Layout & Charts"]
    P3 --> Compiled["CompiledDocument (shared Arc)"]
    Compiled --> Audit["Audit & Targets"]
    Compiled --> PDF["PDF & Debug X-Ray"]
    Compiled --> PPTX["PPTX (OOXML)"]
    Compiled --> Raster["RGBA8 / PNG & RasterSession"]
```

| Pass | Module | Input -> Output | Responsibility |
| :--- | :--- | :--- | :--- |
| 1. Ingest & validate | `compiler/ingest/` | JSON -> `ValidatedDocument` | Strict `deny_unknown_fields` parsing, `NodeId` indexing, and fail-fast structural, reference, ID, table, diagram, and chart validation. |
| 2. Bind & hydrate | `compiler/bind/` | `ValidatedDocument` + assets -> `BoundDocument` | Lexical theme/color lowering, font checks, AST-order image/SVG decoding, static page references, and non-splitting inline span capture. |
| 3. Shape, layout & charts | `compiler/layout/` | `BoundDocument` -> `LaidOutDocument` + `Diagnostic[]` | Per-page `measure` -> `place` solving in PostScript points, `parley` shaping, post-layout `diagram` connectors, slot-sized `ChartScene` emission, and error-recovery diagnostic collection. |
| 4. Audit & emit | `compiler/{inspect,emit,compiled}` | `CompiledDocument` -> audit / artifacts | Layout/target inspection and emission of strict PDF 1.7, debug X-ray PDF, editable PPTX, and static/animated RGBA8/PNG frames and transitions. |

- Shared compiled state: `CompiledDocument` wraps immutable `Arc<CompiledInner>` so `RasterSession` shares compiled state in `O(1)` without duplicating payloads or coupling `emit/` to `compiled/`.
- Indexing convention: Public APIs, page selectors, and `Diagnostic.page` are 1-based; JSON `astPath` strings are 0-based.

## 3. IR and layout laws

- Closed grammar: `Document` and `Page`, 6 containers (`box`, `stack`, `row`, `grid`, `layer`, `diagram`), 6 leaves (`text`, `list`, `table`, `image`, `chart`, `rule`), and inline runs; outer chart chrome composes outside the chart slot.
- Single ownership: `box` owns sizing, surfaces, and diagram anchors; `diagram` is a pass-through scope for post-layout connectors and labels; parent slots own placement; container alignment aligns children inside itself; ergonomic shorthands live only in outer SDKs.
- Identity defaults: Omitted container geometry defaults to zero/none/identity (`0pt` padding/gaps/margins, no `margin` property, `1.0` opacity, `start` alignment) with no hidden Rust defaults or text transforms.
- Explicit axis boundedness: Every layout call passes independent per-axis `Tight | Loose | Unbounded` constraints and emits `UNBOUNDED_SIZE` whenever a primitive requires a bounded axis.
- Single-pass constraint solving: Zero fixpoint loops, zero Flexbox shrink negotiation, and strictly proportional `fr` tracks; `stretch` tightens only unsized axes while explicitly sized children receive `Loose` bounds and emit `OVERFLOW` if larger.
- Explicit resolution lattices: Complete named themes scope lexically (`Document -> Page -> box`) with disjoint `#` literal vs. token colors (`sRGB` + alpha) and explicit conflict errors rather than silent precedence rules.
- Separate identity namespaces: Page-unique `NodeSpec.id` and `InlineSpec::Span.id` are distinct from diagnostic `label` and diagram-local `box.anchor`, with Pass 2 recording span byte ranges without splitting shaping runs so static PDF/PPTX bytes remain invariant.
- Zero-framework core: No bundled document presets, runtime plugin registries, lifecycle hooks, or external spreadsheet adapters.

## 4. Runtime, package, and module boundaries

### Stack and wire contracts

- Rust core and backends: Rust 2024 (`unsafe_code = "forbid"`) using `parley`/`skrifa` (text), `krilla` (PDF 1.7), pure-Rust OOXML (`pptx` feature), `tiny-skia`/`resvg`/`png` (`raster`/`svg` features), and optional `f10-fonts` (`bundled-fonts` feature) so `f10-core` stays font-free.
- WASM bridge: `f10-wasm` compiles to `wasm32-unknown-unknown` (`+simd128` via `.cargo/config.toml`, `--target web` pure ESM); specs, options, frame/transition payloads, and audit outputs cross strictly as UTF-8 JSON strings (`ts/src/wasm-contract.d.ts` has zero `any`), while binary assets and rendered artifacts/frames cross as `Uint8Array` views with explicit `free()`/`dispose()` lifecycles.
- Error and diagnostic contracts: Flat `ErrorCode` at `f10-core` root mirrors 1:1 through `f10-wasm` to TS `F10Error` (plus host WASM lifecycle codes); Pass 3 `DiagnosticCode` covers only objective layout, glyph, and chart facts (no heuristic linters); Node video operational failures use a separate `VideoError` contract.
- Inspection facade: `CompiledDocument` exposes deterministic diagnostics, summary, layout markdown, and AST-order `targets()` geometry so callers and video timelines target resolved layout without scraping emitted outputs.

### Package entrypoints and video split

- Pure-ESM TypeScript host: Zero runtime npm dependencies (`node >= 22.18.0`), exporting strictly `.`, `./node`, and `./video`.
- Root `"f10-engine"` (`.`): Browser-safe document/chart/theme DSL, `compile()`, `targets()`, PDF, PPTX, and stateless PNG/frame emission; the Node conditional export adds lazy `initNode` auto-init, while browser builds forbid `node:*` imports and `"."` forbids `/video/`, `RasterSession`, and animation wire DTOs.
- Node `"f10-engine/node"` (`./node`): Explicit `initNode()`, disk font/image loaders, `BuiltDocument` disk hydration, and PDF/PPTX/PNG file savers.
- Video `"f10-engine/video"` (`./video`): Browser export (`"browser"` condition via `ts/src/video/index.ts`) exposes storyboard DSL, `formatVideoAuditText()`, and `.srt`/`.vtt` sidecar formatters with zero `node:*`, FFmpeg, or WASM/runtime declaration coupling, while internal browser-safe `ts/src/video/` modules own target/timeline resolution, CFR audit, and `RasterSession`; Node export (`"node"` and `"default"` conditions via `ts/src/node/video/`) re-exports the browser surface plus `checkVideo()`, `renderVideo()`, and `VideoError` (owning WAV/music I/O, audio mastering, worker-pool WASM rasterization, and FFmpeg MP4 muxing while keeping `checkVideo` FFmpeg-free and `RasterSession`/timeline internals private).
- CLI (`f10` -> `dist/node/bin.js`): Zero-dependency Node CLI covering `check`, `render`, `video check`, `video render` (lazy-loaded FFmpeg/worker path), `guide`, and `agent init`, with exit codes `0` (clean/warnings), `1` (hard audit errors or `EMIT_BLOCKED`), and `2` (fail-fast or operational errors).

### Workspace layout

```text
<repo>/
├── crates/
│   ├── f10-core/src/
│   │   ├── lib.rs              # Narrow core facade + format/targets/raster DTO modules
│   │   ├── spec/               # Canonical AST, theme, table, and chart DTOs
│   │   ├── fonts.rs            # Hermetic FontSet
│   │   ├── images/             # Raster/EXIF/SVG decoding and SVG element indexing
│   │   ├── text/               # Hermetic parley shaper and FontMeasurer
│   │   ├── charts/             # Backend-neutral semantically tagged ChartScene engine
│   │   └── compiler/           # pub(crate) 4-pass pipeline
│   │       ├── ingest/         # Pass 1: JSON parse, validate, NodeId indexing
│   │       ├── bind/           # Pass 2: themes, assets, static refs, spans
│   │       ├── layout/         # Pass 3: constraint solver, diagrams, chart emission
│   │       ├── inspect/        # Layout inspection and chart target/bbox resolution
│   │       ├── emit/           # Pass 4: pdf/, pptx/, raster/ (frames & transitions)
│   │       └── compiled/       # CompiledDocument audit, markdown, and targets facade
│   ├── f10-fonts/              # Optional bundled Latin variable fonts
│   └── f10-wasm/               # Thin wasm-bindgen bridge
├── ts/
│   ├── src/
│   │   ├── index.ts            # Browser-safe root SDK
│   │   ├── video/              # Browser-safe storyboard DSL, resolver, timeline, audit, sidecars
│   │   └── node/               # Host loaders, savers, cli/, and Node video/
│   ├── skills/f10-reporting/   # Packaged authoring reference (copied to dist/skills/)
│   └── tests/                  # Vitest test suites
├── examples/                   # Document and video showcases
└── docs/architecture.md        # High-level architecture (this file)
```

### Dependency and visibility rules

- Unidirectional DAG: `text/` and `charts/` depend only on foundational modules (`geometry`, `id`, `diagnostic`, `format`, `fonts`, pure value types in `spec`) and never import `compiler/`; inside `compiler/`, passes flow strictly `ingest -> bind -> layout -> inspect -> emit -> compiled`.
- Decoupled shaping boundary: `text/` consumes borrowed shaping runs and opaque caller tags rather than `Bound*` compiler IR; `compiler/layout/` adapts across the boundary.
- Narrow crate facade: `compiler/` and `charts/` stay `pub(crate)`; rendering backends and internal IR (`CompiledInner`, `ChartScene`, `LaidOutDocument`) never leak through `crates/f10-core/src/lib.rs`, which keeps only the core compiler facade at root plus `format`, `targets`, and `raster` DTO submodules.
- Flat error modules: Keep `error.rs` and `diagnostic.rs` unified at crate root instead of per-pass error enums.

## 5. Deferred scope and explicit non-goals

### Deferred (unblocked by architecture)

- Bindings and pagination: Python/PyO3 bindings and additive multi-page pagination (`FlowSection`).
- Preview and accessibility: Read-only web viewer reusing `f10-wasm`, pure-Rust SVG preview emitter, and PDF/UA tagging.
- Layout extensions: `row` wrapping, `layer` intrinsic base sizing, `grid` `auto` columns, cross-container optical alignment, baseline-grid snapping, and elastic density fitting.

### Explicit non-goals

- External document renderers and system fonts: No Typst, LaTeX, Pandoc, Quarto, LibreOffice, Chromium/Playwright, or OS font discovery (`ffmpeg` stays confined to Node audio mastering and MP4 muxing).
- Full CSS or editorial typesetting: No floats, `flex-wrap`, CSS Grid intrinsic `auto` spanning, cyclic percentages, arbitrary z-index, multi-column prose balancing, LaTeX math, magazine footnotes, or BibTeX.
- Plugins, presets, and heuristic linters: No runtime plugin registries, lifecycle hooks, bundled opinionated document presets, or contrast/ink-density heuristics in core.
- Bespoke diagram auto-routing or glue: No non-rectangular diagram auto-routing or PPTX connector glue (use vector SVG via `image` for custom artwork).
- Prepress and Office two-way sync: No CMYK/spot-color prepress, live Excel-backed OOXML charts, mixed page sizes within one `.pptx`, two-way PDF/PPTX editing, or built-in spreadsheet/`f8` adapters.
- Built-in TTS synthesis: No network TTS calls, vendor audio caches, or speech duration estimation (supply prepared `.wav` files via `beat.audioFile`).
