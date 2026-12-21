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
| **Track 2 — Precision focus & within-beat guidance** | Planned | Within-beat sequential handoffs with fractional timing; `target.tableCell`; ink-drawn `emphasisBox` & highlighter-pen wash; `target.diagramAnchor` & sub-target/multi-target `zoom`; relax `UNREFERENCED_TARGET` | `spec-driven-development` | Rust (`frame.rs`, `raster/`) + TS (`video/`) |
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

## Track 2 — Precision focus & within-beat guidance

- **Within-beat sequential focus (`A -> B -> C` handoffs + fractional beat timing):**
  - Extend `highlight` and `emphasisBox` in `ts/src/video/spec.ts` and `ts/src/video/timeline.ts` with intra-beat sequencing and fractional timing anchored strictly to resolved `speechDurationSec` (mutually exclusive with `delaySec`, staying synced across `--estimate`, Gemini, ElevenLabs, and OpenAI).
  - Generalize `coupleConsecutiveSpotlights` (`ts/src/video/timeline.ts`) to allow intra-beat handoffs (`prev.beatIndex <= cur.beatIndex`) so `A -> B -> C` steps (`Adj. EBITDA -> Free Cash Flow`, `Revenue -> Gross Profit -> EBITDA -> FCF`) reuse zero-flash cross-fade math and eliminate `LONG_STATIC_HOLD` warnings on 8–10s beats.
- **Single-cell table targeting (`target.tableCell(id, { row, column })`):**
  - Add `FrameTarget::TableCell` (with clean `colSpan` semantics) in `crates/f10-core/src/compiler/emit/frame.rs`, per-cell opacity/bbox support in `paint_table_animated` (`crates/f10-core/src/compiler/emit/raster/mod.rs`), and TS `target.tableCell` for `highlight`, `spotlight`, and `emphasisBox`.
  - Keep row-label (column `0`) preservation strictly in the TS storyboard DSL (explicit option or multi-target `highlight`) rather than special-casing column `0` inside `f10-core`.
- **Active visual cues (highlighter-pen wash & ink-drawn `emphasisBox`):**
  - Extend `crates/f10-core/src/compiler/emit/raster/stroke.rs` with arc/cubic Bézier arc-length support (`parse_path` currently rejects `QuadTo`/`CubicTo`, while `rounded_rect_path` emits `cubic_to` corners for `radius > 0`) to draw `emphasisBox` borders/underlines on cue.
  - Add a translucent highlighter-pen fill sweep for targeted rows, cells, or callouts; settle ink-preserving compositing in SDD (`BlendMode::Multiply` over light paper with explicit dark-theme policy vs. behind-content pass, since post-page `SourceOver` washes out dark text).
- **Diagram card/anchor dimming (`target.diagramAnchor(id, anchor)`) & sub-target/multi-target `zoom`:**
  - Export Pass 3b lexical `anchors` (name, rect, optional `elementId`) on `DiagramTargets` (`crates/f10-core/src/compiler/compiled/targets.rs`), lower `FrameTarget::DiagramAnchor` directly to `ResolvedTarget::Node(box_node_id)` in `frame.rs` (zero `paint_diagram` changes; leaves non-anchored lane headers crisp like `ChartRole::Chrome`; define nested-anchor precedence in SDD).
  - Allow `zoom` to frame sub-targets (e.g., `diagramAnchor`) or a multi-target union rect so storyboards never hardcode magic rects (such as Beat `p5-flywheel`'s `rect: { x: 30, y: 342, width: 398, height: 214 }` in `examples/meridian-grid/tearsheet-storyboard.ts`).
- **Relax `UNREFERENCED_TARGET` audit policy (`ts/src/video/resolver.ts`, `ts/src/video/audit.ts`):**
  - Keep `report.unreferencedTargets` populated for programmatic inspection, but make `UNREFERENCED_TARGET` warnings opt-in so one memo (`tearsheet-letter.ts`) maintains a complete reusable semantic ID catalog across multiple storyboards (e.g., 45s executive cut vs. 2-min deep dive).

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
