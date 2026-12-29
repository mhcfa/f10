# Motion Showcase — Silent Animation & Choreography Catalog (`f10-engine/video`)

9-slide (`960x540pt` -> `1920x1080 @ 30fps`) silent video catalog demonstrating every animation styling, draw-on variant, multi-target `targets[]` choreography, and slide-to-slide vector morph supported by `"f10-engine/video"` using explicit `beat.durationSec`, bundled Latin fonts only, and one pure-vector SVG in `assets/`.

## Scenes & Variants Covered

1. **01 · Sankey Path Choreography (`sankey-paths`, `paperLight`):** `revealChart` on `target.sankeyPath` (hop-by-hop node scale -> link wipe), concurrent `targets: [pathA, pathB]` (`staggerSec: 0`) with DAG-frontier anchor skipping, unit `reveal({ targets: [pathC, pathD], from: "left" })`, granular `sankeyLink` cross-link wipes, union-deduplicated `highlight`, multi-`sankeyPath` union `zoom` with zero-bounce pan to a downstream path, and `emphasisBox` on `sankeyNode`.
2. **02 · Sankey Entrance Variants (`sankey-variants`, `obsidian`):** Side-by-side comparison of whole-chart `revealChart(target.node)` (stage wave + skip-stage link wipe) vs. explicit `targets[]` assembly (`sankeyStage` -> `sankeyNode` -> prioritized `sankeyLink`).
3. **03 · Diagram Granular Draw-Out (`diagram-staged`, `obsidian`):** Interleaved `reveal(targets[diagramAnchor])`, `draw(targets[diagramConnector])` across solid/elbow/dotted/dashed-corridor edges, explicit `reveal` ownership of a named connector label, staged `draw(targets[diagramBusBranch])` progressive trunk + crossbar-arm + drop reveals, and `diagramAnchor` / `diagramBusBranch` / `diagramConnector` peer dimming.
4. **04 · Whole-Diagram Bus Fan-Out & Camera Kinematics (`diagram-bus-camera`, `paperLight`):** Horizontal `bus` whole-diagram `draw` (smooth trunk -> vertical crossbar junction-split fan-out -> simultaneous drops) paired with pre-framed `zoom({ durationSec: 0 })` on incoming transition entry, mid-scene hard cuts (`durationSec: 0`), and optical dolly release.
5. **05 · SVG Draw-On Matrix (`svg-draw-matrix`, `obsidian`):** Live 2×2 side-by-side matrix of all 4 SVG `draw` combinations (`traceThenFill`/`fade` × `sequential`/`parallel`) plus per-layer `target.svgElement` `targets[]` staggered draw (with zero-drift dashed orbit) and multi-element `highlight` + circular `emphasisBox`.
6. **06 · Chart Choreography & Mixed `targets[]` (`chart-choreography`, `paperLight`):** Side-by-side `stackedTimelineBars` (`order: "category"` vs. `"series"`), mixed-preset `revealChart({ targets: [stackedArea, groupedTreemap] })`, stroke-mark `draw({ targets: [referenceLine, callout] })`, mixed-target `zoom({ targets: [treemapGroup, span] })`, and light-theme `Multiply` `emphasisBox({ style: "wash" })`.
7. **07 · Entrances, Rules, Rows & Emphasis (`entrances-and-emphasis`, `obsidian`):** All 5 `reveal` directions (`up`, `down`, `left`, `right`, `none`), arrowed `hRule` `draw(targets[])` across solid/dashed/dotted strokes, `revealRows({ targets: [table, list] })` with `tableCell` `highlight`, and all 3 `emphasisBox` styles (`box`, `underline`, `wash` with dark-theme `Screen` auto-blend) on blocks and wrapped multi-line `span({ id })`.
8. **08 · Slide-to-Slide Vector Morph Overview (`morph-overview`, `paperLight`):** Pairs `transition: { type: "morph", durationSec: 0.7 }` across 4 matched 1:1 `NodeSpec.id` vector actors (`box(clip: true)` card, whole-SVG `emblem`, `text` headline, and arrowed `hRule`) while unmatched headers and sidebars dissolve cleanly.
9. **09 · Slide-to-Slide Vector Morph Detail (`morph-detail`, `obsidian`):** Completes the light-to-dark morph (headline ink flip, rounded clipped card fill/stroke/size change, hero-scale SVG emblem, and widened cyan arrow rule), adding attention-only `highlight` + `emphasisBox` on `#morph-card` after landing (zero `MORPH_TARGET_HIDDEN_ON_ENTRY`) while keeping action-free matched actors clean under `UNREFERENCED_TARGET` accounting.

## Commands

Build `f10` once (`pnpm build`), then run via `./dist/node/bin.js` (outputs under `out/` are gitignored):

```bash
# Audit static 16:9 layout geometry & diagnostics
./dist/node/bin.js check examples/motion-showcase/slides.ts -f summary

# Audit silent storyboard targets, pacing & CFR timeline offline (no ffmpeg)
./dist/node/bin.js video check \
  examples/motion-showcase/slides.ts \
  examples/motion-showcase/storyboard.ts

# Fast 720p silent draft MP4 (requires ffmpeg)
./dist/node/bin.js video render \
  examples/motion-showcase/slides.ts \
  examples/motion-showcase/storyboard.ts \
  --draft \
  -o examples/motion-showcase/out/motion-showcase-draft.mp4

# Full 1920x1080 @ 30fps silent MP4
./dist/node/bin.js video render \
  examples/motion-showcase/slides.ts \
  examples/motion-showcase/storyboard.ts \
  -o examples/motion-showcase/out/motion-showcase.mp4
```
