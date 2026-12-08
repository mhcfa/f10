# Northbridge Corporate Advisory — Static A4 Client Company Information Form

2-page static print-ready A4 (`595.28x841.89pt`) KYC / client onboarding form built directly on core `f10` primitives (zero preset dependency, bundled Latin fonts only, pure vector SVG logo via `assetFile`).

## Highlights

- Institutional letterhead with vector SVG corporate emblem (`assets/northbridge-mark.svg`) and `FOR OFFICE USE ONLY` reference panel
- Reusable static form helpers: labeled text boxes, comb character cells (Tax ID, Postal Code, `DD / MM / YYYY` dates, SWIFT/BIC), dotted multi-line writing areas, square checkboxes, circular radio markers, inline `"Other (specify): ____"` write-ins
- Fillable Directors & UBO (`>= 25%`) handwriting table with vertical `colRule` dividers
- Framed signature well, dashed `COMPANY STAMP / CORPORATE SEAL` box, internal compliance sign-off strip, and automatic `Page X of Y` footer

## Commands

Build `f10` once (`pnpm build`), then inspect or render via `./dist/node/bin.js` (outputs under `out/` are gitignored):

```bash
# Audit layout geometry & verify zero diagnostics
./dist/node/bin.js check examples/client-onboarding-form/company-info-form-a4.ts -f summary

# Render A4 PDF (+ optional --debug X-ray overlay)
./dist/node/bin.js render examples/client-onboarding-form/company-info-form-a4.ts -o examples/client-onboarding-form/out/company-info-form-a4.pdf
./dist/node/bin.js render examples/client-onboarding-form/company-info-form-a4.ts --debug -o examples/client-onboarding-form/out/company-info-form-a4-debug.pdf
```
