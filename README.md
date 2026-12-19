# f10

**Build, verify, and automate PDF and PPTX documents in code with AI.**

Similar concept as my other repo [f8](https://github.com/mhcfa/f8), which compiles code into live Excel.

I built `f10` to make code the single source of truth for presentations, briefs, reports, tearsheets, and more. Giving both humans and AI agents a deterministic layout compiler instead of blind visual trial and error.

## How f10 works

- **Simple, predictable building blocks:** `f10` is designed from scratch for fixed pages using just 6 layout containers (including composable diagrams with anchored connectors) and 6 content blocks (text, lists, tables, images, charts, and dividers), making it small and strict enough for humans and AI agents to master reliably.
- **Instant layout feedback without screenshots:** `f10` measures real fonts, tables, and charts in memory and returns an exact layout report showing what fits, how much room is left, and precisely what overflowed, so an AI agent can self-correct in milliseconds.
- **Built-in quality gate and X-ray debug mode:** Clipped text, overlapping grids, missing characters, and cramped charts never slip into a finished document. When something breaks, `--debug` generates an X-ray PDF highlighting boundaries, spare space, overflows, and collisions so you or your AI agent can fix everything in one pass.
- **Native, print-sharp charts that fit the page:** `f10` draws crisp vector charts directly into the exact space available on the page using your document's fonts and theme. It includes 17 built-in chart types (bars, stacked areas, waterfalls, trend lines, valuation ranges, scatter/bubble plots, pie/donut charts, treemaps, grouped treemaps, Sankey flow diagrams, and more) with annotations like callouts, reference lines, shaded bands, and growth arrows. If chart labels ever collide or run out of room, `f10` flags it automatically.
- **Zero external tools, identical results everywhere:** No headless browser, LaTeX, or LibreOffice to install, and no surprises from missing system fonts. Powered by a self-contained Rust/WebAssembly engine, `f10` runs in Node.js or directly in the browser, ships with built-in fonts, supports custom fonts (including Chinese, Japanese, Korean, and Arabic) plus images and SVGs, and produces the exact same PDF or editable PPTX on every machine.

## Getting started

Install `f10-engine` in TypeScript / JavaScript (requires Node.js `>=22.18.0`):

```bash
npm install f10-engine   # or: pnpm add f10-engine
```

Using an AI coding agent? `f10` ships with a bundled authoring skill and zero-dependency CLI (`f10`) for auditing and rendering `.ts`, `.js`, or `.json` documents:

```bash
f10 agent init                     # scaffolds .agents/skills/f10-reporting/
f10 guide --all                    # streams the full SDK, layout, chart, theme, PPTX, and CLI guide
f10 check report.ts                # audits layout geometry & diagnostics in memory
f10 render report.ts -o out.pdf    # emits a strict PDF 1.7 file (add --debug for X-ray overlay)
f10 render report.ts -o out.pptx   # emits an editable PPTX deck (add --font-map "From=To" as needed)
```

**PPTX fonts:** `f10` bundles three SIL OFL Latin fonts (`Instrument Sans`, `Newsreader`, `JetBrains Mono` in `crates/f10-fonts/fonts/`) and does not embed fonts inside `.pptx` files:

- **Exact PDF match:** Install those three fonts on Windows or macOS and emit PPTX without `--font-map`.
- **Without installing fonts (Windows / macOS Office):** Map to built-in Office/system typefaces with `--font-map`:

```bash
f10 render report.ts -o out.pptx \
  --font-map "Instrument Sans=Calibri" \
  --font-map "Newsreader=Times New Roman" \
  --font-map "JetBrains Mono=Cascadia Mono"
```

`Calibri` and `Times New Roman` are widely preinstalled and run tighter than `Instrument Sans` and `Newsreader`, making them the safest defaults against text overflow (`Aptos` / `Aptos Serif` are modern Microsoft 365 alternatives, though tight `Newsreader` headlines may overflow slightly in `Aptos Serif`); `Cascadia Mono` is the closest Windows 11 monospace fit (use `Consolas` on older Windows/macOS).

## Examples

Compiled native-size showcase PDF is available at `assets/showcase/f10-showcase.pdf`, with TypeScript source under `examples/`.

<table>
  <tr>
    <td align="center" colspan="2">
      <img src="https://raw.githubusercontent.com/mhcfa/f10/main/assets/showcase/01-slide-light-16x9.png" alt="Meridian Grid 16:9 consulting presentation slide with scatter and bubble charts" width="100%" />
      <br />
      <sub><strong>16:9 Consulting Presentation — Peer Positioning Matrix</strong> — <code>examples/meridian-grid/deck-16x9.ts</code></sub>
    </td>
  </tr>
  <tr>
    <td align="center" colspan="2">
      <img src="https://raw.githubusercontent.com/mhcfa/f10/main/assets/showcase/02-slide-valuation-16x9.png" alt="Meridian Grid 16:9 consulting presentation slide with multi-method valuation football field and methodology matrix" width="100%" />
      <br />
      <sub><strong>16:9 Consulting Presentation — Multi-Method Valuation Football Field</strong> — <code>examples/meridian-grid/deck-16x9.ts</code></sub>
    </td>
  </tr>
  <tr>
    <td align="center" width="50%">
      <img src="https://raw.githubusercontent.com/mhcfa/f10/main/assets/showcase/03-equity-tearsheet-p1.png" alt="Meridian Grid US Letter equity research tearsheet page 1 with revenue scale chart and P&L summary" width="100%" />
      <br />
      <sub><strong>Equity Research Tearsheet (US Letter, p. 1)</strong> — <code>examples/meridian-grid/tearsheet-letter.ts</code></sub>
    </td>
    <td align="center" width="50%">
      <img src="https://raw.githubusercontent.com/mhcfa/f10/main/assets/showcase/04-equity-tearsheet-p3.png" alt="Meridian Grid US Letter equity research tearsheet page 3 with five-stage P&L-to-FCF Sankey and paired stacked area charts" width="100%" />
      <br />
      <sub><strong>Equity Research Tearsheet (US Letter, p. 3 — Sankey &amp; Stacked Area)</strong> — <code>examples/meridian-grid/tearsheet-letter.ts</code></sub>
    </td>
  </tr>
  <tr>
    <td align="center" width="50%">
      <img src="https://raw.githubusercontent.com/mhcfa/f10/main/assets/showcase/05-equity-tearsheet-p4.png" alt="Meridian Grid US Letter equity research tearsheet page 4 with grouped and flat treemap exhibits" width="100%" />
      <br />
      <sub><strong>Equity Research Tearsheet (US Letter, p. 4 — Treemaps)</strong> — <code>examples/meridian-grid/tearsheet-letter.ts</code></sub>
    </td>
    <td align="center" width="50%">
      <img src="https://raw.githubusercontent.com/mhcfa/f10/main/assets/showcase/06-equity-tearsheet-p5.png" alt="Meridian Grid US Letter equity research tearsheet page 5 with native composable platform architecture diagram and disclosures" width="100%" />
      <br />
      <sub><strong>Equity Research Tearsheet (US Letter, p. 5 — Native Diagram)</strong> — <code>examples/meridian-grid/tearsheet-letter.ts</code></sub>
    </td>
  </tr>
  <tr>
    <td align="center" width="50%">
      <img src="https://raw.githubusercontent.com/mhcfa/f10/main/assets/showcase/07-dim-sum-menu.png" alt="Jade Pavilion Traditional Chinese and English dim sum tick sheet" width="100%" />
      <br />
      <sub><strong>Dim Sum Tick Sheet (A4, TC/EN)</strong> — <code>examples/restaurant-menus/dim-sum-sheet-zh.ts</code></sub>
    </td>
    <td align="center" width="50%">
      <img src="https://raw.githubusercontent.com/mhcfa/f10/main/assets/showcase/08-red-header-notice.png" alt="Chinese A4 red-header official notice with vector seal" width="100%" />
      <br />
      <sub><strong>Official Red-Header Notice (A4, SC)</strong> — <code>examples/red-header-notice-zh/notice-a4.ts</code></sub>
    </td>
  </tr>
  <tr>
    <td align="center" colspan="2">
      <img src="https://raw.githubusercontent.com/mhcfa/f10/main/assets/showcase/09-tasting-menu.png" alt="Atelier Marée narrow portrait tasting menu cover and nine courses" width="680" />
      <br />
      <sub><strong>Tasting Menu Spread (Custom Narrow 4.75×10.5")</strong> — <code>examples/restaurant-menus/tasting-menu.ts</code></sub>
    </td>
  </tr>
  <tr>
    <td align="center" colspan="2">
      <img src="https://raw.githubusercontent.com/mhcfa/f10/main/assets/showcase/10-boarding-passes.png" alt="Al-Mada Airways bilingual Arabic RTL and English boarding passes in dark First Class and light Voyager themes" width="100%" />
      <br />
      <sub><strong>Bilingual Boarding Passes (IATA ATB2 8×3.25", EN/AR RTL)</strong> — <code>examples/boarding-pass/boarding-pass-ar.ts</code></sub>
    </td>
  </tr>
  <tr>
    <td align="center" colspan="2">
      <img src="https://raw.githubusercontent.com/mhcfa/f10/main/assets/showcase/11-xray-debug.png" alt="f10 X-ray debug mode highlighting text overflows, spare space slack, unbounded sizing, and grid collisions" width="100%" />
      <br />
      <sub><strong>X-Ray Diagnostic Overlay (<code>--debug</code>)</strong> — <code>examples/meridian-grid/broken-xray.ts</code></sub>
    </td>
  </tr>
</table>

## License

- Licensed under the Apache License, Version 2.0 (`Apache-2.0`); see `LICENSE`.
- Bundled default Latin fonts (`Instrument Sans`, `JetBrains Mono`, `Newsreader`) are licensed under the SIL Open Font License 1.1; see `crates/f10-fonts/OFL-*.txt`.
- Copyright (C) 2026 Michael (Chencheng) Hu, CFA (`@mhcfa`).
