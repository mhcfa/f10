# Meridian Grid Systems (`f10` E2E showcase)

Fictional issuer (`NYSE: MGS`) driving five native-TypeScript deliverables from one shared `data.ts` module, native composable architecture diagrams (`architecture-diagram.ts`), a paired `"f10-engine/video"` memo walkthrough (`tearsheet-storyboard.ts`), and four local `assetFile` assets (`assets/`).

## Deliverables

| File                      | Format                                          | Styling                          | Purpose                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                     |
| :------------------------ | :---------------------------------------------- | :------------------------------- | :-------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `deck-16x9.ts`            | `16:9` (`960x540pt`)                            | Raw `f10-engine` + local helpers | 20-page consulting-grade investor deck: full-bleed photo `layer` cover, clickable TOC + `pageRef`, all-light interior slides with hairline-separated cardless exhibits and tabular `Instrument Sans` + `Newsreader` (zero monospace), architectural section divider with hardware photo, tight KPI strip + 3-column executive synthesis, paired tables, all 17 chart presets (`timelineBars`, `stackedTimelineBars` positive + diverging, `groupedBars`, `stackedArea` cumulative `$M` + 100% normalized mix, `varianceBridge`, `stackedHorizontalBars` 100% mix + diverging margin with `segmentLabels: "fit"`, `pie` + `donut` polar mix with center KPI & radial elbow callouts, 4-stage segment margin-capture `sankey`, 5-stage consolidated P&L-to-FCF `sankey` paired with Per-$100 Revenue Walk ledger, `groupedTreemap` 3-tier P&L-to-cash pool + flat `treemap` 7-grid utility backlog footprint, `multiScenarioLines` with PAV/early-end/`yLim` clip, `horizontalBars`, `groupedHorizontalBars`, `scatter`, `bubble` with 1:1 inline size legend, `footballField` incl. degenerate point range) and all 7 categorical + 4 XY overlay marks, full-width 4-layer native composable architecture & cash-conversion diagram (`diagram`, `box({ anchor })`, `edge`, `hRule({ endArrow })`), and closing contact sheet |
| `brief-4x5.ts`            | `4:5` (`540x675pt`)                             | Raw `f10-engine` + local helpers | 8-page portrait brief reusing `data.ts` with full-bleed photo cover, all-light interior slides, hairline-separated cardless exhibits, tabular `Instrument Sans`, compact `timelineBars`, compact `stackedHorizontalBars` (100% mix + diverging margin), cumulative `stackedArea` + 4-stage segment margin `sankey`, regional ISO `groupedTreemap` + 6-peer market cap `treemap`, mid-bridge subtotal `varianceBridge`, `footballField`, and `multiScenarioLines` + peer multiples table                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                     |
| `tearsheet-letter.ts`     | US Letter (`612x792pt`)                         | Raw `f10-engine` (custom theme)  | 5-page editorial equity research tearsheet with custom `theme()` pairing `Newsreader` and tabular `Instrument Sans` directly on warm paper (zero exhibit boxes or monospace), featuring `timelineBars` + `growthArrow` + secondary `lineOverlay`, `multiScenarioLines`, `varianceBridge`, full-width 5-stage FY26E P&L-to-FCF `sankey`, paired `stackedArea` scale + 100% mix charts, full-width P&L `groupedTreemap`, regional ISO `groupedTreemap`, 6-peer market cap `treemap`, Page 5 platform stack summary + portrait 4-layer native composable architecture & value-chain diagram (`diagram`, `edge`, `bus`) + disclosures, and page-unique `NodeSpec.id`s + inline `span({ id })` anchors so the same single-source document compiles unchanged to PDF, PPTX, and narrated MP4                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                      |
| `tearsheet-storyboard.ts` | US Letter (`1080x1398`) or `16:9` (`1920x1080`) | `"f10-engine/video"` storyboard  | 5-scene, 17-beat (~117s) pure printed-memo video walkthrough paired directly with `tearsheet-letter.ts` (zero hidden entrances or layout changes): auto-derives native US Letter aspect ratio (`1080x1398 @ 30fps`, or `--preset 1080p` for full-bleed `1920x1080` widescreen framing) and guides the viewer across all 5 pages using piecewise continuous optical `zoom` panning (including intra-beat fractional `at`/`untilAt` horizontal Sankey slices, `node -> span` handoffs, and multi-target `diagramAnchor` framing), warm-paper page-level `highlight` spotlighting with zero-flash cross-fades, sub-target highlights (bars, scenario & stacked-area series, bridge step, `tableCell` pairs with col-`0` labels, list items, 5-stage Sankey spine, treemap groups/tiles, and closed-loop diagram anchors/connectors/bus branches), ink-drawn `emphasisBox` (`box`, `underline`, and `auto`-blended prose `wash`), `pronunciations` + verbatim `say`, and `.srt`/`.vtt` sidecars                                                                                                                                                                                                                                                                                                                                 |
| `broken-xray.ts`          | `16:9` (`960x540pt`)                            | Raw `f10-engine` + local helpers | 2-page intentional diagnostic fixture triggering all 7 hard-error `DiagnosticCode`s (`13` errors) for X-ray `--debug` inspection                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                            |

## Commands

Build `f10` once (`pnpm build`), then run via `./dist/node/bin.js` (requires Node `>=22.18.0` for native `.ts` execution; outputs under `out/` are gitignored):

```bash
# Audit layout Markdown / summaries
./dist/node/bin.js check examples/meridian-grid/deck-16x9.ts -f summary
./dist/node/bin.js check examples/meridian-grid/brief-4x5.ts -f summary
./dist/node/bin.js check examples/meridian-grid/tearsheet-letter.ts -f summary

# Render production PDFs (+ optional --debug X-ray)
mkdir -p examples/meridian-grid/out
./dist/node/bin.js render examples/meridian-grid/deck-16x9.ts -o examples/meridian-grid/out/deck-16x9.pdf
./dist/node/bin.js render examples/meridian-grid/deck-16x9.ts --debug -o examples/meridian-grid/out/deck-16x9-debug.pdf
./dist/node/bin.js render examples/meridian-grid/brief-4x5.ts -o examples/meridian-grid/out/brief-4x5.pdf
./dist/node/bin.js render examples/meridian-grid/tearsheet-letter.ts -o examples/meridian-grid/out/tearsheet-letter.pdf

# Render editable PPTX
./dist/node/bin.js render examples/meridian-grid/deck-16x9.ts -o examples/meridian-grid/out/deck-16x9.pptx \
  --font-map "Instrument Sans=Calibri" --font-map "Newsreader=Times New Roman"
./dist/node/bin.js render examples/meridian-grid/brief-4x5.ts -o examples/meridian-grid/out/brief-4x5.pptx \
  --font-map "Instrument Sans=Calibri" --font-map "Newsreader=Times New Roman"
./dist/node/bin.js render examples/meridian-grid/tearsheet-letter.ts -o examples/meridian-grid/out/tearsheet-letter.pptx \
  --font-map "Instrument Sans=Calibri" --font-map "Newsreader=Times New Roman"

# Audit and render the 5-page narrated memo walkthrough directly from tearsheet-letter.ts
./dist/node/bin.js video check \
  examples/meridian-grid/tearsheet-letter.ts \
  examples/meridian-grid/tearsheet-storyboard.ts \
  --estimate

# Full 1080x1398 @ 30fps narrated MP4 with Gemini TTS (requires GEMINI_API_KEY + ffmpeg)
./dist/node/bin.js video render \
  examples/meridian-grid/tearsheet-letter.ts \
  examples/meridian-grid/tearsheet-storyboard.ts \
  -o examples/meridian-grid/out/tearsheet-tour.mp4 \
  --srt examples/meridian-grid/out/tearsheet-tour.srt \
  --vtt examples/meridian-grid/out/tearsheet-tour.vtt

# Widescreen 1920x1080 (16:9) full-bleed framing of the same US Letter memo
./dist/node/bin.js video render \
  examples/meridian-grid/tearsheet-letter.ts \
  examples/meridian-grid/tearsheet-storyboard.ts \
  --preset 1080p \
  -o examples/meridian-grid/out/tearsheet-tour-16x9.mp4 \
  --srt examples/meridian-grid/out/tearsheet-tour-16x9.srt \
  --vtt examples/meridian-grid/out/tearsheet-tour-16x9.vtt

# Inspect failing diagnostic fixture (check & strict render exit 1; --debug exits 0)
./dist/node/bin.js check examples/meridian-grid/broken-xray.ts -f summary
./dist/node/bin.js render examples/meridian-grid/broken-xray.ts --debug -o examples/meridian-grid/out/broken-xray-debug.pdf
```
