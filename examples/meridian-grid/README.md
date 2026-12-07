# Meridian Grid Systems (`f10` E2E showcase)

Fictional issuer (`NYSE: MGS`) driving four native-TypeScript deliverables from one shared `data.ts` module and five local `assetFile` assets (`assets/`).

## Deliverables

| File                  | Format                                   | Preset                               | Purpose                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                           |
| :-------------------- | :--------------------------------------- | :----------------------------------- | :---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `deck-16x9.ts`        | `16:9` (`960x540pt`) + US Letter (`A-1`) | `f10/presets/consulting` + raw `f10` | 14-page hybrid investor deck: full-bleed `layer` cover, clickable TOC + `pageRef`, dark divider, `12x6` hairline grid, scoped dark card, paired tables, all 8 chart presets (`timelineBars`, `stackedTimelineBars` positive + diverging, `groupedBars`, `varianceBridge`, dark `multiScenarioLines` with PAV/early-end/`yLim` clip, `horizontalBars`, `groupedHorizontalBars`, dark `footballField` incl. degenerate point range) and all 6 overlay marks (`referenceLine`, `valueBand`/`categoryBand`, `pointMarker`, `growthArrow`, `callout`, primary & secondary `lineOverlay`), vector SVG diagram with `<text>`, mixed-size appendix, closing contact sheet |
| `brief-4x5.ts`        | `4:5` (`540x675pt`)                      | `createConsulting("4:5")`            | 5-page portrait brief reusing `data.ts` with stacked hero meta, compact `timelineBars`, mid-bridge subtotal `varianceBridge` (marks-only auto legend), light `footballField`, and dark `multiScenarioLines`                                                                                                                                                                                                                                                                                                                                                                                                                                                       |
| `tearsheet-letter.ts` | US Letter (`612x792pt`)                  | None (raw `f10` only)                | 2-page editorial equity research tearsheet with custom `theme()` pairing `Newsreader`, `Instrument Sans`, and `JetBrains Mono`, featuring `timelineBars` + `growthArrow` + secondary `lineOverlay`, `multiScenarioLines`, and `varianceBridge`                                                                                                                                                                                                                                                                                                                                                                                                                    |
| `broken-xray.ts`      | `16:9` (`960x540pt`)                     | `f10/presets/consulting` + raw `f10` | 2-page intentional diagnostic fixture triggering all 7 `DiagnosticCode`s (`13` errors) for X-ray `--debug` inspection                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                             |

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

# Inspect failing diagnostic fixture (check & strict render exit 1; --debug exits 0)
./dist/node/bin.js check examples/meridian-grid/broken-xray.ts -f summary
./dist/node/bin.js render examples/meridian-grid/broken-xray.ts --debug -o examples/meridian-grid/out/broken-xray-debug.pdf
```
