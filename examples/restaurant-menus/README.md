# Restaurant Menus Showcase (`f10`)

Two print-ready restaurant menus built directly on core `f10` primitives (zero preset dependency) with custom vector SVG emblems and stamps (`assets/`) and self-contained subsetted Traditional Chinese fonts (`fonts/`).

## Deliverables

| File                  | Trim size                        | Fonts                                                                                      | Highlights                                                                                                                                                                                                                 |
| :-------------------- | :------------------------------- | :----------------------------------------------------------------------------------------- | :------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `tasting-menu.ts`     | `4.75"×10.5"` (`342×756pt`, 2pp) | Bundled Latin (`Newsreader`, `Instrument Sans`, `JetBrains Mono`)                          | **Atelier Marée** — Archival linen tasting cover & 9-course menu with botanical crest SVG, custom divider, dotted-leader supplements, and pricing bar                                                                      |
| `dim-sum-sheet-zh.ts` | A4 (`595.28×841.89pt`, 1pp)      | Bundled Latin + local `fonts/` (`LXGW WenKai TC`, `Noto Serif CJK HK`, `Noto Sans CJK HK`) | **翡翠軒茶樓 · Jade Pavilion Teahouse** — Two-color jade/vermilion Cantonese Traditional Chinese dim sum pencil tick-sheet (`點心紙`) with calligraphic Kai headers/seals, HK Ming dish list, tilted table stamp, and stub |

## Fonts (`fonts/`)

Self-contained subsets (SIL OFL 1.1; see `fonts/OFL-LXGWWenKaiTC.txt` and `fonts/OFL-NotoCJK.txt`) covering all glyphs used in `dim-sum-sheet-zh.ts` and its SVGs:

- `LXGWWenKaiTC-Bold.ttf` — `LXGW WenKai TC` Bold (masthead, square seal, table stamp, section headers, tier marks)
- `NotoSerifCJKhk-Bold.otf` — `Noto Serif CJK HK` Bold (Hong Kong Traditional Ming dish names)
- `NotoSansCJKhk-Regular.otf`, `NotoSansCJKhk-Bold.otf` — `Noto Sans CJK HK` (form labels, headers, footnotes)

## Commands

Build `f10` once (`pnpm build`), then audit or render via `./dist/node/bin.js` (requires Node `>=22.18.0`; outputs under `out/` are gitignored):

```bash
# Audit layout geometry & verify zero diagnostics
./dist/node/bin.js check examples/restaurant-menus/tasting-menu.ts -f summary
./dist/node/bin.js check examples/restaurant-menus/dim-sum-sheet-zh.ts \
  --font-dir examples/restaurant-menus/fonts \
  -f summary

# Render PDFs (+ optional --debug X-ray overlay)
./dist/node/bin.js render examples/restaurant-menus/tasting-menu.ts -o examples/restaurant-menus/out/tasting-menu.pdf
./dist/node/bin.js render examples/restaurant-menus/dim-sum-sheet-zh.ts \
  --font-dir examples/restaurant-menus/fonts \
  -o examples/restaurant-menus/out/dim-sum-sheet-zh.pdf
```
