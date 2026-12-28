# f10

**Build, verify, and automate PDF, PPTX, PNG, and narrated MP4 briefings in code with AI.**

Similar to my other repo [f8](https://github.com/mhcfa/f8) (code to live Excel), `f10` gives humans and AI agents a deterministic layout compiler for decks, reports, tearsheets, and narrated video briefings—replacing visual trial and error with verifiable code.

https://github.com/user-attachments/assets/a38a23d8-0c0a-423d-9fe2-8c0eeec15d08

<sub><em>Promo video compiled from TypeScript by <code>f10</code>.</em></sub>

## How f10 works

- **Small, strict layout model:** Fixed-page primitives (6 containers including anchored diagrams, 6 content blocks) designed for humans and AI agents to compose reliably.
- **Instant layout verification:** Measures real fonts, tables, and charts in memory and reports exact overflows, collisions, and slack in milliseconds—no screenshot loops.
- **Quality gate & X-ray debug:** Blocks clipped text, colliding labels, and broken grids from shipping; `--debug` renders an X-ray PDF showing every box, slack region, and error.
- **18 native vector chart types:** Bars, waterfalls, log-scale XY lines, bubbles, dumbbells, football fields, treemaps, Sankeys, and annotations drawn directly to page fit with automatic label collision checks.
- **One source across PDF, PPTX, PNG, and MP4:** Emit print-grade PDF 1.7, editable PowerPoint, standalone PNGs, or narrated MP4 briefings from a declarative storyboard with `.srt`/`.vtt` subtitles.
- **Self-contained Rust/WASM engine:** Runs in Node.js or the browser with built-in fonts and full CJK/Arabic/SVG support—no headless browser, LaTeX, or LibreOffice (`ffmpeg` only for MP4 rendering).

## Getting started

Requires Node.js `>=22.18.0`:

```bash
npm install f10-engine   # or: pnpm add f10-engine
```

Entrypoints: `"f10-engine"` (browser-safe SDK & WASM), `"f10-engine/node"` (disk I/O & savers), and `"f10-engine/video"` (storyboards & MP4 rendering).

Bundled AI skill and CLI (`f10`):

```bash
f10 agent init                           # install the .agents/skills/f10-reporting/ skill
f10 guide all                            # full SDK, chart, theme, video, and CLI reference
f10 check report.ts                      # audit layout geometry & diagnostics in memory
f10 render report.ts -o out.pdf          # emit PDF 1.7 (add --debug for X-ray overlay)
f10 render report.ts -o out.pptx         # emit editable PPTX (use --font-map for Office fonts)
f10 video check slides.ts storyboard.ts  # audit storyboard targets, audio, and pacing offline
f10 video render slides.ts storyboard.ts --draft -o briefing.mp4  # draft MP4 (requires ffmpeg)
```

<details>
<summary><strong>PPTX font mapping notes</strong></summary>

`f10` bundles `Instrument Sans`, `Newsreader`, and `JetBrains Mono` (`crates/f10-fonts/fonts/`) and does not embed fonts inside `.pptx` files. Install those fonts locally for an exact PDF match, or remap to preinstalled Office fonts with `--font-map`:

```bash
f10 render report.ts -o out.pptx \
  --font-map "Instrument Sans=Calibri" \
  --font-map "Newsreader=Times New Roman" \
  --font-map "JetBrains Mono=Cascadia Mono"
```

`Calibri` and `Times New Roman` run tighter than the bundled faces (safest against text overflow); use `Consolas` instead of `Cascadia Mono` on older Windows/macOS.

</details>

## Examples

Compiled native-size showcase PDF is available at `assets/showcase/f10-showcase.pdf`, with TypeScript source under `examples/`.

<table>
  <tr>
    <td align="center" colspan="2">
      <img src="https://raw.githubusercontent.com/mhcfa/f10/main/assets/showcase/01-year-in-charts-p9.png" alt="Cairn Global Institute US Letter landscape editorial chartbook page 9 with diverging dumbbell return sensitivity range chart" width="100%" />
      <br />
      <sub><strong>Editorial Chartbook (US Letter Landscape, p. 9 — Diverging Dumbbell)</strong> — <code>examples/year-in-charts/chartbook.ts</code></sub>
    </td>
  </tr>
  <tr>
    <td align="center" colspan="2">
      <img src="https://raw.githubusercontent.com/mhcfa/f10/main/assets/showcase/02-year-in-charts-p11.png" alt="Cairn Global Institute US Letter landscape editorial chartbook page 11 with semi-log bubble chart and nested size legend" width="100%" />
      <br />
      <sub><strong>Editorial Chartbook (US Letter Landscape, p. 11 — Semi-Log Bubble)</strong> — <code>examples/year-in-charts/chartbook.ts</code></sub>
    </td>
  </tr>
  <tr>
    <td align="center" colspan="2">
      <img src="https://raw.githubusercontent.com/mhcfa/f10/main/assets/showcase/03-slide-valuation-16x9.png" alt="Meridian Grid 16:9 consulting presentation slide with multi-method valuation football field and methodology matrix" width="100%" />
      <br />
      <sub><strong>16:9 Consulting Presentation — Multi-Method Valuation Football Field</strong> — <code>examples/meridian-grid/deck-16x9.ts</code></sub>
    </td>
  </tr>
  <tr>
    <td align="center" width="50%">
      <img src="https://raw.githubusercontent.com/mhcfa/f10/main/assets/showcase/04-equity-tearsheet-p1.png" alt="Meridian Grid US Letter equity research tearsheet page 1 with revenue scale chart and P&L summary" width="100%" />
      <br />
      <sub><strong>Equity Research Tearsheet (US Letter, p. 1)</strong> — <code>examples/meridian-grid/tearsheet-letter.ts</code></sub>
    </td>
    <td align="center" width="50%">
      <img src="https://raw.githubusercontent.com/mhcfa/f10/main/assets/showcase/05-equity-tearsheet-p3.png" alt="Meridian Grid US Letter equity research tearsheet page 3 with five-stage P&L-to-FCF Sankey and paired stacked area charts" width="100%" />
      <br />
      <sub><strong>Equity Research Tearsheet (US Letter, p. 3 — Sankey &amp; Stacked Area)</strong> — <code>examples/meridian-grid/tearsheet-letter.ts</code></sub>
    </td>
  </tr>
  <tr>
    <td align="center" width="50%">
      <img src="https://raw.githubusercontent.com/mhcfa/f10/main/assets/showcase/06-equity-tearsheet-p4.png" alt="Meridian Grid US Letter equity research tearsheet page 4 with grouped and flat treemap exhibits" width="100%" />
      <br />
      <sub><strong>Equity Research Tearsheet (US Letter, p. 4 — Treemaps)</strong> — <code>examples/meridian-grid/tearsheet-letter.ts</code></sub>
    </td>
    <td align="center" width="50%">
      <img src="https://raw.githubusercontent.com/mhcfa/f10/main/assets/showcase/07-equity-tearsheet-p5.png" alt="Meridian Grid US Letter equity research tearsheet page 5 with native composable platform architecture diagram and disclosures" width="100%" />
      <br />
      <sub><strong>Equity Research Tearsheet (US Letter, p. 5 — Native Diagram)</strong> — <code>examples/meridian-grid/tearsheet-letter.ts</code></sub>
    </td>
  </tr>
  <tr>
    <td align="center" width="50%">
      <img src="https://raw.githubusercontent.com/mhcfa/f10/main/assets/showcase/08-dim-sum-menu.png" alt="Jade Pavilion Traditional Chinese and English dim sum tick sheet" width="100%" />
      <br />
      <sub><strong>Dim Sum Tick Sheet (A4, TC/EN)</strong> — <code>examples/restaurant-menus/dim-sum-sheet-zh.ts</code></sub>
    </td>
    <td align="center" width="50%">
      <img src="https://raw.githubusercontent.com/mhcfa/f10/main/assets/showcase/09-red-header-notice.png" alt="Chinese A4 red-header official notice with vector seal" width="100%" />
      <br />
      <sub><strong>Official Red-Header Notice (A4, SC)</strong> — <code>examples/red-header-notice-zh/notice-a4.ts</code></sub>
    </td>
  </tr>
  <tr>
    <td align="center" colspan="2">
      <img src="https://raw.githubusercontent.com/mhcfa/f10/main/assets/showcase/10-tasting-menu.png" alt="Atelier Marée narrow portrait tasting menu cover and nine courses" width="680" />
      <br />
      <sub><strong>Tasting Menu Spread (Custom Narrow 4.75×10.5")</strong> — <code>examples/restaurant-menus/tasting-menu.ts</code></sub>
    </td>
  </tr>
  <tr>
    <td align="center" colspan="2">
      <img src="https://raw.githubusercontent.com/mhcfa/f10/main/assets/showcase/11-boarding-passes.png" alt="Al-Mada Airways bilingual Arabic RTL and English boarding passes in dark First Class and light Voyager themes" width="100%" />
      <br />
      <sub><strong>Bilingual Boarding Passes (IATA ATB2 8×3.25", EN/AR RTL)</strong> — <code>examples/boarding-pass/boarding-pass-ar.ts</code></sub>
    </td>
  </tr>
  <tr>
    <td align="center" colspan="2">
      <img src="https://raw.githubusercontent.com/mhcfa/f10/main/assets/showcase/12-xray-debug.png" alt="f10 X-ray debug mode highlighting text overflows, spare space slack, unbounded sizing, and grid collisions" width="100%" />
      <br />
      <sub><strong>X-Ray Diagnostic Overlay (<code>--debug</code>)</strong> — <code>examples/meridian-grid/broken-xray.ts</code></sub>
    </td>
  </tr>
</table>

For video examples, see:

- **16:9 kinetic keynote (`examples/orbital-keynote/`):** 6-slide dual-theme briefing exercising all 7 motion actions, multi-layer SVG choreography, camera zoom/pan, and `.srt`/`.vtt` sidecars (keyless by default, ready for `.wav` voiceover via `beat.audioFile`).
- **16:9 motion catalog (`examples/motion-showcase/`):** 7-slide silent choreography catalog covering Sankey path tracing, chart/diagram sweeps, and SVG draw modes.

## License

- Licensed under the Apache License, Version 2.0 (`Apache-2.0`); see `LICENSE`.
- Bundled default Latin fonts (`Instrument Sans`, `JetBrains Mono`, `Newsreader`) are licensed under the SIL Open Font License 1.1; see `crates/f10-fonts/OFL-*.txt`.
- Copyright (C) 2026 Michael (Chencheng) Hu, CFA (`@mhcfa`).
