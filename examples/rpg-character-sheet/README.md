# Seraiah of the Cinder Crown — Dark-Fantasy RPG Character Ledger (`f10`)

3-page A4 (`595.28×841.89pt`) Soulsborne-inspired dark-fantasy character status and build theorycrafting ledger built directly on core `f10` primitives (zero preset dependency, bundled Latin fonts only, pure vector SVG portrait, Great Sigil, flasks, and engraved frame art via `assetFile`).

## Deliverables (`ashen-oath-ledger.ts`)

| Folio                                        | Page ID    | Theme                                     | Highlights                                                                                                                                                                                                                                                                                                                                                                                                             |
| :------------------------------------------- | :--------- | :---------------------------------------- | :--------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| **I. Character Status & Loadout**            | `status`   | `obsidianAsh`                             | Engraved vector knight portrait (`assets/seraiah-portrait.svg`), `Sigil of the Sundered Sun` emblem, HP/FP/Stamina gradient bars, `RL 150` exact attribute math (`+5` Sigil bonus bars & soft-cap badges), Crimson/Cerulean/Physick flask icons, defenses, resistances, armaments with colored `S/A/B/C/D` scaling grades, armor poise totals, and 4 talisman cards                                                    |
| **II. Scaling Curves, Grimoire & Chronicle** | `grimoire` | `obsidianAsh` + scoped `vellumMarginalia` | Native `multiScenarioLines` weapon AR & seal scaling curves (`60–80` soft-cap `categoryBand`, `pointMarker`, `callout`), `footballField` Base-to-Peak damage negation profile with `50%` `referenceLine`, memorized incantations grimoire, boss chronicle, scoped antique-vellum `box({ theme: "vellumMarginalia" })` field marginalia card, quick-item belt, and clickable cross-folio `#pageId` / `pageRef` links    |
| **III. Arsenal Composition & Boss Matchups** | `arsenal`  | `obsidianAsh`                             | Positive 3-segment `stackedHorizontalBars` attack rating breakdown (`Base` + `STR/FTH Scaling` + `Oath / Fire Buff`, `segmentLabels: "fit"`, `800 AR` `referenceLine`, peak `callout`), diverging `stackedHorizontalBars` Great Foe encounter modifier profile (`Build Edge (+)` vs. `Armor` & `Elem. Resist (-)`), tactical boss swap matrix, equip-load budget reconciliation tiles, and cross-folio `#pageId` links |

## Commands

Build `f10` once (`pnpm build`), then audit or render via `./dist/node/bin.js` (requires Node `>=22.18.0`; outputs under `out/` are gitignored):

```bash
# Audit layout geometry & verify zero diagnostics
./dist/node/bin.js check examples/rpg-character-sheet/ashen-oath-ledger.ts -f summary

# Render A4 PDF (+ optional --debug X-ray overlay)
./dist/node/bin.js render examples/rpg-character-sheet/ashen-oath-ledger.ts \
  -o examples/rpg-character-sheet/out/ashen-oath-ledger.pdf

./dist/node/bin.js render examples/rpg-character-sheet/ashen-oath-ledger.ts \
  --debug \
  -o examples/rpg-character-sheet/out/ashen-oath-ledger-debug.pdf

# Render editable A4 PPTX
./dist/node/bin.js render examples/rpg-character-sheet/ashen-oath-ledger.ts \
  -o examples/rpg-character-sheet/out/ashen-oath-ledger.pptx
```
