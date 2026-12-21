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

| Track | Scope | Workflow | Layer |
| :--- | :--- | :--- | :--- |
| **Track 1 — Zero-flash dimming & storyboard polish** | Cross-pool dimming coupling; remove `tearsheet-storyboard.ts` sub-target stagger & page-turn un-dim bounce; optional `voice.speed` tuning | Direct execution | Pure TS (`ts/src/video/timeline.ts`, `examples/meridian-grid/`) |
| **Track 2 — Precision focus & within-beat guidance** | Within-beat sequential handoffs with fractional timing; `target.tableCell`; ink-drawn `emphasisBox` & highlighter-pen wash; `target.diagramAnchor`; relax `UNREFERENCED_TARGET` | `spec-driven-development` | Rust (`frame.rs`, `raster/`) + TS (`video/`) |
| **Track 3 — Widescreen memo framing & inline prose highlighting** | Canvas-aspect camera framing (`CameraSpec`); inline `span({ id })` line-rect targeting and prose highlighter/underline | `spec-driven-development` | Rust (`spec/`, `text/`, `targets.rs`, `frame.rs`, `raster/`) + TS (`builders`, `video/`) |

---

## Track 1 — Zero-flash dimming & storyboard polish

- **Cross-pool exit & entry coupling (`ts/src/video/timeline.ts`):**
  - Outgoing: When a sub-target `highlight` (`until: "nextBeat"`) releases simultaneously with its enclosing page-spotlight cutout closing, hold the sub-target dim until the page wash completes so effective opacity transitions monotonically (`0.30 -> 0.24`) without the `0.40` midpoint brightening bump.
  - Incoming: When a sub-target `highlight` opens at `delaySec: 0` alongside an opening page-spotlight cutout, match its ramp-in duration to the page cutout cross-fade so non-focused peers stay flat while only the targeted bar/row/tile rises to `1.00`.
- **Storyboard timing cleanup (`examples/meridian-grid/tearsheet-storyboard.ts`):**
  - Align sub-target `highlight` `delaySec` to `0` (matching the enclosing page spotlight) across all beats.
  - Smooth Beat 1 page-entry and final-beat page-turn spotlight behavior (evaluate `delaySec: 0` entry and/or `until: "sceneEnd"` across outgoing slide transitions).
  - Optionally tune `voice.speed` (e.g., `1.1–1.15`) so real Gemini TTS `Kore` pacing lands cleanly within the `120s` budget.

---

## Track 2 — Precision focus & within-beat guidance

- **Within-beat sequential focus (`A -> B -> C` handoffs + fractional beat timing):**
  - Extend `highlight` and `emphasisBox` in `ts/src/video/spec.ts` and `ts/src/video/timeline.ts` to support intra-beat sequencing (`durationSec` / sequential release) and fractional beat timing (e.g., `at: 0.45` of resolved beat audio duration, staying synced across `--estimate`, Gemini, ElevenLabs, and OpenAI).
  - Enables stepping `Adj. EBITDA -> Free Cash Flow` on Table 1 or `Revenue -> Gross Profit -> EBITDA -> FCF` across the Sankey inside one narrated sentence without extra TTS pauses, and resolves `LONG_STATIC_HOLD` warnings on 8–10s beats.
- **Single-cell table targeting (`target.tableCell(id, { row, column })`):**
  - Add `FrameTarget::TableCell` in `crates/f10-core/src/compiler/emit/frame.rs`, per-cell opacity/bbox support in `paint_table_animated` (`crates/f10-core/src/compiler/emit/raster/mod.rs`), and TS `target.tableCell` for `highlight`, `spotlight`, and `emphasisBox`.
  - Add optional row-label (column `0`) preservation when highlighting a `tableColumn` so column spotlights stay readable without manual multi-column workarounds.
- **Active visual cues (highlighter-pen wash & ink-drawn `emphasisBox`):**
  - Reuse `crates/f10-core/src/compiler/emit/raster/stroke.rs` arc-length stroke reveal to draw `emphasisBox` borders/underlines on cue.
  - Add a translucent highlighter-pen fill sweep behind targeted rows, cells, or callouts as a stronger active-focus signal than static dimming alone.
- **Diagram card/anchor dimming (`target.diagramAnchor(id, anchor)`):**
  - Expose Pass 3b resolved `anchor` boxes inside `diagram` as a dimming pool so `highlight` dims non-active diagram cards alongside non-active connectors without washing out connecting arrows.
- **Relax `UNREFERENCED_TARGET` audit policy (`ts/src/video/resolver.ts`, `ts/src/video/audit.ts`):**
  - Make unused `NodeSpec.id` checks opt-in (or non-warning by default) so one memo (`tearsheet-letter.ts`) can maintain a complete reusable semantic ID catalog shared across multiple storyboards (e.g., 45s executive cut vs. 2-min deep dive).

---

## Track 3 — Widescreen memo framing & inline prose highlighting

- **Canvas-aspect camera framing (`crates/f10-core/src/compiler/emit/frame.rs`, `raster/mod.rs`, `ts/src/video/timeline.ts`):**
  - Today `validate_camera` locks camera viewport aspect ratio to the page (`612:792`), capping zoom on `548pt` full-width exhibits at ~`1.08x` in portrait and pillarboxing them in `16:9`.
  - Allow `CameraSpec` framing against the output video canvas aspect ratio so a `16:9` (`1920x1080`) walkthrough zooms ~`2x` edge-to-edge on full-width Peer Comps tables, 5-stage Sankeys, and diagrams while pulling back cleanly to the portrait Letter page on warm paper.
- **Inline prose phrase & number highlighting (`span({ id })`):**
  - Allow optional `id` on inline `span` runs (`crates/f10-core/src/spec/`, `compiler/bind/`, `text/`), emit wrapped per-line run bounding rects from `parley` (`ShapedParagraph`) in `CompiledDocument::targets()`, and paint highlighter-pen fills, underlines, or spotlight cutouts directly over targeted clauses/stats inside dense paragraphs (`"$4.1B (14.8 GWh)"`, `"3.3x EV/EBITDA discount"`) with zero PDF/PPTX layout change.
