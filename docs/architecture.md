# f10: Vision, Invariants & Architecture

High-level architectural blueprint for `f10`, a clean-sheet programmatic document compiler: author structured decks, tearsheets, and spreads in TypeScript (with Python bindings deferred post-v1), verify layout deterministically in memory, and compile to print-grade PDFs—while keeping the door open for a read-only React/web viewer and future output targets.

---

## 1. Vision & Problem Statement

- **Code as single source of truth:** Financial research reports, pitch decks, tearsheets, and executive memos authored in code alongside live data and models (`f8` spreadsheets), gaining version control, diffs, tests, and zero copy-paste number drift.
- **Fixed-page spreads ("one topic per page"):** Author every deliverable as explicit, self-contained pages (`16:9` landscape, `4:5` portrait carousels, `A4`/`Letter` portrait spreads, or mixed orientations):
  - **Spatial isolation:** Editing page 4 never ripples down to break page 18's layout.
  - **Clean division with `f8`:** Deep, multi-page financial schedules belong in `f8` (`.xlsx`); `f10` presents curated summary tables, visual exhibits, and structured topic-per-page spreads.
  - **Predictable agent iteration:** Page-local overflow diagnostics eliminate cross-page cascade churn.
- **Multi-channel without lock-in:** Authoring produces one canonical **Document JSON** spec (`DocumentSpec`):
  - A **Rust compiler core (`f10-core`)** compiles `DocumentSpec` + hermetic binary assets into pixel-exact PDFs and fast text-based layout audits for AI agents.
  - A future **read-only React/web viewer** can consume `DocumentSpec` directly for slide/card spreads while reusing `f10-wasm`'s `ChartScene` engine for charts—avoiding duplicating chart logic in JS.

---

## 2. Structural Blueprint (`f8` Pattern)

Mirrors the workspace and compiler architecture of `f8` (`crates/f8-core`, `crates/f8-wasm`, `ts/`, with Python PyO3 bindings deferred cleanly post-v1):

| Architectural pattern        | How `f8` does it (spreadsheets)                                                          | How `f10` does it (documents)                                                                                           |
| :--------------------------- | :--------------------------------------------------------------------------------------- | :---------------------------------------------------------------------------------------------------------------------- |
| **Pure in-memory Rust core** | `crates/f8-core` parses, evaluates, lays out, and emits `.xlsx` bytes with zero disk I/O | `crates/f10-core` parses, shapes real fonts, solves page layout, renders charts, and emits `.pdf` bytes with zero I/O   |
| **Zero external binaries**   | Embeds `rust_xlsxwriter` directly in Rust; no Excel or LibreOffice CLI                   | Embeds `parley` text shaping + `krilla` PDF writer directly; no Typst, LaTeX, or headless browser CLI                   |
| **Single source of truth**   | One engine both evaluates/audits and emits `.xlsx`                                       | One engine both measures/audits layout and draws `.pdf`—impossible for check and render to disagree                     |
| **Host SDKs over Rust core** | WASM (`ts/`) + PyO3 (`python/`) wrapping the exact same Rust core                        | v1 ships WASM (`ts/`) + thin `f8` adapter; `f10-core` stays language-agnostic so PyO3 (`python/`) drops in later        |
| **In-memory audit facade**   | `CompiledModel`: `errors()`, `to_markdown("layout")`, `save()`                           | `CompiledDocument`: `diagnostics()`, `to_markdown("layout")`, `summary()`, `emit_pdf()`, `emit_debug_pdf()`             |
| **Domain-agnostic core**     | Core knows 2D matrices and Bands/Lanes—not "LBO" or "DCF"                                | Core knows containers, text, tables, images, and charts—not "equity cover" or "consulting slide"                        |

---

## 3. Core Invariants

1. **One single layout brain:** Text shaping (`parley`), line breaking, container/table sizing, chart fitting, and PDF drawing (`krilla`) all execute inside one Rust core using real font files. Never guess text metrics with approximate lookup tables in JS/Python, and never shell out to an external compiler binary.
2. **Single canonical IR + internal `NodeId`-linked layout tree:**
   - **Canonical IR (`DocumentSpec` JSON):** Authoring-level, 100% JSON-serializable contract (no raw binary buffers) shared across TS, Rust, future Python SDKs, and web viewers.
   - **Explicit binary asset boundary (`FontSet` + `ImageAssets`):** Font and image bytes cross into Rust strictly as raw byte buffers (`Uint8Array` in WASM; future `memoryview`/`bytes` in PyO3)—never base64 inside `DocumentSpec` JSON and never element-wise JS-array serialization. Spec JSON crosses WASM as a single UTF-8 string (`JSON.stringify` with a tiny TS finite-number pre-check) into `serde_json`—no custom JS-object `serde::Deserializer`. Bindings split long-lived font state from per-compile images: a reusable `FontSet` handle (owning hermetic font blobs shared via `Arc<[u8]>` across `parley`, `usvg::fontdb`, and `krilla`, caching `krilla::text::Font` by `(blob_id, face_index)`, and rejecting unsupported variable fonts up front unless verified with `krilla` subsetting) avoids re-copying and re-parsing multi-MB CJK OpenType tables on every compile (`compile(specJson, fontSet, images)`), with explicit `dispose()` / `[Symbol.dispose]()` cleanup on TS `FontSet` and `CompiledDocument` wrappers to release WASM linear memory deterministically.
   - **Internal compiler state (`CompiledDocument`):** Retains the validated, `NodeId`-indexed AST alongside an internal `LaidOutDocument` geometry tree (concrete pages in top-left PostScript points, `1pt = 1/72in`, exact boxes, shaped glyph runs, resolved table geometries, positioned images, vector chart primitives). Layout nodes reference `NodeId` instead of duplicating semantic AST payloads; WASM exposes strictly 5 narrow facade methods (`diagnostics`, `toMarkdown`, `summary`, `emitPdf`, `emitDebugPdf`).
3. **Pure in-memory core & hermetic assets (`f10-core` & `f10-wasm`):** Zero filesystem I/O, zero subprocesses, and zero host OS font discovery inside `f10-core` or `f10-wasm`:
   - `parley` built with `default-features = false, features = ["std"]` and `CollectionOptions { system_fonts: false }`.
   - `usvg` / `krilla-svg` wired strictly to `f10`'s hermetic font blobs in `fontdb` (never calling `load_system_fonts()`) with filesystem `image_href_resolver` disabled so embedded SVGs with `<text>` or `<image>` cannot touch the host OS.
   - Host SDK (`ts/`) loads custom/CJK font and image bytes from disk and writes `.pdf` outputs. Unmapped codepoints (`glyph.id == 0`) emit structured `MISSING_GLYPH` diagnostics rather than OS font fallbacks or silent tofu.
4. **Strict boundary validation & clean two-stage error lifecycle:**
   - **Pass 1–2 (`Err(F10Error)`, fail fast):** Enforce `#[serde(deny_unknown_fields)]`, typed enums/unions, finite numbers, structural/reference invariants, hermetic `FontSet` resolution (`UNKNOWN_FONT_FAMILY`, unsupported variable fonts), and `ImageAssets` presence/decoding at ingest and hydration—zero silent fallbacks or half-hydrated documents. Invalid specs or missing/corrupt assets abort `compile()`.
   - **Pass 3 (`CompiledDocument.diagnostics()`, collected across all pages):** Page overflow (`OVERFLOW`), unbounded-axis violations (`UNBOUNDED_SIZE`), 2D grid occupancy errors (`GRID_COLLISION`, `GRID_OUT_OF_BOUNDS`), missing glyphs (`MISSING_GLYPH`), undersized charts (`CHART_TOO_SMALL`), and label collisions (`CHART_LABEL_COLLISION`) collect across all pages inside `CompiledDocument` so agents inspect the whole document (`diagnostics()`, `to_markdown("layout")`) in one pass. `emit_pdf()` refuses documents with hard (`Error`-severity) diagnostics; `emit_debug_pdf()` explicitly renders a visual X-ray PDF (`debug_overlay`) for inspecting failing layouts without a `force` bypass flag.
5. **Bit-for-bit determinism:** Identical `DocumentSpec` JSON + identical hermetic font/image assets must produce identical layout coordinates, diagnostics, and `.pdf` bytes (`IndexMap`/`IndexSet` wherever order matters; images deduplicated and embedded in deterministic AST traversal order ignoring unused bundle entries; deterministic/pinned PDF metadata with no volatile wall-clock timestamps).
6. **Layout as a typechecker:** Page overflow, grid collisions, missing glyphs, and charts squeezed below readable physical thresholds are structured compile diagnostics—not silent clipping or surprise extra pages.
7. **Slot-first `1pt = 1pt` vector charts:** Charts declare data, chart kind, and annotations independent of container size. Layout solves container bounds first, then `f10_core::charts` renders directly at the exact resolved `(widthPt, heightPt)` using the active theme and font stack.
8. **One-way build artifact:** Like `.xlsx` in `f8`, emitted `.pdf` files are compiled outputs, not editable source files.

---

## 4. Pipeline & Single-IR Architecture

```mermaid
flowchart TD
    Author["TypeScript SDK + External Presets (BuiltDocument: spec, assets?, diagnostics?)"] --> DocJSON["Canonical IR: DocumentSpec JSON"]
    DocJSON --> Web["Future: Read-Only React / Web Viewer (spreads + f10-wasm ChartScene)"]
    DocJSON --> P1["Pass 1: Ingest & Validate (serde_json, NodeId-indexed AST)"]
    Assets["FontSet (reusable Arc font blobs) + ImageAssets (per-compile bytes)"] --> P2
    P1 --> P2["Pass 2: Bind & Hydrate (static pageNumber/pageRef, themes, fonts, images)"]
    P2 --> P3["Pass 3: Per-Page Shape, Solve Layout & Charts (parley + custom solver + charts)"]
    P3 --> Compiled["CompiledDocument (validated AST + internal LaidOutDocument + diagnostics)"]
    Compiled --> Audit["In-Memory Audit Facade (diagnostics, to_markdown layout, summary)"]
    Compiled --> PDF["PDF Emitter (krilla -> emit_pdf / emit_debug_pdf)"]
    Compiled -.-> Future["Future Emitters (PNG/SVG preview, editable PPTX reading AST + layout)"]
```

### Pass breakdown (`f10-core`)

Linear 4-pass pipeline with **zero fixpoint loops** and independent per-page solving:

1. **Pass 1 — Ingest & Validate (fail-fast `Err` with 0-based `F10Error::ast_path()`):** Deserialize canonical `DocumentSpec` JSON (zero IR shorthand sugar; `camelCase` fields; uniform `#[serde(tag = "type", rename_all = "camelCase")]` unions across `PageEntry`, `Node`, `Inline`, `Fill`, `SlotSize`, `GridColumnTrack`, and `GridRowTrack`, using empty struct variants for zero-field tags so `deny_unknown_fields` rejects extra keys) into a validated, dense pre-order `NodeId`-indexed Rust AST arena (`ValidatedDocument`). Verify structural invariants eagerly across all themes and pages: non-empty document; unique `Page.id`s (non-empty, forbidding `#`, whitespace, and control chars); finite `-0.0`-normalized numbers (`>= 0` geometry, `> 0` `PageSize`/`flex`/`fr`/`aspect`/stroke weight/`size`/`leading`, `1..=1000` weights, `opacity` and gradient coords/offsets in `0.0..=1.0`, `LinearGradient` `stops.len() >= 2` with non-decreasing offsets and `start != end`); control-character hygiene (`c.is_control()` checked before format rules everywhere, allowing `\n` strictly in text/label content runs and never in metadata, IDs, labels, URLs, `bookmark`, `pageNumber`, or asset keys); disjoint `ColorSpec` parsing (`ColorId` keys forbid leading `#`; `Theme.colors` accepts strictly `#RRGGBB`/`#RRGGBBAA` hex literals with zero token aliases; node refs parse `#...` as `Literal(Rgba)` and non-`#` as `Token(ColorId)`); valid `defaultTheme`, scoped lexical `theme: ThemeId` (`box.theme` activates before validating `box.fill`/`box.stroke`), and theme token refs (`colors`/`fonts`/`textStyles`/`tableStyles`, plus `Theme.chart` present whenever a `chart` renders under that theme); valid external URLs (`http://`, `https://`, `mailto:`, zero whitespace/control chars) and `Page.id`-only `#targetId` / `pageRef(targetId)` targets; non-nested `link` (no `link` inside `link`) and non-nested `sup` (no `sup` inside `sup`) with inline `span` restricted to inline style axes; empty `box.stroke: {}` normalizing to `None` and no per-side or non-uniform `box` stroke combined with `radius > 0`; no `box` combining `width` + `maxWidth` or `width` + `height` + `aspect` (`INVALID_BOX_SIZING`); `grid` `columns.len() >= 1`, non-empty explicit `rows`, `u32` `0`-based `col`/`row`, `colSpan >= 1` / `rowSpan >= 1`, no partial pins, all-pinned XOR all-auto placement, `rowSpan == 1` in all-auto mode, and `rowSpan` never crossing `auto` rows (`INVALID_GRID` for structural violations, `INVALID_VALUE` for numeric/zero-span bounds); `table` `columns.len() >= 1`, `headers.len() + rows.len() >= 1`, `sum(colSpan) == columns.len()` on every row, valid `TableBorder` `double` `gap` (`>= 0`, finite), and explicit `row.fill` XOR `column.fill` conflict checks (`TABLE_FILL_CONFLICT` unless overridden at `cell.fill`).
2. **Pass 2 — Bind & Hydrate (fail-fast `Err` with 0-based `F10Error::ast_path()`):** Lower `ValidatedDocument` into a theme-free, token-free `BoundDocument` preserving Pass 1's pre-order `NodeId` arena: eagerly validate every font family across all `Document.themes` in deterministic `IndexMap` order (`theme -> fontRole -> stack index`) against hermetic `FontSet` via `fontique`-aligned case-folding (aborting on missing families with `UNKNOWN_FONT_FAMILY` at `themes["<id>"].fonts["<role>"][<idx>]` or unsupported variable fonts during registration) and intern canonical family stacks into dense `FontStackId` entries (sharing font blobs via `Arc<[u8]>` across `parley`, `usvg::fontdb`, and `krilla`); resolve `ColorSpec -> Rgba` under lexical `Document.defaultTheme -> Page.theme -> box.theme` scoping (`box.theme` activates before `box.fill`/`box.stroke`); resolve `pageNumber` (1-based physical index or optional per-page string override such as `"A-1"` or `"ii"`), `totalPages` (physical page count), and `pageRef(targetId)` (strictly targeting `Page.id` in v1 and resolving to the target page's printed `pageNumber` string) **statically in one pass** (page count and indices are fixed) and cascade `TextStyle`/`text.color`/`strong` (defaulting `weight` to `current.weight.max(700)` when `strongWeight` is omitted)/`emph`/`sup`/`link`/`span` lexically inner-wins into flat coalesced runs (`BoundTextRun`) with lazy per-link target allocation (empty links omitted, adjacent separate links kept distinct); and decode referenced `ImageAssets` dimensions (`PNG`, `JPEG` + EXIF orientation, `WebP`, `SVG`) in deterministic AST traversal order (aborting on missing keys or corrupt bytes). `f10-core` is 100% WYSIWYG on Unicode strings (honoring `\u{00A0}` and `\u{2060}`, with no core `uppercase` text transform); domain typographic non-breaking and uppercasing rules live in outer presets.
3. **Pass 3 — Shape, Layout & Charts (per-page independent, collected diagnostics):**
   - Shape real text runs with `parley` (`calculate_content_widths()` for intrinsic `min`/`max`, `TextWidthConstraint::{Unbounded, Loose(Pt), Tight(Pt)}` with single-break LTR/RTL alignment strictly within the resolved rect width, kerning across brush splits, bold/italic weights, ligature-merged per-cluster UTF-8 ranges, uniform paragraph `leading` with `sup` (`0.65x` size, `-0.35 * size` baseline shift) never expanding first/middle/last line boxes, OpenType `'tnum' 1`, `\u{00A0}`/`\u{2060}`, CJK including multi-face `.ttc`, per-line link span tracking trimming hanging wrap whitespace on both LTR and RTL lines, wrapping; emit `MISSING_GLYPH` on `glyph.id == 0` or unmatched stacks) and expose one shared `text::cap_height_pt(fonts, blob_id, face_index, size)` helper (`OS/2` `sCapHeight` over SFNT/`.ttc` with deterministic `0.70 * size` fallback) alongside `text::FontMeasurer` (`measure_text`, `cap_height_pt`) for `list` markers and `ChartScene::Text`.
   - Solve each `Page` independently via a unified single-pass two-phase constraint solver (`BoxConstraints { width: AxisConstraint, height: AxisConstraint }` with `AxisConstraint::{Tight(Pt), Loose(Pt), Unbounded}`, `measure` -> `place`) in top-left `pt` coordinates, outputting a dense 1:1 `NodeId`-indexed `LaidOutDocument` (`rect`, `content_size`, `LaidOutNodeKind::Box { inner_rect }`); collect deterministically sorted flat 8-field `Diagnostic`s (`Severity::Error`) across all pages for single-point vertical/horizontal `OVERFLOW` (exact `pt` excess, appending `(~N line/lines)` only on vertical `text` overflow), unified `UNBOUNDED_SIZE` (covering `chart`, `layer`, `rule`, `image`, `box(aspect)`, `grid`/`table` `fr` tracks, and `stack`/`row` `flex` children or non-`start` `justify` on an unbounded axis—with error-recovery child traversal so every `NodeId` resolves for whole-document audit/debug while still blocking `emit_pdf()`), per-node deduplicated `MISSING_GLYPH` (`> 8` codepoints truncated), and `GRID_COLLISION` (one per colliding item with transitive cell claims) / `GRID_OUT_OF_BOUNDS` (recovering OOB items at `(0, 0)` under parent loose/unbounded bounds).
   - Compute table column widths in one closed-form `Pt -> Auto -> Fr` pass (reserving proportional `fr_min_pool`) and row heights (including border-collapsed horizontal rule thicknesses) at exact resolved widths.
   - Generate vector `ChartScene` primitives via `f10_core::charts` at each chart's exact solved `(widthPt, heightPt)`, surfacing `CHART_TOO_SMALL`, `CHART_LABEL_COLLISION`, and chart `MISSING_GLYPH` diagnostics via `FontMeasurer` during Pass 3 (before Pass 4 PDF emission).
4. **Pass 4 — Audit & Emit (`CompiledDocument`):**
   - Hold `(doc, layout, diagnostics, fonts)` in memory (`Send + Sync`, capturing an `Arc`-backed `FontSet` snapshot at compile time so `emit_pdf(&self)` is zero-arg, repeatable, and isolated from post-compile `FontSet` mutations) and expose `diagnostics()`, `has_errors()`, `to_markdown("layout", { pages? })`, and `summary()` (WASM keeps the 5-method facade).
   - Render directly to in-memory PDF 1.7 bytes via `krilla` (`SerializeSettings { enable_tagging: false, .. }`, pinned `producer`/`creator = "f10"`, `subject -> description`, no wall-clock `creation_date`, conditional `/PageLabels` only when any page overrides default 1-based physical numbering): paint `box` in canonical order (`opacity -> fill -> optional rounded clip [skipping zero-area subtrees] -> child -> pop clip -> stroke -> pop opacity`) with shared `StrokeStyle` dash arrays (`Dashed = [4w, 2w]`, `Dotted = [w, 2w]`, `LineCap::Butt`) and thick `Uniform` stroke outer-fill fallback (`weight >= min(w, h)`); emit 1pt-normalized `KrillaGlyph` advances/offsets (`advance / font_size`, `x_offset / font_size`, `-y_offset / font_size`) using cached `(blob_id, face_index)` fonts and exact per-cluster UTF-8 ranges for copy-paste/search fidelity, hanging-trimmed link underlines clamped to `ShapedLinkSpan`, clip-intersected per-line link annotation rects for wrapped inline links, deduplicated embedded images, subsetted fonts, PDF bookmarks/outline, and internal `#targetId` anchors. `emit_pdf()` strictly refuses hard (`Severity::Error`) diagnostics with `EmitBlocked { error_count: NonZeroUsize }` (permitting advisory `Severity::Warning`) and surfaces emission failures as `PdfEmitFailed`; `emit_debug_pdf()` renders visual X-ray overlays even on failing layouts.

---

## 5. Fixed-Page Spread Model

A `Document` holds an ordered list of top-level `Page` entries (tagged for clean future schema extensibility). Every page is a self-contained visual spread:

- **Per-page geometry:** Each page inherits document defaults or declares its own size/orientation (`16:9` widescreen, `4:5` carousel, `A4`/`Letter` portrait, landscape exhibit spreads, or custom `pt`), optional canvas `fill`, optional printed `pageNumber` string override (e.g., `"A-1"`, `"ii"`), optional PDF `bookmark` title, and optional scoped `theme: ThemeId` override.
- **Mixed-orientation deliverables:** Seamlessly combine spreads in one compiled PDF (e.g., portrait cover + spreads, landscape valuation exhibits, portrait disclaimer page).
- **Strict spatial isolation:** Each page lays out independently with a 1:1 `Page` -> `LaidOutPage` mapping. Fixing a `+14pt` overflow on page 7 is guaranteed not to move a single pixel on any other page.
- **Hard overflow contract:** Content exceeding page or bounded-container limits emits a structured `OVERFLOW` diagnostic with axis and exact `pt` excess—never silent clipping or surprise page breaks. `box.clip` is strictly a paint-time mask (e.g., clipping children to `radius > 0`) and never suppresses `OVERFLOW`; only explicit media cropping (`image` `fit: "cover"`) crops without overflowing.

---

## 6. Core Primitives, Charts, Themes & Presets

### 6.1 Core layer (`f10-core` — domain-agnostic)

Keep the core grammar small, closed, and orthogonal—**1 document/page shell + 5 containers + 6 leaves**—governed by **6 explicit Core Laws** (mirroring `f8`'s axiomatic IR discipline):

1. **Single ownership & zero IR sugar:** `box` solely owns node dimensions (`width`/`height`/`maxWidth`/`aspect`) and visual surfaces (`padding`, `fill`, `stroke`, `radius`, `clip`, `opacity`). Parent slot wrappers solely own placement (`stack`/`row`: `auto | flex(weight)`; `grid`: `0`-based `col`/`row`/`colSpan`/`rowSpan`; `layer`: `align`/`valign`/`inset`). A container's `align`/`valign` **always** aligns its children inside itself—never itself inside its parent. `DocumentSpec` JSON carries strictly canonical representations (e.g., `grid.columns: Track[]`, canonical 4-side `padding`/`stroke`); ergonomic shorthands (`cols: 3`, uniform `padding: 12`, `image(key, { aspect, radius })`, `chart(spec, { height })`, `spacer(...)`, `spring(weight)`) live strictly in outer SDKs.
2. **Mathematical identity defaults:** Every omitted container geometry field defaults strictly to identity (`0pt` padding, `gap`, `colGap`, `rowGap`, `radius`, `inset`, and page margin; no `margin` property anywhere; `None` fill/stroke; `1.0` opacity; `start` alignment). Structured leaves (`list`, `table`) take explicit geometry from fields or `Document.themes`—zero hidden Rust magic numbers and zero core text transforms (`uppercase`, auto-NBSP).
3. **Uniform axis boundedness law:** Every layout call passes `BoxConstraints { width: AxisConstraint, height: AxisConstraint }` where each axis is independently **`Tight(Pt)`** (`min == max`), **`Loose(Pt)`** (`0..=max`), or **`Unbounded`**. Every primitive obeys one static boundedness contract; violations emit one uniform hard diagnostic (`UNBOUNDED_SIZE` recording axis, node kind, and reason in the flat `Diagnostic` contract—continuing error-recovery traversal only to populate `LaidOutDocument` and collect remaining page diagnostics, never silently passing `emit_pdf()`):

   | Boundedness requirement | Primitives |
   | :--- | :--- |
   | **Both axes bounded** | `chart`, `layer` |
   | **Main axis bounded** | `rule`, `stack`/`row` (if any `flex` child or `justify != start`), `grid` (if any `fr` track on that axis), `table` (if any `fr` column on horizontal axis) |
   | **At least one axis bounded** | `image` (derives unbounded axis from decoded natural aspect), `box(aspect)` |
   | **Works unbounded** | `text`, `list`, `box` (explicit or intrinsic), all-`auto` `stack`/`row` (`justify: start`), `pt`/`auto`-only `grid`/`table` |

4. **Slot `stretch` vs. explicit child size:** `align` (horizontal) and `valign` (vertical) standardize on `start | center | end | stretch` across all containers (`text` and `table` align use the strict subset `start | center | end`). `stretch` passes tight constraints **only to unsized axes**: when a child `box` declares an explicit size (`width`/`height`/`aspect`), the parent slot passes loose bounds `0..slot_size` and aligns the resolved `box` inside the slot (emitting `OVERFLOW` if larger).
5. **Closed-form single-pass solving:** Zero fixpoint loops, zero Flexbox shrink negotiation (`row` `auto` = unwrapped `max_w` or `OVERFLOW`), zero 2-pass elastic cross-axis re-solving, and strictly proportional `fr` tracks in both `grid` and `table`.
6. **Explicit resolution lattices:** Lexical complete-theme scoping (`Page.theme ?? Document.defaultTheme`, overridden downward by `box.theme`), strict `table` precedence (`TABLE_FILL_CONFLICT` on colliding explicit `row.fill` vs. `column.fill`), and deterministic adjacent-row border collapse—zero silent winner-picking.

- **Document shell:**
  - `Document`: optional deterministic `metadata` (`title?`, `author?`, `subject?`, `keywords?`, no wall-clock dates), canonical `defaultPageSize` (`{ width, height }` in positive `pt`; named presets/orientations live in outer SDKs), complete `themes: IndexMap<ThemeId, Theme>` map, `defaultTheme: ThemeId`, ordered list of tagged `Page` entries (`{ "type": "page", ... }`).
  - `Page`: full-bleed canvas (`0pt` margin) with optional `id` (non-empty, no `#`/whitespace/control chars), optional canvas `fill` (`Solid` or `LinearGradient`), optional canonical `size` (`{ width, height }` in positive `pt`) override, optional printed `pageNumber` string override (e.g., `"A-1"`, `"ii"`), optional PDF `bookmark` / outline title, optional scoped `theme: ThemeId`, and optional `root` layout node. Page margins, headers, footers, and full-bleed photo+scrim backgrounds compose strictly from the 5 layout containers inside `root`.
- **Layout containers (5):**
  - `box`: optional single child (`child?: Node`) with strictly `border-box` sizing everywhere (`width`/`height` includes `padding` and `stroke`; emitting `OVERFLOW` if `padding + stroke` exceeds an explicit `width`/`height` rather than passing negative inner constraints), canonical 4-side `padding`, `fill` (`Solid` or `LinearGradient`), canonical 4-side `stroke` (drawn strictly inside box bounds with full `0..w` / `0..h` edge segments offset `weight/2` inward so `T`-junctions and 4-way hairline corners meet cleanly without notches; all-`None` `stroke: {}` normalizes to `None`, while Pass 1 rejects combining partial or non-uniform `ColorSpec` per-side `stroke` with `radius > 0`), `radius`, `opacity`, `width`/`height`/`maxWidth`/`aspect` (Pass 1 rejects `width + maxWidth` and `width + height + aspect` via `INVALID_BOX_SIZING`; with `aspect`, one tight/explicit axis derives the other and emits `OVERFLOW` if exceeding parent max, both axes bounded—tight or loose—fits the largest `aspect`-preserving rect inside `(max_w, max_h)` and lets the **parent slot** align the resolved `box`, and both axes unbounded emits `UNBOUNDED_SIZE`), `align`/`valign` (aligning `child` inside `box`), `clip` (paint-time mask only; never suppresses `OVERFLOW`), optional scoped `theme: ThemeId` (activates *before* resolving `box.fill` and `box.stroke`), optional diagnostic `label`. A childless `box` canonically serves as fixed spacer, `flex` spring, `layer` scrim, color block, or accent bar.
  - `stack` (vertical) & `row` (horizontal): strict 1D flow with uniform `gap`, cross-axis alignment (`stack.align` horizontal, `row.valign` vertical: `start | center | end | stretch`), main-axis `justify` (`start | center | end | space-between`), parent-slot child sizing (`FlexItem.size` defaulting to `auto` when omitted, or `flex(weight)`—fixed-size children compose via `box({ width/height })` in `auto` slots with zero redundant `pt` slot variant), and optional diagnostic `label`. In `row`, `auto` children measure strictly at unwrapped intrinsic `max_w` (respecting explicit `\n`, or explicit `width` when wrapped in `box`) and emit horizontal `OVERFLOW` if exceeding available width—zero Flexbox shrink-negotiation (use `flex` for wrapping/fluid slots). Placing `flex` children or non-`start` `justify` on an unbounded main axis emits `UNBOUNDED_SIZE` with zero silent fallback. On an `auto`-height `row` (or `grid` `auto` row) with `valign: stretch`—and symmetrically on an `auto`-width `stack` with `align: stretch`—unsized direct child `box` fills/borders (honoring `box.maxWidth` in `stack`) and direct cross-axis `rule`s stretch to the largest sibling cross extent in one pass, with stretched outer `box`es honoring `box.valign`/`box.align` (`start | center | end`) via an `O(1)` post-measure child offset and zero re-layout (internal vertical `flex`/`chart` inside an `auto`-height row still emits `UNBOUNDED_SIZE`; bound the row height via a `flex`/`fr`/`pt` slot or wrapping `box` when siblings need internal springs/charts).
  - `grid`: 2D track grid with separate canonical column and row track DTOs—`columns: GridColumnTrack[]` (`{ "type": "pt", "value": f32 }` with `>= 0` | `{ "type": "fr", "weight": f32 }` with `> 0`; no `auto` column tracks in v1) and optional `rows: GridRowTrack[]` (`pt { value } | fr { weight } | auto {}`; omitted `rows` -> implicit auto-height rows solved sparsely via `BTreeMap` so large sparse `row` coords never OOM; `fr` tracks on an unbounded axis emit `UNBOUNDED_SIZE` with zero silent fallback to `auto`), `colGap`/`rowGap`, container-only `align`/`valign` (default `start`), `u32` `0`-based slot spans/pinning (all-pinned XOR all-auto and no partial pins enforced in Pass 1 via `INVALID_GRID`; all-auto mode restricts `rowSpan == 1` with row-major wrapping before placement and emits `GRID_OUT_OF_BOUNDS` if exceeding `columns` or explicit `rows`; multi-row spans use all-pinned mode and `rowSpan` may not cross `auto` rows in v1; OOB items recover at `(0, 0)` under parent loose/unbounded bounds), and optional diagnostic `label`. Columns resolve in one algebraic step (`pt` -> `fr`) using edge-quantized `f64` track coordinates (`cell = end - start`) so `gap: 0` adjacent cells touch with zero `f32` seam drift, then rows resolve at concrete column widths (`auto` -> `pt`/`fr`, applying the same single-pass `valign: stretch` rule on `auto` rows as `row`). Consulting interior hairlines compose cleanly in the outer preset via `gap: 0` + continuous single-side-owned per-side `border-box` `box` strokes/padding or explicit `rule`s—zero domain divider logic in core.
  - `layer`: bounded-only Z-stack (requires a bounded parent on both axes, emitting `UNBOUNDED_SIZE` otherwise; every child positions inside the inset parent rect via uniform `align`/`valign: start | center | end | stretch` + `inset`—supporting full-bleed stretch scrims, width-stretched bottom text stacks, and shrink-wrapped corner badges/logos).
- **Leaves (6):**
  - `text`: styled inline runs (`text`, `strong`, `emph`, `sup`, `link` for external `http://`/`https://`/`mailto:` URLs or internal `#targetId` anchors targeting `Page.id` only in v1, inline `span` restricted to inline style axes—never `leading` or `align`, `pageNumber`, `totalPages`, `pageRef` targeting `Page.id`) referencing a named theme text style via `textStyle: TextStyleId` (matching `table` cells and `list`, including OpenType feature flags like `tnum`), optional `color` override, alignment (`start | center | end`), and optional diagnostic `label`. Pass 1 forbids nested `link` inside `link` and nested `sup` inside `sup`.
  - `list`: leaf of structured items (reusing `text`'s `Inline` run grammar + optional nested sub-list `children`) with configurable marker (`disc`, `square`, `dash`, `number`), vertical marker alignment via core's shared `text::cap_height_pt` helper, and explicit hanging indent / sub-indent / item gap.
  - `table`: composable presentation table decoupled from `f8`/Excel mechanics—`columns` (`width: auto | pt | fr`, `align: start | center | end`, optional column `fill`), `0..N` `headers` rows (`colSpan`, optional `align`), and uniform `rows` (`kind: data | section | subtotal | total` with `section` resetting striping, optional row `fill`, and inline-run `cells` supporting `colSpan`, `align`, `valign`, explicit `indent` in `pt`, `fill` including explicit `none` to clear, `color`, `textStyle`; Pass 1 enforces `columns.len() >= 1`, `headers.len() + rows.len() >= 1`, and `sum(colSpan) == columns.len()` on every row). Styling lives in `Theme.tableStyles` (`Option<TableBorder>` slots supporting `solid | dashed | dotted | double` where `None` omits borders and `double` carries an explicit `gap` alongside `weight` so total border thickness `2 * weight + gap` is explicit in both row-height layout and PDF drawing; explicit `cellPadding`/`headerPadding`, `valign`, fills, and named text styles inheriting each `TextStyle`'s explicit `tnum` flag with zero hidden core overrides) under explicit lattices:
    - **Fill precedence:** `cell.fill` (including explicit `none`) > (`explicit row.fill` XOR `explicit column.fill`—Pass 1 emits `TABLE_FILL_CONFLICT` if both are set on an un-overridden single-column cell) > `row.kind` (`section`/`subtotal`/`total` from `tableStyle`) > `stripe` > `base`.
    - **Alignment & `colSpan > 1`:** `colSpan == 1` cells inherit `column.align` (`cell.align > column.align > start`); `colSpan > 1` cells skip the `column` tier entirely (both `column.align` and `column.fill`, defaulting alignment to `start` unless `cell.align` is set).
    - **Typography & `valign`:** `cell` > `row.kind` (`header`/`section`/`subtotal`/`total`/`data` in `tableStyle`) > `tableStyle` base.
    - **Horizontal border collapse:** Adjacent row borders collapse into one drawn rule by strict precedence: `outerRule` (`topRule`/`bottomRule`) > `total` > `subtotal` > `section` > `headerBottom` > `rowRule` (zero double-stacked horizontal borders).
    - **Column width solver (`Pt -> Auto -> Fr`):** `fr` columns inside an unbounded-width parent emit `UNBOUNDED_SIZE`. Computes `parley` `min_w`/`max_w` per column (including cell padding and inter-column borders) and distributes any `colSpan` deficit proportionally across spanned `auto` columns only (never silently widening fixed `pt` columns; spans over only `pt`/`fr` columns wrap across their combined resolved width and emit horizontal `OVERFLOW` if `min_w` exceeds it). Before expanding `auto` columns from `min_w` toward `max_w`, reserves `sum(pt) + fr_min_pool` where `fr_min_pool = (sum_j w_j) * max_j(min_w_j / w_j)` so `auto` columns never starve strictly proportional `fr` tracks under unequal `fr` `min_w`s: tables with no `fr` columns shrink-to-fit `sum(max_w)`; within `sum(min_w) <= avail` where `auto` budget `< sum(auto.max_w)`, expand `auto` columns proportionally to `max_w - min_w`; split remaining width strictly proportionally across `fr` weights `w_j` and emit horizontal `OVERFLOW` if `sum(min_w) > avail` or any column/span resolves narrower than its `min_w`. Framed/rounded tables compose with outer `box`; v1 omits `rowSpan` and nested block containers inside cells (use `grid` for rich block matrices).
  - `image`: raster (`png`, `jpg`, `webp`) or vector (`svg`) referenced by asset key in JSON (`ImageAssets`), with `fit` (`cover`, `contain`, `fill`). When exactly one axis is bounded (`w` or `h`), derives the other symmetrically from decoded natural aspect (emitting `UNBOUNDED_SIZE` if both are unbounded); explicit aspect crops, rounded corners, and opacity compose via a wrapping `box`. Also serves as the vector escape hatch for custom icons, logos, and bespoke diagrams.
  - `chart`: declarative `ChartSpec` (data + preset kind + overlay marks; zero outer title/subtitle/footer chrome or container dimensions) filling its bounded `(w, h)` parent slot or wrapping `box` (emitting `UNBOUNDED_SIZE` if either axis is unbounded).
  - `rule`: explicit `direction: horizontal | vertical` divider (`weight`, `color`, `style: solid | dashed | dotted`) filling its bounded main axis (emitting `UNBOUNDED_SIZE` if unbounded; fixed-length rules wrap in `box`).

### 6.2 Chart engine (`f10_core::charts` — grid-decoupled, `1pt = 1pt`)

Ports the battle-tested `f12` financial chart architecture incrementally into an isolated pure-Rust module inside `f10-core` (avoiding circular Cargo crates while preserving strict internal module boundaries):

- **Zero container/chrome coupling:** Takes strictly `(spec: &ChartSpec, viewport: ChartViewport { width_pt, height_pt }, theme: &ChartTheme, fonts: &dyn FontMeasurer)` with no imports from layout AST or `krilla`. Physical compactness (`isNarrow`, `isShort`, `isCompact`) derives from `Theme.chart` point thresholds—never grid column/row counts. Outer title, subtitle/units, and source/footnotes live outside `ChartSpec` as normal `text` nodes in a `stack` (composed by SDK helpers such as `exhibit(...)`).
- **v1 lean scope (2 presets + 2 marks):** Proves the full engine, Cartesian framing, scales, `FontMeasurer` bridge, `ChartScene` -> `krilla` emitter, and diagnostics before porting the full `f12` catalog:
  - **v1 presets (2):** `timeline-bars` and `multi-scenario-lines`.
  - **v1 marks (2):** `reference-line` and `callout` (with leader-line clearance).
  - **Additive post-v1 catalog:** `stacked-timeline-bars`, `grouped-bars`, `horizontal-bars`, `football-field`, `variance-bridge`, plus `band`, `growth-arrow`, `line-overlay`, `point-marker`, and `scatter`/bubble drop in purely as additive enum variants once the end-to-end TS/WASM workflow is live.
- **Exact metrics & diagnostics:** Uses the core `FontMeasurer` (`parley` with `'tnum' 1` and active font stacks) rather than approximate width lookup tables. Emits `{ scene: ChartScene, diagnostics }`—surfacing `CHART_TOO_SMALL` (checked against the solved inner `plotBox` after axes/legend), unresolved `CHART_LABEL_COLLISION`, and chart `MISSING_GLYPH` (`glyph.id == 0` reported by `FontMeasurer` during Pass 3) directly in `CompiledDocument.diagnostics()`.
- **Backend-neutral vector output (`ChartScene`):** Emits pure vector/text primitives (`Rect`, `Line`, `Path`, `Polygon`, `Circle`, `ClipRect`, `Text` with explicit `anchor: start | middle | end` and `baseline: alphabetic | cap_center | hanging` resolved via core's shared `parley` / `cap_height_pt` metrics) drawn directly into `krilla` PDF (zero SVG round-trip; `ClipRect` clips plot-area data/marks cleanly to `plotBox` while leaving outer axes, legends, and callouts unclipped; `ChartScene::Text` shapes via the exact same `parley` font stack so CJK labels and `MISSING_GLYPH` work identically inside charts), with a thin optional `<svg>` serializer if standalone SVG or browser rendering via `f10-wasm` is needed later.
- **Shared numeric formatting:** Reuses `f10-core`'s `ValueFormatSpec` utility (including accounting parentheses `{:(,.1f}` and sign-before-currency formatting) across charts, tables, and SDK helpers.

### 6.3 Theme & visual surface contract

- **Unified named theme map (`Document.themes` + `defaultTheme`):** Every entry in `Document.themes` is a complete, self-contained `Theme` JSON object (zero hidden defaults in `f10-core`) composed of four uniform open registries plus optional chart styling:
  - `colors: IndexMap<ColorId, Color>` (semantic palette defined by the preset/author, e.g., `bg`, `surface`, `ink`, `primary`, `accent`, `border`, without hardcoding domain color role names in core; `ColorId` keys forbid leading `#` and `Theme.colors` values are strictly `#RRGGBB`/`#RRGGBBAA` hex literals—zero token aliases—so Pass 1 parses node color refs disjointly into `ColorSpec::Token(ColorId) | ColorSpec::Literal(Rgba)`),
  - `fonts: IndexMap<FontRoleId, Vec<String>>` (ordered font stacks per role, e.g., `sans`, `mono`; default preset themes list only bundled Latin families so strict Pass 2 `UNKNOWN_FONT_FAMILY` checks pass without loading optional CJK fonts, while outer SDK helpers such as `withFallbackFonts(...)` append CJK/custom families alongside loading font bytes into `FontSet`),
  - `textStyles: IndexMap<TextStyleId, TextStyle>` (`fontRole`, `size`, `weight`, `italic`, explicit `pt` `leading` so `sup` never perturbs line spacing, `letterSpacing`, `color`, `strongWeight`, `strongColor`, `linkColor`, `linkUnderline`, `tnum`; zero `uppercase` transform in core),
  - `tableStyles: IndexMap<TableStyleId, TableStyle>`,
  - `chart?: ChartTheme` (optional light-/dark-surface-safe chart styling: `series[]`, legend card fill/border, marker halos, forecast zone fill, data-label contrast, compact thresholds—validated present in Pass 1 only when a `chart` renders under that theme, keeping non-chart themes minimal and M3 strictly additive).
  Spacing and radii design scales live strictly in outer TS presets/SDK, keeping core node geometry pure numeric `pt`.
- **Bidirectional scoped theme switching:** Pages and `box` containers switch themes via `theme: ThemeId` referencing any entry in `Document.themes` (e.g., `"dark"`, `"accent"`, or switching a card inside a dark slide back to `defaultTheme`), validated in Pass 1 (`box.theme` activates *before* resolving `box.fill` and `box.stroke`). Outer SDKs provide `extendTheme(base, patch)` so users derive scoped themes ergonomically without partial-merge schemas in Rust or duplicated JSON blobs per slide.
- Real sRGB + RGBA alpha, `Fill::Solid(ColorSpec) | Fill::LinearGradient { start, end, stops }` (normalized `[0, 1] x [0, 1]` box coordinates with `start != end` and `stops.len() >= 2` non-decreasing `ColorSpec` stops in `0.0..=1.0` so gradients adapt cleanly under scoped `theme` switching; natively drawn by `krilla` for photo scrims and cover accents), and native `box` `opacity`.

### 6.4 Zero-framework preset plugins & `f8` adapter (the `f8` guardrail lesson)

Raw primitives alone invite messy layouts (especially from AI agents), while domain-hardcoded cores become rigid dead ends. Because `DocumentSpec` JSON is style- and domain-agnostic, the IR itself serves as the plugin boundary—requiring **zero runtime plugin registry, lifecycle hooks, or custom core AST nodes**:

- **External-consumer preset contract (`BuiltDocument`):** Any first-party or third-party preset is a plain TypeScript package consuming strictly public `f10` SDK exports and shipping up to four plain artifacts: `Theme` JSON(s), pure authoring builders lowering to `Node`/`Page`/`DocumentSpec`, optional pre-compile domain checks returning the core `Diagnostic` shape, and an optional preset-specific agent skill/craft guide.
- **Unified TS/CLI envelope:** TS `compile()` and CLI `f10 check` / `f10 render` accept either a raw `DocumentSpec` or a lightweight `BuiltDocument` (`{ spec: DocumentSpec, assets?: AssetManifest, diagnostics?: readonly Diagnostic[] }`), automatically hydrating preset/deck `ImageAssets` and merging pre-compile preset diagnostics into the TS `CompiledDocument` wrapper so `diagnostics()`, `summary()`, `f10 check`, strict `emitPdf()` (refusing emission on preset hard errors uniformly with core errors), and permissive `emitDebugPdf()` treat preset and core diagnostics identically.
- **v1 reference plugin — `consulting` preset:** Ship `consulting` from day one as an isolated workspace package (`presets/consulting/`, depending strictly on public `f10` exports with zero internal core imports), proving third-party extensibility while porting `f12`'s battle-tested `16:9` and `4:5` consulting design onto primitives:
  - Structured `12x6` slide grids with continuous interior hairlines composed via single-side-owned per-side `box` strokes/padding (`gap: 0`), action headers, `exhibit` chart/table frames, source footers, TOC, hero/cover slides, financial non-breaking and uppercasing text rules, and TS-side bidirectional footnote parity checks emitted via `BuiltDocument.diagnostics`.
  - Canonical preset `Theme` JSON stored once so any future SDK shares identical visual tokens.
  - Pure functions compiling to `DocumentSpec` JSON—users can mix preset pages and custom primitive pages freely in one document.
- **`f8` bridge (thin SDK adapter only):** `f10-core` stays 100% unaware of `f8`. The TypeScript SDK ships an optional, duck-typed adapter (`fromF8Table`, `fromF8Series`) converting `f8` `CompiledModel` outputs into plain `DocumentSpec` `table` and `chart` inputs.

---

## 7. Locked Rust Stack & Workspace Layout

### Locked crates (`f10-core` workspace)

Verified via scratch probe (`parley 0.13` + `krilla 0.8` + `krilla-svg 0.8`: 100% hermetic font loading, `0.0000pt` `tnum` parity on `Instrument Sans`, exact `pdftotext` extraction on rich spans/ligatures/CJK `.ttc`, bit-for-bit identical PDFs, and `1.0 MB` gz no-SVG / `1.7 MB` gz with-SVG release WASM before `wasm-opt`):

| Concern                  | Locked Rust crates                                                                                                                 | Role                                                                                                                                             |
| :----------------------- | :--------------------------------------------------------------------------------------------------------------------------------- | :----------------------------------------------------------------------------------------------------------------------------------------------- |
| **Schema & errors**      | `serde`, `serde_json`, `thiserror`, `indexmap`                                                                                     | Strict JSON parsing (`deny_unknown_fields`), deterministic ordering, structured diagnostics                                                      |
| **Text shaping & fonts** | `parley` (`default-features = false, features = ["std"]`)                                                                          | Hermetic in-memory shaping (`HarfRust`), `calculate_content_widths()`, superscripts, `'tnum' 1`, `\u{00A0}`, CJK `.ttf`/`.otf`/`.ttc`              |
| **Layout math**          | Custom Rust solver (`measure` -> `place`)                                                                                          | Exact top-left `pt` box solving, closed-form `grid`, bounded `layer`, table widths, exact overflow attribution                                   |
| **Charts**               | `f10_core::charts` (internal module)                                                                                               | Grid-decoupled `ChartScene` vector/text emitter (v1: `2` presets, `2` marks, collision diagnostics) using core `FontMeasurer` & `ValueFormatSpec` |
| **Default fonts**        | `f10-fonts` (optional `bundled-fonts` feature in bindings)                                                                         | Curated default Latin pair (`Instrument Sans` + `IBM Plex Mono`, ~800 KB); `f10-core` stays 100% font-free                                       |
| **PDF & SVG emission**   | `krilla` (`default-features = false, features = ["raster-images"]`), optional `krilla-svg` + `usvg` (`svg` feature, on by default) | Pure in-memory PDF (1pt-normalized `KrillaGlyph`, gradients, opacity groups, rounded clips, hermetic SVG `fontdb`, subsetted fonts, images, links, outlines) |
| **TS / Web binding**     | `wasm-bindgen`, `js-sys`                                                                                                           | Thin WASM facade (`5` methods on `CompiledDocument`); JSON string spec + reusable `FontSet` + raw `Uint8Array` `ImageAssets`; optional `bundled-fonts` & `svg`      |

### Workspace layout (v1 TS-first, mirroring `f8`)

```text
<repo>/
├── Cargo.toml                  # Shared Rust workspace config & lints
├── package.json                # Root TypeScript package
├── crates/
│   ├── f10-core/               # Pure in-memory compiler, parley shaper, layout solver, charts module, krilla PDF emitter (0 baked-in fonts)
│   ├── f10-fonts/              # Optional default Latin font bytes (~800 KB; Instrument Sans + IBM Plex Mono)
│   └── f10-wasm/               # Thin WASM bindings (zero filesystem I/O; JSON string + Uint8Array assets; optional bundled-fonts & svg)
├── ts/                         # Core TypeScript SDK: fluent builders, BuiltDocument contract, asset/font loader, f8 adapter, CLI, core agent skill
├── presets/
│   └── consulting/             # Isolated preset plugin package (consumes strictly public `f10` exports: themes, builders, footnote checks, preset skill)
└── docs/
    └── architecture.md
```

### `f10-core` module layout & visibility boundaries

Modules are created on first use by their owning spec (no empty placeholder stubs):

```text
crates/f10-core/src/
├── lib.rs                      # Public facade re-exports
├── geometry.rs                 # S01: Pt, Point, Size, Rect
├── id.rs                       # S01: NodeId, FontBlobId, FontFaceId
├── error.rs                    # S01+: Unified fail-fast F10Error + ErrorCode (Pass 1-2 & Pass 4 emit)
├── diagnostic.rs               # S01: Unified Pass 3 Diagnostic + DiagnosticCode + Severity
├── format.rs                   # S19: ValueFormatSpec (shared by charts & tables)
├── fonts.rs                    # S01: Hermetic FontSet + FontBytes
├── images.rs                   # S10: ImageAssets (raster/EXIF/SVG decoding)
├── spec/                       # S02+: Canonical DocumentSpec AST, Theme, ColorSpec, table specs
├── text/                       # S04: Hermetic parley shaper, FontMeasurer, cap_height_pt
├── charts/                     # S19-S21: Grid-decoupled ChartScene engine
└── compiler/                   # Linear 4-pass pipeline (pub(crate) internals)
    ├── mod.rs                  # compile() orchestrator
    ├── ingest/                 # S02+: Pass 1 JSON ingest, validation & NodeId indexing
    ├── bind/                   # S03+: Pass 2 static pageRef, theme scoping, font/image binding
    ├── layout/                 # S05, S07-S12: Pass 3 BoxConstraints solver, grid, layer, list, table
    ├── emit/                   # S06, S14: Pass 4 krilla PDF emitter + debug X-ray overlay
    └── compiled/               # S06, S13: CompiledDocument facade, to_markdown, summary
```

- **Unidirectional dependencies:** `text/` and `charts/` consume only foundational top-level modules (`geometry`, `id`, `diagnostic`, `format`, `fonts` / `FontMeasurer`, and pure value enums from `spec` such as `TextAlign`) and never import `crate::compiler::*`. Keep `text/` decoupled from `Bound*` IR by accepting borrowed shaping-only runs (`families: &[&str]`, shaping axes, and opaque `run_index` / `link_index` caller tags), with `compiler::layout` adapting `BoundText` and pre-resolving `FontStackId` across the boundary. Inside `compiler/`, passes consume strictly upstream outputs (`ingest` -> `bind` -> `layout` -> `emit` -> `compiled`).
- **Narrow public facade:** `compiler/` internals and `text/` paragraph-shaping IR stay `pub(crate)` so `parley`, `krilla`, and internal `LaidOutDocument` trees never leak across the crate boundary; `lib.rs` re-exports only stable public contracts (`compile`, `CompiledDocument`, `spec`, `fonts`, `images`, `text` [`FontMeasurer`, `TextShaper`, `cap_height_pt`, `TextMeasureStyle`, `MeasuredText`, `MissingGlyph`], `charts`, core types/errors/diagnostics).
- **Flat error contracts:** Keep fail-fast `error.rs` (Pass 1–2 validation/asset errors with 0-based `F10Error::ast_path()` attribution plus Pass 4 emission errors `EmitBlocked` / `PdfEmitFailed` with `ast_path() == None`) and Pass 3 `diagnostic.rs` unified at root rather than per-pass error enums, maintaining a 1:1 `ErrorCode`/`DiagnosticCode` contract with WASM and TypeScript.

---

## 8. Agent-First Closed-Loop Verification (`CompiledDocument`)

Inspired directly by `f8`'s `CompiledModel` inspection API, compiling a document returns a compact in-memory handle before writing bytes to disk:

- **Objective core diagnostics (`compiled.diagnostics()`):** Structured flat 8-field Pass 3 diagnostics (`code`, `severity`, `page`, `pageId`, `nodeId`, `astPath`, `label`, `message`) grounded strictly in exact font/layout geometry—exact 0-based AST paths, container labels, axis, and actionable sizing feedback (`OVERFLOW`: single-point axis + exact `pt` excess, appending `(~N line/lines)` only on vertical `text` overflow; `UNBOUNDED_SIZE`; `GRID_COLLISION`; `GRID_OUT_OF_BOUNDS`; per-node deduplicated `MISSING_GLYPH` `Severity::Error` listing unique `U+XXXX` codepoints truncated after 8; `CHART_TOO_SMALL: plot area 112x34pt below minimum 80x50pt`; `CHART_LABEL_COLLISION`). Structural/hydration failures (`INVALID_BOX_SIZING`, `INVALID_GRID`, `TABLE_FILL_CONFLICT`, `UNKNOWN_FONT_FAMILY`, missing/corrupt `ImageAssets`) abort fail-fast in Pass 1–2 (`Err(F10Error)`). No noisy heuristic contrast or ink-density linters in v1.
- **Compact layout map (`compiled.to_markdown("layout", { pages? })`):** Token-efficient text map of requested pages—user-facing APIs (`to_markdown({ pages })`, `summary()`, diagnostic page headers) consistently use **1-based physical page numbers** (or `PageId` strings) while JSON AST paths remain 0-based (`pages[0]`). Collapses unlabeled single-child structural wrapper `box`es by default while always showing pages, labeled containers `(w x h)`, diagnostic nodes, and content leaves (wrapped line counts, table dims, remaining whitespace slack or overflow excess, chart slot vs. inner `plotBox` dimensions)—so an AI agent verifies 50–80 node primitive pages in milliseconds without OCR or token bloat.
- **Preset-level domain checks (`BuiltDocument`):** Domain-specific semantic checks (such as `consulting` bidirectional footnote parity across inline `sup("(n)")`, chart `(n)` annotations, and source notes) run over typed preset builder inputs *before* lowering to `DocumentSpec` and attach structured entries to `BuiltDocument.diagnostics`—never polluting `f10-core` with domain roles or string-matching `box.label`. The TS `CompiledDocument` wrapper and CLI (`f10 check` / `f10 render`) accept either raw `DocumentSpec` or `BuiltDocument`, hydrate `BuiltDocument.assets` into `ImageAssets`, merge preset diagnostics alongside core layout diagnostics in one pass, and enforce the same strict `emitPdf()` / permissive `emitDebugPdf()` gate on preset hard errors.
- **Visual X-Ray debug mode (`emit_debug_pdf()`):** Explicitly emits a debug PDF drawing faint container boundaries & labels, slack regions, chart `plotBox` bounds, and red overflow excess markers—working even on overflowing documents while keeping production `emit_pdf()` strict.

---

## 9. Deferred Scope & Explicit Non-Goals (v1)

### Deferred (unblocked by architecture, out of v1 scope)

- **Python SDK & PyO3 native bindings (`crates/f10-python`, `python/`):** Deferred until the TypeScript SDK, `DocumentSpec` schema, and presets stabilize. Because `f10-core` is pure Rust over canonical `DocumentSpec` JSON + raw binary `FontSet`/`ImageAssets`, PyO3 (`abi3`, GIL release, `memoryview`/`bytes` buffers) and Python SDK wrappers drop in cleanly without core changes.
- **Remaining `f12` chart presets & marks:** `stacked-timeline-bars`, `grouped-bars`, `horizontal-bars`, `football-field`, `variance-bridge`, plus `band`, `growth-arrow`, `line-overlay`, `point-marker`, full multi-mark obstacle avoidance, and new presets (`scatter`/bubble)—all purely additive once the v1 TS/WASM end-to-end loop is live.
- **Additional presets (`presentation`, `research-report`):** Deferred until `consulting` proves the primitive ergonomics on real deliverables.
- **Automatic multi-page pagination (`FlowSection`):** Omitted intentionally from v1. One-topic-per-page spreads + keeping raw multi-page schedules in `f8` cover core workflows while avoiding fragmentation, widow/orphan backtracking, and `pageRef` fixpoint loops. Tagged top-level page entries and clean `measure`/`place` solver separation keep an additive flowing mode (owning repeating headers/footers) unblocked if ever required later.
- **Read-only React / web viewer (`packages/react`):** Deferred until `DocumentSpec` JSON stabilizes; consumes `DocumentSpec` directly for slide/card spreads and reuses `f10-wasm`'s `ChartScene` engine for charts with no Rust core changes required.
- **Editable `.pptx` output:** Deferred intentionally—OpenXML PresentationML/DrawingML has deep edge-case complexity. Because `CompiledDocument` retains both the validated AST and `NodeId`-linked layout geometry, a future PPTX emitter inside `f10-core` already has access to semantic content and exact `pt` coordinates without bloating v1's layout tree.
- **Pure-Rust raster/SVG preview emitter & PDF/UA tagging:** Optional future additions alongside `krilla` PDF output.
- **Advanced layout upgrades (Phase 2+):** `row` wrapping, `layer` intrinsic base sizing, `grid` `auto` columns, cross-container optical alignment anchors, baseline-grid snapping, and elastic/negotiated density fitting.

### Explicit non-goals (v1)

- External host CLI subprocesses (no Typst, LaTeX, Pandoc, Quarto, LibreOffice, or Chromium/Playwright).
- Host OS / system font discovery inside `f10-core` or `f10-wasm` (including inside `usvg`).
- Full CSS layout semantics (floats, CSS `flex-wrap`, CSS Grid intrinsic column negotiation / spanning across `auto` rows, cyclic percentages, arbitrary z-index positioning).
- Runtime plugin registries, dynamic plugin loaders, lifecycle hook engines, or custom core AST node hooks (presets compose purely over canonical `DocumentSpec` JSON + `BuiltDocument`).
- Heuristic visual linters inside core (contrast over photos/gradients, subjective ink-density rules) and unused semantic AST `role` metadata.
- Automatic newspaper-style multi-column prose balancing on a single page (use explicit `grid` columns in v1).
- Bespoke non-chart diagram primitives (process chevrons, org charts, icons—use vector `SVG` assets via `image`).
- Academic LaTeX math typesetting, complex multi-column magazine footnotes, or BibTeX citations.
- CMYK / spot-color prepress workflows (v1 targets sRGB + RGBA alpha).
- Two-way sync from hand-edited PDFs back to code.

---

## 10. Phased Implementation Roadmap

Decomposed into **25 small, independently specifiable increments (`S01`–`S25`)** grouped under milestones `M1a`–`M4` (TS-first, end-to-end loop before expanding catalogs):

- **Hybrid slicing rule:** `M1a` builds the 4-pass compiler spine **horizontally** (`S01`–`S06`) across pure in-memory seams so each spec stays compact and unit-testable at its pass boundary before PDF emission exists; `M1b`–`M4` then land **vertically** (`S07`–`S25`), one primitive or integration seam per spec, guided by exhaustive Rust `match` checking.
- **Direct unit testability:** No dead stubs or untestable type-only specs—every increment verifies concrete input/output invariants via pass-local unit tests (`cargo test` / `vitest`), even when end-to-end PDF or CLI output is not wired yet.

### M1a — Core 4-Pass Spine (Horizontal, Pass-by-Pass)

| Spec | Title | Scope | Direct verification boundary |
| :--- | :--- | :--- | :--- |
| **S01** | Workspace, Core Types & `FontSet` | Cargo workspace (`f10-core`, `f10-fonts`), core geometry/ID/error/diagnostic types (`Pt`, `Rect`, `NodeId`, `F10Error`, `Diagnostic`), bundled default Latin fonts (`Instrument Sans`, `IBM Plex Mono`), reusable `FontSet` (`Arc<[u8]>` shared blobs, deterministic face registration, variable-font rejection) | Unit tests loading bundled fonts, verifying deterministic face IDs, rejecting corrupt/variable fonts, zero OS font access |
| **S02** | Core AST (v0) & Pass 1 Validator | Canonical `DocumentSpec` AST v0 (zero IR sugar: `Document`, `Page`, open `Theme` registries `colors`/`fonts`/`textStyles`, disjoint `ColorSpec`, `Fill`, `box`/`stack`/`row`/`text`/`rule`), `NodeId`-indexed AST, Pass 1 validation (`deny_unknown_fields`, control-char hygiene, finite numbers, `width + maxWidth`/`aspect` `INVALID_BOX_SIZING`, per-side stroke + `radius > 0`, non-nested `link`/`sup`, external URL `link`s & `pageRef(Page.id)` refs) | `serde_json` + Pass 1 accept/reject unit matrix covering every structural invariant and error code |
| **S03** | Pass 2 Bind & Hydrate (v0) | Static `pageNumber`/`totalPages`/`pageRef(Page.id)` resolution, lexical theme scoping (`Document.defaultTheme` -> `Page.theme` -> `box.theme` activating before `box.fill`/`box.stroke`), fail-fast hermetic font stack binding (`UNKNOWN_FONT_FAMILY`) into `BoundDocument` | Unit tests asserting resolved text tokens, scoped theme resolution, and fail-fast Pass 2 errors |
| **S04** | Hermetic Text Shaper & `FontMeasurer` | Hermetic `parley` (`system_fonts: false`), `calculate_content_widths()` (`min_w`/`max_w`), rich `Inline` runs (`strong`/`emph`/`sup` preserving uniform leading/`link` per-line span tracking/`span`), `'tnum' 1`, `\u{00A0}`/`\u{2060}`, CJK `.ttc`, `MISSING_GLYPH` (`glyph.id == 0`), shared `cap_height_pt(font, size)`, backend-agnostic `FontMeasurer` trait | Shaping unit tests asserting exact advances, `tnum` digit parity, line wrapping, `sup` line-height invariance, `cap_height_pt`, and `MISSING_GLYPH` |
| **S05** | Pass 3 Layout Solver (v0) | `TextWidthConstraint` single-break LTR/RTL alignment + unified `BoxConstraints`/`AxisConstraint` (`measure` -> `place`) producing dense `NodeId`-indexed `LaidOutDocument` for `Page`, `box` (`border-box`, `maxWidth`, `aspect`, `padding + stroke` overflow), `stack`/`row` (`auto`/`flex`, `justify`, Core Law 4 `stretch` vs. explicit `box`, symmetric `O(1)` `auto`-cross `box`/`rule` stretch), `text`, and `rule`; collects `Severity::Error` single-point `OVERFLOW`, `UNBOUNDED_SIZE` (with recovery), and per-node deduplicated `MISSING_GLYPH` | Layout geometry unit tests asserting exact top-left `pt` rects, `content_size`/`inner_rect`, spatial isolation, determinism, and collected Pass 3 diagnostics across pages |
| **S06** | Pass 4 PDF Emitter (v0) & `CompiledDocument` | `krilla` PDF writer (1pt-normalized `KrillaGlyph`, per-cluster UTF-8 ranges, cached `(blob_id, face_index)` fonts, full-edge inward per-side strokes, normalized `LinearGradient`, `opacity`, rounded `clip`, multi-line link rects, deterministic metadata) and `CompiledDocument` (`diagnostics()`, strict `emit_pdf()` gate) | Multi-page mixed-orientation PDF compilation asserting bit-for-bit byte determinism, text/link extraction, and `emit_pdf()` refusal on hard errors |

### M1b — Remaining Layout & Media Primitives (Vertical Slices)

| Spec | Title | Scope | Direct verification boundary |
| :--- | :--- | :--- | :--- |
| **S07** | `grid` Container | Canonical `columns: Track[]` (`pt`/`fr`) + optional `rows: Track[]` (`pt`/`fr`/`auto`), `colGap`/`rowGap`, `0`-based coords, all-pinned XOR all-auto (`rowSpan == 1` in all-auto, `rowSpan` never crossing `auto`), `GRID_COLLISION`, `GRID_OUT_OF_BOUNDS`, single-pass `auto`-row `valign: stretch` (Pass 1–4) | Exact cell rects, collision/OOB/unbounded diagnostics, and deterministic PDF render |
| **S08** | `layer`, PDF Outlines & `#targetId` Anchors | Bounded-only `layer` (`align`/`valign`/`inset`, `UNBOUNDED_SIZE` on unbounded axis), PDF document outline (`Page.bookmark`), and internal `Page.id` `#targetId` link destinations (Pass 1–4) | Layer box positioning, `UNBOUNDED_SIZE` rejection, and PDF outline/anchor verification |
| **S09** | `list` Leaf | Structured nested `list` items reusing `Inline` runs, `disc`/`square`/`dash`/`number` markers, vertical marker alignment via shared `cap_height_pt`, explicit hanging/sub indent & item gap (Pass 1–4) | Marker alignment geometry, nested wrapping/overflow diagnostics, and PDF render |
| **S10** | `ImageAssets` & `image` Leaf | Pass 2 decoding (`PNG`, `JPEG` + EXIF orientation, `WebP`, hermetic `usvg`/`krilla-svg` wired strictly to `FontSet` `fontdb` with `image_href_resolver` disabled), symmetric natural-aspect derivation, `fit` (`cover`/`contain`/`fill`), deterministic AST-order dedup in `krilla` (Pass 1–4) | Missing/corrupt asset fail-fast checks, EXIF dimensions, SVG hermeticity, natural-aspect sizing, and deduplicated PDF output |

### M1c — Tables & Stress Fixtures

| Spec | Title | Scope | Direct verification boundary |
| :--- | :--- | :--- | :--- |
| **S11** | `table` Core Model, Styling Lattices & Solver | Standalone `table` module (zero half-wired AST stubs): table spec/style types (`TableStyle`, `TableBorder` supporting `solid`/`dashed`/`dotted`/`double` with explicit `gap`), `0..N` `colSpan` headers, `data`/`section`/`subtotal`/`total` rows, `sum(colSpan)` & `TABLE_FILL_CONFLICT` validation, fill/align/`colSpan > 1`/typography lattices, adjacent-row horizontal border collapse, closed-form `Pt -> Auto -> Fr` column solver (`fr_min_pool` reservation, strict `colSpan` rules) & row heights | Pure unit tests on validation, resolved cell styles, collapsed horizontal rules, exact column widths/row heights, and `OVERFLOW`/`UNBOUNDED_SIZE`/`TABLE_FILL_CONFLICT` |
| **S12** | `table` Pipeline Wiring, PDF Emission & Stress Fixtures | Wire `Theme.tableStyles` + `Node::Table` across Pass 1–4, `krilla` table emission (fills, collapsed borders including `dashed`/`dotted`/`double`, cell text), plus 2 end-to-end Rust/JSON stress fixtures (`12x6` consulting hairline slide verifying full-edge `T`/4-way corner joins + dark photo/scrim cover) | End-to-end deterministic PDF emission and full-slide layout/geometry verification |

### M1d — Audit Facade & Debug X-Ray

| Spec | Title | Scope | Direct verification boundary |
| :--- | :--- | :--- | :--- |
| **S13** | Audit Facade (`to_markdown`, `summary`) | `CompiledDocument` inspection API (`to_markdown("layout", { pages })` using 1-based physical page numbers / `PageId` filtering and collapsing unlabeled single-child `box`es, `summary()`, consistent diagnostic ordering) | Structural/snapshot assertions on Markdown layout maps, slack/overflow/line counts, and summary output |
| **S14** | Debug X-Ray PDF (`emit_debug_pdf`) | Permissive visual debug PDF overlay drawing faint container bounds, labels, slack regions, and red overflow excess markers even on failing layouts | Failing/overflowing docs emit valid debug PDFs while `emit_pdf()` remains strictly gated |

### M2 — Thin WASM Binding, TypeScript SDK & CLI

| Spec | Title | Scope | Direct verification boundary |
| :--- | :--- | :--- | :--- |
| **S15** | `f10-wasm` Bindings | Thin WASM crate (`5`-method `CompiledDocument`, JSON string spec, reusable `FontSet`, raw `Uint8Array` `ImageAssets`, optional `bundled-fonts` & `svg` features, zero filesystem I/O) | Node smoke tests exercising WASM API directly and verifying byte-level PDF parity with Rust |
| **S16** | TS SDK Pure Builders & `BuiltDocument` | Canonical TS types, fluent authoring builders lowering ergonomic shorthands (`cols: 3`, uniform `padding`, `spacer`, `spring`, `image(..., { aspect, radius })`), `extendTheme`, finite-number pre-check, `BuiltDocument` (`{ spec, assets?, diagnostics? }`) contract | Pure Vitest unit tests asserting canonical `DocumentSpec` JSON output without WASM or disk I/O |
| **S17** | TS Runtime Wrapper & Host Asset/Font Loader | Wires TS SDK to `f10-wasm`, deterministic `dispose()`/`[Symbol.dispose]()` cleanup on `FontSet`/`CompiledDocument`, merges `BuiltDocument.diagnostics` & gates `emitPdf()`, disk font/image loader (`withFallbackFonts`) | Vitest compile/audit/dispose tests on non-chart spreads (covers, TOCs, tables, grids, photo+scrims) |
| **S18** | CLI (`f10 check`, `f10 render`) | CLI entrypoint accepting raw `DocumentSpec` or `BuiltDocument`, exit codes on hard errors, layout Markdown output, `--debug` X-ray PDF emission | End-to-end CLI invocation tests in Node |

### M3 — Chart Engine Core (2 Presets + 2 Marks)

| Spec | Title | Scope | Direct verification boundary |
| :--- | :--- | :--- | :--- |
| **S19** | `ValueFormatSpec`, `ChartScene` & Cartesian Framing | Shared `ValueFormatSpec` (accounting parens `{:(,.1f}`, sign-before-currency), backend-neutral `ChartScene` primitives (`Rect`/`Line`/`Path`/`Polygon`/`Circle`/`ClipRect`/`Text`), Cartesian scales/ticks, `plotBox` solver, compactness thresholds, `CHART_TOO_SMALL` | Pure Rust unit tests on formatted strings, axis ticks, `plotBox` coordinates, and `CHART_TOO_SMALL` diagnostics |
| **S20** | `chart` Pipeline Wiring & `timeline-bars` Preset | `Theme.chart` (Pass 1 presence check when `chart` renders), `Node::Chart` Pass 1–4 wiring, `FontMeasurer` Pass 3 `MISSING_GLYPH`, `ChartScene -> krilla` emission, debug `plotBox` overlay, `to_markdown` chart dims, and `timeline-bars` preset | Rust compile + PDF + diagnostics tests across light/dark themes, `'tnum' 1`, and CJK labels |
| **S21** | `multi-scenario-lines` & Overlay Marks | `multi-scenario-lines` preset + `reference-line` and `callout` marks with leader-line clearance and `CHART_LABEL_COLLISION` diagnostics | Geometry/collision unit tests and deterministic PDF emission |
| **S22** | TS Chart Builders & End-to-End Chart Verification | TS chart builders + `exhibit(...)` composition helper + Vitest/CLI verification (light & dark themes, CJK/`tnum` parity, `emit_debug_pdf()`) | End-to-end TS -> WASM -> PDF and debug X-ray verification |

### M4 — `consulting` Preset Plugin, `f8` Adapter & Agent Skills

| Spec | Title | Scope | Direct verification boundary |
| :--- | :--- | :--- | :--- |
| **S23** | `presets/consulting/` Package | Isolated workspace package consuming strictly public `f10` exports (`16:9` & `4:5` `12x6` grids with continuous single-side-owned per-side box hairlines, canonical theme JSON, action headers, `exhibit` frames, footers, TOC, hero/cover slides, financial non-breaking & uppercasing rules, `BuiltDocument` bidirectional footnote parity checks) | Vitest tests enforcing public-only imports, footnote parity diagnostics, and compiled consulting spreads |
| **S24** | `f8` Thin SDK Adapter | Optional duck-typed TS adapter (`fromF8Table`, `fromF8Series`) converting `f8` `CompiledModel` outputs into plain `DocumentSpec` `table` and `chart` inputs | Unit + compile tests against fixture `f8` outputs |
| **S25** | Agent Skills & Demo Deliverable | Core `f10` agent skill, `consulting` preset agent skill, and end-to-end demo deliverable combining `consulting` + `f8` adapter + charts | Demo compiles cleanly via CLI with zero hard diagnostics and deterministic PDF output |
