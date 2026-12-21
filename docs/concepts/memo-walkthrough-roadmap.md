# Dense memo video walkthrough roadmap

Working roadmap on `feat/structured-video` capturing verified frictions and prioritized next increments for walking viewers directly through prose-heavy, fixed-page printed memos (`examples/meridian-grid/tearsheet-letter.ts` + `tearsheet-storyboard.ts`) without building separate slide decks.

## Verified baseline (`tearsheet-letter.ts` + `tearsheet-storyboard.ts`)

- Single-source US Letter (`612x792pt`) equity research tearsheet compiles bit-for-bit identically to PDF and PPTX while driving a 5-scene, 17-beat narrated walkthrough at native `1080x1398 @ 30fps` (`720x932 @ 15fps` draft) with `.srt`/`.vtt` sidecars.
- Rust `SpotlightSpec` pooled-mask compositing keeps unrelated ambient regions rock-steady at `dimOpacity` across intra-page beat switches.
- Visual inspection of `tearsheet-tour.mp4` exposed two categories of friction:
  - **Dimming/focus flashes:** Delayed sub-target highlights (`delaySec: 0.25..0.35` after page spotlight `delaySec: 0`) bounce peer bars/rows/tiles `0.24 -> 1.00 -> 0.30`; independent page-spotlight vs. sub-target dimming pools multiply non-monotonically on exit (`0.30 -> 0.40 -> 0.24` brightening bump when leaving a highlighted chart/table).
  - **Viewer orientation on dense pages:** Static full-beat highlights and portrait-locked zoom leave viewers scanning dense paragraphs, 6-column table rows, and `1.08x`-zoomed full-width exhibits to find the exact figure being narrated.

---

## Prioritized increments

| Track | Status | Scope | Workflow | Layer |
| :--- | :--- | :--- | :--- | :--- |
| **Track 1 — Zero-flash dimming & storyboard polish** | **Done** | Cross-pool effective-visibility compensation; remove `tearsheet-storyboard.ts` sub-target stagger & page-turn un-dim bounce | Direct execution | Pure TS (`ts/src/video/timeline.ts`, `examples/meridian-grid/`) |
| **Track 2 — Precision focus & within-beat guidance** | **Done** | Within-beat fractional `at`/`untilAt` & `targets[]`; `target.tableCell`; Bézier ink-drawn `emphasisBox` (`box`/`underline`/`wash` + `Auto` luminance blend); `target.diagramAnchor` & sub-target/multi-target `zoom`; opt-in `UNREFERENCED_TARGET` | `spec-driven-development` | Rust (`ingest/`, `bind/`, `targets.rs`, `frame.rs`, `raster/`) + TS (`video/`, `cli/`) |
| **Track 3 — Widescreen memo framing & inline prose highlighting** | **Done** | Canvas-aspect camera framing (`CameraSpec`) with unified MediaBox clipping; inline `span({ id })` line-rect targeting, seam-free multi-rect prose highlighter/underline/spotlight | `spec-driven-development` | Rust (`spec/`, `text/`, `targets.rs`, `frame.rs`, `raster/`) + TS (`builders`, `video/`) |

---

## Track 1 — Zero-flash dimming & storyboard polish (Done)

- **Cross-pool effective-visibility compensation (`ts/src/video/timeline.ts`):**
  - Cause: `paint_spotlight` (`crates/f10-core/src/compiler/emit/raster/mod.rs`) paints the page-fill wash over already-dimmed sub-targets, making effective ink visibility multiplicative (`V_eff = V_page * O_peer`). Independent ramps produce a `0.40` brightening bump on both entry and exit (`0.62 * 0.65`), while naively holding sub-target dim across page wash causes a `0.072` dark dip (`0.24 * 0.30`).
  - Done: Coupled incoming sub-target `effectiveRampInSec` to enclosing cross-fading page spotlight cutouts (`coupleSubTargetSpotlightsWithPage`), evaluated page `spotlight` before all 5 sub-target pools (chart data/mark, table row/col, list item, diagram connector/branch/label), and compensated peer opacity via `compensatePoolDim` so `V_eff` moves strictly monotonically (`0.24 -> 0.30` and `0.30 -> 0.24`) with zero bright flash, zero dark dip, and zero Rust changes.
- **Storyboard timing cleanup (`examples/meridian-grid/tearsheet-storyboard.ts`):**
  - Done: Aligned sub-target `highlight` and Beat 0 scene-entry `delaySec` to `0` across all 5 scenes (preserving resting `{}` opening frames) and switched final beats on Scenes 0–3 to `until: "sceneEnd"` to eliminate outgoing page-turn un-dim bounces.
  - Verified visually on re-rendered `examples/meridian-grid/out/tearsheet-tour.mp4` (`1080x1398 @ 30fps`, `377` unique units down from `413`); kept Gemini `voice` unchanged (Gemini TTS uses `voice.style` rather than `voice.speed`, avoiding cache invalidation).

---

## Track 2 — Precision focus & within-beat guidance (Done)

- **Within-beat fractional focus & multi-target `targets[]` (`ts/src/video/{spec,builders,resolver,timeline}.ts`):**
  - Done: Added `at` (`[0, 1)`) and `untilAt` (`(0, 1]`) anchored strictly to `speechDurationSec` (mutually exclusive with `delaySec`; `untilAt` mutually exclusive with `until`) on `highlight` and `emphasisBox`, window-overlap-aware same-beat `CONFLICTING_ACTION`, cohort-keyed (`${beatIndex}:${tStart}`) zero-flash intra-beat coupling across `coupleConsecutiveSpotlights`, `ACTION_EXCEEDS_BEAT` clamped to `Math.min(endSec, transitionStartSec)`, and multi-target `targets[]` on `highlight` and `zoom`.
- **Single-cell table targeting (`crates/f10-core/src/compiler/{compiled/targets.rs,emit/frame.rs,emit/raster/mod.rs}`, `ts/src/video/`):**
  - Done: Added `TableSection::{Body, Header}`, `FrameTarget::TableCell` with `colSpan`-owning canonicalization and duplicate rejection, `TableCellTargetInfo` + page-space `rect`s on `TableTargets`, multiplicative per-cell overrides and cell-scaled interior vertical rules in `paint_table_animated`, TS `target.tableCell(id, { row, column, section? })`, and a unified top-down relative-opacity row+cell spotlight pool keeping table headers crisp at `1.0` with zero dark dips on cross-row switches (`col 0` preservation authored cleanly via `targets[]`).
- **Bézier `stroke.rs` & ink-drawn `EmphasisBox` (`crates/f10-core/src/compiler/emit/{frame.rs,raster/{stroke,paint,mod}.rs}`, `ts/src/video/`):**
  - Done: Restored adaptive 5-point Gauss-Legendre + De Casteljau `QuadTo`/`CubicTo` arc-length measurement, truncation, and cached closed-contour wrap-dashing (`0 px` dash drift) in `stroke.rs`.
  - Done: Extended `EmphasisBox` with `EmphasisStyle::{Box, Underline, Wash}`, `EmphasisFillBlend::{Auto, Multiply, Screen, SourceOver}` (resolving `Auto` from `Page.fill` WCAG sRGB relative luminance: `< 0.5 -> Screen`, `>= 0.5 -> Multiply`), direct alpha-scaled blend fills preserving `alpha == 255` through release fades, and progressive `progress` entry (`durationSec` default `0.35s`, `easeOutCubic`) + opacity dissolve on release (`defaults.emphasisWashColor` default `"#F5C54259"`).
- **Diagram lexical anchors & sub-target/multi-target `zoom` (`ingest/`, `bind/`, `layout/diagram.rs`, `targets.rs`, `frame.rs`, `ts/src/video/`):**
  - Done: Persisted Pass 1 AST-pre-order `anchors: IndexMap<AnchorId, NodeId>` on `ValidatedDiagram` -> `BoundDiagram`, exported `DiagramTargets.anchors` (`name`, `rect`, `elementId?`, `parentAnchor?`), lowered `FrameTarget::DiagramAnchor` directly to `ResolvedTarget::Node`, added TS `target.diagramAnchor` with independent anchor-pool top-down nested-anchor visibility and `elementId` canonicalization, and enabled single/multi-target union `zoom` across `node`, `diagramAnchor`, `tableHeaderRow`, `tableBodyRow`, `tableColumn`, `tableCell`, `listItem`, and `diagramConnectorLabel`.
- **Opt-in `UNREFERENCED_TARGET` & tearsheet showcase (`ts/src/video/{resolver,audit}.ts`, `ts/src/node/{video/config,cli/video}.ts`, `examples/meridian-grid/tearsheet-storyboard.ts`):**
  - Done: Kept `report.unreferencedTargets` populated unconditionally while gating `UNREFERENCED_TARGET` warnings behind `thresholds.warnUnreferencedTargets` (default `false`) and CLI `--warn-unreferenced-targets` on `f10 video check` and `f10 video render`.
  - Done: Upgraded `examples/meridian-grid/tearsheet-storyboard.ts` to remove Beat `p5-flywheel`'s hardcoded `rect` (using multi-target `diagramAnchor` `zoom` + anchor dimming) and showcase fractional `at`/`untilAt` handoffs, `target.tableCell` with col-`0` preservation, and ink-drawn `"box"` / `"underline"` / `"wash"` cues (`0` errors, `0` warnings).

---

## Track 3 — Widescreen memo framing & inline prose highlighting (Done)

- **Canvas-aspect camera framing (`crates/f10-core/src/compiler/emit/{frame.rs,raster/mod.rs}`, `ts/src/video/timeline.ts`):**
  - Done: Threaded target viewport `(vp_w, vp_h)` into `validate_frame_state` / `validate_camera` and updated `paint_page_params` / `render_transition` with canvas-aspect `(eff_scale, view_x, view_y)` framing, unified zoomed MediaBox clipping (steady outer `Canvas` mattes, camera-mapped `LinearGradient` `Page.fill`, fractional `Scale` edge preservation), and `CAMERA_ZOOM_EPS` (`1e-4`) ULP headroom at `maxZoom = 64` while keeping `CameraSpec` JSON unchanged and resting `zoom == 1.0` bit-identical.
  - Done: Switched TS `solveVideoTimeline` camera keyframes to canvas-aspect `CameraPose { cx, cy, zoom }` with geometric `zoom` interpolation and lossless in-page `CameraRect` serialization.
- **Inline prose phrase & number highlighting (`span({ id })`):**
  - Done: Added `SpanId`, `ErrorCode::DuplicateSpanId` (`43` core / `47` TS error codes synced across `f10-core`, `f10-wasm`, and `ts/src/errors.ts`), optional `id` and `#[serde(default)] style` on `InlineSpec::Span` across `text` (including diagram connector labels), `list` items, and `table` cells, and zero-split Pass 2 `InlineRunSink` UTF-8 byte-range capture into `BoundPage.spans` preserving bit-for-bit identical PDF and PPTX bytes.
  - Done: Added per-run `ascent`/`descent` on `ShapedGlyphRun`, shared post-shaping `extract_span_rects` (visible-width whitespace clamping, styled-run coalescing, BiDi disjoint fragments, cross-boundary ligatures), `SpanTargetInfo` on `PageTargets.spans` (strictly decoded in TS `runtime.ts`), and `FrameTarget::Span` in `EmphasisBox` / `SpotlightCutout` (rejected in `overrides`) with single pooled-mask multi-rect `Wash`/`Box` fills, multi-subpath sequential `Underline`/`Box` strokes, and single-path `SpotlightCutout` compositing.
  - Done: Added `SpanOptions` on `span()`, 28th `target.span(id)` selector across `emphasisBox`, `highlight` (single, `targets[]`, mixed `node`+`span`), and `zoom` (union bbox), tighter inline span padding/radius defaults (`1.5`/`2.0`, `1.0` for `underline`), and updated `examples/meridian-grid/{tearsheet-letter,tearsheet-storyboard}.ts` (5 wrapped prose spans, relaxed single-column `maxZoom` caps so `16/17` beats go full-bleed on `1920x1080` with horizontal column pans; verified on re-rendered `tearsheet-tour-16x9.mp4` and `tearsheet-tour.mp4`).

---

## Follow-up items

- **Diagram dimmed-connector bleed-through & bus crossbar spans (Done — `direct execution`; `crates/f10-core/src/compiler/emit/raster/{mod.rs,paint.rs,stroke.rs}`):**
  - Cause: `paint_diagram` draws connector strokes before connector label pills; dimming both independently via `opacity < 1` makes opaque pill backgrounds semi-transparent so the underlying stroke bleeds through (amplified when `paint_bus_connector_animated` leaves the full horizontal bus crossbar at `1.0` while only one `busBranch` is highlighted).
  - Done: Added pooled-mask dimmed opaque connector-label knockout (`k = (ov_op / owner_op).clamp(0, 1)`, skipped at resting `ov_op == 1` and `ov_op == 0`, preserving `child -> all connectors -> all labels` z-order, `Transform2D`, and smooth independent label fades) and bus tree max-opacity propagation across horizontal/vertical crossbar sub-spans and trunk (`0 px` dash drift via `paint_bus_crossbar_params`, ascending opacity layers preventing T-junction double-paint); verified on Rust/WASM/TS suites and visually on `p5-arch-diagram` frames (`resting` byte-identical).
- **Optical camera dolly interpolation & matte-aware mid-flight framing (Done — `direct execution`; `crates/f10-core/src/compiler/emit/frame.rs`, `ts/src/video/timeline.ts`):**
  - Cause: Visual review of `16:9` corner zooms from resting/slide views (`p2-scenarios`, `p5-stack`, `p1-call`) exposed two compounding artifacts: (1) linear `(cx, cy)` paired with geometric `zoom` overshoots vertically and reverses direction (`pageTop` bounces `0 -> -144px -> -72px` on `p5-stack`, `0 -> -155px -> -137px` on `p2-scenarios`, and `0 -> -59px -> 0` on `p1-call`, plus up to `49px` overshoots on `11/17` beats in portrait `1080x1398`); (2) forcing `view_x` dead-center while `vw >= pageW` and clamping `view_x >= 0` once `vw < pageW` pushes off-center corner subjects outward (`209px` left on `p5-stack`) until hitting the left canvas edge at `2.30x` and snapping right (`293px`), creating a rigid two-stage L-shaped motion.
  - Done: Generalized `validate_camera` in `frame.rs` to validate and clamp `CameraSpec { rect }` against the resting canvas matte envelope `[rest_x0, rest_x1] x [rest_y0, rest_y1]` with strict page intersection (zero schema change; `raster/mod.rs` already clipped asymmetric mattes cleanly and matching-aspect/`Scale` bounds remain `[0, page]`), and updated `ts/src/video/timeline.ts` to represent `CameraPose` by `{ viewX, viewY, zoom }`, keep settled keyframes strictly centered/in-page, interpolate `(viewX, viewY)` with numerically stable reciprocal-zoom weight `alpha = expm1(-e * L) / expm1(-L)` (`e` for equal-zoom pans), and emit exact canvas-aspect `CameraRect` viewports; verified exact straight screen trajectories (`< 1.2e-4 px` deviation, `< 4.3e-5 px` edge overshoot) across `16:9`, portrait `1080x1398`, `9:16` vertical letterboxing, and E2E WASM rasterization.
- **Intra-beat fractional `zoom` pans (Done — `spec-driven-development`; `ts/src/video/{spec,builders,resolver,timeline}.ts`, `examples/meridian-grid/tearsheet-storyboard.ts`):**
  - Cause: `zoom` enforced at most one action per beat (`CONFLICTING_ACTION`) and omitted fractional `at`/`untilAt` handoffs (unlike `highlight` and `emphasisBox`), preventing smooth left-to-right pans across full-width exhibits (e.g., 5-stage Sankey, peer tables, wide treemaps) and mid-beat zoom-out releases within a single spoken beat without splitting TTS narration.
  - Done: Added optional fractional `at` (`[0, 1)`) and `untilAt` (`(0, 1]`, `at < untilAt`, mutually exclusive with `until`/`delaySec`) to `zoom` via a shared `normalizeAttentionTiming` helper in `builders.ts`, switched `attentionConflictSpec` (`case "zoom"`) to window-overlap detection (`keys: ["zoom"]`, keeping `delaySec` single-zoom-per-beat), routed `zoom` through `resolveAttentionWindow` and generalized `compileCameraSegments` (`Number.isFinite(z.relStart)` + `actionIndex` tie-breaker) for zero-bounce abutting `A -> B -> C` pans, mid-beat releases, gapped re-zooms, and `C0`-continuous mid-flight interrupts (zero Rust/WASM changes; chart sub-targets stay out of `zoom` scope), and upgraded `examples/meridian-grid/tearsheet-storyboard.ts` (`p3-sankey-flow` 3-stop horizontal `rect`-slice pan + `p3-unit-econ` semantic `node -> span` pan; verified on `1080x1398` and `1920x1080` with `0` errors / `0` warnings / `0` unreferenced targets).
