# Diagnostics, Audit, and CLI Reference

`CompiledDocument` inspection facade, Markdown layout maps, X-ray debug PDFs, Pass 3 `DiagnosticCode`s, fail-fast `ErrorCode`s, and the `f10` CLI.

## 1. `CompiledDocument` API

```ts
using compiled = compile(doc); // or try { ... } finally { compiled.dispose(); }
```

- `diagnostics(): readonly Diagnostic[]` — cached, frozen, deterministically sorted Pass 3 diagnostics.
- `hasErrors(): boolean` — `true` if any diagnostic has `severity === "error"`.
- `summary(): DocumentSummary` — cached, frozen summary:
  - `{ title?, pageCount, nodeCount, errorCount, warningCount, canEmitPdf, diagnosticsByCode, pages: readonly PageSummary[] }`.
  - `PageSummary`: `{ page (1-based), pageId?, pageNumber: string, bookmark?, theme, size: { width, height }, nodeCount, errorCount, warningCount }`.
  - `diagnosticsByCode` includes only non-zero entries, ordered by `DiagnosticCode` enum order.
- `toMarkdown(view: "layout" = "layout", options?: MarkdownOptions): string`
  - `options`: `{ pages?: readonly PageSelector[], wrappers?: "collapsed" | "expanded" }` (`deny_unknown_fields`; unknown keys or invalid `wrappers` throw `F10Error("INVALID_JSON")`; unsupported `view` throws `F10Error("INVALID_VALUE")`).
  - `PageSelector`: `number` (1-based physical `u32 >= 1`) or `string` (`Page.id`). Deduplicated in ascending physical order. Out-of-range `NonZeroU32` (`> pageCount`), `""`, or unknown `Page.id` throws `F10Error("INVALID_PAGE_SELECTOR")`; malformed numeric/type selectors (`0`, `-1`, `1.5`, `> 4294967295`, `NaN`/`Infinity`) fail WASM option JSON deserialization with `F10Error("INVALID_JSON")`.
  - Explicit `pages: []` returns only the 2-line document header (`# <title>` + counts line reflecting whole-document totals).
  - `wrappers: "collapsed"` (default) transitively collapses unlabeled, diagnostic-free single-child wrapper `box`es (even with `fill`/`stroke`/`padding`/`width`/`height`/`theme`) while carrying forward parent slot tags and `maxWidth`-capped inner availability (empty `box`es never collapse). Pass `"expanded"` to show every wrapper `box`.
- `emitPdf(): Uint8Array` — deterministic PDF 1.7 bytes. Throws `F10Error("EMIT_BLOCKED")` when any `severity === "error"` diagnostic exists (advisory `"warning"` allowed). Throws `F10Error("PDF_EMIT_FAILED")` on coordinate/emitter failure. Zero-arg and repeatable.
- `emitDebugPdf(options?: DebugPdfOptions): Uint8Array` — permissive pasteboard-framed X-ray PDF (`(pageW + 48pt) x (pageH + 60pt)`, `24pt` side/bottom bleed, `36pt` top band with `22pt` status bar). Accepts `{ pages?, wrappers? }` (`deny_unknown_fields`; unknown keys, invalid `wrappers`, and malformed numeric/type selectors throw `F10Error("INVALID_JSON")`); rejects empty `pages: []` (`INVALID_PAGE_SELECTOR`) because PDFs require at least one page. Works even with Pass 3 errors (still throws `PDF_EMIT_FAILED` on coordinate/pasteboard `f32` overflow). Remaps `/PageLabels`, `/Outlines`, `/Names /Dests`, and internal `#targetId` links onto emitted pages (dropping links targeting excluded pages).
- `dispose(): void` / `[Symbol.dispose](): void` (`disposed: boolean`). `CompiledDocument` has a private constructor; `dispose()` / `[Symbol.dispose]()` are idempotent no-ops and reading `.disposed` never throws. Calling the 6 inspection/emit methods after `dispose()` throws `F10Error("HANDLE_DISPOSED")` (no own `astPath`).

### Reading `toMarkdown("layout")` Output

- Top 2 lines: `# <title>` (defaults to `# Document` when `metadata.title` is omitted or blank) and `Pages: N | Nodes: N | Errors: N | Warnings: N | Emit PDF: ok|blocked` (whole-document counts).
- Scoped `## Diagnostics` section (omitted if 0 in selected pages; when `pages` is provided, diagnostics without `page` are excluded), using canonical line format shared across `layout`, `summary`, and strict `render` stderr (bracketed groups omit when absent; `label` takes precedence over `ancestorLabel` if both are present):
  `- [<severity>][ Page <n>][ (\`<pageId>\`)] \`<CODE>\`[ \`<astPath>\`][ (\`<label>\`) | (in \`<ancestorLabel>\`)]: <message>`
- Per-page tree (`## Page <n>`) showing node kind, slot tags, RLE `grid` tracks (both explicit and dense `0..k` implicit rows; sparse implicit rows print `r<idx>:<h>pt`) and `table` column tracks, text line counts, table wrapped-cell counts, image crop/letterbox cues, chart `| <preset> | plotBox: <W>x<H>pt[ | compact(<narrow|short|narrow, short>)][ | clipped]`, and trailing suffixes in exact order `| slack: ...` -> `| overflow: ...` -> `| !CODE` -> `| "<preview>"` (`text` leaves only, `48` chars + `...`):
  - `| slack: +<v>pt v, +<h>pt h` — partitioned remaining box space (active axes only, threshold `>= 0.1pt`; only `row` emits `+h`). Childless `box`es with `fill` or `stroke` count as occupied (`content_size` includes resolved outer bounds), while unsized unpainted childless `box`es (`spring(1)`) remain `0x0` (explicitly sized empty boxes / `spacer()` retain their explicit dimensions in `content_size`). Vertical slack is conserved across collapsed shrink-wrapped `box`es wrapping slack-reporting children (`row` under a collapsed `box` gains `slack_h`; `grid`/`layer`/`rule`/empty `box` drop `slack_v`).
  - `| overflow: +<h>pt h, +<v>pt v` — half-away-from-zero `f64` rounded (`0.1pt`) overrun where `content_size - rect >= 0.05pt` (active axes only; matches geometric `Diagnostic.message` and `emitDebugPdf()` pills identically for nodes whose outer overflow drives the diagnostic — not when a `table` has a larger interior narrow-column cell overrun `worst_cell_excess_f64` than outer `content_w - rect_w`, or for non-geometric `layer`-inset / `list` marker-gutter overruns whose diagnostics report raw inset/gutter excess; `layer`-inset overflows `>= 0.05pt` still emit `| overflow:` from `inset_sum + child.content_size`; omitted where `content_size <= rect`, such as `list` marker-gutter overflow when `max_right <= rect.width`, `rule.weight > max_cross`, explicit `box` exceeding parent bound while its inner content fits, internal non-rightmost `table` cell overflow, or `< 0.05pt` overruns — whose `Diagnostic.message` formats as `by <0.1pt`).

### X-Ray Debug Overlays (`emitDebugPdf`)

- Cyan hatched fills: slack regions partitioned within each container/wrapper chain (overlapping `layer` siblings and colliding `grid` items report independently).
- Container/padding/`grid` track guides (both explicit and sparse implicit rows) and dashed chart `plotBox`. Under `wrappers: "expanded"`, unlabeled leaf nodes also receive wireframe outlines.
- Red overflow hatches (`>= 0.05pt` overrun) + solid red border (`OVERFLOW`), dashed amber outlines when both axes `> 0` or `0pt`-axis / off-bounds crosshairs + diamonds (`UNBOUNDED_SIZE`), translucent crimson fills + solid border (`GRID_COLLISION`), dashed crimson outlines with zero-size/off-bounds crosshair + diamond fallback (`GRID_OUT_OF_BOUNDS`), amber outlines (`MISSING_GLYPH`, `CHART_LABEL_COLLISION`), red outlines (`CHART_TOO_SMALL`), and nudged pill badges (up to 6 vertical steps **per direction** — up to 12 candidate offsets beyond base; diagnostic/label pills fall back to base position and may overlap, slack pills are omitted when no space fits; `ancestorLabel` does not emit a duplicate badge on unlabeled inner nodes since the enclosing ancestor already shows its own label pill). Whenever no **single** registered font family covers printable ASCII `0x20..=0x7E`, the solid status bar draws without text and all pills (including their rounded-rect backgrounds) are omitted while Layers 1–3 vector overlays remain.

## 2. Pass 3 Diagnostics (`DIAGNOSTIC_CODES`, 7 codes)

```ts
interface Diagnostic {
  readonly code: DiagnosticCode;
  readonly severity: "error" | "warning";
  readonly page?: number; // 1-based physical index
  readonly pageId?: string;
  readonly nodeId?: number; // 0-based u32
  readonly astPath?: string; // 0-based JSON path (e.g. pages[0].root.children[1].node)
  readonly label?: string;
  readonly ancestorLabel?: string; // nearest labeled ancestor when `label` is absent; omitted from JSON if none
  readonly message: string;
}
```

Check codes with `isDiagnosticCode(value)`. Compiler-emitted diagnostics never set both `label` and `ancestorLabel`; deterministic sort order breaks ties on `ancestorLabel` immediately after `label`. All 7 codes emit at `severity: "error"`:

| Code                    | Trigger & message cues                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                          | Resolution levers (examples)                                                                                                                                                                                                                                                                                                                                                                                                                  |
| :---------------------- | :------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ | :-------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `OVERFLOW`              | Content, insets, `rule.weight`, or fixed tracks exceed bounded width/height, `box` insets exceed its own explicit `width`/`height` (even under unbounded parent), or `list` marker exceeds `indent` (even under unbounded width); `f64` half-away-from-zero tenths (`+<X>pt`, or `by <0.1pt` for positive `< 0.05pt` overruns); cues: `(~N line/lines)` on vertical `text`, `(children[i].inset)` on `layer`, `(marker exceeds indent)` on `list`                                                                                                                                                                                                                                                                               | Widen/heighten slot, wrap `row`/`stack` child in `flex`, adjust text/padding/gap/stroke/size/leading, shrink `pt` tracks, lower `rule.weight`, reduce `layer` `inset`, or increase `list.indent`                                                                                                                                                                                                                                              |
| `UNBOUNDED_SIZE`        | `chart`/`layer` (either axis unbounded), `rule` (except direct cross-axis `rule` under `AutoCrossStretch`), `flex`/non-`start` `justify` (unbounded main axis), `fr` (unbounded track axis), or `image` / `box({ aspect })` (without `width`/`height`/`maxWidth`) with **both** axes unbounded (`references/primitives-and-layout.md`)                                                                                                                                                                                                                                                                                                                                                                                          | Bound slot via `flex(weight, ...)`, `box({ width/height/maxWidth })`, or `fr`/`pt` tracks; or remove `fr`/`flex` / set `justify: "start"`                                                                                                                                                                                                                                                                                                     |
| `GRID_COLLISION`        | Overlapping pinned cell ranges in `grid` (attributed to the later colliding child node)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                         | Adjust `col`/`row`/`colSpan`/`rowSpan` to disjoint ranges, or switch to auto-placement                                                                                                                                                                                                                                                                                                                                                        |
| `GRID_OUT_OF_BOUNDS`    | Item extends past `columns` or explicit `rows` (attributed to the offending child node)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                         | Reduce span/coords, expand `grid` tracks, or omit explicit `rows` for implicit rows                                                                                                                                                                                                                                                                                                                                                           |
| `MISSING_GLYPH`         | `glyph.id == 0` or unmatched font stack; deduplicated per node (`missing glyph: U+XXXX` singular, `missing glyphs: U+XXXX, ...` for 2–8, `missing N unique glyphs: ... (+K more)` above 8)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                      | Register fallback font (`FontSet`, CLI `--font` / `--font-dir`) and append to role (`"f10"` `appendFallbackFonts` / `"f10/node"` `withFallbackFonts`), or replace unsupported characters                                                                                                                                                                                                                                                      |
| `CHART_TOO_SMALL`       | Inner `plotBox` `< ThemeSpec.chart.minPlotSize` (clears entire `ChartScene`)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                    | Enlarge chart slot, change/hide legend, disable `endLabels` (`multiScenarioLines`), shorten labels, or lower `minPlotSize` / chart typography                                                                                                                                                                                                                                                                                                 |
| `CHART_LABEL_COLLISION` | Primary (value/total/end/direct `scatter` & `bubble` `point.label`) or inline mark (`lineOverlay` `showValues`, `referenceLine`, `band`, `pointMarker`, `growthArrow` pill) labels overlap each other, legend card/external legend boxes (incl. `bubble` inline size-legend boxes), or `frame_label_boxes`, or exit viewport; primary labels still overlapping `lineOverlay` optical markers after vertical bar label relocation (`"{n} label(s) overlapping lineOverlay markers"`); primary and secondary `axisLabel` overlap (`"primary and secondary axis labels overlap"`); or `callout` card residual overlap `> 0` / viewport exit (no other frame-vs-frame or legend-vs-frame checks; `references/tables-and-charts.md`) | Enlarge chart slot, shorten or omit labels (incl. `point.label` on `scatter`/`bubble` and primary/secondary `axisLabel`), adjust `yLim`/`xLim`/`legendLoc`/`sizeLegendLoc`/`marks`, disable `endLabels` (`multiScenarioLines`), `showValues` (`timelineBars`, `groupedBars`, `varianceBridge`, `horizontalBars`, `groupedHorizontalBars`, `footballField`, `lineOverlay`), or `showTotals` (`stackedTimelineBars`), or lower chart typography |

## 3. Fail-Fast Errors (`F10Error` & 38 `ERROR_CODES`)

```ts
class F10Error extends Error {
  override readonly name = "F10Error";
  readonly code: ErrorCode;
  readonly astPath?: string; // own property present iff defined
  constructor(code: ErrorCode, message: string, options?: F10ErrorOptions); // { astPath?, cause? }
}
```

Code lists: `CORE_ERROR_CODES` (34, exact 1:1 mirror of Rust `f10_core::ErrorCode`), `RUNTIME_ERROR_CODES` (4 TS host lifecycle codes), and `ERROR_CODES = [...CORE_ERROR_CODES, ...RUNTIME_ERROR_CODES]` (38). Guards: `isF10Error(value)` (`value instanceof F10Error`), `isErrorCode(value)`, `isCoreErrorCode(value)`, `isRuntimeErrorCode(value)`. Types: `CoreErrorCode`, `RuntimeErrorCode`, `ErrorCode`. Structured `{ name: "F10Error", code }` error payloads are rehydrated into `F10Error` instances with `cause` preserved (other JS/WASM errors pass through unmodified, except init failures wrapped as `INIT_FAILED`).

| Phase / group                        | `ErrorCode` values                                                                                                                                                          |
| :----------------------------------- | :-------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Geometry & JSON                      | `INVALID_GEOMETRY`, `INVALID_JSON`, `INVALID_VALUE`, `CONTROL_CHARACTER`, `INVALID_IDENTIFIER`, `INVALID_COLOR`                                                             |
| Fonts (`FontSet` / Pass 1–2)         | `EMPTY_FONT_DATA`, `INVALID_FONT`, `UNSUPPORTED_VARIABLE_FONT`, `FONT_REGISTRY_CAPACITY_EXCEEDED`, `UNKNOWN_FONT_ROLE` (Pass 1–2 & TS theme helpers), `UNKNOWN_FONT_FAMILY` |
| Document & refs                      | `EMPTY_DOCUMENT`, `DUPLICATE_PAGE_ID`, `UNKNOWN_THEME`, `UNKNOWN_COLOR_TOKEN`, `UNKNOWN_TEXT_STYLE`, `UNKNOWN_TABLE_STYLE`, `UNKNOWN_PAGE_REF`, `NODE_CAPACITY_EXCEEDED`    |
| Images                               | `UNKNOWN_IMAGE_ASSET`, `INVALID_IMAGE_ASSET`                                                                                                                                |
| Node invariants                      | `INVALID_BOX_SIZING`, `INVALID_BOX_STROKE`, `INVALID_GRID`, `INVALID_TABLE`, `TABLE_FILL_CONFLICT`, `NESTED_INLINE`, `INVALID_LINK_URL`                                     |
| Charts (Pass 1 & fatal Pass 3)       | `MISSING_CHART_THEME`, `INVALID_CHART`                                                                                                                                      |
| Pass 4 audit & emit                  | `INVALID_PAGE_SELECTOR`, `EMIT_BLOCKED`, `PDF_EMIT_FAILED`                                                                                                                  |
| Runtime lifecycle (TS, no `astPath`) | `NOT_INITIALIZED`, `INIT_IN_PROGRESS`, `INIT_FAILED`, `HANDLE_DISPOSED`                                                                                                     |

## 4. CLI (`f10`)

Binary entrypoint: `f10` (`dist/node/bin.js`, Node `>=22.18.0`, zero runtime deps). Bare `f10` prints main help (`exit 0`). Global flags: `-h`/`--help [check|render|guide|agent]` (also `f10 <cmd> -h` and `f10 agent init -h`), `-V`/`--version` (top-level only — subcommand `-V` exits `2`; prints `f10 <version>`; lowercase `-v` rejected; rejects positionals and cannot combine with help). Long `--flag=value` is supported; short flags use `node:util` `parseArgs` POSIX attached values without stripping `=` (so `-fjson`/`-oout.pdf`/`-p1` work, whereas `-o=out.pdf` writes a file literally named `=out.pdf`, `-p=1` passes `"=1"` as a `Page.id`, and `-f=json` fails format validation). `--` ends options inside subcommands; duplicate single-value flags use last-one-wins. Stderr errors format as `error[<CODE>] (<astPath>): <msg>`, `error[<CODE>]: <msg>`, or `error: <msg>`.

### Accepted `<input>` Forms

- `-`: UTF-8 JSON on stdin (`DocumentSpec` or `BuiltDocument` plain object; `baseDir` defaults to `cwd`).
- `.json` (case-insensitive): JSON file (`DocumentSpec` or `BuiltDocument` plain object; `baseDir` defaults to `dirname(input)`).
- `.js`, `.mjs`, `.cjs`, `.ts`, `.mts` (case-sensitive; `.cts`/`.jsx`/`.tsx` rejected): Native Node module whose `default` export is a plain `DocumentSpec` / `BuiltDocument` object (class instances rejected) or a zero-arg sync/async factory returning one (`baseDir` defaults to `dirname(input)`).

### `f10 check <input> [options]`

- `-f, --format <layout|summary|json>`: Output format (default `layout`). `summary` prints `# <title>`, counts line, optional `Codes: CODE=N, ...`, `Pages:` list (`WxHpt | theme=... | nodes=... | errors=... | warnings=...`), and optional `Diagnostics:`. `json` outputs 2-space pretty-printed `{ summary, diagnostics }`. When exiting `1`, the complete formatted report is still written to stdout.
- `-p, --page <selector>`: Repeatable; `layout` only (error with `summary`/`json`).
- `--wrappers <collapsed|expanded>`: `layout` only (default `collapsed`; rejected even when explicitly set to `collapsed` with `summary`/`json`).
- `--font <path>`: Repeatable extra font file path, resolved from `cwd` (interleaved order with `--font-dir` is preserved).
- `--font-dir <dir>`: Repeatable directory path, resolved from `cwd`; non-recursively registers all top-level `.ttf`, `.otf`, `.ttc`, and `.otc` regular files (case-insensitive extension, follows symlinks, ignores non-font files and subdirectories) in deterministic UTF-16 code-unit order. Fails with `INVALID_FONT` (exit `2`) if blank, missing, not a directory, contains zero matching font files, has a broken font symlink, or contains an invalid font file.
- `--no-bundled-fonts`: Disable preloaded `Instrument Sans` / `IBM Plex Mono` / `Newsreader 16pt`.
- `--base-dir <dir>`: Override base directory for `BuiltDocument` `assetFile` entries (resolved from `cwd`).

### `f10 render <input> -o <path> [options]`

- `-o, --output <path>` (required): Any non-blank output path (no `.pdf` extension check; missing parent directories are auto-created recursively **after** PDF emission succeeds so `EMIT_BLOCKED` creates neither directory nor file; status line prints to stdout), or `-` to write raw buffered PDF bytes to stdout (status line prints to stderr). Both strict and `--debug` PDFs buffer fully in memory before writing. Status line: `Wrote <path|stdout> (<bytes> bytes, <N> page|pages)` (strict) or `Wrote debug PDF <path|stdout> (<bytes> bytes, <E> error|errors, <W> warning|warnings)` (`--debug`, whole-document counts even with `-p`).
- `--debug`: Emit permissive X-ray debug PDF even with Pass 3 errors.
- `-p, --page <selector>` / `--wrappers <collapsed|expanded>`: Valid only when `--debug` is set.
- `--font <path>`, `--font-dir <dir>`, `--no-bundled-fonts`, `--base-dir <dir>`: Same as `check`.

### `f10 guide [--list] [--all] [topic]`

- Streams packaged `dist/skills/f10-reporting` documentation to stdout (trailing `\n`).
- Omitted flags and topic prints `SKILL.md`.
- `--list`: Prints canonical topic slugs and summaries (`layout`, `charts`, `themes`, `diagnostics`, `consulting`, `all`).
- `<topic>`: Prints one reference file (`layout` -> `primitives-and-layout.md`, `charts` -> `tables-and-charts.md`, `themes` -> `themes-assets-and-runtime.md`, `diagnostics` -> `diagnostics-and-cli.md`, `consulting` -> `preset-consulting.md`), or the full concatenated guide for `all`.
- `--all` (equivalent to `all`): Concatenates `SKILL.md` + all 5 reference files in canonical order separated by `\n\n---\n\n`.
- Combining `--list` with `--all` or `<topic>`, combining `--all` with `<topic>`, extra positionals, unknown flags/topics, or missing packaged resources exit `2`.

### `f10 agent init [--dest <dir>] [-f|--force]`

- Bare `f10 agent` or `f10 agent -h`/`--help` prints `agent` help (`exit 0`).
- Copies packaged `dist/skills/f10-reporting` (with `dereference: true`) into `<dest>/.agents/skills/f10-reporting` (`dest` defaults to `cwd`; rejects blank `--dest` or extra positionals with exit `2`). Prints `Initialized f10-reporting skill in <targetDir>`.
- Overwrite policy: missing or empty target directory succeeds without `--force`; existing non-empty directory, file, or symlink requires `-f`/`--force` (removes existing target before copying so stale files do not linger).
- Self-copy protection: resolves nearest existing ancestors via `realpathSync.native` and refuses overlaps between `dest` / `dirname(targetDir)` / `targetEntry` / `targetDir` and `packageRoot` / `skillResourceDir` (or their non-dereferenced entry paths) with exit `2`, even when `--force` is set.

### `--page` Selector Grammar

- Leading `#` strips only the first `#` and forces a string `Page.id` lookup (required for all-digit IDs such as `#1`; bare `#` -> `""` -> `INVALID_PAGE_SELECTOR`).
- Bare ASCII digits (`^[0-9]+$`) parse as a 1-based physical `u32` (`1..=4294967295`; `0` or overflow fails fast with `INVALID_PAGE_SELECTOR`).
- Any other string passes verbatim as a `Page.id` (no whitespace trimming and no comma splitting — repeat `-p` for multiple pages).

### Exit Codes

- `0`: Help/version printed, `guide` printed, `agent init` scaffolded, `check` passed with zero `error` diagnostics, strict `render` wrote PDF, or `render --debug` wrote PDF (even when errors exist).
- `1`: `check` found Pass 3 `error` diagnostics (checked on the whole document even when `-p` filters displayed pages), or strict `render` hit `EMIT_BLOCKED` (diagnostics printed to stderr without creating directories or writing output).
- `2`: Any fail-fast `F10Error` (incl. runtime lifecycle codes, `formatNumber`/`formatSignedDelta`, `FontSet`, TS/WASM `INVALID_JSON`/`INVALID_VALUE`, Pass 1–2, Pass 3 fatal `INVALID_CHART`, `INVALID_PAGE_SELECTOR`, `PDF_EMIT_FAILED`), CLI usage/conflict error, input load error, skill missing/overwrite/self-copy error, disk I/O error, or stdout stream write error (stderr write errors are absorbed).
