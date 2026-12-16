# Meridian Grid Systems (`f10` E2E showcase)

Fictional issuer (`NYSE: MGS`) driving four native-TypeScript deliverables from one shared `data.ts` module and five local `assetFile` assets (`assets/`).

## Deliverables

| File                  | Format                  | Styling                          | Purpose                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                               |
| :-------------------- | :---------------------- | :------------------------------- | :-------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `deck-16x9.ts`        | `16:9` (`960x540pt`)    | Raw `f10-engine` + local helpers | 16-page investor deck: full-bleed `layer` cover, clickable TOC + `pageRef`, dark divider, `12x6` hairline grid, scoped dark card, paired tables, all 13 chart presets (`timelineBars`, `stackedTimelineBars` positive + diverging, `groupedBars`, `varianceBridge`, `stackedHorizontalBars` 100% mix + diverging margin with `segmentLabels: "fit"`, `pie` + `donut` polar mix with center KPI & radial elbow callouts, dark `multiScenarioLines` with PAV/early-end/`yLim` clip, `horizontalBars`, `groupedHorizontalBars`, `scatter`, `bubble` with 1:1 inline size legend, dark `footballField` incl. degenerate point range) and all 7 categorical + 4 XY overlay marks (`referenceLine`, `categoryLine`, `valueBand`/`categoryBand`, `pointMarker`, `growthArrow`, `callout`, primary & secondary `lineOverlay`, plus `xReferenceLine`/`yReferenceLine`, `xBand`/`yBand`, `xyPointMarker`, `xyCallout`), vector SVG diagram with `<text>`, closing contact sheet |
| `brief-4x5.ts`        | `4:5` (`540x675pt`)     | Raw `f10-engine` + local helpers | 6-page portrait brief reusing `data.ts` with stacked hero meta, compact `timelineBars`, compact `stackedHorizontalBars` (100% mix + diverging margin with `segmentLabels: "fit"`), mid-bridge subtotal `varianceBridge` (marks-only auto legend), light `footballField`, and dark `multiScenarioLines`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                |
| `tearsheet-letter.ts` | US Letter (`612x792pt`) | Raw `f10-engine` (custom theme)  | 2-page editorial equity research tearsheet with custom `theme()` pairing `Newsreader`, `Instrument Sans`, and `JetBrains Mono`, featuring `timelineBars` + `growthArrow` + secondary `lineOverlay`, `multiScenarioLines`, and `varianceBridge`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                        |
| `broken-xray.ts`      | `16:9` (`960x540pt`)    | Raw `f10-engine` + local helpers | 2-page intentional diagnostic fixture triggering all 7 `DiagnosticCode`s (`13` errors) for X-ray `--debug` inspection                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                 |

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
  --font-map "Instrument Sans=Calibri" --font-map "Newsreader=Times New Roman" --font-map "JetBrains Mono=Cascadia Mono"
./dist/node/bin.js render examples/meridian-grid/brief-4x5.ts -o examples/meridian-grid/out/brief-4x5.pptx \
  --font-map "Instrument Sans=Calibri" --font-map "Newsreader=Times New Roman" --font-map "JetBrains Mono=Cascadia Mono"
./dist/node/bin.js render examples/meridian-grid/tearsheet-letter.ts -o examples/meridian-grid/out/tearsheet-letter.pptx \
  --font-map "Instrument Sans=Calibri" --font-map "Newsreader=Times New Roman" --font-map "JetBrains Mono=Cascadia Mono"

# Inspect failing diagnostic fixture (check & strict render exit 1; --debug exits 0)
./dist/node/bin.js check examples/meridian-grid/broken-xray.ts -f summary
./dist/node/bin.js render examples/meridian-grid/broken-xray.ts --debug -o examples/meridian-grid/out/broken-xray-debug.pdf
```
