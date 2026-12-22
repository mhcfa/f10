# Vela Orbital — 16:9 Kinetic Keynote Showcase (`f10-engine/video`)

6-slide (`960x540pt` -> `1920x1080 @ 30fps`) video-first keynote briefing demonstrating the full `"f10-engine/video"` motion vocabulary alongside clean single-source PDF and editable PPTX output, using bundled Latin fonts only and three pure-vector SVG assets (`assets/`).

## Highlights

- **Dual-theme contrast:** Alternates deep-space `obsidian` slides (`cover`, `trajectory`, `architecture`, `roadmap`) with warm editorial `paperLight` slides (`energy-flow`, `economics`), showcasing both dark-theme `Screen` and light-theme `Multiply` `emphasisBox({ fillBlend: "auto" })` washes plus dark and light `SpotlightSpec` dimming.
- **Multi-layer SVG animation:** Opens with whole-SVG `draw` (`fillMode: "traceThenFill"`, `order: "sequential"`) on `vela-mark-dark.svg` (`cover-mark`) and multi-layer `target.svgElement` choreography on `orbital-constellation.svg` (`cover-art`)—keeping `space-halo`, `starfield`, and `planet-body` visible from frame 0 while progressively drawing `telemetry-dial`, `planet-grid`, `planet-rim`, `back-orbits`, `primary-ring`, `constellation-nodes`, and `laser-mesh` across both `traceThenFill`/`fade` and `sequential`/`parallel` modes (with zero-drift dashed orbits), fading `ground-beacons` via `reveal`, and pairing KPI cards with named satellite nodes via cross-fading page spotlights, circular `emphasisBox` reticles, and multi-target `zoom`.
- **All 7 motion actions:** `reveal` (`up`/`left`/`none` including `svgElement`), `revealRows` (both `table` with `includeHeader: true` and `list`), `revealChart` across 5 distinct chart choreographies (`multiScenarioLines`, `donut`, `sankey`, `varianceBridge`, `footballField`), `draw` (`hRule`, whole-SVG & `svgElement`, `callout` leader, `growthArrow`, `referenceLine`, and native `diagram` `edge` + `bus` + `corridorRoute`), `highlight` (page spotlights mixing `node` + `svgElement` + sub-target dimming + `targets[]` + `tableCell` pairs + `diagramAnchor`/`diagramBusBranch`/`diagramConnector` + fractional `at`/`untilAt`), `emphasisBox` (`box`, `underline`, `wash` on nodes, `svgElement`s, table cells, diagram anchors, and inline `span({ id })`), and `zoom` (node framing, mixed `node` + `svgElement` union framing, intra-beat fractional `rect` pan with mid-beat release, and multi-target `diagramAnchor` union framing).
- **All 3 transition types:** `fade`, `slide` (`left`, `up`), and `cut`.

## Commands

Build `f10` once (`pnpm build`), then run via `./dist/node/bin.js` (requires Node `>=22.18.0`; outputs under `out/` are gitignored):

```bash
# Audit static 16:9 layout geometry & diagnostics
./dist/node/bin.js check examples/orbital-keynote/slides.ts -f summary

# Render static PDF & editable PPTX from the exact same slides
./dist/node/bin.js render examples/orbital-keynote/slides.ts -o examples/orbital-keynote/out/orbital-keynote.pdf
./dist/node/bin.js render examples/orbital-keynote/slides.ts -o examples/orbital-keynote/out/orbital-keynote.pptx \
  --font-map "Instrument Sans=Calibri" --font-map "Newsreader=Times New Roman" --font-map "JetBrains Mono=Cascadia Mono"

# Audit storyboard targets, pacing & CFR timeline offline (no ffmpeg)
./dist/node/bin.js video check \
  examples/orbital-keynote/slides.ts \
  examples/orbital-keynote/storyboard.ts \
  --estimate --warn-unreferenced-targets

# Fast 720p draft MP4 + .srt/.vtt sidecars (keyless, requires ffmpeg)
./dist/node/bin.js video render \
  examples/orbital-keynote/slides.ts \
  examples/orbital-keynote/storyboard.ts \
  --draft --estimate \
  -o examples/orbital-keynote/out/orbital-keynote-draft.mp4 \
  --srt examples/orbital-keynote/out/orbital-keynote-draft.srt \
  --vtt examples/orbital-keynote/out/orbital-keynote-draft.vtt

# Full 1920x1080 @ 30fps narrated MP4 with Gemini TTS (requires GEMINI_API_KEY + ffmpeg)
./dist/node/bin.js video render \
  examples/orbital-keynote/slides.ts \
  examples/orbital-keynote/storyboard.ts \
  -o examples/orbital-keynote/out/orbital-keynote.mp4 \
  --srt examples/orbital-keynote/out/orbital-keynote.srt \
  --vtt examples/orbital-keynote/out/orbital-keynote.vtt

# Mix an ambient background music bed with automatic narration ducking (.wav/.mp3/.flac/.m4a)
./dist/node/bin.js video render \
  examples/orbital-keynote/slides.ts \
  examples/orbital-keynote/storyboard.ts \
  --music /path/to/ambient-bed.mp3 \
  --music-volume -6 --music-duck -8 \
  -o examples/orbital-keynote/out/orbital-keynote-music.mp4 \
  --srt examples/orbital-keynote/out/orbital-keynote-music.srt \
  --vtt examples/orbital-keynote/out/orbital-keynote-music.vtt
```
