# Solstice Energy — Continuous Slide-to-Slide Morph Showcase (`f10-engine/video`)

12-slide (`960x540pt` -> `1920x1080 @ 30fps`) editorial data-storytelling reel demonstrating `f10`'s complete slide-to-slide `transition: "morph"` engine (Specs 1–9) across 11 consecutive morph transitions, using bundled Latin fonts only and two pure-vector SVG marks in `assets/`.

## Narrative & Morph Arc

1. **01 -> 02 (`cover` -> `ranking-2024`, `0.95s`, dark -> light theme flip):** Deep `midnight` gradient cover dissolves into warm `daylight` ivory while `#brand-mark` and `#grid-emblem` SVGs rescale crisply, `#brand-wordmark` glides with direct glyph-run ink interpolation, `#slide-headline` flips ink via physical-align ink-anchor cross-fade, `#accent-rule` widens with its triangle arrowhead, and `#hero-card` (`box(clip: true)`) morphs position, size, radius, fill, and stroke into the editorial sidebar.
2. **02 -> 03 (`ranking-2024` -> `ranking-2030`, `1.15s`, bar rank race + live numeric data-label ticking):** `timelineBars` re-orders clean generation from 2024 to 2030E (`Solar` crosses from #4 to #1, `Wind` climbs to #2) while all five matched bar labels tick live mid-flight (`2,140 -> 6,850`, `2,480 -> 4,720`, `4,350 -> 4,580`, `2,720 -> 3,040`, `420 -> 1,960`), the `4,500 TWh Scale` `referenceLine` stays pinned, and entering `Geothermal` grows from the zero baseline.
3. **03 -> 04 (`ranking-2030` -> `share-donut`, `1.05s`, closed-contour `Rect -> Path` + highlight continuity):** All six 2030E bars bend cleanly into curved annular `donut` wedges (`N = 64` closed-contour morph) while dimmed non-Solar peers brighten back from `from_state` (`0.25 -> 1.0`).
4. **04 -> 05 (`share-donut` -> `cost-growth-bubble`, `1.05s`, closed-contour `Path -> Circle`):** The six curved donut wedges contract into circular `bubble` points flying to their `(LCOE $/MWh, CAGR %)` coordinates sized by 2030E TWh.
5. **05 -> 06 (`cost-growth-bubble` -> `capex-totals`, `0.95s`, Act I -> Act II flip + `exclude`):** Reverses `daylight` -> `midnight` while `exclude: ["slide-headline"]` performs a crisp chapter title cut as `#hero-card`, `#stage-card`, and chrome surfaces glide into Act II.
6. **06 -> 07 (`capex-totals` -> `capex-stacked`, `1.15s`, `pairs` + 1-to-N Rect split + live `DualStyleLive` total ticking):** `pairs: [{ from: "capex-totals-chart", to: "capex-stacked-chart" }]` splits the three 2024 regional bars (`$180B`, `$210B`, `$330B`) vertically via Recursive Guillotine Partition and seam-free `BlendMode::Plus` into nine 2030E stacked technology segments (`Solar`, `Wind`, `Storage`) while paired `StackCategory` total labels tick live (`$180B -> $310B`, `$210B -> $340B`, `$330B -> $540B`) across the `500 -> 600` weight transition and moving-seam separators track segment boundaries.
7. **07 -> 08 (`capex-stacked` -> `capex-region-donut`, `1.15s`, optical dolly camera + `pairs` + N-to-1 Polar contour merge):** Pulls back from an active `APAC` `zoom` + `highlight` (`from_state.camera` optical dolly interpolation) while each region's three stacked bars bend and merge seamlessly into its curved annular `donut` slice (`APAC 45%`, `Europe 29%`, `Americas 26%`) with zero interior seams.
8. **08 -> 09 (`capex-region-donut` -> `capex-grouped`, `1.15s`, `pairs` + 1-to-N Polar contour split):** Each curved annular regional `donut` slice subdivides into three contiguous annular sub-wedges (perimeter-only `sep_stroke` fade, zero fake interior radials) and uncurls into the nine side-by-side `groupedBars`.
9. **09 -> 10 (`capex-grouped` -> `capex-treemap`, `1.05s`, `pairs` + grouped -> Marimekko columns morph):** All nine regional `groupedBars` glide and reshape directly into proportional `groupedTreemap` (`tiling: "columns"`) tiles with regional totals.
10. **10 -> 11 (`capex-treemap` -> `grid-legacy`, `0.95s`, Act II -> Act III stage expansion + `exclude`):** `exclude: ["slide-headline"]` delivers a clean Act III chapter title cut while `#stage-card` expands full-width for the transmission topology and `#grid-emblem` glides smoothly down into the Act III `#topology-bar` banner.
11. **11 -> 12 (`grid-legacy` -> `grid-distributed`, `1.10s`, semantic diagram topology morph):** Anchored `box.anchor` nodes glide into the 2030 bidirectional topology (`Solar & Wind` ascends to primary supply, `Coal & Gas` retires, `Grid Battery Buffer` enters), the matched orthogonal elbow `edge` and its pill label reroute seamlessly, and the `core` `bus` morphs its trunk, crossbar, and matched drops while `EV Fleet & AI Clusters` joins the fourth branch.

## Commands

Build `f10` once (`pnpm build`), then run via `./dist/node/bin.js` (outputs under `out/` are gitignored):

```bash
# Audit static 16:9 layout geometry & diagnostics
./dist/node/bin.js check examples/morph-showcase/slides.ts -f summary

# Render static PDF or editable PPTX from the exact same slides
./dist/node/bin.js render examples/morph-showcase/slides.ts -o examples/morph-showcase/out/morph-showcase.pdf
./dist/node/bin.js render examples/morph-showcase/slides.ts -o examples/morph-showcase/out/morph-showcase.pptx \
  --font-map "Instrument Sans=Calibri" --font-map "Newsreader=Times New Roman" --font-map "JetBrains Mono=Cascadia Mono"

# Audit storyboard targets, morph pairing, pacing & CFR timeline offline (no ffmpeg)
./dist/node/bin.js video check \
  examples/morph-showcase/slides.ts \
  examples/morph-showcase/storyboard.ts

# Fast 720p draft MP4 + .srt/.vtt sidecars (requires ffmpeg)
./dist/node/bin.js video render \
  examples/morph-showcase/slides.ts \
  examples/morph-showcase/storyboard.ts \
  --draft \
  -o examples/morph-showcase/out/morph-showcase-draft.mp4 \
  --srt examples/morph-showcase/out/morph-showcase-draft.srt \
  --vtt examples/morph-showcase/out/morph-showcase-draft.vtt

# Full 1920x1080 @ 30fps MP4 + .srt/.vtt sidecars (requires ffmpeg)
./dist/node/bin.js video render \
  examples/morph-showcase/slides.ts \
  examples/morph-showcase/storyboard.ts \
  -o examples/morph-showcase/out/morph-showcase.mp4 \
  --srt examples/morph-showcase/out/morph-showcase.srt \
  --vtt examples/morph-showcase/out/morph-showcase.vtt
```
