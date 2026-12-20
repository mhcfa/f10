# Structured video & narrated briefings (concept)

- Status: Historical pre-design concept & probe log (structured video implemented on `feat/structured-video`; post-implementation refinements—including replacing hardcoded `outerBar`/`safeZone` captions with author-owned `TextFill` `"slot"` (`"fixed"` / `"hug"`) + `"sidecar"` captions and moving `RasterSession` onto `"f10-engine/video"`—are authoritative in `docs/architecture.md` and source)
- Goal: Compile AI-narrated, animated `.mp4` structured explainer videos from the same verified, domain-agnostic `f10` TypeScript ecosystem that already emits `.pdf` and `.pptx`—across arbitrary aspect ratios (`16:9`, `9:16`, `1:1`, `4:5`) and media (typography, charts, diagrams, tables, external SVGs, and raster photos/screenshots).
- Boundary: Keep `f10-core` and `f10-wasm` strictly in-memory, deterministic, and hermetic (zero TTS HTTP, zero filesystem I/O, zero FFmpeg). Ship the video pipeline inside the single `f10-engine` package under an opt-in Node subpath (`f10-engine/video`, zero new runtime npm dependencies, using Node `>=22.18.0` built-ins + user-installed `ffmpeg`). Interactive `.html` is explicitly deferred out of v1.

---

## 1. Motivation & core principle

- Problem with raw AI-to-Remotion / HTML-video: Unconstrained LLM authoring in React/CSS/SVG re-introduces clipped text, colliding chart labels, font drift, and slow render-and-inspect loops, plus temporal drift (voice-over talking past slide cuts or out of sync with reveals).
- Domain scope: Domain-agnostic structured graphic explainers—equity research briefings, technical/architecture walkthroughs (`diagram` step-throughs), product & UI walkthroughs (screenshots + callouts), short-form vertical data stories (`9:16` Shorts/Reels/WeChat Channels), social cards (`1:1`/`4:5`), onboarding/training modules, and multilingual localized variants (swapping copy + TTS voice across Latin, CJK, and Arabic RTL). Roughly 95% of motion in these formats is choreographed reveals, highlights, subtle image pan/zoom, and scene transitions synced to narration.
- Source sharing vs. visual density: Share structured data, themes, and `f10` TypeScript component builders across all outputs. Reuse the exact `Page` layout directly when aspect ratio and information density match (e.g., `16:9` deck -> `16:9` narrated briefing); author a video-tailored `Page` layout (larger type, fewer simultaneous numbers, caption safe zone) when adapting dense print tearsheets or vertical `9:16` / `1:1` formats.
- Aspect ratios & media: Inherits `f10`'s arbitrary `PageSizeSpec` canvas sizes (`16:9`, `9:16`, `1:1`, `4:5`, custom) and full asset support (`PNG`, `JPEG` + EXIF `1..=8`, `WebP` photos/screenshots with `fit: "cover" | "contain"`, external vector `SVG`/`SVGZ` artwork, `layer` overlays, native `diagram` schematics, tables, and all 17 chart presets).
- Core principle — two orthogonal compilers:
  - Spatial (`f10-core`, existing): Measure real fonts/tables/charts -> place fixed-aspect spreads -> audit (`f10 check`) -> emit deterministic PDF/PPTX or in-memory RGBA frames.
  - Temporal (`f10-engine/video`, proposed): Synthesize & measure voice-over clips first -> bind visual beats to exact audio durations -> audit timeline (`f10 video check`) -> evaluate deterministic `stateAt(t)` frames -> mux `.mp4`.
- Resting-state guarantee & scene-entry rule:
  - `f10 check` proves the final resting composition (`p = 1.0`) of every fixed-aspect page has zero overflows, missing glyphs, or chart label collisions. Animating elements into or spotlighting within that composition guarantees layout integrity across every video frame.
  - Deterministic scene-entry visibility (`t = sceneStart`): elements targeted by an *entrance* effect (`reveal`, `popIn`, `wipe`, `typewriter`, `growBars`, `stepBridge`, `drawLine`, `drawConnector`, `revealRows`) start hidden (`opacity: 0`) until their beat fires; elements targeted only by *attention* or *media* effects (`highlight`, `emphasisBox`, `focusRow`, `pulse`, `kenBurns`) or untargeted elements start visible at `t = sceneStart`.
  - Verification without `.html` preview: `f10 check` + PDF proves spatial layout, `f10 video check` proves target/pacing integrity, and a fast `--draft` `.mp4` render verifies motion and narration directly.

---

## 2. End-to-end architecture

```mermaid
flowchart LR
    Src["Authoring (TS): slides.ts (DocumentSpec) + storyboard.ts (beats)"]
    P1["1. Spatial compile (f10-core / f10-wasm): Pass 1-3 verify + tagged layout"]
    P2["2. Voice-over (f10-engine/video): TTS fetch + content-hash WAV cache"]
    P3["3. Timeline solver (pure TS): audio-driven CFR schedule + audit + stateAt(t)"]
    PDF["Static outputs: PDF / PPTX"]
    MP4["4. Video export (primary): WASM worker_threads tiny-skia raster + FFmpeg -> MP4"]
    SVG["Deferred branch: emit_svg / interactive HTML (same TS source)"]

    Src --> P1
    Src --> P2
    P1 --> PDF
    P1 --> P3
    P2 --> P3
    P3 --> MP4
    P1 -.-> SVG
    P3 -.-> SVG
```

| Stage | Owner | Input -> Output | Verification / failure mode |
| :--- | :--- | :--- | :--- |
| **1. Spatial compile** | `f10-core` / `f10-wasm` (Pass 1–3) | `DocumentSpec` + assets -> verified `CompiledDocument` (with page-unique node IDs & semantic tags) | Existing Pass 1–3 checks (`OVERFLOW`, `CHART_LABEL_COLLISION`, `MISSING_GLYPH`, etc.) + Pass 1 unique `NodeSpec.id` validation |
| **2. Voice synthesis** | `f10-engine/video` (Node `fetch` + `node:crypto`) | Beat scripts + pronunciation map -> cached `.wav` clips + exact `durationSec` | Content-hash disk cache; TTS network/quota errors fail fast outside `f10-core` |
| **3. Timeline solve & audit** | `f10-engine/video` (pure TS) | Validated target inventory + beat specs + audio durations -> resolved CFR schedule + timestamped audit + pure `stateAt(t)` evaluator | Temporal `check`: unknown `pageId` or target selector, conflicting entrance/visibility states, empty scene, pacing/WPM warnings, duration budget |
| **4. Raster & mux** | `f10-wasm` (`tiny-skia`) + Node `worker_threads` + `ffmpeg` | `CompiledDocument` + per-frame `FrameState` + master `narration.wav` -> H.264/AAC `.mp4` (+ optional `.srt`/`.vtt`) | Deterministic virtual-clock CFR stepping (`t = frame / fps`), static-hold buffer duplication, zero Chromium / real-time screen capture |

- **Minimal two-hook boundary:** Spatial authoring and video choreography couple through only two join keys—zero hardcoded timestamps in authored source:
  1. Spatial hook (`f10-core` <-> storyboard): `pageId` + page-unique `NodeSpec.id` + typed structured sub-target selectors (e.g., chart bar/series/step/slice/stage/mark, table row/column, diagram connector/label).
  2. Temporal hook (TTS <-> `stateAt(t)`): build-time resolved `[startSec, endSec]` per beat snapped to integer CFR frame ticks.
- **Future HTML/SVG remains unblocked:** Because TS authoring (`slides.ts` + `storyboard.ts`), Pass 1–3 semantic tagging, TTS caching, and `stateAt(t)` are shared upstream, adding an `emit_svg` emitter or interactive `.html` player later is strictly a new Stage 4 branch.

---

## 3. Layer 1: Spatial & raster foundation (`f10-core` + `f10-wasm` delta)

Minimal additions to `f10-core` and `f10-wasm` that preserve every invariant in `docs/architecture.md` (hermetic, deterministic, zero I/O, narrow crate facade) and also unlock standalone PNG frame/snapshot rendering:

- **Why direct `tiny-skia` rasterization instead of SVG XML + `usvg` round-tripping:**
  - In pinned `usvg 0.47` (`Cargo.toml`), `usvg::Tree` / `Group` / `Path` are read-only/immutable (`pub(crate)` fields, precomputed `abs_transform` and bounding boxes) and `usvg` strips all `data-*` attributes (keeping only document-unique XML `id`, which also breaks linking sibling clipped shapes and unclipped labels).
  - `CompiledDocument` in `f10-core` *already* holds solved `LaidOutDocument` geometry, `ShapedGlyphRun` glyph IDs + variable-font coordinates (`crates/f10-core/src/text/mod.rs`), backend-neutral `ChartScene` primitives, raw raster image bytes, and already-parsed `Arc<usvg::Tree>` for external SVG `image` assets (`crates/f10-core/src/images/mod.rs`).
  - `f10-wasm` *already* compiles `tiny-skia`, `resvg`, `usvg`, `parley`, and `skrifa` to `wasm32` (`crates/f10-wasm/Cargo.toml`). Driving `tiny-skia` directly from `CompiledDocument` adds **zero new Rust crates**, eliminates XML serialization/re-parsing and base64 raster churn, and renders exact `parley`/`skrifa` glyph outlines straight into `tiny_skia::Path`.
- **Dedicated page-unique node identity:**
  - Reuse `PageSpec.id` and add an optional page-unique `id` field on `NodeSpec` (validated in Pass 1 like `PageSpec.id`). Do not overload non-unique diagnostic `label` or `box`-only `diagram`-scoped `anchor` (`crates/f10-core/src/spec/node.rs`).
- **Layer-preserving semantic tagging on `ChartScene`, `table`, and `diagram`:**
  - Extend `ChartPrimitive` (`crates/f10-core/src/charts/scene.rs`) with transparent semantic tags/groups carrying:
    - **Role (`chrome` vs. `data`):** Separate chart chrome (`axes`, `grid`, `legend`) from data targets so `highlight` dims sibling data elements without washing out axes, ticks, or legend framing.
    - **Part (`shape` vs. `label`) & geometry anchors:** Because `CartesianPlotContext` (`crates/f10-core/src/charts/cartesian/mod.rs`) intentionally splits `clipped_primitives` (plot-clipped bar/line geometry) from `unclipped_primitives` (relocated value labels and overlay marks painted afterward), preserve exact PDF/PPTX paint order and link clipped shapes with their unclipped labels via shared semantic target keys. Attach solved geometry anchors (e.g., value-axis baseline `y0`, connector/line path lengths) so baseline-anchored growth and stroke reveals use exact compiler-solved coordinates.
  - Tag `table` rows/columns, `list` items, and `diagram` connectors (`edge`/`bus`) + connector labels uniformly.
- **Pure in-memory Pass 4 frame rasterizer (`RasterSession`, default-on `raster` feature):**
  - Renders single frames (`render_frame`, `render_png`) and cross-page transitions (`render_transition` for `fade`/`slide` compositing two scratch page `Pixmap`s inside Rust via SIMD128 `draw_pixmap`, avoiding 2× 8.3 MB WASM↔JS buffer copies and keeping `outerBar` captions stationary while the inner slide viewport transitions) at a requested pixel size `(widthPx, heightPx)` with per-frame `FrameState` overrides (target -> opacity, affine transform, clip rect, stroke-dash reveal progress, text glyph-range cutoff, overlay callout box) plus optional hermetic caption overlay (`parley` + `FontSet` + `skrifa`).
  - **Opaque canvas & `EMIT_BLOCKED` parity:** Always initialize the output `Pixmap` opaque (`Page.fill` composited over `#FFFFFF`, matching `emit_pdf`), guaranteeing `alpha == 255` everywhere so `tiny-skia` premultiplied RGBA equals straight FFmpeg `rgba` with zero conversion pass. `CompiledDocument::raster_session()` enforces the same Pass 3 `Error`-severity diagnostic gate (`F10Error::EmitBlocked` with `EmitTarget::Raster`) as `emit_pdf()` and `emit_pptx()`—no `force` bypass flag.
  - **Typography & hinting:** Extract glyph outlines via `skrifa` using `Target::Smooth { mode: SmoothMode::Light, symmetric_rendering: true, preserve_linear_metrics: true }` + rounded baseline Y at rest (preserving exact `parley` horizontal advances across Latin variable `.ttf`, CJK variable `.ttf`, CJK static CFF `.otf`, and Arabic RTL joined scripts); skip baseline Y rounding during fractional vertical motion or scale to prevent 1px jitter.
  - **Paint parity with `emit_pdf`:** `linearGradient` fills, rounded `box.radius` + `box.clip`, per-side `box.stroke`, isolated group `opacity` via **tight-bbox offscreen `Pixmap`s** (never full-canvas 1080p allocations), dashed/dotted strokes, raster `PNG`/`JPEG` (EXIF `1..=8`)/`WebP` decoded once per session (`BoundImageAsset` raw bytes shared beyond `pptx`/`test`; `FilterQuality::Bilinear` for `kenBurns`), and external SVG `image` leaves rendered via `resvg::render` from the already-parsed `Arc<usvg::Tree>`.
  - Expose a clean target-inventory inspection method on `CompiledDocument` (list of valid `pageId`s, `NodeSpec.id`s, and semantic sub-targets per page) so Stage 3 temporal `check` validates selectors without parsing pixels or touching internal IR.
  - Expose a narrow stateful `f10-wasm` raster session handle returning raw RGBA bytes (reusing compiled state, pre-shaped `ChartText` runs, decoded raster `Pixmap`s, `skrifa` glyph outline `Path` caches, and scratch/offscreen `Pixmap` buffers across frames) without leaking `LaidOutDocument`, `parley`, or `krilla` through `f10-core`'s public crate facade.

---

## 4. Layer 2: Storyboard, TTS & packaging (`f10-engine/video`)

### Package & dependency boundary

- **Single npm package (`f10-engine`):** Keep video in this repository under a dedicated subpath export `"f10-engine/video"` alongside `"."` (browser-safe core) and `"./node"` (`package.json`), plus CLI subcommands (`f10 video check`, `f10 video render`).
  - **Zero new runtime npm dependencies:** Rely strictly on Node `>=22.18.0` built-ins (`fetch`, `node:crypto`, `node:worker_threads`, `node:child_process`, `node:util` `parseArgs`) plus user-installed `ffmpeg` on `PATH`.
  - **One WASM binary, zero version lockstep:** Shares `dist/wasm/f10_wasm_bg.wasm` (already `~9.1 MiB` with `tiny-skia`/`resvg`/`parley`/`skrifa`), one `f10` CLI, and one packaged agent skill (`f10 agent init` / `f10 guide`).
  - **Unidirectional internal separation:** Isolate pure storyboard/timeline/audit logic under `ts/src/video/` and Node-only TTS/cache/worker-pool/FFmpeg code under `ts/src/node/video/`. Root `"f10-engine"` stays 100% browser-safe with zero `node:*` imports. If video ever grows heavy dependencies (bundled `ffmpeg-static`, ONNX local TTS, provider SDKs, or per-OS native Rust binaries), this clean boundary lets it extract into a standalone package later.

### Audio-first beat authoring model

- **Rule:** Never hardcode second-based animation offsets in authored source; TTS cadence varies across numbers, acronyms, and voices. Editing any sentence automatically shifts every downstream beat, caption, and scene cut at build time.
- **Typed structured target selectors (not string heuristics):** Category, series, and stage names can contain spaces, colons, punctuation, Unicode/CJK, or repeat across grouped/stacked series. Represent targets as canonical structured objects (with concise TS builder helpers) rather than parsing `#bar:Q4` strings—matching `f10`'s "invalid states unrepresentable" invariant.
- **Structure:** Each `scene` binds one `Page.id` (with optional per-scene `captions.mode` override and `transition`) to an ordered list of `beats` (typically one sentence or clause = one visual beat carrying zero, one, or multiple concurrent `actions: Action[]`). Audio duration of each beat plus explicit `pauseAfter` gaps determines the exact scene timeline.
- **Illustrative authoring shape:**

```ts
import { barTarget, markTarget, nodeTarget, storyboard } from "f10-engine/video";

export default storyboard({
  voice: { provider: "gemini", model: "gemini-3.8-flash-tts", voiceId: "Kore", speed: 1.0 },
  pronunciations: {
    YoY: "year over year",
    CAGR: "compound annual growth rate",
    bps: "basis points",
    FY26E: "fiscal twenty-six estimate",
  },
  captions: { mode: "outerBar" },
  scenes: [
    {
      pageId: "revenue-bridge",
      transition: "fade",
      beats: [
        {
          caption: "Revenue scaled across five consecutive years to $4.2B in FY26E.",
          actions: [{ target: nodeTarget("rev-chart"), effect: "growBars" }],
        },
        {
          caption: "That represents a 24% five-year CAGR.",
          actions: [
            {
              target: markTarget("rev-chart", { kind: "growthArrow", index: 0 }),
              effect: "drawLine",
            },
          ],
        },
        {
          caption: "Enterprise drove 80% of the Q4 beat, lifting gross margin +180 bps to 68%.",
          actions: [
            {
              target: barTarget("rev-chart", { category: "Q4", series: "Enterprise" }),
              effect: "highlight",
            },
            { target: nodeTarget("kpi-takeaway"), effect: "typewriter" },
          ],
          pauseAfter: 0.6,
        },
      ],
    },
  ],
});
```

### Closed editorial motion vocabulary

Small, composable action set suited for LLM authoring (no raw keyframes or interpolation math):
- **Entrance (persistent; start hidden at `t = sceneStart`):** `reveal` (fade / directional slide), `popIn` (snappy spring/overshoot scale + fade for cards, pills, and icons), `wipe` (directional `clipRect` sweep for highlighter bars, cards, or masked reveals), `typewriter` (progressive character, word, or line reveal over pre-shaped `text` glyphs with optional cursor), `growBars` (baseline-anchored vertical/horizontal bar scale, staggered across all bars or scoped to a single bar/series), `stepBridge` (sequential waterfall steps), `drawLine` / `drawConnector` (progressive path draw for series lines, chart marks such as `growthArrow` CAGR brackets, `lineOverlay`, and `referenceLine`, `rule` leaves, and `diagram` connectors), `revealRows` (staggered table/list rows). Targets remain at resting state (`p = 1.0`) after their entrance completes; at most one entrance per target per scene.
- **Attention (beat-scoped by default; start visible unless introduced earlier):** `highlight` (spotlight target while dimming sibling `data` groups/bars/rows, keeping `chrome` axes/grid/legend crisp), `emphasisBox` (accent outline/pulse over charts, diagrams, or UI screenshots), `focusRow` (table row spotlight), `pulse` (brief in-place scale/tilt nudge on a badge, card, or SVG icon). Attention actions accept `until: "nextBeat" | "sceneEnd"` (default `"nextBeat"`): they ramp in at beat start, smoothly release (`~0.25s`) when the next beat begins—or cross-fade directly into the next spotlight target on consecutive `highlight`/`focusRow` beats without flashing back to un-dimmed rest—and release cleanly before scene exit.
- **Continuous media (scene-scoped by default):** `kenBurns` (subtle pan/zoom within clipped `image` bounds for hero photography) spans smoothly from its beat start through `sceneEnd` so photography never halts abruptly mid-scene.
- **Scene transitions:** `cut` (`0s`), `fade` / `slide` (`default 0.35s`, consuming the trailing portion of the outgoing scene's final `pauseAfter` so transitions do not inflate runtime; requires `finalPause >= transitionDuration`, satisfied by the `0.6s` scene-end default). During the transition, the outgoing page holds its resting end state and the incoming page holds its scene-entry state (`t = sceneStart`). *(Deferred post-v1: cross-page ID-matched `morph`.)*
- **Editorial polish & pacing:** Rapid clause-level beats (`~1.5–4s`) with pinned header/footer chrome across `cut` transitions produce energetic explainer pacing; discrete SVG/card state changes (e.g., locked -> unlocked icon) compose cleanly across consecutive beats or scenes without custom animation code.

### Codified voice-over mechanics

- **Provider abstraction (`synthesize(text, voice) -> { wav, durationSec }`):**

| Category | Representative engines | Trade-offs |
| :--- | :--- | :--- |
| **Cloud TTS APIs** | Gemini TTS (`gemini-3.8-flash-tts` / `gemini-3.8-flash-lite-tts`), ElevenLabs, OpenAI TTS, Cartesia, MiniMax/ByteDance (CJK) | Easiest setup (built-in Node `fetch` + API key, zero SDK deps), highest polish; sends draft script text to third-party API |
| **Local / offline HTTP TTS** | Kokoro-82M, Piper, CosyVoice / Fish Speech (via local OpenAI-compatible HTTP endpoint) | `$0` per render, offline, keeps confidential/pre-publication research on-device; requires user-run local server |
| **Human voice (optional)** | Pre-recorded per-beat `.wav` files (or recorded track + alignment) | Authentic executive/analyst voice; manual re-recording on script changes |

- **Content-hash cache (essential):** Cache `.wav` + duration metadata under `.f10-cache/tts/` keyed by `sha256(provider, voiceId, model, speed, stylePrompt?, normalizedSpokenText, contextHash?)`. Layout, palette, chart styling, or timing edits reuse cached audio at `$0` TTS cost; only edited sentences re-synthesize. Exact duration reads directly from the `.wav` header (`dataBytes / byteRate`), making caching mandatory for timeline determinism even on providers with `seed` support.
- **Caption vs. spoken separation:** Expand domain shorthand, acronyms, tickers, and units (`YoY`, `bps`, `FY26E`, `API`, `k8s`, currency symbols) via a pronunciation dictionary or explicit per-beat `say` override while keeping concise notation in captions.
- **Pacing, leveling & prosody continuity:** Trim unpredictable leading/trailing silence from raw TTS clips (preserving natural onset breaths via a conservative threshold + safety pads and micro-fades) and apply capped per-beat RMS leveling before inserting deterministic `pauseAfter` pads (`~0.35s` between beats, `~0.6s` before scene cuts) and mastering to `-16 LUFS`. Post-trim `.wav` duration serves as the single duration source of truth across `f10 video check` and `f10 video render`, keeping `f10 video check` FFmpeg-free (2-pass `loudnorm` introduces `0.000 ms` duration drift). Support provider-native continuity mechanisms where offered (`speechMetadata.style` on Gemini TTS; optional `previous_text` / `next_text` on ElevenLabs, with explicit neighbor cache invalidation). *(Deferred post-v1: optional single-pass scene synthesis + forced alignment for ultra-natural inter-sentence breaths and prosodic arcs.)*
- **Audio mastering & fixed-canvas safe-area captions:** Concatenate beat `.wav` clips + deterministic silence pads into one master `narration.wav` and normalize loudness to `-16 LUFS` (standard for Slack/YouTube/LinkedIn). *(Deferred post-v1: optional ducked background music and beat-synced SFX stingers such as `pop`/`click`/`whoosh`.)* Never blindly burn captions over packed `f10` pages or alter standard output video aspect ratios (`1920x1080`, `1080x1920`, `1080x1080`); require an explicit caption mode (document default with optional per-scene override):
  - `sidecar`: emit `.srt` / `.vtt` only (zero frame occlusion).
  - `safeZone`: render burned-in captions inside an author-reserved safe zone on video-tailored pages (default for vertical `9:16` to stay clear of Shorts/Reels platform UI).
  - `outerBar`: reserve a fixed bottom caption band (`~10%` height, `112px` at 1080p) *inside* the standard fixed target canvas (`1920×1080`, `1080×1080`, etc.) and compose the `f10` page into the remaining inner viewport via uniform `contain` scaling centered horizontally, filling any left/right mattes with the page's resolved background (`Page.fill` over `#FFFFFF`—seamless on solid-background slides). For full-bleed photography or zero-matte edge-to-edge pages, either author the video-tailored `Page` at the inner viewport aspect ratio (e.g., `960×484pt` for `16:9` + `outerBar`) or override that scene's caption mode to `safeZone` / `sidecar`.
  - **Hermetic caption typography:** Shape burned-in caption text inside `f10-core` strictly from the document's loaded `FontSet` (`system_fonts: false`, `parley` + `skrifa` -> `tiny-skia`) rather than FFmpeg `libass`/system fonts, resolving `captions.style` from an explicit font family/style (defaulting to `defaultTheme`'s body font family; CJK/Arabic captions must reference a loaded font covering those scripts).

### Engagement repo layout & workflow

Example project consuming `f10-engine` + cloud/local TTS:

```text
alphabet-equity-research/
├── .env                       # GEMINI_API_KEY / ELEVENLABS_API_KEY / OPENAI_API_KEY (gitignored)
├── .f10-cache/tts/            # Content-hashed WAVs + durations (gitignored)
├── data/alphabet-model.json   # Structured numbers (e.g., exported from f8)
├── slides.ts                  # Single-source f10 document (audited via `f10 check`)
├── storyboard.ts              # Declarative beats + structured targets (zero timestamps)
└── out/
    ├── alphabet-deck.pdf      # Leave-behind PDF (`f10 render`)
    ├── alphabet-deck.pptx     # Editable PowerPoint (`f10 render`)
    └── alphabet-brief.mp4     # Narrated video (`f10 video render`)
```

### Temporal audit (`f10 video check`)

Mirrors `f10 check --format layout` before rendering:
- **Timestamped schedule output:** Emits a token-efficient text/JSON timeline (`00:00.0–00:04.2 [revenue-bridge / rev-chart: growBars] "Revenue grew..."`) plus total runtime and active-vs-static frame counts so AI agents and humans verify pacing and coverage in milliseconds without rendering video.
- **Hard errors:** unknown `pageId`, unknown or ambiguous node / structured sub-target selector (checked against `CompiledDocument`'s target inventory), duplicate entrance on the same target within a scene, invalid beat/transition parameters (`finalPause < transitionDuration`, odd `widthPx`/`heightPx`), `MISSING_GLYPH` in burned-in captions against the loaded `FontSet`, missing TTS audio when running `--offline`.
- **Advisory warnings:** unreferenced addressable targets, burned-in caption wrapping past 2 lines / box overflow, excessive speech pace (WPM), overly long single-beat static holds, total runtime exceeding target budget.

---

## 5. Animation mechanics & `FrameState` contract

### Deterministic progress & visibility model

- **Concurrent actions & lifecycle classes:** Each beat evaluates zero, one, or multiple concurrent `actions: Action[]` against integer frame tick `t = frame / fps`:
  - **Entrance** (`u = clamp((t - tStart) / duration, 0, 1)`, `p = ease(u)`): hidden (`p = 0.0`) from `t = sceneStart` until `tStart`, then persistent at resting state (`p = 1.0`) through `sceneEnd`.
  - **Attention** (`highlight`, `emphasisBox`, `focusRow`, `pulse`): starts at resting state (`p = 1.0`) unless introduced by an earlier entrance; ramps in at `tStart` and defaults to `until: "nextBeat"` (releasing over `~0.25s` at the next beat—or cross-fading directly to the next spotlight target on consecutive `highlight`/`focusRow` beats—and releasing before scene exit), with explicit `until: "sceneEnd"` opt-in.
  - **Continuous media** (`kenBurns`): defaults to scene-scoped (`tStart` through `sceneEnd`) so motion stays continuous across downstream beats.
- **Resting-state invariant (`p = 1.0`):** Every evaluated paint override reduces to identity, matching the verified `f10` resting layout pixel-for-pixel.
- **Cross-page transitions (`render_transition`):** `fade` and `slide` composite the outgoing page (at resting end state) and incoming page (at `t = sceneStart` entry state) inside Rust `RasterSession` over the trailing `transitionDuration` of the outgoing scene's final `pauseAfter`, keeping `outerBar` chrome stationary.
- **Pure determinism:** `stateAt(t)` produces a serializable `FrameState` directly from integer frame index—zero real-time clocks, zero stateful frame-to-frame accumulators.

### Core `tiny-skia` paint primitives (v1)

1. **Isolated group `opacity` + affine `transform` (`translate` / `scale` / `rotate`):**
   - `reveal`: `opacity: p`, directional `translate` into the solved resting slot.
   - `popIn`: `opacity: min(1, u * 3)`, center-anchored `scale` using an overshoot spring curve (`~0.85 -> 1.04 -> 1.0`).
   - `pulse`: transient center-anchored `scale` or subtle tilt (`rotate`) returning strictly to identity at rest (`p = 1.0`).
   - `highlight`: target stays at `opacity: 1.0`; sibling `data` groups interpolate `1.0 -> 0.25` via isolated group layers (preventing overlapping sub-shapes from bleeding through each other), while `chrome` (`axes`, `grid`, `legend`) stays at `1.0`.
   - Staggering: offset child `i` by `delay = i * staggerSec` (`0.05s–0.08s`) across bars, table rows, list items, or diagram steps.
2. **Baseline-anchored `scale` & `clipRect` wipes:**
   - Baseline bar growth (`growBars`, `stepBridge`): anchor scale at `f10`'s solved axis baseline `y0` via `translate(0, y0) * scale(1, p) * translate(0, -y0)` so positive bars grow upward and negative bars grow downward; apply scale only to `part = Shape` (inside the existing `plotBox` clip) and fade `part = Label` (in the unclipped label layer) over `p in [0.6, 1.0]` to avoid font distortion.
   - `clipRect` wipes (`wipe`): intersect the plot/slot clip with an expanding rect (`0 -> width * p` or directional) for stacked areas, horizontal bars, Sankey ribbons, and highlighter-sweep `box` layers without distorting curves or text.
   - `kenBurns`: smoothly interpolate `scale(1.0 -> 1.06)` + subtle pan inside the image slot's existing clip bounds.
3. **Progressive path-length stroke reveal:**
   - Solid strokes (`multiScenarioLines`, `growthArrow` brackets, `lineOverlay` curves, `rule` leaves, `diagram` connectors): geometric arc-length `Path` truncation (`LineTo` lerp + adaptive Gauss-Legendre / De Casteljau subdivision for `QuadTo`/`CubicTo`, returning exact `(tip, tangent)`), with `Sequential` (null-gapped lines, gap-broken marks) and `PerSubpath` (`diagram` `bus` branch fan-out) modes; fade/pop arrowheads, point markers, CAGR pills, and connector labels in at `p in [0.85, 1.0]` (or track the tip directly).
   - Dashed/dotted strokes (`referenceLine`, `categoryLine`, dashed `lineOverlay` / `diagram` connectors): **pre-dash** via `Path::dash()` once on the untouched resting path (cacheable per path) and truncate the resulting dash subpaths geometrically—eliminating both offscreen alpha masks AND cubic-Bézier dash-phase drift (`0 px` diff across `p = 0.50..1.00`, verified in Probe 4).
4. **Progressive glyph-range text reveal (`typewriter`):**
   - `ShapedParagraph` (`crates/f10-core/src/text/mod.rs`) already retains every `ShapedLine`, `ShapedGlyphRun`, and `ShapedGlyph` with its logical UTF-8 `text_range`.
   - Because `glyphs` are stored in **visual** left-to-right order (`text/shaper.rs`), filter strictly by logical `glyph.text_range.start < cutoff` (snapped to cluster boundaries), **always advance `cur_x += glyph.x_advance` even for unrevealed glyphs** (so RTL/BiDi revealed glyphs stay pinned at exact resting X positions), clip underlines to revealed glyph spans, and place the optional blinking cursor at the active cluster's leading edge (right for LTR, left for RTL)—zero re-shaping or wrap/kerning reflow across Latin, CJK, and Arabic RTL.

### Layer-preserving tagged scene & `FrameState` shape (conceptual)

`f10-core` keeps `clipped_primitives` and `unclipped_primitives` (`crates/f10-core/src/charts/cartesian/mod.rs`) in their exact PDF/PPTX paint order and evaluates per-target overrides at paint time without serializing XML:

```text
ChartScene ("rev-chart")
├── Tagged(role: Chrome, target: Grid)       -> gridlines (untouched by data `highlight`)
├── Tagged(role: Chrome, target: Axes)       -> spines, ticks, axis labels
├── ClipRect(plot_box)
│   └── Tagged(role: Data, target: Bar { category: "Q4", series: "Enterprise" },
│              part: Shape, baseline_y: 410.5)
│       └── Rect(520, 180, 44, 230.5)        <- receives scaleY(p) anchored at y=410.5
└── Tagged(role: Data, target: Bar { category: "Q4", series: "Enterprise" },
           part: Label)
    └── Text("$4.2B")                        <- unclipped; receives opacity(fade) only
```

### Mapping by `f10` element type

| Element | High-level beats | Underlying `tiny-skia` paint mechanism |
| :--- | :--- | :--- |
| **Bars / Waterfalls** | `growBars`, `stepBridge`, `highlight` | Staggered (or per-bar/series) baseline `scaleY(p)` on clipped `Shape` + late `opacity` on unclipped `Label` + sibling `Data` dim |
| **Lines / Stacked Area / Sankey** | `drawLine`, `wipe` | Progressive stroke length trim (solid), masked/subpath stroke trim (dashed), expanding `clipRect` (areas/ribbons) |
| **Chart marks (`growthArrow`, `lineOverlay`, `referenceLine`, `callout`, `band`, `pointMarker`)** | `drawLine`, `popIn`, `wipe`, `reveal` | Progressive bracket/curve/line draw + late arrowhead/pill/label `popIn`; `wipe`/`reveal` on `band`, `pointMarker`, and `callout` |
| **Pie / Donut / Treemap / Scatter** | Radial/staggered reveal, `highlight` | Clip or center-anchored staggered `scale` + `opacity` + sibling `Data` dim |
| **Native `diagram`** | Architecture/flow step-through | Box `reveal`/`popIn` -> connector stroke-length draw -> arrowhead & label fade-in |
| **`text`** | `typewriter` (char / word / line), `reveal`, `popIn` | Logical `ShapedGlyph.text_range` paint-time cutoff (+ optional cursor) with zero re-shaping or reflow |
| **`table` / `list`** | `revealRows`, `focusRow` | Staggered row/item `opacity` + `translateY`; dim non-focused rows |
| **External SVG (`image`)** | Whole-asset choreography (v1) | `reveal` / `popIn` / `pulse` / `wipe` / `kenBurns` on `resvg`-rendered `Arc<usvg::Tree>` (discrete state swaps across beats) |
| **Raster photo / UI screenshot** | `kenBurns`, `emphasisBox` | Clipped slow `scale` + `translate` on decoded raster; overlay callout/focus ring |

### Deferred primitives (post-v1)

- **Cross-page ID-matched `morph` (Magic Move):** Interpolating elements sharing a semantic ID across consecutive verified `f10` pages is deferred because naive `(scaleX, scaleY)` distorts glyph outlines, corner radii, and border weights unless handled per element kind.
- **Mid-sentence cues:** Deferred behind beat/clause-level choreography. When added, prefer explicit inline script cue markers over raw display-word lookup (TTS engines normalize `"$4.2B"` / `"17%"` into spoken words, making literal caption-word alignment brittle).
- **External SVG sub-layer targeting:** Targeting `<g id="...">` inside embedded user SVGs is deferred; v1 animates external SVGs at the whole-asset level.
- **Rolling number counters:** Changing numeric digits mid-flight (`0 -> 230`) requires glyph substitution rather than masking pre-shaped runs; deferred post-v1 (cleanly bounded to `tnum` tabular numerals so fixed digit widths guarantee zero layout shift).

---

## 6. Video rendering architecture & performance rules

### Chosen pipeline vs. rejected alternatives

| Approach | Status | Rationale |
| :--- | :--- | :--- |
| **Direct pure-Rust rasterizer (`f10-core` + `tiny-skia` + `skrifa` + `resvg` for external SVGs) via `f10-wasm` (`simd128`) + Node `worker_threads` + `ffmpeg`** | **Primary (v1)** | Zero Chromium, zero new Rust crates, zero new npm runtime deps, single `f10-engine` install across OSes; exact `parley`/`skrifa` glyph fidelity and hermetic captions; verified within ~1.5×–1.6× of native Rust at 1080p under `tiny-skia/simd` + `simd128` + targeted `opt-level = 3`. |
| **Same pure-Rust rasterizer as native Rust binary / N-API addon** | **Optional fast path (post-v1)** | Only ~1.5×–1.6× faster per active frame than SIMD128 WASM (not needed for 1080p v1); keep deferred unless 4K exports or WASM's 4 GiB memory ceiling later demand it. |
| **SVG XML -> `usvg` mutation -> `resvg`** | **Rejected** | `usvg 0.47` trees are immutable and strip `data-*` attributes; serializing XML only to re-parse it adds complexity and raster-decoding overhead with no benefit when `.html` is out of scope. |
| **HTML/SVG + Playwright + FFmpeg** | **Not needed for v1** | Requires headless Chromium on the export host; only makes sense if hosted interactive `.html` becomes a primary deliverable. |
| **Remotion wrapper** | **Rejected** | Heavy React + Chromium + FFmpeg stack, commercial license for teams >3, risk of drifting back to bespoke JSX. |

### Key performance & A/V sync rules

- **WASM SIMD128 + targeted `opt-level = 3` (load-bearing):** Gate rasterization behind a default-on `raster` feature enabling `tiny-skia/simd`, compile the single `f10_wasm_bg.wasm` binary with `-C target-feature=+simd128` (baseline: Node `>=22.18.0`, Chrome 91+, Firefox 89+, Safari 16.4+), and set `[profile.release.package.tiny-skia]` + `tiny-skia-path` to `opt-level = 3` while keeping global `opt-level = "s"`. Probe 1 verified **3.7×–5.9× faster** 1080p frames AND **4.4% smaller** `.wasm` output vs. current `opt-level = "s"` without SIMD.
- **Static-hold CFR frame duplication (not VFR `concat`):** Structured explainers spend ~70–85% of runtime holding steady while narration finishes a sentence (~300–500 unique active frames per minute at 30fps). Snap beat/pause boundaries to integer CFR frame ticks, render active motion/transition frames through the `worker_threads` pool, and render each static plateau **once** into a cached RGBA buffer written `N` times to `ffmpeg` stdin. Produces strict constant-frame-rate H.264 with zero QuickTime/Slack/mobile A/V sync drift.
  - *Trade-off note:* Continuous-motion `kenBurns` scenes produce a unique frame per tick (no static-hold reuse), rendering end-to-end with `libx264` at ~21–25 fps (`0.71×–0.83×` real-time across 4 SIMD128 workers using `FilterQuality::Bilinear`; avoid `Bicubic` at ~156 ms/frame).
- **Per-worker state reuse & bounded in-flight pool:** Each Node worker initializes `f10-wasm` once (~140–228 ms total for 4 workers), compiles `DocumentSpec` + decodes raster `Pixmap`s + parses external SVG `Arc<usvg::Tree>` **once**, and reuses pre-shaped `ChartText` runs, `skrifa` glyph outline `Path` caches, tight-bbox offscreen opacity layers (saving ~35% vs. full-canvas layers), and a scratch RGBA `Pixmap`. Default to 4 workers with a unified bounded reorder window (`maxInFlight = 8` render units, backpressured to `ffmpeg` stdin) piping raw `rgba` directly (zero custom YUV/RGB24 conversion) so 8.3 MB 1080p frames stay under ~550–600 MiB RSS.
- **Fast draft preset (`--draft`):** Render 720p @ 15fps with `libx264 -preset ultrafast -crf 23` (~4.2s end-to-end for a full 60s narrated explainer, `14.3×` real-time) for rapid narration/pacing iteration before the final 1080p @ 30fps export.

### Explicit non-goals

- Interactive `.html` briefing player or web viewer in v1 (deferred; remains unblocked as a Stage 4 branch from the same TS source).
- Non-linear video editing (NLE) or live-action production: no raw camera footage timelines, B-roll splicing, multi-cam cuts, talking-head AI avatars, lip-syncing, or green-screen compositing.
- Heavy motion/VFX & articulated cartoons: no 3D camera rigs, particle/physics engines, procedural vector cartoon rigs (hinged sub-parts, path morphing, skeletal avatars), or arbitrary frame-by-frame chart data interpolation. Whole-asset SVG transforms (`reveal`, `popIn`, `pulse`, `wipe`) and discrete state swaps cover structured explainer needs without abandoning `f10`'s closed, verified grammar.
- Compositing escape hatch: When a live-action video needs an `f10` animated chart/diagram insert, export a standalone `.mp4` clip (or optional alpha-channel WebM/ProRes overlay later) for an external NLE rather than expanding `f10` into an NLE.
- Core purity: Never embed TTS HTTP clients, filesystem caches, Chromium, or FFmpeg subprocesses inside `f10-core`, `f10-wasm`, or `"f10-engine"` root.

---

## 7. Phased implementation roadmap

Decomposed into 6 independently verifiable core increments (one sequential SDD spec per increment), followed by optional showcase/skill polish and post-v1 deferred capabilities:

1. **Increment 1 — Semantic identity, tagged scenes & target inventory (`f10-core`, `f10-wasm`, TS SDK):** Add optional page-unique `NodeSpec.id` (`ElementId`, validated in Pass 1, kept uncollapsed in `inspect.rs` / `to_markdown`, added to TS builders/validators), embed `ChartPrimitive::Tagged` across all 17 chart presets and 11 marks (transparent pass-through in `emit_pdf`/`emit_pptx` with zero output diff, including `PrimaryLabelEntry` backdrops), and expose `CompiledDocument::targets()` across Rust, WASM, and TS. Pure IR/inventory foundation with zero pixel code.
2. **Increment 2 — Static pure-Rust frame rasterizer, PNG output & WASM SIMD128 (`f10-core`, `f10-wasm`, TS SDK):** Wrap `CompiledDocument` internals in `Arc<CompiledInner>`, add default-on `raster` feature (`tiny-skia/simd`), enable WASM `-C target-feature=+simd128` + targeted `opt-level = 3` for `tiny-skia`/`tiny-skia-path`, broaden `BoundImageAsset` raw bytes + raster decoders (`decode_png_pixels` + shared `exif_image_transform`), enforce `EMIT_BLOCKED` (`EmitTarget::Raster`), and implement resting-state `RasterSession` (`render_frame` / `render_png`) with full `emit_pdf` paint parity (`skrifa` `SmoothMode::Light`, `resvg`, per-session caches). Immediately unlocks standalone PNG preview and visual snapshot testing.
3. **Increment 3 — Animated `FrameState` overrides, transitions & hermetic captions (`f10-core`, `f10-wasm`):** Implement canonical `FrameState` per-target overrides (tight-bbox offscreen opacity layers, affine transforms & baseline-anchored scale, directional `clipRect` wipes, `kenBurns`, `emphasisBox`, resting-Y unsnapping), pre-dash + geometric arc-length subpath trim, `diagram` bus crossbar splitting, RTL-safe logical `ShapedGlyph.text_range` `typewriter`, table vertical-rule Y-band clipping, cross-page `render_transition` (`fade`/`slide` with stationary document-styled `outerBar` chrome), and hermetic caption layout/rendering plus pure `check_captions` audit (`MISSING_GLYPH` + `>2-line` wrap via `FontSet`). Verifies `p = 1.0` matches Increment 2 pixel-for-pixel.
4. **Increment 4 — Pure storyboard DSL, target resolver, CFR timeline solver & audit (`ts/src/video/`):** Browser-safe pure TS (zero `node:*`, zero network, zero FFmpeg): typed storyboard schema & concise target builders, name/index selector resolution against `CompiledDocument.targets()`, scene-entry visibility & action lifecycle solver (`stateAt(frame)` + deduplicated `(RenderUnit, repeatCount)` CFR run plan), `.srt`/`.vtt` formatters, and timestamped temporal audit report. Exhaustively unit-tested in milliseconds.
5. **Increment 5 — Node TTS adapters, content-hash cache, audio mastering & `f10 video check` (`ts/src/node/video/`):** Pronunciation expansion (`pronunciations` + `say`), zero-dep `fetch` TTS adapters (Gemini 3.8, ElevenLabs, OpenAI/local HTTP, pre-recorded `.wav`), mandatory `.f10-cache/tts/` SHA-256 cache with bounded concurrency (`~4`), timeout (`>=120s`), progress & `--offline`, pure-TS breath-preserving silence trimming + capped RMS leveling (post-trim duration as single source of truth, keeping `f10 video check` FFmpeg-free), FFmpeg pan-before-2-pass `-16 LUFS` mastering (`narration.wav`), `"f10-engine/video"` subpath export, and `f10 video check` CLI.
6. **Increment 6 — Worker-pool CFR MP4 exporter & `f10 video render` (`ts/src/node/video/`):** Node `worker_threads` WASM raster pool (`4` workers, `maxInFlight = 8` bounded reorder queue, static-hold RGBA buffer duplication, clean `EPIPE` teardown), FFmpeg portable `swscale` + `setparams` BT.709 H.264/AAC muxer + `--draft` preset + sidecar `.srt`/`.vtt` output, `f10 video render` CLI, and offline end-to-end MP4 verification tests.
7. **Increment 7 (polish) — Narrated briefing showcase & authoring skill:** Self-contained narrated briefing example under `examples/` plus `ts/skills/f10-reporting/` video authoring reference (`f10 guide`) and `docs/architecture.md` / `README.md` reconciliation (or folded into Increment 6).
8. **Post-v1 (optional / deferred) — Accelerators, audio layers & alternate branches:** Native Rust CLI / N-API accelerator (sharing the exact same `f10-core` rasterizer) if 4K exports or WASM's 4 GiB memory ceiling later demand it; optional ducked BGM & beat-synced SFX stingers; optional single-pass scene synthesis + forced alignment; cross-page `morph`; inline mid-sentence cues; external-SVG sub-layer targeting; rolling `tnum` number counters; or separate `emit_svg` / `.html` / PPTX-animation emitters from the same TS source.

---

## 8. Pre-design probe results

### Probe 1 — Direct `tiny-skia` + `skrifa` quality & WASM throughput (**PASSED**)

- **Scope:** Scratch Rust/WASM harness (i9-13900H, Node v26.15, pinned `tiny-skia 0.12`, `skrifa 0.49`, `parley 0.13`, `resvg 0.47`, `zune-jpeg 0.5`) testing: Scene A (1080p & 720p Meridian-style chart + KPI cards + gradient + table + SVG + animated `growBars` + isolated `highlight` opacity), Scene B (multilingual fidelity vs. `f10 emit_pdf` -> `pdftoppm` 144 DPI across Latin variable `.ttf`, CJK variable `.ttf`, CJK static CFF `.otf`, Arabic RTL joined + mixed BiDi), and Scene C (1080p continuous `kenBurns` JPEG + scrim + SVG + text).
- **Throughput & `.wasm` size matrix:**

| Config | Probe `.wasm` | 1080p Scene A (1w, copy) | 1080p Scene A (4w eff.) | 1080p Ken Burns Bilinear (1w) | 720p Draft Scene A (1w) |
| :--- | ---: | ---: | ---: | ---: | ---: |
| `opt-s`, no SIMD *(current `f10-wasm`)* | 4,813 KiB | 67.3 ms | 35.3 ms *(28.4 fps)* | 324.4 ms | 41.7 ms |
| `opt-s`, `tiny-skia/simd` + `simd128` | 4,717 KiB | 59.5 ms | 25.6 ms *(39.1 fps)* | 226.0 ms | 36.2 ms |
| full `opt-3`, `simd` + `simd128` | 4,687 KiB | 23.8 ms | **9.3 ms *(107.8 fps)*** | 79.4 ms | 18.0 ms |
| `opt-s` + `tiny-skia` `opt-3` + `simd128` | **4,603 KiB (-4.4%)** | **18.1 ms** | *(~7 ms / ~140 fps est.)* | **55.1 ms** | — |
| Native Rust (`opt-3`, host SIMD, 1t) | — | 11.2 ms | — | 37.6 ms | 7.1 ms |

- **Key ablations & visual findings:**
  - Tight-bbox offscreen opacity layers beat full-canvas 1080p layers by **+53%** (`23.8 ms` vs. `36.5 ms`); glyph outline cache saved **22%** (`23.8 ms` vs. `30.4 ms`); pre-shaped `ChartText` cache saved **13%** (`23.8 ms` vs. `27.5 ms`); WASM-to-JS 8.3 MB RGBA copy overhead was only `~2.7 ms/frame`.
  - `skrifa` `SmoothMode::Light` (`preserve_linear_metrics: true`) + rounded baseline Y at rest matched `emit_pdf` -> `pdftoppm` across Latin variable `.ttf` (down to 8pt), CJK variable `.ttf`, CJK CFF `.otf`, and Arabic RTL joined scripts with visibly crisper stems than unhinted outlines.
  - 4 workers (`1,113 ms` / 120 frames) beat 8 workers (`1,271 ms`) on burst transfer due to 8.3 MB buffer pressure -> confirms bounded in-flight streaming into `ffmpeg`.
- **Scratch artifacts & visual outputs:**
  - Harness root: [`scratch/probe1/`](file:///home/mhcfa/.gemini/antigravity-cli/brain/e51aecdc-3d14-4c95-a857-b62e4971bb2c/scratch/probe1/)
  - Scene A (1080p & 720p draft): [`scene_a_hint_light.png`](file:///home/mhcfa/.gemini/antigravity-cli/brain/e51aecdc-3d14-4c95-a857-b62e4971bb2c/scratch/probe1/out/scene_a_hint_light.png), [`scene_a_720p_hint_light.png`](file:///home/mhcfa/.gemini/antigravity-cli/brain/e51aecdc-3d14-4c95-a857-b62e4971bb2c/scratch/probe1/out/scene_a_720p_hint_light.png)
  - Scene C (`kenBurns` hero photo): [`scene_c_kenburns.png`](file:///home/mhcfa/.gemini/antigravity-cli/brain/e51aecdc-3d14-4c95-a857-b62e4971bb2c/scratch/probe1/out/scene_c_kenburns.png)
  - 2× zoomed typography comparisons (`emit_pdf` ref vs. `Unhinted` / `SmoothLight` / `SmoothNormal`): [`zoom_latin_small.png`](file:///home/mhcfa/.gemini/antigravity-cli/brain/e51aecdc-3d14-4c95-a857-b62e4971bb2c/scratch/probe1/out/zoom_latin_small.png), [`zoom_cjk_small.png`](file:///home/mhcfa/.gemini/antigravity-cli/brain/e51aecdc-3d14-4c95-a857-b62e4971bb2c/scratch/probe1/out/zoom_cjk_small.png), [`zoom_arabic.png`](file:///home/mhcfa/.gemini/antigravity-cli/brain/e51aecdc-3d14-4c95-a857-b62e4971bb2c/scratch/probe1/out/zoom_arabic.png)

### Probe 2 — Worker pool -> `ffmpeg` CFR pipe, `bt709` color fidelity & A/V sync (**PASSED**)

- **Scope:** Zero-dependency Node ESM harness (`node:worker_threads` + `node:child_process`, reusing Probe 1's `opt-s` + `tiny-skia` `opt-3` + `simd128` WASM, Node v26.15, FFmpeg n9.0.2) testing: (1) full 60s 1080p@30fps explainer (1,800 frames: 510 unique active + 1,290 static holds), 60s 720p@15fps `--draft`, 10s continuous 1080p `kenBurns` stress (300 consecutive active frames), `9:16` / `1:1` canvases, and odd-dimension / `EPIPE` error handling; (2) 12-swatch `f10` brand color calibration + Scene A typography round-trip across `swscale` vs. `zscale` vs. naive FFmpeg; (3) `-16 LUFS` 1-pass vs. 2-pass `loudnorm`, mono-to-stereo mastering, short-clip (`2.4s`) behavior, CFR packet audit, and exact visual-flash vs. audio-impulse A/V sync on a muxed 15s 1080p demo.
- **End-to-end streaming & encoding matrix (4 SIMD128 workers, `maxInFlight = 8` unless noted, audio muxed):**

| Scenario / config | Frames (unique -> total) | Wall-clock (eff. fps) | Output size | Peak RSS |
| :--- | ---: | ---: | ---: | ---: |
| 60s 1080p@30fps (`rgba`, `swscale` BT.709, `x264 medium crf 18`) | 510 -> 1,800 | **22.6–22.9 s *(79–80 fps, 2.6× RT)*** | 5.34–5.38 MiB | 544–603 MiB |
| 60s 1080p@30fps (`rgba`, `x264 veryfast crf 18`) | 510 -> 1,800 | **19.83 s *(90.8 fps, 3.0× RT)*** | 4.39 MiB | 601 MiB |
| 60s 1080p@30fps (`rgb24` JS alpha-strip, `medium crf 18`) | 510 -> 1,800 | 28.56 s *(63.0 fps)* | 5.38 MiB | 650 MiB |
| 60s 1080p@30fps (`rgba`, `maxInFlight = 16`, `medium crf 18`) | 510 -> 1,800 | 28.63 s *(62.9 fps)* | 5.38 MiB | 646 MiB |
| 60s 1080p@30fps (worker-side `yuv420p` BT.709, `medium crf 18`) | 510 -> 1,800 | 22.21 s *(81.0 fps)* | 5.34 MiB | 691 MiB |
| 60s 720p@15fps `--draft` (`rgba`, `ultrafast crf 23`) | 268 -> 900 | **4.20 s *(214.2 fps, 14.3× RT)*** | 5.50 MiB | 611 MiB |
| 10s 1080p@30fps continuous `kenBurns` (`fast crf 18`, 0% holds) | 300 -> 300 | **12.00 s *(25.0 fps, 0.83× RT)*** | 2.48 MiB | 455 MiB |

- **Critical catches & verified solutions:**
  - **Raw `rgba` piping wins:** Piping `tiny-skia` `rgba` directly through a unified `(RenderUnit, repeatCount)` bounded queue (`maxInFlight = 8`) overlaps worker rendering with static-hold stdin writes, beats JS `rgb24` stripping by **21%** and `maxInFlight = 16` by **21%**, and matches worker-side `yuv420p` (`22.6s` vs. `22.2s`) at lower RSS with zero custom YUV converter code.
  - **FFmpeg VUI / MP4 `colr` atom trap (`setparams` required):** Naive `-pix_fmt yuv420p` encodes BT.601 untagged, shifting brand swatches by up to **17/255** when decoded by HD BT.709 players (Mint `#14B8A6`, Crimson `#DC2626`, Emerald `#059669`; Teal `#0F766E` shifted `10/255`). Passing only CLI flags `-color_primaries bt709 -color_trc bt709` after `-vf scale=...` still left `primaries=none`, `trc=none`, and **omitted the MP4 `colr`/`nclx` box**. Using portable `swscale` + `setparams`:
    `-vf scale=in_range=full:out_color_matrix=bt709:out_range=tv:flags=accurate_rnd+full_chroma_int,format=yuv420p,setparams=color_primaries=bt709:color_trc=bt709:colorspace=bt709:range=tv`
    achieves **`max Δ = 1/255`** (`mean Δ = 0.39/255`, `TealAccent` `0/255` exact) across all 12 brand swatches, writes full `bt709/bt709/bt709/tv` VUI + MP4 `colr`/`nclx` + `faststart` (`moov` before `mdat`), requires **zero optional `libzimg`/`zscale`**, and yields **42.18 dB** Scene A PSNR (visibly razor-sharp 8pt–9pt text at 3× zoom; `-tune stillimage` added no gain at `42.16 dB`).
  - **Mono TTS `-3.0 dB` `loudnorm` pan-law trap:** Running `loudnorm=dual_mono=true` on mono TTS and upmixing afterward with `-ac 2` applies FFmpeg's `-3.01 dB` remix attenuation post-normalization (`-18.88 LUFS` / `-4.50 dBTP`). Upmixing *before* measurement via `pan=stereo|c0=c0|c1=c0` followed by 2-pass stereo `loudnorm=I=-16:TP=-1.5:LRA=11:linear=true,aresample=48000` (`~1.07 s` for 60s) hits **`-15.99 LUFS`** (`linear`, **`Δ = 0` samples**, `0.000 ms` duration drift on both 60s and 2.4s clips) and falls back gracefully to `dynamic` when high-crest peaks would exceed `-1.5 dBTP`.
  - **Strict CFR & sub-millisecond A/V sync:** Muxed 15s 1080p@30fps H.264/AAC MP4 (`-c:a aac -b:a 192k -ar 48000 -shortest -movflags +faststart`) verified `r_frame_rate == avg_frame_rate == 30/1`, `450/450` packets with `0.033333s` uniform duration (`maxStepErr = 0.0007 ms`), `v_dur == a_dur == container_dur == 15.000000s`, `elst` priming compensation, `5/5` exact decoded video flash frames (`[15, 105, 195, 285, 375]`), and **`~0.00 ms` true A/V sync error** (`+0.25–0.27 ms` decoded impulse delta vs. `+0.271 ms` raw click rise time).
  - **Even pixel dimensions & clean pipe errors:** `9:16` (`1080×1920`) and `1:1` (`1080×1080`) encoded cleanly; `1081×1080` failed cleanly in `libx264` (`width not divisible by 2`) with captured stderr and zero worker hang -> validate even `widthPx`/`heightPx` upfront in `f10 video check`/`render`.
- **Scratch artifacts & playable/visual outputs:**
  - Harness root: [`scratch/probe2/`](file:///home/mhcfa/.gemini/antigravity-cli/brain/7cfd4c3a-65d8-443b-991e-67b10acf1519/scratch/probe2/)
  - Playable 15s 1080p@30fps sync/VUI/`-16 LUFS` demo MP4: [`probe2_demo_sync_1080p30.mp4`](file:///home/mhcfa/.gemini/antigravity-cli/brain/7cfd4c3a-65d8-443b-991e-67b10acf1519/scratch/probe2/out/probe2_demo_sync_1080p30.mp4)
  - 60s 1080p@30fps & 720p@15fps `--draft` renders: [`followup_pipe_0.mp4`](file:///home/mhcfa/.gemini/antigravity-cli/brain/7cfd4c3a-65d8-443b-991e-67b10acf1519/scratch/probe2/out/followup_pipe_0.mp4), [`bench_60s_draft720p15.mp4`](file:///home/mhcfa/.gemini/antigravity-cli/brain/7cfd4c3a-65d8-443b-991e-67b10acf1519/scratch/probe2/out/bench_60s_draft720p15.mp4)
  - Brand swatch & 3× zoomed `yuv420p` typography comparisons: [`color_swatches_compare.png`](file:///home/mhcfa/.gemini/antigravity-cli/brain/7cfd4c3a-65d8-443b-991e-67b10acf1519/scratch/probe2/out/color_swatches_compare.png), [`scene_a_chart_3x_compare.png`](file:///home/mhcfa/.gemini/antigravity-cli/brain/7cfd4c3a-65d8-443b-991e-67b10acf1519/scratch/probe2/out/scene_a_chart_3x_compare.png), [`scene_a_table_3x_compare.png`](file:///home/mhcfa/.gemini/antigravity-cli/brain/7cfd4c3a-65d8-443b-991e-67b10acf1519/scratch/probe2/out/scene_a_table_3x_compare.png)

### Probe 4 — 17-preset chart + `diagram`/layout IR audit & subpath-trim verification (**PASSED**)

- **Scope:** Full source audit across `crates/f10-core/src/` (all 17 chart presets, all 11 mark types, Pass 1 uniqueness rules, `ChartScene` emission/mutation/splice lifecycle, `table`/`list`/`diagram`/`text`/`image` IR, and `CompiledDocument`/`f10-wasm` facade) PLUS a release-mode Rust verification harness (`tiny-skia 0.12`, `simd`) testing geometric arc-length `Path` truncation + `StrokeDash` across straight lines, polylines with null gaps, cubic S-curves, 90° miter corners, and 3-branch parallel buses.
- **Load-bearing codebase catches (directly shaping the spec):**
  1. **Positional canonical keys (`sankey` is the sole name-unique preset):** Pass 1 enforces uniqueness **only** on `sankey.stages[*].nodes[*].id` (exact case-sensitive `&str`) and `sankey.links[*]` `(source, target)` pairs; all 16 other presets and all 11 marks allow duplicate category/series/step/range/slice/tile/group/mark labels (and `scatter`/`bubble` `points[*].label` is optional), while `ChartSpec` itself already uses 0-based indices everywhere (`forecastStart`, `highlightIndex`, `categoryIndex`, `startIndex`, `startSeriesIndex`). **Rule:** canonical core targets in `f10-core` use 0-based indices (plus `sankey` `node_id` / `(source_id, target_id)`); `CompiledDocument::targets()` exports each canonical key with its authored display labels so `f10-engine/video` can support ergonomic name lookup that fails fast on unknown or ambiguous names during `f10 video check`.
  2. **`ChartPrimitive` in-place `as_text_mut` & 5 index-shifting `.splice(...)` sites:** Categorical marks mutate pushed `ChartPrimitive::Text` in place via `text_prim_idx` (`marks/bar_label.rs`, `marks/line_overlay.rs`) before Step 9 splices (`band` fills at `0..0`, `growthArrow` at `insert_idx`, deferred primary-label backdrops at `0..0`, `referenceLine`/`categoryLine` at `ref_line_insert_idx`, `band` edges at `edge.insert_idx`). **Rule:** add a transparent `ChartPrimitive::Tagged { tag: ChartTag, children: Vec<ChartPrimitive> }` variant (never a parallel `Vec<Tag>`), have `as_text_mut()` unwrap 1-child `Tagged`, add 1 exhaustive pass-through arm in `emit_pdf` and `emit_pptx` (zero behavior change), and store the owning label's `ChartTag` on `PrimaryLabelEntry` so deferred `calloutFill` backdrops at `unclipped_primitives[0..0]` animate/dim in lockstep with their label rather than floating as orphan white boxes.
  3. **Canonical `ChartTarget` & `Part` coverage across all 17 presets + 11 marks:**
     - **16-variant canonical `ChartTarget`:** `Bar { category_index }` (`timelineBars`, `horizontalBars`), `GroupedBar { category_index, series_index }` (`groupedBars`, `groupedHorizontalBars`), `StackedSegment { category_index, series_index }` + `StackCategory { category_index }` (`stackedTimelineBars`, `stackedHorizontalBars`), `BridgeStep { step_index }` (`varianceBridge`, with dotted connector `step[i-1]->step[i]` tagged `Part::Connector` on `step_index`), `Series { series_index }` (`multiScenarioLines`, `stackedArea`, plus container-match across multi-series bars/XY), `Range { range_index }` (`footballField`), `XyPoint { series_index, point_index }` (`scatter`, `bubble`), `Slice { slice_index }` (`pie`, `donut`), `DonutCenter` (`donut` summary readout), `Tile { group_index, item_index }` + `TreemapGroup { group_index }` (`treemap`, `groupedTreemap`), `SankeyStage { stage_index }` + `SankeyNode { node_id }` + `SankeyLink { source_id, target_id }` (`sankey`), `Mark { mark_index }` (all 7 Cartesian + 4 XY marks, tagging gap-broken `0..M` segments as one `Part::Stroke` and separating `Part::Arrowhead`/`Marker`/`Leader`/`Label`/`Backdrop`).
     - **3-variant `ChartRole` (`Chrome | Data | Mark`):** Keeps forecast zone, gridlines, spines, zero lines, primary/secondary ticks & axis labels, series/bubble legends, and Sankey stage headers crisp at `opacity: 1.0` under `highlight`. Label-without-shape zero/out-of-range bars emit `has_shape: false, has_label: true` in target inventory.
  4. **`table`, `list`, `diagram`, `text` & `image` IR subtleties:**
     - **`table`:** Zero `rowSpan` (explicitly forbidden by `deny_unknown_fields`); `LaidOutTable.rows` merges `Header` prefix + body (`Data | Section | Subtotal | Total`) -> target via `TableHeaderRow { index }` / `TableBodyRow { index }` / `TableColumn { index }`. Because `LaidOutVerticalRule` merges consecutive rows into one `(y_start..y_end)` span, the rasterizer MUST clip vertical rules to visible row Y-bands during `revealRows`/`focusRow`.
     - **`list`:** Flattened DFS pre-order `LaidOutList.items` with `depth: u32` and paired marker + paragraph -> target via `ListItem { index }` (exposing `depth` in inventory for top-level subtree grouping).
     - **`diagram`:** Target via `DiagramConnector { index }`, `DiagramBusBranch { connector_index, branch_index }`, and `DiagramConnectorLabel { connector_index, branch_index, label_index }` (label subtrees can also carry `NodeSpec.id`). Because `LaidOutConnector::Bus` stores `crossbar` as one unsplit `(min..max)` segment, split `crossbar` at the trunk junction `(from.x, bar_coord)` / `(bar_coord, from.y)` for progressive fan-out `drawConnector`.
     - **`text` (`ShapedParagraph`):** `glyphs` are stored in **visual** left-to-right order -> `typewriter` MUST filter by logical `glyph.text_range.start < cutoff` while always accumulating `cur_x += glyph.x_advance` for unrevealed glyphs so RTL Arabic stays pinned at exact resting X coordinates.
     - **`image` (`BoundImageAsset`):** Broaden `raw_bytes` / `decode_jpeg_pixels` / `decode_webp_pixels` beyond `#[cfg(any(feature = "pptx", test))]`, add `decode_png_pixels` (`png` is already unconditional), and share `exif_image_transform` (`emit/pdf/mod.rs`) directly as a `tiny_skia::Transform` (zero pixel-buffer rotation copies).
  5. **Public `f10-core` / `f10-wasm` facade:** Wrap `CompiledDocument`'s 4 immutable fields in `Arc<CompiledInner>` so `CompiledDocument::raster_session(&self, options) -> Result<RasterSession, F10Error>` yields an owned `'static + Send + Sync` handle via O(1) `Arc::clone` (required for `#[wasm_bindgen]`), paired with `CompiledDocument::targets(&self) -> DocumentTargets` (JSON over WASM) and `RasterSession::{render_frame, render_png}`—zero leak of `compiler/`, `LaidOutDocument`, `parley`, `krilla`, `skrifa`, or `tiny-skia`.
- **Subpath-trim + `StrokeDash` verification (caught cubic-Bézier dash drift!):**
  - **Catch:** Direct geometric truncation + `StrokeDash` gave `0 px` diff on straight `LineTo` paths (`referenceLine`, orthogonal `diagram` `edge`), but shifted dots by **`35/255` (`102 px`)** on a dotted cubic S-curve (`[2.5, 4.5]`) because `tiny-skia` flattens sub-cubics differently than the full cubic.
  - **Verified solution (`Pre-dash` + geometric trim):** Call `path.dash(dash, res_scale)` **once** on the untouched resting path (cacheable per path) and run the exact same geometric `truncate_path` (`0.00006 pt` cubic arc-length error, `0` rogue 90° miter pixels) on the dashed subpaths with `dash: None`.
  - **Metrics:** **`0 px` diff (`max_diff == 0`)** behind the advancing tip across `p = 0.50, 0.75, 1.00` AND **`0 px` diff vs. untouched `stroke_path`** at `p = 1.0` across straight, orthogonal, and cubic Bézier dashed/dotted strokes; **187.3 µs/frame (`0.19 ms`)** for 6 complex paths (**2.3× faster** than tight-bbox offscreen alpha masks at `436.7 µs` for 4 paths, with **0** offscreen `Pixmap`/`Mask` allocations).
- **Scratch artifacts & visual verification:**
  - Harness root: [`scratch/probe4/`](file:///home/mhcfa/.gemini/antigravity-cli/brain/7cfd4c3a-65d8-443b-991e-67b10acf1519/scratch/probe4/)
  - 6-path × 4-step (`p = 0.25..1.00`) visual verification sheet (solid null-gapped polyline, dashed reference line, dotted cubic S-curve, 90° stepped `growthArrow` + arrowhead tracking, dash-dot orthogonal `diagram` `edge`, parallel 3-branch dashed `diagram` `bus`): [`subpath_trim_verify.png`](file:///home/mhcfa/.gemini/antigravity-cli/brain/7cfd4c3a-65d8-443b-991e-67b10acf1519/scratch/probe4/subpath_trim_verify.png)

### Probe 3 — Real Gemini 3.8 TTS prosody, silence trimming, pacing & caption modes (**PASSED** — user-assisted)

- **Scope:** Zero-dependency Node ESM harness against live Google AI Studio / Gemini Developer API (`gemini-3.8-flash-tts`, `gemini-3.8-flash-lite-tts`, `gemini-3.1-flash-tts-preview`, `GET /v1beta/voices`) synthesizing a realistic 6-beat Meridian Grid 2-scene English briefing (`Algieba`) across 4 stitching strategies (plain stateless, `speechMetadata.style` stateless, Flash-Lite stateless, and single-pass 6-sentence gold reference), raw vs. pronunciation-expanded acronyms, and a 3-beat Mandarin CJK script (`zh-cn-concierge-1`), followed by sample-level silence trimming, per-beat RMS leveling, 2-pass `-16 LUFS` stereo mastering, automated verbatim adherence audit, and full 49.77s 1080p@30fps MP4 renders across `outerBar`, `safeZone`, and `sidecar` (`.srt`/`.vtt`) + a `9:16` platform-UI danger-zone visual check.
- **Verified API & acoustic catches (directly shaping the spec):**
  1. **Gemini 3.8 REST contract:** `POST /v1beta/models/{model}:generateContent` (`x-goog-api-key`) returns full 24 kHz mono PCM16 `audio/wav` directly on `gemini-3.8-flash-tts` / `gemini-3.8-flash-lite-tts` (`gemini-3.1-flash-tts-preview` returns raw headerless `audio/l16` requiring a 44-byte RIFF/WAVE wrapper). `contents[0].parts[0].speechMetadata.style` is strictly schema-validated at `0` extra prompt tokens; **`systemInstruction` (`HTTP 400`) and `/v1beta/interactions` `previous_interaction_id` chaining (`HTTP 400: Audio input modality is not enabled`) are rejected** on TTS models.
  2. **Non-determinism even with fixed `seed`:** Identical requests with `seed: 42, temperature: 0` returned different audio bytes and durations (`4.701s` vs. `4.551s`) -> confirms `.f10-cache/tts/` content-hash caching is mandatory for deterministic timelines.
  3. **Latency, cost & concurrency:** Exact `25 audio tokens/sec` verified (`~1,173` audio tokens / `~$0.011` at 2026 Flash rates or `$0.021` at 2027 rates for 47s narration). API latency averaged `11–23s`/beat on Flash, `35–64s`/beat on Flash-Lite under 4× concurrency, and `106s` on the single-pass 43s track -> cold cache fills require bounded concurrency (`~4`), generous per-request timeout (`>=120s`), and per-beat CLI progress.
  4. **Silence, per-beat RMS variance & mastering:** Leading/trailing silence (`-40 dBFS`) measured `0–275 ms` lead / `5–305 ms` trail (`0–35 ms` Mandarin) with zero dead-air hallucinations (`maxInternalGap <= 425 ms`), while active RMS varied `1.6–3.1 dB` across beats. Sample-level trimming + capped per-beat RMS leveling + Probe 2's pan-before-2-pass `loudnorm` hit **`-16.00 LUFS`** and **`0.000 ms` duration drift** across all 6 tracks.
  5. **Acronym pronunciation & verbatim adherence:** Zero dropped beats or instruction read-alouds across all tracks; raw text expanded `$4.21B`, `YoY`, and `Adj. EBITDA` cleanly, but read `+180 bps` literally (`"plus 180 bps"`) and `FY26E` literally -> confirms the `pronunciations` map / `say` override is load-bearing.
- **User ear-test & eye-test verdict:**
  - **Prosody & provider:** All stitched per-beat tracks—including `gemini-3.8-flash-lite-tts`—sounded natural and seamless; Gemini 3.8 TTS is confirmed sufficient as the primary v1 cloud provider (choosing younger/brighter voices from the 2,000+ voice library / `speechMetadata.style` over `Algieba`'s older anchor timbre). Single-pass reference sounded even richer because of natural human inhales between sentences -> preserve gentle onset breaths in v1 trimming and note optional single-pass scene synthesis + alignment for post-v1.
  - **Sync & animation:** Beat-to-voice syncing felt crisp; Probe 1's hardcoded single-`progress` `renderSceneA` visibly bled bar-growth completion into Beat 2's highlight (confirming v1's independent per-target `FrameState` overrides).
  - **Captions:** User preferred **`outerBar`** on `16:9` (cleanest separation on both light slides and dark photography); `9:16` visual audit proved bottom-edge `outerBar` collides with Shorts/Reels platform UI chrome -> default to `outerBar` on `16:9` (and `1:1`/`4:5`) and `safeZone` (above platform UI) on `9:16`.
- **Scratch artifacts & playable outputs:**
  - Harness & report: [`scratch/probe3/`](file:///home/mhcfa/.gemini/antigravity-cli/brain/46f2d921-a8f7-496f-8053-792e319a4173/scratch/probe3/), [`probe3_audio_report.json`](file:///home/mhcfa/.gemini/antigravity-cli/brain/46f2d921-a8f7-496f-8053-792e319a4173/scratch/probe3/out/probe3_audio_report.json)
  - Ear-test WAVs: [`ear_A_flash_plain_stitched.wav`](file:///home/mhcfa/.gemini/antigravity-cli/brain/46f2d921-a8f7-496f-8053-792e319a4173/scratch/probe3/out/ear_A_flash_plain_stitched.wav), [`ear_B_flash_styled_stitched.wav`](file:///home/mhcfa/.gemini/antigravity-cli/brain/46f2d921-a8f7-496f-8053-792e319a4173/scratch/probe3/out/ear_B_flash_styled_stitched.wav), [`ear_C_flash_lite_styled_stitched.wav`](file:///home/mhcfa/.gemini/antigravity-cli/brain/46f2d921-a8f7-496f-8053-792e319a4173/scratch/probe3/out/ear_C_flash_lite_styled_stitched.wav), [`ear_D_single_pass_reference.wav`](file:///home/mhcfa/.gemini/antigravity-cli/brain/46f2d921-a8f7-496f-8053-792e319a4173/scratch/probe3/out/ear_D_single_pass_reference.wav), [`ear_zh_3beats_stitched.wav`](file:///home/mhcfa/.gemini/antigravity-cli/brain/46f2d921-a8f7-496f-8053-792e319a4173/scratch/probe3/out/ear_zh_3beats_stitched.wav)
  - Playable 49.8s 1080p@30fps MP4s & sidecars: [`probe3_16x9_outerBar.mp4`](file:///home/mhcfa/.gemini/antigravity-cli/brain/46f2d921-a8f7-496f-8053-792e319a4173/scratch/probe3/out/probe3_16x9_outerBar.mp4), [`probe3_16x9_safeZone.mp4`](file:///home/mhcfa/.gemini/antigravity-cli/brain/46f2d921-a8f7-496f-8053-792e319a4173/scratch/probe3/out/probe3_16x9_safeZone.mp4), [`probe3_16x9_sidecar.mp4`](file:///home/mhcfa/.gemini/antigravity-cli/brain/46f2d921-a8f7-496f-8053-792e319a4173/scratch/probe3/out/probe3_16x9_sidecar.mp4), [`probe3_16x9_sidecar.srt`](file:///home/mhcfa/.gemini/antigravity-cli/brain/46f2d921-a8f7-496f-8053-792e319a4173/scratch/probe3/out/probe3_16x9_sidecar.srt)
  - Visual caption comparisons: [`caption_modes_16x9_compare.png`](file:///home/mhcfa/.gemini/antigravity-cli/brain/46f2d921-a8f7-496f-8053-792e319a4173/scratch/probe3/out/caption_modes_16x9_compare.png), [`caption_modes_9x16_compare.png`](file:///home/mhcfa/.gemini/antigravity-cli/brain/46f2d921-a8f7-496f-8053-792e319a4173/scratch/probe3/out/caption_modes_9x16_compare.png)

---

## 9. Settled decisions (ready for implementation spec)

All four pre-design probes (`Probe 1`–`Probe 4`) have passed with zero remaining blocking unknowns:

- **Deliverable scope (v1):** `.mp4` video (+ optional `.srt`/`.vtt` captions). Leave interactive `.html` behind for v1; keep it cleanly unblocked as a future Stage 4 branch from the same TS source.
- **Renderer architecture:** Direct pure-Rust rasterization from `CompiledDocument` (`tiny-skia` + `skrifa` glyph outlines + `resvg` for external SVG `image` leaves)—no SVG XML / `usvg` round-tripping in the video loop.
- **WASM build, hinting & caching (verified by Probe 1):** Add default-on `raster` feature enabling `tiny-skia/simd`; compile the single `f10_wasm_bg.wasm` binary with `-C target-feature=+simd128` (baseline: Node `>=22.18.0`, Chrome 91+, Firefox 89+, Safari 16.4+) + `opt-level = 3` for `tiny-skia`/`tiny-skia-path` (keeping global `opt-level = "s"`); use `skrifa` `SmoothMode::Light` with `preserve_linear_metrics: true` (snapping baseline Y at rest only); cache decoded raster `Pixmap`s, pre-shaped `ChartText` runs, and glyph outline `Path`s per worker session; size offscreen opacity layers to tight target bounding boxes; use `FilterQuality::Bilinear` for `kenBurns`. Native Rust acceleration is not needed for 1080p v1.
- **FFmpeg CFR streaming, `bt709` color & `-16 LUFS` mastering (verified by Probe 2):** Stream raw `rgba` directly via a unified `(RenderUnit, repeatCount)` bounded queue (`4` workers, `maxInFlight = 8`) emitted directly by the CFR timeline solver into `ffmpeg` stdin; enforce even pixel dimensions upfront (`yuv420p`); convert with portable `swscale` + explicit `setparams` (`scale=in_range=full:out_color_matrix=bt709:out_range=tv:flags=accurate_rnd+full_chroma_int,format=yuv420p,setparams=color_primaries=bt709:color_trc=bt709:colorspace=bt709:range=tv`, `libx264 -profile:v high -level 4.1 -crf 18 -preset medium`, `-movflags +faststart`) so both H.264 VUI and MP4 `colr`/`nclx` atoms are written with zero `libzimg` dependency; keep v1 audio strictly narration + deterministic silence pads, upmixing mono TTS via `pan=stereo|c0=c0|c1=c0` *before* 2-pass stereo `loudnorm=I=-16:TP=-1.5:LRA=11:linear=true,aresample=48000` + `aac 192k 48kHz` (`-shortest`) for exact `-16 LUFS`, zero sample drift, and sub-millisecond A/V sync. *(Deferred post-v1: optional ducked BGM and beat-synced SFX stingers.)*
- **TTS providers, caching & audio assembly (verified by Probe 3):** Ship zero-dep `fetch` adapters behind `synthesize(text, voice) -> { wav, durationSec }` for **Gemini TTS** (`gemini-3.8-flash-tts` / `gemini-3.8-flash-lite-tts` via `:generateContent` + `speechMetadata.style` as primary cloud default), **ElevenLabs** (optional, supporting `previous_text`/`next_text`), **OpenAI / OpenAI-compatible local HTTP** (Kokoro/Piper/CosyVoice), and **pre-recorded `.wav` files**. Enforce mandatory `.f10-cache/tts/` content-hash caching, bounded cold-fill concurrency (`~4`) with `>=120s` timeout and progress output, breath-preserving sample-level silence trimming (post-trim duration as single source of truth so `f10 video check` needs no FFmpeg) + capped per-beat RMS leveling before 2-pass `-16 LUFS` mastering, and `pronunciations` / per-beat `say` overrides. *(Deferred post-v1: optional single-pass scene synthesis + forced alignment.)*
- **Post-implementation evolution (authoritative in `docs/architecture.md`):** Hardcoded `outerBar`/`safeZone` caption chrome, `TransitionSpec.caption`, and `check_captions` were subsequently replaced by generic author-owned `box -> text` `TextFill` slots (`fit: "fixed" | "hug"`, `check_text_fills` with hard-error `OVERFLOW`), defaulting storyboard captions to `"sidecar"` (`.srt`/`.vtt`), while moving `RasterSession`, `openRasterSession()`, `checkTextFills()`, and animation/transition types onto `"f10-engine/video"` and adding stateless `emitPng()`/`emitFrame()` at root `"f10-engine"`.
- **Runtime & packaging:** Same WASM architecture (`f10-wasm` + bounded ~4-worker Node `worker_threads` pool + user-installed `ffmpeg`), shipped inside the single `f10-engine` package under `"f10-engine/video"` with zero new runtime npm dependencies and strict internal isolation from browser-safe `"f10-engine"`.
- **Node targeting, canonical target grammar & `ChartScene` tagging (verified by Probe 4):** Add optional page-unique `NodeSpec.id` (`ElementId`, matching `PageId`/`AnchorId` syntax, uncollapsed in `inspect.rs`). Use 0-based positional indices (plus `sankey`'s unique `node_id` / `(source_id, target_id)`) as canonical core targets in `f10-core` (`16`-variant `ChartTarget` + `TableHeaderRow`/`TableBodyRow`/`TableColumn` + `ListItem` + `DiagramConnector`/`DiagramBusBranch`/`DiagramConnectorLabel`), resolving ergonomic name-based TS selectors against `CompiledDocument::targets()` during Stage 3 `check` (failing fast on unknown/ambiguous names). Embed tags inside `ChartPrimitive::Tagged { tag, children }` (unwrapped by `as_text_mut()`, transparent pass-through in PDF/PPTX, carried onto deferred `PrimaryLabelEntry` backdrops).
- **Unified stroke reveal, `f10-core` raster facade & opaque/gate invariants (verified by Probe 4):** Use geometric arc-length `Path` truncation for solid strokes and `Path::dash()`-once + geometric truncation for dashed/dotted strokes (`0 px` dash drift, `0` offscreen masks); split `LaidOutConnector::Bus.crossbar` at the trunk junction for fan-out draws; clip `LaidOutVerticalRule` to visible table row Y-bands; filter `typewriter` by logical `ShapedGlyph.text_range` while advancing `cur_x` over unrevealed visual glyphs for RTL parity. Wrap `CompiledDocument` internals in `Arc<CompiledInner>` so `CompiledDocument::raster_session()` enforces Pass 3 `EMIT_BLOCKED` (`EmitTarget::Raster`, no `force` bypass) and returns an owned `'static + Send + Sync` `RasterSession` (`render_frame`, `render_transition`, `render_png`) cleanly bridgeable to `f10-wasm`, always initializing the canvas opaque (`Page.fill` over `#FFFFFF` so premultiplied RGBA == straight FFmpeg `rgba`), broadening `BoundImageAsset.raw_bytes` + raster decoders with `decode_png_pixels`, and sharing `exif_image_transform`.
- **Action lifecycle, concurrent beats & cross-page transitions:** Beats accept canonical `actions: Action[]` evaluated concurrently. Entrance actions start hidden at `t = sceneStart` and persist at resting state (`p = 1.0`, at most one entrance per target per scene, zero coupled global progress bleed); attention actions (`highlight`, `emphasisBox`, `focusRow`, `pulse`) default to beat-scoped (`until: "nextBeat" | "sceneEnd"`, releasing over `~0.25s` or cross-fading directly into consecutive spotlight targets); `kenBurns` defaults to scene-scoped (`tStart` through `sceneEnd`). `fade`/`slide` transitions (`default 0.35s`) composite inside Rust `RasterSession` over the trailing portion of the outgoing scene's final `pauseAfter` (`finalPause >= transitionDuration`) with stationary `outerBar` chrome.
