# f10 architecture

Programmatic document and narrated video compiler: author fixed-page spreads in TypeScript, lay out deterministically in pure Rust/WASM, and emit PDF, editable PPTX, RGBA8/PNG frames, or narrated MP4 briefings.

## Pipeline

Linear four-pass compiler in `crates/f10-core/src/compiler/` with independent per-page layout and zero fixpoint loops:

- Pass 1 (`ingest/`): Parse canonical `DocumentSpec` JSON, assign `NodeId`s, and fail fast on structural, reference, table, diagram, or chart errors.
- Pass 2 (`bind/`): Resolve lexical themes and colors, verify fonts, decode images and SVGs in AST order, and record inline span byte ranges.
- Pass 3 (`layout/`): Measure and place pages in PostScript points, shape text via `text/`, route diagram connectors, emit slot-sized `ChartScene`s, and collect diagnostics.
- Pass 4 (`inspect/`, `emit/`, `compiled/`): Expose `CompiledDocument` audit and AST-order `targets()`, and emit PDF, debug X-ray PDF, PPTX, or RGBA8/PNG frames.

## Domain invariants

- Single layout brain: Text shaping, sizing, chart fitting, and document emission run only in `f10-core` using real font bytes; host SDKs never approximate metrics or shell out to document renderers.
- Hermetic core: `f10-core` and `f10-wasm` perform zero filesystem I/O, subprocesses, wall-clock reads, or OS font discovery; missing glyphs emit `MISSING_GLYPH` instead of host fallbacks.
- Canonical IR boundary: `DocumentSpec` is canonical JSON without shorthands or base64; fonts and images cross into Rust as raw `FontSet` and `ImageAssets` byte buffers.
- Two-stage errors: Passes 1–2 fail fast with `F10Error`; Pass 3 collects objective `Diagnostic`s across all pages, blocking emission on `Error` (`EMIT_BLOCKED`, no bypass) while keeping warnings and `emit_debug_pdf` non-blocking.
- Cross-target determinism: Identical `DocumentSpec` JSON and asset bytes produce bit-identical geometry, diagnostics, PDF, PPTX, RGBA8, and PNG output across native and WASM SIMD128.
- Fixed-page isolation: Each `Page` lays out independently; overflow emits `OVERFLOW` rather than auto-pagination or silent clipping (`box.clip` is paint-time only; only `image` `fit: "cover"` crops).
- Slot-first charts: Layout resolves chart bounds first, then `charts/` emits backend-neutral, tagged `ChartScene` primitives at exact point dimensions; outer chart chrome composes outside the chart slot.
- Ownership and defaults: `box` owns sizing, surfaces, and anchors, `diagram` scopes post-layout connectors, parent slots own placement, and omitted container geometry defaults to zero or identity with no `margin`.
- Single-pass constraint solving: Every layout call passes per-axis `Tight | Loose | Unbounded` bounds with zero Flexbox shrink, proportional `fr` tracks, and `stretch` tightening only unsized axes.
- Lexical themes and colors: Complete named themes scope lexically (`Document -> Page -> box`) with disjoint `#` hex vs. token colors and explicit conflict errors.
- Non-splitting inline spans: Page-unique node and span `id`s stay distinct from diagnostic `label` and `box.anchor`; Pass 2 records span byte ranges without splitting shaping runs so static PDF/PPTX bytes stay invariant.
- Indexing convention: Public APIs, page selectors, and `Diagnostic.page` are 1-based; JSON `astPath` strings are 0-based.
- Scope guardrails: Emitted PDF, PPTX, PNG, and MP4 files are one-way artifacts; core carries no bundled presets, runtime plugins, lifecycle hooks, or heuristic linters.

## Module and package boundaries

- Crate dependency DAG: `text/` and `charts/` depend only on foundational modules and pure `spec` types, never `compiler/`; compiler passes flow `ingest -> bind -> layout -> inspect -> emit -> compiled`.
- Shared compiled state: `CompiledDocument` wraps immutable `Arc<CompiledInner>` so `RasterSession` shares compiled state in `O(1)` without coupling `emit/` to `compiled/`.
- Decoupled shaping boundary: `text/` accepts borrowed shaping runs and opaque caller tags rather than `Bound*` IR; `compiler/layout/` adapts across the boundary.
- Narrow Rust facade: `compiler/` and `charts/` stay `pub(crate)`; rendering crates and internal IR never leak from `crates/f10-core/src/lib.rs`, and `f10-core` stays font-free (`f10-fonts` attaches via `f10-wasm`).
- Unified error contracts: `crates/f10-core/src/error.rs` (`ErrorCode`), `f10-wasm`, and `ts/src/errors.ts` stay synced 1:1 (plus host WASM lifecycle codes); Node video uses a separate `VideoError` contract.
- WASM wire contract: Specs, options, and audit/frame payloads cross `f10-wasm` as UTF-8 JSON strings; binary assets and artifacts cross as `Uint8Array` views with explicit `free()`/`dispose()` lifecycles, mirrored in `ts/src/wasm-contract.d.ts`.
- Zero runtime npm dependencies: Override `AGENTS.md` `zod` guidance in `ts/`; validate external inputs with hand-written TypeScript guards and zero runtime dependencies.
- Browser and video purity: Root `"f10-engine"` and browser `"f10-engine/video"` (`ts/src/video/index.ts`) forbid `node:*` imports and runtime/WASM declaration leaks; root `"."` also forbids `/video/`, `RasterSession`, and animation wire DTOs.
- Node and FFmpeg boundary: `ts/src/node/` owns disk I/O, audio mastering, worker rasterization, and FFmpeg MP4 muxing; `checkVideo` stays FFmpeg-free, `RasterSession` internals stay private, and narration uses caller-supplied `.wav` audio without built-in TTS.
- Packaged authoring skill: `ts/skills/f10-reporting/` ships in `dist/skills/` and stays synced when public SDK, CLI, or video contracts change; `## Recommended Conventions` in `ts/skills/f10-reporting/SKILL.md` is user-maintained and edited only when explicitly requested (flag factual drift without rewriting it).

## Extra verification gates

Supplement the `AGENTS.md` Rust and TypeScript suites (matching `.github/workflows/ci.yml`):

- Rust feature matrix (on Rust changes): Run `cargo clippy --all-targets -- -D warnings` and `cargo test` with `--no-default-features` and `-p f10-core --no-default-features --features <svg|pptx|raster|raster,svg>`, plus `cargo clippy -p f10-wasm --target wasm32-unknown-unknown -- -D warnings`.
- WASM smoke and parity (on Rust, WASM, or emit changes): Run `pnpm build`, then `F10_WASM_PKG_DEFAULT=dist/wasm node crates/f10-wasm/tests/wasm_smoke.mjs`.
