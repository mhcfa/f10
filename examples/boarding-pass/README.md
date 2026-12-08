# Al-Mada Airways · خطوط المدى — Bilingual Boarding Passes & Priority Baggage Tag (`f10`)

3-page mixed-format bilingual Arabic (RTL) + English aviation travel pack built directly on core `f10` primitives (zero preset dependency), featuring self-contained Noto Arabic fonts (`fonts/`), bespoke Islamic geometric mashrabiya SVGs, die-cut perforation notches, scoped dark-stub theme switching, and real scannable vector IATA barcodes (`assets/`).

## Deliverables (`boarding-pass-ar.ts`)

| Page                                                     | Trim size                           | Theme                                       | Highlights                                                                                                                                                                                                                                                                       |
| :------------------------------------------------------- | :---------------------------------- | :------------------------------------------ | :------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| **1. First Class Boarding Pass** (`first-class-dxb-hnd`) | IATA ATB2 `8"×3.25"` (`576×234pt`)  | `obsidianFirst` (Obsidian & Champagne Gold) | `DXB → HND` (`MD 018`, Seat `1A`), gold `linearGradient` top & cabin ribbons, mashrabiya header lattice, semicircular die-cut perforation notches, bilingual EN/Arabic RTL labels & boarding notice, real scannable IATA Resolution 792 **PDF417** + **QR** BCBP vector barcodes |
| **2. Voyager Boarding Pass** (`voyager-lhr-dxb`)         | IATA ATB2 `8"×3.25"` (`576×234pt`)  | `alabasterVoyager` + scoped `emeraldStub`   | `LHR → DXB` (`MD 104`, Seat `24K`), crisp alabaster ivory main coupon paired with a lexical `box({ theme: "emeraldStub" })` dark Gulf emerald tear-off stub across the perforation, real scannable **PDF417** + **QR** BCBP barcodes                                             |
| **3. Priority Checked Baggage Tag** (`bag-tag-first`)    | Airport tag `2.5"×7"` (`180×504pt`) | `bagTag`                                    | Vertical loop-around luggage tag for `MD 018` (`HND · طوكيو هانيدا`), fold-over handle strip, crimson/gold `PRIORITY · أولوية` band, horizontal & vertical side-read ISO/IEC 15417 **Code 128C** barcodes (`0 618 492018`), and perforated bottom passenger claim receipt        |

## Fonts (`fonts/`)

Self-contained Noto Arabic faces (SIL OFL 1.1; see `fonts/OFL-NotoArabic.txt`) paired with `f10`'s bundled Latin fonts (`Instrument Sans`, `JetBrains Mono`):

- `NotoKufiArabic-Bold.ttf`, `NotoKufiArabic-Regular.ttf` — Geometric Kufi Arabic airline wordmark, cabin pills, city names, and priority banners
- `NotoSansArabic-Regular.ttf`, `NotoSansArabic-Bold.ttf` — Bilingual field labels, passenger names, and connected RTL boarding notices

## Commands

Build `f10` once (`pnpm build`), then inspect or render via `./dist/node/bin.js` (outputs under `out/` are gitignored):

```bash
# Audit layout geometry & verify zero diagnostics
./dist/node/bin.js check examples/boarding-pass/boarding-pass-ar.ts \
  --font-dir examples/boarding-pass/fonts \
  -f summary

# Render PDF (+ optional --debug X-ray overlay)
./dist/node/bin.js render examples/boarding-pass/boarding-pass-ar.ts \
  --font-dir examples/boarding-pass/fonts \
  -o examples/boarding-pass/out/boarding-pass-ar.pdf

./dist/node/bin.js render examples/boarding-pass/boarding-pass-ar.ts \
  --font-dir examples/boarding-pass/fonts \
  --debug \
  -o examples/boarding-pass/out/boarding-pass-ar-debug.pdf
```
