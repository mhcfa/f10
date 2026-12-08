# f10

**Build, verify, and automate PDF documents in code with AI.**

Similar concept as my other repo [f8](https://github.com/mhcfa/f8), which compiles code into live Excel.

I built `f10` to make code the single source of truth for presentations, briefs, reports, tearsheets, and more. Giving both humans and AI agents a deterministic layout compiler instead of blind visual trial and error.

## How f10 works

- **Simple, predictable building blocks:** `f10` is designed from scratch for fixed pages using just 5 layout containers and 6 content blocks (text, lists, tables, images, charts, and dividers), making it small and strict enough for humans and AI agents to master reliably.
- **Instant layout feedback without screenshots:** `f10` measures real fonts, tables, and charts in memory and returns an exact layout report showing what fits, how much room is left, and precisely what overflowed, so an AI agent can self-correct in milliseconds.
- **Built-in quality gate and X-ray debug mode:** Clipped text, overlapping grids, missing characters, and cramped charts never slip into a finished document. When something breaks, `--debug` generates an X-ray PDF highlighting boundaries, spare space, overflows, and collisions so you or your AI agent can fix everything in one pass.
- **Native, print-sharp charts that fit the page:** `f10` draws crisp vector charts directly into the exact space available on the page using your document's fonts and theme. It includes 10 built-in chart types (bars, waterfalls, trend lines, valuation ranges, scatter/bubble plots, and more) with annotations like callouts, reference lines, shaded bands, and growth arrows. If chart labels ever collide or run out of room, `f10` flags it automatically.
- **Zero external tools, identical results everywhere:** No headless browser, LaTeX, or LibreOffice to install, and no surprises from missing system fonts. Powered by a self-contained Rust/WebAssembly engine, `f10` runs in Node.js or directly in the browser, ships with built-in fonts, supports custom fonts (including Chinese, Japanese, Korean, and Arabic) plus images and SVGs, and produces the exact same PDF on every machine.

## Getting started

Install `f10-engine` in TypeScript / JavaScript (requires Node.js `>=22.18.0`):

```bash
npm install f10-engine   # or: pnpm add f10-engine
```

Using an AI coding agent? `f10` ships with a bundled authoring skill and zero-dependency CLI (`f10`) for auditing and rendering `.ts`, `.js`, or `.json` documents:

```bash
f10 agent init                     # scaffolds .agents/skills/f10-reporting/
f10 guide --all                    # streams the full SDK, layout, chart, theme, and CLI guide
f10 check report.ts                # audits layout geometry & diagnostics in memory
f10 render report.ts -o out.pdf    # emits a strict PDF 1.7 file (add --debug for X-ray overlay)
```

## Examples

## License

- Licensed under the Apache License, Version 2.0 (`Apache-2.0`); see `LICENSE`.
- Bundled default Latin fonts (`Instrument Sans`, `JetBrains Mono`, `Newsreader`) are licensed under the SIL Open Font License 1.1; see `crates/f10-fonts/OFL-*.txt`.
- Copyright (C) 2026 Michael (Chencheng) Hu, CFA (`@mhcfa`).
