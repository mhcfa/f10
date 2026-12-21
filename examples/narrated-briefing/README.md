# Vespera Cloud — Q4 FY26 Narrated Executive Briefing (`f10`)

4-scene single-source 16:9 (`960×540pt`) narrated briefing built directly on public `"f10-engine"` and `"f10-engine/video"` APIs using bundled Latin fonts only (`Instrument Sans`, `Newsreader`, `JetBrains Mono`) and zero external image or audio files. The same slides export cleanly to static PDF, editable PPTX, and narrated MP4 with `.srt`/`.vtt` subtitle sidecars.

## Files

- `slides.ts` — 4-page 16:9 `DocumentSpec` with standard document layout (`28×40pt` margins) and zero caption gutters or video-only chrome.
- `storyboard.ts` — 4-scene, 11-beat `StoryboardSpec` exercising all 7 motion actions (`reveal`, `revealRows`, `revealChart`, `draw`, `highlight`, `emphasisBox`, `zoom`), page-level node spotlighting (`highlight(target.node(...))`) composed with `zoom` and sub-target highlights, `pronunciations` acronym expansion plus a verbatim `say` escape hatch, consecutive `zoom` A → B panning and outgoing zoomed transitions, smooth `zoom` release, and `fade` / `slide` / `cut` transitions.

## Scenes

| Scene                            | Page ID                 | Visuals & Motion Highlights                                                                                                                                                                                                                                                       |
| :------------------------------- | :---------------------- | :-------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| **1. Revenue Scale**             | `revenue-mix`           | `stackedArea` (`FY23`–`FY26` ARR with `$400M` `referenceLine`), 2 KPI cards, `revealChart` plot-box wipe, `draw` divider rule, zero-flash series `highlight` cross-fade, `emphasisBox`, outgoing `fade`                                                                           |
| **2. Profitability**             | `ebitda-bridge`         | Full-width `varianceBridge` (`$68M` → `$112M`) with `+65% YoY` `growthArrow` drawn explicitly on Beat 2, consecutive `bridgeStep` spotlights, verbatim `say` override, outgoing `slide(left)`                                                                                     |
| **3. Platform & Unit Economics** | `platform-architecture` | Native 3-tier `diagram` (`edge` + `bus` + attached badges), `unit-table` (`revealRows` + row `highlight`), `sla-list` (`revealRows`), consecutive `zoom` A → B pan + zero-flash page-level spotlight (`panel-diagram` → `metrics-card`) held zoomed across outgoing `slide(left)` |
| **4. Capital & FY27 Outlook**    | `capital-outlook`       | `$180M` FY27 CapEx `donut` (`labelPlacement: "outside"`), `zoom` + page-level `highlight(target.node("donut-card"))` + slice `highlight`, smooth release into `outlook-guidance` reveal, explicit-rect `emphasisBox` on closing banner, `cut` end                                 |

## Commands

Build `f10` once (`pnpm build`), then audit or render via `./dist/node/bin.js` (requires Node `>=22.18.0`; outputs under `out/` and `.f10-cache/` are gitignored):

```bash
# 1. Audit static layout geometry (zero diagnostics)
./dist/node/bin.js check examples/narrated-briefing/slides.ts -f summary

# 2. Audit slides, captions, targets, and pacing offline (FFmpeg-free, keyless)
./dist/node/bin.js video check \
  examples/narrated-briefing/slides.ts \
  examples/narrated-briefing/storyboard.ts \
  --estimate

# 3. Render fast 720p @ 15fps draft MP4 + .srt/.vtt sidecars (requires ffmpeg)
./dist/node/bin.js video render \
  examples/narrated-briefing/slides.ts \
  examples/narrated-briefing/storyboard.ts \
  --draft --estimate \
  -o examples/narrated-briefing/out/briefing-draft.mp4 \
  --srt examples/narrated-briefing/out/briefing-draft.srt \
  --vtt examples/narrated-briefing/out/briefing-draft.vtt

# 4. Render 1080p @ 30fps narrated MP4 with Gemini TTS (requires GEMINI_API_KEY + ffmpeg)
./dist/node/bin.js video render \
  examples/narrated-briefing/slides.ts \
  examples/narrated-briefing/storyboard.ts \
  -o examples/narrated-briefing/out/briefing.mp4 \
  --srt examples/narrated-briefing/out/briefing.srt \
  --vtt examples/narrated-briefing/out/briefing.vtt

# 5. Export the same slides as static PDF or editable PPTX
./dist/node/bin.js render examples/narrated-briefing/slides.ts \
  -o examples/narrated-briefing/out/briefing.pdf

./dist/node/bin.js render examples/narrated-briefing/slides.ts \
  -o examples/narrated-briefing/out/briefing.pptx
```
