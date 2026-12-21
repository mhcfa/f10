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
| **Track 3 — Widescreen memo framing & inline prose highlighting** | Planned | Canvas-aspect camera framing (`CameraSpec`); inline `span({ id })` line-rect targeting and prose highlighter/underline | `spec-driven-development` | Rust (`spec/`, `text/`, `targets.rs`, `frame.rs`, `raster/`) + TS (`builders`, `video/`) |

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

## Track 3 — Widescreen memo framing & inline prose highlighting

- **Canvas-aspect camera framing (`crates/f10-core/src/compiler/emit/frame.rs`, `raster/mod.rs`, `ts/src/video/timeline.ts`):**
  - Today `validate_camera` locks camera viewport aspect ratio to the page (`612:792`) and `paint_page_params` clips to the resting matted page box—capping zoom on `548pt` full-width exhibits at ~`1.08x` in portrait and trapping `16:9` zoom inside the central pillarbox strip.
  - Decouple `CameraSpec` viewport aspect from page aspect (framing against output canvas dimensions) and clip rendered page ink to the camera-transformed page MediaBox so `16:9` (`1920x1080`) zooms ~`2.5x` edge-to-edge on full-width Peer Comps tables, 5-stage Sankeys, and diagrams while pulling back cleanly to the portrait Letter page.
  - Interpolate camera motion in canvas-aspect viewport `(cx, cy, logScale)` space (not raw mismatched-aspect rects) to avoid velocity kinks when switching between height-limited full-page and width-limited exhibit views.
- **Inline prose phrase & number highlighting (`span({ id })`):**
  - Allow optional `id` on `InlineSpec::Span` (`crates/f10-core/src/spec/node.rs`, `compiler/bind/`, `targets.rs`)—covering `text`, `list` items, and `table` cells uniformly.
  - Extract wrapped per-line bounding rects post-shaping from `ShapedGlyph.text_range` (`crates/f10-core/src/text/mod.rs`) without splitting `parley` shaping runs so kerning, ligatures, and PDF/PPTX bytes remain bit-for-bit identical (and nested span IDs work cleanly).
  - Generalize `resolve_emphasis_region_bbox` (`crates/f10-core/src/compiler/emit/raster/mod.rs`) from a single rect to multi-rect geometry so wrapped multi-line spans paint per-line highlighter bars, underlines, or spotlight cutouts (`"$4.1B (14.8 GWh)"`, `"3.3x EV/EBITDA discount"`).

---

## Follow-up polish (direct execution)

- **Diagram dimmed-connector bleed-through & bus crossbar spans (`crates/f10-core/src/compiler/emit/raster/{mod.rs,stroke.rs}`):**
  - Cause: `paint_diagram` draws connector strokes before connector label pills; dimming both independently via `opacity < 1` makes opaque pill backgrounds semi-transparent so the underlying stroke bleeds through (amplified when `paint_bus_connector_animated` leaves the full horizontal bus crossbar at `1.0` while only one `busBranch` is highlighted).
  - Fix: Knock out / clip connector strokes under opaque connector label pill rects (or composite each connector with its attached label pills inside one shared opacity layer), and dim horizontal/vertical bus crossbar sub-spans according to the max opacity of the branches they feed.
